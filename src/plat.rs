//! File and shell services used by the views, with a plain fallback off Windows.

/// True on a Mac. SS_MAC=1 pretends, so its screens can be drawn and tested anywhere.
pub fn mac() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::MAC.with(|m| m.get());
    #[cfg(not(target_arch = "wasm32"))]
    {
    static M: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *M.get_or_init(|| cfg!(target_os = "macos") || std::env::var_os("SS_MAC").is_some())
    }
}
/// Wording for the system underneath.
pub fn os(s: &str) -> String {
    if !mac() {
        return s.into();
    }
    [("Windows account", "Mac account"), ("Windows Account", "Mac Account"), ("Windows Settings", "System Settings"), ("your Windows apps", "your plugins"), ("This PC", "This Mac"), ("this PC", "this Mac"), ("The PC", "The Mac"), ("your PC", "your Mac"), ("Recycle Bin", "Trash"), ("Windows", "macOS")].iter().fold(s.to_string(), |s, (a, b)| s.replace(a, b))
}
/// Who is asking, as the map services want to know.
pub const AGENT: &str = concat!("SimpleShell/", env!("CARGO_PKG_VERSION"), " (+https://github.com/gdnarrator-sketch/simple-shell)");
/// Fetches a public address, nothing sent along. None for any kind of failure.
pub fn ask(url: &str, max: usize) -> Option<Vec<u8>> {
    #[cfg(windows)]
    return crate::win::update::ask(url, max, "");
    #[cfg(target_os = "macos")]
    return crate::mac::update::ask(url, max as u64);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (url, max);
        None
    }
}
/// The first picture of a video, or why there is none.
pub fn frame(p: &std::path::Path) -> Result<crate::gfx::Pixmap, String> {
    #[cfg(windows)]
    return crate::win::film::frame(p);
    #[cfg(not(windows))]
    {
        let _ = p;
        crate::gfx::Pixmap::new(320, 180).ok_or_else(String::new)
    }
}
/// Whether videos can play in a window of ours.
pub const REELS: bool = cfg!(windows) || cfg!(test);
/// Asks whoever sits here to prove who they are: face, fingerprint or PIN. Fine right away where Windows has none of them.
pub fn prove(why: &str) -> Result<(), String> {
    #[cfg(windows)]
    return crate::win::shellio::prove(why);
    #[cfg(not(windows))]
    { let _ = why; Err("This needs Windows.".into()) }
}
#[cfg(not(target_arch = "wasm32"))]
/// Listens, and writes what it hears to this file.
pub fn mic(to: std::path::PathBuf) -> Option<Box<dyn crate::views::suite::recorder::Mic>> {
    #[cfg(windows)]
    return Some(Box::new(crate::win::mic::Mic::start(to)));
    #[cfg(not(windows))]
    { let _ = to; None }
}
#[cfg(not(target_arch = "wasm32"))]
pub fn cam(which: usize) -> Option<Box<dyn crate::views::suite::camera::Cam>> {
    #[cfg(windows)]
    return Some(Box::new(crate::win::mic::Cam::start(which)));
    #[cfg(not(windows))]
    { let _ = which; None }
}
/// Text that no list of what was copied may keep.
pub fn set_clip_secret(s: &str) {
    #[cfg(windows)]
    crate::win::shellio::set_clip_secret(s);
    #[cfg(not(windows))]
    set_clip_text(s)
}
#[cfg(not(target_arch = "wasm32"))]
/// The pages of a document. Fails with true when it wants a password.
pub fn leaves(p: &std::path::Path, pass: &str) -> Result<Box<dyn crate::views::suite::reader::Leaves>, bool> {
    #[cfg(windows)]
    return crate::win::pdf::Pdf::open(p, pass).map(|p| Box::new(p) as _);
    #[cfg(not(any(windows, target_os = "macos")))]
    return { let _ = pass; crate::views::suite::reader::Tool2::open(p).map(|p| Box::new(p) as _).ok_or(false) };
    #[cfg(target_os = "macos")]
    { let _ = (p, pass); Err(false) }
}
/// Starts a video, for its window.
pub fn reel(p: &str) -> Option<Box<dyn crate::views::movie::Reel>> {
    #[cfg(windows)]
    return crate::win::film::Movie::open(std::path::Path::new(p)).ok().map(|m| Box::new(m) as _);
    #[cfg(not(windows))]
    {
        let _ = p;
        None
    }
}
/// Writes pictures as a film, an MP4 without sound.
pub fn film(to: &std::path::Path, l: &[std::sync::Arc<crate::gfx::Pixmap>], fps: f32) -> Result<(), String> {
    #[cfg(windows)]
    return crate::win::reel::film(to, l, fps);
    #[cfg(not(windows))]
    {
        let _ = (to, l, fps);
        Err("films need Windows".into())
    }
}
/// What reads films and sound files for Simple Cut.
#[cfg(not(target_arch = "wasm32"))]
pub fn film_source() -> Option<Box<dyn crate::cut::Source>> {
    #[cfg(windows)]
    return Some(Box::new(crate::win::cutter::Deep::new()));
    #[cfg(not(windows))]
    crate::cut::files::Tool3::open().map(|t| Box::new(t) as _)
}
/// And what writes them.
#[cfg(not(target_arch = "wasm32"))]
pub fn film_out(to: &std::path::Path, size: (u32, u32), fps: f32, rate: u32, new: bool) -> Result<Box<dyn crate::cut::out::Sink>, String> {
    #[cfg(windows)]
    return crate::win::cutter::Out::new(to, size, fps, rate, new).map(|o| Box::new(o) as _);
    #[cfg(not(windows))]
    crate::cut::files::Pipe::new(to, size, fps, rate, new).map(|o| Box::new(o) as _)
}
/// Lets Microsoft's package manager do something. Says whether it went well, and what it printed.
#[cfg(not(target_arch = "wasm32"))]
pub fn winget(a: &[String]) -> Result<(bool, String), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // only the one Windows put there, never another program of that name
        let exe = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Microsoft").join("WindowsApps").join("winget.exe")).filter(|p| std::fs::symlink_metadata(p).is_ok()).ok_or("Microsoft's package manager isn't on this PC")?;
        let o = std::process::Command::new(exe).args(a).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
        return Ok((o.status.success(), format!("{}\n{}\n{:#x}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(0))));
    }
    #[cfg(not(windows))]
    { let _ = a; Err("This needs Windows".into()) }
}
/// Whether the helper for videos on websites is there.
#[cfg(not(target_arch = "wasm32"))]
pub fn fetcher() -> bool {
    #[cfg(windows)]
    return crate::win::cutter::helper().is_some();
    #[cfg(not(windows))]
    false
}
/// Brings the video behind a link into a folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn fetch(j: &crate::fetch::Job, to: &std::path::Path, all: bool) -> Result<std::path::PathBuf, String> {
    #[cfg(windows)]
    return crate::win::cutter::fetch(j, to, all);
    #[cfg(not(windows))]
    { let _ = (j, to, all); Err("This needs Windows".into()) }
}
/// Plays sound as it is made: `fill` is asked for the next samples, and tells whether there are more.
#[cfg(not(target_arch = "wasm32"))]
pub fn speaker(fill: Box<dyn FnMut(&mut [[f32; 2]]) + Send>) -> Option<Box<dyn crate::cut::play::Speaker>> {
    #[cfg(windows)]
    return crate::win::cutter::Voice::start(fill).map(|v| Box::new(v) as _);
    #[cfg(not(windows))]
    { let _ = fill; None }
}
/// The person's Downloads folder.
pub fn downloads() -> Option<std::path::PathBuf> {
    let h = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    let d = std::path::PathBuf::from(h).join("Downloads");
    d.is_dir().then_some(d)
}
/// The graphics card drawing the glass, when one is.
pub fn glass_card() -> Option<String> {
    #[cfg(windows)]
    return crate::win::gpu::name();
    #[cfg(not(windows))]
    None
}
#[cfg(target_os = "macos")]
pub use crate::mac::shellio::*;
#[cfg(windows)]
pub use crate::win::shellio::*;

#[cfg(not(any(windows, target_os = "macos")))]
mod other {
    use crate::gfx::Pixmap;
    use crate::sys::Drive;
    use std::path::Path;
    pub fn icon(_p: &str, _px: u32) -> Option<Pixmap> {
        None
    }
    pub fn known(n: &str) -> Option<String> {
        let h = std::env::var("SS_HOME").or_else(|_| std::env::var("HOME")).ok()?;
        if n == "Home" {
            return Some(h);
        }
        let p = Path::new(&h).join(n);
        p.exists().then(|| p.to_string_lossy().into())
    }
    pub fn drives() -> Vec<Drive> {
        vec![Drive { root: "/".into(), name: "Windows".into(), total: 512 << 30, free: 211 << 30, ..Default::default() }]
    }
    pub fn trash(p: Vec<String>) {
        for x in p {
            let _ = std::fs::remove_file(&x);
        }
    }
    pub fn transfer(src: Vec<String>, dst: String, mv: bool) {
        for s in src {
            let t = Path::new(&dst).join(Path::new(&s).file_name().unwrap_or_default());
            let _ = if mv { std::fs::rename(&s, &t) } else { std::fs::copy(&s, &t).map(|_| ()) };
        }
    }
    pub fn clip_files(_p: &[String], _cut: bool) {}
    pub fn paste_files() -> Option<(Vec<String>, bool)> {
        None
    }
    pub fn clip_text() -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return crate::guest::ask_text("paste", "");
        #[cfg(not(target_arch = "wasm32"))]
        None
    }
    pub fn set_clip_text(_s: &str) {
        #[cfg(target_arch = "wasm32")]
        crate::guest::ask("copy", _s);
    }
    pub fn is_hidden(p: &std::fs::DirEntry) -> bool {
        p.file_name().to_string_lossy().starts_with('.')
    }
    pub fn trash_items() -> Vec<(String, String)> {
        vec![]
    }
    pub fn docs_of(_path: &str, key: &str) -> Vec<(String, String)> {
        // something to look at in pictures
        if std::env::var("SS_HOME").is_ok() && key.contains("notepad") { vec![("Trip.txt".into(), "/Trip.txt".into()), ("Packing list.txt".into(), "/Packing list.txt".into())] } else { vec![] }
    }
    pub fn link_name(_p: &str) -> Option<String> {
        None
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
pub use other::*;

/// 12345 as "12,345".
pub fn count(n: u64) -> String {
    let s = n.to_string();
    s.bytes().enumerate().fold(String::new(), |mut o, (i, b)| {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',')
        }
        o.push(b as char);
        o
    })
}
pub fn size_str(n: u64) -> String {
    let n = n as f64;
    if n < 1000. {
        format!("{n} bytes")
    } else if n < 1e6 {
        format!("{:.0} KB", n / 1e3)
    } else if n < 1e9 {
        format!("{:.1} MB", n / 1e6)
    } else if n < 1e12 {
        format!("{:.2} GB", n / 1e9)
    } else {
        format!("{:.2} TB", n / 1e12)
    }
}

/// What this PC shares with others: the public folder's contents, and folders shared on the network.
#[cfg(windows)]
pub fn shared() -> Vec<String> {
    let mut v: Vec<String> = std::env::var("PUBLIC").ok().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().filter(|e| !is_hidden(e)).map(|e| e.path().to_string_lossy().into()).collect();
    v.extend(crate::win::shellio::shares());
    v.sort();
    v.dedup();
    v
}
#[cfg(not(windows))]
pub fn shared() -> Vec<String> { known("Public").and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().map(|e| e.path().to_string_lossy().into()).collect() }
