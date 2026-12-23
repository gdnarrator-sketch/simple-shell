//! Finder's bar and side list on the Macs before Big Sur.
use super::super::settings::grid;
use super::super::window;
use super::*;

pub const BAR: f32 = 55.;
pub const SIDE: f32 = 150.;
impl Finder {
    pub(super) fn old_bar(&mut self, ui: &mut Ui, tb: R, side: f32) -> u8 {
        let th = ui.cx.th.clone();
        window::bar(ui, tb);
        let out = ui.lights(tb.x + 8., tb.y + 11., ui.i.focused);
        let ink = th.text.a(if ui.i.focused { 0.85 } else { 0.42 });
        let p = if self.real() { self.path.clone() } else { String::new() };
        grid::title(ui, r(tb.x, tb.y + 1., tb.w, 22.), &self.names.clone(), if p.is_empty() { "/" } else { &p }, ink);
        let cy = tb.y + 35.;
        let (nb, nf) = (self.back.is_empty(), self.fwd.is_empty());
        let (b, f) = if th.aqua() {
            grid::pair(ui, r(tb.x + 8., cy - 11., 53., 22.), nb, nf)
        } else {
            (ui.tool(hid("back", 0), r(tb.x + 8., cy - 11., 26.5, 22.), "chevron-left", false, nb).clicked, ui.tool(hid("fwd", 0), r(tb.x + 35.5, cy - 11., 26.5, 22.), "chevron-right", false, nf).clicked)
        };
        if b { self.act("back", ui.cx) }
        if f { self.act("fwd", ui.cx) }
        // views start where the list ends
        let mut x = tb.x + (side + 4.).max(78.);
        let v = ui.cx.cfg.finder_view as usize;
        let g = r(x, cy - 11., 87., 22.);
        ui.old_face(g, th.ctl_r, false, false, false);
        for (i, s) in ["layout-grid", "list", "columns-3"].iter().enumerate() {
            let b = r(g.x + i as f32 * 29., g.y, 29., g.h);
            if i == v {
                ui.c.push(b, 1.);
                let (a, z) = if th.dark { (0xd2d2d2, 0xc6c6c6) } else if th.aqua() { (0x595d63, 0x8a8e94) } else { (0x717171, 0x686868) };
                ui.c.rr_grad(g, th.ctl_r, rgb(a), rgb(z), false);
                ui.c.pop()
            } else if i > 0 && i != v + 1 {
                ui.c.rect(r(b.x, b.y, 0.7, b.h), Col::BLACK.a(if th.aqua() { 0.35 } else { 0.12 }))
            }
            let c = if i == v { if th.dark { rgb(0x2b2b2b) } else { Col::WHITE } } else { th.text.a(0.72) };
            ui.c.sym_w(s, b.cx(), b.cy(), 14., c, 2.3);
            if ui.click(hid("view", i), b).clicked {
                ui.cx.cfg.finder_view = i as u8;
                self.cols.clear()
            }
        }
        x += 97.;
        let none = self.picked().is_empty();
        // the gear, with what can be done
        let g = r(x, cy - 11., 40., 22.);
        let resp = ui.click(hid("tmore", 0), g);
        ui.old_face(g, th.ctl_r, false, resp.held, false);
        ui.c.sym_w("*settings", g.x + 14., g.cy(), 14., th.text.a(0.72), 2.);
        if th.aqua() {
            ui.c.poly(&[(g.right() - 14., g.cy() - 2.), (g.right() - 7., g.cy() - 2.), (g.right() - 10.5, g.cy() + 3.)], th.text.a(0.72))
        } else {
            ui.c.line(&[(g.right() - 15., g.cy() - 1.8), (g.right() - 11., g.cy() + 2.2), (g.right() - 7., g.cy() - 1.8)], 1.5, th.text.a(0.72))
        }
        if resp.clicked {
            let (x, y) = ui.to_screen(g.x, g.bottom() + 4.);
            let m = self.menu_for(!none, ui.cx);
            ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (x, y, false))))
        }
        x += 50.;
        if ui.tool(hid("tshare", 0), r(x, cy - 11., 40., 22.), "eye", self.look.is_some(), none).clicked {
            self.act("look", ui.cx)
        }
        x += 50.;
        if ui.tool(hid("side", 0), r(x, cy - 11., 40., 22.), "panel-left", false, false).clicked {
            self.sidebar_on = !self.sidebar_on
        }
        x += 52.;
        let sw = (tb.right() - 8. - x).clamp(90., 325.);
        let sid = hid("fsearch", 0);
        if std::mem::take(&mut self.searching) {
            ui.m.focus = sid
        }
        if grid::search(ui, r(tb.right() - 8. - sw, cy - 11., sw, 22.), sid, &mut self.search, "Search") {
            self.arrange()
        }
        if ui.m.focus == sid && ui.key(Key::Esc) {
            self.search.clear();
            ui.m.focus = 0;
            self.arrange()
        }
        out
    }
    /// One row of the older lists. Returns whether it was pressed.
    pub(super) fn old_row(ui: &mut Ui, b: R, id: u64, name: &str, sym: &str, on: bool, drop: bool) -> bool {
        let th = ui.cx.th.clone();
        let resp = ui.click(id, b);
        let lit = drop || on && th.aqua();
        if drop {
            ui.c.rect(b, th.accent)
        } else if on && th.aqua() {
            let (a, z) = if ui.i.focused { (0x8fa9c9, 0x5f7fa8) } else { (0xb3bccb, 0x8f9bb0) };
            ui.c.rr_grad(b, 0., rgb(a), rgb(z), false);
            ui.c.rect(r(b.x, b.y, b.w, 0.8), Col::BLACK.a(0.10))
        } else if on {
            ui.c.rect(b, th.sel_dim)
        }
        let ink = if lit { Col::WHITE } else { th.text };
        ui.c.sym_w(sym, b.x + 27., b.cy(), 16., if lit { Col::WHITE } else if th.aqua() { rgb(0x66717f) } else { th.text.a(0.66) }, 1.9);
        ui.c.text(r(b.x + 42., b.y, b.w - 46., b.h), name, F(13., if lit { SEMI } else { REG }), ink, Al::L);
        resp.clicked
    }
    pub(super) fn old_head(ui: &mut Ui, b: R, name: &str) {
        let th = ui.cx.th.clone();
        if th.aqua() {
            ui.c.text(r(b.x + 9., b.y + 1., b.w, b.h), &name.to_uppercase(), F(11., BOLD), Col::WHITE.a(if th.dark { 0. } else { 0.8 }), Al::L);
            ui.c.text(r(b.x + 9., b.y, b.w, b.h), &name.to_uppercase(), F(11., BOLD), if th.dark { th.text2 } else { rgb(0x76839a) }, Al::L);
        } else {
            ui.c.text(r(b.x + 9., b.y, b.w, b.h), name, F(11., SEMI), th.text2, Al::L);
        }
    }
}
