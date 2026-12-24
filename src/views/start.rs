//! Start menus for the panel styles.
use super::menubar::power_items;
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct Start {
    pub(super) q: String,
    pub(super) cat: usize,
    pub(super) sel: usize,
    all: bool,
    /// What the pointer rests on
    pub(super) note: String,
}
fn size(th: &crate::theme::Theme) -> (f32, f32) {
    if th.eleven {
        return (640., 680.);
    }
    match th.fam {
        Fam::Plasma => (660., 520.),
        Fam::Win10 => (700., 600.),
        _ => (460., 540.),
    }
}
impl Start {
    pub fn bounds(&self, cx: &Cx) -> R {
        let (w, h) = size(&cx.th);
        if cx.th.cin || cx.th.mate {
            let q = Self::mint_rect(cx).inset(-40.);
            return r(q.x, q.y.max(if cx.th.mate { cx.th.bar_h } else { 0. }), q.w, q.h);
        }
        if cx.th.eleven {
            let h = h.min(cx.panel_room() - 30.);
            return r((cx.screen.0 - w) / 2., cx.by_panel(h, 12.), w, h).inset(-40.);
        }
        let y = cx.by_panel(h.min(cx.panel_room() - 38.), if cx.th.fam == Fam::Plasma { 6. } else if cx.th.fam == Fam::Win7 && cx.panel_top() { 30. } else { 0. });
        let x = if cx.th.fam == Fam::Plasma { 8. } else { 0. };
        r(x - 40., (y - 40.).max(0.), w + 90., h + 40. + 6.)
    }
    pub(super) fn apps(cx: &Cx, q: &str) -> Vec<App> {
        let own = |k: &str| App { key: k.into(), name: cx.th.app_name(k).into(), ..Default::default() };
        let mut v = vec![own("finder"), own("settings"), own("sysmon")];
        v.extend(cx.sys.apps.iter().cloned());
        let q = q.to_lowercase();
        v.retain(|a| q.is_empty() || a.name.to_lowercase().contains(&q));
        v.sort_by_key(|a| (!q.is_empty() && !a.name.to_lowercase().starts_with(&q), a.name.to_lowercase()));
        v
    }
    pub(super) fn pins(cx: &Cx) -> Vec<App> {
        let all = Self::apps(cx, "");
        let mut v: Vec<App> = all.iter().filter(|a| matches!(a.key.as_str(), "finder" | "settings" | "sysmon")).cloned().collect();
        v.extend(cx.cfg.dock_pins.iter().filter(|p| p.key != "sysmon").map(|p| App { key: p.key.clone(), name: p.name.clone(), path: p.path.clone(), exe: String::new() }));
        v
    }
    pub(super) fn go(ui: &mut Ui, a: &App) {
        ui.cx.send(Cmd::Dismiss);
        ui.cx.send(match a.key.as_str() {
            "finder" => Cmd::Finder("".into()),
            "settings" => Cmd::Settings("".into()),
            "sysmon" => Cmd::SysMon,
            _ => Cmd::Launch(a.key.clone(), a.path.clone()),
        })
    }
    pub(super) fn icon(ui: &mut Ui, a: &App, q: R) {
        let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
        ui.cx.icons.app(ui.c, &a.key, &a.name, &a.path, q, 1., st, dk)
    }
    fn row(ui: &mut Ui, a: &App, b: R, ic: f32, sel: bool, n: usize) {
        let th = ui.cx.th.clone();
        let resp = ui.click(hid(&a.key, 400 + n), b);
        if resp.hover || sel {
            match th.fam {
                Fam::Win7 => {
                    ui.c.rr_grad(b, 3., rgb(0xe8f3fd).mix(th.win, if th.dark { 0.8 } else { 0. }), rgb(0xc4e0fa).mix(th.win, if th.dark { 0.7 } else { 0. }), false);
                    ui.c.stroke(b, 3., 1., rgb(0x84b8e8));
                }
                Fam::Plasma => {
                    ui.c.rr(b, 4., th.accent.a(0.25));
                    ui.c.stroke(b, 4., 1., th.accent.a(0.7));
                }
                _ => ui.c.rr(b, th.item_r, th.text.a(0.10)),
            }
        }
        Self::icon(ui, a, R::center(b.x + 8. + ic / 2., b.cy(), ic, ic));
        ui.c.text(r(b.x + ic + 18., b.y, b.w - ic - 24., b.h), &a.name, F(13., REG), th.text, Al::L);
        if resp.clicked {
            Self::go(ui, a)
        }
        if resp.right {
            super::dock::app_right(ui, a)
        }
    }
    fn who(cx: &Cx) -> String {
        if cx.cfg.user_name.is_empty() { cx.sys.host.user.clone() } else { cx.cfg.user_name.clone() }
    }
    fn avatar(ui: &mut Ui, x: f32, y: f32, o: f32) {
        let a = ui.cx.th.accent;
        ui.c.circle(x, y, o, a);
        let n = Self::who(ui.cx).chars().next().unwrap_or('U').to_uppercase().to_string();
        ui.c.text(R::center(x, y, o * 2., o * 2.), &n, F(o, SEMI), Col::WHITE, Al::C);
    }
    pub(super) fn power(ui: &mut Ui, x: f32, y: f32) {
        let s = ui.c.s;
        ui.cx.send(Cmd::Show(Popup::Menu("start".into(), power_items(), (x * s, y * s, true))))
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        ui.m.focus = hid("stq", 0);
        let (w, h) = size(&th);
        let h = if th.cin || th.mate || th.eleven { h } else { h.min(ui.cx.panel_room() - 38.) };
        let y1 = ui.cx.by_panel(h, if th.fam == Fam::Plasma { 6. } else if th.fam == Fam::Win7 && ui.cx.panel_top() { 30. } else { 0. }) + h;
        let t = ui.anim_from(hid("stin", 0), 0., 1., 18.);
        let slide = (1. - t) * if th.fam == Fam::Win10 { 60. } else if th.mate { -8. } else { 14. };
        ui.m.shift.1 = slide;
        ui.m.ghost = (1. - t) * 0.8;
        let q = if th.cin || th.mate { Self::mint_rect(ui.cx) } else if th.eleven { self.bounds(ui.cx).inset(40.) } else { r(if th.fam == Fam::Plasma { 8. } else { 0. }, (y1 - h).max(8.), w, h.min(y1 - 8.)) };
        if ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        let list = Self::apps(ui.cx, &self.q);
        if ui.key(Key::Down) {
            self.sel += 1
        }
        if ui.key(Key::Up) {
            self.sel = self.sel.saturating_sub(1)
        }
        self.sel = self.sel.min(list.len().saturating_sub(1));
        if ui.key(Key::Enter) && !self.q.is_empty() {
            if let Some(a) = list.get(self.sel) {
                Self::go(ui, a)
            }
        }
        match th.fam {
            Fam::Plasma if th.cin || th.mate => self.mint(ui, q, &list),
            Fam::Plasma => self.plasma(ui, q, &list),
            Fam::Win10 if th.eleven => self.eleven(ui, q, &list),
            Fam::Win10 => self.ten(ui, q, &list),
            _ => self.seven(ui, q, &list),
        }
    }
    pub(super) fn list(&mut self, ui: &mut Ui, v: R, list: &[App], rh: f32, ic: f32, letters: bool) {
        let th = ui.cx.th.clone();
        let find = !self.q.is_empty();
        let mut tot = 8.;
        let mut last = ' ';
        let head = |a: &App| a.name.chars().next().map(|c| if c.is_alphabetic() { c.to_ascii_uppercase() } else { '#' }).unwrap_or('#');
        for a in list {
            if letters && !find && head(a) != last {
                last = head(a);
                tot += 34.
            }
            tot += rh
        }
        let id = hid("stl", 0);
        let off = ui.scroll_begin(id, v, tot);
        let mut y = v.y + 4. - off;
        last = ' ';
        for (i, a) in list.iter().enumerate() {
            if letters && !find && head(a) != last {
                last = head(a);
                ui.c.text(r(v.x + 14., y + 4., 60., 28.), &last.to_string(), F(13.5, SEMI), th.text, Al::L);
                y += 34.
            }
            let b = r(v.x + 2., y, v.w - 6., rh - 1.);
            y += rh;
            if b.bottom() > v.y && b.y < v.bottom() {
                Self::row(ui, a, b, ic, find && i == self.sel, 0)
            }
        }
        if list.is_empty() {
            ui.c.text(r(v.x, v.y + 20., v.w, 30.), "No results found", F(13., REG), th.text2, Al::C);
        }
        ui.scroll_end(id, v, tot);
    }
    fn plasma(&mut self, ui: &mut Ui, q: R, list: &[App]) {
        let th = ui.cx.th.clone();
        ui.panel(q, 7., th.glass_menu);
        ui.c.rr4(r(q.x, q.y, q.w, 58.), [7., 7., 0., 0.], th.toolbar);
        ui.c.rect(r(q.x, q.y + 58., q.w, 1.), th.sep);
        Self::avatar(ui, q.x + 32., q.y + 29., 18.);
        let n = Self::who(ui.cx);
        ui.c.text(r(q.x + 60., q.y, 120., 58.), &n, F(14.5, SEMI), th.text, Al::L);
        let f = r(q.x + 190., q.y + 13., q.w - 204., 32.);
        ui.c.rr(f, 4., th.win);
        ui.c.stroke(f, 4., 1.5, th.accent);
        ui.c.sym_w("search", f.x + 16., f.cy(), 15., th.text2, 2.);
        if ui.field(hid("stq", 0), r(f.x + 24., f.y, f.w - 30., f.h), &mut self.q, "Search…", F(13.5, REG), true).0 {
            self.sel = 0
        }
        let body = r(q.x, q.y + 59., q.w, q.h - 59. - 52.);
        if self.q.is_empty() {
            for (i, (s, t)) in [("star", "Favorites"), ("layout-grid", "All Applications"), ("folder", "Places")].iter().enumerate() {
                let b = r(body.x + 6., body.y + 8. + i as f32 * 36., 172., 34.);
                let resp = ui.click(hid(t, 1), b);
                let on = self.cat == i;
                if on || resp.hover {
                    ui.c.rr(b, 4., th.accent.a(if on { 0.28 } else { 0.14 }));
                    if on {
                        ui.c.stroke(b, 4., 1., th.accent.a(0.8))
                    }
                }
                ui.c.sym_w(s, b.x + 18., b.cy(), 16., th.text, 1.9);
                ui.c.text(r(b.x + 36., b.y, 130., b.h), t, F(13., REG), th.text, Al::L);
                if resp.clicked {
                    self.cat = i
                }
            }
            ui.c.rect(r(body.x + 184., body.y, 1., body.h), th.sep);
            let v = r(body.x + 188., body.y + 4., body.w - 194., body.h - 8.);
            match self.cat {
                0 => {
                    for (i, a) in Self::pins(ui.cx).iter().take(16).enumerate() {
                        let cw = v.w / 4.;
                        let b = r(v.x + (i % 4) as f32 * cw, v.y + 4. + (i / 4) as f32 * 98., cw, 96.);
                        let resp = ui.click(hid(&a.key, 410), b);
                        if resp.hover {
                            ui.c.rr(b.inset(2.), 4., th.accent.a(0.22));
                            ui.c.stroke(b.inset(2.), 4., 1., th.accent.a(0.7));
                        }
                        Self::icon(ui, a, R::center(b.cx(), b.y + 36., 48., 48.));
                        ui.c.text(r(b.x + 5., b.y + 66., b.w - 10., 18.), &a.name, F(12., REG), th.text, Al::C);
                        if resp.clicked {
                            Self::go(ui, a)
                        }
                        if resp.right {
                            super::dock::app_right(ui, a)
                        }
                    }
                }
                1 => self.list(ui, v, list, 36., 26., true),
                _ => {
                    for (i, n) in ["Home", "Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"].iter().enumerate() {
                        let b = r(v.x, v.y + 4. + i as f32 * 40., v.w, 38.);
                        let resp = ui.click(hid(n, 411), b);
                        if resp.hover {
                            ui.c.rr(b, 4., th.accent.a(0.2))
                        }
                        ui.cx.icons.file(ui.c, "", n, true, R::center(b.x + 24., b.cy(), 28., 28.), th.accent);
                        ui.c.text(r(b.x + 48., b.y, 200., b.h), n, F(13., REG), th.text, Al::L);
                        if resp.clicked {
                            let p = crate::plat::known(n).unwrap_or_default();
                            ui.cx.send(Cmd::Dismiss);
                            ui.cx.send(Cmd::Finder(p))
                        }
                    }
                }
            }
        } else {
            self.list(ui, body.inset(4.), list, 38., 28., false)
        }
        let y = q.bottom() - 52.;
        ui.c.rect(r(q.x, y, q.w, 1.), th.sep);
        let mut x = q.right() - 12.;
        for (s, t, c) in [("ellipsis", "", None), ("power", "Shut Down", Some(3usize)), ("rotate-cw", "Restart", Some(2)), ("moon", "Sleep", Some(0))] {
            let w = if t.is_empty() { 36. } else { measure(t, F(13., REG)) + 44. };
            x -= w;
            let b = r(x, y + 10., w - 4., 33.);
            let resp = ui.click(hid(s, 412), b);
            if resp.hover {
                ui.c.rr(b, 4., th.accent.a(0.2));
                ui.c.stroke(b, 4., 1., th.accent.a(0.7));
            }
            ui.c.sym_w(s, b.x + 16., b.cy(), 16., th.text, 1.9);
            ui.c.text(r(b.x + 30., b.y, b.w - 32., b.h), t, F(13., REG), th.text, Al::L);
            if resp.clicked {
                match c {
                    None => Self::power(ui, b.cx(), y),
                    Some(i) => {
                        let it = power_items().into_iter().filter(|i| !i.sep).nth(i.min(2)).and_then(|i| i.cmd);
                        ui.cx.send(Cmd::Dismiss);
                        if let Some(c) = it {
                            ui.cx.send(*c)
                        }
                    }
                }
            }
        }
    }
    fn ten(&mut self, ui: &mut Ui, q: R, list: &[App]) {
        let th = ui.cx.th.clone();
        let bd = ui.bd.clone();
        ui.c.shadow(q, 0., 24., 2., Col::BLACK.a(0.4));
        ui.c.glass(q, 0., &bd, Glass { tint: th.glass_dock.tint.a(1.1), ..th.glass_dock });
        // rail
        for (i, s) in ["power", "settings", "folder", "user"].iter().enumerate() {
            let b = r(q.x, q.bottom() - 48. * (i + 1) as f32, 48., 48.);
            let resp = ui.click(hid(s, 420), b);
            if resp.hover {
                ui.c.rect(b, th.text.a(0.12))
            }
            if i == 3 {
                Self::avatar(ui, b.cx(), b.cy(), 13.)
            } else {
                ui.c.sym_w(s, b.cx(), b.cy(), 18., th.text, 1.7);
            }
            if resp.clicked {
                match i {
                    0 => Self::power(ui, b.cx() + 60., b.y),
                    1 | 2 => {
                        ui.cx.send(Cmd::Dismiss);
                        ui.cx.send(if i == 1 { Cmd::Settings("".into()) } else { Cmd::Finder("".into()) })
                    }
                    _ => ui.cx.send(Cmd::Uri("ms-settings:yourinfo".into())),
                }
            }
        }
        let v = r(q.x + 50., q.y + 8., 262., q.h - 12.);
        if !self.q.is_empty() {
            ui.c.text(r(v.x + 12., v.y, v.w, 30.), &format!("“{}”", self.q), F(14., SEMI), th.text, Al::L);
        }
        // typing anywhere searches
        ui.c.push(r(0., 0., 1., 1.), 0.);
        if ui.field(hid("stq", 0), r(q.x, q.y, 200., 20.), &mut self.q, "", F(13., REG), true).0 {
            self.sel = 0
        }
        ui.c.pop();
        self.list(ui, r(v.x, v.y + if self.q.is_empty() { 0. } else { 32. }, v.w, v.h - 32.), list, 37., 25., true);
        // tiles
        let tx = q.x + 330.;
        ui.c.text(r(tx, q.y + 10., 330., 26.), "Pinned", F(13., SEMI), th.text, Al::L);
        let u = 100.;
        let g = 4.;
        let mut slot = (0, 0);
        for (i, a) in Self::pins(ui.cx).iter().take(14).enumerate() {
            let wide = i % 7 == 0 || i % 7 == 5;
            let span = if wide { 2 } else { 1 };
            if slot.0 + span > 3 {
                slot = (0, slot.1 + 1)
            }
            let b = r(tx + slot.0 as f32 * (u + g), q.y + 40. + slot.1 as f32 * (u + g), u * span as f32 + g * (span - 1) as f32, u);
            slot.0 += span;
            if b.bottom() > q.bottom() - 6. {
                break;
            }
            let resp = ui.click(hid(&a.key, 421), b);
            let b2 = if resp.held { b.inset(2.5) } else { b };
            ui.c.rect(b2, th.accent.mix(Col::BLACK, if i % 3 == 1 { 0.12 } else { 0. }));
            if resp.hover {
                ui.c.stroke(b2, 0., 2., Col::WHITE.a(0.65))
            }
            Self::icon(ui, a, R::center(b2.cx(), b2.cy() - 7., 44., 44.));
            ui.c.text(r(b2.x + 7., b2.bottom() - 22., b2.w - 12., 18.), &a.name, F(12., REG), Col::WHITE, Al::L);
            if resp.clicked {
                Self::go(ui, a)
            }
            if resp.right {
                super::dock::app_right(ui, a)
            }
        }
    }
    fn eleven(&mut self, ui: &mut Ui, q: R, list: &[App]) {
        let th = ui.cx.th.clone();
        ui.panel(q, 8., th.glass_menu);
        let f = r(q.x + 32., q.y + 28., q.w - 64., 36.);
        ui.c.rr(f, 18., th.group);
        ui.c.stroke(f, 18., 1., th.text.a(0.12));
        ui.c.sym_w("search", f.x + 20., f.cy(), 14.5, th.text2, 2.);
        if ui.field(hid("stq", 0), r(f.x + 32., f.y, f.w - 44., f.h), &mut self.q, "Search for apps", F(13., REG), true).0 {
            self.sel = 0
        }
        let foot = r(q.x, q.bottom() - 62., q.w, 62.);
        let body = r(q.x + 32., q.y + 82., q.w - 64., foot.y - q.y - 90.);
        let pill = |ui: &mut Ui, y: f32, t: &str| {
            let w = measure(t, F(12., REG)) + 24.;
            let b = r(body.right() - w, y, w, 25.);
            let resp = ui.click(hid(t, 441), b);
            ui.c.rr(b, 4., th.group.mix(th.text, if resp.hover { 0.05 } else { 0. }));
            ui.c.stroke(b, 4., 1., th.text.a(0.08));
            ui.c.text(b, t, F(12., REG), th.text, Al::C);
            resp.clicked
        };
        if !self.q.is_empty() {
            self.list(ui, body, list, 42., 28., false)
        } else if self.all {
            ui.c.text(r(body.x + 16., body.y, 200., 25.), "All apps", F(14., SEMI), th.text, Al::L);
            if pill(ui, body.y, "Back") {
                self.all = false
            }
            self.list(ui, r(body.x, body.y + 34., body.w, body.h - 34.), list, 42., 28., true)
        } else {
            ui.c.text(r(body.x + 16., body.y, 200., 25.), "Pinned", F(14., SEMI), th.text, Al::L);
            if pill(ui, body.y, "All apps") {
                self.all = true
            }
            let cw = body.w / 6.;
            for (i, a) in Self::pins(ui.cx).iter().take(18).enumerate() {
                let b = r(body.x + (i % 6) as f32 * cw, body.y + 38. + (i / 6) as f32 * 86., cw, 84.);
                let resp = ui.click(hid(&a.key, 442), b);
                if resp.hover {
                    ui.c.rr(b, 5., th.text.a(0.06))
                }
                let k = if resp.held { 28. } else { 33. };
                Self::icon(ui, a, R::center(b.cx(), b.y + 30., k, k));
                ui.c.text(r(b.x + 4., b.y + 54., b.w - 8., 18.), &fit(&a.name, F(12., REG), b.w - 8., false), F(12., REG), th.text, Al::C);
                if resp.clicked {
                    Self::go(ui, a)
                }
                if resp.right {
                    super::dock::app_right(ui, a)
                }
            }
            let y = body.y + 38. + 3. * 86. + 14.;
            if y + 60. < body.bottom() {
                ui.c.text(r(body.x + 16., y, 200., 25.), "Recommended", F(14., SEMI), th.text, Al::L);
                for (i, (n, s)) in [("Downloads", "Recently saved files"), ("Documents", "Your documents"), ("Pictures", "Photos and screenshots"), ("Desktop", "Files on your desktop")].iter().enumerate() {
                    let b = r(body.x + (i % 2) as f32 * body.w / 2., y + 32. + (i / 2) as f32 * 54., body.w / 2. - 4., 50.);
                    if b.bottom() > body.bottom() {
                        break;
                    }
                    let resp = ui.click(hid(n, 443), b);
                    if resp.hover {
                        ui.c.rr(b, 5., th.text.a(0.06))
                    }
                    ui.cx.icons.file(ui.c, "", n, true, R::center(b.x + 30., b.cy(), 30., 30.), th.accent);
                    ui.c.text(r(b.x + 56., b.y + 7., b.w - 60., 18.), n, F(12.5, SEMI), th.text, Al::L);
                    ui.c.text(r(b.x + 56., b.y + 25., b.w - 60., 16.), s, F(12., REG), th.text2, Al::L);
                    if resp.right {
                        super::dock::place_right(ui, &Cmd::Finder(crate::plat::known(n).unwrap_or_default()))
                    }
                    if resp.clicked {
                        let p = crate::plat::known(n).unwrap_or_default();
                        ui.cx.send(Cmd::Dismiss);
                        ui.cx.send(Cmd::Finder(p))
                    }
                }
            }
        }
        ui.c.rr4(foot.inset(0.5), [0., 0., 8., 8.], th.text.a(0.035));
        ui.c.rect(r(foot.x, foot.y, foot.w, 1.), th.text.a(0.08));
        let b = r(foot.x + 40., foot.cy() - 20., 200., 40.);
        if ui.hot(b) {
            ui.c.rr(b, 5., th.text.a(0.06))
        }
        Self::avatar(ui, b.x + 26., b.cy(), 16.);
        let n = Self::who(ui.cx);
        ui.c.text(r(b.x + 52., b.y, 140., b.h), &n, F(12.5, REG), th.text, Al::L);
        let b = r(foot.right() - 80., foot.cy() - 20., 40., 40.);
        let resp = ui.click(hid("pw11", 0), b);
        if resp.hover {
            ui.c.rr(b, 5., th.text.a(0.06))
        }
        ui.c.sym_w("power", b.cx(), b.cy(), 17., th.text, 1.9);
        if resp.clicked {
            Self::power(ui, b.cx(), b.y)
        }
    }
    fn seven(&mut self, ui: &mut Ui, q: R, list: &[App]) {
        let th = ui.cx.th.clone();
        let bd = ui.bd.clone();
        ui.c.shadow(q, 8., 26., 4., Col::BLACK.a(0.5));
        ui.c.glass(q, 8., &bd, th.glass_dock);
        ui.c.rr_grad(r(q.x, q.y, q.w, 90.), 8., Col::WHITE.a(0.30), Col::WHITE.a(0.02), false);
        ui.c.stroke(q, 8., 1., Col::BLACK.a(0.7));
        ui.c.stroke(q.inset(1.), 7., 1., Col::WHITE.a(0.45));
        let l = r(q.x + 8., q.y + 8., 260., q.h - 16.);
        ui.c.rr(l, 4., th.win);
        ui.c.stroke(l, 4., 1., Col::BLACK.a(0.35));
        let body = r(l.x + 3., l.y + 4., l.w - 6., l.h - 82.);
        if self.q.is_empty() && !self.all {
            for (i, a) in Self::pins(ui.cx).iter().take((body.h / 42.) as usize).enumerate() {
                Self::row(ui, a, r(body.x, body.y + i as f32 * 42., body.w, 41.), 33., false, 1)
            }
        } else {
            self.list(ui, body, list, 25., 18., false)
        }
        let ap = r(l.x + 4., l.bottom() - 72., l.w - 8., 28.);
        ui.c.rect(r(l.x + 14., ap.y - 3., l.w - 28., 1.), th.sep);
        let resp = ui.click(hid("allp", 0), ap);
        if resp.hover {
            ui.c.rr(ap, 3., th.accent.a(0.16))
        }
        ui.c.sym_w(if self.all { "chevron-left" } else { "chevron-right" }, ap.x + 14., ap.cy(), 14., rgb(0x2f9a3c), 3.4);
        ui.c.text(r(ap.x + 28., ap.y, 180., ap.h), if self.all { "Back" } else { "All Programs" }, F(13., REG), th.text, Al::L);
        if resp.clicked {
            self.all = !self.all
        }
        let f = r(l.x + 8., l.bottom() - 36., l.w - 16., 27.);
        ui.c.rr(f, 3., th.win);
        ui.c.stroke(f, 3., 1., th.text.a(0.35));
        if ui.field(hid("stq", 0), r(f.x, f.y, f.w - 24., f.h), &mut self.q, "Search programs and files", F(13., REG), true).0 {
            self.sel = 0
        }
        ui.c.sym_w("search", f.right() - 15., f.cy(), 14., rgb(0x3a6ea5), 2.6);
        // right column
        let x = l.right() + 6.;
        let w = q.right() - x - 8.;
        let av = r(x + w / 2. - 30., q.y - 24., 60., 60.);
        ui.c.shadow(av, 6., 8., 2., Col::BLACK.a(0.5));
        ui.c.rr_grad(av, 6., Col::WHITE.a(0.85), Col::WHITE.a(0.45), false);
        ui.c.rr_grad(av.inset(5.), 3., th.accent.mix(Col::WHITE, 0.25), th.accent, true);
        let n = Self::who(ui.cx);
        ui.c.text(av, &n.chars().take(1).collect::<String>().to_uppercase(), F(28., SEMI), Col::WHITE, Al::C);
        let k = |n: &str| crate::plat::known(n).unwrap_or_default();
        let rows: Vec<(String, Cmd)> = vec![
            (n, Cmd::Finder(k("Home"))),
            ("Documents".into(), Cmd::Finder(k("Documents"))),
            ("Pictures".into(), Cmd::Finder(k("Pictures"))),
            ("Music".into(), Cmd::Finder(k("Music"))),
            ("Computer".into(), Cmd::Finder("computer:".into())),
            ("Control Panel".into(), Cmd::Settings("".into())),
            ("System Monitor".into(), Cmd::SysMon),
            ("Themes".into(), Cmd::Settings("Themes".into())),
        ];
        for (i, (t, c)) in rows.into_iter().enumerate() {
            let b = r(x, q.y + 46. + i as f32 * 37., w, 35.);
            let resp = ui.click(hid(&t, 430), b);
            if resp.hover {
                ui.c.rr_grad(b, 3., Col::WHITE.a(0.30), Col::WHITE.a(0.10), false);
                ui.c.stroke(b, 3., 1., Col::WHITE.a(0.4));
            }
            ui.c.text_at(b.x + 12., b.cy() + 6., &t, F(13.5, if i == 0 { SEMI } else { REG }), Col::BLACK.a(0.45));
            ui.c.text_at(b.x + 12., b.cy() + 5., &t, F(13.5, if i == 0 { SEMI } else { REG }), Col::WHITE);
            if resp.right {
                super::dock::place_right(ui, &c)
            }
            if resp.clicked {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(c)
            }
        }
        let b = r(x + 8., q.bottom() - 42., w - 16., 26.);
        for (i, t) in ["Shut down", ""].iter().enumerate() {
            let b = if i == 0 { r(b.x, b.y, b.w - 24., b.h) } else { r(b.right() - 23., b.y, 23., b.h) };
            let resp = ui.click(hid("sd7", i), b);
            ui.c.rr_grad(b, 3., Col::WHITE.a(if resp.hover { 0.55 } else { 0.36 }), Col::WHITE.a(0.12), false);
            ui.c.stroke(b, 3., 1., Col::BLACK.a(0.55));
            ui.c.text(b, t, F(13., REG), Col::WHITE, Al::C);
            if i == 1 {
                ui.c.sym_w("chevron-right", b.cx(), b.cy(), 13., Col::WHITE, 3.)
            }
            if resp.clicked {
                if i == 1 {
                    Self::power(ui, b.cx(), b.y)
                } else if let Some(c) = power_items().into_iter().filter(|i| !i.sep).nth(2).and_then(|i| i.cmd) {
                    ui.cx.send(Cmd::Dismiss);
                    ui.cx.send(*c)
                }
            }
        }
    }
}
