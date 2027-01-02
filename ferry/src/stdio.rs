//! Files the way C has them, with a buffer.
use crate::c::{self, S, T, Va, bytes, form, put, string};
use crate::{open_end, os, table};
use std::sync::Mutex;
#[repr(C)]
pub struct Stream { mac: [u64; 20], on: Mutex<In> }
struct In { fd: i32, out: Vec<u8>, inp: Vec<u8>, at: usize, line: bool, none: bool, end: bool, bad: bool, back: bool }
static ALL: Mutex<Vec<usize>> = Mutex::new(vec![]);
pub static mut STD: [usize; 3] = [0; 3];
fn fresh(fd: i32) -> usize { let p = Box::into_raw(Box::new(Stream { mac: [0; 20], on: Mutex::new(In { fd, out: vec![], inp: vec![], at: 0, line: os::isatty(fd) != 0, none: fd == 2, end: false, bad: false, back: false }) })) as usize; ALL.lock().unwrap().push(p); p }
pub fn begin() { for i in 0..3 { unsafe { STD[i] = fresh(i as i32) } } }
unsafe fn of<'a>(f: usize) -> std::sync::MutexGuard<'a, In> { unsafe { (*(f as *const Stream)).on.lock().unwrap_or_else(|e| e.into_inner()) } }
impl In {
    fn flush(&mut self) -> i32 { let b = std::mem::take(&mut self.out); let mut i = 0; while i < b.len() { let n = os::write(self.fd, b[i..].as_ptr(), b.len() - i); if n <= 0 { self.bad = true; return -1 } i += n as usize } 0 }
    fn put(&mut self, b: &[u8]) -> bool { if self.at < self.inp.len() { os::lseek(self.fd, self.at as i64 - self.inp.len() as i64, 1); } self.inp.clear(); self.at = 0; self.out.extend_from_slice(b); if self.none || self.out.len() > 16384 || self.line && b.contains(&b'\n') { return self.flush() == 0 } true }
    fn more(&mut self) -> bool { if self.at < self.inp.len() { return true } if !self.out.is_empty() { self.flush(); } self.inp.resize(16384, 0); self.at = 0; let n = os::read(self.fd, self.inp.as_mut_ptr(), 16384); self.inp.truncate(n.max(0) as usize); if n < 0 { self.bad = true } if n == 0 { self.end = true } n > 0 }
    fn byte(&mut self) -> i32 { if !self.more() { return -1 } self.at += 1; self.inp[self.at - 1] as i32 }
}
pub fn flush() { for f in ALL.lock().unwrap().iter() { unsafe { of(*f) }.flush(); } }
extern "sysv64" fn fopen(p: S, m: S) -> usize {
    let m = bytes(m); let plus = m.contains(&b'+');
    let f = match m.first() { Some(b'r') => if plus { 2 } else { 0 }, Some(b'w') => 0x600 | if plus { 2 } else { 1 }, Some(b'a') => 0x208 | if plus { 2 } else { 1 }, _ => { c::fail(22); return 0 } } | if m.contains(&b'x') { 0x800 } else { 0 };
    let fd = os::open_at(&string(p), f, 0o666); if fd < 0 { 0 } else { fresh(fd) }
}
extern "sysv64" fn fdopen(fd: i32, _: S) -> usize { fresh(fd) }
extern "sysv64" fn freopen(p: S, m: S, f: usize) -> usize { let g = fopen(p, m); if g == 0 { return 0 } unsafe { let fd = of(g).fd; let mut o = of(f); o.flush(); os::close(o.fd); o.fd = fd; o.inp.clear(); o.at = 0 } f }
extern "sysv64" fn tmpfile() -> usize { let mut b = *b"/tmp/ferry.XXXXXXXX\0"; let f: extern "sysv64" fn(*mut u8) -> i32 = unsafe { std::mem::transmute(crate::find("_mkstemp").unwrap()) }; let fd = f(b.as_mut_ptr()); if fd < 0 { 0 } else { fresh(fd) } }
extern "sysv64" fn fclose(f: usize) -> i32 { let r = { let mut s = unsafe { of(f) }; let r = s.flush(); os::close(s.fd); r }; ALL.lock().unwrap().retain(|x| *x != f); if unsafe { !(*(&raw const STD)).contains(&f) } { unsafe { drop(Box::from_raw(f as *mut Stream)) } } r }
extern "sysv64" fn fflush(f: usize) -> i32 { if f == 0 { flush(); 0 } else { unsafe { of(f) }.flush() } }
pub extern "sysv64" fn fwrite(b: *const u8, w: usize, n: usize, f: usize) -> usize { if w * n == 0 { return 0 } if unsafe { of(f) }.put(unsafe { std::slice::from_raw_parts(b, w * n) }) { n } else { 0 } }
extern "sysv64" fn fread(b: *mut u8, w: usize, n: usize, f: usize) -> usize {
    if w * n == 0 { return 0 }
    let mut s = unsafe { of(f) }; let mut k = 0;
    while k < w * n && s.more() { let m = (w * n - k).min(s.inp.len() - s.at); unsafe { std::ptr::copy_nonoverlapping(s.inp[s.at..].as_ptr(), b.add(k), m) } s.at += m; k += m }
    k / w
}
extern "sysv64" fn fgets(b: *mut u8, n: i32, f: usize) -> *mut u8 { let mut s = unsafe { of(f) }; let mut k = 0; while k + 1 < n as usize { let c = s.byte(); if c < 0 { break } unsafe { *b.add(k) = c as u8 } k += 1; if c == 10 { break } } if k == 0 { return std::ptr::null_mut() } unsafe { *b.add(k) = 0 } b }
extern "sysv64" fn getdelim(l: *mut *mut u8, n: *mut usize, d: i32, f: usize) -> i64 { let mut v = vec![]; { let mut s = unsafe { of(f) }; loop { let c = s.byte(); if c < 0 { break } v.push(c as u8); if c == d { break } } } if v.is_empty() { return -1 } unsafe { if (*l).is_null() || *n < v.len() + 1 { *l = c::realloc(*l, v.len() + 1); *n = v.len() + 1 } put(*l, *n, &v) } v.len() as i64 }
extern "sysv64" fn getline(l: *mut *mut u8, n: *mut usize, f: usize) -> i64 { getdelim(l, n, 10, f) }
extern "sysv64" fn fgetc(f: usize) -> i32 { unsafe { of(f) }.byte() }
extern "sysv64" fn fscanf_(r: *const u64, va: &mut c::Va) -> i32 { unsafe { vfscanf(*r as usize, *r.add(1) as c::S, va) } }
open_end!(fscanf, fscanf_, 2);
/// Takes in line after line until what was asked for ends before they do; the rest is given back.
extern "sysv64" fn vfscanf(f: usize, t: c::S, va: &mut c::Va) -> i32 {
    let mut b = vec![];
    loop {
        let n0 = b.len(); loop { let c = fgetc(f); if c < 0 { break } b.push(c as u8); if c == 10 { break } }
        let s = std::ffi::CString::new(b.iter().take_while(|c| **c != 0).copied().collect::<Vec<u8>>()).unwrap(); let mut w = *va; let (n, at) = c::scan_to(s.as_ptr(), c::bytes(t), &mut w);
        if at >= b.len() && b.len() > n0 { continue }
        let left = b.split_off(at.min(b.len())); if !left.is_empty() { let mut s = unsafe { of(f) }; s.end = false; let i = s.at; let n = s.inp.len(); let rest = s.inp.split_off(i.min(n)); s.inp = left; s.inp.extend(rest); s.at = 0; }
        return n
    }
}
extern "sysv64" fn getchar() -> i32 { fgetc(unsafe { STD[0] }) }
extern "sysv64" fn ungetc(c: i32, f: usize) -> i32 { if c < 0 { return -1 } let mut s = unsafe { of(f) }; s.end = false; s.back = true; if s.at > 0 { s.at -= 1; let i = s.at; s.inp[i] = c as u8 } else { s.inp.insert(0, c as u8) } c }
extern "sysv64" fn fputc(c: i32, f: usize) -> i32 { if unsafe { of(f) }.put(&[c as u8]) { c & 255 } else { -1 } }
extern "sysv64" fn swbuf(c: i32, f: usize) -> i32 { unsafe { *((f + 12) as *mut i32) = 0 } fputc(c, f) }
extern "sysv64" fn putchar(c: i32) -> i32 { fputc(c, unsafe { STD[1] }) }
extern "sysv64" fn fputs(s: S, f: usize) -> i32 { if unsafe { of(f) }.put(bytes(s)) { 0 } else { -1 } }
extern "sysv64" fn puts(s: S) -> i32 { let mut b = bytes(s).to_vec(); b.push(10); if unsafe { of(STD[1]) }.put(&b) { 0 } else { -1 } }
extern "sysv64" fn feof(f: usize) -> i32 { unsafe { of(f) }.end as i32 }
extern "sysv64" fn ferror(f: usize) -> i32 { unsafe { of(f) }.bad as i32 }
extern "sysv64" fn clearerr(f: usize) { let mut s = unsafe { of(f) }; s.end = false; s.bad = false }
extern "sysv64" fn fileno(f: usize) -> i32 { unsafe { of(f) }.fd }
extern "sysv64" fn fseek(f: usize, at: i64, how: i32) -> i32 { let mut s = unsafe { of(f) }; s.flush(); let at = if how == 1 { at - (s.inp.len() - s.at) as i64 } else { at }; s.inp.clear(); s.at = 0; s.end = false; if os::lseek(s.fd, at, how) < 0 { -1 } else { 0 } }
extern "sysv64" fn ftell(f: usize) -> i64 { let s = unsafe { of(f) }; let p = os::lseek(s.fd, 0, 1); if p < 0 { p } else { p + s.out.len() as i64 - (s.inp.len() - s.at) as i64 } }
extern "sysv64" fn rewind(f: usize) { fseek(f, 0, 0); clearerr(f) }
extern "sysv64" fn setvbuf(f: usize, _: usize, m: i32, _: usize) -> i32 { let mut s = unsafe { of(f) }; s.none = m == 2; s.line = m == 1; 0 }
extern "sysv64" fn setbuf(f: usize, b: usize) { setvbuf(f, 0, if b == 0 { 2 } else { 0 }, 0); }
extern "sysv64" fn nothing(_: usize) -> i32 { 0 }
extern "sysv64" fn perror(s: S) { let e: extern "sysv64" fn(i32) -> S = unsafe { std::mem::transmute(crate::find("_strerror").unwrap()) }; let t = string(e(c::errno())); let s = string(s); let l = if s.is_empty() { format!("{t}\n") } else { format!("{s}: {t}\n") }; unsafe { of(STD[2]) }.put(l.as_bytes()); }
fn print(f: usize, s: S, va: &mut Va) -> i32 { let b = form(bytes(s), va); if b.is_empty() || unsafe { of(f) }.put(&b) { b.len() as i32 } else { -1 } }
extern "sysv64" fn printf_(r: *const u64, va: &mut Va) -> i32 { unsafe { print(STD[1], *r as S, va) } }
extern "sysv64" fn fprintf_(r: *const u64, va: &mut Va) -> i32 { unsafe { print(*r as usize, *r.add(1) as S, va) } }
extern "sysv64" fn printf_chk_(r: *const u64, va: &mut Va) -> i32 { unsafe { print(STD[1], *r.add(1) as S, va) } }
extern "sysv64" fn fprintf_chk_(r: *const u64, va: &mut Va) -> i32 { unsafe { print(*r as usize, *r.add(2) as S, va) } }
extern "sysv64" fn dprintf_(r: *const u64, va: &mut Va) -> i32 { unsafe { let b = form(bytes(*r.add(1) as S), va); os::write(*r as i32, b.as_ptr(), b.len()) as i32 } }
open_end!(printf, printf_, 1); open_end!(fprintf, fprintf_, 2); open_end!(printf_chk, printf_chk_, 2); open_end!(fprintf_chk, fprintf_chk_, 3); open_end!(dprintf, dprintf_, 2);
extern "sysv64" fn vprintf(s: S, va: &mut Va) -> i32 { print(unsafe { STD[1] }, s, va) }
extern "sysv64" fn vfprintf(f: usize, s: S, va: &mut Va) -> i32 { print(f, s, va) }
pub fn all() -> Vec<T> { vec![table! {
    "_fopen" => fopen, "_fopen$DARWIN_EXTSN" => fopen, "_fdopen" => fdopen, "_fdopen$DARWIN_EXTSN" => fdopen, "_freopen" => freopen, "_tmpfile" => tmpfile, "_fclose" => fclose, "_fflush" => fflush, "_fwrite" => fwrite, "_fwrite$UNIX2003" => fwrite, "_fread" => fread, "_fgets" => fgets, "_getline" => getline, "_getdelim" => getdelim, "_fscanf" => fscanf, "_vfscanf" => vfscanf, "_fgetc" => fgetc, "_getc" => fgetc, "_getc_unlocked" => fgetc, "_getchar" => getchar, "_ungetc" => ungetc, "_fputc" => fputc, "_putc" => fputc, "_putc_unlocked" => fputc, "___swbuf" => swbuf, "_putchar" => putchar, "_putchar_unlocked" => putchar, "_fputs" => fputs, "_fputs$UNIX2003" => fputs, "_puts" => puts,
    "_feof" => feof, "_ferror" => ferror, "_clearerr" => clearerr, "_fileno" => fileno, "_fseek" => fseek, "_fseeko" => fseek, "_ftell" => ftell, "_ftello" => ftell, "_rewind" => rewind, "_setvbuf" => setvbuf, "_setbuf" => setbuf, "_setlinebuf" => nothing, "_flockfile" => nothing, "_funlockfile" => nothing, "_perror" => perror,
    "_printf" => printf, "_fprintf" => fprintf, "___printf_chk" => printf_chk, "___fprintf_chk" => fprintf_chk, "_dprintf" => dprintf, "_vprintf" => vprintf, "_vfprintf" => vfprintf,
}] }
