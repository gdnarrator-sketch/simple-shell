//! Control Center.
use super::menubar::wifi;
use crate::config::{Fam, Mode};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct Control;
const W: f32 = 320.;
impl Control {
    pub fn bounds(&self, cx: &Cx) -> R {
        if cx.th.fam != Fam::Mac {
            return super::flyout::bounds(super::flyout::tray_rect(cx));
        }
        let h = if cx.th.liquid { 470. } else { 452. };
        let y = Self::top(cx);
        let up = if cx.th.fam.panel() { 50. } else { y - cx.th.bar_h };
        r(cx.screen.0 - W - 12. - 50., y - up, W + 62., h + up + 56.)
    }
    fn top(cx: &Cx) -> f32 {
        if cx.th.fam.panel() { cx.screen.1 - cx.th.panel_h - 456. } else { cx.th.bar_h + 7. }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = r(ui.cx.screen.0 - W - 12., Self::top(ui.cx), W, 0.);
        if ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        if th.fam != Fam::Mac {
            return super::flyout::tray(ui);
        }
        if th.liquid {
            self.liquid(ui, q)
        } else {
            self.classic(ui, q)
        }
    }
    fn module(&self, ui: &mut Ui, q: R, rad: f32) {
        let th = ui.cx.th.clone();
        if th.liquid {
            ui.panel(q, rad, th.glass_module);
        } else {
            ui.c.rr(q, rad, if th.dark { Col::WHITE.a(0.09) } else if th.fam == crate::config::Fam::Mac { Col::WHITE.a(0.50) } else { Col::BLACK.a(0.055) });
            ui.c.stroke(q, rad, 0.5, if th.dark { Col::WHITE.a(0.10) } else { Col::BLACK.a(0.07) });
        }
    }
    fn dot(&self, ui: &mut Ui, id: u64, cx: f32, cy: f32, d: f32, sym: &str, on: bool, col: Col) -> bool {
        let th = ui.cx.th.clone();
        let t = ui.anim(id, on as u8 as f32, 18.);
        let q = R::center(cx, cy, d, d);
        let resp = ui.click(id, q);
        ui.c.circle(cx, cy, d / 2., th.text.a(0.14).mix(col, t));
        if resp.held {
            ui.c.circle(cx, cy, d / 2., Col::BLACK.a(0.15))
        }
        let ink = if on { Col::WHITE } else { th.text.a(0.85) };
        if sym == "wifi" {
            wifi(ui.c, cx, cy + 5.4 * d / 28., d / 27., 3, ink)
        } else {
            ui.c.sym_w(sym, cx, cy, d * 0.56, ink, 2.1);
        }
        resp.clicked
    }
    fn fat_slider(&self, ui: &mut Ui, id: u64, q: R, v: &mut f32, sym: &str) -> bool {
        let th = ui.cx.th.clone();
        let resp = ui.click(id, q.inset(-3.));
        let mut ch = false;
        if resp.down || (ui.m.active == id && ui.i.down) {
            let n = ((ui.i.mouse.0 - q.x - q.h / 2.) / (q.w - q.h)).clamp(0., 1.);
            ch = (n - *v).abs() > 0.001;
            *v = n
        }
        if th.liquid {
            let t = r(q.x + 26., q.cy() - 3., q.w - 52., 6.);
            ui.c.rr(t, 3., th.text.a(0.16));
            ui.c.rr(r(t.x, t.y, t.w * *v, 6.), 3., if th.dark { Col::WHITE.a(0.92) } else { th.accent });
            let k = R::center(t.x + t.w * v.clamp(0.03, 0.97), q.cy(), 25., 16.);
            ui.c.shadow(k, 8., 5., 1., Col::BLACK.a(0.35));
            ui.c.rr(k, 8., Col::WHITE);
            ui.c.sym_w(sym, q.x + 9., q.cy(), 15., th.text.a(0.75), 2.1);
            ui.c.sym_w(if sym == "sun" { "*sun" } else { "volume-2" }, q.right() - 9., q.cy(), 17., th.text.a(0.75), 2.1);
        } else {
            let rad = q.h / 2.;
            ui.c.rr(q, rad, th.text.a(0.13));
            let w = q.h + (q.w - q.h) * *v;
            ui.c.rr(r(q.x, q.y, w, q.h), rad, if th.dark { rgb(0xe8e8ea) } else { Col::WHITE });
            let k = r(q.x + w - q.h, q.y, q.h, q.h);
            ui.c.shadow(k, rad, 4., 0., Col::BLACK.a(0.35));
            ui.c.circle(k.cx(), k.cy(), rad, Col::WHITE);
            ui.c.stroke(q, rad, 0.5, Col::BLACK.a(0.12));
            ui.c.sym_w(sym, q.x + 12., q.cy(), 13., rgb(0x6e6e73), 2.2);
        }
        ch
    }
    fn sliders(&self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let th = ui.cx.th.clone();
        let (mh, rad) = (62., if th.liquid { 24. } else { th.module_r.min(16.) });
        let mut row = |ui: &mut Ui, me: &Self, id: &str, label: &str, v: Option<f32>, sym: &str| -> Option<f32> {
            let q = r(x, y, w, mh);
            me.module(ui, q, rad);
            ui.c.text(r(q.x + 14., q.y + 7., 200., 18.), label, F(12.5, SEMI), th.text, Al::L);
            let s = r(q.x + 14., q.y + if th.liquid { 32. } else { 31. }, q.w - 28., if th.liquid { 18. } else { 21. });
            y += mh + 10.;
            match v {
                Some(mut v) => me.fat_slider(ui, hid(id, 0), s, &mut v, sym).then_some(v),
                None => {
                    ui.c.text(s, if label == "Sound" { "No output device" } else { "Not adjustable on this display" }, F(12., REG), th.text2, Al::L);
                    None
                }
            }
        };
        let br = ui.cx.sys.brightness;
        if let Some(v) = row(ui, self, "cc-br", "Display", br, "sun") {
            ui.cx.sys.brightness = Some(v);
            ui.cx.send(Cmd::Brightness(v))
        }
        let s = ui.cx.sys.clone();
        let sym = if s.muted { "volume-x" } else { "volume-1" };
        if let Some(v) = row(ui, self, "cc-vol", "Sound", s.audio.then_some(if s.muted { 0. } else { s.volume }), sym) {
            ui.cx.sys.volume = v;
            if ui.cx.sys.muted {
                ui.cx.sys.muted = false;
                ui.cx.send(Cmd::Mute(false))
            }
            ui.cx.send(Cmd::Volume(v))
        }
        y
    }
    pub(super) fn media(&self, ui: &mut Ui, q: R, square: bool) {
        let th = ui.cx.th.clone();
        let md = ui.cx.sys.media.clone();
        let (t, a, on) = md.as_ref().map_or(("Not Playing".into(), String::new(), false), |m| (m.title.clone(), m.artist.clone(), m.playing));
        let art = md.as_ref().and_then(|m| m.art.clone());
        let ar = if square { r(q.x + 14., q.y + 14., 40., 40.) } else { r(q.x + 10., q.y + 10., 40., 40.) };
        match art {
            Some(p) => ui.c.cover(&p, ar, 8.),
            None => {
                ui.c.rr_grad(ar, 8., th.text.a(0.10), th.text.a(0.16), false);
                ui.c.sym("music", ar.cx(), ar.cy(), 19., th.text2)
            }
        }
        let bt = |ui: &mut Ui, x: f32, y: f32, s: &str, sz: f32, c: Cmd| {
            let id = hid(s, 40);
            let b = R::center(x, y, 32., 32.);
            let resp = ui.click(id, b);
            if resp.hover && md.is_some() {
                ui.c.circle(x, y, 16., th.text.a(0.09));
            }
            ui.c.sym_w(s, x, y, sz, if md.is_some() { th.text } else { th.text3 }, 1.6);
            if resp.clicked && md.is_some() {
                ui.cx.send(c)
            }
        };
        let pp = if on { "*pause" } else { "*play" };
        if square {
            ui.c.text(r(q.x + 14., q.y + 60., q.w - 28., 17.), &t, F(12.5, SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 14., q.y + 76., q.w - 28., 16.), &a, F(11.5, REG), th.text2, Al::L);
            let y = q.bottom() - 25.;
            bt(ui, q.cx() - 42., y, "*skip-back", 17., Cmd::Prev);
            bt(ui, q.cx(), y, pp, 22., Cmd::PlayPause);
            bt(ui, q.cx() + 42., y, "*skip-forward", 17., Cmd::Next);
        } else {
            let tw = q.w - 150.;
            ui.c.text(r(q.x + 60., q.y + 13., tw, 17.), &t, F(12.5, SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 60., q.y + 30., tw, 16.), &a, F(11.5, REG), th.text2, Al::L);
            bt(ui, q.right() - 58., q.cy(), pp, 19., Cmd::PlayPause);
            bt(ui, q.right() - 25., q.cy(), "*skip-forward", 17., Cmd::Next);
        }
    }
    pub(super) fn dark(ui: &mut Ui) {
        let d = ui.cx.th.dark;
        ui.cx.cfg.mode = if d { Mode::Light } else { Mode::Dark }
    }
    pub(super) fn conn(ui: &Ui) -> [(&'static str, &'static str, String, bool, Option<Cmd>); 2] {
        let s = &ui.cx.sys;
        let wf = match &s.wifi {
            Some(w) => ("wifi", "Wi-Fi", if !w.on { "Off".into() } else if w.ssid.is_empty() { "Not Connected".into() } else { w.ssid.clone() }, w.on, Some(Cmd::Wifi(!w.on))),
            None => ("ethernet-port", "Ethernet", if s.online { "Connected".into() } else { "Not Connected".to_string() }, s.online, Some(Cmd::Settings("Network".into()))),
        };
        let bt = match s.bluetooth {
            Some(b) => ("bluetooth", "Bluetooth", if b { "On" } else { "Off" }.to_string(), b, Some(Cmd::Bluetooth(!b))),
            None => ("bluetooth", "Bluetooth", "Not Available".into(), false, None),
        };
        [wf, bt]
    }
    pub(super) fn toggle_conn(ui: &mut Ui, i: usize, c: Option<Cmd>) {
        // reflect the change at once; the poller confirms it
        if i == 0 {
            if let Some(w) = &mut ui.cx.sys.wifi {
                w.on = !w.on
            }
        } else if let Some(b) = &mut ui.cx.sys.bluetooth {
            *b = !*b
        }
        if let Some(c) = c {
            ui.cx.send(c)
        }
    }
    fn liquid(&self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let g = 12.;
        let u = (q.w - 3. * g) / 4.;
        let two = u * 2. + g;
        let cell = |c: usize, rw: usize, w: f32, h: f32| r(q.x + c as f32 * (u + g), q.y + rw as f32 * (u + g), w, h);
        let blue = th.accent;
        for (i, (sym, n, s, on, c)) in Self::conn(ui).into_iter().enumerate() {
            let b = cell(0, i, two, u);
            self.module(ui, b, u / 2.);
            if self.dot(ui, hid(n, 0), b.x + u / 2., b.cy(), 42., sym, on, blue) {
                Self::toggle_conn(ui, i, c)
            }
            ui.c.text(r(b.x + 59., b.cy() - 17., b.w - 68., 17.), n, F(12.5, SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 59., b.cy(), b.w - 68., 16.), &s, F(11.5, REG), th.text2, Al::L);
        }
        let b = cell(2, 0, two, two);
        self.module(ui, b, 26.);
        self.media(ui, b, true);
        let b = cell(0, 2, two, u);
        self.module(ui, b, u / 2.);
        let f = ui.cx.cfg.quiet();
        if self.dot(ui, hid("focus", 0), b.x + u / 2., b.cy(), 42., "*moon", f, rgb(0x5e5ce6)) {
            ui.cx.cfg.hush()
        }
        ui.c.text(r(b.x + 59., b.cy() - 9., b.w - 68., 17.), if ui.cx.cfg.silent { "Silent" } else { "Focus" }, F(12.5, SEMI), th.text, Al::L);
        let round = |ui: &mut Ui, me: &Self, c: usize, rw: f32, sym: &str, on: bool| -> bool {
            let b = r(q.x + c as f32 * (u + g), rw, u, u);
            me.module(ui, b, u / 2.);
            let resp = ui.click(hid(sym, 88), b);
            if on {
                ui.c.circle(b.cx(), b.cy(), u / 2. - 1., Col::WHITE);
            }
            if resp.hover {
                ui.c.circle(b.cx(), b.cy(), u / 2. - 1., th.text.a(0.06));
            }
            ui.c.sym_w(sym, b.cx(), b.cy(), 24., if on { rgb(0x1c1c1e) } else { th.text.a(0.88) }, 1.9);
            resp.clicked
        };
        let y2 = q.y + 2. * (u + g);
        if round(ui, self, 2, y2, "contrast", th.dark) {
            Self::dark(ui)
        }
        if round(ui, self, 3, y2, "airplay", false) {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(Cmd::Keys(vec![0x5B, b'K']))
        }
        let y = self.sliders(ui, q.x, q.y + 3. * (u + g), q.w);
        let y = y + 2.;
        for (i, (s, c)) in [("camera", Cmd::Keys(vec![0x5B, 0x10, b'S'])), ("calculator", Cmd::Uri("calculator:".into())), ("lock", Cmd::Lock), ("settings", Cmd::Settings("Control Center".into()))].into_iter().enumerate() {
            if round(ui, self, i, y, s, false) {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(c)
            }
        }
    }
    fn classic(&self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let p = r(q.x, q.y, q.w, 446.);
        ui.panel(p, th.panel_r, th.glass_menu);
        let i = p.inset(10.);
        let half = (i.w - 10.) / 2.;
        let b = r(i.x, i.y, half, 134.);
        self.module(ui, b, th.module_r.min(16.));
        for (k, (sym, n, s, on, c)) in Self::conn(ui).into_iter().enumerate() {
            let y = b.y + 26. + k as f32 * 41.;
            if self.dot(ui, hid(n, 0), b.x + 25., y, 28., sym, on, th.accent) {
                Self::toggle_conn(ui, k, c)
            }
            ui.c.text(r(b.x + 46., y - 16., b.w - 52., 17.), n, F(12.5, SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 46., y - 1., b.w - 52., 15.), &s, F(11., REG), th.text2, Al::L);
        }
        let y = b.y + 108.;
        if self.dot(ui, hid("cast", 0), b.x + 25., y, 28., "cast", false, th.accent) {
            ui.cx.send(Cmd::Uri("ms-settings:crossdevice".into()))
        }
        ui.c.text(r(b.x + 46., y - 16., b.w - 52., 17.), "Nearby Sharing", F(12.5, SEMI), th.text, Al::L);
        ui.c.text(r(b.x + 46., y - 1., b.w - 52., 15.), "Settings", F(11., REG), th.text2, Al::L);
        let f = r(i.x + half + 10., i.y, half, 62.);
        self.module(ui, f, th.module_r.min(16.));
        let on = ui.cx.cfg.quiet();
        if self.dot(ui, hid("focus", 0), f.x + 25., f.cy(), 28., "*moon", on, rgb(0x5e5ce6)) {
            ui.cx.cfg.hush()
        }
        ui.c.text(r(f.x + 46., f.cy() - 9., 90., 17.), if ui.cx.cfg.silent { "Silent" } else { "Focus" }, F(12.5, SEMI), th.text, Al::L);
        let sw = (half - 10.) / 2.;
        for (k, (s, l, on)) in [("contrast", "Dark Mode", th.dark), ("airplay", "Screen Mirror", false)].into_iter().enumerate() {
            let b = r(f.x + k as f32 * (sw + 10.), i.y + 72., sw, 62.);
            self.module(ui, b, th.module_r.min(16.));
            let resp = ui.click(hid(s, 88), b);
            ui.c.sym_w(s, b.cx(), b.y + 21., 21., if on { th.accent } else { th.text.a(0.85) }, 1.9);
            ui.c.text(r(b.x + 2., b.y + 39., b.w - 4., 14.), l, F(9.8, MED), th.text, Al::C);
            if resp.clicked {
                if k == 0 {
                    Self::dark(ui)
                } else {
                    ui.cx.send(Cmd::Dismiss);
                    ui.cx.send(Cmd::Keys(vec![0x5B, b'K']))
                }
            }
        }
        let y = self.sliders(ui, i.x, i.y + 144., i.w);
        let b = r(i.x, y, i.w, 60.);
        self.module(ui, b, th.module_r.min(16.));
        self.media(ui, b, false);
        let fw = (i.w - 30.) / 4.;
        for (k, (s, c)) in [("camera", Cmd::Keys(vec![0x5B, 0x10, b'S'])), ("calculator", Cmd::Uri("calculator:".into())), ("lock", Cmd::Lock), ("settings", Cmd::Settings("Control Center".into()))].into_iter().enumerate() {
            let b = r(i.x + k as f32 * (fw + 10.), y + 70., fw, 58.);
            self.module(ui, b, th.module_r.min(16.));
            ui.c.sym_w(s, b.cx(), b.cy(), 23., th.text.a(0.85), 1.9);
            if ui.click(hid(s, 88), b).clicked {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(c)
            }
        }
    }
}
