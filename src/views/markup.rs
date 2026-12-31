//! Draw on a picture: pen, marker, arrows, boxes, text, and blocks over what nobody should read.
use super::shot::cut;
use super::window;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Pen,
    Marker,
    Arrow,
    Box,
    Oval,
    Text,
    Hide,
    Crop,
}
const TOOLS: [(Tool, &str, &str); 8] = [
    (Tool::Pen, "pencil", "Pen"),
    (Tool::Marker, "highlighter", "Marker"),
    (Tool::Arrow, "move-up-right", "Arrow"),
    (Tool::Box, "square", "Box"),
    (Tool::Oval, "circle", "Oval"),
    (Tool::Text, "type", "Text"),
    (Tool::Hide, "blocks", "Hide"),
    (Tool::Crop, "crop", "Crop"),
];
const COLORS: [u32; 6] = [0xff3b30, 0xffcc00, 0x34c759, 0x0a84ff, 0x111113, 0xffffff];
type P = (f32, f32);
#[derive(Clone)]
enum What {
    Line(Vec<P>),
    Marker(Vec<P>),
    Arrow(P, P),
    Box(P, P),
    Oval(P, P),
    Text(P, String),
    /// The part it covers, in blocks
    Hide(R, Arc<Pixmap>),
}
/// One thing on the picture, in the picture's own pixels.
#[derive(Clone)]
struct Mark {
    what: What,
    col: Col,
    wide: f32,
}
#[derive(Clone)]
struct State {
    marks: Vec<Mark>,
    /// What is left after cropping
    view: R,
}
pub struct Markup {
    pic: Arc<Pixmap>,
    path: PathBuf,
    saved: Option<PathBuf>,
    now: State,
    past: Vec<State>,
    next: Vec<State>,
    tool: Tool,
    col: usize,
    size: usize,
    draft: Option<Mark>,
    crop: Option<R>,
    /// Text that is being typed: which mark
    typing: Option<usize>,
    note: (String, f32),
}
fn span(a: P, b: P) -> R {
    r(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
}
/// Large blocks in place of what is there, so that nothing can be made out, not even with patience.
fn blocks(p: &Pixmap, q: R) -> Option<(R, Arc<Pixmap>)> {
    let (x, y, w, h) = (q.x.floor() as i32, q.y.floor() as i32, q.w.ceil() as i32, q.h.ceil() as i32);
    if w < 4 || h < 4 {
        return None;
    }
    let mut c = cut(p, x, y, w, h)?;
    let (w, h) = (c.width() as usize, c.height() as usize);
    let n = (w.min(h) / 5).clamp(8, 48);
    let d = c.data_mut();
    for by in (0..h).step_by(n) {
        for bx in (0..w).step_by(n) {
            let (mut s, mut k) = ([0u32; 4], 0);
            for yy in by..(by + n).min(h) {
                for xx in bx..(bx + n).min(w) {
                    let i = (yy * w + xx) * 4;
                    (0..4).for_each(|j| s[j] += d[i + j] as u32);
                    k += 1
                }
            }
            // rough steps, so that the exact average gives nothing away either
            let a = s.map(|v| ((v / k + 12) / 24 * 24).min(255) as u8);
            for yy in by..(by + n).min(h) {
                for xx in bx..(bx + n).min(w) {
                    let i = (yy * w + xx) * 4;
                    d[i..i + 3].copy_from_slice(&a[..3]);
                    d[i + 3] = 255
                }
            }
        }
    }
    let at = r(x.clamp(0, p.width() as i32 - 1) as f32, y.clamp(0, p.height() as i32 - 1) as f32, w as f32, h as f32);
    Some((at, Arc::new(c)))
}
fn smooth(p: &[P]) -> Vec<P> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut v = vec![p[0]];
    for w in p.windows(3) {
        // through the middles, bent by the points between them
        let (a, b) = (((w[0].0 + w[1].0) / 2., (w[0].1 + w[1].1) / 2.), ((w[1].0 + w[2].0) / 2., (w[1].1 + w[2].1) / 2.));
        for i in 0..4 {
            let t = i as f32 / 4.;
            let u = 1. - t;
            v.push((u * u * a.0 + 2. * u * t * w[1].0 + t * t * b.0, u * u * a.1 + 2. * u * t * w[1].1 + t * t * b.1))
        }
    }
    v.push(*p.last().unwrap());
    v
}
/// Draws the marks with the picture's pixel (0, 0) at `o`, `k` points for each pixel.
fn paint(c: &mut Canvas, l: &[Mark], o: P, k: f32) {
    let at = |p: P| (o.0 + p.0 * k, o.1 + p.1 * k);
    let q = |a: P, b: P| { let s = span(a, b); let t = at((s.x, s.y)); r(t.0, t.1, s.w * k, s.h * k) };
    for m in l {
        let w = m.wide * k;
        match &m.what {
            What::Line(p) if p.len() == 1 => { let a = at(p[0]); c.circle(a.0, a.1, w / 2., m.col) }
            What::Line(p) => {
                let v: Vec<P> = smooth(p).into_iter().map(at).collect();
                c.line(&v, w, m.col);
                for e in [v[0], v[v.len() - 1]] { c.circle(e.0, e.1, w / 2., m.col) }
            }
            What::Marker(p) => {
                let v: Vec<P> = p.iter().map(|p| at(*p)).collect();
                c.line(&v, w * 5., m.col.a(0.38))
            }
            What::Arrow(a, b) => {
                let (a, b) = (at(*a), at(*b));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = dx.hypot(dy).max(0.01);
                let (ux, uy) = (dx / len, dy / len);
                let head = (w * 4.6).min(len * 0.7);
                let e = (b.0 - ux * head * 0.75, b.1 - uy * head * 0.75);
                c.line(&[a, e], w * 1.2, m.col);
                c.circle(a.0, a.1, w * 0.6, m.col);
                c.poly(&[b, (b.0 - ux * head - uy * head * 0.55, b.1 - uy * head + ux * head * 0.55), (b.0 - ux * head * 0.72, b.1 - uy * head * 0.72), (b.0 - ux * head + uy * head * 0.55, b.1 - uy * head - ux * head * 0.55)], m.col)
            }
            What::Box(a, b) => c.stroke(q(*a, *b), (w * 1.6).min(12. * k), w, m.col),
            What::Oval(a, b) => {
                let s = q(*a, *b);
                let v: Vec<P> = (0..=72).map(|i| { let t = i as f32 / 72. * std::f32::consts::TAU; (s.cx() + s.w / 2. * t.cos(), s.cy() + s.h / 2. * t.sin()) }).collect();
                c.line(&v, w, m.col)
            }
            What::Text(p, s) => {
                let a = at(*p);
                let f = F(w * 6., BOLD);
                // readable on anything
                let back = if m.col.luma() > 0.6 { Col::BLACK } else { Col::WHITE };
                let e = (w * 0.45).max(0.8);
                for (dx, dy) in [(-e, 0.), (e, 0.), (0., -e), (0., e)] { c.raw_text_at(a.0 + dx, a.1 + dy, s, f, back.a(0.55)) }
                c.raw_text_at(a.0, a.1, s, f, m.col)
            }
            What::Hide(s, p) => { let t = at((s.x, s.y)); c.image(p, r(t.0, t.1, s.w * k, s.h * k), 1.) }
        }
    }
}
impl Markup {
    pub const SIZE: (f32, f32) = (980., 680.);
    pub fn open(path: &str) -> Option<Markup> {
        let p = decode(&std::fs::read(path).ok()?, 16_000)?;
        Some(Markup::with(p, path))
    }
    pub fn with(p: Pixmap, path: &str) -> Markup {
        let view = r(0., 0., p.width() as f32, p.height() as f32);
        Markup { pic: Arc::new(p), path: path.into(), saved: None, now: State { marks: vec![], view }, past: vec![], next: vec![], tool: Tool::Pen, col: 0, size: 1, draft: None, crop: None, typing: None, note: (String::new(), 0.) }
    }
    pub fn title(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    fn keep(&mut self) {
        self.past.push(self.now.clone());
        self.next.clear()
    }
    fn wide(&self) -> f32 {
        // the same thickness to the eye on every picture
        [2.5, 5., 9.][self.size] * (self.now.view.w.max(self.now.view.h) / 1100.).max(0.6)
    }
    fn col(&self) -> Col {
        rgb(COLORS[self.col])
    }
    /// The finished picture in full size.
    pub fn render(&self) -> Pixmap {
        let v = self.now.view;
        let mut c = Canvas::new(v.w.round().max(1.) as u32, v.h.round().max(1.) as u32, 1.);
        c.image(&self.pic, r(-v.x, -v.y, self.pic.width() as f32, self.pic.height() as f32), 1.);
        paint(&mut c, &self.now.marks, (-v.x, -v.y), 1.);
        c.px
    }
    fn write(&self, p: &std::path::Path) -> bool {
        self.render().encode_png().is_ok_and(|b| std::fs::write(p, b).is_ok())
    }
    /// Beside the original, which stays as it was.
    fn save(&mut self) -> bool {
        let to = self.saved.clone().unwrap_or_else(|| {
            let d = self.path.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let n = self.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or("Picture".into());
            super::finder::unique(&d, &format!("{n} edited"), "png")
        });
        let ok = self.write(&to);
        if ok { self.saved = Some(to) }
        ok
    }
    fn say(&mut self, s: &str) {
        self.note = (s.into(), 1.8)
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let tb = r(q.x, q.y, q.w, 52.);
        window::bar(ui, tb);
        ui.c.rect(r(q.x, tb.bottom() - 0.7, q.w, 0.7), th.sep);
        let (lr, rr) = ui.button_room(true);
        // ---- tools
        let mut x = q.x + lr + if lr == 0. { 16. } else { 6. };
        let old = self.tool;
        for (i, (t, s, n)) in TOOLS.iter().enumerate() {
            let b = r(x, q.y + 10., 32., 32.);
            let resp = ui.tool(hid("mkt", i), b, s, self.tool == *t, false);
            if resp.clicked { self.tool = *t }
            if resp.hover { self.note = (n.to_string(), self.note.1.max(0.2)) }
            x += 34.
        }
        if old != self.tool {
            self.crop = None;
            self.stop_typing()
        }
        x += 10.;
        for (i, c) in COLORS.iter().enumerate() {
            let b = R::center(x + 9., q.y + 26., 22., 26.);
            if ui.click(hid("mkc", i), b).clicked {
                self.col = i;
                if let Some(m) = self.typing.and_then(|t| self.now.marks.get_mut(t)) { m.col = rgb(*c) }
            }
            ui.c.circle(b.cx(), b.cy(), 7.5, rgb(*c));
            ui.c.ring(b.cx(), b.cy(), 7.5, 0.7, th.text.a(0.3));
            if self.col == i { ui.c.ring(b.cx(), b.cy(), 10.5, 1.8, th.accent) }
            x += 25.
        }
        x += 8.;
        for i in 0..3 {
            let b = R::center(x + 10., q.y + 26., 24., 28.);
            if ui.click(hid("mks", i), b).clicked { self.size = i }
            if self.size == i { ui.c.rr(b, 7., th.text.a(0.12)) }
            ui.c.circle(b.cx(), b.cy(), [2., 3.6, 5.8][i], th.text.a(0.85));
            x += 26.
        }
        // ---- what to do with it
        let mut words = false;
        let mut rx = q.right() - rr - 12.;
        let mut go = ["Save", "Copy"].map(|n| {
            let bw = 62.;
            rx -= bw + 8.;
            ui.button(hid(n, 611), r(rx, q.y + 13., bw, 26.), n, n == "Save")
        });
        for (i, s) in ["redo-2", "undo-2"].iter().enumerate() {
            rx -= 34.;
            let off = if i == 0 { self.next.is_empty() } else { self.past.is_empty() };
            if ui.tool(hid("mku", i), r(rx, q.y + 10., 32., 32.), s, false, off).clicked && !off { self.step(i == 1) }
        }
        if !crate::plat::mac() {
            rx -= 34.;
            let resp = ui.tool(hid("mktext", 0), r(rx, q.y + 10., 32., 32.), "scan-text", false, false);
            words = resp.clicked;
            if resp.hover { self.note = ("Copy the text in it".into(), self.note.1.max(0.2)) }
        }
        if ui.i.focused {
            if ui.key(Key::Cmd('z')) { self.step(!ui.i.shift) }
            if ui.key(Key::Cmd('y')) { self.step(false) }
            if ui.key(Key::Cmd('s')) { go[0] = true }
            if ui.key(Key::Cmd('c')) { go[1] = true }
        }
        // ---- the picture
        let area = r(q.x, tb.bottom(), q.w, q.h - 52.);
        ui.c.rect(area, if th.dark { rgb(0x19191b) } else { rgb(0xe4e4e7) });
        let v = self.now.view;
        let room = area.inset(26.);
        let k = (room.w / v.w).min(room.h / v.h).min(2.);
        let s = R::center(area.cx(), area.cy(), v.w * k, v.h * k);
        let o = (s.x - v.x * k, s.y - v.y * k);
        ui.c.shadow(s, 2., 18., 4., Col::BLACK.a(0.35));
        ui.clip_push(s);
        ui.c.image(&self.pic, r(o.0, o.1, self.pic.width() as f32 * k, self.pic.height() as f32 * k), 1.);
        self.touch(ui, area, o, k);
        paint(ui.c, &self.now.marks, o, k);
        if let Some(m) = &self.draft { paint(ui.c, std::slice::from_ref(m), o, k) }
        if let Some(What::Text(p, t)) = self.typing.and_then(|t| self.now.marks.get(t)).map(|m| &m.what) {
            let f = F(self.now.marks[self.typing.unwrap()].wide * k * 6., BOLD);
            let x = o.0 + p.0 * k + raw_measure(t, f) + 2.;
            ui.m.blink = true;
            if (ui.m.age * 1.6).fract() < 0.6 { ui.c.rect(r(x, o.1 + p.1 * k, 2., f.0 * 1.2), self.col()) }
        }
        ui.clip_pop();
        if let Some(c) = self.crop {
            let t = r(o.0 + c.x * k, o.1 + c.y * k, c.w * k, c.h * k);
            let d = Col::BLACK.a(0.5);
            ui.c.rect(r(s.x, s.y, s.w, t.y - s.y), d);
            ui.c.rect(r(s.x, t.bottom(), s.w, s.bottom() - t.bottom()), d);
            ui.c.rect(r(s.x, t.y, t.x - s.x, t.h), d);
            ui.c.rect(r(t.right(), t.y, s.right() - t.right(), t.h), d);
            ui.c.stroke(t, 0., 1.4, Col::WHITE);
            if !ui.i.down {
                let b = R::center(t.cx(), (t.bottom() + 22.).min(area.bottom() - 18.), 84., 28.);
                if ui.button(hid("mkcrop", 0), b, "Crop", true) || ui.key(Key::Enter) {
                    self.keep();
                    self.now.view = r(c.x.round(), c.y.round(), c.w.round().max(1.), c.h.round().max(1.));
                    self.crop = None
                }
            }
        }
        if go[0] {
            self.stop_typing();
            let ok = self.save();
            self.say(if ok { "Saved" } else { "It couldn't be saved there" })
        }
        if go[1] || words {
            self.stop_typing();
            let t = std::env::temp_dir().join(if words { "simple-shell-read.png" } else { "simple-shell-copy.png" });
            if self.write(&t) {
                ui.cx.send(Cmd::Shot(format!("{}:{}", if words { "text" } else { "copy" }, t.display())));
                self.say(if words { "Reading…" } else { "Copied" })
            }
        }
        if self.note.1 > 0. {
            self.note.1 -= ui.dt;
            ui.m.animating = true;
            let f = F(12.5, MED);
            let a = (self.note.1 / 0.2).clamp(0., 1.);
            let t = R::center(area.cx(), area.y + 24., measure(&self.note.0, f) + 24., 26.);
            ui.c.rr(t, 13., Col::BLACK.a(0.65 * a));
            ui.c.text(t, &self.note.0, f, Col::WHITE.a(a), Al::C);
        }
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.i.pressed && ui.m.active == 0 && tb.has(ui.i.mouse) {
            if ui.i.dbl { return 3 }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    fn step(&mut self, back: bool) {
        self.typing = None;
        let (a, b) = if back { (&mut self.past, &mut self.next) } else { (&mut self.next, &mut self.past) };
        if let Some(s) = a.pop() {
            b.push(std::mem::replace(&mut self.now, s))
        }
    }
    fn stop_typing(&mut self) {
        if let Some(t) = self.typing.take() {
            if matches!(self.now.marks.get(t).map(|m| &m.what), Some(What::Text(_, s)) if s.trim().is_empty()) {
                self.now.marks.remove(t);
                self.past.pop();
            }
        }
    }
    /// What the pointer and the keyboard do on the picture.
    fn touch(&mut self, ui: &mut Ui, area: R, o: P, k: f32) {
        let v = self.now.view;
        let at = ((ui.i.mouse.0 - o.0) / k, (ui.i.mouse.1 - o.1) / k);
        let at = (at.0.clamp(v.x, v.x + v.w), at.1.clamp(v.y, v.y + v.h));
        let (col, wide) = (self.col(), self.wide());
        if let Some(t) = self.typing {
            if let Some(What::Text(_, s)) = self.now.marks.get_mut(t).map(|m| &mut m.what) {
                s.push_str(&ui.i.text);
                for key in &ui.i.keys {
                    match key {
                        Key::Back => drop(s.pop()),
                        Key::Cmd('v') => s.push_str(crate::plat::clip_text().unwrap_or_default().lines().next().unwrap_or("")),
                        _ => {}
                    }
                }
            }
            if ui.key(Key::Enter) || ui.key(Key::Esc) { self.stop_typing() }
        } else if ui.key(Key::Esc) {
            self.crop = None;
            self.draft = None
        }
        let id = hid("mkpaper", 0);
        let resp = ui.click(id, area);
        let on = ui.m.active == id && ui.i.down;
        if resp.down && !(self.crop.is_some() && self.tool == Tool::Crop && self.crop_button(o, k, area).has(ui.i.mouse)) {
            let was = self.typing.is_some();
            self.stop_typing();
            let what = match self.tool {
                Tool::Pen => What::Line(vec![at]),
                Tool::Marker => What::Marker(vec![at]),
                Tool::Arrow => What::Arrow(at, at),
                Tool::Box | Tool::Hide => What::Box(at, at),
                Tool::Oval => What::Oval(at, at),
                Tool::Text => {
                    if !was {
                        self.keep();
                        self.now.marks.push(Mark { what: What::Text((at.0, at.1 - wide * 4.), String::new()), col, wide });
                        self.typing = Some(self.now.marks.len() - 1)
                    }
                    return;
                }
                Tool::Crop => {
                    self.crop = Some(r(at.0, at.1, 0., 0.));
                    What::Box(at, at)
                }
            };
            self.draft = Some(Mark { what, col, wide })
        }
        if on {
            let square = ui.i.shift;
            if let Some(m) = &mut self.draft {
                let even = |a: P| if square { let d = (at.0 - a.0).abs().max((at.1 - a.1).abs()); (a.0 + d * (at.0 - a.0).signum(), a.1 + d * (at.1 - a.1).signum()) } else { at };
                match &mut m.what {
                    What::Line(p) | What::Marker(p) => {
                        let l = *p.last().unwrap();
                        if (l.0 - at.0).hypot(l.1 - at.1) > 1.6 / k { p.push(at) }
                    }
                    What::Arrow(_, b) => *b = at,
                    What::Box(a, b) | What::Oval(a, b) => *b = even(*a),
                    _ => {}
                }
                if let (Tool::Crop, What::Box(a, b)) = (self.tool, &m.what) { self.crop = Some(span(*a, *b)) }
            }
        } else if let Some(m) = self.draft.take() {
            if self.tool == Tool::Crop {
                self.crop = self.crop.filter(|c| c.w * k > 8. && c.h * k > 8.);
                return;
            }
            let m = match (self.tool, &m.what) {
                (Tool::Hide, What::Box(a, b)) => {
                    // what was drawn before goes under the blocks as well
                    let all = { let mut c = Canvas::new(self.pic.width(), self.pic.height(), 1.); c.image(&self.pic, r(0., 0., self.pic.width() as f32, self.pic.height() as f32), 1.); paint(&mut c, &self.now.marks, (0., 0.), 1.); c.px };
                    let Some((q, p)) = blocks(&all, span(*a, *b)) else { return };
                    Mark { what: What::Hide(q, p), ..m }
                }
                (_, What::Arrow(a, b) | What::Box(a, b) | What::Oval(a, b)) if (a.0 - b.0).hypot(a.1 - b.1) * k < 4. => return,
                _ => m,
            };
            self.keep();
            self.now.marks.push(m)
        }
    }
    fn crop_button(&self, o: P, k: f32, area: R) -> R {
        let c = self.crop.unwrap_or_default();
        R::center(o.0 + (c.x + c.w / 2.) * k, (o.1 + (c.y + c.h) * k + 22.).min(area.bottom() - 18.), 84., 28.)
    }
    /// Puts a few marks on it, for pictures of the program.
    pub fn demo(&mut self) {
        let (w, h) = (self.pic.width() as f32, self.pic.height() as f32);
        let at = |x: f32, y: f32| (x * w, y * h);
        let wide = self.wide();
        let mut m = |what, c: usize| self.now.marks.push(Mark { what, col: rgb(COLORS[c]), wide });
        m(What::Arrow(at(0.62, 0.70), at(0.47, 0.50)), 0);
        m(What::Box(at(0.10, 0.12), at(0.38, 0.34)), 3);
        m(What::Text(at(0.60, 0.71), "Look here".into()), 0);
        m(What::Marker((0..20).map(|i| at(0.12 + i as f32 * 0.013, 0.60)).collect()), 1);
        m(What::Line((0..40).map(|i| at(0.72 + i as f32 * 0.005, 0.24 + (i as f32 * 0.45).sin() * 0.04)).collect()), 2);
        if let Some((q, p)) = blocks(&self.pic, r(w * 0.66, h * 0.40, w * 0.24, h * 0.10)) { self.now.marks.push(Mark { what: What::Hide(q, p), col: Col::WHITE, wide }) }
        self.past.push(self.now.clone())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pic() -> Pixmap {
        let mut p = Pixmap::new(200, 120).unwrap();
        p.data_mut().chunks_exact_mut(4).enumerate().for_each(|(i, c)| c.copy_from_slice(&[if i % 2 == 0 { 255 } else { 0 }, (i / 200) as u8, 40, 255]));
        p
    }
    #[test]
    fn hidden_parts_cannot_be_read() {
        let (q, b) = blocks(&pic(), r(20., 20., 60., 40.)).unwrap();
        assert_eq!((q, b.width(), b.height()), (r(20., 20., 60., 40.), 60, 40));
        // the stripes are gone: neighbours in a block are the same
        assert!(b.data().chunks_exact(4).take(8).all(|c| c == &b.data()[..4]));
        assert!(blocks(&pic(), r(20., 20., 2., 40.)).is_none());
    }
    #[test]
    fn marks_crop_and_undo() {
        let mut m = Markup::with(pic(), "/tmp/a.png");
        m.keep();
        m.now.marks.push(Mark { what: What::Box((10., 10.), (100., 60.)), col: Col::WHITE, wide: 4. });
        m.keep();
        m.now.view = r(5., 5., 50., 30.);
        let p = m.render();
        assert_eq!((p.width(), p.height()), (50, 30));
        assert_eq!(p.pixel(20, 5).unwrap().blue(), 255); // the box's top line, moved by the crop
        m.step(true);
        assert_eq!(m.render().width(), 200);
        m.step(true);
        assert_eq!(m.render().data(), pic().data());
        m.step(false);
        assert_eq!(m.now.marks.len(), 1);
    }
}
