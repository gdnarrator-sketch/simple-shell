//! The clipboard history: everything copied lately, to paste again.
use crate::clips::{self, Clip, Kind};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::atomic::Ordering::Relaxed;

#[derive(Default)]
pub struct Clips {
    q: String,
    sel: usize,
    list: Vec<Clip>,
    seen: Option<(u64, String)>,
}
const W: f32 = 460.;
const ROW: f32 = 58.;
impl Clips {
    pub fn bounds(&self, cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let t = (h * 0.14).max(cx.th.bar_h + 20.);
        r((w - W) / 2., t, W, (h - t - 100.).clamp(260., 560.)).inset(-50.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let b = self.bounds(ui.cx);
        self.draw_in(ui, b.inset(50.))
    }
    fn draw_in(&mut self, ui: &mut Ui, b: R) {
        let th = ui.cx.th.clone();
        if ui.key(Key::Esc) {
            if self.q.is_empty() { ui.cx.send(Cmd::Dismiss) } else { self.q.clear() }
        }
        let rad = if th.liquid { 28. } else { th.panel_r.min(14.) };
        if !ui.cx.cfg.clips {
            let q = r(b.x, b.y, b.w, 206.);
            ui.panel(q, rad, th.glass_menu);
            ui.c.sym_w("clipboard", q.cx(), q.y + 38., 30., th.text.a(0.8), 1.8);
            ui.c.text(r(q.x + 20., q.y + 62., q.w - 40., 22.), "Clipboard History", F(16., SEMI), th.text, Al::C);
            ui.c.para(r(q.x + 40., q.y + 88., q.w - 80., 60.), "Keeps the last 50 things you copy, so you can paste them again. They stay in this PC's memory and are gone when you sign out. Passwords from password managers are left out.", F(12.5, REG), th.text2, 17., 3, Al::C);
            if ui.button(hid("clon", 0), R::center(q.cx(), q.bottom() - 30., 120., 28.), "Turn On", true) || ui.key(Key::Enter) {
                ui.cx.cfg.clips = true
            }
            return;
        }
        let rev = clips::REV.load(Relaxed);
        if self.seen.as_ref().is_none_or(|s| s.0 != rev || s.1 != self.q) {
            self.seen = Some((rev, self.q.clone()));
            self.list = clips::find(&self.q);
            self.sel = self.sel.min(self.list.len().saturating_sub(1))
        }
        let n = self.list.len();
        let full = n as f32 * ROW + 12.;
        let room = b.h - 52. - 34.;
        let hh = ui.anim(hid("cliph", 0), if n == 0 { 90. } else { full.min(room) }, 22.);
        let q = r(b.x, b.y, b.w, 52. + hh + 34.);
        ui.panel(q, rad, th.glass_menu);
        ui.c.sym_w("clipboard", q.x + 27., q.y + 26., 19., th.text.a(0.7), 2.1);
        ui.m.focus = hid("clipq", 0);
        ui.field(hid("clipq", 0), r(q.x + 42., q.y + 8., q.w - 60., 36.), &mut self.q, "Clipboard", F(18., REG), true);
        if ui.key(Key::Down) && n > 0 {
            self.sel = (self.sel + 1).min(n - 1);
            ui.scroll_to(hid("clips", 0), self.sel as f32 * ROW, self.sel as f32 * ROW + ROW + 12., hh)
        }
        if ui.key(Key::Up) {
            self.sel = self.sel.saturating_sub(1);
            ui.scroll_to(hid("clips", 0), self.sel as f32 * ROW, self.sel as f32 * ROW + ROW + 12., hh)
        }
        let mut go = (ui.key(Key::Enter) && n > 0).then_some(self.sel);
        ui.c.rect(r(q.x, q.y + 51.5, q.w, 0.6), th.sep);
        let v = r(q.x, q.y + 52., q.w, hh);
        if n == 0 {
            ui.c.text(v, if self.q.is_empty() { "What you copy shows up here" } else { "No Results" }, F(14., MED), th.text2, Al::C);
        }
        let id = hid("clips", 0);
        let off = ui.scroll_begin(id, v, full);
        let now = crate::clock::millis() / 1000;
        for (i, c) in self.list.iter().enumerate() {
            let row = r(q.x + 8., v.y + 6. - off + i as f32 * ROW, q.w - 16., ROW - 4.);
            if row.bottom() < v.y || row.y > v.bottom() {
                continue;
            }
            let resp = ui.click(hid("cl", c.id as usize), row);
            if resp.down {
                self.sel = i
            }
            let on = i == self.sel;
            let k = if th.liquid { 14. } else { th.item_r.min(7.) };
            if on { ui.c.rr(row, k, th.accent) } else if resp.hover { ui.c.rr(row, k, th.hover) }
            let (ink, dim) = if on { (Col::WHITE, Col::WHITE.a(0.75)) } else { (th.text, th.text2) };
            let pic = r(row.x + 10., row.y + 7., 44., row.h - 14.);
            match &c.kind {
                Kind::Picture(_, _, t) => {
                    ui.c.cover(t, pic, 6.);
                    ui.c.stroke(pic, 6., 0.6, th.text.a(0.2))
                }
                k => {
                    ui.c.rr(pic, 6., if on { Col::WHITE.a(0.2) } else { th.ctl });
                    ui.c.sym_w(if matches!(k, Kind::Files(_)) { "file" } else { "type" }, pic.cx(), pic.cy(), 18., ink.a(0.8), 1.9)
                }
            }
            let tools = resp.hover || c.pin;
            let tw = row.right() - 12. - pic.right() - 12. - if resp.hover { 60. } else if c.pin { 28. } else { 0. };
            let tx = pic.right() + 12.;
            let l = wrap(&c.label(), F(13., REG), tw, 2);
            let two = l.len() > 1;
            for (j, s) in l.iter().enumerate() {
                ui.c.text(r(tx, row.y + if two { 3. } else { 9. } + j as f32 * 16., tw, 18.), &crate::tongue::own(s), F(13., REG), ink, Al::L);
            }
            let from = if c.app.is_empty() { clips::ago(c.at, now) } else { format!("{} · {}", c.app, clips::ago(c.at, now)) };
            ui.c.text(r(tx, row.bottom() - if two { 18. } else { 25. }, tw, 15.), &from, F(11., REG), dim, Al::L);
            let mut used = false;
            if tools {
                let p = R::center(row.right() - if resp.hover { 46. } else { 20. }, row.cy(), 26., 26.);
                let t = ui.i.inside && p.has(ui.i.mouse);
                if t { ui.c.circle(p.cx(), p.cy(), 13., ink.a(0.14)) }
                ui.c.sym_w(if c.pin { "*pin" } else { "pin" }, p.cx(), p.cy(), 15., ink.a(0.85), 2.);
                if t && resp.clicked {
                    used = true;
                    ui.cx.send(Cmd::Clip(c.id, "pin".into()))
                }
                if resp.hover {
                    let p = p.off(26., 0.);
                    let t = ui.i.inside && p.has(ui.i.mouse);
                    if t { ui.c.circle(p.cx(), p.cy(), 13., ink.a(0.14)) }
                    ui.c.sym_w("x", p.cx(), p.cy(), 15., ink.a(0.85), 2.2);
                    if t && resp.clicked {
                        used = true;
                        ui.cx.send(Cmd::Clip(c.id, "drop".into()))
                    }
                }
            }
            if resp.clicked && !used {
                go = Some(i)
            }
        }
        ui.scroll_end(id, v, full);
        // the foot: what the keys do, and a way to clear everything
        let f = r(q.x, q.bottom() - 34., q.w, 34.);
        ui.c.rect(r(f.x, f.y, f.w, 0.6), th.sep);
        ui.c.text(r(f.x + 18., f.y, 240., f.h), "Enter pastes it", F(11.5, REG), th.text2, Al::L);
        let link = |ui: &mut Ui, x: f32, s: &str| {
            let w = measure(s, F(11.5, MED)) + 16.;
            let k = r(x - w, f.y + 6., w, 22.);
            let resp = ui.click(hid(s, 71), k);
            if resp.hover { ui.c.rr(k, 6., th.hover) }
            ui.c.text(k, s, F(11.5, MED), th.text.a(0.85), Al::C);
            (x - w - 4., resp.clicked)
        };
        let (x, off) = link(ui, f.right() - 12., "Turn Off");
        if off {
            ui.cx.cfg.clips = false;
            ui.cx.send(Cmd::Clip(0, "forget".into()))
        }
        if n > 0 && link(ui, x, "Clear").1 {
            ui.cx.send(Cmd::Clip(0, "clear".into()))
        }
        if self.seen.as_ref().is_some_and(|s| s.1 != self.q) {
            ui.m.animating = true
        }
        if let Some(c) = go.and_then(|i| self.list.get(i)) {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(Cmd::Clip(c.id, "paste".into()))
        }
    }
}
