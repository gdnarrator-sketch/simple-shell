//! Typefaces that go with a look. The ones here are free and come from Google's font collection when somebody asks for
//! them, checked against a fingerprint; they are used inside Simple Shell only and not installed anywhere.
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
    free(id).is_some_and(|f| std::fs::metadata(path(f)).is_ok_and(|m| m.len() == f.size as u64))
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
    let id = if c.font.is_empty() { suits(c.look)? } else { c.font.as_str() };
    has(id).then(|| path(free(id).unwrap()))
}
/// The emoji somebody chose instead of the system's.
pub fn emoji(c: &Config) -> Option<PathBuf> {
    (c.emoji_font && has("emoji")).then(|| path(free("emoji").unwrap()))
}
