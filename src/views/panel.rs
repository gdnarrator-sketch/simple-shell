//! The bottom panel used by the Plasma, Windows 10 and Windows 7 styles.
use super::dock::{self, DItem, Kind};
use super::menubar;
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use chrono::Local;
use std::collections::HashMap;

#[derive(Default)]
pub struct Panel {
    pub open: Option<String>,
    pub spots: HashMap<String, (f32, f32, f32)>,
    hover: f32,
    hide: f32,
    linger: f32,
}
const UP: f32 = 70.;
/// Where a menu of the taskbar opens: above it, or below when it is in the upper half.
pub(super) fn near(cx: &Cx, x: f32, q: R, d: f32) -> (f32, f32, bool) {
    if cx.panel_top() { (x * cx.scale, (q.bottom() + d) * cx.scale, false) } else { (x * cx.scale, (q.y - d) * cx.scale, true) }
}
/// The middle of a label beside the taskbar.
fn beside(cx: &Cx, q: R, d: f32) -> f32 {
    if cx.panel_top() { q.bottom() + d } else { q.y - d }
}
/// The launcher mark for each style. All original: no vendor logos.
pub fn mark(c: &mut Canvas, fam: Fam, x: f32, y: f32, k: f32, ink: Col, accent: Col) {
    match fam {
        Fam::Plasma => {
            // a chevron tucked into a ring of dots
            c.line(&[(x - 1.5 * k, y - 6. * k), (x + 4.5 * k, y), (x - 1.5 * k, y + 6. * k)], 2.6 * k, ink);
            for (dx, dy, o) in [(-6.5, -5., 1.9), (-8., 1.5, 1.5), (-4.5, 6.5, 1.2)] {
                c.circle(x + dx * k, y + dy * k, o * k, ink);
            }
        }
        Fam::Win7 => {
            // a glossy orb with the shell inside
            c.shadow(R::center(x, y, 32. * k, 32. * k), 16. * k, 8., 1., accent.a(0.7));
            c.circle(x, y, 16.5 * k, rgb(0x0b2a4a));
            c.push(R::center(x, y, 33. * k, 33. * k), 1.);
            for i in 0..12 {
                let t = i as f32 / 12.;
                c.circle(x, y + 4. * k * t, (15.4 - 11. * t) * k, accent.mix(Col::WHITE, t * 0.55).a(0.32));
            }
            c.pop();
            c.sym_w("shell", x, y + 0.5 * k, 19. * k, Col::WHITE, 2.3);
            c.push(r(x - 15. * k, y - 15. * k, 30. * k, 14. * k), 1.);
            c.circle(x, y - 3. * k, 13. * k, Col::WHITE.a(0.26));
            c.pop();
        }
        _ => c.sym_w("shell", x, y, 19. * k, ink, 2.1),
    }
}
impl Panel {
    /// Slides it away and back. None while nothing of it is on screen.
    pub(super) fn place(&mut self, ui: &mut Ui, q: R) -> Option<R> {
        use crate::config::{PanelHide::*, PanelPos};
        if ui.i.inside && q.has(ui.i.mouse) {
            ui.cx.scroll_volume(ui.i.wheel)
        }
        let away = match ui.cx.cfg.panel_hide {
            Never => false,
            Filled => filled(ui.cx),
            Always => true,
        };
        let inside = ui.i.inside || self.open.is_some();
        if inside || !away {
            self.linger = 0.45
        } else if self.linger > 0. {
            self.linger -= ui.dt;
            ui.m.animating = true
        }
        self.hide = ui.anim(hid("panelhide", 0), (away && !inside && self.linger <= 0.) as u8 as f32, 13.);
        if self.hide < 0.004 {
            return Some(q);
        }
        // a line at the edge, too faint to see, brings it back
        let top = ui.cx.panel_top();
        let edge = if ui.cx.cfg.panel_pos == PanelPos::Set { r(q.x, q.y, q.w, q.h) } else if top { r(0., q.y - 9., ui.cx.screen.0, 11.) } else { r(0., q.bottom() - 2., ui.cx.screen.0, 11.) };
        ui.c.rect(edge, Col(0, 0, 0, 1));
        if self.hide > 0.996 {
            return None;
        }
        if ui.cx.cfg.panel_pos == PanelPos::Set {
            ui.m.ghost = self.hide;
            return Some(q);
        }
        Some(q.off(0., self.hide * (q.h + 10.) * if top { -1. } else { 1. }))
    }
    /// The centered taskbar of the Windows 11 style.
    fn eleven(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let cfg = ui.cx.cfg.clone();
        let (sw, _sh) = ui.cx.screen;
        let Some(q) = self.place(ui, r(0., ui.cx.panel_y(), sw, th.panel_h)) else { return };
        let s = ui.c.s;
        let bd = ui.bd.clone();
        ui.c.glass(q, 0., &bd, th.glass_dock);
        ui.c.rect(r(q.x, q.y, q.w, 1.), th.text.a(0.10));
        let ink = th.text;
        let cell = |ui: &mut Ui, id: u64, b: R, on: bool| -> Resp {
            let resp = ui.click(id, b);
            let t = ui.anim(id ^ 0x99, if on { 1. } else { resp.hover as u8 as f32 * 0.75 }, 18.);
            if t > 0. {
                let b = b.inset(3.);
                ui.c.rr(b, 5., if th.dark { Col::WHITE.a(0.10 * t) } else { Col::WHITE.a(0.75 * t) });
                ui.c.stroke(b, 5., 1., th.text.a(0.06 * t));
            }
            resp
        };
        self.spots.clear();
        let mut tip: Option<(String, f32)> = None;
        // ---- tray, from the right
        let now = Local::now();
        let sd = r(q.right() - 8., q.y, 8., q.h);
        let resp = ui.click(hid("sd", 0), sd);
        if resp.hover {
            ui.c.rect(r(sd.right() - 4., sd.cy() - 7., 1., 14.), ink.a(0.6))
        }
        if resp.clicked {
            ui.cx.send(Cmd::MinimizeAll)
        }
        let time = now.format(match (cfg.clock_24h, cfg.clock_seconds) { (true, false) => "%H:%M", (true, true) => "%H:%M:%S", (false, false) => "%-I:%M %p", _ => "%-I:%M:%S %p" }).to_string();
        let date = now.format(if cfg.clock_24h { "%d/%m/%Y" } else { "%-m/%-d/%Y" }).to_string();
        let cf = F(12., REG);
        let cw = measure(&time, cf).max(if cfg.clock_date { measure(&date, cf) } else { 0. }) + 22.;
        let b = r(sd.x - cw, q.y, cw, q.h);
        let resp = cell(ui, hid("clk", 0), b, self.open.as_deref() == Some("p:nc"));
        ui.c.text(r(b.x, b.cy() - if cfg.clock_date { 16. } else { 8. }, b.w - 10., 16.), &time, cf, ink, Al::Rt);
        if cfg.clock_date {
            ui.c.text(r(b.x, b.cy(), b.w - 10., 16.), &date, cf, ink, Al::Rt);
        }
        if resp.down {
            ui.cx.send(Cmd::Show(Popup::Notifications))
        }
        let mut rx = b.x;
        // network, sound and battery share one button
        let net = ui.cx.sys.wifi.clone();
        let bat = ui.cx.sys.battery;
        let muted = ui.cx.sys.muted || ui.cx.sys.volume < 0.01;
        let n = cfg.show_wifi as u8 as f32 + cfg.show_sound as u8 as f32;
        let w = 16. + n * 24. + if bat.is_some() { 32. } else { 0. };
        let b = r(rx - w, q.y, w, q.h);
        let resp = cell(ui, hid("tray11", 0), b, self.open.as_deref() == Some("p:cc"));
        let mut x = b.x + 20.;
        if cfg.show_wifi {
            match &net {
                Some(w) => menubar::wifi(ui.c, x, b.cy() + 5., 0.95, if w.on { w.bars } else { 0 }, ink),
                None => ui.c.sym_w("ethernet-port", x, b.cy(), 15.5, ink, 1.8),
            }
            x += 24.
        }
        if cfg.show_sound {
            ui.c.sym_w(if muted { "volume-x" } else { "volume-2" }, x, b.cy(), 16., ink, 1.8);
            x += 24.
        }
        if let Some((p, c)) = bat {
            menubar::battery(ui.c, x - 9., b.cy(), p, c, ink)
        }
        if resp.down {
            ui.cx.send(Cmd::Show(Popup::Control))
        }
        if ui.i.wheel != 0. && resp.hover {
            let v = (ui.cx.sys.volume + ui.i.wheel * 0.04).clamp(0., 1.);
            ui.cx.sys.volume = v;
            ui.cx.send(Cmd::Volume(v))
        }
        let up = !ui.cx.panel_top();
        rx = super::tray::icons(ui, q, b.x, 16., ink, up);
        for o in ui.cx.sys.plug.clone().into_iter().filter(|o| o.bar).take(4) {
            let w = 28. + if o.text.is_empty() { 0. } else { measure(&o.text, cf) + 6. };
            let b = r(rx - w, q.y, w, q.h);
            let resp = cell(ui, hid(&o.id, 22), b, false);
            ui.c.sym_w(&o.icon, b.x + 14., b.cy(), 15., ink, 2.);
            ui.c.text_at(b.x + 25., b.cy() + 4.4, &o.text, cf, ink);
            if resp.down {
                let at = near(ui.cx, b.cx(), q, 8.);
                ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), menubar::plug_menu(&o), at)))
            }
            rx = b.x;
        }
        // ---- the middle
        let its: Vec<DItem> = dock::items(ui.cx).into_iter().filter(|i| matches!(i.kind, Kind::Pin | Kind::Run) && i.key != "apps").collect();
        let search = if cfg.w10_search { if sw > 1150. { 212. } else { 44. } } else { 0. };
        let fixed = 88. + search + 4.;
        let cell_w = 44f32.min((rx - 20. - fixed) / its.len().max(1) as f32).max(20.);
        let tot = fixed + cell_w * its.len() as f32;
        let mut x = ((sw - tot) / 2.).min(rx - tot - 8.).max(4.);
        let b = r(x, q.y + 2., 44., 44.);
        let resp = cell(ui, hid("st", 0), b, self.open.as_deref() == Some("start"));
        let k = if resp.held { 0.88 } else { 1. };
        ui.c.sym_w("shell", b.cx(), b.cy(), 25. * k, th.accent.mix(Col::WHITE, if th.dark { 0.25 } else { 0. }), 2.5);
        if resp.down {
            ui.cx.send(Cmd::Show(Popup::Launchpad))
        }
        if resp.hover {
            tip = Some(("Start".into(), b.cx()))
        }
        if resp.right {
            let m = vec![Item::new("System Monitor", Cmd::SysMon), Item::new("Settings", Cmd::Settings("".into())), Item::new("File Explorer", Cmd::Finder("".into())), Item::new("Search", Cmd::Show(Popup::Spotlight)), Item::sep(), Item::sub("Shut down or sign out", menubar::power_items()), Item::sep(), Item::new("Desktop", Cmd::MinimizeAll), Item::new("Run Diagnostics…", Cmd::Diagnose), Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question()))];
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, b.cx(), q, 8.))))
        }
        x += 44.;
        if search > 0. {
            let b = r(x + 4., q.y + 8., search - 8., 32.);
            let resp = ui.click(hid("srch", 0), b);
            if search > 100. {
                ui.c.rr(b, 16., if th.dark { Col::WHITE.a(if resp.hover { 0.13 } else { 0.08 }) } else { Col::WHITE.a(if resp.hover { 0.95 } else { 0.70 }) });
                ui.c.stroke(b, 16., 1., th.text.a(0.10));
                ui.c.sym_w("search", b.x + 18., b.cy(), 14.5, ink, 2.);
                ui.c.text(r(b.x + 36., b.y, b.w - 40., b.h), "Search", F(13., REG), th.text2, Al::L);
            } else {
                ui.c.sym_w("search", b.cx(), b.cy(), 19., ink, 2.);
            }
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::Spotlight))
            }
            x += search
        }
        let b = r(x, q.y + 2., 44., 44.);
        let resp = cell(ui, hid("tv", 0), b, false);
        ui.c.rr(r(b.cx() - 9., b.cy() - 8., 13., 13.), 2.5, ink.a(0.35));
        ui.c.rr(r(b.cx() - 4., b.cy() - 3., 13., 13.), 2.5, ink.a(0.85));
        if resp.clicked {
            ui.cx.send(Cmd::Show(Popup::MissionControl))
        }
        if resp.hover {
            tip = Some(("Task view".into(), b.cx()))
        }
        x += 48.;
        let act = ui.cx.sys.active;
        for it in &its {
            let b = r(x, q.y + 2., cell_w, 44.);
            x += cell_w;
            let run = !it.wins.is_empty();
            let on = run && it.wins.contains(&act);
            let resp = cell(ui, hid(&it.key, 23), b, on);
            let k = ui.anim(hid(&it.key, 26), if resp.held { 0.84 } else { 1. }, 22.);
            let isz = 26. * k;
            self.spots.insert(it.key.clone(), (b.cx(), b.cy(), 26.));
            let (st, dk) = (cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, &it.key, &it.name, &it.path, R::center(b.cx(), b.cy() - 1., isz, isz), 1., st, dk);
            if it.key == "isender" {
                super::dock::badge(ui, R::center(b.cx(), b.cy() - 1., isz, isz))
            }
            if run {
                let l = ui.anim(hid(&it.key, 25), if on { 16. } else { 6. }, 16.);
                ui.c.rr(r(b.cx() - l / 2., b.bottom() - 4., l, 3.), 1.5, if on { th.accent.mix(Col::WHITE, if th.dark { 0.3 } else { 0. }) } else { ink.a(0.5) })
            }
            if resp.hover {
                tip = Some((it.name.clone(), b.cx()))
            }
            if resp.clicked {
                super::modview::open(ui.cx, it)
            }
            if resp.right {
                let m = dock::context(ui.cx, it);
                ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, b.cx(), q, 8.))))
            }
        }
        self.spots.insert("min".into(), (x, q.cy(), 26.));
        if ui.i.right && ui.cx.cmds.is_empty() && ui.hot(r(q.x, q.y, rx, q.h)) {
            let m = vec![Item::new("System Monitor", Cmd::SysMon), Item::new("Taskbar settings", Cmd::Settings(th.look.name().into()))];
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, ui.i.mouse.0, q, 8.))))
        }
        self.hover = if tip.is_some() { self.hover + ui.dt } else { 0. };
        if let Some((t, x)) = tip {
            if self.hover < 0.45 {
                ui.m.animating = true
            } else if self.open.is_none() && !t.is_empty() {
                let f = F(12.5, REG);
                let w = measure(&t, f).min(300.) + 20.;
                let b = R::center(x.clamp(w / 2. + 4., sw - w / 2. - 4.), beside(ui.cx, q, 24.), w, 28.);
                ui.panel(b, 5., th.glass_menu);
                ui.c.text(b.inset(4.), &t, f, th.text, Al::C);
            }
        }
        if ui.i.pressed && self.open.is_some() && ui.cx.cmds.is_empty() {
            ui.cx.send(Cmd::Dismiss)
        }
    }
    pub fn bounds(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let y = cx.panel_y();
        let _ = h;
        r(0., if cx.panel_top() { y } else { y - UP }, w, cx.th.panel_h + UP)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        if th.eleven {
            return self.eleven(ui);
        }
        if th.cin || th.mate {
            return self.mint(ui);
        }
        let cfg = ui.cx.cfg.clone();
        let fam = th.fam;
        let (sw, _sh) = ui.cx.screen;
        let fl = fam == Fam::Plasma && cfg.plasma_floating;
        let y = ui.cx.panel_y();
        let full = if fl { r(8., y + if ui.cx.panel_top() { 8. } else { 0. }, sw - 16., th.panel_h - 8.) } else { r(0., y, sw, th.panel_h) };
        let Some(q) = self.place(ui, full) else { return };
        let s = ui.c.s;
        let bd = ui.bd.clone();
        let rad = if fl { 8. } else { 0. };
        if fl {
            ui.c.shadow(q, rad, 16., 3., Col::BLACK.a(0.35));
        }
        ui.c.glass(q, rad, &bd, th.glass_dock);
        match fam {
            Fam::Win7 => {
                // two-stop gloss and a bright top line
                ui.c.rr_grad(r(q.x, q.y, q.w, q.h * 0.45), 0., Col::WHITE.a(0.34), Col::WHITE.a(0.10), false);
                ui.c.rr_grad(r(q.x, q.y + q.h * 0.45, q.w, q.h * 0.55), 0., Col::BLACK.a(0.12), Col::WHITE.a(0.06), false);
                ui.c.rect(r(q.x, q.y, q.w, 1.), Col::BLACK.a(0.55));
                ui.c.rect(r(q.x, q.y + 1., q.w, 1.), Col::WHITE.a(0.50));
            }
            Fam::Plasma => ui.c.stroke(q, rad, 1., th.text.a(0.14)),
            _ => {}
        }
        // Text on the panel: aero glass is always read as dark glass
        let ink = match fam {
            Fam::Win7 => Col::WHITE,
            Fam::Win10 if cfg.w10_accent_bar => Col::WHITE,
            _ => th.text,
        };
        let cell = |ui: &mut Ui, id: u64, b: R, on: bool| -> Resp {
            let resp = ui.click(id, b);
            let t = ui.anim(id ^ 0x99, (resp.hover || on) as u8 as f32, 18.);
            if t > 0. {
                match fam {
                    Fam::Win7 => {
                        ui.c.rr_grad(b.inset(1.5), 3., Col::WHITE.a(0.36 * t), Col::WHITE.a(0.12 * t), false);
                        ui.c.stroke(b.inset(1.5), 3., 1., Col::WHITE.a(0.45 * t));
                    }
                    Fam::Plasma => {
                        ui.c.rr(b.inset(2.), 4., th.accent.a(0.22 * t));
                        ui.c.stroke(b.inset(2.), 4., 1., th.accent.a(0.65 * t));
                    }
                    _ => ui.c.rect(b, ink.a(0.12 * t)),
                }
            }
            resp
        };
        self.spots.clear();
        let mut tip: Option<(String, f32)> = None;
        // ---- launcher
        let bw = match fam { Fam::Win7 => 54., Fam::Win10 => 48., _ => q.h };
        let b = r(q.x, q.y, bw, q.h);
        let on = self.open.as_deref() == Some("start");
        let resp = if fam == Fam::Win7 { ui.click(hid("st", 0), b) } else { cell(ui, hid("st", 0), b, on) };
        let glow = ui.anim(hid("orb", 0), (resp.hover || on) as u8 as f32, 10.);
        if fam == Fam::Win7 && glow > 0. {
            ui.c.circle(b.cx(), b.cy(), 19.5, Col::WHITE.a(0.22 * glow));
        }
        mark(ui.c, fam, b.cx(), b.cy(), if fam == Fam::Win7 { (q.h / 42.).min(1.06) } else { 1. }, ink, th.accent);
        if resp.down {
            ui.cx.send(Cmd::Show(Popup::Launchpad));
        }
        if resp.right {
            let m = vec![
                Item::new("System Monitor", Cmd::SysMon),
                Item::new(th.app_name("settings"), Cmd::Settings("".into())),
                Item::new(th.app_name("finder"), Cmd::Finder("".into())),
                Item::new("Search", Cmd::Show(Popup::Spotlight)),
                Item::sep(),
                Item::sub("Power", menubar::power_items()),
                Item::sep(),
                Item::new(if crate::plat::mac() { "Show the Mac's Dock" } else { "Show Windows Taskbar" }, Cmd::WindowsTaskbar),
                Item::new("Run Diagnostics…", Cmd::Diagnose),
                Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question())),
            ];
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, 110., q, 2.))));
        }
        let mut x = b.right() + 2.;
        if fam == Fam::Win10 && cfg.w10_search {
            let b = r(x - 2., q.y, 300., q.h);
            let resp = ui.click(hid("srch", 0), b);
            ui.c.rect(b, if th.dark { rgb(0x2b2b2b) } else { rgb(0xffffff) }.a(if resp.hover { 1. } else { 0.92 }));
            ui.c.stroke(b, 0., 1., th.text.a(0.25));
            ui.c.sym_w("search", b.x + 20., b.cy(), 16., th.text.a(0.8), 1.8);
            ui.c.text(r(b.x + 40., b.y, 240., b.h), "Type here to search", F(14., REG), th.text.a(0.62), Al::L);
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::Spotlight))
            }
            x = b.right() + 4.;
        }
        if fam != Fam::Win7 {
            let b = r(x, q.y, if fam == Fam::Win10 { 48. } else { q.h }, q.h);
            let resp = cell(ui, hid("tv", 0), b, false);
            if fam == Fam::Plasma {
                for i in 0..2 {
                    let d = r(b.cx() - 9. + i as f32 * 9.6, b.cy() - 5.5, 8.4, 11.);
                    ui.c.stroke(d, 1.5, 1.2, ink.a(0.8));
                    if i == 0 {
                        ui.c.rr(d, 1.5, th.accent.a(0.65))
                    }
                }
            } else {
                ui.c.stroke(R::center(b.cx() - 2., b.cy(), 12., 12.), 0., 1.2, ink);
                ui.c.line(&[(b.cx() + 7.5, b.cy() - 6.), (b.cx() + 7.5, b.cy() + 6.)], 1.2, ink);
            }
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::MissionControl))
            }
            if resp.hover {
                tip = Some((if fam == Fam::Plasma { "Overview" } else { "Task View" }.into(), b.cx()))
            }
            x = b.right() + 2.;
        }
        // ---- tray, from the right edge
        let mut rx = q.right();
        let now = Local::now();
        if fam != Fam::Plasma {
            let b = r(rx - if fam == Fam::Win7 { 14. } else { 6. }, q.y, if fam == Fam::Win7 { 14. } else { 6. }, q.h);
            let resp = ui.click(hid("sd", 0), b);
            if fam == Fam::Win7 {
                ui.c.rr_grad(b, 0., Col::WHITE.a(if resp.hover { 0.55 } else { 0.25 }), Col::WHITE.a(0.08), false);
            }
            ui.c.rect(r(b.x, b.y, 1., b.h), ink.a(0.3));
            if resp.clicked {
                ui.cx.send(Cmd::MinimizeAll)
            }
            rx = b.x;
        }
        let time = now.format(match (cfg.clock_24h, cfg.clock_seconds) { (true, false) => "%H:%M", (true, true) => "%H:%M:%S", (false, false) => "%-I:%M %p", _ => "%-I:%M:%S %p" }).to_string();
        let date = now.format(if cfg.clock_24h { "%d/%m/%Y" } else { "%-m/%-d/%Y" }).to_string();
        let two = q.h > 34. && cfg.clock_date;
        let cf = F(12., REG);
        let cw = measure(&time, cf).max(if two { measure(&date, cf) } else { 0. }) + 20.;
        let b = r(rx - cw, q.y, cw, q.h);
        let resp = cell(ui, hid("clk", 0), b, self.open.as_deref() == Some("p:nc"));
        ui.c.text(r(b.x, b.cy() - if two { 16. } else { 8. }, b.w, 16.), &time, cf, ink, Al::C);
        if two {
            ui.c.text(r(b.x, b.cy(), b.w, 16.), &date, cf, ink, Al::C);
        }
        if resp.down {
            ui.cx.send(Cmd::Show(Popup::Notifications))
        }
        rx = b.x;
        let net = ui.cx.sys.wifi.clone();
        let sys = &ui.cx.sys;
        let vol = if sys.muted || sys.volume < 0.01 { "volume-x" } else { "volume-2" };
        let mut tray: Vec<&str> = vec![];
        if cfg.show_sound {
            tray.push(vol)
        }
        if cfg.show_wifi {
            tray.push(if net.is_some() { "wifi" } else { "ethernet-port" })
        }
        let bat = sys.battery;
        if bat.is_some() {
            tray.push("battery")
        }
        for t in tray {
            let b = r(rx - if t == "battery" { 36. } else { 28. }, q.y, if t == "battery" { 36. } else { 28. }, q.h);
            let resp = cell(ui, hid(t, 21), b, false);
            match t {
                "wifi" => {
                    let w = net.as_ref().unwrap();
                    menubar::wifi(ui.c, b.cx(), b.cy() + 5., 0.95, if w.on { w.bars } else { 0 }, ink)
                }
                "battery" => {
                    let (p, c) = bat.unwrap();
                    menubar::battery(ui.c, b.cx() - 13., b.cy(), p, c, ink)
                }
                _ => ui.c.sym_w(t, b.cx(), b.cy(), 16.5, ink, 1.8),
            }
            if resp.down {
                ui.cx.send(Cmd::Show(Popup::Control))
            }
            if ui.i.wheel != 0. && t == vol && resp.hover {
                let v = (ui.cx.sys.volume + ui.i.wheel * 0.04).clamp(0., 1.);
                ui.cx.sys.volume = v;
                ui.cx.send(Cmd::Volume(v))
            }
            rx = b.x;
        }
        let up = !ui.cx.panel_top();
        rx = super::tray::icons(ui, q, rx, 16., ink, up);
        for o in ui.cx.sys.plug.clone().into_iter().filter(|o| o.bar).take(5) {
            let w = 26. + if o.text.is_empty() { 0. } else { measure(&o.text, cf) + 6. };
            let b = r(rx - w, q.y, w, q.h);
            let resp = cell(ui, hid(&o.id, 22), b, false);
            ui.c.sym_w(&o.icon, b.x + 13., b.cy(), 15., ink, 2.);
            ui.c.text_at(b.x + 24., b.cy() + 4.4, &o.text, cf, ink);
            if resp.down {
                let at = near(ui.cx, b.cx(), q, 2.);
                ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), menubar::plug_menu(&o), at)))
            }
            rx = b.x;
        }
        // ---- tasks
        let labels = match fam { Fam::Plasma => cfg.plasma_labels, Fam::Win10 => cfg.w10_labels, _ => cfg.w7_labels };
        let its: Vec<DItem> = dock::items(ui.cx).into_iter().filter(|i| matches!(i.kind, Kind::Pin | Kind::Run) && i.key != "apps").collect();
        let act = ui.cx.sys.active;
        let base = match fam { Fam::Win7 => q.h * 1.42, Fam::Win10 => 48., _ => q.h };
        let isz = match fam { Fam::Win10 => 25., Fam::Win7 => q.h - 10., _ => q.h - 12. };
        let n = its.len().max(1) as f32;
        let bw = base.min((rx - x - 8.) / n);
        for it in &its {
            let run = !it.wins.is_empty();
            let wide = labels && run;
            let w = if wide { 160f32.min(((rx - x - 8.) / n).max(bw)) } else { bw };
            if x + w > rx {
                break;
            }
            let b = r(x, q.y, w, q.h);
            x += w;
            let on = it.wins.contains(&act);
            self.spots.insert(it.key.clone(), (b.cx(), b.cy(), isz));
            let resp = ui.click(hid(&it.key, 23), b);
            let t = ui.anim(hid(&it.key, 24), resp.hover as u8 as f32, 18.);
            match fam {
                Fam::Win7 if run || t > 0. => {
                    let g = b.inset(1.);
                    let a = if on { 0.62 } else if run { 0.30 } else { 0. } + 0.25 * t;
                    ui.c.rr_grad(g, 3., Col::WHITE.a(a), Col::WHITE.a(a * 0.35), false);
                    if t > 0. {
                        // the hot glow under the pointer
                        ui.clip_push(g);
                        ui.c.shadow(R::center(ui.i.mouse.0, g.bottom(), 10., 4.), 2., 60., 0., th.accent.mix(Col::WHITE, 0.5).a(0.9 * t));
                        ui.clip_pop();
                    }
                    ui.c.stroke(g, 3., 1., Col::BLACK.a(0.45));
                    ui.c.stroke(g.inset(1.), 2., 1., Col::WHITE.a(0.45));
                }
                Fam::Win10 => {
                    ui.c.rect(b, ink.a(if on { 0.16 } else { 0. } + 0.10 * t));
                    if run {
                        let l = ui.anim(hid(&it.key, 25), if on || resp.hover { b.w } else { b.w - 12. }, 20.);
                        ui.c.rect(r(b.cx() - l / 2., b.bottom() - 2.4, l, 2.4), if cfg.w10_accent_bar { Col::WHITE } else { th.accent.mix(Col::WHITE, if th.dark { 0.3 } else { 0. }) });
                    }
                }
                Fam::Plasma => {
                    let g = b.inset(2.);
                    if on {
                        ui.c.rr(g, 4., th.accent.a(0.28))
                    }
                    if t > 0. {
                        ui.c.rr(g, 4., th.accent.a(0.18 * t))
                    }
                    if run {
                        ui.c.rr(r(g.x + if on { 0. } else { g.w * 0.25 }, q.y + 1., if on { g.w } else { g.w * 0.5 }, 3.), 1.5, if on { th.accent } else { ink.a(0.45) })
                    }
                }
                _ => {}
            }
            let ic = if wide { R::center(b.x + 6. + isz / 2., b.cy(), isz, isz) } else { R::center(b.cx(), b.cy(), isz, isz) };
            let ic = if resp.held { ic.off(1., 1.) } else { ic };
            let (st, dk) = (cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, &it.key, &it.name, &it.path, ic, 1., st, dk);
            if wide {
                let t = ui.cx.sys.windows.iter().find(|w| w.id == it.wins[0]).map(|w| w.title.clone()).unwrap_or_default();
                ui.c.text(r(ic.right() + 6., b.y, b.right() - ic.right() - 12., b.h), &t, F(12., REG), ink, Al::L);
            }
            if resp.hover {
                tip = Some((it.name.clone(), b.cx()))
            }
            if resp.clicked {
                let w = &ui.cx.sys.windows;
                let top = w.iter().find(|w| w.key == it.key && !w.min).or_else(|| w.iter().find(|w| w.key == it.key));
                let c = match top {
                    Some(t) if t.id == act => Cmd::Minimize(t.id),
                    Some(t) => Cmd::Activate(t.id),
                    None => match it.key.as_str() {
                        "finder" => Cmd::Finder("".into()),
                        "settings" => Cmd::Settings("".into()),
                        "sysmon" => Cmd::SysMon,
                        _ => Cmd::Launch(it.key.clone(), it.path.clone()),
                    },
                };
                ui.cx.send(c)
            }
            if resp.right {
                let m = dock::context(ui.cx, it);
                ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, b.cx(), q, 2.))))
            }
        }
        self.spots.insert("min".into(), (x, q.cy(), isz));
        if ui.i.right && ui.hot(r(x, q.y, (rx - x).max(0.), q.h)) {
            let m = vec![
                Item::new("System Monitor", Cmd::SysMon),
                Item::new("Show Desktop", Cmd::MinimizeAll),
                Item::sep(),
                Item::new(if fam == Fam::Plasma { "Configure Panel…" } else { "Taskbar Settings" }, Cmd::Settings(th.look.name().into())),
            ];
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, ui.i.mouse.0, q, 2.))))
        }
        self.tip(ui, q, tip);
        if ui.i.pressed && self.open.is_some() && ui.cx.cmds.is_empty() {
            ui.cx.send(Cmd::Dismiss)
        }
    }
    /// A tooltip after a short rest.
    pub(super) fn tip(&mut self, ui: &mut Ui, q: R, tip: Option<(String, f32)>) {
        let th = ui.cx.th.clone();
        let sw = ui.cx.screen.0;
        self.hover = if tip.is_some() { self.hover + ui.dt } else { 0. };
        if let Some((t, x)) = tip {
            if self.hover < 0.45 {
                ui.m.animating = true
            } else if self.open.is_none() && !t.is_empty() {
                let f = F(12.5, REG);
                let w = measure(&t, f).min(300.) + 18.;
                let b = R::center(x.clamp(w / 2. + 4., sw - w / 2. - 4.), beside(ui.cx, q, 20.), w, 25.);
                ui.panel(b, th.menu_r.min(5.), th.glass_menu);
                ui.c.text(b.inset(4.), &t, f, th.text, Al::C);
            }
        }
    }
}

/// Whether the window in front leaves nothing of the desktop to see.
fn filled(cx: &Cx) -> bool {
    let (w, h) = (cx.screen.0 * cx.scale, cx.screen.1 * cx.scale);
    cx.sys.windows.iter().any(|v| v.id == cx.sys.active && !v.min && (v.rect.2 - v.rect.0) as f32 > w * 0.97 && (v.rect.3 - v.rect.1) as f32 > h * 0.88)
}
