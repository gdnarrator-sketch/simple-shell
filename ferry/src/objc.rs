//! Objects: classes, messages, counting who holds what. Our own, in the shape programs for the Mac are built for.
use crate::c::{self, S, T, keep, string};
use crate::macho::Image;
use crate::{mem, table};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, RwLock, atomic::{AtomicU32, AtomicUsize, Ordering::*}};

pub type Id = usize;
pub type Sel = usize;
pub const NO: Id = 0;
/// A class as programs bring it: 40 bytes, the last word leads to what the compiler wrote down.
#[repr(C)] pub struct Class { pub isa: usize, pub sup: usize, cache: usize, mask: usize, pub data: usize }
/// A quick way to spread addresses over a table; they come from us, so nobody can choose them badly on purpose.
#[derive(Default, Clone, Copy)] pub struct Quick(u64);
impl std::hash::Hasher for Quick { fn finish(&self) -> u64 { self.0 ^ self.0 >> 29 } fn write(&mut self, b: &[u8]) { for x in b { self.write_u64(*x as u64) } } fn write_u64(&mut self, n: u64) { self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15) } fn write_usize(&mut self, n: usize) { self.write_u64(n as u64) } }
pub type Map<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Quick>>;
pub struct Info { pub name: String, pub sup: usize, pub meta: bool, pub size: usize, pub methods: RwLock<Map<Sel, (usize, S)>>, pub ivars: RwLock<HashMap<String, (usize, S)>>, pub props: RwLock<Vec<(String, S)>>, pub protos: RwLock<Vec<usize>>, pub make: Option<fn() -> usize>, pub drop: Option<fn(usize)>, pub awake: AtomicU32, pub ours: bool, pub ghost: bool }
unsafe impl Send for Info {} unsafe impl Sync for Info {}
static INFO: RwLock<Option<Map<usize, &'static Info>>> = RwLock::new(None);
static NAMES: RwLock<Option<HashMap<String, usize>>> = RwLock::new(None);
static SELS: RwLock<Option<HashMap<&'static str, Sel>>> = RwLock::new(None);
pub fn sel(n: &str) -> Sel {
    if let Some(s) = SELS.read().unwrap().as_ref().and_then(|m| m.get(n)) { return *s }
    let mut w = SELS.write().unwrap();
    let m = w.get_or_insert_default();
    if let Some(s) = m.get(n) { return *s }
    let p = std::ffi::CString::new(n).unwrap().into_raw();
    m.insert(unsafe { std::str::from_utf8_unchecked(std::ffi::CStr::from_ptr(p).to_bytes()) }, p as usize);
    p as usize
}
pub fn sel_name<'a>(s: Sel) -> &'a str { if s == 0 { "" } else { std::str::from_utf8(c::bytes(s as S)).unwrap_or("?") } }
pub fn info(c: usize) -> Option<&'static Info> { INFO.read().unwrap().as_ref().and_then(|m| m.get(&c).copied()) }
fn note(c: usize, i: Info) -> &'static Info { let i: &'static Info = Box::leak(Box::new(i)); if !i.meta { NAMES.write().unwrap().get_or_insert_default().insert(i.name.clone(), c); } INFO.write().unwrap().get_or_insert_default().insert(c, i); i }
pub fn class_of(o: Id) -> usize { if o == 0 { 0 } else { unsafe { *(o as *const usize) } } }
pub fn named(n: &str) -> Option<usize> { NAMES.read().unwrap().as_ref().and_then(|m| m.get(n).copied()) }
pub fn is_class(o: Id) -> bool { info(o).is_some() }
pub fn kind_of(mut c: usize, k: usize) -> bool { while c != 0 { if c == k { return true } c = info(c).map_or(0, |i| i.sup) } false }
pub fn is(o: Id, n: &str) -> bool { o != 0 && named(n).is_some_and(|k| kind_of(class_of(o), k)) }
pub fn name_of(o: Id) -> String { info(class_of(o)).map_or_else(|| crate::fall::place_of(class_of(o)), |i| i.name.clone()) }

// ---- making classes
pub type M = (&'static str, usize);
/// What methods of ours give back, for whoever asks for a thing by its name.
static GIVES: RwLock<Option<HashMap<usize, &'static str>>> = RwLock::new(None);
pub fn gives(f: usize, t: &'static str) { if !matches!(t, "Id" | "()") { GIVES.write().unwrap().get_or_insert_default().insert(f, t); } }
pub fn given(f: usize) -> Option<&'static str> { GIVES.read().unwrap().as_ref().and_then(|g| g.get(&f).copied()) }
/// One method: `m!("name:", |this, a: Id| -> Id { … })`.
#[macro_export]
macro_rules! m { ($s:literal, |$t:ident $(, $a:ident : $y:ty)* $(,)?| -> $r:ty $b:block) => { { #[allow(unused_variables)] extern "sysv64" fn f($t: $crate::objc::Id, sel_: usize $(, $a: $y)*) -> $r $b $crate::objc::gives(f as *const () as usize, stringify!($r)); ($s, f as *const () as usize) } } }
/// Sends a message: `msg![f64; object, "name:", value: Id]`.
#[macro_export]
macro_rules! msg { ($r:ty; $o:expr, $s:literal $(, $v:expr => $y:ty)* $(,)?) => { { static SEL: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); let s = *SEL.get_or_init(|| $crate::objc::sel($s)); let o: usize = $o; if o == 0 { unsafe { std::mem::zeroed::<$r>() } } else { let f: extern "sysv64" fn(usize, usize $(, $y)*) -> $r = unsafe { std::mem::transmute($crate::objc::imp(o, s)) }; f(o, s $(, $v)*) } } } }
fn make_class(n: &str, sup: usize, size: usize, make: Option<fn() -> usize>, drop: Option<fn(usize)>, inst: &[M], meta: &[M], ours: bool, ghost: bool) -> usize {
    let c = named(n).unwrap_or_else(|| Box::into_raw(Box::new([0usize; 16])) as usize);
    let k = Box::into_raw(Box::new([0usize; 16])) as usize;
    let root = if sup == 0 { k } else { let mut r = sup; while let Some(i) = info(r) && i.sup != 0 { r = i.sup } class_of(r) };
    let (ms, mk) = if sup == 0 { (c, None) } else { (class_of(sup), info(sup)) };
    unsafe { *(k as *mut Class) = Class { isa: root, sup: ms, cache: 0, mask: 0, data: 0 }; *(c as *mut Class) = Class { isa: k, sup, cache: 0, mask: 0, data: 0 } }
    let size = size.max(mk.map_or(8, |i| i.size));
    let t = |l: &[M]| RwLock::new(l.iter().map(|(n, f)| (sel(n), (*f, guess(n)))).collect::<Map<_, _>>());
    let (make, drop) = (make.or(mk.and_then(|i| i.make)), drop.or(mk.and_then(|i| i.drop)));
    note(c, Info { name: n.into(), sup, meta: false, size, methods: t(inst), ivars: Default::default(), props: Default::default(), protos: Default::default(), make, drop, awake: 2.into(), ours, ghost });
    note(k, Info { name: n.into(), sup: ms, meta: true, size: 40, methods: t(meta), ivars: Default::default(), props: Default::default(), protos: Default::default(), make: None, drop: None, awake: 2.into(), ours, ghost });
    c
}
/// What a method takes, as far as its name tells.
fn guess(n: &str) -> S { keep(&format!("@@:{}", "@".repeat(n.matches(':').count()))) }
/// A class of ours. Beside its class word each object has one word that leads to what we keep for it.
pub fn class(n: &str, sup: &str, inst: &[M], meta: &[M]) -> usize { let s = if sup.is_empty() { 0 } else { named(sup).unwrap_or_else(|| panic!("{sup}")) }; make_class(n, s, if sup.is_empty() { 8 } else { 16 }, None, None, inst, meta, true, false) }
pub fn class_with<D: Default + 'static>(n: &str, sup: &str, inst: &[M], meta: &[M]) -> usize {
    fn mk<D: Default>() -> usize { Box::into_raw(Box::<D>::default()) as usize } fn dr<D>(p: usize) { unsafe { drop(Box::from_raw(p as *mut D)) } }
    make_class(n, named(sup).unwrap_or_else(|| panic!("{sup}")), 16, Some(mk::<D>), Some(dr::<D>), inst, meta, true, false)
}
/// More methods for a class that is there.
pub fn extend(n: &str, inst: &[M], meta: &[M]) { let c = named(n).unwrap(); for (c, l) in [(c, inst), (class_of(c), meta)] { let i = info(c).unwrap(); for (s, f) in l { i.methods.write().unwrap().insert(sel(s), (*f, guess(s))); } } forget() }
pub static WISHES: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Notes, once, what a program asked for that isn't there.
pub fn wish(s: String) { let mut w = WISHES.lock().unwrap(); if !w.contains(&s) { if std::env::var_os("FERRY_TELL").is_some() { eprintln!("ferry: no {s}") } w.push(s) } }
/// A class the layer doesn't have: an empty one takes its place, so that the rest can go on.
pub fn ghost(n: &str) -> usize { if let Some(c) = named(n) { return c } wish(format!("class {n}")); make_class(n, named("NSObject").unwrap(), 16, None, None, &[], &[], true, true) }
/// What our objects keep.
/// Classes of a program's own below those that macOS keeps abstract, such as texts and lists. Their objects have nothing of ours in them: what they hold is asked of them.
static ALIEN: [AtomicUsize; 512] = [const { AtomicUsize::new(0) }; 512]; static ALIENS: AtomicUsize = AtomicUsize::new(0);
const OPEN: [&str; 15] = ["NSEnumerator", "NSString", "NSMutableString", "NSArray", "NSMutableArray", "NSDictionary", "NSMutableDictionary", "NSSet", "NSMutableSet", "NSData", "NSMutableData", "NSNumber", "NSDate", "NSOrderedSet", "NSCharacterSet"];
pub fn alien(c: usize) -> bool { let mut i = c >> 4 & 511; loop { match ALIEN[i].load(Relaxed) { 0 => return false, x if x == c => return true, _ => i = (i + 1) & 511 } } }
fn make_alien(c: usize) { if alien(c) || ALIENS.load(Relaxed) > 400 { return } let mut i = c >> 4 & 511; while ALIEN[i].load(Relaxed) != 0 { i = (i + 1) & 511 } ALIEN[i].store(c, Relaxed); ALIENS.fetch_add(1, Relaxed); }
/// The same thing as an object of ours.
pub fn solid(o: Id) -> Id { if ALIENS.load(Relaxed) == 0 || !alien(class_of(o)) { o } else { crate::base::copied(o) } }
pub fn own<'a, D>(o: Id) -> &'a mut D { let o = if ALIENS.load(Relaxed) == 0 { o } else { solid(o) }; unsafe { &mut *(*((o + 8) as *const usize) as *mut D) } }

// ---- classes a program brings along
unsafe fn r<X: Copy>(p: usize) -> X { unsafe { (p as *const X).read_unaligned() } }
unsafe fn methods(l: usize) -> Vec<(Sel, usize, S)> { unsafe {
    if l == 0 { return vec![] }
    let (e, n): (u32, u32) = (r(l), r(l + 4));
    (0..n as usize).map(|i| if e >> 31 != 0 {
        let p = l + 8 + i * 12; let at = |k: usize| (p + k).wrapping_add_signed(r::<i32>(p + k) as isize);
        (sel(&string(if e >> 30 & 1 != 0 { at(0) as S } else { r::<usize>(at(0)) as S })), at(8), at(4) as S)
    } else { let p = l + 8 + i * (e & 0xfffc) as usize; (sel(&string(r::<usize>(p) as S)), r(p + 16), r::<usize>(p + 8) as S) }).collect()
} }
unsafe fn props(l: usize) -> Vec<(String, S)> { unsafe { if l == 0 { return vec![] } let (e, n): (u32, u32) = (r(l), r(l + 4)); (0..n as usize).map(|i| { let p = l + 8 + i * e as usize; (string(r::<usize>(p) as S), r::<usize>(p + 8) as S) }).collect() } }
unsafe fn protos(l: usize) -> Vec<usize> { unsafe { if l == 0 { vec![] } else { (0..r::<usize>(l)).map(|i| r(l + 8 + i * 8)).collect() } } }
unsafe fn add_class(c: usize) { unsafe {
    if info(c).is_some() { return }
    let class = c;
    let k: &Class = &*(c as *const Class);
    if k.sup != 0 && info(k.sup).is_none() { add_class(k.sup) }
    for meta in [false, true] {
        let c = if meta { class_of(c) } else { c };
        let k = &mut *(c as *mut Class);
        // made for macOS before 10.14.4, whose Objective-C knew only the older mark of Swift; the class says itself which it is
        if k.data & 3 == 1 && !meta && r::<u32>(c + 40) & 1 == 0 { k.data ^= 3 }
        let ro = k.data & !7;
        let (start, mut size): (u32, u32) = (r(ro + 4), r(ro + 8));
        let up = info(k.sup); let other = !meta && (alien(k.sup) || up.is_some_and(|u| u.ours && OPEN.contains(&u.name.as_str()))); if other { make_alien(c) } let below = if other && !alien(k.sup) { 8 } else { up.map_or(0, |u| u.size as u32) };
        let iv: usize = r(ro + 48);
        let mut ivars = HashMap::new();
        if !meta {
            // the class above may be larger here than where the program was made
            let grow = below.saturating_sub(start).next_multiple_of(16);
            size += grow;
            // Swift works out the places of a class's parts from what is written here, when it couldn't before
            if grow != 0 && k.data & 3 != 0 && r::<u32>(ro) & 64 != 0 { *((ro + 4) as *mut u32) = start + grow; *((ro + 8) as *mut u32) = size }
            if iv != 0 { let (e, n): (u32, u32) = (r(iv), r(iv + 4)); for i in 0..n as usize { let p = iv + 8 + i * e as usize; let o: usize = r(p); if o == 0 { continue } let at = r::<u32>(o) + grow; if grow != 0 { if std::env::var_os("FERRY_CLASSES").is_some() { eprintln!("grow {} under {}: {start} {grow}", string(r::<usize>(ro + 24) as S), up.as_ref().map_or("", |u| &u.name)) } (o as *mut u32).write_unaligned(at) } ivars.insert(string(r::<usize>(p + 8) as S), (at as usize, r::<usize>(p + 16) as S)); } }
        } else { k.isa = { let mut t = c; while let Some(i) = info(t) && i.sup != 0 { t = i.sup } let mut b = k.sup; while let Some(i) = info(b) && i.meta { let n = named(&i.name).unwrap(); if info(n).unwrap().sup == 0 { return_root(&mut t, class_of(n)); break } b = i.sup } t } }
        note(c, Info { name: own_name(if meta { class } else { c }, ro), sup: k.sup, meta, size: size as usize, methods: RwLock::new(methods(r(ro + 32)).into_iter().map(|(s, f, t)| (s, (f, t))).collect()), ivars: RwLock::new(ivars), props: RwLock::new(props(r(ro + 64))), protos: RwLock::new(protos(r(ro + 40))), make: up.filter(|_| !meta && !other).and_then(|u| u.make), drop: up.filter(|_| !meta && !other).and_then(|u| u.drop), awake: 0.into(), ours: false, ghost: false });
    }
} }
/// Takes down a class's size and parts once more, after Swift has worked them out.
unsafe fn fresh(c: usize) { unsafe { let Some(i) = info(c) else { return }; let ro = (*(c as *const Class)).data & !7; let size = r::<u32>(ro + 8) as usize; if size > i.size { *(&raw const i.size as *mut usize) = size } let iv: usize = r(ro + 48); if iv != 0 { let (e, n): (u32, u32) = (r(iv), r(iv + 4)); let mut t = i.ivars.write().unwrap(); for k in 0..n as usize { let p = iv + 8 + k * e as usize; let o: usize = r(p); if o != 0 { t.insert(string(r::<usize>(p + 8) as S), (r::<u32>(o) as usize, r::<usize>(p + 16) as S)); } } } } }
fn return_root(t: &mut usize, r: usize) { *t = r }
/// Called for each part of a program once it is tied together: selectors, classes, categories, `+load`.
/// Lists and numbers that the compiler wrote into the program ready-made. They keep their place and get the insides that ours have.
fn literals(i: &Image) {
    use crate::base::{Num, new, put, set};
    let become_ = |at: usize, o: Id| unsafe { *(at as *mut usize) = *(o as *const usize); *((at + 8) as *mut usize) = *((o + 8) as *const usize) };
    let all = |n: &str, w: usize| -> Vec<usize> { i.sec(n).map_or(vec![], |(a, s)| (0..s / w).map(|k| a + k * w).collect()) };
    let word = |a: usize| unsafe { *(a as *const usize) };
    for a in all("__objc_intobj", 24) { become_(a, put("NSNumber", Num::I(word(a + 16) as i64))) }
    for a in all("__objc_floatobj", 16) { become_(a, put("NSNumber", Num::F(f32::from_bits(word(a + 8) as u32) as f64))) }
    for a in all("__objc_doubleobj", 16) { become_(a, put("NSNumber", Num::F(f64::from_bits(word(a + 8) as u64)))) }
    for a in all("__objc_arrayobj", 24) { let (n, p) = (word(a + 8), word(a + 16)); become_(a, put("NSArray", (0..n).map(|k| word(p + 8 * k)).collect::<Vec<Id>>())) }
    let mut later = vec![];
    for a in all("__objc_dictobj", 40) { later.push((a, word(a + 16), word(a + 24), word(a + 32))); }
    for (a, ..) in &later { become_(*a, new("NSDictionary")) }
    for (a, n, k, v) in later { for j in 0..n { set(a, word(k + 8 * j), word(v + 8 * j)) } }
}
pub fn bring(i: &Image) {
    literals(i);
    let list = |n: &str| -> Vec<usize> { i.sec(n).map_or(vec![], |(a, s)| (0..s / 8).map(|k| a + k * 8).collect()) };
    unsafe {
        for p in list("__objc_selrefs") { let s: usize = r(p); *(p as *mut usize) = sel(&string(s as S)) }
        for l in [list("__objc_protolist"), list("__objc_protorefs")] { for p in l { let o: usize = r(p); let n = string(r::<usize>(o + 8) as S); let mut t = PROTOS.write().unwrap(); let q = *t.get_or_insert_default().entry(n).or_insert(o); *(p as *mut usize) = q; if r::<usize>(q) == 0 { *(q as *mut usize) = named("Protocol").unwrap_or(0) } } }
        let cs: Vec<usize> = list("__objc_classlist").into_iter().map(|p| r(p)).collect();
        for c in &cs { add_class(*c) }
        let cats: Vec<usize> = list("__objc_catlist").into_iter().chain(list("__objc_nlcatlist")).map(|p| r(p)).collect();
        for c in &cats {
            let k: usize = r(c + 8);
            let Some(ki) = info(k) else { continue };
            for (o, t) in [(16, ki), (24, info(class_of(k)).unwrap())] { let mut m = t.methods.write().unwrap(); for (s, f, y) in methods(r(c + o)) { m.insert(s, (f, y)); } }
            ki.protos.write().unwrap().extend(protos(r(c + 32))); ki.props.write().unwrap().extend(props(r(c + 40)));
        }
        forget();
        let load = sel("load");
        for c in list("__objc_nlclslist").into_iter().map(|p| r::<usize>(p)) { if let Some(f) = info(class_of(c)).and_then(|i| i.methods.read().unwrap().get(&load).copied()) { let f: extern "sysv64" fn(usize, usize) = std::mem::transmute(f.0); f(c, load) } }
        for c in list("__objc_nlcatlist").into_iter().map(|p| r::<usize>(p)) { for (s, f, _) in methods(r(c + 24)) { if s == load { let f: extern "sysv64" fn(usize, usize) = std::mem::transmute(f); f(r(c + 8), load) } } }
    }
}
static PROTOS: RwLock<Option<HashMap<String, usize>>> = RwLock::new(None);

// ---- messages
/// What was found before: a table anybody may read while it is written to, because each entry is whole from the start.
static CACHE: [AtomicUsize; 8192] = [const { AtomicUsize::new(0) }; 8192];
#[repr(C)] struct Hit { class: usize, sel: usize, imp: usize }
fn forget() { for c in &CACHE { c.store(0, Release) } }
pub fn method(mut c: usize, s: Sel) -> Option<(usize, S)> { while let Some(i) = info(c) { if let Some(m) = i.methods.read().unwrap().get(&s) { return Some(*m) } c = i.sup } None }
fn awaken(c: usize) {
    let Some(mut i) = info(c) else { return };
    let mut c = c;
    if i.meta { let Some(n) = meta_class(c) else { return }; c = n; i = info(c).unwrap() }
    if i.awake.load(Acquire) != 0 { return }
    if i.sup != 0 { awaken(i.sup) }
    if i.awake.compare_exchange(0, 1, AcqRel, Acquire).is_err() { return }
    // a Swift class whose parts aren't known until it runs says so, and how to find out
    if !i.ours { unsafe { let ro = (*(c as *const Class)).data & !7; if (*(c as *const Class)).data & 3 != 0 && r::<u32>(ro) & 64 != 0 { let f: usize = r(ro + 72); if f != 0 { let f: extern "sysv64" fn(usize, usize) -> usize = std::mem::transmute(f); f(c, 0); } fresh(c) } } }
    let s = sel("initialize");
    if let Some((f, _)) = method(class_of(c), s) { let f: extern "sysv64" fn(usize, usize) = unsafe { std::mem::transmute(f) }; f(c, s) }
    i.awake.store(2, Release)
}
fn meta_class(k: usize) -> Option<usize> { named(&info(k)?.name).filter(|c| class_of(*c) == k) }
pub extern "sysv64" fn find_in(c: usize, s: Sel) -> usize { let h = CACHE[slot(c, s)].load(Acquire); if h != 0 { let h = unsafe { &*(h as *const Hit) }; if h.class == c && h.sel == s { return h.imp } } find_slow(c, s) }
fn find_slow(c: usize, s: Sel) -> usize {
    awaken(c);
    let f = match method(c, s) {
        Some(m) => m.0,
        None => {
            // the program may want to make it now
            let meta = info(c).is_some_and(|i| i.meta);
            let on = if meta { meta_class(c).unwrap_or(0) } else { c };
            let ask = sel(if meta { "resolveClassMethod:" } else { "resolveInstanceMethod:" });
            let yes = on != 0 && method(class_of(on), ask).is_some_and(|f| { let f: extern "sysv64" fn(usize, usize, usize) -> bool = unsafe { std::mem::transmute(f.0) }; f(on, ask, s) });
            match if yes { method(c, s) } else { None } { Some(m) => m.0, None => return unknown as *const () as usize }
        }
    };
    if let Some(l) = TALK.get_or_init(|| std::env::var("FERRY_TALK").ok()) { let i = info(c).unwrap(); let t = format!("{}[{} {}]", if i.meta { '+' } else { '-' }, i.name, sel_name(s)); if l.split(',').any(|k| t.contains(k)) { eprintln!("{t}") } return f }
    let h = Box::into_raw(Box::new(Hit { class: c, sel: s, imp: f })) as usize;
    CACHE[slot(c, s)].store(h, Release);
    f
}
/// For looking for mistakes: every message with one of these words in it is told.
static TALK: OnceLock<Option<String>> = OnceLock::new();
fn slot(c: usize, s: Sel) -> usize { (c >> 4 ^ s >> 1 ^ s >> 9) & 8191 }
/// `initWithFrame:` as our own class has it, past what a program put over it: one way to begin must not lead to another that the program left out.
pub fn framed(o: Id, f: crate::geo::Rect) -> Id { let mut c = class_of(o); while let Some(i) = info(c) && !i.ours { c = i.sup } let s = sel("initWithFrame:"); let g: extern "sysv64" fn(Id, Sel, crate::geo::Rect) -> Id = unsafe { std::mem::transmute(find_in(c, s)) }; g(o, s, f) }
pub fn imp(o: Id, s: Sel) -> usize { find_in(class_of(o), s) }
/// Whether the program itself wrote what an object does when asked this.
pub fn theirs(o: Id, n: &str) -> bool { let s = sel(n); let mut c = class_of(o); while let Some(i) = info(c) { if i.methods.read().unwrap().contains_key(&s) { return !i.ours } c = i.sup } false }
pub fn answers(o: Id, s: Sel) -> bool { if !there(o) { return false } let c = class_of(o); method(c, s).is_some() || (find_in(c, s) != unknown as *const () as usize) }
macro_rules! sender { ($name:ident, $me:literal, $sel:literal, $($pre:literal),*) => {
    #[unsafe(naked)]
    pub unsafe extern "sysv64" fn $name() { core::arch::naked_asm!(
        $($pre,)*
        concat!("test ", $me, ", ", $me), "jz 5f",
        concat!("mov r10, [", $me, "]"), "4:",
        "mov r11, r10", "shr r11, 4", "push rax", concat!("mov rax, ", $sel), "shr rax, 1", "xor r11, rax", "shr rax, 8", "xor r11, rax", "pop rax", "and r11d, 8191",
        "push rbx", "lea rbx, [rip + {cache}]", "mov r11, [rbx + r11*8]", "pop rbx",
        "test r11, r11", "jz 2f", "cmp [r11], r10", "jne 2f", concat!("cmp [r11+8], ", $sel), "jne 2f", "jmp [r11+16]",
        "2:", "push rbp", "mov rbp, rsp", "push rax", "push r10", "push r9", "push r8", "push rcx", "push rdx", "push rsi", "push rdi", "sub rsp, 128",
        "movaps [rsp], xmm0", "movaps [rsp+16], xmm1", "movaps [rsp+32], xmm2", "movaps [rsp+48], xmm3", "movaps [rsp+64], xmm4", "movaps [rsp+80], xmm5", "movaps [rsp+96], xmm6", "movaps [rsp+112], xmm7",
        concat!("mov rsi, ", $sel), "mov rdi, r10", "call {find}", "mov r11, rax",
        "movaps xmm0, [rsp]", "movaps xmm1, [rsp+16]", "movaps xmm2, [rsp+32]", "movaps xmm3, [rsp+48]", "movaps xmm4, [rsp+64]", "movaps xmm5, [rsp+80]", "movaps xmm6, [rsp+96]", "movaps xmm7, [rsp+112]",
        "add rsp, 128", "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop r8", "pop r9", "pop r10", "pop rax", "pop rbp", "jmp r11",
        "5:", "xor eax, eax", "xor edx, edx", "xorps xmm0, xmm0", "xorps xmm1, xmm1", "ret",
        cache = sym CACHE, find = sym find_in) }
} }
sender!(send, "rdi", "rsi", "nop");
sender!(send_stret, "rsi", "rdx", "nop");
// a message to what the class above does: first word the object, second the class
sender!(send_super, "rdi", "rsi", "mov r10, [rdi+8]", "mov r10, [r10+8]", "mov rdi, [rdi]", "jmp 4f");
sender!(send_super_up, "rdi", "rsi", "mov r10, [rdi+8]", "mov rdi, [rdi]", "jmp 4f");
sender!(send_super_stret, "rsi", "rdx", "mov r10, [rsi+8]", "mov r10, [r10+8]", "mov rsi, [rsi]", "jmp 4f");

/// A message nobody knows. Objects of the program may pass it on; for ours, `setColor:` and `color` simply keep what they are given.
#[unsafe(naked)]
pub unsafe extern "sysv64" fn unknown() { core::arch::naked_asm!("push rbp", "mov rbp, rsp", "sub rsp, 192", "mov [rsp], rdi", "mov [rsp+8], rsi", "mov [rsp+16], rdx", "mov [rsp+24], rcx", "mov [rsp+32], r8", "mov [rsp+40], r9", "movaps [rsp+48], xmm0", "movaps [rsp+64], xmm1", "movaps [rsp+80], xmm2", "movaps [rsp+96], xmm3", "movaps [rsp+112], xmm4", "movaps [rsp+128], xmm5", "movaps [rsp+144], xmm6", "movaps [rsp+160], xmm7", "mov rdi, rsp", "call {f}", "mov r11, rax", "mov rdi, [rsp]", "mov rsi, [rsp+8]", "mov rdx, [rsp+16]", "mov rcx, [rsp+24]", "mov r8, [rsp+32]", "mov r9, [rsp+40]", "movaps xmm0, [rsp+48]", "movaps xmm1, [rsp+64]", "movaps xmm2, [rsp+80]", "movaps xmm3, [rsp+96]", "movaps xmm4, [rsp+112]", "movaps xmm5, [rsp+128]", "movaps xmm6, [rsp+144]", "movaps xmm7, [rsp+160]", "test r11, r11", "jnz 2f", "mov rax, [rsp]", "mov rdx, [rsp+16]", "leave", "ret", "2:", "leave", "jmp r11", f = sym unknown_) }
static KEPT: Mutex<Option<HashMap<(Id, String), [usize; 3]>>> = Mutex::new(None);
pub fn forget_object(o: Id) { if let Some(m) = KEPT.lock().unwrap().as_mut() && !m.is_empty() { m.retain(|k, _| k.0 != o) } }
extern "sysv64" fn unknown_(r: &mut [usize; 22]) -> usize {
    let (me, s) = (r[0], r[1]);
    let n = sel_name(s).to_string();
    let c = class_of(me);
    // passed on to somebody else?
    let fw = sel("forwardingTargetForSelector:");
    if let Some((f, _)) = method(c, fw) { let f: extern "sysv64" fn(Id, Sel, Sel) -> Id = unsafe { std::mem::transmute(f) }; let t = f(me, fw, s); if t != 0 && t != me { r[0] = t; return imp(t, s) } }
    let (ms, fi) = (sel("methodSignatureForSelector:"), sel("forwardInvocation:"));
    if let (Some((f, _)), Some((g, _))) = (method(c, ms), method(c, fi)) && crate::base::forwards(f, g) {
        let f: extern "sysv64" fn(Id, Sel, Sel) -> Id = unsafe { std::mem::transmute(f) }; let g: extern "sysv64" fn(Id, Sel, Id) = unsafe { std::mem::transmute(g) };
        let q = f(me, ms, s);
        if q != 0 { let v = crate::base::invocation(q, r); g(me, fi, v); let out = crate::base::invocation_result(v); r[0] = out.0; r[6] = out.1; return 0 }
    }
    let on = info(c);
    wish(format!("{}[{} {n}]", if on.is_some_and(|i| i.meta) { '+' } else { '-' }, on.map_or_else(|| crate::fall::place_of(c), |i| i.name.clone())));
    let mut k = KEPT.lock().unwrap(); let k = k.get_or_insert_default();
    if let Some(p) = n.strip_prefix("set").and_then(|p| p.strip_suffix(':')).filter(|p| !p.contains(':')) { let mut p = p.to_string(); if let Some(f) = p.get_mut(..1) { f.make_ascii_lowercase() } k.insert((me, p), [r[2], r[6], r[7]]); r[0] = 0; return 0 }
    let base = n.strip_prefix("is").filter(|b| b.starts_with(|c: char| c.is_uppercase())).map(|b| b[..1].to_lowercase() + &b[1..]);
    let v = k.get(&(me, n.clone())).or_else(|| base.and_then(|b| k.get(&(me, b)))).copied();
    // what makes or sets up an object gives the object; anything else nothing
    r[0] = v.map_or(if n.starts_with("init") { me } else { 0 }, |v| v[0]); r[6] = v.map_or(0, |v| v[1]); r[2] = 0;
    0
}

// ---- who holds what: two words before each object, a sign and the count
const SIGN: u64 = 0x0b1e_c75a_11ce_4d17;
pub fn create(c: usize, extra: usize) -> Id {
    let i = info(c).expect("a class");
    let p = c::alloc(i.size + extra + 16, 16, true) as usize;
    if ANY_GONE.load(Relaxed) { GONE.lock().unwrap().retain(|o| *o != p + 16) }
    unsafe { *(p as *mut u64) = SIGN; *((p + 8) as *mut u32) = 1; *((p + 16) as *mut usize) = c; if let Some(m) = i.make { *((p + 24) as *mut usize) = m() } }
    construct_cxx(p + 16, c); p + 16
}
/// What the C++ parts of an object need before its first use, those of the classes above first.
fn construct_cxx(o: Id, c: usize) {
    static S: OnceLock<Sel> = OnceLock::new(); static OF: RwLock<Option<Map<usize, &'static [usize]>>> = RwLock::new(None); let s = *S.get_or_init(|| sel(".cxx_construct"));
    let had = OF.read().unwrap().as_ref().and_then(|m| m.get(&c).copied());
    let l = had.unwrap_or_else(|| { let mut l = vec![]; let mut k = c; while let Some(i) = info(k) { if let Some(f) = i.methods.read().unwrap().get(&s) { l.push(f.0) } k = i.sup } l.reverse(); let l: &'static [usize] = Box::leak(l.into_boxed_slice()); OF.write().unwrap().get_or_insert_default().insert(c, l); l });
    for f in l { let f: extern "sysv64" fn(Id, Sel) -> Id = unsafe { std::mem::transmute(*f) }; f(o, s); }
}
/// For what macOS never lets go: constants, and the colors and fonts it has by name.
pub fn forever(o: Id) -> Id { if let Some(n) = counted(o) { n.fetch_or(0x4000_0000, Relaxed); } o }
fn counted(o: Id) -> Option<&'static AtomicU32> { if o < 65536 || o & 7 != 0 { return None } unsafe { if *((o - 16) as *const u64) == SIGN { Some(&*((o - 8) as *const AtomicU32)) } else { None } } }
/// Kept by nobody's count: constants in the program, classes, blocks without a copy.
fn fixed(o: Id) -> bool { let c = class_of(o); c == CONST.load(Relaxed) || BLOCKS.iter().any(|b| b.as_ptr() as usize == c) || o & 15 != 0 }
static CONST: AtomicUsize = AtomicUsize::new(0);
pub extern "sysv64" fn retain(o: Id) -> Id { if o == 0 { return o } buried(o, "holds"); if is_block(o) { return block_copy(o) } if fixed(o) { return o } let s = custom(); if let Some((f, _)) = method_fast(o, s.0) && f != nsretain as *const () as usize { let f: extern "sysv64" fn(Id, Sel) -> Id = unsafe { std::mem::transmute(f) }; return f(o, s.0) } nsretain(o, 0) }
pub extern "sysv64" fn release(o: Id) { if o == 0 { return } buried(o, "lets go of"); if is_block(o) { return block_release(o) } if fixed(o) { return } let s = custom(); if let Some((f, _)) = method_fast(o, s.1) && f != nsrelease as *const () as usize { let f: extern "sysv64" fn(Id, Sel) = unsafe { std::mem::transmute(f) }; return f(o, s.1) } nsrelease(o, 0) }
fn custom() -> (Sel, Sel) { static C: OnceLock<(Sel, Sel)> = OnceLock::new(); *C.get_or_init(|| (sel("retain"), sel("release"))) }
fn method_fast(o: Id, s: Sel) -> Option<(usize, S)> { Some((imp(o, s), std::ptr::null())) }
pub extern "sysv64" fn nsretain(o: Id, _: Sel) -> Id { if let Some(n) = counted(o) && n.load(Relaxed) & 0x4000_0000 == 0 { n.fetch_add(1, Relaxed); } o }
pub extern "sysv64" fn nsrelease(o: Id, _: Sel) { if let Some(n) = counted(o) && n.load(Relaxed) & 0x4000_0000 == 0 && n.fetch_sub(1, AcqRel) & 0x3fff_ffff == 1 { if n.load(Relaxed) & 0x8000_0000 != 0 { weak_gone(o) } n.store(0x3000_0000, Relaxed); let _: () = crate::msg![(); o, "dealloc"]; } }
pub extern "sysv64" fn count(o: Id) -> usize { counted(o).map_or(1, |n| n.load(Relaxed) as usize & 0x3fff_ffff) }
/// Lets go of all that an object holds, but not of the object.
pub fn take_apart(o: Id) { if o == 0 { return } crate::touch::gone(o); destroy_cxx(o, class_of(o)); let held: Vec<_> = { let mut a = ASSOC.lock().unwrap(); a.as_mut().and_then(|a| a.remove(&o)).into_iter().flatten().collect() }; for (_, (v, p)) in held { if p != 0 { release(v) } } }
pub fn message0(o: Id, n: &str) -> Id { let s = sel(n); let f: extern "sysv64" fn(Id, Sel) -> Id = unsafe { std::mem::transmute(imp(o, s)) }; f(o, s) }
/// Whether what one promise asks for includes another.
/// Classes that Swift puts together while it runs.
/// Hangs a class of a program's own under another one. Swift does that with its lists, which are made before it knows of those of macOS.
pub fn set_super(c: usize, up: usize) -> usize {
    let Some(was) = info(c).map(|i| i.sup) else { return 0 }; if was == up || info(up).is_none() { return was }
    for (c, up) in [(c, up), (class_of(c), class_of(up))] { let i = info(c).unwrap(); unsafe { (*(c as *mut Class)).sup = up }
        fn of<T: Clone>(l: &RwLock<T>) -> RwLock<T> { RwLock::new(l.read().unwrap().clone()) }
        let n = Info { name: i.name.clone(), sup: up, meta: i.meta, size: i.size, methods: of(&i.methods), ivars: of(&i.ivars), props: of(&i.props), protos: of(&i.protos), make: None, drop: None, awake: i.awake.load(Relaxed).into(), ours: i.ours, ghost: i.ghost }; INFO.write().unwrap().get_or_insert_default().insert(c, Box::leak(Box::new(n))); }
    if info(up).is_some_and(|u| u.ours && OPEN.contains(&u.name.as_str())) || alien(up) { let all: Vec<usize> = INFO.read().unwrap().as_ref().unwrap().iter().filter(|(_, i)| !i.meta && !i.ours).map(|(c, _)| *c).collect(); for k in all { if kind_of(k, c) { make_alien(k) } } }
    forget(); was
}
extern "sysv64" fn read_pair(c: usize, _: usize) -> usize { if c != 0 { unsafe { add_class(c); fresh(c) } } if std::env::var_os("FERRY_CLASSES").is_some() && let Some(i) = info(c) { let (a, b): (u32, u32) = unsafe { let ro = (*(c as *const Class)).data & !7; (r(ro + 4), r(ro + 8)) }; eprintln!("swift class {} under {}: {a} {b}, here {}, {:?}", i.name, info(i.sup).map_or("", |u| &u.name), i.size, i.ivars.read().unwrap()) } forget(); c }
pub static ISA: u64 = 0x7fff_ffff_fff8;
pub fn promises(a: usize, b: usize) -> bool { if a == b { return true } if a == 0 || b == 0 { return false } unsafe { if string(r::<usize>(a + 8) as S) == string(r::<usize>(b + 8) as S) { return true } let l: usize = r(a + 16); if l == 0 { return false } let n: usize = r(l); (0..n.min(256)).any(|i| promises(r(l + 8 + i * 8), b)) } }
/// For looking for what is let go too often: with FERRY_ZOMBIES nothing is given back, and what is gone says so when it is asked for something.
fn zombies() -> bool { static Z: OnceLock<bool> = OnceLock::new(); *Z.get_or_init(|| std::env::var_os("FERRY_ZOMBIES").is_some()) }
fn ghost_of(n: &str) -> usize { let g = format!("Gone {n}"); named(&g).unwrap_or_else(|| make_class(&g, named("NSObject").unwrap(), 16, None, None, &[], &[], true, true)) }
fn buried(o: Id, how: &str) { if zombies() && o != 0 && o & 15 == 0 && let Some(i) = info(class_of(o)) && i.name.starts_with("Gone ") { eprintln!("ferry: {how} {o:x} {}", i.name) } }
pub extern "sysv64" fn dispose(o: Id) -> Id {
    if o == 0 || counted(o).is_none() { return 0 }
    if let Some(i) = info(class_of(o)) { destroy_cxx(o, class_of(o)); if let Some(d) = i.drop { let p = unsafe { *((o + 8) as *const usize) }; if p != 0 { d(p) } } }
    crate::touch::gone(o);
    let held: Vec<_> = { let mut a = ASSOC.lock().unwrap(); a.as_mut().and_then(|a| a.remove(&o)).into_iter().flatten().collect() };
    for (_, (v, p)) in held { if p != 0 { release(v) } }
    forget_object(o);
    unsafe { *((o - 16) as *mut u64) = 0 }
    if zombies() { unsafe { let n = info(class_of(o)).map_or(String::new(), |i| i.name.clone()); let c = ghost_of(&n); *(o as *mut usize) = c; *((o + 8) as *mut usize) = 0xdead_0000_0000 } return 0 }
    c::free((o - 16) as *mut u8);
    0
}
fn destroy_cxx(o: Id, mut c: usize) { let s = sel(".cxx_destruct"); while let Some(i) = info(c) { let f = i.methods.read().unwrap().get(&s).copied(); if let Some(f) = f { let f: extern "sysv64" fn(Id, Sel) = unsafe { std::mem::transmute(f.0) }; f(o, s) } c = i.sup } }
thread_local! { static POOL: RefCell<Vec<Id>> = const { RefCell::new(vec![]) }; }
pub extern "sysv64" fn autorelease(o: Id) -> Id { if o != 0 && !(fixed(o) && !is_block(o)) { let _ = POOL.try_with(|p| p.borrow_mut().push(o)); } o }
pub extern "sysv64" fn pool_push() -> usize { POOL.with(|p| { let mut p = p.borrow_mut(); p.push(0); p.len() }) }
pub extern "sysv64" fn pool_pop(n: usize) { loop { let Some(o) = POOL.with(|p| { let mut p = p.borrow_mut(); if p.len() < n { None } else { p.pop() } }) else { break }; release(o) } }
extern "sysv64" fn retain_auto(o: Id) -> Id { autorelease(retain(o)) }
extern "sysv64" fn same(o: Id) -> Id { o }
extern "sysv64" fn store_strong(p: *mut Id, v: Id) { unsafe { let o = *p; if o == v { return } retain(v); *p = v; release(o) } }

// ---- held without holding
static WEAK: Mutex<Option<HashMap<Id, Vec<usize>>>> = Mutex::new(None);
/// Whoever a menu, a button or a window tells things to isn't kept by it, and may be gone when there is something to tell. Such an object is watched, and once it is gone `there` says so.
static GONE: Mutex<Vec<Id>> = Mutex::new(vec![]); static ANY_GONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn watch(o: Id) -> Id { if let Some(n) = counted(o) { n.fetch_or(0x8000_0000, Relaxed); WEAK.lock().unwrap().get_or_insert_default().entry(o).or_default(); } o }
pub fn there(o: Id) -> bool { o != 0 && !(ANY_GONE.load(Relaxed) && GONE.lock().unwrap().contains(&o)) }
fn weak_gone(o: Id) { { let mut g = GONE.lock().unwrap(); if g.len() > 4096 { g.drain(..2048); } g.push(o); ANY_GONE.store(true, Relaxed) } let l = WEAK.lock().unwrap().as_mut().and_then(|w| w.remove(&o)); for p in l.into_iter().flatten() { unsafe { if *(p as *const Id) == o { *(p as *mut Id) = 0 } } } }
extern "sysv64" fn store_weak(p: *mut Id, v: Id) -> Id { let mut w = WEAK.lock().unwrap(); let w = w.get_or_insert_default(); unsafe { let o = *p; if o != 0 && let Some(l) = w.get_mut(&o) { l.retain(|x| *x != p as usize) } *p = v; if let Some(n) = counted(v) { n.fetch_or(0x8000_0000, Relaxed); w.entry(v).or_default().push(p as usize) } } v }
extern "sysv64" fn init_weak(p: *mut Id, v: Id) -> Id { unsafe { *p = 0 } store_weak(p, v) }
extern "sysv64" fn destroy_weak(p: *mut Id) { store_weak(p, 0); }
extern "sysv64" fn load_weak(p: *mut Id) -> Id { let _w = WEAK.lock().unwrap(); let o = unsafe { *p }; if let Some(n) = counted(o) { n.fetch_add(1, Relaxed); } o }
extern "sysv64" fn load_weak_auto(p: *mut Id) -> Id { autorelease(load_weak(p)) }
extern "sysv64" fn copy_weak(a: *mut Id, b: *mut Id) { let o = load_weak(b); init_weak(a, o); release(o) }
extern "sysv64" fn move_weak(a: *mut Id, b: *mut Id) { copy_weak(a, b); destroy_weak(b) }
type Assoc = HashMap<Id, HashMap<usize, (Id, usize)>>;
static ASSOC: Mutex<Option<Assoc>> = Mutex::new(None);
pub extern "sysv64" fn set_assoc(o: Id, k: usize, v: Id, p: usize) { let v = match p & 0xff { 1 => retain(v), 3 => crate::msg![Id; v, "copy"], _ => v }; let old = { let mut a = ASSOC.lock().unwrap(); let m = a.get_or_insert_default().entry(o).or_default(); if v == 0 { m.remove(&k) } else { m.insert(k, (v, p & 0xff)) } }; if let Some((v, p)) = old && p != 0 { release(v) } }
pub extern "sysv64" fn get_assoc(o: Id, k: usize) -> Id { ASSOC.lock().unwrap().as_ref().and_then(|a| a.get(&o)?.get(&k)).map_or(0, |v| v.0) }

// ---- blocks: pieces of code with what they remember
#[repr(C)] struct Block { isa: usize, flags: AtomicU32, r: u32, f: usize, d: *const [usize; 4] }
pub static BLOCKS: [[AtomicUsize; 16]; 3] = [const { [const { AtomicUsize::new(0) }; 16] }; 3]; // stack, global, kept
fn is_block(o: Id) -> bool { let c = class_of(o); c == BLOCKS[0].as_ptr() as usize || c == BLOCKS[2].as_ptr() as usize }
pub extern "sysv64" fn block_copy(o: Id) -> Id {
    if o == 0 { return 0 }
    let b = unsafe { &*(o as *const Block) };
    let c = class_of(o);
    if c == BLOCKS[1].as_ptr() as usize { return o }
    if c == BLOCKS[2].as_ptr() as usize { b.flags.fetch_add(2, Relaxed); return o }
    unsafe {
        let n = (*b.d)[1];
        let p = c::malloc(n); std::ptr::copy_nonoverlapping(o as *const u8, p, n);
        let q = &mut *(p as *mut Block);
        q.isa = BLOCKS[2].as_ptr() as usize; q.flags.store(b.flags.load(Relaxed) & !0xffff | 1 << 24 | 2, Relaxed);
        if b.flags.load(Relaxed) & 1 << 25 != 0 { let f: extern "sysv64" fn(usize, usize) = std::mem::transmute((*b.d)[2]); f(p as usize, o) }
        p as usize
    }
}
pub extern "sysv64" fn block_release(o: Id) {
    if o == 0 || class_of(o) != BLOCKS[2].as_ptr() as usize { return }
    let b = unsafe { &*(o as *const Block) };
    if b.flags.fetch_sub(2, AcqRel) & 0xfffe == 2 { unsafe { if b.flags.load(Relaxed) & 1 << 25 != 0 { let f: extern "sysv64" fn(usize) = std::mem::transmute((*b.d)[3]); f(o) } } c::free(o as *mut u8) }
}
/// Calls a block that takes up to three words.
pub fn call(b: Id, a: usize, c: usize, d: usize) -> usize { if b == 0 { return 0 } let f: extern "sysv64" fn(Id, usize, usize, usize) -> usize = unsafe { std::mem::transmute((*(b as *const Block)).f) }; f(b, a, c, d) }
/// A block of ours that holds nothing, for an app to call.
pub fn still(f: usize) -> Id { static D: [usize; 4] = [0, 32, 0, 0]; Box::into_raw(Box::new(Block { isa: named("__NSGlobalBlock__").or(named("NSBlock")).unwrap(), flags: AtomicU32::new(1 << 28), r: 0, f, d: &D })) as usize }
pub fn block_types(b: Id) -> Option<String> { unsafe { let b = &*(b as *const Block); let f = b.flags.load(Relaxed); (f & 1 << 30 != 0).then(|| string((b.d as *const usize).add(if f & 1 << 25 != 0 { 4 } else { 2 }).read() as S)) } }
/// A variable blocks share (`__block`): isa, where it is now, flags and count, size, helpers.
#[repr(C)] struct Shared { isa: usize, at: *mut Shared, flags: AtomicU32, size: u32, keep: usize, drop: usize }
extern "sysv64" fn block_assign(to: *mut usize, v: usize, f: i32) { unsafe { match f & 0x1f { 3 => *to = retain(v), 7 => *to = block_copy(v), 8 | 24 => {
    let s = &*((*(v as *const Shared)).at);
    if s.flags.load(Relaxed) & 1 << 24 != 0 { s.flags.fetch_add(2, Relaxed); *to = s as *const _ as usize; return }
    let n = s.size as usize; let p = c::malloc(n) as *mut Shared;
    std::ptr::copy_nonoverlapping(s as *const _ as *const u8, p as *mut u8, n);
    (*p).flags.store(s.flags.load(Relaxed) & !0xffff | 1 << 24 | 4, Relaxed); (*p).at = p; (*(s as *const _ as *mut Shared)).at = p;
    if s.flags.load(Relaxed) & 1 << 25 != 0 { let f: extern "sysv64" fn(usize, usize) = std::mem::transmute(s.keep); f(p as usize, s as *const _ as usize) }
    *to = p as usize
} _ => *to = v } } }
extern "sysv64" fn block_dispose(v: usize, f: i32) { unsafe { match f & 0x1f { 3 => release(v), 7 => block_release(v), 8 | 24 => { let s = (*(v as *const Shared)).at; if (*s).flags.load(Relaxed) & 1 << 24 != 0 && (*s).flags.fetch_sub(2, AcqRel) & 0xfffe == 2 { if (*s).flags.load(Relaxed) & 1 << 25 != 0 { let f: extern "sysv64" fn(usize) = std::mem::transmute((*s).drop); f(s as usize) } c::free(s as *mut u8) } } _ => {} } } }

// ---- what programs ask about classes
/// Swift knows classes by names that Objective-C has never heard, and gives a name to those made while the program runs.
static HOOKS: [std::sync::atomic::AtomicUsize; 3] = [const { std::sync::atomic::AtomicUsize::new(0) }; 3];
extern "sysv64" fn no_class(_: S, _: usize) -> bool { false }
extern "sysv64" fn no_name(_: usize) -> usize { 0 }
fn hook(i: usize, f: usize, old: *mut usize) { let was = HOOKS[i].swap(f, std::sync::atomic::Ordering::SeqCst); if !old.is_null() { unsafe { *old = if was != 0 { was } else if i == 2 { no_name as *const () as usize } else { no_class as *const () as usize } } } }
extern "sysv64" fn hook_class(f: usize, old: *mut usize) { hook(0, f, old) }
extern "sysv64" fn hook_image(f: usize, old: *mut usize) { hook(1, f, old) }
extern "sysv64" fn hook_namer(f: usize, old: *mut usize) { hook(2, f, old) }
fn from_hook(n: S) -> usize { let f = HOOKS[0].load(std::sync::atomic::Ordering::SeqCst); if f == 0 { return 0 } let mut c = 0usize; let g: extern "sysv64" fn(S, *mut usize) -> bool = unsafe { std::mem::transmute(f) }; if g(n, &mut c) { c } else { 0 } }
/// The name in a class's own lines; where there is none, Swift is asked.
unsafe fn own_name(c: usize, ro: usize) -> String { let p: usize = unsafe { r(ro + 24) }; if p != 0 { return string(p as S) }
    let f = HOOKS[2].load(std::sync::atomic::Ordering::SeqCst); if f == 0 { return String::new() } let g: extern "sysv64" fn(usize) -> usize = unsafe { std::mem::transmute(f) }; let n = g(c); if n == 0 { String::new() } else { string(n as S) } }
extern "sysv64" fn get_class(n: S) -> usize { named(&string(n)).unwrap_or_else(|| from_hook(n)) }
extern "sysv64" fn get_meta(n: S) -> usize { class_of(get_class(n)) }
extern "sysv64" fn get_required(n: S) -> usize { let n = string(n); named(&n).unwrap_or_else(|| ghost(&n)) }
extern "sysv64" fn object_class(o: Id) -> usize { class_of(o) }
extern "sysv64" fn set_class(o: Id, c: usize) -> usize { let w = class_of(o); if o != 0 { unsafe { *(o as *mut usize) = c } } w }
extern "sysv64" fn class_name(c: usize) -> S { info(c).map_or(c"nil".as_ptr(), |i| keep(&i.name)) }
extern "sysv64" fn object_name(o: Id) -> S { class_name(class_of(o)) }
extern "sysv64" fn superclass(c: usize) -> usize { info(c).map_or(0, |i| i.sup) }
extern "sysv64" fn is_meta(c: usize) -> bool { info(c).is_some_and(|i| i.meta) }
extern "sysv64" fn obj_is_class(o: Id) -> bool { is_class(o) }
extern "sysv64" fn instance_size(c: usize) -> usize { info(c).map_or(0, |i| i.size) }
extern "sysv64" fn sel_reg(n: S) -> Sel { sel(&string(n)) }
extern "sysv64" fn sel_get(s: Sel) -> S { s as S }
extern "sysv64" fn imp_of(c: usize, s: Sel) -> usize { find_in(c, s) }
extern "sysv64" fn responds(c: usize, s: Sel) -> bool { method(c, s).is_some() }
/// A method for outsiders: class and name, kept for good.
#[repr(C)] struct Meth { class: usize, sel: Sel, imp: usize, types: S }
fn meth(c: usize, s: Sel) -> usize { let mut k = c; while let Some(i) = info(k) { if let Some((f, t)) = i.methods.read().unwrap().get(&s).copied() { static ALL: Mutex<Option<HashMap<(usize, Sel), usize>>> = Mutex::new(None); return *ALL.lock().unwrap().get_or_insert_default().entry((k, s)).or_insert_with(|| Box::into_raw(Box::new(Meth { class: k, sel: s, imp: f, types: t })) as usize) } k = i.sup } 0 }
extern "sysv64" fn get_method(c: usize, s: Sel) -> usize { let m = meth(c, s); if m == 0 { wish(format!("method {} {}", info(c).map_or("?", |i| &i.name), sel_name(s))) } m }
extern "sysv64" fn get_class_method(c: usize, s: Sel) -> usize { meth(class_of(c), s) }
extern "sysv64" fn method_imp(m: *const Meth) -> usize { if m.is_null() { return 0 } unsafe { let m = &*m; method(m.class, m.sel).map_or(m.imp, |x| x.0) } }
extern "sysv64" fn method_types(m: *const Meth) -> S { if m.is_null() { std::ptr::null() } else { unsafe { (*m).types } } }
extern "sysv64" fn method_name(m: *const Meth) -> Sel { if m.is_null() { 0 } else { unsafe { (*m).sel } } }
extern "sysv64" fn method_args(m: *const Meth) -> u32 { if m.is_null() { 0 } else { unsafe { sel_name((*m).sel).matches(':').count() as u32 + 2 } } }
extern "sysv64" fn method_set(m: *const Meth, f: usize) -> usize { if m.is_null() { return 0 } unsafe { let m = &*m; let o = info(m.class).unwrap().methods.write().unwrap().insert(m.sel, (f, m.types)); forget(); o.map_or(0, |o| o.0) } }
extern "sysv64" fn method_swap(a: *const Meth, b: *const Meth) { let (x, y) = (method_imp(a), method_imp(b)); method_set(a, y); method_set(b, x); }
pub extern "sysv64" fn add_method(c: usize, s: Sel, f: usize, t: S) -> bool { let Some(i) = info(c) else { return false }; let mut m = i.methods.write().unwrap(); if m.contains_key(&s) { return false } m.insert(s, (f, if t.is_null() { t } else { keep(&string(t)) })); drop(m); forget(); true }
extern "sysv64" fn replace_method(c: usize, s: Sel, f: usize, t: S) -> usize { let Some(i) = info(c) else { return 0 }; let t = if t.is_null() { method(c, s).map_or(t, |m| m.1) } else { keep(&string(t)) }; let o = i.methods.write().unwrap().insert(s, (f, t)); forget(); o.map_or(0, |o| o.0) }
extern "sysv64" fn alloc_pair(sup: usize, n: S, extra: usize) -> usize { let n = string(n); if named(&n).is_some() { return 0 } awaken(sup); let c = make_class(&n, sup, info(sup).map_or(8, |i| i.size), None, None, &[], &[], false, false); let _ = extra; c }
extern "sysv64" fn register_pair(_: usize) {}
/// New room in each object of a class that is still being made.
extern "sysv64" fn add_ivar(c: usize, n: S, size: usize, al: u8, t: S) -> bool {
    let Some(i) = info(c) else { return false };
    let at = i.size.next_multiple_of(1 << al.min(4));
    i.ivars.write().unwrap().insert(string(n), (at, if t.is_null() { t } else { keep(&string(t)) }));
    unsafe { *(&raw const i.size as *mut usize) = at + size }
    true
}
#[repr(C)] struct Ivar { at: usize, types: S, name: S }
extern "sysv64" fn get_ivar(mut c: usize, n: S) -> usize { let n = string(n); while let Some(i) = info(c) { if let Some((at, t)) = i.ivars.read().unwrap().get(&n) { return Box::into_raw(Box::new(Ivar { at: *at, types: *t, name: keep(&n) })) as usize } c = i.sup } 0 }
extern "sysv64" fn ivar_offset(i: *const Ivar) -> usize { if i.is_null() { 0 } else { unsafe { (*i).at } } }
extern "sysv64" fn ivar_name(i: *const Ivar) -> S { unsafe { (*i).name } }
extern "sysv64" fn ivar_types(i: *const Ivar) -> S { unsafe { (*i).types } }
extern "sysv64" fn get_ivar_value(o: Id, i: *const Ivar) -> Id { if o == 0 || i.is_null() { 0 } else { unsafe { *((o + (*i).at) as *const Id) } } }
extern "sysv64" fn set_ivar_value(o: Id, i: *const Ivar, v: Id) { if o != 0 && !i.is_null() { unsafe { *((o + (*i).at) as *mut Id) = v } } }
extern "sysv64" fn named_ivar(o: Id, n: S, out: *mut usize) -> usize { let i = get_ivar(class_of(o), n); if i != 0 { unsafe { *out = get_ivar_value(o, i as *const Ivar) } } i }
extern "sysv64" fn ivar_layout(_: usize, _: usize) {}
extern "sysv64" fn get_proto(n: S) -> usize { let n = string(n); PROTOS.read().unwrap().as_ref().and_then(|p| p.get(&n).copied()).unwrap_or(0) }
extern "sysv64" fn add_proto(c: usize, p: usize) -> bool { if let Some(i) = info(c) && p != 0 { i.protos.write().unwrap().push(p); return true } false }
extern "sysv64" fn proto_name(p: usize) -> S { if p == 0 { std::ptr::null() } else { unsafe { r::<usize>(p + 8) as S } } }
fn proto_has(p: usize, q: usize) -> bool { p == q || unsafe { c::bytes(r::<usize>(p + 8) as S) == c::bytes(r::<usize>(q + 8) as S) || protos(r(p + 16)).into_iter().any(|x| proto_has(x, q)) } }
pub extern "sysv64" fn conforms(mut c: usize, p: usize) -> bool { if p == 0 { return false } let first = c; while let Some(i) = info(c) { if i.protos.read().unwrap().iter().any(|x| proto_has(*x, p)) { return true } c = i.sup } kept_by_ours(first, p) }
/// Classes of ours don't list what they promise. One keeps a promise when it has all that the promise asks for.
fn kept_by_ours(c: usize, p: usize) -> bool {
    let mut k = c; while let Some(i) = info(k) { if i.ours { break } k = i.sup } let Some(i) = info(k) else { return false }; if i.name == "NSObject" || i.ghost { return false }
    let n = string(unsafe { *((p + 8) as *const S) }); if matches!(n.as_str(), "NSCoding" | "NSSecureCoding") { return ["NSString", "NSNumber", "NSArray", "NSDictionary", "NSSet", "NSData", "NSDate", "NSURL", "NSUUID", "NSNull", "NSAttributedString", "NSColor", "NSFont", "NSIndexSet", "NSIndexPath", "NSValue", "NSError", "NSOrderedSet"].iter().any(|w| named(w).is_some_and(|w| kind_of(k, w))) }
    if matches!(n.as_str(), "NSCopying" | "NSMutableCopying") && ["NSCalendar", "NSLocale", "NSTimeZone", "NSCharacterSet", "NSDateComponents", "NSDateInterval", "NSURL", "NSURLRequest", "NSURLResponse", "NSURLSessionConfiguration", "NSUUID", "NSError", "NSNumber", "NSValue", "NSNull", "NSDate", "NSFormatter", "NSParagraphStyle", "NSTextTab", "NSColor", "NSColorSpace", "NSFont", "NSFontDescriptor", "NSImage", "NSImageRep", "NSBezierPath", "NSCursor", "NSMenu", "NSMenuItem", "NSCell", "NSGradient", "NSShadow", "NSPredicate", "NSExpression", "NSSortDescriptor", "NSIndexSet", "NSIndexPath", "NSUnit", "NSMeasurement", "NSPersonNameComponents", "NSURLComponents", "NSURLQueryItem", "NSAffineTransform", "NSLayoutManager", "NSTextAttachment", "NSTouch", "NSOrderedSet", "NSCountedSet", "NSMapTable", "NSHashTable", "NSPointerArray", "NSRegularExpression", "NSCachedURLResponse", "NSURLCredential", "NSURLProtectionSpace", "NSAppearance", "NSAnimation"].iter().any(|w| named(w).is_some_and(|w| kind_of(k, w))) { return true }
    let asks = unsafe { methods(*((p + 24) as *const usize)) }; let base = named("NSObject").unwrap_or(0);
    !asks.is_empty() && asks.iter().all(|m| { let f = find_in(k, m.0); f != 0 && f != find_in(base, m.0) })
}
extern "sysv64" fn proto_method(p: usize, s: Sel, req: bool, inst: bool) -> [usize; 2] { if p == 0 { return [0; 2] } let o = match (req, inst) { (true, true) => 24, (true, false) => 32, (false, true) => 40, _ => 48 }; unsafe { methods(r(p + o)) }.into_iter().find(|m| m.0 == s).map_or([0; 2], |m| [s, m.2 as usize]) }
fn listed(v: Vec<usize>, n: *mut u32) -> usize { if !n.is_null() { unsafe { *n = v.len() as u32 } } if v.is_empty() { return 0 } let p = c::malloc((v.len() + 1) * 8) as *mut usize; unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len()); *p.add(v.len()) = 0 } p as usize }
extern "sysv64" fn method_list(c: usize, n: *mut u32) -> usize { let s: Vec<Sel> = info(c).map_or(vec![], |i| i.methods.read().unwrap().keys().copied().collect()); listed(s.into_iter().map(|s| meth(c, s)).collect(), n) }
#[repr(C)] struct Prop { name: S, attr: S }
extern "sysv64" fn prop_list(c: usize, n: *mut u32) -> usize { listed(info(c).map_or(vec![], |i| i.props.read().unwrap().iter().map(|p| Box::into_raw(Box::new(Prop { name: keep(&p.0), attr: p.1 })) as usize).collect()), n) }
extern "sysv64" fn get_prop(mut c: usize, n: S) -> usize { let n = string(n); while let Some(i) = info(c) { if let Some(p) = i.props.read().unwrap().iter().find(|p| p.0 == n) { return Box::into_raw(Box::new(Prop { name: keep(&n), attr: p.1 })) as usize } c = i.sup } 0 }
extern "sysv64" fn prop_name(p: *const Prop) -> S { unsafe { (*p).name } }
extern "sysv64" fn prop_attr(p: *const Prop) -> S { unsafe { (*p).attr } }
/// In the order in which they were written down: Swift counts them off.
extern "sysv64" fn ivar_list(c: usize, n: *mut u32) -> usize {
    let Some(i) = info(c) else { return listed(vec![], n) }; let ro = if i.ours { 0 } else { unsafe { (*(c as *const Class)).data & !7 } }; let iv: usize = if ro == 0 { 0 } else { unsafe { r(ro + 48) } };
    if iv != 0 { return listed(unsafe { let (e, k): (u32, u32) = (r(iv), r(iv + 4)); (0..k as usize).map(|j| { let p = iv + 8 + j * e as usize; let o: usize = r(p); Box::into_raw(Box::new(Ivar { at: if o == 0 { 0 } else { r::<u32>(o) as usize }, types: r::<usize>(p + 16) as S, name: r::<usize>(p + 8) as S })) as usize }).collect() }, n) }
    let mut l: Vec<(String, (usize, S))> = i.ivars.read().unwrap().iter().map(|(k, v)| (k.clone(), *v)).collect(); l.sort_by_key(|x| x.1.0);
    listed(l.into_iter().map(|(k, v)| Box::into_raw(Box::new(Ivar { at: v.0, types: v.1, name: keep(&k) })) as usize).collect(), n)
}
extern "sysv64" fn class_list(o: *mut usize, n: i32) -> i32 { let v: Vec<usize> = NAMES.read().unwrap().as_ref().unwrap().values().copied().collect(); if !o.is_null() { for (i, c) in v.iter().take(n as usize).enumerate() { unsafe { *o.add(i) = *c } } } v.len() as i32 }
extern "sysv64" fn get_property(o: Id, _: Sel, at: isize, _: bool) -> Id { if o == 0 { return 0 } retain_auto(unsafe { *(o.wrapping_add_signed(at) as *const Id) }) }
extern "sysv64" fn set_property(o: Id, _: Sel, at: isize, v: Id, _: bool, copy: i8) { let v = match copy { 0 => retain(v), 2 => crate::msg![Id; v, "mutableCopy"], _ => crate::msg![Id; v, "copy"] }; unsafe { let p = o.wrapping_add_signed(at) as *mut Id; let old = *p; *p = v; release(old) } }
extern "sysv64" fn set_prop_atomic(o: Id, s: Sel, v: Id, at: isize) { set_property(o, s, at, v, true, 0) }
extern "sysv64" fn set_prop_copy(o: Id, s: Sel, v: Id, at: isize) { set_property(o, s, at, v, true, 1) }
extern "sysv64" fn copy_struct(d: *mut u8, s: *const u8, n: usize, _: bool, _: bool) { unsafe { std::ptr::copy(s, d, n) } }
pub extern "sysv64" fn alloc(c: usize) -> Id { if c == 0 { 0 } else { crate::msg![Id; c, "alloc"] } }
extern "sysv64" fn alloc_init(c: usize) -> Id { let o = alloc(c); crate::msg![Id; o, "init"] }
extern "sysv64" fn opt_new(c: usize) -> Id { crate::msg![Id; c, "new"] }
extern "sysv64" fn opt_self(o: Id) -> Id { o }
extern "sysv64" fn opt_kind(o: Id, c: usize) -> bool { crate::msg![bool; o, "isKindOfClass:", c => usize] }
extern "sysv64" fn opt_responds(o: Id, s: Sel) -> bool { crate::msg![bool; o, "respondsToSelector:", s => usize] }
extern "sysv64" fn class_create(c: usize, n: usize) -> Id { if c == 0 { 0 } else { create(c, n) } }
extern "sysv64" fn mutated(o: Id) { eprintln!("A list was changed while the program went through it ({}).", name_of(o)) }
pub static SYNC: Mutex<Option<HashMap<Id, usize>>> = Mutex::new(None);
fn lock_of(o: Id) -> &'static crate::sync::Lock { let p = *SYNC.lock().unwrap().get_or_insert_default().entry(o).or_insert_with(|| Box::into_raw(Box::new([0x32aa_aba2u64, 0, 0, 0])) as usize); unsafe { &*(p as *const crate::sync::Lock) } }
extern "sysv64" fn sync_in(o: Id) -> i32 { if o != 0 { crate::sync::mutex_lock(lock_of(o)); } 0 }
extern "sysv64" fn sync_out(o: Id) -> i32 { if o != 0 { crate::sync::mutex_unlock(lock_of(o)); } 0 }
/// A program throws something and no C++ library is there to carry it: say what it was and stop.
extern "sysv64" fn throw(o: Id) -> ! {
    let n: Id = if is(o, "NSException") { crate::msg![Id; o, "reason"] } else { crate::msg![Id; o, "description"] };
    eprintln!("The program gave up: {} {}", name_of(o), crate::base::text(n));
    crate::stdio::flush(); std::process::exit(134)
}
extern "sysv64" fn nothing() -> usize { 0 }
extern "sysv64" fn personality() -> i32 { 3 }
pub static EMPTY: [u64; 8] = [0; 8];

pub fn begin() { for (i, n) in ["__NSStackBlock__", "__NSGlobalBlock__", "__NSMallocBlock__"].iter().enumerate() { let c = BLOCKS[i].as_ptr() as usize; NAMES.write().unwrap().get_or_insert_default().insert(n.to_string(), c); make_class(n, named("NSBlock").unwrap(), 8, None, None, &[], &[], true, false); } CONST.store(named("__NSCFConstantString").unwrap(), Relaxed) }
/// Names of classes as the linker writes them. One we don't have gives an empty class.
pub fn linked(n: &str) -> Option<usize> {
    if let Some(c) = n.strip_prefix("_OBJC_CLASS_$_") { return Some(named(c).unwrap_or_else(|| ghost(c))) }
    if let Some(c) = n.strip_prefix("_OBJC_METACLASS_$_") { return Some(class_of(named(c).unwrap_or_else(|| ghost(c)))) }
    if n.starts_with("_OBJC_EHTYPE_") || n.starts_with("_OBJC_IVAR_$_") { return Some(EMPTY.as_ptr() as usize) }
    match n { "___CFConstantStringClassReference" => named("__NSCFConstantString"), "__NSConcreteStackBlock" => Some(BLOCKS[0].as_ptr() as usize), "__NSConcreteGlobalBlock" => Some(BLOCKS[1].as_ptr() as usize), "__NSConcreteMallocBlock" => Some(BLOCKS[2].as_ptr() as usize), "__objc_empty_cache" | "__objc_empty_vtable" => Some(EMPTY.as_ptr() as usize), _ => None }
}
pub fn all() -> Vec<T> { let _ = mem::PAGE; vec![table! {
    "_objc_msgSend" => send, "_objc_msgSend_fpret" => send, "_objc_msgSend_fp2ret" => send, "_objc_msgSend_stret" => send_stret, "_objc_msgSendSuper2" => send_super, "_objc_msgSendSuper" => send_super_up, "_objc_msgSendSuper2_stret" => send_super_stret, "__objc_msgForward" => unknown, "__objc_msgForward_stret" => unknown,
    "_objc_retain" => retain, "_objc_release" => release, "_objc_autorelease" => autorelease, "_objc_retainAutorelease" => retain_auto, "_objc_retainAutoreleaseReturnValue" => retain_auto, "_objc_autoreleaseReturnValue" => autorelease, "_objc_retainAutoreleasedReturnValue" => retain, "_objc_unsafeClaimAutoreleasedReturnValue" => same, "_objc_claimAutoreleasedReturnValue" => retain, "_objc_retainBlock" => block_copy, "_objc_storeStrong" => store_strong, "_objc_autoreleasePoolPush" => pool_push, "_objc_autoreleasePoolPop" => pool_pop,
    "_objc_storeWeak" => store_weak, "_objc_initWeak" => init_weak, "_objc_destroyWeak" => destroy_weak, "_objc_loadWeakRetained" => load_weak, "_objc_loadWeak" => load_weak_auto, "_objc_copyWeak" => copy_weak, "_objc_moveWeak" => move_weak, "_objc_setAssociatedObject" => set_assoc, "_objc_getAssociatedObject" => get_assoc, "_objc_removeAssociatedObjects" => nothing,
    "__Block_copy" => block_copy, "__Block_release" => block_release, "__Block_object_assign" => block_assign, "__Block_object_dispose" => block_dispose,
    "_objc_setHook_getClass" => hook_class, "_objc_setHook_getImageName" => hook_image, "_objc_setHook_lazyClassNamer" => hook_namer, "_objc_getClass" => get_class, "_objc_lookUpClass" => get_class, "_objc_getMetaClass" => get_meta, "_objc_getRequiredClass" => get_required, "_object_getClass" => object_class, "_object_setClass" => set_class, "_class_getName" => class_name, "_object_getClassName" => object_name, "_class_getSuperclass" => superclass, "_class_isMetaClass" => is_meta, "_object_isClass" => obj_is_class, "_class_getInstanceSize" => instance_size,
    "_sel_registerName" => sel_reg, "_sel_getUid" => sel_reg, "_sel_getName" => sel_get, "_class_getMethodImplementation" => imp_of, "_class_respondsToSelector" => responds, "_class_getInstanceMethod" => get_method, "_class_getClassMethod" => get_class_method, "_method_getImplementation" => method_imp, "_method_getTypeEncoding" => method_types, "_method_getName" => method_name, "_method_getNumberOfArguments" => method_args, "_method_setImplementation" => method_set, "_method_exchangeImplementations" => method_swap, "_class_addMethod" => add_method, "_class_replaceMethod" => replace_method,
    "_objc_allocateClassPair" => alloc_pair, "_objc_readClassPair" => read_pair, "__objc_realizeClassFromSwift" => read_pair, "_objc_registerClassPair" => register_pair, "_objc_disposeClassPair" => register_pair, "_class_addIvar" => add_ivar, "_class_getInstanceVariable" => get_ivar, "_ivar_getOffset" => ivar_offset, "_ivar_getName" => ivar_name, "_ivar_getTypeEncoding" => ivar_types, "_object_getIvar" => get_ivar_value, "_object_setIvar" => set_ivar_value, "_object_getInstanceVariable" => named_ivar, "_class_setIvarLayout" => ivar_layout, "_class_setWeakIvarLayout" => ivar_layout,
    "_objc_getProtocol" => get_proto, "_class_addProtocol" => add_proto, "_class_conformsToProtocol" => conforms, "_protocol_getName" => proto_name, "_protocol_getMethodDescription" => proto_method, "_class_copyMethodList" => method_list, "_class_copyPropertyList" => prop_list, "_class_getProperty" => get_prop, "_property_getName" => prop_name, "_property_getAttributes" => prop_attr, "_class_copyIvarList" => ivar_list, "_objc_getClassList" => class_list,
    "_objc_getProperty" => get_property, "_objc_setProperty" => set_property, "_objc_setProperty_atomic" => set_prop_atomic, "_objc_setProperty_nonatomic" => set_prop_atomic, "_objc_setProperty_atomic_copy" => set_prop_copy, "_objc_setProperty_nonatomic_copy" => set_prop_copy, "_objc_copyStruct" => copy_struct, "_objc_alloc" => alloc, "_objc_allocWithZone" => alloc, "_objc_alloc_init" => alloc_init, "_objc_opt_new" => opt_new, "_objc_opt_self" => opt_self, "_objc_opt_class" => crate::base::class_self, "_objc_opt_isKindOfClass" => opt_kind, "_objc_opt_respondsToSelector" => opt_responds,
    "_class_createInstance" => class_create, "_object_dispose" => dispose, "_objc_enumerationMutation" => mutated, "_objc_sync_enter" => sync_in, "_objc_sync_exit" => sync_out, "_objc_exception_throw" => throw, "_objc_exception_rethrow" => nothing, "_objc_begin_catch" => same, "_objc_end_catch" => nothing, "_objc_terminate" => nothing, "_objc_setUncaughtExceptionHandler" => nothing, "___objc_personality_v0" => personality, "___gxx_personality_v0" => personality, "___gcc_personality_v0" => personality, "_imp_implementationWithBlock" => imp_block,
}] }
/// A block as a method: the object takes the block's place, the block the object's.
extern "sysv64" fn imp_block(b: Id) -> usize {
    let b = block_copy(b);
    let f = unsafe { (*(b as *const Block)).f } as u64;
    let p = mem::take(0, 4096, mem::May { read: true, write: true, run: true }).unwrap();
    let mut code = vec![0x48, 0x89, 0xfe, 0x48, 0xbf]; code.extend((b as u64).to_le_bytes()); code.extend([0x49, 0xbb]); code.extend(f.to_le_bytes()); code.extend([0x41, 0xff, 0xe3]);
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), p as *mut u8, code.len()) }
    p
}
