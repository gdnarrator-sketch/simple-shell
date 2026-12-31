//! Widgets on the desktop: a clock, the calendar, the weather, the battery and more, in the look somebody chose.
//! They sit on a grid at the side where the icons don't start, and can be dragged to another place.
use crate::config::{Fam, Widget};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use chrono::{Datelike, Timelike};

/// By id: name, symbol, what it shows, and whether it is wide
pub const KINDS: &[(&str, &str, &str, bool)] = &[
    ("clock", "Clock", "clock-3", false),
    ("calendar", "Calendar", "calendar", false),
    ("weather", "Weather", "cloud-sun", false),
    ("forecast", "Forecast", "cloud-rain", true),
    ("battery", "Battery", "battery", false),
    ("system", "This PC", "gauge", false),
    ("music", "Now Playing", "music", true),
    ("note", "Sticky Note", "sticky-note", false),
];
const S: f32 = 164.;
const G: f32 = 16.;
pub fn kind(k: &str) -> Option<&'static (&'static str, &'static str, &'static str, bool)> {
    KINDS.iter().find(|x| x.0 == k)
}
/// The next free place for something of this width.
fn free(l: &[Widget], wide: bool, rows: i32) -> (i32, i32) {
    (0..40).flat_map(|c| (0..rows.max(1)).map(move |r| (c, r))).find(|p| fits(l, *p, wide, "")).unwrap_or((0, 0))
}
fn span(k: &str) -> i32 {
    1 + kind(k).is_some_and(|k| k.3) as i32
}
fn fits(l: &[Widget], p: (i32, i32), wide: bool, but: &str) -> bool {
    let w = 1 + wide as i32;
    l.iter().filter(|o| o.kind != but).all(|o| o.row != p.1 || p.0 + w <= o.col || o.col + span(&o.kind) <= p.0)
}
/// Puts one on the desktop, or takes it away.
pub fn toggle(l: &mut Vec<Widget>, k: &str, rows: i32) {
    if l.iter().any(|w| w.kind == k) {
        return l.retain(|w| w.kind != k);
    }
    if let Some(d) = kind(k) {
        let (col, row) = free(l, d.3, rows);
        l.push(Widget { kind: k.into(), col, row })
    }
}
pub fn rows(h: f32) -> i32 {
    ((h - G) / (S + G)).floor().max(1.) as i32
}
fn at(area: R, right: bool, w: &Widget) -> R {
    let ww = if span(&w.kind) == 2 { 2. * S + G } else { S };
    let x = G + w.col as f32 * (S + G);
    r(if right { area.right() - x - ww } else { area.x + x }, area.y + G + w.row as f32 * (S + G), ww, S)
}
#[derive(Default)]
pub struct Widgets {
    /// Being dragged: which, and where it was taken
    drag: Option<(String, (f32, f32), bool)>,
}
impl Widgets {
    /// Draws them. True if the pointer is on one, so the desktop beneath leaves it alone.
    pub fn draw(&mut self, ui: &mut Ui, area: R, right: bool) -> bool {
        let list = ui.cx.cfg.widgets.clone();
        if list.is_empty() {
            return false;
        }
        let mut hit = false;
        let rows = rows(area.h - if ui.cx.th.fam == Fam::Mac { 80. } else { 0. });
        if !ui.i.down {
            if let Some((k, o, true)) = self.drag.take() {
                // it settles in the nearest place that is free
                let (x, y) = (ui.i.mouse.0 - o.0, ui.i.mouse.1 - o.1);
                let wide = span(&k) == 2;
                let ww = if wide { 2. * S + G } else { S };
                let dx = if right { area.right() - x - ww } else { x - area.x };
                let p = (((dx - G) / (S + G)).round().max(0.) as i32, ((y - area.y - G) / (S + G)).round().clamp(0., rows as f32 - 1.) as i32);
                if fits(&list, p, wide, &k) {
                    if let Some(w) = ui.cx.cfg.widgets.iter_mut().find(|w| w.kind == k) {
                        (w.col, w.row) = p
                    }
                }
                ui.m.animating = true
            }
            self.drag = None
        }
        let mut order: Vec<&Widget> = list.iter().collect();
        if let Some((k, ..)) = &self.drag {
            order.sort_by_key(|w| w.kind == *k)
        }
        for w in order {
            let home = at(area, right, w);
            let mut q = r(ui.anim(hid(&w.kind, 960), home.x, 16.), ui.anim(hid(&w.kind, 961), home.y, 16.), home.w, home.h);
            let resp = ui.click(hid(&w.kind, 962), home);
            hit |= resp.hover || resp.held;
            if resp.down {
                self.drag = Some((w.kind.clone(), (ui.i.mouse.0 - home.x, ui.i.mouse.1 - home.y), false))
            }
            if let Some((k, o, on)) = self.drag.as_mut().filter(|d| d.0 == w.kind) {
                let (x, y) = (ui.i.mouse.0 - o.0, ui.i.mouse.1 - o.1);
                *on |= (x - home.x).abs() + (y - home.y).abs() > 6.;
                if *on {
                    q = r(x, y, q.w, q.h);
                    ui.m.anim.insert(hid(k, 960), x);
                    ui.m.anim.insert(hid(k, 961), y);
                    ui.m.animating = true
                }
            }
            let moved = self.drag.as_ref().is_some_and(|d| d.2);
            if resp.right {
                let v = vec![
                    Item::new(&format!("Remove “{}”", kind(&w.kind).map_or("", |k| k.1)), Cmd::App("widget".into(), w.kind.clone())).i("x"),
                    Item::sep(),
                    Item::new("Widgets…", Cmd::Settings("Widgets".into())).i("layout-dashboard"),
                ];
                let (x, y) = (ui.i.mouse.0 * ui.c.s, ui.i.mouse.1 * ui.c.s);
                ui.cx.send(Cmd::Show(Popup::Menu("desktop".into(), v, (x, y, false))))
            }
            one(ui, &w.kind, q);
            if resp.dbl && !moved {
                let go = match w.kind.as_str() {
                    "system" => Cmd::SysMon,
                    "battery" => Cmd::Settings("Battery".into()),
                    "clock" | "calendar" => Cmd::Settings("Date & Time".into()),
                    _ => Cmd::Settings("Widgets".into()),
                };
                ui.cx.send(go)
            }
        }
        // the minute hand, the weather and the song move on by themselves
        ui.m.blink = true;
        let playing = list.iter().any(|w| w.kind == "music") && ui.cx.sys.media.as_ref().is_some_and(|m| m.playing);
        ui.m.pace = if playing { 1. } else if list.iter().any(|w| w.kind == "clock") { 5. } else { 20. };
        hit
    }
}
/// One of them, in `q`. Also used for the little ones in Settings.
pub fn one(ui: &mut Ui, k: &str, q: R) {
    let th = ui.cx.th.clone();
    let now = crate::clock::now();
    let rad = match th.fam { Fam::Mac => 23., Fam::Gnome => 16., Fam::Win10 if th.eleven => 8., Fam::Win7 => 7., Fam::Win10 => 2., _ => 8. };
    let (ink, soft) = (th.text, th.text2);
    // the sky has colors of its own; a note is yellow; everything else is a sheet of the look's
    let own = match k {
        "weather" | "forecast" => {
            let w = crate::weather::now(ui.cx.cfg.city_at);
            let (day, code) = w.as_ref().map_or((!th.dark, 0), |w| (w.day, w.code));
            Some(match (day, code) { (false, _) => (0x1b2450, 0x3b4a7c), (_, 0..=2) => (0x2f7fd8, 0x74b6ee), (_, 71..=86) => (0x7f93aa, 0xb7c5d3), _ => (0x4d6580, 0x8ca2b6) })
        }
        "note" => Some((0xffe483, 0xfbd75e)),
        _ => None,
    };
    ui.c.shadow(q, rad, 16., 4., Col::BLACK.a(0.20));
    match own {
        Some((a, b)) => ui.c.rr_grad(q, rad, rgb(a), rgb(b), false),
        None if th.liquid && !th.dark => ui.c.rr(q, rad, Col::WHITE.a(0.94)),
        None => ui.c.rr(q, rad, th.win.a(if th.dark { 0.92 } else { 0.97 })),
    }
    ui.c.stroke(q, rad, 0.6, if th.dark { Col::WHITE.a(0.12) } else { Col::BLACK.a(0.07) });
    let i = q.inset(16.);
    let red = rgb(0xff453a);
    let label = |ui: &mut Ui, s: &str, c: Col| { ui.c.text(r(i.x, i.y - 2., i.w, 16.), s, F(12., SEMI), c, Al::L); };
    match k {
        "clock" => {
            let (cx, cy, rr) = (q.cx(), q.cy(), q.h / 2. - 13.);
            ui.c.circle(cx, cy, rr, if th.dark { rgb(0x2a2a2c) } else { rgb(0xf4f4f6) });
            for n in 1..=12 {
                let a = n as f32 / 12. * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                ui.c.text(R::center(cx + (rr - 12.) * a.cos(), cy + (rr - 12.) * a.sin(), 20., 16.), &n.to_string(), F(12., MED), ink, Al::C)
                ;
            }
            let mn = now.minute() as f32 + now.second() as f32 / 60.;
            let hr = (now.hour() % 12) as f32 + mn / 60.;
            for (v, l, w) in [(hr / 12., 0.50, 4.2), (mn / 60., 0.80, 3.)] {
                let a = v * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                ui.c.line(&[(cx, cy), (cx + rr * l * a.cos(), cy + rr * l * a.sin())], w, ink);
            }
            ui.c.circle(cx, cy, 3.4, rgb(0xff9f0a))
        }
        "calendar" => {
            label(ui, &now.format("%B").to_string().to_uppercase(), red);
            let first = now.date().with_day(1).unwrap();
            let ws = ui.cx.cfg.week_start % 7;
            let lead = (first.weekday().num_days_from_sunday() + 7 - ws) % 7;
            let days = (28..=31).rev().find(|d| first.with_day(*d).is_some()).unwrap_or(30);
            let cw = i.w / 7.;
            let weeks = (lead + days).div_ceil(7).max(5) as f32;
            let rh = (i.bottom() - i.y - 34.) / weeks;
            for d in 0..7 {
                let n = crate::tongue::week()[((d + ws) % 7) as usize];
                ui.c.text(r(i.x + d as f32 * cw, i.y + 17., cw, 14.), n, F(10., SEMI), soft, Al::C);
            }
            for d in 1..=days {
                let p = lead + d - 1;
                let b = r(i.x + (p % 7) as f32 * cw, i.y + 34. + (p / 7) as f32 * rh, cw, rh);
                let on = d == now.day();
                if on {
                    ui.c.circle(b.cx(), b.cy(), (cw.min(rh) / 2.).max(8.), red)
                }
                let end = matches!((p % 7 + ws) % 7, 0 | 6);
                ui.c.text(b, &d.to_string(), F(10.5, if on { BOLD } else { MED }), if on { Col::WHITE } else if end { soft } else { ink }, Al::C);
            }
        }
        "weather" | "forecast" => {
            let c = ui.cx.cfg.clone();
            let deg = |t: f32| format!("{:.0}°", if c.fahrenheit { t * 1.8 + 32. } else { t });
            let (w, wide) = (Col::WHITE, k == "forecast");
            let place = if c.city.is_empty() { "No city yet" } else { &c.city };
            ui.c.text(r(i.x, i.y - 2., i.w, 18.), &fit(&crate::tongue::own(place), F(14., SEMI), i.w, false), F(14., SEMI), w, Al::L);
            match crate::weather::now(c.city_at) {
                Some(n) => {
                    let (s, t) = crate::weather::sky(n.code, n.day);
                    ui.c.text(r(i.x, i.y + 14., 120., 46.), &deg(n.t), F(40., LIGHT), w, Al::L);
                    let hl = format!("H:{}  L:{}", deg(n.hi), deg(n.lo));
                    if wide {
                        ui.c.sym_w(s, i.right() - 10., i.y + 8., 19., w, 1.9);
                        ui.c.text(r(i.x, i.y + 24., i.w, 15.), t, F(12., MED), w, Al::Rt);
                        ui.c.text(r(i.x, i.y + 40., i.w, 15.), &hl, F(12., MED), w.a(0.85), Al::Rt);
                        let cw = i.w / n.hours.len().max(1) as f32;
                        for (j, (h, t, code)) in n.hours.iter().enumerate() {
                            let x = i.x + j as f32 * cw;
                            let hh = if c.clock_24h { format!("{h:02}") } else { format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if *h < 12 { "AM" } else { "PM" }) };
                            ui.c.text(r(x, i.y + 74., cw, 14.), &hh, F(10.5, SEMI), w.a(0.75), Al::C);
                            ui.c.sym_w(crate::weather::sky(*code, (7..19).contains(h)).0, x + cw / 2., i.y + 100., 17., w, 1.9);
                            ui.c.text(r(x, i.y + 114., cw, 16.), &deg(*t), F(12.5, SEMI), w, Al::C);
                        }
                    } else {
                        ui.c.sym_w(s, i.x + 10., i.bottom() - 42., 19., w, 1.9);
                        ui.c.text(r(i.x, i.bottom() - 30., i.w, 15.), t, F(12., SEMI), w, Al::L);
                        ui.c.text(r(i.x, i.bottom() - 14., i.w, 15.), &hl, F(12., SEMI), w, Al::L);
                    }
                }
                None => {
                    ui.c.sym_w("cloud-sun", q.cx(), q.cy() - 2., 36., w.a(0.9), 1.6);
                    ui.c.text(r(i.x, i.bottom() - 18., i.w, 16.), if c.city.is_empty() { "Choose one in Settings" } else { "Looking up…" }, F(11.5, MED), w.a(0.85), Al::C);
                }
            }
        }
        "battery" => {
            label(ui, "Battery", soft);
            let (cx, cy, rr) = (q.cx(), q.cy() + 8., 42.);
            ui.c.ring(cx, cy, rr, 9., ink.a(0.12));
            match ui.cx.sys.battery {
                Some((p, plug)) => {
                    let c = if p <= 20 && !plug { red } else { rgb(0x34c759) };
                    let a = -std::f32::consts::FRAC_PI_2;
                    if p > 0 {
                        ui.c.arc(cx, cy, rr, a, a + p as f32 / 100. * std::f32::consts::TAU * 0.9999, 9., c)
                    }
                    ui.c.text(R::center(cx, cy, 80., 30.), &format!("{p}%"), F(20., SEMI), ink, Al::C);
                    if plug {
                        ui.c.sym_w("*zap", cx, cy + 22., 13., c, 1.6)
                    }
                }
                None => {
                    ui.c.sym_w("plug", cx, cy - 6., 24., soft, 1.8);
                    ui.c.text(R::center(cx, cy + 16., 80., 16.), "No battery", F(10.5, MED), soft, Al::C);
                }
            }
        }
        "system" => {
            label(ui, &crate::plat::os("This PC"), soft);
            let disk = ui.cx.sys.drives.first().map_or(0., |d| 1. - d.free as f32 / d.total.max(1) as f32);
            for (j, (n, v, c)) in [("Processor", ui.cx.sys.cpu, 0x0a84ff), ("Memory", ui.cx.sys.mem, 0xbf5af2), ("Disk", disk, 0xff9f0a)].into_iter().enumerate() {
                let y = i.y + 22. + j as f32 * 38.;
                ui.c.text(r(i.x, y, i.w, 16.), n, F(12., MED), ink, Al::L);
                ui.c.text(r(i.x, y, i.w, 16.), &format!("{:.0}%", v * 100.), F(12., SEMI), ink, Al::Rt);
                let b = r(i.x, y + 19., i.w, 6.);
                ui.c.rr(b, 3., ink.a(0.12));
                ui.c.rr(r(b.x, b.y, (b.w * v.clamp(0., 1.)).max(6.), 6.), 3., rgb(c))
            }
        }
        "music" => {
            let m = ui.cx.sys.media.clone();
            let a = r(i.x, i.y, i.h, i.h);
            match m.as_ref().and_then(|m| m.art.clone()) {
                Some(p) => ui.c.cover(&p, a, 12.),
                None => {
                    ui.c.rr_grad(a, 12., ink.a(0.10), ink.a(0.18), false);
                    ui.c.sym_w("music", a.cx(), a.cy(), 40., soft, 1.6)
                }
            }
            let t = r(a.right() + 16., i.y, i.right() - a.right() - 16., i.h);
            let (n, by, on) = m.as_ref().map_or(("Not Playing".to_string(), String::new(), false), |m| (m.title.clone(), m.artist.clone(), m.playing));
            ui.c.para(r(t.x, t.y + 8., t.w, 36.), &n, F(14.5, SEMI), ink, 18., 2, Al::L);
            ui.c.text(r(t.x, t.y + 48., t.w, 16.), &fit(&by, F(12.5, REG), t.w, false), F(12.5, REG), soft, Al::L);
            if let Some(m) = m.as_ref().filter(|m| m.len > 0.) {
                let b = r(t.x, t.y + 76., t.w, 4.);
                ui.c.rr(b, 2., ink.a(0.14));
                ui.c.rr(r(b.x, b.y, (b.w * (m.at() / m.len).clamp(0., 1.)).max(4.), 4.), 2., ink.a(0.7))
            }
            for (j, (s, z, c)) in [("*skip-back", 18., Cmd::Prev), (if on { "*pause" } else { "*play" }, 24., Cmd::PlayPause), ("*skip-forward", 18., Cmd::Next)].into_iter().enumerate() {
                let (x, y) = (t.cx() + (j as f32 - 1.) * 44., t.bottom() - 16.);
                ui.c.sym_w(s, x, y, z, if m.is_some() { ink } else { soft }, 1.6);
                if m.is_some() && ui.i.released && R::center(x, y, 36., 32.).has(ui.i.mouse) && ui.i.inside && (ui.m.press_at.0 - ui.i.mouse.0).abs() < 6. {
                    ui.cx.send(c)
                }
            }
        }
        _ => {
            let t = ui.cx.cfg.sticky.clone();
            let c = rgb(0x4a3b05);
            let e = if t.is_empty() { "Write something on this note in Settings › Widgets." } else { &t };
            ui.c.para(r(i.x, i.y, i.w, i.h), e, F(13.5, MED), if t.is_empty() { c.a(0.55) } else { c }, 18., 7, Al::L);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_never_lie_on_each_other() {
        let mut l = vec![];
        for k in KINDS {
            toggle(&mut l, k.0, 3);
        }
        assert_eq!(l.len(), KINDS.len());
        for a in &l {
            assert!(a.row < 3 && fits(&l, (a.col, a.row), span(&a.kind) == 2, &a.kind), "{a:?}");
        }
        toggle(&mut l, "clock", 3);
        assert!(l.len() == KINDS.len() - 1 && !l.iter().any(|w| w.kind == "clock"));
        toggle(&mut l, "nonsense", 3);
        assert_eq!(l.len(), KINDS.len() - 1);
    }
}
