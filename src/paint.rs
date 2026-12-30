//! What Simple Paint paints on: frames made of layers, brushes, filling, going back, and files.
use std::path::Path;
use std::sync::Arc;
use tiny_skia::{Pixmap, PremultipliedColorU8};

pub type P = (f32, f32);
/// Left, top, right, bottom, in whole pixels.
pub type Box4 = (i32, i32, i32, i32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush {
    Pen,
    /// Soft at the edge
    Air,
    /// Shines through, and ends flat
    Marker,
    /// Grain, like on rough paper
    Pencil,
    Eraser,
}
#[derive(Clone)]
pub struct Layer {
    pub name: String,
    pub on: bool,
    pub see: f32,
    pub px: Arc<Pixmap>,
}
#[derive(Clone)]
pub struct Frame {
    pub layers: Vec<Layer>,
}
/// What a step changed, as it was before.
enum Step {
    Pixels { frame: usize, layer: usize, at: Box4, was: Pixmap },
    /// Layers or frames came, went or moved: all of them, sharing what didn't change
    All(Vec<Frame>, usize, usize),
}
pub struct Art {
    pub w: u32,
    pub h: u32,
    pub frames: Vec<Frame>,
    pub frame: usize,
    pub layer: usize,
    /// All layers of the frame together
    comp: Arc<Pixmap>,
    dirty: Option<Box4>,
    /// The stroke that is being painted: how much of each pixel it covers
    wet: Vec<u8>,
    wet_box: Option<Box4>,
    before: Option<Arc<Pixmap>>,
    last: Option<(P, f32)>,
    past: Vec<Step>,
    next: Vec<Step>,
    pub changed: bool,
}
fn clear(w: u32, h: u32) -> Arc<Pixmap> {
    Arc::new(Pixmap::new(w, h).unwrap())
}
fn join(a: Option<Box4>, b: Box4) -> Box4 {
    a.map_or(b, |a| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}
/// `c` over `d`, both multiplied by their alpha.
fn over(d: PremultipliedColorU8, c: [f32; 4]) -> PremultipliedColorU8 {
    let k = 1. - c[3];
    let f = |s: f32, d: u8| s * 255. + d as f32 * k + 0.5;
    let a = f(c[3], d.alpha()).min(255.) as u8;
    let g = |s: f32, d: u8| (f(s, d) as u8).min(a);
    PremultipliedColorU8::from_rgba(g(c[0], d.red()), g(c[1], d.green()), g(c[2], d.blue()), a).unwrap_or(d)
}
fn noise(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.
}
impl Art {
    pub fn new(w: u32, h: u32) -> Art {
        let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
        let mut paper = Pixmap::new(w, h).unwrap();
        paper.fill(tiny_skia::Color::WHITE);
        let f = Frame { layers: vec![Layer { name: "Paper".into(), on: true, see: 1., px: Arc::new(paper) }, Layer { name: "Layer 1".into(), on: true, see: 1., px: clear(w, h) }] };
        Art { w, h, frames: vec![f], frame: 0, layer: 1, comp: clear(w, h), dirty: Some((0, 0, w as i32, h as i32)), wet: vec![0; (w * h) as usize], wet_box: None, before: None, last: None, past: vec![], next: vec![], changed: false }
    }
    /// A picture to go on painting on.
    pub fn from(p: Pixmap) -> Art {
        let mut a = Art::new(p.width(), p.height());
        a.frames[0].layers[0] = Layer { name: "Picture".into(), on: true, see: 1., px: Arc::new(p) };
        a
    }
    /// The same painting again, for writing it on the side. What is painted is shared, not copied.
    pub fn twin(&self) -> Art {
        let mut a = Art::new(1, 1);
        (a.w, a.h, a.frames) = (self.w, self.h, self.frames.clone());
        a
    }
    fn all(&self) -> Box4 {
        (0, 0, self.w as i32, self.h as i32)
    }
    fn clip(&self, b: Box4) -> Option<Box4> {
        let c = (b.0.max(0), b.1.max(0), b.2.min(self.w as i32), b.3.min(self.h as i32));
        (c.0 < c.2 && c.1 < c.3).then_some(c)
    }
    pub fn now(&self) -> &Layer {
        &self.frames[self.frame].layers[self.layer]
    }
    /// The picture as it looks, brought up to date where something changed.
    pub fn view(&mut self) -> Arc<Pixmap> {
        if let Some(b) = self.dirty.take().and_then(|b| self.clip(b)) {
            let f = &self.frames[self.frame];
            mix(f, Arc::make_mut(&mut self.comp), b)
        }
        self.comp.clone()
    }
    pub fn touch(&mut self) {
        self.dirty = Some(self.all())
    }
    /// One frame as a picture of its own.
    pub fn flat(&self, n: usize) -> Pixmap {
        let mut p = Pixmap::new(self.w, self.h).unwrap();
        mix(&self.frames[n], &mut p, self.all());
        p
    }

    // ---------------------------------------------------------------- strokes

    pub fn begin(&mut self) {
        self.before = Some(self.now().px.clone());
        self.last = None;
        self.wet_box = None
    }
    /// Paints on to `p`. `size` is how wide, `see` how strong, 0 to 1.
    pub fn stroke(&mut self, p: P, brush: Brush, size: f32, col: [u8; 3], see: f32) {
        let Some(before) = self.before.clone() else { return };
        let rad = (size / 2.).max(0.5);
        let gap = (rad * if brush == Brush::Air { 0.25 } else { 0.18 }).max(0.5);
        let mut b: Option<Box4> = None;
        let (mut at, mut left) = match self.last {
            None => {
                b = Some(join(b, self.dab(p, brush, rad)));
                (p, 0.)
            }
            Some(l) => l,
        };
        let (dx, dy) = (p.0 - at.0, p.1 - at.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 0. {
            let (ux, uy) = (dx / len, dy / len);
            let from = at;
            let mut d = gap - left;
            while d <= len {
                b = Some(join(b, self.dab((from.0 + ux * d, from.1 + uy * d), brush, rad)));
                d += gap
            }
            left = len - (d - gap);
            at = p
        }
        self.last = Some((at, left));
        if let Some(b) = b.and_then(|b| self.clip(b)) {
            self.wet_box = Some(join(self.wet_box, b));
            self.lay(&before, b, brush == Brush::Eraser, col, see)
        }
    }
    /// One touch of the brush on the mask.
    fn dab(&mut self, c: P, brush: Brush, rad: f32) -> Box4 {
        let b = ((c.0 - rad - 1.).floor() as i32, (c.1 - rad - 1.).floor() as i32, (c.0 + rad + 2.).ceil() as i32, (c.1 + rad + 2.).ceil() as i32);
        let Some(q) = self.clip(b) else { return b };
        for y in q.1..q.3 {
            for x in q.0..q.2 {
                let (dx, dy) = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
                let d = (dx * dx + dy * dy).sqrt();
                let i = (y as u32 * self.w + x as u32) as usize;
                let was = self.wet[i] as f32 / 255.;
                let v = match brush {
                    Brush::Air => {
                        let t = (1. - d / rad).clamp(0., 1.);
                        was + (1. - was) * t * t * 0.16
                    }
                    Brush::Marker => was.max((rad - dx.abs().max(dy.abs() * 1.8) + 0.5).clamp(0., 1.)),
                    Brush::Pencil => was.max((rad - d + 0.5).clamp(0., 1.) * (0.25 + 0.75 * noise(x, y)).powf(1.4)),
                    _ => was.max((rad - d + 0.5).clamp(0., 1.)),
                };
                self.wet[i] = (v * 255. + 0.5) as u8
            }
        }
        b
    }
    /// The wet paint in `b` on the layer as it was before.
    fn lay(&mut self, before: &Pixmap, b: Box4, erase: bool, col: [u8; 3], see: f32) {
        let w = self.w as usize;
        let l = &mut self.frames[self.frame].layers[self.layer];
        let to = Arc::make_mut(&mut l.px).pixels_mut();
        let c = col.map(|v| v as f32 / 255.);
        for y in b.1 as usize..b.3 as usize {
            for i in y * w + b.0 as usize..y * w + b.2 as usize {
                let a = self.wet[i] as f32 / 255. * see;
                let d = before.pixels()[i];
                to[i] = if a <= 0. {
                    d
                } else if erase {
                    let f = |v: u8| (v as f32 * (1. - a) + 0.5) as u8;
                    PremultipliedColorU8::from_rgba(f(d.red()), f(d.green()), f(d.blue()), f(d.alpha())).unwrap_or(d)
                } else {
                    over(d, [c[0] * a, c[1] * a, c[2] * a, a])
                }
            }
        }
        self.dirty = Some(join(self.dirty, b))
    }
    pub fn end(&mut self) {
        let Some(before) = self.before.take() else { return };
        if let Some(b) = self.wet_box.take() {
            let w = self.w as usize;
            for y in b.1 as usize..b.3 as usize {
                self.wet[y * w + b.0 as usize..y * w + b.2 as usize].fill(0)
            }
            self.keep(&before, b)
        }
        self.last = None
    }
    /// A line, box or oval from one corner to the other, drawn anew while it is pulled.
    pub fn shape(&mut self, kind: u8, a: P, z: P, size: f32, fill: bool, col: [u8; 3], see: f32) {
        use tiny_skia::*;
        let Some(before) = self.before.clone() else { return };
        let old = self.wet_box.take();
        self.frames[self.frame].layers[self.layer].px = before.clone();
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.set_color_rgba8(col[0], col[1], col[2], (see * 255.) as u8);
        let (l, t, r, b) = (a.0.min(z.0), a.1.min(z.1), a.0.max(z.0), a.1.max(z.1));
        let path = match kind {
            0 => {
                let mut p = PathBuilder::new();
                p.move_to(a.0, a.1);
                p.line_to(z.0 + 0.01, z.1);
                p.finish()
            }
            1 => Rect::from_ltrb(l, t, r.max(l + 0.5), b.max(t + 0.5)).map(PathBuilder::from_rect),
            _ => Rect::from_ltrb(l, t, r.max(l + 0.5), b.max(t + 0.5)).and_then(PathBuilder::from_oval),
        };
        let px = Arc::make_mut(&mut self.frames[self.frame].layers[self.layer].px);
        if let Some(p) = path {
            if fill && kind > 0 {
                px.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None)
            } else {
                px.stroke_path(&p, &paint, &Stroke { width: size.max(0.5), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, Transform::identity(), None)
            }
        }
        let m = size + 3.;
        let b = self.clip(((l - m) as i32, (t - m) as i32, (r + m) as i32 + 1, (b + m) as i32 + 1));
        self.wet_box = b;
        if let Some(d) = match (b, old) { (Some(b), o) => Some(join(o, b)), (None, o) => o } {
            self.dirty = Some(join(self.dirty, d))
        }
    }
    /// Fills everything of about the same color that touches this point.
    pub fn fill(&mut self, p: P, col: [u8; 3], see: f32) {
        let (w, h) = (self.w as i32, self.h as i32);
        let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let v = self.view();
        let px = v.pixels();
        let want = px[(y * w + x) as usize];
        let near = |c: PremultipliedColorU8| {
            let d = |a: u8, b: u8| a.abs_diff(b) as u32;
            d(c.red(), want.red()) + d(c.green(), want.green()) + d(c.blue(), want.blue()) + d(c.alpha(), want.alpha()) <= 72
        };
        let mut on = vec![false; px.len()];
        let mut todo = vec![(x, y)];
        let mut b = (x, y, x + 1, y + 1);
        while let Some((x, y)) = todo.pop() {
            let row = (y * w) as usize;
            if on[row + x as usize] || !near(px[row + x as usize]) {
                continue;
            }
            let (mut l, mut r) = (x, x);
            while l > 0 && !on[row + l as usize - 1] && near(px[row + l as usize - 1]) { l -= 1 }
            while r < w - 1 && !on[row + r as usize + 1] && near(px[row + r as usize + 1]) { r += 1 }
            on[row + l as usize..=row + r as usize].fill(true);
            b = (b.0.min(l), b.1.min(y), b.2.max(r + 1), b.3.max(y + 1));
            for y2 in [y - 1, y + 1] {
                if y2 < 0 || y2 >= h {
                    continue;
                }
                let row = (y2 * w) as usize;
                let mut was = false;
                for x in l..=r {
                    let ok = !on[row + x as usize] && near(px[row + x as usize]);
                    if ok && !was { todo.push((x, y2)) }
                    was = ok
                }
            }
        }
        // one pixel further, under the soft edge of what stopped it
        let grown = |x: i32, y: i32| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| { let (x, y) = (x + d.0, y + d.1); x >= 0 && y >= 0 && x < w && y < h && on[(y * w + x) as usize] });
        let b = self.clip((b.0 - 1, b.1 - 1, b.2 + 1, b.3 + 1)).unwrap();
        let before = self.now().px.clone();
        let to = Arc::make_mut(&mut self.frames[self.frame].layers[self.layer].px).pixels_mut();
        let c = col.map(|v| v as f32 / 255. * see);
        for y in b.1..b.3 {
            for x in b.0..b.2 {
                if grown(x, y) {
                    let i = (y * w + x) as usize;
                    to[i] = over(to[i], [c[0], c[1], c[2], see])
                }
            }
        }
        self.dirty = Some(join(self.dirty, b));
        self.keep(&before, b)
    }
    pub fn color(&mut self, p: P) -> Option<[u8; 3]> {
        let (x, y) = (p.0.floor(), p.1.floor());
        if x < 0. || y < 0. {
            return None;
        }
        let c = self.view().pixel(x as u32, y as u32)?.demultiply();
        Some([c.red(), c.green(), c.blue()])
    }

    // ---------------------------------------------------------------- going back

    fn keep(&mut self, before: &Pixmap, b: Box4) {
        let (w, h) = ((b.2 - b.0) as u32, (b.3 - b.1) as u32);
        self.push(Step::Pixels { frame: self.frame, layer: self.layer, at: b, was: cut(before, b, w, h) })
    }
    fn push(&mut self, s: Step) {
        self.past.push(s);
        if self.past.len() > 80 {
            self.past.remove(0);
        }
        self.next.clear();
        self.changed = true
    }
    fn whole(&mut self) {
        let s = Step::All(self.frames.clone(), self.frame, self.layer);
        self.push(s)
    }
    fn turn(&mut self, s: Step) -> Step {
        match s {
            Step::Pixels { frame, layer, at, was } => {
                (self.frame, self.layer) = (frame, layer);
                let px = Arc::make_mut(&mut self.frames[frame].layers[layer].px);
                let now = cut(px, at, was.width(), was.height());
                let w = px.width() as usize;
                for (y, l) in was.pixels().chunks_exact(was.width() as usize).enumerate() {
                    let i = (at.1 as usize + y) * w + at.0 as usize;
                    px.pixels_mut()[i..i + l.len()].copy_from_slice(l)
                }
                self.touch();
                Step::Pixels { frame, layer, at, was: now }
            }
            Step::All(f, a, b) => {
                let now = Step::All(std::mem::replace(&mut self.frames, f), self.frame, self.layer);
                (self.frame, self.layer) = (a, b);
                self.touch();
                now
            }
        }
    }
    pub fn can(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.next.is_empty())
    }
    pub fn undo(&mut self) {
        if let Some(s) = self.past.pop() {
            let s = self.turn(s);
            self.next.push(s)
        }
    }
    pub fn redo(&mut self) {
        if let Some(s) = self.next.pop() {
            let s = self.turn(s);
            self.past.push(s)
        }
    }

    // ---------------------------------------------------------------- layers and frames

    pub fn go(&mut self, frame: usize) {
        self.frame = frame.min(self.frames.len() - 1);
        self.layer = self.layer.min(self.frames[self.frame].layers.len() - 1);
        self.touch()
    }
    pub fn add_layer(&mut self) {
        self.whole();
        let l = &mut self.frames[self.frame].layers;
        let name = (1..).map(|n| format!("Layer {n}")).find(|n| !l.iter().any(|x| x.name == *n)).unwrap();
        l.insert(self.layer + 1, Layer { name, on: true, see: 1., px: clear(self.w, self.h) });
        self.layer += 1;
        self.touch()
    }
    pub fn drop_layer(&mut self) {
        if self.frames[self.frame].layers.len() < 2 {
            return;
        }
        self.whole();
        self.frames[self.frame].layers.remove(self.layer);
        self.layer = self.layer.saturating_sub(1);
        self.touch()
    }
    pub fn move_layer(&mut self, up: bool) {
        let n = self.frames[self.frame].layers.len();
        let to = if up { self.layer + 1 } else { self.layer.wrapping_sub(1) };
        if to < n {
            self.whole();
            self.frames[self.frame].layers.swap(self.layer, to);
            self.layer = to;
            self.touch()
        }
    }
    /// A new picture after this one: the same again, or only the paper.
    pub fn add_frame(&mut self, same: bool) {
        if self.frames.len() >= 600 {
            return;
        }
        self.whole();
        let mut f = self.frames[self.frame].clone();
        if !same {
            for l in f.layers.iter_mut().skip(1) { l.px = clear(self.w, self.h) }
        }
        self.frames.insert(self.frame + 1, f);
        self.go(self.frame + 1)
    }
    pub fn drop_frame(&mut self) {
        if self.frames.len() > 1 {
            self.whole();
            self.frames.remove(self.frame);
            self.go(self.frame.saturating_sub(1))
        }
    }

    /// A small picture of a frame, or of one layer of it.
    pub fn small(&self, n: usize, layer: Option<usize>, w: u32, h: u32) -> Pixmap {
        let mut p = Pixmap::new(w.max(1), h.max(1)).unwrap();
        let f = &self.frames[n];
        let (kx, ky) = (self.w as f32 / p.width() as f32, self.h as f32 / p.height() as f32);
        let pw = p.width();
        for (i, d) in p.pixels_mut().iter_mut().enumerate() {
            let (x, y) = (i as u32 % pw, i as u32 / pw);
            // four points of each square, so that thin lines don't vanish
            let mut sum = [0u32; 4];
            for (a, b) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (sx, sy) = (((x as f32 + a) * kx) as u32, ((y as f32 + b) * ky) as u32);
                let at = (sy.min(self.h - 1) * self.w + sx.min(self.w - 1)) as usize;
                let mut c = PremultipliedColorU8::TRANSPARENT;
                for (j, l) in f.layers.iter().enumerate() {
                    if layer.map_or(l.on, |k| k == j) {
                        let s = l.px.pixels()[at];
                        let k = l.see / 255.;
                        c = over(c, [s.red() as f32 * k, s.green() as f32 * k, s.blue() as f32 * k, s.alpha() as f32 * k])
                    }
                }
                for (s, c) in sum.iter_mut().zip([c.red(), c.green(), c.blue(), c.alpha()]) { *s += c as u32 }
            }
            let [r, g, b, a] = sum.map(|v| (v / 4) as u8);
            *d = PremultipliedColorU8::from_rgba(r.min(a), g.min(a), b.min(a), a).unwrap()
        }
        p
    }
    /// Changes whenever this frame (or this layer of it) looks different.
    pub fn stamp(&self, n: usize, layer: Option<usize>) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for (j, l) in self.frames[n].layers.iter().enumerate().filter(|l| layer.is_none_or(|k| k == l.0)) {
            for v in [Arc::as_ptr(&l.px) as u64, l.see.to_bits() as u64, l.on as u64, j as u64] { h = (h ^ v).wrapping_mul(0x100_0000_01b3) }
        }
        h
    }
    /// Shows, hides or fades the layer.
    pub fn see(&mut self, on: bool, see: f32) {
        self.whole();
        let l = &mut self.frames[self.frame].layers[self.layer];
        (l.on, l.see) = (on, see);
        self.touch()
    }

    // ---------------------------------------------------------------- files

    /// The whole project in one file: a picture per layer, and what belongs to them.
    pub fn save(&self, to: &Path, fps: f32) -> Result<(), String> {
        use std::io::Write;
        let e = |e: &dyn std::fmt::Display| e.to_string();
        // one after the other, should two want to write the same
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let t = to.with_extension("tmp");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&t).map_err(|x| e(&x))?);
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        // what several frames share is kept once
        let mut kept: Vec<(*const Pixmap, usize)> = vec![];
        let mut fr = vec![];
        for f in &self.frames {
            let mut ls = vec![];
            for l in &f.layers {
                let k = Arc::as_ptr(&l.px);
                let n = match kept.iter().find(|x| x.0 == k) {
                    Some(x) => x.1,
                    None => {
                        let n = kept.len();
                        z.start_file(format!("{n}.png"), o).map_err(|x| e(&x))?;
                        z.write_all(&l.px.encode_png().map_err(|x| e(&x))?).map_err(|x| e(&x))?;
                        kept.push((k, n));
                        n
                    }
                };
                ls.push(serde_json::json!({ "name": l.name, "on": l.on, "see": l.see, "picture": n }))
            }
            fr.push(ls)
        }
        let k = 480. / self.w.max(self.h) as f32;
        z.start_file("look.png", o).map_err(|x| e(&x))?;
        z.write_all(&self.small(0, None, (self.w as f32 * k) as u32, (self.h as f32 * k) as u32).encode_png().map_err(|x| e(&x))?).map_err(|x| e(&x))?;
        z.start_file("art.json", o).map_err(|x| e(&x))?;
        z.write_all(serde_json::json!({ "version": 1, "width": self.w, "height": self.h, "fps": fps, "frames": fr }).to_string().as_bytes()).map_err(|x| e(&x))?;
        z.finish().map_err(|x| e(&x))?;
        std::fs::rename(&t, to).map_err(|x| e(&x))
    }
    /// Only the small picture of a project.
    pub fn look(p: &Path) -> Option<Pixmap> {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(p).ok()?)).ok()?;
        let mut v = vec![];
        z.by_name("look.png").ok()?.take(4 << 20).read_to_end(&mut v).ok()?;
        Pixmap::decode_png(&v).ok()
    }
    pub fn open(b: &[u8]) -> Result<(Art, f32), String> {
        use std::io::Read;
        const NO: &str = "This isn't a Simple Paint project, or it is damaged.";
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(|_| NO)?;
        let mut take = |n: &str, most: u64| -> Result<Vec<u8>, String> {
            let mut v = vec![];
            z.by_name(n).map_err(|_| NO)?.take(most).read_to_end(&mut v).map_err(|_| NO)?;
            Ok(v)
        };
        let j: serde_json::Value = serde_json::from_slice(&take("art.json", 8 << 20)?).map_err(|_| NO)?;
        let n = |k: &str| j[k].as_u64().filter(|v| (1..=8192).contains(v)).ok_or(NO);
        let mut a = Art::new(n("width")? as u32, n("height")? as u32);
        let mut had: std::collections::HashMap<u64, Arc<Pixmap>> = Default::default();
        let mut frames = vec![];
        for f in j["frames"].as_array().ok_or(NO)?.iter().take(600) {
            let mut layers = vec![];
            for l in f.as_array().ok_or(NO)?.iter().take(100) {
                let k = l["picture"].as_u64().ok_or(NO)?;
                let px = match had.get(&k) {
                    Some(p) => p.clone(),
                    None => {
                        let p = Pixmap::decode_png(&take(&format!("{k}.png"), 400 << 20)?).ok().filter(|p| (p.width(), p.height()) == (a.w, a.h)).ok_or(NO)?;
                        had.entry(k).or_insert(Arc::new(p)).clone()
                    }
                };
                layers.push(Layer { name: l["name"].as_str().unwrap_or("Layer").chars().take(40).collect(), on: l["on"].as_bool().unwrap_or(true), see: l["see"].as_f64().unwrap_or(1.).clamp(0., 1.) as f32, px })
            }
            if layers.is_empty() {
                return Err(NO.into());
            }
            frames.push(Frame { layers })
        }
        if frames.is_empty() {
            return Err(NO.into());
        }
        a.frames = frames;
        a.layer = a.frames[0].layers.len() - 1;
        Ok((a, j["fps"].as_f64().unwrap_or(8.).clamp(1., 50.) as f32))
    }
}
/// Frames as a GIF that starts over at its end.
pub fn gif(l: &[Arc<Pixmap>], fps: f32) -> Result<Vec<u8>, String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    let mut out = vec![];
    {
        let mut e = GifEncoder::new_with_speed(&mut out, 10);
        e.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        for p in l {
            let b: Vec<u8> = p.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
            let i = image::RgbaImage::from_raw(p.width(), p.height(), b).ok_or("too big")?;
            e.encode_frame(image::Frame::from_parts(i, 0, 0, image::Delay::from_numer_denom_ms(1000, fps.clamp(1., 50.) as u32))).map_err(|e| e.to_string())?
        }
    }
    Ok(out)
}
fn cut(p: &Pixmap, b: Box4, w: u32, h: u32) -> Pixmap {
    let mut o = Pixmap::new(w, h).unwrap();
    let pw = p.width() as usize;
    for (y, l) in o.pixels_mut().chunks_exact_mut(w as usize).enumerate() {
        let i = (b.1 as usize + y) * pw + b.0 as usize;
        l.copy_from_slice(&p.pixels()[i..i + w as usize])
    }
    o
}
fn mix(f: &Frame, to: &mut Pixmap, b: Box4) {
    let w = to.width() as usize;
    let to = to.pixels_mut();
    for y in b.1 as usize..b.3 as usize {
        let row = y * w + b.0 as usize..y * w + b.2 as usize;
        to[row.clone()].fill(PremultipliedColorU8::TRANSPARENT);
        for l in f.layers.iter().filter(|l| l.on && l.see > 0.) {
            let from = &l.px.pixels()[row.clone()];
            for (d, s) in to[row.clone()].iter_mut().zip(from) {
                let a = s.alpha();
                if a == 255 && l.see >= 1. {
                    *d = *s
                } else if a > 0 {
                    let k = l.see / 255.;
                    *d = over(*d, [s.red() as f32 * k, s.green() as f32 * k, s.blue() as f32 * k, a as f32 * k])
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(a: &mut Art, x: u32, y: u32) -> [u8; 3] {
        a.color((x as f32 + 0.5, y as f32 + 0.5)).unwrap()
    }
    #[test]
    fn paints_fills_and_goes_back() {
        let mut a = Art::new(120, 80);
        a.begin();
        a.stroke((20., 40.), Brush::Pen, 8., [255, 0, 0], 1.);
        a.stroke((100., 40.), Brush::Pen, 8., [255, 0, 0], 1.);
        a.end();
        assert_eq!((at(&mut a, 60, 40), at(&mut a, 60, 50)), ([255, 0, 0], [255; 3]));
        // half strong stays half strong where the stroke crosses itself
        a.begin();
        for p in [(60., 5.), (60., 20.), (60., 5.)] { a.stroke(p, Brush::Pen, 6., [0, 0, 0], 0.5) }
        a.end();
        assert!(at(&mut a, 60, 12)[0].abs_diff(128) < 3);
        a.fill((5., 5.), [0, 0, 255], 1.);
        assert_eq!((at(&mut a, 100, 70), at(&mut a, 60, 40)), ([0, 0, 255], [255, 0, 0]));
        a.undo();
        a.undo();
        assert_eq!((at(&mut a, 100, 70), at(&mut a, 60, 12)), ([255; 3], [255; 3]));
        a.redo();
        assert!(at(&mut a, 60, 12)[0].abs_diff(128) < 3);
        a.begin();
        a.stroke((60., 40.), Brush::Eraser, 20., [0; 3], 1.);
        a.end();
        assert_eq!(at(&mut a, 60, 40), [255; 3]);
        a.begin();
        a.shape(1, (10., 10.), (40., 30.), 2., true, [0, 200, 0], 1.);
        a.shape(1, (10., 10.), (20., 20.), 2., true, [0, 200, 0], 1.);
        a.end();
        assert_eq!((at(&mut a, 15, 15), at(&mut a, 35, 25)), ([0, 200, 0], [255; 3]));
    }
    #[test]
    fn layers_frames_and_files() {
        let mut a = Art::new(40, 30);
        a.add_layer();
        a.begin();
        a.stroke((20., 15.), Brush::Marker, 10., [9, 9, 9], 1.);
        a.end();
        a.add_frame(false);
        assert_eq!((a.frames.len(), at(&mut a, 20, 15)), (2, [255; 3]));
        a.go(0);
        assert_eq!(at(&mut a, 20, 15), [9; 3]);
        let p = std::env::temp_dir().join(format!("ss-paint-{}.simplepaint", std::process::id()));
        a.save(&p, 12.).unwrap();
        assert_eq!(Art::look(&p).map(|p| (p.width(), p.height())), Some((480, 360)));
        assert_ne!(a.stamp(0, None), a.stamp(1, None));
        let (mut b, fps) = Art::open(&std::fs::read(&p).unwrap()).unwrap();
        let _ = std::fs::remove_file(p);
        assert_eq!((b.frames.len(), b.frames[0].layers.len(), fps, at(&mut b, 20, 15)), (2, 3, 12., [9; 3]));
        assert!(gif(&[Arc::new(a.flat(0)), Arc::new(a.flat(1))], 8.).unwrap().starts_with(b"GIF89a"));
        assert!(Art::open(b"no").is_err());
        a.undo();
        assert_eq!(a.frames.len(), 1);
        for _ in 0..9 { a.undo() }
        assert_eq!(a.frames[0].layers.len(), 2);
    }
}
