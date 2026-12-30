//! Reads the files of a project: photos by itself, films and sound with what the system has.
use super::*;
use crate::gfx::{decode, shrink, Pixmap};
use std::collections::HashMap;

pub struct Files {
    photos: HashMap<u64, (u32, Arc<Pixmap>)>,
    deep: Option<Box<dyn Source>>,
}
impl Default for Files { fn default() -> Files { Files::new() } }
impl Files { pub fn new() -> Files { Files { photos: HashMap::new(), deep: crate::plat::film_source() } } }
impl Source for Files {
    fn about(&mut self, path: &str) -> Option<Media> {
        let name = std::path::Path::new(path).file_name()?.to_string_lossy().into_owned();
        let m = Media { path: path.into(), name, sort: sort(path)?, ..Default::default() };
        if m.sort == Sort::Photo { let p = decode(&std::fs::read(path).ok()?, 8192)?; return Some(Media { size: (p.width(), p.height()), ..m }) }
        let a = self.deep.as_mut()?.about(path)?;
        if a.secs <= 0. { return None }
        // a film without a picture is sound
        let sort = if m.sort == Sort::Film && a.size.0 == 0 { Sort::Sound } else { m.sort };
        Some(Media { secs: a.secs, size: a.size, fps: a.fps, sound: a.sound, sort, ..m })
    }
    fn picture(&mut self, m: &Media, t: f64, h: u32) -> Option<Arc<Pixmap>> {
        if m.sort != Sort::Photo { return self.deep.as_mut()?.picture(m, t, h) }
        if let Some((had, p)) = self.photos.get(&m.id) { if *had >= h { return Some(p.clone()) } }
        let p = decode(&std::fs::read(&m.path).ok()?, 8192)?;
        // a little larger than needed: photos are zoomed into
        let most = (h.max(360) as f32 * 1.3 * p.width().max(p.height()) as f32 / p.height() as f32) as u32;
        let p = Arc::new(if p.width().max(p.height()) > most { shrink(p, most) } else { p });
        if self.photos.len() > 24 { self.photos.clear() }
        self.photos.insert(m.id, (h, p.clone()));
        Some(p)
    }
    fn second(&mut self, m: &Media, n: u32) -> Option<Arc<Vec<[f32; 2]>>> { if m.sort == Sort::Photo || !m.sound { None } else { self.deep.as_mut()?.second(m, n) } }
}

/// Where there is no Windows, for trying things out: a program that can read films, if it is installed.
#[cfg(not(windows))]
pub struct Tool3 { pics: HashMap<(u64, i64, u32), Arc<Pixmap>>, secs: HashMap<(u64, u32), Option<Arc<Vec<[f32; 2]>>>> }
#[cfg(not(windows))]
impl Tool3 { pub fn open() -> Option<Tool3> { std::process::Command::new("ffmpeg").arg("-version").output().ok()?; Some(Tool3 { pics: HashMap::new(), secs: HashMap::new() }) } }
#[cfg(not(windows))]
fn ffmpeg(a: &[&str]) -> Option<Vec<u8>> { let o = std::process::Command::new("ffmpeg").args(["-v", "error", "-nostdin"]).args(a).output().ok()?; o.status.success().then_some(o.stdout) }
#[cfg(not(windows))]
impl Source for Tool3 {
    fn about(&mut self, path: &str) -> Option<Media> {
        let o = std::process::Command::new("ffprobe").args(["-v", "error", "-of", "json", "-show_streams", "-show_format", path]).output().ok()?;
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
        let s = v["streams"].as_array()?;
        let f = s.iter().find(|s| s["codec_type"] == "video");
        let fps = f.and_then(|f| f["avg_frame_rate"].as_str()).and_then(|r| r.split_once('/')).and_then(|(a, b)| Some(a.parse::<f32>().ok()? / b.parse::<f32>().ok()?)).filter(|v| v.is_finite()).unwrap_or(0.);
        Some(Media { secs: v["format"]["duration"].as_str()?.parse().ok()?, size: f.map_or((0, 0), |f| (f["width"].as_u64().unwrap_or(0) as u32, f["height"].as_u64().unwrap_or(0) as u32)), fps, sound: s.iter().any(|s| s["codec_type"] == "audio"), ..Default::default() })
    }
    fn picture(&mut self, m: &Media, t: f64, h: u32) -> Option<Arc<Pixmap>> {
        let h = (h.min(m.size.1.max(16)) + 1) & !1;
        let fps = m.fps.max(1.) as f64;
        let n = (t * fps + 1e-3).floor() as i64;
        if let Some(p) = self.pics.get(&(m.id, n, h)) { return Some(p.clone()) }
        let w = ((h as f32 * m.size.0 as f32 / m.size.1.max(1) as f32).round() as u32 + 1) & !1;
        // a second at a time, as asking for each picture is slow
        let (start, count) = (n as f64 / fps, 12usize);
        let b = ffmpeg(&["-ss", &format!("{:.4}", (start - 0.3 / fps).max(0.)), "-i", &m.path, "-frames:v", &count.to_string(), "-vf", &format!("scale={w}:{h}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])?;
        if self.pics.len() > 400 { self.pics.clear() }
        for (i, c) in b.chunks_exact((w * h * 4) as usize).enumerate() { if let Some(p) = crate::gfx::from_rgba(w, h, c) { self.pics.insert((m.id, n + i as i64, h), Arc::new(p)); } }
        self.pics.get(&(m.id, n, h)).cloned()
    }
    fn second(&mut self, m: &Media, n: u32) -> Option<Arc<Vec<[f32; 2]>>> {
        if let Some(s) = self.secs.get(&(m.id, n)) { return s.clone() }
        let b = ffmpeg(&["-ss", &n.to_string(), "-i", &m.path, "-t", "20", "-vn", "-f", "f32le", "-ac", "2", "-ar", "48000", "-"]).unwrap_or_default();
        let l: Vec<[f32; 2]> = b.chunks_exact(8).map(|c| [f32::from_le_bytes(c[..4].try_into().unwrap()), f32::from_le_bytes(c[4..].try_into().unwrap())]).collect();
        for i in 0..20 { let k = i as usize * RATE as usize; let v = l.get(k..(k + RATE as usize).min(l.len())).filter(|v| !v.is_empty()).map(|v| Arc::new(v.to_vec())); self.secs.insert((m.id, n + i), v); }
        self.secs.get(&(m.id, n)).cloned().flatten()
    }
}
/// The same for writing.
#[cfg(not(windows))]
pub struct Pipe { to: std::path::PathBuf, c: std::process::Child, wav: super::out::Wave, tmp: std::path::PathBuf }
#[cfg(not(windows))]
impl Pipe {
    pub fn new(to: &std::path::Path, (w, h): (u32, u32), fps: f32, rate: u32, new: bool) -> Result<Pipe, String> {
        let (v, tmp) = (to.with_extension("v.mp4"), to.with_extension("tmp.wav"));
        let c = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-", "-c:v", if new { "libx265" } else { "libx264" }, "-preset", "veryfast", "-pix_fmt", "yuv420p", "-b:v", &rate.to_string()]).arg(v).stdin(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        Ok(Pipe { to: to.into(), c, wav: super::out::Wave::new(&tmp)?, tmp })
    }
}
#[cfg(not(windows))]
impl super::out::Sink for Pipe {
    fn picture(&mut self, p: &Pixmap) -> Result<(), String> { use std::io::Write; self.c.stdin.as_mut().unwrap().write_all(p.data()).map_err(|e| e.to_string()) }
    fn sound(&mut self, s: &[[f32; 2]]) -> Result<(), String> { self.wav.sound(s) }
    fn end(self: Box<Self>) -> Result<(), String> {
        let mut s = *self;
        drop(s.c.stdin.take());
        let ok = s.c.wait().map_err(|e| e.to_string())?.success();
        Box::new(s.wav).end()?;
        let v = s.to.with_extension("v.mp4");
        let r = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&v).arg("-i").arg(&s.tmp).args(["-c:v", "copy", "-c:a", "aac", "-shortest"]).arg(&s.to).status().map_err(|e| e.to_string())?;
        let _ = (std::fs::remove_file(v), std::fs::remove_file(s.tmp));
        if ok && r.success() { Ok(()) } else { Err("the film couldn't be written".into()) }
    }
}
#[cfg(all(test, not(windows)))]
mod tests {
    use super::super::out::{write, Form, State, Want};
    use super::*;
    fn make(dir: &std::path::Path) -> Option<[String; 2]> {
        Tool3::open()?;
        std::fs::create_dir_all(dir).unwrap();
        let (a, b) = (dir.join("a.mp4"), dir.join("b.mp4"));
        // red with a high tone, then blue with silence in the middle
        ffmpeg(&["-y", "-f", "lavfi", "-i", "color=c=0xe02020:s=640x360:r=30:d=3", "-f", "lavfi", "-i", "sine=f=880:r=48000:d=3", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "aac", a.to_str()?])?;
        ffmpeg(&["-y", "-f", "lavfi", "-i", "color=c=0x2030e0:s=640x360:r=30:d=4", "-f", "lavfi", "-i", "aevalsrc='if(between(t,1.2,2.8),0,0.4*sin(2*PI*300*t))':s=48000:d=4", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "aac", b.to_str()?])?;
        Some([a.to_str()?.into(), b.to_str()?.into()])
    }
    #[test]
    fn a_film_is_cut_shown_heard_and_written() {
        let dir = std::env::temp_dir().join(format!("cut-{}", std::process::id()));
        let Some(l) = make(&dir) else { return eprintln!("nothing here can read films") };
        let mut src = Files::new();
        let mut p = Project::default();
        for f in &l { let mut m = src.about(f).unwrap(); assert_eq!((m.size, m.sound, m.fps), ((640, 360), true, 30.)); m.id = p.id(); p.suit(&m); p.media.push(m); }
        assert_eq!((p.size, p.fps), ((640, 360), 30.));
        let (a, b) = (p.media[0].id, p.media[1].id);
        let x = p.append(a, 0.).unwrap();
        let y = p.append(b, 0.).unwrap();
        p.trim(x, false, 2.);
        let at = |p: &Project, t: f64, src: &mut Files| { let q = show::picture(p, t, 180, src); let c = q.pixel(160, 90).unwrap(); (c.red(), c.green(), c.blue()) };
        let (r, bl) = (at(&p, 0.5, &mut src), at(&p, 2.5, &mut src));
        assert!(r.0 > 190 && r.2 < 70 && bl.2 > 190 && bl.0 < 70, "{r:?} {bl:?}");
        // halfway through a dissolve it is some of both
        p.clip_mut(y).unwrap().join = Some((0, 1.));
        let m = at(&p, 2.5, &mut src);
        assert!(m.0 > 80 && m.2 > 80, "{m:?}");
        // every way over begins with the one and ends with the other
        for k in 0..JOINS.len() as u8 { p.clip_mut(y).unwrap().join = Some((k, 1.)); let (s, e) = (at(&p, 2.0, &mut src), at(&p, 2.999, &mut src)); assert!(s.0 > 120 && s.2 < 110, "{k} starts with {s:?}"); assert!(e.2 > 150 && e.0 < 110, "{k} ends with {e:?}") }
        p.clip_mut(y).unwrap().join = None;
        let pitch = |v: &[[f32; 2]]| v.windows(2).filter(|w| w[0][0] <= 0. && w[1][0] > 0.).count() as f32 / v.len() as f32 * RATE as f32;
        let s = tone::mix(&p, 12_000, 24_000, &mut src);
        assert!((pitch(&s) - 880.).abs() < 12., "{}", pitch(&s));
        // twice as fast, and still as high
        p.set_speed(x, 2.);
        let s = tone::mix(&p, 9_600, 24_000, &mut src);
        assert!((pitch(&s) - 880.).abs() < 40., "{}", pitch(&s));
        p.clip_mut(x).unwrap().pitch = false;
        let s = tone::mix(&p, 9_600, 24_000, &mut src);
        assert!((pitch(&s) - 1760.).abs() < 40., "{}", pitch(&s));
        // it finds the pause, and the place where one picture ends
        let k = p.med(b).unwrap().clone();
        let w = eyes::peaks(&k, &mut src, &|_| true);
        let q = eyes::quiet(&w, 0.5);
        assert!(q.len() == 1 && (q[0].0 - 1.32).abs() < 0.12 && (q[0].1 - 2.7).abs() < 0.12, "{q:?}");
        for (f, end) in [(Form::Mp4, "o.mp4"), (Form::Raw, "o.avi")] {
            let to = dir.join(end);
            write(&p, &Want { form: f, h: 180, fps: 30., ..Default::default() }, &to, &mut src, &State::default()).unwrap();
            let mut m = src.about(to.to_str().unwrap()).unwrap();
            m.id = 900 + f as u64;
            assert!((m.secs - 5.).abs() < 0.15 && m.size == (320, 180) && m.sound, "{m:?}");
            let c = src.picture(&m, 3., 180).unwrap().pixel(100, 100).unwrap();
            assert!(c.blue() > 180 && c.red() < 80);
            if f == Form::Mp4 { let c = eyes::scenes(&m, 0., 5., &mut src, &|| false); assert!(c.len() == 1 && (c[0] - 1.).abs() < 0.08, "{c:?}") }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn the_beat_is_found() {
        struct Drum(f64);
        impl Source for Drum {
            fn about(&mut self, _: &str) -> Option<Media> { None }
            fn picture(&mut self, _: &Media, _: f64, _: u32) -> Option<Arc<Pixmap>> { None }
            fn second(&mut self, _: &Media, n: u32) -> Option<Arc<Vec<[f32; 2]>>> {
                let b = 60. / self.0;
                Some(Arc::new((0..RATE).map(|i| { let t = n as f64 + i as f64 / RATE as f64 - 0.25; let u = t.rem_euclid(b); let k = (t / b).floor() as i64; let v = (u * 60. * std::f64::consts::TAU).sin() * (-u * 18.).exp() * if k % 2 == 0 { 0.9 } else { 0.6 } + ((t * 2_000.).sin() * 0.02); [v as f32; 2] }).collect()))
            }
        }
        for bpm in [96., 120., 128.] {
            let (l, got) = eyes::beats(&Media { secs: 40., ..Default::default() }, &mut Drum(bpm));
            assert!((got - bpm as f32).abs() < 1.2, "{bpm}: {got}");
            let off = l.iter().skip(4).map(|t| { let u = (t - 0.25).rem_euclid(60. / bpm); u.min(60. / bpm - u) }).fold(0f64, f64::max);
            assert!(off < 0.05, "{bpm}: {off}")
        }
    }
    #[test]
    fn subtitles_there_and_back() {
        let mut p = Project::default();
        p.place((false, 1), Clip { what: What::Title(Title { text: "Hello\nthere".into(), ..Default::default() }), at: 1.5, len: 2., ..Default::default() });
        assert_eq!(super::super::out::read_words(&super::super::out::words(&p)), [(1.5, 3.5, "Hello\nthere".to_string())])
    }
}
