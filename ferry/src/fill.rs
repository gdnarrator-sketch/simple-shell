//! More of the C library and of the Mac's small corners, for bigger programs.
use crate::base::*;
use crate::c::{self, S, T, Va, bytes, fail, string};
use crate::objc::*;
use crate::{open_end, table};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

// ---- numbers with two parts
#[repr(C)] #[derive(Clone, Copy)] struct Z(f64, f64);
impl std::ops::Mul for Z { type Output = Z; fn mul(self, o: Z) -> Z { Z(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0) } }
impl std::ops::Add for Z { type Output = Z; fn add(self, o: Z) -> Z { Z(self.0 + o.0, self.1 + o.1) } }
impl std::ops::Sub for Z { type Output = Z; fn sub(self, o: Z) -> Z { Z(self.0 - o.0, self.1 - o.1) } }
impl std::ops::Div for Z { type Output = Z; fn div(self, o: Z) -> Z { let k = o.0.abs().max(o.1.abs()); let (c, d) = (o.0 / k, o.1 / k); let n = (c * c + d * d) * k; Z((self.0 * c + self.1 * d) / n, (self.1 * c - self.0 * d) / n) } }
const I: Z = Z(0., 1.); const ONE: Z = Z(1., 0.); const HALF: Z = Z(0.5, 0.);
impl Z {
    fn exp(self) -> Z { let e = self.0.exp(); Z(e * self.1.cos(), e * self.1.sin()) } fn ln(self) -> Z { Z(self.0.hypot(self.1).ln(), self.1.atan2(self.0)) }
    fn sqrt(self) -> Z { let m = self.0.hypot(self.1); let a = ((m + self.0) / 2.).max(0.).sqrt(); let b = ((m - self.0) / 2.).max(0.).sqrt(); Z(a, if self.1.is_sign_negative() { -b } else { b }) }
    fn sinh(self) -> Z { Z(self.0.sinh() * self.1.cos(), self.0.cosh() * self.1.sin()) } fn cosh(self) -> Z { Z(self.0.cosh() * self.1.cos(), self.0.sinh() * self.1.sin()) }
    fn sin(self) -> Z { Z(self.0.sin() * self.1.cosh(), self.0.cos() * self.1.sinh()) } fn cos(self) -> Z { Z(self.0.cos() * self.1.cosh(), -self.0.sin() * self.1.sinh()) }
    fn neg(self) -> Z { Z(-self.0, -self.1) }
}
macro_rules! zs { ($($n:ident $f:expr;)*) => { $(extern "sysv64" fn $n(a: f64, b: f64) -> Z { let f: fn(Z) -> Z = $f; f(Z(a, b)) })* } }
zs! { cexp |z| z.exp(); clog |z| z.ln(); csqrt |z| z.sqrt(); csin |z| z.sin(); ccos |z| z.cos(); ctan |z| z.sin() / z.cos(); csinh |z| z.sinh(); ccosh |z| z.cosh(); ctanh |z| z.sinh() / z.cosh();
    casinh |z| (z + (z * z + ONE).sqrt()).ln(); cacosh |z| (z + (z + ONE).sqrt() * (z - ONE).sqrt()).ln(); catanh |z| HALF * ((ONE + z).ln() - (ONE - z).ln());
    casin |z| { let w = I * z; I.neg() * (w + (w * w + ONE).sqrt()).ln() }; cacos |z| { let w = I * z; Z(std::f64::consts::FRAC_PI_2, 0.) + I * (w + (w * w + ONE).sqrt()).ln() }; catan |z| { let w = I * z; I.neg() * (HALF * ((ONE + w).ln() - (ONE - w).ln())) }; }
extern "sysv64" fn cpow(a: f64, b: f64, c: f64, d: f64) -> Z { if a == 0. && b == 0. { return if c == 0. && d == 0. { ONE } else { Z(0., 0.) } } (Z(c, d) * Z(a, b).ln()).exp() }
extern "sysv64" fn muldc(a: f64, b: f64, c: f64, d: f64) -> Z { Z(a, b) * Z(c, d) }
extern "sysv64" fn divdc(a: f64, b: f64, c: f64, d: f64) -> Z { Z(a, b) / Z(c, d) }
#[repr(C)] struct Div(i32, i32); #[repr(C)] struct Div8(i64, i64);
extern "sysv64" fn div(a: i32, b: i32) -> Div { Div(a.wrapping_div(b), a.wrapping_rem(b)) }
extern "sysv64" fn lldiv(a: i64, b: i64) -> Div8 { Div8(a.wrapping_div(b), a.wrapping_rem(b)) }
extern "sysv64" fn fesetround(m: i32) -> i32 { unsafe { let mut x = 0u32; core::arch::asm!("stmxcsr [{}]", in(reg) &mut x); x = x & !0x6000 | (m as u32 & 0xc00) << 3; core::arch::asm!("ldmxcsr [{}]", in(reg) &x); let mut w = 0u16; core::arch::asm!("fnstcw [{}]", in(reg) &mut w); w = w & !0xc00 | (m as u16 & 0xc00); core::arch::asm!("fldcw [{}]", in(reg) &w); } 0 }
extern "sysv64" fn exp10f(x: f32) -> f32 { 10f32.powf(x) }

// ---- wide letters
type W = *const i32;
fn wide(s: W, n: usize) -> Vec<i32> { let mut v = vec![]; unsafe { while v.len() < n && *s.add(v.len()) != 0 { v.push(*s.add(v.len())) } } v }
fn low(v: Vec<i32>) -> Vec<i32> { v.into_iter().map(|c| char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c, |c| c as i32)).collect() }
extern "sysv64" fn wcsncmp(a: W, b: W, n: usize) -> i32 { wide(a, n).cmp(&wide(b, n)) as i32 }
extern "sysv64" fn wcsncasecmp(a: W, b: W, n: usize) -> i32 { low(wide(a, n)).cmp(&low(wide(b, n))) as i32 }
extern "sysv64" fn wcscasecmp(a: W, b: W) -> i32 { wcsncasecmp(a, b, usize::MAX) }
extern "sysv64" fn wcsstr(a: W, b: W) -> W { let (x, y) = (wide(a, usize::MAX), wide(b, usize::MAX)); if y.is_empty() { return a } x.windows(y.len()).position(|w| w == y).map_or(std::ptr::null(), |i| unsafe { a.add(i) }) }
extern "sysv64" fn wcslcpy(o: *mut i32, s: W, n: usize) -> usize { let v = wide(s, usize::MAX); if n > 0 { let k = v.len().min(n - 1); unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), o, k); *o.add(k) = 0 } } v.len() }
extern "sysv64" fn wcslcat(o: *mut i32, s: W, n: usize) -> usize { let k = wide(o, n).len(); if k >= n { return n + wide(s, usize::MAX).len() } k + wcslcpy(unsafe { o.add(k) }, s, n - k) }

// ---- files and times
fn call3(n: &str, a: usize, b: usize, d: usize) -> usize { let f: extern "sysv64" fn(usize, usize, usize) -> usize = unsafe { std::mem::transmute(crate::find(n).unwrap()) }; f(a, b, d) }
extern "sysv64" fn utime(p: S, t: *const [i64; 2]) -> i32 { let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64; let t = if t.is_null() { [now, now] } else { unsafe { *t } }; let v = [t[0], 0, t[1], 0]; call3("_utimes", p as usize, v.as_ptr() as usize, 0) as i32 }
extern "sysv64" fn timespec_get(t: *mut i64, _: i32) -> i32 { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap(); unsafe { *t = d.as_secs() as i64; *t.add(1) = d.subsec_nanos() as i64 } 1 }
extern "sysv64" fn alphasort(a: &*const u8, b: &*const u8) -> i32 { unsafe { bytes(a.add(21) as S).cmp(bytes(b.add(21) as S)) as i32 } }
extern "sysv64" fn scandir(p: S, o: *mut *mut *mut u8, f: usize, cmp: usize) -> i32 {
    let d = call3("_opendir", p as usize, 0, 0); if d == 0 { return -1 } let mut v: Vec<*mut u8> = vec![];
    loop { let e = call3("_readdir", d, 0, 0) as *const u8; if e.is_null() { break } if f != 0 { let f: extern "sysv64" fn(*const u8) -> i32 = unsafe { std::mem::transmute(f) }; if f(e) == 0 { continue } } let n = unsafe { *(e.add(16) as *const u16) } as usize; let c = c::malloc(n.max(32)); unsafe { std::ptr::copy_nonoverlapping(e, c, n) } v.push(c) }
    call3("_closedir", d, 0, 0); if cmp != 0 { let f: extern "sysv64" fn(&*mut u8, &*mut u8) -> i32 = unsafe { std::mem::transmute(cmp) }; v.sort_by(|a, b| f(a, b).cmp(&0)) }
    let l = c::malloc(v.len().max(1) * 8) as *mut *mut u8; unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), l, v.len()); *o = l } v.len() as i32
}
/// Whether a name fits a pattern with stars.
fn fits(p: &[u8], s: &[u8], path: bool, fold: bool) -> bool {
    let eq = |a: u8, b: u8| if fold { a.eq_ignore_ascii_case(&b) } else { a == b };
    match p.first() {
        None => s.is_empty(), Some(b'*') => (0..=s.len()).take_while(|i| *i == 0 || !path || s[i - 1] != b'/').any(|i| fits(&p[1..], &s[i..], path, fold)), Some(b'?') => !s.is_empty() && !(path && s[0] == b'/') && fits(&p[1..], &s[1..], path, fold),
        Some(b'[') if p.iter().skip(2).any(|c| *c == b']') => { if s.is_empty() { return false } let end = 2 + p.iter().skip(2).position(|c| *c == b']').unwrap(); let not = matches!(p[1], b'!' | b'^'); let set = &p[1 + not as usize..end]; let hit = (0..set.len()).any(|k| eq(set[k], s[0]) || k + 2 < set.len() && set[k + 1] == b'-' && (set[k]..=set[k + 2]).contains(&s[0])); hit != not && fits(&p[end + 1..], &s[1..], path, fold) }
        Some(b'\\') if p.len() > 1 => s.first().is_some_and(|c| eq(*c, p[1])) && fits(&p[2..], &s[1..], path, fold), Some(c) => s.first().is_some_and(|x| eq(*x, *c)) && fits(&p[1..], &s[1..], path, fold),
    }
}
extern "sysv64" fn fnmatch(p: S, s: S, f: i32) -> i32 { !fits(bytes(p), bytes(s), f & 2 != 0, f & 16 != 0) as i32 }
extern "sysv64" fn sscanf_l_(r: *const u64, va: &mut Va) -> i32 { unsafe { c::scan(*r as S, bytes(*r.add(2) as S), va) } }
open_end!(sscanf_l, sscanf_l_, 3);

// ---- the kernel's signals between threads
type Sem = Arc<(Mutex<i64>, Condvar)>; static SEMS: Mutex<Vec<Option<Sem>>> = Mutex::new(vec![]);
fn sem(n: u32) -> Option<Sem> { SEMS.lock().unwrap().get((n as usize).wrapping_sub(0x900)).cloned().flatten() }
extern "sysv64" fn sem_create(_: u32, o: *mut u32, _: i32, v: i32) -> i32 { let mut s = SEMS.lock().unwrap(); let i = s.iter().position(|x| x.is_none()).unwrap_or(s.len()); if i == s.len() { s.push(None) } s[i] = Some(Arc::new((Mutex::new(v as i64), Condvar::new()))); unsafe { *o = 0x900 + i as u32 } 0 }
extern "sysv64" fn sem_destroy(_: u32, n: u32) -> i32 { if let Some(x) = SEMS.lock().unwrap().get_mut((n as usize).wrapping_sub(0x900)) { *x = None } 0 }
extern "sysv64" fn sem_signal(n: u32) -> i32 { let Some(s) = sem(n) else { return 15 }; *s.0.lock().unwrap() += 1; s.1.notify_one(); 0 }
extern "sysv64" fn sem_wait(n: u32) -> i32 { let Some(s) = sem(n) else { return 15 }; let mut g = s.0.lock().unwrap(); while *g <= 0 { g = s.1.wait(g).unwrap() } *g -= 1; 0 }
extern "sysv64" fn sem_timed(n: u32, sec: u32, ns: i32) -> i32 { let Some(s) = sem(n) else { return 15 }; let end = Instant::now() + Duration::new(sec as u64, ns.max(0) as u32); let mut g = s.0.lock().unwrap(); while *g <= 0 { let left = end.saturating_duration_since(Instant::now()); if left.is_zero() { return 49 } g = s.1.wait_timeout(g, left).unwrap().0 } *g -= 1; 0 }
#[unsafe(naked)] unsafe extern "sysv64" fn sem_timed_in() { core::arch::naked_asm!("mov rdx, rsi", "shr rdx, 32", "mov esi, esi", "jmp {f}", f = sym sem_timed) }
extern "sysv64" fn clock_of(_: u32, k: i32, o: *mut u32) -> i32 { unsafe { *o = 0xa00 + k as u32 } 0 }
extern "sysv64" fn clock_get(k: u32, o: *mut u32) -> i32 { let t = if k == 0xa01 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 } else { crate::os::ticks() }; unsafe { *o = (t / 1_000_000_000) as u32; *o.add(1) = (t % 1_000_000_000) as u32 } 0 }

extern "sysv64" fn zero(_: usize, _: usize, _: usize, _: usize) -> usize { 0 }
extern "sysv64" fn no() -> i32 { fail(45) }
extern "sysv64" fn three() -> i32 { 3 }
extern "sysv64" fn host() -> u32 { 0x203 }
extern "sysv64" fn none_of(o: *mut usize) -> i32 { unsafe { *o = 0 } 0 }
extern "sysv64" fn crc_table() -> *const u32 { static T: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new(); T.get_or_init(|| (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 })).collect()).as_ptr() }
extern "sysv64" fn safe_cmp(a: *const u8, b: *const u8, n: usize) -> i32 { let mut x = 0; for i in 0..n { x |= unsafe { *a.add(i) ^ *b.add(i) } } (x != 0) as i32 }
extern "sysv64" fn same_(x: usize) -> usize { x }
extern "sysv64" fn info_at(u: Id) -> Id { let b = crate::msg![Id; named("NSBundle").unwrap(), "bundleWithPath:", crate::msg![Id; u, "path"] => Id]; if b == 0 { return 0 } let i = crate::msg![Id; b, "infoDictionary"]; if i == 0 { 0 } else { retain(i) } }
fn prefs() -> Id { crate::msg![Id; named("NSUserDefaults").unwrap(), "standardUserDefaults"] }
extern "sysv64" fn pref_get(k: Id, _: Id, _: Id, _: Id) -> Id { let o = crate::msg![Id; prefs(), "objectForKey:", k => Id]; if o == 0 { 0 } else { retain(o) } }
extern "sysv64" fn pref_set(k: Id, v: Id, _: Id, _: Id, _: Id) { crate::msg![(); prefs(), "setObject:forKey:", v => Id, k => Id] }
extern "sysv64" fn enc_cf(n: u64) -> u32 { match n { 1 => 0x600, 5 => 0x201, 12 => 0x500, 10 => 0x100, 0x9000_0100 => 0x1000_0100, 0x9400_0100 => 0x1400_0100, 30 => 0, _ => 0x0800_0100 } }
extern "sysv64" fn enc_ns(n: u32) -> u64 { match n { 0x600 => 1, 0x201 => 5, 0x500 => 12, 0x100 => 10, 0x1000_0100 => 0x9000_0100, 0x1400_0100 => 0x9400_0100, 0 => 30, _ => 4 } }
extern "sysv64" fn enc_name(n: u32) -> Id { held(match n { 0x600 => "US-ASCII", 0x201 => "ISO-8859-1", 0x500 => "windows-1252", 0x100 => "UTF-16", 0 => "macintosh", _ => "UTF-8" }) }
extern "sysv64" fn ax_no() -> i32 { -25204 }
extern "sysv64" fn cap() -> u32 { 256 }
extern "sysv64" fn families() -> Id { put("NSArray", ["Helvetica", "Menlo", "Times New Roman"].map(held).to_vec()) }
extern "sysv64" fn one() -> usize { 1 }
extern "sysv64" fn sect(h: usize, a: S, b: S, n: *mut usize) -> usize { let (a, b) = (string(a), string(b)); let r = crate::images().into_iter().find(|i| i.base == h).and_then(|i| i.head.secs.iter().find(|s| s.seg == a && s.name == b).map(|s| (i.slide.wrapping_add(s.at as usize), s.size as usize))); unsafe { *n = r.map_or(0, |r| r.1) } r.map_or(0, |r| r.0) }
extern "sysv64" fn segm(h: usize, a: S, n: *mut usize) -> usize { let a = string(a); let r = crate::images().into_iter().find(|i| i.base == h).and_then(|i| i.head.segs.iter().find(|s| s.name == a).map(|s| (i.slide.wrapping_add(s.at as usize), s.size as usize))); unsafe { *n = r.map_or(0, |r| r.1) } r.map_or(0, |r| r.0) }
extern "sysv64" fn fegetround() -> i32 { let mut x = 0u32; unsafe { core::arch::asm!("stmxcsr [{}]", in(reg) &mut x) } (x >> 3 & 0xc00) as i32 }
extern "sysv64" fn modff(x: f32, o: *mut f32) -> f32 { unsafe { *o = x.trunc() } if x.is_infinite() { 0f32.copysign(x) } else { x.fract() } }
extern "sysv64" fn memccpy(o: *mut u8, s: *const u8, c: i32, n: usize) -> *mut u8 { unsafe { for i in 0..n { let b = *s.add(i); *o.add(i) = b; if b == c as u8 { return o.add(i + 1) } } } std::ptr::null_mut() }
extern "sysv64" fn host_page(_: u32, o: *mut usize) -> i32 { unsafe { *o = 4096 } 0 }
extern "sysv64" fn strxfrm(o: *mut u8, s: S, n: usize) -> usize { let b = bytes(s); c::put(o, n, b); b.len() }
extern "sysv64" fn wcsxfrm(o: *mut i32, s: W, n: usize) -> usize { wcslcpy(o, s, n) }
extern "sysv64" fn wcscoll(a: W, b: W) -> i32 { wcsncmp(a, b, usize::MAX) }
extern "sysv64" fn ctime_r(t: *const i64, b: *mut u8) -> *mut u8 { let mut tm = [0u64; 8]; call3("_localtime_r", t as usize, tm.as_mut_ptr() as usize, 0); asctime_r(tm.as_ptr() as usize, b) }
extern "sysv64" fn asctime_r(t: usize, b: *mut u8) -> *mut u8 { let f: extern "sysv64" fn(*mut u8, usize, S, usize) -> usize = unsafe { std::mem::transmute(crate::find("_strftime").unwrap()) }; f(b, 26, c"%a %b %e %H:%M:%S %Y\n".as_ptr(), t); b }
extern "sysv64" fn fmtcheck(a: S, b: S) -> S { if a.is_null() { b } else { a } }
#[repr(C)] struct Words { n: usize, v: usize, off: usize }
/// Files whose names fit a pattern with stars, folder by folder.
fn stars(p: &str) -> Vec<String> {
    let mut all = vec![if p.starts_with('/') { "/".to_string() } else { String::new() }];
    for part in p.split('/').filter(|x| !x.is_empty()) {
        let wild = part.contains(['*', '?', '[']);
        all = all.into_iter().flat_map(|d| { if !wild { let f = format!("{d}{part}"); return if crate::path::host(&f).exists() { vec![f + "/"] } else { vec![] } }
            let mut l: Vec<String> = std::fs::read_dir(crate::path::host(if d.is_empty() { "." } else { &d })).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| (!n.starts_with('.') || part.starts_with('.')) && fits(part.as_bytes(), n.as_bytes(), true, false)).map(|n| format!("{d}{n}/")).collect(); l.sort(); l }).collect();
    }
    all.into_iter().map(|f| if f.len() > 1 { f.trim_end_matches('/').to_string() } else { f }).collect()
}
extern "sysv64" fn glob(p: S, f: i32, _: usize, o: *mut usize) -> i32 { let p = string(p); let p = if f & 0x800 != 0 && let Some(r) = p.strip_prefix('~') { format!("{}{r}", crate::path::home()) } else { p }; let mut l = stars(&p); let n = l.len(); if n == 0 && f & 0x10 != 0 { l.push(p) } unsafe { *o = l.len(); *(o.add(1) as *mut i32) = n as i32; *(o.add(3) as *mut i32) = f; *o.add(4) = crate::os::vector(&l) } if l.is_empty() { -3 } else { 0 } }
extern "sysv64" fn version_known(n: u32, v: *const [u32; 2]) -> bool { let e = crate::system::edition(); let me = (e[0] as u32) << 16 | (e[1] as u32) << 8 | e[2] as u32; (0..n as usize).any(|i| unsafe { let [p, w] = *v.add(i); p == 1 && w <= me }) }
extern "sysv64" fn wordexp(s: S, o: &mut Words, _: i32) -> i32 { let t = string(s); let h = crate::path::home(); let t = if let Some(r) = t.strip_prefix('~') { format!("{h}{r}") } else { t.replace("$HOME", &h) }; o.n = 1; o.v = crate::os::vector(&[t]); 0 }
#[repr(C)] #[derive(Clone, Copy)] struct F4([f32; 4]);
#[repr(C)] struct Zf(f32, f32);
extern "sysv64" fn cexpf(a: f32, b: f32) -> f64 { let e = Z(a as f64, b as f64).exp(); unsafe { std::mem::transmute::<Zf, f64>(Zf(e.0 as f32, e.1 as f32)) } }
extern "sysv64" fn url_last(u: Id) -> Id { let o = crate::msg![Id; u, "lastPathComponent"]; if o == 0 { 0 } else { retain(o) } }
extern "sysv64" fn url_add(_: usize, u: Id, n: Id, d: bool) -> Id { let o = crate::msg![Id; u, "URLByAppendingPathComponent:isDirectory:", n => Id, d => bool]; if o == 0 { 0 } else { retain(o) } }
extern "sysv64" fn kq() -> i32 { 1019 }
extern "sysv64" fn kev(_: i32, _: usize, n: i32, _: usize, m: i32, t: *const [i64; 2]) -> i32 { let _ = n; if m == 0 { return 0 } let w = if t.is_null() { 3600. } else { let t = unsafe { *t }; t[0] as f64 + t[1] as f64 / 1e9 }; std::thread::sleep(Duration::from_secs_f64(w.clamp(0., 3600.))); 0 }
// patterns, as grep has them
#[repr(C)] struct Re { magic: i32, sub: usize, end: usize, re: usize }
extern "sysv64" fn regcomp(o: &mut Re, p: S, f: i32) -> i32 {
    let t = string(p); let t = if f & 1 != 0 { t } else { // the basic kind has its brackets the other way round
        let mut r = String::new(); let mut i = t.chars().peekable(); while let Some(c) = i.next() { match c { '\\' => match i.next() { Some(x @ ('(' | ')' | '{' | '}' | '|' | '+' | '?')) => r.push(x), Some(x) => { r.push('\\'); r.push(x) } None => () }, '(' | ')' | '{' | '}' | '|' | '+' | '?' => { r.push('\\'); r.push(c) } c => r.push(c) } } r };
    match regex_lite::RegexBuilder::new(&t).case_insensitive(f & 2 != 0).multi_line(f & 8 != 0).build() { Ok(r) => { o.sub = r.captures_len() - 1; o.re = Box::into_raw(Box::new((r, f))) as usize; 0 } Err(_) => 2 }
}
extern "sysv64" fn regexec(o: &Re, s: S, n: usize, m: *mut [i64; 2], f: i32) -> i32 { let (r, fl) = unsafe { &*(o.re as *const (regex_lite::Regex, i32)) }; let t = string(s); let from = if f & 4 != 0 && !m.is_null() { unsafe { (*m)[0] as usize } } else { 0 }; let Some(c) = r.captures_at(&t, from.min(t.len())) else { return 1 }; if fl & 4 == 0 && !m.is_null() { for i in 0..n { unsafe { *m.add(i) = c.get(i).map_or([-1, -1], |x| [x.start() as i64, x.end() as i64]) } } } 0 }
extern "sysv64" fn regfree(o: &mut Re) { if o.re != 0 { drop(unsafe { Box::from_raw(o.re as *mut (regex_lite::Regex, i32)) }); o.re = 0 } }
extern "sysv64" fn regerror(_: i32, _: usize, b: *mut u8, n: usize) -> usize { c::put(b, n, b"invalid regular expression"); 27 }
fn ivar(o: Id, n: S) -> Option<usize> { let mut c = class_of(o); let n = string(n); while let Some(i) = info(c) { if let Some(v) = i.ivars.read().unwrap().get(&n) { return Some(o + v.0) } c = i.sup } None }
pub fn outlet(o: Id, n: &str, v: Id) { let p = [n.to_string(), format!("_{n}")].iter().find_map(|n| { let n = std::ffi::CString::new(n.as_str()).unwrap(); ivar(o, n.as_ptr()) }); match p { Some(p) => unsafe { if v != 0 { retain(v); } *(p as *mut usize) = v }, None => crate::msg![(); o, "setValue:forKey:", v => Id, ns(n) => Id] } }
extern "sysv64" fn ivar_set(o: Id, n: S, v: usize) -> usize { let Some(p) = ivar(o, n) else { return 0 }; unsafe { *(p as *mut usize) = v } p }
extern "sysv64" fn ivar_get(o: Id, n: S, v: *mut usize) -> usize { let Some(p) = ivar(o, n) else { return 0 }; unsafe { *v = *(p as *const usize) } p }
extern "sysv64" fn thing() -> Id { new("NSObject") }
extern "sysv64" fn one_source() -> Id { put("NSArray", vec![new("__TISInputSource")]) }
extern "sysv64" fn add_chars(s: Id, p: *const u16, n: isize) { own::<Str>(s).0 += &String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n as usize) }) }
extern "sysv64" fn arr_all(a: Id, b: Id, at: isize, n: isize) { for o in items(b).into_iter().skip(at as usize).take(n as usize) { own::<Arr>(a).push(retain(o)) } }
extern "sysv64" fn arr_get(a: Id, at: isize, n: isize, o: *mut Id) { for (i, x) in items(a).into_iter().skip(at as usize).take(n as usize).enumerate() { unsafe { *o.add(i) = x } } }
extern "sysv64" fn arr_put(a: Id, i: isize, o: Id) { own::<Arr>(a).insert(i as usize, retain(o)) }
extern "sysv64" fn arr_cut(a: Id, i: isize) { let v = own::<Arr>(a); if (i as usize) < v.len() { release(v.remove(i as usize)) } }
extern "sysv64" fn arr_clear(a: Id) { for o in std::mem::take(own::<Arr>(a)) { release(o) } }
extern "sysv64" fn arr_set(a: Id, i: isize, o: Id) { let v = own::<Arr>(a); retain(o); if (i as usize) < v.len() { release(std::mem::replace(&mut v[i as usize], o)) } else { v.push(o) } }
extern "sysv64" fn add32(a: i32, p: &std::sync::atomic::AtomicI32) -> i32 { p.fetch_add(a, std::sync::atomic::Ordering::SeqCst) + a }
extern "sysv64" fn add64(a: i64, p: &std::sync::atomic::AtomicI64) -> i64 { p.fetch_add(a, std::sync::atomic::Ordering::SeqCst) + a }
extern "sysv64" fn up32(p: &std::sync::atomic::AtomicI32) -> i32 { add32(1, p) } extern "sysv64" fn down32(p: &std::sync::atomic::AtomicI32) -> i32 { add32(-1, p) } extern "sysv64" fn up64(p: &std::sync::atomic::AtomicI64) -> i64 { add64(1, p) } extern "sysv64" fn down64(p: &std::sync::atomic::AtomicI64) -> i64 { add64(-1, p) }
extern "sysv64" fn cas32(a: i32, b: i32, p: &std::sync::atomic::AtomicI32) -> bool { use std::sync::atomic::Ordering::*; p.compare_exchange(a, b, SeqCst, SeqCst).is_ok() } extern "sysv64" fn cas64(a: i64, b: i64, p: &std::sync::atomic::AtomicI64) -> bool { use std::sync::atomic::Ordering::*; p.compare_exchange(a, b, SeqCst, SeqCst).is_ok() }
extern "sysv64" fn fence() { std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst) }
extern "sysv64" fn warn_(r: *const u64, va: &mut Va) -> i32 { crate::stdio::flush(); eprintln!("{}", String::from_utf8_lossy(&c::form(bytes(unsafe { *r } as S), va))); 0 }
open_end!(warnx, warn_, 1);
pub static MB: i32 = 4; pub static mut ZONE: i64 = 0; pub static mut ZONES: [S; 2] = [c"UTC".as_ptr(), c"UTC".as_ptr()];
pub fn all() -> Vec<T> { let _ = string as fn(S) -> String; vec![table! {
    "_cexp" => cexp, "_clog" => clog, "_csqrt" => csqrt, "_csin" => csin, "_ccos" => ccos, "_ctan" => ctan, "_csinh" => csinh, "_ccosh" => ccosh, "_ctanh" => ctanh, "_casin" => casin, "_cacos" => cacos, "_catan" => catan, "_casinh" => casinh, "_cacosh" => cacosh, "_catanh" => catanh, "_cpow" => cpow, "___muldc3" => muldc, "___divdc3" => divdc,
    "_div" => div, "_ldiv" => lldiv, "_lldiv" => lldiv, "_fesetround" => fesetround, "___exp10f" => exp10f, "_wcsncmp" => wcsncmp, "_wcsncasecmp" => wcsncasecmp, "_wcscasecmp" => wcscasecmp, "_wcsstr" => wcsstr, "_wcslcpy" => wcslcpy, "_wcslcat" => wcslcat,
    "_utime" => utime, "_timespec_get" => timespec_get, "_alphasort$INODE64" => alphasort, "_alphasort" => alphasort, "_scandir$INODE64" => scandir, "_scandir" => scandir, "_fnmatch" => fnmatch, "_sscanf_l" => sscanf_l, "_clonefile" => no, "_openlog" => zero, "_closelog" => zero, "_syslog" => zero, "_syslog$DARWIN_EXTSN" => zero, "_vsyslog" => zero, "_timingsafe_bcmp" => safe_cmp,
    "_semaphore_create" => sem_create, "_semaphore_destroy" => sem_destroy, "_semaphore_signal" => sem_signal, "_semaphore_wait" => sem_wait, "_semaphore_timedwait" => sem_timed_in, "_mach_host_self" => host, "_host_get_clock_service" => clock_of, "_clock_get_time" => clock_get, "_thread_policy_set" => zero, "_pthread_cancel" => three, "_alarm" => zero, "_backtrace" => zero, "_backtrace_symbols" => zero, "_getsegbyname" => zero,
    "_getifaddrs" => none_of, "_freeifaddrs" => zero, "_if_nametoindex" => zero, "_if_indextoname" => zero, "_os_log_type_enabled" => zero, "__os_log_impl" => zero, "__os_log_error_impl" => zero, "__os_log_debug_impl" => zero, "__os_log_fault_impl" => zero, "_get_crc_table" => crc_table, "___darwin_check_fd_set_overflow" => three, "_fchown" => zero, "_futimes" => zero, "_lutimes" => zero, "_getpriority" => zero, "_setpriority" => zero, "_cfmakeraw" => zero, "_cfsetispeed" => zero, "_cfsetospeed" => zero, "_vm_deallocate" => zero, "_warn" => warnx, "_warnx" => warnx, "_LocaleRefGetPartString" => three,
    
    "_FSEventStreamCreate" => thing, "_FSEventStreamStart" => zero, "_FSEventStreamStop" => zero, "_FSEventStreamInvalidate" => zero, "_FSEventStreamRelease" => zero, "_FSEventStreamScheduleWithRunLoop" => zero, "_FSEventStreamUnscheduleFromRunLoop" => zero, "_FSEventStreamSetDispatchQueue" => zero, "_LSRegisterURL" => zero, "_LSSetDefaultHandlerForURLScheme" => zero, "_CGDisplayRegisterReconfigurationCallback" => zero, "_CGDisplayRemoveReconfigurationCallback" => zero, "_CGEventSourceCreate" => thing, "_CGEventSourceSetLocalEventsSuppressionInterval" => zero,
    "_CMSampleBufferGetImageBuffer" => zero, "_CVPixelBufferGetBaseAddressOfPlane" => zero, "_CVPixelBufferGetHeightOfPlane" => zero, "_CVPixelBufferGetWidthOfPlane" => zero, "_CVPixelBufferLockBaseAddress" => zero, "_CVPixelBufferUnlockBaseAddress" => zero, "_MIDIClientCreate" => no, "_MIDIClientDispose" => zero, "_MIDIGetNumberOfSources" => zero, "_MIDIGetSource" => zero, "_MIDIInputPortCreate" => no, "_MIDIObjectGetStringProperty" => no, "_MIDIPortConnectSource" => no, "_MIDIPortDisconnectSource" => zero, "_MIDIPortDispose" => zero, "_TISCreateInputSourceList" => one_source, "_TISSelectInputSource" => zero,
    "_CFBundleCopyInfoDictionaryInDirectory" => info_at, "_CFBundleCopyInfoDictionaryForURL" => info_at, "_fegetround" => fegetround, "_modff" => modff, "_memccpy" => memccpy, "_host_page_size" => host_page, "_strxfrm" => strxfrm, "_strxfrm_l" => strxfrm, "_wcsxfrm" => wcsxfrm, "_wcscoll" => wcscoll, "_ctime_r" => ctime_r, "_asctime_r" => asctime_r, "_fmtcheck" => fmtcheck, "_glob" => glob, "_glob$INODE64" => glob, "_globfree" => zero, "_globfree$INODE64" => zero, "__availability_version_check" => version_known, "_wordexp" => wordexp, "_wordfree" => zero, "_cexpf" => cexpf, "_seteuid" => zero, "_setegid" => zero, "_zError" => zero, "_regcomp" => regcomp, "_regexec" => regexec, "_regfree" => regfree, "_regerror" => regerror, "_sys_icache_invalidate" => zero, "_pthread_jit_write_protect_np" => zero, "_getsectiondata" => sect, "_getsegmentdata" => segm, "_CGEventCreateMouseEvent" => thing, "_CFURLCopyLastPathComponent" => url_last, "_CFURLCreateCopyAppendingPathComponent" => url_add, "_CGDisplayIsAsleep" => zero, "_CGDisplayIsOnline" => one, "_CGDisplayModelNumber" => one, "_CGDisplayUnitNumber" => one, "_CGDisplayVendorNumber" => one, "_CGDisplaySerialNumber" => one, "_CGOpenGLDisplayMaskToDisplayID" => one, "_CGDisplayGammaTableCapacity" => cap, "_CTFontDescriptorCreateWithAttributes" => thing, "_CTFontDescriptorCreateWithNameAndSize" => thing, "_CTFontDescriptorCopyAttribute" => zero, "_CTFontDescriptorCreateMatchingFontDescriptors" => zero, "_CTFontDescriptorCreateMatchingFontDescriptor" => zero, "_CTFontDescriptorCreateCopyWithAttributes" => thing, "_CTFontManagerCreateFontDescriptorsFromURL" => zero, "_CTFontManagerRegisterFontsForURL" => one, "_CTFontCollectionCreateFromAvailableFonts" => thing, "_CTFontCollectionCreateMatchingFontDescriptors" => zero, "_CTFontManagerCopyAvailableFontFamilyNames" => families, "_IOCreatePlugInInterfaceForService" => no, "_IORegistryEntryIDMatching" => zero, "_IODestroyPlugInInterface" => zero, "_CFPreferencesCopyValue" => pref_get, "_CFPreferencesSetValue" => pref_set, "_CFPreferencesSynchronize" => one, "_CFStringConvertNSStringEncodingToEncoding" => enc_cf, "_CFStringConvertEncodingToNSStringEncoding" => enc_ns, "_CFStringGetNameOfEncoding" => enc_name, "_CFStringConvertEncodingToIANACharSetName" => enc_name, "_NSSetFocusRingStyle" => zero, "_CGWindowLevelForKey" => zero, "_AXUIElementCopyAttributeValue" => ax_no, "_AXUIElementSetAttributeValue" => ax_no, "_AXValueGetType" => zero, "_AXValueGetValue" => zero, "_AXUIElementCreateSystemWide" => thing, "_AXUIElementCreateApplication" => thing, "_GetApplicationEventTarget" => one, "_GetEventDispatcherTarget" => one, "_GetEventMonitorTarget" => one, "_CallNextEventHandler" => zero, "_NewEventHandlerUPP" => same_, "_GetCurrentEventKeyModifiers" => zero, "_GetCurrentKeyModifiers" => zero, "_IsSecureEventInputEnabled" => zero, "_AXIsProcessTrusted" => one, "_AXIsProcessTrustedWithOptions" => one,
    "_CFNotificationCenterGetDistributedCenter" => thing, "_CFNotificationCenterGetLocalCenter" => thing, "_CFNotificationCenterGetDarwinNotifyCenter" => thing, "_CFNotificationCenterAddObserver" => zero, "_CFNotificationCenterRemoveObserver" => zero, "_CFNotificationCenterRemoveEveryObserver" => zero, "_CFNotificationCenterPostNotification" => zero, "_CFNotificationCenterPostNotificationWithOptions" => zero,
    "_object_setInstanceVariable" => ivar_set, "_object_getInstanceVariable" => ivar_get, "_class_addProperty" => one, "_property_copyAttributeList" => zero, "_CFStringAppendCharacters" => add_chars, "_CFArrayAppendArray" => arr_all, "_CFArrayGetValues" => arr_get, "_CFArrayInsertValueAtIndex" => arr_put, "_CFArrayRemoveValueAtIndex" => arr_cut, "_CFArrayRemoveAllValues" => arr_clear, "_CFArraySetValueAtIndex" => arr_set,
    "_OSAtomicAdd32" => add32, "_OSAtomicAdd32Barrier" => add32, "_OSAtomicAdd64" => add64, "_OSAtomicAdd64Barrier" => add64, "_OSAtomicIncrement32" => up32, "_OSAtomicIncrement32Barrier" => up32, "_OSAtomicDecrement32" => down32, "_OSAtomicDecrement32Barrier" => down32, "_OSAtomicIncrement64" => up64, "_OSAtomicIncrement64Barrier" => up64, "_OSAtomicDecrement64" => down64, "_OSAtomicDecrement64Barrier" => down64, "_OSAtomicCompareAndSwap32" => cas32, "_OSAtomicCompareAndSwap32Barrier" => cas32, "_OSAtomicCompareAndSwapInt" => cas32, "_OSAtomicCompareAndSwap64" => cas64, "_OSAtomicCompareAndSwapPtr" => cas64, "_OSAtomicCompareAndSwapPtrBarrier" => cas64, "_OSMemoryBarrier" => fence
}] }
