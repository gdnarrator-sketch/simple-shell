//! Foundation, first part: between our kinds and theirs, the object everything comes from, messages kept for later, notes, and values by name.
use crate::c::{self, S, bytes, keep, string};
use crate::objc::*;
use crate::{m, msg, os, path};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

#[derive(Default)] pub struct Str(pub String);
static CONST: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| named("__NSCFConstantString").unwrap());
pub fn text(o: Id) -> String {
    if o == 0 { return String::new() }
    if class_of(o) == *CONST { unsafe { let (f, p, n) = (*((o + 8) as *const u32), *((o + 16) as *const usize), *((o + 24) as *const usize)); return if f & 0x10 != 0 { String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, n)) } else { String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, n)).into_owned() } } }
    if is(o, "NSString") || is(o, "NSURL") { return own::<Str>(o).0.clone() }
    if is(o, "NSAttributedString") { return own::<Attr>(o).s.clone() }
    text(msg![Id; o, "description"])
}
/// A text, a list and so on of a class that the program wrote itself, asked piece by piece and put together as one of ours.
pub fn copied(o: Id) -> Id {
    let mut c = class_of(o); while let Some(i) = info(c) && !i.ours { c = i.sup } let n = info(c).map_or("", |i| i.name.as_str()); let n = n.replace("Mutable", ""); let say = |s: &str| answers(o, sel(s));
    autorelease(match n.as_str() {
        "NSString" => { let n = msg![usize; o, "length"]; let mut b = vec![0u16; n]; if say("getCharacters:range:") && crate::objc::theirs(o, "getCharacters:range:") { msg![(); o, "getCharacters:range:", b.as_mut_ptr() as usize => usize, Range { at: 0, n } => Range] } else { for (i, x) in b.iter_mut().enumerate() { *x = msg![u16; o, "characterAtIndex:", i => usize] } } put("NSString", Str(String::from_utf16_lossy(&b))) }
        "NSArray" | "NSOrderedSet" => { let v: Arr = (0..msg![usize; o, "count"]).map(|i| retain(msg![Id; o, "objectAtIndex:", i => usize])).collect(); put("NSArray", v) }
        "NSDictionary" => { let d = new("NSDictionary"); let e = msg![Id; o, "keyEnumerator"]; loop { let k = msg![Id; e, "nextObject"]; if k == 0 { break } set(d, k, msg![Id; o, "objectForKey:", k => Id]) } d }
        "NSEnumerator" => { let mut v = vec![]; loop { let k = msg![Id; o, "nextObject"]; if k == 0 { break } v.push(retain(k)) } put("NSEnumerator", Walk(v, 0)) }
        "NSSet" => { let d = new("NSMutableSet"); let e = msg![Id; o, "objectEnumerator"]; loop { let k = msg![Id; e, "nextObject"]; if k == 0 { break } msg![(); d, "addObject:", k => Id] } d }
        "NSData" => { let (n, p) = (msg![usize; o, "length"], msg![usize; o, "bytes"]); put("NSData", if n == 0 || p == 0 { vec![] } else { unsafe { std::slice::from_raw_parts(p as *const u8, n) }.to_vec() }) }
        "NSNumber" => { let t = msg![usize; o, "objCType"]; let real = t != 0 && matches!(unsafe { *(t as *const u8) }, b'd' | b'f'); put("NSNumber", if real { Num::F(msg![f64; o, "doubleValue"]) } else { Num::I(msg![i64; o, "longLongValue"]) }) }
        "NSDate" => put("NSDate", msg![f64; o, "timeIntervalSinceReferenceDate"]), _ => new("NSObject"),
    })
}
pub fn new(c: &str) -> Id { create(named(c).unwrap_or_else(|| panic!("{c}")), 0) }
pub fn put<D>(c: &str, d: D) -> Id { let o = new(c); *own::<D>(o) = d; o }
/// A text for the program, gone when its pool is emptied.
pub fn ns(s: impl Into<String>) -> Id { autorelease(put("NSString", Str(s.into()))) }
pub fn held(s: impl Into<String>) -> Id { put("NSString", Str(s.into())) }
#[derive(Clone, Copy, Debug)] pub enum Num { I(i64), U(u64), F(f64), B(bool) }
impl Default for Num { fn default() -> Num { Num::I(0) } }
impl Num {
    pub fn f(self) -> f64 { match self { Num::I(v) => v as f64, Num::U(v) => v as f64, Num::F(v) => v, Num::B(v) => v as u8 as f64 } }
    pub fn i(self) -> i64 { match self { Num::I(v) => v, Num::U(v) => v as i64, Num::F(v) => v as i64, Num::B(v) => v as i64 } }
    pub fn text(self) -> String { match self { Num::I(v) => v.to_string(), Num::U(v) => v.to_string(), Num::B(v) => (v as u8).to_string(), Num::F(v) => { let f = |p| c::real_form(v.abs(), b'g', Some(p), false); let s = (15..17).map(f).find(|t| t.parse() == Ok(v.abs())).unwrap_or_else(|| f(17)); if v < 0. { format!("-{s}") } else { s } } } }
}
pub fn num(n: Num) -> Id { autorelease(put("NSNumber", n)) }
pub type Arr = Vec<Id>;
pub fn list(v: Vec<Id>) -> Id { for o in &v { retain(*o); } autorelease(put("NSArray", v)) }
pub fn mlist(v: Vec<Id>) -> Id { for o in &v { retain(*o); } autorelease(put("NSMutableArray", v)) }
/// What is in an array, a set (or what a dictionary's names are).
pub fn items(o: Id) -> Vec<Id> { if o == 0 { vec![] } else if is(o, "NSArray") || is(o, "NSOrderedSet") { own::<Arr>(o).clone() } else if is(o, "NSSet") || is(o, "NSDictionary") { own::<Dict>(o).0.keys().map(|k| k.0).collect() } else if is(o, "NSEnumerator") { let e = own::<Walk>(o); e.0[e.1.min(e.0.len())..].to_vec() } else { vec![] } }
pub struct Key(pub Id);
impl Hash for Key { fn hash<H: Hasher>(&self, h: &mut H) { h.write_usize(hash(self.0)) } }
impl PartialEq for Key { fn eq(&self, o: &Key) -> bool { same(self.0, o.0) } }
impl Eq for Key {}
pub fn mix(b: impl Iterator<Item = u8>) -> usize { b.fold(5381, |h, b| h.wrapping_mul(33) ^ b as usize) }
pub fn hash(o: Id) -> usize { if is(o, "NSString") { mix(text(o).bytes()) } else if is(o, "NSNumber") { own::<Num>(o).f().to_bits() as usize } else { msg![usize; o, "hash"] } }
pub fn same(a: Id, b: Id) -> bool { a == b || a != 0 && b != 0 && if is(a, "NSString") { is(b, "NSString") && text(a) == text(b) } else { msg![bool; a, "isEqual:", b => Id] } }
#[derive(Default)] pub struct Dict(pub HashMap<Key, Id>);
pub fn dict(v: Vec<(Id, Id)>) -> Id { let d = new("NSDictionary"); for (k, x) in v { set(d, k, x) } autorelease(d) }
pub fn set(d: Id, k: Id, v: Id) { if k == 0 || v == 0 { return } let k = if answers(k, sel("copyWithZone:")) { msg![Id; k, "copy"] } else { retain(k) }; retain(v); if let Some(o) = own::<Dict>(d).0.insert(Key(k), v) { release(o); release(k) } }
pub fn unset(d: Id, k: Id) { if let Some((k, v)) = own::<Dict>(d).0.remove_entry(&Key(k)) { release(k.0); release(v) } }
pub fn at(d: Id, k: Id) -> Id { if d == 0 || k == 0 { 0 } else { own::<Dict>(d).0.get(&Key(k)).copied().unwrap_or(0) } }
pub fn look(d: Id, k: &str) -> Id { if d == 0 { return 0 } let k = held(k); let v = at(d, k); release(k); v }
pub fn pairs(d: Id) -> Vec<(Id, Id)> { if d == 0 { vec![] } else { own::<Dict>(d).0.iter().map(|(k, v)| (k.0, *v)).collect() } }
#[derive(Default)] pub struct Walk(pub Vec<Id>, pub usize);
pub fn walk(v: Vec<Id>) -> Id { for o in &v { retain(*o); } autorelease(put("NSEnumerator", Walk(v, 0))) }
#[derive(Default)] pub struct Attr { pub s: String, pub runs: Vec<(usize, usize, Id)> }
#[repr(C)] #[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Range { pub at: usize, pub n: usize }
pub const NONE: usize = isize::MAX as usize;
pub fn data(v: Vec<u8>) -> Id { autorelease(put("NSData", v)) }
pub fn raw(o: Id) -> Vec<u8> { if is(o, "NSData") { own::<Vec<u8>>(o).clone() } else { vec![] } }
pub type Three = (Id, Id, Id);
pub type Fail = (Id, i64, Id);
pub fn error(out: *mut Id, d: &str, code: i64, why: &str) { if !out.is_null() { let e = put::<Fail>("NSError", (held(d), code, retain(dict(vec![(ns("NSLocalizedDescription"), ns(why))])))); unsafe { *out = autorelease(e) } } }
pub fn cstr(o: Id) -> S { if o == 0 { return std::ptr::null() } let v = std::ffi::CString::new(text(o).replace('\0', "")).unwrap(); own::<Vec<u8>>(data(v.into_bytes_with_nul())).as_ptr() as S }
pub fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64() - 978_307_200. }
pub extern "sysv64" fn class_self(o: Id) -> Id { if is_class(o) && !info(o).unwrap().meta { o } else { class_of(o) } }
/// The one object of a class that has only one.
pub fn single(c: usize) -> Id { static ALL: Mutex<Option<HashMap<usize, Id>>> = Mutex::new(None); if let Some(o) = ALL.lock().unwrap().get_or_insert_default().get(&c) { return *o } let o = msg![Id; c, "new"]; *ALL.lock().unwrap().get_or_insert_default().entry(c).or_insert(o) }
pub fn the(c: &str) -> Id { single(named(c).unwrap()) }
pub fn null() -> Id { the("NSNull") }

// ---- one message kept for later
#[derive(Default)] pub struct Inv { sig: String, r: Vec<usize>, out: (usize, usize), held: Vec<Id> }
pub fn forwards(f: usize, g: usize) -> bool { let n = named("NSObject").unwrap(); method(n, sel("methodSignatureForSelector:")).is_none_or(|m| m.0 != f) && method(n, sel("forwardInvocation:")).is_none_or(|m| m.0 != g) }
pub fn invocation(q: Id, r: &[usize; 22]) -> Id { autorelease(put("NSInvocation", Inv { sig: own::<Str>(q).0.clone(), r: r.to_vec(), out: (0, 0), held: vec![] })) }
pub fn invocation_result(v: Id) -> (usize, usize) { own::<Inv>(v).out }
/// The single kinds in a method's type text, without the numbers between them.
pub fn kinds(t: &str) -> Vec<String> {
    let b = t.as_bytes(); let (mut v, mut i) = (vec![], 0);
    while i < b.len() {
        let s = i;
        while matches!(b.get(i), Some(b'r' | b'n' | b'N' | b'o' | b'O' | b'R' | b'V' | b'^')) { i += 1 }
        match b.get(i) {
            Some(b'{' | b'(' | b'[') => { let mut d = 0; while i < b.len() { match b[i] { b'{' | b'(' | b'[' => d += 1, b'}' | b')' | b']' => d -= 1, _ => {} } i += 1; if d == 0 { break } } }
            Some(b'@') => { i += 1; if b.get(i) == Some(&b'?') { i += 1 } else if b.get(i) == Some(&b'"') { i += 1; while b.get(i).is_some_and(|c| *c != b'"') { i += 1 } i += 1 } }
            Some(_) => i += 1, None => {}
        }
        v.push(t.get(s..i.min(t.len())).unwrap_or("").trim_start_matches(['r', 'n', 'N', 'o', 'O', 'R', 'V']).to_string());
        while b.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'-') { i += 1 }
    }
    v
}
pub fn room(t: &str) -> usize { match t.chars().next() { Some('c' | 'C' | 'B') => 1, Some('s' | 'S') => 2, Some('i' | 'I' | 'f' | 'l' | 'L') => 4, Some('v') => 0, Some('{') => { let b = t.split_once('=').map_or("", |x| x.1); kinds(b.strip_suffix('}').unwrap_or(b)).iter().map(|k| room(k)).sum() } _ => 8 } }
fn width(sig: &str, i: usize) -> usize { kinds(sig).get(i).map_or(8, |t| room(t)).min(8) }
fn place(sig: &str, k: usize) -> usize { let (mut i, mut f) = (0, 0); for (n, t) in kinds(sig).iter().skip(1).enumerate() { let s = if t == "f" || t == "d" { f += 1; 6 + (f - 1) * 2 } else { i += 1; if i <= 6 { i - 1 } else { 21 } }; if n == k { return s } } 21 }
#[unsafe(naked)]
unsafe extern "sysv64" fn go(f: usize, r: *const usize, out: *mut usize) { core::arch::naked_asm!("push rbx", "mov rbx, rdx", "mov r11, rdi", "mov r10, rsi", "movups xmm0, [r10+48]", "movups xmm1, [r10+64]", "movups xmm2, [r10+80]", "movups xmm3, [r10+96]", "mov rdi, [r10]", "mov rsi, [r10+8]", "mov rdx, [r10+16]", "mov rcx, [r10+24]", "mov r8, [r10+32]", "mov r9, [r10+40]", "xor eax, eax", "call r11", "mov [rbx], rax", "movsd [rbx+8], xmm0", "pop rbx", "ret") }

// ---- notes sent around
struct Ear { who: Id, sel: Sel, block: Id, name: String, from: Id }
static EARS: Mutex<Vec<Ear>> = Mutex::new(vec![]);
pub fn post(name: &str, from: Id, more: Id) {
    let n = put::<Three>("NSNotification", (held(name), retain(from), retain(more)));
    let l: Vec<(Id, Sel, Id)> = EARS.lock().unwrap().iter().filter(|e| (e.name.is_empty() || e.name == name) && (e.from == 0 || e.from == from)).map(|e| (e.who, e.sel, e.block)).collect();
    for (w, s, b) in l { if b != 0 { call(b, n, 0, 0); } else { perform(w, s, n, 0); } }
    release(n)
}
/// To a delegate, only if it wants to hear it.
pub fn ask(o: Id, s: &str, a: Id) -> Option<Id> { let q = sel(s); (there(o) && answers(o, q)).then(|| perform(o, q, a, 0)) }
pub fn perform(o: Id, s: Sel, a: Id, b: Id) -> Id { if o == 0 || s == 0 { return 0 } let f: extern "sysv64" fn(Id, Sel, Id, Id) -> Id = unsafe { std::mem::transmute(imp(o, s)) }; f(o, s, a, b) }
pub fn two<D: 'static>(s: Id) -> &'static mut D { own::<D>(s) }

pub fn begin() {
    let _ = c::OBJECT.set(|o| text(o));
    let later = |s: Id, q: Sel, a: Id, t: f64| { retain(s); retain(a); crate::run::timer(t, 0., Box::new(move |_| { perform(s, q, a, 0); release(a); release(s); }), (s, q)); };
    let _ = later;
    let obj: &[M] = &[
        m!("init", |s| -> Id { s }), ("retain", nsretain as *const () as usize), ("release", nsrelease as *const () as usize), ("autorelease", autorelease as *const () as usize), ("retainCount", count as *const () as usize), m!("dealloc", |s| -> () { dispose(s); }), m!("finalize", |s| -> () {}),
        m!("self", |s| -> Id { s }), m!("class", |s| -> Id { class_of(s) }), m!("superclass", |s| -> Id { info(class_of(s)).map_or(0, |i| i.sup) }), m!("hash", |s| -> usize { s >> 4 }), m!("isEqual:", |s, o: Id| -> bool { s == o }), m!("zone", |s| -> usize { 1 }), m!("isProxy", |s| -> bool { false }),
        m!("isKindOfClass:", |s, c: Id| -> bool { kind_of(class_of(s), c) }), m!("isMemberOfClass:", |s, c: Id| -> bool { class_of(s) == c }), m!("respondsToSelector:", |s, q: Sel| -> bool { answers(s, q) }), m!("conformsToProtocol:", |s, p: usize| -> bool { conforms(class_of(s), p) }), m!("methodForSelector:", |s, q: Sel| -> usize { imp(s, q) }),
        m!("description", |s| -> Id { ns(format!("<{}: 0x{s:x}>", name_of(s))) }), m!("debugDescription", |s| -> Id { msg![Id; s, "description"] }), m!("copy", |s| -> Id { msg![Id; s, "copyWithZone:", 0 => usize] }), m!("mutableCopy", |s| -> Id { msg![Id; s, "mutableCopyWithZone:", 0 => usize] }), m!("copyWithZone:", |s, z: usize| -> Id { retain(s) }), m!("mutableCopyWithZone:", |s, z: usize| -> Id { msg![Id; s, "copyWithZone:", z => usize] }),
        m!("performSelector:", |s, q: Sel| -> Id { perform(s, q, 0, 0) }), m!("performSelector:withObject:", |s, q: Sel, a: Id| -> Id { perform(s, q, a, 0) }), m!("performSelector:withObject:withObject:", |s, q: Sel, a: Id, b: Id| -> Id { perform(s, q, a, b) }),
        m!("performSelector:withObject:afterDelay:", |s, q: Sel, a: Id, t: f64| -> () { retain(s); retain(a); crate::run::timer(t, 0., Box::new(move |_| { perform(s, q, a, 0); release(a); release(s); }), (s, q)); }),
        m!("performSelector:withObject:afterDelay:inModes:", |s, q: Sel, a: Id, t: f64, l: Id| -> () { msg![(); s, "performSelector:withObject:afterDelay:", q => Sel, a => Id, t => f64] }),
        m!("performSelectorOnMainThread:withObject:waitUntilDone:", |s, q: Sel, a: Id, w: bool| -> () { if w { crate::run::on_main(Box::new(move || { perform(s, q, a, 0); })) } else { retain(s); retain(a); crate::run::later(Box::new(move || { perform(s, q, a, 0); release(a); release(s); })) } }),
        m!("performSelectorInBackground:withObject:", |s, q: Sel, a: Id| -> () { retain(s); retain(a); crate::run::work(Box::new(move || { perform(s, q, a, 0); release(a); release(s); })) }),
        m!("methodSignatureForSelector:", |s, q: Sel| -> Id { method(class_of(s), q).map_or(0, |m| autorelease(put("NSMethodSignature", Str(string(m.1))))) }), m!("forwardInvocation:", |s, v: Id| -> () {}), m!("doesNotRecognizeSelector:", |s, q: Sel| -> () { eprintln!("{} doesn't know {}", name_of(s), sel_name(q)) }), m!("forwardingTargetForSelector:", |s, q: Sel| -> Id { 0 }),
        m!("valueForKey:", |s, k: Id| -> Id { value(s, &text(k)) }), m!("valueForKeyPath:", |s, k: Id| -> Id { text(k).split('.').fold(s, |o, k| msg![Id; o, "valueForKey:", ns(k) => Id]) }), m!("setValue:forKey:", |s, v: Id, k: Id| -> () { set_value(s, &text(k), v) }),
        m!("setValue:forKeyPath:", |s, v: Id, k: Id| -> () { let k = text(k); match k.rsplit_once('.') { Some((a, b)) => { let o = msg![Id; s, "valueForKeyPath:", ns(a) => Id]; msg![(); o, "setValue:forKey:", v => Id, ns(b) => Id] } None => set_value(s, &k, v) } }), m!("setValuesForKeysWithDictionary:", |s, d: Id| -> () { for (k, v) in pairs(d) { msg![(); s, "setValue:forKey:", v => Id, k => Id] } }),
        m!("addObserver:forKeyPath:options:context:", |s, o: Id, k: Id, f: usize, x: usize| -> () { watch(s, o, &text(k), x, f) }), m!("removeObserver:forKeyPath:", |s, o: Id, k: Id| -> () { let k = text(k); WATCH.lock().unwrap().retain(|w| !(w.0 == s && w.1 == o && w.2 == k)) }), m!("removeObserver:forKeyPath:context:", |s, o: Id, k: Id, x: usize| -> () { let k = text(k); WATCH.lock().unwrap().retain(|w| !(w.0 == s && w.1 == o && w.2 == k)) }),
        m!("observeValueForKeyPath:ofObject:change:context:", |s, k: Id, o: Id, c: Id, x: usize| -> () {}), m!("willChangeValueForKey:", |s, k: Id| -> () { changing(s, &text(k)) }), m!("didChangeValueForKey:", |s, k: Id| -> () { changed(s, &text(k)) }), m!("awakeFromNib", |s| -> () {}), m!("prepareForInterfaceBuilder", |s| -> () {}), m!("classForCoder", |s| -> Id { class_of(s) }),
    ];
    let meta: &[M] = &[
        m!("alloc", |c| -> Id { static Q: std::sync::OnceLock<(Sel, usize)> = std::sync::OnceLock::new(); let (q, f) = *Q.get_or_init(|| { let q = sel("allocWithZone:"); (q, method(class_of(named("NSObject").unwrap()), q).unwrap().0) }); if !info(c).is_some_and(|i| i.ours) && imp(c, q) != f { perform(c, q, 0, 0) } else { create(c, 0) } }), m!("allocWithZone:", |c, z: usize| -> Id { create(c, 0) }), m!("new", |c| -> Id { let o = msg![Id; c, "alloc"]; msg![Id; o, "init"] }), m!("class", |c| -> Id { c }), m!("superclass", |c| -> Id { info(c).map_or(0, |i| i.sup) }), m!("initialize", |c| -> () {}), m!("load", |c| -> () {}), m!("resolveInstanceMethod:", |c, s: Sel| -> bool { false }), m!("resolveClassMethod:", |c, s: Sel| -> bool { false }),
        m!("instancesRespondToSelector:", |c, s: Sel| -> bool { method(c, s).is_some() }), m!("instanceMethodForSelector:", |c, s: Sel| -> usize { find_in(c, s) }), m!("isSubclassOfClass:", |c, k: Id| -> bool { kind_of(c, k) }), m!("conformsToProtocol:", |c, p: usize| -> bool { conforms(c, p) }), m!("description", |c| -> Id { ns(info(c).map_or("", |i| &i.name)) }), m!("instanceMethodSignatureForSelector:", |c, q: Sel| -> Id { method(c, q).map_or(0, |m| autorelease(put("NSMethodSignature", Str(string(m.1))))) }),
        m!("retain", |c| -> Id { c }), m!("release", |c| -> () {}), m!("autorelease", |c| -> Id { c }), m!("copyWithZone:", |c, z: usize| -> Id { c }), m!("copy", |c| -> Id { c }), m!("version", |c| -> i64 { 0 }), m!("setVersion:", |c, v: i64| -> () {}), m!("hash", |c| -> usize { c >> 4 }), m!("isEqual:", |c, o: Id| -> bool { c == o }), m!("self", |c| -> Id { c }),
        m!("respondsToSelector:", |s, q: Sel| -> bool { answers(s, q) }), m!("isKindOfClass:", |s, c: Id| -> bool { kind_of(class_of(s), c) }), m!("performSelector:", |s, q: Sel| -> Id { perform(s, q, 0, 0) }), m!("performSelector:withObject:", |s, q: Sel, a: Id| -> Id { perform(s, q, a, 0) }), m!("performSelector:withObject:afterDelay:", |s, q: Sel, a: Id, t: f64| -> () { retain(a); crate::run::timer(t, 0., Box::new(move |_| { perform(s, q, a, 0); release(a); }), (s, q)); }), m!("methodForSelector:", |s, q: Sel| -> usize { imp(s, q) }), m!("performSelectorOnMainThread:withObject:waitUntilDone:", |s, q: Sel, a: Id, w: bool| -> () { crate::run::on_main(Box::new(move || { perform(s, q, a, 0); })) }),
        m!("cancelPreviousPerformRequestsWithTarget:", |c, t: Id| -> () { crate::run::cancel(t, 0) }), m!("cancelPreviousPerformRequestsWithTarget:selector:object:", |c, t: Id, s: Sel, o: Id| -> () { crate::run::cancel(t, s) }), m!("automaticallyNotifiesObserversForKey:", |c, k: Id| -> bool { true }), m!("keyPathsForValuesAffectingValueForKey:", |c, k: Id| -> Id { autorelease(new("NSSet")) }),
    ];
    class("NSObject", "", obj, meta);
    class("NSProxy", "", obj, meta); class("NSBlock", "NSObject", &[], &[]); class("Protocol", "NSObject", &[], &[]);
    class_with::<Str>("NSMethodSignature", "NSObject", &[m!("numberOfArguments", |s| -> usize { kinds(&own::<Str>(s).0).len().saturating_sub(1) }), m!("methodReturnType", |s| -> S { keep(kinds(&own::<Str>(s).0).first().map_or("v", |s| s)) }), m!("getArgumentTypeAtIndex:", |s, i: usize| -> S { keep(kinds(&own::<Str>(s).0).get(i + 1).map_or("@", |s| s)) }), m!("methodReturnLength", |s| -> usize { width(&own::<Str>(s).0, 0) })], &[m!("signatureWithObjCTypes:", |c, t: S| -> Id { autorelease(put("NSMethodSignature", Str(string(t)))) })]);
    class_with::<Inv>("NSInvocation", "NSObject", &[
        m!("target", |s| -> Id { own::<Inv>(s).r[0] }), m!("setTarget:", |s, t: Id| -> () { own::<Inv>(s).r[0] = t }), m!("selector", |s| -> Sel { own::<Inv>(s).r[1] }), m!("setSelector:", |s, t: Sel| -> () { own::<Inv>(s).r[1] = t }), m!("methodSignature", |s| -> Id { autorelease(put("NSMethodSignature", Str(own::<Inv>(s).sig.clone()))) }),
        m!("getArgument:atIndex:", |s, p: *mut u8, i: usize| -> () { let v = own::<Inv>(s); let (k, w) = (place(&v.sig, i), width(&v.sig, i + 1)); unsafe { std::ptr::copy_nonoverlapping(v.r[k..].as_ptr() as *const u8, p, w) } }), m!("setArgument:atIndex:", |s, p: *const u8, i: usize| -> () { let v = own::<Inv>(s); let (k, w) = (place(&v.sig, i), width(&v.sig, i + 1)); v.r[k] = 0; unsafe { std::ptr::copy_nonoverlapping(p, v.r[k..].as_mut_ptr() as *mut u8, w) } }),
        m!("getReturnValue:", |s, p: *mut u8| -> () { let v = own::<Inv>(s); let f = matches!(kinds(&v.sig).first().map(|s| s.as_str()), Some("d" | "f")); let x = if f { v.out.1 } else { v.out.0 }; unsafe { std::ptr::copy_nonoverlapping(&x as *const usize as *const u8, p, width(&v.sig, 0)) } }), m!("setReturnValue:", |s, p: *const u8| -> () { let v = own::<Inv>(s); let mut x = 0usize; unsafe { std::ptr::copy_nonoverlapping(p, &mut x as *mut usize as *mut u8, width(&v.sig, 0)) } v.out = (x, x) }),
        m!("retainArguments", |s| -> () { let v = own::<Inv>(s); if v.held.is_empty() { for (i, k) in kinds(&v.sig.clone()).iter().skip(1).enumerate() { if k.starts_with('@') { let p = place(&v.sig, i); v.held.push(retain(v.r[p])) } } } }), m!("invoke", |s| -> () { let v = own::<Inv>(s); let mut o = [0usize; 2]; unsafe { go(imp(v.r[0], v.r[1]), v.r.as_ptr(), o.as_mut_ptr()) } own::<Inv>(s).out = (o[0], o[1]) }), m!("invokeWithTarget:", |s, t: Id| -> () { own::<Inv>(s).r[0] = t; msg![(); s, "invoke"] }),
    ], &[m!("invocationWithMethodSignature:", |c, q: Id| -> Id { autorelease(put("NSInvocation", Inv { sig: own::<Str>(q).0.clone(), r: vec![0; 22], out: (0, 0), held: vec![] })) })]);
    crate::words::begin(); crate::lists::begin(); crate::system::begin();
    class_with::<Three>("NSNotification", "NSObject", &[m!("name", |s| -> Id { own::<Three>(s).0 }), m!("object", |s| -> Id { own::<Three>(s).1 }), m!("userInfo", |s| -> Id { own::<Three>(s).2 })], &[m!("notificationWithName:object:", |c, a: Id, b: Id| -> Id { autorelease(put::<Three>("NSNotification", (retain(a), retain(b), 0))) }), m!("notificationWithName:object:userInfo:", |c, a: Id, b: Id, d: Id| -> Id { autorelease(put::<Three>("NSNotification", (retain(a), retain(b), retain(d)))) })]);
    class("NSNotificationCenter", "NSObject", &[
        m!("addObserver:selector:name:object:", |s, o: Id, q: Sel, n: Id, f: Id| -> () { EARS.lock().unwrap().push(Ear { who: o, sel: q, block: 0, name: text(n), from: f }) }), m!("addObserver:selector:name:object:suspensionBehavior:", |s, o: Id, q: Sel, n: Id, f: Id, b: usize| -> () { msg![(); s, "addObserver:selector:name:object:", o => Id, q => Sel, n => Id, f => Id] }), m!("addObserverForName:object:queue:usingBlock:", |s, n: Id, f: Id, q: Id, b: Id| -> Id { let t = new("NSObject"); EARS.lock().unwrap().push(Ear { who: t, sel: 0, block: block_copy(b), name: text(n), from: f }); autorelease(retain(t)) }),
        m!("removeObserver:", |s, o: Id| -> () { EARS.lock().unwrap().retain(|e| e.who != o) }), m!("removeObserver:name:object:", |s, o: Id, n: Id, f: Id| -> () { let n = text(n); EARS.lock().unwrap().retain(|e| !(e.who == o && (n.is_empty() || e.name == n) && (f == 0 || e.from == f))) }), m!("postNotificationName:object:", |s, n: Id, o: Id| -> () { post(&text(n), o, 0) }), m!("postNotificationName:object:userInfo:", |s, n: Id, o: Id, u: Id| -> () { post(&text(n), o, u) }), m!("postNotificationName:object:userInfo:deliverImmediately:", |s, n: Id, o: Id, u: Id, d: bool| -> () { post(&text(n), o, u) }), m!("postNotification:", |s, n: Id| -> () { let v = own::<Three>(n); post(&text(v.0), v.1, v.2) }),
    ], &[m!("defaultCenter", |c| -> Id { single(c) })]); class("NSDistributedNotificationCenter", "NSNotificationCenter", &[], &[]);
    let _ = (os::UID, path::home, bytes);
}

// ---- values by their names, and who wants to know when they change
type Watcher = (Id, Id, String, usize, usize);
static WATCH: Mutex<Vec<Watcher>> = Mutex::new(vec![]);
type Done = HashMap<(usize, Sel), usize>;
static DONE: Mutex<Option<Done>> = Mutex::new(None);
fn up(k: &str) -> String { let mut c = k.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }
fn watch(s: Id, o: Id, k: &str, x: usize, f: usize) { WATCH.lock().unwrap().push((s, o, k.into(), x, f)); if f & 4 != 0 { tell(s, o, k, x, f & 1, None, false) } if !k.contains('.') { wrap(s, sel(&format!("set{}:", up(k)))) } }
/// Values as they were before a change that is under way.
static WERE: Mutex<Vec<(Id, String, Id)>> = Mutex::new(vec![]);
fn now_at(s: Id, k: &str) -> Id { let v = msg![Id; s, "valueForKeyPath:", ns(k) => Id]; if v != 0 { v } else { msg![Id; named("NSNull").unwrap(), "null"] } }
fn tell(s: Id, o: Id, k: &str, x: usize, how: usize, old: Option<Id>, prior: bool) {
    let mut l = vec![(ns("kind"), num(Num::I(1)))]; if how & 1 != 0 && !prior { l.push((ns("new"), now_at(s, k))) } if let Some(v) = old.filter(|_| how & 2 != 0) { l.push((ns("old"), v)) } if prior { l.push((ns("notificationIsPrior"), num(Num::B(true)))) }
    msg![(); o, "observeValueForKeyPath:ofObject:change:context:", ns(k) => Id, s => Id, dict(l) => Id, x => usize]
}
fn watchers(s: Id, k: &str) -> Vec<Watcher> { WATCH.lock().unwrap().iter().filter(|w| w.0 == s && w.2 == k).cloned().collect() }
pub fn changing(s: Id, k: &str) {
    let l = watchers(s, k); if l.is_empty() { return } let old = if l.iter().any(|w| w.4 & 2 != 0) { retain(now_at(s, k)) } else { 0 };
    WERE.lock().unwrap().push((s, k.into(), old)); for (s, o, k, x, f) in l { if f & 8 != 0 { tell(s, o, &k, x, f, (old != 0).then_some(old), true) } }
}
pub fn changed(s: Id, k: &str) {
    let old = { let mut l = WERE.lock().unwrap(); l.iter().rposition(|w| w.0 == s && w.1 == k).map(|i| l.remove(i).2) };
    for (s, o, k, x, f) in watchers(s, k) { if WATCH.lock().unwrap().iter().any(|w| w.0 == s && w.1 == o && w.2 == k) { tell(s, o, &k, x, f, old.filter(|v| *v != 0), false) } }
    if let Some(v) = old && v != 0 { autorelease(v); }
}
/// A setter somebody watches does what it did, then tells.
fn wrap(s: Id, q: Sel) {
    extern "sysv64" fn then(s: Id, q: Sel, a: usize, x: f64) {
        let mut c = class_of(s);
        let f = loop { if let Some(f) = DONE.lock().unwrap().as_ref().and_then(|d| d.get(&(c, q)).copied()) { break f } c = info(c).map_or(0, |i| i.sup); if c == 0 { return } };
        let f: extern "sysv64" fn(Id, Sel, usize, f64) = unsafe { std::mem::transmute(f) };
        let n = sel_name(q); let k = n[3..4].to_lowercase() + &n[4..n.len() - 1]; changing(s, &k); f(s, q, a, x); changed(s, &k)
    }
    let c = class_of(s);
    let Some((f, _)) = method(c, q) else { return };
    if f == then as *const () as usize { return }
    DONE.lock().unwrap().get_or_insert_default().insert((c, q), f);
    let g: extern "sysv64" fn(usize, Sel, usize, S) -> usize = unsafe { std::mem::transmute(crate::find("_class_replaceMethod").unwrap()) };
    g(c, q, then as *const () as usize, std::ptr::null());
}
fn value(s: Id, k: &str) -> Id {
    if k.is_empty() { return 0 }
    for n in [k.to_string(), format!("is{}", up(k)), format!("get{}", up(k))] {
        let q = sel(&n);
        if let Some((f, t)) = method(class_of(s), q) { if let Some(g) = given(f) { use crate::geo::{Rect, Two}; macro_rules! say { ($t:ty) => { { let f: extern "sysv64" fn(Id, Sel) -> $t = unsafe { std::mem::transmute(f) }; f(s, q) } } } match g { "bool" => return num(Num::B(say!(bool))), "f64" => return num(Num::F(say!(f64))), "f32" => return num(Num::F(say!(f32) as f64)), "i64" => return num(Num::I(say!(i64))), "i32" => return num(Num::I(say!(i32) as i64)), "u32" => return num(Num::I(say!(u32) as i64)), "u64" | "usize" => return num(Num::U(say!(u64))), "Rect" => { let r = say!(Rect); return msg![Id; named("NSValue").unwrap(), "valueWithRect:", r => Rect] } "Two" => { let p = say!(Two); let c = named("NSValue").unwrap(); return if k.ends_with("ize") { msg![Id; c, "valueWithSize:", p => Two] } else { msg![Id; c, "valueWithPoint:", p => Two] } } _ => {} } } return match kinds(&string(t)).first().and_then(|t| t.chars().next()) {
            Some('d') => { let f: extern "sysv64" fn(Id, Sel) -> f64 = unsafe { std::mem::transmute(f) }; num(Num::F(f(s, q))) } Some('f') => { let f: extern "sysv64" fn(Id, Sel) -> f32 = unsafe { std::mem::transmute(f) }; num(Num::F(f(s, q) as f64)) }
            Some(t @ ('c' | 'B' | 'C' | 'i' | 's' | 'I' | 'S' | 'q' | 'Q' | 'l' | 'L')) => { let f: extern "sysv64" fn(Id, Sel) -> i64 = unsafe { std::mem::transmute(f) }; let v = f(s, q); num(match t { 'B' | 'c' => Num::B(v & 255 != 0), 'i' | 'l' => Num::I(v as i32 as i64), 'I' | 'L' => Num::I(v as u32 as i64), _ => Num::I(v) }) }
            _ => perform(s, q, 0, 0),
        } }
    }
    ivar(s, k).map_or(0, |(p, t)| unsafe { match t { 'd' => num(Num::F(*(p as *const f64))), 'f' => num(Num::F(*(p as *const f32) as f64)), 'B' | 'c' => num(Num::B(*(p as *const u8) != 0)), 'i' => num(Num::I(*(p as *const i32) as i64)), 'q' | 'Q' => num(Num::I(*(p as *const i64))), _ => *(p as *const Id) } })
}
fn ivar(s: Id, k: &str) -> Option<(usize, char)> { let mut c = class_of(s); while let Some(i) = info(c) { for n in [format!("_{k}"), format!("_is{}", up(k)), k.to_string()] { if let Some((at, t)) = i.ivars.read().unwrap().get(&n) { return Some((s + at, string(*t).chars().next().unwrap_or('@'))) } } c = i.sup } None }
fn set_value(s: Id, k: &str, v: Id) {
    if k.is_empty() { return }
    let q = sel(&format!("set{}:", up(k)));
    let (f, i) = (|| msg![f64; v, "doubleValue"], || msg![i64; v, "integerValue"]);
    if let Some((g, t)) = method(class_of(s), q) { match kinds(&string(t)).get(3).and_then(|t| t.chars().next()) {
        Some('d') => { let g: extern "sysv64" fn(Id, Sel, f64) = unsafe { std::mem::transmute(g) }; g(s, q, f()) } Some('f') => { let g: extern "sysv64" fn(Id, Sel, f32) = unsafe { std::mem::transmute(g) }; g(s, q, f() as f32) }
        Some('c' | 'B' | 'C' | 'i' | 's' | 'I' | 'S' | 'q' | 'Q' | 'l' | 'L') => { let g: extern "sysv64" fn(Id, Sel, i64) = unsafe { std::mem::transmute(g) }; g(s, q, i()) } _ => { perform(s, q, v, 0); }
    } return }
    match ivar(s, k) { Some((p, t)) => { unsafe { match t { 'd' => *(p as *mut f64) = f(), 'f' => *(p as *mut f32) = f() as f32, 'B' | 'c' => *(p as *mut bool) = i() != 0, 'i' => *(p as *mut i32) = i() as i32, 'q' | 'Q' => *(p as *mut i64) = i(), _ => { let o = *(p as *const Id); *(p as *mut Id) = retain(v); release(o) } } } changed(s, k) } None => { perform(s, q, v, 0); } }
}
