//! The Swift libraries for apps that don't bring their own: Swift's own from swift.org, and SwiftUI, Combine and the rest
//! as written for SimpleOS (the sources are in `swift/`). They lie packed in the program and are unpacked once.
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;
static KIT: &[u8] = include_bytes!("../swift/kit.xz");
/// Where they are, unpacked.
pub fn dir() -> Option<PathBuf> {
    static AT: OnceLock<Option<PathBuf>> = OnceLock::new();
    AT.get_or_init(|| {
        let sum = KIT.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
        let room = PathBuf::from(crate::path::room()).join("swift"); let to = room.join(format!("{sum:016x}"));
        if to.join("ready").is_file() { return Some(to) }
        let mut all = vec![]; lzma_rust2::XzReader::new(KIT, false).read_to_end(&mut all).ok()?;
        let cut = all.windows(2).position(|w| w == b"\n\n")?; let head = String::from_utf8_lossy(&all[..cut]).into_owned(); let mut at = cut + 2;
        // whoever comes second finds it done, or does the same again
        let tmp = room.join(format!("new-{}", std::process::id())); std::fs::create_dir_all(&tmp).ok()?;
        for l in head.lines() { let (n, k) = l.rsplit_once(' ')?; let k: usize = k.parse().ok()?; std::fs::write(tmp.join(n), all.get(at..at + k)?).ok()?; at += k }
        std::fs::write(tmp.join("ready"), b"").ok()?;
        if let Ok(l) = std::fs::read_dir(&room) { for e in l.flatten() { if e.path() != tmp && e.path() != to { let _ = std::fs::remove_dir_all(e.path()); } } }
        if std::fs::rename(&tmp, &to).is_err() { let _ = std::fs::remove_dir_all(&tmp); }
        to.join("ready").is_file().then_some(to)
    }).clone()
}
#[cfg(test)] mod tests { #[test] fn it_unpacks() { let d = super::dir().unwrap(); for n in ["SwiftUI", "Combine", "libswiftCore.dylib", "libswiftFoundation.dylib"] { assert!(std::fs::metadata(d.join(n)).unwrap().len() > 100_000, "{n}") } } }
