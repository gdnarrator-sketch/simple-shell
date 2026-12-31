//! Sees other apps' windows live: Windows hands over every new picture of a window the moment it is drawn, straight from
//! the graphics card, whether the window is in front or covered. So what lies under glass moves as it moves by itself.
use super::beneath::stir;
use crate::beneath::lay;
use crate::gfx::Pixmap;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

/// The graphics card's side, one for all windows.
pub struct Light {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    out: IDirect3DDevice,
    /// Where a piece is put to be read
    tray: Option<(ID3D11Texture2D, u32, u32)>,
}
impl Light {
    pub fn new() -> Result<Light> {
        if !GraphicsCaptureSession::IsSupported()? { return Err(E_NOTIMPL.into()) }
        // without a frame around the window that is looked at; Windows 11 allows that. Where it says no it would draw one
        // in yellow around every window, whatever it is told later: then not at all
        use windows::Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus as Said;
        if GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)?.join()? != Said::Allowed { return Err(E_ACCESSDENIED.into()) }
        let (mut dev, mut ctx) = (None, None);
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.ok_or_else(Error::empty)?, ctx.ok_or_else(Error::empty)?);
            let out = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
            Ok(Light { dev, ctx, out, tray: None })
        }
    }
    fn tray(&mut self, w: u32, h: u32) -> Result<ID3D11Texture2D> {
        if let Some((t, tw, th)) = &self.tray { if *tw >= w && *th >= h { return Ok(t.clone()) } }
        let (w, h) = (w.next_multiple_of(128), h.next_multiple_of(64));
        let d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 };
        let mut t = None;
        unsafe { self.dev.CreateTexture2D(&d, None, Some(&mut t))? };
        let t = t.ok_or_else(Error::empty)?;
        self.tray = Some((t.clone(), w, h));
        Ok(t)
    }
}
/// One window that is being watched.
pub struct Eye {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    frame: Option<Direct3D11CaptureFrame>,
    size: SizeInt32,
    /// When it was last of use
    pub used: std::time::Instant,
}
impl Eye {
    pub fn new(l: &Light, h: HWND) -> Result<Eye> {
        let by: IGraphicsCaptureItemInterop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { by.CreateForWindow(h)? };
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&l.out, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
        pool.FrameArrived(&TypedEventHandler::new(|_, _| { stir(); Ok(()) }))?;
        let session = pool.CreateCaptureSession(&item)?;
        // older versions of Windows draw a yellow frame around the window: then not at all
        session.SetIsBorderRequired(false)?;
        if session.IsBorderRequired()? { return Err(E_ACCESSDENIED.into()) }
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        Ok(Eye { pool, session, frame: None, size, used: std::time::Instant::now() })
    }
    /// Lays what lies in `a` over `o`; the window's visible part begins at `q`. False as long as there is no picture yet.
    pub fn lay(&mut self, l: &mut Light, q: RECT, a: [i32; 4], o: &mut Pixmap) -> bool {
        self.used = std::time::Instant::now();
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(old) = self.frame.replace(f) { let _ = old.Close(); }
        }
        let Some(f) = &self.frame else { return false };
        let mut go = || -> Result<bool> {
            let now = f.ContentSize()?;
            let c = [q.left.max(a[0]), q.top.max(a[1]), q.right.min(a[2]), q.bottom.min(a[3])];
            let (x, y) = (c[0] - q.left, c[1] - q.top);
            let (w, h) = ((c[2] - c[0]).min(self.size.Width.min(now.Width) - x), (c[3] - c[1]).min(self.size.Height.min(now.Height) - y));
            if w <= 0 || h <= 0 { return Ok(true) }
            let tray = l.tray(w as u32, h as u32)?;
            unsafe {
                let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                let b = D3D11_BOX { left: x as u32, top: y as u32, front: 0, right: (x + w) as u32, bottom: (y + h) as u32, back: 1 };
                l.ctx.CopySubresourceRegion(&tray, 0, 0, 0, 0, &tex, 0, Some(&b));
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                l.ctx.Map(&tray, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                let row = |j: i32| std::slice::from_raw_parts((m.pData as *const u8).add(j as usize * m.RowPitch as usize), w as usize * 4);
                // colors without any alpha: it wasn't given one, and is solid
                let solid = (0..h).step_by(16).any(|j| row(j).chunks_exact(4).step_by(16).any(|p| p[3] == 0 && (p[0] | p[1] | p[2]) != 0));
                for j in 0..h { lay(o, row(j), w as usize, c[0] - a[0], c[1] - a[1] + j, true, solid) }
                l.ctx.Unmap(&tray, 0);
            }
            Ok(true)
        };
        let ok = go().unwrap_or(false);
        // it was made larger or smaller
        if let Ok(now) = f.ContentSize() {
            if now != self.size && now.Width > 0 && now.Height > 0 && self.pool.Recreate(&l.out, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, now).is_ok() { self.size = now }
        }
        ok
    }
}
impl Eye {
    /// The window's newest picture in blue, green, red, as large as asked for; what lies outside of it is black.
    pub fn raw(&mut self, l: &mut Light, w: i32, h: i32, out: &mut [u8]) -> bool {
        let mut any = false;
        while let Ok(f) = self.pool.TryGetNextFrame() { any = true; if let Some(old) = self.frame.replace(f) { let _ = old.Close(); } }
        let Some(f) = self.frame.as_ref().filter(|_| any) else { return false };
        let mut go = || -> Result<()> {
            let now = f.ContentSize()?;
            let (cw, ch) = (w.min(now.Width).min(self.size.Width), h.min(now.Height).min(self.size.Height));
            if cw <= 0 || ch <= 0 { return Ok(()) }
            let tray = l.tray(cw as u32, ch as u32)?;
            if cw < w || ch < h { out.fill(0) }
            unsafe {
                let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                l.ctx.CopySubresourceRegion(&tray, 0, 0, 0, 0, &tex, 0, Some(&D3D11_BOX { left: 0, top: 0, front: 0, right: cw as u32, bottom: ch as u32, back: 1 }));
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                l.ctx.Map(&tray, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                for j in 0..ch as usize { out[j * w as usize * 4..][..cw as usize * 4].copy_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(j * m.RowPitch as usize), cw as usize * 4)) }
                l.ctx.Unmap(&tray, 0);
            }
            Ok(())
        };
        let ok = go().is_ok();
        if let Ok(now) = f.ContentSize() { if now != self.size && now.Width > 0 && now.Height > 0 && self.pool.Recreate(&l.out, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, now).is_ok() { self.size = now } }
        ok
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        if let Some(f) = self.frame.take() { let _ = f.Close(); }
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
