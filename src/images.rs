//! Disk images that are open: each is copied out into a folder of its own, which Finder shows like a drive, with a
//! button to eject it. Nothing on an image is ever started by itself, and apps for the Mac open through the layer in `ferry`.
use crate::pack::{self, Job};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Open { pub root: String, pub name: String, pub from: String }
static OPEN: Mutex<Vec<Open>> = Mutex::new(vec![]);
fn list() -> std::sync::MutexGuard<'static, Vec<Open>> { OPEN.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn open() -> Vec<Open> { list().clone() }
pub fn ours(p: &str) -> bool { let p = p.to_lowercase(); p.ends_with(".dmg") || p.ends_with(".pkg") }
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
        let r = if from.extension().is_some_and(|e| e.eq_ignore_ascii_case("pkg")) { installer(&from, &part, j) } else { pack::disk(&from, &part, j) };
        let name = match r { Ok(n) => n, Err(e) => { let _ = std::fs::remove_dir_all(&part); return Err(e) } };
        let name = if name.is_empty() { from.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { name };
        let root = pack::free(&dir, &safe(&name), "");
        std::fs::rename(&part, &root).map_err(|e| e.to_string())?;
        list().push(Open { root: root.to_string_lossy().into(), name, from: p });
        Ok(root)
    })
}
/// The apps in an installer, laid out as if they were on a disk image.
#[cfg(target_arch = "wasm32")]
fn installer(_: &Path, _: &Path, _: &Job) -> Result<String, String> { Err(String::new()) }
#[cfg(not(target_arch = "wasm32"))]
fn installer(from: &Path, part: &Path, j: &Job) -> Result<String, String> {
    // how much comes out isn't known before; about twice its size is usual
    j.total.store(from.metadata().map_or(1, |m| m.len() * 2).max(1), std::sync::atomic::Ordering::Relaxed);
    let left = crate::dmg::installer(from, part, &mut |n| j.on(n).map_err(|_| "Stopped".to_string()))?;
    let door = part.join("Applications");
    if std::fs::create_dir(&door).is_ok() { let _ = std::fs::write(door.join(crate::macshelf::MARK), ""); }
    if left > 0 { let _ = std::fs::write(part.join("What was left out.txt"), format!("This installer also wanted to put {left} files in other places on a Mac, and it may have brought small programs to run while installing.\r\nSimpleOS only takes the apps out of it and runs nothing, so an app may miss some of its parts.\r\n")); }
    Ok(String::new())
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
    if let Some(x) = best.filter(|x| x.0 >= 128) { return Some(x.1.to_vec()) }
    older(b).or_else(|| best.map(|x| x.1.to_vec()))
}
/// Apps from before about 2010 keep their picture in one of two other ways.
#[cfg(target_arch = "wasm32")]
fn older(_: &[u8]) -> Option<Vec<u8>> { None }
#[cfg(not(target_arch = "wasm32"))]
fn older(b: &[u8]) -> Option<Vec<u8>> {
    let png = |w: u32, h: u32, px: &mut dyn Iterator<Item = [u8; 4]>| { let mut p = crate::gfx::Pixmap::new(w, h)?; for (d, [r, g, b, a]) in p.pixels_mut().iter_mut().zip(px) { *d = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply() } p.encode_png().ok() };
    let (mut at, mut parts) = (8, vec![]);
    while let Some(h) = b.get(at..at + 8) { let n = u32::from_be_bytes(h[4..8].try_into().unwrap()) as usize; let Some(d) = b.get(at + 8..at + n.max(8)) else { break }; parts.push((&h[..4], d)); at += n.max(8) }
    // JPEG 2000
    for (_, d) in parts.iter().rev().filter(|p| p.1.get(4..8) == Some(b"jP  ") || p.1.starts_with(&[0xff, 0x4f, 0xff, 0x51])) {
        let Ok(i) = hayro_jpeg2000::Image::new(d, &Default::default()) else { continue }; if i.width() > 1024 || i.height() > 1024 { continue }
        let (w, h, alpha) = (i.width(), i.height(), i.has_alpha()); let mut c = hayro_jpeg2000::DecoderContext::default(); let Some(v) = i.decode(&mut c).ok().and_then(|o| o.data_u8().ok()) else { continue };
        let n = v.len() / (w * h).max(1) as usize; if let Some(p) = match (n, alpha) { (4, true) => png(w, h, &mut v.chunks(4).map(|c| [c[0], c[1], c[2], c[3]])), (3, _) => png(w, h, &mut v.chunks(3).map(|c| [c[0], c[1], c[2], 255])), _ => None } { return Some(p) }
    }
    // three colors one after the other, each with its repeats counted, and what is seen through in a part of its own
    for (kind, mask, w) in [(b"it32", b"t8mk", 128usize), (b"ih32", b"h8mk", 48), (b"il32", b"l8mk", 32)] {
        let find = |k: &[u8; 4]| parts.iter().find(|p| p.0 == k).map(|p| p.1); let Some(d) = find(kind) else { continue }; let d = if w == 128 { d.get(4..)? } else { d }; let n = w * w; let mut v = Vec::with_capacity(n * 3); let mut i = 0;
        while v.len() < n * 3 { let Some(c) = d.get(i) else { break }; i += 1; if *c < 128 { let k = *c as usize + 1; let Some(s) = d.get(i..i + k) else { break }; v.extend(s); i += k } else { let Some(x) = d.get(i) else { break }; v.extend(std::iter::repeat_n(*x, *c as usize - 125)); i += 1 } }
        if v.len() < n * 3 { continue } let m = find(mask).filter(|m| m.len() >= n); return png(w as u32, w as u32, &mut (0..n).map(|i| [v[i], v[n + i], v[2 * n + i], m.map_or(255, |m| m[i])]))
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn older_pictures() {
        // 48 rows of one color, packed the old way
        let n = 48 * 48; let mut d = vec![]; for v in [200u8, 100, 50] { let mut left = n; while left > 0 { let k = (left as usize).min(130); let k = if left as usize - k == 1 || left as usize - k == 2 { k - 3 } else { k }; d.extend([(k + 125) as u8, v]); left -= k } }
        let mut b = b"icns\0\0\0\0".to_vec(); for (k, v) in [(b"ih32", d), (b"h8mk", vec![128u8; n])] { b.extend(k); b.extend((v.len() as u32 + 8).to_be_bytes()); b.extend(v) }
        let p = crate::gfx::Pixmap::decode_png(&older(&b).unwrap()).unwrap(); assert_eq!((p.width(), p.height()), (48, 48)); let c = p.pixels()[1000].demultiply(); assert!(c.red().abs_diff(200) < 3 && c.blue().abs_diff(50) < 3 && c.alpha() == 128);
        if let Ok(f) = std::env::var("SS_ICNS") { std::fs::write("/tmp/icns.png", largest(&std::fs::read(f).unwrap()).unwrap()).unwrap() }
    }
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
