//! What is asked before a downloaded program that nobody has signed opens for the first time.
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

pub struct Asks {
    who: Stranger,
    never: bool,
}
impl Asks {
    pub fn new(who: Stranger) -> Asks {
        Asks { who, never: false }
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        R::center(cx.screen.0 / 2., cx.screen.1 * 0.42, 440., 356.).inset(-60.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let q = self.bounds(ui.cx).inset(60.);
        let th = ui.cx.th.clone();
        let rad = if th.fam == Fam::Mac && !th.liquid { th.panel_r.min(11.) } else { th.panel_r.min(26.) };
        // solid, so the words are easy to read over anything
        ui.c.shadow(q, rad, 44., 14., Col::BLACK.a(0.42));
        ui.c.shadow(q, rad, 2.5, 0., Col::BLACK.a(0.35));
        ui.c.rr(q, rad, Col(th.win.0, th.win.1, th.win.2, 255));
        ui.c.stroke(q, rad, 0.8, th.text.a(0.18));
        let x = q.x + 26.;
        let i = r(x, q.y + 24., 56., 56.);
        let amber = rgb(0xf0a020);
        ui.c.rr_grad(i, 15f32.min(th.ctl_r + 6.), amber.mix(Col::WHITE, 0.25), amber, false);
        ui.c.sym_w("shield-alert", i.cx(), i.cy(), 32., Col::WHITE, 2.);
        let tx = i.right() + 16.;
        let t = ui.c.para(r(tx, i.y + 2., q.right() - tx - 24., 21.), "Nobody has signed this program", F(17., BOLD), th.text, 21., 2, Al::L);
        ui.c.para(r(tx, i.y + 7. + t, q.right() - tx - 24., 17.), "Open it only if you know where it came from.", F(12.5, REG), th.text2, 17., 2, Al::L);
        // ---- what is known
        let g = r(q.x + 22., q.y + 98., q.w - 44., 4. * 32.);
        ui.c.rr(g, th.pane_r.clamp(0., 12.), th.group);
        ui.c.stroke(g, th.pane_r.clamp(0., 12.), 0.8, th.pane_line);
        let from = if self.who.from.is_empty() { "The internet" } else { &self.who.from };
        let green = if th.dark { rgb(0x32d158) } else { rgb(0x1f8f3a) };
        let rows = [("Program", self.who.name.clone(), th.text), ("Size", crate::plat::size_str(self.who.size), th.text), ("Came from", from.to_string(), th.text), ("Checked", "No harm was found".into(), green)];
        for (n, (a, b, c)) in rows.iter().enumerate() {
            let l = r(g.x + 14., g.y + n as f32 * 32., g.w - 28., 32.);
            if n > 0 {
                ui.c.rect(r(l.x, l.y, l.w, 0.7), th.sep)
            }
            ui.c.text(l, a, F(13., REG), th.text2, Al::L);
            ui.c.text(l, &fit(b, F(13., MED), l.w - 96., true), F(13., MED), *c, Al::Rt);
        }
        // ---- the tick
        let y = g.bottom() + 24.;
        let line = r(q.x + 24., y - 13., q.w - 48., 40.);
        let e = ui.click(hid("st-never", 0), line);
        if e.clicked {
            self.never ^= true
        }
        ui.check(q.x + 26., y, self.never, e.held);
        ui.c.text(r(q.x + 50., y - 10., q.w - 80., 20.), "Don't show ever again", F(13., REG), th.text, Al::L);
        ui.c.text(r(q.x + 50., y + 8., q.w - 80., 16.), "Harmful programs are still stopped. Change it in Settings > Security.", F(11., REG), th.text2, Al::L);
        // ---- the answer
        let bh = if th.fam == Fam::Mac && !th.liquid { 25. } else { 32. };
        let by = q.bottom() - 22. - bh;
        let w = (q.w - 44. - 10.) / 2.;
        let no = ui.button(hid("st-no", 0), r(q.x + 22. + w + 10., by, w, bh), "Don't Open", true) || ui.key(Key::Esc) || ui.key(Key::Enter);
        let yes = ui.button(hid("st-yes", 0), r(q.x + 22., by, w, bh), "Open", false);
        if (yes || no) && self.never {
            ui.cx.cfg.guard_unsigned = false;
            ui.cx.send(Cmd::ConfigChanged)
        }
        if no {
            ui.cx.send(Cmd::Dismiss)
        } else if yes {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(Cmd::Guard(Guard::Meet(self.who.path.clone(), self.who.sha.clone())))
        }
    }
}
