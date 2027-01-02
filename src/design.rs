//! What Simple Design works on: pages of shapes, how they look, and how they turn into pictures.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;
use tiny_skia::{BlendMode, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint as Ink, PathBuilder, Pattern, Pixmap, PixmapPaint, Point, RadialGradient, SpreadMode, StrokeDash, Transform};

pub type Rgba = [u8; 4];
pub type P = (f32, f32);
pub const ENDING: &str = "simpledesign";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    Solid(Rgba),
    /// Colors at places from 0 to 1, and the direction in degrees
    Linear(Vec<(f32, Rgba)>, f32),
    Radial(Vec<(f32, Rgba)>),
    /// A picture of the document: 0 covers, 1 fits, 2 stretches, 3 repeats
    Image(String, u8),
}
impl Fill {
    pub fn first(&self) -> Rgba {
        match self { Fill::Solid(c) => *c, Fill::Linear(s, _) | Fill::Radial(s) => s.first().map_or([0, 0, 0, 255], |s| s.1), Fill::Image(..) => [180, 180, 184, 255] }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paint {
    pub fill: Fill,
    pub on: bool,
    pub see: f32,
}
impl Default for Paint { fn default() -> Paint { Paint { fill: Fill::Solid([217, 217, 217, 255]), on: true, see: 1. } } }
impl Paint { pub fn solid(c: Rgba) -> Paint { Paint { fill: Fill::Solid(c), ..Default::default() } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stroke {
    pub paint: Paint,
    pub width: f32,
    /// 0 inside the edge, 1 on it, 2 outside
    pub place: u8,
    pub dash: f32,
    pub gap: f32,
    /// 0 flat, 1 round, 2 square
    pub cap: u8,
    pub join: u8,
}
impl Default for Stroke { fn default() -> Stroke { Stroke { paint: Paint::solid([20, 20, 24, 255]), width: 1., place: 0, dash: 0., gap: 0., cap: 0, join: 0 } } }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glass {
    /// How far what is behind bends at the edge, from -1 to 1
    pub bend: f32,
    /// How far the round edge reaches in, in points
    pub depth: f32,
    /// How milky it is, as a blur in points
    pub frost: f32,
    /// How far the light falls apart into colors at the edge
    pub split: f32,
    /// How bright the lit edge is, and from where, in degrees
    pub light: f32,
    pub angle: f32,
    /// 0 is set by hand with all of the above. The others are as measured on a Mac with macOS 27, and only `bend` and
    /// `light` count, where 1 is as it is there. Files from before there were any have none, so they look as they did.
    pub kind: u8,
}
impl Default for Glass { fn default() -> Glass { Glass { bend: 0.6, depth: 22., frost: 3., split: 0.25, light: 0.7, angle: -45., kind: 0 } } }
impl Glass {
    pub const KINDS: [&'static str; 7] = ["Custom", "Regular", "Regular, dark", "Clear", "Control Center", "Dock", "Dock, dark"];
    pub fn real(kind: u8) -> Glass { Glass { bend: 1., light: 1., kind: kind.min(6), ..Default::default() } }
    /// The same piece made of something else.
    pub fn turned(self, kind: u8) -> Glass { if kind == self.kind { self } else if kind == 0 { Glass::default() } else if self.kind == 0 { Glass::real(kind) } else { Glass { kind: kind.min(6), ..self } } }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Drop { x: f32, y: f32, blur: f32, spread: f32, col: Rgba },
    Inner { x: f32, y: f32, blur: f32, col: Rgba },
    Blur(f32),
    Behind(f32),
    Glass(Glass),
    /// Light, contrast, how colorful, and warmth, each from -1 to 1, and a turn of the colors in degrees
    Adjust { light: f32, contrast: f32, color: f32, warm: f32, hue: f32 },
    Grain(f32),
}
impl Effect {
    pub const ALL: [&'static str; 7] = ["Liquid Glass", "Drop shadow", "Inner shadow", "Layer blur", "Background blur", "Adjust colors", "Grain"];
    pub fn make(i: usize) -> Effect {
        match i {
            0 => Effect::Glass(Glass::real(1)),
            1 => Effect::Drop { x: 0., y: 4., blur: 12., spread: 0., col: [0, 0, 0, 64] },
            2 => Effect::Inner { x: 0., y: 2., blur: 6., col: [0, 0, 0, 64] },
            3 => Effect::Blur(8.),
            4 => Effect::Behind(16.),
            5 => Effect::Adjust { light: 0., contrast: 0., color: 0., warm: 0., hue: 0. },
            _ => Effect::Grain(0.15),
        }
    }
    pub fn kind(&self) -> usize {
        match self { Effect::Glass(_) => 0, Effect::Drop { .. } => 1, Effect::Inner { .. } => 2, Effect::Blur(_) => 3, Effect::Behind(_) => 4, Effect::Adjust { .. } => 5, Effect::Grain(_) => 6 }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fx { pub on: bool, pub e: Effect }
/// One point of a drawn line, with the ends of its two handles as seen from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pt { pub p: P, pub a: P, pub b: P }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sub { pub pts: Vec<Pt>, pub closed: bool }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words {
    pub text: String,
    pub size: f32,
    pub weight: u16,
    /// 0 left, 1 middle, 2 right
    pub align: u8,
    /// How far apart lines are, as a part of the size
    pub line: f32,
    /// Grows with what is typed, rather than breaking lines
    pub auto: bool,
    /// Follows the first line of points of this shape
    pub along: Option<u64>,
}
impl Default for Words { fn default() -> Words { Words { text: String::new(), size: 24., weight: 400, align: 0, line: 1.25, auto: true, along: None } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Frame,
    Group,
    Section,
    /// A part to export, never drawn itself
    Slice,
    Rect,
    Oval,
    Poly(u32),
    Star(u32, f32),
    /// From one corner to the other; true with an arrow at the end
    Line(bool),
    Path(Vec<Sub>),
    Text(Words),
    /// 0 together, 1 without the upper ones, 2 only where all are, 3 only where an odd number is
    Bool(u8),
    /// A sticky note
    Note(Words),
    /// Somebody's remark, a pin rather than a part of the design
    Remark(String),
}
/// Lines the things in a frame up by itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow { pub down: bool, pub gap: f32, pub pad: f32, /// 0 start, 1 middle, 2 end
    pub align: u8 }
impl Default for Flow { fn default() -> Flow { Flow { down: true, gap: 12., pad: 16., align: 0 } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
    /// Seen from the corner of what it is in
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
    pub see: f32,
    pub blend: u8,
    pub hidden: bool,
    pub locked: bool,
    /// Its kids end where it ends
    pub clip: bool,
    pub round: [f32; 4],
    pub fills: Vec<Paint>,
    pub strokes: Vec<Stroke>,
    pub fx: Vec<Fx>,
    pub flow: Option<Flow>,
    pub kids: Vec<Node>,
    /// Where a click leads while the design is played: another frame
    pub link: Option<u64>,
    pub shut: bool,
    /// An instance of this component
    pub of: Option<u64>,
    pub part: bool,
}
impl Default for Node {
    fn default() -> Node { Node { id: 0, name: String::new(), kind: Kind::Rect, x: 0., y: 0., w: 100., h: 100., turn: 0., see: 1., blend: 0, hidden: false, locked: false, clip: false, round: [0.; 4], fills: vec![], strokes: vec![], fx: vec![], flow: None, kids: vec![], link: None, shut: true, of: None, part: false } }
}
pub const BLENDS: [(&str, &str); 16] = [("Normal", "normal"), ("Darken", "darken"), ("Multiply", "multiply"), ("Color burn", "color-burn"), ("Lighten", "lighten"), ("Screen", "screen"), ("Color dodge", "color-dodge"), ("Overlay", "overlay"), ("Soft light", "soft-light"), ("Hard light", "hard-light"), ("Difference", "difference"), ("Exclusion", "exclusion"), ("Hue", "hue"), ("Saturation", "saturation"), ("Color", "color"), ("Luminosity", "luminosity")];
pub fn blend(i: u8) -> BlendMode {
    use BlendMode::*;
    [SourceOver, Darken, Multiply, ColorBurn, Lighten, Screen, ColorDodge, Overlay, SoftLight, HardLight, Difference, Exclusion, Hue, Saturation, Color, Luminosity][(i as usize).min(15)]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page { pub id: u64, pub name: String, pub back: Rgba, pub show: bool, pub nodes: Vec<Node> }
impl Default for Page { fn default() -> Page { Page { id: 0, name: "Page 1".into(), back: [100, 100, 100, 255], show: true, nodes: vec![] } } }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Doc {
    pub pages: Vec<Page>,
    pub styles: Vec<(String, Paint)>,
    pub next: u64,
    /// The code of those who work on it together
    pub room: Option<String>,
    #[serde(skip)]
    pub pics: BTreeMap<String, Arc<Pixmap>>,
}
impl Node {
    pub fn drawn(&self) -> bool { !matches!(self.kind, Kind::Slice | Kind::Remark(_)) && !self.hidden }
    /// Whether it holds others
    pub fn holds(&self) -> bool { matches!(self.kind, Kind::Frame | Kind::Group | Kind::Section | Kind::Bool(_)) }
    /// From its own corner to where it lies in what it is in
    pub fn way(&self) -> Transform {
        let t = Transform::from_translate(self.x, self.y);
        if self.turn == 0. { return t }
        let (cx, cy) = (self.w / 2., self.h / 2.);
        t.pre_concat(Transform::from_translate(cx, cy)).pre_concat(Transform::from_rotate(self.turn)).pre_concat(Transform::from_translate(-cx, -cy))
    }
    pub fn words(&self) -> Option<&Words> { match &self.kind { Kind::Text(w) | Kind::Note(w) => Some(w), _ => None } }
    pub fn words_mut(&mut self) -> Option<&mut Words> { match &mut self.kind { Kind::Text(w) | Kind::Note(w) => Some(w), _ => None } }
    /// Its outline, from its own corner.
    pub fn outline(&self) -> Option<tiny_skia::Path> {
        let (w, h) = (self.w.max(0.01), self.h.max(0.01));
        let mut b = PathBuilder::new();
        match &self.kind {
            Kind::Oval => b.push_oval(tiny_skia::Rect::from_xywh(0., 0., w, h)?),
            Kind::Poly(n) => ring(&mut b, w, h, (*n).clamp(3, 60), None),
            Kind::Star(n, k) => ring(&mut b, w, h, (*n).clamp(3, 60), Some(*k)),
            Kind::Line(arrow) => {
                b.move_to(0., 0.);
                b.line_to(self.w, self.h);
                if *arrow {
                    let l = self.w.hypot(self.h).max(0.01);
                    let s = self.strokes.first().map_or(1., |s| s.width);
                    let (dx, dy, a) = (self.w / l, self.h / l, (s * 3.2 + 6.).min(l));
                    b.move_to(self.w - a * (dx * 0.8 - dy * 0.6), self.h - a * (dy * 0.8 + dx * 0.6));
                    b.line_to(self.w, self.h);
                    b.line_to(self.w - a * (dx * 0.8 + dy * 0.6), self.h - a * (dy * 0.8 - dx * 0.6))
                }
            }
            Kind::Path(l) => for s in l {
                let Some(f) = s.pts.first() else { continue };
                b.move_to(f.p.0, f.p.1);
                let n = s.pts.len();
                for i in 1..n + s.closed as usize {
                    let (a, z) = (s.pts[i - 1], s.pts[i % n]);
                    if a.b == (0., 0.) && z.a == (0., 0.) { b.line_to(z.p.0, z.p.1) } else { b.cubic_to(a.p.0 + a.b.0, a.p.1 + a.b.1, z.p.0 + z.a.0, z.p.1 + z.a.1, z.p.0, z.p.1) }
                }
                if s.closed { b.close() }
            },
            Kind::Text(_) => return None,
            _ => soft(&mut b, w, h, self.round),
        }
        b.finish()
    }
    fn fresh_ids(&mut self, next: &mut u64) {
        *next += 1;
        self.id = *next;
        for k in &mut self.kids { k.fresh_ids(next) }
    }
}
/// A box with round corners that begin gently, as on everything else here.
fn soft(b: &mut PathBuilder, w: f32, h: f32, k: [f32; 4]) {
    let m = w.min(h) / 2.;
    let k = k.map(|v| v.clamp(0., m));
    if k == [0.; 4] { if let Some(q) = tiny_skia::Rect::from_xywh(0., 0., w, h) { b.push_rect(q) } return }
    // up to a fifth longer than a quarter of a circle, where there is room for it
    let l = k.map(|v| (v * 1.22).min(m));
    let c = |v: f32, l: f32| v * 0.36 + (l - v) * 0.2;
    b.move_to(l[0], 0.);
    b.line_to(w - l[1], 0.);
    b.cubic_to(w - c(k[1], l[1]), 0., w, c(k[1], l[1]), w, l[1]);
    b.line_to(w, h - l[2]);
    b.cubic_to(w, h - c(k[2], l[2]), w - c(k[2], l[2]), h, w - l[2], h);
    b.line_to(l[3], h);
    b.cubic_to(c(k[3], l[3]), h, 0., h - c(k[3], l[3]), 0., h - l[3]);
    b.line_to(0., l[0]);
    b.cubic_to(0., c(k[0], l[0]), c(k[0], l[0]), 0., l[0], 0.);
    b.close()
}
fn ring(b: &mut PathBuilder, w: f32, h: f32, n: u32, star: Option<f32>) {
    let m = if star.is_some() { n * 2 } else { n };
    for i in 0..m {
        let a = i as f32 / m as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let k = if i % 2 == 1 { star.unwrap_or(1.).clamp(0.02, 1.) } else { 1. };
        let (x, y) = (w / 2. * (1. + a.cos() * k), h / 2. * (1. + a.sin() * k));
        if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
    }
    b.close()
}
// ---------------------------------------------------------------- the tree

pub fn find(l: &[Node], id: u64) -> Option<&Node> { l.iter().find_map(|n| if n.id == id { Some(n) } else { find(&n.kids, id) }) }
pub fn find_mut(l: &mut [Node], id: u64) -> Option<&mut Node> {
    for n in l { if n.id == id { return Some(n) } if let Some(k) = find_mut(&mut n.kids, id) { return Some(k) } }
    None
}
/// Takes one out of the tree.
pub fn take(l: &mut Vec<Node>, id: u64) -> Option<Node> {
    if let Some(i) = l.iter().position(|n| n.id == id) { return Some(l.remove(i)) }
    l.iter_mut().find_map(|n| take(&mut n.kids, id))
}
/// What it is in, if it isn't on the page itself, and which place it has there.
pub fn above(l: &[Node], id: u64) -> Option<(Option<u64>, usize)> {
    if let Some(i) = l.iter().position(|n| n.id == id) { return Some((None, i)) }
    l.iter().find_map(|n| above(&n.kids, id).map(|(p, i)| (p.or(Some(n.id)), i)))
}
pub fn list_mut<'a>(l: &'a mut Vec<Node>, of: Option<u64>) -> Option<&'a mut Vec<Node>> {
    match of { None => Some(l), Some(id) => find_mut(l, id).map(|n| &mut n.kids) }
}
/// From something's own corner to the page.
pub fn way(l: &[Node], id: u64) -> Option<Transform> {
    l.iter().find_map(|n| if n.id == id { Some(n.way()) } else { way(&n.kids, id).map(|t| n.way().pre_concat(t)) })
}
fn to(t: &Transform, p: P) -> P { let mut q = Point::from_xy(p.0, p.1); t.map_point(&mut q); (q.x, q.y) }
/// Left, top, right, bottom of a box after a transform.
pub fn around(t: &Transform, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let l = [(0., 0.), (w, 0.), (w, h), (0., h)].map(|p| to(t, p));
    (l.iter().map(|p| p.0).fold(f32::MAX, f32::min), l.iter().map(|p| p.1).fold(f32::MAX, f32::min), l.iter().map(|p| p.0).fold(f32::MIN, f32::max), l.iter().map(|p| p.1).fold(f32::MIN, f32::max))
}
/// The uppermost thing at a point of the page. `deep` goes into groups and frames.
pub fn hit(l: &[Node], p: P, deep: bool, slack: f32) -> Option<u64> {
    for n in l.iter().rev() {
        if n.hidden || n.locked { continue }
        let Some(q) = n.way().invert().map(|t| to(&t, p)) else { continue };
        let inside = q.0 >= -slack && q.1 >= -slack && q.0 <= n.w + slack && q.1 <= n.h + slack;
        if n.holds() {
            let kid = if n.clip && !inside { None } else { hit(&n.kids, q, deep, slack) };
            // frames let what is in them be taken hold of; a group goes as one
            if let Some(k) = kid { return Some(if deep || matches!(n.kind, Kind::Frame | Kind::Section) { k } else { n.id }) }
            if inside && matches!(n.kind, Kind::Frame | Kind::Section) && !n.fills.is_empty() { return Some(n.id) }
            continue
        }
        let on = match &n.kind {
            Kind::Line(_) => {
                let l = (n.w * n.w + n.h * n.h).max(0.01);
                let k = ((q.0 * n.w + q.1 * n.h) / l).clamp(0., 1.);
                (q.0 - k * n.w).hypot(q.1 - k * n.h) <= slack + n.strokes.first().map_or(1., |s| s.width) / 2. + 2.
            }
            Kind::Oval => { let (x, y) = ((q.0 / n.w.max(0.1) - 0.5) * 2., (q.1 / n.h.max(0.1) - 0.5) * 2.); x * x + y * y <= 1. + slack / n.w.max(1.) }
            _ => inside,
        };
        if on { return Some(n.id) }
    }
    None
}
/// Makes a group as large as what is in it, without moving anything.
pub fn refit(n: &mut Node) {
    if n.kids.is_empty() { return }
    let b = n.kids.iter().map(|k| around(&k.way(), k.w, k.h)).fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
    let o = to(&n.way(), (b.0, b.1));
    for k in &mut n.kids { k.x -= b.0; k.y -= b.1 }
    if n.turn == 0. { (n.x, n.y) = o } else { let c = to(&n.way(), ((b.0 + b.2) / 2., (b.1 + b.3) / 2.)); (n.x, n.y) = (c.0 - (b.2 - b.0) / 2., c.1 - (b.3 - b.1) / 2.) }
    (n.w, n.h) = (b.2 - b.0, b.3 - b.1)
}
/// Sizes groups and texts and lines up what lines itself up, from the inside out.
pub fn settle(l: &mut [Node]) {
    for n in l {
        settle(&mut n.kids);
        if matches!(n.kind, Kind::Group | Kind::Bool(_)) { refit(n) }
        if let Kind::Text(w) = &n.kind { if w.auto && w.along.is_none() { (n.w, n.h) = size_of(w, f32::MAX) } }
        if let Some(f) = n.flow {
            let mut at = f.pad;
            let wide = n.kids.iter().filter(|k| !k.hidden).map(|k| if f.down { k.w } else { k.h }).fold(0f32, f32::max);
            let room = (if f.down { n.w } else { n.h } - 2. * f.pad).max(wide);
            for k in n.kids.iter_mut().filter(|k| !k.hidden) {
                let (len, side) = if f.down { (k.h, k.w) } else { (k.w, k.h) };
                let off = f.pad + (room - side) * f.align as f32 / 2.;
                if f.down { (k.x, k.y) = (off, at) } else { (k.x, k.y) = (at, off) }
                at += len + f.gap
            }
            let end = (at - f.gap + f.pad).max(2. * f.pad);
            if f.down { (n.w, n.h) = (room + 2. * f.pad, end) } else { (n.w, n.h) = (end, room + 2. * f.pad) }
        }
    }
}
/// Resizes, and takes along what is inside.
pub fn stretch(n: &mut Node, w: f32, h: f32, all: bool) {
    let (kx, ky) = (w / n.w.abs().max(0.01), h / n.h.abs().max(0.01));
    if let Kind::Path(l) = &mut n.kind {
        for p in l.iter_mut().flat_map(|s| &mut s.pts) { for q in [&mut p.p, &mut p.a, &mut p.b] { q.0 *= kx; q.1 *= ky } }
    }
    if all {
        let k = (kx * ky).abs().sqrt();
        for v in &mut n.round { *v *= k }
        for s in &mut n.strokes { s.width *= k }
        if let Some(w) = n.words_mut() { w.size *= k }
    } else if let Some(t) = n.words_mut() { t.auto = false }
    if all || matches!(n.kind, Kind::Group | Kind::Bool(_)) {
        for c in &mut n.kids { let (w, h) = (c.w * kx, c.h * ky); c.x *= kx; c.y *= ky; stretch(c, w, h, all) }
    }
    (n.w, n.h) = (w, h)
}
fn face(w: &Words, k: f32) -> crate::gfx::F { crate::gfx::F(w.size * k, w.weight) }
fn broken(w: &Words, room: f32) -> Vec<String> {
    let f = face(w, 1.);
    w.text.split('\n').flat_map(|l| if l.is_empty() || room > 1e6 { vec![l.to_string()] } else { let v = crate::gfx::raw_wrap(l, f, room.max(1.), 400); if v.is_empty() { vec![String::new()] } else { v } }).collect()
}
/// How much room words take.
pub fn size_of(w: &Words, room: f32) -> (f32, f32) {
    let l = broken(w, room);
    (l.iter().map(|s| crate::gfx::raw_measure(s, face(w, 1.))).fold(1f32, f32::max).ceil(), (l.len() as f32 * w.size * w.line).ceil())
}

// ---------------------------------------------------------------- drawing

fn col(c: Rgba, k: f32) -> tiny_skia::Color { tiny_skia::Color::from_rgba8(c[0], c[1], c[2], (c[3] as f32 * k.clamp(0., 1.)) as u8) }
type Pics = BTreeMap<String, Arc<Pixmap>>;
fn ink<'a>(p: &Paint, w: f32, h: f32, pics: &'a Pics, t: Transform) -> Option<Ink<'a>> {
    if !p.on || p.see <= 0. { return None }
    let mut i = Ink { anti_alias: true, ..Default::default() };
    let stops = |s: &[(f32, Rgba)]| { let mut s = s.to_vec(); s.sort_by(|a, b| a.0.total_cmp(&b.0)); s.iter().map(|x| GradientStop::new(x.0.clamp(0., 1.), col(x.1, p.see))).collect::<Vec<_>>() };
    match &p.fill {
        Fill::Solid(c) => i.set_color(col(*c, p.see)),
        Fill::Linear(s, a) => {
            let a = a.to_radians();
            let (dx, dy) = (a.sin() * w / 2., -a.cos() * h / 2.);
            i.shader = LinearGradient::new(Point::from_xy(w / 2. - dx, h / 2. - dy), Point::from_xy(w / 2. + dx, h / 2. + dy), stops(s), SpreadMode::Pad, t)?
        }
        Fill::Radial(s) => i.shader = RadialGradient::new(Point::from_xy(0., 0.), Point::from_xy(0., 0.), 1., stops(s), SpreadMode::Pad, t.pre_concat(Transform::from_row(w.max(0.1) / 2., 0., 0., h.max(0.1) / 2., w / 2., h / 2.)))?,
        Fill::Image(id, fit) => {
            let m = pics.get(id)?;
            let (iw, ih) = (m.width() as f32, m.height() as f32);
            let k = match fit { 0 => (w / iw).max(h / ih), 1 => (w / iw).min(h / ih), _ => 1. };
            let q = if *fit == 2 { Transform::from_scale(w / iw, h / ih) } else if *fit == 3 { Transform::identity() } else { Transform::from_row(k, 0., 0., k, (w - iw * k) / 2., (h - ih * k) / 2.) };
            i.shader = Pattern::new((**m).as_ref(), if *fit == 3 { SpreadMode::Repeat } else { SpreadMode::Pad }, tiny_skia::FilterQuality::Bilinear, p.see, t.pre_concat(q))
        }
    }
    Some(i)
}
/// Left, top, width, height in pixels
type Box4 = (i32, i32, u32, u32);
struct Pen<'a> { pics: &'a Pics, page: &'a [Node], k: f32 }
fn reach(n: &Node) -> f32 {
    let s = n.strokes.iter().filter(|s| s.paint.on).map(|s| s.width).fold(0f32, f32::max) * 2.;
    let f = n.fx.iter().filter(|f| f.on).map(|f| match f.e { Effect::Drop { x, y, blur, spread, .. } => x.abs().max(y.abs()) + blur * 1.6 + spread.max(0.), Effect::Blur(r) => r * 2., Effect::Glass(g) if g.kind > 0 => 48., _ => 0. }).fold(0f32, f32::max);
    s + f + if matches!(n.kind, Kind::Line(_)) { 24. } else { 0. } + 2. + n.kids.iter().filter(|_| !n.clip).map(|k| { let b = around(&k.way(), k.w, k.h); reach(k) + (-b.0).max(-b.1).max(b.2 - n.w).max(b.3 - n.h).max(0.) }).fold(0f32, f32::max)
}
fn area(n: &Node, t: &Transform, k: f32, w: u32, h: u32) -> Option<Box4> {
    let b = around(t, n.w, n.h);
    let e = reach(n) * k;
    let (x, y) = (((b.0 - e).floor()).max(0.) as i32, ((b.1 - e).floor()).max(0.) as i32);
    let (r, d) = (((b.2 + e).ceil()).min(w as f32) as i32, ((b.3 + e).ceil()).min(h as f32) as i32);
    (r > x && d > y).then(|| (x, y, (r - x) as u32, (d - y) as u32))
}
fn shift(t: &Transform, b: &Box4) -> Transform { Transform::from_translate(-b.0 as f32, -b.1 as f32).pre_concat(*t) }
impl Pen<'_> {
    /// The whole shape in one color, to cut with or to throw a shadow. Groups count as all that is in them.
    fn stamp(&self, n: &Node, t: Transform, w: u32, h: u32) -> Option<Pixmap> {
        let mut p = Pixmap::new(w, h)?;
        let white = Paint::solid([255; 4]);
        match &n.kind {
            Kind::Bool(op) => {
                let mut l = n.kids.iter().filter(|k| k.drawn()).filter_map(|k| self.stamp(k, t.pre_concat(k.way()), w, h));
                p = l.next()?;
                for q in l {
                    for (a, b) in p.data_mut().iter_mut().zip(q.data()) {
                        let (x, y) = (*a as u32, *b as u32);
                        *a = match op { 0 => x + y - x * y / 255, 1 => x * (255 - y) / 255, 2 => x * y / 255, _ => x + y - 2 * x * y / 255 }.min(255) as u8
                    }
                }
            }
            Kind::Group => for k in n.kids.iter().filter(|k| k.drawn()) {
                if let Some(q) = self.stamp(k, t.pre_concat(k.way()), w, h) { p.draw_pixmap(0, 0, q.as_ref(), &PixmapPaint::default(), Transform::identity(), None) }
            },
            Kind::Text(words) => self.words(&mut p, words, n, t, [255; 4]),
            Kind::Line(_) => self.lines(n, t, &mut p, Some([255; 4])),
            _ => {
                let o = n.outline()?;
                let open = matches!(&n.kind, Kind::Path(l) if l.iter().all(|s| !s.closed));
                if !open { p.fill_path(&o, &ink(&white, n.w, n.h, self.pics, Transform::identity())?, FillRule::EvenOdd, t, None) }
                if open || n.fills.iter().all(|f| !f.on) { self.lines(n, t, &mut p, Some([255; 4])) }
            }
        }
        Some(p)
    }
    /// Writes words, turned with the shape they are in, or along a line.
    fn words(&self, p: &mut Pixmap, w: &Words, n: &Node, t: Transform, c: Rgba) {
        use crate::gfx::{raw_measure, r, Canvas, Col};
        let k = t.get_scale().0.max(0.001);
        let ink = Col(c[0], c[1], c[2], c[3]);
        if let Some(line) = w.along.and_then(|id| find(self.page, id).cloned()) {
            // one letter after the other, each turned as the line runs there
            let Some(o) = line.outline() else { return };
            let l = flat(&o);
            let base = self.k;
            let Some(world) = way(self.page, line.id) else { return };
            let Some(mine) = way(self.page, n.id).and_then(|m| m.invert()) else { return };
            let t = t.pre_concat(mine).pre_concat(world);
            let _ = base;
            let full: f32 = l.windows(2).map(|a| (a[1].0 - a[0].0).hypot(a[1].1 - a[0].1)).sum();
            let f = face(w, 1.);
            let mut at = match w.align { 1 => (full - raw_measure(&w.text, f)) / 2., 2 => full - raw_measure(&w.text, f), _ => 0. }.max(0.);
            for ch in w.text.chars() {
                let s = ch.to_string();
                let a = raw_measure(&s, f);
                let Some((x, y, d)) = along(&l, at + a / 2.) else { break };
                let z = ((a + w.size) * k).ceil().max(2.);
                let mut c = Canvas::new(z as u32, (w.size * 1.8 * k).ceil().max(2.) as u32, 1.);
                c.raw_text_at(w.size * k / 2., w.size * 1.3 * k, &s, face(w, k), ink);
                let q = t.pre_concat(Transform::from_translate(x, y)).pre_concat(Transform::from_rotate(d.to_degrees())).pre_concat(Transform::from_translate(-a / 2. - w.size / 2., -w.size * 1.3)).pre_concat(Transform::from_scale(1. / k, 1. / k));
                p.draw_pixmap(0, 0, c.px.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, q, None);
                at += a
            }
            return
        }
        let pad = if matches!(n.kind, Kind::Note(_)) { 14. } else { 0. };
        let l = broken(w, if w.auto && pad == 0. { f32::MAX } else { n.w - 2. * pad });
        let (cw, chh) = (((n.w + 8.) * k).ceil().clamp(2., 6000.), ((n.h.max(l.len() as f32 * w.size * w.line) + w.size) * k).ceil().clamp(2., 6000.));
        let f = face(w, k);
        let put = |c: &mut Canvas, ox: f32, oy: f32| for (i, s) in l.iter().enumerate() {
            let m = raw_measure(s, f);
            let x = match w.align { 1 => (n.w * k - m) / 2., 2 => (n.w - pad) * k - m, _ => pad * k };
            let y = (pad + (i as f32 + 0.5) * w.size * w.line + w.size * 0.36) * k;
            c.raw_text_at(ox + x, oy + y, s, f, ink)
        };
        if n.turn == 0. && t.kx == 0. && t.ky == 0. {
            // straight words are drawn where they are, so that their letters stay sharp
            let mut c = Canvas::new(1, 1, 1.);
            std::mem::swap(&mut c.px, p);
            put(&mut c, t.tx, t.ty);
            std::mem::swap(&mut c.px, p);
        } else {
            let mut c = Canvas::new(cw as u32, chh as u32, 1.);
            put(&mut c, 0., 0.);
            p.draw_pixmap(0, 0, c.px.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, t.pre_concat(Transform::from_scale(1. / k, 1. / k)), None)
        }
        let _ = r;
    }
    fn lines(&self, n: &Node, t: Transform, p: &mut Pixmap, one: Option<Rgba>) {
        let Some(o) = n.outline() else { return };
        let closed = !matches!(&n.kind, Kind::Line(_)) && !matches!(&n.kind, Kind::Path(l) if l.iter().any(|s| !s.closed));
        for s in n.strokes.iter().filter(|s| s.width > 0.) {
            let Some(mut i) = ink(&s.paint, n.w, n.h, self.pics, Transform::identity()) else { continue };
            if let Some(c) = one { i = ink(&Paint::solid(c), n.w, n.h, self.pics, Transform::identity()).unwrap() }
            let place = if closed { s.place } else { 1 };
            let st = tiny_skia::Stroke {
                width: if place == 1 { s.width } else { s.width * 2. },
                line_cap: [LineCap::Butt, LineCap::Round, LineCap::Square][s.cap.min(2) as usize],
                line_join: [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel][s.join.min(2) as usize],
                dash: (s.dash > 0.).then(|| StrokeDash::new(vec![s.dash, if s.gap > 0. { s.gap } else { s.dash }], 0.)).flatten(),
                ..Default::default()
            };
            if place == 1 { p.stroke_path(&o, &i, &st, t, None); continue }
            let Some(mut m) = Mask::new(p.width(), p.height()) else { continue };
            m.fill_path(&o, FillRule::EvenOdd, true, t);
            if place == 2 { m.invert() }
            p.stroke_path(&o, &i, &st, t, Some(&m))
        }
    }
    fn node(&self, n: &Node, t: Transform, to: &mut Pixmap) {
        if !n.drawn() || n.see <= 0. { return }
        let t = t.pre_concat(n.way());
        let Some(b) = area(n, &t, self.k, to.width(), to.height()) else { return };
        let q = shift(&t, &b);
        // ---- what happens to what is behind it
        for f in n.fx.iter().filter(|f| f.on) {
            let (g, soft) = match f.e { Effect::Glass(g) => (Some(g), 0.), Effect::Behind(r) => (None, r), _ => continue };
            let Some(s) = self.stamp(n, q, b.2, b.3) else { continue };
            let mut back = crop(to, &b);
            match g {
                Some(g) => glassify(&mut back, &s, &Glass { depth: g.depth * self.k, frost: g.frost * self.k, ..g }, self.k),
                None => blur(&mut back, soft * self.k),
            }
            lay(to, &back, &s, &b, n.see)
        }
        let calm = n.see >= 1. && n.blend == 0 && !n.fx.iter().any(|f| f.on && !matches!(f.e, Effect::Glass(_) | Effect::Behind(_)));
        if calm && !(n.clip && !n.kids.is_empty()) && !matches!(n.kind, Kind::Bool(_)) { return self.body(n, t, to) }
        let Some(mut l) = Pixmap::new(b.2, b.3) else { return };
        self.body(n, q, &mut l);
        for f in n.fx.iter().filter(|f| f.on) {
            match f.e {
                Effect::Inner { x, y, blur: r, col: c } => {
                    let Some(s) = self.stamp(n, q, b.2, b.3) else { continue };
                    // the shape's hole, moved and softened, only inside the shape
                    let mut d = Pixmap::new(b.2, b.3).unwrap();
                    d.fill(tiny_skia::Color::BLACK);
                    d.draw_pixmap((x * self.k) as i32, (y * self.k) as i32, s.as_ref(), &PixmapPaint { blend_mode: BlendMode::DestinationOut, ..Default::default() }, Transform::identity(), None);
                    blur(&mut d, r * self.k);
                    tint(&mut d, c);
                    d.draw_pixmap(0, 0, s.as_ref(), &PixmapPaint { blend_mode: BlendMode::DestinationIn, ..Default::default() }, Transform::identity(), None);
                    l.draw_pixmap(0, 0, d.as_ref(), &PixmapPaint::default(), Transform::identity(), None)
                }
                Effect::Adjust { light, contrast, color, warm, hue } => adjust(&mut l, light, contrast, color, warm, hue),
                Effect::Grain(a) => grain(&mut l, a, b.0, b.1),
                _ => {}
            }
        }
        for f in n.fx.iter().filter(|f| f.on) { if let Effect::Blur(r) = f.e { blur(&mut l, r * self.k) } }
        for f in n.fx.iter().filter(|f| f.on) {
            if let Effect::Drop { x, y, blur: r, spread, col: c } = f.e {
                let grow = if spread != 0. && n.w > 0. && n.h > 0. { Transform::from_row((n.w + 2. * spread) / n.w, 0., 0., (n.h + 2. * spread) / n.h, -spread, -spread) } else { Transform::identity() };
                let Some(mut s) = self.stamp(n, q.pre_concat(Transform::from_translate(x, y)).pre_concat(grow), b.2, b.3) else { continue };
                blur(&mut s, r * self.k);
                tint(&mut s, c);
                // nothing of it shows through the shape itself
                if let Some(hole) = self.stamp(n, q, b.2, b.3) { s.draw_pixmap(0, 0, hole.as_ref(), &PixmapPaint { blend_mode: BlendMode::DestinationOut, ..Default::default() }, Transform::identity(), None) }
                to.draw_pixmap(b.0, b.1, s.as_ref(), &PixmapPaint { opacity: n.see, ..Default::default() }, Transform::identity(), None)
            }
        }
        to.draw_pixmap(b.0, b.1, l.as_ref(), &PixmapPaint { opacity: n.see.min(1.), blend_mode: blend(n.blend), ..Default::default() }, Transform::identity(), None)
    }
    fn body(&self, n: &Node, t: Transform, to: &mut Pixmap) {
        match &n.kind {
            Kind::Text(w) => {
                let solid = n.fills.iter().filter(|f| f.on).all(|f| matches!(f.fill, Fill::Solid(_)));
                for f in n.fills.iter().filter(|f| f.on) {
                    if let (true, Fill::Solid(c)) = (solid, &f.fill) { self.words(to, w, n, t, [c[0], c[1], c[2], (c[3] as f32 * f.see) as u8]); continue }
                    let Some(mut s) = self.stamp(n, t, to.width(), to.height()) else { continue };
                    let Some(mut i) = ink(f, n.w, n.h, self.pics, t) else { continue };
                    i.blend_mode = BlendMode::SourceIn;
                    let all = tiny_skia::Rect::from_xywh(0., 0., to.width() as f32, to.height() as f32).unwrap();
                    s.fill_rect(all, &i, Transform::identity(), None);
                    to.draw_pixmap(0, 0, s.as_ref(), &PixmapPaint::default(), Transform::identity(), None)
                }
            }
            Kind::Bool(_) => {
                let Some(s) = self.stamp(n, t, to.width(), to.height()) else { return };
                let own = if n.fills.is_empty() { n.kids.first().map_or(&n.fills, |k| &k.fills) } else { &n.fills };
                for f in own.iter().filter(|f| f.on) {
                    let Some(mut i) = ink(f, n.w, n.h, self.pics, t) else { continue };
                    let mut s = s.clone();
                    i.blend_mode = BlendMode::SourceIn;
                    s.fill_rect(tiny_skia::Rect::from_xywh(0., 0., to.width() as f32, to.height() as f32).unwrap(), &i, Transform::identity(), None);
                    to.draw_pixmap(0, 0, s.as_ref(), &PixmapPaint::default(), Transform::identity(), None)
                }
            }
            _ => {
                if let Some(o) = n.outline().filter(|_| !matches!(n.kind, Kind::Group | Kind::Line(_))) {
                    for f in &n.fills { if let Some(i) = ink(f, n.w, n.h, self.pics, Transform::identity()) { to.fill_path(&o, &i, FillRule::EvenOdd, t, None) } }
                }
                if let Kind::Note(w) = &n.kind { self.words(to, w, n, t, [40, 34, 10, 255]) }
                if n.clip && !n.kids.is_empty() {
                    if let (Some(mut l), Some(o), Some(mut m)) = (Pixmap::new(to.width(), to.height()), n.outline(), Mask::new(to.width(), to.height())) {
                        // glass in a frame has to see what is behind the frame too
                        let clear = !deep_glass(&n.kids);
                        if !clear { l = to.clone() }
                        for k in &n.kids { self.node(k, t, &mut l) }
                        m.fill_path(&o, FillRule::EvenOdd, true, t);
                        to.draw_pixmap(0, 0, l.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(&m))
                    }
                } else { for k in &n.kids { self.node(k, t, to) } }
                self.lines(n, t, to, None)
            }
        }
    }
}
fn deep_glass(l: &[Node]) -> bool { l.iter().any(|n| n.fx.iter().any(|f| f.on && matches!(f.e, Effect::Glass(_) | Effect::Behind(_))) || deep_glass(&n.kids)) }
fn crop(p: &Pixmap, b: &Box4) -> Pixmap {
    let mut o = Pixmap::new(b.2, b.3).unwrap();
    let (w, n) = (p.width() as usize * 4, b.2 as usize * 4);
    for y in 0..b.3 as usize { let a = (y + b.1 as usize) * w + b.0 as usize * 4; o.data_mut()[y * n..(y + 1) * n].copy_from_slice(&p.data()[a..a + n]) }
    o
}
/// Puts `new` over `to` where `shape` is.
fn lay(to: &mut Pixmap, new: &Pixmap, shape: &Pixmap, b: &Box4, see: f32) {
    let w = to.width() as usize;
    let (n, s) = (new.data(), shape.data());
    let d = to.data_mut();
    for y in 0..b.3 as usize { for x in 0..b.2 as usize {
        let i = (y * b.2 as usize + x) * 4;
        let a = s[i + 3] as f32 / 255. * see;
        if a <= 0. { continue }
        let o = ((y + b.1 as usize) * w + x + b.0 as usize) * 4;
        for c in 0..4 { d[o + c] = (d[o + c] as f32 * (1. - a) + n[i + c] as f32 * a + 0.5) as u8 }
    } }
}
fn tint(p: &mut Pixmap, c: Rgba) {
    for q in p.data_mut().chunks_exact_mut(4) { let a = q[3] as u32 * c[3] as u32 / 255; for i in 0..3 { q[i] = (c[i] as u32 * a / 255) as u8 } q[3] = a as u8 }
}
fn rows(d: &mut [u8], stride: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let n = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    let h = d.len() / stride.max(1);
    if h * stride < 200_000 { for (y, r) in d.chunks_exact_mut(stride).enumerate() { f(y, r) } return }
    let part = h.div_ceil(n).max(1);
    std::thread::scope(|s| for (i, c) in d.chunks_mut(part * stride).enumerate() { let f = &f; s.spawn(move || for (y, r) in c.chunks_exact_mut(stride).enumerate() { f(i * part + y, r) }); })
}
/// A soft blur: three plain ones after another.
pub fn blur(p: &mut Pixmap, r: f32) {
    let k = (r * 0.58).round() as i32;
    if k < 1 { return }
    let (w, h) = (p.width() as usize, p.height() as usize);
    let line = |src: &[u8], out: &mut [u8], n: usize| {
        let mut s = [0i32; 4];
        let at = |i: i32| i.clamp(0, n as i32 - 1) as usize * 4;
        for i in -k..=k { for c in 0..4 { s[c] += src[at(i) + c] as i32 } }
        let d = 2 * k + 1;
        for i in 0..n as i32 {
            for c in 0..4 { out[i as usize * 4 + c] = ((s[c] + d / 2) / d) as u8; s[c] += src[at(i + k + 1) + c] as i32 - src[at(i - k) + c] as i32 }
        }
    };
    let turn = |a: &[u8], w: usize, h: usize| { let mut o = vec![0u8; a.len()]; rows(&mut o, h * 4, |x, r| for y in 0..h { r[y * 4..y * 4 + 4].copy_from_slice(&a[(y * w + x) * 4..(y * w + x) * 4 + 4]) }); o };
    let three = |d: &mut [u8], n: usize| rows(d, n * 4, |_, r| { let mut a = r.to_vec(); let mut b = vec![0; r.len()]; for _ in 0..3 { line(&a, &mut b, n); std::mem::swap(&mut a, &mut b) } r.copy_from_slice(&a) });
    three(p.data_mut(), w);
    let mut t = turn(p.data(), w, h);
    three(&mut t, h);
    p.data_mut().copy_from_slice(&turn(&t, h, w))
}
/// How far each pixel inside a shape is from its edge.
fn depth(s: &Pixmap) -> Vec<f32> {
    let (w, h) = (s.width() as usize, s.height() as usize);
    const FAR: f32 = 1e12;
    let one = |f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]| {
        let n = f.len();
        let mut k = 0;
        (v[0], z[0], z[1]) = (0, -FAR, FAR);
        for q in 1..n {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * q - 2 * p) as f32;
                if s <= z[k] && k > 0 { k -= 1; continue }
                k += 1;
                (v[k], z[k], z[k + 1]) = (q, s, FAR);
                break
            }
        }
        let mut k = 0;
        for (q, d) in d.iter_mut().enumerate() { while z[k + 1] < q as f32 { k += 1 } let p = v[k]; *d = (q as f32 - p as f32).powi(2) + f[p] }
    };
    // a border of nothing around it, so that a shape cut off by the picture ends there
    let (pw, ph) = (w + 2, h + 2);
    let mut g = vec![0f32; pw * ph];
    for y in 0..h { for x in 0..w { let a = s.data()[(y * w + x) * 4 + 3] as f32 / 255.; g[(y + 1) * pw + x + 1] = if a >= 0.5 { FAR } else { 0. } } }
    let m = pw.max(ph) + 2;
    let (mut v, mut z) = (vec![0usize; m], vec![0f32; m]);
    for x in 0..pw {
        let f: Vec<f32> = (0..ph).map(|y| g[y * pw + x]).collect();
        let mut d = vec![0f32; ph];
        one(&f, &mut d, &mut v, &mut z);
        for y in 0..ph { g[y * pw + x] = d[y].min(FAR) }
    }
    for y in 0..ph { let f = g[y * pw..(y + 1) * pw].to_vec(); one(&f, &mut g[y * pw..(y + 1) * pw], &mut v, &mut z) }
    let mut o = vec![0f32; w * h];
    // half covered pixels tell where the edge runs between two of them. Letters have seams inside of them where their parts
    // overlap, which are no edges: there is nothing empty beside them
    for y in 0..h { for x in 0..w { let a = s.data()[(y * w + x) * 4 + 3] as f32 / 255.; let g = g[(y + 1) * pw + x + 1]; o[y * w + x] = if a <= 0. { 0. } else if a < 1. && g <= 2. { a } else { g.sqrt() } } }
    o
}
/// Turns what is behind a shape into what one sees through a drop of glass in that shape.
pub fn glassify(back: &mut Pixmap, shape: &Pixmap, g: &Glass, k: f32) {
    if g.kind > 0 { return as_measured(back, shape, g, k) }
    let (w, h) = (back.width() as usize, back.height() as usize);
    let d = depth(shape);
    // the slope of the edge, softened so that corners don't crease
    let mut sm = d.clone();
    let deep = g.depth.max(1.);
    let rad = (deep * 0.18).clamp(1., 9.) as i32;
    for pass in 0..2 {
        let src = sm.clone();
        let (n, m, sx, sy) = if pass == 0 { (h, w, 1, w) } else { (w, h, w, 1) };
        for a in 0..n {
            let at = |i: i32| src[a * sy + i.clamp(0, m as i32 - 1) as usize * sx];
            let mut s: f32 = (-rad..=rad).map(at).sum();
            for i in 0..m as i32 { sm[a * sy + i as usize * sx] = s / (2 * rad + 1) as f32; s += at(i + rad + 1) - at(i - rad) }
        }
    }
    let clear = back.clone();
    let mut milk = back.clone();
    blur(&mut milk, g.frost);
    let _ = clear;
    let src = milk.data();
    let look = |x: f32, y: f32, c: usize| -> f32 {
        let (x, y) = (x.clamp(0., w as f32 - 1.001), y.clamp(0., h as f32 - 1.001));
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| src[(y.min(h - 1) * w + x.min(w - 1)) * 4 + c] as f32;
        (p(x0, y0) * (1. - fx) + p(x0 + 1, y0) * fx) * (1. - fy) + (p(x0, y0 + 1) * (1. - fx) + p(x0 + 1, y0 + 1) * fx) * fy
    };
    let a = g.angle.to_radians();
    let sun = (a.sin(), -a.cos());
    let (sm, d) = (&sm, &d);
    rows(back.data_mut(), w * 4, |y, r| for x in 0..w {
        let i = y * w + x;
        if d[i] <= 0. { continue }
        let at = |x: usize, y: usize| sm[y.min(h - 1) * w + x.min(w - 1)];
        let (gx, gy) = (at(x + 1, y) - at(x.saturating_sub(1), y), at(x, y + 1) - at(x, y.saturating_sub(1)));
        let l = gx.hypot(gy).max(1e-4);
        let (nx, ny) = if l > 0.02 { (gx / l, gy / l) } else { (0., 0.) };
        // round like a quarter of a circle: steep at the edge, flat further in
        let t = (d[i] / deep).min(1.);
        let c = 1. - t;
        let slope = (c / (1. - c * c * 0.96).max(0.04).sqrt()).min(3.) * (l * 0.5).min(1.);
        let push = slope * g.bend * deep * 0.55;
        let q = &mut r[x * 4..x * 4 + 4];
        for (n, v) in q.iter_mut().enumerate().take(4) {
            let m = push * (1. + g.split * 0.35 * match n { 0 => 1., 2 => -1., _ => 0. });
            *v = (look(x as f32 + nx * m, y as f32 + ny * m, n) + 0.5) as u8
        }
        if g.light > 0. {
            // a thin bright line where the light hits, a weaker one across from it, and a soft shine behind them
            let dot = -(nx * sun.0 + ny * sun.1);
            let edge = (1. - ((d[i] - 0.6 * k).abs() / (1.1 * k)).min(1.)).max(0.);
            let glow = (1. - d[i] / (deep * 0.6)).max(0.).powi(2) * 0.22;
            let s = (dot.max(0.).powf(1.6) + (-dot).max(0.).powf(2.2) * 0.62 + 0.10) * (edge + glow) * g.light;
            let s = s.min(1.);
            for v in q.iter_mut().take(3) { *v = (*v as f32 + (q_max(255., *v as f32)) * s) as u8 }
            q[3] = (q[3] as f32 + (255. - q[3] as f32) * s) as u8
        }
    })
}
/// The same with one of the materials measured on a Mac: two layers, a curve for how bright and how colorful, light on
/// edges that look up or down, and a bend that depends on how large the piece is.
fn as_measured(back: &mut Pixmap, shape: &Pixmap, g: &Glass, k: f32) {
    let (w, h) = (back.width() as usize, back.height() as usize);
    let d = depth(shape);
    let most = d.iter().cloned().fold(0f32, f32::max);
    if most <= 0. { return }
    let (mat, deep, wide) = crate::gfx::Measured::of(g.kind, most * 2. / k);
    let (deep, wide) = (deep * k * g.bend, (wide * k).max(1.));
    let (sharp, soft, bends) = mat.layers();
    // which way each bit of the edge looks, without creases in the corners
    let mut sm = d.clone();
    let rad = (wide * 0.16).clamp(1., 6.) as i32;
    for pass in 0..2 {
        let src = sm.clone();
        let (n, m, sx, sy) = if pass == 0 { (h, w, 1, w) } else { (w, h, w, 1) };
        for a in 0..n {
            let at = |i: i32| src[a * sy + i.clamp(0, m as i32 - 1) as usize * sx];
            let mut s: f32 = (-rad..=rad).map(at).sum();
            for i in 0..m as i32 { sm[a * sy + i as usize * sx] = s / (2 * rad + 1) as f32; s += at(i + rad + 1) - at(i - rad) }
        }
    }
    // `blur` counts in the width of a box, the measured numbers in the spread of a lens
    let misty = |p: &Pixmap, pt: f32| { let mut p = p.clone(); blur(&mut p, ((pt * k - 0.5) / 0.58).max(0.)); p };
    let (near, far) = (misty(back, soft), (!bends).then(|| misty(back, 16.5)));
    let first = if bends { back.clone() } else { near.clone() };
    let look = |p: &Pixmap, x: f32, y: f32| -> [f32; 4] {
        let src = p.data();
        let (x, y) = (x.clamp(0., w as f32 - 1.001), y.clamp(0., h as f32 - 1.001));
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize, c: usize| src[(y.min(h - 1) * w + x.min(w - 1)) * 4 + c] as f32;
        std::array::from_fn(|c| (p(x0, y0, c) * (1. - fx) + p(x0 + 1, y0, c) * fx) * (1. - fy) + (p(x0, y0 + 1, c) * (1. - fx) + p(x0 + 1, y0 + 1, c) * fx) * fy)
    };
    let (sm, d) = (&sm, &d);
    rows(back.data_mut(), w * 4, |y, r| for x in 0..w {
        let i = y * w + x;
        if d[i] <= 0. { continue }
        let at = |x: usize, y: usize| sm[y.min(h - 1) * w + x.min(w - 1)];
        let (gx, gy) = (at(x + 1, y) - at(x.saturating_sub(1), y), at(x, y + 1) - at(x, y.saturating_sub(1)));
        let l = gx.hypot(gy);
        let (nx, ny) = if l > 0.02 { (gx / l, gy / l) } else { (0., 0.) };
        let u = (1. - d[i] / wide).clamp(0., 1.);
        let q = deep * (1. - (1. - u * u).max(0.).sqrt());
        let (bx, by) = (x as f32 + nx * q, y as f32 + ny * q);
        let (a, z) = (look(&first, bx, by), match &far { Some(f) => look(f, x as f32, y as f32), None => look(&near, bx, by) });
        let c: [f32; 4] = std::array::from_fn(|n| z[n] + (a[n] - z[n]) * sharp);
        // over nothing at all the glass is a faint veil, so a picture without a background keeps its holes
        let see = (c[3] / 255.).max(0.35);
        let v = mat.seen([c[0], c[1], c[2]].map(|v| v * 255. / c[3].max(1.)), d[i] / k, if u > 0. { ny.abs() } else { 0. }, g.light);
        let o = &mut r[x * 4..x * 4 + 4];
        for n in 0..3 { o[n] = (v[n] * see + 0.5) as u8 }
        o[3] = (see * 255. + 0.5) as u8
    })
}
fn q_max(a: f32, v: f32) -> f32 { (a - v).max(0.) }
fn adjust(p: &mut Pixmap, light: f32, contrast: f32, color: f32, warm: f32, hue: f32) {
    let (s, c) = hue.to_radians().sin_cos();
    let k = 1. + contrast * if contrast > 0. { 1.4 } else { 0.9 };
    let n = p.width() as usize * 4;
    rows(p.data_mut(), n, |_, r| for q in r.chunks_exact_mut(4) {
        let a = q[3] as f32;
        if a == 0. { continue }
        let mut v = [q[0] as f32 / a, q[1] as f32 / a, q[2] as f32 / a];
        if hue != 0. {
            let (r, g, b) = (v[0], v[1], v[2]);
            v = [r * (0.213 + c * 0.787 - s * 0.213) + g * (0.715 - c * 0.715 - s * 0.715) + b * (0.072 - c * 0.072 + s * 0.928), r * (0.213 - c * 0.213 + s * 0.143) + g * (0.715 + c * 0.285 + s * 0.140) + b * (0.072 - c * 0.072 - s * 0.283), r * (0.213 - c * 0.213 - s * 0.787) + g * (0.715 - c * 0.715 + s * 0.715) + b * (0.072 + c * 0.928 + s * 0.072)]
        }
        let y = v[0] * 0.213 + v[1] * 0.715 + v[2] * 0.072;
        for (i, x) in v.iter_mut().enumerate() {
            *x = y + (*x - y) * (1. + color);
            *x = (*x - 0.5) * k + 0.5 + light * 0.5 + warm * [0.12, 0.02, -0.12][i];
            q[i] = (x.clamp(0., 1.) * a + 0.5) as u8
        }
    })
}
fn grain(p: &mut Pixmap, k: f32, ox: i32, oy: i32) {
    let w = p.width() as usize;
    for (i, q) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as i32 + ox, (i / w) as i32 + oy);
        let mut h = (x.wrapping_mul(374761393)).wrapping_add(y.wrapping_mul(668265263)) as u32;
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        let v = ((h >> 16 & 255) as f32 - 127.) * k;
        let a = q[3];
        for c in q.iter_mut().take(3) { *c = (*c as f32 + v * a as f32 / 255.).clamp(0., a as f32) as u8 }
    }
}
/// A curve as many short straight pieces.
pub fn flat(p: &tiny_skia::Path) -> Vec<P> {
    use tiny_skia::PathSegment as S;
    let mut v: Vec<P> = vec![];
    let mut at = (0., 0.);
    for s in p.segments() {
        match s {
            S::MoveTo(p) => { if !v.is_empty() { break } at = (p.x, p.y); v.push(at) }
            S::LineTo(p) => { at = (p.x, p.y); v.push(at) }
            S::QuadTo(a, b) => { for i in 1..=16 { let t = i as f32 / 16.; let u = 1. - t; v.push((u * u * at.0 + 2. * u * t * a.x + t * t * b.x, u * u * at.1 + 2. * u * t * a.y + t * t * b.y)) } at = (b.x, b.y) }
            S::CubicTo(a, b, c) => { for i in 1..=24 { let t = i as f32 / 24.; let u = 1. - t; let f = |p: f32, q: f32, r: f32, s: f32| u * u * u * p + 3. * u * u * t * q + 3. * u * t * t * r + t * t * t * s; v.push((f(at.0, a.x, b.x, c.x), f(at.1, a.y, b.y, c.y))) } at = (c.x, c.y) }
            S::Close => if let Some(f) = v.first().copied() { v.push(f); at = f },
        }
    }
    v
}
fn along(l: &[P], mut at: f32) -> Option<(f32, f32, f32)> {
    for a in l.windows(2) {
        let (dx, dy) = (a[1].0 - a[0].0, a[1].1 - a[0].1);
        let n = dx.hypot(dy);
        if at <= n && n > 0. { return Some((a[0].0 + dx * at / n, a[0].1 + dy * at / n, dy.atan2(dx))) }
        at -= n
    }
    None
}
/// Draws a page. `t` leads from the page to the picture.
pub fn draw(d: &Doc, page: usize, t: Transform, w: u32, h: u32, back: bool) -> Option<Pixmap> {
    let mut p = Pixmap::new(w, h)?;
    let g = d.pages.get(page)?;
    if back && g.show { p.fill(col(g.back, 1.)) }
    let pen = Pen { pics: &d.pics, page: &g.nodes, k: t.get_scale().0 };
    for n in &g.nodes { pen.node(n, t, &mut p) }
    Some(p)
}
/// One thing, or the part of the page under a slice, `k` times its size.
pub fn export(d: &Doc, page: usize, id: Option<u64>, k: f32) -> Option<Pixmap> {
    let g = d.pages.get(page)?;
    let b = match id {
        Some(id) => { let n = find(&g.nodes, id)?; around(&way(&g.nodes, id)?, n.w, n.h) }
        None => g.nodes.iter().filter(|n| n.drawn()).map(|n| around(&n.way(), n.w, n.h)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?,
    };
    let (w, h) = ((((b.2 - b.0) * k).round()).clamp(1., 16000.) as u32, (((b.3 - b.1) * k).round()).clamp(1., 16000.) as u32);
    if w as u64 * h as u64 > 200_000_000 { return None }
    let t = Transform::from_row(k, 0., 0., k, -b.0 * k, -b.1 * k);
    let n = id.and_then(|id| find(&g.nodes, id));
    // glass and slices show what is behind them; everything else comes alone
    if n.is_none_or(|n| matches!(n.kind, Kind::Slice) || n.fx.iter().any(|f| f.on && matches!(f.e, Effect::Glass(_)))) { return draw(d, page, t, w, h, id.is_none()) }
    let mut p = Pixmap::new(w, h)?;
    let up = above(&g.nodes, id?)?.0.and_then(|u| way(&g.nodes, u)).unwrap_or_default();
    Pen { pics: &d.pics, page: &g.nodes, k }.node(n?, t.pre_concat(up), &mut p);
    Some(p)
}

// ---------------------------------------------------------------- the same as text

pub fn hexed(c: Rgba) -> String { if c[3] == 255 { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) } else { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) } }
fn css_fill(f: &Paint) -> String {
    let c = |c: Rgba| hexed([c[0], c[1], c[2], (c[3] as f32 * f.see) as u8]);
    match &f.fill {
        Fill::Solid(x) => c(*x),
        Fill::Linear(s, a) => format!("linear-gradient({a:.0}deg, {})", s.iter().map(|s| format!("{} {:.0}%", c(s.1), s.0 * 100.)).collect::<Vec<_>>().join(", ")),
        Fill::Radial(s) => format!("radial-gradient({})", s.iter().map(|s| format!("{} {:.0}%", c(s.1), s.0 * 100.)).collect::<Vec<_>>().join(", ")),
        Fill::Image(..) => "url(image.png) center / cover".into(),
    }
}
fn num(v: f32) -> String { let s = format!("{v:.2}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }
pub fn css(n: &Node) -> String {
    let mut l = vec![format!("width: {}px;", num(n.w)), format!("height: {}px;", num(n.h))];
    if n.turn != 0. { l.push(format!("transform: rotate({}deg);", num(n.turn))) }
    if n.see < 1. { l.push(format!("opacity: {};", num(n.see))) }
    if n.blend > 0 { l.push(format!("mix-blend-mode: {};", BLENDS[n.blend as usize % 16].1)) }
    let fills: Vec<String> = n.fills.iter().rev().filter(|f| f.on).map(css_fill).collect();
    if let Some(w) = n.words() {
        if let Some(f) = fills.first() { l.push(format!("color: {f};")) }
        l.push(format!("font: {} {}px/{} Inter, sans-serif;", w.weight, num(w.size), num(w.line)));
        if w.align > 0 { l.push(format!("text-align: {};", ["left", "center", "right"][w.align.min(2) as usize])) }
    } else if !fills.is_empty() { l.push(format!("background: {};", fills.join(", "))) }
    match n.kind { Kind::Oval => l.push("border-radius: 50%;".into()), _ if n.round != [0.; 4] => l.push(if n.round.iter().all(|r| *r == n.round[0]) { format!("border-radius: {}px;", num(n.round[0])) } else { format!("border-radius: {};", n.round.map(|r| format!("{}px", num(r))).join(" ")) }), _ => {} }
    if let Some(s) = n.strokes.iter().find(|s| s.paint.on) { l.push(format!("border: {}px {} {};", num(s.width), if s.dash > 0. { "dashed" } else { "solid" }, css_fill(&s.paint))) }
    let mut sh = vec![];
    for f in n.fx.iter().filter(|f| f.on) {
        match f.e {
            Effect::Drop { x, y, blur, spread, col } => sh.push(format!("{}px {}px {}px {}px {}", num(x), num(y), num(blur), num(spread), hexed(col))),
            Effect::Inner { x, y, blur, col } => sh.push(format!("inset {}px {}px {}px {}", num(x), num(y), num(blur), hexed(col))),
            Effect::Blur(r) => l.push(format!("filter: blur({}px);", num(r))),
            Effect::Behind(r) => l.push(format!("backdrop-filter: blur({}px);", num(r))),
            // browsers have no word for the bending
            Effect::Glass(g) if g.kind > 0 => {
                // the milky kinds blur 16.5 points, the clear ones 2 to 5; how bright they are as a veil of white or black
                let (b, s, veil) = match g.kind { 1 => (16.5, 1.1, "rgb(255 255 255 / 52%)"), 2 => (16.5, 1.3, "rgb(32 32 34 / 55%)"), 3 => (1.4, 1.1, "rgb(255 255 255 / 12%)"), 4 => (4.5, 1.5, "rgb(60 60 62 / 38%)"), 5 => (1.4, 1.5, "rgb(140 140 142 / 28%)"), _ => (1.4, 1.5, "rgb(90 90 92 / 28%)") };
                l.push(format!("backdrop-filter: blur({b}px) saturate({s}); /* Liquid Glass, {}: refraction {}. CSS can't bend light */", Glass::KINDS[g.kind.min(6) as usize], num(g.bend * 100.)));
                if fills.is_empty() { l.push(format!("background: {veil};")) }
                sh.push(format!("inset 0 1px 0 rgb(255 255 255 / {:.0}%), inset 0 -1px 0 rgb(255 255 255 / {:.0}%)", g.light * 38., g.light * 38.))
            }
            Effect::Glass(g) => { l.push(format!("backdrop-filter: blur({}px) saturate(1.3); /* Liquid Glass: refraction {}, depth {} */", num(g.frost), num(g.bend * 100.), num(g.depth))); sh.push(format!("inset 0 1px 0 rgb(255 255 255 / {:.0}%)", g.light * 60.)) }
            Effect::Adjust { light, contrast, color, hue, .. } => l.push(format!("filter: brightness({}) contrast({}) saturate({}) hue-rotate({}deg);", num(1. + light), num(1. + contrast), num(1. + color), num(hue))),
            Effect::Grain(_) => {}
        }
    }
    if !sh.is_empty() { l.push(format!("box-shadow: {};", sh.join(", "))) }
    if let Some(f) = n.flow { l.push(format!("display: flex; flex-direction: {}; gap: {}px; padding: {}px; align-items: {};", if f.down { "column" } else { "row" }, num(f.gap), num(f.pad), ["flex-start", "center", "flex-end"][f.align.min(2) as usize])) }
    l.join("\n")
}
fn line_of(o: &tiny_skia::Path) -> String {
    use tiny_skia::PathSegment as S;
    o.segments().map(|s| match s {
        S::MoveTo(p) => format!("M{} {}", num(p.x), num(p.y)),
        S::LineTo(p) => format!("L{} {}", num(p.x), num(p.y)),
        S::QuadTo(a, b) => format!("Q{} {} {} {}", num(a.x), num(a.y), num(b.x), num(b.y)),
        S::CubicTo(a, b, c) => format!("C{} {} {} {} {} {}", num(a.x), num(a.y), num(b.x), num(b.y), num(c.x), num(c.y)),
        S::Close => "Z".into(),
    }).collect::<Vec<_>>().join("")
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
/// The shapes as an SVG file. What SVG can't say, such as glass, is left out or drawn plainly.
pub fn svg(d: &Doc, page: usize, id: Option<u64>) -> Option<String> {
    let g = d.pages.get(page)?;
    let l: Vec<&Node> = match id { Some(i) => vec![find(&g.nodes, i)?], None => g.nodes.iter().collect() };
    let b = match id { Some(_) => (0., 0., l[0].w, l[0].h), None => l.iter().filter(|n| n.drawn()).map(|n| around(&n.way(), n.w, n.h)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))? };
    let (mut defs, mut body, mut n) = (String::new(), String::new(), 0);
    for k in l { put(d, k, id.is_some(), &mut defs, &mut body, &mut n) }
    Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"{} {} {w} {h}\"><defs>{defs}</defs>{body}</svg>", num(b.0), num(b.1), w = num(b.2 - b.0), h = num(b.3 - b.1)))
}
fn put(d: &Doc, n: &Node, here: bool, defs: &mut String, o: &mut String, c: &mut usize) {
    if !n.drawn() { return }
    let mut a = String::new();
    if !here { a += &format!(" transform=\"translate({} {}){}\"", num(n.x), num(n.y), if n.turn != 0. { format!(" rotate({} {} {})", num(n.turn), num(n.w / 2.), num(n.h / 2.)) } else { String::new() }) }
    if n.see < 1. { a += &format!(" opacity=\"{}\"", num(n.see)) }
    if n.blend > 0 { a += &format!(" style=\"mix-blend-mode:{}\"", BLENDS[n.blend as usize % 16].1) }
    *o += &format!("<g{a}>");
    let mut paint = |p: &Paint, defs: &mut String| -> (String, f32) {
        let stops = |s: &[(f32, Rgba)]| s.iter().map(|s| format!("<stop offset=\"{}\" stop-color=\"{}\" stop-opacity=\"{}\"/>", num(s.0), hexed([s.1[0], s.1[1], s.1[2], 255]), num(s.1[3] as f32 / 255.))).collect::<String>();
        *c += 1;
        match &p.fill {
            Fill::Solid(x) => (hexed([x[0], x[1], x[2], 255]), p.see * x[3] as f32 / 255.),
            Fill::Linear(s, t) => { let t = t.to_radians(); *defs += &format!("<linearGradient id=\"p{c}\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{}</linearGradient>", num(0.5 - t.sin() / 2.), num(0.5 + t.cos() / 2.), num(0.5 + t.sin() / 2.), num(0.5 - t.cos() / 2.), stops(s)); (format!("url(#p{c})"), p.see) }
            Fill::Radial(s) => { *defs += &format!("<radialGradient id=\"p{c}\">{}</radialGradient>", stops(s)); (format!("url(#p{c})"), p.see) }
            Fill::Image(i, _) => {
                use base64::Engine as _;
                let b = d.pics.get(i).and_then(|m| m.encode_png().ok()).map(|b| base64::engine::general_purpose::STANDARD.encode(b)).unwrap_or_default();
                *defs += &format!("<pattern id=\"p{c}\" width=\"1\" height=\"1\" patternContentUnits=\"objectBoundingBox\"><image width=\"1\" height=\"1\" preserveAspectRatio=\"xMidYMid slice\" xlink:href=\"data:image/png;base64,{b}\"/></pattern>");
                (format!("url(#p{c})"), p.see)
            }
        }
    };
    if let Some(w) = n.words() {
        if let Kind::Note(_) = n.kind { *o += &format!("<rect width=\"{}\" height=\"{}\" rx=\"4\" fill=\"#ffe58a\"/>", num(n.w), num(n.h)) }
        let (f, s) = n.fills.iter().find(|f| f.on).map_or(("#000".into(), 1.), |f| paint(f, defs));
        let (x, an) = match w.align { 1 => (n.w / 2., "middle"), 2 => (n.w, "end"), _ => (0., "start") };
        for (i, l) in broken(w, if w.auto { f32::MAX } else { n.w }).iter().enumerate() { *o += &format!("<text x=\"{}\" y=\"{}\" font-family=\"Inter, sans-serif\" font-size=\"{}\" font-weight=\"{}\" text-anchor=\"{an}\" fill=\"{f}\" fill-opacity=\"{}\">{}</text>", num(x), num((i as f32 + 0.5) * w.size * w.line + w.size * 0.36), num(w.size), w.weight, num(s), esc(l)) }
    } else if let Some(p) = n.outline().filter(|_| !matches!(n.kind, Kind::Group | Kind::Bool(_))) {
        let p = line_of(&p);
        for f in n.fills.iter().filter(|f| f.on && !matches!(n.kind, Kind::Line(_))) { let (c, s) = paint(f, defs); *o += &format!("<path d=\"{p}\" fill=\"{c}\" fill-opacity=\"{}\" fill-rule=\"evenodd\"/>", num(s)) }
        for s in n.strokes.iter().filter(|s| s.paint.on) { let (c, a) = paint(&s.paint, defs); *o += &format!("<path d=\"{p}\" fill=\"none\" stroke=\"{c}\" stroke-opacity=\"{}\" stroke-width=\"{}\"{}/>", num(a), num(s.width), if s.dash > 0. { format!(" stroke-dasharray=\"{} {}\"", num(s.dash), num(if s.gap > 0. { s.gap } else { s.dash })) } else { String::new() }) }
    }
    for k in &n.kids { put(d, k, false, defs, o, c) }
    *o += "</g>"
}

// ---------------------------------------------------------------- files

impl Doc {
    pub fn new() -> Doc { Doc { pages: vec![Page::default()], next: 1, ..Default::default() } }
    pub fn id(&mut self) -> u64 { self.next += 1; self.next }
    /// Keeps a picture and says what it is called here.
    pub fn picture(&mut self, p: Pixmap) -> String { let k = format!("pic{}", self.id()); self.pics.insert(k.clone(), Arc::new(p)); k }
    /// A twin with numbers of its own.
    pub fn twin(&mut self, n: &Node) -> Node { let mut n = n.clone(); n.fresh_ids(&mut self.next); n }
    pub fn save(&self, to: &Path) -> Result<(), String> {
        use std::io::Write;
        let e = |e: std::io::Error| e.to_string();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("design.json", o).map_err(|e| e.to_string())?;
        z.write_all(&serde_json::to_vec(self).map_err(|e| e.to_string())?).map_err(e)?;
        // only pictures that are still somewhere
        let all = format!("{}{}", serde_json::to_string(&self.pages).unwrap_or_default(), serde_json::to_string(&self.styles).unwrap_or_default());
        for (k, p) in self.pics.iter().filter(|p| all.contains(&format!("\"{}\"", p.0))) {
            z.start_file(format!("pics/{k}.png"), o.compression_method(zip::CompressionMethod::Stored)).map_err(|e| e.to_string())?;
            z.write_all(&p.encode_png().map_err(|e| e.to_string())?).map_err(e)?
        }
        if let Some(p) = self.small(360) { z.start_file("look.png", o).map_err(|e| e.to_string())?; z.write_all(&p.encode_png().map_err(|e| e.to_string())?).map_err(e)? }
        let b = z.finish().map_err(|e| e.to_string())?.into_inner();
        // written beside it first, so that a cut in the middle can't take the old one along
        let t = to.with_extension("part");
        std::fs::write(&t, b).map_err(e)?;
        std::fs::rename(&t, to).map_err(e)
    }
    pub fn open(b: &[u8]) -> Result<Doc, String> {
        use std::io::Read;
        const NO: &str = "This isn't a design of ours, or it is damaged.";
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(|_| NO.to_string())?;
        let mut t = String::new();
        z.by_name("design.json").map_err(|_| NO.to_string())?.take(200_000_000).read_to_string(&mut t).map_err(|_| NO.to_string())?;
        let mut d: Doc = serde_json::from_str(&t).map_err(|_| NO.to_string())?;
        if d.pages.is_empty() { d.pages.push(Page::default()) }
        for i in 0..z.len().min(2000) {
            let Ok(f) = z.by_index(i) else { continue };
            let Some(k) = f.name().ok().and_then(|n| Some(n.strip_prefix("pics/")?.strip_suffix(".png")?.to_string())) else { continue };
            let mut b = vec![];
            if f.take(300_000_000).read_to_end(&mut b).is_ok() { if let Some(p) = crate::gfx::decode(&b, 8192) { d.pics.insert(k, Arc::new(p)); } }
        }
        Ok(d)
    }
    /// A small picture of the first page.
    pub fn small(&self, w: u32) -> Option<Pixmap> {
        let g = self.pages.first()?;
        let b = g.nodes.iter().filter(|n| n.drawn()).map(|n| around(&n.way(), n.w, n.h)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
        let h = w * 5 / 8;
        let k = (w as f32 * 0.88 / (b.2 - b.0).max(1.)).min(h as f32 * 0.88 / (b.3 - b.1).max(1.)).min(2.);
        draw(self, 0, Transform::from_row(k, 0., 0., k, (w as f32 - (b.0 + b.2) * k) / 2., (h as f32 - (b.1 + b.3) * k) / 2.), w, h, true)
    }
    pub fn look(p: &Path) -> Option<Pixmap> {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
        let mut b = vec![];
        z.by_name("look.png").ok()?.take(20_000_000).read_to_end(&mut b).ok()?;
        Pixmap::decode_png(&b).ok()
    }
}
// ---------------------------------------------------------------- together

/// The places of things among their neighbors, as numbers that leave room between them.
pub type Places = HashMap<String, f64>;
/// The whole design as small records with names: one for each page, each shape without what is in it, and the styles.
pub fn records(d: &mut Doc, at: &mut Places) -> BTreeMap<String, serde_json::Value> {
    use serde_json::json;
    let mut o = BTreeMap::new();
    // who keeps a rising place keeps it; a newcomer gets one between its neighbors
    fn places(keys: &[String], at: &mut Places) {
        let mut prev = f64::MIN;
        for i in 0..keys.len() {
            if let Some(v) = at.get(&keys[i]).copied().filter(|v| *v > prev) { prev = v; continue }
            let next = keys[i + 1..].iter().filter_map(|k| at.get(k)).copied().find(|v| *v > prev);
            let v = match (prev > f64::MIN, next) { (true, Some(n)) => (prev + n) / 2., (true, None) => prev + 1., (false, Some(n)) => n - 1., _ => 0. };
            at.insert(keys[i].clone(), v);
            prev = v
        }
    }
    fn walk(l: &[Node], up: &str, at: &mut Places, o: &mut BTreeMap<String, serde_json::Value>) {
        places(&l.iter().map(|n| format!("n{}", n.id)).collect::<Vec<_>>(), at);
        for n in l {
            let k = format!("n{}", n.id);
            // whether somebody has it folded is their own business
            let bare = Node { kids: vec![], shut: true, ..n.clone() };
            o.insert(k.clone(), json!({"u": up, "o": at[&k], "n": bare}));
            walk(&n.kids, &k, at, o)
        }
    }
    for i in 0..d.pages.len() { if d.pages[i].id == 0 { d.pages[i].id = d.id() } }
    places(&d.pages.iter().map(|p| format!("p{}", p.id)).collect::<Vec<_>>(), at);
    for p in &d.pages {
        let k = format!("p{}", p.id);
        o.insert(k.clone(), json!({"o": at[&k], "name": p.name, "back": p.back, "show": p.show}));
        walk(&p.nodes, &k, at, &mut o)
    }
    o.insert("styles".into(), json!(d.styles));
    o
}
/// Puts records of somebody else into pages. What it can't place yet, because what it is in isn't there, comes back.
pub fn patch(pages: &mut Vec<Page>, styles: &mut Vec<(String, Paint)>, at: &mut Places, l: &[(String, serde_json::Value)]) -> Vec<(String, serde_json::Value)> {
    let num = |k: &str| k.get(1..).and_then(|n| n.parse::<u64>().ok());
    let mut late = vec![];
    // pages first, then what is on them, then what is in that
    let mut l: Vec<&(String, serde_json::Value)> = l.iter().collect();
    l.sort_by_key(|x| (x.0.starts_with('n'), !x.1["u"].as_str().is_some_and(|u| u.starts_with('p'))));
    let mut rest: Vec<(String, serde_json::Value)> = l.into_iter().cloned().collect();
    for _ in 0..40 {
        let n = rest.len();
        late.clear();
        for (k, v) in std::mem::take(&mut rest) {
            if k == "styles" { if let Ok(s) = serde_json::from_value(v) { *styles = s } continue }
            let Some(id) = num(&k) else { continue };
            if let Some(o) = v["o"].as_f64() { at.insert(k.clone(), o); }
            if k.starts_with('p') {
                if v.is_null() { if pages.len() > 1 { pages.retain(|p| p.id != id) } continue }
                let i = pages.iter().position(|p| p.id == id).unwrap_or_else(|| { pages.push(Page { id, ..Default::default() }); pages.len() - 1 });
                let p = &mut pages[i];
                p.name = v["name"].as_str().unwrap_or("Page").chars().take(80).collect();
                if let Ok(b) = serde_json::from_value(v["back"].clone()) { p.back = b }
                p.show = v["show"].as_bool().unwrap_or(true);
                pages.sort_by(|a, b| at.get(&format!("p{}", a.id)).unwrap_or(&0.).total_cmp(at.get(&format!("p{}", b.id)).unwrap_or(&0.)).then(a.id.cmp(&b.id)));
                continue
            }
            let old = pages.iter_mut().find_map(|p| take(&mut p.nodes, id));
            if v.is_null() { continue }
            let Ok(mut n) = serde_json::from_value::<Node>(v["n"].clone()) else { continue };
            n.id = id;
            if let Some(o) = &old { (n.kids, n.shut) = (o.kids.clone(), o.shut) }
            let up = v["u"].as_str().unwrap_or("");
            let list = num(up).and_then(|u| if up.starts_with('p') { pages.iter_mut().find(|p| p.id == u).map(|p| &mut p.nodes) } else { pages.iter_mut().find_map(|p| find_mut(&mut p.nodes, u)).map(|x| &mut x.kids) });
            match list {
                Some(l) => { l.push(n); l.sort_by(|a, b| at.get(&format!("n{}", a.id)).unwrap_or(&0.).total_cmp(at.get(&format!("n{}", b.id)).unwrap_or(&0.)).then(a.id.cmp(&b.id))) }
                None => late.push((k, v)),
            }
        }
        if late.is_empty() || late.len() == n { break }
        rest = std::mem::take(&mut late)
    }
    late
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(p: &Pixmap, x: u32, y: u32) -> [u8; 4] { let q = p.pixel(x, y).unwrap(); [q.red(), q.green(), q.blue(), q.alpha()] }
    fn stripes(d: &mut Doc) {
        for i in 0..10 { let id = d.id(); d.pages[0].nodes.push(Node { id, x: i as f32 * 20., y: 0., w: 10., h: 200., fills: vec![Paint::solid([0, 0, 0, 255])], ..Default::default() }) }
        d.pages[0].back = [255; 4]
    }
    #[test]
    fn glass_bends_the_edge_and_leaves_the_middle() {
        let mut d = Doc::new();
        stripes(&mut d);
        let plain = draw(&d, 0, Transform::identity(), 200, 200, true).unwrap();
        let g = Glass { frost: 0., light: 0., split: 0., bend: 1., depth: 20., angle: 0., kind: 0 };
        let id = d.id();
        d.pages[0].nodes.push(Node { id, x: 30., y: 30., w: 140., h: 140., round: [30.; 4], fx: vec![Fx { on: true, e: Effect::Glass(g) }], ..Default::default() });
        let seen = draw(&d, 0, Transform::identity(), 200, 200, true).unwrap();
        assert_eq!(at(&plain, 5, 100), at(&seen, 5, 100), "outside nothing changes");
        for x in 80..120 { assert_eq!(at(&plain, x, 100), at(&seen, x, 100), "the flat middle is a window") }
        assert!((31..50).any(|x| at(&plain, x, 100) != at(&seen, x, 100)), "the edge bends");
        // without refraction it is only a pane
        if let Effect::Glass(g) = &mut d.pages[0].nodes.last_mut().unwrap().fx[0].e { g.bend = 0. }
        assert_eq!(draw(&d, 0, Transform::identity(), 200, 200, true).unwrap().data(), plain.data())
    }
    #[test]
    fn measured_glass_in_any_shape() {
        let mut d = Doc::new();
        d.pages[0].back = [245, 245, 245, 255];
        let id = d.id();
        d.pages[0].nodes.push(Node { id, x: 30., y: 30., w: 140., h: 140., kind: Kind::Oval, fx: vec![Fx { on: true, e: Effect::make(0) }], ..Default::default() });
        let look = |d: &Doc| draw(d, 0, Transform::identity(), 200, 200, true).unwrap();
        let p = look(&d);
        assert_eq!(at(&p, 5, 5)[0], 245, "beside it nothing changes");
        assert!(at(&p, 100, 100)[0] > 245 && at(&p, 100, 31)[0] >= at(&p, 100, 100)[0], "milky glass is bright, its upper edge brighter");
        for (kind, low, high) in [(2u8, 110, 140), (4, 165, 185), (5, 205, 228), (6, 190, 215)] {
            if let Effect::Glass(g) = &mut d.pages[0].nodes[0].fx[0].e { *g = Glass::real(kind) }
            let v = at(&look(&d), 100, 100)[0];
            assert!((low..=high).contains(&v), "{}: {v}", Glass::KINDS[kind as usize])
        }
        // a design from before keeps its own glass
        let g: Glass = serde_json::from_str(r#"{"bend":0.6,"depth":22.0}"#).unwrap();
        assert_eq!((g.kind, g.depth), (0, 22.));
        // without a background there is still something to see, and the rest stays empty
        let e = draw(&d, 0, Transform::identity(), 200, 200, false).unwrap();
        assert!(at(&e, 5, 5)[3] == 0 && at(&e, 100, 100)[3] > 60)
    }
    #[test]
    fn records_carry_a_design_to_somebody_else() {
        let mut d = Doc::new();
        d.next = 100;
        let n = |id: u64, x| Node { id, x, name: format!("{id}"), ..Default::default() };
        d.pages[0].nodes = vec![n(1, 0.), Node { kind: Kind::Frame, kids: vec![n(3, 5.), n(4, 6.)], ..n(2, 10.) }];
        let (mut pa, mut pb) = (Places::new(), Places::new());
        let first = records(&mut d, &mut pa);
        let (mut pages, mut styles) = (vec![], vec![]);
        // out of order, as the net has it
        let l: Vec<_> = first.iter().rev().map(|(k, v)| (k.clone(), v.clone())).collect();
        assert!(patch(&mut pages, &mut styles, &mut pb, &l).is_empty());
        assert_eq!(pages, d.pages);
        // one moves, one goes, one comes between, one goes into the frame
        d.pages[0].nodes[1].kids.remove(0);
        d.pages[0].nodes.insert(1, n(7, 50.));
        let one = d.pages[0].nodes.remove(0);
        d.pages[0].nodes[1].kids.push(Node { x: 77., ..one });
        let now = records(&mut d, &mut pa);
        let mut l: Vec<_> = now.iter().filter(|(k, v)| first.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        l.extend(first.keys().filter(|k| !now.contains_key(*k)).map(|k| (k.clone(), serde_json::Value::Null)));
        assert_eq!(l.len(), 3, "only what changed travels: {l:?}");
        assert!(patch(&mut pages, &mut styles, &mut pb, &l).is_empty());
        assert_eq!(pages, d.pages)
    }
    #[test]
    fn shapes_go_together_and_apart() {
        let mut d = Doc::new();
        let k = |id, x| Node { id, x, w: 60., h: 60., fills: vec![Paint::solid([255, 0, 0, 255])], ..Default::default() };
        for op in 0..4u8 {
            d.pages[0].nodes = vec![Node { id: 9, w: 90., h: 60., kind: Kind::Bool(op), kids: vec![k(1, 0.), k(2, 30.)], ..Default::default() }];
            let p = draw(&d, 0, Transform::identity(), 100, 60, false).unwrap();
            let v = [at(&p, 10, 30)[3], at(&p, 45, 30)[3], at(&p, 80, 30)[3]].map(|a| a > 128);
            assert_eq!(v, [[true, true, true], [true, false, false], [false, true, false], [true, false, true]][op as usize], "{op}")
        }
    }
    #[test]
    fn groups_fit_flows_line_up_and_files_come_back() {
        let mut d = Doc::new();
        let n = |id, x, y| Node { id, x, y, w: 40., h: 20., ..Default::default() };
        d.next = 20;
        d.pages[0].nodes = vec![
            Node { id: 10, kind: Kind::Group, x: 100., y: 100., kids: vec![n(1, 10., 5.), n(2, 60., 45.)], ..Default::default() },
            Node { id: 11, kind: Kind::Frame, x: 300., w: 10., h: 10., flow: Some(Flow::default()), kids: vec![n(3, 0., 0.), n(4, 0., 0.)], ..Default::default() },
        ];
        settle(&mut d.pages[0].nodes);
        let g = &d.pages[0].nodes[0];
        assert_eq!((g.x, g.y, g.w, g.h), (110., 105., 90., 60.));
        assert_eq!((g.kids[1].x, g.kids[1].y), (50., 40.));
        let f = &d.pages[0].nodes[1];
        assert_eq!((f.w, f.h, f.kids[1].y), (72., 84., 48.));
        assert_eq!(hit(&d.pages[0].nodes, (112., 107.), false, 0.), Some(10));
        assert_eq!(hit(&d.pages[0].nodes, (112., 107.), true, 0.), Some(1));
        let mut m = Pixmap::new(4, 4).unwrap();
        m.fill(tiny_skia::Color::WHITE);
        let k = d.picture(m);
        d.pages[0].nodes[0].kids[0].fills = vec![Paint { fill: Fill::Image(k.clone(), 0), ..Default::default() }];
        let to = std::env::temp_dir().join(format!("ss-design-{}.simpledesign", std::process::id()));
        d.save(&to).unwrap();
        let b = Doc::open(&std::fs::read(&to).unwrap()).unwrap();
        let _ = std::fs::remove_file(&to);
        assert!(b.pages == d.pages && b.pics.contains_key(&k));
        assert!(Doc::open(b"PK nothing").is_err());
        let s = svg(&d, 0, None).unwrap();
        assert!(s.contains("<path") && s.contains("data:image/png"));
        assert!(css(&d.pages[0].nodes[1]).contains("flex-direction: column"))
    }
}
