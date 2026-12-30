//! The window of the downloaded program: it puts Simple Shell in its place and a shortcut where you find it.
use super::window::{begin, end};
use crate::gfx::*;
use crate::ui::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Ask,
    /// How far it is, and what it is doing
    Busy(f32, String),
    Failed(String),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Close,
    Install,
    /// Opens it from where it is, without installing
    Here,
    Drag,
}
pub struct Install {
    pub step: Step,
    pub desktop: bool,
    /// The version that is there already
    pub have: Option<String>,
}
pub const SIZE: (f32, f32) = (460., 430.);
impl Install {
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> Option<Act> {
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, true, th.win);
        let mut act = None;
        // a little of the brand's color behind the picture
        ui.c.rr_grad(r(q.x, q.y, q.w, 190.), 0., th.accent.a(if th.dark { 0.30 } else { 0.20 }), th.accent.a(0.), false);
        let x = r(q.right() - 40., q.y + 10., 30., 30.);
        if !matches!(self.step, Step::Busy(..)) && (ui.tool(hid("in-x", 0), x, "x", false, false).clicked || ui.key(Key::Esc)) {
            act = Some(Act::Close)
        }
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "about", "", "", R::center(q.cx(), q.y + 92., 96., 96.), 1., st, dk);
        ui.c.text(r(q.x, q.y + 152., q.w, 34.), "Simple Shell", F(26., BOLD), th.text, Al::C);
        let v = crate::update::pretty(crate::update::VERSION);
        let sub = match &self.have {
            Some(h) if *h != v => format!("Version {v}. You have {h}"),
            _ => format!("Version {v}"),
        };
        ui.c.text(r(q.x, q.y + 186., q.w, 20.), &sub, F(13., REG), th.text2, Al::C);
        let b = r(q.x + 40., q.y + 226., q.w - 80., 52.);
        let go = R::center(q.cx(), q.y + 322., 200., 38.);
        match self.step.clone() {
            Step::Busy(p, t) => {
                let k = ui.anim(hid("in-p", 0), p, 9.);
                let l = r(b.x, b.y + 30., b.w, 6.);
                ui.c.rr(l, 3., th.text.a(0.12));
                ui.c.rr(r(l.x, l.y, (l.w * k).max(6.), 6.), 3., th.accent);
                ui.c.text(r(b.x, l.bottom() + 12., b.w, 20.), &t, F(13., REG), th.text2, Al::C);
                ui.m.animating = true
            }
            step => {
                ui.c.rr(b, 10., th.group);
                ui.c.stroke(b, 10., 0.6, th.sep);
                ui.c.sym_w("monitor", b.x + 26., b.cy(), 20., th.accent, 1.9);
                ui.c.text(r(b.x + 48., b.y, b.w - 110., b.h), "Shortcut on the desktop", F(13.5, REG), th.text, Al::L);
                if ui.toggle(hid("in-d", 0), b.right() - 14., b.cy(), self.desktop) {
                    self.desktop = !self.desktop
                }
                let t = if self.have.is_some() { "Update" } else { "Install" };
                if ui.button(hid("in-go", 0), go, if matches!(step, Step::Failed(_)) { "Try Again" } else { t }, true) || ui.key(Key::Enter) {
                    act = Some(Act::Install)
                }
                let (t, c) = match &step {
                    Step::Failed(e) => (e.clone(), if th.dark { rgb(0xff6961) } else { rgb(0xc62f28) }),
                    _ => ("For your account only, so no administrator is needed. It also goes into the Start menu, and you can uninstall it in Windows' settings.".into(), th.text2),
                };
                ui.c.para(r(b.x - 6., b.bottom() + 74., b.w + 12., 34.), &t, F(12., REG), c, 16., 2, Al::C);
                let l = "Open without installing";
                let f = F(12.5, REG);
                let k = R::center(q.cx(), q.bottom() - 24., measure(l, f) + 12., 22.);
                let e = ui.click(hid("in-here", 0), k);
                ui.c.text(k, l, f, if e.hover { th.text } else { th.accent }, Al::C);
                if e.clicked {
                    act = Some(Act::Here)
                }
            }
        }
        if act.is_none() && ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, 210.).has(ui.i.mouse) {
            act = Some(Act::Drag)
        }
        end(ui, q);
        act
    }
}
