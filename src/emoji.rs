//! Emoji in the system's own colors: Segoe UI Emoji on Windows, Apple Color Emoji on a Mac. Nothing is shipped along.
use rustybuzz::ttf_parser::{self as ttf, colr};
use tiny_skia::*;

pub fn files() -> Vec<String> {
    if cfg!(target_os = "macos") {
        vec!["/System/Library/Fonts/Apple Color Emoji.ttc".into()]
    } else if cfg!(windows) {
        vec![std::env::var("WINDIR").unwrap_or_default() + "\\Fonts\\seguiemj.ttf"]
    } else {
        vec![std::env::var("SS_EMOJI_FONT").unwrap_or("/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf".into())]
    }
}
/// Characters that are pictures by themselves, without being asked to.
fn picture(c: char) -> bool {
    matches!(c as u32, 0x1f000..=0x1f0ff | 0x1f18e | 0x1f191..=0x1f19a | 0x1f1e6..=0x1f1ff | 0x1f201 | 0x1f21a | 0x1f22f | 0x1f232..=0x1f23a | 0x1f250..=0x1f251 | 0x1f300..=0x1faff
        | 0x231a..=0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd..=0x25fe | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa..=0x26ab | 0x26bd..=0x26be | 0x26c4..=0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2..=0x26f3 | 0x26f5 | 0x26fa | 0x26fd
        | 0x2705 | 0x270a..=0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b..=0x2b1c | 0x2b50 | 0x2b55)
}
/// Whether an emoji begins here. The sign after a character can turn a plain one into a picture.
pub fn begins(c: char, next: Option<char>) -> bool {
    next != Some('\u{fe0e}') && (picture(c) || next == Some('\u{fe0f}') && (c as u32 > 0xa8))
}
/// Whether this belongs to the emoji before it: skin tones, joiners, the second half of a flag.
pub fn goes_on(before: char, c: char) -> bool {
    before == '\u{200d}' || matches!(c as u32, 0x200d | 0xfe0f | 0x20e3 | 0x1f3fb..=0x1f3ff | 0xe0020..=0xe007f)
}
/// The characters of a text in pieces that belong together, so the back key takes away a whole emoji.
pub fn pieces(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut last = '\0';
    let mut flag = false;
    for c in s.chars() {
        let f = matches!(c as u32, 0x1f1e6..=0x1f1ff);
        if !out.is_empty() && (goes_on(last, c) || f && flag) {
            out.last_mut().unwrap().push(c);
            flag = false
        } else {
            out.push(c.into());
            flag = f
        }
        last = c
    }
    out
}
/// Only emoji, and how many: they are shown larger then.
pub fn only(s: &str) -> Option<usize> {
    let p = pieces(s.trim());
    let ok = !p.is_empty() && p.iter().all(|x| { let mut c = x.chars(); let a = c.next().unwrap(); a == ' ' || begins(a, c.next()) });
    ok.then(|| p.iter().filter(|x| *x != " ").count())
}

struct Lines(PathBuilder);
impl ttf::OutlineBuilder for Lines {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
struct Paint_<'f> {
    face: &'f ttf::Face<'f>,
    ts: Vec<Transform>,
    clips: Vec<Mask>,
    layers: Vec<(Pixmap, BlendMode)>,
    path: Option<Path>,
}
fn col(c: ttf::RgbaColor) -> Color {
    Color::from_rgba8(c.red, c.green, c.blue, c.alpha)
}
impl Paint_<'_> {
    fn at(&self) -> Transform {
        *self.ts.last().unwrap()
    }
    fn fill(&mut self, sh: Shader, t: Transform) {
        let mut p = Paint { shader: sh, anti_alias: true, ..Default::default() };
        let (px, _) = self.layers.last_mut().unwrap();
        let m = self.clips.last();
        match self.path.take() {
            Some(l) => px.fill_path(&l, &p, FillRule::Winding, t, m),
            None => {
                p.shader.transform(t);
                let r = Rect::from_xywh(0., 0., px.width() as f32, px.height() as f32).unwrap();
                px.fill_rect(r, &p, Transform::identity(), m)
            }
        }
    }
    fn cut(&mut self, p: Path) {
        let t = self.at();
        let (w, h) = { let l = &self.layers[0].0; (l.width(), l.height()) };
        let m = match self.clips.last() {
            Some(m) => {
                let mut m = m.clone();
                m.intersect_path(&p, FillRule::Winding, true, t);
                m
            }
            None => {
                let mut m = Mask::new(w, h).unwrap();
                m.fill_path(&p, FillRule::Winding, true, t);
                m
            }
        };
        self.clips.push(m)
    }
}
fn spread(e: colr::GradientExtend) -> SpreadMode {
    match e {
        colr::GradientExtend::Pad => SpreadMode::Pad,
        colr::GradientExtend::Repeat => SpreadMode::Repeat,
        colr::GradientExtend::Reflect => SpreadMode::Reflect,
    }
}
fn stops(i: impl Iterator<Item = colr::ColorStop>) -> Vec<GradientStop> {
    let mut v: Vec<_> = i.collect();
    v.sort_by(|a, b| a.stop_offset.total_cmp(&b.stop_offset));
    v.into_iter().map(|s| GradientStop::new(s.stop_offset, col(s.color))).collect()
}
impl<'a> colr::Painter<'a> for Paint_<'_> {
    fn outline_glyph(&mut self, g: ttf::GlyphId) {
        let mut b = Lines(PathBuilder::new());
        self.path = self.face.outline_glyph(g, &mut b).and_then(|_| b.0.finish())
    }
    fn paint(&mut self, p: colr::Paint<'a>) {
        let t = self.at();
        let one = Transform::identity();
        let sh = match &p {
            colr::Paint::Solid(c) => Some(Shader::SolidColor(col(*c))),
            colr::Paint::LinearGradient(g) => {
                // the third point turns the lines of equal color; what counts is the way across them
                let (dx, dy) = (g.x2 - g.x0, g.y2 - g.y0);
                let (ax, ay) = (g.x1 - g.x0, g.y1 - g.y0);
                let (nx, ny) = (dy, -dx);
                let k = (ax * nx + ay * ny) / (nx * nx + ny * ny).max(1e-6);
                LinearGradient::new(Point::from_xy(g.x0, g.y0), Point::from_xy(g.x0 + nx * k, g.y0 + ny * k), stops(g.stops(0, &[])), spread(g.extend), one)
            }
            colr::Paint::RadialGradient(g) => RadialGradient::new(Point::from_xy(g.x0, g.y0), Point::from_xy(g.x1, g.y1), g.r1.max(0.01), stops(g.stops(0, &[])), spread(g.extend), one),
            colr::Paint::SweepGradient(g) => stops(g.stops(0, &[])).first().map(|_| {
                let l: Vec<ttf::RgbaColor> = g.stops(0, &[]).map(|s| s.color).collect();
                let n = l.len() as u32;
                let m = |f: fn(&ttf::RgbaColor) -> u8| (l.iter().map(|c| f(c) as u32).sum::<u32>() / n) as u8;
                Shader::SolidColor(Color::from_rgba8(m(|c| c.red), m(|c| c.green), m(|c| c.blue), m(|c| c.alpha)))
            }),
        };
        match sh {
            Some(s) => self.fill(s, t),
            None => self.path = None,
        }
    }
    fn push_clip(&mut self) {
        match self.path.take().or_else(|| Some(PathBuilder::from_rect(Rect::from_xywh(0., 0., 0.01, 0.01)?))) {
            Some(p) => self.cut(p),
            None => {}
        }
    }
    fn push_clip_box(&mut self, b: colr::ClipBox) {
        let r = Rect::from_ltrb(b.x_min, b.y_min, b.x_max, b.y_max).or(Rect::from_xywh(0., 0., 0.01, 0.01)).unwrap();
        self.cut(PathBuilder::from_rect(r))
    }
    fn pop_clip(&mut self) {
        self.clips.pop();
    }
    fn push_layer(&mut self, m: colr::CompositeMode) {
        use colr::CompositeMode as C;
        let b = match m {
            C::Clear => BlendMode::Clear,
            C::Source => BlendMode::Source,
            C::Destination => BlendMode::Destination,
            C::SourceOver => BlendMode::SourceOver,
            C::DestinationOver => BlendMode::DestinationOver,
            C::SourceIn => BlendMode::SourceIn,
            C::DestinationIn => BlendMode::DestinationIn,
            C::SourceOut => BlendMode::SourceOut,
            C::DestinationOut => BlendMode::DestinationOut,
            C::SourceAtop => BlendMode::SourceAtop,
            C::DestinationAtop => BlendMode::DestinationAtop,
            C::Xor => BlendMode::Xor,
            C::Plus => BlendMode::Plus,
            C::Screen => BlendMode::Screen,
            C::Overlay => BlendMode::Overlay,
            C::Darken => BlendMode::Darken,
            C::Lighten => BlendMode::Lighten,
            C::ColorDodge => BlendMode::ColorDodge,
            C::ColorBurn => BlendMode::ColorBurn,
            C::HardLight => BlendMode::HardLight,
            C::SoftLight => BlendMode::SoftLight,
            C::Difference => BlendMode::Difference,
            C::Exclusion => BlendMode::Exclusion,
            C::Multiply => BlendMode::Multiply,
            C::Hue => BlendMode::Hue,
            C::Saturation => BlendMode::Saturation,
            C::Color => BlendMode::Color,
            C::Luminosity => BlendMode::Luminosity,
        };
        let (w, h) = { let l = &self.layers[0].0; (l.width(), l.height()) };
        self.layers.push((Pixmap::new(w, h).unwrap(), b))
    }
    fn pop_layer(&mut self) {
        if self.layers.len() < 2 {
            return;
        }
        let (p, b) = self.layers.pop().unwrap();
        self.layers.last_mut().unwrap().0.draw_pixmap(0, 0, p.as_ref(), &PixmapPaint { blend_mode: b, ..Default::default() }, Transform::identity(), None)
    }
    fn push_transform(&mut self, t: ttf::Transform) {
        let n = self.at().pre_concat(Transform::from_row(t.a, t.b, t.c, t.d, t.e, t.f));
        self.ts.push(n)
    }
    fn pop_transform(&mut self) {
        if self.ts.len() > 1 {
            self.ts.pop();
        }
    }
}
/// One emoji at `px` pixels per em: the picture, and where it goes from the pen on the baseline.
pub fn draw(f: &ttf::Face, g: u16, px: f32) -> Option<(Pixmap, i32, i32)> {
    let id = ttf::GlyphId(g);
    let up = f.units_per_em() as f32;
    if f.is_color_glyph(id) {
        let n = (px * 1.7).ceil().max(4.) as u32;
        let (ox, oy) = ((px * 0.15).round(), (px * 1.3).round());
        let k = px / up;
        let mut p = Paint_ { face: f, ts: vec![Transform::from_row(k, 0., 0., -k, ox, oy)], clips: vec![], layers: vec![(Pixmap::new(n, n)?, BlendMode::SourceOver)], path: None };
        f.paint_color_glyph(id, 0, ttf::RgbaColor::new(40, 40, 44, 255), &mut p)?;
        while p.layers.len() > 1 {
            colr::Painter::pop_layer(&mut p)
        }
        return Some((p.layers.pop()?.0, -ox as i32, -oy as i32));
    }
    let im = f.glyph_raster_image(id, (px * 1.2) as u16)?;
    if im.format != ttf::RasterImageFormat::PNG {
        return None;
    }
    let big = Pixmap::decode_png(im.data).ok()?;
    let k = px / im.pixels_per_em as f32;
    let (w, h) = ((big.width() as f32 * k).round().max(1.) as u32, (big.height() as f32 * k).round().max(1.) as u32);
    let small = shrink(big, w, h)?;
    Some((small, (im.x as f32 * k).round() as i32, (-(im.y as f32) * k).round() as i32 - h as i32))
}
fn shrink(mut p: Pixmap, w: u32, h: u32) -> Option<Pixmap> {
    while p.width() >= w * 2 && p.height() >= h * 2 {
        p = crate::gfx::halve(&p)
    }
    let mut o = Pixmap::new(w, h)?;
    o.draw_pixmap(0, 0, p.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, Transform::from_scale(w as f32 / p.width() as f32, h as f32 / p.height() as f32), None);
    Some(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_emoji_belong_together() {
        assert_eq!(pieces("a👋🏽b").len(), 3);
        assert_eq!(pieces("👨‍👩‍👧🇩🇪🇺🇸❤️").len(), 4);
        assert_eq!((only("😀 😀"), only("😀 hi"), only("❤️"), only("12"), only("")), (Some(2), None, Some(1), None, None));
        assert!(!begins('©', None) && !begins('1', Some('\u{fe0f}')) && !begins('★', None));
    }
    #[test]
    fn drawn_in_color() {
        use crate::gfx::*;
        let mut c = Canvas::new(700, 120, 2.);
        c.rect(r(0., 0., 350., 60.), Col::WHITE);
        c.text(r(10., 6., 330., 24.), "Hey 👋🏽 family 👨‍👩‍👧 flags 🇩🇪🇺🇸 heart ❤️ ok ✅ ★ ©", F(15., REG), rgb(0x222222), Al::L);
        c.text(r(10., 30., 330., 28.), "😀😂🥰🎉🔥👍", F(24., REG), rgb(0x222222), Al::L);
        if std::path::Path::new(&files()[0]).exists() {
            let n = c.px.pixels().iter().filter(|p| p.red() > 200 && p.blue() < 90).count();
            assert!(n > 300, "{n}")
        }
        if let Ok(p) = std::env::var("SS_EMOJI") {
            c.px.save_png(p).unwrap()
        }
    }
}
