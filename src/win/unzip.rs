//! Unpacks archives from the internet as soon as they are complete, when the person wants that.
use super::shellio::{hs, known, trash};
use super::{shield, Tx, Upd};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;

static ON: AtomicBool = AtomicBool::new(false);
static BIN: AtomicBool = AtomicBool::new(false);
/// Larger ones wait for a double click: nobody wants a surprise of many gigabytes.
const MOST: u64 = 4 << 30;

/// Kinds that hold files. Disc images and single packed files stay as they are.
fn fits(name: &str) -> bool {
    let l = name.to_lowercase();
    [".zip", ".7z", ".rar", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tar.zst", ".tzst"].iter().any(|e| l.len() > e.len() && l.ends_with(e))
}
/// Whether Windows says that a file came from the internet. One that somebody made or copied here has no such note.
fn foreign(p: &Path) -> bool {
    std::fs::read_to_string(format!("{}:Zone.Identifier", p.display())).is_ok_and(|s| s.lines().any(|l| matches!(l.trim(), "ZoneId=3" | "ZoneId=4")))
}
/// Nobody else has it open any more.
fn complete(p: &Path) -> bool {
    unsafe {
        CreateFileW(&hs(&p.to_string_lossy()), GENERIC_READ.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).map(|h| drop(CloseHandle(h))).is_ok()
    }
}
fn one(p: &Path, tx: &Tx) {
    // what the guard doesn't like is left to the guard
    if shield::check(p, true).0.odd() { return }
    let Ok(out) = crate::pack::quiet(p) else { return };
    if BIN.load(Relaxed) { trash(vec![p.to_string_lossy().into_owned()]) }
    let name = out.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut t = crate::views::notify::Toast::new("Finder", &format!("“{name}” is unpacked"), if BIN.load(Relaxed) { "The archive is in the Trash." } else { "It is in Downloads, beside the archive." }).icon("package-open");
    let open = if out.is_dir() { out.clone() } else { out.parent().unwrap_or(&out).to_path_buf() };
    t.go = Some(crate::sys::Cmd::Finder(open.to_string_lossy().into_owned()));
    tx.send(Upd::Toast(t))
}
/// Follows the settings; the watch over Downloads begins the first time it is wanted.
pub fn set(on: bool, bin: bool, tx: &Tx) {
    BIN.store(bin, Relaxed);
    crate::pack::BIN.store(bin, Relaxed);
    ON.store(on, Relaxed);
    static BEGUN: AtomicBool = AtomicBool::new(false);
    if !on || BEGUN.swap(true, Relaxed) { return }
    let Some(dir) = known("Downloads").map(PathBuf::from) else { return };
    let (t, rx) = mpsc::channel::<PathBuf>();
    let d = dir.clone();
    let _ = std::thread::Builder::new().stack_size(128 << 10).spawn(move || watch(d, t));
    let tx = tx.clone();
    std::thread::spawn(move || work(rx, tx));
}
fn work(rx: mpsc::Receiver<PathBuf>, tx: Tx) {
    super::shellio::com();
    let mut wait: HashMap<PathBuf, (Instant, u64)> = HashMap::new();
    loop {
        match if wait.is_empty() { rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected) } else { rx.recv_timeout(Duration::from_millis(700)) } {
            Ok(p) => { if ON.load(Relaxed) && wait.len() < 200 { wait.insert(p, (Instant::now(), 0)); } }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            _ => {}
        }
        // not while a game has the PC to itself
        if shield::CALM.load(Relaxed) { continue }
        for p in wait.keys().cloned().collect::<Vec<_>>() {
            let len = std::fs::metadata(&p).map_or(0, |m| m.len());
            let w = wait.get_mut(&p).unwrap();
            if len != w.1 { *w = (w.0, len); continue }
            // browsers write their note a moment after the file has its name
            if len > 0 && len <= MOST && w.0.elapsed() > Duration::from_millis(1500) && foreign(&p) && complete(&p) {
                wait.remove(&p);
                one(&p, &tx)
            } else if len == 0 || len > MOST || w.0.elapsed() > Duration::from_secs(if foreign(&p) { 3600 } else { 20 }) {
                wait.remove(&p);
            }
        }
    }
}
/// Waits, without using any processor time, for new files right in this folder.
fn watch(d: PathBuf, t: mpsc::Sender<PathBuf>) {
    unsafe {
        let Ok(h) = CreateFileW(&hs(&d.to_string_lossy()), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else { return };
        let mut b = vec![0u32; 2048];
        loop {
            let mut n = 0;
            if ReadDirectoryChangesW(h, b.as_mut_ptr() as *mut _, (b.len() * 4) as u32, false, FILE_NOTIFY_CHANGE_FILE_NAME, Some(&mut n), None, None).is_err() {
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
            let base = b.as_ptr() as *const u8;
            let mut at = 0usize;
            while n > 0 && at + 12 <= n as usize {
                let e = &*(base.add(at) as *const FILE_NOTIFY_INFORMATION);
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(e.FileName.as_ptr(), e.FileNameLength as usize / 2));
                // most browsers give a download its real name at the end
                if (e.Action == FILE_ACTION_ADDED || e.Action == FILE_ACTION_RENAMED_NEW_NAME) && fits(&name) && ON.load(Relaxed) && t.send(d.join(name)).is_err() { return }
                if e.NextEntryOffset == 0 { break }
                at += e.NextEntryOffset as usize
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_downloads_are_unpacked() {
        assert!(fits("Photos.ZIP") && fits("a.tar.gz") && !fits(".zip") && !fits("disc.iso") && !fits("log.gz") && !fits("a.zip.crdownload"));
        let d = std::env::temp_dir().join(format!("ss-unzip-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.zip");
        std::fs::write(&p, b"x").unwrap();
        assert!(!foreign(&p));
        std::fs::write(format!("{}:Zone.Identifier", p.display()), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/a.zip\r\n").unwrap();
        assert!(foreign(&p) && complete(&p));
        let open = std::fs::File::open(&p).unwrap();
        assert!(!complete(&p));
        drop(open);
        let _ = std::fs::remove_dir_all(d);
    }
}
