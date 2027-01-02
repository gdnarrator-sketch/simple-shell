//! Changes to the Windows desktop itself, each with a way back.
use super::shellio::hs;
use super::sysinfo::reg_dword;
use crate::config;
use serde::{Deserialize, Serialize};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the desktop looked like before we touched it. Written to disk first, so a
/// crash or power cut can still be undone with `simple-shell --restore`.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Before {
    pub work: (i32, i32, i32, i32),
    pub autohide: bool,
    pub wallpaper: String,
    pub apps_light: Option<u32>,
    pub system_light: Option<u32>,
}
fn file() -> std::path::PathBuf {
    config::dir().join("restore.json")
}
const PERS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
fn taskbar_state(set: Option<bool>) -> bool {
    unsafe {
        let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        d.hWnd = super::tray::real().unwrap_or_default();
        let st = SHAppBarMessage(ABM_GETSTATE, &mut d) as u32;
        if let Some(h) = set {
            d.lParam = LPARAM(if h { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize);
            SHAppBarMessage(ABM_SETSTATE, &mut d);
        }
        st & ABS_AUTOHIDE != 0
    }
}
fn bars(f: impl Fn(HWND)) {
    unsafe {
        if let Some(h) = super::tray::real() {
            f(h)
        }
        let mut p = HWND::default();
        while let Ok(h) = FindWindowExW(None, Some(p), w!("Shell_SecondaryTrayWnd"), None) {
            if h.is_invalid() {
                break;
            }
            f(h);
            p = h
        }
    }
}
pub fn work_area() -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), Default::default());
    }
    r
}
pub fn set_work_area(mut r: RECT) {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SPIF_SENDCHANGE);
    }
}
/// Sets the free area without a word to Explorer. It answers the usual announcement by counting for itself, and what it
/// comes up with is the area without our bars. Everybody else is told, and maximized windows are moved along.
pub fn claim_work_area(mut r: RECT) {
    unsafe extern "system" fn all(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize) };
        TRUE
    }
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), Default::default());
        let (mut explorer, mut list) = (0, Vec::<isize>::new());
        if let Some(t) = super::tray::real() {
            GetWindowThreadProcessId(t, Some(&mut explorer));
        }
        let _ = EnumWindows(Some(all), LPARAM(&mut list as *mut _ as isize));
        let me = std::process::id();
        for h in list {
            let h = HWND(h as *mut _);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == explorer && !IsZoomed(h).as_bool() || pid == me || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                continue;
            }
            if pid != explorer {
                let _ = SendMessageTimeoutW(h, WM_SETTINGCHANGE, WPARAM(SPI_SETWORKAREA.0 as usize), LPARAM(0), SMTO_ABORTIFHUNG, 60, None);
            }
            if IsZoomed(h).as_bool() {
                fit(h, r)
            }
        }
    }
}
/// How far the frame of a maximized window hangs over the edges of the room it has.
pub fn lip(h: HWND) -> i32 {
    unsafe {
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 {
            return 0;
        }
        let d = GetDpiForWindow(h).max(96);
        GetSystemMetricsForDpi(SM_CXSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
/// Moves a maximized window that reaches under our bars into the room it has.
fn fit(h: HWND, a: RECT) {
    unsafe {
        let (mut o, l) = (RECT::default(), lip(h));
        let s = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        if l == 0 || GetWindowRect(h, &mut o).is_err() {
            return; // without a frame it is a film or a game in full screen
        }
        if let Some(q) = clear((o.left, o.top, o.right, o.bottom), s, (a.left, a.top, a.right, a.bottom), true, l) {
            let _ = SetWindowPos(h, None, q.0, q.1, q.2 - q.0, q.3 - q.1, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
pub fn wallpaper_path() -> String {
    let mut b = [0u16; 520];
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as *mut _), Default::default());
    }
    String::from_utf16_lossy(&b).trim_end_matches('\0').into()
}
pub fn set_wallpaper(p: &str) {
    let mut v: Vec<u16> = p.encode_utf16().chain([0]).collect();
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(v.as_mut_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}
fn set_dword(k: &str, v: &str, d: u32) {
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &hs(k), &hs(v), REG_DWORD.0, Some(&d as *const _ as *const _), 4);
    }
}
fn announce_theme() {
    unsafe {
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").0 as isize), SMTO_ABORTIFHUNG, 200, None);
    }
}
/// Makes Windows apps follow our light or dark appearance.
pub fn set_dark(d: bool) {
    let v = !d as u32;
    if reg_dword(PERS, "AppsUseLightTheme") == Some(v) {
        return;
    }
    set_dword(PERS, "AppsUseLightTheme", v);
    set_dword(PERS, "SystemUsesLightTheme", v);
    std::thread::spawn(announce_theme);
}
/// True while our changes to the desktop are in effect, including after a crash.
pub fn altered() -> bool {
    file().exists()
}
pub fn save_before() {
    if file().exists() {
        return; // a previous run didn't clean up; its record is the true original
    }
    let r = work_area();
    let b = Before {
        work: (r.left, r.top, r.right, r.bottom),
        autohide: taskbar_state(None),
        wallpaper: wallpaper_path(),
        apps_light: reg_dword(PERS, "AppsUseLightTheme"),
        system_light: reg_dword(PERS, "SystemUsesLightTheme"),
    };
    if let Ok(s) = serde_json::to_string_pretty(&b) {
        let _ = std::fs::write(file(), s);
    }
}
/// True while the taskbar should stay out of sight.
pub static HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Hides one taskbar window for good: not shown, fully transparent, and deaf to the mouse, so
/// it can't flash up when Explorer tries to reveal it.
pub fn conceal(h: HWND) {
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        SetWindowLongW(h, GWL_EXSTYLE, ex | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as i32);
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        let _ = ShowWindow(h, SW_HIDE);
    }
}
fn reveal(h: HWND) {
    unsafe {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        SetWindowLongW(h, GWL_EXSTYLE, ex & !(WS_EX_TRANSPARENT.0 as i32));
        let _ = ShowWindow(h, SW_SHOWNA);
    }
}
pub fn hide_taskbar() {
    HIDDEN.store(true, std::sync::atomic::Ordering::Relaxed);
    // Auto-hide first, so Explorer stops reserving space for a bar nobody can see
    if !taskbar_state(None) {
        taskbar_state(Some(true));
    }
    bars(conceal)
}
pub fn taskbar_hidden() -> bool {
    let ok = std::cell::Cell::new(true);
    bars(|h| {
        if unsafe { IsWindowVisible(h).as_bool() } {
            ok.set(false)
        }
    });
    ok.get()
}
/// Explorer in Windows 11 draws its own style of right-click menu. This per-user switch brings
/// the classic one back, which can be restyled.
pub fn classic_menus(on: bool) {
    let k = "Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
    unsafe {
        if on {
            let v = [0u16];
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &hs(&format!("{k}\\InprocServer32")), None, REG_SZ.0, Some(v.as_ptr() as *const _), 2);
        } else {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &hs(k));
        }
    }
}
pub fn show_taskbar(autohide: bool) {
    HIDDEN.store(false, std::sync::atomic::Ordering::Relaxed);
    bars(reveal);
    taskbar_state(Some(autohide));
}
fn closed_mark() -> std::path::PathBuf {
    config::dir().join("explorer-closed")
}
/// Asks Explorer's desktop to shut down the way Windows itself offers, so it isn't restarted.
pub fn close_explorer() {
    if closed_mark().exists() && super::tray::real().is_none() {
        return;
    }
    if let Some(t) = super::tray::real() {
        if std::fs::write(closed_mark(), "").is_ok() {
            unsafe {
                let _ = PostMessageW(Some(t), WM_USER + 436, WPARAM(0), LPARAM(0));
            }
        }
    }
}
/// Starts Explorer's desktop again, if we closed it.
pub fn open_explorer() {
    if !closed_mark().exists() {
        return;
    }
    if super::tray::real().is_none() {
        let e = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("explorer.exe");
        let _ = std::process::Command::new(e).spawn();
        for _ in 0..80 {
            if super::tray::real().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100))
        }
    }
    let _ = std::fs::remove_file(closed_mark());
}
pub fn desktop_icons(show: bool) {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if let Ok(v) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) {
                if let Ok(i) = FindWindowExW(Some(v), None, w!("SysListView32"), None) {
                    let _ = ShowWindow(i, if l.0 == 1 { SW_SHOWNA } else { SW_HIDE });
                }
            }
        }
        TRUE
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(show as isize));
    }
}
/// Puts the Windows desktop back exactly as it was. Safe to call more than once.
pub fn restore() {
    super::asks::release();
    super::choose::off();
    super::desks::bring_back();
    super::sounds::back();
    super::tray::stop();
    super::perf::stop();
    open_explorer();
    let b: Option<Before> = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok());
    desktop_icons(true);
    let Some(b) = b else {
        show_taskbar(false);
        return;
    };
    show_taskbar(b.autohide);
    let w = b.work;
    if w.2 > w.0 {
        set_work_area(RECT { left: w.0, top: w.1, right: w.2, bottom: w.3 });
    }
    let ours = config::dir().to_string_lossy().to_lowercase();
    if !b.wallpaper.to_lowercase().starts_with(&ours) {
        set_wallpaper(&b.wallpaper)
    }
    for (k, v) in [("AppsUseLightTheme", b.apps_light), ("SystemUsesLightTheme", b.system_light)] {
        match v {
            Some(v) => set_dword(PERS, k, v),
            // it didn't exist before us, so it shouldn't exist after
            None => unsafe {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &hs(PERS), &hs(k));
            },
        }
    }
    announce_theme();
    let _ = std::fs::remove_file(file());
}
pub fn autostart(on: bool) {
    // Explorer holds sign-in apps back for several seconds unless told not to
    let d = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize");
    unsafe {
        if on {
            let v = 0u32;
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, d, w!("StartupDelayInMSec"), REG_DWORD.0, Some(&v as *const _ as *const _), 4);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, d, w!("StartupDelayInMSec"));
        }
    }
    let k = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    unsafe {
        if on {
            if let Ok(e) = std::env::current_exe() {
                let v: Vec<u16> = format!("\"{}\" --startup", e.display()).encode_utf16().chain([0]).collect();
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, k, w!("SimpleShell"), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2);
            }
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, k, w!("SimpleShell"));
        }
    }
}

// ---------------------------------------------------------------- keeping it that way

struct Keep {
    area: Option<RECT>,
    /// Strips on other screens where our bars are
    more: Vec<Box4>,
    hide: bool,
    stop: bool,
}
static KEEP: std::sync::Mutex<Keep> = std::sync::Mutex::new(Keep { area: None, more: vec![], hide: true, stop: false });
/// What the desktop should stay like: taskbar hidden and this area free for windows. `None` lets go.
pub fn keep(area: Option<RECT>) {
    let mut k = KEEP.lock().unwrap();
    k.hide = area.is_some();
    k.area = area;
}
pub fn keep_more(l: Vec<Box4>) { KEEP.lock().unwrap().more = l }
/// Whether windows really leave the room we ask for. None when we don't ask for any.
pub fn room() -> Option<bool> {
    let a = KEEP.lock().unwrap().area?;
    Some(work_area() == a)
}
/// The room we ask for, whether or not Windows has caught up.
pub fn wanted() -> Option<RECT> {
    KEEP.lock().unwrap().area
}
type Box4 = (i32, i32, i32, i32);
/// Where a window has to go so that our bars don't cover it. None if it is fine where it is.
/// `lip` is how far a maximized window's frame hangs over the edges; `big` tells that it is maximized.
/// The Dock may cover a window somebody put there, but not one that fills the screen.
pub fn clear(r: Box4, screen: (i32, i32), a: Box4, big: bool, lip: i32) -> Option<Box4> {
    let (cx, cy) = ((r.0 + r.2) / 2, (r.1 + r.3) / 2);
    if cx < 0 || cy < 0 || cx >= screen.0 || cy >= screen.1 {
        return None; // on another screen, which has no bars of ours
    }
    if big {
        let over = r.0 < a.0 - lip - 2 || r.1 < a.1 - lip - 2 || r.2 > a.2 + lip + 2 || r.3 > a.3 + lip + 2;
        return over.then_some((a.0 - lip, a.1 - lip, a.2 + lip, a.3 + lip));
    }
    if a.1 <= 0 || r.1 >= a.1 {
        return None; // no bar up there, or below it
    }
    let h = r.3 - r.1;
    // as tall as the screen: it takes the room there is
    let bottom = if r.3 >= a.3 { a.3 } else { a.1 + h };
    Some((r.0, a.1, r.2, bottom))
}
#[cfg(test)]
mod clear_tests {
    use super::clear;
    const S: (i32, i32) = (1920, 1080);
    const A: (i32, i32, i32, i32) = (0, 32, 1920, 1000);
    #[test]
    fn windows_stay_clear_of_the_bars() {
        // maximized while Windows had forgotten about our bars
        assert_eq!(clear((-8, -8, 1928, 1088), S, A, true, 8), Some((-8, 24, 1928, 1008)));
        assert_eq!(clear((-8, 24, 1928, 1008), S, A, true, 8), None);
        // a program without a frame that maximizes to the free area by itself
        assert_eq!(clear((0, 32, 1920, 1000), S, A, true, 0), None);
        // opened at the very top, and as big as the whole screen
        assert_eq!(clear((100, 0, 900, 600), S, A, false, 0), Some((100, 32, 900, 632)));
        assert_eq!(clear((0, 0, 1920, 1080), S, A, false, 0), Some((0, 32, 1920, 1000)));
        // fine as they are: lower down, reaching under the Dock, on the screen beside this one
        assert_eq!(clear((100, 40, 900, 1060), S, A, false, 0), None);
        assert_eq!(clear((1920, 0, 3840, 1080), S, A, true, 8), None);
    }
}
/// Asks for it from the beginning.
pub fn room_again() {
    EDGES.lock().unwrap().set(None);
    let a = KEEP.lock().unwrap().area;
    if let Some(a) = a {
        EDGES.lock().unwrap().set(Some(a));
        if work_area() != a {
            claim_work_area(a)
        }
    }
}
/// Starts Explorer if it isn't there although nobody asked for that.
pub fn explorer_back() {
    if super::tray::real().is_none() {
        let e = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("explorer.exe");
        let _ = std::process::Command::new(e).spawn();
    }
}
pub fn keeper_stop() {
    KEEP.lock().unwrap().stop = true;
    // the thread holds this while it works, so once we have it nothing is in flight
    let _b = BUSY.lock();
    let mut e = EDGES.lock().unwrap();
    e.set(None);
    e.others(&[])
}
/// Our bars, told to Explorer the way Windows means it: it then keeps their room free by itself. Setting the free
/// area behind its back works too, but Explorer takes it back whenever it counts again.
struct Edges {
    /// One unseen window for each side: left, top, right, bottom
    h: [isize; 4],
    at: [Option<(i32, i32, i32, i32)>; 4],
    /// The same for bars on other screens
    far: [(isize, Option<(i32, i32, i32, i32)>); 5],
    /// The Explorer that knows about them
    tray: isize,
}
static EDGES: std::sync::Mutex<Edges> = std::sync::Mutex::new(Edges { h: [0; 4], at: [None; 4], far: [(0, None); 5], tray: 0 });
impl Edges {
    /// Has to run on the thread that reads the windows' messages.
    fn make(&mut self) {
        for h in self.h.iter_mut().chain(self.far.iter_mut().map(|f| &mut f.0)) {
            if *h == 0 {
                *h = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.map_or(0, |h| h.0 as isize)
            }
        }
    }
    fn others(&mut self, l: &[Box4]) {
        if self.tray == 0 { return }
        for (i, f) in self.far.iter_mut().enumerate() {
            let want = l.get(i).copied();
            if want == f.1 || f.0 == 0 { continue }
            unsafe {
                let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: HWND(f.0 as *mut _), uCallbackMessage: WM_APP + 77, uEdge: ABE_TOP, ..Default::default() };
                match want {
                    Some(q) => {
                        if f.1.is_none() { SHAppBarMessage(ABM_NEW, &mut d); }
                        d.rc = RECT { left: q.0, top: q.1, right: q.2, bottom: q.3 };
                        SHAppBarMessage(ABM_SETPOS, &mut d);
                    }
                    None => drop(SHAppBarMessage(ABM_REMOVE, &mut d)),
                }
            }
            f.1 = want
        }
    }
    fn set(&mut self, area: Option<RECT>) {
        let tray = super::tray::real().map_or(0, |h| h.0 as isize);
        if tray != self.tray {
            // a new Explorer has never heard of them
            (self.tray, self.at) = (tray, [None; 4]);
            self.far.iter_mut().for_each(|f| f.1 = None)
        }
        if tray == 0 {
            return;
        }
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let want = area.map_or([None; 4], |a| {
            [(a.left > 0).then_some((0, 0, a.left, h)), (a.top > 0).then_some((0, 0, w, a.top)), (a.right < w).then_some((a.right, 0, w, h)), (a.bottom < h).then_some((0, a.bottom, w, h))]
        });
        for i in 0..4 {
            if want[i] == self.at[i] || self.h[i] == 0 {
                continue;
            }
            unsafe {
                let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: HWND(self.h[i] as *mut _), uCallbackMessage: WM_APP + 77, uEdge: [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM][i], ..Default::default() };
                match want[i] {
                    Some(q) => {
                        if self.at[i].is_none() {
                            let n = SHAppBarMessage(ABM_NEW, &mut d);
                            if std::env::var_os("SS_LOG").is_some() {
                                eprintln!("bar {i} known to Explorer: {n}")
                            }
                        }
                        d.rc = RECT { left: q.0, top: q.1, right: q.2, bottom: q.3 };
                        SHAppBarMessage(ABM_SETPOS, &mut d);
                        if std::env::var_os("SS_LOG").is_some() {
                            eprintln!("bar {i} asked for {q:?} and got {:?}", d.rc)
                        }
                    }
                    None => drop(SHAppBarMessage(ABM_REMOVE, &mut d)),
                }
            }
            self.at[i] = want[i]
        }
    }
}
static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Watches over the taskbar and the work area from a thread of its own. Both involve waiting for
/// Explorer or for every open program, which must never hold up drawing.
pub fn keeper_start() {
    std::thread::spawn(|| {
        use std::time::{Duration, Instant};
        let mut last: Option<RECT> = None;
        let mut again = Instant::now();
        let mut wait = 1u64;
        let mut calm = Instant::now();
        let log = std::env::var_os("SS_LOG").is_some();
        EDGES.lock().unwrap().make();
        loop {
            // Explorer's messages about other bars; there is nothing to answer, but they mustn't pile up
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            {
                let _b = BUSY.lock().unwrap();
                let (area, hide, more) = {
                    let k = KEEP.lock().unwrap();
                    if k.stop {
                        return;
                    }
                    (k.area, k.hide, if k.area.is_some() { k.more.clone() } else { vec![] })
                };
                if hide && !taskbar_hidden() {
                    hide_taskbar()
                }
                { let mut e = EDGES.lock().unwrap(); e.set(area); e.others(&more) }
                if calm.elapsed() > Duration::from_secs(90) {
                    wait = 1
                }
                if let Some(a) = area {
                    if last != Some(a) {
                        // a change we asked for: tell everyone at once
                        last = Some(a);
                        wait = 1;
                        again = Instant::now()
                    }
                    let is = work_area();
                    if is != a && Instant::now() >= again {
                        claim_work_area(a);
                        if log {
                            eprintln!("free area was {},{} {},{} and is {:?} now, next look in {wait} s", is.left, is.top, is.right, is.bottom, work_area())
                        }
                        // Explorer sometimes insists on its own idea; don't fight it every second
                        calm = Instant::now();
                        wait = (wait + 1).min(5);
                        again = Instant::now() + Duration::from_secs(wait)
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(if last.is_none() { 60 } else { 400 }));
        }
    });
}
