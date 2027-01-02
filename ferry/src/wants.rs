//! Functions that newer programs ask for, a few from each corner of the system.
use crate::{appkit, base::*, c::T, gfx, geo::*, objc::*, table};
#[repr(C)] #[derive(Clone, Copy)] struct Space([f64; 16]);
fn times(a: Space, b: Space) -> Space { let mut o = [0.; 16]; for r in 0..4 { for c in 0..4 { o[r * 4 + c] = (0..4).map(|k| a.0[r * 4 + k] * b.0[k * 4 + c]).sum() } } Space(o) }
fn one() -> Space { let mut o = [0.; 16]; for i in 0..4 { o[i * 5] = 1. } Space(o) }
fn rot(a: f64, x: f64, y: f64, z: f64) -> Space { let l = (x * x + y * y + z * z).sqrt(); if l == 0. { return one() } let (x, y, z, s, c) = (x / l, y / l, z / l, a.sin(), a.cos()); let t = 1. - c; Space([t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0., t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0., t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0., 0., 0., 0., 1.]) }
fn mov(x: f64, y: f64, z: f64) -> Space { let mut o = one(); (o.0[12], o.0[13], o.0[14]) = (x, y, z); o }
fn big(x: f64, y: f64, z: f64) -> Space { let mut o = one(); (o.0[0], o.0[5], o.0[10]) = (x, y, z); o }
extern "sysv64" fn t_rot(t: Space, a: f64, x: f64, y: f64, z: f64) -> Space { times(rot(a, x, y, z), t) } extern "sysv64" fn t_mov(t: Space, x: f64, y: f64, z: f64) -> Space { times(mov(x, y, z), t) } extern "sysv64" fn t_big(t: Space, x: f64, y: f64, z: f64) -> Space { times(big(x, y, z), t) }
extern "sysv64" fn m_rot(a: f64, x: f64, y: f64, z: f64) -> Space { rot(a, x, y, z) } extern "sysv64" fn m_mov(x: f64, y: f64, z: f64) -> Space { mov(x, y, z) } extern "sysv64" fn m_big(x: f64, y: f64, z: f64) -> Space { big(x, y, z) }
extern "sysv64" fn t_both(a: Space, b: Space) -> Space { times(a, b) } extern "sysv64" fn t_same(a: Space, b: Space) -> bool { a.0 == b.0 } extern "sysv64" fn t_plain(a: Space) -> bool { a.0 == one().0 }
extern "sysv64" fn t_flat(a: Turn) -> Space { let mut o = one(); (o.0[0], o.0[1], o.0[4], o.0[5], o.0[12], o.0[13]) = (a.0, a.1, a.2, a.3, a.4, a.5); o } extern "sysv64" fn t_to_flat(a: Space) -> Turn { let m = a.0; Turn(m[0], m[1], m[4], m[5], m[12], m[13]) } extern "sysv64" fn t_is_flat(a: Space) -> bool { let m = a.0; [2, 3, 6, 7, 8, 9, 11, 14].iter().all(|i| m[*i] == 0.) && m[10] == 1. && m[15] == 1. }
/// Work of Swift's own kind (`async`) that goes into a queue. It says itself how it is run.
extern "sysv64" fn swift_job(q: Id, job: usize, _qos: u32) { crate::run::push_plain(q, job, run_job as *const () as usize) }
extern "sysv64" fn run_job(job: usize) { unsafe { let kind = *(job as *const usize); let f = *((kind + 48) as *const usize); let f: extern "sysv64" fn(usize, usize, u32) = std::mem::transmute(f); f(job, 0, 0) } }
static ENC: [u32; 12] = [0x0600, 0x0201, 0x0500, 0, 0x0100, 0x0A01, 0x0628, 0x0631, 0x0920, 0x0940, 0x0A03, !0];
extern "sysv64" fn encodings() -> usize { ENC.as_ptr() as usize } extern "sysv64" fn mac_enc(_: u32) -> u32 { 0 }
extern "sysv64" fn stroke_color(c: usize, k: *const f64) { if k.is_null() { return } let s = unsafe { [*k, *k.add(1), *k.add(2), *k.add(3)] }; gfx::cx(c).s.line = s }
extern "sysv64" fn frame_op(q: Rect, w: f64, _: u64) { let c = appkit::inner::now_cx(); let f = c.s.fill; c.stroke_steps(&gfx::rect_steps(q.inset(w / 2., w / 2.)), f, w) } extern "sysv64" fn frame_w(q: Rect, w: f64) { frame_op(q, w, 0) }
extern "sysv64" fn proto_name(p: usize) -> Id { if p == 0 { 0 } else { ns(crate::c::string(unsafe { *((p + 8) as *const usize) } as crate::c::S)) } }
extern "sysv64" fn nothing() {} extern "sysv64" fn zero() -> usize { 0 } extern "sysv64" fn minus() -> i64 { -1 }
pub static PLAIN: [[f32; 4]; 4] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
/// `DispatchWorkItem(flags:block:)`: Swift hands the object itself over in a place of its own (r13).
#[unsafe(naked)] unsafe extern "sysv64" fn work_item(_flags: usize, _b: Id) -> Id { core::arch::naked_asm!("push rbx", "mov rbx, r13", "mov rdi, rsi", "call {f}", "mov [rbx+16], rax", "mov rax, rbx", "pop rbx", "ret", f = sym kept_block) }
extern "sysv64" fn kept_block(b: Id) -> Id { retain(b) }
pub fn all() -> Vec<T> { vec![table! {
    "_CATransform3DRotate" => t_rot, "_CATransform3DTranslate" => t_mov, "_CATransform3DScale" => t_big, "_CATransform3DMakeRotation" => m_rot, "_CATransform3DMakeTranslation" => m_mov, "_CATransform3DMakeScale" => m_big, "_CATransform3DConcat" => t_both, "_CATransform3DEqualToTransform" => t_same, "_CATransform3DIsIdentity" => t_plain, "_CATransform3DMakeAffineTransform" => t_flat, "_CATransform3DGetAffineTransform" => t_to_flat, "_CATransform3DIsAffine" => t_is_flat,
    "_$s8Dispatch0A8WorkItemC5flags5blockAcA0abC5FlagsV_yyXBtcfc" => work_item, "_dispatch_async_swift_job" => swift_job, "_CFStringGetListOfAvailableEncodings" => encodings, "_CFStringGetMostCompatibleMacStringEncoding" => mac_enc, "_CGContextSetStrokeColor" => stroke_color, "_NSFrameRectWithWidthUsingOperation" => frame_op, "_NSFrameRectWithWidth" => frame_w, "_NSStringFromProtocol" => proto_name,
    "__objc_rootAutorelease" => autorelease, "_os_unfair_lock_assert_owner" => nothing, "_os_unfair_lock_assert_not_owner" => nothing, "_CFPreferencesRemoveSuitePreferencesFromApp" => nothing, "_gzdirect" => zero, "_gzoffset" => minus, "_getsectbynamefromheader" => zero, "_NXGetLocalArchInfo" => zero, "_pthread_from_mach_thread_np" => zero,
}] }
