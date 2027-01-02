//! Ports and messages of Mach, with which programs for the Mac talk to each other, and the lists of things to wait for.
//! Between two programs the messages go through named pipes of this user; within one they go straight into the queue.
use crate::c::{S, T, fail, string};
use crate::table;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)] enum Part { Port(u8, String), Bytes(Vec<u8>) }
#[derive(Clone, Debug)] struct Note { pid: u32, id: i32, reply: Option<(u8, String)>, parts: Vec<Part>, body: Vec<u8>, complex: bool }
struct Queue { l: Mutex<VecDeque<Note>>, served: Mutex<bool>, stop: Mutex<bool> }
#[derive(Default)] struct Right { gid: String, q: Option<Arc<Queue>>, send: u32, once: u32, set: Option<Vec<u32>>, from: u32, tell: Option<(String, i32)> }
static NAMES: Mutex<Option<HashMap<u32, Right>>> = Mutex::new(None);
static BELL: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());
fn with<R>(f: impl FnOnce(&mut HashMap<u32, Right>) -> R) -> R { f(NAMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }
fn fresh() -> u32 { static N: AtomicU32 = AtomicU32::new(0x1003); N.fetch_add(0x100, Relaxed) }
fn ring() { *BELL.0.lock().unwrap() += 1; BELL.1.notify_all() }
fn queue() -> Arc<Queue> { Arc::new(Queue { l: Mutex::default(), served: Mutex::new(false), stop: Mutex::new(false) }) }
/// The name under which this program knows a port.
fn known(m: &mut HashMap<u32, Right>, gid: &str) -> u32 { if let Some((n, _)) = m.iter().find(|(_, r)| r.gid == gid && r.set.is_none()) { return *n } let n = fresh(); m.insert(n, Right { gid: gid.into(), ..Default::default() }); n }
fn sweep(m: &mut HashMap<u32, Right>, n: u32) { if m.get(&n).is_some_and(|r| r.q.is_none() && r.send == 0 && r.once == 0 && r.set.is_none()) { m.remove(&n); } }
fn new_gid() -> String { let mut b = [0u8; 8]; crate::c::random(&mut b); format!("{}-{:016x}", std::process::id(), u64::from_le_bytes(b)) }

// ---- messages as they travel
fn pack(n: &Note) -> Vec<u8> { let mut o = vec![]; let s = |o: &mut Vec<u8>, b: &[u8]| { o.extend((b.len() as u32).to_le_bytes()); o.extend(b) }; o.extend(n.pid.to_le_bytes()); o.extend(n.id.to_le_bytes()); o.push(n.complex as u8); match &n.reply { Some((d, g)) => { o.push(*d); s(&mut o, g.as_bytes()) } None => o.push(0) } o.extend((n.parts.len() as u32).to_le_bytes()); for p in &n.parts { match p { Part::Port(d, g) => { o.push(*d); s(&mut o, g.as_bytes()) } Part::Bytes(b) => { o.push(255); s(&mut o, b) } } } s(&mut o, &n.body); o }
fn unpack(b: &[u8]) -> Option<Note> {
    let mut at = 0usize; let mut take = |n: usize| -> Option<&[u8]> { let r = b.get(at..at.checked_add(n)?)?; at += n; Some(r) }; macro_rules! num { () => { u32::from_le_bytes(take(4)?.try_into().ok()?) } } macro_rules! bytes { () => { { let n = num!() as usize; take(n)?.to_vec() } } }
    let (pid, id) = (num!(), num!() as i32); let complex = take(1)?[0] != 0; let d = take(1)?[0]; let reply = if d != 0 { Some((d, String::from_utf8(bytes!()).ok()?)) } else { None }; let n = num!(); if n > 64 { return None } let mut parts = vec![]; for _ in 0..n { let d = take(1)?[0]; let v = bytes!(); parts.push(if d == 255 { Part::Bytes(v) } else { Part::Port(d, String::from_utf8(v).ok()?) }) } let body = bytes!(); Some(Note { pid, id, reply, parts, body, complex })
}
/// Takes a right out of this program's hands and gives it its name for the way. Which kind it becomes there is said too.
fn leave(m: &mut HashMap<u32, Right>, n: u32, how: u8) -> Option<(u8, String)> {
    let r = m.get_mut(&n)?; let gid = r.gid.clone();
    let kind = match how { 16 => { if let Some(q) = r.q.take() { *q.stop.lock().unwrap() = true; sys::nudge(&gid); let left: Vec<Note> = q.l.lock().unwrap().drain(..).collect(); if !left.is_empty() { let g = gid.clone(); std::thread::spawn(move || for x in left { deliver(&g, x); }); } } 16 } 17 => { r.send = r.send.saturating_sub(1); 17 } 18 => { r.once = r.once.saturating_sub(1); 18 } 19 | 20 => 17, 21 => 18, _ => return None };
    // whoever gets a right to send has to find the way here
    if kind != 16 && let Some(q) = &r.q { sys::serve(&gid, q) } sweep(m, n); Some((kind, gid))
}
fn arrive(m: &mut HashMap<u32, Right>, kind: u8, gid: &str, from: u32) -> u32 { let n = known(m, gid); let r = m.get_mut(&n).unwrap(); match kind { 16 => { let q = queue(); r.q = Some(q.clone()); r.from = from; sys::serve(gid, &q) } 18 => r.once += 1, _ => r.send += 1 } n }
fn deliver(gid: &str, n: Note) -> bool { let q = with(|m| m.values().find(|r| r.gid == gid && r.q.is_some()).and_then(|r| r.q.clone())); if let Some(q) = q { q.l.lock().unwrap().push_back(n); ring(); true } else { sys::send(gid, &pack(&n)) } }

const TASK: u32 = 0x103; const BOOT: u32 = 0x707;
unsafe fn rd(p: *const u8, o: usize) -> u32 { unsafe { (p.add(o) as *const u32).read_unaligned() } }
unsafe fn wr(p: *mut u8, o: usize, v: u32) { unsafe { (p.add(o) as *mut u32).write_unaligned(v) } }
unsafe fn send(p: *const u8, size: usize) -> i32 { unsafe {
    let bits = rd(p, 0); let (to, back) = (rd(p, 8), rd(p, 12)); let complex = bits & 0x8000_0000 != 0; let mut at = 24; let mut parts = vec![];
    if complex { let n = rd(p, 24) as usize; at = 28; for _ in 0..n { let kind = *p.add(at + 11); if kind == 0 { let (name, how) = (rd(p, at), *p.add(at + 10)); parts.push(Part::Port(how, String::new())); let g = with(|m| if name == 0 { Some((17, String::new())) } else if name == TASK { Some((17, format!("task-{}", std::process::id()))) } else { leave(m, name, how) }); let Some((k, g)) = g else { return 0x1000_000a }; *parts.last_mut().unwrap() = Part::Port(k, g); at += 12 } else { let (a, n) = ((p.add(at) as *const usize).read_unaligned(), rd(p, at + 12) as usize); let n = if kind == 2 { n * 4 } else { n }; parts.push(Part::Bytes(std::slice::from_raw_parts(a as *const u8, n).to_vec())); at += 16 } } }
    let reply = if back != 0 { with(|m| leave(m, back, (bits >> 8 & 31) as u8)) } else { None };
    let body = std::slice::from_raw_parts(p.add(at), size.saturating_sub(at)).to_vec(); let n = Note { pid: std::process::id(), id: rd(p, 20) as i32, reply, parts, body, complex };
    if to == 0 { return 0x1000_0003 } let Some((_, gid)) = with(|m| leave(m, to, (bits & 31) as u8)) else { return 0x1000_0003 }; if deliver(&gid, n) { 0 } else { 0x1000_0003 }
} }
fn waiting(name: u32) -> Option<(u32, Arc<Queue>)> { with(|m| { let r = m.get(&name)?; let l = if let Some(s) = &r.set { s.clone() } else { vec![name] }; l.into_iter().find_map(|n| { let q = m.get(&n)?.q.clone()?; let some = !q.l.lock().unwrap().is_empty(); some.then_some((n, q)) }) }) }
unsafe fn receive(p: *mut u8, room: usize, name: u32, opt: i32, time: u32) -> i32 { unsafe {
    if !with(|m| m.get(&name).is_some_and(|r| r.q.is_some() || r.set.is_some())) { return 0x1000_4002 }
    let end = (opt & 0x100 != 0).then(|| Instant::now() + Duration::from_millis(time as u64));
    let (at, q) = loop { let g = *BELL.0.lock().unwrap(); if let Some(w) = waiting(name) { break w } let b = BELL.0.lock().unwrap(); if *b != g { continue } let t = match end { Some(e) => { let n = Instant::now(); if n >= e { return 0x1000_4003 } e - n } None => Duration::from_secs(5) }; drop(BELL.1.wait_timeout(b, t).unwrap()) };
    let Some(n) = q.l.lock().unwrap().pop_front() else { return 0x1000_4003 };
    let head = 24 + if n.complex { 4 + n.parts.iter().map(|p| if matches!(p, Part::Port(..)) { 12 } else { 16 }).sum::<usize>() } else { 0 }; let size = head + n.body.len(); let kind = opt as u32 >> 24 & 15; let tail = match kind { 0 => 8, 1 => 12, 2 => 20, _ => 52 };
    if size.next_multiple_of(4) + tail > room { if opt & 4 != 0 { if room >= 24 { wr(p, 4, size as u32) } q.l.lock().unwrap().push_front(n) } return 0x1000_4004 }
    let back = n.reply.as_ref().map_or((0, 0), |(k, g)| (*k as u32, with(|m| arrive(m, *k, g, n.pid))));
    wr(p, 0, back.0 | 17 << 8 | if n.complex { 0x8000_0000 } else { 0 }); wr(p, 4, size as u32); wr(p, 8, back.1); wr(p, 12, at); wr(p, 16, 0); wr(p, 20, n.id as u32);
    let mut o = 24; if n.complex { wr(p, 24, n.parts.len() as u32); o = 28; for x in &n.parts { match x { Part::Port(k, g) => { let id = if g.is_empty() { 0 } else if let Some(t) = g.strip_prefix("task-") { task_name(t.parse().unwrap_or(0)) } else { with(|m| arrive(m, *k, g, n.pid)) }; wr(p, o, id); wr(p, o + 4, 0); wr(p, o + 8, (*k as u32) << 16); o += 12 } Part::Bytes(b) => { let a = if b.is_empty() { 0 } else { crate::mem::take(0, b.len().next_multiple_of(4096), crate::mem::May { read: true, write: true, run: false }).unwrap_or(0) }; if a != 0 { std::ptr::copy_nonoverlapping(b.as_ptr(), a as *mut u8, b.len()) } (p.add(o) as *mut usize).write_unaligned(a); wr(p, o + 8, 1 << 24 | 1 << 8); wr(p, o + 12, b.len() as u32); o += 16 } } } }
    std::ptr::copy_nonoverlapping(n.body.as_ptr(), p.add(o), n.body.len()); let t = size.next_multiple_of(4); wr(p, t, 0); wr(p, t + 4, tail as u32); for i in (8..tail).step_by(4) { wr(p, t + i, 0) } if kind >= 2 { wr(p, t + 12, 501); wr(p, t + 16, 20) } if kind >= 3 { for (i, v) in [501u32, 501, 20, 501, 20, n.pid, 0, 1].iter().enumerate() { wr(p, t + 20 + i * 4, *v) } } 0
} }
extern "sysv64" fn msg(p: *mut u8, opt: i32, n: u32, room: u32, name: u32, time: u32, _: u32) -> i32 { unsafe { if opt & 1 != 0 { let r = send(p, n as usize); if r != 0 { return r } } if opt & 2 != 0 { return receive(p, room as usize, name, opt, time) } 0 } }
extern "sysv64" fn allocate(_: u32, kind: u32, o: *mut u32) -> i32 { let n = fresh(); with(|m| m.insert(n, match kind { 1 => Right { gid: new_gid(), q: Some(queue()), ..Default::default() }, 3 => Right { set: Some(vec![]), ..Default::default() }, _ => Right::default() })); if !o.is_null() { unsafe { *o = n } } 0 }
fn put_right(m: &mut HashMap<u32, Right>, n: u32, how: u32) -> i32 { let Some(r) = m.get_mut(&n) else { return 15 }; match how { 20 | 19 | 17 => r.send += 1, 21 | 18 => r.once += 1, _ => return 18 } 0 }
extern "sysv64" fn insert_right(_: u32, n: u32, _: u32, how: u32) -> i32 { with(|m| put_right(m, n, how)) }
extern "sysv64" fn extract_right(_: u32, n: u32, how: u32, o: *mut u32, k: *mut u32) -> i32 { let r = with(|m| if matches!(how, 17 | 18) { if m.contains_key(&n) { 0 } else { 15 } } else { put_right(m, n, how) }); if r == 0 { unsafe { *o = n; *k = if matches!(how, 18 | 21) { 18 } else { 17 } } } r }
extern "sysv64" fn insert_member(_: u32, n: u32, s: u32) -> i32 { with(|m| match m.get_mut(&s).and_then(|r| r.set.as_mut()) { Some(l) => { if !l.contains(&n) { l.push(n) } 0 } None => 15 }) }
extern "sysv64" fn extract_member(_: u32, n: u32, s: u32) -> i32 { with(|m| match m.get_mut(&s).and_then(|r| r.set.as_mut()) { Some(l) => { l.retain(|x| *x != n); 0 } None => 15 }) }
extern "sysv64" fn mod_refs(_: u32, n: u32, kind: u32, by: i32) -> i32 { let gone = with(|m| { let Some(r) = m.get_mut(&n) else { return None }; let mut q = None; match kind { 0 => r.send = r.send.saturating_add_signed(by), 1 if by < 0 => q = r.q.take().map(|q| (r.gid.clone(), q)), 2 => r.once = r.once.saturating_add_signed(by), 3 if by < 0 => r.set = None, _ => {} } sweep(m, n); Some(q) }); match gone { None => if n == TASK || n == 0 { 0 } else { 15 }, Some(q) => { if let Some((g, q)) = q { *q.stop.lock().unwrap() = true; sys::nudge(&g) } 0 } } }
extern "sysv64" fn deallocate(_: u32, n: u32) -> i32 { with(|m| if let Some(r) = m.get_mut(&n) { if r.send > 0 { r.send -= 1 } else if r.once > 0 { r.once -= 1 } sweep(m, n) }); 0 }
extern "sysv64" fn destroy(_: u32, n: u32) -> i32 { mod_refs(0, n, 1, -1); with(|m| m.remove(&n)); 0 }
/// Asked for: word when nobody can send any more. Here that is when the program that sent it has ended.
extern "sysv64" fn notify(_: u32, n: u32, what: i32, _: u32, to: u32, how: u32, before: *mut u32) -> i32 {
    if !before.is_null() { unsafe { *before = 0 } } let Some((_, gid)) = with(|m| if to == 0 { None } else { leave(m, to, how as u8) }) else { return 0 }; let pid = with(|m| m.get_mut(&n).map(|r| { r.tell = Some((gid.clone(), what)); r.from })).unwrap_or(0);
    if what == 70 && pid != 0 { std::thread::spawn(move || { sys::ended(pid); let mut body = vec![0, 0, 0, 0, 1, 0, 0, 0]; body.extend(1u32.to_le_bytes()); deliver(&gid, Note { pid: 0, id: 70, reply: None, parts: vec![], body, complex: false }); }); } 0
}
extern "sysv64" fn get_attr(_: u32, _: u32, _: i32, _: usize, _: usize) -> i32 { 5 }
fn boot_gid(n: &str) -> String { format!("boot-{}", n.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).take(180).collect::<String>()) }
extern "sysv64" fn check_in(_: u32, n: S, o: *mut u32) -> i32 { let gid = boot_gid(&string(n)); let q = queue(); let id = with(|m| { if m.values().any(|r| r.gid == gid && r.q.is_some()) { return 0 } let id = known(m, &gid); m.get_mut(&id).unwrap().q = Some(q.clone()); id }); if id == 0 { return 1103 } sys::serve(&gid, &q); unsafe { *o = id } 0 }
extern "sysv64" fn look_up(_: u32, n: S, o: *mut u32) -> i32 { let gid = boot_gid(&string(n)); let here = with(|m| m.values().any(|r| r.gid == gid && r.q.is_some())); if !here && !sys::there(&gid) { return 1102 } unsafe { *o = with(|m| { let id = known(m, &gid); m.get_mut(&id).unwrap().send += 1; id }) } 0 }
extern "sysv64" fn words(n: i32) -> S { match n { 0 => c"(os/kern) successful", 1102 => c"Unknown service name", 1103 => c"Service name already exists", 15 => c"(os/kern) invalid name", 18 => c"(os/kern) invalid value", 0x1000_0003 => c"(ipc/send) invalid destination port", 0x1000_4003 => c"(ipc/rcv) timed out", 0x1000_4004 => c"(ipc/rcv) msg too large", _ => c"(os/kern) failure" }.as_ptr() }
/// Takes back what came with a message that nobody wanted.
extern "sysv64" fn undo(p: *mut u8) { unsafe { let r = rd(p, 8); if r != 0 { deallocate(0, r); } if rd(p, 0) & 0x8000_0000 != 0 { let mut at = 28; for _ in 0..rd(p, 24) { if *p.add(at + 11) == 0 { deallocate(0, rd(p, at)); at += 12 } else { at += 16 } } } } }
thread_local! { static MINE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
extern "sysv64" fn reply_port() -> u32 { MINE.with(|m| { if m.get() == 0 { let mut n = 0; allocate(0, 1, &mut n); m.set(n) } m.get() }) }
extern "sysv64" fn reply_gone(_: u32) { let n = MINE.with(|m| m.take()); if n != 0 { mod_refs(0, n, 1, -1); } }
// ---- who would like to hear of a fall: written down and given back
type Hear = (u32, u32, i32, i32); static EARS: Mutex<Vec<(u32, Hear)>> = Mutex::new(vec![]);
fn ears_set(who: u32, h: Hear) { let mut l = EARS.lock().unwrap(); l.retain_mut(|e| { if e.0 == who { e.1.0 &= !h.0 } e.1.0 != 0 }); if h.1 != 0 { if let Some(r) = with(|m| m.get_mut(&h.1).map(|r| r.send += 1)) { let _: () = r; } l.push((who, h)) } }
unsafe fn ears_get(who: u32, mask: u32, a: *mut u32, n: *mut u32, b: *mut u32, c: *mut i32, d: *mut i32) { unsafe { let mut k = 0; for (_, h) in EARS.lock().unwrap().iter().filter(|e| e.0 == who && e.1.0 & mask != 0).take(32) { *a.add(k) = h.0 & mask; *b.add(k) = h.1; *c.add(k) = h.2; *d.add(k) = h.3; k += 1 } *n = k as u32 } }
extern "sysv64" fn ears_put(who: u32, mask: u32, p: u32, b: i32, f: i32) -> i32 { ears_set(who, (mask, p, b, f)); 0 }
extern "sysv64" fn ears_read(who: u32, mask: u32, a: *mut u32, n: *mut u32, b: *mut u32, c: *mut i32, d: *mut i32) -> i32 { unsafe { ears_get(who, mask, a, n, b, c, d) } 0 }
extern "sysv64" fn ears_swap(who: u32, mask: u32, p: u32, bh: i32, f: i32, a: *mut u32, n: *mut u32, b: *mut u32, c: *mut i32, d: *mut i32) -> i32 { unsafe { ears_get(who, mask, a, n, b, c, d) } ears_set(who, (mask, p, bh, f)); 0 }
extern "sysv64" fn host_no() -> i32 { 8 }
static TASKS: Mutex<Vec<(u32, u32)>> = Mutex::new(vec![]);
fn task_name(pid: u32) -> u32 { if pid == std::process::id() { return TASK } let mut l = TASKS.lock().unwrap(); if let Some(t) = l.iter().find(|t| t.1 == pid) { return t.0 } let n = fresh(); l.push((n, pid)); n }
extern "sysv64" fn pid_of(t: u32, o: *mut i32) -> i32 { let p = if t == TASK { std::process::id() } else { match TASKS.lock().unwrap().iter().find(|x| x.0 == t) { Some(x) => x.1, None => { unsafe { *o = -1 } return 5 } } }; unsafe { *o = p as i32 } 0 }
#[unsafe(naked)] unsafe extern "sysv64" fn token_pid() { core::arch::naked_asm!("mov eax, [rsp+28]", "ret") }

// ---- lists of things to wait for
#[repr(C)] #[derive(Clone, Copy, Debug)] struct Ev { id: u64, what: i16, flags: u16, more: u32, data: i64, own: u64 }
struct Want { e: Ev, due: Option<Instant>, hit: bool, off: bool }
static LISTS: Mutex<Vec<Arc<Mutex<Vec<Want>>>>> = Mutex::new(vec![]);
const FIRST: i32 = 4096;
extern "sysv64" fn kqueue() -> i32 { let mut l = LISTS.lock().unwrap(); l.push(Arc::new(Mutex::new(vec![]))); FIRST + l.len() as i32 - 1 }
pub fn is_list(k: i32) -> bool { usize::try_from(k - FIRST).is_ok_and(|i| i < LISTS.lock().unwrap().len()) }
pub fn dup_list(k: i32) -> Option<i32> { let mut l = LISTS.lock().unwrap(); let a = l.get(usize::try_from(k - FIRST).ok()?)?.clone(); l.push(a); Some(FIRST + l.len() as i32 - 1) }
/// Whoever asks to hear only of changes isn't told the same thing over and over. What comes in again between two looks is told after a moment.
fn fresh_news(w: &mut Want, y: bool) -> bool { if w.e.flags & 0x20 == 0 { return y } if !y { w.due = None; return false } let now = Instant::now(); if w.due.is_some_and(|d| now < d) { return false } w.due = Some(now + Duration::from_millis(if w.e.what == -2 { 250 } else { 25 })); true }
/// Closes one of these lists; its number isn't used again.
pub fn close_list(k: i32) -> bool { let l = usize::try_from(k - FIRST).ok().and_then(|i| LISTS.lock().unwrap().get(i).cloned()); l.map(|l| l.lock().unwrap().clear()).is_some() }
fn span(e: &Ev) -> Duration { let n = e.data.max(0) as u64; if e.more & 1 != 0 { Duration::from_secs(n) } else if e.more & 2 != 0 { Duration::from_micros(n) } else if e.more & 4 != 0 { Duration::from_nanos(n) } else { Duration::from_millis(n) } }
/// Whether a file or a socket can be read (1) or written (4).
pub fn can(fd: u64, what: i16) -> bool { let mut p = (fd as i32, what, 0i16); let f: extern "sysv64" fn(*mut (i32, i16, i16), u32, i32) -> i32 = unsafe { std::mem::transmute(crate::find("_poll").unwrap()) }; f(&mut p, 1, 0) > 0 && p.2 != 0 }
extern "sysv64" fn kevent(k: i32, c: *const Ev, n: i32, o: *mut Ev, room: i32, t: *const [i64; 2]) -> i32 {
    let Some(l) = usize::try_from(k - FIRST).ok().and_then(|i| LISTS.lock().unwrap().get(i).cloned()) else { return fail(9) };
    let mut wrong = 0;
    { let mut l = l.lock().unwrap(); for i in 0..n.max(0) as usize { let e = unsafe { *c.add(i) }; let told = e.flags & 0x40 != 0 && wrong < room.max(0) as usize; if matches!(e.what, -1 | -2) && e.flags & 1 != 0 && !(crate::net::is(e.id as i32) || crate::os::is_open(e.id as i32)) { if wrong < room.max(0) as usize { unsafe { *o.add(wrong) = Ev { flags: 0x4000, data: 9, ..e } } wrong += 1; continue } return fail(9) } if told { unsafe { *o.add(wrong) = Ev { flags: 0x4000, data: 0, ..e } } wrong += 1 } let at = l.iter().position(|w| w.e.id == e.id && w.e.what == e.what); if e.flags & 2 != 0 { if let Some(a) = at { l.remove(a); } continue }
        let a = match at { Some(a) => a, None => { l.push(Want { e, due: None, hit: false, off: false }); l.len() - 1 } }; let w = &mut l[a]; if e.what == -10 { if e.more & 0x0100_0000 != 0 { w.hit = true } } else if e.flags & 1 != 0 { w.e = e; if e.what == -7 { w.due = Some(Instant::now() + span(&e)) } } if e.flags & 8 != 0 { w.off = true } if e.flags & 4 != 0 { w.off = false } } } if n > 0 { ring() }
    if wrong > 0 { return wrong as i32 } if room <= 0 { return 0 } let end = if t.is_null() { None } else { let t = unsafe { *t }; Some(Instant::now() + Duration::new(t[0].max(0) as u64, t[1].max(0) as u32)) };
    loop {
        let g = *BELL.0.lock().unwrap(); let mut k = 0; let mut polls = false; let mut soon: Option<Instant> = None;
        { let mut l = l.lock().unwrap(); let mut i = 0; while i < l.len() && k < room as usize { let w = &mut l[i]; if w.off { i += 1; continue } let mut e = w.e; let hit = match e.what { -1 => { polls = true; let y = can(e.id, 1); fresh_news(w, y) } -2 => { polls = true; let y = can(e.id, 4); fresh_news(w, y) } -8 => waiting(e.id as u32).is_some_and(|x| { e.data = x.0 as i64; true }), -7 => { let now = Instant::now(); let d = w.due.unwrap_or(now); if d <= now { w.due = Some(now + span(&w.e)); e.data = 1; true } else { soon = Some(soon.map_or(d, |s| s.min(d))); false } } -10 => std::mem::take(&mut w.hit), _ => false };
            if hit { e.flags &= !(1 | 4); unsafe { *o.add(k) = e } k += 1; if w.e.flags & 0x10 != 0 { l.remove(i); continue } if w.e.flags & 0x80 != 0 { l[i].off = true } } i += 1 } }
        if k > 0 { return k as i32 } let now = Instant::now(); if end.is_some_and(|e| now >= e) { return 0 }
        let mut w = if polls { Duration::from_millis(4) } else { Duration::from_secs(5) }; for d in [end, soon].into_iter().flatten() { w = w.min(d.saturating_duration_since(now)) } let b = BELL.0.lock().unwrap(); if *b == g { drop(BELL.1.wait_timeout(b, w.max(Duration::from_micros(200))).unwrap()) }
    }
}

/// Two ends that are joined.
extern "sysv64" fn pair(_: i32, _: i32, _: i32, o: *mut [i32; 2]) -> i32 { match sys::pair() { Some((a, b)) => { unsafe { *o = [a, b].map(|f| { let f = crate::os::of(f); f.flags.store(2 | crate::os::PAIR, Relaxed); crate::os::add(f, 0) }) } 0 } None => fail(24) } }
pub static BOOTSTRAP: u32 = BOOT;
pub fn all() -> Vec<T> { vec![table! {
    "_mach_msg" => msg, "_mach_msg_overwrite" => msg, "_mach_msg_destroy" => undo, "_mach_port_allocate" => allocate, "_mach_port_insert_right" => insert_right, "_mach_port_extract_right" => extract_right, "_mach_port_insert_member" => insert_member, "_mach_port_extract_member" => extract_member, "_mach_port_mod_refs" => mod_refs, "_mach_port_deallocate" => deallocate, "_mach_port_destroy" => destroy, "_mach_port_request_notification" => notify, "_mach_port_get_attributes" => get_attr,
    "_bootstrap_check_in" => check_in, "_bootstrap_look_up" => look_up, "_bootstrap_strerror" => words, "_mach_error_string" => words, "_mig_get_reply_port" => reply_port, "_mig_dealloc_reply_port" => reply_gone, "_mig_put_reply_port" => reply_gone_not, "_mach_reply_port" => reply_port,
    "_task_set_exception_ports" => ears_put, "_thread_set_exception_ports" => ears_put, "_task_get_exception_ports" => ears_read, "_thread_get_exception_ports" => ears_read, "_task_swap_exception_ports" => ears_swap, "_thread_swap_exception_ports" => ears_swap, "_host_get_exception_ports" => host_no, "_host_set_exception_ports" => host_no, "_host_swap_exception_ports" => host_no,
    "_pid_for_task" => pid_of, "_audit_token_to_pid" => token_pid, "_kqueue" => kqueue, "_socketpair" => pair, "_kevent" => kevent
}] }
extern "sysv64" fn reply_gone_not(_: u32) {}

#[cfg(windows)]
mod sys {
    use super::*;
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Pipes::*, Threading::*}};
    fn name(g: &str) -> Vec<u16> { format!(r"\\.\pipe\ferry-mach-{g}").encode_utf16().chain([0]).collect() }
    /// Listens for messages that come from other programs.
    pub fn serve(g: &str, q: &Arc<Queue>) {
        { let mut s = q.served.lock().unwrap(); if *s { return } *s = true } let n = name(g); let q = q.clone();
        let make = move |n: &[u16], first: bool| unsafe { CreateNamedPipeW(n.as_ptr(), PIPE_ACCESS_INBOUND | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 }, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 255, 65536, 65536, 0, std::ptr::null()) };
        // the last owner may still be letting go of it
        let mut h = make(&n, true); for _ in 0..200 { if h != INVALID_HANDLE_VALUE { break } std::thread::sleep(Duration::from_millis(5)); h = make(&n, true) } if h == INVALID_HANDLE_VALUE { return } let h = h as usize;
        std::thread::spawn(move || unsafe { let mut h = h as HANDLE; loop {
            let ok = ConnectNamedPipe(h, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED; if *q.stop.lock().unwrap() { CloseHandle(h); return }
            let next = make(&n, false); if ok { let mut all = vec![]; let mut b = vec![0u8; 65536]; loop { let mut k = 0; if ReadFile(h, b.as_mut_ptr(), b.len() as u32, &mut k, std::ptr::null_mut()) == 0 || k == 0 { break } all.extend(&b[..k as usize]); if all.len() > 64 << 20 { break } } if let Some(m) = unpack(&all) { q.l.lock().unwrap().push_back(m); ring() } }
            CloseHandle(h); if next == INVALID_HANDLE_VALUE { return } h = next
        } });
    }
    fn open(g: &str) -> Option<HANDLE> { unsafe { let n = name(g); for i in 0..400 { let h = CreateFileW(n.as_ptr(), GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()); if h != INVALID_HANDLE_VALUE { return Some(h) } if GetLastError() != ERROR_PIPE_BUSY && i > 300 { break } std::thread::sleep(Duration::from_millis(5)) } None } }
    pub fn send(g: &str, b: &[u8]) -> bool { unsafe { let Some(h) = open(g) else { return false }; let mut at = 0; while at < b.len() { let mut k = 0; if WriteFile(h, b[at..].as_ptr(), (b.len() - at).min(1 << 20) as u32, &mut k, std::ptr::null_mut()) == 0 { CloseHandle(h); return false } at += k as usize } FlushFileBuffers(h); CloseHandle(h); true } }
    pub fn nudge(g: &str) { unsafe { let n = name(g); let h = CreateFileW(n.as_ptr(), GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()); if h != INVALID_HANDLE_VALUE { CloseHandle(h); } } }
    pub fn pair() -> Option<(std::fs::File, std::fs::File)> { use std::os::windows::io::FromRawHandle; unsafe { let n = name(&format!("pair-{}", new_gid())); let a = CreateNamedPipeW(n.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 65536, 65536, 0, std::ptr::null()); if a == INVALID_HANDLE_VALUE { return None } let b = CreateFileW(n.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()); if b == INVALID_HANDLE_VALUE { CloseHandle(a); return None } ConnectNamedPipe(a, std::ptr::null_mut()); Some((std::fs::File::from_raw_handle(a as *mut _), std::fs::File::from_raw_handle(b as *mut _))) } }
    pub fn there(g: &str) -> bool { unsafe { WaitNamedPipeW(name(g).as_ptr(), 1) != 0 || GetLastError() != ERROR_FILE_NOT_FOUND } }
    pub fn ended(pid: u32) { unsafe { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if !h.is_null() { WaitForSingleObject(h, INFINITE); CloseHandle(h); } } }
}
#[cfg(not(windows))]
mod sys { use super::*; pub fn serve(_: &str, q: &Arc<Queue>) { let _ = (&q.served, unpack); } pub fn send(_: &str, _: &[u8]) -> bool { false } pub fn nudge(_: &str) {} pub fn there(_: &str) -> bool { false } pub fn ended(_: u32) {} pub fn pair() -> Option<(std::fs::File, std::fs::File)> { None } }
