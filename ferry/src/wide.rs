//! Wide letters, and everything that takes a locale. There is one: the plain one, in UTF-8.
use crate::c::{self, S, T, Va, fail, string};
use crate::{open_end, sync, table};
use std::time::Duration;
type W = *const i32;
fn of(s: W) -> String { let mut v = String::new(); let mut i = 0; unsafe { while *s.add(i) != 0 { v.push(char::from_u32(*s.add(i) as u32).unwrap_or('\u{fffd}')); i += 1 } } v }
fn call<A, R>(n: &str, a: A) -> R where A: Args<R> { a.go(crate::find(n).unwrap()) }
trait Args<R> { fn go(self, f: usize) -> R; }
impl<A, B, R> Args<R> for (A, B) { fn go(self, f: usize) -> R { let f: extern "sysv64" fn(A, B) -> R = unsafe { std::mem::transmute(f) }; f(self.0, self.1) } }
impl<A, B, C, R> Args<R> for (A, B, C) { fn go(self, f: usize) -> R { let f: extern "sysv64" fn(A, B, C) -> R = unsafe { std::mem::transmute(f) }; f(self.0, self.1, self.2) } }
impl<A, B, C, D, R> Args<R> for (A, B, C, D) { fn go(self, f: usize) -> R { let f: extern "sysv64" fn(A, B, C, D) -> R = unsafe { std::mem::transmute(f) }; f(self.0, self.1, self.2, self.3) } }
extern "sysv64" fn one() -> usize { 1 }
extern "sysv64" fn zero() -> usize { 0 }
extern "sysv64" fn minus() -> i64 { -1 }
extern "sysv64" fn mb_max(_: usize) -> i32 { 4 }
extern "sysv64" fn low(c: i32, _: usize) -> i32 { char::from_u32(c as u32).map_or(c, |c| c.to_lowercase().next().unwrap() as i32) }
extern "sysv64" fn up(c: i32, _: usize) -> i32 { char::from_u32(c as u32).map_or(c, |c| c.to_uppercase().next().unwrap() as i32) }
extern "sysv64" fn rune(c: i32, f: u64, _: usize) -> i32 { call("___maskrune", (c, f)) }
/// The next letter of a text: how many bytes it takes. -1 is wrong, -2 isn't finished.
fn next(s: *const u8, n: usize) -> (i64, char) { if n == 0 { return (-2, '\0') } let b = unsafe { *s }; let w = match b { 0..=0x7f => return (if b == 0 { 0 } else { 1 }, b as char), 0xc2..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf4 => 4, _ => return (-1, '\0') }; if n < w { return (-2, '\0') } match std::str::from_utf8(unsafe { std::slice::from_raw_parts(s, w) }) { Ok(t) => (w as i64, t.chars().next().unwrap()), Err(_) => (-1, '\0') } }
extern "sysv64" fn mbrtowc(o: *mut i32, s: *const u8, n: usize, _: usize, _: usize) -> i64 { if s.is_null() { return 0 } let (k, c) = next(s, n); if k == -1 { fail(92); } if k >= 0 && !o.is_null() { unsafe { *o = c as i32 } } k }
extern "sysv64" fn mbtowc(o: *mut i32, s: *const u8, n: usize, _: usize) -> i32 { mbrtowc(o, s, n, 0, 0).max(-1) as i32 }
extern "sysv64" fn mbrlen(s: *const u8, n: usize, _: usize, _: usize) -> i64 { mbrtowc(std::ptr::null_mut(), s, n, 0, 0) }
extern "sysv64" fn mbsn(o: *mut i32, p: *mut *const u8, n: usize, max: usize, _: usize, _: usize) -> i64 { unsafe { let (mut s, mut left, mut k) = (*p, n, 0); while left > 0 && (o.is_null() || k < max) { let (w, c) = next(s, left.min(4)); if w == -1 { fail(92); return -1 } if w == -2 { break } if !o.is_null() { *o.add(k) = c as i32 } if w == 0 { if !o.is_null() { *p = std::ptr::null() } return k as i64 } s = s.add(w as usize); left -= w as usize; k += 1 } if !o.is_null() { *p = s } k as i64 } }
extern "sysv64" fn mbs(o: *mut i32, p: *mut *const u8, max: usize, a: usize, b: usize) -> i64 { mbsn(o, p, usize::MAX / 2, max, a, b) }
extern "sysv64" fn wcrtomb(o: *mut u8, c: i32, _: usize, _: usize) -> i64 { if o.is_null() { return 1 } match char::from_u32(c as u32) { Some(c) => { let mut b = [0; 4]; let t = c.encode_utf8(&mut b); unsafe { std::ptr::copy_nonoverlapping(t.as_ptr(), o, t.len()) } t.len() as i64 } None => { fail(92); -1 } } }
extern "sysv64" fn wcsn(o: *mut u8, p: *mut W, n: usize, max: usize, _: usize, _: usize) -> i64 { unsafe { let (mut s, mut k) = (*p, 0); for _ in 0..n { let mut b = [0u8; 4]; let w = wcrtomb(b.as_mut_ptr(), *s, 0, 0); if w < 0 { return -1 } if !o.is_null() { if k + w as usize > max { break } std::ptr::copy_nonoverlapping(b.as_ptr(), o.add(k), w as usize) } if *s == 0 { if !o.is_null() { *p = std::ptr::null() } return k as i64 } k += w as usize; s = s.add(1) } if !o.is_null() { *p = s } k as i64 } }
extern "sysv64" fn btowc(c: i32, _: usize) -> i32 { if (0..128).contains(&c) { c } else { -1 } }
extern "sysv64" fn wcslen(s: W) -> usize { let mut n = 0; unsafe { while *s.add(n) != 0 { n += 1 } } n }
extern "sysv64" fn wcscoll(a: W, b: W, _: usize) -> i32 { of(a).cmp(&of(b)) as i32 }
extern "sysv64" fn wmemchr(s: W, c: i32, n: usize) -> W { unsafe { (0..n).map(|i| s.add(i)).find(|p| **p == c).unwrap_or(std::ptr::null()) } }
extern "sysv64" fn wmemcmp(a: W, b: W, n: usize) -> i32 { unsafe { (0..n).map(|i| (*a.add(i), *b.add(i))).find(|x| x.0 != x.1).map_or(0, |x| if x.0 < x.1 { -1 } else { 1 }) } }
extern "sysv64" fn wmemcpy(d: *mut i32, s: W, n: usize) -> *mut i32 { unsafe { std::ptr::copy(s, d, n) } d }
extern "sysv64" fn wmemset(d: *mut i32, c: i32, n: usize) -> *mut i32 { unsafe { for i in 0..n { *d.add(i) = c } } d }
extern "sysv64" fn wcscmp(a: W, b: W) -> i32 { of(a).cmp(&of(b)) as i32 }
extern "sysv64" fn wcscpy(d: *mut i32, s: W) -> *mut i32 { wmemcpy(d, s, wcslen(s) + 1) }
extern "sysv64" fn wcschr(s: W, c: i32) -> W { wmemchr(s, c, wcslen(s) + 1) }
extern "sysv64" fn wxfrm(d: *mut i32, s: W, n: usize, _: usize) -> usize { let k = wcslen(s); if n > 0 { let m = k.min(n - 1); wmemcpy(d, s, m); unsafe { *d.add(m) = 0 } } k }
extern "sysv64" fn sxfrm(d: *mut u8, s: S, n: usize, _: usize) -> usize { let b = c::bytes(s); c::put(d, n, b); b.len() }
extern "sysv64" fn scoll(a: S, b: S, _: usize) -> i32 { c::bytes(a).cmp(c::bytes(b)) as i32 }
/// Numbers out of wide texts go through the plain ones.
fn narrow<R>(s: W, e: *mut W, f: impl FnOnce(S, *mut S) -> R) -> R { let t = std::ffi::CString::new(of(s)).unwrap_or_default(); let mut z = t.as_ptr(); let r = f(t.as_ptr(), &mut z); if !e.is_null() { let n = string(t.as_ptr())[..z as usize - t.as_ptr() as usize].chars().count(); unsafe { *e = s.add(n) } } r }
extern "sysv64" fn wcstol(s: W, e: *mut W, b: i32) -> i64 { narrow(s, e, |s, e| call("_strtol", (s, e, b))) }
extern "sysv64" fn wcstoul(s: W, e: *mut W, b: i32) -> u64 { narrow(s, e, |s, e| call("_strtoul", (s, e, b))) }
extern "sysv64" fn wcstod(s: W, e: *mut W) -> f64 { narrow(s, e, |s, e| c::strtod(s, e)) }
extern "sysv64" fn wcstof(s: W, e: *mut W) -> f32 { wcstod(s, e) as f32 }
extern "sysv64" fn strtod_l(s: S, e: *mut S, _: usize) -> f64 { c::strtod(s, e) }
extern "sysv64" fn strtof_l(s: S, e: *mut S, _: usize) -> f32 { c::strtod(s, e) as f32 }
/// Long numbers come back in the old place, on top of the x87 stack.
#[unsafe(naked)] unsafe extern "sysv64" fn strtold() { core::arch::naked_asm!("sub rsp, 24", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 24", "ret", f = sym c::strtod) }
#[unsafe(naked)] unsafe extern "sysv64" fn wcstold() { core::arch::naked_asm!("sub rsp, 24", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 24", "ret", f = sym wcstod) }
extern "sysv64" fn strftime_l(b: *mut u8, n: usize, f: S, t: usize, _: usize) -> usize { call("_strftime", (b, n, f, t)) }
extern "sysv64" fn snprintf_l_(r: *const u64, va: &mut Va) -> i32 { unsafe { let o = c::form(c::bytes(*r.add(3) as S), va); c::put(*r as *mut u8, *r.add(1) as usize, &o); o.len() as i32 } }
extern "sysv64" fn asprintf_l_(r: *const u64, va: &mut Va) -> i32 { unsafe { let o = c::form(c::bytes(*r.add(2) as S), va); let p = c::malloc(o.len() + 1); c::put(p, o.len() + 1, &o); *(*r as *mut *mut u8) = p; o.len() as i32 } }
extern "sysv64" fn swprintf_(r: *const u64, va: &mut Va) -> i32 { unsafe { let o = String::from_utf8_lossy(&c::form(of(*r.add(2) as W).replace("%ls", "%S").as_bytes(), va)).chars().map(|c| c as i32).collect::<Vec<_>>(); let (d, n) = (*r as *mut i32, *r.add(1) as usize); if o.len() >= n { return -1 } wmemcpy(d, o.as_ptr(), o.len()); *d.add(o.len()) = 0; o.len() as i32 } }
pub extern "sysv64" fn vswprintf(d: *mut i32, n: usize, f: W, va: &mut Va) -> i32 { unsafe { let o = String::from_utf8_lossy(&c::form(of(f).replace("%ls", "%S").as_bytes(), va)).chars().map(|c| c as i32).collect::<Vec<_>>(); if o.len() >= n { return -1 } wmemcpy(d, o.as_ptr(), o.len()); *d.add(o.len()) = 0; o.len() as i32 } }
open_end!(snprintf_l, snprintf_l_, 4); open_end!(asprintf_l, asprintf_l_, 3); open_end!(swprintf, swprintf_, 3);
#[repr(C)] struct Conv { texts: [usize; 10], chars: [i8; 14] }
unsafe impl Sync for Conv {}
extern "sysv64" fn localeconv() -> *const Conv { static L: std::sync::OnceLock<Conv> = std::sync::OnceLock::new(); L.get_or_init(|| { let e = c"".as_ptr() as usize; let mut t = [e; 10]; t[0] = c".".as_ptr() as usize; Conv { texts: t, chars: [127; 14] } }) }
fn atom(a: usize) -> &'static std::sync::atomic::AtomicU32 { unsafe { &*(a as *const std::sync::atomic::AtomicU32) } }
extern "sysv64" fn ulock_wait(_: u32, a: usize, v: u64, us: u32) -> i32 { sync::wait(atom(a), v as u32, (us > 0).then(|| Duration::from_micros(us as u64))); 0 }
extern "sysv64" fn ulock_wake(op: u32, a: usize, _: u64) -> i32 { sync::wake(atom(a), op & 0x100 != 0); 0 }
extern "sysv64" fn div(a: i128, b: i128) -> i128 { a.wrapping_div(b) } extern "sysv64" fn rem(a: i128, b: i128) -> i128 { a.wrapping_rem(b) } extern "sysv64" fn udiv(a: u128, b: u128) -> u128 { a / b } extern "sysv64" fn urem(a: u128, b: u128) -> u128 { a % b }
pub fn all() -> Vec<T> { vec![table! {
    "____mb_cur_max_l" => mb_max, "____mb_cur_max" => mb_max, "____tolower_l" => low, "____toupper_l" => up, "___maskrune_l" => rune, "_towlower" => low, "_towupper" => up, "_newlocale" => one, "_duplocale" => one, "_uselocale" => one, "_freelocale" => zero, "_localeconv_l" => localeconv, "_localeconv" => localeconv, "_catopen" => minus, "_catclose" => zero, "_catgets" => catgets,
    "_mbrtowc" => mbrtowc, "_mbrtowc_l" => mbrtowc, "_mbtowc" => mbtowc, "_mbtowc_l" => mbtowc, "_mbrlen" => mbrlen, "_mbrlen_l" => mbrlen, "_mbsnrtowcs_l" => mbsn, "_mbsrtowcs_l" => mbs, "_mbsrtowcs" => mbs, "_wcrtomb" => wcrtomb, "_wcrtomb_l" => wcrtomb, "_wcsnrtombs_l" => wcsn, "_btowc" => btowc, "_btowc_l" => btowc, "_wctob_l" => btowc, "_wctob" => btowc,
    "_wcslen" => wcslen, "_vswprintf" => vswprintf, "_wcscmp" => wcscmp, "_wcscpy" => wcscpy, "_wcschr" => wcschr, "_wcscoll_l" => wcscoll, "_wcsxfrm_l" => wxfrm, "_strxfrm_l" => sxfrm, "_strcoll_l" => scoll, "_wmemchr" => wmemchr, "_wmemcmp" => wmemcmp, "_wmemcpy" => wmemcpy, "_wmemmove" => wmemcpy, "_wmemset" => wmemset, "_wcstol" => wcstol, "_wcstoll" => wcstol, "_wcstoul" => wcstoul, "_wcstoull" => wcstoul, "_wcstod" => wcstod, "_wcstof" => wcstof, "_wcstold" => wcstold, "_strtod_l" => strtod_l, "_strtof_l" => strtof_l, "_strtold" => strtold, "_strtold_l" => strtold, "_strftime_l" => strftime_l, "_snprintf_l" => snprintf_l, "_asprintf_l" => asprintf_l, "_swprintf" => swprintf,
    "_getwc" => minus, "_ungetwc" => minus, "_fputwc" => minus, "___ulock_wait" => ulock_wait, "___ulock_wake" => ulock_wake, "___divti3" => div, "___modti3" => rem, "___udivti3" => udiv, "___umodti3" => urem, "_copyfile_state_alloc" => one, "_copyfile_state_free" => zero, "_fcopyfile" => minus, "_fchmodat" => zero, "_utimensat" => zero, "_statvfs" => minus,
}] }
extern "sysv64" fn catgets(_: usize, _: i32, _: i32, s: S) -> S { s }
