//! Ferry: runs programs made for the Mac.
//!
//! It is not an emulator. Code for Intel Macs is code for the same processors Windows PCs have, so it runs as it is. What is
//! missing on Windows is the system around it, and that is what this is: it puts the program into memory, ties it together
//! and answers each thing it asks of macOS with our own code.
#![allow(static_mut_refs, improper_ctypes_definitions, clippy::missing_safety_doc)]
pub mod appkit;
pub mod bar;
pub mod tool; pub mod base; pub mod bits; pub mod c; pub mod clock; pub mod odds; pub mod kit; pub mod car; mod extra; mod logic; mod manners; mod paste; mod icons; mod gaps; pub mod pages; pub mod rich; pub mod story; pub mod tables; mod webkit; mod wants; mod dates; pub mod strip; mod swiftrt; mod store; mod curl; pub mod cocoa; pub mod desk; pub mod fall; pub mod fill; pub mod funcs; pub mod fuller; pub mod geo; pub mod gfx; pub mod lists; pub mod letters; pub mod macho; pub mod mem; pub mod more; pub mod msl; pub mod mtl; pub mod net; pub mod nib; pub mod odd; pub mod objc; pub mod os; pub mod path; pub mod play; pub mod gpu; pub mod half; pub mod port; pub mod rest; pub mod shade; pub mod run; pub mod screen; pub mod stdio; pub mod swift; pub mod sync; pub mod system; pub mod web; pub mod wide; pub mod words; mod units; mod gauge; mod grid; mod shelf; mod touch; mod float; pub mod signs;
use macho::{Image, Res, Start};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static IMAGES: Mutex<Vec<&'static Image>> = Mutex::new(vec![]);
pub fn images() -> Vec<&'static Image> { IMAGES.lock().unwrap().clone() }
static DATA: OnceLock<Vec<usize>> = OnceLock::new();
fn ours() -> &'static HashMap<&'static str, usize> {
    static O: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    O.get_or_init(|| {
        let mut m: HashMap<&'static str, usize> = more::weak().iter().copied().collect();
        for t in [clock::all(), odds::all(), wants::all(), gauge::all(), units::all(), story::all(), rich::all(), swiftrt::all(), swift::all(), extra::all(), curl::all(), fuller::all(), c::all(), os::all(), sync::all(), stdio::all(), more::all(), objc::all(), play::all(), net::all(), odd::all(), bar::all(), tool::all(), paste::all(), icons::all(), gaps::all(), rest::all(), port::all(), mtl::all(), half::all(), fill::all(), funcs::all(), run::all(), gfx::all(), appkit::all(), wide::all(), letters::all()].into_iter().flatten() { m.extend(t.iter().copied()) }
        unsafe {
            let mut data = vec![];
            static GUARD: u64 = 0x00a5_3c7e_1d92_b64f; static ZERO: [u64; 8] = [0; 8];
            for (n, a) in [("___progname", swiftrt::name()), ("_NSDataDeallocatorFree", swiftrt::NONE.as_ptr() as usize), ("_NSDataDeallocatorUnmap", swiftrt::NONE.as_ptr() as usize), ("_NSDataDeallocatorVM", swiftrt::NONE.as_ptr() as usize), ("__dispatch_source_type_timer", run::TIMER.as_ptr() as usize), ("__dispatch_source_type_read", run::READ.as_ptr() as usize), ("__dispatch_source_type_write", run::WRITE.as_ptr() as usize), ("__dispatch_source_type_data_add", run::ADD.as_ptr() as usize), ("__dispatch_source_type_data_or", run::OR.as_ptr() as usize), ("__dispatch_source_type_data_replace", run::SWAP.as_ptr() as usize), ("_objc_debug_isa_class_mask", &raw const objc::ISA as usize), ("_optarg", &raw const half::ARG as usize), ("_optind", &raw const half::IND as usize), ("_opterr", &raw const half::ERR as usize), ("_optopt", &raw const half::OPT as usize), ("_optreset", &raw const half::RESET as usize), ("_h_errno", &raw const net::H_ERR as usize), ("_bootstrap_port", &raw const port::BOOTSTRAP as usize), ("_NDR_record", rest::NDR.as_ptr() as usize), ("_in6addr_loopback", rest::LOOP6.as_ptr() as usize), ("___mb_cur_max", &raw const fill::MB as usize), ("_timezone", &raw const fill::ZONE as usize), ("_tzname", &raw const fill::ZONES as usize), ("_in6addr_any", &raw const ZERO as usize), ("_matrix_identity_float4x4", wants::PLAIN.as_ptr() as usize), ("__os_log_default", &raw const story::LOG as usize),  ("___stderrp", &raw const stdio::STD[2] as usize), ("___stdoutp", &raw const stdio::STD[1] as usize), ("___stdinp", &raw const stdio::STD[0] as usize), ("__DefaultRuneLocale", &raw const c::RUNES as usize), ("_environ", &raw const os::ENVIRON as usize), ("_signgam", &raw const c::SIGNGAM as usize), ("___stack_chk_guard", &raw const GUARD as usize), ("_NXArgc", &raw const os::ARGC as usize), ("_NXArgv", &raw const os::ARGV as usize), ("_mach_task_self_", ZERO.as_ptr() as usize), ("dyld_stub_binder", stub_binder as *const () as usize), ("____chkstk_darwin", chkstk as *const () as usize), ("___chkstk_darwin", chkstk as *const () as usize)] { m.insert(n, a); data.push(a); }
            let _ = DATA.set(data);
        }
        m
    })
}
/// All names are tied when a program is put in place, so nobody asks for this.
extern "sysv64" fn stub_binder() { eprintln!("a name was left untied"); os::abort() }
/// A page that macOS puts at the same place in every program. What the processor can do stands there, and some programs look it up themselves.
fn facts() {
    #[cfg(all(windows, target_arch = "x86_64"))] {
        const AT: usize = 0x7fff_ffe0_0000; let Some(p) = mem::take(AT, 4096, mem::May { read: true, write: true, run: false }) else { return }; if p != AT { return }
        let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(255) as u64; let mut c = 0x1 | 0x2 | 0x4 | 0x20 | 0x40 | 0x200 | n << 16;
        macro_rules! has { ($($f:tt $b:expr;)*) => { $(if is_x86_feature_detected!($f) { c |= $b; })* } }
        has! { "sse3" 0x8; "ssse3" 0x100; "sse4.1" 0x400; "sse4.2" 0x800; "aes" 0x1000; "avx" 0x100_0000; "rdrand" 0x200_0000; "f16c" 0x400_0000; "fma" 0x1000_0000; "avx2" 0x2000_0000; "bmi1" 0x4000_0000; "bmi2" 0x8000_0000; "adx" 1 << 34; "rdseed" 1 << 35; }
        unsafe { std::ptr::copy_nonoverlapping(b"commpage 64-bit\0".as_ptr(), p as *mut u8, 16); *((p + 0x10) as *mut u64) = c; *((p + 0x1e) as *mut u16) = 13; *((p + 0x20) as *mut u32) = c as u32; *((p + 0x26) as *mut u16) = 64; for o in [0x22, 0x34, 0x35, 0x36] { if o != 0x22 { *((p + o) as *mut u8) = n as u8 } } *((p + 0x38) as *mut u64) = 8 << 30 }
    }
}
/// Touches each page of a big step down the stack, so that it is there.
#[unsafe(naked)]
unsafe extern "sysv64" fn chkstk() { core::arch::naked_asm!("push rcx", "push rax", "lea rcx, [rsp+24]", "cmp rax, 4096", "jb 3f", "2:", "sub rcx, 4096", "test [rcx], rcx", "sub rax, 4096", "cmp rax, 4096", "ja 2b", "3:", "sub rcx, rax", "test [rcx], rcx", "pop rax", "pop rcx", "ret") }
/// With FERRY_TRACE set, every call to us is told first, with what it was given.
pub(crate) fn traced(n: &str, to: usize) -> usize {
    static ALL: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
    let mut a = ALL.lock().unwrap();
    *a.get_or_insert_default().entry(n.into()).or_insert_with(|| { let mut code = vec![0x49, 0xbb]; code.extend((c::keep(n) as u64).to_le_bytes()); code.extend([0x49, 0xba]); code.extend((to as u64).to_le_bytes()); code.extend([0x48, 0xb8]); let p = mem::take(0, 4096, mem::May { read: true, write: true, run: true }).unwrap(); code.truncate(20); let b = trace_in as *const () as u64; code.extend([0xff, 0x25, 0, 0, 0, 0]); code.extend(b.to_le_bytes()); unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), p as *mut u8, code.len()) } p })
}
#[unsafe(naked)]
unsafe extern "sysv64" fn trace_in() { core::arch::naked_asm!("push rbp", "mov rbp, rsp", "push rax", "push r10", "push r9", "push r8", "push rcx", "push rdx", "push rsi", "push rdi", "sub rsp, 128", "movups [rsp], xmm0", "movups [rsp+16], xmm1", "movups [rsp+32], xmm2", "movups [rsp+48], xmm3", "movups [rsp+64], xmm4", "movups [rsp+80], xmm5", "movups [rsp+96], xmm6", "movups [rsp+112], xmm7", "lea rsi, [rsp+128]", "mov rdi, r11", "call {f}", "movups xmm0, [rsp]", "movups xmm1, [rsp+16]", "movups xmm2, [rsp+32]", "movups xmm3, [rsp+48]", "movups xmm4, [rsp+64]", "movups xmm5, [rsp+80]", "movups xmm6, [rsp+96]", "movups xmm7, [rsp+112]", "add rsp, 128", "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop r8", "pop r9", "pop r10", "pop rax", "pop rbp", "jmp r10", f = sym trace_out) }
extern "sysv64" fn trace_out(n: c::S, r: &[usize; 6]) { let x = unsafe { *((r.as_ptr() as usize - 128) as *const [f32; 4]) }; eprintln!("{}({}, {}, {:x}, {:x}) {} {}", &c::string(n)[1..], peek(r[0]), peek(r[1]), r[2], r[3], x[0], f64::from_bits(x[0].to_bits() as u64 | (x[1].to_bits() as u64) << 32)) }
/// A number, or the text that it leads to.
fn peek(a: usize) -> String {
    #[cfg(windows)] if a > 65536 && a < 1 << 47 {
        #[link(name = "kernel32")] unsafe extern "system" { fn IsBadReadPtr(p: usize, n: usize) -> i32; }
        let mut v = vec![]; while v.len() < 120 && unsafe { IsBadReadPtr(a + v.len(), 1) } == 0 { let b = unsafe { *((a + v.len()) as *const u8) }; if b == 0 { break } v.push(b) }
        if v.len() > 1 && v.iter().all(|b| (32..127).contains(b) || *b == 10) { return format!("{:?}", String::from_utf8_lossy(&v)) }
    }
    format!("{a:x}")
}
pub fn find(n: &str) -> Option<usize> { images().iter().find_map(|i| i.exports.get(n).copied()).or_else(|| ours().get(n).copied()).or_else(|| objc::linked(n)).or_else(|| play::gl(n)).or_else(|| funcs::constant(n)) }
/// For a name nobody has. Called, it says which one it was. Read, for it may be a variable, it leads to a text that holds the name: the eight bytes at its start are both the place of that text and the start of an order that does no harm (`mov rax, …`), so the text has to lie where its place ends in B848 to BF48.
fn lacking(n: &str) -> usize {
    static ALL: Mutex<Option<(HashMap<String, usize>, usize, usize, usize)>> = Mutex::new(None);
    let mut a = ALL.lock().unwrap();
    let (m, at, k, next) = a.get_or_insert_with(|| (HashMap::new(), 0, 8, 0x2000_0000));
    if let Some(p) = m.get(n) { return *p }
    if *k == 8 { let all = mem::May { read: true, write: true, run: true }; *at = 0; while *next < 0x7000_0000 { let q = *next; *next += 65536; if let Some(p) = mem::take(q, 65536, all) { *at = p; break } } if *at == 0 { *at = mem::take(0, 65536, all).unwrap() } *k = 0 }
    if *k == 4 { *k = 6 } /* BC and BD would fill the register of the stack */ let (p, o) = (*at + 32 * *k, *at + 0xb848 + 256 * *k); *k += 1;
    let t = base::held(n.trim_start_matches('_')); unsafe { *(o as *mut [usize; 2]) = *(t as *const [usize; 2]) }
    let mut code = if o >> 32 == 0 { o.to_le_bytes().to_vec() } else { vec![0x90; 8] }; code.extend(if o >> 32 == 0 { [0, 0] } else { [0x90; 2] }); code.extend([0x48, 0xbf]); code.extend((c::keep(n) as u64).to_le_bytes()); code.extend([0x48, 0xb8]); code.extend((lacked as *const () as u64).to_le_bytes()); code.extend([0xff, 0xe0]);
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), p as *mut u8, code.len()) }
    m.insert(n.into(), p);
    p
}
#[unsafe(naked)]
unsafe extern "sysv64" fn lacked() { core::arch::naked_asm!("and rsp, -16", "call {f}", f = sym lacked_) }
extern "sysv64" fn lacked_(n: c::S) -> ! { stdio::flush(); eprintln!("This program needs something of macOS that the layer doesn't have yet: {}", c::string(n).trim_start_matches('_')); std::process::exit(127) }

/// Places that are said from where a library lies, as places that hold for those it brings along too.
fn own_paths(l: &[String], by: &Path) -> Vec<String> { let here = by.parent().map_or(String::new(), path::mac); l.iter().map(|p| match p.strip_prefix("@loader_path") { Some(r) => format!("{here}{r}"), None => p.clone() }).collect() }
fn near(name: &str, by: &Path, main: &Path, rpaths: &[String]) -> Option<PathBuf> {
    let sub = |s: &str| -> PathBuf { if let Some(r) = s.strip_prefix("@executable_path/") { main.parent().unwrap().join(r) } else if let Some(r) = s.strip_prefix("@loader_path/") { by.parent().unwrap().join(r) } else { path::host(s) } };
    if let Some(r) = name.strip_prefix("@rpath/") { return rpaths.iter().map(|p| sub(&format!("{}/", p.trim_end_matches('/'))).join(r)).find(|p| p.is_file()) }
    Some(sub(name)).filter(|p| p.is_file())
}
/// LLVM's C++ library, which takes the place of the Mac's; `cxx/build.sh` makes it.
const CXX: &str = "@@libc++";
fn cxx() -> Vec<u8> { use std::io::Read; let mut v = vec![]; let _ = flate2::read::ZlibDecoder::new(&include_bytes!("../cxx/libc++.z")[..]).read_to_end(&mut v); v }
fn is_cxx(n: &str) -> bool { n.starts_with("/usr/lib/libc++") || n == "/usr/lib/libunwind.dylib" }
/// Newer apps expect Swift's own library from the system. Here it comes from a folder that is named, or from another app on this PC that brought it along.
fn swift_lib(l: &str) -> Option<PathBuf> {
    let n = l.rsplit('/').next()?; let n = match n { "SwiftUICore" => "SwiftUI", n => n };
    if !(matches!(n, "SwiftUI" | "Combine" | "Symbols" | "CryptoKit" | "Charts" | "DeveloperToolsSupport" | "WidgetKit" | "Network" | "_QuickLook_SwiftUI") && l.starts_with("/System/Library/") || n.starts_with("libswift") && (l.starts_with("/usr/lib/swift/") || l.starts_with("@rpath/"))) { return None }
    static AT: OnceLock<Option<PathBuf>> = OnceLock::new();
    AT.get_or_init(|| { if let Some(p) = std::env::var_os("FERRY_SWIFT") { return Some(p.into()) } if let Some(d) = kit::dir() { return Some(d) } let apps = [path::host("/Applications"), path::host(&format!("{}/Applications", path::home()))]; let mut l: Vec<(u64, PathBuf)> = apps.iter().filter_map(|a| std::fs::read_dir(a).ok()).flatten().flatten().map(|e| e.path().join("Contents").join("Frameworks")).filter_map(|p| std::fs::metadata(p.join("libswiftCore.dylib")).ok().map(|m| (m.len(), p))).collect(); l.sort(); l.pop().map(|x| x.1) }).as_ref().map(|d| d.join(n)).filter(|p| p.is_file())
}
/// Puts a file and all it brings along into memory. Those it needs come first.
fn bring(p: &Path, main: &Path, rpaths: &[String], all: &mut Vec<(&'static Image, Vec<u8>)>) -> Res<()> {
    let cpp = p == Path::new(CXX);
    let full = if cpp { p.into() } else { std::fs::canonicalize(p).unwrap_or(p.into()) };
    if all.iter().any(|i| i.0.path == full) || images().iter().any(|i| i.path == full) { return Ok(()) }
    let d = if cpp { cxx() } else { std::fs::read(&full).map_err(|e| format!("{}: {e}", p.display()))? };
    let i: &'static Image = Box::leak(Box::new(macho::place(&full, &d)?));
    let mut r = own_paths(&i.head.rpaths, &full); r.extend_from_slice(rpaths);
    // programs that go back up their own stack need the same library for it
    let back = !cpp && macho::arches(&d).ok().and_then(|a| a.into_iter().find(|a| a.0 == macho::INTEL)).and_then(|a| d.get(a.1..a.1 + a.2)).and_then(|d| i.head.wants(d).ok()).is_some_and(|w| w.iter().any(|w| w.0 == "__Unwind_RaiseException" || w.0 == "__Unwind_Resume"));
    all.push((i, d));
    if back || i.head.libs.iter().any(|l| is_cxx(&l.0)) && !cpp { bring(Path::new(CXX), main, rpaths, all)? }
    for (l, weak) in &i.head.libs { if is_cxx(l) { continue } /* Swift's library of today also serves what was made for an older one */ let today = Some(l).filter(|l| l.contains("/libswift")).and_then(|l| swift_lib(l)).filter(|q| q.with_file_name("SwiftUI").is_file()); if let Some(q) = today.or_else(|| near(l, &full, main, &r)).or_else(|| swift_lib(l)) { bring(&q, main, &r, all)? } else if l.starts_with('@') && !weak { return Err(format!("A part of the program is missing: {l}")) } }
    Ok(())
}
/// A Mac keeps what belongs to a thread behind the register GS, and Windows has its own things there. Where a library
/// looks there by itself, it is sent to what stands for the same here: the thread's own address, or a free place.
fn threads(_i: &Image) { #[cfg(windows)] {
    #[link(name = "kernel32")] unsafe extern "system" { fn TlsAlloc() -> u32; } static FREE: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
    for s in _i.head.secs.iter().filter(|s| s.seg == "__TEXT" && s.name == "__text") { let (at, n) = (_i.slide.wrapping_add(s.at as usize), s.size as usize); if n < 9 { continue } let d = unsafe { std::slice::from_raw_parts_mut(at as *mut u8, n) }; let mut k = 0;
        while k + 9 <= n { if d[k] != 0x65 { k += 1; continue } if !(matches!(d[k + 1], 0x48 | 0x4c) && matches!(d[k + 2], 0x8b | 0x89) && d[k + 3] & 0xc7 == 4 && d[k + 4] == 0x25) { k += 1; continue }
            let was = u32::from_le_bytes(d[k + 5..k + 9].try_into().unwrap()); let now = if was == 0 { 0x30 } else if was % 8 == 0 && was < 768 * 8 { *FREE.lock().unwrap().get_or_insert_default().entry(was).or_insert_with(|| { let i = unsafe { TlsAlloc() }; if i < 64 { 0x1480 + i * 8 } else { was } }) } else { was };
            if now != was { d[k + 5..k + 9].copy_from_slice(&now.to_le_bytes()) } k += 9 } }
} }
fn load(p: &Path, main: &Path) -> Res<&'static Image> {
    let mut all = vec![];
    let over = images().first().map_or(vec![], |m| own_paths(&m.head.rpaths, &m.path)); // what is opened later also finds what the program finds
    bring(p, main, &over, &mut all)?;
    // what Swift adds to Foundation and AppKit is inside those on a Mac; here it comes along with whoever speaks Swift
    if all.iter().any(|i| i.0.head.libs.iter().any(|l| l.0.ends_with("/libswiftCore.dylib"))) { for (n, of) in [("FoundationMore", "/Foundation"), ("AppKitMore", "/AppKit")] { if let Some(q) = swift_lib(&format!("/usr/lib/swift/libswift{n}.dylib")).filter(|q| q.is_file() && all.iter().any(|i| i.0.head.libs.iter().any(|l| l.0.ends_with(of)))) { bring(&q, main, &over, &mut all)? } } }
    if std::env::var_os("FERRY_PARTS").is_some() { for i in &all { eprintln!("part {}", i.0.path.display()) } }
    let Some(first) = all.first().map(|a| a.0) else { let full = std::fs::canonicalize(p).unwrap_or(p.into()); return images().into_iter().find(|i| i.path == full).ok_or("It couldn't be opened.".into()) };
    IMAGES.lock().unwrap().extend(all.iter().map(|a| a.0));
    let tell = std::env::var_os("FERRY_TRACE").is_some(); let skip = std::env::var("FERRY_SKIP").unwrap_or_default(); let only = std::env::var("FERRY_TRACE").ok().filter(|o| o.len() > 1).map(|o| format!(",{o},"));
    // what is code of ours lies near this function; the rest is data, which can't be wrapped
    let code = |a: usize| a.abs_diff(ours as *const () as usize) < 64 << 20 && !DATA.get().unwrap().contains(&a);
    for (i, d) in &all {
        if i.tls.is_some() { let mut t = sync::TEMPLATES.lock().unwrap(); for s in i.head.secs.iter().filter(|s| s.kind == 0x13) { for k in 0..s.size as usize / 24 { unsafe { *((i.slide.wrapping_add(s.at as usize) + k * 24 + 8) as *mut u64) = t.len() as u64 } } } t.push(i.tls.unwrap()) }
        macho::tie(d, i, &mut |n, _, weak| match find(n) { Some(a) if tell && code(a) && only.as_ref().is_none_or(|o| o.contains(&format!(",{n},"))) && !skip.split(',').any(|k| k == n) => traced(n, a), Some(a) => a, None if weak && !n.starts_with("_CGS") && !n.starts_with("_SLS") => { if std::env::var_os("FERRY_PARTS").is_some() { eprintln!("without {n} in {}", i.path.file_name().unwrap_or_default().to_string_lossy()) } 0 } None => fuller::quiet(n).unwrap_or_else(|| { if std::env::var_os("FERRY_PARTS").is_some() { eprintln!("lacking {n} in {}", i.path.file_name().unwrap_or_default().to_string_lossy()) } lacking(n) }) })?
    }
    for (i, _) in &all { threads(i) }
    for (i, _) in &all { macho::seal(i) }
    for (i, _) in all.iter().rev() { objc::bring(i) }
    more::added(&all.iter().map(|a| a.0).collect::<Vec<_>>());
    // what has to happen before the program begins, in the libraries first
    for (i, _) in all.iter().rev() { begin(i) }
    Ok(first)
}
fn begin(i: &Image) {
    let a = os::ARGS.get().unwrap();
    for s in &i.head.secs {
        let at = i.slide.wrapping_add(s.at as usize);
        let fs: Vec<usize> = match s.kind { 9 => (0..s.size as usize / 8).map(|k| unsafe { *((at + k * 8) as *const usize) }).collect(), 22 => (0..s.size as usize / 4).map(|k| i.base + unsafe { *((at + k * 4) as *const u32) } as usize).collect(), _ => continue };
        for f in fs { let f: extern "sysv64" fn(i32, usize, usize, usize) = unsafe { std::mem::transmute(f) }; f(a.argc, a.argv, unsafe { os::ENVIRON }, 0) }
    }
}
pub fn open_lib(p: &str) -> Res<usize> {
    if (p.starts_with("/usr/lib/") || p.starts_with("/System/")) && !path::host(p).is_file() { return Ok(1) }
    let main = images()[0];
    let q = near(p, &main.path, &main.path, &main.head.rpaths).ok_or("It isn't there.")?;
    load(&q, &main.path).map(|i| i.base)
}
/// Runs a program to its end and gives back what it ended with.
pub fn run(p: &Path, args: &[String]) -> Res<i32> {
    let d = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    macho::arches(&d)?;
    let full = std::fs::canonicalize(p).unwrap_or(p.into());
    let mac = path::mac(&full);
    let mut argv = vec![mac.clone()];
    argv.extend(args.iter().map(|a| if cfg!(windows) && a.as_bytes().get(1) == Some(&b':') && matches!(a.as_bytes().get(2), Some(b'\\' | b'/')) { path::mac(Path::new(a)) } else if cfg!(windows) && a.contains('\\') && Path::new(a).exists() { a.replace('\\', "/") } else { a.clone() }));
    os::begin(); stdio::begin(); fall::begin();
    let a = os::Args { argc: argv.len() as i32, argv: os::vector(&argv), path: std::ffi::CString::new(mac).unwrap() };
    unsafe { os::ENVIRON = os::vector(&os::surroundings(&[])); os::ARGC = a.argc; os::ARGV = a.argv }
    let _ = os::ARGS.set(a);
    static OUT: Mutex<Option<String>> = Mutex::new(None);
    const STACK: usize = 16 << 20;
    sync::start(STACK, Box::new(move || {
        facts();
        sync::begin(STACK); sync::main_here(); fall::begin_main(); base::begin(); run::begin(); gfx::begin(); appkit::begin(); letters::begin(); fuller::begin(); play::begin(); mtl::begin(); desk::begin(); tables::begin(); nib::begin(); nib::begin_writing(); bar::begin(); tool::begin(); rest::begin(); web::begin(); odd::begin(); logic::begin(); pages::begin(); rich::begin(); strip::begin(); paste::begin(); icons::begin(); gaps::begin(); units::begin(); odds::begin(); grid::begin(); shelf::begin(); touch::begin(); float::begin(); manners::begin(); store::begin(); story::begin(); webkit::begin(); dates::begin(); objc::begin();
        let i = match load(&full, &full) { Ok(i) => i, Err(e) => { *OUT.lock().unwrap() = Some(e); return } };
        let a = os::ARGS.get().unwrap();
        match i.head.start {
            Start::Main(o) => { let f: extern "sysv64" fn(i32, usize, usize, usize) -> i32 = unsafe { std::mem::transmute(i.base + o as usize) }; let r = f(a.argc, a.argv, unsafe { os::ENVIRON }, 0); sync::clean(); os::exit(r) }
            Start::Thread(_) => *OUT.lock().unwrap() = Some("It talks to the Mac's core directly (as programs written in Go do). The layer can't do that yet.".into()),
            Start::None => *OUT.lock().unwrap() = Some("It is a library, not a program.".into()),
        }
    }), true);
    Err(OUT.lock().unwrap().take().unwrap_or("It stopped before it began.".into()))
}
/// The way in for SimpleOS: a program and what it is given, with the wishes of the person in the surroundings.
pub fn ship(a: &[String]) -> i32 {
    let _ = os::SELF.set(vec!["--ferry".into()]);
    if let Some(k) = std::env::var("FERRY_KEYS").ok().and_then(|k| screen::Keys::read(&k)) { *screen::KEYS.write().unwrap() = k }
    match run(Path::new(&a[0]), &a[1..]) { Ok(c) => c, Err(e) => { screen::say(&e); 126 } }
}
pub fn inspect(p: &str) -> i32 { os::console(); match look(Path::new(p)) { Ok(r) => { print!("{r}"); 0 } Err(e) => { eprintln!("{e}"); 1 } } }
fn objc_plain(n: &str) -> bool { !matches!(n, "__NSConcreteStackBlock" | "__NSConcreteGlobalBlock" | "__NSConcreteMallocBlock") && !n.starts_with("_OBJC_EHTYPE_") }
/// What a program needs and how much of it is there.
pub fn look(p: &Path) -> Res<String> {
    use std::fmt::Write;
    let d = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let a = macho::arches(&d)?;
    let mut o = String::new();
    let _ = writeln!(o, "made for: {}", a.iter().map(|a| match a.0 { macho::INTEL => "Intel Macs", macho::APPLE => "Macs with Apple's chips", _ => "others" }).collect::<Vec<_>>().join(", "));
    let Some(x) = a.iter().find(|a| a.0 == macho::INTEL) else { return Ok(o) };
    let d = d.get(x.1..x.1 + x.2).ok_or("The program is damaged.")?;
    // our classes are known once they are made
    base::begin(); run::begin(); gfx::begin(); appkit::begin(); letters::begin(); fuller::begin(); play::begin(); mtl::begin(); desk::begin(); tables::begin(); nib::begin(); nib::begin_writing(); bar::begin(); tool::begin(); rest::begin(); web::begin(); odd::begin(); logic::begin(); pages::begin(); rich::begin(); strip::begin(); paste::begin(); icons::begin(); gaps::begin(); units::begin(); odds::begin(); grid::begin(); shelf::begin(); touch::begin(); float::begin(); manners::begin(); store::begin(); story::begin(); webkit::begin(); dates::begin(); objc::begin();
    let own = macho::place(Path::new(CXX), &cxx())?;
    let class = |n: &str| n.strip_prefix("_OBJC_CLASS_$_").or_else(|| n.strip_prefix("_OBJC_METACLASS_$_")).is_some_and(|c| objc::named(c).is_some());
    // the program, and the libraries that it brings along and that need things of their own
    let full = std::fs::canonicalize(p).unwrap_or(p.into());
    let mut todo = vec![(full.clone(), d.to_vec(), Vec::<String>::new())];
    let mut seen = std::collections::BTreeSet::from([full.clone()]);
    let mut brought = std::collections::HashSet::new();
    let mut maybe = std::collections::BTreeSet::new();
    let (mut asks, mut lacks) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let mut swift = false;
    while let Some((at, d, over)) = todo.pop() {
        let h = macho::Head::read(&d)?;
        let mut r = own_paths(&h.rpaths, &at); r.extend(over);
        // which of its libraries come with the program
        let with: Vec<bool> = h.libs.iter().map(|l| {
            let first = at == full;
            if is_cxx(&l.0) { if first { let _ = writeln!(o, "needs {}", l.0); } return false }
            if let Some(q) = near(&l.0, &at, &full, &r) {
                let q = std::fs::canonicalize(&q).unwrap_or(q);
                if seen.insert(q.clone()) { if let Ok(f) = std::fs::read(&q) { if let Some(f) = macho::arches(&f).ok().and_then(|a| a.into_iter().find(|a| a.0 == macho::INTEL)).and_then(|a| f.get(a.1..a.1 + a.2)) { if let Ok(i) = macho::place(&q, f) { brought.extend(i.exports.into_keys()) } todo.push((q, f.to_vec(), r.clone())) } } }
                return true
            }
            if let Some(q) = swift_lib(&l.0) {
                if seen.insert(q.clone()) { if let Ok(f) = std::fs::read(&q) { if let Ok(i) = macho::place(&q, &f) { brought.extend(i.exports.into_keys()) } } if first { let _ = writeln!(o, "has {}", l.0); } }
                swift = true; return false
            }
            if seen.insert(l.0.clone().into()) || first { let _ = writeln!(o, "needs {}{}", l.0, if l.1 { " (if there)" } else { "" }); }
            false
        }).collect();
        for (n, lib, weak) in h.wants(&d)? {
            if lib > 0 && with.get(lib as usize - 1) == Some(&true) { continue }
            if !weak && !ours().contains_key(n.as_str()) && !own.exports.contains_key(&n) && !class(&n) && !play::has_gl(&n) && n != "___CFConstantStringClassReference" && !n.starts_with("__objc_") && funcs::constant(&n).is_none() { lacks.insert(n.clone()); }
            if weak && find(&n).is_none() && !own.exports.contains_key(&n) { maybe.insert(n.clone()); }
            if std::env::var_os("FERRY_TELL").is_some() && !ours().contains_key(n.as_str()) && !own.exports.contains_key(&n) && !n.starts_with("_OBJC") && !n.starts_with("_gl") && funcs::constant(&n).is_some() { let _ = writeln!(o, "value {n}"); }
            asks.insert(n);
        }
    }
    // Swift finds its names wherever they are, so all of the set counts
    if swift { if let Some(d) = swift_lib("/usr/lib/swift/libswiftCore.dylib").and_then(|q| q.parent().map(|d| d.to_path_buf())) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if let Ok(i) = std::fs::read(e.path()).map_err(|e| e.to_string()).and_then(|f| macho::place(&e.path(), &f)) { brought.extend(i.exports.into_keys()) } } } }
    lacks.retain(|n: &String| !brought.contains(n) && objc_plain(n));
    let _ = writeln!(o, "asks for {} things, {} are there", asks.len(), asks.len() - lacks.len());
    if std::env::var_os("FERRY_TELL").is_some() { for n in &maybe { let _ = writeln!(o, "maybe {n}"); } }
    for n in &lacks { let _ = writeln!(o, "missing {n}"); }
    Ok(o)
}
