//! The file manager as each of the other systems lays it out. The engine is Finder's; the
//! toolbars, side panels and status bars here belong to one system each.
use super::*;
use crate::config::Fam;

const BLUE: u32 = 0x0066cc;

/// Side panel row: label, symbol, target, indent, heading.
struct Row {
    name: String,
    icon: &'static str,
    to: String,
    deep: f32,
    head: bool,
}
fn row(name: &str, icon: &'static str, to: String, deep: f32) -> Row {
    Row { name: name.into(), icon, to, deep, head: false }
}
fn head(name: &str) -> Row {
    Row { name: name.into(), icon: "", to: String::new(), deep: 0., head: true }
}
fn places(names: &[(&'static str, &'static str)], deep: f32) -> Vec<Row> {
    names.iter().filter_map(|(n, i)| plat::known(n).map(|k| row(n, i, k, deep))).collect()
}
fn tri(ui: &mut Ui, x: f32, y: f32, s: f32, c: Col) {
    ui.c.poly(&[(x - s, y - s * 0.5), (x + s, y - s * 0.5), (x, y + s * 0.6)], c)
}

impl Finder {
    pub(super) fn draw_other(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let foc = ui.i.focused;
        let q = window::begin(ui, w, h, foc, th.win);
        // a sheet on top takes the clicks
        let modal = self.info.is_some() || self.look.is_some();
        let keep = ui.m.active;
        if modal {
            ui.m.active = 1
        }
        let (mut out, grab) = match th.fam {
            Fam::Win10 if th.eleven => self.explorer11(ui, q),
            Fam::Win10 => self.explorer(ui, q),
            Fam::Win7 => self.aero(ui, q),
            Fam::Plasma if th.cin || th.mate => self.nemo(ui, q),
            Fam::Plasma => self.dolphin(ui, q),
            _ => self.nautilus(ui, q),
        };
        if modal {
            ui.m.active = keep;
            out = 0
        }
        if self.info.is_some() {
            self.info_sheet(ui, q)
        }
        if self.look.is_some() {
            self.look_sheet(ui, q)
        }
        self.drag_ghost(ui);
        window::end(ui, q);
        self.keyboard(ui);
        if out == 0 && ui.i.pressed && ui.m.active == 0 && grab.has(ui.i.mouse) {
            if ui.i.dbl {
                out = 3
            } else {
                ui.cx.send(Cmd::DragWindow)
            }
        }
        out
    }
    fn mini(&self, ui: &mut Ui, id: &str, q: R, sym: &str, off: bool) -> bool {
        let th = ui.cx.th.clone();
        let resp = if off { Resp::default() } else { ui.click(hid(id, 90), q) };
        if resp.hover {
            ui.c.rr(q, th.item_r.min(6.), th.hover)
        }
        ui.c.sym_w(sym, q.cx(), q.cy(), 15.5, if off { th.text3 } else { th.text.a(0.85) }, 1.8);
        resp.clicked
    }
    /// Folder names from the top down to here.
    fn trail(&self, cx: &Cx) -> Vec<(String, String)> {
        let mut v = vec![];
        if self.path == "trash:" || self.path == "computer:" {
            return vec![(if self.path == "trash:" { cx.th.app_name("trash").into() } else { Self::pc(cx).into() }, self.path.clone())];
        }
        let home = plat::known("Home");
        let mut p: Option<&Path> = Some(Path::new(&self.path));
        while let Some(x) = p {
            let s = x.to_string_lossy().to_string();
            // Linux file managers start the trail at Home
            if matches!(cx.th.fam, Fam::Gnome | Fam::Plasma) && home.as_deref() == Some(&s) {
                v.push(("Home".to_string(), s));
                v.reverse();
                return v;
            }
            v.push((title_of(&s), s));
            p = x.parent().filter(|x| !x.as_os_str().is_empty());
        }
        if matches!(cx.th.fam, Fam::Win10 | Fam::Win7) {
            v.push((Self::pc(cx).into(), "computer:".into()))
        }
        v.reverse();
        v
    }
    fn pc(cx: &Cx) -> &'static str {
        match cx.th.fam {
            Fam::Win10 => "This PC",
            Fam::Win7 => "Computer",
            Fam::Plasma => "Devices",
            _ => "Other Locations",
        }
    }
    fn crumbs(&mut self, ui: &mut Ui, q: R, sep: &str, f: F, ink: Col) {
        let th = ui.cx.th.clone();
        let t = self.trail(ui.cx);
        let mut from = 0;
        let wid = |t: &[(String, String)]| t.iter().map(|x| measure(&x.0, f).min(170.) + 26.).sum::<f32>();
        while from + 1 < t.len() && wid(&t[from..]) > q.w {
            from += 1
        }
        let mut x = q.x;
        let last = t.len() - 1;
        for (i, (n, p)) in t.iter().enumerate().skip(from) {
            let w = measure(n, f).min(170.) + 8.;
            let b = r(x, q.y, w, q.h);
            let resp = ui.click(hid("crumb", i), b);
            if resp.hover {
                ui.c.rr(b, th.item_r.min(6.), if th.fam == Fam::Win10 { rgb(0xe5f3ff).mix(th.accent, if th.dark { 0.6 } else { 0. }) } else { th.hover })
            }
            ui.c.text(b.inset(-1.), n, if i == last && th.fam == Fam::Gnome { F(f.0, BOLD) } else { f }, ink.a(if i == last || th.fam != Fam::Gnome { 1. } else { 0.65 }), Al::C);
            if resp.clicked && i != last {
                self.go(p, true);
                return;
            }
            x += w;
            if i < last || matches!(th.fam, Fam::Win10 | Fam::Win7) {
                if sep == "/" {
                    ui.c.text(r(x, q.y, 14., q.h), "/", f, ink.a(0.4), Al::C)
                } else {
                    ui.c.sym_w(sep, x + 7., q.cy(), 11., ink.a(0.7), 2.2);
                    0.
                };
                x += 14.
            }
        }
    }
    fn find_box(&mut self, ui: &mut Ui, q: R, hint: &str, right: bool) {
        let id = hid("fsearch", 0);
        let th = ui.cx.th.clone();
        ui.c.sym_w("search", if right { q.right() - 14. } else { q.x + 14. }, q.cy(), 13.5, th.text2, 2.1);
        let t = if right { r(q.x, q.y, q.w - 24., q.h) } else { r(q.x + 22., q.y, q.w - 26., q.h) };
        if ui.field(id, t, &mut self.search, hint, F(12.5, REG), true).0 {
            self.arrange()
        }
        if ui.m.focus == id && ui.key(Key::Esc) {
            self.search.clear();
            self.searching = false;
            ui.m.focus = 0;
            self.ate = true;
            self.arrange()
        }
    }
    fn go_here(&mut self, ui: &mut Ui, t: &str, b: R, clicked: bool) -> bool {
        let drop = self.drag && b.has(ui.i.mouse) && ui.i.inside && !t.is_empty() && t != "computer:";
        if drop && ui.i.released {
            let p: Vec<String> = self.picked().into_iter().map(|e| e.path).collect();
            if t == "trash:" { plat::trash(p) } else { plat::transfer(p, t.into(), true) }
        } else if clicked && !self.drag && !t.is_empty() {
            self.go(t, true)
        }
        drop
    }
    fn count(&self) -> (String, String) {
        let n = self.list.len();
        let a = format!("{n} item{}", if n == 1 { "" } else { "s" });
        let s = self.sel.len();
        if s == 0 {
            return (a, String::new());
        }
        let bytes: u64 = self.picked().iter().filter(|e| !e.dir).map(|e| e.size).sum();
        (a, format!("{s} item{} selected{}", if s == 1 { "" } else { "s" }, if bytes > 0 { format!("  {}", plat::size_str(bytes)) } else { String::new() }))
    }

    // ------------------------------------------------------------ Windows 10

    fn explorer(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let bar = if th.dark { rgb(0x2b2b2b) } else { rgb(0xf5f6f7) };
        let line = th.text.a(if th.dark { 0.20 } else { 0.13 });
        let f = F(12.5, REG);
        // caption with its little toolbar
        ui.c.rect(r(q.x, q.y, q.w, 31.), if th.dark { rgb(0x202020) } else { Col::WHITE });
        ui.cx.icons.file(ui.c, "", "", true, r(q.x + 9., q.y + 8., 17., 17.), th.accent);
        ui.c.rect(r(q.x + 33., q.y + 10., 1., 12.), line);
        let none = self.sel.is_empty();
        if self.mini(ui, "qp", r(q.x + 38., q.y + 4., 23., 23.), "square", none) {
            self.act("info", ui.cx)
        }
        ui.c.sym_w("check", q.x + 49.5, q.y + 15.5, 9., rgb(0xd03030).a(if none { 0.4 } else { 1. }), 3.);
        ui.cx.icons.file(ui.c, "", "", true, r(q.x + 65., q.y + 8., 15., 15.), th.accent);
        if ui.click(hid("qn", 0), r(q.x + 61., q.y + 4., 23., 23.)).clicked {
            self.act("newfolder", ui.cx)
        }
        ui.c.rect(r(q.x + 100., q.y + 10., 1., 12.), line);
        ui.c.sym_w("chevron-down", q.x + 92., q.y + 16., 9., th.text2, 2.6);
        ui.c.text(r(q.x + 109., q.y, q.w - 270., 31.), &crate::tongue::folder(&self.names), f, th.text.a(if ui.i.focused { 1. } else { 0.5 }), Al::L);
        let out = ui.buttons(q, q.y + 15.5, ui.i.focused, true);
        // tabs
        let ty = q.y + 31.;
        let open = ui.cx.cfg.w10_ribbon;
        ui.c.rect(r(q.x, ty, q.w, 24.), if th.dark { rgb(0x202020) } else { Col::WHITE });
        let mut x = q.x;
        for (i, (t, w)) in [("File", 56.), ("Home", 56.), ("Share", 54.), ("View", 50.)].into_iter().enumerate() {
            let b = r(x, ty, w, 24.);
            x += w;
            let resp = ui.click(hid("rtab", i), b);
            let on = open && self.tab == i && i > 0;
            if i == 0 {
                ui.c.rect(b, th.accent.mix(Col::BLACK, if resp.hover { 0.15 } else { 0. }));
                ui.c.text(b, t, f, Col::WHITE, Al::C);
            } else {
                if on {
                    ui.c.rect(r(b.x, b.y, b.w, b.h + 1.), bar);
                    ui.c.stroke(r(b.x, b.y, b.w, b.h + 3.), 0., 1., line);
                }
                ui.c.text(b, t, f, if resp.hover && !on { th.accent } else { th.text }, Al::C);
            }
            if resp.clicked {
                if i == 0 {
                    let (sx, sy) = ui.to_screen(q.x, ty + 24.);
                    let m = vec![Item::new("Open new window", Cmd::Finder(String::new())).k("⌘N"), Item::new("Open in Terminal", Cmd::FinderAct("term".into())), Item::sep(), Item::new("Close", Cmd::CloseWin(0)).k("⌘W")];
                    ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (sx, sy, false))))
                } else if on {
                    ui.cx.cfg.w10_ribbon = false
                } else {
                    ui.cx.cfg.w10_ribbon = true;
                    self.tab = i
                }
            }
        }
        if self.mini(ui, "rchev", r(q.right() - 52., ty + 1., 22., 22.), if open { "chevron-up" } else { "chevron-down" }, false) {
            ui.cx.cfg.w10_ribbon = !open
        }
        ui.c.circle(q.right() - 16., ty + 12., 7.5, th.accent);
        ui.c.text(R::center(q.right() - 16., ty + 12., 16., 16.), "?", F(11., BOLD), Col::WHITE, Al::C);
        let mut y = ty + 24.;
        if open {
            let b = r(q.x, y, q.w, 92.);
            ui.c.rect(b, bar);
            ui.c.rect(r(q.x, y, q.w, 1.), line);
            self.ribbon(ui, b, line);
            // the open tab joins the ribbon
            let tx = q.x + [0., 56., 112., 166.][self.tab.min(3)];
            ui.c.rect(r(tx + 1., y - 1., [0., 54., 52., 48.][self.tab.min(3)], 2.), bar);
            y += 92.;
        }
        ui.c.rect(r(q.x, y, q.w, 1.), line);
        // address row
        let ad = r(q.x, y + 1., q.w, 34.);
        for (i, (s, a, off)) in [("arrow-left", "back", self.back.is_empty()), ("arrow-right", "fwd", self.fwd.is_empty()), ("arrow-up", "up", self.path == "computer:" || self.path == "trash:")].into_iter().enumerate() {
            let k = [0., 28., 72.][i];
            if self.mini(ui, a, r(q.x + 6. + k, ad.y + 5., 26., 24.), s, off) {
                self.act(a, ui.cx)
            }
        }
        ui.c.sym_w("chevron-down", q.x + 69., ad.cy(), 10., th.text2, 2.4);
        let sw = (q.w * 0.24).clamp(120., 230.);
        let a = r(q.x + 108., ad.y + 5., q.w - 108. - sw - 22., 24.);
        for b in [a, r(a.right() + 12., a.y, sw, 24.)] {
            ui.c.rect(b, th.win);
            ui.c.stroke(b, 0., 1., line.a(1.4));
        }
        ui.cx.icons.file(ui.c, "", "", true, r(a.x + 6., a.y + 4., 16., 16.), th.accent);
        ui.c.sym_w("chevron-right", a.x + 32., a.cy(), 11., th.text2, 2.2);
        self.crumbs(ui, r(a.x + 40., a.y + 1., a.w - 96., 22.), "chevron-right", f, th.text);
        ui.c.rect(r(a.right() - 27., a.y, 1., 24.), line);
        if self.mini(ui, "rf", r(a.right() - 25., a.y + 1., 23., 22.), "rotate-cw", false) {
            self.reload()
        }
        let hint = format!("Search {}", self.names);
        self.find_box(ui, r(a.right() + 12., a.y, sw, 24.), &hint, true);
        // panes
        let top = ad.bottom();
        let st = 23.;
        let nav = if self.sidebar_on { (q.w * 0.22).clamp(150., 210.) } else { 0. };
        let body = r(q.x + nav, top, q.w - nav, q.bottom() - top - st);
        self.content(ui, body);
        if nav > 0. {
            let mut v = vec![row("Quick access", "*star", String::new(), 0.)];
            v.extend(places(&[("Desktop", "monitor"), ("Downloads", "download"), ("Documents", "file-text"), ("Pictures", "image")], 1.));
            v.push(row("", "", String::new(), 0.));
            v.push(row("This PC", "monitor", "computer:".into(), 0.));
            v.extend(places(&[("Desktop", "monitor"), ("Documents", "file-text"), ("Downloads", "download"), ("Music", "music"), ("Pictures", "image"), ("Videos", "film")], 1.));
            for d in ui.cx.sys.drives.clone() {
                v.push(row(&format!("{} ({})", d.name, d.root.trim_end_matches('\\')), "hard-drive", d.root, 1.))
            }
            v.push(row("", "", String::new(), 0.));
            v.push(row("Recycle Bin", "trash-2", "trash:".into(), 0.));
            self.tree(ui, r(q.x, top, nav, body.h), &v);
            ui.c.rect(r(q.x + nav - 1., top, 1., body.h), line);
        }
        // status bar
        let s = r(q.x, q.bottom() - st, q.w, st);
        ui.c.rect(s, th.win);
        let (a, b) = self.count();
        let w = ui.c.text(r(s.x + 10., s.y, 300., st), &a, F(12., REG), th.text, Al::L);
        ui.c.text(r(s.x + w + 32., s.y, 300., st), &b, F(12., REG), th.text, Al::L);
        for (i, (sy, v)) in [("list", 1u8), ("image", 0)].into_iter().enumerate() {
            let b = r(s.right() - 50. + i as f32 * 24., s.y + 1., 23., 21.);
            if ui.cx.cfg.finder_view == v {
                ui.c.rect(b, th.accent.a(0.22));
                ui.c.stroke(b, 0., 1., th.accent.a(0.6));
            }
            if self.mini(ui, sy, b, sy, false) {
                ui.cx.cfg.finder_view = v
            }
        }
        (out, r(q.x, q.y, q.w, 31.))
    }
    fn ribbon(&mut self, ui: &mut Ui, b: R, line: Col) {
        let th = ui.cx.th.clone();
        let one = self.sel.len() == 1;
        let any = !self.sel.is_empty();
        // (symbol, colour, label, action, enabled); narrow windows keep the first groups
        type B = (&'static str, u32, &'static str, &'static str, bool);
        let big: &[(&str, &[B], &[B])] = match self.tab {
            2 => &[("Send", &[("share", 0x0078d4, "Share", "openwith", false), ("file-archive", 0xc98f24, "Zip", "", false)], &[]), ("Share with", &[("user", 0x0078d4, "Specific\npeople", "", false)], &[("lock", 0x767676, "Remove access", "", false)])],
            3 => &[],
            _ => &[
                ("Clipboard", &[("copy", 0x0078d4, "Copy", "copy", true), ("clipboard-paste", 0x8a6a3a, "Paste", "paste", true)], &[("scissors", 0x767676, "Cut", "cut", true), ("link", 0x767676, "Copy path", "copypath", true)]),
                ("Organize", &[("x", 0xe03030, "Delete", "trash", true), ("pencil-line", 0x0078d4, "Rename", "rename", true)], &[]),
                ("New", &[("folder-plus", 0xe0a020, "New\nfolder", "newfolder", true)], &[]),
                ("Open", &[("circle-check", 0xd04040, "Properties", "info", true)], &[("folder-open", 0xe0a020, "Open", "open", true), ("app-window", 0x0078d4, "Open with", "openwith", true)]),
                ("Select", &[], &[("grid-3x3", 0x0078d4, "Select all", "all", true), ("square", 0x767676, "Select none", "none", true), ("layout-grid", 0x0078d4, "Invert selection", "invert", true)]),
            ],
        };
        let mut x = b.x + 6.;
        for (gi, (name, bigs, small)) in big.iter().enumerate() {
            let x0 = x;
            let sw = small.iter().map(|s| measure(s.2, F(12., REG)) + 32.).fold(0., f32::max);
            if x + bigs.len() as f32 * 58. + sw > b.right() {
                break;
            }
            let ok = |a: &str, en: bool| en && match a {
                "copy" | "cut" | "copypath" | "trash" | "open" => any,
                "rename" | "info" | "openwith" => one,
                "paste" | "newfolder" => self.real(),
                _ => true,
            };
            let mut hit = None;
            for (i, (s, c, l, a, en)) in bigs.iter().enumerate() {
                let q = r(x, b.y + 4., 58., 66.);
                x += 58.;
                let en = ok(a, *en);
                let resp = if en { ui.click(hid(l, 91 + gi * 10 + i), q) } else { Resp::default() };
                if resp.hover {
                    ui.c.rect(q, th.accent.a(0.14));
                    ui.c.stroke(q, 0., 1., th.accent.a(0.35))
                }
                ui.c.sym_w(s, q.cx(), q.y + 19., 30., rgb(*c).mix(if th.dark { Col::WHITE } else { rgb(*c) }, 0.25).a(if en { 1. } else { 0.35 }), 1.4);
                for (k, t) in l.lines().enumerate() {
                    ui.c.text(r(q.x, q.y + 37. + k as f32 * 14., q.w, 14.), t, F(12., REG), th.text.a(if en { 1. } else { 0.4 }), Al::C);
                }
                if resp.clicked {
                    hit = Some(*a)
                }
            }
            for (i, (s, c, l, a, en)) in small.iter().enumerate() {
                let q = r(x + 2., b.y + 5. + i as f32 * 22., sw - 4., 21.);
                let en = ok(a, *en);
                let resp = if en { ui.click(hid(l, 95 + gi * 10 + i), q) } else { Resp::default() };
                if resp.hover {
                    ui.c.rect(q, th.accent.a(0.14))
                }
                ui.c.sym_w(s, q.x + 11., q.cy(), 15., rgb(*c).a(if en { 1. } else { 0.4 }), 1.9);
                ui.c.text(r(q.x + 24., q.y, sw, q.h), l, F(12., REG), th.text.a(if en { 1. } else { 0.4 }), Al::L);
                if resp.clicked {
                    hit = Some(*a)
                }
            }
            x = (x + sw).max(x0 + measure(name, F(11.5, REG)) + 14.);
            ui.c.text(r(x0, b.bottom() - 20., x - x0, 18.), name, F(11.5, REG), th.text2, Al::C);
            ui.c.rect(r(x + 3., b.y + 4., 1., b.h - 10.), line);
            x += 9.;
            match hit {
                Some("none") => self.sel.clear(),
                Some("invert") => self.sel = (0..self.list.len()).filter(|i| !self.sel.contains(i)).collect(),
                Some(a) => self.act(a, ui.cx),
                None => {}
            }
        }
        if self.tab == 3 {
            // View
            let mut c = ui.cx.cfg.clone();
            let cell = |ui: &mut Ui, x: f32, y: f32, w: f32, s: &str, t: &str, on: bool| {
                let q = r(x, y, w, 21.);
                let resp = ui.click(hid(t, 97), q);
                if on || resp.hover {
                    ui.c.rect(q, th.accent.a(if on { 0.22 } else { 0.12 }))
                }
                ui.c.sym_w(s, q.x + 12., q.cy(), 15., th.accent, 1.8);
                ui.c.text(r(q.x + 25., q.y, w, 21.), t, F(12., REG), th.text, Al::L);
                resp.clicked
            };
            let (x, y) = (b.x + 8., b.y + 5.);
            if cell(ui, x, y, 130., "panel-left", "Navigation pane", self.sidebar_on) {
                self.sidebar_on = !self.sidebar_on
            }
            for (i, (s, t, z)) in [("image", "Extra large icons", 112.), ("layout-grid", "Large icons", 72.), ("grid-3x3", "Medium icons", 48.)].into_iter().enumerate() {
                if cell(ui, x + 146., y + i as f32 * 22., 132., s, t, c.finder_view == 0 && (c.finder_icon_size - z).abs() < 12.) {
                    c.finder_view = 0;
                    c.finder_icon_size = z
                }
            }
            if cell(ui, x + 286., y, 80., "list", "Details", c.finder_view == 1) {
                c.finder_view = 1
            }
            let tick = |ui: &mut Ui, y: f32, t: &str, v: bool| {
                let q = r(x + 384., y, 170., 21.);
                let resp = ui.click(hid(t, 97), q);
                let k = r(q.x + 2., q.cy() - 6.5, 13., 13.);
                ui.c.rect(k, th.win);
                ui.c.stroke(k, 0., 1., if resp.hover { th.accent } else { th.text.a(0.7) });
                if v {
                    ui.c.sym_w("check", k.cx(), k.cy(), 12., th.text, 2.8)
                }
                ui.c.text(r(q.x + 21., q.y, 150., 21.), t, F(12., REG), th.text, Al::L);
                resp.clicked != v
            };
            if b.w > 560. {
                c.finder_extensions = tick(ui, y, "File name extensions", c.finder_extensions);
                c.finder_hidden = tick(ui, y + 22., "Hidden items", c.finder_hidden);
            }
            for (t, a, w) in [("Panes", 0., 138.), ("Layout", 146., 222.), ("Show/hide", 384., 170.)] {
                if x + a + w < b.right() {
                    ui.c.text(r(x + a, b.bottom() - 20., w, 18.), t, F(11.5, REG), th.text2, Al::C);
                    ui.c.rect(r(x + a + w + 3., b.y + 4., 1., b.h - 10.), line);
                }
            }
            ui.cx.cfg = c;
        }
    }
    /// Windows' navigation tree.
    fn tree(&mut self, ui: &mut Ui, v: R, rows: &[Row]) {
        let th = ui.cx.th.clone();
        let seven = th.fam == Fam::Win7;
        ui.c.rect(v, if seven { th.glass_side.tint } else { th.win });
        let rh = if seven { 21. } else if th.eleven { 32. } else { 23. };
        let hh = |x: &Row| if x.name.is_empty() { 9. } else { rh };
        let total = rows.iter().map(hh).sum::<f32>() + 16.;
        let id = hid("fside", 0);
        let off = ui.scroll_begin(id, v, total);
        let mut y = v.y + 6. - off;
        let mut picked = false;
        for (i, x) in rows.iter().enumerate() {
            let h = hh(x);
            if x.name.is_empty() {
                y += h;
                continue;
            }
            let b = r(v.x + if seven || th.eleven { 4. } else { 0. }, y, v.w - if seven || th.eleven { 8. } else { 1. }, h);
            y += h;
            let resp = ui.click(hid("tree", i), b);
            let on = !x.to.is_empty() && x.to == self.path && !picked;
            picked |= on;
            let drop = self.go_here(ui, &x.to, b, resp.clicked);
            self.wash(ui, b, on || drop, resp.hover);
            let ix = b.x + 26. + x.deep * 14.;
            if x.deep == 0. {
                // expander
                if seven { tri(ui, b.x + 9., b.cy(), 3.6, th.text2) } else { ui.c.sym_w("chevron-down", b.x + 11., b.cy(), 10., th.text2, 2.4) }
            }
            let ic = r(ix - 2., b.cy() - 8., 16., 16.);
            match x.icon {
                "hard-drive" => super::super::super::icons::drive(ui.c, ic),
                "monitor" if x.deep == 0. => super::super::super::icons::pc(ui.c, ic),
                "*star" => ui.c.sym_w("*star", ic.cx(), ic.cy(), 16., if seven { rgb(0xf2b91d) } else { rgb(0x2f8fe8) }, 1.6),
                "trash-2" => ui.c.sym_w("trash-2", ic.cx(), ic.cy(), 15., th.text2, 1.8),
                "" => {}
                _ => ui.cx.icons.file(ui.c, &x.to, &x.name, true, ic, th.accent),
            }
            ui.c.text(r(ix + 20., b.y, b.right() - ix - 38., b.h), &crate::tongue::folder(&x.name), F(12.5, REG), if seven && x.deep == 0. { rgb(0x1a3f7a).mix(th.text, if th.dark { 1. } else { 0. }) } else { th.text }, Al::L);
            if !seven && x.deep > 0. && i < 6 {
                ui.c.sym_w("pin", b.right() - 14., b.cy(), 10., th.text3.a(1.4), 2.)
            }
        }
        ui.scroll_end(id, v, total);
    }
    /// Row highlight in the two Windows styles.
    pub(super) fn wash(&self, ui: &mut Ui, b: R, on: bool, hover: bool) {
        let th = ui.cx.th.clone();
        if !on && !hover {
            return;
        }
        if th.fam == Fam::Win7 {
            let (a, z, l) = if on { (0xdcebfc, 0xc1dbfc, 0x7da2ce) } else { (0xfafbfd, 0xebf3fd, 0xb8d6fb) };
            let k = |v: u32| rgb(v).mix(rgb(0x2f4f7a), if th.dark { 0.75 } else { 0. });
            ui.c.rr_grad(b, 3., k(a), k(z), false);
            ui.c.stroke(b, 3., 1., k(l));
        } else {
            if th.eleven {
                return ui.c.rr(b.inset(1.), 4., th.text.a(if on { 0.10 } else { 0.05 }));
            }
            ui.c.rect(b, if th.dark { Col::WHITE.a(if on { 0.18 } else { 0.10 }) } else { rgb(if on { 0xcce8ff } else { 0xe5f3ff }) });
            if on && hover && !th.dark {
                ui.c.stroke(b, 0., 1., rgb(0x99d1ff))
            }
        }
    }

    // ------------------------------------------------------------ Windows 11

    fn explorer11(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let line = th.text.a(0.08);
        let f = F(12.5, REG);
        ui.c.rr4(r(q.x, q.y, q.w, 41.), [8., 8., 0., 0.], if th.dark { rgb(0x202020) } else { rgb(0xe8ebef) });
        // the open folder's tab
        let bar = if th.dark { rgb(0x2b2b2b) } else { rgb(0xf7f8fa) };
        let t = r(q.x + 8., q.y + 8., 240f32.min(q.w * 0.4), 33.);
        ui.c.rr4(t, [8., 8., 0., 0.], bar);
        ui.cx.icons.file(ui.c, "", "", true, r(t.x + 10., t.cy() - 9., 17., 17.), th.accent);
        ui.c.text(r(t.x + 34., t.y, t.w - 66., t.h), &crate::tongue::folder(&self.names), F(12., REG), th.text, Al::L);
        let mut close = 0;
        if self.mini(ui, "tabx", r(t.right() - 28., t.cy() - 11., 22., 22.), "x", false) {
            close = 1
        }
        if self.mini(ui, "tabn", r(t.right() + 6., t.cy() - 13., 28., 26.), "plus", false) {
            ui.cx.send(Cmd::Finder(String::new()))
        }
        let out = ui.buttons(q, q.y + 16., ui.i.focused, true).max(close);
        // address row
        let ad = r(q.x, q.y + 41., q.w, 46.);
        ui.c.rect(ad, bar);
        for (i, (s, a, off)) in [("arrow-left", "back", self.back.is_empty()), ("arrow-right", "fwd", self.fwd.is_empty()), ("arrow-up", "up", self.path == "computer:" || self.path == "trash:"), ("rotate-cw", "refresh", false)].into_iter().enumerate() {
            if self.mini(ui, a, r(q.x + 8. + i as f32 * 38., ad.y + 7., 34., 32.), s, off) {
                self.act(a, ui.cx)
            }
        }
        let sw = (q.w * 0.24).clamp(130., 260.);
        let a = r(q.x + 164., ad.y + 7., q.w - 164. - sw - 20., 32.);
        let s = r(a.right() + 8., a.y, sw, 32.);
        for b in [a, s] {
            ui.c.rr(b, 4., if th.dark { rgb(0x343434) } else { Col::WHITE });
            ui.c.stroke(b, 4., 1., line);
        }
        ui.c.sym_w("monitor", a.x + 18., a.cy(), 14., th.text2, 1.9);
        self.crumbs(ui, r(a.x + 34., a.y + 4., a.w - 44., 24.), "chevron-right", f, th.text);
        let hint = format!("Search {}", self.names);
        self.find_box(ui, s, &hint, true);
        // command bar
        let cb = r(q.x, ad.bottom(), q.w, 46.);
        ui.c.rect(cb, bar);
        ui.c.rect(r(q.x, cb.bottom() - 1., q.w, 1.), line);
        let any = !self.sel.is_empty();
        let one = self.sel.len() == 1;
        let real = self.real();
        let mut x = cb.x + 10.;
        let mut hit = None;
        for (s, t, a, ok) in [
            ("circle-plus", "New", "newfolder", real), ("", "", "", false), ("scissors", "", "cut", any), ("copy", "", "copy", any), ("clipboard-paste", "", "paste", real), ("pencil-line", "", "rename", one), ("trash-2", "", "trash", any), ("", "", "", false),
            ("arrow-up-down", "Sort", "*sort", true), ("layout-grid", "View", "*view", true), ("", "", "", false), ("ellipsis", "", "*more", true),
        ] {
            if s.is_empty() {
                ui.c.rect(r(x + 5., cb.y + 12., 1., 22.), line.a(1.6));
                x += 12.;
                continue;
            }
            let w = if t.is_empty() { 38. } else { measure(t, f) + if a.starts_with('*') { 58. } else { 46. } };
            let b = r(x, cb.y + 6., w - 2., 34.);
            x += w;
            let resp = if ok { ui.click(hid(a, 98), b) } else { Resp::default() };
            if resp.hover {
                ui.c.rr(b, 4., th.hover)
            }
            let c = th.text.a(if ok { 1. } else { 0.35 });
            ui.c.sym_w(s, b.x + 18., b.cy(), 16.5, if a == "newfolder" && ok { th.accent.mix(Col::WHITE, if th.dark { 0.3 } else { 0. }) } else { c }, 1.7);
            ui.c.text(r(b.x + 34., b.y, w, b.h), t, f, c, Al::L);
            if a.starts_with('*') && !t.is_empty() {
                ui.c.sym_w("chevron-down", b.right() - 11., b.cy(), 10., th.text2, 2.2)
            }
            if resp.clicked {
                hit = Some((a, b))
            }
        }
        if let Some((a, b)) = hit {
            let at = ui.to_screen(b.x, b.bottom() + 2.);
            let cfg = ui.cx.cfg.clone();
            let m = match a {
                "*view" => vec![
                    Item::set("Large icons", |c| { c.finder_view = 0; c.finder_icon_size = 88. }).on(cfg.finder_view == 0 && cfg.finder_icon_size > 70.),
                    Item::set("Medium icons", |c| { c.finder_view = 0; c.finder_icon_size = 56. }).on(cfg.finder_view == 0 && cfg.finder_icon_size <= 70.),
                    Item::set("Details", |c| c.finder_view = 1).on(cfg.finder_view == 1),
                    Item::sep(),
                    Item::set("File name extensions", |c| c.finder_extensions = !c.finder_extensions).on(cfg.finder_extensions),
                    Item::set("Hidden items", |c| c.finder_hidden = !c.finder_hidden).on(cfg.finder_hidden),
                ],
                "*sort" => [("Name", "name", Sort::Name), ("Date modified", "date", Sort::Date), ("Type", "kind", Sort::Kind), ("Size", "size", Sort::Size)].into_iter().map(|(n, k, c)| Item::new(n, Cmd::FinderAct(format!("sort:{k}"))).on(self.sort == c)).collect(),
                "*more" => vec![Item::new("Select all", Cmd::FinderAct("all".into())), Item::new("Properties", Cmd::FinderAct("info".into())), Item::new("Copy as path", Cmd::FinderAct("copypath".into())), Item::sep(), Item::new("Open in Terminal", Cmd::FinderAct("term".into()))],
                _ => vec![],
            };
            if m.is_empty() { self.act(a, ui.cx) } else { ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (at.0, at.1, false)))) }
        }
        let top = cb.bottom();
        let st = 28.;
        let nav = if self.sidebar_on { (q.w * 0.22).clamp(160., 220.) } else { 0. };
        let body = r(q.x + nav, top, q.w - nav, q.bottom() - top - st);
        ui.c.rect(r(q.x, top, q.w, body.h), th.win);
        self.content(ui, body);
        if nav > 0. {
            let mut v = vec![row("Home", "house", plat::known("Home").unwrap_or_default(), 0.), row("", "", String::new(), 0.)];
            v.extend(places(&[("Desktop", "monitor"), ("Downloads", "download"), ("Documents", "file-text"), ("Pictures", "image"), ("Music", "music"), ("Videos", "film")], 0.6));
            v.push(row("", "", String::new(), 0.));
            v.push(row("This PC", "monitor", "computer:".into(), 0.));
            for d in ui.cx.sys.drives.clone() {
                v.push(row(&if d.root.contains('\\') { format!("{} ({})", d.name, d.root.trim_end_matches('\\')) } else { d.name.clone() }, "hard-drive", d.root, 1.))
            }
            v.push(row("Recycle Bin", "trash-2", "trash:".into(), 0.));
            self.tree(ui, r(q.x, top, nav, body.h), &v);
            ui.c.rect(r(q.x + nav - 1., top, 1., body.h), line);
        }
        let s = r(q.x, q.bottom() - st, q.w, st);
        ui.c.rr4(s, [0., 0., 8., 8.], th.win);
        ui.c.rect(r(s.x, s.y, s.w, 1.), line);
        let (a, b) = self.count();
        let w = ui.c.text(r(s.x + 16., s.y, 300., st), &a, F(12., REG), th.text2, Al::L);
        ui.c.text(r(s.x + w + 38., s.y, 300., st), &b, F(12., REG), th.text2, Al::L);
        (out, r(q.x, q.y, q.w, 41.))
    }

    // ------------------------------------------------------------ Windows 7

    fn aero(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let (out, i) = frame7(ui, q, 66.);
        // back and forward sit on the glass
        let cy = q.y + 45.;
        for (k, (s, a, off)) in [("arrow-left", "back", self.back.is_empty()), ("arrow-right", "fwd", self.fwd.is_empty())].into_iter().enumerate() {
            let c = (q.x + 25. + k as f32 * 30., cy);
            if orb7(ui, a, c, s, off) {
                self.act(a, ui.cx)
            }
        }
        let sw = (q.w * 0.25).clamp(130., 230.);
        let a = r(q.x + 78., cy - 12., q.w - 78. - sw - 20., 24.);
        let s = r(a.right() + 8., a.y, sw, 24.);
        for (b, al) in [(a, 0.92), (s, 0.80)] {
            ui.c.rr(b, 2., if th.dark { rgb(0x23262b).a(al) } else { Col::WHITE.a(al) });
            ui.c.stroke(b, 2., 1., Col::BLACK.a(0.38));
            ui.c.stroke(b.inset(-1.), 3., 1., Col::WHITE.a(0.35));
        }
        ui.cx.icons.file(ui.c, "", "", true, r(a.x + 5., a.y + 4., 16., 16.), th.accent);
        self.crumbs(ui, r(a.x + 26., a.y + 1., a.w - 60., 22.), "*play", F(12.5, REG), th.text);
        ui.c.rect(r(a.right() - 25., a.y + 1., 1., 22.), Col::BLACK.a(0.2));
        if self.mini(ui, "rf", r(a.right() - 24., a.y + 1., 23., 22.), "refresh-cw", false) {
            self.reload()
        }
        let hint = format!("Search {}", self.names);
        self.find_box(ui, s, &hint, true);
        // command bar
        let cb = r(i.x, i.y, i.w, 32.);
        let any = !self.sel.is_empty();
        let mut items = vec![("Organize", "organize", true)];
        if any {
            items.push(("Open", "open", false))
        }
        if self.path == "trash:" {
            items.push(("Empty the Recycle Bin", "empty", false))
        } else if self.real() {
            items.push(("New folder", "newfolder", false))
        }
        if any {
            items.push(("Copy", "copy", false));
            items.push(("Delete", "trash", false))
        }
        let hit = command7(ui, cb, &items);
        match hit {
            Some("organize") => {
                let (x, y) = ui.to_screen(cb.x + 8., cb.bottom() - 2.);
                let m = self.menu_for(any, ui.cx);
                ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (x, y, false))))
            }
            Some("empty") => {
                if let Some(c) = self.menu_for(false, ui.cx).into_iter().next().and_then(|i| i.cmd) {
                    ui.cx.send(*c)
                }
            }
            Some(a) => self.act(a, ui.cx),
            None => {}
        }
        for (k, (sy, v)) in [("layout-grid", 0u8), ("list", 1)].into_iter().enumerate() {
            if self.mini(ui, sy, r(cb.right() - 60. + k as f32 * 27., cb.y + 4., 25., 23.), sy, false) {
                ui.cx.cfg.finder_view = v
            }
        }
        let dh = 58.;
        let top = cb.bottom();
        let nav = (q.w * 0.21).clamp(140., 185.);
        let body = r(i.x + nav, top, i.w - nav, i.bottom() - top - dh);
        self.content(ui, body);
        let mut v = vec![row("Favorites", "*star", String::new(), 0.)];
        v.extend(places(&[("Desktop", "monitor"), ("Downloads", "download")], 1.));
        v.push(row("", "", String::new(), 0.));
        v.push(row("Libraries", "folder", String::new(), 0.));
        v.extend(places(&[("Documents", "file-text"), ("Music", "music"), ("Pictures", "image"), ("Videos", "film")], 1.));
        v.push(row("", "", String::new(), 0.));
        v.push(row("Computer", "monitor", "computer:".into(), 0.));
        for d in ui.cx.sys.drives.clone() {
            v.push(row(&format!("{} ({})", d.name, d.root.trim_end_matches('\\')), "hard-drive", d.root, 1.))
        }
        v.push(row("", "", String::new(), 0.));
        v.push(row("Recycle Bin", "trash-2", "trash:".into(), 0.));
        self.tree(ui, r(i.x, top, nav, body.h), &v);
        ui.c.rect(r(i.x + nav - 1., top, 1., body.h), rgb(0xd6e5f5).a(if th.dark { 0.12 } else { 1. }));
        // details pane
        let d = r(i.x, i.bottom() - dh, i.w, dh);
        band7(ui, d, true);
        let one = self.picked().into_iter().next().filter(|_| self.sel.len() == 1);
        match one {
            Some(e) => {
                ui.cx.icons.file(ui.c, &e.path, &e.name, e.dir, r(d.x + 12., d.y + 6., 46., 46.), th.accent);
                let t = self.label(&e, ui.cx);
                ui.c.text(r(d.x + 70., d.y + 9., d.w * 0.4, 20.), &t, F(14., REG), th.text, Al::L);
                ui.c.text(r(d.x + 70., d.y + 29., d.w * 0.4, 18.), &kind(&e), F(12., REG), th.text2, Al::L);
                ui.c.text(r(d.x + d.w * 0.5, d.y + 10., d.w * 0.5, 18.), &format!("Date modified: {}", when(e.time)), F(12., REG), th.text2, Al::L);
                if !e.dir {
                    ui.c.text(r(d.x + d.w * 0.5, d.y + 28., d.w * 0.5, 18.), &format!("Size: {}", plat::size_str(e.size)), F(12., REG), th.text2, Al::L);
                }
            }
            None => {
                ui.cx.icons.file(ui.c, "", "", true, r(d.x + 12., d.y + 6., 46., 46.), th.accent);
                let (a, b) = self.count();
                ui.c.text(r(d.x + 70., d.y, 300., d.h), if b.is_empty() { &a } else { &b }, F(14., REG), th.text, Al::L);
            }
        }
        (out, r(q.x, q.y, q.w, 66.))
    }

    // ------------------------------------------------------------ KDE

    /// Nemo and Caja: menus across the top, a path of buttons, places by group.
    fn nemo(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let f = F(13., REG);
        let tb = 32.;
        let (mb, bar) = (26., 42.);
        let top0 = tb + mb + bar;
        ui.c.rect(r(q.x, q.y, q.w, top0), th.toolbar);
        let here = if plat::known("Home").as_deref() == Some(&self.path) { "Home".to_string() } else { self.names.clone() };
        ui.c.text(r(q.x + 100., q.y, q.w - 200., tb), &here, F(13.5, SEMI), th.text.a(if ui.i.focused { 1. } else { 0.55 }), Al::C);
        let out = ui.buttons(q, q.y + tb / 2., ui.i.focused, true);
        // menus
        let any = !self.sel.is_empty();
        let mut x = q.x + 6.;
        let act = |a: &str| Cmd::FinderAct(a.into());
        let go = |n: &str, i: &str| Item::new(n, Cmd::FinderAct(format!("go:{}", plat::known(n).unwrap_or_default()))).i(i);
        let menus: Vec<(&str, Vec<Item>)> = vec![
            ("File", self.menu_for(any, ui.cx)),
            ("Edit", vec![Item::new("Cut", act("cut")).k("⌘X").dis(!any), Item::new("Copy", act("copy")).k("⌘C").dis(!any), Item::new("Paste", act("paste")).k("⌘V"), Item::sep(), Item::new("Select All", act("all")).k("⌘A")]),
            ("View", vec![Item::set("Icons", |c| c.finder_view = 0).on(ui.cx.cfg.finder_view == 0), Item::set("List", |c| c.finder_view = 1).on(ui.cx.cfg.finder_view == 1), Item::sep(), Item::set("Show Hidden Files", |c| c.finder_hidden = !c.finder_hidden).on(ui.cx.cfg.finder_hidden)]),
            ("Go", vec![go("Home", "house"), go("Desktop", "monitor"), go("Documents", "file-text"), go("Downloads", "download"), Item::sep(), Item::new("Computer", act("go:computer:")).i("hard-drive"), Item::new("Trash", act("go:trash:")).i("trash-2")]),
            ("Help", vec![Item::new("Documentation", Cmd::Docs("".into())), Item::new(if th.cin { "About Files" } else { "About Caja" }, Cmd::Settings("About".into()))]),
        ];
        for (t, m) in menus {
            let b = r(x, q.y + tb, measure(t, f) + 18., mb);
            let resp = ui.click(hid(t, 88), b);
            if resp.hover {
                ui.c.rr(b.inset(1.), 4., th.text.a(0.09))
            }
            ui.c.text(b, t, f, th.text, Al::C);
            if resp.down {
                let (sx, sy) = ui.to_screen(b.x, b.bottom());
                ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (sx, sy, false))))
            }
            x = b.right();
        }
        // toolbar
        let y = q.y + tb + mb + 5.;
        let mut x = q.x + 6.;
        let up = std::path::Path::new(&self.path).parent().is_none();
        for (s, a, off) in [("arrow-left", "back", self.back.is_empty()), ("arrow-right", "fwd", self.fwd.is_empty()), ("arrow-up", "up", up)] {
            if self.mini(ui, a, r(x, y, 32., 32.), s, off) {
                self.act(a, ui.cx)
            }
            x += 33.
        }
        x += 6.;
        let mut rx = q.right() - 38.;
        for (s, v) in [("list", 1u8), ("layout-grid", 0)] {
            let b = r(rx, y, 32., 32.);
            if ui.cx.cfg.finder_view == v {
                ui.c.rr(b, th.ctl_r, th.text.a(0.14))
            }
            if self.mini(ui, s, b, s, false) {
                ui.cx.cfg.finder_view = v;
                self.cols.clear()
            }
            rx -= 34.
        }
        if self.mini(ui, "ksearch", r(rx, y, 32., 32.), "search", false) {
            self.searching = !self.searching;
            ui.m.focus = if self.searching { hid("fsearch", 0) } else { 0 };
            if !self.searching {
                self.search.clear();
                self.arrange()
            }
        }
        let l = r(x, y, rx - x - 6., 32.);
        ui.c.rr(l, th.ctl_r, th.win.a(if th.cin { 0.75 } else { 1. }));
        ui.c.stroke(l, th.ctl_r, 1., th.text.a(0.14));
        self.crumbs(ui, r(l.x + 6., l.y + 3., l.w - 12., 26.), "chevron-right", f, th.text);
        ui.c.rect(r(q.x, q.y + top0 - 1., q.w, 1.), th.sep);
        let mut top = q.y + top0;
        let side = (q.w * 0.22).clamp(150., 195.);
        if self.searching {
            let s = r(q.x + side, top, q.w - side, 42.);
            ui.c.rect(s, th.toolbar);
            let b = s.inset(6.);
            ui.c.rr(b, th.ctl_r, th.win);
            ui.c.stroke(b, th.ctl_r, 1.3, th.accent);
            self.find_box(ui, b, "Search…", false);
            top += 42.;
        }
        let st = 26.;
        self.content(ui, r(q.x + side, top, q.w - side, q.bottom() - top - st));
        // places
        let v = r(q.x, q.y + top0, side, q.h - top0 - st);
        ui.c.rect(v, th.glass_side.tint);
        ui.c.rect(r(v.right() - 1., v.y, 1., v.h), th.sep);
        let mut rows = vec![head(if th.cin { "My Computer" } else { "Computer" })];
        rows.extend(places(&[("Home", "house"), ("Desktop", "monitor"), ("Documents", "file-text"), ("Downloads", "download"), ("Music", "music"), ("Pictures", "image"), ("Videos", "film")], 0.));
        rows.push(row("Trash", "trash-2", "trash:".into(), 0.));
        rows.push(head("Devices"));
        for d in ui.cx.sys.drives.clone() {
            rows.push(row(&d.name, "hard-drive", d.root, 0.))
        }
        let total = rows.len() as f32 * 30. + 12.;
        let id = hid("fside", 0);
        let off = ui.scroll_begin(id, v, total);
        let mut yy = v.y + 4. - off;
        for (i, x) in rows.iter().enumerate() {
            let b = r(v.x + 5., yy, v.w - 11., 29.);
            yy += 30.;
            if x.head {
                ui.c.text(r(b.x + 6., b.y + 4., b.w, 22.), &crate::tongue::folder(&x.name), F(12.5, BOLD), th.text, Al::L);
                continue;
            }
            let resp = ui.click(hid("place", i), b);
            let on = x.to == self.path;
            let drop = self.go_here(ui, &x.to, b, resp.clicked);
            if on || drop {
                ui.c.rr(b, th.item_r, th.accent.a(if ui.i.focused { 1. } else { 0.55 }))
            } else if resp.hover {
                ui.c.rr(b, th.item_r, th.text.a(0.08))
            }
            let ink = if on || drop { Col::WHITE } else { th.text };
            ui.c.sym_w(x.icon, b.x + 20., b.cy(), 16., ink.a(0.92), 1.9);
            ui.c.text(r(b.x + 37., b.y, b.w - 40., b.h), &crate::tongue::folder(&x.name), f, ink, Al::L);
        }
        ui.scroll_end(id, v, total);
        // status bar across the whole window
        let s = r(q.x, q.bottom() - st, q.w, st);
        ui.c.rect(s, th.toolbar);
        ui.c.rect(r(s.x, s.y, s.w, 1.), th.sep);
        let n = self.list.len();
        let free = ui.cx.sys.drives.iter().find(|d| self.path.starts_with(&d.root)).map(|d| format!(", Free space: {}", plat::size_str(d.free))).unwrap_or_default();
        let t = if any { self.count().1 } else { format!("{n} item{}{free}", if n == 1 { "" } else { "s" }) };
        ui.c.text(s, &t, F(12., REG), th.text2, Al::C);
        let mut z = ((ui.cx.cfg.finder_icon_size - 32.) / 96.).clamp(0., 1.);
        if s.w > 560. && ui.slider(hid("kzoom", 0), r(s.right() - 130., s.y, 116., st), &mut z) {
            ui.cx.cfg.finder_icon_size = 32. + z * 96.
        }
        (out, r(q.x, q.y, q.w, tb))
    }
    fn dolphin(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let f = F(13., REG);
        ui.c.rect(r(q.x, q.y, q.w, 72.), th.toolbar);
        ui.cx.icons.file(ui.c, "", "", true, r(q.x + 8., q.y + 6., 17., 17.), th.accent);
        ui.c.text(r(q.x + 100., q.y, q.w - 200., 29.), &format!("{} — Dolphin", if plat::known("Home").as_deref() == Some(&self.path) { "Home" } else { &self.names }), f, th.text.a(if ui.i.focused { 1. } else { 0.55 }), Al::C);
        let out = ui.buttons(q, q.y + 15., ui.i.focused, true);
        // toolbar
        let y = q.y + 33.;
        let mut x = q.x + 6.;
        for (s, a, off) in [("chevron-left", "back", self.back.is_empty()), ("chevron-right", "fwd", self.fwd.is_empty())] {
            if self.mini(ui, a, r(x, y, 32., 32.), s, off) {
                self.act(a, ui.cx)
            }
            x += 33.
        }
        x += 6.;
        for (s, v) in [("layout-grid", 0u8), ("columns-3", 2), ("list", 1)] {
            let b = r(x, y, 32., 32.);
            if ui.cx.cfg.finder_view == v {
                ui.c.rr(b, 4., th.accent.a(0.25));
                ui.c.stroke(b, 4., 1., th.accent)
            }
            if self.mini(ui, s, b, s, false) {
                ui.cx.cfg.finder_view = v;
                self.cols.clear()
            }
            x += 34.
        }
        x += 8.;
        let mut rx = q.right() - 40.;
        let any = !self.sel.is_empty();
        if self.mini(ui, "kmenu", r(rx, y, 32., 32.), "menu", false) {
            let (sx, sy) = ui.to_screen(rx, y + 34.);
            let m = self.menu_for(any, ui.cx);
            ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (sx, sy, false))))
        }
        rx -= 34.;
        if self.mini(ui, "ksearch", r(rx, y, 32., 32.), "search", false) {
            self.searching = !self.searching;
            ui.m.focus = if self.searching { hid("fsearch", 0) } else { 0 };
            if !self.searching {
                self.search.clear();
                self.arrange()
            }
        }
        // location bar
        let l = r(x, y, rx - x - 6., 32.);
        ui.c.sym_w("chevron-right", l.x + 8., l.cy(), 13., th.text2, 2.);
        self.crumbs(ui, r(l.x + 18., l.y + 3., l.w - 20., 26.), "chevron-right", f, th.text);
        ui.c.rect(r(q.x, q.y + 71., q.w, 1.), th.sep);
        let mut top = q.y + 72.;
        let side = (q.w * 0.21).clamp(140., 180.);
        if self.searching {
            let s = r(q.x + side, top, q.w - side, 40.);
            ui.c.rect(s, th.toolbar);
            let b = s.inset(6.);
            ui.c.rr(b, 4., th.win);
            ui.c.stroke(b, 4., 1., th.accent);
            self.find_box(ui, b, "Search…", false);
            top += 40.;
        }
        let st = 28.;
        let body = r(q.x + side, top, q.w - side, q.bottom() - top - st);
        self.content(ui, body);
        // places
        let v = r(q.x, q.y + 72., side, q.h - 72.);
        ui.c.rect(v, th.glass_side.tint);
        ui.c.rect(r(v.right() - 1., v.y, 1., v.h), th.sep);
        let mut rows = vec![head("Places")];
        rows.extend(places(&[("Home", "house"), ("Desktop", "monitor"), ("Documents", "file-text"), ("Downloads", "download"), ("Music", "music"), ("Pictures", "image"), ("Videos", "film")], 0.));
        rows.push(row("Wastebin", "trash-2", "trash:".into(), 0.));
        rows.push(head("Devices"));
        for d in ui.cx.sys.drives.clone() {
            rows.push(row(&d.name, "hard-drive", d.root, 0.))
        }
        let total = rows.len() as f32 * 29. + 12.;
        let id = hid("fside", 0);
        let off = ui.scroll_begin(id, v, total);
        let mut yy = v.y + 4. - off;
        for (i, x) in rows.iter().enumerate() {
            let b = r(v.x + 4., yy, v.w - 9., 28.);
            yy += 29.;
            if x.head {
                ui.c.text(r(b.x + 6., b.y + 4., b.w, 22.), &crate::tongue::folder(&x.name), F(12., REG), th.text2, Al::L);
                continue;
            }
            let resp = ui.click(hid("place", i), b);
            let on = x.to == self.path;
            let drop = self.go_here(ui, &x.to, b, resp.clicked);
            if on || drop {
                ui.c.rr(b, 4., th.accent.a(if ui.i.focused { 0.38 } else { 0.22 }));
                ui.c.stroke(b, 4., 1., th.accent)
            } else if resp.hover {
                ui.c.rr(b, 4., th.accent.a(0.16));
                ui.c.stroke(b, 4., 1., th.accent.a(0.6))
            }
            ui.c.sym_w(x.icon, b.x + 16., b.cy(), 17., th.text.a(0.9), 1.7);
            ui.c.text(r(b.x + 32., b.y, b.w - 36., b.h), &crate::tongue::folder(&x.name), f, th.text, Al::L);
        }
        ui.scroll_end(id, v, total);
        // status bar: summary, zoom, free space
        let s = r(q.x + side, q.bottom() - st, q.w - side, st);
        ui.c.rect(s, th.toolbar);
        ui.c.rect(r(s.x, s.y, s.w, 1.), th.sep);
        let (d, n) = self.list.iter().fold((0, 0), |a, e| if e.dir { (a.0 + 1, a.1) } else { (a.0, a.1 + 1) });
        let p = |n: usize, s: &str| format!("{n} {s}{}", if n == 1 { "" } else { "s" });
        let bytes: u64 = self.list.iter().filter(|e| !e.dir).map(|e| e.size).sum();
        let t = if any { self.count().1 } else { format!("{}, {} ({})", p(d, "folder"), p(n, "file"), plat::size_str(bytes)) };
        ui.c.text(r(s.x + 10., s.y, s.w * 0.5, st), &t, F(12., REG), th.text, Al::L);
        let mut z = ((ui.cx.cfg.finder_icon_size - 32.) / 96.).clamp(0., 1.);
        if s.w > 430. {
            ui.c.text(r(s.right() - 330., s.y, 60., st), "Zoom:", F(12., REG), th.text2, Al::Rt);
            if ui.slider(hid("kzoom", 0), r(s.right() - 262., s.y, 110., st), &mut z) {
                ui.cx.cfg.finder_icon_size = 32. + z * 96.
            }
            let free = ui.cx.sys.drives.iter().find(|d| self.path.starts_with(&d.root)).map(|d| (d.free, d.total));
            if let Some((fr, tot)) = free {
                let b = r(s.right() - 132., s.y + 5., 124., 18.);
                ui.c.rr(b, 3., th.text.a(0.10));
                ui.c.rr(r(b.x, b.y, b.w * (1. - fr as f32 / tot.max(1) as f32), b.h), 3., th.accent.a(0.35));
                ui.c.text(b, &format!("{} free", plat::size_str(fr)), F(11., REG), th.text, Al::C);
            }
        }
        (out, r(q.x, q.y, q.w, 72.))
    }

    // ------------------------------------------------------------ GNOME

    fn nautilus(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let hb = 47.;
        let side = if self.sidebar_on { (q.w * 0.25).clamp(160., 220.) } else { 0. };
        let body = r(q.x + side, q.y + hb, q.w - side, q.h - hb);
        self.content(ui, body);
        ui.c.rect(r(body.x, q.y, body.w, hb), th.win);
        if side > 0. {
            let v = r(q.x, q.y, side, q.h);
            ui.c.rect(v, th.glass_side.tint);
            ui.c.text(r(v.x + 40., v.y, v.w - 80., hb), "Files", F(14.5, BOLD), th.text, Al::C);
            if self.mini(ui, "gs", r(v.x + 7., v.y + 7., 33., 33.), "search", false) {
                self.searching = true;
                ui.m.focus = hid("fsearch", 0)
            }
            if self.mini(ui, "gm", r(v.right() - 40., v.y + 7., 33., 33.), "menu", false) {
                let (sx, sy) = ui.to_screen(v.right() - 40., v.y + 42.);
                let hidden = ui.cx.cfg.finder_hidden;
                let m = vec![Item::new("New Window", Cmd::Finder(String::new())).k("⌘N"), Item::sep(), Item::set("Show Hidden Files", |c| c.finder_hidden = !c.finder_hidden).on(hidden), Item::set("Show File Extensions", |c| c.finder_extensions = !c.finder_extensions).on(ui.cx.cfg.finder_extensions), Item::sep(), Item::new("Preferences", Cmd::Settings("Finder".into()))];
                ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (sx, sy, false))))
            }
            let mut rows = places(&[("Home", "house")], 0.);
            rows.push(row("Trash", "trash-2", "trash:".into(), 0.));
            rows.push(head(""));
            rows.extend(places(&[("Desktop", "monitor"), ("Documents", "file-text"), ("Downloads", "download"), ("Music", "music"), ("Pictures", "image"), ("Videos", "film")], 0.));
            rows.push(head(""));
            for d in ui.cx.sys.drives.clone() {
                rows.push(row(&d.name, "hard-drive", d.root, 0.))
            }
            let l = r(v.x, v.y + hb, v.w, v.h - hb);
            let total = rows.iter().map(|x| if x.head { 13. } else { 36. }).sum::<f32>() + 12.;
            let id = hid("fside", 0);
            let off = ui.scroll_begin(id, l, total);
            let mut y = l.y + 2. - off;
            for (i, x) in rows.iter().enumerate() {
                if x.head {
                    ui.c.rect(r(l.x + 12., y + 6., l.w - 24., 1.), th.sep);
                    y += 13.;
                    continue;
                }
                let b = r(l.x + 7., y, l.w - 14., 34.);
                y += 36.;
                let resp = ui.click(hid("place", i), b);
                let on = x.to == self.path;
                let drop = self.go_here(ui, &x.to, b, resp.clicked);
                if on || drop || resp.hover {
                    ui.c.rr(b, 9., if drop { th.accent.a(0.4) } else { th.text.a(if on { 0.11 } else { 0.06 }) })
                }
                ui.c.sym_w(x.icon, b.x + 20., b.cy(), 16.5, th.text.a(0.9), 2.1);
                ui.c.text(r(b.x + 40., b.y, b.w - 48., b.h), &crate::tongue::folder(&x.name), F(13.5, REG), th.text, Al::L);
            }
            ui.scroll_end(id, l, total);
        }
        // header bar
        let (_, rr) = ui.button_room(true);
        let y = q.y + 7.;
        let mut x = body.x + 7.;
        for (s, a, off) in [("chevron-left", "back", self.back.is_empty()), ("chevron-right", "fwd", self.fwd.is_empty())] {
            if self.mini(ui, a, r(x, y, 33., 33.), s, off) {
                self.act(a, ui.cx)
            }
            x += 35.
        }
        let mut rx = q.right() - rr - 6.;
        let v = ui.cx.cfg.finder_view;
        let b = r(rx - 36., y, 34., 33.);
        if self.mini(ui, "gview", b, if v == 1 { "layout-grid" } else { "list" }, false) {
            ui.cx.cfg.finder_view = if v == 1 { 0 } else { 1 }
        }
        rx -= 40.;
        let p = r(x + 6., y, (rx - x - 14.).max(60.), 33.);
        ui.c.rr(p, 9., th.text.a(0.09));
        if self.searching {
            self.find_box(ui, p, "Search current folder", false);
            if self.search.is_empty() && ui.i.pressed && !p.has(ui.i.mouse) && ui.i.mouse.0 > q.x + side {
                self.searching = false
            }
        } else {
            let ic = match self.path.as_str() { "trash:" => "trash-2", "computer:" => "hard-drive", _ => "house" };
            ui.c.sym_w(ic, p.x + 17., p.cy(), 15., th.text.a(0.8), 2.1);
            self.crumbs(ui, r(p.x + 30., p.y + 3., p.w - 64., 27.), "/", F(13.5, REG), th.text);
            let any = !self.sel.is_empty();
            if self.mini(ui, "gdots", r(p.right() - 31., p.y + 2., 29., 29.), "ellipsis", false) {
                let (sx, sy) = ui.to_screen(p.right() - 31., p.bottom() + 4.);
                let m = self.menu_for(any, ui.cx);
                ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (sx, sy, false))))
            }
        }
        // what is selected floats in the corner
        let (_, s) = self.count();
        if !s.is_empty() {
            let w = measure(&s, F(12.5, REG)) + 22.;
            let b = r(body.right() - w - 6., body.bottom() - 34., w, 28.);
            ui.c.rr(b, 8., th.glass_module.tint.a(1.));
            ui.c.stroke(b, 8., 1., th.sep);
            ui.c.text(b, &s, F(12.5, REG), th.text, Al::C);
        }
        let out = ui.buttons(q, q.y + hb / 2., ui.i.focused, true);
        (out, r(q.x, q.y, q.w, hb))
    }
}

// ---------------------------------------------------------------- Aero pieces, shared with Control Panel

/// Glass window frame. Returns the button pressed and the area inside it.
pub fn frame7(ui: &mut Ui, q: R, top: f32) -> (u8, R) {
    let th = ui.cx.th.clone();
    let bd = ui.cx.wall.clone();
    let mut g = th.glass_bar;
    g.tint = g.tint.a(if ui.i.focused { 1.25 } else { 0.85 });
    ui.c.glass(q, 0., &bd, g);
    // diagonal sheen across the caption
    let c = q;
    ui.c.push(r(c.x, c.y, c.w, top), 1.);
    ui.c.rr_grad(r(c.x, c.y, c.w, top), 0., Col::WHITE.a(0.30), Col::WHITE.a(0.05), false);
    for k in 0..3 {
        let x = c.x + c.w * [0.12, 0.42, 0.74][k];
        let w = [120., 210., 90.][k];
        ui.c.poly(&[(x + 60., c.y), (x + 60. + w, c.y), (x + w - 10., c.y + top), (x - 10., c.y + top)], Col::WHITE.a(0.07));
    }
    ui.c.pop();
    let i = r(q.x + 7., q.y + top, q.w - 14., q.h - top - 7.);
    ui.c.stroke(i.inset(-1.), 0., 1., Col::BLACK.a(0.45));
    ui.c.stroke(i.inset(-2.), 1., 1., Col::WHITE.a(0.45));
    ui.c.rect(i, th.win);
    let out = ui.buttons(q, q.y + 14., ui.i.focused, true);
    (out, i)
}
/// The round blue navigation buttons.
pub fn orb7(ui: &mut Ui, id: &str, c: (f32, f32), sym: &str, off: bool) -> bool {
    let q = R::center(c.0, c.1, 28., 28.);
    let resp = if off { Resp::default() } else { ui.click(hid(id, 90), q) };
    ui.c.circle(c.0, c.1, 13.6, Col::BLACK.a(0.35));
    ui.c.circle(c.0, c.1, 12.8, Col::WHITE.a(0.85));
    let (a, b) = if off { (rgb(0xc9d6e6), rgb(0xaabdd4)) } else { (rgb(0x5aa2ea), rgb(0x1650a8)) };
    ui.c.rr_grad(R::center(c.0, c.1, 23.4, 23.4), 12., a.mix(Col::WHITE, if resp.hover { 0.25 } else { 0. }), b.mix(Col::WHITE, if resp.hover { 0.2 } else { 0. }), false);
    ui.c.rr4(r(c.0 - 9.5, c.1 - 10.6, 19., 9.5), [9., 9., 5., 5.], Col::WHITE.a(0.36));
    ui.c.sym_w(sym, c.0, c.1, 17., Col::WHITE, 3.4);
    resp.clicked
}
/// Pale blue gradient strip.
pub fn band7(ui: &mut Ui, q: R, up: bool) {
    let d = ui.cx.th.dark;
    let k = |v: u32, n: u32| rgb(if d { n } else { v });
    let (a, b) = (k(0xfafcfe, 0x343941), k(0xdce7f5, 0x282c33));
    if up { ui.c.rr_grad(q, 0., k(0xf1f5fb, 0x2f343b), k(0xe0eaf7, 0x282c33), false) } else { ui.c.rr_grad(q, 0., a, b, false) }
    ui.c.rect(r(q.x, if up { q.y } else { q.bottom() - 1. }, q.w, 1.), k(0xb6c7dd, 0x14161a));
}
pub fn command7<'a>(ui: &mut Ui, q: R, items: &[(&str, &'a str, bool)]) -> Option<&'a str> {
    let th = ui.cx.th.clone();
    band7(ui, q, false);
    let mut x = q.x + 6.;
    let mut hit = None;
    for (t, a, drop) in items {
        let w = measure(t, F(12.5, REG)) + if *drop { 32. } else { 20. };
        let b = r(x, q.y + 4., w, q.h - 8.);
        x += w + 2.;
        let resp = ui.click(hid(a, 92), b);
        if resp.hover {
            ui.c.rr_grad(b, 3., Col::WHITE.a(0.8 * if th.dark { 0.15 } else { 1. }), rgb(0xcfe0f5).a(if th.dark { 0.2 } else { 1. }), false);
            ui.c.stroke(b, 3., 1., rgb(0x8fb0d6))
        }
        ui.c.text(r(b.x + 10., b.y, w, b.h), t, F(12.5, REG), rgb(0x1e395b).mix(th.text, if th.dark { 1. } else { 0. }), Al::L);
        if *drop {
            tri(ui, b.right() - 12., b.cy(), 3.4, th.text2)
        }
        if resp.clicked {
            hit = Some(*a)
        }
    }
    hit
}
pub fn link7(ui: &mut Ui, id: u64, x: f32, y: f32, t: &str, f: F, col: Option<Col>) -> bool {
    let th = ui.cx.th.clone();
    let w = measure(t, f);
    let q = r(x, y, w, f.0 * 1.5);
    let resp = ui.click(id, q);
    let c = col.unwrap_or(rgb(if th.dark { 0x7ab8ff } else { BLUE }));
    ui.c.text(r(x, y, w + 4., q.h), t, f, if resp.hover { c.mix(rgb(0x3399ff), 0.6) } else { c }, Al::L);
    if resp.hover {
        ui.c.rect(r(x, q.bottom() - 2., w, 1.), c)
    }
    resp.clicked
}
