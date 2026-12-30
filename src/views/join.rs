//! The window that joins a network: by name, out of the list, with its password, or saying why it didn't work.
use super::menubar::wifi as sign;
use super::window::{begin, end};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use crate::wifi::{good, Join};

#[derive(Clone, PartialEq)]
enum Way {
    /// Name, how it is guarded, password
    Name,
    /// Out of those around here
    List,
    /// Only the password is missing
    Word,
    Failed(String, String),
}
pub struct Joiner {
    way: Way,
    j: Join,
    kind: usize,
    show: bool,
    pick: usize,
    first: bool,
}
pub const KINDS: [&str; 9] = ["None", "WEP", "WPA/WPA2 Personal", "WPA2/WPA3 Personal", "WPA3 Personal", "Dynamic WEP", "WPA/WPA2 Enterprise", "WPA2 Enterprise", "WPA3 Enterprise"];
/// What Windows calls it. None for those that take more than one password, which Windows asks for itself.
fn windows(k: usize, name: &str, nets: &[Net]) -> Option<&'static str> {
    let there = nets.iter().find(|n| n.ssid == name).map(|n| n.kind.as_str());
    match k {
        0 => Some("Open"),
        2 => Some(if there == Some("WPA Personal") { "WPA Personal" } else { "WPA2 Personal" }),
        3 => Some(if there == Some("WPA3 Personal") { "WPA3 Personal" } else { "WPA2 Personal" }),
        4 => Some("WPA3 Personal"),
        _ => None,
    }
}
impl Joiner {
    pub const W: f32 = 450.;
    /// `what` is empty, "word:" with a network, or "fail:" with a name and a reason
    pub fn new(what: &str) -> Joiner {
        let mut v = Joiner { way: Way::Name, j: Join::default(), kind: 3, show: false, pick: usize::MAX, first: true };
        if let Some(t) = what.strip_prefix("word:") {
            if let Ok(j) = serde_json::from_str::<Join>(t) { (v.way, v.j) = (Way::Word, j) }
        } else if let Some(t) = what.strip_prefix("fail:") {
            let (n, why) = t.split_once('\n').unwrap_or((t, ""));
            v.way = Way::Failed(n.into(), why.into())
        } else if what == "list" {
            v.way = Way::List
        }
        v
    }
    pub fn height(&self) -> f32 {
        match self.way { Way::Name => 306., Way::List => 360., Way::Word => 212., Way::Failed(..) => 168. }
    }
    pub fn choose(&mut self, k: usize) {
        self.kind = k.min(KINDS.len() - 1)
    }
    /// Gives back 1 when it is done.
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let back = if th.dark { rgb(0x262628) } else { Col::WHITE };
        // the window is as tall as its tallest page; what isn't needed stays clear
        let q = begin(ui, w, h - (360. - self.height()), ui.i.focused, back);
        let act = self.inside(ui, q, &th);
        end(ui, q);
        act
    }
    fn inside(&mut self, ui: &mut Ui, q: R, th: &crate::theme::Theme) -> u8 {
        let mut act = ui.key(Key::Esc) as u8;
        // an empty strip to take hold of it by
        let bar = r(q.x, q.y, q.w, 32.);
        if ui.click(hid("jbar", 0), bar).down { ui.cx.send(Cmd::DragWindow) }
        ui.c.rect(r(q.x, q.y + 32., q.w, 0.6), th.text.a(0.10));
        fan(ui.c, q.x + 56., q.y + 103., 1., th.accent);
        let nets: Vec<Net> = ui.cx.sys.wifi.as_ref().map_or(vec![], |w| w.nets.clone());
        let (head, body) = match &self.way {
            Way::Name => ("Find and join a Wi-Fi network.".into(), "Enter the name and security type of the network you want to join.".into()),
            Way::List => ("Find and join a Wi-Fi network.".into(), "Choose the Wi-Fi network you want to join from the list below.".into()),
            Way::Word => (format!("The network “{}” requires a password.", fit(&self.j.name, F(13., BOLD), 150., false)), format!("It is guarded with {}.", if self.j.kind.is_empty() { "a password" } else { &self.j.kind })),
            Way::Failed(n, why) => (format!("Unable to join the network “{}”.", fit(n, F(13., BOLD), 150., false)), why.clone()),
        };
        let x = q.x + 106.;
        ui.c.text(r(x, q.y + 51., q.w - 120., 20.), &head, F(13.2, BOLD), th.text, Al::L);
        ui.c.para(r(x, q.y + 77., 306., 28.), &body, F(11.2, REG), th.text, 14., 3, Al::L);
        let foot = q.bottom() - 30.;
        // the plain buttons are gray, the one that goes on is blue
        let push = |ui: &mut Ui, id: &str, b: R, t: &str, blue: bool, off: bool| -> bool {
            let o = ui.click(hid(id, 0), b);
            let gray = th.text.a(if off { 0.05 } else if o.held { 0.20 } else { 0.105 });
            ui.c.rr(b, 6., if blue && !off { th.accent.mix(Col::BLACK, if o.held { 0.15 } else { 0. }) } else { gray });
            ui.c.text(b, t, F(13., REG), if off { th.text.a(0.28) } else if blue { Col::WHITE } else { th.text }, Al::C);
            o.clicked && !off
        };
        let ok = R::center(q.right() - 55., foot, 70., 24.);
        if let Way::Failed(..) = self.way {
            if push(ui, "jok", R::center(q.right() - 55., q.y + 136., 70., 24.), "OK", true, false) || ui.key(Key::Enter) { act = 1 }
            return act
        }
        let quit = R::center(q.right() - 137., foot, 70., 24.);
        if push(ui, "jno", quit, "Cancel", false, false) { act = 1 }
        let o = ui.click(hid("jhelp", 0), R::center(q.x + 31., foot, 24., 24.));
        ui.c.circle(q.x + 31., foot, 12., th.text.a(if o.held { 0.2 } else { 0.105 }));
        ui.c.text(R::center(q.x + 31., foot, 24., 24.), "?", F(14., SEMI), th.text, Al::C);
        if o.clicked { ui.cx.send(Cmd::Docs("wifi.md".into())) }
        let field = r(q.x + 172., 0., 258., 22.);
        let label = |ui: &mut Ui, y: f32, t: &str| { ui.c.text(r(q.x, y - 10., 164., 20.), t, F(13., REG), th.text, Al::Rt); };
        let first = std::mem::replace(&mut self.first, false);
        let mut go = ui.key(Key::Enter);
        match self.way {
            Way::Name => {
                if first { ui.m.focus = hid("jname", 0); ui.m.caret = 0 }
                label(ui, q.y + 135., "Network Name:");
                line(ui, hid("jname", 0), r(field.x, q.y + 124., field.w, 22.), &mut self.j.name, false);
                label(ui, q.y + 162.5, "Security:");
                let b = r(field.x, q.y + 150.5, field.w, 24.);
                let o = ui.click(hid("jkind", 0), b);
                ui.c.rr(b, 6., th.text.a(if o.held { 0.17 } else { 0.105 }));
                ui.c.text(r(b.x + 12.5, b.y, b.w - 40., b.h), KINDS[self.kind], F(13., REG), th.text, Al::L);
                ui.c.sym_w("chevrons-up-down", b.right() - 13., b.cy(), 14., th.text, 2.6);
                if o.down {
                    let mut l = vec![];
                    for (i, t) in KINDS.iter().enumerate() {
                        if i == 1 || i == 5 { l.push(Item::sep()) }
                        l.push(Item::new(t, Cmd::App("join-kind".into(), i.to_string())).on(i == self.kind))
                    }
                    let (x, y) = ui.to_screen(b.x - 11., b.y);
                    ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))))
                }
                let own = windows(self.kind, &self.j.name, &nets);
                if own.is_none() {
                    ui.c.para(r(field.x, q.y + 183., field.w, 30.), "Windows asks for the rest: this kind takes more than one password.", F(11.2, REG), th.text2, 14., 2, Al::L);
                } else if self.kind > 0 {
                    label(ui, q.y + 190.5, "Password:");
                    line(ui, hid("jword", 0), r(field.x, q.y + 179.5, field.w, 22.), &mut self.j.word, !self.show);
                    self.show = tick(ui, field.x + 1., q.y + 215.5, self.show)
                }
                if ui.key(Key::Tab) { let n = hid("jname", 0); ui.m.focus = if ui.m.focus == n && self.kind > 0 { hid("jword", 0) } else { n }; ui.m.sel_all = true }
                let can = !self.j.name.trim().is_empty() && own.is_none_or(|k| good(k, &self.j.word));
                if push(ui, "jlist", r(q.x + 55., foot - 12., 118., 24.), "Show Networks", false, false) { self.way = Way::List; self.pick = usize::MAX; ui.cx.send(Cmd::App("wifi".into(), "scan".into())) }
                go = push(ui, "jgo", ok, "Join", true, !can) || go && can;
                if go {
                    act = 1;
                    match own {
                        Some(k) => {
                            let hidden = !nets.iter().any(|n| n.ssid == self.j.name.trim());
                            join(ui, &Join { name: self.j.name.trim().into(), kind: k.into(), word: std::mem::take(&mut self.j.word), hidden })
                        }
                        None => ui.cx.send(Cmd::Uri("ms-settings:network-wifi".into())),
                    }
                }
            }
            Way::List => {
                let mut l: Vec<&Net> = nets.iter().filter(|n| !n.connected).collect();
                l.sort_by_key(|n| n.ssid.to_lowercase());
                let b = r(q.x + 106., q.y + 125., 324., 153.);
                let full = l.len() as f32 * 24.;
                let off = ui.scroll_begin(hid("jnets", 0), b, full);
                for i in 0..(full.max(b.h) / 24.).ceil() as usize {
                    let k = r(b.x, b.y - off + i as f32 * 24., b.w, 24.);
                    if k.bottom() < b.y || k.y > b.bottom() { continue }
                    if i % 2 == 0 { ui.c.rect(k, th.text.a(0.055)) }
                    let Some(n) = l.get(i) else { continue };
                    let o = ui.click(hid("jnet", i), k);
                    if o.down { self.pick = i }
                    let on = self.pick == i;
                    if on { ui.c.rect(k, th.accent) }
                    let ink = if on { Col::WHITE } else { th.text };
                    ui.c.text(r(k.x + 6., k.y, k.w - 90., k.h), &fit(&n.ssid, F(13., REG), k.w - 90., false), F(13., REG), ink, Al::L);
                    if n.secure { ui.c.sym_w("*t-lock", k.right() - 57., k.cy(), 13., ink, 2.) }
                    sign(ui.c, k.right() - 28., k.cy() + 5., 0.9, n.bars, ink);
                    if o.dbl { go = true }
                }
                ui.scroll_end(hid("jnets", 0), b, full);
                ui.c.stroke(b, 0., 0.7, th.text.a(0.18));
                if ui.key(Key::Down) { self.pick = if self.pick == usize::MAX { 0 } else { (self.pick + 1).min(l.len().saturating_sub(1)) } }
                if ui.key(Key::Up) { self.pick = if self.pick == usize::MAX { 0 } else { self.pick.saturating_sub(1) } }
                let n = l.get(self.pick).map(|n| (*n).clone());
                if push(ui, "jother", r(q.x + 55., foot - 12., 88., 24.), "Join Other", false, false) { (self.way, self.first) = (Way::Name, true) }
                go = push(ui, "jgo", ok, "Join", true, n.is_none()) || go;
                if let (true, Some(n)) = (go, n) {
                    match ask(&n) {
                        Some(j) => (self.way, self.j, self.first) = (Way::Word, j, true),
                        None => { act = 1; begin_with(ui, &n) }
                    }
                }
            }
            _ => {
                if first { ui.m.focus = hid("jword", 0); ui.m.caret = 0 }
                label(ui, q.y + 122.5, "Password:");
                line(ui, hid("jword", 0), r(field.x, q.y + 111.5, field.w, 22.), &mut self.j.word, !self.show);
                self.show = tick(ui, field.x + 1., q.y + 147.5, self.show);
                let can = good(&self.j.kind, &self.j.word);
                if push(ui, "jgo", ok, "Join", true, !can) || go && can { act = 1; join(ui, &std::mem::take(&mut self.j)) }
            }
        }
        act
    }
}
fn join(ui: &mut Ui, j: &Join) {
    ui.cx.send(Cmd::App("wifi".into(), format!("new:{}", serde_json::to_string(j).unwrap_or_default())))
}
/// The question a network needs answered first, if it is one of ours to ask.
pub fn ask(n: &Net) -> Option<Join> {
    (!n.known && n.secure && !elsewhere(n)).then(|| Join { name: n.ssid.clone(), kind: n.kind.clone(), ..Default::default() })
}
/// These take more than one word; Windows has the questions.
fn elsewhere(n: &Net) -> bool {
    n.secure && !n.known && (n.kind.ends_with("Enterprise") || n.kind == "WEP" || n.kind == "Secured" || n.kind.is_empty())
}
/// Joins one that needs no answer.
pub fn begin_with(ui: &mut Ui, n: &Net) {
    if n.known { ui.cx.send(Cmd::App("wifi".into(), format!("join:{}", n.ssid))) }
    else if elsewhere(n) { ui.cx.send(Cmd::Uri("ms-availablenetworks:".into())) }
    else { join(ui, &Join { name: n.ssid.clone(), kind: if n.kind.is_empty() { "Open".into() } else { n.kind.clone() }, ..Default::default() }) }
}
/// Bows with cut ends over a drop, around the point below them.
pub fn fan(c: &mut Canvas, x: f32, y: f32, k: f32, col: Col) {
    let a = |i: i32| -std::f32::consts::FRAC_PI_2 + (i as f32 / 16.) * std::f32::consts::FRAC_PI_4;
    for (out, inn) in [(45.6, 37.), (29.6, 21.4)] {
        let mut p: Vec<(f32, f32)> = (-16..=16).map(|i| (x + (out - 0.7) * k * a(i).cos(), y + (out - 0.7) * k * a(i).sin())).collect();
        p.extend((-16..=16).rev().map(|i| (x + (inn + 0.7) * k * a(i).cos(), y + (inn + 0.7) * k * a(i).sin())));
        c.poly(&p, col);
        p.push(p[0]);
        c.line(&p, 1.4 * k, col)
    }
    let mut p = vec![(x, y - 0.9 * k)];
    p.extend((-16..=16).map(|i| (x + 13. * k * a(i).cos(), y + 13. * k * a(i).sin())));
    p.push(p[0]);
    c.poly(&p, col);
    c.line(&p, 1.6 * k, col)
}
fn tick(ui: &mut Ui, x: f32, y: f32, on: bool) -> bool {
    let th = ui.cx.th.clone();
    let b = R::center(x + 8., y, 16., 16.);
    let o = ui.click(hid("jshow", 0), r(b.x, b.y, 120., 16.));
    ui.c.rr(b, 4.5, if on { th.accent } else { th.text.a(0.11) });
    if on { ui.c.line(&[(b.x + 4., b.y + 8.4), (b.x + 7., b.y + 11.4), (b.x + 12., b.y + 4.8)], 1.8, Col::WHITE) }
    ui.c.text(r(b.right() + 6., b.y, 140., b.h), "Show password", F(13., REG), th.text, Al::L);
    on != o.clicked
}
/// A white box with a blue glow around it while one types into it; a password shows as dots.
fn line(ui: &mut Ui, id: u64, q: R, s: &mut String, secret: bool) {
    let th = ui.cx.th.clone();
    let on = ui.m.focus == id;
    if on { ui.c.rr(q.inset(-2.6), 8., th.accent.a(0.55)) }
    ui.c.rr(q, 5.5, if th.dark { rgb(0x1c1c1e) } else { Col::WHITE });
    if !on { ui.c.stroke(q, 5.5, 0.7, th.text.a(0.17)) }
    if !secret { ui.field(id, r(q.x, q.y, q.w, q.h), s, "", F(13., REG), true); return }
    // the letters themselves are never drawn, and never leave this field
    let o = ui.click(id, q);
    if o.down { ui.m.focus = id }
    if on {
        for k in ui.i.keys.clone() {
            match k {
                Key::Back => { if std::mem::take(&mut ui.m.sel_all) { s.clear() } else { s.pop(); } }
                Key::Cmd('v') => if let Some(t) = crate::plat::clip_text() { s.extend(t.chars().filter(|c| !c.is_control())) },
                Key::Cmd('a') => ui.m.sel_all = true,
                _ => {}
            }
        }
        let t: String = ui.i.text.chars().filter(|c| !c.is_control()).collect();
        if !t.is_empty() { if std::mem::take(&mut ui.m.sel_all) { s.clear() } s.push_str(&t) }
        ui.m.caret = s.chars().count();
        ui.m.blink = true
    }
    let dots = "•".repeat(s.chars().count().min(28));
    let w = if dots.is_empty() { 0. } else { ui.c.text(r(q.x + 7., q.y, q.w - 14., q.h), &dots, F(13., REG), th.text, Al::L) };
    if on && crate::clock::millis() / 530 % 2 == 0 { ui.c.rect(r(q.x + 7.5 + w, q.y + 4., 1.5, q.h - 8.), th.accent) }
}
