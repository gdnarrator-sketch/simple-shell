//! App and file icons. Built-in artwork is original and drawn in code; everything else
//! comes from Windows and is seated on a rounded tile so the Dock reads as one set.
use crate::config::{Fam, IconStyle};
use crate::gfx::*;
use crate::plat;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// Pictures kept under a budget: the ones unused for longest go first, never one that is on screen.
struct Shelf<K> {
    map: HashMap<K, (Rc<Pixmap>, u64)>,
    bytes: usize,
    tick: u64,
    max: usize,
}
impl<K: std::hash::Hash + Eq + Clone> Shelf<K> {
    fn new(max: usize) -> Self {
        Shelf { map: HashMap::new(), bytes: 0, tick: 0, max }
    }
    fn get(&mut self, k: &K) -> Option<Rc<Pixmap>> {
        self.tick += 1;
        let v = self.map.get_mut(k)?;
        v.1 = self.tick;
        Some(v.0.clone())
    }
    fn put(&mut self, k: K, p: Rc<Pixmap>) {
        self.tick += 1;
        self.bytes += p.data().len();
        if let Some(o) = self.map.insert(k, (p, self.tick)) {
            self.bytes -= o.0.data().len()
        }
        if self.bytes > self.max {
            let mut v: Vec<(u64, K)> = self.map.iter().filter(|(_, v)| Rc::strong_count(&v.0) == 1 && v.1 + 24 < self.tick).map(|(k, v)| (v.1, k.clone())).collect();
            v.sort_by_key(|v| v.0);
            for (_, k) in v {
                if self.bytes < self.max * 3 / 4 {
                    break;
                }
                self.drop(&k)
            }
        }
    }
    fn drop(&mut self, k: &K) {
        if let Some(o) = self.map.remove(k) {
            self.bytes -= o.0.data().len()
        }
    }
    fn clear(&mut self) {
        self.map.clear();
        self.bytes = 0
    }
}
/// An app's icon as it came, compressed: a tenth of its size, or less.
type Packed = Option<Rc<Vec<u8>>>;

pub struct IconStore {
    raw: HashMap<String, Packed>,
    /// Icons unpacked lately
    open: Shelf<String>,
    masters: Shelf<(String, u32, u8, bool)>,
    pending: HashSet<String>,
    tx: mpsc::Sender<String>,
    rx: mpsc::Receiver<(String, Option<Vec<u8>>)>,
    pub fam: Fam,
    /// Uses the shell's own app artwork in every style, for pictures taken away from Windows
    pub own: bool,
}
const SIZES: [u32; 8] = [24, 32, 48, 64, 96, 128, 192, 256];

/// Windows' own apps that get matching artwork: (name, drawing)
const ART: &[(&str, &str)] = &[
    ("calculator", "calc"),
    ("notepad", "notes"),
    ("sticky notes", "notes"),
    ("terminal", "term"),
    ("windows powershell", "term"),
    ("command prompt", "term"),
    ("photos", "photos"),
    ("camera", "camera"),
    ("clock", "clock"),
    ("calendar", "calendar"),
    ("mail", "mail"),
    ("outlook", "mail"),
    ("outlook (new)", "mail"),
    ("maps", "maps"),
    ("weather", "weather"),
    ("media player", "music"),
    ("groove music", "music"),
    ("movies & tv", "video"),
    ("microsoft store", "store"),
    ("paint", "paint"),
    ("snipping tool", "snip"),
    ("task manager", "sysmon"),
    ("sound recorder", "voice"),
    ("voice recorder", "voice"),
    ("control panel", "settings"),
    ("get help", "help"),
];
fn art_for(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    ART.iter().find(|t| t.0 == n).map(|t| t.1)
}

impl IconStore {
    /// Takes on the icon shapes of a style.
    pub fn suit(&mut self, th: &crate::theme::Theme) {
        self.fam = th.fam;
        SET.store(if th.cin { 1 } else if th.mate { 2 } else { 0 }, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> IconStore {
        let (tx, jr) = mpsc::channel::<String>();
        let (rt, rx) = mpsc::channel();
        let jr = Arc::new(Mutex::new(jr));
        let wake = Arc::new(wake);
        for _ in 0..3 {
            let (jr, rt, wake) = (jr.clone(), rt.clone(), wake.clone());
            std::thread::spawn(move || loop {
                let Ok(p) = jr.lock().unwrap().recv() else { break };
                let img = if let Some(f) = p.strip_prefix("thumb:") { thumb(f) } else { plat::icon(&p, 256) };
                let img = img.and_then(|i| pack(&i));
                if rt.send((p, img)).is_err() {
                    break;
                }
                wake();
            });
        }
        IconStore { raw: HashMap::new(), open: Shelf::new(8 << 20), masters: Shelf::new(16 << 20), pending: HashSet::new(), tx, rx, fam: Fam::Mac, own: false }
    }
    /// Collects finished loads; true when something new arrived.
    pub fn pump(&mut self) -> bool {
        let mut any = false;
        while let Ok((k, v)) = self.rx.try_recv() {
            self.pending.remove(&k);
            let old: Vec<_> = self.masters.map.keys().filter(|m| m.0 == k).cloned().collect();
            old.iter().for_each(|m| self.masters.drop(m));
            self.open.drop(&k);
            self.raw.insert(k, v.map(Rc::new));
            any = true;
        }
        any
    }
    pub fn raw(&mut self, path: &str) -> Option<Rc<Pixmap>> {
        if let Some(p) = self.open.get(&path.to_string()) {
            return Some(p);
        }
        if let Some(v) = self.raw.get(path) {
            let p = Rc::new(unpack(v.as_ref()?)?);
            self.open.put(path.to_string(), p.clone());
            return Some(p);
        }
        if self.raw.len() > 1500 {
            self.raw.clear();
        }
        if self.pending.insert(path.to_string()) {
            let _ = self.tx.send(path.to_string());
        }
        None
    }
    pub fn thumb(&mut self, path: &str) -> Option<Rc<Pixmap>> {
        self.raw(&format!("thumb:{path}"))
    }
    /// Lets go of unpacked icons; what is on screen stays.
    pub fn rest(&mut self) {
        self.open.clear()
    }
    pub fn clear_masters(&mut self) {
        self.masters.clear()
    }

    /// Draws an app icon. `key` is a built-in name or an app id, `path` is where Windows finds the icon.
    pub fn app(&mut self, c: &mut Canvas, key: &str, name: &str, path: &str, q: R, op: f32, st: IconStyle, dark: bool) {
        // tinted and clear icons are a Mac idea
        let st = if self.fam == Fam::Mac { st } else { IconStyle::Default };
        let need = (q.w * c.s).ceil() as u32;
        let px = *SIZES.iter().find(|s| **s >= need).unwrap_or(&256);
        // The Windows styles show Windows' own artwork for Windows' own apps
        let art = if matches!(self.fam, Fam::Win10 | Fam::Win7) && !self.own { None } else { art_for(name) };
        let builtin = matches!(key, "finder" | "apps" | "settings" | "sysmon" | "trash" | "trash-full" | "folder" | "about" | "docs") || art.is_some();
        let cache = if builtin { art.unwrap_or(key) } else { path }.to_string();
        let mk = (cache.clone(), px, st as u8, dark);
        if let Some(m) = self.masters.get(&mk) {
            c.image(&m, q, op);
            return;
        }
        let raw = if builtin { None } else { self.raw(path) };
        let loaded = builtin || self.raw.contains_key(path);
        let mut t = Canvas::new(px, px, px as f32 / 100.);
        draw_app(&mut t, art.unwrap_or(key), name, raw.as_deref(), st, dark, self.fam);
        let m = Rc::new(t.px);
        c.image(&m, q, op);
        if loaded {
            self.masters.put(mk, m);
        }
    }
    /// File-type artwork for Finder.
    pub fn file(&mut self, c: &mut Canvas, path: &str, name: &str, dir: bool, q: R, accent: Col) {
        let ext = if dir { String::new() } else { name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default() };
        if !dir && is_image(&ext) {
            if let Some(t) = self.thumb(path) {
                let (w, h) = (t.width() as f32, t.height() as f32);
                let k = (q.w * 0.92 / w).min(q.h * 0.86 / h);
                let f = R::center(q.cx(), q.cy(), w * k, h * k);
                c.shadow(f, 2., 5., 1.5, Col::BLACK.a(0.35));
                c.image_rr(&t, f, if q.w > 30. { 2.5 } else { 1. }, 1.);
                return;
            }
        }
        if !dir && matches!(ext.as_str(), "exe" | "lnk" | "msi" | "url" | "ico" | "appref-ms") {
            if let Some(t) = self.raw(path) {
                c.image(&t, q.inset(q.w * 0.06), 1.);
                return;
            }
        }
        let need = (q.w * c.s).ceil() as u32;
        let px = *SIZES.iter().find(|s| **s >= need).unwrap_or(&256);
        let special = if dir { folder_symbol(name) } else { "" };
        let mk = (format!("file:{dir}:{ext}:{special}"), px, accent.0 ^ accent.2, false);
        if let Some(m) = self.masters.get(&mk) {
            c.image(&m, q, 1.);
            return;
        }
        let mut t = Canvas::new(px, px, px as f32 / 100.);
        if dir {
            folder(&mut t, r(4., 12., 92., 76.), special, self.fam)
        } else {
            page(&mut t, &ext, self.fam)
        }
        let m = Rc::new(t.px);
        self.masters.put(mk, m.clone());
        c.image(&m, q, 1.);
    }
}
pub fn is_image(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "heic" | "heif")
}
/// Premultiplied pixels, squeezed.
fn pack(p: &Pixmap) -> Option<Vec<u8>> {
    let mut o = Vec::with_capacity(16 << 10);
    o.extend_from_slice(&p.width().to_le_bytes());
    o.extend_from_slice(&p.height().to_le_bytes());
    let mut z = flate2::write::DeflateEncoder::new(o, flate2::Compression::new(3));
    std::io::Write::write_all(&mut z, p.data()).ok()?;
    z.finish().ok()
}
fn unpack(b: &[u8]) -> Option<Pixmap> {
    let n = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let mut p = Pixmap::new(n(0)?, n(4)?)?;
    std::io::Read::read_exact(&mut flate2::read::DeflateDecoder::new(&b[8..]), p.data_mut()).ok()?;
    Some(p)
}
fn thumb(p: &str) -> Option<Pixmap> {
    if std::fs::metadata(p).ok()?.len() > 60 << 20 {
        return None;
    }
    decode(&std::fs::read(p).ok()?, 320)
}
fn folder_symbol(n: &str) -> &'static str {
    match n.to_lowercase().as_str() {
        "downloads" => "download",
        "documents" => "file-text",
        "pictures" => "image",
        "music" => "music",
        "videos" | "movies" => "film",
        "desktop" => "monitor",
        "applications" | "program files" | "program files (x86)" => "layout-grid",
        "users" => "user",
        "windows" => "settings",
        _ => "",
    }
}

/// 1 for Cinnamon's rounder green set, 2 for MATE's; both build on Plasma's.
pub static SET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
fn set() -> u8 {
    SET.load(std::sync::atomic::Ordering::Relaxed)
}
const TR: R = R { x: 9., y: 8., w: 82., h: 82. };
fn rad(f: Fam) -> f32 {
    match f {
        Fam::Mac => 18.4,
        Fam::Gnome => 21.,
        Fam::Plasma if set() == 1 => 22.,
        Fam::Plasma if set() == 2 => 9.,
        Fam::Plasma => 6.,
        Fam::Win10 => 3.,
        Fam::Win7 => 10.,
    }
}
/// The tile: a lit slab with depth, before any artwork goes on it.
fn tile(c: &mut Canvas, a: Col, b: Col, st: IconStyle, dark: bool, k: f32) {
    if k == rad(Fam::Gnome) && st == IconStyle::Default {
        // flat face over a thick darker foot
        c.shadow(TR, k, 5., 2., Col::BLACK.a(0.22));
        c.rr(r(TR.x, TR.y + 6., TR.w, TR.h - 1.), k, b.mix(Col::BLACK, 0.34));
        return c.rr_grad(r(TR.x, TR.y, TR.w, TR.h), k, a.mix(b, 0.35), b.mix(a, 0.35), false);
    }
    if k == rad(Fam::Plasma) && st == IconStyle::Default {
        // paper-flat with a one-line edge
        c.rr(r(TR.x, TR.y + 2.4, TR.w, TR.h), k, Col::BLACK.a(0.28));
        return c.rr_grad(TR, k, a.mix(b, 0.15), b.mix(a, 0.25), false);
    }
    c.shadow(TR, k, 6., 2.4, Col::BLACK.a(0.36));
    let (a, b) = match st {
        IconStyle::Default => (a, b),
        IconStyle::Dark => (a.mix(rgb(0x2c2c31), 0.86), b.mix(rgb(0x0f0f11), 0.90)),
        IconStyle::Clear => (Col::WHITE.a(if dark { 0.34 } else { 0.66 }), Col::WHITE.a(if dark { 0.14 } else { 0.36 })),
        IconStyle::Tinted => (rgb(0x54739e), rgb(0x18243a)),
    };
    c.rr_grad(TR, k, a, b, false);
    // light pooling at the top and bouncing back up from below
    c.push(TR, 1.);
    for i in 0..5 {
        let g = 30. + i as f32 * 9.;
        c.circle(38., 2., g, Col::WHITE.a(0.028));
        c.circle(62., 98., g * 0.8, Col::WHITE.a(0.016));
    }
    c.pop();
    // the layer above spills over the rounded corners, so trim with the base shape
    let mut m = Canvas::new(c.px.width(), c.px.height(), c.s);
    std::mem::swap(&mut m.px, &mut c.px);
    m.clip_window(TR.inset(-0.05), k);
    c.shadow(TR, k, 6., 2.4, Col::BLACK.a(0.36));
    c.px.draw_pixmap(0, 0, m.px.as_ref(), &Default::default(), Default::default(), None);
}
/// The plain tile behind an icon that is see-through: white by day, near black by night, no gloss.
fn plate(c: &mut Canvas, k: f32, dark: bool) {
    c.shadow(TR, k, 5., 1.8, Col::BLACK.a(if dark { 0.42 } else { 0.24 }));
    if dark {
        c.rr_grad(TR, k, rgb(0x252526), rgb(0x131314), false);
        c.stroke(TR.inset(0.3), k - 0.3, 0.6, Col::WHITE.a(0.13));
    } else {
        c.rr_grad(TR, k, rgb(0xffffff), rgb(0xfafafb), false);
        c.stroke(TR, k, 0.5, Col::BLACK.a(0.07));
    }
}
/// Specular edge: bright where it faces the light, a fainter return at the lower right.
fn rim(c: &mut Canvas, k: f32) {
    for i in 0..12 {
        let y = 7. + i as f32 * 7.1;
        let t = i as f32 / 11.;
        let a = 0.55 * (1. - t * 1.7).max(0.) + 0.26 * ((t - 0.62) / 0.38).max(0.);
        c.push(r(0., y, 100., 7.1), 1.);
        c.stroke(TR, k, 1.2, Col::WHITE.a(a));
        c.pop();
    }
    c.stroke(TR.inset(-0.4), k, 0.5, Col::BLACK.a(0.14));
}
/// A raised translucent piece sitting on the tile.
fn slab(c: &mut Canvas, q: R, k: f32, a: Col, b: Col) {
    c.shadow(q, k, 5., 1.6, Col::BLACK.a(0.26));
    c.rr_grad(q, k, a, b, false);
    c.push(r(q.x - 1., q.y - 1., q.w + 2., q.h * 0.4), 1.);
    c.stroke(q, k, 0.9, Col::WHITE.a(0.55));
    c.pop();
}
fn sym_col(st: IconStyle, c: Col, dark: bool) -> Col {
    match st {
        IconStyle::Default => c,
        IconStyle::Dark => {
            if c.luma() < 0.45 {
                c.mix(Col::WHITE, 0.75)
            } else {
                c
            }
        }
        IconStyle::Clear => {
            if dark {
                Col::WHITE.a(c.3 as f32 / 255.)
            } else {
                rgb(0x2b3340).a(c.3 as f32 / 255.)
            }
        }
        IconStyle::Tinted => rgb(0xcfe2ff).a(c.3 as f32 / 255.),
    }
}
fn star(c: &mut Canvas, x: f32, y: f32, o: f32, i: f32, n: usize, col: Col) {
    let p: Vec<_> = (0..n * 2)
        .map(|k| {
            let a = k as f32 / (n * 2) as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let q = if k % 2 == 0 { o } else { i };
            (x + q * a.cos(), y + q * a.sin())
        })
        .collect();
    c.poly(&p, col)
}
fn draw_app(c: &mut Canvas, key: &str, name: &str, raw: Option<&Pixmap>, st: IconStyle, dark: bool, fam: Fam) {
    let k = rad(fam);
    let s = |v: u32| sym_col(st, rgb(v), dark);
    let w = s(0xffffff);
    let t = |c: &mut Canvas, a: u32, b: u32| tile(c, rgb(a), rgb(b), st, dark, k);
    match key {
        "finder" => {
            if fam != Fam::Mac {
                folder(c, r(6., 14., 88., 72.), "", fam);
                match fam {
                    Fam::Win10 => {
                        // a paper label with a lens over it
                        c.rect(r(18., 50., 34., 22.), rgb(0xfffaf0));
                        for i in 0..3 {
                            c.rect(r(22., 55. + i as f32 * 5., [26., 20., 23.][i], 1.8), rgb(0xb98a2a));
                        }
                        c.line(&[(74., 73.), (85., 84.)], 7., rgb(0x3a4650));
                        c.ring(66., 63., 12., 4.6, rgb(0x3a4650));
                        c.circle(66., 63., 9.8, rgb(0xd8f0ff));
                    }
                    Fam::Gnome => {
                        c.rr(r(32., 52., 36., 12.), 6., rgb(0x3d7fd0));
                        c.rr(r(32., 54.5, 36., 9.5), 4.7, rgb(0xfafcff));
                    }
                    Fam::Plasma => {
                        c.sym_w("house", 50., 60., 32., Col::WHITE, 2.2);
                    }
                    _ => {}
                }
                return;
            }
            // an open tray of files with a lens resting on it
            t(c, 0x63d0ff, 0x0f58e8);
            slab(c, r(30., 21., 40., 40.), 5., w.a(0.95), w.a(0.80));
            for i in 0..3 {
                c.rr(r(36., 28. + i as f32 * 6., [28., 22., 25.][i], 2.6), 1.3, s(0x2f86f0).a(0.45));
            }
            slab(c, r(20., 44., 60., 33.), 8., w.a(0.90), w.a(0.62));
            let i = if st == IconStyle::Clear && !dark { Col::WHITE } else { s(0x1560ea) };
            c.ring(48., 58.5, 7.6, 3.6, i);
            c.line(&[(53.8, 64.2), (59.4, 69.8)], 4.2, i);
        }
        "apps" if fam == Fam::Gnome => {
            for i in 0..9 {
                c.rr(R::center(26. + (i % 3) as f32 * 24., 26. + (i / 3) as f32 * 24., 14., 14.), 5., Col::WHITE);
            }
            return;
        }
        "apps" => {
            t(c, 0xf7f9fc, 0xc6cedb);
            let cs = [0xff6259, 0xffa234, 0xffd43a, 0x43d163, 0x35c8d8, 0x3390ff, 0x7466f7, 0xc968f2, 0xff6a9c];
            for (i, v) in cs.iter().enumerate() {
                let q = r(24. + (i % 3) as f32 * 18., 23. + (i / 3) as f32 * 18., 15.6, 15.6);
                let col = s(*v);
                slab(c, q, 4.4, col.mix(Col::WHITE, 0.26), col);
            }
        }
        "settings" if fam != Fam::Mac => {
            let gear = |c: &mut Canvas, x: f32, y: f32, o: f32, n: usize, f: Col, hole: Col| {
                let mut p = vec![];
                for i in 0..n * 4 {
                    let an = (i as f32 + 0.5) / (n * 4) as f32 * std::f32::consts::TAU;
                    let q = if i % 4 < 2 { o } else { o * 0.78 };
                    p.push((x + q * an.cos(), y + q * an.sin()));
                }
                c.poly(&p, f);
                c.circle(x, y, o * 0.34, hole);
            };
            match fam {
                Fam::Win10 => {
                    let ink = if dark { rgb(0xf2f2f2) } else { rgb(0x4a4f55) };
                    gear(c, 50., 50., 40., 8, ink, Col::CLEAR);
                    c.circle(50., 50., 19., if dark { rgb(0x2b2b2b) } else { rgb(0xf4f5f6) });
                    c.circle(50., 50., 11., ink);
                }
                Fam::Win7 => {
                    // a control panel: dial, switches and a small chart
                    c.shadow(r(10., 18., 80., 62.), 6., 7., 3., Col::BLACK.a(0.35));
                    c.rr_grad(r(10., 18., 80., 62.), 6., rgb(0xbfe0fa), rgb(0x3f86c8), false);
                    c.rr_grad(r(14., 22., 72., 54.), 3., rgb(0xf4faff), rgb(0xc9e0f4), false);
                    c.circle(36., 46., 15., rgb(0x3aa04a));
                    c.poly(&[(36., 46.), (36., 31.), (51., 46.)], rgb(0xf2b91d));
                    c.circle(36., 46., 5., rgb(0xf4faff));
                    for i in 0..3 {
                        let y = 32. + i as f32 * 12.;
                        c.rr(r(58., y, 22., 6.), 3., rgb(0x9db6cc));
                        c.circle(62. + i as f32 * 7., y + 3., 4.6, rgb(0x2a74c8));
                    }
                    c.rr4(r(14., 22., 72., 24.), [3., 3., 30., 30.], Col::WHITE.a(0.28));
                }
                Fam::Plasma => {
                    t(c, 0x566573, 0x34424f);
                    for i in 0..3 {
                        let y = 30. + i as f32 * 19.;
                        c.rr(r(22., y - 2., 56., 4.), 2., rgb(0xbdc9d2));
                        c.circle([60., 36., 52.][i], y, 7., rgb([0x3daee9, 0xf67400, 0x27ae60][i]));
                    }
                }
                _ => {
                    t(c, 0xdcdadf, 0x9a979f);
                    gear(c, 50., 49., 29., 8, rgb(0x4a474f), rgb(0xc4c1c8));
                    gear(c, 50., 47., 29., 8, rgb(0xfafafb), rgb(0x9a979f));
                }
            }
            return;
        }
        "settings" => {
            t(c, 0x9fa8b8, 0x474e5c);
            // two meshing gears, brushed metal
            for (x, y, o, n, a, b) in [(43., 43., 23., 11, 0xf4f6f9, 0xb4bcc9), (67., 66., 13.5, 8, 0xffd27a, 0xf09a2e)] {
                let mut p = vec![];
                for i in 0..n * 4 {
                    let an = (i as f32 + 0.5) / (n * 4) as f32 * std::f32::consts::TAU + if n == 8 { 0.2 } else { 0. };
                    let q = if i % 4 < 2 { o } else { o * 0.80 };
                    p.push((x + q * an.cos(), y + q * an.sin()));
                }
                let sh: Vec<_> = p.iter().map(|q| (q.0, q.1 + 1.8)).collect();
                c.poly(&sh, Col::BLACK.a(0.24));
                c.poly(&p, s(b));
                c.circle(x, y, o * 0.74, s(a));
                c.circle(x, y, o * 0.42, s(b).mix(Col::BLACK, 0.12));
                c.circle(x, y, o * 0.24, s(0x39404d));
            }
        }
        "sysmon" => {
            t(c, 0x2d3550, 0x0d101c);
            slab(c, r(19., 20., 62., 57.), 9., rgb(0x1a2036), rgb(0x0a0d18));
            for i in 1..4 {
                c.rect(r(22., 20. + i as f32 * 14.2, 56., 0.6), Col::WHITE.a(0.10));
            }
            let y = [62., 58., 60., 46., 50., 34., 42., 30., 38., 27.];
            let p: Vec<_> = y.iter().enumerate().map(|(i, y)| (22. + i as f32 * 6.2, *y)).collect();
            let mut f = p.clone();
            f.push((77.8, 74.));
            f.push((22., 74.));
            c.poly(&f, s(0x35e0b0).a(0.24));
            c.line(&p, 2.8, s(0x45f0bc));
            let q: Vec<_> = y.iter().enumerate().map(|(i, y)| (22. + i as f32 * 6.2, 92. - y * 0.72)).collect();
            c.line(&q, 2., s(0x6a9cff));
        }
        "calc" => {
            t(c, 0x4a5164, 0x1c2030);
            slab(c, r(22., 18., 56., 16.), 4.5, rgb(0xd9f2e0), rgb(0xa8d4b8));
            c.text(r(24., 18., 50., 16.), "42", F(13., SEMI), rgb(0x1f3a2c), Al::Rt);
            for i in 0..12 {
                let q = r(22. + (i % 4) as f32 * 14.8, 40. + (i / 4) as f32 * 13., 11.6, 9.8);
                let v = if i % 4 == 3 { s(0x3fb0ff) } else { s(0xeef1f6) };
                slab(c, q, 3.2, v, v.mix(Col::BLACK, 0.16));
            }
        }
        "notes" => {
            t(c, 0xa58bff, 0x5a3fd6);
            slab(c, r(27., 19., 44., 56.), 5., w.a(0.55), w.a(0.45));
            slab(c, r(23., 23., 46., 54.), 5., w, s(0xe9e4ff));
            for i in 0..5 {
                c.rr(r(30., 33. + i as f32 * 7.6, [32., 28., 32., 24., 14.][i], 2.8), 1.4, s(0x8a74e8).a(0.55));
            }
            c.line(&[(56., 73.), (76., 45.)], 7., s(0x2f2560).a(0.25));
            c.line(&[(56., 71.), (76., 43.)], 6.4, s(0xffb84a));
            c.line(&[(56., 71.), (54., 74.6)], 4., s(0x3a2f70));
        }
        "term" => {
            t(c, 0x3a4152, 0x0b0d13);
            slab(c, r(17., 19., 66., 58.), 8., rgb(0x151925), rgb(0x07080c));
            c.rr4(r(17., 19., 66., 10.), [8., 8., 0., 0.], Col::WHITE.a(0.12));
            c.line(&[(27., 41.), (36., 49.), (27., 57.)], 4., s(0x4fe3a1));
            c.line(&[(42., 58.), (57., 58.)], 4., w);
        }
        "photos" => {
            t(c, 0xfdfdfe, 0xd8dfe9);
            let q = r(18., 20., 64., 57.);
            slab(c, q, 8., s(0x7fd0ff), s(0xffd9a0));
            c.circle(63., 37., 7.5, s(0xfff2a8));
            c.poly(&[(18.6, 68.), (37., 43.), (50., 58.), (58., 49.), (81.4, 70.), (81.4, 72.), (76., 76.8), (24., 76.8), (18.6, 72.)], s(0x2f9f7a));
            c.poly(&[(18.6, 68.), (37., 43.), (46., 53.4), (30., 76.8), (24., 76.8), (18.6, 72.)], s(0x1f7f68));
        }
        "camera" => {
            t(c, 0xe3e8f0, 0x97a2b4);
            slab(c, r(17., 31., 66., 43.), 9., s(0x474e60), s(0x20242f));
            slab(c, r(36., 24., 28., 12.), 5., s(0x59617a), s(0x3a4052));
            for (o, v) in [(17., 0x10131a), (14.5, 0x2c4a8c), (10.5, 0x101c3c), (6., 0x3f7ce0)] {
                c.circle(50., 53., o, s(v));
            }
            c.circle(45.5, 48., 3.2, Col::WHITE.a(0.75));
            c.circle(74., 39., 2.4, s(0xff8a3a));
        }
        "clock" => {
            t(c, 0xffb25a, 0xe0502a);
            c.shadow(R::center(50., 49., 58., 58.), 29., 6., 2., Col::BLACK.a(0.3));
            c.circle(50., 49., 29., w);
            for i in 0..12 {
                let a = i as f32 / 12. * std::f32::consts::TAU;
                let l = if i % 3 == 0 { 6. } else { 3.4 };
                c.line(&[(50. + 26. * a.cos(), 49. + 26. * a.sin()), (50. + (26. - l) * a.cos(), 49. + (26. - l) * a.sin())], 2., s(0x3a3036).a(if i % 3 == 0 { 1. } else { 0.4 }));
            }
            c.line(&[(50., 49.), (39.5, 42.)], 4.6, s(0x33292e));
            c.line(&[(50., 49.), (61., 32.5)], 3.6, s(0x33292e));
            c.line(&[(45., 57.), (55.5, 38.)], 1.4, s(0xe8502a));
            c.circle(50., 49., 3.2, s(0xe8502a));
        }
        "calendar" => {
            t(c, 0x43d6c4, 0x0f8f9c);
            slab(c, r(20., 24., 60., 53.), 8., w, s(0xe6f4f4));
            for x in [34., 66.] {
                c.line(&[(x, 19.), (x, 29.)], 4.6, s(0x0b5f6a));
            }
            for i in 0..12 {
                let q = r(26.5 + (i % 4) as f32 * 12.2, 37. + (i / 4) as f32 * 12., 9., 8.4);
                c.rr(q, 2.4, if i == 6 { s(0xff7a4a) } else { s(0x1a9aa4).a(0.30) });
            }
        }
        "mail" => {
            t(c, 0x5b8cff, 0x3a34d8);
            slab(c, r(16., 27., 68., 46.), 7., w, s(0xdbe4ff));
            c.line(&[(19., 69.), (42., 49.)], 2., s(0x5068d8).a(0.35));
            c.line(&[(81., 69.), (58., 49.)], 2., s(0x5068d8).a(0.35));
            c.poly(&[(18., 29.5), (82., 29.5), (54., 54.5), (50., 56.), (46., 54.5)], s(0xf2f5ff));
            c.line(&[(18.5, 30.), (46., 54.5), (50., 56.), (54., 54.5), (81.5, 30.)], 2.4, s(0x5068d8).a(0.65));
        }
        "maps" => {
            t(c, 0xe6f5d8, 0x8fcf8a);
            c.push(r(0., 0., 100., 100.), 1.);
            c.poly(&[(9., 62.), (40., 48.), (91., 74.), (91., 92.), (9., 92.)], s(0x5ab8f0));
            c.line(&[(5., 34.), (40., 44.), (62., 30.), (95., 38.)], 9., w);
            c.line(&[(5., 34.), (40., 44.), (62., 30.), (95., 38.)], 5.5, s(0xffd25a));
            c.line(&[(40., 44.), (52., 95.)], 6., w);
            c.clip_window(TR, k);
            c.pop();
            c.circle(62., 71., 5., Col::BLACK.a(0.20));
            c.poly(&[(47.6, 44.), (76.4, 44.), (62., 70.)], s(0xee4b5a));
            c.circle(62., 39., 15.4, s(0xee4b5a));
            c.circle(62., 39., 6., w);
        }
        "weather" => {
            t(c, 0x4aa8ff, 0x1a4fc0);
            star(c, 38., 39., 21., 14.5, 12, s(0xffc23a));
            c.circle(38., 39., 13., s(0xffdc6a));
            for (x, y, o) in [(44., 63., 11.), (58., 55., 15.), (71., 64., 10.)] {
                c.circle(x, y + 1.6, o, Col::BLACK.a(0.12));
                c.circle(x, y, o, w);
            }
            c.rr(r(35., 60., 45., 14.), 7., w);
        }
        "music" => {
            t(c, 0xff8f6a, 0xc62a78);
            c.line(&[(42., 66.), (42., 31.), (68., 25.), (68., 60.)], 6., Col::BLACK.a(0.14));
            c.line(&[(42., 64.), (42., 29.), (68., 23.), (68., 58.)], 6., w);
            c.poly(&[(39., 28.), (71., 20.6), (71., 32.), (39., 39.4)], w);
            for (x, y) in [(35.5, 65.), (61.5, 59.)] {
                c.circle(x, y, 9.6, w);
            }
        }
        "video" => {
            t(c, 0x5c6bff, 0x1d1a66);
            slab(c, r(17., 26., 66., 46.), 8., s(0x24245a), s(0x101030));
            for i in 0..6 {
                for y in [29.5, 63.5] {
                    c.rr(r(22.4 + i as f32 * 9.6, y, 5.6, 5.), 1.4, w.a(0.85));
                }
            }
            c.poly(&[(44., 40.), (60., 49.), (44., 58.)], w);
        }
        "store" => {
            t(c, 0x39c6ff, 0x1560d8);
            c.arc(50., 36., 11.5, std::f32::consts::PI, std::f32::consts::TAU, 4.6, w);
            slab(c, r(24., 35., 52., 41.), 7., w, s(0xd8e8ff));
            c.line(&[(50., 44.), (50., 64.)], 5., s(0x1f7ae8));
            c.line(&[(41., 56.), (50., 65.), (59., 56.)], 5., s(0x1f7ae8));
        }
        "paint" => {
            t(c, 0xfff1dc, 0xf0b98a);
            c.circle(49., 51.5, 27., Col::BLACK.a(0.14));
            c.circle(49., 49.5, 27., s(0xb87850));
            c.circle(48., 48., 25., s(0xd89a6c));
            c.circle(58., 62., 6., s(0xf4cfa8));
            for (x, y, v) in [(37., 38., 0xf0504a), (52., 32., 0xffc83a), (64., 43., 0x43b86a), (33., 54., 0x3a86f0), (43., 65., 0x9a5af0)] {
                c.circle(x, y, 5.6, s(v));
            }
            c.line(&[(60., 60.), (80., 24.)], 5., s(0x4a3328));
            c.line(&[(60., 60.), (65., 51.)], 7.5, s(0x3a86f0));
        }
        "snip" => {
            t(c, 0xc9b8ff, 0x6a4ee0);
            slab(c, r(21., 25., 58., 46.), 6., w.a(0.30), w.a(0.14));
            for (x, y, dx, dy) in [(21., 25., 1., 1.), (79., 25., -1., 1.), (21., 71., 1., -1.), (79., 71., -1., -1.)] {
                c.line(&[(x + dx * 13., y), (x, y), (x, y + dy * 13.)], 4.4, w);
            }
            c.circle(50., 48., 9.5, w);
            c.circle(50., 48., 6., s(0x7a5cf0));
        }
        "voice" => {
            t(c, 0xff7a6a, 0xa81848);
            for (i, h) in [12., 26., 44., 30., 54., 34., 46., 22., 12.].iter().enumerate() {
                c.rr(R::center(22. + i as f32 * 7., 49., 4.2, *h), 2.1, w.a(if i % 2 == 0 { 0.75 } else { 1. }));
            }
        }
        "help" => {
            t(c, 0x5fe0cc, 0x128a90);
            c.circle(50., 49., 27., w);
            c.text(r(20., 19., 60., 60.), "?", F(42., BOLD), s(0x128a90), Al::C);
        }
        "about" => {
            t(c, 0x7ad7f0, 0x3a5cf0);
            c.sym_w("shell", 50., 50.6, 52., Col::BLACK.a(0.18), 1.9);
            c.sym_w("shell", 50., 49., 52., w, 1.9);
        }
        "docs" => {
            t(c, 0xffb36a, 0xe8663a);
            c.rr(r(27., 24., 46., 53.), 6., Col::BLACK.a(0.14));
            c.rr(r(27., 22., 46., 53.), 6., w);
            c.rect(r(35., 22., 2.5, 53.), s(0xe8663a).a(0.45));
            for (y, l) in [(35., 24.), (44., 24.), (53., 16.)] {
                c.rr(r(43., y, l, 3.6), 1.8, s(0xe8663a).a(0.75))
            }
        }
        "folder" => return folder(c, r(6., 14., 88., 72.), "", fam),
        "trash" | "trash-full" => {
            trash(c, key == "trash-full", dark);
            if matches!(fam, Fam::Win10 | Fam::Win7) {
                // three arrows chasing round the front
                let blue = rgb(0x2a86d8);
                for i in 0..3 {
                    let a = i as f32 / 3. * std::f32::consts::TAU - 1.9;
                    c.arc(50., 60., 11.5, a, a + 1.35, 4.2, blue);
                    let e = a + 1.55;
                    let (x, y) = (50. + 11.5 * e.cos(), 60. + 11.5 * e.sin());
                    let (tx, ty) = (-e.sin(), e.cos());
                    c.poly(&[(x + tx * 6., y + ty * 6.), (x + e.cos() * 5.6 - tx * 2., y + e.sin() * 5.6 - ty * 2.), (x - e.cos() * 5.6 - tx * 2., y - e.sin() * 5.6 - ty * 2.)], blue);
                }
            }
            return;
        }
        _ => match raw {
            Some(p) if fam != Fam::Mac => return c.image(p, r(8., 8., 84., 84.), 1.),
            Some(p) => {
                let f = fit(p);
                match (&f.kind, st) {
                    (Shape::Tile(top, bottom), IconStyle::Default) => {
                        // the maker already drew a tile: grow it to ours, its own colors filling the corners
                        c.shadow(TR, k, 5., 1.8, Col::BLACK.a(if dark { 0.42 } else { 0.24 }));
                        c.rr_grad(TR, k, *top, *bottom, false);
                        let mut l = Canvas::new(c.px.width(), c.px.height(), c.s);
                        l.image(p, f.place(TR.inset(-0.8)), 1.);
                        l.clip_window(TR.inset(-0.05), k);
                        c.px.draw_pixmap(0, 0, l.px.as_ref(), &Default::default(), Default::default(), None);
                    }
                    _ => {
                        match st {
                            IconStyle::Default => plate(c, k, dark),
                            IconStyle::Dark => plate(c, k, true),
                            _ => tile(c, Col::WHITE, Col::WHITE, st, dark, k),
                        }
                        let round = matches!(f.kind, Shape::Round);
                        let q = f.place(TR.inset(if round { 8. } else { 10. }));
                        match st {
                            IconStyle::Clear | IconStyle::Tinted => c.image(&mono(p, sym_col(st, Col::WHITE, dark)), q, 0.92),
                            _ => c.image(p, q, 1.),
                        }
                        if matches!(st, IconStyle::Clear | IconStyle::Tinted) {
                            rim(c, k)
                        }
                    }
                }
                return;
            }
            None => {
                plate(c, k, dark || st == IconStyle::Dark);
                let ch = name.chars().next().unwrap_or('•').to_uppercase().to_string();
                c.text(TR, &ch, F(40., SEMI), if dark || st == IconStyle::Dark { rgb(0xb8bcc4) } else { rgb(0x6a7280) }, Al::C);
                return;
            }
        },
    }
    if matches!(fam, Fam::Mac | Fam::Win7) {
        rim(c, k)
    }
}
/// What an app's own icon looks like, so it can sit on the tile the way native ones do.
enum Shape {
    /// Fills a square, maybe with rounded corners: colors along its top and bottom
    Tile(Col, Col),
    Round,
    Free,
}
struct Fit {
    kind: Shape,
    /// The drawn part, as fractions of the picture
    part: [f32; 4],
}
impl Fit {
    /// Where to draw the whole picture so its drawn part is centered in and fills `q`.
    fn place(&self, q: R) -> R {
        let [x, y, w, h] = self.part;
        let z = q.w.min(q.h) / w.max(h);
        r(q.cx() - (x + w / 2.) * z, q.cy() - (y + h / 2.) * z, z, z)
    }
}
fn fit(p: &Pixmap) -> Fit {
    let (w, h) = (p.width() as i32, p.height() as i32);
    let at = |x: i32, y: i32| p.pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32).map_or(0, |c| c.alpha());
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
    for y in 0..h {
        for x in 0..w {
            // shadows and glows don't count as the drawing
            if at(x, y) > 110 {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if x1 - x0 < 4 || y1 - y0 < 4 {
        return Fit { kind: Shape::Free, part: [0., 0., 1., 1.] };
    }
    let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
    let side = w.max(h) as f32;
    let part = [x0 as f32 / side, y0 as f32 / side, bw as f32 / side, bh as f32 / side];
    let square = (bw as f32 / bh as f32 - 1.).abs() < 0.06;
    let solid = |x: f32, y: f32| at(x0 + (bw as f32 * x) as i32, y0 + (bh as f32 * y) as i32) > 200;
    let edges = (3..=17).all(|i| {
        let t = i as f32 / 20.;
        solid(t, 0.03) && solid(t, 0.96) && solid(0.03, t) && solid(0.96, t)
    });
    // a disc has nothing at 8% in from the corners, but reaches the middle of every side
    let mids = [(0.5, 0.03), (0.5, 0.96), (0.03, 0.5), (0.96, 0.5), (0.18, 0.18), (0.82, 0.18), (0.18, 0.82), (0.82, 0.82)].iter().all(|c| solid(c.0, c.1));
    let empty = [(0.08, 0.08), (0.91, 0.08), (0.08, 0.91), (0.91, 0.91)].iter().all(|c| !solid(c.0, c.1));
    let mean = |t: f32| {
        let mut s = [0f32; 3];
        for i in 6..=14 {
            let c = p.pixel((x0 + bw * i / 20) as u32, (y0 + (bh as f32 * t) as i32).clamp(0, h - 1) as u32).unwrap().demultiply();
            for (a, b) in s.iter_mut().zip([c.red(), c.green(), c.blue()]) {
                *a += b as f32 / 9.
            }
        }
        Col(s[0] as u8, s[1] as u8, s[2] as u8, 255)
    };
    let kind = if square && edges {
        Shape::Tile(mean(0.05), mean(0.94))
    } else if square && mids && empty {
        Shape::Round
    } else {
        Shape::Free
    };
    Fit { kind, part }
}
fn mono(p: &Pixmap, col: Col) -> Pixmap {
    let mut o = p.clone();
    for q in o.pixels_mut() {
        let d = q.demultiply();
        let l = (d.red() as f32 * 0.3 + d.green() as f32 * 0.59 + d.blue() as f32 * 0.11) / 255.;
        let a = d.alpha() as f32 / 255. * (0.35 + 0.65 * l);
        let f = |v: u8| (v as f32 * a) as u8;
        *q = tiny_skia::PremultipliedColorU8::from_rgba(f(col.0), f(col.1), f(col.2), (a * 255.) as u8).unwrap_or(*q);
    }
    o
}
fn folder(c: &mut Canvas, q: R, sym: &str, fam: Fam) {
    let (w, h) = (q.w, q.h);
    let at = |x: f32, y: f32| (q.x + w * x, q.y + h * y);
    match fam {
        Fam::Win10 => {
            // flat manila: a darker back with a tab, a plain lighter front
            c.poly(&[at(0.02, 0.06), at(0.38, 0.06), at(0.46, 0.17), at(0.98, 0.17), at(0.98, 0.95), at(0.02, 0.95)], rgb(0xe3a52b));
            if !sym.is_empty() {
                let p = r(q.x + w * 0.24, q.y - h * 0.04, w * 0.52, h * 0.6);
                c.rect(p, rgb(0xfbfcfd));
                c.stroke(p, 0., 0.8, Col::BLACK.a(0.16));
                c.sym_w(sym, p.cx(), p.y + p.h * 0.40, w * 0.27, rgb(0x1a7ad4), 2.2);
            }
            let f = r(q.x + w * 0.02, q.y + h * 0.30, w * 0.96, h * 0.66);
            c.rr_grad(f, 0., rgb(0xffe08c), rgb(0xffcf52), false);
            c.rect(r(f.x, f.y, f.w, 1.4), rgb(0xfff0c0));
        }
        Fam::Win7 => {
            // an open folder leaning towards you, with sheets inside
            c.shadow(r(q.x + w * 0.10, q.y + h * 0.2, w * 0.8, h * 0.76), 6., 8., 3., Col::BLACK.a(0.30));
            c.poly(&[at(0.12, 0.10), at(0.40, 0.02), at(0.46, 0.09), at(0.90, 0.02), at(0.92, 0.90), at(0.14, 0.96)], rgb(0xd9a63a));
            c.poly(&[at(0.18, 0.16), at(0.84, 0.05), at(0.86, 0.80), at(0.20, 0.90)], rgb(0xfdfdfd));
            c.poly(&[at(0.23, 0.20), at(0.88, 0.10), at(0.90, 0.80), at(0.24, 0.90)], rgb(0xeaf0f7));
            if !sym.is_empty() {
                c.sym_w(sym, q.x + w * 0.60, q.y + h * 0.30, w * 0.30, rgb(0x2a74c8), 2.2);
            }
            let f = [at(0.02, 0.30), at(0.80, 0.22), at(0.92, 0.90), at(0.14, 0.99)];
            c.poly(&f, rgb(0xf6cf6a));
            c.poly(&[at(0.02, 0.30), at(0.80, 0.22), at(0.84, 0.44), at(0.055, 0.56)], rgb(0xfde9ac));
            c.line(&[at(0.03, 0.31), at(0.80, 0.23)], 1.4, Col::WHITE.a(0.9));
            c.line(&[f[1], f[2], f[3], f[0]], 0.9, rgb(0xb8842a));
        }
        Fam::Plasma if set() > 0 => {
            // soft rounded body with a slim tab: green for Cinnamon, moss for MATE
            let (a, b, d) = if set() == 1 { (rgb(0x73d092), rgb(0x4bb574), rgb(0x2f8f55)) } else { (rgb(0xb3c98a), rgb(0x8fae5c), rgb(0x67823c)) };
            let k = if set() == 1 { 9. } else { 4. };
            c.shadow(r(q.x + 3., q.y + h * 0.14, w - 6., h * 0.8), k, 5., 1.6, Col::BLACK.a(0.24));
            c.rr(r(q.x + w * 0.02, q.y + h * 0.03, w * 0.40, h * 0.4), k * 0.8, d);
            c.rr(r(q.x + w * 0.02, q.y + h * 0.12, w * 0.96, h * 0.6), k, d);
            c.rr(r(q.x + w * 0.08, q.y + h * 0.18, w * 0.84, h * 0.3), 3., rgb(0xfbfbf6));
            let f = r(q.x + w * 0.02, q.y + h * 0.27, w * 0.96, h * 0.69);
            c.rr_grad(f, k, a, b, false);
            c.rr(r(f.x + k * 0.7, f.y + 0.8, f.w - k * 1.4, 1.4), 0.7, Col::WHITE.a(0.45));
            if !sym.is_empty() {
                c.sym_w(sym, f.cx(), f.cy(), w * 0.38, d.mix(Col::BLACK, 0.12), 2.3);
            }
        }
        Fam::Plasma => {
            // flat blue with a crisp ledge
            c.rr4(r(q.x + w * 0.02, q.y + h * 0.03, w * 0.42, h * 0.3), [3., 3., 0., 0.], rgb(0x2b87bd));
            c.rr(r(q.x + w * 0.02, q.y + h * 0.14, w * 0.96, h * 0.8), 3., rgb(0x2b87bd));
            c.rect(r(q.x + w * 0.08, q.y + h * 0.22, w * 0.84, h * 0.2), rgb(0xf4f8fa));
            let f = r(q.x + w * 0.02, q.y + h * 0.31, w * 0.96, h * 0.65);
            c.rr_grad(f, 3., rgb(0x5cc3f2), rgb(0x3daee9), false);
            c.rect(r(f.x + 2., f.bottom() - 3., f.w - 4., 2.), rgb(0x2b87bd));
            c.rect(r(f.x + 2., f.y, f.w - 4., 1.5), rgb(0x9adcf8));
            if !sym.is_empty() {
                c.sym_w(sym, f.cx(), f.cy(), w * 0.38, rgb(0x1f6a96), 2.);
            }
        }
        Fam::Gnome => {
            // soft two-tone slab with a thick lower edge
            c.shadow(r(q.x + 2., q.y + h * 0.1, w - 4., h * 0.86), 9., 5., 1.6, Col::BLACK.a(0.22));
            c.rr(r(q.x + w * 0.02, q.y + h * 0.02, w * 0.44, h * 0.4), 8., rgb(0x438de6));
            c.rr(r(q.x + w * 0.02, q.y + h * 0.13, w * 0.96, h * 0.7), 8., rgb(0x438de6));
            c.rr(r(q.x + w * 0.02, q.y + h * 0.34, w * 0.96, h * 0.64), 9., rgb(0x4a90e2));
            c.rr_grad(r(q.x + w * 0.02, q.y + h * 0.26, w * 0.96, h * 0.68), 9., rgb(0xa4caf5), rgb(0x8ab8f0), false);
            if !sym.is_empty() {
                c.sym_w(sym, q.cx(), q.y + h * 0.61, w * 0.38, rgb(0x3d7fd0), 2.6);
            }
        }
        Fam::Mac => {
            let k = 7.5;
            c.shadow(r(q.x, q.y + h * 0.12, w, h * 0.88), k, 6., 2.4, Col::BLACK.a(0.30));
            c.rr4(r(q.x, q.y, w * 0.41, h * 0.3), [k, k * 1.3, 0., 0.], rgb(0x2f92dc));
            c.rr_grad(r(q.x, q.y + h * 0.10, w, h * 0.80), k, rgb(0x2f92dc), rgb(0x1f78c4), false);
            // paper peeking out
            c.rr(r(q.x + w * 0.07, q.y + h * 0.17, w * 0.86, h * 0.3), 3., Col::WHITE.a(0.82));
            let f = r(q.x, q.y + h * 0.24, w, h * 0.76);
            c.rr_grad(f, k, rgb(0x96dafe), rgb(0x46aaf0), false);
            c.push(r(f.x, f.y, f.w, f.h * 0.35), 1.);
            c.stroke(f, k, 1., Col::WHITE.a(0.65));
            c.pop();
            if !sym.is_empty() {
                c.sym_w(sym, q.cx(), q.y + h * 0.64, 32., Col::WHITE.a(0.40), 2.5);
                c.sym_w(sym, q.cx(), q.y + h * 0.625, 32., rgb(0x2280c8), 2.5);
            }
        }
    }
}
fn page(c: &mut Canvas, ext: &str, fam: Fam) {
    let q = r(18., 6., 64., 86.);
    let f = 18.;
    if matches!(fam, Fam::Mac | Fam::Win7) {
        c.shadow(q, 4., 5., 2., Col::BLACK.a(0.30));
    }
    if fam == Fam::Gnome {
        // rounded sheet with a thick foot instead of a folded corner
        c.rr(r(q.x - 2., q.y + 6., q.w + 4., q.h - 2.), 10., rgb(0xc9c7cf));
        c.rr(r(q.x - 2., q.y, q.w + 4., q.h), 10., rgb(0xfbfafc));
    }
    let f = if fam == Fam::Gnome { 0. } else { f };
    let o = [(q.x, q.y), (q.right() - f, q.y), (q.right(), q.y + f), (q.right(), q.bottom()), (q.x, q.bottom())];
    if fam != Fam::Gnome {
        c.poly(&o, rgb(0xfdfdfe));
        c.poly(&[(q.right() - f, q.y), (q.right(), q.y + f), (q.right() - f, q.y + f)], rgb(0xd9dce2));
        let mut l = o.to_vec();
        l.push(o[0]);
        c.line(&l, if fam == Fam::Win10 { 1.6 } else { 0.7 }, if fam == Fam::Win10 { rgb(0x8f959c) } else { Col::BLACK.a(0.16) });
    }
    let (s, col) = match ext {
        "txt" | "md" | "rtf" | "log" => ("", rgb(0x8a8f99)),
        "pdf" => ("file-text", rgb(0xe03a3a)),
        "doc" | "docx" | "odt" => ("file-text", rgb(0x2b6be0)),
        "xls" | "xlsx" | "csv" => ("grid-3x3", rgb(0x219653)),
        "ppt" | "pptx" => ("picture-in-picture-2", rgb(0xe0622a)),
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => ("music", rgb(0xf0406a)),
        "mp4" | "mkv" | "mov" | "avi" | "webm" => ("film", rgb(0x6a4be8)),
        "zip" | "7z" | "rar" | "gz" | "tar" => ("file-archive", rgb(0x7d8390)),
        "rs" | "js" | "ts" | "py" | "c" | "cpp" | "h" | "cs" | "go" | "java" | "json" | "toml" | "html" | "css" | "xml" | "yml" | "yaml" => {
            ("code", rgb(0x2f8cff))
        }
        "dll" | "sys" | "dat" | "bin" => ("settings", rgb(0x9aa0aa)),
        _ if is_image(ext) => ("image", rgb(0x2fa8a0)),
        _ => ("", rgb(0xb4b9c2)),
    };
    if s.is_empty() {
        for i in 0..6 {
            c.rect(r(q.x + 10., q.y + 26. + i as f32 * 6.4, if i == 5 { 24. } else { 44. }, 1.8), rgb(0xc3c8d0));
        }
    } else if matches!(fam, Fam::Win10 | Fam::Win7) {
        // a program badge on lined paper
        for i in 0..3 {
            c.rect(r(q.x + 10., q.y + 14. + i as f32 * 6.4, 28., 1.8), rgb(0xd3d8de));
        }
        let b = r(q.x - 8., q.y + 38., 44., 34.);
        if fam == Fam::Win7 { c.rr_grad(b, 4., col.mix(Col::WHITE, 0.35), col, false) } else { c.rect(b, col) }
        c.sym_w(s, b.cx(), b.cy(), 24., Col::WHITE, 2.2);
    } else {
        c.sym_w(s, 50., 47., 32., col, 1.9);
    }
    if fam == Fam::Mac && !ext.is_empty() && ext.len() <= 5 {
        c.text(r(q.x, q.bottom() - 19., q.w, 14.), &ext.to_uppercase(), F(10.5, SEMI), rgb(0x8a8f99), Al::C);
    }
}
fn trash(c: &mut Canvas, full: bool, dark: bool) {
    let b = if dark { 0.85 } else { 1. };
    let base = |a: f32| Col((236. * b) as u8, (240. * b) as u8, (246. * b) as u8, (a * 255.) as u8);
    c.shadow(r(24., 16., 52., 72.), 12., 6., 2., Col::BLACK.a(0.30));
    let body = [(21., 18.), (79., 18.), (73., 85.), (69., 90.), (31., 90.), (27., 85.)];
    c.poly(&body, base(0.58));
    if full {
        for (x, y, q, s) in [(38., 24., 11., 0xf4f6f9u32), (56., 20., 12., 0xffffff), (66., 28., 9., 0xe8ebf0), (47., 32., 12., 0xfafbfc), (60., 40., 11., 0xeef1f5), (38., 42., 10., 0xe6e9ee)] {
            let n = 9;
            let pts: Vec<_> = (0..n)
                .map(|i| {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    let k = q * (0.86 + 0.24 * ((i * 7 + x as usize) % 5) as f32 / 4.);
                    (x + k * a.cos(), y + k * a.sin())
                })
                .collect();
            c.poly(&pts, rgb(s));
            c.line(&[(x - q * 0.5, y + 1.), (x, y - q * 0.3), (x + q * 0.5, y + q * 0.2)], 0.8, Col::BLACK.a(0.16));
        }
        c.poly(&[(23., 40.), (77., 40.), (73., 85.), (69., 90.), (31., 90.), (27., 85.)], base(0.55));
    }
    for i in 0..7 {
        let t = i as f32 / 6.;
        c.line(&[(27. + 46. * t, 26.), (32.5 + 35. * t, 84.)], 1.1, Col::BLACK.a(0.13));
    }
    c.line(&[(21., 18.), (27., 85.), (31., 90.), (69., 90.), (73., 85.), (79., 18.)], 1.1, Col::WHITE.a(0.85));
    c.rr(r(18., 13.5, 64., 6.), 3., base(0.96));
    c.stroke(r(18., 13.5, 64., 6.), 3., 0.6, Col::BLACK.a(0.18));
}

/// Small drive and computer pictures for navigation trees.
pub fn drive(c: &mut Canvas, q: R) {
    let k = q.w / 16.;
    c.rr_grad(r(q.x, q.y + 5. * k, q.w, 7. * k), 1.2 * k, rgb(0xe4e8ec), rgb(0x9aa4ae), false);
    c.stroke(r(q.x, q.y + 5. * k, q.w, 7. * k), 1.2 * k, 0.8 * k, rgb(0x5f6a75));
    c.rect(r(q.x + 2. * k, q.y + 9. * k, 7. * k, 1. * k), rgb(0x5f6a75));
    c.circle(q.x + 12.6 * k, q.y + 9.4 * k, 1.1 * k, rgb(0x37c25a));
}
pub fn pc(c: &mut Canvas, q: R) {
    let k = q.w / 16.;
    c.rr(r(q.x, q.y + 1.5 * k, q.w, 10. * k), 1. * k, rgb(0x4a5663));
    c.rr_grad(r(q.x + 1.2 * k, q.y + 2.7 * k, 13.6 * k, 7.6 * k), 0., rgb(0x7fd0ff), rgb(0x1f7fd8), true);
    c.rect(r(q.x + 6.4 * k, q.y + 11.5 * k, 3.2 * k, 1.6 * k), rgb(0x7a8794));
    c.rect(r(q.x + 4. * k, q.y + 13. * k, 8. * k, 1.2 * k), rgb(0x4a5663));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pic(f: impl Fn(&mut Canvas)) -> Pixmap {
        let mut c = Canvas::new(256, 256, 2.56);
        f(&mut c);
        c.px
    }
    #[test]
    fn app_icons_are_read_right() {
        let red = rgb(0xd02020);
        assert!(matches!(fit(&pic(|c| c.rr(r(6., 6., 88., 88.), 18., red))).kind, Shape::Tile(..)));
        assert!(matches!(fit(&pic(|c| c.rect(r(0., 0., 100., 100.), red))).kind, Shape::Tile(..)));
        assert!(matches!(fit(&pic(|c| c.circle(50., 50., 46., red))).kind, Shape::Round));
        assert!(matches!(fit(&pic(|c| c.poly(&[(50., 5.), (95., 95.), (5., 95.)], red))).kind, Shape::Free));
        // an old 32 pixel icon that Windows centers in a big empty picture still fills the tile
        let f = fit(&pic(|c| c.rr(r(40., 40., 20., 20.), 4., red)));
        let q = f.place(r(0., 0., 100., 100.));
        assert!((q.x + 0.4 * q.w).abs() < 2. && (q.w - 500.).abs() < 25., "{q:?}");
        // and nothing breaks on an empty one
        assert!(matches!(fit(&pic(|_| {})).kind, Shape::Free));
    }
    #[test]
    fn icons_survive_packing_and_stay_in_budget() {
        let p = pic(|c| c.rr_grad(r(6., 6., 88., 88.), 20., rgb(0x7b83ff), rgb(0x4752e0), false));
        let b = pack(&p).unwrap();
        assert!(b.len() * 5 < p.data().len(), "{} bytes", b.len());
        assert_eq!(unpack(&b).unwrap().data(), p.data());
        let mut s = Shelf::new(1 << 20);
        let kept = Rc::new(p.clone());
        s.put(0, kept.clone());
        for i in 1..500 {
            s.put(i, Rc::new(Pixmap::new(64, 64).unwrap()))
        }
        assert!(s.bytes <= (1 << 20) + 24 * (64 * 64 * 4), "{}", s.bytes);
        assert!(s.get(&0).is_some(), "a picture in use was thrown away");
        assert_eq!(s.bytes, s.map.values().map(|v| v.0.data().len()).sum::<usize>());
    }
    #[test]
    #[ignore]
    fn sheet() {
        let mut out = Canvas::new(1300, 420, 1.);
        out.rr_grad(r(0., 0., 1300., 420.), 0., rgb(0xf0a080), rgb(0x3050a0), false);
        let v: Vec<Pixmap> = vec![
            pic(|c| { c.rr_grad(r(6., 6., 88., 88.), 20., rgb(0x7b83ff), rgb(0x4752e0), false); c.circle(50., 50., 20., Col::WHITE) }),
            pic(|c| { c.circle(50., 50., 47., rgb(0x1ed760)); c.line(&[(30., 42.), (70., 46.)], 6., Col::BLACK); c.line(&[(33., 55.), (66., 58.)], 5., Col::BLACK) }),
            pic(|c| { c.poly(&[(20., 20.), (90., 8.), (90., 92.), (20., 80.), (60., 50.)], rgb(0x2080d8)) }),
            pic(|c| { c.rr(r(38., 38., 24., 24.), 3., rgb(0x20a060)); c.line(&[(44., 50.), (56., 50.)], 3., Col::WHITE) }),
            pic(|c| { c.rect(r(0., 0., 100., 100.), rgb(0x181818)); c.circle(50., 50., 26., rgb(0xe03030)) }),
        ];
        for (j, dark) in [false, true].into_iter().enumerate() {
            for (i, p) in v.iter().enumerate() {
                let mut t = Canvas::new(200, 200, 2.);
                draw_app(&mut t, "x", "x", Some(p), IconStyle::Default, dark, Fam::Mac);
                out.image(&t.px, r(10. + i as f32 * 210., 5. + j as f32 * 205., 200., 200.), 1.);
            }
        }
        out.px.save_png("/tmp/sheet.png").unwrap();
    }
}
