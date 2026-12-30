//! Simple Cut Professional: films, cut by hand or with a word to the helper. What a project is and can do is in
//! `crate::cut`; this is its window, which can be laid out in four ways.
use super::*;
use crate::cut::{self as ct, eyes, out, play::Player, Clip, Fx, Grade, Lane, Media, Project, Sort, Title, Way, What};
use crate::gfx::Glass as Lens2;
use crate::tweak::from_hsv;
use crate::views::drop::Drop as Drip;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};

const LAYOUTS: [(&str, &str); 4] = [
    ("Simple", "The film in front, everything else is glass that comes when you need it."),
    ("Like DaVinci Resolve", "A page for each step along the bottom, from Media to Deliver."),
    ("Like Premiere Pro", "Four panels: settings, the film, your files, and the timeline with its tools."),
    ("Like Final Cut Pro", "Your files on the left, a storyline without gaps below."),
];
/// The drawers of the dock: symbol and name.
const PARTS: [(&str, &str); 7] = [("film", "Media"), ("type", "Titles"), ("layers", "Transitions"), ("wand-sparkles", "Effects"), ("palette", "Color"), ("volume-2", "Sound"), ("sparkles", "Helper")];
const PAGES: [(&str, &str); 5] = [("images", "Media"), ("scissors", "Edit"), ("palette", "Color"), ("volume-2", "Sound"), ("rocket", "Deliver")];

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Prefs { set: bool, layout: usize, loose: bool, last: Option<PathBuf> }
#[derive(Clone)]
enum Grab {
    Scrub,
    /// Everything as it was, which clips, where it was taken, and whether it left the place yet
    Move(Arc<Project>, Vec<u64>, f64, bool),
    Trim(Arc<Project>, u64, bool),
    Slip(Arc<Project>, u64, f64),
    Fade(Arc<Project>, u64, bool),
    /// Something from a drawer on its way to the timeline
    Bring(Clip, String, bool),
    Hold(Arc<Project>, u64, (f32, f32), bool),
    Wheel(usize),
    Split(f32),
}
struct Going { want: out::Want, st: Arc<out::State>, name: String }
pub struct Cut {
    prefs: Prefs,
    p: Project,
    open: bool,
    file: Option<PathBuf>,
    past: Vec<Project>,
    next: Vec<Project>,
    rev: u64,
    shown: u64,
    changed: bool,
    kept: std::time::Instant,
    player: Option<Player>,
    pic: Option<Arc<Pixmap>>,
    /// The film, large and out of focus: what the glass lies on
    aura: Option<(std::time::Instant, Arc<Pixmap>)>,
    sel: Vec<u64>,
    /// Pixels for a second, and the second at the left edge
    zoom: f32,
    from: f64,
    fitted: bool,
    blade: bool,
    grab: Option<Grab>,
    hint: Option<(Way, f64, f64)>,
    snapped: Option<f64>,
    part: Option<usize>,
    page: usize,
    tab: usize,
    drip: Drip,
    clipboard: Vec<Clip>,
    seen: Seen,
    note: (String, f32),
    ask: String,
    said: Vec<(bool, String)>,
    edit: (u64, String),
    going: Option<Going>,
    deliver: bool,
    want: out::Want,
    setup: Option<usize>,
    shelf: Option<Vec<(PathBuf, String, String)>>,
    tl: f32,
    wheel: Arc<Pixmap>,
    dark: Option<(crate::theme::Theme, Col)>,
    mic: Option<(Box<dyn recorder::Mic>, PathBuf, f64)>,
    find: String,
    still: bool,
    chip: Option<u64>,
}
fn home() -> Option<PathBuf> { crate::plat::known("Movies").or_else(|| crate::plat::known("Videos")).or_else(|| crate::plat::known("Documents")).map(|p| Path::new(&p).join("Simple Cut")) }
fn short(t: f64) -> String { let s = t.max(0.); if s < 60. { format!("{:.1}s", s) } else { format!("{}:{:02}", s as u64 / 60, s as u64 % 60) } }
include!("cut/eyes.rs");
include!("cut/stage.rs");
include!("cut/reel.rs");
include!("cut/side.rs");
include!("cut/help.rs");
impl Cut {
    pub fn new(what: &str) -> Cut {
        let prefs: Prefs = load("cut");
        let setup = (!prefs.set).then_some(0);
        // the wheel of colors, drawn once
        let mut w = Pixmap::new(220, 220).unwrap();
        for y in 0..220 { for x in 0..220 { let (dx, dy) = (x as f32 - 109.5, y as f32 - 109.5); let d = (dx * dx + dy * dy).sqrt() / 109.; if d < 1. { let c = from_hsv([dy.atan2(dx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU, d.powf(1.3) * 0.86, 0.34 + 0.38 * d]); let a = ((1. - d) * 109.).min(1.); let i = (y * 220 + x) * 4; w.data_mut()[i..i + 4].copy_from_slice(&[(c.0 as f32 * a) as u8, (c.1 as f32 * a) as u8, (c.2 as f32 * a) as u8, (255. * a) as u8]) } } }
        let mut c = Cut { prefs, p: Project::default(), open: false, file: None, past: vec![], next: vec![], rev: 1, shown: 0, changed: false, kept: std::time::Instant::now(), player: None, pic: None, aura: None, sel: vec![], zoom: 40., from: 0., fitted: false, blade: false, grab: None, hint: None, snapped: None, part: Some(0), page: 1, tab: 0, drip: Drip::default(), clipboard: vec![], seen: Seen::new(), note: (String::new(), 0.), ask: String::new(), said: vec![], edit: (0, String::new()), going: None, deliver: false, want: Default::default(), setup, shelf: None, tl: 0., wheel: Arc::new(w), dark: None, mic: None, find: String::new(), still: false, chip: None };
        if !what.is_empty() { c.bring(&[what.strip_prefix("file:").unwrap_or(what).to_string()]) }
        c
    }
    fn remember(&self) { if !self.still { save("cut", &self.prefs); } }
    fn say(&mut self, s: &str) { self.note = (s.into(), 4.) }
    fn now(&mut self) -> f64 { self.player.as_mut().map_or(0., |p| p.now()) }
    fn seek(&mut self, t: f64) { let t = self.p.snap(t).min(self.p.end()); if let Some(p) = &mut self.player { p.seek(t) } }
    fn mark(&mut self) { self.past.push(self.p.clone()); if self.past.len() > 200 { self.past.remove(0); } self.next.clear(); self.touch() }
    fn touch(&mut self) { self.rev += 1; self.changed = true; self.p.magnet = matches!(self.prefs.layout, 0 | 3) != self.prefs.loose }
    fn undo(&mut self, on: bool) {
        let (a, b) = if on { (&mut self.next, &mut self.past) } else { (&mut self.past, &mut self.next) };
        if let Some(p) = a.pop() { b.push(std::mem::replace(&mut self.p, p)); self.sel.retain(|i| self.p.clip(*i).is_some()); self.touch() }
    }
    fn one(&self) -> Option<&Clip> { self.sel.first().and_then(|i| self.p.clip(*i)) }
    /// Changes every chosen clip.
    fn all(&mut self, f: impl Fn(&mut Clip)) { if self.sel.is_empty() { return self.say("Click a clip in the timeline first") } self.mark(); for i in self.sel.clone() { if let Some(c) = self.p.clip_mut(i) { f(c) } } }
    fn begin(&mut self, p: Project, file: Option<PathBuf>) {
        self.keep();
        (self.p, self.file, self.open, self.changed, self.fitted, self.from) = (p, file, true, false, false, 0.);
        (self.past, self.next, self.sel, self.pic, self.aura) = (vec![], vec![], vec![], None, None);
        self.rev += 1;
        self.player = None;
        if let Some(f) = &self.file { self.prefs.last = Some(f.clone()) }
        self.part = Some(0);
        self.touch();
        self.changed = false
    }
    fn load_file(&mut self, p: &Path) { match std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| Project::open(&b)) { Ok(mut q) => { q.name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned(); self.begin(q, Some(p.into())) } Err(e) => self.say(&e) } }
    /// Brings files in: a project is opened, everything else becomes media.
    fn bring(&mut self, l: &[String]) {
        if let Some(p) = l.iter().find(|p| p.to_lowercase().ends_with(&format!(".{}", ct::ENDING))) { return self.load_file(&PathBuf::from(p)) }
        if !self.open { self.begin(Project::default(), None) }
        for p in l {
            if p.to_lowercase().ends_with(".srt") { if let Ok(s) = std::fs::read_to_string(p) { self.subtitles(&s) } continue }
            if ct::sort(p).is_some() && !self.p.media.iter().any(|m| m.path == *p) { self.seen.ask(Job::About(p.clone())) }
        }
        self.part = Some(0)
    }
    fn subtitles(&mut self, s: &str) {
        self.mark();
        let l = out::read_words(s);
        let n = l.len();
        for (a, b, t) in l { let w = self.p.free(false, a, b, 1); self.p.place(w, Clip { name: t.lines().next().unwrap_or("").into(), what: What::Title(Title { text: t, size: 54., weight: 600, back: 3, fill: [10; 3], moves: 0, ..Default::default() }), at: a, len: b - a, y: 0.38, ..Default::default() }); }
        self.say(&format!("{n} subtitles were added"))
    }
    fn keep(&mut self) {
        if !self.changed || self.still { return }
        // an empty project isn't worth a file
        if self.file.is_none() && self.p.media.is_empty() && self.p.end() == 0. { return }
        let Some(to) = self.file.clone().or_else(|| { let d = home().filter(|d| std::fs::create_dir_all(d).is_ok())?; Some(crate::views::finder::unique(&d, &self.p.name, ct::ENDING)) }) else { return };
        let t = to.with_extension("new");
        if std::fs::write(&t, self.p.save()).and_then(|_| std::fs::rename(&t, &to)).is_ok() { (self.changed, self.shelf) = (false, None); self.p.name = to.file_stem().unwrap_or_default().to_string_lossy().into_owned(); self.prefs.last = Some(to.clone()); self.file = Some(to); self.remember(); }
    }
    fn split(&mut self) {
        let t = self.now();
        self.mark();
        let l: Vec<u64> = self.sel.iter().copied().filter(|i| self.p.clip(*i).is_some_and(|c| c.at < t && c.end() > t)).collect();
        let n = if l.is_empty() { self.p.split_all(t) } else { l.iter().filter_map(|i| self.p.split(*i, t)).count() };
        if n == 0 { self.past.pop(); self.say("Move the playhead over a clip to cut it") }
    }
    fn delete(&mut self, close: bool) { if self.sel.is_empty() { return } self.mark(); let l = std::mem::take(&mut self.sel); self.p.remove(&l, close) }
    fn paste(&mut self) {
        if self.clipboard.is_empty() { return }
        let t = self.now();
        self.mark();
        let l = self.clipboard.clone();
        let a = l.iter().map(|c| c.at).fold(f64::MAX, f64::min);
        self.sel.clear();
        for c in l { let sound = matches!(c.what, What::Media(m) if self.p.med(m).is_some_and(|m| m.sort == Sort::Sound)) || c.apart; let at = t + c.at - a; let w = if self.p.magnet && !sound && !matches!(c.what, What::Title(_) | What::Adjust) { (false, 0) } else { self.p.free(sound, at, at + c.len, if sound { 0 } else { 1 }) }; let n = self.p.place(w, Clip { id: 0, at, apart: false, ..c }); self.sel.push(n) }
    }
    /// Puts something from a drawer into the film, where the playhead is.
    fn add(&mut self, c: Clip) {
        let t = self.now();
        self.mark();
        let sort = c.media().and_then(|m| self.p.med(m)).map(|m| m.sort);
        let id = match (&c.what, sort) {
            (_, Some(Sort::Sound)) => { let w = self.p.free(true, t, t + c.len, 1); self.p.place(w, Clip { at: t, ..c }) }
            (What::Title(_) | What::Adjust, _) => { let w = self.p.free(false, t, t + c.len, 1); self.p.place(w, Clip { at: t, ..c }) }
            // films go to the end, one after the other
            _ => { let end = self.p.video[0].clips.last().map_or(0., |c| c.end()); self.p.place((false, 0), Clip { at: end, ..c }) }
        };
        self.sel = vec![id];
        if let Some(c) = self.p.clip(id) { let (a, e) = (c.at, c.end()); if t < a || t >= e { self.seek(a) } }
        self.fitted = false
    }
    fn join_all(&mut self, k: u8, secs: f32, every: bool) {
        let ids: Vec<u64> = if every { self.p.video[0].clips.iter().skip(1).map(|c| c.id).collect() } else {
            // the chosen clip, or the cut that is nearest
            let t = self.now();
            match self.sel.first().copied().filter(|i| self.p.find(*i).is_some_and(|f| !f.0.0)) { Some(i) => vec![i], None => self.p.video[0].clips.iter().skip(1).min_by(|a, b| (a.at - t).abs().total_cmp(&(b.at - t).abs())).map(|c| c.id).into_iter().collect() }
        };
        if ids.is_empty() { return self.say("A transition needs two clips next to each other") }
        self.mark();
        for i in ids { if let Some(c) = self.p.clip_mut(i) { c.join = if every || c.join.map(|j| j.0) != Some(k) { Some((k, secs.min(c.len as f32 * 0.8))) } else { None } } }
    }
    fn menu_of(&mut self, ui: &mut Ui, id: u64) {
        let Some((w, c)) = self.p.find(id) else { return };
        let m = |n: &str, w: &str| Item::new(n, todo("cut", w));
        let film = c.media().and_then(|m| self.p.med(m)).is_some_and(|m| m.sort == Sort::Film);
        let speeds = [0.25, 0.5, 1., 1.5, 2., 4., 8.].map(|v| m(&format!("{v}×"), &format!("speed:{v}")).on(c.speed == v)).to_vec();
        let joins = std::iter::once(m("None", "join:none")).chain(ct::JOINS.iter().enumerate().map(|(i, j)| m(j.0, &format!("join:{i}")).i(j.1))).collect();
        let l = vec![m("Cut Here", "split").i("scissors"), m("Copy", "copy").i("copy"), m("Paste", "paste").dis(self.clipboard.is_empty()), Item::sep(), Item::sub("Speed", speeds), m("Backwards", "back").on(c.back).dis(!film), m("Freeze Here", "freeze").dis(!film), m("Take Off the Sound", "detach").dis(!film || c.apart), Item::sub("Transition Before It", joins).dis(w.0), Item::sep(), m("Copy Its Color", "take-color"), m("Give It That Color", "give-color").dis(self.clipboard.is_empty()), m(if c.off { "Turn On" } else { "Turn Off" }, "off"), Item::sep(), m("Delete", "delete").i("trash-2"), m("Delete and Close the Gap", "delete-close")];
        here(ui, l)
    }
}
impl Tool for Cut {
    fn draw(&mut self, ui: &mut Ui, k: &Kit) { self.window(ui, k) }
    fn fresh(&mut self) -> bool { self.player.as_ref().is_some_and(|p| p.fresh() || p.playing()) || self.seen.fresh() || self.going.is_some() || self.mic.is_some() }
    fn title(&self) -> Option<String> { self.open.then(|| self.p.name.clone()) }
    fn bye(&mut self) { self.keep(); if let Some(g) = &self.going { g.st.stop.store(true, std::sync::atomic::Ordering::Relaxed) } }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        let num: f32 = v.parse().unwrap_or(0.);
        match k {
            "file" => self.bring(&[v.to_string()]),
            "files" => { let l: Vec<String> = v.split('|').map(String::from).collect(); self.bring(&l) }
            "folder" => { let mut l: Vec<String> = std::fs::read_dir(v).into_iter().flatten().flatten().map(|e| e.path().to_string_lossy().into_owned()).filter(|p| ct::sort(p).is_some()).collect(); l.sort(); self.bring(&l) }
            "new" => self.begin(Project::default(), None),
            "split" => self.split(),
            "copy" => self.clipboard = self.sel.iter().filter_map(|i| self.p.clip(*i).cloned()).collect(),
            "paste" => self.paste(),
            "speed" => { self.mark(); for i in self.sel.clone() { self.p.set_speed(i, num) } }
            "back" => self.all(|c| c.back = !c.back),
            "freeze" => { let t = self.now(); if let Some(i) = self.sel.first().copied() { self.mark(); if self.p.freeze(i, t, 2.).is_none() { self.past.pop(); self.say("Move the playhead over the clip first") } } }
            "detach" => { self.mark(); for i in self.sel.clone() { self.p.detach(i); } }
            "join" => if v == "none" { self.all(|c| c.join = None) } else { let n = num as u8; self.all(|c| c.join = Some((n, 0.8f32.min(c.len as f32 * 0.8)))) },
            "take-color" => self.clipboard = self.one().cloned().into_iter().collect(),
            "give-color" => if let Some(g) = self.clipboard.first().map(|c| c.color) { self.all(|c| c.color = g) },
            "off" => self.all(|c| c.off = !c.off),
            "blend" => self.all(|c| c.blend = num as u8 % 16),
            "delete" => self.delete(false),
            "delete-close" => self.delete(true),
            "size" => { let l = [(1920, 1080), (3840, 2160), (1080, 1920), (1080, 1080), (1080, 1350), (2560, 1080)]; if let Some(s) = l.get(num as usize) { self.mark(); self.p.size = *s } }
            "fps" => { self.mark(); self.p.fps = num.clamp(1., 240.) }
            "layout" => { self.prefs.layout = (num as usize).min(3); self.prefs.set = true; self.setup = None; self.touch(); self.remember(); }
            "loose" => { self.prefs.loose = !self.prefs.loose; self.touch(); self.remember(); }
            "setup" => self.setup = Some(self.prefs.layout),
            "shelf" => { self.keep(); self.open = false; self.player = None }
            "deliver" => self.deliver = true,
            "words" => { if let Some(d) = home().filter(|d| std::fs::create_dir_all(d).is_ok()) { let to = crate::views::finder::unique(&d, &self.p.name, "srt"); if std::fs::write(&to, out::words(&self.p)).is_ok() { self.say("The titles were saved as subtitles in Movies, Simple Cut") } } }
            "save" => { self.changed = true; self.keep() }
            "lane" => { self.mark(); self.p.add_lane(num > 0.); }
            "drop-media" => { let id = v.parse().unwrap_or(0); self.mark(); let l: Vec<u64> = self.p.ways().into_iter().filter_map(|w| self.p.lane(w)).flat_map(|l| &l.clips).filter(|c| c.media() == Some(id)).map(|c| c.id).collect(); self.p.remove(&l, false); self.p.media.retain(|m| m.id != id) }
            "ask" => { self.part = Some(6); self.ask = v.into(); self.answer() }
            "part" => self.part = if v.is_empty() { None } else { Some(num as usize) },
            "page" => self.page = (num as usize).min(4),
            "tab" => self.tab = num as usize,
            // for pictures of the window
            "pose" => { self.pose(); if v == "setup" { self.setup = Some(0) } else if v == "deliver" { self.deliver = true } else if v == "drop" { self.drip.still = Some(-1.) } }
            "at" => { let t = num as f64; if let Some(p) = &mut self.player { p.seek(t) } self.pic = None; self.still_picture(t) }
            "pick" => self.sel = self.p.ways().into_iter().filter_map(|w| self.p.lane(w)).flat_map(|l| &l.clips).nth(num as usize).map(|c| c.id).into_iter().collect(),
            _ => {}
        }
    }
    fn has_sheet(&self) -> bool { self.deliver && self.open && !(self.prefs.layout == 1 && self.page == 4) }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool { self.deliver_sheet(ui, k); self.deliver }
    fn pretend(&mut self) { if self.p.media.is_empty() && self.setup.is_none() { self.pose() } }
}

#[cfg(test)]
mod tests {
    use super::rig::Rig;
    use super::*;
    fn made() -> (Rig, Cut) {
        let mut g = Rig::new(1240., 800.);
        let mut c = Cut::new("");
        c.pose();
        for _ in 0..3 { g.frame(&mut c) }
        (g, c)
    }
    /// Where a clip lies in the window.
    fn at(c: &Cut, id: u64, u: f32) -> (f32, f32) {
        let tl = ((800. - 52.) * 0.345f32).clamp(176., 260.);
        let q = r(20., 800. - tl - 12. + 6., 1240. - 40., tl - 12.);
        let rows = c.rows(q, true);
        let (w, k) = c.p.find(id).unwrap();
        let l = rows.l.iter().find(|l| l.0 == w).unwrap();
        (c.x_of(&rows, k.at + k.len * u as f64), l.1 + l.2 / 2.)
    }
    #[test]
    fn the_timeline_does_what_the_pointer_says() {
        let (mut g, mut c) = made();
        let ids: Vec<u64> = c.p.video[0].clips.iter().map(|c| c.id).collect();
        let end = c.p.end();
        // a click chooses, S cuts at the line, Cmd Z takes it back
        let p = at(&c, ids[1], 0.6);
        g.click(&mut c, p);
        assert_eq!(c.sel, [ids[1]]);
        let t = c.now();
        assert!((t - 8.9).abs() < 0.1, "the line went there: {t}");
        g.typed(&mut c, "s");
        assert_eq!(c.p.video[0].clips.len(), 6);
        g.key(&mut c, Key::Cmd('z'));
        assert_eq!(c.p.video[0].clips.len(), 5);
        // the right edge is pulled in: everything after comes along
        let (a, b) = (at(&c, ids[0], 1.), at(&c, ids[0], 0.5));
        g.drag(&mut c, (a.0 - 3., a.1), b);
        let k = c.p.clip(ids[0]).unwrap();
        assert!((k.len - 2.5).abs() < 0.15, "{}", k.len);
        assert!((c.p.clip(ids[1]).unwrap().at - k.len).abs() < 1e-6 && c.past.len() == 1);
        g.key(&mut c, Key::Cmd('z'));
        assert_eq!(c.p.end(), end);
        // the last one goes to the front
        let (a, b) = (at(&c, ids[4], 0.5), at(&c, ids[0], 0.1));
        g.drag(&mut c, a, b);
        assert_eq!(c.p.video[0].clips[0].id, ids[4]);
        // Delete closes the gap
        c.sel = vec![ids[4]];
        g.key(&mut c, Key::Del);
        assert_eq!((c.p.video[0].clips.len(), c.p.video[0].clips[0].at), (4, 0.));
        // a file is dragged out of the drawer onto the sound track
        let n = c.p.audio.iter().map(|l| l.clips.len()).sum::<usize>();
        let to = at(&c, c.p.audio[0].clips[0].id, 0.5);
        g.drag(&mut c, (209., 361.), (900., to.1));
        assert_eq!(c.p.audio.iter().map(|l| l.clips.len()).sum::<usize>(), n + 1);
        // and what is said is done
        c.sel.clear();
        c.ask = "make it warmer and black and white".into();
        c.answer();
        assert!(c.p.video[0].clips.iter().all(|c| c.color.look == 4));
        c.ask = "title saying \"Hello there\"".into();
        c.answer();
        assert!(c.p.video.iter().flat_map(|l| &l.clips).any(|c| matches!(&c.what, What::Title(t) if t.text == "Hello there")));
        c.cut_pauses(ids[1], &[(4., 6.)]);
        assert!(c.p.clip(ids[1]).unwrap().len < 2.)
    }
    #[test]
    fn every_page_of_every_layout_draws() {
        let (mut g, mut c) = made();
        for l in 0..4 { for p in 0..7 { for s in [0usize, 1, 4, 7, 8] { let t = (s + p) % 4; {
            c.prefs.layout = l; c.part = Some(p); c.page = p % 5; c.tab = t;
            c.sel = c.p.ways().into_iter().filter_map(|w| c.p.lane(w)).flat_map(|l| &l.clips).nth(s).map(|c| c.id).into_iter().collect();
            g.frame(&mut c)
        } } } }
        c.setup = Some(2);
        g.frame(&mut c);
        c.setup = None;
        c.open = false;
        g.frame(&mut c)
    }
}
