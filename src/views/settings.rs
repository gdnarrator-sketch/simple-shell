//! System Settings. Shell options are edited here; panes that belong to Windows link through.
use super::window::{self, lights_at, sidebar};
use crate::config::*;
use crate::gfx::*;
use crate::sys::*;
use crate::theme::ACCENTS;
use crate::ui::*;
#[path = "extra.rs"]
pub mod extra;
#[path = "security.rs"]
mod security;
#[path = "prefs.rs"]
pub mod prefs;

pub const PANES: &[(&str, &str, u32)] = &[
    ("Wi-Fi", "wifi", 0x0a7aff),
    ("Bluetooth", "bluetooth", 0x0a7aff),
    ("Network", "globe", 0x0a7aff),
    ("Battery", "battery", 0x34c759),
    ("General", "settings", 0x8e8e93),
    ("Themes", "palette", 0xe0559a),
    ("Customize", "sliders-horizontal", 0xaf52de),
    ("Mods", "layers", 0x5e5ce6),
    ("Appearance", "contrast", 0x1c1c1e),
    ("Control Center", "sliders-horizontal", 0x8e8e93),
    ("Desktop & Dock", "dock", 0x1c1c1e),
    ("Displays", "sun", 0x0a9aff),
    ("Wallpaper", "image", 0x32ade6),
    ("Notifications", "bell", 0xff3b30),
    ("Sound", "volume-2", 0xff2d55),
    ("Focus", "moon", 0x5e5ce6),
    ("Finder", "folder", 0x0a9aff),
    ("Keyboard", "keyboard", 0x8e8e93),
    ("Plugins", "puzzle", 0xff9500),
    ("Lock Screen", "app-window", 0x1c1c1e),
    ("Software Update", "refresh-cw", 0x8e8e93),
    ("Privacy & Security", "lock", 0x0a7aff),
    ("Performance", "gauge", 0x34c759),
    ("Wayfarer", "compass", 0x6a5cf0),
    ("Security", "shield", 0x34c759),
];
fn pane(n: &str) -> usize {
    PANES.iter().position(|p| p.0 == n).unwrap_or(0)
}
pub struct Settings {
    pub pane: usize,
    search: String,
    back: Vec<usize>,
    fwd: Vec<usize>,
    /// Showing the category page, in the styles that have one
    home: bool,
    searching: bool,
    /// Color being mixed, with its hue, strength and brightness
    mixing: Option<(&'static str, [f32; 3])>,
    /// A VirusTotal key being typed
    key: String,
    asked: bool,
}
struct Form {
    x: f32,
    w: f32,
    y: f32,
}
/// Pane titles in the current style's own words.
fn title_of(th: &crate::theme::Theme, n: &'static str) -> &'static str {
    if th.fam == Fam::Mac { n } else { prefs::label(th.fam, n) }
}
/// Windows 11 lays its forms out as cards, the way GNOME's are built.
fn form(ui: &Ui) -> crate::theme::Theme {
    let mut th = ui.cx.th.clone();
    if th.eleven || th.cin || th.mate {
        th.fam = Fam::Gnome
    }
    th
}
impl Form {
    fn head(&mut self, ui: &mut Ui, t: &str) {
        let th = form(ui);
        let (f, c, dx, h) = match th.fam {
            Fam::Mac => (F(13., SEMI), th.text, 10., 22.),
            Fam::Win10 => (F(19.5, REG), th.text, 0., 30.),
            Fam::Win7 => (F(13., REG), rgb(if th.dark { 0x9cc4ff } else { 0x003399 }), 0., 22.),
            Fam::Plasma => (F(14.5, SEMI), th.text, 0., 26.),
            Fam::Gnome => (F(14., BOLD), th.text, 2., 24.),
        };
        self.y += if th.fam == Fam::Win10 { 14. } else { 8. };
        let al = if th.fam == Fam::Plasma { Al::C } else { Al::L };
        ui.c.text(r(self.x + dx, self.y, self.w, h), t, f, c, al);
        self.y += h + 4.;
    }
    fn group(&mut self, ui: &mut Ui, h: &[f32]) -> Vec<R> {
        let th = form(ui);
        // each system spaces its rows differently
        let hs: Vec<f32> = h
            .iter()
            .map(|h| match th.fam {
                Fam::Win10 if *h < 45. => h + 20.,
                Fam::Win10 if *h < 50. => h + 32.,
                Fam::Win7 if *h < 45. => 30.,
                Fam::Gnome if *h < 58. => h.max(52.),
                _ => *h,
            })
            .collect();
        let tot: f32 = hs.iter().sum();
        let q = r(self.x, self.y, self.w, tot);
        let (pad, line) = match th.fam {
            Fam::Mac => (12., true),
            Fam::Gnome => (14., true),
            Fam::Win7 => (10., false),
            _ => (0., false),
        };
        match th.fam {
            Fam::Mac | Fam::Gnome => {
                let k = th.ctl_r.min(if th.liquid { 14. } else { 7. });
                let k = if th.eleven { 6. } else if th.fam == Fam::Gnome { 12. } else { k };
                if th.fam == Fam::Gnome {
                    ui.c.shadow(q, k, 5., 1., Col::BLACK.a(0.14))
                }
                ui.c.rr(q, k, th.group);
                ui.c.stroke(q, k, 0.6, th.text.a(0.06));
            }
            Fam::Win7 => {
                let b = r(q.x, q.y, q.w, q.h + 6.);
                ui.c.rr(b, 3., th.win);
                ui.c.stroke(b, 3., 1., rgb(if th.dark { 0x454a52 } else { 0xd5dfe5 }));
            }
            _ => {}
        }
        let mut y = self.y + if th.fam == Fam::Win7 { 3. } else { 0. };
        let mut v = vec![];
        for (i, k) in hs.iter().enumerate() {
            if i > 0 && line {
                ui.c.rect(r(q.x + if th.fam == Fam::Gnome { 0. } else { pad }, y, q.w - if th.fam == Fam::Gnome { 0. } else { 2. * pad }, 0.6), th.text.a(0.08));
            }
            v.push(r(q.x + pad, y, q.w - 2. * pad, *k));
            y += k
        }
        self.y += tot + if th.fam == Fam::Win7 { 20. } else { 14. };
        v
    }
}
/// Where a form's controls start in the KDE layout.
const COL: f32 = 0.40;
fn lab(ui: &mut Ui, q: R, t: &str, sub: &str) {
    let th = form(ui);
    let f = F(if th.fam == Fam::Win10 { 14. } else if th.fam == Fam::Gnome { 13.5 } else { 13. }, REG);
    if th.fam == Fam::Plasma && !t.starts_with(' ') && q.h < 60. {
        // label against the centre line, control to its right
        ui.c.text(r(q.x, q.y, q.w * COL, q.h), &format!("{t}:"), f, th.text, Al::Rt);
        if !sub.is_empty() {
            ui.c.para(r(q.x + q.w * COL + 12., q.cy() - 15., q.w * (1. - COL) - 160., 15.), sub, F(11.5, REG), th.text2, 15., 2, Al::L);
        }
        return;
    }
    if sub.is_empty() {
        ui.c.text(r(q.x, q.y, q.w * 0.62, q.h), t, f, th.text, Al::L);
    } else {
        ui.c.text(r(q.x, q.cy() - 17., q.w * 0.78, 17.), t, f, th.text, Al::L);
        ui.c.text(r(q.x, q.cy(), q.w * 0.80, 16.), sub, F(if th.fam == Fam::Mac { 11. } else { 12. }, REG), th.text2, Al::L);
    }
}
fn val(ui: &mut Ui, q: R, v: &str) {
    let c = ui.cx.th.text2;
    if ui.cx.th.fam == Fam::Plasma {
        ui.c.text(r(q.x + q.w * COL + 12., q.y, q.w * (1. - COL) - 12., q.h), v, F(13., REG), ui.cx.th.text, Al::L);
        return;
    }
    ui.c.text(r(q.x + q.w * 0.35, q.y, q.w * 0.65, q.h), v, F(13., REG), c, Al::Rt);
}
/// A labelled on/off setting. Returns the new value.
fn sw(ui: &mut Ui, q: R, t: &str, sub: &str, v: bool) -> bool {
    let th = form(ui);
    let id = hid(t, 1);
    match th.fam {
        Fam::Win10 => {
            // label, note, then the switch with its state spelled out
            ui.c.text(r(q.x, q.y + 2., q.w, 20.), t, F(14., REG), th.text, Al::L);
            let mut y = q.y + 24.;
            if !sub.is_empty() {
                ui.c.text(r(q.x, y - 2., q.w, 17.), sub, F(12., REG), th.text2, Al::L);
                y += 18.
            }
            let hit = ui.toggle(id, q.x + 44., y + 11., v);
            ui.c.text(r(q.x + 56., y, 60., 22.), if v { "On" } else { "Off" }, F(14., REG), th.text, Al::L);
            hit != v
        }
        Fam::Win7 | Fam::Plasma => {
            // plain check boxes
            let x = if th.fam == Fam::Plasma { q.x + q.w * COL + 12. } else { q.x };
            let cy = if sub.is_empty() || th.fam == Fam::Win7 { q.cy() } else { q.cy() - 8. };
            let b = r(x, cy - 8., 16., 16.);
            let resp = ui.click(id, r(x - 2., q.y, q.right() - x, q.h));
            if th.fam == Fam::Win7 {
                ui.c.rr_grad(b, 1., rgb(if th.dark { 0x3a3f47 } else { 0xf4f4f4 }), rgb(if th.dark { 0x2a2e35 } else { 0xffffff }), true);
                ui.c.stroke(b, 1., 1., if resp.hover { rgb(0x3c7fb1) } else { rgb(0x8e8f8f) });
                if v {
                    ui.c.sym_w("check", b.cx(), b.cy(), 14., rgb(0x2a4f9c).mix(Col::WHITE, if th.dark { 0.6 } else { 0. }), 3.6)
                }
            } else {
                ui.c.rr(b, 3., if v { th.accent.a(0.35) } else { th.win });
                ui.c.stroke(b, 3., 1., if v || resp.hover { th.accent } else { th.text.a(0.45) });
                if v {
                    ui.c.sym_w("check", b.cx(), b.cy(), 13., th.text, 2.8)
                }
            }
            let w = ui.c.text(r(x + 24., cy - 10., q.right() - x - 26., 20.), t, F(13., REG), th.text, Al::L);
            if !sub.is_empty() {
                if th.fam == Fam::Win7 {
                    ui.c.text(r(x + 34. + w, cy - 10., (q.right() - x - w - 36.).max(0.), 20.), sub, F(11.5, REG), th.text2, Al::L);
                } else {
                    ui.c.text(r(x + 24., cy + 9., q.right() - x - 26., 16.), sub, F(11.5, REG), th.text2, Al::L);
                }
            }
            resp.clicked != v
        }
        _ => {
            lab(ui, q, t, sub);
            ui.toggle(id, q.right(), q.cy(), v) != v
        }
    }
}
/// A labelled row with a button. True when pressed.
fn act(ui: &mut Ui, q: R, t: &str, sub: &str, b: &str) -> bool {
    lab(ui, q, t, sub);
    let w = (measure(b, F(13., REG)) + 28.).max(76.);
    ui.button(hid(t, 84), r(q.right() - w, q.cy() - 12., w, 24.), b, false)
}
/// The small arrow that puts one setting back.
fn undo(ui: &mut Ui, k: &str, q: &R) -> bool {
    let b = R::center(q.right() - 10., q.cy(), 22., 22.);
    let resp = ui.click(hid(k, 85), b);
    ui.c.sym_w("undo-2", b.cx(), b.cy(), 14., ui.cx.th.text.a(if resp.hover { 0.95 } else { 0.5 }), 2.2);
    resp.clicked
}
/// A row that opens a page of Windows' own Settings.
fn win_link(ui: &mut Ui, q: R, t: &str, sub: &str, uri: &str) {
    let th = form(ui);
    let hit = match th.fam {
        Fam::Win10 | Fam::Win7 => {
            let f = F(if th.fam == Fam::Win10 { 14. } else { 13. }, REG);
            let y = if sub.is_empty() { q.cy() - f.0 * 0.75 } else { q.cy() - 18. };
            if !sub.is_empty() {
                ui.c.text(r(q.x, q.cy() + 2., q.w, 17.), sub, F(12., REG), th.text2, Al::L);
            }
            super::finder::files::link7(ui, hid(uri, 2), q.x, y, t, f, (th.fam == Fam::Win10).then_some(th.accent))
        }
        Fam::Gnome => {
            lab(ui, q, t, sub);
            let resp = ui.click(hid(uri, 2), q.inset(-2.));
            ui.c.sym_w("external-link", q.right() - 10., q.cy(), 16., th.text.a(if resp.hover { 1. } else { 0.6 }), 2.1);
            resp.clicked
        }
        _ => {
            lab(ui, q, t, sub);
            ui.button(hid(uri, 2), r(q.right() - 142., q.cy() - 12., 142., 24.), &crate::plat::os("Windows Settings…"), false)
        }
    };
    if hit {
        ui.cx.send(Cmd::Uri(uri.into()))
    }
}
/// Small preview render of a built-in wallpaper, cached.
pub fn wall_thumb(cx: &mut Cx, look: Look, dark: bool) -> std::sync::Arc<Pixmap> {
    let k = format!("{}-{dark}", look.name());
    if let Some(p) = cx.walls.get(&k) {
        return p.clone();
    }
    let p = std::sync::Arc::new(crate::wallpaper::render(look, dark, 288, 180));
    cx.walls.insert(k, p.clone());
    p
}
impl Settings {
    pub fn size(f: Fam) -> (f32, f32) {
        match f {
            Fam::Mac => (760., 620.),
            Fam::Win10 => (1000., 680.),
            Fam::Win7 => (900., 600.),
            Fam::Plasma => (940., 640.),
            Fam::Gnome => (900., 640.),
        }
    }
    pub fn new(p: &str) -> Settings {
        let mut s = Settings { pane: pane("Appearance"), search: String::new(), back: vec![], fwd: vec![], home: p.is_empty(), searching: false, mixing: None, key: String::new(), asked: false };
        s.show(p);
        s.back.clear();
        s
    }
    /// Fills the search field, for pictures.
    pub fn type_in(&mut self, q: &str) {
        self.search = q.into()
    }
    pub fn show(&mut self, p: &str) {
        // a style's own name leads to its options
        let p = if Look::ALL.iter().any(|l| l.name() == p) { "Themes" } else { p };
        if let Some(i) = PANES.iter().position(|x| x.0 == p) {
            self.home = false;
            self.to(i)
        }
    }
    fn to(&mut self, i: usize) {
        if i != self.pane {
            self.back.push(self.pane);
            self.fwd.clear();
            self.pane = i
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        if th.fam != Fam::Mac {
            return self.draw_other(ui, w, h);
        }
        self.back.retain(|p| *p != usize::MAX);
        self.fwd.retain(|p| *p != usize::MAX);
        let own = ui.cx.cfg.tweak.colors.contains_key("window") || ui.cx.cfg.mod_tweak.colors.contains_key("window");
        let q = window::begin(ui, w, h, ui.i.focused, if own { th.win } else if th.dark { rgb(0x202022) } else if th.liquid { rgb(0xfbfbfc) } else { rgb(0xf5f5f6) });
        let sw_ = 226.;
        // ---- content
        let v = r(q.x + sw_, q.y + 52., q.w - sw_, q.h - 52.);
        let id = hid("setc", self.pane);
        let known = ui.m.anim.get(&hid("seth", self.pane)).copied().unwrap_or(v.h);
        let off = ui.scroll_begin(id, v, known);
        let mut f = Form { x: v.x + 20., w: v.w - 40., y: v.y + 4. - off };
        self.pane_body(ui, &mut f);
        let total = f.y + off - v.y + 10.;
        ui.m.anim.insert(hid("seth", self.pane), total);
        ui.scroll_end(id, v, known);
        // ---- title bar
        let cy = q.y + 26.;
        let (_, rr) = ui.button_room(false);
        let bx = q.x + sw_ + 12.;
        window::capsule(ui, r(bx, cy - 16., 68., 32.));
        if ui.tool(hid("sb", 0), r(bx + 2., cy - 14., 32., 28.), "chevron-left", false, self.back.is_empty()).clicked {
            if let Some(p) = self.back.pop() {
                self.fwd.push(self.pane);
                self.pane = p
            }
        }
        if ui.tool(hid("sf", 0), r(bx + 34., cy - 14., 32., 28.), "chevron-right", false, self.fwd.is_empty()).clicked {
            if let Some(p) = self.fwd.pop() {
                self.back.push(self.pane);
                self.pane = p
            }
        }
        ui.c.text(r(bx + 80., cy - 14., 300., 28.), title_of(&th, PANES[self.pane].0), F(15., BOLD), th.text, Al::L);
        // ---- sidebar
        let p = sidebar(ui, q, sw_);
        let mut y = p.y + if th.sidebar == crate::theme::Sidebar::Floating { 42. } else { 48. };
        let sf = r(p.x + 12., y, p.w - 24., 28.);
        ui.c.rr(sf, th.ctl_r.min(if th.liquid { 14. } else { 6. }), th.ctl);
        ui.c.sym_w("search", sf.x + 15., sf.cy(), 13.5, th.text2, 2.5);
        ui.field(hid("setq", 0), r(sf.x + 20., sf.y, sf.w - 26., sf.h), &mut self.search, "Search", F(13., REG), true);
        y += 38.;
        let user = r(p.x + 10., y, p.w - 20., 48.);
        ui.c.circle(user.x + 24., user.cy(), 19., rgb(0x9aa3b2));
        let nm = if ui.cx.cfg.user_name.trim().is_empty() { ui.cx.sys.host.user.clone() } else { ui.cx.cfg.user_name.trim().to_string() };
        ui.c.text(R::center(user.x + 24., user.cy(), 38., 38.), &nm.chars().take(1).collect::<String>().to_uppercase(), F(17., SEMI), Col::WHITE, Al::C);
        ui.c.text(r(user.x + 52., user.y + 7., user.w - 56., 17.), &nm, F(13., SEMI), th.text, Al::L);
        ui.c.text(r(user.x + 52., user.y + 24., user.w - 56., 15.), &crate::plat::os("Windows Account"), F(11., REG), th.text2, Al::L);
        if ui.click(hid("acct", 0), user).clicked {
            ui.cx.send(Cmd::Uri("ms-settings:yourinfo".into()))
        }
        y += 56.;
        let lv = r(p.x, y, p.w, p.bottom() - y - 4.);
        let sq = self.search.to_lowercase();
        let rows: Vec<usize> = (0..PANES.len()).filter(|i| !(crate::plat::mac() && PANES[*i].0 == "Security")).filter(|i| sq.is_empty() || PANES[*i].0.to_lowercase().contains(&sq)).collect();
        let gap = |i: usize| if sq.is_empty() && matches!(PANES[i].0, "General" | "Notifications" | "Finder" | "Plugins") { 12. } else { 0. };
        let tot = rows.iter().map(|i| 30. + gap(*i)).sum::<f32>() + 10.;
        let sid = hid("sets", 0);
        let off = ui.scroll_begin(sid, lv, tot);
        let mut y = lv.y - off;
        for i in rows {
            y += gap(i);
            let b = r(p.x + 10., y, p.w - 20., 30.);
            y += 30.;
            let on = i == self.pane;
            if on {
                ui.c.rr(b, if th.liquid { 9. } else { th.item_r.min(8.) }, th.accent)
            }
            let (n, s, c) = PANES[i];
            let t = R::center(b.x + 19., b.cy(), 21., 21.);
            ui.c.rr_grad(t, 5.4f32.min(th.ctl_r), rgb(c).mix(Col::WHITE, 0.20), rgb(c), false);
            if s == "wifi" { super::menubar::wifi(ui.c, t.cx(), t.cy() + 3.8, 0.70, 3, Col::WHITE) } else { ui.c.sym_w(s, t.cx(), t.cy(), 14., Col::WHITE, 2.2) }
            ui.c.text(r(b.x + 37., b.y, b.w - 40., b.h), title_of(&th, n), F(13., REG), if on { Col::WHITE } else { th.text }, Al::L);
            if ui.click(hid(n, 70), b).clicked {
                self.to(i)
            }
        }
        ui.scroll_end(sid, lv, tot);
        let (lx, ly) = lights_at(&th);
        let _ = lx;
        let mut out = ui.buttons(q, q.y + if rr > 0. { if th.fam == Fam::Gnome { 26. } else { 16. } } else { ly }, ui.i.focused, th.fam == Fam::Mac);
        window::end(ui, q);
        if out == 3 {
            out = 0 // fixed-size window
        }
        if ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, 48.).has(ui.i.mouse) {
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.key(Key::Cmd('w')) {
            out = 1
        }
        out
    }
    /// Options that only exist in the current style.
    fn style_options(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let pct = |ui: &mut Ui, id: &str, g: R, v: &mut f32| ui.slider(hid(id, 0), r(g.right() - 220., g.y, 220., g.h), v);
        match th.fam {
            Fam::Mac => {
                f.head(ui, &format!("{} options", th.look.name()));
                let n = if c.look == Look::GoldenGate { vec![54., 38.] } else { vec![38.] };
                let g = f.group(ui, &n);
                if n.len() == 2 {
                    lab(ui, g[0], "Liquid Glass tint", "");
                    pct(ui, "glass2", g[0], &mut c.glass);
                }
                let g = *g.last().unwrap();
                c.menubar_background = sw(ui, g, "Show menu bar background", "", c.menubar_background);
            }
            Fam::Plasma if th.cin => {
                f.head(ui, "Cinnamon panel");
                let g = f.group(ui, &[54., 38., 38.]);
                lab(ui, g[0], "Panel height", "");
                let mut v = (c.cin_height - 32.) / 32.;
                if pct(ui, "cih", g[0], &mut v) {
                    c.cin_height = (32. + v * 32.).round()
                }
                c.cin_labels = sw(ui, g[1], "Show window titles in the window list", "", c.cin_labels);
                c.clock_date = sw(ui, g[2], "Show the date beside the clock", "", c.clock_date);
            }
            Fam::Plasma if th.mate => {
                f.head(ui, "MATE panels");
                let g = f.group(ui, &[46., 38., 38.]);
                c.mate_bottom = sw(ui, g[0], "Bottom panel", "The window list and workspaces", c.mate_bottom);
                c.clock_date = sw(ui, g[1], "Show the date beside the clock", "", c.clock_date);
                c.clock_seconds = sw(ui, g[2], "Show seconds", "", c.clock_seconds);
            }
            Fam::Plasma => {
                f.head(ui, "Plasma panel");
                let g = f.group(ui, &[38., 54., 54., 38., 38.]);
                c.plasma_floating = sw(ui, g[0], "Floating panel", "", c.plasma_floating);
                lab(ui, g[1], "Panel height", "");
                let mut v = (c.plasma_height - 34.) / 30.;
                if pct(ui, "plh", g[1], &mut v) {
                    c.plasma_height = (34. + v * 30.).round()
                }
                lab(ui, g[2], "Opacity", "");
                let mut v = (c.plasma_opacity - 0.3) / 0.7;
                if pct(ui, "plo", g[2], &mut v) {
                    c.plasma_opacity = 0.3 + v * 0.7
                }
                c.plasma_labels = sw(ui, g[3], "Show window titles in the task manager", "", c.plasma_labels);
                c.clock_date = sw(ui, g[4], "Show date under the clock", "", c.clock_date);
            }
            Fam::Gnome => {
                f.head(ui, "GNOME options");
                let g = f.group(ui, &[46., 38., 46., 38.]);
                c.gnome_dash = sw(ui, g[0], "Always show the dash", "Otherwise it appears in the overview", c.gnome_dash);
                c.gnome_buttons = sw(ui, g[1], "Minimize and maximize buttons", "", c.gnome_buttons);
                c.gnome_hot_corner = sw(ui, g[2], "Hot corner", "Touch the top-left corner to open the overview", c.gnome_hot_corner);
                c.gnome_center_clock = sw(ui, g[3], "Center the clock", "", c.gnome_center_clock);
            }
            Fam::Win10 if th.stock => {}
            Fam::Win10 => {
                f.head(ui, if th.eleven { "Windows 11 taskbar" } else { "Windows 10 taskbar" });
                if th.eleven {
                    let g = f.group(ui, &[40.; 3]);
                    c.w10_search = sw(ui, g[0], "Search box", "", c.w10_search);
                    c.w10_transparent = sw(ui, g[1], "Transparency effects", "", c.w10_transparent);
                    c.clock_date = sw(ui, g[2], "Show date under the clock", "", c.clock_date);
                    return;
                }
                let g = f.group(ui, &[40.; 5]);
                c.w10_search = sw(ui, g[0], "Search box", "", c.w10_search);
                c.w10_transparent = sw(ui, g[1], "Transparency effects", "", c.w10_transparent);
                c.w10_accent_bar = sw(ui, g[2], "Accent color on taskbar and Start", "", c.w10_accent_bar);
                c.w10_labels = sw(ui, g[3], "Show labels on open windows", "", c.w10_labels);
                c.clock_date = sw(ui, g[4], "Show date under the clock", "", c.clock_date);
            }
            Fam::Win7 => {
                f.head(ui, "Aero glass");
                let g = f.group(ui, &[58., 54., 38., 38., 38.]);
                lab(ui, g[0], "Window color", "");
                for (i, a) in crate::theme::AERO.iter().enumerate() {
                    let b = r(g[0].right() - (8 - i) as f32 * 33. + 5., g[0].cy() - 14., 28., 28.);
                    ui.c.rr_grad(b, 3., rgb(a.1).mix(Col::WHITE, 0.45), rgb(a.1), false);
                    ui.c.stroke(b, 3., if c.w7_glass == i { 2.4 } else { 1. }, if c.w7_glass == i { th.text } else { Col::BLACK.a(0.35) });
                    if ui.click(hid(a.0, 45), b).clicked {
                        c.w7_glass = i
                    }
                }
                lab(ui, g[1], "Color intensity", "");
                pct(ui, "w7s", g[1], &mut c.w7_strength);
                c.w7_labels = sw(ui, g[2], "Show labels on open windows", "", c.w7_labels);
                c.w7_small = sw(ui, g[3], "Use small icons", "", c.w7_small);
                c.clock_date = sw(ui, g[4], "Show date under the clock", "", c.clock_date);
            }
        }
    }
    fn plugins(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Plugins are small scripts made by the community. They run in a sandbox: no files, no network and no other programs, beyond what each one lists here.");
        let list = ui.cx.sys.plugins.clone();
        f.head(ui, "Installed");
        if list.is_empty() {
            let g = f.group(ui, &[44.])[0];
            lab(ui, g, "No plugins yet", "");
        }
        for p in &list {
            let d = wrap(&p.description, F(12., REG), f.w - 150., 2);
            let extra = p.error.is_some() as u8 as f32 * 17.;
            let g = f.group(ui, &[60. + d.len() as f32 * 16. + extra])[0];
            let t = r(g.x, g.y + 13., 36., 36.);
            ui.c.rr_grad(t, 9f32.min(th.ctl_r), rgb(0xffb84a), rgb(0xf0802a), false);
            ui.c.sym_w(if p.icon.is_empty() { "puzzle" } else { &p.icon }, t.cx(), t.cy(), 21., Col::WHITE, 2.);
            ui.c.text(r(g.x + 48., g.y + 10., g.w - 110., 18.), &p.name, F(13.5, SEMI), th.text, Al::L);
            for (i, l) in d.iter().enumerate() {
                ui.c.text(r(g.x + 48., g.y + 29. + i as f32 * 16., g.w - 110., 16.), l, F(12., REG), th.text2, Al::L);
            }
            let y = g.y + 31. + d.len() as f32 * 16.;
            let by = if p.author.is_empty() { p.version.clone() } else { format!("{}  ·  {}", p.author, p.version) };
            let bw = ui.c.text(r(g.x + 48., y, 260., 16.), &by, F(11., REG), th.text3.a(1.3), Al::L);
            let rm = r(g.x + 60. + bw, y, 50., 16.);
            let resp = ui.click(hid(&p.id, 46), rm);
            ui.c.text(rm, "Remove", F(11., MED), th.accent.a(if resp.hover { 1. } else { 0.85 }), Al::L);
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::Alert(format!("Remove “{}”?", p.name), "Its files go to the Recycle Bin.".into(), "Remove".into(), Box::new(Cmd::PluginRemove(p.id.clone())))))
            }
            if let Some(e) = &p.error {
                ui.c.text(r(g.x + 48., y + 17., g.w - 60., 16.), e, F(11.5, REG), rgb(0xe8503a), Al::L);
            }
            let on = c.plugins.contains(&p.id);
            if ui.toggle(hid(&p.id, 47), g.right(), g.cy(), on) {
                if on {
                    c.plugins.retain(|x| x != &p.id)
                } else {
                    // say what it may do before it runs
                    ui.cx.send(Cmd::Show(Popup::Alert(format!("Turn on “{}”?", p.name), crate::plugins::describe(p), "Turn On".into(), Box::new(Cmd::PluginAct(p.id.clone(), "\0enable".into())))))
                }
            }
        }
        if !crate::plat::mac() {
            f.head(ui, "Fun");
            let g = f.group(ui, if c.wobbly { &[46., 46.] } else { &[46.] });
            c.wobbly = sw(ui, g[0], "Wobbly windows", if c.lite { "Lite mode keeps them stiff" } else { "Windows bend like jelly while you drag them" }, c.wobbly);
            // the second row appears on the next frame, not in the one that switched it on
            if let Some(g) = g.get(1) {
                lab(ui, *g, "How wobbly", "");
                ui.slider(hid("wobble", 0), r(g.right() - 220., g.y, 220., 46.), &mut c.wobble);
            }
        }
        f.head(ui, "Add plugins");
        let g = f.group(ui, &[46., 46., 46., 46., 40.]);
        if act(ui, g[2], "Make your own", "Creates a small working plugin and shows its folder", "New Plugin") {
            ui.cx.send(Cmd::PluginNew)
        }
        if act(ui, g[3], "Documentation", "Learn how plugins work, with examples to copy", "Read") {
            ui.cx.send(Cmd::Docs("plugins".into()))
        }
        lab(ui, g[0], "Install from a file", "Choose a plugin .zip someone has shared");
        if ui.button(hid("pinst", 0), r(g[0].right() - 92., g[0].cy() - 12., 92., 24.), "Choose…", false) {
            ui.cx.send(Cmd::PluginInstall)
        }
        lab(ui, g[1], "Plugins folder", "Edit the examples or drop in your own");
        if ui.button(hid("pdir", 0), r(g[1].right() - 92., g[1].cy() - 12., 92., 24.), "Open", false) {
            ui.cx.send(Cmd::PluginFolder)
        }
        lab(ui, g[4], "Reload all plugins", "");
        if ui.button(hid("prel", 0), r(g[4].right() - 92., g[4].cy() - 12., 92., 24.), "Reload", false) {
            ui.cx.send(Cmd::PluginReload)
        }
    }
    /// Every measurement and color the shell draws with.
    fn customize(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        use crate::tweak::*;
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Change how any look is drawn. Your changes sit on top of the theme and any mods, and you can go back at any time.");
        // what the look would be without the person's changes
        let base = crate::theme::Theme::new(&Config { tweak: Default::default(), ..c.clone() });
        let rows: Vec<_> = NUMBERS.iter().filter(|n| base.number(n.0).is_some()).collect();
        f.head(ui, "Shape and glass");
        let g = f.group(ui, &vec![40.; rows.len()]);
        for (q, n) in g.iter().zip(rows) {
            let set = c.tweak.numbers.get(n.0).copied();
            let v = set.unwrap_or_else(|| base.number(n.0).unwrap()).clamp(n.2, n.3);
            lab(ui, *q, n.1, "");
            let sx = if th.fam == Fam::Plasma { q.x + q.w * COL + 12. } else { q.x + q.w * 0.46 };
            let s = r(sx, q.cy() - 12., (q.right() - 84. - sx).max(60.), 24.);
            let mut k = (v - n.2) / (n.3 - n.2);
            if ui.slider(hid(n.0, 80), s, &mut k) {
                c.tweak.numbers.insert(n.0.into(), n.2 + k * (n.3 - n.2));
            }
            let t = if n.3 <= 3. { format!("{:.0}%", v * 100.) } else { format!("{v:.0}") };
            ui.c.text(r(q.right() - 78., q.y, 48., q.h), &t, F(12., REG), th.text2, Al::Rt);
            if set.is_some() && undo(ui, n.0, q) {
                c.tweak.numbers.remove(n.0);
            }
        }
        let (apps, land) = (super::terminal::colors(ui), super::maps::colors(ui));
        for (title, list) in [("Colors", COLORS), ("Terminal and Maps", APP_COLORS)] {
        f.head(ui, title);
        let mut hs = vec![];
        for x in list {
            hs.push(40.);
            if self.mixing.map_or(false, |m| m.0 == x.0) {
                hs.push(112.)
            }
        }
        let g = f.group(ui, &hs);
        let mut k = 0;
        for x in list {
            let q = g[k];
            k += 1;
            let set = c.tweak.colors.get(x.0).copied();
            let now = set.map(|c| Col(c[0], c[1], c[2], c[3])).unwrap_or_else(|| apps.iter().chain(&land).find(|a| a.0 == x.0).map_or_else(|| base.color(x.0), |a| a.1));
            lab(ui, q, x.1, "");
            let b = r(q.right() - 70., q.cy() - 11., 40., 22.);
            ui.c.rr(b, th.ctl_r.min(6.), now.a(1.));
            ui.c.stroke(b, th.ctl_r.min(6.), 1., th.text.a(0.25));
            ui.c.text(r(b.x - 110., q.y, 100., q.h), &to_hex([now.0, now.1, now.2, 255]), F(12., REG), th.text2, Al::Rt);
            let open = self.mixing.filter(|m| m.0 == x.0);
            if set.is_some() && undo(ui, x.0, &q) {
                c.tweak.colors.remove(x.0);
                self.mixing = None
            } else if ui.click(hid(x.0, 82), b.inset(-3.)).clicked {
                self.mixing = if open.is_some() { None } else { Some((x.0, to_hsv(now))) }
            }
            if let Some((_, mut v)) = open {
                let q = g[k];
                k += 1;
                let mut ch = false;
                for (i, n) in ["Hue", "Strength", "Brightness"].iter().enumerate() {
                    let y = q.y + 6. + i as f32 * 33.;
                    ui.c.text(r(q.x + 8., y, 90., 30.), n, F(12., REG), th.text2, Al::L);
                    let s = r(q.x + 100., y + 3., q.w - 140., 24.);
                    // a ribbon showing where the slider leads
                    let steps = 24;
                    for j in 0..steps {
                        let mut u = v;
                        u[i] = j as f32 / (steps - 1) as f32;
                        ui.c.rect(r(s.x + j as f32 * s.w / steps as f32, s.bottom() + 1., s.w / steps as f32 + 0.5, 4.), from_hsv(u))
                    }
                    ch |= ui.slider(hid(n, 83), s, &mut v[i]);
                }
                if ch {
                    self.mixing = Some((x.0, v));
                    let n = from_hsv(v);
                    c.tweak.colors.insert(x.0.into(), [n.0, n.1, n.2, 255]);
                }
            }
        }
        }
        let g = f.group(ui, &[46., 46., 46.]);
        if act(ui, g[0], "Save as a theme mod", "Makes a folder you can zip and share", "Save…") {
            ui.cx.send(Cmd::ModNew(true))
        }
        if act(ui, g[1], "Documentation", "What each setting does", "Read") {
            ui.cx.send(Cmd::Docs("themes".into()))
        }
        if act(ui, g[2], "Undo all changes", "Back to the theme as it comes", "Reset") {
            c.tweak = Default::default();
            self.mixing = None
        }
    }
    fn mods(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Mods restyle the taskbar or Dock, the lock screen and the whole theme. They can only draw: they never see your name, your files, your windows or what you type, and can't reach the internet.");
        let list = ui.cx.mods.list.clone();
        f.head(ui, "Installed");
        if list.is_empty() {
            let g = f.group(ui, &[44.])[0];
            lab(ui, g, "No mods yet", "");
        }
        for p in &list {
            let d = wrap(&p.description, F(12., REG), f.w - 150., 2);
            let e = p.error.as_ref().map(|e| wrap(e, F(11.5, REG), f.w - 80., 3)).unwrap_or_default();
            let g = f.group(ui, &[78. + (d.len() + e.len()) as f32 * 16.])[0];
            let t = r(g.x, g.y + 13., 36., 36.);
            ui.c.rr_grad(t, 9f32.min(th.ctl_r), rgb(0x8b7cf8), rgb(0x4b3fd0), false);
            ui.c.sym_w(if p.bar.is_some() { "dock" } else if p.lock { "lock" } else { "palette" }, t.cx(), t.cy(), 21., Col::WHITE, 2.);
            ui.c.text(r(g.x + 48., g.y + 10., g.w - 110., 18.), &p.name, F(13.5, SEMI), th.text, Al::L);
            for (i, l) in d.iter().enumerate() {
                ui.c.text(r(g.x + 48., g.y + 29. + i as f32 * 16., g.w - 110., 16.), l, F(12., REG), th.text2, Al::L);
            }
            let y = g.y + 31. + d.len() as f32 * 16.;
            ui.c.text(r(g.x + 48., y, g.w - 110., 16.), &p.parts(), F(11., MED), th.text2, Al::L);
            let y = y + 17.;
            let by = if p.author.is_empty() { p.version.clone() } else { format!("{}  ·  {}", p.author, p.version) };
            let bw = ui.c.text(r(g.x + 48., y, 260., 16.), &by, F(11., REG), th.text3.a(1.3), Al::L);
            let rm = r(g.x + 60. + bw, y, 50., 16.);
            let resp = ui.click(hid(&p.id, 86), rm);
            ui.c.text(rm, "Remove", F(11., MED), th.accent.a(if resp.hover { 1. } else { 0.85 }), Al::L);
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::Alert(format!("Remove “{}”?", p.name), format!("Its files go to the {}.", th.app_name("trash")), "Remove".into(), Box::new(Cmd::ModRemove(p.id.clone())))))
            }
            for (i, l) in e.iter().enumerate() {
                ui.c.text(r(g.x + 48., y + 17. + i as f32 * 16., g.w - 60., 16.), l, F(11.5, REG), rgb(0xe8503a), Al::L);
            }
            let on = c.mods.contains(&p.id);
            if ui.toggle(hid(&p.id, 87), g.right(), g.y + 32., on) {
                c.mods.retain(|x| x != &p.id);
                if !on {
                    // switched on last, so it wins over the others
                    c.mods.push(p.id.clone())
                }
            }
        }
        if list.iter().filter(|p| c.mods.contains(&p.id) && p.bar.is_some()).count() > 1 {
            let g = f.group(ui, &[40.])[0];
            lab(ui, g, "Two mods draw a taskbar. The one you turned on last is used.", "");
        }
        f.head(ui, "Add mods");
        let g = f.group(ui, &[46., 46., 46., 46., 46.]);
        if act(ui, g[0], "Install from a file", "Choose a mod .zip someone has shared", "Choose…") {
            ui.cx.send(Cmd::ModInstall)
        }
        if act(ui, g[1], "Make your own", "Creates a working taskbar and lock screen to change", "New Mod") {
            ui.cx.send(Cmd::ModNew(false))
        }
        if act(ui, g[2], "Documentation", "Step-by-step guides and every drawing command", "Read") {
            ui.cx.send(Cmd::Docs("start".into()))
        }
        if act(ui, g[3], "Mods folder", "Edit the examples or drop in your own", "Open") {
            ui.cx.send(Cmd::ModFolder)
        }
        if act(ui, g[4], "Reload all mods", "After editing their files", "Reload") {
            ui.cx.send(Cmd::ModReload)
        }
    }
    fn hero(&self, ui: &mut Ui, f: &mut Form, text: &str) {
        let th = ui.cx.th.clone();
        let (n, s, c) = PANES[self.pane];
        if th.fam != Fam::Mac {
            f.y += ui.c.para(r(f.x, f.y, f.w, 18.), text, F(13., REG), th.text2, 18., 4, if th.fam == Fam::Gnome { Al::C } else { Al::L }) + 14.;
            return;
        }
        let h = 64. + 16. * wrap(text, F(11.5, REG), f.w - 60., 4).len() as f32 + 24.;
        let q = f.group(ui, &[h])[0];
        let t = R::center(q.cx(), q.y + 32., 42., 42.);
        ui.c.rr_grad(t, 10.5, rgb(c).mix(Col::WHITE, 0.20), rgb(c), false);
        if s == "wifi" { super::menubar::wifi(ui.c, t.cx(), t.cy() + 8., 1.4, 3, Col::WHITE) } else { ui.c.sym_w(s, t.cx(), t.cy(), 26., Col::WHITE, 2.) }
        ui.c.text(r(q.x, q.y + 58., q.w, 20.), n, F(15., BOLD), th.text, Al::C);
        ui.c.para(r(q.x + 18., q.y + 78., q.w - 36., 16.), text, F(11.5, REG), th.text2, 16., 4, Al::C);
    }
    fn pane_body(&mut self, ui: &mut Ui, f: &mut Form) {
        if !self.search.is_empty() && self.found(ui, f) {
            return;
        }
        self.page(ui, f);
        // one look at Windows' settings is enough to know which ones it has
        if !ui.cx.sys.perf.read && !std::mem::replace(&mut self.asked, true) {
            ui.cx.send(Cmd::PerfRead)
        }
        self.from_windows(ui, f, PANES[self.pane].0)
    }
    fn page(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        let mut c = ui.cx.cfg.clone();
        match PANES[self.pane].0 {
            "Themes" => {
                let n = Look::ALL.len().div_ceil(3).max(3) as f32;
                let h = ((f.w - 24. - (n - 1.) * 18.) / n).min(150.) * 0.6 * 3. + 42. * 3. + 14.;
                let g = f.group(ui, &[h])[0];
                if let Some(l) = super::setup::theme_grid(ui, r(g.x, g.y + 8., g.w, h - 8.), Some(c.look)) {
                    c.look = l;
                    c.wallpaper = None;
                }
                self.style_options(ui, f, &mut c);
                f.head(ui, "Make it yours");
                let g = f.group(ui, &[46., 46., 46., 46.]);
                if act(ui, g[0], "Customize", "Corners, glass, colors, sizes and shadows", "Open") {
                    self.show("Customize")
                }
                if act(ui, g[1], "Mods", "Themes, taskbars and lock screens by other people", "Open") {
                    self.show("Mods")
                }
                if act(ui, g[2], "Documentation", "How to make a theme, taskbar or lock screen", "Read") {
                    ui.cx.send(Cmd::Docs("themes".into()))
                }
                if act(ui, g[3], "Run setup again", "Walk through the welcome screens from the start", "Start…") {
                    ui.cx.send(Cmd::SetupAgain)
                }
            }
            "Plugins" => self.plugins(ui, f, &mut c),
            "Performance" => self.performance(ui, f, &mut c),
            "Wayfarer" => self.wayfarer(ui, f, &mut c),
            "Customize" => self.customize(ui, f, &mut c),
            "Mods" => self.mods(ui, f, &mut c),
            "Appearance" => {
                let g = f.group(ui, &[84., 40.]);
                lab(ui, r(g[0].x, g[0].y, 180., 84.), if th.fam == Fam::Mac { "Appearance" } else { "Mode" }, "");
                for (i, (n, m)) in [("Auto", Mode::Auto), ("Light", Mode::Light), ("Dark", Mode::Dark)].into_iter().enumerate() {
                    let b = r(g[0].right() - (3 - i) as f32 * 82. + 8., g[0].y + 11., 68., 44.);
                    let look = c.look;
                    let (l, d) = (wall_thumb(ui.cx, look, false), wall_thumb(ui.cx, look, true));
                    ui.c.cover(if m == Mode::Dark { &d } else { &l }, b, 6.);
                    if m == Mode::Auto {
                        ui.c.push(r(b.cx(), b.y, b.w / 2., b.h), 1.);
                        ui.c.cover(&d, b, 6.);
                        ui.c.pop();
                    }
                    let wc = |d: bool| if d { rgb(0x2a2a2c) } else { Col::WHITE };
                    ui.c.rr(r(b.x + 14., b.y + 12., 40., 26.), 3., wc(m == Mode::Dark));
                    let on = c.mode == m;
                    if on {
                        ui.c.stroke(b.inset(-2.5), 8.5, 2.5, th.accent)
                    }
                    ui.c.text(r(b.x, b.bottom() + 5., b.w, 16.), n, F(11.5, if on { SEMI } else { REG }), th.text, Al::C);
                    if ui.click(hid(n, 5), b).clicked {
                        c.mode = m
                    }
                }
                lab(ui, g[1], "Accent color", "");
                for (i, a) in ACCENTS.iter().enumerate() {
                    let x = g[1].right() - 11. - (7 - i) as f32 * 25.;
                    ui.c.circle(x, g[1].cy(), 8.5, if i == 0 { crate::theme::Theme::new(&Config { accent: 0, ..c.clone() }).accent } else { rgb(if th.dark { a.2 } else { a.1 }) });
                    if c.accent == i {
                        ui.c.circle(x, g[1].cy(), 3.2, Col::WHITE)
                    }
                    if ui.click(hid(a.0, 6), R::center(x, g[1].cy(), 23., 23.)).clicked {
                        c.accent = i
                    }
                }
                if c.look == Look::GoldenGate {
                    f.head(ui, "Liquid Glass");
                    let g = f.group(ui, &[58.])[0];
                    ui.c.text(r(g.x, g.y, 60., g.h), "Clear", F(12., REG), th.text2, Al::L);
                    ui.c.text(r(g.right() - 60., g.y, 60., g.h), "Tinted", F(12., REG), th.text2, Al::Rt);
                    ui.slider(hid("glass", 0), r(g.x + 64., g.y + 14., g.w - 128., 30.), &mut c.glass);
                }
                if th.fam == Fam::Mac {
                f.head(ui, "Icons");
                let g = f.group(ui, &[88.])[0];
                for (i, (n, s)) in [("Default", IconStyle::Default), ("Dark", IconStyle::Dark), ("Clear", IconStyle::Clear), ("Tinted", IconStyle::Tinted)].into_iter().enumerate() {
                    let b = r(g.x + i as f32 * g.w / 4., g.y + 8., g.w / 4., 74.);
                    let on = c.icon_style == s;
                    if on {
                        ui.c.rr(b.inset(2.), 9., th.sel_dim)
                    }
                    let dk = th.dark;
                    for (k, a) in ["finder", "settings"].iter().enumerate() {
                        ui.cx.icons.app(ui.c, a, "", "", R::center(b.cx() + (k as f32 - 0.5) * 44., b.y + 28., 44., 44.), 1., s, dk);
                    }
                    ui.c.text(r(b.x, b.y + 52., b.w, 16.), n, F(11.5, if on { SEMI } else { REG }), th.text, Al::C);
                    if ui.click(hid(n, 7), b).clicked {
                        c.icon_style = s
                    }
                }
                }
                let g = f.group(ui, &[46.])[0];
                c.reduce_motion = sw(ui, g, "Reduce motion", if th.fam == Fam::Mac { "Turns off magnification easing, bounces and the genie effect" } else { "Turns off sliding, fading and window effects" }, c.reduce_motion);
            }
            "Wallpaper" => {
                self.live(ui, f, &mut c);
                f.head(ui, if th.fam == Fam::Mac { "Dynamic Wallpapers" } else { "Choose a picture" });
                let cols = 3;
                let tw = (f.w - 24. - 2. * 12.) / 3.;
                let rh = tw * 0.62 + 30.;
                let n = Look::ALL.len() * 2;
                let g = f.group(ui, &[(n as f32 / cols as f32).ceil() * rh + 10.])[0];
                for i in 0..n {
                    let (l, d) = (Look::ALL[i / 2], i % 2 == 1);
                    let b = r(g.x + (i % cols) as f32 * (tw + 12.), g.y + 12. + (i / cols) as f32 * rh, tw, tw * 0.62);
                    let p = wall_thumb(ui.cx, l, d);
                    ui.c.cover(&p, b, 9.);
                    let k = format!("{:?}:{}", l, if d { "dark" } else { "light" });
                    let on = c.wallpaper.as_deref() == Some(&k) || (c.wallpaper.is_none() && c.look == l && th.dark == d);
                    if on {
                        ui.c.stroke(b.inset(-3.), 11.5, 2.5, th.accent)
                    }
                    ui.c.text(r(b.x, b.bottom() + 4., b.w, 17.), &format!("{} {}", l.name(), if d { "Dark" } else { "Light" }), F(11.5, if on { SEMI } else { REG }), th.text, Al::C);
                    if ui.click(hid(&k, 8), b).clicked {
                        c.wallpaper = Some(k)
                    }
                }
                let g = f.group(ui, &[44., 44.]);
                if sw(ui, g[0], "Match theme and appearance", "Changes with the theme and with light or dark mode", c.wallpaper.is_none()) {
                    c.wallpaper = None
                } else if c.wallpaper.is_none() {
                    c.wallpaper = Some(format!("{:?}:{}", c.look, if th.dark { "dark" } else { "light" }))
                }
                lab(ui, g[1], "Your photo", "JPEG, PNG, WebP, BMP or HEIC, including dynamic HEIC");
                if ui.button(hid("pick", 0), r(g[1].right() - 92., g[1].cy() - 12., 92., 24.), "Choose…", false) {
                    ui.cx.send(Cmd::PickWallpaper)
                }
            }
            "Desktop & Dock" => {
                if th.fam.panel() {
                    self.style_options(ui, f, &mut c)
                } else {
                f.head(ui, if th.fam == Fam::Gnome { "Dash" } else { "Dock" });
                if th.fam == Fam::Gnome {
                    let g = f.group(ui, &[54., 46., 38., 38.]);
                    lab(ui, g[0], "Icon size", "");
                    let mut v = (c.dock_size - 32.) / 64.;
                    if ui.slider(hid("dsz", 0), r(g[0].right() - 220., g[0].y, 220., g[0].h), &mut v) {
                        c.dock_size = 32. + v * 64.
                    }
                    c.gnome_dash = sw(ui, g[1], "Always show the dash", "Otherwise it appears in the overview", c.gnome_dash);
                    c.gnome_buttons = sw(ui, g[2], "Minimize and maximize buttons", "", c.gnome_buttons);
                    c.gnome_hot_corner = sw(ui, g[3], "Hot corner", "", c.gnome_hot_corner);
                } else {
                let g = f.group(ui, &[54., 38., 54., 38., 38., 38., 38., 38., 38.]);
                lab(ui, g[0], "Size", "");
                let mut v = (c.dock_size - 32.) / 64.;
                if ui.slider(hid("dsz", 0), r(g[0].right() - 220., g[0].y, 220., 54.), &mut v) {
                    c.dock_size = 32. + v * 64.
                }
                c.dock_mag = sw(ui, g[1], "Magnification", "", c.dock_mag);
                lab(ui, g[2], "Magnified size", "");
                let mut v = (c.dock_mag_size - 48.) / 80.;
                if ui.slider(hid("dmg", 0), r(g[2].right() - 220., g[2].y, 220., 54.), &mut v) {
                    c.dock_mag_size = 48. + v * 80.
                }
                lab(ui, g[3], "Position on screen", "");
                let dp = c.dock_pos;
                let n = |p: DockPos| match p { DockPos::Bottom => "Bottom", DockPos::Left => "Left", DockPos::Right => "Right" };
                ui.picker(hid("dpos", 0), g[3].right(), g[3].cy(), n(dp), || vec![
                    Item::set("Left", |c| c.dock_pos = DockPos::Left).on(dp == DockPos::Left),
                    Item::set("Bottom", |c| c.dock_pos = DockPos::Bottom).on(dp == DockPos::Bottom),
                    Item::set("Right", |c| c.dock_pos = DockPos::Right).on(dp == DockPos::Right),
                ]);
                lab(ui, g[4], "Minimize windows using", "");
                let gn = c.minimize_effect_genie;
                ui.picker(hid("meff", 0), g[4].right(), g[4].cy(), if gn { "Genie Effect" } else { "Scale Effect" }, || vec![
                    Item::set("Genie Effect", |c| c.minimize_effect_genie = true).on(gn),
                    Item::set("Scale Effect", |c| c.minimize_effect_genie = false).on(!gn),
                ]);
                c.dock_autohide = sw(ui, g[5], "Automatically hide and show the Dock", "", c.dock_autohide);
                c.dock_bounce = sw(ui, g[6], "Animate opening applications", "", c.dock_bounce);
                c.dock_indicators = sw(ui, g[7], "Show indicators for open applications", "", c.dock_indicators);
                c.dock_recents = sw(ui, g[8], "Show open apps that aren't pinned", "", c.dock_recents);
                }
                }
                self.takeover(ui, f, &mut c);
                if crate::plat::mac() {
                    f.head(ui, "This Mac");
                    let g = f.group(ui, &[46.; 5]);
                    c.mac_hide_dock = sw(ui, g[0], "Hide the Mac's own Dock", "It comes back when Simple Shell quits", c.mac_hide_dock);
                    c.mac_app_menus = sw(ui, g[1], "Show the front app's menus", "Needs Accessibility permission", c.mac_app_menus);
                    c.mac_keep_clear = sw(ui, g[2], "Keep filled windows clear of the shell", "Shortens windows that would sit under the Dock or taskbar", c.mac_keep_clear);
                    c.own_desktop = sw(ui, g[3], "Use Simple Shell's desktop", "Draws the wallpaper, icons and desktop menu itself", c.own_desktop);
                    c.hide_desktop_icons = sw(ui, g[4], "Hide desktop icons", "Leaves the desktop clear; the files stay in Desktop", c.hide_desktop_icons);
                    ui.cx.cfg = c;
                    return;
                }
                f.head(ui, "Windows");
                let g = f.group(ui, &[46.; 6]);
                c.mac_titlebars = sw(ui, g[0], "Restyle window title bars", "For apps that use the standard Windows title bar", c.mac_titlebars);
                c.skin_menus = sw(ui, g[1], "Restyle Windows menus", "Right-click and drop-down menus take on this theme", c.skin_menus);
                lab(ui, g[2], "Classic menus in File Explorer", "Lets Explorer's right-click menu be restyled. Applies at next sign-in");
                for (i, t) in ["Turn Off", "Turn On"].iter().enumerate() {
                    if ui.button(hid(t, 44), r(g[2].right() - 154. + i as f32 * 79., g[2].cy() - 12., 75., 24.), t, false) {
                        ui.cx.send(Cmd::ClassicMenus(i == 1))
                    }
                }
                c.own_desktop = sw(ui, g[3], "Use Simple Shell's desktop", "Draws the icons and the desktop menu itself", c.own_desktop);
                c.hide_desktop_icons = sw(ui, g[4], "Hide desktop icons", "Leaves the desktop clear; the files stay in Desktop", c.hide_desktop_icons);
                c.pause_in_games = sw(ui, g[5], "Step aside in full-screen apps", "Hides the shell and stops effects during games and video", c.pause_in_games);
            }
            "Control Center" => {
                let mac = th.fam == Fam::Mac;
                f.head(ui, if mac { "Menu Bar" } else { "Icons" });
                let g = f.group(ui, if mac { &[38., 38., 38., 38., 46.] } else { &[38.; 4] });
                c.show_wifi = sw(ui, g[0], "Wi-Fi and network", "", c.show_wifi);
                c.show_sound = sw(ui, g[1], "Sound", "", c.show_sound);
                c.show_search = sw(ui, g[2], if mac { "Spotlight" } else { "Search" }, "", c.show_search);
                c.battery_percent = sw(ui, g[3], "Battery percentage", "", c.battery_percent);
                if mac { c.menubar_background = sw(ui, g[4], "Show menu bar background", "Adds a tinted strip behind the menu bar on glass themes", c.menubar_background) }
                f.head(ui, "Clock");
                let g = f.group(ui, &[38., 38., 38.]);
                c.clock_date = sw(ui, g[0], "Show date", "", c.clock_date);
                c.clock_24h = sw(ui, g[1], "24-hour time", "", c.clock_24h);
                c.clock_seconds = sw(ui, g[2], "Display the time with seconds", "", c.clock_seconds);
            }
            "General" => {
                let h = ui.cx.sys.host.clone();
                f.head(ui, "About");
                let g = f.group(ui, &[34.; 6]);
                for (q, (a, b)) in g.iter().zip([("Name", &super::window::pc_name(ui.cx)), ("Processor", &h.cpu), ("Memory", &h.ram), ("Display", &h.screen), (if crate::plat::mac() { "macOS" } else { "Windows" }, &h.os), ("Shell", &format!("Simple Shell {}", crate::update::pretty(crate::update::VERSION)))]) {
                    lab(ui, *q, a, "");
                    val(ui, *q, b)
                }
                f.head(ui, "Storage");
                let d = ui.cx.sys.drives.clone();
                let hs = vec![56.; d.len().max(1)];
                let g = f.group(ui, &hs);
                for (q, d) in g.iter().zip(&d) {
                    let used = 1. - d.free as f32 / d.total.max(1) as f32;
                    ui.c.text(r(q.x, q.y + 8., q.w, 17.), &format!("{} ({})", d.name, d.root.trim_end_matches('\\')), F(13., REG), th.text, Al::L);
                    ui.c.text(r(q.x, q.y + 8., q.w, 17.), &format!("{} available of {}", crate::plat::size_str(d.free), crate::plat::size_str(d.total)), F(12., REG), th.text2, Al::Rt);
                    let b = r(q.x, q.y + 32., q.w, 10.);
                    ui.c.rr(b, 4., th.ctl);
                    ui.c.rr(r(b.x, b.y, (b.w * used).max(6.), 10.), 4., if used > 0.9 { rgb(0xff3b30) } else { th.accent });
                }
                f.head(ui, "Startup");
                let g = f.group(ui, &[46., 40., 46., 46.]);
                if act(ui, g[3], "Run setup again", "Choose your name, look and options from the start. Nothing is deleted.", "Start…") {
                    ui.cx.send(Cmd::SetupAgain)
                }
                c.launch_at_login = sw(ui, g[0], "Open Simple Shell at login", "Starts for your account only", c.launch_at_login);
                lab(ui, g[1], "Software Update", "");
                if ui.button(hid("gupd", 0), r(g[1].right() - 92., g[1].cy() - 12., 92., 24.), "Open", false) {
                    self.show("Software Update")
                }
                lab(ui, g[2], &crate::plat::os("Return to the Windows desktop"), if crate::plat::mac() { "Brings back the Dock and menu bar" } else { "Restores the taskbar, wallpaper and work area" });
                if ui.button(hid("quit", 0), r(g[2].right() - 70., g[2].cy() - 12., 70., 24.), "Quit", false) {
                    ui.cx.send(Cmd::QuitShell)
                }
            }
            "Wi-Fi" => {
                self.hero(ui, f, "Set up Wi-Fi to wirelessly connect your PC to the internet. Turn on Wi-Fi, then choose a network to join.");
                match ui.cx.sys.wifi.clone() {
                    Some(w) => {
                        let g = f.group(ui, &[40.])[0];
                        let on = sw(ui, g, "Wi-Fi", "", w.on);
                        if on != w.on {
                            ui.cx.sys.wifi.as_mut().unwrap().on = on;
                            ui.cx.send(Cmd::Wifi(on))
                        }
                        if w.on && !w.nets.is_empty() {
                            f.head(ui, "Networks");
                            let hs = vec![38.; w.nets.len().min(14)];
                            let g = f.group(ui, &hs);
                            for (q, n) in g.iter().zip(&w.nets) {
                                lab(ui, *q, &format!("      {}", n.ssid), "");
                                if n.connected {
                                    ui.c.sym_w("check", q.x + 7., q.cy(), 14., th.accent, 3.)
                                }
                                super::menubar::wifi(ui.c, q.right() - 10., q.cy() + 5., 0.9, n.bars, th.text2);
                                if n.secure {
                                    ui.c.sym_w("lock", q.right() - 34., q.cy(), 12., th.text2, 2.4)
                                }
                                if ui.click(hid(&n.ssid, 9), *q).clicked {
                                    ui.cx.send(Cmd::Uri("ms-availablenetworks:".into()))
                                }
                            }
                        }
                    }
                    None => {
                        let g = f.group(ui, &[40.])[0];
                        lab(ui, g, "No Wi-Fi hardware was found", "");
                    }
                }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Advanced", "", "ms-settings:network-wifi");
            }
            "Bluetooth" => {
                self.hero(ui, f, "Connect to accessories you can use for activities such as streaming music, typing, and gaming.");
                let g = f.group(ui, &[40., 40.]);
                match ui.cx.sys.bluetooth {
                    Some(b) => {
                        let n = sw(ui, g[0], "Bluetooth", "", b);
                        if n != b {
                            ui.cx.sys.bluetooth = Some(n);
                            ui.cx.send(Cmd::Bluetooth(n))
                        }
                    }
                    None => lab(ui, g[0], "No Bluetooth hardware was found", ""),
                }
                win_link(ui, g[1], "Devices", "", "ms-settings:bluetooth");
            }
            "Network" => {
                self.hero(ui, f, "See connection status and manage network services.");
                let g = f.group(ui, &[40., 40., 40.]);
                lab(ui, g[0], "Status", "");
                let on = ui.cx.sys.online;
                val(ui, g[0], if on { "Connected" } else { "Not Connected" });
                win_link(ui, g[1], "VPN", "", "ms-settings:network-vpn");
                win_link(ui, g[2], "Network details", "", "ms-settings:network-status");
            }
            "Battery" => {
                let g = f.group(ui, &[40., 40.]);
                match ui.cx.sys.battery {
                    Some((p, ch)) => {
                        lab(ui, g[0], "Battery level", "");
                        val(ui, g[0], &format!("{p}%{}", if ch { ", power adapter connected" } else { "" }))
                    }
                    None => {
                        lab(ui, g[0], "Power source", "");
                        val(ui, g[0], "Power Adapter")
                    }
                }
                win_link(ui, g[1], "Power mode and sleep", "", "ms-settings:powersleep");
            }
            "Displays" => {
                let g = f.group(ui, &[40., 54., 40., 40.]);
                lab(ui, g[0], "Main display", "");
                let s = ui.cx.sys.host.screen.clone();
                val(ui, g[0], &s);
                lab(ui, g[1], "Brightness", "");
                match ui.cx.sys.brightness {
                    Some(mut v) => {
                        if ui.slider(hid("dbr", 0), r(g[1].right() - 240., g[1].y, 240., 54.), &mut v) {
                            ui.cx.sys.brightness = Some(v);
                            ui.cx.send(Cmd::Brightness(v))
                        }
                    }
                    None => val(ui, g[1], "Not adjustable on this display"),
                }
                win_link(ui, g[2], "Resolution and scaling", "", "ms-settings:display");
                win_link(ui, g[3], if th.fam == Fam::Mac { "Night Shift" } else { "Night light" }, "", "ms-settings:nightlight");
            }
            "Sound" => {
                f.head(ui, "Output");
                let s = ui.cx.sys.clone();
                let g = f.group(ui, &[54., 40.]);
                lab(ui, g[0], "Output volume", "");
                let mut v = s.volume;
                if ui.slider(hid("svol", 0), r(g[0].right() - 240., g[0].y, 240., 54.), &mut v) {
                    ui.cx.sys.volume = v;
                    ui.cx.send(Cmd::Volume(v))
                }
                let m = sw(ui, g[1], "Mute", "", s.muted);
                if m != s.muted {
                    ui.cx.sys.muted = m;
                    ui.cx.send(Cmd::Mute(m))
                }
                if !s.outputs.is_empty() {
                    f.head(ui, "Output Device");
                    let hs = vec![38.; s.outputs.len()];
                    let g = f.group(ui, &hs);
                    for (q, (id, n, on)) in g.iter().zip(&s.outputs) {
                        ui.c.sym("speaker", q.x + 9., q.cy(), 16., th.text2);
                        ui.c.text(r(q.x + 28., q.y, q.w - 60., q.h), n, F(13., REG), th.text, Al::L);
                        if *on {
                            ui.c.sym_w("check", q.right() - 8., q.cy(), 15., th.accent, 3.)
                        }
                        if ui.click(hid(id, 10), *q).clicked {
                            ui.cx.send(Cmd::Output(id.clone()))
                        }
                    }
                }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Input and effects", "", "ms-settings:sound");
            }
            "Notifications" => {
                self.hero(ui, f, &crate::plat::os(if th.fam == Fam::Mac { "Notification Center collects notifications from your Windows apps. Click the clock in the menu bar to open it." } else { "Notifications from your Windows apps collect here. Click the clock or the tray to see them." }));
                if crate::plat::mac() {
                    let g = f.group(ui, &[46.])[0];
                    win_link(ui, g, "Notification settings", "macOS keeps other apps' notifications to itself", "ms-settings:notifications");
                    ui.cx.cfg = c;
                    return;
                }
                let g = f.group(ui, &[46., 40.]);
                let ok = ui.cx.sys.notes_ok;
                win_link(ui, g[0], "Notification access", if ok { "Allowed" } else { "Simple Shell can't read notifications yet" }, "ms-settings:privacy-notifications");
                win_link(ui, g[1], "Per-app settings", "", "ms-settings:notifications");
            }
            "Focus" => {
                self.hero(ui, f, if th.fam == Fam::Mac { "Focus shows a moon in the menu bar and holds back Notification Center updates." } else { "Holds back pop-up notifications until you turn it off." });
                let g = f.group(ui, &[40., 40.]);
                c.focus = sw(ui, g[0], "Focus", "", c.focus);
                if !crate::plat::mac() {
                    f.head(ui, "Silent mode");
                    let g = f.group(ui, &[58.])[0];
                    c.silent = sw(ui, g, "Silent mode", "No pop-ups or pings. Music, games and calls stay on", c.silent);
                    f.y += ui.c.para(r(f.x, f.y, f.w, 17.), "Notifications still collect in the background, and Simple Shell Defender can still warn you. Sounds that an app plays itself, like a chat app's own ping, are part of that app's audio and stay.", F(12., REG), th.text2, 17., 4, Al::L) + 12.;
                }
                win_link(ui, g[1], &crate::plat::os("Windows Do Not Disturb"), "", "ms-settings:quiethours");
            }
            "Finder" => {
                let mac = th.fam == Fam::Mac;
                let g = f.group(ui, if mac { &[38., 38., 54., 38.] } else { &[38., 38., 54.] });
                let a = f.group(ui, &[46.])[0];
                c.archives_own = sw(ui, a, "Open archives here", "ZIP, 7z, RAR and TAR open with Simple Shell's archiver", c.archives_own);
                c.finder_extensions = sw(ui, g[0], "Show all filename extensions", "", c.finder_extensions);
                c.finder_hidden = sw(ui, g[1], "Show hidden files", "", c.finder_hidden);
                if mac {
                    c.finder_pathbar = sw(ui, g[3], "Show path bar", "", c.finder_pathbar)
                }
                lab(ui, g[2], "Icon size", "");
                let mut v = (c.finder_icon_size - 40.) / 88.;
                if ui.slider(hid("fis", 0), r(g[2].right() - 220., g[2].y, 220., 54.), &mut v) {
                    c.finder_icon_size = 40. + v * 88.
                }
            }
            "Keyboard" => {
                f.head(ui, "Shortcuts");
                let g = f.group(ui, &[46.])[0];
                c.mac_shortcuts = sw(ui, g, "Shell shortcuts", &crate::plat::os("Handles the keys below instead of Windows"), c.mac_shortcuts);
                if !crate::plat::mac() {
                let g = f.group(ui, &[46.])[0];
                c.sysmon_hotkey = sw(ui, g, "System Monitor on Ctrl+Shift+Esc", "Opens in place of Task Manager", c.sysmon_hotkey);
                }
                let mut k = vec![(if th.fam == Fam::Mac { "Spotlight" } else { "Search" }, "⊞ Space"), (th.app_name("apps"), "⊞"), ("Switch apps", "Alt Tab"), ("Window overview", "⊞ Tab"), ("Quit Simple Shell", "Ctrl Alt Shift F12")];
                if crate::plat::mac() {
                    k = vec![(if th.fam == Fam::Mac { "Spotlight" } else { "Search" }, "⌥ Space"), (th.app_name("apps"), "⌃⌥ Space"), ("Quit Simple Shell", "⌃⌥⇧ F12")]
                }
                if th.fam == Fam::Mac && k.len() > 4 { k.insert(4, ("Quick Look", "Space")) }
                let g = f.group(ui, &vec![32.; k.len()]);
                for (q, (a, b)) in g.iter().zip(k) {
                    lab(ui, *q, a, "");
                    val(ui, *q, b)
                }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Keyboard and languages", "", "ms-settings:regionlanguage");
            }
            "Lock Screen" => {
                f.head(ui, "When you sign in");
                let g = f.group(ui, &[46., 46., 46., 46., 40.]);
                c.launch_at_login = sw(ui, g[0], "Open Simple Shell when I sign in", "Starts for your account only", c.launch_at_login);
                c.boot_screen = sw(ui, g[1], "Show this style's startup screen", &crate::plat::os("Appears right after Windows signs you in"), c.boot_screen);
                c.boot_lock = sw(ui, g[2], "Show its lock screen too", &crate::plat::os("Waits for a click or key. It has no password: Windows already checked it"), c.boot_lock);
                if crate::plat::mac() {
                    lab(ui, g[3], "The real lock screen", "Stays with macOS, which checks your password");
                } else {
                lab(ui, g[3], "Start before other apps", "Adds a sign-in task. Windows asks for administrator approval");
                for (i, t) in ["Turn Off", "Turn On"].iter().enumerate() {
                    if ui.button(hid(t, 48), r(g[3].right() - 154. + i as f32 * 79., g[3].cy() - 12., 75., 24.), t, false) {
                        ui.cx.send(Cmd::EarlyStart(i == 1))
                    }
                }
                }
                lab(ui, g[4], "Try it now", "");
                if ui.button(hid("bprev", 0), r(g[4].right() - 92., g[4].cy() - 12., 92., 24.), "Preview", false) {
                    ui.cx.send(Cmd::BootPreview)
                }
                if crate::plat::mac() {
                    ui.cx.cfg = c;
                    return;
                }
                f.head(ui, "Windows' own lock screen");
                let g = f.group(ui, &[46., 40.]);
                let on = sw(ui, g[0], "Use my wallpaper there", "Seen before you sign in. Turn off to get the old picture back", c.lock_image);
                if on != c.lock_image {
                    c.lock_image = on;
                    ui.cx.send(Cmd::LockImage(on))
                }
                win_link(ui, g[1], "Lock screen options", "", "ms-settings:lockscreen");
            }
            "Security" => {
                self.security(ui, f, &mut c)
            }
            "Software Update" => {
                let u = ui.cx.sys.update.clone();
                f.head(ui, "Simple Shell");
                let g = f.group(ui, &[58., 46., 46.]);
                let v = crate::update::pretty(crate::update::VERSION);
                let (t, b) = match &u.state {
                    UpState::Idle => (format!("Version {v}"), if c.update_repo.trim().is_empty() { "Enter a repository below to get updates".into() } else { "Not checked yet".to_string() }),
                    UpState::Checking => (format!("Version {v}"), "Checking for updates…".into()),
                    UpState::Current => (format!("Version {v} is up to date"), format!("Checked {}", u.checked)),
                    UpState::Available => (format!("Version {} is available", crate::update::pretty(&u.version)), format!("You have {v}. Download size {}", crate::plat::size_str(u.size))),
                    UpState::Working => ("Installing…".into(), u.msg.clone()),
                    UpState::Failed(e) => (format!("Version {v}"), e.clone()),
                };
                ui.c.text(r(g[0].x, g[0].cy() - 19., g[0].w - 130., 19.), &t, F(14., SEMI), th.text, Al::L);
                ui.c.text(r(g[0].x, g[0].cy() + 1., g[0].w - 130., 17.), &b, F(12., REG), th.text2, Al::L);
                let have = u.state == UpState::Available;
                let idle = !matches!(u.state, UpState::Checking | UpState::Working) && !c.update_repo.trim().is_empty();
                if ui.button(hid("upd", 0), r(g[0].right() - 120., g[0].cy() - 13., 120., 26.), if have { "Update Now" } else { "Check Now" }, have) && idle {
                    ui.cx.send(if have { Cmd::UpdateInstall } else { Cmd::UpdateCheck })
                }
                c.update_auto = sw(ui, g[1], "Check every 5 minutes", "Asks before it installs anything, and uses almost nothing", c.update_auto);
                lab(ui, g[2], "GitHub repository", "owner/name");
                let q = r(g[2].right() - 230., g[2].cy() - 14., 230., 28.);
                ui.c.rr(q, th.ctl_r.min(7.), th.ctl);
                if ui.field(hid("repo", 0), q, &mut c.update_repo, "owner/name", F(13., REG), true).0 {
                    ui.cx.sys.update.state = UpState::Idle
                }
                f.head(ui, "Experimental builds");
                let g = f.group(ui, &[58.])[0];
                let test = sw(ui, g, "Get experimental builds", if crate::update::testing() { "You have one now. Turn this off to go back to the finished version" } else { "New things first, with new bugs. You can go back at any time" }, c.update_test);
                if test != c.update_test {
                    if test {
                        ui.cx.send(Cmd::Show(Popup::Alert("Switch to experimental builds?".into(), "They have what's still being tested: things can break or look unfinished. Your settings stay, and turning this off brings the finished version back.".into(), "Switch".into(), Box::new(Cmd::Channel(true)))))
                    } else {
                        ui.cx.send(Cmd::Channel(false))
                    }
                }
                if have && !u.notes.is_empty() {
                    f.head(ui, "What's new");
                    let l = wrap(&u.notes, F(12.5, REG), f.w - 30., 14);
                    let g = f.group(ui, &[24. + l.len() as f32 * 18.])[0];
                    for (i, t) in l.iter().enumerate() {
                        ui.c.text(r(g.x, g.y + 12. + i as f32 * 18., g.w, 18.), t, F(12.5, REG), th.text, Al::L);
                    }
                }
                if crate::plat::mac() {
                    f.head(ui, "macOS");
                    let g = f.group(ui, &[46.])[0];
                    win_link(ui, g, "macOS updates", "Installed by macOS itself", "ms-settings:windowsupdate");
                    ui.cx.cfg = c;
                    return;
                }
                f.head(ui, "Windows");
                let n = u.list.len().min(8);
                let mut hs = vec![58.];
                hs.extend(std::iter::repeat(34.).take(n));
                hs.push(40.);
                let g = f.group(ui, &hs);
                let (t, b) = match &u.win {
                    UpState::Idle => ("Windows updates".to_string(), "Looks for updates using Windows Update".to_string()),
                    UpState::Checking => ("Checking for updates…".into(), "This can take a minute".into()),
                    UpState::Current => ("Windows is up to date".into(), if u.reboot { "Restart to finish installing".into() } else { "Checked just now".into() }),
                    UpState::Available => (format!("{} update{} available", u.list.len(), if u.list.len() == 1 { "" } else { "s" }), "Installing asks for administrator approval".into()),
                    UpState::Working => ("Installing updates…".into(), format!("{:.0}%  {}", u.pct * 100., u.msg)),
                    UpState::Failed(e) => ("Windows updates".into(), e.clone()),
                };
                ui.c.text(r(g[0].x, g[0].cy() - 19., g[0].w - 130., 19.), &t, F(14., SEMI), th.text, Al::L);
                ui.c.text(r(g[0].x, g[0].cy() + 1., g[0].w - 130., 17.), &b, F(12., REG), th.text2, Al::L);
                let have = u.win == UpState::Available;
                if ui.button(hid("wupd", 0), r(g[0].right() - 120., g[0].cy() - 13., 120., 26.), if have { "Install Now" } else { "Check Now" }, have) && !matches!(u.win, UpState::Checking | UpState::Working) {
                    ui.cx.send(if have {
                        Cmd::Show(Popup::Alert(format!("Install {} Windows update{}?", u.list.len(), if u.list.len() == 1 { "" } else { "s" }), "Save your work first. Windows will ask for permission, and may need a restart afterwards.".into(), "Install".into(), Box::new(Cmd::WinUpdInstall)))
                    } else {
                        Cmd::WinUpdCheck
                    })
                }
                for (q, t) in g[1..].iter().zip(&u.list) {
                    ui.c.text(r(q.x, q.y, q.w, q.h), t, F(12.5, REG), th.text2, Al::L);
                }
                win_link(ui, g[n + 1], "Update history and options", "", "ms-settings:windowsupdate");
            }
            _ => {
                self.hero(ui, f, &crate::plat::os("Location, camera, microphone and device security are managed by Windows."));
                let mut g = f.group(ui, &[40., 40., 40.]);
                if crate::plat::mac() {
                    win_link(ui, g[0], "Accessibility", "Lets Simple Shell move windows and show app menus", "mac:accessibility");
                    win_link(ui, g[1], "Screen Recording", "Optional. Shows window titles", "mac:screen");
                    win_link(ui, g[2], "Files and folders", "", "mac:files");
                    g = f.group(ui, &[40., 40., 40.]);
                }
                win_link(ui, g[0], "Privacy", "", "ms-settings:privacy");
                win_link(ui, g[1], if crate::plat::mac() { "FileVault and security" } else { "Windows Security" }, "", "windowsdefender:");
                win_link(ui, g[2], "Sign-in options", "", "ms-settings:signinoptions");
            }
        }
        ui.cx.cfg = c;
    }
}
