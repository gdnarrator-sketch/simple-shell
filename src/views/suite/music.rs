//! Music: the songs on this PC, by album and artist, with lists of your own. Plays with Windows' own player.
use super::*;
use crate::tags::{self, Tags};
use crate::views::movie::Reel;
use crate::views::player::Ask;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub const ENDS: &[&str] = &["mp3", "m4a", "flac", "wav", "wma", "aac", "ogg", "opus"];
/// What plays here, for the island and the notch. None when nothing does.
pub static NOW: Mutex<Option<Media>> = Mutex::new(None);
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Song {
    pub path: String,
    pub tags: Tags,
    /// When the file was changed, and when it was first seen here
    pub at: i64,
    pub added: i64,
}
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub folders: Vec<String>,
    pub songs: Vec<Song>,
    pub love: Vec<String>,
    pub lists: Vec<(u64, String, Vec<String>)>,
    pub volume: f32,
    pub shuffle: bool,
    /// 0 no, 1 everything, 2 one song
    pub again: u8,
}
#[derive(Clone, PartialEq, Debug)]
enum See { New, Songs, Albums, Artists, Love, List(u64), Album(String, String), Artist(String) }
type Found = Arc<Mutex<(u64, Option<Vec<Song>>, Vec<(String, Option<Pixmap>)>)>>;
pub struct Music {
    b: Shelf,
    see: See,
    back: Vec<See>,
    find: String,
    queue: Vec<String>,
    at: usize,
    reel: Option<Box<dyn Reel>>,
    playing: bool,
    bad: bool,
    found: Found,
    seen: u64,
    scanning: bool,
    art: BTreeMap<String, Option<Rc<Pixmap>>>,
    name: Option<(u64, String)>,
    /// Where it is being dragged to
    drag: Option<f32>,
    told: String,
}
fn roots(b: &Shelf) -> Vec<PathBuf> { crate::plat::known("Music").map(PathBuf::from).into_iter().chain(b.folders.iter().map(PathBuf::from)).collect() }
/// Every song below these folders. What is known already isn't opened again.
fn scan(l: &[PathBuf], old: &[Song]) -> Vec<Song> {
    let known: std::collections::HashMap<&str, &Song> = old.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut todo: Vec<(PathBuf, u8)> = l.iter().map(|p| (p.clone(), 0)).collect();
    let (mut out, now) = (vec![], crate::clock::millis() / 1000);
    while let Some((d, deep)) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (p, Ok(m)) = (e.path(), e.metadata()) else { continue };
            if m.is_dir() { if deep < 8 && !e.file_name().to_string_lossy().starts_with('.') { todo.push((p, deep + 1)) } continue }
            if !p.extension().is_some_and(|x| ENDS.contains(&x.to_string_lossy().to_lowercase().as_str())) || out.len() >= 40_000 { continue }
            let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs() as i64);
            let path = p.to_string_lossy().into_owned();
            out.push(match known.get(path.as_str()) { Some(s) if s.at == at => (*s).clone(), k => Song { tags: tags::read(&p, false), at, added: k.map_or(if old.is_empty() { at } else { now }, |k| k.added), path } })
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out.dedup_by(|a, b| a.path == b.path);
    out
}
impl Music {
    pub fn new(what: &str) -> Music {
        let mut b: Shelf = load("music");
        if b.volume <= 0. { b.volume = 0.8 }
        let mut m = Music { b, see: See::Songs, back: vec![], find: String::new(), queue: vec![], at: 0, reel: None, playing: false, bad: false, found: Default::default(), seen: 0, scanning: false, art: Default::default(), name: None, drag: None, told: String::new() };
        m.look();
        if !what.is_empty() && !what.starts_with("file:") { m.add(what); m.play(vec![what.into()], 0) }
        m
    }
    fn keep(&self) { save("music", &self.b); }
    fn look(&mut self) {
        self.scanning = true;
        let (l, old, f) = (roots(&self.b), self.b.songs.clone(), self.found.clone());
        std::thread::spawn(move || { let s = scan(&l, &old); let mut g = f.lock().unwrap(); g.0 += 1; g.1 = Some(s); drop(g); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
    }
    fn add(&mut self, p: &str) {
        if !self.b.songs.iter().any(|s| s.path == p) { self.b.songs.push(Song { path: p.into(), tags: tags::read(std::path::Path::new(p), false), at: 0, added: crate::clock::millis() / 1000 }) }
    }
    fn song(&self, p: &str) -> Option<&Song> { self.b.songs.iter().find(|s| s.path == p) }
    fn play(&mut self, l: Vec<String>, at: usize) {
        if l.is_empty() { return }
        (self.queue, self.at) = (l, at);
        if self.b.shuffle { self.mix() }
        self.start()
    }
    /// Mixes what is left, with the song in front staying there.
    fn mix(&mut self) {
        let Some(first) = self.queue.get(self.at).cloned() else { return };
        let mut z = crate::clock::millis() as u64 | 1;
        for i in (1..self.queue.len()).rev() { z ^= z << 13; z ^= z >> 7; z ^= z << 17; self.queue.swap(i, (z % (i as u64 + 1)) as usize) }
        if let Some(i) = self.queue.iter().position(|q| *q == first) { self.queue.swap(0, i) }
        self.at = 0
    }
    fn start(&mut self) {
        let Some(p) = self.queue.get(self.at).cloned() else { return };
        self.reel = crate::plat::reel(&p);
        self.bad = self.reel.is_none();
        self.playing = !self.bad;
        if let Some(r) = &mut self.reel { r.ask(Ask::Volume(self.b.volume, false)); r.ask(Ask::Play(true)) }
        self.tell()
    }
    fn toggle(&mut self) {
        if self.reel.is_none() { if self.queue.is_empty() { let l = self.shown(); let l: Vec<String> = l.iter().map(|s| s.path.clone()).collect(); self.play(l, 0) } else { self.start() } return }
        self.playing = !self.playing;
        let on = self.playing;
        if let Some(r) = &mut self.reel { r.ask(Ask::Play(on)) }
        self.tell()
    }
    fn step(&mut self, by: i32, own: bool) {
        if self.queue.is_empty() { return }
        // a few seconds in, "back" begins the song again
        if by < 0 && self.reel.as_ref().is_some_and(|r| r.now().0 > 4.) { if let Some(r) = &mut self.reel { r.ask(Ask::Seek(0.)) } return self.tell() }
        if !own && self.b.again == 2 { return self.start() }
        let n = self.queue.len() as i32;
        let i = self.at as i32 + by;
        if i >= n && self.b.again == 0 && !own { self.playing = false; self.reel = None; return self.tell() }
        self.at = i.rem_euclid(n) as usize;
        self.start()
    }
    /// Lets the island know.
    fn tell(&mut self) {
        let s = self.queue.get(self.at).and_then(|p| self.song(p)).cloned();
        let art = s.as_ref().and_then(|s| self.cover(&s.tags.album, &s.tags.artist, &s.path)).map(|p| Arc::new((*p).clone()));
        let (pos, len, _) = self.reel.as_ref().map_or((0., 0., false), |r| r.now());
        *NOW.lock().unwrap() = s.filter(|_| self.reel.is_some()).map(|s| Media { title: s.tags.title, artist: s.tags.artist, app: "Music".into(), playing: self.playing, art, pos, read: Some(std::time::Instant::now()), len, seek: true });
        self.told = self.queue.get(self.at).cloned().unwrap_or_default();
        if let Some(w) = crate::views::terminal::WAKE.get() { w() }
    }
    /// The picture of an album, read in the background the first time.
    fn cover(&mut self, album: &str, artist: &str, path: &str) -> Option<Rc<Pixmap>> {
        let k = format!("{album}\n{artist}");
        if let Some(p) = self.art.get(&k) { return p.clone() }
        self.art.insert(k.clone(), None);
        let (f, path) = (self.found.clone(), PathBuf::from(path));
        std::thread::spawn(move || {
            let near = || ["cover.jpg", "folder.jpg", "cover.png", "Folder.jpg", "front.jpg"].iter().find_map(|n| std::fs::read(path.parent()?.join(n)).ok());
            let p = tags::read(&path, true).art.or_else(near).and_then(|b| crate::gfx::decode(&b, 420));
            let mut g = f.lock().unwrap();
            g.0 += 1;
            g.2.push((k, p));
            drop(g);
            if let Some(w) = crate::views::terminal::WAKE.get() { w() }
        });
        None
    }
    fn shown(&self) -> Vec<Song> {
        let w = self.find.trim().to_lowercase();
        if !w.is_empty() { return self.b.songs.iter().filter(|s| [&s.tags.title, &s.tags.artist, &s.tags.album].iter().any(|t| t.to_lowercase().contains(&w))).take(500).cloned().collect() }
        let mut l: Vec<Song> = match &self.see {
            See::Love => self.b.love.iter().filter_map(|p| self.song(p)).cloned().collect(),
            See::List(i) => self.b.lists.iter().find(|l| l.0 == *i).map_or(vec![], |l| l.2.iter().filter_map(|p| self.song(p)).cloned().collect()),
            See::Album(a, r) => self.b.songs.iter().filter(|s| s.tags.album == *a && (r.is_empty() || s.tags.artist == *r)).cloned().collect(),
            See::Artist(r) => self.b.songs.iter().filter(|s| s.tags.artist == *r).cloned().collect(),
            _ => self.b.songs.clone(),
        };
        match self.see {
            See::New => { l.sort_by_key(|s| -s.added); l.truncate(200) }
            See::Album(..) => l.sort_by(|a, b| (a.tags.no, &a.path).cmp(&(b.tags.no, &b.path))),
            See::Artist(_) => l.sort_by(|a, b| (&a.tags.album, a.tags.no).cmp(&(&b.tags.album, b.tags.no))),
            See::Songs => l.sort_by_cached_key(|s| s.tags.title.to_lowercase()),
            _ => {}
        }
        l
    }
    fn to(&mut self, s: See) { self.back.push(std::mem::replace(&mut self.see, s)); self.find.clear() }
}
/// A square with the album's picture, or a color of its own.
fn sleeve(ui: &mut Ui, q: R, k: f32, p: Option<&Rc<Pixmap>>, name: &str) {
    match p {
        Some(p) => ui.c.cover(p, q, k),
        None => {
            let n = name.bytes().fold(5u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            let l = [(0xff8a65, 0xe0457b), (0x5a8bff, 0x7a4df0), (0x35c8a0, 0x1b7fa8), (0xffc857, 0xf0653c), (0xb06cf5, 0x5a5cf0), (0x4a5568, 0x232936)][n as usize % 6];
            ui.c.rr_grad(q, k, rgb(l.0), rgb(l.1), false);
            ui.c.sym_w("music", q.cx(), q.cy(), q.w * 0.42, Col::WHITE.a(0.88), 1.9)
        }
    }
    ui.c.stroke(q, k, 0.6, ui.cx.th.text.a(0.10))
}
impl Tool for Music {
    fn has_sheet(&self) -> bool { self.name.is_some() }
    fn bye(&mut self) { self.reel = None; *NOW.lock().unwrap() = None; self.keep() }
    fn fresh(&mut self) -> bool {
        // the end of a song counts while nobody looks, too
        if self.playing { if let Some(r) = &self.reel {
            let (pos, len, _) = r.now();
            if r.bad() { self.bad = true; self.playing = false; self.tell() }
            else if len > 0. && pos >= len - 0.12 { self.step(1, false) }
            else if len > 0. && NOW.lock().unwrap().as_ref().is_some_and(|m| m.len != len || (m.at() - pos).abs() > 2.) { self.tell() }
        } }
        let mut g = self.found.lock().unwrap();
        if g.0 == self.seen { return false }
        self.seen = g.0;
        let (songs, art) = (g.1.take(), std::mem::take(&mut g.2));
        drop(g);
        if let Some(mut l) = songs {
            self.scanning = false;
            // songs opened from elsewhere stay as long as they are there
            for s in &self.b.songs { if s.at == 0 && !l.iter().any(|x| x.path == s.path) && std::path::Path::new(&s.path).exists() { l.push(s.clone()) } }
            self.b.songs = l;
            self.keep()
        }
        let any = !art.is_empty();
        for (k, p) in art { self.art.insert(k, p.map(Rc::new)); }
        if any && self.playing { self.tell() }
        true
    }
    fn pretend(&mut self) {
        let l = [("Green Room", "The Ferns", "Indoors"), ("Window Light", "The Ferns", "Indoors"), ("Second Kettle", "The Ferns", "Indoors"), ("Harbor at Six", "Mara Lind", "Slow Boats"), ("Ropes", "Mara Lind", "Slow Boats"), ("Paper Moon Rover", "Oskar & Vale", "Low Orbit"), ("Airlock", "Oskar & Vale", "Low Orbit"), ("Night Bus", "Tomo", "City Hours"), ("Vending Machine", "Tomo", "City Hours"), ("Sugar Glass", "Ida West", "Sugar Glass"), ("Almanac", "Ida West", "Sugar Glass"), ("North Field", "Pine & Post", "Barn Tapes")];
        self.b = Shelf { songs: l.iter().enumerate().map(|(i, s)| Song { path: format!("/m/{i}.mp3"), tags: Tags { title: s.0.into(), artist: s.1.into(), album: s.2.into(), no: i as u32 % 3 + 1, year: 2020 + i as u32 % 6, art: None }, at: 1, added: i as i64 }).collect(), love: vec!["/m/0.mp3".into(), "/m/7.mp3".into()], lists: vec![(1, "Sunday morning".into(), vec!["/m/3.mp3".into()]), (2, "Running".into(), vec![])], volume: 0.7, ..Default::default() };
        self.scanning = false;
        self.found = Default::default();
        self.queue = self.b.songs.iter().map(|s| s.path.clone()).collect();
        (self.at, self.playing) = (3, true);
        self.art = l.iter().map(|s| (format!("{}\n{}", s.2, s.1), None)).collect()
    }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "toggle" => self.toggle(),
            "next" => self.step(1, true),
            "back" => self.step(-1, true),
            "seek" => { if let (Some(r), Ok(t)) = (&mut self.reel, v.parse()) { r.ask(Ask::Seek(t)) } self.tell() }
            "folder" => { if !v.is_empty() && !self.b.folders.iter().any(|f| f == v) { self.b.folders.push(v.into()) } self.keep(); self.look() }
            "unfolder" => { self.b.folders.retain(|f| f != v); self.b.songs.retain(|s| !s.path.starts_with(v)); self.keep(); self.look() }
            "file" => { self.add(v); self.play(vec![v.into()], 0) }
            "look" => self.look(),
            "see" => self.see = match v { "albums" => See::Albums, "artists" => See::Artists, "new" => See::New, _ => See::Songs },
            "love" => { if self.b.love.iter().any(|l| l == v) { self.b.love.retain(|l| l != v) } else { self.b.love.insert(0, v.into()) } self.keep() }
            "last" => { if let Some(s) = self.song(v) { let p = s.path.clone(); if self.queue.is_empty() { self.play(vec![p], 0) } else { self.queue.push(p) } } }
            "soon" => { if self.queue.is_empty() { self.play(vec![v.into()], 0) } else { self.queue.insert(self.at + 1, v.into()) } }
            "into" => if let Some((i, p)) = v.split_once(',') { if let Some(l) = self.b.lists.iter_mut().find(|l| l.0.to_string() == i) { l.2.push(p.into()) } self.keep() },
            "outof" => if let Some((i, p)) = v.split_once(',') { if let Some(l) = self.b.lists.iter_mut().find(|l| l.0.to_string() == i) { l.2.retain(|x| x != p) } self.keep() },
            "list" => { let id = v.parse().unwrap_or(0); self.name = Some((id, self.b.lists.iter().find(|l| l.0 == id).map_or(String::new(), |l| l.1.clone()))) }
            "unlist" => { self.b.lists.retain(|l| l.0.to_string() != v); self.see = See::Songs; self.keep() }
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let sw = 210.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let mut y = k.q.y + 54.;
        let side = |ui: &mut Ui, me: &mut Music, y: &mut f32, i: usize, s: &str, n: &str, v: See| {
            let on = me.see == v || me.back.last() == Some(&v) && matches!(me.see, See::Album(..) | See::Artist(_));
            let o = row(ui, hid("mu-s", i), r(p.x + 10., *y, p.w - 20., 30.), s, th.accent, n, "", on);
            *y += 31.;
            if o.clicked { me.back.clear(); me.see = v; me.find.clear() }
            o.right
        };
        heading(ui, p.x + 18., y, 150., "Library");
        y += 22.;
        for (i, (s, n, v)) in [("clock", "Recently Added", See::New), ("music", "Songs", See::Songs), ("disc", "Albums", See::Albums), ("user", "Artists", See::Artists), ("heart", "Favorites", See::Love)].into_iter().enumerate() { side(ui, self, &mut y, i, s, n, v); }
        y += 10.;
        heading(ui, p.x + 18., y, 150., "Playlists");
        y += 22.;
        for (i, l) in self.b.lists.clone().into_iter().enumerate() {
            if side(ui, self, &mut y, 20 + i, "list-music", &l.1, See::List(l.0)) { here(ui, vec![Item::new("Rename…", todo("music", &format!("list:{}", l.0))), Item::new("Delete Playlist", todo("music", &format!("unlist:{}", l.0)))]) }
        }
        if row(ui, hid("mu-new", 0), r(p.x + 10., y, p.w - 20., 30.), "circle-plus", th.text2, "New Playlist", "", false).clicked { self.name = Some((0, String::new())) }
        // ---- the bar
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        search(ui, &mut x, k.cy, hid("mu-find", 0), &mut self.find, 170.);
        let x1 = x;
        if group(ui, &mut x, k.cy, "mu-t", &[("ellipsis", true)]).is_some() {
            let mut l = vec![Item::new("Add a Folder…", Cmd::App("suite-folder".into(), "music".into())), Item::new("Look for New Songs", todo("music", "look"))];
            if !self.b.folders.is_empty() { l.push(Item::sep()); for f in &self.b.folders { l.push(Item::new(&format!("Stop Looking in “{}”", std::path::Path::new(f).file_name().map_or(f.clone(), |n| n.to_string_lossy().into_owned())), todo("music", &format!("unfolder:{f}")))) } }
            drop_down(ui, r(x1 - 40., k.cy - 18., 36., 36.), l)
        }
        let mut tx = e.x + 20.;
        if !self.back.is_empty() {
            if window::back(ui, hid("mu-back", 0), tx + 6., k.cy) { self.see = self.back.pop().unwrap() }
            tx += 36.
        }
        let title = if !self.find.trim().is_empty() { "Search".to_string() } else { match &self.see { See::New => "Recently Added".into(), See::Songs => "Songs".into(), See::Albums => "Albums".into(), See::Artists => "Artists".into(), See::Love => "Favorites".into(), See::List(i) => self.b.lists.iter().find(|l| l.0 == *i).map_or("Playlist".into(), |l| l.1.clone()), See::Album(a, _) => a.clone(), See::Artist(a) => a.clone() } };
        let l = self.shown();
        let sub = if self.scanning { "Looking for songs…".to_string() } else { match l.len() { 1 => "1 song".into(), n => format!("{n} songs") } };
        name(ui, tx, k.q, x - tx - 10., &title, &sub);
        // ---- what is in it
        let foot = 74.;
        let v = r(e.x, e.y + k.bar, e.w, e.h - k.bar - foot);
        let grid = self.find.trim().is_empty() && matches!(self.see, See::Albums | See::Artists | See::New);
        if self.b.songs.is_empty() && !self.scanning { empty(ui, v, "No Songs Yet", "Put songs into your Music folder, or add another folder with the dots above. MP3, M4A, FLAC, WAV, WMA and Ogg are fine.") }
        else if grid { self.grid(ui, v) } else { self.list(ui, v, l) }
        self.bar(ui, r(e.x + 12., e.bottom() - foot + 6., e.w - 24., foot - 18.));
        if ui.i.focused && ui.m.focus == 0 {
            if ui.i.text == " " { self.toggle() }
            if ui.key(Key::Right) { self.step(1, true) }
            if ui.key(Key::Left) { self.step(-1, true) }
        }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let Some((id, mut n)) = self.name.take() else { return false };
        let p = leaf(ui, k.q, 360., 144., if id == 0 { "New Playlist" } else { "Rename Playlist" });
        if ui.m.focus == 0 { ui.m.focus = hid("mu-n", 0); ui.m.caret = n.chars().count() }
        let go = ui.field(hid("mu-n", 0), r(p.x + 24., p.y + 52., p.w - 48., 30.), &mut n, "Name", F(13., REG), false).1;
        let ok = !n.trim().is_empty();
        match answer(ui, p, "Save", ok).or((go && ok).then_some(true)) {
            None => self.name = Some((id, n)),
            Some(true) => {
                if id == 0 { let i = super::id(); self.b.lists.push((i, n.trim().into(), vec![])); self.see = See::List(i) } else if let Some(l) = self.b.lists.iter_mut().find(|l| l.0 == id) { l.1 = n.trim().into() }
                self.keep()
            }
            _ => {}
        }
        self.name.is_some()
    }
}
impl Music {
    fn grid(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let who = self.see == See::Artists;
        let mut l: Vec<(String, String, String, i64)> = vec![];
        let mut at: std::collections::HashMap<(String, String), usize> = Default::default();
        // albums by several people belong together; the folder says so
        for s in &self.b.songs {
            let k = if who { (s.tags.artist.clone(), String::new()) } else { (s.tags.album.clone(), s.tags.artist.clone()) };
            if who && k.0.is_empty() { continue }
            match at.get(&k) { Some(i) => l[*i].3 = l[*i].3.max(s.added), None => { at.insert(k.clone(), l.len()); l.push((k.0, k.1, s.path.clone(), s.added)) } }
        }
        if self.see == See::New { l.sort_by_key(|a| -a.3); l.truncate(60) } else { l.sort_by_cached_key(|a| a.0.to_lowercase()) }
        let n = ((v.w - 20.) / 168.).floor().max(1.);
        let w = (v.w - 40. - (n - 1.) * 20.) / n;
        let h = w + 50.;
        let tot = (l.len() as f32 / n).ceil() * h + 16.;
        let id = hid("mu-grid", who as usize);
        let off = ui.scroll_begin(id, v, tot);
        for (i, a) in l.iter().enumerate() {
            let q = r(v.x + 20. + (i as f32 % n) * (w + 20.), v.y + 14. + (i as f32 / n).floor() * h - off, w, w);
            if q.bottom() + 50. < v.y || q.y > v.bottom() { continue }
            let art = if who { let s = self.b.songs.iter().find(|s| s.tags.artist == a.0).map(|s| (s.tags.album.clone(), s.tags.artist.clone(), s.path.clone())); s.and_then(|s| self.cover(&s.0, &s.1, &s.2)) } else { self.cover(&a.0, &a.1, &a.2) };
            let o = ui.click(hid("mu-a", i), r(q.x, q.y, q.w, h - 8.));
            let rad = if who { w / 2. } else { 9. };
            if !who { ui.c.shadow(q, rad, 7., 2.5, Col::BLACK.a(0.20)) }
            sleeve(ui, q, rad, art.as_ref(), &a.0);
            let (al, f) = (if who { Al::C } else { Al::L }, F(13., SEMI));
            ui.c.text(r(q.x, q.bottom() + 7., q.w, 18.), &fit(&crate::tongue::own(&a.0), f, q.w, false), f, th.text, al);
            ui.c.text(r(q.x, q.bottom() + 24., q.w, 16.), &fit(&crate::tongue::own(&a.1), F(12., REG), q.w, false), F(12., REG), th.text2, al);
            if o.hover && !who {
                let b = R::center(q.right() - 24., q.bottom() - 24., 34., 34.);
                ui.c.circle(b.cx(), b.cy(), 16., Col::BLACK.a(0.45));
                ui.c.sym_w("*play", b.cx() + 1.2, b.cy(), 15., Col::WHITE, 1.6);
                if ui.click(hid("mu-ap", i), b).clicked {
                    let mut s: Vec<&Song> = self.b.songs.iter().filter(|s| s.tags.album == a.0 && s.tags.artist == a.1).collect();
                    s.sort_by_key(|s| s.tags.no);
                    let s = s.iter().map(|s| s.path.clone()).collect();
                    self.play(s, 0);
                    continue
                }
            }
            if o.clicked { self.to(if who { See::Artist(a.0.clone()) } else { See::Album(a.0.clone(), a.1.clone()) }) }
        }
        ui.scroll_end(id, v, tot)
    }
    fn list(&mut self, ui: &mut Ui, v: R, l: Vec<Song>) {
        let th = ui.cx.th.clone();
        let album = matches!(self.see, See::Album(..)) && self.find.trim().is_empty();
        let top = if album { 148. } else { 6. };
        const H: f32 = 44.;
        let tot = top + l.len() as f32 * H + 12.;
        let id = hid("mu-list", 0);
        let off = ui.scroll_begin(id, v, tot);
        if let (true, Some(s)) = (album, l.first()) {
            let q = r(v.x + 22., v.y + 14. - off, 118., 118.);
            let art = self.cover(&s.tags.album, &s.tags.artist, &s.path);
            ui.c.shadow(q, 10., 9., 3., Col::BLACK.a(0.24));
            sleeve(ui, q, 10., art.as_ref(), &s.tags.album);
            let x = q.right() + 20.;
            ui.c.text(r(x, q.y + 12., v.right() - x - 20., 28.), &fit(&crate::tongue::own(&s.tags.album), F(21., BOLD), v.right() - x - 20., false), F(21., BOLD), th.text, Al::L);
            ui.c.text(r(x, q.y + 40., v.right() - x - 20., 20.), &crate::tongue::own(&s.tags.artist), F(14., MED), th.accent, Al::L);
            ui.c.text(r(x, q.y + 60., 300., 17.), &if s.tags.year > 0 { format!("{}  ·  {} songs", s.tags.year, l.len()) } else { format!("{} songs", l.len()) }, F(12., REG), th.text2, Al::L);
            if ui.button(hid("mu-pa", 0), r(x, q.bottom() - 32., 84., 28.), "Play", true) { let l = l.iter().map(|s| s.path.clone()).collect(); self.b.shuffle = false; self.play(l, 0) }
            if ui.button(hid("mu-pa", 1), r(x + 92., q.bottom() - 32., 84., 28.), "Shuffle", false) { let l: Vec<String> = l.iter().map(|s| s.path.clone()).collect(); self.b.shuffle = true; let n = crate::clock::millis() as usize % l.len().max(1); self.play(l, n) }
        }
        let here_ = self.queue.get(self.at).cloned().unwrap_or_default();
        for (i, s) in l.iter().enumerate() {
            let q = r(v.x + 14., v.y + top + i as f32 * H - off, v.w - 28., H - 1.);
            if q.bottom() < v.y || q.y > v.bottom() { continue }
            let o = ui.click(hid("mu-row", i), q);
            let on = s.path == here_ && self.reel.is_some() || s.path == here_ && self.playing;
            if on { ui.c.rr(q, 9., th.accent.a(0.12)) } else if o.hover { ui.c.rr(q, 9., th.text.a(0.045)) } else if i % 2 == 1 { ui.c.rr(q, 9., th.text.a(0.02)) }
            let mut x = q.x + 10.;
            if album { ui.c.text(r(x, q.y, 26., q.h), &if s.tags.no > 0 { s.tags.no.to_string() } else { (i + 1).to_string() }, F(12.6, REG), th.text2, Al::C); x += 36. } else {
                let b = r(x, q.cy() - 16., 32., 32.);
                let art = self.cover(&s.tags.album, &s.tags.artist, &s.path);
                sleeve(ui, b, 5., art.as_ref(), &s.tags.album);
                if o.hover && !on { ui.c.rr(b, 5., Col::BLACK.a(0.4)); ui.c.sym_w("*play", b.cx() + 1., b.cy(), 13., Col::WHITE, 1.6) }
                x += 44.
            }
            if on {
                // three bars that dance
                let t = crate::clock::millis() as f32 / 1000.;
                let c = if album { q.x + 23. } else { q.x + 26. };
                if !album { ui.c.rr(r(q.x + 10., q.cy() - 16., 32., 32.), 5., Col::BLACK.a(0.45)) } else { ui.c.rr(r(q.x + 8., q.cy() - 12., 30., 24.), 5., th.pane) }
                for b in 0..3 { let h = if self.playing { 5. + 6. * (t * (3.1 + b as f32 * 0.9) + b as f32 * 1.7).sin().abs() } else { 4. }; ui.c.rr(r(c - 6. + b as f32 * 4.6, q.cy() + 5.5 - h, 3., h), 1.5, if album { th.accent } else { Col::WHITE }) }
                if self.playing && !ui.cx.cfg.calm() { ui.m.blink = true; ui.m.pace = ui.m.pace.min(0.05) }
            }
            let w = q.right() - x - 70.;
            let half = if v.w > 560. && !album { w * 0.62 } else { w };
            ui.c.text(r(x, q.y + 5., half, 19.), &fit(&crate::tongue::own(&s.tags.title), F(13.2, MED), half - 8., false), F(13.2, MED), if on { th.accent } else { th.text }, Al::L);
            ui.c.text(r(x, q.y + 22., half, 16.), &fit(if s.tags.artist.is_empty() { "Unknown artist" } else { &s.tags.artist }, F(11.8, REG), half - 8., false), F(11.8, REG), th.text2, Al::L);
            if half < w { ui.c.text(r(x + half, q.y, w - half, q.h), &fit(&crate::tongue::own(&s.tags.album), F(12.2, REG), w - half - 6., false), F(12.2, REG), th.text2, Al::L); }
            let love = self.b.love.contains(&s.path);
            let hb = R::center(q.right() - 46., q.cy(), 26., 26.);
            if love || o.hover { ui.c.sym_w(if love { "*heart" } else { "heart" }, hb.cx(), hb.cy(), 14., if love { th.accent } else { th.text3.a(1.3) }, 2.) }
            if ui.click(hid("mu-love", i), hb).clicked { ui.cx.send(todo("music", &format!("love:{}", s.path))); continue }
            let mb = R::center(q.right() - 18., q.cy(), 26., 26.);
            if o.hover { ui.c.sym_w("ellipsis", mb.cx(), mb.cy(), 15., th.text2, 2.2) }
            let menu = ui.click(hid("mu-more", i), mb).clicked || o.right;
            if menu {
                let c = |k: &str| todo("music", &format!("{k}:{}", s.path));
                let mut m = vec![Item::new("Play Next", c("soon")), Item::new("Play Last", c("last")), Item::new(if love { "Remove from Favorites" } else { "Add to Favorites" }, c("love"))];
                if !self.b.lists.is_empty() { m.push(Item::sub("Add to Playlist", self.b.lists.iter().map(|l| Item::new(&l.1, todo("music", &format!("into:{},{}", l.0, s.path)))).collect())) }
                if let See::List(i) = self.see { m.push(Item::new("Remove from This Playlist", todo("music", &format!("outof:{i},{}", s.path)))) }
                m.push(Item::sep());
                m.push(Item::new("Show in Finder", Cmd::Finder(std::path::Path::new(&s.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())));
                here(ui, m)
            } else if o.clicked { let p = l.iter().map(|s| s.path.clone()).collect(); if on { self.toggle() } else { self.play(p, i) } }
        }
        if l.is_empty() && !self.scanning { empty(ui, v, if self.find.is_empty() { "Nothing Here Yet" } else { "No Songs Found" }, if matches!(self.see, See::List(_)) { "Right-click a song and choose Add to Playlist." } else { "" }) }
        ui.scroll_end(id, v, tot)
    }
    /// The player at the foot of the window.
    fn bar(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let k = if th.liquid { q.h / 2. } else { 10. };
        ui.c.shadow(q, k, 14., 4., Col::BLACK.a(if th.dark { 0.4 } else { 0.16 }));
        ui.c.rr(q, k, if th.dark { rgb(0x3a3b3e) } else { rgb(0xfdfdfd) });
        ui.c.stroke(q, k, 0.7, th.text.a(0.10));
        let ink = th.text;
        let cy = q.cy();
        let mut x = q.x + 26.;
        let but = |ui: &mut Ui, id: &str, x: f32, s: &str, z: f32, c: Col| { let b = R::center(x, cy, 32., 34.); let o = ui.click(hid(id, 0), b); if o.hover { ui.c.circle(x, cy, 16., ink.a(0.06)) } ui.c.sym_w(s, x, cy, if o.held { z * 0.88 } else { z }, c, 1.9); o.clicked };
        if but(ui, "mu-shuf", x, "shuffle", 14.5, if self.b.shuffle { th.accent } else { th.text2 }) { self.b.shuffle = !self.b.shuffle; if self.b.shuffle { self.mix() } self.keep() }
        x += 34.;
        if but(ui, "mu-prev", x, "*skip-back", 17., ink) { self.step(-1, true) }
        x += 35.;
        if but(ui, "mu-play", x, if self.playing { "*pause" } else { "*play" }, 22., ink) { self.toggle() }
        x += 35.;
        if but(ui, "mu-next", x, "*skip-forward", 17., ink) { self.step(1, true) }
        x += 34.;
        if but(ui, "mu-rep", x, if self.b.again == 2 { "repeat-1" } else { "repeat" }, 14.5, if self.b.again > 0 { th.accent } else { th.text2 }) { self.b.again = (self.b.again + 1) % 3; self.keep() }
        x += 30.;
        // ---- the song
        let right = q.right() - 136.;
        let s = self.queue.get(self.at).and_then(|p| self.song(p)).cloned();
        if let Some(s) = &s {
            let b = r(x, cy - 20., 40., 40.);
            let art = self.cover(&s.tags.album, &s.tags.artist, &s.path);
            sleeve(ui, b, 6., art.as_ref(), &s.tags.album);
            let (pos, len, _) = self.reel.as_ref().map_or((71., 214., true), |r| r.now());
            let tx = b.right() + 11.;
            let w = right - tx;
            let line = if self.bad { "Windows can't play this file".to_string() } else if s.tags.artist.is_empty() { s.tags.title.clone() } else { format!("{}  –  {}", s.tags.title, s.tags.artist) };
            let f = F(12.6, SEMI);
            ui.c.text(r(tx, cy - 19., w, 18.), &fit(&crate::tongue::own(&line), f, w, false), f, ink, Al::L);
            let t = r(tx + 36., cy + 8., w - 76., 4.);
            let o = ui.click(hid("mu-seek", 0), t.inset(-7.));
            if o.down || self.drag.is_some() && ui.i.down { self.drag = Some(((ui.i.mouse.0 - t.x) / t.w).clamp(0., 1.)) } else if let Some(d) = self.drag.take() { if let Some(r) = &mut self.reel { r.ask(Ask::Seek(d * len)) } self.tell() }
            let at = self.drag.unwrap_or(if len > 0. { pos / len } else { 0. }).clamp(0., 1.);
            ui.c.rr(t, 2., ink.a(0.13));
            ui.c.rr(r(t.x, t.y, (t.w * at).max(4.), 4.), 2., th.accent);
            if o.hover || self.drag.is_some() { ui.c.circle(t.x + t.w * at, t.cy(), 5.5, Col::WHITE); ui.c.ring(t.x + t.w * at, t.cy(), 5.5, 0.8, ink.a(0.2)) }
            let c = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            ui.c.text(r(tx, cy + 2., 32., 16.), &c(at * len), F(10.8, REG), th.text2, Al::L);
            ui.c.text(r(tx + w - 34., cy + 2., 32., 16.), &format!("-{}", c(len * (1. - at))), F(10.8, REG), th.text2, Al::Rt);
            if self.playing { ui.m.blink = true; ui.m.pace = ui.m.pace.min(0.25) }
        } else { ui.c.text(r(x + 6., q.y, right - x, q.h), "Nothing plays", F(12.8, REG), th.text3, Al::L); }
        let vol = r(q.right() - 98., cy - 10., 74., 20.);
        ui.c.sym_w(if self.b.volume < 0.02 { "volume-x" } else { "volume-2" }, vol.x - 16., cy, 15., th.text2, 2.);
        let mut n = self.b.volume;
        if ui.slider(hid("mu-vol", 0), vol, &mut n) { self.b.volume = n.max(0.001); if let Some(r) = &mut self.reel { r.ask(Ask::Volume(n, n < 0.01)) } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_songs_and_keeps_order() {
        let d = std::env::temp_dir().join(format!("ss-music-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Ferns")).unwrap();
        for n in ["Ferns/01 One.mp3", "Ferns/02 Two.FLAC", "Ferns/cover.jpg", "notes.txt"] { std::fs::write(d.join(n), "0123456789012345").unwrap() }
        let l = scan(&[d.clone(), d.join("Ferns")], &[]);
        assert_eq!(l.iter().map(|s| s.tags.title.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
        assert!(l.iter().all(|s| s.tags.album == "Ferns"));
        // known ones keep what was known
        let mut old = l.clone();
        old[0].tags.title = "Known".into();
        assert_eq!(scan(&[d.clone()], &old)[0].tags.title, "Known");
        let mut m = Music::new("");
        m.b.songs = l.clone();
        m.queue = (0..20).map(|i| i.to_string()).collect();
        m.at = 7;
        m.mix();
        assert!(m.at == 0 && m.queue[0] == "7" && m.queue.len() == 20);
        std::fs::remove_dir_all(d).unwrap();
    }
}
