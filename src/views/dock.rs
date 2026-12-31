use crate::config::{DockPos, Fam, Pin};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub struct DItem {
    pub key: String,
    pub name: String,
    pub path: String,
    pub kind: Kind,
    pub wins: Vec<isize>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Pin,
    Run,
    Sep,
    Min,
    Trash,
}
#[derive(Default)]
pub struct Dock {
    pub bounce: HashMap<String, f32>,
    pub hide: f32,
    pub reveal: bool,
    drag: Option<(usize, bool)>,
    /// Last drawn icon centres in screen points, used as minimise targets
    pub spots: HashMap<String, (f32, f32, f32)>,
    linger: f32,
    /// The button rests on an icon: which one, since when. Below 0 its menu is out and the click is spent
    hold: (usize, f32),
    /// The glass itself, in points from the window's corner
    pub shelf: Option<R>,
    /// While dragging: resting on another icon, and for how long
    over: Option<(usize, f32)>,
    /// The wheel over an icon makes its app louder: which one, and how long that is still said
    loud: (usize, f32),
    /// The icon the pointer rests on, and since when
    rest: (String, f32),
    /// Rain or snow on the glass
    sky: super::rain::Sky,
    /// The dust itself, and the icon that is being wiped: its key, what is left on it, and where the pointer was
    dust: Option<std::rc::Rc<Pixmap>>,
    wiped: Option<(String, std::rc::Rc<Pixmap>, (f32, f32))>,
}
/// After so many days without being opened, dust begins to settle on an app.
pub const DUSTY: u16 = 60;
impl Dock {
    /// Lets the weather go on by itself for a moment, for pictures.
    pub fn pass(&mut self, ui: &mut Ui, dt: f32) {
        let Some((f, much)) = super::rain::posed() else { return };
        let b = Self::bounds(ui.cx);
        let Some(q) = self.shelf else { return };
        self.sky.step(ui, q, 26., f, much, dt, &[])
    }
    /// The dust on one icon. Rubbing over it takes it away.
    fn dusty(&mut self, ui: &mut Ui, it: &DItem, q: R, d: f32, days: u16) {
        let full = self.dust.get_or_insert_with(|| std::rc::Rc::new(super::rain::dust(112))).clone();
        // icons keep a little distance from the edge of their square
        let b = r(q.x + d * 0.098, q.y + d * 0.085, d * 0.804, d * 0.804);
        let m = ui.i.mouse;
        let near = ui.i.inside && b.inset(-3.).has(m) && self.drag.is_none();
        let mine = self.wiped.as_ref().is_some_and(|w| w.0 == it.key);
        if near && !mine { self.wiped = Some((it.key.clone(), full.clone(), m)) }
        let mut pic = full;
        if let Some((k, p, was)) = self.wiped.as_mut().filter(|w| w.0 == it.key) {
            let way = (m.0 - was.0).hypot(m.1 - was.1);
            // resting on it doesn't wipe, moving does
            if near && way > 1.2 {
                let mut c = (**p).clone();
                let left = super::rain::wipe(&mut c, (m.0 - b.x) / b.w, (m.1 - b.y) / b.h, 0.27);
                (*p, *was) = (std::rc::Rc::new(c), m);
                if left < 0.22 { ui.cx.send(Cmd::App("dusted".into(), k.clone())); ui.cx.sys.unused.remove(k); }
            }
            pic = p.clone()
        }
        // it settles over months
        let thick = 0.42 + 0.58 * ((days - DUSTY) as f32 / 150.).min(1.);
        ui.c.image_rr(&pic, b, d * 0.182, thick)
    }
}
/// How the Dock swells under the pointer, measured on a recording of 1,900 pictures. Everything on it, dividers too, moves
/// away from the pointer along one sine, and the pointer itself is the point that stays.
pub struct Swell { at: f32, reach: f32, push: f32, grow: f32 }
impl Swell {
    /// `sz` is an icon at rest, `gap` the room between two, `big` the largest an icon gets, `k` how far along it is.
    pub fn new(at: f32, sz: f32, gap: f32, big: f32, k: f32) -> Swell {
        let peak = (big / sz).max(1.);
        let reach = 3.14 * (sz + gap);
        Swell { at, reach, push: (peak - 1.) * sz / (sz + gap) * 2. * reach / std::f32::consts::PI * k, grow: (peak - 1.) * k }
    }
    fn way(&self, x: f32) -> f32 { ((x - self.at) / self.reach).clamp(-1., 1.) * std::f32::consts::FRAC_PI_2 }
    /// Where something is that rests at `x`.
    pub fn at(&self, x: f32) -> f32 { x + self.push * self.way(x).sin() }
    /// How many times larger an icon is that rests there.
    pub fn size(&self, x: f32) -> f32 { 1. + self.grow * self.way(x).cos() }
}
/// How long an icon rests on another before the two make a folder.
const REST: f32 = 0.22;
pub fn items(cx: &Cx) -> Vec<DItem> {
    let s = &cx.sys;
    // a folder is as open as the apps in it
    let wins = |k: &str| {
        let f = cx.cfg.dock_folders.get(k);
        s.windows.iter().chain(s.desks.iter().enumerate().filter(|d| d.0 != s.desk).flat_map(|d| &d.1.1)).filter(|w| w.key == k || f.is_some_and(|f| f.iter().any(|p| p.key == w.key))).map(|w| w.id).collect::<Vec<_>>()
    };
    let mk = |k: &str, n: &str, p: &str, kind: Kind| DItem { key: k.into(), name: n.into(), path: p.into(), kind, wins: wins(k) };
    let mut v = vec![mk("finder", cx.th.app_name("finder"), "", Kind::Pin), mk("apps", cx.th.app_name("apps"), "", Kind::Pin)];
    for p in &cx.cfg.dock_pins {
        v.push(mk(&p.key, &p.name, &p.path, Kind::Pin))
    }
    v.push(mk("settings", cx.th.app_name("settings"), "", Kind::Pin));
    let mut extra = vec![];
    if cx.cfg.dock_recents {
        for w in s.windows.iter().chain(s.desks.iter().enumerate().filter(|d| d.0 != s.desk).flat_map(|d| &d.1.1)) {
            if !v.iter().chain(extra.iter()).any(|i: &DItem| i.key == w.key) && !cx.cfg.pinned(&w.key) && w.key != "about" && w.key != "setup" {
                extra.push(mk(&w.key, &w.app, &w.exe, Kind::Run))
            }
        }
    }
    extra.sort_by(|a, b| a.key.cmp(&b.key));
    if !extra.is_empty() {
        v.push(mk("sep1", "", "", Kind::Sep));
        v.extend(extra);
    }
    v.push(mk("sep2", "", "", Kind::Sep));
    for w in s.windows.iter().filter(|w| w.min).take(8) {
        v.push(DItem { key: format!("min:{}", w.id), name: w.title.clone(), path: w.exe.clone(), kind: Kind::Min, wins: vec![w.id] })
    }
    if cx.th.fam == Fam::Gnome {
        // the dash is just apps, with the app grid button last
        v.retain(|i| i.kind != Kind::Min && i.key != "sep2" && i.key != "apps");
        v.push(mk("apps", cx.th.app_name("apps"), "", Kind::Pin));
        return v;
    }
    v.push(mk("trash", cx.th.app_name("trash"), "", Kind::Trash));
    v
}
/// Room above, below and beside the icons. Looks give it from the tile's edge, which sits a little inside the icon.
fn pads(th: &crate::theme::Theme, sz: f32) -> (f32, f32, f32) {
    let i = sz * 0.09;
    ((th.dock_top - i).max(1.), (th.dock_bot - i).max(3.), (th.dock_side - i).max(1.))
}
/// How many messages wait, at the corner of iSender's icon.
pub fn badge(ui: &mut Ui, q: R) {
    let n = ui.cx.sys.unread;
    if n == 0 {
        return;
    }
    let t = if n > 99 { "99+".to_string() } else { n.to_string() };
    let h = (q.w * 0.36).clamp(13., 22.);
    let f = F(h * 0.64, SEMI);
    let w = (measure(&t, f) + h * 0.55).max(h);
    let b = r((q.right() - w * 0.72).min(q.right() - w + 5.), q.y - h * 0.12, w, h);
    ui.c.rr(b, h / 2., rgb(0xff3b30));
    ui.c.text(b, &t, f, Col::WHITE, Al::C);
}
/// Mavericks' shelf: a sheet of frosted glass seen from slightly above, with a polished front edge.
fn glass_shelf(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    let lean = 30.;
    let t = th.glass_dock.tint;
    let n = 24;
    let bd = ui.bd.clone();
    for i in 0..n {
        let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let dx = lean * (1. - (a + b) / 2.);
        let row = r(q.x + dx, q.y + q.h * a, q.w - 2. * dx, q.h * (b - a));
        ui.c.push(row, 1.);
        ui.c.glass(row.inset(-3.), 0., &bd, Glass { tint: t.mix(Col::WHITE, 0.30 * a), ..th.glass_dock });
        ui.c.pop()
    }
    let e = [(q.x + lean, q.y), (q.right() - lean, q.y)];
    ui.c.line(&e, 0.8, Col::WHITE.a(0.55));
    ui.c.line(&[e[0], (q.x, q.bottom() - 4.)], 0.9, Col::WHITE.a(0.45));
    ui.c.line(&[e[1], (q.right(), q.bottom() - 4.)], 0.9, Col::WHITE.a(0.45));
    ui.c.rr_grad(r(q.x, q.bottom() - 5., q.w, 5.), 1.5, Col::WHITE.a(0.95), rgb(0x8fa2b8).a(0.9), false);
}
impl Dock {
    pub fn bounds(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let t = (if cx.cfg.dock_mag { cx.cfg.dock_mag_size.max(cx.cfg.dock_size) } else { cx.cfg.dock_size }) + 84.;
        match cx.cfg.dock_pos {
            DockPos::Bottom => r(0., h - t, w, t),
            DockPos::Left => r(0., cx.th.bar_h, t + 90., h - cx.th.bar_h),
            DockPos::Right => r(w - t - 90., cx.th.bar_h, t + 90., h - cx.th.bar_h),
        }
    }
    /// Space the dock reserves at its screen edge.
    pub fn reserve(cx: &Cx) -> f32 {
        if cx.th.fam.panel() {
            use crate::config::{PanelHide, PanelPos};
            // one that moves out of the way, or floats, takes no room from the windows
            return if cx.cfg.panel_hide != PanelHide::Never || cx.cfg.panel_pos == PanelPos::Set { 0. } else { cx.th.panel_h };
        }
        if Self::auto(cx) {
            0.
        } else {
            { let (s, t) = (Self::icon(cx), &cx.th); s + pads(t, s).0 + pads(t, s).1 + 2. * t.dock_edge + 1. }
        }
    }
    /// GNOME keeps its dash for the overview unless told otherwise.
    pub fn auto(cx: &Cx) -> bool {
        cx.cfg.dock_autohide || (cx.th.fam == Fam::Gnome && !cx.cfg.gnome_dash)
    }
    fn icon(cx: &Cx) -> f32 {
        let n = items(cx).len() as f32;
        let len = if cx.cfg.dock_pos == DockPos::Bottom { cx.screen.0 } else { cx.screen.1 - 60. };
        cx.cfg.dock_size.min((len - 60.) / (n + 0.5) - 4.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let cfg = ui.cx.cfg.clone();
        let b = Self::bounds(ui.cx);
        let its = items(ui.cx);
        let sz = Self::icon(ui.cx);
        let pos = cfg.dock_pos;
        let vert = pos != DockPos::Bottom;
        let (sw, sh) = ui.cx.screen;
        let gap = (sz * th.dock_gap).max(2.);
        let (top, pad, side) = pads(&th, sz);
        let tall = sz + top + pad;
        let edge = th.dock_edge;
        // auto-hide slide
        let inside = ui.i.inside;
        let auto = Self::auto(ui.cx);
        let want_hide = auto && !self.reveal && !inside && self.drag.is_none();
        if inside || !auto {
            self.linger = 0.45
        } else if self.linger > 0. {
            self.linger -= ui.dt;
            ui.m.animating = true;
        }
        self.hide = ui.anim(hid("dockhide", 0), if want_hide && self.linger <= 0. { 1. } else { 0. }, 13.);
        let off = self.hide * (tall + edge + 12.);
        // Axis helpers: `a` runs along the dock, `o` is distance from the screen edge.
        let at = |a: f32, o: f32| -> (f32, f32) {
            match pos {
                DockPos::Bottom => (a, sh - o),
                DockPos::Left => (o, a),
                DockPos::Right => (sw - o, a),
            }
        };
        let m = ui.i.mouse;
        let (ma, mo) = match pos {
            DockPos::Bottom => (m.0, sh - m.1),
            DockPos::Left => (m.1, m.0),
            DockPos::Right => (m.1, sw - m.0),
        };
        // ---- layout
        let base: Vec<f32> = its
            .iter()
            .map(|i| {
                let g = ui.anim_from(hid(&i.key, 77), if ui.m.age < 0.2 { 1. } else { 0. }, 1., 14.);
                g * if i.kind == Kind::Sep { sz * th.dock_sep } else { sz + gap }
            })
            .collect();
        let total: f32 = base.iter().sum();
        let mid = if vert { th.bar_h + (sh - th.bar_h) / 2. } else { sw / 2. };
        let start = mid - total / 2.;
        // it begins where the pointer comes onto the shelf, and stays as long as it is on an icon that has grown out of it
        let was = ui.m.anim.get(&hid("mag", 0)).copied().unwrap_or(0.);
        let on = inside && mo < tall + edge + if cfg.dock_mag && was > 0. { cfg.dock_mag_size * 0.45 } else { 0. } && self.hide < 0.5;
        let want = on && cfg.dock_mag && th.fam == Fam::Mac && self.drag.is_none();
        // 0.14 seconds up or down, soft at both ends; it may turn around anywhere on the way
        let p = if cfg.calm() { want as u8 as f32 } else { (was + if want { ui.dt } else { -ui.dt } / 0.14).clamp(0., 1.) };
        if p != was || p > 0. && p < 1. { ui.m.animating = true }
        ui.m.anim.insert(hid("mag", 0), p);
        let mag = p * p * (3. - 2. * p);
        let len: f32;
        let (mids, size, left) = {
            let f = Swell::new(ma, sz, gap, cfg.dock_mag_size, mag);
            let (mut mids, mut size, mut a) = (vec![], vec![], start);
            for (i, w) in base.iter().enumerate() {
                let c = a + w / 2.;
                mids.push(f.at(c));
                size.push(if its[i].kind == Kind::Sep { *w } else { (w - gap).max(0.) * f.size(c) + gap });
                a += w
            }
            len = f.at(a) - f.at(start);
            (mids, size, f.at(start))
        };
        // ---- shelf
        let o0 = edge - off;
        let o1 = o0 + tall;
        let (p, q) = (at(left - side, o1), at(left + len + side, o0));
        let shelf = r(p.0.min(q.0), p.1.min(q.1), (q.0 - p.0).abs(), (q.1 - p.1).abs());
        self.shelf = (self.hide < 0.9).then_some(shelf);
        if auto {
            // invisible strip that wakes the hidden dock
            let s = match pos {
                DockPos::Bottom => r(0., sh - 2., sw, 2.),
                DockPos::Left => r(0., b.y, 2., b.h),
                DockPos::Right => r(sw - 2., b.y, 2., b.h),
            };
            ui.c.rect(s, Col(0, 0, 0, 1));
        }
        if self.hide > 0.995 {
            return;
        }
        let rad = tall * th.dock_r;
        let stand = th.aqua() && pos == DockPos::Bottom;
        if stand {
            glass_shelf(ui, r(shelf.x, sh - 48. + off, shelf.w, 48.))
        } else if th.flat() {
            // grows out of the screen's edge, so that side has neither corners nor a line
            let s = match pos {
                DockPos::Bottom => r(shelf.x, shelf.y, shelf.w, shelf.h + 10.),
                DockPos::Left => r(shelf.x - 10., shelf.y, shelf.w + 10., shelf.h),
                DockPos::Right => r(shelf.x, shelf.y, shelf.w + 10., shelf.h),
            };
            let bd = ui.bd.clone();
            ui.c.push(r(0., 0., sw, sh), 1.);
            ui.c.glass(s, rad, &bd, th.glass_dock);
            ui.c.stroke(s, rad, 0.8, Col::WHITE.a(if th.dark { 0.16 } else { 0.24 }));
            ui.c.stroke(s.inset(-0.6), rad + 0.6, 0.6, Col::BLACK.a(0.14));
            ui.c.pop()
        } else {
            ui.panel(shelf, rad, th.glass_dock);
            if th.look == crate::looks::Look::SimpleOS {
                // a purple edge that fades away from the Dock
                for (d, w, a) in [(0., 1.6, 0.95), (1.8, 2., 0.40), (3.8, 2.4, 0.18), (6.2, 3., 0.07)] {
                    ui.c.stroke(shelf.inset(-d), rad + d, w, rgb(0x8a5cff).a(a))
                }
            }
        }
        // ---- the weather outside
        let sky = if cfg.rain && th.liquid && !cfg.lite && !cfg.calm() && pos == DockPos::Bottom && ui.cx.sys.battery.is_none_or(|b| b.1) { crate::weather::now(cfg.city_at).and_then(|n| super::rain::falls(n.code)) } else { None };
        let sky = sky.or_else(super::rain::posed);
        match sky {
            Some((f @ super::rain::Fall::Snow, much)) => self.sky.draw(ui, shelf, rad, f, much, &[]),
            None => self.sky.dry(),
            _ => {}
        }
        // ---- icons
        let mut label: Option<(String, f32, f32)> = None;
        let mut on = String::new();
        let act = ui.cx.sys.active;
        let mut drop_ix = None;
        if !ui.i.down && !ui.i.released { self.hold = (0, 0.) }
        let open = super::menu::OF.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !open.is_empty() {
            // look again soon whether the menu is still there
            ui.m.blink = true;
            ui.m.pace = 0.08
        }
        self.spots.clear();
        for (n, it) in its.iter().enumerate() {
            let (w, c) = (size[n], mids[n]);
            if it.kind == Kind::Sep {
                if stand {
                    // a crossing painted on the shelf
                    for i in 0..5 {
                        let (y0, y1) = (sh - 44. + off + i as f32 * 8.6, sh - 44. + off + i as f32 * 8.6 + 4.4);
                        ui.c.rect(r(c - 1.6 - i as f32 * 0.25, y0, 3.2 + i as f32 * 0.5, y1 - y0), Col::WHITE.a(0.55))
                    }
                    continue;
                }
                let (x0, y0) = at(c, o0 + tall * 0.13);
                let (x1, y1) = at(c, o0 + tall * 0.87);
                ui.c.line(&[(x0, y0), (x1, y1)], 0.8, th.text.a(if th.fam == Fam::Mac { 0.45 } else { 0.20 }));
                continue;
            }
            let d = (w - gap).max(1.);
            let mut lift = 0.;
            if let Some(t) = self.bounce.get_mut(&it.key) {
                *t += ui.dt;
                let ph = *t / 0.62;
                lift = (ph.fract() * std::f32::consts::PI).sin() * sz * 0.52;
                ui.m.animating = true;
                if (*t > 0.62 && !it.wins.is_empty() && ph.fract() < 0.12) || *t > 0.62 * 5. {
                    self.bounce.remove(&it.key);
                    lift = 0.;
                }
            }
            let oc = o0 + pad + d / 2. + lift;
            let (x, y) = at(c, oc);
            let q = R::center(x, y, d, d);
            self.spots.insert(it.key.clone(), (x, y, d));
            for p in cfg.dock_folders.get(&it.key).into_iter().flatten() {
                self.spots.insert(p.key.clone(), (x, y, d));
            }
            for w in &it.wins {
                self.spots.entry(format!("w:{w}")).or_insert((x, y, d));
            }
            let hit = match pos {
                DockPos::Bottom => r(q.x - gap / 2., q.y, q.w + gap, q.h + pad + edge),
                _ => q.inset(-gap / 2.),
            };
            let mut resp = ui.click(hid(&it.key, 5), hit);
            let talks = th.fam == Fam::Mac && open == it.key;
            if stand && lift < 0.5 && it.kind != Kind::Min {
                // what stands on glass is mirrored in it
                let foot = q.bottom() - d * 0.09;
                let (kk, st, dk) = (if it.key == "trash" && ui.cx.sys.trash > 0 { "trash-full" } else { &it.key }, cfg.icon_style, th.dark);
                ui.c.push(r(q.x, foot, q.w, (sh - 5. + off - foot).max(0.)), 0.26);
                ui.cx.icons.flip = true;
                ui.cx.icons.app(ui.c, kk, &it.name, &it.path, r(q.x, foot - d * 0.09, d, d), 1., st, dk);
                ui.cx.icons.flip = false;
                ui.c.pop()
            }
            let dragging = self.drag.map_or(false, |g| g.0 == n);
            let key = if it.key == "trash" && ui.cx.sys.trash > 0 { "trash-full" } else if it.kind == Kind::Min { "" } else { &it.key };
            let op = if dragging { 0.25 } else { 1. };
            let (st, dk) = (cfg.icon_style, th.dark);
            if it.kind == Kind::Min {
                let w0 = ui.cx.sys.windows.iter().find(|w| w.id == it.wins[0]).cloned().unwrap_or_default();
                let k = w0.key.clone();
                ui.c.rr(q.inset(d * 0.10), 5., if dk { rgb(0x2c2c30) } else { rgb(0xf4f5f7) });
                ui.c.stroke(q.inset(d * 0.10), 5., 0.6, Col::BLACK.a(0.25));
                for i in 0..3 {
                    ui.c.circle(q.x + d * (0.17 + 0.075 * i as f32), q.y + d * 0.18, d * 0.024, [rgb(0xff5f57), rgb(0xfebc2e), rgb(0x28c840)][i]);
                }
                ui.cx.icons.app(ui.c, &k, &w0.app, &w0.exe, R::center(q.cx(), q.cy() + d * 0.05, d * 0.52, d * 0.52), 1., st, dk);
            } else {
                if st == crate::config::IconStyle::Clear && th.liquid && !cfg.lite && !matches!(it.kind, Kind::Trash | Kind::Sep) && op > 0.5 {
                    // behind clear icons the picture is softer than in the rest of the Dock
                    let t = r(q.x + q.w * 0.09, q.y + q.h * 0.08, q.w * 0.82, q.h * 0.82);
                    let bd = ui.bd.clone();
                    ui.c.glass(t, q.w * 0.184, &bd, Glass { tint: th.glass_dock.tint, lens: 0., rim: 0., side: 0., frost: 1., sat: th.glass_dock.sat })
                }
                if it.kind == Kind::Trash && th.liquid {
                    // clear plastic over a white window needs some shade to be seen
                    let s = ui.c.s;
                    let l = ui.bd.luma(q.x * s, q.y * s, q.w * s, q.h * s);
                    if l > 0.7 { ui.c.shadow(r(q.x + d * 0.25, q.y + d * 0.16, d * 0.50, d * 0.72), d * 0.10, d * 0.10, d * 0.02, Col::BLACK.a(0.42 * ((l - 0.7) / 0.2).min(1.) * op)) }
                }
                ui.cx.icons.app(ui.c, key, &it.name, &it.path, q, op, st, dk);
                if it.key == "isender" {
                    badge(ui, q)
                }
                let days = ui.cx.sys.unused.get(&it.key).copied().unwrap_or(0);
                if cfg.dust && days >= DUSTY && it.wins.is_empty() && op > 0.5 { self.dusty(ui, it, q, d, days) }
            }
            // holding the button is as good as the right one
            if resp.held && self.drag.is_none() && it.kind != Kind::Sep {
                if self.hold.0 != n + 1 { self.hold = (n + 1, 0.) }
                if self.hold.1 >= 0. {
                    self.hold.1 += ui.dt;
                    ui.m.animating = true;
                    if self.hold.1 > 0.45 { self.hold.1 = -1.; resp.right = true }
                }
            }
            if self.hold == (n + 1, -1.) && resp.clicked { resp.clicked = false }
            if (resp.held || talks) && self.drag.is_none() {
                let i = q.inset(d * 0.09);
                ui.c.rr(i, i.w * 0.225, Col::BLACK.a(if it.kind == Kind::Trash { 0. } else if th.liquid { 0.48 } else { 0.28 }));
            }
            if cfg.dock_indicators && !it.wins.is_empty() && it.kind != Kind::Min {
                if stand {
                    // a lamp in the shelf's front edge
                    ui.c.shadow(R::center(c, sh - 3. + off, 12., 3.), 1.5, 8., 0., rgb(0x9fd4ff).a(0.9));
                    ui.c.rr(R::center(c, sh - 3. + off, 12., 2.6), 1.3, rgb(0xeaf6ff));
                }
                let (dx, dy) = if stand { (-50., -50.) } else { at(c, o0 + (pad + sz * 0.09) * if th.liquid { 0.35 } else { 0.24 }) };
                let ink = if th.fam == Fam::Gnome { Col::WHITE } else { th.text };
                let ink = if st == crate::config::IconStyle::Clear && th.liquid { Col(236, 240, 242, 255) } else { ink };
                ui.c.circle(dx, dy, 2., if th.fam == Fam::Mac { Col(ink.0, ink.1, ink.2, 225) } else if it.wins.contains(&act) { ink } else { ink.a(0.62) });
            }
            // dragging pins to reorder, or off the dock to remove
            if it.kind == Kind::Pin && n >= 2 && it.key != "settings" && resp.held && self.drag.is_none() {
                let (dx, dy) = (m.0 - ui.m.press_at.0, m.1 - ui.m.press_at.1);
                if dx * dx + dy * dy > 60. {
                    self.drag = Some((n, false))
                }
            }
            if self.drag.is_some() && (ma - c).abs() < w / 2. {
                drop_ix = Some(n);
                // resting on the middle of another app offers a folder
                let mine = self.drag.is_some_and(|g| g.0 == n);
                let from = self.drag.and_then(|g| its.get(g.0)).is_some_and(|i| !i.key.starts_with("folder:"));
                if from && !mine && it.kind == Kind::Pin && n >= 2 && it.key != "settings" && (ma - c).abs() < w * 0.28 && mo < o0 + tall + 6. {
                    let t = match self.over { Some((k, t)) if k == n => t + ui.dt, _ => 0. };
                    self.over = Some((n, t));
                    let e = (t / REST).min(1.);
                    let b = q.inset(d * (0.09 - 0.13 * e));
                    ui.c.rr(b, b.w * 0.24, Col::WHITE.a(0.30 * e));
                    ui.c.stroke(b, b.w * 0.24, 1.6, Col::WHITE.a(0.8 * e));
                } else {
                    self.over = None
                }
            }
            if resp.hover && self.drag.is_none() && open.is_empty() && self.hold.1 >= 0. {
                let (lx, ly) = at(c, o0 + pad + d + 13.);
                on = it.key.clone();
                if self.rest.0 != it.key { self.rest = (it.key.clone(), 0.) }
                if cfg.dock_peek && !it.wins.is_empty() && it.kind != Kind::Min && self.rest.1 >= 0. && pos == DockPos::Bottom {
                    self.rest.1 += ui.dt;
                    ui.m.animating = true;
                    if self.rest.1 > 0.5 { self.rest.1 = -1.; ui.cx.send(Cmd::App("peek".into(), it.key.clone())) }
                }
                let mut name = if it.name.is_empty() { it.key.clone() } else { it.name.clone() };
                // the wheel makes this app louder or quieter, and only this one
                let end = |s: &str| s.rsplit(['\\', '/']).next().unwrap_or(s).to_lowercase();
                let exe = ui.cx.sys.windows.iter().find(|w| it.wins.contains(&w.id)).map(|w| end(&w.exe)).filter(|e| !e.is_empty());
                let voice = exe.and_then(|e| ui.cx.sys.voices.iter().position(|v| end(&v.exe) == e));
                if ui.i.wheel != 0. && cfg.dock_wheel && !it.wins.is_empty() {
                    self.loud = (n, 1.6);
                    if let Some(i) = voice {
                        let v = &mut ui.cx.sys.voices[i];
                        v.volume = (v.volume + ui.i.wheel * 0.05).clamp(0., 1.);
                        let c = Cmd::AppVolume(v.key.clone(), v.volume);
                        ui.cx.send(c)
                    }
                }
                if self.loud.0 == n && self.loud.1 > 0. {
                    self.loud.1 -= ui.dt;
                    ui.m.animating = true;
                    name = match voice { Some(i) => format!("{name} · {:.0} %", ui.cx.sys.voices[i].volume * 100.), None => format!("{name} · no sound") }
                }
                label = Some((name, lx, ly))
            }
            if resp.clicked && self.drag.is_none() {
                self.press(ui, it)
            }
            if resp.middle {
                another(ui.cx, it)
            }
            if resp.right {
                let (lx, ly) = at(c, o0 + pad + d + 8.);
                let up = pos == DockPos::Bottom;
                let menu = context(ui.cx, it);
                let s = ui.c.s;
                let who = if th.fam != Fam::Mac { "dock" } else { match pos { DockPos::Bottom => "dock-b", DockPos::Left => "dock-l", DockPos::Right => "dock-r" } };
                *super::menu::OF.lock().unwrap_or_else(|e| e.into_inner()) = it.key.clone();
                ui.cx.send(Cmd::Show(Popup::Menu(who.into(), menu, (lx * s, ly * s, up))));
            }
        }
        if on.is_empty() { self.rest.0.clear() }
        *super::peek::OVER.lock().unwrap_or_else(|e| e.into_inner()) = on;
        if let Some((f @ super::rain::Fall::Rain, much)) = sky {
            let l: Vec<_> = self.spots.values().copied().collect();
            self.sky.draw(ui, shelf, rad, f, much, &l)
        }
        // ---- drag in progress
        if let Some((n, _)) = self.drag {
            let away = mo > sz * 2.0;
            let it = &its[n];
            let d = sz * 1.12;
            ui.cx.icons.app(ui.c, &it.key, &it.name, &it.path, R::center(m.0, m.1, d, d), if away { 0.7 } else { 0.95 }, cfg.icon_style, th.dark);
            let into = self.over.filter(|o| !away && o.1 >= REST).and_then(|o| its.get(o.0));
            if away {
                label = Some(("Remove".into(), m.0, m.1 - d * 0.7));
            } else if let Some(t) = into {
                let (lx, ly) = at(m.0, o1 + 22.);
                label = Some((if t.key.starts_with("folder:") { format!("Add to {}", t.name) } else { "Make a Folder".into() }, lx, ly));
            }
            ui.m.animating = true;
            if !ui.i.down {
                if away {
                    ui.cx.send(Cmd::Unpin(it.key.clone()))
                } else if let Some(t) = into {
                    ui.cx.send(Cmd::PinInto(it.key.clone(), t.key.clone()))
                } else if let Some(t) = drop_ix {
                    ui.cx.send(Cmd::MovePin(it.key.clone(), t.saturating_sub(2)))
                }
                self.drag = None;
                self.over = None
            }
        }
        // the pictures of its windows say the name already
        if super::peek::SHOWN.load(std::sync::atomic::Ordering::Relaxed) > 0 { label = None }
        if let Some((s, x, y)) = label {
            let mac = th.fam == Fam::Mac;
            let f = F(if th.liquid { 14. } else { 13. }, REG);
            let s = fit(&s, f, 260., true);
            let (w, h, tail) = if th.liquid { (measure(&s, f) + 28., 26., 6.) } else { (measure(&s, f) + 22., 24., if mac { 6. } else { 0. }) };
            // the point ends eight points off the icon
            let (x, y) = match pos {
                DockPos::Bottom => (x, y + 5.),
                DockPos::Left => (x - 5., y),
                DockPos::Right => (x + 5., y),
            };
            let q = match pos {
                DockPos::Bottom => R::center(x.clamp(w / 2. + 4., sw - w / 2. - 4.), y - tail - h / 2., w, h),
                DockPos::Left => r(x + tail, y - h / 2., w, h),
                DockPos::Right => r(x - tail - w, y - h / 2., w, h),
            };
            if mac {
                let (bd, g) = (ui.bd.clone(), th.glass_menu);
                let (g, k, line) = if th.liquid {
                    // measured from the owner's pictures: nearly clear, a little lighter than what is under it, and so in both modes
                    let tint = if th.dark { rgb(0xc3c3c5).a(0.235) } else { rgb(0xdfe0e0).a(0.76) };
                    let g = if ui.cx.cfg.solid || ui.cx.cfg.lite { g } else { Glass { tint, sat: 1.25, ..g } };
                    (Glass { lens: 1., frost: 0.3, rim: if th.dark { 0.55 } else { 1. }, ..g }, h / 2., Col::BLACK.a(if th.dark { 0.55 } else { 0.30 }))
                } else { (Glass { lens: 0., rim: 0., ..g }, 5., Col::BLACK.a(if th.dark { 0.55 } else { 0.22 })) };
                ui.c.shadow(q, k, 10., 2., Col::BLACK.a(if th.liquid { 0.10 } else { 0.20 }));
                ui.c.speech(q, k, (x, y), &bd, g, line)
            } else {
                ui.panel(q, 6., Glass { lens: 0.2, ..th.glass_menu })
            }
            ui.c.text(q, &s, f, th.text, Al::C);
        }
        // Right-click on the shelf itself
        if ui.i.right && ui.hot(shelf) && !self.spots.values().any(|s| R::center(s.0, s.1, s.2, s.2).has(m)) {
            let c = &cfg;
            let menu = vec![
                Item::set(if c.dock_autohide { "Turn Hiding Off" } else { "Turn Hiding On" }, |c| c.dock_autohide = !c.dock_autohide),
                Item::set(if c.dock_mag { "Turn Magnification Off" } else { "Turn Magnification On" }, |c| c.dock_mag = !c.dock_mag),
                Item::sub("Position on Screen", vec![
                    Item::set("Left", |c| c.dock_pos = DockPos::Left).on(c.dock_pos == DockPos::Left),
                    Item::set("Bottom", |c| c.dock_pos = DockPos::Bottom).on(c.dock_pos == DockPos::Bottom),
                    Item::set("Right", |c| c.dock_pos = DockPos::Right).on(c.dock_pos == DockPos::Right),
                ]),
                Item::sep(),
                Item::new("Dock Settings…", Cmd::Settings("Desktop & Dock".into())),
            ];
            let s = ui.c.s;
            ui.cx.send(Cmd::Show(Popup::Menu("dock".into(), menu, (m.0 * s, (sh - o1 - 6.) * s, pos == DockPos::Bottom))));
        }
    }
    fn press(&mut self, ui: &mut Ui, it: &DItem) {
        let bounce = ui.cx.cfg.dock_bounce && !ui.cx.cfg.calm();
        let cmd = match (it.kind, it.key.as_str()) {
            (Kind::Trash, _) => Cmd::Finder("trash:".into()),
            (_, "apps") => Cmd::Show(Popup::Launchpad),
            (_, k) if k.starts_with("folder:") => Cmd::Show(Popup::Folder(k.into(), self.spots.get(k).map_or((0., 0.), |s| (s.0, s.1 - s.2 / 2.)))),
            (Kind::Min, _) => Cmd::Activate(it.wins[0]),
            _ if !it.wins.is_empty() => {
                // sys.windows is in z-order, so the first match is the app's front window
                let w = &ui.cx.sys.windows;
                let t = w.iter().find(|w| w.key == it.key && !w.min).or_else(|| w.iter().find(|w| w.key == it.key));
                let id = t.map_or(it.wins[0], |w| w.id);
                // already in front, with more windows behind it: they fan out to choose from
                if id == ui.cx.sys.active && it.wins.len() > 1 { Cmd::App("peek".into(), it.key.clone()) } else { Cmd::Activate(id) }
            }
            (_, "finder") => Cmd::Finder("".into()),
            (_, "settings") => Cmd::Settings("".into()),
            (_, "sysmon") => Cmd::SysMon,
            _ => {
                if bounce {
                    self.bounce.insert(it.key.clone(), 0.);
                    ui.m.animating = true;
                }
                Cmd::Launch(it.key.clone(), it.path.clone())
            }
        };
        ui.cx.send(cmd)
    }
}
/// The middle button: one more window of the app.
pub fn another(cx: &mut Cx, it: &DItem) {
    if it.key.starts_with("folder:") || matches!(it.kind, Kind::Trash | Kind::Min | Kind::Sep) {
        return;
    }
    cx.send(match it.key.as_str() {
        "finder" => Cmd::Finder("".into()),
        "apps" => Cmd::Show(Popup::Launchpad),
        "settings" => Cmd::Settings("".into()),
        "sysmon" => Cmd::SysMon,
        _ => Cmd::Launch(it.key.clone(), it.path.clone()),
    })
}
/// What a right click on an app offers in the launchers.
pub fn app_menu(cx: &Cx, a: &App) -> Vec<Item> {
    let own = matches!(a.key.as_str(), "finder" | "settings" | "sysmon" | "apps" | "about" | "docs" | "maker") || APPS.iter().any(|x| x.0 == a.key);
    let open = match a.key.as_str() {
        "finder" => Cmd::Finder("".into()),
        "settings" => Cmd::Settings("".into()),
        "sysmon" => Cmd::SysMon,
        _ => Cmd::Launch(a.key.clone(), a.path.clone()),
    };
    let mut v = vec![Item::new("Open", open).i("external-link")];
    let file = std::path::Path::new(&a.path);
    if !own && !crate::plat::mac() && file.is_file() {
        v.push(Item::new("Run as administrator", Cmd::Elevate(a.path.clone())).i("shield"))
    }
    let panel = cx.th.fam.panel();
    if !matches!(a.key.as_str(), "finder" | "settings" | "apps") {
        v.push(Item::sep());
        v.push(if cx.cfg.pinned(&a.key) {
            Item::new(if panel { "Unpin from taskbar" } else { "Remove from Dock" }, Cmd::Unpin(a.key.clone())).i("pin")
        } else {
            Item::new(if panel { "Pin to taskbar" } else { "Keep in Dock" }, Cmd::Pin(a.pin())).i("pin")
        })
    }
    if let Some(d) = file.parent().filter(|d| !own && d.is_dir()) {
        v.push(Item::new(&format!("Show in {}", cx.th.app_name("finder")), Cmd::Finder(d.to_string_lossy().into())).i("folder"))
    }
    v.push(Item::new("Change Icon…", Cmd::Picture(format!("icon:{}", a.key))).i("image"));
    if cx.cfg.icons.contains_key(&a.key) {
        v.push(Item::new("Use Its Own Icon", Cmd::IconReset(a.key.clone())).i("undo-2"))
    }
    if !own {
        v.push(Item::sep());
        v.push(Item::new("Uninstall…", Cmd::Uri("ms-settings:appsfeatures".into())).i("trash-2"))
    }
    v
}
/// Opens that menu where the pointer is.
pub fn app_right(ui: &mut Ui, a: &App) {
    let at = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
    let l = app_menu(ui.cx, a);
    ui.cx.send(Cmd::Show(Popup::Menu("start".into(), l, (at.0, at.1, false))))
}
/// What a right click offers on a place in a Start menu: a folder, the computer, or a page of ours.
pub fn place_menu(c: &Cmd) -> Vec<Item> {
    let mut v = vec![Item::new("Open", c.clone())];
    let mac = crate::plat::mac();
    match c {
        Cmd::Finder(p) if p == "computer:" && !mac => {
            v.push(Item::sep());
            v.push(Item::new("Manage…", Cmd::Open("compmgmt.msc".into())));
            v.push(Item::new("Disk Management…", Cmd::Open("diskmgmt.msc".into())));
            v.push(Item::new("Device Manager…", Cmd::Open("devmgmt.msc".into())));
            v.push(Item::sep());
            v.push(Item::new("Properties", Cmd::Uri("ms-settings:about".into())))
        }
        Cmd::Finder(p) if !p.is_empty() && !p.ends_with(':') => {
            if let Some(up) = std::path::Path::new(p).parent().filter(|u| !u.as_os_str().is_empty()) {
                v.push(Item::new("Show in Enclosing Folder", Cmd::Finder(up.to_string_lossy().into_owned())))
            }
            v.push(Item::sep());
            v.push(Item::new("Open in Terminal", Cmd::Launch("term:".into(), p.clone())));
            v.push(Item::new("Copy as Path", Cmd::CopyText(p.clone())))
        }
        _ => {}
    }
    v
}
pub fn place_right(ui: &mut Ui, c: &Cmd) {
    let at = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
    ui.cx.send(Cmd::Show(Popup::Menu("start".into(), place_menu(c), (at.0, at.1, false))))
}
pub fn context(cx: &Cx, it: &DItem) -> Vec<Item> {
    let mut v = vec![];
    if it.kind == Kind::Trash {
        let ask = Cmd::Show(Popup::Alert(
            format!("Are you sure you want to permanently erase the items in the {}?", cx.th.app_name("trash")),
            "You can't undo this action.".into(),
            format!("Empty {}", cx.th.app_name("trash")),
            Box::new(Cmd::EmptyTrash),
        ));
        return vec![Item::new("Open", Cmd::Finder("trash:".into())), Item::sep(), Item::new(&format!("Empty {}…", cx.th.app_name("trash")), ask).dis(cx.sys.trash == 0)];
    }
    if it.key.starts_with("folder:") {
        let apps = cx.cfg.dock_folders.get(&it.key).cloned().unwrap_or_default();
        v.extend(apps.iter().map(|p| Item::new(&p.name, Cmd::Launch(p.key.clone(), p.path.clone()))));
        v.push(Item::sep());
        v.push(Item::new("Open", Cmd::Show(Popup::Folder(it.key.clone(), (0., 0.)))));
        v.push(Item::new("Take Everything Out", Cmd::PinOut(it.key.clone(), String::new())));
        v.push(Item::new("Remove from Dock", Cmd::Unpin(it.key.clone())));
        return v;
    }
    for w in cx.sys.windows.iter().filter(|w| it.wins.contains(&w.id)).take(12) {
        v.push(Item::new(&fit(&crate::tongue::own(&w.title), F(13., REG), 280., true), Cmd::Activate(w.id)).on(w.id == cx.sys.active));
    }
    // documents it had open lately, each with one click
    #[cfg(not(target_os = "macos"))]
    if cx.cfg.dock_docs && it.kind != Kind::Min && !matches!(it.key.as_str(), "finder" | "apps" | "settings") {
        let a = cx.sys.apps.iter().find(|a| a.key == it.key);
        let l = crate::plat::docs_of(a.map_or(it.path.as_str(), |a| a.path.as_str()), &it.key);
        if !l.is_empty() {
            if !v.is_empty() { v.push(Item::sep()) }
            let exe = a.map_or("", |a| a.exe.as_str());
            v.extend(l.iter().take(8).map(|(n, p)| Item::new(&fit(n, F(13., REG), 260., true), Cmd::App("doc-in".into(), format!("{exe}\n{p}"))).i("file-text")))
        }
    }
    if !v.is_empty() {
        v.push(Item::sep())
    }
    if it.kind == Kind::Min {
        v.push(Item::new("Close", Cmd::CloseWin(it.wins[0])));
        return v;
    }
    if it.key == "finder" {
        v.push(Item::new("New Finder Window", Cmd::Finder("".into())));
    }
    let mut look = vec![Item::new("Change Icon…", Cmd::Picture(format!("icon:{}", it.key)))];
    if cx.cfg.icons.contains_key(&it.key) {
        look.push(Item::new("Use Its Own Icon", Cmd::IconReset(it.key.clone())))
    }
    if matches!(it.key.as_str(), "finder" | "apps" | "settings") {
        v.append(&mut look);
        v.push(Item::sep())
    } else {
        let pinned = cx.cfg.pinned(&it.key);
        let mac = cx.th.fam == crate::config::Fam::Mac;
        let mut o = vec![if pinned && mac {
            Item::new("Keep in Dock", Cmd::Unpin(it.key.clone())).on(true)
        } else if pinned {
            Item::new(if cx.th.fam.panel() { "Unpin from taskbar" } else { "Remove from Dock" }, Cmd::Unpin(it.key.clone()))
        } else {
            Item::new(if cx.th.fam.panel() { "Pin to taskbar" } else { "Keep in Dock" }, Cmd::Pin(Pin { key: it.key.clone(), name: it.name.clone(), path: it.path.clone() }))
        }];
        if !it.path.is_empty() && !crate::plat::mac() {
            let on = cx.cfg.login.contains(&it.key);
            o.push(Item::new("Open at Login", Cmd::App("login".into(), format!("{}\n{}\n{}\n{}", !on, it.key, it.name, it.path))).on(on))
        }
        if let Some(d) = std::path::Path::new(&it.path).parent().filter(|d| d.is_dir()) {
            o.push(Item::new(&format!("Show in {}", cx.th.app_name("finder")), Cmd::Finder(d.to_string_lossy().into())));
        }
        // the way without dragging, and the only one in a taskbar
        if cx.cfg.dock_pins.iter().any(|p| p.key == it.key) {
            let l: Vec<Item> = cx.cfg.dock_pins.iter().filter(|p| p.key != it.key && !matches!(p.key.as_str(), "finder" | "apps" | "settings")).map(|p| Item::new(&p.name, Cmd::PinInto(it.key.clone(), p.key.clone())).i(if p.key.starts_with("folder:") { "folder" } else { "" })).collect();
            if !l.is_empty() {
                o.push(Item::sub("Put in a Folder With", l))
            }
        }
        o.push(Item::sep());
        if cx.sys.desks.len() > 1 && !matches!(it.key.as_str(), "finder" | "apps") {
            let now = cx.cfg.desk_apps.get(&it.key).copied();
            let to = |n: &str| Cmd::App("desk-app".into(), format!("{n} {}", it.key));
            let mut l = vec![Item::new("Any Desktop", to("-")).on(now.is_none()), Item::new("All Desktops", to("255")).on(now == Some(255)), Item::sep()];
            l.extend(cx.sys.desks.iter().enumerate().map(|(n, d)| Item::new(&d.0, to(&n.to_string())).on(now == Some(n as u8))));
            o.push(Item::sub("Assign To", l))
        }
        o.append(&mut look);
        if !it.wins.is_empty() && mac {
            o.push(Item::sep());
            o.push(Item::new("New Window", Cmd::Launch(it.key.clone(), it.path.clone())));
            if it.wins.len() == 1 && !crate::plat::mac() {
                let up = cx.sys.on_top.contains(&it.wins[0]);
                o.push(Item::new("Keep on Top", Cmd::OnTop(it.wins[0], !up)).on(up))
            }
        }
        v.push(Item::sub("Options", o));
        if !it.wins.is_empty() && !mac {
            v.push(Item::new("New Window", Cmd::Launch(it.key.clone(), it.path.clone())));
        }
        v.push(Item::sep());
    }
    if let (true, Some(days)) = (cx.cfg.dust && it.wins.is_empty(), cx.sys.unused.get(&it.key).filter(|d| **d >= DUSTY)) {
        v.push(Item::off(&format!("Not opened for {} months", (days / 30).max(2))));
        v.push(Item::new("Wipe the Dust Off", Cmd::App("dusted".into(), it.key.clone())));
        if !it.path.is_empty() && !crate::plat::mac() { v.push(Item::new("Uninstall…", Cmd::Uri("ms-settings:appsfeatures".into()))) }
        v.push(Item::sep())
    }
    if it.wins.is_empty() {
        v.push(Item::new("Open", if it.key == "apps" { Cmd::Show(Popup::Launchpad) } else if it.key == "finder" { Cmd::Finder("".into()) } else if it.key == "settings" { Cmd::Settings("".into()) } else { Cmd::Launch(it.key.clone(), it.path.clone()) }));
    } else {
        v.push(Item::new("Show All Windows", Cmd::Show(Popup::MissionControl)));
        v.push(Item::new("Hide", Cmd::HideApp(it.key.clone())));
        if !crate::plat::mac() && (cx.th.fam != crate::config::Fam::Mac || matches!(it.key.as_str(), "finder" | "apps" | "settings")) {
            let up = it.wins.iter().all(|w| cx.sys.on_top.contains(w));
            if it.wins.len() == 1 {
                v.push(Item::new("Keep on Top", Cmd::OnTop(it.wins[0], !up)).on(up))
            }
        }
        v.push(Item::new("Quit", Cmd::QuitApp(it.key.clone())));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Mode};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;
    /// The quick way of drawing glass and shadows gives the same picture as the long way, in every look.
    #[test]
    fn same_as_ever() {
        let (w, h) = (900., 500.);
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        SOFT.store(true, Relaxed);
        let mut wall = Pixmap::new(1125, 625).unwrap();
        for (i, p) in wall.data_mut().chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 1125, i / 1125);
            p.copy_from_slice(&[(x / 5) as u8, (y / 3 + if (x / 40 + y / 40) % 2 == 0 { 30 } else { 0 }) as u8, (200 - x / 8) as u8, 255])
        }
        let wall = Arc::new(wall);
        for look in crate::looks::Look::ALL.iter().copied().filter(|l| !crate::theme::Theme::new(&Config { look: *l, ..Default::default() }).fam.panel()) {
            for mode in [Mode::Light, Mode::Dark] {
                let cfg = Config { look, mode, dock_pins: (0..5).map(|i| Pin { key: format!("p{i}"), name: format!("App {i}"), path: String::new() }).collect(), ..Default::default() };
                let th = crate::theme::Theme::new(&cfg);
                let bd = Backdrop::new(&wall, 0., 0., th.blur * 1.25);
                let mut cx = Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall: bd.clone(), walls: Default::default(), screen: (w, h), scale: 1.25, picture: None, runner: None, mods: Default::default() };
                let b = Dock::bounds(&cx);
                let new = || {
                    let (dw, dh) = ((b.w * 1.25) as u32, (b.h * 1.25) as u32);
                    let mut c = Canvas::recording(dw, dh, 1.25);
                    c.origin(b.x, b.y);
                    c
                };
                let (mut c, mut m, mut d) = (new(), Mem::default(), Dock::default());
                let (mut o, mut m2, mut d2) = (new(), Mem::default(), Dock::default());
                // the first round only fills the store of icons: glass mirrors what was drawn before
                for n in 0..28 {
                    let i = Input { inside: true, focused: true, mouse: (200. + 41. * (n % 14) as f32, h - 30.), ..Default::default() };
                    let mut go = |c: &mut Canvas, m: &mut Mem, d: &mut Dock| {
                        c.clear();
                        let mut u = Ui::new(c, &i, m, &mut cx, 0.02, bd.clone());
                        d.draw(&mut u);
                        u.finish()
                    };
                    go(&mut c, &mut m, &mut d);
                    c.flush();
                    SLOW.store(true, Relaxed);
                    go(&mut o, &mut m2, &mut d2);
                    o.flush();
                    SLOW.store(false, Relaxed);
                    if n < 14 {
                        continue;
                    }
                    let far = c.px.data().iter().zip(o.px.data()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                    if n < 14 {
                        continue;
                    }
                    let at: Vec<_> = c.px.data().iter().zip(o.px.data()).enumerate().filter(|x| x.1 .0.abs_diff(*x.1 .1) > 2).map(|x| (x.0 / 4 % c.px.width() as usize, x.0 / 4 / c.px.width() as usize, *x.1 .0, *x.1 .1)).collect();
                    if at.len() > 60 { let _ = c.px.save_png("/tmp/k/dq.png"); let _ = o.px.save_png("/tmp/k/ds.png"); }
                    // processors round differently: a handful of values may be a little off
                    assert!(far <= 2 || at.len() <= 60 && far <= 32, "{look:?} {mode:?} picture {n} of {}x{}: {far} at {} places, {:?} set {}", c.px.width(), c.px.height(), at.len(), &at[..at.len().min(12)], crate::icons::SET.load(Relaxed))
                }
            }
        }
        SOFT.store(false, Relaxed)
    }
}

#[cfg(test)]
mod swell {
    use super::Swell;
    #[test]
    fn like_in_the_recording() {
        // in its pixels: icons of 146.6 with 6.7 between them, which grow to 256; the pointer at 1140
        let f = Swell::new(1140., 146.6, 6.7, 256., 1.);
        // Finder, Music, a chat, videos, a shield, a terminal, the divider, the next one, the last one
        for (rest, seen) in [(217.5, 3.5), (675.5, 464.), (829.5, 648.), (981.5, 876.), (1135.5, 1130.), (1441.5, 1620.), (1554.5, 1764.5), (1663.5, 1878.), (2583.5, 2797.5)] {
            assert!((f.at(rest) - seen).abs() < 7., "{rest}: {} instead of {seen}", f.at(rest))
        }
        // the icons beside the pointer
        assert!((f.size(1135.5) - 1.75).abs() < 0.03 && (f.size(981.5) - 1.65).abs() < 0.04 && f.size(217.5) < 1.001);
        // nothing jumps on the way across a divider, and nothing changes places
        let mut was: Option<Vec<f32>> = None;
        for p in 1440..1680 {
            let f = Swell::new(p as f32, 146.6, 6.7, 256., 1.);
            let l: Vec<f32> = [1288.5, 1441.5, 1554.5, 1663.5, 1817.5].iter().map(|x| f.at(*x)).collect();
            assert!(l.windows(2).all(|w| w[0] < w[1]));
            if let Some(w) = &was { assert!(w.iter().zip(&l).all(|(a, b)| (a - b).abs() < 1.5)) }
            was = Some(l)
        }
    }
}
