//! The networks around here, under their sign in the bar of the glass looks.
use super::join;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

/// Off where the system can't join networks for us
pub const SHOWS: bool = cfg!(windows) || cfg!(not(target_os = "macos"));
const W: f32 = 308.;
const ROW: f32 = 32.;
const PAD: f32 = 46.;
#[derive(Default)]
pub struct Airs {
    /// The right end of the sign it hangs from
    pub at: f32,
    others: bool,
    looked: bool,
}
fn go(what: String) -> Cmd {
    Cmd::App("wifi".into(), what)
}
impl Airs {
    pub fn new(at: f32) -> Airs {
        Airs { at, ..Default::default() }
    }
    /// With all networks shown
    pub fn open(mut self) -> Airs {
        self.others = true;
        self
    }
    fn place(&self, cx: &Cx) -> R {
        let (sw, sh) = cx.screen;
        let y = cx.th.bar_h + 2.;
        // its right side is under the right side of the sign
        r((self.at - W).min(sw - W - 6.).max(6.), y, W, (sh - y - 34.).max(200.))
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let q = self.place(cx);
        r(q.x - PAD, cx.th.bar_h, q.w + 2. * PAD, q.h + 36.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = self.place(ui.cx);
        let Some(w) = ui.cx.sys.wifi.clone() else { return ui.cx.send(Cmd::Dismiss) };
        if ui.key(Key::Esc) { ui.cx.send(Cmd::Dismiss) }
        if !std::mem::replace(&mut self.looked, true) && w.on { ui.cx.send(go("scan".into())) }
        let known: Vec<Net> = w.nets.iter().filter(|n| n.known || n.connected).take(6).cloned().collect();
        let mut near: Vec<Net> = w.nets.iter().filter(|n| !n.known && !n.connected).cloned().collect();
        near.sort_by_key(|n| n.ssid.to_lowercase());
        // how tall it gets, so that the glass is there before what is on it
        let spot = w.hotspot.clone();
        let mut h = 42.5 + if spot.is_some() { 65. } else { 0. };
        let list = near.len() as f32 * ROW + 23.5;
        if w.on { h += 33. + known.len().max(1) as f32 * ROW + 32. }
        let foot = 34.5;
        let open = ui.anim(hid("airopen", 0), if w.on && self.others { list.min((q.h - h - foot).max(ROW * 2.)) } else { 0. }, 20.);
        let p = r(q.x, q.y, W, h + open + foot);
        ui.panel(p, if th.liquid { 19. } else { 9. }, th.glass_menu);
        let (x, right) = (p.x + 14., p.right() - 14.);
        let sep = |ui: &mut Ui, y: f32| ui.c.rect(r(x, y - 0.4, right - x, 0.8), th.text.a(0.15));
        let head = |ui: &mut Ui, y: f32, t: &str| { ui.c.text(r(x, y - 11., 220., 22.), t, F(13., SEMI), th.text.a(0.5), Al::L); };
        ui.c.text(r(x, p.y + 10., 150., 22.), "Wi-Fi", F(13.5, BOLD), th.text, Al::L);
        // a wide switch
        let s = r(right - 54., p.y + 9., 54., 24.);
        let o = ui.click(hid("airon", 0), s);
        let k = ui.anim(hid("airon", 1), w.on as u8 as f32, 16.);
        ui.c.rr(s, 12., th.text.a(0.16).mix(th.accent, k));
        ui.c.shadow(r(s.x + 2. + 17.5 * k, s.y + 2., 32.5, 20.), 10., 4., 1., Col::BLACK.a(0.16));
        ui.c.rr(r(s.x + 2. + 17.5 * k, s.y + 2., 32.5, 20.), 10., Col::WHITE);
        if o.clicked { ui.cx.send(Cmd::Wifi(!w.on)) }
        let mut y = p.y + 42.5;
        sep(ui, y);
        if let Some((on, name, n)) = &spot {
            head(ui, y + 17., "Personal Hotspot");
            let s = if !on { "Off".into() } else if *n == 1 { "1 device".into() } else if *n > 1 { format!("{n} devices") } else { "On".to_string() };
            if row(ui, hid("airspot", 0), r(p.x, y + 28., W, ROW), "t-hotspot", name, *on, rgb(0x34c759), 0, &s) { ui.cx.send(go(if *on { "hotspot:off" } else { "hotspot:on" }.into())) }
            y += 65.;
            sep(ui, y)
        }
        if w.on {
            head(ui, y + 16.5, if known.len() == 1 { "Known Network" } else { "Known Networks" });
            y += 28.;
            if known.is_empty() { ui.c.text(r(x, y, right - x, ROW), "None in reach", F(13., REG), th.text2, Al::L); }
            for (i, n) in known.iter().enumerate() {
                if row(ui, hid("airnet", i), r(p.x, y + i as f32 * ROW, W, ROW), "wifi", &n.ssid, n.connected, th.accent, n.bars, if n.secure { "lock" } else { "" }) {
                    if n.connected { ui.cx.send(go("leave".into())) } else { join::begin_with(ui, n) }
                }
            }
            y += known.len().max(1) as f32 * ROW + 5.;
            sep(ui, y);
            let b = r(p.x + 7., y + 5.5, W - 14., 22.);
            let o = ui.click(hid("airmore", 0), b);
            if o.hover { ui.c.rr(b, 10.5, th.text.a(if o.held { 0.17 } else { 0.11 })) }
            head(ui, b.cy(), "Other Networks");
            ui.c.sym_w(if self.others { "chevron-down" } else { "chevron-right" }, right - 6., b.cy(), 14., th.text.a(0.6), 2.4);
            if o.clicked { self.others = !self.others }
            y += 32.;
            if open > 1. {
                let v = r(p.x, y - 4., W, open);
                let id = hid("airlist", 0);
                let off = ui.scroll_begin(id, v, list);
                let mut at = v.y - off;
                for (i, n) in near.iter().enumerate() {
                    let q = r(p.x, at, W, ROW);
                    at += ROW;
                    if q.bottom() < v.y || q.y > v.bottom() { continue }
                    if row(ui, hid("airother", i), q, "wifi", &n.ssid, false, th.accent, n.bars, if n.secure { "lock" } else { "" }) {
                        ui.cx.send(Cmd::Dismiss);
                        match join::ask(n) {
                            Some(j) => ui.cx.send(Cmd::App("join".into(), format!("word:{}", serde_json::to_string(&j).unwrap_or_default()))),
                            None => join::begin_with(ui, n),
                        }
                    }
                }
                let b = r(p.x + 7., at, W - 14., 22.);
                let o = ui.click(hid("airname", 0), b);
                if o.hover { ui.c.rr(b, 10.5, th.text.a(0.11)) }
                ui.c.text(r(x, b.y, 220., b.h), "Other…", F(13., REG), th.text, Al::L);
                if o.clicked {
                    ui.cx.send(Cmd::Dismiss);
                    ui.cx.send(Cmd::App("join".into(), String::new()))
                }
                ui.scroll_end(id, v, list);
                y += open
            }
        }
        if w.on { sep(ui, y) }
        let b = r(p.x + 7., y + 6., W - 14., 22.);
        let o = ui.click(hid("airset", 0), b);
        if o.hover { ui.c.rr(b, 10.5, th.text.a(0.11)) }
        ui.c.text(r(x, b.y, 220., b.h), "Wi-Fi Settings…", F(13., REG), th.text, Al::L);
        if o.clicked {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(Cmd::Settings("Wi-Fi".into()))
        }
    }
}
/// A round sign, a name, and what is to say about it at the end: a lock, or a word.
#[allow(clippy::too_many_arguments)]
fn row(ui: &mut Ui, id: u64, q: R, sym: &str, name: &str, on: bool, col: Col, bars: u8, end: &str) -> bool {
    let th = ui.cx.th.clone();
    let b = r(q.x + 7., q.y + 1., q.w - 14., q.h - 2.);
    let o = ui.click(id, b);
    if o.hover { ui.c.rr(b, 15., th.text.a(if o.held { 0.17 } else { 0.11 })) }
    let (cx, cy) = (q.x + 27., q.cy());
    ui.c.circle(cx, cy, 13., if on { col } else { th.text.a(0.10) });
    let ink = if on { Col::WHITE } else if sym == "wifi" { th.text } else { th.text.a(0.55) };
    if sym == "wifi" { super::menubar::wifi(ui.c, cx, cy + 5., 0.88, bars, ink) } else { ui.c.sym_w(sym, cx, cy, 17., ink, 1.9) }
    let end_w = if end == "lock" {
        ui.c.sym_w("t-lock", q.right() - 21., cy, 14.5, th.text.a(0.55), 2.);
        22.
    } else if !end.is_empty() {
        ui.c.text(r(q.right() - 114., q.y, 100., q.h), end, F(12., REG), th.text.a(0.5), Al::Rt)
    } else { 0. };
    let w = q.right() - 24. - end_w - (q.x + 48.);
    ui.c.text(r(q.x + 48., q.y, w, q.h), &fit(name, F(13.4, REG), w, false), F(13.4, REG), th.text, Al::L);
    o.clicked
}
