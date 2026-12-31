//! Disk images that are open: each is copied out into a folder of its own, which Finder shows like a drive, with a
//! button to eject it. Nothing on an image is ever started by itself, and apps for the Mac can be looked into, not run:
//! that is what the translation layer is meant for one day.
use crate::pack::{self, Job};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Open { pub root: String, pub name: String, pub from: String }
static OPEN: Mutex<Vec<Open>> = Mutex::new(vec![]);
fn list() -> std::sync::MutexGuard<'static, Vec<Open>> { OPEN.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn open() -> Vec<Open> { list().clone() }
pub fn ours(p: &str) -> bool { p.to_lowercase().ends_with(".dmg") }
/// Whether this folder is an open image.
pub fn is(p: &Path) -> bool { list().iter().any(|o| Path::new(&o.root) == p) }
/// Whether a folder lies on an open image, where names with a dot in front are the Mac's hidden ones.
pub fn inside(p: &str) -> bool { list().iter().any(|o| Path::new(p).starts_with(&o.root)) }
fn place() -> PathBuf { crate::config::dir().join("images") }
/// What was open before a restart isn't any more.
pub fn sweep() { let _ = std::fs::remove_dir_all(place()); }

/// A name that Windows takes. What only a Mac allows becomes a line.
pub fn safe(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*') { '_' } else { c }).collect();
    let s = s.trim_end_matches([' ', '.']).to_string();
    let base = s.split('.').next().unwrap_or("").to_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit();
    let s: String = s.chars().take(200).collect();
    if s.is_empty() || device { format!("_{s}") } else { s }
}
/// Opens an image in the background. When it is done, Finder goes there.
pub fn attach(p: &str) {
    let from = PathBuf::from(p);
    let shown = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let had = list().iter().find(|o| o.from == p && Path::new(&o.root).is_dir()).map(|o| PathBuf::from(&o.root));
    let p = p.to_string();
    pack::start(Job::new(format!("Opening “{shown}”")), move |j| {
        if let Some(r) = had { return Ok(r) }
        let dir = place();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let part = pack::free(&dir, ".opening", "");
        std::fs::create_dir(&part).map_err(|e| e.to_string())?;
        let r = pack::disk(&from, &part, j);
        let name = match r { Ok(n) => n, Err(e) => { let _ = std::fs::remove_dir_all(&part); return Err(e) } };
        let name = if name.is_empty() { from.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { name };
        let root = pack::free(&dir, &safe(&name), "");
        std::fs::rename(&part, &root).map_err(|e| e.to_string())?;
        list().push(Open { root: root.to_string_lossy().into(), name, from: p });
        Ok(root)
    })
}
/// Lets go of it. None when that isn't an image of ours.
pub fn eject(root: &str) -> Option<Result<(), String>> {
    let o = list().iter().find(|o| o.root == root).cloned()?;
    // it is only a copy: the image itself stays where it is
    let gone = PathBuf::from(&o.root).with_file_name(format!(".gone-{}", crate::clock::millis()));
    if std::fs::rename(&o.root, &gone).is_err() && Path::new(&o.root).exists() { return Some(Err("Something is still using it. Close the files that are open from there, and try again.".into())) }
    list().retain(|x| x.root != o.root);
    std::thread::spawn(move || std::fs::remove_dir_all(gone));
    Some(Ok(()))
}

/// Whether a folder is an app for the Mac.
pub fn mac_app(p: &str) -> bool { p.trim_end_matches(['/', '\\']).to_lowercase().ends_with(".app") && Path::new(p).join("Contents").join("Info.plist").is_file() }
/// The picture an app for the Mac brings along.
#[cfg(not(target_arch = "wasm32"))]
pub fn face(p: &Path) -> Option<Vec<u8>> {
    let c = p.join("Contents");
    let named = std::fs::read_to_string(c.join("Info.plist")).ok().and_then(|x| {
        let x = roxmltree::Document::parse_with_options(&x, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()?;
        x.descendants().find(|n| n.has_tag_name("key") && n.text() == Some("CFBundleIconFile"))?.next_sibling_element()?.text().map(|t| t.trim().trim_end_matches(".icns").to_string())
    });
    let r = c.join("Resources");
    let f = named.map(|n| r.join(safe(&n) + ".icns")).filter(|f| f.is_file()).or_else(|| {
        std::fs::read_dir(&r).ok()?.flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|x| x == "icns")).max_by_key(|f| f.metadata().map_or(0, |m| m.len()))
    })?;
    if f.metadata().ok()?.len() > 20 << 20 { return None }
    largest(&std::fs::read(f).ok()?)
}
/// The largest picture in an .icns file that isn't larger than needed.
fn largest(b: &[u8]) -> Option<Vec<u8>> {
    if !b.starts_with(b"icns") { return None }
    let (mut at, mut best): (usize, Option<(u32, &[u8])>) = (8, None);
    while let Some(h) = b.get(at..at + 8) {
        let n = u32::from_be_bytes(h[4..8].try_into().unwrap()) as usize;
        let d = b.get(at + 8..at + n.max(8))?;
        if d.starts_with(b"\x89PNG") && d.len() > 24 {
            let w = u32::from_be_bytes(d[16..20].try_into().unwrap());
            if w <= 512 && best.is_none_or(|x| x.0 < w) { best = Some((w, d)) }
        }
        at += n.max(8)
    }
    best.map(|x| x.1.to_vec())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_largest_picture() {
        let png = |w: u32| { let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(); v.extend(w.to_be_bytes()); v.extend([0; 8]); v };
        let mut b = b"icns\0\0\0\0".to_vec();
        for (t, w) in [(b"ic07", 128), (b"ic09", 512), (b"ic10", 1024), (b"ic11", 32)] { let p = png(w); b.extend(t); b.extend((p.len() as u32 + 8).to_be_bytes()); b.extend(p) }
        assert_eq!(largest(&b), Some(png(512)));
        for i in 0..b.len() { let _ = largest(&b[..i]); }
        assert_eq!(largest(b"nothing"), None)
    }
}
