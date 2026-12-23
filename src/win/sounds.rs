//! Windows' own warning sounds in Simple Shell's voice, while Simple Shell runs. What was set before is written down
//! first and comes back when it ends.
use crate::config::dir;
use std::collections::BTreeMap;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Registry::*;

const ROOT: &str = "AppEvents\\Schemes\\Apps";
const EVENTS: &[(&str, &str)] = &[
    (".Default\\.Default", "info"),
    (".Default\\SystemAsterisk", "info"),
    (".Default\\SystemExclamation", "warning"),
    (".Default\\SystemHand", "error"),
    (".Default\\SystemQuestion", "question"),
    (".Default\\SystemNotification", "info"),
    (".Default\\Notification.Default", "info"),
    (".Default\\Notification.IM", "receive"),
    (".Default\\Notification.SMS", "receive"),
    (".Default\\Notification.Mail", "receive"),
    (".Default\\Notification.Reminder", "info"),
    (".Default\\MailBeep", "receive"),
    (".Default\\DeviceConnect", "in"),
    (".Default\\DeviceDisconnect", "out"),
    (".Default\\DeviceFail", "fail"),
    (".Default\\LowBatteryAlarm", "low"),
    (".Default\\CriticalBatteryAlarm", "low"),
    (".Default\\WindowsUAC", "permission"),
    ("Explorer\\EmptyRecycleBin", "bin"),
];
pub fn play(b: &'static [u8]) {
    unsafe {
        let _ = PlaySoundW(PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}
fn read(k: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = 2048u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(k), None, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
fn write(k: &str, v: &str) -> bool {
    let w: Vec<u16> = v.encode_utf16().chain([0]).collect();
    let t = if v.contains('%') { REG_EXPAND_SZ } else { REG_SZ };
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(k), None, t.0, Some(w.as_ptr() as *const _), w.len() as u32 * 2) }.is_ok()
}
fn key(e: &str) -> String {
    format!("{ROOT}\\{e}\\.Current")
}
fn note() -> std::path::PathBuf {
    dir().join("sounds-before.json")
}
/// Puts ours in place of those that are set. Somebody who has silenced a sound keeps it silent.
pub fn ours() {
    let d = dir().join("sounds");
    let _ = std::fs::create_dir_all(&d);
    let mut was: BTreeMap<String, String> = std::fs::read(note()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let home = d.to_string_lossy().to_string();
    let mut todo = vec![];
    for (e, n) in EVENTS {
        let Some(v) = read(&key(e)) else { continue };
        if v.is_empty() || v.starts_with(&home) {
            continue;
        }
        was.insert(e.to_string(), v);
        todo.push((e, d.join(format!("{n}.wav")), n))
    }
    if todo.is_empty() {
        return;
    }
    // written down first; without the note nothing is changed
    if serde_json::to_vec_pretty(&was).ok().is_none_or(|b| std::fs::write(note(), b).is_err()) {
        return;
    }
    for (e, p, n) in todo {
        if (p.exists() || crate::sound::wav(n).is_some_and(|b| std::fs::write(&p, b).is_ok())) && !write(&key(e), &p.to_string_lossy()) {
            break;
        }
    }
}
/// Brings back what was there before, wherever ours is still set.
pub fn back() {
    let Some(was) = std::fs::read(note()).ok().and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok()) else { return };
    let home = dir().join("sounds").to_string_lossy().to_string();
    let mut ok = true;
    for (e, v) in &was {
        if EVENTS.iter().any(|x| x.0 == e) && read(&key(e)).is_some_and(|x| x.starts_with(&home)) {
            ok &= write(&key(e), v)
        }
    }
    if ok {
        let _ = std::fs::remove_file(note());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounds_change_and_come_back() {
        let k = |e| key(e);
        let before: Vec<_> = EVENTS.iter().map(|e| read(&k(e.0))).collect();
        // one is set, one is silent
        write(&k(".Default\\SystemHand"), "%SystemRoot%\\media\\Windows Foreground.wav");
        write(&k(".Default\\SystemQuestion"), "");
        ours();
        ours();
        assert!(read(&k(".Default\\SystemHand")).unwrap().ends_with("sounds\\error.wav"));
        assert_eq!(read(&k(".Default\\SystemQuestion")).as_deref(), Some(""));
        back();
        assert_eq!(read(&k(".Default\\SystemHand")).as_deref(), Some("%SystemRoot%\\media\\Windows Foreground.wav"));
        assert!(!note().exists());
        for (e, v) in EVENTS.iter().zip(before) {
            if let Some(v) = v {
                write(&k(e.0), &v);
            }
        }
    }
}
