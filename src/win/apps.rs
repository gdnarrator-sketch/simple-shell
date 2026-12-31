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
        if !IsWindowVisible(h).as_bool() {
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
        let m = GetMenu(h);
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
