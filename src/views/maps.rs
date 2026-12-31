//! Maps: the world from OpenStreetMap, in the colors of the desktop around it.
use super::window;
use crate::config::*;
use crate::gfx::*;
use crate::maps::*;
use crate::plat;
use crate::sys::*;
use crate::ui::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Level, column and row, as every web map counts them.
type At = (u32, u32, u32);
/// The deepest level the source has. Closer looks draw the same shapes larger.
const DEEP: u32 = 14;
struct Done {
    pic: Option<Arc<Pixmap>>,
    names: Arc<Vec<Name>>,
    used: Instant,
    /// Asked for with these colors and this size
    key: u64,
}
#[derive(Default)]
struct Store {
    ready: HashMap<At, Done>,
    want: Vec<(At, u64)>,
    busy: Vec<At>,
    failed: HashMap<At, Instant>,
    /// Where the source keeps its tiles today
    from: Option<String>,
    offline: bool,
    found: Option<Result<Vec<Place>, String>>,
    way: Option<Result<Route, String>>,
}
struct Work {
    s: Mutex<Store>,
    bell: Condvar,
    ink: Mutex<(Ink, u32)>,
    /// Goes up with every answer, so the window knows to draw again
    news: AtomicU64,
}
pub struct Maps {
    w: Arc<Work>,
    /// Center on the flat map, and how close
    at: (f64, f64),
    z: f64,
    /// Where it is gliding to
    goal: Option<((f64, f64), f64)>,
    pull: Option<((f32, f32), (f64, f64))>,
    moved: bool,
    query: String,
    asked: String,
    results: Vec<Place>,
    note: String,
    here: Option<Place>,
    /// Starting point while asking for the way
    start: Option<Place>,
    from: String,
    ways: bool,
    how: usize,
    way: Option<Route>,
    waiting: bool,
    seen: u64,
    picking_start: bool,
}
impl Drop for Maps {
    fn drop(&mut self) {
        // tells the helpers to go home
        self.w.ink.lock().unwrap().1 = 0;
        self.w.bell.notify_all()
    }
}
/// One question a second at most, which is what the volunteers who run these services ask for.
fn slowly(url: &str) -> Option<Vec<u8>> {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut l = LAST.lock().unwrap();
    if let Some(t) = *l {
        std::thread::sleep(Duration::from_millis(1100).saturating_sub(t.elapsed()))
    }
    *l = Some(Instant::now());
    drop(l);
    plat::ask(url, 8 << 20)
}
fn shelf(a: At) -> std::path::PathBuf {
    crate::config::dir().join("maps").join(format!("{}-{}-{}", a.0, a.1, a.2))
}
impl Work {
    fn tell(&self) {
        self.news.fetch_add(1, Relaxed);
        if let Some(w) = super::terminal::WAKE.get() {
            w()
        }
    }
    /// From the disk, or else from the network.
    fn tile(&self, a: At) -> Option<Vec<u8>> {
        let f = shelf(a);
        if let Ok(b) = std::fs::read(&f) {
            let old = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(true, |t| t > Duration::from_secs(30 * 86400));
            if !old {
                return Some(b);
            }
        }
        let from = self.s.lock().unwrap().from.clone();
        let from = match from {
            Some(f) => f,
            None => {
                let v: serde_json::Value = serde_json::from_slice(&plat::ask("https://tiles.openfreemap.org/planet", 1 << 20)?).ok()?;
                let t = v["tiles"][0].as_str().filter(|t| t.starts_with("https://tiles.openfreemap.org/"))?.to_string();
                self.s.lock().unwrap().from = Some(t.clone());
                t
            }
        };
        let b = plat::ask(&from.replace("{z}", &a.0.to_string()).replace("{x}", &a.1.to_string()).replace("{y}", &a.2.to_string()), 8 << 20)?;
        let _ = std::fs::create_dir_all(f.parent()?);
        let _ = std::fs::write(f, &b);
        Some(b)
    }
    fn run(self: Arc<Self>) {
        loop {
            let (a, key) = {
                let mut s = self.s.lock().unwrap();
                loop {
                    if self.ink.lock().unwrap().1 == 0 {
                        return;
                    }
                    if let Some((a, k)) = s.want.pop() {
                        if !s.busy.contains(&a) {
                            s.busy.push(a);
                            break (a, k);
                        }
                        continue;
                    }
                    s = self.bell.wait_timeout(s, Duration::from_secs(5)).unwrap().0
                }
            };
            let d = a.0.saturating_sub(DEEP);
            let n = 1 << d;
            let got = self.tile((a.0 - d, a.1 >> d, a.2 >> d));
            let ok = got.is_some();
            let t = got.and_then(|b| crate::maps::Tile::read(&b));
            let c = Cut { z: a.0, n, x: a.1 & (n - 1), y: a.2 & (n - 1) };
            let (ink, px) = *self.ink.lock().unwrap();
            let done = t.filter(|_| px > 0).map(|t| Done { pic: Some(Arc::new(draw(&t, c, &ink, px))), names: Arc::new(names(&t, c)), used: Instant::now(), key });
            let mut s = self.s.lock().unwrap();
            s.busy.retain(|x| *x != a);
            s.offline = !ok;
            match done {
                Some(d) => {
                    s.failed.remove(&a);
                    s.ready.insert(a, d);
                    if s.ready.len() > 48 {
                        let old = s.ready.iter().min_by_key(|x| x.1.used).map(|x| *x.0);
                        old.map(|o| s.ready.remove(&o));
                    }
                }
                None => {
                    s.failed.insert(a, Instant::now());
                }
            }
            drop(s);
            self.tell()
        }
    }
}
/// The colors in use, for the Customize page.
pub fn colors(ui: &Ui) -> [(&'static str, Col); 6] {
    let i = ink(ui);
    [("map_land", i.land), ("map_water", i.water), ("map_park", i.park), ("map_road", i.road), ("map_building", i.building), ("map_text", i.text)]
}
/// Every look has its own map.
fn ink(ui: &Ui) -> Ink {
    let th = &ui.cx.th;
    let c = |l: u32, d: u32| rgb(if th.dark { d } else { l });
    let mut i = match th.fam {
        Fam::Mac => Ink { land: c(0xf6f3ec, 0x2a2b2f), water: c(0xa6d6f4, 0x16344a), park: c(0xcdeabf, 0x2b4034), wood: c(0xc2e3b4, 0x273a30), town: c(0xeeeae1, 0x303136), sand: c(0xf5eacb, 0x3c382c), building: c(0xe5e0d5, 0x3a3b41), road: c(0xffffff, 0x4a4c53), edge: c(0xdad5ca, 0x222327), main: c(0xffe08c, 0x7a6a3c), main_edge: c(0xe8c060, 0x3c3522), rail: c(0xbab6ae, 0x55565c), border: c(0x9c90aa, 0x7a7488), text: c(0x38383a, 0xe6e6ea), halo: c(0xffffff, 0x1c1c1f) },
        Fam::Gnome => Ink { land: c(0xf6f5f4, 0x2b2a2e), water: c(0xb4d5f7, 0x1e3a58), park: c(0xcfeed0, 0x2a4234), wood: c(0xbfe6c4, 0x26392e), town: c(0xebe9e7, 0x323136), sand: c(0xf5e9c4, 0x3d3a2c), building: c(0xdeddda, 0x3d3c42), road: c(0xffffff, 0x504f56), edge: c(0xd4d2cf, 0x222125), main: c(0xf9e08a, 0x84703a), main_edge: c(0xe5c04e, 0x3a3422), rail: c(0xb5b3b0, 0x5a595f), border: c(0x9a7fb0, 0x8a78a0), text: c(0x2e2d30, 0xf0eff2), halo: c(0xffffff, 0x1d1d20) },
        Fam::Plasma if th.cin || th.mate => Ink { land: c(0xf4f5f0, 0x262a27), water: c(0xaed4e6, 0x1c3a44), park: c(0xc4e6b8, 0x2c4632), wood: c(0xb4dca8, 0x283e2c), town: c(0xe9ebe4, 0x2e322f), sand: c(0xf0e8c8, 0x3a3828), building: c(0xdcdfd6, 0x393e3a), road: c(0xffffff, 0x4a504b), edge: c(0xd0d4c8, 0x1e221f), main: c(0xf6dc84, 0x76703a), main_edge: c(0xdcb850, 0x343420), rail: c(0xb2b6ac, 0x545a55), border: c(0x8a9a80, 0x7a8a78), text: c(0x2c302c, 0xe6eae6), halo: c(0xffffff, 0x1a1d1b) },
        Fam::Plasma => Ink { land: c(0xf2f4f5, 0x23272b), water: c(0xa4d3f0, 0x17384c), park: c(0xc6e8c4, 0x27423a), wood: c(0xb6deb8, 0x233a34), town: c(0xe7eaec, 0x2a2f34), sand: c(0xf2e9c9, 0x3a382c), building: c(0xdadee1, 0x363c42), road: c(0xffffff, 0x49515a), edge: c(0xccd2d6, 0x1a1e22), main: c(0xfdd98a, 0x7d683a), main_edge: c(0xe4b452, 0x382f1e), rail: c(0xaeb5ba, 0x525a62), border: c(0x8a90b0, 0x7880a0), text: c(0x232629, 0xf0f2f4), halo: c(0xffffff, 0x181b1e) },
        _ => Ink { land: c(0xf3f3f3, 0x272727), water: c(0xaad4f5, 0x1a3650), park: c(0xcbe8c6, 0x2c4232), wood: c(0xbde0ba, 0x283a2c), town: c(0xe9e9e9, 0x2f2f2f), sand: c(0xf3eacc, 0x3b382c), building: c(0xdedede, 0x3a3a3a), road: c(0xffffff, 0x4d4d4d), edge: c(0xd2d2d2, 0x1f1f1f), main: c(0xffdc86, 0x7c6a3a), main_edge: c(0xe6b84e, 0x38311f), rail: c(0xb4b4b4, 0x565656), border: c(0x8f86a4, 0x7d7690), text: c(0x282828, 0xf0f0f0), halo: c(0xffffff, 0x1b1b1b) },
    };
    let own = |k: &str, v: &mut Col| {
        if let Some(c) = ui.cx.app_color(k) {
            *v = c.a(1.)
        }
    };
    own("map_land", &mut i.land);
    own("map_water", &mut i.water);
    own("map_park", &mut i.park);
    own("map_road", &mut i.road);
    own("map_building", &mut i.building);
    own("map_text", &mut i.text);
    if ui.cx.app_color("map_land").is_some() {
        // shades that belong to the land follow it
        i.town = i.land.mix(i.building, 0.4);
        i.edge = i.land.mix(i.text, 0.16);
        i.halo = i.land
    }
    if ui.cx.app_color("map_park").is_some() {
        i.wood = i.park.mix(i.text, 0.05)
    }
    i
}
impl Maps {
    pub const SIZE: (f32, f32) = (1020., 660.);
    pub fn new(q: &str) -> Maps {
        let w = Arc::new(Work { s: Default::default(), bell: Condvar::new(), ink: Mutex::new((blank_ink(), 1)), news: AtomicU64::new(1) });
        for _ in 0..3 {
            let w = w.clone();
            std::thread::spawn(move || w.run());
        }
        // where the last look ended, or the whole world
        let last = std::fs::read_to_string(crate::config::dir().join("maps").join("last")).ok().and_then(|s| {
            let v: Vec<f64> = s.split(' ').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3 && v.iter().all(|x| x.is_finite())).then(|| ((v[0].clamp(0., 1.), v[1].clamp(0., 1.)), v[2].clamp(1., 19.)))
        });
        let (at, z) = last.unwrap_or((flat(10., 30.), 2.));
        let mut m = Maps { w, at, z, goal: None, pull: None, moved: false, query: q.into(), asked: String::new(), results: vec![], note: String::new(), here: None, start: None, from: String::new(), ways: false, how: 0, way: None, waiting: false, seen: 0, picking_start: false };
        if !q.is_empty() {
            m.search(q.into())
        }
        m
    }
    pub fn fresh(&self) -> bool {
        self.w.news.load(Relaxed) != self.seen
    }
    fn search(&mut self, q: String) {
        let q = q.trim().to_string();
        if q.is_empty() || self.waiting {
            return;
        }
        self.asked = q.clone();
        self.waiting = true;
        self.note.clear();
        let w = self.w.clone();
        std::thread::spawn(move || {
            let r = slowly(&format!("https://nominatim.openstreetmap.org/search?format=jsonv2&limit=8&q={}", encode(&q)));
            let r = r.map(|b| places(&String::from_utf8_lossy(&b))).ok_or("No answer. Check your internet connection.".to_string());
            w.s.lock().unwrap().found = Some(r);
            w.tell()
        });
    }
    fn find_way(&mut self) {
        let (Some(a), Some(b)) = (&self.start, &self.here) else { return };
        let (n, p) = [("car", "driving"), ("foot", "foot"), ("bike", "bike")][self.how];
        let u = format!("https://routing.openstreetmap.de/routed-{n}/route/v1/{p}/{:.6},{:.6};{:.6},{:.6}?overview=full&geometries=geojson&steps=true", a.at.0, a.at.1, b.at.0, b.at.1);
        self.waiting = true;
        self.way = None;
        let w = self.w.clone();
        std::thread::spawn(move || {
            let r = slowly(&u).and_then(|b| route(&String::from_utf8_lossy(&b))).ok_or("No way was found between these places.".to_string());
            w.s.lock().unwrap().way = Some(r);
            w.tell()
        });
    }
    fn go(&mut self, p: &Place) {
        self.goal = Some((flat(p.at.0, p.at.1), p.zoom))
    }
    /// Everything between these points, with room around it.
    fn show_all(&mut self, l: &[(f64, f64)], v: R) {
        let p: Vec<_> = l.iter().map(|p| flat(p.0, p.1)).collect();
        let b = |f: fn(&(f64, f64)) -> f64| (p.iter().map(f).fold(f64::MAX, f64::min), p.iter().map(f).fold(f64::MIN, f64::max));
        let (x, y) = (b(|p| p.0), b(|p| p.1));
        let z = ((v.w as f64 - 420.).max(200.) / 256. / (x.1 - x.0).max(1e-7)).log2().min(((v.h as f64 - 120.).max(150.) / 256. / (y.1 - y.0).max(1e-7)).log2());
        self.goal = Some((((x.0 + x.1) / 2., (y.0 + y.1) / 2.), z.clamp(1.5, 17.)))
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        self.seen = self.w.news.load(Relaxed);
        let ink = ink(ui);
        let q = window::begin(ui, w, h, ui.i.focused, ink.land);
        let (lr, rr) = ui.button_room(true);
        // ---- answers that arrived
        let (found, way, offline) = {
            let mut s = self.w.s.lock().unwrap();
            (s.found.take(), s.way.take(), s.offline)
        };
        if let Some(r) = found {
            self.waiting = false;
            match r {
                Ok(l) if l.is_empty() => {
                    self.note = format!("Nothing found for “{}”", self.asked);
                    self.results.clear()
                }
                Ok(l) => {
                    if let [one] = &l[..] {
                        let one = one.clone();
                        self.pick(one)
                    } else {
                        self.results = l
                    }
                }
                Err(e) => self.note = e,
            }
        }
        if let Some(r) = way {
            self.waiting = false;
            match r {
                Ok(r) => {
                    self.show_all(&r.line, q);
                    self.way = Some(r)
                }
                Err(e) => self.note = e,
            }
        }
        // ---- moving
        let side = r(q.x + 12., q.y + if th.fam == Fam::Mac { 12. } else { 46. }, 300., 0.);
        let v = if th.fam == Fam::Mac { q } else { r(q.x, q.y + 36., q.w, q.h - 36.) };
        let world = |z: f64| 256. * z.exp2();
        let over = v.has(ui.i.mouse) && !r(side.x, q.y, side.w + 12., 10_000.).has(ui.i.mouse);
        if over && ui.i.wheel != 0. {
            // what is under the pointer stays there
            let (dx, dy) = ((ui.i.mouse.0 - v.cx()) as f64, (ui.i.mouse.1 - v.cy()) as f64);
            let p = (self.at.0 + dx / world(self.z), self.at.1 + dy / world(self.z));
            let z = (self.goal.map_or(self.z, |g| g.1) + ui.i.wheel as f64 / 110.).clamp(1.5, 19.);
            self.goal = Some(((p.0 - dx / world(z), p.1 - dy / world(z)), z))
        }
        if ui.i.pressed && over && ui.m.active == 0 {
            self.pull = Some((ui.i.mouse, self.at));
            self.moved = false;
            self.goal = None
        }
        if let Some((m, a)) = self.pull {
            let d = (ui.i.mouse.0 - m.0, ui.i.mouse.1 - m.1);
            self.moved |= d.0.abs() + d.1.abs() > 4.;
            self.at = (a.0 - d.0 as f64 / world(self.z), a.1 - d.1 as f64 / world(self.z));
            if !ui.i.down {
                self.pull = None
            }
        }
        if let Some((a, z)) = self.goal {
            let k = if ui.cx.cfg.calm() { 1. } else { 1. - (-(ui.dt as f64) * 9.).exp() };
            // keeping the goal's point still while zooming looks better than sliding
            let nz = self.z + (z - self.z) * k;
            self.at.0 += (a.0 - self.at.0) * (1. - ((1. - k) * world(self.z) / world(nz)).min(1.));
            self.at.1 += (a.1 - self.at.1) * (1. - ((1. - k) * world(self.z) / world(nz)).min(1.));
            self.z = nz;
            if (z - self.z).abs() < 0.003 && ((a.0 - self.at.0).abs() + (a.1 - self.at.1).abs()) * world(self.z) < 0.4 {
                (self.at, self.z) = (a, z);
                self.goal = None
            }
            ui.m.animating = true
        }
        self.at.0 = self.at.0.rem_euclid(1.);
        self.at.1 = self.at.1.clamp(0., 1.);
        // ---- the picture
        let px = (512. * ui.c.s.max(1.)).round().min(1024.) as u32;
        *self.w.ink.lock().unwrap() = (ink, px);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{ink:?}{px}").hash(&mut h);
            h.finish()
        };
        let tz = ((self.z + 0.35).floor() as u32).clamp(1, 18);
        let n = 1i64 << tz;
        let ts = (world(self.z) / n as f64) as f32;
        let put = |p: (f64, f64), me: &Maps| {
            let mut dx = p.0 - me.at.0;
            // the shorter way around the world
            dx -= dx.round();
            (v.cx() + (dx * world(me.z)) as f32, v.cy() + ((p.1 - me.at.1) * world(me.z)) as f32)
        };
        ui.clip_push(v);
        ui.c.rect(v, ink.land);
        let (cx, cy) = (self.at.0 * n as f64, self.at.1 * n as f64);
        let (hw, hh) = ((v.w / ts / 2.) as f64, (v.h / ts / 2.) as f64);
        let mut list = vec![];
        for y in (cy - hh).floor() as i64..=(cy + hh).floor() as i64 {
            if y < 0 || y >= n {
                continue;
            }
            for x in (cx - hw).floor() as i64..=(cx + hw).floor() as i64 {
                let b = r(v.cx() + (x as f64 - cx) as f32 * ts, v.cy() + (y as f64 - cy) as f32 * ts, ts, ts);
                list.push(((tz, x.rem_euclid(n) as u32, y as u32), b))
            }
        }
        // the middle first
        list.sort_by(|a, b| ((a.1.cx() - v.cx()).hypot(a.1.cy() - v.cy())).total_cmp(&(b.1.cx() - v.cx()).hypot(b.1.cy() - v.cy())));
        let mut marks: Vec<(Name, (f32, f32))> = vec![];
        {
            let mut s = self.w.s.lock().unwrap();
            s.want.clear();
            let mut missing = false;
            for (a, b) in &list {
                let ok = match s.ready.get_mut(a) {
                    Some(d) => {
                        d.used = Instant::now();
                        if let Some(p) = &d.pic {
                            // half a pixel over, so that no seam shows
                            ui.c.image(p, r(b.x, b.y, b.w + 0.6, b.h + 0.6), 1.)
                        }
                        marks.extend(d.names.iter().map(|n| (n.clone(), (b.x + n.at.0 * b.w, b.y + n.at.1 * b.h))));
                        d.key == key
                    }
                    None => {
                        // a coarser one stands in until it arrives
                        for up in 1..=5u32 {
                            if up >= a.0 {
                                break;
                            }
                            let p = (a.0 - up, a.1 >> up, a.2 >> up);
                            if let Some(d) = s.ready.get(&p) {
                                let k = (1u32 << up) as f32;
                                let o = ((a.1 & ((1 << up) - 1)) as f32, (a.2 & ((1 << up) - 1)) as f32);
                                if let Some(pic) = &d.pic {
                                    ui.c.push(*b, 1.);
                                    ui.c.image(pic, r(b.x - o.0 * b.w, b.y - o.1 * b.h, b.w * k, b.h * k), 1.);
                                    ui.c.pop()
                                }
                                break;
                            }
                        }
                        false
                    }
                };
                if !ok && !s.busy.contains(a) && s.failed.get(a).map_or(true, |t| t.elapsed() > Duration::from_secs(8)) {
                    s.want.insert(0, (*a, key));
                    missing = true
                }
            }
            if missing {
                self.w.bell.notify_all()
            }
        }
        // ---- the way
        if let Some(w) = &self.way {
            let l: Vec<_> = w.line.iter().map(|p| put(flat(p.0, p.1), self)).collect();
            // points closer than a pixel add nothing
            let mut thin: Vec<(f32, f32)> = vec![];
            for p in &l {
                if thin.last().map_or(true, |t| (t.0 - p.0).abs() + (t.1 - p.1).abs() > 1.5) {
                    thin.push(*p)
                }
            }
            if thin.len() > 1 {
                ui.c.line(&thin, 8., th.accent.mix(Col::BLACK, 0.3));
                ui.c.line(&thin, 5.4, th.accent)
            }
        }
        // ---- names, important ones first, none on top of another
        marks.sort_by_key(|m| (m.0.kind, m.0.rank));
        let mut taken: Vec<R> = vec![];
        let mut said: Vec<String> = vec![];
        for (m, p) in marks {
            if taken.len() > 90 || said.contains(&m.text) && m.kind != Kind::Road {
                continue;
            }
            let (size, wt, op) = match m.kind {
                Kind::Country => (13.5, SEMI, 0.85),
                Kind::State => (11.5, MED, 0.55),
                Kind::City => (if m.rank < 6 { 15. } else { 13. }, SEMI, 1.),
                Kind::Town => (12., MED, 0.9),
                Kind::Suburb => (11.5, MED, 0.65),
                Kind::Water => (11.5, MED, 1.),
                Kind::Road => (10.5, MED, 0.8),
                Kind::Poi => (11., MED, 0.85),
            };
            let f = F(size, wt);
            let t = if m.kind == Kind::Country { m.text.to_uppercase() } else { m.text.clone() };
            let w = measure(&t, f);
            let dot = matches!(m.kind, Kind::Poi);
            let b = r(p.0 - w / 2. - 3., p.1 - size * 0.7 + if dot { 11. } else { 0. }, w + 6., size * 1.4);
            if !v.has((b.x, b.y)) && !v.has((b.right(), b.bottom())) || taken.iter().any(|t| b.x < t.right() + 6. && t.x < b.right() + 6. && b.y < t.bottom() + 3. && t.y < b.bottom() + 3.) {
                continue;
            }
            let c = match m.kind {
                Kind::Water => ink.water.mix(if th.dark { Col::WHITE } else { rgb(0x0a4a80) }, 0.6),
                _ => ink.text.mix(ink.land, 1. - op),
            };
            let y = b.cy() + size * 0.364;
            for (dx, dy) in [(-1.2, 0.), (1.2, 0.), (0., -1.2), (0., 1.2)] {
                ui.c.text_at(b.x + 3. + dx, y + dy, &t, f, ink.halo.a(0.55))
            }
            ui.c.text_at(b.x + 3., y, &t, f, c);
            if dot {
                ui.c.circle(p.0, p.1, 4.6, ink.halo);
                ui.c.circle(p.0, p.1, 3.4, th.accent)
            }
            taken.push(b);
            said.push(m.text)
        }
        // ---- pins
        let pin = |ui: &mut Ui, p: (f32, f32), c: Col| {
            ui.c.circle(p.0, p.1 + 1., 3.5, Col::BLACK.a(0.3));
            ui.c.poly(&[(p.0 - 7.5, p.1 - 17.), (p.0 + 7.5, p.1 - 17.), (p.0, p.1)], c);
            ui.c.circle(p.0, p.1 - 22., 11., c);
            ui.c.circle(p.0, p.1 - 22., 4.4, Col::WHITE)
        };
        if let Some(p) = &self.start {
            pin(ui, put(flat(p.at.0, p.at.1), self), rgb(0x30a552))
        }
        if let Some(p) = &self.here {
            pin(ui, put(flat(p.at.0, p.at.1), self), rgb(0xe5383b))
        }
        if offline && list.iter().all(|a| !self.w.s.lock().unwrap().ready.contains_key(&a.0)) {
            ui.c.text(r(v.x, v.cy() - 12., v.w, 24.), "The map can't be reached. Check your internet connection.", F(14., MED), ink.text.a(0.7), Al::C);
        }
        // ---- thanks to whoever made this possible
        let t = "© OpenStreetMap contributors  ·  OpenFreeMap  ·  OpenMapTiles";
        let tw = measure(t, F(10.5, REG));
        let b = r(v.right() - tw - 22., v.bottom() - 24., tw + 14., 18.);
        ui.c.rr(b, 5., ink.halo.a(0.72));
        ui.c.text(b, t, F(10.5, REG), ink.text.a(0.75), Al::C);
        if ui.click(hid("mthanks", 0), b).clicked {
            ui.cx.send(Cmd::Uri("https://www.openstreetmap.org/fixthemap".into()))
        }
        // ---- closer and farther
        let z = r(v.right() - 50., v.bottom() - 112., 36., 72.);
        self.plate(ui, z, th.ctl_r.min(12.));
        for (i, s) in ["plus", "minus"].iter().enumerate() {
            if ui.tool(hid(s, 88), r(z.x + 2., z.y + 2. + 34. * i as f32, 32., 33.), s, false, false).clicked {
                let (a, was) = self.goal.unwrap_or((self.at, self.z));
                self.goal = Some((a, (was + 1. - 2. * i as f64).clamp(1.5, 19.)))
            }
        }
        ui.clip_pop();
        // ---- title bar of the looks that have one
        if th.fam != Fam::Mac {
            let tb = r(q.x, q.y, q.w, 36.);
            window::bar(ui, tb);
            ui.c.rect(r(q.x, tb.bottom() - 0.7, q.w, 0.7), th.sep);
            ui.c.text(r(q.x + lr.max(14.), q.y, 200., 36.), "Maps", F(13., SEMI), th.text, Al::L);
        }
        let _ = rr;
        self.panel(ui, side, q, lr);
        let out = ui.buttons(q, q.y + if th.fam == Fam::Mac { 34. } else { 16. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, if th.fam == Fam::Mac { 46. } else { 36. }).has(ui.i.mouse) && (th.fam != Fam::Mac || ui.i.mouse.0 < side.right()) {
            self.pull = None;
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.key(Key::Cmd('w')) || out == 1 {
            let _ = std::fs::create_dir_all(crate::config::dir().join("maps"));
            let _ = std::fs::write(crate::config::dir().join("maps").join("last"), format!("{} {} {}", self.at.0, self.at.1, self.z));
            return 1;
        }
        out
    }
    fn pick(&mut self, p: Place) {
        self.results.clear();
        self.note.clear();
        self.way = None;
        if std::mem::take(&mut self.picking_start) {
            self.from = p.name.clone();
            self.start = Some(p);
            self.find_way()
        } else {
            self.query = p.name.clone();
            self.go(&p);
            self.here = Some(p);
            if self.ways && self.start.is_some() {
                self.find_way()
            }
        }
    }
    fn plate(&self, ui: &mut Ui, q: R, rad: f32) {
        let th = ui.cx.th.clone();
        ui.c.shadow(q, rad, 16., 4., Col::BLACK.a(if th.dark { 0.5 } else { 0.22 }));
        ui.c.rr(q, rad, if th.dark { th.win_alt.a(0.96) } else { th.win.a(0.96) });
        ui.c.stroke(q, rad, 0.7, th.text.a(0.14))
    }
    /// The card on the left: search, what was found, and the way there.
    fn panel(&mut self, ui: &mut Ui, at: R, q: R, lr: f32) {
        let th = ui.cx.th.clone();
        let mac = th.fam == Fam::Mac;
        let head = if mac { 44. } else { 0. };
        let miles = matches!(ui.cx.cfg.region.as_str(), "US" | "GB");
        let rows = self.results.len() as f32 * 48.;
        let steps = self.way.as_ref().map_or(0., |w| 70. + w.steps.len() as f32 * 40.);
        let body = if !self.results.is_empty() { rows + 6. } else if self.ways { 92. + steps } else if self.here.is_some() { 112. } else { 0. };
        let note = if self.waiting || !self.note.is_empty() { 30. } else { 0. };
        let full = (head + 48. + if self.ways { 40. } else { 0. } + body + note).min(q.bottom() - at.y - 12.);
        let p = r(at.x, at.y, at.w, full);
        self.plate(ui, p, if mac && th.liquid { 20. } else { th.panel_r.min(12.) });
        let _ = lr;
        let mut y = p.y + head + 8.;
        let rad = th.ctl_r.min(if th.liquid { 16. } else { 8. });
        let field = |ui: &mut Ui, y: f32, id: &str, s: &mut String, hint: &str, sym: &str| -> bool {
            let b = r(p.x + 10., y, p.w - 20., 32.);
            ui.c.rr(b, rad, th.ctl);
            ui.c.sym_w(sym, b.x + 17., b.cy(), 14., th.text2, 2.3);
            ui.field(hid(id, 0), r(b.x + 24., b.y, b.w - 30., b.h), s, hint, F(13., REG), true).1
        };
        let mut ask = None;
        if self.ways {
            let mut s = std::mem::take(&mut self.from);
            if field(ui, y, "mfrom", &mut s, "Start", "circle-dot") {
                self.picking_start = true;
                ask = Some(s.clone())
            }
            self.from = s;
            y += 40.
        }
        let mut s = std::mem::take(&mut self.query);
        if field(ui, y, "msearch", &mut s, "Search for a place or address", if self.ways { "map-pin" } else { "search" }) {
            self.picking_start = false;
            ask = Some(s.clone())
        }
        self.query = s;
        if let Some(a) = ask {
            self.results.clear();
            self.search(a)
        }
        y += 40.;
        if note > 0. {
            ui.c.text(r(p.x + 16., y, p.w - 32., 24.), if self.waiting { "Looking…" } else { &self.note }, F(12.5, REG), th.text2, Al::L);
            y += 30.
        }
        let v = r(p.x, y, p.w, p.bottom() - y);
        if !self.results.is_empty() {
            let id = hid("mres", 0);
            let off = ui.scroll_begin(id, v, rows + 6.);
            let mut hit = None;
            for (i, x) in self.results.iter().enumerate() {
                let b = r(p.x + 6., y + i as f32 * 48. - off, p.w - 12., 46.);
                let e = ui.click(hid("mhit", i), b);
                if e.hover {
                    ui.c.rr(b, th.item_r.min(9.), th.hover)
                }
                ui.c.circle(b.x + 22., b.cy(), 13., th.accent);
                ui.c.sym_w("map-pin", b.x + 22., b.cy(), 14., Col::WHITE, 2.2);
                ui.c.text(r(b.x + 44., b.y + 6., b.w - 52., 18.), &crate::tongue::own(&x.name), F(13., SEMI), th.text, Al::L);
                ui.c.text(r(b.x + 44., b.y + 23., b.w - 52., 16.), &crate::tongue::own(&x.sub), F(11.5, REG), th.text2, Al::L);
                if e.clicked {
                    hit = Some(x.clone())
                }
            }
            ui.scroll_end(id, v, rows + 6.);
            if let Some(x) = hit {
                self.pick(x)
            }
            return;
        }
        if self.ways {
            if let Some(i) = ui.segmented(hid("mhow", 0), r(p.x + 10., y, p.w - 20., 28.), &["Drive", "Walk", "Cycle"], self.how, false) {
                self.how = i;
                self.find_way()
            }
            y += 40.;
            if ui.button(hid("mback", 0), r(p.x + 10., y, p.w - 20., 28.), "Close Directions", false) {
                self.ways = false;
                self.way = None;
                self.start = None;
                return;
            }
            y += 42.;
            let Some(w) = self.way.clone() else { return };
            ui.c.text(r(p.x + 16., y, 200., 30.), &long(w.seconds), F(21., SEMI), th.text, Al::L);
            ui.c.text(r(p.x + 16., y + 28., 200., 18.), &far(w.meters, miles), F(12.5, REG), th.text2, Al::L);
            y += 56.;
            let v = r(p.x, y, p.w, p.bottom() - y - 4.);
            let id = hid("msteps", 0);
            let tot = w.steps.len() as f32 * 40. + 4.;
            let off = ui.scroll_begin(id, v, tot);
            for (i, (t, d)) in w.steps.iter().enumerate() {
                let b = r(p.x + 16., y + i as f32 * 40. - off, p.w - 32., 40.);
                if b.bottom() < v.y || b.y > v.bottom() {
                    continue;
                }
                ui.c.text(r(b.x, b.y + 4., b.w, 17.), t, F(12.5, MED), th.text, Al::L);
                if *d > 0. {
                    ui.c.text(r(b.x, b.y + 21., b.w, 15.), &far(*d, miles), F(11., REG), th.text2, Al::L);
                }
                ui.c.rect(r(b.x, b.bottom() - 0.6, b.w, 0.6), th.text.a(0.08))
            }
            ui.scroll_end(id, v, tot);
        } else if let Some(x) = self.here.clone() {
            ui.c.text(r(p.x + 16., y, p.w - 32., 22.), &crate::tongue::own(&x.name), F(16., SEMI), th.text, Al::L);
            ui.c.para(r(p.x + 16., y + 23., p.w - 32., 16.), &crate::tongue::own(&x.sub), F(12., REG), th.text2, 15., 2, Al::L);
            let bw = (p.w - 28.) / 2.;
            if ui.button(hid("mway", 0), r(p.x + 10., y + 62., bw, 30.), "Directions", true) {
                self.ways = true;
                ui.m.focus = hid("mfrom", 0)
            }
            if ui.button(hid("mcopy", 0), r(p.x + 18. + bw, y + 62., bw, 30.), "Copy Address", false) {
                plat::set_clip_text(&format!("{}, {}", x.name, x.sub))
            }
        }
    }
}
/// Only until the first picture sets the real colors.
fn blank_ink() -> Ink {
    let c = Col::WHITE;
    Ink { land: c, water: c, park: c, wood: c, town: c, sand: c, building: c, road: c, edge: c, main: c, main_edge: c, rail: c, border: c, text: c, halo: c }
}
impl Maps {
    /// For pictures: a place that was found, or the way to one.
    pub fn demo(&mut self, place: bool) {
        let at = |x: f64, y: f64| globe(self.at.0 + x / 16384., self.at.1 + y / 16384.);
        self.here = Some(Place { name: "Lakeside Park".into(), sub: "Shore Road, Lake District".into(), at: at(0.05, 0.06), zoom: 16. });
        self.query = "Lakeside Park".into();
        if !place {
            self.start = Some(Place { name: "Station".into(), sub: String::new(), at: at(-0.4, -0.35), zoom: 16. });
            self.from = "Station".into();
            self.ways = true;
            self.way = Some(Route { line: [(-0.4, -0.35), (-0.2, -0.3), (-0.16, 0.), (0.05, 0.06)].iter().map(|p| at(p.0, p.1)).collect(), meters: 1840., seconds: 340., steps: vec![("Start on Station Road".into(), 420.), ("Turn left onto High Street".into(), 910.), ("At the roundabout, take exit 2 onto Shore Road".into(), 510.), ("You have arrived".into(), 0.)] })
        }
    }
}
/// For pictures without a network: a window that already has these tiles.
pub fn staged(tiles: &[(At, &[u8])], at: (f64, f64), z: f64) -> Maps {
    let mut m = Maps::new("");
    m.at = at;
    m.z = z;
    let _ = std::fs::create_dir_all(crate::config::dir().join("maps"));
    for (a, b) in tiles {
        let _ = std::fs::write(shelf(*a), b);
    }
    m
}
