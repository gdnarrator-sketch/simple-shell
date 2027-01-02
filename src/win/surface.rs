//! Per-pixel-alpha windows backed by a DIB section.
use crate::gfx::*;
use crate::ui::{Input, Mem};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Surface {
    pub hwnd: HWND,
    pub c: Canvas,
    pub m: Mem,
    pub i: Input,
    /// Device pixels
    pub x: i32,
    pub y: i32,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    dw: i32,
    dh: i32,
    pub alpha: f32,
    /// Below 1 the picture is shown smaller, around its middle, while a window opens or closes
    pub zoom: f32,
    small: Option<Small>,
    pub opaque: bool,
    pub dirty: bool,
    pub visible: bool,
    /// On another desktop: it stays out of sight whatever is drawn
    pub away: bool,
    /// Position, size and opacity Windows has now
    shown: Option<(i32, i32, i32, i32, f32)>,
    /// When the window came up, until its picture has been handed over once more
    fresh: Option<std::time::Instant>,
}
/// A second picture for the time a window grows.
struct Small { dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u8, w: i32, h: i32 }
impl Small {
    fn new(w: i32, h: i32) -> Option<Small> {
        unsafe {
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dc = CreateCompatibleDC(None);
            let Ok(bmp) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return None };
            let old = SelectObject(dc, bmp.into());
            Some(Small { dc, bmp, old, bits: bits as *mut u8, w, h })
        }
    }
}
impl Drop for Small {
    fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.bmp.into()); let _ = DeleteDC(self.dc); } }
}
impl Surface {
    pub fn new(class: PCWSTR, title: &str, x: i32, y: i32, w: i32, h: i32, s: f32, ex: WINDOW_EX_STYLE, opaque: bool) -> Result<Surface> {
        unsafe {
            let ex = if opaque { ex } else { ex | WS_EX_LAYERED };
            let hwnd = CreateWindowExW(ex, class, &HSTRING::from(title), WS_POPUP, x, y, w, h, None, None, None, None)?;
            let mut o = Surface {
                hwnd,
                c: Canvas::lean(w as u32, h as u32, s),
                m: Mem::default(),
                i: Input::default(),
                x,
                y,
                dc: HDC::default(),
                bmp: HBITMAP::default(),
                old: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                dw: 0,
                dh: 0,
                alpha: 1.,
                zoom: 1.,
                small: None,
                opaque,
                dirty: true,
                visible: false,
                away: false,
                shown: None,
                fresh: None,
            };
            o.dib(w, h)?;
            Ok(o)
        }
    }
    fn free(&mut self) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.bmp.into());
                let _ = DeleteDC(self.dc);
                self.dc = HDC::default();
            }
        }
    }
    fn dib(&mut self, w: i32, h: i32) -> Result<()> {
        self.free();
        (self.dw, self.dh) = (w, h);
        if self.opaque {
            // drawn straight to the window, which Windows itself remembers
            return Ok(());
        }
        unsafe {
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            self.dc = CreateCompatibleDC(None);
            self.bmp = CreateDIBSection(Some(self.dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            self.old = SelectObject(self.dc, self.bmp.into());
            self.bits = bits as *mut u8;
        }
        Ok(())
    }
    pub fn size(&self) -> (i32, i32) {
        (self.dw, self.dh)
    }
    /// Moves/resizes in device pixels; reallocates only when the size changes.
    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.x = x;
        self.y = y;
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) != (self.dw, self.dh) {
            let s = self.c.s;
            // drawing a genie writes pixels directly and opts out
            self.c = if self.c.records() { Canvas::lean(w as u32, h as u32, s) } else { Canvas::new(w as u32, h as u32, s) };
            let _ = self.dib(w, h);
            self.dirty = true;
        }
    }
    /// Paints what changed since the last frame and shows it.
    pub fn present(&mut self) {
        if self.away { return }
        let t0 = std::time::Instant::now();
        if self.opaque {
            self.show(None);
            let hwnd = self.hwnd;
            let areas = Self::on(hwnd, |to| self.c.flush_to(to));
            if super::trace_on() {
                eprintln!("    paint {areas:?} total {:?}", t0.elapsed())
            }
            return;
        }
        if self.bits.is_null() {
            return;
        }
        let w = self.dw as usize;
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits as *mut u32, w * self.dh as usize) };
        let areas = self.c.flush_to(&mut |a, p| {
            for (y, row) in p.data().chunks_exact(p.width() as usize * 4).enumerate() {
                let o = (a[1] as usize + y) * w + a[0] as usize;
                bgra(row, &mut dst[o..o + p.width() as usize])
            }
        });
        let mut all: Option<[i32; 4]> = None;
        for b in &areas {
            all = Some(all.map_or(*b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]));
        }
        self.show(all);
        if super::trace_on() {
            eprintln!("    paint {areas:?} total {:?}", t0.elapsed())
        }
    }
    /// Lets `f` paint pieces directly onto a window.
    fn on<T>(hwnd: HWND, f: impl FnOnce(&mut dyn FnMut(&[i32; 4], &Pixmap)) -> T) -> T {
        unsafe {
            let d = GetDC(Some(hwnd));
            let mut buf: Vec<u32> = vec![];
            let r = f(&mut |a, p| {
                let (w, h) = (p.width() as i32, p.height() as i32);
                buf.resize((w * h) as usize, 0);
                bgra(p.data(), &mut buf);
                let bi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                    ..Default::default()
                };
                SetDIBitsToDevice(d, a[0], a[1], w as u32, h as u32, 0, 0, 0, h as u32, buf.as_ptr() as *const _, &bi, DIB_RGB_COLORS);
            });
            ReleaseDC(Some(hwnd), d);
            r
        }
    }
    /// How solid the picture is at a point, 0 to 255.
    pub fn alpha_at(&self, x: i32, y: i32) -> u8 {
        if self.opaque {
            return 255;
        }
        if self.bits.is_null() || x < 0 || y < 0 || x >= self.dw || y >= self.dh {
            return 0;
        }
        unsafe { *self.bits.add(((y * self.dw + x) * 4 + 3) as usize) }
    }
    /// What the window shows now.
    pub fn picture(&mut self) -> Pixmap {
        let mut o = Pixmap::new(self.dw.max(1) as u32, self.dh.max(1) as u32).unwrap();
        let w = self.dw as usize * 4;
        self.c.again(&mut |a, p| {
            let l = p.width() as usize * 4;
            for (y, row) in p.data().chunks_exact(l).enumerate() {
                let i = (a[1] as usize + y) * w + a[0] as usize * 4;
                o.data_mut()[i..i + l].copy_from_slice(row)
            }
        });
        o
    }
    /// Re-composites the last frame, e.g. after an opacity change or a move.
    pub fn push(&mut self) {
        self.show(None)
    }
    /// Gives the part under the Dock once more.
    pub fn sheet(&self) {
        if let (Some(s), false) = (self.shown.filter(|_| self.visible), self.opaque) { unsafe { super::beneath::sheet(self.hwnd.0 as isize, s.0, s.1, self.dw, self.dh, self.bits, s.4) } }
    }
    /// Its first picture is due to be handed over once more, even if nothing on it has changed.
    pub fn again(&self) -> bool {
        self.visible && self.fresh.is_some_and(|t| t.elapsed().as_millis() > 300)
    }
    fn show(&mut self, area: Option<[i32; 4]>) {
        let s = self.c.s;
        let at = (self.x + (self.m.shift.0 * s).round() as i32, self.y + (self.m.shift.1 * s).round() as i32);
        let zooms = (self.zoom - 1.).abs() > 0.0005 && !self.opaque && !self.bits.is_null();
        if zooms {
            if self.small.as_ref().is_none_or(|s| (s.w, s.h) != (self.dw, self.dh)) { self.small = Small::new(self.dw, self.dh) }
        } else if self.small.take().is_some() { self.shown = None }
        let state = (at.0, at.1, self.dw, self.dh, (self.alpha * (1. - self.m.ghost)).clamp(0., 1.));
        // the first picture can get lost while Windows is still busy with a new window
        if self.fresh.is_some_and(|t| t.elapsed().as_millis() > 300) {
            self.fresh = None;
            if !self.opaque {
                self.shown = None
            }
        }
        if area.is_none() && self.visible && self.shown == Some(state) && !zooms {
            return; // nothing on screen would change
        }
        unsafe {
            if self.opaque {
                if self.shown != Some(state) {
                    let _ = SetWindowPos(self.hwnd, None, at.0, at.1, self.dw, self.dh, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            } else {
                let p = POINT { x: at.0, y: at.1 };
                let z = SIZE { cx: self.dw, cy: self.dh };
                let o = POINT::default();
                let b = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (state.4 * 255.) as u8, AlphaFormat: 1 };
                let resized = self.shown.map_or(true, |o| (o.2, o.3) != (self.dw, self.dh));
                // only the changed part has to travel to the compositor, once the window is up
                let mut from = self.dc;
                if let Some(s) = self.small.as_ref().filter(|_| zooms) {
                    let n = (self.dw * self.dh) as usize;
                    shrink(std::slice::from_raw_parts(self.bits as *const u32, n), std::slice::from_raw_parts_mut(s.bits as *mut u32, n), self.dw as usize, self.dh as usize, self.zoom);
                    from = s.dc
                }
                let full = zooms || resized || !self.visible || self.shown.map_or(true, |o| o.4 != state.4);
                let d = area.map(|a| RECT { left: a[0], top: a[1], right: a[2], bottom: a[3] });
                let moved = area.is_none() && !full;
                let i = UPDATELAYEREDWINDOWINFO {
                    cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                    hdcDst: HDC::default(),
                    pptDst: &p,
                    psize: if moved { std::ptr::null() } else { &z },
                    hdcSrc: if moved { HDC::default() } else { from },
                    pptSrc: if moved { std::ptr::null() } else { &o },
                    crKey: COLORREF(0),
                    pblend: &b,
                    dwFlags: ULW_ALPHA,
                    prcDirty: match &d {
                        Some(d) if !full => d,
                        _ => std::ptr::null(),
                    },
                };
                if !UpdateLayeredWindowIndirect(self.hwnd, &i).as_bool() {
                    let _ = UpdateLayeredWindow(self.hwnd, None, Some(&p), Some(&z), Some(from), Some(&o), COLORREF(0), Some(&b), ULW_ALPHA);
                }
            }
            self.shown = Some(state);
            if !self.opaque { super::beneath::sheet(self.hwnd.0 as isize, at.0, at.1, self.dw, self.dh, self.bits, state.4) }
            if !self.visible {
                self.visible = true;
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                // some systems drop a picture given to a hidden window
                self.shown = None;
                self.fresh = Some(std::time::Instant::now());
                if !self.opaque {
                    self.show(None)
                }
            }
        }
    }
    /// Answers Windows asking for the picture again.
    pub fn blit(&mut self) {
        if self.opaque {
            Self::on(self.hwnd, |to| self.c.again(to));
            return;
        }
        unsafe {
            let d = GetDC(Some(self.hwnd));
            let _ = BitBlt(d, 0, 0, self.dw, self.dh, Some(self.dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(self.hwnd), d);
        }
    }
    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            super::beneath::gone(self.hwnd.0 as isize);
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
    pub fn top(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        super::beneath::gone(self.hwnd.0 as isize);
        self.free();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// The same picture, `k` times as large around its middle.
fn shrink(src: &[u32], dst: &mut [u32], w: usize, h: usize, k: f32) {
    let (cx, cy, step) = (w as f32 / 2., h as f32 / 2., (65536. / k) as i64);
    let begin = |c: f32| ((c - (c - 0.5) / k - 0.5) * 65536.) as i64;
    let (x0, y0) = (begin(cx), begin(cy));
    crate::gfx::rows(dst, w, |y, row| {
        let fy = y0 + y as i64 * step;
        let (sy, v) = (fy >> 16, (fy >> 8 & 255) as u32);
        if fy < 0 || sy + 1 >= h as i64 { return row.fill(0) }
        let (a, b) = (&src[sy as usize * w..][..w], &src[(sy as usize + 1) * w..][..w]);
        // two colors at once, four neighbors for each
        let mix = |a: u32, b: u32, t: u32| {
            let lo = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8 & 0xff00ff;
            let hi = ((a >> 8 & 0xff00ff) * (256 - t) + (b >> 8 & 0xff00ff) * t) & 0xff00ff00;
            lo | hi
        };
        let mut fx = x0;
        for d in row.iter_mut() {
            let sx = fx >> 16;
            *d = if fx < 0 || sx + 1 >= w as i64 { 0 } else {
                let (i, u) = (sx as usize, (fx >> 8 & 255) as u32);
                mix(mix(a[i], a[i + 1], u), mix(b[i], b[i + 1], u), v)
            };
            fx += step
        }
    })
}
fn bgra(src: &[u8], dst: &mut [u32]) {
    for (d, s) in dst.iter_mut().zip(src.chunks_exact(4)) {
        *d = u32::from_le_bytes([s[2], s[1], s[0], s[3]])
    }
}

/// Reads a rectangle of the screen, shrunk by `k`.
pub fn grab(x: i32, y: i32, w: i32, h: i32, k: i32) -> Option<Pixmap> {
    let (dw, dh) = ((w / k).max(1), (h / k).max(1));
    unsafe {
        let sdc = GetDC(None);
        let dc = CreateCompatibleDC(Some(sdc));
        let bmp = CreateCompatibleBitmap(sdc, dw, dh);
        let old = SelectObject(dc, bmp.into());
        let ok = if k == 1 {
            BitBlt(dc, 0, 0, dw, dh, Some(sdc), x, y, SRCCOPY).is_ok()
        } else {
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchBlt(dc, 0, 0, dw, dh, Some(sdc), x, y, w, h, SRCCOPY).as_bool()
        };
        SelectObject(dc, old);
        let r = if ok { bitmap(bmp, true) } else { None };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, sdc);
        r
    }
}
/// The whole screen as people see it, layered windows included.
pub fn whole(w: i32, h: i32, hand: bool) -> Option<Pixmap> {
    unsafe {
        let s = GetDC(None);
        let dc = CreateCompatibleDC(Some(s));
        let b = CreateCompatibleBitmap(s, w, h);
        let old = SelectObject(dc, b.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(s), 0, 0, SRCCOPY | CAPTUREBLT).is_ok();
        if hand { super::reel::pointer(dc, (0, 0), (1., 1.)) }
        SelectObject(dc, old);
        let p = if ok { bitmap(b, true) } else { None };
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, s);
        p
    }
}
/// Converts an HBITMAP to a premultiplied pixmap.
pub fn bitmap(b: HBITMAP, solid: bool) -> Option<Pixmap> {
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(b.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        let mut p = Pixmap::new(w as u32, h as u32)?;
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(p.data_mut().as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        if !solid && p.data().iter().all(|b| *b == 0) {
            return None; // an empty bitmap means there was no icon
        }
        let any = !solid && p.data().chunks_exact(4).any(|c| c[3] != 0);
        for c in p.data_mut().chunks_exact_mut(4) {
            c.swap(0, 2);
            if !any {
                c[3] = 255
            } else {
                // keep the premultiplied invariant whatever the source did
                for i in 0..3 {
                    c[i] = c[i].min(c[3])
                }
            }
        }
        Some(p)
    }
}
/// Renders another app's window into a pixmap.
pub fn capture(h: HWND) -> Option<(Pixmap, RECT)> {
    use windows::Win32::Storage::Xps::*;
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        if w < 2 || hh < 2 {
            return None;
        }
        let sdc = GetDC(None);
        let dc = CreateCompatibleDC(Some(sdc));
        let bmp = CreateCompatibleBitmap(sdc, w, hh);
        let old = SelectObject(dc, bmp.into());
        let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        SelectObject(dc, old);
        let p = if ok { bitmap(bmp, true) } else { None };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, sdc);
        p.map(|p| (p, r))
    }
}
