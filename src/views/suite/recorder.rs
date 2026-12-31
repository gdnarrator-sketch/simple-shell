//! Recorder: voice notes. Each is a sound file of its own in Documents, so nothing is locked in here.
use super::*;
use crate::views::movie::Reel;
use crate::views::player::Ask;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub trait Mic {
    fn level(&self) -> f32;
    fn seconds(&self) -> f32;
    fn pause(&mut self, on: bool);
    fn bad(&self) -> Option<String>;
    fn stop(self: Box<Self>);
}
/// What a sound file begins with: one voice, sixteen bits.
pub fn head(bytes: u32, rate: u32) -> Vec<u8> {
    [&b"RIFF"[..], &(36 + bytes).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &rate.to_le_bytes(), &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &bytes.to_le_bytes()].concat()
}
/// How loud it is along the way, in this many steps, and how long it is.
fn wave(b: &[u8], n: usize) -> (Vec<f32>, f32) {
    if b.len() < 48 || &b[..4] != b"RIFF" { return (vec![], 0.) }
    let rate = u32::from_le_bytes(b[24..28].try_into().unwrap()).max(1);
    let d = &b[44..];
    let k = d.len() / 2;
    let v = (0..n).map(|i| { let (a, z) = (i * k / n, ((i + 1) * k / n).max(i * k / n + 1).min(k)); let step = ((z - a) / 200).max(1); (a..z).step_by(step).map(|j| i16::from_le_bytes([d[j * 2], d[j * 2 + 1]]).unsigned_abs()).max().unwrap_or(0) as f32 / 32768. }).collect();
    (v, k as f32 / rate as f32)
}
/// The part between two places, from 0 to 1.
fn cut(b: &[u8], from: f32, to: f32) -> Option<Vec<u8>> {
    if b.len() < 48 || &b[..4] != b"RIFF" { return None }
    let d = &b[44..];
    let at = |t: f32| ((d.len() / 2) as f32 * t.clamp(0., 1.)) as usize * 2;
    let p = d.get(at(from)..at(to))?;
    Some([head(p.len() as u32, u32::from_le_bytes(b[24..28].try_into().ok()?)), p.to_vec()].concat())
}
fn home() -> Option<PathBuf> { crate::plat::known("Documents").map(|d| PathBuf::from(d).join("Voice Recordings")) }
struct Take { path: PathBuf, name: String, at: i64, size: u64 }
type Drawn = Arc<Mutex<Option<(PathBuf, Vec<f32>, f32)>>>;
pub struct Recorder {
    l: Vec<Take>,
    pick: Option<PathBuf>,
    mic: Option<(Box<dyn Mic>, PathBuf, bool)>,
    levels: Vec<f32>,
    reel: Option<Box<dyn Reel>>,
    playing: bool,
    drawn: Drawn,
    wave: Vec<f32>,
    long: f32,
    name: String,
    named: Option<PathBuf>,
    trim: Option<[f32; 2]>,
    note: String,
    show: bool,
}
impl Recorder {
    pub fn new(_: &str) -> Recorder {
        let mut r = Recorder { l: vec![], pick: None, mic: None, levels: vec![], reel: None, playing: false, drawn: Default::default(), wave: vec![], long: 0., name: String::new(), named: None, trim: None, note: String::new(), show: false };
        r.look();
        if let Some(p) = r.l.first().map(|t| t.path.clone()) { r.open(p) }
        r
    }
    fn look(&mut self) {
        self.l = home().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter_map(|e| {
            let (p, m) = (e.path(), e.metadata().ok()?);
            if !p.extension()?.eq_ignore_ascii_case("wav") { return None }
            Some(Take { name: p.file_stem()?.to_string_lossy().into_owned(), at: m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64, size: m.len(), path: p })
        }).collect();
        self.l.sort_by_key(|t| -t.at)
    }
    fn open(&mut self, p: PathBuf) {
        (self.reel, self.playing, self.trim, self.wave, self.long) = (None, false, None, vec![], 0.);
        let (d, f) = (self.drawn.clone(), p.clone());
        std::thread::spawn(move || { let (v, l) = std::fs::read(&f).map(|b| wave(&b, 240)).unwrap_or_default(); *d.lock().unwrap() = Some((f, v, l)); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
        self.pick = Some(p)
    }
    fn start(&mut self) {
        let Some(d) = home() else { return };
        if std::fs::create_dir_all(&d).is_err() { self.note = "The folder for recordings couldn't be made".into(); return }
        let p = crate::views::finder::unique(&d, &crate::clock::now().format("Recording %b %-d %H-%M").to_string(), "wav");
        (self.reel, self.playing) = (None, false);
        self.note.clear();
        self.levels.clear();
        self.mic = crate::plat::mic(p.clone()).map(|m| (m, p, false))
    }
    fn stop(&mut self) {
        let Some((m, p, _)) = self.mic.take() else { return };
        let bad = m.bad();
        m.stop();
        if bad.is_some() { let _ = std::fs::remove_file(&p); }
        self.look();
        if bad.is_none() { self.open(p) }
    }
    fn play(&mut self, on: bool) {
        if on && self.reel.is_none() { self.reel = self.pick.as_ref().and_then(|p| crate::plat::reel(&p.to_string_lossy())) }
        self.playing = on && self.reel.is_some();
        if let Some(r) = &mut self.reel { let (p, l, _) = r.now(); if on && l > 0. && p >= l - 0.1 { r.ask(Ask::Seek(0.)) } r.ask(Ask::Play(on)) }
    }
}
fn time(s: f32) -> String { let s = s.max(0.); format!("{:02}:{:02}.{:01}", s as u32 / 60, s as u32 % 60, (s * 10.) as u32 % 10) }
impl Tool for Recorder {
    fn bye(&mut self) { self.stop(); self.reel = None }
    fn fresh(&mut self) -> bool {
        if let Some((m, ..)) = &self.mic { if let Some(b) = m.bad() { self.note = b; self.stop(); return true } }
        if self.playing { if let Some(r) = &self.reel { let (p, l, _) = r.now(); if r.bad() || l > 0. && p >= l - 0.08 { self.playing = false; return true } } }
        let Some((p, v, l)) = self.drawn.lock().unwrap().take() else { return false };
        if self.pick.as_ref() == Some(&p) { (self.wave, self.long) = (v, l) }
        true
    }
    fn pretend(&mut self) {
        let now = crate::clock::millis() / 1000;
        self.l = [("Song idea in the kitchen", 0, 1_900_000), ("Recipe from Mia", 90_000, 5_200_000), ("Lecture, part two", 280_000, 201_000_000), ("Note to self", 400_000, 800_000)].iter().map(|t| Take { path: format!("/r/{}.wav", t.0).into(), name: t.0.into(), at: now - t.1, size: t.2 }).collect();
        self.pick = Some(self.l[0].path.clone());
        self.wave = (0..240).map(|i| { let t = i as f32; ((t * 0.21).sin().abs() * 0.5 + (t * 0.77).sin().abs() * 0.4) * ((t * 0.035).sin().abs() * 0.8 + 0.2) }).collect();
        (self.long, self.show) = (19.8, true)
    }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "delete" => { crate::plat::trash(vec![v.into()]); (self.pick, self.reel, self.playing) = (None, None, false); self.l.retain(|t| t.path != Path::new(v)); if let Some(p) = self.l.first().map(|t| t.path.clone()) { self.open(p) } }
            "trim" => self.trim = Some([0.12, 0.86]),
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let red = rgb(0xf0372e);
        let sw = 244.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let rec = self.mic.is_some();
        let v = r(p.x, k.q.y + 54., p.w, p.h - 54. - 96.);
        const H: f32 = 52.;
        let id = hid("rc-l", 0);
        let tot = self.l.len() as f32 * H + 8.;
        let off = ui.scroll_begin(id, v, tot);
        let mut go = None;
        for (i, t) in self.l.iter().enumerate() {
            let b = r(p.x + 9., v.y + i as f32 * H - off, p.w - 18., H - 2.);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let on = self.pick.as_ref() == Some(&t.path) && !rec;
            let o = ui.click(hid("rc", i), b);
            if on { ui.c.rr(b, 9., th.text.a(0.11)) } else if o.hover { ui.c.rr(b, 9., th.text.a(0.04)) }
            ui.c.text(r(b.x + 12., b.y + 7., b.w - 24., 18.), &fit(&crate::tongue::own(&t.name), F(13.2, SEMI), b.w - 24., false), F(13.2, SEMI), th.text, Al::L);
            let w = plans::said(t.at + crate::clock::zone(t.at) as i64, false, false);
            ui.c.text(r(b.x + 12., b.y + 26., b.w - 24., 16.), &w, F(11.8, REG), th.text2, Al::L);
            ui.c.text(r(b.x + 12., b.y + 26., b.w - 24., 16.), &time((t.size.saturating_sub(44)) as f32 / 96_000.)[..5], F(11.8, REG), th.text2, Al::Rt);
            if o.clicked && !rec { go = Some(t.path.clone()) }
        }
        ui.scroll_end(id, v, tot);
        if let Some(p) = go { self.open(p) }
        // ---- the red button
        let (cx, cy) = (p.cx(), p.bottom() - 48.);
        let o = ui.click(hid("rc-go", 0), R::center(cx, cy, 62., 62.));
        ui.c.ring(cx, cy, 27., 3., th.text.a(0.35));
        let s = ui.anim(hid("rc-sh", 0), rec as u8 as f32, 14.);
        let z = 44. - 21. * s;
        ui.c.rr(R::center(cx, cy, z, z), z / 2. - (z / 2. - 5.) * s, if o.held { red.mix(Col::BLACK, 0.15) } else { red });
        if o.clicked { if rec { self.stop() } else { self.start() } }
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        if let Some((m, path, paused)) = &mut self.mic {
            // ---- while it listens
            if !*paused { self.levels.push(m.level()) }
            ui.m.blink = true;
            ui.m.pace = 0.05;
            let n = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            ui.c.text(r(e.x, e.y + 84., e.w, 28.), &crate::tongue::own(&n), F(19., BOLD), th.text, Al::C);
            ui.c.text(r(e.x, e.y + 112., e.w, 20.), if *paused { "Paused" } else { "Listening…" }, F(13., REG), if *paused { th.text2 } else { red }, Al::C);
            let w = r(e.x + 30., e.cy() - 70., e.w - 60., 140.);
            let many = (w.w / 5.) as usize;
            for (i, l) in self.levels.iter().rev().take(many).enumerate() { let h = (l.sqrt() * w.h).max(3.); ui.c.rr(r(w.right() - (i as f32 + 1.) * 5., w.cy() - h / 2., 3., h), 1.5, red.a(1. - i as f32 / many as f32 * 0.7)) }
            ui.c.text(r(e.x, e.cy() + 96., e.w, 48.), &time(m.seconds()), F(38., LIGHT), th.text, Al::C);
            if ui.button(hid("rc-pause", 0), R::center(e.cx() - 54., e.bottom() - 54., 96., 30.), if *paused { "Go On" } else { "Pause" }, false) { *paused = !*paused; let p = *paused; m.pause(p) }
            if ui.button(hid("rc-done", 0), R::center(e.cx() + 54., e.bottom() - 54., 96., 30.), "Done", true) { self.stop() }
            return
        }
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let Some(path) = self.pick.clone() else {
            if !self.note.is_empty() { return self.refused(ui, e) }
            return empty(ui, e, "No Recordings", "The red button starts one. Each is a sound file in Documents, in the folder Voice Recordings.")
        };
        match group(ui, &mut x, k.cy, "rc-t", &[("scissors", self.long > 1.), ("folder", true), ("trash-2", true)]) {
            Some(0) => self.trim = if self.trim.is_some() { None } else { Some([0., 1.]) },
            Some(1) => ui.cx.send(Cmd::Finder(path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())),
            Some(2) => ui.cx.send(Cmd::Show(Popup::Alert("Move this recording to the Trash?".into(), "Until the Trash is emptied, it can be put back.".into(), "Move to Trash".into(), Box::new(todo("voice", &format!("delete:{}", path.display())))))),
            _ => {}
        }
        // ---- its name can be written over
        if self.named.as_ref() != Some(&path) { self.name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned(); self.named = Some(path.clone()) }
        let nb = R::center(e.cx(), e.y + 98., (e.w - 80.).min(420.), 34.);
        let go = ui.field(hid("rc-name", 0), nb, &mut self.name, "Name", F(19., BOLD), true).1;
        let away = ui.m.focus != hid("rc-name", 0);
        if (go || away) && self.name.trim() != path.file_stem().unwrap_or_default().to_string_lossy() {
            let n: String = self.name.trim().chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect();
            let to = path.with_file_name(format!("{n}.wav"));
            (self.reel, self.playing) = (None, false);
            if !n.is_empty() && !to.exists() && std::fs::rename(&path, &to).is_ok() { self.look(); self.pick = Some(to) } else { self.named = None }
            return
        }
        // ---- the wave
        let w = r(e.x + 34., e.cy() - 66., e.w - 68., 124.);
        let (pos, long) = self.reel.as_ref().map(|r| r.now()).filter(|n| n.1 > 0.).map_or((if self.show { 7.4 } else { 0. }, self.long), |n| (n.0, n.1));
        let at = if long > 0. { (pos / long).clamp(0., 1.) } else { 0. };
        ui.c.rr(w.inset(-10.), 14., th.text.a(0.035));
        let n = (w.w / 5.) as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let l = self.wave.get((t * self.wave.len() as f32) as usize).copied().unwrap_or(0.);
            let h = (l.sqrt() * w.h).max(3.);
            let out = self.trim.is_some_and(|x| t < x[0] || t > x[1]);
            ui.c.rr(r(w.x + i as f32 * 5., w.cy() - h / 2., 3., h), 1.5, if out { th.text.a(0.12) } else if t < at { red } else { th.text.a(0.34) })
        }
        ui.c.rr(r(w.x + at * w.w - 1., w.y - 6., 2., w.h + 12.), 1., red);
        if let Some(x) = &mut self.trim {
            for i in 0..2 {
                let g = r(w.x + x[i] * w.w - 6., w.y - 10., 12., w.h + 20.);
                let o = ui.click(hid("rc-trim", i), g.inset(-5.));
                if ui.m.active == hid("rc-trim", i) && ui.i.down { let t = ((ui.i.mouse.0 - w.x) / w.w).clamp(0., 1.); x[i] = if i == 0 { t.min(x[1] - 0.02) } else { t.max(x[0] + 0.02) } }
                ui.c.rr(g, 5., if o.hover { rgb(0xffc21f) } else { rgb(0xf5b51b) });
                ui.c.rr(R::center(g.cx(), g.cy(), 2., 16.), 1., Col::BLACK.a(0.45))
            }
        } else {
            let o = ui.click(hid("rc-seek", 0), w);
            if o.down { if self.reel.is_none() { self.play(false); self.reel = crate::plat::reel(&path.to_string_lossy()) } let t = ((ui.i.mouse.0 - w.x) / w.w).clamp(0., 1.); if let Some(r) = &mut self.reel { r.ask(Ask::Seek(t * long)) } }
        }
        ui.c.text(r(w.x, w.bottom() + 16., 90., 18.), &time(at * long), F(12.4, REG), th.text2, Al::L);
        ui.c.text(r(w.right() - 90., w.bottom() + 16., 90., 18.), &time(long), F(12.4, REG), th.text2, Al::Rt);
        let y = e.bottom() - 62.;
        if let Some(t) = self.trim {
            if ui.button(hid("rc-keep", 0), R::center(e.cx() + 62., y, 112., 30.), "Save as Copy", true) {
                let to = crate::views::finder::unique(path.parent().unwrap_or(Path::new("")), &format!("{} cut", self.name.trim()), "wav");
                if std::fs::read(&path).ok().and_then(|b| cut(&b, t[0], t[1])).is_some_and(|b| std::fs::write(&to, b).is_ok()) { self.look(); self.open(to) } else { self.note = "It couldn't be saved".into() }
                return
            }
            if ui.button(hid("rc-no", 0), R::center(e.cx() - 50., y, 86., 30.), "Cancel", false) { self.trim = None }
        } else {
            for (i, (s, x, z, d)) in [("rotate-ccw", -64., 21., -15f32), (if self.playing { "*pause" } else { "*play" }, 0., 30., 0.), ("rotate-cw", 64., 21., 15.)].into_iter().enumerate() {
                let b = R::center(e.cx() + x, y, 48., 44.);
                let o = ui.click(hid("rc-b", i), b);
                ui.c.sym_w(s, b.cx(), b.cy(), if o.held { z * 0.9 } else { z }, if o.hover { th.text } else { th.text.a(0.85) }, 1.9);
                if d != 0. { ui.c.text(R::center(b.cx(), b.cy() + 0.5, 20., 12.), "15", F(7., BOLD), th.text, Al::C); }
                if o.clicked { if d == 0. { let on = !self.playing; self.play(on) } else if let Some(r) = &mut self.reel { r.ask(Ask::Seek((pos + d).clamp(0., long))) } }
            }
            if ui.i.focused && ui.m.focus == 0 && ui.i.text == " " { let on = !self.playing; self.play(on) }
        }
        if self.playing { ui.m.blink = true; ui.m.pace = 0.05 }
        if !self.note.is_empty() { self.refused(ui, r(e.x, e.y + 130., e.w, 60.)) }
    }
}
impl Recorder {
    fn refused(&self, ui: &mut Ui, e: R) {
        let th = ui.cx.th.clone();
        ui.c.para(R::center(e.cx(), e.cy() - 10., (e.w - 60.).min(380.), 18.), &self.note, F(13., REG), th.text2, 18., 3, Al::C);
        if self.note.contains("privacy") && ui.button(hid("rc-set", 0), R::center(e.cx(), e.cy() + 38., 150., 28.), "Open That Setting", false) { ui.cx.send(Cmd::Uri("ms-settings:privacy-microphone".into())) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waves() {
        let s: Vec<u8> = (0..1000i32).flat_map(|i| (if i < 500 { 0i16 } else { 16384 }).to_le_bytes()).collect();
        let b = [head(2000, 1000), s].concat();
        let (v, l) = wave(&b, 4);
        assert_eq!((v, l), (vec![0., 0., 0.5, 0.5], 1.));
        let c = cut(&b, 0.5, 0.75).unwrap();
        assert_eq!((wave(&c, 2), c.len()), ((vec![0.5, 0.5], 0.25), 544));
        assert!(cut(b"no", 0., 1.).is_none() && wave(b"", 3).0.is_empty());
        assert_eq!(time(75.34), "01:15.3");
    }
}
