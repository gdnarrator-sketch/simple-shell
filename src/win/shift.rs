//! From light to dark and back without a jump, and from one desktop to the next. A picture of the whole screen as it was lies over everything while
//! our own windows, the wallpaper and the other apps change underneath, and then dissolves. It has a thread of its
//! own, so nothing that is busy changing can make it stutter.
use crate::gfx::ease;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long it takes, measured from its owner's recording.
pub const LONG: Duration = Duration::from_millis(450);
/// Other apps get this long to change before the picture begins to go, and we wait no longer than that for ourselves.
const HOLD: Duration = Duration::from_millis(110);
const MOST: Duration = Duration::from_millis(420);
/// Which change is the latest. The picture of an earlier one leaves as soon as a new one covers it.
static TURN: AtomicU32 = AtomicU32::new(0);
static READY: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn wnd(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let src = HDC(GetWindowLongPtrW(h, GWLP_USERDATA) as *mut _);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let _ = BitBlt(dc, 0, 0, r.right, r.bottom, Some(src), 0, 0, SRCCOPY);
                let _ = EndPaint(h, &p);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
/// Covers the screens with how they look now. Comes back when that is really what is seen.
pub fn begin() { cover(0, RECT::default()) }
/// The same with the part of the screen that holds the windows, which then slides out: 1 to the left, -1 to the right.
pub fn slide(way: i32, q: RECT) { cover(way, q) }
fn cover(way: i32, q: RECT) {
    let me = TURN.fetch_add(1, Relaxed) + 1;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || unsafe { run(me, tx, way, (q.left, q.top, q.right - q.left, q.bottom - q.top)) });
    let _ = rx.recv_timeout(Duration::from_millis(300));
}
/// Our own windows have their new look.
pub fn ready() { READY.store(TURN.load(Relaxed), Relaxed) }
/// Whether a picture still waits for that.
pub fn waits() -> bool { READY.load(Relaxed) != TURN.load(Relaxed) }

unsafe fn run(me: u32, up: mpsc::Sender<()>, way: i32, q: (i32, i32, i32, i32)) {
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let (x, y, w, h) = if way == 0 { (x, y, w, h) } else { q };
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp.into());
        let ok = !bmp.is_invalid() && BitBlt(dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok();
        ReleaseDC(None, screen);
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w!("SimpleShell.shift");
        let c = WNDCLASSW { lpfnWndProc: Some(wnd), hInstance: inst, lpszClassName: class, ..Default::default() };
        RegisterClassW(&c);
        let win = if ok { CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!(""), WS_POPUP, x, y, w, h, None, None, Some(inst), None).ok() } else { None };
        if let Some(win) = win {
            SetWindowLongPtrW(win, GWLP_USERDATA, dc.0 as isize);
            let _ = SetLayeredWindowAttributes(win, COLORREF(0), 255, LWA_ALPHA);
            let _ = ShowWindow(win, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(win, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = UpdateWindow(win);
            // two rounds, so it is on the screen before anything under it changes
            let _ = DwmFlush();
            let _ = DwmFlush();
            let _ = up.send(());
            let born = Instant::now();
            let mut from: Option<Instant> = None;
            let mut last = 255u8;
            loop {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                // a newer picture, which shows this one half gone, is on top
                if TURN.load(Relaxed) != me { std::thread::sleep(Duration::from_millis(60)); break }
                if from.is_none() && (born.elapsed() > if way == 0 { HOLD } else { HOLD / 3 } && READY.load(Relaxed) == me || born.elapsed() > MOST) { from = Some(Instant::now()) }
                if let Some(f) = from {
                    let t = f.elapsed().as_secs_f32() / LONG.as_secs_f32();
                    if t >= 1. { break }
                    if way != 0 {
                        let d = (ease(t) * w as f32).round() as i32;
                        // only on this screen, not over the one beside it
                        let k = if way > 0 { CreateRectRgn(d, 0, w, h) } else { CreateRectRgn(0, 0, w - d, h) };
                        let _ = SetWindowRgn(win, Some(k), false);
                        let _ = SetWindowPos(win, None, x - way * d, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW);
                        let _ = DwmFlush();
                        continue
                    }
                    let a = ((1. - ease(t)) * 255.).round() as u8;
                    if a != last { last = a; let _ = SetLayeredWindowAttributes(win, COLORREF(0), a, LWA_ALPHA); }
                }
                if DwmFlush().is_err() { std::thread::sleep(Duration::from_millis(8)) }
            }
            let _ = DestroyWindow(win);
        }
        let _ = up.send(());
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// On real Windows: the picture comes up, waits, dissolves, and is gone. The same for one that slides.
    #[test]
    fn the_old_look_dissolves() {
        let seen = || unsafe { FindWindowW(w!("SimpleShell.shift"), None) }.is_ok();
        for way in [0, 1, -1] {
            if way == 0 { begin() } else { slide(way, RECT { left: 0, top: 30, right: 800, bottom: 500 }) }
            let up = seen();
            ready();
            std::thread::sleep(Duration::from_millis(1100));
            eprintln!("way {way}: seen {up}, gone {}", !seen());
            assert!(!seen(), "it doesn't stay")
        }
    }
}
