//! Words whose parts look different: where each part goes, and painting them. Also outlines and dashes of paths.
use crate::appkit::inner::*;
use crate::appkit::{looks, now_cx};
use crate::{base::*, geo::*, gfx::{Font, Rgba, Step}, m, objc::*, table, words::cut, c::T};
struct Bit { t: String, f: Font, c: Rgba, x: f64, w: f64, under: bool, strike: bool }
#[derive(Default)] struct Row { bits: Vec<Bit>, w: f64, up: f64, down: f64 }
impl Row { fn h(&self) -> f64 { self.up + self.down } fn push(&mut self, mut b: Bit) { b.x = self.w; self.w += b.w; self.up = self.up.max(b.f.rise()); self.down = self.down.max(b.f.line() - b.f.rise()); self.bits.push(b) } fn ink(&self) -> f64 { let mut w = self.w; for b in self.bits.iter().rev() { let t = b.t.trim_end(); w -= b.w - b.f.width(t); if !t.is_empty() { break } } w } }
fn rows(s: Id, wide: f64) -> Vec<Row> {
    let a = own::<Attr>(s); let mut o = vec![Row::default()]; let all = crate::words::units(&a.s); let runs: Vec<(usize, usize, Id)> = if a.runs.is_empty() { vec![(0, all, 0)] } else { a.runs.clone() };
    let mut last = None;
    for (at, n, d) in runs {
        let (f, c) = looks(d); let (under, strike) = (look(d, "NSUnderline") != 0, look(d, "NSStrikethrough") != 0); let t = cut(&a.s, Range { at, n }).to_string(); last = Some(f.clone());
        for (i, part) in t.split('\n').enumerate() {
            if i > 0 { if o.last().unwrap().bits.is_empty() { let r = o.last_mut().unwrap(); r.up = f.rise(); r.down = f.line() - f.rise() } o.push(Row::default()) }
            for w in part.split_inclusive(' ') {
                let k = f.width(w); let bare = f.width(w.trim_end()); let r = o.last().unwrap(); if r.w > 0. && r.w + bare > wide + 0.5 { o.push(Row::default()) }
                let mut w = w.to_string(); let mut k = k; // a word longer than a whole line is cut where it has to be
                while bare > wide + 0.5 && f.width(&w) > wide + 0.5 && w.chars().count() > 1 { let mut n = w.len(); while n > 0 && f.width(&w[..n]) > wide { n -= 1; while !w.is_char_boundary(n) { n -= 1 } } let n = if n == 0 { w.chars().next().unwrap().len_utf8() } else { n }; let head = w[..n].to_string(); let z = f.width(&head); o.last_mut().unwrap().push(Bit { t: head, f: f.clone(), c, x: 0., w: z, under, strike }); o.push(Row::default()); w = w[n..].to_string(); k = f.width(&w) }
                let r = o.last_mut().unwrap(); match r.bits.last_mut() { Some(b) if b.f.size == f.size && b.f.weight == f.weight && b.f.slant == f.slant && b.f.family == f.family && b.c == c && b.under == under && b.strike == strike => { b.t.push_str(&w); let z = f.width(&b.t); r.w += z - b.w; b.w = z } _ => r.push(Bit { t: w, f: f.clone(), c, x: 0., w: k, under, strike }) }
            }
        }
    }
    if let Some(r) = o.last_mut() && r.bits.is_empty() { let f = last.unwrap_or(Font::of(12., 0.)); r.up = f.rise(); r.down = f.line() - f.rise() }
    o
}
fn space(s: Id) -> f64 { let d = own::<Attr>(s).runs.first().map_or(0, |r| r.2); let p = look(d, "NSParagraphStyle"); if p == 0 { 0. } else { let n = get_assoc(p, 63); if n == 0 { 0. } else { num_of(n) } } }
fn num_of(n: Id) -> f64 { own::<Num>(n).f() }
pub fn size(s: Id, wide: f64, one: bool) -> Two { let w = if wide > 0. && wide < 1e6 && !one { wide } else { 1e9 }; let l = rows(s, w); let g = space(s); Two(l.iter().map(|r| r.ink()).fold(0., f64::max).ceil(), (l.iter().map(|r| r.h()).sum::<f64>() + g * (l.len() - 1) as f64).ceil()) }
/// `short` ends what doesn't fit with three points.
pub fn paint(s: Id, q: Rect, short: bool) {
    let c = now_cx(); let down = c.s.turn.3 > 0.; let g = space(s); let d = own::<Attr>(s).runs.first().map_or(0, |r| r.2); let p = look(d, "NSParagraphStyle"); let al = if p != 0 { *own::<i64>(p) } else { 4 };
    let mut l = rows(s, q.w.max(1.)); let mut h = 0.; let mut n = 0; for r in &l { if n > 0 && short && h + r.h() > q.h + 1.5 { break } h += r.h() + g; n += 1 }
    if short && (n < l.len()) { let rest: Vec<Row> = l.drain(n..).collect(); let r = l.last_mut().unwrap(); for b in rest.into_iter().flat_map(|r| r.bits) { r.push(b); if r.w > q.w * 2. { break } } loop { let many = r.bits.len() > 1; let Some(b) = r.bits.last_mut() else { break }; let dots = b.f.width("…"); let room = q.w - b.x - dots; if room <= 0. && many { r.bits.pop(); continue } while !b.t.is_empty() && b.f.width(b.t.trim_end()) > room { b.t.pop(); } b.t = format!("{}…", b.t.trim_end()); b.w = b.f.width(&b.t); r.w = b.x + b.w; break } }
    let mut y = 0.;
    for r in &l {
        let x0 = match al { 1 => q.x + q.w - r.ink(), 2 => q.x + (q.w - r.ink()) / 2., _ => q.x }; let base = if down { q.y + y + r.up } else { q.y + q.h - y - r.up };
        for b in &r.bits { c.save(); if down { c.then(Turn(1., 0., 0., -1., 0., base * 2.)) } c.words(&b.t, &b.f, (x0 + b.x).round(), base.round(), b.c); c.restore(); let w = b.f.width(b.t.trim_end()); let k = if down { 1. } else { -1. }; if b.under { c.rect(r_(x0 + b.x, base + k * 1.5, w, 1.), b.c) } if b.strike { c.rect(r_(x0 + b.x, base - k * b.f.size * 0.3, w, 1.), b.c) } }
        y += r.h() + g;
    }
}
fn r_(x: f64, y: f64, w: f64, h: f64) -> Rect { Rect { x, y, w, h } }
fn each(s: Id, q: Range, mut go: impl FnMut(Id, Range) -> bool) { let a = own::<Attr>(s); let all = crate::words::units(&a.s); let end = (q.at + q.n).min(all); let mut at = q.at; for (b, n, d) in a.runs.clone() { let (lo, hi) = (b.max(at), (b + n).min(end)); if hi <= lo { continue } if lo > at && !go(0, Range { at, n: lo - at }) { return } if !go(d, Range { at: lo, n: hi - lo }) { return } at = hi } if at < end { go(0, Range { at, n: end - at }); } }

// ---- outlines
fn steps(p: Id) -> &'static mut Vec<Step> { own(p) }
fn back(p: &tiny_skia::Path) -> Vec<Step> { use tiny_skia::PathSegment::*; let t = |p: tiny_skia::Point| Two(p.x as f64, p.y as f64); p.segments().map(|s| match s { MoveTo(a) => Step::To(t(a)), LineTo(a) => Step::Line(t(a)), QuadTo(a, b) => Step::Quad(t(a), t(b)), CubicTo(a, b, c) => Step::Cube(t(a), t(b), t(c)), Close => Step::Shut }).collect() }
extern "sysv64" fn outline(p: Id, t: *const Turn, w: f64, cap: i32, join: i32, lim: f64) -> Id {
    use tiny_skia::{LineCap, LineJoin, Stroke}; let Some(q) = crate::gfx::built(steps(p)) else { return put("__CGPath", Vec::<Step>::new()) };
    let s = Stroke { width: w.max(0.01) as f32, line_cap: match cap { 1 => LineCap::Round, 2 => LineCap::Square, _ => LineCap::Butt }, line_join: match join { 1 => LineJoin::Round, 2 => LineJoin::Bevel, _ => LineJoin::Miter }, miter_limit: lim.max(1.) as f32, dash: None };
    let v = q.stroke(&s, 4.).map_or(vec![], |p| back(&p)); put("__CGPath", if t.is_null() { v } else { crate::gfx::moved(&v, unsafe { *t }) })
}
extern "sysv64" fn path_now(c: Id) -> Id { put("__CGPath", crate::gfx::cx(c).path.clone()) }
extern "sysv64" fn path_line(c: Id) { let x = crate::gfx::cx(c); let (cap, join) = x.ends(); let p = put("__CGPath", std::mem::take(&mut x.path)); let o = outline(p, std::ptr::null(), x.s.width, cap, join, 10.); x.path = steps(o).clone(); release(p); release(o) }
extern "sysv64" fn dashed(p: Id, t: *const Turn, at: f64, l: *const f64, n: usize) -> Id { let Some(q) = crate::gfx::built(steps(p)) else { return put("__CGPath", Vec::<Step>::new()) }; let mut l: Vec<f32> = (0..n).map(|i| unsafe { *l.add(i) } as f32).collect(); if l.len() % 2 == 1 { let k = l.clone(); l.extend(k) } let v = tiny_skia::StrokeDash::new(l, at as f32).and_then(|d| q.dash(&d, 4.)).map_or_else(|| steps(p).clone(), |p| back(&p)); put("__CGPath", if t.is_null() { v } else { crate::gfx::moved(&v, unsafe { *t }) }) }
pub fn all() -> Vec<T> { vec![table! { "_CGPathCreateCopyByStrokingPath" => outline, "_CGContextCopyPath" => path_now, "_CGContextReplacePathWithStrokedPath" => path_line, "_CGPathCreateCopyByDashingPath" => dashed }] }

pub fn begin() {
    let call_at = |b: Id| -> usize { unsafe { *((b + 16) as *const usize) } }; let _ = call_at;
    extend("NSAttributedString", &[
        m!("size", |s| -> Two { size(s, 0., false) }), m!("drawAtPoint:", |s, x: f64, y: f64| -> () { let z = size(s, 0., false); paint(s, r_(x, y, z.0 + 2., z.1), false) }), m!("drawInRect:", |s, q: Rect| -> () { paint(s, q, false) }),
        m!("drawWithRect:options:", |s, q: Rect, o: u64| -> () { if o & 1 == 0 { let z = size(s, 0., true); paint(s, r_(q.x, q.y, z.0 + 2., z.1), false) } else { paint(s, q, o & 32 != 0) } }), m!("drawWithRect:options:context:", |s, q: Rect, o: u64, c: Id| -> () { paint(s, q, o & 32 != 0) }),
        m!("boundingRectWithSize:options:", |s, t: Two, o: u64| -> Rect { let z = size(s, t.0, o & 1 == 0); r_(0., 0., z.0, z.1) }), m!("boundingRectWithSize:options:context:", |s, t: Two, o: u64, c: Id| -> Rect { let z = size(s, t.0, o & 1 == 0); r_(0., 0., z.0, z.1) }),
        m!("enumerateAttributesInRange:options:usingBlock:", |s, q: Range, o: u64, b: Id| -> () { let f: extern "sysv64" fn(Id, Id, Range, *mut u8) = unsafe { std::mem::transmute(*((b + 16) as *const usize)) }; each(s, q, |d, r| { let d = if d == 0 { autorelease(new("NSDictionary")) } else { d }; let mut stop = 0u8; f(b, d, r, &mut stop); stop == 0 }) }),
        m!("enumerateAttribute:inRange:options:usingBlock:", |s, k: Id, q: Range, o: u64, b: Id| -> () { let f: extern "sysv64" fn(Id, Id, Range, *mut u8) = unsafe { std::mem::transmute(*((b + 16) as *const usize)) }; each(s, q, |d, r| { let v = if d == 0 { 0 } else { at(d, k) }; let mut stop = 0u8; f(b, v, r, &mut stop); stop == 0 }) }),
        m!("isEqualToAttributedString:", |s, o: Id| -> bool { o != 0 && same(s, o) }), m!("isEqual:", |s, o: Id| -> bool { is(o, "NSAttributedString") && same(s, o) }), m!("hash", |s| -> usize { own::<Attr>(s).s.bytes().fold(7usize, |h, b| h.wrapping_mul(31) ^ b as usize) }),
    ], &[]);
    extend("NSParagraphStyle", &[m!("setLineSpacing:", |s, a: f64| -> () { let n = num(Num::F(a)); set_assoc(s, 63, n, 1) }), m!("lineSpacing", |s| -> f64 { let n = get_assoc(s, 63); if n == 0 { 0. } else { num_of(n) } })], &[]);
}
fn same(a: Id, b: Id) -> bool { let (x, y) = (own::<Attr>(a), own::<Attr>(b)); x.s == y.s && x.runs.len() == y.runs.len() && x.runs.iter().zip(&y.runs).all(|(p, q)| p.0 == q.0 && p.1 == q.1 && (p.2 == q.2 || crate::msg![bool; p.2, "isEqual:", q.2 => Id])) }
