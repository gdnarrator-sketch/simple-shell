//! The brief display for volume, in each system's manner.
use crate::config::Fam;
use crate::gfx::*;
use crate::ui::*;

pub struct Hud {
    pub t: f32,
    seen: Option<std::time::Instant>,
    pub done: bool,
}
impl Default for Hud {
    fn default() -> Self {
        Hud { t: 0., seen: None, done: false }
    }
}
impl Hud {
    fn rect(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let th = &cx.th;
        match th.fam {
            Fam::Mac if th.liquid => r(w - 300. - 10., th.bar_h + 8., 300., 62.),
            Fam::Mac => R::center(w / 2., h - 240., 200., 200.),
            Fam::Win10 if th.eleven => R::center(w / 2., if cx.panel_top() { h - 60. } else { cx.panel_y() - 60. }, 200., 46.),
            Fam::Win10 => r(50., 60., 65., 140.),
            Fam::Win7 => r(w - 100., if cx.panel_top() { h - 250. } else { cx.panel_y() - 250. }, 84., 236.),
            Fam::Gnome => R::center(w / 2., h - 110., 270., 54.),
            Fam::Plasma if th.cin => R::center(w / 2., h * 0.80, 250., 56.),
            Fam::Plasma if th.mate => R::center(w / 2., h * 0.80, 150., 130.),
            Fam::Plasma => R::center(w / 2., h * 0.76, 320., 52.),
        }
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        Self::rect(cx).inset(-44.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let now = std::time::Instant::now();
        self.t += self.seen.replace(now).map_or(0., |s| (now - s).as_secs_f32().min(0.5));
        let th = ui.cx.th.clone();
        let q = Self::rect(ui.cx);
        let out = ((self.t - 1.5) / 0.25).clamp(0., 1.);
        ui.m.ghost = out;
        ui.m.blink = true;
        ui.m.animating = self.t < 0.4 || self.t > 1.45;
        self.done = out >= 1.;
        let sys = &ui.cx.sys;
        let mute = sys.muted || sys.volume < 0.01;
        let to = if sys.muted { 0. } else { sys.volume };
        let v = ui.anim(hid("hudv", 0), to, 22.);
        let icon = if mute { "volume-x" } else if to < 0.34 { "volume" } else if to < 0.67 { "volume-1" } else { "volume-2" };
        let pct = format!("{:.0}", to * 100.);
        let line = |ui: &mut Ui, b: R, k: f32, on: Col, off: Col| {
            ui.c.rr(b, k, off);
            ui.c.rr(r(b.x, b.y, (b.w * v).max(if v > 0.005 { b.h } else { 0. }), b.h), k, on)
        };
        match th.fam {
            Fam::Mac if th.liquid => {
                ui.panel(q, 24., th.glass_menu);
                ui.c.text(r(q.x + 18., q.y + 9., 200., 18.), "Sound", F(12.5, SEMI), th.text, Al::L);
                ui.c.sym_w("volume", q.x + 24., q.y + 40., 15., th.text2, 2.2);
                ui.c.sym_w("volume-2", q.right() - 25., q.y + 40., 17., th.text2, 2.2);
                line(ui, r(q.x + 42., q.y + 37., q.w - 88., 6.), 3., th.text.a(0.9), th.text.a(0.18));
            }
            Fam::Mac => {
                ui.panel(q, 18., th.glass_menu);
                ui.c.sym_w(icon, q.cx(), q.y + 82., 88., th.text.a(0.72), 1.7);
                for i in 0..16 {
                    ui.c.rect(r(q.x + 20. + i as f32 * 10., q.bottom() - 28., 9., 8.), th.text.a(if (i as f32 + 0.5) / 16. < v { 0.85 } else { 0.16 }))
                }
            }
            Fam::Win10 if th.eleven => {
                ui.panel(q, 8., th.glass_menu);
                ui.c.sym_w(icon, q.x + 24., q.cy(), 17., th.text, 1.9);
                line(ui, r(q.x + 46., q.cy() - 2., 104., 4.), 2., th.accent, th.text.a(0.3));
                ui.c.text(r(q.right() - 44., q.y, 32., q.h), &pct, F(13., REG), th.text, Al::C);
            }
            Fam::Win10 => {
                ui.c.rect(q, rgb(0x1f1f1f).a(0.96));
                let b = r(q.cx() - 4., q.y + 16., 8., 86.);
                ui.c.rect(b, Col::WHITE.a(0.35));
                let h = b.h * v;
                ui.c.rect(r(b.x, b.bottom() - h, b.w, h), th.accent.mix(Col::WHITE, 0.2));
                ui.c.rect(r(b.x - 6., b.bottom() - h - 4., 20., 8.), Col::WHITE);
                ui.c.text(r(q.x, q.bottom() - 32., q.w, 24.), &pct, F(16., REG), Col::WHITE, Al::C);
            }
            Fam::Win7 => {
                ui.panel(q, 7., th.glass_menu);
                ui.c.text(r(q.x, q.y + 8., q.w, 18.), "Speakers", F(12., REG), th.text, Al::C);
                let b = r(q.cx() - 3., q.y + 38., 6., 136.);
                ui.c.rr(b, 2., th.text.a(0.16));
                let y = b.bottom() - b.h * v;
                ui.c.rr(r(b.x, y, b.w, b.bottom() - y), 2., rgb(0x3aa0f0));
                let k = R::center(b.cx(), y, 22., 12.);
                ui.c.rr_grad(k, 3., rgb(0xfafcff), rgb(0xc4d2e2), false);
                ui.c.stroke(k, 3., 1., rgb(0x6a7f96));
                ui.c.sym_w(icon, q.cx(), q.bottom() - 26., 20., th.text, 2.);
            }
            Fam::Gnome => {
                ui.panel(q, 27., Glass { tint: rgb(0x2e2e32).a(0.98), ..th.glass_menu });
                ui.c.sym_w(icon, q.x + 32., q.cy(), 19., Col::WHITE, 2.3);
                line(ui, r(q.x + 58., q.cy() - 3., q.w - 86., 6.), 3., Col::WHITE, Col::WHITE.a(0.25));
            }
            Fam::Plasma if th.mate => {
                ui.panel(q, 6., th.glass_menu);
                ui.c.sym_w(icon, q.cx(), q.y + 50., 54., th.text, 1.8);
                line(ui, r(q.x + 16., q.bottom() - 28., q.w - 32., 10.), 2., th.accent, th.text.a(0.16));
            }
            _ => {
                ui.panel(q, th.panel_r, th.glass_menu);
                ui.c.sym_w(icon, q.x + 28., q.cy(), 21., th.text, 2.);
                line(ui, r(q.x + 52., q.cy() - 4., q.w - 110., 8.), 4., th.accent, th.text.a(0.16));
                ui.c.text(r(q.right() - 52., q.y, 44., q.h), &format!("{pct}%"), F(13., REG), th.text, Al::C);
            }
        }
    }
}
