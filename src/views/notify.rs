//! Notification Center: notifications plus calendar, clock and system widgets.
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use chrono::{Datelike, Local, NaiveDate, Timelike};

#[derive(Default)]
pub struct Notify {
    month: i32,
    slide: f32,
}
const W: f32 = 344.;
impl Notify {
    pub fn bounds(&self, cx: &Cx) -> R {
        if cx.th.fam != Fam::Mac {
            return super::flyout::bounds(super::flyout::clock_rect(cx));
        }
        let h = cx.screen.1 - cx.th.bar_h - cx.th.panel_h;
        // GNOME hangs this from the clock in the middle
        let x = if cx.th.fam == Fam::Gnome { cx.screen.0 / 2. - W / 2. - 47. } else { cx.screen.0 - W - 54. };
        r(x, cx.th.bar_h, W + if cx.th.fam == Fam::Gnome { 94. } else { 54. }, h)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        if ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        if th.fam != Fam::Mac {
            return super::flyout::clock(ui, &mut self.month);
        }
        let b = self.bounds(ui.cx);
        self.slide = ui.anim_from(hid("ncslide", 0), 1., 0., 15.);
        if th.fam == Fam::Gnome { ui.m.shift.1 = -18. * self.slide } else { ui.m.shift.0 = 70. * self.slide }
        ui.m.ghost = self.slide;
        let x = b.x + 52.;
        let rad = if th.liquid { 24. } else { th.module_r.min(16.) };
        let notes = ui.cx.sys.notes.clone();
        let nh = |n: &Note| 46. + 15. * wrap(&n.body, F(12.5, REG), W - 82., 3).len().max(1) as f32;
        let note_total: f32 = notes.iter().map(|n| nh(n) + 9.).sum();
        let total = 16. + 36. + note_total.max(38.) + 160. + 180. + 160. + 90.;
        let widgets: Vec<_> = ui.cx.sys.plug.iter().filter_map(|o| o.widget.clone()).collect();
        let total = total + widgets.iter().map(|w| 60. + w.lines.len() as f32 * 20. + 12.).sum::<f32>();
        let id = hid("nc", 0);
        let view = r(b.x, b.y, b.w, b.h);
        let off = ui.scroll_begin(id, view, total);
        let mut y = b.y + 12. - off;
        let card = |ui: &mut Ui, q: R| ui.panel(q, rad, th.glass_module);
        // ---- notifications
        let ink = if ui.bd.luma(b.x * ui.c.s, b.y * ui.c.s, b.w * ui.c.s, 80.) < 0.6 { Col::WHITE } else { Col::BLACK.a(0.8) };
        if notes.is_empty() {
            let t = if !ui.cx.sys.notes_ok { "Notification access is off" } else { "No Notifications" };
            ui.c.text(r(x, y, W - 12., 26.), t, F(15., SEMI), ink.a(0.85), Al::C);
            y += 36.;
            if !ui.cx.sys.notes_ok {
                if ui.button(hid("allow", 0), R::center(x + W / 2. - 6., y + 6., 170., 26.), "Allow in Windows…", false) {
                    ui.cx.send(Cmd::Uri("ms-settings:privacy-notifications".into()))
                }
                y += 34.;
            }
        } else {
            ui.c.text(r(x + 4., y, 200., 26.), "Notification Center", F(15., SEMI), ink, Al::L);
            let cq = r(x + W - 12. - 26., y, 26., 26.);
            let resp = ui.click(hid("clr", 0), cq);
            ui.c.circle(cq.cx(), cq.cy(), 12., if resp.hover { th.ctl_hi } else { th.glass_module.tint.a(1.6) });
            ui.c.sym_w("x", cq.cx(), cq.cy(), 13., th.text, 2.6);
            if resp.clicked {
                ui.cx.sys.notes.clear();
                ui.cx.send(Cmd::ClearNotes)
            }
            y += 34.;
            for n in &notes {
                let q = r(x, y, W - 12., nh(n));
                card(ui, q);
                let app = ui.cx.sys.apps.iter().find(|a| a.name == n.app).cloned().unwrap_or(App { name: n.app.clone(), ..Default::default() });
                let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                ui.cx.icons.app(ui.c, &app.key, &app.name, &app.path, r(q.x + 8., q.y + 11., 42., 42.), 1., st, dk);
                ui.c.text(r(q.x + 56., q.y + 10., q.w - 110., 17.), if n.title.is_empty() { &n.app } else { &n.title }, F(13., SEMI), th.text, Al::L);
                ui.c.text(r(q.x + 56., q.y + 10., q.w - 68., 17.), &n.time, F(11., REG), th.text2, Al::Rt);
                ui.c.para(r(q.x + 56., q.y + 27., q.w - 70., 15.), &n.body, F(12.5, REG), th.text, 15., 3, Al::L);
                let resp = ui.click(hid("note", n.id as usize), q);
                if resp.hover {
                    let c = r(q.x - 5., q.y - 5., 20., 20.);
                    ui.c.circle(c.cx(), c.cy(), 9.5, th.ctl_hi);
                    ui.c.sym_w("x", c.cx(), c.cy(), 11., th.text, 2.8);
                }
                if resp.clicked {
                    ui.cx.sys.notes.retain(|x| x.id != n.id);
                    ui.cx.send(Cmd::DismissNote(n.id))
                }
                y += q.h + 9.;
            }
        }
        y += 6.;
        // ---- widgets
        let g = 12.;
        let hw = (W - 12. - g) / 2.;
        let now = Local::now();
        // date
        let q = r(x, y, hw, hw);
        card(ui, q);
        ui.c.text(r(q.x + 16., q.y + 14., q.w - 30., 16.), &now.format("%A").to_string().to_uppercase(), F(11.5, SEMI), rgb(0xff453a), Al::L);
        ui.c.text(r(q.x + 15., q.y + 30., q.w - 30., 42.), &now.day().to_string(), F(38., REG), th.text, Al::L);
        ui.c.para(r(q.x + 16., q.y + 88., q.w - 30., 16.), &format!("{}\nWeek {}", now.format("%B %Y"), now.iso_week().week()), F(12.5, MED), th.text2, 17., 3, Al::L);
        // clock
        let q = r(x + hw + g, y, hw, hw);
        card(ui, q);
        let (cx, cy, rr) = (q.cx(), q.cy(), hw / 2. - 14.);
        ui.c.circle(cx, cy, rr, if th.dark { rgb(0x1c1c1e) } else { Col::WHITE });
        for i in 0..60 {
            let a = i as f32 / 60. * std::f32::consts::TAU;
            let l = if i % 5 == 0 { 6. } else { 3. };
            ui.c.line(&[(cx + (rr - 3.) * a.cos(), cy + (rr - 3.) * a.sin()), (cx + (rr - 3. - l) * a.cos(), cy + (rr - 3. - l) * a.sin())], if i % 5 == 0 { 1.6 } else { 0.7 }, th.text.a(if i % 5 == 0 { 1. } else { 0.4 }));
        }
        let s = now.second() as f32;
        let mn = now.minute() as f32 + s / 60.;
        let hr = (now.hour() % 12) as f32 + mn / 60.;
        for (v, l, w, c) in [(hr / 12., 0.52, 4., th.text), (mn / 60., 0.80, 3., th.text), (s / 60., 0.84, 1.2, rgb(0xff9f0a))] {
            let a = v * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let t = if w < 2. { -0.16 } else { 0. };
            ui.c.line(&[(cx + rr * t * a.cos(), cy + rr * t * a.sin()), (cx + rr * l * a.cos(), cy + rr * l * a.sin())], w, c);
        }
        ui.c.circle(cx, cy, 3., rgb(0xff9f0a));
        y += hw + g;
        // calendar
        let first = {
            let m0 = now.year() * 12 + now.month0() as i32 + self.month;
            NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1).unwrap_or(now.date_naive())
        };
        let q = r(x, y, W - 12., 192.);
        card(ui, q);
        ui.c.text(r(q.x + 18., q.y + 12., 200., 18.), &first.format("%B %Y").to_string(), F(13., SEMI), rgb(0xff453a), Al::L);
        for (i, s) in ["chevron-left", "chevron-right"].iter().enumerate() {
            let b = r(q.right() - 58. + i as f32 * 24., q.y + 10., 22., 22.);
            let resp = ui.click(hid(s, 3), b);
            if resp.hover {
                ui.c.circle(b.cx(), b.cy(), 11., th.hover)
            }
            ui.c.sym_w(s, b.cx(), b.cy(), 14., th.text2, 2.6);
            if resp.clicked {
                self.month += i as i32 * 2 - 1
            }
        }
        let cw = (q.w - 24.) / 7.;
        for (i, d) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
            ui.c.text(r(q.x + 12. + i as f32 * cw, q.y + 36., cw, 16.), d, F(10.5, SEMI), th.text2, Al::C);
        }
        let start = first.weekday().num_days_from_sunday() as i64;
        for i in 0..42i64 {
            let d = first + chrono::Duration::days(i - start);
            if d.month() != first.month() {
                continue;
            }
            let c = r(q.x + 12. + (i % 7) as f32 * cw, q.y + 53. + (i / 7) as f32 * 22., cw, 22.);
            let today = d == now.date_naive();
            if today {
                ui.c.circle(c.cx(), c.cy(), 10.5, rgb(0xff453a));
            }
            ui.c.text(c, &d.day().to_string(), F(12., if today { SEMI } else { REG }), if today { Col::WHITE } else if i % 7 == 0 || i % 7 == 6 { th.text2 } else { th.text }, Al::C);
        }
        y += 192. + g;
        // system
        let q = r(x, y, W - 12., 118.);
        card(ui, q);
        let sy = &ui.cx.sys;
        let disk = sy.drives.first().map_or(0., |d| 1. - d.free as f32 / d.total.max(1) as f32);
        let mut rings = vec![("cpu", "CPU", sy.cpu, rgb(0x32d74b)), ("memory-stick", "Memory", sy.mem, rgb(0x0a84ff)), ("hard-drive", "Disk", disk, rgb(0xff9f0a))];
        if let Some((p, _)) = sy.battery {
            rings.push(("battery", "Battery", p as f32 / 100., rgb(0x30d158)))
        }
        let cw = q.w / rings.len() as f32;
        for (i, (s, n, v, col)) in rings.into_iter().enumerate() {
            let c = q.x + cw * (i as f32 + 0.5);
            ui.c.ring(c, q.y + 44., 25., 5.5, th.text.a(0.12));
            let v = ui.anim(hid(n, 7), v, 8.);
            let a0 = -std::f32::consts::FRAC_PI_2;
            ui.c.arc(c, q.y + 44., 25., a0, a0 + std::f32::consts::TAU * v.max(0.01), 5.5, col);
            ui.c.sym(s, c, q.y + 44., 18., th.text.a(0.8));
            ui.c.text(r(c - cw / 2., q.y + 80., cw, 24.), &format!("{n} {:.0}%", v * 100.), F(11.5, MED), th.text2, Al::C);
        }
        y += 118. + g;
        for w in widgets {
            let q = r(x, y, W - 12., 48. + w.lines.len() as f32 * 20. + if w.progress.is_some() { 12. } else { 0. });
            card(ui, q);
            ui.c.text(r(q.x + 18., q.y + 11., q.w - 36., 18.), &w.title, F(12.5, SEMI), th.text2, Al::L);
            for (i, (a, b)) in w.lines.iter().enumerate() {
                let l = r(q.x + 18., q.y + 34. + i as f32 * 20., q.w - 36., 20.);
                ui.c.text(l, a, F(13., REG), th.text, Al::L);
                ui.c.text(l, b, F(13., SEMI), th.text, Al::Rt);
            }
            if let Some(p) = w.progress {
                let l = r(q.x + 18., q.bottom() - 20., q.w - 36., 6.);
                ui.c.rr(l, 3., th.text.a(0.14));
                ui.c.rr(r(l.x, l.y, (l.w * p).max(6.), 6.), 3., th.accent);
            }
            y += q.h + g;
        }
        ui.scroll_end(id, view, total);
        let _ = y;
    }
}

/// A brief banner for notices from plugins.
pub struct Toast {
    pub app: String,
    pub title: String,
    pub body: String,
    pub icon: String,
    t: f32,
    /// Frames are few while nothing moves, so time comes from the clock
    seen: Option<std::time::Instant>,
    pub done: bool,
    /// Waits for an answer: what the blue button does
    pub ask: Option<Cmd>,
    /// What the other button does
    pub no: Option<Cmd>,
    /// Their labels
    pub words: (String, String),
}
impl Toast {
    pub fn new(app: &str, title: &str, body: &str) -> Toast {
        Toast { app: app.into(), title: title.into(), body: body.into(), icon: "puzzle".into(), t: 0., seen: None, done: false, ask: None, no: None, words: ("Update".into(), "Later".into()) }
    }
    /// Offers a new version and stays until it is answered.
    pub fn update(version: &str) -> Toast {
        Toast { icon: "download".into(), ask: Some(Cmd::UpdateInstall), ..Toast::new("Software Update", "Do you wish to update?", &format!("Simple Shell {} is ready to install.", crate::update::pretty(version))) }
    }
    /// A word from Simple Shell Defender, with a question if there is one: the label and action of each button.
    pub fn shield(title: &str, body: &str, ask: Option<((String, Cmd), (String, Cmd))>) -> Toast {
        let mut t = Toast { icon: "shield".into(), ..Toast::new("Simple Shell Defender", title, body) };
        if let Some((y, n)) = ask {
            t.words = (y.0, n.0);
            (t.ask, t.no) = (Some(y.1), Some(n.1))
        }
        t
    }
    /// Longer texts take a second and third line.
    fn lines(&self) -> Vec<String> {
        let mut l = wrap(&self.body, F(12.5, REG), 256., 3);
        l.truncate(3);
        l
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let more = if self.ask.is_some() { 42. } else { 0. } + 16. * (self.lines().len().max(1) - 1) as f32;
        let y = if cx.th.fam.panel() { cx.screen.1 - cx.th.panel_h - 92. - more } else { cx.th.bar_h + 8. };
        let x = if cx.th.fam == Fam::Gnome { cx.screen.0 / 2. - 170. } else { cx.screen.0 - 352. };
        r(x - 46., y - 8., 398., 140. + more)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        // a question waits at the point where a message has just slid in
        let now = std::time::Instant::now();
        let dt = self.seen.replace(now).map_or(ui.dt, |s| (now - s).as_secs_f32().clamp(ui.dt.min(0.02), 0.5));
        self.t = if self.ask.is_some() && self.t < 5.4 { (self.t + dt).min(1.) } else { self.t + dt };
        let b = self.bounds(ui.cx);
        let s = ui.anim_from(hid("toast", 0), 1., if self.t > 5.4 { 1. } else { 0. }, 13.);
        if th.fam == Fam::Gnome { ui.m.shift.1 = -40. * s } else { ui.m.shift.0 = 90. * s }
        ui.m.ghost = s;
        let lines = self.lines();
        let extra = 16. * (lines.len().max(1) - 1) as f32;
        let q = r(b.x + 46., b.y + 8., 340., extra + if self.ask.is_some() { 116. } else { 74. });
        ui.panel(q, if th.liquid { 24. } else { th.module_r.min(16.) }, th.glass_menu);
        let i = r(q.x + 14., q.y + 17., 40., 40.);
        let (a, z) = if self.icon == "shield" { (0x4ad08a, 0x1a9a6a) } else { (0xffb84a, 0xf0802a) };
        ui.c.rr_grad(i, 10f32.min(th.ctl_r), rgb(a), rgb(z), false);
        ui.c.sym(&self.icon, i.cx(), i.cy(), 22., Col::WHITE);
        ui.c.text(r(q.x + 66., q.y + 12., q.w - 80., 16.), &self.app, F(11.5, REG), th.text2, Al::L);
        ui.c.text(r(q.x + 66., q.y + 27., q.w - 80., 18.), &self.title, F(13.5, SEMI), th.text, Al::L);
        for (k, l) in lines.iter().enumerate() {
            ui.c.text(r(q.x + 66., q.y + 45. + 16. * k as f32, q.w - 80., 18.), l, F(12.5, REG), th.text, Al::L);
        }
        if let Some(c) = self.ask.clone() {
            let w = (q.w - 66. - 14. - 8.) / 2.;
            if ui.button(hid("tst-no", 0), r(q.x + 66., q.y + 74. + extra, w, 28.), &self.words.1.clone(), false) {
                self.t = 5.5;
                if let Some(n) = self.no.take() {
                    ui.cx.send(n)
                }
            }
            if ui.button(hid("tst-yes", 0), r(q.x + 74. + w, q.y + 74. + extra, w, 28.), &self.words.0.clone(), true) {
                self.t = 5.5;
                self.ask = None;
                ui.cx.send(c)
            }
        } else if ui.click(hid("toastc", 0), q).clicked {
            self.t = 5.5
        }
        ui.m.animating = self.t < 0.8 || self.t > 5.3;
        ui.m.blink = true;
        self.done = self.t > 5.4 && s > 0.98;
    }
}
