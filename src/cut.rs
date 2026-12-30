//! Simple Cut Professional: what a film project is, and everything that can be done to its timeline. Nothing here
//! draws a window or reads a file; the original films are never changed.
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[path = "cut/look.rs"]
pub mod look;
#[path = "cut/show.rs"]
pub mod show;
#[path = "cut/tone.rs"]
pub mod tone;
#[path = "cut/eyes.rs"]
pub mod eyes;
#[path = "cut/out.rs"]
pub mod out;
#[path = "cut/play.rs"]
pub mod play;
#[path = "cut/files.rs"]
pub mod files;

pub const ENDING: &str = "simplecut";
pub const RATE: u32 = 48_000;
pub const FILMS: &[&str] = &["mp4", "m4v", "mov", "mkv", "avi", "wmv", "webm", "mts", "m2ts", "3gp", "mpg", "mpeg"];
pub const PHOTOS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "webp", "gif", "bmp", "tif", "tiff"];
pub const SOUNDS: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "wma", "ogg", "opus"];

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Film,
    Photo,
    Sound,
}
pub fn sort(path: &str) -> Option<Sort> {
    let x = path.rsplit_once('.')?.1.to_lowercase();
    let x = x.as_str();
    if FILMS.contains(&x) { Some(Sort::Film) } else if PHOTOS.contains(&x) { Some(Sort::Photo) } else if SOUNDS.contains(&x) { Some(Sort::Sound) } else { None }
}
/// A file the project uses. It stays where it is.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Media {
    pub id: u64,
    pub path: String,
    pub name: String,
    pub sort: Sort,
    pub secs: f64,
    pub size: (u32, u32),
    pub fps: f32,
    pub sound: bool,
    /// Marked as a favorite, or put away
    pub heart: bool,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum What {
    Media(u64),
    Title(Title),
    /// A plain color, or from one to the other
    Color([u8; 3], [u8; 3]),
    /// Changes everything under it
    Adjust,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Title {
    pub text: String,
    pub size: f32,
    pub weight: u16,
    pub color: [u8; 3],
    /// Behind the words: 0 nothing, 1 a shadow, 2 a box, 3 a pill, 4 liquid glass
    pub back: u8,
    pub fill: [u8; 3],
    /// How it comes and goes
    pub moves: u8,
    pub align: u8,
}
impl Default for Title { fn default() -> Title { Title { text: "Title".into(), size: 84., weight: 700, color: [255; 3], back: 1, fill: [20, 20, 24], moves: 1, align: 1 } } }
pub const MOVES: [&str; 8] = ["Still", "Fade", "Rise", "Pop", "Typewriter", "Word by Word", "Slide", "Swell"];
pub const BACKS: [&str; 5] = ["Nothing", "Shadow", "Box", "Pill", "Liquid Glass"];
/// Color, from 0 as it was filmed.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Grade {
    pub light: f32,
    pub contrast: f32,
    pub bright: f32,
    pub dark: f32,
    pub warm: f32,
    pub tint: f32,
    pub rich: f32,
    pub alive: f32,
    /// Shadows, middle and lights: where each leans to on the wheel, and how bright
    pub wheels: [[f32; 3]; 3],
    /// One of the ready-made looks, and how much of it
    pub look: u8,
    pub much: f32,
}
impl Default for Grade { fn default() -> Grade { Grade { light: 0., contrast: 0., bright: 0., dark: 0., warm: 0., tint: 0., rich: 0., alive: 0., wheels: [[0.; 3]; 3], look: 0, much: 1. } } }
/// An effect and how strong: which one is told by its place in `FX`.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Fx {
    pub kind: u8,
    pub on: bool,
    pub v: [f32; 3],
}
/// Name, its symbol, what its sliders are called, and where they start
pub const FX: [(&str, &str, [&str; 3], [f32; 3]); 12] = [
    ("Blur", "droplet", ["Amount", "", ""], [0.3, 0., 0.]),
    ("Sharpen", "gem", ["Amount", "", ""], [0.4, 0., 0.]),
    ("Vignette", "circle-dot", ["Amount", "Size", ""], [0.5, 0.5, 0.]),
    ("Film Grain", "sparkles", ["Amount", "", ""], [0.35, 0., 0.]),
    ("Glow", "sun", ["Amount", "From", ""], [0.5, 0.6, 0.]),
    ("Green Screen", "scissors", ["Tolerance", "Softness", "Hue"], [0.32, 0.18, 0.33]),
    ("Pixels", "grid-3x3", ["Size", "", ""], [0.3, 0., 0.]),
    ("Mirror", "flip", ["Place", "", ""], [0.5, 0., 0.]),
    ("Shake", "activity", ["Amount", "Speed", ""], [0.3, 0.5, 0.]),
    ("Color Split", "contrast", ["Amount", "", ""], [0.3, 0., 0.]),
    ("Old Tape", "film", ["Amount", "", ""], [0.5, 0., 0.]),
    ("Liquid Glass", "droplets", ["Refraction", "Width", "Place"], [0.7, 0.35, 0.5]),
];
pub const JOINS: [(&str, &str); 12] = [("Dissolve", "layers"), ("Through Black", "moon"), ("Through White", "sun"), ("Push", "arrow-left"), ("Slide Over", "panel-left"), ("Wipe", "columns-2"), ("Circle", "circle"), ("Zoom", "zoom-in"), ("Blur", "droplet"), ("Turn", "rotate-cw"), ("Blinds", "list"), ("Liquid", "droplets")];
/// What can move over time, with its name.
pub const PROPS: [&str; 6] = ["Left and right", "Up and down", "Size", "Turn", "Opacity", "Volume"];
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Key {
    pub prop: u8,
    /// Seconds from where the clip starts
    pub t: f64,
    pub v: f32,
    /// 0 straight on, 1 soft at both ends
    pub ease: u8,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Clip {
    pub id: u64,
    pub name: String,
    pub what: What,
    /// Where it is in the film, and how long, in seconds
    pub at: f64,
    pub len: f64,
    /// Where in its file it begins
    pub from: f64,
    pub speed: f32,
    pub back: bool,
    /// One picture that stands still
    pub hold: bool,
    pub off: bool,
    // sound
    pub vol: f32,
    pub mute: bool,
    pub pan: f32,
    pub tone: [f32; 3],
    /// Keeps its pitch when it runs faster or slower
    pub pitch: bool,
    /// Steps back while somebody speaks
    pub duck: bool,
    pub fade: (f32, f32),
    // picture
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub turn: f32,
    pub op: f32,
    pub blend: u8,
    /// 0 all of it is seen, 1 it fills the frame
    pub fill: bool,
    pub crop: [f32; 4],
    pub flip: (bool, bool),
    pub round: f32,
    pub color: Grade,
    pub fx: Vec<Fx>,
    pub keys: Vec<Key>,
    /// How the one before goes over into this one
    pub join: Option<(u8, f32)>,
    /// Its sound was taken off and is a clip of its own
    pub apart: bool,
}
impl Default for Clip {
    fn default() -> Clip {
        Clip { id: 0, name: String::new(), what: What::Adjust, at: 0., len: 3., from: 0., speed: 1., back: false, hold: false, off: false, vol: 0., mute: false, pan: 0., tone: [0.; 3], pitch: true, duck: false, fade: (0., 0.), x: 0., y: 0., scale: 1., turn: 0., op: 1., blend: 0, fill: false, crop: [0.; 4], flip: (false, false), round: 0., color: Grade::default(), fx: vec![], keys: vec![], join: None, apart: false }
    }
}
impl Clip {
    pub fn end(&self) -> f64 { self.at + self.len }
    pub fn media(&self) -> Option<u64> { if let What::Media(m) = self.what { Some(m) } else { None } }
    /// Where in its file it is, so many seconds after its start.
    pub fn inside(&self, t: f64) -> f64 { if self.hold { self.from } else if self.back { self.from + (self.len - t) * self.speed as f64 } else { self.from + t * self.speed as f64 } }
    pub fn base(&self, prop: u8) -> f32 { match prop { 0 => self.x, 1 => self.y, 2 => self.scale, 3 => self.turn, 4 => self.op, _ => self.vol } }
    pub fn base_mut(&mut self, prop: u8) -> &mut f32 { match prop { 0 => &mut self.x, 1 => &mut self.y, 2 => &mut self.scale, 3 => &mut self.turn, 4 => &mut self.op, _ => &mut self.vol } }
    pub fn moves(&self, prop: u8) -> bool { self.keys.iter().any(|k| k.prop == prop) }
    /// What a value is, so many seconds after the clip's start.
    pub fn val(&self, prop: u8, t: f64) -> f32 {
        let (mut a, mut b): (Option<&Key>, Option<&Key>) = (None, None);
        for k in self.keys.iter().filter(|k| k.prop == prop) {
            if k.t <= t + 1e-6 { if a.is_none_or(|x| x.t <= k.t) { a = Some(k) } } else if b.is_none_or(|x| x.t > k.t) { b = Some(k) }
        }
        match (a, b) {
            (Some(a), Some(b)) => { let u = ((t - a.t) / (b.t - a.t)).clamp(0., 1.) as f32; let u = if a.ease == 1 { u * u * (3. - 2. * u) } else { u }; a.v + (b.v - a.v) * u }
            (Some(k), None) | (None, Some(k)) => k.v,
            _ => self.base(prop),
        }
    }
    /// Changes a value: where it moves, a key is set at this moment, otherwise it is changed for the whole clip.
    pub fn put(&mut self, prop: u8, t: f64, v: f32) { if self.moves(prop) { self.key(prop, t, v) } else { *self.base_mut(prop) = v } }
    pub fn key(&mut self, prop: u8, t: f64, v: f32) {
        let t = t.clamp(0., self.len);
        match self.keys.iter_mut().find(|k| k.prop == prop && (k.t - t).abs() < 0.02) { Some(k) => k.v = v, None => self.keys.push(Key { prop, t, v, ease: 1 }) }
        self.keys.sort_by(|a, b| a.t.total_cmp(&b.t))
    }
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lane {
    pub name: String,
    pub clips: Vec<Clip>,
    pub off: bool,
    pub solo: bool,
    pub lock: bool,
    pub vol: f32,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub at: f64,
    pub name: String,
    pub hue: u8,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub name: String,
    pub size: (u32, u32),
    pub fps: f32,
    /// The storyline first, then what lies over it
    pub video: Vec<Lane>,
    pub audio: Vec<Lane>,
    pub media: Vec<Media>,
    pub marks: Vec<Mark>,
    pub next: u64,
    /// The storyline has no gaps: what comes after moves up
    pub magnet: bool,
    /// Loudest it gets
    pub vol: f32,
}
impl Default for Project {
    fn default() -> Project {
        let l = |n: &str| Lane { name: n.into(), ..Default::default() };
        Project { name: "Untitled".into(), size: (1920, 1080), fps: 30., video: vec![l("Story"), l("Over")], audio: vec![l("Voice"), l("Music")], media: vec![], marks: vec![], next: 1, magnet: true, vol: 0. }
    }
}
/// Which lane: whether it is a sound lane, and the how manieth.
pub type Way = (bool, usize);

impl Project {
    pub fn id(&mut self) -> u64 { self.next += 1; self.next }
    /// On the grid of its pictures.
    pub fn snap(&self, t: f64) -> f64 { let f = self.fps.max(1.) as f64; ((t * f).round() / f).max(0.) }
    pub fn frame(&self) -> f64 { 1. / self.fps.max(1.) as f64 }
    pub fn end(&self) -> f64 { self.video.iter().chain(&self.audio).flat_map(|l| &l.clips).map(|c| c.end()).fold(0., f64::max) }
    pub fn lane(&self, w: Way) -> Option<&Lane> { if w.0 { self.audio.get(w.1) } else { self.video.get(w.1) } }
    pub fn lane_mut(&mut self, w: Way) -> Option<&mut Lane> { if w.0 { self.audio.get_mut(w.1) } else { self.video.get_mut(w.1) } }
    pub fn ways(&self) -> Vec<Way> { (0..self.video.len()).map(|i| (false, i)).chain((0..self.audio.len()).map(|i| (true, i))).collect() }
    pub fn find(&self, id: u64) -> Option<(Way, &Clip)> { self.ways().into_iter().find_map(|w| self.lane(w)?.clips.iter().find(|c| c.id == id).map(|c| (w, c))) }
    pub fn clip(&self, id: u64) -> Option<&Clip> { self.find(id).map(|f| f.1) }
    pub fn clip_mut(&mut self, id: u64) -> Option<&mut Clip> { self.video.iter_mut().chain(&mut self.audio).flat_map(|l| &mut l.clips).find(|c| c.id == id) }
    pub fn med(&self, id: u64) -> Option<&Media> { self.media.iter().find(|m| m.id == id) }
    /// How much of its file a clip can still show, before where it begins and in all; nothing for what has no end.
    pub fn room(&self, c: &Clip) -> Option<f64> { if c.hold { return None } c.media().and_then(|m| self.med(m)).filter(|m| m.sort != Sort::Photo && m.secs > 0.).map(|m| m.secs) }
    fn tidy(&mut self) {
        for l in self.video.iter_mut().chain(&mut self.audio) { l.clips.retain(|c| c.len > 1e-4); l.clips.sort_by(|a, b| a.at.total_cmp(&b.at)) }
        // the first clip has nothing to come from
        if self.magnet { let mut t = 0.; if let Some(l) = self.video.first_mut() { for c in &mut l.clips { c.at = t; t += c.len } } }
    }
    /// Moves everything from `t` on by `d`; the storyline sees to itself.
    fn ripple(&mut self, t: f64, d: f64, but: &[u64], all: bool) {
        let magnet = self.magnet;
        for (i, l) in self.video.iter_mut().chain(&mut self.audio).enumerate() {
            if l.lock || (i == 0 && magnet && !all) { continue }
            for c in l.clips.iter_mut().filter(|c| c.at >= t - 1e-6 && !but.contains(&c.id)) { c.at = (c.at + d).max(0.) }
        }
        for m in self.marks.iter_mut().filter(|m| m.at >= t - 1e-6) { m.at = (m.at + d).max(0.) }
    }
    /// Makes room on a lane by cutting away what is there.
    fn carve(&mut self, w: Way, a: f64, b: f64, but: u64) {
        let ids: Vec<u64> = self.lane(w).map(|l| l.clips.iter().filter(|c| c.id != but && c.at < b - 1e-6 && c.end() > a + 1e-6).map(|c| c.id).collect()).unwrap_or_default();
        for id in ids {
            let c = self.clip(id).unwrap().clone();
            if c.at < a - 1e-6 && c.end() > b + 1e-6 { if let Some(n) = self.split_raw(id, b) { let _ = n; } self.set_end(id, a) }
            else if c.at < a - 1e-6 { self.set_end(id, a) }
            else if c.end() > b + 1e-6 { self.set_start(id, b) }
            else if let Some(l) = self.lane_mut(w) { l.clips.retain(|x| x.id != id) }
        }
    }
    fn set_end(&mut self, id: u64, t: f64) { if let Some(c) = self.clip_mut(id) { let n = (t - c.at).max(0.); if c.back && !c.hold { c.from += (c.len - n) * c.speed as f64 } c.len = n; c.keys.retain(|k| k.t <= n + 1e-6 ) } }
    fn set_start(&mut self, id: u64, t: f64) {
        if let Some(c) = self.clip_mut(id) {
            let d = t - c.at;
            if !c.back && !c.hold { c.from = (c.from + d * c.speed as f64).max(0.) }
            c.at = t;
            c.len -= d;
            for k in &mut c.keys { k.t -= d }
            if d > 0. { settle_keys(c) }
        }
    }
    /// Puts a clip on a lane: over what is there, or, on a storyline without gaps, between.
    pub fn place(&mut self, w: Way, mut c: Clip) -> u64 {
        if c.id == 0 { c.id = self.id() }
        let id = c.id;
        while self.lane(w).is_none() { self.add_lane(w.0); }
        c.at = self.snap(c.at);
        c.len = self.snap(c.len).max(self.frame());
        if self.magnet && w == (false, 0) {
            let l = &mut self.video[0].clips;
            let i = l.iter().position(|x| c.at < x.at + x.len / 2.).unwrap_or(l.len());
            let at = l.get(i).map_or_else(|| l.last().map_or(0., |x| x.end()), |x| x.at);
            let more = i < l.len();
            c.at = at;
            let len = c.len;
            l.insert(i, c);
            if more { self.ripple(at, len, &[], false) }
        } else {
            self.carve(w, c.at, c.end(), id);
            self.lane_mut(w).unwrap().clips.push(c)
        }
        self.tidy();
        id
    }
    /// Puts a clip in at `t` and moves everything after it.
    pub fn insert(&mut self, w: Way, mut c: Clip) -> u64 {
        let t = self.snap(c.at);
        for x in self.ways().into_iter().filter(|x| self.lane(*x).is_some_and(|l| !l.lock)).filter_map(|x| self.lane(x).and_then(|l| l.clips.iter().find(|c| c.at < t - 1e-6 && c.end() > t + 1e-6).map(|c| c.id))).collect::<Vec<_>>() { self.split_raw(x, t); }
        c.len = self.snap(c.len).max(self.frame());
        if c.id == 0 { c.id = self.id() }
        let id = c.id;
        c.at = t;
        self.ripple(t, c.len, &[], true);
        while self.lane(w).is_none() { self.add_lane(w.0); }
        self.lane_mut(w).unwrap().clips.push(c);
        self.tidy();
        id
    }
    pub fn add_lane(&mut self, sound: bool) -> Way {
        let l = if sound { &mut self.audio } else { &mut self.video };
        l.push(Lane { name: format!("{} {}", if sound { "Sound" } else { "Over" }, l.len()), ..Default::default() });
        (sound, l.len() - 1)
    }
    /// The lowest lane where nothing is in the way.
    pub fn free(&self, sound: bool, a: f64, b: f64, from: usize) -> Way {
        let l = if sound { &self.audio } else { &self.video };
        (from..l.len()).find(|i| !l[*i].lock && l[*i].clips.iter().all(|c| c.end() <= a + 1e-6 || c.at >= b - 1e-6)).map_or((sound, l.len()), |i| (sound, i))
    }
    fn split_raw(&mut self, id: u64, t: f64) -> Option<u64> {
        let (w, c) = self.find(id)?;
        let mut c = c.clone();
        if t <= c.at + 1e-6 || t >= c.end() - 1e-6 { return None }
        let d = t - c.at;
        let all = c.clone();
        let n = self.id();
        // what moves goes on from where it was
        for p in 0..PROPS.len() as u8 { if all.moves(p) { c.key(p, d, all.val(p, d)) } }
        let mut b = c.clone();
        b.id = n;
        (b.at, b.len, b.join, b.fade.0) = (t, all.len - d, None, 0.);
        if !b.back && !b.hold { b.from += d * b.speed as f64 }
        for k in &mut b.keys { k.t -= d }
        b.keys.retain(|k| k.t >= -1e-6);
        c.keys.retain(|k| k.t <= d + 1e-6);
        if c.back && !c.hold { c.from += (all.len - d) * c.speed as f64 }
        (c.len, c.fade.1) = (d, 0.);
        let l = self.lane_mut(w)?;
        *l.clips.iter_mut().find(|x| x.id == id)? = c;
        l.clips.push(b);
        Some(n)
    }
    /// Cuts a clip in two. Gives back the second part.
    pub fn split(&mut self, id: u64, t: f64) -> Option<u64> { let t = self.snap(t); let n = self.split_raw(id, t); self.tidy(); n }
    /// Cuts everything that is there at `t`.
    pub fn split_all(&mut self, t: f64) -> usize {
        let t = self.snap(t);
        let l: Vec<u64> = self.ways().into_iter().filter_map(|w| self.lane(w)).filter(|l| !l.lock).flat_map(|l| &l.clips).filter(|c| c.at < t && c.end() > t).map(|c| c.id).collect();
        l.into_iter().filter(|i| self.split(*i, t).is_some()).count()
    }
    /// Takes clips out. With `close`, what comes after moves up.
    pub fn remove(&mut self, ids: &[u64], close: bool) {
        let mut l: Vec<(Way, f64, f64, u64)> = ids.iter().filter_map(|i| self.find(*i).map(|(w, c)| (w, c.at, c.len, c.id))).filter(|x| !self.lane(x.0).is_some_and(|l| l.lock)).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (w, at, len, id) in l {
            let story = w == (false, 0);
            if let Some(l) = self.lane_mut(w) { l.clips.retain(|c| c.id != id) }
            if story && self.magnet || close {
                // on a lane beside the story only that lane moves up
                if story { self.ripple(at + len, -len, &[], false) } else if let Some(l) = self.lane_mut(w) { for c in l.clips.iter_mut().filter(|c| c.at >= at + len - 1e-6) { c.at -= len } }
            }
            self.tidy()
        }
    }
    /// Moves an edge to `t`. The left one changes where the clip begins in its file.
    pub fn trim(&mut self, id: u64, left: bool, t: f64) {
        let Some((w, c)) = self.find(id) else { return };
        let (c, f, room) = (c.clone(), self.frame(), self.room(c));
        let sp = c.speed.max(0.01) as f64;
        let story = self.magnet && w == (false, 0);
        let (before, after) = match room { Some(r) if c.back => ((r - c.from) / sp - c.len, c.from / sp), Some(r) => (c.from / sp, (r - c.from) / sp - c.len), None => (f64::MAX, f64::MAX) };
        let g = self.fps.max(1.) as f64;
        // on a storyline the beginning can go further back than the film's
        let t = (t * g).round() / g;
        let l = &self.lane(w).unwrap().clips;
        if left {
            // a neighbor stands in the way, except on a storyline, where everything gives way
            let stop = if story { f64::MIN } else { l.iter().filter(|x| x.end() <= c.at + 1e-6).map(|x| x.end()).fold(0., f64::max) };
            let t = t.max(c.at - before).max(stop).min(c.end() - f).max(if story { f64::MIN } else { 0. });
            self.set_start(id, t);
            if story { let d = c.at - t; if d != 0. { if let Some(x) = self.clip_mut(id) { x.at = c.at } self.ripple(c.end(), d, &[], false) } }
        } else {
            let stop = if story { f64::MAX } else { l.iter().filter(|x| x.at >= c.end() - 1e-6).map(|x| x.at).fold(f64::MAX, f64::min) };
            let t = t.min(c.end() + after).min(stop).max(c.at + f);
            let d = t - c.end();
            self.set_end(id, t);
            if story { self.ripple(c.end(), d, &[], false) }
        }
        self.tidy()
    }
    /// Shows another part of the file, in the same place and as long.
    pub fn slip(&mut self, id: u64, d: f64) {
        let Some(c) = self.clip(id) else { return };
        let Some(r) = self.room(c) else { return };
        let most = (r - c.len * c.speed as f64).max(0.);
        let v = (c.from + d).clamp(0., most);
        self.clip_mut(id).unwrap().from = v
    }
    /// Takes clips along: `d` seconds, and the first of them to lane `to`.
    pub fn shift(&mut self, ids: &[u64], d: f64, to: Option<Way>) {
        let l: Vec<(Way, Clip)> = ids.iter().filter_map(|i| self.find(*i).map(|(w, c)| (w, c.clone()))).collect();
        let Some(first) = l.first().cloned() else { return };
        let to = to.filter(|t| t.0 == first.0.0 && self.lane(*t).is_none_or(|l| !l.lock)).unwrap_or(first.0);
        let least = l.iter().map(|x| x.1.at).fold(f64::MAX, f64::min);
        let d = self.snap(least + d) - least;
        let up = to.1 as i64 - first.0.1 as i64;
        // whole storyline clips take along what lies over them
        if self.magnet && l.len() == 1 && first.0 == (false, 0) && to == (false, 0) { return self.reorder(first.1.id, first.1.at + d) }
        for (w, c) in &l { if let Some(x) = self.lane_mut(*w) { x.clips.retain(|k| k.id != c.id) } if self.magnet && *w == (false, 0) { self.ripple(c.end(), -c.len, ids, false); self.tidy() } }
        for (w, mut c) in l {
            c.at = (c.at + d).max(0.);
            let i = if w.0 == to.0 { (w.1 as i64 + up).max(0) as usize } else { w.1 };
            self.place((w.0, i), c);
        }
    }
    fn reorder(&mut self, id: u64, at: f64) {
        let Some(i) = self.video[0].clips.iter().position(|c| c.id == id) else { return };
        let c = self.video[0].clips.remove(i);
        // what lies over it, and begins with it
        let with: Vec<(u64, f64)> = self.ways().into_iter().skip(1).filter_map(|w| self.lane(w)).filter(|l| !l.lock).flat_map(|l| &l.clips).filter(|x| x.at >= c.at - 1e-6 && x.at < c.end() - 1e-6).map(|x| (x.id, x.at - c.at)).collect();
        let but: Vec<u64> = with.iter().map(|w| w.0).collect();
        self.ripple(c.end(), -c.len, &but, false);
        self.tidy();
        // of all the places between the others, the nearest one
        let places: Vec<f64> = self.video[0].clips.iter().map(|x| x.at).chain([self.video[0].clips.last().map_or(0., |x| x.end())]).collect();
        let j = (0..places.len()).min_by(|a, b| (places[*a] - at).abs().total_cmp(&(places[*b] - at).abs())).unwrap_or(0);
        let to = places[j];
        self.ripple(to, c.len, &but, false);
        self.video[0].clips.insert(j, Clip { at: to, ..c });
        for (id, d) in with { if let Some(x) = self.clip_mut(id) { x.at = to + d } }
        let mut t = 0.;
        for c in &mut self.video[0].clips { c.at = t; t += c.len }
        for l in self.video.iter_mut().skip(1).chain(&mut self.audio) { l.clips.sort_by(|a, b| a.at.total_cmp(&b.at)) }
    }
    pub fn set_speed(&mut self, id: u64, v: f32) {
        let v = v.clamp(0.05, 20.);
        let Some((w, c)) = self.find(id) else { return };
        let (end, old, len) = (c.end(), c.len, c.len * (c.speed / v) as f64);
        let len = self.snap(len).max(self.frame());
        let story = self.magnet && w == (false, 0);
        // a neighbor isn't run over
        let stop = if story { f64::MAX } else { self.lane(w).unwrap().clips.iter().filter(|x| x.at >= end - 1e-6).map(|x| x.at).fold(f64::MAX, f64::min) };
        let c = self.clip_mut(id).unwrap();
        let k = (len / old) as f64;
        for q in &mut c.keys { q.t *= k }
        (c.speed, c.len) = (v, len.min(stop - c.at));
        let d = c.end() - end;
        if story { self.ripple(end, d, &[], false) }
        self.tidy()
    }
    /// Makes the sound of a film a clip of its own.
    pub fn detach(&mut self, id: u64) -> Option<u64> {
        let (_, c) = self.find(id)?;
        let m = self.med(c.media()?)?;
        if !m.sound || m.sort != Sort::Film || c.apart || c.hold { return None }
        let s = Clip { id: 0, x: 0., y: 0., color: Grade::default(), fx: vec![], keys: c.keys.iter().filter(|k| k.prop == 5).copied().collect(), join: None, ..c.clone() };
        let w = self.free(true, s.at, s.end(), 0);
        let n = self.place(w, s);
        self.clip_mut(id)?.apart = true;
        Some(n)
    }
    /// Stops the film for `secs` at `t`.
    pub fn freeze(&mut self, id: u64, t: f64, secs: f64) -> Option<u64> {
        let t = self.snap(t);
        let (w, c) = self.find(id)?;
        let c = c.clone();
        if t < c.at || t >= c.end() { return None }
        let h = Clip { id: 0, hold: true, from: c.inside(t - c.at), at: t, len: secs, join: None, fade: (0., 0.), keys: (0..5).filter(|p| c.moves(*p)).map(|p| Key { prop: p, t: 0., v: c.val(p, t - c.at), ease: 0 }).collect(), back: false, speed: 1., ..c };
        Some(self.insert(w, h))
    }
    /// Which moments an edge is drawn to.
    pub fn edges(&self, but: &[u64]) -> Vec<f64> {
        let mut v: Vec<f64> = self.ways().into_iter().filter_map(|w| self.lane(w)).flat_map(|l| &l.clips).filter(|c| !but.contains(&c.id)).flat_map(|c| [c.at, c.end()]).chain(self.marks.iter().map(|m| m.at)).collect();
        v.push(0.);
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    }
    /// A clip of a file, in full.
    pub fn clip_of(&self, m: &Media, at: f64) -> Clip { Clip { name: m.name.clone(), what: What::Media(m.id), at, len: if m.sort == Sort::Photo { 4. } else { m.secs.max(0.1) }, fill: false, ..Default::default() } }
    /// Where a file goes when it is simply added: films and photos to the end of the story, sound below.
    pub fn append(&mut self, id: u64, at: f64) -> Option<u64> {
        let m = self.med(id)?.clone();
        let c = self.clip_of(&m, at);
        if m.sort == Sort::Sound { let w = self.free(true, c.at, c.end(), 1); return Some(self.place(w, c)) }
        let end = self.video[0].clips.last().map_or(0., |c| c.end());
        Some(self.place((false, 0), Clip { at: end, ..c }))
    }
    /// The first film decides what the project is like.
    pub fn suit(&mut self, m: &Media) {
        if m.sort != Sort::Film || m.size.0 == 0 || self.video.iter().any(|l| !l.clips.is_empty()) { return }
        let k = (3840. / m.size.0.max(m.size.1) as f32).min(1.);
        self.size = (((m.size.0 as f32 * k) as u32).max(2) & !1, ((m.size.1 as f32 * k) as u32).max(2) & !1);
        if m.fps > 5. { self.fps = [23.976, 24., 25., 29.97, 30., 50., 59.94, 60., 120.].into_iter().min_by(|a: &f32, b| (a - m.fps).abs().total_cmp(&(b - m.fps).abs())).unwrap() }
    }
    /// Hours, minutes, seconds and pictures.
    pub fn code(&self, t: f64) -> String {
        let f = self.fps.round().max(1.) as u64;
        let n = (t * self.fps as f64 + 0.001).floor().max(0.) as u64;
        let (s, k) = (n / f, n % f);
        format!("{:02}:{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, k)
    }
    pub fn save(&self) -> Vec<u8> { serde_json::to_vec(self).unwrap_or_default() }
    pub fn open(b: &[u8]) -> Result<Project, String> {
        let mut p: Project = serde_json::from_slice(b).map_err(|_| "This isn't a project of Simple Cut".to_string())?;
        if p.video.is_empty() { p.video.push(Lane::default()) }
        if p.audio.is_empty() { p.audio.push(Lane::default()) }
        p.size = (p.size.0.clamp(16, 8192), p.size.1.clamp(16, 8192));
        if !(1. ..=240.).contains(&p.fps) { p.fps = 30. }
        let all = p.video.iter().chain(&p.audio).flat_map(|l| &l.clips).map(|c| c.id).chain(p.media.iter().map(|m| m.id)).max().unwrap_or(0);
        p.next = p.next.max(all);
        for c in p.video.iter_mut().chain(&mut p.audio).flat_map(|l| &mut l.clips) { if !c.at.is_finite() || !c.len.is_finite() || !c.speed.is_finite() || c.speed <= 0. { *c = Clip { id: c.id, ..Default::default() } } }
        p.tidy();
        Ok(p)
    }
}
/// Keys from before the clip's start become one at its start.
fn settle_keys(c: &mut Clip) {
    for p in 0..PROPS.len() as u8 { if c.keys.iter().any(|k| k.prop == p && k.t < 0.) { let v = c.val(p, 0.); c.keys.retain(|k| k.prop != p || k.t > 0.); c.key(p, 0., v) } }
}
/// Where pictures and sound of the files come from.
pub trait Source: Send {
    /// How long it is, how large, how fast, and whether it has sound
    fn about(&mut self, path: &str) -> Option<Media>;
    /// The picture at `t`, about `h` pixels high or smaller
    fn picture(&mut self, m: &Media, t: f64, h: u32) -> Option<Arc<crate::gfx::Pixmap>>;
    /// One second of sound: `RATE` pairs, fewer at the end
    fn second(&mut self, m: &Media, n: u32) -> Option<Arc<Vec<[f32; 2]>>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn film(p: &mut Project, secs: f64) -> u64 { let id = p.id(); p.media.push(Media { id, name: format!("m{id}"), secs, sound: true, size: (1920, 1080), fps: 30., ..Default::default() }); id }
    fn story(p: &Project) -> Vec<(f64, f64)> { p.video[0].clips.iter().map(|c| (c.at, c.len)).collect() }
    #[test]
    fn the_story_has_no_gaps() {
        let mut p = Project::default();
        let (a, b) = (film(&mut p, 10.), film(&mut p, 4.));
        let x = p.append(a, 0.).unwrap();
        let y = p.append(b, 0.).unwrap();
        assert_eq!(story(&p), [(0., 10.), (10., 4.)]);
        // a title over the second one goes along with everything that happens before it
        let t = p.place((false, 1), Clip { what: What::Title(Title::default()), at: 11., len: 2., ..Default::default() });
        let z = p.split(x, 4.).unwrap();
        assert_eq!(p.clip(z).unwrap().from, 4.);
        p.remove(&[x], false);
        assert_eq!((story(&p), p.clip(t).unwrap().at), (vec![(0., 6.), (6., 4.)], 7.));
        p.trim(z, true, 1.);
        assert_eq!((p.clip(z).unwrap().from, story(&p), p.clip(t).unwrap().at), (5., vec![(0., 5.), (5., 4.)], 6.));
        // it can't grow beyond its file
        p.trim(y, false, 100.);
        assert_eq!(p.clip(y).unwrap().len, 4.);
        p.trim(z, true, -50.);
        assert_eq!((p.clip(z).unwrap().from, p.clip(z).unwrap().len), (0., 10.));
        // the second goes to the front, with its title
        p.shift(&[y], -12., None);
        assert_eq!((p.video[0].clips[0].id, p.clip(t).unwrap().at), (y, 1.));
        p.set_speed(y, 2.);
        assert_eq!(story(&p), [(0., 2.), (2., 10.)]);
        let f = p.freeze(z, 5., 2.).unwrap();
        assert_eq!((story(&p), p.clip(f).unwrap().from), (vec![(0., 2.), (2., 3.), (5., 2.), (7., 7.)], 3.));
        assert_eq!(Project::open(&p.save()).unwrap(), p)
    }
    #[test]
    fn free_lanes_give_way() {
        let mut p = Project { magnet: false, ..Default::default() };
        let a = film(&mut p, 20.);
        let m = p.med(a).unwrap().clone();
        let x = p.place((false, 0), p.clip_of(&m, 0.));
        let y = p.place((false, 0), Clip { at: 5., len: 3., ..p.clip_of(&m, 0.) });
        assert_eq!(story(&p), [(0., 5.), (5., 3.), (8., 12.)]);
        assert_eq!(p.video[0].clips[2].from, 8.);
        p.remove(&[y], false);
        assert_eq!(story(&p), [(0., 5.), (8., 12.)]);
        p.trim(x, false, 30.);
        assert_eq!(story(&p)[0].1, 8., "a neighbor stands in the way");
        let s = p.detach(x).unwrap();
        assert!(p.find(s).unwrap().0.0 && p.clip(x).unwrap().apart && p.detach(x).is_none());
        // backwards, cut in two: the first half shows the later part of the file
        let mut c = p.clip_of(&m, 100.);
        (c.back, c.len) = (true, 10.);
        let k = p.place((false, 1), c);
        assert_eq!(p.clip(k).unwrap().inside(0.), 10.);
        let l = p.split(k, 104.).unwrap();
        assert_eq!((p.clip(k).unwrap().inside(0.), p.clip(k).unwrap().inside(4.), p.clip(l).unwrap().inside(0.), p.clip(l).unwrap().inside(6.)), (10., 6., 6., 0.))
    }
    #[test]
    fn what_moves_goes_on_after_a_cut() {
        let mut p = Project::default();
        let id = p.place((false, 0), Clip { what: What::Color([0; 3], [0; 3]), len: 4., ..Default::default() });
        let c = p.clip_mut(id).unwrap();
        c.key(2, 0., 1.);
        c.key(2, 4., 3.);
        let was: Vec<f32> = [0., 1., 1.99, 2.01, 3., 4.].map(|t| p.clip(id).unwrap().val(2, t)).to_vec();
        assert_eq!((was[0], was[5]), (1., 3.));
        for k in &mut p.clip_mut(id).unwrap().keys { k.ease = 0 }
        let n = p.split(id, 2.).unwrap();
        assert!((p.clip(id).unwrap().val(2, 2.) - 2.).abs() < 1e-4 && (p.clip(n).unwrap().val(2, 1.) - 2.5).abs() < 1e-4);
        assert_eq!(p.code(3661.5), "01:01:01:15")
    }
}
