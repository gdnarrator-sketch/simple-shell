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
        vec![Drive { root: "/".into(), name: "Windows".into(), total: 512 << 30, free: 211 << 30 }]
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
