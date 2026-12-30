//! What opens at sign-in, SimpleOS's own entry among the installed apps, and the way out.
use super::shellio::hs;
use super::update::{elevated, wait_for};
use crate::config::dir;
use crate::sys::StartApp;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where Windows remembers what was switched off in Task Manager or Settings.
const SAID: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";

fn blob(root: HKEY, key: &str, name: &str) -> Option<Vec<u8>> {
    let mut b = vec![0u8; 64];
    let mut n = b.len() as u32;
    unsafe { RegGetValueW(root, &hs(key), &hs(name), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.ok().ok()?;
    b.truncate(n as usize);
    Some(b)
}
/// An even first byte means it may start.
fn allowed(root: HKEY, list: &str, name: &str) -> bool {
    blob(root, &format!("{SAID}\\{list}"), name).is_none_or(|b| b.first().is_none_or(|x| x % 2 == 0))
}
pub fn list() -> Vec<StartApp> {
    let mut v = vec![];
    for (tag, root, key, said) in [("me|Run", HKEY_CURRENT_USER, RUN, "Run"), ("pc|Run", HKEY_LOCAL_MACHINE, RUN, "Run"), ("pc|Run32", HKEY_LOCAL_MACHINE, RUN32, "Run32")] {
        for (n, c) in super::shield::values(root, key) {
            if n == "SimpleShell" {
                continue;
            }
            let exe = super::shield::program(&c).to_string_lossy().into_owned();
            v.push(StartApp { id: format!("{tag}|{n}"), on: allowed(root, said, &n), name: n, exe, pc: tag.starts_with("pc") })
        }
    }
    for (tag, root, base) in [("me", HKEY_CURRENT_USER, "APPDATA"), ("pc", HKEY_LOCAL_MACHINE, "PROGRAMDATA")] {
        let Some(d) = std::env::var_os(base).map(|d| PathBuf::from(d).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")) else { continue };
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.to_lowercase().ends_with(".ini") {
                continue;
            }
            let name = e.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
            v.push(StartApp { id: format!("{tag}|StartupFolder|{n}"), on: allowed(root, "StartupFolder", &n), name, exe: e.path().to_string_lossy().into(), pc: tag == "pc" })
        }
    }
    v.sort_by_key(|s| s.name.to_lowercase());
    v
}
/// Lets an app open at sign-in, or takes that back. Only an entry made here is ever removed.
pub fn own(name: &str, path: &str, on: bool) -> bool {
    let name: String = name.chars().filter(|c| !c.is_control() && *c != '\\').take(80).collect();
    if name.is_empty() || name == "SimpleShell" || path.contains('"') { return false }
    // programs start by themselves, everything else the way a double-click would
    let line = if path.to_lowercase().ends_with(".exe") { format!("\"{path}\"") } else { format!("explorer.exe \"{path}\"") };
    let was = super::sysinfo::reg_str(HKEY_CURRENT_USER, RUN, &name);
    unsafe {
        if on {
            if was.is_some_and(|w| w != line) { return false }
            let v: Vec<u16> = line.encode_utf16().chain([0]).collect();
            let ok = RegSetKeyValueW(HKEY_CURRENT_USER, &hs(RUN), &hs(&name), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2).is_ok();
            if ok { set(&format!("me|Run|{name}"), true); }
            ok
        } else {
            was != Some(line) || RegDeleteKeyValueW(HKEY_CURRENT_USER, &hs(RUN), &hs(&name)).is_ok()
        }
    }
}
/// Switches one on or off the way Task Manager does. Nothing is deleted.
pub fn set(id: &str, on: bool) -> bool {
    let mut p = id.splitn(3, '|');
    let (Some("me"), Some(list), Some(name)) = (p.next(), p.next(), p.next()) else { return false };
    if !matches!(list, "Run" | "StartupFolder") {
        return false;
    }
    let mut b = [0u8; 12];
    b[0] = if on { 2 } else { 3 };
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &hs(&format!("{SAID}\\{list}")), &hs(name), REG_BINARY.0, Some(b.as_ptr() as *const _), 12) }.is_ok()
}

// ---------------------------------------------------------------- among the installed apps

const APP: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SimpleShell";
/// Shows up under Installed apps, so it can be removed from there like anything else.
pub fn register() {
    let Ok(me) = std::env::current_exe() else { return };
    let me = me.to_string_lossy().into_owned();
    let size = std::fs::metadata(&me).map_or(0, |m| (m.len() / 1024) as u32);
    let put = |n: &str, v: &str| unsafe {
        let v: Vec<u16> = v.encode_utf16().chain([0]).collect();
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &hs(APP), &hs(n), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2);
    };
    put("DisplayName", "SimpleOS");
    put("DisplayVersion", crate::update::pretty(crate::update::VERSION).as_ref());
    put("Publisher", "SimpleOS");
    put("DisplayIcon", &me);
    put("URLInfoAbout", "https://github.com/gdnarrator-sketch/simple-shell");
    put("UninstallString", &format!("\"{me}\" --uninstall"));
    for (n, v) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", size)] {
        unsafe {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &hs(APP), &hs(n), REG_DWORD.0, Some(&v as *const _ as *const _), 4);
        }
    }
}
/// Everything that has to go before the desktop is handed back. Slow, and may ask for permission.
pub fn undo() -> std::result::Result<(), String> {
    super::shellio::com();
    super::perf::put_back()?;
    super::update::lock_image(None)?;
    super::desk::autostart(false);
    if super::update::early_there() {
        wait_for(elevated("--sign-in-task off")?)?
    }
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &hs(APP));
    }
    Ok(())
}
/// The last step, when nothing of the shell is on screen any more.
pub fn leave(wipe: bool) {
    super::install::forget();
    if wipe {
        crate::vault::forget();
        let _ = std::fs::remove_dir_all(dir());
    }
    // a running program can't be deleted, but it can be moved away; Windows clears that folder by itself
    if let Ok(me) = std::env::current_exe() {
        for n in ["simple-shell.old.exe", "simple-shell.new.exe"] {
            let _ = std::fs::remove_file(me.with_file_name(n));
        }
        let to = std::env::temp_dir().join(format!("simple-shell-removed-{}.exe", std::process::id()));
        if std::fs::rename(&me, to).is_err() {
            let t = hs(&format!("SimpleOS is off, and its settings in Windows are gone. The program itself is still here; you can delete it now:\n\n{}", me.display()));
            unsafe {
                MessageBoxW(None, &t, w!("SimpleOS"), MB_OK | MB_ICONINFORMATION);
            }
        }
    }
}
/// From Installed apps in Windows' Settings.
pub fn asked() {
    unsafe {
        if let Ok(h) = FindWindowW(w!("SimpleShell.catch"), None) {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = PostMessageW(Some(h), WM_APP + 41, Default::default(), Default::default());
            return;
        }
        let r = MessageBoxW(None, w!("Uninstall SimpleOS?\n\nYour settings and themes stay on this PC in case you come back. Windows Defender keeps protecting it."), w!("SimpleOS"), MB_YESNO | MB_ICONQUESTION);
        if r != IDYES {
            return;
        }
    }
    super::desk::restore();
    if let Err(e) = undo() {
        unsafe {
            MessageBoxW(None, &hs(&e), w!("SimpleOS"), MB_OK | MB_ICONWARNING);
        }
        return;
    }
    leave(false)
}
