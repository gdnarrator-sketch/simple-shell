//! What the Apps button in the Dock opens: the drop to type into, and under it every app there is.
use super::glass::{BAR, GAP, W};
use super::*;
use crate::shelves::{kind, most, KINDS};

pub(super) const WIDE: f32 = 843.;
pub(super) const HIGH: f32 = 519.;
const COLS: usize = 7;
const SIDE: f32 = 19.5;
const ROW: f32 = 102.;
const ICON: f32 = 60.5;

impl Spotlight {
    pub fn apps(index: Index) -> Spotlight { Spotlight { grid: true, t: 0.8, ..Spotlight::new(index) } }
    pub fn is_apps(&self) -> bool { self.grid }
    /// Chooses a sort, for pictures.
    pub fn pose_apps(&mut self, k: usize) { self.sort = Some(k) }
    pub(super) fn grid_bounds(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let wide = WIDE.min(w - 40.);
        let high = HIGH.min(h - cx.th.bar_h - BAR - GAP - 100.);
        let y = ((h - BAR - GAP - high) * 0.40).max(cx.th.bar_h + 12.);
        r((w - wide) / 2. - 64., y - 40., wide + 128., BAR + GAP + high + 104.)
    }
    /// Its own things in the bar: the sign at the left, and the three dots.
    pub(super) fn grid_bar(&mut self, ui: &mut Ui, bar: R) {
        let white = |a: f32| Col::WHITE.a(a);
        ui.c.sym_w("f-apps", bar.x + 45.5, bar.cy(), 27., white(0.66), 2.1);
        let m = R::center(bar.right() - 46.5, bar.cy(), 40., 40.);
        let o = ui.click(hid("spdots", 0), m);
        if o.hover || self.menu { ui.c.circle(m.cx(), m.cy(), 19., white(0.10)) }
        for i in -1..=1 { ui.c.circle(m.cx() + i as f32 * 7.2, m.cy(), 1.9, white(0.62)) }
        if o.clicked { self.menu = !self.menu }
    }
    fn cell(ui: &mut Ui, q: R, a: &App, id: u64, sel: bool, w: f32) -> Resp {
        let o = ui.click(id, q);
        let i = R::center(q.cx(), q.y + 51., ICON, ICON);
        if sel || o.hover { ui.c.rr(r(i.x - 10., i.y - 9., i.w + 20., i.h + 46.), 16., Col::WHITE.a(if o.held { 0.18 } else if sel { 0.13 } else { 0.06 })) }
        let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
        // the tile's own size is what counts, without the air an icon has around it
        ui.cx.icons.app(ui.c, &a.key, &a.name, &a.path, R::center(i.cx(), i.cy() + 0.7, ICON / 0.82, ICON / 0.82), if o.held { 0.75 } else { 1. }, st, dk);
        ui.c.text(r(q.cx() - w / 2., q.y + 89., w, 19.), &fit(&a.name, F(13., MED), w - 6., false), F(13., MED), Col::WHITE, Al::C);
        o
    }
    pub(super) fn page(&mut self, ui: &mut Ui, b: R, bar: R) {
        let white = |a: f32| Col::WHITE.a(a);
        let calm = ui.cx.cfg.calm();
        self.shown = if calm { 1. } else { (self.shown + ui.dt / 0.21).min(1.) };
        let (a, s) = (self.shown, { let q = self.shown - 1.; 1. + 2.3 * q * q * q + 1.3 * q * q });
        let moving = self.shown < 1.;
        if moving { ui.m.animating = true }
        let p = r(b.x + 64., bar.bottom() + GAP, b.w - 128., b.bottom() - 64. - bar.bottom() - GAP);
        if moving { ui.c.push(r(b.x, p.y - 20., b.w, p.h + 60.), a) }
        const K: f32 = 38.;
        let bd = ui.bd.clone();
        ui.c.shadow(p, K, 34., 12., Col::BLACK.a(0.34));
        ui.c.glass(p, K, &bd, Glass { tint: Col(27, 28, 29, 172), lens: 0.45, rim: 0.4, sat: 1.15, frost: 1., side: 0.6 });
        ui.c.push(p, 1.);
        // ---- all apps, and the ones that are used the most
        let own = [("finder", "finder"), ("settings", "settings"), ("sysmon", "")].map(|(k, n)| App { key: k.into(), name: if n.is_empty() { "System Monitor".into() } else { ui.cx.th.app_name(n).into() }, ..Default::default() });
        let mut all: Vec<App> = own.into_iter().chain(ui.cx.sys.apps.iter().cloned()).collect();
        all.sort_by_key(|a| a.name.to_lowercase());
        all.dedup_by(|a, b| a.key == b.key);
        let q = self.q.trim().to_lowercase();
        let typed = !q.is_empty();
        let mut top: Vec<App> = vec![];
        let mut rest: Vec<usize> = vec![];
        if typed {
            let mut l: Vec<(i32, App)> = all.iter().map(|a| (score(&a.name, &q), a.clone())).filter(|x| x.0 < 99).collect();
            l.sort_by_key(|x| x.0);
            top = l.into_iter().take(COLS * 2).map(|x| x.1).collect();
            all.clear();
            rest = (0..self.hits.len()).filter(|i| self.hits[*i].group != "Applications").collect()
        } else if let Some(k) = self.sort { all.retain(|a| kind(&a.name, &a.path) == k) } else {
            let pins = ui.cx.cfg.dock_pins.iter().map(|p| p.key.clone()).collect::<Vec<_>>();
            for k in most(COLS).into_iter().chain(pins) { if top.len() < COLS && !top.iter().any(|t| t.key == k) { if let Some(a) = all.iter().find(|a| a.key == k) { top.push(a.clone()) } } }
        }
        // ---- the sorts, in a row that can be moved
        let mut v = p;
        if !typed {
            let f = F(14.2, MED);
            let sorts: Vec<usize> = (0..KINDS.len()).filter(|k| { let l = &ui.cx.sys.apps; l.iter().any(|a| kind(&a.name, &a.path) == *k) || self.sort == Some(*k) }).collect();
            let full: f32 = sorts.iter().map(|k| measure(KINDS[*k], f) + 20.5 + 8.).sum::<f32>() - 8. + 2. * SIDE;
            let line = r(p.x, p.y + 14., p.w, 37.);
            if line.has(ui.i.mouse) && ui.i.wheel != 0. { self.chips = (self.chips - ui.i.wheel * 46.).clamp(0., (full - p.w).max(0.)) }
            let off = ui.anim(hid("spch", 0), self.chips, 18.);
            let mut x = p.x + SIDE - off;
            ui.clip_push(line);
            for k in sorts {
                let c = r(x, p.y + 20., measure(KINDS[k], f) + 20.5, 25.);
                let o = ui.click(hid("spsort", k), c);
                let on = self.sort == Some(k);
                ui.c.rr(c, 12.5, white(if on { 0.90 } else if o.hover { 0.13 } else { 0.075 }));
                ui.c.text(c, KINDS[k], f, if on { rgb(0x242527) } else { white(0.66) }, Al::C);
                if o.clicked { self.sort = if on { None } else { Some(k) }; self.sel = 0; ui.m.scroll.remove(&hid("spgrid", 0)); }
                x = c.right() + 8.
            }
            ui.clip_pop();
            v = r(p.x, p.y + 50., p.w, p.h - 50.)
        } else { v.y += 6.; v.h -= 6. }
        // ---- where everything is
        let cw = (p.w - 2. * SIDE) / COLS as f32;
        let rows = |n: usize| n.div_ceil(COLS) as f32;
        let up = rows(top.len()) * ROW;
        let line = if top.is_empty() { 0. } else { 15. };
        let low = up + line + if typed { rest.len() as f32 * 56. } else { rows(all.len()) * ROW };
        let n = top.len() + if typed { rest.len() } else { all.len() };
        // ---- arrows walk through all of it
        let mut to = self.sel;
        for k in ui.i.keys.clone() {
            let wide = |i: usize| i < top.len() || !typed;
            match k {
                Key::Right if !typed || self.picked => to += 1,
                Key::Left if !typed || self.picked => to = to.saturating_sub(1),
                Key::Down => { if self.picked || typed { let (a, i) = if to < top.len() { (0, top.len()) } else { (top.len(), usize::MAX) }; let next = to + if wide(to) { COLS } else { 1 }; to = if to < top.len() && next >= i { let c = (to - a) % COLS; if typed { i } else { i + c } } else { next } } self.picked = true }
                Key::Up => { if to >= top.len() && !top.is_empty() && (to - top.len() < COLS && !typed || typed && to == top.len()) { let c = if typed { 0 } else { to - top.len() }; to = ((top.len() - 1) / COLS * COLS + c).min(top.len() - 1) } else { to = to.saturating_sub(if wide(to) { COLS } else { 1 }) } self.picked = true }
                _ => continue,
            }
            if !typed { self.picked = true }
        }
        to = to.min(n.saturating_sub(1));
        let id = hid("spgrid", 0);
        let at = |i: usize| -> (f32, f32) { if i < top.len() { ((i / COLS) as f32 * ROW, ROW) } else if typed { (up + line + (i - top.len()) as f32 * 56., 56.) } else { (up + line + ((i - top.len()) / COLS) as f32 * ROW, ROW) } };
        if to != self.sel { self.sel = to; let (y, h) = at(to); ui.scroll_to(id, y, y + h + 14., v.h) }
        let full = low + 18.;
        let off = ui.scroll_begin(id, v, full);
        let show = self.picked || typed;
        let mut run = (ui.key(Key::Enter) && n > 0).then_some(self.sel);
        let mut menu = None;
        for (i, a) in top.iter().chain(if typed { [].iter() } else { all.iter() }).enumerate() {
            let c = if i < top.len() { i % COLS } else { (i - top.len()) % COLS };
            let q = r(p.x + SIDE + c as f32 * cw, v.y + at(i).0 - off - 1., cw, ROW);
            if q.bottom() < v.y || q.y > v.bottom() { continue }
            let o = Self::cell(ui, q, a, hid("spapp", i), show && i == self.sel, cw);
            if o.clicked { run = Some(i) }
            if o.right { menu = Some(a.clone()) }
        }
        if line > 0. && (typed && !rest.is_empty() || !typed) { ui.c.rect(r(p.x + SIDE, v.y + up + 17. - off, p.w - 2. * SIDE, 0.8), white(0.17)) }
        for (j, h) in rest.iter().enumerate() {
            let i = top.len() + j;
            let q = r(p.x + 14., v.y + at(i).0 + 8. - off, p.w - 28., 54.);
            if q.bottom() < v.y || q.y > v.bottom() { continue }
            let o = ui.click(hid("sprest", j), q);
            if i == self.sel { ui.c.rr(q, 24., white(0.115)) } else if o.hover { ui.c.rr(q, 24., white(0.05)) }
            let x = &self.hits[*h];
            Self::face(ui, x, R::center(q.x + 34., q.cy(), 34., 34.));
            let sub = self.subs.get(*h).cloned().unwrap_or_default();
            if sub.is_empty() { ui.c.text(r(q.x + 66., q.y, q.w - 80., q.h), &fit(&x.title, F(15.5, MED), q.w - 90., false), F(15.5, MED), white(0.97), Al::L); } else {
                ui.c.text(r(q.x + 66., q.cy() - 19., q.w - 80., 20.), &fit(&x.title, F(15., MED), q.w - 90., false), F(15., MED), white(0.97), Al::L);
                ui.c.text(r(q.x + 66., q.cy() + 1., q.w - 80., 16.), &fit(&sub, F(12.4, REG), q.w - 90., false), F(12.4, REG), white(0.60), Al::L);
            }
            ui.c.text(r(q.x, q.y, q.w - 18., q.h), x.group, F(12., REG), white(0.42), Al::Rt);
            if o.clicked { run = Some(i) }
        }
        if n == 0 { ui.c.text(v, if typed { "Nothing found" } else { "No apps of this sort" }, F(15., MED), white(0.6), Al::C); }
        ui.scroll_end(id, v, full);
        ui.c.clip_window(p, K);
        ui.c.pop();
        // ---- the three dots
        if self.menu {
            let l = [("App Store", "f-apps"), ("Applications in Finder", "folder"), ("Spotlight", "search"), ("Dock Settings", "settings")];
            let m = r(bar.right() - 236., bar.bottom() - 8., 214., l.len() as f32 * 34. + 14.);
            ui.c.shadow(m, 20., 24., 8., Col::BLACK.a(0.4));
            ui.c.rr(m, 20., Col(48, 49, 52, 250));
            ui.c.stroke(m, 20., 0.6, white(0.16));
            for (i, (t, s)) in l.iter().enumerate() {
                let q = r(m.x + 7., m.y + 7. + i as f32 * 34., m.w - 14., 34.);
                let o = ui.click(hid("spdot", i), q);
                if o.hover { ui.c.rr(q, 14., white(0.12)) }
                ui.c.sym_w(s, q.x + 20., q.cy(), 16., white(0.9), 1.9);
                ui.c.text(r(q.x + 40., q.y, q.w - 44., q.h), t, F(13.6, MED), white(0.96), Al::L);
                if o.clicked { ui.cx.send(Cmd::Dismiss); ui.cx.send(match i { 0 => Cmd::App("store".into(), String::new()), 1 => Cmd::Finder("apps:".into()), 2 => Cmd::Show(Popup::Spotlight), _ => Cmd::Settings("Desktop & Dock".into()) }) }
            }
            if ui.i.released && !m.inset(-4.).has(ui.i.mouse) && !R::center(bar.right() - 46.5, bar.cy(), 40., 40.).has(ui.i.mouse) { self.menu = false }
            if m.has(ui.i.mouse) { run = None }
        }
        if moving { ui.c.pop_scaled(0.72 + 0.28 * s, p.cx(), p.y) }
        if let Some(a) = menu {
            let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
            let mut l = vec![Item::new("Open", Self::start(&a)).i("external-link")];
            if !matches!(a.key.as_str(), "finder" | "settings" | "sysmon") { l.push(if ui.cx.cfg.pinned(&a.key) { Item::new("Remove from Dock", Cmd::Unpin(a.key.clone())) } else { Item::new("Keep in Dock", Cmd::Pin(a.pin())) }.i("dock")) }
            l.push(Item::new("Show in Applications", Cmd::Finder("apps:".into())).i("folder"));
            ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))))
        }
        if let Some(i) = run {
            if let Some(a) = top.iter().chain(&all).nth(i).filter(|_| i < top.len() || !typed) { ui.cx.send(Cmd::Dismiss); ui.cx.send(Self::start(a)) }
            else if let Some(h) = rest.get(i - top.len().min(i)) { self.run(ui, *h) }
        }
    }
    fn start(a: &App) -> Cmd { match a.key.as_str() { "finder" => Cmd::Finder("".into()), "settings" => Cmd::Settings("".into()), "sysmon" => Cmd::SysMon, _ => Cmd::Launch(a.key.clone(), a.path.clone()) } }
}
