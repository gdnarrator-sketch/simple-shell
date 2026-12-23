//! The window of Run Diagnostics: one line for everything that was looked at, and an offer to mend what isn't well.
use super::window::{bar, begin, end, lights_at};
use crate::config::Fam;
use crate::diag::{Mark, Stage};
use crate::gfx::*;
use crate::sys::Cmd;
use crate::theme::Theme;
use crate::ui::*;

#[derive(Default)]
pub struct Diag {
    copied: f32,
}
const HEAD: f32 = 92.;
const FOOT: f32 = 92.;
fn strip(th: &Theme) -> f32 {
    if th.fam != Fam::Mac { 34. } else if th.flat() { 22. } else { 0. }
}
impl Diag {
    pub fn size(th: &Theme, high: f32) -> (f32, f32) {
        (520., (strip(th) + HEAD + FOOT + 15. * 34. + 60.).min(high - 170.))
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let run = crate::diag::now();
        let q = begin(ui, w, h, ui.i.focused, if th.prefs_grid { th.pane } else { th.win });
        let top = strip(&th);
        let act = if th.fam != Fam::Mac {
            ui.c.rect(r(q.x, q.y, q.w, top), th.toolbar);
            ui.c.text(r(q.x + 14., q.y, q.w - 120., top), "Diagnostics", F(12.5, if th.fam == Fam::Gnome { BOLD } else { REG }), th.text, if th.fam == Fam::Win7 || th.eleven || th.fam == Fam::Win10 { Al::L } else { Al::C });
            ui.buttons(q, q.y + top / 2., ui.i.focused, false)
        } else if th.flat() {
            let b = r(q.x, q.y, q.w, top);
            bar(ui, b);
            super::settings::grid::title(ui, b, "Diagnostics", "", th.text.a(0.85));
            ui.lights(q.x + 8., q.y + 11., ui.i.focused)
        } else {
            let (x, y) = lights_at(&th);
            ui.lights(q.x + x.min(16.), q.y + y.min(20.), ui.i.focused)
        };
        let (green, red) = if th.dark { (rgb(0x32d158), rgb(0xff6961)) } else { (rgb(0x1f9d3f), rgb(0xd9322b)) };
        // every line gets its moment, even if the answer was there at once
        let t = run.since.map_or(99., |s| s.elapsed().as_secs_f32());
        let shown = |i: usize| t > 0.35 + i as f32 * 0.16;
        let mark = |i: usize| if shown(i) { run.list[i].mark } else { Mark::Wait };
        let n = run.list.len();
        let done = n > 0 && (0..n).all(|i| mark(i) != Mark::Wait);
        let sick: Vec<usize> = (0..n).filter(|i| mark(*i) == Mark::Bad).collect();
        let mendable = sick.iter().any(|i| run.list[*i].fix);
        if !done || run.stage == Stage::Mending || self.copied > 0. {
            ui.m.animating = true;
            self.copied = (self.copied - ui.dt).max(0.)
        }
        // ---- what it comes to
        let y = q.y + top + if top == 0. { 34. } else { 16. };
        let hx = q.x + 28.;
        let (sy, ink, a, b) = if run.stage == Stage::Mending {
            ("wrench", th.accent, "Solving…".to_string(), "This takes a few seconds.".to_string())
        } else if !done {
            ("stethoscope", th.accent, "Checking Simple Shell…".into(), format!("{} of {n}", (0..n).filter(|i| mark(*i) != Mark::Wait).count()))
        } else if sick.is_empty() {
            ("circle-check", green, if run.stage == Stage::Tried { "Solved. Everything is OK".into() } else { "Everything is OK".into() }, "Still something odd? Copy the report and send it to us.".into())
        } else {
            ("triangle-alert", red, if sick.len() == 1 { "1 problem was found".into() } else { format!("{} problems were found", sick.len()) }, if run.stage == Stage::Tried { "That's what is left after trying.".into() } else { "Everything else is OK.".into() })
        };
        ui.c.sym_w(sy, hx + 17., y + 22., 34., ink, 1.9);
        ui.c.text(r(hx + 50., y + 2., q.w - 110., 24.), &a, F(18., BOLD), th.text, Al::L);
        ui.c.text(r(hx + 50., y + 26., q.w - 110., 18.), &b, F(12.5, REG), th.text2, Al::L);
        // ---- the lines
        let area = r(q.x + 20., q.y + top + HEAD, q.w - 40., q.h - top - HEAD - FOOT);
        let words = area.w - 46. - 92.;
        let f = F(11.8, REG);
        let hs: Vec<f32> = (0..n).map(|i| if mark(i) == Mark::Bad { 32. + wrap(&run.list[i].what, f, words, 3).len() as f32 * 16. } else { 32. }).collect();
        let tot: f32 = hs.iter().sum::<f32>();
        let box_ = r(area.x, area.y, area.w, area.h.min(tot));
        ui.c.rr(box_, th.pane_r.clamp(0., 12.), th.group);
        ui.c.stroke(box_, th.pane_r.clamp(0., 12.), 0.8, th.pane_line);
        let id = hid("diag", 0);
        let off = ui.scroll_begin(id, box_, tot);
        let mut yy = box_.y - off;
        for i in 0..n {
            let c = &run.list[i];
            let m = mark(i);
            let g = r(box_.x, yy, box_.w, hs[i]);
            yy += hs[i];
            if g.bottom() < box_.y || g.y > box_.bottom() {
                continue;
            }
            if i > 0 {
                ui.c.rect(r(g.x + 44., g.y, g.w - 44., 0.7), th.sep)
            }
            ui.c.sym_w(c.icon, g.x + 23., g.y + 16., 16., th.text.a(if m == Mark::Off { 0.45 } else { 0.8 }), 2.);
            let nw = ui.c.text(r(g.x + 44., g.y, 260., 32.), c.name, F(13., MED), th.text.a(if m == Mark::Off { 0.6 } else { 1. }), Al::L);
            let e = r(g.right() - 92., g.y, 78., 32.);
            match m {
                Mark::Wait => ui.c.text(e, "…", F(13., SEMI), th.text3, Al::Rt),
                Mark::Ok => ui.c.text(e, "OK", F(13., BOLD), green, Al::Rt),
                Mark::Bad => ui.c.text(e, "Problem", F(13., BOLD), red, Al::Rt),
                Mark::Off => ui.c.text(e, "Off", F(13., MED), th.text3, Al::Rt),
            };
            if m == Mark::Bad {
                for (j, l) in wrap(&c.what, f, words, 3).iter().enumerate() {
                    ui.c.text(r(g.x + 44., g.y + 26. + j as f32 * 16., words + 20., 16.), l, f, th.text2, Al::L);
                }
            } else if m != Mark::Wait {
                let x = g.x + 44. + nw + 10.;
                let room = e.right() - 66. - x;
                if room > 60. {
                    ui.c.text(r(x, g.y + 0.5, room, 32.), &fit(&c.what, F(11.5, REG), room, false), F(11.5, REG), th.text3, Al::L);
                }
            }
        }
        ui.scroll_end(id, box_, tot);
        // ---- what to do about it
        let bh = if th.liquid { 30. } else if th.fam == Fam::Mac { 24. } else { 30. };
        let by = q.bottom() - 20. - bh;
        let busy = !done || run.stage == Stage::Mending;
        let ask = done && mendable && run.stage != Stage::Mending;
        let line = if busy { "" } else if ask && run.stage == Stage::Tried { "Some of it is still there. Would you like Simple Shell to try once more?" } else if ask { "Would you like Simple Shell to try to solve these issues?" } else if !sick.is_empty() { "This can't be solved from here. Copy the report and send it to us." } else { "" };
        ui.c.text(r(q.x + 22., by - 30., q.w - 44., 20.), line, F(13., SEMI), th.text, Al::L);
        if !busy {
            if ui.button(hid("dg-c", 0), r(q.x + 20., by, 116., bh), if self.copied > 0. { "Copied" } else { "Copy Report" }, false) {
                let s = format!("{:.0}x{:.0} at {:.0}%", ui.cx.screen.0 * ui.cx.scale, ui.cx.screen.1 * ui.cx.scale, ui.cx.scale * 100.);
                let t = crate::diag::report(&ui.cx.sys.host.os, th.look.name(), &s);
                ui.cx.send(Cmd::CopyText(t));
                self.copied = 2.
            }
            if ask {
                let no = ui.button(hid("dg-n", 0), r(q.right() - 20. - 2. * 112. - 10., by, 112., bh), "Not Now", false) || ui.key(Key::Esc);
                if ui.button(hid("dg-y", 0), r(q.right() - 20. - 112., by, 112., bh), "Try to Solve", true) || ui.key(Key::Enter) {
                    ui.cx.send(Cmd::Mend)
                }
                end(ui, q);
                return if no { 1 } else { act };
            }
            if ui.button(hid("dg-a", 0), r(q.right() - 20. - 2. * 112. - 10., by, 112., bh), "Check Again", false) {
                ui.cx.send(Cmd::Diagnose)
            }
            let no = ui.button(hid("dg-d", 0), r(q.right() - 20. - 112., by, 112., bh), "Done", true) || ui.key(Key::Enter) || ui.key(Key::Esc);
            end(ui, q);
            return if no { 1 } else { act };
        }
        end(ui, q);
        act
    }
}
