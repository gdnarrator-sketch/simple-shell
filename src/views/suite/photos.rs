//! Photos: every picture on this PC by month, favorites and albums, and simple changes that never touch the original.
use super::*;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

const PICS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "webp", "gif", "bmp", "tif", "tiff"];
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Shot {
    pub path: String,
    /// When it was taken, by the clock on the wall
    pub at: i64,
    pub changed: i64,
    pub film: bool,
}
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Album {
    pub folders: Vec<String>,
    pub shots: Vec<Shot>,
    pub love: Vec<String>,
    pub albums: Vec<(u64, String, Vec<String>)>,
    pub size: f32,
}
#[derive(Clone, PartialEq, Debug)]
enum See { All, Love, Films, Album(u64), Folder(String) }
/// What was changed about a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Quarter turns
    pub turn: u8,
    pub flip: bool,
    /// Left, top, right, bottom, from 0 to 1 of the turned picture
    pub crop: [f32; 4],
    pub light: f32,
    pub contrast: f32,
    pub color: f32,
    pub warm: f32,
    pub fade: f32,
    pub filter: u8,
}
impl Default for Look { fn default() -> Look { Look { turn: 0, flip: false, crop: [0., 0., 1., 1.], light: 0., contrast: 0., color: 0., warm: 0., fade: 0., filter: 0 } } }
pub const FILTERS: [(&str, [f32; 5]); 7] = [("Original", [0.; 5]), ("Vivid", [0.04, 0.22, 0.38, 0.05, 0.]), ("Warm", [0.03, 0.06, 0.08, 0.38, 0.06]), ("Cool", [0.02, 0.10, 0.02, -0.36, 0.]), ("Fade", [0.06, -0.12, -0.18, 0.08, 0.40]), ("Mono", [0., 0.08, -1., 0., 0.]), ("Ink", [-0.02, 0.42, -1., 0., 0.])];
/// The turned and flipped picture, cut to its crop.
pub fn cut(p: &Pixmap, l: &Look) -> Option<Pixmap> {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let (tw, th) = if l.turn % 2 == 1 { (h, w) } else { (w, h) };
    let f = |v: f32, n: usize| (v.clamp(0., 1.) * n as f32).round() as usize;
    let (x0, y0) = (f(l.crop[0], tw).min(tw - 1), f(l.crop[1], th).min(th - 1));
    let (x1, y1) = (f(l.crop[2], tw).clamp(x0 + 1, tw), f(l.crop[3], th).clamp(y0 + 1, th));
    let mut o = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?;
    let src: &[u32] = bytemuck(p.data());
    let dst = o.data_mut();
    for y in y0..y1 {
        for x in x0..x1 {
            let x2 = if l.flip { tw - 1 - x } else { x };
            let (sx, sy) = match l.turn % 4 { 0 => (x2, y), 1 => (y, h - 1 - x2), 2 => (w - 1 - x2, h - 1 - y), _ => (w - 1 - y, x2) };
            let i = ((y - y0) * (x1 - x0) + x - x0) * 4;
            dst[i..i + 4].copy_from_slice(&src[sy * w + sx].to_ne_bytes())
        }
    }
    Some(o)
}
fn bytemuck(d: &[u8]) -> &[u32] {
    // SAFETY: any bits are a number, and the pointer is only used where it is aligned
    let (a, m, _) = unsafe { d.align_to::<u32>() };
    assert!(a.is_empty(), "pictures start at a multiple of four");
    m
}
/// Light and color, on every pixel.
pub fn tint(p: &mut Pixmap, l: &Look) {
    let f = FILTERS[(l.filter as usize).min(FILTERS.len() - 1)].1;
    let (light, con, sat, warm, fade) = (l.light + f[0], l.contrast + f[1], (1. + l.color + f[2]).max(0.), l.warm + f[3], (l.fade + f[4]).clamp(0., 1.));
    if (light, con, sat, warm, fade) == (0., 0., 1., 0., 0.) { return }
    // one table for each of the three colors, then the mix towards gray
    let table = |gain: f32| -> Vec<f32> {
        (0..256).map(|i| {
            let mut v = i as f32 / 255.;
            v = v.powf(2f32.powf(-light * 1.4)) * gain;
            v = 0.5 + (v - 0.5) * (1. + con * 0.9);
            (v * (1. - fade * 0.24) + fade * 0.13).clamp(0., 1.) * 255.
        }).collect()
    };
    let (r, g, b) = (table(1. + warm * 0.16), table(1. + warm * 0.02), table(1. - warm * 0.18));
    for c in p.data_mut().chunks_exact_mut(4) {
        if c[3] == 0 { continue }
        let (x, y, z) = (r[c[0] as usize], g[c[1] as usize], b[c[2] as usize]);
        let m = 0.299 * x + 0.587 * y + 0.114 * z;
        let k = |v: f32| (m + (v - m) * sat).clamp(0., c[3] as f32) as u8;
        let n = [k(x), k(y), k(z)];
        c[..3].copy_from_slice(&n)
    }
}
/// The date a camera wrote into the head of a picture.
fn taken(b: &[u8]) -> Option<i64> {
    let i = b.windows(19).position(|w| w[4] == b':' && w[7] == b':' && w[10] == b' ' && w[13] == b':' && w[16] == b':' && w[..4].iter().all(u8::is_ascii_digit))?;
    let t = chrono::NaiveDateTime::parse_from_str(std::str::from_utf8(&b[i..i + 19]).ok()?, "%Y:%m:%d %H:%M:%S").ok()?;
    Some(plans::wall(t)).filter(|t| *t > 0)
}
fn scan(l: &[PathBuf], old: &[Shot]) -> Vec<Shot> {
    let known: HashMap<&str, &Shot> = old.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut todo: Vec<(PathBuf, u8)> = l.iter().map(|p| (p.clone(), 0)).collect();
    let mut out = vec![];
    while let Some((d, deep)) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (p, Ok(m)) = (e.path(), e.metadata()) else { continue };
            if m.is_dir() { if deep < 8 && !e.file_name().to_string_lossy().starts_with('.') { todo.push((p, deep + 1)) } continue }
            let x = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            let film = crate::views::movie::ENDINGS.contains(&x.as_str());
            if !film && !PICS.contains(&x.as_str()) || out.len() >= 60_000 { continue }
            let changed = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs() as i64);
            let path = p.to_string_lossy().into_owned();
            out.push(match known.get(path.as_str()) {
                Some(s) if s.changed == changed => (*s).clone(),
                _ => {
                    let at = if film { None } else { use std::io::Read; let mut b = vec![]; std::fs::File::open(&p).ok().and_then(|f| f.take(48 << 10).read_to_end(&mut b).ok()).and_then(|_| taken(&b)) };
                    Shot { at: at.unwrap_or(changed + crate::clock::zone(changed) as i64), changed, film, path }
                }
            })
        }
    }
    out.sort_by(|a, b| (b.at, &b.path).cmp(&(a.at, &a.path)));
    out.dedup_by(|a, b| a.path == b.path);
    out
}
/// Small pictures, made by two threads, the last asked for first.
#[derive(Default)]
struct Mill { want: Mutex<(Vec<(String, i64)>, bool)>, bell: Condvar, done: Mutex<Vec<(String, Option<Pixmap>)>> }
impl Mill {
    fn start() -> Arc<Mill> {
        let m = Arc::new(Mill::default());
        for _ in 0..2 {
            let m = m.clone();
            std::thread::spawn(move || loop {
                let (p, at) = {
                    let mut g = m.want.lock().unwrap();
                    loop { if g.1 { return } if let Some(x) = g.0.pop() { break x } g = m.bell.wait(g).unwrap() }
                };
                let px = small(&p, at);
                m.done.lock().unwrap().push((p, px));
                if let Some(w) = crate::views::terminal::WAKE.get() { w() }
            });
        }
        m
    }
}
fn small(p: &str, at: i64) -> Option<Pixmap> {
    // what was made once is kept
    let d = crate::config::dir().join("apps").join("small");
    let f = d.join(format!("{:016x}.jpg", hid(p, at as usize)));
    if let Some(p) = std::fs::read(&f).ok().and_then(|b| crate::gfx::decode(&b, 400)) { return Some(p) }
    let film = p.rsplit_once('.').is_some_and(|x| crate::views::movie::ENDINGS.contains(&x.1.to_lowercase().as_str()));
    let px = if film { crate::plat::frame(std::path::Path::new(p)).ok()? } else { crate::gfx::decode(&std::fs::read(p).ok()?, 400)? };
    let px = crate::gfx::shrink(px, 400);
    if px.data().chunks_exact(4).all(|c| c[3] == 255) {
        let _ = std::fs::create_dir_all(&d);
        if let Ok(b) = crate::pictures::to_jpeg(&px, 82) { let _ = std::fs::write(f, b); }
    }
    Some(px)
}
type Big = Arc<Mutex<Option<(String, Option<Pixmap>)>>>;
/// One picture, large.
struct Open {
    at: usize,
    list: Vec<Shot>,
    path: String,
    big: Option<Rc<Pixmap>>,
    bad: bool,
    zoom: f32,
    pan: (f32, f32),
    hold: Option<((f32, f32), (f32, f32))>,
    info: bool,
    edit: Option<Look>,
    /// The changed picture, and what it was made for
    made: Option<(Look, Rc<Pixmap>)>,
    grip: Option<(u8, (f32, f32), [f32; 4])>,
    tab: usize,
}
pub struct Photos {
    b: Album,
    see: See,
    mill: Arc<Mill>,
    thumbs: HashMap<String, Option<Rc<Pixmap>>>,
    age: Vec<String>,
    found: Arc<Mutex<Option<Vec<Shot>>>>,
    scanning: bool,
    open: Option<Open>,
    big: Big,
    picks: Vec<String>,
    name: Option<(u64, String)>,
    note: (String, f32),
}
impl Drop for Photos { fn drop(&mut self) { self.mill.want.lock().unwrap().1 = true; self.mill.bell.notify_all() } }
impl Photos {
    pub fn new(what: &str) -> Photos {
        let mut b: Album = load("photos");
        if b.size < 90. { b.size = 150. }
        let mut p = Photos { b, see: See::All, mill: Mill::start(), thumbs: Default::default(), age: vec![], found: Default::default(), scanning: false, open: None, big: Default::default(), picks: vec![], name: None, note: Default::default() };
        p.look();
        if !what.is_empty() && !what.contains(':') || what.get(1..3) == Some(":\\") { p.alone(what) }
        p
    }
    /// A picture opened from elsewhere, with its neighbors.
    fn alone(&mut self, path: &str) {
        let d = std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let mut l: Vec<Shot> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| PICS.contains(&x.to_string_lossy().to_lowercase().as_str()))).map(|p| Shot { path: p.to_string_lossy().into_owned(), ..Default::default() }).collect();
        l.sort_by_cached_key(|s| s.path.to_lowercase());
        let at = l.iter().position(|s| s.path == path).unwrap_or_else(|| { l.insert(0, Shot { path: path.into(), ..Default::default() }); 0 });
        self.show(l, at)
    }
    fn keep(&self) { save("photos", &self.b); }
    fn look(&mut self) {
        self.scanning = true;
        let l: Vec<PathBuf> = crate::plat::known("Pictures").map(PathBuf::from).into_iter().chain(self.b.folders.iter().map(PathBuf::from)).collect();
        let (old, f) = (self.b.shots.clone(), self.found.clone());
        std::thread::spawn(move || { *f.lock().unwrap() = Some(scan(&l, &old)); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
    }
    fn show(&mut self, list: Vec<Shot>, at: usize) {
        let path = list[at].path.clone();
        let info = self.open.as_ref().is_some_and(|o| o.info);
        self.open = Some(Open { at, list, path: path.clone(), big: None, bad: false, zoom: 1., pan: (0., 0.), hold: None, info, edit: None, made: None, grip: None, tab: 0 });
        let b = self.big.clone();
        std::thread::spawn(move || {
            let p = std::fs::read(&path).ok().and_then(|b| crate::gfx::decode(&b, 2600));
            *b.lock().unwrap() = Some((path, p));
            if let Some(w) = crate::views::terminal::WAKE.get() { w() }
        });
    }
    fn step(&mut self, by: i32) {
        let Some(o) = &self.open else { return };
        let i = o.at as i32 + by;
        if i < 0 || i as usize >= o.list.len() { return }
        let (l, i) = (o.list.clone(), i as usize);
        if l[i].film { return }
        self.show(l, i)
    }
    fn shown(&self) -> Vec<Shot> {
        let s = &self.b.shots;
        match &self.see {
            See::All => s.clone(),
            See::Love => s.iter().filter(|s| self.b.love.contains(&s.path)).cloned().collect(),
            See::Films => s.iter().filter(|s| s.film).cloned().collect(),
            See::Album(i) => self.b.albums.iter().find(|a| a.0 == *i).map_or(vec![], |a| s.iter().filter(|s| a.2.contains(&s.path)).cloned().collect()),
            See::Folder(d) => s.iter().filter(|s| std::path::Path::new(&s.path).parent().is_some_and(|p| p.to_string_lossy() == *d)).cloned().collect(),
        }
    }
    fn thumb(&mut self, s: &Shot) -> Option<Rc<Pixmap>> {
        if let Some(p) = self.thumbs.get(&s.path) { return p.clone() }
        self.thumbs.insert(s.path.clone(), None);
        self.age.push(s.path.clone());
        if self.age.len() > 900 { for p in self.age.drain(..300) { self.thumbs.remove(&p); } }
        let mut g = self.mill.want.lock().unwrap();
        g.0.push((s.path.clone(), s.changed));
        // what has long been scrolled past isn't needed
        if g.0.len() > 260 { for (p, _) in g.0.drain(..60) { self.thumbs.remove(&p); } }
        drop(g);
        self.mill.bell.notify_one();
        None
    }
    fn say(&mut self, s: &str) { self.note = (s.into(), 3.5) }
    /// Writes the changed picture beside the original.
    fn export(&mut self) {
        let Some((path, l)) = self.open.as_ref().and_then(|o| Some((o.path.clone(), o.edit?))) else { return };
        let r = (|| -> Option<PathBuf> {
            let p = PathBuf::from(&path);
            let full = crate::gfx::decode(&std::fs::read(&p).ok()?, 12_000)?;
            let mut o = cut(&full, &l)?;
            tint(&mut o, &l);
            let solid = o.data().chunks_exact(4).all(|c| c[3] == 255);
            let stem = format!("{} edited", p.file_stem()?.to_string_lossy());
            let to = crate::views::finder::unique(p.parent()?, &stem, if solid { "jpg" } else { "png" });
            if solid { std::fs::write(&to, crate::pictures::to_jpeg(&o, 93).ok()?).ok()? } else { o.save_png(&to).ok()? }
            Some(to)
        })();
        match r {
            Some(to) => {
                self.say(&format!("Saved as “{}”", to.file_name().unwrap().to_string_lossy()));
                let path = to.to_string_lossy().into_owned();
                let mut l = self.open.as_ref().unwrap().list.clone();
                let i = self.open.as_ref().unwrap().at;
                l.insert(i, Shot { path, ..l[i].clone() });
                self.show(l, i);
                self.look()
            }
            None => self.say("It couldn't be saved in this folder"),
        }
    }
}
impl Tool for Photos {
    fn has_sheet(&self) -> bool { self.name.is_some() }
    fn title(&self) -> Option<String> { self.open.as_ref().and_then(|o| std::path::Path::new(&o.path).file_name().map(|n| n.to_string_lossy().into_owned())) }
    fn fresh(&mut self) -> bool {
        let mut any = false;
        for (p, px) in self.mill.done.lock().unwrap().drain(..) { self.thumbs.insert(p, px.map(Rc::new)); any = true }
        if let Some(l) = self.found.lock().unwrap().take() { (self.b.shots, self.scanning, any) = (l, false, true); save("photos", &self.b); }
        if let Some((p, px)) = self.big.lock().unwrap().take() { if let Some(o) = self.open.as_mut().filter(|o| o.path == p) { (o.bad, o.big, any) = (px.is_none(), px.map(Rc::new), true) } }
        any
    }
    fn act(&mut self, cx: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "file" => self.alone(v),
            "folder" => { if !v.is_empty() && !self.b.folders.iter().any(|f| f == v) { self.b.folders.push(v.into()) } self.keep(); self.look() }
            "unfolder" => { self.b.folders.retain(|f| f != v); self.keep(); self.look() }
            "look" => self.look(),
            "love" => for p in v.split('\t') { if self.b.love.iter().any(|l| l == p) { self.b.love.retain(|l| l != p) } else { self.b.love.push(p.into()) } self.keep() },
            "album" => { let id = v.parse().unwrap_or(0); self.name = Some((id, self.b.albums.iter().find(|a| a.0 == id).map_or(String::new(), |a| a.1.clone()))) }
            "unalbum" => { self.b.albums.retain(|a| a.0.to_string() != v); self.see = See::All; self.keep() }
            "into" => if let Some((i, p)) = v.split_once(',') { if let Some(a) = self.b.albums.iter_mut().find(|a| a.0.to_string() == i) { for p in p.split('\t') { if !a.2.iter().any(|x| x == p) { a.2.push(p.into()) } } } self.keep() },
            "outof" => if let Some((i, p)) = v.split_once(',') { if let Some(a) = self.b.albums.iter_mut().find(|a| a.0.to_string() == i) { a.2.retain(|x| !p.split('\t').any(|p| p == x)) } self.keep() },
            "trash" => {
                let l: Vec<String> = v.split('\t').map(String::from).collect();
                self.b.shots.retain(|s| !l.contains(&s.path));
                self.picks.clear();
                self.open = None;
                crate::plat::trash(l);
                self.keep()
            }
            "wall" => cx.send(Cmd::App("wall-file".into(), v.into())),
            "edit" => if let Some(o) = &mut self.open { o.edit = Some(Look::default()); o.tab = v.parse().unwrap_or(0) },
            _ => {}
        }
    }
    fn pretend(&mut self) {
        let now = plans::wall(crate::clock::now());
        self.b.shots = (0..34).map(|i| Shot { path: format!("/p/{i}.jpg"), at: now - 86400 * [0, 0, 0, 1, 1, 6, 6, 9, 9, 9, 9, 12][i as usize % 12] - (i / 12) * 86400 * 31 - i * 600, changed: 1, film: i == 4 }).collect();
        self.b.love = vec!["/p/2.jpg".into(), "/p/9.jpg".into()];
        self.b.albums = vec![(1, "Mountains".into(), vec!["/p/0.jpg".into()]), (2, "Ferns".into(), vec![])];
        self.scanning = false;
        let ids = ["golden", "tahoe", "sequoia", "sonoma", "ventura", "monterey", "bigsur", "kelp"];
        for i in 0..34 { let p = crate::wallpaper::draw(ids[i % ids.len()], i % 3 == 0, 420, [280, 420, 300][i % 3]); self.thumbs.insert(format!("/p/{i}.jpg"), Some(Rc::new(p))); }
        if let Some(o) = &mut self.open { o.list = self.b.shots.clone(); o.big = Some(Rc::new(crate::wallpaper::draw("golden", false, 1500, 1000))); o.path = "/p/IMG 2041.jpg".into() }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        if self.note.1 > 0. { self.note.1 -= ui.dt; ui.m.blink = true }
        if self.open.is_some() { return self.large(ui, k) }
        let th = ui.cx.th.clone();
        let sw = 206.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let mut y = k.q.y + 54.;
        let side = |ui: &mut Ui, me: &mut Photos, y: &mut f32, i: usize, s: &str, n: &str, v: See| {
            let on = me.see == v;
            let o = row(ui, hid("ph-s", i), r(p.x + 10., *y, p.w - 20., 30.), s, th.accent, n, "", on);
            *y += 31.;
            if o.clicked { me.see = v; me.picks.clear() }
            o.right
        };
        for (i, (s, n, v)) in [("image", "Library", See::All), ("heart", "Favorites", See::Love), ("film", "Videos", See::Films)].into_iter().enumerate() { side(ui, self, &mut y, i, s, n, v); }
        y += 10.;
        heading(ui, p.x + 18., y, 150., "Albums");
        y += 22.;
        for (i, a) in self.b.albums.clone().into_iter().enumerate() {
            if side(ui, self, &mut y, 20 + i, "images", &a.1, See::Album(a.0)) { here(ui, vec![Item::new("Rename…", todo("photos", &format!("album:{}", a.0))), Item::new("Delete Album", todo("photos", &format!("unalbum:{}", a.0)))]) }
        }
        if row(ui, hid("ph-new", 0), r(p.x + 10., y, p.w - 20., 30.), "circle-plus", th.text2, "New Album", "", false).clicked { self.name = Some((0, String::new())) }
        y += 41.;
        // folders that have pictures, the fullest first
        let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
        for s in &self.b.shots { if let Some(d) = std::path::Path::new(&s.path).parent() { *dirs.entry(d.to_string_lossy().into_owned()).or_default() += 1 } }
        let mut dirs: Vec<(String, usize)> = dirs.into_iter().collect();
        dirs.sort_by_key(|d| std::cmp::Reverse(d.1));
        if dirs.len() > 1 {
            heading(ui, p.x + 18., y, 150., "Folders");
            y += 22.;
            for (i, d) in dirs.into_iter().enumerate() {
                if y > p.bottom() - 34. { break }
                let n = std::path::Path::new(&d.0).file_name().map_or(d.0.clone(), |n| n.to_string_lossy().into_owned());
                side(ui, self, &mut y, 200 + i, "folder", &n, See::Folder(d.0));
            }
        }
        // ---- bar
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let x1 = x;
        if group(ui, &mut x, k.cy, "ph-t", &[("ellipsis", true)]).is_some() {
            let mut l = vec![Item::new("Add a Folder…", Cmd::App("suite-folder".into(), "photos".into())), Item::new("Look for New Pictures", todo("photos", "look"))];
            if !self.b.folders.is_empty() { l.push(Item::sep()); for f in &self.b.folders { l.push(Item::new(&format!("Stop Looking in “{}”", std::path::Path::new(f).file_name().map_or(f.clone(), |n| n.to_string_lossy().into_owned())), todo("photos", &format!("unfolder:{f}")))) } }
            drop_down(ui, r(x1 - 40., k.cy - 18., 36., 36.), l)
        }
        let picks = self.picks.join("\t");
        if !self.picks.is_empty() {
            match group(ui, &mut x, k.cy, "ph-p", &[("heart", true), ("images", !self.b.albums.is_empty()), ("trash-2", true)]) {
                Some(0) => { ui.cx.send(todo("photos", &format!("love:{picks}"))) }
                Some(1) => here(ui, self.b.albums.iter().map(|a| Item::new(&a.1, todo("photos", &format!("into:{},{picks}", a.0)))).collect()),
                Some(2) => ui.cx.send(bin(&self.picks)),
                _ => {}
            }
        }
        let mut z = (self.b.size - 90.) / 170.;
        if ui.slider(hid("ph-z", 0), r(x - 96., k.cy - 10., 84., 20.), &mut z) { self.b.size = 90. + z * 170. }
        let l = self.shown();
        let t = match &self.see { See::All => "Library".into(), See::Love => "Favorites".into(), See::Films => "Videos".into(), See::Album(i) => self.b.albums.iter().find(|a| a.0 == *i).map_or("Album".into(), |a| a.1.clone()), See::Folder(d) => std::path::Path::new(d).file_name().map_or(d.clone(), |n| n.to_string_lossy().into_owned()) };
        let sub = if !self.picks.is_empty() { format!("{} selected", self.picks.len()) } else if self.scanning && l.is_empty() { "Looking for pictures…".into() } else { let f = l.iter().filter(|s| s.film).count(); format!("{} photos{}", l.len() - f, if f > 0 { format!(", {f} video{}", if f == 1 { "" } else { "s" }) } else { String::new() }) };
        name(ui, e.x + 20., k.q, x - e.x - 130., &t, &sub);
        let v = r(e.x, e.y + k.bar, e.w, e.h - k.bar);
        if l.is_empty() { if !self.scanning { empty(ui, v, "No Pictures", if self.see == See::All { "Pictures in your Pictures folder show up here. Other folders can be added with the dots above." } else { "" }) } return }
        // ---- by month
        let n = ((v.w - 32.) / self.b.size).floor().max(2.);
        let c = (v.w - 32. - (n - 1.) * 4.) / n;
        let month = |t: i64| plans::when(t).format("%B %Y").to_string();
        let mut blocks: Vec<(String, usize, usize)> = vec![];
        for (i, s) in l.iter().enumerate() { let m = month(s.at); if blocks.last().map(|b| &b.0) != Some(&m) { blocks.push((m, i, i)) } blocks.last_mut().unwrap().2 = i + 1 }
        let hs: Vec<f32> = blocks.iter().map(|b| 42. + ((b.2 - b.1) as f32 / n).ceil() * (c + 4.)).collect();
        let tot = hs.iter().sum::<f32>() + 16.;
        let id = hid("ph-grid", 0);
        let off = ui.scroll_begin(id, v, tot);
        let mut y = v.y - off;
        for (b, h) in blocks.iter().zip(&hs) {
            let y0 = y;
            y += h;
            if y < v.y || y0 > v.bottom() { continue }
            ui.c.text(r(v.x + 18., y0 + 12., v.w, 26.), &crate::tongue::own(&b.0), F(17., BOLD), th.text, Al::L);
            for i in b.1..b.2 {
                let j = i - b.1;
                let q = r(v.x + 16. + (j as f32 % n) * (c + 4.), y0 + 42. + (j as f32 / n).floor() * (c + 4.), c, c);
                if q.bottom() < v.y || q.y > v.bottom() { continue }
                let s = &l[i];
                let px = self.thumb(s);
                match &px { Some(p) => ui.c.cover(p, q, 4.), None => ui.c.rr(q, 4., th.text.a(0.06)) }
                let o = ui.click(hid("ph-c", i), q);
                let on = self.picks.contains(&s.path);
                if s.film { ui.c.circle(q.cx(), q.cy(), 15., Col::BLACK.a(0.45)); ui.c.sym_w("*play", q.cx() + 1.2, q.cy(), 14., Col::WHITE, 1.6) }
                if self.b.love.contains(&s.path) { ui.c.sym_w("*heart", q.x + 15., q.bottom() - 14., 14., Col::WHITE, 2.) }
                if o.hover || on {
                    let m = R::center(q.right() - 15., q.y + 15., 24., 24.);
                    if on { ui.c.rr(q, 4., Col::WHITE.a(0.25)); ui.c.stroke(q.inset(1.), 4., 3., th.accent); ui.c.circle(m.cx(), m.cy(), 9.5, th.accent); ui.c.sym_w("check", m.cx(), m.cy(), 11., Col::WHITE, 3.4) } else { ui.c.circle(m.cx(), m.cy(), 9.5, Col::BLACK.a(0.25)); ui.c.ring(m.cx(), m.cy(), 9., 1.6, Col::WHITE) }
                    if ui.click(hid("ph-m", i), m).clicked { if on { self.picks.retain(|p| *p != s.path) } else { self.picks.push(s.path.clone()) } continue }
                }
                if o.right {
                    let g = if on { picks.clone() } else { s.path.clone() };
                    let mut m = vec![Item::new(if self.b.love.contains(&s.path) { "Remove from Favorites" } else { "Add to Favorites" }, todo("photos", &format!("love:{g}")))];
                    if !self.b.albums.is_empty() { m.push(Item::sub("Add to Album", self.b.albums.iter().map(|a| Item::new(&a.1, todo("photos", &format!("into:{},{g}", a.0)))).collect())) }
                    if let See::Album(i) = self.see { m.push(Item::new("Remove from Album", todo("photos", &format!("outof:{i},{g}")))) }
                    if !s.film { m.push(Item::new("Use as Wallpaper", todo("photos", &format!("wall:{}", s.path)))) }
                    m.push(Item::new("Show in Finder", Cmd::Finder(std::path::Path::new(&s.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())));
                    m.push(Item::sep());
                    m.push(Item::new("Move to Trash…", bin(&g.split('\t').map(String::from).collect::<Vec<_>>())));
                    here(ui, m)
                } else if o.clicked {
                    if ui.i.ctrl || !self.picks.is_empty() { if on { self.picks.retain(|p| *p != s.path) } else { self.picks.push(s.path.clone()) } } else if s.film { ui.cx.send(Cmd::App("movie".into(), s.path.clone())) } else { self.show(l.clone(), i) }
                }
            }
        }
        ui.scroll_end(id, v, tot);
        if ui.key(Key::Esc) { self.picks.clear() }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let Some((id, mut n)) = self.name.take() else { return false };
        let p = leaf(ui, k.q, 360., 144., if id == 0 { "New Album" } else { "Rename Album" });
        if ui.m.focus == 0 { ui.m.focus = hid("ph-n", 0); ui.m.caret = n.chars().count() }
        let go = ui.field(hid("ph-n", 0), r(p.x + 24., p.y + 52., p.w - 48., 30.), &mut n, "Name", F(13., REG), false).1;
        let ok = !n.trim().is_empty();
        match answer(ui, p, "Save", ok).or((go && ok).then_some(true)) {
            None => self.name = Some((id, n)),
            Some(true) => {
                // pictures that are selected go right into it
                if id == 0 { let i = super::id(); self.b.albums.push((i, n.trim().into(), std::mem::take(&mut self.picks))); self.see = See::Album(i) } else if let Some(l) = self.b.albums.iter_mut().find(|l| l.0 == id) { l.1 = n.trim().into() }
                self.keep()
            }
            _ => {}
        }
        self.name.is_some()
    }
}
fn bin(l: &[String]) -> Cmd {
    Cmd::Show(Popup::Alert(if l.len() == 1 { "Move this picture to the Trash?".into() } else { format!("Move {} pictures to the Trash?", l.len()) }, "They leave their folder, too. Until the Trash is emptied, they can be put back.".into(), "Move to Trash".into(), Box::new(todo("photos", &format!("trash:{}", l.join("\t"))))))
}
impl Photos {
    fn large(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let q = k.q;
        let mut o = self.open.take().unwrap();
        let file = std::path::Path::new(&o.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let editing = o.edit.is_some();
        if editing { ui.c.rect(r(q.x, q.y, q.w, q.h), if th.dark { rgb(0x161617) } else { rgb(0xe9eaec) }) }
        // ---- bar
        let mut x = q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let mut go = None;
        if let Some(l) = &mut o.edit {
            let w = 104.;
            if ui.button(hid("ph-save", 0), r(x - w, k.cy - 14., w, 28.), "Save a Copy", true) && *l != Look::default() { go = Some("save") }
            x -= w + 8.;
            if ui.button(hid("ph-no", 0), r(x - 74., k.cy - 14., 74., 28.), "Cancel", false) || ui.key(Key::Esc) { go = Some("cancel") }
            x -= 86.;
            if group(ui, &mut x, k.cy, "ph-e", &[("rotate-ccw", true), ("flip", true), ("undo-2", *l != Look::default())]).inspect(|i| match i { 0 => { l.turn = (l.turn + 3) % 4; l.crop = [0., 0., 1., 1.] } 1 => l.flip = !l.flip, _ => *l = Look::default() }).is_some() {}
        } else {
            let love = self.b.love.contains(&o.path);
            match group(ui, &mut x, k.cy, "ph-v", &[(if love { "*heart" } else { "heart" }, true), ("info", true), ("trash-2", true)]) {
                Some(0) => { if love { self.b.love.retain(|p| *p != o.path) } else { self.b.love.push(o.path.clone()) } self.keep() }
                Some(1) => o.info = !o.info,
                Some(2) => ui.cx.send(bin(std::slice::from_ref(&o.path))),
                _ => {}
            }
            if group(ui, &mut x, k.cy, "ph-ed", &[("wand", o.big.is_some())]).is_some() { (o.edit, o.zoom, o.pan) = (Some(Look::default()), 1., (0., 0.)) }
            if group(ui, &mut x, k.cy, "ph-zz", &[("minus", o.zoom > 1.01), ("plus", o.zoom < 7.9)]).inspect(|i| { o.zoom = (o.zoom * if *i == 0 { 0.7 } else { 1.45 }).clamp(1., 8.); if o.zoom < 1.02 { o.pan = (0., 0.) } }).is_some() {}
        }
        let mut tx = q.x + k.left + 14.;
        if !editing {
            if window::back(ui, hid("ph-back", 0), tx + 8., k.cy) || ui.key(Key::Esc) { go = Some("shut") }
            tx += 38.
        }
        let when = o.list.get(o.at).filter(|s| s.at > 0).map(|s| plans::when(s.at).format("%B %-d, %Y at %-I:%M %p").to_string()).unwrap_or_default();
        name(ui, tx, q, x - tx - 8., &file, &when);
        // ---- picture
        let side = if editing { 232. } else if o.info { 228. } else { 0. };
        let v = r(q.x, q.y + k.bar, q.w - side, q.h - k.bar);
        let pic = match (&o.big, &o.edit) {
            (Some(b), Some(l)) => {
                // while it is cropped the whole of it is there
                let want = Look { crop: if o.tab == 1 { [0., 0., 1., 1.] } else { l.crop }, ..*l };
                if o.made.as_ref().map(|m| m.0) != Some(want) {
                    let mut src = (**b).clone();
                    while src.width().max(src.height()) > 1700 { src = crate::gfx::halve(&src) }
                    if let Some(mut p) = cut(&src, &want) { tint(&mut p, &want); o.made = Some((want, Rc::new(p))) }
                }
                o.made.as_ref().map(|m| m.1.clone())
            }
            (b, _) => b.clone().or_else(|| o.list.get(o.at).and_then(|s| self.thumbs.get(&s.path).cloned().flatten())),
        };
        if let Some(p) = &pic {
            let a = v.inset(if editing { 26. } else { 0. });
            let (pw, ph) = (p.width() as f32, p.height() as f32);
            let fit = (a.w / pw).min(a.h / ph).min(if o.big.is_some() { 1.6 } else { 99. });
            if !editing && ui.i.wheel != 0. && v.has(ui.i.mouse) {
                let z = (o.zoom * (1. + ui.i.wheel * 0.16)).clamp(1., 8.);
                // what is under the pointer stays there
                let (mx, my) = (ui.i.mouse.0 - a.cx() - o.pan.0, ui.i.mouse.1 - a.cy() - o.pan.1);
                o.pan = (o.pan.0 - mx * (z / o.zoom - 1.), o.pan.1 - my * (z / o.zoom - 1.));
                o.zoom = z;
                if z <= 1.01 { o.pan = (0., 0.) }
            }
            let (w, h) = (pw * fit * o.zoom, ph * fit * o.zoom);
            let most = ((w - a.w).max(0.) / 2., (h - a.h).max(0.) / 2.);
            o.pan = (o.pan.0.clamp(-most.0, most.0), o.pan.1.clamp(-most.1, most.1));
            let b = R::center(a.cx() + o.pan.0, a.cy() + o.pan.1, w, h);
            let h_ = ui.click(hid("ph-big", 0), v);
            if !editing {
                if h_.dbl && ui.m.active == hid("ph-big", 0) { o.zoom = if o.zoom > 1.01 { 1. } else { 2.5 }; if o.zoom == 1. { o.pan = (0., 0.) } }
                if ui.m.active == hid("ph-big", 0) && ui.i.down { let s = o.hold.get_or_insert((ui.i.mouse, o.pan)); o.pan = (s.1 .0 + ui.i.mouse.0 - s.0 .0, s.1 .1 + ui.i.mouse.1 - s.0 .1) } else { o.hold = None }
            }
            ui.clip_push(v);
            ui.c.image(p, b, 1.);
            if let (Some(l), 1) = (&mut o.edit, o.tab) { crop(ui, b, l, &mut o.grip) }
            ui.clip_pop();
            // ---- arrows at the sides
            if !editing && o.zoom < 1.02 && v.has(ui.i.mouse) {
                for (d, s, x) in [(-1, "chevron-left", v.x + 30.), (1, "chevron-right", v.right() - 30.)] {
                    let i = o.at as i32 + d;
                    if i < 0 || i as usize >= o.list.len() { continue }
                    let b = R::center(x, v.cy(), 38., 38.);
                    let k = ui.click(hid(s, 3), b);
                    ui.c.circle(b.cx(), b.cy(), 18., Col::BLACK.a(if k.hover { 0.55 } else { 0.35 }));
                    ui.c.sym_w(s, b.cx(), b.cy(), 18., Col::WHITE, 2.4);
                    if k.clicked { go = Some(if d < 0 { "back" } else { "next" }) }
                }
            }
        } else { ui.c.text(v, if o.bad { "This picture can't be opened" } else { "Opening…" }, F(14., REG), th.text2, Al::C); }
        // ---- beside it
        if let Some(l) = &mut o.edit {
            let p = r(q.right() - side, v.y, side, v.h);
            ui.c.rect(r(p.x, p.y, 0.7, p.h), th.sep);
            if let Some(i) = ui.segmented(hid("ph-tab", 0), r(p.x + 16., p.y + 14., p.w - 32., 26.), &["Adjust", "Crop", "Filters"], o.tab, false) { o.tab = i }
            let mut y = p.y + 58.;
            match o.tab {
                0 => for (n, v) in [("Light", &mut l.light), ("Contrast", &mut l.contrast), ("Color", &mut l.color), ("Warmth", &mut l.warm)] {
                    ui.c.text(r(p.x + 18., y, 120., 18.), n, F(12.6, MED), th.text, Al::L);
                    ui.c.text(r(p.x + 18., y, p.w - 36., 18.), &format!("{:+.0}", *v * 100.), F(11.8, REG), if *v == 0. { th.text3 } else { th.text2 }, Al::Rt);
                    let mut t = (*v + 1.) / 2.;
                    let b = r(p.x + 18., y + 20., p.w - 36., 20.);
                    if ui.slider(hid(n, 91), b, &mut t) { *v = t * 2. - 1.; if v.abs() < 0.03 { *v = 0. } }
                    y += 52.
                },
                1 => {
                    ui.c.para(r(p.x + 18., y, p.w - 36., 17.), "Drag the corners, or choose a shape.", F(12.2, REG), th.text2, 17., 2, Al::L);
                    y += 46.;
                    let (pw, ph) = pic.as_ref().map_or((1., 1.), |p| (p.width() as f32, p.height() as f32));
                    for (i, (n, a)) in [("Free", 0.), ("Square", 1.), ("4 : 3", 4. / 3.), ("3 : 2", 1.5), ("16 : 9", 16. / 9.), ("9 : 16", 9. / 16.)].into_iter().enumerate() {
                        if ui.button(hid("ph-shape", i), r(p.x + 18. + (i % 2) as f32 * 100., y + (i / 2) as f32 * 36., 94., 28.), n, false) {
                            l.crop = if a == 0. { [0., 0., 1., 1.] } else { let k = pw / ph / a; if k > 1. { [0.5 - 0.5 / k, 0., 0.5 + 0.5 / k, 1.] } else { [0., 0.5 - 0.5 * k, 1., 0.5 + 0.5 * k] } }
                        }
                    }
                }
                _ => if let Some(b) = &o.big {
                    let mut s = (**b).clone();
                    while s.width() > 260 { s = crate::gfx::halve(&s) }
                    for (i, (n, _)) in FILTERS.iter().enumerate() {
                        let q = r(p.x + 18. + (i % 2) as f32 * 100., y + (i / 2) as f32 * 92., 94., 66.);
                        let mut t = s.clone();
                        tint(&mut t, &Look { filter: i as u8, ..Default::default() });
                        ui.c.cover(&Rc::new(t), q, 7.);
                        if l.filter == i as u8 { ui.c.stroke(q.inset(-2.), 9., 2.2, th.accent) }
                        ui.c.text(r(q.x, q.bottom() + 3., q.w, 17.), n, F(11.6, if l.filter == i as u8 { SEMI } else { REG }), th.text, Al::C);
                        if ui.click(hid("ph-f", i), q).clicked { l.filter = i as u8 }
                    }
                },
            }
        } else if o.info {
            let p = r(q.right() - side, v.y, side, v.h);
            ui.c.rect(p, if th.dark { rgb(0x242426) } else { rgb(0xf7f7f8) });
            ui.c.rect(r(p.x, p.y, 0.7, p.h), th.sep);
            let m = std::fs::metadata(&o.path).ok();
            let mut l = vec![("Name", file.clone())];
            if !when.is_empty() { l.push(("Taken", when.clone())) }
            if let Some(b) = &o.big { l.push(("Size", format!("{} × {}{}", b.width(), b.height(), if b.width().max(b.height()) >= 2600 { " or more" } else { "" }))) }
            if let Some(m) = m { l.push(("File", crate::plat::size_str(m.len()))) }
            l.push(("Folder", std::path::Path::new(&o.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()));
            let mut y = p.y + 18.;
            for (a, b) in l {
                ui.c.text(r(p.x + 18., y, p.w - 36., 15.), a, F(11., SEMI), th.text2, Al::L);
                y += 17. + ui.c.para(r(p.x + 18., y + 16., p.w - 36., 17.), &b, F(12.8, REG), th.text, 17., 4, Al::L) + 14.
            }
        }
        if ui.i.focused && !editing { if ui.key(Key::Left) { go = Some("back") } if ui.key(Key::Right) { go = Some("next") } }
        if self.note.1 > 0. {
            let w = measure(&self.note.0, F(12.6, MED)) + 32.;
            let b = R::center(v.cx(), v.bottom() - 34., w, 30.);
            ui.c.rr(b, 15., Col::BLACK.a(0.72));
            ui.c.text(b, &self.note.0, F(12.6, MED), Col::WHITE, Al::C);
        }
        self.open = Some(o);
        match go {
            Some("shut") => self.open = None,
            Some("back") => self.step(-1),
            Some("next") => self.step(1),
            Some("cancel") => { let o = self.open.as_mut().unwrap(); (o.edit, o.made) = (None, None) }
            Some("save") => self.export(),
            _ => {}
        }
    }
}
/// The frame around what stays, with its corners and sides to drag.
fn crop(ui: &mut Ui, b: R, l: &mut Look, grip: &mut Option<(u8, (f32, f32), [f32; 4])>) {
    let c = r(b.x + l.crop[0] * b.w, b.y + l.crop[1] * b.h, (l.crop[2] - l.crop[0]) * b.w, (l.crop[3] - l.crop[1]) * b.h);
    let m = ui.i.mouse;
    if ui.i.pressed && c.inset(-14.).has(m) {
        let near = |a: f32, b: f32| (a - b).abs() < 16.;
        let g = near(m.0, c.x) as u8 | (near(m.1, c.y) as u8) << 1 | (near(m.0, c.right()) as u8) << 2 | (near(m.1, c.bottom()) as u8) << 3;
        *grip = Some((if g == 0 { 16 } else { g }, m, l.crop))
    }
    if !ui.i.down { *grip = None }
    if let Some((g, at, s)) = *grip {
        let (dx, dy) = ((m.0 - at.0) / b.w, (m.1 - at.1) / b.h);
        const LEAST: f32 = 0.04;
        l.crop = if g == 16 { let (dx, dy) = (dx.clamp(-s[0], 1. - s[2]), dy.clamp(-s[1], 1. - s[3])); [s[0] + dx, s[1] + dy, s[2] + dx, s[3] + dy] } else {
            [if g & 1 > 0 { (s[0] + dx).clamp(0., s[2] - LEAST) } else { s[0] }, if g & 2 > 0 { (s[1] + dy).clamp(0., s[3] - LEAST) } else { s[1] }, if g & 4 > 0 { (s[2] + dx).clamp(s[0] + LEAST, 1.) } else { s[2] }, if g & 8 > 0 { (s[3] + dy).clamp(s[1] + LEAST, 1.) } else { s[3] }]
        }
    }
    let k = Col::BLACK.a(0.5);
    for q in [r(b.x, b.y, b.w, c.y - b.y), r(b.x, c.bottom(), b.w, b.bottom() - c.bottom()), r(b.x, c.y, c.x - b.x, c.h), r(c.right(), c.y, b.right() - c.right(), c.h)] { if q.w > 0. && q.h > 0. { ui.c.rect(q, k) } }
    for i in 1..3 { let t = i as f32 / 3.; ui.c.rect(r(c.x + c.w * t, c.y, 0.7, c.h), Col::WHITE.a(0.5)); ui.c.rect(r(c.x, c.y + c.h * t, c.w, 0.7), Col::WHITE.a(0.5)) }
    ui.c.stroke(c, 0., 1.2, Col::WHITE);
    for (x, y, sx, sy) in [(c.x, c.y, 1., 1.), (c.right(), c.y, -1., 1.), (c.x, c.bottom(), 1., -1.), (c.right(), c.bottom(), -1., -1.)] { ui.c.line(&[(x + sx * 18., y), (x, y), (x, y + sy * 18.)], 4., Col::WHITE) }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn px(w: u32, h: u32) -> Pixmap { let mut p = Pixmap::new(w, h).unwrap(); for (i, c) in p.data_mut().chunks_exact_mut(4).enumerate() { c.copy_from_slice(&[i as u8 * 10, 60, 90, 255]) } p }
    fn reds(p: &Pixmap) -> Vec<u8> { p.data().chunks_exact(4).map(|c| c[0] / 10).collect() }
    #[test]
    fn turns_and_cuts() {
        let p = px(3, 2); // 0 1 2 / 3 4 5
        let t = |turn, flip| reds(&cut(&p, &Look { turn, flip, ..Default::default() }).unwrap());
        assert_eq!((t(0, false), t(1, false), t(2, false), t(3, false)), (vec![0, 1, 2, 3, 4, 5], vec![3, 0, 4, 1, 5, 2], vec![5, 4, 3, 2, 1, 0], vec![2, 5, 1, 4, 0, 3]));
        assert_eq!(t(0, true), vec![2, 1, 0, 5, 4, 3]);
        let c = cut(&p, &Look { crop: [0.34, 0.5, 1., 1.], ..Default::default() }).unwrap();
        assert_eq!((c.width(), c.height(), reds(&c)), (2, 1, vec![4, 5]));
    }
    #[test]
    fn colors() {
        let mut p = px(4, 1);
        let was = p.data().to_vec();
        tint(&mut p, &Look::default());
        assert_eq!(p.data(), was);
        tint(&mut p, &Look { filter: 5, ..Default::default() });
        assert!(p.data().chunks_exact(4).all(|c| c[0] == c[1] && c[1] == c[2] && c[3] == 255));
    }
    #[test]
    fn dates_from_cameras() {
        assert_eq!(taken(b"xxExif\0\0II2026:07:04 18:05:09\0rest").map(|t| plans::when(t).to_string()).as_deref(), Some("2026-07-04 18:05:09"));
        assert_eq!(taken(b"0000:00:00 00:00:00 and nothing else here"), None);
    }
}
