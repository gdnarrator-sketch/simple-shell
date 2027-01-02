//! Software renderer: anti-aliased shapes, continuous corners, text, shadows and glass.
//! All public coordinates are logical points; `Canvas::s` converts to device pixels.
use ab_glyph::{Font as _, FontRef, GlyphId, ScaleFont, VariableFont};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use tiny_skia::*;

pub use crate::record::Pic;
use crate::record::{Keep, Op, Rec};
pub use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Col(pub u8, pub u8, pub u8, pub u8);
pub const fn rgb(v: u32) -> Col {
    Col((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}
impl Col {
    pub const CLEAR: Col = Col(0, 0, 0, 0);
    pub const WHITE: Col = rgb(0xffffff);
    pub const BLACK: Col = rgb(0);
    /// Multiply alpha.
    pub fn a(self, a: f32) -> Col {
        Col(self.0, self.1, self.2, (self.3 as f32 * a.clamp(0., 1.)) as u8)
    }
    pub fn mix(self, o: Col, t: f32) -> Col {
        let t = t.clamp(0., 1.);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Col(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2), m(self.3, o.3))
    }
    fn sk(self) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, self.3)
    }
    pub fn luma(self) -> f32 {
        (self.0 as f32 * 0.299 + self.1 as f32 * 0.587 + self.2 as f32 * 0.114) / 255.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}
impl R {
    pub fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.x + self.w && p.1 < self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.
    }
    pub fn inset(&self, d: f32) -> R {
        r(self.x + d, self.y + d, (self.w - 2. * d).max(0.), (self.h - 2. * d).max(0.))
    }
    pub fn off(&self, dx: f32, dy: f32) -> R {
        r(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn lerp(&self, o: R, t: f32) -> R {
        let m = |a: f32, b: f32| a + (b - a) * t;
        r(m(self.x, o.x), m(self.y, o.y), m(self.w, o.w), m(self.h, o.h))
    }
    pub fn isect(&self, o: R) -> R {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        r(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.))
    }
    pub fn center(cx: f32, cy: f32, w: f32, h: f32) -> R {
        r(cx - w / 2., cy - h / 2., w, h)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    L,
    C,
    Rt,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct F(pub f32, pub u16);
pub const LIGHT: u16 = 300;
pub const REG: u16 = 400;
pub const MED: u16 = 500;
pub const SEMI: u16 = 600;
pub const BOLD: u16 = 700;

// ---------------------------------------------------------------- text

struct Face {
    ab: FontRef<'static>,
    hb: rustybuzz::Face<'static>,
}
impl Face {
    fn load(data: &'static [u8], idx: u32, wght: Option<(f32, f32)>) -> Option<Face> {
        let mut ab = FontRef::try_from_slice_and_index(data, idx).ok()?;
        let mut hb = rustybuzz::Face::from_slice(data, idx)?;
        if let Some((w, o)) = wght {
            ab.set_variation(b"wght", w);
            ab.set_variation(b"opsz", o);
            hb.set_variations(&[
                rustybuzz::Variation { tag: rustybuzz::ttf_parser::Tag::from_bytes(b"wght"), value: w },
                rustybuzz::Variation { tag: rustybuzz::ttf_parser::Tag::from_bytes(b"opsz"), value: o },
            ]);
        }
        Some(Face { ab, hb })
    }
}
struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    cov: Vec<u8>,
}
type Run = Rc<(Vec<(u8, u16, f32, f32)>, f32)>; // (face, glyph, x, y-offset) and advance, in em-relative px
pub struct Fonts {
    main: &'static [u8],
    /// One of the system's own families: 1 Segoe UI for the Windows styles, 2 Helvetica, 3 Lucida for the older Macs
    kin: u8,
    faces: Vec<Option<Face>>, // 0..8 main weights, 8.. fallbacks
    fallback_paths: Vec<String>,
    keys: HashMap<(u16, bool), u8>,
    runs: HashMap<(String, u32, u16), Run>,
    glyphs: HashMap<(u8, u16, u32, u8), Option<Rc<Glyph>>>,
    /// The colored one, once an emoji came by
    emoji: Option<Option<rustybuzz::Face<'static>>>,
    pics: HashMap<(u16, u32), Option<Rc<(Pixmap, i32, i32)>>>,
    emoji_file: Option<String>,
    want: (Option<std::path::PathBuf>, Option<std::path::PathBuf>, bool),
}
/// Stands for the emoji font among the faces.
const EMOJI: u8 = 255;
/// Large files stay outside of our sealed apps, which never need them: the shell draws and measures for them.
macro_rules! outside {
    ($($f:tt)+) => {{
        #[cfg(target_arch = "wasm32")]
        let b: &[u8] = &[];
        #[cfg(not(target_arch = "wasm32"))]
        let b: &[u8] = include_bytes!($($f)+);
        b
    }};
}
pub(crate) use outside;
static INTER: &[u8] = outside!("../assets/InterVariable.ttf");
static SCRIPT: &[u8] = outside!("../assets/Script.ttf");
static MONOFACE: &[u8] = outside!("../assets/Mono.ttf");
/// Handwritten face used by the setup greeting
pub const HAND: u16 = 1;
/// Every letter equally wide: 0.6 of the size
pub const MONO: u16 = 2;
static EPOCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Changes whenever the same string would come out looking different.
pub(crate) fn text_epoch() -> u32 {
    EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}
/// Dresses all text for the settings: which typeface, and which emoji.
pub fn use_fonts(c: &crate::config::Config) {
    let (main, emoji) = (crate::fonts::wanted(c), crate::fonts::emoji(c));
    use crate::config::{Fam, Look};
    use_kin(match c.look {
        _ if !c.font.is_empty() => 0,
        Look::Yosemite => 2,
        Look::Mavericks => 3,
        l if matches!(l.fam(), Fam::Win10 | Fam::Win7) => 1,
        _ => 0,
    });
    FONTS.with(|f| {
        let mut f = f.borrow_mut();
        let plain = c.font == "inter";
        if f.want == (main.clone(), emoji.clone(), plain) {
            return;
        }
        f.main = main.as_ref().and_then(|p| map_font(&p.to_string_lossy())).filter(|d| rustybuzz::Face::from_slice(d, 0).is_some()).unwrap_or_else(|| if plain { INTER } else { own_main() });
        f.emoji_file = emoji.as_ref().map(|p| p.to_string_lossy().into_owned());
        f.want = (main, emoji, plain);
        EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        (f.emoji, f.pics) = (None, HashMap::new());
        f.keys.clear();
        f.runs.clear();
        f.glyphs.clear();
        f.faces.clear()
    })
}
/// Switches interface text to one of the system's own families, when it is there.
fn use_kin(on: u8) {
    FONTS.with(|f| {
        let mut f = f.borrow_mut();
        if f.kin != on {
            f.kin = on;
            EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            f.keys.clear();
            f.runs.clear();
            f.glyphs.clear();
            f.faces.clear();
        }
    })
}

/// A font file in the system's own cache instead of a private copy; the big ones are 10 to 20 MB each.
fn map_font(p: &str) -> Option<&'static [u8]> {
    let f = std::fs::File::open(p).ok()?;
    // SAFETY: fonts in use can't be written to, and the mapping lives as long as the program
    let m = unsafe { memmap2::Mmap::map(&f) }.ok()?;
    Some(&Box::leak(Box::new(m))[..])
}
fn sf_candidates() -> Vec<String> {
    let mut v = vec![];
    for (k, sub) in [("WINDIR", "Fonts"), ("LOCALAPPDATA", "Microsoft\\Windows\\Fonts")] {
        if let Ok(b) = std::env::var(k) {
            for f in ["SF-Pro.ttf", "SFPro.ttf", "SF-Pro-Text.ttf"] {
                v.push(format!("{b}\\{sub}\\{f}"));
            }
        }
    }
    v
}
fn segoe(w: u16, big: bool) -> Option<Face> {
    thread_local! { static D: RefCell<HashMap<&'static str, Option<&'static [u8]>>> = RefCell::new(HashMap::new()); }
    let f = match w {
        700.. => "segoeuib.ttf",
        600..=699 => "seguisb.ttf",
        300..=349 => "segoeuil.ttf",
        _ if big && w < 400 => "segoeuil.ttf",
        _ => "segoeui.ttf",
    };
    let d = D.with(|d| {
        *d.borrow_mut().entry(f).or_insert_with(|| {
            let p = format!("{}\\Fonts\\{f}", std::env::var("WINDIR").ok()?);
            map_font(&p)
        })
    })?;
    Face::load(d, 0, None)
}
/// Helvetica and Lucida, as far as the system has them. They come as one file per weight, or as a collection.
fn elder(kin: u8, w: u16) -> Option<Face> {
    thread_local! { static D: RefCell<HashMap<String, Option<&'static [u8]>>> = RefCell::new(HashMap::new()); }
    let bold = w >= 600;
    let win = |f: &str| format!("{}\\Fonts\\{f}", std::env::var("WINDIR").unwrap_or_default());
    let p = match (cfg!(windows), kin, bold) {
        (true, 2, false) => win("arial.ttf"),
        (true, 2, true) => win("arialbd.ttf"),
        (true, _, false) => win("l_10646.ttf"),
        (true, _, true) => win("segoeuib.ttf"),
        (_, 2, _) => "/System/Library/Fonts/HelveticaNeue.ttc".into(),
        _ => "/System/Library/Fonts/LucidaGrande.ttc".into(),
    };
    let d = D.with(|d| *d.borrow_mut().entry(p.clone()).or_insert_with(|| map_font(&p)))?;
    use rustybuzz::ttf_parser as t;
    let n = t::fonts_in_collection(d).unwrap_or(1);
    let i = (0..n).filter_map(|i| Some((i, t::Face::parse(d, i).ok()?))).filter(|(_, f)| !f.is_italic() && f.width() == t::Width::Normal).min_by_key(|(_, f)| f.weight().to_number().abs_diff(w))?.0;
    Face::load(d, i, None)
}
/// A system-installed SF Pro is used when somebody has one; otherwise the bundled Inter.
/// Whether SF Pro is in the system itself.
pub fn has_sf() -> bool { !std::ptr::eq(own_main(), INTER) }
fn own_main() -> &'static [u8] {
    static M: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();
    M.get_or_init(|| sf_candidates().iter().find_map(|p| map_font(p).filter(|d| rustybuzz::Face::from_slice(d, 0).is_some())).unwrap_or(INTER))
}
impl Fonts {
    fn new() -> Self {
        let main = own_main();
        let win = std::env::var("WINDIR").unwrap_or_default() + "\\Fonts\\";
        let mut fp: Vec<String> =
            ["segoeui.ttf", "seguisym.ttf", "msyh.ttc", "YuGothM.ttc", "malgun.ttf", "Nirmala.ttc", "seguiemj.ttf"]
                .iter()
                .map(|f| format!("{win}{f}"))
                .collect();
        if cfg!(not(windows)) {
            fp = vec!["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into()];
        }
        Fonts { main, kin: 0, faces: vec![], fallback_paths: fp, keys: HashMap::new(), runs: HashMap::new(), glyphs: HashMap::new(), emoji: None, pics: HashMap::new(), emoji_file: None, want: Default::default() }
    }
    fn face(&mut self, size: f32, w: u16) -> u8 {
        let big = size >= 20.;
        if let Some(k) = self.keys.get(&(w, big)) {
            return *k;
        }
        let f = if w == HAND {
            Face::load(SCRIPT, 0, None)
        } else if w == MONO {
            Face::load(MONOFACE, 0, None)
        } else {
            let seg = match self.kin { 0 => None, 1 => segoe(w, big), k => elder(k, w) };
            seg.or_else(|| Face::load(self.main, 0, Some((w as f32, if big { 32. } else { 14. }))))
        };
        self.faces.push(f);
        let k = self.faces.len() as u8 - 1;
        self.keys.insert((w, big), k);
        k
    }
    fn fallback(&mut self, ch: char) -> Option<u8> {
        for i in 0..self.fallback_paths.len() {
            let key = (60000 + i as u16, false);
            let k = match self.keys.get(&key) {
                Some(k) => *k,
                None => {
                    let f = map_font(&self.fallback_paths[i]).and_then(|d| Face::load(d, 0, None));
                    self.faces.push(f);
                    let k = self.faces.len() as u8 - 1;
                    self.keys.insert(key, k);
                    k
                }
            };
            if let Some(f) = &self.faces[k as usize] {
                if f.ab.glyph_id(ch).0 != 0 {
                    return Some(k);
                }
            }
        }
        None
    }
    fn emoji(&mut self) -> Option<&rustybuzz::Face<'static>> {
        let own = &self.emoji_file;
        self.emoji.get_or_insert_with(|| own.iter().chain(&crate::emoji::files()).find_map(|p| rustybuzz::Face::from_slice(map_font(p)?, 0))).as_ref()
    }
    fn emoji_pic(&mut self, g: u16, px: f32) -> Option<Rc<(Pixmap, i32, i32)>> {
        let key = (g, (px * 4.) as u32);
        if let Some(p) = self.pics.get(&key) {
            return p.clone();
        }
        if self.pics.len() > 600 {
            self.pics.clear()
        }
        let p = self.emoji().and_then(|f| crate::emoji::draw(f, g, px)).map(Rc::new);
        self.pics.insert(key, p.clone());
        p
    }
    fn shape(&mut self, s: &str, f: F) -> Run {
        let key = (s.to_string(), (f.0 * 64.) as u32, f.1);
        if let Some(run) = self.runs.get(&key) {
            return run.clone();
        }
        if self.runs.len() > 6000 {
            self.runs.clear();
        }
        let main = self.face(f.0, f.1);
        // split into spans by face coverage
        let mut spans: Vec<(u8, String)> = vec![];
        let mut it = s.chars().peekable();
        let mut last = '\0';
        while let Some(ch) = it.next() {
            // a plain look first: most text has none
            if ch as u32 > 0xa8 {
                let more = spans.last().is_some_and(|x| x.0 == EMOJI) && crate::emoji::goes_on(last, ch);
                if more || crate::emoji::begins(ch, it.peek().copied()) && self.emoji().is_some_and(|f| f.glyph_index(ch).is_some()) {
                    last = ch;
                    match spans.last_mut() {
                        Some((EMOJI, t)) => t.push(ch),
                        _ => spans.push((EMOJI, ch.to_string())),
                    }
                    continue;
                }
            }
            last = ch;
            if ch.is_control() || ch == '\u{200d}' || ch == '\u{fe0f}' || ch == '\u{200e}' || ch == '\u{200f}' {
                continue;
            }
            let ok = self.faces[main as usize].as_ref().map_or(false, |x| x.ab.glyph_id(ch).0 != 0);
            let face = if ok || ch == ' ' { main } else { self.fallback(ch).unwrap_or(main) };
            match spans.last_mut() {
                Some((k, t)) if *k == face => t.push(ch),
                _ => spans.push((face, ch.to_string())),
            }
        }
        let mut out = vec![];
        let mut x = 0.;
        for (k, t) in spans {
            if k == EMOJI {
                let Some(face) = self.emoji() else { continue };
                let mut b = rustybuzz::UnicodeBuffer::new();
                b.push_str(&t);
                b.guess_segment_properties();
                let g = rustybuzz::shape(face, &[], b);
                let sc = f.0 / face.units_per_em() as f32;
                for (i, p) in g.glyph_infos().iter().zip(g.glyph_positions()) {
                    if i.glyph_id != 0 && p.x_advance > 0 {
                        out.push((k, i.glyph_id as u16, x, 0.));
                        x += p.x_advance as f32 * sc
                    }
                }
                continue;
            }
            let Some(face) = &self.faces[k as usize] else { continue };
            let mut b = rustybuzz::UnicodeBuffer::new();
            b.push_str(&t);
            b.guess_segment_properties();
            let g = rustybuzz::shape(&face.hb, &[], b);
            let sc = f.0 / face.hb.units_per_em() as f32;
            // SF-like tracking: slightly tighter at text sizes
            let track = if k == main && f.1 != MONO { f.0 * if f.0 >= 20. { -0.012 } else { -0.006 } } else { 0. };
            for (i, p) in g.glyph_infos().iter().zip(g.glyph_positions()) {
                out.push((k, i.glyph_id as u16, x + p.x_offset as f32 * sc, -p.y_offset as f32 * sc));
                x += p.x_advance as f32 * sc + track;
            }
        }
        let run: Run = Rc::new((out, x));
        self.runs.insert(key, run.clone());
        run
    }
    fn glyph(&mut self, k: u8, g: u16, px: f32, sub: u8) -> Option<Rc<Glyph>> {
        let key = (k, g, (px * 64.) as u32, sub);
        if let Some(x) = self.glyphs.get(&key) {
            return x.clone();
        }
        if self.glyphs.len() > 8000 {
            self.glyphs.clear();
        }
        let res = (|| {
            let face = self.faces[k as usize].as_ref()?;
            let upem = face.ab.units_per_em()?;
            let scale = px * face.ab.height_unscaled() / upem;
            let sf = face.ab.as_scaled(scale);
            let gl = GlyphId(g).with_scale_and_position(sf.scale(), ab_glyph::point(sub as f32 / 4., 0.));
            let o = face.ab.outline_glyph(gl)?;
            let b = o.px_bounds();
            let (w, h) = (b.width() as usize, b.height() as usize);
            let mut cov = vec![0u8; w * h];
            o.draw(|x, y, c| {
                let i = y as usize * w + x as usize;
                if i < cov.len() {
                    cov[i] = (c.min(1.) * 255.) as u8
                }
            });
            Some(Rc::new(Glyph { x: b.min.x as i32, y: b.min.y as i32, w, h, cov }))
        })();
        self.glyphs.insert(key, res.clone());
        res
    }
}
thread_local! { static FONTS: RefCell<Fonts> = RefCell::new(Fonts::new()); }

/// How wide words are, in the language of the person.
pub fn measure(s: &str, f: F) -> f32 { raw_measure(&crate::tongue::tr(s), f) }
/// As it is written.
pub fn raw_measure(s: &str, f: F) -> f32 {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::measure(s, f);
    #[cfg(not(target_arch = "wasm32"))]
    FONTS.with(|x| x.borrow_mut().shape(s, f).1)
}
/// Shorten with an ellipsis so the string fits `w`.
/// How light turns to dark: quick to start, soft at the end (the curve .25, .1, .25, 1).
pub fn ease(t: f32) -> f32 {
    if t <= 0. { return 0. }
    if t >= 1. { return 1. }
    let at = |u: f32, a: f32, b: f32| { let v = 1. - u; 3. * v * v * u * a + 3. * v * u * u * b + u * u * u };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..22 { let u = (lo + hi) / 2.; if at(u, 0.25, 0.25) < t { lo = u } else { hi = u } }
    at((lo + hi) / 2., 0.1, 1.)
}
#[cfg(test)]
mod curve {
    /// Read off the recording of how it should look: seconds since it began, and how much of the way was done.
    #[test]
    fn light_turns_to_dark_as_recorded() {
        for (s, p) in [(0.028, 0.049), (0.045, 0.094), (0.062, 0.151), (0.078, 0.231), (0.112, 0.392), (0.137, 0.537), (0.153, 0.603), (0.17, 0.665), (0.203, 0.754), (0.253, 0.843), (0.303, 0.909), (0.353, 0.959), (0.403, 0.982)] {
            let e = super::ease(s / 0.45);
            assert!((e - p as f32).abs() < 0.035, "at {s} s: {e} instead of {p}")
        }
    }
}
pub fn fit(s: &str, f: F, w: f32, middle: bool) -> String { crate::tongue::own(&raw_fit(&crate::tongue::tr(s), f, w, middle)).into_owned() }
fn raw_fit(s: &str, f: F, w: f32, middle: bool) -> String {
    if raw_measure(s, f) <= w + 0.5 {
        return s.to_string();
    }
    let ch: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, ch.len());
    let make = |n: usize| -> String {
        if middle {
            let a = n.div_ceil(2);
            let b = n / 2;
            ch[..a].iter().collect::<String>() + "…" + ch[ch.len() - b..].iter().collect::<String>().as_str()
        } else {
            ch[..n].iter().collect::<String>().trim_end().to_string() + "…"
        }
    };
    while lo < hi {
        let m = (lo + hi + 1) / 2;
        if raw_measure(&make(m), f) <= w {
            lo = m
        } else {
            hi = m - 1
        }
    }
    make(lo)
}
pub fn wrap(s: &str, f: F, w: f32, max: usize) -> Vec<String> {
    let mut l = raw_wrap(&crate::tongue::tr(s), f, w, max);
    if !crate::tongue::english() { for t in &mut l { *t = crate::tongue::own(t).into_owned() } }
    l
}
pub fn raw_wrap(s: &str, f: F, w: f32, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for para in s.lines() {
        let mut cur = String::new();
        for word in para.split(' ') {
            let t = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if raw_measure(&t, f) <= w || cur.is_empty() {
                cur = t
            } else {
                lines.push(std::mem::replace(&mut cur, word.to_string()));
            }
            // break words that are too long on their own
            while raw_measure(&cur, f) > w && cur.chars().count() > 1 && lines.len() < max {
                let ch: Vec<char> = cur.chars().collect();
                let mut n = ch.len();
                while n > 1 && raw_measure(&ch[..n].iter().collect::<String>(), f) > w {
                    n -= 1
                }
                lines.push(ch[..n].iter().collect());
                cur = ch[n..].iter().collect();
            }
        }
        lines.push(cur);
    }
    if lines.len() > max {
        let rest = lines[max - 1..].join(" ");
        lines.truncate(max - 1);
        lines.push(raw_fit(&rest, f, w, false));
    }
    lines
}

// ---------------------------------------------------------------- symbols

thread_local! { static MARK: RefCell<Option<Rc<Pixmap>>> = const { RefCell::new(None) }; static MARKS: RefCell<HashMap<u32, Rc<Pixmap>>> = RefCell::new(HashMap::new()); }
/// Another picture in place of the SimpleOS mark, everywhere it appears.
pub fn own_mark(p: Option<Rc<Pixmap>>) {
    MARK.with(|m| *m.borrow_mut() = p);
    MARKS.with(|m| m.borrow_mut().clear())
}
/// The mark at the size it's drawn, so it stays crisp when small.
fn small(p: &Rc<Pixmap>, px: u32) -> Rc<Pixmap> {
    if px == 0 || px >= p.width() {
        return p.clone();
    }
    MARKS.with(|m| m.borrow_mut().entry(px).or_insert_with(|| Rc::new(shrink((**p).clone(), px))).clone())
}
static ICONS: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/icons");
/// Whether there is a symbol by that name
pub fn has_sym(n: &str) -> bool {
    ICONS.get_file(format!("{n}.svg")).is_some()
}
thread_local! { static SYMS: RefCell<HashMap<(String, u32, u32), Option<Rc<Pixmap>>>> = RefCell::new(HashMap::new()); }

/// Rasterised monochrome symbol. A leading `*` fills the shape.
fn symbol(name: &str, px: u32, sw: f32) -> Option<Rc<Pixmap>> {
    let key = (name.to_string(), px, (sw * 100.) as u32);
    SYMS.with(|m| {
        if let Some(v) = m.borrow().get(&key) {
            return v.clone();
        }
        let v = (|| {
            let (fill, n) = match name.strip_prefix('*') {
                Some(n) => (true, n),
                None => (false, name),
            };
            let src = ICONS.get_file(format!("{n}.svg"))?.contents_utf8()?;
            let mut s = src.replace("currentColor", "#fff").replace("stroke-width=\"2\"", &format!("stroke-width=\"{sw}\""));
            if fill {
                s = s.replacen("fill=\"none\"", "fill=\"#fff\"", 1);
            }
            let t = resvg::usvg::Tree::from_str(&s, &resvg::usvg::Options::default()).ok()?;
            let mut p = Pixmap::new(px, px)?;
            let k = px as f32 / 24.;
            resvg::render(&t, Transform::from_scale(k, k), &mut p.as_mut());
            Some(Rc::new(p))
        })();
        if m.borrow().len() > 1500 {
            m.borrow_mut().clear()
        }
        m.borrow_mut().insert(key, v.clone());
        v
    })
}

// ---------------------------------------------------------------- backdrop

/// What is behind the shell, in screen device pixels: a small blurred copy, and the picture itself.
pub struct Backdrop {
    pub x: f32,
    pub y: f32,
    pub ds: f32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 3]>,
    /// As `px`, blurred only a little: what the body of clear glass looks like
    pub mid: Vec<[f32; 3]>,
    /// The picture and its scale, shared with whoever made it; what clear glass shows and bends
    pub full: Option<(Arc<Pixmap>, f32)>,
    pub id: u64,
    /// How wide `mid` is blurred, in pixels
    near: f32,
    /// The widest blur, made when a piece of `Real` glass first asks for it
    wide: std::sync::OnceLock<Wide>,
}
/// A small, very soft copy: its pixels, width, height and how many screen pixels one of them covers.
type Wide = (Vec<[f32; 3]>, usize, usize, f32);
impl Backdrop {
    pub fn new(src: &Arc<Pixmap>, x: f32, y: f32, blur: f32) -> Arc<Backdrop> {
        Self::scaled(src, x, y, blur, 1.)
    }
    /// As `new`, for a source captured at 1/k of screen resolution.
    pub fn scaled(src: &Arc<Pixmap>, x: f32, y: f32, blur: f32, k: f32) -> Arc<Backdrop> {
        static ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let blur = blur / k;
        let ds = if blur < 5. { 2usize } else { 4 };
        let (sw, sh) = (src.width() as usize, src.height() as usize);
        let (w, h) = ((sw / ds).max(1), (sh / ds).max(1));
        let d = src.data();
        let mut px = vec![[0f32; 3]; w * h];
        let rows = |j0: usize, out: &mut [[f32; 3]]| {
            for (j, row) in out.chunks_exact_mut(w).enumerate() {
                let j = j + j0;
                let v1 = (j * ds + ds).min(sh);
                for (i, o) in row.iter_mut().enumerate() {
                    let u1 = (i * ds + ds).min(sw);
                    let mut a = [0u32; 3];
                    for yy in j * ds..v1 {
                        let l = yy * sw * 4;
                        for c in d[l + i * ds * 4..l + u1 * 4].chunks_exact(4) {
                            a[0] += c[0] as u32;
                            a[1] += c[1] as u32;
                            a[2] += c[2] as u32;
                        }
                    }
                    let n = 1. / ((v1 - j * ds) * (u1 - i * ds)).max(1) as f32;
                    *o = [a[0] as f32 * n, a[1] as f32 * n, a[2] as f32 * n];
                }
            }
        };
        let part = h.div_ceil(if w * h > 60_000 { 4 } else { 1 });
        std::thread::scope(|s| {
            let mut parts = px.chunks_mut(part * w).enumerate();
            let first = parts.next();
            for (n, p) in parts {
                let rows = &rows;
                s.spawn(move || rows(n * part, p));
            }
            if let Some((_, p)) = first {
                rows(0, p)
            }
        });
        let rad = (blur / ds as f32).round() as usize;
        // on the way to the full blur lies the slight one
        let near = ((((blur * MID / ds as f32).powi(2) * 6. + 1.).sqrt() - 1.) / 2.).round().min(rad as f32) as usize;
        let mut mid = vec![];
        if rad > 0 {
            let mut tmp = px.clone();
            for _ in 0..2 {
                boxblur(&px, &mut tmp, w, h, near, true);
                boxblur(&tmp, &mut px, w, h, near, false);
            }
            mid = px.clone();
            for _ in 0..3 {
                boxblur(&px, &mut tmp, w, h, rad, true);
                boxblur(&tmp, &mut px, w, h, rad, false);
            }
        }
        Arc::new(Backdrop { x, y, ds: ds as f32 * k, w, h, px, mid, full: Some((src.clone(), k)), id: ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed), near: ((2. * near as f32 + 1.).powi(2) / 6. - 1. / 6.).sqrt() * ds as f32 * k, wide: Default::default() })
    }
    /// The unblurred picture.
    #[inline]
    pub fn clear(&self, sx: f32, sy: f32) -> [f32; 3] {
        let Some((p, k)) = &self.full else { return self.sample(sx, sy) };
        let (w, h) = (p.width() as usize, p.height() as usize);
        let fx = ((sx - self.x) / k - 0.5).clamp(0., w as f32 - 1.001);
        let fy = ((sy - self.y) / k - 0.5).clamp(0., h as f32 - 1.001);
        let (x, y) = (fx as usize, fy as usize);
        let (u, v) = (fx - x as f32, fy - y as f32);
        let (x1, y1) = ((x + 1).min(w - 1), (y + 1).min(h - 1));
        let d = p.data();
        let at = |x: usize, y: usize| {
            let i = (y * w + x) * 4;
            [d[i] as f32, d[i + 1] as f32, d[i + 2] as f32]
        };
        let (a, b, c, e) = (at(x, y), at(x1, y), at(x, y1), at(x1, y1));
        let mut o = [0f32; 3];
        for i in 0..3 {
            let t = a[i] + (b[i] - a[i]) * u;
            let l = c[i] + (e[i] - c[i]) * u;
            o[i] = t + (l - t) * v;
        }
        o
    }
    #[inline]
    pub fn sample(&self, sx: f32, sy: f32) -> [f32; 3] {
        self.of(&self.px, sx, sy)
    }
    /// The slightly blurred copy.
    #[inline]
    pub fn near(&self, sx: f32, sy: f32) -> [f32; 3] {
        self.of(if self.mid.is_empty() { &self.px } else { &self.mid }, sx, sy)
    }
    #[inline]
    fn of(&self, px: &[[f32; 3]], sx: f32, sy: f32) -> [f32; 3] {
        let fx = ((sx - self.x) / self.ds - 0.5).clamp(0., self.w as f32 - 1.001);
        let fy = ((sy - self.y) / self.ds - 0.5).clamp(0., self.h as f32 - 1.001);
        let (x, y) = (fx as usize, fy as usize);
        let (u, v) = (fx - x as f32, fy - y as f32);
        let x1 = (x + 1).min(self.w - 1);
        let y1 = (y + 1).min(self.h - 1);
        let (a, b, c, d) =
            (px[y * self.w + x], px[y * self.w + x1], px[y1 * self.w + x], px[y1 * self.w + x1]);
        let mut o = [0f32; 3];
        for i in 0..3 {
            let t = a[i] + (b[i] - a[i]) * u;
            let l = c[i] + (d[i] - c[i]) * u;
            o[i] = t + (l - t) * v;
        }
        o
    }
    /// Only red, green or blue of it.
    #[inline]
    fn one(&self, px: &[[f32; 3]], sx: f32, sy: f32, c: usize) -> f32 {
        let fx = ((sx - self.x) / self.ds - 0.5).clamp(0., self.w as f32 - 1.001);
        let fy = ((sy - self.y) / self.ds - 0.5).clamp(0., self.h as f32 - 1.001);
        let (x, y) = (fx as usize, fy as usize);
        let (u, v) = (fx - x as f32, fy - y as f32);
        let (x1, a, b) = ((x + 1).min(self.w - 1), &px[y * self.w..], &px[(y + 1).min(self.h - 1) * self.w..]);
        let (t, l) = (a[x][c] + (a[x1][c] - a[x][c]) * u, b[x][c] + (b[x1][c] - b[x][c]) * u);
        t + (l - t) * v
    }
    #[inline]
    fn clear_one(&self, sx: f32, sy: f32, c: usize) -> f32 {
        let Some((p, k)) = &self.full else { return self.one(&self.px, sx, sy, c) };
        let (w, h) = (p.width() as usize, p.height() as usize);
        let fx = ((sx - self.x) / k - 0.5).clamp(0., w as f32 - 1.001);
        let fy = ((sy - self.y) / k - 0.5).clamp(0., h as f32 - 1.001);
        let (x, y) = (fx as usize, fy as usize);
        let (u, v) = (fx - x as f32, fy - y as f32);
        let (x1, d) = ((x + 1).min(w - 1), p.data());
        let (a, b) = (y * w, (y + 1).min(h - 1) * w);
        let at = |i: usize| d[i * 4 + c] as f32;
        let (t, l) = (at(a + x) + (at(a + x1) - at(a + x)) * u, at(b + x) + (at(b + x1) - at(b + x)) * u);
        t + (l - t) * v
    }
    /// Blurred `sigma` pixels far, whatever the rest of this is blurred.
    fn wide(&self, sigma: f32, sx: f32, sy: f32) -> [f32; 3] {
        let (px, w, h, ds) = self.wide.get_or_init(|| {
            let (src, n) = (if self.mid.is_empty() { &self.px } else { &self.mid }, 4usize);
            let (w, h) = (self.w.div_ceil(n), self.h.div_ceil(n));
            let mut px = vec![[0f32; 3]; w * h];
            for (i, o) in px.iter_mut().enumerate() {
                let (x0, y0) = (i % w * n, i / w * n);
                let (x1, y1) = ((x0 + n).min(self.w), (y0 + n).min(self.h));
                for y in y0..y1 { for c in &src[y * self.w + x0..y * self.w + x1] { for j in 0..3 { o[j] += c[j] } } }
                let m = 1. / ((x1 - x0) * (y1 - y0)) as f32;
                for v in o { *v *= m }
            }
            let ds = self.ds * n as f32;
            // three boxes of this half width come to `sigma`
            let rad = (((sigma / ds).powi(2) * 4. + 1.).sqrt() / 2. - 0.5).round().max(1.) as usize;
            let mut tmp = px.clone();
            for _ in 0..3 { boxblur(&px, &mut tmp, w, h, rad, true); boxblur(&tmp, &mut px, w, h, rad, false) }
            (px, w, h, ds)
        });
        let (fx, fy) = (((sx - self.x) / ds - 0.5).clamp(0., (*w as f32 - 1.001).max(0.)), ((sy - self.y) / ds - 0.5).clamp(0., (*h as f32 - 1.001).max(0.)));
        let (x, y) = (fx as usize, fy as usize);
        let (u, v, x1, y1) = (fx - x as f32, fy - y as f32, (x + 1).min(w - 1), (y + 1).min(h - 1));
        let (a, b, c, d) = (px[y * w + x], px[y * w + x1], px[y1 * w + x], px[y1 * w + x1]);
        std::array::from_fn(|i| { let (t, l) = (a[i] + (b[i] - a[i]) * u, c[i] + (d[i] - c[i]) * u); t + (l - t) * v })
    }
    /// Mean luminance (0..1) under a screen rectangle; used to pick legible menu bar text.
    pub fn luma(&self, x: f32, y: f32, w: f32, h: f32) -> f32 {
        let mut s = 0.;
        for j in 0..4 {
            for i in 0..12 {
                let c = self.sample(x + w * (i as f32 + 0.5) / 12., y + h * (j as f32 + 0.5) / 4.);
                s += (c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114) / 255.;
            }
        }
        s / 48.
    }
}
fn boxblur(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: usize, h: usize, rad: usize, horiz: bool) {
    let (n, m) = if horiz { (w, h) } else { (h, w) };
    let k = 1. / (2 * rad + 1) as f32;
    let at = |i: usize, l: usize| if horiz { l * w + i } else { i * w + l };
    for l in 0..m {
        let mut a = [0f32; 3];
        for i in 0..=2 * rad {
            let p = src[at(i.saturating_sub(rad).min(n - 1), l)];
            for c in 0..3 {
                a[c] += p[c]
            }
        }
        for i in 0..n {
            let o = at(i, l);
            for c in 0..3 {
                dst[o][c] = a[c] * k
            }
            let p = src[at((i + rad + 1).min(n - 1), l)];
            let q = src[at(i.saturating_sub(rad), l)];
            for c in 0..3 {
                a[c] += p[c] - q[c]
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Glass {
    pub tint: Col,
    /// 0 = flat vibrancy, 1 = full Liquid Glass lensing
    pub lens: f32,
    pub rim: f32,
    pub sat: f32,
    /// 0 = clear, a half = slightly blurred, 1 = the middle shows only the blurred copy
    pub frost: f32,
    /// How the sides of the rim look: 0 = as bright as the top, 1 = a thin dark line. 2 is the same as 1, but light keeps
    /// its colors together at the edge
    pub side: f32,
}
/// Which half of a panel is being drawn while its glass comes up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Melt {
    /// The glass itself, this strong from 0 to 1; true if what is around it is blurred already
    Glass(f32, bool),
    /// Everything on it
    Rest,
}
impl Glass {
    /// The same glass on its way: it bends less, is clearer, and its rim is fainter. At 0 there is none.
    pub fn weaker(self, k: f32, soft: bool) -> Glass {
        let least = if soft { self.frost.min(0.5) } else { 0. };
        if self.side > 2.5 { return Glass { tint: self.tint.a(k), lens: self.lens * k, rim: self.rim * k, frost: self.frost * k, ..self } }
        Glass { tint: self.tint.a(k), lens: self.lens * k, rim: self.rim * k, sat: 1. + (self.sat - 1.) * k, frost: least + (self.frost - least) * k, side: if self.side > 1. { self.side } else { self.side * k } }
    }
    /// The same piece with a finger on it, `p` from 0 to 1. Only the measured material answers to it.
    pub fn pressed(self, p: f32) -> Glass { if self.side > 2.5 { Glass { sat: HELD + p.clamp(0., 1.), ..self } } else { self } }
    /// Where a pressed piece lies: on a Mac it grows by three points on its longer side, whatever its size.
    pub fn grown(q: R, p: f32) -> R {
        let m = q.w.max(q.h).max(1.);
        let k = (m + 3. * p) / m;
        R { x: q.x - q.w * (k - 1.) / 2., y: q.y - q.h * (k - 1.) / 2., w: q.w * k, h: q.h * k }
    }
    /// Whether it leans towards its own color where the picture behind would make its text hard to read.
    /// Smoky glass with white on it is dark enough by itself.
    fn minds(&self) -> bool {
        if self.side > 1. { return false }
        self.tint.luma() > 0.75 || self.tint.3 > 115
    }
}
/// The measured material has its own colors, so its `sat` says only, from here on, how hard it is pressed.
const HELD: f32 = 10.;
/// How far around itself a piece of glass has to look, in points: three times its widest blur.
pub(crate) const HERE: f32 = 48.;
/// How wide the slight blur is, for each point of the full one: two and a quarter points with the usual one.
const MID: f32 = 0.075;
/// How the newer glass bends, measured on a recording of it over many windows: at its very edge it shows what lies this
/// many points further in, and a third as much every `FALL` points towards its middle. So the outermost line of a tile
/// holds nearly all that is behind the tile, folded over.
const FOLD: f32 = 57.;
const FALL: f32 = 4.35;

/// Glass whose every rule was measured on a Mac with macOS 27: a thousand pictures of its own glass over test patterns,
/// for pieces from 12 to 620 points. The bend fits to 0.02 points; over ordinary pictures the colors are 1 to 4 steps
/// of 255 off. Chosen with `Glass::side` from 3 on.
///
/// * The edge is a quarter circle. Clear glass bends 0.65 of its smaller side deep and 0.36 wide, frosted glass 0.5 and
///   0.25, never more than 60 points deep and 20 wide.
/// * Both are two layers. Clear: 44 % sharp, 56 % blurred 2.35 points, both bent. Frosted: about 27 % nearly sharp and
///   bent, the rest blurred 16.5 points and **not** bent. Large pieces blur their sharp layer too.
/// * Brightness follows a curve that depends on the size. Color is kept apart from it.
/// * Light lies on edges that look up or down: a line just over a point wide, and a glow behind it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Real { Clear, Light, Dark, /** as the pieces of Control Center: shaped like the clear one, soft all through, and dark enough for white words */ Smoke, /** the Dock's: two layers like the clear one, a little darker and more colorful. True in dark mode */ Dock(bool) }
impl Real {
    /// How deep the picture bends at the very edge, and how wide that edge is, for a piece whose smaller side is `m`.
    fn bend(self, m: f32) -> (f32, f32) {
        match self { Real::Smoke => ((0.9 * m).min(60.), (0.36 * m).min(20.)), Real::Clear | Real::Dock(_) => ((0.65 * m).min(60.), (0.36 * m).min(20.)), _ => ((0.5 * m).min(60.), (0.25 * m).min(20.)) }
    }
    fn of(side: f32, dark: bool) -> Option<Real> { if side < 2.5 { None } else if side < 3.5 { Some(Real::Clear) } else if side > 5.5 { Some(Real::Dock(dark)) } else if side > 4.5 { Some(Real::Smoke) } else if dark { Some(Real::Dark) } else { Some(Real::Light) } }
}
/// Brightness out for brightness 0, 32, 64 .. 255 in, by the smaller side in points.
type Tones = [(f32, [f32; 9])];
const ON_LIGHT: &Tones = &[
    (12., [131., 146., 162., 178., 194., 210., 226., 242., 257.]), (28., [131., 146., 162., 178., 194., 210., 225.5, 241.5, 257.]),
    (44., [132., 148., 164., 180., 196., 212., 228.5, 245., 260.]), (60., [133., 148., 164., 181., 197., 213., 229., 245., 260.]),
    (88., [133., 149.3, 166., 182., 199., 215., 230., 246., 259.]), (110., [134., 150.3, 167., 184., 200.3, 216., 232., 246., 258.]),
    (150., [136., 153., 170.5, 187.5, 204.5, 220.5, 235., 248., 257.])];
const ON_DARK: &Tones = &[
    (12., [31., 60., 87., 111., 131., 148.5, 163., 174., 182.]), (60., [32., 61., 89., 113., 134., 151., 166., 177., 185.]),
    (72., [32., 61., 88., 111., 130., 146., 158., 167., 172.]), (88., [32., 60., 85., 106.7, 123.3, 136., 144., 148., 147.]),
    (100., [32., 59., 83., 103., 118., 128., 133., 133., 128.]), (110., [32., 58., 82.5, 102., 116.5, 126., 129., 128., 121.]),
    (160., [32., 56., 80., 100., 115., 125., 128.3, 127., 121.5])];
fn between(t: &[(f32, f32)], x: f32) -> f32 {
    let i = t.partition_point(|p| p.0 <= x);
    if i == 0 { return t[0].1 }
    if i == t.len() { return t[i - 1].1 }
    let (a, b) = (t[i - 1], t[i]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}
/// What one size of it looks like.
#[derive(Clone, Copy, Debug)]
pub struct Measured { pub kind: Real, tone: [f32; 9], sharp: f32, soft: f32, color: f32 }
impl Measured {
    fn new(kind: Real, m: f32) -> Measured {
        let pick = |t: &Tones| std::array::from_fn(|i| between(&t.iter().map(|(m, v)| (*m, v[i])).collect::<Vec<_>>(), m));
        let soft = between(&[(28., 0.2), (56., 0.62), (72., 1.25), (96., 1.95), (120., 2.73), (150., 4.3)], m);
        match kind {
            Real::Clear => Measured { kind, tone: std::array::from_fn(|i| 32. + 0.957 * [0., 32., 64., 96., 127., 159., 191., 223., 255.][i]), sharp: 0.44, soft: 2.35, color: 1.065 },
            Real::Smoke => Measured { kind, tone: [25., 44.5, 64., 83., 100., 119.5, 144., 165., 182.], sharp: 0., soft: 4.5, color: 1.07 },
            // from a picture of macOS 27 and the wallpaper beneath it: 68 > 88, 95 > 107, 117 > 123, 135 > 135, 144 > 143, and 245 > 218
            Real::Dock(dark) => Measured { kind, tone: std::array::from_fn(|i| if dark { 26. } else { 39.6 } + 0.72 * [0., 32., 64., 96., 127., 159., 191., 223., 255.][i]), sharp: 0.44, soft: 2.35, color: 1.15 },
            Real::Light => Measured { kind, tone: pick(ON_LIGHT), sharp: 0.27, soft, color: between(&[(44., 0.958), (80., 0.975), (240., 1.033)], m) },
            Real::Dark => Measured { kind, tone: pick(ON_DARK), sharp: 0.285, soft, color: between(&[(44., 1.139), (80., 1.105), (240., 1.037)], m) },
        }
    }
    /// One of them for a drawing of any shape, with how deep and how wide it bends: 1 milky, 2 milky and dark, 3 clear,
    /// 4 as in Control Center, 5 and 6 the Dock's. All lengths in points.
    pub fn of(n: u8, m: f32) -> (Measured, f32, f32) {
        let k = match n { 2 => Real::Dark, 3 => Real::Clear, 4 => Real::Smoke, 5 => Real::Dock(false), 6 => Real::Dock(true), _ => Real::Light };
        let (a, b) = k.bend(m);
        (Measured::new(k, m), a, b)
    }
    /// How much of its sharper layer there is, how far the softer one is blurred, and whether the softer one bends too.
    pub fn layers(&self) -> (f32, f32, bool) { (self.sharp, self.soft, self.clear()) }
    /// The color one sees for what its layers show, `e` points inside an edge that looks `up` (0 to 1) up or down.
    pub fn seen(&self, c: [f32; 3], e: f32, up: f32, light: f32) -> [f32; 3] {
        let add = self.light(e, up) * light * if self.kind == Real::Clear { 1. + 0.67 * (c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722) / 127. } else { 1. };
        let c = self.color(c);
        let g = self.glint(&c);
        let shade = 1. - 0.35 * light * (1. - e * 2.).clamp(0., 1.) * (1. - up);
        std::array::from_fn(|i| (c[i] * shade + add * g[i]).clamp(0., 255.))
    }
    /// On the Dock the light takes the color of the glass, on the others it is white.
    fn glint(&self, c: &[f32; 3]) -> [f32; 3] { if let Real::Dock(_) = self.kind { let l = (c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722).max(24.); c.map(|c| (c / l).clamp(0.3, 2.2)) } else { [1.; 3] } }
    /// Whether it bends like the clear one.
    fn clear(&self) -> bool { matches!(self.kind, Real::Clear | Real::Smoke | Real::Dock(_)) }
    /// The color of the glass for what its two layers show.
    fn color(&self, c: [f32; 3]) -> [f32; 3] {
        let l = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        let f = l.clamp(0., 254.99) / 255. * 8.;
        let (i, t) = (f as usize, f.fract());
        let v = self.tone[i] + (self.tone[i + 1] - self.tone[i]) * t;
        // a dark piece takes light away, and color with it
        let k = if self.kind == Real::Dark { self.color.min(1.172 * v / l.max(1.)) } else { self.color };
        c.map(|c| v + (c - l) * k)
    }
    /// Light on the edge, `e` points in, where it looks `up` (0 to 1) up or down.
    fn light(&self, e: f32, up: f32) -> f32 {
        let (p6, line) = (up.powi(6), 96. * (1. - e / 1.25).max(0.));
        let (a, b) = match self.kind { Real::Clear => (1., 1.), Real::Smoke => (1.02, 0.74), Real::Dock(_) => (0.76, 0.55), _ => (0.6, 0.6) };
        a * line * (0.73 * up + 0.27 * up.powi(20)) + b * 27. * (-e / 2.4).exp() * p6
    }
}

/// One piece of glass, measured in device pixels.
///
/// The numbers come from a photo of real Liquid Glass over a checkerboard. The middle shows what is
/// behind it as it is. In a band along the edge the surface curves down like a quarter circle, and there
/// the glass shows what lies further inside: a little at first, and up to 32 points further at the very
/// edge, so the picture folds back on itself. Colors stay together. Light falls from above and draws a
/// thin bright line along the top and, a little stronger, the bottom; the sides end in a thin dark one.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub cx: f32,
    pub cy: f32,
    pub hw: f32,
    pub hh: f32,
    pub rad: f32,
    /// Corners bend light as if they were half as round again, so nothing creases on their diagonal
    pub soft: f32,
    pub k: f32,
    pub bevel: f32,
    pub depth: f32,
    /// From canvas to screen
    pub off: (f32, f32),
    pub tint: [f32; 4],
    pub lens: f32,
    pub rim: f32,
    pub sat: f32,
    pub frost: f32,
    pub side: f32,
    /// How far red and blue part at the edge
    pub fringe: f32,
    pub minds: bool,
    /// Set for the measured material, which has its own rules for all of the above but the shape and the tint
    pub real: Option<Measured>,
}
impl Lens {
    fn new(bd: &Backdrop, o: R, rad: f32, k: f32, g: Glass, off: (f32, f32)) -> Lens {
        let mind = g.minds();
        let real = Real::of(g.side, g.tint.luma() < 0.5);
        let (fringe, g) = (if g.side > 1. { 0. } else { 0.085 * g.side }, Glass { side: g.side.min(1.), ..g });
        let (hw, hh) = (o.w / 2., o.h / 2.);
        let small = hw.min(hh);
        if let Some(kind) = real {
            let m = small * 2. / k;
            let (depth, bevel) = kind.bend(m);
            return Lens { cx: o.x + hw, cy: o.y + hh, hw, hh, rad: rad.min(small), soft: (rad * 1.5).min(small), k, bevel: (bevel * k).max(1.), depth: depth * k * g.lens, off, tint: [g.tint.0 as f32, g.tint.1 as f32, g.tint.2 as f32, g.tint.3 as f32 / 255.], lens: g.lens, rim: g.rim, sat: 1. + (g.sat - HELD).clamp(0., 1.), frost: g.frost.clamp(0., 1.), side: g.side, fringe: 0., minds: false, real: Some(Measured::new(kind, m)) };
        }
        // Fine detail behind, such as a page of text, would tangle with what is written on the
        // glass. Then the middle turns frosty by itself, and stays clear over a calm picture. The Dock,
        // which carries only icons, is always clear.
        let mut busy = 0.;
        if g.lens > 0. && g.frost > 0.15 && g.frost < 1. && mind && bd.full.is_some() {
            let (nx, ny) = (24, 12);
            for i in 0..nx * ny {
                let x = o.x + off.0 + o.w * ((i % nx) as f32 + 0.5) / nx as f32;
                let y = o.y + off.1 + o.h * ((i / nx) as f32 + 0.5) / ny as f32;
                let (a, b) = (bd.clear(x, y), bd.sample(x, y));
                busy += (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>() / 765.;
            }
            // in steps, so glass that only grows keeps its look
            busy = (((busy / (nx * ny) as f32 - 0.03) / 0.07).clamp(0., 1.) * 24.).round() / 24.;
        }
        Lens {
            cx: o.x + hw,
            cy: o.y + hh,
            hw,
            hh,
            rad: rad.min(small),
            soft: (rad * 1.5).min(small),
            k,
            // the newer glass is thicker: its edge reaches further in, and folds more of the picture into it
            bevel: if g.side >= 1. { small.min(22. * k) } else { (small * (0.62 + 0.30 * g.side)).min((13.6 + 20.4 * g.side) * k) }.max(1.),
            depth: if g.side >= 1. { (small * 1.8).min(FOLD * k) } else { (small * (1.05 + 0.45 * g.side)).min((32.6 + 27.4 * g.side) * k) } * g.lens,
            off,
            tint: [g.tint.0 as f32, g.tint.1 as f32, g.tint.2 as f32, { let a = g.tint.3 as f32 / 255.; a + (1. - a) * 0.40 * busy }],
            lens: g.lens,
            rim: g.rim,
            sat: g.sat,
            frost: g.frost + (1. - g.frost) * busy,
            side: g.side,
            fringe,
            minds: mind && g.frost > 0.15,
            real: None,
        }
    }
    /// The surface at distance `d` inside the edge, where it leans towards `n`.
    fn bend(&self, d: f32, n: (f32, f32)) -> Bend {
        let ta = self.tint[3];
        let k = self.k;
        if d >= self.bevel {
            return Bend { n, q: 0., w: self.frost, tk: ta, add: 0., shade: 0. };
        }
        let u = 1. - (d / self.bevel).clamp(0., 1.);
        if let Some(m) = &self.real {
            let (e, up) = (d.max(0.) / k, n.1.abs());
            return Bend { n, q: self.depth * (1. - (1. - u * u).max(0.).sqrt()), w: 0., tk: ta, add: self.rim * m.light(e, up), shade: 0.35 * self.rim * (1. - e * 2.).clamp(0., 1.) * (1. - up) };
        }
        let q = self.depth * if self.side >= 1. { (-d.max(0.) / (FALL * k)).exp() * (1. - (1. - u).powi(4)) } else { 1. - (1. - u * u).max(0.).sqrt() };
        // how far this bit of rim looks up or down
        let lit = n.1.abs();
        let lit = lit * lit * (3. - 2. * lit);
        let e = d.max(0.) / k;
        // the newer glass: a line a point wide where it faces up or down, and light that seeps in behind it
        let new = lit * (0.43 * (1.08 - e).max(0.) + 0.11 * (-e / 2.3).exp());
        // the first one is lit from the upper left, all the way around, and softer
        let l = n.0 * 0.77 + n.1 * 0.64;
        let old = (0.50 + 0.50 * l * l) * (0.20 * (1.6 - e).clamp(0., 1.) + 0.13 * (-e / 2.6).exp());
        let edge = (1. - (e - 0.35).max(0.) / 0.3).clamp(0., 1.);
        Bend { n, q, w: self.frost, tk: ta, add: self.rim * (old + (new - old) * self.side), shade: self.rim * edge * 0.10 * (1. - lit) * self.side }
    }
    /// How far from the middle the top and bottom edges are straight, so whole rows bend alike.
    fn straight(&self) -> f32 {
        self.hw - self.soft.max(self.bevel) - 2.
    }
    fn at(&self, x: f32, y: f32) -> Bend {
        let (px, py) = (x - self.cx, y - self.cy);
        let edge = (self.lens > 0. || self.rim > 0.) && { let m = self.bevel.max(self.rad); self.hw - px.abs() < m || self.hh - py.abs() < m };
        let d = if edge { -sdf(px, py, self.hw, self.hh, self.rad) } else { self.bevel };
        if d >= self.bevel {
            return self.bend(d, (0., 0.));
        }
        if px.abs() < self.straight() {
            return self.bend(d, (0., py.signum()));
        }
        let (cx, cy) = (px.abs() - self.hw + self.soft, py.abs() - self.hh + self.soft);
        let n = match (cx.max(0.), cy.max(0.)) {
            (0., 0.) => if cx > cy { (1., 0.) } else { (0., 1.) },
            (x, y) => {
                let l = (x * x + y * y).sqrt();
                (x / l, y / l)
            }
        };
        self.bend(d, (n.0 * px.signum(), n.1 * py.signum()))
    }
    /// `mix` for the measured material.
    fn mix_real(&self, bd: &Backdrop, m: &Measured, b: &Bend, sx: f32, sy: f32) -> [f32; 3] {
        let (x, y, k) = (sx - b.n.0 * b.q, sy - b.n.1 * b.q, self.k);
        // blurred so many pixels far: between the picture and its slightly blurred copy, or a few looks at that copy
        let soft = |want: f32| {
            let had = bd.near.max(0.1);
            if want <= had {
                let (a, b, t) = (bd.clear(x, y), bd.near(x, y), (want / had).powi(2));
                return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
            }
            let d = (want * want - had * had).sqrt();
            let l = [bd.near(x - d, y - d), bd.near(x + d, y - d), bd.near(x - d, y + d), bd.near(x + d, y + d)];
            std::array::from_fn::<f32, 3, _>(|i| (l[0][i] + l[1][i] + l[2][i] + l[3][i]) / 4.)
        };
        let (a, z): ([f32; 3], [f32; 3]) = if m.clear() { (bd.clear(x, y), soft(m.soft * k)) } else { (soft(m.soft * k), bd.wide(16.5 * k, sx, sy)) };
        let c: [f32; 3] = std::array::from_fn(|i| z[i] + (a[i] - z[i]) * m.sharp);
        // light on clear glass is stronger over something bright
        let add = b.add * if m.kind == Real::Clear { 1. + 0.67 * (c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722) / 127. } else { 1. };
        let (plain, c) = (c, m.color(c));
        let glint = m.glint(&c);
        // a finger on it: brighter and more colorful, most of all on dark glass
        let c = if self.sat > 1. {
            let (bright, color) = match m.kind { Real::Clear | Real::Smoke | Real::Dock(_) => (0.03, 0.), Real::Light => (0.10, 0.10), Real::Dark => (0.36, 0.27) };
            let p = self.sat - 1.;
            let v = c.map(|c| c * (1. + bright * p));
            let l = v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
            v.map(|v| l + (v - l) * (1. + color * p))
        } else { c };
        // While it comes up, `frost` says how much of it is there. On the Mac the picture behind turns soft first, and the
        // color follows as its 2.3rd power: half there, it has only a fifth of its color.
        let (bare, f) = if self.frost < 1. { (bd.clear(x, y), self.frost.max(0.)) } else { (c, 1.) };
        let late = f.powf(1.3);
        std::array::from_fn(|i| { let on = plain[i] + (c[i] - plain[i]) * late; let v = bare[i] + (on - bare[i]) * f; let v = v + (self.tint[i] - v) * b.tk; (v * (1. - b.shade) + add * glint[i]).clamp(0., 255.) })
    }
    /// The color at a canvas pixel. `GLASS` in `win/gpu.rs` is `at` and `mix` together.
    fn mix(&self, bd: &Backdrop, b: &Bend, x: f32, y: f32) -> [f32; 3] {
        let (sx, sy) = (x + self.off.0, y + self.off.1);
        let (nx, ny) = b.n;
        let q = b.q;
        if let Some(m) = &self.real { return self.mix_real(bd, m, b, sx, sy) }
        let mut c = if b.w >= 0.5 { bd.near(sx - nx * q, sy - ny * q) } else { bd.clear(sx - nx * q, sy - ny * q) };
        if b.w > 0.002 {
            let (f, t) = if b.w < 0.5 { (bd.near(sx - nx * q, sy - ny * q), b.w * 2.) } else { (bd.sample(sx - nx * q, sy - ny * q), b.w * 2. - 1.) };
            for i in 0..3 {
                c[i] += (f[i] - c[i]) * t.min(1.)
            }
        }
        // a thick edge bends red a little less than blue, so what is folded into it gets a warm and a cold side
        let far = q * self.fringe;
        if far > 0.6 {
            let (a, z) = (q - far, q + far);
            let (mid, w) = (if bd.mid.is_empty() { &bd.px } else { &bd.mid }, b.w);
            let pick = |q: f32, i: usize| {
                let p = (sx - nx * q, sy - ny * q);
                let n = bd.one(mid, p.0, p.1, i);
                if w < 0.5 { let c = bd.clear_one(p.0, p.1, i); c + (n - c) * (w * 2.) } else { n + (bd.one(&bd.px, p.0, p.1, i) - n) * (w * 2. - 1.).min(1.) }
            };
            (c[0], c[2]) = (pick(a, 0), pick(z, 2))
        }
        let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
        let mut tk = b.tk;
        // Keep content legible: glass leans further towards its tint when the backdrop fights it
        if self.rim > 0. && self.minds {
            let bright = self.tint[0] * 0.299 + self.tint[1] * 0.587 + self.tint[2] * 0.114 > 127.5;
            let clash = if bright { 1. - l / 255. } else { l / 255. };
            tk = (tk + (1. - tk) * 0.42 * (clash - 0.45).max(0.)).min(1.);
        }
        // the rim picks up the color of what is beside it
        let glow = if b.add > 0.003 {
            let g = bd.near(sx + nx * 9. * self.k, sy + ny * 9. * self.k);
            // only its hue: the line is as bright over a dark place as over a light one
            let top = g[0].max(g[1]).max(g[2]).max(30.);
            g.map(|v| 255. + (v * (1. + (255. / top - 1.) * self.side) - 255.) * (0.46 + 0.24 * self.side))
        } else {
            [255.; 3]
        };
        for i in 0..3 {
            let v = l + (c[i] - l) * self.sat;
            let v = v + (self.tint[i] - v) * tk;
            // light comes on top of what is there
            c[i] = (v * (1. - b.shade) + glow[i] * b.add).clamp(0., 255.);
        }
        c
    }
}
/// One color of a row, spread out so that several pixels are worked on at once.
#[derive(Default)]
struct Row { a: [Vec<f32>; 3], b: [Vec<f32>; 3], g: [Vec<f32>; 3], t: Vec<f32>, i: Vec<u32> }
thread_local!(static ROW: RefCell<Row> = RefCell::new(Row::default()));
impl Backdrop {
    /// `clear` for a whole row, from the canvas pixel whose screen place is (`sx`, `sy`) on.
    fn clear_row(&self, sx: f32, sy: f32, n: usize, only: usize, out: &mut [Vec<f32>; 3], t: &mut Vec<f32>, at: &mut Vec<u32>) {
        let Some((p, k)) = &self.full else { return self.small_row(&self.px, sx, sy, n, only, out, t, at) };
        let (w, h) = (p.width() as usize, p.height() as usize);
        let d = p.data();
        let fx = (sx - self.x) / k - 0.5;
        let fy = ((sy - self.y) / k - 0.5).clamp(0., h as f32 - 1.001);
        for (c, o) in out.iter_mut().enumerate() { if only > 2 || only == c { o.resize(n, 0.) } }
        let y = fy as usize;
        let v = fy - y as f32;
        let (l0, l1) = (&d[y * w * 4..][..w * 4], &d[(y + 1).min(h - 1) * w * 4..][..w * 4]);
        // nearly always the picture is as large as the screen, and pixels lie on pixels
        let straight = *k == 1. && fx > -1e-3 && (fx - fx.round()).abs() < 1e-3 && fx.round() as usize + n < w;
        for (c, out) in out.iter_mut().enumerate() {
            if only < 3 && only != c { continue }
            if straight {
                let x = fx.round() as usize * 4;
                let (a, b) = (&l0[x..x + n * 4], &l1[x..x + n * 4]);
                if v < 1e-3 { for (o, a) in out[..n].iter_mut().zip(a.chunks_exact(4)) { *o = a[c] as f32 } }
                else { for ((o, a), b) in out[..n].iter_mut().zip(a.chunks_exact(4)).zip(b.chunks_exact(4)) { *o = a[c] as f32 + (b[c] as f32 - a[c] as f32) * v } }
                continue
            }
            for (i, o) in out[..n].iter_mut().enumerate() {
                let f = (fx + i as f32 / k).clamp(0., w as f32 - 1.001);
                let x = f as usize;
                let (u, x1) = (f - x as f32, (x + 1).min(w - 1));
                let a = l0[x * 4 + c] as f32 * (1. - u) + l0[x1 * 4 + c] as f32 * u;
                let b = l1[x * 4 + c] as f32 * (1. - u) + l1[x1 * 4 + c] as f32 * u;
                *o = a + (b - a) * v
            }
        }
    }
    /// `sample` or `near` for a whole row.
    fn small_row(&self, px: &[[f32; 3]], sx: f32, sy: f32, n: usize, only: usize, out: &mut [Vec<f32>; 3], t: &mut Vec<f32>, at: &mut Vec<u32>) {
        let fy = ((sy - self.y) / self.ds - 0.5).clamp(0., self.h as f32 - 1.001);
        let y = fy as usize;
        let v = fy - y as f32;
        let (l0, l1) = (&px[y * self.w..][..self.w], &px[(y + 1).min(self.h - 1) * self.w..][..self.w]);
        t.clear();
        at.clear();
        let (x0, step, top) = ((sx - self.x) / self.ds - 0.5, 1. / self.ds, self.w as f32 - 1.001);
        for i in 0..n { let f = (x0 + i as f32 * step).clamp(0., top); at.push(f as u32); t.push(f - (f as u32) as f32) }
        for (c, o) in out.iter_mut().enumerate() {
            if only < 3 && only != c { continue }
            o.clear();
            // two neighbors serve several pixels
            let mut had = u32::MAX;
            let (mut a, mut b) = (0., 0.);
            o.extend(at.iter().zip(t.iter()).map(|(x, u)| {
                if *x != had {
                    had = *x;
                    let (i, j) = (*x as usize, (*x as usize + 1).min(l0.len() - 1));
                    (a, b) = (l0[i][c] + (l1[i][c] - l0[i][c]) * v, l0[j][c] + (l1[j][c] - l0[j][c]) * v)
                }
                a + (b - a) * u
            }))
        }
    }
}
impl Lens {
    /// `mix` for a row between the rounded corners, where every pixel bends straight up or down by as much.
    fn row(&self, bd: &Backdrop, bend: &Bend, x: f32, y: f32, out: &mut [PremultipliedColorU8]) {
        let (sx, sy, n, w) = (x + self.off.0, y + self.off.1, out.len(), bend.w);
        let mid = if bd.mid.is_empty() { &bd.px } else { &bd.mid };
        ROW.with(|s| {
            let Row { a, b, g: glow, t, i } = &mut *s.borrow_mut();
            // what is seen `q` further in, all colors or one
            let mut see = |q: f32, only: usize| {
                let y = sy - bend.n.1 * q;
                if w >= 0.5 { bd.small_row(mid, sx, y, n, only, a, t, i) } else { bd.clear_row(sx, y, n, only, a, t, i) }
                if w > 0.002 {
                    let k = if w < 0.5 { bd.small_row(mid, sx, y, n, only, b, t, i); w * 2. } else { bd.small_row(&bd.px, sx, y, n, only, b, t, i); w * 2. - 1. }.min(1.);
                    for (c, (a, b)) in a.iter_mut().zip(b.iter()).enumerate() { if only > 2 || only == c { for (a, b) in a[..n].iter_mut().zip(b) { *a += (*b - *a) * k } } }
                }
            };
            let far = bend.q * self.fringe;
            if far > 0.6 { see(bend.q - far, 0); see(bend.q, 1); see(bend.q + far, 2) } else { see(bend.q, 3) }
            let lit = bend.add > 0.003;
            if lit { bd.small_row(mid, sx, sy + bend.n.1 * 9. * self.k, n, 3, glow, t, i) }
            let [r, g, b] = a;
            let (r, g, b) = (&r[..n], &g[..n], &b[..n]);
            let bright = self.tint[0] * 0.299 + self.tint[1] * 0.587 + self.tint[2] * 0.114 > 127.5;
            let (up, base) = if self.rim > 0. && self.minds { if bright { (-1. / 255., 1.) } else { (1. / 255., 0.) } } else { (0., -9.) };
            let (sat, tint, tk0, dim, add) = (self.sat, self.tint, bend.tk, 1. - bend.shade, bend.add);
            let (gs, ga) = (self.side, 0.46 + 0.24 * self.side);
            // in small pieces, which the processor does several of at a time
            let mut buf = [[0f32; 3]; 64];
            for (p, out) in out.chunks_mut(64).enumerate() {
                let o = p * 64;
                let m = out.len();
                let (r, g, b) = (&r[o..o + m], &g[o..o + m], &b[o..o + m]);
                for j in 0..m {
                    let l = r[j] * 0.299 + g[j] * 0.587 + b[j] * 0.114;
                    let tk = (tk0 + (1. - tk0) * 0.42 * (base + l * up - 0.45).max(0.)).min(1.);
                    let f = |v: f32, t: f32| { let v = l + (v - l) * sat; (v + (t - v) * tk) * dim };
                    buf[j] = [f(r[j], tint[0]), f(g[j], tint[1]), f(b[j], tint[2])]
                }
                if lit {
                    let (r, g, b) = (&glow[0][o..o + m], &glow[1][o..o + m], &glow[2][o..o + m]);
                    for j in 0..m {
                        let k = 1. + (255. / r[j].max(g[j]).max(b[j]).max(30.) - 1.) * gs;
                        let f = |v: f32| (255. + (v * k - 255.) * ga) * add;
                        buf[j] = [buf[j][0] + f(r[j]), buf[j][1] + f(g[j]), buf[j][2] + f(b[j])]
                    }
                }
                for (o, v) in out.iter_mut().zip(&buf) { *o = solid([(v[0].clamp(0., 255.) + 0.5) as u8, (v[1].clamp(0., 255.) + 0.5) as u8, (v[2].clamp(0., 255.) + 0.5) as u8, 255]) }
            }
        })
    }
}
/// What the glass does at one distance from its edge.
#[derive(Clone, Copy)]
struct Bend {
    n: (f32, f32),
    q: f32,
    w: f32,
    tk: f32,
    add: f32,
    shade: f32,
}

// ---------------------------------------------------------------- canvas

pub struct Canvas {
    /// Set while glass comes up
    pub melt: Option<Melt>,
    /// Something is on its way and will be drawn again at once, so every second row of glass is enough
    pub quick: bool,
    pub px: Pixmap,
    pub s: f32,
    /// Device-pixel position of this surface on the screen (for backdrops).
    pub screen: (f32, f32),
    pub(crate) ox: f32,
    pub(crate) oy: f32,
    pub(crate) rec: Option<Box<Rec>>,
    /// Size of a recording canvas that keeps no picture of its own
    pub(crate) lean: Option<(u32, u32)>,
    stack: Vec<(Pixmap, f32, f32, i32, i32, f32)>,
}

/// The room a label and its point take.
pub(crate) fn speech_box(q: R, t: (f32, f32)) -> R {
    let (x, y) = (q.x.min(t.0), q.y.min(t.1));
    r(x, y, q.right().max(t.0) - x, q.bottom().max(t.1) - y)
}
fn sdf(px: f32, py: f32, hw: f32, hh: f32, rad: f32) -> f32 {
    let qx = px.abs() - hw + rad;
    let qy = py.abs() - hh + rad;
    (qx.max(0.).powi(2) + qy.max(0.).powi(2)).sqrt() + qx.max(qy).min(0.) - rad
}

pub fn squircle(x: f32, y: f32, w: f32, h: f32, rad: f32) -> Option<Path> {
    let half = w.min(h) / 2.;
    let rad = rad.min(half).max(0.);
    if w <= 0. || h <= 0. {
        return None;
    }
    let mut pb = PathBuilder::new();
    if rad < 0.3 {
        pb.push_rect(Rect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    // Continuous corners: circular arc blended into the edges.
    let mut sm = 0.6f32;
    if (1. + sm) * rad > half {
        sm = (half / rad - 1.).max(0.);
    }
    let p = (1. + sm) * rad;
    let arc = (90. * (1. - sm)).to_radians();
    let sec = (arc / 2.).sin() * rad * std::f32::consts::SQRT_2;
    let alpha = (90f32.to_radians() - arc) / 2.;
    let p34 = rad * (alpha / 2.).tan();
    let beta = (45. * sm).to_radians();
    let c = p34 * beta.cos();
    let d = c * beta.tan();
    let b = ((p - sec - c - d) / 3.).max(0.);
    let a = 2. * b;
    let k = 4. / 3. * (arc / 4.).tan() * rad;
    // One corner in local space (towards +x along the top edge, turning down), mapped 4 ways.
    let mut corner = |ox: f32, oy: f32, ux: (f32, f32), uy: (f32, f32), first: bool| {
        let m = |px: f32, py: f32| (ox + ux.0 * px + uy.0 * py, oy + ux.1 * px + uy.1 * py);
        let s = m(-p, 0.);
        if first {
            pb.move_to(s.0, s.1)
        } else {
            pb.line_to(s.0, s.1)
        }
        let (e1, e2, e3) = (m(-p + a, 0.), m(-p + a + b, 0.), m(-p + a + b + c, d));
        pb.cubic_to(e1.0, e1.1, e2.0, e2.1, e3.0, e3.1);
        let (sx, sy) = (-p + a + b + c, d);
        let (tx, ty) = (sx + sec, sy + sec);
        let ang = alpha; // tangent angle at arc start
        let (c1, c2) = (
            m(sx + k * ang.cos(), sy + k * ang.sin()),
            m(tx - k * ang.sin(), ty - k * ang.cos()),
        );
        let e = m(tx, ty);
        pb.cubic_to(c1.0, c1.1, c2.0, c2.1, e.0, e.1);
        let (f1, f2, f3) = (m(tx + d, ty + c), m(tx + d, ty + b + c), m(tx + d, ty + a + b + c));
        pb.cubic_to(f1.0, f1.1, f2.0, f2.1, f3.0, f3.1);
    };
    corner(x + w, y, (1., 0.), (0., 1.), true);
    corner(x + w, y + h, (0., 1.), (-1., 0.), false);
    corner(x, y + h, (-1., 0.), (0., -1.), false);
    corner(x, y, (0., -1.), (1., 0.), false);
    pb.close();
    pb.finish()
}

/// Rounds halves the same way on both sides of zero, so moving the origin can't shift a pixel.
#[inline]
fn rnd(v: f32) -> f32 {
    (v + 0.5).floor()
}
impl Canvas {
    pub fn new(w: u32, h: u32, s: f32) -> Canvas {
        Canvas { px: Pixmap::new(w.max(1), h.max(1)).unwrap(), s, screen: (0., 0.), ox: 0., oy: 0., rec: None, melt: None, quick: false, lean: None, stack: vec![] }
    }
    /// Copies the picture out as BGRA.
    pub fn bgra(&self, dst: &mut [u32]) {
        self.bgra_in(dst, &[0, 0, self.px.width() as i32, self.px.height() as i32])
    }
    pub fn bgra_in(&self, dst: &mut [u32], b: &[i32; 4]) {
        let w = self.px.width() as usize;
        for y in b[1] as usize..b[3] as usize {
            let (i, j) = (y * w + b[0] as usize, y * w + b[2] as usize);
            for (d, s) in dst[i..j].iter_mut().zip(self.px.data()[i * 4..j * 4].chunks_exact(4)) {
                *d = u32::from_le_bytes([s[2], s[1], s[0], s[3]]);
            }
        }
    }
    pub fn clear(&mut self) {
        self.quick = false;
        if self.rec.is_some() {
            return self.begin();
        }
        self.px.data_mut().fill(0);
    }
    /// The top-left corner of the surface, in points
    pub fn left_top(&self) -> (f32, f32) { (self.ox / self.s, self.oy / self.s) }
    /// Makes logical (x, y) the top-left corner of the surface.
    pub fn origin(&mut self, x: f32, y: f32) {
        self.ox = (x * self.s).round();
        self.oy = (y * self.s).round();
    }
    pub(crate) fn d(&self, q: R) -> R {
        r((q.x * self.s) - self.ox, (q.y * self.s) - self.oy, q.w * self.s, q.h * self.s)
    }
    fn paint(col: Col) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(col.sk());
        p.anti_alias = true;
        p
    }
    fn path(&mut self, p: &Path, col: Col) {
        self.px.fill_path(p, &Self::paint(col), FillRule::Winding, Transform::identity(), None);
    }
    pub fn rect(&mut self, q: R, col: Col) {
        if col.3 == 0 {
            return;
        }
        if self.rec.is_some() {
            return self.log(Op::Rect(q, col));
        }
        let q = self.d(q);
        if let Some(rr) = Rect::from_xywh(rnd(q.x), rnd(q.y), q.w.round().max(1.), q.h.round().max(1.)) {
            self.px.fill_rect(rr, &Self::paint(col), Transform::identity(), None);
        }
    }
    pub fn rr(&mut self, q: R, rad: f32, col: Col) {
        if col.3 == 0 {
            return;
        }
        if rad <= 0. {
            return self.rect(q, col);
        }
        if self.rec.is_some() {
            return self.log(Op::Rr(q, rad, col));
        }
        let q = self.d(q);
        if let Some(p) = squircle(q.x, q.y, q.w, q.h, rad * self.s) {
            self.path(&p, col);
        }
    }
    /// Rounded on chosen corners only: tl, tr, br, bl.
    pub fn rr4(&mut self, q: R, c: [f32; 4], col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Rr4(q, c, col));
        }
        let q = self.d(q);
        let mut pb = PathBuilder::new();
        let k = 0.5523;
        let c = c.map(|v| v * self.s);
        let (x, y, x2, y2) = (q.x, q.y, q.right(), q.bottom());
        pb.move_to(x + c[0], y);
        pb.line_to(x2 - c[1], y);
        pb.cubic_to(x2 - c[1] * (1. - k), y, x2, y + c[1] * (1. - k), x2, y + c[1]);
        pb.line_to(x2, y2 - c[2]);
        pb.cubic_to(x2, y2 - c[2] * (1. - k), x2 - c[2] * (1. - k), y2, x2 - c[2], y2);
        pb.line_to(x + c[3], y2);
        pb.cubic_to(x + c[3] * (1. - k), y2, x, y2 - c[3] * (1. - k), x, y2 - c[3]);
        pb.line_to(x, y + c[0]);
        pb.cubic_to(x, y + c[0] * (1. - k), x + c[0] * (1. - k), y, x + c[0], y);
        pb.close();
        if let Some(p) = pb.finish() {
            self.path(&p, col)
        }
    }
    pub fn rr_grad(&mut self, q: R, rad: f32, top: Col, bot: Col, diag: bool) {
        if self.rec.is_some() {
            return self.log(Op::Grad(q, rad, top, bot, diag));
        }
        let q = self.d(q);
        let Some(p) = squircle(q.x, q.y, q.w, q.h, rad * self.s) else { return };
        let end = if diag { Point::from_xy(q.right(), q.bottom()) } else { Point::from_xy(q.x, q.bottom()) };
        let sh = LinearGradient::new(
            Point::from_xy(q.x, q.y),
            end,
            vec![GradientStop::new(0., top.sk()), GradientStop::new(1., bot.sk())],
            SpreadMode::Pad,
            Transform::identity(),
        );
        if let Some(shader) = sh {
            let paint = Paint { shader, anti_alias: true, ..Default::default() };
            self.px.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    pub fn stroke(&mut self, q: R, rad: f32, wd: f32, col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Stroke(q, rad, wd, col));
        }
        let q = self.d(q);
        let w = (wd * self.s).max(0.75);
        let i = w / 2.;
        if let Some(p) = squircle(q.x + i, q.y + i, q.w - w, q.h - w, (rad * self.s - i).max(0.)) {
            self.px.stroke_path(&p, &Self::paint(col), &Stroke { width: w, ..Default::default() }, Transform::identity(), None);
        }
    }
    pub fn line(&mut self, pts: &[(f32, f32)], wd: f32, col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Line(pts.to_vec(), wd, col));
        }
        let mut pb = PathBuilder::new();
        for (i, p) in pts.iter().enumerate() {
            let (x, y) = (p.0 * self.s - self.ox, p.1 * self.s - self.oy);
            if i == 0 {
                pb.move_to(x, y)
            } else {
                pb.line_to(x, y)
            }
        }
        if let Some(p) = pb.finish() {
            let st = Stroke { width: wd * self.s, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            self.px.stroke_path(&p, &Self::paint(col), &st, Transform::identity(), None);
        }
    }
    pub fn poly(&mut self, pts: &[(f32, f32)], col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Poly(pts.to_vec(), col));
        }
        let mut pb = PathBuilder::new();
        for (i, p) in pts.iter().enumerate() {
            let (x, y) = (p.0 * self.s - self.ox, p.1 * self.s - self.oy);
            if i == 0 {
                pb.move_to(x, y)
            } else {
                pb.line_to(x, y)
            }
        }
        pb.close();
        if let Some(p) = pb.finish() {
            self.path(&p, col)
        }
    }
    pub fn circle(&mut self, cx: f32, cy: f32, rad: f32, col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Circle(cx, cy, rad, col));
        }
        if let Some(p) = PathBuilder::from_circle(cx * self.s - self.ox, cy * self.s - self.oy, rad * self.s) {
            self.path(&p, col)
        }
    }
    pub fn ring(&mut self, cx: f32, cy: f32, rad: f32, wd: f32, col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Ring(cx, cy, rad, wd, col));
        }
        if let Some(p) = PathBuilder::from_circle(cx * self.s - self.ox, cy * self.s - self.oy, rad * self.s) {
            self.px.stroke_path(&p, &Self::paint(col), &Stroke { width: wd * self.s, ..Default::default() }, Transform::identity(), None);
        }
    }
    /// Arc from a0 to a1 (radians, clockwise from +x).
    pub fn arc(&mut self, cx: f32, cy: f32, rad: f32, a0: f32, a1: f32, wd: f32, col: Col) {
        let n = 24;
        let v: Vec<_> = (0..=n)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / n as f32;
                (cx + rad * a.cos(), cy + rad * a.sin())
            })
            .collect();
        self.line(&v, wd, col)
    }

    pub fn image(&mut self, p: &impl Pic, q: R, op: f32) {
        self.image_rr(p, q, 0., op)
    }
    /// Draws `p` stretched into q, clipped to a continuous-corner rect.
    pub fn image_rr(&mut self, p: &impl Pic, q: R, rad: f32, op: f32) {
        if self.rec.is_some() {
            if op > 0.004 && q.w > 0. && q.h > 0. {
                self.log(Op::Image(p.keep(), q, rad, op))
            }
            return;
        }
        self.image_px(p.pic(), q, rad, op)
    }
    pub(crate) fn image_px(&mut self, p: &Pixmap, q: R, rad: f32, op: f32) {
        if op <= 0.004 || q.w <= 0. || q.h <= 0. {
            return;
        }
        let q = self.d(q);
        let (sx, sy) = (q.w / p.width() as f32, q.h / p.height() as f32);
        // Large reductions alias with bilinear sampling, so halve first.
        if sx < 0.5 && sy < 0.5 && p.width() > 4 && p.height() > 4 {
            let half = halve(p);
            let back = r((q.x + self.ox) / self.s, (q.y + self.oy) / self.s, q.w / self.s, q.h / self.s);
            return self.image_px(&half, back, rad, op);
        }
        let Some(path) = squircle(q.x, q.y, q.w, q.h, rad * self.s) else { return };
        let exact = (sx - 1.).abs() < 1e-3 && (sy - 1.).abs() < 1e-3;
        let (tx, ty) = if exact { (rnd(q.x), rnd(q.y)) } else { (q.x, q.y) };
        let paint = Paint {
            shader: Pattern::new(
                p.as_ref(),
                SpreadMode::Pad,
                if exact { FilterQuality::Nearest } else { FilterQuality::Bilinear },
                op.min(1.),
                Transform::from_row(sx, 0., 0., sy, tx, ty),
            ),
            anti_alias: true,
            ..Default::default()
        };
        self.px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    /// Aspect-fill.
    pub fn cover(&mut self, p: &impl Pic, q: R, rad: f32) {
        if self.rec.is_some() {
            return self.log(Op::Cover(p.keep(), q, rad));
        }
        self.cover_px(p.pic(), q, rad)
    }
    pub(crate) fn cover_px(&mut self, p: &Pixmap, q: R, rad: f32) {
        let (pw, ph) = (p.width() as f32, p.height() as f32);
        let k = (q.w / pw).max(q.h / ph) * self.s;
        let d = self.d(q);
        if k < 0.5 {
            return self.cover_px(&halve(p), q, rad);
        }
        let Some(path) = squircle(d.x, d.y, d.w, d.h, rad * self.s) else { return };
        let t = Transform::from_row(k, 0., 0., k, d.x + (d.w - pw * k) / 2., d.y + (d.h - ph * k) / 2.);
        let paint = Paint {
            shader: Pattern::new(p.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1., t),
            anti_alias: true,
            ..Default::default()
        };
        self.px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    /// Aspect-fit; returns the drawn rect.
    pub fn contain(&mut self, p: &impl Pic, q: R, rad: f32) -> R {
        let (pw, ph) = (p.pic().width() as f32, p.pic().height() as f32);
        let k = (q.w / pw).min(q.h / ph).min(1.5);
        let o = R::center(q.cx(), q.cy(), pw * k, ph * k);
        self.image_rr(p, o, rad, 1.);
        o
    }

    pub fn sym(&mut self, name: &str, cx: f32, cy: f32, size: f32, col: Col) {
        self.sym_w(name, cx, cy, size, col, 2.)
    }
    pub fn sym_w(&mut self, name: &str, cx: f32, cy: f32, size: f32, col: Col, sw: f32) {
        if name == "shell" {
            // SimpleOS's own mark, unless they brought another
            let own = MARK.with(|m| m.borrow().clone());
            if let Some(p) = own {
                let z = size * 1.2;
                return self.image(&small(&p, (z * self.s).ceil() as u32), R::center(cx, cy, z, z), col.3 as f32 / 255.);
            }
        }
        if self.rec.is_some() {
            return self.log(Op::Sym(name.into(), cx, cy, size, col, sw));
        }
        let px = (size * self.s).round().max(1.) as u32;
        let Some(p) = symbol(name, px, sw) else { return };
        let x = rnd(cx * self.s - self.ox - px as f32 / 2.) as i32;
        let y = rnd(cy * self.s - self.oy - px as f32 / 2.) as i32;
        let d = p.data();
        blend_mask(&mut self.px, x, y, px as usize, px as usize, col, |i| d[i * 4 + 3]);
    }

    pub fn text(&mut self, q: R, s: &str, f: F, col: Col, al: Al) -> f32 {
        let t = raw_fit(&crate::tongue::tr(s), f, q.w, false);
        let w = raw_measure(&t, f);
        let x = match al {
            Al::L => q.x,
            Al::C => q.x + (q.w - w) / 2.,
            Al::Rt => q.right() - w,
        };
        self.raw_text_at(x, q.cy() + f.0 * 0.364, &t, f, col);
        w
    }
    /// Words on a button: a little smaller rather than cut off.
    pub fn snug(&mut self, q: R, s: &str, f: F, col: Col, al: Al) -> f32 {
        let m = measure(s, f);
        self.text(q, s, if m > q.w { F((f.0 * q.w / m).max(f.0 * 0.76), f.1) } else { f }, col, al)
    }
    /// Draws at a baseline without truncation.
    pub fn text_at(&mut self, x: f32, y: f32, s: &str, f: F, col: Col) { self.raw_text_at(x, y, &crate::tongue::tr(s), f, col) }
    /// As it is written.
    pub fn raw_text_at(&mut self, x: f32, y: f32, s: &str, f: F, col: Col) {
        if col.3 == 0 || s.is_empty() {
            return;
        }
        if self.rec.is_some() {
            return self.log(Op::Text(x, y, s.into(), f, col));
        }
        let k = self.s;
        let by = rnd(y * k - self.oy);
        let bx = x * k - self.ox;
        let ph = self.px.height() as f32;
        if by < -60. * k || by > ph + 60. * k {
            return;
        }
        FONTS.with(|fo| {
            let mut fo = fo.borrow_mut();
            let run = fo.shape(s, f);
            for &(face, g, gx, gy) in &run.0 {
                let px = bx + gx * k;
                let base = px.floor();
                if face == EMOJI {
                    if let Some(p) = fo.emoji_pic(g, f.0 * k) {
                        blend_pic(&mut self.px, base as i32 + p.1, by as i32 + p.2, &p.0, col.3)
                    }
                    continue;
                }
                let sub = ((px - base) * 4.) as u8;
                if let Some(gl) = fo.glyph(face, g, f.0 * k, sub.min(3)) {
                    let cov = &gl.cov;
                    blend_mask(&mut self.px, base as i32 + gl.x, (by + gy * k).floor() as i32 + gl.y, gl.w, gl.h, col, |i| cov[i]);
                }
            }
        })
    }
    pub fn para(&mut self, q: R, s: &str, f: F, col: Col, lh: f32, max: usize, al: Al) -> f32 {
        let l = wrap(s, f, q.w, max);
        for (i, t) in l.iter().enumerate() {
            self.text(r(q.x, q.y + i as f32 * lh, q.w, lh), t, f, col, al);
        }
        l.len() as f32 * lh
    }

    /// How dark a shadow is around `o`, row by row; nothing below the shape itself.
    fn shade(&self, o: R, rad: f32, srad: f32, sg: f32, ext: f32, dy: f32, lut: &[f32]) -> Vec<(u16, u16, Vec<u8>)> {
        let _ = ext;
        let (w, h) = (self.px.width() as usize, self.px.height() as usize);
        let (hw, hh) = (o.w / 2., o.h / 2.);
        let (cx, cy) = (o.x + hw - self.ox, o.y + hh - self.oy);
        let mut all: Vec<(u16, u16, Vec<u8>)> = vec![(0, 0, vec![]); h];
        bands(&mut all, 1, w / 2, |y, out| {
            let py = y as f32 + 0.5 - cy;
            // columns that lie well inside the shape, which casts nothing on itself
            let deep = hh - py.abs();
            let gap = if deep > rad.max(1.) { hw - 1. } else if deep > rad.max(2.) * 0.35 { hw - rad.max(1.) } else { -1. };
            let (ga, gb) = if gap > 1. { ((cx - gap).ceil() as usize + 1, ((cx + gap) as usize).saturating_sub(1)) } else { (w, w) };
            let mut v = Vec::with_capacity(w - (gb.max(ga) - ga).min(w));
            for x in (0..ga.min(w)).chain(gb.max(ga).min(w)..w) {
                let px = x as f32 + 0.5 - cx;
                let inside = (-sdf(px, py, hw, hh, rad) + 0.5).clamp(0., 1.);
                v.push(if inside < 1. {
                    let t = ((sdf(px, py - dy, hw, hh, srad) / sg / 2.6 + 1.) * 128.).clamp(0., 256.);
                    (lut[t as usize] * (1. - inside) * 255. + 0.5) as u8
                } else { 0 })
            }
            out[0] = (ga.min(w) as u16, gb.max(ga).min(w) as u16, v)
        });
        all
    }
    fn lay_shade(&mut self, m: &[(u16, u16, Vec<u8>)], w: usize, h: usize, x: i32, y: i32, col: Col) {
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let (y0, y1) = (y.max(0), (y + h as i32).min(ph));
        if y0 >= y1 || x >= pw || x + w as i32 <= 0 { return }
        let (ca, c) = (col.3 as u32, [col.0 as u32, col.1 as u32, col.2 as u32]);
        let data: &mut [[u8; 4]] = self.px.data_mut().as_chunks_mut().0;
        bands(&mut data[(y0 * pw) as usize..(y1 * pw) as usize], pw as usize, w / 6, |row, d| {
            let (a, b, v) = &m[(y0 - y) as usize + row];
            for (from, v) in [(0, &v[..*a as usize]), (*b as i32, &v[*a as usize..])] {
                let x0 = x + from;
                let (i, e) = ((-x0).max(0), (pw - x0).min(v.len() as i32));
                if i >= e { continue }
                for (d, v) in d[(x0 + i) as usize..(x0 + e) as usize].iter_mut().zip(&v[i as usize..e as usize]) {
                    let a = (*v as u32 * ca + 127) / 255;
                    if a == 0 { continue }
                    let k = 255 - a;
                    for (d, c) in d[..3].iter_mut().zip(c) { *d = ((c * a + *d as u32 * k + 127) / 255) as u8 }
                    d[3] = (a + (d[3] as u32 * k + 127) / 255) as u8
                }
            }
        })
    }
    /// Soft drop shadow drawn only outside the shape, so translucent shapes stay clean.
    pub fn shadow(&mut self, q: R, rad: f32, blur: f32, dy: f32, col: Col) {
        if self.rec.is_some() {
            return self.log(Op::Shadow(q, rad, blur, dy, col));
        }
        let o = self.d(q);
        let k = self.s;
        let (sg, rad, dy) = (blur * k / 2., rad * k, dy * k);
        let ext = sg * 2.6;
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let x0 = ((o.x - ext) as i32).max(0);
        let x1 = ((o.right() + ext) as i32 + 1).min(pw);
        let y0 = ((o.y - ext + dy) as i32).max(0);
        let y1 = ((o.bottom() + ext + dy) as i32 + 1).min(ph);
        let (hw, hh) = (o.w / 2., o.h / 2.);
        let (cx, cy) = (o.x + hw, o.y + hh);
        let lut: Vec<f32> = (0..=256)
            .map(|i| {
                let t = (i as f32 / 256. * 2. - 1.) * 2.6;
                0.5 - 0.5 * erf(t / std::f32::consts::SQRT_2)
            })
            .collect();
        let srad = (rad + sg * 0.7).min(hw.min(hh));
        let safe = rad.max(2.) * 0.35;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        // a large one is the same in every frame while its panel comes up, so its shape is kept
        if (o.w * o.h) > 5_000. && o.w * o.h < 6e6 && !SLOW.load(std::sync::atomic::Ordering::Relaxed) {
            let (fx, fy) = ((o.x - ext).floor(), (o.y - ext + dy).floor());
            let key = [o.w, o.h, rad, sg, dy, o.x - fx, o.y - fy].map(f32::to_bits);
            let map = SHADES.with(|s| s.borrow().iter().find(|m| m.0 == key).cloned()).unwrap_or_else(|| {
                let (w, h) = ((o.w + 2. * ext) as usize + 3, (o.h + 2. * ext + dy.abs()) as usize + 3);
                let mut c = Canvas::new(w as u32, h as u32, 1.);
                (c.ox, c.oy) = (fx, fy);
                let m = (key, w, h, Arc::new(c.shade(o, rad, srad, sg, ext, dy, &lut)));
                SHADES.with(|s| { let mut s = s.borrow_mut(); if s.len() > 39 { s.remove(0); } s.push(m.clone()) });
                m
            });
            return self.lay_shade(&map.3, map.1, map.2, fx as i32, fy as i32, col)
        }
        let data = self.px.pixels_mut();
        bands(&mut data[(y0 * pw) as usize..(y1 * pw) as usize], pw as usize, (x1 - x0) as usize / 3, |row, data| {
            let y = y0 + row as i32;
            let py = y as f32 + 0.5 - cy;
            // along the straight edges a row has one color
            let (qa, qb) = (py.abs() - hh + rad, (py - dy).abs() - hh + srad);
            let flat = (hw - rad + qa.min(0.)).min(hw - srad + qb.min(0.)) - 1.;
            let (fa, fb) = ((cx - flat).ceil() as i32, (cx + flat).floor() as i32);
            let mut x = x0;
            while x < x1 {
                if x == fa.max(x0) && fb - x > 8 && !SLOW.load(std::sync::atomic::Ordering::Relaxed) {
                    let inside = (rad - qa.max(0.) - qa.min(0.) + 0.5).clamp(0., 1.);
                    if inside < 1. {
                        let t = (((qb - srad) / sg / 2.6 + 1.) * 128.).clamp(0., 256.);
                        let a = lut[t as usize] * (col.3 as f32 / 255.) * (1. - inside);
                        let end = fb.min(x1);
                        if a > 0.002 {
                            fill_over(&mut data[x as usize..end as usize], col, a)
                        }
                        x = end;
                        continue;
                    }
                }
                let px = x as f32 + 0.5 - cx;
                // skip the solid interior quickly
                if py.abs() < hh - rad.max(1.) && px.abs() < hw - 1. {
                    x = ((cx + hw - 1.) as i32).max(x + 1);
                    continue;
                }
                if py.abs() < hh - safe && px.abs() < hw - rad.max(1.) {
                    x = ((cx + hw - rad.max(1.)) as i32).max(x + 1);
                    continue;
                }
                let inside = (-sdf(px, py, hw, hh, rad) + 0.5).clamp(0., 1.);
                if inside < 1. {
                    let ds = sdf(px, py - dy, hw, hh, srad) / sg;
                    let t = ((ds / 2.6 + 1.) * 128.).clamp(0., 256.);
                    let a = lut[t as usize] * (col.3 as f32 / 255.) * (1. - inside);
                    if a > 0.002 {
                        let i = x as usize;
                        data[i] = over(data[i], col, a);
                    }
                }
                x += 1;
            }
        });
    }

    /// Glass / vibrancy panel sampled from the backdrop. On Windows the graphics card shades it
    /// (see `win/gpu.rs`); `Lens` is the same material for everywhere else.
    pub fn glass(&mut self, q: R, rad: f32, bd: &Arc<Backdrop>, g: Glass) {
        if self.rec.is_some() {
            return self.log(Op::Glass(q, rad, bd.clone(), g));
        }
        let o = self.d(q);
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let bx0 = (o.x.floor() as i32).max(0);
        let by0 = (o.y.floor() as i32).max(0);
        let bx1 = (o.right().ceil() as i32).min(pw);
        let by1 = (o.bottom().ceil() as i32).min(ph);
        if bx1 <= bx0 || by1 <= by0 {
            return;
        }
        let p = Lens::new(bd, o, rad * self.s, self.s, g, (self.screen.0 + self.ox, self.screen.1 + self.oy));
        // Coverage comes from the real squircle path so the edge matches strokes and fills.
        let (mw, mh) = ((bx1 - bx0) as u32, (by1 - by0) as u32);
        let Some(mut mask) = Mask::new(mw, mh) else { return };
        if let Some(q) = squircle(o.x - bx0 as f32, o.y - by0 as f32, o.w, o.h, p.rad) {
            mask.fill_path(&q, FillRule::Winding, true, Transform::identity());
        }
        let md = mask.data();
        let strips = STRIPS.with(|s| s.take());
        let mut strips = strips;
        let slab = p.lens > 0. || p.rim > 0.;
        let span = if slab { p.straight() } else { p.hw - 1. };
        // the straight part that can be seen, in pixels of this canvas
        let (sa, sb) = (((p.cx - span).ceil() as i32 + 1).max(bx0), ((p.cx + span).floor() as i32 - 1).min(bx1));
        let whole = by0 == o.y.floor() as i32 && by1 == o.bottom().ceil() as i32 && !SLOW.load(std::sync::atomic::Ordering::Relaxed);
        let to = p.off.0.floor() as i32;
        let strip = if whole && sb - sa > 160 {
            let mut k = 0x9E37_79B9u64 ^ bd.id;
            for v in [p.k, p.rad, p.bevel, p.depth, p.tint[0], p.tint[1], p.tint[2], p.tint[3], p.lens, p.rim, p.sat, p.frost, p.side + p.fringe, p.hh, p.cy + p.off.1, by0 as f32 + p.off.1, p.off.0 - to as f32] {
                k = (k.rotate_left(5) ^ v.to_bits() as u64).wrapping_mul(0x517c_c1b7_2722_0a95)
            }
            strips.get(k, mh as usize, sa + to, sb + to, |a, b, px, w, at| {
                bands(px, w, (b - a) as usize, |row, px| {
                    let y = (by0 + row as i32) as f32 + 0.5;
                    let bend = p.at(p.cx, y);
                    for (i, d) in px[at..at + (b - a) as usize].iter_mut().enumerate() {
                        let c = p.mix(bd, &bend, (a - to + i as i32) as f32 + 0.5, y);
                        *d = [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]
                    }
                })
            })
        } else {
            None
        };
        #[cfg(windows)]
        let gpu = if slab && strip.is_none() && !SOFT.load(std::sync::atomic::Ordering::Relaxed) { crate::win::gpu::glass(bd, &p, bx0, by0, mw, mh) } else { None };
        #[cfg(not(windows))]
        let gpu: Option<Vec<u32>> = None;
        let gpu = gpu.as_deref();
        #[cfg(windows)]
        let t0 = (gpu.is_none() && p.lens > 0.).then(std::time::Instant::now);
        let data = self.px.pixels_mut();
        let (quick, mw) = (self.quick && gpu.is_none(), mw as usize);
        let left = bx0 as usize;
        thread_local!(static LINE: RefCell<(usize, Vec<PremultipliedColorU8>)> = const { RefCell::new((usize::MAX, vec![])) });
        let turn = TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 20;
        bands(&mut data[(by0 * pw) as usize..(by1 * pw) as usize], pw as usize, mw, |row, data| {
            let cov = &md[row * mw..][..mw];
            let data = &mut data[left..left + mw];
            LINE.with(|l| {
                let (had, line) = &mut *l.borrow_mut();
                // while it swells up, two rows share their colors: nobody can see that in a tenth of a second
                if !(quick && row % 2 == 1 && *had == turn + row - 1) {
                    let next = if quick && row + 1 < mh as usize { &md[(row + 1) * mw..][..mw] } else { cov };
                    line.resize(mw.max(line.len()), PremultipliedColorU8::TRANSPARENT);
                    *had = turn + row;
                    let line = &mut line[..mw];
                    let y = (by0 + row as i32) as f32 + 0.5;
                    // along the straight part of an edge every pixel of a row bends the same way
                    let span = p.straight();
                    let ready = strip.map(|s| &s.px[row * (s.room.1 - s.room.0) as usize..][..(s.room.1 - s.room.0) as usize]);
                    let same = (gpu.is_none() && ready.is_none() && span > 0.).then(|| p.at(p.cx, y));
                    let (mut ca, mut cb) = (0, 0);
                    if let Some(b) = same.as_ref().filter(|_| span > 12. && p.real.is_none()) {
                        (ca, cb) = ((((p.cx - span).ceil() as i32 + 1).max(bx0) - bx0) as usize, ((p.cx + span).floor() as i32 - 1).min(bx1).max(bx0) as usize - left);
                        if cb <= ca { (ca, cb) = (0, 0) } else { p.row(bd, b, (left + ca) as f32 + 0.5, y, &mut line[ca..cb]) }
                    }
                    let mut i = 0;
                    while i < mw {
                        if i == ca && cb > ca { i = cb; continue }
                        let at = i;
                        i += 1;
                        if cov[at] == 0 && next[at] == 0 { continue }
                        let x = left + at;
                        line[at] = if let Some(s) = ready.filter(|_| x as i32 >= sa && (x as i32) < sb) {
                            let v = s[(x as i32 + to - strip.unwrap().room.0) as usize];
                            solid([v[0], v[1], v[2], 255])
                        } else if let Some(g) = gpu {
                            let v = g[row * mw + at].to_le_bytes();
                            solid([v[0], v[1], v[2], 255])
                        } else {
                            let x = x as f32 + 0.5;
                            let b = match &same { Some(b) if (x - p.cx).abs() < span => *b, _ => p.at(x, y) };
                            let c = p.mix(bd, &b, x, y);
                            solid([(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255])
                        }
                    }
                }
                for ((d, c), l) in data.iter_mut().zip(cov).zip(&line[..mw]) {
                    if *c == 255 { *d = *l } else if *c > 0 { *d = over(*d, Col(l.red(), l.green(), l.blue(), 255), *c as f32 / 255.) }
                }
            })
        });
        STRIPS.with(|s| s.replace(strips));
        if p.real.is_some() && g.rim > 0. { self.side_line(&p, g.rim * g.frost.clamp(0., 1.)) }
        #[cfg(windows)]
        if let Some(t) = t0 {
            crate::win::gpu::took(t.elapsed().as_secs_f32() * 1000.)
        }
    }

    /// The thin dark line half a point outside of the sides of measured glass. It takes light away, so over something dark there is next to none.
    fn side_line(&mut self, p: &Lens, much: f32) {
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let w = 0.5 * p.k;
        let (y0, y1) = (((p.cy - p.hh) as i32).max(0), ((p.cy + p.hh).ceil() as i32).min(ph));
        let reach = p.rad.min(p.hw);
        let (l, r_) = (p.cx - p.hw - w - 1., p.cx + p.hw + w + 1.);
        let px = self.px.pixels_mut();
        for (a, b) in [(l, p.cx - p.hw + reach), (p.cx + p.hw - reach, r_)] {
            let (x0, x1) = ((a as i32).max(0), (b.ceil() as i32).min(pw));
            for y in y0..y1 {
                // on the straight part only the few pixels beside the edge matter
                let fy = y as f32 + 0.5 - p.cy;
                let flat = fy.abs() < p.hh - p.soft;
                let (x0, x1) = if !flat { (x0, x1) } else if a < p.cx - p.hw { (x0, x1.min((l + w + 3.) as i32)) } else { (x0.max((r_ - w - 3.) as i32), x1) };
                for x in x0..x1 {
                    let fx = x as f32 + 0.5 - p.cx;
                    let d = sdf(fx, fy, p.hw, p.hh, p.rad);
                    if d <= -0.5 || d >= w + 0.5 { continue }
                    let cov = ((d + 0.5).min(1.) - (d - w + 0.5).max(0.)).clamp(0., 1.);
                    let (nx, ny) = ((fx.abs() - p.hw + p.rad).max(0.), (fy.abs() - p.hh + p.rad).max(0.));
                    let side = if ny <= 0. { 1. } else { nx * nx / (nx * nx + ny * ny).max(1e-6) };
                    let c = &mut px[(y * pw + x) as usize];
                    let k = 1. - 0.42 * side * cov * much;
                    if k < 0.997 { let m = |v: u8| (v as f32 * k + 0.5) as u8; if c.alpha() == 255 { *c = PremultipliedColorU8::from_rgba(m(c.red()), m(c.green()), m(c.blue()), 255).unwrap() } }
                }
            }
        }
    }

    /// Glass over what has been drawn so far, for bars and panels that lie on the picture of their own window.
    pub fn glass_here(&mut self, q: R, rad: f32, g: Glass) {
        if self.rec.is_some() { return self.log(Op::Here(q, rad, g)) }
        let (o, m) = (self.d(q), (HERE * self.s).ceil());
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let (x0, y0, x1, y1) = (((o.x - m).floor() as i32).max(0), ((o.y - m).floor() as i32).max(0), ((o.right() + m).ceil() as i32).min(pw), ((o.bottom() + m).ceil() as i32).min(ph));
        if x1 - x0 < 2 || y1 - y0 < 2 { return }
        let Some(mut p) = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32) else { return };
        // what lies under the open layers belongs to it too
        let (ax, ay) = (self.ox + x0 as f32, self.oy + y0 as f32);
        let mut see = 1.;
        for (l, ox, oy, _, _, a) in &self.stack {
            p.draw_pixmap((ox - ax).round() as i32, (oy - ay).round() as i32, l.as_ref(), &PixmapPaint { opacity: see, ..Default::default() }, Transform::identity(), None);
            see = a.clamp(0., 1.)
        }
        p.draw_pixmap(-x0, -y0, self.px.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        let bd = Backdrop::new(&Arc::new(p), self.screen.0 + ax, self.screen.1 + ay, 12. * self.s);
        // every picture beneath is a new one, so the graphics card would only be busy with fetching them
        let soft = SOFT.swap(true, std::sync::atomic::Ordering::Relaxed);
        self.glass(q, rad, &bd, g);
        SOFT.store(soft, std::sync::atomic::Ordering::Relaxed)
    }

    /// Glass in front of a picture that covers `area`, for small desktops in Settings and in setup.
    pub fn glass_over(&mut self, p: &impl Pic, area: R, q: R, rad: f32, g: Glass) {
        if self.rec.is_some() {
            return self.log(Op::Over(p.keep(), area, q, rad, g));
        }
        self.over_px(&p.keep(), area, q, rad, g)
    }
    pub(crate) fn over_px(&mut self, p: &Keep, area: R, q: R, rad: f32, g: Glass) {
        thread_local!(static LAST: RefCell<Vec<(Keep, u32, u32, Arc<Backdrop>)>> = const { RefCell::new(vec![]) });
        let (w, h) = ((area.w * self.s).round().clamp(1., 4096.) as u32, (area.h * self.s).round().clamp(1., 4096.) as u32);
        let same = |k: &Keep| std::ptr::eq(k.px(), p.px());
        let had = LAST.with(|l| l.borrow().iter().find(|x| same(&x.0) && x.1 == w && x.2 == h).map(|x| x.3.clone()));
        let bd = had.unwrap_or_else(|| {
            let mut c = Canvas::new(w, h, 1.);
            c.cover_px(p.px(), r(0., 0., w as f32, h as f32), 0.);
            let b = Backdrop::new(&Arc::new(c.px), 0., 0., 12. * self.s);
            LAST.with(|l| {
                let mut l = l.borrow_mut();
                l.truncate(2);
                l.insert(0, (p.clone(), w, h, b.clone()))
            });
            b
        });
        let (was, a) = (self.screen, self.d(area));
        self.screen = (-a.x - self.ox, -a.y - self.oy);
        // too small a piece to bother the graphics card with another picture
        let soft = SOFT.swap(true, std::sync::atomic::Ordering::Relaxed);
        self.glass(q, rad, &bd, g);
        SOFT.store(soft, std::sync::atomic::Ordering::Relaxed);
        self.screen = was
    }

    /// A label with a soft point towards `tip`, all one piece of glass: the point grows out of the
    /// label the way a drop does. A thin line of `line` runs around it, a white one just inside.
    pub fn speech(&mut self, q: R, rad: f32, tip: (f32, f32), bd: &Arc<Backdrop>, g: Glass, line: Col) {
        if self.rec.is_some() {
            return self.log(Op::Speech(q, rad, tip, bd.clone(), g, line));
        }
        let k = self.s;
        let (o, all) = (self.d(q), self.d(speech_box(q, tip)));
        let t = (tip.0 * k - self.ox, tip.1 * k - self.oy);
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let (x0, y0) = ((all.x - 2. * k) as i32, (all.y - 2. * k) as i32);
        let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), ((all.right() + 2. * k) as i32 + 1).min(pw), ((all.bottom() + 2. * k) as i32 + 1).min(ph));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (hw, hh) = (o.w / 2., o.h / 2.);
        let (cx, cy) = (o.x + hw, o.y + hh);
        let rad = (rad * k).min(hw.min(hh));
        // where the point leaves the label, and which way it goes
        let up = t.0 >= o.x && t.0 <= o.right();
        let root = if up { (t.0, cy + (t.1 - cy).signum() * (hh - 7. * k).max(0.)) } else { (cx + (t.0 - cx).signum() * (hw - 7. * k).max(0.), t.1) };
        let (ax, ay) = (t.0 - root.0, t.1 - root.1);
        let len = (ax * ax + ay * ay).sqrt().max(1.);
        let (ax, ay) = (ax / len, ay / len);
        let (thick, thin, melt) = if g.rim > 0. { (8.5 * k, 1.6 * k, 9.5 * k) } else { (6.5 * k, 0.6 * k, 1.5 * k) };
        let shape = |x: f32, y: f32| {
            let a = sdf(x - cx, y - cy, hw, hh, rad);
            let (px, py) = (x - root.0, y - root.1);
            let l = ((px * ax + py * ay) / (len - thin)).clamp(0., 1.);
            let (ex, ey) = (px - ax * l * (len - thin), py - ay * l * (len - thin));
            let b = (ex * ex + ey * ey).sqrt() - (thick + (thin - thick) * l);
            let h = (0.5 + 0.5 * (b - a) / melt).clamp(0., 1.);
            b + (a - b) * h - melt * h * (1. - h)
        };
        let (sx, sy) = (self.screen.0 + self.ox, self.screen.1 + self.oy);
        let (glossy, hair) = (g.rim.min(1.), (0.5 * k).max(1.));
        let ta = g.tint.3 as f32 / 255.;
        bands(&mut self.px.pixels_mut()[(y0 * pw) as usize..(y1 * pw) as usize], pw as usize, (x1 - x0) as usize, |row, data| {
            let y = (y0 + row as i32) as f32 + 0.5;
            for px in x0..x1 {
                let x = px as f32 + 0.5;
                let d = shape(x, y);
                if d >= hair + 0.5 {
                    continue;
                }
                let n = (shape(x + 0.5, y) - shape(x - 0.5, y), shape(x, y + 0.5) - shape(x, y - 0.5));
                let cov = (0.5 - d).clamp(0., 1.);
                let out = (hair + 0.5 - d).clamp(0., 1.) - cov;
                let at = &mut data[px as usize];
                if out > 0. {
                    // fainter on top, where the light comes from
                    let a = if g.rim > 0. { 0.45 + 0.55 * (1. + n.1.min(0.)) } else { 1. };
                    *at = over(*at, Col(line.0, line.1, line.2, 255), out * a * line.3 as f32 / 255.)
                }
                if cov <= 0. {
                    continue;
                }
                let e = -d / k;
                let u = 1. - (e / 7.).clamp(0., 1.);
                let q = g.lens * 11. * k * (1. - (1. - u * u).max(0.).sqrt());
                let (bx, by) = (x + sx - n.0 * q, y + sy - n.1 * q);
                let (a, b, w) = if g.frost < 0.5 { (bd.clear(bx, by), bd.near(bx, by), g.frost * 2.) } else { (bd.near(bx, by), bd.sample(bx, by), g.frost * 2. - 1.) };
                let c: [f32; 3] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * w.clamp(0., 1.));
                let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
                let tint = [g.tint.0 as f32, g.tint.1 as f32, g.tint.2 as f32];
                // a bright line one point wide, and light from above fading into the label
                let rim = glossy * (0.95 * (1.3 - e).clamp(0., 1.) * if ta > 0.5 && g.tint.luma() < 0.5 { 0.34 } else { 1. } + (0.34 * (-e / 3.5).exp()) * (0.35 - 0.65 * n.1).max(0.15));
                // the light on the rim has a touch of the color beside the label
                let glow = if e < 3. && g.rim > 0. { let o = bd.near(x + sx + n.0 * 9. * k, y + sy + n.1 * 9. * k); let m = o[0].max(o[1]).max(o[2]).max(24.); let gray = o[0].min(o[1]).min(o[2]); let s = ((m - gray) / m * 0.55).min(0.45); [0, 1, 2].map(|i| 255. * (1. - s) + o[i] / m * 255. * s) } else { [255.; 3] };
                let v: [u8; 3] = std::array::from_fn(|i| {
                    let v = l + (c[i] - l) * g.sat;
                    let v = v + (tint[i] - v) * ta;
                    (v + (glow[i] - v) * rim.min(1.) + 0.5).clamp(0., 255.) as u8
                });
                *at = over(*at, Col(v[0], v[1], v[2], 255), cov)
            }
        })
    }

    /// What lies behind, slightly blurred, fading in from the left and out at the bottom over `fade` points.
    pub fn veil(&mut self, q: R, bd: &Arc<Backdrop>, fade: f32) {
        if self.rec.is_some() {
            return self.log(Op::Veil(q, bd.clone(), fade));
        }
        let o = self.d(q);
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let (x0, y0, x1, y1) = ((o.x as i32).max(0), (o.y as i32).max(0), (o.right() as i32).min(pw), (o.bottom() as i32).min(ph));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (sx, sy, f) = (self.screen.0 + self.ox, self.screen.1 + self.oy, fade * self.s);
        let ease = |v: f32| { let t = v.clamp(0., 1.); t * t * (3. - 2. * t) };
        bands(&mut self.px.pixels_mut()[(y0 * pw) as usize..(y1 * pw) as usize], pw as usize, (x1 - x0) as usize, |row, data| {
            let y = (y0 + row as i32) as f32 + 0.5;
            let down = ease((o.bottom() - y) / f);
            for x in x0..x1 {
                let a = down * ease((x as f32 + 0.5 - o.x) / f);
                if a > 0.004 {
                    let c = bd.near(x as f32 + 0.5 + sx, y + sy);
                    // and a little darker
                    data[x as usize] = over(data[x as usize], Col((c[0] * 0.867 + 3.5) as u8, (c[1] * 0.867 + 3.5) as u8, (c[2] * 0.867 + 3.5) as u8, 255), a)
                }
            }
        })
    }
    /// Light under the glass where it is pressed: brightest at the pointer, and gone after `reach`.
    pub fn glow(&mut self, q: R, rad: f32, at: (f32, f32), reach: f32, a: f32) {
        if a < 0.004 { return }
        if self.rec.is_some() { return self.log(Op::Glow(q, rad, at, reach, a)) }
        let o = self.d(q);
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let (x0, y0, x1, y1) = ((o.x.floor() as i32).max(0), (o.y.floor() as i32).max(0), (o.right().ceil() as i32).min(pw), (o.bottom().ceil() as i32).min(ph));
        if x1 <= x0 || y1 <= y0 { return }
        let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
        let Some(mut m) = Mask::new(w, h) else { return };
        if let Some(q) = squircle(o.x - x0 as f32, o.y - y0 as f32, o.w, o.h, rad * self.s) { m.fill_path(&q, FillRule::Winding, true, Transform::identity()) }
        let (cx, cy, k) = (at.0 * self.s - self.ox, at.1 * self.s - self.oy, 1. / (reach * self.s).powi(2));
        let md = m.data();
        let px: &mut [[u8; 4]] = self.px.data_mut().as_chunks_mut().0;
        for y in y0..y1 {
            let dy = (y as f32 + 0.5 - cy).powi(2);
            for x in x0..x1 {
                let c = md[((y - y0) as u32 * w + (x - x0) as u32) as usize];
                if c == 0 { continue }
                let v = a * (-((x as f32 + 0.5 - cx).powi(2) + dy) * k).exp() * c as f32 / 255.;
                if v < 0.003 { continue }
                // light is added to what is there, so nothing gets milky that is bright already
                let p = &mut px[(y * pw + x) as usize];
                for j in 0..3 { p[j] = (p[j] as f32 + (255. - p[j] as f32) * v + 0.5) as u8 }
                p[3] = (p[3] as f32 + (255. - p[3] as f32) * v + 0.5) as u8
            }
        }
    }
    /// Blurs what has been drawn in `q` so far, this many points far.
    pub fn mist(&mut self, q: R, blur: f32) {
        if self.rec.is_some() { return self.log(Op::Mist(q, blur)) }
        let o = self.d(q);
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let (x0, y0, x1, y1) = ((o.x.round() as i32).max(0), (o.y.round() as i32).max(0), (o.right().round() as i32).min(pw), (o.bottom().round() as i32).min(ph));
        let rad = (blur * self.s * 0.5).round() as i32;
        if x1 - x0 < 2 || y1 - y0 < 2 || rad < 1 { return }
        // it may look at what lies just below, so nothing jumps at the lower edge
        let y2 = (y1 + rad * 2).min(ph);
        let (w, h) = ((x1 - x0) as usize, (y2 - y0) as usize);
        let px: &mut [[u8; 4]] = self.px.data_mut().as_chunks_mut().0;
        let mut a: Vec<[u8; 4]> = Vec::with_capacity(w * h);
        for y in y0..y2 { a.extend_from_slice(&px[(y * pw + x0) as usize..(y * pw + x1) as usize]) }
        let mut b = vec![[0u8; 4]; w * h];
        // two boxes each way are close enough to a lens out of focus
        let run = |from: &[[u8; 4]], to: &mut [[u8; 4]], n: usize, step: usize, lines: usize, gap: usize| {
            let (r, k) = (rad as usize, 2 * rad as u32 + 1);
            for l in 0..lines {
                let at = |i: usize| from[l * gap + i.min(n - 1) * step];
                let mut sum = [0u32; 4];
                for i in 0..2 * r + 1 { let p = at(i.saturating_sub(r)); for c in 0..4 { sum[c] += p[c] as u32 } }
                for i in 0..n {
                    to[l * gap + i * step] = std::array::from_fn(|c| ((sum[c] + k / 2) / k) as u8);
                    let (p, q) = (at(i + r + 1), at(i.saturating_sub(r)));
                    for c in 0..4 { sum[c] = sum[c] + p[c] as u32 - q[c] as u32 }
                }
            }
        };
        for _ in 0..2 { run(&a, &mut b, w, 1, h, w); run(&b, &mut a, h, w, w, 1) }
        for y in y0..y1 { px[(y * pw + x0) as usize..(y * pw + x1) as usize].copy_from_slice(&a[(y - y0) as usize * w..][..w]) }
    }
    /// Redirects drawing into an offscreen layer clipped to `q`.
    pub fn push(&mut self, q: R, alpha: f32) {
        if self.rec.is_some() {
            return self.log(Op::Push { q, alpha, end: 0, crop: true });
        }
        self.push_layer(q, alpha, false)
    }
    /// `crop` leaves out whatever falls outside the current target.
    pub(crate) fn push_layer(&mut self, q: R, alpha: f32, crop: bool) {
        let d = self.d(q);
        let (mut x, mut y) = (rnd(d.x) as i32, rnd(d.y) as i32);
        let (mut x1, mut y1) = (rnd(d.right()) as i32, rnd(d.bottom()) as i32);
        if crop {
            x = x.max(0);
            y = y.max(0);
            x1 = x1.min(self.px.width() as i32);
            y1 = y1.min(self.px.height() as i32);
        }
        let np = pooled((x1 - x).clamp(1, 8192) as u32, (y1 - y).clamp(1, 8192) as u32);
        let old = std::mem::replace(&mut self.px, np);
        self.stack.push((old, self.ox, self.oy, x, y, alpha));
        self.ox += x as f32;
        self.oy += y as f32;
    }
    pub fn pop(&mut self) {
        if self.rec.is_some() {
            return self.log(Op::Pop);
        }
        if let Some((old, ox, oy, x, y, a)) = self.stack.pop() {
            let l = std::mem::replace(&mut self.px, old);
            self.ox = ox;
            self.oy = oy;
            lay_over(&mut self.px, &l, x, y, a.clamp(0., 1.));
            pool_back(l)
        }
    }
    /// Pops a layer and composites it scaled about a logical point.
    pub fn pop_scaled(&mut self, k: f32, cx: f32, cy: f32) {
        if self.rec.is_some() {
            return self.log(Op::PopScaled(k, cx, cy));
        }
        if let Some((old, ox, oy, x, y, a)) = self.stack.pop() {
            let l = std::mem::replace(&mut self.px, old);
            self.ox = ox;
            self.oy = oy;
            let (px, py) = (cx * self.s - ox, cy * self.s - oy);
            let t = Transform::from_row(k, 0., 0., k, px - px * k, py - py * k);
            let pp = PixmapPaint { opacity: a.clamp(0., 1.), quality: FilterQuality::Bilinear, ..Default::default() };
            self.px.draw_pixmap(x, y, l.as_ref(), &pp, t, None);
        }
    }
    /// Clears everything outside the rounded rect (used to round whole windows).
    pub fn clip_window(&mut self, q: R, rad: f32) {
        if self.rec.is_some() {
            return self.log(Op::Clip(q, rad));
        }
        let d = self.d(q);
        if let (Some(mut m), Some(p)) = (Mask::new(self.px.width(), self.px.height()), squircle(d.x, d.y, d.w, d.h, rad * self.s)) {
            m.fill_path(&p, FillRule::Winding, true, Transform::identity());
            self.px.apply_mask(&m);
        }
    }
}

/// Every piece of glass has a number of its own, so that nobody takes the row of another one.
static TURN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
#[inline(always)]
fn solid(c: [u8; 4]) -> PremultipliedColorU8 {
    // SAFETY: it is these four bytes and nothing else, and with an alpha of 255 every color is allowed
    unsafe { std::mem::transmute::<[u8; 4], PremultipliedColorU8>(c) }
}
type Shade = ([u32; 7], usize, usize, Arc<Vec<(u16, u16, Vec<u8>)>>);
thread_local!(static SHADES: RefCell<Vec<Shade>> = const { RefCell::new(vec![]) });
thread_local!(static POOL: RefCell<Vec<Vec<u8>>> = const { RefCell::new(vec![]) });
/// An empty picture, in memory that was used a moment ago. Asking Windows for new memory costs more than drawing.
fn pooled(w: u32, h: u32) -> Pixmap {
    let n = w as usize * h as usize * 4;
    let v = POOL.with(|p| { let mut p = p.borrow_mut(); p.iter().position(|v| v.capacity() >= n && v.capacity() < n * 3 + 65_536).map(|i| p.swap_remove(i)) });
    match v {
        Some(mut v) => { v.clear(); v.resize(n, 0); Pixmap::from_vec(v, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap() }
        None => Pixmap::new(w, h).unwrap(),
    }
}
fn pool_back(p: Pixmap) {
    let v = p.take();
    if v.capacity() > 4096 && v.capacity() < 40 << 20 { POOL.with(|p| { let mut p = p.borrow_mut(); if p.len() > 5 { p.remove(0); } p.push(v) }) }
}
/// Lays `top` over `o` from the pixel (`x`, `y`) on, this strong.
fn lay_over(o: &mut Pixmap, top: &Pixmap, x: i32, y: i32, a: f32) {
    let (pw, ph, w, h) = (o.width() as i32, o.height() as i32, top.width() as i32, top.height() as i32);
    let (x0, x1, y0, y1) = (x.max(0), (x + w).min(pw), y.max(0), (y + h).min(ph));
    let k = (a * 256. + 0.5) as u32;
    if x0 >= x1 || y0 >= y1 || k == 0 { return }
    let src: &[[u8; 4]] = top.data().as_chunks().0;
    let dst: &mut [[u8; 4]] = o.data_mut().as_chunks_mut().0;
    let n = (x1 - x0) as usize;
    bands(&mut dst[(y0 * pw) as usize..(y1 * pw) as usize], pw as usize, n / 2, |row, d| {
        let s = &src[((y0 - y + row as i32) * w + x0 - x) as usize..][..n];
        for (d, s) in d[x0 as usize..x1 as usize].iter_mut().zip(s) {
            let s = u32::from_le_bytes(*s);
            if s == 0 { continue }
            if s >> 24 == 255 && k == 256 { *d = s.to_le_bytes(); continue }
            // two colors at once
            let (rb, ga) = (((s & 0x00ff00ff) * k >> 8) & 0x00ff00ff, ((s >> 8 & 0x00ff00ff) * k) & 0xff00ff00);
            let s = rb | ga;
            let i = 255 - (s >> 24);
            let e = u32::from_le_bytes(*d);
            let half = |v: u32| { let t = v * i + 0x00800080; (t + (t >> 8 & 0x00ff00ff)) >> 8 & 0x00ff00ff };
            *d = (s + (half(e & 0x00ff00ff) | half(e >> 8 & 0x00ff00ff) << 8)).to_le_bytes()
        }
    })
}
/// Runs `f(row, pixels)` for every row, on several cores when there is enough to do.
fn bands<T: Send>(data: &mut [T], stride: usize, w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    use std::sync::OnceLock;
    static N: OnceLock<usize> = OnceLock::new();
    let rows = data.len() / stride;
    let n = (*N.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get().min(8)))).min(w * rows / 24_000).max(1);
    if n == 1 {
        for (y, r) in data.chunks_exact_mut(stride).enumerate() {
            f(y, r)
        }
        return;
    }
    // small slices handed out in turn, so no core waits on a heavy one
    let step = rows.div_ceil(n * 3).max(1);
    let jobs = std::sync::Mutex::new(data.chunks_mut(step * stride).enumerate());
    let work = || loop {
        let Some((i, part)) = jobs.lock().unwrap().next() else { break };
        for (y, r) in part.chunks_exact_mut(stride).enumerate() {
            f(i * step + y, r)
        }
    };
    crew::all(n - 1, &work)
}
/// `bands` for other pictures of ours.
pub fn rows<T: Send>(data: &mut [T], stride: usize, f: impl Fn(usize, &mut [T]) + Sync) { bands(data, stride, stride, f) }
/// Threads that stay and wait for work. Starting one takes Windows longer than drawing a button.
mod crew {
    use std::sync::{Condvar, Mutex, OnceLock};
    type Job = &'static (dyn Fn() + Sync);
    #[derive(Default)]
    struct Now { job: Option<Job>, turn: u64, want: usize, busy: usize }
    struct Crew { now: Mutex<Now>, go: Condvar, done: Condvar, size: usize }
    static CREW: OnceLock<Crew> = OnceLock::new();
    /// One at a time: whoever comes while the crew is busy does it alone.
    static TAKEN: Mutex<()> = Mutex::new(());
    fn crew() -> &'static Crew {
        static BORN: std::sync::Once = std::sync::Once::new();
        let c = CREW.get_or_init(|| Crew { now: Mutex::new(Now::default()), go: Condvar::new(), done: Condvar::new(), size: std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) - 1 });
        BORN.call_once(|| for _ in 0..c.size { let _ = std::thread::Builder::new().name("paint".into()).spawn(move || {
            #[cfg(windows)]
            unsafe { use windows::Win32::System::Threading::*; let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
            let mut had = 0;
            loop {
                let job = {
                    let mut n = c.now.lock().unwrap_or_else(|e| e.into_inner());
                    while n.turn == had || n.want == 0 { n = c.go.wait(n).unwrap_or_else(|e| e.into_inner()) }
                    had = n.turn;
                    n.want -= 1;
                    n.busy += 1;
                    n.job
                };
                /// Says so even if drawing fails, or everybody would wait for ever.
                struct Done(&'static Crew);
                impl Drop for Done { fn drop(&mut self) { let mut n = self.0.now.lock().unwrap_or_else(|e| e.into_inner()); n.busy -= 1; if n.busy == 0 { self.0.done.notify_all() } } }
                let _done = Done(c);
                if let Some(j) = job { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(j)); }
            }
        }); });
        c
    }
    /// Runs `f` here and on up to `more` others, and comes back when all of them are done.
    pub fn all(more: usize, f: &(dyn Fn() + Sync)) {
        let Ok(_one) = TAKEN.try_lock() else { return f() };
        let c = crew();
        let more = more.min(c.size);
        if more > 0 {
            let mut n = c.now.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: nobody holds on to it once `busy` is back at nothing and `want` is, which is waited for below
            n.job = Some(unsafe { std::mem::transmute::<&(dyn Fn() + Sync), Job>(f) });
            n.turn += 1;
            n.want = more;
            drop(n);
            if more == 1 { c.go.notify_one() } else { c.go.notify_all() }
        }
        /// Waits also when `f` fails here, because the others still use what belongs to this function.
        struct Wait(&'static Crew);
        impl Drop for Wait {
            fn drop(&mut self) {
                let mut n = self.0.now.lock().unwrap_or_else(|e| e.into_inner());
                // who hasn't come by now isn't needed any more
                n.want = 0;
                while n.busy > 0 { n = self.0.done.wait(n).unwrap_or_else(|e| e.into_inner()) }
                n.job = None
            }
        }
        let _wait = Wait(c);
        f()
    }
}
/// `over` for many pixels in a row.
fn fill_over(row: &mut [PremultipliedColorU8], c: Col, a: f32) {
    // shadows mostly fall on nothing, and then all of the row comes out alike
    let (mut from, mut to) = (row[0], over(row[0], c, a));
    for p in row {
        if *p != from {
            (from, to) = (*p, over(*p, c, a))
        }
        *p = to
    }
}
/// Leaves the graphics card out of it, which rounds colors a little differently.
/// Tests that change what all painters share wait for each other.
#[cfg(test)]
pub static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub static SOFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Draws everything the long way round, to compare with.
pub static SLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Colors of glass along its straight part. They depend on what is behind and on the height, not on how wide the
/// glass is, so a Dock that grows and shrinks under the pointer only has to work out its ends.
struct Strip {
    key: u64,
    h: usize,
    /// Columns there is room for, and those that are filled, in pixels of the screen
    room: (i32, i32),
    have: (i32, i32),
    px: Vec<[u8; 4]>,
}
#[derive(Default)]
struct Strips {
    l: Vec<Strip>,
    /// Asked for once so far. Only what comes again is worth keeping.
    seen: Vec<u64>,
}
thread_local! { static STRIPS: RefCell<Strips> = RefCell::default(); }
/// Gives back the memory while nothing moves.
pub fn forget_glass() {
    STRIPS.with(|s| *s.borrow_mut() = Strips::default())
}
impl Strips {
    /// Makes sure columns `a..b` are there, asking `make(columns, room to write to, its width)` for what is missing.
    fn get(&mut self, key: u64, h: usize, a: i32, b: i32, mut make: impl FnMut(i32, i32, &mut [[u8; 4]], usize, usize)) -> Option<&Strip> {
        let n = match self.l.iter().position(|s| s.key == key) {
            Some(n) => n,
            None => {
                if !self.seen.contains(&key) {
                    if self.seen.len() > 15 {
                        self.seen.remove(0);
                    }
                    self.seen.push(key);
                    return None;
                }
                if self.l.len() > 3 {
                    self.l.remove(0);
                }
                self.l.push(Strip { key, h, room: (a, a), have: (a, a), px: vec![] });
                self.l.len() - 1
            }
        };
        let s = &mut self.l[n];
        if a < s.room.0 || b > s.room.1 {
            let to = (a.min(s.room.0) - 64, b.max(s.room.1) + 64);
            let (w, old) = ((to.1 - to.0) as usize, (s.room.1 - s.room.0) as usize);
            let mut px = vec![[0; 4]; w * h];
            if old > 0 {
                let o = (s.room.0 - to.0) as usize;
                for (n, l) in px.chunks_exact_mut(w).zip(s.px.chunks_exact(old)) {
                    n[o..o + old].copy_from_slice(l)
                }
            }
            (s.px, s.room) = (px, to)
        }
        let (w, r0) = ((s.room.1 - s.room.0) as usize, s.room.0);
        if s.have.0 >= s.have.1 {
            s.have = (a, a)
        }
        // a few more than needed, since the next picture will want them
        if a < s.have.0 {
            let c = (a - 12).max(r0);
            make(c, s.have.0, &mut s.px, w, (c - r0) as usize);
            s.have.0 = c
        }
        if b > s.have.1 {
            let c = (b + 12).min(s.room.1);
            make(s.have.1, c, &mut s.px, w, (s.have.1 - r0) as usize);
            s.have.1 = c
        }
        Some(s)
    }
}
#[inline]
fn over(d: PremultipliedColorU8, c: Col, a: f32) -> PremultipliedColorU8 {
    let ia = 1. - a;
    let m = |s: u8, d: u8| (s as f32 * a + d as f32 * ia + 0.5) as u8;
    let na = (255. * a + d.alpha() as f32 * ia + 0.5).min(255.) as u8;
    PremultipliedColorU8::from_rgba(m(c.0, d.red()).min(na), m(c.1, d.green()).min(na), m(c.2, d.blue()).min(na), na).unwrap_or(d)
}
fn blend_mask(px: &mut Pixmap, x: i32, y: i32, w: usize, h: usize, col: Col, m: impl Fn(usize) -> u8) {
    let (pw, ph) = (px.width() as i32, px.height() as i32);
    let ca = col.3 as u32;
    let (cr, cg, cb) = (col.0 as u32, col.1 as u32, col.2 as u32);
    let data = px.data_mut();
    for j in (-y).max(0)..(h as i32).min(ph - y) {
        let yy = y + j;
        for i in (-x).max(0)..(w as i32).min(pw - x) {
            let xx = x + i;
            let a = m(j as usize * w + i as usize) as u32;
            if a == 0 {
                continue;
            }
            let a = a * ca / 255;
            let ia = 255 - a;
            let o = ((yy * pw + xx) * 4) as usize;
            let p = &mut data[o..o + 4];
            p[0] = ((cr * a + p[0] as u32 * ia + 127) / 255) as u8;
            p[1] = ((cg * a + p[1] as u32 * ia + 127) / 255) as u8;
            p[2] = ((cb * a + p[2] as u32 * ia + 127) / 255) as u8;
            p[3] = ((255 * a + p[3] as u32 * ia + 127) / 255) as u8;
        }
    }
}
fn blend_pic(px: &mut Pixmap, x: i32, y: i32, p: &Pixmap, a: u8) {
    let (pw, ph, w, h) = (px.width() as i32, px.height() as i32, p.width() as i32, p.height() as i32);
    let (d, s, a) = (px.data_mut(), p.data(), a as u32);
    for j in (-y).max(0)..h.min(ph - y) {
        for i in (-x).max(0)..w.min(pw - x) {
            let (n, o) = (((j * w + i) * 4) as usize, (((y + j) * pw + x + i) * 4) as usize);
            let sa = s[n + 3] as u32 * a / 255;
            if sa > 0 {
                for c in 0..4 {
                    d[o + c] = ((s[n + c] as u32 * a + d[o + c] as u32 * (255 - sa) + 127) / 255).min(255) as u8
                }
            }
        }
    }
}
pub fn halve(p: &Pixmap) -> Pixmap {
    let (w, h) = ((p.width() / 2).max(1), (p.height() / 2).max(1));
    let mut o = Pixmap::new(w, h).unwrap();
    let sw = p.width() as usize;
    let s = p.data();
    let d = o.data_mut();
    for y in 0..h as usize {
        for x in 0..w as usize {
            let a = (y * 2 * sw + x * 2) * 4;
            let b = a + if x * 2 + 1 < sw { 4 } else { 0 };
            let dn = if (y * 2 + 1) < p.height() as usize { sw * 4 } else { 0 };
            for c in 0..4 {
                d[(y * w as usize + x) * 4 + c] =
                    ((s[a + c] as u32 + s[b + c] as u32 + s[a + dn + c] as u32 + s[b + dn + c] as u32 + 2) / 4) as u8;
            }
        }
    }
    o
}
fn erf(x: f32) -> f32 {
    let t = 1. / (1. + 0.3275911 * x.abs());
    let y = 1. - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-x * x).exp();
    if x < 0. {
        -y
    } else {
        y
    }
}
/// Decode common image formats into a premultiplied pixmap, limited to `max` pixels on the long side.
pub fn decode(bytes: &[u8], max: u32) -> Option<Pixmap> {
    if crate::heic::is_heic(bytes) {
        let p = crate::heic::load(bytes, false)?;
        return Some(shrink(p, max));
    }
    if bytes.starts_with(b"icns") {
        return decode(crate::pictures::icns(bytes)?, max);
    }
    let head = &bytes[..bytes.len().min(600)];
    if !head.contains(&0) && head.windows(4).any(|w| w == b"<svg") {
        return crate::pictures::svg(bytes, max.min(2048));
    }
    let mut rd = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    if rd.format().is_none() {
        // TGA files don't start with anything that says so; their type and depth have to make sense
        let tga = bytes.len() > 18 && bytes[1] < 2 && matches!(bytes[2], 1 | 2 | 3 | 9 | 10 | 11) && matches!(bytes[16], 8 | 16 | 24 | 32);
        if !tga {
            return None;
        }
        rd.set_format(image::ImageFormat::Tga)
    }
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(512 << 20);
    rd.limits(lim);
    let mut im = rd.decode().ok()?;
    if im.width().max(im.height()) > max {
        im = im.thumbnail(max, max);
    }
    let im = im.to_rgba8();
    from_rgba(im.width(), im.height(), im.as_raw())
}
/// Halves until the long side is within `max`.
pub fn shrink(mut p: Pixmap, max: u32) -> Pixmap {
    while p.width().max(p.height()) >= max.saturating_mul(2) {
        p = halve(&p)
    }
    let m = p.width().max(p.height());
    if m > max {
        let k = max as f32 / m as f32;
        let (w, h) = (((p.width() as f32 * k) as u32).max(1), ((p.height() as f32 * k) as u32).max(1));
        let mut c = Canvas::new(w, h, 1.);
        c.image(&p, r(0., 0., w as f32, h as f32), 1.);
        return c.px;
    }
    p
}
pub fn from_rgba(w: u32, h: u32, d: &[u8]) -> Option<Pixmap> {
    let mut p = Pixmap::new(w, h)?;
    for (o, s) in p.data_mut().chunks_exact_mut(4).zip(d.chunks_exact(4)) {
        let a = s[3] as u32;
        for i in 0..3 {
            o[i] = ((s[i] as u32 * a + 127) / 255) as u8
        }
        o[3] = s[3];
    }
    Some(p)
}

#[cfg(test)]
mod real_glass {
    use super::*;
    fn over(gray: u8, side: f32, dark: bool, w: f32, h: f32) -> Pixmap {
        let mut p = Pixmap::new(700, 500).unwrap();
        for q in p.pixels_mut() { *q = solid([gray, gray, gray, 255]) }
        let bd = Backdrop::new(&Arc::new(p), 0., 0., 30.);
        let mut c = Canvas::new(700, 500, 2.);
        c.glass(r(20., 20., w, h), h / 2., &bd, Glass { tint: if dark { Col::BLACK } else { Col::WHITE }.a(0.), lens: 1., rim: 1., sat: 1., frost: 1., side });
        c.px
    }
    /// The same numbers the Mac showed, for three materials, two sizes and three backgrounds.
    #[test]
    #[ignore]
    fn how_long() {
        let mut p = Pixmap::new(1600, 1000).unwrap(); for (i, c) in p.pixels_mut().iter_mut().enumerate() { let (x, y) = (i % 1600, i / 1600); *c = PremultipliedColorU8::from_rgba((x / 7 % 255) as u8, (y / 5 % 255) as u8, ((x + y) / 9 % 255) as u8, 255).unwrap() }
        let bd = Backdrop::new(&Arc::new(p), 0., 0., 30.);
        for (n, w, h, r_, side) in [("dock", 1100., 96., 30., 4.), ("dock old", 1100., 96., 30., 1.), ("menu", 260., 420., 14., 3.), ("menu old", 260., 420., 14., 0.6), ("center", 360., 620., 30., 3.), ("module", 150., 150., 34., 4.)] {
            let mut c = Canvas::new(1600, 1000, 1.5); let t = std::time::Instant::now(); let g = Glass { tint: Col::WHITE.a(0.2), lens: 1., rim: 1., sat: 1., frost: 1., side };
            for i in 0..20 { c.glass(r(20. + i as f32 * 0.3, 20., w / 1.5, h / 1.5), r_, &bd, g) }
            println!("{n}: {:.2} ms", t.elapsed().as_secs_f32() * 50.)
        }
    }
    /// Draws pieces of glass over a picture: SS_ON="in.png out.png", SS_AT="x y w h corner side dark tint(r,g,b,a) sat frost|..." in points of a screen with two pixels each.
    #[test]
    #[ignore]
    fn over_a_picture() {
        let on = std::env::var("SS_ON").unwrap(); let (a, b) = on.split_once(' ').unwrap();
        let p = Arc::new(Pixmap::load_png(a).unwrap()); let bd = Backdrop::new(&p, 0., 0., 60.); let mut c = Canvas::new(p.width(), p.height(), 2.); c.px = (*p).clone();
        for l in std::env::var("SS_AT").unwrap().split('|') {
            let v: Vec<f32> = l.split(' ').map(|x| x.parse().unwrap()).collect();
            c.glass(r(v[0], v[1], v[2], v[3]), v[4], &bd, Glass { tint: Col(v[6] as u8, v[7] as u8, v[8] as u8, v[9] as u8), lens: 1., rim: v[12], sat: v[10], frost: v[11], side: v[5] })
        }
        c.px.save_png(b).unwrap()
    }
    #[test]
    fn it_is_as_bright_as_on_a_mac() {
        for (side, dark, h, v) in [(3., false, 44., [32, 153, 255]), (3., true, 160., [32, 153, 255]), (4., false, 44., [132, 196, 255]), (4., false, 160., [136, 205, 255]), (4., true, 44., [32, 133, 184]), (4., true, 160., [32, 115, 121])] {
            for (gray, want) in [0u8, 127, 255].into_iter().zip(v) {
                let p = over(gray, side, dark, 300., h);
                let c = p.pixel(340, (40. + h) as u32).unwrap().green() as i32;
                assert!((c - want).abs() <= 2, "side {side} dark {dark} height {h} over {gray}: {c}, not {want}")
            }
        }
    }
    /// Half there, the picture behind has lost half its contrast, and the glass has a fifth of its color.
    #[test]
    fn it_comes_up_as_on_a_mac() {
        let at = |frost: f32, press: f32| {
            let mut p = Pixmap::new(700, 500).unwrap();
            for q in p.pixels_mut() { *q = solid([75, 116, 178, 255]) }
            let bd = Backdrop::new(&Arc::new(p), 0., 0., 30.);
            let mut c = Canvas::new(700, 500, 2.);
            c.glass(r(20., 20., 240., 140.), 32., &bd, Glass { tint: Col::WHITE.a(0.), lens: 1., rim: 1., sat: 1., frost, side: 4. }.pressed(press));
            let p = c.px.pixel(280, 180).unwrap();
            p.red() as f32
        };
        let (none, all) = (75., at(1., 0.));
        assert!((all - 160.).abs() < 4., "{all}");
        for (there, color) in [(0.24, 0.06), (0.37, 0.12), (0.50, 0.22), (0.66, 0.36), (0.81, 0.58), (0.92, 0.82)] {
            let v = (at(there, 0.) - none) / (all - none);
            assert!((v - color).abs() < 0.07, "{there} there: {v}, not {color}")
        }
        assert!(at(1., 1.) > all + 5.);
        let g = Glass::grown(r(10., 10., 44., 44.), 1.);
        assert!((g.w - 47.).abs() < 0.01 && (g.x - 8.5).abs() < 0.01);
    }
    /// At every depth it shows the place the Mac's glass showed: points in from the edge, and how much further in it looks.
    #[test]
    fn it_bends_as_far_as_on_a_mac() {
        let bd = Backdrop::new(&Arc::new(Pixmap::new(8, 8).unwrap()), 0., 0., 0.);
        for (h, seen) in [(44., [(1.25, 17.58), (5.25, 7.39), (10.25, 1.88)]), (80., [(1.25, 33.91), (5.25, 16.89), (10.25, 6.62)]), (240., [(1.25, 39.18), (5.25, 19.49), (10.25, 7.61)])] {
            let l = Lens::new(&bd, r(0., 0., 800., h * 2.), 26., 2., Glass { tint: Col::WHITE.a(0.), lens: 1., rim: 1., sat: 1., frost: 1., side: 3. }, (0., 0.));
            for (d, q) in seen { let b = l.at(400., d * 2.); assert!((b.q / 2. - q).abs() < 0.12, "{h} points high, {d} in: {} not {q}", b.q / 2.) }
        }
    }
    /// For comparing with pictures from a Mac: SS_MAC is a folder with them, and the glass is written beside them.
    #[test]
    #[ignore]
    fn beside_a_mac() {
        let dir = std::path::PathBuf::from(std::env::var_os("SS_MAC").unwrap());
        for n in ["scene", "hills", "dusk", "letters", "ramp", "fine"] {
            let p = Arc::new(Pixmap::load_png(dir.join(format!("bare-{n}.png"))).unwrap());
            let bd = Backdrop::new(&p, 0., 0., 60.);
            for (name, side, dark) in [("clear", 3., false), ("light", 4., false), ("dark", 4., true)] {
                let mut c = Canvas::new(p.width(), p.height(), 2.);
                c.px = (*p).clone();
                for (x, y, w, h, k) in [(20., 20., 620., 420., 26.), (670., 20., 220., 560., 18.), (20., 480., 620., 76., 30.), (920., 20., 180., 560., 90.)] {
                    c.glass(r(x, y, w, h), k, &bd, Glass { tint: if dark { Col::BLACK } else { Col::WHITE }.a(0.), lens: 1., rim: 1., sat: 1., frost: 1., side })
                }
                c.px.save_png(dir.join(format!("ours-{name}-{n}.png"))).unwrap()
            }
        }
    }
}
