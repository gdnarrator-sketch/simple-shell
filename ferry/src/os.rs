//! What a program asks of the system itself: files, folders, time, its surroundings, other programs.
use crate::c::{self, P, S, T, fail, no, put, string};
use crate::path;
use crate::{net, open_end, table};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, atomic::{AtomicI32, Ordering::*}};

// ---- open things, under macOS' small numbers
pub struct Open { pub f: File, pub path: PathBuf, pub dir: bool, pub rnd: bool, pub flags: AtomicI32 }
static OPEN: Mutex<Vec<Option<Arc<Open>>>> = Mutex::new(vec![]);
pub fn add(o: Arc<Open>, from: usize) -> i32 {
    let mut v = OPEN.lock().unwrap();
    let i = (from..v.len()).find(|i| v[*i].is_none()).unwrap_or(v.len().max(from));
    if v.len() <= i { v.resize(i + 1, None) }
    v[i] = Some(o);
    SHUT.lock().unwrap().remove(&(i as i32));
    i as i32
}
/// The numbers that other programs are not to get.
pub static SHUT: Mutex<std::collections::BTreeSet<i32>> = Mutex::new(std::collections::BTreeSet::new());
pub fn get(fd: i32) -> Option<Arc<Open>> { let r = OPEN.lock().unwrap().get(fd as usize).cloned().flatten(); if r.is_none() { fail(9); } r }
/// Marks a pipe that goes both ways.
pub const PAIR: i32 = 1 << 30;
/// All that is open, to keep or to put back.
pub fn files(back: Option<Vec<Option<Arc<Open>>>>) -> Vec<Option<Arc<Open>>> { let mut o = OPEN.lock().unwrap(); match back { Some(b) => std::mem::replace(&mut *o, b), None => o.clone() } }
pub fn of(f: File) -> Arc<Open> { Arc::new(Open { f, path: PathBuf::new(), dir: false, rnd: false, flags: AtomicI32::new(2) }) }
/// SimpleOS has no console of its own; where it was started from one, that one is used.
static GIVEN: Mutex<Vec<(usize, File)>> = Mutex::new(vec![]);
/// Puts down what the program that started us has handed over.
pub fn handed() { for (n, f) in std::mem::take(&mut *GIVEN.lock().unwrap()) { let mut v = OPEN.lock().unwrap(); if v.len() <= n { v.resize(n + 1, None) } v[n] = Some(of(f)) } }
pub fn console() {
    #[cfg(windows)] unsafe {
        #[link(name = "kernel32")] unsafe extern "system" { fn AttachConsole(p: u32) -> i32; fn GetStdHandle(n: i32) -> isize; fn SetStdHandle(n: i32, h: isize) -> i32; }
        use std::os::windows::io::IntoRawHandle;
        let need: Vec<i32> = [-10, -11, -12].into_iter().filter(|n| matches!(GetStdHandle(*n), 0 | -1)).collect();
        if need.is_empty() || AttachConsole(u32::MAX) == 0 { return }
        for n in need { if let Ok(f) = File::options().read(true).write(true).open(if n == -10 { "CONIN$" } else { "CONOUT$" }) { SetStdHandle(n, f.into_raw_handle() as isize); } }
    }
}
/// In, out and errors of our own process.
pub fn begin() {
    #[cfg(windows)] if let Ok(l) = std::env::var("FERRY_FDS") { use std::os::windows::io::FromRawHandle; unsafe { std::env::remove_var("FERRY_FDS") } GIVEN.lock().unwrap().extend(l.split(';').filter_map(|x| x.split_once(':')).filter_map(|(a, b)| Some((a.parse::<usize>().ok()?, unsafe { File::from_raw_handle(b.parse::<isize>().ok()? as *mut _) })))) }
    console();
    #[cfg(windows)] {
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        #[link(name = "kernel32")] unsafe extern "system" { fn SetConsoleOutputCP(c: u32) -> i32; fn GetConsoleMode(h: isize, m: *mut u32) -> i32; fn SetConsoleMode(h: isize, m: u32) -> i32; }
        for (i, h) in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()].into_iter().enumerate() {
            let mut m = 0;
            if h.is_null() || h as isize == -1 { add(of(File::options().read(true).write(true).open("NUL").unwrap()), i); continue }
            unsafe { SetConsoleOutputCP(65001); if i > 0 && GetConsoleMode(h as isize, &mut m) != 0 { SetConsoleMode(h as isize, m | 5); } }
            add(of(unsafe { File::from_raw_handle(h) }), i);
        }
    }
    #[cfg(unix)] { use std::os::fd::FromRawFd; for i in 0..3 { add(of(unsafe { File::from_raw_fd(i) }), i as usize); } }
    handed();
}
fn res<X>(r: std::io::Result<X>, f: impl FnOnce(X) -> i64) -> i64 { match r { Ok(x) => f(x), Err(e) => fail(no(&e)) as i64 } }
fn ok(r: std::io::Result<()>) -> i32 { res(r, |_| 0) as i32 }
pub fn is_open(fd: i32) -> bool { usize::try_from(fd).is_ok_and(|i| OPEN.lock().unwrap().get(i).is_some_and(|o| o.is_some())) || (0..3).contains(&fd) }
pub fn open_at(p: &str, fl: i32, mode: u32) -> i32 { let n = open_in(p, fl, mode); if n >= 0 && fl & 0x100_0000 != 0 { SHUT.lock().unwrap().insert(n); } n }
fn open_in(p: &str, fl: i32, mode: u32) -> i32 {
    let _ = mode;
    let at = path::host(p);
    if matches!(p, "/dev/urandom" | "/dev/random") && cfg!(windows) { let Ok(f) = File::open("NUL") else { return fail(2) }; return add(Arc::new(Open { f, path: at, dir: false, rnd: true, flags: AtomicI32::new(0) }), 0) }
    if p == "/dev/null" && cfg!(windows) { return match File::options().read(true).write(true).open("NUL") { Ok(f) => add(Arc::new(Open { f, path: at, dir: false, rnd: false, flags: AtomicI32::new(fl & 0xf) }), 0), Err(e) => fail(no(&e)) } }
    let (r, w) = (fl & 3 != 1, fl & 3 != 0);
    let mut o = File::options();
    o.read(r).write(w && fl & 8 == 0).append(w && fl & 8 != 0);
    if w { if fl & 0xa00 == 0xa00 { o.create_new(true); } else { o.create(fl & 0x200 != 0); } if fl & 0x400 != 0 && fl & 8 == 0 { o.truncate(true); } }
    #[cfg(windows)] { use std::os::windows::fs::OpenOptionsExt; o.share_mode(7).custom_flags(0x0200_0000 | if fl & 0x100 != 0 { 0x0020_0000 } else { 0 }); }
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; if w { o.mode(mode & 0o777); } }
    match o.open(&at) {
        Ok(f) => {
            let dir = f.metadata().is_ok_and(|m| m.is_dir());
            if dir && w { return fail(21) }
            if !dir && fl & 0x10_0000 != 0 { return fail(20) }
            add(Arc::new(Open { f, path: at, dir, rnd: false, flags: AtomicI32::new(fl & 0xf) }), 0)
        }
        Err(e) => fail(if w && at.is_dir() { 21 } else { no(&e) }),
    }
}
fn join(dir: i32, p: &str) -> String { if p.starts_with('/') || dir == -2 { return p.into() } let d = OPEN.lock().unwrap().get(dir as usize).cloned().flatten().map(|o| path::mac(&o.path)).unwrap_or_default(); format!("{d}/{p}") }
extern "sysv64" fn open_(r: *const u64, va: &mut c::Va) -> i32 { unsafe { let f = *r.add(1) as i32; open_at(&string(*r as S), f, if f & 0x200 != 0 { va.int() as u32 } else { 0 }) } }
extern "sysv64" fn openat_(r: *const u64, va: &mut c::Va) -> i32 { unsafe { let f = *r.add(2) as i32; open_at(&join(*r as i32, &string(*r.add(1) as S)), f, if f & 0x200 != 0 { va.int() as u32 } else { 0 }) } }
open_end!(open, open_, 2); open_end!(openat, openat_, 3);
pub extern "sysv64" fn close(fd: i32) -> i32 { if net::is(fd) { return net::close(fd) } if crate::port::close_list(fd) { return 0 } match OPEN.lock().unwrap().get_mut(fd as usize).and_then(Option::take) { Some(o) => { if fd < 3 && Arc::strong_count(&o) == 1 { std::mem::forget(o) } 0 } None => fail(9) } }
pub extern "sysv64" fn read(fd: i32, b: *mut u8, n: usize) -> i64 { if net::is(fd) { return net::recv(fd, b, n, 0) }
    let Some(o) = get(fd) else { return -1 };
    if o.dir { return fail(21) as i64 }
    let b = unsafe { std::slice::from_raw_parts_mut(b, n.min(1 << 30)) };
    if o.rnd { c::random(b); return b.len() as i64 }
    // a pipe that isn't to wait, or whose other direction is in use, is looked into first
    #[cfg(windows)] { let f = o.flags.load(Relaxed); if f & (4 | PAIR) != 0 && kind(&o.f) == 3 { let mut nap = 0; while ready(&o, 1) == 0 { if o.flags.load(Relaxed) & 4 != 0 { return fail(35) as i64 } std::thread::sleep(std::time::Duration::from_micros(if nap < 200 { 100 } else { 2000 })); nap += 1 } } }
    loop { match (&o.f).read(b) { Err(e) if e.raw_os_error() == Some(109) && cfg!(windows) => return 0, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} r => return res(r, |n| n as i64) } }
}
pub extern "sysv64" fn write(fd: i32, b: *const u8, n: usize) -> i64 { if net::is(fd) { return net::send(fd, b, n, 0) } let Some(o) = get(fd) else { return -1 }; let b = unsafe { std::slice::from_raw_parts(b, n.min(1 << 30)) }; res((&o.f).write(b).map_err(|e| { #[cfg(windows)] if kind(&o.f) == 3 { return std::io::ErrorKind::BrokenPipe.into() } e }), |n| n as i64) }
#[repr(C)]
pub struct Io { at: *mut u8, n: usize }
extern "sysv64" fn readv(fd: i32, v: *const Io, n: i32) -> i64 { let mut all = 0; for i in 0..n as usize { let v = unsafe { &*v.add(i) }; if v.n == 0 { continue } let k = read(fd, v.at, v.n); if k < 0 { return if all > 0 { all } else { -1 } } all += k; if (k as usize) < v.n { break } } all }
extern "sysv64" fn writev(fd: i32, v: *const Io, n: i32) -> i64 { let mut b = vec![]; for i in 0..n as usize { let v = unsafe { &*v.add(i) }; if v.n > 0 { b.extend_from_slice(unsafe { std::slice::from_raw_parts(v.at, v.n) }) } } write(fd, b.as_ptr(), b.len()) }
extern "sysv64" fn pread(fd: i32, b: *mut u8, n: usize, at: i64) -> i64 {
    let Some(o) = get(fd) else { return -1 };
    let b = unsafe { std::slice::from_raw_parts_mut(b, n.min(1 << 30)) };
    #[cfg(unix)] { use std::os::unix::fs::FileExt; res(o.f.read_at(b, at as u64), |n| n as i64) }
    // Windows moves the place in the file along with it; it is put back
    #[cfg(windows)] { use std::os::windows::fs::FileExt; let was = (&o.f).stream_position(); let r = o.f.seek_read(b, at as u64); if let Ok(w) = was { let _ = (&o.f).seek(SeekFrom::Start(w)); } match r { Err(e) if e.raw_os_error() == Some(38) => 0, r => res(r, |n| n as i64) } }
}
extern "sysv64" fn pwrite(fd: i32, b: *const u8, n: usize, at: i64) -> i64 {
    let Some(o) = get(fd) else { return -1 };
    let b = unsafe { std::slice::from_raw_parts(b, n.min(1 << 30)) };
    #[cfg(unix)] { use std::os::unix::fs::FileExt; res(o.f.write_at(b, at as u64), |n| n as i64) }
    #[cfg(windows)] { use std::os::windows::fs::FileExt; let was = (&o.f).stream_position(); let r = o.f.seek_write(b, at as u64); if let Ok(w) = was { let _ = (&o.f).seek(SeekFrom::Start(w)); } res(r, |n| n as i64) }
}
#[cfg(windows)]
fn kind(f: &File) -> u32 { use std::os::windows::io::AsRawHandle; #[link(name = "kernel32")] unsafe extern "system" { fn GetFileType(h: isize) -> u32; } unsafe { GetFileType(f.as_raw_handle() as isize) } }
pub extern "sysv64" fn lseek(fd: i32, at: i64, how: i32) -> i64 {
    let Some(o) = get(fd) else { return -1 };
    #[cfg(windows)] if kind(&o.f) != 1 { return fail(29) as i64 }
    res((&o.f).seek(match how { 0 => SeekFrom::Start(at as u64), 1 => SeekFrom::Current(at), _ => SeekFrom::End(at) }), |n| n as i64)
}
extern "sysv64" fn ftruncate(fd: i32, n: i64) -> i32 { get(fd).map_or(-1, |o| ok(o.f.set_len(n as u64))) }
extern "sysv64" fn truncate(p: S, n: i64) -> i32 { ok(File::options().write(true).open(path::host(&string(p))).and_then(|f| f.set_len(n as u64))) }
extern "sysv64" fn fsync(fd: i32) -> i32 { get(fd).map_or(-1, |o| { let _ = o.f.sync_all(); 0 }) }
extern "sysv64" fn dup(fd: i32) -> i32 { if let Some(n) = crate::port::dup_list(fd) { return n } get(fd).map_or(-1, |o| add(o, 0)) }
extern "sysv64" fn dup2(a: i32, b: i32) -> i32 { let Some(o) = get(a) else { return -1 }; if a == b { return b } SHUT.lock().unwrap().remove(&b); let mut v = OPEN.lock().unwrap(); if v.len() <= b as usize { v.resize(b as usize + 1, None) } if let Some(old) = v[b as usize].replace(o) && b < 3 { std::mem::forget(old) } b }
extern "sysv64" fn pipe(o: *mut i32) -> i32 {
    match std::io::pipe() {
        #[cfg(unix)] Ok((r, w)) => unsafe { *o = add(of(File::from(std::os::fd::OwnedFd::from(r))), 3); *o.add(1) = add(of(File::from(std::os::fd::OwnedFd::from(w))), 3); 0 },
        #[cfg(windows)] Ok((r, w)) => unsafe { *o = add(of(File::from(std::os::windows::io::OwnedHandle::from(r))), 3); *o.add(1) = add(of(File::from(std::os::windows::io::OwnedHandle::from(w))), 3); 0 },
        Err(e) => fail(no(&e)),
    }
}
pub extern "sysv64" fn isatty(fd: i32) -> i32 { use std::io::IsTerminal; get(fd).map_or(0, |o| if o.f.is_terminal() { 1 } else { fail(25); 0 }) }
extern "sysv64" fn fcntl_(r: *const u64, va: &mut c::Va) -> i32 {
    let (fd, cmd) = unsafe { (*r as i32, *r.add(1) as i32) };
    let a = va.int();
    if net::is(fd) { return net::fcntl(fd, cmd, a) }
    if crate::port::is_list(fd) { return if matches!(cmd, 0 | 67) { crate::port::dup_list(fd).unwrap_or(-1) } else { 0 } }
    let Some(o) = get(fd) else { return -1 };
    match cmd {
        0 | 67 => { let n = add(o, a as usize); if cmd == 67 { SHUT.lock().unwrap().insert(n); } n }
        1 => SHUT.lock().unwrap().contains(&fd) as i32, 2 => { let mut s = SHUT.lock().unwrap(); if a & 1 != 0 { s.insert(fd); } else { s.remove(&fd); } 0 }
        3 => o.flags.load(Relaxed) & !PAIR, 4 => { o.flags.store(a as i32 & !PAIR | o.flags.load(Relaxed) & PAIR, Relaxed); 0 }
        50 => { put(a as *mut u8, 1024, path::mac(&o.path).as_bytes()); 0 } // where is it
        7..=9 | 48 | 51 | 62 => 0,
        _ => fail(22),
    }
}
open_end!(fcntl, fcntl_, 2);
extern "sysv64" fn ioctl_(r: *const u64, va: &mut c::Va) -> i32 {
    let (fd, q) = unsafe { (*r as i32, *r.add(1)) };
    let a = va.int() as *mut u16;
    if net::is(fd) { if q as u32 == 0x8004_667e { net::soft(fd, unsafe { *(a as *const i32) } != 0) } return 0 }
    if get(fd).is_none() { return -1 }
    match q as u32 {
        0x4008_7468 => { if isatty(fd) == 0 { return -1 } let (w, h) = window(); unsafe { *a = h; *a.add(1) = w; *a.add(2) = 0; *a.add(3) = 0 } 0 }
        0x2000_6601 | 0x2000_6602 | 0x8004_667e => 0,
        _ => fail(25),
    }
}
open_end!(ioctl, ioctl_, 2);
/// How many letters fit into the window of the terminal.
pub fn window() -> (u16, u16) {
    #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn GetStdHandle(n: i32) -> isize; fn GetConsoleScreenBufferInfo(h: isize, o: *mut [i16; 11]) -> i32; }
        for n in [-11, -12] { let mut o = [0i16; 11]; if unsafe { GetConsoleScreenBufferInfo(GetStdHandle(n), &mut o) } != 0 { return ((o[7] - o[5] + 1) as u16, (o[8] - o[6] + 1) as u16) } } }
    (80, 24)
}
extern "sysv64" fn tcgetattr(fd: i32, t: *mut u8) -> i32 { if isatty(fd) == 0 { return -1 } unsafe { std::ptr::write_bytes(t, 0, 72); *(t.add(24) as *mut u64) = 0x5cb } 0 }
extern "sysv64" fn tcsetattr(_: i32, _: i32, _: P) -> i32 { 0 }

// ---- what a file is
#[derive(Default, Clone, Debug)]
pub struct Stat { pub dev: i32, pub mode: u16, pub links: u16, pub ino: u64, pub size: i64, pub times: [(i64, i64); 4], pub uid: u32, pub gid: u32 }
pub const UID: u32 = 501;
impl Stat {
    unsafe fn give(&self, o: *mut u8) { unsafe {
        std::ptr::write_bytes(o, 0, 144);
        *(o as *mut i32) = self.dev; *(o.add(4) as *mut u16) = self.mode; *(o.add(6) as *mut u16) = self.links; *(o.add(8) as *mut u64) = self.ino; *(o.add(16) as *mut u32) = self.uid; *(o.add(20) as *mut u32) = self.gid;
        for (i, t) in self.times.iter().enumerate() { *(o.add(32 + i * 16) as *mut (i64, i64)) = *t }
        *(o.add(96) as *mut i64) = self.size; *(o.add(104) as *mut i64) = (self.size + 511) / 512; *(o.add(112) as *mut i32) = 4096;
    } }
}
#[cfg(unix)]
pub fn stat_of(p: &Path, follow: bool) -> std::io::Result<Stat> { Ok(from(&if follow { fs::metadata(p)? } else { fs::symlink_metadata(p)? })) }
#[cfg(unix)]
fn stat_fd(o: &Open) -> std::io::Result<Stat> { Ok(from(&o.f.metadata()?)) }
#[cfg(unix)]
fn from(m: &fs::Metadata) -> Stat { use std::os::unix::fs::MetadataExt; Stat { dev: m.dev() as i32, mode: m.mode() as u16, links: m.nlink() as u16, ino: m.ino(), size: m.size() as i64, times: [(m.atime(), m.atime_nsec()), (m.mtime(), m.mtime_nsec()), (m.ctime(), m.ctime_nsec()), (m.ctime(), m.ctime_nsec())], uid: m.uid(), gid: m.gid() } }
#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    #[repr(C)] #[derive(Default)]
    struct Info { attr: u32, made: [u32; 2], seen: [u32; 2], changed: [u32; 2], vol: u32, size: [u32; 2], links: u32, id: [u32; 2] }
    #[link(name = "kernel32")] unsafe extern "system" { fn GetFileInformationByHandle(h: isize, i: *mut Info) -> i32; }
    pub fn runs(p: &Path) -> bool { p.extension().is_some_and(|e| ["exe", "bat", "cmd", "com"].iter().any(|x| e.eq_ignore_ascii_case(x))) || File::open(p).is_ok_and(|mut f| { let mut b = [0; 4]; f.read_exact(&mut b).is_ok() && (b == [0xcf, 0xfa, 0xed, 0xfe] || b == [0xca, 0xfe, 0xba, 0xbe] || &b[..2] == b"#!") }) }
    pub fn stat_of(p: &Path, follow: bool) -> std::io::Result<Stat> {
        if p.as_os_str().eq_ignore_ascii_case("nul") { return Ok(Stat { mode: 0o20666, links: 1, uid: 0, ..Default::default() }) }
        let f = File::options().access_mode(0x80).share_mode(7).custom_flags(0x0200_0000 | if follow { 0 } else { 0x0020_0000 }).open(p)?;
        let mut s = ask(&f, p)?;
        if !follow && f.metadata().is_ok_and(|m| m.is_symlink()) { s.mode = 0o120777; s.size = fs::read_link(p).map_or(0, |t| path::mac(&t).len()) as i64 }
        Ok(s)
    }
    fn ask(f: &File, p: &Path) -> std::io::Result<Stat> {
        let mut i = Info::default();
        if unsafe { GetFileInformationByHandle(f.as_raw_handle() as isize, &mut i) } == 0 { return Err(std::io::Error::last_os_error()) }
        let t = |t: [u32; 2]| { let v = (t[1] as i64) << 32 | t[0] as i64; (v / 10_000_000 - 11_644_473_600, v % 10_000_000 * 100) };
        let dir = i.attr & 16 != 0;
        let mode = if dir { 0o40755 } else if runs(p) { 0o100755 } else { 0o100644 } & if i.attr & 1 != 0 && !dir { !0o222 } else { !0 };
        Ok(Stat { dev: i.vol as i32, mode, links: i.links as u16, ino: (i.id[0] as u64) << 32 | i.id[1] as u64, size: if dir { 64 } else { ((i.size[0] as u64) << 32 | i.size[1] as u64) as i64 }, times: [t(i.seen), t(i.changed), t(i.changed), t(i.made)], uid: UID, gid: 20 })
    }
    pub fn stat_fd(o: &Open) -> std::io::Result<Stat> { match kind(&o.f) { 1 => ask(&o.f, &o.path).or_else(|_| Ok(Stat { mode: 0o100644, links: 1, uid: UID, gid: 20, size: o.f.metadata().map_or(0, |m| m.len() as i64), ino: o.f.as_raw_handle() as u64, dev: -1, ..Default::default() })), k => Ok(Stat { mode: if k == 2 { 0o20620 } else { 0o10600 }, links: 1, uid: UID, gid: 20, ..Default::default() }) } }
}
#[cfg(windows)] pub use win::stat_of;
#[cfg(windows)] use win::stat_fd;
fn stat_to(r: std::io::Result<Stat>, o: *mut u8) -> i32 { res(r, |s| { unsafe { s.give(o) }; 0 }) as i32 }
extern "sysv64" fn stat(p: S, o: *mut u8) -> i32 { stat_to(stat_of(&path::host(&string(p)), true), o) }
extern "sysv64" fn lstat(p: S, o: *mut u8) -> i32 { stat_to(stat_of(&path::host(&string(p)), false), o) }
extern "sysv64" fn fstat(fd: i32, o: *mut u8) -> i32 { get(fd).map_or(-1, |f| stat_to(stat_fd(&f), o)) }
extern "sysv64" fn fstatat(d: i32, p: S, o: *mut u8, f: i32) -> i32 { stat_to(stat_of(&path::host(&join(d, &string(p))), f & 0x20 == 0), o) }
extern "sysv64" fn access(p: S, m: i32) -> i32 { match stat_of(&path::host(&string(p)), true) { Ok(s) => if m & 1 != 0 && s.mode & 0o111 == 0 || m & 2 != 0 && s.mode & 0o222 == 0 { fail(13) } else { 0 }, Err(e) => fail(no(&e)) } }
extern "sysv64" fn faccessat(d: i32, p: S, m: i32, _: i32) -> i32 { let s = std::ffi::CString::new(join(d, &string(p))).unwrap_or_default(); access(s.as_ptr(), m) }
extern "sysv64" fn chmod(p: S, m: u32) -> i32 { let p = path::host(&string(p)); ok(fs::metadata(&p).and_then(|d| { let mut a = d.permissions(); #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; a.set_mode(m) } #[cfg(windows)] a.set_readonly(m & 0o200 == 0); fs::set_permissions(&p, a) })) }
extern "sysv64" fn fchmod(fd: i32, _: u32) -> i32 { get(fd).map_or(-1, |_| 0) }
extern "sysv64" fn chown(p: S, _: u32, _: u32) -> i32 { if path::host(&string(p)).exists() { 0 } else { fail(2) } }
extern "sysv64" fn mkdir(p: S, _: u32) -> i32 { ok(fs::create_dir(path::host(&string(p)))) }
extern "sysv64" fn rmdir(p: S) -> i32 { ok(fs::remove_dir(path::host(&string(p)))) }
fn gone(p: &Path) -> std::io::Result<()> { if cfg!(windows) && fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink() && p.is_dir()) { fs::remove_dir(p) } else { fs::remove_file(p) } }
extern "sysv64" fn unlink(p: S) -> i32 { ok(gone(&path::host(&string(p)))) }
extern "sysv64" fn unlinkat(d: i32, p: S, f: i32) -> i32 { let p = path::host(&join(d, &string(p))); ok(if f & 0x80 != 0 { fs::remove_dir(p) } else { gone(&p) }) }
extern "sysv64" fn remove(p: S) -> i32 { let p = path::host(&string(p)); ok(if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) { fs::remove_dir(p) } else { gone(&p) }) }
extern "sysv64" fn rename(a: S, b: S) -> i32 { ok(fs::rename(path::host(&string(a)), path::host(&string(b)))) }
extern "sysv64" fn link(a: S, b: S) -> i32 { ok(fs::hard_link(path::host(&string(a)), path::host(&string(b)))) }
extern "sysv64" fn symlink(a: S, b: S) -> i32 {
    let (to, at) = (path::host(&string(a)), path::host(&string(b)));
    #[cfg(unix)] { ok(std::os::unix::fs::symlink(to, at)) }
    #[cfg(windows)] { let full = at.parent().map_or(to.clone(), |p| p.join(&to)); ok(if full.is_dir() { std::os::windows::fs::symlink_dir(to, at) } else { std::os::windows::fs::symlink_file(to, at) }) }
}
extern "sysv64" fn readlink(p: S, b: *mut u8, n: usize) -> i64 { res(fs::read_link(path::host(&string(p))), |t| { let s = path::mac(&t); let k = s.len().min(n); unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), b, k) }; k as i64 }) }
extern "sysv64" fn realpath(p: S, b: *mut u8) -> *mut u8 { match fs::canonicalize(path::host(&string(p))) { Ok(r) => { let s = path::mac(&r); let b = if b.is_null() { c::malloc(1024) } else { b }; put(b, 1024, s.as_bytes()); b } Err(e) => { fail(no(&e)); std::ptr::null_mut() } } }
extern "sysv64" fn getcwd(b: *mut u8, n: usize) -> *mut u8 { let Ok(d) = std::env::current_dir() else { fail(2); return std::ptr::null_mut() }; let s = path::mac(&d); let (b, n) = if b.is_null() { (c::malloc(s.len() + 1), s.len() + 1) } else { (b, n) }; if n <= s.len() { fail(34); return std::ptr::null_mut() } put(b, n, s.as_bytes()); b }
extern "sysv64" fn chdir(p: S) -> i32 { ok(std::env::set_current_dir(path::host(&string(p)))) }
extern "sysv64" fn utimes(p: S, t: *const [i64; 4]) -> i32 { let t = if t.is_null() { std::time::SystemTime::now() } else { let t = unsafe { &*t }; std::time::UNIX_EPOCH + std::time::Duration::new(t[2].max(0) as u64, (t[3] as i32 * 1000).max(0) as u32) }; ok(File::options().write(true).open(path::host(&string(p))).and_then(|f| f.set_modified(t))) }
extern "sysv64" fn futimens(fd: i32, t: *const [i64; 4]) -> i32 { let Some(o) = get(fd) else { return -1 }; let t = if t.is_null() { std::time::SystemTime::now() } else { let t = unsafe { &*t }; std::time::UNIX_EPOCH + std::time::Duration::new(t[2].max(0) as u64, t[3].max(0) as u32) }; ok(o.f.set_modified(t)) }
extern "sysv64" fn pathconf(_: S, n: i32) -> i64 { match n { 4 => 255, 5 => 1024, 1 => 32767, _ => fail(22) as i64 } }
extern "sysv64" fn umask(_: u32) -> u32 { 0o22 }
/// A file name with six signs of chance at its end, `n` signs before the very end.
fn made(p: *mut u8, tail: i32, dir: bool) -> i32 {
    let s = string(p as S);
    let end = s.len() - tail as usize;
    let from = s[..end].trim_end_matches('X').len();
    for _ in 0..100 {
        let mut r = vec![0; end - from]; c::random(&mut r);
        for (i, b) in r.iter().enumerate() { unsafe { *p.add(from + i) = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"[*b as usize % 62] } }
        let r = if dir { mkdir(p as S, 0o700) } else { open_at(&string(p as S), 0xa02, 0o600) };
        if r >= 0 || c::errno() != 17 { return r }
    }
    fail(17)
}
extern "sysv64" fn mkstemp(p: *mut u8) -> i32 { made(p, 0, false) }
extern "sysv64" fn mkstemps(p: *mut u8, n: i32) -> i32 { made(p, n, false) }
extern "sysv64" fn mkdtemp(p: *mut u8) -> *mut u8 { if made(p, 0, true) < 0 { std::ptr::null_mut() } else { p } }
extern "sysv64" fn dirname(p: S) -> S { let s = string(p); let t = s.trim_end_matches('/'); c::keep(match t.rfind('/') { None => if t.is_empty() && !s.is_empty() { "/" } else { "." }, Some(0) => "/", Some(i) => t[..i].trim_end_matches('/') }) }
extern "sysv64" fn basename(p: S) -> S { let s = string(p); let t = s.trim_end_matches('/'); c::keep(if t.is_empty() { if s.is_empty() { "." } else { "/" } } else { t.rsplit('/').next().unwrap() }) }

// ---- folders
#[repr(C)]
struct Dir { fd: i32, at: usize, all: Vec<(String, u8)>, buf: [u64; 131] }
fn list(p: &Path) -> std::io::Result<Vec<(String, u8)>> {
    let mut v = vec![(".".into(), 4), ("..".into(), 4)];
    for e in fs::read_dir(p)? { let Ok(e) = e else { continue }; let k = e.file_type().map_or(0, |t| if t.is_dir() { 4 } else if t.is_symlink() { 10 } else if t.is_file() { 8 } else { 0 }); v.push((path::mac(Path::new(&e.file_name())), k)) }
    Ok(v)
}
extern "sysv64" fn opendir(p: S) -> usize { let p = string(p); let fd = open_at(&p, 0x10_0000, 0); if fd < 0 { return 0 } fdopendir(fd) }
extern "sysv64" fn fdopendir(fd: i32) -> usize { let Some(o) = get(fd) else { return 0 }; match list(&o.path) { Ok(all) => Box::into_raw(Box::new(Dir { fd, at: 0, all, buf: [0; 131] })) as usize, Err(e) => { close(fd); fail(no(&e)); 0 } } }
unsafe fn entry(d: &mut Dir, o: *mut u8) -> bool { unsafe {
    let Some((n, k)) = d.all.get(d.at) else { return false };
    d.at += 1;
    let ino = { let mut h = 0xcbf2_9ce4_8422_2325u64; for b in n.bytes() { h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3) } h | 1 };
    *(o as *mut u64) = ino; *(o.add(8) as *mut u64) = d.at as u64; *(o.add(16) as *mut u16) = 1048; *(o.add(18) as *mut u16) = n.len() as u16; *o.add(20) = *k;
    put(o.add(21), 1024, n.as_bytes());
    true
} }
extern "sysv64" fn readdir(d: &mut Dir) -> *mut u8 { let b = d.buf.as_mut_ptr() as *mut u8; if unsafe { entry(d, b) } { b } else { std::ptr::null_mut() } }
extern "sysv64" fn readdir_r(d: &mut Dir, o: *mut u8, r: *mut *mut u8) -> i32 { unsafe { *r = if entry(d, o) { o } else { std::ptr::null_mut() } } 0 }
extern "sysv64" fn closedir(d: *mut Dir) -> i32 { let d = unsafe { Box::from_raw(d) }; close(d.fd) }
extern "sysv64" fn rewinddir(d: &mut Dir) { if let Some(o) = get(d.fd) && let Ok(l) = list(&o.path) { d.all = l } d.at = 0 }
extern "sysv64" fn dirfd(d: &Dir) -> i32 { d.fd }

// ---- memory with a file in it
static MAPS: Mutex<Vec<(usize, usize)>> = Mutex::new(vec![]);
extern "sysv64" fn mmap(at: usize, n: usize, p: i32, fl: i32, fd: i32, off: i64) -> usize {
    use crate::mem::{self, May};
    if n == 0 { fail(22); return usize::MAX }
    let (len, may) = (mem::up(n), May::of(p));
    let anon = fl & 0x1000 != 0;
    if fl & 0x10 != 0 && MAPS.lock().unwrap().iter().any(|m| at >= m.0 && at + len <= m.0 + m.1) { // laid over what is there already
        if p == 0 && anon { mem::allow(at, len, may); return at }
        mem::allow(at, len, May::RW);
        unsafe { std::ptr::write_bytes(at as *mut u8, 0, len) }
        if !anon && fill(at, n, fd, off) < 0 { return usize::MAX }
        mem::allow(at, len, may);
        return at
    }
    if fl & 0x10 != 0 { if anon { return at } fail(12); return usize::MAX } // a page to guard the stack: ours is guarded already
    let Some(a) = mem::take(0, len, if anon { may } else { May::RW }) else { fail(12); return usize::MAX };
    if !anon { if fill(a, n, fd, off) < 0 { mem::free(a, len, true); return usize::MAX } if may != May::RW { mem::allow(a, len, may); } }
    MAPS.lock().unwrap().push((a, len));
    a
}
fn fill(a: usize, n: usize, fd: i32, off: i64) -> i32 { let mut k = 0; while k < n { let r = pread(fd, (a + k) as *mut u8, n - k, off + k as i64); if r < 0 { return -1 } if r == 0 { break } k += r as usize } 0 }
extern "sysv64" fn munmap(a: usize, n: usize) -> i32 {
    let n = crate::mem::up(n);
    let mut m = MAPS.lock().unwrap();
    if let Some(i) = m.iter().position(|m| m.0 == a && m.1 == n) { m.swap_remove(i); crate::mem::free(a, n, true) } else if m.iter().any(|m| a >= m.0 && a + n <= m.0 + m.1) { crate::mem::free(a, n, false) }
    0
}
extern "sysv64" fn mprotect(a: usize, n: usize, p: i32) -> i32 { if p == 0 && !MAPS.lock().unwrap().iter().any(|m| a >= m.0 && a < m.0 + m.1) { return 0 } if crate::mem::allow(a & !4095, crate::mem::up(n + (a & 4095)), crate::mem::May::of(p)) { 0 } else { fail(13) } }
extern "sysv64" fn madvise(_: usize, _: usize, _: i32) -> i32 { 0 }

// ---- time
fn now() -> std::time::Duration { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default() }
pub fn ticks() -> u64 { static T0: OnceLock<std::time::Instant> = OnceLock::new(); T0.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64 + 3_600_000_000_000 }
extern "sysv64" fn clock_gettime(c: i32, o: *mut [i64; 2]) -> i32 { let n = match c { 0 => now().as_nanos() as u64, 12 | 16 => { let u = used(false); ((u.0 + u.1) * 1000) as u64 } _ => ticks() }; unsafe { *o = [(n / 1_000_000_000) as i64, (n % 1_000_000_000) as i64] } 0 }
extern "sysv64" fn clock_gettime_nsec(c: i32) -> u64 { let mut o = [0; 2]; clock_gettime(c, &mut o); o[0] as u64 * 1_000_000_000 + o[1] as u64 }
extern "sysv64" fn clock_getres(_: i32, o: *mut [i64; 2]) -> i32 { unsafe { *o = [0, 1000] } 0 }
extern "sysv64" fn clock() -> u64 { let u = used(false); (u.0 + u.1) as u64 }
extern "sysv64" fn gettimeofday(o: *mut i64, _: P) -> i32 { let n = now(); unsafe { *o = n.as_secs() as i64; *(o.add(1) as *mut i32) = n.subsec_micros() as i32 } 0 }
extern "sysv64" fn time(o: *mut i64) -> i64 { let n = now().as_secs() as i64; if !o.is_null() { unsafe { *o = n } } n }
extern "sysv64" fn mach_absolute_time() -> u64 { ticks() }
extern "sysv64" fn mach_timebase_info(o: *mut [u32; 2]) -> i32 { unsafe { *o = [1, 1] } 0 }
extern "sysv64" fn nanosleep(a: *const [i64; 2], b: *mut [i64; 2]) -> i32 { let a = unsafe { *a }; std::thread::sleep(std::time::Duration::new(a[0].max(0) as u64, a[1].max(0) as u32)); if !b.is_null() { unsafe { *b = [0, 0] } } 0 }
extern "sysv64" fn usleep(n: u32) -> i32 { std::thread::sleep(std::time::Duration::from_micros(n as u64)); 0 }
extern "sysv64" fn sleep(n: u32) -> u32 { std::thread::sleep(std::time::Duration::from_secs(n as u64)); 0 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct Tm { sec: i32, min: i32, hour: i32, day: i32, mon: i32, year: i32, wday: i32, yday: i32, dst: i32, off: i64, zone: usize }
pub fn days(y: i64, m: i64, d: i64) -> i64 { let y = if m <= 2 { y - 1 } else { y }; let e = y.div_euclid(400); let yoe = y - e * 400; let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468 }
pub fn date(z: i64) -> (i64, i64, i64) { let z = z + 719468; let e = z.div_euclid(146097); let doe = z - e * 146097; let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 }; (yoe + e * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1) }
fn split(t: i64, off: i64, zone: &str, dst: bool) -> Tm { let l = t + off; let (d, s) = (l.div_euclid(86400), l.rem_euclid(86400)); let (y, m, dd) = date(d); Tm { sec: (s % 60) as i32, min: (s / 60 % 60) as i32, hour: (s / 3600) as i32, day: dd as i32, mon: m as i32 - 1, year: (y - 1900) as i32, wday: (d + 4).rem_euclid(7) as i32, yday: (d - days(y, 1, 1)) as i32, dst: dst as i32, off, zone: c::keep(zone) as usize } }
fn join_t(t: &Tm) -> i64 { let (y, m) = (t.year as i64 + 1900 + (t.mon as i64).div_euclid(12), (t.mon as i64).rem_euclid(12)); days(y, m + 1, 1) * 86400 + (t.day as i64 - 1) * 86400 + t.hour as i64 * 3600 + t.min as i64 * 60 + t.sec as i64 }
/// How far the clock on the wall is from UTC at that moment.
pub fn zone(t: i64) -> (i64, bool) {
    #[cfg(windows)] {
        #[link(name = "kernel32")] unsafe extern "system" { fn FileTimeToSystemTime(f: *const i64, s: *mut [u16; 8]) -> i32; fn SystemTimeToTzSpecificLocalTime(z: usize, a: *const [u16; 8], b: *mut [u16; 8]) -> i32; fn SystemTimeToFileTime(s: *const [u16; 8], f: *mut i64) -> i32; fn GetTimeZoneInformation(z: *mut [i32; 43]) -> u32; }
        let f = (t + 11_644_473_600) * 10_000_000; let (mut a, mut b, mut g, mut z) = ([0; 8], [0; 8], 0i64, [0i32; 43]);
        unsafe { if FileTimeToSystemTime(&f, &mut a) != 0 && SystemTimeToTzSpecificLocalTime(0, &a, &mut b) != 0 && SystemTimeToFileTime(&b, &mut g) != 0 { let off = (g - f) / 10_000_000; GetTimeZoneInformation(&mut z); return (off, off != -60 * (z[0] as i64 + z[21] as i64)) } }
    }
    let _ = t; (0, false)
}
fn zone_name(off: i64) -> String { if off == 0 { "UTC".into() } else { format!("{}{:02}{}", if off < 0 { '-' } else { '+' }, off.abs() / 3600, if off % 3600 != 0 { format!("{:02}", off.abs() / 60 % 60) } else { String::new() }) } }
extern "sysv64" fn gmtime_r(t: *const i64, o: *mut Tm) -> *mut Tm { unsafe { *o = split(*t, 0, "UTC", false) } o }
extern "sysv64" fn localtime_r(t: *const i64, o: *mut Tm) -> *mut Tm { unsafe { let (off, dst) = zone(*t); *o = split(*t, off, &zone_name(off), dst) } o }
thread_local! { static TM: std::cell::UnsafeCell<Tm> = Default::default(); }
extern "sysv64" fn gmtime(t: *const i64) -> *mut Tm { TM.with(|m| gmtime_r(t, m.get())) }
extern "sysv64" fn localtime(t: *const i64) -> *mut Tm { TM.with(|m| localtime_r(t, m.get())) }
extern "sysv64" fn timegm(t: *mut Tm) -> i64 { unsafe { let v = join_t(&*t); *t = split(v, 0, "UTC", false); v } }
extern "sysv64" fn mktime(t: *mut Tm) -> i64 { unsafe { let l = join_t(&*t); let v = l - zone(l - zone(l).0).0; localtime_r(&v, t); v } }
extern "sysv64" fn difftime(a: i64, b: i64) -> f64 { (a - b) as f64 }
extern "sysv64" fn tzset() {}
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
fn week(t: &Tm) -> (i32, i32) { let y = t.year + 1900; let w = (t.yday - (t.wday + 6) % 7 + 10) / 7; let long = |y: i32| { let p = |y: i32| (y + y / 4 - y / 100 + y / 400) % 7; if p(y) == 4 || p(y - 1) == 3 { 53 } else { 52 } }; if w < 1 { (y - 1, long(y - 1)) } else if w > long(y) { (y + 1, 1) } else { (y, w) } }
pub fn tell(f: &str, t: &Tm) -> String {
    let mut o = String::new();
    let mut i = f.chars();
    while let Some(ch) = i.next() {
        if ch != '%' { o.push(ch); continue }
        let mut c = i.next().unwrap_or('%'); let mut pad = None;
        if matches!(c, '-' | '_' | '0') { pad = Some(c); c = i.next().unwrap_or('%') }
        if matches!(c, 'E' | 'O') { c = i.next().unwrap_or('%') }
        let n = |v: i32, w: usize, p: char| match pad.unwrap_or(p) { '-' => v.to_string(), '_' | ' ' => format!("{v:w$}"), _ => format!("{v:0w$}") };
        let h = (t.hour + 11) % 12 + 1;
        o += &match c {
            'a' => DAYS[t.wday.rem_euclid(7) as usize][..3].into(), 'A' => DAYS[t.wday.rem_euclid(7) as usize].into(), 'b' | 'h' => MONTHS[t.mon.rem_euclid(12) as usize][..3].into(), 'B' => MONTHS[t.mon.rem_euclid(12) as usize].into(),
            'c' => tell("%a %b %e %H:%M:%S %Y", t), 'C' => n((t.year + 1900) / 100, 2, '0'), 'd' => n(t.day, 2, '0'), 'D' | 'x' => tell("%m/%d/%y", t), 'e' => n(t.day, 2, ' '), 'F' => tell("%Y-%m-%d", t), 'g' => n(week(t).0 % 100, 2, '0'), 'G' => week(t).0.to_string(),
            'H' => n(t.hour, 2, '0'), 'I' => n(h, 2, '0'), 'j' => n(t.yday + 1, 3, '0'), 'k' => n(t.hour, 2, ' '), 'l' => n(h, 2, ' '), 'm' => n(t.mon + 1, 2, '0'), 'M' => n(t.min, 2, '0'), 'n' => "\n".into(), 'p' => if t.hour < 12 { "AM" } else { "PM" }.into(), 'r' => tell("%I:%M:%S %p", t), 'R' => tell("%H:%M", t), 's' => (join_t(t) - t.off).to_string(),
            'S' => n(t.sec, 2, '0'), 't' => "\t".into(), 'T' | 'X' => tell("%H:%M:%S", t), 'u' => ((t.wday + 6) % 7 + 1).to_string(), 'U' => n((t.yday + 7 - t.wday) / 7, 2, '0'), 'V' => n(week(t).1, 2, '0'), 'v' => tell("%e-%b-%Y", t), 'w' => t.wday.to_string(), 'W' => n((t.yday + 7 - (t.wday + 6) % 7) / 7, 2, '0'), 'y' => n(t.year.rem_euclid(100), 2, '0'), 'Y' => (t.year + 1900).to_string(),
            'z' => format!("{}{:02}{:02}", if t.off < 0 { '-' } else { '+' }, t.off.abs() / 3600, t.off.abs() / 60 % 60), 'Z' => if t.zone == 0 { String::new() } else { string(t.zone as S) }, '+' => tell("%a %b %e %H:%M:%S %Z %Y", t), c => c.to_string(),
        }
    }
    o
}
extern "sysv64" fn strftime(b: *mut u8, n: usize, f: S, t: &Tm) -> usize { let s = tell(&string(f), t); if s.len() >= n { return 0 } put(b, n, s.as_bytes()); s.len() }
fn parse_t(b: &[u8], mut at: usize, f: &[u8], t: &mut Tm, pm: &mut i32) -> Option<usize> {
    let blank = |at: &mut usize| while b.get(*at).is_some_and(|c| c.is_ascii_whitespace()) { *at += 1 };
    let mut i = 0;
    while i < f.len() {
        if f[i].is_ascii_whitespace() { blank(&mut at); i += 1; continue }
        if f[i] != b'%' { if b.get(at) != Some(&f[i]) { return None } at += 1; i += 1; continue }
        i += 1; while matches!(f.get(i), Some(b'E' | b'O' | b'-')) { i += 1 }
        let c = *f.get(i)?; i += 1;
        let num = |at: &mut usize, w: usize| -> Option<i64> { blank(at); let s = *at; while *at < s + w && b.get(*at).is_some_and(|c| c.is_ascii_digit()) { *at += 1 } std::str::from_utf8(&b[s..*at]).ok()?.parse().ok() };
        let name = |at: &mut usize, l: &[&str]| -> Option<i32> { let r = String::from_utf8_lossy(&b[(*at).min(b.len())..]).to_lowercase(); l.iter().position(|n| { let n = n.to_lowercase(); if r.starts_with(&n) { *at += n.len(); true } else if r.starts_with(&n[..3]) { *at += 3; true } else { false } }).map(|i| i as i32) };
        match c {
            b'Y' => t.year = num(&mut at, 4)? as i32 - 1900, b'y' => { let y = num(&mut at, 2)? as i32; t.year = if y < 69 { y + 100 } else { y } }
            b'm' => t.mon = num(&mut at, 2)? as i32 - 1, b'd' | b'e' => t.day = num(&mut at, 2)? as i32, b'H' | b'k' => t.hour = num(&mut at, 2)? as i32, b'I' | b'l' => t.hour = num(&mut at, 2)? as i32 % 12, b'M' => t.min = num(&mut at, 2)? as i32, b'S' => t.sec = num(&mut at, 2)? as i32, b'j' => t.yday = num(&mut at, 3)? as i32 - 1,
            b'a' | b'A' => t.wday = name(&mut at, &DAYS)?, b'b' | b'B' | b'h' => t.mon = name(&mut at, &MONTHS)?, b'p' => { *pm = name_ap(b, at)?; at += 2 }
            b's' => { let v = num(&mut at, 20)?; *t = split(v, 0, "UTC", false) }
            b'Z' => while b.get(at).is_some_and(|c| c.is_ascii_alphabetic()) { at += 1 },
            b'z' => { blank(&mut at); if b.get(at) == Some(&b'Z') { at += 1; t.off = 0 } else { let s = match b.get(at)? { b'-' => -1, b'+' => 1, _ => return None }; at += 1; let h = num(&mut at, 2)?; if b.get(at) == Some(&b':') { at += 1 } let m = num(&mut at, 2).unwrap_or(0); t.off = s * (h * 3600 + m * 60) } }
            b'T' => at = parse_t(b, at, b"%H:%M:%S", t, pm)?, b'D' | b'x' => at = parse_t(b, at, b"%m/%d/%y", t, pm)?, b'F' => at = parse_t(b, at, b"%Y-%m-%d", t, pm)?, b'R' => at = parse_t(b, at, b"%H:%M", t, pm)?, b'c' => at = parse_t(b, at, b"%a %b %e %H:%M:%S %Y", t, pm)?, b'X' => at = parse_t(b, at, b"%H:%M:%S", t, pm)?,
            b'n' | b't' => blank(&mut at), b'%' => { if b.get(at) != Some(&b'%') { return None } at += 1 } _ => return None,
        }
    }
    Some(at)
}
fn name_ap(b: &[u8], at: usize) -> Option<i32> { match b.get(at..at + 2)?.to_ascii_lowercase().as_slice() { b"am" => Some(0), b"pm" => Some(12), _ => None } }
extern "sysv64" fn strptime(s: S, f: S, t: &mut Tm) -> *const u8 { let mut pm = -1; match parse_t(c::bytes(s), 0, c::bytes(f), t, &mut pm) { Some(n) => { if pm > 0 { t.hour += 12 } if t.day > 0 { let v = split(join_t(&Tm { ..*t }), 0, "UTC", false); t.wday = v.wday; t.yday = v.yday } unsafe { (s as *const u8).add(n) } } None => std::ptr::null() } }

// ---- surroundings
pub struct Args { pub argc: i32, pub argv: usize, pub path: std::ffi::CString }
pub static ARGS: OnceLock<Args> = OnceLock::new();
pub static mut ENVIRON: usize = 0;
pub static mut ARGC: i32 = 0;
pub static mut ARGV: usize = 0;
/// A list of texts with a zero at its end, as C likes it.
pub fn vector(v: &[String]) -> usize { let p = c::malloc((v.len() + 1) * 8) as *mut usize; for (i, s) in v.iter().enumerate() { let s = std::ffi::CString::new(s.replace('\0', "")).unwrap(); unsafe { *p.add(i) = c::strdup(s.as_ptr()) as usize } } unsafe { *p.add(v.len()) = 0 } p as usize }
pub fn surroundings(more: &[(String, String)]) -> Vec<String> {
    let mut v: Vec<(String, String)> = std::env::vars().collect();
    if cfg!(windows) {
        let dirs = std::env::var("PATH").unwrap_or_default().split(';').filter(|d| !d.is_empty()).map(|d| path::mac(Path::new(d))).collect::<Vec<_>>().join(":");
        v.retain(|x| !x.0.starts_with('=') && !["path", "home", "tmpdir", "user", "shell", "tmp", "temp"].contains(&x.0.to_lowercase().as_str()));
        let me = path::home();
        for (k, x) in [("PATH", format!("/usr/local/bin:/usr/bin:/bin:{dirs}")), ("TMPDIR", "/tmp/".into()), ("USER", me.rsplit('/').next().unwrap_or("me").into()), ("LOGNAME", me.rsplit('/').next().unwrap_or("me").into()), ("HOME", me.clone()), ("SHELL", "/bin/zsh".into())] { v.push((k.into(), x)) }
        // an app that is opened as an app has no terminal around it, and some look for one to know how they were started
        let app = crate::images().first().is_some_and(|i| i.path.components().any(|c| c.as_os_str().to_string_lossy().to_lowercase().ends_with(".app"))) || std::env::args().skip(1).any(|a| a.to_lowercase().replace('\\', "/").contains(".app/contents/macos/")); if app { v.retain(|x| x.0 != "TERM") } else if !v.iter().any(|x| x.0 == "TERM") { v.push(("TERM".into(), "xterm-256color".into())) }
        if !v.iter().any(|x| x.0 == "LANG") { v.push(("LANG".into(), "en_US.UTF-8".into())) }
    }
    for m in more { v.retain(|x| x.0 != m.0); v.push(m.clone()) }
    v.into_iter().map(|(k, x)| format!("{k}={x}")).collect()
}
unsafe fn env_at(n: &[u8]) -> Option<*mut usize> { unsafe { let mut p = ENVIRON as *mut usize; if p.is_null() { return None } while *p != 0 { let b = c::bytes(*p as S); if b.len() > n.len() && b[n.len()] == b'=' && &b[..n.len()] == n { return Some(p) } p = p.add(1) } None } }
extern "sysv64" fn getenv(n: S) -> *mut u8 { unsafe { let n = c::bytes(n); env_at(n).map_or(std::ptr::null_mut(), |p| (*p as *mut u8).add(n.len() + 1)) } }
extern "sysv64" fn setenv(n: S, v: S, over: i32) -> i32 { unsafe {
    let s = std::ffi::CString::new([c::bytes(n), b"=", c::bytes(v)].concat()).unwrap();
    if let Some(p) = env_at(c::bytes(n)) { if over != 0 { *p = c::strdup(s.as_ptr()) as usize } return 0 }
    let mut all = vec![]; let mut p = ENVIRON as *const usize; while !p.is_null() && *p != 0 { all.push(*p); p = p.add(1) }
    all.push(c::strdup(s.as_ptr()) as usize); all.push(0);
    let q = c::malloc(all.len() * 8) as *mut usize; std::ptr::copy_nonoverlapping(all.as_ptr(), q, all.len()); ENVIRON = q as usize; 0
} }
extern "sysv64" fn unsetenv(n: S) -> i32 { unsafe { while let Some(mut p) = env_at(c::bytes(n)) { while *p != 0 { *p = *p.add(1); p = p.add(1) } } } 0 }
extern "sysv64" fn ns_environ() -> usize { &raw const ENVIRON as usize }
extern "sysv64" fn ns_argc() -> usize { &raw const ARGC as usize }
extern "sysv64" fn ns_argv() -> usize { &raw const ARGV as usize }
extern "sysv64" fn ns_path(b: *mut u8, n: *mut u32) -> i32 { let p = ARGS.get().unwrap().path.as_bytes(); unsafe { if (*n as usize) <= p.len() { *n = p.len() as u32 + 1; return -1 } put(b, *n as usize, p) } 0 }
extern "sysv64" fn getprogname() -> S { c::keep(&ARGS.get().map_or("".into(), |a| a.path.to_string_lossy().rsplit('/').next().unwrap_or("").to_string())) }
extern "sysv64" fn getpid() -> i32 { crate::half::id().unwrap_or(std::process::id() as i32) }
extern "sysv64" fn getppid() -> i32 { if crate::half::id().is_some() { std::process::id() as i32 } else { 1 } }
extern "sysv64" fn uid() -> u32 { UID }
extern "sysv64" fn gid() -> u32 { 20 }
extern "sysv64" fn zero() -> i32 { 0 }
extern "sysv64" fn denied() -> i32 { fail(1) }
extern "sysv64" fn missing() -> i32 { fail(78) }
extern "sysv64" fn getgroups(n: i32, o: *mut u32) -> i32 { if n > 0 { unsafe { *o = 20 } } 1 }
extern "sysv64" fn gethostname(b: *mut u8, n: usize) -> i32 { put(b, n, std::env::var("COMPUTERNAME").unwrap_or("mac".into()).as_bytes()); 0 }
pub const SYSTEM: &str = "15.0"; pub const DARWIN: &str = "24.0.0";
extern "sysv64" fn uname(o: *mut u8) -> i32 { for (i, s) in ["Darwin", "mac", DARWIN, "Darwin Kernel Version 24.0.0", "x86_64"].iter().enumerate() { unsafe { put(o.add(i * 256), 256, s.as_bytes()) } } 0 }
extern "sysv64" fn sysconf(n: i32) -> i64 { match n { 29 => 4096, 57 | 58 => std::thread::available_parallelism().map_or(1, |n| n.get()) as i64, 3 => 100, 5 => 256, 1 => 262144, 4 => 16, 200 => (memory() / 4096) as i64, 70 | 71 => 4096, 72 => 255, _ => -1 } }
pub fn memory() -> u64 { #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn GlobalMemoryStatusEx(o: *mut [u64; 8]) -> i32; } let mut o = [64u64, 0, 0, 0, 0, 0, 0, 0]; if unsafe { GlobalMemoryStatusEx(&mut o) } != 0 { return o[1] } } 8 << 30 }
fn fact(n: &str) -> Option<Vec<u8>> {
    let cpus = || std::thread::available_parallelism().map_or(1, |n| n.get()) as i32;
    let t = |s: &str| Some([s.as_bytes(), b"\0"].concat());
    let i = |v: i32| Some(v.to_le_bytes().to_vec()); let l = |v: u64| Some(v.to_le_bytes().to_vec());
    match n {
        "hw.ncpu" | "hw.logicalcpu" | "hw.logicalcpu_max" | "hw.activecpu" | "hw.availcpu" => i(cpus()), "hw.physicalcpu" | "hw.physicalcpu_max" | "machdep.cpu.core_count" => i((cpus() + 1) / 2), "hw.packages" => i(1),
        "hw.memsize" => l(memory()), "hw.pagesize" => l(4096), "hw.cachelinesize" => l(64), "hw.l1dcachesize" | "hw.l1icachesize" => l(32768), "hw.l2cachesize" => l(1 << 20), "hw.l3cachesize" => l(16 << 20), "hw.cpufrequency" | "hw.cpufrequency_max" | "hw.tbfrequency" => l(3_000_000_000),
        "hw.byteorder" => i(1234), "sysctl.proc_cputype" => i(0x0100_0007), "hw.cputype" => i(7), "hw.cpusubtype" => i(8), "hw.cpufamily" => i(0x573b_5eec), "hw.cpu64bit_capable" | "hw.optional.sse4_2" | "hw.optional.x86_64" => i(1), "hw.optional.avx2_0" => i(std::arch::is_x86_feature_detected!("avx2") as i32), "hw.optional.avx1_0" => i(std::arch::is_x86_feature_detected!("avx") as i32), "hw.optional.arm64" | "sysctl.proc_translated" => None,
        "hw.machine" => t("x86_64"), "hw.model" => t("MacPro7,1"), "kern.ostype" => t("Darwin"), "kern.osrelease" => t(DARWIN), "kern.osproductversion" => t(SYSTEM), "kern.osversion" => t("24A335"), "kern.version" => t("Darwin Kernel Version 24.0.0"), "kern.hostname" => t("mac"), "kern.argmax" => i(1 << 20), "kern.maxfiles" | "kern.maxfilesperproc" => i(10240),
        "machdep.cpu.vendor" => t("GenuineIntel"), "machdep.cpu.brand_string" => t("Intel(R) Xeon(R) W"),
        "kern.boottime" => { let b = now().as_secs() - 3600; Some([b.to_le_bytes(), [0; 8]].concat()) }
        _ => None,
    }
}
extern "sysv64" fn sysctlbyname(n: S, o: *mut u8, len: *mut usize, _: P, _: usize) -> i32 {
    let Some(v) = fact(&string(n)) else { return fail(2) };
    unsafe { if len.is_null() { return 0 } if !o.is_null() { let k = *len; if k < v.len() && !(v.len() == 8 && k == 4) { return fail(12) } std::ptr::copy_nonoverlapping(v.as_ptr(), o, v.len().min(k)); if k == 8 && v.len() == 4 { *(o.add(4) as *mut u32) = 0; return 0 } } *len = v.len() }
    0
}
/// A name as numbers: each name asked for gets one of its own, which `sysctl` turns back.
static NAMED: Mutex<Vec<String>> = Mutex::new(vec![]);
extern "sysv64" fn sysctlnametomib(n: S, o: *mut i32, len: *mut usize) -> i32 { let n = string(n); if fact(&n).is_none() { return fail(2) } let mut l = NAMED.lock().unwrap(); let i = l.iter().position(|x| *x == n).unwrap_or_else(|| { l.push(n); l.len() - 1 }); unsafe { if *len < 2 { return fail(12) } *o = 0; *o.add(1) = 7000 + i as i32; *len = 2 } 0 }
extern "sysv64" fn sysctl(m: *const i32, n: u32, o: *mut u8, len: *mut usize, a: P, b: usize) -> i32 {
    let m = unsafe { std::slice::from_raw_parts(m, n as usize) };
    if let [0, k, ..] = m && *k >= 7000 && let Some(n) = NAMED.lock().unwrap().get(*k as usize - 7000).cloned() { return sysctlbyname(crate::c::keep(&n), o, len, a, b) }
    let s = match m { [6, 3] => c"hw.ncpu", [6, 25] => c"hw.availcpu", [6, 24] => c"hw.memsize", [6, 7] => c"hw.pagesize", [6, 1] => c"hw.machine", [6, 2] => c"hw.model", [1, 1] => c"kern.ostype", [1, 2] => c"kern.osrelease", [1, 4] => c"kern.version", [1, 10] => c"kern.hostname", [1, 65] => c"kern.osversion", [1, 21] => c"kern.boottime", [1, 8] => c"kern.argmax", _ => return fail(2) };
    sysctlbyname(s.as_ptr(), o, len, a, b)
}
#[repr(C)]
struct Pw { name: S, pass: S, uid: u32, gid: u32, change: i64, class: S, gecos: S, dir: S, shell: S, expire: i64 }
unsafe fn person(o: *mut Pw) { let h = path::home(); let n = h.rsplit('/').next().unwrap_or("me"); unsafe { o.write(Pw { name: c::keep(n), pass: c"********".as_ptr(), uid: UID, gid: 20, change: 0, class: c"".as_ptr(), gecos: c::keep(n), dir: c::keep(&h), shell: c"/bin/zsh".as_ptr(), expire: 0 }) } }
extern "sysv64" fn getpwuid_r(u: u32, o: *mut Pw, _: P, _: usize, r: *mut *mut Pw) -> i32 { unsafe { if u == UID { person(o); *r = o } else { *r = std::ptr::null_mut() } } 0 }
extern "sysv64" fn getpwnam_r(n: S, o: *mut Pw, b: P, k: usize, r: *mut *mut Pw) -> i32 { getpwuid_r(if path::home().ends_with(&format!("/{}", string(n))) { UID } else { 0 }, o, b, k, r) }
extern "sysv64" fn getpwuid(u: u32) -> *mut Pw { thread_local! { static B: std::cell::UnsafeCell<[u64; 9]> = const { std::cell::UnsafeCell::new([0; 9]) }; } let mut r = std::ptr::null_mut(); B.with(|b| getpwuid_r(u, b.get() as *mut Pw, std::ptr::null_mut(), 0, &mut r)); r }
extern "sysv64" fn getpwnam(n: S) -> *mut Pw { if path::home().ends_with(&format!("/{}", string(n))) { getpwuid(UID) } else { std::ptr::null_mut() } }
extern "sysv64" fn getgrnam_r(_: S, _: P, _: P, _: usize, r: *mut usize) -> i32 { unsafe { *r = 0 } 0 }
extern "sysv64" fn getrlimit(_: i32, o: *mut [u64; 2]) -> i32 { unsafe { *o = [10240, i64::MAX as u64] } 0 }

// ---- endings
static LAST: Mutex<Vec<(usize, usize, bool)>> = Mutex::new(vec![]);
extern "sysv64" fn atexit(f: usize) -> i32 { LAST.lock().unwrap().push((f, 0, false)); 0 }
pub fn at_end(f: usize, a: usize) { LAST.lock().unwrap().push((f, a, true)) }
extern "sysv64" fn cxa_atexit(f: usize, a: usize, _: usize) -> i32 { LAST.lock().unwrap().push((f, a, true)); 0 }
pub extern "sysv64" fn exit(c: i32) -> ! {
    if std::env::var_os("FERRY_TELL").is_some() { eprintln!("ferry: exit {c}") }
    loop { let Some((f, a, _)) = LAST.lock().unwrap().pop() else { break }; let f: extern "sysv64" fn(usize) = unsafe { std::mem::transmute(f) }; f(a) }
    crate::stdio::flush();
    exit_now(c)
}
extern "sysv64" fn exit_now(c: i32) -> ! { crate::half::end(c, None); if std::env::var_os("FERRY_TELL").is_some() { eprintln!("ferry: gone {c}") } #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn ExitProcess(c: u32) -> !; } unsafe { ExitProcess(c as u32 & 255) } } #[cfg(unix)] { unsafe extern "C" { fn _exit(c: i32) -> !; } unsafe { _exit(c & 255) } } }
pub extern "sysv64" fn abort() -> ! { crate::stdio::flush(); raise(6); exit_now(134) }
extern "sysv64" fn assert_rtn(f: S, file: S, l: i32, e: S) -> ! { eprintln!("Assertion failed: ({}), function {}, file {}, line {l}.", string(e), string(f), string(file)); abort() }
extern "sysv64" fn stack_fail() -> ! { eprintln!("The program wrote over its own stack and was stopped."); exit_now(134) }

// ---- signals: kept, and called for what Windows has too
static SIGS: Mutex<[(usize, u32, i32); 32]> = Mutex::new([(0, 0, 0); 32]);
extern "sysv64" fn sigaction(s: i32, a: *const (usize, u32, i32), o: *mut (usize, u32, i32)) -> i32 {
    if !(1..32).contains(&s) { return fail(22) }
    unsafe { let mut all = SIGS.lock().unwrap(); if !o.is_null() { *o = all[s as usize] } if !a.is_null() { all[s as usize] = *a } }
    #[cfg(windows)] if s == 2 { static ONCE: OnceLock<()> = OnceLock::new(); ONCE.get_or_init(|| { #[link(name = "kernel32")] unsafe extern "system" { fn SetConsoleCtrlHandler(f: usize, a: i32) -> i32; } unsafe { SetConsoleCtrlHandler(key as *const () as usize, 1); } }); }
    0
}
#[cfg(windows)]
extern "system" fn key(k: u32) -> i32 { if k > 1 { return 0 } raise(2); 1 }
extern "sysv64" fn signal(s: i32, f: usize) -> usize { let mut o = (0, 0, 0); if sigaction(s, &(f, 0, 0), &mut o) < 0 { usize::MAX } else { o.0 } }
pub extern "sysv64" fn raise(s: i32) -> i32 {
    let (f, _, fl) = SIGS.lock().unwrap()[(s & 31) as usize];
    match f { 0 => if !matches!(s, 16 | 19 | 20 | 23 | 28 | 29) { exit_now(128 + s) }, 1 => {} _ => { let f: extern "sysv64" fn(i32, usize, usize) = unsafe { std::mem::transmute(f) }; let _ = fl; let info = [0u64; 16]; f(s, info.as_ptr() as usize, info.as_ptr() as usize) } }
    0
}
extern "sysv64" fn kill(p: i32, s: i32) -> i32 { if p == getpid() || p == 0 { return if s == 0 { 0 } else { raise(s) } } let mut k = KIDS.lock().unwrap(); match k.iter_mut().find(|k| k.id() as i32 == p) { Some(c) => { if s != 0 { let _ = c.kill(); } 0 } None => fail(3) } }
extern "sysv64" fn sigset(s: *mut u32, _: i32) -> i32 { let _ = s; 0 }
extern "sysv64" fn sigfill(s: *mut u32) -> i32 { unsafe { *s = !0 } 0 }
extern "sysv64" fn sigempty(s: *mut u32) -> i32 { unsafe { *s = 0 } 0 }
extern "sysv64" fn sigadd(s: *mut u32, n: i32) -> i32 { unsafe { *s |= 1 << (n - 1) } 0 }
extern "sysv64" fn sigmember(s: *const u32, n: i32) -> i32 { unsafe { (*s >> (n - 1) & 1) as i32 } }
extern "sysv64" fn sigmask(_: i32, _: *const u32, o: *mut u32) -> i32 { if !o.is_null() { unsafe { *o = 0 } } 0 }

// ---- other programs
static KIDS: Mutex<Vec<std::process::Child>> = Mutex::new(vec![]);
static SPENT: Mutex<(i64, i64)> = Mutex::new((0, 0));
#[derive(Default)]
struct Plan { dup: Vec<(i32, i32)>, close: Vec<i32>, open: Vec<(i32, String, i32)>, dir: Option<String> }
unsafe fn plan<'a>(p: *mut usize) -> &'a mut Plan { unsafe { &mut *(*p as *mut Plan) } }
extern "sysv64" fn fa_init(p: *mut usize) -> i32 { unsafe { *p = Box::into_raw(Box::<Plan>::default()) as usize } 0 }
extern "sysv64" fn fa_end(p: *mut usize) -> i32 { unsafe { drop(Box::from_raw(*p as *mut Plan)); *p = 0 } 0 }
extern "sysv64" fn fa_dup2(p: *mut usize, a: i32, b: i32) -> i32 { unsafe { plan(p).dup.push((a, b)) } 0 }
extern "sysv64" fn fa_keep(p: *mut usize, a: i32) -> i32 { fa_dup2(p, a, a) }
extern "sysv64" fn fa_close(p: *mut usize, a: i32) -> i32 { unsafe { plan(p).close.push(a) } 0 }
extern "sysv64" fn fa_open(p: *mut usize, a: i32, s: S, f: i32, _: u32) -> i32 { unsafe { plan(p).open.push((a, string(s), f)) } 0 }
extern "sysv64" fn fa_chdir(p: *mut usize, s: S) -> i32 { unsafe { plan(p).dir = Some(string(s)) } 0 }
extern "sysv64" fn sa_flags(p: *mut usize, f: u16) -> i32 { unsafe { *p = 1 | (f as usize) << 8 } 0 }
extern "sysv64" fn sa_init(p: *mut usize) -> i32 { unsafe { *p = 1 } 0 }
unsafe fn texts(mut p: *const usize) -> Vec<String> { let mut v = vec![]; unsafe { while !p.is_null() && *p != 0 { v.push(string(*p as S)); p = p.add(1) } } v }
/// Finds what a name means: a program for the Mac, one for Windows, or a shell.
pub fn command(name: &str, args: &[String], search: bool) -> std::io::Result<std::process::Command> {
    use std::process::Command;
    let rest = args.get(1..).unwrap_or(&[]);
    if matches!(name.rsplit('/').next(), Some("sh" | "bash" | "zsh")) && cfg!(windows) && !path::host(name).exists() {
        let mut c = Command::new("cmd.exe");
        #[cfg(windows)] { use std::os::windows::process::CommandExt; if let Some(i) = rest.iter().position(|a| a == "-c") { c.raw_arg(format!("/d /s /c \"{}\"", rest.get(i + 1).map_or("", |s| s))); } }
        return Ok(c)
    }
    let mac = |p: &Path| File::open(p).is_ok_and(|mut f| { let mut b = [0; 8]; f.read_exact(&mut b).is_ok() && (b[..4] == [0xcf, 0xfa, 0xed, 0xfe] || b[..4] == [0xca, 0xfe, 0xba, 0xbe] && b[7] < 20) });
    let found = if name.contains('/') || !search { Some(path::host(name)) } else { let p = unsafe { string(getenv(c"PATH".as_ptr()) as S) }; p.split(':').map(|d| path::host(d).join(name)).find(|p| p.is_file()) };
    if let Some(p) = &found && mac(p) { let mut c = Command::new(std::env::current_exe()?); for a in SELF.get().into_iter().flatten() { c.arg(a); } c.arg(p).args(rest); return Ok(c) }
    let mut c = Command::new(found.filter(|p| p.is_file()).unwrap_or_else(|| if name.contains('/') { path::host(name) } else { name.into() }));
    c.args(rest);
    Ok(c)
}
/// How our own program is called so that it opens another one for the Mac.
pub static SELF: OnceLock<Vec<String>> = OnceLock::new();
fn spawn(o: *mut i32, name: S, acts: *mut usize, flags: usize, argv: *const usize, env: *const usize, search: bool) -> i32 {
    use std::process::Stdio;
    let mut c = match command(&string(name), &unsafe { texts(argv) }, search) { Ok(c) => c, Err(e) => return no(&e) };
    let none = Plan::default();
    let p = if acts.is_null() || unsafe { *acts } == 0 { &none } else { unsafe { plan(acts) } };
    if cfg!(unix) || !env.is_null() { if cfg!(unix) { c.env_clear(); } for e in unsafe { texts(env) } { if let Some((k, v)) = e.split_once('=') && (cfg!(unix) || !["PATH", "HOME", "TMPDIR", "SHELL", "PWD"].contains(&k)) { c.env(k, v); } } }
    if let Some(d) = &p.dir { c.current_dir(path::host(d)); }
    for fd in 0..3 {
        let from = p.dup.iter().rev().find(|d| d.1 == fd).map_or(fd, |d| d.0);
        let f = if let Some(o) = p.open.iter().find(|o| o.0 == from) { let n = open_at(&o.1, o.2, 0o644); if n < 0 { return c::errno() } let g = get(n); close(n); g } else if p.close.contains(&from) && from == fd { None } else { get(from) };
        let s = f.and_then(|o| o.f.try_clone().ok()).map_or(Stdio::null(), Stdio::from);
        match fd { 0 => c.stdin(s), 1 => c.stdout(s), _ => c.stderr(s) };
    }
    // what else the other program is to get, under the numbers it will know
    #[cfg(windows)] let given = { use std::os::windows::io::AsRawHandle; #[link(name = "kernel32")] unsafe extern "system" { fn DuplicateHandle(a: isize, h: isize, b: isize, o: *mut isize, x: u32, i: i32, f: u32) -> i32; fn CloseHandle(h: isize) -> i32; } let mut l = vec![]; let none = flags & 0x4000 != 0; let mut all: std::collections::BTreeMap<i32, i32> = if none { Default::default() } else { let s = SHUT.lock().unwrap(); OPEN.lock().unwrap().iter().enumerate().skip(3).filter(|(i, o)| o.as_ref().is_some_and(|o| !o.dir) && !s.contains(&(*i as i32)) && !p.close.contains(&(*i as i32))).map(|(i, _)| (i as i32, i as i32)).collect() }; all.extend(p.dup.iter().filter(|d| d.1 > 2).map(|d| (d.1, d.0))); for (b, a) in &all { if let Some(f) = get(*a) { let mut h = 0; if unsafe { DuplicateHandle(-1, f.f.as_raw_handle() as isize, -1, &mut h, 0, 1, 2) } != 0 { l.push((*b, h)) } } } if !l.is_empty() { c.env("FERRY_FDS", l.iter().map(|x| format!("{}:{}", x.0, x.1)).collect::<Vec<_>>().join(";")); } move || for x in l { unsafe { CloseHandle(x.1); } } };
    #[cfg(not(windows))] let given = || ();
    let r = c.spawn(); given();
    match r { Ok(k) => { if !o.is_null() { unsafe { *o = k.id() as i32 } } KIDS.lock().unwrap().push(k); 0 } Err(e) => no(&e) }
}
extern "sysv64" fn posix_spawnp(o: *mut i32, n: S, a: *mut usize, f: *const usize, v: *const usize, e: *const usize) -> i32 { spawn(o, n, a, if f.is_null() { 0 } else { unsafe { *f >> 8 } }, v, e, true) }
extern "sysv64" fn posix_spawn(o: *mut i32, n: S, a: *mut usize, f: *const usize, v: *const usize, e: *const usize) -> i32 { spawn(o, n, a, if f.is_null() { 0 } else { unsafe { *f >> 8 } }, v, e, false) }
fn turn_into(n: S, v: *const usize, e: *const usize, search: bool) -> i32 { let mut id = 0; let r = spawn(&mut id, n, std::ptr::null_mut(), 0, v, if e.is_null() { unsafe { ENVIRON as *const usize } } else { e }, search); if r != 0 { return fail(r) } crate::half::end(0, Some(id)); let mut s = 0; waitpid(id, &mut s, 0); crate::stdio::flush(); exit_now(s >> 8 & 255) }
fn listed(r: *const u64, va: &mut c::Va, env: bool, search: bool) -> i32 { let mut v = vec![unsafe { *r.add(1) } as usize]; while *v.last().unwrap() != 0 { v.push(va.int() as usize) } let e = if env { va.int() as usize } else { 0 }; turn_into(unsafe { *r } as S, v.as_ptr(), e as *const usize, search) }
extern "sysv64" fn execl_(r: *const u64, va: &mut c::Va) -> i32 { listed(r, va, false, false) }
extern "sysv64" fn execlp_(r: *const u64, va: &mut c::Va) -> i32 { listed(r, va, false, true) }
extern "sysv64" fn execle_(r: *const u64, va: &mut c::Va) -> i32 { listed(r, va, true, false) }
open_end!(execl, execl_, 2);
open_end!(execlp, execlp_, 2);
open_end!(execle, execle_, 2);
extern "sysv64" fn execve(n: S, v: *const usize, e: *const usize) -> i32 { turn_into(n, v, e, false) }
extern "sysv64" fn execvp(n: S, v: *const usize) -> i32 { turn_into(n, v, std::ptr::null(), true) }
extern "sysv64" fn system(s: S) -> i32 { if s.is_null() { return 1 } let v = vector(&["sh".into(), "-c".into(), string(s)]); let mut id = 0; let r = spawn(&mut id, c"/bin/sh".as_ptr(), std::ptr::null_mut(), 0, v as *const usize, unsafe { ENVIRON as *const usize }, false); if r != 0 { return 127 << 8 } let mut st = 0; waitpid(id, &mut st, 0); st }
extern "sysv64" fn waitpid(p: i32, s: *mut i32, fl: i32) -> i32 {
    if let Some((i, c)) = crate::half::gone(p) { if !s.is_null() { unsafe { *s = c } } return i }
    loop {
        let mut k = KIDS.lock().unwrap();
        if k.is_empty() || p > 0 && !k.iter().any(|k| k.id() as i32 == p) { return fail(10) }
        for i in 0..k.len() {
            let id = k[i].id() as i32;
            if p > 0 && id != p { continue }
            if let Ok(Some(e)) = k[i].try_wait() {
                let kid = k.remove(i); spent(&kid);
                #[cfg(unix)] let code = { use std::os::unix::process::ExitStatusExt; e.into_raw() };
                #[cfg(windows)] let code = (e.code().unwrap_or(1) & 255) << 8;
                if !s.is_null() { unsafe { *s = code } }
                return id
            }
        }
        if fl & 1 != 0 { return 0 }
        // one that is waited for by name can be waited for without asking again and again
        #[cfg(windows)] if p > 0 && let Some(c) = k.iter().find(|k| k.id() as i32 == p) { use std::os::windows::io::AsRawHandle; #[link(name = "kernel32")] unsafe extern "system" { fn WaitForSingleObject(h: isize, t: u32) -> u32; } let h = c.as_raw_handle() as isize; drop(k); unsafe { WaitForSingleObject(h, 1000); } continue }
        drop(k);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
#[cfg(windows)]
fn times(h: isize) -> (i64, i64) { #[link(name = "kernel32")] unsafe extern "system" { fn GetProcessTimes(h: isize, a: *mut i64, b: *mut i64, k: *mut i64, u: *mut i64) -> i32; } let (mut a, mut b, mut k, mut u) = (0, 0, 0, 0); unsafe { GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u); } (u / 10, k / 10) }
fn spent(_k: &std::process::Child) { #[cfg(windows)] { use std::os::windows::io::AsRawHandle; let t = times(_k.as_raw_handle() as isize); let mut s = SPENT.lock().unwrap(); s.0 += t.0; s.1 += t.1 } }
fn used(kids: bool) -> (i64, i64) { if kids { return *SPENT.lock().unwrap() } #[cfg(windows)] { times(-1) } #[cfg(unix)] { ((ticks() / 1000) as i64, 0) } }
extern "sysv64" fn getrusage(w: i32, o: *mut i64) -> i32 { let (u, s) = used(w == -1); unsafe { std::ptr::write_bytes(o, 0, 18); *o = u / 1_000_000; *o.add(1) = u % 1_000_000; *o.add(2) = s / 1_000_000; *o.add(3) = s % 1_000_000 } 0 }
extern "sysv64" fn wait4(p: i32, s: *mut i32, f: i32, o: *mut i64) -> i32 { let was = used(true); let r = waitpid(p, s, f); if r > 0 && !o.is_null() { let n = used(true); let (u, k) = (n.0 - was.0, n.1 - was.1); unsafe { std::ptr::write_bytes(o, 0, 18); *o = u / 1_000_000; *o.add(1) = u % 1_000_000; *o.add(2) = k / 1_000_000; *o.add(3) = k % 1_000_000 } } r }
#[repr(C)] struct Poll { fd: i32, want: i16, got: i16 }
extern "sysv64" fn poll(p: *mut Poll, n: u32, _ms: i32) -> i32 {
    let v = unsafe { std::slice::from_raw_parts_mut(p, n as usize) };
    let end = std::time::Instant::now() + std::time::Duration::from_millis(if _ms < 0 { u32::MAX as u64 } else { _ms as u64 });
    loop {
        let mut k = 0;
        for p in v.iter_mut() { p.got = if p.fd < 0 { 0 } else if net::is(p.fd) { net::ready(p.fd, p.want, 0) } else if let Some(o) = get(p.fd) { ready(&o, p.want) } else { 0x20 }; k += (p.got != 0) as i32 }
        if k > 0 || std::time::Instant::now() >= end { return k }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}
pub fn ready_any(fd: i32, want: i16, ms: i32) -> i32 { let mut p = Poll { fd, want, got: 0 }; poll(&mut p, 1, ms) }
pub fn ready_fd(fd: i32, want: i16) -> i16 { get(fd).map_or(0x20, |o| ready(&o, want)) }
fn ready(_o: &Open, want: i16) -> i16 {
    #[cfg(windows)] { use std::os::windows::io::AsRawHandle; #[link(name = "kernel32")] unsafe extern "system" { fn PeekNamedPipe(h: isize, b: usize, n: u32, r: usize, a: *mut u32, l: usize) -> i32; } if want & 1 != 0 && kind(&_o.f) == 3 { let mut a = 0; return if unsafe { PeekNamedPipe(_o.f.as_raw_handle() as isize, 0, 0, 0, &mut a, 0) } == 0 { 0x10 } else { (a > 0) as i16 } } }
    want & 0x47
}

pub fn all() -> Vec<T> { vec![table! {
    "_open" => open, "_open$NOCANCEL" => open, "_openat" => openat, "_close" => close, "_close$NOCANCEL" => close, "_read" => read, "_write" => write, "_readv" => readv, "_writev" => writev, "_pread" => pread, "_pwrite" => pwrite, "_lseek" => lseek, "_ftruncate" => ftruncate, "_truncate" => truncate, "_fsync" => fsync, "_dup" => dup, "_dup2" => dup2, "_pipe" => pipe, "_isatty" => isatty, "_fcntl" => fcntl, "_ioctl" => ioctl, "_tcgetattr" => tcgetattr, "_tcsetattr" => tcsetattr, "_flock" => zero, "_sync" => zero,
    "_stat$INODE64" => stat, "_lstat$INODE64" => lstat, "_fstat$INODE64" => fstat, "_fstatat$INODE64" => fstatat, "_stat" => stat, "_lstat" => lstat, "_fstat" => fstat, "_fstatat" => fstatat, "_access" => access, "_faccessat" => faccessat, "_chmod" => chmod, "_fchmod" => fchmod, "_chown" => chown, "_lchown" => chown, "_mkdir" => mkdir, "_rmdir" => rmdir, "_unlink" => unlink, "_unlinkat" => unlinkat, "_remove" => remove, "_rename" => rename, "_link" => link, "_symlink" => symlink, "_readlink" => readlink, "_realpath$DARWIN_EXTSN" => realpath, "_realpath" => realpath, "_getcwd" => getcwd, "_chdir" => chdir, "_utimes" => utimes, "_futimens" => futimens, "_pathconf" => pathconf, "_umask" => umask, "_mkstemp" => mkstemp, "_mkstemps" => mkstemps, "_mkdtemp" => mkdtemp, "_dirname" => dirname, "_basename" => basename,
    "_opendir$INODE64" => opendir, "_opendir" => opendir, "_fdopendir$INODE64" => fdopendir, "_fdopendir" => fdopendir, "_readdir$INODE64" => readdir, "_readdir" => readdir, "_readdir_r$INODE64" => readdir_r, "_readdir_r" => readdir_r, "_closedir" => closedir, "_rewinddir$INODE64" => rewinddir, "_rewinddir" => rewinddir, "_dirfd" => dirfd,
    "_mmap" => mmap, "_munmap" => munmap, "_mprotect" => mprotect, "_madvise" => madvise, "_posix_madvise" => madvise, "_msync" => madvise, "_mlock" => madvise, "_munlock" => madvise,
    "_clock_gettime" => clock_gettime, "_clock_gettime_nsec_np" => clock_gettime_nsec, "_clock_getres" => clock_getres, "_clock" => clock, "_gettimeofday" => gettimeofday, "_time" => time, "_mach_absolute_time" => mach_absolute_time, "_mach_continuous_time" => mach_absolute_time, "_mach_approximate_time" => mach_absolute_time, "_mach_timebase_info" => mach_timebase_info, "_nanosleep" => nanosleep, "_usleep" => usleep, "_sleep" => sleep,
    "_gmtime_r" => gmtime_r, "_localtime_r" => localtime_r, "_gmtime" => gmtime, "_localtime" => localtime, "_timegm" => timegm, "_mktime" => mktime, "_difftime" => difftime, "_tzset" => tzset, "_strftime" => strftime, "_strptime" => strptime,
    "_getenv" => getenv, "_setenv" => setenv, "_unsetenv" => unsetenv, "__NSGetEnviron" => ns_environ, "__NSGetArgc" => ns_argc, "__NSGetArgv" => ns_argv, "__NSGetExecutablePath" => ns_path, "_getprogname" => getprogname, "_getpid" => getpid, "_getppid" => getppid, "_getuid" => uid, "_geteuid" => uid, "_getgid" => gid, "_getegid" => gid, "_getpgid" => getpid, "_getpgrp" => getpid, "_getsid" => getpid, "_setpgid" => zero, "_setsid" => getpid, "_issetugid" => zero, "_setuid" => denied, "_setgid" => denied, "_setgroups" => denied, "_getgroups" => getgroups,
    "_gethostname" => gethostname, "_uname" => uname, "_sysconf" => sysconf, "_sysctl" => sysctl, "_sysctlbyname" => sysctlbyname, "_sysctlnametomib" => sysctlnametomib, "_getpwuid_r" => getpwuid_r, "_getpwnam_r" => getpwnam_r, "_getpwuid" => getpwuid, "_getpwnam" => getpwnam, "_getgrnam_r" => getgrnam_r, "_getgrgid_r" => getgrnam_r, "_getrlimit" => getrlimit, "_setrlimit" => zero, "_getpagesize" => page,
    "_atexit" => atexit, "___cxa_atexit" => cxa_atexit, "___cxa_thread_atexit" => cxa_atexit, "___cxa_finalize" => zero, "_exit" => exit, "__exit" => exit_now, "__Exit" => exit_now, "_abort" => abort, "___assert_rtn" => assert_rtn, "___stack_chk_fail" => stack_fail,
    "_sigaction" => sigaction, "_signal" => signal, "_raise" => raise, "_kill" => kill, "_sigaltstack" => sigset, "_sigemptyset" => sigempty, "_sigfillset" => sigfill, "_sigaddset" => sigadd, "_sigismember" => sigmember, "_sigprocmask" => sigmask, "_pthread_sigmask" => sigmask,
    "_posix_spawn_file_actions_init" => fa_init, "_posix_spawn_file_actions_destroy" => fa_end, "_posix_spawn_file_actions_addinherit_np" => fa_keep, "_posix_spawn_file_actions_adddup2" => fa_dup2, "_posix_spawn_file_actions_addclose" => fa_close, "_posix_spawn_file_actions_addopen" => fa_open, "_posix_spawn_file_actions_addchdir_np" => fa_chdir, "_posix_spawnattr_init" => sa_init, "_posix_spawnattr_destroy" => zero, "_posix_spawnattr_setflags" => sa_flags, "_posix_spawnattr_setpgroup" => zero, "_posix_spawnattr_setsigdefault" => zero, "_posix_spawnattr_setsigmask" => zero,
    "_posix_spawnp" => posix_spawnp, "_posix_spawn" => posix_spawn, "_execvp" => execvp, "_execl" => execl, "_execlp" => execlp, "_execle" => execle, "_execve" => execve, "_execv" => execvp, "_system" => system, "_waitpid" => waitpid, "_wait4" => wait4, "_getrusage" => getrusage, "_poll" => poll,
}] }
extern "sysv64" fn page() -> i32 { 4096 }
