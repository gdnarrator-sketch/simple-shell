//! Silent mode: nothing pops up and nothing pings, from any app, while music, games and calls stay audible.
//! Windows' own Do Not Disturb is switched on, the sound of notifications is muted, and pop-up windows that
//! background apps put in a corner by themselves are sent away again.
use super::shellio::com;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ON: AtomicBool = AtomicBool::new(false);

const DOOR: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    unsafe fn get_profile(&self, p: *mut PWSTR) -> HRESULT;
    unsafe fn put_profile(&self, p: PCWSTR) -> HRESULT;
}
const NONE: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";
/// Which notifications Windows lets through, if this Windows can say so.
fn profile() -> Option<(IQuietHoursSettings, String)> {
    com();
    unsafe {
        let q: IQuietHoursSettings = CoCreateInstance(&DOOR, None, CLSCTX_LOCAL_SERVER | CLSCTX_INPROC_SERVER).ok()?;
        let mut p = PWSTR::null();
        q.get_profile(&mut p).ok().ok()?;
        if p.is_null() {
            return None;
        }
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        // anything else means this isn't what we think it is, and stays untouched
        s.filter(|s| s.starts_with("Microsoft.QuietHoursProfile.")).map(|s| (q, s))
    }
}
fn set_profile(p: &str) -> bool {
    profile().map_or(false, |(q, now)| now == p || unsafe { q.put_profile(PCWSTR(HSTRING::from(p).as_ptr())) }.is_ok())
}
const PUSH: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\PushNotifications");
fn toasts(on: Option<u32>) -> Option<u32> {
    unsafe {
        let (mut v, mut n) = (0u32, 4u32);
        let was = RegGetValueW(HKEY_CURRENT_USER, PUSH, w!("ToastEnabled"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)).is_ok().then_some(v);
        if let Some(v) = on {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PUSH, w!("ToastEnabled"), REG_DWORD.0, Some(&v as *const _ as *const _), 4);
        }
        was
    }
}
/// The sounds of Windows itself, which is where notifications ping. Returns what it was.
fn hush(on: bool) -> Option<bool> {
    com();
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let m: IAudioSessionManager2 = e.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()?;
        let l = m.GetSessionEnumerator().ok()?;
        let mut was = None;
        for i in 0..l.GetCount().ok()? {
            let Ok(s) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if s.IsSystemSoundsSession() == S_OK {
                if let Ok(v) = s.cast::<ISimpleAudioVolume>() {
                    was = v.GetMute().ok().map(|b| b.as_bool());
                    let _ = v.SetMute(on, std::ptr::null());
                }
            }
        }
        was
    }
}
fn notes() -> std::path::PathBuf {
    crate::config::dir().join("silent.txt")
}
/// What it was like before: profile, whether toasts were allowed, whether system sounds were muted.
fn before() -> Option<(String, String, bool)> {
    let s = std::fs::read_to_string(notes()).ok()?;
    let mut l = s.lines();
    Some((l.next()?.into(), l.next()?.into(), l.next()? == "muted"))
}
/// Switches everything over, or back to how it was. Runs aside, since Windows can take a moment.
pub fn set(on: bool) {
    if ON.swap(on, Relaxed) == on {
        return;
    }
    std::thread::spawn(move || switch(on));
}
/// Also used when Simple Shell quits, or after it was stopped in the middle.
pub fn switch(on: bool) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        let had = before();
        let p = profile().map(|p| p.1);
        let mute = hush(true).unwrap_or(false);
        if had.is_none() {
            let t = toasts(None).map_or("none".into(), |v| v.to_string());
            let _ = std::fs::write(notes(), format!("{}\n{t}\n{}\n", p.clone().unwrap_or_default(), if mute { "muted" } else { "heard" }));
        }
        if !set_profile(NONE) {
            toasts(Some(0));
        }
    } else if let Some((p, t, mute)) = before() {
        if !p.is_empty() {
            set_profile(&p);
        } else if t != "0" {
            toasts(Some(1));
        }
        hush(mute);
        let _ = std::fs::remove_file(notes());
    }
}
/// A pop-up that an app in the background has put into a corner of the screen by itself.
pub fn nuisance(h: HWND, front: HWND) -> bool {
    unsafe {
        if !ON.load(Relaxed) || GetAncestor(h, GA_ROOT) != h || !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOPMOST.0 == 0 || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0 || ex & WS_EX_TRANSPARENT.0 != 0 {
            return false;
        }
        let (mut a, mut b) = (0, 0);
        GetWindowThreadProcessId(h, Some(&mut a));
        GetWindowThreadProcessId(front, Some(&mut b));
        if a == b || a == std::process::id() {
            return false;
        }
        let c = super::apps::class(h);
        // Windows' own surfaces, menus and hints
        if c.starts_with("Windows.") || c.starts_with("Shell_") || matches!(c.as_str(), "#32768" | "tooltips_class32" | "Xaml_WindowedPopupClass" | "ForegroundStaging" | "TaskListThumbnailWnd" | "NotifyIconOverflowWindow" | "NativeHWNDHost") {
            return false;
        }
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return false;
        }
        corner((r.left, r.top, r.right, r.bottom), (m.rcWork.left, m.rcWork.top, m.rcWork.right, m.rcWork.bottom))
    }
}
/// Card-sized, and in one of the right-hand corners where such things appear.
fn corner(q: (i32, i32, i32, i32), w: (i32, i32, i32, i32)) -> bool {
    let (sw, sh) = (w.2 - w.0, w.3 - w.1);
    let (qw, qh) = (q.2 - q.0, q.3 - q.1);
    let side = (w.2 - q.2).abs() < sw / 30;
    let low = (w.3 - q.3).abs() < sh / 10;
    let high = (q.1 - w.1).abs() < sh / 10;
    qw > sw / 16 && qw < sw / 3 && qh > 36 && qh < sh * 2 / 5 && side && (low || high)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners() {
        let w = (0, 0, 1920, 1032);
        assert!(corner((1540, 900, 1910, 1020), w) && corner((1540, 10, 1910, 110), w));
        assert!(!corner((600, 300, 1300, 800), w), "an ordinary window");
        assert!(!corner((1200, 0, 1920, 1032), w), "a side panel");
        assert!(!corner((1890, 1000, 1915, 1025), w), "a tiny button");
    }
    /// On real Windows: goes silent and back.
    #[test]
    fn goes_silent_and_back() {
        let was = profile().map(|p| p.1);
        let t = toasts(None);
        println!("Windows' own quiet mode: {was:?}, toasts: {t:?}");
        let _ = std::fs::remove_file(notes());
        switch(true);
        if was.is_some() {
            assert_eq!(profile().map(|p| p.1).as_deref(), Some(NONE))
        } else {
            assert_eq!(toasts(None), Some(0))
        }
        switch(false);
        assert_eq!(profile().map(|p| p.1), was);
        assert!(t == Some(0) || toasts(None) != Some(0));
        assert!(!notes().exists());
    }
}
