//! What happens when: the main loop, timers, queues, threads.
use crate::base::*;
use crate::c::{S, T, string};
use crate::objc::*;
use crate::{m, msg, os, sync, table};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock, atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}};
use std::time::Duration;

pub type Job = Box<dyn FnOnce()>;
struct Free(Job); unsafe impl Send for Free {}
fn clock() -> f64 { os::ticks() as f64 / 1e9 }

// ---- helpers that take work: they stay around for the next piece
static WORK: Mutex<(VecDeque<Free>, usize, usize)> = Mutex::new((VecDeque::new(), 0, 0));
static MORE: Condvar = Condvar::new();
pub fn work(j: Job) {
    let mut w = WORK.lock().unwrap();
    w.0.push_back(Free(j));
    if w.1 >= w.0.len() || w.2 >= 128 { MORE.notify_one(); return }
    w.2 += 1; drop(w);
    sync::start(1 << 20, Box::new(|| loop {
        let j = { let mut w = WORK.lock().unwrap(); loop { if let Some(j) = w.0.pop_front() { break j } w.1 += 1; let (g, t) = MORE.wait_timeout(w, Duration::from_secs(20)).unwrap(); w = g; w.1 -= 1; if t.timed_out() && w.0.is_empty() { w.2 -= 1; return } } };
        let p = pool_push(); (j.0)(); pool_pop(p)
    }), false);
}

// ---- the main loop
static JOBS: Mutex<VecDeque<Free>> = Mutex::new(VecDeque::new());
static RING: Condvar = Condvar::new();
static POKED: Mutex<bool> = Mutex::new(false);
pub fn wake() { *POKED.lock().unwrap() = true; RING.notify_all(); crate::screen::poke() }
pub fn later(j: Job) { JOBS.lock().unwrap().push_back(Free(j)); wake() }
/// Does it on the main thread and waits until it is done.
pub fn on_main(j: Job) {
    if sync::on_main() { return j() }
    let done = Arc::new((Mutex::new(false), Condvar::new())); let d = done.clone();
    later(Box::new(move || { j(); *d.0.lock().unwrap() = true; d.1.notify_all() }));
    let mut g = done.0.lock().unwrap(); while !*g { g = done.1.wait(g).unwrap() }
}
struct Timer { id: u64, due: f64, every: f64, f: Arc<Mutex<Box<dyn FnMut(u64)>>>, key: (Id, Sel) }
unsafe impl Send for Timer {}
static TIMERS: Mutex<Vec<Timer>> = Mutex::new(vec![]);
/// After `t` seconds, and then every `every` seconds if that isn't zero.
pub fn timer(t: f64, every: f64, f: Box<dyn FnMut(u64)>, key: (Id, Sel)) -> u64 { static N: AtomicU64 = AtomicU64::new(1); let id = N.fetch_add(1, Relaxed); TIMERS.lock().unwrap().push(Timer { id, due: clock() + t.max(0.), every, f: Arc::new(Mutex::new(f)), key }); wake(); id }
pub fn stop_timer(id: u64) { TIMERS.lock().unwrap().retain(|t| t.id != id) }
pub fn cancel(o: Id, s: Sel) { TIMERS.lock().unwrap().retain(|t| !(t.key.0 == o && (s == 0 || t.key.1 == s))) }
struct Look { o: Id, when: u64, f: usize, info: usize } // who wants to know what the loop does
static LOOKS: Mutex<Vec<Look>> = Mutex::new(vec![]);
fn tell(what: u64) { let l: Vec<(Id, usize, usize)> = LOOKS.lock().unwrap().iter().filter(|l| l.when & what != 0).map(|l| (l.o, l.f, l.info)).collect(); for (o, f, i) in l { if f == 0 { call(i, o, what as usize, 0); } else { let f: extern "sysv64" fn(Id, u64, usize) = unsafe { std::mem::transmute(f) }; f(o, what, i) } } }
static SOURCES: Mutex<Vec<(Id, usize, usize, bool)>> = Mutex::new(vec![]);
/// One round. Waits at most so long for something to do; says whether anything was done.
pub fn turn(wait: f64) -> bool {
    let p = pool_push();
    let mut any = false;
    tell(2);
    let n = JOBS.lock().unwrap().len();
    for _ in 0..n { let Some(j) = JOBS.lock().unwrap().pop_front() else { break }; (j.0)(); any = true }
    let due: Vec<(u64, Arc<Mutex<Box<dyn FnMut(u64)>>>)> = { let t0 = clock(); let mut t = TIMERS.lock().unwrap(); let d = t.iter().filter(|t| t.due <= t0).map(|t| (t.id, t.f.clone())).collect(); t.retain_mut(|t| if t.due > t0 { true } else if t.every > 0. { t.due = (t.due + t.every).max(t0); true } else { false }); d };
    for (i, f) in due { if let Ok(mut f) = f.try_lock() { f(i) } any = true }
    tell(4);
    let src: Vec<(usize, usize)> = SOURCES.lock().unwrap().iter_mut().filter(|s| s.3).map(|s| { s.3 = false; (s.1, s.2) }).collect();
    for (f, i) in src { let f: extern "sysv64" fn(usize) = unsafe { std::mem::transmute(f) }; f(i); any = true }
    any |= crate::screen::events();
    crate::screen::draw();
    tell(32);
    if !any {
        let next = TIMERS.lock().unwrap().iter().map(|t| t.due).fold(f64::INFINITY, f64::min) - clock();
        let t = wait.min(next).clamp(0., 3600.);
        if t > 0. && !*POKED.lock().unwrap() && JOBS.lock().unwrap().is_empty() { if crate::screen::waits() { crate::screen::wait(t) } else { let g = POKED.lock().unwrap(); if !*g { let _ = RING.wait_timeout(g, Duration::from_secs_f64(t)); } } }
    }
    *POKED.lock().unwrap() = false;
    tell(64);
    pool_pop(p);
    any
}
static STOP: AtomicBool = AtomicBool::new(false);
fn run() { if !sync::on_main() { loop { std::thread::sleep(Duration::from_secs(3600)) } } STOP.store(false, Relaxed); tell(1); while !STOP.load(Relaxed) { turn(60.); } tell(128) }
fn run_for(t: f64, once: bool) -> bool { if !sync::on_main() { std::thread::sleep(Duration::from_secs_f64(t.clamp(0., 1.))); return false } let end = clock() + t; loop { let any = turn((end - clock()).max(0.)); if any && once || STOP.swap(false, Relaxed) { return true } if clock() >= end { return any } } }

// ---- queues
#[derive(Default)] pub struct Queue { main: bool, wide: bool, name: String, jobs: Mutex<VecDeque<Free>>, busy: Mutex<bool>, free: Condvar, room: Mutex<Vec<(usize, usize)>> }
fn queue(name: &str, wide: bool, main: bool) -> Id { put("OS_dispatch_queue", Queue { main, wide, name: name.into(), ..Default::default() }) }
pub fn main_queue() -> Id { static M: OnceLock<Id> = OnceLock::new(); *M.get_or_init(|| queue("com.apple.main-thread", false, true)) }
thread_local! { static ON: std::cell::RefCell<Vec<Id>> = const { std::cell::RefCell::new(vec![]) }; }
pub fn this_queue() -> Id { ON.with(|o| o.borrow().last().copied()).unwrap_or_else(main_queue) }
fn inside(q: Id, j: Job) { ON.with(|o| o.borrow_mut().push(q)); j(); ON.with(|o| { o.borrow_mut().pop(); }) }
pub fn push_plain(q: Id, a: usize, f: usize) { push(q, plain(a, f)) }
fn push(q: Id, j: Job) {
    let s = own::<Queue>(q);
    if s.main { return later(j) }
    retain(q);
    if s.wide { return work(Box::new(move || { inside(q, j); release(q) })) }
    s.jobs.lock().unwrap().push_back(Free(j));
    let mut b = s.busy.lock().unwrap();
    if *b { release(q); return }
    *b = true; drop(b);
    work(Box::new(move || { drain(q); release(q) }))
}
fn drain(q: Id) { let s = own::<Queue>(q); loop { let j = s.jobs.lock().unwrap().pop_front(); match j { Some(j) => inside(q, j.0), None => { let mut b = s.busy.lock().unwrap(); if s.jobs.lock().unwrap().is_empty() { *b = false; s.free.notify_all(); return } } } } }
fn push_wait(q: Id, j: Job) {
    let s = own::<Queue>(q);
    if s.main { return on_main(j) }
    if s.wide { return inside(q, j) }
    let mut b = s.busy.lock().unwrap();
    while *b { b = s.free.wait(b).unwrap() }
    *b = true; drop(b);
    inside(q, j);
    drain(q)
}
fn plain(a: usize, f: usize) -> Job { Box::new(move || { let f: extern "sysv64" fn(usize) = unsafe { std::mem::transmute(f) }; f(a) }) }
fn kept(b: Id) -> Job { let b = block_copy(b); Box::new(move || { call(b, 0, 0, 0); block_release(b) }) }
fn after(t: u64, q: Id, j: Job) { let d = sync::until(t).map_or(0., |d| d.as_secs_f64()); let mut j = Some(Free(j)); retain(q); if d <= 0. { return push(q, j.take().unwrap().0) } timed(d, Box::new(move || { if let Some(j) = j.take() { push(q, j.0); release(q) } })) }
/// Waits beside the main loop, so that it also works in programs without one.
fn timed(d: f64, mut f: Box<dyn FnMut()>) { work(Box::new(move || { std::thread::sleep(Duration::from_secs_f64(d)); f() })) }
extern "sysv64" fn q_create(n: S, a: usize) -> Id { queue(&string(n), a != 0, false) }
extern "sysv64" fn q_global(_: i64, _: u64) -> Id { static G: OnceLock<Id> = OnceLock::new(); *G.get_or_init(|| queue("com.apple.root.default-qos", true, false)) }
extern "sysv64" fn q_main() -> Id { main_queue() }
extern "sysv64" fn q_async(q: Id, b: Id) { push(q, kept(b)) }
extern "sysv64" fn q_async_f(q: Id, a: usize, f: usize) { push(q, plain(a, f)) }
extern "sysv64" fn q_sync(q: Id, b: Id) { push_wait(q, Box::new(move || { call(b, 0, 0, 0); })) }
extern "sysv64" fn q_sync_f(q: Id, a: usize, f: usize) { push_wait(q, plain(a, f)) }
extern "sysv64" fn q_after(t: u64, q: Id, b: Id) { after(t, q, kept(b)) }
extern "sysv64" fn q_after_f(t: u64, q: Id, a: usize, f: usize) { after(t, q, plain(a, f)) }
extern "sysv64" fn q_apply(n: usize, _: Id, b: Id) { for i in 0..n { call(b, i, 0, 0); } }
extern "sysv64" fn q_apply_f(n: usize, _: Id, a: usize, f: extern "sysv64" fn(usize, usize)) { for i in 0..n { f(a, i) } }
extern "sysv64" fn q_label(q: Id) -> S { let q = if q == 0 { ON.with(|o| o.borrow().last().copied()).unwrap_or_else(main_queue) } else { q }; crate::c::keep(&own::<Queue>(q).name) }
extern "sysv64" fn q_set(q: Id, k: usize, v: usize, _: usize) { let mut r = own::<Queue>(q).room.lock().unwrap(); r.retain(|x| x.0 != k); r.push((k, v)) }
fn find(q: Id, k: usize) -> usize { own::<Queue>(q).room.lock().unwrap().iter().find(|x| x.0 == k).map_or(0, |x| x.1) }
extern "sysv64" fn q_get(k: usize) -> usize { ON.with(|o| o.borrow().iter().rev().map(|q| find(*q, k)).find(|v| *v != 0)).unwrap_or(if sync::on_main() { find(main_queue(), k) } else { 0 }) }
extern "sysv64" fn q_run_main() -> ! { run(); std::process::exit(0) }
extern "sysv64" fn d_release(o: Id) { release(o) }
extern "sysv64" fn d_retain(o: Id) -> Id { retain(o) }
extern "sysv64" fn d_nothing() -> usize { 0 }
extern "sysv64" fn d_once(o: *mut i64, b: Id) { extern "sysv64" fn go(b: usize) { call(b, 0, 0, 0); } sync::dispatch_once_f(o, b, go) }
#[derive(Default)] struct Sem { n: Mutex<i64>, ring: Condvar }
extern "sysv64" fn s_create(n: i64) -> Id { put("OS_dispatch_semaphore", Sem { n: Mutex::new(n), ring: Condvar::new() }) }
extern "sysv64" fn s_signal(s: Id) -> i64 { let s = own::<Sem>(s); *s.n.lock().unwrap() += 1; s.ring.notify_one(); 0 }
fn wait_for(n: &Mutex<i64>, r: &Condvar, t: u64, ok: impl Fn(i64) -> bool) -> Option<()> { let mut g = n.lock().unwrap(); while !ok(*g) { if t == !0 { g = r.wait(g).unwrap() } else { g = r.wait_timeout(g, sync::until(t)?).unwrap().0 } } Some(()) }
extern "sysv64" fn s_wait(s: Id, t: u64) -> i64 { let s = own::<Sem>(s); loop { if wait_for(&s.n, &s.ring, t, |n| n > 0).is_none() { return 49 } let mut n = s.n.lock().unwrap(); if *n > 0 { *n -= 1; return 0 } } }
#[derive(Default)] struct Group { n: Mutex<i64>, ring: Condvar, then: Mutex<Vec<(Id, Free)>> }
extern "sysv64" fn g_create() -> Id { new("OS_dispatch_group") }
extern "sysv64" fn g_enter(g: Id) { retain(g); *own::<Group>(g).n.lock().unwrap() += 1 }
extern "sysv64" fn g_leave(g: Id) { let s = own::<Group>(g); let z = { let mut n = s.n.lock().unwrap(); *n -= 1; *n == 0 }; if z { s.ring.notify_all(); for (q, j) in std::mem::take(&mut *s.then.lock().unwrap()) { push(q, j.0) } } release(g) }
extern "sysv64" fn g_wait(g: Id, t: u64) -> i64 { let s = own::<Group>(g); if wait_for(&s.n, &s.ring, t, |n| n <= 0).is_some() { 0 } else { 49 } }
fn g_then(g: Id, q: Id, j: Job) { let s = own::<Group>(g); let n = s.n.lock().unwrap(); if *n == 0 { drop(n); push(q, j) } else { s.then.lock().unwrap().push((q, Free(j))) } }
extern "sysv64" fn g_notify(g: Id, q: Id, b: Id) { g_then(g, q, kept(b)) }
extern "sysv64" fn g_notify_f(g: Id, q: Id, a: usize, f: usize) { g_then(g, q, plain(a, f)) }
fn g_do(g: Id, q: Id, j: Job) { g_enter(g); push(q, Box::new(move || { j(); g_leave(g) })) }
extern "sysv64" fn g_async(g: Id, q: Id, b: Id) { g_do(g, q, kept(b)) }
extern "sysv64" fn g_async_f(g: Id, q: Id, a: usize, f: usize) { g_do(g, q, plain(a, f)) }
/// A source that fires by the clock. Others are there, but never fire.
#[derive(Default)] struct Src { q: Id, on: AtomicBool, gen_: AtomicUsize, start: u64, every: u64, f: Id, plain: usize, ctx: usize, dead: AtomicBool, kind: usize, sum: std::sync::atomic::AtomicU64, hand: usize }
extern "sysv64" fn src_create(t: usize, hand: usize, _: usize, q: Id) -> Id { let q = if q == 0 { q_global(0, 0) } else { q }; put("OS_dispatch_source", Src { q: retain(q), kind: t, every: !0, hand, ..Default::default() }) }
extern "sysv64" fn src_timer(s: Id, start: u64, every: u64, _: u64) { let x = own::<Src>(s); x.start = start; x.every = every; if x.on.load(Relaxed) { src_go(s) } }
/// A block that can be called off before its turn, waited for, and followed by another.
#[repr(C)] struct Work { isa: usize, flags: std::sync::atomic::AtomicU32, r: u32, f: usize, d: usize, inner: Id, off: AtomicBool, end: *const (Mutex<(bool, Vec<(Id, Id)>)>, std::sync::Condvar) }
static WORK_D: std::sync::OnceLock<[usize; 4]> = std::sync::OnceLock::new();
fn wk<'a>(b: Id) -> Option<&'a Work> { let w = unsafe { &*(b as *const Work) }; (b != 0 && w.f == w_run as *const () as usize).then_some(w) }
extern "sysv64" fn w_run(b: Id) { let w = wk(b).unwrap(); if !w.off.load(Relaxed) { call(w.inner, 0, 0, 0); } let e = unsafe { &*w.end }; let l = { let mut g = e.0.lock().unwrap(); g.0 = true; std::mem::take(&mut g.1) }; e.1.notify_all(); for (q, b) in l { push(q, Box::new(move || { call(b, 0, 0, 0); crate::objc::block_release(b) })) } }
extern "sysv64" fn w_keep(_: usize, _: usize) {} extern "sysv64" fn w_end(b: Id) { let w = wk(b).unwrap(); crate::objc::block_release(w.inner); unsafe { drop(Box::from_raw(w.end as *mut (Mutex<(bool, Vec<(Id, Id)>)>, std::sync::Condvar))) } }
extern "sysv64" fn w_new(_: u64, b: Id) -> Id { let d = WORK_D.get_or_init(|| [0, std::mem::size_of::<Work>(), w_keep as *const () as usize, w_end as *const () as usize]); let p = crate::c::alloc(std::mem::size_of::<Work>(), 16, true) as *mut Work; unsafe { p.write(Work { isa: crate::objc::BLOCKS[2].as_ptr() as usize, flags: std::sync::atomic::AtomicU32::new(1 << 24 | 1 << 25 | 2), r: 0, f: w_run as *const () as usize, d: d.as_ptr() as usize, inner: block_copy(b), off: false.into(), end: Box::into_raw(Box::default()) }) } p as Id }
extern "sysv64" fn w_new_q(f: u64, _: u32, _: i32, b: Id) -> Id { w_new(f, b) } extern "sysv64" fn w_off(b: Id) { if let Some(w) = wk(b) { w.off.store(true, Relaxed) } } extern "sysv64" fn w_is_off(b: Id) -> i64 { wk(b).is_some_and(|w| w.off.load(Relaxed)) as i64 }
extern "sysv64" fn w_wait(b: Id, t: u64) -> i64 { let Some(w) = wk(b) else { return 0 }; let e = unsafe { &*w.end }; let mut g = e.0.lock().unwrap(); while !g.0 { match sync::until(t) { Some(d) if t != !0 => { let (h, o) = e.1.wait_timeout(g, d).unwrap(); g = h; if o.timed_out() && !g.0 { return 49 } } Some(_) => g = e.1.wait(g).unwrap(), None => return if t == !0 { g = e.1.wait(g).unwrap(); continue } else { 49 } } } 0 }
extern "sysv64" fn w_then(b: Id, q: Id, n: Id) { let Some(w) = wk(b) else { return }; let n = block_copy(n); let e = unsafe { &*w.end }; let mut g = e.0.lock().unwrap(); if g.0 { drop(g); push(q, Box::new(move || { call(n, 0, 0, 0); crate::objc::block_release(n) })) } else { g.1.push((q, n)) } }
/// Sources that a program feeds itself: what came together until the block runs is handed over in one.
pub static ADD: [usize; 1] = [0]; pub static TIMER: [usize; 1] = [0]; pub static READ: [usize; 1] = [0]; pub static WRITE: [usize; 1] = [0]; pub static OR: [usize; 1] = [0]; pub static SWAP: [usize; 1] = [0];
fn fed(k: usize) -> bool { k != 0 && [&ADD, &OR, &SWAP].iter().any(|a| a.as_ptr() as usize == k) }
extern "sysv64" fn d_same(a: usize) -> usize { a } extern "sysv64" fn d_qos(_: Id, p: *mut i32) -> u32 { if !p.is_null() { unsafe { *p = 0 } } 0x15 }
extern "sysv64" fn src_merge(s: Id, v: u64) { let x = own::<Src>(s); if v == 0 && x.kind != SWAP.as_ptr() as usize || x.dead.load(Relaxed) { return } let was = if x.kind == OR.as_ptr() as usize { x.sum.fetch_or(v, Relaxed) } else if x.kind == SWAP.as_ptr() as usize { x.sum.swap(v, Relaxed) } else { x.sum.fetch_add(v, Relaxed) }; if was == 0 && x.on.load(Relaxed) { src_feed(s) } }
fn src_feed(s: Id) { retain(s); push(own::<Src>(s).q, Box::new(move || { let x = own::<Src>(s); let v = x.sum.swap(0, Relaxed); if v != 0 && !x.dead.load(Relaxed) { NOW.with(|n| n.set(v)); if x.f != 0 { call(x.f, 0, 0, 0); } else if x.plain != 0 { plain(x.ctx, x.plain)() } } release(s) })) }
thread_local! { static NOW: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
extern "sysv64" fn src_data(_: Id) -> u64 { NOW.with(|n| n.get()) }
/// Tells each time that there is something to read, or room to write; the next time only after it was taken care of.
fn src_watch(s: Id, g: usize) { retain(s); work(Box::new(move || { let x = own::<Src>(s); let want = if x.kind == READ.as_ptr() as usize { 1 } else { 4 }; while x.on.load(Relaxed) && !x.dead.load(Relaxed) && x.gen_.load(Relaxed) == g {
    if crate::os::ready_any(x.hand as i32, want, 100) == 0 { continue } let (done, wait) = std::sync::mpsc::channel::<()>(); retain(s);
    push(x.q, Box::new(move || { let x = own::<Src>(s); if !x.dead.load(Relaxed) { NOW.with(|n| n.set(1)); if x.f != 0 { call(x.f, 0, 0, 0); } else if x.plain != 0 { plain(x.ctx, x.plain)() } } release(s); let _ = done.send(()); })); let _ = wait.recv();
} release(s) })) }
extern "sysv64" fn src_hand(s: Id) -> usize { own::<Src>(s).hand }
fn src_go(s: Id) {
    let x = own::<Src>(s); if fed(x.kind) { if x.sum.load(Relaxed) != 0 { src_feed(s) } return } let g = x.gen_.fetch_add(1, Relaxed) + 1;
    if x.kind == READ.as_ptr() as usize || x.kind == WRITE.as_ptr() as usize { return src_watch(s, g) } if x.kind != TIMER.as_ptr() as usize { return } // signals, files and memory that runs short: nothing to tell
    if x.start == !0 { return }
    retain(s);
    work(Box::new(move || {
        let x = own::<Src>(s);
        let live = || x.on.load(Relaxed) && !x.dead.load(Relaxed) && x.gen_.load(Relaxed) == g;
        if let Some(d) = sync::until(x.start) { std::thread::sleep(d) }
        let mut next = std::time::Instant::now();
        while live() {
            retain(s);
            push(x.q, Box::new(move || { let x = own::<Src>(s); if !x.dead.load(Relaxed) { if x.f != 0 { call(x.f, 0, 0, 0); } else if x.plain != 0 { plain(x.ctx, x.plain)() } } release(s) }));
            if x.every == !0 || x.every > 1 << 62 { break }
            next = (next + Duration::from_nanos(x.every.max(1_000_000))).max(std::time::Instant::now());
            std::thread::sleep(next - std::time::Instant::now());
        }
        release(s)
    }))
}
extern "sysv64" fn src_handler(s: Id, b: Id) { own::<Src>(s).f = block_copy(b) }
extern "sysv64" fn src_handler_f(s: Id, f: usize) { own::<Src>(s).plain = f }
extern "sysv64" fn src_cancel(s: Id) { own::<Src>(s).dead.store(true, Relaxed) }
extern "sysv64" fn src_cancelled(s: Id) -> i64 { own::<Src>(s).dead.load(Relaxed) as i64 }
extern "sysv64" fn d_resume(s: Id) { if is(s, "OS_dispatch_source") && !own::<Src>(s).on.swap(true, Relaxed) { src_go(s) } }
extern "sysv64" fn d_suspend(s: Id) { if is(s, "OS_dispatch_source") { own::<Src>(s).on.store(false, Relaxed) } }
extern "sysv64" fn d_ctx(s: Id, c: usize) { if is(s, "OS_dispatch_source") { own::<Src>(s).ctx = c } }

// ---- the loop as functions
#[repr(C)] struct Ctx { v: isize, info: usize, more: [usize; 7], go: usize }
extern "sysv64" fn l_main() -> Id { the("NSRunLoop") }
extern "sysv64" fn l_run() { run() }
extern "sysv64" fn l_run_in(_: Id, t: f64, once: bool) -> i32 { if run_for(t, once) { 4 } else { 3 } }
extern "sysv64" fn l_stop(_: Id) { STOP.store(true, Relaxed); wake() }
extern "sysv64" fn l_wake(_: Id) { wake() }
extern "sysv64" fn l_block(_: Id, _: Id, b: Id) { later(kept(b)) }
extern "sysv64" fn o_create(_: usize, w: u64, _: bool, _: isize, f: usize, c: *const Ctx) -> Id { put("__NSCFObserver", (w, f, if c.is_null() { 0 } else { unsafe { (*c).info } })) }
extern "sysv64" fn o_block(_: usize, w: u64, _: bool, _: isize, b: Id) -> Id { put("__NSCFObserver", (w, 0usize, block_copy(b))) }
extern "sysv64" fn o_add(_: Id, o: Id, _: Id) { if o == 0 { return } let (when, f, info) = *own::<(u64, usize, usize)>(o); let mut l = LOOKS.lock().unwrap(); if !l.iter().any(|x| x.o == o) { l.push(Look { o: retain(o), when, f, info }) } }
extern "sysv64" fn o_remove(_: Id, o: Id, _: Id) { LOOKS.lock().unwrap().retain(|l| l.o != o) }
extern "sysv64" fn c_create(_: usize, _: isize, c: *const Ctx) -> Id { unsafe { put("__NSCFSource", ((*c).go, (*c).info)) } }
extern "sysv64" fn c_add(_: Id, s: Id, _: Id) { if s == 0 { return } let (f, i) = *own::<(usize, usize)>(s); let mut l = SOURCES.lock().unwrap(); if f != 0 && !l.iter().any(|x| x.0 == s) { l.push((s, f, i, false)) } }
extern "sysv64" fn c_remove(_: Id, s: Id, _: Id) { if s == 0 { return } SOURCES.lock().unwrap().retain(|x| x.0 != s) }
extern "sysv64" fn c_signal(s: Id) { if s == 0 { return } for x in SOURCES.lock().unwrap().iter_mut() { if x.0 == s { x.3 = true } } wake() }
#[derive(Default)] struct Tick { id: u64, every: f64, due: f64, target: Id, sel: Sel, block: Id, info: Id, f: usize, ctx: usize, off: bool }
extern "sysv64" fn t_create(_: usize, due: f64, every: f64, _: u64, _: isize, f: usize, c: *const Ctx) -> Id { put("NSTimer", Tick { due, every, f, ctx: if c.is_null() { 0 } else { unsafe { (*c).info } }, ..Default::default() }) }
fn t_start(o: Id) { if o == 0 { return } let t = own::<Tick>(o); if t.id != 0 || t.off { return } retain(o); t.id = timer(t.due - now(), t.every, Box::new(move |_| t_fire(o)), (o, 0)) }
fn t_fire(o: Id) { let t = own::<Tick>(o); if t.off { return } if t.f != 0 { let f: extern "sysv64" fn(Id, usize) = unsafe { std::mem::transmute(t.f) }; f(o, t.ctx) } else if t.block != 0 { call(t.block, o, 0, 0); } else { perform(t.target, t.sel, o, 0); } if t.every <= 0. { t.off = true } }
extern "sysv64" fn t_add(_: Id, o: Id, _: Id) { if o == 0 { return } t_start(o) }
extern "sysv64" fn t_next(o: Id, d: f64) { let t = own::<Tick>(o); t.due = d; if t.id != 0 { stop_timer(t.id); t.id = 0; t_start(o) } wake() }
extern "sysv64" fn t_end(o: Id) { let t = own::<Tick>(o); t.off = true; if t.id != 0 { stop_timer(t.id) } }
extern "sysv64" fn t_block(_: usize, due: f64, every: f64, _: u64, _: isize, b: Id) -> Id { put("NSTimer", Tick { due, every, block: block_copy(b), ..Default::default() }) }
extern "sysv64" fn t_every(o: Id) -> f64 { own::<Tick>(o).every } extern "sysv64" fn t_due(o: Id) -> f64 { own::<Tick>(o).due } extern "sysv64" fn t_valid(o: Id) -> bool { !own::<Tick>(o).off }
fn tick(t: Tick, go: bool) -> Id { let o = autorelease(put("NSTimer", t)); if go { t_start(o) } o }

pub fn begin() {
    class("OS_dispatch_object", "NSObject", &[], &[]); class("OS_dispatch_queue_attr", "OS_dispatch_object", &[], &[]); class_with::<Queue>("OS_dispatch_queue", "OS_dispatch_object", &[], &[]); class_with::<Sem>("OS_dispatch_semaphore", "OS_dispatch_object", &[], &[]); class_with::<Group>("OS_dispatch_group", "OS_dispatch_object", &[], &[]); class_with::<Src>("OS_dispatch_source", "OS_dispatch_object", &[], &[]);
    class_with::<(u64, usize, usize)>("__NSCFObserver", "NSObject", &[], &[]); class_with::<(usize, usize)>("__NSCFSource", "NSObject", &[], &[]);
    class_with::<Tick>("NSTimer", "NSObject", &[
        m!("initWithFireDate:interval:target:selector:userInfo:repeats:", |s, d: Id, t: f64, o: Id, q: Sel, i: Id, r: bool| -> Id { *own::<Tick>(s) = Tick { due: *own::<f64>(d), every: if r { t.max(0.0001) } else { 0. }, target: retain(o), sel: q, info: retain(i), ..Default::default() }; s }), m!("initWithFireDate:interval:repeats:block:", |s, d: Id, t: f64, r: bool, b: Id| -> Id { *own::<Tick>(s) = Tick { due: *own::<f64>(d), every: if r { t.max(0.0001) } else { 0. }, block: block_copy(b), ..Default::default() }; s }),
        m!("invalidate", |s| -> () { t_end(s) }), m!("fire", |s| -> () { t_fire(s) }), m!("isValid", |s| -> bool { !own::<Tick>(s).off }), m!("userInfo", |s| -> Id { own::<Tick>(s).info }), m!("timeInterval", |s| -> f64 { own::<Tick>(s).every }), m!("setFireDate:", |s, d: Id| -> () { t_next(s, *own::<f64>(d)) }), m!("fireDate", |s| -> Id { crate::system::date(own::<Tick>(s).due) }), m!("setTolerance:", |s, t: f64| -> () {}), m!("tolerance", |s| -> f64 { 0. }),
    ], &[
        m!("scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:", |c, t: f64, o: Id, q: Sel, i: Id, r: bool| -> Id { tick(Tick { due: now() + t, every: if r { t.max(0.0001) } else { 0. }, target: retain(o), sel: q, info: retain(i), ..Default::default() }, true) }), m!("timerWithTimeInterval:target:selector:userInfo:repeats:", |c, t: f64, o: Id, q: Sel, i: Id, r: bool| -> Id { tick(Tick { due: now() + t, every: if r { t.max(0.0001) } else { 0. }, target: retain(o), sel: q, info: retain(i), ..Default::default() }, false) }),
        m!("scheduledTimerWithTimeInterval:repeats:block:", |c, t: f64, r: bool, b: Id| -> Id { tick(Tick { due: now() + t, every: if r { t.max(0.0001) } else { 0. }, block: block_copy(b), ..Default::default() }, true) }), m!("timerWithTimeInterval:repeats:block:", |c, t: f64, r: bool, b: Id| -> Id { tick(Tick { due: now() + t, every: if r { t.max(0.0001) } else { 0. }, block: block_copy(b), ..Default::default() }, false) }),
    ]);
    class("NSRunLoop", "NSObject", &[m!("run", |s| -> () { run() }), m!("runUntilDate:", |s, d: Id| -> () { run_for(*own::<f64>(d) - now(), false); }), m!("runMode:beforeDate:", |s, m: Id, d: Id| -> bool { run_for(*own::<f64>(d) - now(), true); true }), m!("addTimer:forMode:", |s, t: Id, m: Id| -> () { t_start(t) }), m!("addPort:forMode:", |s, t: Id, m: Id| -> () {}), m!("currentMode", |s| -> Id { ns("kCFRunLoopDefaultMode") }), m!("getCFRunLoop", |s| -> Id { s }), m!("performBlock:", |s, b: Id| -> () { later(kept(b)) }), m!("performSelector:target:argument:order:modes:", |s, q: Sel, t: Id, a: Id, o: usize, m: Id| -> () { retain(t); retain(a); later(Box::new(move || { perform(t, q, a, 0); release(a); release(t); })) })], &[m!("currentRunLoop", |c| -> Id { single(c) }), m!("mainRunLoop", |c| -> Id { single(c) })]);
    type Th = (Id, Sel, Id, Id, AtomicBool, AtomicBool);
    class_with::<Th>("NSThread", "NSObject", &[
        m!("initWithTarget:selector:object:", |s, t: Id, q: Sel, a: Id| -> Id { let x = own::<Th>(s); x.0 = retain(t); x.1 = q; x.2 = retain(a); s }), m!("initWithBlock:", |s, b: Id| -> Id { own::<Th>(s).3 = block_copy(b); s }), m!("main", |s| -> () { let x = own::<Th>(s); if x.3 != 0 { call(x.3, 0, 0, 0); } else { perform(x.0, x.1, x.2, 0); } }), m!("start", |s| -> () { retain(s); sync::start(4 << 20, Box::new(move || { ME.with(|m| m.set(s)); let p = pool_push(); msg![(); s, "main"]; own::<Th>(s).5.store(true, Relaxed); pool_pop(p); sync::clean(); release(s) }), false); }), m!("cancel", |s| -> () { own::<Th>(s).4.store(true, Relaxed) }), m!("isCancelled", |s| -> bool { own::<Th>(s).4.load(Relaxed) }), m!("isFinished", |s| -> bool { own::<Th>(s).5.load(Relaxed) }), m!("isMainThread", |s| -> bool { s == the("NSThread") }), m!("setName:", |s, n: Id| -> () {}), m!("setThreadPriority:", |s, n: f64| -> () {}), m!("setQualityOfService:", |s, n: i64| -> () {}), m!("setStackSize:", |s, n: usize| -> () {}), m!("threadDictionary", |s| -> Id { let k = s + 1; let d = get_assoc(s, k); if d != 0 { d } else { let d = new("NSMutableDictionary"); set_assoc(s, k, d, 1); d } }),
    ], &[m!("currentThread", |c| -> Id { if sync::on_main() { return the("NSThread") } ME.with(|m| { if m.get() == 0 { m.set(new("NSThread")) } m.get() }) }), m!("mainThread", |c| -> Id { the("NSThread") }), m!("isMainThread", |c| -> bool { sync::on_main() }), m!("isMultiThreaded", |c| -> bool { true }), m!("sleepForTimeInterval:", |c, t: f64| -> () { std::thread::sleep(Duration::from_secs_f64(t.max(0.))) }), m!("sleepUntilDate:", |c, d: Id| -> () { std::thread::sleep(Duration::from_secs_f64((*own::<f64>(d) - now()).max(0.))) }), m!("detachNewThreadSelector:toTarget:withObject:", |c, q: Sel, t: Id, a: Id| -> () { let o = new("NSThread"); msg![Id; o, "initWithTarget:selector:object:", t => Id, q => Sel, a => Id]; msg![(); o, "start"] }), m!("detachNewThreadWithBlock:", |c, b: Id| -> () { let o = new("NSThread"); msg![Id; o, "initWithBlock:", b => Id]; msg![(); o, "start"] }), m!("callStackSymbols", |c| -> Id { list(vec![]) })]);
    type Op = (Vec<Id>, Id, AtomicUsize, AtomicBool, Three);
    class_with::<Op>("NSOperation", "NSObject", &[m!("main", |s| -> () { let o = own::<Op>(s); for b in o.0.clone() { call(b, 0, 0, 0); } if o.4.0 != 0 { perform(o.4.0, o.4.1, o.4.2, 0); } }), m!("start", |s| -> () { let o = own::<Op>(s); if o.3.load(Relaxed) { o.2.store(2, Relaxed); return } o.2.store(1, Relaxed); msg![(); s, "main"]; o.2.store(2, Relaxed); if o.1 != 0 { call(o.1, 0, 0, 0); } }), m!("addExecutionBlock:", |s, b: Id| -> () { own::<Op>(s).0.push(block_copy(b)) }), m!("setCompletionBlock:", |s, b: Id| -> () { own::<Op>(s).1 = block_copy(b) }), m!("cancel", |s| -> () { own::<Op>(s).3.store(true, Relaxed) }), m!("isCancelled", |s| -> bool { own::<Op>(s).3.load(Relaxed) }), m!("isExecuting", |s| -> bool { own::<Op>(s).2.load(Relaxed) == 1 }), m!("isFinished", |s| -> bool { own::<Op>(s).2.load(Relaxed) == 2 }), m!("isReady", |s| -> bool { true }), m!("waitUntilFinished", |s| -> () { while own::<Op>(s).2.load(Relaxed) != 2 { std::thread::sleep(Duration::from_millis(1)) } }), m!("addDependency:", |s, o: Id| -> () {}), m!("setQueuePriority:", |s, o: i64| -> () {}), m!("setQualityOfService:", |s, o: i64| -> () {}), m!("initWithTarget:selector:object:", |s, t: Id, q: Sel, a: Id| -> Id { own::<Op>(s).4 = (retain(t), q, retain(a)); s })], &[]);
    class("NSBlockOperation", "NSOperation", &[], &[m!("blockOperationWithBlock:", |c, b: Id| -> Id { let o = create(c, 0); own::<Op>(o).0.push(block_copy(b)); autorelease(o) })]); class("NSInvocationOperation", "NSOperation", &[], &[]);
    fn go(s: Id, j: Job) { let (q, g) = *own::<(Id, Id)>(s); if q == 0 { *own::<(Id, Id)>(s) = (queue("NSOperationQueue", true, false), g_create()); return go(s, j) } g_do(g, q, j) }
    class_with::<(Id, Id)>("NSOperationQueue", "NSObject", &[m!("addOperation:", |s, o: Id| -> () { retain(o); go(s, Box::new(move || { msg![(); o, "start"]; release(o) })) }), m!("addOperationWithBlock:", |s, b: Id| -> () { go(s, kept(b)) }), m!("addOperations:waitUntilFinished:", |s, a: Id, w: bool| -> () { for o in items(a) { msg![(); s, "addOperation:", o => Id] } if w { msg![(); s, "waitUntilAllOperationsAreFinished"] } }), m!("waitUntilAllOperationsAreFinished", |s| -> () { let g = own::<(Id, Id)>(s).1; if g != 0 { g_wait(g, !0); } }), m!("setMaxConcurrentOperationCount:", |s, n: i64| -> () { if n == 1 && own::<(Id, Id)>(s).0 == 0 { *own::<(Id, Id)>(s) = (queue("NSOperationQueue", false, false), g_create()) } }), m!("setUnderlyingQueue:", |s, q: Id| -> () { *own::<(Id, Id)>(s) = (retain(q), g_create()) }), m!("cancelAllOperations", |s| -> () {}), m!("setName:", |s, n: Id| -> () {}), m!("setSuspended:", |s, n: bool| -> () {}), m!("setQualityOfService:", |s, n: i64| -> () {})], &[m!("mainQueue", |c| -> Id { static M: OnceLock<Id> = OnceLock::new(); *M.get_or_init(|| { let o = new("NSOperationQueue"); *own::<(Id, Id)>(o) = (main_queue(), g_create()); o }) }), m!("currentQueue", |c| -> Id { msg![Id; c, "mainQueue"] })]);
}
thread_local! { static ME: std::cell::Cell<Id> = const { std::cell::Cell::new(0) }; }
pub fn all() -> Vec<T> { vec![table! {
    "_dispatch_queue_create" => q_create, "_dispatch_queue_create_with_target" => q_create, "_dispatch_queue_create_with_target$V2" => q_create, "_dispatch_get_global_queue" => q_global, "_dispatch_get_main_queue" => q_main, "_dispatch_async" => q_async, "_dispatch_async_f" => q_async_f, "_dispatch_sync" => q_sync, "_dispatch_sync_f" => q_sync_f, "_dispatch_async_and_wait" => q_sync, "_dispatch_barrier_async" => q_async, "_dispatch_barrier_sync" => q_sync, "_dispatch_after" => q_after, "_dispatch_after_f" => q_after_f, "_dispatch_apply" => q_apply, "_dispatch_apply_f" => q_apply_f, "_dispatch_queue_get_label" => q_label, "_dispatch_queue_set_specific" => q_set, "_dispatch_get_specific" => q_get, "_dispatch_main" => q_run_main, "_dispatch_release" => d_release, "_dispatch_retain" => d_retain, "_dispatch_once" => d_once, "_dispatch_set_target_queue" => d_nothing, "_dispatch_queue_attr_make_with_qos_class" => d_same, "_dispatch_assert_queue" => d_nothing, "_dispatch_assert_queue$V2" => d_nothing,
    "_dispatch_semaphore_create" => s_create, "_dispatch_semaphore_signal" => s_signal, "_dispatch_semaphore_wait" => s_wait, "_dispatch_group_create" => g_create, "_dispatch_group_enter" => g_enter, "_dispatch_group_leave" => g_leave, "_dispatch_group_wait" => g_wait, "_dispatch_group_notify" => g_notify, "_dispatch_group_notify_f" => g_notify_f, "_dispatch_group_async" => g_async, "_dispatch_group_async_f" => g_async_f,
    "_dispatch_source_create" => src_create, "_dispatch_source_get_handle" => src_hand, "_dispatch_source_merge_data" => src_merge, "_dispatch_block_create" => w_new, "_dispatch_block_create_with_qos_class" => w_new_q, "_dispatch_block_cancel" => w_off, "_dispatch_block_testcancel" => w_is_off, "_dispatch_block_wait" => w_wait, "_dispatch_block_notify" => w_then, "_dispatch_assert_queue_barrier" => d_nothing, "_dispatch_assert_queue_not" => d_nothing, "_dispatch_assert_queue_not$V2" => d_nothing, "_dispatch_queue_attr_make_initially_inactive" => d_same, "_dispatch_queue_attr_make_with_autorelease_frequency" => d_same, "_dispatch_queue_get_qos_class" => d_qos, "_dispatch_source_get_data" => src_data, "_dispatch_source_set_timer" => src_timer, "_dispatch_source_set_event_handler" => src_handler, "_dispatch_source_set_event_handler_f" => src_handler_f, "_dispatch_source_set_cancel_handler" => d_nothing, "_dispatch_source_cancel" => src_cancel, "_dispatch_source_testcancel" => src_cancelled, "_dispatch_source_get_data" => d_nothing, "_dispatch_resume" => d_resume, "_dispatch_activate" => d_resume, "_dispatch_suspend" => d_suspend, "_dispatch_set_context" => d_ctx,
    "_CFRunLoopGetMain" => l_main, "_CFRunLoopGetCurrent" => l_main, "_CFRunLoopRun" => l_run, "_CFRunLoopRunInMode" => l_run_in, "_CFRunLoopStop" => l_stop, "_CFRunLoopWakeUp" => l_wake, "_CFRunLoopPerformBlock" => l_block, "_CFRunLoopObserverCreate" => o_create, "_CFRunLoopObserverCreateWithHandler" => o_block, "_CFRunLoopAddObserver" => o_add, "_CFRunLoopRemoveObserver" => o_remove, "_CFRunLoopSourceCreate" => c_create, "_CFRunLoopAddSource" => c_add, "_CFRunLoopRemoveSource" => c_remove, "_CFRunLoopSourceSignal" => c_signal, "_CFRunLoopSourceInvalidate" => d_nothing, "_CFRunLoopTimerCreate" => t_create, "_CFRunLoopTimerCreateWithHandler" => t_block, "_CFRunLoopTimerGetInterval" => t_every, "_CFRunLoopTimerGetNextFireDate" => t_due, "_CFRunLoopTimerIsValid" => t_valid, "_CFRunLoopTimerSetTolerance" => d_nothing, "_CFRunLoopAddTimer" => t_add, "_CFRunLoopRemoveTimer" => c_remove, "_CFRunLoopTimerSetNextFireDate" => t_next, "_CFRunLoopTimerInvalidate" => t_end,
}] }
