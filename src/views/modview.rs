//! Draws what a mod's script described, filling in the private parts itself.
use super::dock::{self, DItem, Kind};
use super::menubar;
use crate::config::Fam;
use crate::gfx::*;
use crate::mods::*;
use crate::sys::*;
use crate::ui::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

fn align(a: u8) -> Al {
    match a { 1 => Al::C, 2 => Al::Rt, _ => Al::L }
}
/// The items a taskbar mod may show, in order.
pub fn items(cx: &Cx) -> Vec<DItem> {
    let mut v = dock::items(cx);
    if cx.th.fam != Fam::Mac {
        v.retain(|i| i.key != "apps" && i.kind != Kind::Min)
    }
    v
}
/// The system facts a script is allowed to know.
pub fn scene(cx: &Cx, w: f32, h: f32, mouse: Option<(f32, f32)>, bar: bool) -> Scene {
    let s = &cx.sys;
    let list = if bar { items(cx).iter().map(|i| crate::mods::Item { open: !i.wins.is_empty(), active: i.wins.contains(&s.active) && s.active != 0, small: i.kind == Kind::Sep }).collect() } else { vec![] };
    Scene {
        w,
        h,
        mouse: mouse.map(|m| (m.0.round(), m.1.round())),
        dark: cx.th.dark,
        items: list,
        cpu: (s.cpu * 100.) as i64,
        mem: (s.mem * 100.) as i64,
        battery: s.battery.map_or(-1, |b| b.0 as i64),
        volume: if s.muted { 0 } else { (s.volume * 100.) as i64 },
        online: s.online,
        h24: cx.cfg.clock_24h,
    }
}
#[derive(Default)]
pub struct Pics(HashMap<String, Option<Rc<Pixmap>>>, PathBuf);
impl Pics {
    fn get(&mut self, from: &PathBuf, n: &str) -> Option<Rc<Pixmap>> {
        if self.1 != *from {
            self.0.clear();
            self.1 = from.clone()
        }
        if self.0.len() > 48 {
            return self.0.get(n).cloned().flatten();
        }
        self.0.entry(n.into()).or_insert_with(|| load_picture(from, n).map(Rc::new)).clone()
    }
}
/// Paints a frame with its origin at (x, y).
pub fn paint(ui: &mut Ui, f: &Frame, x: f32, y: f32, its: &[DItem], pics: &mut Pics, from: &PathBuf, spots: &mut HashMap<String, (f32, f32, f32)>) {
    let th = ui.cx.th.clone();
    let o = |q: &R| q.off(x, y);
    for d in &f.ops {
        match d {
            Draw::Round(q, k, c) => ui.c.rr(o(q), *k, c.col(&th)),
            Draw::Gradient(q, k, a, b) => ui.c.rr_grad(o(q), *k, a.col(&th), b.col(&th), false),
            Draw::Outline(q, k, w, c) => ui.c.stroke(o(q), *k, *w, c.col(&th)),
            Draw::Shadow(q, k, b, c) => ui.c.shadow(o(q), *k, *b, 0., c.col(&th)),
            Draw::Glass(q, k, c) => {
                let bd = ui.bd.clone();
                ui.c.glass(o(q), *k, &bd, Glass { tint: c.col(&th), ..th.glass_dock })
            }
            Draw::Circle(a, b, k, c) => ui.c.circle(a + x, b + y, *k, c.col(&th)),
            Draw::Ring(a, b, k, w, c) => ui.c.ring(a + x, b + y, *k, *w, c.col(&th)),
            Draw::Arc(v, c) => ui.c.arc(v[0] + x, v[1] + y, v[2], (v[3] - 90.).to_radians(), (v[4] - 90.).to_radians(), v[5], c.col(&th)),
            Draw::Line(v, c) => ui.c.line(&[(v[0] + x, v[1] + y), (v[2] + x, v[3] + y)], v[4], c.col(&th)),
            Draw::Text(q, s, f, a, c) => {
                ui.c.text(o(q), s, *f, c.col(&th), align(*a));
            }
            Draw::Symbol(n, a, b, z, c) => ui.c.sym_w(n, a + x, b + y, *z, c.col(&th), 2.),
            Draw::Image(n, q, a) => {
                if let Some(p) = pics.get(from, n) {
                    ui.c.image(&p, o(q), *a)
                }
            }
            Draw::App(i, q) => {
                if let Some(it) = its.get(*i).filter(|i| i.kind != Kind::Sep) {
                    let q = o(q);
                    let st = ui.cx.cfg.icon_style;
                    ui.cx.icons.app(ui.c, &it.key, &it.name, &it.path, q, 1., st, th.dark);
                    spots.insert(it.key.clone(), (q.cx(), q.cy(), q.w));
                }
            }
            Draw::AppName(i, q, z, a, c) => {
                if let Some(it) = its.get(*i) {
                    ui.c.text(o(q), &it.name, F(*z, MED), c.col(&th), align(*a));
                }
            }
            Draw::UserName(q, z, a, c) => {
                let n = super::settings::prefs::user(ui.cx);
                ui.c.text(o(q), &n, F(*z, SEMI), c.col(&th), align(*a));
            }
            Draw::Avatar(q) => {
                let q = o(q);
                super::boot::avatar(ui, q.cx(), q.cy(), q.w / 2., false)
            }
            Draw::Wallpaper(blur, dim) => {
                let (sw, sh) = ui.cx.screen;
                let f = r(0., 0., sw, sh);
                let p = super::boot::pic(ui);
                ui.c.cover(&p, f, 0.);
                if *blur {
                    let bd = ui.cx.wall.clone();
                    ui.c.glass(f, 0., &bd, Glass { tint: Col::BLACK.a(*dim), lens: 0., rim: 0., sat: 1.1, frost: 1., side: 0. })
                } else if *dim > 0. {
                    ui.c.rect(f, Col::BLACK.a(*dim))
                }
            }
        }
    }
}
/// A taskbar or Dock drawn by a mod.
#[derive(Default)]
pub struct ModBar {
    pub spots: HashMap<String, (f32, f32, f32)>,
    pub open: Option<String>,
    pics: Pics,
}
impl ModBar {
    pub fn bounds(cx: &Cx) -> R {
        let (sw, sh) = cx.screen;
        let b = cx.mods.bar.unwrap_or(Bar { edge: Edge::Bottom, size: 48., room: 0. });
        let t = (b.size + b.room).min(sw.min(sh) * 0.7);
        let top = if cx.th.fam.panel() { 0. } else { cx.th.bar_h };
        match b.edge {
            Edge::Bottom => r(0., sh - t, sw, t),
            Edge::Top => r(0., top, sw, t),
            Edge::Left => r(0., top, t, sh - top),
            Edge::Right => r(sw - t, top, t, sh - top),
        }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let b = Self::bounds(ui.cx);
        let Some(run) = ui.cx.runner.clone() else { return };
        let m = ui.i.inside.then(|| (ui.i.mouse.0 - b.x, ui.i.mouse.1 - b.y));
        run.scene(Part::Bar, Some(scene(ui.cx, b.w, b.h, m, true)));
        let f = run.frame(Part::Bar);
        let its = items(ui.cx);
        // an almost invisible base keeps the whole strip clickable, so its menu is always in reach
        let bar = ui.cx.mods.bar.unwrap_or(Bar { edge: Edge::Bottom, size: 48., room: 0. });
        let solid = match bar.edge {
            Edge::Bottom => r(b.x, b.bottom() - bar.size, b.w, bar.size),
            Edge::Top => r(b.x, b.y, b.w, bar.size),
            Edge::Left => r(b.x, b.y, bar.size, b.h),
            Edge::Right => r(b.right() - bar.size, b.y, bar.size, b.h),
        };
        ui.c.rect(solid, Col(0, 0, 0, 1));
        let from = ui.cx.mods.from[0].clone();
        self.spots.clear();
        ui.c.push(b, 1.);
        paint(ui, &f, b.x, b.y, &its, &mut self.pics, &from, &mut self.spots);
        ui.c.pop();
        let s = ui.c.s;
        // later buttons sit on top of earlier ones
        let hit = f.hits.iter().rposition(|h| ui.i.inside && h.0.off(b.x, b.y).has(ui.i.mouse));
        for (n, (q, a)) in f.hits.iter().enumerate() {
            if Some(n) != hit {
                continue;
            }
            let q = q.off(b.x, b.y);
            let resp = ui.click(hid("modhit", n), q);
            let up = b.y > ui.cx.screen.1 / 2.;
            let at = (q.cx() * s, if up { (q.y - 4.) * s } else { (q.bottom() + 4.) * s }, up);
            match a {
                Act::Shell(a) if resp.clicked => {
                    let c = match *a {
                        "start" => Cmd::Show(Popup::Launchpad),
                        "search" => Cmd::Show(Popup::Spotlight),
                        "tray" => Cmd::Show(Popup::Control),
                        "clock" => Cmd::Show(Popup::Notifications),
                        "overview" => Cmd::Show(Popup::MissionControl),
                        "desktop" => Cmd::MinimizeAll,
                        "files" => Cmd::Finder(String::new()),
                        "settings" => Cmd::Settings(String::new()),
                        "monitor" => Cmd::SysMon,
                        _ => Cmd::Show(Popup::Menu("panel".into(), menubar::power_items(), at)),
                    };
                    ui.cx.send(c)
                }
                Act::App(i) => {
                    let Some(it) = its.get(*i).filter(|i| i.kind != Kind::Sep) else { continue };
                    if resp.clicked {
                        open(ui.cx, it)
                    }
                    if resp.right {
                        let mut m = dock::context(ui.cx, it);
                        m.push(crate::sys::Item::sep());
                        m.push(off(ui.cx));
                        ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, at)));
                        return;
                    }
                }
                _ => {}
            }
        }
        // whatever a mod draws, a right-click always offers the way out
        if ui.i.right && ui.hot(b) {
            let at = (ui.i.mouse.0 * s, ui.i.mouse.1 * s, b.y > ui.cx.screen.1 / 2.);
            let m = vec![off(ui.cx), crate::sys::Item::new("Mod Settings…", Cmd::Settings("Themes".into())), crate::sys::Item::sep(), crate::sys::Item::new("System Monitor", Cmd::SysMon), crate::sys::Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question()))];
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, at)))
        }
    }
}
fn off(cx: &Cx) -> crate::sys::Item {
    let id = cx.mods.from[0].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    crate::sys::Item::new("Turn Off This Mod", Cmd::ModOff(id))
}
/// What clicking an app does everywhere: open it, bring it forward, or put it away.
pub fn open(cx: &mut Cx, it: &DItem) {
    if it.key.starts_with("folder:") {
        return cx.send(Cmd::Show(Popup::Folder(it.key.clone(), (0., 0.))));
    }
    let w = &cx.sys.windows;
    let top = w.iter().find(|w| w.key == it.key && !w.min).or_else(|| w.iter().find(|w| w.key == it.key));
    let c = match (it.kind, top) {
        (Kind::Min, _) => Cmd::Activate(it.wins.first().copied().unwrap_or(0)),
        (Kind::Trash, _) => Cmd::Finder("trash:".into()),
        (_, Some(t)) if t.id == cx.sys.active => Cmd::Minimize(t.id),
        (_, Some(t)) => Cmd::Activate(t.id),
        _ => match it.key.as_str() {
            "finder" => Cmd::Finder(String::new()),
            "apps" => Cmd::Show(Popup::Launchpad),
            "settings" => Cmd::Settings(String::new()),
            "sysmon" => Cmd::SysMon,
            _ => Cmd::Launch(it.key.clone(), it.path.clone()),
        },
    };
    cx.send(c)
}
/// The lock page of a mod. False when there is none to show.
#[derive(Default)]
pub struct ModLock(Pics);
impl ModLock {
    /// Has the first picture ready before it is needed.
    pub fn warm(&self, ui: &mut Ui) {
        if let Some(run) = ui.cx.runner.clone().filter(|_| ui.cx.mods.lock) {
            let (sw, sh) = ui.cx.screen;
            run.scene(Part::Lock, Some(scene(ui.cx, sw, sh, None, false)))
        }
    }
    pub fn draw(&mut self, ui: &mut Ui) -> bool {
        if !ui.cx.mods.lock {
            return false;
        }
        let Some(run) = ui.cx.runner.clone() else { return false };
        let (sw, sh) = ui.cx.screen;
        let m = ui.i.inside.then_some(ui.i.mouse);
        run.scene(Part::Lock, Some(scene(ui.cx, sw, sh, m, false)));
        let f = run.frame(Part::Lock);
        if f.ops.is_empty() {
            return false;
        }
        ui.c.rect(r(0., 0., sw, sh), Col::BLACK);
        let from = ui.cx.mods.from[1].clone();
        paint(ui, &f, 0., 0., &[], &mut self.0, &from, &mut HashMap::new());
        true
    }
    pub fn end(ui: &Ui) {
        if let Some(r) = &ui.cx.runner {
            r.scene(Part::Lock, None)
        }
    }
}
