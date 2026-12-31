//! Pack a Desktop: the windows, the documents in them and the wallpaper in one file, to open again later or elsewhere.
//! A packed desktop never carries programs, and opening one starts only apps this PC already has.
use crate::zones::Seat;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const END: &str = "simpledesk";
/// The most a document may weigh, all of them together, and how many there may be
pub const ONE: u64 = 400 << 20;
pub const ALL: u64 = 2 << 30;
pub const MANY: usize = 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doc {
    pub name: String,
    /// Where it was on the PC that packed it
    pub path: String,
    /// Which seat shows it
    pub seat: Option<usize>,
    pub folder: bool,
    pub size: u64,
    /// Its name in the file, empty for one that was left out
    pub entry: String,
    /// Not kept in the file: chosen in the window
    #[serde(skip)]
    pub off: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub v: u32,
    pub name: String,
    pub made: i64,
    /// Tells this PC from others without saying which it is
    pub pc: String,
    pub seats: Vec<Seat>,
    pub docs: Vec<Doc>,
    /// The picture's name in the file, empty without one
    pub wall: String,
    pub dark: Option<bool>,
}
/// Files that do something when they are opened don't go into one, and never come out of one.
pub fn runs(name: &str) -> bool {
    const L: &str = " exe com scr pif bat cmd ps1 psm1 psd1 vbs vbe js jse wsf wsh hta msi msp mst msix msixbundle appx appxbundle appinstaller lnk url reg inf cpl jar dll sys drv ocx chm hlp application gadget scf sct ws msc library-ms search-ms searchconnector-ms settingcontent-ms theme themepack deskthemepack diagcab iso img vhd vhdx rdp website py pyw sse sh xll wll iqy ade adp mde ";
    let n = name.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches([' ', '.']).to_lowercase();
    n.contains(':') || n.rsplit_once('.').is_some_and(|(_, e)| L.contains(&format!(" {} ", e.trim())))
}
fn err(e: impl std::fmt::Display) -> String { format!("That didn't work: {e}") }
/// Writes it. `wall` is a picture on this PC. Tells how far it is, and stops when told `false`.
pub fn write(d: &Desk, wall: Option<&Path>, to: &Path, far: &mut dyn FnMut(f32) -> bool) -> Result<u64, String> {
    let mut d = d.clone();
    d.v = 1;
    let new = to.with_extension("part");
    let r = (|| {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&new).map_err(|e| format!("Couldn't write there: {e}"))?));
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let all: u64 = d.docs.iter().filter(|x| !x.off && !x.folder).map(|x| x.size).sum::<u64>().max(1);
        if all > ALL { return Err("These documents are more than 2 GB together. Leave some of them out.".into()) }
        let mut done = 0u64;
        let mut b = vec![0u8; 1 << 18];
        for (i, x) in d.docs.iter_mut().enumerate() {
            x.entry.clear();
            if x.off || x.folder || runs(&x.name) { continue }
            // a document that is locked or gone is left out, the rest goes on
            let Ok(mut f) = std::fs::File::open(&x.path) else { continue };
            let e = format!("files/{i}/{}", x.name.replace(['/', '\\'], "_"));
            z.start_file(&e, o.large_file(x.size > 0xf000_0000)).map_err(err)?;
            loop {
                let n = f.read(&mut b).map_err(err)?;
                if n == 0 { break }
                z.write_all(&b[..n]).map_err(err)?;
                done += n as u64;
                if done > ALL { return Err("These documents are more than 2 GB together. Leave some of them out.".into()) }
                if !far(done as f32 / all as f32) { return Err(String::new()) }
            }
            x.entry = e
        }
        d.docs.retain(|x| !x.off);
        d.wall.clear();
        if let Some((w, e)) = wall.and_then(|w| Some((std::fs::read(w).ok()?, w.extension()?.to_str()?.to_lowercase()))).filter(|(w, e)| w.len() < 60 << 20 && matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp" | "heic" | "bmp")) {
            d.wall = format!("wall.{e}");
            z.start_file(&d.wall, o).map_err(err)?;
            z.write_all(&w).map_err(err)?
        }
        z.start_file("desk.json", o).map_err(err)?;
        z.write_all(&serde_json::to_vec_pretty(&d).map_err(err)?).map_err(err)?;
        z.finish().map_err(err)?.into_inner().map_err(err)?.sync_all().map_err(err)?;
        std::fs::rename(&new, to).map_err(err)?;
        Ok(std::fs::metadata(to).map_or(0, |m| m.len()))
    })();
    if r.is_err() { let _ = std::fs::remove_file(&new); }
    r
}
fn open(p: &Path) -> Result<zip::ZipArchive<std::io::BufReader<std::fs::File>>, String> {
    zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(p).map_err(err)?)).map_err(|_| "This isn't a packed desktop, or it is damaged.".to_string())
}
/// What is in one, without taking anything out.
pub fn read(p: &Path) -> Result<Desk, String> {
    let mut z = open(p)?;
    let f = z.by_name("desk.json").map_err(|_| "This isn't a packed desktop.".to_string())?;
    let mut b = vec![];
    f.take(4 << 20).read_to_end(&mut b).map_err(err)?;
    let mut d: Desk = serde_json::from_slice(&b).map_err(|_| "This packed desktop is damaged.".to_string())?;
    if d.v > 1 { return Err("This desktop was packed by a newer SimpleOS.".into()) }
    d.name = d.name.chars().filter(|c| !c.is_control()).take(60).collect();
    d.docs.truncate(MANY);
    d.seats.truncate(24);
    // whatever would run is not a document, whoever wrote it in there
    d.docs.retain(|x| x.folder || !runs(&x.name) && !runs(&x.entry) && !runs(&x.path));
    for s in &mut d.seats { s.q = s.q.map(|v| if v.is_finite() { v.clamp(-1., 2.) } else { 0. }); s.path.clear(); }
    Ok(d)
}
/// A name that can't lead out of the folder it goes into.
fn tame(n: &str) -> String {
    let s: String = n.rsplit(['/', '\\']).next().unwrap_or("").chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).take(120).collect();
    let s = s.trim_matches([' ', '.']).to_string();
    let base = s.split('.').next().unwrap_or("").to_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT"));
    if s.is_empty() || device { format!("Document {s}").trim().to_string() } else { s }
}
/// The documents, ready to open. On the PC that packed it the ones that are still there are used as they are;
/// everything else goes into `into`.
pub fn unpack(p: &Path, d: &Desk, same: bool, into: &Path, want_wall: bool) -> Result<(Vec<Option<PathBuf>>, Option<PathBuf>), String> {
    let mut z = open(p)?;
    let mut left = ALL;
    let mut take = |entry: &str, name: &str, most: u64| -> Result<Option<PathBuf>, String> {
        let Ok(f) = z.by_name(entry) else { return Ok(None) };
        std::fs::create_dir_all(into).map_err(err)?;
        let name = tame(name);
        if runs(&name) { return Ok(None) }
        let (stem, end) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(a, b)| (a, format!(".{b}")));
        let to = crate::pack::free(into, stem, &end);
        let mut o = std::fs::File::create(&to).map_err(err)?;
        let most = most.min(left);
        let n = std::io::copy(&mut f.take(most + 1), &mut o).map_err(err)?;
        if n > most { drop(o); let _ = std::fs::remove_file(&to); return Err("There is more in it than fits.".into()) }
        left -= n;
        // apps are as careful with it as with a download
        #[cfg(windows)]
        if !same { let _ = std::fs::write(format!("{}:Zone.Identifier", to.display()), "[ZoneTransfer]\r\nZoneId=3\r\n"); }
        Ok(Some(to))
    };
    let mut l = vec![];
    for x in &d.docs {
        let there = Path::new(&x.path);
        l.push(if same && there.exists() { Some(there.to_path_buf()) } else if x.folder || x.entry.is_empty() { None } else { take(&x.entry, &x.name, ONE)? })
    }
    let wall = if want_wall && !d.wall.is_empty() && !runs(&d.wall) { take(&d.wall, &format!("{} Wallpaper.{}", d.name, d.wall.rsplit('.').next().unwrap_or("jpg")), 60 << 20)? } else { None };
    Ok((l, wall))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_desktop_travels() {
        let d = std::env::temp_dir().join(format!("ssdesk{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let doc = d.join("Essay.txt");
        std::fs::write(&doc, "tea").unwrap();
        std::fs::write(d.join("w.jpg"), "picture").unwrap();
        let desk = Desk { name: "Homework".into(), pc: "a".into(), seats: vec![Seat { key: "notepad".into(), name: "Notepad".into(), path: "C:\\evil.exe".into(), q: [0., 0., 0.5, 1.], full: false }], docs: vec![Doc { name: "Essay.txt".into(), path: doc.to_string_lossy().into(), seat: Some(0), size: 3, ..Default::default() }, Doc { name: "run.exe".into(), path: "C:\\run.exe".into(), ..Default::default() }], ..Default::default() };
        let to = d.join("Homework.simpledesk");
        write(&desk, Some(&d.join("w.jpg")), &to, &mut |_| true).unwrap();
        let got = read(&to).unwrap();
        assert_eq!((got.name.as_str(), got.docs.len(), got.wall.as_str(), got.seats[0].path.as_str()), ("Homework", 1, "wall.jpg", ""));
        // here the document itself is used, elsewhere a copy
        assert_eq!(unpack(&to, &got, true, &d.join("out"), false).unwrap(), (vec![Some(doc.clone())], None));
        let (l, w) = unpack(&to, &got, false, &d.join("out"), true).unwrap();
        assert_eq!(std::fs::read_to_string(l[0].as_ref().unwrap()).unwrap(), "tea");
        assert!(l[0].as_ref().unwrap().starts_with(d.join("out")) && w.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn nothing_that_runs_comes_out() {
        assert!(!runs("C:\\Users\\me\\Essay on tea.txt") && runs("C:\\Users\\me\\x.exe") && runs("C:\\a\\b.txt:x"));
        assert!(runs("a.EXE") && runs("a.exe. ") && runs("x.txt:evil") && runs("a.lnk") && !runs("exe") && !runs("a.pdf"));
        assert_eq!(tame("..\\..\\Windows\\a.txt"), "a.txt");
        assert_eq!(tame("NUL.txt"), "Document NUL.txt");
        let d = std::env::temp_dir().join(format!("ssdeskb{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // a file made by hand, with a program that says it is a text
        let p = d.join("x.simpledesk");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("files/0/a.exe", o).unwrap();
        z.write_all(b"MZ").unwrap();
        z.start_file("desk.json", o).unwrap();
        z.write_all(br#"{"v":1,"name":"x","docs":[{"name":"a.txt","path":"/no","entry":"files/0/a.exe"},{"name":"..\\..\\b.exe","path":"/no","entry":"files/0/a.exe"}]}"#).unwrap();
        z.finish().unwrap();
        assert!(read(&p).unwrap().docs.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
