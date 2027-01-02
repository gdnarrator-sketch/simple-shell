//! What apps put into the menu bar. Here they become icons of the notification area, which SimpleOS shows in its own bar;
//! a click opens their menu. Shortcuts that work everywhere, and keys that an app presses for somebody, are here as well.
use crate::appkit::inner::*;
use crate::appkit::entries;
use crate::base::*;
use crate::c::{S, T};
use crate::geo::*;
use crate::gfx::{Canvas, Font};
use crate::objc::*;
use crate::screen::{CMD, CTL, Entry, KEYS, OPT, SHIFT};
use crate::{m, msg, run, table};
use std::sync::Mutex;

#[derive(Default)] struct Status { menu: Id, title: String, image: Id, sel: Sel, target: Id, twice: Sel, button: Id, wide: f64, hidden: bool, tip: String, n: usize, seen: (String, Id, bool) }
static ALL: Mutex<Vec<Id>> = Mutex::new(vec![]);
fn st<'a>(o: Id) -> &'a mut Status { own(o) }
/// What it shows: what was given to it, or to the button in it.
fn face(o: Id) -> (String, Id, bool) { let x = st(o); if x.button == 0 { return (x.title.clone(), x.image, x.hidden) } let b = v(x.button); (if b.s.is_empty() { x.title.clone() } else { b.s.clone() }, if b.image != 0 { b.image } else { x.image }, x.hidden || b.hidden) }
/// Looks whether anything up there has changed.
pub(crate) fn fresh() {
    let l = ALL.lock().unwrap().clone();
    for o in l {
        let f = face(o); let x = st(o); if x.n != 0 && x.seen == f { continue }
        if x.n == 0 { static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1); x.n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
        x.seen = f.clone(); if f.2 { sys::gone(x.n); continue }
        let n = sys::side(); let mut c = Canvas::new(n, n, 1.); let n = n as f64;
        let ink = if std::env::var("FERRY_DARK").is_ok_and(|v| v == "1") { [1., 1., 1., 1.] } else { [0.1, 0.1, 0.1, 1.] };
        if f.1 != 0 { let s = own::<Img>(f.1).size; let k = (n / s.0.max(1.)).min(n / s.1.max(1.)); let (w, h) = (s.0 * k, s.1 * k); draw_image(&mut c, f.1, r((n - w) / 2., (n - h) / 2., w, h), Some(ink)) }
        else { let t: String = f.0.chars().take(4).collect(); let mut z = Font::of(n * 0.8, 0.3); let w = z.width(&t); if w > n { z.size *= n / w } let w = z.width(&t); c.words(&t, &z, (n - w) / 2., (n - z.rise() + z.drop()) / 2., ink) }
        let tip = if !x.tip.is_empty() { x.tip.clone() } else { crate::system::app_name() };
        sys::set(x.n, c.px.data(), c.px.width(), &tip)
    }
}
fn open(o: Id) { let x = st(o); let m = x.menu; if m == 0 { return } let d = own::<Menu>(m).delegate; ask(d, "menuWillOpen:", m); let e: Vec<Entry> = entries(m, 1); let n = sys::popup(&e); let i = ITEMS.lock().unwrap().iter().copied().find(|i| own::<Item>(*i).id == n && n != 0); if let Some(i) = i { choose(i) } ask(d, "menuDidClose:", m); }
/// Somebody clicked icon `n`.
fn clicked(n: usize, twice: bool) {
    let Some(o) = ALL.lock().unwrap().iter().copied().find(|o| st(*o).n == n) else { return };
    let x = st(o); if x.menu != 0 { return open(o) }
    if twice && x.twice != 0 { act(x.twice, x.target, o); return }
    if x.button != 0 && v(x.button).sel != 0 { fire(x.button) } else { act(x.sel, x.target, if x.button != 0 { x.button } else { o }); }
}

// ---- shortcuts that work everywhere
struct Hot { n: i32, sign: u64 }
static HOT: Mutex<Vec<Hot>> = Mutex::new(vec![]);
#[derive(Clone, Copy)] struct Ear { n: usize, f: usize, info: usize }
static EARS: Mutex<Vec<(Ear, Vec<(u32, u32)>)>> = Mutex::new(vec![]);
const KEYB: u32 = u32::from_be_bytes(*b"keyb");
#[derive(Default, Clone, Copy)] struct Carb { class: u32, kind: u32, sign: u64 }
extern "sysv64" fn listen(_: usize, f: usize, n: usize, l: *const (u32, u32), info: usize, o: *mut usize) -> i32 {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1); let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let l = (0..n).map(|i| unsafe { *l.add(i) }).collect(); EARS.lock().unwrap().push((Ear { n: k, f, info }, l)); if !o.is_null() { unsafe { *o = k } } 0
}
extern "sysv64" fn deaf(n: usize) -> i32 { EARS.lock().unwrap().retain(|e| e.0.n != n); 0 }
/// Ctrl, Alt, Shift and Win as Windows wants them for the Mac's own.
fn held_by(mods: u64) -> u32 { let k = *KEYS.read().unwrap(); let mut o = 0; for m in [CMD, OPT, CTL] { if mods & m != 0 { o |= if k.ctrl == m { 2 } else if k.alt == m { 1 } else if k.win == m { 8 } else { 2 } } } if mods & SHIFT != 0 { o |= 4 } o }
fn carbon(m: u32) -> u64 { (if m & 0x100 != 0 { CMD } else { 0 }) | (if m & 0x200 != 0 { SHIFT } else { 0 }) | (if m & 0x800 != 0 { OPT } else { 0 }) | (if m & 0x1000 != 0 { CTL } else { 0 }) }
extern "sysv64" fn hot_add(code: u32, mods: u32, sign: u64, _: usize, _: u32, o: *mut usize) -> i32 {
    let n = { let mut h = HOT.lock().unwrap(); let n = h.iter().map(|h| h.n).max().unwrap_or(0) + 1; h.push(Hot { n, sign }); n };
    if !sys::hot(n, code as u16, held_by(carbon(mods))) { HOT.lock().unwrap().retain(|h| h.n != n); return -9878 }
    if !o.is_null() { unsafe { *o = n as usize } } 0
}
extern "sysv64" fn hot_cut(n: usize) -> i32 { HOT.lock().unwrap().retain(|h| h.n != n as i32); sys::cool(n as i32); 0 }
fn pressed(n: i32) {
    let Some(sign) = HOT.lock().unwrap().iter().find(|h| h.n == n).map(|h| h.sign) else { return };
    for kind in [5, 6] {
        let e = put("__CarbonEvent", Carb { class: KEYB, kind, sign });
        let l: Vec<Ear> = EARS.lock().unwrap().iter().rev().filter(|e| e.1.contains(&(KEYB, kind))).map(|e| e.0).collect();
        for x in l { let f: extern "sysv64" fn(usize, Id, usize) -> i32 = unsafe { std::mem::transmute(x.f) }; if f(0, e, x.info) == 0 { break } }
        release(e)
    }
}
extern "sysv64" fn ev_class(e: Id) -> u32 { own::<Carb>(e).class }
extern "sysv64" fn ev_kind(e: Id) -> u32 { own::<Carb>(e).kind }
extern "sysv64" fn ev_part(e: Id, name: u32, _: u32, _: usize, n: usize, got: *mut usize, o: *mut u64) -> i32 { if e == 0 || name != u32::from_be_bytes(*b"----") || n < 8 || o.is_null() { return -9870 } unsafe { *o = own::<Carb>(e).sign; if !got.is_null() { *got = 8 } } 0 }

// ---- keys pressed by an app, for whoever is in front
#[derive(Default, Clone, Copy)] struct Press { code: u16, down: bool, mods: u64, key: bool }
extern "sysv64" fn key_make(_: usize, code: u16, down: bool) -> Id { put("__CGEvent", Press { code, down, mods: 0, key: true }) }
extern "sysv64" fn key_mods(e: Id, m: u64) { if is(e, "__CGEvent") { own::<Press>(e).mods = m } }
extern "sysv64" fn key_post(_: u32, e: Id) { if !is(e, "__CGEvent") { return } let p = *own::<Press>(e); if p.key { sys::send(p.code, p.down, (p.mods & CMD != 0, p.mods & OPT != 0, p.mods & SHIFT != 0, p.mods & CTL != 0)) } }
extern "sysv64" fn key_post_to(_: i32, e: Id) { key_post(0, e) }

pub fn begin() {
    class_with::<Carb>("__CarbonEvent", "NSObject", &[], &[]); class_with::<Press>("__CGEvent", "NSObject", &[], &[]);
    class("NSStatusBarButton", "NSButton", &[m!("setAppearsDisabled:", |s, b: bool| -> () {}), m!("appearsDisabled", |s| -> bool { false })], &[]);
    class_with::<Status>("NSStatusItem", "NSObject", &[m!("autosaveName", |s| -> Id { let n = crate::objc::get_assoc(s, 71); if n != 0 { n } else { let i = ALL.lock().unwrap().iter().position(|x| *x == s).unwrap_or(0); let n = ns(format!("Item-{i}")); crate::objc::set_assoc(s, 71, n, 1); n } }), m!("setAutosaveName:", |s, n: Id| -> () { crate::objc::set_assoc(s, 71, n, 1) }),
        m!("setMenu:", |s, o: Id| -> () { retain(o); st(s).menu = o }), m!("menu", |s| -> Id { st(s).menu }), m!("setTitle:", |s, t: Id| -> () { st(s).title = text(t); menus() }), m!("title", |s| -> Id { ns(st(s).title.clone()) }),
        m!("setAttributedTitle:", |s, t: Id| -> () { st(s).title = if t == 0 { String::new() } else { text(msg![Id; t, "string"]) }; menus() }),
        m!("setImage:", |s, o: Id| -> () { retain(o); st(s).image = o; menus() }), m!("image", |s| -> Id { st(s).image }), m!("setAlternateImage:", |s, o: Id| -> () {}), m!("alternateImage", |s| -> Id { 0 }), m!("setHighlightMode:", |s, b: bool| -> () {}), m!("highlightMode", |s| -> bool { true }),
        m!("setAction:", |s, a: Sel| -> () { st(s).sel = a }), m!("action", |s| -> Sel { st(s).sel }), m!("setDoubleAction:", |s, a: Sel| -> () { st(s).twice = a }), m!("setTarget:", |s, o: Id| -> () { st(s).target = watch(o) }), m!("target", |s| -> Id { st(s).target }), m!("sendActionOn:", |s, n: u64| -> u64 { 0 }),
        m!("button", |s| -> Id { let x = st(s); if x.button == 0 { x.button = msg![Id; msg![Id; named("NSStatusBarButton").unwrap(), "alloc"], "initWithFrame:", r(0., 0., 24., 22.) => Rect]; v(x.button).s.clear() } x.button }),
        m!("setView:", |s, o: Id| -> () { retain(o); st(s).button = 0 }), m!("view", |s| -> Id { 0 }), m!("setLength:", |s, w: f64| -> () { st(s).wide = w }), m!("length", |s| -> f64 { st(s).wide }), m!("setToolTip:", |s, t: Id| -> () { st(s).tip = text(t) }), m!("toolTip", |s| -> Id { ns(st(s).tip.clone()) }),
        m!("setEnabled:", |s, b: bool| -> () {}), m!("isEnabled", |s| -> bool { true }), m!("setVisible:", |s, b: bool| -> () { st(s).hidden = !b; menus() }), m!("isVisible", |s| -> bool { !st(s).hidden }), m!("setAutosaveName:", |s, t: Id| -> () {}), m!("setBehavior:", |s, n: u64| -> () {}),
        m!("popUpStatusItemMenu:", |s, o: Id| -> () { let x = st(s); let old = std::mem::replace(&mut x.menu, o); open(s); st(s).menu = old }), m!("drawStatusBarBackgroundInRect:withHighlight:", |s, q: Rect, b: bool| -> () {}), m!("statusBar", |s| -> Id { the("NSStatusBar") })
    ], &[]);
    class("NSStatusBar", "NSObject", &[m!("statusItemWithLength:", |s, w: f64| -> Id { let o = put("NSStatusItem", Status { wide: w, ..Default::default() }); ALL.lock().unwrap().push(retain(o)); sys::ready(); menus(); autorelease(o) }), m!("removeStatusItem:", |s, o: Id| -> () { let mut l = ALL.lock().unwrap(); if let Some(i) = l.iter().position(|x| *x == o) { l.remove(i); drop(l); sys::gone(st(o).n); release(o) } }), m!("thickness", |s| -> f64 { 22. }), m!("isVertical", |s| -> bool { false })], &[m!("systemStatusBar", |c| -> Id { the("NSStatusBar") })]);
}
/// An app that lives up there has no window, and still goes on.
pub fn any() -> bool { !ALL.lock().unwrap().is_empty() }
pub fn end() { sys::end() }
pub fn all() -> Vec<T> { let _: Option<S> = None; vec![table! {
    "_InstallEventHandler" => listen, "_RemoveEventHandler" => deaf, "_RegisterEventHotKey" => hot_add, "_UnregisterEventHotKey" => hot_cut, "_GetEventClass" => ev_class, "_GetEventKind" => ev_kind, "_GetEventParameter" => ev_part,
    "_CGEventCreateKeyboardEvent" => key_make, "_CGEventSetFlags" => key_mods, "_CGEventPost" => key_post, "_CGEventPostToPid" => key_post_to
}] }

#[cfg(windows)]
mod sys {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};
    static H: AtomicUsize = AtomicUsize::new(0); static THERE: Mutex<Vec<usize>> = Mutex::new(vec![]);
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    unsafe extern "system" fn proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { unsafe { match m {
        m if m == WM_APP + 20 => { match b as u32 & 0xffff { WM_LBUTTONUP | WM_RBUTTONUP => run::later(Box::new(move || clicked(a, false))), WM_LBUTTONDBLCLK => run::later(Box::new(move || clicked(a, true))), _ => {} } 0 }
        WM_HOTKEY => { let n = a as i32; run::later(Box::new(move || pressed(n))); 0 }
        _ => DefWindowProcW(h, m, a, b)
    } } }
    pub fn ready() -> usize { if H.load(Relaxed) == 0 { unsafe { crate::screen::start(); let i = GetModuleHandleW(std::ptr::null()); let n = w("SimpleOS.Mac.Bar"); let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: i, lpszClassName: n.as_ptr(), ..std::mem::zeroed() }; RegisterClassExW(&c); H.store(CreateWindowExW(WS_EX_TOOLWINDOW, n.as_ptr(), n.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), i, std::ptr::null()) as usize, Relaxed) } } H.load(Relaxed) }
    pub fn side() -> u32 { unsafe { GetSystemMetrics(SM_CXSMICON).max(16) as u32 } }
    fn data(n: usize) -> NOTIFYICONDATAW { unsafe { NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: ready() as HWND, uID: n as u32, ..std::mem::zeroed() } } }
    /// `px` holds premultiplied colors, as the canvas has them.
    pub fn set(n: usize, px: &[u8], side: u32, tip: &str) { unsafe {
        let (mut and, mut b) = (vec![0u8; (side as usize).div_ceil(16) * 2 * side as usize], Vec::with_capacity(px.len()));
        for p in px.chunks_exact(4) { let a = p[3] as u32; let f = |v: u8| if a == 0 { 0 } else { (v as u32 * 255 / a).min(255) as u8 }; b.extend([f(p[2]), f(p[1]), f(p[0]), p[3]]) }
        let c = CreateBitmap(side as i32, side as i32, 1, 32, b.as_ptr() as *const _); let m = CreateBitmap(side as i32, side as i32, 1, 1, and.as_mut_ptr() as *const _);
        let i = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: m, hbmColor: c }); DeleteObject(c); DeleteObject(m);
        let mut d = data(n); d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE; d.uCallbackMessage = WM_APP + 20; d.hIcon = i; for (o, c) in d.szTip.iter_mut().zip(tip.encode_utf16().take(127)) { *o = c }
        let mut t = THERE.lock().unwrap(); let new = !t.contains(&n); if Shell_NotifyIconW(if new { NIM_ADD } else { NIM_MODIFY }, &d) != 0 && new { t.push(n) } DestroyIcon(i);
    } }
    /// A note in the corner. An app without an icon beside the clock gets one for as long as the note is up.
    pub fn say(title: &str, body: &str) { let have = THERE.lock().unwrap().first().copied(); let n = have.unwrap_or(9999); if have.is_none() { let side = side(); let mut px = vec![0u8; (side * side * 4) as usize]; for p in px.chunks_exact_mut(4) { p.copy_from_slice(&[10, 132, 255, 255]) } set(n, &px, side, title) }
        let mut d = data(n); d.uFlags = NIF_INFO; d.dwInfoFlags = NIIF_NONE | NIIF_RESPECT_QUIET_TIME; for (o, c) in d.szInfoTitle.iter_mut().zip(title.encode_utf16().take(63)) { *o = c } for (o, c) in d.szInfo.iter_mut().zip(if body.is_empty() { " " } else { body }.encode_utf16().take(255)) { *o = c } unsafe { Shell_NotifyIconW(NIM_MODIFY, &d); } if have.is_none() { std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(8)); run::later(Box::new(move || gone(n))) }); } }
    pub fn gone(n: usize) { let mut t = THERE.lock().unwrap(); if let Some(i) = t.iter().position(|x| *x == n) { t.remove(i); unsafe { Shell_NotifyIconW(NIM_DELETE, &data(n)); } } }
    pub fn end() { if H.load(Relaxed) == 0 { return } let l = THERE.lock().unwrap().clone(); for n in l { gone(n) } }
    pub fn popup(l: &[Entry]) -> usize { unsafe { let h = ready() as HWND; let mut p: POINT = std::mem::zeroed(); GetCursorPos(&mut p); SetForegroundWindow(h); let n = crate::screen::popup_at(h as usize, p.x, p.y, l); PostMessageW(h, WM_NULL, 0, 0); n } }
    /// The key of this keyboard that is the Mac's `code`.
    fn key(code: u16) -> Option<u32> { (8..255).find(|v| crate::screen::mac_key(*v, false) == code && unsafe { MapVirtualKeyW(*v, MAPVK_VK_TO_VSC) } != 0) }
    pub fn hot(n: i32, code: u16, mods: u32) -> bool { let Some(v) = key(code) else { return false }; unsafe { RegisterHotKey(ready() as HWND, n, mods | MOD_NOREPEAT, v) != 0 } }
    pub fn cool(n: i32) { unsafe { UnregisterHotKey(ready() as HWND, n); } }
    /// Command is Ctrl for whoever is in front: those are programs for Windows.
    pub fn send(code: u16, down: bool, (cmd, alt, shift, ctl): (bool, bool, bool, bool)) { let Some(v) = key(code) else { return }; unsafe {
        let one = |v: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, wScan: MapVirtualKeyW(v as u32, MAPVK_VK_TO_VSC) as u16, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } } };
        let held: Vec<u16> = [(cmd || ctl, VK_CONTROL), (alt, VK_MENU), (shift, VK_SHIFT)].iter().filter(|k| k.0).map(|k| k.1).collect();
        // what is held down for it goes along with the key itself, so that nothing stays down
        let mut l: Vec<INPUT> = vec![]; if down { l.extend(held.iter().map(|k| one(*k, false))); l.push(one(v as u16, false)) } else { l.push(one(v as u16, true)); l.extend(held.iter().rev().map(|k| one(*k, true))) }
        SendInput(l.len() as u32, l.as_ptr(), size_of::<INPUT>() as i32);
    } }
}
#[cfg(not(windows))]
mod sys {
    use super::*;
    pub fn ready() -> usize { 0 } pub fn side() -> u32 { 16 } pub fn set(_: usize, _: &[u8], _: u32, _: &str) {} pub fn gone(_: usize) {} pub fn end() {} pub fn say(_: &str, _: &str) {}
    pub fn popup(_: &[Entry]) -> usize { 0 } pub fn hot(_: i32, _: u16, _: u32) -> bool { true } pub fn cool(_: i32) {} pub fn send(_: u16, _: bool, _: (bool, bool, bool, bool)) {}
    #[allow(dead_code)] fn _used() { clicked(0, false); pressed(0); run::later(Box::new(|| {})) }
}
pub fn say(title: &str, body: &str) { sys::say(title, body) }
