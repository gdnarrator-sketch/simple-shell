//! Draws a moving wallpaper on the graphics card, in a window of its own beneath the desktop.
//! It has its own thread, stops whenever nobody could see it, and then gives its memory back.
use super::shellio::hs;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// One of our own scenes, or a video.
#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Scene(usize),
    Film(std::path::PathBuf),
}
/// What a name in the settings stands for.
pub fn what(name: &str) -> Option<What> {
    crate::live::index(name).map(What::Scene).or_else(|| crate::film::file(name).map(What::Film))
}
#[derive(Clone, PartialEq, Default)]
pub struct Want {
    pub scene: Option<What>,
    pub fps: u32,
    pub still: bool,
    /// In front of everything, as a screen saver
    pub top: bool,
}
static WANT: Mutex<Want> = Mutex::new(Want { scene: None, fps: 30, still: false, top: false });
static NEWS: Condvar = Condvar::new();
static BORN: std::sync::Once = std::sync::Once::new();
static WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static TOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tells the painter what to show. Cheap to call often.
pub fn want(w: Want) {
    let any = w.scene.is_some();
    let top = w.top;
    if TOP.swap(top, std::sync::atomic::Ordering::Relaxed) && !top { sink() }
    {
        let mut g = WANT.lock().unwrap();
        if *g == w {
            return;
        }
        *g = w;
    }
    NEWS.notify_all();
    if any {
        BORN.call_once(|| {
            std::thread::spawn(run);
        })
    }
}
pub fn failed() -> bool {
    FAILED.load(std::sync::atomic::Ordering::Relaxed)
}
/// The desktop just moved to the bottom: go below it again.
pub fn sink() {
    let h = WINDOW.load(std::sync::atomic::Ordering::Relaxed);
    if h != 0 && !TOP.load(std::sync::atomic::Ordering::Relaxed) {
        unsafe {
            let _ = SetWindowPos(HWND(h as *mut _), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_CLOSE => LRESULT(0),
            WM_WINDOWPOSCHANGING => {
                let p = &mut *(l.0 as *mut WINDOWPOS);
                if !TOP.load(std::sync::atomic::Ordering::Relaxed) {
                    p.hwndInsertAfter = HWND_BOTTOM;
                    p.flags &= !SWP_NOZORDER
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}
struct Stage {
    h: HWND,
    ctx: ID3D11DeviceContext,
    chain: IDXGISwapChain1,
    view: Option<ID3D11RenderTargetView>,
    buf: ID3D11Buffer,
    size: (u32, u32),
    what: What,
    film: Option<super::film::Film>,
    // kept alive for as long as they are bound
    _keep: (ID3D11Device, ID3D11VertexShader, ID3D11PixelShader),
}
impl Drop for Stage {
    fn drop(&mut self) {
        WINDOW.store(0, std::sync::atomic::Ordering::Relaxed);
        self.view = None;
        self.film = None;
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
            let _ = DestroyWindow(self.h);
        }
    }
}
fn compile(entry: PCSTR, kind: PCSTR) -> Result<ID3DBlob> {
    let (mut code, mut log) = (None, None);
    let src = crate::live::HLSL;
    unsafe {
        let r = D3DCompile(src.as_ptr() as *const _, src.len(), None, None, None, entry, kind, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut log));
        if let (Err(_), Some(l)) = (&r, &log) {
            let l: &ID3DBlob = l;
            eprintln!("{}", String::from_utf8_lossy(std::slice::from_raw_parts(l.GetBufferPointer() as *const u8, l.GetBufferSize())));
        }
        r?;
    }
    code.ok_or_else(Error::empty)
}
impl Stage {
    fn new(what: &What) -> Result<Stage> {
        let entry = crate::live::entry(if let What::Scene(n) = what { *n } else { 0 });
        let film = matches!(what, What::Film(_));
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: w!("SimpleShell.live"), ..Default::default() });
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let kind = if std::env::var("SS_GPU").as_deref() == Ok("warp") { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE };
            let (mut dev, mut ctx) = (None, None);
            let how = if film { D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT } else { D3D11_CREATE_DEVICE_SINGLETHREADED };
            D3D11CreateDevice(None, kind, HMODULE::default(), how, Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.ok_or_else(Error::empty)?, ctx.ok_or_else(Error::empty)?);
            let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
            let (mut vs, mut ps, mut buf) = (None, None, None);
            dev.CreateVertexShader(bytes(&compile(s!("vs"), s!("vs_4_0"))?), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&compile(PCSTR(entry.as_ptr()), s!("ps_4_0"))?), None, Some(&mut ps))?;
            let d = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&d, None, Some(&mut buf))?;
            // a wallpaper gives way to everything else on the card
            let _ = dev.cast::<IDXGIDevice>().and_then(|d| d.SetGPUThreadPriority(-3));
            let win = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("SimpleShell.live"), &hs("Live wallpaper"), WS_POPUP, 0, 0, w, h, None, None, Some(inst), None)?;
            let f: IDXGIFactory2 = dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            // three quarters of the pixels in each direction, stretched: these scenes are soft
            let (bw, bh) = if w * h > 2_500_000 && !film { (w * 3 / 4, h * 3 / 4) } else { (w, h) };
            let mut sd = DXGI_SWAP_CHAIN_DESC1 { Width: bw as u32, Height: bh as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
            let chain = match f.CreateSwapChainForHwnd(&dev, win, &sd, None, None) {
                Ok(c) => c,
                Err(_) => {
                    // older systems only know the classic way
                    sd.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;
                    sd.BufferCount = 1;
                    f.CreateSwapChainForHwnd(&dev, win, &sd, None, None)?
                }
            };
            let _ = f.MakeWindowAssociation(win, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
            let mut s = Stage { h: win, ctx, chain, view: None, buf: buf.ok_or_else(Error::empty)?, size: (bw as u32, bh as u32), what: what.clone(), film: None, _keep: (dev, vs.ok_or_else(Error::empty)?, ps.ok_or_else(Error::empty)?) };
            s.target()?;
            if let What::Film(p) = what {
                s.film = Some(super::film::Film::new(&s._keep.0, p)?)
            }
            WINDOW.store(win.0 as isize, std::sync::atomic::Ordering::Relaxed);
            Ok(s)
        }
    }
    fn target(&mut self) -> Result<()> {
        unsafe {
            let t: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            let mut v = None;
            self._keep.0.CreateRenderTargetView(&t, None, Some(&mut v))?;
            self.view = v;
            Ok(())
        }
    }
    /// Draws the picture for this moment. False when a video has no new one yet.
    fn draw(&self, t: f32) -> Result<bool> {
        let scene = match (&self.what, &self.film) {
            (What::Film(_), Some(f)) => unsafe {
                f.go(true);
                let b: ID3D11Texture2D = self.chain.GetBuffer(0)?;
                let new = f.draw(&b, self.size.0, self.size.1)?;
                if new {
                    self.chain.Present(1, DXGI_PRESENT(0)).ok()?
                }
                return Ok(new);
            },
            (What::Scene(n), _) => *n,
            _ => return Ok(false),
        };
        let (w, h) = self.size;
        let v = [w as f32, h as f32, t, scene as f32];
        unsafe {
            let x = &self.ctx;
            x.UpdateSubresource(&self.buf, 0, None, v.as_ptr() as *const _, 0, 0);
            x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            x.VSSetShader(&self._keep.1, None);
            x.PSSetShader(&self._keep.2, None);
            x.PSSetConstantBuffers(0, Some(&[Some(self.buf.clone())]));
            // flipping lets go of the target each time
            x.OMSetRenderTargets(Some(&[self.view.clone()]), None);
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0., TopLeftY: 0., Width: w as f32, Height: h as f32, MinDepth: 0., MaxDepth: 1. }]));
            x.Draw(3, 0);
            self.chain.Present(1, DXGI_PRESENT(0)).ok()?;
            Ok(true)
        }
    }
}
/// Up in front while it is a screen saver. Our clock lies above it.
fn lift(h: HWND) {
    if TOP.load(std::sync::atomic::Ordering::Relaxed) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    else { unsafe { let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } sink() }
    LIFTED.store(true, std::sync::atomic::Ordering::Relaxed)
}
/// The scene has come up or gone down, so what belongs above it has to be put there once more.
pub static LIFTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn run() {
    let mut stage: Option<Stage> = None;
    // starts where the still picture is, so the change goes unnoticed
    let mut t = 21f32;
    let mut last = Instant::now();
    let mut idle = Instant::now();
    let mut tries = 0;
    let mut up = false;
    loop {
        let w = WANT.lock().unwrap().clone();
        let Some(n) = &w.scene else {
            stage = None;
            let g = WANT.lock().unwrap();
            let _g = NEWS.wait_while(g, |w| w.scene.is_none()).unwrap();
            tries = 0;
            continue;
        };
        if stage.as_ref().is_some_and(|s| s.what != *n) {
            stage = None
        }
        if stage.is_none() {
            match Stage::new(n) {
                Ok(s) => {
                    // drawn before it is seen; a video takes a moment to begin
                    for _ in 0..100 {
                        if s.draw(t).unwrap_or(true) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(20))
                    }
                    unsafe {
                        let _ = ShowWindow(s.h, SW_SHOWNOACTIVATE);
                    }
                    sink();
                    lift(s.h);
                    stage = Some(s);
                    tries = 0;
                    FAILED.store(false, std::sync::atomic::Ordering::Relaxed)
                }
                Err(e) => {
                    tries += 1;
                    if tries > 2 {
                        let _ = std::fs::write(crate::config::dir().join("live.log"), format!("{e}\n"));
                        FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
                        let g = WANT.lock().unwrap();
                        let _g = NEWS.wait_while(g, |x| *x == w).unwrap();
                    } else {
                        std::thread::sleep(Duration::from_secs(1))
                    }
                    continue;
                }
            }
            last = Instant::now()
        }
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        let s = stage.as_ref().unwrap();
        if w.top != up { up = w.top; lift(s.h) }
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let mut q = RECT::default();
        unsafe {
            let _ = GetWindowRect(s.h, &mut q);
        }
        if (q.right - q.left, q.bottom - q.top) != (sw, sh) {
            stage = None;
            continue;
        }
        if w.still {
            // keep the last frame up without drawing, but stay responsive
            if let Some(f) = &s.film {
                f.go(false)
            }
            last = Instant::now();
            let _ = idle;
            let g = WANT.lock().unwrap();
            let _ = NEWS.wait_timeout_while(g, Duration::from_millis(1000), |x| *x == w).unwrap();
            continue;
        }
        idle = Instant::now();
        let dt = last.elapsed().as_secs_f32().min(0.2);
        last = Instant::now();
        t = (t + dt) % 7200.;
        if s.draw(t).is_err() {
            stage = None;
            tries += 1;
            if tries > 2 {
                // the still picture beneath it stays
                FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
                let g = WANT.lock().unwrap();
                let _g = NEWS.wait_while(g, |x| *x == w).unwrap();
                tries = 0
            }
            continue;
        }
        let frame = Duration::from_secs_f32(1. / w.fps.clamp(5, 60) as f32);
        if let Some(d) = frame.checked_sub(last.elapsed()) {
            std::thread::sleep(d)
        }
    }
}

/// How many pictures of a video reach the screen in two seconds.
#[cfg(test)]
pub fn play_test(p: &std::path::Path) -> Result<usize> {
    let s = Stage::new(&What::Film(p.into()))?;
    let (t, mut n) = (Instant::now(), 0);
    while t.elapsed() < Duration::from_secs(4) && n < 30 {
        n += s.draw(0.)? as usize;
        std::thread::sleep(Duration::from_millis(10))
    }
    Ok(n)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Every scene's program is one the card's compiler accepts.
    #[test]
    fn every_scene_compiles() {
        compile(s!("vs"), s!("vs_4_0")).unwrap();
        for n in 0..crate::live::ALL.len() {
            let t = Instant::now();
            assert!(compile(PCSTR(crate::live::entry(n).as_ptr()), s!("ps_4_0")).is_ok(), "scene {n}");
            eprintln!("scene {n}: {:?}", t.elapsed())
        }
    }
}
