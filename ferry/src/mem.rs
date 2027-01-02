//! Memory straight from the system: the places a program is put to, and what it asks for with mmap.
pub const PAGE: usize = 4096;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct May { pub read: bool, pub write: bool, pub run: bool }
impl May {
    pub const RW: May = May { read: true, write: true, run: false };
    /// As macOS writes it: 1 read, 2 write, 4 run.
    pub fn of(p: i32) -> May { May { read: p & 1 != 0, write: p & 2 != 0, run: p & 4 != 0 } }
}
#[cfg(windows)]
mod sys {
    use super::May;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualAlloc(a: usize, n: usize, t: u32, p: u32) -> usize;
        fn VirtualProtect(a: usize, n: usize, p: u32, o: *mut u32) -> i32;
        fn VirtualFree(a: usize, n: usize, t: u32) -> i32;
        fn FlushInstructionCache(p: isize, a: usize, n: usize) -> i32;
    }
    fn flag(m: May) -> u32 { match (m.run, m.write, m.read) { (true, true, _) => 0x40, (true, _, true) => 0x20, (true, ..) => 0x10, (_, true, _) => 4, (_, _, true) => 2, _ => 1 } }
    pub fn take(at: usize, n: usize, m: May) -> Option<usize> { let p = unsafe { VirtualAlloc(at, n, 0x3000, flag(m)) }; (p != 0).then_some(p) }
    pub fn allow(a: usize, n: usize, m: May) -> bool {
        let mut o = 0;
        // one call may not reach over two pieces that were taken apart from each other
        if unsafe { VirtualProtect(a, n, flag(m), &mut o) } != 0 { if m.run { unsafe { FlushInstructionCache(-1, a, n); } } return true }
        (a..a + n).step_by(4096).all(|p| unsafe { VirtualProtect(p, 4096, flag(m), &mut o) } != 0)
    }
    /// Gives it back. A part of a piece only stops taking up room.
    pub fn free(a: usize, n: usize, whole: bool) { unsafe { if !whole || VirtualFree(a, 0, 0x8000) == 0 { VirtualFree(a, n, 0x4000); } } }
}
#[cfg(unix)]
mod sys {
    use super::May;
    unsafe extern "C" { fn mmap(a: usize, n: usize, p: i32, f: i32, d: i32, o: i64) -> usize; fn mprotect(a: usize, n: usize, p: i32) -> i32; fn munmap(a: usize, n: usize) -> i32; }
    fn flag(m: May) -> i32 { m.read as i32 | (m.write as i32) << 1 | (m.run as i32) << 2 }
    pub fn take(at: usize, n: usize, m: May) -> Option<usize> { let p = unsafe { mmap(at, n, flag(m), 0x22, -1, 0) }; (p != usize::MAX).then_some(p) }
    pub fn allow(a: usize, n: usize, m: May) -> bool { unsafe { mprotect(a, n, flag(m)) == 0 } }
    pub fn free(a: usize, n: usize, _: bool) { unsafe { munmap(a, n); } }
}
pub use sys::*;
pub fn up(n: usize) -> usize { n.next_multiple_of(PAGE) }
