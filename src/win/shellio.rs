//! Windows implementations of the file services in `plat`.
use crate::gfx::Pixmap;
use crate::sys::Drive;
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Shell::*;

thread_local! { static COM: Cell<bool> = const { Cell::new(false) }; }
pub fn com() {
    COM.with(|c| {
        if !c.replace(true) {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            }
        }
    })
}
pub fn hs(s: &str) -> HSTRING {
    HSTRING::from(s)
}
pub fn icon(p: &str, px: u32) -> Option<Pixmap> {
    if p.is_empty() {
        return None;
    }
    com();
    unsafe {
        let it: IShellItemImageFactory = SHCreateItemFromParsingName(&hs(p), None).ok()?;
        let b = it.GetImage(SIZE { cx: px as i32, cy: px as i32 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let r = super::surface::bitmap(b, false);
        let _ = windows::Win32::Graphics::Gdi::DeleteObject(b.into());
        r
    }
}
pub fn known(n: &str) -> Option<String> {
    let id = match n {
        "Home" => &FOLDERID_Profile,
        "Desktop" => &FOLDERID_Desktop,
        "Documents" => &FOLDERID_Documents,
        "Downloads" => &FOLDERID_Downloads,
        "Pictures" => &FOLDERID_Pictures,
        "Music" => &FOLDERID_Music,
        "Videos" => &FOLDERID_Videos,
        "Applications" => &FOLDERID_CommonPrograms,
        "Recent" => &FOLDERID_Recent,
        _ => return None,
    };
    thread_local! { static C: std::cell::RefCell<std::collections::HashMap<String, Option<String>>> = Default::default(); }
    if let Some(v) = C.with(|c| c.borrow().get(n).cloned()) {
        return v;
    }
    let v = unsafe {
        SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().and_then(|p| {
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        })
    };
    C.with(|c| c.borrow_mut().insert(n.into(), v.clone()));
    v
}
pub fn drives() -> Vec<Drive> {
    let mut v = vec![];
    unsafe {
        let m = GetLogicalDrives();
        for i in 0..26 {
            if m & (1 << i) == 0 {
                continue;
            }
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            let h = hs(&root);
            let ty = GetDriveTypeW(&h);
            if ty < 2 {
                continue;
            }
            let (mut free, mut total) = (0u64, 0u64);
            // Empty card readers and optical drives report no size.
            if GetDiskFreeSpaceExW(&h, Some(&mut free), Some(&mut total), None).is_err() || total == 0 {
                continue;
            }
            let mut n = [0u16; 128];
            let _ = GetVolumeInformationW(&h, Some(&mut n), None, None, None, None);
            let mut name = String::from_utf16_lossy(&n).trim_end_matches('\0').to_string();
            if name.is_empty() {
                name = match ty {
                    2 => "Removable Disk",
                    4 => "Network Drive",
                    _ => "Local Disk",
                }
                .into()
            }
            v.push(Drive { root, name, total, free, out: matches!(ty, 2 | 5) })
        }
    }
    v
}
fn dbl(p: &[String]) -> Vec<u16> {
    let mut v: Vec<u16> = vec![];
    for s in p {
        v.extend(s.encode_utf16());
        v.push(0)
    }
    v.push(0);
    v
}
fn op(func: u32, src: Vec<String>, dst: Option<String>, flags: u32) {
    if src.is_empty() {
        return;
    }
    // Explorer's own engine: progress, conflict prompts, elevation and undo all come with it.
    std::thread::spawn(move || {
        com();
        let a = dbl(&src);
        let b = dst.map(|d| dbl(&[d]));
        let mut o = SHFILEOPSTRUCTW {
            wFunc: func,
            pFrom: PCWSTR(a.as_ptr()),
            pTo: b.as_ref().map_or(PCWSTR::null(), |b| PCWSTR(b.as_ptr())),
            fFlags: flags as u16,
            ..Default::default()
        };
        unsafe {
            SHFileOperationW(&mut o);
        }
    });
}
pub fn trash(p: Vec<String>) {
    // Undo-able delete; Windows still warns when an item can't go to the Recycle Bin.
    op(FO_DELETE, p, None, (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING).0)
}
pub fn transfer(src: Vec<String>, dst: String, mv: bool) {
    let d = std::path::Path::new(&dst).to_path_buf();
    // dropping something where it already lives, or into itself, is a no-op
    let src: Vec<String> = src
        .into_iter()
        .filter(|s| {
            let s = std::path::Path::new(s);
            !(mv && s.parent() == Some(&d)) && !d.starts_with(s)
        })
        .collect();
    use crate::sys::{Cmd, Popup};
    // our own question, before Windows asks its
    let hits: Vec<(String, bool)> = src.iter().filter_map(|s| {
        let p = std::path::Path::new(s);
        let t = d.join(p.file_name()?);
        (t.exists() && p.parent() != Some(&d)).then(|| (p.file_name().unwrap().to_string_lossy().to_string(), t.is_dir() && p.is_dir()))
    }).collect();
    if let (Some((n, _)), Some(tx)) = (hits.first(), ASK.get()) {
        let dirs = hits.iter().all(|h| h.1);
        let place = d.file_name().map_or(dst.clone(), |n| n.to_string_lossy().to_string());
        let title = if hits.len() == 1 { format!("“{n}” already exists in “{place}”") } else { format!("{} items already exist in “{place}”", hits.len()) };
        let body = if dirs { "Merging puts what is in both folders together, and files of the same name are replaced by the ones you're moving." } else if hits.len() == 1 { "Do you want to replace it with the one you're moving, or keep both?" } else { "Do you want to replace them with the ones you're moving, or keep both?" };
        let go = |how: u8| Box::new(Cmd::App("move-on".into(), serde_json::to_string(&(&src, &dst, mv, how)).unwrap_or_default()));
        return tx.send(super::Upd::Do(Cmd::Show(Popup::Choice(title, body.into(), if dirs { "Merge" } else { "Replace" }.into(), go(1), "Keep Both".into(), go(2)))));
    }
    transfer_as(src, dst, mv, 0)
}
/// Where questions about files go
pub static ASK: std::sync::OnceLock<super::Tx> = std::sync::OnceLock::new();
/// The same without asking: 0 lets Windows ask, 1 replaces, 2 keeps both.
pub fn transfer_as(src: Vec<String>, dst: String, mv: bool, how: u8) {
    let more = match how { 1 => FOF_NOCONFIRMATION.0, 2 => FOF_RENAMEONCOLLISION.0, _ => 0 };
    op(if mv { FO_MOVE } else { FO_COPY }, src, Some(dst), (FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR).0 | more)
}
const CF_TEXT: u32 = 13;
const CF_HDROP: u32 = 15;
pub fn put_clip(items: Vec<(u32, Vec<u8>)>) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        for (f, d) in items {
            if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, d.len()) {
                let p = GlobalLock(g) as *mut u8;
                if !p.is_null() {
                    std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len());
                    let _ = GlobalUnlock(g);
                    let _ = SetClipboardData(f, Some(HANDLE(g.0)));
                }
            }
        }
        let _ = CloseClipboard();
    }
}
fn bytes(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
pub fn set_clip_text(s: &str) {
    let v: Vec<u16> = s.encode_utf16().chain([0]).collect();
    put_clip(vec![(CF_TEXT, bytes(&v))])
}
/// The same, marked so that no clipboard history keeps it and no cloud gets it.
pub fn set_clip_secret(s: &str) {
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    let v: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut l = vec![(CF_TEXT, bytes(&v))];
    for n in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] { let f = unsafe { RegisterClipboardFormatW(n) }; if f != 0 { l.push((f, vec![0; 4])) } }
    put_clip(l)
}
/// Windows Hello, or the PIN.
pub fn prove(why: &str) -> std::result::Result<(), String> {
    use windows::Security::Credentials::UI::*;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    com();
    let r = (|| -> windows::core::Result<Option<UserConsentVerificationResult>> {
        let a = UserConsentVerifier::CheckAvailabilityAsync()?.join()?;
        // a PC without any of them has nothing to ask with; signing in to Windows was the proof
        if a == UserConsentVerifierAvailability::DeviceNotPresent || a == UserConsentVerifierAvailability::NotConfiguredForUser || a == UserConsentVerifierAvailability::DisabledByPolicy { return Ok(None) }
        let f: IUserConsentVerifierInterop = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        let w = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        let op: windows_future::IAsyncOperation<UserConsentVerificationResult> = unsafe { f.RequestVerificationForWindowAsync(w, &windows::core::HSTRING::from(why))? };
        Ok(Some(op.join()?))
    })();
    match r {
        Ok(None) | Ok(Some(UserConsentVerificationResult::Verified)) => Ok(()),
        Ok(Some(UserConsentVerificationResult::Canceled)) => Err("It was cancelled.".into()),
        Ok(Some(UserConsentVerificationResult::RetriesExhausted)) => Err("Too many tries. Wait a moment, then try again.".into()),
        Ok(_) => Err("Windows couldn't check that it's you. Try again.".into()),
        Err(e) => Err(format!("Windows couldn't ask: {}", e.message())),
    }
}
pub fn clip_text() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let r = paste_text_format();
        let _ = CloseClipboard();
        r
    }
}
/// The text there, while the clipboard is open.
pub unsafe fn paste_text_format() -> Option<String> {
    unsafe {
        let g = HGLOBAL(GetClipboardData(CF_TEXT).ok()?.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return None;
        }
        let n = GlobalSize(g) / 2;
        let s = std::slice::from_raw_parts(p, n);
        let e = s.iter().position(|c| *c == 0).unwrap_or(n);
        let t = String::from_utf16_lossy(&s[..e]);
        let _ = GlobalUnlock(g);
        Some(t)
    }
}
/// The files there, while the clipboard is open.
pub unsafe fn files_open() -> Option<Vec<String>> {
    unsafe {
        let h = HDROP(GetClipboardData(CF_HDROP).ok()?.0);
        let n = DragQueryFileW(h, u32::MAX, None);
        Some((0..n).map(|i| {
            let l = DragQueryFileW(h, i, None) as usize;
            let mut b = vec![0u16; l + 1];
            DragQueryFileW(h, i, Some(&mut b));
            String::from_utf16_lossy(&b[..l])
        }).collect())
    }
}
fn drop_effect() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
}
/// Puts files on the clipboard in the format Explorer uses, so copy and paste work both ways.
pub fn clip_files(p: &[String], cut: bool) {
    if p.is_empty() {
        return;
    }
    let mut d = vec![];
    d.extend(20u32.to_le_bytes()); // DROPFILES header, wide strings
    d.extend([0u8; 12]);
    d.extend(1u32.to_le_bytes());
    d.extend(bytes(&dbl(p)));
    put_clip(vec![(CF_HDROP, d), (drop_effect(), if cut { 2u32 } else { 5 }.to_le_bytes().to_vec())])
}
pub fn paste_files() -> Option<(Vec<String>, bool)> {
    unsafe {
        OpenClipboard(None).ok()?;
        let r = files_open().map(|v| {
            let mv = GetClipboardData(drop_effect()).ok().map_or(false, |h| {
                let g = HGLOBAL(h.0);
                let p = GlobalLock(g) as *const u32;
                let v = !p.is_null() && *p & 2 != 0 && *p & 1 == 0;
                let _ = GlobalUnlock(g);
                v
            });
            (v, mv)
        });
        if r.as_ref().map_or(false, |r| r.1) {
            let _ = EmptyClipboard(); // a cut can only be pasted once
        }
        let _ = CloseClipboard();
        r
    }
}
pub fn is_hidden(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    e.metadata().map_or(false, |m| m.file_attributes() & 0x6 != 0)
}
/// Name and on-disk path of everything in the Recycle Bin.
pub fn trash_items() -> Vec<(String, String)> {
    com();
    let mut v = vec![];
    unsafe {
        let Ok(f) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) else { return v };
        let Ok(e) = f.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return v };
        loop {
            let mut a = [None];
            if e.Next(&mut a, None).is_err() {
                break;
            }
            let Some(i) = a[0].take() else { break };
            let n = |k| i.GetDisplayName(k).ok().and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            });
            if let (Some(a), Some(b)) = (n(SIGDN_NORMALDISPLAY), n(SIGDN_FILESYSPATH)) {
                v.push((a, b))
            }
            if v.len() > 3000 {
                break;
            }
        }
    }
    v
}
/// How much everything in the Recycle Bin takes.
pub fn trash_size() -> u64 {
    let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { let _ = SHQueryRecycleBinW(PCWSTR::null(), &mut i); }
    i.i64Size.max(0) as u64
}
pub fn trash_count() -> u32 {
    let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = SHQueryRecycleBinW(PCWSTR::null(), &mut i);
    }
    i.i64NumItems as u32
}

/// Folders of this PC that others on the network may open. Windows' own hidden shares aren't among them.
pub fn shares() -> Vec<String> {
    use windows::Win32::System::Registry::*;
    let mut v = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Services\\LanmanServer\\Shares"), None, KEY_READ, &mut k).is_err() { return v }
        for i in 0..200 {
            let (mut n, mut l) = ([0u16; 256], 256u32);
            let (mut b, mut size) = (vec![0u8; 8192], 8192u32);
            if RegEnumValueW(k, i, Some(PWSTR(n.as_mut_ptr())), &mut l, None, None, Some(b.as_mut_ptr()), Some(&mut size)).is_err() { break }
            let t: Vec<u16> = b[..size as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let t = String::from_utf16_lossy(&t);
            if String::from_utf16_lossy(&n[..l as usize]).ends_with('$') { continue }
            if let Some(p) = t.split('\0').find_map(|x| x.strip_prefix("Path=")).filter(|p| std::path::Path::new(p).is_dir()) { v.push(p.to_string()) }
        }
        let _ = RegCloseKey(k);
    }
    v
}
/// Lets go of a drive that can be taken out. Says why not, when something still uses it.
pub fn eject(root: &str) -> std::result::Result<(), String> {
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::*;
    let c = root.chars().next().filter(|c| c.is_ascii_alphabetic()).ok_or("That isn't a drive.")?;
    // only what is made to be taken out
    if !matches!(unsafe { GetDriveTypeW(&hs(&format!("{c}:\\"))) }, 2 | 5) { return Err("This drive is part of the PC.".into()) }
    unsafe {
        let h = CreateFileW(&hs(&format!("\\\\.\\{c}:")), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).map_err(|e| e.message())?;
        let ask = |code| DeviceIoControl(h, code, None, 0, None, 0, None, None).is_ok();
        let mut ok = false;
        for _ in 0..12 { if ask(FSCTL_LOCK_VOLUME) { ok = true; break } std::thread::sleep(std::time::Duration::from_millis(250)) }
        let r = if !ok { Err("Something is still using it. Close the files that are open from there, and try again.".to_string()) } else {
            ask(FSCTL_DISMOUNT_VOLUME);
            if ask(IOCTL_STORAGE_EJECT_MEDIA) { Ok(()) } else { Err("Windows couldn't let go of it. It may be safe to use Windows' own “Safely Remove Hardware”.".into()) }
        };
        let _ = CloseHandle(h);
        r
    }
}

#[cfg(test)]
mod parts {
    #[test]
    fn shares_and_drives() {
        println!("shared: {:?}", super::shares());
        let d = super::drives();
        assert!(d.iter().any(|d| d.root.starts_with('C') && !d.out), "{d:?}");
        assert!(super::eject("C:\\").is_err(), "the system's own drive stays")
    }
}
/// The documents an app has opened lately, as Windows keeps them for it: name and place.
pub fn docs_of(path: &str, key: &str) -> Vec<(String, String)> {
    com();
    // Windows knows apps by the name they have in its own list
    let id = path.strip_prefix("shell:AppsFolder\\").unwrap_or(key);
    if id.is_empty() { return vec![] }
    let read = |kind| -> Result<Vec<(String, String)>> {
        unsafe {
            let l: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
            l.SetAppID(&hs(id))?;
            let a: Common::IObjectArray = l.GetList(kind, 12)?;
            let mut v = vec![];
            for i in 0..a.GetCount()? {
                let Ok(x) = a.GetAt::<IShellItem>(i) else { continue };
                let get = |n| x.GetDisplayName(n).ok().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s });
                let (Some(name), Some(at)) = (get(SIGDN_NORMALDISPLAY), get(SIGDN_FILESYSPATH)) else { continue };
                // one on a drive that sleeps or a server that is gone isn't asked for: that could take long
                if !at.starts_with("\\\\") && !std::path::Path::new(&at).exists() { continue }
                v.push((name, at))
            }
            Ok(v)
        }
    };
    let mut l = read(ADLT_RECENT).unwrap_or_default();
    if l.is_empty() { l = read(ADLT_FREQUENT).unwrap_or_default() }
    l
}
/// Opens a document with one program.
pub fn open_with(exe: &str, doc: &str) {
    com();
    let arg = hs(&format!("\"{}\"", doc.replace('"', "")));
    let r = unsafe { ShellExecuteW(None, w!("open"), &hs(exe), &arg, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    // the program may have moved: whatever opens such files does it then
    if r.0 as isize <= 32 { let _ = unsafe { ShellExecuteW(None, w!("open"), &hs(doc), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) }; }
}
