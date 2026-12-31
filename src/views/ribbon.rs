//! The Time Ribbon: a day as one long band. The pointer walks along it, and above it lies what was open just then.
use crate::gfx::*;
use crate::ribbon::{Book, Span};
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

const PAD: f32 = 40.;
const DAY: i64 = 86_400;
pub struct Ribbon {
    pub book: Arc<Book>,
    /// Midnight before the day that is seen, and the moment that is looked at
    day: i64,
    t: i64,
    /// Chosen with the keys: a card
    sel: usize,
    /// The way in: 0 to 1
    k: f32,
    /// Days pass sideways: how far the band still is from its place
    slide: f32,
    /// The ways to forget are out
    more: bool,
}
pub fn now() -> i64 { chrono::Local::now().naive_local().and_utc().timestamp() }
pub fn hue(key: &str) -> Col {
    // the same app has the same color every day
    const L: [u32; 12] = [0x0a84ff, 0x30d158, 0xff9f0a, 0xff375f, 0xbf5af2, 0x64d2ff, 0xffd60a, 0x5e5ce6, 0xff6b4a, 0x00c7be, 0xac8e68, 0x7ed957];
    rgb(L[(key.bytes().fold(5381u32, |a, b| a.wrapping_mul(33) ^ b as u32) >> 3) as usize % L.len()])
}
fn hm(ui: &Ui, t: i64) -> String {
    let (h, m) = (t.rem_euclid(DAY) / 3600, t.rem_euclid(3600) / 60);
    if ui.cx.cfg.clock_24h { format!("{h}:{m:02}") } else { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) }
}
fn long(d: i64, today: i64) -> String {
    match (today - d) / DAY {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => chrono::DateTime::from_timestamp(d, 0).map_or(String::new(), |t| t.format("%A, %B %-d").to_string()),
    }
}
impl Ribbon {
    pub fn new(book: Arc<Book>, at: Option<i64>) -> Ribbon {
        let t = at.unwrap_or_else(now);
        Ribbon { book, day: t.div_euclid(DAY) * DAY, t, sel: 0, k: 0., slide: 0., more: false }
    }
    pub fn place(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let ww = (w - 80.).min(1180.);
        let low = if cx.cfg.dock_pos == crate::config::DockPos::Bottom && !cx.cfg.dock_autohide { cx.cfg.dock_size + 34. } else { 24. };
        r((w - ww) / 2., (h - low - 330.).max(cx.th.bar_h + 10.), ww, 320.)
    }
    pub fn bounds(cx: &Cx) -> R { Self::place(cx).inset(-PAD) }
    fn go(&mut self, by: i64) {
        if let Some(d) = self.book.next_day(self.day, by) {
            (self.day, self.sel, self.slide) = (d, 0, by as f32 * 70.);
            let l = self.book.day(d);
            self.t = if by < 0 { l.last().map_or(d, |s| s.to) } else { l.first().map_or(d, |s| s.from) }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = Self::place(ui.cx);
        if ui.key(Key::Esc) { ui.cx.send(Cmd::Dismiss) }
        let rad = if th.liquid { 32. } else { th.panel_r.min(14.) };
        if !ui.cx.cfg.ribbon {
            let q = R::center(q.cx(), q.bottom() - 124., 470., 248.);
            ui.panel(q, rad, th.glass_menu);
            ui.c.sym_w("history", q.cx(), q.y + 38., 30., th.text.a(0.8), 1.8);
            ui.c.text(r(q.x + 20., q.y + 62., q.w - 40., 24.), "Time Ribbon", F(17., SEMI), th.text, Al::C);
            ui.c.para(r(q.x + 36., q.y + 92., q.w - 72., 90.), "Go back to a moment and open again what you had open then. It writes down the names of apps, windows and files. It takes no pictures and skips private windows and password apps. Everything stays on this PC, locked to your account, and is gone after two weeks.", F(12.5, REG), th.text2, 17., 6, Al::C);
            if ui.button(hid("rbon", 0), R::center(q.cx(), q.bottom() - 32., 130., 30.), "Turn On", true) || ui.key(Key::Enter) { ui.cx.send(Cmd::App("ribbon-on".into(), String::new())) }
            return
        }
        if self.k < 1. { self.k = (self.k + ui.dt / 0.45).min(1.); ui.m.animating = true }
        ui.panel(q, rad, th.glass_menu);
        let today = now().div_euclid(DAY) * DAY;
        // ---- the head: which day, which moment
        let y = q.y + 16.;
        let title = long(self.day, today);
        let tw = measure(&title, F(17., SEMI));
        ui.c.text(r(q.x + 26., y, 300., 26.), &title, F(17., SEMI), th.text, Al::L);
        for (i, by) in [-1i64, 1].into_iter().enumerate() {
            let b = R::center(q.x + 26. + tw + 26. + i as f32 * 30., y + 13., 26., 26.);
            let can = self.book.next_day(self.day, by).is_some();
            let o = ui.click(hid("rbday", i), b);
            if o.hover && can { ui.c.circle(b.cx(), b.cy(), 13., th.hover) }
            ui.c.sym_w(if by < 0 { "chevron-left" } else { "chevron-right" }, b.cx(), b.cy(), 15., th.text.a(if can { 0.85 } else { 0.25 }), 2.4);
            if o.clicked && can { self.go(by) }
        }
        let more = R::center(q.right() - 34., y + 13., 28., 28.);
        let o = ui.click(hid("rbmore", 0), more);
        if o.hover { ui.c.circle(more.cx(), more.cy(), 14., th.hover) }
        ui.c.sym_w("ellipsis", more.cx(), more.cy(), 17., th.text.a(0.85), 2.2);
        if o.clicked { self.more ^= true }
        // ---- the band: from the first thing of the day to the last, never less than an hour
        let l: Vec<Span> = self.book.day(self.day).to_vec();
        let end = if self.day == today { now() } else { l.last().map_or(self.day + DAY, |s| s.to) };
        // a short day begins earlier rather than showing what hasn't been yet
        let a = (l.first().map_or(end, |s| s.from).min(end - 3600) - 600).div_euclid(900) * 900;
        let b = end + (end - a) / 60;
        if self.slide.abs() > 0.4 && !ui.cx.cfg.calm() { self.slide *= (-13. * ui.dt).exp(); ui.m.animating = true } else { self.slide = 0. }
        let band = r(q.x + 26. + self.slide, q.bottom() - 92., q.w - 52., 42.);
        let at = |t: i64| band.x + (t - a) as f32 / (b - a) as f32 * band.w;
        let grab = band.inset(-14.);
        if ui.i.inside && grab.has(ui.i.mouse) || ui.m.active == hid("rbband", 0) {
            let t = a + ((ui.i.mouse.0 - band.x) / band.w).clamp(0., 1.).mul_add((b - a) as f32, 0.) as i64;
            if t != self.t { (self.t, self.sel) = (t, 0) }
        }
        ui.click(hid("rbband", 0), grab);
        let wheel = if grab.has(ui.i.mouse) { ui.i.wheel } else { 0. };
        if wheel.abs() > 0.4 && self.slide == 0. { self.go(if wheel > 0. { -1 } else { 1 }) }
        // from one piece to the next
        if ui.key(Key::Left) { if let Some(s) = l.iter().rev().find(|s| (s.from + s.to) / 2 < self.t - 1) { (self.t, self.sel) = ((s.from + s.to) / 2, 0) } else { self.go(-1) } }
        if ui.key(Key::Right) { if let Some(s) = l.iter().find(|s| (s.from + s.to) / 2 > self.t + 1) { (self.t, self.sel) = ((s.from + s.to) / 2, 0) } else { self.go(1) } }
        self.t = self.t.clamp(a, b);
        ui.c.rr(band, 13., th.text.a(if th.dark { 0.10 } else { 0.07 }));
        // it unrolls once, from now backwards
        let shown = band.right() - band.w * ease_out(self.k);
        for s in &l {
            let (x0, x1) = (at(s.from), at(s.to.max(s.from + 20)));
            if x1 < shown { continue }
            let w = (x1 - x0).max(2.2);
            let near = s.from <= self.t && self.t <= s.to;
            let lift = if near { 4. } else { 0. };
            let p = r(x0, band.y + 5. - lift, w - if w > 5. { 1.2 } else { 0. }, band.h - 10. + 2. * lift);
            let c = hue(&s.key);
            let k = (p.w / 2.).min(7.);
            ui.c.rr_grad(p, k, c.mix(Col::WHITE, 0.24), c.mix(Col::BLACK, 0.06), false);
            if p.w > 34. {
                let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                ui.cx.icons.app(ui.c, &s.key, &s.app, &s.exe, R::center(p.x + 17., p.cy(), 21., 21.), 1., st, dk)
            }
        }
        // the hours
        let step = [900, 1800, 3600, 7200, 10_800, 14_400].into_iter().find(|s| band.w / ((b - a) as f32 / *s as f32) > 66.).unwrap_or(21_600);
        let mut t = (a + step - 1).div_euclid(step) * step;
        while t < b {
            let x = at(t);
            ui.c.rect(r(x, band.bottom() + 3., 0.8, 4.), th.text.a(0.3));
            ui.c.text(r(x - 36., band.bottom() + 8., 72., 14.), &hm(ui, t).replace(":00 ", " "), F(10.5, REG), th.text2, Al::C);
            t += step
        }
        // where one is
        let x = at(self.t);
        ui.c.rr(r(x - 1.3, band.y - 7., 2.6, band.h + 14.), 1.3, th.text.a(0.92));
        let s = hm(ui, self.t);
        let pw = measure(&s, F(12., SEMI)) + 18.;
        let p = r((x - pw / 2.).clamp(q.x + 18., q.right() - 18. - pw), band.y - 32., pw, 22.);
        ui.c.rr(p, 11., th.text.a(0.92));
        ui.c.text(p, &s, F(12., SEMI), if th.dark { Col::BLACK } else { Col::WHITE }, Al::C);
        // ---- what was open then
        let list: Vec<Span> = self.book.around(self.t, 1500).into_iter().take(((q.w - 40.) / 176.).floor() as usize).cloned().collect();
        let top = q.y + 56.;
        if self.more {
            let f = |a: i64, b: i64| Cmd::App("ribbon-forget".into(), format!("{a} {b}"));
            let n = now();
            ui.c.text(r(q.x, top + 14., q.w, 22.), "Forget what was written down", F(14., SEMI), th.text, Al::C);
            let l = [("The Last Hour", f(n - 3600, n + 60)), ("This Day", f(self.day, self.day + DAY - 1)), ("Everything", f(0, n + 60)), ("Turn Off and Forget", Cmd::App("ribbon-off".into(), String::new()))];
            for (i, (t, c)) in l.into_iter().enumerate() {
                if ui.button(hid("rbforget", i), r(q.cx() - 318. + i as f32 * 160., top + 52., 150., 30.), t, false) { ui.cx.send(c); self.more = false }
            }
            return
        }
        if list.is_empty() {
            ui.c.text(r(q.x, top, q.w, 120.), if l.is_empty() { "Nothing yet. It fills up while you work." } else { "Nothing was open then" }, F(14., MED), th.text2, Al::C);
            return
        }
        let n = list.len();
        if ui.key(Key::Tab) { self.sel = (self.sel + 1) % n }
        self.sel = self.sel.min(n - 1);
        let cw = 166.;
        let x0 = q.x + 26.;
        for (i, s) in list.iter().enumerate() {
            let c = r(x0 + i as f32 * (cw + 10.), top, cw, 122.);
            let o = ui.click(hid("rbcard", i), c);
            if o.hover { self.sel = i }
            let on = i == self.sel;
            ui.c.rr(c, 18., th.text.a(if on { 0.14 } else { 0.07 }));
            let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, &s.key, &s.app, &s.exe, r(c.x + 12., c.y + 11., 34., 34.), 1., st, dk);
            ui.c.text(r(c.x + 54., c.y + 12., cw - 62., 16.), &fit(&s.app, F(11.5, MED), cw - 62., true), F(11.5, MED), th.text2, Al::L);
            ui.c.text(r(c.x + 54., c.y + 28., cw - 62., 16.), &hm(ui, s.from), F(11., REG), th.text2, Al::L);
            let name = if s.file.is_empty() { short(&s.title, &s.app) } else { s.file.rsplit(['\\', '/']).next().unwrap_or(&s.file).to_string() };
            for (j, l) in wrap(&crate::tongue::own(&name), F(12.8, SEMI), cw - 24., 3).iter().enumerate() { ui.c.text(r(c.x + 12., c.y + 54. + j as f32 * 17., cw - 24., 17.), l, F(12.8, SEMI), th.text, Al::L); }
            if o.clicked || on && ui.key(Key::Enter) { ui.cx.send(Cmd::Dismiss); ui.cx.send(back(s)) }
        }
        // all of it at once
        if n > 1 {
            let t = "Open All";
            let bw = 92.;
            if ui.button(hid("rball", 0), r(more.x - bw - 12., y - 1., bw, 28.), t, false) {
                ui.cx.send(Cmd::Dismiss);
                for s in list.iter().rev() { ui.cx.send(back(s)) }
            }
        }
    }
}
/// A title without the app's own name at its end.
fn short(t: &str, app: &str) -> String {
    for d in [" - ", " – ", " — ", " | "] {
        if let Some((a, b)) = t.rsplit_once(d) { if !a.trim().is_empty() && (b.eq_ignore_ascii_case(app) || app.to_lowercase().contains(&b.to_lowercase()) || b.to_lowercase().contains(&app.to_lowercase())) { return a.into() } }
    }
    t.into()
}
/// What brings it back: the file, or the app.
fn back(s: &Span) -> Cmd { Cmd::App("ribbon-back".into(), serde_json::to_string(s).unwrap_or_default()) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_get_shorter() {
        assert_eq!(short("Trip plan - Google Docs - Microsoft Edge", "Microsoft Edge"), "Trip plan - Google Docs");
        assert_eq!(short("Edge", "Edge"), "Edge");
        assert_eq!(short("A - B", "Notepad"), "A - B")
    }
}
