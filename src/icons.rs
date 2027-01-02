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
    /// Made of glass, the color of tinted icons, and whether clear and tinted ones are dark (None: like the look)
    pub glass: bool,
    pub tint: Col,
    pub shade: Option<bool>,
    mine: std::collections::BTreeMap<String, String>,
    /// The color of folders, when it isn't the usual one
    pub dir: Option<Col>,
    /// What is in the folders of the Dock
    pub folders: std::collections::BTreeMap<String, Vec<crate::config::Pin>>,
    /// Draws the next ones upside down, for reflections
    pub flip: bool,
    /// Shapes from before every icon was a rounded square
    pub era: u8,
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
    ("movie", "video"),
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

/// How icons are to look, as far as a window may change it for a moment while it draws.
#[derive(Clone, Copy, PartialEq)]
pub struct Outfit {
    pub fam: Fam,
    pub own: bool,
    pub glass: bool,
    pub tint: Col,
    pub shade: Option<bool>,
    pub set: u8,
}
impl IconStore {
    pub fn dress(&self) -> Outfit {
        Outfit { fam: self.fam, own: self.own, glass: self.glass, tint: self.tint, shade: self.shade, set: set() }
    }
    pub fn put_on(&mut self, d: Outfit) {
        (self.fam, self.own) = (d.fam, d.own);
        if (self.glass, self.tint, self.shade) != (d.glass, d.tint, d.shade) {
            (self.glass, self.tint, self.shade) = (d.glass, d.tint, d.shade);
            self.masters.clear()
        }
        SET.store(d.set, std::sync::atomic::Ordering::Relaxed)
    }
    /// Takes on the icon shapes of a style.
    pub fn suit(&mut self, th: &crate::theme::Theme) {
        self.fam = th.fam;
        if self.era != th.era as u8 {
            self.era = th.era as u8;
            self.masters.clear()
        }
        if (self.glass, self.tint, self.shade, self.dir) != (th.icon_glass, th.icon_tint, th.icon_shade, th.folder) {
            (self.glass, self.tint, self.shade, self.dir) = (th.icon_glass, th.icon_tint, th.icon_shade, th.folder);
            DIR.with(|d| d.set(th.folder));
            self.masters.clear()
        }
        SET.store(if th.cin { 1 } else if th.mate { 2 } else { 0 }, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> IconStore {
        let (tx, jr) = mpsc::channel::<String>();
        let (rt, rx) = mpsc::channel();
        let jr = Arc::new(Mutex::new(jr));
        let wake = Arc::new(wake);
        for _ in 0..if cfg!(target_arch = "wasm32") { 0 } else { 3 } {
            let (jr, rt, wake) = (jr.clone(), rt.clone(), wake.clone());
            std::thread::spawn(move || loop {
                let Ok(p) = jr.lock().unwrap().recv() else { break };
                let img = if p.to_lowercase().ends_with(".app") { thumb(&p) } else if p.starts_with("ours:") { crate::sender::pics::file(&p).and_then(|f| std::fs::read(f).ok()).and_then(|b| crate::gfx::decode(&b, 256)) } else if let Some(k) = p.strip_prefix("app:") { added(k).and_then(|f| std::fs::read(f).ok()).and_then(|b| crate::gfx::decode(&b, 256)) } else if let Some(f) = p.strip_prefix("own:") { crate::pictures::path(f).and_then(|f| std::fs::read(f).ok()).and_then(|b| crate::gfx::decode(&b, 256)) } else if let Some(f) = p.strip_prefix("thumb:") { thumb(f) } else { plat::icon(&p, 256) };
                let img = img.and_then(|i| pack(&i));
                if rt.send((p, img)).is_err() {
                    break;
                }
                wake();
            });
        }
        IconStore { raw: HashMap::new(), open: Shelf::new(8 << 20), masters: Shelf::new(16 << 20), pending: HashSet::new(), tx, rx, fam: Fam::Mac, own: false, glass: true, tint: rgb(0x0a72f5), shade: None, dir: None, mine: Default::default(), folders: Default::default(), flip: false, era: 0 }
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
        #[cfg(target_arch = "wasm32")]
        {
            if self.raw.len() > 400 {
                self.raw.clear()
            }
            if !self.raw.contains_key(path) {
                let p = crate::guest::pixels("raw", path)?;
                self.raw.insert(path.to_string(), pack(&p).map(Rc::new));
                self.open.put(path.to_string(), Rc::new(p));
            }
        }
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
    /// Puts on people's own icons.
    pub fn wear(&mut self, cfg: &crate::config::Config) {
        if self.folders != cfg.dock_folders {
            self.folders = cfg.dock_folders.clone()
        }
        let l = &cfg.icons;
        if self.mine == *l {
            return;
        }
        if self.mine.get("logo") != l.get("logo") {
            let p = l.get("logo").and_then(|n| crate::pictures::path(n)).and_then(|f| std::fs::read(f).ok()).and_then(|b| crate::gfx::decode(&b, 512));
            crate::gfx::own_mark(p.map(Rc::new))
        }
        self.mine = l.clone();
        self.masters.clear()
    }
    pub fn clear_masters(&mut self) {
        self.masters.clear()
    }

    /// Draws an app icon. `key` is a built-in name or an app id, `path` is where Windows finds the icon.
    /// A folder of the Dock: up to nine small icons on a tile of glass.
    fn folder(&mut self, c: &mut Canvas, l: &[crate::config::Pin], q: R, op: f32, st: IconStyle, dark: bool) {
        let b = if self.fam == Fam::Mac { q.inset(q.w * 0.09) } else { q.inset(q.w * 0.04) };
        let k = b.w * if self.fam == Fam::Mac { 0.225 } else { 0.16 };
        c.rr(b, k, if dark { Col::WHITE.a(0.22 * op) } else { Col::WHITE.a(0.42 * op) });
        c.stroke(b, k, 0.7, Col::WHITE.a(if dark { 0.25 } else { 0.6 } * op));
        // four look better than nine as long as four are enough
        let n = if l.len() > 4 { 3 } else { 2 };
        let pad = b.w * if n == 2 { 0.10 } else { 0.09 };
        let gap = b.w * if n == 2 { 0.04 } else { 0.03 };
        let d = (b.w - 2. * pad - (n - 1) as f32 * gap) / n as f32;
        for (i, p) in l.iter().take(n * n).enumerate() {
            let y = if self.flip { n - 1 - i / n } else { i / n };
            let s = r(b.x + pad + (i % n) as f32 * (d + gap), b.y + pad + y as f32 * (d + gap), d, d);
            self.app(c, &p.key, &p.name, &p.path, s, op, st, dark)
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn app(&mut self, c: &mut Canvas, key: &str, name: &str, path: &str, q: R, op: f32, st: IconStyle, dark: bool) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            return crate::guest::log(crate::record::Op::App(key.into(), name.into(), q, op, st, dark, self.dress()));
        }
        if let Some(l) = self.folders.get(key).cloned() {
            return self.folder(c, &l, q, op, st, dark);
        }
        // tinted and clear icons are a Mac idea
        let st = if self.fam == Fam::Mac { st } else { IconStyle::Default };
        let need = (q.w * c.s).ceil() as u32;
        let px = *SIZES.iter().find(|s| **s >= need).unwrap_or(&256);
        // The Windows styles show Windows' own artwork for Windows' own apps
        let art = if matches!(self.fam, Fam::Win10 | Fam::Win7) && !self.own { None } else { art_for(name) };
        let builtin = matches!(key, "finder" | "apps" | "settings" | "sysmon" | "trash" | "trash-full" | "folder" | "about" | "docs" | "maker") || art.is_some() || (path.is_empty() && tiles::known(key));
        let own = self.mine.get(key).or_else(|| self.mine.get(art?)).or_else(|| self.mine.get(match key { "trash-full" => "trash", "about" => "logo", _ => return None }));
        let added = || if key.starts_with("ours:") { Some(key.to_string()) } else { key.starts_with("sse:").then(|| format!("app:{key}")) };
        if let Some(k) = own.map(|n| format!("own:{n}")).or_else(added) {
            let mk = (k.clone(), px, 0, false);
            if let Some(m) = self.masters.get(&mk) {
                return c.image(&m, q, op);
            }
            if let Some(p) = self.raw(&k) {
                let mut t = Canvas::new(px, px, 1.);
                t.image(&p, r(0., 0., px as f32, px as f32), 1.);
                let m = Rc::new(t.px);
                c.image(&m, q, op);
                self.masters.put(mk, m)
            }
            return;
        }
        let mut cache = if builtin { art.unwrap_or(key) } else { path }.to_string();
        if cache == "calendar" {
            // a new day, a new picture
            cache += &chrono::Datelike::day(&chrono::Local::now()).to_string()
        }
        let dark0 = dark;
        let dark = match st { IconStyle::Clear => self.shade.unwrap_or(true), IconStyle::Tinted => self.shade.unwrap_or(dark), _ => dark };
        let mk = (cache.clone(), px, st as u8 | (self.fam as u8) << 2 | set() << 5, dark);
        if self.flip {
            let fk = (format!("~{cache}"), px, mk.2, dark);
            // the upright one first, or the mirror image would miss a beat whenever the icon has a new size
            if self.masters.get(&mk).is_none() {
                let mut t = Canvas::new(1, 1, c.s);
                self.flip = false;
                self.app(&mut t, key, name, path, q, 1., st, dark0);
                self.flip = true
            }
            let m = self.masters.get(&fk).or_else(|| {
                let m = self.masters.get(&mk)?;
                let mut f = Pixmap::new(m.width(), m.height())?;
                let row = m.width() as usize * 4;
                for (a, b) in f.data_mut().chunks_exact_mut(row).zip(m.data().chunks_exact(row).rev()) {
                    a.copy_from_slice(b)
                }
                let f = Rc::new(f);
                self.masters.put(fk, f.clone());
                Some(f)
            });
            // a picture that isn't loaded yet has nothing to mirror
            return if let Some(m) = m { c.image(&m, q, op) };
        }
        if let Some(m) = self.masters.get(&mk) {
            c.image(&m, q, op);
            return;
        }
        let raw = if builtin { None } else { self.raw(path) };
        let loaded = builtin || self.raw.contains_key(path);
        let mut t = Canvas::new(px, px, px as f32 / 100.);
        draw_app(&mut t, art.unwrap_or(key), name, raw.as_deref(), Dress { st, dark, tint: self.tint, glass: self.glass }, self.fam, self.era);
        let m = Rc::new(t.px);
        c.image(&m, q, op);
        if loaded {
            self.masters.put(mk, m);
        }
    }
    /// File-type artwork for Finder.
    pub fn file(&mut self, c: &mut Canvas, path: &str, name: &str, dir: bool, q: R, accent: Col) {
        #[cfg(target_arch = "wasm32")]
        return crate::guest::log(crate::record::Op::File(path.into(), name.into(), dir, q, accent));
        #[cfg(not(target_arch = "wasm32"))]
        self.file_here(c, path, name, dir, q, accent)
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn file_here(&mut self, c: &mut Canvas, path: &str, name: &str, dir: bool, q: R, accent: Col) {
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
        // an app for the Mac is a folder that wears a picture
        if dir && name.to_lowercase().ends_with(".app") { if let Some(t) = self.thumb(path) { return c.image(&t, q.inset(q.w * 0.02), 1.) }
            // one without a picture still looks like an app
            let t = q.inset(q.w * 0.09); c.shadow(t, t.w * 0.225, t.w * 0.08, t.w * 0.03, Col::BLACK.a(0.2)); c.rr_grad(t, t.w * 0.225, rgb(0xfdfdfe), rgb(0xe3e6ea), false); return c.sym_w("app-window", t.cx(), t.cy(), t.w * 0.5, rgb(0x8b939e), 1.6) }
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
            if self.fam == Fam::Mac { mac_folder(&mut t, r(4., 12., 92., 76.), special, if self.glass { 3 } else { self.era }) } else { folder(&mut t, r(4., 12., 92., 76.), special, self.fam) }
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
/// The picture of an app somebody added.
fn added(k: &str) -> Option<std::path::PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    return crate::sse::picture(k);
    #[cfg(target_arch = "wasm32")]
    {
        let _ = k;
        None
    }
}
fn thumb(p: &str) -> Option<Pixmap> {
    #[cfg(not(target_arch = "wasm32"))]
    if p.to_lowercase().ends_with(".app") { return decode(&crate::images::face(std::path::Path::new(p))?, 512) }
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
use crate::tiles::{self, Dress, TR};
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
/// Before Big Sur every app picked its own shape: corners (or a disc, at half the size), and how far it leans.
fn old_shape(key: &str) -> (f32, f32) {
    let disc = TR.w / 2.;
    match key {
        "finder" => (7., 0.),
        "apps" | "wayfarer" | "compass" | "browser" | "store" | "music" | "clock" | "photos" | "weather" | "video" | "voice" | "help" => (disc, 0.),
        "mail" => (2.5, -5.),
        "notes" | "docs" => (3.5, -6.),
        "calendar" => (6., -5.),
        "maps" => (4.5, 7.),
        "calc" | "term" | "sysmon" => (9., 0.),
        _ => (11., 0.),
    }
}
fn draw_app(c: &mut Canvas, key: &str, name: &str, raw: Option<&Pixmap>, d: Dress, fam: Fam, era: u8) {
    if fam == Fam::Mac && era > 0 && !matches!(key, "trash" | "trash-full" | "folder") {
        if let (Some(p), true) = (raw, tiles::art(key, 8).is_none() && key != "about") {
            // programs come as they are
            return c.image(p, r(7., 7., 86., 86.), 1.);
        }
        let (k, lean) = old_shape(key);
        let mut l = Canvas::new(c.px.width(), c.px.height(), c.s);
        draw_tile(&mut l, key, name, raw, d, fam, k);
        if k >= TR.w / 2. - 0.1 {
            l.ring(50., 50., TR.w / 2. - 1.6, 2.6, Col::WHITE.a(0.72));
        }
        if era > 1 {
            // light on polished glass
            let mut g = Canvas::new(c.px.width(), c.px.height(), c.s);
            g.push(r(TR.x, TR.y, TR.w, TR.h * 0.48), 1.);
            g.rr_grad(TR.inset(1.6), (k - 1.6).max(0.), Col::WHITE.a(0.42), Col::WHITE.a(0.10), false);
            g.pop();
            l.px.draw_pixmap(0, 0, g.px.as_ref(), &Default::default(), Default::default(), None)
        }
        let m = c.px.width() as f32 / 2.;
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        c.px.draw_pixmap(0, 0, l.px.as_ref(), &paint, tiny_skia::Transform::from_rotate_at(lean, m, m), None);
        return;
    }
    draw_tile(c, key, name, raw, d, fam, rad(fam))
}
fn draw_tile(c: &mut Canvas, key: &str, name: &str, raw: Option<&Pixmap>, d: Dress, fam: Fam, k: f32) {
    let (st, dark) = (d.st, d.dark);
    let t = |c: &mut Canvas, a: u32, b: u32| tile(c, rgb(a), rgb(b), st, dark, k);
    match key {
        "finder" if fam != Fam::Mac => {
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
        "apps" if fam == Fam::Gnome => {
            for i in 0..9 {
                c.rr(R::center(26. + (i % 3) as f32 * 24., 26. + (i / 3) as f32 * 24., 14., 14.), 5., Col::WHITE);
            }
            return;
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
        "folder" if fam == Fam::Mac => return mac_folder(c, r(6., 14., 88., 72.), "", if d.glass { 3 } else { 0 }),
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
        _ => {}
    }
    if let Some((mut p, a, b)) = tiles::art(key, c.px.width()) {
        if key == "calendar" {
            let mut n = Canvas::new(p.width(), p.height(), c.s);
            let day = chrono::Datelike::day(&chrono::Local::now()).to_string();
            n.text(r(TR.x, TR.y + 25., TR.w, 55.), &day, F(41., MED), rgb(0x23262d), Al::C);
            p.draw_pixmap(0, 0, n.px.as_ref(), &Default::default(), Default::default(), None)
        }
        if fam == Fam::Mac {
            return tiles::draw(c, p, a, b, true, k, d);
        }
        tile(c, a, b, st, dark, k);
        let mut l = Canvas::new(c.px.width(), c.px.height(), c.s);
        l.image(&p, r(0., 0., 100., 100.), 1.);
        l.clip_window(TR, k);
        c.px.draw_pixmap(0, 0, l.px.as_ref(), &Default::default(), Default::default(), None);
        return;
    }
    if key == "about" {
        let (p, a, b) = tiles::art("simpleos", c.px.width()).expect("the logo is part of the program");
        return tiles::draw(c, p, a, b, true, k, d);
    }
    let blank = || Canvas::new(c.px.width(), c.px.height(), c.s);
    let Some(p) = raw else {
        let mut l = blank();
        let ch = name.chars().next().unwrap_or('•').to_uppercase().to_string();
        l.text(TR, &ch, F(40., SEMI), if dark && st == IconStyle::Default { rgb(0xb8bcc4) } else { rgb(0x6a7280) }, Al::C);
        return tiles::draw(c, l.px, Col::WHITE, rgb(0xf6f6f7), false, k, d);
    };
    if fam != Fam::Mac {
        return c.image(p, r(8., 8., 84., 84.), 1.);
    }
    let f = fit(p);
    let mut l = blank();
    if let Shape::Tile(top, bottom) | Shape::Disc(top, bottom) = f.kind {
        // the maker already drew a tile, or a disc of one color: grow it to ours, its own colors filling the corners
        l.rr_grad(TR, k, top, bottom, false);
        l.image(p, f.place(TR.inset(if matches!(f.kind, Shape::Disc(..)) { 2.5 } else { -0.8 })), 1.);
        l.clip_window(TR.inset(-0.05), k);
        match (st != IconStyle::Default).then(|| tiles::lift(&l.px, top, bottom)).flatten() {
            Some(g) => tiles::draw(c, g, top, bottom, true, k, d),
            None => tiles::draw(c, l.px, top, bottom, true, k, Dress { st: if st == IconStyle::Dark { IconStyle::Default } else { st }, glass: false, ..d }),
        }
    } else {
        l.image(p, f.place(TR.inset(if matches!(f.kind, Shape::Round) { 8. } else { 10. })), 1.);
        tiles::draw(c, l.px, Col::WHITE, rgb(0xfafafb), false, k, d)
    }
}
/// What an app's own icon looks like, so it can sit on the tile the way native ones do.
enum Shape {
    /// Fills a square, maybe with rounded corners: colors along its top and bottom
    Tile(Col, Col),
    /// A disc whose rim has one color all around, or one that changes evenly from top to bottom
    Disc(Col, Col),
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
    // the color just inside the outline, all the way around: does the drawing stand on a plate of its own?
    let plate = || {
        let mut rim: Vec<(f32, [f32; 3])> = vec![];
        for i in 0..48 {
            let (s, c) = (i as f32 / 48. * std::f32::consts::TAU).sin_cos();
            // from outside inwards to the first solid point, and a little further
            let Some(t) = (0..40).map(|j| 0.72 - j as f32 * 0.01).find(|t| { let (x, y) = (0.5 + c * t, 0.5 + s * t); (0. ..1.).contains(&x) && (0. ..1.).contains(&y) && solid(x, y) }) else { return None };
            if t < 0.45 { return None }
            let (x, y) = (0.5 + c * (t - 0.035), 0.5 + s * (t - 0.035));
            let q = p.pixel((x0 + (bw as f32 * x) as i32).clamp(0, w - 1) as u32, (y0 + (bh as f32 * y) as i32).clamp(0, h - 1) as u32)?.demultiply();
            rim.push((y, [q.red() as f32, q.green() as f32, q.blue() as f32]))
        }
        let mean = |f: &dyn Fn(f32) -> bool| {
            let v: Vec<_> = rim.iter().filter(|r| f(r.0)).collect();
            [0, 1, 2].map(|k| v.iter().map(|r| r.1[k]).sum::<f32>() / v.len().max(1) as f32)
        };
        let (a, b) = (mean(&|y| y < 0.2), mean(&|y| y > 0.8));
        let even = rim.iter().filter(|r| (0..3).map(|k| (r.1[k] - a[k] - (b[k] - a[k]) * r.0).abs()).fold(0., f32::max) < 34.).count();
        let col = |c: [f32; 3]| Col(c[0] as u8, c[1] as u8, c[2] as u8, 255);
        (even >= 43).then(|| (col(a), col(b)))
    };
    let kind = if square && edges {
        Shape::Tile(mean(0.05), mean(0.94))
    } else if square && mids {
        match plate() {
            Some((a, b)) if empty => Shape::Disc(a, b),
            // rounder corners than most
            Some((a, b)) => Shape::Tile(a, b),
            None if empty => Shape::Round,
            None => Shape::Free,
        }
    } else {
        Shape::Free
    };
    Fit { kind, part }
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
        Fam::Mac => mac_folder(c, q, sym, 0),
    }
}
thread_local! {
    /// The chosen color of folders
    static DIR: std::cell::Cell<Option<Col>> = const { std::cell::Cell::new(None) };
}
/// Folders of the Macs: 0 Big Sur to Sequoia, 1 Yosemite to Catalina, 2 Mavericks, 3 Tahoe on.
fn mac_folder(c: &mut Canvas, q: R, sym: &str, kind: u8) {
    let (w, h) = (q.w, q.h);
    let (back, a, b, ink, k) = match kind {
        1 => (0xa6dcfb, 0x93d4f9, 0x7cc5f3, 0x5fabdb, 3.),
        2 => (0x9db4ca, 0xb2c7da, 0x8da8c2, 0x7490ad, 2.5),
        3 => (0x5da8d9, 0x8accef, 0x63afde, 0x4a90c4, 7.),
        _ => (0x4a94cf, 0x8dcef8, 0x79c0ef, 0x589fd2, 6.),
    };
    let (back, a, b, ink) = match DIR.with(|d| d.get()) {
        Some(c) => (c.mix(Col::BLACK, 0.14), c.mix(Col::WHITE, 0.36), c.mix(Col::WHITE, 0.08), c.mix(Col::BLACK, 0.24)),
        None => (rgb(back), rgb(a), rgb(b), rgb(ink)),
    };
    let old = matches!(kind, 1 | 2);
    c.shadow(r(q.x + 1., q.y + h * 0.12, w - 2., h * 0.88), k, 5., 2., Col::BLACK.a(if old { 0.22 } else { 0.28 }));
    // the tab leans into the back
    let t = r(q.x + if old { 1. } else { 0. }, q.y, w * 0.36, h * 0.3);
    c.rr4(t, [k, k, 0., 0.], back);
    c.poly(&[(t.right() - k, q.y), (t.right() + h * 0.11, q.y + h * 0.13), (t.right() - k, q.y + h * 0.13)], back);
    c.rr(r(q.x, q.y + h * 0.10, w, h * 0.7), k, back);
    if kind == 3 {
        c.rr(r(q.x + w * 0.05, q.y + h * 0.155, w * 0.90, h * 0.3), 3., Col::WHITE.a(0.88))
    }
    let f = r(q.x, q.y + h * if old { 0.17 } else { 0.215 }, w, h * if old { 0.83 } else { 0.785 });
    if !old {
        c.rr(r(f.x, f.y - 1.4, f.w, 20.), k, Col::BLACK.a(0.16))
    }
    c.rr_grad(f, k, a, b, false);
    c.push(r(f.x, f.y, f.w, f.h * 0.3), 1.);
    c.stroke(f.inset(0.5), k, 1., Col::WHITE.a(if kind == 3 { 0.5 } else { 0.35 }));
    c.pop();
    if old {
        // two pressed lines along the foot
        for i in 0..2 {
            c.rect(r(f.x + 1., f.bottom() - 7. + i as f32 * 3.4, f.w - 2., 0.9), ink.a(0.35))
        }
    }
    if !sym.is_empty() {
        let y = f.cy() + if old { -1. } else { 0.5 };
        c.sym_w(sym, q.cx(), y + 0.8, w * 0.42, Col::WHITE.a(0.25), 1.9);
        c.sym_w(sym, q.cx(), y, w * 0.42, ink, 1.9)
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
        for (x, y, q, s) in [(37., 22., 11., 0xf4f6f9u32), (55., 18., 12., 0xffffff), (67., 25., 9., 0xf6c945), (46., 28., 11., 0x4f9df0), (60., 37., 11., 0xeef1f5), (38., 40., 10., 0xe6e9ee), (52., 46., 9., 0xef6a55)] {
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
        // one color all around carries on to the edge of the tile, whatever its outline
        assert!(matches!(fit(&pic(|c| c.circle(50., 50., 46., red))).kind, Shape::Disc(..)));
        let glyph = |c: &mut Canvas| { c.rr_grad(r(4., 4., 92., 92.), 30., rgb(0x5865f2), rgb(0x4752e0), false); c.circle(50., 50., 18., Col::WHITE) };
        let (Shape::Tile(a, _) | Shape::Disc(a, _)) = fit(&pic(glyph)).kind else { panic!("rounder corners") };
        assert!((a.0 as i32 - 0x58).abs() < 14 && a.2 > 200, "{a:?}");
        // several colors around the rim are a drawing, not a plate
        assert!(matches!(fit(&pic(|c| { c.circle(50., 50., 46., red); c.push(r(0., 0., 50., 100.), 1.); c.circle(50., 50., 46., rgb(0x20a040)); c.pop() })).kind, Shape::Round));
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
        let mut out = Canvas::new(1410, 1410, 1.);
        out.rr_grad(r(0., 0., 1410., 1410.), 0., rgb(0x9aa39a), rgb(0x54584f), true);
        let v: Vec<Pixmap> = vec![
            pic(|c| { c.rr_grad(r(6., 6., 88., 88.), 20., rgb(0x7b83ff), rgb(0x4752e0), false); c.circle(50., 50., 20., Col::WHITE) }),
            pic(|c| { c.circle(50., 50., 47., rgb(0x1ed760)); c.line(&[(30., 42.), (70., 46.)], 6., Col::BLACK); c.line(&[(33., 55.), (66., 58.)], 5., Col::BLACK) }),
            pic(|c| { c.rr_grad(r(4., 4., 92., 92.), 30., rgb(0x5865f2), rgb(0x5865f2), false); c.rr(r(28., 36., 44., 30.), 13., Col::WHITE); c.circle(41., 51., 4.6, rgb(0x5865f2)); c.circle(59., 51., 4.6, rgb(0x5865f2)) }),
            pic(|c| { c.rr_grad(r(3., 3., 94., 94.), 47., rgb(0x111d2e), rgb(0x1387b8), false); c.circle(64., 38., 13., Col::WHITE); c.line(&[(12., 58.), (38., 66.), (62., 44.)], 9., Col::WHITE) }),
            pic(|c| { c.poly(&[(20., 20.), (90., 8.), (90., 92.), (20., 80.), (60., 50.)], rgb(0x2080d8)) }),
            pic(|c| { c.rr(r(38., 38., 24., 24.), 3., rgb(0x20a060)); c.line(&[(44., 50.), (56., 50.)], 3., Col::WHITE) }),
            pic(|c| { c.rect(r(0., 0., 100., 100.), rgb(0x181818)); c.circle(50., 50., 26., rgb(0xe03030)) }),
        ];
        let keys = ["finder", "apps", "settings", "sysmon", "calc", "notes", "term", "photos", "camera", "clock", "calendar", "mail", "maps", "weather", "music", "video", "store", "paint", "snip", "voice", "help", "docs", "about"];
        let all = [(IconStyle::Default, false), (IconStyle::Default, true), (IconStyle::Dark, true), (IconStyle::Clear, true), (IconStyle::Clear, false), (IconStyle::Tinted, true), (IconStyle::Tinted, false)];
        for (j, (st, dark)) in all.into_iter().enumerate() {
            for i in 0..keys.len() + v.len() {
                let mut t = Canvas::new(256, 256, 2.56);
                let d = Dress { st, dark, tint: rgb(0x0a72f5), glass: std::env::var_os("FLAT").is_none() };
                if i < keys.len() { draw_app(&mut t, keys[i], "x", None, d, Fam::Mac, 0) } else { draw_app(&mut t, "x", "x", Some(&v[i - keys.len()]), d, Fam::Mac, 0) }
                let n = keys.len() as f32 / 2.;
                let (x, y) = ((i as f32) % 14., (i / 14) as f32);
                let _ = n;
                out.image(&t.px, r(6. + x * 100., 5. + (j as f32 * 2. + y) * 100., 98., 98.), 1.);
            }
        }
        out.px.save_png("/tmp/sheet.png").unwrap();
    }
}

/// A round of all colors, for "one of your own".
pub fn wheel(c: &mut Canvas, x: f32, y: f32, r: f32) {
    use std::f32::consts::TAU;
    let hue = |h: f32| { let f = |n: f32| { let k = (n + h * 6.) % 6.; 255. * (1. - k.min(4. - k).clamp(0., 1.)) }; Col(f(5.) as u8, f(3.) as u8, f(1.) as u8, 255) };
    for i in 0..36 {
        let a = |i: f32| i / 36. * TAU;
        let (p, q) = (a(i as f32 - 0.08), a(i as f32 + 1.08));
        c.poly(&[(x, y), (x + r * p.cos(), y + r * p.sin()), (x + r * q.cos(), y + r * q.sin())], hue(i as f32 / 36.).mix(Col::WHITE, 0.12))
    }
}
