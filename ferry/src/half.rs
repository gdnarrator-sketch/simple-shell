//! `fork`. Windows can't split a program in two, so the new half runs first, here, on this thread, until it
//! ends or becomes another program; then everything a half may change (open files, folder, stack) is put back
//! and the old half goes on. Also how programs read what they were started with (`getopt`).
use crate::c::{self, S, T, bytes, string};
use crate::os::{self, Open};
use crate::table;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, atomic::{AtomicI32, Ordering::*}};

struct Half { regs: [u64; 9], stack: Vec<u8>, files: Vec<Option<Arc<Open>>>, shut: std::collections::BTreeSet<i32>, dir: Option<PathBuf>, id: i32 }
thread_local! { static HALVES: RefCell<Vec<Half>> = const { RefCell::new(vec![]) }; static ON: Cell<bool> = const { Cell::new(false) } }
/// Halves that have ended, until someone asks for them.
static GONE: Mutex<Option<HashMap<i32, i32>>> = Mutex::new(None);
static NEXT: AtomicI32 = AtomicI32::new(0x4000_0001);

/// The top of this thread's stack.
fn top() -> u64 {
    #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn GetCurrentThreadStackLimits(a: *mut u64, b: *mut u64); } let (mut a, mut b) = (0, 0); unsafe { GetCurrentThreadStackLimits(&mut a, &mut b) } b }
    #[cfg(unix)] { 0 }
}
#[unsafe(naked)]
unsafe extern "sysv64" fn fork() { core::arch::naked_asm!(
    "sub rsp, 88", "mov [rsp], rbx", "mov [rsp+8], rbp", "mov [rsp+16], r12", "mov [rsp+24], r13", "mov [rsp+32], r14", "mov [rsp+40], r15",
    "lea rax, [rsp+96]", "mov [rsp+48], rax", "mov rax, [rsp+88]", "mov [rsp+56], rax", "stmxcsr [rsp+64]", "fnstcw [rsp+68]",
    "mov rdi, rsp", "call {}", "mov rbx, [rsp]", "add rsp, 88", "ret", sym begin) }
extern "sysv64" fn begin(r: &[u64; 9]) -> i32 {
    crate::stdio::flush();
    let (sp, t) = (r[6], top());
    if t <= sp { return c::fail(78) }
    // where the stack is not ours (a fiber) only the near part is kept
    let n = (t - sp) as usize;
    let h = Half { regs: *r, stack: unsafe { std::slice::from_raw_parts(sp as *const u8, n) }.to_vec(), files: os::files(None), shut: os::SHUT.lock().unwrap().clone(), dir: std::env::current_dir().ok(), id: NEXT.fetch_add(1, Relaxed) };
    HALVES.with_borrow_mut(|v| v.push(h)); ON.set(true);
    0
}
/// Which half this is, when it is a new one.
pub fn id() -> Option<i32> { if !ON.get() { return None } HALVES.with_borrow(|v| v.last().map(|h| h.id)) }
/// The new half is over: with this number, or because it became that other program.
pub fn end(code: i32, became: Option<i32>) {
    let Some(h) = HALVES.with_borrow_mut(|v| { let h = v.pop(); ON.set(!v.is_empty()); h }) else { return };
    crate::stdio::flush();
    os::files(Some(h.files)); *os::SHUT.lock().unwrap() = h.shut; if let Some(d) = h.dir { let _ = std::env::set_current_dir(d); }
    let id = became.unwrap_or_else(|| { GONE.lock().unwrap().get_or_insert_default().insert(h.id, (code & 255) << 8); h.id });
    let (r, s) = (Box::leak(Box::new(h.regs)), h.stack.leak());
    unsafe { back(r.as_ptr(), s.as_ptr(), s.len(), id) }
}
#[unsafe(naked)]
unsafe extern "sysv64" fn back(r: *const u64, s: *const u8, n: usize, id: i32) -> ! { core::arch::naked_asm!(
    "mov rbx, rdi", "mov rax, [rbx+48]", "cmp rsp, rax", "jb 2f", "mov rsp, rax", "2:", "sub rsp, 1024", "and rsp, -16",
    "mov r8d, ecx", "mov rdi, rax", "mov rcx, rdx", "cld", "rep movsb", "mov eax, r8d", "mov rdi, rbx",
    "mov rbx, [rdi]", "mov rbp, [rdi+8]", "mov r12, [rdi+16]", "mov r13, [rdi+24]", "mov r14, [rdi+32]", "mov r15, [rdi+40]",
    "ldmxcsr [rdi+64]", "fldcw [rdi+68]", "mov rsp, [rdi+48]", "jmp qword ptr [rdi+56]") }
/// How a half ended, asked once.
pub fn gone(p: i32) -> Option<(i32, i32)> { let mut g = GONE.lock().unwrap(); let g = g.as_mut()?; let k = if p > 0 { p } else { *g.keys().next()? }; g.remove(&k).map(|c| (k, c)) }

// ---- what a program was started with
pub static mut ARG: usize = 0;
pub static mut IND: i32 = 1;
pub static mut ERR: i32 = 1;
pub static mut OPT: i32 = 0;
pub static mut RESET: i32 = 0;
static AT: AtomicI32 = AtomicI32::new(0);
#[repr(C)] struct Long { name: S, has: i32, flag: *mut i32, val: i32 }
fn say(a: &[u8], t: &str) { if unsafe { ERR } != 0 { eprintln!("{}: {t}", String::from_utf8_lossy(a)) } }
fn options(n: i32, v: *mut S, short: S, long: *const Long, which: *mut i32, only: bool) -> i32 { unsafe {
    let s = bytes(short); let (plus, s) = match s.first() { Some(b'+') => (true, &s[1..]), Some(b'-') => (false, &s[1..]), _ => (long.is_null(), s) };
    let quiet = s.first() == Some(&b':'); let s = if quiet { &s[1..] } else { s };
    if RESET != 0 || IND == 0 { RESET = 0; IND = IND.max(1); AT.store(0, Relaxed) }
    ARG = 0; let arg = |i: i32| *v.add(i as usize); let me = if n > 0 { bytes(arg(0)) } else { b"" };
    if AT.load(Relaxed) == 0 {
        // what isn't an option goes to the end, unless the program wants it otherwise
        let mut i = IND;
        while i < n { let a = bytes(arg(i)); if a.len() > 1 && a[0] == b'-' { break } if plus { return -1 } i += 1 }
        if i >= n { return -1 }
        if i > IND { let want = bytes(arg(i)); let mut k = 1;
            if want != b"--" { let l = want.len(); let takes = if want.starts_with(b"--") || only { let name = want[1..].strip_prefix(b"-").unwrap_or(&want[1..]); !name.contains(&b'=') && !long.is_null() && { let mut p = long; let mut t = false; while !(*p).name.is_null() { if bytes((*p).name).starts_with(name) { t = (*p).has == 1 } p = p.add(1) } t } } else { s.iter().position(|c| *c == want[l - 1]).is_some_and(|p| s.get(p + 1) == Some(&b':') && s.get(p + 2) != Some(&b':')) }; if takes && i + 1 < n { k = 2 } }
            std::slice::from_raw_parts_mut(v.add(IND as usize), (i + k - IND) as usize).rotate_right(k as usize) }
        let a = bytes(arg(IND));
        if a == b"--" { IND += 1; return -1 }
        if !long.is_null() && (a.starts_with(b"--") || only) {
            let t = a[1..].strip_prefix(b"-").unwrap_or(&a[1..]); let (name, val) = match t.iter().position(|c| *c == b'=') { Some(p) => (&t[..p], Some(arg(IND) as usize + a.len() - t.len() + p + 1)), None => (t, None) };
            let (mut hit, mut many, mut p, mut i) = (None, false, long, 0);
            while !(*p).name.is_null() { let l = bytes((*p).name); if l == name { hit = Some((p, i)); many = false; break } if l.starts_with(name) { many = hit.is_some(); hit = Some((p, i)) } p = p.add(1); i += 1 }
            if let (Some((p, i)), false) = (hit, many) {
                let p = &*p; IND += 1;
                match (p.has, val) { (0, Some(_)) => { say(me, &format!("option doesn't take an argument -- {}", string(p.name))); OPT = p.val; return b'?' as i32 } (_, Some(a)) => ARG = a, (1, None) => if IND < n { ARG = arg(IND) as usize; IND += 1 } else { if !quiet { say(me, &format!("option requires an argument -- {}", string(p.name))) } OPT = p.val; return if quiet { b':' } else { b'?' } as i32 }, _ => {} }
                if !which.is_null() { *which = i }
                return if p.flag.is_null() { p.val } else { *p.flag = p.val; 0 }
            }
            if a.starts_with(b"--") { IND += 1; OPT = 0; if !quiet { say(me, &format!("unrecognized option `{}'", String::from_utf8_lossy(a))) } return b'?' as i32 }
        }
        AT.store(1, Relaxed);
    }
    let a = bytes(arg(IND)); let at = AT.load(Relaxed) as usize; let c = a[at]; let last = at + 1 >= a.len(); OPT = c as i32;
    let p = s.iter().position(|x| *x == c).filter(|_| c != b':');
    let (one, two) = (p.is_some_and(|p| s.get(p + 1) == Some(&b':')), p.is_some_and(|p| s.get(p + 2) == Some(&b':')));
    if !one { if last { IND += 1; AT.store(0, Relaxed) } else { AT.store(at as i32 + 1, Relaxed) } if p.is_none() { if !quiet { say(me, &format!("illegal option -- {}", c as char)) } return b'?' as i32 } return c as i32 }
    AT.store(0, Relaxed); let here = arg(IND) as usize + at + 1; IND += 1;
    if !last { ARG = here } else if !two { if IND < n { ARG = arg(IND) as usize; IND += 1 } else { if !quiet { say(me, &format!("option requires an argument -- {}", c as char)) } return if quiet { b':' } else { b'?' } as i32 } }
    c as i32
} }
extern "sysv64" fn getopt(n: i32, v: *mut S, s: S) -> i32 { options(n, v, s, std::ptr::null(), std::ptr::null_mut(), false) }
extern "sysv64" fn getopt_long(n: i32, v: *mut S, s: S, l: *const Long, w: *mut i32) -> i32 { options(n, v, s, l, w, false) }
extern "sysv64" fn getopt_long_only(n: i32, v: *mut S, s: S, l: *const Long, w: *mut i32) -> i32 { options(n, v, s, l, w, true) }
extern "sysv64" fn close_from(a: i32) { let n = os::files(None).len() as i32; for i in a.max(3)..n { os::close(i); } }

pub fn all() -> Vec<T> { vec![table! {
    "_fork" => fork, "_vfork" => fork, "_getopt" => getopt, "_getopt_long" => getopt_long, "_getopt_long_only" => getopt_long_only, "_closefrom" => close_from
}] }
