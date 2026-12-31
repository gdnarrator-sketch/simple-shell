//! The pages inside General, arranged as macOS does.
use super::*;
use crate::plat::size_str;

/// Pages that open from another one and aren't in the sidebar: name, and where they belong.
pub const SUBS: &[(&str, &str)] = &[
    ("About", "General"),
    ("Lock Screen", "General"),
    ("Security", "General"),
    ("Performance", "General"),
    ("Plugins", "General"),
    ("Wayfarer", "General"),
    ("SimpleCare & Warranty", "General"),
    ("Simple Drop & Continuity", "General"),
    ("AutoFill & Passwords", "General"),
    ("Startup Disk", "General"),
    ("Software Update", "General"),
    ("Storage", "General"),
    ("Date & Time", "General"),
    ("Language & Region", "General"),
    ("Login Items", "General"),
    ("Sharing", "General"),
    ("Little Helpers", "General"),
    ("Backup", "General"),
    ("Transfer or Reset", "General"),
    ("Personal Information", "Simple Account"),
    ("Sign-In & Security", "Simple Account"),
    ("Payment & Shipping", "Simple Account"),
    ("Family", "Simple Account"),
    ("Media & Purchases", "Simple Account"),
    ("Sign in with Simple", "Simple Account"),
    ("Always On Display", "Lock Screen"),
    ("Screen Saver", "Wallpaper"),
    ("Windows & Hot Corners", "Desktop & Dock"),
    ("Screenshots & Clipboard", "General"),
];
pub fn parent(n: &str) -> Option<&'static str> {
    SUBS.iter().find(|s| s.0 == n).map(|s| s.1)
}
impl Settings {
    /// The Simple account: signing in, and what it is good for.
    pub(super) fn account(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        if self.mine(ui, f, c) { return }
        let q = r(f.x, f.y, f.w, 560.);
        let (h, _) = self.acc.draw(ui, q, false);
        f.y += h;
        let g = f.group(ui, &[40.])[0];
        win_link(ui, g, &crate::plat::os("Windows account"), "", "ms-settings:yourinfo")
    }
    /// Which typeface, and which emoji.
    pub(super) fn letters(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        use crate::fonts;
        f.head(ui, "Letters and Emoji");
        let busy = fonts::busy();
        if busy.is_some() {
            ui.m.blink = true
        }
        let apple = c.look.fam() == Fam::Mac && !crate::plat::mac();
        let need = |id: &str| (!fonts::has(id)).then(|| fonts::free(id)).flatten();
        let want = if c.font.is_empty() { fonts::suits(c.look) } else { Some(c.font.as_str()) }.and_then(need);
        let mut hs = vec![46.];
        if want.is_some() { hs.push(46.) }
        if apple { hs.push(46.) }
        hs.push(46.);
        let g = f.group(ui, &hs);
        lab(ui, g[0], "Font", "");
        let ids = ["", "inter", "noto", "ubuntu"];
        let w = 330.;
        if let Some(i) = ui.segmented(hid("fnt", 0), r(g[0].right() - w, g[0].cy() - 12., w, 24.), &["Automatic", "Inter", "Noto Sans", "Ubuntu"], ids.iter().position(|i| *i == c.font).unwrap_or(0), false) {
            c.font = ids[i].into();
            if let Some(x) = need(ids[i]) {
                ui.cx.send(Cmd::FontGet(x.id.into()))
            }
        }
        let mut k = 1;
        if let Some(x) = want {
            let b = busy.as_deref() == Some(x.id);
            if act(ui, g[k], x.name, if c.font.is_empty() { "The font that goes with this look. Free, from Google Fonts" } else { "Free, from Google Fonts" }, &if b { "Getting it…".to_string() } else { format!("Get ({:.0} MB)", x.size as f32 / 1e6) }) && !b {
                ui.cx.send(Cmd::FontGet(x.id.into()))
            }
            k += 1
        }
        if apple {
            let got = fonts::has(fonts::SF);
            let now = busy.as_deref().and_then(|b| b.strip_prefix(fonts::SF)).map(|n| match n.trim() { "" => "Getting it…".to_string(), "open" => "Opening it…".into(), m => format!("{m} MB…") });
            let b = match &now { Some(t) => t.clone(), None => "Get".into() };
            if got && now.is_none() {
                let on = sw(ui, g[k], "Write in SF Pro", "Apple's own font, from Apple. Off, SimpleOS writes in Inter", c.sf < 2);
                if on != (c.sf < 2) { c.sf = if on { 1 } else { 2 } }
            } else if act(ui, g[k], "SF Pro", if got { "Apple's own font, from Apple. The Mac looks use it" } else { "From Apple, free. Meant for designing apps for its own systems" }, &b) && now.is_none() {
                if got { c.sf = if c.sf < 2 { 2 } else { 1 } } else { c.sf = 1; ui.cx.send(Cmd::FontGet(fonts::SF.into())) }
            }
            k += 1
        }
        let b = busy.as_deref() == Some("emoji");
        let on = sw(ui, g[k], "Round, shiny emoji", if b { "Getting them…" } else if fonts::has("emoji") { "Google's Noto emoji" } else { "Google's Noto emoji, free, 25 MB" }, c.emoji_font);
        if on && !c.emoji_font && !fonts::has("emoji") {
            ui.cx.send(Cmd::FontGet("emoji".into()))
        }
        c.emoji_font = on
    }
    /// A row that leads to a page, with its own little tile.
    pub(super) fn way(&mut self, ui: &mut Ui, q: R, n: &'static str) {
        let th = form(ui);
        let (_, s, c) = PANES[pane(n)];
        let resp = ui.click(hid(n, 790), r(q.x - 8., q.y, q.w + 16., q.h));
        if resp.hover && th.fam != Fam::Mac {
            ui.c.rr(r(q.x - 8., q.y + 2., q.w + 16., q.h - 4.), 7f32.min(th.ctl_r), th.text.a(0.04))
        }
        let t = R::center(q.x + 12., q.cy(), 22., 22.);
        side_tile(ui, t, rgb(c));
        ui.c.sym_w(s, t.cx(), t.cy(), 14., Col::WHITE, 2.2);
        ui.c.text(r(q.x + 34., q.y, q.w - 60., q.h), title_of(&th, n), F(13., REG), th.text, Al::L);
        if n == "Software Update" && ui.cx.sys.update.state == UpState::Available {
            ui.c.circle(q.right() - 28., q.cy(), 8.5, rgb(0xff3b30));
            ui.c.text(R::center(q.right() - 28., q.cy(), 17., 17.), "1", F(10.5, SEMI), Col::WHITE, Al::C);
        }
        ui.c.sym_w("chevron-right", q.right() - 6., q.cy(), 12., th.text3.a(1.4), 2.8);
        if resp.clicked {
            self.show(n)
        }
    }
    pub(super) fn general(&mut self, ui: &mut Ui, f: &mut Form) {
        if ui.cx.th.liquid && !ui.cx.th.prefs_grid { return self.overall(ui, f) }
        self.hero(ui, f, "Manage your overall setup and preferences for SimpleOS, such as software updates, storage, what opens at login, and more.");
        for l in [&["About", "Software Update", "Storage"][..], &["SimpleCare & Warranty", "Simple Drop & Continuity", "Sharing"], &["AutoFill & Passwords", "Date & Time", "Language & Region", "Login Items", "Startup Disk"], &["Lock Screen", "Security", "Performance", "Plugins", "Wayfarer"], &["Little Helpers", "Screenshots & Clipboard", "Backup", "Transfer or Reset"]] {
            let g = f.group(ui, &vec![38.; l.len()]);
            for (q, n) in g.iter().zip(l) {
                self.way(ui, *q, n)
            }
        }
        let g = f.group(ui, &[46.])[0];
        if act(ui, g, &crate::plat::os("Return to the Windows desktop"), if crate::plat::mac() { "Brings back the Dock and menu bar" } else { "Restores the taskbar, wallpaper and work area" }, "Quit") {
            ui.cx.send(Cmd::QuitShell)
        }
    }
    pub(super) fn sub(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        match PANES[self.pane].0 {
            "About" => {
                let h = ui.cx.sys.host.clone();
                let g = f.group(ui, &[136.])[0];
                laptop(ui, R::center(g.cx(), g.y + 46., 104., 66.));
                ui.c.text(r(g.x, g.y + 90., g.w, 24.), &window::pc_name(ui.cx), F(18., BOLD), th.text, Al::C);
                ui.c.text(r(g.x, g.y + 113., g.w, 16.), &h.os, F(11.5, REG), th.text2, Al::C);
                let g = f.group(ui, &[34.; 6]);
                for (q, (a, b)) in g.iter().zip([("Name", &window::pc_name(ui.cx)), ("Processor", &h.cpu), ("Memory", &h.ram), ("Display", &h.screen), (if crate::plat::mac() { "macOS" } else { "Windows" }, &h.os), ("Shell", &format!("SimpleOS {}", crate::update::pretty(crate::update::VERSION)))]) {
                    lab(ui, *q, a, "");
                    val(ui, *q, b)
                }
                f.head(ui, "Storage");
                self.drives(ui, f);
                let g = f.group(ui, &[40.]);
                if act(ui, g[0], "System Monitor", "", "Open") {
                    ui.cx.send(Cmd::SysMon)
                }
            }
            "Storage" => self.storage(ui, f, c),
            "Date & Time" => {
                f.head(ui, "Clock");
                let g = f.group(ui, &[38., 38., 38., 46.]);
                c.clock_24h = sw(ui, g[0], "24-hour time", "", c.clock_24h);
                c.clock_date = sw(ui, g[1], "Show date", "", c.clock_date);
                c.clock_seconds = sw(ui, g[2], "Display the time with seconds", "", c.clock_seconds);
                lab(ui, g[3], "Weeks start on", "In every calendar of SimpleOS");
                if let Some(i) = ui.segmented(hid("wks", 0), r(g[3].right() - 260., g[3].cy() - 12., 260., 24.), &["Sunday", "Monday", "Saturday"], match c.week_start { 1 => 1, 6 => 2, _ => 0 }, false) {
                    c.week_start = [0, 1, 6][i]
                }
            }
            "Language & Region" => {
                self.hero(ui, f, "The language SimpleOS speaks. Languages, keyboards and formats of your apps are set in Windows.");
                let g = f.group(ui, &[46.])[0];
                lab(ui, g, "Language", "");
                let k = ["", "en", "fr", "ru"];
                if let Some(i) = ui.segmented(hid("tongue", 0), r(g.right() - 380., g.cy() - 12., 380., 24.), &["Like Windows", "English", "Français", "Русский"], k.iter().position(|k| *k == c.tongue).unwrap_or(0), false) {
                    c.tongue = k[i].into()
                }
                super::me::note(ui, f, "French and Russian are new. The tools of Simple Design, the helper in Simple Cut and a few longer explanations are still in English, and so is whatever people write themselves.");
            }
            "Sharing" => {
                self.hero(ui, f, "Send files to devices nearby, and decide what others on your network can reach.");
                let n = window::pc_name(ui.cx);
                let g = f.group(ui, &[38.])[0];
                lab(ui, g, "Others see this PC as", "");
                val(ui, g, &n);
            }
            "Login Items" => {
                let g = f.group(ui, &[46.])[0];
                c.launch_at_login = sw(ui, g, "Open SimpleOS at login", "Starts for your account only", c.launch_at_login);
                if !self.asked {
                    self.asked = true;
                    ui.cx.send(Cmd::Starts)
                }
                if th.liquid {
                    let g = f.group(ui, &[46.])[0];
                    if act(ui, g, "Extensions", "Plugins that add something to SimpleOS", "Show") { self.show("Plugins") }
                }
                f.head(ui, "Open at login");
                let l = ui.cx.sys.starts.clone();
                if l.is_empty() {
                    let g = f.group(ui, &[44.])[0];
                    lab(ui, g, if crate::plat::mac() { "macOS keeps this list" } else { "Nothing else opens by itself" }, "");
                }
                if !l.is_empty() {
                    let g = f.group(ui, &vec![50.; l.len()]);
                    for (q, s) in g.iter().zip(&l) {
                        let b = r(q.x, q.cy() - 14., 28., 28.);
                        match ui.cx.icons.raw(&s.exe).filter(|_| !s.exe.is_empty()) {
                            Some(p) => ui.c.image(&p, b, 1.),
                            None => ui.c.sym_w("app-window", b.cx(), b.cy(), 20., th.text2, 1.8),
                        }
                        let q2 = r(q.x + 38., q.y, q.w - 38., q.h);
                        let on = sw(ui, q2, &fit(&s.name, F(13., REG), q2.w * 0.7, false), &fit(if s.pc { "For everyone on this PC. Windows asks before changing it" } else { &s.exe }, F(11., REG), q2.w * 0.76, true), s.on);
                        if on != s.on {
                            ui.cx.send(Cmd::StartSet(s.id.clone(), on))
                        }
                    }
                }
            }
            "Little Helpers" => {
                f.head(ui, "Screen and power");
                let g = f.group(ui, &[46., 46.]);
                c.awake = sw(ui, g[0], "Keep awake", "The screen stays on and the PC doesn't fall asleep until you turn this off", c.awake);
                c.unplug = sw(ui, g[1], "Say when 80% is charged", "Unplugging there makes a battery last for more years", c.unplug);
                f.head(ui, "Breaks");
                let g = f.group(ui, &[46.])[0];
                lab(ui, g, "Remind me to look up", "A small note, never during games or videos");
                let v = [0u32, 20, 30, 45, 60];
                if let Some(i) = ui.segmented(hid("brk", 0), r(g.right() - 270., g.cy() - 12., 270., 24.), &["Off", "20 min", "30 min", "45 min", "1 hour"], v.iter().position(|n| *n == c.breaks).unwrap_or(0), false) {
                    c.breaks = v[i]
                }
                f.head(ui, "Mouse");
                let g = f.group(ui, &[46., 46.]);
                c.scroll_volume = sw(ui, g[0], "Scroll on the bar to change the volume", "Anywhere on the top bar or the taskbar", c.scroll_volume);
                lab(ui, g[1], "Keep a window in front", "Right-click it in the Dock or taskbar and choose Keep on Top");
            }
            "Backup" => {
                self.hero(ui, f, "Puts your settings, themes, icons, wallpapers, mods and plugins into one file. Messages, keys and passwords are never in it.");
                let g = f.group(ui, &[46., 46.]);
                if act(ui, g[0], "Save a backup", "Goes to your Downloads folder", "Save") {
                    ui.cx.send(Cmd::Backup)
                }
                if act(ui, g[1], "Bring a backup back", "Replaces your settings with the ones in the file", "Choose…") {
                    ui.cx.send(Cmd::Restore)
                }
            }
            "Transfer or Reset" => {
                let g = f.group(ui, &[46., 46., 46.]);
                if act(ui, g[0], "Move to another PC", "Save a backup here and bring it back there", "Backup…") {
                    self.show("Backup")
                }
                if act(ui, g[1], "Run setup again", "Choose your name, look and options from the start. Nothing is deleted", "Start…") {
                    ui.cx.send(Cmd::SetupAgain)
                }
                if act(ui, g[2], "Reset all settings", "Themes, icons and mods stay on the PC, but are turned off", "Reset…") {
                    ui.cx.send(Cmd::Show(Popup::Alert("Reset all settings?".into(), "Every setting of SimpleOS goes back to how it was on the first day. Your name, your look and the apps in your Dock stay.".into(), "Reset".into(), Box::new(Cmd::ResetAll))))
                }
                self.uninstall(ui, f)
            }
            "Screen Saver" => self.savers(ui, f, c),
            "Always On Display" => {
                self.hero(ui, f, "A dark screen with the time, instead of a black one. It moves a little every minute, so nothing burns in, and any key or movement ends it.");
                let g = f.group(ui, &[46., 46., 46., 46., 40.]);
                c.aod = sw(ui, g[0], "Always On Display", "Comes up when nobody has touched the PC for a while", c.aod);
                lab(ui, g[1], "After", "Never during full-screen apps");
                let v = [1u32, 3, 5, 10, 20];
                if let Some(i) = ui.segmented(hid("aodm", 0), r(g[1].right() - 280., g[1].cy() - 12., 280., 24.), &["1 min", "3 min", "5 min", "10 min", "20 min"], v.iter().position(|n| *n == c.aod_after).unwrap_or(2), false) {
                    c.aod_after = v[i]
                }
                c.aod_media = sw(ui, g[2], "Show what's playing and notifications", "Song titles and how many notifications there are, never their text", c.aod_media);
                c.aod_battery = sw(ui, g[3], "Also on battery", "A lit screen uses power, so it stays off by default", c.aod_battery);
                if act(ui, g[4], "Try it now", "", "Show") {
                    ui.cx.send(Cmd::Aod)
                }
            }
            _ => {}
        }
    }
    fn drives(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        let d = ui.cx.sys.drives.clone();
        let g = f.group(ui, &vec![56.; d.len().max(1)]);
        for (q, d) in g.iter().zip(&d) {
            let used = 1. - d.free as f32 / d.total.max(1) as f32;
            ui.c.text(r(q.x, q.y + 8., q.w, 17.), &format!("{} ({})", d.name, d.root.trim_end_matches('\\')), F(13., REG), th.text, Al::L);
            ui.c.text(r(q.x, q.y + 8., q.w, 17.), &format!("{} available of {}", size_str(d.free), size_str(d.total)), F(12., REG), th.text2, Al::Rt);
            let b = r(q.x, q.y + 32., q.w, 10.);
            ui.c.rr(b, 4., th.ctl);
            ui.c.rr(r(b.x, b.y, (b.w * used).max(6.), 10.), 4., if used > 0.9 { rgb(0xff3b30) } else { th.accent });
        }
    }
    /// The way out, with what changes said once and briefly.
    fn uninstall(&mut self, ui: &mut Ui, f: &mut Form) {
        let mac = crate::plat::mac();
        f.head(ui, "Remove SimpleOS");
        let s = &ui.cx.sys;
        let mut l = vec![];
        if !mac {
            l.push(("shield", "SimpleOS's own checks stop. Windows Defender keeps protecting the PC.".to_string()));
            let n = s.shield.boxed.len();
            if n > 0 {
                l.push(("triangle-alert", format!("{n} harmful file{} in quarantine {} deleted, not put back.", if n == 1 { "" } else { "s" }, if n == 1 { "is" } else { "are" })))
            }
        }
        l.push(("monitor", if mac { "The Dock and menu bar come back." } else { "The Windows desktop, the taskbar and Performance settings go back as they were." }.to_string()));
        if !mac && s.wayfarer.path.is_some() {
            l.push(("compass", "Wayfarer stays. You can remove its folder on its own.".into()))
        }
        let th = ui.cx.th.clone();
        let mut h = vec![30.; l.len()];
        h.extend([46., 46.]);
        let g = f.group(ui, &h);
        for (q, (s, t)) in g.iter().zip(&l) {
            ui.c.sym_w(s, q.x + 9., q.cy(), 15., th.text2, 2.);
            ui.c.text(r(q.x + 28., q.y, q.w - 20., q.h), t, F(11.8, REG), th.text2, Al::L);
        }
        let n = l.len();
        self.wipe = sw(ui, g[n], "Delete my settings and themes too", "Otherwise they are there if you come back", self.wipe);
        if act(ui, g[n + 1], "Uninstall SimpleOS", "", "Uninstall…") {
            ui.cx.send(Cmd::Show(Popup::Alert("Uninstall SimpleOS?".into(), if self.wipe { "Your settings, themes, icons and messages on this PC are deleted for good." } else { "Your settings stay on this PC in case you come back." }.into(), "Uninstall".into(), Box::new(Cmd::Uninstall(self.wipe)))))
        }
    }
}
/// A small laptop showing the wallpaper in use.
fn laptop(ui: &mut Ui, q: R) {
    let s = r(q.x + 8., q.y, q.w - 16., q.h - 6.);
    ui.c.rr4(s, [5., 5., 1., 1.], rgb(0x17181c));
    let v = s.inset(3.);
    match ui.cx.wall.full.clone() {
        Some((p, _)) => ui.c.cover(&p, v, 1.5),
        None => ui.c.rr_grad(v, 1.5, rgb(0x5a8df2), rgb(0xf0a08c), true),
    }
    ui.c.rr_grad(r(q.x, q.bottom() - 6., q.w, 5.), 2.5, rgb(0xd5d8de), rgb(0x9ba0aa), false);
    ui.c.rr(r(q.cx() - 9., q.bottom() - 6., 18., 2.), 1., rgb(0x7f848e))
}
