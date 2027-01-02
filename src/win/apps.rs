//! Installed apps, open windows, and which app a window belongs to.
use super::shellio::{com, hs};
use crate::sys::*;
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn take(p: PWSTR) -> Option<String> {
    unsafe {
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
/// Everything in the Start menu, Store apps included.
/// Which of ours were got from the App Store.
pub static GOT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
/// The apps that come with SimpleOS.
pub fn own() -> Vec<App> {
    let got = GOT.lock().unwrap().clone();
    crate::sys::APPS.iter().filter(|a| !crate::sys::EXTRAS.contains(&a.0) || got.iter().any(|g| g == a.0)).map(|(k, n)| App { key: (*k).into(), name: (*n).into(), ..Default::default() }).chain(crate::sse::added()).collect()
}
pub fn installed() -> Vec<App> {
    com();
    let mut v: Vec<App> = vec![];
    unsafe {
        if let Ok(f) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) {
            if let Ok(e) = f.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) {
                loop {
                    let mut a = [None];
                    if e.Next(&mut a, None).is_err() {
                        break;
                    }
                    let Some(i) = a[0].take() else { break };
                    let (Some(name), Some(id)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(take), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(take)) else { continue };
                    let exe = i.cast::<IShellItem2>().ok().and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath).ok()).and_then(take).unwrap_or_default();
                    v.push(App { key: id.to_lowercase(), name, path: format!("shell:AppsFolder\\{id}"), exe: exe.to_lowercase() });
                }
            }
        }
    }
    if v.is_empty() {
        start_menu(&mut v)
    }
    let junk = |a: &App| {
        let n = a.name.to_lowercase();
        n == "task manager" || n.starts_with("uninstall") || n.ends_with(" readme") || n.contains("release notes") || [".url", ".chm", ".html", ".htm", ".txt", ".pdf"].iter().any(|x| a.exe.ends_with(x)) || a.key.starts_with("http")
    };
    v.retain(|a| !junk(a));
    for a in &mut v {
        // SimpleOS has a Terminal and Maps of its own
        if matches!(a.name.as_str(), "Terminal" | "Maps") {
            a.name = format!("Windows {}", a.name)
        }
    }
    v.extend(own());
    v.extend(crate::macshelf::all());
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v.dedup_by(|a, b| a.name == b.name && a.exe == b.exe);
    v
}
fn start_menu(v: &mut Vec<App>) {
    let mut st: Vec<std::path::PathBuf> = ["PROGRAMDATA", "APPDATA"].iter().filter_map(|k| std::env::var(k).ok()).map(|p| std::path::Path::new(&p).join("Microsoft\\Windows\\Start Menu\\Programs")).collect();
    while let Some(d) = st.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                st.push(p)
            } else if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("lnk")) {
                let path = p.to_string_lossy().to_string();
                let exe = link_target(&path).unwrap_or_default().to_lowercase();
                v.push(App { key: path.to_lowercase(), name: p.file_stem().unwrap_or_default().to_string_lossy().into(), path, exe })
            }
        }
    }
}
fn link_target(p: &str) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&hs(p), STGM_READ).ok()?;
        let mut b = [0u16; 520];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(String::from_utf16_lossy(&b).trim_end_matches('\0').into())
    }
}
pub fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn title(h: HWND) -> String {
    let mut b = [0u16; 400];
    let n = unsafe { GetWindowTextW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = 1024;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
fn aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = PropVariantToStringAlloc(&v).ok().and_then(take)?;
        (!t.is_empty()).then_some(t)
    }
}
pub fn describe(exe: &str) -> Option<String> {
    unsafe {
        let h = hs(exe);
        let n = GetFileVersionInfoSizeW(&h, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&h, None, n, b.as_mut_ptr() as *mut _).ok()?;
        let (mut p, mut l) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut p, &mut l).as_bool() || l < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(p as *const u16, 2);
        let q = hs(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as *const _, &q, &mut p, &mut l).as_bool() || l < 2 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, l as usize - 1)).trim().to_string();
        (!s.is_empty()).then_some(s)
    }
}
#[derive(Default)]
pub struct Ident {
    by_pid: HashMap<(u32, isize), (String, String, String)>,
}
pub const OWN: &str = "SimpleShell.";
impl Ident {
    /// (key, icon path, display name)
    fn of(&mut self, h: HWND, pid: u32, apps: &[App]) -> (String, String, String) {
        if let Some(v) = self.by_pid.get(&(pid, h.0 as isize)) {
            return v.clone();
        }
        if self.by_pid.len() > 600 {
            self.by_pid.clear()
        }
        // an app for the Mac says itself where it lies; all of them run in the same program of ours
        let mac = unsafe { let a = GetPropW(h, w!("SimpleOS.App")).0 as usize as u16; let mut b = [0u16; 260]; let n = if a == 0 { 0 } else { windows::Win32::System::DataExchange::GlobalGetAtomNameW(a, &mut b) }; String::from_utf16_lossy(&b[..n as usize]) };
        if !mac.is_empty() {
            let name = std::path::Path::new(&mac).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("App".into());
            let v = (format!("mac:{}", mac.to_lowercase()), mac, name);
            self.by_pid.insert((pid, h.0 as isize), v.clone());
            return v
        }
        let exe = exe_of(pid).unwrap_or_default();
        let low = exe.to_lowercase();
        let id = aumid(h).map(|s| s.to_lowercase());
        let hit = id
            .as_ref()
            .and_then(|i| apps.iter().find(|a| &a.key == i))
            // Explorer opens every folder, so a shortcut to one doesn't make its windows that shortcut's
            .or_else(|| low.ends_with("\\explorer.exe").then(|| apps.iter().find(|a| a.key == "microsoft.windows.explorer")).flatten())
            .or_else(|| apps.iter().find(|a| !low.is_empty() && !low.ends_with("\\explorer.exe") && a.exe == low))
            .or_else(|| {
                // launcher stubs (Discord, Spotify…): same file name inside the same app folder
                let f = low.rsplit('\\').next().unwrap_or("");
                apps.iter().find(|a| !f.is_empty() && f != "update.exe" && f != "explorer.exe" && a.exe.rsplit('\\').next() == Some(f))
            });
        let v = match hit {
            Some(a) => (a.key.clone(), a.path.clone(), a.name.clone()),
            None => {
                let stem = std::path::Path::new(&exe.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("App".into());
                (if low.is_empty() { format!("pid{pid}") } else { low }, exe.clone(), describe(&exe).unwrap_or(stem))
            }
        };
        self.by_pid.insert((pid, h.0 as isize), v.clone());
        v
    }
}
pub fn listed(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || super::asks::hidden(h) {
            return false;
        }
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 || (ex & WS_EX_NOACTIVATE.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0) {
            return false;
        }
        if GetWindow(h, GW_OWNER).map_or(false, |o| !o.is_invalid()) && ex & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        let mut c = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4);
        c == 0 && GetWindowTextLengthW(h) > 0
    }
}
/// Visible frame without the invisible resize borders.
pub fn frame(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16).is_err() || r.right <= r.left {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    r
}
/// Open windows in front-to-back order.
pub fn windows(id: &mut Ident, apps: &[App], margin: i32) -> Vec<Win> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize) };
        TRUE
    }
    com();
    let mut hv: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hv as *mut _ as isize));
    }
    let mut out = vec![];
    for n in hv {
        let h = HWND(n as *mut _);
        if !listed(h) {
            continue;
        }
        let c = class(h);
        if matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") {
            continue;
        }
        let mut r = frame(h);
        let min = unsafe { IsIconic(h).as_bool() };
        let (key, exe, app) = if let Some(k) = c.strip_prefix(OWN) {
            if matches!(k, "panel" | "desktop" | "catch") {
                continue;
            }
            // the small box after an update counts as the About window: neither has a place in the Dock
            let k = if matches!(k, "news" | "diag" | "join" | "packing") { "about" } else { k };
            r = RECT { left: r.left + margin, top: r.top + margin, right: r.right - margin, bottom: r.bottom - margin };
            let one = if k == "sse" { crate::sse::OPEN.lock().unwrap().get(&(h.0 as isize)).cloned() } else { None };
            if let Some((k, n)) = one { (k, String::new(), n) } else { (k.to_string(), String::new(), match k { "finder" => "Finder", "settings" => "System Settings", "sysmon" => "System Monitor", "docs" => "Documentation", "maker" => "Theme Maker", "markup" => "Screenshot", "movie" => "Movie", k => crate::sys::APPS.iter().find(|a| a.0 == k).map_or("SimpleOS", |a| a.1) }.to_string()) }
        } else {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            id.of(h, pid, apps)
        };
        out.push(Win { id: n, title: title(h), key, exe, app, min, rect: (r.left, r.top, r.right, r.bottom) })
    }
    out
}
pub fn tidy(s: &str) -> (String, String) {
    let s = s.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&");
    let (a, b) = s.split_once('\t').unwrap_or((&s, ""));
    let k = b.replace("Ctrl+", "⌘").replace("Shift+", "⇧").replace("Alt+", "⌥").replace("Del", "⌦");
    (a.trim().to_string(), k)
}
/// Reads a classic Win32 menu bar so its commands can appear in ours.
pub fn menu_of(h: HWND) -> Vec<Item> {
    fn walk(h: HWND, m: HMENU, depth: u32) -> Vec<Item> {
        let mut v = vec![];
        unsafe {
            for i in 0..GetMenuItemCount(Some(m)).clamp(0, 60) {
                let mut b = [0u16; 200];
                let mut mi = MENUITEMINFOW {
                    cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_STRING | MIIM_ID | MIIM_SUBMENU | MIIM_STATE | MIIM_FTYPE,
                    dwTypeData: PWSTR(b.as_mut_ptr()),
                    cch: 199,
                    ..Default::default()
                };
                if GetMenuItemInfoW(m, i as u32, true, &mut mi).is_err() {
                    continue;
                }
                if mi.fType.0 & MFT_SEPARATOR.0 != 0 {
                    v.push(Item::sep());
                    continue;
                }
                let (l, k) = tidy(&String::from_utf16_lossy(&b[..mi.cch.min(199) as usize]));
                if l.is_empty() {
                    continue;
                }
                let mut it = Item::new(&l, Cmd::MenuCommand(h.0 as isize, mi.wID)).k(&k).on(mi.fState.0 & MFS_CHECKED.0 != 0).dis(mi.fState.0 & 3 != 0);
                if !mi.hSubMenu.is_invalid() {
                    if depth > 3 {
                        continue;
                    }
                    it.sub = walk(h, mi.hSubMenu, depth + 1);
                    it.cmd = None;
                    it.off = it.off || it.sub.is_empty();
                }
                v.push(it)
            }
        }
        v
    }
    unsafe {
        // apps for the Mac say where their menus are, and don't show them in the window
        let m = match GetPropW(h, windows::core::w!("SimpleOS.Menu")) { p if !p.is_invalid() => HMENU(p.0), _ => GetMenu(h) };
        if m.is_invalid() {
            return vec![];
        }
        walk(h, m, 0).into_iter().filter(|i| !i.sub.is_empty()).take(12).collect()
    }
}
/// Title bar rectangle for windows that use the standard Windows caption, else None.
pub fn caption(h: HWND) -> Option<RECT> {
    unsafe {
        let st = GetWindowLongW(h, GWL_STYLE) as u32;
        if st & WS_CAPTION.0 != WS_CAPTION.0 || st & WS_SYSMENU.0 == 0 || IsIconic(h).as_bool() {
            return None;
        }
        let mut t = TITLEBARINFO { cbSize: std::mem::size_of::<TITLEBARINFO>() as u32, ..Default::default() };
        GetTitleBarInfo(h, &mut t).ok()?;
        let f = frame(h);
        let mut o = POINT::default();
        let _ = windows::Win32::Graphics::Gdi::ClientToScreen(h, &mut o);
        let cap = t.rcTitleBar;
        // Apps that draw into the frame (Chromium, Office, Store apps) start their client area at the top.
        if cap.bottom <= cap.top || o.y < cap.bottom - 2 || t.rgstate[0] & 0x8000 != 0 {
            return None;
        }
        let r = RECT { left: f.left, top: f.top, right: f.right, bottom: cap.bottom };
        (r.bottom - r.top >= 18 && r.right - r.left > 140).then_some(r)
    }
}
/// What the row of a window's upper right corner answers when it is asked, from the right edge on: the codes Windows uses
/// for its parts, one every `step` pixels. Gives where the three buttons begin and end, counted from the right edge.
pub fn buttons_in(row: &[u32], step: i32, k: f32) -> Option<(i32, i32)> {
    const CLOSE: u32 = 20;
    let button = |c: u32| matches!(c, 8 | 9 | CLOSE);
    if row.contains(&CLOSE) {
        let (a, b) = (row.iter().position(|c| button(*c))?, row.iter().rposition(|c| button(*c))?);
        return Some((a as i32 * step, (b as i32 + 1) * step))
    }
    // an app that paints its own: they are the piece at the corner that can't be used to drag the window
    let a = row.iter().position(|c| *c == 1)?;
    if a as i32 * step > (12. * k) as i32 { return None }
    let n = row[a..].iter().position(|c| *c != 1)?;
    let w = (n as i32 * step) as f32 / k;
    (row[a + n] == 2 && (78. ..=150.).contains(&w)).then_some((0, (a + n) as i32 * step))
}
/// Where a window that draws its own frame has the buttons to close, zoom and put it away.
pub fn lights(h: HWND) -> Option<RECT> {
    use std::time::Instant;
    struct Known { zoomed: bool, at: Instant, w: i32, found: Option<(i32, i32, i32)> }
    thread_local!(static KNOWN: std::cell::RefCell<std::collections::HashMap<isize, Known>> = Default::default());
    unsafe {
        let st = GetWindowLongW(h, GWL_STYLE) as u32;
        if st & (WS_CAPTION.0 | WS_THICKFRAME.0) == 0 || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() || IsHungAppWindow(h).as_bool() { return None }
        let f = frame(h);
        let zoomed = IsZoomed(h).as_bool();
        let w = f.right - f.left;
        if w < 260 || f.bottom - f.top < 120 { return None }
        let id = h.0 as isize;
        // the buttons keep their distance from the right edge while a window is made wider
        let had = KNOWN.with(|m| m.borrow().get(&id).filter(|x| x.zoomed == zoomed && x.at.elapsed().as_millis() < if x.found.is_none() { 4000 } else if x.w == w { 20_000 } else { 700 }).map(|x| x.found));
        let found = had.unwrap_or_else(|| {
            let k = windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96) as f32 / 96.;
            let one = |h: HWND, x: i32, y: i32| {
                let mut r = 0usize;
                let l = LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as i32 as isize);
                if SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), l, SMTO_ABORTIFHUNG | SMTO_BLOCK, 40, Some(&mut r)).0 == 0 { u32::MAX } else { r as i32 as u32 }
            };
            // Explorer, Terminal and their like have a window of its own for the buttons inside of the large one
            let ask = |x: i32, y: i32| {
                let mut at = h;
                for _ in 0..6 {
                    let mut p = POINT { x, y };
                    let _ = windows::Win32::Graphics::Gdi::ScreenToClient(at, &mut p);
                    let c = ChildWindowFromPointEx(at, p, CWP_SKIPINVISIBLE);
                    if c.is_invalid() || c == at { break }
                    at = c
                }
                while at != h && !at.is_invalid() {
                    let a = one(at, x, y);
                    if matches!(a, 2 | 8 | 9 | 20) { return a }
                    at = GetParent(at).unwrap_or_default()
                }
                one(h, x, y)
            };
            let step = (4. * k) as i32;
            let y = f.top + (13. * k) as i32;
            // nothing is asked of an app that doesn't answer
            if ask(f.right - step, y) == u32::MAX { return None }
            let row: Vec<u32> = (0..(270. * k) as i32 / step).map(|i| ask(f.right - 1 - i * step - step / 2, y)).collect();
            let (a, b) = buttons_in(&row, step, k)?;
            let mid = f.right - (a + b) / 2;
            let own = row.contains(&20);
            let same = |c: u32| if own { matches!(c, 8 | 9 | 20) } else { c == 1 };
            let mut low = y;
            if own { while low < f.top + (56. * k) as i32 && same(ask(mid, low)) { low += step } } else { low = f.top + (32. * k) as i32 }
            Some((a, b, (low - f.top).clamp((22. * k) as i32, (56. * k) as i32)))
        });
        if had.is_none() {
            KNOWN.with(|m| {
                let mut m = m.borrow_mut();
                if m.len() > 60 { m.retain(|_, x| x.at.elapsed().as_secs() < 60) }
                m.insert(id, Known { zoomed, at: Instant::now(), w, found })
            });
        }
        let (a, b, low) = found?;
        Some(RECT { left: f.right - b, top: f.top, right: f.right - a, bottom: f.top + low })
    }
}
/// The bar we draw for a window: over all of its own, or only over its buttons.
pub fn crown(h: HWND) -> Option<(RECT, bool)> { if super::asks::hidden(h) { return None } caption(h).map(|r| (r, false)).or_else(|| lights(h).map(|r| (r, true))) }
#[cfg(test)]
mod corner {
    #[test]
    fn buttons_are_found_by_their_answers() {
        use super::buttons_in as b;
        // a browser: the edge, three buttons of 46, then room to drag, then tabs
        let row: Vec<u32> = [vec![11; 1], vec![20; 11], vec![9; 12], vec![8; 11], vec![2; 6], vec![1; 26]].concat();
        assert_eq!(b(&row, 4, 1.), Some((4, 140)));
        // an app with its own: 112 points of page, then what drags the window
        assert_eq!(b(&[vec![14; 1], vec![1; 28], vec![2; 30]].concat(), 4, 1.), Some((0, 116)));
        // nothing but page, or too much of it, or no answer
        assert_eq!(b(&vec![1; 60], 4, 1.), None);
        assert_eq!(b(&[vec![1; 45], vec![2; 15]].concat(), 4, 1.), None);
        assert_eq!(b(&vec![0; 60], 4, 1.), None);
    }
}
