//! Small pictures of an app's windows above its icon in the Dock.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
#[cfg(test)]
use super::suite;
use std::sync::Arc;

/// The icon under the pointer, as the Dock last saw it
pub static OVER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// How many of these are open
pub static SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
impl Drop for Peek { fn drop(&mut self) { SHOWN.fetch_sub(1, std::sync::atomic::Ordering::Relaxed); } }
pub struct Peek {
    pub key: String,
    /// The middle of the icon, and the top of it
    at: (f32, f32),
    pub list: Vec<(isize, String, Option<Arc<Pixmap>>)>,
    icon: (String, String),
    away: f32,
    t: f32,
    pub done: bool,
}
const PAD: f32 = 44.;
const TOP: f32 = 30.;
impl Peek {
    pub fn new(cx: &Cx, key: &str, at: (f32, f32), list: Vec<(isize, String, Option<Arc<Pixmap>>)>) -> Peek {
        SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let icon = cx.sys.windows.iter().find(|w| w.key == key).map(|w| (w.app.clone(), w.exe.clone())).unwrap_or_default();
        Peek { key: key.into(), at, list, icon, away: 0., t: 0., done: false }
    }
    /// How large one picture is, so that all of them fit side by side
    fn cell(&self, cx: &Cx) -> f32 {
        ((cx.screen.0 - 60.) / self.list.len().max(1) as f32 - 12.).clamp(70., 208.)
    }
    /// Fanned out: how large a picture is, and where each one stands, from the icon up. They bend away from the
    /// nearer edge of the screen.
    fn fan(&self, cx: &Cx) -> (f32, Vec<(f32, f32)>, f32) {
        let n = self.list.len().max(1) as f32;
        let room = self.at.1 - cx.th.bar_h - 26.;
        let h = (room / n - 10.).clamp(40., 92.);
        let side = if self.at.0 > cx.screen.0 * 0.62 { -1. } else { 1. };
        let l = (0..self.list.len()).map(|i| {
            let u = i as f32;
            (self.at.0 + side * 3.4 * u.powf(1.75), self.at.1 - 18. - h / 2. - u * (h + 10.))
        }).collect();
        (h, l, side)
    }
    fn place(&self, cx: &Cx) -> R {
        if cx.cfg.dock_fan {
            let (h, l, side) = self.fan(cx);
            let far = l.last().map_or(0., |p| (p.0 - self.at.0).abs()) + h * 0.8 + 8.;
            let near = h * 0.8 + 230.;
            let (a, b) = if side > 0. { (near, far) } else { (far, near) };
            let top = l.last().map_or(self.at.1, |p| p.1) - h / 2. - 8.;
            return r(self.at.0 - a, top, a + b, self.at.1 - top)
        }
        let w = self.cell(cx);
        let (pw, ph) = (self.list.len().max(1) as f32 * (w + 12.) + 12., TOP + w * 0.62 + 12.);
        r((self.at.0 - pw / 2.).clamp(8., (cx.screen.0 - pw - 8.).max(8.)), (self.at.1 - ph - 12.).max(cx.th.bar_h + 8.), pw, ph)
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let q = self.place(cx);
        r(q.x - PAD, q.y - PAD, q.w + 2. * PAD, q.h + PAD + 12.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = self.place(ui.cx);
        let near = ui.i.inside && r(q.x, q.y, q.w, q.h + 14.).has(ui.i.mouse) || *OVER.lock().unwrap_or_else(|e| e.into_inner()) == self.key;
        self.away = if near { 0. } else { self.away + ui.dt };
        self.t += ui.dt;
        ui.m.blink = true;
        ui.m.pace = 0.05;
        if self.away > 0.28 || self.list.is_empty() { self.done = true }
        // grows a little out of the Dock
        let k = if ui.cx.cfg.calm() { 1. } else { ease_out(self.t / 0.16) };
        if k < 1. { ui.m.animating = true }
        if ui.cx.cfg.dock_fan { return self.fanned(ui) }
        ui.panel(q, if th.liquid { 22. } else { 12. }, th.glass_menu);
        let w = self.cell(ui.cx);
        let mut gone = None;
        for (i, (id, title, pic)) in self.list.iter().enumerate() {
            let c = r(q.x + 6. + i as f32 * (w + 12.), q.y + 5., w + 12., q.h - 10.);
            let o = ui.click(hid("peek", *id as usize), c);
            if o.hover { ui.c.rr(c, 16., th.text.a(if o.held { 0.18 } else { 0.10 })) }
            ui.c.text(r(c.x + 8., c.y + 1., c.w - if o.hover { 32. } else { 16. }, 22.), &fit(&crate::tongue::own(title), F(11.8, MED), c.w - if o.hover { 36. } else { 18. }, true), F(11.8, MED), th.text, Al::L);
            let area = r(c.x + 6., c.y + TOP - 5., w, w * 0.62);
            match pic {
                Some(p) => {
                    let k = (area.w / p.width() as f32).min(area.h / p.height() as f32);
                    let s = R::center(area.cx(), area.cy(), p.width() as f32 * k, p.height() as f32 * k);
                    ui.c.shadow(s, 6., 6., 2., Col::BLACK.a(0.28));
                    ui.c.image_rr(p, s, 6., 1.)
                }
                None => {
                    ui.c.rr(area, 8., th.text.a(0.08));
                    let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                    ui.cx.icons.app(ui.c, &self.key, &self.icon.0, &self.icon.1, R::center(area.cx(), area.cy(), 44., 44.), 1., st, dk)
                }
            }
            let x = R::center(c.right() - 15., c.y + 12., 20., 20.);
            let over = ui.i.inside && x.has(ui.i.mouse);
            if o.hover {
                ui.c.circle(x.cx(), x.cy(), 8.5, th.text.a(if over { 0.26 } else { 0.13 }));
                ui.c.sym_w("x", x.cx(), x.cy(), 11., th.text, 2.8)
            }
            if o.clicked && over || o.middle {
                ui.cx.send(Cmd::CloseWin(*id));
                gone = Some(i)
            } else if o.clicked {
                ui.cx.send(Cmd::Activate(*id));
                self.done = true
            }
        }
        if let Some(i) = gone { self.list.remove(i); }
    }
    /// The windows spread out above the icon like cards, each with its name beside it.
    fn fanned(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let (h, l, side) = self.fan(ui.cx);
        let calm = ui.cx.cfg.calm();
        let mut gone = None;
        // the ones at the back first
        for i in (0..self.list.len()).rev() {
            let (id, title, pic) = self.list[i].clone();
            // one after the other they come out of the icon
            let k = if calm { 1. } else { ease_out((self.t - i as f32 * 0.018).max(0.) / 0.26) };
            if k < 1. { ui.m.animating = true }
            let (x, y) = (self.at.0 + (l[i].0 - self.at.0) * k, self.at.1 + (l[i].1 - self.at.1) * k);
            let w = h * 1.6;
            let a = R::center(x, y, w, h);
            let f = F(12.2, SEMI);
            let name = fit(&crate::tongue::own(&title), f, 190., true);
            let tw = measure(&name, f) + 22.;
            let t = r(if side > 0. { a.x - tw - 9. } else { a.right() + 9. }, y - 13., tw, 26.);
            let o = ui.click(hid("fan", id as usize), if side > 0. { r(t.x, a.y - 3., a.right() - t.x, a.h + 6.) } else { r(a.x, a.y - 3., t.right() - a.x, a.h + 6.) });
            let up = ui.anim(hid("fan-up", id as usize), o.hover as u8 as f32, 20.);
            ui.c.push(r(self.at.0 - 420., self.at.1 - 2000., 840., 2000.), (k * 1.4).min(1.));
            match &pic {
                Some(p) => {
                    let z = (a.w / p.width() as f32).min(a.h / p.height() as f32) * (1. + 0.05 * up) * (0.5 + 0.5 * k);
                    let s = R::center(a.cx(), a.cy(), p.width() as f32 * z, p.height() as f32 * z);
                    ui.c.shadow(s, 8., 12. + 5. * up, 4., Col::BLACK.a(0.36));
                    ui.c.image_rr(p, s, 8., 1.);
                    if up > 0.02 { ui.c.stroke(s.inset(-1.5), 9.5, 2.5, th.accent.a(up)) }
                }
                None => {
                    let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                    ui.cx.icons.app(ui.c, &self.key, &self.icon.0, &self.icon.1, R::center(a.cx(), a.cy(), h * 0.8, h * 0.8), 1., st, dk)
                }
            }
            ui.c.shadow(t, 13., 6., 2., Col::BLACK.a(0.24));
            ui.c.rr(t, 13., if o.hover { th.accent } else if th.dark { rgb(0x2b2c30).a(0.94) } else { Col::WHITE.a(0.94) });
            ui.c.text(t, &name, f, if o.hover { Col::WHITE } else { th.text }, Al::C);
            ui.c.pop();
            if o.middle { ui.cx.send(Cmd::CloseWin(id)); gone = Some(i) } else if o.clicked { ui.cx.send(Cmd::Activate(id)); self.done = true }
        }
        if let Some(i) = gone { self.list.remove(i); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_fan_stays_on_the_screen() {
        let mut rig = suite::rig::Rig::new(400., 300.);
        rig.cx.cfg.dock_fan = true;
        for x in [60., 700., 1400.] {
            for n in [1usize, 4, 9, 16] {
                let p = Peek::new(&rig.cx, "a", (x, 830.), (0..n).map(|i| (i as isize, "Window".into(), None)).collect());
                let (h, l, _) = p.fan(&rig.cx);
                for (a, b) in &l { assert!(*a > 0. && *a < 1440. && b - h / 2. > 20. && b + h / 2. < 830., "{x} {n} {a} {b}") }
                assert!(l.windows(2).all(|w| w[0].1 - w[1].1 >= h));
            }
        }
    }
}
