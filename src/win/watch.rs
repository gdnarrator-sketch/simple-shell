//! Window tracking (WinEvents) and the low-level keyboard hook, on their own threads.
use super::{apps, Upd};
use crate::sys::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{AppVisibility, IAppVisibility};
use windows::Win32::UI::WindowsAndMessaging::*;

pub static KEYS_ON: AtomicBool = AtomicBool::new(true);
pub static MENU_OPEN: AtomicBool = AtomicBool::new(false);
pub static GAME: AtomicBool = AtomicBool::new(false);
/// Setup is on screen: keys that would reveal Windows underneath are swallowed
pub static SETUP: AtomicBool = AtomicBool::new(false);
pub static SYSMON: AtomicBool = AtomicBool::new(true);
pub static SKIN: AtomicBool = AtomicBool::new(true);
/// Win+A and friends open ours
pub static COMBOS: AtomicBool = AtomicBool::new(true);
/// Ctrl+Q quits the app in front
pub static CTRLQ: AtomicBool = AtomicBool::new(true);
/// Somebody wants to know when a window is dragged
pub static GRABS: AtomicBool = AtomicBool::new(false);
/// All windows are shown side by side: Escape goes back
pub static MISSION: AtomicBool = AtomicBool::new(false);
/// Print Screen is ours
pub static SHOTS: AtomicBool = AtomicBool::new(false);
pub static OSD: AtomicBool = AtomicBool::new(true);
static SWITCHING: AtomicBool = AtomicBool::new(false);
static TX: OnceLock<super::Tx> = OnceLock::new();
static REFRESH: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Debug, PartialEq)]
pub struct Deco {
    pub id: isize,
    pub r: (i32, i32, i32, i32),
    pub title: String,
    pub active: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Hot {
    Launcher,
    /// Windows' own Start has opened; ours takes its place
    Start,
    Spotlight,
    Mission,
    SysMon,
    /// Ctrl+Q
    Quit,
    Switch(bool),
    SwitchEnd,
    Key(crate::ui::Key),
    /// The Windows key with another
    Combo(Combo),
    /// Volume keys: steps, or 0 for mute
    Volume(i8),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Combo {
    Control,
    Notes,
    Search,
    Files,
    Settings,
    Power,
    Desktop,
    Snap(u8),
    Clips,
    Shot,
}
struct State {
    id: apps::Ident,
    last: Option<(Vec<Win>, isize, String, Vec<Item>, bool, Vec<Deco>)>,
    active: isize,
    apps: Arc<Mutex<Arc<Vec<App>>>>,
    margin: i32,
    decos: Vec<isize>,
    /// Knows whether Windows' own Start is open, and since how many looks it is
    start: Option<IAppVisibility>,
    seen: u32,
}
thread_local! { static ST: RefCell<Option<State>> = const { RefCell::new(None) }; }
fn rect(r: RECT) -> (i32, i32, i32, i32) {
    (r.left, r.top, r.right, r.bottom)
}
fn full(h: HWND, c: &str) -> bool {
    // the desktop itself and Windows' own full-screen overlays are not "apps in full screen"
    if matches!(c, "Progman" | "WorkerW" | "" | "#32769" | "Shell_TrayWnd" | "ForegroundStaging" | "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow") || c.starts_with(apps::OWN) {
        return false;
    }
    unsafe {
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut r = RECT::default();
        if !GetMonitorInfoW(m, &mut i).as_bool() || i.dwFlags & 1 == 0 || GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let all = covers(rect(r), rect(i.rcMonitor));
        // With a taskbar or Dock that hides, a maximized window covers everything as well. It still has its frame,
        // which hangs over the edges; Store apps keep theirs in full screen, but then nothing hangs over.
        let framed = GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 && c != "ApplicationFrameWindow";
        let big = IsZoomed(h).as_bool() && (framed || r.left < i.rcMonitor.left && r.right > i.rcMonitor.right);
        all && !big && IsWindowVisible(h).as_bool()
    }
}
fn covers(r: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    r.0 <= b.0 && r.1 <= b.1 && r.2 >= b.2 && r.3 >= b.3
}
fn refresh() {
    ST.with(|s| {
        let mut b = s.borrow_mut();
        let Some(s) = b.as_mut() else { return };
        // Windows' own Start got past us: a program run as administrator was in front, or a key was missed
        let ours = KEYS_ON.load(Relaxed) && !GAME.load(Relaxed) && !SETUP.load(Relaxed);
        if ours && s.start.as_ref().and_then(|v| unsafe { v.IsLauncherVisible() }.ok()).is_some_and(|b| b.as_bool()) {
            // the same key closes it again, wherever the keyboard is; Escape is lost while it slides in
            if matches!(s.seen, 2 | 16 | 32) {
                press(VK_LWIN)
            }
            s.seen += 1;
            REFRESH.store(true, Relaxed)
        } else if std::mem::take(&mut s.seen) > 2 && ours {
            hot(Hot::Start)
        }
        let list = s.apps.lock().unwrap().clone();
        let wins = apps::windows(&mut s.id, &list, s.margin);
        let fg = unsafe { GetForegroundWindow() };
        let c = apps::class(fg);
        let id = fg.0 as isize;
        // Clicking our own bar or panels must not change which app is "active"
        if wins.iter().any(|w| w.id == id) {
            s.active = id
        } else if matches!(c.as_str(), "Progman" | "WorkerW" | "SimpleShell.desktop") || !wins.iter().any(|w| w.id == s.active && !w.min) {
            s.active = 0
        }
        let act = wins.iter().find(|w| w.id == s.active);
        let app = act.map_or("Finder".to_string(), |w| w.app.clone());
        let own = act.map_or(true, |w| w.exe.is_empty());
        let menu = if own { vec![] } else { apps::menu_of(HWND(s.active as *mut _)) };
        let fs = full(fg, &c);
        let mut decos = vec![];
        for w in wins.iter().filter(|w| !w.min && !w.exe.is_empty()) {
            let h = HWND(w.id as *mut _);
            // A window we may not message (elevated apps) could not be controlled from our buttons
            if unsafe { PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0)) }.is_err() {
                continue;
            }
            if let Some(r) = apps::caption(h) {
                decos.push(Deco { id: w.id, r: rect(r), title: w.title.clone(), active: w.id == s.active })
            }
        }
        s.decos = decos.iter().map(|d| d.id).collect();
        let n = (wins, s.active, app, menu, fs, decos);
        if s.last.as_ref() != Some(&n) {
            TX.get().unwrap().send(Upd::Wins { windows: n.0.clone(), active: n.1, app: n.2.clone(), menu: n.3.clone(), full: n.4, decos: n.5.clone() });
            s.last = Some(n)
        }
    })
}
unsafe extern "system" fn on_event(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
    if obj != 0 || h.is_invalid() {
        return;
    }
    if ev == EVENT_OBJECT_SHOW && apps::class(h) == "#32768" {
        // a classic menu, now laid out and sized
        if SKIN.load(Relaxed) && !GAME.load(Relaxed) && !SETUP.load(Relaxed) {
            TX.get().unwrap().send(Upd::MenuUp(h.0 as isize))
        }
        return;
    }
    if ev == EVENT_OBJECT_SHOW && super::desk::HIDDEN.load(Relaxed) && matches!(apps::class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
        // caught before it is ever painted
        super::desk::conceal(h);
        return;
    }
    if ev == EVENT_SYSTEM_MOVESIZESTART {
        if GRABS.load(Relaxed) {
            TX.get().unwrap().send(Upd::Grabbed(h.0 as isize))
        }
        return;
    }
    if ev == EVENT_OBJECT_SHOW && super::silent::ON.load(Relaxed) && super::silent::nuisance(h, unsafe { GetForegroundWindow() }) {
        let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
        return;
    }
    if matches!(ev, EVENT_OBJECT_LOCATIONCHANGE | EVENT_OBJECT_HIDE | EVENT_SYSTEM_MINIMIZESTART | EVENT_OBJECT_DESTROY) {
        // keep title bars glued to their windows without waiting for a full refresh
        let known = ST.with(|s| s.try_borrow().map_or(false, |s| s.as_ref().map_or(false, |s| s.decos.contains(&(h.0 as isize)))));
        if known {
            let r = if ev == EVENT_OBJECT_LOCATIONCHANGE { apps::caption(h).map(rect) } else { None };
            TX.get().unwrap().send(Upd::Deco(h.0 as isize, r));
        }
        if ev == EVENT_OBJECT_LOCATIONCHANGE && known {
            return;
        }
        if ev == EVENT_OBJECT_LOCATIONCHANGE && unsafe { GetForegroundWindow() } != h {
            return;
        }
    }
    REFRESH.store(true, Relaxed);
}
/// Starts window tracking.
pub fn spawn(tx: super::Tx, list: Arc<Mutex<Arc<Vec<App>>>>, margin: i32) {
    let _ = TX.set(tx);
    std::thread::spawn(move || unsafe {
        super::shellio::com();
        ST.with(|s| *s.borrow_mut() = Some(State { id: Default::default(), last: None, active: 0, apps: list, margin, decos: vec![], start: windows::Win32::System::Com::CoCreateInstance(&AppVisibility, None, windows::Win32::System::Com::CLSCTX_ALL).ok(), seen: 0 }));
        let fl = WINEVENT_OUTOFCONTEXT;
        for (a, b) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),  (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)] {
            SetWinEventHook(a, b, None, Some(on_event), 0, 0, fl);
        }
        SetTimer(None, 0, 45, None);
        let mut idle = 0;
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER {
                idle += 1;
                if REFRESH.swap(false, Relaxed) || idle > 44 {
                    idle = 0;
                    refresh()
                }
            }
            DispatchMessageW(&m);
        }
    });
}
fn hot(h: Hot) {
    if let Some(t) = TX.get() {
        t.send(Upd::Hot(h))
    }
}
fn press(v: VIRTUAL_KEY) {
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: f, ..Default::default() } } };
    unsafe {
        SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
    }
}
/// A harmless key press so Windows doesn't treat a lone Win or Alt as "open menu".
fn mask() {
    press(VIRTUAL_KEY(0xE8))
}
unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    static WIN: AtomicBool = AtomicBool::new(false);
    static ALONE: AtomicBool = AtomicBool::new(false);
    let pass = || unsafe { CallNextHookEx(None, code, w, l) };
    if code < 0 {
        return pass();
    }
    let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
    if k.flags.0 & LLKHF_INJECTED.0 != 0 {
        if k.vkCode == 0xE8 {
            HEARD.fetch_add(1, Relaxed);
        }
        // the checks on GitHub have no hands
        static TEST: OnceLock<bool> = OnceLock::new();
        if k.vkCode == 0xE8 || !*TEST.get_or_init(|| std::env::var_os("SS_TEST_KEYS").is_some()) {
            return pass();
        }
    }
    let vk = VIRTUAL_KEY(k.vkCode as u16);
    let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let eat = LRESULT(1);
    // An open menu has no keyboard focus of its own, so its keys are routed here
    if MENU_OPEN.load(Relaxed) {
        use crate::ui::Key;
        let m = match vk { VK_UP => Some(Key::Up), VK_DOWN => Some(Key::Down), VK_LEFT => Some(Key::Left), VK_RIGHT => Some(Key::Right), VK_RETURN => Some(Key::Enter), VK_ESCAPE => Some(Key::Esc), _ => None };
        if let Some(m) = m {
            if down {
                hot(Hot::Key(m))
            }
            return eat;
        }
    }
    if vk == VK_ESCAPE && MISSION.load(Relaxed) {
        if down {
            hot(Hot::Mission)
        }
        return eat;
    }
    let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) } < 0;
    if SETUP.load(Relaxed) {
        let alt = k.flags.0 & LLKHF_ALTDOWN.0 != 0;
        let hide = matches!(vk, VK_LWIN | VK_RWIN) || (vk == VK_TAB && alt) || (vk == VK_ESCAPE && (ctrl || alt)) || (vk == VK_F4 && alt);
        return if hide { eat } else { pass() };
    }
    if vk == VK_ESCAPE && down && ctrl && SYSMON.load(Relaxed) && unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0 {
        hot(Hot::SysMon);
        return eat;
    }
    if OSD.load(Relaxed) && !GAME.load(Relaxed) && matches!(vk, VK_VOLUME_UP | VK_VOLUME_DOWN | VK_VOLUME_MUTE) {
        if down {
            hot(Hot::Volume(match vk { VK_VOLUME_UP => 1, VK_VOLUME_DOWN => -1, _ => 0 }))
        }
        return eat;
    }
    let sw = SWITCHING.load(Relaxed);
    if sw && matches!(vk, VK_LMENU | VK_RMENU | VK_MENU) && !down {
        SWITCHING.store(false, Relaxed);
        mask();
        hot(Hot::SwitchEnd);
        return pass();
    }
    if !KEYS_ON.load(Relaxed) || GAME.load(Relaxed) {
        WIN.store(false, Relaxed);
        return pass();
    }
    // once for each press: holding the keys mustn't close everything that is open
    static HELD: AtomicBool = AtomicBool::new(false);
    if k.vkCode as u8 == b'Q' {
        if !down {
            if HELD.swap(false, Relaxed) {
                return eat;
            }
        } else if HELD.load(Relaxed) {
            return eat;
        } else if ctrl && CTRLQ.load(Relaxed) && !WIN.load(Relaxed) && k.flags.0 & LLKHF_ALTDOWN.0 == 0 && unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } >= 0 {
            HELD.store(true, Relaxed);
            hot(Hot::Quit);
            return eat;
        }
    }
    if vk == VK_SNAPSHOT && SHOTS.load(Relaxed) && !ctrl && k.flags.0 & LLKHF_ALTDOWN.0 == 0 && !WIN.load(Relaxed) {
        if down {
            hot(Hot::Combo(Combo::Shot))
        }
        return eat;
    }
    if matches!(vk, VK_LWIN | VK_RWIN) {
        if down {
            if !WIN.swap(true, Relaxed) {
                ALONE.store(true, Relaxed)
            }
        } else {
            WIN.store(false, Relaxed);
            if ALONE.swap(false, Relaxed) {
                mask();
                hot(Hot::Launcher)
            }
        }
        return pass();
    }
    if down {
        ALONE.store(false, Relaxed)
    }
    if WIN.load(Relaxed) {
        // the up event can be missed across the lock screen, so ask Windows
        if unsafe { (GetAsyncKeyState(VK_LWIN.0 as i32) | GetAsyncKeyState(VK_RWIN.0 as i32)) >= 0 } {
            WIN.store(false, Relaxed);
            return pass();
        }
        let free = !ctrl && unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } >= 0 && k.flags.0 & LLKHF_ALTDOWN.0 == 0;
        if COMBOS.load(Relaxed) && free {
            let c = match k.vkCode as u8 {
                b'A' => Some(Combo::Control),
                b'N' => Some(Combo::Notes),
                b'S' | b'Q' => Some(Combo::Search),
                b'E' => Some(Combo::Files),
                b'I' => Some(Combo::Settings),
                b'X' => Some(Combo::Power),
                b'V' => Some(Combo::Clips),
                b'D' | b'M' => Some(Combo::Desktop),
                0x25..=0x28 => Some(Combo::Snap(k.vkCode as u8 - 0x25)),
                _ => None,
            };
            if let Some(c) = c {
                if down {
                    mask();
                    hot(Hot::Combo(c))
                }
                return eat;
            }
        }
        // Windows' own shortcut for a picture of the screen
        if k.vkCode as u8 == b'S' && SHOTS.load(Relaxed) && !ctrl && k.flags.0 & LLKHF_ALTDOWN.0 == 0 {
            if down {
                mask();
                hot(Hot::Combo(Combo::Shot))
            }
            return eat;
        }
        if matches!(vk, VK_SPACE | VK_TAB) {
            if down {
                mask();
                hot(if vk == VK_SPACE { Hot::Spotlight } else { Hot::Mission })
            }
            return eat;
        }
    }
    let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
    let alt = k.flags.0 & LLKHF_ALTDOWN.0 != 0 || unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0;
    if vk == VK_TAB && alt {
        if down {
            SWITCHING.store(true, Relaxed);
            hot(Hot::Switch(shift))
        }
        return eat;
    }
    if sw && vk == VK_ESCAPE && down {
        SWITCHING.store(false, Relaxed);
        hot(Hot::Key(crate::ui::Key::Esc));
        return eat;
    }
    pass()
}
pub static HOOK: AtomicIsize = AtomicIsize::new(0);
static EAR: AtomicU32 = AtomicU32::new(0);
static HEARD: AtomicU32 = AtomicU32::new(0);
/// Whether we still hear the keyboard. Windows takes the hook away without a word when a computer was very busy once.
pub fn hears() -> bool {
    let n = HEARD.load(Relaxed);
    mask();
    for _ in 0..40 {
        if HEARD.load(Relaxed) != n {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(15))
    }
    false
}
pub fn listen_again() {
    unsafe {
        let _ = UnhookWindowsHookEx(HHOOK(HOOK.swap(0, Relaxed) as *mut _));
        let _ = PostThreadMessageW(EAR.load(Relaxed), WM_QUIT, WPARAM(0), LPARAM(0));
    }
    keyboard()
}
/// Whether the app in front fills the screen for real, asked right now.
pub fn full_now() -> bool {
    let h = unsafe { GetForegroundWindow() };
    full(h, &apps::class(h))
}
pub fn keyboard() {
    std::thread::spawn(|| unsafe {
        EAR.store(windows::Win32::System::Threading::GetCurrentThreadId(), Relaxed);
        let m = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
        if let Ok(h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), Some(m.into()), 0) {
            HOOK.store(h.0 as isize, Relaxed)
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
    });
}
