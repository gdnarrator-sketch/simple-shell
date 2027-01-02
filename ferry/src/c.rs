//! The plain part of macOS' C library: memory, strings, numbers, printf. All of it in the calling convention of the Mac.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::{c_char, c_void};
pub type P = *mut c_void;
pub type S = *const c_char;
pub type T = &'static [(&'static str, usize)];
#[macro_export]
macro_rules! table { ($($n:literal => $f:expr),* $(,)?) => { { static ONCE: std::sync::OnceLock<Vec<(&'static str, usize)>> = std::sync::OnceLock::new(); ONCE.get_or_init(|| vec![$(($n, $f as *const () as usize)),*]).as_slice() } } }

// ---- what went wrong
thread_local! { static ERR: Cell<i32> = const { Cell::new(0) }; }
pub fn fail(e: i32) -> i32 { ERR.with(|c| c.set(e)); -1 }
extern "sysv64" fn error() -> *mut i32 { ERR.with(|c| c.as_ptr()) }
pub fn errno() -> i32 { ERR.with(|c| c.get()) }
/// Windows' and Rust's words for it, in macOS' numbers.
pub fn no(e: &std::io::Error) -> i32 {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => 2, PermissionDenied => 13, AlreadyExists => 17, NotADirectory => 20, IsADirectory => 21, InvalidInput | InvalidFilename => 22, StorageFull => 28, ReadOnlyFilesystem => 30,
        BrokenPipe => 32, WouldBlock => 35, TimedOut => 60, DirectoryNotEmpty => 66, Unsupported => 45, ConnectionRefused => 61, ConnectionReset => 54, AddrInUse => 48, Interrupted => 4, TooManyLinks => 31, CrossesDevices => 18,
        _ => match e.raw_os_error() { Some(6) => 9, Some(2 | 3 | 123 | 161) => 2, Some(5 | 32 | 33) => 13, Some(109 | 232) => 32, _ => 5 },
    }
}
const WORDS: &[(i32, &str)] = &[(0, "Undefined error: 0"), (1, "Operation not permitted"), (2, "No such file or directory"), (4, "Interrupted system call"), (5, "Input/output error"), (9, "Bad file descriptor"), (10, "No child processes"), (12, "Cannot allocate memory"), (13, "Permission denied"), (17, "File exists"), (18, "Cross-device link"), (20, "Not a directory"), (21, "Is a directory"), (22, "Invalid argument"), (25, "Inappropriate ioctl for device"), (28, "No space left on device"), (30, "Read-only file system"), (32, "Broken pipe"), (34, "Result too large"), (35, "Resource temporarily unavailable"), (45, "Operation not supported"), (54, "Connection reset by peer"), (60, "Operation timed out"), (61, "Connection refused"), (66, "Directory not empty"), (78, "Function not implemented")];
fn words(e: i32) -> String { WORDS.iter().find(|w| w.0 == e).map_or(format!("Unknown error: {e}"), |w| w.1.to_string()) }
extern "sysv64" fn strerror(e: i32) -> S { keep(&words(e)) }
extern "sysv64" fn strerror_r(e: i32, b: *mut u8, n: usize) -> i32 { put(b, n, words(e).as_bytes()); 0 }
/// A text that stays for good, for those who never give theirs back.
pub fn keep(s: &str) -> S {
    use std::collections::HashMap;
    static ALL: std::sync::Mutex<Option<HashMap<String, usize>>> = std::sync::Mutex::new(None);
    let mut a = ALL.lock().unwrap();
    *a.get_or_insert_default().entry(s.to_string()).or_insert_with(|| std::ffi::CString::new(s.replace('\0', "")).unwrap().into_raw() as usize) as S
}
/// Into somebody's room of `n` bytes, with a zero at the end.
pub fn put(b: *mut u8, n: usize, s: &[u8]) { if n > 0 && !b.is_null() { let k = s.len().min(n - 1); unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), b, k); *b.add(k) = 0 } } }
pub fn bytes<'a>(s: S) -> &'a [u8] { if s.is_null() { b"" } else { unsafe { std::ffi::CStr::from_ptr(s) }.to_bytes() } }
pub fn string(s: S) -> String { String::from_utf8_lossy(bytes(s)).into_owned() }

// ---- memory: sixteen bytes before each piece say how large it is and where it really begins
pub fn alloc(n: usize, al: usize, zero: bool) -> *mut u8 {
    let al = al.max(16);
    let Some(all) = n.checked_add(al + 16) else { return std::ptr::null_mut() };
    unsafe {
        let Ok(l) = Layout::from_size_align(all, 16) else { return std::ptr::null_mut() };
        let b = if zero { System.alloc_zeroed(l) } else { System.alloc(l) };
        if b.is_null() { return b }
        let p = (b as usize + 16).next_multiple_of(al) as *mut u8;
        *(p.sub(16) as *mut usize) = n;
        *(p.sub(8) as *mut u32) = (p as usize - b as usize) as u32;
        *(p.sub(4) as *mut u32) = 0xfe44_1e5a;
        p
    }
}
fn ours(p: *mut u8) -> bool { unsafe { *(p.sub(4) as *const u32) == 0xfe44_1e5a } }
pub fn size(p: *mut u8) -> usize { if p.is_null() || !ours(p) { 0 } else { unsafe { *(p.sub(16) as *const usize) } } }
/// Macs clear small pieces of memory when they are given back, and some apps have come to count on it.
pub extern "sysv64" fn malloc(n: usize) -> *mut u8 { let p = alloc(n, 16, n <= 1 << 15); if p.is_null() { fail(12); } p }
pub extern "sysv64" fn calloc(a: usize, b: usize) -> *mut u8 { let p = a.checked_mul(b).map_or(std::ptr::null_mut(), |n| alloc(n, 16, true)); if p.is_null() { fail(12); } p }
pub extern "sysv64" fn free(p: *mut u8) {
    if p.is_null() || p as usize % 16 != 0 || !ours(p) { return }
    unsafe {
        let (n, back) = (*(p.sub(16) as *const usize), *(p.sub(8) as *const u32) as usize);
        *(p.sub(4) as *mut u32) = 0;
        // back to what was asked for: the room before it, and the rest of the rounding
        let al = if back <= 16 { 16 } else { AL.with(|_| back.next_power_of_two().max(16)) };
        System.dealloc(p.sub(back), Layout::from_size_align_unchecked(n + al + 16, 16))
    }
}
thread_local! { static AL: () = const {}; }
pub extern "sysv64" fn realloc(p: *mut u8, n: usize) -> *mut u8 {
    if p.is_null() { return malloc(n) }
    let q = malloc(n);
    if !q.is_null() { unsafe { std::ptr::copy_nonoverlapping(p, q, size(p).min(n)) } free(p) }
    q
}
extern "sysv64" fn reallocf(p: *mut u8, n: usize) -> *mut u8 { let q = realloc(p, n); if q.is_null() { free(p) } q }
extern "sysv64" fn posix_memalign(o: *mut *mut u8, al: usize, n: usize) -> i32 { if !al.is_power_of_two() { return 22 } let p = alloc(n, al, false); if p.is_null() { return 12 } unsafe { *o = p } 0 }
extern "sysv64" fn aligned_alloc(al: usize, n: usize) -> *mut u8 { alloc(n, al, false) }
extern "sysv64" fn malloc_size(p: *mut u8) -> usize { size(p) }
extern "sysv64" fn malloc_good_size(n: usize) -> usize { n.next_multiple_of(16) }
/// The one place that memory comes from. Programs may look inside and call what they find.
pub extern "sysv64" fn zone() -> usize {
    extern "sysv64" fn size_(_: usize, p: *mut u8) -> usize { if p.is_null() { 0 } else { size(p) } } extern "sysv64" fn valloc_(_: usize, n: usize) -> *mut u8 { alloc(n, 4096, false) } extern "sysv64" fn none() -> usize { 0 }
    static Z: std::sync::OnceLock<[usize; 20]> = std::sync::OnceLock::new(); Z.get_or_init(|| { let mut z = [none as *const () as usize; 20]; z[0] = 0; z[1] = 0; z[2] = size_ as *const () as usize; z[3] = zone_malloc as *const () as usize; z[4] = zone_calloc as *const () as usize; z[5] = valloc_ as *const () as usize; z[6] = zone_free as *const () as usize; z[7] = zone_realloc as *const () as usize; z[9] = c"DefaultMallocZone".as_ptr() as usize; z[12] = 0; z[13] = 8; z[14] = zone_memalign as *const () as usize; z[15] = 0; z }).as_ptr() as usize
}
extern "sysv64" fn zone_malloc(_: usize, n: usize) -> *mut u8 { malloc(n) }
extern "sysv64" fn zone_calloc(_: usize, a: usize, b: usize) -> *mut u8 { calloc(a, b) }
extern "sysv64" fn zone_realloc(_: usize, p: *mut u8, n: usize) -> *mut u8 { realloc(p, n) }
extern "sysv64" fn zone_free(_: usize, p: *mut u8) { free(p) }
extern "sysv64" fn zone_memalign(_: usize, al: usize, n: usize) -> *mut u8 { alloc(n, al, false) }

extern "sysv64" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { unsafe { std::ptr::copy(s, d, n) } d }
extern "sysv64" fn memset(d: *mut u8, c: i32, n: usize) -> *mut u8 { unsafe { std::ptr::write_bytes(d, c as u8, n) } d }
extern "sysv64" fn bzero(d: *mut u8, n: usize) { memset(d, 0, n); }
extern "sysv64" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 { unsafe { std::slice::from_raw_parts(a, n).iter().zip(std::slice::from_raw_parts(b, n)).find(|x| x.0 != x.1).map_or(0, |x| *x.0 as i32 - *x.1 as i32) } }
extern "sysv64" fn memchr(a: *const u8, c: i32, n: usize) -> *const u8 { unsafe { (0..n).map(|i| a.add(i)).find(|p| **p == c as u8).unwrap_or(std::ptr::null()) } }
extern "sysv64" fn memrchr(a: *const u8, c: i32, n: usize) -> *const u8 { unsafe { (0..n).rev().map(|i| a.add(i)).find(|p| **p == c as u8).unwrap_or(std::ptr::null()) } }
extern "sysv64" fn memmem(a: *const u8, n: usize, b: *const u8, k: usize) -> *const u8 { if k == 0 { return a } if k > n { return std::ptr::null() } unsafe { let (h, w) = (std::slice::from_raw_parts(a, n), std::slice::from_raw_parts(b, k)); h.windows(k).position(|x| x == w).map_or(std::ptr::null(), |i| a.add(i)) } }
extern "sysv64" fn pattern(d: *mut u8, p: *const u8, n: usize, k: usize) { unsafe { for i in 0..n { *d.add(i) = *p.add(i % k) } } }
extern "sysv64" fn pattern4(d: *mut u8, p: *const u8, n: usize) { pattern(d, p, n, 4) }
extern "sysv64" fn pattern8(d: *mut u8, p: *const u8, n: usize) { pattern(d, p, n, 8) }
extern "sysv64" fn pattern16(d: *mut u8, p: *const u8, n: usize) { pattern(d, p, n, 16) }

// ---- texts
extern "sysv64" fn strlen(s: S) -> usize { bytes(s).len() }
extern "sysv64" fn strnlen(s: *const u8, n: usize) -> usize { unsafe { (0..n).find(|i| *s.add(*i) == 0).unwrap_or(n) } }
extern "sysv64" fn strcpy(d: *mut u8, s: *const u8) -> *mut u8 { let n = strlen(s as S) + 1; memcpy(d, s, n) }
extern "sysv64" fn stpcpy(d: *mut u8, s: *const u8) -> *mut u8 { let n = strlen(s as S); memcpy(d, s, n + 1); unsafe { d.add(n) } }
extern "sysv64" fn strncpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { unsafe { let k = strnlen(s, n); std::ptr::copy(s, d, k); std::ptr::write_bytes(d.add(k), 0, n - k) } d }
extern "sysv64" fn strcat(d: *mut u8, s: *const u8) -> *mut u8 { unsafe { strcpy(d.add(strlen(d as S)), s) }; d }
extern "sysv64" fn strncat(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { unsafe { let (a, k) = (strlen(d as S), strnlen(s, n)); std::ptr::copy(s, d.add(a), k); *d.add(a + k) = 0 } d }
extern "sysv64" fn strlcpy(d: *mut u8, s: S, n: usize) -> usize { put(d, n, bytes(s)); strlen(s) }
extern "sysv64" fn strlcat(d: *mut u8, s: S, n: usize) -> usize { let a = strnlen(d, n); if a < n { put(unsafe { d.add(a) }, n - a, bytes(s)) } a + strlen(s) }
fn cmp(a: *const u8, b: *const u8, n: usize, low: bool) -> i32 {
    for i in 0..n { let (x, y) = unsafe { (*a.add(i), *b.add(i)) }; let (x, y) = if low { (x.to_ascii_lowercase(), y.to_ascii_lowercase()) } else { (x, y) }; if x != y { return x as i32 - y as i32 } if x == 0 { break } }
    0
}
extern "sysv64" fn strcmp(a: *const u8, b: *const u8) -> i32 { cmp(a, b, usize::MAX, false) }
extern "sysv64" fn strncmp(a: *const u8, b: *const u8, n: usize) -> i32 { cmp(a, b, n, false) }
extern "sysv64" fn strcasecmp(a: *const u8, b: *const u8) -> i32 { cmp(a, b, usize::MAX, true) }
extern "sysv64" fn strncasecmp(a: *const u8, b: *const u8, n: usize) -> i32 { cmp(a, b, n, true) }
extern "sysv64" fn strchr(s: S, c: i32) -> *const u8 { memchr(s as *const u8, c, strlen(s) + 1) }
extern "sysv64" fn strrchr(s: S, c: i32) -> *const u8 { memrchr(s as *const u8, c, strlen(s) + 1) }
extern "sysv64" fn strstr(a: S, b: S) -> *const u8 { memmem(a as *const u8, strlen(a), b as *const u8, strlen(b)) }
extern "sysv64" fn strcasestr(a: S, b: S) -> *const u8 { let (h, w) = (bytes(a).to_ascii_lowercase(), bytes(b).to_ascii_lowercase()); if w.is_empty() { return a as *const u8 } h.windows(w.len()).position(|x| x == w).map_or(std::ptr::null(), |i| unsafe { (a as *const u8).add(i) }) }
extern "sysv64" fn strspn(a: S, b: S) -> usize { bytes(a).iter().take_while(|c| bytes(b).contains(c)).count() }
extern "sysv64" fn strcspn(a: S, b: S) -> usize { bytes(a).iter().take_while(|c| !bytes(b).contains(c)).count() }
extern "sysv64" fn strpbrk(a: S, b: S) -> *const u8 { let n = strcspn(a, b); if n == strlen(a) { std::ptr::null() } else { unsafe { (a as *const u8).add(n) } } }
pub extern "sysv64" fn strdup(s: S) -> *mut u8 { let p = malloc(strlen(s) + 1); if !p.is_null() { strcpy(p, s as *const u8); } p }
extern "sysv64" fn strndup(s: *const u8, n: usize) -> *mut u8 { let k = strnlen(s, n); let p = malloc(k + 1); unsafe { std::ptr::copy(s, p, k); *p.add(k) = 0 } p }
extern "sysv64" fn strsep(p: *mut *mut u8, d: S) -> *mut u8 { unsafe { let s = *p; if s.is_null() { return s } let n = strcspn(s as S, d); if *s.add(n) == 0 { *p = std::ptr::null_mut() } else { *s.add(n) = 0; *p = s.add(n + 1) } s } }
extern "sysv64" fn strtok_r(s: *mut u8, d: S, p: *mut *mut u8) -> *mut u8 { unsafe { let s = if s.is_null() { *p } else { s }; if s.is_null() { return s } let s = s.add(strspn(s as S, d)); if *s == 0 { *p = s; return std::ptr::null_mut() } let n = strcspn(s as S, d); if *s.add(n) != 0 { *s.add(n) = 0; *p = s.add(n + 1) } else { *p = s.add(n) } s } }
extern "sysv64" fn strtok(s: *mut u8, d: S) -> *mut u8 { thread_local! { static AT: Cell<*mut u8> = const { Cell::new(std::ptr::null_mut()) }; } AT.with(|a| strtok_r(s, d, a.as_ptr())) }
extern "sysv64" fn setlocale(_: i32, _: S) -> S { c"C".as_ptr() }
extern "sysv64" fn nl_langinfo(i: i32) -> S { if i == 0 { c"UTF-8".as_ptr() } else { c"".as_ptr() } }

// ---- letters
const A: u32 = 0x100; const C: u32 = 0x200; const D: u32 = 0x400; const G: u32 = 0x800; const L: u32 = 0x1000; const PU: u32 = 0x2000; const SP: u32 = 0x4000; const U: u32 = 0x8000; const X: u32 = 0x10000; const B: u32 = 0x20000; const R: u32 = 0x40000;
const fn rune(c: u8) -> u32 {
    let mut f = 0;
    if c.is_ascii_alphabetic() { f |= A } if c.is_ascii_control() { f |= C } if c.is_ascii_digit() { f |= D | (c - b'0') as u32 } if c.is_ascii_graphic() { f |= G | R }
    if c.is_ascii_lowercase() { f |= L } if c.is_ascii_uppercase() { f |= U } if c.is_ascii_punctuation() { f |= PU } if c.is_ascii_hexdigit() { f |= X; if !c.is_ascii_digit() { f |= ((c | 32) - b'a' + 10) as u32 } }
    if c == b' ' { f |= SP | B | R } if c == b'\t' { f |= B } if c >= 9 && c <= 13 { f |= SP }
    f
}
#[repr(C)]
pub struct Runes { magic: [u8; 8], name: [u8; 32], f: [usize; 2], bad: i32, kind: [u32; 256], low: [i32; 256], up: [i32; 256], more: [usize; 12] }
pub static RUNES: Runes = {
    let (mut k, mut l, mut u) = ([0; 256], [0; 256], [0; 256]);
    let mut i = 0;
    while i < 256 { if i < 128 { k[i] = rune(i as u8) } l[i] = if i < 128 { (i as u8).to_ascii_lowercase() as i32 } else { i as i32 }; u[i] = if i < 128 { (i as u8).to_ascii_uppercase() as i32 } else { i as i32 }; i += 1 }
    Runes { magic: *b"RuneMagA", name: [0; 32], f: [0; 2], bad: 0xfffd, kind: k, low: l, up: u, more: [0; 12] }
};
extern "sysv64" fn maskrune(c: i32, f: u64) -> i32 { if (0..128).contains(&c) { (RUNES.kind[c as usize] as u64 & f) as i32 } else { char::from_u32(c as u32).map_or(0, |c| ((if c.is_alphabetic() { A | G | R } else { 0 } | if c.is_whitespace() { SP } else { 0 } | if c.is_uppercase() { U } else { 0 } | if c.is_lowercase() { L } else { 0 }) as u64 & f) as i32) } }
extern "sysv64" fn tolower(c: i32) -> i32 { if (0..128).contains(&c) { RUNES.low[c as usize] } else { c } }
extern "sysv64" fn toupper(c: i32) -> i32 { if (0..128).contains(&c) { RUNES.up[c as usize] } else { c } }
macro_rules! is { ($($f:ident $m:expr;)*) => { $(extern "sysv64" fn $f(c: i32) -> i32 { maskrune(c, $m as u64) })* } }
is! { isalpha A; iscntrl C; isdigit D; isgraph G; islower L; ispunct PU; isspace SP; isupper U; isxdigit X; isblank B; isprint R; isalnum A | D; }

// ---- numbers out of texts
fn digits(s: S, base: i32) -> (u128, bool, usize) {
    let b = bytes(s);
    let mut i = b.iter().take_while(|c| c.is_ascii_whitespace() || **c == 11).count();
    let neg = b.get(i) == Some(&b'-');
    if matches!(b.get(i), Some(b'-' | b'+')) { i += 1 }
    let mut base = base as u32;
    if (base == 0 || base == 16) && b.get(i) == Some(&b'0') && matches!(b.get(i + 1), Some(b'x' | b'X')) && b.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit()) { i += 2; base = 16 }
    if base == 0 { base = if b.get(i) == Some(&b'0') { 8 } else { 10 } }
    let (mut v, from) = (0u128, i);
    while let Some(d) = b.get(i).and_then(|c| (*c as char).to_digit(36)).filter(|d| *d < base) { v = (v * base as u128 + d as u128).min(1 << 100); i += 1 }
    (v, neg, if i == from { 0 } else { i })
}
extern "sysv64" fn strtol(s: S, e: *mut S, base: i32) -> i64 { let (v, n, k) = digits(s, base); if !e.is_null() { unsafe { *e = s.add(k) } } let v = if n { -(v as i128) } else { v as i128 }; if v > i64::MAX as i128 { fail(34); i64::MAX } else if v < i64::MIN as i128 { fail(34); i64::MIN } else { v as i64 } }
extern "sysv64" fn strtoul(s: S, e: *mut S, base: i32) -> u64 { let (v, n, k) = digits(s, base); if !e.is_null() { unsafe { *e = s.add(k) } } if v > u64::MAX as u128 { fail(34); u64::MAX } else if n { (v as u64).wrapping_neg() } else { v as u64 } }
extern "sysv64" fn atoi(s: S) -> i32 { strtol(s, std::ptr::null_mut(), 10) as i32 }
extern "sysv64" fn atol(s: S) -> i64 { strtol(s, std::ptr::null_mut(), 10) }
pub extern "sysv64" fn strtod(s: S, e: *mut S) -> f64 {
    let b = bytes(s);
    let w = b.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let r = &b[w..];
    let sign = matches!(r.first(), Some(b'-' | b'+')) as usize;
    let low = r[sign..].iter().take(8).map(|c| c.to_ascii_lowercase()).collect::<Vec<_>>();
    let neg = r.first() == Some(&b'-');
    let (v, n) = if low.starts_with(b"infinity") { (f64::INFINITY, 8) } else if low.starts_with(b"inf") { (f64::INFINITY, 3) } else if low.starts_with(b"nan") { (f64::NAN, 3) } else {
        let d = |i: usize| r.get(i).is_some_and(|c| c.is_ascii_digit());
        let mut i = sign;
        while d(i) { i += 1 }
        let mut any = i > sign;
        if r.get(i) == Some(&b'.') { let j = i + 1; let mut k = j; while d(k) { k += 1 } if any || k > j { i = k; any = true } }
        if any && matches!(r.get(i), Some(b'e' | b'E')) { let j = i + 1 + matches!(r.get(i + 1), Some(b'-' | b'+')) as usize; if d(j) { i = j; while d(i) { i += 1 } } }
        if !any { if !e.is_null() { unsafe { *e = s } } return 0. }
        (std::str::from_utf8(&r[sign..i]).unwrap_or("0").parse::<f64>().unwrap_or(0.), i - sign)
    };
    if !e.is_null() { unsafe { *e = s.add(w + sign + n) } }
    if neg { -v } else { v }
}
extern "sysv64" fn strtof(s: S, e: *mut S) -> f32 { strtod(s, e) as f32 }
extern "sysv64" fn atof(s: S) -> f64 { strtod(s, std::ptr::null_mut()) }

// ---- printf: what was given to it lies in the registers first, then on the stack
#[repr(C)]
#[derive(Clone, Copy)] pub struct Va { gp: u32, fp: u32, more: *mut u8, regs: *mut u8 }
impl Va {
    fn next(&mut self) -> *mut u8 { let p = self.more; self.more = unsafe { p.add(8) }; p }
    pub fn int(&mut self) -> u64 { unsafe { if self.gp < 48 { let p = self.regs.add(self.gp as usize); self.gp += 8; *(p as *const u64) } else { *(self.next() as *const u64) } } }
    pub fn real(&mut self) -> f64 { unsafe { if self.fp < 176 { let p = self.regs.add(self.fp as usize); self.fp += 16; *(p as *const f64) } else { *(self.next() as *const f64) } } }
    fn long(&mut self) -> f64 {
        self.more = (self.more as usize).next_multiple_of(16) as *mut u8;
        let p = self.more; self.more = unsafe { p.add(16) };
        let (m, e) = unsafe { (*(p as *const u64), *(p.add(8) as *const u16)) };
        let v = match e & 0x7fff { 0 => 0., 0x7fff => if m << 1 == 0 { f64::INFINITY } else { f64::NAN }, x => m as f64 * 2f64.powi(x as i32 - 16383 - 63) };
        if e >> 15 != 0 { -v } else { v }
    }
}
fn exp_form(v: f64, p: usize, up: bool) -> String { let s = format!("{v:.p$e}"); let (m, e) = s.split_once('e').unwrap(); let e: i32 = e.parse().unwrap(); format!("{m}{}{}{:02}", if up { 'E' } else { 'e' }, if e < 0 { '-' } else { '+' }, e.abs()) }
pub fn real_form(v: f64, conv: u8, prec: Option<usize>, alt: bool) -> String {
    let up = conv.is_ascii_uppercase();
    if v.is_nan() { return if up { "NAN" } else { "nan" }.into() }
    if v.is_infinite() { return if up { "INF" } else { "inf" }.into() }
    match conv | 32 {
        b'f' => { let p = prec.unwrap_or(6); format!("{v:.p$}") + if alt && p == 0 { "." } else { "" } }
        b'e' => exp_form(v, prec.unwrap_or(6), up),
        b'a' => {
            if v == 0. { return if up { "0X0P+0" } else { "0x0p+0" }.into() }
            let b = v.to_bits(); let (e, m) = ((b >> 52 & 0x7ff) as i32, b & ((1 << 52) - 1));
            let (lead, e) = if e == 0 { (0, -1022) } else { (1, e - 1023) };
            let mut h = format!("{m:013x}");
            match prec { Some(p) if p < 13 => h.truncate(p), None => while h.ends_with('0') { h.pop(); }, _ => {} }
            let s = format!("0x{lead}{}{h}p{e:+}", if h.is_empty() { "" } else { "." });
            if up { s.to_uppercase() } else { s }
        }
        _ => {
            let p = prec.unwrap_or(6).max(1);
            if v == 0. { return if alt { format!("{:.*}", p - 1, 0.) } else { "0".into() } }
            let x: i32 = format!("{v:.*e}", p - 1).split_once('e').unwrap().1.parse().unwrap();
            let cut = |s: String| if alt || !s.contains('.') { s } else { s.trim_end_matches('0').trim_end_matches('.').to_string() };
            if x < -4 || x >= p as i32 { let s = exp_form(v, p - 1, up); let at = s.find(['e', 'E']).unwrap(); cut(s[..at].into()) + &s[at..] } else { cut(format!("{v:.*}", (p as i32 - 1 - x).max(0) as usize)) }
        }
    }
}
/// What `%@` stands for, once there are objects.
pub static OBJECT: std::sync::OnceLock<fn(usize) -> String> = std::sync::OnceLock::new();
pub fn form(f: &[u8], va: &mut Va) -> Vec<u8> {
    let mut o = Vec::with_capacity(f.len() + 32);
    let mut i = 0;
    while i < f.len() {
        if f[i] != b'%' { o.push(f[i]); i += 1; continue }
        i += 1;
        let (mut left, mut plus, mut space, mut alt, mut zero) = (false, false, false, false, false);
        // "%2$s": which one is meant is told apart only by counting, and hardly any program uses it
        loop { match f.get(i) { Some(b'-') => left = true, Some(b'+') => plus = true, Some(b' ') => space = true, Some(b'#') => alt = true, Some(b'0') => zero = true, Some(b'\'') => {} _ => break } i += 1 }
        let num = |i: &mut usize, va: &mut Va| -> Option<i64> { if f.get(*i) == Some(&b'*') { *i += 1; return Some(va.int() as i32 as i64) } let s = *i; while f.get(*i).is_some_and(|c| c.is_ascii_digit()) { *i += 1 } std::str::from_utf8(&f[s..*i]).ok()?.parse().ok() };
        let mut width = num(&mut i, va).unwrap_or(0);
        if width < 0 { left = true; width = -width }
        let prec = if f.get(i) == Some(&b'.') { i += 1; match num(&mut i, va) { Some(n) if n < 0 => None, n => Some(n.unwrap_or(0) as usize) } } else { None };
        let (mut long, mut short, mut x87) = (false, 0, false);
        while let Some(c) = f.get(i) { match c { b'l' | b'q' | b'j' | b'z' | b't' => long = true, b'h' => short += 1, b'L' => x87 = true, _ => break } i += 1 }
        let Some(c) = f.get(i).copied() else { break };
        i += 1;
        let whole = |v: u64, c: u8| -> Vec<u8> { let s = match c { b'x' => format!("{v:x}"), b'X' => format!("{v:X}"), b'o' => format!("{v:o}"), _ => v.to_string() }; if prec == Some(0) && v == 0 { return vec![] } let p = prec.unwrap_or(0); let mut b = vec![b'0'; p.saturating_sub(s.len())]; b.extend(s.bytes()); b };
        let (sign, body, pad): (&[u8], Vec<u8>, bool) = match c {
            b'%' => { o.push(b'%'); continue }
            b'd' | b'i' | b'D' => {
                let v = va.int();
                let v = if long || c == b'D' { v as i64 } else { match short { 0 => v as i32 as i64, 1 => v as i16 as i64, _ => v as i8 as i64 } };
                (if v < 0 { b"-" } else if plus { b"+" } else if space { b" " } else { b"" }, whole(v.unsigned_abs(), b'd'), prec.is_none())
            }
            b'u' | b'x' | b'X' | b'o' | b'U' => {
                let v = va.int();
                let v = if long || c == b'U' { v } else { match short { 0 => v as u32 as u64, 1 => v as u16 as u64, _ => v as u8 as u64 } };
                let b = whole(v, c);
                (if alt && v != 0 { match c { b'x' => b"0x", b'X' => b"0X", b'o' if b[0] != b'0' => b"0", _ => b"" } } else { b"" }, b, prec.is_none())
            }
            b'p' => (b"0x", format!("{:x}", va.int()).into_bytes(), false),
            b'c' | b'C' => { let v = va.int() as u32; (b"", if long || c == b'C' { char::from_u32(v).unwrap_or('?').to_string().into_bytes() } else { vec![v as u8] }, false) }
            b's' | b'S' => {
                let p = va.int() as S;
                let mut b = if p.is_null() { b"(null)".to_vec() } else if long || c == b'S' { let w = p as *const u32; let mut s = String::new(); unsafe { let mut k = 0; while *w.add(k) != 0 { s.push(char::from_u32(*w.add(k)).unwrap_or('?')); k += 1 } } s.into_bytes() } else if let Some(n) = prec { unsafe { std::slice::from_raw_parts(p as *const u8, strnlen(p as *const u8, n)) }.to_vec() } else { bytes(p).to_vec() };
                if let Some(n) = prec { b.truncate(n) }
                (b"", b, false)
            }
            b'@' => (b"", { let p = va.int() as usize; if p == 0 { b"(null)".to_vec() } else { OBJECT.get().map_or(b"(object)".to_vec(), |f| f(p).into_bytes()) } }, false),
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let v = if x87 { va.long() } else { va.real() };
                (if v.is_sign_negative() && !v.is_nan() { b"-" } else if plus { b"+" } else if space { b" " } else { b"" }, real_form(v.abs(), c, prec, alt).into_bytes(), v.is_finite())
            }
            b'n' => { let p = va.int() as *mut i32; if !p.is_null() { unsafe { if long { *(p as *mut i64) = o.len() as i64 } else { *p = o.len() as i32 } } } continue }
            b'm' => (b"", words(errno()).into_bytes(), false),
            c => { o.push(b'%'); o.push(c); continue }
        };
        let gap = (width as usize).saturating_sub(sign.len() + body.len());
        if !left && !(zero && pad) { o.extend(std::iter::repeat_n(b' ', gap)) }
        o.extend(sign);
        if !left && zero && pad { o.extend(std::iter::repeat_n(b'0', gap)) }
        o.extend(&body);
        if left { o.extend(std::iter::repeat_n(b' ', gap)) }
    }
    o
}
/// Gathers what a caller put into registers and onto the stack, and hands it to `$to` as (its registers, the list).
#[macro_export]
macro_rules! open_end { ($name:ident, $to:path, $fixed:literal) => {
    #[unsafe(naked)]
    pub unsafe extern "sysv64" fn $name() {
        core::arch::naked_asm!(
            "push rbp", "mov rbp, rsp", "sub rsp, 224",
            "mov [rbp-176], rdi", "mov [rbp-168], rsi", "mov [rbp-160], rdx", "mov [rbp-152], rcx", "mov [rbp-144], r8", "mov [rbp-136], r9",
            "test al, al", "je 2f",
            "movaps [rbp-128], xmm0", "movaps [rbp-112], xmm1", "movaps [rbp-96], xmm2", "movaps [rbp-80], xmm3", "movaps [rbp-64], xmm4", "movaps [rbp-48], xmm5", "movaps [rbp-32], xmm6", "movaps [rbp-16], xmm7",
            "2:",
            "mov dword ptr [rbp-208], {gp}", "mov dword ptr [rbp-204], 48",
            "lea rax, [rbp+16]", "mov [rbp-200], rax", "lea rax, [rbp-176]", "mov [rbp-192], rax",
            "lea rdi, [rbp-176]", "lea rsi, [rbp-208]",
            "call {to}", "leave", "ret",
            gp = const $fixed * 8, to = sym $to)
    }
} }
extern "sysv64" fn snprintf_(r: *const u64, va: &mut Va) -> i32 { unsafe { vsnprintf(*r as *mut u8, *r.add(1) as usize, *r.add(2) as S, va) } }
extern "sysv64" fn sprintf_(r: *const u64, va: &mut Va) -> i32 { unsafe { vsnprintf(*r as *mut u8, i32::MAX as usize, *r.add(1) as S, va) } }
extern "sysv64" fn snprintf_chk_(r: *const u64, va: &mut Va) -> i32 { unsafe { vsnprintf(*r as *mut u8, *r.add(1) as usize, *r.add(4) as S, va) } }
extern "sysv64" fn sprintf_chk_(r: *const u64, va: &mut Va) -> i32 { unsafe { vsnprintf(*r as *mut u8, i32::MAX as usize, *r.add(3) as S, va) } }
extern "sysv64" fn asprintf_(r: *const u64, va: &mut Va) -> i32 { unsafe { vasprintf(*r as *mut *mut u8, *r.add(1) as S, va) } }
open_end!(snprintf, snprintf_, 3); open_end!(sprintf, sprintf_, 2); open_end!(snprintf_chk, snprintf_chk_, 5); open_end!(sprintf_chk, sprintf_chk_, 4); open_end!(asprintf, asprintf_, 2);
extern "sysv64" fn vsnprintf(b: *mut u8, n: usize, f: S, va: &mut Va) -> i32 { let o = form(bytes(f), va); put(b, n, &o); o.len() as i32 }
extern "sysv64" fn vsnprintf_chk(b: *mut u8, n: usize, _: i32, _: usize, f: S, va: &mut Va) -> i32 { vsnprintf(b, n, f, va) }
extern "sysv64" fn vsprintf(b: *mut u8, f: S, va: &mut Va) -> i32 { vsnprintf(b, i32::MAX as usize, f, va) }
extern "sysv64" fn vasprintf(o: *mut *mut u8, f: S, va: &mut Va) -> i32 { let v = form(bytes(f), va); let p = malloc(v.len() + 1); put(p, v.len() + 1, &v); unsafe { *o = p } v.len() as i32 }
/// The other way round: reads what a text holds.
pub fn scan(s: S, f: &[u8], va: &mut Va) -> i32 { scan_to(s, f, va).0 }
/// How many things were read, and where in the text it ended.
pub fn scan_to(s: S, f: &[u8], va: &mut Va) -> (i32, usize) {
    let b = bytes(s);
    let (mut at, mut i, mut n) = (0, 0, 0);
    let blank = |at: &mut usize| while b.get(*at).is_some_and(|c| c.is_ascii_whitespace()) { *at += 1 };
    while i < f.len() {
        if f[i].is_ascii_whitespace() { blank(&mut at); i += 1; continue }
        if f[i] != b'%' { if b.get(at) != Some(&f[i]) { break } at += 1; i += 1; continue }
        i += 1;
        let skip = f.get(i) == Some(&b'*'); if skip { i += 1 }
        let w0 = i; while f.get(i).is_some_and(|c| c.is_ascii_digit()) { i += 1 }
        let width: usize = std::str::from_utf8(&f[w0..i]).unwrap().parse().unwrap_or(usize::MAX);
        let (mut long, mut short) = (false, 0);
        while let Some(c) = f.get(i) { match c { b'l' | b'q' | b'j' | b'z' | b't' | b'L' => long = true, b'h' => short += 1, _ => break } i += 1 }
        let Some(c) = f.get(i).copied() else { break };
        i += 1;
        if !matches!(c, b'c' | b'[' | b'n' | b'%') { blank(&mut at) }
        let rest = &b[at.min(b.len())..];
        let rest = &rest[..rest.len().min(width)];
        if at >= b.len() && !matches!(c, b'n') { if n == 0 { return (-1, at) } break }
        match c {
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' | b'p' => {
                let t = std::ffi::CString::new(rest).unwrap();
                let (v, neg, k) = digits(t.as_ptr(), match c { b'i' => 0, b'x' | b'X' | b'p' => 16, b'o' => 8, _ => 10 });
                if k == 0 { break }
                at += k;
                if !skip { let v = if neg { (v as u64).wrapping_neg() } else { v as u64 }; let p = va.int() as *mut u8; unsafe { if long || c == b'p' { *(p as *mut u64) = v } else { match short { 0 => *(p as *mut u32) = v as u32, 1 => *(p as *mut u16) = v as u16, _ => *p = v as u8 } } } n += 1 }
            }
            b'f' | b'g' | b'e' | b'F' | b'G' | b'E' | b'a' => {
                let t = std::ffi::CString::new(rest).unwrap();
                let mut e = t.as_ptr(); let v = strtod(t.as_ptr(), &mut e);
                let k = e as usize - t.as_ptr() as usize; if k == 0 { break } at += k;
                if !skip { let p = va.int(); unsafe { if long { *(p as *mut f64) = v } else { *(p as *mut f32) = v as f32 } } n += 1 }
            }
            b's' | b'c' | b'[' => {
                let k = match c { b's' => rest.iter().take_while(|c| !c.is_ascii_whitespace()).count(), b'c' => if width == usize::MAX { 1 } else { rest.len() }, _ => {
                    let not = f.get(i) == Some(&b'^'); if not { i += 1 }
                    let s0 = i; i += 1; while f.get(i).is_some_and(|c| *c != b']') { i += 1 }
                    let set = &f[s0..i.min(f.len())]; i += 1;
                    let has = |c: u8| (0..set.len()).any(|k| set[k] == c || k + 2 < set.len() && set[k + 1] == b'-' && (set[k]..=set[k + 2]).contains(&c));
                    rest.iter().take_while(|c| has(**c) != not).count() } };
                if k == 0 { break }
                if !skip { let p = va.int() as *mut u8; unsafe { std::ptr::copy_nonoverlapping(rest.as_ptr(), p, k); if c != b'c' { *p.add(k) = 0 } } n += 1 }
                at += k
            }
            b'n' => unsafe { *(va.int() as *mut i32) = at as i32 },
            b'%' => { if b.get(at) != Some(&b'%') { break } at += 1 }
            _ => break,
        }
    }
    (n, at)
}
extern "sysv64" fn sscanf_(r: *const u64, va: &mut Va) -> i32 { unsafe { scan(*r as S, bytes(*r.add(1) as S), va) } }
open_end!(sscanf, sscanf_, 2);
extern "sysv64" fn vsscanf(s: S, f: S, va: &mut Va) -> i32 { scan(s, bytes(f), va) }

// ---- sorting and numbers
type Cmp = extern "sysv64" fn(*const u8, *const u8) -> i32;
pub fn sort(b: *mut u8, n: usize, w: usize, mut f: impl FnMut(*const u8, *const u8) -> i32) {
    if n < 2 || w == 0 { return }
    let all = unsafe { std::slice::from_raw_parts_mut(b, n * w) };
    let old = all.to_vec();
    let mut l: Vec<usize> = (0..n).collect();
    // a compare function that isn't honest must not bring the layer down: merge sort by hand
    fn go(l: &mut [usize], f: &mut dyn FnMut(usize, usize) -> bool) { if l.len() < 2 { return } let m = l.len() / 2; go(&mut l[..m], f); go(&mut l[m..], f); let (a, b) = (l[..m].to_vec(), l[m..].to_vec()); let (mut i, mut j) = (0, 0); for k in 0..l.len() { l[k] = if j == b.len() || i < a.len() && !f(b[j], a[i]) { i += 1; a[i - 1] } else { j += 1; b[j - 1] } } }
    go(&mut l, &mut |x, y| f(old[x * w..].as_ptr(), old[y * w..].as_ptr()) < 0);
    for (k, x) in l.into_iter().enumerate() { all[k * w..][..w].copy_from_slice(&old[x * w..][..w]) }
}
extern "sysv64" fn qsort(b: *mut u8, n: usize, w: usize, f: Cmp) { sort(b, n, w, |x, y| f(x, y)) }
extern "sysv64" fn qsort_r(b: *mut u8, n: usize, w: usize, t: P, f: extern "sysv64" fn(P, *const u8, *const u8) -> i32) { sort(b, n, w, |x, y| f(t, x, y)) }
extern "sysv64" fn bsearch(k: *const u8, b: *const u8, n: usize, w: usize, f: Cmp) -> *const u8 { let (mut lo, mut hi) = (0, n); while lo < hi { let m = (lo + hi) / 2; let p = unsafe { b.add(m * w) }; match f(k, p) { 0 => return p, c if c < 0 => hi = m, _ => lo = m + 1 } } std::ptr::null() }
extern "sysv64" fn abs(v: i32) -> i32 { v.wrapping_abs() }
extern "sysv64" fn labs(v: i64) -> i64 { v.wrapping_abs() }
fn dice() -> u64 { thread_local! { static D: Cell<u64> = Cell::new({ let mut b = [0; 8]; random(&mut b); u64::from_le_bytes(b) | 1 }); } D.with(|d| { let mut x = d.get(); x ^= x << 13; x ^= x >> 7; x ^= x << 17; d.set(x); x.wrapping_mul(0x2545_f491_4f6c_dd1d) }) }
/// Real chance, from the system.
pub fn random(b: &mut [u8]) {
    #[cfg(windows)] { #[link(name = "advapi32")] unsafe extern "system" { #[link_name = "SystemFunction036"] fn rnd(b: *mut u8, n: u32) -> u8; } for c in b.chunks_mut(1 << 20) { unsafe { rnd(c.as_mut_ptr(), c.len() as u32); } } }
    #[cfg(unix)] { use std::io::Read; let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)); }
}
extern "sysv64" fn getentropy(b: *mut u8, n: usize) -> i32 { random(unsafe { std::slice::from_raw_parts_mut(b, n) }); 0 }
extern "sysv64" fn arc4random_buf(b: *mut u8, n: usize) { getentropy(b, n); }
extern "sysv64" fn arc4random() -> u32 { let mut b = [0; 4]; random(&mut b); u32::from_le_bytes(b) }
extern "sysv64" fn arc4random_uniform(n: u32) -> u32 { if n == 0 { 0 } else { ((arc4random() as u64 * n as u64) >> 32) as u32 } }
extern "sysv64" fn rand() -> i32 { (dice() >> 33) as i32 }
extern "sysv64" fn srand(_: u32) {}
extern "sysv64" fn drand48() -> f64 { (dice() >> 11) as f64 / (1u64 << 53) as f64 }
macro_rules! math { ($($n:ident $f:expr;)*) => { $(extern "sysv64" fn $n(x: f64) -> f64 { let f: fn(f64) -> f64 = $f; f(x) })* } }
macro_rules! mathf { ($($n:ident $f:expr;)*) => { $(extern "sysv64" fn $n(x: f32) -> f32 { let f: fn(f32) -> f32 = $f; f(x) })* } }
macro_rules! math2 { ($($n:ident $f:expr;)*) => { $(extern "sysv64" fn $n(x: f64, y: f64) -> f64 { let f: fn(f64, f64) -> f64 = $f; f(x, y) })* } }
macro_rules! math2f { ($($n:ident $f:expr;)*) => { $(extern "sysv64" fn $n(x: f32, y: f32) -> f32 { let f: fn(f32, f32) -> f32 = $f; f(x, y) })* } }
pub mod host { unsafe extern "C" { pub safe fn erf(x: f64) -> f64; pub safe fn erfc(x: f64) -> f64; pub safe fn lgamma(x: f64) -> f64; pub safe fn tgamma(x: f64) -> f64; pub safe fn nextafter(x: f64, y: f64) -> f64; pub safe fn logb(x: f64) -> f64;
    #[cfg_attr(windows, link_name = "_j0")] pub safe fn j0(x: f64) -> f64; #[cfg_attr(windows, link_name = "_j1")] pub safe fn j1(x: f64) -> f64; #[cfg_attr(windows, link_name = "_y0")] pub safe fn y0(x: f64) -> f64; #[cfg_attr(windows, link_name = "_y1")] pub safe fn y1(x: f64) -> f64; #[cfg_attr(windows, link_name = "_jn")] pub safe fn jn(n: i32, x: f64) -> f64; #[cfg_attr(windows, link_name = "_yn")] pub safe fn yn(n: i32, x: f64) -> f64; } }
math! { sin f64::sin; cos f64::cos; tan f64::tan; asin f64::asin; acos f64::acos; atan f64::atan; sinh f64::sinh; cosh f64::cosh; tanh f64::tanh; asinh f64::asinh; acosh f64::acosh; atanh f64::atanh; exp f64::exp; exp2 f64::exp2; exp10 |x| 10f64.powf(x); expm1 f64::exp_m1;
    log f64::ln; log2 f64::log2; log10 f64::log10; log1p f64::ln_1p; sqrt f64::sqrt; cbrt f64::cbrt; floor f64::floor; ceil f64::ceil; trunc f64::trunc; round f64::round; rint f64::round_ties_even; fabs f64::abs; erf |x| host::erf(x); erfc |x| host::erfc(x); tgamma |x| host::tgamma(x); logb |x| host::logb(x); j0 |x| host::j0(x); j1 |x| host::j1(x); y0 |x| host::y0(x); y1 |x| host::y1(x); }
mathf! { sinf f32::sin; cosf f32::cos; tanf f32::tan; asinf f32::asin; acosf f32::acos; atanf f32::atan; expf f32::exp; exp2f f32::exp2; logf f32::ln; log2f f32::log2; log10f f32::log10; sqrtf f32::sqrt; floorf f32::floor; ceilf f32::ceil; truncf f32::trunc; roundf f32::round; rintf f32::round_ties_even; fabsf f32::abs; cbrtf f32::cbrt; tanhf f32::tanh; sinhf f32::sinh; coshf f32::cosh; }
math2! { pow f64::powf; atan2 f64::atan2; fmod |x, y| x % y; hypot f64::hypot; fmin f64::min; fmax f64::max; fdim |x, y| if x > y { x - y } else if x.is_nan() || y.is_nan() { f64::NAN } else { 0. }; nextafter |x, y| host::nextafter(x, y); copysign f64::copysign; remainder |x, y| { let r = x % y; let h = y.abs() / 2.; if r.abs() > h || r.abs() == h && ((x / y).trunc() as i64) & 1 != 0 { r - y.abs().copysign(r) } else { r } }; scalb |x, y| x * 2f64.powf(y); }
math2f! { powf f32::powf; atan2f f32::atan2; fmodf |x, y| x % y; hypotf f32::hypot; fminf f32::min; fmaxf f32::max; }
extern "sysv64" fn fma(a: f64, b: f64, c: f64) -> f64 { a.mul_add(b, c) }
extern "sysv64" fn ldexp(x: f64, n: i32) -> f64 { let (a, b) = (n / 2, n - n / 2); let p = |n: i32| 2f64.powi(n.clamp(-1100, 1100)); if x == 0. { x } else if a > -500 { x * p(a) * p(b) } else { x * p(a / 2) * p(a - a / 2) * p(b / 2) * p(b - b / 2) } }
extern "sysv64" fn scalbln(x: f64, n: i64) -> f64 { ldexp(x, n.clamp(-5000, 5000) as i32) }
extern "sysv64" fn frexp(x: f64, e: *mut i32) -> f64 { unsafe { *e = 0; if x == 0. || !x.is_finite() { return x } let (y, off) = if x.abs() < f64::MIN_POSITIVE { (x * 2f64.powi(54), -54) } else { (x, 0) }; let b = y.to_bits(); *e = (b >> 52 & 0x7ff) as i32 - 1022 + off; f64::from_bits(b & !(0x7ff << 52) | 1022 << 52) } }
extern "sysv64" fn modf(x: f64, i: *mut f64) -> f64 { unsafe { *i = x.trunc() } if x.is_infinite() { 0f64.copysign(x) } else { (x - x.trunc()).copysign(x) } }
pub static mut SIGNGAM: i32 = 1;
extern "sysv64" fn lgamma(x: f64) -> f64 { let mut s = 0; let v = lgamma_r(x, &mut s); unsafe { SIGNGAM = s } v }
extern "sysv64" fn lgamma_r(x: f64, s: *mut i32) -> f64 { unsafe { *s = if x < 0. && (x.floor() as i64) & 1 != 0 { -1 } else { 1 } } host::lgamma(x) }
extern "sysv64" fn jn(n: i32, x: f64) -> f64 { host::jn(n, x) }
extern "sysv64" fn yn(n: i32, x: f64) -> f64 { host::yn(n, x) }
extern "sysv64" fn lround(x: f64) -> i64 { x.round() as i64 }
extern "sysv64" fn lrint(x: f64) -> i64 { x.round_ties_even() as i64 }
extern "sysv64" fn lroundf(x: f32) -> i64 { x.round() as i64 }
/// Two numbers at once, as the compiler asks for them.
extern "sysv64" fn sincos(x: f64) -> [f64; 2] { [x.sin(), x.cos()] }
#[unsafe(naked)]
unsafe extern "sysv64" fn sincos_stret() { core::arch::naked_asm!("sub rsp, 24", "mov rdi, rsp", "call {f}", "movsd xmm0, [rsp]", "movsd xmm1, [rsp+8]", "add rsp, 24", "ret", f = sym sincos_to) }
extern "sysv64" fn sincos_to(o: *mut f64, x: f64) { let v = sincos(x); unsafe { *o = v[0]; *o.add(1) = v[1] } }
#[unsafe(naked)]
unsafe extern "sysv64" fn sincosf_stret() { core::arch::naked_asm!("sub rsp, 24", "mov rdi, rsp", "call {f}", "movsd xmm0, [rsp]", "add rsp, 24", "ret", f = sym sincosf_to) }
extern "sysv64" fn sincosf_to(o: *mut f32, x: f32) { unsafe { *o = x.sin(); *o.add(1) = x.cos() } }

pub fn all() -> Vec<T> { vec![table! {
    "___error" => error, "_strerror" => strerror, "_strerror_r" => strerror_r,
    "_malloc" => malloc, "_calloc" => calloc, "_free" => free, "_cfree" => free, "_realloc" => realloc, "_reallocf" => reallocf, "_posix_memalign" => posix_memalign, "_aligned_alloc" => aligned_alloc, "_malloc_size" => malloc_size, "_malloc_good_size" => malloc_good_size,
    "_malloc_default_zone" => zone, "_malloc_zone_malloc" => zone_malloc, "_malloc_zone_calloc" => zone_calloc, "_malloc_zone_realloc" => zone_realloc, "_malloc_zone_free" => zone_free, "_malloc_zone_memalign" => zone_memalign,
    "_memcpy" => memcpy, "_memmove" => memcpy, "___memcpy_chk" => memcpy, "___memmove_chk" => memcpy, "_memset" => memset, "___memset_chk" => memset, "_bzero" => bzero, "___bzero" => bzero, "_memcmp" => memcmp, "_bcmp" => memcmp, "_memchr" => memchr, "_memmem" => memmem, "_memset_pattern4" => pattern4, "_memset_pattern8" => pattern8, "_memset_pattern16" => pattern16,
    "_strlen" => strlen, "_strnlen" => strnlen, "_strcpy" => strcpy, "___strcpy_chk" => strcpy, "_stpcpy" => stpcpy, "___stpcpy_chk" => stpcpy, "_strncpy" => strncpy, "___strncpy_chk" => strncpy, "_strcat" => strcat, "___strcat_chk" => strcat, "_strncat" => strncat, "___strncat_chk" => strncat, "_strlcpy" => strlcpy, "___strlcpy_chk" => strlcpy, "_strlcat" => strlcat, "___strlcat_chk" => strlcat,
    "_strcmp" => strcmp, "_strcoll" => strcmp, "_strncmp" => strncmp, "_strcasecmp" => strcasecmp, "_strncasecmp" => strncasecmp, "_strchr" => strchr, "_index" => strchr, "_strrchr" => strrchr, "_rindex" => strrchr, "_strstr" => strstr, "_strcasestr" => strcasestr, "_strspn" => strspn, "_strcspn" => strcspn, "_strpbrk" => strpbrk, "_strdup" => strdup, "_strndup" => strndup, "_strsep" => strsep, "_strtok" => strtok, "_strtok_r" => strtok_r,
    "_setlocale" => setlocale, "_nl_langinfo" => nl_langinfo,
    "___maskrune" => maskrune, "___istype" => maskrune, "___tolower" => tolower, "___toupper" => toupper, "_tolower" => tolower, "_toupper" => toupper, "_isalpha" => isalpha, "_iscntrl" => iscntrl, "_isdigit" => isdigit, "_isgraph" => isgraph, "_islower" => islower, "_ispunct" => ispunct, "_isspace" => isspace, "_isupper" => isupper, "_isxdigit" => isxdigit, "_isblank" => isblank, "_isprint" => isprint, "_isalnum" => isalnum,
    "_strtol" => strtol, "_strtoll" => strtol, "_strtoimax" => strtol, "_strtoq" => strtol, "_strtoul" => strtoul, "_strtoull" => strtoul, "_strtoumax" => strtoul, "_strtouq" => strtoul, "_atoi" => atoi, "_atol" => atol, "_atoll" => atol, "_strtod" => strtod, "_strtof" => strtof, "_atof" => atof,
    "_snprintf" => snprintf, "_sprintf" => sprintf, "___snprintf_chk" => snprintf_chk, "___sprintf_chk" => sprintf_chk, "_asprintf" => asprintf, "_vsnprintf" => vsnprintf, "___vsnprintf_chk" => vsnprintf_chk, "_vsprintf" => vsprintf, "_vasprintf" => vasprintf, "_sscanf" => sscanf, "_vsscanf" => vsscanf,
    "_qsort" => qsort, "_mergesort" => qsort, "_heapsort" => qsort, "_qsort_r" => qsort_r, "_bsearch" => bsearch, "_abs" => abs, "_labs" => labs, "_llabs" => labs,
    "_getentropy" => getentropy, "_arc4random" => arc4random, "_arc4random_buf" => arc4random_buf, "_arc4random_uniform" => arc4random_uniform, "_rand" => rand, "_random" => rand, "_srand" => srand, "_srandom" => srand, "_srandomdev" => srand, "_drand48" => drand48, "_srand48" => srand,
    "_sin" => sin, "_cos" => cos, "_tan" => tan, "_asin" => asin, "_acos" => acos, "_atan" => atan, "_sinh" => sinh, "_cosh" => cosh, "_tanh" => tanh, "_asinh" => asinh, "_acosh" => acosh, "_atanh" => atanh, "_exp" => exp, "_exp2" => exp2, "___exp10" => exp10, "_expm1" => expm1, "_log" => log, "_log2" => log2, "_log10" => log10, "_log1p" => log1p, "_sqrt" => sqrt, "_cbrt" => cbrt, "_floor" => floor, "_ceil" => ceil, "_trunc" => trunc, "_round" => round, "_rint" => rint, "_nearbyint" => rint, "_fabs" => fabs,
    "_erf" => erf, "_erfc" => erfc, "_tgamma" => tgamma, "_lgamma" => lgamma, "_gamma" => lgamma, "_lgamma_r" => lgamma_r, "_logb" => logb, "_j0" => j0, "_j1" => j1, "_jn" => jn, "_y0" => y0, "_y1" => y1, "_yn" => yn,
    "_sinf" => sinf, "_cosf" => cosf, "_tanf" => tanf, "_asinf" => asinf, "_acosf" => acosf, "_atanf" => atanf, "_expf" => expf, "_exp2f" => exp2f, "_logf" => logf, "_log2f" => log2f, "_log10f" => log10f, "_sqrtf" => sqrtf, "_floorf" => floorf, "_ceilf" => ceilf, "_truncf" => truncf, "_roundf" => roundf, "_rintf" => rintf, "_nearbyintf" => rintf, "_fabsf" => fabsf, "_cbrtf" => cbrtf, "_tanhf" => tanhf, "_sinhf" => sinhf, "_coshf" => coshf,
    "_pow" => pow, "_atan2" => atan2, "_fmod" => fmod, "_hypot" => hypot, "_fmin" => fmin, "_fmax" => fmax, "_fdim" => fdim, "_nextafter" => nextafter, "_nexttoward" => nextafter, "_copysign" => copysign, "_remainder" => remainder, "_drem" => remainder, "_scalb" => scalb, "_scalbln" => scalbln, "_scalbn" => ldexp, "_ldexp" => ldexp, "_fma" => fma, "_frexp" => frexp, "_modf" => modf,
    "_powf" => powf, "_atan2f" => atan2f, "_fmodf" => fmodf, "_hypotf" => hypotf, "_fminf" => fminf, "_fmaxf" => fmaxf, "_lround" => lround, "_llround" => lround, "_lrint" => lrint, "_llrint" => lrint, "_lroundf" => lroundf, "___sincos_stret" => sincos_stret, "___sincosf_stret" => sincosf_stret,
}] }
