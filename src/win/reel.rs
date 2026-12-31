//! Records a part of the screen into an MP4, with Windows' own encoder. Without sound.
use super::film::{attributes, part, start, Make1};
use super::shellio::hs;
use super::{Tx, Upd};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const RATE: u32 = 30;
/// What is recorded: a part of the screen, or one window wherever it is and whatever lies over it.
#[derive(Clone, Copy)]
pub enum What {
    Part(i32, i32, i32, i32),
    Window(isize),
}
pub struct Reel {
    end: Arc<AtomicBool>,
    who: std::thread::JoinHandle<()>,
}
impl Reel {
    pub fn begin(tx: Tx, what: What, path: PathBuf, hand: bool) -> Reel {
        let end = Arc::new(AtomicBool::new(false));
        let e = end.clone();
        let who = std::thread::spawn(move || {
            super::shellio::com();
            let r = record(what, &path, &e, hand);
            let r = match r {
                Ok(()) => Ok(path.to_string_lossy().to_string()),
                Err(e) => {
                    let _ = std::fs::remove_file(&path);
                    Err(if e.code() == HRESULT::from_win32(ERROR_MOD_NOT_FOUND.0) { "This edition of Windows has no video encoder. Microsoft's free Media Feature Pack adds it.".into() } else { format!("Windows couldn't record this: {}", e.message()) })
                }
            };
            tx.send(Upd::Reel(r))
        });
        Reel { end, who }
    }
    pub fn stop(&self) {
        self.end.store(true, Relaxed)
    }
    pub fn wait(self) {
        let _ = self.who.join();
    }
}
/// Even numbers, and no larger than what every encoder can do.
pub fn size(w: i32, h: i32) -> (u32, u32) {
    let k = (3840. / w as f32).min(2160. / h as f32).min(1.);
    let e = |v: i32| (((v as f32 * k) as u32) & !1).max(64);
    (e(w), e(h))
}
struct Writer {
    w: IMFSinkWriter,
    n: u32,
    len: u32,
}
impl Writer {
    fn new(path: &Path, w: u32, h: u32) -> Result<Writer> {
        start()?;
        // on the graphics card if it can, which is much less work
        Self::make(path, w, h, true).or_else(|_| Self::make(path, w, h, false))
    }
    fn make(path: &Path, w: u32, h: u32, card: bool) -> Result<Writer> {
        type Open = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
        unsafe {
            let at = attributes()?;
            at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, card as u32)?;
            let mut p = std::ptr::null_mut();
            part::<Open>(w!("mfreadwrite.dll"), s!("MFCreateSinkWriterFromURL"))?(PCWSTR(hs(&path.to_string_lossy()).as_ptr()), std::ptr::null_mut(), at.as_raw(), &mut p).ok()?;
            let s = IMFSinkWriter::from_raw(p);
            let kind = |sub: &GUID| -> Result<IMFMediaType> {
                let mut p = std::ptr::null_mut();
                part::<Make1>(w!("mfplat.dll"), s!("MFCreateMediaType"))?(&mut p).ok()?;
                let t = IMFMediaType::from_raw(p);
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?;
                t.SetUINT64(&MF_MT_FRAME_RATE, (RATE as u64) << 32 | 1)?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1u64 << 32 | 1)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let out = kind(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, ((w * h) as f32 * RATE as f32 * 0.13).clamp(3e6, 45e6) as u32)?;
            let n = s.AddStream(&out)?;
            let inn = kind(&MFVideoFormat_NV12)?;
            inn.SetUINT32(&MF_MT_DEFAULT_STRIDE, w)?;
            s.SetInputMediaType(n, &inn, None)?;
            s.BeginWriting()?;
            Ok(Writer { w: s, n, len: w * h * 3 / 2 })
        }
    }
    /// One picture, at a time in units of 100 ns.
    fn add(&self, at: i64, fill: impl FnOnce(&mut [u8])) -> Result<()> {
        unsafe {
            let mut p = std::ptr::null_mut();
            part::<Make2x>(w!("mfplat.dll"), s!("MFCreateMemoryBuffer"))?(self.len, &mut p).ok()?;
            let b = IMFMediaBuffer::from_raw(p);
            let mut d = std::ptr::null_mut();
            b.Lock(&mut d, None, None)?;
            fill(std::slice::from_raw_parts_mut(d, self.len as usize));
            b.Unlock()?;
            b.SetCurrentLength(self.len)?;
            let mut p = std::ptr::null_mut();
            part::<Make1>(w!("mfplat.dll"), s!("MFCreateSample"))?(&mut p).ok()?;
            let s = IMFSample::from_raw(p);
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(10_000_000 / RATE as i64)?;
            self.w.WriteSample(self.n, &s)
        }
    }
}
type Make2x = unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT;
/// The pointer isn't part of what the screen gives away.
pub unsafe fn pointer(dc: HDC, at: (i32, i32), k: (f32, f32)) {
    unsafe {
        let mut c = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING {
            return;
        }
        let mut i = ICONINFO::default();
        if GetIconInfo(HICON(c.hCursor.0), &mut i).is_err() {
            return;
        }
        let (x, y) = (c.ptScreenPos.x - i.xHotspot as i32 - at.0, c.ptScreenPos.y - i.yHotspot as i32 - at.1);
        let _ = DrawIconEx(dc, (x as f32 * k.0) as i32, (y as f32 * k.1) as i32, HICON(c.hCursor.0), 0, 0, 0, None, DI_NORMAL);
        let _ = DeleteObject(i.hbmMask.into());
        let _ = DeleteObject(i.hbmColor.into());
    }
}
fn record(what: What, path: &Path, end: &AtomicBool, hand: bool) -> Result<()> {
    // a window gives its pictures itself. Where Windows can't do that, its place on the screen is recorded
    let mut eye = if let What::Window(id) = what { super::eye::Light::new().and_then(|l| super::eye::Eye::new(&l, HWND(id as *mut _)).map(|e| (l, e))).ok() } else { None };
    let q = match what {
        What::Part(x, y, w, h) => (x, y, w, h),
        What::Window(id) => { let f = super::apps::frame(HWND(id as *mut _)); (f.left, f.top, (f.right - f.left).max(64), (f.bottom - f.top).max(64)) }
    };
    let (w, h) = size(q.2, q.3);
    let mut own = eye.is_some().then(|| vec![0u8; (q.2 * q.3 * 4) as usize]);
    let out = Writer::new(path, w, h)?;
    unsafe {
        let sdc = GetDC(None);
        let dc = CreateCompatibleDC(Some(sdc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let old = SelectObject(dc, bmp.into());
        let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        let same = (w as i32 - q.2).abs() < 2 && (h as i32 - q.3).abs() < 2;
        SetStretchBltMode(dc, HALFTONE);
        let step = Duration::from_nanos(1_000_000_000 / RATE as u64);
        let t0 = Instant::now();
        let mut next = t0;
        let mut r = Ok(());
        // an hour and a half is enough for anybody who has forgotten about it
        while !end.load(Relaxed) && t0.elapsed() < Duration::from_secs(5400) {
            let at = t0.elapsed();
            if let (Some((l, e)), Some(own)) = (&mut eye, &mut own) {
                // it was closed: that is the end of the recording
                if !IsWindow(Some(HWND(match what { What::Window(i) => i, _ => 0 } as *mut _))).as_bool() { break }
                e.raw(l, q.2, q.3, own);
                let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: q.2, biHeight: -q.3, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                StretchDIBits(dc, 0, 0, w as i32, h as i32, 0, 0, q.2, q.3, Some(own.as_ptr() as *const _), &bi, DIB_RGB_COLORS, SRCCOPY);
            } else if same {
                let _ = BitBlt(dc, 0, 0, w as i32, h as i32, Some(sdc), q.0, q.1, SRCCOPY);
            } else {
                let _ = StretchBlt(dc, 0, 0, w as i32, h as i32, Some(sdc), q.0, q.1, q.2, q.3, SRCCOPY);
            }
            let from = if let (What::Window(i), true) = (what, eye.is_some()) { let f = super::apps::frame(HWND(i as *mut _)); (f.left, f.top) } else { (q.0, q.1) };
            if hand { pointer(dc, from, if same { (1., 1.) } else { (w as f32 / q.2 as f32, h as f32 / q.3 as f32) }) }
            let _ = GdiFlush();
            r = out.add((at.as_nanos() / 100) as i64, |d| crate::film::nv12(px, w as usize, h as usize, d));
            if r.is_err() {
                break;
            }
            next += step;
            let now = Instant::now();
            if next > now { std::thread::sleep(next - now) } else { next = now }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, sdc);
        r?;
        out.w.Finalize()
    }
}
/// Pictures one after the other, each for as long as `fps` says.
pub fn film(to: &Path, l: &[Arc<crate::gfx::Pixmap>], fps: f32) -> std::result::Result<(), String> {
    super::shellio::com();
    let Some(f) = l.first() else { return Err("there are no frames".into()) };
    let (w, h) = size(f.width() as i32, f.height() as i32);
    let go = || -> Result<()> {
        let o = Writer::new(to, w, h)?;
        let mut px = vec![255u8; (w * h * 4) as usize];
        let all = (l.len() as f32 / fps * RATE as f32).ceil().max(1.) as usize;
        let mut was = usize::MAX;
        for n in 0..all {
            let i = ((n as f32 / RATE as f32 * fps) as usize).min(l.len() - 1);
            if i != was {
                // on white, and in the size the encoder can do
                let mut p = crate::gfx::Pixmap::new(w, h).ok_or(Error::from(E_OUTOFMEMORY))?;
                p.fill(tiny_skia::Color::WHITE);
                let t = tiny_skia::Transform::from_scale(w as f32 / f.width() as f32, h as f32 / f.height() as f32);
                let q = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
                p.draw_pixmap(0, 0, (*l[i]).as_ref(), &q, t, None);
                for (d, s) in px.chunks_exact_mut(4).zip(p.data().chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]) }
                was = i
            }
            o.add(n as i64 * 10_000_000 / RATE as i64, |d| crate::film::nv12(&px, w as usize, h as usize, d))?
        }
        unsafe { o.w.Finalize() }
    };
    go().map_err(|e| {
        let _ = std::fs::remove_file(to);
        if e.code() == HRESULT::from_win32(ERROR_MOD_NOT_FOUND.0) { "this edition of Windows has no video encoder. Microsoft's free Media Feature Pack adds it".into() } else { e.message() }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_are_even_and_not_too_large() {
        assert_eq!([size(1921, 1081), size(5120, 2880), size(20, 300)], [(1920, 1080), (3840, 2160), (64, 300)]);
    }
    /// On real Windows: writes a short film and reads it again.
    #[test]
    fn writes_what_can_be_read_again() {
        crate::win::shellio::com();
        let p = std::env::temp_dir().join(format!("ss-reel-{}.mp4", std::process::id()));
        let (w, h) = (320usize, 240usize);
        let mut px = vec![255u8; w * h * 4];
        // red above, blue below
        for (i, c) in px.chunks_exact_mut(4).enumerate() {
            c[..3].copy_from_slice(if i / w < h / 2 { &[20, 20, 230] } else { &[230, 20, 20] })
        }
        let o = match Writer::new(&p, w as u32, h as u32) {
            Err(e) => return eprintln!("no encoder here: {e}"),
            Ok(o) => o,
        };
        for n in 0..15 {
            o.add(n * 333_333, |d| crate::film::nv12(&px, w, h, d)).unwrap()
        }
        unsafe { o.w.Finalize().unwrap() };
        drop(o);
        let f = crate::win::film::frame(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        let at = |x, y| f.pixel(x, y).map(|p| (p.red(), p.green(), p.blue())).unwrap();
        let (a, b) = (at(160, 40), at(160, 200));
        eprintln!("{a:?} {b:?}");
        assert!(a.0 > 190 && a.2 < 70 && b.2 > 190 && b.0 < 70, "{a:?} {b:?}");
    }
    #[test]
    fn paintings_become_a_film() {
        let p = std::env::temp_dir().join(format!("ss-paint-{}.mp4", std::process::id()));
        let mut a = crate::gfx::Pixmap::new(300, 200).unwrap();
        a.fill(tiny_skia::Color::from_rgba8(230, 20, 20, 255));
        match film(&p, &[Arc::new(a)], 4.) {
            Ok(()) => {
                let f = crate::win::film::frame(&p).unwrap();
                let c = f.pixel(150, 100).unwrap();
                assert!((f.width(), f.height()) == (300, 200) && c.red() > 190 && c.blue() < 70)
            }
            Err(e) => eprintln!("no encoder here: {e}"),
        }
        let _ = std::fs::remove_file(p);
    }
    #[test]
    fn records_the_screen() {
        crate::win::shellio::com();
        let p = std::env::temp_dir().join(format!("ss-reel2-{}.mp4", std::process::id()));
        let end = Arc::new(AtomicBool::new(false));
        let e = end.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            e.store(true, Relaxed)
        });
        match record(What::Part(0, 0, 401, 300), &p, &end, true) {
            Ok(()) => {
                let f = crate::win::film::frame(&p).unwrap();
                assert_eq!((f.width(), f.height()), (400, 300))
            }
            Err(e) => eprintln!("no encoder here: {e}"),
        }
        let _ = std::fs::remove_file(p);
    }
}
