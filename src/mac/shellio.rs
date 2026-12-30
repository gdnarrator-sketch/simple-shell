//! Files, folders, the clipboard and the Trash on a Mac.
use super::ffi::*;
use crate::gfx::Pixmap;
use crate::sys::Drive;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub fn icon(p: &str, px: u32) -> Option<Pixmap> {
    if p.is_empty() {
        return None;
    }
    autoreleasepool(|_| unsafe {
        let w: Obj = msg_send![class!(NSWorkspace), sharedWorkspace];
        let i: Id = msg_send![&w, iconForFile: &*ns(p)];
        picture(i, px)
    })
}
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or("/".into()))
}
pub fn known(n: &str) -> Option<String> {
    let h = home();
    let p = match n {
        "Home" => h,
        "Videos" => h.join("Movies"),
        "Applications" => "/Applications".into(),
        "Utilities" => "/Applications/Utilities".into(),
        "Recent" => return None,
        _ => h.join(n),
    };
    // not checked further: looking inside would make macOS ask for permission too early
    p.is_dir().then(|| p.to_string_lossy().into())
}
fn space(p: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(p).ok()?;
    unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        (libc::statfs(c.as_ptr(), &mut s) == 0).then(|| (s.f_blocks * s.f_bsize as u64, s.f_bavail * s.f_bsize as u64))
    }
}
pub fn drives() -> Vec<Drive> {
    let mut v = vec![];
    for e in std::fs::read_dir("/Volumes").into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let link = std::fs::read_link(e.path()).map_or(false, |t| t == Path::new("/"));
        let root = if link { "/".to_string() } else { e.path().to_string_lossy().into() };
        if let Some((total, free)) = space(&root).filter(|s| s.0 > 0) {
            v.push(Drive { root, name, total, free, out: true })
        }
    }
    v.sort_by_key(|d| d.root != "/");
    if v.is_empty() {
        let (total, free) = space("/").unwrap_or((1, 0));
        v.push(Drive { root: "/".into(), name: "Macintosh HD".into(), total, free, out: false })
    }
    v
}
pub fn trash(p: Vec<String>) {
    std::thread::spawn(move || {
        autoreleasepool(|_| unsafe {
            let m: Obj = msg_send![class!(NSFileManager), defaultManager];
            for x in p {
                let _: bool = msg_send![&m, trashItemAtURL: &*url(&x), resultingItemURL: std::ptr::null_mut::<*mut AnyObject>(), error: std::ptr::null_mut::<*mut AnyObject>()];
            }
        })
    });
}
/// A name that isn't taken yet: "a copy.txt", "a copy 2.txt".
fn free_name(d: &Path, n: &str) -> PathBuf {
    let p = d.join(n);
    if !p.exists() {
        return p;
    }
    let (a, b) = match n.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")),
        _ => (n.to_string(), String::new()),
    };
    (1..).map(|i| d.join(if i == 1 { format!("{a} copy{b}") } else { format!("{a} copy {i}{b}") })).find(|p| !p.exists()).unwrap()
}
pub fn transfer(src: Vec<String>, dst: String, mv: bool) {
    std::thread::spawn(move || {
        let d = PathBuf::from(&dst);
        for s in src {
            let p = PathBuf::from(&s);
            let Some(n) = p.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
            // never into itself, and moving to where it already is does nothing
            if d.starts_with(&p) || mv && p.parent() == Some(&d) {
                continue;
            }
            let to = free_name(&d, &n);
            if !mv || std::fs::rename(&p, &to).is_err() {
                // ditto keeps tags, icons and permissions
                let ok = run("/usr/bin/ditto", &[&s, &to.to_string_lossy()]).is_some();
                if ok && mv {
                    let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                }
            }
        }
    });
}
fn board() -> Obj {
    unsafe { msg_send![class!(NSPasteboard), generalPasteboard] }
}
static CUT: AtomicBool = AtomicBool::new(false);
pub fn clip_files(p: &[String], cut: bool) {
    CUT.store(cut, Relaxed);
    autoreleasepool(|_| unsafe {
        let a: Obj = msg_send![class!(NSMutableArray), array];
        for x in p {
            let _: () = msg_send![&a, addObject: &*url(x)];
        }
        let b = board();
        let _: isize = msg_send![&b, clearContents];
        let _: bool = msg_send![&b, writeObjects: &*a];
    })
}
pub fn paste_files() -> Option<(Vec<String>, bool)> {
    autoreleasepool(|_| unsafe {
        let k: Obj = msg_send![class!(NSArray), arrayWithObject: class!(NSURL)];
        let v: Id = msg_send![&board(), readObjectsForClasses: &*k, options: std::ptr::null_mut::<AnyObject>()];
        let f: Vec<String> = each(v)
            .into_iter()
            .filter(|u| msg_send![*u, isFileURL])
            .map(|u| {
                let p: Id = msg_send![u, path];
                text(p)
            })
            .collect();
        (!f.is_empty()).then(|| (f, CUT.swap(false, Relaxed)))
    })
}
pub fn clip_text() -> Option<String> {
    autoreleasepool(|_| unsafe {
        let s: Id = msg_send![&board(), stringForType: &*ns("public.utf8-plain-text")];
        Some(text(s)).filter(|s| !s.is_empty())
    })
}
pub fn set_clip_text(s: &str) {
    CUT.store(false, Relaxed);
    autoreleasepool(|_| unsafe {
        let b = board();
        let _: isize = msg_send![&b, clearContents];
        let _: bool = msg_send![&b, setString: &*ns(s), forType: &*ns("public.utf8-plain-text")];
    })
}
pub fn is_hidden(e: &std::fs::DirEntry) -> bool {
    e.file_name().to_string_lossy().starts_with('.')
}
pub fn trash_items() -> Vec<(String, String)> {
    std::fs::read_dir(home().join(".Trash"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path().to_string_lossy().to_string()))
        .filter(|e| e.0 != ".DS_Store")
        .collect()
}
pub fn trash_count() -> u32 {
    trash_items().len() as u32
}
pub fn link_name(_p: &str) -> Option<String> {
    None
}
/// Asks for a file with the Mac's own panel. Main thread only.
pub fn pick(ext: &[&str]) -> Option<String> {
    unsafe {
        let p: Obj = msg_send![class!(NSOpenPanel), openPanel];
        let a: Obj = msg_send![class!(NSMutableArray), array];
        for e in ext {
            let _: () = msg_send![&a, addObject: &*ns(e)];
        }
        if ext.is_empty() {
            // a folder
            let _: () = msg_send![&p, setCanChooseDirectories: true];
            let _: () = msg_send![&p, setCanChooseFiles: false];
        } else {
            let _: () = msg_send![&p, setAllowedFileTypes: &*a];
        }
        let _: () = msg_send![&p, setLevel: 1001isize];
        let r: isize = msg_send![&p, runModal];
        if r != 1 {
            return None;
        }
        let u: Id = msg_send![&p, URL];
        if u.is_null() {
            return None;
        }
        let s: Id = msg_send![u, path];
        Some(text(s)).filter(|s| !s.is_empty())
    }
}
#[allow(dead_code)]
fn _keep(_: Retained<AnyObject>) {}
