//! The disk cleaner: caches and leftovers that programs make again by themselves. Every place it touches is written
//! down here. It never follows links, never leaves those places, and passes over whatever is in use.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    pub icon: &'static str,
    /// Ticked to begin with
    pub on: bool,
    /// Windows asks for permission first
    pub admin: bool,
}
const fn k(id: &'static str, name: &'static str, note: &'static str, icon: &'static str, on: bool, admin: bool) -> Kind {
    Kind { id, name, note, icon, on, admin }
}
#[cfg(not(target_os = "macos"))]
pub const ALL: &[Kind] = &[
    k("temp", "Temporary files", "Left by apps and installers, and not touched for a day", "clock-3", true, false),
    k("updates", "Leftovers of Windows updates", "Downloads and logs of updates that are finished, older than ten days", "refresh-cw", true, true),
    k("own", "Leftovers of Simple Shell", "Old copies from updates, and pictures it can draw again", "shell", true, false),
    k("browsers", "Browser caches", "Copies of web pages. You stay signed in, and history stays", "globe", true, false),
    k("apps", "App caches", "Discord, Slack, Teams, Spotify's web cache, Steam's web cache and code editors", "layers", true, false),
    k("crash", "Error reports", "What was written down when apps crashed", "triangle-alert", true, false),
    k("shaders", "Graphics caches", "Games make them again, which can stutter the first time", "gamepad-2", false, false),
    k("thumbs", "Small previews", "Windows draws them again when you open a folder", "image", false, false),
    k("oldwin", "The previous Windows", "After this you can't go back to the version before the last big update", "history", false, true),
    k("bin", "Recycle Bin", "Everything in it, for good", "trash-2", false, false),
];
#[cfg(target_os = "macos")]
pub const ALL: &[Kind] = &[
    k("temp", "App caches", "Copies apps make again, and not touched for three days", "clock-3", true, false),
    k("own", "Leftovers of Simple Shell", "Pictures it can draw again", "shell", true, false),
    k("crash", "Logs and error reports", "Older than a week", "triangle-alert", true, false),
    k("shaders", "Xcode's build files", "Made again the next time you build", "code", false, false),
    k("bin", "Trash", "Everything in it, for good", "trash-2", false, false),
];
pub fn find(id: &str) -> Option<&'static Kind> {
    ALL.iter().find(|k| k.id == id)
}
/// A folder to empty: what is in it goes, the folder stays.
struct Place {
    at: PathBuf,
    /// Only what hasn't been touched for this many hours
    hours: u64,
    /// Only files whose name passes, right in the folder
    only: Option<fn(&str) -> bool>,
}
fn env(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute())
}
fn places(id: &str) -> Vec<Place> {
    let mut v = vec![];
    let mut add = |p: Option<PathBuf>, hours| {
        if let Some(at) = p {
            v.push(Place { at, hours, only: None })
        }
    };
    let own: fn(&str) -> bool = |n| (n.starts_with("scene-") || n.starts_with("live-") || n.starts_with("wall-") || n.starts_with("custom-")) && n.ends_with(".png") || n == "slow.log";
    #[cfg(not(target_os = "macos"))]
    {
        let local = env("LOCALAPPDATA");
        let roam = env("APPDATA");
        let win = env("WINDIR");
        let disk = win.as_ref().and_then(|w| w.parent().map(Path::to_path_buf));
        let l = |s: &str| local.as_ref().map(|p| p.join(s));
        let a = |s: &str| roam.as_ref().map(|p| p.join(s));
        let w = |s: &str| win.as_ref().map(|p| p.join(s));
        // what Chrome and everything built like it keeps only to be faster
        const CHROME: &[&str] = &["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "ShaderCache", "GrShaderCache", "GraphiteDawnCache"];
        match id {
            "temp" => {
                add(l("Temp"), 24);
                add(l("Microsoft\\Windows\\INetCache\\IE"), 24);
                add(l("CrashReportClient\\Saved\\Crashes"), 24)
            }
            "updates" => {
                for p in ["SoftwareDistribution\\Download", "SoftwareDistribution\\DeliveryOptimization", "ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache", "Logs\\CBS", "Logs\\WindowsUpdate", "Panther\\UnattendGC"] {
                    add(w(p), 240)
                }
                add(w("Temp"), 48);
                for p in ["$Windows.~WS", "$Windows.~BT", "$GetCurrent"] {
                    add(disk.as_ref().map(|d| d.join(p)), 240)
                }
            }
            "browsers" => {
                for b in ["Google\\Chrome\\User Data", "Microsoft\\Edge\\User Data", "BraveSoftware\\Brave-Browser\\User Data", "Vivaldi\\User Data", "Chromium\\User Data", "imput\\Helium\\User Data", "Wayfarer\\EBWebView", "Arc\\User Data"] {
                    let Some(b) = l(b) else { continue };
                    for c in CHROME {
                        add(Some(b.join(c)), 0)
                    }
                    for p in std::fs::read_dir(&b).into_iter().flatten().flatten() {
                        let n = p.file_name().to_string_lossy().into_owned();
                        if n == "Default" || n == "Guest Profile" || n.starts_with("Profile ") {
                            for c in CHROME {
                                add(Some(p.path().join(c)), 0)
                            }
                        }
                    }
                }
                for b in ["Mozilla\\Firefox\\Profiles", "Wayfarer\\Profiles", "Wayfarer\\Wayfarer\\Profiles", "Opera Software\\Opera Stable", "Opera Software\\Opera GX Stable"] {
                    let Some(b) = l(b) else { continue };
                    for c in ["Cache", "Code Cache", "GPUCache"] {
                        add(Some(b.join(c)), 0)
                    }
                    for p in std::fs::read_dir(&b).into_iter().flatten().flatten() {
                        for c in ["cache2", "startupCache", "shader-cache"] {
                            add(Some(p.path().join(c)), 0)
                        }
                    }
                }
            }
            "apps" => {
                for p in ["discord", "discordptb", "discordcanary", "Slack", "Code", "Cursor", "Microsoft\\Teams", "obsidian", "Notion"] {
                    let Some(p) = a(p) else { continue };
                    for c in CHROME.iter().chain(&["CachedData", "CachedExtensionVSIXs", "Service Worker\\ScriptCache"]) {
                        add(Some(p.join(c)), 0)
                    }
                }
                add(l("Spotify\\Browser\\Cache"), 0);
                add(l("Steam\\htmlcache\\Cache"), 0);
                add(l("Steam\\htmlcache\\Code Cache"), 0)
            }
            "crash" => {
                add(l("CrashDumps"), 0);
                add(l("Microsoft\\Windows\\WER\\ReportArchive"), 0);
                add(l("Microsoft\\Windows\\WER\\ReportQueue"), 0)
            }
            "shaders" => {
                for p in ["D3DSCache", "NVIDIA\\DXCache", "NVIDIA\\GLCache", "AMD\\DxCache", "AMD\\DxcCache", "AMD\\GLCache", "AMD\\VkCache", "Intel\\ShaderCache"] {
                    add(l(p), 0)
                }
            }
            "thumbs" => {
                if let Some(at) = l("Microsoft\\Windows\\Explorer") {
                    v.push(Place { at, hours: 0, only: Some(|n| (n.starts_with("thumbcache_") || n.starts_with("iconcache_")) && n.ends_with(".db")) })
                }
            }
            "own" => {
                v.push(Place { at: crate::config::dir(), hours: 72, only: Some(own) });
                if let Some(at) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
                    v.push(Place { at, hours: 1, only: Some(|n| n == "simple-shell.old.exe" || n == "simple-shell.new.exe") })
                }
                v.push(Place { at: crate::config::dir().join("maps"), hours: 720, only: None })
            }
            "oldwin" => {
                if let Some(d) = disk {
                    v.push(Place { at: d.join("Windows.old"), hours: 0, only: None })
                }
            }
            _ => {}
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = env("HOME");
        let h = |s: &str| home.as_ref().map(|p| p.join(s));
        match id {
            "temp" => add(h("Library/Caches"), 72),
            "crash" => {
                add(h("Library/Logs"), 168);
                add(h("Library/Application Support/CrashReporter"), 168)
            }
            "shaders" => add(h("Library/Developer/Xcode/DerivedData"), 0),
            "own" => {
                v.push(Place { at: crate::config::dir(), hours: 72, only: Some(own) });
                v.push(Place { at: crate::config::dir().join("maps"), hours: 720, only: None })
            }
            _ => {}
        }
    }
    v
}
/// Goes through a place, deepest first. `f` gets every file that qualifies, then every folder that might be empty.
fn walk(p: &Place, f: &mut dyn FnMut(&Path, Option<u64>)) {
    // the place itself must be real: a link there would lead somewhere we never meant
    if !std::fs::symlink_metadata(&p.at).is_ok_and(|m| m.is_dir()) || std::fs::canonicalize(&p.at).is_ok_and(|c| c.parent().is_none()) {
        return;
    }
    fn go(d: &Path, p: &Place, deep: u8, f: &mut dyn FnMut(&Path, Option<u64>)) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(ty) = e.file_type() else { continue };
            if ty.is_symlink() {
                continue;
            }
            if ty.is_dir() {
                if p.only.is_none() && deep < 40 {
                    go(&e.path(), p, deep + 1, f);
                    f(&e.path(), None)
                }
                continue;
            }
            if p.only.is_some_and(|o| !o(&e.file_name().to_string_lossy())) {
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            let old = p.hours == 0 || m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > p.hours * 3600);
            if old {
                f(&e.path(), Some(crate::disk::size(&m)))
            }
        }
    }
    go(&p.at, p, 0, f)
}
/// How much there is to gain, and in how many files.
pub fn measure(id: &str) -> (u64, u32) {
    let mut t = (0, 0);
    for p in places(id) {
        walk(&p, &mut |_, n| {
            if let Some(n) = n {
                t.0 += n;
                t.1 += 1
            }
        })
    }
    t
}
/// Empties a kind of place. Returns what was gained and how many files were in use.
pub fn sweep(id: &str, done: &AtomicU64) -> (u64, u32) {
    let mut t = (0, 0);
    for p in places(id) {
        walk(&p, &mut |at, n| match n {
            Some(n) => {
                if std::fs::remove_file(at).is_ok() {
                    t.0 += n;
                    done.fetch_add(n, Relaxed);
                } else {
                    t.1 += 1
                }
            }
            // only empty folders can go this way
            None => drop(std::fs::remove_dir(at)),
        })
    }
    t
}
/// A round of cleaning, seen from the window.
#[derive(Default)]
pub struct Round {
    pub sizes: Mutex<std::collections::HashMap<&'static str, (u64, u32)>>,
    pub busy: std::sync::atomic::AtomicBool,
    pub done: AtomicU64,
    /// What came of it, once it is over
    pub said: Mutex<String>,
}
pub fn round() -> &'static Arc<Round> {
    static R: std::sync::OnceLock<Arc<Round>> = std::sync::OnceLock::new();
    R.get_or_init(Default::default)
}
impl Round {
    /// Looks at every place, away from the interface.
    pub fn look(self: &Arc<Self>) {
        for k in ALL.iter().filter(|k| k.id != "bin") {
            let me = self.clone();
            std::thread::spawn(move || {
                let n = measure(k.id);
                me.sizes.lock().unwrap().insert(k.id, n);
            });
        }
    }
    pub fn go(self: &Arc<Self>, ids: Vec<&'static str>) {
        if self.busy.swap(true, Relaxed) {
            return;
        }
        self.done.store(0, Relaxed);
        *self.said.lock().unwrap() = String::new();
        let me = self.clone();
        std::thread::spawn(move || {
            let (mut got, mut used, mut no) = (0u64, 0u32, String::new());
            let (admin, plain): (Vec<_>, Vec<_>) = ids.iter().copied().filter(|i| *i != "bin").partition(|i| find(i).is_some_and(|k| k.admin));
            for i in &plain {
                let r = sweep(i, &me.done);
                got += r.0;
                used += r.1
            }
            if !admin.is_empty() {
                let was: u64 = admin.iter().map(|i| measure(i).0).sum();
                match ask_admin(&admin) {
                    Ok(()) => got += was.saturating_sub(admin.iter().map(|i| measure(i).0).sum()),
                    Err(e) => no = format!(" {e}"),
                }
            }
            for i in ids.iter().filter(|i| **i != "bin") {
                let n = measure(i);
                me.sizes.lock().unwrap().insert(i, n);
            }
            let s = format!("{} freed.{}{no}", crate::plat::size_str(got), if used > 0 { format!(" {used} file{} in use, and stayed.", if used == 1 { " was" } else { "s were" }) } else { String::new() });
            *me.said.lock().unwrap() = s;
            me.busy.store(false, Relaxed)
        });
    }
}
fn ask_admin(ids: &[&str]) -> Result<(), String> {
    #[cfg(windows)]
    return crate::win::update::wait_for(crate::win::update::elevated(&format!("--clean {}", ids.join(" ")))?);
    #[cfg(not(windows))]
    {
        let _ = ids;
        Ok(())
    }
}
/// The part that runs as administrator. It takes names of kinds, never paths.
pub fn helper(ids: &[String]) -> i32 {
    let done = AtomicU64::new(0);
    for i in ids {
        match find(i) {
            Some(k) if k.id == "oldwin" => {
                #[cfg(windows)]
                {
                    // Windows' own cleaner knows how to take an old Windows apart
                    use std::os::windows::process::CommandExt;
                    let p = PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("System32\\cleanmgr.exe");
                    let _ = std::process::Command::new(p).arg("/autoclean").creation_flags(0x0800_0000).status();
                }
            }
            Some(k) if k.admin => drop(sweep(k.id, &done)),
            _ => return 2,
        }
    }
    0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stays_inside_and_spares_what_is_new() {
        let d = std::env::temp_dir().join(format!("ss-clean-{}", std::process::id()));
        std::fs::create_dir_all(d.join("cache/deep")).unwrap();
        std::fs::create_dir_all(d.join("mine")).unwrap();
        for f in ["cache/a", "cache/deep/b", "cache/new", "mine/photo.jpg"] {
            std::fs::write(d.join(f), vec![7; 9000]).unwrap()
        }
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86400);
        for f in ["cache/a", "cache/deep/b"] {
            std::fs::File::options().write(true).open(d.join(f)).unwrap().set_modified(old).unwrap()
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("mine"), d.join("cache/link")).unwrap();
        let p = Place { at: d.join("cache"), hours: 24, only: None };
        let mut gone = vec![];
        walk(&p, &mut |a, n| match n {
            Some(_) => {
                gone.push(a.file_name().unwrap().to_string_lossy().into_owned());
                std::fs::remove_file(a).unwrap()
            }
            None => drop(std::fs::remove_dir(a)),
        });
        gone.sort();
        assert_eq!(gone, ["a", "b"]);
        assert!(d.join("cache/new").is_file() && !d.join("cache/deep").exists() && d.join("mine/photo.jpg").is_file());
        // a place that is itself a link is left alone
        #[cfg(unix)]
        {
            let p = Place { at: d.join("cache/link"), hours: 0, only: None };
            walk(&p, &mut |_, _| panic!("followed a link"));
        }
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(helper(&["temp".into()]), 2, "only what needs it runs as administrator");
        assert_eq!(helper(&["C:\\Users".into()]), 2);
        assert!(ALL.iter().all(|k| k.id == "bin" || k.on || !k.note.is_empty()));
    }
}
