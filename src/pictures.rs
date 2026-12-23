//! People's own pictures: icons for apps, the Simple Shell icon, and wallpapers that belong to a look or a theme.
//! Whatever comes in is read and written again by us, so what is kept is a plain picture: no place, no camera, no
//! hidden extras. Files are named after what is in them.
use crate::gfx::*;
use std::path::{Path, PathBuf};
use tiny_skia::Pixmap;

/// Everything that can be opened. None of these can carry anything that runs.
pub const ENDINGS: &[&str] = &["heic", "heif", "ico", "png", "webp", "jpg", "jpeg", "jfif", "gif", "bmp", "tif", "tiff", "svg", "icns", "tga", "qoi", "cur"];
pub const HINT: &str = "HEIC, ICO, PNG, WEBP, JPG, GIF, BMP, TIFF, SVG, ICNS, TGA or QOI";
const MOST: u64 = 64 << 20;

pub fn folder() -> PathBuf {
    let d = crate::config::dir().join("pictures");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Whether this is a name we gave. Nothing else is ever opened from a theme.
pub fn ours(n: &str) -> bool {
    n.len() == 20 && n.as_bytes()[..16].iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) && matches!(&n[16..], ".png" | ".jpg")
}
pub fn path(n: &str) -> Option<PathBuf> {
    ours(n).then(|| folder().join(n))
}
/// The files behind "own:light.jpg,dark.jpg"; the dark one is optional.
pub fn pair(key: &str) -> Option<(&str, Option<&str>)> {
    let k = key.strip_prefix("own:")?;
    let (a, b) = k.split_once(',').map_or((k, None), |(a, b)| (a, Some(b)));
    (ours(a) && b.is_none_or(ours)).then_some((a, b))
}
pub fn wall(key: &str, dark: bool) -> Option<PathBuf> {
    let (a, b) = pair(key)?;
    path(if dark { b.unwrap_or(a) } else { a })
}
fn keep(d: &[u8], end: &str) -> Result<String, String> {
    use sha2::Digest;
    let h: String = sha2::Sha256::digest(d).iter().take(8).map(|b| format!("{b:02x}")).collect();
    let n = format!("{h}.{end}");
    let p = folder().join(&n);
    if !p.exists() {
        std::fs::write(p, d).map_err(|e| format!("It couldn't be saved: {e}"))?
    }
    Ok(n)
}
fn read(p: &Path) -> Result<Vec<u8>, String> {
    let n = std::fs::metadata(p).map_err(|_| "The file couldn't be read.".to_string())?.len();
    if n > MOST {
        return Err("That picture is bigger than 64 MB.".into());
    }
    std::fs::read(p).map_err(|_| "The file couldn't be read.".into())
}
const NOT: &str = "That isn't a picture Simple Shell can open.";
/// Any picture as an icon: whole, in the middle of a square, with its see-through parts.
pub fn icon_of(b: &[u8]) -> Result<String, String> {
    let p = decode(b, 512).ok_or(NOT)?;
    let n = p.width().max(p.height()).clamp(16, 512);
    let mut c = Canvas::new(n, n, 1.);
    let (w, h) = (p.width() as f32, p.height() as f32);
    let k = n as f32 / w.max(h);
    c.image(&p, R::center(n as f32 / 2., n as f32 / 2., w * k, h * k), 1.);
    keep(&c.px.encode_png().map_err(|e| e.to_string())?, "png")
}
pub fn icon_in(p: &Path) -> Result<String, String> {
    icon_of(&read(p)?)
}
/// Plain JPEG, nothing but the picture in it.
pub fn to_jpeg(p: &Pixmap, q: u8) -> Result<Vec<u8>, String> {
    let mut rgb = Vec::with_capacity(p.pixels().len() * 3);
    for q in p.pixels() {
        // see-through parts turn white, as on paper
        let w = 255 - q.alpha();
        rgb.extend([q.red().saturating_add(w), q.green().saturating_add(w), q.blue().saturating_add(w)])
    }
    let mut o = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, q).encode(&rgb, p.width(), p.height(), image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    Ok(o)
}
fn jpeg(p: &Pixmap) -> Result<String, String> {
    keep(&to_jpeg(p, 93)?, "jpg")
}
/// A wallpaper, ready for the settings. A HEIC with several pictures brings a light and a dark one.
pub fn wall_of(b: &[u8]) -> Result<String, String> {
    if crate::heic::is_heic(b) {
        let a = crate::heic::load(b, false).ok_or(NOT)?;
        let light = jpeg(&shrink(a, 5120))?;
        if crate::heic::count(b) > 1 {
            if let Some(d) = crate::heic::load(b, true) {
                let dark = jpeg(&shrink(d, 5120))?;
                if dark != light {
                    return Ok(format!("own:{light},{dark}"));
                }
            }
        }
        return Ok(format!("own:{light}"));
    }
    Ok(format!("own:{}", jpeg(&decode(b, 5120).ok_or(NOT)?)?))
}
pub fn wall_in(p: &Path) -> Result<String, String> {
    wall_of(&read(p)?)
}
/// The same wallpaper with another picture for dark mode. `now` may also be a photo that isn't ours yet.
pub fn with_dark(now: &str, dark: &Path) -> Result<String, String> {
    let light = match pair(now) {
        Some((a, _)) => a.to_string(),
        None => wall_in(Path::new(now)).ok().as_deref().and_then(pair).map(|p| p.0.to_string()).ok_or("Choose the picture for light mode first.")?,
    };
    let d = wall_in(dark)?;
    Ok(format!("own:{light},{}", pair(&d).unwrap().0))
}
/// Opens what was picked, for `target`: "icon:<app>" gives an icon's name, "wall" and "wall-dark" a wallpaper.
pub fn take(target: &str, file: &Path, now: &str) -> Result<String, String> {
    let t = target.strip_prefix("mk-").unwrap_or(target);
    match t {
        "wall" => wall_in(file),
        "wall-dark" => with_dark(now, file),
        _ => icon_in(file),
    }
}
/// Puts it into the settings.
pub fn put(target: &str, name: String, c: &mut crate::config::Config) {
    match target.strip_prefix("icon:") {
        Some(app) => drop(c.icons.insert(app.into(), name)),
        None => {
            c.live = None;
            c.set_wall(Some(name))
        }
    }
}
/// Apps by name, for matching a folder of icons.
pub fn names(cx: &crate::ui::Cx) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = [("finder", "finder"), ("explorer", "finder"), ("file explorer", "finder"), ("files", "finder"), ("launchpad", "apps"), ("apps", "apps"), ("start", "apps"), ("settings", "settings"), ("system settings", "settings"), ("trash", "trash"), ("recycle bin", "trash"), ("bin", "trash"), ("system monitor", "sysmon"), ("simple shell", "logo"), ("logo", "logo"), ("terminal", "terminal"), ("maps", "maps"), ("isender", "isender"), ("messages", "isender")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    v.extend(cx.cfg.dock_pins.iter().map(|p| (p.name.to_lowercase(), p.key.clone())));
    v.extend(cx.sys.apps.iter().map(|p| (p.name.to_lowercase(), p.key.clone())));
    v
}
/// The pictures of a folder that carry an app's name, made into icons.
pub fn matches(dir: &Path, names: &[(String, String)]) -> Vec<(String, String)> {
    let plain = |s: &str| s.to_lowercase().replace(['-', '_', '.'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let mut v: Vec<(String, String)> = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().take(3000) {
        let p = e.path();
        let end = p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
        let Some(stem) = p.file_stem().map(|s| plain(&s.to_string_lossy())) else { continue };
        if !ENDINGS.contains(&end.as_str()) {
            continue;
        }
        let mut made = None;
        for (_, k) in names.iter().filter(|n| plain(&n.0) == stem) {
            if v.iter().any(|x| x.0 == *k) {
                continue;
            }
            made = made.or_else(|| icon_in(&p).ok());
            if let Some(n) = &made {
                v.push((k.clone(), n.clone()))
            }
        }
    }
    v
}
/// The largest picture inside a Mac icon file.
pub fn icns(b: &[u8]) -> Option<&[u8]> {
    let mut at = 8;
    let mut best: Option<&[u8]> = None;
    while let Some(h) = b.get(at..at + 8) {
        let n = u32::from_be_bytes(h[4..8].try_into().unwrap()) as usize;
        let d = b.get(at + 8..at.checked_add(n)?)?;
        if d.starts_with(b"\x89PNG") && best.is_none_or(|x| x.len() < d.len()) {
            best = Some(d)
        }
        at += n.max(8)
    }
    best
}
/// Draws an SVG. Links in it lead nowhere: not to files, not to the internet.
pub fn svg(b: &[u8], max: u32) -> Option<Pixmap> {
    use resvg::usvg::*;
    if b.len() > 4 << 20 {
        return None;
    }
    let o = Options { image_href_resolver: ImageHrefResolver { resolve_data: Box::new(|_, _, _| None), resolve_string: Box::new(|_, _| None) }, resources_dir: None, ..Default::default() };
    let t = Tree::from_data(b, &o).ok()?;
    let (w, h) = (t.size().width(), t.size().height());
    let k = max as f32 / w.max(h);
    let mut p = Pixmap::new(((w * k) as u32).max(1), ((h * k) as u32).max(1))?;
    resvg::render(&t, tiny_skia::Transform::from_scale(k, k), &mut p.as_mut());
    Some(p)
}
/// Removes pictures nothing uses any more.
pub fn tidy(c: &crate::config::Config) {
    let mut used: std::collections::HashSet<String> = c.icons.values().cloned().collect();
    let mut wall = |w: &str| {
        if let Some((a, b)) = pair(w) {
            used.insert(a.into());
            used.extend(b.map(String::from))
        }
    };
    c.wallpaper.iter().chain(c.look_walls.values()).chain(&c.photos).for_each(|w| wall(w));
    if let Some(serde_json::Value::String(w)) = c.before.get("wallpaper") {
        wall(w)
    }
    if let Some(serde_json::Value::Object(o)) = c.before.get("icons") {
        used.extend(o.values().filter_map(|v| v.as_str().map(String::from)))
    }
    for (_, t) in crate::custom::all() {
        used.extend(t.pictures())
    }
    for e in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        // new ones may belong to a theme that isn't saved yet
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 3 * 86400);
        if ours(&n) && old && !used.contains(&n) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_kind_opens() {
        let mut im = image::RgbaImage::new(40, 30);
        im.pixels_mut().for_each(|p| *p = image::Rgba([200, 40, 90, 255]));
        let im = image::DynamicImage::ImageRgba8(im);
        for f in [image::ImageFormat::Png, image::ImageFormat::Ico, image::ImageFormat::Tiff, image::ImageFormat::Tga, image::ImageFormat::Qoi, image::ImageFormat::WebP, image::ImageFormat::Gif, image::ImageFormat::Bmp] {
            let mut b = std::io::Cursor::new(vec![]);
            im.write_to(&mut b, f).unwrap();
            let p = decode(b.get_ref(), 512).unwrap_or_else(|| panic!("{f:?}"));
            let c = p.pixels()[p.pixels().len() / 2];
            assert!((c.red(), c.alpha()) == (200, 255), "{f:?} {c:?}");
        }
        let mut b = std::io::Cursor::new(vec![]);
        im.write_to(&mut b, image::ImageFormat::Png).unwrap();
        let b = b.into_inner();
        let mut i = b"icns\0\0\0\0ic09".to_vec();
        i.extend((b.len() as u32 + 8).to_be_bytes());
        i.extend(&b);
        assert!(decode(&i, 512).is_some());
        let s = br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="http://www.w3.org/1999/xlink" viewBox="0 0 10 10"><rect width="10" height="10" fill="#0a0"/><image x:href="/etc/passwd" width="9" height="9"/></svg>"##;
        assert_eq!(decode(s, 64).unwrap().width(), 64);
        assert!(decode(b"MZ\x90 not a picture", 64).is_none() && decode(b"", 64).is_none() && decode(b"<html>", 64).is_none());
        let l = crate::wallpaper::LAND[0].1;
        let w = wall_of(l).unwrap();
        let (a, b) = pair(&w).unwrap();
        assert!(b.is_some_and(|b| b != a) && path(a).unwrap().is_file(), "{w}");
        assert!(ours(&icon_of(s).unwrap()));
        assert!(!ours("../../secret.png") && !ours("0123456789abcdef.exe") && pair("own:C:\\x.jpg").is_none());
    }
}
