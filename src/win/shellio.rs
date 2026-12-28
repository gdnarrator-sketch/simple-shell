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
            v.push(Drive { root, name, total, free })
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
    op(if mv { FO_MOVE } else { FO_COPY }, src, Some(dst), (FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR).0)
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
pub fn trash_count() -> u32 {
    let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = SHQueryRecycleBinW(PCWSTR::null(), &mut i);
    }
    i.i64NumItems as u32
}
