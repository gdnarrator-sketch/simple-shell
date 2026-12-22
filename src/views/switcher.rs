//! Alt-Tab app switcher.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct Switcher {
    pub list: Vec<Win>,
    pub sel: usize,
}
impl Switcher {
    /// One entry per app in most-recently-used order.
    pub fn open(cx: &Cx, back: bool) -> Switcher {
        let mut list: Vec<Win> = vec![];
        for w in &cx.sys.windows {
            if !list.iter().any(|x| x.key == w.key) {
                list.push(w.clone())
            }
        }
        list.truncate(14);
        let n = list.len();
        let sel = if n < 2 { 0 } else if back { n - 1 } else { 1 };
        Switcher { list, sel }
    }
    pub fn step(&mut self, back: bool) {
        let n = self.list.len().max(1);
        self.sel = if back { (self.sel + n - 1) % n } else { (self.sel + 1) % n }
    }
    fn cell(&self, cx: &Cx) -> f32 {
        ((cx.screen.0 - 160.) / self.list.len().max(1) as f32).min(134.)
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let c = self.cell(cx);
        R::center(cx.screen.0 / 2., cx.screen.1 / 2., (c * self.list.len().max(1) as f32 + 32.).max(200.), c + 56.).inset(-60.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = self.bounds(ui.cx).inset(60.);
        ui.panel(q, th.panel_r, th.glass_menu);
        let c = self.cell(ui.cx);
        let x0 = q.cx() - c * self.list.len() as f32 / 2.;
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        for (i, w) in self.list.clone().iter().enumerate() {
            let b = r(x0 + i as f32 * c, q.y + 14., c, c);
            if i == self.sel {
                ui.c.rr(b, 18., th.text.a(0.14));
                ui.c.text(r(b.cx() - 110., b.bottom() + 6., 220., 22.), &w.app, F(13.5, MED), th.text, Al::C);
            }
            ui.cx.icons.app(ui.c, &w.key, &w.app, &w.exe, b.inset(c * 0.05), 1., st, dk);
            let resp = ui.click(hid("sw", i), b);
            if resp.hover && ui.i.mouse != ui.m.press_at {
                self.sel = i
            }
            if resp.clicked {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(Cmd::Activate(w.id))
            }
        }
    }
}
