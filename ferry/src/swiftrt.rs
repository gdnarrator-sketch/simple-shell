//! Odds and ends below Swift's own libraries: decimal numbers, a lock that its owner may take twice, and questions about the system that are answered with no.
use crate::base::*;
use crate::c::{S, T, bytes, string};
use crate::objc::*;
use crate::table;
use std::sync::atomic::{AtomicU32, Ordering::*};

// ---- decimal numbers: 38 digits and where the point stands
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct Decimal { head: u32, m: [u16; 8] }
impl Decimal {
    fn parts(&self) -> Option<(bool, u128, i32)> { let len = self.head >> 8 & 15; let neg = self.head >> 12 & 1 != 0; if len == 0 && neg { return None } Some((neg, (0..len.min(8) as usize).fold(0, |a, i| a | (self.m[i] as u128) << (16 * i)), self.head as u8 as i8 as i32)) }
    fn nan() -> Decimal { Decimal { head: 1 << 12, m: [0; 8] } }
    /// Short where it can be, rounded where it must be.
    fn of(neg: bool, mut v: u128, mut e: i32) -> Option<Decimal> {
        if v == 0 { return Some(Decimal { head: 1 << 13, m: [0; 8] }) }
        while v % 10 == 0 && e < 127 { v /= 10; e += 1 }
        while e < -128 { v = (v + 5) / 10; e += 1; if v == 0 { return Some(Decimal::default()) } }
        while e > 127 { v = v.checked_mul(10)?; e -= 1 }
        let m: [u16; 8] = std::array::from_fn(|i| (v >> (16 * i)) as u16); let len = 8 - m.iter().rev().take_while(|x| **x == 0).count() as u32;
        Some(Decimal { head: e as i8 as u8 as u32 | len << 8 | (neg as u32) << 12 | 1 << 13, m })
    }
}
/// Both with the point in the same place, as far as 38 digits allow.
fn same_place(a: (bool, u128, i32), b: (bool, u128, i32)) -> (u128, u128, i32) {
    let ((mut x, mut ex), (mut y, mut ey)) = ((a.1, a.2), (b.1, b.2)); if x == 0 { return (0, y, ey) } if y == 0 { return (x, 0, ex) }
    while ex > ey { if let Some(v) = x.checked_mul(10).filter(|v| *v < 1 << 126) { x = v; ex -= 1 } else { y = (y + 5) / 10; ey += 1 } }
    while ey > ex { if let Some(v) = y.checked_mul(10).filter(|v| *v < 1 << 126) { y = v; ey -= 1 } else { x = (x + 5) / 10; ex += 1 } }
    (x, y, ex)
}
fn done(o: *mut Decimal, d: Option<Decimal>) -> u64 { unsafe { *o = d.unwrap_or(Decimal::nan()) } if d.is_some() { 0 } else { 3 } }
fn sum(a: (bool, u128, i32), b: (bool, u128, i32)) -> Option<Decimal> { let (x, y, e) = same_place(a, b); if a.0 == b.0 { Decimal::of(a.0, x + y, e) } else if x >= y { Decimal::of(a.0, x - y, e) } else { Decimal::of(b.0, y - x, e) } }
fn times(a: (bool, u128, i32), b: (bool, u128, i32)) -> Option<Decimal> { let (mut x, mut y, mut e) = (a.1, b.1, a.2 + b.2); let v = loop { if let Some(v) = x.checked_mul(y) { break v } if x > y { x = (x + 5) / 10 } else { y = (y + 5) / 10 } e += 1 }; Decimal::of(a.0 != b.0, v, e) }
macro_rules! both { ($a:ident, $b:ident, $o:ident) => { { let (Some(x), Some(y)) = (unsafe { (*$a).parts() }, unsafe { (*$b).parts() }) else { unsafe { *$o = Decimal::nan() } return 0 }; (x, y) } } }
extern "sysv64" fn d_add(o: *mut Decimal, a: *const Decimal, b: *const Decimal, _: u64) -> u64 { let (x, y) = both!(a, b, o); done(o, sum(x, y)) }
extern "sysv64" fn d_sub(o: *mut Decimal, a: *const Decimal, b: *const Decimal, _: u64) -> u64 { let (x, y) = both!(a, b, o); done(o, sum(x, (!y.0, y.1, y.2))) }
extern "sysv64" fn d_mul(o: *mut Decimal, a: *const Decimal, b: *const Decimal, _: u64) -> u64 { let (x, y) = both!(a, b, o); done(o, times(x, y)) }
extern "sysv64" fn d_div(o: *mut Decimal, a: *const Decimal, b: *const Decimal, _: u64) -> u64 {
    let (x, y) = both!(a, b, o); if y.1 == 0 { unsafe { *o = Decimal::nan() } return 4 }
    let (mut rest, mut v, mut e) = (x.1 % y.1, x.1 / y.1, x.2 - y.2);
    while rest != 0 { let (Some(n), Some(r)) = (v.checked_mul(10).filter(|n| *n < 1 << 126), rest.checked_mul(10)) else { break }; v = n + r / y.1; rest = r % y.1; e -= 1 }
    done(o, Decimal::of(x.0 != y.0, v, e))
}
extern "sysv64" fn d_cmp(a: *const Decimal, b: *const Decimal) -> i64 { let (x, y) = match unsafe { ((*a).parts(), (*b).parts()) } { (Some(x), Some(y)) => (x, y), (x, y) => return x.is_some() as i64 - y.is_some() as i64 }; let (m, n, _) = same_place(x, y); let s = |neg: bool, v: u128| if neg { -(v as i128) } else { v as i128 }; s(x.0, m).cmp(&s(y.0, n)) as i64 }
extern "sysv64" fn d_compact(o: *mut Decimal) { if let Some((n, v, e)) = unsafe { (*o).parts() } && let Some(d) = Decimal::of(n, v, e) { unsafe { *o = d } } }
extern "sysv64" fn d_pow(o: *mut Decimal, a: *const Decimal, n: u64, _: u64) -> u64 { let Some(x) = (unsafe { (*a).parts() }) else { unsafe { *o = Decimal::nan() } return 0 }; let mut r = (false, 1u128, 0i32); for _ in 0..n.min(4096) { match times(r, x).and_then(|d| d.parts()) { Some(v) => r = v, None => return done(o, None) } } done(o, Decimal::of(r.0, r.1, r.2)) }
extern "sysv64" fn d_text(a: *const Decimal, _: Id) -> Id { ns(match unsafe { (*a).parts() } { None => "NaN".into(), Some((neg, v, e)) => { let mut t = v.to_string(); if e > 0 && v != 0 { t.push_str(&"0".repeat(e as usize)) } else if e < 0 { let n = (-e) as usize; if t.len() <= n { t = "0".repeat(n + 1 - t.len()) + &t } t.insert(t.len() - n, '.') } if neg { t.insert(0, '-') } t } }) }

// ---- a lock that its owner may take again
#[repr(C)] struct Twice { owner: AtomicU32, n: AtomicU32 }
fn me() -> u32 { thread_local!(static ME: u32 = { static N: AtomicU32 = AtomicU32::new(1); N.fetch_add(1, Relaxed) }); ME.with(|m| *m) }
extern "sysv64" fn twice_in(l: &Twice, _: u32) { let me = me(); if l.owner.load(Acquire) == me { l.n.fetch_add(1, Relaxed); return } let mut k = 0; while l.owner.compare_exchange_weak(0, me, Acquire, Relaxed).is_err() { k += 1; if k < 64 { std::hint::spin_loop() } else if k < 200 { std::thread::yield_now() } else { std::thread::sleep(std::time::Duration::from_micros(200)) } } }
extern "sysv64" fn twice_out(l: &Twice) { if l.n.load(Relaxed) > 0 { l.n.fetch_sub(1, Relaxed); } else { l.owner.store(0, Release) } }

extern "sysv64" fn zero() -> usize { 0 }
extern "sysv64" fn nothing() {}
extern "sysv64" fn one() -> usize { 1 }
extern "sysv64" fn failed() -> i32 { 5 }
extern "sysv64" fn minus() -> i32 { -1 }
extern "sysv64" fn usual() -> u32 { 0x15 }
extern "sysv64" fn read_over(_: u32, from: usize, n: usize, to: usize, got: *mut usize) -> i32 { if from < 4096 { return 1 } unsafe { std::ptr::copy(from as *const u8, to as *mut u8, n); if !got.is_null() { *got = n } } 0 }
extern "sysv64" fn pages(from: usize, to: usize, n: usize) { unsafe { std::ptr::copy(from as *const u8, to as *mut u8, n) } }
extern "sysv64" fn itself_(o: usize) -> usize { o } extern "sysv64" fn only_child(o: usize) -> usize { crate::base::list(vec![o]) }
extern "sysv64" fn other_super(c: usize, up: usize) -> usize { crate::objc::set_super(c, up) }
/// How much room the first kind in a line of kinds takes, and where the next begins.
extern "sysv64" fn size_of(t: S, size: *mut usize, align: *mut usize) -> S {
    fn go(b: &[u8], mut i: usize) -> (usize, usize, usize) {
        while i < b.len() && b"rnNoORVA".contains(&b[i]) { i += 1 }
        let Some(k) = b.get(i) else { return (0, 1, i) }; match k {
            b'c' | b'C' | b'B' => (1, 1, i + 1), b's' | b'S' => (2, 2, i + 1), b'i' | b'I' | b'f' => (4, 4, i + 1), b'v' => (0, 1, i + 1), b'^' => (8, 8, go(b, i + 1).2), b'D' => (16, 16, i + 1),
            b'@' => { let mut j = i + 1; if b.get(j) == Some(&b'?') { j += 1 } else if b.get(j) == Some(&b'"') { j += 1; while j < b.len() && b[j] != b'"' { j += 1 } j += 1 } (8, 8, j) }
            b'[' => { let mut j = i + 1; let mut n = 0; while j < b.len() && b[j].is_ascii_digit() { n = n * 10 + (b[j] - b'0') as usize; j += 1 } let (s, a, e) = go(b, j); (s * n, a, e + 1) }
            b'{' | b'(' => { let (shut, un) = if *k == b'{' { (b'}', false) } else { (b')', true) }; let mut j = i + 1; while j < b.len() && b[j] != b'=' && b[j] != shut { j += 1 } if b.get(j) == Some(&b'=') { j += 1 } let (mut s, mut a) = (0usize, 1usize);
                while j < b.len() && b[j] != shut { if b[j] == b'"' { j += 1; while j < b.len() && b[j] != b'"' { j += 1 } j += 1; continue } let (x, y, e) = go(b, j); if e <= j { break } s = if un { s.max(x) } else { s.next_multiple_of(y) + x }; a = a.max(y); j = e } (s.next_multiple_of(a), a, j + 1) }
            _ => (8, 8, i + 1) }
    }
    let b = bytes(t); let (s, a, e) = go(b, 0); unsafe { if !size.is_null() { *size = s } if !align.is_null() { *align = a } t.add(e.min(b.len())) }
}
pub static NONE: [usize; 2] = [0; 2];
pub fn name() -> usize { static N: std::sync::OnceLock<[usize; 1]> = std::sync::OnceLock::new(); N.get_or_init(|| [crate::c::keep(&std::env::args().nth(1).map_or("app".into(), |a| a.rsplit(['/', '\\']).next().unwrap_or("app").to_string())) as usize]).as_ptr() as usize }
pub fn all() -> Vec<T> { let _ = string; vec![table! {
    "_NSDecimalAdd" => d_add, "_NSDecimalSubtract" => d_sub, "_NSDecimalMultiply" => d_mul, "_NSDecimalDivide" => d_div, "_NSDecimalCompare" => d_cmp, "_NSDecimalCompact" => d_compact, "_NSDecimalPower" => d_pow, "_NSDecimalString" => d_text,
    "_os_unfair_recursive_lock_lock_with_options" => twice_in, "_os_unfair_recursive_lock_unlock" => twice_out, "_qos_class_self" => usual, "_voucher_adopt" => zero, "_voucher_copy" => zero,
    "_os_signpost_enabled" => zero, "_os_signpost_id_generate" => one, "_os_signpost_id_make_with_pointer" => one, "__os_signpost_emit_with_name_impl" => nothing, "_csops" => minus, "_task_threads" => failed, "_thread_suspend" => failed, "_thread_resume" => failed, "_mach_vm_read_overwrite" => read_over,
    "_NSAccessibilityPostNotification" => nothing, "_NSAccessibilityPostNotificationWithUserInfo" => nothing, "_NSAccessibilityRaiseBadArgumentException" => nothing, "_NSAccessibilityRoleDescription" => itself_, "_NSAccessibilityRoleDescriptionForUIElement" => zero, "_NSAccessibilityActionDescription" => itself_, "_NSAccessibilityUnignoredAncestor" => itself_, "_NSAccessibilityUnignoredDescendant" => itself_, "_NSAccessibilityUnignoredChildren" => itself_, "_NSAccessibilityUnignoredChildrenForOnlyChild" => only_child, "_NSAccessibilitySetMayContainProtectedContent" => zero,
    "__dyld_process_info_create" => zero, "__dyld_process_info_release" => nothing, "__dyld_process_info_for_each_image" => nothing, "__dyld_process_info_for_each_segment" => nothing,
    "_dispatch_data_copy_region" => zero, "_dispatch_io_create_with_path" => zero, "_dispatch_io_set_interval" => nothing, "_dispatch_read" => nothing, "_dispatch_write" => nothing, "_dispatch_source_get_mask" => zero, "_dispatch_source_set_registration_handler" => nothing,
    "_CGContextDrawLayerAtPoint" => nothing, "_CGContextDrawLayerInRect" => nothing, "_class_setSuperclass" => other_super, "_NSGetSizeAndAlignment" => size_of, "_NSCopyMemoryPages" => pages,
}] }
#[cfg(test)] mod tests { use super::*;
    fn d(neg: bool, v: u128, e: i32) -> Decimal { Decimal::of(neg, v, e).unwrap() }
    fn show(f: extern "sysv64" fn(*mut Decimal, *const Decimal, *const Decimal, u64) -> u64, a: Decimal, b: Decimal) -> (bool, u128, i32) { let mut o = Decimal::default(); f(&mut o, &a, &b, 0); o.parts().unwrap() }
    #[test] fn decimals_add_up() {
        assert_eq!(show(d_add, d(false, 1, -1), d(false, 2, -1)), (false, 3, -1)); assert_eq!(show(d_sub, d(false, 1, 0), d(false, 125, -2)), (true, 25, -2)); assert_eq!(show(d_mul, d(true, 15, -1), d(false, 4, 0)), (true, 6, 0)); assert_eq!(show(d_div, d(false, 1, 0), d(false, 8, 0)), (false, 125, -3));
        assert_eq!(d_cmp(&d(false, 10, -1), &d(false, 1, 0)), 0); assert_eq!(d_cmp(&d(true, 3, 0), &d(false, 1, 0)), -1); assert_eq!(std::mem::size_of::<Decimal>(), 20);
        let (mut s, mut a) = (0, 0); size_of(c"{CGRect={CGPoint=dd}{CGSize=dd}}i".as_ptr(), &mut s, &mut a); assert_eq!((s, a), (32, 8)); size_of(c"{x=ci[3s]}".as_ptr(), &mut s, &mut a); assert_eq!((s, a), (16, 4));
    }
}
