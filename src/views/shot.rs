//! The screenshot tool, after its designer's own drawing: a piece of glass low on the screen with what can be captured
//! or recorded, and the screen itself to choose from.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What it remembers from one time to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habits {
    /// "", desktop, documents, clipboard, mail, open, or a folder
    pub to: String,
    pub wait: u8,
    pub thumb: bool,
    pub keep: bool,
    pub pointer: bool,
    pub jpeg: bool,
    /// Windows can be chosen by their icon in the Dock
    pub dock: bool,
    pub mode: u8,
    pub area: Option<[f32; 4]>,
}
impl Default for Habits {
    fn default() -> Habits { Habits { to: String::new(), wait: 0, thumb: true, keep: true, pointer: true, jpeg: false, dock: true, mode: 2, area: None } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Area,
    Window,
    Screen,
    RecArea,
    RecWindow,
    RecScreen,
    /// The words in a part of the screen
    Words,
}
/// In the order they have on the glass, with where their middle lies and what is said about them.
const ROW: [(Mode, f32, &str); 7] = [(Mode::Screen, 64., "Capture Entire Screen"), (Mode::Window, 112., "Capture Selected Window"), (Mode::Area, 160., "Capture Selected Portion"), (Mode::RecScreen, 221., "Record Entire Screen"), (Mode::RecWindow, 269., "Record Selected Window"), (Mode::RecArea, 317., "Record Selected Portion"), (Mode::Words, 378., "Copy the Text in a Portion")];
impl Mode {
    pub fn named(s: &str) -> Mode {
        match s { "window" => Mode::Window, "screen" => Mode::Screen, "record" => Mode::RecArea, "words" => Mode::Words, _ => Mode::Area }
    }
    fn rec(self) -> bool { matches!(self, Mode::RecArea | Mode::RecScreen | Mode::RecWindow) }
    fn part(self) -> bool { matches!(self, Mode::Area | Mode::RecArea | Mode::Words) }
    fn window(self) -> bool { matches!(self, Mode::Window | Mode::RecWindow) }
}
/// What was chosen, in pixels of the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Picture(i32, i32, i32, i32),
    Window(isize),
    Record(i32, i32, i32, i32),
    RecordWindow(isize),
    Words(i32, i32, i32, i32),
}
/// An app in the Dock that has windows: where its icon is, its name, and the windows.
pub type Tile = (R, String, Vec<isize>);
pub struct Shot {
    pub pic: Arc<Pixmap>,
    pub mode: Mode,
    /// A drag takes the picture at once, without the glass with the buttons
    pub quick: bool,
    pub dock: Vec<Tile>,
    from: Option<(f32, f32)>,
    area: Option<R>,
    grab: Option<(u8, R, (f32, f32))>,
    menu: bool,
    pub done: Option<Pick>,
}
/// The part between two points, whichever came first, in whole pixels and inside of the screen.
pub fn between(a: (f32, f32), b: (f32, f32), s: f32, screen: (i32, i32)) -> (i32, i32, i32, i32) {
    let (x0, x1) = ((a.0.min(b.0) * s).round() as i32, (a.0.max(b.0) * s).round() as i32);
    let (y0, y1) = ((a.1.min(b.1) * s).round() as i32, (a.1.max(b.1) * s).round() as i32);
    let (x0, y0) = (x0.clamp(0, screen.0 - 1), y0.clamp(0, screen.1 - 1));
    (x0, y0, (x1.min(screen.0) - x0).max(1), (y1.min(screen.1) - y0).max(1))
}
/// Cuts a part out of a picture.
pub fn cut(p: &Pixmap, x: i32, y: i32, w: i32, h: i32) -> Option<Pixmap> {
    let (pw, ph) = (p.width() as i32, p.height() as i32);
    let (x, y) = (x.clamp(0, pw - 1), y.clamp(0, ph - 1));
    let (w, h) = (w.min(pw - x).max(1), h.min(ph - y).max(1));
    let mut o = Pixmap::new(w as u32, h as u32)?;
    let row = w as usize * 4;
    for (j, d) in o.data_mut().chunks_exact_mut(row).enumerate() {
        let i = ((y as usize + j) * pw as usize + x as usize) * 4;
        d.copy_from_slice(&p.data()[i..i + row])
    }
    Some(o)
}
/// A line of dashes: four points on, three off.
fn dashes(ui: &mut Ui, a: (f32, f32), b: (f32, f32), c: Col) {
    let flat = (a.1 - b.1).abs() < 0.01;
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs());
    let mut t = 0.;
    while t < n {
        let l = 4f32.min(n - t);
        ui.c.rect(if flat { r(a.0 + t, a.1 - 0.5, l, 1.) } else { r(a.0 - 0.5, a.1 + t, 1., l) }, c);
        t += 7.
    }
}
/// The sign of what is captured, drawn from plain shapes.
fn sign(ui: &mut Ui, m: Mode, x: f32, y: f32, c: Col) {
    let q = R::center(x, y, 27.7, 21.3);
    let i = q.inset(1.);
    if m.part() {
        // dashes along a round frame: its corners, and one more piece on each side
        for (sx, sy) in [(-1f32, -1f32), (1., -1.), (1., 1.), (-1., 1.)] {
            let (cx, cy) = (x + sx * i.w / 2., y + sy * i.h / 2.);
            ui.c.line(&[(cx - sx * 5.4, cy), (cx - sx * 3.6, cy)], 2., c);
            ui.c.line(&[(cx, cy - sy * 3.6), (cx, cy - sy * 5.)], 2., c);
            let arc: Vec<(f32, f32)> = (0..=6).map(|n| { let t = n as f32 / 6. * std::f32::consts::FRAC_PI_2; (cx - sx * 3.6 + sx * 3.6 * t.sin(), cy - sy * 3.6 + sy * 3.6 * t.cos()) }).collect();
            ui.c.line(&arc, 2., c)
        }
        for s in [-1., 1.] {
            for dx in [-3.4, 3.4] { ui.c.line(&[(x + dx - 1.7, y + s * i.h / 2.), (x + dx + 1.7, y + s * i.h / 2.)], 2., c) }
            ui.c.line(&[(x + s * i.w / 2., y - 1.9), (x + s * i.w / 2., y + 1.9)], 2., c)
        }
        if m == Mode::Words { for (k, w) in [(-3.4, 11.), (0., 11.), (3.4, 6.5)] { ui.c.rr(r(x - 5.5, y + k - 0.8, w, 1.6), 0.8, c) } }
    } else {
        ui.c.stroke(i, 4.6, 2., c);
        if m.window() { for n in 0..3 { ui.c.circle(q.x + 5.6 + n as f32 * 3.3, q.y + 5., 1.05, c) } } else { ui.c.rect(r(q.x + 1.5, q.y + 4.4, q.w - 3., 1.6), c); ui.c.rr(r(q.x + 5., q.bottom() - 7.2, q.w - 10., 3.4), 1.2, c) }
    }
    if m.rec() {
        let (dx, dy) = (q.right() - 1.5, q.bottom() - 1.);
        ui.c.circle(dx, dy, 6.2, Col::BLACK.a(0.55));
        ui.c.ring(dx, dy, 4.4, 1.2, c);
        ui.c.circle(dx, dy, 2.6, c)
    }
}
impl Shot {
    pub fn new(pic: Arc<Pixmap>, mode: Mode) -> Shot {
        Shot { pic, mode, quick: false, dock: vec![], from: None, area: None, grab: None, menu: false, done: None }
    }
    /// With the buttons, as it was left the last time.
    pub fn tool(pic: Arc<Pixmap>, mode: Option<Mode>, h: &Habits, screen: (f32, f32), dock: Vec<Tile>) -> Shot {
        let mut s = Shot::new(pic, mode.unwrap_or(ROW.get(h.mode as usize).filter(|_| h.keep).map_or(Mode::Area, |m| m.0)));
        s.dock = if h.dock { dock } else { vec![] };
        let (w, h2) = screen;
        s.area = Some(h.area.filter(|_| h.keep).map(|a| r(a[0], a[1], a[2], a[3]).isect(r(0., 0., w, h2))).filter(|a| a.w > 20. && a.h > 20.).unwrap_or(R::center(w / 2., h2 / 2. - 30., (w * 0.5).round(), (h2 * 0.5).round())));
        s
    }
    /// As if this had been dragged, for pictures of the program.
    pub fn demo(&mut self, a: R) { self.area = Some(a) }
    pub fn demo_menu(&mut self) { self.menu = true }
    fn finish(&mut self, ui: &mut Ui, p: Pick) {
        let h = &mut ui.cx.cfg.shot;
        h.mode = ROW.iter().position(|m| m.0 == self.mode).unwrap_or(2) as u8;
        if let Some(a) = self.area.filter(|_| self.mode.part()) { h.area = Some([a.x, a.y, a.w, a.h]) }
        self.done = Some(p);
        ui.m.animating = true
    }
    /// How wide the glass is, and where.
    pub fn bar(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let l = 488. + 78.5 + 7. + if cx.cfg.shot.wait > 0 { 38. } else { 0. };
        R::center(w / 2., h - 118., l, 50.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let (w, h) = ui.cx.screen;
        let s = ui.c.s;
        let all = r(0., 0., w, h);
        let px = (self.pic.width() as i32, self.pic.height() as i32);
        let m = ui.i.mouse;
        if ui.key(Key::Esc) {
            if self.menu { self.menu = false } else { ui.cx.send(Cmd::Dismiss) }
        }
        let bar = Self::bar(ui.cx);
        let menu = r((bar.x + 409.).min(w - 240.), bar.y + 36. - 428., 231., 428.);
        let tool = !self.quick;
        let on_bar = tool && ui.i.inside && (bar.inset(-4.).has(m) || self.menu);
        let dragging = self.from.is_some() || self.grab.is_some();
        ui.c.image(&self.pic, all, 1.);
        // ---- what will be in it
        let icon = self.dock.iter().find(|t| self.mode.window() && !on_bar && ui.i.inside && t.0.has(m)).cloned();
        let win = ui.cx.sys.windows.iter().filter(|x| !x.min).find(|x| {
            let q = x.rect;
            m.0 * s >= q.0 as f32 && m.1 * s >= q.1 as f32 && m.0 * s < q.2 as f32 && m.1 * s < q.3 as f32
        }).filter(|_| self.mode.window() && !on_bar && ui.i.inside && icon.is_none()).cloned();
        match self.mode {
            m if m.part() => {
                let dim = Col::BLACK.a(0.5);
                match self.area {
                    Some(c) => {
                        let c = c.isect(all);
                        ui.c.rect(r(0., 0., w, c.y), dim);
                        ui.c.rect(r(0., c.bottom(), w, h - c.bottom()), dim);
                        ui.c.rect(r(0., c.y, c.x, c.h), dim);
                        ui.c.rect(r(c.right(), c.y, w - c.right(), c.h), dim);
                    }
                    None => ui.c.rect(all, dim),
                }
            }
            _ => {}
        }
        let blue = rgb(0x5b9bd6).a(0.55);
        if let Some(x) = &win {
            let q = r(x.rect.0 as f32 / s, x.rect.1 as f32 / s, (x.rect.2 - x.rect.0) as f32 / s, (x.rect.3 - x.rect.1) as f32 / s);
            ui.c.rr(q, 8., blue)
        }
        if let Some((q, name, l)) = &icon {
            // an open app in the Dock stands for its window, even if that lies under others or has been put away
            ui.c.rr(q.inset(-1.), q.w * 0.24, blue);
            let title = ui.cx.sys.windows.iter().find(|x| l.contains(&x.id)).map(|x| x.title.clone()).filter(|t| !t.is_empty()).unwrap_or(name.clone());
            let f = F(12.5, MED);
            let t = crate::tongue::own(&fit(&title, f, 320., false)).to_string();
            let b = R::center(q.cx().clamp(180., w - 180.), q.y - 24., measure(&t, f) + 22., 25.);
            ui.c.rr(b, 7., Col::BLACK.a(0.72));
            ui.c.text(b, &t, f, Col::WHITE, Al::C);
        }
        let go = ui.key(Key::Enter);
        match self.mode {
            m if m.part() => self.areas(ui, on_bar, s, px),
            m if m.window() && ui.i.released && !on_bar => {
                if let Some(id) = icon.as_ref().and_then(|t| t.2.first().copied()).or(win.as_ref().map(|x| x.id)) { self.finish(ui, if m.rec() { Pick::RecordWindow(id) } else { Pick::Window(id) }) }
            }
            m if !m.window() && (ui.i.released && !on_bar && !self.menu || go) => self.take(ui, all, s, px),
            _ => {}
        }
        if let (true, Some(a), true) = (self.mode.part(), self.area, go) { self.take(ui, a, s, px) }
        // a small camera goes with the pointer where a click is enough
        if !self.mode.part() && ui.i.inside && !on_bar {
            let (cx, cy) = (m.0 + 15., m.1 + 17.);
            ui.c.rr(R::center(cx, cy, 21., 16.), 4., Col::BLACK.a(0.8));
            ui.c.sym_w(if self.mode.rec() { "video" } else { "camera" }, cx, cy, 12., Col::WHITE, 2.2)
        }
        if dragging || !tool { return }
        self.tools(ui, bar, all, s, px);
        if self.menu { self.options(ui, menu, all) }
    }
    fn glass(&self, ui: &mut Ui, q: R, rad: f32, all: R) {
        ui.c.shadow(q, rad, 22., 6., Col::BLACK.a(0.28));
        let mut g = ui.cx.th.controls(&ui.cx.cfg).glass_control;
        if !ui.cx.th.liquid { g = Glass { tint: rgb(0x2a2a2c).a(0.86), lens: 0., rim: 0., sat: 1.4, frost: 1., side: 0. } }
        // words on it have to be read over anything
        g.frost = 1.;
        g.tint = g.tint.a(0.62);
        ui.c.glass_over(&self.pic, all, q, rad, g);
        ui.c.stroke(q, rad, 0.5, Col::WHITE.a(0.10))
    }
    fn tools(&mut self, ui: &mut Ui, bar: R, all: R, s: f32, px: (i32, i32)) {
        self.glass(ui, bar, 13., all);
        // over something bright the glass is bright too, and what is on it dark
        let l = {
            let (p, w) = (self.pic.data(), self.pic.width() as usize);
            let at = |i: usize, n: f32| ((bar.x - all.x + bar.w * (i % 16) as f32 / 16.) * n, (bar.y - all.y + bar.h * (i / 16) as f32 / 4.) * n);
            (0..64).map(|i| { let (x, y) = at(i, s); p.get((y as usize * w + x as usize) * 4..).filter(|p| p.len() > 3).map_or(0., |p| Col(p[0], p[1], p[2], 255).luma()) }).sum::<f32>() / 64.
        };
        let pale = ui.cx.th.liquid && l > 0.62;
        let ink = if pale { Col::BLACK } else { Col::WHITE };
        let gray = ink.a(0.62);
        let cy = bar.cy();
        let x = R::center(bar.x + 22.6, cy, 16., 16.);
        let k = ui.click(hid("shotx", 0), x.inset(-7.));
        ui.c.circle(x.cx(), cy, 8., ink.a(if k.hover { 0.75 } else { 0.55 }));
        ui.c.sym_w("x", x.cx(), cy, 9.5, if pale { Col::WHITE } else { rgb(0x2a2a2c) }, 3.2);
        if k.clicked { ui.cx.send(Cmd::Dismiss) }
        let mut say = None;
        let mac = crate::plat::mac();
        for (i, (md, at, name)) in ROW.iter().enumerate() {
            if mac && (md.rec() || *md == Mode::Words) { continue }
            let b = R::center(bar.x + at, cy, 44., 36.);
            let k = ui.click(hid("shotm", i), b);
            let on = *md == self.mode;
            let t = ui.anim(hid("shoton", i), on as u8 as f32, 26.);
            if t > 0.01 { ui.c.rr(b, 8.5, ink.a(0.13 * t)) }
            if k.held && !on { ui.c.rr(b, 8.5, ink.a(0.06)) }
            sign(ui, *md, b.cx(), cy, if on { ink.a(0.80) } else { gray });
            if k.hover { say = Some((b.cx(), *name, i)) }
            if k.clicked { self.mode = *md; self.menu = false }
        }
        for at in [190.5, 347.5] { ui.c.rect(r(bar.x + at - 0.4, cy - 11.5, 0.8, 23.), ink.a(0.16)) }
        // the name comes up when the pointer rests
        let id = hid("shotsay", 0);
        let (was, rest) = (ui.m.anim.get(&id).copied().unwrap_or(0.), ui.m.anim.get(&(id ^ 1)).copied().unwrap_or(-1.));
        let now = say.map_or(-1., |s| s.2 as f32);
        let t = if now >= 0. && now == rest { was + ui.dt } else if now >= 0. && was > 0.6 { 0.6 } else { 0. };
        ui.m.anim.insert(id, t);
        ui.m.anim.insert(id ^ 1, now);
        if now >= 0. && t < 1. { ui.m.animating = true }
        if let Some((x, name, _)) = say.filter(|_| !self.menu) {
            let k = ((t - 0.6) / 0.15).clamp(0., 1.);
            if k > 0. {
                let f = F(11.5, MED);
                let q = R::center(x, bar.y - 17., measure(name, f) + 20., 20.);
                ui.c.push(q.inset(-10.), k);
                self.glass(ui, q, 5., all);
                ui.c.text(q, name, f, ink.a(0.72), Al::C);
                ui.c.pop()
            }
        }
        let o = r(bar.x + 402., cy - 16., 82., 32.);
        let k = ui.click(hid("shoto", 0), o);
        ui.c.text(r(bar.x + 411., cy - 9., 70., 18.), "Options", F(13., MED), if k.hover || self.menu { ink.a(0.8) } else { gray }, Al::L);
        ui.c.sym_w("chevron-down", bar.x + 411. + measure("Options", F(13., MED)) + 10., cy + 0.5, 10.5, gray, 2.6);
        if k.clicked { self.menu = !self.menu }
        // ---- go
        let wait = ui.cx.cfg.shot.wait;
        let g = r(bar.x + 488., bar.y + 7., bar.right() - 7. - bar.x - 488., 36.);
        let k = ui.click(hid("shotgo", 0), g);
        let ready = !self.mode.window();
        let c = if self.mode.rec() { rgb(0xf4453a) } else { rgb(0x0aa5ff) };
        ui.c.rr(g, 10., (if k.held { c.mix(Col::BLACK, 0.15) } else { c }).a(if ready { 1. } else { 0.45 }));
        let (name, f) = (if self.mode.rec() { "Record" } else if self.mode == Mode::Words { "Copy" } else { "Capture" }, F(13., SEMI));
        let tw = measure(name, f);
        let whole = tw + if wait > 0 { 38. } else { 0. };
        ui.c.text(r(g.cx() - whole / 2., g.y, tw + 4., g.h), name, f, Col::WHITE, Al::L);
        if wait > 0 {
            let x = g.cx() - whole / 2. + tw + 13.;
            ui.c.sym_w("timer", x, cy, 14., Col::WHITE.a(0.6), 2.);
            ui.c.text(r(x + 9., g.y, 30., g.h), &format!("{wait}s"), F(12.5, MED), Col::WHITE.a(0.6), Al::L);
        }
        if k.clicked && ready { if let Some(a) = if self.mode.part() { self.area } else { Some(all) } { self.take(ui, a, s, px) } }
    }
    /// What there is to choose, above its button.
    fn options(&mut self, ui: &mut Ui, q: R, all: R) {
        self.glass(ui, q, 12., all);
        ui.c.rr(q, 12., rgb(0x1e1e20).a(0.35));
        let h = ui.cx.cfg.shot.clone();
        // heading; or name, whether it is chosen, and what it does
        type Line = (&'static str, bool, u8);
        let l: Vec<Line> = vec![("#Save to", false, 0), ("Pictures", h.to.is_empty(), 1), ("Desktop", h.to == "desktop", 2), ("Documents", h.to == "documents", 3), ("Clipboard", h.to == "clipboard", 4), ("Preview", h.to == "open", 5),
            ("#Timer", false, 0), ("None", h.wait == 0, 10), ("5 Seconds", h.wait == 5, 11), ("10 Seconds", h.wait == 10, 12),
            ("#Options", false, 0), ("Show Floating Thumbnail", h.thumb, 20), ("Remember Last Selection", h.keep, 21), ("Choose Windows in the Dock", h.dock, 22),
            ("#Capture", false, 0), ("Smaller Files (JPEG)", h.jpeg, 23), ("Show Mouse Pointer", h.pointer, 24)];
        let mut y = q.y + 5.;
        for (i, (name, on, what)) in l.iter().enumerate() {
            if let Some(n) = name.strip_prefix('#') {
                if i > 0 { ui.c.rect(r(q.x + 14., y + 5., q.w - 28., 0.7), Col::WHITE.a(0.14)); y += 10. }
                ui.c.text(r(q.x + 30., y + 3., 180., 20.), n, F(11., SEMI), Col::WHITE.a(0.36), Al::L);
                y += 23.;
                continue
            }
            let b = r(q.x + 5., y, q.w - 10., 23.);
            y += 23.;
            let k = ui.click(hid("shotopt", i), b);
            if k.hover { ui.c.rr(b, 6., ui.cx.th.accent) }
            if *on { ui.c.sym_w("check", b.x + 13., b.cy(), 12., Col::WHITE, 3.) }
            ui.c.text(r(b.x + 25., b.y, b.w - 30., b.h), name, F(13., MED), Col::WHITE.a(0.95), Al::L);
            if k.clicked {
                let c = &mut ui.cx.cfg.shot;
                match what {
                    1 => c.to.clear(), 2 => c.to = "desktop".into(), 3 => c.to = "documents".into(), 4 => c.to = "clipboard".into(), 5 => c.to = "open".into(),
                    10 => c.wait = 0, 11 => c.wait = 5, 12 => c.wait = 10,
                    20 => c.thumb = !c.thumb, 21 => c.keep = !c.keep, 22 => { c.dock = !c.dock; if !c.dock { self.dock.clear() } } 23 => c.jpeg = !c.jpeg, _ => c.pointer = !c.pointer,
                }
                self.menu = false
            }
        }
        if ui.i.pressed && !q.has(ui.i.mouse) && !Self::bar(ui.cx).has(ui.i.mouse) { self.menu = false }
    }
    fn take(&mut self, ui: &mut Ui, a: R, s: f32, px: (i32, i32)) {
        let (x, y, w, h) = between((a.x, a.y), (a.right(), a.bottom()), s, px);
        let p = if self.mode == Mode::Words { Pick::Words(x, y, w, h) } else if self.mode.rec() { Pick::Record(x, y, w, h) } else { Pick::Picture(x, y, w, h) };
        self.finish(ui, p)
    }
    fn areas(&mut self, ui: &mut Ui, on_bar: bool, s: f32, px: (i32, i32)) {
        let m = ui.i.mouse;
        let quick = self.quick && !self.mode.rec();
        if ui.i.pressed && !on_bar {
            // which edges are held: left, right, top, bottom, or all of it
            let e = self.area.filter(|_| !quick).map_or(0, |a| {
                if !a.inset(-9.).has(m) { return 0 }
                let e = (m.0 < a.x + 9.) as u8 | ((m.0 > a.right() - 9.) as u8) << 1 | ((m.1 < a.y + 9.) as u8) << 2 | ((m.1 > a.bottom() - 9.) as u8) << 3;
                if e == 0 { 16 } else { e }
            });
            match (e, self.area) {
                (e, Some(a)) if e != 0 => self.grab = Some((e, a, m)),
                _ => self.from = Some(m),
            }
        }
        if let Some((e, a, p)) = self.grab {
            let (dx, dy) = (m.0 - p.0, m.1 - p.1);
            let (w, h) = ui.cx.screen;
            // an edge that is pulled past the other one turns the part around
            let (mut x0, mut x1, mut y0, mut y1) = (a.x, a.right(), a.y, a.bottom());
            if e == 16 {
                let (dx, dy) = (dx.clamp(-x0, w - x1), dy.clamp(-y0, h - y1));
                (x0, x1, y0, y1) = (x0 + dx, x1 + dx, y0 + dy, y1 + dy)
            }
            if e & 1 != 0 { x0 += dx }
            if e & 2 != 0 { x1 += dx }
            if e & 4 != 0 { y0 += dy }
            if e & 8 != 0 { y1 += dy }
            let (x0, x1, y0, y1) = (x0.clamp(0., w), x1.clamp(0., w), y0.clamp(0., h), y1.clamp(0., h));
            self.area = Some(r(x0.min(x1), y0.min(y1), (x1 - x0).abs().max(4.), (y1 - y0).abs().max(4.)));
            if !ui.i.down { self.grab = None }
        }
        if let Some(f) = self.from {
            let a = r(f.0.min(m.0), f.1.min(m.1), (f.0 - m.0).abs(), (f.1 - m.1).abs());
            if a.w > 3. || a.h > 3. { self.area = Some(a) }
            if !ui.i.down {
                self.from = None;
                if let Some(a) = self.area.filter(|a| quick && a.w > 5. && a.h > 5.) { self.take(ui, a, s, px) }
            }
        }
        let Some(a) = self.area else {
            // a cross to aim with
            if ui.i.inside && !on_bar {
                let (w, h) = ui.cx.screen;
                ui.c.rect(r(m.0 - 0.5, 0., 1., h), Col::WHITE.a(0.35));
                ui.c.rect(r(0., m.1 - 0.5, w, 1.), Col::WHITE.a(0.35))
            }
            return;
        };
        for (p, q) in [((a.x, a.y), (a.right(), a.y)), ((a.x, a.bottom()), (a.right(), a.bottom())), ((a.x, a.y), (a.x, a.bottom())), ((a.right(), a.y), (a.right(), a.bottom()))] { dashes(ui, p, q, Col::WHITE.a(0.95)) }
        if !quick {
            for (x, y) in [(a.x, a.y), (a.cx(), a.y), (a.right(), a.y), (a.x, a.cy()), (a.right(), a.cy()), (a.x, a.bottom()), (a.cx(), a.bottom()), (a.right(), a.bottom())] {
                ui.c.circle(x, y, 4., Col::WHITE);
                ui.c.circle(x, y, 3., rgb(0x8f8f92))
            }
        }
        // its size goes with the pointer while it changes
        if self.from.is_some() || self.grab.is_some_and(|g| g.0 != 16) {
            let (_, _, pw, ph) = between((a.x, a.y), (a.right(), a.bottom()), s, px);
            let (t, f) = (format!("{pw} × {ph}"), F(11., MONO));
            let tw = measure(&t, f) + 26.;
            let (w, _) = ui.cx.screen;
            let b = r(if m.0 + 14. + tw < w { m.0 + 14. } else { m.0 - 14. - tw }, (m.1 - 34.).max(4.), tw, 20.);
            ui.c.rr(b, 3., rgb(0x1b1b1d).a(0.92));
            ui.c.stroke(b, 3., 0.6, Col::WHITE.a(0.2));
            ui.c.text(b, &t, f, Col::WHITE.a(0.9), Al::C);
        }
    }
}
/// The new picture in the corner for a moment. A click opens it to draw on, a swipe to the side puts it away.
pub struct Thumb {
    pub pic: Arc<Pixmap>,
    pub path: String,
    t: f32,
    pub done: bool,
}
impl Thumb {
    pub fn new(p: &Pixmap, path: &str) -> Thumb {
        Thumb { pic: Arc::new(shrink(p.clone(), 640)), path: path.into(), t: 0., done: false }
    }
    fn size(&self) -> (f32, f32) {
        let (w, h) = (self.pic.width() as f32, self.pic.height() as f32);
        let k = (200. / w).min(150. / h);
        ((w * k).max(60.), (h * k).max(40.))
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let (w, h) = self.size();
        // clear of the Dock or taskbar
        let low = if cx.th.fam.panel() { if cx.panel_top() { 0. } else { cx.th.panel_h } } else if cx.cfg.dock_pos == crate::config::DockPos::Bottom { super::dock::Dock::reserve(cx) } else { 0. };
        r(cx.screen.0 - w - 24., cx.screen.1 - h - 24. - low, w, h).inset(-24.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let b = self.bounds(ui.cx).inset(24.);
        let resp = ui.click(hid("thumb", 0), b);
        if !ui.i.inside { self.t += ui.dt }
        ui.m.animating = true;
        let slide = ui.anim_from(hid("thslide", 0), 1., if self.t > 6. { 1. } else { 0. }, 11.);
        let drag = if ui.m.active == hid("thumb", 0) && ui.i.down { (ui.i.mouse.0 - ui.m.press_at.0).max(0.) } else { 0. };
        let q = b.off(slide * (b.w + 40.) + drag, 0.);
        ui.c.shadow(q, 9., 20., 5., Col::BLACK.a(0.45));
        ui.c.cover(&self.pic, q, 9.);
        ui.c.stroke(q, 9., 2., Col::WHITE.a(0.9));
        let moved = ui.i.mouse.0 - ui.m.press_at.0 > 50.;
        if resp.clicked && !moved { ui.cx.send(Cmd::Shot(format!("draw:{}", self.path))) }
        if resp.clicked || ui.i.released && moved || self.t > 6. && slide > 0.98 { self.done = true }
        if resp.right {
            let at = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
            let m = vec![Item::new("Draw on It", Cmd::Shot(format!("draw:{}", self.path))), Item::new("Open", Cmd::Open(self.path.clone())), Item::new("Show in Folder", Cmd::Finder(folder(&self.path))), Item::sep(), Item::new("Move to Trash", Cmd::TrashFiles(vec![self.path.clone()]))];
            ui.cx.send(Cmd::Show(Popup::Menu("thumb".into(), m, (at.0, at.1, true))))
        }
    }
}
pub fn folder(p: &str) -> String {
    std::path::Path::new(p).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
}
/// The pill that shows that the screen is being recorded.
pub struct Rec {
    pub since: std::time::Instant,
    /// Seconds until it begins, or the picture is taken
    pub wait: u8,
}
impl Rec {
    pub fn bounds(cx: &Cx) -> R {
        R::center(cx.screen.0 / 2., cx.th.bar_h + 30., 176., 38.).inset(-16.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let q = Self::bounds(ui.cx).inset(16.);
        ui.c.shadow(q, 19., 16., 4., Col::BLACK.a(0.4));
        ui.c.rr(q, 19., rgb(0x1e1e21).a(0.95));
        let t = self.since.elapsed().as_secs();
        if self.wait > 0 {
            let left = (self.wait as f32 - self.since.elapsed().as_secs_f32()).max(0.);
            ui.c.ring(q.x + 20., q.cy(), 7., 1.6, Col::WHITE.a(0.25));
            ui.c.arc(q.x + 20., q.cy(), 7., -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * left / self.wait as f32, 1.8, Col::WHITE);
            ui.c.text(r(q.x + 36., q.y, 60., q.h), &format!("{}", left.ceil() as u32), F(14., SEMI), Col::WHITE, Al::L);
            let b = r(q.right() - 76., q.y + 5., 70., q.h - 10.);
            let k = ui.click(hid("recno", 0), b);
            ui.c.rr(b, 14., Col::WHITE.a(if k.hover { 0.26 } else { 0.18 }));
            ui.c.text(b, "Cancel", F(13., SEMI), Col::WHITE, Al::C);
            ui.m.animating = true;
            if k.clicked { ui.cx.send(Cmd::Shot("no".into())) }
            return
        }
        ui.c.circle(q.x + 20., q.cy(), 5., rgb(0xff453a).a(if t % 2 == 0 { 1. } else { 0.4 }));
        ui.c.text(r(q.x + 34., q.y, 60., q.h), &format!("{}:{:02}", t / 60, t % 60), F(14., SEMI), Col::WHITE, Al::L);
        let b = r(q.right() - 76., q.y + 5., 70., q.h - 10.);
        let resp = ui.click(hid("recstop", 0), b);
        ui.c.rr(b, 14., rgb(if resp.hover { 0xff5548 } else { 0xf03d31 }));
        ui.c.text(b, "Stop", F(13., SEMI), Col::WHITE, Al::C);
        ui.m.blink = true;
        if resp.clicked { ui.cx.send(Cmd::Shot("stop".into())) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn areas_are_whole_pixels_inside_of_the_screen() {
        assert_eq!(between((10., 20.), (110.4, 60.2), 1.25, (1920, 1080)), (13, 25, 125, 50));
        assert_eq!(between((300., 60.), (-5., -9.), 1., (200, 50)), (0, 0, 200, 50));
        let mut p = Pixmap::new(4, 3).unwrap();
        p.data_mut().chunks_exact_mut(4).enumerate().for_each(|(i, c)| c.copy_from_slice(&[i as u8, 0, 0, 255]));
        let c = cut(&p, 1, 1, 9, 9).unwrap();
        assert_eq!((c.width(), c.height(), c.data()[0], c.data()[12]), (3, 2, 5, 9));
    }
}
