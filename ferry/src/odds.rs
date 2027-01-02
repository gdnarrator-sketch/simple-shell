//! Smaller things that programs asked for and that had no place yet.
use crate::base::*;
use crate::manners::lend;
use crate::objc::*;
use crate::{m, msg, path};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
const NAME: usize = 190; const HIDDEN: usize = 191;
/// Who waits for a file or a pipe to have something to read.
static READERS: Mutex<Vec<(Id, Id, Arc<AtomicBool>)>> = Mutex::new(vec![]);
fn waits(h: Id, b: Id) {
    { let mut l = READERS.lock().unwrap(); if let Some(i) = l.iter().position(|r| r.0 == h) { let r = l.remove(i); r.2.store(false, Relaxed); } } if b == 0 { return }
    let b = block_copy(b); let on = Arc::new(AtomicBool::new(true)); READERS.lock().unwrap().push((h, b, on.clone())); let fd = *own::<i32>(h); retain(h);
    crate::sync::start(1 << 20, Box::new(move || { while on.load(Relaxed) { if !crate::port::can(fd as u64, 1) { std::thread::sleep(std::time::Duration::from_millis(4)); continue } let f: extern "sysv64" fn(Id, Id) = unsafe { std::mem::transmute(crate::appkit::block_code(b)) }; f(b, h); } release(h); block_release(b) }), false);
}
pub fn begin() {
    lend("NSFileHandle", &[m!("setReadabilityHandler:", |s, b: Id| -> () { waits(s, b) }), m!("readabilityHandler", |s| -> Id { READERS.lock().unwrap().iter().find(|r| r.0 == s).map_or(0, |r| r.1) }), m!("setWriteabilityHandler:", |s, b: Id| -> () { if b != 0 { let f: extern "sysv64" fn(Id, Id) = unsafe { std::mem::transmute(crate::appkit::block_code(b)) }; f(b, s) } }), m!("writeData:error:", |s, d: Id, e: *mut Id| -> bool { msg![(); s, "writeData:", d => Id]; true }), m!("readDataToEndOfFileAndReturnError:", |s, e: *mut Id| -> Id { msg![Id; s, "readDataToEndOfFile"] }), m!("readDataUpToLength:error:", |s, n: usize, e: *mut Id| -> Id { msg![Id; s, "readDataOfLength:", n => usize] }), m!("closeAndReturnError:", |s, e: *mut Id| -> bool { msg![(); s, "closeFile"]; true }), m!("synchronizeAndReturnError:", |s, e: *mut Id| -> bool { true }), m!("seekToEndReturningOffset:error:", |s, o: *mut u64, e: *mut Id| -> bool { let n = msg![u64; s, "seekToEndOfFile"]; if !o.is_null() { unsafe { *o = n } } true }), m!("seekToOffset:error:", |s, n: u64, e: *mut Id| -> bool { msg![(); s, "seekToFileOffset:", n => u64]; true }), m!("getOffset:error:", |s, o: *mut u64, e: *mut Id| -> bool { let n = msg![u64; s, "offsetInFile"]; if !o.is_null() { unsafe { *o = n } } true })], &[]);
    lend("NSData", &[m!("writeToURL:options:error:", |s, u: Id, o: usize, e: *mut Id| -> bool { msg![bool; s, "writeToFile:options:error:", ns(crate::system::url_file(u)) => Id, o => usize, e => *mut Id] })], &[]);
    lend("NSString", &[m!("initWithContentsOfURL:encoding:error:", |s, u: Id, n: usize, e: *mut Id| -> Id { msg![Id; s, "initWithContentsOfFile:encoding:error:", ns(crate::system::url_file(u)) => Id, n => usize, e => *mut Id] }), m!("initWithContentsOfURL:usedEncoding:error:", |s, u: Id, n: *mut usize, e: *mut Id| -> Id { if !n.is_null() { unsafe { *n = 4 } } msg![Id; s, "initWithContentsOfFile:encoding:error:", ns(crate::system::url_file(u)) => Id, 4 => usize, e => *mut Id] })], &[]);
    lend("NSURL", &[m!("hasDirectoryPath", |s| -> bool { let t = text(msg![Id; s, "absoluteString"]); t.ends_with('/') || std::fs::metadata(path::host(&crate::system::url_file(s))).is_ok_and(|m| m.is_dir()) && t.starts_with("file") && t.ends_with('/') })], &[]);
    for c in ["NSWindow", "NSMenuItem"] { lend(c, &[m!("identifier", |s| -> Id { get_assoc(s, NAME) }), m!("setIdentifier:", |s, t: Id| -> () { set_assoc(s, NAME, t, 3) })], &[]); }
    lend("NSMenuItem", &[m!("setAllowsKeyEquivalentWhenHidden:", |s, b: bool| -> () { set_assoc(s, HIDDEN, num(Num::B(b)), 1) }), m!("allowsKeyEquivalentWhenHidden", |s| -> bool { let v = get_assoc(s, HIDDEN); v != 0 && msg![bool; v, "boolValue"] }), m!("setAllowsAutomaticKeyEquivalentLocalization:", |s, b: bool| -> () {}), m!("setAllowsAutomaticKeyEquivalentMirroring:", |s, b: bool| -> () {})], &[]);
    lend("NSSegmentedControl", &[m!("selectSegmentWithTag:", |s, t: i64| -> bool { let n = msg![i64; s, "segmentCount"]; for i in 0..n { if answers(s, sel("tagForSegment:")) && msg![i64; s, "tagForSegment:", i => i64] == t { msg![(); s, "setSelectedSegment:", i => i64]; return true } } if t >= 0 && t < n { msg![(); s, "setSelectedSegment:", t => i64]; true } else { false } })], &[]);
    lend("NSTableColumn", &[m!("setAlignment:", |s, n: i64| -> () {})], &[]);
    lend("NSGraphicsContext", &[m!("compositingOperation", |s| -> u64 { 2 })], &[]);
    lend("NSLocale", &[m!("localizedStringForCalendarIdentifier:", |s, i: Id| -> Id { ns(match text(i).as_str() { "gregorian" => "Gregorian Calendar", "iso8601" => "ISO-8601 Calendar", "buddhist" => "Buddhist Calendar", "chinese" => "Chinese Calendar", "hebrew" => "Hebrew Calendar", "japanese" => "Japanese Calendar", "indian" => "Indian National Calendar", "persian" => "Persian Calendar", x if x.starts_with("islamic") => "Islamic Calendar", _ => "Calendar" }) })], &[]);
    if named("LAContext").is_some() { lend("LAContext", &[m!("setInteractionNotAllowed:", |s, b: bool| -> () {}), m!("interactionNotAllowed", |s| -> bool { false })], &[]); }
    // starting with the computer is the user's own choice in SimpleOS's settings: a program can ask, but not switch it on
    class("SMAppService", "NSObject", &[m!("status", |s| -> i64 { 0 }), m!("registerAndReturnError:", |s, e: *mut Id| -> bool { error(e, "SMAppServiceErrorDomain", 1, "Programs made for the Mac can’t start with the computer by themselves here."); false }), m!("unregisterAndReturnError:", |s, e: *mut Id| -> bool { true }), m!("unregisterWithCompletionHandler:", |s, b: Id| -> () { if b != 0 { let f: extern "sysv64" fn(Id, Id) = unsafe { std::mem::transmute(crate::appkit::block_code(b)) }; f(b, 0) } })],
        &[m!("mainAppService", |c| -> Id { single(c) }), m!("loginItemServiceWithIdentifier:", |c, n: Id| -> Id { single(c) }), m!("agentServiceWithPlistName:", |c, n: Id| -> Id { single(c) }), m!("daemonServiceWithPlistName:", |c, n: Id| -> Id { single(c) }), m!("statusForLegacyURL:", |c, n: Id| -> i64 { 0 }), m!("openSystemSettingsLoginItems", |c| -> () {})]);
    class("FIFinderSyncController", "NSObject", &[], &[m!("isExtensionEnabled", |c| -> bool { false }), m!("showExtensionManagementInterface", |c| -> () {}), m!("defaultController", |c| -> Id { single(c) })]);
    for (c, l) in [("ODSession", "defaultSession"), ("ODNode", "")] { if named(c).is_none() { class(c, "NSObject", &[], &[]); } let _ = l; }
    lend("ODSession", &[], &[m!("defaultSession", |c| -> Id { single(c) })]); // no directory of users to ask
    lend("ODNode", &[m!("initWithSession:type:error:", |s, o: Id, t: u32, e: *mut Id| -> Id { error(e, "com.apple.OpenDirectory", 2000, "There is no directory of users here."); 0 })], &[m!("nodeWithSession:type:error:", |c, o: Id, t: u32, e: *mut Id| -> Id { error(e, "com.apple.OpenDirectory", 2000, "There is no directory of users here."); 0 })]);
}
// ---- the old random numbers of 48 bits: after the same seed always the same row
static X48: Mutex<u64> = Mutex::new(0x1234_abcd_330e);
fn turn48(x: u64) -> u64 { x.wrapping_mul(0x5_deec_e66d).wrapping_add(11) & 0xffff_ffff_ffff }
fn next48() -> u64 { let mut x = X48.lock().unwrap(); *x = turn48(*x); *x }
fn given48(p: *mut u16) -> u64 { unsafe { let x = turn48(*p as u64 | (*p.add(1) as u64) << 16 | (*p.add(2) as u64) << 32); (*p, *p.add(1), *p.add(2)) = (x as u16, (x >> 16) as u16, (x >> 32) as u16); x } }
extern "sysv64" fn drand48() -> f64 { next48() as f64 / (1u64 << 48) as f64 }
extern "sysv64" fn erand48(p: *mut u16) -> f64 { given48(p) as f64 / (1u64 << 48) as f64 }
extern "sysv64" fn lrand48() -> i64 { (next48() >> 17) as i64 }
extern "sysv64" fn nrand48(p: *mut u16) -> i64 { (given48(p) >> 17) as i64 }
extern "sysv64" fn mrand48() -> i64 { (next48() >> 16) as i32 as i64 }
extern "sysv64" fn jrand48(p: *mut u16) -> i64 { (given48(p) >> 16) as i32 as i64 }
extern "sysv64" fn srand48(n: i64) { *X48.lock().unwrap() = (n as u32 as u64) << 16 | 0x330e }
pub fn all() -> Vec<crate::c::T> { vec![crate::table! { "_drand48" => drand48, "_erand48" => erand48, "_lrand48" => lrand48, "_nrand48" => nrand48, "_mrand48" => mrand48, "_jrand48" => jrand48, "_srand48" => srand48 }] }
#[cfg(test)] mod tests { #[test] fn old_dice() { super::srand48(1); assert_eq!(super::lrand48(), 89400484); assert_eq!(super::turn48(0x1_330e), (0x1_330eu64 * 0x5_deec_e66d + 11) & 0xffff_ffff_ffff); super::srand48(0); assert!((super::drand48() - 0.170828).abs() < 1e-5) } }
