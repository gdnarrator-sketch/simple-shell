//! Threads, locks and what each thread has for itself. Locks live in the room the program gives them.
use crate::c::{P, S, T, fail, string};
use crate::{os, table};
use std::cell::RefCell;
use std::sync::{Arc, Condvar, Mutex, atomic::{AtomicU32, AtomicUsize, Ordering::*}};
use std::time::{Duration, Instant};

// ---- to sleep until a number changes
#[cfg(windows)]
mod sys {
    use super::*;
    #[link(name = "api-ms-win-core-synch-l1-2-0", kind = "raw-dylib")]
    unsafe extern "system" { fn WaitOnAddress(a: *const AtomicU32, c: *const u32, n: usize, t: u32) -> i32; fn WakeByAddressSingle(a: *const AtomicU32); fn WakeByAddressAll(a: *const AtomicU32); }
    pub fn wait(a: &AtomicU32, v: u32, t: Option<Duration>) { unsafe { WaitOnAddress(a, &v, 4, t.map_or(u32::MAX, |t| t.as_nanos().div_ceil(1_000_000).min(u32::MAX as u128 - 1) as u32)); } }
    pub fn wake(a: &AtomicU32, all: bool) { unsafe { if all { WakeByAddressAll(a) } else { WakeByAddressSingle(a) } } }
}
#[cfg(unix)]
mod sys {
    use super::*;
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    pub fn wait(a: &AtomicU32, v: u32, t: Option<Duration>) { let t = t.map(|t| [t.as_secs() as i64, t.subsec_nanos() as i64]); unsafe { syscall(202, a as *const _, 128i32, v, t.as_ref().map_or(std::ptr::null(), |t| t as *const _)); } }
    pub fn wake(a: &AtomicU32, all: bool) { unsafe { syscall(202, a as *const _, 129i32, if all { i32::MAX } else { 1 }); } }
}
pub use sys::{wait, wake};
fn me() -> u32 { thread_local! { static ID: u32 = { static N: AtomicU32 = AtomicU32::new(1); N.fetch_add(1, Relaxed) }; } ID.with(|i| *i) }

// ---- locks: sign, then ours at 8: taken, whose, how often, kind
#[repr(C)] pub struct Lock { sig: u64, on: AtomicU32, who: AtomicU32, deep: AtomicU32, kind: AtomicU32 }
impl Lock { fn kind(&self) -> u32 { match self.sig as u32 { 0x32aa_aba1 => 1, 0x32aa_aba2 => 2, 0x4d55_545a => self.kind.load(Relaxed), _ => 0 } } }
extern "sysv64" fn mutex_init(m: *mut Lock, a: *const u64) -> i32 { let k = if a.is_null() { 0 } else { unsafe { *a.add(1) as u32 } }; unsafe { m.write(Lock { sig: 0x4d55_545a, on: 0.into(), who: 0.into(), deep: 0.into(), kind: k.into() }) } 0 }
pub extern "sysv64" fn mutex_lock(m: &Lock) -> i32 {
    let k = m.kind();
    if k != 0 && m.who.load(Relaxed) == me() { if k == 1 { return 11 } m.deep.fetch_add(1, Relaxed); return 0 }
    if m.on.compare_exchange(0, 1, Acquire, Relaxed).is_err() {
        for _ in 0..60 { if m.on.load(Relaxed) == 0 { break } std::hint::spin_loop() }
        while m.on.swap(2, Acquire) != 0 { wait(&m.on, 2, None) }
    }
    if k != 0 { m.who.store(me(), Relaxed) }
    0
}
extern "sysv64" fn mutex_trylock(m: &Lock) -> i32 {
    let k = m.kind();
    if k == 2 && m.who.load(Relaxed) == me() { m.deep.fetch_add(1, Relaxed); return 0 }
    if m.on.compare_exchange(0, 1, Acquire, Relaxed).is_err() { return 16 }
    if k != 0 { m.who.store(me(), Relaxed) }
    0
}
pub extern "sysv64" fn mutex_unlock(m: &Lock) -> i32 {
    if m.kind() != 0 { if m.who.load(Relaxed) != me() { return 1 } if m.deep.load(Relaxed) > 0 { m.deep.fetch_sub(1, Relaxed); return 0 } m.who.store(0, Relaxed) }
    if m.on.swap(0, Release) == 2 { wake(&m.on, false) }
    0
}
extern "sysv64" fn attr_init(a: *mut u64) -> i32 { unsafe { *a = 0x4d55_5441; *a.add(1) = 0 } 0 }
extern "sysv64" fn attr_type(a: *mut u64, k: i32) -> i32 { unsafe { *a.add(1) = k as u64 } 0 }
#[repr(C)] struct Cond { sig: u64, n: AtomicU32 }
extern "sysv64" fn cond_init(c: *mut Cond, _: P) -> i32 { unsafe { c.write(Cond { sig: 0x434f_4e44, n: 0.into() }) } 0 }
extern "sysv64" fn cond_wait(c: &Cond, m: &Lock) -> i32 { let v = c.n.load(Acquire); let d = m.deep.swap(0, Relaxed); mutex_unlock(m); wait(&c.n, v, None); mutex_lock(m); m.deep.store(d, Relaxed); 0 }
fn cond_for(c: &Cond, m: &Lock, t: Duration) -> i32 { let v = c.n.load(Acquire); let end = Instant::now() + t; mutex_unlock(m); wait(&c.n, v, Some(t)); let late = c.n.load(Acquire) == v && Instant::now() >= end; mutex_lock(m); if late { 60 } else { 0 } }
extern "sysv64" fn cond_timed(c: &Cond, m: &Lock, t: *const [i64; 2]) -> i32 { let t = unsafe { *t }; let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default(); cond_for(c, m, Duration::new(t[0].max(0) as u64, t[1].clamp(0, 999_999_999) as u32).saturating_sub(n)) }
extern "sysv64" fn cond_rel(c: &Cond, m: &Lock, t: *const [i64; 2]) -> i32 { let t = unsafe { *t }; cond_for(c, m, Duration::new(t[0].max(0) as u64, t[1].clamp(0, 999_999_999) as u32)) }
extern "sysv64" fn cond_signal(c: &Cond) -> i32 { c.n.fetch_add(1, Release); wake(&c.n, false); 0 }
extern "sysv64" fn cond_all(c: &Cond) -> i32 { c.n.fetch_add(1, Release); wake(&c.n, true); 0 }
#[repr(C)] struct Rw { sig: u64, n: AtomicU32 }
extern "sysv64" fn rw_init(r: *mut Rw, _: P) -> i32 { unsafe { r.write(Rw { sig: 0x5257_4c4b, n: 0.into() }) } 0 }
extern "sysv64" fn rw_tryread(r: &Rw) -> i32 { let mut v = r.n.load(Relaxed); while v != !0 { match r.n.compare_exchange_weak(v, v + 1, Acquire, Relaxed) { Ok(_) => return 0, Err(x) => v = x } } 16 }
extern "sysv64" fn rw_read(r: &Rw) -> i32 { while rw_tryread(r) != 0 { wait(&r.n, !0, None) } 0 }
extern "sysv64" fn rw_trywrite(r: &Rw) -> i32 { if r.n.compare_exchange(0, !0, Acquire, Relaxed).is_ok() { 0 } else { 16 } }
extern "sysv64" fn rw_write(r: &Rw) -> i32 { while let Err(v) = r.n.compare_exchange(0, !0, Acquire, Relaxed) { wait(&r.n, v, None) } 0 }
extern "sysv64" fn rw_unlock(r: &Rw) -> i32 { if r.n.load(Relaxed) == !0 { r.n.store(0, Release); wake(&r.n, true) } else if r.n.fetch_sub(1, Release) == 1 { wake(&r.n, true) } 0 }
extern "sysv64" fn nothing() -> i32 { 0 }
/// Once and never again: pthread's and dispatch's.
fn once_at(n: &AtomicU32, f: impl FnOnce()) { loop { match n.compare_exchange(0, 1, Acquire, Acquire) { Ok(_) => { f(); n.store(2, Release); wake(n, true); return } Err(2) => return, Err(_) => wait(n, 1, None) } } }
extern "sysv64" fn once(o: *mut u64, f: extern "sysv64" fn()) -> i32 { once_at(unsafe { &*(o.add(1) as *const AtomicU32) }, || f()); 0 }
/// Programs look for -1 by themselves before they ask.
pub extern "sysv64" fn dispatch_once_f(o: *mut i64, a: usize, f: extern "sysv64" fn(usize)) {
    let n = unsafe { &*(o as *const AtomicU32) };
    loop { match n.compare_exchange(0, 1, Acquire, Acquire) { Ok(_) => { f(a); unsafe { (*(o as *const std::sync::atomic::AtomicI64)).store(-1, Release) } wake(n, true); return } Err(u32::MAX) => return, Err(v) => wait(n, v, None) } }
}
extern "sysv64" fn unfair_lock(l: &AtomicU32) { if l.compare_exchange(0, 1, Acquire, Relaxed).is_err() { while l.swap(2, Acquire) != 0 { wait(l, 2, None) } } }
extern "sysv64" fn unfair_try(l: &AtomicU32) -> i32 { l.compare_exchange(0, 1, Acquire, Relaxed).is_ok() as i32 }
extern "sysv64" fn unfair_unlock(l: &AtomicU32) { if l.swap(0, Release) == 2 { wake(l, false) } }

// ---- threads
#[repr(C)] pub struct Thread { sig: u64, room: [u64; 31], state: Mutex<(bool, usize, bool)>, ring: Condvar, stack: AtomicUsize, size: AtomicUsize, name: Mutex<String>, f: usize, a: usize }
thread_local! { static SELF: RefCell<Option<Arc<Thread>>> = const { RefCell::new(None) }; static KEYS: RefCell<Vec<usize>> = const { RefCell::new(vec![]) }; static TLV: RefCell<Vec<usize>> = const { RefCell::new(vec![]) }; static ENDS: RefCell<Vec<(usize, usize)>> = const { RefCell::new(vec![]) }; }
static ENDERS: Mutex<Vec<(bool, usize)>> = Mutex::new(vec![]);
pub fn fresh(f: usize, a: usize, size: usize) -> Arc<Thread> { Arc::new(Thread { sig: 0x5448_5244, room: [0; 31], state: Mutex::new((false, 0, false)), ring: Condvar::new(), stack: 0.into(), size: size.into(), name: Mutex::new(String::new()), f, a }) }
fn current() -> Arc<Thread> { SELF.with(|s| s.borrow_mut().get_or_insert_with(|| fresh(0, 0, 8 << 20)).clone()) }
extern "sysv64" fn selfp() -> usize { Arc::as_ptr(&current()) as usize }
fn body(t: Arc<Thread>) {
    let here = 0u8;
    t.stack.store((&here as *const u8 as usize).next_multiple_of(4096), Relaxed);
    SELF.with(|s| *s.borrow_mut() = Some(t.clone()));
    let f: extern "sysv64" fn(usize) -> usize = unsafe { std::mem::transmute(t.f) };
    done(f(t.a))
}
fn done(r: usize) {
    clean();
    let t = current();
    let mut s = t.state.lock().unwrap(); s.0 = true; s.1 = r; drop(s); t.ring.notify_all()
}
/// What a thread leaves behind is tidied up as it asked for it.
pub fn clean() {
    while let Some((f, a)) = ENDS.with(|e| e.borrow_mut().pop()) { let f: extern "sysv64" fn(usize) = unsafe { std::mem::transmute(f) }; f(a) }
    for _ in 0..4 {
        let mut any = false;
        for i in 0..KEYS.with(|k| k.borrow().len()) {
            let v = KEYS.with(|k| std::mem::take(&mut k.borrow_mut()[i]));
            let f = ENDERS.lock().unwrap().get(i).copied().filter(|e| e.0).map_or(0, |e| e.1);
            if v != 0 && f != 0 { any = true; let f: extern "sysv64" fn(usize) = unsafe { std::mem::transmute(f) }; f(v) }
        }
        if !any { break }
    }
}
#[cfg(windows)]
mod start {
    use super::*;
    #[link(name = "kernel32")] unsafe extern "system" { fn CreateThread(s: usize, n: usize, f: extern "system" fn(usize) -> u32, a: usize, c: u32, id: *mut u32) -> isize; fn CloseHandle(h: isize) -> i32; fn ExitThread(c: u32) -> !; fn WaitForSingleObject(h: isize, t: u32) -> u32; }
    extern "system" fn go(a: usize) -> u32 { let f = unsafe { Box::from_raw(a as *mut Box<dyn FnOnce()>) }; f(); 0 }
    /// Code for the Mac goes down its stack in big steps; the whole of it has to be there from the beginning.
    pub fn start(size: usize, f: Box<dyn FnOnce()>, wait: bool) -> bool { let a = Box::into_raw(Box::new(f)) as usize; let mut id = 0; unsafe { let h = CreateThread(0, size, go, a, 0, &mut id); if h == 0 { return false } if wait { WaitForSingleObject(h, u32::MAX); } CloseHandle(h); } true }
    pub fn leave() -> ! { unsafe { ExitThread(0) } }
}
#[cfg(unix)]
mod start {
    pub fn start(size: usize, f: Box<dyn FnOnce()>, wait: bool) -> bool { struct Send_(Box<dyn FnOnce()>); unsafe impl Send for Send_ {} let f = Send_(f); match std::thread::Builder::new().stack_size(size).spawn(move || { let f = f; (f.0)() }) { Ok(h) => { if wait { let _ = h.join(); } true } Err(_) => false } }
    pub fn leave() -> ! { unsafe extern "C" { fn pthread_exit(p: usize) -> !; } unsafe { pthread_exit(0) } }
}
pub use start::start;
pub fn begin(size: usize) { let here = 0u8; let t = fresh(0, 0, size); t.stack.store((&here as *const u8 as usize).next_multiple_of(4096), Relaxed); SELF.with(|s| *s.borrow_mut() = Some(t)) }
extern "sysv64" fn create(o: *mut usize, a: *const u64, f: usize, x: usize) -> i32 {
    let size = if a.is_null() || unsafe { *a.add(1) } == 0 { 1 << 20 } else { (unsafe { *a.add(1) } as usize).max(256 << 10) };
    let t = fresh(f, x, size);
    if !a.is_null() && unsafe { *a.add(2) } == 2 { t.state.lock().unwrap().2 = true }
    unsafe { *o = Arc::into_raw(t.clone()) as usize }
    if start(size, Box::new(move || body(t)), false) { 0 } else { 35 }
}
unsafe fn from<'a>(t: usize) -> &'a Thread { unsafe { &*(t as *const Thread) } }
extern "sysv64" fn join(t: usize, o: *mut usize) -> i32 { let h = unsafe { from(t) }; let mut s = h.state.lock().unwrap(); while !s.0 { s = h.ring.wait(s).unwrap() } if !o.is_null() { unsafe { *o = s.1 } } drop(s); unsafe { drop(Arc::from_raw(t as *const Thread)) } 0 }
extern "sysv64" fn detach(t: usize) -> i32 { unsafe { drop(Arc::from_raw(t as *const Thread)) } 0 }
extern "sysv64" fn leave(r: usize) -> ! { done(r); start::leave() }
extern "sysv64" fn equal(a: usize, b: usize) -> i32 { (a == b) as i32 }
extern "sysv64" fn tattr_init(a: *mut u64) -> i32 { unsafe { *a = 0x5441_5454; *a.add(1) = 0; *a.add(2) = 1 } 0 }
extern "sysv64" fn tattr_size(a: *mut u64, n: u64) -> i32 { unsafe { *a.add(1) = n } 0 }
extern "sysv64" fn tattr_getsize(a: *const u64, n: *mut u64) -> i32 { unsafe { *n = if *a.add(1) == 0 { 1 << 20 } else { *a.add(1) } } 0 }
extern "sysv64" fn tattr_detach(a: *mut u64, n: i32) -> i32 { unsafe { *a.add(2) = n as u64 } 0 }
extern "sysv64" fn stackaddr(t: usize) -> usize { unsafe { from(t) }.stack.load(Relaxed) }
extern "sysv64" fn stacksize(t: usize) -> usize { unsafe { from(t) }.size.load(Relaxed) }
extern "sysv64" fn setname(n: S) -> i32 { *current().name.lock().unwrap() = string(n); 0 }
extern "sysv64" fn getname(t: usize, b: *mut u8, n: usize) -> i32 { crate::c::put(b, n, unsafe { from(t) }.name.lock().unwrap().as_bytes()); 0 }
extern "sysv64" fn threadid(_: usize, o: *mut u64) -> i32 { unsafe { *o = me() as u64 + 1000 } 0 }
extern "sysv64" fn machport() -> u32 { me() * 4 + 0x103 }
extern "sysv64" fn is_main() -> i32 { (me() == MAIN.load(Relaxed)) as i32 }
static MAIN: AtomicU32 = AtomicU32::new(0);
pub fn main_here() { MAIN.store(me(), Relaxed) }
pub fn on_main() -> bool { is_main() != 0 }
extern "sysv64" fn yields() -> i32 { std::thread::yield_now(); 0 }
extern "sysv64" fn key_create(o: *mut u64, f: usize) -> i32 { let mut e = ENDERS.lock().unwrap(); if e.is_empty() { e.push((true, 0)) } let i = e.iter().skip(1).position(|e| !e.0).map_or(e.len(), |i| i + 1); if i == e.len() { e.push((true, f)) } else { e[i] = (true, f) } unsafe { *o = i as u64 } 0 }
/// Numbers that Apple keeps for its own libraries.
extern "sysv64" fn key_fixed(k: i32, f: usize) -> i32 { let k = k as usize; let mut e = ENDERS.lock().unwrap(); while e.len() <= k { let i = e.len(); e.push((i == 0, 0)) } e[k] = (true, f); 0 }
extern "sysv64" fn key_delete(k: usize) -> i32 { if let Some(e) = ENDERS.lock().unwrap().get_mut(k) { *e = (false, 0) } 0 }
extern "sysv64" fn setspecific(k: usize, v: usize) -> i32 { KEYS.with(|t| { let mut t = t.borrow_mut(); if t.len() <= k { t.resize(k + 1, 0) } t[k] = v }); 0 }
extern "sysv64" fn getspecific(k: usize) -> usize { KEYS.try_with(|t| t.borrow().get(k).copied().unwrap_or(0)).unwrap_or(0) }

// ---- `_Thread_local`: each thread copies the template when it first looks
pub static TEMPLATES: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(vec![]);
#[unsafe(naked)]
pub unsafe extern "sysv64" fn tlv_get() { core::arch::naked_asm!(
    "push rbp", "mov rbp, rsp", "push rcx", "push rdx", "push rsi", "push rdi", "push r8", "push r9", "push r10", "push r11", "and rsp, -16", "sub rsp, 256",
    "movaps [rsp], xmm0", "movaps [rsp+16], xmm1", "movaps [rsp+32], xmm2", "movaps [rsp+48], xmm3", "movaps [rsp+64], xmm4", "movaps [rsp+80], xmm5", "movaps [rsp+96], xmm6", "movaps [rsp+112], xmm7",
    "movaps [rsp+128], xmm8", "movaps [rsp+144], xmm9", "movaps [rsp+160], xmm10", "movaps [rsp+176], xmm11", "movaps [rsp+192], xmm12", "movaps [rsp+208], xmm13", "movaps [rsp+224], xmm14", "movaps [rsp+240], xmm15",
    "mov rsi, [rdi+16]", "mov rdi, [rdi+8]", "call {f}",
    "movaps xmm0, [rsp]", "movaps xmm1, [rsp+16]", "movaps xmm2, [rsp+32]", "movaps xmm3, [rsp+48]", "movaps xmm4, [rsp+64]", "movaps xmm5, [rsp+80]", "movaps xmm6, [rsp+96]", "movaps xmm7, [rsp+112]",
    "movaps xmm8, [rsp+128]", "movaps xmm9, [rsp+144]", "movaps xmm10, [rsp+160]", "movaps xmm11, [rsp+176]", "movaps xmm12, [rsp+192]", "movaps xmm13, [rsp+208]", "movaps xmm14, [rsp+224]", "movaps xmm15, [rsp+240]",
    "lea rsp, [rbp-64]", "pop r11", "pop r10", "pop r9", "pop r8", "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rbp", "ret", f = sym tlv_at) }
extern "sysv64" fn tlv_at(k: usize, off: usize) -> usize {
    TLV.with(|t| {
        let mut t = t.borrow_mut();
        if t.len() <= k { t.resize(k + 1, 0) }
        if t[k] == 0 { let (a, full, all) = TEMPLATES.lock().unwrap()[k]; let p = crate::c::alloc(all.max(1), 64, true); unsafe { std::ptr::copy_nonoverlapping(a as *const u8, p, full) } t[k] = p as usize }
        t[k] + off
    })
}
extern "sysv64" fn tlv_atexit(f: usize, a: usize) { ENDS.with(|e| e.borrow_mut().push((f, a))) }

// ---- semaphores of dispatch
pub struct Sem { n: Mutex<i64>, ring: Condvar }
extern "sysv64" fn sem_create(n: i64) -> usize { Arc::into_raw(Arc::new(Sem { n: Mutex::new(n), ring: Condvar::new() })) as usize }
extern "sysv64" fn sem_signal(s: &Sem) -> i64 { *s.n.lock().unwrap() += 1; s.ring.notify_one(); 0 }
extern "sysv64" fn sem_wait(s: &Sem, t: u64) -> i64 {
    let mut n = s.n.lock().unwrap();
    while *n <= 0 { if t == !0 { n = s.ring.wait(n).unwrap() } else { let Some(d) = until(t) else { return 49 }; n = s.ring.wait_timeout(n, d).unwrap().0 } }
    *n -= 1; 0
}
/// How long until one of dispatch's times; those of the wall clock are negative.
pub fn until(t: u64) -> Option<Duration> { // the top bit alone stands for the clock that goes on while the Mac sleeps; with the next one it is the time of day
    let t = if t >> 62 == 2 { t & !(1 << 63) } else { t };
    let now = if (t as i64) < 0 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 } else { os::ticks() }; let t = if (t as i64) < 0 { (t as i64).unsigned_abs() } else { t }; t.checked_sub(now).filter(|d| *d > 0).map(Duration::from_nanos) }
pub extern "sysv64" fn dispatch_time(t: u64, d: i64) -> u64 { if t == !0 || d == i64::MAX { return !0 } if (t as i64) < 0 { return (t as i64).saturating_sub(d) as u64 } (if t == 0 { os::ticks() } else { t }).saturating_add_signed(d) }
extern "sysv64" fn walltime(t: *const [i64; 2], d: i64) -> u64 { let n = if t.is_null() { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as i64 } else { unsafe { (*t)[0] * 1_000_000_000 + (*t)[1] } }; -(n + d) as u64 }
extern "sysv64" fn atfork(_: P, _: P, _: P) -> i32 { let _ = fail; 0 }

pub fn all() -> Vec<T> { vec![table! {
    "_pthread_mutex_init" => mutex_init, "_pthread_mutex_destroy" => nothing, "_pthread_mutex_lock" => mutex_lock, "_pthread_mutex_trylock" => mutex_trylock, "_pthread_mutex_unlock" => mutex_unlock, "_pthread_mutexattr_init" => attr_init, "_pthread_mutexattr_destroy" => nothing, "_pthread_mutexattr_settype" => attr_type, "_pthread_mutexattr_setpshared" => nothing, "_pthread_mutexattr_setprotocol" => nothing,
    "_pthread_cond_init" => cond_init, "_pthread_cond_destroy" => nothing, "_pthread_cond_wait" => cond_wait, "_pthread_cond_timedwait" => cond_timed, "_pthread_cond_timedwait_relative_np" => cond_rel, "_pthread_cond_signal" => cond_signal, "_pthread_cond_broadcast" => cond_all, "_pthread_condattr_init" => nothing, "_pthread_condattr_destroy" => nothing,
    "_pthread_rwlock_init" => rw_init, "_pthread_rwlock_destroy" => nothing, "_pthread_rwlock_rdlock" => rw_read, "_pthread_rwlock_tryrdlock" => rw_tryread, "_pthread_rwlock_wrlock" => rw_write, "_pthread_rwlock_trywrlock" => rw_trywrite, "_pthread_rwlock_unlock" => rw_unlock, "_pthread_once" => once,
    "_os_unfair_lock_lock" => unfair_lock, "_os_unfair_lock_trylock" => unfair_try, "_os_unfair_lock_unlock" => unfair_unlock, "_OSSpinLockLock" => unfair_lock, "_OSSpinLockTry" => unfair_try, "_OSSpinLockUnlock" => unfair_unlock,
    "_pthread_create" => create, "_pthread_join" => join, "_pthread_detach" => detach, "_pthread_exit" => leave, "_pthread_self" => selfp, "_pthread_equal" => equal, "_pthread_attr_init" => tattr_init, "_pthread_attr_destroy" => nothing, "_pthread_attr_setstacksize" => tattr_size, "_pthread_attr_getstacksize" => tattr_getsize, "_pthread_attr_setdetachstate" => tattr_detach, "_pthread_attr_setschedpolicy" => nothing, "_pthread_attr_setschedparam" => nothing, "_pthread_attr_set_qos_class_np" => nothing, "_pthread_set_qos_class_self_np" => nothing, "_pthread_setschedparam" => nothing, "_pthread_getschedparam" => nothing,
    "_pthread_get_stackaddr_np" => stackaddr, "_pthread_get_stacksize_np" => stacksize, "_pthread_setname_np" => setname, "_pthread_getname_np" => getname, "_pthread_threadid_np" => threadid, "_pthread_mach_thread_np" => machport, "_mach_thread_self" => machport, "_pthread_main_np" => is_main, "_sched_yield" => yields, "_pthread_yield_np" => yields, "_pthread_atfork" => atfork, "_pthread_kill" => nothing, "_pthread_setcanceltype" => nothing, "_pthread_setcancelstate" => nothing,
    "_pthread_key_create" => key_create, "_pthread_key_init_np" => key_fixed, "_pthread_key_delete" => key_delete, "_pthread_setspecific" => setspecific, "_pthread_getspecific" => getspecific, "__tlv_bootstrap" => tlv_get, "__tlv_atexit" => tlv_atexit,
    "_dispatch_semaphore_create" => sem_create, "_dispatch_semaphore_signal" => sem_signal, "_dispatch_semaphore_wait" => sem_wait, "_dispatch_time" => dispatch_time, "_dispatch_walltime" => walltime, "_dispatch_once_f" => dispatch_once_f,
}] }
