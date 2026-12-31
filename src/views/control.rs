//! Control Center.
use super::menubar::wifi;
use crate::config::{Fam, Mode};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

/// A button people can put in Control Center: its name in the settings, symbol, label, and whether it only makes sense on Windows.
struct Extra(&'static str, &'static str, &'static str, bool);
const EXTRAS: &[Extra] = &[
    Extra("shot", "camera", "Screenshot", false),
    Extra("calc", "calculator", "Calculator", false),
    Extra("lock", "lock", "Lock Screen", false),
    Extra("settings", "settings", "Settings", false),
    Extra("silent", "bell-off", "Silent Mode", false),
    Extra("game", "gamepad-2", "Game Mode", true),
    Extra("lite", "leaf", "Lite Mode", false),
    Extra("island", "music", "Island", false),
    Extra("wobbly", "waves", "Wobbly", true),
    Extra("icons", "eye", "Icons", true),
    Extra("dockhide", "dock", "Hide Dock", false),
    Extra("spotlight", "search", "Spotlight", false),
    Extra("apps", "layout-grid", "Apps", false),
    Extra("mission", "layers", "Overview", false),
    Extra("desktop", "monitor", "Desktop", true),
    Extra("stage", "panels-top-left", "Stage Mgr", true),
    Extra("isender", "message-circle", "iSender", false),
    Extra("terminal", "terminal", "Terminal", false),
    Extra("maps", "map", "Maps", false),
    Extra("monitor", "activity", "Monitor", false),
    Extra("maker", "palette", "Themes", false),
    Extra("night", "sunset", "Night Light", true),
    Extra("timer", "timer", "Timer", true),
    Extra("magnify", "zoom-in", "Magnifier", true),
    Extra("dictate", "mic", "Dictation", true),
    Extra("emoji", "smile", "Emoji", true),
    Extra("clips", "clipboard", "Clipboard", true),
    Extra("ribbon", "history", "Time Ribbon", true),
    Extra("what", "circle-help", "What’s This?", true),
    Extra("record", "video", "Record", true),
    Extra("access", "accessibility", "Accessibility", true),
    Extra("trash", "trash-2", "Empty Trash", false),
    Extra("sleep", "moon-star", "Sleep", false),
];
impl Extra {
    fn on(&self, cx: &Cx) -> bool {
        let c = &cx.cfg;
        match self.0 {
            "silent" => c.silent,
            "game" => c.game_mode,
            "lite" => c.lite,
            "island" => super::island::Island::on(c),
            "wobbly" => c.wobbly,
            "icons" => !c.hide_desktop_icons,
            "dockhide" => c.dock_autohide,
            "stage" => c.stage,
            _ => false,
        }
    }
    fn press(&self, cx: &mut Cx) {
        let c = &mut cx.cfg;
        let win = |k: u8| Cmd::Keys(vec![0x5B, k]);
        let go = match self.0 {
            "silent" => return c.silent = !c.silent,
            "game" => return c.game_mode = !c.game_mode,
            "lite" => return c.lite = !c.lite,
            "island" => return c.island = Some(!super::island::Island::on(c)),
            "wobbly" => return c.wobbly = !c.wobbly,
            "icons" => return c.hide_desktop_icons = !c.hide_desktop_icons,
            "dockhide" => return c.dock_autohide = !c.dock_autohide,
            "shot" if crate::plat::mac() => Cmd::Keys(vec![0x5B, 0x10, b'S']),
            "shot" => Cmd::Shot(String::new()),
            "calc" => Cmd::Uri("calculator:".into()),
            "lock" => Cmd::Lock,
            "settings" => Cmd::Settings("Control Center".into()),
            "spotlight" => Cmd::Show(Popup::Spotlight),
            "apps" => Cmd::Show(Popup::Launchpad),
            "mission" => Cmd::Show(Popup::MissionControl),
            "desktop" => Cmd::MinimizeAll,
            "monitor" => Cmd::SysMon,
            "maker" => Cmd::Maker(String::new()),
            "night" => Cmd::Uri("ms-settings:nightlight".into()),
            "timer" => Cmd::Uri("ms-clock:".into()),
            "magnify" => win(0xBB),
            "dictate" => win(b'H'),
            "emoji" => win(0xBE),
            "clips" => Cmd::Show(Popup::Clips),
            "record" => Cmd::Shot("record".into()),
            "stage" => return c.stage = !c.stage,
            "access" => Cmd::Uri("ms-settings:easeofaccess".into()),
            "trash" => Cmd::Show(Popup::Alert("Are you sure you want to permanently erase the items in the Trash?".into(), "You can’t undo this action.".into(), "Empty Trash".into(), Box::new(Cmd::EmptyTrash))),
            "sleep" => Cmd::Sleep,
            app => Cmd::App(app.into(), String::new()),
        };
        cx.send(Cmd::Dismiss);
        cx.send(go)
    }
}
fn extra(k: &str) -> Option<&'static Extra> {
    EXTRAS.iter().find(|e| e.0 == k && !(e.3 && crate::plat::mac()))
}
/// One button of the row: something of ours, or an app.
#[derive(Clone)]
enum Knob {
    Ours(&'static Extra),
    App(crate::config::Pin),
}
fn knobs(cx: &Cx) -> Vec<(String, Knob)> {
    cx.cfg.controls.iter().filter_map(|k| Some((k.clone(), knob(cx, k)?))).collect()
}
fn knob(cx: &Cx, k: &str) -> Option<Knob> {
    match k.strip_prefix("app:") {
        Some(a) => cx.cfg.pins().find(|p| p.key == a).cloned().map(Knob::App),
        None => extra(k).map(Knob::Ours),
    }
}
#[derive(Default)]
pub struct Control {
    /// Adding and removing buttons
    pub edit: bool,
    drag: Option<String>,
    /// The volume of each app is shown
    pub apps: bool,
    /// How far its glass has come up, and whether it is on its way out
    pub k: f32,
    pub leave: bool,
}
/// How wide it is: the glass ones float free, the others sit in a sheet.
fn wide(th: &crate::theme::Theme) -> f32 {
    if th.liquid { 293. } else { 298. }
}
impl Control {
    /// One that has been open for a while
    pub fn open() -> Control { Control { k: 1., ..Default::default() } }
    fn rows(cx: &Cx) -> usize {
        knobs(cx).len().div_ceil(4)
    }
    /// How far the buttons and the line under them reach
    fn tail(cx: &Cx, edit: bool) -> f32 {
        let u = if cx.th.liquid { (293. - 36.) / 4. + 12. } else { 68. };
        let left = if edit { EXTRAS.iter().filter(|e| extra(e.0).is_some()).count() + cx.cfg.pins().count() - knobs(cx).len() } else { 0 };
        Self::rows(cx) as f32 * u + 34. + if edit { 36. + left.div_ceil(5) as f32 * 62. } else { 0. }
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        if cx.th.fam != Fam::Mac {
            return super::flyout::bounds(super::flyout::tray_rect(cx));
        }
        // room for editing, so the window needn't grow under the pointer
        let h = (if cx.th.liquid { 388. } else { 384. } + Self::tail(cx, true).max(Self::tail(cx, false) + self.more(cx))).min(cx.screen.1 - Self::top(cx) - 60.);
        let y = Self::top(cx);
        let up = if cx.th.fam.panel() { 50. } else { y - cx.th.bar_h };
        let w = wide(&cx.th);
        r(cx.screen.0 - w - 12. - 50., y - up, w + 62., h + up + 56.)
    }
    /// What the volumes of single apps take
    fn more(&self, cx: &Cx) -> f32 {
        let n = cx.sys.voices.len().min(5);
        if self.apps && n > 0 { n as f32 * 36. + 22. } else { 0. }
    }
    fn top(cx: &Cx) -> f32 {
        if cx.th.fam.panel() { cx.screen.1 - cx.th.panel_h - 456. } else { cx.th.bar_h + 7. }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let b = self.bounds(ui.cx);
        let k = if ui.cx.th.liquid && !ui.cx.cfg.lite {
            let t = ui.cx.th.controls(&ui.cx.cfg);
            std::mem::replace(&mut ui.cx.th, t)
        } else {
            ui.over_glass(b)
        };
        self.draw_in(ui);
        ui.cx.th = k
    }
    fn draw_in(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = r(ui.cx.screen.0 - wide(&th) - 12., Self::top(ui.cx), wide(&th), 0.);
        if ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        if th.fam != Fam::Mac {
            return super::flyout::tray(ui);
        }
        if th.liquid {
            let b = self.bounds(ui.cx);
            // what is behind goes soft at once, and the controls come up out of it; on the way out it is sharp first
            if th.over_pic && !self.leave && ui.c.melt.is_none() {
                let bd = ui.bd.clone();
                ui.c.veil(r(b.x, b.y, b.w, (388. + Self::tail(ui.cx, self.edit) + self.more(ui.cx) + 30.).min(b.h)), &bd, 56.)
            }
            let k = self.k;
            ui.melt(k, th.over_pic && !self.leave, b, &mut |ui| self.liquid(ui, q))
        } else {
            self.classic(ui, q)
        }
    }
    fn module(&self, ui: &mut Ui, q: R, rad: f32) {
        let th = ui.cx.th.clone();
        if th.liquid && th.over_pic {
            // the newer pieces barely cast a shadow, the first ones do
            let k = 0.46 - 0.30 * th.glass_module.side;
            ui.c.shadow(q, rad, 26., 5., Col::BLACK.a(k));
            let bd = ui.bd.clone();
            ui.c.glass(q, rad, &bd, th.glass_module)
        } else if th.liquid {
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
        // over a picture the circles are white and the symbols carry the color
        ui.c.circle(cx, cy, d / 2., th.text.a(if th.over_pic { 0.22 } else { 0.14 }).mix(if th.over_pic { Col::WHITE } else { col }, t));
        if resp.held {
            ui.c.circle(cx, cy, d / 2., Col::BLACK.a(0.15))
        }
        let ink = if on && th.over_pic { col } else if on { Col::WHITE } else { th.text.a(0.85) };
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
            // twice as thick on the first glass
            let k = if th.glass_module.side > 0.5 { 4. } else { 8. };
            let t = r(q.x + 24., q.cy() - k / 2., q.w - 48., k);
            ui.c.rr(t, k / 2., th.text.a(0.24));
            ui.c.rr(r(t.x, t.y, (t.w * *v).max(k), k), k / 2., if th.dark || th.over_pic { Col::WHITE.a(0.95) } else { th.accent });
            // the thumb shows itself when it can be used
            let a = ui.anim(hid("knob", id as usize), (resp.hover || ui.m.active == id) as u8 as f32, 18.);
            if a > 0.01 {
                let k = R::center(t.x + t.w * v.clamp(0.03, 0.97), q.cy(), 25. * (0.6 + 0.4 * a), 16. * (0.6 + 0.4 * a));
                ui.c.shadow(k, 8., 5., 1., Col::BLACK.a(0.35 * a));
                ui.c.rr(k, 8., Col::WHITE.a(a));
            }
            let a = if th.over_pic { 0.95 } else { 0.75 };
            ui.c.sym_w(if sym == "sun" { "*sun" } else { solid(sym) }, q.x + 9., q.cy(), 14.5, th.text.a(a), 2.4);
            ui.c.sym_w(if sym == "sun" { "*sun" } else { "*volume-2" }, q.right() - 9., q.cy(), 18., th.text.a(a), 2.4);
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
    fn sliders(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let th = ui.cx.th.clone();
        let (mh, rad) = (62., if th.liquid { 24. } else { th.module_r.min(16.) });
        let mut row = |ui: &mut Ui, me: &Self, id: &str, label: &str, v: Option<f32>, sym: &str| -> Option<f32> {
            let q = r(x, y, w, mh);
            me.module(ui, q, rad);
            ui.c.text(r(q.x + if th.liquid { 16. } else { 11. }, q.y + if th.liquid { 9. } else { 5. }, 200., 18.), label, F(13., if th.liquid { SEMI } else { REG }), th.text, Al::L);
            let m = if th.liquid { 14. } else { 10. };
            let s = r(q.x + m, q.y + if th.liquid { 32. } else { 28. }, q.w - 2. * m, if th.liquid { 18. } else { 21. });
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
        // ---- each app by itself, behind the arrow
        let l: Vec<Voice> = if crate::plat::mac() { vec![] } else { s.voices.iter().take(5).cloned().collect() };
        if l.is_empty() {
            self.apps = false;
            return y;
        }
        let b = R::center(x + w - if th.liquid { 20. } else { 16. }, y - mh - 10. + if th.liquid { 18. } else { 14. }, 24., 22.);
        let resp = ui.click(hid("cc-apps", 0), b);
        if resp.hover { ui.c.rr(b, 8., th.text.a(0.10)) }
        ui.c.sym_w(if self.apps { "chevron-up" } else { "chevron-down" }, b.cx(), b.cy(), 13., th.text.a(0.8), 2.6);
        if resp.clicked { self.apps = !self.apps }
        if self.apps {
            let q = r(x, y, w, l.len() as f32 * 36. + 12.);
            self.module(ui, q, rad);
            for (i, v) in l.iter().enumerate() {
                super::settings::multi::voice(ui, r(q.x + 12., q.y + 6. + i as f32 * 36., q.w - 24., 36.), v, 104.)
            }
            y += q.h + 10.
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
    fn liquid(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let g = 12.;
        let u = (q.w - 3. * g) / 4.;
        let two = u * 2. + g;
        let cell = |c: usize, rw: usize, w: f32, h: f32| r(q.x + c as f32 * (u + g), q.y + rw as f32 * (u + g), w, h);
        let blue = th.accent;
        for (i, (sym, n, s, on, c)) in Self::conn(ui).into_iter().enumerate() {
            let b = cell(0, i, two, u);
            self.module(ui, b, u / 2.);
            if self.dot(ui, hid(n, 0), b.x + u / 2., b.cy(), 36., sym, on, blue) {
                Self::toggle_conn(ui, i, c)
            }
            ui.c.text(r(b.x + 57., b.cy() - 17., b.w - 66., 17.), n, F(13., SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 57., b.cy(), b.w - 66., 16.), &s, F(12., REG), th.text2, Al::L);
        }
        let b = cell(2, 0, two, two);
        self.module(ui, b, 26.);
        self.media(ui, b, true);
        let b = cell(0, 2, two, u);
        self.module(ui, b, u / 2.);
        let f = ui.cx.cfg.quiet();
        if self.dot(ui, hid("focus", 0), b.x + u / 2., b.cy(), 36., "*moon", f, rgb(0x5e5ce6)) {
            ui.cx.cfg.hush()
        }
        ui.c.text(r(b.x + 57., b.cy() - 9., b.w - 66., 17.), &fit(&focus_name(&ui.cx.cfg), F(13., SEMI), 84., false), F(13., SEMI), th.text, Al::L);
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
            strong(ui, sym, b.cx(), b.cy(), 25., if on { rgb(0x1c1c1e) } else { th.text.a(0.94) });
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
        self.extras(ui, r(q.x, y + 2., q.w, u), u, g)
    }
    /// The row of buttons that is people's own to fill.
    fn extras(&mut self, ui: &mut Ui, q: R, u: f32, g: f32) {
        let th = ui.cx.th.clone();
        let glass = th.liquid;
        let list = knobs(ui.cx);
        let at = |i: usize| r(q.x + (i % 4) as f32 * (u + g), q.y + (i / 4) as f32 * (q.h + g), u, q.h);
        if !ui.i.down {
            self.drag = None
        }
        let mut gone = None;
        for (i, (key, k)) in list.iter().enumerate() {
            let b = at(i);
            let id = hid(key, 88);
            // while editing they can be dragged into another order
            let moving = self.edit && self.drag.as_ref() == Some(key);
            let b = if moving { R::center(ui.i.mouse.0, ui.i.mouse.1, b.w, b.h) } else { {
                let (dx, dy) = (ui.anim(hid(key, 89), b.x - q.x, 20.), ui.anim(hid(key, 93), b.y - q.y, 20.));
                r(q.x + dx, q.y + dy, b.w, b.h)
            } };
            let rad = if glass { b.w / 2. } else { th.module_r.min(16.) };
            self.module(ui, b, rad);
            let resp = ui.click(id, b);
            let on = match k { Knob::Ours(e) => e.on(ui.cx), _ => false };
            let t = ui.anim(hid(key, 90), on as u8 as f32, 18.);
            if t > 0.01 {
                ui.c.rr(b.inset(1.), rad - 1., if glass { Col::WHITE.a(t) } else { th.accent.a(t) })
            }
            if resp.hover {
                ui.c.rr(b.inset(1.), rad - 1., th.text.a(0.06))
            }
            let ink = if !on { th.text.a(0.88) } else if glass { rgb(0x1c1c1e) } else { Col::WHITE };
            match k {
                Knob::Ours(e) if glass => strong(ui, e.1, b.cx(), b.cy(), 24., if on { ink } else { th.text.a(0.94) }),
                Knob::Ours(e) => ui.c.sym_w(e.1, b.cx(), b.cy(), 23., ink, 1.9),
                Knob::App(p) => app(ui, p, R::center(b.cx(), b.cy(), 34., 34.)),
            }
            if self.edit {
                let m = R::center(b.x + if glass { 9. } else { 3. }, b.y + if glass { 9. } else { 3. }, 20., 20.);
                let x = ui.click(hid(key, 91), m);
                ui.c.circle(m.cx(), m.cy(), 9., if th.dark { rgb(0x8e8e93) } else { rgb(0x6e6e73) });
                ui.c.rr(R::center(m.cx(), m.cy(), 9., 2.), 1., Col::WHITE);
                if x.clicked {
                    gone = Some(i)
                } else if resp.down && !m.has(ui.i.mouse) {
                    self.drag = Some(key.clone())
                }
            } else if resp.clicked {
                match k {
                    Knob::Ours(e) => e.press(ui.cx),
                    Knob::App(p) => {
                        ui.cx.send(Cmd::Dismiss);
                        ui.cx.send(Cmd::Launch(p.key.clone(), p.path.clone()))
                    }
                }
            }
        }
        // the settings may name buttons that aren't here (an app that is gone), so moves go by name
        if let Some(d) = self.drag.clone() {
            let over = (0..list.len()).find(|i| at(*i).has(ui.i.mouse));
            if let Some(to) = over.map(|i| list[i].0.clone()).filter(|t| *t != d) {
                let v = &mut ui.cx.cfg.controls;
                if let (Some(a), Some(b)) = (v.iter().position(|k| *k == d), v.iter().position(|k| *k == to)) {
                    let k = v.remove(a);
                    v.insert(b, k)
                }
            }
            ui.m.animating = true
        }
        if let Some(i) = gone {
            ui.cx.cfg.controls.retain(|k| *k != list[i].0)
        }
        let y = q.y + list.len().div_ceil(4) as f32 * (q.h + g);
        let t = if self.edit { "Done" } else { "Edit Controls" };
        let w = measure(t, F(12., MED)) + 28.;
        let b = R::center(q.cx(), y + 11., w, 24.);
        self.module(ui, b, 12.);
        let resp = ui.click(hid("cc-edit", 0), b);
        if resp.hover {
            ui.c.rr(b, 12., th.text.a(0.06))
        }
        ui.c.text(b, t, F(12., MED), th.text, Al::C);
        if resp.clicked {
            self.edit = !self.edit
        }
        if !self.edit {
            return;
        }
        // ---- what else there is
        let mut more: Vec<(String, Knob)> = EXTRAS.iter().filter_map(|e| extra(e.0)).map(|e| (e.0.to_string(), Knob::Ours(e))).collect();
        more.extend(ui.cx.cfg.pins().map(|p| (format!("app:{}", p.key), Knob::App(p.clone()))));
        more.retain(|m| !ui.cx.cfg.controls.contains(&m.0));
        let p = r(q.x, y + 32., q.w, 0.);
        let n = more.len().div_ceil(5) as f32;
        let p = r(p.x, p.y, p.w, (n * 62. + 14.).min(ui.cx.screen.1 - p.y - 16.));
        if glass { ui.panel(p, 24., th.glass_menu) } else { self.module(ui, p, th.module_r.min(16.)) }
        let (cw, id) = ((p.w - 16.) / 5., hid("cc-more", 0));
        let off = ui.scroll_begin(id, p.inset(4.), n * 62. + 6.);
        {
            for (i, (key, k)) in more.iter().enumerate() {
                let b = r(p.x + 8. + (i % 5) as f32 * cw, p.y + 8. + (i / 5) as f32 * 62. - off, cw, 60.);
                let resp = ui.click(hid(key, 92), b);
                if resp.hover {
                    ui.c.rr(b.inset(1.), 10., th.text.a(0.09))
                }
                let name = match k {
                    Knob::Ours(e) => {
                        ui.c.sym_w(e.1, b.cx(), b.y + 21., 21., th.text.a(0.88), 1.9);
                        e.2.to_string()
                    }
                    Knob::App(a) => {
                        app(ui, a, R::center(b.cx(), b.y + 21., 28., 28.));
                        a.name.clone()
                    }
                };
                ui.c.text(r(b.x + 1., b.y + 40., b.w - 2., 14.), &name, F(9.6, MED), th.text.a(0.85), Al::C);
                if resp.clicked {
                    ui.cx.cfg.controls.push(key.clone())
                }
            }
        }
        ui.scroll_end(id, p.inset(4.), n * 62. + 6.);
    }
    fn classic(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let p = r(q.x, q.y, q.w, 358. + self.more(ui.cx) + Self::rows(ui.cx) as f32 * 68. + 30.);
        ui.panel(p, th.panel_r, th.glass_menu);
        let i = p.inset(10.);
        let half = (i.w - 10.) / 2.;
        let b = r(i.x, i.y, half, 134.);
        self.module(ui, b, th.module_r.min(16.));
        for (k, (sym, n, s, on, c)) in Self::conn(ui).into_iter().enumerate() {
            let y = b.y + 25. + k as f32 * 42.;
            if self.dot(ui, hid(n, 0), b.x + 23., y, 26., sym, on, th.accent) {
                Self::toggle_conn(ui, k, c)
            }
            ui.c.text(r(b.x + 44., y - 16., b.w - 48., 17.), n, F(13., REG), th.text, Al::L);
            ui.c.text(r(b.x + 44., y - 1., b.w - 48., 15.), &s, F(11., REG), th.text2, Al::L);
        }
        let y = b.y + 109.;
        if self.dot(ui, hid("cast", 0), b.x + 23., y, 26., "cast", false, th.accent) {
            ui.cx.send(Cmd::Uri("ms-settings:crossdevice".into()))
        }
        ui.c.text(r(b.x + 44., y - 16., b.w - 46., 17.), "Sharing", F(13., REG), th.text, Al::L);
        ui.c.text(r(b.x + 44., y - 1., b.w - 48., 15.), "Nearby", F(11., REG), th.text2, Al::L);
        let f = r(i.x + half + 10., i.y, half, 62.);
        self.module(ui, f, th.module_r.min(16.));
        let on = ui.cx.cfg.quiet();
        if self.dot(ui, hid("focus", 0), f.x + 23., f.cy(), 26., "*moon", on, rgb(0x5e5ce6)) {
            ui.cx.cfg.hush()
        }
        ui.c.text(r(f.x + 44., f.cy() - 9., 90., 17.), &fit(&focus_name(&ui.cx.cfg), F(13., SEMI), 84., false), F(13., REG), th.text, Al::L);
        let sw = (half - 10.) / 2.;
        for (k, (s, l, on)) in [("contrast", "Dark\nMode", th.dark), ("airplay", "Screen\nMirroring", false)].into_iter().enumerate() {
            let b = r(f.x + k as f32 * (sw + 10.), i.y + 72., sw, 62.);
            self.module(ui, b, th.module_r.min(16.));
            let resp = ui.click(hid(s, 88), b);
            ui.c.sym_w(s, b.cx(), b.y + 19., 20., if on { th.accent } else { th.text.a(0.85) }, 1.9);
            ui.c.para(r(b.x + 1., b.y + 34., b.w - 2., 12.), l, F(10.5, REG), th.text, 12., 2, Al::C);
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
        self.extras(ui, r(i.x, y + 70., i.w, 58.), fw, 10.)
    }
}
/// Symbols on glass are heavier, and filled where that keeps them readable.
fn strong(ui: &mut Ui, sym: &str, x: f32, y: f32, d: f32, ink: Col) {
    if sym == "contrast" {
        // one half full, the way a dial for light and dark looks
        ui.c.ring(x, y, d * 0.40, d * 0.105, ink);
        let v: Vec<(f32, f32)> = (0..=24).map(|i| { let t = (i as f32 / 24. - 0.5) * std::f32::consts::PI; (x + d * 0.29 * t.cos(), y + d * 0.29 * t.sin()) }).collect();
        return ui.c.poly(&v, ink);
    }
    ui.c.sym_w(solid(sym), x, y, d, ink, 2.5)
}
fn solid(sym: &str) -> &str {
    match sym {
        "volume-1" => "*volume-1",
        "volume-x" => "*volume-x",
        "moon-star" => "*moon",
        "bell-off" => "bell-off",
        "music" => "*music",
        "message-circle" => "*message-circle",
        "leaf" => "*leaf",
        s => s,
    }
}
fn app(ui: &mut Ui, p: &crate::config::Pin, q: R) {
    let (st, dark) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
    ui.cx.icons.app(ui.c, &p.key, &p.name, &p.path, q, 1., st, dark)
}

/// What the button says: the kind that is on.
fn focus_name(c: &crate::config::Config) -> String { if c.focus && !c.focus_name.is_empty() { c.focus_name.clone() } else if c.silent { "Silent".into() } else { "Focus".into() } }
