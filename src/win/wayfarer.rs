//! Finds, installs and opens Wayfarer, the browser that goes with the shell.
use super::shellio::{com, hs};
use super::{Tx, Upd};
use crate::sys::Wayfarer;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

const REPO: &str = "gdnarrator-sketch/wayfarer";
type Res<T> = std::result::Result<T, String>;
fn home() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Programs")
}
fn folder(edition: &str) -> PathBuf {
    home().join(if edition == "firefox" { "Wayfarer" } else { "Wayfarer Chromium" })
}
fn exe(edition: &str) -> PathBuf {
    folder(edition).join(if edition == "firefox" { "Wayfarer.exe" } else { "wayfarer.exe" })
}
/// An edition that came in the same folder as the shell.
fn bundle(edition: &str) -> Option<PathBuf> {
    let d = std::env::current_exe().ok()?.with_file_name(folder(edition).file_name()?);
    (d != folder(edition) && d.join("Wayfarer.exe").exists() && (edition != "firefox" || d.join("xul.dll").exists())).then_some(d)
}
fn choice() -> PathBuf {
    crate::config::dir().join("wayfarer.txt")
}
pub fn find() -> Wayfarer {
    let last = std::fs::read_to_string(choice()).unwrap_or_default();
    let mut l = ["firefox", "chromium"];
    if last.trim() == "chromium" {
        l.reverse()
    }
    let have = l.into_iter().find(|e| exe(e).exists());
    Wayfarer { path: have.map(|e| exe(e).to_string_lossy().into()), edition: have.unwrap_or("").into(), bundled: bundle("firefox").is_some(), ..Default::default() }
}
fn list(d: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { list(&p, out) } else { out.push(p) }
    }
}
fn shortcut(target: &Path) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&hs(&target.to_string_lossy()))?;
        l.SetWorkingDirectory(&hs(&target.parent().unwrap_or(target).to_string_lossy()))?;
        l.SetDescription(w!("A quiet, private browser"))?;
        let p = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Start Menu\\Programs\\Wayfarer.lnk");
        l.cast::<IPersistFile>()?.Save(&hs(&p.to_string_lossy()), true)
    }
}
/// Puts new files beside the old ones first, so a failure leaves the old version working.
fn place(edition: &str, fill: impl FnOnce(&Path) -> Res<()>) -> Res<PathBuf> {
    let to = folder(edition);
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    let _ = std::fs::remove_dir_all(&new);
    let _ = std::fs::remove_dir_all(&old);
    std::fs::create_dir_all(&new).map_err(|e| format!("Couldn't make its folder: {e}"))?;
    if let Err(e) = fill(&new) {
        let _ = std::fs::remove_dir_all(&new);
        return Err(e);
    }
    if to.exists() && std::fs::rename(&to, &old).is_err() {
        let _ = std::fs::remove_dir_all(&new);
        return Err("Close Wayfarer first, then try again.".into());
    }
    std::fs::rename(&new, &to).map_err(|e| {
        let _ = std::fs::rename(&old, &to);
        format!("Couldn't finish installing: {e}")
    })?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(exe(edition))
}
pub fn install(tx: Tx, edition: String) {
    std::thread::spawn(move || {
        com();
        let say = |p: f32| tx.send(Upd::Wayfarer(Box::new(move |w| w.busy = Some(p))));
        tx.send(Upd::Wayfarer(Box::new(|w| {
            w.busy = Some(0.01);
            w.error.clear()
        })));
        let r = (|| -> Res<PathBuf> {
            if let Some(src) = bundle(&edition) {
                return place(&edition, |to| {
                    let mut l = vec![];
                    list(&src, &mut l);
                    let n = l.len().max(1) as f32;
                    for (i, f) in l.iter().enumerate() {
                        let d = to.join(f.strip_prefix(&src).unwrap_or(f));
                        d.parent().map(std::fs::create_dir_all);
                        std::fs::copy(f, &d).map_err(|e| format!("Couldn't copy {}: {e}", f.file_name().unwrap_or_default().to_string_lossy()))?;
                        if i % 6 == 0 { say(i as f32 / n) }
                    }
                    Ok(())
                });
            }
            // the Firefox edition has only been out as a test version so far
            let name = if edition == "firefox" { "wayfarer-firefox-windows.zip" } else { "wayfarer-windows.zip" };
            let a = super::update::asset(REPO, name, crate::update::testing() || edition == "firefox").map_err(|e| if e.contains("has no") && edition == "firefox" { "The Firefox edition couldn't be found. Try again later, or take the Chromium one.".to_string() } else { e })?;
            let total = a.size.max(1) as f32;
            let zip = super::update::get(&a.url, 400 << 20, &mut |n| say(0.85 * (n as f32 / total).min(1.)))?;
            crate::update::verify(&zip, &a.sha256)?;
            say(0.9);
            place(&edition, |to| unzip(&zip, to))
        })();
        let ok = r.is_ok();
        if let Ok(p) = &r {
            let _ = std::fs::write(choice(), &edition);
            let _ = shortcut(p);
        }
        tx.send(Upd::Wayfarer(Box::new(move |w| {
            *w = find();
            if let Err(e) = r {
                w.error = e
            }
        })));
        tx.send(Upd::WayfarerDone(ok))
    });
}
/// Unpacks into `to`, dropping the zip's single top folder. Names that point elsewhere are refused.
fn unzip(zip: &[u8], to: &Path) -> Res<()> {
    let bad = |_| "The download isn't a valid zip.".to_string();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(bad)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(bad)?;
        let Some(p) = f.enclosed_name() else { return Err("The download has unsafe file names.".into()) };
        let p: PathBuf = p.components().skip(1).collect();
        if p.as_os_str().is_empty() || f.is_dir() {
            continue;
        }
        let d = to.join(p);
        d.parent().map(std::fs::create_dir_all);
        let mut o = std::fs::File::create(&d).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut o).map_err(|e| e.to_string())?;
    }
    Ok(())
}
