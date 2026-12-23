//! Lets windows wobble while they are dragged. The real window steps out of sight and a bent picture of it takes
//! its place until everything lies still again. It runs on a thread of its own, only during a drag.
use super::shellio::hs;
use super::surface;
use crate::gfx::*;
use crate::wobble::{paint, Pic, Sheet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ON: AtomicBool = AtomicBool::new(false);
/// 0 to 100
pub static SOFT: AtomicU32 = AtomicU32::new(60);
static BUSY: AtomicBool = AtomicBool::new(false);

/// Where the window is, without the `m` pixels of shadow that ours carry around them.
fn frame(h: HWND, m: i32) -> Option<RECT> {
    unsafe {
        let mut r = RECT::default();
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16).is_err() {
            GetWindowRect(h, &mut r).ok()?;
        }
        r = RECT { left: r.left + m, top: r.top + m, right: r.right - m, bottom: r.bottom - m };
        (r.right - r.left > 40 && r.bottom - r.top > 30).then_some(r)
    }
}
fn down() -> bool {
    unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { 2 } else { VK_LBUTTON.0 as i32 }) as u16 & 0x8000 != 0 }
}
fn process(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
/// Keeps a window out of sight without the app noticing, and shows it again when dropped.
enum Hidden {
    /// Ours, and the title bar we drew on top of it
    Ours(Vec<HWND>),
    Theirs(HWND, isize),
}
fn journal() -> std::path::PathBuf {
    crate::config::dir().join("wobble.txt")
}
impl Hidden {
    fn new(h: HWND, extra: Vec<HWND>) -> Option<Hidden> {
        unsafe {
            if process(h) == GetCurrentProcessId() {
                let mut l = vec![h];
                l.extend(extra);
                l.iter().for_each(|h| cloak(*h, true));
                return Some(Hidden::Ours(l));
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            if ex as u32 & WS_EX_LAYERED.0 != 0 {
                return None; // sees to its own transparency
            }
            // written down first, so that nothing stays unseen if we stop halfway
            std::fs::write(journal(), format!("{} {} {}", h.0 as isize, process(h), ex)).ok()?;
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
            let ok = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 && SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA).is_ok();
            extra.iter().for_each(|h| cloak(*h, true));
            let t = Hidden::Theirs(h, ex);
            if !ok {
                extra.iter().for_each(|h| cloak(*h, false));
                return None; // dropping `t` puts it right
            }
            EXTRA.with(|e| *e.borrow_mut() = extra);
            Some(t)
        }
    }
}
thread_local!(static EXTRA: std::cell::RefCell<Vec<HWND>> = const { std::cell::RefCell::new(vec![]) });
fn cloak(h: HWND, on: bool) {
    let v = BOOL::from(on);
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &v as *const _ as *const _, 4);
    }
}
fn unveil(h: HWND, ex: isize) {
    unsafe {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
        let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}
impl Drop for Hidden {
    fn drop(&mut self) {
        match self {
            Hidden::Ours(l) => l.iter().for_each(|h| cloak(*h, false)),
            Hidden::Theirs(h, ex) => {
                unveil(*h, *ex);
                EXTRA.with(|e| e.borrow_mut().drain(..).for_each(|h| cloak(h, false)));
                let _ = std::fs::remove_file(journal());
            }
        }
    }
}
/// Shows a window again that an earlier run left unseen.
pub fn mend() {
    let Ok(s) = std::fs::read_to_string(journal()) else { return };
    let v: Vec<isize> = s.split(' ').filter_map(|x| x.parse().ok()).collect();
    if let [h, p, ex] = v[..] {
        let h = HWND(h as *mut _);
        if unsafe { IsWindow(Some(h)) }.as_bool() && process(h) as isize == p {
            unveil(h, ex)
        }
    }
    let _ = std::fs::remove_file(journal());
}
/// What the screen shows in `q` right now, title bars of ours included.
fn shot(q: &RECT) -> Option<Pixmap> {
    unsafe {
        let (w, h) = (q.right - q.left, q.bottom - q.top);
        let s = GetDC(None);
        let dc = CreateCompatibleDC(Some(s));
        let b = CreateCompatibleBitmap(s, w, h);
        let old = SelectObject(dc, b.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(s), q.left, q.top, SRCCOPY | CAPTUREBLT).is_ok();
        SelectObject(dc, old);
        let p = if ok { surface::bitmap(b, true) } else { None };
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, s);
        p
    }
}
/// The window's picture with a soft shadow around it, ready to bend.
fn sheet(p: &Pixmap, round: f32, pad: i32) -> Vec<u32> {
    let (w, h) = (p.width() as i32 + 2 * pad, p.height() as i32 + 2 * pad);
    let mut c = Canvas::new(w as u32, h as u32, 1.);
    let q = r(pad as f32, pad as f32, p.width() as f32, p.height() as f32);
    c.shadow(q, round, pad as f32 * 0.6, pad as f32 * 0.22, Col::BLACK.a(0.36));
    c.image_rr(p, q, round, 1.);
    let mut o = vec![0u32; (w * h) as usize];
    for (o, s) in o.iter_mut().zip(c.px.data().chunks_exact(4)) {
        *o = u32::from_le_bytes([s[2], s[1], s[0], s[3]])
    }
    o
}
/// A window has been taken hold of. `extra` are title bars of ours that lie on it, `m` the shadow ours carry,
/// `round` how round its corners are.
pub fn begin(h: isize, extra: Vec<isize>, scale: f32, m: i32, round: f32) {
    if !ON.load(Relaxed) || BUSY.swap(true, Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new().name("wobble".into()).spawn(move || {
        let r = std::panic::catch_unwind(|| run(HWND(h as *mut _), extra.into_iter().map(|e| HWND(e as *mut _)).collect(), scale, m, round));
        if r.is_err() {
            mend()
        }
        BUSY.store(false, Relaxed)
    });
}
fn run(h: HWND, extra: Vec<HWND>, scale: f32, margin: i32, round: f32) -> Option<()> {
    unsafe {
        let r0 = frame(h, margin)?;
        let (w, ht) = (r0.right - r0.left, r0.bottom - r0.top);
        let same = |q: &RECT| q.right - q.left == w && q.bottom - q.top == ht;
        let mut c0 = POINT::default();
        let _ = GetCursorPos(&mut c0);
        // resizing starts the same way, so wait for the first step
        let q0 = loop {
            std::thread::sleep(Duration::from_millis(3));
            let q = frame(h, margin)?;
            if !down() || !same(&q) || IsZoomed(h).as_bool() {
                return None;
            }
            if (q.left - r0.left).abs() + (q.top - r0.top).abs() >= 2 {
                break q;
            }
        };
        let (vx, vy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (vr, vb) = (vx + GetSystemMetrics(SM_CXVIRTUALSCREEN), vy + GetSystemMetrics(SM_CYVIRTUALSCREEN));
        if w as i64 * ht as i64 > 5_000_000 || q0.left < vx || q0.top < vy || q0.right > vr || q0.bottom > vb {
            return None; // too large, or partly off the screen where there is nothing to copy
        }
        let p = shot(&q0)?;
        let pad = (26. * scale) as i32;
        let img = sheet(&p, round, pad);
        drop(p);
        // room to swing in
        let room = pad + (150. * scale) as i32;
        let (ow, oh) = (w + 2 * room, ht + 2 * room);
        let o = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("STATIC"), &hs("Simple Shell"), WS_POPUP, q0.left - room, q0.top - room, ow, oh, None, None, None, None).ok()?;
        let dc = CreateCompatibleDC(None);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: ow, biHeight: -oh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0);
        let mut hidden = None;
        if let Ok(b) = &bmp {
            let old = SelectObject(dc, (*b).into());
            let out = std::slice::from_raw_parts_mut(bits as *mut u32, (ow * oh) as usize);
            let q = |q: &RECT| r(q.left as f32, q.top as f32, w as f32, ht as f32);
            let grab = ((c0.x - r0.left) as f32 / w as f32, (c0.y - r0.top) as f32 / ht as f32);
            let mut s = Sheet::new(q(&r0), grab, SOFT.load(Relaxed) as f32 / 100.);
            let pic = Pic { px: &img, w: (w + 2 * pad) as usize, h: (ht + 2 * pad) as usize };
            let mut last = Instant::now();
            let mut free: Option<Instant> = None;
            let mut m = MSG::default();
            loop {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                // snapped to an edge, closed or minimized: the real one takes over at once
                let Some(f) = frame(h, margin).filter(|f| same(f) && !IsIconic(h).as_bool()) else { break };
                if s.held && !down() {
                    s.held = false;
                    free = Some(Instant::now())
                }
                let dt = last.elapsed().as_secs_f32();
                last = Instant::now();
                let t = q(&f);
                let still = s.step(t, dt);
                s.within(t, 140. * scale);
                let at = (f.left - room, f.top - room);
                paint(&s, &pic, t, pad as f32, out, ow as usize, (at.0 as f32, at.1 as f32));
                let (pt, sz, z) = (POINT { x: at.0, y: at.1 }, SIZE { cx: ow, cy: oh }, POINT::default());
                let bl = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                let _ = UpdateLayeredWindow(o, None, Some(&pt), Some(&sz), Some(dc), Some(&z), COLORREF(0), Some(&bl), ULW_ALPHA);
                if hidden.is_none() {
                    let _ = ShowWindow(o, SW_SHOWNOACTIVATE);
                    let _ = DwmFlush();
                    hidden = Hidden::new(h, extra.clone());
                    if hidden.is_none() {
                        break;
                    }
                }
                if free.map_or(false, |t| still || t.elapsed() > Duration::from_secs(3)) {
                    break;
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8))
                }
                // where nothing waits for the screen, not faster than it is worth
                if last.elapsed() < Duration::from_millis(5) {
                    std::thread::sleep(Duration::from_millis(5))
                }
            }
            drop(hidden.take());
            let _ = DwmFlush();
            let _ = DwmFlush();
            SelectObject(dc, old);
            let _ = DeleteObject((*b).into());
        }
        let _ = DeleteDC(dc);
        let _ = DestroyWindow(o);
        Some(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_comes_back() {
        unsafe {
            let h = CreateWindowExW(Default::default(), w!("STATIC"), w!("wobble test"), WS_OVERLAPPEDWINDOW, 0, 0, 300, 200, None, None, None, None).unwrap();
            let was = GetWindowLongPtrW(h, GWL_EXSTYLE);
            std::fs::write(journal(), format!("{} {} {}", h.0 as isize, process(h), was)).unwrap();
            SetWindowLongPtrW(h, GWL_EXSTYLE, was | WS_EX_LAYERED.0 as isize);
            mend();
            assert!(GetWindowLongPtrW(h, GWL_EXSTYLE) == was && !journal().exists());
            let _ = DestroyWindow(h);
        }
    }
}
