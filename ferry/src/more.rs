//! Smaller libraries: zlib, iconv, chance, and what a program asks about itself.
use crate::c::{self, P, S, T, string};
use crate::table;
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
#[repr(C)]
struct Z { inp: *const u8, n_in: u32, t_in: u64, out: *mut u8, n_out: u32, t_out: u64, msg: usize, st: usize, a: usize, f: usize, o: usize, kind: i32, adler: u64, r: u64 }
enum Zs { In(Box<Decompress>, i32), Out(Box<Compress>) }
fn z_go(z: &mut Z, fl: i32, out: bool) -> i32 {
    if z.st == 0 { return -2 }
    let s = unsafe { &mut *(z.st as *mut Zs) };
    let (i, o) = unsafe { (if z.n_in == 0 { &[] } else { std::slice::from_raw_parts(z.inp, z.n_in as usize) }, if z.n_out == 0 { &mut [] } else { std::slice::from_raw_parts_mut(z.out, z.n_out as usize) }) };
    let (r, a, b) = match s {
        Zs::In(d, _) if !out => { let w = (d.total_in(), d.total_out()); let r = d.decompress(i, o, if fl == 4 { FlushDecompress::Finish } else { FlushDecompress::None }).map_err(|e| e.needs_dictionary().is_some()); (r, d.total_in() - w.0, d.total_out() - w.1) }
        Zs::Out(d) if out => { let w = (d.total_in(), d.total_out()); let r = d.compress(i, o, match fl { 0 => FlushCompress::None, 1 => FlushCompress::Partial, 2 => FlushCompress::Sync, 3 => FlushCompress::Full, _ => FlushCompress::Finish }).map_err(|_| false); (r, d.total_in() - w.0, d.total_out() - w.1) }
        _ => return -2,
    };
    unsafe { z.inp = z.inp.add(a as usize); z.out = z.out.add(b as usize) }
    z.n_in -= a as u32; z.n_out -= b as u32; z.t_in += a; z.t_out += b;
    match r { Ok(Status::Ok) => if a + b == 0 { -5 } else { 0 }, Ok(Status::BufError) => -5, Ok(Status::StreamEnd) => 1, Err(true) => 2, Err(false) => { z.msg = c"incorrect data".as_ptr() as usize; -3 } }
}
fn z_set(z: &mut Z, s: Zs) -> i32 { z.st = Box::into_raw(Box::new(s)) as usize; z.t_in = 0; z.t_out = 0; z.msg = 0; 0 }
fn inflater(w: i32) -> Box<Decompress> { Box::new(if w < 0 { Decompress::new(false) } else if w > 15 { Decompress::new_gzip(15) } else { Decompress::new(true) }) }
extern "sysv64" fn inflate_init(z: &mut Z) -> i32 { z_set(z, Zs::In(inflater(15), 15)) }
extern "sysv64" fn inflate_init2(z: &mut Z, w: i32) -> i32 { z_set(z, Zs::In(inflater(w), w)) }
extern "sysv64" fn inflate(z: &mut Z, f: i32) -> i32 { z_go(z, f, false) }
extern "sysv64" fn inflate_reset2(z: &mut Z, w: i32) -> i32 { z_end(z); z_set(z, Zs::In(inflater(w), w)) }
extern "sysv64" fn inflate_reset(z: &mut Z) -> i32 { let w = match unsafe { &*(z.st as *const Zs) } { Zs::In(_, w) => *w, _ => return -2 }; z_end(z); z_set(z, Zs::In(inflater(w), w)) }
extern "sysv64" fn z_end(z: &mut Z) -> i32 { if z.st != 0 { unsafe { drop(Box::from_raw(z.st as *mut Zs)) } z.st = 0 } 0 }
extern "sysv64" fn deflate_init(z: &mut Z, l: i32) -> i32 { deflate_init2(z, l, 8, 15, 8, 0) }
extern "sysv64" fn deflate_init2(z: &mut Z, l: i32, _: i32, w: i32, _: i32, _: i32) -> i32 { let l = Compression::new(if l < 0 { 6 } else { l as u32 }); z_set(z, Zs::Out(Box::new(if w < 0 { Compress::new(l, false) } else if w > 15 { Compress::new_gzip(l, 15) } else { Compress::new(l, true) }))) }
extern "sysv64" fn deflate(z: &mut Z, f: i32) -> i32 { z_go(z, f, true) }
extern "sysv64" fn deflate_reset(z: &mut Z) -> i32 { match unsafe { &mut *(z.st as *mut Zs) } { Zs::Out(d) => d.reset(), _ => return -2 } z.t_in = 0; z.t_out = 0; 0 }
extern "sysv64" fn bound(_: P, n: u64) -> u64 { n + n / 1000 + 64 + 13 }
extern "sysv64" fn compress_bound(n: u64) -> u64 { bound(std::ptr::null_mut(), n) }
extern "sysv64" fn compress2(o: *mut u8, n: *mut u64, i: *const u8, k: u64, l: i32) -> i32 { let mut d = Compress::new(Compression::new(if l < 0 { 6 } else { l as u32 }), true); unsafe { match d.compress(std::slice::from_raw_parts(i, k as usize), std::slice::from_raw_parts_mut(o, *n as usize), FlushCompress::Finish) { Ok(Status::StreamEnd) => { *n = d.total_out(); 0 } _ => -5 } } }
extern "sysv64" fn compress(o: *mut u8, n: *mut u64, i: *const u8, k: u64) -> i32 { compress2(o, n, i, k, 6) }
extern "sysv64" fn uncompress(o: *mut u8, n: *mut u64, i: *const u8, k: u64) -> i32 { let mut d = Decompress::new(true); unsafe { match d.decompress(std::slice::from_raw_parts(i, k as usize), std::slice::from_raw_parts_mut(o, *n as usize), FlushDecompress::Finish) { Ok(Status::StreamEnd) => { *n = d.total_out(); 0 } Ok(_) => -5, Err(_) => -3 } } }
extern "sysv64" fn crc32(c: u64, b: *const u8, n: u32) -> u64 { if b.is_null() { return 0 } let mut c = !(c as u32); static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new(); let t = T.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 != 0 { 0xedb8_8320 ^ c >> 1 } else { c >> 1 }))); for x in unsafe { std::slice::from_raw_parts(b, n as usize) } { c = t[((c ^ *x as u32) & 255) as usize] ^ c >> 8 } !c as u64 }
extern "sysv64" fn adler32(a: u64, b: *const u8, n: u32) -> u64 { if b.is_null() { return 1 } let (mut x, mut y) = (a & 0xffff, a >> 16 & 0xffff); for v in unsafe { std::slice::from_raw_parts(b, n as usize) } { x = (x + *v as u64) % 65521; y = (y + x) % 65521 } y << 16 | x }
extern "sysv64" fn zversion() -> S { c"1.2.12".as_ptr() }

// ---- letters in other codes
#[derive(Clone, Copy, PartialEq)] enum Code { U8, U16(bool), U32(bool), Latin }
fn code(s: &str) -> Option<Code> { Some(match s.to_uppercase().split("//").next().unwrap() { "UTF-8" | "UTF8" | "UTF-8-MAC" | "UTF8-MAC" | "" => Code::U8, "UTF-16" | "UTF-16BE" | "UCS-2BE" | "UCS-2" => Code::U16(true), "UTF-16LE" | "UCS-2LE" => Code::U16(false), "UTF-32" | "UTF-32BE" | "UCS-4" => Code::U32(true), "UTF-32LE" | "UCS-4LE" | "WCHAR_T" | "UCS-4-INTERNAL" => Code::U32(false), "ISO-8859-1" | "LATIN1" | "ASCII" | "US-ASCII" | "CP1252" | "WINDOWS-1252" => Code::Latin, _ => return None }) }
extern "sysv64" fn iconv_open(to: S, from: S) -> usize { match (code(&string(to)), code(&string(from))) { (Some(a), Some(b)) => Box::into_raw(Box::new((a, b))) as usize, _ => { c::fail(22); usize::MAX } } }
extern "sysv64" fn iconv_close(h: usize) -> i32 { unsafe { drop(Box::from_raw(h as *mut (Code, Code))) } 0 }
extern "sysv64" fn iconv(h: usize, i: *mut *const u8, n: *mut usize, o: *mut *mut u8, m: *mut usize) -> usize {
    if i.is_null() || unsafe { (*i).is_null() } { return 0 }
    let (to, from) = unsafe { *(h as *const (Code, Code)) };
    unsafe { while *n > 0 {
        let b = std::slice::from_raw_parts(*i, *n);
        let (ch, k) = match from {
            Code::Latin => (b[0] as char, 1),
            Code::U8 => { let w = match b[0] { 0..=0x7f => 1, 0xc2..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf4 => 4, _ => { c::fail(92); return usize::MAX } }; if b.len() < w { c::fail(22); return usize::MAX } match std::str::from_utf8(&b[..w]) { Ok(s) => (s.chars().next().unwrap(), w), Err(_) => { c::fail(92); return usize::MAX } } }
            Code::U16(be) => { let u = |k: usize| b.get(k..k + 2).map(|x| if be { u16::from_be_bytes([x[0], x[1]]) } else { u16::from_le_bytes([x[0], x[1]]) }); let Some(a) = u(0) else { c::fail(22); return usize::MAX }; if (0xd800..0xdc00).contains(&a) { let Some(z) = u(2) else { c::fail(22); return usize::MAX }; match char::decode_utf16([a, z]).next() { Some(Ok(c)) => (c, 4), _ => { c::fail(92); return usize::MAX } } } else { (char::from_u32(a as u32).unwrap_or('\u{fffd}'), 2) } }
            Code::U32(be) => { let Some(x) = b.get(..4) else { c::fail(22); return usize::MAX }; let x = [x[0], x[1], x[2], x[3]]; match char::from_u32(if be { u32::from_be_bytes(x) } else { u32::from_le_bytes(x) }) { Some(c) => (c, 4), None => { c::fail(92); return usize::MAX } } }
        };
        let mut v = vec![];
        match to { Code::U8 => { let mut t = [0; 4]; v.extend(ch.encode_utf8(&mut t).bytes()) } Code::Latin => v.push(if (ch as u32) < 256 { ch as u8 } else { b'?' }), Code::U16(be) => { let mut t = [0; 2]; for u in ch.encode_utf16(&mut t) { v.extend(if be { u.to_be_bytes() } else { u.to_le_bytes() }) } } Code::U32(be) => v.extend(if be { (ch as u32).to_be_bytes() } else { (ch as u32).to_le_bytes() }) }
        if v.len() > *m { c::fail(7); return usize::MAX }
        std::ptr::copy_nonoverlapping(v.as_ptr(), *o, v.len()); *o = (*o).add(v.len()); *m -= v.len(); *i = (*i).add(k); *n -= k;
    } }
    0
}
extern "sysv64" fn sec_random(_: P, n: usize, b: *mut u8) -> i32 { c::random(unsafe { std::slice::from_raw_parts_mut(b, n) }); 0 }

// ---- what is loaded
static EAR: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(vec![]);
type Ear = extern "sysv64" fn(usize, usize);
/// A library that wants to know of every part of the program: those that are there, and later each new one.
extern "sysv64" fn on_added(f: usize) { EAR.lock().unwrap().push(f); let g: Ear = unsafe { std::mem::transmute(f) }; for i in crate::images() { g(i.base, i.slide) } }
pub fn added(l: &[&'static crate::macho::Image]) { let e = EAR.lock().unwrap().clone(); for f in e { let g: Ear = unsafe { std::mem::transmute(f) }; for i in l { g(i.base, i.slide) } } }
extern "sysv64" fn image_count() -> u32 { crate::images().len() as u32 }
extern "sysv64" fn image_header(i: u32) -> usize { crate::images().get(i as usize).map_or(0, |i| i.base) }
extern "sysv64" fn image_slide(i: u32) -> usize { crate::images().get(i as usize).map_or(0, |i| i.slide) }
extern "sysv64" fn image_name(i: u32) -> S { crate::images().get(i as usize).map_or(std::ptr::null(), |i| c::keep(&crate::path::mac(&i.path))) }
extern "sysv64" fn dlsym(h: usize, n: S) -> usize { let n = format!("_{}", string(n)); let own = crate::images().into_iter().find(|i| i.base == h).and_then(|i| i.exports.get(&n).copied()); own.or_else(|| crate::find(&n)).unwrap_or_else(|| { *WRONG.lock().unwrap() = Some(format!("symbol not found: {n}")); 0 }) }
extern "sysv64" fn dlopen(p: S, _: i32) -> usize { if p.is_null() { return 1 } let p = string(p); match crate::open_lib(&p) { Ok(h) => h, Err(e) => { if std::env::var_os("FERRY_TELL").is_some() && crate::path::host(&p).exists() { eprintln!("ferry: {p}: {e}") } *WRONG.lock().unwrap() = Some(format!("{p}: {e}")); 0 } } }
static WRONG: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
extern "sysv64" fn dlclose(_: usize) -> i32 { 0 }
/// What went wrong since it was last asked.
extern "sysv64" fn dlerror() -> S { WRONG.lock().unwrap().take().map_or(std::ptr::null(), |e| c::keep(&e)) }
#[repr(C)] struct Info { file: S, base: usize, name: S, at: usize }
extern "sysv64" fn dladdr(a: usize, o: &mut Info) -> i32 { let l = crate::images(); let Some(i) = l.iter().find(|i| a >= i.base && a < i.base + i.size) else { return 0 }; let near = i.exports.iter().filter(|e| *e.1 <= a).max_by_key(|e| *e.1); *o = Info { file: c::keep(&crate::path::mac(&i.path)), base: i.base, name: near.map_or(std::ptr::null(), |e| c::keep(e.0.trim_start_matches('_'))), at: near.map_or(0, |e| *e.1) }; 1 }
#[repr(C)] struct Unwind { head: usize, eh: usize, eh_n: usize, cu: usize, cu_n: usize }
/// For the C++ library: where the program says how to walk back up its stack.
extern "sysv64" fn find_unwind(a: usize, o: &mut Unwind) -> i32 { let l = crate::images(); let Some(i) = l.iter().find(|i| a >= i.base && a < i.base + i.size) else { return 0 }; let (e, u) = (i.sec("__eh_frame").unwrap_or((0, 0)), i.sec("__unwind_info").unwrap_or((0, 0))); *o = Unwind { head: i.base, eh: e.0, eh_n: e.1, cu: u.0, cu_n: u.1 }; 1 }
extern "sysv64" fn none() -> usize { 0 }
/// Without a C++ library nothing can be thrown: "end of stack".
extern "sysv64" fn no_throw() -> i32 { 5 }

pub fn all() -> Vec<T> { vec![table! {
    "_inflateInit_" => inflate_init, "_inflateInit2_" => inflate_init2, "_inflate" => inflate, "_inflateEnd" => z_end, "_inflateReset" => inflate_reset, "_inflateReset2" => inflate_reset2, "_deflateInit_" => deflate_init, "_deflateInit2_" => deflate_init2, "_deflate" => deflate, "_deflateEnd" => z_end, "_deflateReset" => deflate_reset, "_deflateBound" => bound, "_compressBound" => compress_bound, "_compress" => compress, "_compress2" => compress2, "_uncompress" => uncompress, "_crc32" => crc32, "_adler32" => adler32, "_zlibVersion" => zversion,
    "_iconv_open" => iconv_open, "_iconv" => iconv, "_iconv_close" => iconv_close, "_SecRandomCopyBytes" => sec_random,
    "__dyld_image_count" => image_count, "__dyld_get_image_header" => image_header, "__dyld_get_image_vmaddr_slide" => image_slide, "__dyld_get_image_name" => image_name, "__dyld_find_unwind_sections" => find_unwind, "__dyld_register_func_for_add_image" => on_added, "_objc_addLoadImageFunc" => on_added, "__dyld_register_func_for_remove_image" => none, "_dlsym" => dlsym, "_dlopen" => dlopen, "_dlclose" => dlclose, "_dlerror" => dlerror, "_dladdr" => dladdr,
}] }
/// Only there while no library brings real ones.
pub fn weak() -> T { table! { "__Unwind_RaiseException" => no_throw, "__Unwind_Resume" => none, "__Unwind_Backtrace" => no_throw, "__Unwind_DeleteException" => none, "__Unwind_GetCFA" => none, "__Unwind_GetDataRelBase" => none, "__Unwind_GetIP" => none, "__Unwind_GetIPInfo" => none, "__Unwind_GetLanguageSpecificData" => none, "__Unwind_GetRegionStart" => none, "__Unwind_GetTextRelBase" => none, "__Unwind_SetGR" => none, "__Unwind_SetIP" => none, "_dispatch_release" => none, "_dispatch_retain" => none } }
