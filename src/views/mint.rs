//! Cinnamon and MATE: the panels, the menu and the pieces the rest of the shell borrows from them.
use super::panel::near;
use super::dock::{self, DItem, Kind};
use super::menubar::{self, power_items, MenuBar};
use super::panel::Panel;
use super::start::Start;
use crate::gfx::*;
use crate::sys::*;
use crate::theme::Theme;
use crate::ui::*;
use chrono::Local;

pub const CATS: [(&str, &str); 10] = [
    ("All Applications", "layout-grid"),
    ("Accessories", "paperclip"),
    ("Games", "gamepad-2"),
    ("Graphics", "palette"),
    ("Internet", "globe"),
    ("Office", "file-text"),
    ("Programming", "code"),
    ("Sound & Video", "music"),
    ("System Tools", "settings"),
    ("Simple Shell Core Apps", "shell"),
];
/// Which menu category an app belongs in, going by its name.
pub fn category(a: &App) -> usize {
    if CORE.contains(&a.key.as_str()) {
        return 9;
    }
    let n = a.name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if has(&["steam", "epic games", "game", "xbox", "minecraft", "roblox", "gog", "battle.net", "riot", "solitaire", "ubisoft", "ea app"]) {
        2
    } else if has(&["photo", "paint", "gimp", "inkscape", "krita", "blender", "illustrator", "figma", "image", "snipping", "3d", "camera", "affinity"]) {
        3
    } else if has(&["chrome", "firefox", "edge", "wayfarer", "browser", "brave", "opera", "vivaldi", "mail", "outlook", "discord", "slack", "teams", "zoom", "telegram", "whatsapp", "signal", "thunderbird", "torrent", "skype", "helium"]) {
        4
    } else if has(&["word", "excel", "powerpoint", "onenote", "office", "libre", "writer", "calc ", "impress", "acrobat", "pdf", "calendar", "notion", "obsidian", "access", "publisher"]) {
        5
    } else if has(&["visual studio", "code", "python", "git", "idle", "android studio", "intellij", "pycharm", "docker", "node", "sublime", "notepad++", "rust", "sdk", "debug"]) {
        6
    } else if has(&["spotify", "music", "video", "vlc", "media", "itunes", "obs", "audacity", "movies", "netflix", "sound", "groove", "clipchamp", "davinci"]) {
        7
    } else if has(&["control panel", "task manager", "terminal", "powershell", "command", "registry", "system", "device", "disk", "event viewer", "services", "defender", "security", "store", "driver", "nvidia", "amd", "intel", "odbc", "administrative", "cleanup", "configuration", "firewall", "performance", "setup", "uninstall", "settings"]) {
        8
    } else {
        1
    }
}
/// The menu button: our own mark, cut out of a leaf-green tile or drawn plainly.
pub fn mark(c: &mut Canvas, th: &Theme, x: f32, y: f32, k: f32, ink: Col) {
    if th.cin {
        let q = R::center(x, y, 23. * k, 23. * k);
        c.rr_grad(q, 6.5 * k, rgb(0x7fdc9f), rgb(0x2e9c56), false);
        c.sym_w("shell", x, y + 0.3 * k, 15.5 * k, Col::WHITE, 2.7);
    } else {
        c.circle(x, y, 8.6 * k, rgb(0x7a9a45));
        c.sym_w("shell", x, y, 11.5 * k, Col::WHITE, 2.8);
        let _ = ink;
    }
}
fn clock(cfg: &crate::config::Config, date: bool) -> String {
    let t = match (cfg.clock_24h, cfg.clock_seconds) { (true, false) => "%H:%M", (true, true) => "%H:%M:%S", (false, false) => "%-I:%M %p", _ => "%-I:%M:%S %p" };
    Local::now().format(&if date { format!("%a %b %-d, {t}") } else { t.to_string() }).to_string()
}
/// Launches what an app stands for.
fn cmd(a: &App) -> Cmd {
    match a.key.as_str() {
        "finder" => Cmd::Finder("".into()),
        "settings" => Cmd::Settings("".into()),
        "sysmon" => Cmd::SysMon,
        _ => Cmd::Launch(a.key.clone(), a.path.clone()),
    }
}

/// The tray and clock, laid out from the right edge. Returns where it starts.
#[allow(clippy::too_many_arguments)]
fn tray(ui: &mut Ui, q: R, mut rx: f32, ink: Col, open: Option<&str>, date: bool, up: bool, tip: &mut Option<(String, f32)>) -> f32 {
    let th = ui.cx.th.clone();
    let cfg = ui.cx.cfg.clone();
    let s = ui.c.s;
    let cell = |ui: &mut Ui, id: u64, b: R, on: bool| -> Resp {
        let resp = ui.click(id, b);
        let t = ui.anim(id ^ 0x99, (resp.hover || on) as u8 as f32, 18.);
        if t > 0. {
            ui.c.rr(b.inset(if th.cin { 3. } else { 1. }), th.item_r.min(5.), ink.a(if on { 0.18 } else { 0.11 } * t))
        }
        resp
    };
    let cf = F(if th.cin { 13. } else { 12.5 }, if th.cin { MED } else { REG });
    let t = clock(&cfg, date && cfg.clock_date);
    let w = measure(&t, cf) + 20.;
    let b = r(rx - w, q.y, w, q.h);
    let resp = cell(ui, hid("clk", 0), b, open == Some("p:nc"));
    ui.c.text(b, &t, cf, ink, Al::C);
    if resp.down {
        ui.cx.send(Cmd::Show(Popup::Notifications))
    }
    rx = b.x;
    let sys = ui.cx.sys.clone();
    let quiet = sys.muted || sys.volume < 0.01;
    let k = if th.cin { 30. } else { 25. };
    let mut list: Vec<&str> = vec![];
    if sys.battery.is_some() { list.push("battery") }
    if cfg.show_wifi { list.push("net") }
    if cfg.show_sound { list.push("vol") }
    if cfg.quiet() { list.push("bell-off") }
    for n in list {
        let w = if n == "battery" { 38. } else { k };
        let b = r(rx - w, q.y, w, q.h);
        let resp = cell(ui, hid(n, 21), b, false);
        match n {
            "battery" => { let (p, c) = sys.battery.unwrap(); menubar::battery(ui.c, b.cx() - 13., b.cy(), p, c, ink) }
            "net" => match &sys.wifi {
                Some(w) => menubar::wifi(ui.c, b.cx(), b.cy() + 5., 0.95, if w.on { w.bars } else { 0 }, ink),
                None => ui.c.sym_w("ethernet-port", b.cx(), b.cy(), 15.5, ink, 2.),
            },
            "vol" => ui.c.sym_w(if quiet { "volume-x" } else { "volume-2" }, b.cx(), b.cy(), 16., ink, 2.),
            _ => ui.c.sym_w(n, b.cx(), b.cy(), 15.5, ink, 2.),
        }
        if resp.hover {
            *tip = Some((match n { "battery" => format!("Battery: {}%", sys.battery.unwrap().0), "net" => if sys.online { "Connected".into() } else { "Not connected".into() }, "vol" => format!("Volume: {:.0}%", sys.volume * 100.), _ => "Do Not Disturb".into() }, b.cx()))
        }
        if resp.down {
            ui.cx.send(Cmd::Show(Popup::Control))
        }
        if ui.i.wheel != 0. && n == "vol" && resp.hover {
            let v = (ui.cx.sys.volume + ui.i.wheel * 0.04).clamp(0., 1.);
            ui.cx.sys.volume = v;
            ui.cx.send(Cmd::Volume(v))
        }
        rx = b.x;
    }
    rx = super::tray::icons(ui, q, rx, 16., ink, up);
    for o in sys.plug.iter().filter(|o| o.bar).take(5) {
        let w = 26. + if o.text.is_empty() { 0. } else { measure(&o.text, cf) + 6. };
        let b = r(rx - w, q.y, w, q.h);
        let resp = cell(ui, hid(&o.id, 22), b, false);
        ui.c.sym_w(&o.icon, b.x + 13., b.cy(), 15., ink, 2.);
        ui.c.text_at(b.x + 24., b.cy() + 4.4, &o.text, cf, ink);
        if resp.down {
            let at = if up || q.y > ui.cx.th.bar_h - 1. { near(ui.cx, b.cx(), q, 4.) } else { (b.cx() * s, q.bottom() * s, false) };
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), menubar::plug_menu(o), at)))
        }
        rx = b.x;
    }
    rx
}
fn open_or_run(ui: &mut Ui, it: &DItem) {
    super::modview::open(ui.cx, it)
}

impl Panel {
    /// The bottom panel of both desktops.
    pub(super) fn mint(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let cfg = ui.cx.cfg.clone();
        let (sw, sh) = ui.cx.screen;
        let full = r(0., ui.cx.panel_y(), sw, th.panel_h);
        let Some(q) = self.place(ui, full) else { return };
        let s = ui.c.s;
        let bd = ui.bd.clone();
        if q.h < 1. {
            return;
        }
        ui.c.glass(q, 0., &bd, th.glass_dock);
        if th.mate {
            ui.c.rect(r(q.x, q.y, q.w, 1.), Col::WHITE.a(if th.dark { 0.08 } else { 0.7 }));
        }
        let ink = if th.cin { rgb(0xf2f2f4) } else { th.text };
        self.spots.clear();
        let mut tip: Option<(String, f32)> = None;
        let open = self.open.clone();
        let (mut x, rx);
        if th.cin {
            // ---- menu, then the grouped window list
            let b = r(q.x + 2., q.y, q.h + 6., q.h);
            let resp = ui.click(hid("st", 0), b);
            let on = open.as_deref() == Some("start");
            let t = ui.anim(hid("st", 7), (resp.hover || on) as u8 as f32, 18.);
            ui.c.rr(b.inset(3.), 6., ink.a(0.13 * t));
            mark(ui.c, &th, b.cx(), b.cy(), (q.h / 40.).min(1.25) * if resp.held { 0.92 } else { 1. }, ink);
            if resp.down {
                ui.cx.send(Cmd::Show(Popup::Launchpad))
            }
            if resp.hover {
                tip = Some(("Menu".into(), b.cx() + 14.))
            }
            if resp.right {
                let m = vec![Item::new("System Monitor", Cmd::SysMon), Item::new("System Settings", Cmd::Settings("".into())), Item::new("Files", Cmd::Finder("".into())), Item::sep(), Item::sub("Power", power_items()), Item::sep(), Item::new(if crate::plat::mac() { "Show the Mac's Dock" } else { "Show Windows Taskbar" }, Cmd::WindowsTaskbar), Item::new("Run Diagnostics…", Cmd::Diagnose), Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question()))];
                ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, 90., q, 2.))))
            }
            x = b.right() + 4.;
            // show desktop, a sliver in the corner
            let d = r(q.right() - 9., q.y, 9., q.h);
            let resp = ui.click(hid("sd", 0), d);
            ui.c.rect(r(d.x + 1., d.y + 7., 1., d.h - 14.), ink.a(if resp.hover { 0.6 } else { 0.22 }));
            if resp.clicked {
                ui.cx.send(Cmd::MinimizeAll)
            }
            rx = tray(ui, q, d.x - 2., ink, open.as_deref(), true, true, &mut tip);
        } else {
            let b = r(q.x + 2., q.y + 1., 28., q.h - 2.);
            let resp = ui.click(hid("sd", 0), b);
            if resp.hover {
                ui.c.rr(b, 3., th.text.a(0.09));
                tip = Some(("Show Desktop".into(), b.cx() + 24.))
            }
            ui.c.rr(R::center(b.cx(), b.cy(), 15., 12.), 1.5, th.accent);
            ui.c.rect(R::center(b.cx(), b.cy() - 1., 11., 6.), Col::WHITE.a(0.85));
            if resp.clicked {
                ui.cx.send(Cmd::MinimizeAll)
            }
            x = b.right() + 3.;
            ui.c.rect(r(x, q.y + 5., 1., q.h - 10.), th.sep);
            x += 4.;
            // trash and the workspace squares
            let t = r(q.right() - 30., q.y + 1., 28., q.h - 2.);
            let resp = ui.click(hid("mtr", 0), t);
            if resp.hover {
                ui.c.rr(t, 3., th.text.a(0.09))
            }
            ui.c.sym_w("trash-2", t.cx(), t.cy(), 15.5, th.text.a(0.85), 1.9);
            if resp.clicked {
                ui.cx.send(Cmd::Finder("trash:".into()))
            }
            let ws = r(t.x - 4. * 23. - 4., q.y + 4., 4. * 23., q.h - 8.);
            let resp = ui.click(hid("mws", 0), ws);
            for i in 0..4 {
                let c = r(ws.x + i as f32 * 23., ws.y, 22., ws.h);
                ui.c.rect(c, if i == 0 { th.accent.a(0.85) } else { th.text.a(if resp.hover { 0.16 } else { 0.10 }) });
                ui.c.stroke(c, 0., 0.8, th.text.a(0.25));
                if i == 0 && !ui.cx.sys.windows.is_empty() {
                    ui.c.rect(R::center(c.cx(), c.cy(), 12., 8.), Col::WHITE.a(0.7))
                }
            }
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::MissionControl))
            }
            rx = ws.x - 4.;
        }
        // ---- windows
        let its: Vec<DItem> = dock::items(ui.cx).into_iter().filter(|i| matches!(i.kind, Kind::Pin | Kind::Run) && i.key != "apps" && (th.cin || !i.wins.is_empty())).collect();
        let act = ui.cx.sys.active;
        let labels = th.mate || cfg.cin_labels;
        let n = its.len().max(1) as f32;
        let base = if th.cin { q.h + 6. } else { 170. };
        let bw = base.min((rx - x - 8.) / n);
        let isz = if th.cin { (q.h - 14.).min(34.) } else { 16. };
        for it in &its {
            let run = !it.wins.is_empty();
            let wide = labels && run;
            let w = if th.cin && wide { 168f32.min(((rx - x - 8.) / n).max(bw)) } else { bw };
            if x + w > rx {
                break;
            }
            let b = r(x, q.y, w, q.h);
            x += w;
            let on = it.wins.contains(&act);
            self.spots.insert(it.key.clone(), (b.x + if wide { isz } else { b.w / 2. }, b.cy(), isz));
            let resp = ui.click(hid(&it.key, 23), b);
            let t = ui.anim(hid(&it.key, 24), resp.hover as u8 as f32, 18.);
            if th.cin {
                let g = b.inset(2.);
                ui.c.rr(g, 5., ink.a(if on { 0.15 } else { 0. } + 0.10 * t));
                if run {
                    let l = ui.anim(hid(&it.key, 25), if on || wide { g.w - 6. } else { 14. }, 18.);
                    ui.c.rr(r(b.cx() - l / 2., q.bottom() - 3., l, 3.), 1.5, if on { th.accent.mix(Col::WHITE, 0.15) } else { ink.a(0.42) });
                    // one dot per extra window in the group
                    for i in 1..it.wins.len().min(4) {
                        ui.c.circle(g.right() - 5. - i as f32 * 5., g.y + 5., 1.6, ink.a(0.7))
                    }
                }
            } else {
                let g = r(b.x + 1., b.y + 2., b.w - 3., b.h - 3.);
                ui.c.rr_grad(g, 3., th.ctl_hi.mix(th.text, if on { 0.16 } else { 0.05 * t }), th.ctl_hi.mix(th.text, if on { 0.10 } else { 0.06 + 0.05 * t }), false);
                ui.c.stroke(g, 3., 1., th.text.a(if on { 0.32 } else { 0.20 }));
            }
            let ic = if wide { R::center(b.x + 9. + isz / 2., b.cy(), isz, isz) } else { R::center(b.cx(), b.cy() - 0.5, isz, isz) };
            let ic = if resp.held { ic.inset(1.) } else { ic };
            let (st, dk) = (cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, &it.key, &it.name, &it.path, ic, 1., st, dk);
            if wide {
                let w = ui.cx.sys.windows.iter().find(|w| w.id == it.wins[0]);
                let min = w.map_or(false, |w| w.min);
                let t = w.map(|w| w.title.clone()).unwrap_or_default();
                let t = if min && th.mate { format!("[{t}]") } else { t };
                ui.c.text(r(ic.right() + 6., b.y, b.right() - ic.right() - 13., b.h), &t, F(12.5, REG), ink.a(if min { 0.65 } else { 1. }), Al::L);
            }
            if resp.hover {
                tip = Some((it.name.clone(), b.cx()))
            }
            if resp.clicked {
                open_or_run(ui, it)
            }
            if resp.middle {
                dock::another(ui.cx, it)
            }
            if resp.right {
                let m = dock::context(ui.cx, it);
                ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, b.cx(), q, 2.))))
            }
        }
        self.spots.insert("min".into(), (x, q.cy(), isz));
        if ui.i.right && ui.cx.cmds.is_empty() && ui.hot(r(x, q.y, (rx - x).max(0.), q.h)) {
            let m = vec![Item::new("System Monitor", Cmd::SysMon), Item::new("Show Desktop", Cmd::MinimizeAll), Item::sep(), Item::new(if th.cin { "Panel settings" } else { "Properties" }, Cmd::Settings(th.look.name().into()))];
            ui.cx.send(Cmd::Show(Popup::Menu("panel".into(), m, near(ui.cx, ui.i.mouse.0, q, 2.))))
        }
        self.tip(ui, q, tip);
        if ui.i.pressed && self.open.is_some() && ui.cx.cmds.is_empty() {
            ui.cx.send(Cmd::Dismiss)
        }
    }
}

impl MenuBar {
    /// MATE's top panel: three menus, launchers, tray and clock.
    pub(super) fn mate(&mut self, ui: &mut Ui, w: f32) {
        let th = ui.cx.th.clone();
        let q = r(0., 0., w, th.bar_h);
        let bd = ui.bd.clone();
        let s = ui.c.s;
        ui.c.glass(q, 0., &bd, th.glass_bar);
        ui.c.rect(r(0., q.h - 1., w, 1.), Col::BLACK.a(if th.dark { 0.4 } else { 0.16 }));
        self.slots.clear();
        let open = self.open.clone();
        let mut show: Option<Popup> = None;
        let mut x = 5.;
        let apps = Start::apps(ui.cx, "");
        let mut by: Vec<Vec<Item>> = (0..CATS.len()).map(|_| vec![]).collect();
        for a in &apps {
            by[category(a)].push(Item::new(&fit(&a.name, F(13., REG), 260., false), cmd(a)))
        }
        let mut cats: Vec<Item> = CATS.iter().enumerate().skip(1).filter(|(i, _)| !by[*i].is_empty()).map(|(i, c)| Item::sub(c.0, by[i].clone()).i(c.1)).collect();
        cats.push(Item::sep());
        cats.push(Item::new("All Applications…", Cmd::Show(Popup::Launchpad)).i("layout-grid"));
        let k = |n: &str| Cmd::Finder(crate::plat::known(n).unwrap_or_default());
        let places = vec![
            Item::new("Home Folder", k("Home")).i("house"), Item::new("Desktop", k("Desktop")).i("monitor"), Item::sep(),
            Item::new("Documents", k("Documents")).i("file-text"), Item::new("Downloads", k("Downloads")).i("download"), Item::new("Music", k("Music")).i("music"), Item::new("Pictures", k("Pictures")).i("image"), Item::new("Videos", k("Videos")).i("film"),
            Item::sep(), Item::new("Computer", Cmd::Finder("computer:".into())).i("hard-drive"), Item::new("Search for Files…", Cmd::Show(Popup::Spotlight)).i("search"),
        ];
        let mut system = vec![
            Item::new("Control Center", Cmd::Settings("".into())).i("settings"), Item::new("Appearance", Cmd::Settings("Themes".into())).i("palette"), Item::new("System Monitor", Cmd::SysMon).i("activity"), Item::sep(),
            Item::new("About Simple Shell", Cmd::Settings("About".into())).i("info"), Item::new(if crate::plat::mac() { "Show the Mac's Dock" } else { "Show Windows Taskbar" }, Cmd::WindowsTaskbar), Item::new("Run Diagnostics…", Cmd::Diagnose), Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question())), Item::sep(),
        ];
        system.extend(power_items());
        for (i, (t, m)) in [("Applications", cats), ("Places", places), ("System", system)].into_iter().enumerate() {
            let f = F(13., REG);
            let id = format!("m:{i}");
            let pad = if i == 0 { 27. } else { 8. };
            let b = r(x, 0., measure(t, f) + pad + 9., q.h);
            self.slots.push((id.clone(), b));
            let on = open.as_deref() == Some(&id);
            let resp = ui.click(hid(&id, 9), b);
            let slide = open.as_deref().map_or(false, |o| o != id && o.starts_with("m:")) && ui.i.inside && b.has(ui.i.mouse);
            if on || resp.hover {
                ui.c.rr(b.inset(1.), 3., if on { th.accent } else { th.text.a(0.09) })
            }
            let ink = if on { Col::WHITE } else { th.text };
            if i == 0 {
                mark(ui.c, &th, b.x + 14., b.cy(), 0.98, ink)
            }
            ui.c.text(r(b.x + pad, b.y, b.w, b.h), t, f, ink, Al::L);
            if resp.down && !on || slide {
                show = Some(Popup::Menu(id, m, (b.x * s, q.h * s, false)))
            }
            x = b.right() + 1.;
        }
        x += 5.;
        ui.c.rect(r(x, 5., 1., q.h - 10.), th.sep);
        x += 6.;
        for a in Start::pins(ui.cx).iter().take(6) {
            let b = r(x, 0., 25., q.h);
            let resp = ui.click(hid(&a.key, 31), b);
            if resp.hover {
                ui.c.rr(b.inset(1.), 3., th.text.a(0.10))
            }
            Start::icon(ui, a, R::center(b.cx(), b.cy(), 17., 17.));
            if resp.clicked {
                ui.cx.send(cmd(a))
            }
            x = b.right() + 1.;
        }
        // power in the corner, then clock and tray
        let b = r(w - 28., 0., 26., q.h);
        let resp = ui.click(hid("mpw", 0), b);
        if resp.hover || open.as_deref() == Some("m:pw") {
            ui.c.rr(b.inset(1.), 3., th.text.a(0.10))
        }
        ui.c.sym_w("power", b.cx(), b.cy(), 14.5, th.text, 2.2);
        if resp.down && open.as_deref() != Some("m:pw") {
            show = Some(Popup::Menu("m:pw".into(), power_items(), (b.x * s, q.h * s, false)))
        }
        let n = ui.cx.cmds.len();
        tray(ui, q, b.x - 2., th.text, open.as_deref(), true, false, &mut None);
        if let Some(p) = show {
            if let Popup::Menu(o, ..) = &p {
                self.open = Some(o.clone())
            }
            ui.cx.send(Cmd::Show(p));
            ui.m.active = 0;
            ui.m.animating = true
        } else if ui.i.pressed && self.open.is_some() && ui.cx.cmds.len() == n {
            ui.cx.send(Cmd::Dismiss)
        }
    }
}

impl Start {
    /// The menu: favorites down the side, categories, then programs. MATE's drops from the top and has no side strip.
    pub(super) fn mint(&mut self, ui: &mut Ui, q: R, list: &[App]) {
        let th = ui.cx.th.clone();
        ui.panel(q, th.menu_r, th.glass_menu);
        let strip = if th.cin { 62. } else { 0. };
        if th.cin {
            // favorites above, session buttons below
            let v = r(q.x, q.y, strip, q.h);
            ui.c.rr4(v, [th.menu_r, 0., 0., th.menu_r], th.text.a(0.045));
            let pins = Self::pins(ui.cx);
            let room = ((v.h - 150.) / 50.) as usize;
            for (i, a) in pins.iter().take(room).enumerate() {
                let b = R::center(v.cx(), v.y + 34. + i as f32 * 50., 46., 46.);
                let resp = ui.click(hid(&a.key, 450), b);
                if resp.hover {
                    ui.c.rr(b, 8., th.text.a(0.10));
                    self.note = a.name.clone()
                }
                let k = if resp.held { 30. } else { 34. };
                Self::icon(ui, a, R::center(b.cx(), b.cy(), k, k));
                if resp.clicked {
                    Self::go(ui, a)
                }
                if resp.right {
                    super::dock::app_right(ui, a)
                }
            }
            for (i, (s, n, col)) in [("power", "Shut Down", 0xe5534bu32), ("log-out", "Log Out", 0xe0a030), ("lock", "Lock Screen", 0x35a854)].into_iter().enumerate() {
                let b = R::center(v.cx(), v.bottom() - 26. - i as f32 * 38., 36., 36.);
                let resp = ui.click(hid(s, 451), b);
                if resp.hover {
                    ui.c.rr(b, 8., th.text.a(0.10));
                    self.note = n.into()
                }
                ui.c.sym_w(s, b.cx(), b.cy(), 18., if resp.hover { rgb(col) } else { th.text }, 2.);
                if resp.clicked {
                    if i == 0 { Self::power(ui, b.right(), b.cy()) } else {
                        ui.cx.send(Cmd::Dismiss);
                        // logging out asks first
                        let ask = power_items().pop().and_then(|i| i.cmd).map_or(Cmd::Lock, |c| *c);
                        ui.cx.send(if i == 1 { ask } else { Cmd::Lock })
                    }
                }
            }
        }
        let x0 = q.x + strip + 12.;
        let f = r(x0, q.y + 12., q.right() - x0 - 12., 34.);
        ui.c.rr(f, th.ctl_r, th.win);
        ui.c.stroke(f, th.ctl_r, 1.3, th.accent);
        ui.c.sym_w("search", f.x + 17., f.cy(), 15., th.text2, 2.);
        if ui.field(hid("stq", 0), r(f.x + 28., f.y, f.w - 34., f.h), &mut self.q, "Type to search…", F(13.5, REG), true).0 {
            self.sel = 0
        }
        let foot = 36.;
        let body = r(x0, f.bottom() + 8., f.w, q.bottom() - f.bottom() - 8. - foot);
        if self.q.is_empty() {
            let cw = 168.;
            let mut y = body.y;
            for (i, c) in CATS.iter().enumerate() {
                if i > 0 && !list.iter().any(|a| category(a) == i) {
                    continue;
                }
                let b = r(body.x, y, cw, 34.);
                y += 35.;
                let resp = ui.click(hid(c.0, 452), b);
                // resting on a category opens it, as Cinnamon does
                if resp.clicked || (th.cin && resp.hover && ui.i.inside) {
                    self.cat = i
                }
                let on = self.cat == i;
                if on || resp.hover {
                    ui.c.rr(b, th.item_r, if on { th.accent } else { th.text.a(0.08) })
                }
                let ink = if on { Col::WHITE } else { th.text };
                ui.c.sym_w(c.1, b.x + 18., b.cy(), 16.5, ink, 1.9);
                ui.c.text(r(b.x + 36., b.y, b.w - 40., b.h), c.0, F(13., REG), ink, Al::L);
            }
            ui.c.rect(r(body.x + cw + 8., body.y, 1., body.h), th.sep);
            let show: Vec<App> = list.iter().filter(|a| self.cat == 0 || category(a) == self.cat).cloned().collect();
            self.list(ui, r(body.x + cw + 14., body.y - 4., body.w - cw - 14., body.h + 4.), &show, 36., 24., false);
        } else {
            self.list(ui, body, list, 38., 26., false)
        }
        ui.c.rect(r(x0, q.bottom() - foot, f.w, 1.), th.sep);
        let user = super::settings::prefs::user(ui.cx);
        let t = if self.note.is_empty() { user } else { std::mem::take(&mut self.note) };
        ui.c.text(r(x0, q.bottom() - foot, f.w - 6., foot), &t, F(12.5, SEMI), th.text2, Al::Rt);
    }
    pub(super) fn mint_rect(cx: &Cx) -> R {
        let th = &cx.th;
        let (sw, sh) = cx.screen;
        if th.cin {
            let h = 560f32.min(cx.panel_room() - 24.);
            r(6., cx.by_panel(h, 6.), 640f32.min(sw - 12.), h)
        } else {
            let h = 520f32.min(sh - th.bar_h - th.panel_h - 24.);
            r(3., th.bar_h + 2., 540f32.min(sw - 12.), h)
        }
    }
}
/// The three dots Mint-style screens wait with.
pub fn pulse(ui: &mut Ui, x: f32, y: f32, t: f32, ink: Col) {
    for i in 0..3 {
        let u = ((t * 1.5 - i as f32 * 0.22).fract() * std::f32::consts::TAU).sin().max(0.);
        ui.c.circle(x + (i as f32 - 1.) * 20., y, 4.2 + 1.8 * u, ink.a(0.35 + 0.65 * u));
    }
}
