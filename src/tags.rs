//! What a song says about itself: title, artist, album, number, year and the picture. Reads MP3, FLAC, M4A and Ogg.
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub no: u32,
    pub year: u32,
    #[serde(skip)]
    pub art: Option<Vec<u8>>,
}
impl Tags {
    fn put(&mut self, k: &str, v: String) {
        let v = v.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
        if v.is_empty() { return }
        let num = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        match k {
            "title" if self.title.is_empty() => self.title = v,
            "artist" if self.artist.is_empty() => self.artist = v,
            "album" if self.album.is_empty() => self.album = v,
            "no" if self.no == 0 => self.no = num(&v),
            "year" if self.year == 0 => self.year = num(&v[..v.char_indices().nth(4).map_or(v.len(), |c| c.0)]),
            _ => {}
        }
    }
}
/// Nothing in a song's head is larger than this.
const MOST: usize = 24 << 20;
pub fn read(p: &Path, art: bool) -> Tags {
    let mut t = file(p, art).unwrap_or_default();
    if t.title.is_empty() {
        // "03 - Artist - Title" and the like
        let n = p.file_stem().map(|n| n.to_string_lossy().replace('_', " ")).unwrap_or_default();
        let s = n.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches([' ', '-', '.']).to_string();
        let s = if s.is_empty() { n } else { s };
        match s.split_once(" - ") { Some((a, b)) if t.artist.is_empty() => (t.artist, t.title) = (a.trim().into(), b.trim().into()), _ => t.title = s }
    }
    if t.album.is_empty() { t.album = p.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
    t
}
fn file(p: &Path, art: bool) -> Option<Tags> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = [0u8; 12];
    f.read_exact(&mut h).ok()?;
    if &h[..3] == b"ID3" {
        let n = safe(&h[6..10]).min(MOST);
        let mut b = vec![0; n];
        f.seek(SeekFrom::Start(10)).ok()?;
        f.read_exact(&mut b).ok()?;
        return Some(id3(&b, h[3], h[5], art));
    }
    if &h[..4] == b"fLaC" {
        f.seek(SeekFrom::Start(4)).ok()?;
        let mut t = Tags::default();
        loop {
            let mut b = [0u8; 4];
            f.read_exact(&mut b).ok()?;
            let n = u32::from_be_bytes([0, b[1], b[2], b[3]]) as usize;
            match b[0] & 127 {
                4 => { let mut d = vec![0; n]; f.read_exact(&mut d).ok()?; vorbis(&d, &mut t) }
                6 if art && t.art.is_none() => { let mut d = vec![0; n]; f.read_exact(&mut d).ok()?; t.art = flac_art(&d) }
                _ => { f.seek(SeekFrom::Current(n as i64)).ok()?; }
            }
            if b[0] & 128 != 0 { return Some(t) }
        }
    }
    if &h[4..8] == b"ftyp" {
        let len = f.metadata().ok()?.len();
        let mut at = 0u64;
        while at + 8 < len {
            f.seek(SeekFrom::Start(at)).ok()?;
            let mut b = [0u8; 16];
            f.read_exact(&mut b[..8]).ok()?;
            let mut n = u32::from_be_bytes(b[..4].try_into().unwrap()) as u64;
            let mut head = 8;
            if n == 1 { f.read_exact(&mut b[8..]).ok()?; n = u64::from_be_bytes(b[8..].try_into().unwrap()); head = 16 }
            if n < head { return None }
            if &b[4..8] == b"moov" {
                let mut d = vec![0; ((n - head) as usize).min(MOST * 2)];
                f.read_exact(&mut d).ok()?;
                let mut t = Tags::default();
                let u = atom(&d, b"udta")?;
                let m = atom(u, b"meta")?;
                ilst(atom(m.get(4..)?, b"ilst")?, &mut t, art);
                return Some(t)
            }
            at += n
        }
        return None
    }
    if &h[..4] == b"OggS" {
        let mut b = vec![0; 256 << 10];
        f.seek(SeekFrom::Start(0)).ok()?;
        let n = f.read(&mut b).ok()?;
        b.truncate(n);
        // the comments follow this mark, in Vorbis and in Opus
        let i = b.windows(7).position(|w| w == b"\x03vorbis").map(|i| i + 7).or(b.windows(8).position(|w| w == b"OpusTags").map(|i| i + 8))?;
        let mut t = Tags::default();
        vorbis(&b[i..], &mut t);
        return Some(t)
    }
    // very old files have it at the end
    f.seek(SeekFrom::End(-128)).ok()?;
    let mut b = [0u8; 128];
    f.read_exact(&mut b).ok()?;
    (&b[..3] == b"TAG").then(|| {
        let l = |a: usize, n: usize| b[a..a + n].iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>();
        let mut t = Tags::default();
        for (k, v) in [("title", l(3, 30)), ("artist", l(33, 30)), ("album", l(63, 30)), ("year", l(93, 4))] { t.put(k, v) }
        if b[125] == 0 { t.no = b[126] as u32 }
        t
    })
}
fn safe(b: &[u8]) -> usize { b.iter().take(4).fold(0, |a, b| a << 7 | (*b & 127) as usize) }
fn words(b: &[u8]) -> String {
    let Some((e, b)) = b.split_first() else { return String::new() };
    let wide = |b: &[u8], big: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    let s = match e {
        1 if b.starts_with(&[0xfe, 0xff]) => wide(&b[2..], true),
        1 if b.starts_with(&[0xff, 0xfe]) => wide(&b[2..], false),
        1 => wide(b, false),
        2 => wide(b, true),
        3 => String::from_utf8_lossy(b).into_owned(),
        _ => b.iter().map(|c| *c as char).collect(),
    };
    // several at once are parted by zeros
    s.split('\0').next().unwrap_or("").trim_start_matches('\u{feff}').to_string()
}
fn id3(b: &[u8], v: u8, flags: u8, art: bool) -> Tags {
    let mut t = Tags::default();
    let whole;
    let b = if flags & 0x80 != 0 && v < 4 {
        // zeros put in after 255 go away again
        let mut o = Vec::with_capacity(b.len());
        for (i, c) in b.iter().enumerate() { if !(*c == 0 && i > 0 && b[i - 1] == 255) { o.push(*c) } }
        whole = o;
        &whole[..]
    } else { b };
    let mut i = if flags & 0x40 != 0 && b.len() > 4 && v > 2 { if v == 4 { safe(b) } else { u32::from_be_bytes(b[..4].try_into().unwrap()) as usize + 4 } } else { 0 };
    let (kl, hl) = if v == 2 { (3, 6) } else { (4, 10) };
    while i + hl < b.len() && b[i] != 0 {
        let k = &b[i..i + kl];
        let n = if v == 2 { u32::from_be_bytes([0, b[i + 3], b[i + 4], b[i + 5]]) as usize } else if v == 4 { safe(&b[i + 4..]) } else { u32::from_be_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize };
        let Some(d) = b.get(i + hl..i + hl + n) else { break };
        // an extra length in front
        let d = if v == 4 && b[i + 9] & 1 != 0 { d.get(4..).unwrap_or(&[]) } else { d };
        match k {
            b"TIT2" | b"TT2" => t.put("title", words(d)),
            b"TPE1" | b"TP1" => t.put("artist", words(d)),
            b"TALB" | b"TAL" => t.put("album", words(d)),
            b"TRCK" | b"TRK" => t.put("no", words(d)),
            b"TYER" | b"TDRC" | b"TYE" => t.put("year", words(d)),
            b"APIC" | b"PIC" if art && t.art.is_none() => t.art = picture(d),
            _ => {}
        }
        i += hl + n
    }
    t
}
/// The kind and the words before a picture aren't written the same everywhere; where it begins is.
fn picture(d: &[u8]) -> Option<Vec<u8>> {
    let i = d.windows(4).take(4096).position(|w| w[..3] == [0xff, 0xd8, 0xff] || w == [0x89, b'P', b'N', b'G'] || w == b"RIFF" || w == b"GIF8")?;
    Some(d[i..].to_vec())
}
fn flac_art(d: &[u8]) -> Option<Vec<u8>> {
    let n = |i: usize| Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize);
    let a = 8 + n(4)?;
    let b = a + 4 + n(a)? + 16;
    Some(d.get(b + 4..b + 4 + n(b)?)?.to_vec())
}
fn vorbis(d: &[u8], t: &mut Tags) {
    let mut i = 0;
    let mut next = || -> Option<&[u8]> { let n = u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize; let r = d.get(i + 4..(i + 4).checked_add(n)?)?; i += 4 + n; Some(r) };
    if next().is_none() { return }
    let Some(n) = d.get(4 + u32::from_le_bytes(d[..4].try_into().unwrap()) as usize..).and_then(|b| b.get(..4)).map(|b| u32::from_le_bytes(b.try_into().unwrap())) else { return };
    i += 4;
    let mut next = || -> Option<&[u8]> { let n = u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize; let r = d.get(i + 4..(i + 4).checked_add(n)?)?; i += 4 + n; Some(r) };
    for _ in 0..n.min(2000) {
        let Some(c) = next() else { return };
        let s = String::from_utf8_lossy(c);
        let Some((k, v)) = s.split_once('=') else { continue };
        match k.to_uppercase().as_str() { "TITLE" => t.put("title", v.into()), "ARTIST" => t.put("artist", v.into()), "ALBUM" => t.put("album", v.into()), "TRACKNUMBER" => t.put("no", v.into()), "DATE" | "YEAR" => t.put("year", v.into()), _ => {} }
    }
}
fn atom<'a>(d: &'a [u8], k: &[u8; 4]) -> Option<&'a [u8]> {
    let mut i = 0;
    while i + 8 <= d.len() {
        let n = u32::from_be_bytes(d[i..i + 4].try_into().unwrap()) as usize;
        if n < 8 { return None }
        if &d[i + 4..i + 8] == k { return d.get(i + 8..i + n) }
        i += n
    }
    None
}
fn ilst(d: &[u8], t: &mut Tags, art: bool) {
    let mut i = 0;
    while i + 8 <= d.len() {
        let n = u32::from_be_bytes(d[i..i + 4].try_into().unwrap()) as usize;
        if n < 8 || i + n > d.len() { return }
        if let Some(v) = atom(&d[i + 8..i + n], b"data").and_then(|v| v.get(8..)) {
            let s = || String::from_utf8_lossy(v).into_owned();
            match &d[i + 4..i + 8] {
                b"\xa9nam" => t.put("title", s()),
                b"\xa9ART" => t.put("artist", s()),
                b"\xa9alb" => t.put("album", s()),
                b"\xa9day" => t.put("year", s()),
                b"trkn" if v.len() >= 4 => t.no = u16::from_be_bytes([v[2], v[3]]) as u32,
                b"covr" if art => t.art = Some(v.to_vec()),
                _ => {}
            }
        }
        i += n
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn put(n: &str, b: &[u8]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ss-tags-{}", std::process::id())).join("The Album");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(n);
        std::fs::write(&p, b).unwrap();
        p
    }
    #[test]
    fn mp3() {
        let f = |k: &[u8], d: &[u8]| [k, &(d.len() as u32).to_be_bytes(), &[0, 0], d].concat();
        let wide: Vec<u8> = [vec![1, 0xff, 0xfe], "Ünder".encode_utf16().flat_map(|c| c.to_le_bytes()).collect()].concat();
        let body = [f(b"TIT2", &wide), f(b"TPE1", b"\x00The Ferns"), f(b"TRCK", b"\x003/12"), f(b"TYER", b"\x001998"), f(b"APIC", b"\x00image/jpeg\0\x03\0\xff\xd8\xff\xe0xx"), vec![0; 30]].concat();
        let n = body.len();
        let t = read(&put("a.mp3", &[b"ID3\x03\0\0".to_vec(), vec![(n >> 21) as u8 & 127, (n >> 14) as u8 & 127, (n >> 7) as u8 & 127, n as u8 & 127], body].concat()), true);
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.album.as_str(), t.no, t.year), ("Ünder", "The Ferns", "The Album", 3, 1998));
        assert_eq!(t.art.unwrap(), b"\xff\xd8\xff\xe0xx");
    }
    #[test]
    fn flac_and_m4a() {
        let c = |s: &str| [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat();
        let v = [c("me"), 2u32.to_le_bytes().to_vec(), c("TITLE=Rain"), c("tracknumber=07")].concat();
        let t = read(&put("b.flac", &[b"fLaC\x84".to_vec(), (v.len() as u32).to_be_bytes()[1..].to_vec(), v].concat()), true);
        assert_eq!((t.title.as_str(), t.no), ("Rain", 7));
        let a = |k: &[u8], d: Vec<u8>| [&(d.len() as u32 + 8).to_be_bytes()[..], k, &d].concat();
        let data = |d: &[u8]| a(b"data", [&[0u8; 8][..], d].concat());
        let l = a(b"ilst", [a(b"\xa9nam", data(b"Snow")), a(b"trkn", data(&[0, 0, 0, 9, 0, 0]))].concat());
        let m = a(b"moov", a(b"udta", a(b"meta", [vec![0; 4], l].concat())));
        let t = read(&put("c.m4a", &[a(b"ftyp", b"M4A \0\0\0\0".to_vec()), m].concat()), true);
        assert_eq!((t.title.as_str(), t.no), ("Snow", 9));
    }
    #[test]
    fn names_of_files() {
        let t = read(&put("04 - The Ferns - Green_Room.mp3", b"nothing here at all"), true);
        assert_eq!((t.artist.as_str(), t.title.as_str()), ("The Ferns", "Green Room"));
        // broken heads don't end badly
        for b in [&b"ID3\x04\0\0\x7f\x7f\x7f\x7f"[..], b"fLaC\x04\xff\xff\xffxxxxxxxx", b"\0\0\0\x08ftyp\0\0\0\x01moov"] { read(&put("bad.mp3", b), true); }
    }
}
