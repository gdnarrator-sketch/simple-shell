//! The screenshot tool: pick an area, a window or the whole screen, take a picture of it or record it.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Area,
    Window,
    Screen,
    RecArea,
    RecScreen,
}
impl Mode {
    pub fn named(s: &str) -> Mode {
        match s { "window" => Mode::Window, "screen" => Mode::Screen, "record" => Mode::RecArea, _ => Mode::Area }
    }
    fn rec(self) -> bool {
        matches!(self, Mode::RecArea | Mode::RecScreen)
    }
}
/// What was chosen, in pixels of the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Picture(i32, i32, i32, i32),
    Window(isize),
    Record(i32, i32, i32, i32),
}
pub struct Shot {
    pub pic: Arc<Pixmap>,
    pub mode: Mode,
    from: Option<(f32, f32)>,
    area: Option<R>,
    grab: Option<(u8, R, (f32, f32))>,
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
impl Shot {
    pub fn new(pic: Arc<Pixmap>, mode: Mode) -> Shot {
        Shot { pic, mode, from: None, area: None, grab: None, done: None }
    }
    /// As if this had been dragged, for pictures of the program.
    pub fn demo(&mut self, a: R) {
        self.area = Some(a)
    }
    fn finish(&mut self, ui: &mut Ui, p: Pick) {
        self.done = Some(p);
        ui.m.animating = true
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let (w, h) = ui.cx.screen;
        let s = ui.c.s;
        let all = r(0., 0., w, h);
        let px = (self.pic.width() as i32, self.pic.height() as i32);
        let m = ui.i.mouse;
        if ui.key(Key::Esc) {
            if self.area.take().is_none() { ui.cx.send(Cmd::Dismiss) }
        }
        // the row of buttons, asked first since it lies on top of everything
        let modes = [(Mode::Area, "crop", "Area"), (Mode::Window, "app-window", "Window"), (Mode::Screen, "monitor", "Screen"), (Mode::RecArea, "video", "Record Area"), (Mode::RecScreen, "circle", "Record Screen")];
        let n = if crate::plat::mac() { 3 } else { 5 };
        let bw = 74.;
        let bar = R::center(w / 2., h - 96., n as f32 * bw + 62., 66.);
        let on_bar = ui.i.inside && bar.inset(-6.).has(m);
        let dragging = self.from.is_some() || self.grab.is_some();
        ui.c.image(&self.pic, all, 1.);
        let clear = match self.mode {
            Mode::Area | Mode::RecArea => self.area,
            Mode::Window => ui.cx.sys.windows.iter().filter(|x| !x.min).find(|x| {
                let q = x.rect;
                !on_bar && m.0 * s >= q.0 as f32 && m.1 * s >= q.1 as f32 && m.0 * s < q.2 as f32 && m.1 * s < q.3 as f32
            }).map(|x| r(x.rect.0 as f32 / s, x.rect.1 as f32 / s, (x.rect.2 - x.rect.0) as f32 / s, (x.rect.3 - x.rect.1) as f32 / s)),
            Mode::Screen | Mode::RecScreen => Some(all),
        };
        // everything that won't be in the picture is dimmed
        let dim = Col::BLACK.a(0.42);
        match clear {
            Some(c) => {
                let c = c.isect(all);
                ui.c.rect(r(0., 0., w, c.y), dim);
                ui.c.rect(r(0., c.bottom(), w, h - c.bottom()), dim);
                ui.c.rect(r(0., c.y, c.x, c.h), dim);
                ui.c.rect(r(c.right(), c.y, w - c.right(), c.h), dim);
                if c.w < w { ui.c.stroke(c.inset(-0.5), 0., 1.2, Col::WHITE.a(0.95)) }
            }
            None => ui.c.rect(all, dim),
        }
        match self.mode {
            Mode::Area | Mode::RecArea => self.areas(ui, on_bar, s, px),
            Mode::Window if ui.i.released && !on_bar => {
                let id = ui.cx.sys.windows.iter().filter(|x| !x.min).find(|x| {
                    let q = x.rect;
                    m.0 * s >= q.0 as f32 && m.1 * s >= q.1 as f32 && m.0 * s < q.2 as f32 && m.1 * s < q.3 as f32
                }).map(|x| x.id);
                if let Some(id) = id { self.finish(ui, Pick::Window(id)) }
            }
            Mode::Screen if ui.i.released && !on_bar || self.mode == Mode::Screen && ui.key(Key::Enter) => self.finish(ui, Pick::Picture(0, 0, px.0, px.1)),
            Mode::RecScreen if ui.i.released && !on_bar || self.mode == Mode::RecScreen && ui.key(Key::Enter) => self.finish(ui, Pick::Record(0, 0, px.0, px.1)),
            _ => {}
        }
        if let (Mode::Area | Mode::RecArea, Some(a), true) = (self.mode, self.area, ui.key(Key::Enter)) {
            self.take(ui, a, s, px)
        }
        if dragging {
            return;
        }
        // ---- the bar
        ui.c.shadow(bar, 22., 30., 8., Col::BLACK.a(0.5));
        ui.c.rr(bar, 22., rgb(0x1e1e21).a(0.94));
        ui.c.stroke(bar, 22., 0.7, Col::WHITE.a(0.22));
        for (i, (md, sym, name)) in modes.iter().take(n).enumerate() {
            let b = r(bar.x + 8. + i as f32 * bw, bar.y + 6., bw, bar.h - 12.);
            let resp = ui.click(hid("shotm", i), b);
            let on = *md == self.mode;
            if on || resp.hover { ui.c.rr(b.inset(2.), 15., Col::WHITE.a(if on { 0.20 } else { 0.08 })) }
            let ink = if md.rec() { rgb(0xff6961) } else { Col::WHITE };
            ui.c.sym_w(sym, b.cx(), b.y + 19., 21., ink, 1.9);
            ui.c.text(r(b.x - 4., b.bottom() - 20., b.w + 8., 14.), name, F(10.5, MED), Col::WHITE.a(0.9), Al::C);
            if resp.clicked {
                self.mode = *md;
                self.area = None
            }
        }
        let x = R::center(bar.right() - 27., bar.cy(), 34., 34.);
        let resp = ui.click(hid("shotx", 0), x);
        ui.c.circle(x.cx(), x.cy(), 15., Col::WHITE.a(if resp.hover { 0.25 } else { 0.14 }));
        ui.c.sym_w("x", x.cx(), x.cy(), 16., Col::WHITE, 2.4);
        if resp.clicked { ui.cx.send(Cmd::Dismiss) }
        let hint = match self.mode {
            Mode::Area => "Drag over what you want in the picture",
            Mode::RecArea if self.area.is_some() => "Press Record, or drag the edges first",
            Mode::RecArea => "Drag over what you want to record",
            Mode::Window => "Click a window",
            Mode::Screen => "Click anywhere",
            Mode::RecScreen => "Click anywhere to start recording",
        };
        let f = F(12.5, MED);
        let t = R::center(w / 2., bar.y - 24., measure(hint, f) + 26., 26.);
        ui.c.rr(t, 13., Col::BLACK.a(0.55));
        ui.c.text(t, hint, f, Col::WHITE, Al::C);
    }
    fn take(&mut self, ui: &mut Ui, a: R, s: f32, px: (i32, i32)) {
        let (x, y, w, h) = between((a.x, a.y), (a.right(), a.bottom()), s, px);
        let p = if self.mode.rec() { Pick::Record(x, y, w, h) } else { Pick::Picture(x, y, w, h) };
        self.finish(ui, p)
    }
    fn areas(&mut self, ui: &mut Ui, on_bar: bool, s: f32, px: (i32, i32)) {
        let m = ui.i.mouse;
        let rec = self.mode.rec();
        let go = self.area.map(|a| R::center(a.cx(), if a.h > 90. { a.cy() } else { a.bottom() + 28. }, 104., 36.));
        let on_go = rec && self.from.is_none() && go.is_some_and(|g| g.has(m));
        if ui.i.pressed && !on_bar && !on_go {
            // an area for a recording can be put right first
            let e = self.area.filter(|_| rec).map_or(0, |a| {
                if !a.inset(-9.).has(m) { return 0 }
                let e = (m.0 < a.x + 9.) as u8 | ((m.0 > a.right() - 9.) as u8) << 1 | ((m.1 < a.y + 9.) as u8) << 2 | ((m.1 > a.bottom() - 9.) as u8) << 3;
                if e == 0 { 16 } else { e }
            });
            match (e, self.area) {
                (e, Some(a)) if e != 0 => self.grab = Some((e, a, m)),
                _ => {
                    self.from = Some(m);
                    self.area = None
                }
            }
        }
        if let Some((e, a, p)) = self.grab {
            let (dx, dy) = (m.0 - p.0, m.1 - p.1);
            let mut q = a;
            if e == 16 { q = q.off(dx, dy) }
            if e & 1 != 0 { q.x += dx; q.w -= dx }
            if e & 2 != 0 { q.w += dx }
            if e & 4 != 0 { q.y += dy; q.h -= dy }
            if e & 8 != 0 { q.h += dy }
            if q.w > 24. && q.h > 24. { self.area = Some(q) }
            if !ui.i.down { self.grab = None }
        }
        if let Some(f) = self.from {
            let a = r(f.0.min(m.0), f.1.min(m.1), (f.0 - m.0).abs(), (f.1 - m.1).abs());
            if a.w > 3. || a.h > 3. { self.area = Some(a) }
            if !ui.i.down {
                self.from = None;
                match self.area.filter(|a| a.w > 5. && a.h > 5.) {
                    Some(a) if !rec => self.take(ui, a, s, px),
                    Some(_) => {}
                    None => self.area = None,
                }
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
        let (_, _, pw, ph) = between((a.x, a.y), (a.right(), a.bottom()), s, px);
        let t = format!("{pw} × {ph}");
        let f = F(11.5, MED);
        let tw = measure(&t, f) + 16.;
        let ty = if a.y > 30. { a.y - 26. } else { a.y + 6. };
        let b = r(a.x.min(ui.cx.screen.0 - tw - 4.), ty, tw, 20.);
        ui.c.rr(b, 6., Col::BLACK.a(0.65));
        ui.c.text(b, &t, f, Col::WHITE, Al::C);
        if rec && self.from.is_none() {
            for (x, y) in [(a.x, a.y), (a.cx(), a.y), (a.right(), a.y), (a.x, a.cy()), (a.right(), a.cy()), (a.x, a.bottom()), (a.cx(), a.bottom()), (a.right(), a.bottom())] {
                ui.c.circle(x, y, 4.5, Col::WHITE);
                ui.c.ring(x, y, 4.5, 1., Col::BLACK.a(0.3))
            }
            let g = go.unwrap();
            let resp = ui.click(hid("shotgo", 0), g);
            ui.c.shadow(g, 18., 14., 3., Col::BLACK.a(0.4));
            ui.c.rr(g, 18., rgb(if resp.hover { 0xff5548 } else { 0xf03d31 }));
            ui.c.circle(g.x + 22., g.cy(), 5., Col::WHITE);
            ui.c.text(r(g.x + 30., g.y, g.w - 40., g.h), "Record", F(13.5, SEMI), Col::WHITE, Al::C);
            if resp.clicked { self.take(ui, a, s, px) }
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
