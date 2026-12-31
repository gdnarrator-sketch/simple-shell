//! Settings > Wi-Fi, for the looks made of Liquid Glass.
use super::*;
use crate::wifi::{good, Join};

fn go(what: String) -> Cmd { Cmd::App("wifi".into(), what) }
const KINDS: [&str; 4] = ["WPA2 Personal", "WPA3 Personal", "WPA Personal", "Open"];
/// Three small dots in a ring.
fn dots(ui: &mut Ui, id: u64, x: f32, y: f32) -> bool {
    let th = form(ui);
    let o = ui.click(id, R::center(x, y, 26., 26.));
    let c = th.text.a(if o.hover { 0.8 } else { 0.55 });
    ui.c.ring(x, y, 7.6, 1.1, c);
    for i in -1..=1 { ui.c.circle(x + i as f32 * 3.3, y, 1.05, c) }
    o.clicked
}
fn menu(ui: &mut Ui, x: f32, y: f32, l: Vec<Item>) {
    let (x, y) = ui.to_screen(x, y);
    ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))))
}
/// How strong it is, and whether it is locked, with their right end at `x`.
fn signs(ui: &mut Ui, x: f32, y: f32, bars: u8, lock: bool) {
    let th = form(ui);
    crate::views::menubar::wifi(ui.c, x - 7., y + 4.6, 0.72, bars, th.text);
    if lock { ui.c.sym_w("t-lock", x - 30., y, 15., th.text, 2.) }
}
/// The panel a sheet is on; everything else is dimmed.
pub(super) fn leaf(ui: &mut Ui, q: R, w: f32, h: f32) -> R {
    let th = form(ui);
    ui.c.rect(q, Col::BLACK.a(if th.dark { 0.45 } else { 0.24 }));
    let p = R::center(q.cx(), q.cy() - 6., w.min(q.w - 40.), h.min(q.h - 50.));
    let k = th.win_r.max(12.);
    ui.c.shadow(p, k, 30., 10., Col::BLACK.a(0.40));
    ui.c.rr(p, k, th.pane);
    ui.c.stroke(p, k, 0.7, th.text.a(0.12));
    p
}
impl Settings {
    pub(super) fn wifi(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = form(ui);
        let w = ui.cx.sys.wifi.clone();
        // while this page is open, Windows looks around again every now and then
        let now = crate::clock::millis();
        if w.as_ref().is_some_and(|w| w.on) && now - self.looked > 20_000 {
            self.looked = now;
            ui.cx.send(go("scan".into()))
        }
        let here = w.as_ref().and_then(|w| w.nets.iter().find(|n| n.connected).cloned()).or(w.as_ref().filter(|w| !w.ssid.is_empty()).map(|w| Net { ssid: w.ssid.clone(), bars: w.bars, connected: true, known: true, ..Default::default() }));
        let g = f.group(ui, if here.is_some() { &[66., 54.] } else { &[66.] });
        let q = g[0];
        let t = R::center(q.x + 14., q.y + 25., 26., 26.);
        side_tile(ui, t, rgb(0x0a7aff));
        ui.c.sym_w("t-wifi", t.cx(), t.cy(), 20., Col::WHITE, 2.);
        ui.c.text(r(q.x + 38., q.y + 8.5, 200., 20.), "Wi-Fi", F(13., REG), th.text, Al::L);
        let more = if w.is_none() { "No Wi-Fi hardware was found in this PC." } else { "Set up Wi-Fi to wirelessly connect your PC to the internet. Turn on Wi-Fi, then choose a network to join." };
        ui.c.para(r(q.x + 38., q.y + 27.5, q.w - 96., 14.2), more, F(11.4, REG), th.text2, 14.2, 2, Al::L);
        if let Some(w) = &w {
            if ui.toggle(hid("Wi-Fi", 1), q.right(), q.y + 19., w.on) {
                ui.cx.sys.wifi.as_mut().unwrap().on = !w.on;
                ui.cx.send(Cmd::Wifi(!w.on))
            }
        }
        if let Some(n) = &here {
            let q = g[1];
            ui.c.text(r(q.x, q.y + 9., q.w - 190., 20.), &fit(&crate::tongue::own(&n.ssid), F(13., REG), q.w - 190., false), F(13., REG), th.text, Al::L);
            ui.c.circle(q.x + 7., q.y + 37., 5., rgb(0x5fc95c));
            ui.c.text(r(q.x + 19., q.y + 27., 140., 20.), "Connected", F(13., REG), th.text2, Al::L);
            if ui.button(hid("wdet", 0), r(q.right() - 76., q.cy() - 12., 76., 24.), "Details…", false) { (self.more, self.card) = (true, 5) }
            signs(ui, q.right() - 91., q.cy(), n.bars, n.secure)
        }
        let Some(w) = w else { return };
        if !w.on { return }
        // ---- the two lists
        for (t, known) in [("Known Networks", true), ("Other Networks", false)] {
            let l: Vec<&Net> = w.nets.iter().filter(|n| (n.known || n.connected) == known).collect();
            if l.is_empty() && known { continue }
            let mut l = l;
            if !known { l.sort_by_key(|n| n.ssid.to_lowercase()) }
            f.head(ui, t);
            if !known && now - self.looked < 4500 {
                // it is looking
                let (x, y) = (f.x + f.w - 20., f.y - 18.);
                let n = (now / 90 % 8) as i32;
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    let k = 0.16 + 0.5 * ((i - n).rem_euclid(8) as f32 / 7.);
                    ui.c.line(&[(x + 3.8 * a.cos(), y + 3.8 * a.sin()), (x + 7. * a.cos(), y + 7. * a.sin())], 1.7, th.text.a(k))
                }
                ui.m.blink = true;
                ui.m.pace = ui.m.pace.min(0.09)
            }
            if l.is_empty() {
                let g = f.group(ui, &[40.])[0];
                ui.c.text(g, if now - self.looked < 4500 { "Looking for networks…" } else { "None in reach. Windows only shows them while location is on." }, F(12.5, REG), th.text2, Al::L);
            } else {
                let g = f.group(ui, &vec![37.; l.len()]);
                for (i, (q, n)) in g.iter().zip(&l).enumerate() {
                    let k = ui.click(hid(&n.ssid, 9), r(q.x - 6., q.y + 2., q.w - 26., q.h - 4.));
                    if k.hover { ui.c.rr(r(q.x - 6., q.y + 2., q.w + 12., q.h - 4.), 8., th.text.a(0.04)) }
                    if n.connected { ui.c.sym_w("check", q.x + 16., q.cy(), 13., th.text, 3.2) }
                    ui.c.text(r(q.x + 30.5, q.y, q.w - 130., q.h), &fit(&crate::tongue::own(&n.ssid), F(13., REG), q.w - 130., false), F(13., REG), th.text, Al::L);
                    signs(ui, q.right() - 30., q.cy(), n.bars, n.secure);
                    let join = |me: &mut Settings, ui: &mut Ui| {
                        if n.known { ui.cx.send(go(format!("join:{}", n.ssid))) }
                        else if n.kind.ends_with("Enterprise") || n.kind == "WEP" || n.kind == "Secured" { ui.cx.send(Cmd::Uri("ms-availablenetworks:".into())) }
                        else if !n.secure { ui.cx.send(go(format!("new:{}", serde_json::to_string(&Join { name: n.ssid.clone(), kind: if n.kind.is_empty() { "Open".into() } else { n.kind.clone() }, ..Default::default() }).unwrap_or_default()))) }
                        else { (me.more, me.card, me.join) = (true, 7, Join { name: n.ssid.clone(), kind: n.kind.clone(), ..Default::default() }) }
                    };
                    if k.clicked && !n.connected { join(self, ui) }
                    if dots(ui, hid("wdot", i + known as usize * 1000), q.right() - 10., q.cy()) {
                        let mut v = vec![];
                        if n.connected { v.push(Item::new("Disconnect", go("leave".into()))) } else if n.known { v.push(Item::new("Join", go(format!("join:{}", n.ssid)))) }
                        v.push(Item::new("Copy Name", Cmd::CopyText(n.ssid.clone())));
                        if n.known { v.push(Item::sep()); v.push(Item::new("Forget This Network…", forget(&n.ssid))) }
                        menu(ui, q.right() - 24., q.cy() + 10., v);
                        // a new one is joined by a click on it
                    }
                }
            }
        }
        let b = r(f.x + f.w - 68., f.y, 68., 24.);
        if ui.button(hid("wother", 0), b, "Other…", false) { (self.more, self.card, self.join) = (true, 7, Join { kind: KINDS[0].into(), hidden: true, ..Default::default() }) }
        f.y += 34.;
        let g = f.group(ui, &[67.])[0];
        ui.c.text(r(g.x, g.y + 8.5, 220., 20.), "Ask to join networks", F(13., REG), th.text, Al::L);
        ui.c.para(r(g.x, g.y + 28., g.w - 100., 14.2), if c.wifi_ask { "Known networks are joined automatically. When none is near, you are told about the others." } else { "Known networks are joined automatically. When none is near, you choose one yourself." }, F(11.4, REG), th.text2, 14.2, 2, Al::L);
        let on = c.wifi_ask;
        ui.picker(hid("wask", 0), g.right() - 3.5, g.y + 18.5, if on { "Notify" } else { "Off" }, || vec![Item::set("Off", |c| c.wifi_ask = false).on(!on), Item::set("Notify", |c| c.wifi_ask = true).on(on)]);
    }
    pub(super) fn wifi_end(&mut self, ui: &mut Ui, f: &mut Form) {
        let q = r(f.x, f.y + 4., f.w, 24.);
        f.y += 38.;
        let h = r(q.right() - 24., q.y, 24., 24.);
        if ui.button(hid("wadv", 0), r(h.x - 104., q.y, 94., 24.), "Advanced…", false) { (self.more, self.card) = (true, 4) }
        if help(ui, h) { ui.cx.send(Cmd::Docs("wifi.md".into())) }
    }
    /// The network in use.
    pub(super) fn wifi_card(&mut self, ui: &mut Ui, q: R) {
        let th = form(ui);
        let w = ui.cx.sys.wifi.clone().unwrap_or_default();
        let n = w.nets.iter().find(|n| n.connected).cloned().unwrap_or(Net { ssid: w.ssid.clone(), bars: w.bars, ..Default::default() });
        let p = leaf(ui, q, 430., 300.);
        let mut f = Form { x: p.x + 20., w: p.w - 40., y: p.y + 18., top: p.y };
        ui.c.text(r(f.x + 10., f.y, f.w, 24.), &fit(&crate::tongue::own(&n.ssid), F(15., BOLD), f.w - 20., false), F(15., BOLD), th.text, Al::L);
        f.y += 34.;
        let g = f.group(ui, &[38., 38., 38., 38.]);
        for (q, (a, b)) in g.iter().zip([("Status", if w.ssid.is_empty() { "Not Connected".to_string() } else { "Connected".into() }), ("Security", if n.kind.is_empty() { "Not known".into() } else { n.kind.clone() }), ("Signal", ["None", "Weak", "Fair", "Strong"][n.bars.min(3) as usize].into()), ("Wi-Fi MAC address", if w.mac.is_empty() { "Not known".into() } else { w.mac.clone() })]) {
            lab(ui, *q, a, "");
            val(ui, *q, &b)
        }
        let b = r(p.x + 20., p.bottom() - 42., 158., 26.);
        if !n.ssid.is_empty() && ui.button(hid("wforget", 0), b, "Forget This Network…", false) { self.more = false; ui.cx.send(forget(&n.ssid)) }
        if ui.button(hid("wleave", 0), r(b.right() + 8., b.y, 90., 26.), "Disconnect", false) { self.more = false; ui.cx.send(go("leave".into())) }
        self.done(ui, p)
    }
    /// Every network this PC knows.
    pub(super) fn wifi_more(&mut self, ui: &mut Ui, q: R) {
        let th = form(ui);
        let w = ui.cx.sys.wifi.clone().unwrap_or_default();
        let rows = w.known.len().clamp(1, 12) as f32;
        let p = leaf(ui, q, 470., 208. + rows * 24.);
        let mut f = Form { x: p.x + 20., w: p.w - 40., y: p.y + 20., top: p.y };
        let g = f.group(ui, &[36.])[0];
        lab(ui, g, "Wi-Fi MAC address", "");
        val(ui, g, if w.mac.is_empty() { "Not known" } else { &w.mac });
        f.head(ui, "Known Networks");
        let b = r(f.x, f.y, f.w, 27.5 + rows * 24.);
        ui.c.rr(b, th.pane_r, th.group);
        ui.c.rr4(r(b.x, b.y, b.w, 27.), [th.pane_r, th.pane_r, 0., 0.], th.text.a(0.035));
        ui.c.rect(r(b.x, b.y + 27., b.w, 0.7), th.sep);
        ui.c.text(r(b.x + 8., b.y, 180., 27.), "Network Name", F(11.6, REG), th.text, Al::L);
        ui.c.text(r(b.x + 202., b.y, 180., 27.), "Security Type", F(11.6, REG), th.text, Al::L);
        let v = r(b.x, b.y + 27.5, b.w, rows * 24.);
        let mut l = w.known.clone();
        l.sort_by_key(|n| n.0.to_lowercase());
        let id = hid("wknown", 0);
        let off = ui.scroll_begin(id, v, l.len() as f32 * 24.);
        if l.is_empty() { ui.c.text(r(v.x + 8., v.y, v.w, 24.), "None yet", F(12.5, REG), th.text2, Al::L); }
        for (i, (n, k)) in l.iter().enumerate() {
            let y = v.y + i as f32 * 24. - off;
            if y > v.bottom() || y < v.y - 24. { continue }
            if i % 2 == 1 { ui.c.rect(r(v.x, y, v.w, 24.), th.text.a(0.035)) }
            if k != "Open" { ui.c.sym_w("t-lock", v.x + 16., y + 12., 14., th.text, 2.) }
            ui.c.text(r(v.x + 31., y, 162., 24.), &fit(n, F(13., REG), 162., false), F(13., REG), th.text, Al::L);
            ui.c.text(r(v.x + 204., y, 170., 24.), k, F(13., REG), th.text, Al::L);
            if dots(ui, hid("wkdot", i), v.right() - 22., y + 12.) {
                menu(ui, v.right() - 34., y + 22., vec![Item::new("Join", go(format!("join:{n}"))), Item::new("Copy Name", Cmd::CopyText(n.clone())), Item::sep(), Item::new("Forget This Network…", forget(n))])
            }
        }
        ui.scroll_end(id, v, l.len() as f32 * 24.);
        self.done(ui, p)
    }
    /// The password of a network, or one that doesn't show its name.
    pub(super) fn wifi_join(&mut self, ui: &mut Ui, q: R) {
        let th = form(ui);
        let other = self.join.hidden;
        let free = matches!(self.join.kind.as_str(), "Open" | "Enhanced Open");
        let p = leaf(ui, q, 420., if other { 262. } else { 184. });
        side_tile(ui, r(p.x + 22., p.y + 22., 40., 40.), rgb(0x0a7aff));
        ui.c.sym_w("t-wifi", p.x + 42., p.y + 42., 29., Col::WHITE, 2.);
        let t = if other { "Enter the name and security of the network you want to join.".to_string() } else { format!("The Wi-Fi network “{}” requires a password.", self.join.name) };
        ui.c.para(r(p.x + 78., p.y + 24., p.w - 100., 18.), &t, F(13., SEMI), th.text, 18., 2, Al::L);
        let mut y = p.y + 80.;
        let mut go_ = false;
        let row = |ui: &mut Ui, y: f32, t: &str| { ui.c.text(r(p.x + 22., y, 90., 28.), t, F(13., REG), th.text, Al::L); r(p.x + 116., y, p.w - 138., 28.) };
        if other {
            let b = row(ui, y, "Network name");
            ui.field(hid("wjn", 0), b, &mut self.join.name, "", F(13., REG), false);
            y += 38.;
            let b = row(ui, y, "Security");
            let w = 82.;
            for (i, k) in KINDS.iter().enumerate() {
                let c = r(b.x + i as f32 * (w - 13.), b.y + 2., w - 17., 24.);
                let on = self.join.kind == *k;
                let o = ui.click(hid("wjk", i), c);
                ui.c.rr(c, 6., if on { th.accent } else { th.ctl });
                ui.c.text(c, k.split(' ').next().unwrap_or(k), F(12., if on { SEMI } else { REG }), if on { Col::WHITE } else { th.text }, Al::C);
                if o.clicked { self.join.kind = k.to_string() }
            }
            y += 38.
        }
        if !free {
            let b = row(ui, y, "Password");
            let id = hid("wjp", 0);
            if ui.m.focus != id && !self.join.word.is_empty() {
                let mut dots = "•".repeat(self.join.word.chars().count().min(26));
                ui.field(id, b, &mut dots, "", F(13., REG), false);
            } else { go_ = ui.field(id, b, &mut self.join.word, "", F(13., REG), false).1 }
        }
        let y = p.bottom() - 42.;
        let ok = good(&self.join.kind, &self.join.word) && !self.join.name.trim().is_empty();
        if ui.button(hid("wjno", 0), r(p.right() - 182., y, 76., 26.), "Cancel", false) || ui.key(Key::Esc) { self.more = false; self.join = Default::default(); return }
        if (ui.button(hid("wjok", 0), r(p.right() - 98., y, 76., 26.), "Join", ok) || go_) && ok {
            let j = std::mem::take(&mut self.join);
            ui.cx.send(go(format!("new:{}", serde_json::to_string(&j).unwrap_or_default())));
            self.more = false
        }
    }
    /// The blue button that closes a sheet.
    pub(super) fn done(&mut self, ui: &mut Ui, p: R) {
        if ui.button(hid("carddone", 0), r(p.right() - 84., p.bottom() - 42., 64., 26.), "Done", true) || ui.key(Key::Esc) || ui.key(Key::Enter) { self.more = false }
    }
}
fn forget(n: &str) -> Cmd {
    Cmd::Show(Popup::Alert(format!("Forget “{n}”?"), "This PC won't join it by itself any more, and asks for the password the next time.".into(), "Forget".into(), Box::new(go(format!("forget:{n}")))))
}
/// The round question mark.
pub(super) fn help(ui: &mut Ui, q: R) -> bool {
    let th = form(ui);
    let o = ui.click(hid("help", q.w as usize), q);
    ui.c.circle(q.cx(), q.cy(), 12., th.ctl.a(if o.held { 1.9 } else { 1.2 }));
    ui.c.text(q, "?", F(13.5, SEMI), th.text, Al::C);
    o.clicked
}
