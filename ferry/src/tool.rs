//! Smaller things of Foundation: other programs and the pipes to them, scanners, patterns, numbers and days as text,
//! archives, and what an app asks of the net or of the system that is only noted down here.
use crate::base::*;
use crate::c::{S, T, fail};
use crate::objc::*;
use crate::os;
use crate::words::{cut, in_set, u16s, units};
use crate::{m, msg, run, table};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ---- programs
#[derive(Default)] struct Task { path: String, args: Vec<String>, env: Id, dir: String, io: [Id; 3], child: Option<Arc<Mutex<std::process::Child>>>, code: i32, done: Id, over: bool }
fn tk<'a>(o: Id) -> &'a mut Task { own(o) }
#[derive(Default)] struct Pipe { a: Id, b: Id }
fn end_of(o: Id, way: usize) -> i32 { let h = if is(o, "NSPipe") { let p = own::<Pipe>(o); if way == 0 { p.a } else { p.b } } else { o }; if is(h, "NSFileHandle") { *own::<i32>(h) } else { way as i32 } }
fn launch(s: Id) -> bool {
    if start(s) { return true }
    // whoever reads what it would have said must come to an end too
    let x = tk(s); for n in 0..3 { if x.io[n] != 0 && is(x.io[n], "NSPipe") { let fd = end_of(x.io[n], (n > 0) as usize); os::close(fd); } } false
}
fn start(s: Id) -> bool {
    let x = tk(s); let mut a = vec![x.path.clone()]; a.extend(x.args.clone());
    let Ok(mut c) = os::command(&x.path, &a, false) else { return false };
    if !x.dir.is_empty() { c.current_dir(crate::path::host(&x.dir)); }
    for (k, v) in pairs(x.env) { let k = text(k); if !["PATH", "HOME", "TMPDIR", "SHELL", "PWD"].contains(&&k[..]) { c.env(k, text(v)); } }
    for n in 0..3 { let fd = if x.io[n] != 0 { end_of(x.io[n], (n > 0) as usize) } else { n as i32 }; let f = os::get(fd).and_then(|o| o.f.try_clone().ok()).map_or(std::process::Stdio::null(), std::process::Stdio::from); match n { 0 => c.stdin(f), 1 => c.stdout(f), _ => c.stderr(f) }; }
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let Ok(k) = c.spawn() else { return false }; drop(c);
    // our own ends of its pipes go, so that reading comes to an end with it
    for n in 0..3 { if x.io[n] != 0 && is(x.io[n], "NSPipe") { let fd = end_of(x.io[n], (n > 0) as usize); os::close(fd); } }
    let k = Arc::new(Mutex::new(k)); x.child = Some(k.clone()); retain(s);
    std::thread::spawn(move || { loop { let r = k.lock().unwrap().try_wait(); match r { Ok(None) => std::thread::sleep(std::time::Duration::from_millis(8)), Ok(Some(c)) => { let c = c.code().unwrap_or(15); run::later(Box::new(move || ended(s, c))); break } Err(_) => { run::later(Box::new(move || ended(s, 1))); break } } } });
    true
}
fn ended(s: Id, c: i32) { let x = tk(s); if x.over { return } x.over = true; x.code = c; post("NSTaskDidTerminateNotification", s, 0); if x.done != 0 { call(x.done, s, 0, 0); } release(s) }

// ---- scanners
#[derive(Default)] struct Scan { t: Vec<u16>, at: usize, skip: Id }
fn sc<'a>(o: Id) -> &'a mut Scan { own(o) }
fn white(c: u16) -> bool { char::from_u32(c as u32).is_some_and(|c| c.is_whitespace()) }
fn within(s: Id, c: u16) -> bool { s != 0 && in_set(s, char::from_u32(c as u32).unwrap_or('\0')) }
fn over(s: Id) { let x = sc(s); while let Some(c) = x.t.get(x.at) { if if x.skip == 0 { white(*c) } else { within(x.skip, *c) } { x.at += 1 } else { break } } }
fn give(o: *mut Id, t: &[u16]) { if !o.is_null() { unsafe { *o = ns(String::from_utf16_lossy(t)) } } }
fn scan_until(s: Id, o: *mut Id, stop: impl Fn(&[u16]) -> bool) -> bool { over(s); let x = sc(s); let a = x.at; while x.at < x.t.len() && !stop(&x.t[x.at..]) { x.at += 1 } if x.at > a { give(o, &x.t[a..x.at]); true } else { false } }
fn number(s: Id, whole: bool, hex: bool) -> Option<f64> {
    over(s); let x = sc(s); let a = x.at; let t: String = x.t[a..].iter().take(60).map(|c| char::from_u32(*c as u32).unwrap_or('\0')).collect(); let b = t.as_bytes();
    let mut i = 0; if !hex && matches!(b.first(), Some(b'+' | b'-')) { i = 1 } if hex && (t.starts_with("0x") || t.starts_with("0X")) { i = 2 } let from = i;
    while b.get(i).is_some_and(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }) { i += 1 }
    if !whole && !hex { if b.get(i) == Some(&b'.') { i += 1; while b.get(i).is_some_and(|c| c.is_ascii_digit()) { i += 1 } } if i > from && matches!(b.get(i), Some(b'e' | b'E')) { let mut j = i + 1; if matches!(b.get(j), Some(b'+' | b'-')) { j += 1 } if b.get(j).is_some_and(|c| c.is_ascii_digit()) { while b.get(j).is_some_and(|c| c.is_ascii_digit()) { j += 1 } i = j } } }
    if i == from { return None } let v = if hex { u64::from_str_radix(&t[from..i], 16).ok()? as f64 } else { t[..i].parse().ok()? }; x.at = a + i; Some(v)
}

// ---- patterns
#[derive(Default)] struct Pat { re: Option<regex_lite::Regex>, src: String, opts: u64 }
type Found = Vec<Range>;
const NOWHERE: Range = Range { at: isize::MAX as usize, n: 0 };
fn pattern(t: &str, o: u64) -> Option<regex_lite::Regex> { regex_lite::RegexBuilder::new(&if o & 4 != 0 { regex_lite::escape(t) } else { t.replace("\\/", "/") }).case_insensitive(o & 1 != 0).ignore_whitespace(o & 2 != 0).dot_matches_new_line(o & 8 != 0).multi_line(o & 16 != 0).build().ok() }
fn matches(s: Id, t: &str, q: Range, most: usize) -> Vec<Found> {
    let Some(re) = &own::<Pat>(s).re else { return vec![] }; let plain = t.is_ascii();
    // places are counted the way the Mac counts them, in halves of four bytes
    let to = |b: usize| if plain { b } else { units(&t[..b]) }; let from = |u: usize| if plain { u.min(t.len()) } else { cut(t, Range { at: 0, n: u }).len() };
    let (a, z) = (from(q.at), from(q.at.saturating_add(q.n))); let mut o = vec![]; let mut at = a;
    while at <= z && o.len() < most { let Some(c) = re.captures_at(&t[..z], at) else { break }; let w = c.get(0).unwrap(); o.push((0..re.captures_len()).map(|i| c.get(i).map_or(NOWHERE, |g| { let p = to(g.start()); Range { at: p, n: to(g.end()) - p } })).collect()); at = if w.end() > w.start() { w.end() } else { w.end() + t[w.end()..].chars().next().map_or(1, |c| c.len_utf8()) } }
    o
}
fn result(f: Found) -> Id { autorelease(put("NSTextCheckingResult", f)) }
/// “$1” of a template.
fn filled(tpl: &str, t: &str, f: &Found) -> String { let mut o = String::new(); let mut i = tpl.chars().peekable(); while let Some(c) = i.next() { match c { '\\' => if let Some(x) = i.next() { o.push(x) }, '$' if i.peek().is_some_and(|d| d.is_ascii_digit()) => { let n = i.next().unwrap() as usize - 48; if let Some(r) = f.get(n).filter(|r| **r != NOWHERE) { o += &cut(t, *r) } } c => o.push(c) } } o }

// ---- numbers as text
#[derive(Clone)] struct Fmt { style: u64, min: i64, max: i64, group: Option<bool>, whole: i64, pre: String, post: String }
impl Default for Fmt { fn default() -> Fmt { Fmt { style: 0, min: -1, max: -1, group: None, whole: 0, pre: String::new(), post: String::new() } } }
fn said(f: &Fmt, v: f64) -> String {
    let (min, max) = match f.style { 2 => (2, 2), 1 => (0, 3), _ => (0, 0) }; let min = if f.min >= 0 { f.min } else { min }; let max = if f.max >= 0 { f.max } else { max }.max(min); let v = if f.style == 3 { v * 100. } else { v };
    let t = format!("{:.*}", max as usize, v.abs()); let (a, b) = t.split_once('.').unwrap_or((&t, "")); let mut b = b.to_string(); while b.len() > min as usize && b.ends_with('0') { b.pop(); }
    let a = format!("{:0>1$}", a, f.whole.max(1) as usize); let group = f.group.unwrap_or(matches!(f.style, 1 | 2)); let a = if group { let n = a.len(); a.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect() } else { a };
    let zero = a.chars().all(|c| c == '0' || c == ',') && b.chars().all(|c| c == '0');
    format!("{}{}{}{}{}{}{}", if v < 0. && !zero { "-" } else { "" }, f.pre, if f.style == 2 { "$" } else { "" }, a, if b.is_empty() { String::new() } else { format!(".{b}") }, if f.style == 3 { "%" } else { "" }, f.post)
}

// ---- days
const UNSET: i64 = i64::MAX;
#[derive(Clone)] pub struct Parts(pub [i64; 10]); // era, year, month, day, hour, minute, second, weekday, week of the month, week of the year
impl Default for Parts { fn default() -> Parts { Parts([UNSET; 10]) } }
pub fn parts(t: f64) -> Parts { let s = (t + 978_307_200.).floor() as i64; let l = s + os::zone(s).0; let (d, q) = (l.div_euclid(86400), l.rem_euclid(86400)); let (y, mo, da) = os::date(d); let wd = (d + 4).rem_euclid(7); let first = d - (da - 1); let jan = os::days(y, 1, 1); let wk = |f: i64| (d - f + (f + 4).rem_euclid(7)) / 7 + 1; Parts([1, y, mo, da, q / 3600, q / 60 % 60, q % 60, wd + 1, wk(first), wk(jan)]) }
pub fn joined(p: &Parts) -> f64 { let g = |i: usize, d: i64| if p.0[i] == UNSET { d } else { p.0[i] }; let m0 = g(1, 1) * 12 + g(2, 1) - 1; let l = (os::days(m0.div_euclid(12), m0.rem_euclid(12) + 1, 1) + g(3, 1) - 1) * 86400 + g(4, 0) * 3600 + g(5, 0) * 60 + g(6, 0); let mut s = l - os::zone(l).0; s = l - os::zone(s).0; s as f64 - 978_307_200. }
fn plus(t: f64, p: &Parts) -> f64 { let mut q = parts(t); let part = t - t.floor(); let g = |i: usize| if p.0[i] == UNSET { 0 } else { p.0[i] }; let day = q.0[3]; let m = q.0[1] * 12 + q.0[2] - 1 + g(1) * 12 + g(2); (q.0[1], q.0[2]) = (m.div_euclid(12), m.rem_euclid(12) + 1); let (ny, nm) = if q.0[2] == 12 { (q.0[1] + 1, 1) } else { (q.0[1], q.0[2] + 1) }; let most = os::days(ny, nm, 1) - os::days(q.0[1], q.0[2], 1); q.0[3] = day.min(most) + g(3) + (g(8) + g(9)) * 7; joined(&q) + part + (g(4) * 3600 + g(5) * 60 + g(6)) as f64 }
fn shown(p: &Parts, units: u64) -> Id { let mut o = Parts::default(); for (i, b) in [1, 2, 3, 4, 5, 6, 7, 9, 12, 13].iter().enumerate() { if units & 1 << b != 0 { o.0[i] = p.0[i] } } if units & 1 << 8 != 0 { o.0[9] = p.0[9] } autorelease(put("NSDateComponents", o)) }
fn start_of(t: f64, unit: u64) -> f64 { let mut p = parts(t); let keep = match unit { 4 => 2, 8 => 3, 16 | 512 => 4, 32 => 5, 64 => 6, _ => 7 }; for i in keep..7 { p.0[i] = UNSET } joined(&p) }

// ---- what goes over the net is only written down
#[derive(Default)] struct Ask { url: Id, how: String, body: Id, head: Vec<(String, String)>, time: f64 }
fn rq<'a>(o: Id) -> &'a mut Ask { own(o) }

// ---- the older way to ask a question, and bars of tools
unsafe extern "sysv64" fn old_alert(r: *const u64, va: &mut crate::c::Va) -> Id { unsafe {
    // the format is the seventh thing handed over, so it lies where the rest does
    let f = va.int(); let t = if f == 0 { String::new() } else { String::from_utf8_lossy(&crate::c::form(text(f as Id).as_bytes(), va)).into_owned() };
    let o = autorelease(new("__OldAlert")); msg![(); o, "setMessageText:", *r.add(2) as Id => Id]; msg![(); o, "setInformativeText:", ns(t) => Id];
    for n in 3..6 { let b = *r.add(n) as Id; if b != 0 || n == 3 { msg![Id; o, "addButtonWithTitle:", if b == 0 { ns("OK") } else { b } => Id]; } } o
} }
crate::open_end!(alert_with, old_alert, 6);
#[derive(Default)] pub(crate) struct Bar { id: String, delegate: Id, pub items: Vec<Id>, made: bool, pub pick: String, menu: Id, pub hidden: bool, pub mode: u64 }
pub(crate) fn bar_of<'a>(o: Id) -> &'a mut Bar { own(o) }
fn tb<'a>(o: Id) -> &'a mut Bar { own(o) }
pub(crate) fn fill_bar(s: Id) {
    let x = tb(s); if x.made || x.delegate == 0 { return } x.made = true;
    let l = ask(x.delegate, "toolbarDefaultItemIdentifiers:", s).map_or(vec![], items); let q = sel("toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:"); if !answers(x.delegate, q) { return }
    for i in l { if ["Flexible", "Space", "Separator", "SidebarTracking"].iter().any(|k| text(i).starts_with(&format!("NSToolbar{k}"))) { x.items.push(msg![Id; msg![Id; named("NSToolbarItem").unwrap(), "alloc"], "initWithItemIdentifier:", i => Id]); continue } let f: extern "sysv64" fn(Id, Sel, Id, Id, bool) -> Id = unsafe { std::mem::transmute(imp(x.delegate, q)) }; let o = f(x.delegate, q, s, i, true); if o != 0 { x.items.push(retain(o)) } }
}
/// The tools of a window as one of its menus, because there is no strip for them yet.
pub(crate) fn tools(bar: Id) -> Option<crate::screen::Entry> {
    use crate::appkit::inner::*; if bar == 0 || !is(bar, "NSToolbar") { return None } fill_bar(bar); let x = tb(bar); if x.items.is_empty() { return None }
    if x.menu == 0 { x.menu = put("NSMenu", Menu { title: "Tools".into(), ..Default::default() }) }
    let m = own::<Menu>(x.menu); m.items.clear();
    for o in x.items.clone() { let (sel_, target) = (msg![Sel; o, "action"], msg![Id; o, "target"]); let (v_, t) = (msg![Id; o, "view"], text(msg![Id; o, "label"])); let (sel_, target) = if sel_ == 0 && v_ != 0 && is(v_, "NSControl") { (v(v_).sel, v(v_).target) } else { (sel_, target) }; if t.is_empty() { continue } m.items.push(put("NSMenuItem", Item { title: t, sel: sel_, target, obj: o, ..Default::default() })) }
    let e = crate::appkit::entries(x.menu, 1); if e.is_empty() { return None } Some(crate::screen::Entry { text: "Tools".into(), sub: e, ..Default::default() })
}

pub fn begin() {
    class("__OldAlert", "NSAlert", &[m!("runModal", |s| -> i64 { let f = method(named("NSAlert").unwrap(), sel("runModal")).unwrap().0; let f: extern "sysv64" fn(Id, Sel) -> i64 = unsafe { std::mem::transmute(f) }; match f(s, sel("runModal")) { 1000 => 1, 1001 => 0, _ => -1 } })], &[]);
    extend("NSAlert", &[], &[("alertWithMessageText:defaultButton:alternateButton:otherButton:informativeTextWithFormat:", alert_with as *const () as usize)]);
    class_with::<Bar>("NSToolbar", "NSObject", &[
        m!("initWithIdentifier:", |s, i: Id| -> Id { tb(s).id = text(i); s }), m!("identifier", |s| -> Id { ns(tb(s).id.clone()) }), m!("setDelegate:", |s, d: Id| -> () { tb(s).delegate = watch(d); crate::strip::stale() }), m!("delegate", |s| -> Id { tb(s).delegate }), m!("items", |s| -> Id { fill_bar(s); list(tb(s).items.clone()) }), m!("visibleItems", |s| -> Id { fill_bar(s); list(tb(s).items.clone()) }),
        m!("insertItemWithItemIdentifier:atIndex:", |s, i: Id, n: i64| -> () { let x = tb(s); x.made = true; let q = sel("toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:"); if x.delegate == 0 || !answers(x.delegate, q) { return } let f: extern "sysv64" fn(Id, Sel, Id, Id, bool) -> Id = unsafe { std::mem::transmute(imp(x.delegate, q)) }; let o = f(x.delegate, q, s, i, true); if o != 0 { let n = (n.max(0) as usize).min(x.items.len()); x.items.insert(n, retain(o)) } crate::strip::stale() }),
        m!("removeItemAtIndex:", |s, n: i64| -> () { let x = tb(s); if (n as usize) < x.items.len() { release(x.items.remove(n as usize)) } crate::strip::stale() }), m!("setSelectedItemIdentifier:", |s, i: Id| -> () { tb(s).pick = text(i); crate::strip::stale() }), m!("selectedItemIdentifier", |s| -> Id { let p = &tb(s).pick; if p.is_empty() { 0 } else { ns(p.clone()) } }),
        m!("setVisible:", |s, b: bool| -> () { if tb(s).hidden == b { tb(s).hidden = !b; crate::strip::stale() } }), m!("isVisible", |s| -> bool { !tb(s).hidden }), m!("setAllowsUserCustomization:", |s, b: bool| -> () {}), m!("allowsUserCustomization", |s| -> bool { false }), m!("setAutosavesConfiguration:", |s, b: bool| -> () {}), m!("setDisplayMode:", |s, n: u64| -> () { if tb(s).mode != n { tb(s).mode = n; crate::strip::stale() } }), m!("displayMode", |s| -> u64 { tb(s).mode }), m!("setSizeMode:", |s, n: u64| -> () {}), m!("sizeMode", |s| -> u64 { 0 }), m!("setShowsBaselineSeparator:", |s, b: bool| -> () {}), m!("validateVisibleItems", |s| -> () {}), m!("setConfigurationFromDictionary:", |s, d: Id| -> () {}), m!("configurationDictionary", |s| -> Id { dict(vec![]) })
    ], &[]);
    class_with::<Pipe>("NSPipe", "NSObject", &[m!("init", |s| -> Id { let mut f = [0i32; 2]; let g: extern "sysv64" fn(*mut i32) -> i32 = unsafe { std::mem::transmute(crate::find("_pipe").unwrap()) }; if g(f.as_mut_ptr()) != 0 { return 0 } *own::<Pipe>(s) = Pipe { a: put("NSFileHandle", f[0]), b: put("NSFileHandle", f[1]) }; s }), m!("fileHandleForReading", |s| -> Id { own::<Pipe>(s).a }), m!("fileHandleForWriting", |s| -> Id { own::<Pipe>(s).b })], &[m!("pipe", |c| -> Id { autorelease(msg![Id; msg![Id; c, "alloc"], "init"]) })]);
    class_with::<Task>("NSTask", "NSObject", &[
        m!("setLaunchPath:", |s, t: Id| -> () { tk(s).path = text(t) }), m!("launchPath", |s| -> Id { ns(tk(s).path.clone()) }), m!("setExecutableURL:", |s, u: Id| -> () { tk(s).path = crate::system::url_file(u) }), m!("executableURL", |s| -> Id { crate::system::file_url(&tk(s).path) }),
        m!("setArguments:", |s, a: Id| -> () { tk(s).args = items(a).into_iter().map(text).collect() }), m!("arguments", |s| -> Id { list(tk(s).args.iter().map(ns).collect()) }), m!("setEnvironment:", |s, d: Id| -> () { retain(d); tk(s).env = d }), m!("environment", |s| -> Id { tk(s).env }),
        m!("setCurrentDirectoryPath:", |s, t: Id| -> () { tk(s).dir = text(t) }), m!("currentDirectoryPath", |s| -> Id { ns(tk(s).dir.clone()) }), m!("setCurrentDirectoryURL:", |s, u: Id| -> () { tk(s).dir = crate::system::url_file(u) }),
        m!("setStandardInput:", |s, o: Id| -> () { retain(o); tk(s).io[0] = o }), m!("setStandardOutput:", |s, o: Id| -> () { retain(o); tk(s).io[1] = o }), m!("setStandardError:", |s, o: Id| -> () { retain(o); tk(s).io[2] = o }), m!("standardInput", |s| -> Id { tk(s).io[0] }), m!("standardOutput", |s| -> Id { tk(s).io[1] }), m!("standardError", |s| -> Id { tk(s).io[2] }),
        m!("launch", |s| -> () { if !launch(s) { eprintln!("ferry: {} didn't start", tk(s).path); tk(s).code = 127; tk(s).over = true } }), m!("launchAndReturnError:", |s, e: *mut Id| -> bool { let ok = launch(s); if !ok { error(e, "NSCocoaErrorDomain", 4, "The program couldn't be started.") } ok }),
        m!("waitUntilExit", |s| -> () { let Some(k) = tk(s).child.clone() else { return }; loop { if let Ok(Some(c)) = k.lock().unwrap().try_wait() { ended(s, c.code().unwrap_or(15)); return } std::thread::sleep(std::time::Duration::from_millis(4)) } }),
        m!("isRunning", |s| -> bool { let x = tk(s); x.child.as_ref().is_some_and(|k| matches!(k.lock().unwrap().try_wait(), Ok(None))) }), m!("terminationStatus", |s| -> i32 { tk(s).code }), m!("terminationReason", |s| -> i64 { 1 }), m!("processIdentifier", |s| -> i32 { tk(s).child.as_ref().map_or(0, |k| k.lock().unwrap().id() as i32) }),
        m!("terminate", |s| -> () { if let Some(k) = &tk(s).child { let _ = k.lock().unwrap().kill(); } }), m!("interrupt", |s| -> () { if let Some(k) = &tk(s).child { let _ = k.lock().unwrap().kill(); } }), m!("setTerminationHandler:", |s, b: Id| -> () { tk(s).done = copied(b) }),
    ], &[m!("launchedTaskWithLaunchPath:arguments:", |c, p: Id, a: Id| -> Id { let s = autorelease(msg![Id; msg![Id; c, "alloc"], "init"]); tk(s).path = text(p); tk(s).args = items(a).into_iter().map(text).collect(); launch(s); s })]);
    class_with::<Scan>("NSScanner", "NSObject", &[
        m!("initWithString:", |s, t: Id| -> Id { sc(s).t = u16s(&text(t)); s }), m!("string", |s| -> Id { ns(String::from_utf16_lossy(&sc(s).t)) }), m!("scanLocation", |s| -> usize { sc(s).at }), m!("setScanLocation:", |s, n: usize| -> () { sc(s).at = n }), m!("isAtEnd", |s| -> bool { let a = sc(s).at; over(s); let e = sc(s).at >= sc(s).t.len(); sc(s).at = a; e }),
        m!("setCharactersToBeSkipped:", |s, o: Id| -> () { retain(o); sc(s).skip = if o == 0 { msg![Id; named("NSCharacterSet").unwrap(), "characterSetWithCharactersInString:", ns("") => Id] } else { o }; retain(sc(s).skip); }), m!("setCaseSensitive:", |s, b: bool| -> () {}), m!("setLocale:", |s, l: Id| -> () {}),
        m!("scanString:intoString:", |s, t: Id, o: *mut Id| -> bool { over(s); let x = sc(s); let w = u16s(&text(t)); if x.t[x.at.min(x.t.len())..].starts_with(&w) { x.at += w.len(); give(o, &w); true } else { false } }), m!("scanUpToString:intoString:", |s, t: Id, o: *mut Id| -> bool { let w = u16s(&text(t)); scan_until(s, o, |r| r.starts_with(&w)) }),
        m!("scanCharactersFromSet:intoString:", |s, k: Id, o: *mut Id| -> bool { scan_until(s, o, |r| !within(k, r[0])) }), m!("scanUpToCharactersFromSet:intoString:", |s, k: Id, o: *mut Id| -> bool { scan_until(s, o, |r| within(k, r[0])) }),
        m!("scanInt:", |s, o: *mut i32| -> bool { number(s, true, false).is_some_and(|v| { if !o.is_null() { unsafe { *o = v as i32 } } true }) }), m!("scanInteger:", |s, o: *mut i64| -> bool { number(s, true, false).is_some_and(|v| { if !o.is_null() { unsafe { *o = v as i64 } } true }) }), m!("scanLongLong:", |s, o: *mut i64| -> bool { number(s, true, false).is_some_and(|v| { if !o.is_null() { unsafe { *o = v as i64 } } true }) }),
        m!("scanFloat:", |s, o: *mut f32| -> bool { number(s, false, false).is_some_and(|v| { if !o.is_null() { unsafe { *o = v as f32 } } true }) }), m!("scanDouble:", |s, o: *mut f64| -> bool { number(s, false, false).is_some_and(|v| { if !o.is_null() { unsafe { *o = v } } true }) }), m!("scanHexInt:", |s, o: *mut u32| -> bool { number(s, true, true).is_some_and(|v| { if !o.is_null() { unsafe { *o = v as u32 } } true }) }), m!("scanHexLongLong:", |s, o: *mut u64| -> bool { number(s, true, true).is_some_and(|v| { if !o.is_null() { unsafe { *o = v as u64 } } true }) }),
    ], &[m!("scannerWithString:", |c, t: Id| -> Id { autorelease(msg![Id; msg![Id; c, "alloc"], "initWithString:", t => Id]) }), m!("localizedScannerWithString:", |c, t: Id| -> Id { msg![Id; c, "scannerWithString:", t => Id] })]);
    class_with::<Found>("NSTextCheckingResult", "NSObject", &[m!("range", |s| -> Range { own::<Found>(s).first().copied().unwrap_or(NOWHERE) }), m!("rangeAtIndex:", |s, i: usize| -> Range { own::<Found>(s).get(i).copied().unwrap_or(NOWHERE) }), m!("numberOfRanges", |s| -> usize { own::<Found>(s).len() }), m!("resultType", |s| -> u64 { 1024 })], &[]);
    class_with::<Pat>("NSRegularExpression", "NSObject", &[
        m!("initWithPattern:options:error:", |s, t: Id, o: u64, e: *mut Id| -> Id { let src = text(t); let re = pattern(&src, o); if re.is_none() { error(e, "NSCocoaErrorDomain", 2048, "The pattern isn't understood."); return 0 } *own::<Pat>(s) = Pat { re, src, opts: o }; s }), m!("pattern", |s| -> Id { ns(own::<Pat>(s).src.clone()) }), m!("options", |s| -> u64 { own::<Pat>(s).opts }), m!("numberOfCaptureGroups", |s| -> usize { own::<Pat>(s).re.as_ref().map_or(0, |r| r.captures_len() - 1) }),
        m!("matchesInString:options:range:", |s, t: Id, o: u64, q: Range| -> Id { list(matches(s, &text(t), q, usize::MAX).into_iter().map(result).collect()) }), m!("firstMatchInString:options:range:", |s, t: Id, o: u64, q: Range| -> Id { matches(s, &text(t), q, 1).into_iter().next().map_or(0, result) }), m!("numberOfMatchesInString:options:range:", |s, t: Id, o: u64, q: Range| -> usize { matches(s, &text(t), q, usize::MAX).len() }), m!("rangeOfFirstMatchInString:options:range:", |s, t: Id, o: u64, q: Range| -> Range { matches(s, &text(t), q, 1).first().map_or(NOWHERE, |f| f[0]) }),
        m!("enumerateMatchesInString:options:range:usingBlock:", |s, t: Id, o: u64, q: Range, b: Id| -> () { for f in matches(s, &text(t), q, usize::MAX) { let mut stop = false; call(b, result(f), 0, &mut stop as *mut bool as usize); if stop { break } } }),
        m!("stringByReplacingMatchesInString:options:range:withTemplate:", |s, t: Id, o: u64, q: Range, w: Id| -> Id { let (t, w) = (text(t), text(w)); let (mut o, mut at) = (String::new(), 0); for f in matches(s, &t, q, usize::MAX) { o += &cut(&t, Range { at, n: f[0].at - at }); o += &filled(&w, &t, &f); at = f[0].at + f[0].n } o += &cut(&t, Range { at, n: usize::MAX - at }); ns(o) }),
        m!("replaceMatchesInString:options:range:withTemplate:", |s, t: Id, o: u64, q: Range, w: Id| -> usize { let n = matches(s, &text(t), q, usize::MAX).len(); let r = msg![Id; s, "stringByReplacingMatchesInString:options:range:withTemplate:", t => Id, o => u64, q => Range, w => Id]; msg![(); t, "setString:", r => Id]; n }),
    ], &[m!("regularExpressionWithPattern:options:error:", |c, t: Id, o: u64, e: *mut Id| -> Id { let r = msg![Id; msg![Id; c, "alloc"], "initWithPattern:options:error:", t => Id, o => u64, e => *mut Id]; if r == 0 { 0 } else { autorelease(r) } }), m!("escapedPatternForString:", |c, t: Id| -> Id { ns(regex_lite::escape(&text(t))) })]);
    class_with::<Fmt>("NSNumberFormatter", "NSObject", &[m!("setLocale:", |s, l: Id| -> () {}), m!("locale", |s| -> Id { msg![Id; named("NSLocale").unwrap(), "currentLocale"] }),
        m!("setNumberStyle:", |s, n: u64| -> () { own::<Fmt>(s).style = n }), m!("numberStyle", |s| -> u64 { own::<Fmt>(s).style }), m!("setMinimumFractionDigits:", |s, n: i64| -> () { own::<Fmt>(s).min = n }), m!("setMaximumFractionDigits:", |s, n: i64| -> () { own::<Fmt>(s).max = n }), m!("setMinimumIntegerDigits:", |s, n: i64| -> () { own::<Fmt>(s).whole = n }), m!("setUsesGroupingSeparator:", |s, b: bool| -> () { own::<Fmt>(s).group = Some(b) }), m!("setPositivePrefix:", |s, t: Id| -> () { own::<Fmt>(s).pre = text(t) }), m!("setPositiveSuffix:", |s, t: Id| -> () { own::<Fmt>(s).post = text(t) }),
        m!("stringFromNumber:", |s, o: Id| -> Id { if o == 0 { return 0 } ns(said(own::<Fmt>(s), msg![f64; o, "doubleValue"])) }), m!("stringForObjectValue:", |s, o: Id| -> Id { if !is(o, "NSNumber") { return 0 } ns(said(own::<Fmt>(s), msg![f64; o, "doubleValue"])) }), m!("numberFromString:", |s, t: Id| -> Id { let t: String = text(t).chars().filter(|c| !matches!(c, ',' | '$' | '%' | ' ')).collect(); if let Ok(v) = t.parse::<i64>() { num(Num::I(v)) } else { t.parse::<f64>().map_or(0, |v| num(Num::F(v))) } }),
    ], &[m!("localizedStringFromNumber:numberStyle:", |c, o: Id, n: u64| -> Id { ns(said(&Fmt { style: n, ..Default::default() }, msg![f64; o, "doubleValue"])) })]);
    let am = &[m!("initWithURL:", |s, u: Id| -> Id { retain(u); *rq(s) = Ask { url: u, how: "GET".into(), time: 60., ..Default::default() }; s }), m!("initWithURL:cachePolicy:timeoutInterval:", |s, u: Id, p: u64, t: f64| -> Id { retain(u); *rq(s) = Ask { url: u, how: "GET".into(), time: t, ..Default::default() }; s }), m!("URL", |s| -> Id { rq(s).url }), m!("mainDocumentURL", |s| -> Id { rq(s).url }), m!("HTTPMethod", |s| -> Id { ns(rq(s).how.clone()) }), m!("HTTPBody", |s| -> Id { rq(s).body }), m!("timeoutInterval", |s| -> f64 { rq(s).time }), m!("allHTTPHeaderFields", |s| -> Id { dict(rq(s).head.iter().map(|(k, v)| (ns(k.clone()), ns(v.clone()))).collect()) }), m!("valueForHTTPHeaderField:", |s, k: Id| -> Id { let k = text(k); rq(s).head.iter().find(|h| h.0.eq_ignore_ascii_case(&k)).map_or(0, |h| ns(h.1.clone())) }),
        m!("setURL:", |s, u: Id| -> () { retain(u); rq(s).url = u }), m!("setHTTPMethod:", |s, t: Id| -> () { rq(s).how = text(t) }), m!("setHTTPBody:", |s, d: Id| -> () { retain(d); rq(s).body = d }), m!("setValue:forHTTPHeaderField:", |s, v: Id, k: Id| -> () { let (k, v) = (text(k), text(v)); rq(s).head.retain(|h| !h.0.eq_ignore_ascii_case(&k)); rq(s).head.push((k, v)) }), m!("addValue:forHTTPHeaderField:", |s, v: Id, k: Id| -> () { rq(s).head.push((text(k), text(v))) }), m!("setTimeoutInterval:", |s, t: f64| -> () { rq(s).time = t }), m!("setCachePolicy:", |s, n: u64| -> () {}), m!("setHTTPShouldHandleCookies:", |s, b: bool| -> () {}), m!("setAllHTTPHeaderFields:", |s, d: Id| -> () { rq(s).head = pairs(d).into_iter().map(|(k, v)| (text(k), text(v))).collect() }),
        m!("copyWithZone:", |s, z: usize| -> Id { let x = rq(s); put("NSMutableURLRequest", Ask { url: retain(x.url), how: x.how.clone(), body: retain(x.body), head: x.head.clone(), time: x.time }) }), m!("mutableCopyWithZone:", |s, z: usize| -> Id { msg![Id; s, "copyWithZone:", 0 => usize] })];
    class_with::<Ask>("NSURLRequest", "NSObject", am, &[m!("requestWithURL:", |c, u: Id| -> Id { autorelease(msg![Id; msg![Id; c, "alloc"], "initWithURL:", u => Id]) }), m!("requestWithURL:cachePolicy:timeoutInterval:", |c, u: Id, p: u64, t: f64| -> Id { autorelease(msg![Id; msg![Id; c, "alloc"], "initWithURL:cachePolicy:timeoutInterval:", u => Id, p => u64, t => f64]) })]);
    class("NSMutableURLRequest", "NSURLRequest", &[], &[]);
    class_with::<Str>("NSURLComponents", "NSObject", &[
        m!("initWithString:", |s, t: Id| -> Id { own::<Str>(s).0 = text(t); s }), m!("initWithURL:resolvingAgainstBaseURL:", |s, u: Id, b: bool| -> Id { own::<Str>(s).0 = text(u); s }), m!("URL", |s| -> Id { crate::system::url(own::<Str>(s).0.clone()) }), m!("string", |s| -> Id { ns(own::<Str>(s).0.clone()) }), m!("scheme", |s| -> Id { msg![Id; crate::system::url(own::<Str>(s).0.clone()), "scheme"] }), m!("host", |s| -> Id { msg![Id; crate::system::url(own::<Str>(s).0.clone()), "host"] }), m!("path", |s| -> Id { msg![Id; crate::system::url(own::<Str>(s).0.clone()), "path"] }), m!("query", |s| -> Id { msg![Id; crate::system::url(own::<Str>(s).0.clone()), "query"] }),
    ], &[m!("componentsWithString:", |c, t: Id| -> Id { autorelease(put("NSURLComponents", Str(text(t)))) }), m!("componentsWithURL:resolvingAgainstBaseURL:", |c, u: Id, b: bool| -> Id { autorelease(put("NSURLComponents", Str(text(u)))) })]);
    extend("NSUserDefaults", &[m!("volatileDomainForName:", |s, n: Id| -> Id { dict(vec![]) })], &[]);
    extend("NSURL", &[], &[m!("fileURLWithPath:relativeToURL:", |c, p: Id, u: Id| -> Id { let p = text(p); crate::system::file_url(&if p.starts_with('/') || u == 0 { p } else { crate::words::join(&crate::system::url_file(u), &p) }) })]);
    class("NSAssertionHandler", "NSObject", &[m!("handleFailureInMethod:object:file:lineNumber:description:", |s, a: Sel, o: Id, f: Id, l: i64, d: Id| -> () { eprintln!("the app is unsure: {} ({}:{l})", text(d), text(f)) }), m!("handleFailureInFunction:file:lineNumber:description:", |s, a: Id, f: Id, l: i64, d: Id| -> () { eprintln!("the app is unsure: {} ({}:{l})", text(d), text(f)) })], &[m!("currentHandler", |c| -> Id { the("NSAssertionHandler") })]);
    class("NSValueTransformer", "NSObject", &[m!("transformedValue:", |s, o: Id| -> Id { o }), m!("reverseTransformedValue:", |s, o: Id| -> Id { msg![Id; s, "transformedValue:", o => Id] })], &[m!("setValueTransformer:forName:", |c, o: Id, n: Id| -> () { retain(o); TURNS.lock().unwrap().get_or_insert_default().insert(text(n), o); }), m!("valueTransformerForName:", |c, n: Id| -> Id { let n = text(n); if let Some(o) = TURNS.lock().unwrap().get_or_insert_default().get(&n) { return *o } named(&n).map_or(0, |c| { let o = new_of(c); TURNS.lock().unwrap().get_or_insert_default().insert(n, o); o }) }), m!("valueTransformerNames", |c| -> Id { list(TURNS.lock().unwrap().get_or_insert_default().keys().map(ns).collect()) }), m!("allowsReverseTransformation", |c| -> bool { false })]);
}
static TURNS: Mutex<Option<HashMap<String, Id>>> = Mutex::new(None);
fn new_of(c: usize) -> Id { msg![Id; msg![Id; c, "alloc"], "init"] }
fn copied(b: Id) -> Id { if b == 0 { 0 } else { msg![Id; b, "copy"] } }

// ---- sums
/// As big as what programs make room for (96 bytes) and not a byte more.
#[repr(C)] struct Sum { h: [u32; 5], n: [u32; 2], buf: [u8; 64] } const _: () = assert!(size_of::<Sum>() <= 96);
impl Sum { fn all(&self) -> u64 { self.n[0] as u64 | (self.n[1] as u64) << 32 } fn left(&self) -> usize { self.n[0] as usize & 63 } }
fn stir(h: &mut [u32; 5], b: &[u8]) { let mut w = [0u32; 80]; for i in 0..16 { w[i] = u32::from_be_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()) } for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) } let [mut a, mut b, mut c, mut d, mut e] = *h; for (i, w) in w.iter().enumerate() { let (f, k) = match i / 20 { 0 => (b & c | !b & d, 0x5a827999), 1 => (b ^ c ^ d, 0x6ed9eba1), 2 => (b & c | b & d | c & d, 0x8f1bbcdc), _ => (b ^ c ^ d, 0xca62c1d6u32) }; let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w); (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t) } for (h, v) in h.iter_mut().zip([a, b, c, d, e]) { *h = h.wrapping_add(v) } }
fn sum_start() -> Sum { Sum { h: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0], n: [0; 2], buf: [0; 64] } }
fn sum_more(s: &mut Sum, mut d: &[u8]) { while !d.is_empty() { let at = s.left(); let k = (64 - at).min(d.len()); s.buf[at..at + k].copy_from_slice(&d[..k]); let n = s.all() + k as u64; s.n = [n as u32, (n >> 32) as u32]; d = &d[k..]; if s.left() == 0 { let b = s.buf; stir(&mut s.h, &b) } } }
fn sum_end(s: &mut Sum) -> [u8; 20] { let bits = s.all() * 8; sum_more(s, &[0x80]); while s.left() != 56 { sum_more(s, &[0]) } sum_more(s, &bits.to_be_bytes()); let mut o = [0; 20]; for (i, h) in s.h.iter().enumerate() { o[i * 4..i * 4 + 4].copy_from_slice(&h.to_be_bytes()) } o }
extern "sysv64" fn sha_init(s: *mut Sum) -> i32 { unsafe { s.write_unaligned(sum_start()) } 1 }
extern "sysv64" fn sha_update(s: *mut Sum, d: *const u8, n: u32) -> i32 { unsafe { let mut x = s.read_unaligned(); sum_more(&mut x, std::slice::from_raw_parts(d, n as usize)); s.write_unaligned(x) } 1 }
extern "sysv64" fn sha_final(o: *mut [u8; 20], s: *mut Sum) -> i32 { unsafe { let mut x = s.read_unaligned(); *o = sum_end(&mut x) } 1 }
extern "sysv64" fn sha_all(d: *const u8, n: u32, o: *mut [u8; 20]) -> usize { let mut x = sum_start(); if n > 0 { sum_more(&mut x, unsafe { std::slice::from_raw_parts(d, n as usize) }) } unsafe { *o = sum_end(&mut x) } o as usize }

// ---- asked of the system, and answered with “no”
extern "sysv64" fn no_attr() -> isize { fail(93); -1 }
extern "sysv64" fn zero() -> usize { 0 }
extern "sysv64" fn ae_none() -> i32 { -1701 }
extern "sysv64" fn ae_make(_: u32, _: usize, _: usize, o: *mut [u64; 2]) -> i32 { if !o.is_null() { unsafe { o.write_unaligned([0, 0]) } } 0 }
extern "sysv64" fn ae_list(_: usize, _: usize, _: bool, o: *mut [u64; 2]) -> i32 { ae_make(0, 0, 0, o) }
extern "sysv64" fn ae_send() -> i32 { -600 }
extern "sysv64" fn not_found() -> i32 { -43 }
extern "sysv64" fn denied() -> i32 { -60005 }
extern "sysv64" fn sec_no() -> i32 { -67062 }
extern "sysv64" fn uuid_make(_: usize) -> Id { msg![Id; msg![Id; named("NSUUID").unwrap(), "alloc"], "init"] }
extern "sysv64" fn uuid_text(_: usize, o: Id) -> Id { retain(msg![Id; o, "UUIDString"]) }
extern "sysv64" fn date_make(_: usize, t: f64) -> Id { put("NSDate", t) }
extern "sysv64" fn date_time(o: Id) -> f64 { *own::<f64>(o) }
extern "sysv64" fn df_make(_: usize, _: Id, d: i64, t: i64) -> Id { let days = ["", "M/d/yy", "MMM d, yyyy", "MMMM d, yyyy", "EEEE, MMMM d, yyyy"]; let f = match (d, t) { (0, 0) => String::new(), (0, _) => "h:mm a".into(), (d, 0) => days[d.clamp(0, 4) as usize].into(), (d, _) => format!("{}, h:mm a", days[d.clamp(0, 4) as usize]) }; put("NSDateFormatter", Str(f)) }
extern "sysv64" fn df_text(_: usize, f: Id, d: Id) -> Id { retain(msg![Id; f, "stringFromDate:", d => Id]) }
extern "sysv64" fn df_set(f: Id, t: Id) { msg![(); f, "setDateFormat:", t => Id] }
extern "sysv64" fn capital(s: Id, _: Id) { let t = text(msg![Id; s, "capitalizedString"]); own::<Str>(s).0 = t }
extern "sysv64" fn middle(a: Range, b: Range) -> Range { let at = a.at.max(b.at); let e = (a.at + a.n).min(b.at + b.n); if e > at { Range { at, n: e - at } } else { Range { at: 0, n: 0 } } }
extern "sysv64" fn zone_mem() -> usize { crate::c::zone() }
/// What a disk is, in the shape `statfs` gives it.
fn disk_of(p: &str, o: *mut u8) { let (all, free) = crate::system::room_on(p); let at = crate::system::volumes().into_iter().filter(|v| v == "/" || p == v || p.starts_with(&format!("{v}/"))).max_by_key(|v| v.len()).unwrap_or("/".into());
    unsafe { std::ptr::write_bytes(o, 0, 2168); (o as *mut u32).write_unaligned(4096); (o.add(4) as *mut i32).write_unaligned(1 << 20); for (i, v) in [all / 4096, free / 4096, free / 4096, 1 << 32, 1 << 31].iter().enumerate() { (o.add(8 + i * 8) as *mut u64).write_unaligned(*v) } (o.add(64) as *mut u32).write_unaligned(0x1000); std::ptr::copy_nonoverlapping(c"apfs".as_ptr() as *const u8, o.add(72), 5); std::ptr::copy_nonoverlapping(at.as_ptr(), o.add(88), at.len().min(1000)); let dev = format!("/dev/disk{}", if at == "/" { "1s1".into() } else { at.replace("/Volumes/", "") }); std::ptr::copy_nonoverlapping(dev.as_ptr(), o.add(1112), dev.len().min(1000)) } }
extern "sysv64" fn disk(p: S, o: *mut u8) -> i32 { let p = crate::c::string(p); if !crate::path::host(&p).exists() { return fail(2) } disk_of(&p, o); 0 }
extern "sysv64" fn disk_fd(_: i32, o: *mut u8) -> i32 { disk_of("/", o); 0 }
extern "sysv64" fn disks(o: *mut u8, n: i32, _: i32) -> i32 { let l = crate::system::volumes(); if !o.is_null() { for (i, v) in l.iter().enumerate().take(n.max(0) as usize / 2168) { disk_of(v, unsafe { o.add(i * 2168) }) } return l.len().min(n.max(0) as usize / 2168) as i32 } l.len() as i32 }
extern "sysv64" fn mounts(o: *mut usize, _: i32) -> i32 { let l = crate::system::volumes(); let b = Box::leak(vec![0u8; 2168 * l.len()].into_boxed_slice()).as_mut_ptr(); for (i, v) in l.iter().enumerate() { disk_of(v, unsafe { b.add(i * 2168) }) } unsafe { *o = b as usize } l.len() as i32 }
// ---- CFURLEnumerator, for the disks
extern "sysv64" fn each_disk(_: usize, _: u32, _: Id) -> Id { put("NSEnumerator", Walk(crate::system::volumes().iter().map(|v| retain(crate::system::file_url(v))).collect(), 0)) }
extern "sysv64" fn each_file(_: usize, d: Id, _: u32, _: Id) -> Id { let p = crate::system::url_file(d); let mut l: Vec<String> = std::fs::read_dir(crate::path::host(&p)).map(|r| r.flatten().map(|e| format!("{}/{}", p.trim_end_matches('/'), e.file_name().to_string_lossy())).collect()).unwrap_or_default(); l.sort(); put("NSEnumerator", Walk(l.iter().map(|v| retain(crate::system::file_url(v))).collect(), 0)) }
extern "sysv64" fn next_url(e: Id, o: *mut Id, _: usize) -> i64 { let u = msg![Id; e, "nextObject"]; if u == 0 { return 2 } unsafe { *o = u } 1 }
extern "sysv64" fn url_values(u: Id, k: Id, e: *mut Id) -> Id { retain(msg![Id; u, "resourceValuesForKeys:error:", k => Id, e as usize => usize]) }
extern "sysv64" fn url_value(u: Id, k: Id, o: *mut Id, _: usize) -> bool { let d = msg![Id; u, "resourceValuesForKeys:error:", list(vec![k]) => Id, 0 => usize]; let x = if d == 0 { 0 } else { msg![Id; d, "objectForKey:", k => Id] }; unsafe { if !o.is_null() { *o = if x == 0 { 0 } else { retain(x) } } } x != 0 }

// ---- the net as the system knows it: there, and without a proxy of its own
extern "sysv64" fn no_proxies(_: usize) -> Id { new("NSDictionary") }
extern "sysv64" fn store(_: usize, _: Id, _: usize, _: usize) -> Id { new("NSObject") }
extern "sysv64" fn net_there(_: usize, o: *mut u32) -> bool { if !o.is_null() { unsafe { *o = 2 } } true }
extern "sysv64" fn yes() -> bool { true }
// ---- memory in zones: there is one, and it is everywhere
extern "sysv64" fn zones(_: u32, _: usize, o: *mut *mut usize, n: *mut u32) -> i32 { unsafe { if !o.is_null() { *o = std::ptr::null_mut() } if !n.is_null() { *n = 0 } } 0 }
extern "sysv64" fn many_none() -> u32 { 0 }
extern "sysv64" fn paged(n: usize) -> usize { let f: extern "sysv64" fn(usize, usize) -> usize = unsafe { std::mem::transmute(crate::find("_aligned_alloc").unwrap()) }; f(4096, n.next_multiple_of(4096)) }
extern "sysv64" fn paged_in(_: usize, n: usize) -> usize { paged(n) }
extern "sysv64" fn zone_name_(_: usize) -> S { c"DefaultMallocZone".as_ptr() }
// ---- numbers
extern "sysv64" fn nan(_: S) -> f64 { f64::NAN } extern "sysv64" fn nanf(_: S) -> f32 { f32::NAN }
extern "sysv64" fn llroundf(v: f32) -> i64 { v.round() as i64 }
extern "sysv64" fn ti_f(lo: u64, hi: i64) -> f64 { ((hi as i128) << 64 | lo as i128) as f64 }
extern "sysv64" fn wipe(p: *mut u8, max: usize, c: i32, n: usize) -> i32 { if p.is_null() { return 22 } for i in 0..n.min(max) { unsafe { p.add(i).write_volatile(c as u8) } } (n > max) as i32 * 34 }
extern "sysv64" fn core_now(o: *mut usize) -> i32 { if !o.is_null() { unsafe { *o = 0 } } 0 }
extern "sysv64" fn minus() -> i32 { fail(78); -1 }

pub fn all() -> Vec<T> { vec![table! {
    "_SCDynamicStoreCopyProxies" => no_proxies, "_SCDynamicStoreCreate" => store, "_SCDynamicStoreCopyValue" => zero, "_SCDynamicStoreKeyCreateNetworkGlobalEntity" => zero, "_SCNetworkServiceCopy" => zero, "_SCNetworkServiceGetInterface" => zero, "_SCPreferencesCreate" => zero, "_SCNetworkInterfaceGetInterfaceType" => zero,
    "_SCNetworkReachabilityCreateWithAddress" => store, "_SCNetworkReachabilityCreateWithName" => store, "_SCNetworkReachabilityCreateWithAddressPair" => store, "_SCNetworkReachabilityGetFlags" => net_there, "_SCNetworkReachabilitySetCallback" => yes, "_SCNetworkReachabilityScheduleWithRunLoop" => yes, "_SCNetworkReachabilityUnscheduleFromRunLoop" => yes, "_SCNetworkReachabilitySetDispatchQueue" => yes,
    "_malloc_get_all_zones" => zones, "_malloc_create_zone" => zone_mem, "_malloc_destroy_zone" => zero, "_malloc_get_zone_name" => zone_name_, "_malloc_set_zone_name" => zero, "_malloc_zone_batch_malloc" => many_none, "_malloc_zone_batch_free" => zero, "_malloc_zone_check" => yes, "_malloc_zone_from_ptr" => zone_mem, "_malloc_zone_log" => zero, "_malloc_zone_print" => zero, "_malloc_zone_print_ptr_info" => zero, "_malloc_zone_register" => zero, "_malloc_zone_unregister" => zero, "_malloc_zone_valloc" => paged_in, "_valloc" => paged, "_malloc_jumpstart" => zero, "__malloc_fork_prepare" => zero, "__malloc_fork_parent" => zero, "__malloc_fork_child" => zero,
    "_nan" => nan, "_nanf" => nanf, "_llroundf" => llroundf, "___floattidf" => ti_f, "_memset_s" => wipe, "_pthread_cpu_number_np" => core_now, "_proc_pidinfo" => zero, "_confstr" => zero, "_fsctl" => minus, "_gethostuuid" => minus, "_getcontext" => minus, "_setcontext" => minus, "_res_9_init" => minus, "_res_9_close" => zero, "_connectx" => minus,
    "_CC_SHA1_Init" => sha_init, "_CC_SHA1_Update" => sha_update, "_CC_SHA1_Final" => sha_final, "_CC_SHA1" => sha_all,
    "_AECreateDesc" => ae_make, "_AECreateList" => ae_list, "_AECreateAppleEvent" => ae_send, "_AEDisposeDesc" => zero, "_AECoerceDesc" => ae_none, "_AECoercePtr" => ae_none, "_AECountItems" => ae_none, "_AEGetNthDesc" => ae_none, "_AEGetParamDesc" => ae_none, "_AEGetParamPtr" => ae_none, "_AEPutParamDesc" => ae_none, "_AEPutParamPtr" => ae_none, "_AESendMessage" => ae_send, "_CreateObjSpecifier" => ae_none,
    "_AuthorizationCreate" => denied, "_AuthorizationCopyRights" => denied, "_AuthorizationExecuteWithPrivileges" => denied, "_AuthorizationFree" => zero,
    "_BZ2_bzReadOpen" => zero, "_BZ2_bzRead" => zero, "_BZ2_bzReadClose" => zero, "_xar_open" => zero, "_xar_close" => zero, "_xar_iter_new" => zero, "_xar_file_first" => zero, "_xar_file_next" => zero, "_xar_get_path" => zero, "_xar_prop_get" => not_found, "_xar_extract_tofile" => not_found, "_xar_subdoc_first" => zero, "_xar_subdoc_next" => zero, "_xar_subdoc_name" => zero, "_xar_subdoc_prop_get" => not_found,
    "_CFUUIDCreate" => uuid_make, "_CFUUIDCreateString" => uuid_text, "_CFDateCreate" => date_make, "_CFDateGetAbsoluteTime" => date_time, "_CFDateFormatterCreate" => df_make, "_CFDateFormatterCreateStringWithDate" => df_text, "_CFDateFormatterSetFormat" => df_set, "_CFStringCapitalize" => capital,
    "_CFURLCreateFromFSRef" => zero, "_CFURLGetFSRef" => zero, "_FSCopyObjectSync" => not_found, "_FSMoveObjectSync" => not_found, "_FSFindFolder" => not_found, "_FSGetCatalogInfo" => not_found, "_FSPathMakeRef" => not_found, "_FSPathMakeRefWithOptions" => not_found, "_FSRefMakePath" => not_found, "_LSFindApplicationForInfo" => not_found, "_LSOpenApplication" => not_found,
    "_GetNextProcess" => ae_send, "_GetProcessInformation" => ae_send, "_CGWindowListCreateImage" => zero, "_CopySymbolicHotKeys" => zero, "_PushSymbolicHotKeyMode" => zero, "_PopSymbolicHotKeyMode" => zero, "_AXValueCreate" => zero, "_AXUIElementGetTypeID" => zero,
    "_JSGlobalContextCreate" => zero, "_JSGlobalContextRelease" => zero, "_JSContextGetGlobalObject" => zero, "_JSEvaluateScript" => zero, "_JSObjectGetProperty" => zero, "_JSStringCreateWithCFString" => zero, "_JSStringCreateWithUTF8CString" => zero, "_JSStringGetLength" => zero, "_JSStringGetUTF8CString" => zero, "_JSStringRelease" => zero, "_JSValueCreateJSONString" => zero,
    "_LSSharedFileListCreate" => zero, "_LSSharedFileListCopySnapshot" => zero, "_LSSharedFileListInsertItemURL" => zero, "_LSSharedFileListItemRemove" => zero, "_LSSharedFileListItemResolve" => not_found,
    "_SecCodeCopyDesignatedRequirement" => sec_no, "_SecCodeCopySigningInformation" => sec_no, "_SecRequirementCopyString" => sec_no, "_SecStaticCodeCheckValidityWithErrors" => sec_no, "_SecStaticCodeCreateWithPath" => sec_no, "_SecRequirementCreateWithString" => sec_no, "_SecItemImport" => sec_no, "_SecDigestTransformCreate" => zero, "_SecTransformConnectTransforms" => zero, "_SecTransformCreateGroupTransform" => zero, "_SecTransformCreateReadTransformWithReadStream" => zero, "_SecTransformExecute" => zero, "_SecVerifyTransformCreate" => zero,
    "_NSDefaultMallocZone" => zone_mem, "_NSDisableScreenUpdates" => zero, "_NSEnableScreenUpdates" => zero, "_NSIntersectionRange" => middle, "_asl_new" => zero, "_asl_open" => zero, "_asl_send" => zero, "_asl_set" => zero, "_fts_open$INODE64" => zero, "_fts_read$INODE64" => zero, "_fts_close$INODE64" => zero, "_getxattr" => no_attr, "_removexattr" => no_attr, "_lchmod" => zero, "_statfs$INODE64" => disk, "_fstatfs$INODE64" => disk_fd, "_getfsstat$INODE64" => disks, "_getmntinfo$INODE64" => mounts, "_getmntinfo" => mounts, "_CFURLEnumeratorCreateForMountedVolumes" => each_disk, "_CFURLEnumeratorCreateForDirectoryURL" => each_file, "_CFURLEnumeratorGetNextURL" => next_url, "_CFURLCopyResourcePropertiesForKeys" => url_values, "_CFURLCopyResourcePropertyForKey" => url_value, "_fstatfs" => disk_fd, "_statfs" => disk
}] }
#[cfg(test)] mod tests { #[test] fn sha1() { let mut s = super::sum_start(); for c in "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".as_bytes().chunks(7) { super::sum_more(&mut s, c) } assert_eq!(super::sum_end(&mut s)[..4], [0x84, 0x98, 0x3e, 0x44]) } }
