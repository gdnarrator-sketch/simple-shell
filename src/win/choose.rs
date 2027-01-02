//! Which apps open a file. Windows asks “How do you want to open this file?” when it knows none; while SimpleOS is there
//! it asks instead, and disk images go to Finder right away. All of it lies in the user's own part of the registry, is put
//! back when SimpleOS goes, and nothing that somebody has chosen in Windows is changed without being asked.
use super::shellio::{com, hs};
use super::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

const CLASSES: &str = "Software\\Classes";
const IMAGE: &str = "SimpleOS.DiskImage";
/// Kinds of files for the Mac that come to us when no other program has them.
const OURS: [(&str, &str, &str); 2] = [(".dmg", IMAGE, "Disk Image"), (".pkg", "SimpleOS.Installer", "Installer")];
/// What Windows does with files that nothing opens.
const UNKNOWN: [&str; 3] = ["openas", "opendlg", "OpenWithSetDefaultOn"];
const MARK: usize = 0x53_4f_50; // what a path is handed over with

fn read(root: HKEY, k: &str, v: &str) -> Option<String> {
    let (k, v) = (hs(k), hs(v));
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(root, &k, &v, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, None, Some(&mut n)).is_err() { return None }
        let mut b = vec![0u16; n as usize / 2 + 1];
        if RegGetValueW(root, &k, &v, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_err() { return None }
        Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
    }
}
fn write(k: &str, v: &str, t: &str) -> bool {
    let w: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &hs(k), &hs(v), REG_SZ.0, Some(w.as_ptr() as *const _), w.len() as u32 * 2).is_ok() }
}
fn gone(k: &str) { unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &hs(k)); } }
fn tell() { unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) } }
fn line() -> Option<String> { Some(format!("\"{}\" --choose \"%1\"", std::env::current_exe().ok()?.display())) }

/// Endings that open with an app of ours, kept beside the settings: while SimpleOS is off they aren't set.
fn mine() -> Vec<(String, String)> { std::fs::read_to_string(crate::config::dir().join("opens.txt")).unwrap_or_default().lines().filter_map(|l| l.split_once(' ')).map(|(a, b)| (a.into(), b.into())).collect() }
fn set_mine(l: &[(String, String)]) { let _ = std::fs::write(crate::config::dir().join("opens.txt"), l.iter().map(|(a, b)| format!("{a} {b}\n")).collect::<String>()); }
fn plain(s: &str) -> bool { !s.is_empty() && s.len() < 40 && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '+')) }
fn put_mine(e: &str, k: &str) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let id = format!("SimpleOS.With.{e}");
    let c = format!("{CLASSES}\\{id}");
    write(&c, "", &format!("{} File", e.to_uppercase())) && write(&format!("{c}\\shell\\open\\command"), "", &format!("\"{}\" --choose \"%1\" {k}", me.display())) && write(&format!("{CLASSES}\\.{e}"), "", &id)
}
pub fn always_mine(e: &str, k: &str) -> bool {
    if !plain(e) || !plain(k) || chosen(e) { return false }
    let mut l = mine();
    l.retain(|x| x.0 != e);
    l.push((e.into(), k.into()));
    set_mine(&l);
    let ok = put_mine(e, k);
    tell();
    ok
}
/// From now on files that nothing opens come to us, and disk images too if nobody else has them.
pub fn on(own: bool) {
    let Some(l) = line() else { return };
    let mut new = false;
    for u in UNKNOWN {
        let k = format!("{CLASSES}\\Unknown\\shell\\{u}\\command");
        if !own { continue }
        // only what Windows has as well
        if read(HKEY_LOCAL_MACHINE, &k, "").is_none() && read(HKEY_LOCAL_MACHINE, &k, "DelegateExecute").is_none() { continue }
        if read(HKEY_CURRENT_USER, &k, "").as_deref() != Some(&l) { new |= write(&k, "", &l) & write(&k, "DelegateExecute", "") }
    }
    if !own { new |= back() }
    for (e, id, name) in OURS {
        if read(HKEY_CLASSES_ROOT, e, "").is_some_and(|p| !p.is_empty() && p != id) { continue }
        let c = format!("{CLASSES}\\{id}");
        if read(HKEY_CURRENT_USER, &format!("{c}\\shell\\open\\command"), "").as_deref() != Some(&l) || read(HKEY_CURRENT_USER, &format!("{CLASSES}\\{e}"), "").as_deref() != Some(id) {
            write(&c, "", name);
            write(&format!("{c}\\shell\\open\\command"), "", &l);
            write(&format!("{CLASSES}\\{e}"), "", id);
            new = true
        }
    }
    for (e, k) in mine() { if plain(&e) && plain(&k) && read(HKEY_CURRENT_USER, &format!("{CLASSES}\\.{e}"), "").is_none_or(|p| p.is_empty()) { put_mine(&e, &k); new = true } }
    if new { tell() }
}
/// Windows asks again itself.
fn back() -> bool {
    let mut any = false;
    for u in UNKNOWN {
        let k = format!("{CLASSES}\\Unknown\\shell\\{u}");
        if read(HKEY_CURRENT_USER, &format!("{k}\\command"), "").is_some_and(|c| c.contains("--choose")) { gone(&k); any = true }
    }
    // the empty folders above it, if nothing else is in them
    for k in ["Unknown\\shell", "Unknown"] { if read(HKEY_CURRENT_USER, &format!("{CLASSES}\\{k}"), "").is_some() { break } unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &hs(&format!("{CLASSES}\\{k}"))); } }
    any
}
pub fn off() {
    let mut any = back();
    for (e, id, _) in OURS {
        if read(HKEY_CURRENT_USER, &format!("{CLASSES}\\{e}"), "").as_deref() == Some(id) { gone(&format!("{CLASSES}\\{e}")); any = true }
        if read(HKEY_CURRENT_USER, &format!("{CLASSES}\\{id}\\shell\\open\\command"), "").is_some() { gone(&format!("{CLASSES}\\{id}")); any = true }
    }
    for (e, _) in mine() { let id = format!("SimpleOS.With.{e}"); if read(HKEY_CURRENT_USER, &format!("{CLASSES}\\.{e}"), "").as_deref() == Some(&id) { write(&format!("{CLASSES}\\.{e}"), "", ""); any = true } gone(&format!("{CLASSES}\\{id}")) }
    if any { tell() }
}
/// Started by Windows for one file: hands it to the SimpleOS that runs. Without one, Windows asks as it always did.
pub fn hand(p: &str, with: &str) -> i32 {
    unsafe {
        let both = format!("{with}\n{p}");
        if let Ok(h) = FindWindowW(w!("SimpleShell.catch"), None) {
            let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(ASFW_ANY);
            let b = both.as_bytes();
            let c = windows::Win32::System::DataExchange::COPYDATASTRUCT { dwData: MARK, cbData: b.len() as u32, lpData: b.as_ptr() as *mut _ };
            let mut r = 0usize;
            if SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 4000, Some(&mut r)).0 != 0 && r == 1 { return 0 }
        }
        com();
        let (f, i) = (hs(p), OAIF_ALLOW_REGISTRATION | OAIF_EXEC);
        let o = OPENASINFO { pcszFile: PCWSTR(f.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: i };
        SHOpenWithDialog(None, &o).is_err() as i32
    }
}
/// What came over, if it is a file that is there.
pub unsafe fn take(l: LPARAM) -> Option<(String, String)> {
    if l.0 == 0 { return None }
    let c = unsafe { &*(l.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT) };
    if c.dwData != MARK || c.lpData.is_null() || c.cbData == 0 || c.cbData > 65536 { return None }
    let p = std::str::from_utf8(unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) }).ok()?.to_string();
    let (k, p) = p.split_once('\n')?;
    (std::path::Path::new(p).is_absolute() && (k.is_empty() || plain(k))).then(|| (p.into(), k.into()))
}
pub fn ending(p: &str) -> String { std::path::Path::new(p).extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase()) }
fn take_str(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s } }
fn handlers(e: &str, which: ASSOC_FILTER) -> Vec<IAssocHandler> {
    com();
    let mut v = vec![];
    unsafe {
        let Ok(l) = SHAssocEnumHandlers(&hs(&format!(".{e}")), which) else { return v };
        loop { let mut a = [None]; let mut n = 0; if l.Next(&mut a, Some(&mut n)).is_err() || n == 0 { break } if let Some(h) = a[0].take() { v.push(h) } if v.len() > 60 { break } }
    }
    v
}
/// The apps for a file: ours that know it, those that say they do, and then the others.
pub fn gather(p: &str, apps: &[App]) -> Pick {
    let e = ending(p);
    let name = std::path::Path::new(p).file_name().map_or(p.into(), |n| n.to_string_lossy().to_string());
    let mut l: Vec<PickApp> = vec![];
    if crate::images::ours(p) { l.push(PickApp { name: "Finder".into(), key: "finder".into(), how: "own:finder".into(), about: "Shows what is on the disk image".into(), good: true, ..Default::default() }) }
    if let Some(a) = crate::views::suite::made_for(p) { l.push(PickApp { name: a.name.into(), key: a.key.into(), how: format!("own:{}", a.key), about: "Comes with SimpleOS".into(), good: true, ..Default::default() }) }
    if crate::views::paint::ours(p) { l.push(PickApp { name: "Paint".into(), key: "paint".into(), how: "own:paint".into(), about: "Comes with SimpleOS".into(), good: true, ..Default::default() }) }
    let me = std::env::current_exe().map_or(String::new(), |p| p.to_string_lossy().to_lowercase());
    for (which, good) in [(ASSOC_FILTER_RECOMMENDED, true), (ASSOC_FILTER_NONE, false)] {
        if e.is_empty() { break }
        for h in handlers(&e, which) {
            let (Ok(id), Ok(ui)) = (unsafe { h.GetName() }, unsafe { h.GetUIName() }) else { continue };
            let (id, ui) = (take_str(id), take_str(ui));
            if ui.is_empty() || id.to_lowercase() == me || l.iter().any(|a| a.how == format!("win:{id}") || a.name == ui && !a.how.starts_with("own:")) { continue }
            let low = id.to_lowercase();
            let known = apps.iter().find(|a| a.key == low || a.exe == low);
            let file = std::path::Path::new(&id).is_file();
            l.push(PickApp { name: known.map_or(ui, |a| a.name.clone()), key: known.map_or(low, |a| a.key.clone()), icon: known.map_or_else(|| if file { id.clone() } else { String::new() }, |a| a.path.clone()), keeps: file, how: format!("win:{id}"), good, ..Default::default() })
        }
    }
    // any file can be looked at as text
    if !l.iter().any(|a| a.how == "own:text") { l.push(PickApp { name: "Text Editor".into(), key: "text".into(), how: "own:text".into(), about: "Comes with SimpleOS".into(), ..Default::default() }) }
    for a in &mut l { if a.how.starts_with("own:") { a.keeps = true } }
    l.sort_by_key(|a| !a.good);
    let set = chosen(&e);
    let keeps = !e.is_empty() && !set && l.iter().any(|a| a.keeps);
    Pick { path: p.into(), name, new: !set && read(HKEY_CLASSES_ROOT, &format!(".{e}"), "").is_none_or(|p| p.is_empty()), ext: e, apps: l, keeps }
}
/// Whether the person has chosen an app in Windows itself. Windows guards that choice, so it stays Windows' to change.
fn chosen(e: &str) -> bool { read(HKEY_CURRENT_USER, &format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{e}\\UserChoice"), "ProgId").is_some() }
/// Opens a file with the app that was picked, and with `keep` from now on all that end like it.
pub fn with(p: &str, how: &str, keep: bool) -> bool {
    let Some(id) = how.strip_prefix("win:") else { return false };
    let e = ending(p);
    if keep && std::path::Path::new(id).is_file() { always(&e, id); }
    for h in handlers(&e, ASSOC_FILTER_NONE) {
        if unsafe { h.GetName() }.map(take_str).is_ok_and(|n| n == id) {
            let go = || -> windows::core::Result<()> { unsafe {
                let i: IShellItem = SHCreateItemFromParsingName(&hs(p), None)?;
                let d: IDataObject = i.BindToHandler(None, &BHID_DataObject)?;
                h.Invoke(&d)
            } };
            if go().is_ok() { return true }
        }
    }
    if std::path::Path::new(id).is_file() { shellio::open_with(id, p); return true }
    false
}
/// Files with this ending open with that program from now on.
pub fn always(e: &str, exe: &str) -> bool {
    if !plain(e) || chosen(e) || !exe.to_lowercase().ends_with(".exe") { return false }
    let id = format!("SimpleOS.Open.{e}");
    let c = format!("{CLASSES}\\{id}");
    let n = super::apps::describe(exe).unwrap_or_else(|| std::path::Path::new(exe).file_stem().map_or(String::new(), |s| s.to_string_lossy().into()));
    let mut l = mine();
    l.retain(|x| x.0 != e);
    set_mine(&l);
    let ok = write(&c, "", &format!("{} File", e.to_uppercase())) && write(&format!("{c}\\Application"), "ApplicationName", &n) && write(&format!("{c}\\DefaultIcon"), "", &format!("\"{exe}\",0")) && write(&format!("{c}\\shell\\open\\command"), "", &format!("\"{exe}\" \"%1\"")) && write(&format!("{CLASSES}\\.{e}"), "", &id);
    tell();
    ok
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_that_nothing_opens_come_here_and_go_back() {
        let k = format!("{CLASSES}\\Unknown\\shell\\openas\\command");
        let was = read(HKEY_CURRENT_USER, &k, "");
        on(true);
        assert!(read(HKEY_CURRENT_USER, &k, "").is_some_and(|c| c.contains("--choose")), "not set");
        // that is what Windows finds too
        assert!(read(HKEY_CLASSES_ROOT, "Unknown\\shell\\openas\\command", "").is_some_and(|c| c.contains("--choose")));
        assert_eq!(read(HKEY_CLASSES_ROOT, ".dmg", "").as_deref(), Some(IMAGE));
        off();
        assert_eq!(read(HKEY_CURRENT_USER, &k, ""), was);
        assert!(read(HKEY_CLASSES_ROOT, ".dmg", "").is_none_or(|p| p != IMAGE));
        assert!(read(HKEY_CLASSES_ROOT, "Unknown\\shell\\openas\\command", "").is_some(), "Windows' own is gone");
    }
    #[test]
    fn an_app_for_good() {
        let e = "simpletest";
        let n = format!("{}\\notepad.exe", std::env::var("WINDIR").unwrap() + "\\System32");
        assert!(always(e, &n));
        assert_eq!(read(HKEY_CLASSES_ROOT, ".simpletest", "").as_deref(), Some("SimpleOS.Open.simpletest"));
        for k in [".simpletest", "SimpleOS.Open.simpletest"] { gone(&format!("{CLASSES}\\{k}")) }
        let p = gather("C:\\x\\notes.txt", &[]);
        println!("way {:?}", p.apps.iter().map(|a| (&a.name, &a.how, a.good)).collect::<Vec<_>>());
        assert!(p.apps.iter().any(|a| a.how == "own:text") && p.ext == "txt");
    }
}
