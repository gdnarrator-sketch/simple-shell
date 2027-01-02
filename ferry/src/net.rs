//! Sockets. They have numbers of their own, from 512 on, so that files and sockets never mix.
use crate::c::{self, S, T, fail, string};
use crate::table;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::Mutex;

#[derive(Clone, Copy)] struct One { h: usize, soft: bool }
static ALL: Mutex<Option<HashMap<i32, One>>> = Mutex::new(None);
pub fn is(fd: i32) -> bool { (512..1020).contains(&fd) }
fn get(fd: i32) -> Option<One> { let r = ALL.lock().unwrap().as_ref().and_then(|m| m.get(&fd).copied()); if r.is_none() { fail(if is(fd) { 9 } else { 38 }); } r }
fn add(h: usize) -> i32 { let mut a = ALL.lock().unwrap(); let m = a.get_or_insert_default(); let Some(fd) = (512..1020).find(|n| !m.contains_key(n)) else { raw::close(h); return fail(24) }; m.insert(fd, One { h, soft: false }); fd }

#[cfg(windows)]
mod raw {
    #[link(name = "ws2_32")] unsafe extern "system" {
        fn WSAStartup(v: u16, d: *mut u8) -> i32; fn WSAGetLastError() -> i32; fn WSAPoll(p: *mut Poll, n: u32, t: i32) -> i32;
        pub fn socket(a: i32, b: i32, c: i32) -> usize; fn closesocket(h: usize) -> i32; pub fn bind(h: usize, a: *const u8, n: i32) -> i32; pub fn connect(h: usize, a: *const u8, n: i32) -> i32; pub fn listen(h: usize, n: i32) -> i32; pub fn accept(h: usize, a: *mut u8, n: *mut i32) -> usize;
        pub fn sendto(h: usize, b: *const u8, n: i32, f: i32, a: *const u8, l: i32) -> i32; pub fn recvfrom(h: usize, b: *mut u8, n: i32, f: i32, a: *mut u8, l: *mut i32) -> i32; pub fn getsockname(h: usize, a: *mut u8, n: *mut i32) -> i32; pub fn getpeername(h: usize, a: *mut u8, n: *mut i32) -> i32;
        pub fn setsockopt(h: usize, l: i32, k: i32, v: *const u8, n: i32) -> i32; pub fn getsockopt(h: usize, l: i32, k: i32, v: *mut u8, n: *mut i32) -> i32; pub fn shutdown(h: usize, k: i32) -> i32; fn ioctlsocket(h: usize, k: i32, v: *mut u32) -> i32;
    }
    pub const V6: u16 = 23; pub const NONE: usize = usize::MAX;
    #[repr(C)] pub struct Poll { pub h: usize, pub want: i16, pub got: i16 }
    pub const IN: i16 = 0x300; pub const OUT: i16 = 0x10; pub const BAD: i16 = 1; pub const GONE: i16 = 2;
    pub fn begin() { static O: std::sync::Once = std::sync::Once::new(); O.call_once(|| { let mut d = [0u8; 512]; unsafe { WSAStartup(0x202, d.as_mut_ptr()); } }) }
    pub fn close(h: usize) { unsafe { closesocket(h); } }
    pub fn soft(h: usize, on: bool) { let mut v = on as u32; unsafe { ioctlsocket(h, 0x8004667eu32 as i32, &mut v); } }
    pub fn poll(p: &mut [Poll], t: i32) -> i32 { unsafe { WSAPoll(p.as_mut_ptr(), p.len() as u32, t) } }
    /// What went wrong, in macOS' numbers.
    pub fn no() -> i32 { num(unsafe { WSAGetLastError() }) }
    pub fn num(e: i32) -> i32 { match e { 10004 => 4, 10009 => 9, 10013 => 13, 10014 => 14, 10022 => 22, 10024 => 24, 10035 => 35, 10036 => 36, 10037 => 37, 10038 => 38, 10039 => 39, 10040 => 40, 10041 => 41, 10042 => 42, 10043 => 43, 10044 => 44, 10045 => 45, 10046 => 46, 10047 => 47, 10048 => 48, 10049 => 49, 10050 => 50, 10051 => 51, 10052 => 52, 10053 => 53, 10054 => 54, 10055 => 55, 10056 => 56, 10057 => 57, 10058 => 58, 10060 => 60, 10061 => 61, 10064 => 64, 10065 => 65, _ => e } }
}
#[cfg(not(windows))]
mod raw {
    unsafe extern "C" {
        #[link_name = "socket"] fn socket_(a: i32, b: i32, c: i32) -> i32; #[link_name = "close"] fn close_(h: i32) -> i32; #[link_name = "bind"] fn bind_(h: i32, a: *const u8, n: i32) -> i32; #[link_name = "connect"] fn connect_(h: i32, a: *const u8, n: i32) -> i32; #[link_name = "listen"] fn listen_(h: i32, n: i32) -> i32; #[link_name = "accept"] fn accept_(h: i32, a: *mut u8, n: *mut i32) -> i32;
        #[link_name = "sendto"] fn sendto_(h: i32, b: *const u8, n: usize, f: i32, a: *const u8, l: i32) -> isize; #[link_name = "recvfrom"] fn recvfrom_(h: i32, b: *mut u8, n: usize, f: i32, a: *mut u8, l: *mut i32) -> isize; #[link_name = "getsockname"] fn getsockname_(h: i32, a: *mut u8, n: *mut i32) -> i32; #[link_name = "getpeername"] fn getpeername_(h: i32, a: *mut u8, n: *mut i32) -> i32;
        #[link_name = "shutdown"] fn shutdown_(h: i32, k: i32) -> i32; #[link_name = "fcntl"] fn fcntl_(h: i32, k: i32, v: i32) -> i32; #[link_name = "poll"] fn poll_(p: *mut P, n: u64, t: i32) -> i32; fn __errno_location() -> *mut i32;
    }
    #[repr(C)] struct P { h: i32, want: i16, got: i16 }
    pub const V6: u16 = 10; pub const NONE: usize = usize::MAX;
    pub struct Poll { pub h: usize, pub want: i16, pub got: i16 }
    pub const IN: i16 = 1; pub const OUT: i16 = 4; pub const BAD: i16 = 8; pub const GONE: i16 = 16;
    fn o(h: i32) -> usize { if h < 0 { NONE } else { h as usize } }
    pub fn begin() {}
    pub unsafe fn socket(a: i32, b: i32, c: i32) -> usize { o(unsafe { socket_(a, b, c) }) } pub fn close(h: usize) { unsafe { close_(h as i32); } } pub unsafe fn bind(h: usize, a: *const u8, n: i32) -> i32 { unsafe { bind_(h as i32, a, n) } } pub unsafe fn connect(h: usize, a: *const u8, n: i32) -> i32 { unsafe { connect_(h as i32, a, n) } } pub unsafe fn listen(h: usize, n: i32) -> i32 { unsafe { listen_(h as i32, n) } } pub unsafe fn accept(h: usize, a: *mut u8, n: *mut i32) -> usize { o(unsafe { accept_(h as i32, a, n) }) }
    pub unsafe fn sendto(h: usize, b: *const u8, n: i32, f: i32, a: *const u8, l: i32) -> i32 { unsafe { sendto_(h as i32, b, n as usize, f | 0x4000, a, l) as i32 } } pub unsafe fn recvfrom(h: usize, b: *mut u8, n: i32, f: i32, a: *mut u8, l: *mut i32) -> i32 { unsafe { recvfrom_(h as i32, b, n as usize, f, a, l) as i32 } } pub unsafe fn getsockname(h: usize, a: *mut u8, n: *mut i32) -> i32 { unsafe { getsockname_(h as i32, a, n) } } pub unsafe fn getpeername(h: usize, a: *mut u8, n: *mut i32) -> i32 { unsafe { getpeername_(h as i32, a, n) } }
    pub unsafe fn setsockopt(_: usize, _: i32, _: i32, _: *const u8, _: i32) -> i32 { 0 } pub unsafe fn getsockopt(_: usize, _: i32, _: i32, v: *mut u8, n: *mut i32) -> i32 { unsafe { std::ptr::write_bytes(v, 0, *n as usize) } 0 } pub unsafe fn shutdown(h: usize, k: i32) -> i32 { unsafe { shutdown_(h as i32, k) } } pub fn soft(h: usize, on: bool) { unsafe { fcntl_(h as i32, 4, if on { 2048 } else { 0 }); } }
    pub fn poll(p: &mut [Poll], t: i32) -> i32 { let mut v: Vec<P> = p.iter().map(|p| P { h: p.h as i32, want: p.want, got: 0 }).collect(); let r = unsafe { poll_(v.as_mut_ptr(), v.len() as u64, t) }; for (a, b) in p.iter_mut().zip(v) { a.got = b.got } r }
    pub fn no() -> i32 { match unsafe { *__errno_location() } { 11 => 35, 115 => 36, 114 => 37, 111 => 61, 104 => 54, 98 => 48, 99 => 49, 107 => 57, 110 => 60, 106 => 56, e => e } }
}
fn done(r: i32) -> i32 { if r < 0 { fail(raw::no()) } else { r } }
/// An address as Windows wants it: the Mac puts its length in front of the family.
fn there(a: *const u8, n: u32) -> Vec<u8> { if a.is_null() { return vec![] } let mut v = unsafe { std::slice::from_raw_parts(a, n as usize) }.to_vec(); if v[1] == 1 { return local(&v[2..]) } let f = if v[1] == 30 { raw::V6 } else { v[1] as u16 }; v[..2].copy_from_slice(&f.to_le_bytes()); v }
/// A socket with a place among the files, as Windows has them too.
fn local(p: &[u8]) -> Vec<u8> { let p = String::from_utf8_lossy(p.split(|c| *c == 0).next().unwrap_or(&[])).into_owned(); let h = crate::path::host(&p).to_string_lossy().into_owned(); let mut v = vec![1, 0]; v.extend(h.bytes().take(107)); v.resize(110, 0); v }
fn back(b: &[u8], a: *mut u8, n: *mut u32) { if a.is_null() || n.is_null() { return } let mut v = b.to_vec(); if v.len() >= 2 && v[..2] == [1, 0] { let p = String::from_utf8_lossy(v[2..].split(|c| *c == 0).next().unwrap_or(&[])).into_owned(); let p = if p.is_empty() { p } else { crate::path::mac(std::path::Path::new(&p)) }; v = vec![0, 1]; v.extend(p.bytes()); v.push(0); v[0] = v.len() as u8; unsafe { let k = v.len().min(*n as usize); std::ptr::copy_nonoverlapping(v.as_ptr(), a, k); *n = v.len() as u32 } return } if v.len() >= 2 { let f = u16::from_le_bytes([v[0], v[1]]); v[0] = v.len() as u8; v[1] = if f == raw::V6 { 30 } else { f as u8 } } unsafe { let k = v.len().min(*n as usize); std::ptr::copy_nonoverlapping(v.as_ptr(), a, k); *n = v.len() as u32 } }
fn mac_addr(a: &SocketAddr) -> Vec<u8> { match a { SocketAddr::V4(a) => { let mut v = vec![16, 2]; v.extend(a.port().to_be_bytes()); v.extend(a.ip().octets()); v.resize(16, 0); v } SocketAddr::V6(a) => { let mut v = vec![28, 30]; v.extend(a.port().to_be_bytes()); v.extend([0; 4]); v.extend(a.ip().octets()); v.extend(a.scope_id().to_le_bytes()); v } } }
fn of_mac(a: *const u8) -> Option<SocketAddr> { if a.is_null() { return None } unsafe { let port = u16::from_be_bytes([*a.add(2), *a.add(3)]); match *a.add(1) { 2 => Some(SocketAddr::new(IpAddr::from(*(a.add(4) as *const [u8; 4])), port)), 30 => Some(SocketAddr::new(IpAddr::from(*(a.add(8) as *const [u8; 16])), port)), _ => None } } }

extern "sysv64" fn socket(f: i32, t: i32, p: i32) -> i32 { raw::begin(); let (t, p) = if f == 1 { (1, 0) } else { (t, p) }; let h = unsafe { raw::socket(if f == 30 { raw::V6 as i32 } else { f }, t, p) }; if h == raw::NONE && f == 1 { let h = unsafe { raw::socket(2, 1, 0) }; if h == raw::NONE { return fail(raw::no()) } let n = add(h); STAND_IN.lock().unwrap().push((n, String::new())); return n } if h == raw::NONE { fail(raw::no()) } else { add(h) } }
/// Where Windows has no sockets among its files, one on this machine alone stands in, and the file says which.
static STAND_IN: Mutex<Vec<(i32, String)>> = Mutex::new(vec![]);
fn stands_in(fd: i32) -> bool { STAND_IN.lock().unwrap().iter().any(|s| s.0 == fd) }
fn local_path(a: *const u8, n: u32) -> String { let b = unsafe { std::slice::from_raw_parts(a.add(2), (n as usize).saturating_sub(2)) }; String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])).into_owned() }
fn here(port: u16) -> Vec<u8> { let mut v = vec![2, 0]; v.extend(port.to_be_bytes()); v.extend([127, 0, 0, 1]); v.resize(16, 0); v }
pub fn close(fd: i32) -> i32 { STAND_IN.lock().unwrap().retain(|s| s.0 != fd); match ALL.lock().unwrap().as_mut().and_then(|m| m.remove(&fd)) { Some(o) => { raw::close(o.h); 0 } None => fail(9) } }
extern "sysv64" fn bind(fd: i32, a: *const u8, n: u32) -> i32 { let Some(o) = get(fd) else { return -1 }; if stands_in(fd) { let p = local_path(a, n); let f = crate::path::host(&p); if f.exists() { return fail(48) } let v = here(0); let r = done(unsafe { raw::bind(o.h, v.as_ptr(), 16) }); if r != 0 { return r } let (mut b, mut k) = ([0u8; 128], 128); unsafe { raw::getsockname(o.h, b.as_mut_ptr(), &mut k); } if std::fs::write(f, format!("!socket {}", u16::from_be_bytes([b[2], b[3]]))).is_err() { return fail(2) } if let Some(s) = STAND_IN.lock().unwrap().iter_mut().find(|s| s.0 == fd) { s.1 = p } return 0 } let v = there(a, n); done(unsafe { raw::bind(o.h, v.as_ptr(), v.len() as i32) }) }
extern "sysv64" fn connect(fd: i32, a: *const u8, n: u32) -> i32 { let Some(o) = get(fd) else { return -1 }; let v = if stands_in(fd) { match std::fs::read_to_string(crate::path::host(&local_path(a, n))) { Ok(t) => match t.strip_prefix("!socket ").and_then(|t| t.trim().parse().ok()) { Some(p) => here(p), None => return fail(61) }, Err(_) => return fail(2) } } else { there(a, n) }; let r = unsafe { raw::connect(o.h, v.as_ptr(), v.len() as i32) }; if r < 0 { let e = raw::no(); return fail(if e == 35 { 36 } else { e }) } 0 }
extern "sysv64" fn listen(fd: i32, n: i32) -> i32 { let Some(o) = get(fd) else { return -1 }; done(unsafe { raw::listen(o.h, n) }) }
extern "sysv64" fn accept(fd: i32, a: *mut u8, n: *mut u32) -> i32 { let Some(o) = get(fd) else { return -1 }; let mut b = [0u8; 128]; let mut k = 128; let h = unsafe { raw::accept(o.h, b.as_mut_ptr(), &mut k) }; if h == raw::NONE { return fail(raw::no()) } back(&b[..k as usize], a, n); add(h) }
extern "sysv64" fn sendto(fd: i32, b: *const u8, n: usize, f: i32, a: *const u8, l: u32) -> i64 { let Some(o) = get(fd) else { return -1 }; let v = there(a, l); done(unsafe { raw::sendto(o.h, b, n.min(1 << 30) as i32, f & 7, if v.is_empty() { std::ptr::null() } else { v.as_ptr() }, v.len() as i32) }) as i64 }
pub extern "sysv64" fn send(fd: i32, b: *const u8, n: usize, f: i32) -> i64 { if !is(fd) { return crate::os::write(fd, b, n) as i64 } sendto(fd, b, n, f, std::ptr::null(), 0) }
extern "sysv64" fn recvfrom(fd: i32, b: *mut u8, n: usize, f: i32, a: *mut u8, l: *mut u32) -> i64 {
    let Some(o) = get(fd) else { return -1 }; let mut w = [0u8; 128]; let mut k = 128;
    // a look without waiting is Windows' own business with the socket, so ask first
    if f & 0x80 != 0 && !o.soft { let mut p = [raw::Poll { h: o.h, want: raw::IN, got: 0 }]; if raw::poll(&mut p, 0) <= 0 { return fail(35) as i64 } }
    let r = unsafe { raw::recvfrom(o.h, b, n.min(1 << 30) as i32, f & 3, w.as_mut_ptr(), &mut k) }; if r < 0 { return fail(raw::no()) as i64 } if k > 0 { back(&w[..(k as usize).min(128)], a, l) } r as i64
}
pub extern "sysv64" fn recv(fd: i32, b: *mut u8, n: usize, f: i32) -> i64 { if !is(fd) { return crate::os::read(fd, b, n) as i64 } recvfrom(fd, b, n, f, std::ptr::null_mut(), std::ptr::null_mut()) }
#[repr(C)] struct Msg { name: *mut u8, nlen: u32, io: *const (*mut u8, usize), n: i32, ctl: usize, clen: u32, flags: i32 }
extern "sysv64" fn sendmsg(fd: i32, m: &Msg, f: i32) -> i64 { let mut b = vec![]; for i in 0..m.n as usize { let v = unsafe { &*m.io.add(i) }; if v.1 > 0 { b.extend_from_slice(unsafe { std::slice::from_raw_parts(v.0, v.1) }) } } sendto(fd, b.as_ptr(), b.len(), f, m.name, m.nlen) }
extern "sysv64" fn recvmsg(fd: i32, m: &mut Msg, f: i32) -> i64 { let all: Vec<(*mut u8, usize)> = (0..m.n as usize).map(|i| unsafe { *m.io.add(i) }).collect(); let mut b = vec![0u8; all.iter().map(|v| v.1).sum()]; let r = recvfrom(fd, b.as_mut_ptr(), b.len(), f, m.name, &mut m.nlen); if r > 0 { let mut at = 0; for (p, n) in all { let k = n.min(r as usize - at); unsafe { std::ptr::copy_nonoverlapping(b.as_ptr().add(at), p, k) } at += k } } m.flags = 0; m.clen = 0; r }
extern "sysv64" fn getsockname(fd: i32, a: *mut u8, n: *mut u32) -> i32 { let Some(o) = get(fd) else { return -1 }; if let Some(s) = STAND_IN.lock().unwrap().iter().find(|s| s.0 == fd) { let mut v = vec![0, 1]; v.extend(s.1.bytes()); v.push(0); v[0] = v.len() as u8; unsafe { let k = v.len().min(*n as usize); std::ptr::copy_nonoverlapping(v.as_ptr(), a, k); *n = v.len() as u32 } return 0 } let mut b = [0u8; 128]; let mut k = 128; if unsafe { raw::getsockname(o.h, b.as_mut_ptr(), &mut k) } < 0 { return fail(raw::no()) } back(&b[..k as usize], a, n); 0 }
extern "sysv64" fn getpeername(fd: i32, a: *mut u8, n: *mut u32) -> i32 { let Some(o) = get(fd) else { return -1 }; let mut b = [0u8; 128]; let mut k = 128; if unsafe { raw::getpeername(o.h, b.as_mut_ptr(), &mut k) } < 0 { return fail(raw::no()) } back(&b[..k as usize], a, n); 0 }
extern "sysv64" fn setsockopt(fd: i32, l: i32, k: i32, v: *const u8, n: u32) -> i32 { if !is(fd) { return 0 }
    let Some(o) = get(fd) else { return -1 };
    // waiting times are milliseconds here, and a few wishes mean nothing outside the Mac
    if l == 0xffff && matches!(k, 0x1005 | 0x1006) { let t = unsafe { *(v as *const i64) * 1000 + *(v.add(8) as *const i32) as i64 / 1000 } as u32; return done(unsafe { raw::setsockopt(o.h, l, k, &t as *const u32 as *const u8, 4) }) }
    if l == 0xffff && matches!(k, 0x1022 | 0x200 | 4) { return 0 }
    let (l2, k2) = match (l, k) { (6, 0x10) => (6, 3), (6, 0x101 | 0x102) => return 0, (41, 27) => (41, 27), x => x }; done(unsafe { raw::setsockopt(o.h, l2, k2, v, n as i32) })
}
extern "sysv64" fn getsockopt(fd: i32, l: i32, k: i32, v: *mut u8, n: *mut u32) -> i32 { let Some(o) = get(fd) else { return -1 }; let r = unsafe { raw::getsockopt(o.h, l, k, v, n as *mut i32) }; #[cfg(windows)] if r == 0 && l == 0xffff && k == 0x1007 { unsafe { *(v as *mut i32) = raw::num(*(v as *const i32)) } } done(r) }
extern "sysv64" fn shutdown(fd: i32, k: i32) -> i32 { if !is(fd) { return 0 } let Some(o) = get(fd) else { return -1 }; done(unsafe { raw::shutdown(o.h, k) }) }
pub fn fcntl(fd: i32, k: i32, a: u64) -> i32 { let Some(o) = get(fd) else { return -1 }; match k { 3 => 2 | (o.soft as i32) << 2, 4 => { soft(fd, a & 4 != 0); 0 } _ => 0 } }
pub fn soft(fd: i32, on: bool) { if let Some(o) = get(fd) { raw::soft(o.h, on); if let Some(x) = ALL.lock().unwrap().as_mut().and_then(|m| m.get_mut(&fd)) { x.soft = on } } }
/// What is ready now, in poll's words.
pub fn ready(fd: i32, want: i16, t: i32) -> i16 { let Some(o) = get(fd) else { return 0x20 }; let mut p = [raw::Poll { h: o.h, want: if want & 0x41 != 0 { raw::IN } else { 0 } | if want & 4 != 0 { raw::OUT } else { 0 }, got: 0 }]; if raw::poll(&mut p, t) <= 0 { return 0 } let g = p[0].got; (if g & raw::IN != 0 || g & raw::GONE != 0 { want & 0x41 } else { 0 }) | if g & raw::OUT != 0 { 4 } else { 0 } | if g & raw::BAD != 0 { 8 | want & 5 } else { 0 } | if g & raw::GONE != 0 { 0x10 } else { 0 } }
extern "sysv64" fn select(n: i32, r: *mut u32, w: *mut u32, e: *mut u32, t: *const (i64, i32)) -> i32 {
    let has = |s: *mut u32, i: i32| !s.is_null() && unsafe { *s.add(i as usize / 32) } >> (i % 32) & 1 != 0;
    let l: Vec<(i32, bool, bool)> = (0..n.min(1024)).map(|i| (i, has(r, i), has(w, i))).filter(|x| x.1 || x.2).collect();
    let end = (!t.is_null()).then(|| { let t = unsafe { &*t }; std::time::Instant::now() + std::time::Duration::new(t.0.clamp(0, 1 << 30) as u64, (t.1.max(0) as u32 % 1_000_000) * 1000) });
    loop {
        let mut k = 0; let mut got = vec![];
        let left = end.map_or(20, |e| e.saturating_duration_since(std::time::Instant::now()).as_millis().min(20) as i32);
        for (i, a, b) in &l { let want = *a as i16 | (*b as i16) << 2; let g = if is(*i) { ready(*i, want, if l.len() == 1 { left } else { 0 }) } else { crate::os::ready_fd(*i, want) }; let (x, y) = (*a && g & 0x19 != 0, *b && g & 0xc != 0); k += x as i32 + y as i32; got.push((*i, x, y)) }
        if k > 0 || end.is_some_and(|e| std::time::Instant::now() >= e) {
            unsafe { for s in [r, w, e] { if !s.is_null() { for i in 0..(n as usize).div_ceil(32) { *s.add(i) = 0 } } } for (i, x, y) in got { if x { *r.add(i as usize / 32) |= 1 << (i % 32) } if y { *w.add(i as usize / 32) |= 1 << (i % 32) } } } return k
        }
        if l.len() != 1 { std::thread::sleep(std::time::Duration::from_millis(1)) }
    }
}
#[repr(C)] struct Info { flags: i32, fam: i32, kind: i32, proto: i32, len: u32, name: *mut u8, addr: *mut u8, next: *mut Info }
extern "sysv64" fn getaddrinfo(n: S, s: S, h: *const Info, o: *mut *mut Info) -> i32 {
    raw::begin(); let (flags, fam, kind, proto) = if h.is_null() { (0, 0, 0, 0) } else { let h = unsafe { &*h }; (h.flags, h.fam, h.kind, h.proto) };
    let port = match string(s).as_str() { "" => 0, "http" => 80, "https" => 443, "ftp" => 21, x => match x.parse::<u16>() { Ok(p) => p, Err(_) => return 8 } };
    let l: Vec<SocketAddr> = if n.is_null() { vec![SocketAddr::new(if flags & 1 != 0 { [0u8; 4].into() } else { [127u8, 0, 0, 1].into() }, port)] } else if flags & 4 != 0 { match string(n).parse::<IpAddr>() { Ok(i) => vec![SocketAddr::new(i, port)], Err(_) => return 8 } } else { match (string(n).as_str(), port).to_socket_addrs() { Ok(l) => l.collect(), Err(_) => return 8 } };
    let mut first: *mut Info = std::ptr::null_mut(); let mut at = o; unsafe { *o = first }
    for a in l { if fam == 2 && !a.is_ipv4() || fam == 30 && !a.is_ipv6() { continue } for (k, p) in [(1, 6), (2, 17)] { if kind != 0 && kind != k { continue } let v = mac_addr(&a); let p2 = c::malloc(v.len()); unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), p2, v.len()); let i = Box::into_raw(Box::new(Info { flags: 0, fam: if a.is_ipv4() { 2 } else { 30 }, kind: k, proto: if proto != 0 { proto } else { p }, len: v.len() as u32, name: std::ptr::null_mut(), addr: p2, next: std::ptr::null_mut() })); *at = i; at = &mut (*i).next; if first.is_null() { first = i; if flags & 2 != 0 { (*i).name = c::strdup(n) as *mut u8 } } } } }
    if first.is_null() { 8 } else { 0 }
}
extern "sysv64" fn freeaddrinfo(mut i: *mut Info) { while !i.is_null() { let b = unsafe { Box::from_raw(i) }; c::free(b.addr); if !b.name.is_null() { c::free(b.name) } i = b.next } }
extern "sysv64" fn gai_strerror(e: i32) -> S { c::keep(if e == 8 { "nodename nor servname provided, or not known" } else { "Unknown error" }) }
extern "sysv64" fn hstrerror(_: i32) -> S { c::keep("Unknown host") }
extern "sysv64" fn getnameinfo(a: *const u8, _: u32, h: *mut u8, hn: u32, s: *mut u8, sn: u32, _: i32) -> i32 { let Some(a) = of_mac(a) else { return 5 }; c::put(h, hn as usize, a.ip().to_string().as_bytes()); c::put(s, sn as usize, a.port().to_string().as_bytes()); 0 }
extern "sysv64" fn inet_ntop(f: i32, p: *const u8, o: *mut u8, n: u32) -> *mut u8 { let t = unsafe { if f == 2 { IpAddr::from(*(p as *const [u8; 4])) } else { IpAddr::from(*(p as *const [u8; 16])) } }.to_string(); if t.len() >= n as usize { fail(28); return std::ptr::null_mut() } c::put(o, n as usize, t.as_bytes()); o }
extern "sysv64" fn inet_pton(f: i32, s: S, o: *mut u8) -> i32 { match (f, string(s).parse::<IpAddr>()) { (2, Ok(IpAddr::V4(a))) => unsafe { *(o as *mut [u8; 4]) = a.octets(); 1 }, (30, Ok(IpAddr::V6(a))) => unsafe { *(o as *mut [u8; 16]) = a.octets(); 1 }, _ => 0 } }
extern "sysv64" fn inet_aton(s: S, o: *mut u8) -> i32 { inet_pton(2, s, o) }
extern "sysv64" fn inet_addr(s: S) -> u32 { let mut o = [255u8; 4]; inet_pton(2, s, o.as_mut_ptr()); u32::from_ne_bytes(o) }
extern "sysv64" fn inet_ntoa(a: u32) -> S { c::keep(&IpAddr::from(a.to_ne_bytes()).to_string()) }
#[repr(C)] struct Host { name: S, also: usize, fam: i32, len: i32, list: usize }
extern "sysv64" fn gethostbyname(n: S) -> *mut Host { raw::begin(); let l: Vec<[u8; 4]> = (string(n).as_str(), 0u16).to_socket_addrs().map(|l| l.filter_map(|a| match a.ip() { IpAddr::V4(i) => Some(i.octets()), _ => None }).collect()).unwrap_or_default(); if l.is_empty() { H_ERR.store(1, std::sync::atomic::Ordering::Relaxed); return std::ptr::null_mut() } let mut p: Vec<usize> = l.iter().map(|a| Box::into_raw(Box::new(*a)) as usize).collect(); p.push(0); Box::into_raw(Box::new(Host { name: c::keep(&string(n)), also: Box::into_raw(Box::new(0usize)) as usize, fam: 2, len: 4, list: p.leak().as_ptr() as usize })) }
extern "sysv64" fn gethostbyaddr(_: usize, _: u32, _: i32) -> usize { H_ERR.store(1, std::sync::atomic::Ordering::Relaxed); 0 }
pub static H_ERR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
extern "sysv64" fn none(_: usize, _: usize) -> i32 { fail(45) }
pub fn all() -> Vec<T> { vec![table! {
    "_socket" => socket, "_bind" => bind, "_connect" => connect, "_listen" => listen, "_accept" => accept, "_send" => send, "_sendto" => sendto, "_recv" => recv, "_recvfrom" => recvfrom, "_sendmsg" => sendmsg, "_recvmsg" => recvmsg, "_getsockname" => getsockname, "_getpeername" => getpeername, "_setsockopt" => setsockopt, "_getsockopt" => getsockopt, "_shutdown" => shutdown, 
    "_select" => select, "_select$1050" => select, "_select$DARWIN_EXTSN" => select, "_getaddrinfo" => getaddrinfo, "_freeaddrinfo" => freeaddrinfo, "_gai_strerror" => gai_strerror, "_hstrerror" => hstrerror, "_getnameinfo" => getnameinfo, "_inet_ntop" => inet_ntop, "_inet_pton" => inet_pton, "_inet_aton" => inet_aton, "_inet_addr" => inet_addr, "_inet_ntoa" => inet_ntoa, "_gethostbyname" => gethostbyname, "_gethostbyaddr" => gethostbyaddr,
}] }
