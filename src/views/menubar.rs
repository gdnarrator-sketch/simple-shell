use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct MenuBar {
    /// Owner id of the currently open menu or panel
    pub open: Option<String>,
    pub slots: Vec<(String, R)>,
    corner: bool,
    /// How long the pointer has been away from a bar that hides
    away: f32,
    /// It has just come back and wants to lie over everything
    pub up: bool,
    /// On another screen than the main one: whether a window lies in its place there, and whether one fills that screen
    pub over: Option<(bool, bool)>,
    /// Over an app in full screen: how much of it is still above the edge, and whether it has gone again
    pub drop: Option<f32>,
    pub gone: bool,
    /// The pointer is there, whether or not the bar has heard of it yet
    pub near: bool,
}
/// Ends a recording: a full circle with a square cut out of it.
fn halt(ui: &mut Ui, x: f32, y: f32, ink: Col) {
    let (k, e) = (6.7, 2.45);
    let mut p: Vec<(f32, f32)> = (0..=48).map(|i| { let a = i as f32 / 48. * std::f32::consts::TAU; (x + k * a.cos(), y + k * a.sin()) }).collect();
    // in to the square and round it the other way, so that it stays open
    p.extend([(x + e, y), (x + e, y - e), (x - e, y - e), (x - e, y + e), (x + e, y + e), (x + e, y)]);
    ui.c.poly(&p, ink)
}
fn alert(t: &str, b: &str, ok: &str, c: Cmd) -> Cmd {
    Cmd::Show(Popup::Alert(t.into(), b.into(), ok.into(), Box::new(c)))
}
/// Sleep, Restart, Shut Down, Lock and Log Out, with confirmation where it matters.
/// The question before leaving.
pub fn quit_question() -> Popup {
    Popup::Alert("Are you sure you want to quit?".into(), "SimpleOS includes a lot of optimizations beneficial for your hardware.".into(), "Quit".into(), Box::new(Cmd::QuitNow))
}
/// Asked by Ctrl+Q when nothing is left to quit.
pub fn leave_question() -> Popup {
    Popup::Alert("Are you sure you want to sign out?".into(), "Everything is closed. Apps in the background will be ended too.".into(), "Sign Out".into(), Box::new(Cmd::LogOut))
}
pub fn power_items() -> Vec<Item> {
    vec![
        Item::new("Sleep", Cmd::Sleep),
        Item::new("Restart…", alert("Are you sure you want to restart your computer now?", &crate::plat::os("Windows will ask open apps to close first."), "Restart", Cmd::Restart)),
        Item::new("Shut Down…", alert("Are you sure you want to shut down your computer now?", &crate::plat::os("Windows will ask open apps to close first."), "Shut Down", Cmd::Shutdown)),
        Item::sep(),
        Item::new("Lock Screen", Cmd::Lock),
        Item::new("Log Out…", alert("Are you sure you want to quit all applications and log out now?", "Unsaved work may be lost.", "Log Out", Cmd::LogOut)),
    ]
}
pub fn plug_menu(o: &crate::plugins::Out) -> Vec<Item> {
    let mut v: Vec<Item> = o.menu.iter().map(|(l, a)| match a {
        Some(a) => Item::new(l, Cmd::PluginAct(o.id.clone(), a.clone())),
        None => Item::off(l),
    }).collect();
    if !v.is_empty() {
        v.push(Item::sep())
    }
    v.push(Item::new("Plugin Settings…", Cmd::Settings("Plugins".into())));
    v
}
pub fn logo_menu(cx: &Cx) -> Vec<Item> {
    let (every, some) = (cx.th.every_icon(), cx.th.liquid);
    let ic = |i: Item, n: &str| if every { i.i(n) } else { i };
    // the few that kept their symbol
    let kept = |i: Item, n: &str| if some { i.i(&format!("!{n}")) } else { i };
    let u = if cx.cfg.user_name.is_empty() { cx.sys.host.user.clone() } else { cx.cfg.user_name.clone() };
    let mut p = power_items().into_iter();
    let mut n = || p.next().unwrap();
    let mut v = vec![
        kept(Item::new(&crate::plat::os("About This PC"), Cmd::Show(Popup::About)), "laptop"),
        Item::sep(),
        kept(Item::new(&format!("{}…", cx.th.app_name("settings")), Cmd::Settings("".into())), "settings"),
        kept(Item::new(if cx.th.liquid || cx.th.look == crate::config::Look::Sequoia { "App Store" } else { "App Store…" }, Cmd::App("store".into(), String::new())), "shopping-bag"),
        Item::sep(),
        ic(Item::sub("Recent Items", recent(cx)), "clock-3"),
        ic(Item::new("Time Ribbon", Cmd::App("ribbon".into(), String::new())), "history"),
        ic(Item::new("What Is This?", Cmd::App("what".into(), String::new())), "circle-help"),
        Item::sep(),
        ic(Item::new("Force Quit…", Cmd::SysMon).k("⌥⌘⎋"), "circle-x"),
        ic(Item::new("Run Diagnostics…", Cmd::Diagnose), "stethoscope"),
        Item::sep(),
        ic(n(), "moon"),
        ic(n(), "rotate-cw"),
        ic(n(), "power"),
        n(),
        ic(n().k("⌃⌘Q"), "lock"),
    ];
    let mut lo = ic(n().k("⇧⌘Q"), "log-out");
    lo.label = format!("Log Out {u}…");
    if crate::plat::mac() { v.retain(|i| i.label != "Time Ribbon" && i.label != "What Is This?") } else if !cx.cfg.what { v.retain(|i| i.label != "What Is This?") }
    if cx.th.aqua() {
        // Mavericks kept its updates here
        v.insert(1, Item::new("Software Update…", Cmd::Settings("Software Update".into())));
        let a = v.remove(4);
        v.insert(2, a)
    }
    v.extend([lo, Item::sep(), ic(Item::new("Quit SimpleOS", Cmd::Show(quit_question())).k("⌃⌥⇧F12"), "circle-ellipsis")]);
    v
}
/// Apps that are open, and documents opened lately.
fn recent(cx: &Cx) -> Vec<Item> {
    let mut v = vec![Item::head("Applications")];
    let mut seen: Vec<&str> = vec![];
    for w in &cx.sys.windows {
        if seen.len() < 8 && !seen.contains(&w.key.as_str()) {
            seen.push(&w.key);
            v.push(Item::new(&w.app, Cmd::Activate(w.id)))
        }
    }
    let mut d: Vec<(std::time::SystemTime, String, String)> = crate::plat::known("Recent").and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().strip_suffix(".lnk")?.to_string();
        // files only: what has an ending
        let end = n.rsplit_once('.')?.1.len();
        ((1..=5).contains(&end) && !n.contains("://")).then_some((e.metadata().ok()?.modified().ok()?, n, e.path().to_string_lossy().into_owned()))
    }).collect();
    d.sort_by(|a, b| b.0.cmp(&a.0));
    if !d.is_empty() {
        v.extend([Item::sep(), Item::head("Documents")]);
        v.extend(d.into_iter().take(10).map(|(_, n, p)| Item::new(&fit(&n, F(13., REG), 260., true), Cmd::Open(p))))
    }
    v
}
const CTRL: u8 = 0x11;
const ALT: u8 = 0x12;
const SHIFT: u8 = 0x10;
/// Menus for the frontmost app. Real Win32 menus are used when the app exposes them.
pub fn app_menus(cx: &Cx) -> Vec<(String, Vec<Item>)> {
    let s = &cx.sys;
    let app = if s.active_app.is_empty() { "Finder".to_string() } else { s.active_app.clone() };
    let id = s.active;
    let (every, some) = (cx.th.every_icon(), cx.th.liquid);
    let ic = |i: Item, n: &str| if every { i.i(n) } else { i };
    let kept = |i: Item, n: &str| if some { i.i(&format!("!{n}")) } else { i };
    let set = if cx.th.prefs_grid { "Preferences…" } else { "Settings…" };
    let own = matches!(app.as_str(), "Finder" | "System Settings" | "System Monitor" | "Documentation");
    let show = match app.as_str() { "Finder" => cx.th.app_name("finder").to_string(), "System Settings" => cx.th.app_name("settings").to_string(), _ => app.clone() };
    let fa = |s: &str| Cmd::FinderAct(s.into());
    let k = |v: &[u8]| Cmd::Keys(v.to_vec());
    let key = s.windows.iter().find(|w| w.id == id).map(|w| w.key.clone()).unwrap_or_default();
    let mut out = vec![(
        show.clone(),
        vec![
            Item::new(&format!("About {show}"), Cmd::Show(Popup::About)).dis(!own),
            Item::sep(),
            kept(Item::new(set, Cmd::Settings(if app == "Finder" { "Finder" } else { "" }.into())).k("⌘,"), "settings"),
            Item::sep(),
            Item::new(&format!("Hide {show}"), Cmd::HideApp(key.clone())).k("⌘H").dis(id == 0),
            Item::new("Hide Others", Cmd::HideOthers(key.clone())).k("⌥⌘H").dis(id == 0),
            Item::new("Show All", Cmd::ShowAll).dis(!s.windows.iter().any(|w| w.min)),
            Item::sep(),
            Item::new(&format!("Quit {show}"), Cmd::QuitApp(key.clone())).k("⌘Q").dis(id == 0),
        ],
    )];
    if app == "Finder" {
        // as Finder has it: no Quit, but its Trash and a few services
        let bin = cx.th.app_name("trash");
        out[0].1 = vec![
            Item::new(&format!("About {show}"), Cmd::Show(Popup::About)),
            Item::sep(),
            kept(Item::new(set, Cmd::Settings("Finder".into())).k("⌘,"), "settings"),
            Item::sep(),
            kept(Item::new(&format!("Empty {bin}…"), alert(&format!("Are you sure you want to permanently erase the items in the {bin}?"), "You can’t undo this action.", &format!("Empty {bin}"), Cmd::EmptyTrash)).k("⇧⌘⌫").dis(s.trash == 0), "trash-2"),
            Item::sep(),
            ic(Item::sub("Services", vec![Item::new("Open in Terminal", fa("term")), Item::new("Disk Map", Cmd::App("space".into(), String::new())), Item::new("System Monitor", Cmd::SysMon), Item::sep(), Item::new(if crate::plat::mac() { "Show the Mac's Dock" } else { "Show Windows Taskbar" }, Cmd::WindowsTaskbar)]), "settings-2"),
            Item::sep(),
            Item::new(&format!("Hide {show}"), Cmd::HideApp(key.clone())).k("⌘H").dis(id == 0),
            Item::new("Hide Others", Cmd::HideOthers(key.clone())).k("⌥⌘H").dis(id == 0),
            Item::new("Show All", Cmd::ShowAll).dis(!s.windows.iter().any(|w| w.min)),
        ]
    }
    if (crate::plat::mac() || key.starts_with("mac:")) && !own && !s.active_menu.is_empty() {
        // a Mac app brings a full set of its own
        return s.active_menu.iter().map(|m| (m.label.clone(), m.sub.clone())).collect();
    }
    if app == "Finder" {
        let c = &cx.cfg;
        out.push(("File".into(), vec![
            ic(Item::new("New Finder Window", Cmd::Finder("".into())).k("⌘N"), "app-window"),
            ic(Item::new("New Folder", fa("newfolder")).k("⇧⌘N"), "folder-plus"),
            ic(Item::new("Open", fa("open")).k("⌘O"), "external-link"),
            ic(Item::new("Open With…", fa("openwith")), "app-window"),
            ic(Item::new("Close Window", Cmd::CloseWin(id)).k("⌘W").dis(id == 0), "x"),
            Item::sep(),
            ic(Item::new("Get Info", fa("info")).k("⌘I"), "info"),
            ic(Item::new("Rename", fa("rename")), "pencil"),
            ic(Item::new("Compress", fa("compress")), "package"),
            ic(Item::new("Duplicate", fa("duplicate")).k("⌘D"), "copy"),
            ic(Item::new("Quick Look", fa("look")).k("Space"), "eye"),
            Item::sep(),
            ic(Item::new("Move to Trash", fa("trash")).k("⌘⌫"), "trash-2"),
            Item::sep(),
            ic(Item::new("Find", fa("find")).k("⌘F"), "search"),
        ]));
        out.push(("Edit".into(), vec![
            ic(Item::new("Cut", fa("cut")).k("⌘X"), "scissors"),
            ic(Item::new("Copy", fa("copy")).k("⌘C"), "copy"),
            ic(Item::new("Paste", fa("paste")).k("⌘V"), "clipboard"),
            ic(Item::new("Select All", fa("all")).k("⌘A"), "square"),
        ]));
        let seen = if cx.th.liquid { super::finder::shelf::SEEN.load(std::sync::atomic::Ordering::Relaxed) } else { c.finder_view };
        out.push(("View".into(), vec![
            Item::new("as Icons", fa("view:0")).k("⌘1").on(seen == 0),
            Item::new("as List", fa("view:1")).k("⌘2").on(seen == 1),
            Item::new("as Columns", fa("view:2")).k("⌘3").on(seen == 2),
            Item::new("as Gallery", fa("view:3")).k("⌘4").on(seen == 3),
            Item::new("New Smart Folder…", fa("smart")),
            Item::sep(),
            Item::set(if c.finder_pathbar { "Hide Path Bar" } else { "Show Path Bar" }, |c| c.finder_pathbar = !c.finder_pathbar),
            Item::set(if c.finder_hidden { "Hide Hidden Files" } else { "Show Hidden Files" }, |c| c.finder_hidden = !c.finder_hidden),
            Item::set(if c.finder_extensions { "Hide File Extensions" } else { "Show File Extensions" }, |c| c.finder_extensions = !c.finder_extensions),
        ]));
        // places have had their symbols in every version
        let go = |n: &str, i: &str, k: &str| crate::plat::known(n).map(|p| Item::new(n, Cmd::FinderAct(format!("go:{p}"))).k(k).i(&format!("!{i}")));
        let mut g = vec![ic(Item::new("Back", fa("back")).k("⌘["), "chevron-left"), ic(Item::new("Forward", fa("fwd")).k("⌘]"), "chevron-right"), ic(Item::new("Enclosing Folder", fa("up")).k("⌘↑"), "folder-up"), Item::sep()];
        g.extend([go("Documents", "file-text", "⇧⌘O"), go("Desktop", "monitor", "⇧⌘D"), go("Downloads", "download", "⌥⌘L"), go("Home", "house", "⇧⌘H")].into_iter().flatten());
        g.push(Item::new("Computer", fa("go:computer:")).k("⇧⌘C").i("!laptop"));
        g.extend([go("Pictures", "image", ""), go("Music", "music", ""), go("Applications", "layout-grid", "⇧⌘A"), go("Utilities", "wrench", "⇧⌘U")].into_iter().flatten());
        let been = super::finder::been();
        g.extend([Item::sep(), ic(Item::sub("Recent Folders", been.iter().map(|(n, p)| Item::new(n, Cmd::FinderAct(format!("go:{p}")))).collect()).dis(been.is_empty()), "clock-3"), Item::sep(), ic(Item::new("Go to Folder…", fa("goto")).k("⇧⌘G"), "folder-open")]);
        out.push(("Go".into(), g));
    } else if !own {
        if !s.active_menu.is_empty() {
            for m in &s.active_menu {
                out.push((m.label.clone(), m.sub.clone()))
            }
        } else {
            out.push(("File".into(), vec![
                ic(Item::new("New", k(&[CTRL, b'N'])).k("⌘N"), "file"),
                ic(Item::new("Open…", k(&[CTRL, b'O'])).k("⌘O"), "folder-open"),
                Item::sep(),
                ic(Item::new("Save", k(&[CTRL, b'S'])).k("⌘S"), "download"),
                ic(Item::new("Print…", k(&[CTRL, b'P'])).k("⌘P"), "printer"),
                Item::sep(),
                ic(Item::new("Close Window", Cmd::CloseWin(id)).k("⌘W"), "x"),
            ]));
            out.push(("Edit".into(), vec![
                ic(Item::new("Undo", k(&[CTRL, b'Z'])).k("⌘Z"), "undo-2"),
                ic(Item::new("Redo", k(&[CTRL, b'Y'])).k("⇧⌘Z"), "redo-2"),
                Item::sep(),
                ic(Item::new("Cut", k(&[CTRL, b'X'])).k("⌘X"), "scissors"),
                ic(Item::new("Copy", k(&[CTRL, b'C'])).k("⌘C"), "copy"),
                ic(Item::new("Paste", k(&[CTRL, b'V'])).k("⌘V"), "clipboard"),
                ic(Item::new("Select All", k(&[CTRL, b'A'])).k("⌘A"), "square"),
                Item::sep(),
                ic(Item::new("Find…", k(&[CTRL, b'F'])).k("⌘F"), "search"),
            ]));
            out.push(("View".into(), vec![
                Item::new("Reload", k(&[CTRL, b'R'])).k("⌘R"),
                Item::new("Zoom In", k(&[CTRL, 0xBB])).k("⌘+"),
                Item::new("Zoom Out", k(&[CTRL, 0xBD])).k("⌘−"),
                Item::new("Actual Size", k(&[CTRL, b'0'])).k("⌘0"),
                Item::sep(),
                Item::new("Enter Full Screen", k(&[0x7A])).k("F11"),
            ]));
            let _ = (ALT, SHIFT);
        }
    }
    // Window menu with tiling, shared by every app
    let t = |l: &str, t: Tile, i: &str| ic(Item::new(l, Cmd::Tile(id, t)), i).dis(id == 0);
    let mut w = vec![
        ic(Item::new("Minimize", Cmd::Minimize(id)).k("⌘M").dis(id == 0), "minus"),
        ic(Item::new("Zoom", Cmd::Zoom(id)).dis(id == 0), "maximize-2"),
        ic(Item::new("Fill", Cmd::Tile(id, Tile::Fill)).k("⌃F").dis(id == 0), "maximize"),
        ic(Item::new("Center", Cmd::Tile(id, Tile::Center)).k("⌃C").dis(id == 0), "square"),
        Item::sep(),
        Item::sub("Move & Resize", vec![
            Item::head("Halves"),
            t("Left", Tile::Left, "panel-left"), t("Right", Tile::Right, "columns-2"), t("Top", Tile::Top, "panel-top"), t("Bottom", Tile::Bottom, "minus"),
            Item::sep(), Item::head("Quarters"),
            t("Top Left", Tile::Tl, "layout-grid"), t("Top Right", Tile::Tr, "layout-grid"), t("Bottom Left", Tile::Bl, "layout-grid"), t("Bottom Right", Tile::Br, "layout-grid"),
        ]),
        Item::sep(),
        Item::new("Mission Control", Cmd::Show(Popup::MissionControl)).k("⊞⇥"),
    ];
    if !crate::plat::mac() {
        w.push(Item::new("Stage Manager", Cmd::Stage(!cx.cfg.stage)).on(cx.cfg.stage));
        w.push(sets(cx))
    }
    let mine: Vec<&Win> = s.windows.iter().filter(|x| x.app == app).collect();
    if !mine.is_empty() {
        w.push(Item::sep());
        for x in mine.iter().take(12) {
            w.push(Item::new(&fit(&crate::tongue::own(&x.title), F(13., REG), 260., true), Cmd::Activate(x.id)).on(x.id == id));
        }
    }
    out.push(("Window".into(), w));
    out.push(("Help".into(), vec![Item::new("Search…", Cmd::Show(Popup::Spotlight)).k("⊞Space"), Item::new(&crate::plat::os("Windows Help"), Cmd::Uri("ms-contact-support:".into()))]));
    out
}

impl MenuBar {
    /// The one on another screen than the main one.
    pub fn other() -> MenuBar { MenuBar { over: Some((false, false)), ..Default::default() } }
    pub fn draw(&mut self, ui: &mut Ui, w: f32) {
        if let Some(k) = self.drop {
            // called down over an app in full screen: it stays while it is used, and goes up again
            self.away = if self.near || self.open.is_some() { 0. } else { self.away + ui.dt.min(0.05) };
            let to = if self.away > 0.4 { 1. } else { 0. };
            let k = if ui.cx.cfg.calm() { to } else { k + (to - k) * (1. - (-ui.dt * 16.).exp()) };
            let k = if (k - to).abs() < 0.01 { to } else { k };
            self.drop = Some(k);
            self.gone = k == 1. && to == 1.;
            ui.m.animating = true;
            self.shown(ui, w);
            (ui.m.shift.1, ui.m.ghost) = (-k * ui.cx.th.bar_h, k * k);
            return
        }
        let gone = match ui.cx.cfg.bar_hide { 0 => false, 1 => self.over.map_or(ui.cx.sys.under_bar, |o| o.0), _ => true };
        // it stays while it is used
        if self.away > 0.35 && (ui.i.inside || self.open.is_some()) && gone { self.up = true }
        self.away = if ui.i.inside || self.open.is_some() { 0. } else { self.away + ui.dt };
        if gone && self.away > 0. && self.away < 0.4 { ui.m.animating = true }
        let k = ui.anim(hid("barhide", 0), if gone && self.away > 0.35 { 1. } else { 0. }, 15.);
        if k > 0.995 {
            // a line that wakes it
            self.slots.clear();
            (ui.m.shift.1, ui.m.ghost) = (0., 0.);
            return ui.c.rect(r(0., 0., w, 1.6), Col(0, 0, 0, 1))
        }
        let h = ui.cx.th.bar_h;
        self.shown(ui, w);
        // the finished picture slides away, and fades: there may be another screen above this one
        (ui.m.shift.1, ui.m.ghost) = (-k * h, k * k)
    }
    fn shown(&mut self, ui: &mut Ui, w: f32) {
        if ui.i.inside {
            ui.cx.scroll_volume(ui.i.wheel)
        }
        let th = ui.cx.th.clone();
        if th.fam == Fam::Gnome {
            return self.gnome(ui, w);
        }
        if th.mate {
            return self.mate(ui, w);
        }
        let h = th.bar_h;
        let bd = ui.bd.clone();
        let q = r(0., 0., w, h);
        let mut l = bd.luma(0., 0., w * ui.c.s, h * ui.c.s);
        let (under, covered) = self.over.unwrap_or((ui.cx.sys.under_bar, ui.cx.sys.covered));
        if covered {
            // over an app in full screen, white words need something of their own to stand on
            ui.c.rect(q, Col(26, 26, 28, 240));
            l = 0.1
        } else if under && ui.cx.cfg.bar_hide > 0 {
            // it comes over a window, not over the wallpaper
            let c = if th.dark { Col(34, 34, 38, 238) } else { Col(247, 247, 250, 238) };
            ui.c.rect(q, c);
            ui.c.rect(r(0., h - 0.6, w, 0.6), th.sep);
            l = c.luma()
        } else if !th.liquid || ui.cx.cfg.menubar_background {
            let g = if th.liquid { Glass { tint: th.glass_menu.tint, ..th.glass_bar } } else { th.glass_bar };
            ui.c.glass(q, 0., &bd, g);
            let a = g.tint.3 as f32 / 255.;
            l = l * (1. - a) + g.tint.luma() * a;
        } else {
            // nothing at all: whatever is behind it shows as it is. Only the pointer has to find it
            ui.c.rect(q, Col(0, 0, 0, 1))
        }
        let ink = if l < 0.62 { Col::WHITE } else { Col::BLACK.a(0.88) };
        self.slots.clear();
        let mut show: Option<Cmd> = None;
        let open = self.open.clone();
        let slot = |ui: &mut Ui, me: &mut Vec<(String, R)>, id: &str, x: f32, wd: f32| -> (bool, R) {
            let q = r(x, 0., wd, h);
            me.push((id.to_string(), q));
            let on = open.as_deref() == Some(id);
            if on {
                // names are highlighted a little past their words, as on the Mac
                let e = if id.starts_with("m:") && id != "m:logo" { 4.5 } else { 0. };
                let b = r(x - e, th.bar_hl_in, wd + 2. * e, h - 2. * th.bar_hl_in);
                if th.flat() {
                    ui.c.rr_grad(r(x, 0., wd, h), 0., if th.aqua() { rgb(0x6c8bf0) } else { th.accent.mix(rgb(0x4078e5), 0.5) }, if th.aqua() { rgb(0x264fe9) } else { th.accent.mix(rgb(0x4078e5), 0.5) }, false);
                    let resp = ui.click(hid(id, 9), q);
                    let _ = resp;
                    return (false, q);
                }
                ui.c.rr(b, th.bar_hl_r.min(b.h / 2.), ink.a(if th.liquid { 0.18 } else { 0.15 }));
            }
            let menuish = |s: &str| s.starts_with("m:") || s.starts_with("s:");
            let slide = open.as_deref().map_or(false, |o| o != id && menuish(o) && menuish(id)) && ui.i.inside && q.has(ui.i.mouse);
            let resp = ui.click(hid(id, 9), q);
            ((resp.down && !on) || slide, r(x, 0., wd, h))
        };
        // ---- left: logo, app name, menus
        let mut x = 9.;
        let (go, q) = slot(ui, &mut self.slots, "m:logo", x, 36.);
        // an open menu's name turns white on its blue ground
        let lit = |id: &str| if th.flat() && open.as_deref() == Some(id) { Col::WHITE } else { ink };
        ui.c.sym_w("shell", q.cx(), h / 2., 17., lit("m:logo"), 2.3);
        if go {
            show = Some(Cmd::Show(Popup::Menu("m:logo".into(), logo_menu(ui.cx), (q.x * ui.c.s, h * ui.c.s, false))))
        }
        x += 36.;
        let menus = app_menus(ui.cx);
        for (n, (name, items)) in menus.into_iter().enumerate() {
            let f = F(if th.flat() { 14. } else { 13. }, if n == 0 { BOLD } else if th.flat() { REG } else { MED });
            let wd = measure(&name, f) + 21.;
            if x + wd > w - 420. {
                break;
            }
            let id = format!("m:{n}");
            let (go, q) = slot(ui, &mut self.slots, &id, x, wd);
            ui.c.text_at(q.x + 10.5, h / 2. + 4.8, &name, f, lit(&id));
            if go {
                show = Some(Cmd::Show(Popup::Menu(id, items, (q.x * ui.c.s, h * ui.c.s, false))))
            }
            x += wd;
        }
        // ---- right: status items, laid out from the edge
        let now = crate::clock::now();
        let c = ui.cx.cfg.clone();
        let mut fmt = String::new();
        if c.clock_date {
            fmt += if th.flat() { "%a " } else { "%a %b %-d  " }
        }
        fmt += match (c.clock_24h, c.clock_seconds) {
            (true, false) => "%H:%M",
            (true, true) => "%H:%M:%S",
            (false, false) => "%-I:%M %p",
            (false, true) => "%-I:%M:%S %p",
        };
        let t = now.format(&fmt).to_string();
        let f = if th.flat() { F(14., REG) } else { F(13., MED) };
        let wd = measure(&t, f) + 18.;
        let mut x = w - wd - 8.;
        if th.flat() {
            // the list at the end, the magnifier, whose computer it is, then the clock
            x = w - 44.;
            let (go, q) = slot(ui, &mut self.slots, "p:nc", x, 34.);
            let i = lit("p:nc");
            for n in -1..=1 {
                let y = h / 2. + n as f32 * 4.4;
                ui.c.rect(r(q.cx() - 8., y - 0.8, 1.8, 1.6), i);
                ui.c.rect(r(q.cx() - 4., y - 0.8, if n == 1 { 9. } else { 12. }, 1.6), i)
            }
            if go {
                show = Some(Cmd::Show(Popup::Notifications))
            }
            if c.show_search {
                x -= 32.;
                let (go, q) = slot(ui, &mut self.slots, "p:spot", x, 32.);
                ui.c.sym_w("search", q.cx(), h / 2., 16., lit("p:spot"), if th.aqua() { 3. } else { 2.2 });
                if go {
                    show = Some(Cmd::Show(Popup::Spotlight))
                }
            }
            let u = if ui.cx.cfg.user_name.is_empty() { ui.cx.sys.host.user.clone() } else { ui.cx.cfg.user_name.clone() };
            let uf = F(14., SEMI);
            let uw = measure(&u, uf) + 18.;
            x -= uw;
            let (go, q) = slot(ui, &mut self.slots, "s:user", x, uw);
            ui.c.text_at(q.x + 9., h / 2. + 4.8, &u, uf, lit("s:user"));
            if go {
                let m = vec![Item::new("Lock Screen", Cmd::Lock), Item::new("Simple Account…", Cmd::Settings("Simple Account".into())), Item::sep(), Item::new("Users & Groups…", Cmd::Uri("ms-settings:yourinfo".into()))];
                show = Some(Cmd::Show(Popup::Menu("s:user".into(), m, (q.x * ui.c.s, h * ui.c.s, false))))
            }
            x -= wd;
            let q = r(x, 0., wd, h);
            ui.c.text_at(q.x + 9., h / 2. + 4.8, &t, f, ink);
            if ui.click(hid("oldclock", 0), q).down {
                show = Some(Cmd::Show(Popup::Notifications))
            }
        } else {
            let (go, q) = slot(ui, &mut self.slots, "p:nc", x, wd);
            ui.c.text_at(q.x + 9., h / 2. + 4.8, &t, f, ink);
            if go {
                show = Some(Cmd::Show(Popup::Notifications))
            }
        }
        // somebody is listening or looking
        let using = ui.cx.sys.using.clone();
        if !using.is_empty() {
            x -= 18.;
            let (go, q) = slot(ui, &mut self.slots, "s:using", x, 18.);
            let cam = using.iter().any(|u| u.0);
            ui.c.circle(q.cx(), h / 2., 4., if cam { rgb(0x30d158) } else { rgb(0xff9f0a) });
            if go {
                let mut m = vec![];
                for (t, k) in [("Camera", true), ("Microphone", false)] {
                    let l: Vec<_> = using.iter().filter(|u| u.0 == k).collect();
                    if l.is_empty() { continue }
                    if !m.is_empty() { m.push(Item::sep()) }
                    m.push(Item::head(t));
                    for u in l { m.push(Item::new(&u.1, Cmd::Dismiss).i(if k { "video" } else { "mic" })) }
                }
                m.push(Item::sep());
                m.push(Item::new("Camera Access…", Cmd::Uri("ms-settings:privacy-webcam".into())));
                m.push(Item::new("Microphone Access…", Cmd::Uri("ms-settings:privacy-microphone".into())));
                show = Some(Cmd::Show(Popup::Menu("s:using".into(), m, (q.x * ui.c.s, h * ui.c.s, false))))
            }
        }
        x -= 32.;
        let (go, q) = slot(ui, &mut self.slots, "p:cc", x, 32.);
        if th.liquid { ui.c.sym_w("t-controls", q.cx(), h / 2., 15.4, ink, 2.) }
        // two stacked switches
        for (dy, right) in if th.liquid { vec![] } else { vec![(-3.4, false), (3.6, true)] } {
            let b = R::center(q.cx(), h / 2. + dy, 15., 5.8);
            ui.c.stroke(b, 2.9, 1.2, ink);
            ui.c.circle(if right { b.right() - 2.9 } else { b.x + 2.9 }, b.cy(), 2.5, ink);
        }
        if go {
            show = Some(Cmd::Show(Popup::Control))
        }
        if c.show_search && !th.flat() {
            x -= 30.;
            let (go, q) = slot(ui, &mut self.slots, "p:spot", x, 30.);
            if th.liquid { ui.c.sym_w("t-spot", q.cx(), h / 2., 15.2, ink, 2.6) } else { ui.c.sym_w("search", q.cx(), h / 2., 15.5, ink, 2.6) }
            if go {
                show = Some(Cmd::Show(Popup::Spotlight))
            }
        }
        if c.quiet() {
            x -= 28.;
            let (go, q) = slot(ui, &mut self.slots, "s:focus", x, 28.);
            ui.c.sym("*moon", q.cx(), h / 2., 14., ink);
            if go {
                show = Some(Cmd::Show(Popup::Menu("s:focus".into(), focus_menu(&ui.cx.cfg), (q.x * ui.c.s, h * ui.c.s, false))))
            }
        }
        if c.show_ears && th.liquid && crate::views::airs::SHOWS && ui.cx.sys.gear.iter().any(|g| g.on && g.kind.worn()) {
            x -= 30.;
            let (go, q) = slot(ui, &mut self.slots, "s:ears", x, 30.);
            ui.c.sym_w("headphones", q.cx(), h / 2., 15.5, ink, 2.4);
            if go { show = Some(Cmd::Show(Popup::Ears(q.right()))) }
        }
        if c.show_wifi {
            if let Some(wf) = ui.cx.sys.wifi.clone() {
                x -= 31.;
                let (go, q) = slot(ui, &mut self.slots, "s:wifi", x, 31.);
                wifi(ui.c, q.cx(), h / 2. + 5.6, 1., if wf.on { wf.bars } else { 0 }, ink);
                if go && th.liquid && crate::views::airs::SHOWS {
                    show = Some(Cmd::Show(Popup::Networks(q.right())))
                } else if go {
                    let mut m = vec![Item { label: "Wi-Fi".into(), cmd: Some(Box::new(Cmd::Wifi(!wf.on))), check: wf.on, ..Default::default() }, Item::sep()];
                    for n in wf.nets.iter().take(10) {
                        m.push(Item::new(&n.ssid, Cmd::Uri("ms-availablenetworks:".into())).on(n.connected).i(if n.secure { "lock" } else { "wifi" }));
                    }
                    m.push(Item::sep());
                    m.push(Item::new("Wi-Fi Settings…", Cmd::Settings("Wi-Fi".into())));
                    show = Some(Cmd::Show(Popup::Menu("s:wifi".into(), m, (q.x * ui.c.s, h * ui.c.s, false))))
                }
            } else {
                x -= 30.;
                let (go, q) = slot(ui, &mut self.slots, "s:net", x, 30.);
                ui.c.sym_w(if ui.cx.sys.online { "ethernet-port" } else { "globe" }, q.cx(), h / 2., 15., ink.a(if ui.cx.sys.online { 1. } else { 0.45 }), 2.2);
                if go {
                    let m = vec![Item::off(if ui.cx.sys.online { "Ethernet: Connected" } else { "Not Connected" }), Item::new("Network Settings…", Cmd::Settings("Network".into()))];
                    show = Some(Cmd::Show(Popup::Menu("s:net".into(), m, (q.x * ui.c.s, h * ui.c.s, false))))
                }
            }
        }
        if let Some((p, chg)) = ui.cx.sys.battery {
            let t = format!("{p}%");
            let tw = if c.battery_percent { measure(&t, F(12., MED)) + 5. } else { 0. };
            let wd = 42. + tw;
            x -= wd;
            let (go, q) = slot(ui, &mut self.slots, "s:bat", x, wd);
            if c.battery_percent {
                ui.c.text_at(q.x + 7., h / 2. + 4.4, &t, F(12., MED), ink);
            }
            if th.liquid { cell(ui.c, q.x + 8. + tw, h / 2., p, chg, ink) } else { battery(ui.c, q.x + 8. + tw, h / 2., p, chg, ink) }
            if go {
                let from = format!("Power Source: {}", if chg { "Power Adapter" } else { "Battery" });
                let pct = Item::set("Show Percentage", |c| c.battery_percent = !c.battery_percent).on(c.battery_percent);
                let more = |l: &str| Item::new(l, Cmd::Settings("Battery".into()));
                let m = if th.flat() {
                    vec![Item::off(&if chg && p > 98 { "Battery Is Charged".to_string() } else { format!("{p}% Remaining") }), Item::off(&from), Item::sep(), pct, more("Open Energy Saver Preferences…")]
                } else {
                    vec![Item::head("Battery").k(&format!("{p}%")), Item::off(&from), Item::off(if chg && p > 98 { "Fully Charged" } else if chg { "Charging" } else { "On Battery" }), Item::sep(), pct, Item::sep(), more(if th.prefs_grid { "Battery Preferences…" } else { "Battery Settings…" })]
                };
                show = Some(Cmd::Show(Popup::Menu("s:bat".into(), m, (q.x * ui.c.s, h * ui.c.s, false))))
            }
        }
        if c.show_sound && ui.cx.sys.audio {
            x -= 30.;
            let (go, q) = slot(ui, &mut self.slots, "s:vol", x, 30.);
            let s = &ui.cx.sys;
            let n = if s.muted || s.volume < 0.01 { "volume-x" } else if s.volume < 0.45 { "volume-1" } else { "volume-2" };
            ui.c.sym_w(n, q.cx(), h / 2., 16., ink, 2.2);
            let mut m = vec![Item::new(if s.muted { "Unmute" } else { "Mute" }, Cmd::Mute(!s.muted)), Item::sep(), Item::head("Output")];
            for (id, n, on) in &s.outputs {
                m.push(Item::new(n, Cmd::Output(id.clone())).on(*on))
            }
            m.push(Item::sep());
            m.push(Item::new("Sound Settings…", Cmd::Settings("Sound".into())));
            if ui.i.wheel != 0. && ui.i.inside && q.has(ui.i.mouse) {
                let v = (ui.cx.sys.volume + ui.i.wheel * 0.04).clamp(0., 1.);
                ui.cx.sys.volume = v;
                ui.cx.send(Cmd::Volume(v))
            }
            if go {
                show = Some(Cmd::Show(Popup::Menu("s:vol".into(), m, (q.x * ui.c.s, h * ui.c.s, false))))
            }
        }
        if th.liquid { let end = 560f32.min(w * 0.45); x = super::tray::row(ui, r(0., 0., w, h), x, end, ink) } else { x = super::tray::icons(ui, r(0., 0., w, h), x, 16., ink, false) }
        for o in ui.cx.sys.plug.clone().into_iter().filter(|o| o.bar).take(6) {
            let f = F(12.5, MED);
            let wd = 27. + if o.text.is_empty() { 0. } else { measure(&o.text, f) + 7. };
            x -= wd;
            let id = format!("s:plug-{}", o.id);
            let (go, q) = slot(ui, &mut self.slots, &id, x, wd);
            ui.c.sym_w(&o.icon, q.x + 13.5, h / 2., 15., ink, 2.3);
            ui.c.text_at(q.x + 25., h / 2. + 4.5, &o.text, f, ink);
            if go {
                show = Some(Cmd::Show(Popup::Menu(id, plug_menu(&o), (q.x * ui.c.s, h * ui.c.s, false))))
            }
        }
        if ui.cx.sys.filming {
            x -= 30.;
            let q = r(x, 0., 30., h);
            let k = ui.click(hid("barstop", 0), q);
            halt(ui, q.cx(), h / 2., ink.a(if k.held { 0.6 } else { 1. }));
            if k.clicked { ui.cx.send(Cmd::Shot("stop".into())) }
        }
        if let Some(Cmd::Show(p)) = show {
            self.open = Some(match &p {
                Popup::Menu(o, ..) => o.clone(),
                Popup::Control => "p:cc".into(),
                Popup::Notifications => "p:nc".into(),
                Popup::Networks(_) => "s:wifi".into(),
                Popup::Ears(_) => "s:ears".into(),
                _ => "p:spot".into(),
            });
            ui.cx.send(Cmd::Show(p));
            ui.m.active = 0;
            ui.m.animating = true;
        } else if ui.i.pressed && self.open.is_some() {
            // pressing the open item, or bare bar, closes it
            ui.cx.send(Cmd::Dismiss)
        }
    }
}
impl MenuBar {
    /// GNOME's top bar: workspaces, clock in the middle, one status cluster.
    fn gnome(&mut self, ui: &mut Ui, w: f32) {
        let th = ui.cx.th.clone();
        let c = ui.cx.cfg.clone();
        let h = th.bar_h;
        let over = self.open.as_deref() == Some("p:lp");
        ui.c.rect(r(0., 0., w, h), if over { rgb(0x242428) } else { Col::BLACK });
        let ink = Col::WHITE;
        self.slots.clear();
        let open = self.open.clone();
        let pill = |ui: &mut Ui, id: &str, q: R| -> bool {
            let resp = ui.click(hid(id, 9), q);
            let on = open.as_deref() == Some(id);
            let t = ui.anim(hid(id, 19), if on { 1. } else if resp.hover { 0.7 } else { 0. }, 18.);
            ui.c.rr(q.inset(2.5), h / 2., ink.a(0.24 * t));
            resp.down && !on
        };
        let mut show = None;
        // workspace indicator: a long pill for the current one
        let q = r(4., 0., 74., h);
        if pill(ui, "p:lp", q) {
            show = Some(Popup::Launchpad)
        }
        ui.c.rr(R::center(q.x + 27., h / 2., 27., 8.), 4., ink);
        ui.c.circle(q.x + 50., h / 2., 3.6, ink.a(0.5));
        ui.c.circle(q.x + 62., h / 2., 3.6, ink.a(0.5));
        // clock
        let now = crate::clock::now();
        let t = now.format(&format!("{}{}", if c.clock_date { "%b %-d  " } else { "" }, match (c.clock_24h, c.clock_seconds) { (true, false) => "%H:%M", (true, true) => "%H:%M:%S", (false, false) => "%-I:%M %p", _ => "%-I:%M:%S %p" })).to_string();
        let f = F(13.5, BOLD);
        let cw = measure(&t, f) + 28.;
        // status cluster
        let sys = ui.cx.sys.clone();
        let mut sw = 22.;
        let bat = sys.battery;
        sw += 26. * (c.show_wifi as u8 + c.show_sound as u8 + 1) as f32 + if bat.is_some() { 34. } else { 0. };
        let q = r(w - sw - 4., 0., sw, h);
        if pill(ui, "p:cc", q) {
            show = Some(Popup::Control)
        }
        let mut ix = q.x + 24.;
        if c.show_wifi {
            match &sys.wifi {
                Some(wf) => wifi(ui.c, ix, h / 2. + 5., 0.95, if wf.on { wf.bars } else { 0 }, ink),
                None => ui.c.sym_w("ethernet-port", ix, h / 2., 15.5, ink, 2.2),
            }
            ix += 26.
        }
        if c.show_sound {
            ui.c.sym_w(if sys.muted || sys.volume < 0.01 { "volume-x" } else { "volume-2" }, ix, h / 2., 16., ink, 2.2);
            ix += 26.
        }
        if let Some((p, chg)) = bat {
            battery(ui.c, ix - 10., h / 2., p, chg, ink);
            ix += 34.
        }
        ui.c.sym_w("power", ix, h / 2., 15.5, ink, 2.3);
        let mut rx = q.x - 4.;
        rx = super::tray::icons(ui, r(0., 0., w, h), rx, 16., ink, false);
        for o in sys.plug.iter().filter(|o| o.bar).take(6) {
            let f = F(12.5, SEMI);
            let wd = 34. + if o.text.is_empty() { 0. } else { measure(&o.text, f) + 6. };
            rx -= wd;
            let q = r(rx, 0., wd, h);
            let id = format!("s:plug-{}", o.id);
            if pill(ui, &id, q) {
                show = Some(Popup::Menu(id, plug_menu(o), (q.x * ui.c.s, (h + 4.) * ui.c.s, false)))
            }
            ui.c.sym_w(&o.icon, q.x + 17., h / 2., 15., ink, 2.3);
            ui.c.text_at(q.x + 28., h / 2. + 4.5, &o.text, f, ink);
        }
        let cx_ = if c.gnome_center_clock { w / 2. } else { rx - cw / 2. - 4. };
        let q = R::center(cx_, h / 2., cw, h);
        if pill(ui, "p:nc", q) {
            show = Some(Popup::Notifications)
        }
        ui.c.text(q, &t, f, ink, Al::C);
        // hot corner
        if c.gnome_hot_corner && c.corners[0].is_empty() && ui.i.inside && ui.i.mouse.0 < 1.5 && ui.i.mouse.1 < 1.5 {
            if !self.corner && self.open.is_none() {
                show = Some(Popup::Launchpad)
            }
            self.corner = true
        } else if ui.i.mouse.0 > 12. || !ui.i.inside {
            self.corner = false
        }
        if let Some(p) = show {
            self.open = Some(match &p {
                Popup::Menu(o, ..) => o.clone(),
                Popup::Control => "p:cc".into(),
                Popup::Notifications => "p:nc".into(),
                _ => "p:lp".into(),
            });
            ui.cx.send(Cmd::Show(p));
            ui.m.active = 0;
            ui.m.animating = true
        } else if ui.i.pressed && self.open.is_some() {
            ui.cx.send(Cmd::Dismiss)
        }
    }
}
pub fn wifi(c: &mut Canvas, x: f32, y: f32, k: f32, bars: u8, ink: Col) {
    // a drop with two bows over it, all around one point
    let up = -std::f32::consts::FRAC_PI_2;
    let on = |n: u8| ink.a(if bars >= n { 1. } else { 0.30 });
    let l: Vec<(f32, f32)> = std::iter::once((x, y - 0.55 * k)).chain((0..=6).map(|i| { let a = up + (i as f32 / 6. - 0.5) * 1.42; (x + 2.75 * k * a.cos(), y + 2.75 * k * a.sin()) })).chain(std::iter::once((x, y - 0.55 * k))).collect();
    let col = ink.a(if bars > 0 { 1. } else { 0.35 });
    if col.3 == 255 { c.poly(&l, col); c.line(&l, 0.95 * k, col) } else { c.poly(&l, col) }
    c.arc(x, y, 6.25 * k, up - 0.70, up + 0.70, 2.15 * k, on(2));
    c.arc(x, y, 10.6 * k, up - 0.74, up + 0.74, 2.35 * k, on(3))
}
/// The battery of the glass looks: full of color as far as it is charged, with the bolt cut out of it.
pub fn cell(c: &mut Canvas, x: f32, cy: f32, p: u8, chg: bool, ink: Col) {
    let q = r(x, cy - 6., 22.6, 12.);
    c.rr(q, 3.9, ink.a(0.38));
    c.rr4(r(q.right() + 1.3, cy - 2., 1.7, 4.), [0., 1.6, 1.6, 0.], ink.a(0.45));
    let w = (q.w * p as f32 / 100.).clamp(3.5, q.w);
    let col = if p <= 20 && !chg { rgb(0xff453a) } else { ink };
    c.push(r(q.x, q.y, w, q.h), 1.);
    c.rr(q, 3.9, col);
    c.pop();
    if chg {
        let dark = if ink.luma() > 0.5 { Col::BLACK } else { Col::WHITE };
        c.sym_w("*zap", q.cx(), cy, 15., dark.a(0.55), 3.4);
        c.sym_w("*zap", q.cx(), cy, 12.5, ink, 1.)
    }
}
pub fn battery(c: &mut Canvas, x: f32, cy: f32, p: u8, chg: bool, ink: Col) {
    let q = r(x, cy - 6., 23.5, 12.);
    c.stroke(q, 3.8, 1., ink.a(0.45));
    c.rr4(r(q.right() + 1.2, cy - 2.1, 1.6, 4.2), [0., 1.4, 1.4, 0.], ink.a(0.5));
    let col = if chg { rgb(0x34c759) } else if p <= 20 { rgb(0xff3b30) } else { ink };
    let i = q.inset(2.);
    c.rr(r(i.x, i.y, (i.w * p as f32 / 100.).max(3.), i.h), 2.2, col);
    if chg {
        c.sym_w("*zap", q.cx(), cy, 10.5, if ink.luma() > 0.5 { Col::WHITE } else { Col::BLACK }, 1.);
    }
}
/// Sets of windows to open, and the way to save another.
pub fn sets(cx: &Cx) -> Item {
    let mut l: Vec<Item> = cx.cfg.sets.iter().enumerate().map(|(i, s)| Item::new(&s.name, Cmd::SetOpen(i))).collect();
    if !l.is_empty() {
        l.push(Item::sep())
    }
    l.push(Item::new("Save Open Windows as a Set", Cmd::SetSave(String::new())).dis(cx.sys.windows.iter().all(|w| w.min)));
    l.push(Item::new("Pack This Desktop…", Cmd::App("pack".into(), String::new())).dis(cx.sys.windows.iter().all(|w| w.min)));
    l.push(Item::new("Edit Sets…", Cmd::Settings("Windows & Hot Corners".into())));
    Item::sub("Window Sets", l)
}

/// The kinds of Focus to choose from, and the way out of the one that is on.
pub fn focus_menu(c: &crate::config::Config) -> Vec<Item> {
    let on = |k: &str| Cmd::App("focus-on".into(), k.into());
    let l = if c.focuses.is_empty() { crate::ways::first() } else { c.focuses.clone() };
    let mut v: Vec<Item> = if crate::plat::mac() { vec![] } else { l.iter().map(|m| { let me = c.focus && c.focus_name == m.name; Item::new(&m.name, on(if me { "" } else { &m.name })).on(me) }).collect() };
    if !v.is_empty() { v.push(Item::sep()) }
    if c.focus { v.push(Item::set("Turn Off Focus", |c| c.focus = false)) }
    v.push(if c.silent { Item::set("Turn Off Silent Mode", |c| c.silent = false) } else { Item::set("Turn On Silent Mode", |c| c.silent = true) });
    v.push(Item::new("Focus Settings…", Cmd::Settings("Focus".into())));
    v
}
