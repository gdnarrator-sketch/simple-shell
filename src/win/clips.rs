//! Listens to the clipboard for the history, and puts things back on it.
use super::shellio::{paste_text_format, put_clip};
use crate::clips::{self, Kind};
use crate::gfx::Pixmap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::*};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Whether anything is remembered at all.
pub static ON: AtomicBool = AtomicBool::new(false);
/// What we put there ourselves isn't news.
static OURS: AtomicBool = AtomicBool::new(false);
static EAR: AtomicIsize = AtomicIsize::new(0);
const CF_DIB: u32 = 8;

fn format(n: PCWSTR) -> u32 {
    unsafe { RegisterClipboardFormatW(n) }
}
unsafe fn read(f: u32, most: usize) -> Option<Vec<u8>> {
    unsafe {
        let g = HGLOBAL(GetClipboardData(f).ok()?.0);
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let n = GlobalSize(g);
        let v = (n <= most).then(|| std::slice::from_raw_parts(p, n).to_vec());
        let _ = GlobalUnlock(g);
        v
    }
}
/// Password managers mark what nobody should remember.
fn secret() -> bool {
    unsafe {
        let has = |n| IsClipboardFormatAvailable(format(n)).is_ok();
        if has(w!("ExcludeClipboardContentFromMonitorProcessing")) || has(w!("Clipboard Viewer Ignore")) {
            return true;
        }
        let f = format(w!("CanIncludeInClipboardHistory"));
        IsClipboardFormatAvailable(f).is_ok() && read(f, 64).is_some_and(|v| v.iter().all(|b| *b == 0))
    }
}
/// A picture the way old programs leave it: a BMP file without its first fourteen bytes.
fn dib(d: &[u8]) -> Option<Pixmap> {
    let n = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (head, bits, how, used) = (n(0)?, *d.get(14)? as u32, n(16)?, n(32)?);
    let colors = if bits <= 8 { if used == 0 { 1 << bits } else { used } } else { used };
    let at = 14 + head + colors * 4 + if head == 40 && how == 3 { 12 } else { 0 };
    let mut f = vec![b'B', b'M'];
    f.extend((14 + d.len() as u32).to_le_bytes());
    f.extend([0; 4]);
    f.extend(at.to_le_bytes());
    f.extend(d);
    let mut p = crate::gfx::decode(&f, 16_000)?;
    // most of them leave the transparency empty, which doesn't mean that there is nothing to see
    if p.data().chunks_exact(4).all(|c| c[3] == 0) {
        p.data_mut().chunks_exact_mut(4).for_each(|c| c[3] = 255)
    }
    Some(p)
}
fn who() -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let e = super::apps::exe_of(pid).unwrap_or_default();
        let n = std::path::Path::new(&e).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        match n.to_lowercase().as_str() {
            "simple-shell" | "applicationframehost" => String::new(),
            "msedge" => "Edge".into(),
            "windowsterminal" => "Terminal".into(),
            "winword" => "Word".into(),
            "mspaint" => "Paint".into(),
            "powershell" | "pwsh" | "cmd" => "Terminal".into(),
            "powerpnt" => "PowerPoint".into(),
            "code" => "Visual Studio Code".into(),
            _ => { let mut c = n.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
        }
    }
}
fn heard() {
    if OURS.swap(false, Relaxed) || !ON.load(Relaxed) {
        return;
    }
    let from = who();
    let kind = unsafe {
        // the app that is just putting it there may still hold it
        let mut open = false;
        for _ in 0..10 {
            if OpenClipboard(None).is_ok() {
                open = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15))
        }
        if !open {
            return;
        }
        let k = if secret() { None } else { take() };
        let _ = CloseClipboard();
        k
    };
    let k = match kind {
        Some(Got::Done(k)) => Some(k),
        Some(Got::Png(b)) => crate::gfx::decode(&b, 16_000).and_then(clips::picture),
        Some(Got::Dib(b)) => dib(&b).and_then(clips::picture),
        None => None,
    };
    if let Some(k) = k {
        clips::add(k, &from, crate::clock::millis() / 1000)
    }
}
enum Got {
    Done(Kind),
    Png(Vec<u8>),
    Dib(Vec<u8>),
}
unsafe fn take() -> Option<Got> {
    unsafe {
        let has = |f| IsClipboardFormatAvailable(f).is_ok();
        if has(15) {
            return super::shellio::files_open().map(|f| Got::Done(Kind::Files(f)));
        }
        if has(13) {
            return paste_text_format().map(|t| Got::Done(Kind::Text(t)));
        }
        let png = format(w!("PNG"));
        if has(png) {
            if let Some(b) = read(png, 64 << 20) {
                return Some(Got::Png(b));
            }
        }
        if has(CF_DIB) { read(CF_DIB, 200 << 20).map(Got::Dib) } else { None }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_CLIPBOARDUPDATE {
        heard();
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
/// Begins to listen when it is switched on, and forgets everything when it is switched off.
pub fn set(on: bool) {
    if ON.swap(on, Relaxed) == on {
        return;
    }
    if !on {
        clips::change(0, "forget");
        let h = EAR.swap(0, Relaxed);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        return;
    }
    std::thread::spawn(|| unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("SimpleShell.ear"), ..Default::default() });
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("SimpleShell.ear"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None) else { return };
        if AddClipboardFormatListener(h).is_err() {
            return;
        }
        EAR.store(h.0 as isize, Relaxed);
        let mut m = MSG::default();
        while GetMessageW(&mut m, Some(h), 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    });
}
/// Puts a picture there in both forms programs look for.
pub fn put_picture(p: &Pixmap) {
    let (w, h) = (p.width() as i32, p.height() as i32);
    let mut d = Vec::with_capacity(40 + p.data().len());
    for v in [40, w, h] {
        d.extend(v.to_le_bytes())
    }
    d.extend(1u16.to_le_bytes());
    d.extend(32u16.to_le_bytes());
    d.extend([0u8; 24]);
    for row in p.data().chunks_exact(w as usize * 4).rev() {
        for c in row.chunks_exact(4) {
            // over white, for programs that know no transparency
            let k = 255 - c[3];
            d.extend([c[2].saturating_add(k), c[1].saturating_add(k), c[0].saturating_add(k), 255])
        }
    }
    let mut l = vec![];
    if let Ok(png) = p.encode_png() {
        l.push((format(w!("PNG")), png))
    }
    l.push((CF_DIB, d));
    put_clip(l)
}
/// Puts one of the history back on the clipboard.
pub fn put(c: &clips::Clip) {
    OURS.store(true, Relaxed);
    match &c.kind {
        Kind::Text(s) => super::shellio::set_clip_text(s),
        Kind::Files(f) => super::shellio::clip_files(f, false),
        Kind::Picture(b, _, _) => {
            if let Some(p) = crate::gfx::decode(b, 16_000) {
                put_picture(&p)
            }
        }
    }
    // it moves up, as a new copy would
    clips::add(c.kind.clone(), &c.app, crate::clock::millis() / 1000)
}
/// Ctrl+V into whatever has the keyboard, once it has it again.
pub fn paste() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(140));
        let k = |v: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(v), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
        unsafe {
            SendInput(&[k(0x11, false), k(b'V' as u16, false), k(b'V' as u16, true), k(0x11, true)], std::mem::size_of::<INPUT>() as i32);
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_of_old_programs_can_be_read() {
        // two by two, 32 bits, from the bottom up, nothing said about transparency
        let mut d = vec![];
        for v in [40i32, 2, 2] {
            d.extend(v.to_le_bytes())
        }
        d.extend([1, 0, 32, 0]);
        d.extend([0u8; 24]);
        d.extend([255, 0, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 9, 9, 9, 0]);
        let p = dib(&d).unwrap();
        assert_eq!((p.width(), p.height()), (2, 2));
        assert_eq!(p.data()[..4], [255, 0, 0, 255]); // red is on top
        assert!(dib(&d[..20]).is_none());
    }
}
