//! Small things that fit nowhere else: jumps out of functions, tables with names, what only the Mac has.
use crate::base::*;
use crate::c::{self, S, T, fail, string};
use crate::objc::*;
use crate::{m, table};
use std::collections::HashMap;
use std::sync::Mutex;

#[unsafe(naked)]
unsafe extern "sysv64" fn setjmp() { core::arch::naked_asm!("mov [rdi], rbx", "mov [rdi+8], rbp", "mov [rdi+16], r12", "mov [rdi+24], r13", "mov [rdi+32], r14", "mov [rdi+40], r15", "lea rax, [rsp+8]", "mov [rdi+48], rax", "mov rax, [rsp]", "mov [rdi+56], rax", "stmxcsr [rdi+64]", "fnstcw [rdi+68]", "xor eax, eax", "ret") }
#[unsafe(naked)]
unsafe extern "sysv64" fn longjmp() { core::arch::naked_asm!("mov eax, esi", "test eax, eax", "jne 2f", "inc eax", "2:", "mov rbx, [rdi]", "mov rbp, [rdi+8]", "mov r12, [rdi+16]", "mov r13, [rdi+24]", "mov r14, [rdi+32]", "mov r15, [rdi+40]", "ldmxcsr [rdi+64]", "fldcw [rdi+68]", "mov rsp, [rdi+48]", "jmp qword ptr [rdi+56]") }
extern "sysv64" fn ldexpf(x: f32, n: i32) -> f32 { (x as f64 * 2f64.powi(n.clamp(-400, 400))) as f32 }
extern "sysv64" fn zero(_: usize, _: usize, _: usize) -> usize { 0 }
extern "sysv64" fn minus() -> i32 { fail(45) }
extern "sysv64" fn bz_no() -> i32 { -9 }
extern "sysv64" fn prio_max(_: i32) -> i32 { 47 } extern "sysv64" fn prio_min(_: i32) -> i32 { 15 }
extern "sysv64" fn pidpath(_: i32, b: *mut u8, n: u32) -> i32 { let p = crate::os::ARGS.get().unwrap().path.as_bytes(); c::put(b, n as usize, p); p.len() as i32 }
// BSD's tables, which the unwinder and old programs use: a key at the start of each entry
struct Table { key: usize, size: usize, word: bool, m: Mutex<HashMap<Vec<u8>, usize>> }
#[repr(C)] struct Ctl { num: i64, ssize: i64, dsize: i64, maxd: i64, ffactor: i64, key: usize, entry: usize, hash: usize }
extern "sysv64" fn hash_create(_: S, _: i64, i: *const Ctl, fl: i32) -> *mut Table { let i = unsafe { &*i }; Box::into_raw(Box::new(Table { key: i.key, size: i.entry, word: fl & 0x10 != 0 || fl & 0x20 != 0, m: Mutex::default() })) }
extern "sysv64" fn hash_search(t: &Table, k: *const u8, what: i32, found: *mut bool) -> usize {
    let key = if t.word { unsafe { std::slice::from_raw_parts(k, t.key) }.to_vec() } else { c::bytes(k as S).to_vec() }; let mut m = t.m.lock().unwrap(); let old = m.get(&key).copied(); if !found.is_null() { unsafe { *found = old.is_some() } }
    match (what, old) { (0, o) => o.unwrap_or(0), (2, Some(_)) => m.remove(&key).unwrap(), (1 | 3, Some(o)) => o, (1 | 3, None) => { let p = c::malloc(t.size); unsafe { std::ptr::write_bytes(p, 0, t.size); std::ptr::copy_nonoverlapping(k, p, t.key.min(t.size)); } m.insert(key, p as usize); p as usize } _ => 0 }
}
extern "sysv64" fn hash_destroy(_: usize) {}
// making classes and objects by hand
extern "sysv64" fn construct(c: usize, _: usize) -> Id { create(c, 0) }
extern "sysv64" fn extra(o: Id) -> usize { o + info(class_of(o)).map_or(16, |i| i.size) }
extern "sysv64" fn names_for(_: S, n: *mut u32) -> *mut S { if !n.is_null() { unsafe { *n = 0 } } std::ptr::null_mut() }
extern "sysv64" fn data_create(p: *const u8, n: usize, _: usize, _: usize) -> Id { put("NSData", unsafe { std::slice::from_raw_parts(p, n) }.to_vec()) }
extern "sysv64" fn popen(_: S, _: S) -> usize { fail(45); 0 }
extern "sysv64" fn pclose(_: usize) -> i32 { -1 }
pub fn begin() {
    class("NSTextInputContext", "NSObject", &[m!("initWithClient:", |s, o: Id| -> Id { s }), m!("handleEvent:", |s, e: Id| -> bool { use crate::appkit::inner::*; let k = app().key; if e == 0 || own::<Event>(e).kind != 10 || k == 0 { return false } let f = wn(k).first; if f == 0 || !answers(f, sel("insertText:replacementRange:")) { return false } interpret(f, e); true }), m!("discardMarkedText", |s| -> () {}), m!("invalidateCharacterCoordinates", |s| -> () {}), m!("activate", |s| -> () {}), m!("deactivate", |s| -> () {}), m!("selectedKeyboardInputSource", |s| -> Id { ns("com.apple.keylayout.US") })], &[m!("currentInputContext", |c| -> Id { the("NSTextInputContext") })]);
    class("NSAppleEventManager", "NSObject", &[m!("setEventHandler:andSelector:forEventClass:andEventID:", |s, o: Id, q: Sel, a: u32, b: u32| -> () {}), m!("removeEventHandlerForEventClass:andEventID:", |s, a: u32, b: u32| -> () {}), m!("currentAppleEvent", |s| -> Id { 0 })], &[m!("sharedAppleEventManager", |c| -> Id { the("NSAppleEventManager") })]); let _ = string as fn(S) -> String; }
pub fn all() -> Vec<T> { vec![table! {
    "_setjmp" => setjmp, "__setjmp" => setjmp, "_sigsetjmp" => setjmp, "_longjmp" => longjmp, "__longjmp" => longjmp, "_siglongjmp" => longjmp, "_ldexpf" => ldexpf, "_scalbnf" => ldexpf,
    "_BZ2_bzDecompressInit" => bz_no, "_BZ2_bzDecompress" => bz_no, "_BZ2_bzDecompressEnd" => bz_no, "_BZ2_bzCompressInit" => bz_no, "_BZ2_bzCompress" => bz_no, "_BZ2_bzCompressEnd" => bz_no,
    "_hash_create" => hash_create, "_hash_search" => hash_search, "_hash_destroy" => hash_destroy, "_sched_get_priority_max" => prio_max, "_sched_get_priority_min" => prio_min, "_setitimer" => zero, "_proc_pidpath" => pidpath, "_popen" => popen, "_pclose" => pclose, 
    "_class_getIvarLayout" => zero, "_objc_constructInstance" => construct, "_object_getIndexedIvars" => extra, "_objc_copyClassNamesForImage" => names_for, "_objc_initializeClassPair" => zero, "_dispatch_data_create" => data_create
}] }
