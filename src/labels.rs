//! Tags for files: seven colors, and folders that fill themselves with whatever fits. The files stay as they are;
//! what is written down here is only which of them have which color.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

pub const TAGS: [(&str, u32); 7] = [("Red", 0xff4b43), ("Orange", 0xff9a1f), ("Yellow", 0xffcc1c), ("Green", 0x3ecb5a), ("Blue", 0x2b8cff), ("Purple", 0xb565e8), ("Gray", 0x98989f)];
/// A folder that is a search.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Smart {
    pub id: u64,
    pub name: String,
    /// Where it looks, with everything below
    pub root: String,
    pub words: String,
    /// See KINDS
    pub kind: u8,
    /// Changed in the last so many days, 0 for whenever
    pub days: u32,
    /// Larger than so many megabytes
    pub mega: u32,
}
pub const KINDS: [&str; 8] = ["Anything", "Folders", "Pictures", "Movies", "Music", "Documents", "Archives", "Apps"];
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book { /** By name in small letters: as it is really written, and its tags */ files: BTreeMap<String, (String, Vec<u8>)>, smart: Vec<Smart> }
static BOOK: Mutex<Option<Book>> = Mutex::new(None);
fn at() -> PathBuf { crate::config::dir().join("tags.json") }
fn with<T>(f: impl FnOnce(&mut Book) -> T) -> T {
    let mut b = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    f(b.get_or_insert_with(|| std::fs::read(at()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()))
}
fn change(f: impl FnOnce(&mut Book)) {
    let b = with(|b| { f(b); serde_json::to_vec(b) });
    if let Ok(b) = b { let t = at().with_extension("new"); if std::fs::write(&t, b).is_ok() { let _ = std::fs::rename(&t, at()); } }
}
/// Windows doesn't tell small letters from large ones in a name.
fn key(p: &str) -> String { let p = p.trim_end_matches(std::path::MAIN_SEPARATOR); if cfg!(windows) { p.to_lowercase() } else { p.into() } }
pub fn of(p: &str) -> Vec<u8> { with(|b| if b.files.is_empty() { vec![] } else { b.files.get(&key(p)).map(|f| f.1.clone()).unwrap_or_default() }) }
/// Gives all of them this tag, or takes it away when all have it.
pub fn flip(l: &[String], n: u8) {
    let all = l.iter().all(|p| of(p).contains(&n));
    change(|b| for p in l {
        let e = b.files.entry(key(p)).or_insert_with(|| (p.trim_end_matches(std::path::MAIN_SEPARATOR).into(), vec![]));
        e.1.retain(|x| *x != n);
        if !all { e.1.push(n) }
        if e.1.is_empty() { b.files.remove(&key(p)); }
    })
}
pub fn clear(l: &[String]) { change(|b| for p in l { b.files.remove(&key(p)); }) }
/// A file or a folder has another name or place now, and what is in it too.
pub fn moved(from: &str, to: &str) {
    let (a, z) = (key(from), key(to));
    if with(|b| b.files.is_empty()) { return }
    let inside = format!("{a}{}", std::path::MAIN_SEPARATOR);
    if !with(|b| b.files.keys().any(|k| *k == a || k.starts_with(&inside))) { return }
    change(|b| for k in b.files.keys().filter(|k| **k == a || k.starts_with(&inside)).cloned().collect::<Vec<_>>() {
        if let Some(v) = b.files.remove(&k) { let p = format!("{}{}", to.trim_end_matches(std::path::MAIN_SEPARATOR), v.0.chars().skip(from.trim_end_matches(std::path::MAIN_SEPARATOR).chars().count()).collect::<String>()); b.files.insert(format!("{z}{}", &k[a.len()..]), (p, v.1)); }
    })
}
pub fn tagged(n: u8) -> Vec<String> { with(|b| b.files.iter().filter(|f| f.1.1.contains(&n)).map(|f| f.1.0.clone()).collect()) }
pub fn smart() -> Vec<Smart> { with(|b| b.smart.clone()) }
pub fn keep(s: Smart) { change(|b| match b.smart.iter_mut().find(|x| x.id == s.id) { Some(x) => *x = s, None => b.smart.push(s) }) }
pub fn drop_smart(id: u64) { change(|b| b.smart.retain(|s| s.id != id)) }

pub fn kind_of(name: &str, dir: bool) -> u8 {
    if dir { return 1 }
    let x = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    match x.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "heif" | "tif" | "tiff" | "svg" | "raw" | "cr2" | "nef" | "arw" | "dng" => 2,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" => 3,
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "opus" | "aac" | "wma" | "aiff" => 4,
        "pdf" | "txt" | "md" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "csv" | "ppt" | "pptx" | "odp" | "epub" | "pages" | "key" | "numbers" => 5,
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" | "iso" | "cab" => 6,
        "exe" | "msi" | "lnk" | "appref-ms" | "sse" => 7,
        _ => 0,
    }
}
impl Smart {
    pub fn fits(&self, name: &str, dir: bool, size: u64, time: Option<SystemTime>) -> bool {
        let n = name.to_lowercase();
        self.words.to_lowercase().split_whitespace().all(|w| n.contains(w))
            && (self.kind == 0 || kind_of(name, dir) == self.kind)
            && (self.mega == 0 || !dir && size >= (self.mega as u64) << 20)
            && (self.days == 0 || time.is_some_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(self.days as u64 * 86400)))
    }
    /// Everything that fits, the latest first, as far as a few seconds go.
    pub fn find(&self) -> Vec<(PathBuf, String, bool, u64, Option<SystemTime>)> {
        let mut out = vec![];
        let (began, mut todo) = (Instant::now(), std::collections::VecDeque::from([PathBuf::from(&self.root)]));
        while let Some(d) = todo.pop_front() {
            if began.elapsed() > Duration::from_secs(8) || out.len() >= 4000 { break }
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let Ok(t) = e.file_type() else { continue };
                let name = e.file_name().to_string_lossy().to_string();
                if t.is_symlink() || crate::plat::is_hidden(&e) || quiet(&name) { continue }
                let m = e.metadata().ok();
                let (size, time) = (m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok()));
                if self.fits(&name, t.is_dir(), size, time) { out.push((e.path(), name, t.is_dir(), size, time)) }
                if t.is_dir() { todo.push_back(e.path()) }
            }
        }
        out.sort_by_key(|x| std::cmp::Reverse(x.4));
        out.truncate(1000);
        out
    }
}
/// Folders full of what nobody looks for.
fn quiet(n: &str) -> bool { matches!(n.to_lowercase().as_str(), "appdata" | "node_modules" | "$recycle.bin" | "system volume information" | "windows" | "programdata" | "target" | "__pycache__") || n.eq_ignore_ascii_case("desktop.ini") }
pub fn there(p: &str) -> bool { Path::new(p).exists() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tag_goes_along_with_its_file() {
        let p = |s: &str| format!("{0}tag-test{0}{s}", std::path::MAIN_SEPARATOR);
        let l = vec![p("a.txt"), p("dir")];
        flip(&l, 3);
        assert!(l.iter().all(|x| of(x) == [3]) && tagged(3).len() >= 2);
        flip(&l[..1], 5);
        assert_eq!(of(&l[0]), [3, 5]);
        moved(&l[0], &p("b.txt"));
        assert!(of(&l[0]).is_empty() && of(&p("b.txt")) == [3, 5]);
        flip(&[format!("{}{}in.txt", l[1], std::path::MAIN_SEPARATOR)], 1);
        moved(&l[1], &p("other"));
        assert_eq!(of(&format!("{}{}in.txt", p("other"), std::path::MAIN_SEPARATOR)), [1]);
        clear(&[p("b.txt"), p("other"), format!("{}{}in.txt", p("other"), std::path::MAIN_SEPARATOR)]);
        assert!(tagged(3).iter().all(|x| !x.contains("tag-test")))
    }
    #[test]
    fn a_smart_folder_finds_what_fits() {
        let d = std::env::temp_dir().join(format!("ss-smart-{}", std::process::id()));
        std::fs::create_dir_all(d.join("in/AppData")).unwrap();
        for f in ["Trip one.jpg", "in/trip two.PNG", "in/trip.txt", "in/AppData/trip three.jpg"] { std::fs::write(d.join(f), b"x").unwrap(); }
        let mut s = Smart { root: d.to_string_lossy().into(), words: "trip".into(), kind: 2, ..Default::default() };
        let names = |s: &Smart| { let mut l: Vec<String> = s.find().into_iter().map(|f| f.1).collect(); l.sort(); l };
        assert_eq!(names(&s), ["Trip one.jpg", "trip two.PNG"]);
        (s.kind, s.days) = (0, 1);
        assert_eq!(names(&s).len(), 3);
        s.mega = 1;
        assert!(names(&s).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
