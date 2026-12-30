//! Handing the film over: what it is written as, and the kinds of file this can write by itself.
use super::*;
use crate::gfx::Pixmap;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Form {
    #[default]
    Mp4,
    /// Half the size, for newer players
    Hevc,
    /// Every pixel as it is, nothing is lost
    Raw,
    Pictures,
    Gif,
    Wav,
}
pub const FORMS: [(Form, &str, &str, &str); 6] = [
    (Form::Mp4, "MP4", "mp4", "Plays everywhere: phones, TVs, every website"),
    (Form::Hevc, "HEVC", "mp4", "As good in about half the size, for newer devices"),
    (Form::Raw, "Raw", "avi", "Every pixel untouched. Very large, for work in another program"),
    (Form::Pictures, "Pictures", "", "A folder with every picture as PNG, and the sound beside it"),
    (Form::Gif, "GIF", "gif", "Short and without sound, for chats"),
    (Form::Wav, "Sound only", "wav", "The whole mix, untouched"),
];
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Want {
    pub form: Form,
    /// How high the picture is
    pub h: u32,
    pub fps: f32,
    /// 0 small, 1 good, 2 best
    pub fine: u8,
    /// Only between two moments
    pub part: Option<(f64, f64)>,
}
impl Default for Want { fn default() -> Want { Want { form: Form::Mp4, h: 1080, fps: 30., fine: 1, part: None } } }
impl Want {
    pub fn size(&self, p: &Project) -> (u32, u32) { let h = (self.h.clamp(16, 4320) + 1) & !1; (((h as f32 * p.size.0 as f32 / p.size.1 as f32).round() as u32 + 1) & !1, h) }
    /// Bits in a second.
    pub fn rate(&self, p: &Project) -> u32 { let (w, h) = self.size(p); ((w * h) as f32 * (self.fps * 30.).sqrt() * [0.06, 0.13, 0.26][self.fine.min(2) as usize] * if self.form == Form::Hevc { 0.55 } else { 1. }).clamp(4e5, 1.6e8) as u32 }
    pub fn weight(&self, p: &Project) -> u64 {
        let secs = self.part.map_or(p.end(), |x| x.1 - x.0).max(0.);
        let (w, h) = self.size(p);
        let px = (w * h) as f64 * self.fps as f64 * secs;
        (match self.form { Form::Raw => px * 3. + secs * 192_000., Form::Pictures => px * 1.5 + secs * 192_000., Form::Gif => px * 0.35, Form::Wav => secs * 192_000., _ => secs * (self.rate(p) as f64 + 192_000.) / 8. }) as u64
    }
}
/// Something the film is written into, piece by piece.
pub trait Sink {
    fn picture(&mut self, p: &Pixmap) -> Result<(), String>;
    fn sound(&mut self, s: &[[f32; 2]]) -> Result<(), String>;
    fn end(self: Box<Self>) -> Result<(), String>;
}
#[derive(Default)]
pub struct State {
    pub done: AtomicU32,
    pub stop: AtomicBool,
    pub over: std::sync::Mutex<Option<Result<PathBuf, String>>>,
}
fn e(x: std::io::Error) -> String { if x.raw_os_error() == Some(112) || x.raw_os_error() == Some(28) { "The disk is full".into() } else { x.to_string() } }
/// Writes the whole film. What was begun is taken away again if it fails or is stopped.
pub fn write(p: &Project, w: &Want, to: &Path, src: &mut dyn Source, st: &State) -> Result<(), String> {
    let (a, b) = w.part.unwrap_or((0., p.end()));
    if b - a < 0.01 { return Err("There is nothing in the film yet".into()) }
    let fps = w.fps.clamp(1., 240.) as f64;
    let n = (((b - a) * fps).round() as u64).max(1);
    let size = w.size(p);
    let run = |src: &mut dyn Source| -> Result<(), String> {
        let mut s: Box<dyn Sink> = match w.form {
            Form::Mp4 | Form::Hevc => crate::plat::film_out(to, size, w.fps, w.rate(p), w.form == Form::Hevc)?,
            Form::Raw => Box::new(Avi::new(to, size, w.fps)?),
            Form::Pictures => Box::new(Shots::new(to)?),
            Form::Gif => Box::new(Loop { to: to.into(), l: vec![], fps: w.fps }),
            Form::Wav => Box::new(Wave::new(to)?),
        };
        let r = RATE as f64;
        let mut at = (a * r) as i64;
        for i in 0..n {
            if st.stop.load(Relaxed) { return Err(String::new()) }
            // the sound goes first by a little, so that neither waits long for the other
            let till = ((a + (i + 1) as f64 / fps) * r) as i64;
            if w.form != Form::Gif { let k = (till - at).max(0) as usize; let v = tone::mix(p, at, k, src); s.sound(&v)?; at = till }
            if w.form != Form::Wav { let q = show::picture(p, a + (i as f64 + 0.001) / fps, size.1, src); s.picture(&q)? }
            st.done.store(((i + 1) * 10_000 / n) as u32, Relaxed)
        }
        s.end()
    };
    let r = run(src);
    if r.is_err() { if w.form == Form::Pictures { let _ = std::fs::remove_dir_all(to); } else { let _ = std::fs::remove_file(to); } }
    r
}
fn flat(s: &[[f32; 2]]) -> Vec<u8> { s.iter().flatten().flat_map(|v| ((v.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes()).collect() }

// ---------------------------------------------------------------- a plain sound file

pub struct Wave { f: std::io::BufWriter<std::fs::File>, n: u32 }
impl Wave {
    pub fn new(to: &Path) -> Result<Wave, String> { let mut f = std::io::BufWriter::new(std::fs::File::create(to).map_err(e)?); f.write_all(&Wave::head(0)).map_err(e)?; Ok(Wave { f, n: 0 }) }
    fn head(n: u32) -> Vec<u8> { [&b"RIFF"[..], &(36u32.saturating_add(n)).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &RATE.to_le_bytes(), &(RATE * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes()].concat() }
}
impl Sink for Wave {
    fn picture(&mut self, _: &Pixmap) -> Result<(), String> { Ok(()) }
    fn sound(&mut self, s: &[[f32; 2]]) -> Result<(), String> { let b = flat(s); self.n = self.n.saturating_add(b.len() as u32); self.f.write_all(&b).map_err(e) }
    fn end(self: Box<Self>) -> Result<(), String> { let mut f = self.f.into_inner().map_err(|x| e(x.into_error()))?; f.seek(SeekFrom::Start(0)).map_err(e)?; f.write_all(&Wave::head(self.n)).map_err(e) }
}
// ---------------------------------------------------------------- every picture by itself

struct Shots { to: PathBuf, n: u32, s: Wave }
impl Shots { fn new(to: &Path) -> Result<Shots, String> { std::fs::create_dir_all(to).map_err(e)?; Ok(Shots { to: to.into(), n: 0, s: Wave::new(&to.join("Sound.wav"))? }) } }
impl Sink for Shots {
    fn picture(&mut self, p: &Pixmap) -> Result<(), String> { self.n += 1; std::fs::write(self.to.join(format!("Picture {:06}.png", self.n)), p.encode_png().map_err(|x| x.to_string())?).map_err(e) }
    fn sound(&mut self, s: &[[f32; 2]]) -> Result<(), String> { self.s.sound(s) }
    fn end(self: Box<Self>) -> Result<(), String> { Box::new(self.s).end() }
}
struct Loop { to: PathBuf, l: Vec<Arc<Pixmap>>, fps: f32 }
impl Sink for Loop {
    fn picture(&mut self, p: &Pixmap) -> Result<(), String> { if self.l.len() > 1500 { return Err("A GIF can only be short. Choose a smaller part, or MP4".into()) } self.l.push(Arc::new(p.clone())); Ok(()) }
    fn sound(&mut self, _: &[[f32; 2]]) -> Result<(), String> { Ok(()) }
    fn end(self: Box<Self>) -> Result<(), String> { std::fs::write(&self.to, crate::paint::gif(&self.l, self.fps)?).map_err(e) }
}
// ---------------------------------------------------------------- raw

/// Pictures and sound as they are, in the container every editing program reads. Files over a gigabyte go on in
/// further parts, as its extension for large files says.
struct Avi { f: std::io::BufWriter<std::fs::File>, at: u64, w: u32, h: u32, fps: f32, n: u32, sound: u32, first: u32, riff: u64, movi: u64, parts: [Vec<(u64, u32, u32)>; 2], ix: [Vec<(u32, u32)>; 2], old: Vec<(usize, u32, u32)>, segs: u32 }
const PART: u64 = 1 << 30;
const SLOTS: usize = 1024;
impl Avi {
    fn new(to: &Path, (w, h): (u32, u32), fps: f32) -> Result<Avi, String> {
        let f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(to).map_err(e)?);
        let mut a = Avi { f, at: 0, w, h, fps, n: 0, sound: 0, first: 0, riff: 0, movi: 0, parts: Default::default(), ix: Default::default(), old: vec![], segs: 0 };
        let head = a.head();
        a.put(&head)?;
        a.movi = a.at - 4;
        Ok(a)
    }
    fn put(&mut self, b: &[u8]) -> Result<(), String> { self.at += b.len() as u64; self.f.write_all(b).map_err(e) }
    fn line(&self) -> usize { (self.w as usize * 3 + 3) & !3 }
    /// Everything before the first picture. It is as long at the end as at the beginning.
    fn head(&self) -> Vec<u8> {
        let u = |v: u32| v.to_le_bytes().to_vec();
        let list = |n: &[u8], b: Vec<u8>| [&b"LIST"[..], &(b.len() as u32 + 4).to_le_bytes(), n, &b].concat();
        let chunk = |n: &[u8], b: Vec<u8>| [n, &(b.len() as u32).to_le_bytes(), &b[..]].concat();
        let (rate, scale) = if (self.fps - self.fps.round()).abs() < 0.001 { (self.fps.round() as u32, 1) } else { ((self.fps * 1001.).round() as u32 / 1000 * 1000, 1001) };
        let size = (self.line() * self.h as usize) as u32;
        let map = |k: usize, id: &[u8; 4]| { let mut b = [&4u16.to_le_bytes()[..], &[0, 0], &(self.parts[k].len() as u32).to_le_bytes(), id, &[0; 12]].concat(); for (o, s, d) in &self.parts[k] { b.extend(o.to_le_bytes()); b.extend(s.to_le_bytes()); b.extend(d.to_le_bytes()) } b.resize(24 + SLOTS * 16, 0); chunk(b"indx", b) };
        let strh = |kind: &[u8; 4], scale: u32, rate: u32, len: u32, buf: u32, one: u32| chunk(b"strh", [&kind[..], &[0; 4], &[0; 4], &[0; 4], &[0; 4], &u(scale), &u(rate), &u(0), &u(len), &u(buf), &u(u32::MAX), &u(one), &[0, 0, 0, 0], &(self.w as u16).to_le_bytes(), &(self.h as u16).to_le_bytes()].concat());
        let video = [strh(b"vids", scale, rate, self.n, size, 0), chunk(b"strf", [u(40), u(self.w), u(self.h), [1u16.to_le_bytes(), 24u16.to_le_bytes()].concat(), u(0), u(size), u(0), u(0), u(0), u(0)].concat()), map(0, b"00db")].concat();
        let audio = [strh(b"auds", 4, RATE * 4, self.sound / 4, RATE * 4, 4), chunk(b"strf", [&1u16.to_le_bytes()[..], &2u16.to_le_bytes(), &u(RATE), &u(RATE * 4), &4u16.to_le_bytes(), &16u16.to_le_bytes(), &[0, 0, 0, 0][..2]].concat()), map(1, b"01wb")].concat();
        let avih = chunk(b"avih", [u((1e6 / self.fps) as u32), u(0), u(0), u(0x10 | 0x100), u(self.first), u(0), u(2), u(size), u(self.w), u(self.h), vec![0; 16]].concat());
        let hdrl = list(b"hdrl", [avih, list(b"strl", video), list(b"strl", audio), list(b"odml", chunk(b"dmlh", [u(self.n), vec![0; 244]].concat()))].concat());
        [&b"RIFF"[..], &u(0), b"AVI ", &hdrl, b"LIST", &u(0), b"movi"].concat()
    }
    fn piece(&mut self, k: usize, b: &[u8]) -> Result<(), String> {
        let id: &[u8] = if k == 0 { b"00db" } else { b"01wb" };
        self.ix[k].push(((self.at + 8 - self.riff) as u32, b.len() as u32));
        if self.segs == 0 { self.old.push((k, (self.at - self.movi) as u32, b.len() as u32)) }
        self.put(&[id, &(b.len() as u32).to_le_bytes()].concat())?;
        self.put(b)
    }
    fn close(&mut self) -> Result<(), String> {
        for k in 0..2 {
            let l = std::mem::take(&mut self.ix[k]);
            if l.is_empty() { continue }
            let (id, own): (&[u8], &[u8]) = if k == 0 { (b"00db", b"ix00") } else { (b"01wb", b"ix01") };
            let mut b = [&2u16.to_le_bytes()[..], &[0, 1], &(l.len() as u32).to_le_bytes(), id, &self.riff.to_le_bytes(), &[0; 4]].concat();
            let mut long = 0;
            for (o, s) in &l { b.extend(o.to_le_bytes()); b.extend(s.to_le_bytes()); long += if k == 0 { 1 } else { s / 4 } }
            if self.parts[k].len() >= SLOTS { return Err("This film is too long for one raw file. Choose a part of it".into()) }
            self.parts[k].push((self.at, b.len() as u32 + 8, long));
            self.put(&[own, &(b.len() as u32).to_le_bytes(), &b[..]].concat())?
        }
        let movi = (self.at - self.movi) as u32;
        if self.segs == 0 {
            let mut b = vec![];
            for (k, o, s) in std::mem::take(&mut self.old) { b.extend(if k == 0 { b"00db" } else { b"01wb" }); b.extend(0x10u32.to_le_bytes()); b.extend(o.to_le_bytes()); b.extend(s.to_le_bytes()) }
            self.put(&[&b"idx1"[..], &(b.len() as u32).to_le_bytes(), &b].concat())?;
            self.first = self.n
        }
        let (riff, end) = (self.riff, self.at);
        self.f.seek(SeekFrom::Start(riff + 4)).map_err(e)?;
        self.f.write_all(&((end - riff - 8) as u32).to_le_bytes()).map_err(e)?;
        self.f.seek(SeekFrom::Start(self.movi - 4)).map_err(e)?;
        self.f.write_all(&movi.to_le_bytes()).map_err(e)?;
        self.f.seek(SeekFrom::Start(end)).map_err(e)?;
        self.segs += 1;
        Ok(())
    }
}
impl Sink for Avi {
    fn picture(&mut self, p: &Pixmap) -> Result<(), String> {
        if self.at - self.riff > PART { self.close()?; self.riff = self.at; self.put(&[&b"RIFF"[..], &[0; 4], b"AVIXLIST", &[0; 4], b"movi"].concat())?; self.movi = self.at - 4 }
        let (l, w) = (self.line(), self.w as usize);
        let mut b = vec![0u8; l * self.h as usize];
        for (y, o) in b.chunks_exact_mut(l).enumerate() { let s = &p.data()[(self.h as usize - 1 - y) * w * 4..]; for (o, s) in o.chunks_exact_mut(3).zip(s.chunks_exact(4)).take(w) { o.copy_from_slice(&[s[2], s[1], s[0]]) } }
        self.n += 1;
        self.piece(0, &b)
    }
    fn sound(&mut self, s: &[[f32; 2]]) -> Result<(), String> { let b = flat(s); self.sound = self.sound.wrapping_add(b.len() as u32); self.piece(1, &b) }
    fn end(mut self: Box<Self>) -> Result<(), String> {
        self.close()?;
        let mut h = self.head();
        // the sizes that were written already stay
        self.f.seek(SeekFrom::Start(8)).map_err(e)?;
        h.truncate(h.len() - 8);
        self.f.write_all(&h[8..]).map_err(e)?;
        self.f.flush().map_err(e)
    }
}
/// Words that are said, for players that show them: every title with its time.
pub fn words(p: &Project) -> String {
    let mut l: Vec<(&Clip, &Title)> = p.video.iter().filter(|l| !l.off).flat_map(|l| &l.clips).filter_map(|c| if let What::Title(t) = &c.what { Some((c, t)) } else { None }).filter(|c| !c.0.off).collect();
    l.sort_by(|a, b| a.0.at.total_cmp(&b.0.at));
    let s = |t: f64| { let m = (t * 1000.).round() as u64; format!("{:02}:{:02}:{:02},{:03}", m / 3_600_000, m / 60_000 % 60, m / 1000 % 60, m % 1000) };
    l.iter().enumerate().map(|(i, (c, t))| format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, s(c.at), s(c.end()), t.text)).collect()
}
/// And the other way: subtitles become titles.
pub fn read_words(s: &str) -> Vec<(f64, f64, String)> {
    let time = |t: &str| -> Option<f64> { let t = t.trim().split_whitespace().next()?.replace(',', "."); let mut v = 0.; for p in t.split(':') { v = v * 60. + p.parse::<f64>().ok()? } Some(v) };
    s.replace("\r\n", "\n").split("\n\n").filter_map(|b| {
        let mut l = b.lines().skip_while(|l| !l.contains("-->"));
        let (a, z) = l.next()?.split_once("-->")?;
        let (a, z) = (time(a)?, time(z)?);
        let t = l.collect::<Vec<_>>().join("\n");
        (z > a && !t.trim().is_empty()).then(|| (a, z, t.trim().to_string()))
    }).collect()
}
