//! Typefaces that go with a look. The ones here are free and come from Google's font collection when somebody asks for
//! them, checked against a fingerprint; they are used inside SimpleOS only and not installed anywhere. SF Pro is Apple's:
//! every PC gets it from Apple itself, and SimpleOS never carries a copy.
use crate::config::{dir, Config, Look};
use sha2::Digest;
use std::path::PathBuf;

pub struct Free {
    pub id: &'static str,
    pub name: &'static str,
    file: &'static str,
    url: &'static str,
    sha: &'static str,
    pub size: u32,
}
const AT: &str = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/";
pub const FREE: &[Free] = &[
    Free { id: "noto", name: "Noto Sans", file: "NotoSans.ttf", url: "ofl/notosans/NotoSans%5Bwdth%2Cwght%5D.ttf", sha: "bfb7bb691513f12e734dc346c03a03f784912432d7e3fa8e56efcf906fe86b3d", size: 2_049_096 },
    Free { id: "ubuntu", name: "Ubuntu Sans", file: "UbuntuSans.ttf", url: "ufl/ubuntusans/UbuntuSans%5Bwdth%2Cwght%5D.ttf", sha: "37e90bba45a2a1172d9f6078e45daebaa1b4e537943205cc1309f142a254fe40", size: 1_080_900 },
    Free { id: "emoji", name: "Noto Color Emoji", file: "NotoColorEmoji.ttf", url: "ofl/notocoloremoji/NotoColorEmoji-Regular.ttf", sha: "4d82a18d8d95f60ba883ce242bbadbf84a576e987745dd7ba38d71c67cff2d73", size: 25_332_736 },
];
/// Where Apple gives out its own typeface.
pub const APPLE: &str = "https://developer.apple.com/fonts/";
/// The file behind the button on that page: a disk image with an installer in it.
#[cfg(not(target_arch = "wasm32"))]
const SF_AT: &str = "https://devimages-cdn.apple.com/design/resources/download/SF-Pro.dmg";
pub const SF: &str = "sfpro";
/// What people are told before it is fetched.
pub const SF_SAYS: &str = "Straight from Apple, free, under Apple's terms. Apple means it for designing apps for its own systems.";
fn sf_path() -> PathBuf { dir().join("fonts").join("SF-Pro.ttf") }
/// Whether this look is written in SF Pro.
pub fn sf_suits(l: Look) -> bool { l.fam() == crate::config::Fam::Mac && suits(l).is_none() && !crate::plat::mac() }
/// Gets the image from Apple, takes the typeface out, and clears the rest away. Nothing in it is run.
#[cfg(not(target_arch = "wasm32"))]
pub fn sf_get(say: &dyn Fn(String)) -> Result<(), String> {
    if has(SF) { return Ok(()) }
    #[cfg(windows)]
    let b = {
        let mut told = usize::MAX;
        crate::win::update::get(SF_AT, 700 << 20, &mut |n| { let m = n >> 20; if m != told { told = m; say(format!("{SF} {m}")) } }).map_err(|_| "Apple's server couldn't be reached. Check your internet connection and try again.".to_string())?
    };
    #[cfg(not(windows))]
    let b = crate::plat::ask(SF_AT, 700 << 20).ok_or("Apple's server couldn't be reached. Check your internet connection and try again.")?;
    say(format!("{SF} open"));
    sf_from(&b)
}
/// The same from an image that somebody already has.
#[cfg(not(target_arch = "wasm32"))]
pub fn sf_from(b: &[u8]) -> Result<(), String> {
    let d = dir().join("fonts");
    let _ = std::fs::create_dir_all(&d);
    let tmp = d.join("sf.disk");
    let r = (|| {
        let e = |e: std::io::Error| format!("The font couldn't be saved: {e}");
        let mut f = std::fs::File::options().read(true).write(true).create(true).truncate(true).open(&tmp).map_err(e)?;
        crate::dmg::unpack(b, &mut f)?;
        // SAFETY: the file is ours alone and is only read from here on
        let m = unsafe { memmap2::Mmap::map(&f) }.map_err(e)?;
        let l = crate::dmg::from_packages(&m, &|n| n == "SF-Pro.ttf", 64 << 20)?;
        let (_, t) = l.into_iter().find(|f| rustybuzz::Face::from_slice(&f.1, 0).is_some()).ok_or("The font wasn't in the file that Apple sent.")?;
        let new = d.join("SF-Pro.new");
        std::fs::write(&new, t).and_then(|_| std::fs::rename(&new, sf_path())).map_err(e)
    })();
    let _ = std::fs::remove_file(&tmp);
    r
}

/// The one that is being fetched right now.
pub static BUSY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Which one is being fetched.
pub fn busy() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_text("fetching", "");
    #[cfg(not(target_arch = "wasm32"))]
    BUSY.lock().unwrap().clone()
}
pub fn free(id: &str) -> Option<&'static Free> {
    FREE.iter().find(|f| f.id == id)
}
fn path(f: &Free) -> PathBuf {
    dir().join("fonts").join(f.file)
}
pub fn has(id: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask("font", id).is_some();
    #[cfg(not(target_arch = "wasm32"))]
    if id == SF { std::fs::metadata(sf_path()).is_ok_and(|m| m.len() > 100_000) } else { free(id).is_some_and(|f| std::fs::metadata(path(f)).is_ok_and(|m| m.len() == f.size as u64)) }
}
/// The free one that belongs to a look. The others have theirs in the system or built in.
pub fn suits(l: Look) -> Option<&'static str> {
    match l {
        Look::Plasma => Some("noto"),
        Look::Cinnamon | Look::Mate => Some("ubuntu"),
        _ => None,
    }
}
/// Fetches one and keeps it only if it is exactly the file it should be.
pub fn get(id: &str) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    if id == SF { return sf_get(&|s| *BUSY.lock().unwrap() = Some(s)) }
    let f = free(id).ok_or("There is no such font.")?;
    if has(id) {
        return Ok(());
    }
    let b = crate::plat::ask(&format!("{AT}{}", f.url), 32 << 20).ok_or("The font couldn't be downloaded. Check your internet connection and try again.")?;
    if sha2::Sha256::digest(&b).iter().map(|b| format!("{b:02x}")).collect::<String>() != f.sha {
        return Err("The downloaded font isn't the one it should be, so it wasn't kept.".into());
    }
    let p = path(f);
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let t = p.with_extension("new");
    std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, &p)).map_err(|e| format!("The font couldn't be saved: {e}"))
}
/// The file to write with, or None for the look's own ways: Segoe UI, SF Pro if it's installed, or Inter.
pub fn wanted(c: &Config) -> Option<PathBuf> {
    if c.font.is_empty() && c.sf < 2 && sf_suits(c.look) && has(SF) { return Some(sf_path()) }
    let id = if c.font.is_empty() { suits(c.look)? } else { c.font.as_str() };
    has(id).then(|| path(free(id).unwrap()))
}
/// The emoji somebody chose instead of the system's.
pub fn emoji(c: &Config) -> Option<PathBuf> {
    (c.emoji_font && has("emoji")).then(|| path(free("emoji").unwrap()))
}
