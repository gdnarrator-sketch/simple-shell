//! Drawing: CoreGraphics on our own painter, and letters from the fonts of this PC.
use crate::base::*;
use crate::c::{S, T};
use crate::geo::*;
use crate::objc::*;
use crate::table;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia as sk;

pub type Rgba = [f64; 4];
#[derive(Clone)] pub struct State { pub turn: Turn, clip: Option<Arc<sk::Mask>>, /** a box of whole pixels that paint stays in, kept apart from `clip` because it costs nothing */ hard: Option<[i32; 4]>, both: Option<Arc<sk::Mask>>, pub fill: Rgba, pub line: Rgba, pub width: f64, cap: i32, join: i32, dash: Vec<f32>, phase: f32, alpha: f64, mode: i32, pub at: Turn, pub font: Option<Font>, pub letters: i32, shadow: Option<(f64, f64, f64, Rgba)>, /** a box, in pixels, that nothing goes beyond */ pub room: Option<[i32; 4]> }
/// A place to paint. What is above lies at larger y, as on a Mac; `turn` leads to the real picture, where it is the other way round.
pub struct Canvas { pub px: sk::Pixmap, pub s: State, stack: Vec<State>, pub path: Vec<Step>, pub data: usize, pub row: usize, /** how the program wants its pixels: 0 as ours, 1 blue first, 2 gray, 3 only how dense */ pub form: u8, /** whether the fourth byte means nothing */ pub solid: bool, own: Vec<u8> }
#[derive(Clone, Copy, Debug)] pub enum Step { To(Two), Line(Two), Quad(Two, Two), Cube(Two, Two, Two), Shut }
impl Default for State { fn default() -> State { State { turn: STILL, clip: None, hard: None, both: None, fill: [0., 0., 0., 1.], line: [0., 0., 0., 1.], width: 1., cap: 0, join: 0, dash: vec![], phase: 0., alpha: 1., mode: 0, at: STILL, font: None, letters: 0, shadow: None, room: None } } }
impl Canvas { pub fn ends(&self) -> (i32, i32) { (self.s.cap, self.s.join) } }
impl Default for Canvas { fn default() -> Canvas { Canvas::new(1, 1, 1.) } }
fn turn(t: Turn) -> sk::Transform { sk::Transform::from_row(t.0 as f32, t.1 as f32, t.2 as f32, t.3 as f32, t.4 as f32, t.5 as f32) }
fn color(c: Rgba, a: f64) -> sk::Color { let f = |v: f64| v.clamp(0., 1.) as f32; sk::Color::from_rgba(f(c[0]), f(c[1]), f(c[2]), f(c[3] * a)).unwrap_or(sk::Color::BLACK) }
pub fn arc_steps(c: Two, r: f64, a: f64, b: f64, clock: bool) -> Vec<Step> {
    let full = std::f64::consts::TAU;
    let mut d = b - a; if clock { while d > 0. { d -= full } if d < -full { d = -full } } else { while d < 0. { d += full } if d > full { d = full } }
    let n = (d.abs() / (full / 4.)).ceil().max(1.) as usize; let st = d / n as f64; let k = 4. / 3. * (st / 4.).tan();
    let p = |t: f64| Two(c.0 + r * t.cos(), c.1 + r * t.sin());
    let mut v = vec![Step::Line(p(a))];
    for i in 0..n { let (t, u) = (a + st * i as f64, a + st * (i + 1) as f64); let (s, e) = (p(t), p(u)); v.push(Step::Cube(Two(s.0 - k * r * t.sin(), s.1 + k * r * t.cos()), Two(e.0 + k * r * u.sin(), e.1 - k * r * u.cos()), e)) }
    v
}
pub fn rect_steps(q: Rect) -> Vec<Step> { vec![Step::To(Two(q.x, q.y)), Step::Line(Two(q.x + q.w, q.y)), Step::Line(Two(q.x + q.w, q.y + q.h)), Step::Line(Two(q.x, q.y + q.h)), Step::Shut] }
pub fn round_steps(q: Rect, a: f64, b: f64) -> Vec<Step> {
    let (a, b) = (a.min(q.w / 2.).max(0.), b.min(q.h / 2.).max(0.)); if a <= 0. || b <= 0. { return rect_steps(q) }
    let (k, x, y, r, t) = (0.5522847498, q.x, q.y, q.x + q.w, q.y + q.h); let (i, j) = (a * (1. - k), b * (1. - k));
    vec![Step::To(Two(x + a, y)), Step::Line(Two(r - a, y)), Step::Cube(Two(r - i, y), Two(r, y + j), Two(r, y + b)), Step::Line(Two(r, t - b)), Step::Cube(Two(r, t - j), Two(r - i, t), Two(r - a, t)), Step::Line(Two(x + a, t)), Step::Cube(Two(x + i, t), Two(x, t - j), Two(x, t - b)), Step::Line(Two(x, y + b)), Step::Cube(Two(x, y + j), Two(x + i, y), Two(x + a, y)), Step::Shut]
}
pub fn oval_steps(q: Rect) -> Vec<Step> { round_steps(q, q.w / 2., q.h / 2.) }
pub fn moved(v: &[Step], t: Turn) -> Vec<Step> { v.iter().map(|s| match *s { Step::To(p) => Step::To(t.at(p)), Step::Line(p) => Step::Line(t.at(p)), Step::Quad(a, p) => Step::Quad(t.at(a), t.at(p)), Step::Cube(a, b, p) => Step::Cube(t.at(a), t.at(b), t.at(p)), Step::Shut => Step::Shut }).collect() }
pub fn end(v: &[Step]) -> Option<Two> { v.iter().rev().find_map(|s| match *s { Step::To(p) | Step::Line(p) | Step::Quad(_, p) | Step::Cube(_, _, p) => Some(p), Step::Shut => None }) }
pub(crate) fn built(v: &[Step]) -> Option<sk::Path> { let mut b = sk::PathBuilder::new(); let mut open = false; for s in v { match *s { Step::To(p) => { b.move_to(p.0 as f32, p.1 as f32); open = true } Step::Line(p) => { if open { b.line_to(p.0 as f32, p.1 as f32) } else { b.move_to(p.0 as f32, p.1 as f32); open = true } } Step::Quad(a, p) => b.quad_to(a.0 as f32, a.1 as f32, p.0 as f32, p.1 as f32), Step::Cube(a, c, p) => b.cubic_to(a.0 as f32, a.1 as f32, c.0 as f32, c.1 as f32, p.0 as f32, p.1 as f32), Step::Shut => b.close() } } b.finish() }
pub fn bounds(v: &[Step]) -> Rect { built(v).map_or(Rect::default(), |p| { let b = p.bounds(); r(b.left() as f64, b.top() as f64, b.width() as f64, b.height() as f64) }) }
impl Canvas {
    /// So many points large, each `k` pixels.
    pub fn new(w: u32, h: u32, k: f64) -> Canvas { let (pw, ph) = (((w as f64 * k).ceil() as u32).clamp(1, 16384), ((h as f64 * k).ceil() as u32).clamp(1, 16384)); let px = sk::Pixmap::new(pw, ph).unwrap(); Canvas { px, s: State { turn: Turn(k, 0., 0., -k, 0., h as f64 * k), ..Default::default() }, stack: vec![], path: vec![], data: 0, row: 0, form: 0, solid: false, own: vec![] } }
    pub fn save(&mut self) { self.stack.push(self.s.clone()) }
    pub fn restore(&mut self) { if let Some(s) = self.stack.pop() { self.s = s } }
    pub fn then(&mut self, t: Turn) { self.s.turn = t.then(self.s.turn) }
    fn paint(&self, c: Rgba) -> sk::Paint<'static> { let mut p = sk::Paint::default(); p.set_color(color(c, self.s.alpha)); p.anti_alias = true; p.blend_mode = mode(self.s.mode); p }
    pub fn fill_steps(&mut self, v: &[Step], c: Rgba, eo: bool) {
        let Some(p) = built(v) else { return };
        let t = turn(self.s.turn); let b = self.part(&p, t, self.s.shadow.map_or(0., |s| (s.0.abs() + s.1.abs() + s.2 * 2.) * self.s.turn.0.abs())); self.fetch_part(b);
        if let Some((dx, dy, blur, sc)) = self.s.shadow { let k = self.s.turn.0.abs(); self.shade(&p, dx * k, -dy * k, blur * k, sc) }
        let pt = self.paint(c); let far = self.reach(&p, t, 0.); let Some(veil) = self.veil(far) else { return };
        self.px.fill_path(&p, &pt, if eo { sk::FillRule::EvenOdd } else { sk::FillRule::Winding }, t, veil.as_deref()); self.hand_part(b)
    }
    /// Only the shadow that a shape throws.
    pub fn under(&mut self, v: &[Step], dx: f64, dy: f64, blur: f64, c: Rgba) { let Some(p) = built(v) else { return }; let k = self.s.turn.0.abs(); let t = turn(self.s.turn); let b = self.part(&p, t, (dx.abs() + dy.abs() + blur * 2.) * k); self.fetch_part(b); self.shade(&p, dx * k, -dy * k, blur * k, c); self.hand_part(b) }
    fn shade(&mut self, p: &sk::Path, dx: f64, dy: f64, blur: f64, c: Rgba) { // a few soft copies over each other
        let far = self.reach(p, turn(self.s.turn).post_translate(dx as f32, dy as f32), blur + 2.); let Some(veil) = self.veil(far) else { return };
        let n = (blur / 1.5).ceil().clamp(1., 10.) as i32; let t = turn(self.s.turn).post_translate(dx as f32, dy as f32);
        for i in 0..n { let mut pt = self.paint([c[0], c[1], c[2], c[3] / n as f64]); pt.blend_mode = sk::BlendMode::SourceOver; let w = blur * (i as f64 + 0.5) / n as f64 / self.s.turn.0.abs().max(0.01); self.px.fill_path(p, &pt, sk::FillRule::Winding, t, veil.as_deref()); if let Some(q) = p.stroke(&sk::Stroke { width: w as f32, line_join: sk::LineJoin::Round, ..Default::default() }, 1.) { self.px.fill_path(&q, &pt, sk::FillRule::Winding, t, veil.as_deref()) } }
    }
    pub fn stroke_steps(&mut self, v: &[Step], c: Rgba, w: f64) { let Some(p) = built(v) else { return }; let s = sk::Stroke { width: w.max(0.01) as f32, line_cap: match self.s.cap { 1 => sk::LineCap::Round, 2 => sk::LineCap::Square, _ => sk::LineCap::Butt }, line_join: match self.s.join { 1 => sk::LineJoin::Round, 2 => sk::LineJoin::Bevel, _ => sk::LineJoin::Miter }, miter_limit: 10., dash: if self.s.dash.is_empty() { None } else { let mut d = self.s.dash.clone(); if d.len() % 2 == 1 { d.extend(d.clone()) } sk::StrokeDash::new(d, self.s.phase) } }; let (pt, t) = (self.paint(c), turn(self.s.turn)); let k = self.s.turn; let b = self.part(&p, t, w * 5. * (k.0.abs() + k.1.abs()).max(k.2.abs() + k.3.abs())); let far = self.reach(&p, t, w * 5. * (k.0.abs() + k.1.abs()).max(k.2.abs() + k.3.abs())); let Some(veil) = self.veil(far) else { return }; self.fetch_part(b); self.px.stroke_path(&p, &pt, &s, t, veil.as_deref()); self.hand_part(b) }
    /// A rectangle without a turn whose sides lie on whole pixels, as most are.
    fn even(&self, v: &[Step]) -> Option<[i32; 4]> {
        let t = self.s.turn; if t.1 != 0. || t.2 != 0. { return None } let l: Vec<Two> = v.iter().filter_map(|s| match s { Step::To(p) | Step::Line(p) => Some(*p), _ => None }).collect(); if v.iter().any(|s| matches!(s, Step::Quad(..) | Step::Cube(..))) || !(4..=5).contains(&l.len()) || l.len() == 5 && l[4] != l[0] || v.iter().filter(|s| matches!(s, Step::To(_))).count() != 1 { return None }
        if !(l[0].0 == l[3].0 && l[1].0 == l[2].0 && l[0].1 == l[1].1 && l[2].1 == l[3].1 || l[0].1 == l[3].1 && l[1].1 == l[2].1 && l[0].0 == l[1].0 && l[2].0 == l[3].0) { return None }
        let (a, b) = (t.at(l[0]), t.at(l[2])); let q = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]; if q.iter().any(|x| (x - x.round()).abs() > 0.02) { return None } Some(q.map(|x| x.round().clamp(-1e6, 1e6) as i32))
    }
    /// How far a shape goes, in pixels, whatever hides it.
    fn reach(&self, p: &sk::Path, t: sk::Transform, more: f64) -> [i32; 4] { let Some(b) = p.bounds().transform(t) else { return [0, 0, self.px.width() as i32, self.px.height() as i32] }; let g = more as f32; let f = |v: f32| v.clamp(-1e6, 1e6) as i32; [f((b.left() - g).floor()), f((b.top() - g).floor()), f((b.right() + g).ceil()), f((b.bottom() + g).ceil())] }
    /// What hides parts of something that goes as far as that; none if nothing does, and nothing at all when it can't be seen.
    fn veil(&mut self, far: [i32; 4]) -> Option<Option<Arc<sk::Mask>>> {
        let Some(h) = self.s.hard else { return Some(self.s.clip.clone()) }; if far[0] >= h[2] || far[2] <= h[0] || far[1] >= h[3] || far[3] <= h[1] { return None } if far[0] >= h[0] && far[1] >= h[1] && far[2] <= h[2] && far[3] <= h[3] { return Some(self.s.clip.clone()) }
        if self.s.both.is_none() { let (w, t) = (self.px.width() as usize, self.px.height() as usize); let mut m = sk::Mask::new(w as u32, t as u32)?; let c = self.s.clip.clone(); let (x0, x1) = (h[0].clamp(0, w as i32) as usize, h[2].clamp(0, w as i32) as usize); for y in h[1].clamp(0, t as i32) as usize..h[3].clamp(0, t as i32) as usize { let l = &mut m.data_mut()[y * w + x0..y * w + x1.max(x0)]; match &c { Some(c) => l.copy_from_slice(&c.data()[y * w + x0..y * w + x1.max(x0)]), None => l.fill(255) } } self.s.both = Some(Arc::new(m)) }
        Some(self.s.both.clone())
    }
    pub fn clip_steps(&mut self, v: &[Step], eo: bool) {
        let t = turn(self.s.turn); let r = if eo { sk::FillRule::EvenOdd } else { sk::FillRule::Winding }; let p = built(v); { let b = p.as_ref().map_or([0; 4], |p| self.part(p, t, 0.)); self.s.room = Some(b) } self.s.both = None;
        if let Some(q) = self.even(v) { let h = self.s.hard.unwrap_or(q); self.s.hard = Some([q[0].max(h[0]), q[1].max(h[1]), q[2].min(h[2]), q[3].min(h[3])]); return }
        match (&mut self.s.clip, p) { (Some(m), Some(p)) => Arc::make_mut(m).intersect_path(&p, r, true, t), (c, p) => { let mut m = sk::Mask::new(self.px.width(), self.px.height()).unwrap(); if let Some(p) = p { m.fill_path(&p, r, true, t) } *c = Some(Arc::new(m)) } }
    }
    /// Only where a picture is dense, or bright if it hides nothing, does paint stay from now on.
    pub fn clip_to(&mut self, i: &sk::Pixmap, q: Rect) {
        let Some(mut p) = sk::Pixmap::new(self.px.width(), self.px.height()) else { return }; let t = Turn(q.w / i.width() as f64, 0., 0., -q.h / i.height() as f64, q.x, q.y + q.h).then(self.s.turn); p.draw_pixmap(0, 0, i.as_ref(), &sk::PixmapPaint { quality: sk::FilterQuality::Bilinear, ..Default::default() }, turn(t), None);
        let see = i.pixels().iter().any(|p| p.alpha() != 255); let mut m = sk::Mask::from_pixmap(p.as_ref(), if see { sk::MaskType::Alpha } else { sk::MaskType::Luminance }); if let Some(c) = &self.s.clip { for (a, b) in m.data_mut().iter_mut().zip(c.data()) { *a = (*a as u32 * *b as u32 / 255) as u8 } } self.s.clip = Some(Arc::new(m)); self.s.both = None
    }
    pub fn rect(&mut self, q: Rect, c: Rgba) { self.fill_steps(&rect_steps(q), c, false) }
    pub fn round(&mut self, q: Rect, rad: f64, c: Rgba) { self.fill_steps(&round_steps(q, rad, rad), c, false) }
    pub fn ring(&mut self, q: Rect, rad: f64, c: Rgba, w: f64) { self.stroke_steps(&round_steps(q.inset(w / 2., w / 2.), rad - w / 2., rad - w / 2.), c, w) }
    pub fn clear(&mut self, q: Rect) { let m = self.s.mode; self.s.mode = 16; self.rect(q, [0.; 4]); self.s.mode = m }
    /// A picture into a place. Rows of pictures go down, ours go up.
    pub fn image(&mut self, i: &sk::Pixmap, q: Rect) { if i.width() == 0 { return } let t = Turn(q.w / i.width() as f64, 0., 0., -q.h / i.height() as f64, q.x, q.y + q.h).then(self.s.turn); let p = sk::PixmapPaint { opacity: self.s.alpha as f32, blend_mode: mode(self.s.mode), quality: if (t.0 - 1.).abs() < 1e-6 && (t.3 - 1.).abs() < 1e-6 { sk::FilterQuality::Nearest } else { sk::FilterQuality::Bilinear } }; let whole = sk::PathBuilder::from_rect(sk::Rect::from_xywh(0., 0., i.width() as f32, i.height() as f32).unwrap()); let b = self.part(&whole, turn(t), 0.); let far = self.reach(&whole, turn(t), 0.); let Some(veil) = self.veil(far) else { return }; self.fetch_part(b); self.px.draw_pixmap(0, 0, i.as_ref(), &p, turn(t), veil.as_deref()); self.hand_part(b) }
    pub fn blend(&mut self, g: &Blend, a: Two, ra: f64, b: Two, rb: f64, round: bool) { let st: Vec<sk::GradientStop> = g.iter().map(|(p, c)| sk::GradientStop::new(*p as f32, color(*c, self.s.alpha))).collect(); let (f, t) = (|p: Two| sk::Point::from_xy(p.0 as f32, p.1 as f32), turn(self.s.turn)); let sh = if round { sk::RadialGradient::new(f(a), f(b), rb.max(ra) as f32, st, sk::SpreadMode::Pad, t) } else { sk::LinearGradient::new(f(a), f(b), st, sk::SpreadMode::Pad, t) }; let Some(shader) = sh else { return }; let p = sk::Paint { shader, anti_alias: true, blend_mode: mode(self.s.mode), ..Default::default() }; let all = sk::Rect::from_xywh(0., 0., self.px.width() as f32, self.px.height() as f32).unwrap(); let b = self.room(); let Some(veil) = self.veil([0, 0, self.px.width() as i32, self.px.height() as i32]) else { return }; self.fetch_part(b); self.px.fill_path(&sk::PathBuilder::from_rect(all), &p, sk::FillRule::Winding, sk::Transform::identity(), veil.as_deref()); self.hand_part(b) }
    /// Letters from `x` on, standing on `y`.
    pub fn words(&mut self, t: &str, f: &Font, x: f64, y: f64, c: Rgba) { let v = f.shape(t, x, y); let sh = self.s.shadow.take(); self.fill_steps(&v.0, c, false); self.s.shadow = sh }
    // A program that gave its own memory also paints there without us. So each step looks at the ground it paints on first, and hands it back at once.
    pub fn room(&self) -> [i32; 4] { self.s.room.unwrap_or([0, 0, self.px.width() as i32, self.px.height() as i32]) }
    fn part(&self, p: &sk::Path, t: sk::Transform, more: f64) -> [i32; 4] { let m = self.room(); let Some(b) = p.bounds().transform(t) else { return m }; let g = more as f32 + 2.; let f = |v: f32| v.clamp(-1e6, 1e6) as i32; [f(b.left() - g).max(m[0]), f(b.top() - g).max(m[1]), f(b.right() + g + 1.).min(m[2]), f(b.bottom() + g + 1.).min(m[3])] }
    fn hand_part(&self, b: [i32; 4]) { if self.data == 0 || b[0] >= b[2] || b[1] >= b[3] { return } let w = self.px.width() as usize; let (x0, x1) = (b[0] as usize, b[2] as usize); let src = self.px.data();
        for y in b[1] as usize..b[3] as usize { let l = &src[(y * w + x0) * 4..(y * w + x1) * 4]; let z = if self.form > 1 { 1 } else { 4 }; let o = unsafe { std::slice::from_raw_parts_mut((self.data + y * self.row + x0 * z) as *mut u8, (x1 - x0) * z) };
            match self.form { 0 => o.copy_from_slice(l), 1 => for (o, s) in o.chunks_exact_mut(4).zip(l.chunks_exact(4)) { o.copy_from_slice(&[s[2], s[1], s[0], s[3]]) }, 2 => for (o, s) in o.iter_mut().zip(l.chunks_exact(4)) { *o = ((s[0] as u32 * 54 + s[1] as u32 * 183 + s[2] as u32 * 19) >> 8) as u8 }, _ => for (o, s) in o.iter_mut().zip(l.chunks_exact(4)) { *o = s[3] } } } }
    pub fn fetch_all(&mut self) { let b = [0, 0, self.px.width() as i32, self.px.height() as i32]; self.fetch_part(b) }
    fn fetch_part(&mut self, b: [i32; 4]) { if self.data == 0 || b[0] >= b[2] || b[1] >= b[3] { return } let w = self.px.width() as usize; let (x0, x1) = (b[0] as usize, b[2] as usize); let (d, row, form, solid) = (self.data, self.row, self.form, self.solid); let px = self.px.data_mut();
        for y in b[1] as usize..b[3] as usize { let l = &mut px[(y * w + x0) * 4..(y * w + x1) * 4]; let z = if form > 1 { 1 } else { 4 }; let s = unsafe { std::slice::from_raw_parts((d + y * row + x0 * z) as *const u8, (x1 - x0) * z) };
            for (k, p) in l.chunks_exact_mut(4).enumerate() { let q = match form { 0 => [s[k * 4], s[k * 4 + 1], s[k * 4 + 2], s[k * 4 + 3]], 1 => [s[k * 4 + 2], s[k * 4 + 1], s[k * 4], s[k * 4 + 3]], 2 => [s[k], s[k], s[k], 255], _ => [0, 0, 0, s[k]] }; let a = if solid { 255 } else { q[3] }; p.copy_from_slice(&[q[0].min(a), q[1].min(a), q[2].min(a), a]) } } }
    fn pour(&self, to: *mut u8, row: usize) { let w = self.px.width() as usize; for (i, l) in self.px.data().chunks(w * 4).enumerate() { let o = unsafe { std::slice::from_raw_parts_mut(to.add(i * row), if self.form > 1 { w } else { w * 4 }) }; match self.form { 0 => o.copy_from_slice(l), 1 => for (o, s) in o.chunks_exact_mut(4).zip(l.chunks_exact(4)) { o.copy_from_slice(&[s[2], s[1], s[0], s[3]]) }, 2 => for (o, s) in o.iter_mut().zip(l.chunks_exact(4)) { *o = ((s[0] as u32 * 54 + s[1] as u32 * 183 + s[2] as u32 * 19) >> 8) as u8 }, _ => for (o, s) in o.iter_mut().zip(l.chunks_exact(4)) { *o = s[3] } } } }
    /// What lies in the program's memory already is the ground that is painted on.
    fn fetch(&mut self) { if self.data == 0 { if self.form == 2 || self.solid { for p in self.px.data_mut().chunks_exact_mut(4) { p[3] = 255 } } return } self.fetch_all() }
}
fn mode(m: i32) -> sk::BlendMode { use sk::BlendMode::*; match m { 1 => Multiply, 2 => Screen, 3 => Overlay, 4 => Darken, 5 => Lighten, 6 => ColorDodge, 7 => ColorBurn, 8 => SoftLight, 9 => HardLight, 10 => Difference, 11 => Exclusion, 16 => Clear, 17 => Source, 18 => SourceIn, 19 => SourceOut, 20 => SourceAtop, 21 => DestinationOver, 22 => DestinationIn, 23 => DestinationOut, 24 => DestinationAtop, 25 => Xor, 27 => Plus, _ => SourceOver } }
pub type Blend = Vec<(f64, Rgba)>;

// ---- fonts
#[derive(Clone, Debug, PartialEq)] pub struct Font { pub family: String, pub size: f64, pub weight: f64, pub slant: bool }
impl Default for Font { fn default() -> Font { Font { family: String::new(), size: 13., weight: 0., slant: false } } }
pub struct Face { pub face: ttf_parser::Face<'static>, pub em: f64 }
unsafe impl Send for Face {} unsafe impl Sync for Face {}
/// The files of this PC that come closest to what a Mac has.
fn files(f: &Font) -> Vec<String> {
    let first = if f.family.starts_with('@') { Some(f.family.clone()) } else if f.family.is_empty() { None } else { crate::letters::place(&f.family, f.weight, f.slant) }; first.into_iter().chain(usual(f)).collect()
}
fn usual(f: &Font) -> Vec<String> {
    let n = f.family.to_lowercase(); let b = f.weight; let any = |l: &[&str]| l.iter().any(|x| n.contains(x));
    let pick = |r: &str, bold: &str, i: &str, bi: &str| (match (b >= 0.3, f.slant) { (false, false) => r, (true, false) => bold, (false, true) => i, _ => bi }).to_string();
    if cfg!(windows) {
        let w = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\"; let l = std::env::var("LOCALAPPDATA").unwrap_or_default() + "\\Microsoft\\Windows\\Fonts\\";
        let main = if any(&["menlo", "monaco", "courier", "mono", "consol"]) { pick("consola.ttf", "consolab.ttf", "consolai.ttf", "consolaz.ttf") } else if any(&["times", "georgia", "serif", "new york", "palatino"]) && !any(&["sans"]) { pick("times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf") } else if any(&["helvetica", "arial"]) { pick("arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf") } else if f.slant { pick("", "", "segoeuii.ttf", "segoeuiz.ttf") } else if b >= 0.4 { "segoeuib.ttf".into() } else if b >= 0.2 { "seguisb.ttf".into() } else if b <= -0.3 { "segoeuil.ttf".into() } else { "segoeui.ttf".into() };
        let sf = if main.starts_with("segoe") || main == "seguisb.ttf" { vec![format!("{l}SF-Pro.ttf"), format!("{w}SF-Pro.ttf")] } else { vec![] };
        sf.into_iter().chain([w.clone() + &main, w.clone() + "segoeui.ttf", w.clone() + "arial.ttf", std::env::var("FERRY_FONT").unwrap_or_default(), w.clone() + "seguisym.ttf", w.clone() + "msyh.ttc", w + "malgun.ttf"]).collect()
    } else { let d = "/usr/share/fonts/truetype/dejavu/"; let m = if any(&["menlo", "monaco", "courier", "mono"]) { pick("DejaVuSansMono.ttf", "DejaVuSansMono-Bold.ttf", "DejaVuSansMono.ttf", "DejaVuSansMono-Bold.ttf") } else { pick("DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "DejaVuSans.ttf", "DejaVuSans-Bold.ttf") }; vec!["/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf".into(), d.to_string() + &m, d.to_string() + "DejaVuSans.ttf"].into_iter().skip(if b >= 0.3 || m.contains("Mono") { 1 } else { 0 }).collect() }
}
/// Counts up when a program brings fonts of its own.
pub static NEW_FONTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The fonts that stand for one, looked up once.
fn faces(f: &Font) -> &'static [&'static Face] {
    use std::hash::Hasher; static KNOWN: Mutex<Option<(usize, crate::objc::Map<u64, &'static [&'static Face]>)>> = Mutex::new(None);
    let mut h = crate::objc::Quick::default(); for b in f.family.as_bytes().chunks(8) { let mut w = [0u8; 8]; w[..b.len()].copy_from_slice(b); h.write_u64(u64::from_le_bytes(w)) } h.write_u64(((f.weight * 100.) as i64 as u64) << 1 | f.slant as u64); let k = h.finish(); let v = NEW_FONTS.load(std::sync::atomic::Ordering::Relaxed);
    { let mut l = KNOWN.lock().unwrap(); if l.as_ref().is_none_or(|l| l.0 != v) { *l = Some((v, Default::default())) } if let Some(r) = l.as_ref().unwrap().1.get(&k) { return r } }
    let r: &'static [&'static Face] = Box::leak(find_faces(f).into_boxed_slice()); if let Some(l) = KNOWN.lock().unwrap().as_mut() && l.0 == v { l.1.insert(k, r); } r
}
fn find_faces(f: &Font) -> Vec<&'static Face> {
    static ALL: Mutex<Option<HashMap<(String, i32), Option<&'static Face>>>> = Mutex::new(None);
    files(f).into_iter().filter_map(|p| { let w = (f.weight * 100.) as i32; *ALL.lock().unwrap().get_or_insert_default().entry((p.clone(), w)).or_insert_with(|| { let (d, i) = crate::letters::bytes(&p)?; let d: &'static [u8] = Box::leak(d.into_boxed_slice()); let mut face = ttf_parser::Face::parse(d, i).ok()?; if face.is_variable() { let _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), if w < -50 { 200. } else if w < -20 { 300. } else if w < 10 { 400. } else if w < 27 { 500. } else if w < 35 { 600. } else if w < 50 { 700. } else { 800. }); } let em = face.units_per_em() as f64; Some(&*Box::leak(Box::new(Face { face, em }))) }) }).collect()
}
struct Pen<'a> { v: &'a mut Vec<Step>, k: f64, x: f64, y: f64 }
impl Pen<'_> { fn p(&self, x: f32, y: f32) -> Two { Two(self.x + x as f64 * self.k, self.y + y as f64 * self.k) } }
impl ttf_parser::OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) { let p = self.p(x, y); self.v.push(Step::To(p)) } fn line_to(&mut self, x: f32, y: f32) { let p = self.p(x, y); self.v.push(Step::Line(p)) }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { let (c, p) = (self.p(a, b), self.p(x, y)); self.v.push(Step::Quad(c, p)) } fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { let (c1, c2, p) = (self.p(a, b), self.p(c, d), self.p(x, y)); self.v.push(Step::Cube(c1, c2, p)) } fn close(&mut self) { self.v.push(Step::Shut) }
}
impl Font {
    pub fn of(size: f64, weight: f64) -> Font { Font { size, weight, ..Default::default() } }
    /// The outlines of a text, and where the next letter would begin.
    pub fn shape(&self, t: &str, x: f64, y: f64) -> (Vec<Step>, f64) { let fs = faces(self); let (mut v, mut at) = (vec![], x); for ch in t.chars() { at += self.one(&fs, ch, Some((&mut v, at, y))) } (v, at) }
    fn one(&self, fs: &[&Face], ch: char, out: Option<(&mut Vec<Step>, f64, f64)>) -> f64 { if ch == '\n' || ch == '\u{fe0f}' { return 0. } let ch = if ch == '\t' || ch == '\u{a0}' { ' ' } else { ch }; let Some((f, g)) = fs.iter().find_map(|f| f.face.glyph_index(ch).map(|g| (f, g))).or_else(|| fs.first().map(|f| (f, ttf_parser::GlyphId(0)))) else { return self.size * 0.5 }; let k = self.size / f.em; if let Some((v, x, y)) = out { f.face.outline_glyph(g, &mut Pen { v, k, x, y }); } f.face.glyph_hor_advance(g).unwrap_or(0) as f64 * k }
    /// The first of the files that is there: letters by number are numbers in this one.
    pub fn main(&self) -> Option<&'static Face> { faces(self).first().copied() }
    pub fn places(&self) -> Vec<String> { files(self) }
    pub fn step(&self, g: u16) -> f64 { self.main().map_or(0., |m| m.face.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or(0) as f64 / m.em * self.size) }
    pub fn glyph(&self, g: u16, x: f64, y: f64) -> Vec<Step> { let mut v = vec![]; if let Some(m) = self.main() { m.face.outline_glyph(ttf_parser::GlyphId(g), &mut Pen { v: &mut v, k: self.size / m.em, x, y }); } v }
    pub fn width(&self, t: &str) -> f64 { let fs = faces(self); t.chars().map(|c| self.one(&fs, c, None)).sum() }
    pub fn rise(&self) -> f64 { faces(self).first().map_or(self.size * 0.95, |f| f.face.ascender() as f64 / f.em * self.size) }
    pub fn drop(&self) -> f64 { faces(self).first().map_or(self.size * 0.25, |f| -(f.face.descender() as f64) / f.em * self.size) }
    pub fn line(&self) -> f64 { (self.rise() + self.drop()).ceil() }
    /// Breaks a text into lines that fit.
    pub fn lines(&self, t: &str, w: f64) -> Vec<String> { let mut o = vec![]; for p in t.split('\n') { let mut l = String::new(); for word in p.split_inclusive(' ') { if !l.is_empty() && self.width(&(l.clone() + word.trim_end())) > w { o.push(std::mem::take(&mut l)) } l += word } o.push(l) } o }
}

// ---- objects of CoreGraphics
#[derive(Default)] pub struct Pic(pub Option<sk::Pixmap>);
pub fn tint(o: Id) -> Rgba { if o == 0 { [0., 0., 0., 0.] } else if is(o, "NSColor") || is(o, "__CGColor") { *own::<Rgba>(o) } else { [0., 0., 0., 1.] } }
pub fn cg_color(c: Rgba) -> Id { put("__CGColor", c) }
/// Bytes of any layout CGImage knows, as ours.
pub fn picture(w: usize, h: usize, bits: usize, row: usize, info: u32, d: &[u8]) -> Option<sk::Pixmap> {
    let mut p = sk::Pixmap::new(w as u32, h as u32)?; let n = bits / 8; let (al, little) = (info & 31, info >> 12 & 7 == 2);
    for y in 0..h { for x in 0..w { let Some(s) = d.get(y * row + x * n..).and_then(|s| s.get(..n.max(1))) else { continue }; let (r, g, b, a, pre) = match n { 1 => (s[0], s[0], s[0], 255, true), 3 => (s[0], s[1], s[2], 255, true), 4 => { let s = if little { [s[3], s[2], s[1], s[0]] } else { [s[0], s[1], s[2], s[3]] }; match al { 2 => (s[1], s[2], s[3], s[0], true), 4 => (s[1], s[2], s[3], s[0], false), 6 => (s[1], s[2], s[3], 255, true), 1 => (s[0], s[1], s[2], s[3], true), 3 => (s[0], s[1], s[2], s[3], false), _ => (s[0], s[1], s[2], 255, true) } } _ => continue }; let c = if pre { sk::PremultipliedColorU8::from_rgba(r.min(a), g.min(a), b.min(a), a)? } else { sk::ColorU8::from_rgba(r, g, b, a).premultiply() }; p.pixels_mut()[y * w + x] = c } }
    Some(p)
}
pub fn cx<'a>(c: Id) -> &'a mut Canvas { static NONE: OnceLock<Id> = OnceLock::new(); own::<Canvas>(if c == 0 { *NONE.get_or_init(|| new("__CGContext")) } else { c }) }
pub fn begin() { class_with::<Canvas>("__CGContext", "NSObject", &[], &[]); class_with::<Rgba>("__CGColor", "NSObject", &[], &[]); class_with::<Vec<Step>>("__CGPath", "NSObject", &[], &[]); class_with::<Pic>("__CGImage", "NSObject", &[], &[]); class_with::<Blend>("__CGGradient", "NSObject", &[], &[]); class_with::<usize>("__CGColorSpace", "NSObject", &[], &[]); class_with::<Font>("NSFont", "NSObject", &[], &[]); }


macro_rules! ctx { ($($n:ident($c:ident $(, $a:ident: $t:ty)*) $b:expr;)*) => { $(extern "sysv64" fn $n(c_: Id $(, $a: $t)*) { let $c = cx(c_); $b; })* } }
ctx! {
    save(c) c.save(); restore(c) c.restore(); shift(c, x: f64, y: f64) c.then(Turn(1., 0., 0., 1., x, y)); scale(c, x: f64, y: f64) c.then(Turn(x, 0., 0., y, 0., 0.)); rotate(c, a: f64) c.then(Turn(a.cos(), a.sin(), -a.sin(), a.cos(), 0., 0.)); concat(c, t: Turn) c.then(t);
    p_begin(c) c.path.clear(); p_move(c, x: f64, y: f64) c.path.push(Step::To(Two(x, y))); p_line(c, x: f64, y: f64) c.path.push(Step::Line(Two(x, y))); p_cube(c, a: f64, b: f64, d: f64, e: f64, x: f64, y: f64) c.path.push(Step::Cube(Two(a, b), Two(d, e), Two(x, y))); p_quad(c, a: f64, b: f64, x: f64, y: f64) c.path.push(Step::Quad(Two(a, b), Two(x, y))); p_rect(c, q: Rect) c.path.extend(rect_steps(q)); p_oval(c, q: Rect) c.path.extend(oval_steps(q)); p_arc(c, x: f64, y: f64, r: f64, a: f64, b: f64, cw: i32) c.path.extend(arc_steps(Two(x, y), r, a, b, cw != 0)); p_arcto(c, x: f64, y: f64, x2: f64, y2: f64, r: f64) { let v = arc_to(end(&c.path).unwrap_or_default(), Two(x, y), Two(x2, y2), r); c.path.extend(v) }; p_add(c, p: Id) c.path.extend(own::<Vec<Step>>(p).iter()); p_shut(c) c.path.push(Step::Shut);
    fill(c) { let p = std::mem::take(&mut c.path); let f = c.s.fill; c.fill_steps(&p, f, false) }; fill_eo(c) { let p = std::mem::take(&mut c.path); let f = c.s.fill; c.fill_steps(&p, f, true) }; stroke(c) { let p = std::mem::take(&mut c.path); let (l, w) = (c.s.line, c.s.width); c.stroke_steps(&p, l, w) }; draw(c, m: i32) { let p = std::mem::take(&mut c.path); let (f, l, w) = (c.s.fill, c.s.line, c.s.width); if matches!(m, 0 | 1 | 3 | 4) { c.fill_steps(&p, f, m == 1 || m == 4) } if m >= 2 { c.stroke_steps(&p, l, w) } };
    clip(c) { let p = std::mem::take(&mut c.path); c.clip_steps(&p, false) }; clip_eo(c) { let p = std::mem::take(&mut c.path); c.clip_steps(&p, true) }; clip_rect(c, q: Rect) c.clip_steps(&rect_steps(q), false); f_rect(c, q: Rect) { let f = c.s.fill; c.rect(q, f) }; s_rect(c, q: Rect) { let (l, w) = (c.s.line, c.s.width); c.stroke_steps(&rect_steps(q), l, w) }; s_rectw(c, q: Rect, w: f64) { let l = c.s.line; c.stroke_steps(&rect_steps(q), l, w) }; z_rect(c, q: Rect) c.clear(q); f_oval(c, q: Rect) { let f = c.s.fill; c.fill_steps(&oval_steps(q), f, false) }; s_oval(c, q: Rect) { let (l, w) = (c.s.line, c.s.width); c.stroke_steps(&oval_steps(q), l, w) };
    f_color(c, o: Id) c.s.fill = tint(o); s_color(c, o: Id) c.s.line = tint(o); f_rgb(c, r: f64, g: f64, b: f64, a: f64) c.s.fill = [r, g, b, a]; s_rgb(c, r: f64, g: f64, b: f64, a: f64) c.s.line = [r, g, b, a]; f_gray(c, g: f64, a: f64) c.s.fill = [g, g, g, a]; s_gray(c, g: f64, a: f64) c.s.line = [g, g, g, a]; l_width(c, w: f64) c.s.width = w; l_cap(c, n: i32) c.s.cap = n; l_join(c, n: i32) c.s.join = n; l_dash(c, p: f64, v: *const f64, n: usize) { c.s.phase = p as f32; c.s.dash = (0..n).map(|i| unsafe { *v.add(i) as f32 }).collect() }; alpha(c, a: f64) c.s.alpha = a; blend(c, m: i32) c.s.mode = m; shadow(c, x: f64, y: f64, b: f64) c.s.shadow = Some((x, y, b, [0., 0., 0., 0.33])); shadow_c(c, x: f64, y: f64, b: f64, o: Id) c.s.shadow = if o == 0 { None } else { Some((x, y, b, tint(o))) };
    image(c, q: Rect, i: Id) if i != 0 && let Some(p) = &own::<Pic>(i).0 { c.image(p, q) }; linear(c, g: Id, ax: f64, ay: f64, bx: f64, by: f64, o: u32) c.blend(own::<Blend>(g), Two(ax, ay), 0., Two(bx, by), 0., false); radial(c, g: Id, ax: f64, ay: f64, ra: f64, bx: f64, by: f64, rb: f64, o: u32) c.blend(own::<Blend>(g), Two(ax, ay), ra, Two(bx, by), rb, true); flush(c) { let _ = c; }; nothing(c) { let _ = c; }; t_turn(c, t: Turn) c.s.at = t; t_at(c, x: f64, y: f64) { c.s.at.4 = x; c.s.at.5 = y };
}
pub fn arc_to(p: Two, a: Two, b: Two, rad: f64) -> Vec<Step> { let (u, v) = (Two(p.0 - a.0, p.1 - a.1), Two(b.0 - a.0, b.1 - a.1)); let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1)); if lu == 0. || lv == 0. || rad <= 0. { return vec![Step::Line(a)] } let cos = ((u.0 * v.0 + u.1 * v.1) / (lu * lv)).clamp(-1., 1.); let h = cos.acos() / 2.; if h.sin() < 1e-6 || h.cos() < 1e-6 { return vec![Step::Line(a)] } let d = rad / h.tan(); let (s, e) = (Two(a.0 + u.0 / lu * d, a.1 + u.1 / lu * d), Two(a.0 + v.0 / lv * d, a.1 + v.1 / lv * d)); let k = 4. / 3. * ((std::f64::consts::PI - 2. * h) / 4.).tan() * rad / d; let m = |q: Two| Two(q.0 + (a.0 - q.0) * k, q.1 + (a.1 - q.1) * k); vec![Step::Line(s), Step::Cube(m(s), m(e), e)] }
extern "sysv64" fn get_turn(c: Id) -> Turn { cx(c).s.turn }
extern "sysv64" fn clip_box(c: Id) -> Rect { let c = cx(c); c.s.turn.back().rect(r(0., 0., c.px.width() as f64, c.px.height() as f64)) }
extern "sysv64" fn bm_new(d: usize, w: usize, h: usize, _: usize, row: usize, sp: Id, info: u32) -> Id { if w == 0 || h == 0 || w > 16384 || h > 16384 { return 0 } let mut c = Canvas::new(w as u32, h as u32, 1.); c.data = d; c.form = if info & 31 == 7 { 3 } else if sp != 0 && *own::<usize>(sp) == 1 { 2 } else if info >> 12 & 7 == 2 { 1 } else { 0 }; c.row = if row == 0 { w * if c.form > 1 { 1 } else { 4 } } else { row }; c.solid = matches!(info & 31, 0 | 5 | 6) && c.form < 2; c.fetch(); put("__CGContext", c) }
extern "sysv64" fn bm_image(c: Id) -> Id { cx(c).fetch_all(); put("__CGImage", Pic(Some(cx(c).px.clone()))) }
extern "sysv64" fn bm_data(c: Id) -> usize { let c = cx(c); if c.data != 0 { c.data } else if c.form == 0 { c.px.data().as_ptr() as usize } else { let mut o = std::mem::take(&mut c.own); o.resize(c.row * c.px.height() as usize, 0); c.pour(o.as_mut_ptr(), c.row); c.own = o; c.own.as_ptr() as usize } }
extern "sysv64" fn bm_w(c: Id) -> usize { cx(c).px.width() as usize } extern "sysv64" fn bm_h(c: Id) -> usize { cx(c).px.height() as usize } extern "sysv64" fn bm_row(c: Id) -> usize { let c = cx(c); if c.row != 0 { c.row } else { c.px.width() as usize * 4 } }
extern "sysv64" fn i_new(w: usize, h: usize, _: usize, bits: usize, row: usize, _: Id, info: u32, d: Id, _: usize, _: bool, _: i32) -> Id { picture(w, h, bits, row, info, own::<Vec<u8>>(d)).map_or(0, |p| put("__CGImage", Pic(Some(p)))) }
extern "sysv64" fn i_png(d: Id, _: usize, _: bool, _: i32) -> Id { sk::Pixmap::decode_png(own::<Vec<u8>>(d)).map_or(0, |p| put("__CGImage", Pic(Some(p)))) }
extern "sysv64" fn i_w(i: Id) -> usize { if i == 0 { 0 } else { own::<Pic>(i).0.as_ref().map_or(0, |p| p.width() as usize) } } extern "sysv64" fn i_h(i: Id) -> usize { if i == 0 { 0 } else { own::<Pic>(i).0.as_ref().map_or(0, |p| p.height() as usize) } }
extern "sysv64" fn d_data(_: usize, p: *const u8, n: usize, _: usize) -> Id { put("NSData", unsafe { std::slice::from_raw_parts(p, n) }.to_vec()) }
extern "sysv64" fn d_cf(d: Id) -> Id { retain(d) } extern "sysv64" fn d_url(u: Id) -> Id { std::fs::read(crate::path::host(&crate::system::url_file(u))).map_or(0, |b| put("NSData", b)) }
extern "sysv64" fn hold(o: Id) -> Id { retain(o) } extern "sysv64" fn drop_(o: Id) { release(o) }
extern "sysv64" fn k_rgb(r: f64, g: f64, b: f64, a: f64) -> Id { cg_color([r, g, b, a]) } extern "sysv64" fn k_gray(g: f64, a: f64) -> Id { cg_color([g, g, g, a]) }
extern "sysv64" fn k_new(s: Id, v: *const f64) -> Id { unsafe { if s != 0 && *own::<usize>(s) == 1 { k_gray(*v, *v.add(1)) } else { cg_color([*v, *v.add(1), *v.add(2), *v.add(3)]) } } }
extern "sysv64" fn k_alpha(c: Id) -> f64 { tint(c)[3] } extern "sysv64" fn k_parts(c: Id) -> usize { own::<Rgba>(c).as_ptr() as usize } extern "sysv64" fn k_count(_: Id) -> usize { 4 } extern "sysv64" fn k_with(c: Id, a: f64) -> Id { let t = tint(c); cg_color([t[0], t[1], t[2], a]) } extern "sysv64" fn k_const(n: Id) -> Id { let t = text(n); autorelease(cg_color(if t.contains("White") { [1.; 4] } else if t.contains("Clear") { [0.; 4] } else { [0., 0., 0., 1.] })) }
fn space(n: usize) -> Id { static S: [OnceLock<Id>; 2] = [OnceLock::new(), OnceLock::new()]; retain(*S[n & 1].get_or_init(|| put("__CGColorSpace", n))) }
extern "sysv64" fn sp_rgb() -> Id { space(0) } extern "sysv64" fn sp_gray() -> Id { space(1) } extern "sysv64" fn sp_model(s: Id) -> i32 { if *own::<usize>(s) == 1 { 0 } else { 1 } }
extern "sysv64" fn g_parts(s: Id, v: *const f64, at: *const f64, n: usize) -> Id { let gray = s != 0 && *own::<usize>(s) == 1; let w = if gray { 2 } else { 4 }; unsafe { put("__CGGradient", (0..n).map(|i| { let p = v.add(i * w); (if at.is_null() { i as f64 / (n.max(2) - 1) as f64 } else { *at.add(i) }, if gray { [*p, *p, *p, *p.add(1)] } else { [*p, *p.add(1), *p.add(2), *p.add(3)] }) }).collect::<Blend>()) } }
extern "sysv64" fn g_colors(_: Id, a: Id, at: *const f64) -> Id { let v = items(a); let n = v.len(); put("__CGGradient", v.into_iter().enumerate().map(|(i, c)| (if at.is_null() { i as f64 / (n.max(2) - 1) as f64 } else { unsafe { *at.add(i) } }, tint(c))).collect::<Blend>()) }
fn pv<'a>(p: Id) -> &'a mut Vec<Step> { own(p) }
unsafe fn by(t: *const Turn) -> Turn { if t.is_null() { STILL } else { unsafe { *t } } }
extern "sysv64" fn q_new() -> Id { new("__CGPath") } extern "sysv64" fn q_copy(p: Id) -> Id { put("__CGPath", pv(p).clone()) } extern "sysv64" fn q_move(p: Id, t: *const Turn, x: f64, y: f64) { pv(p).push(Step::To(unsafe { by(t) }.at(Two(x, y)))) } extern "sysv64" fn q_line(p: Id, t: *const Turn, x: f64, y: f64) { pv(p).push(Step::Line(unsafe { by(t) }.at(Two(x, y)))) }
extern "sysv64" fn q_cube(p: Id, t: *const Turn, a: f64, b: f64, c: f64, d: f64, x: f64, y: f64) { let t = unsafe { by(t) }; pv(p).push(Step::Cube(t.at(Two(a, b)), t.at(Two(c, d)), t.at(Two(x, y)))) } extern "sysv64" fn q_quad(p: Id, t: *const Turn, a: f64, b: f64, x: f64, y: f64) { let t = unsafe { by(t) }; pv(p).push(Step::Quad(t.at(Two(a, b)), t.at(Two(x, y)))) } extern "sysv64" fn q_shut(p: Id) { pv(p).push(Step::Shut) }
extern "sysv64" fn q_rect(p: Id, t: *const Turn, q: Rect) { pv(p).extend(moved(&rect_steps(q), unsafe { by(t) })) } extern "sysv64" fn q_oval(p: Id, t: *const Turn, q: Rect) { pv(p).extend(moved(&oval_steps(q), unsafe { by(t) })) } extern "sysv64" fn q_round(p: Id, t: *const Turn, q: Rect, a: f64, b: f64) { pv(p).extend(moved(&round_steps(q, a, b), unsafe { by(t) })) } extern "sysv64" fn q_arc(p: Id, t: *const Turn, x: f64, y: f64, rad: f64, a: f64, b: f64, cw: bool) { pv(p).extend(moved(&arc_steps(Two(x, y), rad, a, b, cw), unsafe { by(t) })) } extern "sysv64" fn q_add(p: Id, t: *const Turn, o: Id) { let v = moved(pv(o), unsafe { by(t) }); pv(p).extend(v) }
extern "sysv64" fn q_make_rect(q: Rect, t: *const Turn) -> Id { let p = q_new(); q_rect(p, t, q); p } extern "sysv64" fn q_make_oval(q: Rect, t: *const Turn) -> Id { let p = q_new(); q_oval(p, t, q); p } extern "sysv64" fn q_make_round(q: Rect, a: f64, b: f64, t: *const Turn) -> Id { let p = q_new(); q_round(p, t, q, a, b); p } extern "sysv64" fn q_box(p: Id) -> Rect { bounds(pv(p)) } extern "sysv64" fn q_empty(p: Id) -> bool { pv(p).is_empty() } extern "sysv64" fn q_end(p: Id) -> Two { end(pv(p)).unwrap_or_default() }
extern "sysv64" fn t_shift(t: Turn, x: f64, y: f64) -> Turn { Turn(1., 0., 0., 1., x, y).then(t) } extern "sysv64" fn t_scale(t: Turn, x: f64, y: f64) -> Turn { Turn(x, 0., 0., y, 0., 0.).then(t) } extern "sysv64" fn t_rot(t: Turn, a: f64) -> Turn { Turn(a.cos(), a.sin(), -a.sin(), a.cos(), 0., 0.).then(t) } extern "sysv64" fn t_mshift(x: f64, y: f64) -> Turn { Turn(1., 0., 0., 1., x, y) } extern "sysv64" fn t_mscale(x: f64, y: f64) -> Turn { Turn(x, 0., 0., y, 0., 0.) } extern "sysv64" fn t_mrot(a: f64) -> Turn { Turn(a.cos(), a.sin(), -a.sin(), a.cos(), 0., 0.) } extern "sysv64" fn t_mul(a: Turn, b: Turn) -> Turn { a.then(b) } extern "sysv64" fn t_inv(a: Turn) -> Turn { a.back() } extern "sysv64" fn t_point(x: f64, y: f64, t: Turn) -> Two { t.at(Two(x, y)) } extern "sysv64" fn t_rect(q: Rect, t: Turn) -> Rect { t.rect(q) } extern "sysv64" fn t_still(t: Turn) -> bool { t == STILL }
pub fn font(o: Id) -> Font { if is(o, "NSFont") { own::<Font>(o).clone() } else { Font::default() } }
extern "sysv64" fn none() -> usize { 0 }
pub fn all() -> Vec<T> { let _: Option<S> = None; vec![table! {
    "_CGContextSaveGState" => save, "_CGContextRestoreGState" => restore, "_CGContextTranslateCTM" => shift, "_CGContextScaleCTM" => scale, "_CGContextRotateCTM" => rotate, "_CGContextConcatCTM" => concat, "_CGContextGetCTM" => get_turn, "_CGContextGetClipBoundingBox" => clip_box, "_CGContextBeginPath" => p_begin, "_CGContextMoveToPoint" => p_move, "_CGContextAddLineToPoint" => p_line, "_CGContextAddCurveToPoint" => p_cube, "_CGContextAddQuadCurveToPoint" => p_quad, "_CGContextAddRect" => p_rect, "_CGContextAddEllipseInRect" => p_oval, "_CGContextAddArc" => p_arc, "_CGContextAddArcToPoint" => p_arcto, "_CGContextAddPath" => p_add, "_CGContextClosePath" => p_shut, "_CGContextFillPath" => fill, "_CGContextEOFillPath" => fill_eo, "_CGContextStrokePath" => stroke, "_CGContextDrawPath" => draw, "_CGContextClip" => clip, "_CGContextEOClip" => clip_eo, "_CGContextClipToRect" => clip_rect, "_CGContextFillRect" => f_rect, "_CGContextStrokeRect" => s_rect, "_CGContextStrokeRectWithWidth" => s_rectw, "_CGContextClearRect" => z_rect, "_CGContextFillEllipseInRect" => f_oval, "_CGContextStrokeEllipseInRect" => s_oval,
    "_CGContextSetFillColorWithColor" => f_color, "_CGContextSetStrokeColorWithColor" => s_color, "_CGContextSetRGBFillColor" => f_rgb, "_CGContextSetRGBStrokeColor" => s_rgb, "_CGContextSetGrayFillColor" => f_gray, "_CGContextSetGrayStrokeColor" => s_gray, "_CGContextSetLineWidth" => l_width, "_CGContextSetLineCap" => l_cap, "_CGContextSetLineJoin" => l_join, "_CGContextSetLineDash" => l_dash, "_CGContextSetAlpha" => alpha, "_CGContextSetBlendMode" => blend, "_CGContextSetShadow" => shadow, "_CGContextSetShadowWithColor" => shadow_c, "_CGContextDrawImage" => image, "_CGContextDrawLinearGradient" => linear, "_CGContextDrawRadialGradient" => radial, "_CGContextFlush" => flush, "_CGContextSynchronize" => flush, "_CGContextSetShouldAntialias" => nothing, "_CGContextSetAllowsAntialiasing" => nothing, "_CGContextSetInterpolationQuality" => nothing, "_CGContextSetShouldSmoothFonts" => nothing, "_CGContextSetMiterLimit" => nothing, "_CGContextSetFillColorSpace" => nothing, "_CGContextSetStrokeColorSpace" => nothing, "_CGContextSetTextDrawingMode" => nothing, "_CGContextSetFlatness" => nothing, "_CGContextSetTextMatrix" => t_turn, "_CGContextSetTextPosition" => t_at, "_CGContextRetain" => hold, "_CGContextRelease" => drop_,
    "_CGBitmapContextCreate" => bm_new, "_CGBitmapContextCreateImage" => bm_image, "_CGBitmapContextGetData" => bm_data, "_CGBitmapContextGetWidth" => bm_w, "_CGBitmapContextGetHeight" => bm_h, "_CGBitmapContextGetBytesPerRow" => bm_row, "_CGImageCreate" => i_new, "_CGImageCreateWithPNGDataProvider" => i_png, "_CGImageGetWidth" => i_w, "_CGImageGetHeight" => i_h, "_CGImageRetain" => hold, "_CGImageRelease" => drop_, "_CGDataProviderCreateWithData" => d_data, "_CGDataProviderCreateWithCFData" => d_cf, "_CGDataProviderCreateWithURL" => d_url, "_CGDataProviderRelease" => drop_, "_CGDataProviderRetain" => hold,
    "_CGColorCreate" => k_new, "_CGColorCreateGenericRGB" => k_rgb, "_CGColorCreateSRGB" => k_rgb, "_CGColorCreateGenericGray" => k_gray, "_CGColorCreateCopyWithAlpha" => k_with, "_CGColorGetAlpha" => k_alpha, "_CGColorGetComponents" => k_parts, "_CGColorGetNumberOfComponents" => k_count, "_CGColorGetConstantColor" => k_const, "_CGColorRetain" => hold, "_CGColorRelease" => drop_, "_CGColorSpaceCreateDeviceRGB" => sp_rgb, "_CGColorSpaceCreateWithName" => sp_rgb, "_CGColorSpaceCreateDeviceGray" => sp_gray, "_CGColorSpaceGetModel" => sp_model, "_CGColorSpaceRetain" => hold, "_CGColorSpaceRelease" => drop_, "_CGGradientCreateWithColorComponents" => g_parts, "_CGGradientCreateWithColors" => g_colors, "_CGGradientRelease" => drop_,
    "_CGPathCreateMutable" => q_new, "_CGPathCreateCopy" => q_copy, "_CGPathCreateMutableCopy" => q_copy, "_CGPathMoveToPoint" => q_move, "_CGPathAddLineToPoint" => q_line, "_CGPathAddCurveToPoint" => q_cube, "_CGPathAddQuadCurveToPoint" => q_quad, "_CGPathCloseSubpath" => q_shut, "_CGPathAddRect" => q_rect, "_CGPathAddEllipseInRect" => q_oval, "_CGPathAddRoundedRect" => q_round, "_CGPathAddArc" => q_arc, "_CGPathAddPath" => q_add, "_CGPathCreateWithRect" => q_make_rect, "_CGPathCreateWithEllipseInRect" => q_make_oval, "_CGPathCreateWithRoundedRect" => q_make_round, "_CGPathGetBoundingBox" => q_box, "_CGPathGetPathBoundingBox" => q_box, "_CGPathIsEmpty" => q_empty, "_CGPathGetCurrentPoint" => q_end, "_CGPathRelease" => drop_, "_CGPathRetain" => hold,
    "_CGAffineTransformTranslate" => t_shift, "_CGAffineTransformScale" => t_scale, "_CGAffineTransformRotate" => t_rot, "_CGAffineTransformMakeTranslation" => t_mshift, "_CGAffineTransformMakeScale" => t_mscale, "_CGAffineTransformMakeRotation" => t_mrot, "_CGAffineTransformConcat" => t_mul, "_CGAffineTransformInvert" => t_inv, "_CGPointApplyAffineTransform" => t_point, "_CGRectApplyAffineTransform" => t_rect, "_CGAffineTransformIsIdentity" => t_still,
    "_CGFontRelease" => drop_, "_CGColorSpaceCreateICCBased" => none,
}] }
#[cfg(test)] mod clip_tests { use super::*;
    #[test] fn a_box_hides_like_a_mask() {
        let q = r(3., 4., 20., 12.); let shape = |c: &mut Canvas| { c.round(r(1., 1., 30., 10.), 4., [1., 0., 0., 1.]); c.rect(r(5., 6., 4., 4.), [0., 0., 1., 1.]); c.ring(r(2., 2., 25., 20.), 5., [0., 1., 0., 1.], 2.) };
        let mut a = Canvas::new(40, 30, 1.); a.clip_steps(&rect_steps(q), false); assert!(a.s.hard.is_some() && a.s.clip.is_none()); shape(&mut a);
        let mut b = Canvas::new(40, 30, 1.); let mut m = sk::Mask::new(40, 30).unwrap(); m.fill_path(&built(&rect_steps(q)).unwrap(), sk::FillRule::Winding, true, turn(b.s.turn)); b.s.clip = Some(Arc::new(m)); shape(&mut b);
        let far = a.px.data().iter().zip(b.px.data()).map(|(x, y)| x.abs_diff(*y)).max().unwrap(); assert!(far <= 2, "{far}"); assert!(a.px.data().iter().any(|x| *x > 0));
    }
}
