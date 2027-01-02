//! The part of macOS' own `libcurl` that programs lean on, carried out by the system's way to the web.
use crate::c::{S, T, bytes, string};
use crate::table;
use crate::web::{self, Heads, Wish};
use std::collections::{HashMap, VecDeque};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

type Put = extern "sysv64" fn(*const u8, usize, usize, usize) -> usize;
#[derive(Default, Clone)] struct Part { name: String, file: String, kind: String, data: Vec<u8> }
#[derive(Default)] struct Easy { o: HashMap<u32, usize>, words: HashMap<u32, String>, body: Option<Vec<u8>>, form: Option<Vec<Part>>, code: u32, heads: Heads, last: String, kind: CString, url: CString, got: u64, took: f64, turns: u32, kept: Vec<CString> }
#[repr(C)] struct Node { data: *mut std::ffi::c_char, next: *mut Node }
/// What the thread that fetches hands over, piece by piece.
enum Bit { Head(u32, Heads), More(Vec<u8>), End(i32, String, u32) }
#[derive(Default)] struct Line { q: Mutex<VecDeque<Bit>>, off: AtomicBool }
static BELL: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());
fn ring() { *BELL.0.lock().unwrap() += 1; BELL.1.notify_all() }

fn word(e: &Easy, k: u32) -> Option<&str> { e.words.get(&k).map(|s| s.as_str()) }
fn num(e: &Easy, k: u32) -> usize { e.o.get(&k).copied().unwrap_or(0) }
fn list(mut n: *const Node) -> Vec<String> { let mut v = vec![]; while !n.is_null() { unsafe { v.push(string((*n).data)); n = (*n).next } } v }
fn base64(b: &[u8]) -> String { crate::system::base64(b) }
fn wish(e: &Easy) -> Result<Wish, i32> {
    let mut url = word(e, 10002).ok_or(3)?.to_string(); if !url.contains("://") { url = format!("http://{url}") } let mut heads: Heads = vec![]; for h in list(num(e, 10023) as *const Node) { if let Some((k, v)) = h.split_once(':') { if !v.trim().is_empty() { heads.push((k.trim().into(), v.trim().into())) } } }
    for (k, n) in [(10018, "User-Agent"), (10016, "Referer"), (10022, "Cookie")] { if let Some(v) = word(e, k) && !heads.iter().any(|h| h.0.eq_ignore_ascii_case(n)) { heads.push((n.into(), v.into())) } }
    if let Some(r) = word(e, 10007) { heads.push(("Range".into(), format!("bytes={r}"))) } else if num(e, 30116) > 0 { heads.push(("Range".into(), format!("bytes={}-", num(e, 30116)))) } if let Some(u) = word(e, 10005) { heads.push(("Authorization".into(), format!("Basic {}", base64(u.as_bytes())))) }
    let mut body = vec![]; if let Some(f) = &e.form { let line = "----SimpleOSFormLine7d1c"; for p in f { body.extend(format!("--{line}\r\nContent-Disposition: form-data; name=\"{}\"", p.name).bytes()); if !p.file.is_empty() { body.extend(format!("; filename=\"{}\"", p.file).bytes()) } if !p.kind.is_empty() { body.extend(format!("\r\nContent-Type: {}", p.kind).bytes()) } body.extend(b"\r\n\r\n"); body.extend(&p.data); body.extend(b"\r\n") } body.extend(format!("--{line}--\r\n").bytes()); heads.push(("Content-Type".into(), format!("multipart/form-data; boundary={line}"))) }
    else if let Some(b) = &e.body { body = b.clone() } else if num(e, 10015) != 0 { let n = match (num(e, 60), num(e, 30120)) { (0, 0) => bytes(num(e, 10015) as S).len(), (0, n) | (n, _) => n }; body = unsafe { std::slice::from_raw_parts(num(e, 10015) as *const u8, n) }.to_vec() }
    else if (num(e, 46) != 0 || num(e, 47) != 0) && num(e, 20012) != 0 { let f: Put = unsafe { std::mem::transmute(num(e, 20012)) }; let mut b = vec![0u8; 65536]; loop { let n = f(b.as_mut_ptr(), 1, b.len(), num(e, 10009)); if n == 0 || n > b.len() || body.len() > 1 << 30 { break } body.extend(&b[..n]) } }
    let posts = e.form.is_some() || e.body.is_some() || num(e, 10015) != 0 || num(e, 47) != 0; if posts && !heads.iter().any(|h| h.0.eq_ignore_ascii_case("Content-Type")) { heads.push(("Content-Type".into(), "application/x-www-form-urlencoded".into())) }
    let how = word(e, 10036).map(String::from).unwrap_or(if num(e, 44) != 0 { "HEAD".into() } else if num(e, 46) != 0 { "PUT".into() } else if posts && num(e, 80) == 0 { "POST".into() } else { "GET".into() });
    let t = if num(e, 155) > 0 { num(e, 155) as f64 / 1000. } else if num(e, 13) > 0 { num(e, 13) as f64 } else { 120. }; Ok(Wish { how, url, heads, body, time: t })
}
/// Goes along with what a server sends people on to, when that is wanted.
fn fetch(mut w: Wish, follow: bool, most: usize, l: &Line) -> (i32, String, u32) {
    let mut turns = 0; loop {
        let mut on = None; let url = w.url.clone(); let r = web::get(&w, &mut |c, h| { if follow && matches!(c, 301 | 302 | 303 | 307 | 308) && turns < most as u32 && let Some(t) = h.iter().find(|x| x.0.eq_ignore_ascii_case("location")) { on = Some((c, joined(&url, &t.1))); return false } l.q.lock().unwrap().push_back(Bit::Head(c, h.clone())); ring(); !l.off.load(Relaxed) }, &mut |b| { l.q.lock().unwrap().push_back(Bit::More(b.to_vec())); ring(); while l.q.lock().unwrap().len() > 64 && !l.off.load(Relaxed) { std::thread::sleep(Duration::from_millis(2)) } !l.off.load(Relaxed) });
        if let Some((c, t)) = on { turns += 1; if matches!(c, 301..=303) && w.how == "POST" { w.how = "GET".into(); w.body.clear() } w.url = t; continue }
        return (match r { Ok(()) => 0, Err(-1001) => 28, Err(-1003) => 6, Err(-1004) => 7, Err(-1005) => 56, Err(-1200) => 60, Err(-1002 | -1000) => 3, Err(-999) => 42, Err(_) => 7 }, w.url, turns)
    }
}
fn joined(a: &str, b: &str) -> String { if b.contains("://") { return b.into() } let Some((k, r)) = a.split_once("://") else { return b.into() }; if let Some(x) = b.strip_prefix("//") { return format!("{k}://{x}") } let host = r.split(['/', '?', '#']).next().unwrap(); if b.starts_with('/') { return format!("{k}://{host}{b}") } let p = r[host.len()..].split(['?', '#']).next().unwrap(); format!("{k}://{host}{}/{b}", p.rsplit_once('/').map_or("", |x| x.0)) }
fn give(e: &Easy, f: u32, d: u32, b: &[u8]) -> bool { let to = num(e, d); let g = num(e, f); if g == 0 { if f == 20011 { if to != 0 { { crate::stdio::fwrite(b.as_ptr(), 1, b.len(), to); } } else { use std::io::Write; let _ = std::io::stdout().write_all(b); } } return true } let g: Put = unsafe { std::mem::transmute(g) }; g(b.as_ptr(), 1, b.len(), to) == b.len() }
/// Takes one piece to whoever asked for it. Says how it ended once it has.
fn take(e: &mut Easy, b: Bit) -> Option<i32> { match b {
    Bit::Head(c, h) => { e.code = c; e.kind = CString::new(h.iter().find(|x| x.0.eq_ignore_ascii_case("content-type")).map_or(String::new(), |x| x.1.clone())).unwrap_or_default(); if num(e, 20079) != 0 || num(e, 10029) != 0 && num(e, 20011) != 0 { let mut l = vec![format!("HTTP/1.1 {c} \r\n")]; l.extend(h.iter().map(|(k, v)| format!("{k}: {v}\r\n"))); l.push("\r\n".into()); let f = if num(e, 20079) != 0 { 20079 } else { 20011 }; for t in l { if !give(e, f, 10029, t.as_bytes()) { return Some(23) } } } e.heads = h; if num(e, 45) != 0 && c >= 400 { return Some(22) } None }
    Bit::More(b) => { e.got += b.len() as u64; if num(e, 44) == 0 && !give(e, 20011, 10001, &b) { return Some(23) } let all = e.heads.iter().find(|x| x.0.eq_ignore_ascii_case("content-length")).and_then(|x| x.1.parse::<u64>().ok()).unwrap_or(0); let off = e.o.get(&43).copied().unwrap_or(1) != 0; if !off { let d = num(e, 10057); let stop = if num(e, 20219) != 0 { let f: extern "sysv64" fn(usize, i64, i64, i64, i64) -> i32 = unsafe { std::mem::transmute(num(e, 20219)) }; f(d, all as i64, e.got as i64, 0, 0) } else if num(e, 20056) != 0 { let f: extern "sysv64" fn(usize, f64, f64, f64, f64) -> i32 = unsafe { std::mem::transmute(num(e, 20056)) }; f(d, all as f64, e.got as f64, 0., 0.) } else { 0 }; if stop != 0 { return Some(42) } } None }
    Bit::End(r, u, t) => { e.last = u; e.turns = t; e.url = CString::new(e.last.clone()).unwrap_or_default(); Some(r) } } }
fn start(e: &mut Easy) -> Result<Arc<Line>, i32> { e.code = 0; e.got = 0; e.heads.clear(); let w = wish(e)?; let (f, m) = (num(e, 52) != 0, e.o.get(&68).map_or(30, |m| if *m as i64 as i32 == -1 { 1000 } else { *m })); let l = Arc::new(Line::default()); let k = l.clone(); std::thread::spawn(move || { let (r, u, t) = fetch(w, f, m, &k); k.q.lock().unwrap().push_back(Bit::End(r, u, t)); ring() }); Ok(l) }
fn over(e: &Easy, r: i32) -> i32 { if r != 0 && num(e, 10010) != 0 { let w = bytes(words(r)); let p = num(e, 10010) as *mut u8; unsafe { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); *p.add(w.len()) = 0 } } r }
extern "sysv64" fn perform(e: &mut Easy) -> i32 { let t = Instant::now(); let l = match start(e) { Ok(l) => l, Err(r) => return over(e, r) }; loop { let g = *BELL.0.lock().unwrap(); let b = l.q.lock().unwrap().pop_front(); if let Some(b) = b { if let Some(r) = take(e, b) { l.off.store(true, Relaxed); e.took = t.elapsed().as_secs_f64(); return over(e, r) } continue } let b = BELL.0.lock().unwrap(); if *b == g { drop(BELL.1.wait_timeout(b, Duration::from_millis(500)).unwrap()) } } }

extern "sysv64" fn easy() -> *mut Easy { Box::into_raw(Box::default()) }
extern "sysv64" fn twin(e: &Easy) -> *mut Easy { Box::into_raw(Box::new(Easy { o: e.o.clone(), words: e.words.clone(), body: e.body.clone(), form: e.form.clone(), ..Default::default() })) }
extern "sysv64" fn clean(e: *mut Easy) { if !e.is_null() { unsafe { drop(Box::from_raw(e)) } } }
extern "sysv64" fn reset(e: &mut Easy) { *e = Easy::default() }
extern "sysv64" fn setopt(e: *mut Easy, k: u32, v: usize) -> i32 { if e.is_null() { return 43 } let e = unsafe { &mut *e }; match k {
    10165 => { let n = match (num(e, 60), num(e, 30120)) { (0, 0) => bytes(v as S).len(), (0, n) | (n, _) => n }; e.body = Some(unsafe { std::slice::from_raw_parts(v as *const u8, n) }.to_vec()) } 10269 => e.form = if v == 0 { None } else { Some(unsafe { (*(v as *const Form)).0.clone() }) },
    10015 => { e.body = None; e.o.insert(k, v); } 80 => { e.o.insert(47, 0); e.o.insert(44, 0); e.o.insert(10015, 0); e.body = None; }
    // texts are copied, as curl does
    10002 | 10005 | 10007 | 10016 | 10018 | 10022 | 10036 | 10004 | 10065 | 10102 | 10031 | 10082 => { if v == 0 { e.words.remove(&k); } else { e.words.insert(k, string(v as S)); } } _ => { e.o.insert(k, v); } } 0 }
extern "sysv64" fn getinfo(e: &mut Easy, k: u32, o: *mut u64) -> i32 { let f = |v: f64| v.to_bits(); let all = e.heads.iter().find(|x| x.0.eq_ignore_ascii_case("content-length")).and_then(|x| x.1.parse::<i64>().ok()).unwrap_or(-1); unsafe { *o = match k & 0xfffff { _ if k == 0x100001 => { if e.url.is_empty() { e.url = CString::new(word(e, 10002).unwrap_or("").to_string()).unwrap_or_default() } e.url.as_ptr() as u64 }, _ if k == 0x100012 => if e.kind.is_empty() { 0 } else { e.kind.as_ptr() as u64 }, _ if k == 0x100015 => num(e, 10103) as u64, _ if k == 0x100020 => c"".as_ptr() as u64, _ if k == 0x200002 => e.code as u64, _ if k == 0x200014 => e.turns as u64, _ if k >> 20 == 3 => match k & 0xffff { 8 => f(e.got as f64), 15 => f(all as f64), 9 => f(e.got as f64 / e.took.max(0.001)), _ => f(e.took) }, _ if k >> 20 == 6 => match k & 0xffff { 8 => e.got, 15 => all as u64, 9 => (e.got as f64 / e.took.max(0.001)) as u64, _ => (e.took * 1e6) as u64 }, _ => 0 } } 0 }
extern "sysv64" fn words(r: i32) -> S { match r { 0 => c"No error", 1 => c"Unsupported protocol", 3 => c"URL using bad/illegal format or missing URL", 6 => c"Couldn't resolve host name", 7 => c"Couldn't connect to server", 22 => c"HTTP response code said error", 23 => c"Failed writing received data to disk/application", 28 => c"Timeout was reached", 42 => c"Operation was aborted by an application callback", 56 => c"Failure when receiving data from the peer", 60 => c"SSL peer certificate or SSH remote key was not OK", _ => c"Error" }.as_ptr() }
extern "sysv64" fn add(l: *mut Node, t: S) -> *mut Node { let n = Box::into_raw(Box::new(Node { data: CString::new(bytes(t)).unwrap_or_default().into_raw(), next: std::ptr::null_mut() })); if l.is_null() { return n } unsafe { let mut p = l; while !(*p).next.is_null() { p = (*p).next } (*p).next = n } l }
extern "sysv64" fn drop_list(mut l: *mut Node) { while !l.is_null() { unsafe { let n = Box::from_raw(l); drop(CString::from_raw(n.data)); l = n.next } } }
fn out(v: Vec<u8>) -> *mut u8 { let p = crate::c::malloc(v.len() + 1); unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len()); *p.add(v.len()) = 0 } p }
extern "sysv64" fn escape(_: usize, s: *const u8, n: i32) -> *mut u8 { let b = if n > 0 { unsafe { std::slice::from_raw_parts(s, n as usize) } } else { bytes(s as S) }; out(b.iter().flat_map(|c| if c.is_ascii_alphanumeric() || b"-._~".contains(c) { vec![*c] } else { format!("%{c:02X}").into_bytes() }).collect()) }
extern "sysv64" fn unescape(_: usize, s: *const u8, n: i32, o: *mut i32) -> *mut u8 { let b = if n > 0 { unsafe { std::slice::from_raw_parts(s, n as usize) } } else { bytes(s as S) }; let mut v = vec![]; let mut i = 0; while i < b.len() { let h = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()); if b[i] == b'%' && let Some(h) = h { v.push(h); i += 3 } else { v.push(b[i]); i += 1 } } if !o.is_null() { unsafe { *o = v.len() as i32 } } out(v) }
extern "sysv64" fn zero() -> usize { 0 } extern "sysv64" fn some() -> usize { 1 }
extern "sysv64" fn version() -> S { c"libcurl/8.7.1 SimpleOS".as_ptr() }
#[repr(C)] struct About { age: i32, v: S, n: u32, host: S, can: i32, ssl: S, ssl_n: i64, z: S, kinds: *const S, rest: [usize; 24] } struct Shared<T>(T); unsafe impl<T> Sync for Shared<T> {} unsafe impl<T> Send for Shared<T> {}
extern "sysv64" fn about() -> *const About { static KINDS: Shared<[S; 3]> = Shared([c"http".as_ptr(), c"https".as_ptr(), std::ptr::null()]); static A: std::sync::OnceLock<Shared<About>> = std::sync::OnceLock::new(); &A.get_or_init(|| Shared(About { age: 3, v: c"8.7.1".as_ptr(), n: 0x080701, host: c"x86_64-apple-darwin23.0".as_ptr(), can: 1 << 2 | 1 << 3 | 1 << 7 | 1 << 0, ssl: c"SecureTransport".as_ptr(), ssl_n: 0, z: c"1.2.12".as_ptr(), kinds: KINDS.0.as_ptr(), rest: [0; 24] })).0 }

// ---- several at once
#[repr(C)] struct Word { msg: i32, e: *mut Easy, r: i64 }
#[derive(Default)] struct Many { all: Vec<(usize, Option<Arc<Line>>, Instant_)>, done: VecDeque<(usize, i32)>, last: Option<Box<Word>> }
#[derive(Clone, Copy)] struct Instant_(Instant); impl Default for Instant_ { fn default() -> Self { Instant_(Instant::now()) } }
extern "sysv64" fn many() -> *mut Many { Box::into_raw(Box::default()) }
extern "sysv64" fn join(m: &mut Many, e: usize) -> i32 { if m.all.iter().any(|x| x.0 == e) { return 7 } let r = start(unsafe { &mut *(e as *mut Easy) }); match r { Ok(l) => m.all.push((e, Some(l), Instant_::default())), Err(r) => { m.all.push((e, None, Instant_::default())); m.done.push_back((e, r)) } } 0 }
extern "sysv64" fn leave(m: &mut Many, e: usize) -> i32 { m.all.retain(|x| { if x.0 == e && let Some(l) = &x.1 { l.off.store(true, Relaxed) } x.0 != e }); m.done.retain(|d| d.0 != e); 0 }
extern "sysv64" fn go(m: &mut Many, n: *mut i32) -> i32 { let now: Vec<(usize, Arc<Line>, Instant_)> = m.all.iter().filter_map(|x| x.1.clone().map(|l| (x.0, l, x.2))).collect(); for (e, l, t) in now { loop { let b = l.q.lock().unwrap().pop_front(); let Some(b) = b else { break }; let x = unsafe { &mut *(e as *mut Easy) }; if let Some(r) = take(x, b) { l.off.store(true, Relaxed); x.took = t.0.elapsed().as_secs_f64(); over(x, r); if let Some(a) = m.all.iter_mut().find(|a| a.0 == e) { a.1 = None } m.done.push_back((e, r)); break } } } if !n.is_null() { unsafe { *n = m.all.iter().filter(|x| x.1.is_some()).count() as i32 } } 0 }
extern "sysv64" fn read(m: &mut Many, n: *mut i32) -> *const Word { let Some((e, r)) = m.done.pop_front() else { if !n.is_null() { unsafe { *n = 0 } } return std::ptr::null() }; if !n.is_null() { unsafe { *n = m.done.len() as i32 } } m.last = Some(Box::new(Word { msg: 1, e: e as *mut Easy, r: r as i64 })); &**m.last.as_ref().unwrap() }
extern "sysv64" fn wait(m: &mut Many, _: usize, _: u32, ms: i32, n: *mut i32) -> i32 { let end = Instant::now() + Duration::from_millis(ms.max(0) as u64); let ready = |m: &Many| m.all.iter().filter(|x| x.1.as_ref().is_some_and(|l| !l.q.lock().unwrap().is_empty())).count(); loop { let g = *BELL.0.lock().unwrap(); let k = ready(m); let left = end.saturating_duration_since(Instant::now()); if k > 0 || left.is_zero() { if !n.is_null() { unsafe { *n = k as i32 } } return 0 } let b = BELL.0.lock().unwrap(); if *b == g { drop(BELL.1.wait_timeout(b, left).unwrap()) } } }
extern "sysv64" fn wake(_: usize) -> i32 { ring(); 0 }
extern "sysv64" fn many_end(m: *mut Many) -> i32 { let m = unsafe { Box::from_raw(m) }; for x in &m.all { if let Some(l) = &x.1 { l.off.store(true, Relaxed) } } 0 }
extern "sysv64" fn many_time(m: &Many, o: *mut i64) -> i32 { unsafe { *o = if m.all.iter().any(|x| x.1.is_some()) { 50 } else { -1 } } 0 }
extern "sysv64" fn many_sets(_: usize, _: usize, _: usize, _: usize, n: *mut i32) -> i32 { unsafe { *n = -1 } 0 }
extern "sysv64" fn many_words(_: i32) -> S { c"No error".as_ptr() }

// ---- forms
struct Form(Vec<Part>); struct Slot(*mut Form, usize);
fn slot(p: &Slot) -> &mut Part { unsafe { &mut (&mut (*p.0).0)[p.1] } }
extern "sysv64" fn form(_: usize) -> *mut Form { Box::into_raw(Box::new(Form(vec![]))) }
extern "sysv64" fn part(f: *mut Form) -> *mut Slot { unsafe { (&mut (*f).0).push(Part::default()); Box::into_raw(Box::new(Slot(f, (&(*f).0).len() - 1))) } }
extern "sysv64" fn part_name(p: &Slot, n: S) -> i32 { slot(p).name = string(n); 0 } extern "sysv64" fn part_kind(p: &Slot, n: S) -> i32 { slot(p).kind = string(n); 0 } extern "sysv64" fn part_file(p: &Slot, n: S) -> i32 { slot(p).file = string(n); 0 }
extern "sysv64" fn part_data(p: &Slot, d: *const u8, n: usize) -> i32 { slot(p).data = if n == usize::MAX { bytes(d as S).to_vec() } else { unsafe { std::slice::from_raw_parts(d, n) }.to_vec() }; 0 }
extern "sysv64" fn part_read(p: &Slot, n: S) -> i32 { let f = string(n); match std::fs::read(crate::path::host(&f)) { Ok(b) => { let s = slot(p); s.data = b; s.file = f.rsplit('/').next().unwrap().into(); if s.kind.is_empty() { s.kind = "application/octet-stream".into() } 0 } Err(_) => 26 } }
extern "sysv64" fn form_end(f: *mut Form) { if !f.is_null() { unsafe { drop(Box::from_raw(f)) } } }

pub fn all() -> Vec<T> { let _ = |e: &Easy| e.kept.len(); vec![table! {
    "_curl_easy_init" => easy, "_curl_easy_duphandle" => twin, "_curl_easy_cleanup" => clean, "_curl_easy_reset" => reset, "_curl_easy_setopt" => setopt, "_curl_easy_getinfo" => getinfo, "_curl_easy_perform" => perform, "_curl_easy_strerror" => words, "_curl_easy_escape" => escape, "_curl_escape" => escape, "_curl_easy_unescape" => unescape, "_curl_easy_pause" => zero, "_curl_easy_upkeep" => zero,
    "_curl_slist_append" => add, "_curl_slist_free_all" => drop_list, "_curl_free" => crate::c::free, "_curl_global_init" => zero, "_curl_global_cleanup" => zero, "_curl_global_sslset" => zero, "_curl_version" => version, "_curl_version_info" => about, "_curl_share_init" => some, "_curl_share_setopt" => zero, "_curl_share_cleanup" => zero, "_curl_url" => zero, "_curl_url_cleanup" => zero, "_curl_url_get" => some, "_curl_url_set" => some,
    "_curl_multi_init" => many, "_curl_multi_add_handle" => join, "_curl_multi_remove_handle" => leave, "_curl_multi_perform" => go, "_curl_multi_info_read" => read, "_curl_multi_wait" => wait, "_curl_multi_poll" => wait, "_curl_multi_wakeup" => wake, "_curl_multi_cleanup" => many_end, "_curl_multi_setopt" => zero, "_curl_multi_timeout" => many_time, "_curl_multi_fdset" => many_sets, "_curl_multi_strerror" => many_words,
    "_curl_mime_init" => form, "_curl_mime_addpart" => part, "_curl_mime_name" => part_name, "_curl_mime_type" => part_kind, "_curl_mime_filename" => part_file, "_curl_mime_data" => part_data, "_curl_mime_filedata" => part_read, "_curl_mime_free" => form_end,
}] }
