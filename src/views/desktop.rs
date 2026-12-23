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
        let (cw, ch, ic) = if mac { (104., 108., 64.) } else { (86., 92., 48.) };
        let rows = ((area.h - 20. - if mac { 70. } else { 0. }) / ch).floor().max(1.) as usize;
        let m = ui.i.mouse;
        let band = {
            let p = ui.m.press_at;
            r(p.0.min(m.0), p.1.min(m.1), (p.0 - m.0).abs(), (p.1 - m.1).abs())
        };
        let mut hit = false;
        for (i, e) in v.iter().enumerate() {
            let c = i / rows;
            let x = if mac { sw - 14. - (c + 1) as f32 * cw } else { 8. + c as f32 * cw };
            let b = r(x, area.y + 12. + (i % rows) as f32 * ch, cw, ch);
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
            for (k, t) in wrap(&lab, f, cw - 10., 2).iter().enumerate() {
                let l = R::center(b.cx(), q.bottom() + 12. + k as f32 * 15.5, measure(t, f) + 9., 16.);
                if on && mac {
                    ui.c.rr(l, 4., th.accent)
                }
                for (dx, dy, a) in [(0., 1., 0.75), (0.6, 0.4, 0.45), (-0.6, 0.4, 0.45)] {
                    ui.c.text(l.off(dx, dy).inset(-2.), t, f, Col::BLACK.a(a), Al::C);
                }
                ui.c.text(l.inset(-2.), t, f, Col::WHITE, Al::C);
            }
            if resp.dbl {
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
                vec![
                    ic(Item::new("New Folder", Cmd::MakeFolder(d.clone())), "folder-plus"),
                    ic(Item::new("Paste", Cmd::PasteInto(d.clone())), "clipboard"),
                    Item::sep(),
                    ic(Item::new("Change Wallpaper…", Cmd::Settings("Wallpaper".into())), "image"),
                    ic(Item::new("Change Theme…", Cmd::Settings("Themes".into())), "palette"),
                    ic(Item::new("Display Settings…", Cmd::Settings("Displays".into())), "monitor"),
                    Item::sep(),
                    ic(Item::new("Open Terminal Here", Cmd::Launch("term:".into(), d)), "terminal"),
                    ic(Item::new("System Monitor", Cmd::SysMon), "activity"),
                    Item::sep(),
                    ic(Item::set(if ui.cx.cfg.hide_desktop_icons { "Show Desktop Icons" } else { "Hide Desktop Icons" }, |c| c.hide_desktop_icons = !c.hide_desktop_icons), "eye"),
                ]
            }
        };
        let (x, y) = (ui.i.mouse.0 * ui.c.s, ui.i.mouse.1 * ui.c.s);
        ui.cx.send(Cmd::Show(Popup::Menu("desktop".into(), m, (x, y, false))))
    }
}
