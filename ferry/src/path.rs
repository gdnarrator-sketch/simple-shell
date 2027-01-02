//! Where things lie: a program for the Mac knows /Users, /tmp and /Applications, Windows has C:\ and friends.
use std::path::{Path, PathBuf};
#[cfg(windows)]
mod sys {
    use super::*;
    use std::sync::OnceLock;
    struct Map { pairs: Vec<(String, String)> }
    fn var(n: &str) -> String { std::env::var(n).unwrap_or_default().trim_end_matches('\\').to_string() }
    /// The layer's own room, for what a Mac has and Windows doesn't: /Library, /etc and so on.
    pub fn room() -> String { std::env::var("FERRY_ROOM").unwrap_or_else(|_| var("LOCALAPPDATA") + "\\SimpleShell\\mac") }
    fn map() -> &'static Map {
        static M: OnceLock<Map> = OnceLock::new();
        M.get_or_init(|| {
            let (home, r, tmp) = (var("USERPROFILE"), room(), long(&var("TEMP")));
            let me = home.rsplit('\\').next().unwrap_or("me").to_string();
            let users = home.rsplit_once('\\').map_or("C:\\Users", |h| h.0).to_string();
            for d in ["home\\Library\\Application Support", "home\\Library\\Preferences", "home\\Library\\Caches", "home\\.config", "root\\Applications", "root\\Library", "root\\etc", "root\\usr\\local\\bin", "root\\System\\Library", "root\\var\\db"] { let _ = std::fs::create_dir_all(format!("{r}\\{d}")); }
            // the first that fits counts
            Map { pairs: vec![
                (format!("/Users/{me}/Library"), format!("{r}\\home\\Library")), (format!("/Users/{me}/.config"), format!("{r}\\home\\.config")),
                ("/private/tmp".into(), tmp.clone()), ("/tmp".into(), tmp.clone()), ("/private/var/folders".into(), tmp.clone()), ("/var/folders".into(), tmp), ("/Users".into(), users),
            ] }
        })
    }
    fn long(p: &str) -> String { std::fs::canonicalize(p).map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or(p.into()) }
    const ODD: &[char] = &[':', '<', '>', '"', '|', '?', '*'];
    /// Signs Windows doesn't take in a name move to a spare place in Unicode, as Windows itself does for Macs on the network.
    fn plain(s: &str) -> String { s.chars().map(|c| if c == '/' { '\\' } else if c == '\\' || ODD.contains(&c) { char::from_u32(0xf000 + c as u32).unwrap() } else { c }).collect() }
    fn back(s: &str) -> String { s.chars().map(|c| match c as u32 { 0x5c => '/', u @ 0xf001..=0xf07f => (u as u8) as char, _ => c }).collect() }
    pub fn host(p: &str) -> PathBuf {
        if p == "/dev/null" { return "NUL".into() }
        if !p.starts_with('/') { return plain(p).into() }
        // tidy first: "/a/../b" must not slip past the map
        let mut parts: Vec<&str> = vec![];
        for s in p.split('/') { match s { "" | "." => {} ".." => { parts.pop(); } s => parts.push(s) } }
        let p = format!("/{}", parts.join("/"));
        for (m, w) in &map().pairs { if let Some(r) = p.strip_prefix(m.as_str()) && (r.is_empty() || r.starts_with('/')) { return format!("{w}{}", plain(r)).into() } }
        if let Some(r) = p.strip_prefix("/Volumes/") {
            let (d, r) = r.split_once('/').unwrap_or((r, ""));
            if d.len() == 1 { return format!("{d}:\\{}", plain(r)).into() }
        }
        format!("{}\\root{}", room(), plain(&p)).trim_end_matches('\\').into()
    }
    pub fn mac(p: &Path) -> String {
        let s = p.to_string_lossy();
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        let low = s.to_lowercase();
        let b = s.as_bytes();
        if b.len() < 2 || b[1] != b':' { return back(s) }
        let under = |w: &str| low.strip_prefix(&w.to_lowercase()).is_some_and(|r| r.is_empty() || r.starts_with('\\'));
        let root = format!("{}\\root", room());
        for (m, w) in &map().pairs { if m != "/tmp" && m != "/var/folders" && under(w) { return format!("{m}{}", back(&s[w.len()..])) } }
        if under(&root) { let r = back(&s[root.len()..]); return if r.is_empty() { "/".into() } else { r } }
        format!("/Volumes/{}/{}", (b[0] as char).to_ascii_uppercase(), back(s[2..].trim_start_matches('\\'))).trim_end_matches('/').into()
    }
}
#[cfg(unix)]
mod sys {
    use super::*;
    pub fn host(p: &str) -> PathBuf { p.into() }
    pub fn mac(p: &Path) -> String { p.to_string_lossy().into_owned() }
    pub fn room() -> String { "/tmp/ferry".into() }
}
pub use sys::*;
pub fn home() -> String { mac(Path::new(&std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default())) }
