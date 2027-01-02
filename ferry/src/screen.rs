//! Real windows on the screen of this PC, and what comes from mouse and keyboard.
use std::collections::VecDeque;
use std::sync::{Mutex, RwLock, atomic::{AtomicUsize, Ordering::*}};

/// What a key on the keyboard means for the program.
pub const CMD: u64 = 1 << 20; pub const OPT: u64 = 1 << 19; pub const CTL: u64 = 1 << 18; pub const SHIFT: u64 = 1 << 17; pub const CAPS: u64 = 1 << 16; pub const FN: u64 = 1 << 23;
/// Ctrl, Alt, the Windows key, and the right Ctrl or Menu key where there is one.
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Keys { pub ctrl: u64, pub alt: u64, pub win: u64, pub extra: u64 }
pub const PLAIN: Keys = Keys { ctrl: CMD, alt: OPT, win: CTL, extra: FN };
impl Keys {
    /// "cmd,opt,ctl,fn"
    pub fn read(s: &str) -> Option<Keys> { let v: Vec<u64> = s.split(',').map(|k| match k { "cmd" => CMD, "opt" => OPT, "ctl" => CTL, "fn" => FN, _ => 0 }).collect(); (v.len() == 4).then(|| Keys { ctrl: v[0], alt: v[1], win: v[2], extra: v[3] }) }
}
pub static KEYS: RwLock<Keys> = RwLock::new(PLAIN);
#[derive(Clone, Debug)]
pub enum Ev {
    /// kind as macOS counts them; place from the upper left corner, in points
    Mouse { win: usize, kind: u32, x: f64, y: f64, button: i64, clicks: i64, dx: f64, dy: f64, mods: u64, fine: bool },
    Key { win: usize, down: bool, code: u16, text: String, bare: String, mods: u64, again: bool }, Mods { win: usize, code: u16, mods: u64 },
    Close(usize), Size(usize, f64, f64), Move(usize), Focus(usize, bool), Command(usize), Files(usize, Vec<String>, f64, f64), Small(usize, bool),
}
pub static EVENTS: Mutex<VecDeque<Ev>> = Mutex::new(VecDeque::new());
pub fn push(e: Ev) { EVENTS.lock().unwrap().push_back(e); crate::run::wake() }
pub static OPEN: AtomicUsize = AtomicUsize::new(0);
/// Set by AppKit: paints what has changed.
pub static DRAW: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
pub fn draw() { if let Some(f) = DRAW.get() { f() } }
/// From Windows' key numbers to the Mac's.
pub fn mac_key(vk: u32, scan_ext: bool) -> u16 {
    const L: &[(u32, u16)] = &[(0x41, 0), (0x53, 1), (0x44, 2), (0x46, 3), (0x48, 4), (0x47, 5), (0x5a, 6), (0x58, 7), (0x43, 8), (0x56, 9), (0x42, 11), (0x51, 12), (0x57, 13), (0x45, 14), (0x52, 15), (0x59, 16), (0x54, 17), (0x31, 18), (0x32, 19), (0x33, 20), (0x34, 21), (0x36, 22), (0x35, 23), (0xbb, 24), (0x39, 25), (0x37, 26), (0xbd, 27), (0x38, 28), (0x30, 29), (0xdd, 30), (0x4f, 31), (0x55, 32), (0xdb, 33), (0x49, 34), (0x50, 35), (0x0d, 36), (0x4c, 37), (0x4a, 38), (0xde, 39), (0x4b, 40), (0xba, 41), (0xdc, 42), (0xbc, 43), (0xbf, 44), (0x4e, 45), (0x4d, 46), (0xbe, 47), (0x09, 48), (0x20, 49), (0xc0, 50), (0x08, 51), (0x1b, 53), (0x14, 57), (0xa0, 56), (0xa1, 60), (0x10, 56), (0xe2, 10),
        (0x6e, 65), (0x6a, 67), (0x6b, 69), (0x6f, 75), (0x6d, 78), (0x60, 82), (0x61, 83), (0x62, 84), (0x63, 85), (0x64, 86), (0x65, 87), (0x66, 88), (0x67, 89), (0x68, 91), (0x69, 92), (0x74, 96), (0x75, 97), (0x76, 98), (0x72, 99), (0x77, 100), (0x78, 101), (0x7a, 103), (0x79, 109), (0x7b, 111), (0x2d, 114), (0x24, 115), (0x21, 116), (0x2e, 117), (0x73, 118), (0x23, 119), (0x71, 120), (0x22, 121), (0x70, 122), (0x25, 123), (0x27, 124), (0x28, 125), (0x26, 126)];
    if vk == 0x0d && scan_ext { return 76 }
    L.iter().find(|k| k.0 == vk).map_or(0xffff, |k| k.1)
}
/// The signs macOS gives for keys without a letter.
pub fn special(vk: u32) -> Option<char> { Some(match vk { 0x26 => '\u{f700}', 0x28 => '\u{f701}', 0x25 => '\u{f702}', 0x27 => '\u{f703}', 0x70..=0x7b => char::from_u32(0xf704 + vk - 0x70)?, 0x2d => '\u{f727}', 0x2e => '\u{f728}', 0x24 => '\u{f729}', 0x23 => '\u{f72b}', 0x21 => '\u{f72c}', 0x22 => '\u{f72d}', 0x08 => '\u{7f}', 0x0d => '\r', 0x09 => '\t', 0x1b => '\u{1b}', _ => return None }) }
pub struct Look { pub title: String, pub w: f64, pub h: f64, pub at: Option<(f64, f64)>, pub bar: bool, pub close: bool, pub small: bool, pub size: bool, pub float: bool, pub quiet: bool }

#[cfg(not(windows))]
mod sys {
    //! Without a screen: windows are only remembered; `FERRY_PLAY` holds what mouse and keyboard do, `FERRY_SHOT` where pictures go.
    use super::*;
    static WINS: Mutex<Vec<(usize, f64, f64)>> = Mutex::new(vec![]);
    static PLAY: Mutex<Option<VecDeque<String>>> = Mutex::new(None);
    pub fn poke() {} pub fn flat() {} pub fn whole() -> f64 { 1. } pub fn put_mouse(_: f64, _: f64) {}
    pub fn make(l: &Look) -> usize { let id = OPEN.fetch_add(1, Relaxed) + 1; WINS.lock().unwrap().push((id, l.w, l.h)); id }
    pub fn show(w: usize, on: bool, _front: bool) { if on { push(Ev::Focus(w, true)) } }
    pub fn title(_: usize, _: &str) {} pub fn resize(w: usize, a: f64, b: f64) { push(Ev::Size(w, a, b)) } pub fn place(_: usize, _: f64, _: f64) {} pub fn spot(_: usize) -> (f64, f64) { (100., 100.) }
    pub fn close(_: usize) {} pub fn scale(_: usize) -> f64 { std::env::var("FERRY_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(2.) }
    pub fn show_clear(w: usize, px: &tiny_skia::Pixmap) { show_pixels(w, px) }
    pub fn show_pixels(w: usize, px: &tiny_skia::Pixmap) { if let Ok(p) = std::env::var("FERRY_SHOT") { let _ = px.save_png(format!("{p}-{w}.png")); } }
    pub fn size() -> (f64, f64, f64, f64) { (1440., 900., 1440., 875.) }
    pub fn menu(_: usize, _: &[Entry]) {} pub fn popup(_: usize, _: f64, _: f64, _: &[Entry]) -> usize { 0 }
    pub fn cursor(_: u32, _: bool) {} pub fn clip() -> Option<String> { CLIP.lock().unwrap().clone() } pub fn set_clip(s: &str) { *CLIP.lock().unwrap() = Some(s.into()) } static CLIP: Mutex<Option<String>> = Mutex::new(None);
    pub fn ask_color(_: [f64; 4]) -> Option<[f64; 4]> { None } pub fn clip_count() -> u32 { 1 } pub fn clip_all() -> (Option<String>, Option<Vec<u8>>, Vec<String>) { (clip(), None, vec![]) } pub fn set_clip_all(t: Option<&str>, _: Option<tiny_skia::Pixmap>, _: &[String]) { *CLIP.lock().unwrap() = t.map(str::to_string) }
    pub fn mouse() -> (f64, f64) { (0., 0.) } pub fn alert(t: &str, m: &str, b: &[String]) -> usize { println!("alert: {t} / {m} / {}", b.join(", ")); 0 } pub fn files(_: bool, _: bool, _: bool, _: &str) -> Vec<String> { vec![] } pub fn open(s: &str) -> bool { println!("open: {s}"); true }
    pub fn beep() {} pub fn full(_: usize, _: bool) {} pub fn minimize(_: usize) {} pub fn zoom(_: usize) {} pub fn grab(_: bool) {} pub fn handle(w: usize) -> usize { w } pub fn drag(_: usize) {}
    pub fn events() -> bool {
        let mut p = PLAY.lock().unwrap();
        let p = p.get_or_insert_with(|| std::env::var("FERRY_PLAY").unwrap_or_default().split(';').filter(|s| !s.is_empty()).map(String::from).collect());
        let Some(w) = WINS.lock().unwrap().first().map(|w| w.0) else { return false };
        let Some(s) = p.pop_front() else { return false };
        let v: Vec<&str> = s.split(' ').collect(); let n = |i: usize| v.get(i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.);
        match v[0] {
            "click" => for kind in [5, 1, 2] { push(Ev::Mouse { win: w, kind, x: n(1), y: n(2), button: 0, clicks: 1, dx: 0., dy: 0., mods: 0, fine: false }) }, "drag" => for kind in [1, 6, 2] { push(Ev::Mouse { win: w, kind, x: if kind == 1 { n(1) } else { n(3) }, y: if kind == 1 { n(2) } else { n(4) }, button: 0, clicks: 1, dx: 0., dy: 0., mods: 0, fine: false }) },
            "type" => for c in s[5..].chars() { for down in [true, false] { push(Ev::Key { win: w, down, code: mac_key(c.to_ascii_uppercase() as u32, false), text: c.to_string(), bare: c.to_string(), mods: 0, again: false }) } },
            "key" => { let vk = n(1) as u32; let mods = n(2) as u64; for down in [true, false] { let t = special(vk).unwrap_or((vk as u8 as char).to_ascii_lowercase()).to_string(); push(Ev::Key { win: w, down, code: mac_key(vk, false), text: t.clone(), bare: t, mods, again: false }) } }
            "size" => push(Ev::Size(w, n(1), n(2))), "close" => push(Ev::Close(w)), "wait" => if n(1) > 1. { p.push_front(format!("wait {}", n(1) - 1.)); std::thread::sleep(std::time::Duration::from_millis(10)) }, "quit" => { draw(); crate::stdio::flush(); std::process::exit(0) } _ => {}
        }
        true
    }
    pub fn waits() -> bool { false } pub fn wait(_: f64) {}
}
/// A line of a menu, as the system shows it.
#[derive(Clone, Debug, Default)] pub struct Entry { pub id: usize, pub text: String, pub key: String, pub off: bool, pub on: bool, pub line: bool, pub sub: Vec<Entry> }

#[cfg(windows)]
mod sys {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{DataExchange::*, LibraryLoader::*, Memory::*, Threading::*}, UI::{Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Input::*, Shell::*, WindowsAndMessaging::*}};
    type H = HWND;
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    thread_local! { static CUR: Cell<HCURSOR> = const { Cell::new(std::ptr::null_mut()) }; static MOUSE: Cell<(bool, f64, f64)> = const { Cell::new((false, 0., 0.)) }; static CLICK: Cell<(u32, i32, i32, u32, i64)> = const { Cell::new((0, 0, 0, 0, 0)) }; static BACK: RefCell<HashMap<usize, (i32, i32, Vec<u32>)>> = RefCell::new(HashMap::new()); static FULL: RefCell<HashMap<usize, (i32, WINDOWPLACEMENT)>> = RefCell::new(HashMap::new()); static LIMBO: Cell<bool> = const { Cell::new(false) }; }
    static UI: AtomicUsize = AtomicUsize::new(0); static LAST: AtomicUsize = AtomicUsize::new(0); static WINDOWS_KEY: AtomicUsize = AtomicUsize::new(0); static GRAB: AtomicUsize = AtomicUsize::new(0);
    static FLAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    /// From now on a point is a pixel, for programs that don't know fine screens.
    pub fn flat() { if FLAT.swap(true, Relaxed) { return } let l: Vec<usize> = crate::appkit::heights(); for (h, w, t) in l.chunks(3).map(|c| (c[0], c[1], c[2])) { resize(h, w as f64, t as f64) } }
    pub fn whole() -> f64 { if FLAT.load(Relaxed) { 1. } else { unsafe { GetDpiForSystem().max(96) as f64 / 96. } } }
    pub fn put_mouse(x: f64, y: f64) { let z = whole(); unsafe { SetCursorPos((x * z) as i32, (y * z) as i32); } }
    fn k(h: H) -> f64 { if FLAT.load(Relaxed) { return 1. } unsafe { GetDpiForWindow(h).max(96) as f64 / 96. } }
    pub fn scale(h: usize) -> f64 { k(h as H) } pub fn handle(h: usize) -> usize { h }
    pub fn poke() { let t = UI.load(Relaxed); if t != 0 { unsafe { PostThreadMessageW(t as u32, WM_NULL, 0, 0); } } }
    pub fn waits() -> bool { UI.load(Relaxed) != 0 }
    pub fn wait(t: f64) { unsafe { MsgWaitForMultipleObjectsEx(0, std::ptr::null(), (t * 1000.).ceil().min(3.6e6) as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE); } }
    pub fn events() -> bool { if !waits() { return false } let mut any = false; unsafe { let mut m: MSG = std::mem::zeroed(); let mut n = 0; while n < 200 && PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 { n += 1; if m.message != WM_NULL { any = true } DispatchMessageW(&m); } } any }
    /// Shift, Ctrl and the others as the Mac would say it.
    fn mods() -> u64 { unsafe { let d = |v: u16| GetKeyState(v as i32) < 0; let q = *KEYS.read().unwrap(); let mut m = 0; let gr = d(VK_RMENU) && d(VK_LCONTROL) && altgr(); if d(VK_SHIFT) { m |= SHIFT } if GetKeyState(VK_CAPITAL as i32) & 1 != 0 { m |= CAPS } if d(VK_LCONTROL) && !gr { m |= q.ctrl } if d(VK_RCONTROL) || d(VK_APPS) { m |= q.extra } if (d(VK_LMENU) || d(VK_RMENU)) && !gr { m |= q.alt } if WINDOWS_KEY.load(Relaxed) != 0 { m |= q.win } m } }
    /// Whether the right Alt key writes letters on this keyboard layout.
    fn altgr() -> bool { static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *A.get_or_init(|| unsafe { (33u16..256).any(|c| { let r = VkKeyScanW(c); r != -1 && r >> 8 & 6 == 6 }) }) }
    unsafe extern "system" fn hook(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
        if n == 0 { let e = &*(lp as *const KBDLLHOOKSTRUCT); let (f, vk) = (GetForegroundWindow(), e.vkCode as u16); let mut pid = 0; GetWindowThreadProcessId(f, &mut pid);
            if pid == GetCurrentProcessId() && (vk == VK_LWIN || vk == VK_RWIN) { let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN; WINDOWS_KEY.store(down as usize, Relaxed); PostMessageW(f, WM_APP + 7, down as usize, 0); return 1 }
            if vk == VK_LWIN || vk == VK_RWIN { WINDOWS_KEY.store(0, Relaxed) }
        }
        CallNextHookEx(std::ptr::null_mut(), n, wp, lp)
    } }
    fn begin() { unsafe {
        if UI.swap(GetCurrentThreadId() as usize, Relaxed) != 0 { return }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let i = GetModuleHandleW(std::ptr::null()); let n = w("SimpleOS.Mac");
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS | CS_OWNDC, lpfnWndProc: Some(proc), hInstance: i, lpszClassName: n.as_ptr(), hIcon: LoadIconW(i, 1 as *const u16), ..std::mem::zeroed() };
        RegisterClassExW(&c);
        CUR.with(|c| c.set(LoadCursorW(std::ptr::null_mut(), IDC_ARROW)));
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), i, 0);
    } }
    fn style(l: &Look) -> (u32, u32) { let mut s = if l.bar { WS_CAPTION | WS_SYSMENU } else { WS_POPUP }; if l.small { s |= WS_MINIMIZEBOX } if l.size { s |= WS_THICKFRAME | WS_MAXIMIZEBOX } (s | WS_CLIPCHILDREN, if l.float { WS_EX_TOPMOST } else { 0 } | if l.quiet { WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW } else { 0 }) }
    fn note(s: &str) { if std::env::var_os("FERRY_EVENTS").is_some() { eprintln!("window: {s}") } }
    pub fn make(l: &Look) -> usize { unsafe {
        note(&format!("make {} x {} at {:?} bar {} size {}", l.w, l.h, l.at, l.bar, l.size)); begin(); OPEN.fetch_add(1, Relaxed);
        let (s, e) = style(l); let t = w(&l.title); let n = w("SimpleOS.Mac");
        let h = CreateWindowExW(e, n.as_ptr(), t.as_ptr(), s, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
        let d = std::env::var("FERRY_DARK").is_ok_and(|v| v == "1") as i32; DwmSetWindowAttribute(h, 20, &d as *const i32 as *const _, 4);
        LIMBO.with(|x| x.set(true)); resize(h as usize, l.w, l.h); if let Some((x, y)) = l.at { place(h as usize, x, y) } LIMBO.with(|x| x.set(false));
        DragAcceptFiles(h, 1); if let Ok(a) = std::env::var("FERRY_APP") { let a = GlobalAddAtomW(w(a.trim_end_matches(['\\', '/'])).as_ptr()); if a != 0 { SetPropW(h, w("SimpleOS.App").as_ptr(), a as usize as _); } }
        h as usize
    } }
    pub fn show(h: usize, on: bool, front: bool) { unsafe { ShowWindow(h as H, if on { if front { SW_SHOW } else { SW_SHOWNOACTIVATE } } else { SW_HIDE }); if on && front { SetForegroundWindow(h as H); SetFocus(h as H); } } }
    pub fn title(h: usize, t: &str) { let t = w(t); unsafe { SetWindowTextW(h as H, t.as_ptr()); } }
    pub fn resize(h: usize, a: f64, b: f64) { note(&format!("resize {a} x {b}")); unsafe { let h = h as H; let z = k(h); let mut r = RECT { left: 0, top: 0, right: (a * z).round() as i32, bottom: (b * z).round() as i32 }; AdjustWindowRectExForDpi(&mut r, GetWindowLongW(h, GWL_STYLE) as u32, (!GetMenu(h).is_null()) as i32, GetWindowLongW(h, GWL_EXSTYLE) as u32, GetDpiForWindow(h)); let (mut w, mut t) = (r.right - r.left, r.bottom - r.top); if let Some(a) = room(h) { w = w.min(a.right - a.left + 16); t = t.min(a.bottom - a.top + 8) } SetWindowPos(h, std::ptr::null_mut(), 0, 0, w, t, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); if !GetMenu(h).is_null() { let mut c: RECT = std::mem::zeroed(); GetClientRect(h, &mut c); let miss = (b * z).round() as i32 - c.bottom; if miss > 0 && miss < 200 && t == r.bottom - r.top { SetWindowPos(h, std::ptr::null_mut(), 0, 0, w, t + miss, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); } } keep_in(h); } }
    /// Where a window with a bar of its own may be: like the Mac, never with its bar out of reach.
    unsafe fn room(h: H) -> Option<RECT> { unsafe { let s = GetWindowLongW(h, GWL_STYLE) as u32; if s & WS_CAPTION != WS_CAPTION || s & WS_THICKFRAME == 0 { return None } let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; (GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) != 0).then_some(m.rcWork) } }
    unsafe fn keep_in(h: H) { unsafe { let s = GetWindowLongW(h, GWL_STYLE) as u32; if s & WS_CAPTION != WS_CAPTION { return } let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) == 0 { return } let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); if r.top < m.rcWork.top { SetWindowPos(h, std::ptr::null_mut(), r.left, m.rcWork.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } } }
    /// Where the content begins, from the upper left corner of the main screen.
    pub fn place(h: usize, x: f64, y: f64) { unsafe { let h = h as H; let z = k(h); let (mut p, mut r) = (POINT { x: 0, y: 0 }, std::mem::zeroed()); ClientToScreen(h, &mut p); GetWindowRect(h, &mut r); SetWindowPos(h, std::ptr::null_mut(), (x * z) as i32 - (p.x - r.left), (y * z) as i32 - (p.y - r.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); keep_in(h); } }
    pub fn spot(h: usize) -> (f64, f64) { unsafe { let mut p = POINT { x: 0, y: 0 }; ClientToScreen(h as H, &mut p); let z = k(h as H); (p.x as f64 / z, p.y as f64 / z) } }
    pub fn close(h: usize) { unsafe { DestroyWindow(h as H); } BACK.with(|b| b.borrow_mut().remove(&h)); }
    pub fn minimize(h: usize) { unsafe { ShowWindow(h as H, SW_MINIMIZE); } } pub fn zoom(h: usize) { note("zoom"); unsafe { ShowWindow(h as H, if IsZoomed(h as H) != 0 { SW_RESTORE } else { SW_MAXIMIZE }); } } pub fn drag(h: usize) { unsafe { ReleaseCapture(); PostMessageW(h as H, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0); } }
    pub fn full(h: usize, on: bool) { note(&format!("full {on} {}", crate::fall::here())); unsafe { let hw = h as H; let had = FULL.with(|f| f.borrow_mut().remove(&h)); if let Some((s, p)) = had { SetWindowLongW(hw, GWL_STYLE, s); SetWindowPlacement(hw, &p); SetWindowPos(hw, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED); } if on { let mut p: WINDOWPLACEMENT = std::mem::zeroed(); p.length = size_of::<WINDOWPLACEMENT>() as u32; GetWindowPlacement(hw, &mut p); let s = GetWindowLongW(hw, GWL_STYLE); FULL.with(|f| f.borrow_mut().insert(h, (s, p))); let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(MonitorFromWindow(hw, MONITOR_DEFAULTTONEAREST), &mut m); let r = m.rcMonitor; SetWindowLongW(hw, GWL_STYLE, s & !((WS_CAPTION | WS_THICKFRAME) as i32)); SetWindowPos(hw, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED); } } }
    /// The whole main screen, and the part beside bars.
    pub fn size() -> (f64, f64, f64, f64) { unsafe { begin(); let z = whole(); let mut r: RECT = std::mem::zeroed(); SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0); (GetSystemMetrics(SM_CXSCREEN) as f64 / z, GetSystemMetrics(SM_CYSCREEN) as f64 / z, (r.right - r.left) as f64 / z, (r.bottom - r.top) as f64 / z) } }
    /// A window that is see-through in places.
    pub fn show_clear(h: usize, px: &tiny_skia::Pixmap) { unsafe {
        let h = h as H; let e = GetWindowLongW(h, GWL_EXSTYLE) as u32; if e & WS_EX_LAYERED == 0 { SetWindowLongW(h, GWL_EXSTYLE, (e | WS_EX_LAYERED) as i32); }
        let (a, c) = (px.width() as i32, px.height() as i32); let d = CreateCompatibleDC(std::ptr::null_mut()); let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32; i.bmiHeader.biWidth = a; i.bmiHeader.biHeight = -c; i.bmiHeader.biPlanes = 1; i.bmiHeader.biBitCount = 32;
        let mut p = std::ptr::null_mut(); let b = CreateDIBSection(d, &i, DIB_RGB_COLORS, &mut p, std::ptr::null_mut(), 0); if b.is_null() || p.is_null() { DeleteDC(d); return }
        for (o, c) in std::slice::from_raw_parts_mut(p as *mut u32, (a * c) as usize).iter_mut().zip(px.data().chunks_exact(4)) { *o = (c[3] as u32) << 24 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32 }
        let old = SelectObject(d, b); let (s, z) = (SIZE { cx: a, cy: c }, POINT { x: 0, y: 0 }); let f = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        UpdateLayeredWindow(h, std::ptr::null_mut(), std::ptr::null(), &s, d, &z, 0, &f, ULW_ALPHA); SelectObject(d, old); DeleteObject(b); DeleteDC(d);
    } }
    pub fn show_pixels(h: usize, px: &tiny_skia::Pixmap) { let v: Vec<u32> = px.data().chunks_exact(4).map(|c| (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect(); BACK.with(|b| b.borrow_mut().insert(h, (px.width() as i32, px.height() as i32, v))); unsafe { let d = GetDC(h as H); paint(h, d); ReleaseDC(h as H, d); } }
    fn paint(h: usize, d: HDC) { BACK.with(|b| if let Some((a, c, v)) = b.borrow().get(&h) { unsafe { let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32; i.bmiHeader.biWidth = *a; i.bmiHeader.biHeight = -*c; i.bmiHeader.biPlanes = 1; i.bmiHeader.biBitCount = 32; SetDIBitsToDevice(d, 0, 0, *a as u32, *c as u32, 0, 0, 0, *c as u32, v.as_ptr() as *const _, &i, DIB_RGB_COLORS); } }) }
    fn build(l: &[Entry], pop: bool) -> HMENU { unsafe { let m = if pop { CreatePopupMenu() } else { CreateMenu() }; for e in l { if e.line { AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null()); continue } let t = w(&if e.key.is_empty() { e.text.clone() } else { format!("{}\t{}", e.text, e.key) }); let f = if e.off { MF_GRAYED } else { 0 } | if e.on { MF_CHECKED } else { 0 }; if e.sub.is_empty() { AppendMenuW(m, MF_STRING | f, e.id, t.as_ptr()); } else { AppendMenuW(m, MF_POPUP | f, build(&e.sub, true) as usize, t.as_ptr()); } } m } }
    /// The program's menus. SimpleOS reads them for its own bar; without it they stand in the window.
    pub fn menu(h: usize, l: &[Entry]) { unsafe { let h = h as H; let n = w("SimpleOS.Menu"); let m = build(l, false); let old = GetPropW(h, n.as_ptr()); if std::env::var_os("FERRY_BAR").is_some() { SetPropW(h, n.as_ptr(), m); if !old.is_null() { DestroyMenu(old); } } else if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION { let o = GetMenu(h); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); let at = spot(h as usize); LIMBO.with(|x| x.set(true)); SetMenu(h, m); if o.is_null() { let z = k(h); resize(h as usize, r.right as f64 / z, r.bottom as f64 / z); place(h as usize, at.0, at.1) } else { DestroyMenu(o); } LIMBO.with(|x| x.set(false)) } } }
    pub fn start() { begin() }
    /// The same at a place of the screen, in pixels.
    pub fn popup_at(h: usize, x: i32, y: i32, l: &[Entry]) -> usize { unsafe { let m = build(l, true); let r = TrackPopupMenuEx(m, TPM_RETURNCMD | TPM_NONOTIFY, x, y, h as H, std::ptr::null()); DestroyMenu(m); r as usize } }
    pub fn popup(h: usize, x: f64, y: f64, l: &[Entry]) -> usize { unsafe { let m = build(l, true); let z = k(h as H); let mut p = POINT { x: (x * z) as i32, y: (y * z) as i32 }; ClientToScreen(h as H, &mut p); let r = TrackPopupMenuEx(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, h as H, std::ptr::null()); DestroyMenu(m); r as usize } }
    pub fn cursor(n: u32, hide: bool) { unsafe { let id = match n { 1 => IDC_IBEAM, 2 => IDC_CROSS, 3 => IDC_HAND, 4 => IDC_SIZEWE, 5 => IDC_SIZENS, 6 => IDC_SIZEALL, 7 => IDC_NO, _ => IDC_ARROW }; let c = if hide { std::ptr::null_mut() } else { LoadCursorW(std::ptr::null_mut(), id) }; CUR.with(|x| x.set(c)); SetCursor(c); } }
    pub fn grab(on: bool) { unsafe { let h = LAST.load(Relaxed) as H; GRAB.store(on as usize, Relaxed); if on { let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: 0, hwndTarget: h }; RegisterRawInputDevices(&d, 1, size_of::<RAWINPUTDEVICE>() as u32); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); MapWindowPoints(h, std::ptr::null_mut(), &mut r as *mut RECT as *mut POINT, 2); let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2); r = RECT { left: x, top: y, right: x + 1, bottom: y + 1 }; ClipCursor(&r); } else { ClipCursor(std::ptr::null()); } } }
    pub fn mouse() -> (f64, f64) { unsafe { let mut p: POINT = std::mem::zeroed(); GetCursorPos(&mut p); let z = whole(); (p.x as f64 / z, p.y as f64 / z) } }
    pub fn beep() { #[link(name = "user32")] unsafe extern "system" { fn MessageBeep(k: u32) -> i32; } unsafe { MessageBeep(0); } }
    pub fn clip() -> Option<String> { unsafe { if OpenClipboard(std::ptr::null_mut()) == 0 { return None } let h = GetClipboardData(13); let r = (!h.is_null()).then(|| { let p = GlobalLock(h) as *const u16; let n = (0..).take_while(|i| *p.add(*i) != 0).count(); let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).replace("\r\n", "\n"); GlobalUnlock(h); s }); CloseClipboard(); r } }
    /// Windows' own window to choose a color.
    pub fn ask_color(now: [f64; 4]) -> Option<[f64; 4]> { use windows_sys::Win32::UI::Controls::Dialogs::*; static MINE: Mutex<[u32; 16]> = Mutex::new([0xffffff; 16]); unsafe { let mut m = *MINE.lock().unwrap(); let b = |v: f64| (v.clamp(0., 1.) * 255.).round() as u32; let mut c: CHOOSECOLORW = std::mem::zeroed(); c.lStructSize = size_of::<CHOOSECOLORW>() as u32; c.hwndOwner = GetActiveWindow(); c.rgbResult = b(now[0]) | b(now[1]) << 8 | b(now[2]) << 16; c.lpCustColors = m.as_mut_ptr(); c.Flags = CC_RGBINIT | CC_FULLOPEN; let y = ChooseColorW(&mut c) != 0; *MINE.lock().unwrap() = m; let k = c.rgbResult; y.then(|| [(k & 255) as f64 / 255., (k >> 8 & 255) as f64 / 255., (k >> 16 & 255) as f64 / 255., 1.]) } }
    pub fn clip_count() -> u32 { #[link(name = "user32")] unsafe extern "system" { fn GetClipboardSequenceNumber() -> u32; } unsafe { GetClipboardSequenceNumber() } }
    fn png_kind() -> u32 { unsafe { RegisterClipboardFormatW(w("PNG").as_ptr()) } }
    /// Text, picture (as PNG) and files (as paths of a Mac) that lie on the clipboard.
    pub fn clip_all() -> (Option<String>, Option<Vec<u8>>, Vec<String>) { let t = clip(); unsafe { if OpenClipboard(std::ptr::null_mut()) == 0 { return (t, None, vec![]) }
        let take = |f: u32| -> Option<Vec<u8>> { let h = GetClipboardData(f); if h.is_null() { return None } let p = GlobalLock(h) as *const u8; if p.is_null() { return None } let v = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec(); GlobalUnlock(h); Some(v) };
        let p = take(png_kind()).filter(|d| d.starts_with(b"\x89PNG")).or_else(|| take(8).and_then(|d| from_dib(&d)));
        let h = GetClipboardData(15) as HDROP; let f = if h.is_null() { vec![] } else { (0..DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0)).map(|i| { let mut b = [0u16; 1024]; let k = DragQueryFileW(h, i, b.as_mut_ptr(), 1024); crate::path::mac(std::path::Path::new(&String::from_utf16_lossy(&b[..k as usize]))) }).collect() };
        CloseClipboard(); (t, p, f) } }
    fn from_dib(d: &[u8]) -> Option<Vec<u8>> { let u = |i: usize| d.get(i..i + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap())); let (head, wide, high) = (u(0)? as usize, u(4)?, u(8)?); let bits = u16::from_le_bytes(d.get(14..16)?.try_into().unwrap()) as usize; let how = u(16)?; if !matches!(bits, 24 | 32) || !matches!(how, 0 | 3) || wide <= 0 || high == 0 || wide > 20000 || high.unsigned_abs() > 20000 { return None }
        let at = head + if how == 3 && head == 40 { 12 } else { 0 }; let (wd, hi) = (wide as usize, high.unsigned_abs() as usize); let line = (wd * bits / 8 + 3) & !3; let mut p = tiny_skia::Pixmap::new(wide as u32, hi as u32)?;
        for y in 0..hi { let row = d.get(at + line * if high > 0 { hi - 1 - y } else { y }..)?; for x in 0..wd { let c = row.get(x * bits / 8..x * bits / 8 + 3)?; let k = (y * wd + x) * 4; p.data_mut()[k..k + 4].copy_from_slice(&[c[2], c[1], c[0], 255]) } } p.encode_png().ok() }
    pub fn set_clip_all(t: Option<&str>, p: Option<tiny_skia::Pixmap>, files: &[String]) { unsafe { if OpenClipboard(std::ptr::null_mut()) == 0 { return } EmptyClipboard();
        let give = |f: u32, v: &[u8]| { let h = GlobalAlloc(GMEM_MOVEABLE, v.len().max(1)); if h.is_null() { return } std::ptr::copy_nonoverlapping(v.as_ptr(), GlobalLock(h) as *mut u8, v.len()); GlobalUnlock(h); SetClipboardData(f, h); }; let wide = |s: &str| w(s).into_iter().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        if let Some(t) = t { give(13, &wide(&t.replace("\r\n", "\n").replace('\n', "\r\n"))) }
        if let Some(p) = p { if let Ok(d) = p.encode_png() { give(png_kind(), &d) } let (x, y) = (p.width(), p.height()); let mut d: Vec<u8> = [40, x, y].iter().flat_map(|v| v.to_le_bytes()).collect(); d.extend([1, 0, 32, 0]); d.extend([0u8; 24]); for l in p.pixels().chunks(x as usize).rev() { for c in l { let a = 255 - c.alpha(); d.extend([c.blue() + a, c.green() + a, c.red() + a, 255]) } } give(8, &d) }
        if !files.is_empty() { let mut d = vec![20u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]; for f in files { d.extend(wide(f)) } d.extend([0, 0]); give(15, &d) }
        CloseClipboard(); } }
    pub fn set_clip(s: &str) { unsafe { if OpenClipboard(std::ptr::null_mut()) == 0 { return } EmptyClipboard(); let v = w(&s.replace('\n', "\r\n")); let h = GlobalAlloc(GMEM_MOVEABLE, v.len() * 2); std::ptr::copy_nonoverlapping(v.as_ptr(), GlobalLock(h) as *mut u16, v.len()); GlobalUnlock(h); SetClipboardData(13, h); CloseClipboard(); } }
    /// A question with the program's own buttons; gives which one was pressed.
    pub fn alert(t: &str, m: &str, b: &[String]) -> usize { unsafe { use windows_sys::Win32::UI::WindowsAndMessaging::*; let f = match b.len() { 0 | 1 => MB_OK, 2 => MB_OKCANCEL, _ => MB_YESNOCANCEL }; let names = if b.len() > 1 { format!("\n\n{}", b.iter().enumerate().map(|(i, x)| format!("{} = {x}", match (b.len(), i) { (2, 0) => "OK", (2, _) => "Cancel", (_, 0) => "Yes", (_, 1) => "No", _ => "Cancel" })).collect::<Vec<_>>().join("\n")) } else { String::new() }; let r = MessageBoxW(GetActiveWindow(), w(&format!("{t}\n\n{m}{names}")).as_ptr(), w(&crate::system::app_name()).as_ptr(), f | MB_ICONINFORMATION); match r { IDCANCEL => b.len().saturating_sub(1), IDNO => 1, _ => 0 } } }
    pub fn files(save: bool, many: bool, dirs: bool, name: &str) -> Vec<String> { unsafe {
        let _ = dirs; let mut b = vec![0u16; 32768]; for (i, c) in name.encode_utf16().enumerate() { b[i] = c }
        let mut o: OPENFILENAMEW = std::mem::zeroed(); o.lStructSize = size_of::<OPENFILENAMEW>() as u32; o.hwndOwner = GetActiveWindow(); o.lpstrFile = b.as_mut_ptr(); o.nMaxFile = b.len() as u32; o.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST } | if many { OFN_ALLOWMULTISELECT } else { 0 };
        if (if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) }) == 0 { return vec![] }
        let p: Vec<String> = b.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
        let p = if p.len() > 1 { p[1..].iter().map(|f| format!("{}\\{f}", p[0])).collect() } else { p };
        p.iter().map(|p| crate::path::mac(std::path::Path::new(p))).collect()
    } }
    pub fn open(s: &str) -> bool { let t = if s.starts_with('/') || s.starts_with("file:") { crate::path::host(&crate::system::url_path(s)).to_string_lossy().into_owned() } else if s.starts_with("http://") || s.starts_with("https://") || s.starts_with("mailto:") { s.into() } else { return false }; if std::path::Path::new(&t).extension().is_some_and(|e| ["exe", "bat", "cmd", "com", "lnk", "msi", "ps1", "vbs", "js", "scr", "hta"].iter().any(|x| e.eq_ignore_ascii_case(x))) { return false } unsafe { ShellExecuteW(std::ptr::null_mut(), w("open").as_ptr(), w(&t).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) as isize > 32 } }
    fn key(h: H, m: u32, wp: WPARAM, lp: LPARAM) { unsafe {
        let down = m == WM_KEYDOWN || m == WM_SYSKEYDOWN; let mut vk = wp as u32; let (scan, ext) = ((lp >> 16 & 255) as u32, lp >> 24 & 1 != 0);
        if vk == VK_SHIFT as u32 { vk = MapVirtualKeyW(scan, MAPVK_VSC_TO_VK_EX) } if vk == VK_CONTROL as u32 { vk = if ext { VK_RCONTROL } else { VK_LCONTROL } as u32 } if vk == VK_MENU as u32 { vk = if ext { VK_RMENU } else { VK_LMENU } as u32 }
        let md = mods(); let win = h as usize;
        if matches!(vk as u16, VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU | VK_APPS | VK_CAPITAL) { let q = *KEYS.read().unwrap(); let of = |m: u64| match m { CMD => 55, OPT => 58, CTL => 59, _ => 63 }; let code = match vk as u16 { VK_LSHIFT => 56, VK_RSHIFT => 60, VK_CAPITAL => 57, VK_LCONTROL => of(q.ctrl), VK_LMENU | VK_RMENU => of(q.alt), _ => of(q.extra) }; return push(Ev::Mods { win, code, mods: md }) }
        // changing tabs with Ctrl and Tab is the same key on both sides
        let md = if vk == VK_TAB as u32 && md & CMD != 0 && KEYS.read().unwrap().ctrl == CMD { md & !CMD | CTL } else { md };
        let mut st = [0u8; 256]; GetKeyboardState(st.as_mut_ptr());
        let typed = |st: &mut [u8; 256], plain: bool| -> String { if let Some(c) = special(vk) { return c.to_string() } if plain || md & (CMD | CTL | OPT) != 0 { for v in [VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU] { st[v as usize] = 0 } } let mut b = [0u16; 8]; let n = ToUnicodeEx(vk, scan, st.as_ptr(), b.as_mut_ptr(), 8, 4, GetKeyboardLayout(0)); String::from_utf16_lossy(&b[..n.clamp(0, 8) as usize]) };
        let bare = typed(&mut st.clone(), true); let mut text = typed(&mut st, false);
        if md & CTL != 0 && let Some(c) = bare.chars().next().filter(|c| c.is_ascii_alphabetic()) { text = ((c.to_ascii_uppercase() as u8 - 64) as char).to_string() }
        push(Ev::Key { win, down, code: mac_key(vk, ext), text, bare, mods: md | if special(vk).is_some_and(|c| c as u32 > 0xf000) { FN } else { 0 }, again: down && lp >> 30 & 1 != 0 })
    } }
    unsafe extern "system" fn proc(h: H, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
        let win = h as usize; let z = k(h); let at = || ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32);
        let mouse = |kind: u32, b: i64, x: i32, y: i32, c: i64, dx: f64, dy: f64, fine: bool| push(Ev::Mouse { win, kind, x: x as f64 / z, y: y as f64 / z, button: b, clicks: c, dx, dy, mods: mods(), fine });
        match m {
            WM_ERASEBKGND => return 1,
            WM_PAINT => { let mut p: PAINTSTRUCT = std::mem::zeroed(); let d = BeginPaint(h, &mut p); paint(win, d); EndPaint(h, &p); return 0 }
            WM_CLOSE => { push(Ev::Close(win)); return 0 }
            WM_SIZE => { if wp as u32 == SIZE_MINIMIZED { push(Ev::Small(win, true)) } else if !LIMBO.with(|x| x.get()) { push(Ev::Size(win, (lp & 0xffff) as f64 / z, (lp >> 16 & 0xffff) as f64 / z)); if PULLED.load(Relaxed) { if let Some(f) = LIVE.get() { f() } } } return 0 }
            WM_MOVE => { push(Ev::Move(win)); return 0 }
            WM_GETMINMAXINFO => { if let Some((a, b)) = MIN.lock().unwrap().iter().find(|x| x.0 == win).map(|x| x.1) { let i = &mut *(lp as *mut MINMAXINFO); let mut r = RECT { left: 0, top: 0, right: (a * z) as i32, bottom: (b * z) as i32 }; AdjustWindowRectExForDpi(&mut r, GetWindowLongW(h, GWL_STYLE) as u32, 0, 0, GetDpiForWindow(h)); i.ptMinTrackSize = POINT { x: r.right - r.left, y: r.bottom - r.top } } return 0 }
            WM_SETFOCUS => { LAST.store(win, Relaxed); push(Ev::Focus(win, true)); return 0 } WM_KILLFOCUS => { WINDOWS_KEY.store(0, Relaxed); push(Ev::Focus(win, false)); return 0 }
            WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => { SetCursor(CUR.with(|c| c.get())); return 1 }
            WM_MOUSEMOVE => { let (x, y) = at(); let (had, ox, oy) = MOUSE.with(|m| m.replace((true, x as f64, y as f64))); if !had { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } if had && (ox, oy) == (x as f64, y as f64) || GRAB.load(Relaxed) != 0 { return 0 } let kind = if wp & 1 != 0 { 6 } else if wp & 2 != 0 { 7 } else if wp & 0x10 != 0 { 27 } else { 5 }; mouse(kind, if kind == 7 { 1 } else if kind == 27 { 2 } else { 0 }, x, y, 0, if had { (x as f64 - ox) / z } else { 0. }, if had { (y as f64 - oy) / z } else { 0. }, false); return 0 }
            WM_INPUT => { let mut r: RAWINPUT = std::mem::zeroed(); let mut n = size_of::<RAWINPUT>() as u32; if GRAB.load(Relaxed) != 0 && GetRawInputData(lp as HRAWINPUT, RID_INPUT, &mut r as *mut RAWINPUT as *mut _, &mut n, size_of::<RAWINPUTHEADER>() as u32) != u32::MAX && r.header.dwType == RIM_TYPEMOUSE { let q = r.data.mouse; if q.usFlags & 1 == 0 && (q.lLastX, q.lLastY) != (0, 0) { let (_, x, y) = MOUSE.with(|m| m.get()); let b = GetKeyState(VK_LBUTTON as i32) < 0; mouse(if b { 6 } else { 5 }, 0, x as i32, y as i32, 0, q.lLastX as f64, q.lLastY as f64, true) } } }
            0x2a3 => { MOUSE.with(|m| m.set((false, 0., 0.))); mouse(9, 0, -1, -1, 0, 0., 0., false); return 0 }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONDBLCLK | WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => { let (x, y) = at(); SetCapture(h); let b = match m { WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => 0, WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => 1, WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => 2, _ => 2 + (wp >> 16) as u32 }; let t = GetMessageTime() as u32; let l = CLICK.with(|c| c.get()); let n = if l.0 == b && (l.1 - x).abs() < 5 && (l.2 - y).abs() < 5 && t.wrapping_sub(l.3) <= GetDoubleClickTime() { l.4 + 1 } else { 1 }; CLICK.with(|c| c.set((b, x, y, t, n))); mouse(match b { 0 => 1, 1 => 3, _ => 25 }, b as i64, x, y, n, 0., 0., false); return 0 }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => { let (x, y) = at(); if wp & 0x13 == 0 { ReleaseCapture(); } let (kind, b) = match m { WM_LBUTTONUP => (2, 0), WM_RBUTTONUP => (4, 1), WM_MBUTTONUP => (26, 2), _ => (26, 2 + (wp >> 16) as i64) }; mouse(kind, b, x, y, CLICK.with(|c| c.get().4), 0., 0., false); return 0 }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => { let d = (wp >> 16) as i16 as f64 / 120.; let mut p = POINT { x: at().0, y: at().1 }; ScreenToClient(h, &mut p); let side = m == WM_MOUSEHWHEEL; mouse(22, 0, p.x, p.y, 0, if side { -d * 3. } else { 0. }, if side { 0. } else { d * 3. }, d.fract() != 0.); return 0 }
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP => { if m == WM_SYSKEYDOWN && wp == VK_F4 as usize { push(Ev::Close(win)); return 0 } key(h, m, wp, lp); return 0 }
            WM_SYSCHAR | WM_CHAR | WM_DEADCHAR | WM_SYSDEADCHAR => return 0, WM_MENUCHAR => return (1 << 16) as LRESULT, WM_SYSCOMMAND if wp & 0xfff0 == SC_KEYMENU as usize => return 0,
            m if m == WM_APP + 7 => { let q = KEYS.read().unwrap().win; push(Ev::Mods { win, code: match q { CMD => 55, OPT => 58, CTL => 59, _ => 63 }, mods: mods() }); return 0 }
            WM_COMMAND => { push(Ev::Command(wp & 0xffff)); return 0 }
            WM_INITMENU => { if let Some(f) = LIVE.get() { f() } }
            WM_DROPFILES => { let d = wp as HDROP; let n = DragQueryFileW(d, u32::MAX, std::ptr::null_mut(), 0); let v = (0..n).map(|i| { let mut b = [0u16; 1024]; let k = DragQueryFileW(d, i, b.as_mut_ptr(), 1024); crate::path::mac(std::path::Path::new(&String::from_utf16_lossy(&b[..k as usize]))) }).collect(); let mut p: POINT = std::mem::zeroed(); DragQueryPoint(d, &mut p); DragFinish(d); push(Ev::Files(win, v, p.x as f64 / z, p.y as f64 / z)); return 0 }
            WM_DPICHANGED => { let r = &*(lp as *const RECT); SetWindowPos(h, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); return 0 }
            WM_ENTERSIZEMOVE => { PULLED.store(true, Relaxed); SetTimer(h, 1, 15, None); } WM_EXITSIZEMOVE => { PULLED.store(false, Relaxed); KillTimer(h, 1); } WM_TIMER => { if let Some(f) = LIVE.get() { f() } return 0 }
            _ => {}
        }
        DefWindowProcW(h, m, wp, lp)
    } }
}
pub use sys::*;
/// Something the person has to know although there is no window.
pub fn say(t: &str) { eprintln!("{t}"); #[cfg(windows)] if std::env::var_os("FERRY_KEYS").is_some() { use windows_sys::Win32::UI::WindowsAndMessaging::*; let w: Vec<u16> = t.encode_utf16().chain([0]).collect(); let n: Vec<u16> = "Mac App".encode_utf16().chain([0]).collect(); unsafe { MessageBoxW(std::ptr::null_mut(), w.as_ptr(), n.as_ptr(), MB_OK | MB_ICONINFORMATION); } } }
/// The smallest size of a window's content.
pub static MIN: Mutex<Vec<(usize, (f64, f64))>> = Mutex::new(vec![]);
/// Called while Windows itself goes through a loop, as when a window is made larger.
/// While someone pulls at a window. Sizes the app itself chooses wait for the next round.
static PULLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static LIVE: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
