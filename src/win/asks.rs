//! When an app wants a file, Windows opens its own dialog. That one is made see-through and goes on waiting; our Finder
//! comes up in its place, and what is chosen there is written into it, as if somebody had typed it. The app never
//! notices, and Windows checks the file as always. Dialogs to save under a name stay what they are.
use super::*;
use crate::views::finder::ask::{endings, Ask, Wish, SIZE};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The dialogs that nobody sees now, and how they were
static HELD: Mutex<Vec<(isize, i32)>> = Mutex::new(vec![]);
fn held() -> std::sync::MutexGuard<'static, Vec<(isize, i32)>> { HELD.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn hidden(h: HWND) -> bool { held().iter().any(|x| x.0 == h.0 as isize) }
/// The dialog that waits behind this window: itself, or one that belongs to it.
pub fn behind(h: HWND) -> Option<isize> {
    let l: Vec<isize> = held().iter().map(|x| x.0).collect();
    l.into_iter().find(|d| *d == h.0 as isize || unsafe { GetWindow(hw(*d), GW_OWNER) }.is_ok_and(|o| o == h))
}
fn hide(h: HWND) -> bool {
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        let n = ex | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as i32;
        SetWindowLongW(h, GWL_EXSTYLE, n);
        // an app that runs as administrator can't be touched: its dialog stays in sight
        if GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as i32 == 0 || SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).is_err() { SetWindowLongW(h, GWL_EXSTYLE, ex); return false }
        held().push((h.0 as isize, ex));
        true
    }
}
fn show(h: isize) {
    let mut l = held();
    let Some(n) = l.iter().position(|x| x.0 == h) else { return };
    let (_, ex) = l.remove(n);
    drop(l);
    unsafe {
        if !IsWindow(Some(hw(h))).as_bool() { return }
        let _ = SetLayeredWindowAttributes(hw(h), COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongW(hw(h), GWL_EXSTYLE, ex);
        let _ = windows::Win32::Graphics::Gdi::RedrawWindow(Some(hw(h)), None, None, windows::Win32::Graphics::Gdi::RDW_INVALIDATE | windows::Win32::Graphics::Gdi::RDW_ALLCHILDREN | windows::Win32::Graphics::Gdi::RDW_FRAME);
    }
}
/// Nothing may stay hidden when SimpleOS goes.
pub fn release() { let l: Vec<isize> = held().iter().map(|x| x.0).collect(); for h in l { show(h) } }
fn send(h: HWND, m: u32, w: usize, l: isize) -> Option<usize> {
    let mut r = 0usize;
    unsafe { (SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 400, Some(&mut r)).0 != 0).then_some(r) }
}
fn text(h: HWND) -> String {
    let n = send(h, WM_GETTEXTLENGTH, 0, 0).unwrap_or(0).min(8000);
    let mut b = vec![0u16; n + 2];
    let k = send(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize).unwrap_or(0).min(b.len());
    String::from_utf16_lossy(&b[..k])
}
fn kids(h: HWND) -> Vec<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) }; TRUE }
    let mut v: Vec<HWND> = vec![];
    unsafe { let _ = EnumChildWindows(Some(h), Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}
/// The field for the name of the file, and whether folders are wanted. None for any other kind of dialog.
fn field(h: HWND) -> Option<(HWND, bool)> {
    unsafe {
        // files: a box with the names used before, number 1148; folders: a plain field, 1152
        if let Ok(c) = GetDlgItem(Some(h), 1148) {
            if apps::class(c) == "Edit" { return Some((c, false)) }
            return kids(c).into_iter().find(|k| apps::class(*k) == "Edit").map(|e| (e, false))
        }
        let e = GetDlgItem(Some(h), 1152).ok()?;
        (apps::class(e) == "Edit" && kids(h).iter().any(|k| apps::class(*k) == "DUIViewWndClassName")).then_some((e, true))
    }
}
/// The kinds of files it takes, as the chosen line of its list says.
fn takes(h: HWND) -> Vec<String> {
    let Ok(c) = (unsafe { GetDlgItem(Some(h), 1136) }) else { return vec![] };
    let Some(n) = send(c, CB_GETCURSEL, 0, 0).filter(|n| *n < 500) else { return vec![] };
    let len = send(c, CB_GETLBTEXTLEN, n, 0).unwrap_or(0).min(20_000);
    let mut b = vec![0u16; len + 2];
    let k = send(c, CB_GETLBTEXT, n, b.as_mut_ptr() as isize).unwrap_or(0).min(b.len());
    endings(&String::from_utf16_lossy(&b[..k]))
}
/// The folder it opened in, if its address says so.
fn place(h: HWND) -> Option<String> {
    let t = kids(h).into_iter().filter(|k| apps::class(*k) == "ToolbarWindow32").map(text).find(|t| t.contains(": "))?;
    let p = t.split_once(": ")?.1.trim().to_string();
    if std::path::Path::new(&p).is_dir() { return Some(p) }
    crate::plat::known(&p)
}
/// Whether more than one may be chosen: only the list itself knows.
fn several(h: HWND) -> Option<bool> {
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let c = a.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(BSTR::from("UIItemsView"))).ok()?;
        let l = a.ElementFromHandle(h).ok()?.FindFirst(TreeScope_Descendants, &c).ok()?;
        let p: IUIAutomationSelectionPattern = l.GetCurrentPatternAs(UIA_SelectionPatternId).ok()?;
        Some(p.CurrentCanSelectMultiple().ok()?.as_bool())
    }
}
/// A dialog came up: is it one that asks for a file? Called for every dialog, on the thread that hears of windows.
pub fn came(h: HWND, tx: Tx) {
    let h = h.0 as isize;
    std::thread::spawn(move || {
        let w = hw(h);
        let Some((_, folder)) = (0..15).find_map(|n| { if n > 0 { std::thread::sleep(Duration::from_millis(8)) } field(w) }) else { return };
        if hidden(w) || !hide(w) { return }
        let wish = Wish { dialog: h, title: text(w), ends: if folder { vec![] } else { takes(w) }, folder, many: false, start: place(w) };
        tx.send(Upd::Asked(wish));
        shellio::com();
        // its list is there a little later
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(150));
            if !unsafe { IsWindow(Some(hw(h))) }.as_bool() { return }
            if let Some(m) = several(hw(h)) { if m { tx.send(Upd::AskMany(h)) } return }
        }
    });
}
/// Hands over what was chosen; nothing for Cancel.
fn answer(d: isize, l: Vec<String>, tx: Tx) {
    std::thread::spawn(move || {
        let h = hw(d);
        let owner = unsafe { GetWindow(h, GW_OWNER) }.map_or(0, |o| o.0 as isize);
        let id = if l.is_empty() { 2 } else { 1 };
        if let (false, Some((e, _))) = (l.is_empty(), field(h)) {
            let t = if l.len() == 1 { l[0].clone() } else { l.iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join(" ") };
            let t: Vec<u16> = t.encode_utf16().chain([0]).collect();
            send(e, WM_SETTEXT, 0, t.as_ptr() as isize);
        }
        let b = unsafe { GetDlgItem(Some(h), id) }.unwrap_or_default();
        let _ = unsafe { PostMessageW(Some(h), WM_COMMAND, WPARAM(id as usize), LPARAM(b.0 as isize)) };
        for _ in 0..60 {
            std::thread::sleep(Duration::from_millis(25));
            if !unsafe { IsWindow(Some(h)).as_bool() && IsWindowVisible(h).as_bool() } { held().retain(|x| x.0 != d); return tx.send(Upd::AskDone(owner)) }
        }
        // it has something to say, or didn't take it: then it has to be seen
        show(d);
        tx.send(Upd::AskDone(d))
    });
}
impl Shell {
    pub(super) fn asked(&mut self, w: Wish) {
        let d = w.dialog;
        if self.setup || self.panes.iter().any(|p| !p.dying && matches!(p.v, V::Ask(_))) { return show(d) }
        // in the middle of the window that asks, as far as the screen goes
        let owner = unsafe { GetWindow(hw(d), GW_OWNER) }.ok().filter(|o| !o.is_invalid() && unsafe { IsWindowVisible(*o).as_bool() && !IsIconic(*o).as_bool() });
        let o = apps::frame(owner.unwrap_or(hw(d)));
        let (cx, cy) = ((o.left + o.right) / 2, (o.top + o.bottom) / 2);
        let m = screens().into_iter().find(|m| cx >= m.x && cx < m.x + m.w && cy >= m.y && cy < m.y + m.h).unwrap_or(self.home);
        let k = m.s;
        let (dw, dh) = (((SIZE.0 + 2. * M) * k) as i32, ((SIZE.1 + 2. * M) * k) as i32);
        let e = (M * k) as i32;
        let bar = if m == self.home { (self.cx.th.bar_h * k) as i32 } else { 0 };
        let x = (cx - dw / 2).min(m.x + m.w - dw + e - 4).max(m.x - e + 4);
        let y = (cy - dh / 2).min(m.y + m.h - dh + e - 4).max(m.y + bar - e + 4);
        class(w!("SimpleShell.ask"));
        let title = w.title.clone();
        let made = self.on(m, |s| s.add(V::Ask(Box::new(Ask::new(w))), w!("SimpleShell.ask"), &title, (x, y, dw, dh), WS_EX_TOOLWINDOW, false));
        match made { Some(id) => { self.frame(self.panes.len() - 1); self.focus(id) } None => show(d) }
    }
    pub(super) fn ask_many(&mut self, d: isize) { for p in &mut self.panes { if let V::Ask(a) = &mut p.v { if a.wish.dialog == d { a.wish.many = true } } } }
    /// Someone went to the app that waits, or to the dialog itself: ours comes to the front, as it is what has to be answered.
    pub(super) fn ask_front(&mut self, d: isize) { if let Some(id) = self.panes.iter().find(|p| !p.dying && matches!(&p.v, V::Ask(a) if a.wish.dialog == d)).map(|p| p.s.hwnd.0 as isize) { self.focus(id) } }
    /// Looks after the sheets: hands over what was decided, and goes when the app went.
    pub(super) fn ask_tick(&mut self) {
        if held().is_empty() { return }
        let mut l = vec![];
        for p in &mut self.panes {
            let V::Ask(a) = &mut p.v else { continue };
            if p.dying { continue }
            let there = unsafe { IsWindow(Some(hw(a.wish.dialog))).as_bool() && IsWindowVisible(hw(a.wish.dialog)).as_bool() };
            if !there { held().retain(|x| x.0 != a.wish.dialog); p.dying = true } else if let Some(d) = a.done.take() { l.push((a.wish.dialog, d)); p.dying = true }
        }
        for (d, v) in l { answer(d, v, self.tx.clone()) }
        // a dialog without a sheet would wait for ever
        held().retain(|x| unsafe { IsWindow(Some(hw(x.0))) }.as_bool())
    }
}
