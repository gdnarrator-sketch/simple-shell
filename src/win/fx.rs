//! Genie / scale minimise effects and Mission Control.

use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;

pub struct Genie {
    pub img: Arc<Pixmap>,
    pub from: R,
    pub to: (f32, f32, f32),
    pub t: f32,
    pub rev: bool,
    pub id: isize,
    pub genie: bool,
}
impl Genie {
    /// Device-pixel area the effect sweeps through.
    pub fn area(&self) -> R {
        let (x, y, s) = self.to;
        let a = r(x - s / 2., y - s / 2., s, s);
        let f = self.from;
        let (l, t) = (a.x.min(f.x), a.y.min(f.y));
        r(l.floor(), t.floor(), (a.right().max(f.right()) - l).ceil(), (a.bottom().max(f.bottom()) - t).ceil())
    }
    /// Draws the current step; true when finished.
    pub fn step(&mut self, c: &mut Canvas, dt: f32) -> bool {
        self.t += dt / if self.genie { 0.42 } else { 0.24 };
        let p = if self.rev { 1. - self.t } else { self.t }.clamp(0., 1.);
        let a = self.area();
        let f = self.from.off(-a.x, -a.y);
        let (tx, ty, ts) = (self.to.0 - a.x, self.to.1 - a.y, self.to.2);
        if !self.genie || self.to.1 < self.from.bottom() - self.from.h * 0.25 {
            let e = ease_out(p);
            let q = f.lerp(R::center(tx, ty, ts, ts * f.h / f.w), e);
            let k = c.s;
            c.image(&self.img, r(q.x / k, q.y / k, q.w / k, q.h / k), 1. - e * e);
            return self.t >= 1.;
        }
        let sm = |t: f32| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let pinch = sm(p / 0.45); // the neck narrows first
        let slide = sm((p - 0.22) / 0.78); // then the window pours through it
        let end = ty + ts * 0.4;
        let (top, bot) = (f.y + (end - f.y) * slide, f.bottom() + (end - f.bottom()) * sm(p / 0.6));
        let (w, h) = (c.px.width() as i32, c.px.height() as i32);
        let (iw, ih) = (self.img.width() as i32, self.img.height() as i32);
        let src: &[u32] = bytemuck(self.img.data());
        let dst = bytemuck_mut(c.px.data_mut());
        let fade = if p > 0.88 { ((1. - p) / 0.12 * 256.) as u32 } else { 256 };
        for y in (top.max(0.) as i32)..(bot.ceil() as i32).min(h) {
            let v = (y as f32 - top) / (bot - top).max(1.);
            let sy = ((v * ih as f32) as i32).clamp(0, ih - 1);
            let bend = sm((y as f32 - f.y) / (end - f.y).max(1.)) * pinch;
            let x0 = f.x + (tx - ts / 2. - f.x) * bend;
            let x1 = f.right() + (tx + ts / 2. - f.right()) * bend;
            let step = ((iw as f32 / (x1 - x0).max(1.)) * 65536.) as i64;
            let a0 = x0.round() as i32;
            let row = &src[(sy * iw) as usize..((sy + 1) * iw) as usize];
            let mut u = 0i64;
            for x in a0..x1.round() as i32 {
                let sx = ((u >> 16) as i32).min(iw - 1);
                u += step;
                if x >= 0 && x < w {
                    let mut px = row[sx as usize];
                    let ed = (x as f32 + 1. - x0).min(x1 - x as f32).clamp(0., 1.);
                    let fade = if ed < 1. { (fade as f32 * ed) as u32 } else { fade };
                    if fade < 256 {
                        let rb = ((px & 0xff00ff) * fade >> 8) & 0xff00ff;
                        let ag = ((px >> 8) & 0xff00ff) * fade & 0xff00ff00;
                        px = rb | ag
                    }
                    dst[(y * w + x) as usize] = px
                }
            }
        }
        self.t >= 1.
    }
}
fn bytemuck(b: &[u8]) -> &[u32] {
    // Pixmap storage is u8; fall back to an empty slice rather than read misaligned memory
    let (a, m, _) = unsafe { b.align_to::<u32>() };
    assert!(a.is_empty());
    m
}
fn bytemuck_mut(b: &mut [u8]) -> &mut [u32] {
    let (a, m, _) = unsafe { b.align_to_mut::<u32>() };
    assert!(a.is_empty());
    m
}

pub struct Mission {
    items: Vec<(Win, R, R, isize)>,
    t: f32,
    pub closing: bool,
    pick: Option<isize>,
    pub done: bool,
    /// The window that is dragged, from where, and whether it moved
    held: Option<(isize, (f32, f32), bool)>,
}
impl Mission {
    pub fn new(host: HWND, cx: &Cx) -> Mission {
        let s = cx.scale;
        let wins: Vec<Win> = cx.sys.windows.iter().filter(|w| !w.min).take(24).cloned().collect();
        let (sw, sh) = cx.screen;
        let top = cx.th.bar_h + if cx.cfg.desks && !cx.cfg.stage { 150. } else { 34. };
        let area = r(40., top, sw - 80., sh - top - 130.);
        let n = wins.len().max(1);
        let cols = ((n as f32 * area.w / area.h * 0.62).sqrt().ceil() as usize).clamp(1, n);
        let rows = n.div_ceil(cols);
        let (cw, ch) = (area.w / cols as f32, area.h / rows as f32);
        let mut items = vec![];
        for (i, w) in wins.into_iter().enumerate() {
            let (c, rw) = (i % cols, i / cols);
            let in_row = if rw + 1 == rows { n - rw * cols } else { cols };
            let cell = r(area.x + (area.w - in_row as f32 * cw) / 2. + c as f32 * cw, area.y + rw as f32 * ch, cw, ch).inset(14.);
            let q = w.rect;
            let from = r(q.0 as f32 / s, q.1 as f32 / s, ((q.2 - q.0) as f32 / s).max(1.), ((q.3 - q.1) as f32 / s).max(1.));
            let k = (cell.w / from.w).min((cell.h - 26.) / from.h).min(1.);
            let to = R::center(cell.cx(), cell.cy() - 13., from.w * k, from.h * k);
            let th = unsafe { DwmRegisterThumbnail(host, HWND(w.id as *mut _)) }.unwrap_or(0);
            items.push((w, from, to, th))
        }
        Mission { items, t: 0., closing: false, pick: None, done: false, held: None }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let (sw, sh) = ui.cx.screen;
        let s = ui.c.s;
        let rate = if ui.cx.cfg.calm() { 100. } else { 1. / 0.26 };
        self.t = (self.t + ui.dt * rate * if self.closing { -1. } else { 1. }).clamp(0., 1.);
        if self.t > 0. && self.t < 1. {
            ui.m.animating = true
        }
        if self.closing && self.t <= 0. {
            self.done = true
        }
        let e = ease_out(self.t);
        let bd = ui.cx.wall.clone();
        ui.c.glass(r(0., 0., sw, sh), 0., &bd, Glass { tint: Col::BLACK.a(0.22 * e), lens: 0., rim: 0., sat: 1.1, frost: 1., side: 0. });
        let mut hit = None;
        let desks = ui.cx.cfg.desks && !ui.cx.cfg.stage;
        let (mut onto, mut stay) = (None, false);
        if desks { (onto, stay) = self.strip(ui, e) }
        let mouse = ui.i.mouse;
        for (i, (w, from, to, thumb)) in self.items.iter().enumerate() {
            let mut q = from.lerp(*to, e);
            let resp = ui.click(hid("mc", i), q);
            if desks && resp.down && self.t >= 1. { self.held = Some((w.id, mouse, false)) }
            if let Some(h) = self.held.as_mut().filter(|h| h.0 == w.id && ui.i.down) {
                let d = (mouse.0 - h.1 .0, mouse.1 - h.1 .1);
                h.2 |= d.0.abs() + d.1.abs() > 8.;
                // it gets small under the pointer, the nearer to the desktops the smaller
                if h.2 { let k = (0.35 + 0.65 * ((mouse.1 - ui.cx.th.bar_h - 110.) / 260.).clamp(0., 1.)).min(1.); q = R::center(mouse.0, mouse.1, q.w * k, q.h * k); ui.m.animating = true }
            }
            ui.c.shadow(q, 10., 30., 10., Col::BLACK.a(0.45));
            if resp.hover && self.t >= 1. {
                ui.c.stroke(q.inset(-4.), 12., 3.5, th.accent)
            }
            ui.c.rr(q, 8., if th.dark { rgb(0x2a2a2d) } else { rgb(0xf2f2f4) });
            let ic = (q.w.min(q.h) * 0.35).clamp(24., 96.);
            let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
            if *thumb == 0 || self.t >= 1. {
                ui.cx.icons.app(ui.c, &w.key, &w.app, &w.exe, R::center(q.cx(), q.cy(), ic, ic), 1., st, dk);
            }
            if self.t >= 1. {
                ui.c.text(r(q.cx() - 160., q.bottom() + 7., 320., 20.), &w.title, F(13., MED), Col::WHITE, Al::C);
            }
            if *thumb != 0 {
                let own = w.exe.is_empty();
                let m = if own { super::super::views::window::M * s } else { 0. };
                let mut p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                    rcDestination: RECT { left: (q.x * s) as i32, top: (q.y * s) as i32, right: (q.right() * s) as i32, bottom: (q.bottom() * s) as i32 },
                    opacity: 255,
                    fVisible: TRUE,
                    ..Default::default()
                };
                unsafe {
                    if own {
                        // our windows carry their shadow inside the surface; crop it off
                        if let Ok(z) = DwmQueryThumbnailSourceSize(*thumb) {
                            p.dwFlags |= DWM_TNP_RECTSOURCE;
                            p.rcSource = RECT { left: m as i32, top: m as i32, right: z.cx - m as i32, bottom: z.cy - m as i32 }
                        }
                    }
                    let _ = DwmUpdateThumbnailProperties(*thumb, &p);
                }
            }
            if resp.clicked && !self.held.is_some_and(|h| h.2) {
                hit = Some(w.id)
            }
        }
        if self.items.is_empty() {
            ui.c.text(r(0., 0., sw, sh), "No Open Windows", F(20., MED), Col::WHITE.a(0.8), Al::C);
        }
        if ui.i.released {
            if let Some((id, _, true)) = self.held.take() {
                stay = true;
                if let Some(n) = onto.filter(|n| *n != ui.cx.sys.desk) {
                    ui.cx.send(Cmd::App("desk-send".into(), format!("{id} {n}")));
                    if let Some(i) = self.items.iter().position(|x| x.0.id == id) { let x = self.items.remove(i); if x.3 != 0 { unsafe { let _ = DwmUnregisterThumbnail(x.3); } } }
                }
                ui.m.animating = true
            }
        }
        if !self.closing && (hit.is_some() || ui.i.released && !stay || ui.key(Key::Esc)) {
            self.closing = true;
            self.t = 0.999;
            ui.m.animating = true;
            self.pick = hit;
            if let Some(id) = hit {
                ui.cx.send(Cmd::Activate(id))
            }
        }
    }
}
impl Mission {
    /// The desktops along the top. Gives back the one under the pointer, and whether something there was clicked.
    fn strip(&mut self, ui: &mut Ui, e: f32) -> (Option<usize>, bool) {
        let th = ui.cx.th.clone();
        let (sw, sh) = ui.cx.screen;
        let mut l = ui.cx.sys.desks.clone();
        if l.is_empty() { l = vec![("Desktop 1".into(), ui.cx.sys.windows.clone())] }
        let at = ui.cx.sys.desk.min(l.len() - 1);
        const H: f32 = 78.;
        let w = (H * sw / sh).min((sw - 160.) / l.len() as f32 - 18.);
        let all = l.len() as f32 * (w + 18.) - 18.;
        let y = th.bar_h + 14. - (1. - e) * 130.;
        let (mut onto, mut stay) = (None, false);
        let look = th.look;
        let pic = super::super::views::settings::wall_thumb(ui.cx, look, th.dark);
        for (n, (name, wins)) in l.iter().enumerate() {
            let q = r((sw - all) / 2. + n as f32 * (w + 18.), y, w, H);
            let over = q.inset(-9.).has(ui.i.mouse);
            if over { onto = Some(n) }
            let x = r(q.x - 8., q.y - 8., 20., 20.);
            let shut = l.len() > 1 && over && self.held.is_none();
            let gone = shut && ui.click(hid("mdx", n), x).clicked;
            let k = ui.click(hid("mdesk", n), q);
            ui.c.shadow(q, 9., 14., 4., Col::BLACK.a(0.35 * e));
            ui.c.cover(&pic, q, 9.);
            let s = w / sw / ui.c.s;
            for v in wins.iter().rev().filter(|v| !v.min).take(10) {
                let b = r(q.x + v.rect.0 as f32 * s, q.y + v.rect.1 as f32 * s, (v.rect.2 - v.rect.0) as f32 * s, (v.rect.3 - v.rect.1) as f32 * s);
                let b = r(b.x.max(q.x + 1.), b.y.max(q.y + 1.), b.w.min(q.right() - b.x.max(q.x + 1.) - 1.).max(6.), b.h.min(q.bottom() - b.y.max(q.y + 1.) - 1.).max(5.));
                ui.c.rr(b, 2.5, if th.dark { rgb(0x2b2b2e) } else { rgb(0xf7f7f8) });
                ui.c.stroke(b, 2.5, 0.5, Col::BLACK.a(0.25));
                let i = b.w.min(b.h).clamp(5., 24.) * 0.7;
                let st = ui.cx.cfg.icon_style;
                ui.cx.icons.app(ui.c, &v.key, &v.app, &v.exe, R::center(b.cx(), b.cy(), i, i), 1., st, th.dark)
            }
            let here = self.held.is_some_and(|h| h.2) && over;
            if n == at || here { ui.c.stroke(q.inset(-2.5), 11., 2.5, if here { th.accent } else { Col::WHITE.a(0.9 * e) }) }
            ui.c.text(r(q.x - 20., q.bottom() + 7., q.w + 40., 18.), &fit(name, F(12.5, if n == at { SEMI } else { REG }), q.w + 36., false), F(12.5, if n == at { SEMI } else { REG }), Col::WHITE.a(e), Al::C);
            if shut {
                ui.c.circle(x.cx(), x.cy(), 9.5, rgb(0xe9e9ec));
                ui.c.sym_w("x", x.cx(), x.cy(), 12., rgb(0x3a3a3c), 2.8)
            }
            if gone { ui.cx.send(Cmd::App("desk-drop".into(), n.to_string())); stay = true }
            else if k.clicked { stay = n != at; if n != at { (self.closing, self.t) = (true, 0.); ui.m.animating = true; ui.cx.send(Cmd::App("desk-go".into(), n.to_string())) } }
        }
        if l.len() < 16 {
            let p = R::center((sw + all) / 2. + 46., y + H / 2., 38., 38.);
            let k = ui.click(hid("mdesk-new", 0), p);
            ui.c.circle(p.cx(), p.cy(), 19., Col::WHITE.a(if k.hover { 0.34 } else { 0.22 } * e));
            ui.c.sym_w("plus", p.cx(), p.cy(), 20., Col::WHITE.a(e), 2.2);
            if k.clicked { ui.cx.send(Cmd::App("desk-new".into(), String::new())); stay = true }
        }
        // a click that begins on a tile and ends beside it is no click at all
        (onto, stay || onto.is_some() && ui.i.released && self.held.is_none_or(|h| !h.2))
    }
}
impl Drop for Mission {
    fn drop(&mut self) {
        for i in &self.items {
            if i.3 != 0 {
                unsafe {
                    let _ = DwmUnregisterThumbnail(i.3);
                }
            }
        }
    }
}
