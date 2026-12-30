//! System Preferences, the way Macs had it until Monterey: a grid of icons, one page at a time.
use super::super::window;
use super::*;

/// The rows of the grid. What isn't named here goes into the last one.
const ROWS: [&[&str]; 4] = [
    &["Appearance", "Wallpaper", "Widgets", "Desktop & Dock", "Control Center", "Themes", "Customize", "Finder", "Lock Screen"],
    &["Notifications", "Focus", "Wi-Fi", "Bluetooth", "Network", "Displays", "Sound", "Battery"],
    &["Keyboard", "Mods", "Plugins", "Wayfarer", "Performance", "Security", "Privacy & Security", "General"],
    // these lived inside no other page yet
    &["Software Update", "Storage", "Date & Time", "Language & Region", "Sharing", "Login Items", "Backup", "About"],
];
/// Names from that time.
fn old_name(n: &'static str) -> &'static str {
    match n {
        "Appearance" => "General",
        "General" => "System",
        "Wallpaper" => "Desktop & Screen Saver",
        "Desktop & Dock" => "Dock",
        "Privacy & Security" => "Privacy",
        "Battery" => "Energy Saver",
        "Lock Screen" => "Login Screen",
        "Focus" => "Do Not Disturb",
        n => n,
    }
}
fn shown(n: &'static str, flat: bool) -> &'static str {
    match n {
        "Battery" | "Focus" | "Privacy & Security" if !flat => n,
        "Desktop & Dock" if !flat => "Dock & Menu Bar",
        n => old_name(n),
    }
}
/// A page's picture: a disc, a plate or a round-cornered tile, as such icons were then.
fn icon(ui: &mut Ui, q: R, i: usize) {
    let th = ui.cx.th.clone();
    let (n, s, c) = PANES[i];
    let c = rgb(match n {
        "Appearance" => 0x5b6f86,
        "Desktop & Dock" | "Lock Screen" => 0x3c4048,
        _ => c,
    });
    let disc = th.flat() && matches!(n, "Wi-Fi" | "Bluetooth" | "Network" | "Wayfarer" | "Performance" | "Security" | "Focus" | "Sound" | "General" | "Software Update" | "Date & Time" | "Language & Region" | "Backup" | "About");
    let k = if disc { q.w / 2. } else if th.flat() { 4.5 } else { q.w * 0.225 };
    ui.c.shadow(q, k, 3., 1.2, Col::BLACK.a(0.34));
    ui.c.rr_grad(q, k, c.mix(Col::WHITE, if th.aqua() { 0.42 } else { 0.24 }), c.mix(Col::BLACK, if th.aqua() { 0.18 } else { 0.02 }), false);
    if th.aqua() {
        // a pane of glass over the top half
        ui.c.push(r(q.x, q.y, q.w, q.h * 0.5), 1.);
        ui.c.rr_grad(q.inset(1.), (k - 1.).max(0.), Col::WHITE.a(0.55), Col::WHITE.a(0.0), false);
        ui.c.pop()
    }
    ui.c.stroke(q, k, 0.7, if disc { Col::WHITE.a(0.55) } else { Col::BLACK.a(0.22) });
    if s == "wifi" { super::super::menubar::wifi(ui.c, q.cx(), q.cy() + q.w * 0.17, q.w / 29., 3, Col::WHITE) } else { ui.c.sym_w(s, q.cx(), q.cy(), q.w * 0.60, Col::WHITE, 1.9) }
}
impl Settings {
    /// Sections of the grid, each with rows of pages.
    fn sections(th: &crate::theme::Theme) -> Vec<Vec<Vec<usize>>> {
        let top = |i: &usize| general::parent(PANES[*i].0).is_none() && PANES[*i].0 != "Simple Account" && !(crate::plat::mac() && PANES[*i].0 == "Security");
        let mut rows: Vec<Vec<usize>> = ROWS.iter().map(|r| r.iter().map(|n| pane(n)).filter(|i| !(crate::plat::mac() && PANES[*i].0 == "Security")).collect()).collect();
        let rest: Vec<usize> = (0..PANES.len()).filter(top).filter(|i| !ROWS.iter().any(|r| r.contains(&PANES[*i].0))).collect();
        rows.extend(rest.chunks(8).map(|c| c.to_vec()));
        if th.flat() && th.look != Look::Catalina {
            return rows.into_iter().map(|r| vec![r]).collect();
        }
        // from Catalina on: two blocks of two rows
        let cut = 2.min(rows.len());
        let back = rows.split_off(cut);
        [rows, back].into_iter().filter(|b| !b.is_empty()).collect()
    }
    /// The part with somebody's account came with Catalina.
    fn heads(th: &crate::theme::Theme) -> bool {
        !th.flat() || th.look == Look::Catalina
    }
    fn block(th: &crate::theme::Theme, n: usize) -> f32 {
        if th.flat() && th.look != Look::Catalina { 112. } else { 11. + 91. * n as f32 }
    }
    pub(super) fn grid_size(th: &crate::theme::Theme) -> (f32, f32) {
        let h = th.grid_bar() + if Self::heads(th) { 111. } else { 0. } + Self::sections(th).iter().map(|s| Self::block(th, s.len())).sum::<f32>();
        (668., h.max(520.))
    }
    pub(super) fn draw_grid(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let (flat, aqua) = (th.flat(), th.aqua());
        let q = window::begin(ui, w, h, ui.i.focused, th.pane);
        let bh = th.grid_bar();
        let v = r(q.x, q.y + bh, q.w, q.h - bh);
        let find = !self.search.trim().is_empty();
        if self.home || find {
            self.icons(ui, v, find)
        } else {
            self.body(ui, v, 28., 612., true)
        }
        // ---- the bar
        let b = r(q.x, q.y, q.w, bh);
        window::bar(ui, b);
        if !flat {
            ui.c.rect(r(b.x, b.bottom() - 0.6, b.w, 0.6), th.sep)
        }
        let (lx, ly) = lights_at(&th);
        let mut out = ui.lights(q.x + lx, q.y + ly, ui.i.focused);
        let ink = th.text.a(if ui.i.focused { 0.85 } else { 0.42 });
        let name = if self.home { "System Preferences" } else { shown(PANES[self.pane].0, flat) };
        let (no_back, no_fwd) = (self.back.is_empty(), self.fwd.is_empty());
        let (back, fwd, all);
        let cy = if aqua { q.y + 35. } else { q.y + ly };
        if aqua {
            let g = r(q.x + 8., cy - 11., 53., 22.);
            (back, fwd) = pair(ui, g, no_back, no_fwd);
            all = ui.button(hid("sall", 0), r(q.x + 69., cy - 11., 80., 22.), "Show All", false);
            title(ui, r(q.x, q.y + 1., q.w, 22.), name, "", ink);
        } else if flat {
            back = ui.tool(hid("sb", 0), r(q.x + 78., cy - 11., 27., 22.), "chevron-left", false, no_back).clicked;
            fwd = ui.tool(hid("sf", 0), r(q.x + 106., cy - 11., 27., 22.), "chevron-right", false, no_fwd).clicked;
            all = ui.tool(hid("sall", 0), r(q.x + 141., cy - 11., 39., 22.), "layout-grid", false, false).clicked;
            title(ui, r(q.x, q.y, q.w, bh - 1.), name, "", ink);
        } else {
            back = ui.tool(hid("sb", 0), R::center(q.x + 107., cy, 30., 28.), "chevron-left", false, no_back).clicked;
            fwd = ui.tool(hid("sf", 0), R::center(q.x + 144., cy, 30., 28.), "chevron-right", false, no_fwd).clicked;
            let g = R::center(q.x + 185., cy, 32., 28.);
            all = ui.click(hid("sall", 0), g).clicked;
            for i in 0..12 {
                ui.c.rr(R::center(g.cx() - 7.2 + (i % 4) as f32 * 4.8, cy - 4.6 + (i / 4) as f32 * 4.6, 3., 3.), 0.8, th.text.a(0.68))
            }
            ui.c.text(r(q.x + 209., cy - 14., 240., 28.), name, F(15., SEMI), ink, Al::L);
        }
        if back { self.step(true) }
        if fwd { self.step(false) }
        if all && !self.home {
            self.back.push(self.pane);
            self.fwd.clear();
            self.home = true;
            self.search.clear()
        }
        // ---- search
        let sw = if aqua { 158. } else if flat { 150. } else { 162. };
        let sf = r(q.right() - sw - if flat { 8. } else { 12. }, cy - if flat { 11. } else { 14. }, sw, if flat { 22. } else { 28. });
        search(ui, sf, hid("setq", 0), &mut self.search, "Search");
        window::end(ui, q);
        if out == 3 {
            out = 0
        }
        if ui.i.pressed && ui.m.active == 0 && b.has(ui.i.mouse) {
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.key(Key::Cmd('w')) {
            out = 1
        }
        out
    }
    fn icons(&mut self, ui: &mut Ui, v: R, find: bool) {
        let th = ui.cx.th.clone();
        let sq = self.search.trim().to_lowercase();
        let mut y = v.y;
        let mut go = None;
        let id = hid("grid", 0);
        let tot = Self::grid_size(&th).1 - th.grid_bar();
        let off = ui.scroll_begin(id, v, tot);
        y -= off;
        if Self::heads(&th) {
            // whose computer this is
            let a = r(v.x, y, v.w, 111.);
            let me = crate::sender::get().and_then(|e| { let v = e.view.lock().unwrap(); (v.phase != crate::sender::engine::Phase::New).then(|| v.me.clone()) });
            let c = r(a.x + 25., a.y + 23., 64., 64.);
            let (n, sub) = match &me {
                Some(p) => {
                    super::super::sender::face(ui, &p.key, &p.name, c);
                    (p.name.clone(), "Simple account, iSender")
                }
                None => {
                    ui.c.rr_grad(c, 32., rgb(0xb9bfc9), rgb(0x8d95a2), false);
                    ui.c.sym_w("user", c.cx(), c.cy() + 1., 36., Col::WHITE, 2.);
                    (String::new(), "Sign in with your Simple account")
                }
            };
            let n = if n.is_empty() { prefs::user(ui.cx) } else { n };
            ui.c.text(r(a.x + 99., a.y + 27., a.w - 200., 24.), &n, F(18., REG), th.text, Al::L);
            ui.c.text(r(a.x + 99., a.y + 51., a.w - 200., 16.), sub, F(11.5, REG), th.text, Al::L);
            if ui.click(hid("acct", 0), r(a.x + 20., a.y + 12., 360., 86.)).clicked {
                go = Some(pane("Simple Account"))
            }
            y += a.h;
            ui.c.rect(r(v.x, y - 0.7, v.w, 0.7), th.sep.a(0.8));
        }
        let secs = Self::sections(&th);
        let last = secs.len() - 1;
        for (i, s) in secs.iter().enumerate() {
            let b = r(v.x, y, v.w, if i == last { (v.bottom() - y).max(Self::block(&th, s.len())) } else { Self::block(&th, s.len()) });
            // every other block a shade darker
            if (i + Self::heads(&th) as usize) % 2 == 1 {
                ui.c.rect(b, th.text.a(if th.dark { 0.035 } else { 0.036 }))
            }
            if i > 0 || !Self::heads(&th) && i > 0 {
                ui.c.rect(r(b.x, b.y, b.w, 0.8), if th.dark { Col::BLACK.a(0.4) } else { Col::BLACK.a(0.14) });
                ui.c.rect(r(b.x, b.y + 0.8, b.w, 0.7), Col::WHITE.a(if th.dark { 0.03 } else { 0.45 }))
            }
            for (j, row) in s.iter().enumerate() {
                for (k, p) in row.iter().enumerate() {
                    let (cx, iy) = (v.x + 47. + k as f32 * 82., b.y + 38. + j as f32 * 91.);
                    let hit = r(cx - 40., iy - 24., 80., 86.);
                    let n = shown(PANES[*p].0, th.flat());
                    let old = format!("{} {}", n, PANES[*p].0).to_lowercase();
                    let there = !find || old.contains(&sq) || PANES.iter().any(|c| general::parent(c.0) == Some(PANES[*p].0) && c.0.to_lowercase().contains(&sq));
                    if find && there {
                        // a light falls on what matches, and the rest goes dark
                        ui.c.shadow(R::center(cx, iy, 34., 34.), 17., 30., 0., Col::WHITE.a(0.95));
                    }
                    let resp = ui.click(hid(PANES[*p].0, 71), hit);
                    icon(ui, R::center(cx, iy + 4., 38., 38.), *p);
                    if resp.held {
                        ui.c.rr(R::center(cx, iy + 4., 36., 36.), 6., Col::BLACK.a(0.35))
                    }
                    if !there {
                        ui.c.rect(r(cx - 26., iy - 20., 52., 48.), Col::BLACK.a(0.22))
                    }
                    ui.c.para(r(cx - 42., iy + 28., 84., 14.), n, F(if th.flat() { 12. } else { 11.5 }, REG), th.text.a(if there { 0.80 } else { 0.3 }), 14., 2, Al::C);
                    if resp.clicked {
                        go = Some(*p)
                    }
                }
            }
            y += b.h
        }
        if find && ui.key(Key::Enter) {
            // straight to the first that fits
            go = go.or_else(|| (0..PANES.len()).filter(|i| !(crate::plat::mac() && PANES[*i].0 == "Security")).find(|i| format!("{} {}", shown(PANES[*i].0, th.flat()), PANES[*i].0).to_lowercase().contains(&sq)))
        }
        ui.scroll_end(id, v, tot);
        if let Some(p) = go {
            self.search.clear();
            self.back.push(if self.home { usize::MAX } else { self.pane });
            self.fwd.clear();
            self.home = false;
            self.pane = p
        }
    }
}
/// Mavericks' joined Back and Forward buttons.
pub fn pair(ui: &mut Ui, g: R, no_back: bool, no_fwd: bool) -> (bool, bool) {
    let th = ui.cx.th.clone();
    ui.old_face(g, th.ctl_r, false, false, false);
    ui.c.rect(r(g.cx() - 0.4, g.y + 3., 0.8, g.h - 6.), Col::BLACK.a(0.35));
    let mut out = [false; 2];
    for (i, off) in [no_back, no_fwd].into_iter().enumerate() {
        let b = r(g.x + i as f32 * g.w / 2., g.y, g.w / 2., g.h);
        let resp = ui.click(hid("pair", i), b);
        let s = if i == 0 { -1. } else { 1. };
        let c = th.text.a(if off { 0.32 } else if resp.held { 1. } else { 0.66 });
        ui.c.poly(&[(b.cx() + s * 4.4, b.cy()), (b.cx() - s * 4.4, b.cy() - 5.), (b.cx() - s * 4.4, b.cy() + 5.)], c);
        out[i] = resp.clicked && !off
    }
    (out[0], out[1])
}
/// A window's name in the middle of its bar, with its picture.
pub fn title(ui: &mut Ui, q: R, name: &str, path: &str, ink: Col) {
    let th = ui.cx.th.clone();
    let f = F(13., REG);
    let w = measure(name, f).min(q.w - if q.w > 500. { 260. } else { 130. });
    let has = !path.is_empty();
    let x = q.cx() - (w + if has { 21. } else { 0. }) / 2.;
    if has {
        ui.cx.icons.file(ui.c, path, name, true, r(x, q.cy() - 8., 16., 16.), th.accent)
    }
    let t = r(x + if has { 21. } else { 0. }, q.y, w + 2., q.h);
    if th.aqua() && !th.dark {
        // letters look pressed into the metal
        ui.c.text(r(t.x, t.y + 1., t.w, t.h), name, f, Col::WHITE.a(0.6), Al::L);
    }
    ui.c.text(t, name, f, ink, Al::L);
}
/// The search field in a window's bar. True when what is typed changed.
pub fn search(ui: &mut Ui, sf: R, id: u64, text: &mut String, hint: &str) -> bool {
    let th = ui.cx.th.clone();
    let rad = if th.aqua() { sf.h / 2. } else if th.flat() { th.ctl_r } else { 6. };
    if ui.m.focus == id && th.prefs_grid {
        ui.c.stroke(sf.inset(-1.8), rad + 1.8, 3.4, th.accent.a(0.45))
    }
    if th.flat() {
        ui.c.rr(sf, rad, if th.dark { rgb(0x565656) } else { Col::WHITE });
        ui.c.stroke(sf, rad, 0.7, Col::BLACK.a(if th.aqua() { 0.42 } else { 0.16 }))
    } else {
        ui.c.rr(sf, rad, Col::WHITE.a(if th.dark { 0.06 } else { 0.35 }));
        ui.c.stroke(sf, rad, 0.7, th.text.a(0.12))
    }
    // until somebody types, the words sit in the middle in Yosemite's fields
    let mid = th.flat() && !th.aqua() && text.is_empty() && ui.m.focus != id && !matches!(th.look, Look::Mojave | Look::Catalina);
    if mid {
        let w = measure(hint, F(13., REG));
        let x = sf.cx() - (w + 18.) / 2.;
        ui.c.sym_w("search", x + 6., sf.cy(), 13., th.text2, 2.2);
        ui.c.text(r(x + 18., sf.y, w + 4., sf.h), hint, F(13., REG), th.text3, Al::L);
        if ui.click(id ^ 5, sf).down {
            ui.m.focus = id
        }
        return false;
    }
    ui.c.sym_w("search", sf.x + 13., sf.cy(), 13., th.text2, 2.4);
    ui.field(id, r(sf.x + 17., sf.y, sf.w - 22., sf.h), text, if th.aqua() { "" } else { hint }, F(13., REG), true).0
}
