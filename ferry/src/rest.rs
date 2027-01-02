//! What bigger programs ask for besides: long numbers, named semaphores, clocks of the sound system, and the many parts of
//! macOS that may be missing on a Mac too, answered the way a Mac without them would.
use crate::base::*;
use crate::c::{S, T, fail, string};
use crate::objc::*;
use crate::{m, msg, table};
use std::sync::{Arc, Condvar, Mutex};

// ---- numbers of eighty bits, worked out with sixty-four
macro_rules! long1 { ($($n:ident $f:expr;)*) => { $(
    #[unsafe(naked)] unsafe extern "sysv64" fn $n() { extern "sysv64" fn f(x: f64) -> f64 { let g: fn(f64) -> f64 = $f; g(x) } core::arch::naked_asm!("sub rsp, 24", "fld tbyte ptr [rsp+32]", "fstp qword ptr [rsp]", "movsd xmm0, [rsp]", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 24", "ret", f = sym f) })* } }
macro_rules! long2 { ($($n:ident $f:expr;)*) => { $(
    #[unsafe(naked)] unsafe extern "sysv64" fn $n() { extern "sysv64" fn f(x: f64, y: f64) -> f64 { let g: fn(f64, f64) -> f64 = $f; g(x, y) } core::arch::naked_asm!("sub rsp, 24", "fld tbyte ptr [rsp+32]", "fstp qword ptr [rsp]", "fld tbyte ptr [rsp+48]", "fstp qword ptr [rsp+8]", "movsd xmm0, [rsp]", "movsd xmm1, [rsp+8]", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 24", "ret", f = sym f) })* } }
long1! { roundl |x| x.round(); floorl |x| x.floor(); ceill |x| x.ceil(); sqrtl |x| x.sqrt(); expl |x| x.exp(); logl |x| x.ln(); log2l |x| x.log2(); log10l |x| x.log10(); fabsl |x| x.abs(); sinl |x| x.sin(); cosl |x| x.cos(); truncl |x| x.trunc(); }
long1! { acoshl |x| x.acosh(); acosl |x| x.acos(); asinhl |x| x.asinh(); asinl |x| x.asin(); atanhl |x| x.atanh(); atanl |x| x.atan(); cbrtl |x| x.cbrt(); coshl |x| x.cosh(); sinhl |x| x.sinh(); tanhl |x| x.tanh(); tanl |x| x.tan();
    erfl |x| crate::c::host::erf(x); erfcl |x| crate::c::host::erfc(x); tgammal |x| crate::c::host::tgamma(x); lgammal |x| crate::c::host::lgamma(x); exp2l |x| x.exp2(); expm1l |x| x.exp_m1(); log1pl |x| x.ln_1p(); logbl |x| x.abs().log2().floor(); rintl |x| x.round_ties_even(); nanl |_| f64::NAN; }
long2! { atan2l |x, y| x.atan2(y); fdiml |x, y| (x - y).max(0.); fmaxl |x, y| x.max(y); fminl |x, y| x.min(y); hypotl |x, y| x.hypot(y); nextafterl |x, y| crate::c::host::nextafter(x, y); remainderl |x, y| rem(x, y).0; }
extern "sysv64" fn remquo(x: f64, y: f64, q: *mut i32) -> f64 { let r = rem(x, y); unsafe { *q = (r.1 & 7) as i32 * r.1.signum() as i32 } r.0 }
extern "sysv64" fn lgammaf_r(x: f32, s: *mut i32) -> f32 { unsafe { *s = if x < 0. && (x.floor() as i64) & 1 != 0 { -1 } else { 1 } } crate::c::host::lgamma(x as f64) as f32 }
extern "sysv64" fn tgammaf(x: f32) -> f32 { crate::c::host::tgamma(x as f64) as f32 }
long2! { powl |x, y| x.powf(y); fmodl |x, y| x % y; }
#[unsafe(naked)] unsafe extern "sysv64" fn ldexpl() { extern "sysv64" fn f(x: f64, n: i32) -> f64 { x * 2f64.powi(n) } core::arch::naked_asm!("sub rsp, 24", "fld tbyte ptr [rsp+32]", "fstp qword ptr [rsp]", "movsd xmm0, [rsp]", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 24", "ret", f = sym f) }
#[unsafe(naked)] unsafe extern "sysv64" fn frexpl() { core::arch::naked_asm!("sub rsp, 24", "fld tbyte ptr [rsp+32]", "fstp qword ptr [rsp]", "movsd xmm0, [rsp]", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 24", "ret", f = sym frexp_) }
#[unsafe(naked)] unsafe extern "sysv64" fn fmal() { extern "sysv64" fn f(x: f64, y: f64, z: f64) -> f64 { x.mul_add(y, z) } core::arch::naked_asm!("sub rsp, 40", "fld tbyte ptr [rsp+48]", "fstp qword ptr [rsp]", "fld tbyte ptr [rsp+64]", "fstp qword ptr [rsp+8]", "fld tbyte ptr [rsp+80]", "fstp qword ptr [rsp+16]", "movsd xmm0, [rsp]", "movsd xmm1, [rsp+8]", "movsd xmm2, [rsp+16]", "call {f}", "movsd [rsp], xmm0", "fld qword ptr [rsp]", "add rsp, 40", "ret", f = sym f) }
#[unsafe(naked)] unsafe extern "sysv64" fn llroundl() { extern "sysv64" fn f(x: f64) -> i64 { x.round() as i64 } core::arch::naked_asm!("sub rsp, 24", "fld tbyte ptr [rsp+32]", "fstp qword ptr [rsp]", "movsd xmm0, [rsp]", "call {f}", "add rsp, 24", "ret", f = sym f) }
extern "sysv64" fn frexp_(x: f64, e: *mut i32) -> f64 { if x == 0. || !x.is_finite() { unsafe { *e = 0 } return x } let b = x.to_bits(); let k = (b >> 52 & 2047) as i32; if k == 0 { let r = frexp_(x * 2f64.powi(64), e); unsafe { *e -= 64 } return r } unsafe { *e = k - 1022 } f64::from_bits(b & !(2047 << 52) | 1022 << 52) }
extern "sysv64" fn frexpf(x: f32, e: *mut i32) -> f32 { frexp_(x as f64, e) as f32 }
extern "sysv64" fn ilogb(x: f64) -> i32 { if x == 0. { return i32::MIN + 1 } let mut e = 0; frexp_(x, &mut e); e - 1 }
extern "sysv64" fn asinhf(x: f32) -> f32 { x.asinh() }
fn via(n: &str, x: f32) -> f32 { let f: extern "sysv64" fn(f64) -> f64 = unsafe { std::mem::transmute(crate::find(n).unwrap()) }; f(x as f64) as f32 }
extern "sysv64" fn erff(x: f32) -> f32 { via("_erf", x) } extern "sysv64" fn erfcf(x: f32) -> f32 { via("_erfc", x) }
fn rem(x: f64, y: f64) -> (f64, i64) { let n = (x / y).round_ties_even(); (x - n * y, n as i64) }
extern "sysv64" fn remainderf(x: f32, y: f32) -> f32 { rem(x as f64, y as f64).0 as f32 }
extern "sysv64" fn remquof(x: f32, y: f32, q: *mut i32) -> f32 { let r = rem(x as f64, y as f64); unsafe { *q = (r.1 & 7) as i32 * r.1.signum() as i32 } r.0 as f32 }
extern "sysv64" fn nextafterf(a: f32, b: f32) -> f32 { if a == b || a.is_nan() || b.is_nan() { return if a == b { b } else { f32::NAN } } if b > a { a.next_up() } else { a.next_down() } }
#[repr(C)] struct Zf(f32, f32);
extern "sysv64" fn mulsc(a: f32, b: f32, c: f32, d: f32) -> f64 { unsafe { std::mem::transmute(Zf(a * c - b * d, a * d + b * c)) } }
extern "sysv64" fn rand_r(s: *mut u32) -> i32 { unsafe { *s = (*s).wrapping_mul(1103515245).wrapping_add(12345); (*s >> 1) as i32 } }

// ---- semaphores with a name
struct Sem { name: String, n: Mutex<u32>, c: Condvar }
static SEMS: Mutex<Vec<Arc<Sem>>> = Mutex::new(vec![]);
extern "sysv64" fn sem_open_(r: *const u64, va: &mut crate::c::Va) -> usize { let name = string(unsafe { *r } as S); let f = unsafe { *r.add(1) }; let mut l = SEMS.lock().unwrap(); if let Some(s) = l.iter().find(|s| s.name == name) { return Arc::as_ptr(s) as usize } if f & 0x200 == 0 { fail(2); return usize::MAX } let _ = va.int(); let s = Arc::new(Sem { name, n: Mutex::new(va.int() as u32), c: Condvar::new() }); l.push(s.clone()); Arc::as_ptr(&s) as usize }
crate::open_end!(sem_open, sem_open_, 2);
fn sm<'a>(s: usize) -> &'a Sem { unsafe { &*(s as *const Sem) } }
extern "sysv64" fn sem_post(s: usize) -> i32 { *sm(s).n.lock().unwrap() += 1; sm(s).c.notify_one(); 0 }
extern "sysv64" fn sem_wait(s: usize) -> i32 { let mut n = sm(s).n.lock().unwrap(); while *n == 0 { n = sm(s).c.wait(n).unwrap() } *n -= 1; 0 }
extern "sysv64" fn sem_try(s: usize) -> i32 { let mut n = sm(s).n.lock().unwrap(); if *n == 0 { return fail(35) } *n -= 1; 0 }

// ---- small things
extern "sysv64" fn zero() -> usize { 0 } extern "sysv64" fn one() -> usize { 1 }
extern "sysv64" fn no() -> i32 { 5 } extern "sysv64" fn minus() -> i32 { fail(45); -1 } extern "sysv64" fn none_such() -> i32 { 1102 } extern "sysv64" fn sec_none() -> i32 { -25300 } extern "sysv64" fn os_no() -> i32 { -12900 }
extern "sysv64" fn words_no(_: i32) -> S { c"(os/kern) failure".as_ptr() }
extern "sysv64" fn same(x: u64) -> u64 { x }
extern "sysv64" fn host_now() -> u64 { crate::os::ticks() }
extern "sysv64" fn uuid(o: *mut u8) { let mut b = [0u8; 16]; crate::c::random(&mut b); b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128; unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), o, 16) } }
extern "sysv64" fn vm_make(_: u32, o: *mut usize, n: usize, f: i32) -> i32 { let at = if f & 1 != 0 { 0 } else { unsafe { *o } }; match crate::mem::take(at, n.next_multiple_of(4096), crate::mem::May { read: true, write: true, run: false }) { Some(p) => { unsafe { *o = p } 0 } None => 3 } }
#[repr(C)] #[derive(Clone, Copy)] struct Time { v: i64, k: i32, f: u32, e: i64 }
extern "sysv64" fn cm_make(o: *mut Time, v: i64, k: i32) -> *mut Time { unsafe { *o = Time { v, k, f: 1, e: 0 } } o }
#[unsafe(naked)] unsafe extern "sysv64" fn cm_secs() { extern "sysv64" fn f(t: &Time) -> f64 { if t.k == 0 { 0. } else { t.v as f64 / t.k as f64 } } core::arch::naked_asm!("lea rdi, [rsp+8]", "sub rsp, 8", "call {f}", "add rsp, 8", "ret", f = sym f) }
extern "sysv64" fn cf_prefix(a: Id, b: Id) -> bool { text(a).starts_with(&text(b)) }
extern "sysv64" fn cf_upper(s: Id, _: Id) { let t = text(s).to_uppercase(); own::<Str>(s).0 = t }
extern "sysv64" fn cf_find(a: Id, b: Id, q: Range, o: usize, r: *mut Range) -> bool { let f = msg![Range; a, "rangeOfString:options:range:", b => Id, o => usize, q => Range]; if f.at == isize::MAX as usize { return false } if !r.is_null() { unsafe { *r = f } } true }
extern "sysv64" fn cf_data_copy(_: usize, d: Id) -> Id { put("NSData", raw(d)) }
extern "sysv64" fn wcsncpy(o: *mut i32, s: *const i32, n: usize) -> *mut i32 { let mut end = false; for i in 0..n { let c = if end { 0 } else { unsafe { *s.add(i) } }; if c == 0 { end = true } unsafe { *o.add(i) = c } } o }
extern "sysv64" fn strsignal(n: i32) -> S { match n { 2 => c"Interrupt", 6 => c"Abort trap", 11 => c"Segmentation fault", 15 => c"Terminated", _ => c"Unknown signal" }.as_ptr() }

// ---- images to and from files, as far as the picture itself
extern "sysv64" fn src_url(u: Id, _: Id) -> Id { let p = crate::system::url_file(u); std::fs::read(crate::path::host(&p)).map_or(0, |b| put("NSData", b)) }

pub fn begin() {
    class("NSBackgroundActivityScheduler", "NSObject", &[m!("initWithIdentifier:", |s, i: Id| -> Id { s }), m!("setRepeats:", |s, b: bool| -> () {}), m!("setInterval:", |s, t: f64| -> () {}), m!("setTolerance:", |s, t: f64| -> () {}), m!("setQualityOfService:", |s, n: i64| -> () {}), m!("scheduleWithBlock:", |s, b: Id| -> () {}), m!("invalidate", |s| -> () {})], &[]);
    class("NSHTTPCookieStorage", "NSObject", &[m!("cookies", |s| -> Id { list(vec![]) }), m!("cookiesForURL:", |s, u: Id| -> Id { list(vec![]) }), m!("setCookie:", |s, c: Id| -> () {}), m!("deleteCookie:", |s, c: Id| -> () {}), m!("setCookieAcceptPolicy:", |s, n: u64| -> () {}), m!("cookieAcceptPolicy", |s| -> u64 { 0 }), m!("setCookies:forURL:mainDocumentURL:", |s, l: Id, u: Id, m: Id| -> () {})], &[m!("sharedHTTPCookieStorage", |c| -> Id { the("NSHTTPCookieStorage") })]);
}
pub static NDR: [u8; 8] = [0, 0, 0, 0, 1, 0, 0, 0]; pub static LOOP6: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
pub fn all() -> Vec<T> { vec![table! {
    "_acoshl" => acoshl, "_acosl" => acosl, "_asinhl" => asinhl, "_asinl" => asinl, "_atanhl" => atanhl, "_atanl" => atanl, "_cbrtl" => cbrtl, "_coshl" => coshl, "_sinhl" => sinhl, "_tanhl" => tanhl, "_tanl" => tanl, "_erfl" => erfl, "_erfcl" => erfcl, "_tgammal" => tgammal, "_exp2l" => exp2l, "_expm1l" => expm1l, "_log1pl" => log1pl, "_logbl" => logbl, "_rintl" => rintl, "_nanl" => nanl, "_atan2l" => atan2l, "_fdiml" => fdiml, "_fmaxl" => fmaxl, "_fminl" => fminl, "_hypotl" => hypotl, "_nextafterl" => nextafterl, "_remainderl" => remainderl, "_remquo" => remquo, "_lgammaf_r" => lgammaf_r, "_tgammaf" => tgammaf, "_nearbyintl" => rintl, "_lgammal_r" => lgammal,
    "_roundl" => roundl, "_floorl" => floorl, "_ceill" => ceill, "_sqrtl" => sqrtl, "_expl" => expl, "_logl" => logl, "_log2l" => log2l, "_log10l" => log10l, "_fabsl" => fabsl, "_sinl" => sinl, "_cosl" => cosl, "_truncl" => truncl, "_powl" => powl, "_fmodl" => fmodl, "_ldexpl" => ldexpl, "_frexpl" => frexpl, "_fmal" => fmal, "_llroundl" => llroundl,
    "_frexpf" => frexpf, "_ilogb" => ilogb, "_asinhf" => asinhf, "_erff" => erff, "_erfcf" => erfcf, "_remainderf" => remainderf, "_remquof" => remquof, "_nextafterf" => nextafterf, "___mulsc3" => mulsc, "_rand_r" => rand_r,
    "_sem_open" => sem_open, "_sem_post" => sem_post, "_sem_wait" => sem_wait, "_sem_trywait" => sem_try, "_sem_close" => zero, "_sem_unlink" => zero,
    "_setxattr" => zero, "_sendfile" => minus, "_ttyname_r" => minus, "_os_release" => zero, "_os_retain" => same, "_dispatch_set_finalizer_f" => zero, "_pthread_mutexattr_setpolicy_np" => zero, "_uuid_generate" => uuid, "_vm_allocate" => vm_make, "_wcsncpy" => wcsncpy, "_strsignal" => strsignal, "___srget" => minus, "_semaphore_signal_all" => zero,
    "_thread_get_state" => no, "_thread_info" => no, "_mach_vm_region_recurse" => no, 
    "_AudioGetCurrentHostTime" => host_now, "_AudioConvertHostTimeToNanos" => same, "_AudioConvertNanosToHostTime" => same, "_AudioConverterNew" => no, "_AudioConverterNewSpecific" => no, "_AudioConverterDispose" => zero, "_AudioConverterFillComplexBuffer" => no, "_AudioConverterGetProperty" => no, "_AudioConverterGetPropertyInfo" => no, "_AudioConverterReset" => zero, "_AudioConverterSetProperty" => no, "_AudioDeviceCreateIOProcID" => no, "_AudioDeviceDestroyIOProcID" => zero, "_AudioDeviceStart" => no, "_AudioDeviceStop" => zero, "_AudioFormatGetProperty" => no, "_AudioHardwareUnload" => zero, "_AudioObjectIsPropertySettable" => no,
    "_CMTimeMake" => cm_make, "_CMTimeGetSeconds" => cm_secs, "_CMBlockBufferCreateContiguous" => os_no, "_CMBlockBufferCreateWithMemoryBlock" => os_no, "_CMBlockBufferGetDataPointer" => os_no, "_CMBlockBufferReplaceDataBytes" => os_no, "_CMCopyDictionaryOfAttachments" => zero, "_CMSampleBufferCreate" => os_no, "_CMSampleBufferDataIsReady" => zero, "_CMSampleBufferGetDataBuffer" => zero, "_CMSampleBufferGetFormatDescription" => zero, "_CMSampleBufferGetNumSamples" => zero, "_CMSampleBufferGetSampleAttachmentsArray" => zero, "_CMSampleBufferIsValid" => zero, "_CMVideoFormatDescriptionCreate" => os_no, "_CMVideoFormatDescriptionCreateFromH264ParameterSets" => os_no, "_CMVideoFormatDescriptionCreateFromHEVCParameterSets" => os_no, "_CMVideoFormatDescriptionGetDimensions" => zero, "_CMVideoFormatDescriptionGetH264ParameterSetAtIndex" => os_no, "_CMVideoFormatDescriptionGetHEVCParameterSetAtIndex" => os_no,
    "_VTCompressionSessionCreate" => os_no, "_VTCompressionSessionCompleteFrames" => zero, "_VTCompressionSessionEncodeFrame" => os_no, "_VTCompressionSessionGetPixelBufferPool" => zero, "_VTCompressionSessionInvalidate" => zero, "_VTCompressionSessionPrepareToEncodeFrames" => os_no, "_VTCopyVideoEncoderList" => os_no, "_VTDecompressionSessionCanAcceptFormatDescription" => zero, "_VTDecompressionSessionCreate" => os_no, "_VTDecompressionSessionDecodeFrame" => os_no, "_VTDecompressionSessionFinishDelayedFrames" => zero, "_VTDecompressionSessionInvalidate" => zero, "_VTDecompressionSessionWaitForAsynchronousFrames" => zero, "_VTIsHardwareDecodeSupported" => zero, "_VTSessionCopyProperty" => os_no, "_VTSessionSetProperty" => os_no,
    "_CVBufferRelease" => zero, "_CVBufferRetain" => same, "_CVMetalTextureCacheCreate" => no, "_CVMetalTextureCacheCreateTextureFromImage" => no, "_CVMetalTextureGetTexture" => zero, "_CVPixelBufferCreate" => no, "_CVPixelBufferGetBaseAddress" => zero, "_CVPixelBufferGetBytesPerRow" => zero, "_CVPixelBufferGetBytesPerRowOfPlane" => zero, "_CVPixelBufferGetDataSize" => zero, "_CVPixelBufferGetHeight" => zero, "_CVPixelBufferGetWidth" => zero, "_CVPixelBufferGetIOSurface" => zero, "_CVPixelBufferPoolCreatePixelBuffer" => no, "_CVPixelBufferRelease" => zero, "_CVPixelBufferRetain" => same, "_IOSurfaceGetAllocSize" => zero,
    "_IOHIDDeviceCreate" => zero, "_IOHIDElementGetDevice" => zero, "_IOHIDValueGetElement" => zero, "_IORegistryEntryGetRegistryEntryID" => no, "_FSEventStreamFlushSync" => zero, "_SecItemAdd" => sec_none, "_SecItemCopyMatching" => sec_none, "_SecItemDelete" => sec_none, "_CGEventSourceKeyState" => zero,
    "_CFAllocatorCreate" => zero, "_CFBagGetTypeID" => one, "_CFUUIDGetTypeID" => one, "_CGColorGetTypeID" => one, "_CTFontGetTypeID" => one, "_CTRunGetTypeID" => one, "_CFBundleCopyPrivateFrameworksURL" => zero, "_CFBundleCreate" => zero, "_CFDataCreateCopy" => cf_data_copy, "_CFLocaleGetSystem" => zero, "_CFPreferencesGetAppBooleanValue" => zero, "_CFStringHasPrefix" => cf_prefix, "_CFStringUppercase" => cf_upper, "_CFStringFindWithOptions" => cf_find,
    "_CGImageSourceCreateWithURL" => src_url, "_CGImageSourceGetCount" => one, "_CGImageSourceCopyPropertiesAtIndex" => zero, "_CGImageSourceCreateThumbnailAtIndex" => zero, "_CGImageDestinationCreateWithURL" => zero, "_CGImageDestinationAddImage" => zero, "_CGImageDestinationFinalize" => zero, "_UTTypeConformsTo" => zero, "_UTTypeCreatePreferredIdentifierForTag" => zero
}] }
