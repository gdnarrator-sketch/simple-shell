//! When a program falls: says where, so that it can be looked into.
#[cfg(windows)]
mod sys {
    use crate::{images, screen};
    use std::sync::atomic::{AtomicBool, Ordering::*};
    #[repr(C)] struct Rec { code: u32, flags: u32, next: usize, at: usize, n: u32, p: [usize; 15] }
    #[repr(C)] struct Two { r: *const Rec, c: *const u8 }
    #[link(name = "kernel32")] unsafe extern "system" { fn SetUnhandledExceptionFilter(f: usize) -> usize; fn AddVectoredExceptionHandler(a: u32, f: usize) -> usize; fn GetModuleHandleW(n: usize) -> usize; fn GetCurrentThreadId() -> u32; fn CreateToolhelp32Snapshot(f: u32, p: u32) -> usize; fn Thread32First(h: usize, e: *mut u32) -> i32; fn Thread32Next(h: usize, e: *mut u32) -> i32; fn CreateEventW(a: usize, b: i32, c: i32, d: usize) -> usize; fn SetEvent(h: usize) -> i32; fn Sleep(t: u32); fn WaitForSingleObject(h: usize, t: u32) -> u32; fn SetThreadStackGuarantee(n: *mut u32) -> i32; fn OpenThread(a: u32, i: i32, id: u32) -> usize; fn SuspendThread(h: usize) -> u32; fn ResumeThread(h: usize) -> u32; fn GetThreadContext(h: usize, c: *mut u8) -> i32; fn ExitProcess(c: u32) -> !; fn IsBadReadPtr(p: usize, n: usize) -> i32; fn GetModuleHandleExW(f: u32, n: usize, o: *mut usize) -> i32; fn GetModuleFileNameW(h: usize, b: *mut u16, n: u32) -> u32; }
    /// The name of what lies at a place.
    fn name(a: usize) -> Option<String> {
        for i in images() {
            let end = i.head.segs.iter().filter(|s| s.name != "__PAGEZERO").map(|s| i.slide.wrapping_add((s.at + s.size) as usize)).max().unwrap_or(0);
            if a >= i.base && a < end { let near = i.exports.iter().filter(|e| *e.1 <= a).max_by_key(|e| *e.1); return Some(format!("{}+{:x}{}", i.path.file_name().unwrap_or_default().to_string_lossy(), a - i.base, near.map_or(String::new(), |n| format!(" ({}+{:x})", n.0, a - n.1)))) }
        }
        let mut h = 0; if unsafe { GetModuleHandleExW(6, a, &mut h) } != 0 && h != 0 { let mut b = [0u16; 260]; let n = unsafe { GetModuleFileNameW(h, b.as_mut_ptr(), 260) }; let s = String::from_utf16_lossy(&b[..n as usize]); return Some(format!("{}+{:x}", s.rsplit(['\\', '/']).next().unwrap_or(""), a - h)) }
        None
    }
    unsafe fn stack(sp: usize) -> String { unsafe { let mut t = String::new(); let mut n = 0; for i in 0..(if t.is_empty() { 4096 } else { 4096 }) { let p = sp + 8 * i; if IsBadReadPtr(p, 8) != 0 || n > 160 { break } let a = *(p as *const usize); if a > 65536 && let Some(s) = name(a) { t += &format!("\n  {s}"); n += 1 } } t } }
    /// For finding what takes long: with FERRY_SAMPLE set, notes every few milliseconds what the main thread is doing.
    pub fn sample(me: u32) { let Some(s) = std::env::var("FERRY_SAMPLE").ok().and_then(|s| s.parse::<u64>().ok()) else { return }; std::thread::spawn(move || unsafe { let h = OpenThread(0x1fffff, 0, me); std::thread::sleep(std::time::Duration::from_secs(6)); for _ in 0..400 { std::thread::sleep(std::time::Duration::from_millis(s)); let mut b = vec![0u8; 1232 + 16]; let c = (b.as_mut_ptr() as usize + 15 & !15) as *mut u8; let mut l = Vec::with_capacity(4096);
        SuspendThread(h); *(c.add(0x30) as *mut u32) = 0x10001f; GetThreadContext(h, c); let (ip, sp) = (*(c.add(0xf8) as *const usize), *(c.add(0x98) as *const usize)); for i in 0..4000 { let p = sp + 8 * i; if p & 0xfff < 8 && IsBadReadPtr(p, 8) != 0 { break } l.push(*(p as *const usize)) } ResumeThread(h);
        let mut t = format!("S {}", name(ip).unwrap_or_default().split(' ').next().unwrap_or("")); let mut n = 0; for a in l { if a > 65536 && n < 260 && let Some(s) = name(a) { t += " "; t += s.split(" (").next().unwrap_or("").replace(' ', "_").as_str(); n += 1 } } eprintln!("{t}") } }); }
    /// For looking into a program that hangs: says every few seconds where the main thread is.
    fn watch() { let Some(s) = std::env::var("FERRY_WATCH").ok().and_then(|s| s.parse::<u64>().ok()) else { return };
        std::thread::spawn(move || unsafe { let me = GetCurrentThreadId(); loop { std::thread::sleep(std::time::Duration::from_secs(s)); let sn = CreateToolhelp32Snapshot(4, 0); let mut e = [0u32; 7]; e[0] = 28; let mut on = Thread32First(sn, e.as_mut_ptr()); while on != 0 { if e[3] == std::process::id() && e[2] != me {
            let h = OpenThread(0x1fffff, 0, e[2]); let mut b = vec![0u8; 1232 + 16]; let c = (b.as_mut_ptr() as usize + 15 & !15) as *mut u8; SuspendThread(h); *(c.add(0x30) as *mut u32) = 0x10001f; GetThreadContext(h, c); let (ip, sp) = (*(c.add(0xf8) as *const usize), *(c.add(0x98) as *const usize)); ResumeThread(h); eprintln!("at {} thread {:x}{}", name(ip).unwrap_or(format!("{ip:x}")), e[2], stack(sp)) } on = Thread32Next(sn, e.as_mut_ptr()) } } }); }
    unsafe extern "system" fn fell(e: *const Two) -> i32 { unsafe {
        static ONCE: AtomicBool = AtomicBool::new(false); if ONCE.swap(true, Relaxed) { ExitProcess(139) }
        let r = &*(*e).r; let reg = |o: usize| *((*e).c.add(o) as *const usize); let (ip, sp) = (reg(0xf8), reg(0x98));
        let mut t = format!("fell: {:08x} at {}{}", r.code, name(ip).unwrap_or(format!("{ip:x}")), if r.code == 0xc000_0005 { format!(", {} {:x}", if r.p[0] == 1 { "writing" } else { "reading" }, r.p[1]) + &name(r.p[1]).map_or(String::new(), |n| format!(" ({n})")) } else { String::new() });
        if std::env::var_os("FERRY_TELL").is_some() { for (n, o) in [("rax", 0x78), ("rcx", 0x80), ("rdx", 0x88), ("rbx", 0x90), ("rsi", 0xa8), ("rdi", 0xb0), ("r8", 0xb8), ("r9", 0xc0), ("r12", 0xd8), ("r13", 0xe0), ("r14", 0xe8), ("r15", 0xf0)] { let v = reg(o); t += &format!("\n  {n} {v:x} {}", name(v).unwrap_or_default()); #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn IsBadReadPtr(p: usize, n: usize) -> i32; } if v > 65536 && v & 7 == 0 && unsafe { IsBadReadPtr(v - 16, 80) } == 0 { for i in -2isize..8 { let w = unsafe { *((v as isize + i * 8) as *const usize) }; t += &format!(" {w:x}{}", name(w).map_or(String::new(), |n| format!("<{}>", n.chars().take(40).collect::<String>()))) } } } } }
        t += &stack(sp);
        crate::stdio::flush(); eprintln!("{t}"); let _ = std::fs::write(format!("{}\\fell.txt", crate::path::room()), &t);
        screen::say("The app stopped because of a mistake. Most likely it needs something of macOS that isn't here yet."); ExitProcess(139)
    } }
    /// Windows can't find its way back through the Mac's code, so it would end the program without a word. This is asked first.
    unsafe extern "system" fn first(e: *const Two) -> i32 { unsafe {
        let r = &*(*e).r; if !matches!(r.code, 0xc000_0005 | 0xc000_001d | 0xc000_0094 | 0xc000_0096 | 0xc000_00fd) { return 0 }
        let ip = *((*e).c.add(0xf8) as *const usize); let mut h = 0; GetModuleHandleExW(6, ip, &mut h);
        // others may fall on purpose and catch themselves
        if h != 0 && h != GetModuleHandleW(0) && r.code != 0xc000_00fd && !name(ip).is_some_and(|n| { let n = n.to_lowercase(); ["msvcrt", "ucrtbase", "vcruntime", "crtdll"].iter().any(|c| n.starts_with(c)) }) { return 0 }
        // the stack may be full, so another thread tells
        if RING.load(Relaxed) != 0 && WHAT.compare_exchange(0, e as usize, Relaxed, Relaxed).is_ok() { SetEvent(RING.load(Relaxed)); Sleep(u32::MAX) }
        fell(e)
    } }
    static RING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); static WHAT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn teller() { let e = unsafe { CreateEventW(0, 0, 0, 0) }; RING.store(e, Relaxed); std::thread::spawn(move || unsafe { WaitForSingleObject(e, u32::MAX); fell(WHAT.load(Relaxed) as *const Two) }); }
    /// Who called, for looking into things.
    pub fn here() -> String { let x = 0usize; unsafe { stack(&raw const x as usize & !7) } }
    pub fn begin_main() { let mut n = 128 << 10; unsafe { SetThreadStackGuarantee(&mut n); } teller(); sample(unsafe { GetCurrentThreadId() }); watch() }
    pub fn begin() { unsafe { SetUnhandledExceptionFilter(fell as *const () as usize); AddVectoredExceptionHandler(1, first as *const () as usize); } }
}
#[cfg(not(windows))] mod sys { pub fn begin() {} pub fn begin_main() {} pub fn here() -> String { String::new() } }
pub use sys::{begin, begin_main, here};
/// Whose place this is, for finding mistakes.
pub fn place_of(a: usize) -> String { crate::images().iter().find(|i| a >= i.base && a < i.base + i.size).map_or(format!("? {a:x}"), |i| format!("? {}+{:x}", i.path.file_name().unwrap_or_default().to_string_lossy(), a - i.base)) }
