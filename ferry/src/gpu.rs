//! What draws for Metal: one thread of its own with the newest OpenGL the driver has. It gets its work in order, as
//! Metal's queues do, and keeps what was asked for until the picture is done.
use crate::objc::Id;
use crate::play::{self, sys};
use crate::shade::{Look, Shader};
use std::collections::{HashMap, VecDeque};
use std::ffi::{CString, c_char, c_void};
use std::sync::{Arc, Condvar, Mutex, OnceLock, atomic::{AtomicUsize, Ordering::*}, mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel}};

pub type P = *const c_void;
macro_rules! gl { ($($n:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => { #[allow(non_snake_case, clippy::missing_safety_doc)] pub mod gl { use super::*; $(pub fn $n($($a: $t),*) $(-> $r)? { static F: AtomicUsize = AtomicUsize::new(0); let mut p = F.load(Relaxed); if p == 0 { p = sys::address(concat!("gl", stringify!($n))); if p == 0 { return unsafe { std::mem::zeroed() } } F.store(p, Relaxed) } let f: unsafe extern "system" fn($($t),*) $(-> $r)? = unsafe { std::mem::transmute(p) }; unsafe { f($($a),*) } })* } } }
gl! {
    GetIntegerv(k: u32, o: *mut i32); GetString(k: u32) -> *const c_char; GetError() -> u32; Enable(k: u32); Disable(k: u32); Finish(); Flush(); ClipControl(a: u32, b: u32); PixelStorei(k: u32, v: i32); MemoryBarrier(k: u32);
    CreateBuffers(n: i32, o: *mut u32); DeleteBuffers(n: i32, o: *const u32); NamedBufferStorage(b: u32, n: isize, p: P, f: u32); MapNamedBufferRange(b: u32, at: isize, n: isize, f: u32) -> *mut u8; NamedBufferSubData(b: u32, at: isize, n: isize, p: P); CopyNamedBufferSubData(a: u32, b: u32, x: isize, y: isize, n: isize); ClearNamedBufferSubData(b: u32, i: u32, at: isize, n: isize, f: u32, t: u32, p: P); BindBuffer(t: u32, b: u32); BindBufferRange(t: u32, i: u32, b: u32, at: isize, n: isize);
    CreateTextures(t: u32, n: i32, o: *mut u32); GenTextures(n: i32, o: *mut u32); DeleteTextures(n: i32, o: *const u32); TextureStorage1D(x: u32, l: i32, f: u32, w: i32); TextureStorage2D(x: u32, l: i32, f: u32, w: i32, h: i32); TextureStorage3D(x: u32, l: i32, f: u32, w: i32, h: i32, d: i32); TextureStorage2DMultisample(x: u32, n: i32, f: u32, w: i32, h: i32, k: u8); TextureView(x: u32, t: u32, o: u32, f: u32, l: u32, nl: u32, s: u32, ns: u32); TextureBuffer(x: u32, f: u32, b: u32); TextureParameteri(x: u32, k: u32, v: i32); TextureParameteriv(x: u32, k: u32, v: *const i32); GenerateTextureMipmap(x: u32);
    TextureSubImage1D(x: u32, l: i32, a: i32, w: i32, f: u32, t: u32, p: P); TextureSubImage2D(x: u32, l: i32, a: i32, b: i32, w: i32, h: i32, f: u32, t: u32, p: P); TextureSubImage3D(x: u32, l: i32, a: i32, b: i32, c: i32, w: i32, h: i32, d: i32, f: u32, t: u32, p: P); CompressedTextureSubImage2D(x: u32, l: i32, a: i32, b: i32, w: i32, h: i32, f: u32, n: i32, p: P); CompressedTextureSubImage3D(x: u32, l: i32, a: i32, b: i32, c: i32, w: i32, h: i32, d: i32, f: u32, n: i32, p: P); GetTextureSubImage(x: u32, l: i32, a: i32, b: i32, c: i32, w: i32, h: i32, d: i32, f: u32, t: u32, n: i32, p: *mut c_void); CopyImageSubData(a: u32, t: u32, l: i32, x: i32, y: i32, z: i32, b: u32, u: u32, m: i32, i: i32, j: i32, k: i32, w: i32, h: i32, d: i32);
    BindTextureUnit(u: u32, x: u32); BindSampler(u: u32, s: u32); BindImageTexture(u: u32, x: u32, l: i32, all: u8, k: i32, a: u32, f: u32); CreateSamplers(n: i32, o: *mut u32); DeleteSamplers(n: i32, o: *const u32); SamplerParameteri(s: u32, k: u32, v: i32); SamplerParameterf(s: u32, k: u32, v: f32); SamplerParameterfv(s: u32, k: u32, v: *const f32);
    CreateShader(k: u32) -> u32; ShaderSource(s: u32, n: i32, p: *const *const c_char, l: *const i32); CompileShader(s: u32); GetShaderiv(s: u32, k: u32, o: *mut i32); GetShaderInfoLog(s: u32, n: i32, l: *mut i32, o: *mut u8); DeleteShader(s: u32); CreateProgram() -> u32; AttachShader(p: u32, s: u32); LinkProgram(p: u32); GetProgramiv(p: u32, k: u32, o: *mut i32); GetProgramInfoLog(p: u32, n: i32, l: *mut i32, o: *mut u8); DeleteProgram(p: u32); UseProgram(p: u32); GetUniformLocation(p: u32, n: *const c_char) -> i32; ProgramUniform1i(p: u32, l: i32, v: i32); ProgramUniform1ui(p: u32, l: i32, v: u32); GetProgramResourceIndex(p: u32, k: u32, n: *const c_char) -> u32; ShaderStorageBlockBinding(p: u32, i: u32, b: u32);
    CreateVertexArrays(n: i32, o: *mut u32); DeleteVertexArrays(n: i32, o: *const u32); BindVertexArray(v: u32); EnableVertexArrayAttrib(v: u32, i: u32); VertexArrayAttribFormat(v: u32, i: u32, n: i32, t: u32, norm: u8, at: u32); VertexArrayAttribIFormat(v: u32, i: u32, n: i32, t: u32, at: u32); VertexArrayAttribBinding(v: u32, i: u32, b: u32); VertexArrayBindingDivisor(v: u32, b: u32, d: u32); VertexArrayVertexBuffer(v: u32, b: u32, buf: u32, at: isize, s: i32); VertexArrayElementBuffer(v: u32, b: u32);
    CreateFramebuffers(n: i32, o: *mut u32); DeleteFramebuffers(n: i32, o: *const u32); BindFramebuffer(t: u32, f: u32); NamedFramebufferTexture(f: u32, a: u32, x: u32, l: i32); NamedFramebufferTextureLayer(f: u32, a: u32, x: u32, l: i32, s: i32); NamedFramebufferDrawBuffers(f: u32, n: i32, p: *const u32); NamedFramebufferReadBuffer(f: u32, k: u32); NamedFramebufferParameteri(f: u32, k: u32, v: i32); CheckNamedFramebufferStatus(f: u32, t: u32) -> u32; ClearNamedFramebufferfv(f: u32, k: u32, i: i32, v: *const f32); ClearNamedFramebufferiv(f: u32, k: u32, i: i32, v: *const i32); ClearNamedFramebufferuiv(f: u32, k: u32, i: i32, v: *const u32); ClearNamedFramebufferfi(f: u32, k: u32, i: i32, d: f32, s: i32); BlitNamedFramebuffer(a: u32, b: u32, x0: i32, y0: i32, x1: i32, y1: i32, u0: i32, v0: i32, u1: i32, v1: i32, m: u32, f: u32); ReadPixels(x: i32, y: i32, w: i32, h: i32, f: u32, t: u32, p: *mut c_void);
    ViewportIndexedf(i: u32, x: f32, y: f32, w: f32, h: f32); DepthRangef(a: f32, b: f32); Scissor(x: i32, y: i32, w: i32, h: i32); CullFace(k: u32); FrontFace(k: u32); PolygonMode(f: u32, k: u32); PolygonOffsetClamp(a: f32, b: f32, c: f32); PolygonOffset(a: f32, b: f32); DepthFunc(k: u32); DepthMask(k: u8); StencilFuncSeparate(f: u32, k: u32, r: i32, m: u32); StencilOpSeparate(f: u32, a: u32, b: u32, c: u32); StencilMaskSeparate(f: u32, m: u32); BlendColor(r: f32, g: f32, b: f32, a: f32); Enablei(k: u32, i: u32); Disablei(k: u32, i: u32); BlendFuncSeparatei(i: u32, a: u32, b: u32, c: u32, d: u32); BlendEquationSeparatei(i: u32, a: u32, b: u32); ColorMaski(i: u32, r: u8, g: u8, b: u8, a: u8);
    DrawArraysInstancedBaseInstance(k: u32, at: i32, n: i32, i: i32, b: u32); DrawElementsInstancedBaseVertexBaseInstance(k: u32, n: i32, t: u32, at: P, i: i32, v: i32, b: u32); DrawArraysIndirect(k: u32, at: P); DrawElementsIndirect(k: u32, t: u32, at: P); DispatchCompute(x: u32, y: u32, z: u32); DispatchComputeIndirect(at: isize);
    FenceSync(k: u32, f: u32) -> usize; ClientWaitSync(s: usize, f: u32, t: u64) -> u32; DeleteSync(s: usize); DebugMessageCallback(f: usize, p: P);
}

// ---- kinds of pictures
/// What a picture is made of: how OpenGL calls it, how its points come in, how large one (or one block of 4 by 4) is.
#[derive(Clone, Copy, Debug)] pub struct Fm { pub int: u32, pub fmt: u32, pub ty: u32, pub size: u32, pub block: u32, /** 0 numbers, 1 whole, 2 whole with a sign, 3 depth, 4 depth and stencil, 5 stencil */ pub kind: u8 }
pub fn format(f: u64) -> Option<Fm> {
    const R: u32 = 0x1903; const RG: u32 = 0x8227; const RGBA: u32 = 0x1908; const RI: u32 = 0x8d94; const RGI: u32 = 0x8228; const RGBAI: u32 = 0x8d99;
    const UB: u32 = 0x1401; const B: u32 = 0x1400; const US: u32 = 0x1403; const SH: u32 = 0x1402; const UI: u32 = 0x1405; const I: u32 = 0x1404; const F: u32 = 0x1406; const H: u32 = 0x140b;
    let (int, fmt, ty, size, kind) = match f {
        1 | 10 | 11 => (0x8229, R, UB, 1, 0), 12 => (0x8f94, R, B, 1, 0), 13 => (0x8232, RI, UB, 1, 1), 14 => (0x8231, RI, B, 1, 2), 20 => (0x822a, R, US, 2, 0), 22 => (0x8f98, R, SH, 2, 0), 23 => (0x8234, RI, US, 2, 1), 24 => (0x8233, RI, SH, 2, 2), 25 => (0x822d, R, H, 2, 0),
        30 | 31 => (0x822b, RG, UB, 2, 0), 32 => (0x8f95, RG, B, 2, 0), 33 => (0x8238, RGI, UB, 2, 1), 34 => (0x8237, RGI, B, 2, 2), 40 => (0x8d62, 0x1907, 0x8363, 2, 0), 53 => (0x8236, RI, UI, 4, 1), 54 => (0x8235, RI, I, 4, 2), 55 => (0x822e, R, F, 4, 0),
        60 => (0x822c, RG, US, 4, 0), 62 => (0x8f99, RG, SH, 4, 0), 63 => (0x823a, RGI, US, 4, 1), 64 => (0x8239, RGI, SH, 4, 2), 65 => (0x822f, RG, H, 4, 0), 70 => (0x8058, RGBA, UB, 4, 0), 71 => (0x8c43, RGBA, UB, 4, 0), 72 => (0x8f97, RGBA, B, 4, 0), 73 => (0x8d7c, RGBAI, UB, 4, 1), 74 => (0x8d8e, RGBAI, B, 4, 2), 80 => (0x8058, 0x80e1, UB, 4, 0), 81 => (0x8c43, 0x80e1, UB, 4, 0),
        90 => (0x8059, RGBA, 0x8368, 4, 0), 91 => (0x906f, RGBAI, 0x8368, 4, 1), 94 => (0x8059, 0x80e1, 0x8368, 4, 0), 92 => (0x8c3a, 0x1907, 0x8c3b, 4, 0), 93 => (0x8c3d, 0x1907, 0x8c3e, 4, 0), 103 => (0x823c, RGI, UI, 8, 1), 104 => (0x823b, RGI, I, 8, 2), 105 => (0x8230, RG, F, 8, 0),
        110 => (0x805b, RGBA, US, 8, 0), 112 => (0x8f9b, RGBA, SH, 8, 0), 113 => (0x8d76, RGBAI, US, 8, 1), 114 => (0x8d88, RGBAI, SH, 8, 2), 115 => (0x881a, RGBA, H, 8, 0), 123 => (0x8d70, RGBAI, UI, 16, 1), 124 => (0x8d82, RGBAI, I, 16, 2), 125 => (0x8814, RGBA, F, 16, 0),
        250 => (0x81a5, 0x1902, US, 2, 3), 252 => (0x8cac, 0x1902, F, 4, 3), 253 | 261 | 262 => (0x8d48, 0x1901, UB, 1, 5), 255 => (0x88f0, 0x84f9, 0x84fa, 4, 4), 260 => (0x8cad, 0x84f9, 0x8dad, 8, 4),
        130..=153 => { let (g, n) = match f { 130 => (0x83f1, 8), 131 => (0x8c4d, 8), 132 => (0x83f2, 16), 133 => (0x8c4e, 16), 134 => (0x83f3, 16), 135 => (0x8c4f, 16), 140 => (0x8dbb, 8), 141 => (0x8dbc, 8), 142 => (0x8dbd, 16), 143 => (0x8dbe, 16), 150 => (0x8e8e, 16), 151 => (0x8e8f, 16), 152 => (0x8e8c, 16), 153 => (0x8e8d, 16), _ => return None }; return Some(Fm { int: g, fmt: g, ty: 0, size: n, block: 4, kind: 0 }) }
        _ => return None,
    };
    Some(Fm { int, fmt, ty, size, block: 1, kind })
}
pub fn target(kind: u64) -> u32 { match kind { 0 => 0x0de0, 1 => 0x8c18, 2 => 0x0de1, 3 => 0x8c1a, 4 => 0x9100, 5 => 0x8513, 6 => 0x9009, 7 => 0x806f, 8 => 0x9102, _ => 0x8c2a } }

// ---- the thread
pub type Work = Box<dyn FnOnce(&mut Gpu) + Send>;
/// Where a pass draws, so that it needn't be put together again each time.
pub type Spot = (Vec<(u32, i32, i32)>, (u32, i32, i32), (u32, i32, i32), (i32, i32));
#[derive(Default)] pub struct Gpu { h: usize, now: usize, pub spots: HashMap<Spot, u32>, pub ring: Ring, pub waits: VecDeque<(usize, Arc<Done>)>, pub looks: HashMap<u64, u32>, pub st: crate::mtl::State, pub bare: u32 }
/// Whether what was sent off is finished, and who wants to know.
#[derive(Default)] pub struct Done { pub at: Mutex<(u8, Vec<Id>)>, pub bell: Condvar, pub me: AtomicUsize, pub keep: Mutex<Vec<Id>> }
static LINE: OnceLock<Option<SyncSender<Work>>> = OnceLock::new();
fn line() -> Option<&'static SyncSender<Work>> {
    LINE.get_or_init(|| {
        if !cfg!(windows) { return None } let h = play::newest(); if h == 0 { return None }
        let (s, r) = sync_channel::<Work>(4096);
        crate::sync::start(8 << 20, Box::new(move || go(h, r)), false); Some(s)
    }).as_ref()
}
/// Whether there is a driver that can do it.
pub fn there() -> bool { line().is_some() }
pub fn send(w: impl FnOnce(&mut Gpu) + Send + 'static) { if let Some(l) = line() { let _ = l.send(Box::new(w)); } }
pub fn ask<T: Send + 'static>(w: impl FnOnce(&mut Gpu) -> T + Send + 'static) -> Option<T> { let (s, r) = sync_channel(1); send(move |g| { let _ = s.send(w(g)); }); r.recv().ok() }
fn loud() -> bool { static L: OnceLock<bool> = OnceLock::new(); *L.get_or_init(|| std::env::var_os("FERRY_GPU").is_some()) }
extern "system" fn told(_: u32, t: u32, _: u32, k: u32, n: i32, m: *const u8, _: P) { if t == 0x824c || k == 0x9146 || k == 0x9147 { eprintln!("gpu: {}", String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(m, n.max(0) as usize) })) } }
fn go(h: usize, r: Receiver<Work>) {
    let mut g = Gpu { h, now: h, ..Default::default() }; sys::current(h);
    if loud() { eprintln!("gpu: {}", unsafe { std::ffi::CStr::from_ptr(gl::GetString(0x1f02)) }.to_string_lossy()); gl::Enable(0x92e0); gl::Enable(0x8242); gl::DebugMessageCallback(told as *const () as usize, std::ptr::null()); }
    gl::ClipControl(0x8ca2, 0x935f); gl::Enable(0x8db9); gl::Enable(0x8d69); gl::Enable(0x8642); gl::Enable(0x884f); gl::PixelStorei(0x0cf5, 1); gl::PixelStorei(0x0d05, 1); gl::CreateVertexArrays(1, &mut g.bare); g.ring.begin();
    loop {
        let w = if g.waits.is_empty() { r.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { r.recv_timeout(std::time::Duration::from_micros(400)) };
        match w { Ok(w) => w(&mut g), Err(RecvTimeoutError::Timeout) => {} Err(_) => return }
        g.finished(0);
    }
}
impl Gpu {
    /// Tells those who wait for what is done by now.
    pub fn finished(&mut self, wait: u64) { while let Some((s, _)) = self.waits.front() { let r = gl::ClientWaitSync(*s, if wait > 0 { 1 } else { 0 }, wait); if r == 0x911b { return } let (s, d) = self.waits.pop_front().unwrap(); gl::DeleteSync(s); crate::mtl::ended(d); } }
    pub fn window(&mut self, h: usize) { let h = if h == 0 { self.h } else { h }; if h != self.now { self.now = h; sys::current(h) } }
    /// Takes a picture out of everything that was put together with it.
    pub fn forget(&mut self, x: u32) { let l: Vec<Spot> = self.spots.keys().filter(|k| k.0.iter().any(|c| c.0 == x) || k.1.0 == x || k.2.0 == x).cloned().collect(); for k in l { if let Some(f) = self.spots.remove(&k) { gl::DeleteFramebuffers(1, &f) } } }
    pub fn spot(&mut self, k: Spot) -> u32 {
        if let Some(f) = self.spots.get(&k) { return *f } let mut f = 0; gl::CreateFramebuffers(1, &mut f);
        let put = |a: u32, (x, l, s): (u32, i32, i32)| if x != 0 { if s < 0 { gl::NamedFramebufferTexture(f, a, x, l) } else { gl::NamedFramebufferTextureLayer(f, a, x, l, s) } };
        for (i, c) in k.0.iter().enumerate() { put(0x8ce0 + i as u32, *c) } if k.1.0 == k.2.0 && k.1.0 != 0 { put(0x821a, k.1) } else { put(0x8d00, k.1); put(0x8d20, k.2) }
        let l: Vec<u32> = k.0.iter().enumerate().map(|(i, c)| if c.0 == 0 { 0 } else { 0x8ce0 + i as u32 }).collect(); gl::NamedFramebufferDrawBuffers(f, l.len() as i32, l.as_ptr()); if l.is_empty() { gl::NamedFramebufferReadBuffer(f, 0) }
        if k.0.iter().all(|c| c.0 == 0) && k.1.0 == 0 && k.2.0 == 0 { gl::NamedFramebufferParameteri(f, 0x9310, k.3.0); gl::NamedFramebufferParameteri(f, 0x9311, k.3.1) }
        if loud() { let s = gl::CheckNamedFramebufferStatus(f, 0x8d40); if s != 0x8cd5 { eprintln!("gpu: a pass can't be drawn into: {s:x} {k:?}") } }
        self.spots.insert(k, f); f
    }
    /// Shows a picture in a window. Its first line is the top one, and a window's is the lowest.
    pub fn show(&mut self, h: usize, x: u32, size: (i32, i32), every: bool) {
        let f = self.spot((vec![(x, 0, -1)], (0, 0, 0), (0, 0, 0), size)); self.window(h); let (w, t) = sys::room(h);
        if w > 0 && t > 0 { gl::Disable(0x0c11); gl::Disable(0x8db9); gl::BlitNamedFramebuffer(f, 0, 0, 0, size.0, size.1, 0, t, w, 0, 0x4000, if (w, t) == size { 0x2600 } else { 0x2601 }); gl::Enable(0x8db9); sys::every(every as i32); sys::swap(h) }
        self.window(0)
    }
}
/// A large piece of memory both sides see, for the small things that come with each picture.
#[derive(Default)] pub struct Ring { pub b: u32, p: usize, at: usize, marks: [usize; PARTS] }
const PARTS: usize = 8; const PART: usize = 4 << 20;
impl Ring {
    fn begin(&mut self) { gl::CreateBuffers(1, &mut self.b); let n = (PARTS * PART) as isize; gl::NamedBufferStorage(self.b, n, std::ptr::null(), 0xc2); self.p = gl::MapNamedBufferRange(self.b, 0, n, 0xc2) as usize }
    /// Where these bytes are now. They stay until the ring comes round, and then the driver is waited for.
    pub fn put(&mut self, d: &[u8]) -> (u32, u64) {
        let n = d.len().next_multiple_of(256).min(PART); let (was, mut at) = (self.at / PART, self.at); if at / PART != (at + n - 1) / PART { at = at.next_multiple_of(PART) } if at + n > PARTS * PART { at = 0 }
        let now = at / PART; if now != was { if self.marks[was] != 0 { gl::DeleteSync(self.marks[was]) } self.marks[was] = gl::FenceSync(0x9117, 0); if self.marks[now] != 0 { gl::ClientWaitSync(self.marks[now], 1, 2_000_000_000); gl::DeleteSync(self.marks[now]); self.marks[now] = 0 } }
        if self.p != 0 { unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), (self.p + at) as *mut u8, d.len().min(PART)) } } self.at = (at + n) % (PARTS * PART); (self.b, at as u64)
    }
}

// ---- shaders for the driver
/// A shader that is ready: which of the app's places go where.
#[derive(Default, Clone, Debug)] pub struct Prog { pub id: u32, pub bufs: Vec<(bool, u32, u32, i32)>, pub texs: Vec<(bool, u32, u32, Look, bool)> }
fn compile(kind: u32, text: &str) -> Result<u32, String> { let s = gl::CreateShader(kind); let t = CString::new(text).map_err(|e| e.to_string())?; gl::ShaderSource(s, 1, &t.as_ptr(), std::ptr::null()); gl::CompileShader(s); let mut ok = 0; gl::GetShaderiv(s, 0x8b81, &mut ok); if ok != 0 { return Ok(s) } let mut b = vec![0u8; 4096]; let mut n = 0; gl::GetShaderInfoLog(s, 4096, &mut n, b.as_mut_ptr()); gl::DeleteShader(s); b.truncate(n.max(0) as usize); let w = String::from_utf8_lossy(&b).into_owned(); if loud() { eprintln!("gpu: {w}\n{text}") } Err(w) }
/// Ties a pair of shaders together. The first of two is the one for corners.
pub fn link(list: &[(u32, &Shader)], group: [u32; 3]) -> Result<Prog, String> {
    let id = gl::CreateProgram(); let mut made = vec![]; let gives: Vec<&String> = list.first().map(|l| l.1.gives.iter().collect()).unwrap_or_default();
    for (i, (kind, s)) in list.iter().enumerate() {
        let mut text = s.text.replace(crate::shade::GROUP, &format!("local_size_x={},local_size_y={},local_size_z={}", group[0].max(1), group[1].max(1), group[2].max(1)));
        // what the second one expects and the first doesn't say is nothing
        if i == 0 && list.len() > 1 { let miss: Vec<&(String, String)> = list[1].1.takes.iter().filter(|t| !gives.contains(&&t.1)).collect(); if !miss.is_empty() { let d: String = miss.iter().map(|(t, n)| format!("{}out {t} {n};\n", if t.starts_with('u') { "flat " } else { "" })).collect(); let z: String = miss.iter().map(|(t, n)| format!("{n}={t}(0);\n")).collect(); text = text.replacen("void main(){\n", &format!("{d}void main(){{\n{z}"), 1) } }
        let c = compile(*kind, &text)?; gl::AttachShader(id, c); made.push(c)
    }
    gl::LinkProgram(id); for s in made { gl::DeleteShader(s) } let mut ok = 0; gl::GetProgramiv(id, 0x8b82, &mut ok);
    if ok == 0 { let mut b = vec![0u8; 4096]; let mut n = 0; gl::GetProgramInfoLog(id, 4096, &mut n, b.as_mut_ptr()); b.truncate(n.max(0) as usize); let w = String::from_utf8_lossy(&b).into_owned(); if loud() { eprintln!("gpu: {w}"); for l in list { eprintln!("{}", l.1.text) } } gl::DeleteProgram(id); return Err(w) }
    let mut p = Prog { id, ..Default::default() }; let at = |n: &str| gl::GetUniformLocation(id, CString::new(n).unwrap().as_ptr()); let (mut unit, mut image) = (0, 0);
    for (i, (_, s)) in list.iter().enumerate() { let second = i == 1;
        for b in &s.bufs { let n = CString::new(b.name.as_str()).unwrap(); let k = gl::GetProgramResourceIndex(id, 0x92e6, n.as_ptr()); if k == u32::MAX { continue } let bind = p.bufs.len() as u32; gl::ShaderStorageBlockBinding(id, k, bind); p.bufs.push((second, b.slot, bind, at(&b.name.replacen('B', "a", 1)))) }
        for t in &s.texs { let l = at(&t.name); if l < 0 { continue } let u = if t.image { &mut image } else { &mut unit }; gl::ProgramUniform1i(id, l, *u as i32); p.texs.push((second, t.slot, *u, t.look, t.image)); *u += 1 } }
    Ok(p)
}
