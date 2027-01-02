//! Windows and menus that were drawn in Interface Builder (.nib). Both kinds are read: the older keyed archive and NIBArchive.
use crate::appkit::inner::*;
use crate::base::*;
use crate::c::{S, T};
use crate::geo::*;
use crate::gfx::{Font, Rgba};
use crate::objc::*;
use crate::{m, msg, path, system, table};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Clone, Debug)] pub enum Val { Nil, R(usize), I(i64), F(f64), S(String), D(Vec<u8>), L(Vec<Val>), M(Vec<(String, Val)>) }
#[derive(Clone, Debug, Default)] pub struct Ob { pub class: String, pub kv: Vec<(String, Val)>, pub raw: Option<Val> }
#[derive(Default)] pub struct Graph { pub ob: Vec<Ob>, pub top: Vec<(String, Val)> }

// ---- the two ways it is written down
fn be(b: &[u8]) -> u64 { b.iter().fold(0, |a, c| a << 8 | *c as u64) }
fn plist(d: &[u8]) -> Option<Val> {
    let t = d.get(d.len().checked_sub(32)?..)?; let (os, rs, n, top, tab) = (t[6] as usize, t[7] as usize, be(&t[8..16]) as usize, be(&t[16..24]) as usize, be(&t[24..32]) as usize);
    let at: Vec<usize> = (0..n).map(|i| d.get(tab + i * os..tab + (i + 1) * os).map(|b| be(b) as usize)).collect::<Option<_>>()?;
    fn one(d: &[u8], at: &[usize], rs: usize, i: usize, deep: usize) -> Option<Val> {
        if deep > 40 { return None } let p = *at.get(i)?; let h = *d.get(p)?; let (k, mut n, mut q) = (h >> 4, (h & 15) as usize, p + 1);
        if n == 15 && matches!(k, 4 | 5 | 6 | 10 | 12 | 13) { let w = 1 << (*d.get(q)? & 15); n = be(d.get(q + 1..q + 1 + w)?) as usize; q += 1 + w }
        let r = |j: usize| -> Option<usize> { Some(be(d.get(q + j * rs..q + (j + 1) * rs)?) as usize) };
        Some(match k {
            0 => match n { 8 => Val::I(0), 9 => Val::I(1), _ => Val::Nil }, 1 => { let b = d.get(q..q + (1 << n))?; Val::I(if b.len() == 8 { be(b) as i64 } else { be(&b[b.len().saturating_sub(8)..]) as i64 }) }
            2 => { let b = d.get(q..q + (1 << n))?; Val::F(if b.len() == 4 { f32::from_bits(be(b) as u32) as f64 } else { f64::from_bits(be(b)) }) } 3 => Val::F(f64::from_bits(be(d.get(q..q + 8)?))),
            4 => Val::D(d.get(q..q + n)?.to_vec()), 5 => Val::S(String::from_utf8_lossy(d.get(q..q + n)?).into_owned()), 6 => Val::S(String::from_utf16_lossy(&d.get(q..q + 2 * n)?.chunks(2).map(|c| be(c) as u16).collect::<Vec<_>>())),
            8 => Val::R(be(d.get(q..q + n + 1)?) as usize), 10 | 12 => Val::L((0..n).map(|j| one(d, at, rs, r(j)?, deep + 1)).collect::<Option<_>>()?),
            13 => Val::M((0..n).map(|j| { let k = match one(d, at, rs, r(j)?, deep + 1)? { Val::S(s) => s, _ => return None }; Some((k, one(d, at, rs, r(n + j)?, deep + 1)?)) }).collect::<Option<_>>()?), _ => return None,
        })
    }
    one(d, &at, rs, top, 0)
}
fn keyed(d: &[u8]) -> Option<Graph> {
    let Val::M(m) = plist(d)? else { return None }; let get = |k: &str| m.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let Val::L(l) = get("$objects")? else { return None }; let Val::M(top) = get("$top")? else { return None };
    let class = |v: &Val| -> String { if let Val::M(m) = v { m.iter().find(|x| x.0 == "$classname").and_then(|x| if let Val::S(s) = &x.1 { Some(s.clone()) } else { None }).unwrap_or_default() } else { String::new() } };
    let ob = l.iter().map(|v| match v { Val::M(m) => Ob { class: m.iter().find(|x| x.0 == "$class").and_then(|x| if let Val::R(i) = x.1 { l.get(i).map(&class) } else { None }).unwrap_or_default(), kv: m.iter().filter(|x| x.0 != "$class").cloned().collect(), raw: None }, Val::S(s) if s == "$null" => Ob { raw: Some(Val::Nil), ..Default::default() }, o => Ob { raw: Some(o.clone()), ..Default::default() } }).collect();
    Some(Graph { ob, top })
}
fn archive(d: &[u8]) -> Option<Graph> {
    let w = |i: usize| d.get(10 + i * 4..14 + i * 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let (on, oo, kn, ko, vn, vo, cn, co) = (w(2)?, w(3)?, w(4)?, w(5)?, w(6)?, w(7)?, w(8)?, w(9)?);
    let var = |p: &mut usize| -> Option<usize> { let (mut v, mut s) = (0, 0); loop { let b = *d.get(*p)?; *p += 1; v |= ((b & 127) as usize) << s; s += 7; if b & 128 != 0 || s > 56 { return Some(v) } } };
    let mut p = ko; let mut keys = vec![]; for _ in 0..kn { let n = var(&mut p)?; keys.push(String::from_utf8_lossy(d.get(p..p + n)?).into_owned()); p += n }
    let mut p = co; let mut names = vec![]; for _ in 0..cn { let n = var(&mut p)?; let x = var(&mut p)?; p += x * 4; names.push(String::from_utf8_lossy(d.get(p..p + n)?).trim_end_matches('\0').to_string()); p += n }
    let mut p = vo; let mut vals = vec![]; for _ in 0..vn {
        let k = keys.get(var(&mut p)?)?.clone(); let t = *d.get(p)?; p += 1; let mut take = |n: usize| -> Option<&[u8]> { let b = d.get(p..p + n)?; p += n; Some(b) };
        let v = match t { 0 => Val::I(take(1)?[0] as i8 as i64), 1 => Val::I(i16::from_le_bytes(take(2)?.try_into().ok()?) as i64), 2 => Val::I(i32::from_le_bytes(take(4)?.try_into().ok()?) as i64), 3 => Val::I(i64::from_le_bytes(take(8)?.try_into().ok()?)), 4 => Val::I(0), 5 => Val::I(1), 6 => Val::F(f32::from_le_bytes(take(4)?.try_into().ok()?) as f64), 7 => Val::F(f64::from_le_bytes(take(8)?.try_into().ok()?)), 8 => { let n = var(&mut p)?; let b = d.get(p..p + n)?.to_vec(); p += n; Val::D(b) } 9 => Val::Nil, 10 => Val::R(u32::from_le_bytes(take(4)?.try_into().ok()?) as usize), _ => return None };
        vals.push((k, v))
    }
    let mut p = oo; let mut ob = vec![]; for _ in 0..on {
        let (c, a, n) = (var(&mut p)?, var(&mut p)?, var(&mut p)?); let class = names.get(c)?.clone(); let kv = vals.get(a..a + n)?.to_vec();
        let find = |k: &str| kv.iter().find(|x| x.0 == k).map(|x| x.1.clone());
        // texts, numbers and lists are written out here; they become what the older kind has
        let items = || kv.iter().filter(|x| x.0 == "UINibEncoderEmptyKey").map(|x| x.1.clone()).collect::<Vec<_>>();
        ob.push(match class.as_str() {
            "NSString" | "NSMutableString" | "NSLocalizableString" => match find("NS.bytes") { Some(Val::D(b)) => Ob { raw: Some(Val::S(String::from_utf8_lossy(&b).into_owned())), ..Default::default() }, _ => Ob { class, kv, raw: None } },
            "NSNumber" => Ob { raw: Some(kv.iter().find(|x| x.0.starts_with("NS.")).map_or(Val::I(0), |x| x.1.clone())), ..Default::default() },
            "NSArray" | "NSMutableArray" | "NSSet" | "NSMutableSet" => Ob { kv: vec![("NS.objects".into(), Val::L(items()))], class, raw: None },
            "NSDictionary" | "NSMutableDictionary" => { let l = items(); Ob { kv: vec![("NS.keys".into(), Val::L(l.iter().step_by(2).cloned().collect())), ("NS.objects".into(), Val::L(l.iter().skip(1).step_by(2).cloned().collect()))], class, raw: None } }
            _ => Ob { class, kv, raw: None },
        })
    }
    let top = ob.first()?.kv.clone(); Some(Graph { ob, top })
}
pub fn parse(d: &[u8]) -> Option<Graph> { if d.starts_with(b"NIBArchive") { archive(d) } else if d.starts_with(b"bplist00") { keyed(d) } else { None } }

// ---- making the things that are written down
pub struct Coder { g: Graph, made: HashMap<usize, Id>, at: Vec<usize>, owner: Id, root: usize, nib: bool, rules: Vec<(usize, Id)>, new: Vec<Id>, bundle: Id, story: Id, ext: Vec<(String, Id)>, scene: Id, scene_at: usize, maker: Id }
impl Default for Coder { fn default() -> Coder { Coder { g: Graph::default(), made: HashMap::new(), at: vec![], owner: 0, root: usize::MAX, nib: false, rules: vec![], new: vec![], bundle: 0, story: 0, ext: vec![], scene: 0, scene_at: usize::MAX, maker: 0 } } }
fn co<'a>(c: Id) -> &'a mut Coder { own(c) }
fn val(c: Id, i: usize, k: &str) -> Option<Val> { co(c).g.ob.get(i)?.kv.iter().find(|x| x.0 == k).map(|x| x.1.clone()) }
fn raw(c: Id, v: Val) -> Val { match v { Val::R(i) => co(c).g.ob.get(i).and_then(|o| o.raw.clone()).unwrap_or(Val::R(i)), v => v } }
fn int(c: Id, i: usize, k: &str) -> Option<i64> { match raw(c, val(c, i, k)?) { Val::I(v) => Some(v), Val::F(v) => Some(v as i64), _ => None } }
fn real(c: Id, i: usize, k: &str) -> Option<f64> { match raw(c, val(c, i, k)?) { Val::I(v) => Some(v as f64), Val::F(v) => Some(v), Val::S(s) => s.parse().ok(), _ => None } }
fn words(c: Id, i: usize, k: &str) -> Option<String> { match raw(c, val(c, i, k)?) { Val::S(s) => Some(s), Val::D(d) => Some(String::from_utf8_lossy(&d).trim_end_matches('\0').into()), Val::I(v) => Some(v.to_string()), Val::F(v) => Some(Num::F(v).text()), Val::R(j) => words(c, j, "NS.string").or_else(|| words(c, j, "NSString")), _ => None } }
fn link(c: Id, i: usize, k: &str) -> Option<usize> { match val(c, i, k)? { Val::R(j) if !matches!(co(c).g.ob.get(j)?.raw, Some(Val::Nil)) => Some(j), _ => None } }
fn kind(c: Id, i: usize) -> String { co(c).g.ob.get(i).map_or(String::new(), |o| o.class.clone()) }
fn links(c: Id, i: usize, k: &str) -> Vec<usize> { let Some(j) = link(c, i, k) else { return vec![] }; match val(c, j, "NS.objects") { Some(Val::L(l)) => l.iter().filter_map(|v| if let Val::R(i) = v { Some(*i) } else { None }).collect(), _ => vec![] } }
fn get(c: Id, i: usize, k: &str) -> Id { match val(c, i, k) { Some(Val::R(j)) => make(c, j), Some(v) => plain(v), None => 0 } }
fn plain(v: Val) -> Id { match v { Val::S(s) => ns(s), Val::I(v) => autorelease(put("NSNumber", Num::I(v))), Val::F(v) => autorelease(put("NSNumber", Num::F(v))), Val::D(d) => autorelease(put("NSData", d)), _ => 0 } }
fn nums(s: &str) -> Vec<f64> { s.split(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | '+'))).filter_map(|s| s.parse().ok()).collect() }
fn floats(c: Id, i: usize, k: &str) -> Vec<f64> { match val(c, i, k).map(|v| raw(c, v)) { Some(Val::S(s)) => nums(&s), Some(Val::D(d)) => if d.first() == Some(&7) { d[1..].chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect() } else { nums(&String::from_utf8_lossy(&d)) }, _ => vec![] } }
fn rect(c: Id, i: usize, k: &str) -> Option<Rect> { let n = floats(c, i, k); (n.len() >= 4).then(|| r(n[0], n[1], n[2], n[3])) }
fn pair(c: Id, i: usize, k: &str) -> Option<Two> { let n = floats(c, i, k); (n.len() >= 2).then(|| Two(n[0], n[1])) }
fn color(c: Id, i: usize) -> Option<Rgba> {
    let n = |k: &str| match val(c, i, k).map(|v| raw(c, v)) { Some(Val::D(d)) => nums(&String::from_utf8_lossy(&d)), Some(Val::S(s)) => nums(&s), _ => vec![] };
    match int(c, i, "NSColorSpace")? { 1 | 2 => { let v = n("NSRGB"); (v.len() >= 3).then(|| [v[0], v[1], v[2], v.get(3).copied().unwrap_or(1.)]) } 3 | 4 => { let v = n("NSWhite"); (!v.is_empty()).then(|| [v[0], v[0], v[0], v.get(1).copied().unwrap_or(1.)]) } 6 => words(c, i, "NSColorName").and_then(|n| known(&n)).or_else(|| link(c, i, "NSColor").and_then(|j| color(c, j))), _ => None }
}
fn face(c: Id, i: usize) -> Id { let n = words(c, i, "NSName").unwrap_or_default(); let z = real(c, i, "NSSize").unwrap_or(13.); let k = named("NSFont").unwrap(); if n.is_empty() || n.starts_with('.') || n.contains("LucidaGrande") || n.contains("Helvetica") { if n.contains("Bold") || n.contains("Emphasized") { msg![Id; k, "boldSystemFontOfSize:", z => f64] } else { msg![Id; k, "systemFontOfSize:", z => f64] } } else { let f = msg![Id; k, "fontWithName:size:", ns(n) => Id, z => f64]; if f != 0 { f } else { msg![Id; k, "systemFontOfSize:", z => f64] } } }
fn picture_named(c: Id, n: &str) -> Id { if n.is_empty() { return 0 } let b = co(c).bundle; if b != 0 { let i = msg![Id; b, "imageForResource:", ns(n) => Id]; if i != 0 { return i } } msg![Id; named("NSImage").unwrap(), "imageNamed:", ns(n) => Id] }
fn make(c: Id, i: usize) -> Id {
    if let Some(o) = co(c).made.get(&i) { return *o }
    let Some(ob) = co(c).g.ob.get(i).cloned() else { return 0 };
    let keep = |o: Id| { if o != 0 { retain(o); } co(c).made.insert(i, o); o };
    if let Some(v) = ob.raw { return keep(plain(v)) }
    let list_of = |k: &str| -> Vec<Id> { match val(c, i, k) { Some(Val::L(l)) => l.iter().map(|v| match v { Val::R(j) => make(c, *j), v => plain(v.clone()) }).collect(), _ => vec![] } };
    if i == co(c).root { return keep(co(c).owner) }
    match ob.class.as_str() {
        "NSArray" | "NSMutableArray" | "NSSet" | "NSMutableSet" | "NSOrderedSet" => { let n = ob.class.replace("Ordered", ""); let set = n.ends_with("Set"); let l: Vec<Id> = list_of("NS.objects").into_iter().filter(|o| *o != 0).collect(); if set { let s = autorelease(new("NSMutableSet")); for o in l { msg![(); s, "addObject:", o => Id] } keep(s) } else { for o in &l { retain(*o); } keep(autorelease(put(&n, l))) } }
        "NSDictionary" | "NSMutableDictionary" => { let d = autorelease(new("NSMutableDictionary")); for (k, v) in list_of("NS.keys").into_iter().zip(list_of("NS.objects")) { if k != 0 && v != 0 { set(d, k, v) } } keep(d) }
        "NSMutableString" | "NSLocalizableString" | "NSString" => { let t = words(c, i, "NS.string").or_else(|| words(c, i, "NSDev")).unwrap_or_default(); keep(autorelease(put("NSMutableString", Str(t)))) }
        "NSData" | "NSMutableData" => { let d = match val(c, i, "NS.data").map(|v| raw(c, v)) { Some(Val::D(d)) => d, _ => vec![] }; keep(autorelease(put("NSMutableData", d))) }
        "NSColor" => keep(nscolor(color(c, i).unwrap_or([0., 0., 0., 1.]))), "NSFont" => keep(face(c, i)),
        "NSURL" => keep(system::url(words(c, i, "NS.relative").unwrap_or_default())), "NSDate" => keep(autorelease(put("NSDate", real(c, i, "NS.time").unwrap_or(0.)))),
        "NSCustomResource" => { let n = words(c, i, "NSResourceName").unwrap_or_default(); keep(if words(c, i, "NSClassName").as_deref() == Some("NSImage") { picture_named(c, &n) } else { 0 }) }
        "NSButtonImageSource" => keep(picture_named(c, &words(c, i, "NSImageName").unwrap_or_default())),
        "NSValue" => { if let Some(t) = pair(c, i, "NS.sizeval").or_else(|| pair(c, i, "NS.pointval")) { keep(msg![Id; named("NSValue").unwrap(), "valueWithSize:", t => Two]) } else if let Some(q) = rect(c, i, "NS.rectval") { keep(msg![Id; named("NSValue").unwrap(), "valueWithRect:", q => Rect]) } else { 0 } }
        "NSAttributedString" | "NSMutableAttributedString" => keep(autorelease(put("NSAttributedString", Attr { s: words(c, i, "NSString").unwrap_or_default(), runs: vec![] }))),
        "NSNull" => keep(null()),
        "NSUserDefaultsController" => keep(msg![Id; named("NSUserDefaultsController").unwrap(), "sharedUserDefaultsController"]),
        "NSMenu" => { let o = new("NSMenu"); co(c).made.insert(i, o); menu(c, i, o); o }
        "NSMenuItem" => { let o = new("NSMenuItem"); co(c).made.insert(i, o); line(c, i, o); o }
        "NSWindowTemplate" => { let o = window(c, i); co(c).made.insert(i, o); o }
        "NSLayoutConstraint" => { co(c).made.insert(i, 0); let attr = |k: &str| int(c, i, &format!("{k}V2")).or_else(|| int(c, i, k)).unwrap_or(0); let (a, b) = (get(c, i, "NSFirstItem"), get(c, i, "NSSecondItem")); if a == 0 || !(is(a, "NSView") || is(a, "NSLayoutGuide")) { return 0 } let k = appkit_con(a, attr("NSFirstAttribute"), int(c, i, "NSRelation").unwrap_or(0), b, attr("NSSecondAttribute"), real(c, i, "NSMultiplier").unwrap_or(1.), real(c, i, "NSConstantV2").or_else(|| real(c, i, "NSConstant")).unwrap_or_else(|| if val(c, i, "NSSymbolicConstant").is_some() { 20. } else { 0. }), real(c, i, "NSPriority").unwrap_or(1000.)); co(c).rules.push((i, k)); keep(k) }
        "NSCustomObject" | "NSCustomView" | "NSClassSwapper" => { let want = words(c, i, "NSClassName").unwrap_or_default(); if ob.class == "NSClassSwapper" && words(c, i, "NSOriginalClassName").is_some_and(|n| n.ends_with("Cell")) && crate::desk::own_cell(&want).is_none() { co(c).made.insert(i, 0); let o = get(c, i, "NSControlView"); co(c).made.insert(i, o); return o }
            let base = if ob.class == "NSCustomView" { "NSView".into() } else if ob.class == "NSClassSwapper" { words(c, i, "NSOriginalClassName").unwrap_or("NSObject".into()).replace("IBNSWindowController", "NSWindowController") } else { "NSObject".to_string() }; thing(c, i, &want, &base, ob.class != "NSClassSwapper") }
        "NSNibExternalObjectPlaceholder" => { let n = words(c, i, "NSExternalObjectPlaceholderIdentifier").unwrap_or_default(); let o = if n == "NSStoryboardPlaceholder" { co(c).story } else { co(c).ext.iter().find(|x| x.0 == n).map_or(0, |x| x.1) }; keep(o) }
        n if n.ends_with("SegueTemplate") => thing(c, i, "NSStoryboardSegueTemplate", "NSObject", false),
        "NSScroller" | "_NSCornerView" | "NSTableHeaderView" | "NSTouchBar" => { co(c).made.insert(i, 0); 0 }
        n if n.ends_with("Cell") => { // a cell and its view are one here, unless the program has cells of its own
            if crate::desk::own_cell(n).is_some() { return thing(c, i, n, n, false) }
            co(c).made.insert(i, 0); let o = get(c, i, "NSControlView"); co(c).made.insert(i, o); o }
        n => thing(c, i, n, n, false),
    }
}
/// An object of a class the program or we have.
fn thing(c: Id, i: usize, want: &str, base: &str, bare: bool) -> Id {
    if want == "FirstResponder" { co(c).made.insert(i, 0); return 0 }
    let view = |n: &str| n != "NSObject" && named(n).is_some_and(|k| kind_of(k, named("NSView").unwrap()));
    let seen = ["NSFrame", "NSFrameSize", "NSvFlags", "NSSubviews"].iter().any(|k| val(c, i, k).is_some());
    // what looks like a view has to be one
    let k = match named(want) { Some(k) if !seen || kind_of(k, named("NSView").unwrap()) => k, _ => { if want != base || seen { wish(format!("class {want}")) } named(if view(base) { base } else if seen { "NSView" } else if named(base).is_some() { base } else { "NSObject" }).unwrap() } };
    if kind_of(k, named("NSApplication").unwrap()) { let a = msg![Id; k, "sharedApplication"]; co(c).made.insert(i, a); return a }
    if i == co(c).scene_at && co(c).maker != 0 { co(c).at.push(i); let o = call(std::mem::take(&mut co(c).maker), c, 0, 0); co(c).at.pop(); if o != 0 { retain(o); co(c).made.insert(i, o); co(c).new.push(o); return o } }
    let o = msg![Id; k, "alloc"]; co(c).made.insert(i, o); co(c).at.push(i);
    let n = if bare && !seen { msg![Id; o, "init"] } else if bare { let f = frame(c, i); let n = msg![Id; o, "initWithFrame:", f => Rect]; if n != 0 { inside(c, i, n) } n } else if answers(o, sel("initWithCoder:")) { msg![Id; o, "initWithCoder:", c => Id] } else { msg![Id; o, "init"] };
    co(c).at.pop(); co(c).made.insert(i, n); if n != 0 { co(c).new.push(n) } n
}
fn frame(c: Id, i: usize) -> Rect { rect(c, i, "NSFrame").or_else(|| pair(c, i, "NSFrameSize").map(|t| r(0., 0., t.0, t.1))).unwrap_or_default() }
/// What every view has: its place, how it stretches, what is in it.
fn inside(c: Id, i: usize, o: Id) {
    let x = v(o); x.f = frame(c, i); let fl = int(c, i, "NSvFlags").unwrap_or(0) as u32; x.mask = (fl & 0x3f) as u64; x.hidden = fl & 0x8000_0000 != 0; x.auto = int(c, i, "NSDoNotTranslateAutoresizingMask").unwrap_or(0) == 0;
    if let Some(a) = real(c, i, "NSAlpha") { x.alpha = a } if let Some(n) = words(c, i, "NSReuseIdentifierKey").or_else(|| words(c, i, "NSUserInterfaceItemIdentifier")) { msg![(); o, "setIdentifier:", ns(n) => Id] } if let Some(t) = int(c, i, "NSTag") { x.tag = t }
    if let Some(s) = pair(c, i, "NSHuggingPriority") { x.hug = s.0 }
    for s in links(c, i, "NSSubviews") { let s = make(c, s); if s != 0 && is(s, "NSView") { add(o, s, None) } }
    for k in links(c, i, "NSViewConstraints") { make(c, k); }
}
pub fn read_cell(s: Id, c: Id) { if let Some(i) = co(c).at.last().copied() { control(c, i, Some(i), s); let o = get(c, i, "NSControlView"); msg![(); s, "setControlView:", o => Id] } }
/// The view that is being read takes what the file says about it.
fn read_view(s: Id, c: Id) -> Id {
    let Some(i) = co(c).at.last().copied() else { return s };
    // what our own class sets up first, past what the program has put over it
    let mut k = class_of(s); while let Some(n) = info(k) { if n.ours && !n.ghost { break } k = n.sup }
    if let Some((f, _)) = method(k, sel("initWithFrame:")) { let f: extern "sysv64" fn(Id, Sel, Rect) -> Id = unsafe { std::mem::transmute(f) }; f(s, sel("initWithFrame:"), frame(c, i)); }
    inside(c, i, s); let x = v(s);
    let mut cell = link(c, i, "NSCell"); if let Some(j) = cell { let n = kind(c, j); let n = if n == "NSClassSwapper" { words(c, j, "NSClassName").unwrap_or_default() } else { n }; if crate::desk::own_cell(&n).is_some() { let k = make(c, j); crate::desk::set_cell(s, k); cell = None } else { co(c).made.insert(j, s); } }
    if is(s, "NSControl") { control(c, i, cell, s) }
    if is(s, "NSScrollView") { if let Some(j) = link(c, i, "NSContentView") { make(c, j); } }
    if is(s, "NSClipView") { if let Some(j) = link(c, i, "NSDocView") { let d = make(c, j); if d != 0 && v(d).sup != s { add(s, d, None) } } if let Some(b) = rect(c, i, "NSBounds") { x.b = Two(b.x, b.y) } }
    if is(s, "NSBox") { x.kind = match int(c, i, "NSBoxType").unwrap_or(0) { 2 => 2, 4 => 4, _ => 0 }; if let Some(j) = link(c, i, "NSTitleCell") { let t = words(c, j, "NSContents").unwrap_or_default(); if int(c, i, "NSTitlePosition") != Some(0) { msg![(); s, "setTitle:", ns(t) => Id] } } if let Some(j) = link(c, i, "NSContentView") { make(c, j); } }
    if is(s, "NSProgressIndicator") { let fl = int(c, i, "NSpiFlags").unwrap_or(0); x.min = real(c, i, "NSMinValue").unwrap_or(0.); x.max = real(c, i, "NSMaxValue").unwrap_or(100.); x.mixed = fl & 2 != 0; if fl & 0x1000 != 0 { x.kind = 1 } }
    if is(s, "NSTextView") { let st = link(c, i, "NSTextContainer").and_then(|t| link(c, t, "NSLayoutManager")).and_then(|l| link(c, l, "NSTextStorage")); if let Some(t) = st { msg![(); s, "setString:", ns(words(c, t, "NSString").unwrap_or_default()) => Id] } if let Some(d) = link(c, i, "NSSharedData") { let fl = int(c, d, "NSFlags").unwrap_or(0x3); x.edit = fl & 2 != 0; x.can_select = fl & 1 != 0; if let Some(b) = link(c, d, "NSBackgroundColor") { x.bg = color(c, b) } } let d = get(c, i, "NSDelegate"); if d != 0 { x.delegate = watch(d) } }
    if is(s, "NSTabView") { for t in links(c, i, "NSTabViewItems") { let it = make(c, t); msg![(); s, "addTabViewItem:", it => Id] } let t = get(c, i, "NSSelectedTabViewItem"); if t != 0 { msg![(); s, "selectTabViewItem:", t => Id] } }
    if is(s, "NSSplitView") { x.tall = int(c, i, "NSIsVertical").unwrap_or(0) != 0 }
    if is(s, "NSTableView") { let fl = int(c, i, "NSTvFlags").unwrap_or(0x1000_0000) as u32; msg![(); s, "setAllowsMultipleSelection:", fl & 0x800_0000 != 0 => bool]; msg![(); s, "setAllowsEmptySelection:", fl & 0x1000_0000 != 0 => bool]; if link(c, i, "NSHeaderView").is_none() { msg![(); s, "setHeaderView:", 0 => Id] } if let Some(k) = link(c, i, "NSBackgroundColor") { x.bg = color(c, k) } let d = get(c, i, "NSTableViewArchivedReusableViewsKey"); if d != 0 { set_assoc(s, 96, d, 1) } for t in links(c, i, "NSTableColumns") { let j = t; let t = make(c, t); if t != 0 { if let Some(k) = link(c, j, "NSDataCell") { let n = kind(c, k); if !matches!(n.as_str(), "NSTextFieldCell") { let o = thing(c, k, &if n == "NSClassSwapper" { words(c, k, "NSClassName").unwrap_or_default() } else { n.clone() }, &n, false); if o != 0 && is(o, "NSCell") { msg![(); t, "setDataCell:", o => Id] } } } let p = get(c, j, "NSSortDescriptorPrototype"); if p != 0 { msg![(); t, "setSortDescriptorPrototype:", p => Id] } if int(c, j, "NSHidden") == Some(1) { msg![(); t, "setHidden:", true => bool] } } msg![(); s, "addTableColumn:", t => Id] } if let Some(h) = real(c, i, "NSRowHeight") { msg![(); s, "setRowHeight:", h => f64] } for (k, m) in [("NSDataSource", "setDataSource:"), ("NSDelegate", "setDelegate:")] { let d = get(c, i, k); if d != 0 { perform(s, sel(m), d, 0); } } }
    if is(s, "NSColorWell") { if let Some(k) = link(c, i, "NSColor") { x.fg = color(c, k) } }
    s
}
fn control(c: Id, i: usize, cell: Option<usize>, s: Id) {
    let x = v(s); let j = cell.unwrap_or(i);
    let (f1, f2) = (int(c, j, "NSCellFlags").unwrap_or(0) as u32, int(c, j, "NSCellFlags2").unwrap_or(0) as u32);
    x.off = f1 & 0x2000_0000 != 0; if let Some(k) = link(c, j, "NSSupport") { if kind(c, k) == "NSFont" { let f = make(c, k); msg![(); s, "setFont:", f => Id] } }
    if let Some(t) = int(c, i, "NSTag").or_else(|| int(c, j, "NSTag")) { x.tag = t }
    msg![(); s, "setAlignment:", int(c, i, "NSControlTextAlignment").unwrap_or((f2 >> 26 & 7) as i64) => i64];
    let sel_of = |k: &str| words(c, j, k).or_else(|| words(c, i, k)); if let Some(a) = sel_of("NSAction") { x.sel = sel(&a) } for (o, k) in [(j, "NSTarget"), (i, "NSTarget")] { let t = get(c, o, k); if t != 0 { x.target = watch(t) } }
    let say = words(c, j, "NSContents").unwrap_or_default();
    if is(s, "NSPopUpButton") {
        let fl = int(c, j, "NSPullDown").unwrap_or(0) != 0; x.mixed = fl; if let Some(m) = link(c, j, "NSMenu") { for q in links(c, m, "NSMenuItems") { let o = make(c, q); retain(o); x.list.push(o) } }
        x.state = int(c, j, "NSSelectedIndex").unwrap_or(0).max(0); if val(c, j, "NSSelectedIndex").is_none() { if let Some(q) = link(c, j, "NSMenuItem") { let o = make(c, q); if let Some(n) = x.list.iter().position(|q| *q == o) { x.state = n as i64 } } }
    } else if is(s, "NSButton") {
        let (b, b2) = (int(c, j, "NSButtonFlags").unwrap_or(0) as u32, int(c, j, "NSButtonFlags2").unwrap_or(0) as u32);
        let src = ["NSAlternateImage", "NSNormalImage"].iter().filter_map(|k| link(c, j, k)).find_map(|k| words(c, k, "NSImageName").or_else(|| words(c, k, "NSResourceName"))).unwrap_or_default();
        let t = int(c, j, "NSAuxButtonType").unwrap_or(if src.contains("Switch") { 3 } else if src.contains("Radio") { 4 } else { 7 });
        msg![(); s, "setButtonType:", t => i64]; msg![(); s, "setTitle:", ns(say) => Id]; x.state = (f1 & 0x8000_0000 != 0) as i64; x.flat = matches!(t, 3 | 4) || b & 0x0080_0000 == 0 && b & 0x4000 == 0;
        if !matches!(t, 3 | 4) && !src.contains("Switch") { if let Some(k) = link(c, j, "NSNormalImage") { let p = make(c, k); if p != 0 { msg![(); s, "setImage:", p => Id] } } }
        if let Some(k) = words(c, j, "NSKeyEquivalent") { msg![(); s, "setKeyEquivalent:", ns(k) => Id]; msg![(); s, "setKeyEquivalentModifierMask:", ((b2 >> 8) as u64) << 8 & 0x1e_0000 => u64] }
    } else if is(s, "NSTextField") {
        x.s = say; x.edit = f1 & 0x1000_0000 != 0; x.can_select = f1 & 0x20_0000 != 0 || x.edit; x.flat = f1 & 0xc0_0000 == 0; x.hint = words(c, j, "NSPlaceholderString").unwrap_or_default(); x.wrap = f2 >> 9 & 7 == 0 && f1 & 0x10_0000 == 0;
        if let Some(k) = link(c, j, "NSTextColor") { x.fg = color(c, k) } if int(c, j, "NSDrawsBackground") == Some(1) { if let Some(k) = link(c, j, "NSBackgroundColor") { x.bg = color(c, k); x.paints = true } }
        let d = get(c, i, "NSDelegate"); if d != 0 { x.delegate = watch(d) }
    } else if is(s, "NSSlider") { x.min = real(c, j, "NSMinValue").unwrap_or(0.); x.max = real(c, j, "NSMaxValue").unwrap_or(1.); x.val = real(c, j, "NSValue").unwrap_or(0.); x.tall = int(c, j, "NSVertical").unwrap_or(0) != 0 || x.f.h > x.f.w && !is(s, "NSStepper") }
    else if is(s, "NSImageView") { let p = get(c, j, "NSContents"); if p != 0 && is(p, "NSImage") { msg![(); s, "setImage:", p => Id] } }
    else if is(s, "NSSegmentedControl") { let l = links(c, j, "NSSegmentImages"); msg![(); s, "setSegmentCount:", l.len() as i64 => i64]; for (n, q) in l.into_iter().enumerate() { msg![(); s, "setLabel:forSegment:", ns(words(c, q, "NSSegmentItemLabel").unwrap_or_default()) => Id, n as i64 => i64]; if int(c, q, "NSSegmentItemSelected") == Some(1) { x.state = n as i64 } } if let Some(n) = int(c, j, "NSSelectedSegment") { x.state = n } }
}
fn menu(c: Id, i: usize, o: Id) {
    let x = own::<Menu>(o); x.title = words(c, i, "NSTitle").unwrap_or_default(); x.auto = int(c, i, "NSNoAutoenable").unwrap_or(0) == 0;
    for q in links(c, i, "NSMenuItems") { let k = make(c, q); if k != 0 { msg![(); o, "addItem:", k => Id] } }
    match words(c, i, "NSName").as_deref() { Some("_NSMainMenu") if co(c).nib => { let a = APP.load(std::sync::atomic::Ordering::Relaxed); if a != 0 { msg![(); a, "setMainMenu:", o => Id] } } Some("_NSWindowsMenu") => app().windows_menu = o, _ => () }
}
fn line(c: Id, i: usize, o: Id) {
    let x = own::<Item>(o); x.title = words(c, i, "NSTitle").unwrap_or_default(); x.key = words(c, i, "NSKeyEquiv").unwrap_or_default(); x.mods = int(c, i, "NSKeyEquivModMask").unwrap_or(0) as u64; x.line = int(c, i, "NSIsSeparator") == Some(1); x.off = int(c, i, "NSIsDisabled") == Some(1); x.hidden = int(c, i, "NSIsHidden") == Some(1); x.state = int(c, i, "NSState").unwrap_or(0); x.tag = int(c, i, "NSTag").unwrap_or(0);
    if let Some(a) = words(c, i, "NSAction") { if a != "submenuAction:" { x.sel = sel(&a) } } x.target = get(c, i, "NSTarget"); let s = get(c, i, "NSSubmenu"); if s != 0 { msg![(); o, "setSubmenu:", s => Id] } let p = get(c, i, "NSImage"); if p != 0 { x.image = p }
}
fn window(c: Id, i: usize) -> Id {
    let f = rect(c, i, "NSWindowRect").unwrap_or(r(100., 100., 400., 300.)); let n = words(c, i, "NSWindowClass").unwrap_or("NSWindow".into()); let w = named("NSWindow").unwrap(); let k = named(&n).filter(|k| kind_of(*k, w)).unwrap_or(w);
    let fl = int(c, i, "NSWTFlags").unwrap_or(0) as u32; let o = msg![Id; msg![Id; k, "alloc"], "initWithContentRect:styleMask:backing:defer:", f => Rect, int(c, i, "NSWindowStyleMask").unwrap_or(15) as u64 => u64, 2u64 => u64, fl & 0x2000_0000 != 0 => bool];
    if o == 0 { return 0 } co(c).made.insert(i, o); msg![(); o, "setTitle:", ns(words(c, i, "NSWindowTitle").unwrap_or_default()) => Id]; msg![(); o, "setReleasedWhenClosed:", fl & 0x4000_0000 == 0 => bool];
    if let Some(m) = pair(c, i, "NSWindowContentMinSize") { msg![(); o, "setContentMinSize:", m => Two] }
    let q = get(c, i, "NSWindowView"); if q != 0 { msg![(); o, "setContentView:", q => Id] } if let Some(t) = words(c, i, "NSUserInterfaceItemIdentifier") { msg![(); o, "setIdentifier:", ns(t) => Id] } co(c).new.push(o);
    // most are in the middle of the screen; the file's own place is that of the screen it was drawn on
    if let Some(sc) = rect(c, i, "NSScreenRect") { let z = crate::screen::size(); let (x, y) = ((f.x / (sc.w - f.w).max(1.)).clamp(0., 1.) * (z.0 - f.w).max(0.), (f.y / (sc.h - f.h).max(1.)).clamp(0., 1.) * (z.1 - f.h).max(0.)); msg![(); o, "setFrameOrigin:", Two(x.round(), y.round()) => Two] } o
}
fn appkit_con(a: Id, at: i64, rel: i64, b: Id, bt: i64, k: f64, x: f64, p: f64) -> Id { let o = crate::appkit::con_new(a, at, rel, b, bt, k, x); msg![(); o, "setPriority:", p as f32 => f32]; o }

// ---- what is tied to what
static TIES: Mutex<Vec<(Id, String, Id, String)>> = Mutex::new(vec![]); // a control, what of it, whose value, which one
fn bound(o: Id, k: &str) -> Id { let o2 = if let Some(r) = k.strip_prefix("values.") { let _ = o; return msg![Id; msg![Id; named("NSUserDefaults").unwrap(), "standardUserDefaults"], "objectForKey:", ns(r) => Id] } else { k }; msg![Id; o, "valueForKeyPath:", ns(o2) => Id] }
fn show(s: Id, what: &str, x: Id) {
    let n = || if x == 0 { 0. } else { msg![f64; x, "doubleValue"] };
    match what { "value" if is(s, "NSButton") => v(s).state = (n() != 0.) as i64, "value" if is(s, "NSSlider") => v(s).val = n(), "value" => msg![(); s, "setObjectValue:", if x == 0 { ns("") } else { x } => Id], "hidden" => v(s).hidden = n() != 0., "enabled" => v(s).off = n() == 0., "title" | "label" if x != 0 => msg![(); s, "setTitle:", x => Id], "selectedTag" => { msg![bool; s, "selectItemWithTag:", n() as i64 => i64]; } "selectedIndex" => v(s).state = n() as i64, _ => return }
    if is(s, "NSView") { relay(s) }
}
pub fn refresh() { for (s, w, o, k) in TIES.lock().unwrap().clone() { show(s, &w, bound(o, &k)) } }
/// A person changed a control: what it is tied to changes too.
pub fn changed(s: Id) {
    let l: Vec<_> = TIES.lock().unwrap().iter().filter(|t| t.0 == s).cloned().collect(); if l.is_empty() { return }
    for (s, w, o, k) in l { let x = match w.as_str() { "value" if is(s, "NSButton") => autorelease(put("NSNumber", Num::B(v(s).state != 0))), "value" if is(s, "NSSlider") => autorelease(put("NSNumber", Num::F(v(s).val))), "value" => msg![Id; s, "stringValue"], "selectedTag" => autorelease(put("NSNumber", Num::I(msg![i64; s, "selectedTag"]))), "selectedIndex" => autorelease(put("NSNumber", Num::I(v(s).state))), _ => continue };
        if let Some(r) = k.strip_prefix("values.") { msg![(); msg![Id; named("NSUserDefaults").unwrap(), "standardUserDefaults"], "setObject:forKey:", x => Id, ns(r) => Id] } else { msg![(); o, "setValue:forKeyPath:", x => Id, ns(k) => Id] } }
    refresh()
}
fn tie(c: Id, i: usize) {
    let (s, d) = (get(c, i, "NSSource"), get(c, i, "NSDestination")); let n = words(c, i, "NSLabel").unwrap_or_default();
    match kind(c, i).as_str() {
        "NSNibOutletConnector" | "NSIBOutletConnector" if n == "sceneController" => co(c).scene = d,
        "NSNibOutletConnector" | "NSIBOutletConnector" => { if s != 0 { let set = format!("set{}{}:", n.get(..1).unwrap_or("").to_uppercase(), n.get(1..).unwrap_or("")); if answers(s, sel(&set)) { perform(s, sel(&set), d, 0); } else { crate::fill::outlet(s, &n, d) } } }
        "NSNibControlConnector" | "NSIBActionConnector" => { if s != 0 { if is(s, "NSMenuItem") { let x = own::<Item>(s); x.target = watch(d); x.sel = sel(&n) } else if is(s, "NSControl") { let x = v(s); x.target = watch(d); x.sel = sel(&n) } else if answers(s, sel("setAction:")) { msg![(); s, "setTarget:", d => Id]; msg![(); s, "setAction:", sel(&n) => Sel] } } }
        "NSNibBindingConnector" => { let (w, k) = (words(c, i, "NSBinding").unwrap_or_default(), words(c, i, "NSKeyPath").unwrap_or_default()); if s != 0 && d != 0 && is(s, "NSView") { TIES.lock().unwrap().push((s, w, d, k)) } }
        "NSIBUserDefinedRuntimeAttributesConnector" => { let (o, k, x) = (get(c, i, "NSObject"), get(c, i, "NSKeyPaths"), get(c, i, "NSValues")); if o != 0 { for (k, x) in items(k).into_iter().zip(items(x)) { msg![(); o, "setValue:forKeyPath:", x => Id, k => Id] } } }
        "NSIBHelpConnector" => { if s != 0 || d != 0 { let t = words(c, i, "NSMarker").unwrap_or_default(); let o = if d != 0 { d } else { s }; if is(o, "NSView") { msg![(); o, "setToolTip:", ns(t) => Id] } } }
        n => wish(format!("nib {n}")),
    }
}
/// Brings a file's windows and menus to life and gives what stands at its top.
pub fn load(d: &[u8], owner: Id, bundle: Id) -> Option<Vec<Id>> { load_scene(d, owner, bundle, 0, vec![], 0).map(|r| r.0) }
/// The same for a part of a storyboard: what its stand-ins mean is given, and the scene's controller is given back.
pub fn load_scene(d: &[u8], owner: Id, bundle: Id, story: Id, ext: Vec<(String, Id)>, maker: Id) -> Option<(Vec<Id>, Id)> {
    let g = parse(d)?; let Some(Val::R(data)) = g.top.iter().find(|x| x.0 == "IB.objectdata").map(|x| x.1.clone()) else { return None };
    let c = put("NSKeyedUnarchiver", Coder { g, owner, nib: true, bundle, story, ext, maker, ..Default::default() });
    co(c).root = link(c, data, "NSRoot").unwrap_or(usize::MAX);
    if maker != 0 { co(c).scene_at = links(c, data, "NSConnections").into_iter().find(|i| words(c, *i, "NSLabel").as_deref() == Some("sceneController")).and_then(|i| link(c, i, "NSDestination")).unwrap_or(usize::MAX) }
    let all = links(c, data, "NSObjectsKeys"); let mut tops = vec![];
    for i in &all { let o = make(c, *i); if o != 0 && o != owner && matches!(kind(c, *i).as_str(), "NSWindowTemplate" | "NSCustomObject" | "NSMenu" | "NSCustomView" | "NSViewController") || o != 0 && o != owner && !tops.contains(&o) && is(o, "NSTableCellView") { tops.push(o) } }
    for (_, k) in std::mem::take(&mut co(c).rules) { crate::appkit::con_on(k, true) }
    for i in links(c, data, "NSConnections") { tie(c, i) }
    let n0 = TIES.lock().unwrap().len(); if n0 > 0 { refresh() }
    let mut new = std::mem::take(&mut co(c).new); let mut seen = std::collections::HashSet::new(); new.retain(|o| seen.insert(*o)); if owner != 0 && !is(owner, "NSApplication") { new.push(owner) }
    for o in new { if answers(o, sel("awakeFromNib")) { msg![(); o, "awakeFromNib"] } }
    let vis: Vec<Id> = links(c, data, "NSVisibleWindows").into_iter().map(|i| make(c, i)).collect(); for w in vis { if w != 0 && is(w, "NSWindow") { msg![(); w, "makeKeyAndOrderFront:", 0 => Id] } }
    Some((tops, co(c).scene))
}
pub fn kind_here(c: Id) -> String { co(c).at.last().map_or(String::new(), |i| kind(c, *i)) }
pub fn file_in(dir: &str, n: &str) -> Option<Vec<u8>> { ["", "/keyedobjects.nib", "/keyedobjects-101300.nib", "/keyedobjects-110000.nib", "/runtime.nib"].iter().find_map(|f| { let p = path::host(&format!("{dir}/{n}.nib{f}")); if p.is_file() { std::fs::read(&p).ok() } else { None } }) }
/// The file for a name, in the languages a bundle has.
pub fn find(bundle: Id, name: &str) -> Option<Vec<u8>> {
    let n = name.trim_end_matches(".nib").trim_end_matches(".xib"); let b = if bundle == 0 { system::main_bundle() } else { bundle }; let at = text(msg![Id; b, "resourcePath"]);
    for d in ["", "Base.lproj/", "en.lproj/", "English.lproj/", "en-US.lproj/", "en-GB.lproj/"] { for f in ["", "/keyedobjects.nib", "/keyedobjects-101300.nib", "/keyedobjects-110000.nib", "/runtime.nib"] { let p = path::host(&format!("{at}/{d}{n}.nib{f}")); if p.is_file() && let Ok(b) = std::fs::read(&p) { return Some(b) } } }
    None
}
pub fn bring(bundle: Id, name: &str, owner: Id) -> Option<Vec<Id>> { let r = find(bundle, name).and_then(|d| load(&d, owner, if bundle == 0 { system::main_bundle() } else { bundle })); if r.is_none() { wish(format!("nib {name}")) } r }
fn deep(c: Id, k: Id) -> Id { let n = text(k); match co(c).at.last().copied() { Some(i) => get(c, i, &n), None => match co(c).g.top.iter().find(|x| x.0 == n).map(|x| x.1.clone()) { Some(Val::R(i)) => make(c, i), Some(v) => plain(v), None => 0 } } }
fn here(c: Id, k: Id) -> Option<Val> { let n = text(k); match co(c).at.last().copied() { Some(i) => val(c, i, &n), None => co(c).g.top.iter().find(|x| x.0 == n).map(|x| x.1.clone()) }.map(|v| raw(c, v)) }
fn number(c: Id, k: Id) -> f64 { match here(c, k) { Some(Val::I(v)) => v as f64, Some(Val::F(v)) => v, _ => 0. } }
/// A text out of a thing that the current one leads to.
pub fn inner_text(c: Id, a: &str, b: &str) -> String { co(c).at.last().copied().and_then(|i| link(c, i, a)).and_then(|j| words(c, j, b)).unwrap_or_default() }
pub fn begin() {
    class("NSCoder", "NSObject", &[m!("allowsKeyedCoding", |s| -> bool { true })], &[]);
    class_with::<Coder>("NSKeyedUnarchiver", "NSCoder", &[
        m!("initForReadingWithData:", |s, d: Id| -> Id { if let Some(g) = parse(own::<Vec<u8>>(d)) { co(s).g = g } s }), m!("initForReadingFromData:error:", |s, d: Id, e: *mut Id| -> Id { match parse(own::<Vec<u8>>(d)) { Some(g) => { co(s).g = g; s } None => 0 } }),
        m!("decodeObjectForKey:", |s, k: Id| -> Id { deep(s, k) }), m!("decodeObjectOfClass:forKey:", |s, c: usize, k: Id| -> Id { deep(s, k) }), m!("decodeObjectOfClasses:forKey:", |s, c: Id, k: Id| -> Id { deep(s, k) }), m!("decodePropertyListForKey:", |s, k: Id| -> Id { deep(s, k) }), m!("containsValueForKey:", |s, k: Id| -> bool { here(s, k).is_some() }),
        m!("decodeBoolForKey:", |s, k: Id| -> bool { number(s, k) != 0. }), m!("decodeIntForKey:", |s, k: Id| -> i32 { number(s, k) as i32 }), m!("decodeInt32ForKey:", |s, k: Id| -> i32 { number(s, k) as i32 }), m!("decodeInt64ForKey:", |s, k: Id| -> i64 { number(s, k) as i64 }), m!("decodeIntegerForKey:", |s, k: Id| -> i64 { number(s, k) as i64 }), m!("decodeDoubleForKey:", |s, k: Id| -> f64 { number(s, k) }), m!("decodeFloatForKey:", |s, k: Id| -> f32 { number(s, k) as f32 }),
        m!("finishDecoding", |s| -> () {}), m!("setRequiresSecureCoding:", |s, o: bool| -> () {}), m!("requiresSecureCoding", |s| -> bool { false }), m!("error", |s| -> Id { 0 }),
    ], &[m!("unarchiveObjectWithData:", |c, d: Id| -> Id { if d == 0 { return 0 } let Some(g) = parse(own::<Vec<u8>>(d)) else { return 0 }; let u = autorelease(put("NSKeyedUnarchiver", Coder { g, ..Default::default() })); deep(u, ns("root")) }), m!("unarchivedObjectOfClass:fromData:error:", |c, k: usize, d: Id, e: *mut Id| -> Id { msg![Id; c, "unarchiveObjectWithData:", d => Id] }), m!("unarchivedObjectOfClasses:fromData:error:", |c, k: Id, d: Id, e: *mut Id| -> Id { msg![Id; c, "unarchiveObjectWithData:", d => Id] })]);
    extend("NSView", &[m!("initWithCoder:", |s, c: Id| -> Id { read_view(s, c) })], &[]);
    extend("NSObject", &[m!("awakeFromNib", |s| -> () {}), m!("prepareForInterfaceBuilder", |s| -> () {}), m!("bind:toObject:withKeyPath:options:", |s, w: Id, o: Id, k: Id, p: Id| -> () { if is(s, "NSView") { TIES.lock().unwrap().push((s, text(w), o, text(k))); show(s, &text(w), bound(o, &text(k))) } }), m!("unbind:", |s, w: Id| -> () { let w = text(w); TIES.lock().unwrap().retain(|t| t.0 != s || t.1 != w) })], &[]);
    extend("NSBundle", &[m!("loadNibNamed:owner:topLevelObjects:", |s, n: Id, o: Id, t: *mut Id| -> bool { match bring(s, &text(n), o) { Some(l) => { if !t.is_null() { unsafe { *t = list(l) } } true } None => false } }), m!("loadNibFile:externalNameTable:withZone:", |s, n: Id, t: Id, z: usize| -> bool { bring(s, &text(n), msg![Id; t, "objectForKey:", ns("NSOwner") => Id]).is_some() })], &[m!("loadNibNamed:owner:", |c, n: Id, o: Id| -> bool { bring(0, &text(n), o).is_some() })]);
    class_with::<Option<(Vec<u8>, Id)>>("NSNib", "NSObject", &[m!("initWithNibNamed:bundle:", |s, n: Id, b: Id| -> Id { *own::<Option<(Vec<u8>, Id)>>(s) = find(b, &text(n)).map(|d| (d, b)); if own::<Option<(Vec<u8>, Id)>>(s).is_some() { s } else { 0 } }), m!("initWithCoder:", |s, c: Id| -> Id { let d = msg![Id; c, "decodeObjectForKey:", ns("NSNibFileData") => Id]; if d != 0 && is(d, "NSData") { *own::<Option<(Vec<u8>, Id)>>(s) = Some((own::<Vec<u8>>(d).clone(), 0)) } s }), m!("initWithNibData:bundle:", |s, d: Id, b: Id| -> Id { *own::<Option<(Vec<u8>, Id)>>(s) = Some((own::<Vec<u8>>(d).clone(), b)); s }), m!("instantiateWithOwner:topLevelObjects:", |s, o: Id, t: *mut Id| -> bool { let Some((d, b)) = own::<Option<(Vec<u8>, Id)>>(s).clone() else { return false }; let b = if b == 0 { system::main_bundle() } else { b }; match load(&d, o, b) { Some(l) => { if !t.is_null() { unsafe { *t = list(l) } } true } None => false } })], &[]);
    class("NSUserDefaultsController", "NSObject", &[m!("values", |s| -> Id { s }), m!("defaults", |s| -> Id { msg![Id; named("NSUserDefaults").unwrap(), "standardUserDefaults"] }), m!("valueForKey:", |s, k: Id| -> Id { if text(k) == "values" { s } else { msg![Id; msg![Id; named("NSUserDefaults").unwrap(), "standardUserDefaults"], "objectForKey:", k => Id] } }), m!("setValue:forKey:", |s, x: Id, k: Id| -> () { msg![(); msg![Id; named("NSUserDefaults").unwrap(), "standardUserDefaults"], "setObject:forKey:", x => Id, k => Id]; refresh() })], &[m!("sharedUserDefaultsController", |c| -> Id { the("NSUserDefaultsController") })]);
    let _ = Font::default();
}
pub fn all() -> Vec<T> { let _: Option<S> = None; vec![table! {}] }

// ---- writing things down
#[derive(Default)] struct Arch { ob: Vec<Val>, ids: HashMap<Id, usize>, at: Vec<Vec<(String, Val)>>, top: Vec<(String, Val)>, kinds: HashMap<String, usize>, out: Id, plain: usize, done: bool }
fn ar<'a>(c: Id) -> &'a mut Arch { own(c) }
fn kind_at(c: Id, n: &str) -> Val { let a = ar(c); if let Some(i) = a.kinds.get(n) { return Val::R(*i) } let mut l = vec![Val::S(n.into())]; let mut k = named(n).and_then(info).map_or(0, |i| i.sup); while let Some(i) = info(k) { l.push(Val::S(i.name.clone())); k = i.sup } a.ob.push(Val::M(vec![("$classname".into(), Val::S(n.into())), ("$classes".into(), Val::L(l))])); let i = a.ob.len() - 1; a.kinds.insert(n.into(), i); Val::R(i) }
fn put_down(c: Id, o: Id) -> Val {
    if ar(c).ob.is_empty() { ar(c).ob.push(Val::S("$null".into())) } if o == 0 { return Val::R(0) } if let Some(i) = ar(c).ids.get(&o) { return Val::R(*i) }
    let i = ar(c).ob.len(); ar(c).ob.push(Val::Nil); ar(c).ids.insert(o, i); retain(o);
    let of = |n: &str, mut kv: Vec<(String, Val)>| { kv.push(("$class".into(), kind_at(c, n))); Val::M(kv) };
    let row = |l: Vec<Id>| Val::L(l.into_iter().map(|o| put_down(c, o)).collect());
    let v = if is(o, "NSString") { Val::S(text(o)) } else if is(o, "NSNumber") { match *own::<Num>(o) { Num::F(v) => Val::F(v), n => Val::I(n.i()) } } else if is(o, "NSData") { Val::D(own::<Vec<u8>>(o).clone()) } else if is(o, "NSDate") { of("NSDate", vec![("NS.time".into(), Val::F(*own::<f64>(o)))]) }
        else if is(o, "NSArray") { let l = row(items(o)); of(if is(o, "NSMutableArray") { "NSMutableArray" } else { "NSArray" }, vec![("NS.objects".into(), l)]) } else if is(o, "NSSet") { let l = row(items(o)); of("NSSet", vec![("NS.objects".into(), l)]) }
        else if is(o, "NSDictionary") { let p = pairs(o); let k = row(p.iter().map(|x| x.0).collect()); let l = row(p.iter().map(|x| x.1).collect()); of(if is(o, "NSMutableDictionary") { "NSMutableDictionary" } else { "NSDictionary" }, vec![("NS.keys".into(), k), ("NS.objects".into(), l)]) }
        else if is(o, "NSURL") { let t = put_down(c, ns(text(o))); of("NSURL", vec![("NS.base".into(), Val::R(0)), ("NS.relative".into(), t)]) }
        else if is(o, "NSColor") { let t = crate::gfx::tint(o); of("NSColor", vec![("NSColorSpace".into(), Val::I(1)), ("NSRGB".into(), Val::D(format!("{} {} {} {}\0", t[0], t[1], t[2], t[3]).into_bytes()))]) }
        else if is(o, "NSFont") { let f = crate::gfx::font(o); let n = put_down(c, ns(text(msg![Id; o, "fontName"]))); of("NSFont", vec![("NSName".into(), n), ("NSSize".into(), Val::F(f.size)), ("NSfFlags".into(), Val::I(16))]) }
        else if answers(o, sel("encodeWithCoder:")) { ar(c).at.push(vec![]); msg![(); o, "encodeWithCoder:", c => Id]; let kv = ar(c).at.pop().unwrap(); let k = msg![usize; o, "classForCoder"]; let n = info(if k != 0 { k } else { class_of(o) }).map_or(String::new(), |i| i.name.clone()); of(&n, kv) }
        else { wish(format!("writing down {}", name_of(o))); Val::S(String::new()) };
    ar(c).ob[i] = v; Val::R(i)
}
fn jot(c: Id, k: String, v: Val) { let a = ar(c); match a.at.last_mut() { Some(l) => l.push((k, v)), None => a.top.push((k, v)) } }
fn next_key(c: Id) -> String { let a = ar(c); a.plain += 1; format!("${}", a.plain - 1) }
/// The binary kind of property list, with the numbers that lead from one thing to another.
fn packed(v: &Val) -> Vec<u8> {
    fn lay(v: &Val, all: &mut Vec<Vec<u8>>, rs: usize) -> usize {
        let i = all.len(); all.push(vec![]); let big = |k: u8, n: usize| { let mut o = vec![]; if n < 15 { o.push(k << 4 | n as u8) } else { o.push(k << 4 | 15); o.push(0x12); o.extend((n as u32).to_be_bytes()) } o }; let r = |n: usize| (n as u32).to_be_bytes()[4 - rs..].to_vec();
        let b = match v { Val::Nil => vec![0], Val::R(n) => { let mut o = vec![0x83]; o.extend((*n as u32).to_be_bytes()); o } Val::I(n) => { let mut o = vec![0x13]; o.extend(n.to_be_bytes()); o } Val::F(n) => { let mut o = vec![0x23]; o.extend(n.to_be_bytes()); o } Val::D(d) => { let mut o = big(4, d.len()); o.extend(d); o }
            Val::S(s) => if s.is_ascii() { let mut o = big(5, s.len()); o.extend(s.bytes()); o } else { let u: Vec<u16> = s.encode_utf16().collect(); let mut o = big(6, u.len()); o.extend(u.iter().flat_map(|c| c.to_be_bytes())); o },
            Val::L(l) => { let mut o = big(10, l.len()); for x in l { o.extend(r(lay(x, all, rs))) } o } Val::M(l) => { let mut o = big(13, l.len()); for x in l { o.extend(r(lay(&Val::S(x.0.clone()), all, rs))) } for x in l { o.extend(r(lay(&x.1, all, rs))) } o } };
        all[i] = b; i
    }
    let mut all = vec![]; lay(v, &mut all, 4); let mut o = b"bplist00".to_vec(); let mut at = vec![]; for b in &all { at.push(o.len() as u32); o.extend(b) } let tab = o.len(); for a in &at { o.extend(a.to_be_bytes()) }
    o.extend([0, 0, 0, 0, 0, 0, 4, 4]); o.extend((all.len() as u64).to_be_bytes()); o.extend(0u64.to_be_bytes()); o.extend((tab as u64).to_be_bytes()); o
}
fn whole(c: Id) -> Vec<u8> { let a = ar(c); if a.ob.is_empty() { a.ob.push(Val::S("$null".into())) } packed(&Val::M(vec![("$version".into(), Val::I(100_000)), ("$archiver".into(), Val::S("NSKeyedArchiver".into())), ("$top".into(), Val::M(a.top.clone())), ("$objects".into(), Val::L(a.ob.clone()))])) }
fn of_root(o: Id) -> Vec<u8> { let c = put("NSKeyedArchiver", Arch::default()); let v = put_down(c, o); jot(c, "root".into(), v); whole(c) }
pub fn begin_writing() {
    class_with::<Arch>("NSKeyedArchiver", "NSCoder", &[
        m!("initForWritingWithMutableData:", |s, d: Id| -> Id { retain(d); ar(s).out = d; s }), m!("initRequiringSecureCoding:", |s, b: bool| -> Id { s }), m!("setOutputFormat:", |s, n: u64| -> () {}), m!("setRequiresSecureCoding:", |s, b: bool| -> () {}), m!("setDelegate:", |s, d: Id| -> () {}), m!("allowsKeyedCoding", |s| -> bool { true }),
        m!("encodeObject:forKey:", |s, o: Id, k: Id| -> () { let v = put_down(s, o); jot(s, text(k), v) }), m!("encodeConditionalObject:forKey:", |s, o: Id, k: Id| -> () { let v = ar(s).ids.get(&o).map_or(Val::R(0), |i| Val::R(*i)); jot(s, text(k), v) }), m!("encodeObject:", |s, o: Id| -> () { let v = put_down(s, o); let k = next_key(s); jot(s, k, v) }), m!("encodeRootObject:", |s, o: Id| -> () { let v = put_down(s, o); jot(s, "root".into(), v) }),
        m!("encodeBool:forKey:", |s, b: bool, k: Id| -> () { jot(s, text(k), Val::I(b as i64)) }), m!("encodeInt:forKey:", |s, n: i32, k: Id| -> () { jot(s, text(k), Val::I(n as i64)) }), m!("encodeInt32:forKey:", |s, n: i32, k: Id| -> () { jot(s, text(k), Val::I(n as i64)) }), m!("encodeInt64:forKey:", |s, n: i64, k: Id| -> () { jot(s, text(k), Val::I(n)) }), m!("encodeInteger:forKey:", |s, n: i64, k: Id| -> () { jot(s, text(k), Val::I(n)) }),
        m!("encodeDouble:forKey:", |s, n: f64, k: Id| -> () { jot(s, text(k), Val::F(n)) }), m!("encodeFloat:forKey:", |s, n: f32, k: Id| -> () { jot(s, text(k), Val::F(n as f64)) }), m!("encodeBytes:length:forKey:", |s, p: *const u8, n: usize, k: Id| -> () { jot(s, text(k), Val::D(if p.is_null() { vec![] } else { unsafe { std::slice::from_raw_parts(p, n) }.to_vec() })) }),
        m!("encodePoint:forKey:", |s, p: Two, k: Id| -> () { let v = put_down(s, ns(format!("{{{}, {}}}", p.0, p.1))); jot(s, text(k), v) }), m!("encodeSize:forKey:", |s, p: Two, k: Id| -> () { let v = put_down(s, ns(format!("{{{}, {}}}", p.0, p.1))); jot(s, text(k), v) }), m!("encodeRect:forKey:", |s, q: Rect, k: Id| -> () { let v = put_down(s, ns(format!("{{{{{}, {}}}, {{{}, {}}}}}", q.x, q.y, q.w, q.h))); jot(s, text(k), v) }),
        m!("finishEncoding", |s| -> () { if !ar(s).done { ar(s).done = true; let b = whole(s); let o = ar(s).out; if o != 0 { *own::<Vec<u8>>(o) = b } } }), m!("encodedData", |s| -> Id { data(whole(s)) }),
    ], &[m!("archivedDataWithRootObject:", |c, o: Id| -> Id { data(of_root(o)) }), m!("archivedDataWithRootObject:requiringSecureCoding:error:", |c, o: Id, b: bool, e: *mut Id| -> Id { data(of_root(o)) }), m!("archiveRootObject:toFile:", |c, o: Id, p: Id| -> bool { std::fs::write(crate::path::host(&text(p)), of_root(o)).is_ok() })]);
    class("NSArchiver", "NSObject", &[], &[m!("archivedDataWithRootObject:", |c, o: Id| -> Id { data(of_root(o)) })]);
    class("NSUnarchiver", "NSObject", &[], &[m!("unarchiveObjectWithData:", |c, d: Id| -> Id { msg![Id; named("NSKeyedUnarchiver").unwrap(), "unarchiveObjectWithData:", d => Id] })]);
}
#[cfg(test)] mod tests { use super::*;
    #[test] fn written_and_read() { let v = Val::M(vec![("a".into(), Val::L(vec![Val::I(-3), Val::F(2.5), Val::S("Grüße".into()), Val::R(300), Val::D(vec![7; 40])]))]); assert_eq!(format!("{:?}", plist(&packed(&v)).unwrap()), format!("{v:?}")); }
}
