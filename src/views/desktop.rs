//! Our own desktop layer: icons and menus in place of Explorer's.
use crate::config::Fam;
use crate::gfx::*;
use crate::plat;
use crate::sys::*;
use crate::ui::*;
use std::collections::BTreeSet;
use std::time::SystemTime;

#[derive(Clone, PartialEq)]
struct Icon {
    name: String,
    path: String,
    dir: bool,
    app: String,
}
#[derive(Default)]
pub struct Desktop {
    files: Vec<Icon>,
    stamp: Vec<Option<SystemTime>>,
    sel: BTreeSet<String>,
    band: bool,
    loaded: bool,
    widgets: super::widgets::Widgets,
    /// Icons being moved: where the pointer took hold, and whether it has gone far enough to mean it
    drag: Option<((f32, f32), bool)>,
}
/// Whether icons begin on the left.
pub fn left(c: &crate::config::Config, mac: bool) -> bool {
    c.desktop_left.unwrap_or(!mac)
}
/// A cell for everything: the ones that were put somewhere stay there, the rest fill up what is free, in order.
fn cells(v: &[Icon], places: &std::collections::BTreeMap<String, (u16, u16)>, rows: usize) -> Vec<(usize, usize)> {
    let mut taken = std::collections::HashSet::new();
    let own: Vec<Option<(usize, usize)>> = v.iter().map(|e| {
        let p = places.get(&e.path).map(|p| (p.0 as usize, p.1 as usize)).filter(|p| p.1 < rows)?;
        taken.insert(p).then_some(p)
    }).collect();
    let mut free = (0..).map(|i| (i / rows, i % rows));
    own.into_iter().map(|p| p.unwrap_or_else(|| free.find(|c| !taken.contains(c)).unwrap())).collect()
}
fn roots() -> Vec<String> {
    let mut v: Vec<String> = plat::known("Desktop").into_iter().collect();
    if let Ok(p) = std::env::var("PUBLIC") {
        v.push(format!("{p}\\Desktop"))
    }
    v
}
impl Desktop {
    /// Rereads the folders when they changed. True if a redraw is needed.
    pub fn poll(&mut self) -> bool {
        let rs = roots();
        let st: Vec<_> = rs.iter().map(|r| std::fs::metadata(r).and_then(|m| m.modified()).ok()).collect();
        if self.loaded && st == self.stamp {
            return false;
        }
        self.stamp = st;
        self.loaded = true;
        let mut v = vec![];
        for d in rs {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if plat::is_hidden(&e) || name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                v.push(Icon { dir: e.path().is_dir(), path: e.path().to_string_lossy().into(), name, app: String::new() })
            }
        }
        v.sort_by(|a, b| b.dir.cmp(&a.dir).then(super::finder::natural(&a.name, &b.name)));
        self.files = v;
        true
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let (sw, sh) = ui.cx.screen;
        let area = match ui.cx.cfg.panel_pos {
            crate::config::PanelPos::Top if th.fam.panel() => r(0., th.bar_h + th.panel_h, sw, sh - th.bar_h - th.panel_h),
            crate::config::PanelPos::Set if th.fam.panel() => r(0., th.bar_h, sw, sh - th.bar_h),
            _ => r(0., th.bar_h, sw, sh - th.bar_h - th.panel_h),
        };
        // nearly clear, but enough for Windows to send us the clicks
        ui.c.rect(r(0., 0., sw, sh), Col(0, 0, 0, 1));
        let show = !ui.cx.cfg.hide_desktop_icons;
        let mac = th.fam == Fam::Mac;
        let mut v: Vec<Icon> = vec![];
        let sys = |k: &str, n: &str, p: &str| Icon { name: n.into(), path: p.into(), dir: true, app: k.into() };
        match th.fam {
            Fam::Win7 => {
                v.push(sys("finder", "Computer", "computer:"));
                v.push(sys("trash", "Recycle Bin", "trash:"))
            }
            Fam::Win10 => v.push(sys("trash", "Recycle Bin", "trash:")),
            Fam::Plasma => {
                v.push(sys("folder", "Home", ""));
                v.push(sys("trash", th.app_name("trash"), "trash:"))
            }
            _ => {}
        }
        if show {
            v.extend(self.files.iter().cloned())
        } else {
            v.clear()
        }
        let (mut cw, mut ch, mut ic) = if mac { (104f32, 108f32, 64f32) } else { (86., 92., 48.) };
        let tall = |ch: f32| ((area.h - 20. - if mac { 70. } else { 0. }) / ch).floor().max(1.) as usize;
        // a full desktop gets smaller icons, so none of them ends up beside the screen
        for _ in 0..6 {
            if v.len().div_ceil(tall(ch)) as f32 * cw <= sw - 20. {
                break;
            }
            (cw, ch, ic) = (cw * 0.9, ch * 0.92, ic * 0.88)
        }
        let rows = tall(ch);
        let left = left(&ui.cx.cfg, mac);
        let cols = ((sw - 20.) / cw).floor().max(1.) as usize;
        let at = cells(&v, &ui.cx.cfg.desktop_places, rows);
        let spot = |c: (usize, usize)| r(if left { 8. + c.0 as f32 * cw } else { sw - 14. - (c.0 + 1) as f32 * cw }, area.y + 12. + c.1 as f32 * ch, cw, ch);
        // ---- moving them
        let by = match &mut self.drag {
            Some((from, far)) => {
                let d = (ui.i.mouse.0 - from.0, ui.i.mouse.1 - from.1);
                *far |= d.0.hypot(d.1) > 6.;
                if *far { d } else { (0., 0.) }
            }
            None => (0., 0.),
        };
        if let Some((_, far)) = self.drag.filter(|_| !ui.i.down) {
            self.drag = None;
            if far {
                let moved: Vec<bool> = v.iter().map(|e| self.sel.contains(&e.path)).collect();
                let mut taken: std::collections::HashSet<(usize, usize)> = at.iter().zip(&moved).filter(|x| !x.1).map(|x| *x.0).collect();
                let mut new = at.clone();
                for (i, _) in moved.iter().enumerate().filter(|m| *m.1) {
                    let b = spot(at[i]).off(by.0, by.1);
                    let c = if left { (b.x - 8.) / cw } else { (sw - 14. - b.x) / cw - 1. };
                    let want = (c.round().clamp(0., cols as f32 - 1.) as i32, ((b.y - area.y - 12.) / ch).round().clamp(0., rows as f32 - 1.) as i32);
                    // the closest cell nobody is in
                    let c = (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|c| !taken.contains(c)).min_by_key(|c| (c.0 as i32 - want.0).pow(2) + (c.1 as i32 - want.1).pow(2)).unwrap_or(at[i]);
                    taken.insert(c);
                    new[i] = c
                }
                // from now on every one stays where it is
                ui.cx.cfg.desktop_places = v.iter().zip(&new).map(|(e, c)| (e.path.clone(), (c.0 as u16, c.1 as u16))).collect()
            }
        }
        let far = self.drag.is_some_and(|d| d.1);
        ui.m.animating |= far;
        let m = ui.i.mouse;
        let band = {
            let p = ui.m.press_at;
            r(p.0.min(m.0), p.1.min(m.1), (p.0 - m.0).abs(), (p.1 - m.1).abs())
        };
        // they stand at the side where the icons don't begin
        let mut hit = self.widgets.draw(ui, area, left);
        if hit && ui.i.right {
            return;
        }
        for (i, e) in v.iter().enumerate() {
            let mut b = spot(at[i]);
            if far && self.sel.contains(&e.path) {
                b = b.off(by.0, by.1)
            }
            if b.right() < 0. || b.x > sw {
                continue;
            }
            let resp = ui.click(hid(&e.path, 600), b.inset(5.));
            hit |= resp.hover;
            if self.band && band.isect(b.inset(18.)).w > 0. && band.isect(b.inset(18.)).h > 0. {
                self.sel.insert(e.path.clone());
            } else if self.band {
                self.sel.remove(&e.path);
            }
            if resp.down || (resp.right && !self.sel.contains(&e.path)) {
                if !ui.i.ctrl && !self.sel.contains(&e.path) {
                    self.sel.clear()
                }
                self.sel.insert(e.path.clone());
                if resp.down {
                    self.drag = Some((ui.i.mouse, false))
                }
            }
            let on = self.sel.contains(&e.path);
            let q = R::center(b.cx(), b.y + 8. + ic / 2., ic, ic);
            if on {
                if mac {
                    ui.c.rr(q.inset(-4.), 7., Col::BLACK.a(0.25));
                    ui.c.stroke(q.inset(-4.), 7., 1., Col::WHITE.a(0.35));
                } else {
                    ui.c.rr(b.inset(2.), th.item_r, th.accent.mix(Col::WHITE, 0.4).a(0.34));
                    ui.c.stroke(b.inset(2.), th.item_r, 1., th.accent.mix(Col::WHITE, 0.5).a(0.7));
                }
            } else if resp.hover && !mac {
                ui.c.rr(b.inset(2.), th.item_r, Col::WHITE.a(0.14));
            }
            if e.app.is_empty() {
                ui.cx.icons.file(ui.c, &e.path, &e.name, e.dir, q, th.accent)
            } else {
                let k = if e.app == "trash" && ui.cx.sys.trash > 0 { "trash-full" } else { &e.app };
                let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                ui.cx.icons.app(ui.c, k, "", "", q, 1., st, dk)
            }
            let lab = match e.name.rsplit_once('.') {
                Some((s, x)) if !e.dir && !s.is_empty() && (!ui.cx.cfg.finder_extensions || x.eq_ignore_ascii_case("lnk") || x.eq_ignore_ascii_case("url")) => s.to_string(),
                _ => e.name.clone(),
            };
            let f = F(12., if mac { MED } else { REG });
            for (k, t) in wrap(&crate::tongue::folder(&lab), f, cw - 10., 2).iter().enumerate() {
                let l = R::center(b.cx(), q.bottom() + 12. + k as f32 * 15.5, measure(t, f) + 9., 16.);
                if on && mac {
                    ui.c.rr(l, 4., th.accent)
                }
                for (dx, dy, a) in [(0., 1., 0.75), (0.6, 0.4, 0.45), (-0.6, 0.4, 0.45)] {
                    ui.c.text(l.off(dx, dy).inset(-2.), t, f, Col::BLACK.a(a), Al::C);
                }
                ui.c.text(l.inset(-2.), t, f, Col::WHITE, Al::C);
            }
            if resp.dbl && !far {
                ui.cx.send(if e.dir { Cmd::Finder(e.path.clone()) } else { Cmd::Open(e.path.clone()) })
            }
            if resp.right {
                self.menu(ui, Some(e))
            }
        }
        if ui.i.pressed && !hit {
            self.sel.clear();
            self.band = true;
        }
        if self.band {
            if ui.i.down {
                if band.w > 3. || band.h > 3. {
                    ui.c.rr(band, 1., th.accent.mix(Col::WHITE, 0.4).a(0.22));
                    ui.c.stroke(band, 1., 1., th.accent.mix(Col::WHITE, 0.4).a(0.8));
                }
            } else {
                self.band = false
            }
        }
        if ui.i.right && !hit {
            self.sel.clear();
            self.menu(ui, None)
        }
        if ui.key(Key::Del) {
            self.trash(ui)
        }
    }
    fn real(&self) -> Vec<String> {
        self.sel.iter().filter(|p| self.files.iter().any(|f| &f.path == *p)).cloned().collect()
    }
    fn trash(&self, ui: &mut Ui) {
        let v = self.real();
        if !v.is_empty() {
            ui.cx.send(Cmd::TrashFiles(v))
        }
    }
    fn menu(&self, ui: &mut Ui, e: Option<&Icon>) {
        let th = ui.cx.th.clone();
        let ic = |i: Item, n: &str| if th.every_icon() || th.fam == Fam::Plasma { i.i(n) } else { i };
        let bin = th.app_name("trash").to_string();
        let empty = Cmd::Show(Popup::Alert(format!("Are you sure you want to permanently erase the items in the {bin}?"), "You can't undo this action.".into(), format!("Empty {bin}"), Box::new(Cmd::EmptyTrash)));
        let m = match e {
            Some(e) if !e.app.is_empty() => {
                let mut v = vec![Item::new("Open", Cmd::Finder(e.path.clone()))];
                if e.app == "trash" {
                    v.push(Item::new(&format!("Empty {bin}…"), empty).dis(ui.cx.sys.trash == 0))
                }
                v
            }
            Some(e) => {
                let v = self.real();
                let one = v.len() == 1;
                let par = std::path::Path::new(&e.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                vec![
                    ic(Item::new("Open", if e.dir { Cmd::Finder(e.path.clone()) } else { Cmd::Open(e.path.clone()) }), "external-link"),
                    ic(Item::new("Open With…", Cmd::OpenWith(e.path.clone())).dis(e.dir || !one), "app-window"),
                    ic(Item::new(&format!("Show in {}", th.app_name("finder")), Cmd::Finder(par)), "folder"),
                    Item::sep(),
                    ic(Item::new("Cut", Cmd::ClipFiles(v.clone(), true)), "scissors"),
                    ic(Item::new("Copy", Cmd::ClipFiles(v.clone(), false)), "copy"),
                    Item::sep(),
                    ic(Item::new(&format!("Move to {bin}"), Cmd::TrashFiles(v)), "trash-2"),
                ]
            }
            None => {
                let d = plat::known("Desktop").unwrap_or_default();
                let on_left = left(&ui.cx.cfg, th.fam == Fam::Mac);
                let mut m = vec![
                    ic(Item::new("New Folder", Cmd::MakeFolder(d.clone())), "folder-plus"),
                    ic(Item::new("Paste", Cmd::PasteInto(d.clone())), "clipboard"),
                    Item::sep(),
                    ic(Item::set(if ui.cx.cfg.hide_desktop_icons { "Show Desktop Icons" } else { "Hide Desktop Icons" }, |c| c.hide_desktop_icons = !c.hide_desktop_icons), "eye"),
                    ic(Item::set(if on_left { "Icons on the Right" } else { "Icons on the Left" }, if on_left { |c| c.desktop_left = Some(false) } else { |c| c.desktop_left = Some(true) }), "layout-grid"),
                    ic(Item::set("Clean Up", |c| c.desktop_places.clear()).dis(ui.cx.cfg.desktop_places.is_empty()), "wand-sparkles"),
                    ic(Item::new("Widgets…", Cmd::Settings("Widgets".into())), "layout-dashboard"),
                    Item::sep(),
                    ic(Item::new("Change Wallpaper…", Cmd::Settings("Wallpaper".into())), "image"),
                    ic(Item::new("Change Theme…", Cmd::Settings("Themes".into())), "palette"),
                    ic(Item::new("Display Settings…", Cmd::Settings("Displays".into())), "monitor"),
                    Item::sep(),
                    ic(Item::new("Open Terminal Here", Cmd::Launch("term:".into(), d)), "terminal"),
                    ic(Item::new("System Monitor", Cmd::SysMon), "activity"),
                ];
                if !plat::mac() {
                    m.insert(m.len() - 2, ic(super::menubar::sets(ui.cx), "panels-top-left"))
                }
                m
            }
        };
        let (x, y) = (ui.i.mouse.0 * ui.c.s, ui.i.mouse.1 * ui.c.s);
        ui.cx.send(Cmd::Show(Popup::Menu("desktop".into(), m, (x, y, false))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Mode};
    use crate::looks::Look;
    use std::sync::Arc;
    fn run(cx: &mut Cx, d: &mut Desktop, m: &mut Mem, steps: &[((f32, f32), bool)]) {
        let mut c = Canvas::new(1440, 900, 1.);
        let mut was = false;
        for (at, down) in steps {
            let i = Input { focused: true, inside: true, mouse: *at, down: *down, pressed: *down && !was, released: !*down && was, ..Default::default() };
            was = *down;
            let bd = cx.wall.clone();
            let mut u = Ui::new(&mut c, &i, m, cx, 0.02, bd);
            d.draw(&mut u);
            u.finish()
        }
    }
    #[test]
    fn icons_go_where_they_are_put() {
        for look in [Look::Tahoe, Look::Win10] {
            let cfg = Config { look, mode: Mode::Light, widgets: vec![], ..Default::default() };
            let th = crate::theme::Theme::new(&cfg);
            let wall = Backdrop::new(&Arc::new(Pixmap::new(300, 200).unwrap()), 0., 0., 1.);
            let mut cx = Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (1440., 900.), scale: 1., picture: None, runner: None, mods: Default::default() };
            let mac = look == Look::Tahoe;
            assert_eq!(left(&cx.cfg, mac), !mac);
            cx.cfg.desktop_left = Some(true);
            cx.cfg.hide_desktop_icons = false;
            let mut d = Desktop { files: (0..5).map(|i| Icon { name: format!("f{i}.txt"), path: format!("/f{i}.txt"), dir: false, app: String::new() }).collect(), loaded: true, ..Default::default() };
            let mut m = Mem::default();
            let (cw, ch) = if mac { (104., 108.) } else { (86., 92.) };
            let top = cx.th.bar_h + 12.;
            // the first file, dragged to the fifth column and third row
            let first = if mac { 0. } else { 1. };
            let from = (8. + cw / 2., top + first * ch + 40.);
            let to = (from.0 + 4. * cw + 9., from.1 + (2. - first) * ch - 7.);
            run(&mut cx, &mut d, &mut m, &[(from, false), (from, true), ((from.0 + 90., from.1 + 40.), true), (to, true), (to, false)]);
            assert_eq!(cx.cfg.desktop_places["/f0.txt"], (4, 2), "{look:?}");
            // the others stayed, and nothing opened
            assert_eq!(cx.cfg.desktop_places["/f1.txt"], (0, first as u16 + 1));
            assert!(cx.cmds.is_empty());
            // a new file takes the first free cell
            d.files.push(Icon { name: "new".into(), path: "/new".into(), dir: true, app: String::new() });
            let at = cells(&d.files, &cx.cfg.desktop_places, 7);
            assert_eq!(at[5], (0, 0));
            // a click without moving changes nothing
            let old = cx.cfg.desktop_places.clone();
            run(&mut cx, &mut d, &mut m, &[(to, false), (to, true), ((to.0 + 2., to.1), true), ((to.0 + 2., to.1), false)]);
            assert_eq!(cx.cfg.desktop_places, old)
        }
        // everything has a cell of its own, whatever is saved
        let v: Vec<Icon> = (0..200).map(|i| Icon { name: i.to_string(), path: i.to_string(), dir: false, app: String::new() }).collect();
        let p = (0..90).map(|i| (i.to_string(), ((i % 7) as u16, (i % 5) as u16))).collect();
        let at = cells(&v, &p, 8);
        assert_eq!(at.iter().collect::<std::collections::HashSet<_>>().len(), 200)
    }
}
