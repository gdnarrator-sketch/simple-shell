//! Settings as each of the other systems arranges it. The panes themselves are shared.
use super::super::finder::files::{frame7, link7, orb7};
use super::*;

/// label, symbol, and either a pane name or a Windows address to open
type Link = (&'static str, &'static str, &'static str);
pub struct Cat {
    name: &'static str,
    icon: &'static str,
    sub: &'static str,
    items: &'static [Link],
}
const fn cat(name: &'static str, icon: &'static str, sub: &'static str, items: &'static [Link]) -> Cat {
    Cat { name, icon, sub, items }
}
static TEN: &[Cat] = &[
    cat("System", "laptop", "Display, sound, notifications, power", &[("Display", "monitor", "Displays"), ("Sound", "volume-2", "Sound"), ("Multitasking", "copy", "Windows & Hot Corners"), ("Clipboard", "clipboard", "Screenshots & Clipboard"), ("Notifications & actions", "bell", "Notifications"), ("Focus assist", "moon", "Focus"), ("Power & sleep", "power", "Battery"), ("Performance", "gauge", "Performance"), ("Storage", "hard-drive", "Storage"), ("Startup apps", "list", "Login Items"), ("Little helpers", "sparkles", "Little Helpers"), ("Everything else", "settings", "General"), ("About", "info", "About")]),
    cat("Devices", "keyboard", "Bluetooth, printers, mouse", &[("Bluetooth & other devices", "bluetooth", "Bluetooth"), ("Printers & scanners", "printer", "ms-settings:printers"), ("Mouse", "circle", "ms-settings:mousetouchpad"), ("Typing", "keyboard", "Keyboard")]),
    cat("Network & Internet", "globe", "Wi-Fi, airplane mode, VPN", &[("Status", "globe", "Network"), ("Wi-Fi", "wifi", "Wi-Fi"), ("VPN", "shield", "ms-settings:network-vpn"), ("Proxy", "network", "ms-settings:network-proxy")]),
    cat("Personalization", "paintbrush", "Background, lock screen, colors", &[("Background", "image", "Wallpaper"), ("Widgets", "layout-dashboard", "Widgets"), ("Colors", "palette", "Appearance"), ("Lock screen", "lock", "Lock Screen"), ("Always on display", "moon-star", "Always On Display"), ("Themes", "paintbrush", "Themes"), ("Customize", "sliders-horizontal", "Customize"), ("Mods", "layers", "Mods"), ("Taskbar", "panel-top", "Desktop & Dock"), ("Notification area", "sliders-horizontal", "Control Center")]),
    cat("Apps", "list", "Uninstall, defaults, plugins", &[("Apps & features", "list", "ms-settings:appsfeatures"), ("Default apps", "app-window", "ms-settings:defaultapps"), ("File Explorer", "folder", "Finder"), ("Plugins", "puzzle", "Plugins"), ("Wayfarer", "compass", "Wayfarer")]),
    cat("Accounts", "user", "Your accounts, email, sign-in", &[("Simple account", "user", "Simple Account"), ("Your info", "id-card", "ms-settings:yourinfo"), ("Sign-in options", "lock", "ms-settings:signinoptions")]),
    cat("Time & Language", "languages", "Speech, region, date", &[("Date & time", "clock-3", "Date & Time"), ("Region", "globe", "ms-settings:regionformatting"), ("Language", "languages", "ms-settings:regionlanguage")]),
    cat("Ease of Access", "accessibility", "Narrator, magnifier, high contrast", &[("Display", "monitor", "ms-settings:easeofaccess-display"), ("Narrator", "mic", "ms-settings:easeofaccess-narrator"), ("Keyboard", "keyboard", "ms-settings:easeofaccess-keyboard")]),
    cat("Privacy", "lock", "Location, camera, microphone", &[("General", "lock", "Privacy & Security")]),
    cat("Update & Security", "refresh-cw", "Updates, recovery, backup", &[("Update", "refresh-cw", "Software Update"), ("Simple Shell Defender", "shield", "Security"), ("Windows Security", "shield", "windowsdefender:"), ("Backup", "history", "Backup"), ("Reset and uninstall", "undo-2", "Transfer or Reset"), ("Sharing", "share", "Sharing"), ("Troubleshoot", "circle-help", "ms-settings:troubleshoot")]),
];
static SEVEN: &[Cat] = &[
    cat("System and Security", "*shield", "", &[("Review your computer's status", "", "About"), ("Free up disk space", "", "Storage"), ("Back up your settings", "", "Backup"), ("Check for updates", "", "Software Update"), ("Make this computer faster", "", "Performance"), ("Change power settings", "", "Battery"), ("Simple Shell Defender", "", "Security"), ("Windows Security", "", "windowsdefender:")]),
    cat("Network and Internet", "globe", "", &[("View network status and tasks", "", "Network"), ("Connect to a wireless network", "", "Wi-Fi")]),
    cat("Hardware and Sound", "printer", "", &[("Adjust system volume", "", "Sound"), ("Add a Bluetooth device", "", "Bluetooth"), ("Adjust screen brightness", "", "Displays"), ("Keyboard", "", "Keyboard")]),
    cat("Programs", "disc", "", &[("Uninstall a program", "", "ms-settings:appsfeatures"), ("Wayfarer browser", "", "Wayfarer"), ("Plugins", "", "Plugins"), ("Programs that open at startup", "", "Login Items"), ("Little helpers", "", "Little Helpers"), ("Remove Simple Shell", "", "Transfer or Reset"), ("Everything else", "", "General"), ("Default programs", "", "ms-settings:defaultapps")]),
    cat("User Accounts", "user", "", &[("Simple account", "", "Simple Account"), ("Change your account picture", "", "ms-settings:yourinfo"), ("Change the lock screen", "", "Lock Screen"), ("Always on display", "", "Always On Display"), ("Sharing", "", "Sharing"), ("Privacy", "", "Privacy & Security")]),
    cat("Appearance and Personalization", "monitor", "", &[("Change the theme", "", "Themes"), ("Customize", "", "Customize"), ("Mods", "", "Mods"), ("Change desktop background", "", "Wallpaper"), ("Desktop widgets", "", "Widgets"), ("Windows and screen corners", "", "Windows & Hot Corners"), ("Screenshots and clipboard", "", "Screenshots & Clipboard"), ("Change light or dark mode", "", "Appearance"), ("Taskbar and window color", "", "Desktop & Dock"), ("Notification area icons", "", "Control Center"), ("Folder options", "", "Finder")]),
    cat("Clock, Language, and Region", "clock-3", "", &[("Set the time and date", "", "Date & Time"), ("Change keyboards or other input methods", "", "ms-settings:regionlanguage")]),
    cat("Ease of Access", "accessibility", "", &[("Notifications", "", "Notifications"), ("Focus", "", "Focus"), ("Optimize visual display", "", "ms-settings:easeofaccess-display")]),
];
static KDE: &[Cat] = &[
    cat("Input & Output", "", "", &[("Keyboard", "keyboard", "Keyboard"), ("Sound", "volume-2", "Sound"), ("Display & Monitor", "monitor", "Displays")]),
    cat("Connected Devices", "", "", &[("Bluetooth", "bluetooth", "Bluetooth")]),
    cat("Networking", "", "", &[("Wi-Fi & Internet", "wifi", "Wi-Fi"), ("Connections", "globe", "Network")]),
    cat("Appearance & Style", "", "", &[("Colors & Themes", "palette", "Themes"), ("Customize", "sliders-horizontal", "Customize"), ("Mods", "layers", "Mods"), ("Light and Dark", "contrast", "Appearance"), ("Wallpaper", "image", "Wallpaper"), ("Widgets", "layout-dashboard", "Widgets")]),
    cat("Apps & Windows", "", "", &[("Notifications", "bell", "Notifications"), ("Do Not Disturb", "bell-off", "Focus"), ("File Manager", "folder", "Finder"), ("Panel", "dock", "Desktop & Dock"), ("Window Management", "app-window", "Windows & Hot Corners"), ("Screenshots & Clipboard", "clipboard", "Screenshots & Clipboard"), ("Wayfarer", "compass", "Wayfarer"), ("Plugins", "puzzle", "Plugins")]),
    cat("Workspace", "", "", &[("System Tray", "sliders-horizontal", "Control Center"), ("Screen Locking", "lock", "Lock Screen")]),
    cat("Security & Privacy", "", "", &[("Simple Account", "user", "Simple Account"), ("Privacy", "lock", "Privacy & Security"), ("Simple Shell Defender", "shield", "Security")]),
    cat("System", "", "", &[("Power Management", "battery-charging", "Battery"), ("Performance", "gauge", "Performance"), ("Software Update", "refresh-cw", "Software Update"), ("Storage", "hard-drive", "Storage"), ("Autostart", "list", "Login Items"), ("Date & Time", "clock-3", "Date & Time"), ("Always On Display", "moon-star", "Always On Display"), ("Little Helpers", "sparkles", "Little Helpers"), ("Sharing", "share", "Sharing"), ("Backup", "history", "Backup"), ("Reset", "undo-2", "Transfer or Reset"), ("Everything Else", "settings", "General"), ("About this System", "info", "About")]),
];
static MINT: &[Cat] = &[
    cat("", "", "", &[("Simple Account", "user", "Simple Account")]),
    cat("Appearance", "", "", &[("Themes", "palette", "Themes"), ("Backgrounds", "image", "Wallpaper"), ("Widgets", "layout-dashboard", "Widgets"), ("Light and Dark", "contrast", "Appearance"), ("Customize", "sliders-horizontal", "Customize"), ("Mods", "layers", "Mods")]),
    cat("Preferences", "", "", &[("Panel", "panel-top", "Desktop & Dock"), ("Windows & Hot Corners", "app-window", "Windows & Hot Corners"), ("Screenshots & Clipboard", "camera", "Screenshots & Clipboard"), ("Applets", "puzzle", "Plugins"), ("Notifications", "bell", "Notifications"), ("Do Not Disturb", "bell-off", "Focus"), ("File Management", "folder", "Finder"), ("Screensaver", "lock", "Lock Screen"), ("System Tray", "sliders-horizontal", "Control Center")]),
    cat("Hardware", "", "", &[("Bluetooth", "bluetooth", "Bluetooth"), ("Display", "monitor", "Displays"), ("Keyboard", "keyboard", "Keyboard"), ("Network", "globe", "Network"), ("Power Management", "battery-charging", "Battery"), ("Sound", "volume-2", "Sound"), ("Wi-Fi", "wifi", "Wi-Fi")]),
    cat("Administration", "", "", &[("Performance", "gauge", "Performance"), ("Wayfarer", "compass", "Wayfarer"), ("Security & Privacy", "lock", "Privacy & Security"), ("Simple Shell Defender", "shield", "Security"), ("Update Manager", "refresh-cw", "Software Update"), ("Disks", "hard-drive", "Storage"), ("Autostart", "list", "Login Items"), ("Date & Time", "clock-3", "Date & Time"), ("Always On Display", "moon-star", "Always On Display"), ("Little Helpers", "sparkles", "Little Helpers"), ("Sharing", "share", "Sharing"), ("Backup", "history", "Backup"), ("Reset", "undo-2", "Transfer or Reset"), ("Everything Else", "settings", "General"), ("System Info", "info", "About")]),
];
static GNOME: &[Cat] = &[
    cat("", "", "", &[("Wi-Fi", "wifi", "Wi-Fi"), ("Network", "globe", "Network"), ("Bluetooth", "bluetooth", "Bluetooth")]),
    cat("", "", "", &[("Displays", "monitor", "Displays"), ("Sound", "volume-2", "Sound"), ("Power", "power", "Battery"), ("Performance", "gauge", "Performance"), ("Dash", "dock", "Desktop & Dock"), ("Multitasking", "copy", "Windows & Hot Corners"), ("Screenshots & Clipboard", "camera", "Screenshots & Clipboard"), ("Appearance", "paintbrush", "Appearance"), ("Background", "image", "Wallpaper"), ("Widgets", "layout-dashboard", "Widgets"), ("Themes", "palette", "Themes"), ("Customize", "sliders-horizontal", "Customize"), ("Mods", "layers", "Mods")]),
    cat("", "", "", &[("Apps", "layout-grid", "Plugins"), ("Notifications", "bell", "Notifications"), ("Do Not Disturb", "bell-off", "Focus"), ("Top Bar", "panel-top", "Control Center"), ("Files", "folder", "Finder"), ("Wayfarer", "compass", "Wayfarer")]),
    cat("", "", "", &[("Keyboard", "keyboard", "Keyboard"), ("Lock Screen", "lock", "Lock Screen")]),
    cat("", "", "", &[("Simple Account", "user", "Simple Account"), ("Privacy & Security", "hand", "Privacy & Security"), ("Defender", "shield", "Security"), ("Updates", "refresh-cw", "Software Update"), ("Storage", "hard-drive", "Storage"), ("Autostart", "list", "Login Items"), ("Date & Time", "clock-3", "Date & Time"), ("Always On Display", "moon-star", "Always On Display"), ("Little Helpers", "sparkles", "Little Helpers"), ("Sharing", "share", "Sharing"), ("Backup", "history", "Backup"), ("Reset", "undo-2", "Transfer or Reset"), ("Everything Else", "settings", "General"), ("About", "info", "About")]),
];
fn cats(f: Fam) -> &'static [Cat] {
    match f {
        Fam::Win10 => TEN,
        Fam::Win7 => SEVEN,
        Fam::Plasma => KDE,
        _ => GNOME,
    }
}
/// Which category and entry lead to a pane.
fn find(f: Fam, p: &str) -> (usize, usize) {
    for (i, c) in cats(f).iter().enumerate() {
        if let Some(j) = c.items.iter().position(|l| l.2 == p) {
            return (i, j);
        }
    }
    (0, 0)
}
/// What this system calls a pane.
pub fn label(f: Fam, p: &'static str) -> &'static str {
    let (i, j) = find(f, p);
    let l = cats(f)[i].items[j];
    if l.2 == p { l.0 } else { p }
}

impl Settings {
    pub(super) fn draw_other(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let (mut out, grab) = match th.fam {
            Fam::Win10 if th.eleven => self.eleven(ui, q),
            Fam::Win10 => self.ten(ui, q),
            Fam::Win7 => self.panel7(ui, q),
            Fam::Plasma if th.cin || th.mate => self.mint(ui, q),
            Fam::Plasma => self.kde(ui, q),
            _ => self.gnome(ui, q),
        };
        window::end(ui, q);
        if out == 0 && ui.i.pressed && ui.m.active == 0 && grab.has(ui.i.mouse) {
            if ui.i.dbl { out = 3 } else { ui.cx.send(Cmd::DragWindow) }
        }
        if ui.key(Key::Cmd('w')) {
            out = 1
        }
        out
    }
    fn open(&mut self, ui: &mut Ui, t: &str) {
        self.search.clear();
        if t.contains(':') {
            ui.cx.send(Cmd::Uri(t.into()))
        } else {
            self.back.push(if self.home { usize::MAX } else { self.pane });
            self.fwd.clear();
            self.home = false;
            self.pane = pane(t)
        }
    }
    pub(super) fn step(&mut self, back: bool) {
        let (a, b) = if back { (&mut self.back, &mut self.fwd) } else { (&mut self.fwd, &mut self.back) };
        if let Some(p) = a.pop() {
            b.push(if self.home { usize::MAX } else { self.pane });
            self.home = p == usize::MAX;
            if !self.home {
                self.pane = p
            }
        }
    }
    /// The shared pane body in a scrolling area, `w` wide at most.
    pub(super) fn body(&mut self, ui: &mut Ui, v: R, pad: f32, w: f32, mid: bool) {
        let id = hid("setc", self.pane);
        let known = ui.m.anim.get(&hid("seth", self.pane)).copied().unwrap_or(v.h);
        let off = ui.scroll_begin(id, v, known);
        let fw = (v.w - 2. * pad).min(w);
        let mut f = Form { x: if mid { v.cx() - fw / 2. } else { v.x + pad }, w: fw, y: v.y + 6. - off, top: v.y + 6. - off };
        self.pane_body(ui, &mut f);
        let total = f.y + off - v.y + 16.;
        ui.m.anim.insert(hid("seth", self.pane), total);
        ui.scroll_end(id, v, known);
    }
    fn hits(&self, f: Fam) -> Vec<Link> {
        let s = self.search.to_lowercase();
        cats(f).iter().flat_map(|c| c.items.iter().filter(|l| l.0.to_lowercase().contains(&s) || c.name.to_lowercase().contains(&s))).copied().collect()
    }

    // ------------------------------------------------------------ Windows 10

    fn ten(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let bg = if th.dark { Col::BLACK } else { Col::WHITE };
        let side = if self.home { 0. } else { (q.w * 0.33).min(320.) };
        ui.c.rect(q, bg);
        if side > 0. {
            ui.c.rect(r(q.x, q.y, side, q.h), rgb(if th.dark { 0x1f1f1f } else { 0xe6e6e6 }))
        }
        let mut tx = q.x + 12.;
        if !self.back.is_empty() || !self.home {
            let b = r(q.x, q.y, 46., 32.);
            let resp = ui.click(hid("sb", 0), b);
            if resp.hover {
                ui.c.rect(b, th.text.a(0.12))
            }
            ui.c.sym_w("arrow-left", b.cx(), b.cy(), 16., th.text, 1.8);
            if resp.clicked {
                if self.back.is_empty() { self.home = true } else { self.step(true) }
            }
            tx = q.x + 54.;
        }
        ui.c.text(r(tx, q.y, 200., 32.), "Settings", F(12.5, REG), th.text, Al::L);
        let out = ui.buttons(q, q.y + 16., ui.i.focused, true);
        let grab = r(q.x, q.y, q.w, 32.);
        let field = |ui: &mut Ui, me: &mut Self, b: R| {
            ui.c.rect(b, if th.dark { rgb(0x2b2b2b) } else { Col::WHITE });
            ui.c.stroke(b, 0., 2., if ui.m.focus == hid("setq", 0) { th.accent } else { th.text.a(0.45) });
            ui.c.sym_w("search", b.right() - 17., b.cy(), 15., th.text2, 2.);
            ui.field(hid("setq", 0), r(b.x + 4., b.y, b.w - 34., b.h), &mut me.search, "Find a setting", F(14., REG), true);
        };
        if self.home {
            // who is signed in, then the category grid
            let nm = user(ui.cx);
            let v = r(q.x, q.y + 32., q.w, q.h - 32.);
            ui.c.circle(v.x + 70., v.y + 44., 28., th.accent);
            ui.c.text(R::center(v.x + 70., v.y + 44., 56., 56.), &nm.chars().take(1).collect::<String>().to_uppercase(), F(24., LIGHT), Col::WHITE, Al::C);
            ui.c.text(r(v.x + 110., v.y + 22., 300., 22.), &nm, F(16., REG), th.text, Al::L);
            ui.c.text(r(v.x + 110., v.y + 44., 300., 18.), "Local Account", F(12.5, REG), th.text2, Al::L);
            field(ui, self, R::center(v.cx(), v.y + 112., 320., 34.));
            if !self.search.is_empty() {
                self.results(ui, r(v.cx() - 160., v.y + 134., 320., v.h - 150.));
                return (out, grab);
            }
            let cols = ((v.w - 60.) / 240.).floor().clamp(2., 4.);
            let cw = (v.w - 60.) / cols;
            let (gy, ch) = (v.y + 150., 94.);
            let g = r(v.x, gy, v.w, v.bottom() - gy);
            let total = (TEN.len() as f32 / cols).ceil() * ch + 12.;
            let id = hid("thome", 0);
            let off = ui.scroll_begin(id, g, total);
            for (i, c) in TEN.iter().enumerate() {
                let b = r(v.x + 30. + (i % cols as usize) as f32 * cw, gy + 4. - off + (i / cols as usize) as f32 * ch, cw - 4., ch - 4.);
                let resp = ui.click(hid(c.name, 71), b);
                if resp.hover {
                    ui.c.rect(b, th.text.a(0.05));
                    ui.c.stroke(b, 0., 2., th.text.a(0.25))
                }
                ui.c.sym_w(c.icon, b.x + 34., b.y + 36., 30., th.accent, 1.5);
                ui.c.text(r(b.x + 64., b.y + 18., b.w - 68., 20.), c.name, F(14.5, REG), th.text, Al::L);
                ui.c.para(r(b.x + 64., b.y + 39., b.w - 70., 16.), c.sub, F(12., REG), th.text2, 16., 2, Al::L);
                if resp.clicked {
                    match c.items.iter().find(|l| !l.2.contains(':')) {
                        Some(l) => self.open(ui, l.2),
                        None => self.open(ui, c.items[0].2),
                    }
                }
            }
            ui.scroll_end(id, g, total);
            return (out, grab);
        }
        let (ci, cur) = find(Fam::Win10, PANES[self.pane].0);
        let c = &TEN[ci];
        let mut y = q.y + 44.;
        let b = r(q.x, y, side, 40.);
        let resp = ui.click(hid("thm", 0), b);
        if resp.hover {
            ui.c.rect(b, th.text.a(0.08))
        }
        ui.c.sym_w("house", b.x + 25., b.cy(), 17., th.text, 1.8);
        ui.c.text(r(b.x + 48., b.y, 200., b.h), "Home", F(14.5, REG), th.text, Al::L);
        if resp.clicked {
            self.back.push(self.pane);
            self.home = true
        }
        y += 48.;
        field(ui, self, r(q.x + 16., y, side - 32., 34.));
        y += 50.;
        if !self.search.is_empty() {
            self.results(ui, r(q.x, y, side, q.bottom() - y));
        } else {
            ui.c.text(r(q.x + 16., y, side - 20., 26.), c.name, F(15., SEMI), th.text, Al::L);
            y += 36.;
            for (i, l) in c.items.iter().enumerate() {
                let b = r(q.x, y, side, 40.);
                y += 40.;
                let resp = ui.click(hid(l.0, 72), b);
                if resp.hover {
                    ui.c.rect(b, th.text.a(0.08))
                }
                if i == cur {
                    ui.c.rect(r(b.x, b.y + 8., 4., b.h - 16.), th.accent)
                }
                ui.c.sym_w(l.1, b.x + 25., b.cy(), 17., th.text, 1.8);
                ui.c.text(r(b.x + 48., b.y, b.w - 54., b.h), l.0, F(14.5, REG), th.text, Al::L);
                if resp.clicked && i != cur {
                    self.open(ui, l.2)
                }
            }
        }
        let v = r(q.x + side, q.y + 32., q.w - side, q.h - 32.);
        ui.c.text(r(v.x + 28., v.y + 14., v.w - 50., 38.), c.items[cur].0, F(26., LIGHT), th.text, Al::L);
        self.body(ui, r(v.x, v.y + 64., v.w, v.h - 64.), 28., 520., false);
        (out, grab)
    }
    fn results(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let l = self.hits(th.fam);
        if l.is_empty() {
            ui.c.text(r(q.x + 16., q.y + 8., q.w, 24.), "No results", F(13.5, REG), th.text2, Al::L);
        }
        for (i, l) in l.into_iter().take((q.h / 38.) as usize).enumerate() {
            let b = r(q.x, q.y + 4. + i as f32 * 38., q.w, 38.);
            let resp = ui.click(hid(l.0, 73), b);
            if resp.hover {
                ui.c.rr(b, th.item_r, th.hover)
            }
            ui.c.sym_w(if l.1.is_empty() { "settings" } else { l.1 }, b.x + 25., b.cy(), 16., th.accent, 1.9);
            ui.c.text(r(b.x + 48., b.y, b.w - 52., b.h), l.0, F(13.5, REG), th.text, Al::L);
            if resp.clicked {
                self.open(ui, l.2)
            }
        }
    }

    // ------------------------------------------------------------ Windows 11

    fn eleven(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        ui.c.rr(q, th.win_r, th.win_alt);
        let side = (q.w * 0.30).min(290.);
        let mut tx = q.x + 16.;
        if !self.back.is_empty() {
            let b = r(q.x + 6., q.y + 5., 38., 32.);
            let resp = ui.click(hid("sb", 0), b);
            if resp.hover {
                ui.c.rr(b, 4., th.hover)
            }
            ui.c.sym_w("arrow-left", b.cx(), b.cy(), 15., th.text, 1.8);
            if resp.clicked {
                self.step(true)
            }
            tx = q.x + 52.
        }
        ui.c.text(r(tx, q.y, 200., 42.), "Settings", F(12.5, REG), th.text, Al::L);
        let out = ui.buttons(q, q.y + 16., ui.i.focused, true);
        let nm = user(ui.cx);
        let a = (q.x + 48., q.y + 80.);
        ui.c.rr_grad(R::center(a.0, a.1, 56., 56.), 28., th.accent.mix(Col::WHITE, 0.2), th.accent.mix(Col::BLACK, 0.15), false);
        ui.c.text(R::center(a.0, a.1, 56., 56.), &nm.chars().take(1).collect::<String>().to_uppercase(), F(23., SEMI), Col::WHITE, Al::C);
        ui.c.text(r(a.0 + 40., a.1 - 20., side - 100., 20.), &nm, F(14.5, SEMI), th.text, Al::L);
        ui.c.text(r(a.0 + 40., a.1, side - 100., 18.), "Local account", F(12., REG), th.text2, Al::L);
        let f = r(q.x + 16., q.y + 122., side - 24., 33.);
        let foc = ui.m.focus == hid("setq", 0);
        ui.c.rr(f, 4., th.group);
        ui.c.stroke(f, 4., 1., th.text.a(0.12));
        ui.c.rect(r(f.x + 2., f.bottom() - if foc { 2. } else { 1. }, f.w - 4., if foc { 2. } else { 1. }), if foc { th.accent } else { th.text.a(0.45) });
        ui.c.sym_w("search", f.right() - 16., f.cy(), 13.5, th.text2, 2.);
        ui.field(hid("setq", 0), r(f.x + 3., f.y, f.w - 32., f.h), &mut self.search, "Find a setting", F(13., REG), true);
        let mut y = f.bottom() + 10.;
        let (ci, cur) = find(Fam::Win10, PANES[self.pane].0);
        if !self.search.is_empty() {
            self.results(ui, r(q.x + 8., y, side - 8., q.bottom() - y));
        } else {
            let tints = [0x0f7bd4, 0x3a7a4a, 0x0f8ad4, 0xc05a2a, 0x5a6ad0, 0x3aa06a, 0x7a5ad0, 0x3a8ad0, 0x5a7a9a, 0x0f7bd4];
            for (i, c) in TEN.iter().enumerate() {
                let b = r(q.x + 8., y, side - 12., 36.);
                y += 38.;
                let resp = ui.click(hid(c.name, 74), b);
                let on = i == ci;
                if on || resp.hover {
                    ui.c.rr(b, 4., th.text.a(if on { 0.07 } else { 0.04 }))
                }
                if on {
                    ui.c.rr(r(b.x, b.cy() - 8., 3., 16.), 1.5, th.accent)
                }
                ui.c.sym_w(c.icon, b.x + 24., b.cy(), 17., rgb(tints[i]).mix(Col::WHITE, if th.dark { 0.35 } else { 0. }), 2.1);
                ui.c.text(r(b.x + 44., b.y, b.w - 48., b.h), c.name, F(13.5, REG), th.text, Al::L);
                if resp.clicked {
                    if let Some(l) = c.items.iter().find(|l| !l.2.contains(':')) {
                        self.open(ui, l.2)
                    } else {
                        self.open(ui, c.items[0].2);
                    }
                    if !c.items[0].2.contains(':') || c.items.iter().any(|l| !l.2.contains(':')) {
                        self.home = true
                    }
                }
            }
        }
        let c = &TEN[ci];
        let v = r(q.x + side, q.y + 42., q.w - side, q.h - 42.);
        let tf = F(26., SEMI);
        if self.home {
            // the category: one card per page
            ui.c.text(r(v.x + 20., v.y + 6., v.w, 40.), c.name, tf, th.text, Al::L);
            let mut y = v.y + 62.;
            for l in c.items {
                let b = r(v.x + 20., y, v.w - 44., 62.);
                y += 66.;
                if b.bottom() > q.bottom() - 6. {
                    break;
                }
                let resp = ui.click(hid(l.0, 75), b);
                ui.c.rr(b, 6., th.group.mix(th.text, if resp.hover { 0.03 } else { 0. }));
                ui.c.stroke(b, 6., 1., th.text.a(0.07));
                ui.c.sym_w(l.1, b.x + 28., b.cy(), 20., th.text, 1.7);
                ui.c.text(r(b.x + 56., b.y, b.w - 100., b.h), l.0, F(14., REG), th.text, Al::L);
                ui.c.sym_w(if l.2.contains(':') { "external-link" } else { "chevron-right" }, b.right() - 22., b.cy(), 14., th.text2, 2.);
                if resp.clicked {
                    self.open(ui, l.2);
                    break;
                }
            }
            return (out, r(q.x, q.y, q.w, 42.));
        }
        // a trail back to the category
        let w = measure(c.name, tf);
        let b = r(v.x + 20., v.y + 6., w, 40.);
        let resp = ui.click(hid("crumb11", 0), b);
        ui.c.text(b, c.name, tf, if resp.hover { th.text } else { th.text2 }, Al::L);
        ui.c.sym_w("chevron-right", b.right() + 17., b.cy() + 1., 16., th.text2, 2.);
        ui.c.text(r(b.right() + 34., b.y, v.right() - b.right() - 40., 40.), c.items[cur].0, tf, th.text, Al::L);
        if resp.clicked {
            self.back.push(self.pane);
            self.home = true
        }
        self.body(ui, r(v.x, v.y + 54., v.w, v.h - 54.), 20., 760., false);
        (out, r(q.x, q.y, q.w, 42.))
    }

    // ------------------------------------------------------------ Windows 7

    fn panel7(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let (out, i) = frame7(ui, q, 66.);
        let cy = q.y + 45.;
        if orb7(ui, "sb", (q.x + 25., cy), "arrow-left", self.back.is_empty()) {
            self.step(true)
        }
        if orb7(ui, "sf", (q.x + 55., cy), "arrow-right", self.fwd.is_empty()) {
            self.step(false)
        }
        let sw_ = (q.w * 0.25).clamp(130., 220.);
        let a = r(q.x + 78., cy - 12., q.w - 78. - sw_ - 20., 24.);
        let s = r(a.right() + 8., a.y, sw_, 24.);
        for (b, al) in [(a, 0.92), (s, 0.80)] {
            ui.c.rr(b, 2., if th.dark { rgb(0x23262b).a(al) } else { Col::WHITE.a(al) });
            ui.c.stroke(b, 2., 1., Col::BLACK.a(0.38));
            ui.c.stroke(b.inset(-1.), 3., 1., Col::WHITE.a(0.35));
        }
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "settings", "", "", r(a.x + 4., a.y + 3., 18., 18.), 1., st, dk);
        let (ci, cur) = find(Fam::Win7, PANES[self.pane].0);
        let c = &SEVEN[ci];
        let mut trail = vec!["Control Panel"];
        if !self.home {
            trail.extend([c.name, title_of(&th, PANES[self.pane].0)])
        }
        let mut x = a.x + 26.;
        for (k, t) in trail.iter().enumerate() {
            ui.c.poly(&[(x + 3., cy - 3.6), (x + 7.6, cy), (x + 3., cy + 3.6)], th.text.a(0.7));
            x += 13.;
            let w = measure(t, F(12.5, REG));
            if x + w > a.right() - 10. {
                break;
            }
            ui.c.text(r(x, a.y, w + 4., 24.), t, F(12.5, REG), th.text, Al::L);
            if k == 0 && ui.click(hid("cphome", 0), r(x, a.y, w, 24.)).clicked && !self.home {
                self.back.push(self.pane);
                self.home = true
            }
            x += w + 6.
        }
        ui.c.sym_w("search", s.right() - 14., s.cy(), 13., th.text2, 2.1);
        ui.field(hid("setq", 0), r(s.x, s.y, s.w - 24., s.h), &mut self.search, "Search Control Panel", F(12.5, REG), true);
        let navy = rgb(if th.dark { 0x9cc4ff } else { 0x003399 });
        let green = rgb(if th.dark { 0x8fd694 } else { 0x1d6b1f });
        if !self.search.is_empty() {
            self.results(ui, i.inset(12.));
            return (out, r(q.x, q.y, q.w, 66.));
        }
        if self.home {
            ui.c.text(r(i.x + 24., i.y + 14., i.w, 26.), "Adjust your computer's settings", F(16., REG), navy, Al::L);
            ui.c.text(r(i.x, i.y + 14., i.w - 24., 26.), "View by:  Category", F(12.5, REG), th.text2, Al::Rt);
            let cw = (i.w - 48.) / 2.;
            let mut y = [i.y + 56., i.y + 56.];
            for (k, c) in SEVEN.iter().enumerate() {
                let col = k / 4;
                let x = i.x + 28. + col as f32 * cw;
                cat7(ui, r(x, y[col], 44., 44.), c.icon, k);
                if link7(ui, hid(c.name, 74), x + 60., y[col] - 2., c.name, F(15., REG), Some(green)) {
                    self.open(ui, c.items[0].2)
                }
                let mut yy = y[col] + 22.;
                for l in c.items.iter().take(4) {
                    if link7(ui, hid(l.0, 75 + k), x + 60., yy, l.0, F(12.5, REG), None) {
                        self.open(ui, l.2)
                    }
                    yy += 18.
                }
                y[col] = yy.max(y[col] + 56.) + 16.;
            }
            return (out, r(q.x, q.y, q.w, 66.));
        }
        let side = 196.;
        let p = r(i.x, i.y, side, i.h);
        ui.c.rr_grad(p, 0., rgb(if th.dark { 0x2b313a } else { 0xf4f8fd }), rgb(if th.dark { 0x23272e } else { 0xdfeaf7 }), true);
        ui.c.rect(r(p.right() - 1., p.y, 1., p.h), rgb(if th.dark { 0x15171b } else { 0xc3d3e6 }));
        if link7(ui, hid("cph", 0), p.x + 16., p.y + 16., "Control Panel Home", F(12.5, SEMI), Some(navy)) {
            self.back.push(self.pane);
            self.home = true
        }
        let mut y = p.y + 48.;
        for (k, l) in c.items.iter().enumerate() {
            let t = wrap(l.0, F(12.5, if k == cur { SEMI } else { REG }), side - 34., 2);
            for (n, s) in t.iter().enumerate() {
                if k == cur {
                    ui.c.text(r(p.x + 16., y, side - 20., 18.), s, F(12.5, SEMI), th.text, Al::L);
                } else if link7(ui, hid(l.0, 85 + n), p.x + 16., y, s, F(12.5, REG), None) {
                    self.open(ui, l.2)
                }
                y += 17.
            }
            y += 8.
        }
        ui.c.text(r(p.x + 16., p.bottom() - 74., 150., 18.), "See also", F(12., REG), th.text2, Al::L);
        for (k, (t, to)) in [("Themes", "Themes"), ("System", "About")].into_iter().enumerate() {
            if link7(ui, hid(t, 89), p.x + 16., p.bottom() - 54. + k as f32 * 18., t, F(12.5, REG), None) {
                self.open(ui, to)
            }
        }
        let v = r(i.x + side, i.y, i.w - side, i.h);
        ui.c.text(r(v.x + 24., v.y + 12., v.w - 40., 26.), c.items[cur].0, F(16., REG), navy, Al::L);
        self.body(ui, r(v.x, v.y + 44., v.w, v.h - 44.), 24., 560., false);
        (out, r(q.x, q.y, q.w, 66.))
    }

    // ------------------------------------------------------------ KDE

    fn kde(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let side = (q.w * 0.28).clamp(190., 250.);
        let cur = PANES[self.pane].0;
        let title = label(Fam::Plasma, cur);
        ui.c.rect(q, th.win_alt);
        ui.c.rect(r(q.x, q.y, q.w, 72.), th.toolbar);
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "settings", "", "", r(q.x + 8., q.y + 5., 19., 19.), 1., st, dk);
        ui.c.text(r(q.x + 90., q.y, q.w - 180., 29.), &format!("{title} — System Settings"), F(13., REG), th.text.a(if ui.i.focused { 1. } else { 0.55 }), Al::C);
        let out = ui.buttons(q, q.y + 15., ui.i.focused, true);
        let s = r(q.x + 8., q.y + 35., side - 50., 30.);
        ui.c.rr(s, 4., th.win);
        ui.c.stroke(s, 4., 1., if ui.m.focus == hid("setq", 0) { th.accent } else { th.text.a(0.25) });
        ui.c.sym_w("search", s.x + 15., s.cy(), 15., th.text2, 1.9);
        ui.field(hid("setq", 0), r(s.x + 22., s.y, s.w - 26., s.h), &mut self.search, "Search…", F(13., REG), true);
        if ui.tool(hid("sm", 0), r(q.x + side - 38., q.y + 34., 32., 32.), "menu", false, false).clicked {
            let (x, y) = ui.to_screen(q.x + side - 38., q.y + 68.);
            ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), vec![Item::new("About Simple Shell", Cmd::Settings("About".into())), Item::new("Run Setup Again…", Cmd::SetupAgain), Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question()))], (x, y, false))))
        }
        ui.c.text(r(q.x + side + 18., q.y + 32., 400., 36.), title, F(19., REG), th.text, Al::L);
        ui.c.rect(r(q.x, q.y + 71., q.w, 1.), th.sep);
        // sidebar
        let v = r(q.x, q.y + 72., side, q.h - 72.);
        ui.c.rect(v, th.win);
        let sq = self.search.to_lowercase();
        let show = |l: &Link| sq.is_empty() || l.0.to_lowercase().contains(&sq);
        let total = KDE.iter().map(|c| c.items.iter().filter(|l| show(l)).count()).filter(|n| *n > 0).map(|n| 32. + n as f32 * 34.).sum::<f32>() + 10.;
        let id = hid("sets", 0);
        let off = ui.scroll_begin(id, v, total);
        let mut y = v.y - off;
        let mut to = None;
        for c in KDE {
            if !c.items.iter().any(|l| show(l)) {
                continue;
            }
            ui.c.text(r(v.x + 12., y + 8., v.w, 22.), c.name, F(12.5, REG), th.text2, Al::L);
            y += 32.;
            for l in c.items.iter().filter(|l| show(l)) {
                let b = r(v.x + 4., y, v.w - 9., 32.);
                y += 34.;
                let resp = ui.click(hid(l.0, 72), b);
                if l.2 == cur || resp.hover {
                    ui.c.rr(b, 4., th.accent.a(if l.2 == cur { 0.35 } else { 0.14 }));
                    ui.c.stroke(b, 4., 1., th.accent.a(if l.2 == cur { 1. } else { 0.5 }))
                }
                glyph(ui, l.1, b.x + 20., b.cy(), 18., th.text, 1.7);
                ui.c.text(r(b.x + 40., b.y, b.w - 44., b.h), l.0, F(13., REG), th.text, Al::L);
                if resp.clicked {
                    to = Some(l.2)
                }
            }
        }
        ui.scroll_end(id, v, total);
        ui.c.rect(r(v.right() - 1., v.y, 1., v.h), th.sep);
        if let Some(t) = to {
            self.open(ui, t)
        }
        self.body(ui, r(q.x + side, q.y + 72., q.w - side, q.h - 72.), 24., 600., true);
        (out, r(q.x, q.y, q.w, 72.))
    }

    // ------------------------------------------------------------ Cinnamon and MATE

    /// A page of icons by group; each opens in place with a way back.
    fn mint(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let hb = if th.cin { 46. } else { 38. };
        let name = th.app_name("settings");
        ui.c.rect(q, th.win_alt);
        ui.c.rect(r(q.x, q.y, q.w, hb), th.toolbar);
        ui.c.rect(r(q.x, q.y + hb - 1., q.w, 1.), th.sep);
        let cur = PANES[self.pane].0;
        let title = MINT.iter().flat_map(|c| c.items).find(|l| l.2 == cur).map_or(cur, |l| l.0);
        ui.c.text(r(q.x + 150., q.y, q.w - 300., hb), if self.home { name } else { title }, F(14., SEMI), th.text.a(if ui.i.focused { 1. } else { 0.55 }), Al::C);
        let out = ui.buttons(q, q.y + hb / 2., ui.i.focused, true);
        let grab = r(q.x, q.y, q.w, hb);
        if !self.home {
            let b = r(q.x + 7., q.cy().min(q.y + hb / 2.) - 15., 32., 30.);
            if ui.tool(hid("mbk", 0), b, "chevron-left", false, false).clicked {
                self.home = true
            }
            self.body(ui, r(q.x, q.y + hb, q.w, q.h - hb), 28., 620., true);
            return (out, grab);
        }
        let s = R::center(q.cx(), q.y + hb + 28., 280., 32.);
        ui.c.rr(s, th.ctl_r, th.win);
        ui.c.stroke(s, th.ctl_r, 1.2, if ui.m.focus == hid("setq", 0) { th.accent } else { th.text.a(0.22) });
        ui.c.sym_w("search", s.x + 16., s.cy(), 14.5, th.text2, 2.);
        ui.field(hid("setq", 0), r(s.x + 27., s.y, s.w - 32., s.h), &mut self.search, "Search", F(13., REG), true);
        let sq = self.search.to_lowercase();
        let v = r(q.x, s.bottom() + 8., q.w, q.bottom() - s.bottom() - 8.);
        let (cw, ch) = (112., 98.);
        let cols = ((v.w - 48.) / cw).floor().max(3.);
        let show = |l: &&Link| sq.is_empty() || l.0.to_lowercase().contains(&sq);
        let total = MINT.iter().map(|c| c.items.iter().filter(show).count()).filter(|n| *n > 0).map(|n| 38. + (n as f32 / cols).ceil() * ch).sum::<f32>() + 14.;
        let id = hid("mhome", 0);
        let off = ui.scroll_begin(id, v, total);
        let mut y = v.y + 2. - off;
        let mut to = None;
        for (ci, c) in MINT.iter().enumerate() {
            let l: Vec<&Link> = c.items.iter().filter(show).collect();
            if l.is_empty() {
                continue;
            }
            ui.c.text(r(v.x + 24., y + 4., 300., 26.), c.name, F(14.5, BOLD), th.text, Al::L);
            let lx = v.x + 32. + measure(c.name, F(14.5, BOLD));
            ui.c.rect(r(lx, y + 18., (v.right() - 24. - lx).max(0.), 1.), th.sep);
            y += 36.;
            for (i, l) in l.iter().enumerate() {
                let b = r(v.x + 24. + (i % cols as usize) as f32 * cw, y + (i / cols as usize) as f32 * ch, cw - 6., ch - 6.);
                let resp = ui.click(hid(l.0, 74), b);
                if resp.hover {
                    ui.c.rr(b, th.panel_r.min(9.), th.text.a(0.07))
                }
                let t = R::center(b.cx(), b.y + 33., 42., 42.);
                let col = rgb([[0x9a5fd0, 0x3f8fe0, 0x4a5568, 0xe0803a, 0x2fa08a], [0x35a854, 0x2f9fb0, 0xe0a030, 0x6a6f7a, 0x3f8fe0]][ci % 2][i % 5]);
                ui.c.shadow(t, 11., 5., 2., Col::BLACK.a(0.25));
                ui.c.rr_grad(t, if th.cin { 11. } else { 5. }, col.mix(Col::WHITE, 0.24), col, false);
                glyph(ui, l.1, t.cx(), t.cy(), 22., Col::WHITE, 2.);
                ui.c.para(r(b.x + 3., b.y + 60., b.w - 6., 14.), l.0, F(12., REG), th.text, 14., 2, Al::C);
                if resp.clicked {
                    to = Some(l.2)
                }
            }
            y += (l.len() as f32 / cols).ceil() * ch + 2.;
        }
        ui.scroll_end(id, v, total);
        if let Some(t) = to {
            self.open(ui, t)
        }
        (out, grab)
    }

    // ------------------------------------------------------------ GNOME

    fn gnome(&mut self, ui: &mut Ui, q: R) -> (u8, R) {
        let th = ui.cx.th.clone();
        let hb = 47.;
        let side = (q.w * 0.30).clamp(190., 270.);
        let cur = PANES[self.pane].0;
        ui.c.rect(q, th.win_alt);
        let v = r(q.x, q.y, side, q.h);
        ui.c.rect(v, th.glass_side.tint);
        if ui.tool(hid("gsb", 0), r(v.x + 7., v.y + 7., 33., 33.), "search", self.searching, false).clicked {
            self.searching = !self.searching;
            self.search.clear();
            ui.m.focus = if self.searching { hid("setq", 0) } else { 0 }
        }
        if ui.tool(hid("gmb", 0), r(v.right() - 40., v.y + 7., 33., 33.), "menu", false, false).clicked {
            let (x, y) = ui.to_screen(v.right() - 40., v.y + 42.);
            ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), vec![Item::new("Run Setup Again…", Cmd::SetupAgain), Item::new("About Simple Shell", Cmd::Settings("About".into())), Item::sep(), Item::new("Quit Simple Shell", Cmd::Show(crate::views::menubar::quit_question()))], (x, y, false))))
        }
        ui.c.text(r(v.x, v.y, v.w, hb), "Settings", F(14.5, BOLD), th.text, Al::C);
        let mut top = v.y + hb;
        if self.searching {
            let s = r(v.x + 8., top, v.w - 16., 34.);
            ui.c.rr(s, 9., th.text.a(0.09));
            ui.c.sym_w("search", s.x + 17., s.cy(), 14., th.text2, 2.2);
            ui.field(hid("setq", 0), r(s.x + 26., s.y, s.w - 30., s.h), &mut self.search, "Search settings", F(13.5, REG), true);
            top += 42.
        }
        let sq = self.search.to_lowercase();
        let l = r(v.x, top, v.w, v.bottom() - top);
        let rows: Vec<Option<&Link>> = GNOME.iter().enumerate().flat_map(|(i, c)| (i > 0 && sq.is_empty()).then_some(None).into_iter().chain(c.items.iter().filter(|l| l.0.to_lowercase().contains(&sq)).map(Some))).collect();
        let total = rows.iter().map(|x| if x.is_some() { 40. } else { 13. }).sum::<f32>() + 12.;
        let id = hid("sets", 0);
        let off = ui.scroll_begin(id, l, total);
        let mut y = l.y + 2. - off;
        let mut to = None;
        for x in rows {
            let Some(x) = x else {
                ui.c.rect(r(l.x + 12., y + 6., l.w - 24., 1.), th.sep);
                y += 13.;
                continue;
            };
            let b = r(l.x + 7., y, l.w - 14., 38.);
            y += 40.;
            let resp = ui.click(hid(x.0, 72), b);
            if x.2 == cur || resp.hover {
                ui.c.rr(b, 9., th.text.a(if x.2 == cur { 0.11 } else { 0.06 }))
            }
            glyph(ui, x.1, b.x + 21., b.cy(), 16.5, th.text, 2.1);
            ui.c.text(r(b.x + 42., b.y, b.w - 48., b.h), x.0, F(13.5, REG), th.text, Al::L);
            if resp.clicked {
                to = Some(x.2)
            }
        }
        ui.scroll_end(id, l, total);
        if let Some(t) = to {
            self.open(ui, t)
        }
        let c = r(q.x + side, q.y, q.w - side, q.h);
        self.body(ui, r(c.x, c.y + hb, c.w, c.h - hb), 24., 560., true);
        ui.c.text(r(c.x, c.y, c.w, hb), label(Fam::Gnome, cur), F(14.5, BOLD), th.text, Al::C);
        let out = ui.buttons(q, q.y + hb / 2., ui.i.focused, true);
        (out, r(q.x, q.y, q.w, hb))
    }
}
pub fn user(cx: &Cx) -> String {
    if cx.cfg.user_name.trim().is_empty() { cx.sys.host.user.clone() } else { cx.cfg.user_name.trim().into() }
}
fn glyph(ui: &mut Ui, s: &str, x: f32, y: f32, k: f32, c: Col, w: f32) {
    if s == "wifi" { crate::views::menubar::wifi(ui.c, x, y + k * 0.3, k / 18., 3, c) } else { ui.c.sym_w(s, x, y, k, c, w) }
}
/// Glossy category pictures for Control Panel.
fn cat7(ui: &mut Ui, q: R, icon: &str, i: usize) {
    let col = rgb([0x3f8f4a, 0x2f7fd0, 0x7b8794, 0x9a6ad0, 0xe0913a, 0x2f9fd8, 0x4a78c8, 0x2a86d8][i % 8]);
    ui.c.shadow(q, 9., 8., 3., Col::BLACK.a(0.32));
    ui.c.rr_grad(q, 9., col.mix(Col::WHITE, 0.55), col.mix(Col::BLACK, 0.12), false);
    ui.c.sym_w(icon.trim_start_matches('*'), q.cx(), q.cy() + 1.5, q.w * 0.62, Col::BLACK.a(0.25), 2.);
    ui.c.sym_w(icon.trim_start_matches('*'), q.cx(), q.cy(), q.w * 0.62, Col::WHITE, 2.);
    ui.c.rr4(r(q.x + 2., q.y + 2., q.w - 4., q.h * 0.44), [7., 7., 16., 16.], Col::WHITE.a(0.30));
    ui.c.stroke(q, 9., 1., col.mix(Col::BLACK, 0.35));
}
