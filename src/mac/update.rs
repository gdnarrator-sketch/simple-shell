//! Fetching new versions of Simple Shell from GitHub on a Mac.
use super::ffi::run;
use super::{Tx, Upd};
use crate::sys::*;
use crate::update::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

type Res<T> = Result<T, String>;
/// curl comes with macOS. Redirects are followed, never down to plain HTTP.
fn get(url: &str, max: u64) -> Res<Vec<u8>> {
    if !url.starts_with("https://") {
        return Err("Only secure addresses are used.".into());
    }
    let m = max.to_string();
    let o = std::process::Command::new("/usr/bin/curl")
        .args(["-sSL", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", &m, "--max-time", "600", "-A", crate::plat::AGENT, "-H", "Accept: application/vnd.github+json, application/octet-stream", "-w", "%{stderr}%{http_code}", url])
        .output()
        .map_err(|e| e.to_string())?;
    let code = String::from_utf8_lossy(&o.stderr);
    match code.get(code.len().saturating_sub(3)..).unwrap_or("") {
        "200" if o.status.success() => Ok(o.stdout),
        "404" => Err("No releases were found for that repository.".into()),
        "403" | "429" => Err("GitHub is limiting requests. Try again in an hour.".into()),
        _ => Err("Couldn't reach GitHub. Check your internet connection.".into()),
    }
}
pub fn ask(url: &str, max: u64) -> Option<Vec<u8>> {
    get(url, max).ok()
}
/// Only the status and tag, without a body, so the full answer is fetched just when it has changed.
fn latest(name: &str, test: bool) -> Res<Release> {
    latest_with(name, test, |url, tag| {
        let head = |tag: &str| -> (String, String) {
            let o = std::process::Command::new("/usr/bin/curl")
                .args(["-sI", "--proto", "=https", "--max-time", "20", "-A", crate::plat::AGENT, "-H", &format!("If-None-Match: {tag}"), url])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                .unwrap_or_default();
            let code = o.split_whitespace().nth(1).unwrap_or("").to_string();
            let etag = o.lines().find_map(|l| l.split_once(':').filter(|k| k.0.eq_ignore_ascii_case("etag")).map(|k| k.1.trim().to_string())).unwrap_or_default();
            (code, etag)
        };
        let (code, etag) = head(if tag.is_empty() { "none" } else { tag });
        if code == "304" && !tag.is_empty() {
            return Ok(None);
        }
        Ok(Some((get(url, 4 << 20)?, etag)))
    })
}
static BUSY: AtomicBool = AtomicBool::new(false);
fn job(tx: Tx, f: impl FnOnce(&Tx) + Send + 'static) {
    if !BUSY.swap(true, Relaxed) {
        std::thread::spawn(move || {
            f(&tx);
            BUSY.store(false, Relaxed)
        });
    }
}
pub fn check(tx: Tx, name: String, test: bool, quiet: bool) {
    job(tx, move |tx| {
        let r = latest(&name, test);
        if quiet && r.is_err() {
            return; // offline, most likely; the next round tries again
        }
        tx.send(Upd::Up(Box::new(move |u| {
            u.checked = chrono::Local::now().format("%B %-d, %-I:%M %p").to_string();
            match r {
                Ok(r) if offer(&r.version, VERSION, test) => {
                    u.state = UpState::Available;
                    u.version = r.version;
                    u.notes = r.notes;
                    u.size = r.size
                }
                Ok(_) => u.state = UpState::Current,
                Err(e) => u.state = UpState::Failed(e),
            }
        })))
    })
}
/// The .app this program runs from.
pub fn bundle() -> Option<PathBuf> {
    let e = std::env::current_exe().ok()?;
    e.ancestors().find(|p| p.extension().map_or(false, |x| x == "app")).map(|p| p.into())
}
pub fn old() -> Option<PathBuf> {
    bundle().map(|b| b.with_file_name("Simple Shell (previous).app"))
}
/// Downloads, verifies and swaps in the new app. The guard process then starts it.
pub fn install(tx: Tx, name: String, test: bool) {
    job(tx, move |tx| {
        let say = |p: f32, m: &str| {
            let m = m.to_string();
            tx.send(Upd::Up(Box::new(move |u| {
                u.pct = p;
                u.msg = m
            })))
        };
        let r = (|| -> Res<()> {
            let app = bundle().ok_or("Move Simple Shell to the Applications folder first.")?;
            say(0.05, "Looking for the latest version");
            let r = latest(&name, test)?;
            if !offer(&r.version, VERSION, test) {
                return Err("You already have the latest version.".into());
            }
            say(0.15, "Downloading");
            let b = get(&r.url, 200 << 20)?;
            say(0.7, "Checking the download");
            verify(&b, &r.sha256)?;
            let dir = app.with_file_name(format!(".simple-shell-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).map_err(|_| "Simple Shell's folder can't be changed.")?;
            let go = || -> Res<()> {
                let z = dir.join("new.zip");
                std::fs::write(&z, &b).map_err(|e| e.to_string())?;
                run("/usr/bin/ditto", &["-xk", &z.to_string_lossy(), &dir.to_string_lossy()]).ok_or("The download couldn't be opened.")?;
                let new = dir.join("Simple Shell.app");
                if !new.join("Contents/MacOS/simple-shell").is_file() {
                    return Err("The download has no Simple Shell app.".into());
                }
                say(0.9, "Installing");
                let old = old().unwrap();
                let _ = std::fs::remove_dir_all(&old);
                std::fs::rename(&app, &old).map_err(|_| "Simple Shell's folder can't be changed.")?;
                if std::fs::rename(&new, &app).is_err() {
                    let _ = std::fs::rename(&old, &app);
                    return Err("The new version couldn't be put in place.".into());
                }
                Ok(())
            };
            let r = go();
            let _ = std::fs::remove_dir_all(&dir);
            r
        })();
        match r {
            Ok(()) => {
                say(1., "Restarting Simple Shell");
                std::thread::sleep(std::time::Duration::from_millis(900));
                tx.send(Upd::Restart)
            }
            Err(e) => tx.send(Upd::Up(Box::new(move |u| u.state = UpState::Failed(e)))),
        }
    })
}
