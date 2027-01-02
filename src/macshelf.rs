//! Apps for the Mac that were added to Applications. They lie in one folder, which the apps themselves know as
//! /Applications, and show up wherever this PC's own apps do. Nothing is written anywhere else, so removing one is
//! moving its folder to the Trash.
use crate::pack::{self, Job};
use crate::sys::App;
use std::path::{Path, PathBuf};

/// What a disk image's shortcut to /Applications becomes here: an empty folder with this in it.
pub const MARK: &str = ".applications";
/// Beside the rest of what the layer keeps, which stays on this PC and doesn't wander with an account.
pub fn place() -> PathBuf { std::env::var_os("LOCALAPPDATA").map_or_else(crate::config::dir, |d| PathBuf::from(d).join("SimpleShell")).join("mac").join("root").join("Applications") }
fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() }
/// Whether this lies in Applications already.
pub fn here(p: &str) -> bool { Path::new(p).parent().is_some_and(|d| same(d, &place())) }
/// Whether this folder on an open image stands for Applications.
pub fn door(p: &str) -> bool { crate::images::inside(p) && Path::new(p).join(MARK).is_file() }
pub fn key(p: &Path) -> String { format!("mac:{}", p.to_string_lossy().to_lowercase()) }
/// All that were added.
pub fn all() -> Vec<App> { found(&place()) }
fn found(d: &Path) -> Vec<App> {
    std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| crate::images::mac_app(&p.to_string_lossy()))
        .map(|p| App { key: key(&p), name: p.file_stem().unwrap_or_default().to_string_lossy().into(), path: p.to_string_lossy().into(), ..Default::default() }).collect()
}
/// The one that is there already under the same name.
pub fn had(p: &str) -> Option<PathBuf> { let t = place().join(Path::new(p).file_name()?); t.exists().then_some(t) }
/// Adds one, in the background. An older one under that name makes room only when the new one is there as a whole.
pub fn add(p: &str) {
    let from = PathBuf::from(p);
    let n = from.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    pack::start(Job::new(format!("Adding “{n}” to Applications")), move |j| put(&from, &place(), j))
}
fn put(from: &Path, to: &Path, j: &Job) -> Result<PathBuf, String> {
    let name = from.file_name().ok_or("It has no name.")?;
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let all = weigh(from);
    pack::roomy(to, all)?;
    j.total.store(all.max(1), std::sync::atomic::Ordering::Relaxed);
    let part = pack::free(to, ".adding", "");
    if let Err(e) = copy(from, &part, j) { let _ = std::fs::remove_dir_all(&part); return Err(e) }
    let end = to.join(name);
    let old = pack::free(to, ".old", "");
    let busy = |_| "An older one is there and is still open. Quit it, and try again.".to_string();
    if end.exists() { if let Err(e) = std::fs::rename(&end, &old).map_err(busy) { let _ = std::fs::remove_dir_all(&part); return Err(e) } }
    if let Err(e) = std::fs::rename(&part, &end) { let _ = std::fs::rename(&old, &end); let _ = std::fs::remove_dir_all(&part); return Err(e.to_string()) }
    let _ = std::fs::remove_dir_all(old);
    Ok(end)
}
fn weigh(p: &Path) -> u64 { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { weigh(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum() }
fn copy(a: &Path, b: &Path, j: &Job) -> Result<(), String> {
    std::fs::create_dir(b).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(a).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let (p, t) = (e.path(), b.join(e.file_name()));
        // a link could lead anywhere, so only what is really in the app comes along
        if e.file_type().is_ok_and(|t| t.is_symlink()) { continue }
        if p.is_dir() { copy(&p, &t, j)? } else { let n = std::fs::copy(&p, &t).map_err(|e| e.to_string())?; j.on(n).map_err(|_| "Stopped".to_string())? }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn is_added_replaced_and_found() {
        let d = std::env::temp_dir().join(format!("sshell-macshelf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, to) = (d.join("image").join("Paper Boats.app"), d.join("Applications"));
        std::fs::create_dir_all(a.join("Contents").join("MacOS")).unwrap();
        std::fs::write(a.join("Contents").join("Info.plist"), "<plist/>").unwrap();
        std::fs::write(a.join("Contents").join("MacOS").join("Paper Boats"), "one").unwrap();
        let j = Job::new(String::new());
        let p = put(&a, &to, &j).unwrap();
        assert_eq!(found(&to).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Paper Boats"]);
        assert!(found(&to)[0].key.starts_with("mac:") && j.part() == 1.);
        // the newer one takes its place, and nothing is left of the older one
        std::fs::write(p.join("Contents").join("old"), "").unwrap();
        std::fs::write(a.join("Contents").join("MacOS").join("Paper Boats"), "two").unwrap();
        put(&a, &to, &j).unwrap();
        assert_eq!(std::fs::read_to_string(p.join("Contents").join("MacOS").join("Paper Boats")).unwrap(), "two");
        assert!(!p.join("Contents").join("old").exists());
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 1);
        // one that is stopped halfway leaves the one that was there
        let s = Job::new(String::new()); s.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(put(&a, &to, &s), Err("Stopped".into()));
        assert!(p.join("Contents").join("Info.plist").is_file() && std::fs::read_dir(&to).unwrap().count() == 1);
        let _ = std::fs::remove_dir_all(d);
    }
}
