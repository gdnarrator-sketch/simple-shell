//! App launcher: a glass panel on Tahoe and Golden Gate, full-screen Launchpad before that.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct Launchpad {
    pub q: String,
    page: usize,
    sel: usize,
}
impl Launchpad {
    pub fn bounds(&self, cx: &Cx) -> R {
        let (w, h) = cx.screen;
        if cx.th.liquid {
            R::center(w / 2., h * 0.47, (w - 80.).min(820.), (h - 180.).min(600.)).inset(-60.)
        } else {
            r(0., 0., w, h)
        }
    }
    fn found(&self, cx: &Cx) -> Vec<App> {
        let mut v = vec![
            App { key: "finder".into(), name: cx.th.app_name("finder").into(), ..Default::default() },
            App { key: "settings".into(), name: cx.th.app_name("settings").into(), ..Default::default() },
            App { key: "sysmon".into(), name: "System Monitor".into(), ..Default::default() },
        ];
        v.extend(cx.sys.apps.iter().cloned());
        let q = self.q.to_lowercase();
        if !q.is_empty() {
            v.retain(|a| a.name.to_lowercase().contains(&q));
            v.sort_by_key(|a| !a.name.to_lowercase().starts_with(&q));
        } else {
            v.sort_by_key(|a| a.name.to_lowercase())
        }
        v
    }
    fn go(ui: &mut Ui, a: &App) {
        ui.cx.send(Cmd::Dismiss);
        ui.cx.send(match a.key.as_str() {
            "finder" => Cmd::Finder("".into()),
            "settings" => Cmd::Settings("".into()),
            "sysmon" => Cmd::SysMon,
            _ => Cmd::Launch(a.key.clone(), a.path.clone()),
        })
    }
    fn cell(&mut self, ui: &mut Ui, a: &App, b: R, ic: f32, ink: Col, sel: bool) {
        let resp = ui.click(hid(&a.key, 300), b);
        let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
        if sel {
            ui.c.rr(b.inset(3.), 14., ink.a(0.13));
        }
        let q = R::center(b.cx(), b.y + 10. + ic / 2., ic, ic);
        ui.cx.icons.app(ui.c, &a.key, &a.name, &a.path, q, 1., st, dk);
        if resp.held {
            let i = q.inset(ic * 0.09);
            ui.c.rr(i, i.w * 0.225, Col::BLACK.a(0.28));
        }
        ui.c.text(r(b.x + 4., q.bottom() + 5., b.w - 8., 17.), &a.name, F(12.5, REG), ink, Al::C);
        if resp.clicked {
            Self::go(ui, a)
        }
        if resp.right && !matches!(a.key.as_str(), "finder" | "settings" | "sysmon") {
            let pinned = ui.cx.cfg.dock_pins.iter().any(|p| p.key == a.key);
            ui.cx.send(if pinned { Cmd::Unpin(a.key.clone()) } else { Cmd::Pin(a.pin()) })
        }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        ui.m.focus = hid("lpq", 0);
        let list = self.found(ui.cx);
        let b = self.bounds(ui.cx);
        if ui.key(Key::Esc) {
            if self.q.is_empty() {
                ui.cx.send(Cmd::Dismiss)
            } else {
                self.q.clear()
            }
        }
        if ui.key(Key::Enter) {
            if let Some(a) = list.get(self.sel) {
                Self::go(ui, a)
            }
        }
        if ui.key(Key::Tab) {
            self.sel += 1
        }
        self.sel = self.sel.min(list.len().saturating_sub(1));
        let searching = !self.q.is_empty();
        if th.liquid {
            let q = b.inset(60.);
            ui.panel(q, th.panel_r, th.glass_menu);
            ui.c.sym_w("search", q.x + 32., q.y + 32., 19., th.text2, 2.2);
            if ui.field(hid("lpq", 0), r(q.x + 44., q.y + 14., q.w - 80., 36.), &mut self.q, "Applications", F(20., REG), true).0 {
                self.sel = 0
            }
            ui.c.rect(r(q.x, q.y + 63., q.w, 0.6), th.sep);
            let cols = ((q.w - 32.) / 112.).floor().max(3.);
            let cw = (q.w - 32.) / cols;
            let ch = 112.;
            let v = r(q.x, q.y + 64., q.w, q.h - 72.);
            let total = (list.len() as f32 / cols).ceil() * ch + 24.;
            let id = hid("lps", 0);
            let off = ui.scroll_begin(id, v, total);
            for (i, a) in list.iter().enumerate() {
                let c = r(q.x + 16. + (i as f32 % cols) * cw, v.y + 12. - off + (i as f32 / cols).floor() * ch, cw, ch);
                if c.bottom() > v.y && c.y < v.bottom() {
                    self.cell(ui, a, c, 68., th.text, searching && i == self.sel)
                }
            }
            if list.is_empty() {
                ui.c.text(v, "No Results", F(17., MED), th.text2, Al::C);
            }
            ui.scroll_end(id, v, total);
        } else {
            let bd = ui.bd.clone();
            let gn = th.fam == crate::config::Fam::Gnome;
            ui.c.glass(b, 0., &bd, Glass { tint: if gn { rgb(0x242428).a(0.97) } else { Col::BLACK.a(0.26) }, lens: 0., rim: 0., sat: 1.25, frost: 1. });
            let (w, h) = ui.cx.screen;
            let f = R::center(w / 2., th.bar_h + 42., 240., 30.);
            let fk = if gn { 15. } else { 7. };
            ui.c.rr(f, fk, Col::WHITE.a(0.16));
            ui.c.stroke(f, fk, 0.6, Col::WHITE.a(0.25));
            ui.c.sym_w("search", f.x + 15., f.cy(), 14., Col::WHITE.a(0.7), 2.4);
            let keep = ui.cx.th.clone();
            ui.cx.th.text = Col::WHITE;
            ui.cx.th.text3 = Col::WHITE.a(0.55);
            if ui.field(hid("lpq", 0), r(f.x + 20., f.y, f.w - 24., f.h), &mut self.q, if gn { "Type to search" } else { "Search" }, F(13.5, REG), true).0 {
                self.page = 0;
                self.sel = 0
            }
            ui.cx.th = keep;
            let (cols, rows) = (7usize, 5usize);
            let per = cols * rows;
            let pages = list.len().div_ceil(per).max(1);
            if ui.i.wheel < 0. || ui.key(Key::Right) {
                self.page += 1
            }
            if ui.i.wheel > 0. || ui.key(Key::Left) {
                self.page = self.page.saturating_sub(1)
            }
            self.page = self.page.min(pages - 1);
            let p = ui.anim(hid("lpp", 0), self.page as f32, 11.);
            let area = r(w * 0.09, f.bottom() + 28., w * 0.82, h - f.bottom() - 28. - 128.);
            let (cw, ch) = (area.w / cols as f32, area.h / rows as f32);
            let ic = (ch - 38.).min(cw * 0.7).clamp(48., 112.);
            for (i, a) in list.iter().enumerate() {
                let x = area.x + (i % cols) as f32 * cw + ((i / per) as f32 - p) * w;
                if x < -cw || x > w {
                    continue;
                }
                let c = r(x, area.y + (i % per / cols) as f32 * ch, cw, ch);
                self.cell(ui, a, c, ic, Col::WHITE, searching && i == self.sel)
            }
            for i in 0..pages {
                let x = w / 2. + (i as f32 - (pages - 1) as f32 / 2.) * 18.;
                let y = area.bottom() + 16.;
                ui.c.circle(x, y, 3.8, Col::WHITE.a(if i == self.page { 0.95 } else { 0.35 }));
                if ui.click(hid("lpd", i), R::center(x, y, 18., 18.)).clicked {
                    self.page = i
                }
            }
        }
        if ui.i.released && ui.m.active == 0 && !th.liquid {
            // a click on empty space closes Launchpad
            ui.cx.send(Cmd::Dismiss)
        }
    }
}
