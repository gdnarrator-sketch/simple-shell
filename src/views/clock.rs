//! The Clock app: the world on a map, alarms, a stopwatch and timers.
use super::window;
use crate::clock::{millis, zone};
use crate::clocks::{self, *};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

const TABS: [&str; 4] = ["World Clock", "Alarms", "Stopwatch", "Timers"];
const GREEN: u32 = 0x28c840;
const RED: u32 = 0xff3b30;
const LAP: f32 = 29.6;
const CARD: u32 = 0x323232;
/// From here north to the pole there is only ice and sea
const NORTH: f32 = 86.;
#[derive(Clone, PartialEq)]
enum Sheet {
    City,
    Alarm(Alarm),
}
pub struct Clock {
    pub tab: usize,
    /// The drop of glass on the bar, while it is held or on its way
    lens: Option<f32>,
    still: bool,
    sheet: Option<Sheet>,
    find: String,
    land: Option<Vec<u8>>,
    map: Option<(i64, Arc<Pixmap>)>,
    set: [u32; 3],
    typed: bool,
    pick: usize,
    name: String,
    sound: String,
    /// Another timer is being set while some run
    more: bool,
    night: Option<((Col, bool, crate::looks::Look), Box<crate::theme::Theme>)>,
    /// Pictures and tests stand at this moment
    pub stand: Option<i64>,
}
fn hour(t: i64, off: i32, h24: bool, secs: bool) -> String {
    let d = chrono::DateTime::from_timestamp(t + off as i64, 0).unwrap_or_default();
    d.format(match (h24, secs) { (true, false) => "%H:%M", (true, true) => "%H:%M:%S", (_, false) => "%-I:%M %p", _ => "%-I:%M:%S %p" }).to_string()
}
fn round(ui: &mut Ui, id: u64, q: R, label: &str, col: Option<u32>, on: bool) -> bool {
    let th = ui.cx.th.clone();
    let p = if on { ui.click(id, q) } else { Resp::default() };
    let (bg, ink) = match col {
        Some(c) if on => (rgb(c).mix(Col::BLACK, if p.held { 0.18 } else if p.hover { 0.06 } else { 0. }), Col::WHITE),
        _ => (th.text.a(if p.held { 0.18 } else if p.hover { 0.13 } else if on { 0.09 } else { 0.04 }), th.text.a(if on { 0.9 } else { 0.28 })),
    };
    ui.c.rr(q, q.h / 2., bg);
    ui.c.text(q, label, F(13.5, MED), ink, Al::C);
    p.clicked
}
/// Digits that each keep their place, so nothing trembles while they change.
fn digits(ui: &mut Ui, cx: f32, cy: f32, s: &str, f: F, col: Col) -> f32 {
    let (d, p) = (measure("0", f), measure(":", f).max(f.0 * 0.26));
    let w: f32 = s.chars().map(|c| if c.is_ascii_digit() { d } else { p }).sum();
    let mut x = cx - w / 2.;
    for c in s.chars() {
        let k = if c.is_ascii_digit() { d } else { p };
        ui.c.text(R::center(x + k / 2., cy - if c == ':' { f.0 * 0.06 } else { 0. }, k + 20., f.0 * 1.3), &c.to_string(), f, col, Al::C);
        x += k
    }
    w
}
fn span(ms: i64, parts: bool) -> String {
    let c = ms / 10;
    let (h, m, s) = (c / 360_000, c / 6000 % 60, c / 100 % 60);
    if parts { if h > 0 { format!("{h}:{m:02}:{s:02}.{:02}", c % 100) } else { format!("{m:02}:{s:02}.{:02}", c % 100) } } else if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}
impl Clock {
    pub const SIZE: (f32, f32) = (984., 738.);
    pub fn new(tab: &str) -> Clock {
        Clock { tab: TABS.iter().position(|t| t.eq_ignore_ascii_case(tab)).unwrap_or(0), lens: None, still: false, sheet: None, find: String::new(), land: None, map: None, set: [0, 15, 0], typed: false, pick: 1, name: String::new(), sound: String::new(), more: false, night: None, stand: None }
    }
    pub fn choose(&mut self) {
        self.sheet = Some(Sheet::City)
    }
    /// The bar shows its drop of glass, for pictures.
    pub fn hold(&mut self, at: f32) {
        (self.lens, self.still) = (Some(at), true)
    }
    fn now(&self) -> i64 {
        self.stand.unwrap_or_else(millis)
    }
    /// The sound picked in a menu.
    pub fn ring(&mut self, s: &str) {
        match &mut self.sheet {
            Some(Sheet::Alarm(a)) => a.sound = s.into(),
            _ => self.sound = s.into(),
        }
        if let Some(r) = crate::sound::RINGS.iter().find(|r| r.0 == s) { crate::sound::play(r.0) }
    }
    /// Dark whatever the rest of the desktop wears; only the accent color is the desktop's.
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        if ui.cx.th.dark { return self.paint(ui, w, h) }
        let k = (ui.cx.th.accent, ui.cx.th.liquid, ui.cx.th.look);
        if self.night.as_ref().is_none_or(|n| n.0 != k) {
            let mut c = ui.cx.cfg.clone();
            c.mode = crate::config::Mode::Dark;
            self.night = Some((k, Box::new(crate::theme::Theme::new(&c))))
        }
        let day = std::mem::replace(&mut ui.cx.th, (*self.night.as_ref().unwrap().1).clone());
        let out = self.paint(ui, w, h);
        ui.cx.th = day;
        out
    }
    fn paint(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, rgb(0x1e1e1e));
        let page = r(q.x, q.y + 50., q.w, q.h - 50.);
        // what is under a sheet doesn't notice the pointer
        let i = ui.i;
        static CALM: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
        if self.sheet.is_some() { ui.i = CALM.get_or_init(|| Input { focused: true, ..Default::default() }) }
        match self.tab {
            0 => self.world(ui, page),
            1 => self.alarms(ui, page),
            2 => self.watch(ui, page),
            _ => self.timers(ui, page),
        }
        let (_, rr) = ui.button_room(true);
        self.bar(ui, q);
        let plus = self.tab != 2 && !(self.tab == 3 && (self.more || ui.cx.cfg.clocks.timers.is_empty()));
        if plus {
            let b = R::center(q.right() - rr - 25., q.y + 25., 34., 34.);
            if th.liquid { window::capsule(ui, b) } else { ui.c.rr(b, th.ctl_r.min(17.), th.ctl) }
            let p = ui.click(hid("ck-plus", 0), b);
            if p.hover { ui.c.rr(b, if th.liquid { 17. } else { th.ctl_r.min(17.) }, th.hover) }
            ui.c.sym_w("plus", b.cx(), b.cy(), 18., th.text, 2.);
            if p.clicked {
                self.find.clear();
                match self.tab {
                    0 => self.sheet = Some(Sheet::City),
                    1 => self.sheet = Some(Sheet::Alarm(Alarm::default())),
                    _ => self.more = true,
                }
            }
        }
        if self.tab == 2 {
            let b = R::center(q.right() - rr - 25., q.y + 25., 34., 34.);
            if th.liquid { window::capsule(ui, b) } else { ui.c.rr(b, th.ctl_r.min(17.), th.ctl) }
            let p = ui.click(hid("ck-pop", 0), b);
            if p.hover { ui.c.rr(b, if th.liquid { 17. } else { th.ctl_r.min(17.) }, th.hover) }
            let on = ui.cx.cfg.clocks.float;
            ui.c.sym_w("picture-in-picture-2", b.cx(), b.cy(), 16.5, if on { th.accent } else { th.text }, 2.);
            if p.hover { hint(ui, r(b.right() - 236., b.bottom() + 8., 236., 24.), if on { "Bring it back" } else { "In front of everything, games too" }) }
            if p.clicked { ui.cx.send(Cmd::App("clock-float".into(), String::new())) }
        }
        let mut out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 25. }, ui.i.focused, true);
        ui.i = i;
        if self.sheet.is_some() {
            out = 0;
            self.sheet(ui, q)
        }
        window::end(ui, q);
        if out == 0 && ui.i.pressed && ui.m.active == 0 && self.sheet.is_none() && r(q.x, q.y, q.w, 50.).has(ui.i.mouse) {
            if ui.i.dbl { return 3 }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    /// The four pages. Hold the bar and a drop of glass follows the pointer, larger than the bar itself.
    fn bar(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let b = R::center(q.cx(), q.y + 25., 368., 34.);
        if !th.liquid {
            if let Some(i) = ui.segmented(hid("ck-tab", 0), R::center(b.cx(), b.cy(), 380., 28.), &TABS, self.tab, false) { self.tab = i }
            return;
        }
        window::capsule(ui, b);
        let w = (b.w - 6.) / 4.;
        let mid = |i: usize| b.x + 3. + w * (i as f32 + 0.5);
        let id = hid("ck-tab", 0);
        let p = ui.click(id, b);
        let m = ui.i.mouse.0;
        let near = |x: f32| (((x - b.x - 3.) / w).floor().max(0.) as usize).min(3);
        if p.down { self.lens = Some(mid(self.tab)) }
        let held = ui.m.active == id && ui.i.down;
        let to = if held { m.clamp(mid(0), mid(3)) } else { mid(self.tab) };
        if ui.i.released && self.lens.is_some() { self.tab = near(m.clamp(b.x, b.right())) }
        let hot = self.lens.is_some() && (held || (self.lens.unwrap() - mid(self.tab)).abs() > 0.8);
        let t = ui.anim(hid("ck-lens", 0), hot as u8 as f32, 16.);
        let t = if self.still { 1. } else { t };
        if let Some(x) = self.lens.filter(|_| !self.still) {
            let n = x + (to - x) * (1. - (-ui.dt * 18.).exp());
            self.lens = if !held && t < 0.02 { None } else { Some(n) };
            ui.m.animating |= self.lens.is_some()
        }
        let at = self.lens.unwrap_or(mid(self.tab));
        let labels = |ui: &mut Ui, k: f32, ink: Col, dx: f32| for (i, s) in TABS.iter().enumerate() {
            // seen through the drop, everything is a little larger and further from its middle
            let x = at + (mid(i) - at) * k + dx;
            ui.c.text(R::center(x, b.cy(), w + 20., 24.), s, F(13. * k, MED), ink, Al::C);
        };
        let ink = th.text;
        let pill = R::center(at, b.cy(), w - 4., 27.);
        let over = if p.hover && !held { Some(near(m)) } else { None };
        if let Some(i) = over.filter(|i| *i != self.tab) { ui.c.rr(R::center(mid(i), b.cy(), w - 4., 27.), 13.5, th.text.a(0.07)) }
        ui.c.rr(pill, 13.5, th.text.a(0.13 * (1. - t)));
        labels(ui, 1., ink, 0.);
        if t < 0.03 { return }
        let l = R::center(at, b.cy(), w - 4. + 22. * t, 27. + 15. * t);
        let rad = l.h / 2.;
        ui.c.shadow(l, rad, 10., 2., Col::BLACK.a(0.30 * t));
        ui.clip_push(l);
        let bg = rgb(0x2a2a2c);
        ui.c.rr(l, rad, bg.a(t));
        ui.c.rr_grad(l, rad, Col::WHITE.a(0.05 * t), Col::WHITE.a(0.), false);
        let k = 1. + 0.07 * t;
        let side = 9.;
        ui.clip_push(r(l.x + side, l.y, l.w - 2. * side, l.h));
        labels(ui, k, ink.a(t), 0.);
        ui.clip_pop();
        // at its two ends the light falls apart into colors, and what is behind bends
        for s in [-1f32, 1.] {
            let e = if s < 0. { r(l.x, l.y, side, l.h) } else { r(l.right() - side, l.y, side, l.h) };
            ui.clip_push(e);
            for (c, d) in [(rgb(0x3d7bff), 2.2), (rgb(0xffb02e), -2.2), (ink, 0.)] { labels(ui, 1.16, c.a(0.8 * t), s * (d - 5.)) }
            ui.clip_pop()
        }
        ui.clip_pop();
        ui.c.stroke(l, rad, 0.8, Col::BLACK.a(0.65 * t));
        ui.c.stroke(l.inset(1.), rad - 1., 1., Col::WHITE.a(0.20 * t));
        ui.clip_push(r(l.x, l.y, l.w, 5.));
        ui.c.stroke(l.inset(2.), rad - 2., 1., rgb(0xffa85c).a(0.35 * t));
        ui.c.stroke(l.inset(3.), rad - 3., 1., rgb(0x5cc8ff).a(0.22 * t));
        ui.clip_pop()
    }

    // ---------------------------------------------------------------- the world

    fn chart(&mut self, now: i64) -> Arc<Pixmap> {
        let k = now.div_euclid(60);
        if let Some(m) = self.map.as_ref().filter(|m| m.0 == k) { return m.1.clone() }
        let land = self.land.get_or_insert_with(|| {
            let p = Pixmap::decode_png(include_bytes!("../../assets/clock/land.png")).unwrap();
            p.pixels().iter().map(|p| p.red()).collect()
        });
        let s = clocks::sun(now);
        let (w, h) = (1536usize, 750usize);
        let across: Vec<f32> = (0..w).map(|x| (((x as f32 + 0.5) / w as f32 * 360. - 180.).to_radians() - s.1).cos()).collect();
        let (night, day) = (27f32, 58f32);
        let mut b = vec![255u8; w * h * 4];
        for y in 0..h {
            let lat = NORTH - (y as f32 + 0.5) / h as f32 * (NORTH + 90.);
            let (a, c) = (lat.to_radians().sin() * s.0.sin(), lat.to_radians().cos() * s.0.cos());
            // the land at this height, between two rows of the mask
            let v = (90. - lat) / 180. * 1024. - 0.5;
            let (v0, vf) = (v.floor().clamp(0., 1022.) as usize, v.fract().clamp(0., 1.));
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32 * 2048. - 0.5;
                let (u0, uf) = (u.floor().clamp(0., 2046.) as usize, u.fract().clamp(0., 1.));
                let g = |x: usize, y: usize| land[y * 2048 + x] as f32;
                let l = (g(u0, v0) * (1. - uf) + g(u0 + 1, v0) * uf) * (1. - vf) + (g(u0, v0 + 1) * (1. - uf) + g(u0 + 1, v0 + 1) * uf) * vf;
                let l = l / 255.;
                // a hair of twilight, so the edge is smooth
                let up = ((a + c * across[x]) / 0.012 + 0.5).clamp(0., 1.);
                let i = (y * w + x) * 4;
                b[i..i + 3].fill(((night + (day - night) * up) * l) as u8)
            }
        }
        let p = Arc::new(Pixmap::from_vec(b, tiny_skia::IntSize::from_wh(w as u32, h as u32).unwrap()).unwrap());
        self.map = Some((k, p.clone()));
        p
    }
    fn world(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let ms = self.now();
        let now = ms.div_euclid(1000);
        let h24 = ui.cx.cfg.clock_24h;
        let l: Vec<&'static City> = ui.cx.cfg.clocks.cities.iter().filter_map(|k| clocks::city(k)).collect();
        let mh = (q.w * (NORTH + 90.) / 360.).round();
        let (cw, ch, gap, pad) = (179., 214., 15., 14.);
        let cols = (((q.w - 2. * pad + gap) / (cw + gap)) as usize).max(1);
        let tot = mh + pad + l.len().div_ceil(cols) as f32 * (ch + gap) + 4.;
        let id = hid("ck-world", 0);
        let off = ui.scroll_begin(id, q, tot);
        let m = r(q.x, q.y - off, q.w, mh);
        let at = |lat: f32, lon: f32| (m.x + (lon + 180.) / 360. * m.w, m.y + (NORTH - lat) / (NORTH + 90.) * m.h);
        if m.bottom() > q.y {
            let p = self.chart(now);
            ui.c.image(&p, m, 1.);
            for i in 1..12 { ui.c.rect(r((m.x + m.w * i as f32 / 12.).round(), m.y, 0.6, m.h), th.text.a(0.14)) }
            // where day meets night
            let s = clocks::sun(now);
            let pts: Vec<_> = (0..=180).map(|i| {
                let lon = -180. + 2. * i as f32;
                let h = lon.to_radians() - s.1;
                at((-h.cos() / s.0.tan()).atan().to_degrees().clamp(-90., NORTH), lon)
            }).collect();
            ui.c.line(&pts, 1., Col::WHITE.a(0.62));
            for c in &l {
                let (x, y) = at(c.lat, c.lon);
                let t = hour(now, c.ahead(now), h24, false);
                let f = F(12., BOLD);
                let w = measure(c.name, f);
                // near the right edge the words stand on the other side
                let left = x + 10. + w > m.right() - 6.;
                let tx = if left { x - 8. - w } else { x + 7. };
                ui.c.circle(x, y, 4., th.accent);
                let ink = Col::WHITE;
                ui.c.text(r(tx, y - 8.5, w + 6., 16.), c.name, f, ink, Al::L);
                ui.c.text(r(tx, y + 5., 80., 13.), &t, F(8.8, MED), ink.a(0.92), Al::L);
            }
        }
        let own = zone(now);
        let mut gone = None;
        for (i, c) in l.iter().enumerate() {
            let b = r(q.x + pad + (i % cols) as f32 * (cw + gap), m.bottom() + pad + (i / cols) as f32 * (ch + gap), cw, ch);
            if b.bottom() < q.y || b.y > q.bottom() { continue }
            ui.c.rr(b, 11., rgb(CARD));
            let o = c.ahead(now);
            let day = clocks::height(clocks::sun(now), c.lat, c.lon) > -0.01454;
            dial(ui, b.cx(), b.y + 77., 57.5, (now + o as i64) as f64 + ms.rem_euclid(1000) as f64 / 1000., day);
            ui.c.text(r(b.x + 6., b.y + 150., b.w - 12., 18.), &fit(&format!("{}, {}", c.name, hour(now, o, h24, false)), F(12.5, MED), b.w - 12., false), F(12.5, MED), th.text, Al::C);
            let d = (now + o as i64).div_euclid(86400) - (now + own as i64).div_euclid(86400);
            let day = match d { 0 => "Today", 1 => "Tomorrow", -1 => "Yesterday", _ => "" };
            let v = o - own;
            let mut s = format!("{}{}", if v < 0 { "-" } else { "+" }, v.abs() / 3600);
            if v % 3600 != 0 { s += &format!(":{:02}", v.abs() % 3600 / 60) }
            ui.c.text(r(b.x + 6., b.y + 167., b.w - 12., 16.), &format!("{day}, {s} HRS"), F(12., REG), th.text2, Al::C);
            let y = b.y + 192.;
            match clocks::sunrise(c, now) {
                Some((u, d)) => for (k, (s, t)) in [("sunrise", u), ("sunset", d)].into_iter().enumerate() {
                    let t = hour(t, c.ahead(t), h24, false);
                    let f = F(11.5, REG);
                    let w = measure(&t, f);
                    let x = b.cx() + if k == 0 { -(w + 6.) } else { 22. };
                    ui.c.sym_w(s, x - 9., y, 12.5, th.text2, 2.);
                    ui.c.text(r(x, y - 8., w + 4., 16.), &t, f, th.text2, Al::L);
                },
                None => { ui.c.text(r(b.x, y - 8., b.w, 16.), if day_long(c, now) { "The sun doesn’t set" } else { "The sun doesn’t rise" }, F(11.5, REG), th.text2, Al::C); }
            }
            if ui.hot(b) {
                let k = r(b.x + 7., b.y + 7., 22., 22.);
                let p = ui.click(hid(c.name, 1501), k);
                ui.c.circle(k.cx(), k.cy(), 10., th.text.a(if p.hover { 0.28 } else { 0.14 }));
                ui.c.sym_w("x", k.cx(), k.cy(), 11., th.text, 2.6);
                if p.clicked { gone = Some(c.key()) }
            }
        }
        ui.scroll_end(id, q, tot);
        if let Some(k) = gone {
            ui.cx.cfg.clocks.cities.retain(|c| *c != k);
            ui.cx.send(Cmd::ConfigChanged)
        }
        if self.stand.is_none() { tick(ui, 1. - ms.rem_euclid(1000) as f32 / 1000. + 0.01) }
    }

    // ---------------------------------------------------------------- alarms

    fn alarms(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let l = ui.cx.cfg.clocks.alarms.clone();
        if l.is_empty() {
            ui.c.sym_w("alarm-clock", q.cx(), q.y + q.h * 0.46, 40., th.text2, 2.2);
            ui.c.text(R::center(q.cx(), q.y + q.h * 0.46 + 54., 400., 34.), "No Alarms", F(23., BOLD), th.text.a(0.85), Al::C);
            return;
        }
        let (cw, ch, gap, pad) = (179., 173.5, 15., 14.);
        let cols = (((q.w - 2. * pad + gap) / (cw + gap)) as usize).max(1);
        let tot = l.len().div_ceil(cols) as f32 * (ch + gap) + 30.;
        let id = hid("ck-alarms", 0);
        let off = ui.scroll_begin(id, q, tot);
        let now = self.now();
        for (i, a) in l.iter().enumerate() {
            let b = r(q.x + pad + (i % cols) as f32 * (cw + gap), q.y + 15. - off + (i / cols) as f32 * (ch + gap), cw, ch);
            if b.bottom() < q.y || b.y > q.bottom() { continue }
            ui.c.rr(b, 11., rgb(CARD));
            if ui.hot(b) { ui.c.rr(b, 11., Col::WHITE.a(0.03)) }
            let k = if a.on { 1. } else { 0.42 };
            let ink = Col::WHITE.a(k);
            let t = hour(a.h as i64 * 3600 + a.m as i64 * 60, 0, ui.cx.cfg.clock_24h, false);
            let (d, p) = t.split_once(' ').unwrap_or((&t, ""));
            let (x, f) = (b.x + 23., F(38.5, LIGHT));
            let w = measure(d, f);
            ui.c.text(r(x - 1., b.y + 26., w + 20., 46.), d, f, ink, Al::L);
            ui.c.text(r(x + w + 3., b.y + 36.5, 60., 34.), p, F(25.5, REG), ink, Al::L);
            let g = F(12.8, REG);
            let sound = crate::sound::RINGS.iter().find(|r| r.0 == a.sound).unwrap_or(&crate::sound::RINGS[0]).1;
            let left = a.on && a.next > 0 && ui.hot(b);
            let m = (a.next - now + 59_999).max(0) / 60_000;
            // under the pointer: how long that still is
            let name = if !left { a.name.clone() } else if m >= 1440 { format!("In {} d {} h", m / 1440, m % 1440 / 60) } else if m >= 60 { format!("In {} h {} min", m / 60, m % 60) } else { format!("In {m} min") };
            ui.c.text(r(x, b.y + 69., b.w - 34., 17.), &fit(if name.is_empty() { "Alarm" } else { &name }, F(12.8, MED), b.w - 34., false), F(12.8, MED), ink, Al::L);
            ui.c.text(r(x, b.y + 85., b.w - 30., 17.), &fit(&format!("Repeat: {}", days(a.days)), g, b.w - 30., false), g, Col::WHITE.a(0.55 * k), Al::L);
            ui.c.text(r(x, b.y + 101., b.w - 30., 17.), &format!("Sound: {sound}"), g, Col::WHITE.a(0.55 * k), Al::L);
            if switch(ui, hid("ck-al", i), r(b.x + 30., b.y + 125., 52., 23.), a.on) {
                let mut a = a.clone();
                a.on = !a.on;
                ui.cx.cfg.clocks.set(a, now, zone);
                ui.cx.send(Cmd::ConfigChanged)
            } else if ui.click(hid("ck-ale", i), b).clicked {
                self.sheet = Some(Sheet::Alarm(a.clone()))
            }
        }
        ui.scroll_end(id, q, tot);
        tick(ui, 10.)
    }

    // ---------------------------------------------------------------- stopwatch

    fn watch(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let now = self.now();
        let mut w = ui.cx.cfg.clocks.watch.clone();
        let t = w.now(now);
        let run = w.since.is_some();
        digits(ui, q.cx(), q.y + 69., &span(t, true), F(82., LIGHT), th.text);
        let x = q.cx() - 154.;
        for (s, a) in [("Lap No.", Al::L), ("Split", Al::C), ("Total", Al::Rt)] { ui.c.text(r(x, q.y + 142., 308., 18.), s, F(11.5, REG), th.text.a(0.30), a); }
        ui.c.rect(r(x, q.y + 165., 308., 0.7), th.sep);
        let mut all: Vec<(usize, i64, i64)> = w.laps.iter().enumerate().map(|(i, e)| (i + 1, e - if i > 0 { w.laps[i - 1] } else { 0 }, *e)).collect();
        // the fastest and the slowest, one of each, among the laps that are over
        let (lo, hi) = (all.iter().min_by_key(|l| l.1).map_or(0, |l| l.0), all.iter().rev().max_by_key(|l| l.1).map_or(0, |l| l.0));
        let many = all.len() > 1;
        if t > 0 { all.push((all.len() + 1, t - w.laps.last().copied().unwrap_or(0), t)) }
        let b = r(q.x, q.y + 166., q.w, q.h - 166. - 92.);
        let id = hid("ck-laps", 0);
        let tot = all.len() as f32 * LAP + 6.;
        let off = ui.scroll_begin(id, b, tot);
        let last = all.len();
        for (i, (n, s, e)) in all.iter().rev().enumerate() {
            let k = r(x, b.y + i as f32 * LAP - off, 308., LAP);
            if k.bottom() < b.y || k.y > b.bottom() { continue }
            let c = if many && *n != last && *n == lo { rgb(GREEN) } else if many && *n != last && *n == hi { rgb(RED) } else { th.text };
            ui.c.text(k, &format!("Lap {n}"), F(12.5, REG), c, Al::L);
            digits(ui, k.cx(), k.cy(), &span(*s, true), F(12.5, REG), c);
            digits(ui, k.right() - 26., k.cy(), &span(*e, true), F(12.5, REG), c);
            ui.c.rect(r(k.x, k.bottom(), k.w, 0.6), th.sep)
        }
        ui.scroll_end(id, b, tot);
        let y = q.bottom() - 74.;
        let old = w.clone();
        if round(ui, hid("ck-lap", 0), r(q.cx() - 154., y, 144., 27.), if run || t == 0 { "Lap" } else { "Reset" }, None, t > 0) {
            if run { w.laps.push(t) } else { w = Watch::default() }
        }
        if round(ui, hid("ck-go", 0), r(q.cx() + 10., y, 144., 27.), if run { "Stop" } else { "Start" }, Some(if run { RED } else { GREEN }), true) || ui.i.focused && ui.i.text == " " { w.press(now) }
        if w != old {
            ui.cx.cfg.clocks.watch = w;
            ui.cx.send(Cmd::ConfigChanged)
        }
        ui.m.animating |= run && self.stand.is_none()
    }

    // ---------------------------------------------------------------- timers

    fn timers(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let now = self.now();
        let l = ui.cx.cfg.clocks.timers.clone();
        if l.is_empty() || self.more { return self.set(ui, q, !l.is_empty()) }
        let big = l.len() == 1;
        let (cw, ch) = if big { (420., 470.) } else { (286., 330.) };
        let cols = if big { 1 } else { ((q.w - 40.) / (cw + 14.)).floor().max(1.) as usize };
        let rows = l.len().div_ceil(cols);
        let wide = cols.min(l.len()) as f32 * (cw + 14.) - 14.;
        let tot = rows as f32 * (ch + 14.) + 20.;
        let id = hid("ck-timers", 0);
        let off = ui.scroll_begin(id, q, tot.max(q.h));
        let top = if big { q.y + (q.h - ch) / 2. - 10. } else { q.y + 14. };
        let (mut hold, mut stop) = (None, None);
        for (i, t) in l.iter().enumerate() {
            let b = r(q.cx() - wide / 2. + (i % cols) as f32 * (cw + 14.), top + (i / cols) as f32 * (ch + 14.) - off, cw, ch);
            if !big { ui.c.rr(b, 16., th.text.a(0.06)) }
            let rad = if big { 160. } else { 104. };
            let (cx, cy) = (b.cx(), b.y + rad + if big { 6. } else { 22. });
            let left = t.left(now);
            let k = (left as f32 / t.total.max(1) as f32).clamp(0., 1.);
            let wd = if big { 9. } else { 7. };
            ui.c.ring(cx, cy, rad, wd, th.text.a(0.10));
            let top = -std::f32::consts::FRAC_PI_2;
            let col = th.accent.a(if t.left.is_some() { 0.45 } else { 1. });
            let end = top - k * std::f32::consts::TAU;
            let n = (k * 120.) as usize + 2;
            let v: Vec<_> = (0..=n).map(|i| { let a = top + (end - top) * i as f32 / n as f32; (cx + rad * a.cos(), cy + rad * a.sin()) }).collect();
            if left > 0 { ui.c.line(&v, wd, col) }
            let s = span((left + 999) / 1000 * 1000, false);
            let f = F(if big { 66. } else { 40. } * if s.len() > 6 { 0.78 } else { 1. }, LIGHT);
            digits(ui, cx, cy, &s, f, th.text);
            ui.c.text(R::center(cx, cy - f.0 * 0.82, rad * 1.4, 20.), &fit(if t.name.is_empty() { "Timer" } else { &t.name }, F(13.5, MED), rad * 1.4, false), F(13.5, MED), th.text2, Al::C);
            let e = match t.left { Some(_) => "Paused".into(), None => hour(t.end.div_euclid(1000), zone(t.end.div_euclid(1000)), ui.cx.cfg.clock_24h, false) };
            ui.c.sym_w(if t.left.is_some() { "pause" } else { "bell" }, cx - measure(&e, F(12.5, REG)) / 2. - 6., cy + f.0 * 0.78, 12., th.text2, 2.);
            ui.c.text(R::center(cx + 7., cy + f.0 * 0.78, 160., 18.), &e, F(12.5, REG), th.text2, Al::C);
            let y = b.bottom() - if big { 42. } else { 46. };
            let bw = if big { 144. } else { 118. };
            if round(ui, hid("ck-stop", i), r(cx - bw - 10., y, bw, 27.), "Cancel", None, true) { stop = Some(t.id) }
            if round(ui, hid("ck-hold", i), r(cx + 10., y, bw, 27.), if t.left.is_some() { "Resume" } else { "Pause" }, Some(if t.left.is_some() { GREEN } else { 0xff9f0a }), true) { hold = Some(t.id) }
        }
        ui.scroll_end(id, q, tot.max(q.h));
        if hold.is_some() || stop.is_some() {
            let c = &mut ui.cx.cfg.clocks.timers;
            c.retain(|t| Some(t.id) != stop);
            if let Some(t) = c.iter_mut().find(|t| Some(t.id) == hold) { t.hold(now) }
            ui.cx.send(Cmd::ConfigChanged)
        }
        if self.stand.is_none() && l.iter().any(|t| t.left.is_none()) { tick(ui, 0.1) }
    }
    fn set(&mut self, ui: &mut Ui, q: R, back: bool) {
        let th = ui.cx.th.clone();
        if self.sound.is_empty() { self.sound = ui.cx.cfg.clocks.sound.clone() }
        let f = F(82., LIGHT);
        let y = q.y + q.h * 0.43;
        let b = R::center(q.cx(), y, 420., 102.);
        ui.c.rr(b, 9., Col::BLACK.a(0.22));
        let s = format!("{:02}:{:02}:{:02}", self.set[0], self.set[1], self.set[2]);
        let (d, p) = (measure("0", f), measure(":", f).max(f.0 * 0.26));
        let mid = |i: usize| q.cx() + (i as f32 - 1.) * (2. * d + p);
        for (i, n) in ["hr", "min", "sec"].iter().enumerate() {
            let k = R::center(mid(i), y, 2. * d + 8., 88.);
            let resp = ui.click(hid("ck-set", i), k);
            if resp.down {
                (self.pick, self.typed) = (i, false);
                ui.m.focus = 0
            }
            if self.pick == i && ui.i.focused && ui.m.focus == 0 { ui.c.rr(k, 9., th.accent.a(0.20)) } else if resp.hover { ui.c.rr(k, 9., th.hover) }
            ui.c.text(R::center(mid(i), b.y - 18., 80., 18.), n, F(12.5, REG), th.text2, Al::C);
            let most = if i == 0 { 23 } else { 59 };
            if resp.hover && ui.i.wheel != 0. { self.set[i] = (self.set[i] as i32 + ui.i.wheel.signum() as i32).rem_euclid(most + 1) as u32 }
        }
        digits(ui, q.cx(), y, &s, f, th.text.a(0.9));
        let mut go = false;
        if ui.i.focused && ui.m.focus == 0 {
            let most = if self.pick == 0 { 23 } else { 59 };
            for c in ui.i.text.chars().filter_map(|c| c.to_digit(10)) {
                let v = if self.typed { self.set[self.pick] % 10 * 10 + c } else { c };
                self.set[self.pick] = v.min(most);
                self.typed = true
            }
            for k in ui.i.keys.clone() {
                match k {
                    Key::Left => (self.pick, self.typed) = (self.pick.saturating_sub(1), false),
                    Key::Right | Key::Tab => (self.pick, self.typed) = ((self.pick + 1).min(2), false),
                    Key::Up => self.set[self.pick] = (self.set[self.pick] + 1) % (most + 1),
                    Key::Down => self.set[self.pick] = (self.set[self.pick] + most) % (most + 1),
                    Key::Back | Key::Del => self.set[self.pick] = 0,
                    Key::Enter => go = true,
                    _ => {}
                }
            }
        }
        let x = q.cx() - 95.;
        ui.field(hid("ck-name", 0), r(x, b.bottom() + 14., 190., 26.), &mut self.name, "Timer", F(12.5, REG), false);
        let k = r(x, b.bottom() + 46., 190., 24.);
        bell(ui, k, &self.sound);
        let y = q.bottom() - 74.;
        let secs = self.set[0] * 3600 + self.set[1] * 60 + self.set[2];
        if round(ui, hid("ck-no", 0), r(q.cx() - 154., y, 144., 27.), "Cancel", None, back) { self.more = false }
        if (round(ui, hid("ck-yes", 0), r(q.cx() + 10., y, 144., 27.), "Start", Some(GREEN), secs > 0) || go) && secs > 0 {
            let now = self.now();
            ui.cx.cfg.clocks.count(secs, &self.name, &self.sound, now);
            ui.cx.send(Cmd::ConfigChanged);
            self.name.clear();
            self.more = false
        }
    }

    // ---------------------------------------------------------------- what comes over the window

    fn sheet(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        ui.c.rect(q, Col::BLACK.a(0.52));
        let Some(s) = self.sheet.take() else { return };
        let esc = ui.key(Key::Esc);
        let bg = rgb(0x1e1e1f);
        let panel = |ui: &mut Ui, p: R| {
            let k = 14.;
            ui.c.shadow(p, k, 30., 10., Col::BLACK.a(0.45));
            ui.c.rr(p, k, bg);
            ui.c.stroke(p, k, 0.7, th.text.a(0.14))
        };
        let shut = |ui: &mut Ui, p: R| {
            let c = r(p.x + 10., p.y + 10., 34., 34.);
            if th.liquid { window::capsule(ui, c) } else { ui.c.rr(c, 17., th.ctl) }
            let x = ui.click(hid("ck-x", 0), c);
            if x.hover { ui.c.rr(c, 17., th.hover) }
            ui.c.sym_w("x", c.cx(), c.cy(), 16., th.text, 2.2);
            x.clicked
        };
        match s {
            Sheet::City => {
                let p = R::center(q.cx(), q.cy() - 2., 558., q.h - 124.);
                panel(ui, p);
                let l = r(p.x, p.y + 104., p.w, p.h - 106.);
                let f = clocks::plain(self.find.trim());
                let v: Vec<&'static City> = clocks::cities().iter().filter(|c| f.is_empty() || clocks::plain(c.name).split(' ').any(|w| w.starts_with(&f)) || clocks::plain(&format!("{} {}", c.name, c.land)).starts_with(&f) || clocks::plain(c.land).starts_with(&f)).collect();
                let id = hid("ck-cities", 0);
                let tot = v.len() as f32 * 23. + 8.;
                let off = ui.scroll_begin(id, l, tot);
                let mut take = None;
                for (i, c) in v.iter().enumerate() {
                    let b = r(p.x + 18., l.y + i as f32 * 23. - off, p.w - 40., 23.);
                    if b.bottom() < l.y || b.y > l.bottom() { continue }
                    let o = ui.click(hid(c.name, 1600 + i), b);
                    if o.hover { ui.c.rr(r(b.x - 6., b.y, b.w + 12., b.h), 6., th.accent.a(0.85)) }
                    let ink = if o.hover { Col::WHITE } else { th.text };
                    ui.c.text(b, &format!("{}, {}", c.name, c.land), F(12.8, REG), ink, Al::L);
                    if !o.hover { ui.c.rect(r(b.x, b.bottom() - 0.4, b.w, 0.6), th.sep) }
                    if ui.cx.cfg.clocks.cities.contains(&c.key()) { ui.c.sym_w("check", b.right() - 10., b.cy(), 13., if o.hover { Col::WHITE } else { th.accent }, 2.6) }
                    if o.clicked { take = Some(c.key()) }
                }
                if v.is_empty() { ui.c.text(R::center(l.cx(), l.y + 60., l.w, 20.), "No city with that name", F(13.5, REG), th.text2, Al::C); }
                ui.scroll_end(id, l, tot);
                ui.c.text(r(p.x, p.y + 17., p.w, 20.), "Choose a City", F(13.5, BOLD), th.text, Al::C);
                let fid = hid("ck-find", 0);
                if self.find.is_empty() && ui.m.focus != fid { ui.m.focus = fid }
                let was = self.find.clone();
                let k = r(p.x + 12., p.y + 58., p.w - 24., 34.);
                ui.c.rr(k, 17., th.text.a(0.13));
                ui.c.stroke(k, 17., 0.7, th.text.a(0.16));
                ui.c.sym_w("search", k.x + 18., k.cy(), 14., th.text2, 2.2);
                ui.field(fid, r(k.x + 27., k.y, k.w - 40., k.h), &mut self.find, "Search", F(13.5, REG), true);
                if was != self.find { ui.m.scroll.remove(&id); }
                if ui.key(Key::Enter) && !f.is_empty() { take = take.or(v.first().map(|c| c.key())) }
                if let Some(k) = take {
                    let c = &mut ui.cx.cfg.clocks.cities;
                    if !c.contains(&k) { c.push(k) }
                    ui.cx.send(Cmd::ConfigChanged);
                    return;
                }
                if shut(ui, p) || esc { return }
                self.sheet = Some(Sheet::City)
            }
            Sheet::Alarm(mut a) => {
                let old = a.id != 0;
                let p = R::center(q.cx(), q.cy(), 400., 430.);
                panel(ui, p);
                ui.c.text(r(p.x, p.y + 17., p.w, 20.), if old { "Edit Alarm" } else { "New Alarm" }, F(13.5, BOLD), th.text, Al::C);
                let h24 = ui.cx.cfg.clock_24h;
                let f = F(64., LIGHT);
                let y = p.y + 104.;
                let hh = if h24 { a.h } else { (a.h + 11) % 12 + 1 };
                let mx = if h24 { p.cx() } else { p.cx() - 34. };
                let (d, c) = (measure("0", f), measure(":", f).max(f.0 * 0.26));
                for i in 0..2 {
                    let k = R::center(mx + (i as f32 - 0.5) * (2. * d + c), y, 2. * d + 6., 76.);
                    let o = ui.click(hid("ck-at", i), k);
                    if o.down { (self.pick, self.typed) = (i, false); ui.m.focus = 0 }
                    if self.pick.min(1) == i && ui.m.focus == 0 { ui.c.rr(k, 9., th.accent.a(0.20)) } else if o.hover { ui.c.rr(k, 9., th.hover) }
                    if o.hover && ui.i.wheel != 0. {
                        let n = ui.i.wheel.signum() as i32;
                        if i == 0 { a.h = (a.h as i32 + n).rem_euclid(24) as u32 } else { a.m = (a.m as i32 + n).rem_euclid(60) as u32 }
                    }
                }
                digits(ui, mx, y, &format!("{hh:02}:{:02}", a.m), f, th.text);
                if !h24 {
                    let s = r(mx + 2. * d + c / 2. + 16., y - 26., 52., 52.);
                    for (i, n) in ["AM", "PM"].iter().enumerate() {
                        let k = r(s.x, s.y + i as f32 * 27., 52., 25.);
                        let on = (a.h >= 12) == (i == 1);
                        if ui.click(hid("ck-half", i), k).clicked && !on { a.h = (a.h + 12) % 24 }
                        ui.c.rr(k, 7., if on { th.accent } else { th.text.a(0.07) });
                        ui.c.text(k, n, F(12.5, SEMI), if on { Col::WHITE } else { th.text2 }, Al::C);
                    }
                }
                if ui.m.focus == 0 {
                    let k = self.pick.min(1);
                    for c in ui.i.text.chars().filter_map(|c| c.to_digit(10)) {
                        let was = if k == 0 { hh } else { a.m };
                        let v = if self.typed { was % 10 * 10 + c } else { c };
                        if k == 1 { a.m = v.min(59) } else if h24 { a.h = v.min(23) } else { let v = if v > 12 { c } else { v }; a.h = v % 12 + if a.h >= 12 { 12 } else { 0 } }
                        self.typed = true
                    }
                    let n = ui.key(Key::Up) as i32 - ui.key(Key::Down) as i32;
                    if n != 0 { if k == 0 { a.h = (a.h as i32 + n).rem_euclid(24) as u32 } else { a.m = (a.m as i32 + n).rem_euclid(60) as u32 } }
                    if ui.key(Key::Left) || ui.key(Key::Right) || ui.key(Key::Tab) { (self.pick, self.typed) = (1 - k, false) }
                }
                let (x, w) = (p.x + 24., p.w - 48.);
                let mut y = p.y + 164.;
                ui.c.text(r(x, y, 100., 30.), "Repeat", F(13., REG), th.text, Al::L);
                for (i, n) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
                    let k = r(p.right() - 24. - (7 - i) as f32 * 32. + 4., y + 1., 28., 28.);
                    let on = a.days >> i & 1 == 1;
                    if ui.click(hid("ck-day", i), k).clicked { a.days ^= 1 << i }
                    ui.c.rr(k, 14., if on { th.accent } else { th.text.a(0.08) });
                    ui.c.text(k, n, F(12.5, SEMI), if on { Col::WHITE } else { th.text2 }, Al::C);
                }
                y += 46.;
                ui.c.text(r(x, y, 100., 28.), "Label", F(13., REG), th.text, Al::L);
                ui.field(hid("ck-label", 0), r(p.right() - 24. - 220., y, 220., 28.), &mut a.name, "Alarm", F(13., REG), false);
                y += 44.;
                ui.c.text(r(x, y, 100., 26.), "Sound", F(13., REG), th.text, Al::L);
                bell(ui, r(p.right() - 24. - 220., y, 220., 26.), &a.sound);
                y += 44.;
                ui.c.text(r(x, y, 200., 24.), "Snooze", F(13., REG), th.text, Al::L);
                if ui.toggle(hid("ck-snz", 0), x + w, y + 12., a.snooze) { a.snooze = !a.snooze }
                let y = p.bottom() - 50.;
                if old && round(ui, hid("ck-del", 0), r(x, y, 100., 28.), "Delete", None, true) {
                    ui.cx.cfg.clocks.alarms.retain(|x| x.id != a.id);
                    ui.cx.send(Cmd::ConfigChanged);
                    return;
                }
                if round(ui, hid("ck-save", 0), r(p.right() - 24. - 120., y, 120., 28.), "Save", Some(GREEN), true) || ui.key(Key::Enter) {
                    a.on = true;
                    let now = self.now();
                    ui.cx.cfg.clocks.set(a, now, zone);
                    ui.cx.send(Cmd::ConfigChanged);
                    return;
                }
                if shut(ui, p) || esc { return }
                self.sheet = Some(Sheet::Alarm(a))
            }
        }
    }
}
/// The next picture in this many seconds, without counting as movement.
fn tick(ui: &mut Ui, s: f32) {
    ui.m.pace = if ui.m.blink { ui.m.pace.min(s) } else { s };
    ui.m.blink = true
}
fn day_long(c: &City, now: i64) -> bool {
    (0..24).all(|h| clocks::height(clocks::sun(now + h * 3600), c.lat, c.lon) > -0.0146)
}
fn days(d: u8) -> String {
    match d {
        0 => "Never".into(),
        0x7f => "Every day".into(),
        0b0111110 => "Weekdays".into(),
        0b1000001 => "Weekends".into(),
        _ => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().enumerate().filter(|x| d >> x.0 & 1 == 1).map(|x| *x.1).collect::<Vec<_>>().join(" "),
    }
}
/// The wide switch on an alarm, in the accent color.
fn switch(ui: &mut Ui, id: u64, q: R, on: bool) -> bool {
    let p = ui.click(id, q.inset(-4.));
    let t = ui.anim(id, on as u8 as f32, 16.);
    ui.c.rr(q, q.h / 2., Col::WHITE.a(0.16).mix(ui.cx.th.accent, t));
    let w = 31. + if p.held { 3. } else { 0. };
    let k = r(q.x + 2. + t * (q.w - 4. - w), q.y + 2., w, q.h - 4.);
    ui.c.shadow(k, k.h / 2., 4., 1., Col::BLACK.a(0.22));
    ui.c.rr(k, k.h / 2., Col::WHITE);
    p.clicked
}
/// The button that offers the sounds.
fn bell(ui: &mut Ui, q: R, now: &str) {
    let th = ui.cx.th.clone();
    let p = ui.click(hid("ck-bell", 0), q);
    ui.c.rr(q, th.ctl_r.min(6.), th.text.a(if p.hover { 0.14 } else { 0.09 }));
    let n = |k: &str| crate::sound::RINGS.iter().position(|r| r.0 == k).unwrap_or(0);
    let name = |i: usize| if i == 0 { format!("{} (Default)", crate::sound::RINGS[0].1) } else { crate::sound::RINGS[i].1.to_string() };
    ui.c.text(r(q.x + 10., q.y, q.w - 30., q.h), &name(n(now)), F(12.5, REG), th.text, Al::L);
    ui.c.sym_w("chevrons-up-down", q.right() - 13., q.cy(), 11., th.text2, 2.4);
    if p.clicked {
        let v = crate::sound::RINGS.iter().enumerate().map(|(i, r)| Item::new(&name(i), Cmd::App("clock-ring".into(), r.0.into())).on(r.0 == now)).collect();
        let (x, y) = ui.to_screen(q.x, q.y - 4.);
        ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), v, (x, y, false))))
    }
}
/// A clock with hands: white by day, black by night.
fn dial(ui: &mut Ui, x: f32, y: f32, k: f32, t: f64, day: bool) {
    let (bg, ink) = if day { (Col::WHITE, rgb(0x0a0a0b)) } else { (rgb(0x000000), Col::WHITE) };
    ui.c.circle(x, y, k, bg);
    let to = |a: f64, l: f32| { let a = a * std::f64::consts::TAU; (x + l * a.sin() as f32, y - l * a.cos() as f32) };
    for h in 1..=12 {
        let p = to(h as f64 / 12., k * 0.79);
        ui.c.text(R::center(p.0, p.1, 24., 16.), &h.to_string(), F(k * 0.225, SEMI), ink, Al::C);
    }
    let s = t.rem_euclid(43200.);
    let c = (x, y);
    ui.c.line(&[c, to(s / 43200., k * 0.50)], 2.4, ink);
    ui.c.line(&[c, to(s.rem_euclid(3600.) / 3600., k * 0.88)], 2.4, ink);
    ui.c.circle(x, y, 2.9, ink);
    let e = s.floor().rem_euclid(60.) / 60.;
    ui.c.line(&[to(e + 0.5, k * 0.10), to(e, k * 0.90)], 0.9, if day { rgb(0x6d6d70) } else { rgb(0xa0a0a4) });
    ui.c.circle(x, y, 1.2, bg)
}
fn hint(ui: &mut Ui, q: R, s: &str) {
    let f = F(12., MED);
    let w = measure(s, f) + 20.;
    let q = r(q.right() - w, q.y, w, q.h);
    ui.c.rr(q, 12., Col::BLACK.a(0.78));
    ui.c.text(q, s, f, Col::WHITE, Al::C);
}

// ---------------------------------------------------------------- the stopwatch in front of a game

/// A small stopwatch that stays in front of every window, full-screen ones too. It is a window like any other:
/// nothing is put into the game, so there is nothing for its cheat protection to find.
#[derive(Default)]
pub struct Float {
    grab: Option<(f32, f32)>,
    /// Which of the two shortcuts another program has already
    pub taken: (bool, bool),
}
impl Float {
    const SIZE: (f32, f32) = (252., 74.);
    pub fn new(taken: (bool, bool)) -> Float {
        Float { grab: None, taken }
    }
    pub fn bounds(cx: &Cx) -> R {
        let (w, h) = Float::SIZE;
        let (x, y) = cx.cfg.clocks.at.unwrap_or((cx.screen.0 - w - 24., 54.));
        r(x.clamp(0., (cx.screen.0 - w).max(0.)), y.clamp(0., (cx.screen.1 - h).max(0.)), w, h).inset(-16.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let q = Float::bounds(ui.cx).inset(16.);
        let now = millis();
        let accent = ui.cx.th.accent;
        let mut w = ui.cx.cfg.clocks.watch.clone();
        let t = w.now(now);
        let run = w.since.is_some();
        let over = ui.i.inside && q.has(ui.i.mouse) || self.grab.is_some();
        let k = ui.anim(hid("fl-over", 0), over as u8 as f32, 14.);
        ui.c.shadow(q, 18., 12., 3., Col::BLACK.a(0.30));
        ui.c.rr(q, 18., rgb(0x1e1e1e).a(0.58 + 0.36 * k));
        ui.c.stroke(q, 18., 0.8, Col::WHITE.a(0.16));
        let s = span(t, true);
        digits(ui, q.cx(), q.y + 26., &s, F(if s.len() > 8 { 32. } else { 38. }, LIGHT), Col::WHITE);
        let n = w.laps.len();
        let last = w.laps.last().copied().unwrap_or(0);
        if k < 0.98 {
            let a = 1. - k;
            let y = q.y + 55.;
            if n > 0 {
                let was = last - if n > 1 { w.laps[n - 2] } else { 0 };
                ui.c.text(r(q.x + 18., y - 9., 110., 18.), &format!("Lap {}  {}", n + 1, span(t - last, true)), F(11.5, MED), Col::WHITE.a(0.8 * a), Al::L);
                ui.c.text(r(q.right() - 128., y - 9., 110., 18.), &format!("Lap {n}  {}", span(was, true)), F(11.5, REG), Col::WHITE.a(0.5 * a), Al::Rt);
            } else {
                // how to use it without leaving the game
                let l = match self.taken { (false, false) => "Ctrl+Alt+S starts, Ctrl+Alt+L is a lap", (true, false) => "Ctrl+Alt+L is a lap", (false, true) => "Ctrl+Alt+S starts and stops", _ => "Use the buttons here" };
                ui.c.text(r(q.x, y - 9., q.w, 18.), l, F(11., REG), Col::WHITE.a(0.55 * a), Al::C);
            }
        }
        let old = w.clone();
        let mut used = false;
        if k > 0.02 {
            let y = q.bottom() - 28.;
            for (i, (l, c, on)) in [(if run || t == 0 { "Lap" } else { "Reset" }, None, t > 0), (if run { "Stop" } else { "Start" }, Some(if run { RED } else { GREEN }), true)].into_iter().enumerate() {
                let b = r(q.x + 16. + i as f32 * 98., y, 92., 21.);
                let p = if on { ui.click(hid("fl-b", i), b) } else { Resp::default() };
                used |= p.held || p.down;
                ui.c.rr(b, 10.5, c.map_or(Col::WHITE.a(if p.hover { 0.26 } else { 0.14 }), |c| rgb(c).mix(Col::WHITE, if p.hover { 0.10 } else { 0. })).a(k));
                ui.c.text(b, l, F(12., MED), Col::WHITE.a(if on { 1. } else { 0.35 } * k), Al::C);
                if p.clicked {
                    if i == 1 { w.press(now) } else if run { w.laps.push(t) } else { w = Watch::default() }
                }
            }
            let b = r(q.right() - 36., y - 1., 23., 23.);
            let p = ui.click(hid("fl-x", 0), b);
            used |= p.held || p.down;
            ui.c.circle(b.cx(), b.cy(), 11., Col::WHITE.a(if p.hover { 0.28 } else { 0.14 } * k));
            ui.c.sym_w("x", b.cx(), b.cy(), 11., Col::WHITE.a(k), 2.6);
            if p.clicked { ui.cx.send(Cmd::App("clock-float".into(), String::new())) }
        }
        if run { ui.c.circle(q.x + 14., q.y + 14., 3.2, accent) }
        // it goes where it is pulled
        let m = ui.i.mouse;
        if ui.i.pressed && over && !used { self.grab = Some((m.0 - q.x, m.1 - q.y)) }
        if !ui.i.down { self.grab = None }
        if let Some(g) = self.grab { ui.cx.cfg.clocks.at = Some((m.0 - g.0, m.1 - g.1)) }
        if w != old {
            ui.cx.cfg.clocks.watch = w;
            ui.cx.send(Cmd::ConfigChanged)
        }
        // the hundredths are a blur anyway: twenty pictures a second leave the game its time
        if run { tick(ui, 0.05) }
    }
}
