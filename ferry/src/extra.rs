//! More of the C side: sums and ciphers, packing, compressed files, trees, and small things programs ask about.
use crate::base::*;
use crate::c::{self, S, T, Va, fail, string};
use crate::objc::*;
use crate::{msg, table};
use std::collections::HashMap;
use std::sync::Mutex;

// ---- sums
#[derive(Clone)] enum Sum { Md5(md5::Md5), S1(sha1::Sha1), S224(sha2::Sha224), S256(sha2::Sha256), S384(sha2::Sha384), S512(sha2::Sha512) }
impl Sum {
    fn new(k: u32) -> Option<Sum> { use md5::Digest; Some(match k { 0 => Sum::S1(Digest::new()), 1 => Sum::Md5(Digest::new()), 2 => Sum::S256(Digest::new()), 3 => Sum::S384(Digest::new()), 4 => Sum::S512(Digest::new()), 5 => Sum::S224(Digest::new()), _ => return None }) }
    fn more(&mut self, b: &[u8]) { use md5::Digest; match self { Sum::Md5(d) => d.update(b), Sum::S1(d) => d.update(b), Sum::S224(d) => d.update(b), Sum::S256(d) => d.update(b), Sum::S384(d) => d.update(b), Sum::S512(d) => d.update(b) } }
    fn end(self) -> Vec<u8> { use md5::Digest; match self { Sum::Md5(d) => d.finalize().to_vec(), Sum::S1(d) => d.finalize().to_vec(), Sum::S224(d) => d.finalize().to_vec(), Sum::S256(d) => d.finalize().to_vec(), Sum::S384(d) => d.finalize().to_vec(), Sum::S512(d) => d.finalize().to_vec() } }
}
/// What is under way, by the place where the program keeps its own record of it.
static SUMS: Mutex<Option<HashMap<usize, Sum>>> = Mutex::new(None); static MACS: Mutex<Option<HashMap<usize, (Sum, Sum)>>> = Mutex::new(None);
unsafe fn sl<'a>(p: *const u8, n: usize) -> &'a [u8] { if n == 0 || p.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(p, n) } } }
fn give(o: *mut u8, v: &[u8]) { unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), o, v.len()) } }
macro_rules! sums { ($($k:literal $i:ident $u:ident $f:ident $a:ident)*) => { $(extern "sysv64" fn $i(x: usize) -> i32 { SUMS.lock().unwrap().get_or_insert_default().insert(x, Sum::new($k).unwrap()); 1 } extern "sysv64" fn $u(x: usize, p: *const u8, n: u32) -> i32 { if let Some(s) = SUMS.lock().unwrap().get_or_insert_default().get_mut(&x) { s.more(unsafe { sl(p, n as usize) }) } 1 } extern "sysv64" fn $f(o: *mut u8, x: usize) -> i32 { if let Some(s) = SUMS.lock().unwrap().get_or_insert_default().remove(&x) { give(o, &s.end()) } 1 } extern "sysv64" fn $a(p: *const u8, n: u32, o: *mut u8) -> usize { let mut s = Sum::new($k).unwrap(); s.more(unsafe { sl(p, n as usize) }); give(o, &s.end()); o as usize })* } }
sums! { 1 m5i m5u m5f m5a 5 s2i s2u s2f s2a 2 s3i s3u s3f s3a 3 s4i s4u s4f s4a 4 s5i s5u s5f s5a }
fn keyed(k: u32, key: &[u8]) -> Option<(Sum, Sum)> { let wide = if matches!(k, 3 | 4) { 128 } else { 64 }; let mut b = key.to_vec(); if b.len() > wide { let mut s = Sum::new(k)?; s.more(&b); b = s.end() } b.resize(wide, 0); let (mut i, mut o) = (Sum::new(k)?, Sum::new(k)?); i.more(&b.iter().map(|x| x ^ 0x36).collect::<Vec<_>>()); o.more(&b.iter().map(|x| x ^ 0x5c).collect::<Vec<_>>()); Some((i, o)) }
fn sealed((i, mut o): (Sum, Sum)) -> Vec<u8> { o.more(&i.end()); o.end() }
extern "sysv64" fn mac(k: u32, key: *const u8, kn: usize, p: *const u8, n: usize, o: *mut u8) { unsafe { if let Some(mut m) = keyed(k, sl(key, kn)) { m.0.more(sl(p, n)); give(o, &sealed(m)) } } }
extern "sysv64" fn mac_init(x: usize, k: u32, key: *const u8, kn: usize) { if let Some(m) = keyed(k, unsafe { sl(key, kn) }) { MACS.lock().unwrap().get_or_insert_default().insert(x, m); } }
extern "sysv64" fn mac_more(x: usize, p: *const u8, n: usize) { if let Some(m) = MACS.lock().unwrap().get_or_insert_default().get_mut(&x) { m.0.more(unsafe { sl(p, n) }) } }
extern "sysv64" fn mac_end(x: usize, o: *mut u8) { if let Some(m) = MACS.lock().unwrap().get_or_insert_default().remove(&x) { give(o, &sealed(m)) } }
#[allow(clippy::too_many_arguments)] extern "sysv64" fn stretched(_: u32, pw: *const u8, pn: usize, salt: *const u8, sn: usize, k: u32, rounds: u32, o: *mut u8, n: usize) -> i32 {
    let (pw, salt) = unsafe { (sl(pw, pn), sl(salt, sn)) }; let Some(base) = (if (1..=5).contains(&k) { keyed([0, 5, 2, 3, 4][k as usize - 1], pw) } else { None }) else { return -4300 }; let one = |b: &[u8]| { let mut m = base.clone(); m.0.more(b); sealed(m) };
    let mut out = vec![]; let mut i = 1u32; while out.len() < n { let mut u = one(&[salt, &i.to_be_bytes()].concat()); let mut t = u.clone(); for _ in 1..rounds { u = one(&u); for (a, b) in t.iter_mut().zip(&u) { *a ^= b } } out.extend(t); i += 1 } give(o, &out[..n]); 0
}

// ---- ciphers: AES, in blocks, chained, or as a counter
enum Key { K16(Box<aes::Aes128>), K24(Box<aes::Aes192>), K32(Box<aes::Aes256>) }
impl Key {
    fn new(k: &[u8]) -> Option<Key> { use aes::cipher::KeyInit; Some(match k.len() { 16 => Key::K16(Box::new(aes::Aes128::new_from_slice(k).ok()?)), 24 => Key::K24(Box::new(aes::Aes192::new_from_slice(k).ok()?)), 32 => Key::K32(Box::new(aes::Aes256::new_from_slice(k).ok()?)), _ => return None }) }
    fn go(&self, b: &mut [u8; 16], back: bool) { use aes::cipher::{BlockDecrypt, BlockEncrypt}; let g = aes::cipher::generic_array::GenericArray::from_mut_slice(b); match (self, back) { (Key::K16(k), false) => k.encrypt_block(g), (Key::K16(k), true) => k.decrypt_block(g), (Key::K24(k), false) => k.encrypt_block(g), (Key::K24(k), true) => k.decrypt_block(g), (Key::K32(k), false) => k.encrypt_block(g), (Key::K32(k), true) => k.decrypt_block(g) } }
}
struct Cipher { key: Key, back: bool, pad: bool, mode: u32, iv: [u8; 16], first: [u8; 16], rest: Vec<u8>, pos: usize }
impl Cipher {
    fn new(op: u32, alg: u32, opt: u32, mode: u32, key: &[u8], iv: *const u8) -> Result<Cipher, i32> { if alg != 0 { return Err(-4305) } let mut v = [0; 16]; if !iv.is_null() { v.copy_from_slice(unsafe { sl(iv, 16) }) } Ok(Cipher { key: Key::new(key).ok_or(-4310)?, back: op == 1, pad: opt & 1 != 0, mode: if opt & 2 != 0 { 1 } else { mode }, iv: v, first: v, rest: vec![], pos: 16 }) }
    fn block(&mut self, b: &[u8]) -> [u8; 16] { let mut x: [u8; 16] = b.try_into().unwrap(); if self.mode == 1 { self.key.go(&mut x, self.back); return x } if self.back { let c = x; self.key.go(&mut x, true); for (a, b) in x.iter_mut().zip(&self.iv) { *a ^= b } self.iv = c } else { for (a, b) in x.iter_mut().zip(&self.iv) { *a ^= b } self.key.go(&mut x, false); self.iv = x } x }
    fn more(&mut self, d: &[u8]) -> Vec<u8> {
        if self.mode == 4 { return d.iter().map(|b| { if self.pos == 16 { self.rest = { let mut x = self.iv; self.key.go(&mut x, false); x.to_vec() }; for c in self.iv.iter_mut().rev() { *c = c.wrapping_add(1); if *c != 0 { break } } self.pos = 0 } self.pos += 1; b ^ self.rest[self.pos - 1] }).collect() }
        let mut all = std::mem::take(&mut self.rest); all.extend(d); let keep = if self.back && self.pad && !all.is_empty() && all.len() % 16 == 0 { 16 } else { all.len() % 16 }; let n = all.len() - keep; let mut o = Vec::with_capacity(n); for b in all[..n].chunks(16) { o.extend(self.block(b)) } self.rest = all[n..].to_vec(); o
    }
    fn end(&mut self) -> Result<Vec<u8>, i32> { if self.mode == 4 { return Ok(vec![]) } let r = std::mem::take(&mut self.rest); if self.back { if !self.pad { return if r.is_empty() { Ok(vec![]) } else { Err(-4303) } } if r.len() != 16 { return if r.is_empty() { Ok(vec![]) } else { Err(-4304) } } let x = self.block(&r); let n = x[15] as usize; if n == 0 || n > 16 { return Err(-4304) } Ok(x[..16 - n].to_vec()) } else if self.pad { let n = 16 - r.len(); let mut b = r; b.resize(16, n as u8); Ok(self.block(&b).to_vec()) } else if r.is_empty() { Ok(vec![]) } else { Err(-4303) } }
}
fn out(v: Vec<u8>, o: *mut u8, room: usize, n: *mut usize) -> i32 { if !n.is_null() { unsafe { *n = v.len() } } if v.len() > room { return -4301 } give(o, &v); 0 }
#[allow(clippy::too_many_arguments)] extern "sysv64" fn crypt(op: u32, alg: u32, opt: u32, key: *const u8, kn: usize, iv: *const u8, p: *const u8, n: usize, o: *mut u8, room: usize, done: *mut usize) -> i32 { let mut c = match Cipher::new(op, alg, opt, 2, unsafe { sl(key, kn) }, iv) { Ok(c) => c, Err(e) => return e }; let mut v = c.more(unsafe { sl(p, n) }); match c.end() { Ok(e) => v.extend(e), Err(e) => return e } out(v, o, room, done) }
extern "sysv64" fn cc_new(op: u32, alg: u32, opt: u32, key: *const u8, kn: usize, iv: *const u8, o: *mut usize) -> i32 { match Cipher::new(op, alg, opt, 2, unsafe { sl(key, kn) }, iv) { Ok(c) => { unsafe { *o = Box::into_raw(Box::new(c)) as usize } 0 } Err(e) => e } }
#[allow(clippy::too_many_arguments)] extern "sysv64" fn cc_mode(op: u32, mode: u32, alg: u32, pad: u32, iv: *const u8, key: *const u8, kn: usize, _: usize, _: usize, _: i32, _: u32, o: *mut usize) -> i32 { if !matches!(mode, 1 | 2 | 4) { return -4305 } match Cipher::new(op, alg, pad & 1, mode, unsafe { sl(key, kn) }, iv) { Ok(c) => { unsafe { *o = Box::into_raw(Box::new(c)) as usize } 0 } Err(e) => e } }
extern "sysv64" fn cc_more(c: *mut Cipher, p: *const u8, n: usize, o: *mut u8, room: usize, done: *mut usize) -> i32 { out(unsafe { (*c).more(sl(p, n)) }, o, room, done) }
extern "sysv64" fn cc_end(c: *mut Cipher, o: *mut u8, room: usize, done: *mut usize) -> i32 { match unsafe { (*c).end() } { Ok(v) => out(v, o, room, done), Err(e) => e } }
extern "sysv64" fn cc_free(c: *mut Cipher) -> i32 { unsafe { drop(Box::from_raw(c)) } 0 }
extern "sysv64" fn cc_again(c: *mut Cipher, iv: *const u8) -> i32 { let c = unsafe { &mut *c }; c.iv = if iv.is_null() { [0; 16] } else { unsafe { sl(iv, 16) }.try_into().unwrap() }; c.first = c.iv; c.rest.clear(); c.pos = 16; 0 }
extern "sysv64" fn cc_size(c: *mut Cipher, n: usize, last: bool) -> usize { let c = unsafe { &*c }; if c.mode == 4 { n } else { (n + c.rest.len() + if last && c.pad { 16 } else { 0 }) / 16 * 16 } }

// ---- packing
fn unpack(b: &[u8], alg: u32, room: usize) -> Option<Vec<u8>> { use std::io::Read; let mut o = vec![]; match alg { 0x205 => { let _ = flate2::read::DeflateDecoder::new(b).take(room as u64).read_to_end(&mut o); } 0x801 => { lzfse_rust::LzfseDecoder::default().decode_bytes(b, &mut o).ok()?; } 0x900 => o = crate::car::short(b)?, 0x101 | 0x100 => o = lz4(b, alg == 0x100)?, _ => return None } Some(o) }
fn lz4(mut b: &[u8], framed: bool) -> Option<Vec<u8>> {
    let mut o: Vec<u8> = vec![]; if framed { while let Some(h) = b.get(..4) { let n = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize); match h { b"bv41" => { let k = n(8)?; let d = lz4(b.get(12..12 + k)?, false)?; o.extend(d); b = &b[12 + k..] } b"bv4-" => { let k = n(4)?; o.extend(b.get(8..8 + k)?); b = &b[8 + k..] } _ => break } } return Some(o) }
    let mut i = 0; while i < b.len() { let t = b[i] as usize; i += 1; let long = |mut n: usize, i: &mut usize| -> Option<usize> { if n == 15 { loop { let x = *b.get(*i)? as usize; *i += 1; n += x; if x != 255 { break } } } Some(n) }; let l = long(t >> 4, &mut i)?; o.extend(b.get(i..i + l)?); i += l; if i >= b.len() { break } let d = b[i] as usize | (*b.get(i + 1)? as usize) << 8; i += 2; let m = long(t & 15, &mut i)? + 4; if d == 0 || d > o.len() { return None } for _ in 0..m { o.push(o[o.len() - d]) } } Some(o)
}
fn pack(b: &[u8], alg: u32) -> Option<Vec<u8>> { use std::io::Write; match alg { 0x205 => { let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::new(5)); e.write_all(b).ok()?; e.finish().ok() } 0x801 => { let mut o = vec![]; lzfse_rust::LzfseEncoder::default().encode_bytes(b, &mut o).ok()?; Some(o) } _ => None } }
extern "sysv64" fn z_open(o: *mut u8, room: usize, p: *const u8, n: usize, _: usize, alg: u32) -> usize { match unpack(unsafe { sl(p, n) }, alg, room) { Some(v) => { let k = v.len().min(room); give(o, &v[..k]); k } None => 0 } }
extern "sysv64" fn z_pack(o: *mut u8, room: usize, p: *const u8, n: usize, _: usize, alg: u32) -> usize { match pack(unsafe { sl(p, n) }, alg) { Some(v) if v.len() <= room => { give(o, &v); v.len() } _ => 0 } }
#[repr(C)] struct Flow { to: *mut u8, room: usize, from: *const u8, n: usize, st: *mut Work }
struct Work { back: bool, alg: u32, got: Vec<u8>, done: Option<Vec<u8>>, at: usize, live: Option<flate2::Decompress> }
extern "sysv64" fn zs_init(s: &mut Flow, op: i32, alg: u32) -> i32 { s.st = Box::into_raw(Box::new(Work { back: op == 1, alg, got: vec![], done: None, at: 0, live: (op == 1 && alg == 0x205).then(|| flate2::Decompress::new(false)) })); 0 }
extern "sysv64" fn zs_go(s: &mut Flow, f: i32) -> i32 { unsafe {
    let w = &mut *s.st; if let Some(d) = &mut w.live { let (a, b) = (d.total_in(), d.total_out()); let r = d.decompress(sl(s.from, s.n), std::slice::from_raw_parts_mut(s.to, s.room), flate2::FlushDecompress::None); let (i, o) = ((d.total_in() - a) as usize, (d.total_out() - b) as usize); s.from = s.from.add(i); s.n -= i; s.to = s.to.add(o); s.room -= o; return match r { Ok(flate2::Status::StreamEnd) => 1, Ok(_) => 0, Err(_) => -1 } }
    w.got.extend(sl(s.from, s.n)); s.from = s.from.add(s.n); s.n = 0; if w.done.is_none() && (f & 1 != 0 || w.back && (w.got.ends_with(b"bvx$") || w.got.ends_with(b"bv4$"))) { match if w.back { unpack(&w.got, w.alg, usize::MAX) } else { pack(&w.got, w.alg) } { Some(v) => w.done = Some(v), None => return -1 } }
    let Some(v) = &w.done else { return 0 }; let k = (v.len() - w.at).min(s.room); give(s.to, &v[w.at..w.at + k]); w.at += k; s.to = s.to.add(k); s.room -= k; (w.at == v.len()) as i32
} }
extern "sysv64" fn zs_end(s: &mut Flow) -> i32 { if !s.st.is_null() { unsafe { drop(Box::from_raw(s.st)) } s.st = std::ptr::null_mut() } 0 }

// ---- compressed files
enum Gz { In(Vec<u8>, usize), Out(Box<flate2::write::GzEncoder<std::fs::File>>) }
extern "sysv64" fn gz_open(p: S, m: S) -> *mut Gz { use std::io::Read; let (p, m) = (crate::path::host(&string(p)), string(m)); let g = if m.contains('w') || m.contains('a') { let f = if m.contains('a') { std::fs::OpenOptions::new().append(true).create(true).open(p) } else { std::fs::File::create(p) }; let l = m.chars().find_map(|c| c.to_digit(10)).unwrap_or(6); f.ok().map(|f| Gz::Out(Box::new(flate2::write::GzEncoder::new(f, flate2::Compression::new(l))))) } else { std::fs::read(p).ok().and_then(|b| if b.starts_with(&[0x1f, 0x8b]) { let mut o = vec![]; flate2::read::MultiGzDecoder::new(&b[..]).read_to_end(&mut o).ok()?; Some(Gz::In(o, 0)) } else { Some(Gz::In(b, 0)) }) }; match g { Some(g) => Box::into_raw(Box::new(g)), None => { fail(2); std::ptr::null_mut() } } }
extern "sysv64" fn gz_read(g: &mut Gz, o: *mut u8, n: u32) -> i32 { let Gz::In(b, at) = g else { return -1 }; let k = (n as usize).min(b.len() - *at); give(o, &b[*at..*at + k]); *at += k; k as i32 }
extern "sysv64" fn gz_write(g: &mut Gz, p: *const u8, n: u32) -> i32 { use std::io::Write; let Gz::Out(w) = g else { return 0 }; if w.write_all(unsafe { sl(p, n as usize) }).is_ok() { n as i32 } else { 0 } }
extern "sysv64" fn gz_puts(g: &mut Gz, p: S) -> i32 { let b = c::bytes(p); gz_write(g, b.as_ptr(), b.len() as u32) }
extern "sysv64" fn gz_close(g: *mut Gz) -> i32 { if g.is_null() { return -2 } if let Gz::Out(w) = *unsafe { Box::from_raw(g) } && w.finish().is_err() { return -1 } 0 }
extern "sysv64" fn gz_gets(g: &mut Gz, o: *mut u8, n: i32) -> *mut u8 { let Gz::In(b, at) = g else { return std::ptr::null_mut() }; if *at >= b.len() || n < 1 { return std::ptr::null_mut() } let r = &b[*at..]; let k = r.iter().position(|c| *c == b'\n').map_or(r.len(), |i| i + 1).min(n as usize - 1); give(o, &r[..k]); unsafe { *o.add(k) = 0 } *at += k; o }
extern "sysv64" fn gz_getc(g: &mut Gz) -> i32 { let Gz::In(b, at) = g else { return -1 }; match b.get(*at) { Some(c) => { *at += 1; *c as i32 } None => -1 } }
extern "sysv64" fn gz_eof(g: &mut Gz) -> i32 { matches!(g, Gz::In(b, at) if *at >= b.len()) as i32 }
extern "sysv64" fn gz_seek(g: &mut Gz, n: i64, w: i32) -> i64 { let Gz::In(b, at) = g else { return -1 }; let p = match w { 0 => n, 1 => *at as i64 + n, _ => return -1 }; *at = p.clamp(0, b.len() as i64) as usize; *at as i64 }
extern "sysv64" fn gz_tell(g: &mut Gz) -> i64 { match g { Gz::In(_, at) => *at as i64, _ => 0 } }
extern "sysv64" fn gz_error(_: usize, e: *mut i32) -> S { if !e.is_null() { unsafe { *e = 0 } } c"".as_ptr() }

// ---- a tree of things in order
#[repr(C)] struct Leaf { key: usize, l: *mut Leaf, r: *mut Leaf }
type Cmp = extern "sysv64" fn(usize, usize) -> i32;
unsafe fn spot(k: usize, mut at: *mut *mut Leaf, f: Cmp) -> *mut *mut Leaf { unsafe { while !(*at).is_null() { let n = f(k, (**at).key); if n == 0 { break } at = if n < 0 { &raw mut (**at).l } else { &raw mut (**at).r } } at } }
extern "sysv64" fn tfind(k: usize, r: *const *mut Leaf, f: Cmp) -> *mut Leaf { if r.is_null() { return std::ptr::null_mut() } unsafe { *spot(k, r as *mut _, f) } }
extern "sysv64" fn tsearch(k: usize, r: *mut *mut Leaf, f: Cmp) -> *mut Leaf { if r.is_null() { return std::ptr::null_mut() } unsafe { let a = spot(k, r, f); if (*a).is_null() { *a = Box::into_raw(Box::new(Leaf { key: k, l: std::ptr::null_mut(), r: std::ptr::null_mut() })) } *a } }
extern "sysv64" fn tdelete(k: usize, r: *mut *mut Leaf, f: Cmp) -> *mut Leaf { if r.is_null() { return std::ptr::null_mut() } unsafe { let a = spot(k, r, f); let n = *a; if n.is_null() { return n } if (*n).l.is_null() { *a = (*n).r } else if (*n).r.is_null() { *a = (*n).l } else { let mut b = &raw mut (*n).r; while !(**b).l.is_null() { b = &raw mut (**b).l } let m = *b; *b = (*m).r; (*m).l = (*n).l; (*m).r = (*n).r; *a = m } drop(Box::from_raw(n)); if (*r).is_null() { r as *mut Leaf } else { *r } } }
extern "sysv64" fn twalk(r: *const Leaf, f: extern "sysv64" fn(*const Leaf, i32, i32)) { fn go(n: *const Leaf, d: i32, f: extern "sysv64" fn(*const Leaf, i32, i32)) { if n.is_null() { return } unsafe { if (*n).l.is_null() && (*n).r.is_null() { f(n, 3, d) } else { f(n, 0, d); go((*n).l, d + 1, f); f(n, 1, d); go((*n).r, d + 1, f); f(n, 2, d) } } } go(r, 0, f) }

// ---- data in pieces
extern "sysv64" fn dd_size(d: Id) -> usize { if d == 0 || !is(d, "NSData") { 0 } else { own::<Vec<u8>>(d).len() } }
extern "sysv64" fn dd_apply(d: Id, b: Id) -> bool { let n = dd_size(d); if n == 0 { return true } let p = own::<Vec<u8>>(d).as_ptr() as usize; let f: extern "sysv64" fn(Id, Id, usize, usize, usize) -> bool = unsafe { std::mem::transmute(*((b + 16) as *const usize)) }; f(b, d, 0, p, n) }
extern "sysv64" fn dd_join(a: Id, b: Id) -> Id { let g = |d| if dd_size(d) == 0 { vec![] } else { raw(d) }; put("NSData", [g(a), g(b)].concat()) }
extern "sysv64" fn dd_part(d: Id, at: usize, n: usize) -> Id { let v = if dd_size(d) == 0 { vec![] } else { raw(d) }; let a = at.min(v.len()); put("NSData", v[a..a.saturating_add(n).min(v.len())].to_vec()) }
extern "sysv64" fn dd_map(d: Id, p: *mut usize, n: *mut usize) -> Id { unsafe { if !p.is_null() { *p = if dd_size(d) == 0 { 0 } else { own::<Vec<u8>>(d).as_ptr() as usize } } if !n.is_null() { *n = dd_size(d) } } if d != 0 { retain(d) } else { put("NSData", Vec::<u8>::new()) } }

// ---- small things
extern "sysv64" fn act(_: usize, _: S, _: u32, b: Id) { call(b, 0, 0, 0); }
extern "sysv64" fn act_f(_: usize, _: S, _: u32, x: usize, f: extern "sysv64" fn(usize)) { f(x) }
extern "sysv64" fn no_cards() -> i32 { 0x8010_001du32 as i32 } extern "sysv64" fn uuid(o: *mut [u8; 16]) { let mut b = [0u8; 16]; c::random(&mut b); b[6] = b[6] & 15 | 0x40; b[8] = b[8] & 63 | 0x80; unsafe { *o = b } }
extern "sysv64" fn zero() -> usize { 0 } extern "sysv64" fn one() -> usize { 1 } extern "sysv64" fn minus() -> i64 { fail(78); -1 } extern "sysv64" fn nothing() {} extern "sysv64" fn none_d() -> f64 { 0. }
extern "sysv64" fn bits_all() -> i64 { 24 } extern "sysv64" fn bits_one() -> i64 { 8 } extern "sysv64" fn three() -> i64 { 3 } extern "sysv64" fn depth(_: Id, _: i64, _: i64, _: bool, e: *mut bool) -> i32 { if !e.is_null() { unsafe { *e = true } } 520 }
extern "sysv64" fn space() -> Id { ns("NSCalibratedRGBColorSpace") }
extern "sysv64" fn range_s(a: usize, n: usize) -> Id { ns(format!("{{{a}, {n}}}")) }
extern "sysv64" fn s_range(s: Id) -> Range { let v: Vec<usize> = text(s).split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect(); Range { at: v.first().copied().unwrap_or(0), n: v.get(1).copied().unwrap_or(0) } }
extern "sysv64" fn bindings_(r: *const u64, va: &mut Va) -> Id { let names = text(unsafe { *r } as Id); let mut v = vec![unsafe { *r.add(1) } as Id]; let k: Vec<&str> = names.split(',').map(str::trim).collect(); while v.len() < k.len() { v.push(va.int() as Id) } dict(k.into_iter().map(ns).zip(v).collect()) }
crate::open_end!(bindings, bindings_, 2);
extern "sysv64" fn iswdigit(c: i32) -> i32 { (48..58).contains(&c) as i32 } extern "sysv64" fn iswspace(c: i32) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_whitespace()) as i32 }
extern "sysv64" fn wctomb(o: *mut u8, c: u32) -> i32 { if o.is_null() { return 0 } match char::from_u32(c) { Some(c) => { let mut b = [0; 4]; let s = c.encode_utf8(&mut b); give(o, s.as_bytes()); s.len() as i32 } None => -1 } }
extern "sysv64" fn wcwidth(c: u32) -> i32 { match c { 0 => 0, 1..=31 | 127..=159 => -1, 0x300..=0x36f | 0x200b..=0x200f | 0xfe00..=0xfe0f => 0, 0x1100..=0x115f | 0x2e80..=0x303e | 0x3041..=0x33ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xa000..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1f64f | 0x1f900..=0x1f9ff | 0x20000..=0x3fffd => 2, _ => 1 } }
fn ok(r: std::io::Result<()>) -> i32 { match r { Ok(()) => 0, Err(e) => { fail(match e.kind() { std::io::ErrorKind::NotFound => 2, std::io::ErrorKind::AlreadyExists => 17, std::io::ErrorKind::PermissionDenied => 13, _ => 5 }); -1 } } }
extern "sysv64" fn copyfile(a: S, b: S, _: usize, f: u32) -> i32 { if f & 1 << 16 != 0 { return 0 } let (a, b) = (crate::path::host(&string(a)), crate::path::host(&string(b))); if f & 8 == 0 { return 0 } if f & 1 << 17 != 0 && b.exists() { fail(17); return -1 } fn all(a: &std::path::Path, b: &std::path::Path) -> std::io::Result<()> { if a.is_dir() { std::fs::create_dir_all(b)?; for e in std::fs::read_dir(a)? { let e = e?; all(&e.path(), &b.join(e.file_name()))? } Ok(()) } else { std::fs::copy(a, b).map(|_| ()) } } ok(if f & 1 << 15 != 0 { all(&a, &b) } else { std::fs::copy(a, b).map(|_| ()) }) }
extern "sysv64" fn renameat(x: i32, a: S, y: i32, b: S) -> i32 { let (a, b) = (string(a), string(b)); if x != -2 && !a.starts_with('/') || y != -2 && !b.starts_with('/') { fail(78); return -1 } ok(std::fs::rename(crate::path::host(&a), crate::path::host(&b))) }
extern "sysv64" fn mktemp(t: *mut u8) -> *mut u8 { let s = string(t as S); let k = s.len() - s.trim_end_matches('X').len(); let mut b = vec![0u8; k]; loop { c::random(&mut b); for (i, x) in b.iter().enumerate() { unsafe { *t.add(s.len() - k + i) = b"abcdefghijklmnopqrstuvwxyz0123456789"[*x as usize % 36] } } if !crate::path::host(&string(t as S)).exists() { return t } } }
extern "sysv64" fn ilogbf(v: f32) -> i32 { if v == 0. { i32::MIN + 1 } else if v.is_nan() { i32::MIN + 1 } else if v.is_infinite() { i32::MAX } else { (v as f64).abs().log2().floor() as i32 } }
extern "sysv64" fn groups(_: S, g: i32, o: *mut i32, n: *mut i32) -> i32 { unsafe { if *n > 0 { *o = g } *n = 1 } 1 }
extern "sysv64" fn all_bundles() -> Id { msg![Id; named("NSBundle").unwrap(), "allBundles"] }
extern "sysv64" fn s_turn(s: Id, r: *mut Range, how: Id, _: bool) -> bool { use unicode_normalization::{UnicodeNormalization, char::is_combining_mark}; let h = text(how).to_lowercase(); let _ = r; let t = text(s); let n: String = if h.contains("combining") || h.contains("diacritic") || h.contains("latin") { t.nfd().filter(|c| !is_combining_mark(*c)).nfc().collect() } else if h.contains("lower") { t.to_lowercase() } else if h.contains("upper") { t.to_uppercase() } else { return false }; msg![(); s, "setString:", ns(n) => Id]; true }
extern "sysv64" fn col_make(_: usize, _: u32, _: u32, o: *mut usize) -> i32 { unsafe { *o = 1 } 0 }
extern "sysv64" fn col_cmp(_: usize, a: *const u16, an: usize, b: *const u16, bn: usize, same: *mut u8, order: *mut i32) -> i32 { let g = |p: *const u16, n: usize| String::from_utf16_lossy(if n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n) } }); let (a, b) = (g(a, an), g(b, bn)); let o = crate::words::compare(&a, &b, 64 | 1) as i32; unsafe { if !same.is_null() { *same = (o == 0) as u8 } if !order.is_null() { *order = o } } 0 }
extern "sysv64" fn loc_make(_: S, o: *mut usize) -> i32 { unsafe { *o = 1 } 0 }
extern "sysv64" fn sec_words(e: i32) -> Id { retain(ns(match e { 0 => "No error.".into(), -25300 => "The specified item could not be found in the keychain.".to_string(), e => format!("OSStatus {e}") })) }
extern "sysv64" fn space_same() -> Id { msg![Id; 0, "self"] }
extern "sysv64" fn tag_type(class: Id, tag: Id, _: Id) -> Id { let (c, t) = (text(class), text(tag)); retain(ns(if c.contains("extension") { crate::logic::kind_of(&t).map_or(format!("dyn.{t}"), String::from) } else { format!("dyn.{t}") })) }
extern "sysv64" fn type_below(a: Id, b: Id) -> bool { crate::logic::kind_below(&text(a), &text(b)) }
extern "sysv64" fn type_same(a: Id, b: Id) -> bool { text(a) == text(b) }

pub fn all() -> Vec<T> { let _ = space_same as extern "sysv64" fn() -> Id; vec![table! {
    "_CC_MD5_Init" => m5i, "_CC_MD5_Update" => m5u, "_CC_MD5_Final" => m5f, "_CC_MD5" => m5a, "_CC_SHA224_Init" => s2i, "_CC_SHA224_Update" => s2u, "_CC_SHA224_Final" => s2f, "_CC_SHA224" => s2a, "_CC_SHA256_Init" => s3i, "_CC_SHA256_Update" => s3u, "_CC_SHA256_Final" => s3f, "_CC_SHA256" => s3a, "_CC_SHA384_Init" => s4i, "_CC_SHA384_Update" => s4u, "_CC_SHA384_Final" => s4f, "_CC_SHA384" => s4a, "_CC_SHA512_Init" => s5i, "_CC_SHA512_Update" => s5u, "_CC_SHA512_Final" => s5f, "_CC_SHA512" => s5a,
    "_CCHmac" => mac, "_CCHmacInit" => mac_init, "_CCHmacUpdate" => mac_more, "_CCHmacFinal" => mac_end, "_CCKeyDerivationPBKDF" => stretched, "_CCCrypt" => crypt, "_CCCryptorCreate" => cc_new, "_CCCryptorCreateWithMode" => cc_mode, "_CCCryptorUpdate" => cc_more, "_CCCryptorFinal" => cc_end, "_CCCryptorRelease" => cc_free, "_CCCryptorReset" => cc_again, "_CCCryptorGetOutputLength" => cc_size,
    "_compression_decode_buffer" => z_open, "_compression_encode_buffer" => z_pack, "_compression_decode_scratch_buffer_size" => zero, "_compression_encode_scratch_buffer_size" => zero, "_compression_stream_init" => zs_init, "_compression_stream_process" => zs_go, "_compression_stream_destroy" => zs_end,
    "_gzopen" => gz_open, "_gzopen64" => gz_open, "_gzread" => gz_read, "_gzwrite" => gz_write, "_gzputs" => gz_puts, "_gzclose" => gz_close, "_gzclose_r" => gz_close, "_gzclose_w" => gz_close, "_gzgets" => gz_gets, "_gzgetc" => gz_getc, "_gzeof" => gz_eof, "_gzseek" => gz_seek, "_gztell" => gz_tell, "_gzerror" => gz_error, "_gzbuffer" => zero, "_gzflush" => zero,
    "_tfind" => tfind, "_tsearch" => tsearch, "_tdelete" => tdelete, "_twalk" => twalk,
    "_dispatch_data_get_size" => dd_size, "_dispatch_data_apply" => dd_apply, "_dispatch_data_create_concat" => dd_join, "_dispatch_data_create_subrange" => dd_part, "_dispatch_data_create_map" => dd_map,
    "_os_activity_initiate" => act, "__os_activity_initiate" => act, "_os_activity_initiate_f" => act_f, "__os_activity_initiate_f" => act_f, "_os_activity_apply" => nothing,
    "_NSBitsPerPixelFromDepth" => bits_all, "_NSBitsPerSampleFromDepth" => bits_one, "_NSNumberOfColorComponents" => three, "_NSColorSpaceFromDepth" => space, "_NSPlanarFromDepth" => zero, "_NSBestDepth" => depth, "_NSStringFromRange" => range_s, "_NSRangeFromString" => s_range, "__NSDictionaryOfVariableBindings" => bindings, "_CGDisplayRotation" => none_d, "_CGGetDisplaysWithRect" => one,
    "_iswdigit" => iswdigit, "_iswspace" => iswspace, "_wctomb" => wctomb, "_wcwidth" => wcwidth, "_copyfile" => copyfile, "_renameat" => renameat, "_mktemp" => mktemp, "_ilogbf" => ilogbf, "_getgrouplist" => groups, "_lchflags" => zero, "_fsetxattr" => minus, "_fgetxattr" => minus, "_listxattr" => zero, "_getpwent" => zero, "_setpwent" => nothing, "_endpwent" => nothing, "_getservbyname" => zero, "_killpg" => minus, "_chroot" => minus, "_shm_open" => minus, "_shm_unlink" => minus, "_shmget" => minus, "_shmat" => minus, "_shmdt" => minus, "_shmctl" => minus, "_waitid" => minus, "_vm_remap" => one, "_ptrace" => zero, "_SMLoginItemSetEnabled" => one, "_SCardEstablishContext" => no_cards, "_SCardIsValidContext" => no_cards, "_SCardListReaders" => no_cards, "_SCardReleaseContext" => no_cards, "_SCardConnect" => no_cards, "_SCardReconnect" => no_cards, "_SCardDisconnect" => no_cards, "_SCardStatus" => no_cards, "_SCardTransmit" => no_cards, "_SCardBeginTransaction" => no_cards, "_SCardEndTransaction" => no_cards, "_SCardGetStatusChange" => no_cards, "_uuid_generate_random" => uuid, "_uuid_generate_time" => uuid, "_cfsetspeed" => zero, "_cfgetispeed" => zero, "_cfgetospeed" => zero, "_tcflush" => zero, "_tcdrain" => zero, "_tcflow" => zero, "_tcsendbreak" => zero, "_os_trace_debug_enabled" => zero, "_os_trace_info_enabled" => zero, "__os_trace_with_buffer" => nothing, "_os_trace_get_type" => zero,
    "_CFBundleGetAllBundles" => all_bundles, "_CFStringTransform" => s_turn, "_UCCreateCollator" => col_make, "_UCCompareText" => col_cmp, "_UCDisposeCollator" => zero, "_LocaleRefFromLocaleString" => loc_make, "_SecCopyErrorMessageString" => sec_words, "_CTFontCopyNameForGlyph" => zero, "_CFNumberFormatterCopyProperty" => zero,  "_CFURLEnumeratorCreateForMountedVolumes" => zero, "_CFURLEnumeratorGetNextURL" => one, "_CFNetworkCopySystemProxySettings" => zero,
    "_dispatch_io_create" => zero, "_dispatch_io_create_with_io" => zero, "_dispatch_io_close" => nothing, "_dispatch_io_read" => nothing, "_dispatch_io_write" => nothing, "_dispatch_io_barrier" => nothing, "_dispatch_io_set_low_water" => nothing,
    "_UTTypeCreatePreferredIdentifierForTag" => tag_type, "_UTTypeConformsTo" => type_below, "_UTTypeEqual" => type_same, "_UTTypeIsDeclared" => one, "_UTTypeIsDynamic" => zero,
}] }

#[cfg(test)] mod tests {
    use super::*;
    fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
    #[test] fn sums_and_ciphers() {
        let mut m = keyed(2, b"Jefe").unwrap(); m.0.more(b"what do ya want for nothing?"); assert!(hex(&sealed(m)).starts_with("5bdcc146bf60754e6a042426089575c7"));
        let mut o = [0u8; 20]; stretched(2, b"password".as_ptr(), 8, b"salt".as_ptr(), 4, 1, 2, o.as_mut_ptr(), 20); assert_eq!(hex(&o), "ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957");
        let (k, t) = ([7u8; 16], b"a text that is longer than one block"); let (mut a, mut b, mut n) = ([0u8; 64], [0u8; 64], 0usize); assert_eq!(crypt(0, 0, 1, k.as_ptr(), 16, std::ptr::null(), t.as_ptr(), t.len(), a.as_mut_ptr(), 64, &mut n), 0); assert_eq!(n, 48); let m = n; assert_eq!(crypt(1, 0, 1, k.as_ptr(), 16, std::ptr::null(), a.as_ptr(), m, b.as_mut_ptr(), 64, &mut n), 0); assert_eq!(&b[..n], t);
    }
    #[test] fn packing_and_trees() {
        let t = b"again and again and again and again".repeat(20); for a in [0x205, 0x801] { let p = pack(&t, a).unwrap(); assert!(p.len() < t.len()); assert_eq!(unpack(&p, a, t.len()).unwrap(), t) }
        extern "sysv64" fn cmp(a: usize, b: usize) -> i32 { a.cmp(&b) as i32 } let mut r: *mut Leaf = std::ptr::null_mut(); for k in [5, 2, 8, 1, 9, 3] { tsearch(k, &mut r, cmp); } assert!(!tfind(8, &r, cmp).is_null()); tdelete(5, &mut r, cmp); assert!(tfind(5, &r, cmp).is_null()); assert!(!tfind(3, &r, cmp).is_null());
    }
}
