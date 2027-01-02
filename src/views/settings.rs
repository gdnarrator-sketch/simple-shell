//! System Settings. Shell options are edited here; panes that belong to Windows link through.
use super::window::{self, lights_at, sidebar};
use crate::config::*;
use crate::gfx::*;
use crate::sys::*;
use crate::theme::ACCENTS;
use crate::ui::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
#[path = "extra.rs"]
pub mod extra;
#[path = "security.rs"]
mod security;
#[path = "gallery.rs"]
pub mod gallery;
#[path = "maker.rs"]
pub mod maker;
#[path = "general.rs"]
mod general;
#[path = "prefs.rs"]
pub mod prefs;
#[path = "multi.rs"]
pub mod multi;
#[path = "grid.rs"]
pub mod grid;
#[path = "drive.rs"]
mod drive;
#[path = "displays.rs"]
mod displays;
#[path = "look.rs"]
mod look;
#[path = "line.rs"]
mod line;
#[path = "nets.rs"]
mod nets;
#[path = "renew.rs"]
mod renew;
#[path = "storage.rs"]
mod storage;
#[path = "me.rs"]
mod me;
#[path = "care.rs"]
mod care;
#[path = "ways.rs"]
mod ways;

pub const PANES: &[(&str, &str, u32)] = &[
    ("Wi-Fi", "wifi", 0x0a7aff),
    ("Bluetooth", "bluetooth", 0x0a7aff),
    ("Network", "globe", 0x0a7aff),
    ("VPN", "globe-lock", 0x0a7aff),
    ("Battery", "battery", 0x34c759),
    ("General", "settings", 0x8e8e93),
    ("Accessibility", "person-standing", 0x0a7aff),
    ("Appearance", "contrast", 0x1c1c1e),
    ("Desktop & Dock", "dock", 0x1c1c1e),
    ("Displays", "sun", 0x0a7aff),
    ("Control Center", "sliders-horizontal", 0x8e8e93),
    ("Wallpaper", "image", 0x1fb6e6),
    ("Widgets", "layout-dashboard", 0xff9500),
    ("Screen Saver", "monitor", 0x30b0c7),
    ("Themes", "palette", 0xe0559a),
    ("Customize", "sliders-horizontal", 0xaf52de),
    ("Mods", "layers", 0x5e5ce6),
    ("Notifications", "bell", 0xff3b30),
    ("Sound", "volume-2", 0xff2d55),
    ("Focus", "moon", 0x5e5ce6),
    ("Screen Time", "hourglass", 0x5e5ce6),
    ("Lock Screen", "app-window", 0x1c1c1e),
    ("Privacy & Security", "lock", 0x0a7aff),
    ("Security", "shield", 0x34c759),
    ("Simple Drive", "cloud", 0x1f8fff),
    ("Finder", "folder", 0x0a9aff),
    ("Spotlight", "search", 0x8e8e93),
    ("Internet Accounts", "at-sign", 0x0a7aff),
    ("Keyboard", "keyboard", 0x8e8e93),
    ("Performance", "gauge", 0x34c759),
    ("Plugins", "puzzle", 0xff9500),
    ("Wayfarer", "compass", 0x6a5cf0),
    ("Software Update", "refresh-cw", 0x8e8e93),
    ("About", "info", 0x8e8e93),
    ("Storage", "hard-drive", 0x8e8e93),
    ("Date & Time", "clock-3", 0x0a7aff),
    ("Language & Region", "globe", 0x0a7aff),
    ("Login Items", "list", 0x8e8e93),
    ("Sharing", "share", 0x0a9aff),
    ("Little Helpers", "sparkles", 0xaf52de),
    ("Backup", "history", 0x34c759),
    ("Transfer or Reset", "undo-2", 0x8e8e93),
    ("Always On Display", "moon-star", 0x1c1c1e),
    ("Windows & Hot Corners", "panels-top-left", 0x0a84ff),
    ("Screenshots & Clipboard", "camera", 0x5e5ce6),
    ("Simple Account", "user", 0x5a6cf0),
    ("SimpleCare & Warranty", "heart", 0x1c1c1e),
    ("Simple Drop & Continuity", "share", 0x0a7aff),
    ("AutoFill & Passwords", "key-round", 0x8e8e93),
    ("Startup Disk", "hard-drive", 0x8e8e93),
    ("Personal Information", "id-card", 0x8e8e93),
    ("Sign-In & Security", "key-round", 0x8e8e93),
    ("Payment & Shipping", "credit-card", 0x8e8e93),
    ("Family", "users", 0x3f8dff),
    ("Media & Purchases", "shopping-bag", 0x0a7aff),
    ("Sign in with Simple", "user", 0x1c1c1e),
];
/// The filled drawings of the newest looks, by page.
fn solid(n: &str) -> Option<&'static str> {
    Some(match n {
        "Wi-Fi" => "t-wifi", "Network" => "t-globe", "VPN" => "t-vpn", "Battery" => "t-battery", "General" => "t-gear", "Accessibility" => "t-person", "Appearance" => "t-half",
        "Personal Information" => "t-idcard", "Sign-In & Security" => "t-keyshield", "Payment & Shipping" => "t-paycard", "Family" => "t-family",
        "Desktop & Dock" => "t-desk", "Displays" => "t-sun", "Control Center" => "t-switches", "Wallpaper" => "t-flower", "Notifications" => "t-bell",
        "Sound" => "t-speaker", "Focus" => "t-moon", "Screen Time" => "t-hourglass", "Internet Accounts" => "t-at", "Lock Screen" | "Privacy & Security" => "t-lock", "Security" => "t-shield", "Simple Drive" => "t-cloud", "Finder" => "t-folder", "Keyboard" => "t-keys",
        _ => return None,
    })
}
fn pane(n: &str) -> usize {
    PANES.iter().position(|p| p.0 == n).unwrap_or(0)
}
pub struct Settings {
    pub pane: usize,
    /// The displays were asked what they can do since this page opened
    seen: bool,
    /// Which display, when there are more
    screen: usize,
    /// Every size of the display in the list
    sizes: bool,
    /// The sheet over the window
    more: bool,
    /// Which sheet that is: 0 displays, 1 an update, 2 automatic, 3 beta, 4 known networks, 5 this network, 6 Windows' updates, 7 a password
    card: u8,
    /// The network that is being joined
    join: crate::wifi::Join,
    /// When Windows was last asked to look for networks
    looked: i64,
    /// The disk was asked what fills it since this window opened
    weighed: bool,
    dr: drive::Form2,
    search: String,
    back: Vec<usize>,
    fwd: Vec<usize>,
    /// Showing the category page, in the styles that have one
    home: bool,
    searching: bool,
    /// What is typed to find a city for the weather
    town: String,
    /// Wallpaper lists shown in full, by number
    open: u8,
    /// Color being mixed, with its hue, strength and brightness
    mixing: Option<(&'static str, [f32; 3])>,
    /// A VirusTotal key being typed
    key: String,
    asked: bool,
    /// Uninstalling deletes the settings too
    wipe: bool,
    /// Light or dark was chosen, and how long ago; the screen turns in a moment
    turning: Option<(Mode, f32)>,
    /// The kind of Focus that is open
    mode: Option<usize>,
    /// What stands in small fields before it counts: times, or a new short word
    typed: [String; 3],
    /// Which day of Screen Time is looked at
    back_days: usize,
    acc: super::account::Account,
    me: me::Mine,
}
pub(super) struct Form {
    x: f32,
    w: f32,
    y: f32,
    /// Where the page began
    top: f32,
}
/// Pane titles in the current style's own words.
fn title_of(th: &crate::theme::Theme, n: &'static str) -> &'static str {
    if th.fam != Fam::Mac { prefs::label(th.fam, n) } else if th.gate() && n == "Control Center" { "Menu Bar" } else if th.liquid && n == "Login Items" { "Login Items & Extensions" } else { n }
}
/// Windows 11 lays its forms out as cards, the way GNOME's are built.
fn form(ui: &Ui) -> crate::theme::Theme {
    let mut th = ui.cx.th.clone();
    if th.eleven || th.cin || th.mate {
        th.fam = Fam::Gnome
    }
    // System Preferences lined its rows up along the middle too, names on the left of it
    if th.prefs_grid {
        th.fam = Fam::Plasma
    }
    th
}
impl Form {
    fn head(&mut self, ui: &mut Ui, t: &str) {
        let th = form(ui);
        let (f, c, dx, h) = match th.fam {
            Fam::Mac => (F(13., SEMI), th.text, 10., 22.),
            Fam::Win10 => (F(19.5, REG), th.text, 0., 30.),
            Fam::Win7 => (F(13., REG), rgb(if th.dark { 0x9cc4ff } else { 0x003399 }), 0., 22.),
            Fam::Plasma if th.prefs_grid => (F(13., SEMI), th.text, 0., 22.),
            Fam::Plasma => (F(14.5, SEMI), th.text, 0., 26.),
            Fam::Gnome => (F(14., BOLD), th.text, 2., 24.),
        };
        self.y += match th.fam {
            Fam::Win10 => 14.,
            // a heading stands 39 below the last box and 18 above its own
            Fam::Mac if self.y > self.top + 1. => 17.5,
            Fam::Mac => 1.,
            _ => 8.,
        };
        let al = if th.fam == Fam::Plasma && !th.prefs_grid { Al::C } else { Al::L };
        if th.prefs_grid {
            // a hairline between groups
            self.y += 4.;
            ui.c.rect(r(self.x, self.y - 4., self.w, 0.7), th.text.a(0.14))
        }
        ui.c.text(r(self.x + dx, self.y, self.w, h), t, f, c, al);
        self.y += h + if th.fam == Fam::Mac { 7. } else { 4. };
    }
    fn group(&mut self, ui: &mut Ui, h: &[f32]) -> Vec<R> { self.rows(ui, h, false) }
    /// Rows that are exactly this high.
    fn tall(&mut self, ui: &mut Ui, h: &[f32]) -> Vec<R> { self.rows(ui, h, true) }
    fn rows(&mut self, ui: &mut Ui, h: &[f32], exact: bool) -> Vec<R> {
        let th = form(ui);
        // each system spaces its rows differently
        let hs: Vec<f32> = h
            .iter()
            .map(|h| match th.fam {
                _ if exact => *h,
                Fam::Mac if (33. ..46.).contains(h) => if th.liquid { 38. } else { 37. },
                Fam::Win10 if *h < 45. => h + 20.,
                Fam::Win10 if *h < 50. => h + 32.,
                Fam::Win7 if *h < 45. => 30.,
                Fam::Gnome if *h < 58. => h.max(52.),
                _ => *h,
            })
            .collect();
        let tot: f32 = hs.iter().sum();
        let q = r(self.x, self.y, self.w, tot);
        let (pad, line) = match th.fam {
            Fam::Mac => (10., true),
            Fam::Gnome => (14., true),
            Fam::Win7 => (10., false),
            _ => (0., false),
        };
        match th.fam {
            Fam::Mac | Fam::Gnome => {
                let k = th.pane_r;
                let k = if th.eleven { 6. } else if th.fam == Fam::Gnome { 12. } else { k };
                if th.fam == Fam::Gnome {
                    ui.c.shadow(q, k, 5., 1., Col::BLACK.a(0.14))
                }
                ui.c.rr(q, k, th.group);
                ui.c.stroke(q, k, 0.7, if th.fam == Fam::Mac { th.pane_line } else { th.text.a(0.06) });
            }
            Fam::Win7 => {
                let b = r(q.x, q.y, q.w, q.h + 6.);
                ui.c.rr(b, 3., th.win);
                ui.c.stroke(b, 3., 1., rgb(if th.dark { 0x454a52 } else { 0xd5dfe5 }));
            }
            _ => {}
        }
        let mut y = self.y + if th.fam == Fam::Win7 { 3. } else { 0. };
        let mut v = vec![];
        for (i, k) in hs.iter().enumerate() {
            if i > 0 && line {
                ui.c.rect(r(q.x + if th.fam == Fam::Gnome { 0. } else { pad }, y, q.w - if th.fam == Fam::Gnome { 0. } else { 2. * pad }, 0.6), th.text.a(0.08));
            }
            v.push(r(q.x + pad, y, q.w - 2. * pad, *k));
            y += k
        }
        self.y += tot + if th.fam == Fam::Win7 { 20. } else if th.fam == Fam::Mac { 10.5 } else { 14. };
        v
    }
}
/// Where a form's controls start in the KDE layout.
const COL: f32 = 0.40;
/// All of a release's notes are shown, not only the first lines
static MORE_NOTES: AtomicBool = AtomicBool::new(false);
fn lab(ui: &mut Ui, q: R, t: &str, sub: &str) {
    let th = form(ui);
    let f = F(if th.fam == Fam::Win10 { 14. } else if th.fam == Fam::Gnome { 13.5 } else { 13. }, REG);
    if th.fam == Fam::Plasma && !t.starts_with(' ') && (q.h < 60. || th.prefs_grid) {
        // label against the centre line, control to its right
        ui.c.text(r(q.x, q.y, q.w * COL, q.h), &format!("{t}:"), f, th.text, Al::Rt);
        if !sub.is_empty() {
            ui.c.para(r(q.x + q.w * COL + 12., q.cy() - 15., q.w * (1. - COL) - 160., 15.), sub, F(11.5, REG), th.text2, 15., 2, Al::L);
        }
        return;
    }
    // long words, as other languages have them, are written a little smaller before anything is cut off
    let small = |s: &str, f: F, w: f32, least: f32| { let m = measure(s, f); if m > w { F((f.0 * w / m).max(least), f.1) } else { f } };
    if sub.is_empty() {
        ui.c.text(r(q.x, q.y, q.w * 0.62, q.h), t, small(t, f, q.w * 0.62, 11.), th.text, Al::L);
    } else {
        let s = F(if th.fam == Fam::Mac { 11. } else { 12. }, REG);
        // a row that is taller has room for the whole explanation
        let n = 1 + ((q.h - 46.) / 15.).max(0.) as usize;
        if n > 1 && !(th.fam == Fam::Gnome && q.h < 60.) && measure(sub, s) > q.w * 0.80 {
            let n = wrap(sub, s, q.w * 0.80, n).len();
            let y = q.cy() - (17. + 15. * n as f32) / 2.;
            ui.c.text(r(q.x, y, q.w * 0.78, 17.), t, f, th.text, Al::L);
            ui.c.para(r(q.x, y + 17., q.w * 0.80, 15.), sub, s, th.text2, 15., n, Al::L);
            return;
        }
        let f = small(t, f, q.w * 0.78, 11.);
        if q.h >= 44. && measure(sub, s) > q.w * 0.80 * s.0 / 10.4 {
            ui.c.text(r(q.x, q.cy() - 21., q.w * 0.78, 16.), t, f, th.text, Al::L);
            ui.c.para(r(q.x, q.cy() - 5., q.w * 0.82, 12.5), sub, F(s.0 - 1.2, REG), th.text2, 12.5, 2, Al::L);
            return;
        }
        ui.c.text(r(q.x, q.cy() - 17., q.w * 0.78, 17.), t, f, th.text, Al::L);
        ui.c.text(r(q.x, q.cy(), q.w * 0.80, 16.), sub, small(sub, s, q.w * 0.80, 10.4), th.text2, Al::L);
    }
}
/// How high a row must be to show all of its explanation. Styles that put it beside the switch keep one line.
fn tall_enough(ui: &Ui, w: f32, sub: &str) -> f32 {
    let th = form(ui);
    if !matches!(th.fam, Fam::Mac | Fam::Gnome) || sub.is_empty() { return if sub.is_empty() { 40. } else { 46. } }
    let n = wrap(sub, F(if th.fam == Fam::Mac { 11. } else { 12. }, REG), w * 0.80, 3).len().max(1);
    46. + 15. * (n - 1) as f32
}
fn val(ui: &mut Ui, q: R, v: &str) {
    let c = ui.cx.th.text2;
    if ui.cx.th.fam == Fam::Plasma {
        ui.c.text(r(q.x + q.w * COL + 12., q.y, q.w * (1. - COL) - 12., q.h), v, F(13., REG), ui.cx.th.text, Al::L);
        return;
    }
    ui.c.text(r(q.x + q.w * 0.35, q.y, q.w * 0.65, q.h), v, F(13., REG), c, Al::Rt);
}
/// A labelled on/off setting. Returns the new value.
fn sw(ui: &mut Ui, q: R, t: &str, sub: &str, v: bool) -> bool {
    let th = form(ui);
    let id = hid(t, 1);
    match th.fam {
        Fam::Win10 => {
            // label, note, then the switch with its state spelled out
            ui.c.text(r(q.x, q.y + 2., q.w, 20.), t, F(14., REG), th.text, Al::L);
            let mut y = q.y + 24.;
            if !sub.is_empty() {
                ui.c.text(r(q.x, y - 2., q.w, 17.), sub, F(12., REG), th.text2, Al::L);
                y += 18.
            }
            let hit = ui.toggle(id, q.x + 44., y + 11., v);
            ui.c.text(r(q.x + 56., y, 60., 22.), if v { "On" } else { "Off" }, F(14., REG), th.text, Al::L);
            hit != v
        }
        Fam::Win7 | Fam::Plasma => {
            // plain check boxes
            let x = if th.fam == Fam::Plasma { q.x + q.w * COL + 12. } else { q.x };
            let cy = if sub.is_empty() || th.fam == Fam::Win7 { q.cy() } else { q.cy() - 8. };
            let b = r(x, cy - 8., 16., 16.);
            let resp = ui.click(id, r(x - 2., q.y, q.right() - x, q.h));
            if th.fam == Fam::Win7 {
                ui.c.rr_grad(b, 1., rgb(if th.dark { 0x3a3f47 } else { 0xf4f4f4 }), rgb(if th.dark { 0x2a2e35 } else { 0xffffff }), true);
                ui.c.stroke(b, 1., 1., if resp.hover { rgb(0x3c7fb1) } else { rgb(0x8e8f8f) });
                if v {
                    ui.c.sym_w("check", b.cx(), b.cy(), 14., rgb(0x2a4f9c).mix(Col::WHITE, if th.dark { 0.6 } else { 0. }), 3.6)
                }
            } else if th.prefs_grid {
                ui.check(b.x + 1., cy, v, resp.held)
            } else {
                ui.c.rr(b, 3., if v { th.accent.a(0.35) } else { th.win });
                ui.c.stroke(b, 3., 1., if v || resp.hover { th.accent } else { th.text.a(0.45) });
                if v {
                    ui.c.sym_w("check", b.cx(), b.cy(), 13., th.text, 2.8)
                }
            }
            let w = ui.c.text(r(x + 24., cy - 10., q.right() - x - 26., 20.), t, F(13., REG), th.text, Al::L);
            if !sub.is_empty() {
                if th.fam == Fam::Win7 {
                    ui.c.text(r(x + 34. + w, cy - 10., (q.right() - x - w - 36.).max(0.), 20.), sub, F(11.5, REG), th.text2, Al::L);
                } else {
                    ui.c.text(r(x + 24., cy + 9., q.right() - x - 26., 16.), sub, F(11.5, REG), th.text2, Al::L);
                }
            }
            resp.clicked != v
        }
        _ => {
            lab(ui, q, t, sub);
            ui.toggle(id, q.right(), q.cy(), v) != v
        }
    }
}
/// A labelled row with a button. True when pressed.
fn act(ui: &mut Ui, q: R, t: &str, sub: &str, b: &str) -> bool {
    let w = (measure(b, F(13., REG)) + 28.).max(76.);
    // the words end where the button begins
    let room = (q.w - w - 8.) / 0.80;
    lab(ui, if room < q.w && form(ui).fam != Fam::Plasma { r(q.x, q.y, room, q.h) } else { q }, t, sub);
    ui.button(hid(t, 84), r(q.right() - w, q.cy() - 12., w, 24.), b, false)
}
/// The small arrow that puts one setting back.
fn undo(ui: &mut Ui, k: &str, q: &R) -> bool {
    let b = R::center(q.right() - 10., q.cy(), 22., 22.);
    let resp = ui.click(hid(k, 85), b);
    ui.c.sym_w("undo-2", b.cx(), b.cy(), 14., ui.cx.th.text.a(if resp.hover { 0.95 } else { 0.5 }), 2.2);
    resp.clicked
}
/// A row that opens a page of Windows' own Settings.
fn win_link(ui: &mut Ui, q: R, t: &str, sub: &str, uri: &str) {
    let th = form(ui);
    let hit = match th.fam {
        Fam::Win10 | Fam::Win7 => {
            let f = F(if th.fam == Fam::Win10 { 14. } else { 13. }, REG);
            let y = if sub.is_empty() { q.cy() - f.0 * 0.75 } else { q.cy() - 18. };
            if !sub.is_empty() {
                ui.c.text(r(q.x, q.cy() + 2., q.w, 17.), sub, F(12., REG), th.text2, Al::L);
            }
            super::finder::files::link7(ui, hid(uri, 2), q.x, y, t, f, (th.fam == Fam::Win10).then_some(th.accent))
        }
        Fam::Gnome => {
            lab(ui, q, t, sub);
            let resp = ui.click(hid(uri, 2), q.inset(-2.));
            ui.c.sym_w("external-link", q.right() - 10., q.cy(), 16., th.text.a(if resp.hover { 1. } else { 0.6 }), 2.1);
            resp.clicked
        }
        _ => {
            lab(ui, q, t, sub);
            ui.button(hid(uri, 2), r(q.right() - 142., q.cy() - 12., 142., 24.), &crate::plat::os("Windows Settings…"), false)
        }
    };
    if hit {
        ui.cx.send(Cmd::Uri(uri.into()))
    }
}
/// Small preview render of a built-in wallpaper, cached.
pub fn wall_thumb(cx: &mut Cx, look: Look, dark: bool) -> std::sync::Arc<Pixmap> {
    let k = if look.scene() == crate::wallpaper::BLADES { format!("{}-{dark}-{:x}", look.name(), crate::wallpaper::dye()) } else { format!("{}-{dark}", look.name()) };
    if let Some(p) = cx.walls.get(&k) {
        return p.clone();
    }
    let p = std::sync::Arc::new(crate::wallpaper::render(look, dark, 288, 180));
    cx.walls.insert(k, p.clone());
    p
}
/// The wallpaper in use at a size worth looking at, for the pictures that show what glass does.
fn wall_view(cx: &mut Cx) -> std::sync::Arc<Pixmap> {
    let (dark, look) = (cx.th.dark, cx.cfg.look);
    let own = cx.cfg.wall().and_then(|k| crate::wallpaper::built_in(k, dark));
    let k = format!("view-{:?}-{}-{dark}-{:x}", own, look.name(), crate::wallpaper::dye());
    if let Some(p) = cx.walls.get(&k) {
        return p.clone();
    }
    let p = std::sync::Arc::new(match own { Some((id, d)) => crate::wallpaper::draw(id, d, 576, 384), None => crate::wallpaper::render(look, dark, 576, 384) });
    cx.walls.retain(|k, _| !k.starts_with("view-"));
    cx.walls.insert(k, p.clone());
    p
}
/// The desktop as it is right now, small, with a Dock made of the real glass.
pub fn glass_picture(ui: &mut Ui, b: R) {
    let th = ui.cx.th.clone();
    let p = wall_view(ui.cx);
    ui.c.cover(&p, b, 14.);
    let u = b.w / 262.;
    let d = 15. * u;
    let apps = ["finder", "apps", "mail", "photos", "calendar", "maps", "music", "notes", "terminal", "settings"];
    let (step, sep) = (d * 1.27, 10. * u);
    let len = step * (apps.len() + 1) as f32 + sep;
    let q = R::center(b.cx(), b.bottom() - 16.5 * u, len + 7. * u, 24. * u);
    ui.c.shadow(q, q.h * th.dock_r, 8. * u, 2. * u, Col::BLACK.a(0.16));
    ui.c.glass_over(&p, b, q, q.h * th.dock_r, th.glass_dock);
    if !th.liquid {
        ui.c.stroke(q, q.h * th.dock_r, 0.5, Col::BLACK.a(0.20))
    }
    let st = ui.cx.cfg.icon_style;
    for (i, a) in apps.iter().chain(&["trash"]).enumerate() {
        let x = q.x + 3.5 * u + step * (i as f32 + 0.5) + if i == apps.len() { sep } else { 0. };
        ui.cx.icons.app(ui.c, a, a, "", R::center(x, q.cy(), d, d), 1., st, th.dark);
    }
    let x = q.x + 3.5 * u + step * apps.len() as f32 + sep / 2.;
    ui.c.rect(r(x, q.y + 5. * u, 0.6, q.h - 10. * u), th.text.a(0.35))
}
/// Clear on the left, tinted on the right, with a dot under both ends and the middle.
pub fn glass_slider(ui: &mut Ui, q: R, v: &mut f32) {
    let th = ui.cx.th.clone();
    let (a, b) = (q.x + 9., q.right() - 9.);
    for (x, full) in [(a, false), (b, true)] {
        // two rounded plates, the front one before the corner of the other
        let (m, n) = (R::center(x - 1.2, q.cy() - 0.4, 12.5, 9.8), R::center(x + 1.6, q.cy() + 1.4, 12.5, 9.8));
        if full {
            ui.c.rr(m, 3.4, th.text2);
            ui.c.rr(n.inset(-1.), 5., th.pane.mix(Col(th.group.0, th.group.1, th.group.2, 255), th.group.3 as f32 / 255.));
            ui.c.rr(n, 4.2, th.text2)
        } else {
            ui.c.stroke(n, 4.2, 1.1, th.text2);
            ui.c.line(&[(n.x - 1.4, m.bottom() - 0.6), (m.x + 0.6, m.bottom() - 1.6), (m.x + 0.5, m.y + 2.6), (m.x + 2.6, m.y + 0.5), (m.right() - 2.8, m.y + 0.5), (m.right() - 0.6, n.y - 1.2)], 1.1, th.text2)
        }
    }
    let s = r(q.x + 24., q.cy() - 15., q.w - 48., 30.);
    for t in [0.045, 0.5, 0.955] {
        ui.c.circle(s.x + s.w * t, s.cy() + 8.5, 1., th.text.a(0.32))
    }
    // the middle holds on to the knob a little
    if ui.slider(hid("glass", 0), s, v) && (*v - 0.5).abs() < 0.02 {
        *v = 0.5
    }
}
/// The small colored tile behind a page's symbol, in the style the app icons have.
fn side_tile(ui: &mut Ui, t: R, c: Col) {
    let (th, st) = (ui.cx.th.clone(), ui.cx.cfg.icon_style);
    let k = t.w * 0.25;
    let dark = th.icon_shade.unwrap_or(th.dark);
    let (a, b) = match st {
        IconStyle::Dark => (rgb(0x2c2c2f), rgb(0x141416)),
        IconStyle::Clear if dark => (rgb(0x46474b), rgb(0x2c2d30)),
        IconStyle::Clear => (rgb(0xa9adb5), rgb(0x8c9098)),
        IconStyle::Tinted if dark => (th.icon_tint.mix(rgb(0x2a2a2e), 0.72), th.icon_tint.mix(rgb(0x141416), 0.80)),
        IconStyle::Tinted => (th.icon_tint.mix(Col::WHITE, 0.14), th.icon_tint),
        _ => (c.mix(Col::WHITE, 0.22), c),
    };
    // a small shadow lifts it off the list, a little stronger below
    ui.c.shadow(t, k, 2.4, 0.7, Col::BLACK.a(if th.dark { 0.42 } else { 0.30 }));
    ui.c.rr_grad(t, k, a, b, false);
    ui.c.stroke(t.inset(0.25), k - 0.25, 0.5, if th.fam == Fam::Mac { Col::WHITE.a(0.16) } else { Col::BLACK.a(0.10) });
}
impl Settings {
    pub fn size(th: &crate::theme::Theme) -> (f32, f32) {
        if th.prefs_grid {
            return Self::grid_size(th);
        }
        match th.fam {
            // the real windows' sizes
            Fam::Mac if th.gate() => (715., 800.),
            Fam::Mac if th.liquid => (723., 625.),
            Fam::Mac => (715., 625.),
            Fam::Win10 => (1000., 680.),
            Fam::Win7 => (900., 600.),
            Fam::Plasma => (940., 640.),
            Fam::Gnome => (900., 640.),
        }
    }
    pub fn new(p: &str) -> Settings {
        let mut s = Settings { pane: pane("Appearance"), seen: false, screen: 0, sizes: false, more: false, card: 0, join: Default::default(), looked: 0, weighed: false, dr: Default::default(), search: String::new(), back: vec![], fwd: vec![], home: p.is_empty(), searching: false, town: String::new(), open: 0, mixing: None, key: String::new(), asked: false, wipe: false, turning: None, mode: None, typed: Default::default(), back_days: 0, acc: super::account::Account::new(false), me: Default::default() };
        s.show(p);
        s.back.clear();
        s
    }
    /// Opens the sheet of Displays, for pictures.
    pub fn sheet(&mut self) {
        self.card = std::env::var("SS_MORE").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
        if self.card == 7 { self.join = crate::wifi::Join { name: "Cafe Luna".into(), kind: "WPA2 Personal".into(), ..Default::default() } }
        self.more = true
    }
    /// Opens something on the page, for pictures.
    pub fn open_one(&mut self, n: usize) { self.mode = Some(n) }
    pub fn turn_to(&mut self, m: Mode, t: f32) { self.turning = Some((m, -t)) }
    /// Fills the search field, for pictures.
    pub fn type_in(&mut self, q: &str) {
        self.search = q.into()
    }
    pub fn show(&mut self, p: &str) {
        // a style's own name leads to its options
        let p = if Look::ALL.iter().any(|l| l.name() == p) { "Themes" } else { p };
        if let Some(i) = PANES.iter().position(|x| x.0 == p) {
            self.home = false;
            self.to(i)
        }
    }
    fn to(&mut self, i: usize) {
        self.seen = false;
        if i != self.pane {
            self.back.push(self.pane);
            self.fwd.clear();
            self.pane = i
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        if th.fam != Fam::Mac {
            return self.draw_other(ui, w, h);
        }
        if th.prefs_grid {
            return self.draw_grid(ui, w, h);
        }
        self.back.retain(|p| *p != usize::MAX);
        self.fwd.retain(|p| *p != usize::MAX);
        // under a sheet nothing notices the pointer
        let real = ui.i;
        static CALM: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
        if self.more { ui.i = CALM.get_or_init(|| Input { focused: true, ..Default::default() }) }
        let own = ui.cx.cfg.tweak.colors.contains_key("window") || ui.cx.cfg.mod_tweak.colors.contains_key("window");
        let q = window::begin(ui, w, h, ui.i.focused, if own { th.win } else { th.pane });
        let sw_ = th.side_w;
        let bar = th.toolbar_h;
        // ---- content
        // in the glass looks the page runs on beneath the title, and nothing down there notices the pointer
        let lap = if th.liquid { bar } else { 0. };
        let v = r(q.x + sw_, q.y + bar - lap, q.w - sw_, q.h - bar + lap);
        let id = hid("setc", self.pane);
        let known = ui.m.anim.get(&hid("seth", self.pane)).copied().unwrap_or(v.h - lap) + lap;
        let top = ui.i;
        if lap > 0. && ui.i.mouse.1 < q.y + 49. && ui.m.active == 0 { ui.i = CALM.get_or_init(|| Input { focused: true, ..Default::default() }) }
        let off = ui.scroll_begin(id, v, known);
        let mut f = Form { x: v.x + 20., w: v.w - 40., y: v.y + lap - off, top: v.y + lap - off };
        self.pane_body(ui, &mut f);
        let total = f.y + off - v.y - lap + 10.;
        ui.m.anim.insert(hid("seth", self.pane), total);
        ui.scroll_end(id, v, known);
        ui.i = top;
        if lap > 0. && off > 0.5 {
            // what passes under the title pales, and a fine line marks where it goes
            let k = (off / 14.).min(1.);
            let base = if own { th.win } else { th.pane };
            ui.c.mist(r(v.x, v.y, v.w, 49.), 5. * k);
            ui.c.rr_grad(r(v.x, v.y, v.w, 49.), 0., base.a(0.95 * k), base.a(0.80 * k), false);
            ui.c.rect(r(v.x, v.y + 49., v.w, 0.6), th.text.a(0.13 * k))
        }
        // ---- title bar
        let cy = q.y + th.light_y;
        let (_, rr) = ui.button_room(false);
        // measured from the middle of each arrow
        let (a, z) = (q.x + sw_ + if th.liquid { 26. } else { 28. }, q.x + sw_ + if th.liquid { 63. } else { 64. });
        let bx = q.x + sw_ + if th.liquid { 9. } else { 4. };
        let hit = if th.liquid { window::pair(ui, q.x + sw_ + 8., cy, "set", !self.back.is_empty(), !self.fwd.is_empty()) } else {
            let b = ui.tool(hid("sb", 0), R::center(a, cy, 32., 30.), "chevron-left", false, self.back.is_empty()).clicked;
            let f = ui.tool(hid("sf", 0), R::center(z, cy, 32., 30.), "chevron-right", false, self.fwd.is_empty()).clicked;
            if b { Some(false) } else { f.then_some(true) }
        };
        match hit {
            Some(false) => if let Some(p) = self.back.pop() { self.fwd.push(self.pane); self.pane = p },
            Some(true) => if let Some(p) = self.fwd.pop() { self.back.push(self.pane); self.pane = p },
            None => {}
        }
        ui.c.text(r(bx + 84., cy - 14., 300., 28.), if th.gate() && PANES[self.pane].0 == "General" { "Simple Settings" } else { title_of(&th, PANES[self.pane].0) }, F(15., SEMI), th.text.a(if ui.faint { 0.34 } else { 0.92 }), Al::L);
        // ---- sidebar
        let p = sidebar(ui, q, sw_);
        let mut y = q.y + if th.liquid { 61. } else { 53. };
        let sf = r(p.x + th.side_in, y, p.w - 2. * th.side_in, if th.liquid { 29. } else { 28. });
        let gate = th.gate();
        if !gate {
        ui.c.rr(sf, th.side_search_r, th.ctl);
        if th.sidebar != crate::theme::Sidebar::Floating {
            ui.c.stroke(sf, th.side_search_r, 0.7, th.text.a(0.07));
        }
        ui.c.sym_w("search", sf.x + 15., sf.cy(), 13.5, th.text2, 2.5);
        ui.field(hid("setq", 0), r(sf.x + 20., sf.y, sf.w - 26., sf.h), &mut self.search, "Search", F(13., REG), true);
        }
        // everything under the search field moves, and goes away beneath it
        let sid = hid("sets", 0);
        let (whole, under) = (r(p.x, sf.cy(), p.w, p.bottom() - sf.cy() - 1.), ui.i);
        let long = ui.m.anim.get(&hid("setsh", 0)).copied().unwrap_or(whole.h);
        let mut gone = 0.;
        if gate {
            gone = ui.scroll_begin(sid, whole, long);
            y -= gone;
            if sf.has(ui.i.mouse) { ui.i = CALM.get_or_init(|| Input { focused: true, ..Default::default() }) }
        }
        y += if th.liquid { 37. } else { 36.5 };
        let user = r(p.x + th.side_in, y, p.w - 2. * th.side_in, 46.);
        let on = self.pane == pane("Simple Account");
        if on {
            ui.c.rr(user, th.side_sel_r.max(6.), th.accent)
        }
        super::account::Account::badge(ui, user, on);
        if ui.click(hid("acct", 0), user).clicked {
            self.search.clear();
            self.to(pane("Simple Account"))
        }
        y += 46. + th.side_gap;
        if th.gate() && ui.cx.sys.update.state == UpState::Available && self.search.is_empty() {
            // a new version waits
            let b = r(p.x + th.side_in, y - 4., p.w - 2. * th.side_in, 28.);
            let k = ui.click(hid("set-new", 0), b);
            if k.hover { ui.c.rr(b, th.side_sel_r, th.text.a(0.05)) }
            ui.c.text(r(b.x + 7., b.y, b.w - 34., b.h), "Software Update Available", F(12.8, MED), th.text, Al::L);
            ui.c.circle(b.right() - 13., b.cy(), 8.6, rgb(0xff1f2d));
            ui.c.text(R::center(b.right() - 13., b.cy(), 18., 18.), "1", F(11., SEMI), Col::WHITE, Al::C);
            if k.clicked { self.to(pane("Software Update")) }
            y += 28. + th.side_gap * 0.6
        }
        let lv = r(p.x, y, p.w, p.bottom() - y - 4.);
        let sq = self.search.to_lowercase();
        let rows: Vec<usize> = (0..PANES.len()).filter(|i| !(crate::plat::mac() && PANES[*i].0 == "Security")).filter(|i| if sq.is_empty() { general::parent(PANES[*i].0).is_none() && PANES[*i].0 != "Simple Account" } else { PANES[*i].0.to_lowercase().contains(&sq) || crate::tongue::tr(PANES[*i].0).to_lowercase().contains(&sq) }).collect();
        let here = general::parent(PANES[self.pane].0).filter(|_| sq.is_empty()).map_or(self.pane, pane);
        // Ventura and Sonoma had another order than the ones after them
        let early = sq.is_empty() && matches!(th.look, Look::Ventura | Look::Sonoma);
        let mut rows = rows;
        if early {
            const FIRST: [&str; 18] = ["Wi-Fi", "Bluetooth", "Network", "Notifications", "Sound", "Focus", "General", "Appearance", "Themes", "Customize", "Mods", "Control Center", "Privacy & Security", "Desktop & Dock", "Displays", "Wallpaper", "Widgets", "Battery"];
            rows.sort_by_key(|i| FIRST.iter().position(|n| *n == PANES[*i].0).unwrap_or(FIRST.len()));
        }
        let gap = |i: usize| if sq.is_empty() && (matches!(PANES[i].0, "General" | "Themes" | "Notifications" | "Privacy & Security" | "Simple Drive") || early && PANES[i].0 == "Desktop & Dock") { th.side_gap } else { 0. };
        let tot = rows.iter().map(|i| th.side_row + gap(*i)).sum::<f32>() + 10.;
        let mut y = if gate { y } else { lv.y - ui.scroll_begin(sid, lv, tot) };
        for i in rows {
            y += gap(i);
            let b = r(p.x + th.side_in, y, p.w - 2. * th.side_in, th.side_row);
            y += th.side_row;
            let on = i == here && PANES[self.pane].0 != "Simple Account";
            if on {
                // light shines through the older ones
                ui.c.rr(b, th.side_sel_r, if th.liquid { if ui.faint { th.text.a(if th.dark { 0.12 } else { 0.065 }) } else { th.accent } } else { th.accent.mix(rgb(0xffc8e7), if th.dark { 0. } else { 0.33 }) })
            }
            let (n, s, c) = PANES[i];
            let t = R::center(b.x + 6. + th.side_icon / 2., b.cy(), th.side_icon, th.side_icon);
            side_tile(ui, t, rgb(c));
            match solid(n).filter(|_| th.gate()) {
                Some(d) => for (y, k) in [(0.6, Col::BLACK.a(0.12)), (0., Col::WHITE)] { ui.c.sym_w(d, t.cx(), t.cy() + y, if s == "wifi" { 15. } else { 16. }, k, 2.) },
                None if s == "wifi" => super::menubar::wifi(ui.c, t.cx(), t.cy() + 3.8, 0.70, 3, Col::WHITE),
                None => ui.c.sym_w(s, t.cx(), t.cy(), 14., Col::WHITE, 2.2),
            }
            ui.c.text(r(b.x + 11. + th.side_icon, b.y, b.w - 34., b.h), title_of(&th, n), F(13., if on && th.gate() { BOLD } else if th.liquid { MED } else { REG }), if ui.faint { th.text.a(if on { 0.58 } else { 0.5 }) } else if on { Col::WHITE } else { th.text }, Al::L);
            if ui.click(hid(n, 70), b).clicked {
                self.to(i)
            }
        }
        if gate {
            ui.m.anim.insert(hid("setsh", 0), y + gone - whole.y + 10.);
            ui.i = under;
            ui.scroll_end(sid, whole, long);
            // only an outline, until something passes under it
            let k = (gone / 12.).min(1.);
            let over = if ui.faint { if th.dark { rgb(0x353637) } else { rgb(0xe3e3e3) } } else if th.dark { rgb(0x4b4d4f) } else { rgb(0xfcfcfc) };
            ui.c.rr(sf, sf.h / 2., over.a(if ui.faint { 1. } else { k }));
            if !ui.faint { ui.c.rr(sf, sf.h / 2., Col::WHITE.a(if th.dark { 0.05 } else { 0.35 })) }
            ui.c.stroke(sf, sf.h / 2., 0.8, th.text.a(0.13 + 0.08 * k));
            ui.c.sym_w("search", sf.x + 15., sf.cy(), 13.5, th.text2, 2.5);
            ui.field(hid("setq", 0), r(sf.x + 20., sf.y, sf.w - 26., sf.h), &mut self.search, "Search", F(13., REG), true);
        } else {
            ui.scroll_end(sid, lv, tot)
        }
        let (lx, ly) = lights_at(&th);
        let _ = lx;
        let mut out = ui.buttons(q, q.y + if rr > 0. { if th.fam == Fam::Gnome { 26. } else { 16. } } else { ly }, ui.i.focused, th.fam == Fam::Mac);
        ui.i = real;
        if self.more {
            out = 0;
            match self.card {
                1 | 6 => self.renew_card(ui, q),
                2 | 3 => self.renew_how(ui, q),
                4 => self.wifi_more(ui, q),
                5 => self.wifi_card(ui, q),
                7 => self.wifi_join(ui, q),
                _ => self.advanced(ui, q),
            }
        }
        window::end(ui, q);
        if self.more { return 0 }
        if out == 3 {
            out = 0 // fixed-size window
        }
        if ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, 48.).has(ui.i.mouse) {
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.key(Key::Cmd('w')) {
            out = 1
        }
        out
    }
    /// Options that only exist in the current style.
    fn style_options(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        self.style_options_as(ui, f, c, &th, &th)
    }
    /// The options of the desktop `th`, drawn the way `with` looks.
    fn style_options_as(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config, th: &crate::theme::Theme, with: &crate::theme::Theme) {
        ui.cx.th = with.clone();
        let pct = |ui: &mut Ui, id: &str, g: R, v: &mut f32| ui.slider(hid(id, 0), r(g.right() - 220., g.y, 220., g.h), v);
        if th.fam.panel() {
            use crate::config::{PanelHide::*, PanelPos::*};
            let n = if matches!(th.fam, Fam::Plasma) { "Panel" } else { "Taskbar" };
            f.head(ui, n);
            let g = f.group(ui, if c.panel_pos == Set { &[46., 54., 46., 46.][..] } else { &[46., 46., 46.] });
            lab(ui, g[0], "Where it is", "At an edge, or wherever you like, over the windows");
            let w = 210.;
            if let Some(i) = ui.segmented(hid("ppos", 0), r(g[0].right() - w, g[0].cy() - 12., w, 24.), &["Bottom", "Top", "Set"], [Bottom, Top, Set].iter().position(|p| *p == c.panel_pos).unwrap_or(0), false) {
                c.panel_pos = [Bottom, Top, Set][i]
            }
            if c.panel_pos == Set {
                lab(ui, g[1], "Height on the screen", "From the top to the bottom");
                pct(ui, "ppat", g[1], &mut c.panel_at);
            }
            let k = g.len() - 2;
            lab(ui, g[k], "Hide it", "Move the pointer to its edge to bring it back");
            let w = 250.;
            if let Some(i) = ui.segmented(hid("phide", 0), r(g[k].right() - w, g[k].cy() - 12., w, 24.), &["Never", "Full windows", "Always"], [Never, Filled, Always].iter().position(|p| *p == c.panel_hide).unwrap_or(0), false) {
                c.panel_hide = [Never, Filled, Always][i]
            }
            c.pause_in_games = sw(ui, g[k + 1], "Hide for full-screen apps", "Games, videos and presentations get the whole screen", c.pause_in_games);
        }
        match th.fam {
            Fam::Mac => {
                f.head(ui, &format!("{} options", th.look.name()));
                let n = if c.look.built_in() { vec![54., 38.] } else { vec![38.] };
                let g = f.group(ui, &n);
                if n.len() == 2 {
                    lab(ui, g[0], "Liquid Glass tint", "");
                    pct(ui, "glass2", g[0], &mut c.glass);
                }
                let g = *g.last().unwrap();
                c.menubar_background = sw(ui, g, "Show menu bar background", "", c.menubar_background);
            }
            Fam::Plasma if th.cin => {
                f.head(ui, "Cinnamon panel");
                let g = f.group(ui, &[54., 38., 38.]);
                lab(ui, g[0], "Panel height", "");
                let mut v = (c.cin_height - 32.) / 32.;
                if pct(ui, "cih", g[0], &mut v) {
                    c.cin_height = (32. + v * 32.).round()
                }
                c.cin_labels = sw(ui, g[1], "Show window titles in the window list", "", c.cin_labels);
                c.clock_date = sw(ui, g[2], "Show the date beside the clock", "", c.clock_date);
            }
            Fam::Plasma if th.mate => {
                f.head(ui, "MATE panels");
                let g = f.group(ui, &[46., 38., 38.]);
                c.mate_bottom = sw(ui, g[0], "Bottom panel", "The window list and workspaces", c.mate_bottom);
                c.clock_date = sw(ui, g[1], "Show the date beside the clock", "", c.clock_date);
                c.clock_seconds = sw(ui, g[2], "Show seconds", "", c.clock_seconds);
            }
            Fam::Plasma => {
                f.head(ui, "Plasma panel");
                let g = f.group(ui, &[38., 54., 54., 38., 38.]);
                c.plasma_floating = sw(ui, g[0], "Floating panel", "", c.plasma_floating);
                lab(ui, g[1], "Panel height", "");
                let mut v = (c.plasma_height - 34.) / 30.;
                if pct(ui, "plh", g[1], &mut v) {
                    c.plasma_height = (34. + v * 30.).round()
                }
                lab(ui, g[2], "Opacity", "");
                let mut v = (c.plasma_opacity - 0.3) / 0.7;
                if pct(ui, "plo", g[2], &mut v) {
                    c.plasma_opacity = 0.3 + v * 0.7
                }
                c.plasma_labels = sw(ui, g[3], "Show window titles in the task manager", "", c.plasma_labels);
                c.clock_date = sw(ui, g[4], "Show date under the clock", "", c.clock_date);
            }
            Fam::Gnome => {
                f.head(ui, "GNOME options");
                let g = f.group(ui, &[46., 38., 46., 38.]);
                c.gnome_dash = sw(ui, g[0], "Always show the dash", "Otherwise it appears in the overview", c.gnome_dash);
                c.gnome_buttons = sw(ui, g[1], "Minimize and maximize buttons", "", c.gnome_buttons);
                c.gnome_hot_corner = sw(ui, g[2], "Hot corner", "Touch the top-left corner to open the overview", c.gnome_hot_corner);
                c.gnome_center_clock = sw(ui, g[3], "Center the clock", "", c.gnome_center_clock);
            }
            Fam::Win10 if th.stock => {}
            Fam::Win10 => {
                f.head(ui, if th.eleven { "Windows 11 taskbar" } else { "Windows 10 taskbar" });
                if th.eleven {
                    let g = f.group(ui, &[40.; 3]);
                    c.w10_search = sw(ui, g[0], "Search box", "", c.w10_search);
                    c.w10_transparent = sw(ui, g[1], "Transparency effects", "", c.w10_transparent);
                    c.clock_date = sw(ui, g[2], "Show date under the clock", "", c.clock_date);
                    return;
                }
                let g = f.group(ui, &[40.; 5]);
                c.w10_search = sw(ui, g[0], "Search box", "", c.w10_search);
                c.w10_transparent = sw(ui, g[1], "Transparency effects", "", c.w10_transparent);
                c.w10_accent_bar = sw(ui, g[2], "Accent color on taskbar and Start", "", c.w10_accent_bar);
                c.w10_labels = sw(ui, g[3], "Show labels on open windows", "", c.w10_labels);
                c.clock_date = sw(ui, g[4], "Show date under the clock", "", c.clock_date);
            }
            Fam::Win7 => {
                f.head(ui, "Aero glass");
                let g = f.group(ui, &[58., 54., 38., 38., 38.]);
                lab(ui, g[0], "Window color", "");
                for (i, a) in crate::theme::AERO.iter().enumerate() {
                    let b = r(g[0].right() - (8 - i) as f32 * 33. + 5., g[0].cy() - 14., 28., 28.);
                    ui.c.rr_grad(b, 3., rgb(a.1).mix(Col::WHITE, 0.45), rgb(a.1), false);
                    ui.c.stroke(b, 3., if c.w7_glass == i { 2.4 } else { 1. }, if c.w7_glass == i { th.text } else { Col::BLACK.a(0.35) });
                    if ui.click(hid(a.0, 45), b).clicked {
                        c.w7_glass = i
                    }
                }
                lab(ui, g[1], "Color intensity", "");
                pct(ui, "w7s", g[1], &mut c.w7_strength);
                c.w7_labels = sw(ui, g[2], "Show labels on open windows", "", c.w7_labels);
                c.w7_small = sw(ui, g[3], "Use small icons", "", c.w7_small);
                c.clock_date = sw(ui, g[4], "Show date under the clock", "", c.clock_date);
            }
        }
    }
    /// The bar along the top and the Dynamic Island, on the Control Center and Plugins pages.
    pub(super) fn top(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        use super::island::Island;
        let mac = c.look.fam() == Fam::Mac;
        let bar = c.finder_bar.unwrap_or(ui.cx.th.bar_h > 0.);
        let on = Island::on(c);
        let g = f.group(ui, &[46., 46., 46.]);
        // only a choice that differs from the look's own is kept, so changing looks still does the usual thing
        let b = sw(ui, g[0], "Finder Bar", "Menus, status icons and the clock along the top", bar);
        if b != bar {
            c.finder_bar = if b == (mac || c.look.fam() == Fam::Gnome || c.look == Look::Mate) { None } else { Some(b) }
        }
        let i = sw(ui, g[1], "Dynamic Island", "What's playing, with skip and a timeline you can drag", on);
        if i != on {
            c.island = if i == mac { None } else { Some(i) }
        }
        lab(ui, g[2], "Island style", "Floating, or hanging from the edge like a notch");
        if let Some(k) = ui.segmented(hid("islandstyle", 0), r(g[2].right() - 150., g[2].cy() - 12., 150., 24.), &["Island", "Notch"], c.island_notch as usize, false) {
            c.island_notch = k == 1
        }
    }
    fn plugins(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Plugins are small scripts made by the community. They run in a sandbox: no files, no network and no other programs, beyond what each one lists here.");
        let list = ui.cx.sys.plugins.clone();
        f.head(ui, "From SimpleOS");
        self.top(ui, f, c);
        f.head(ui, "Installed");
        if list.is_empty() {
            let g = f.group(ui, &[44.])[0];
            lab(ui, g, "No plugins yet", "");
        }
        for p in &list {
            let d = wrap(&p.description, F(12., REG), f.w - 150., 2);
            let extra = p.error.is_some() as u8 as f32 * 17.;
            let g = f.group(ui, &[60. + d.len() as f32 * 16. + extra])[0];
            let t = r(g.x, g.y + 13., 36., 36.);
            ui.c.rr_grad(t, 9f32.min(th.ctl_r), rgb(0xffb84a), rgb(0xf0802a), false);
            ui.c.sym_w(if p.icon.is_empty() { "puzzle" } else { &p.icon }, t.cx(), t.cy(), 21., Col::WHITE, 2.);
            ui.c.text(r(g.x + 48., g.y + 10., g.w - 110., 18.), &p.name, F(13.5, SEMI), th.text, Al::L);
            for (i, l) in d.iter().enumerate() {
                ui.c.text(r(g.x + 48., g.y + 29. + i as f32 * 16., g.w - 110., 16.), l, F(12., REG), th.text2, Al::L);
            }
            let y = g.y + 31. + d.len() as f32 * 16.;
            let by = if p.author.is_empty() { p.version.clone() } else { format!("{}  ·  {}", p.author, p.version) };
            let bw = ui.c.text(r(g.x + 48., y, 260., 16.), &by, F(11., REG), th.text3.a(1.3), Al::L);
            let rm = r(g.x + 60. + bw, y, 50., 16.);
            let resp = ui.click(hid(&p.id, 46), rm);
            ui.c.text(rm, "Remove", F(11., MED), th.accent.a(if resp.hover { 1. } else { 0.85 }), Al::L);
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::Alert(format!("Remove “{}”?", p.name), "Its files go to the Recycle Bin.".into(), "Remove".into(), Box::new(Cmd::PluginRemove(p.id.clone())))))
            }
            if let Some(e) = &p.error {
                ui.c.text(r(g.x + 48., y + 17., g.w - 60., 16.), e, F(11.5, REG), rgb(0xe8503a), Al::L);
            }
            let on = c.plugins.contains(&p.id);
            if ui.toggle(hid(&p.id, 47), g.right(), g.cy(), on) {
                if on {
                    c.plugins.retain(|x| x != &p.id)
                } else {
                    // say what it may do before it runs
                    ui.cx.send(Cmd::Show(Popup::Alert(format!("Turn on “{}”?", p.name), crate::plugins::describe(p), "Turn On".into(), Box::new(Cmd::PluginAct(p.id.clone(), "\0enable".into())))))
                }
            }
        }
        if !crate::plat::mac() {
            f.head(ui, "Fun");
            let g = f.group(ui, if c.wobbly { &[46., 46.] } else { &[46.] });
            c.wobbly = sw(ui, g[0], "Wobbly windows", if c.lite { "Lite mode keeps them stiff" } else { "Windows bend like jelly while you drag them" }, c.wobbly);
            // the second row appears on the next frame, not in the one that switched it on
            if let Some(g) = g.get(1) {
                lab(ui, *g, "How wobbly", "");
                ui.slider(hid("wobble", 0), r(g.right() - 220., g.y, 220., 46.), &mut c.wobble);
            }
        }
        f.head(ui, "Add plugins");
        let g = f.group(ui, &[46., 46., 46., 46., 40.]);
        if act(ui, g[2], "Make your own", "Creates a small working plugin and shows its folder", "New Plugin") {
            ui.cx.send(Cmd::PluginNew)
        }
        if act(ui, g[3], "Documentation", "Learn how plugins work, with examples to copy", "Read") {
            ui.cx.send(Cmd::Docs("plugins".into()))
        }
        lab(ui, g[0], "Install from a file", "Choose a plugin .zip someone has shared");
        if ui.button(hid("pinst", 0), r(g[0].right() - 92., g[0].cy() - 12., 92., 24.), "Choose…", false) {
            ui.cx.send(Cmd::PluginInstall)
        }
        lab(ui, g[1], "Plugins folder", "Edit the examples or drop in your own");
        if ui.button(hid("pdir", 0), r(g[1].right() - 92., g[1].cy() - 12., 92., 24.), "Open", false) {
            ui.cx.send(Cmd::PluginFolder)
        }
        lab(ui, g[4], "Reload all plugins", "");
        if ui.button(hid("prel", 0), r(g[4].right() - 92., g[4].cy() - 12., 92., 24.), "Reload", false) {
            ui.cx.send(Cmd::PluginReload)
        }
    }
    /// Every measurement and color the shell draws with.
    fn customize(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        use crate::tweak::*;
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Change how any look is drawn. Your changes sit on top of the theme and any mods, and you can go back at any time.");
        // what the look would be without the person's changes
        let base = crate::theme::Theme::new(&Config { tweak: Default::default(), ..c.clone() });
        let rows: Vec<_> = NUMBERS.iter().filter(|n| base.number(n.0).is_some()).collect();
        f.head(ui, "Shape and glass");
        let g = f.group(ui, &vec![40.; rows.len()]);
        for (q, n) in g.iter().zip(rows) {
            let set = c.tweak.numbers.get(n.0).copied();
            let v = set.unwrap_or_else(|| base.number(n.0).unwrap()).clamp(n.2, n.3);
            lab(ui, *q, n.1, "");
            let sx = if th.fam == Fam::Plasma { q.x + q.w * COL + 12. } else { q.x + q.w * 0.46 };
            let s = r(sx, q.cy() - 12., (q.right() - 84. - sx).max(60.), 24.);
            let mut k = (v - n.2) / (n.3 - n.2);
            if ui.slider(hid(n.0, 80), s, &mut k) {
                c.tweak.numbers.insert(n.0.into(), n.2 + k * (n.3 - n.2));
            }
            let t = if n.3 <= 3. { format!("{:.0}%", v * 100.) } else { format!("{v:.0}") };
            ui.c.text(r(q.right() - 78., q.y, 48., q.h), &t, F(12., REG), th.text2, Al::Rt);
            if set.is_some() && undo(ui, n.0, q) {
                c.tweak.numbers.remove(n.0);
            }
        }
        let (apps, land) = (super::terminal::colors(ui), super::maps::colors(ui));
        for (title, list) in [("Colors", COLORS), ("Terminal and Maps", APP_COLORS)] {
        f.head(ui, title);
        let mut hs = vec![];
        for x in list {
            hs.push(40.);
            if self.mixing.map_or(false, |m| m.0 == x.0) {
                hs.push(112.)
            }
        }
        let g = f.group(ui, &hs);
        let mut k = 0;
        for x in list {
            let q = g[k];
            k += 1;
            let set = c.tweak.colors.get(x.0).copied();
            let now = set.map(|c| Col(c[0], c[1], c[2], c[3])).unwrap_or_else(|| apps.iter().chain(&land).find(|a| a.0 == x.0).map_or_else(|| base.color(x.0), |a| a.1));
            lab(ui, q, x.1, "");
            let b = r(q.right() - 70., q.cy() - 11., 40., 22.);
            ui.c.rr(b, th.ctl_r.min(6.), now.a(1.));
            ui.c.stroke(b, th.ctl_r.min(6.), 1., th.text.a(0.25));
            ui.c.text(r(b.x - 110., q.y, 100., q.h), &to_hex([now.0, now.1, now.2, 255]), F(12., REG), th.text2, Al::Rt);
            let open = self.mixing.filter(|m| m.0 == x.0);
            if set.is_some() && undo(ui, x.0, &q) {
                c.tweak.colors.remove(x.0);
                self.mixing = None
            } else if ui.click(hid(x.0, 82), b.inset(-3.)).clicked {
                self.mixing = if open.is_some() { None } else { Some((x.0, to_hsv(now))) }
            }
            if let Some((_, mut v)) = open {
                let q = g[k];
                k += 1;
                let mut ch = false;
                for (i, n) in ["Hue", "Strength", "Brightness"].iter().enumerate() {
                    let y = q.y + 6. + i as f32 * 33.;
                    ui.c.text(r(q.x + 8., y, 90., 30.), n, F(12., REG), th.text2, Al::L);
                    let s = r(q.x + 100., y + 3., q.w - 140., 24.);
                    // a ribbon showing where the slider leads
                    let steps = 24;
                    for j in 0..steps {
                        let mut u = v;
                        u[i] = j as f32 / (steps - 1) as f32;
                        ui.c.rect(r(s.x + j as f32 * s.w / steps as f32, s.bottom() + 1., s.w / steps as f32 + 0.5, 4.), from_hsv(u))
                    }
                    ch |= ui.slider(hid(n, 83), s, &mut v[i]);
                }
                if ch {
                    self.mixing = Some((x.0, v));
                    let n = from_hsv(v);
                    c.tweak.colors.insert(x.0.into(), [n.0, n.1, n.2, 255]);
                }
            }
        }
        }
        let g = f.group(ui, &[46., 46., 46.]);
        if act(ui, g[0], "Save as a theme mod", "Makes a folder you can zip and share", "Save…") {
            ui.cx.send(Cmd::ModNew(true))
        }
        if act(ui, g[1], "Documentation", "What each setting does", "Read") {
            ui.cx.send(Cmd::Docs("themes".into()))
        }
        if act(ui, g[2], "Undo all changes", "Back to the theme as it comes", "Reset") {
            c.tweak = Default::default();
            self.mixing = None
        }
    }
    fn mods(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Mods restyle the taskbar or Dock, the lock screen and the whole theme. They can only draw: they never see your name, your files, your windows or what you type, and can't reach the internet.");
        let list = ui.cx.mods.list.clone();
        f.head(ui, "Installed");
        if list.is_empty() {
            let g = f.group(ui, &[44.])[0];
            lab(ui, g, "No mods yet", "");
        }
        for p in &list {
            let d = wrap(&p.description, F(12., REG), f.w - 150., 2);
            let e = p.error.as_ref().map(|e| wrap(e, F(11.5, REG), f.w - 80., 3)).unwrap_or_default();
            let g = f.group(ui, &[78. + (d.len() + e.len()) as f32 * 16.])[0];
            let t = r(g.x, g.y + 13., 36., 36.);
            ui.c.rr_grad(t, 9f32.min(th.ctl_r), rgb(0x8b7cf8), rgb(0x4b3fd0), false);
            ui.c.sym_w(if p.bar.is_some() { "dock" } else if p.lock { "lock" } else { "palette" }, t.cx(), t.cy(), 21., Col::WHITE, 2.);
            ui.c.text(r(g.x + 48., g.y + 10., g.w - 110., 18.), &p.name, F(13.5, SEMI), th.text, Al::L);
            for (i, l) in d.iter().enumerate() {
                ui.c.text(r(g.x + 48., g.y + 29. + i as f32 * 16., g.w - 110., 16.), l, F(12., REG), th.text2, Al::L);
            }
            let y = g.y + 31. + d.len() as f32 * 16.;
            ui.c.text(r(g.x + 48., y, g.w - 110., 16.), &p.parts(), F(11., MED), th.text2, Al::L);
            let y = y + 17.;
            let by = if p.author.is_empty() { p.version.clone() } else { format!("{}  ·  {}", p.author, p.version) };
            let bw = ui.c.text(r(g.x + 48., y, 260., 16.), &by, F(11., REG), th.text3.a(1.3), Al::L);
            let rm = r(g.x + 60. + bw, y, 50., 16.);
            let resp = ui.click(hid(&p.id, 86), rm);
            ui.c.text(rm, "Remove", F(11., MED), th.accent.a(if resp.hover { 1. } else { 0.85 }), Al::L);
            if resp.clicked {
                ui.cx.send(Cmd::Show(Popup::Alert(format!("Remove “{}”?", p.name), format!("Its files go to the {}.", th.app_name("trash")), "Remove".into(), Box::new(Cmd::ModRemove(p.id.clone())))))
            }
            for (i, l) in e.iter().enumerate() {
                ui.c.text(r(g.x + 48., y + 17. + i as f32 * 16., g.w - 60., 16.), l, F(11.5, REG), rgb(0xe8503a), Al::L);
            }
            let on = c.mods.contains(&p.id);
            if ui.toggle(hid(&p.id, 87), g.right(), g.y + 32., on) {
                c.mods.retain(|x| x != &p.id);
                if !on {
                    // switched on last, so it wins over the others
                    c.mods.push(p.id.clone())
                }
            }
        }
        if list.iter().filter(|p| c.mods.contains(&p.id) && p.bar.is_some()).count() > 1 {
            let g = f.group(ui, &[40.])[0];
            lab(ui, g, "Two mods draw a taskbar. The one you turned on last is used.", "");
        }
        f.head(ui, "Add mods");
        let g = f.group(ui, &[46., 46., 46., 46., 46.]);
        if act(ui, g[0], "Install from a file", "Choose a mod .zip someone has shared", "Choose…") {
            ui.cx.send(Cmd::ModInstall)
        }
        if act(ui, g[1], "Make your own", "Creates a working taskbar and lock screen to change", "New Mod") {
            ui.cx.send(Cmd::ModNew(false))
        }
        if act(ui, g[2], "Documentation", "Step-by-step guides and every drawing command", "Read") {
            ui.cx.send(Cmd::Docs("start".into()))
        }
        if act(ui, g[3], "Mods folder", "Edit the examples or drop in your own", "Open") {
            ui.cx.send(Cmd::ModFolder)
        }
        if act(ui, g[4], "Reload all mods", "After editing their files", "Reload") {
            ui.cx.send(Cmd::ModReload)
        }
    }
    fn hero(&self, ui: &mut Ui, f: &mut Form, text: &str) {
        let th = ui.cx.th.clone();
        let (n, s, c) = PANES[self.pane];
        if th.fam != Fam::Mac {
            f.y += ui.c.para(r(f.x, f.y, f.w, 18.), text, F(13., REG), th.text2, 18., 4, if th.fam == Fam::Gnome { Al::C } else { Al::L }) + 14.;
            return;
        }
        let h = 64. + 16. * wrap(text, F(11.5, REG), f.w - 60., 4).len() as f32 + 24.;
        let q = f.group(ui, &[h])[0];
        let t = R::center(q.cx(), q.y + 32., 42., 42.);
        ui.c.rr_grad(t, 10.5, rgb(c).mix(Col::WHITE, 0.20), rgb(c), false);
        if s == "wifi" { super::menubar::wifi(ui.c, t.cx(), t.cy() + 8., 1.4, 3, Col::WHITE) } else { ui.c.sym_w(s, t.cx(), t.cy(), 26., Col::WHITE, 2.) }
        ui.c.text(r(q.x, q.y + 58., q.w, 20.), n, F(15., BOLD), th.text, Al::C);
        ui.c.para(r(q.x + 18., q.y + 78., q.w - 36., 16.), text, F(11.5, REG), th.text2, 16., 4, Al::C);
    }
    fn pane_body(&mut self, ui: &mut Ui, f: &mut Form) {
        if !self.search.is_empty() && self.found(ui, f) {
            return;
        }
        self.page(ui, f);
        // one look at Windows' settings is enough to know which ones it has
        if !ui.cx.sys.perf.read && !std::mem::replace(&mut self.asked, true) {
            ui.cx.send(Cmd::PerfRead)
        }
        self.from_windows(ui, f, PANES[self.pane].0);
        if PANES[self.pane].0 == "Appearance" && ui.cx.th.liquid && !ui.cx.th.prefs_grid { self.looks_end(ui, f) }
        if PANES[self.pane].0 == "Wi-Fi" && ui.cx.th.liquid && !ui.cx.th.prefs_grid { self.wifi_end(ui, f) }
    }
    /// The Dock's settings, laid out as in the version the look comes from.
    fn dock_page(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let old = th.prefs_grid;
        // two sliders side by side, with their ends named under them
        let q = f.group(ui, &[if old { 62. } else { 70. }])[0];
        let half = (q.w - 28.) / 2.;
        let (a, b) = (r(q.x, q.y, half, q.h), r(q.x + half + 28., q.y, half, q.h));
        let small = F(11., REG);
        let ends = |ui: &mut Ui, s: R, y: f32, l: &str, z: &str| {
            if th.liquid { for x in [s.x + 10., s.right() - 10.] { ui.c.circle(x, y - 3.6, 0.9, th.text.a(0.32)) } }
            ui.c.text(r(s.x, y, 90., 14.), l, small, th.text, Al::L);
            ui.c.text(r(s.right() - 90., y, 90., 14.), z, small, th.text, Al::Rt);
        };
        let line = |s: R| r(s.x, q.y + 27., s.w, 20.);
        ui.c.text(r(a.x, a.y + 9., 200., 18.), if old { "Size:" } else { "Size" }, F(13., REG), th.text, Al::L);
        let mut v = (c.dock_size - 32.) / 64.;
        if ui.slider(hid("dsz", 0), line(a), &mut v) {
            c.dock_size = 32. + v * 64.
        }
        ends(ui, a, q.y + 48., "Small", "Large");
        if old {
            let t = r(b.x - 2., b.y + 8., 130., 20.);
            let resp = ui.click(hid("dmago", 0), t);
            ui.check(b.x, b.y + 18., c.dock_mag, resp.held);
            if resp.clicked { c.dock_mag = !c.dock_mag }
            ui.c.text(r(b.x + 20., b.y + 9., 200., 18.), "Magnification:", F(13., REG), th.text, Al::L);
        } else {
            ui.c.text(r(b.x, b.y + 9., 200., 18.), "Magnification", F(13., REG), th.text, Al::L);
        }
        // all the way down means off
        let mut v = if c.dock_mag || old { ((c.dock_mag_size - 48.) / 80. * 0.88 + 0.12).clamp(0.12, 1.) } else { 0. };
        if ui.slider(hid("dmg", 0), line(b), &mut v) {
            if !old { c.dock_mag = v > 0.07 }
            c.dock_mag_size = 48. + ((v - 0.12) / 0.88).max(0.) * 80.
        }
        if old {
            ends(ui, b, q.y + 48., "Min", "Max")
        } else {
            ends(ui, b, q.y + 48., "Off", "Large");
            let x = (b.x + b.w * 0.12 - 4.).max(b.x + measure("Off", small) + 9.);
            ui.c.text(r(x, q.y + 48., 60., 14.), "Small", small, th.text, Al::L);
        }
        let dp = c.dock_pos;
        let name = |p: DockPos| match p { DockPos::Bottom => "Bottom", DockPos::Left => "Left", DockPos::Right => "Right" };
        let gn = c.minimize_effect_genie;
        let how = |ui: &mut Ui, q: R| ui.picker(hid("meff", 0), if old { q.x + q.w * COL + 12. + measure(if gn { "Genie effect" } else { "Scale effect" }, F(13., REG)) + 38. } else { q.right() }, q.cy(), match (gn, old) { (true, true) => "Genie effect", (false, true) => "Scale effect", (true, _) => "Genie Effect", _ => "Scale Effect" }, || vec![
            Item::set("Genie Effect", |c| c.minimize_effect_genie = true).on(gn),
            Item::set("Scale Effect", |c| c.minimize_effect_genie = false).on(!gn),
        ]);
        if old {
            let g = f.group(ui, &[30., 32., 23., 23., 23., 23.]);
            // three round buttons under their names
            ui.c.text(r(g[0].x, g[0].y, g[0].w * COL, g[0].h), "Position on screen:", F(13., REG), th.text, Al::Rt);
            for (i, p) in [DockPos::Left, DockPos::Bottom, DockPos::Right].into_iter().enumerate() {
                let x = g[0].x + g[0].w * COL + 12. + i as f32 * 78.;
                let resp = ui.click(hid(name(p), 41), r(x, g[0].y, 74., g[0].h));
                let k = R::center(x + 8., g[0].cy(), 15., 15.);
                let on = dp == p;
                if th.aqua() || !on {
                    ui.old_face(k, 7.5, on, resp.held, false)
                } else {
                    ui.c.rr_grad(k, 7.5, th.accent.mix(Col::WHITE, 0.3), th.accent.mix(Col::WHITE, 0.05), false)
                }
                if on { ui.c.circle(k.cx(), k.cy(), 2.7, if th.aqua() && !th.dark { rgb(0x0a2034) } else { Col::WHITE }) }
                ui.c.text(r(x + 21., g[0].y, 54., g[0].h), name(p), F(13., REG), th.text, Al::L);
                if resp.clicked { c.dock_pos = p }
            }
            lab(ui, g[1], "Minimize windows using", "");
            how(ui, g[1]);
            c.dock_bounce = sw(ui, g[2], "Animate opening applications", "", c.dock_bounce);
            c.dock_autohide = sw(ui, g[3], "Automatically hide and show the Dock", "", c.dock_autohide);
            c.dock_indicators = sw(ui, g[4], "Show indicators for open applications", "", c.dock_indicators);
            c.dock_recents = sw(ui, g[5], "Show recent applications in Dock", "", c.dock_recents);
            return;
        }
        let g = f.group(ui, &[38., 38.]);
        lab(ui, g[0], if th.liquid { "Dock position on screen" } else { "Position on screen" }, "");
        ui.picker(hid("dpos", 0), g[0].right(), g[0].cy(), name(dp), || vec![
            Item::set("Left", |c| c.dock_pos = DockPos::Left).on(dp == DockPos::Left),
            Item::set("Bottom", |c| c.dock_pos = DockPos::Bottom).on(dp == DockPos::Bottom),
            Item::set("Right", |c| c.dock_pos = DockPos::Right).on(dp == DockPos::Right),
        ]);
        lab(ui, g[1], if th.liquid { "Minimized window animation" } else { "Minimize windows using" }, "");
        how(ui, g[1]);
        let over = th.liquid && th.fam == Fam::Mac && !crate::plat::mac();
        if over { let g = f.group(ui, &[46.]); c.dock_over = sw(ui, g[0], "Windows go under the Dock", "When they fill the screen. Its glass bends what is there", c.dock_over) }
        let g = f.group(ui, &[38.; 4]);
        c.dock_autohide = sw(ui, g[0], "Automatically hide and show the Dock", "", c.dock_autohide);
        c.dock_bounce = sw(ui, g[1], "Animate opening applications", "", c.dock_bounce);
        c.dock_indicators = sw(ui, g[2], "Show indicators for open applications", "", c.dock_indicators);
        c.dock_recents = sw(ui, g[3], "Show suggested and recent apps in Dock", "", c.dock_recents);
        if !crate::plat::mac() {
            let g = f.group(ui, &[46., 46., 46., 46.]);
            c.dock_docs = sw(ui, g[3], "Recent documents in an app's menu", "A right click on its icon lists what it had open lately", c.dock_docs);
            c.dock_peek = sw(ui, g[0], "Show pictures of an app's windows", "While the pointer rests on its icon. A click on the app in front shows them too", c.dock_peek);
            c.dock_fan = sw(ui, g[1], "Fan the pictures out", "One above the other, like cards in a hand, with their names beside them", c.dock_fan);
            c.dock_wheel = sw(ui, g[2], "Change an app's volume with the wheel", "Over its icon, for this app only", c.dock_wheel);
        }
        if th.liquid {
            let g = f.group(ui, &[46., 46.]);
            c.rain = sw(ui, g[0], "Rain and snow on the glass", "When it rains or snows outside. Not on battery or while a game runs", c.rain);
            c.dust = sw(ui, g[1], "Dust on forgotten apps", "After two months without being opened. Rub over an icon to clean it", c.dust)
        }
    }
    fn page(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        let mut c = ui.cx.cfg.clone();
        match PANES[self.pane].0 {
            "Themes" => self.themes(ui, f, &mut c),
            "Plugins" => self.plugins(ui, f, &mut c),
            "Performance" => self.performance(ui, f, &mut c),
            "Wayfarer" => self.wayfarer(ui, f, &mut c),
            "Customize" => self.customize(ui, f, &mut c),
            "Mods" => self.mods(ui, f, &mut c),
            "Simple Account" => self.account(ui, f, &mut c),
            "SimpleCare & Warranty" | "Simple Drop & Continuity" | "AutoFill & Passwords" | "Startup Disk" => self.care(ui, f, &mut c),
            "Personal Information" | "Sign-In & Security" | "Payment & Shipping" | "Family" | "Media & Purchases" | "Sign in with Simple" => self.mine_page(ui, f, &mut c),
            "Appearance" if th.liquid => self.looks(ui, f, &mut c),
            "Appearance" => {
                // the newest ones give each color its own large dot
                let wide = th.liquid;
                // looks made of Liquid Glass say here how much of it there is, or whether there is any
                let glassy = c.glassy() && c.over.is_none();
                let mut hs = vec![if th.fam == Fam::Mac { 88. } else { 84. }];
                if glassy {
                    hs.push(46.);
                    if c.liquid_glass { hs.extend([228., 40.]) } else { hs.push(46.) }
                } else if th.glass_slider {
                    hs.extend([228., 40.])
                }
                hs.push(if wide { 62. } else { 40. });
                let mut g = f.group(ui, &hs);
                let colors = g.pop().unwrap();
                // Tahoe put Auto first, the others last
                let modes = [("Auto", Mode::Auto), ("Light", Mode::Light), ("Dark", Mode::Dark)];
                let modes = if th.fam == Fam::Mac && th.look != Look::Tahoe { [modes[1], modes[2], modes[0]] } else { modes };
                lab(ui, if th.fam == Fam::Mac && !th.prefs_grid { r(g[0].x, g[0].y + 9., 180., 20.) } else { r(g[0].x, g[0].y, if th.prefs_grid { g[0].w } else { 180. }, 84.) }, if th.fam == Fam::Mac { "Appearance" } else { "Mode" }, "");
                for (i, (n, m)) in modes.into_iter().enumerate() {
                    let b = r(g[0].right() - (3 - i) as f32 * 82. + 8., g[0].y + 11., 68., 44.);
                    let look = c.look;
                    let (l, d) = (wall_thumb(ui.cx, look, false), wall_thumb(ui.cx, look, true));
                    ui.c.cover(if m == Mode::Dark { &d } else { &l }, b, 6.);
                    if m == Mode::Auto {
                        ui.c.push(r(b.cx(), b.y, b.w / 2., b.h), 1.);
                        ui.c.cover(&d, b, 6.);
                        ui.c.pop();
                    }
                    let wc = |d: bool| if d { rgb(0x2a2a2c) } else { Col::WHITE };
                    ui.c.rr(r(b.x + 14., b.y + 12., 40., 26.), 3., wc(m == Mode::Dark));
                    let on = c.mode == m;
                    if on {
                        ui.c.stroke(b.inset(-2.5), 8.5, 2.5, th.accent)
                    }
                    ui.c.text(r(b.x, b.bottom() + 5., b.w, 16.), n, F(11.5, if on { SEMI } else { REG }), th.text, Al::C);
                    if ui.click(hid(n, 5), b).clicked {
                        c.mode = m
                    }
                }
                let mut at = 1;
                if glassy {
                    let on = c.liquid_glass;
                    c.liquid_glass = sw(ui, g[1], "Liquid Glass", if on { "Turn it off for windows, menus and a Dock like before macOS 26" } else { "The shapes and materials are those of an earlier macOS" }, on);
                    at = 2;
                    if !on {
                        lab(ui, g[2], "Style", "");
                        let now = c.flat_look;
                        ui.picker(hid("flatl", 0), g[2].right(), g[2].cy(), now.name(), || {
                            macro_rules! each { ($($l:ident)*) => { vec![$(Item::set(Look::$l.name(), |c| c.flat_look = Look::$l).on(now == Look::$l)),*] } }
                            each!(Sequoia Sonoma Ventura Monterey BigSur Catalina Mojave HighSierra Sierra ElCapitan Yosemite Mavericks)
                        });
                    }
                }
                if g.len() > at + 1 {
                    let q = g[at];
                    lab(ui, r(q.x, q.y + 9., 180., 20.), if glassy { "Glass" } else { "Liquid Glass" }, "");
                    let b = r(q.right() - 262., q.y + 10., 262., 176.);
                    glass_picture(ui, b);
                    glass_slider(ui, r(b.x, b.bottom() + 6., b.w, 32.), &mut c.glass);
                    let q = g[at + 1];
                    lab(ui, q, "Glass opacity", "");
                    ui.slider(hid("glassv", 0), r(q.right() - 222., q.cy() - 15., 176., 30.), &mut c.glass_veil);
                    ui.c.text(r(q.right() - 60., q.y, 60., q.h), &format!("{:.0} %", c.glass_veil * 100.), F(13., REG), th.text2, Al::Rt);
                }
                lab(ui, if wide { r(colors.x, colors.y + 9., 180., 20.) } else { colors }, if wide { "Color" } else { "Accent color" }, "");
                for (i, a) in ACCENTS.iter().enumerate() {
                    if wide {
                        let (x, y) = (colors.right() - 14. - (7 - i) as f32 * 36., colors.y + 23.);
                        ui.c.circle(x, y, 12., if i == 0 { crate::theme::Theme::new(&Config { accent: 0, ..c.clone() }).accent } else { rgb(if th.dark { a.2 } else { a.1 }) });
                        if c.accent == i {
                            ui.c.ring(x, y, 14.6, 2.6, th.accent);
                            ui.c.text(R::center(x.min(colors.right() - 26.), y + 25., 90., 14.), a.0, F(11., REG), th.text2, Al::C);
                        }
                        if ui.click(hid(a.0, 6), R::center(x, y, 34., 34.)).clicked {
                            c.accent = i
                        }
                        continue;
                    }
                    let x = if th.prefs_grid { colors.x + colors.w * COL + 21. + i as f32 * 22. } else { colors.right() - 11. - (7 - i) as f32 * 26. };
                    ui.c.circle(x, colors.cy(), 8., if i == 0 { crate::theme::Theme::new(&Config { accent: 0, ..c.clone() }).accent } else { rgb(if th.dark { a.2 } else { a.1 }) });
                    if c.accent == i {
                        ui.c.circle(x, colors.cy(), 3.2, Col::WHITE)
                    }
                    if ui.click(hid(a.0, 6), R::center(x, colors.cy(), 23., 23.)).clicked {
                        c.accent = i
                    }
                }
                self.letters(ui, f, &mut c);
                if th.fam == Fam::Mac {
                    maker::icon_styles(ui, f, &mut c)
                }
                maker::own_icons(ui, f, &mut c, false);
                let g = f.group(ui, &[46.])[0];
                c.reduce_motion = sw(ui, g, "Reduce motion", if th.fam == Fam::Mac { "Turns off magnification easing, bounces and the genie effect" } else { "Turns off sliding, fading and window effects" }, c.reduce_motion);
            }
            "Wallpaper" => {
                if !crate::plat::mac() { let g = f.group(ui, &[40.])[0]; self.way(ui, g, "Screen Saver") }
                self.wallpapers(ui, f, &mut c)
            }
            "Widgets" => self.widgets(ui, f, &mut c),
            "Desktop & Dock" => {
                if th.fam.panel() {
                    self.style_options(ui, f, &mut c)
                } else {
                f.head(ui, if th.fam == Fam::Gnome { "Dash" } else { "Dock" });
                if th.fam == Fam::Gnome {
                    let g = f.group(ui, &[54., 46., 38., 38.]);
                    lab(ui, g[0], "Icon size", "");
                    let mut v = (c.dock_size - 32.) / 64.;
                    if ui.slider(hid("dsz", 0), r(g[0].right() - 220., g[0].y, 220., g[0].h), &mut v) {
                        c.dock_size = 32. + v * 64.
                    }
                    c.gnome_dash = sw(ui, g[1], "Always show the dash", "Otherwise it appears in the overview", c.gnome_dash);
                    c.gnome_buttons = sw(ui, g[2], "Minimize and maximize buttons", "", c.gnome_buttons);
                    c.gnome_hot_corner = sw(ui, g[3], "Hot corner", "", c.gnome_hot_corner);
                } else {
                    self.dock_page(ui, f, &mut c)
                }
                }
                {
                    let g = f.group(ui, &[38.])[0];
                    self.way(ui, g, multi::WINDOWS)
                }
                self.takeover(ui, f, &mut c);
                if crate::plat::mac() {
                    f.head(ui, "This Mac");
                    let g = f.group(ui, &[46.; 6]);
                    c.mac_hide_dock = sw(ui, g[0], "Hide the Mac's own Dock", "It comes back when SimpleOS quits", c.mac_hide_dock);
                    c.mac_app_menus = sw(ui, g[1], "Show the front app's menus", "Needs Accessibility permission", c.mac_app_menus);
                    c.mac_keep_clear = sw(ui, g[2], "Keep filled windows clear of the shell", "Shortens windows that would sit under the Dock or taskbar", c.mac_keep_clear);
                    c.own_desktop = sw(ui, g[3], "Use SimpleOS's desktop", "Draws the wallpaper, icons and desktop menu itself", c.own_desktop);
                    c.hide_desktop_icons = sw(ui, g[4], "Hide desktop icons", "Leaves the desktop clear; the files stay in Desktop", c.hide_desktop_icons);
                    {
                        let l = super::desktop::left(&c, th.fam == Fam::Mac);
                        if sw(ui, g[5], "Desktop icons on the left", "Drag icons to put them anywhere", l) != l {
                            c.desktop_left = Some(!l)
                        }
                    }
                    ui.cx.cfg = c;
                    return;
                }
                f.head(ui, "Windows");
                let g = f.group(ui, &[46.; 7]);
                c.mac_titlebars = sw(ui, g[0], "Restyle window title bars", "Browsers and other apps with a bar of their own get the buttons at its right end", c.mac_titlebars);
                c.skin_menus = sw(ui, g[1], "Restyle Windows menus", "Right-click and drop-down menus take on this theme", c.skin_menus);
                lab(ui, g[2], "Classic menus in File Explorer", "Lets Explorer's right-click menu be restyled. Applies at next sign-in");
                for (i, t) in ["Turn Off", "Turn On"].iter().enumerate() {
                    if ui.button(hid(t, 44), r(g[2].right() - 154. + i as f32 * 79., g[2].cy() - 12., 75., 24.), t, false) {
                        ui.cx.send(Cmd::ClassicMenus(i == 1))
                    }
                }
                c.own_desktop = sw(ui, g[3], "Use SimpleOS's desktop", "Draws the icons and the desktop menu itself", c.own_desktop);
                c.hide_desktop_icons = sw(ui, g[4], "Hide desktop icons", "Leaves the desktop clear; the files stay in Desktop", c.hide_desktop_icons);
                {
                        let l = super::desktop::left(&c, th.fam == Fam::Mac);
                        if sw(ui, g[6], "Desktop icons on the left", "Drag icons to put them anywhere", l) != l {
                            c.desktop_left = Some(!l)
                        }
                    }
                c.pause_in_games = sw(ui, g[5], "Step aside in full-screen apps", "Hides the shell and stops effects during games and video", c.pause_in_games);
            }
            "Control Center" => {
                let mac = th.fam == Fam::Mac;
                f.head(ui, "Top of the screen");
                self.top(ui, f, &mut c);
                if mac {
                    f.head(ui, "Controls");
                    let g = f.group(ui, &[46.])[0];
                    if act(ui, g, "Buttons in Control Center", "Open Control Center and choose Edit Controls to add, remove and drag them", "Open…") {
                        ui.cx.send(Cmd::Show(Popup::Control))
                    }
                }
                f.head(ui, if mac { "Menu Bar" } else { "Icons" });
                if th.bar_h > 0. && !crate::plat::mac() {
                    let g = f.group(ui, &[46., 38., 46.]);
                    c.bar_touch = sw(ui, g[2], "Reach it in full screen", "In games and full-screen apps it comes down while the pointer is at the top edge", c.bar_touch);
                    c.bar_all = sw(ui, g[1], "Show the bar on every screen", "", c.bar_all);
                    let now = c.bar_hide;
                    let l = ["Never", "Under windows", "Always"];
                    lab(ui, g[0], "Hide the bar at the top", "Windows get its place. It comes back when the pointer touches the top edge");
                    ui.picker(hid("barhide", 1), g[0].right(), g[0].cy(), l[now.min(2) as usize], || vec![Item::set(l[0], |c| c.bar_hide = 0).on(now == 0), Item::set(l[1], |c| c.bar_hide = 1).on(now == 1), Item::set(l[2], |c| c.bar_hide = 2).on(now == 2)]);
                }
                let g = f.group(ui, if mac { &[38., 38., 38., 38., 46.] } else { &[38.; 4] });
                c.show_wifi = sw(ui, g[0], "Wi-Fi and network", "", c.show_wifi);
                c.show_sound = sw(ui, g[1], "Sound", "", c.show_sound);
                c.show_search = sw(ui, g[2], if mac { "Spotlight" } else { "Search" }, "", c.show_search);
                c.battery_percent = sw(ui, g[3], "Battery percentage", "", c.battery_percent);
                if mac { c.menubar_background = sw(ui, g[4], "Show menu bar background", "Adds a tinted strip behind the menu bar on glass themes", c.menubar_background) }
                f.head(ui, "Clock");
                let g = f.group(ui, &[38., 38., 38.]);
                c.clock_date = sw(ui, g[0], "Show date", "", c.clock_date);
                c.clock_24h = sw(ui, g[1], "24-hour time", "", c.clock_24h);
                c.clock_seconds = sw(ui, g[2], "Display the time with seconds", "", c.clock_seconds);
            }
            "General" => self.general(ui, f),
            multi::WINDOWS => self.windows_page(ui, f, &mut c),
            multi::SHOTS => self.shots_page(ui, f, &mut c),
            n if general::parent(n).is_some() && n != "Software Update" => self.sub(ui, f, &mut c),
            "Wi-Fi" if th.liquid => self.wifi(ui, f, &mut c),
            "Wi-Fi" => {
                self.hero(ui, f, "Set up Wi-Fi to wirelessly connect your PC to the internet. Turn on Wi-Fi, then choose a network to join.");
                match ui.cx.sys.wifi.clone() {
                    Some(w) => {
                        let g = f.group(ui, &[40.])[0];
                        let on = sw(ui, g, "Wi-Fi", "", w.on);
                        if on != w.on {
                            ui.cx.sys.wifi.as_mut().unwrap().on = on;
                            ui.cx.send(Cmd::Wifi(on))
                        }
                        if w.on && !w.nets.is_empty() {
                            f.head(ui, "Networks");
                            let hs = vec![38.; w.nets.len().min(14)];
                            let g = f.group(ui, &hs);
                            for (q, n) in g.iter().zip(&w.nets) {
                                lab(ui, *q, &format!("      {}", n.ssid), "");
                                if n.connected {
                                    ui.c.sym_w("check", q.x + 7., q.cy(), 14., th.accent, 3.)
                                }
                                super::menubar::wifi(ui.c, q.right() - 10., q.cy() + 5., 0.9, n.bars, th.text2);
                                if n.secure {
                                    ui.c.sym_w("lock", q.right() - 34., q.cy(), 12., th.text2, 2.4)
                                }
                                if ui.click(hid(&n.ssid, 9), *q).clicked {
                                    ui.cx.send(Cmd::Uri("ms-availablenetworks:".into()))
                                }
                            }
                        }
                    }
                    None => {
                        let g = f.group(ui, &[40.])[0];
                        lab(ui, g, "No Wi-Fi hardware was found", "");
                    }
                }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Advanced", "", "ms-settings:network-wifi");
            }
            "Bluetooth" => {
                self.hero(ui, f, "Connect to accessories you can use for activities such as streaming music, typing, and gaming.");
                let g = f.group(ui, &[40., 40.]);
                match ui.cx.sys.bluetooth {
                    Some(b) => {
                        let n = sw(ui, g[0], "Bluetooth", "", b);
                        if n != b {
                            ui.cx.sys.bluetooth = Some(n);
                            ui.cx.send(Cmd::Bluetooth(n))
                        }
                    }
                    None => lab(ui, g[0], "No Bluetooth hardware was found", ""),
                }
                win_link(ui, g[1], "Add a device", "", "ms-settings:bluetooth");
                let l = ui.cx.sys.gear.clone();
                if !l.is_empty() {
                    f.head(ui, "My Devices");
                    let g = f.group(ui, &vec![50.; l.len()]);
                    for (i, (d, q)) in l.iter().zip(g).enumerate() {
                        ui.c.circle(q.x + 15., q.cy(), 15., th.text.a(0.08));
                        ui.c.sym_w(d.kind.sym(), q.x + 15., q.cy(), 17., th.text.a(if d.on { 0.95 } else { 0.5 }), 2.);
                        ui.c.text(r(q.x + 42., q.y + 7., q.w - 190., 20.), &fit(&d.name, F(13., REG), q.w - 190., false), F(13., REG), th.text, Al::L);
                        let how = if !d.on { "Not Connected".to_string() } else if let Some(p) = d.pair {
                            let c = |n: &str, c: crate::ears::Cell| c.map(|c| format!("{n} {}%", c.0));
                            [c("Left", p.left), c("Right", p.right), c("Case", p.case)].into_iter().flatten().collect::<Vec<_>>().join("  ")
                        } else { d.level.map_or("Connected".into(), |v| format!("Connected, {v}%")) };
                        ui.c.text(r(q.x + 42., q.y + 24., q.w - 190., 18.), &how, F(11.5, REG), th.text2, Al::L);
                        if d.kind.plays() && ui.button(hid("gear", i), r(q.right() - 96., q.cy() - 12., 96., 24.), if d.on { "Disconnect" } else { "Connect" }, false) {
                            ui.cx.send(Cmd::Gear(d.id.clone(), !d.on))
                        }
                    }
                }
                f.head(ui, "Headphones");
                let g = f.group(ui, &[46., 46.]);
                c.show_ears = sw(ui, g[0], "Show in the menu bar", "Their sign is there while they are connected", c.show_ears);
                c.ear_pause = sw(ui, g[1], "Pause when taken out", "For AirPods and some Beats: music waits until it is back in", c.ear_pause);
            }
            "Network" => {
                self.hero(ui, f, "See connection status and manage network services.");
                let g = f.group(ui, &[40., 40., 40.]);
                lab(ui, g[0], "Status", "");
                let on = ui.cx.sys.online;
                val(ui, g[0], if on { "Connected" } else { "Not Connected" });
                win_link(ui, g[1], "VPN", "", "ms-settings:network-vpn");
                win_link(ui, g[2], "Network details", "", "ms-settings:network-status");
                self.connection(ui, f);
            }
            "Battery" => {
                let g = f.group(ui, &[40., 40.]);
                match ui.cx.sys.battery {
                    Some((p, ch)) => {
                        lab(ui, g[0], "Battery level", "");
                        val(ui, g[0], &format!("{p}%{}", if ch { ", power adapter connected" } else { "" }))
                    }
                    None => {
                        lab(ui, g[0], "Power source", "");
                        val(ui, g[0], "Power Adapter")
                    }
                }
                win_link(ui, g[1], "Power mode and sleep", "", "ms-settings:powersleep");
            }
            "Displays" => self.displays(ui, f, &mut c),
            "Simple Drive" => self.drive(ui, f, &mut c),
            "VPN" => {
                self.hero(ui, f, "Connect to a private network, at work or at home.");
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Connections", "", "ms-settings:network-vpn");
            }
            "Accessibility" => {
                self.hero(ui, f, "Make this PC easier to see, hear and use.");
                f.head(ui, "Vision");
                let g = f.group(ui, &[46., 46., 46.]);
                c.reduce_motion = sw(ui, g[0], "Reduce motion", "Less movement when windows and menus open", c.reduce_motion);
                c.solid = sw(ui, g[1], "Reduce transparency", "Solid colors behind menus, the Dock and sidebars", c.solid);
                c.contrast = sw(ui, g[2], "Increase contrast", "Darker letters and clearer lines", c.contrast);
                if !crate::plat::mac() {
                    let g = f.group(ui, &[46., 40.]);
                    c.zoom = sw(ui, g[0], "Zoom", "The Windows key with + and - makes the screen larger around the pointer, with 0 it goes back", c.zoom);
                    const L: [&str; 7] = ["None", "Grayscale", "Inverted", "For red-blindness", "For green-blindness", "For blue-blindness", "Warm and dim"];
                    lab(ui, g[1], "Color filter", "");
                    ui.picker(hid("acc-f", 0), g[1].right(), g[1].cy(), L[c.filter as usize % 7], || L.iter().enumerate().map(|(n, t)| Item::new(t, Cmd::App("filter".into(), n.to_string())).on(n == c.filter as usize)).collect());
                }
                let g = f.group(ui, &[40., 40., 40., 40.]);
                for (g, (n, u)) in g.iter().zip([("Text size", "textsize"), ("Pointer size and color", "mousepointer"), ("Contrast themes", "highcontrast"), ("Magnifier", "magnifier")]) { win_link(ui, *g, n, "", &format!("ms-settings:easeofaccess-{u}")) }
                f.head(ui, "Hearing and Speech");
                let g = f.group(ui, &[40., 40., 40., 40.]);
                for (g, (n, u)) in g.iter().zip([("Narrator", "narrator"), ("Captions", "closedcaptioning"), ("Sound", "audio"), ("Speech", "speechrecognition")]) { win_link(ui, *g, n, "", &format!("ms-settings:easeofaccess-{u}")) }
                f.head(ui, "Hands");
                let g = f.group(ui, &[40., 40.]);
                for (g, (n, u)) in g.iter().zip([("Keyboard", "keyboard"), ("Mouse", "mouse")]) { win_link(ui, *g, n, "", &format!("ms-settings:easeofaccess-{u}")) }
            }
            "Sound" => {
                f.head(ui, "Output");
                let s = ui.cx.sys.clone();
                let g = f.group(ui, &[54., 40.]);
                lab(ui, g[0], "Output volume", "");
                let mut v = s.volume;
                if ui.slider(hid("svol", 0), r(g[0].right() - 240., g[0].y, 240., 54.), &mut v) {
                    ui.cx.sys.volume = v;
                    ui.cx.send(Cmd::Volume(v))
                }
                let m = sw(ui, g[1], "Mute", "", s.muted);
                if m != s.muted {
                    ui.cx.sys.muted = m;
                    ui.cx.send(Cmd::Mute(m))
                }
                if !s.outputs.is_empty() {
                    f.head(ui, "Output Device");
                    let hs = vec![38.; s.outputs.len()];
                    let g = f.group(ui, &hs);
                    for (q, (id, n, on)) in g.iter().zip(&s.outputs) {
                        ui.c.sym("speaker", q.x + 9., q.cy(), 16., th.text2);
                        ui.c.text(r(q.x + 28., q.y, q.w - 60., q.h), n, F(13., REG), th.text, Al::L);
                        if *on {
                            ui.c.sym_w("check", q.right() - 8., q.cy(), 15., th.accent, 3.)
                        }
                        if ui.click(hid(id, 10), *q).clicked {
                            ui.cx.send(Cmd::Output(id.clone()))
                        }
                    }
                }
                self.voices(ui, f);
                f.head(ui, "SimpleOS's Sounds");
                let win = !crate::plat::mac();
                let g = f.group(ui, if win { &[46., 46., 46.] } else { &[46., 46.] });
                for (i, (n, d, what)) in [("Startup sound", "A short welcome when SimpleOS starts with the computer", "boot"), ("Message sounds", "When you send and receive in iSender", "receive"), ("Warnings and notices", "Windows' sounds in our voice, until you quit", "warning")].iter().enumerate().take(g.len()) {
                    let b = r(g[i].right() - 86., g[i].cy() - 12., 28., 24.);
                    if ui.tool(hid("sndp", i), b, "play", false, false).clicked {
                        crate::sound::play(what)
                    }
                    let v = match i { 0 => &mut c.sound_boot, 1 => &mut c.sound_chat, _ => &mut c.sound_system };
                    *v = sw(ui, g[i], n, d, *v)
                }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Input and effects", "", "ms-settings:sound");
            }
            "Notifications" => {
                self.hero(ui, f, &crate::plat::os(if th.fam == Fam::Mac { "Notification Center collects notifications from your Windows apps. Click the clock in the menu bar to open it." } else { "Notifications from your Windows apps collect here. Click the clock or the tray to see them." }));
                if crate::plat::mac() {
                    let g = f.group(ui, &[46.])[0];
                    win_link(ui, g, "Notification settings", "macOS keeps other apps' notifications to itself", "ms-settings:notifications");
                    ui.cx.cfg = c;
                    return;
                }
                let g = f.group(ui, &[46., 40.]);
                let ok = ui.cx.sys.notes_ok;
                win_link(ui, g[0], "Notification access", if ok { "Allowed" } else { "SimpleOS can't read notifications yet" }, "ms-settings:privacy-notifications");
                win_link(ui, g[1], "More in Windows' settings", "", "ms-settings:notifications");
                let l = ui.cx.sys.note_apps.clone();
                if !l.is_empty() {
                    f.head(ui, "Apps");
                    let g = f.group(ui, &vec![38.; l.len()]);
                    const WAYS: [&str; 3] = ["Banners", "Only Notification Center", "None"];
                    for (i, (q, (id, name, way))) in g.iter().zip(&l).enumerate() {
                        ui.c.text(r(q.x, q.y, q.w - 210., q.h), &fit(name, F(13., REG), q.w - 210., false), F(13., REG), th.text, Al::L);
                        ui.picker(hid("noteway", i), q.right() - 3.5, q.cy(), WAYS[*way as usize % 3], || WAYS.iter().enumerate().map(|(w, t)| Item::new(t, Cmd::App("note-way".into(), format!("{w}:{id}"))).on(w as u8 == *way)).collect());
                    }
                }
            }
            "Focus" if !crate::plat::mac() => {
                if self.mode.is_none() { self.hero(ui, f, "Holds back what pops up while you work, sleep or play. Each kind lets through whom you choose, and can come by itself.") }
                self.focuses(ui, f, &mut c)
            }
            "Focus" => {
                self.hero(ui, f, "Focus shows a moon in the menu bar and holds back Notification Center updates.");
                let g = f.group(ui, &[40.])[0];
                c.focus = sw(ui, g, "Focus", "", c.focus);
            }
            "Screen Time" => self.screen_time(ui, f, &mut c),
            "Spotlight" => self.spot(ui, f, &mut c),
            "Internet Accounts" => self.nets_accounts(ui, f, &mut c),
            "Finder" => {
                let mac = th.fam == Fam::Mac;
                let g = f.group(ui, if mac { &[38., 38., 54., 38.] } else { &[38., 38., 54.] });
                if mac && !crate::plat::mac() {
                    let q = f.group(ui, &[46.]);
                    c.finder_asks = sw(ui, q[0], "Open Finder when an app asks for a file", "Instead of Windows' own dialog. Saving under a name stays with Windows.", c.finder_asks);
                }
                if !crate::plat::mac() {
                    let q = f.group(ui, &[46.]);
                    c.choose_own = sw(ui, q[0], "Ask how to open files that no app is set for", "Instead of Windows' own question, and for Open With too", c.choose_own);
                }
                f.head(ui, "Archives");
                let a = f.group(ui, if crate::plat::mac() { &[46.] } else { &[46., 46., 46.] });
                c.archives_own = sw(ui, a[0], "Unpack with a double click", "ZIP, 7z, RAR and TAR, with SimpleOS's own archiver", c.archives_own);
                if !crate::plat::mac() {
                    c.unzip = sw(ui, a[1], "Unpack downloads automatically", "Only files from the internet, and not while you play", c.unzip);
                    c.unzip_bin = sw(ui, a[2], "Then move the archive to the Trash", "Otherwise it stays beside what was in it", c.unzip_bin);
                }
                c.finder_extensions = sw(ui, g[0], "Show all filename extensions", "", c.finder_extensions);
                c.finder_hidden = sw(ui, g[1], "Show hidden files", "", c.finder_hidden);
                if mac {
                    c.finder_pathbar = sw(ui, g[3], "Show path bar", "", c.finder_pathbar)
                }
                lab(ui, g[2], "Icon size", "");
                let mut v = (c.finder_icon_size - 40.) / 88.;
                if ui.slider(hid("fis", 0), r(g[2].right() - 220., g[2].y, 220., 54.), &mut v) {
                    c.finder_icon_size = 40. + v * 88.
                }
            }
            "Keyboard" => {
                f.head(ui, "Shortcuts");
                let g = f.group(ui, &[46.])[0];
                c.mac_shortcuts = sw(ui, g, "Shell shortcuts", &crate::plat::os("Handles the keys below instead of Windows"), c.mac_shortcuts);
                if !crate::plat::mac() {
                let g = f.group(ui, &[46.])[0];
                c.sysmon_hotkey = sw(ui, g, "System Monitor on Ctrl+Shift+Esc", "Opens in place of Task Manager", c.sysmon_hotkey);
                }
                let mut k = vec![(if th.fam == Fam::Mac { "Spotlight" } else { "Search" }, "⊞ Space"), (th.app_name("apps"), "⊞"), ("Switch apps", "Alt Tab"), ("Window overview", "⊞ Tab"), ("Quit the app in front", "Ctrl Q"), ("Quit SimpleOS", "Ctrl Alt Shift F12")];
                if crate::plat::mac() {
                    k = vec![(if th.fam == Fam::Mac { "Spotlight" } else { "Search" }, "⌥ Space"), (th.app_name("apps"), "⌃⌥ Space"), ("Quit SimpleOS", "⌃⌥⇧ F12")]
                }
                if th.fam == Fam::Mac && k.len() > 4 { k.insert(4, ("Quick Look", "Space")) }
                let g = f.group(ui, &vec![32.; k.len()]);
                for (q, (a, b)) in g.iter().zip(k) {
                    lab(ui, *q, a, "");
                    val(ui, *q, b)
                }
                if !crate::plat::mac() { self.words(ui, f, &mut c) }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Keyboard and languages", "", "ms-settings:regionlanguage");
            }
            "Lock Screen" => {
                f.head(ui, "When you sign in");
                let g = f.group(ui, &[46., 46., 46., 46., 40.]);
                c.launch_at_login = sw(ui, g[0], "Open SimpleOS when I sign in", "Starts for your account only", c.launch_at_login);
                c.boot_screen = sw(ui, g[1], "Show this style's startup screen", &crate::plat::os("Appears right after Windows signs you in"), c.boot_screen);
                c.boot_lock = sw(ui, g[2], "Show its lock screen too", &crate::plat::os("Waits for a click or key. It has no password: Windows already checked it"), c.boot_lock);
                if crate::plat::mac() {
                    lab(ui, g[3], "The real lock screen", "Stays with macOS, which checks your password");
                } else {
                lab(ui, g[3], "Start before other apps", "Adds a sign-in task. Windows asks for administrator approval");
                for (i, t) in ["Turn Off", "Turn On"].iter().enumerate() {
                    if ui.button(hid(t, 48), r(g[3].right() - 154. + i as f32 * 79., g[3].cy() - 12., 75., 24.), t, false) {
                        ui.cx.send(Cmd::EarlyStart(i == 1))
                    }
                }
                }
                lab(ui, g[4], "Try it now", "");
                if ui.button(hid("bprev", 0), r(g[4].right() - 92., g[4].cy() - 12., 92., 24.), "Preview", false) {
                    ui.cx.send(Cmd::BootPreview)
                }
                let a = f.group(ui, &[46.])[0];
                if act(ui, a, "Always On Display", "A dark screen with the time when nobody is there", "Open") {
                    self.show("Always On Display")
                }
                if crate::plat::mac() {
                    ui.cx.cfg = c;
                    return;
                }
                f.head(ui, "Windows' own lock screen");
                let g = f.group(ui, &[46., 40.]);
                let on = sw(ui, g[0], "Use my wallpaper there", "Seen before you sign in. Turn off to get the old picture back", c.lock_image);
                if on != c.lock_image {
                    c.lock_image = on;
                    ui.cx.send(Cmd::LockImage(on))
                }
                win_link(ui, g[1], "Lock screen options", "", "ms-settings:lockscreen");
            }
            "Security" => {
                self.security(ui, f, &mut c)
            }
            "Software Update" if th.liquid => self.renew(ui, f, &mut c),
            "Software Update" => {
                let u = ui.cx.sys.update.clone();
                let v = crate::update::pretty(crate::update::VERSION);
                let have = u.state == UpState::Available;
                let going = u.state == UpState::Working;
                // the new version while there is one, else the one that runs
                let shown = if (have || going) && !u.version.is_empty() { u.version.as_str() } else { crate::update::VERSION };
                let (t, b) = match &u.state {
                    UpState::Idle => (format!("Version {v}"), if c.update_repo.trim().is_empty() { "Enter a repository below to get updates".into() } else { "Not checked yet".to_string() }),
                    UpState::Checking => ("Checking for updates…".into(), format!("You have version {v}")),
                    UpState::Current => ("SimpleOS is up to date".into(), format!("Version {v}  ·  Checked {}", u.checked)),
                    UpState::Available => (format!("SimpleOS {}", crate::update::pretty(&u.version)), format!("{}  ·  You have {v}", crate::plat::size_str(u.size))),
                    UpState::Working => (format!("SimpleOS {}", crate::update::pretty(shown)), if u.msg.is_empty() { "Installing…".into() } else { u.msg.clone() }),
                    UpState::Failed(e) => ("The update didn't work".into(), e.clone()),
                };
                // what is new, without the marks GitHub's text has
                let all = MORE_NOTES.load(Relaxed);
                let notes: Vec<String> = if have || going { u.notes.lines().map(|l| l.trim().trim_start_matches('#').trim().replace("**", "").replace('`', "")).filter(|l| !l.is_empty()).map(|l| if let Some(l) = l.strip_prefix("- ").or(l.strip_prefix("* ")) { format!("•  {l}") } else { l }).flat_map(|l| wrap(&l, F(12.5, REG), f.w - 44., 6)).collect() } else { vec![] };
                let n = if all { notes.len().min(60) } else { notes.len().min(4) };
                let g = f.group(ui, &[108. + if n > 0 { n as f32 * 18. + 12. + if notes.len() > 4 { 24. } else { 0. } } else { 0. }])[0];
                super::verlogo::draw(ui.c, shown, r(g.x + 4., g.y + 16., 76., 76.));
                let (tx, tw) = (g.x + 98., g.w - 98.);
                let bw = 112.;
                let y = g.y + 33.;
                ui.c.text(r(tx, y, tw - bw - 10., 22.), &fit(&t, F(16., BOLD), tw - bw - 12., false), F(16., BOLD), th.text, Al::L);
                if going {
                    let bar = r(tx, y + 27., tw - 6., 6.);
                    ui.c.rr(bar, 3., th.text.a(0.14));
                    let k = ui.anim(hid("uppct", 0), u.pct.clamp(0.02, 1.), 8.);
                    ui.c.rr(r(bar.x, bar.y, (bar.w * k).max(6.), 6.), 3., th.accent);
                    ui.c.text(r(tx, y + 36., tw, 17.), &b, F(12., REG), th.text2, Al::L);
                } else {
                    ui.c.para(r(tx, y + 23., tw - bw - 12., 16.), &b, F(12., REG), th.text2, 16., 2, Al::L);
                    let idle = u.state != UpState::Checking && !c.update_repo.trim().is_empty();
                    if ui.button(hid("upd", 0), r(g.right() - bw, y + 8., bw, 28.), if have { "Update Now" } else { "Check Now" }, have) && idle {
                        ui.cx.send(if have { Cmd::UpdateInstall } else { Cmd::UpdateCheck })
                    }
                }
                if n > 0 {
                    let y = g.y + 108.;
                    ui.c.rect(r(g.x, y - 4., g.w, 0.7), th.sep);
                    for (i, l) in notes[..n].iter().enumerate() {
                        ui.c.text(r(g.x + 4., y + 4. + i as f32 * 18., g.w - 8., 18.), l, F(12.5, REG), th.text, Al::L);
                    }
                    if notes.len() > 4 {
                        let q = r(g.x + 4., y + 6. + n as f32 * 18., 110., 18.);
                        let e = ui.click(hid("upmore", 0), q);
                        ui.c.text(q, if all { "Show less" } else { "More…" }, F(12.5, MED), th.accent.a(if e.hover { 0.7 } else { 1. }), Al::L);
                        if e.clicked {
                            MORE_NOTES.store(!all, Relaxed)
                        }
                    }
                }
                let g = f.group(ui, &[46., 40.]);
                c.update_auto = sw(ui, g[0], "Check every 5 minutes", "Asks before it installs anything, and uses almost nothing", c.update_auto);
                lab(ui, g[1], "What's new in this version", "");
                if ui.button(hid("newsb", 0), r(g[1].right() - 90., g[1].cy() - 12., 90., 24.), "Show…", false) {
                    ui.cx.send(Cmd::Show(crate::sys::Popup::News))
                }
                f.head(ui, "SimpleOS Core Apps");
                let rows = CORE.len().div_ceil(2);
                let g = f.group(ui, &[34. + rows as f32 * 36.])[0];
                ui.c.text(r(g.x, g.y + 6., g.w, 20.), "They are part of SimpleOS, so one update brings them all along.", F(12., REG), th.text2, Al::L);
                for (i, k) in CORE.iter().enumerate() {
                    let q = r(g.x + (i % 2) as f32 * g.w / 2., g.y + 30. + (i / 2) as f32 * 36., g.w / 2. - 8., 34.);
                    let name = match *k { "finder" => th.app_name("finder"), "settings" => th.app_name("settings"), "sysmon" => "System Monitor", "maker" => "Theme Maker", "docs" => "Documentation", k => APPS.iter().find(|a| a.0 == k).map_or("", |a| a.1) };
                    let (st, dk) = (c.icon_style, th.dark);
                    ui.cx.icons.app(ui.c, k, name, "", R::center(q.x + 14., q.cy(), 26., 26.), 1., st, dk);
                    ui.c.text(r(q.x + 36., q.y, q.w - 80., q.h), name, F(13., REG), th.text, Al::L);
                    ui.c.text(q, &v, F(12., REG), th.text2, Al::Rt);
                }
                f.head(ui, "Experimental builds");
                let g = f.group(ui, &[58.])[0];
                let test = sw(ui, g, "Get experimental builds", if crate::update::testing() { "You have one now. Turn this off to go back to the finished version" } else { "New things first, with new bugs. You can go back at any time" }, c.update_test);
                if test != c.update_test {
                    if test {
                        ui.cx.send(Cmd::Show(Popup::Alert("Switch to experimental builds?".into(), "They have what's still being tested: things can break or look unfinished. Your settings stay, and turning this off brings the finished version back.".into(), "Switch".into(), Box::new(Cmd::Channel(true)))))
                    } else {
                        ui.cx.send(Cmd::Channel(false))
                    }
                }
                f.head(ui, "Where updates come from");
                let g = f.group(ui, &[46.])[0];
                lab(ui, g, "GitHub repository", "owner/name");
                let q = r(g.right() - 230., g.cy() - 14., 230., 28.);
                ui.c.rr(q, th.ctl_r.min(7.), th.ctl);
                if ui.field(hid("repo", 0), q, &mut c.update_repo, "owner/name", F(13., REG), true).0 {
                    ui.cx.sys.update.state = UpState::Idle
                }
                if crate::plat::mac() {
                    f.head(ui, "macOS");
                    let g = f.group(ui, &[46.])[0];
                    win_link(ui, g, "macOS updates", "Installed by macOS itself", "ms-settings:windowsupdate");
                    ui.cx.cfg = c;
                    return;
                }
                f.head(ui, "Windows");
                let n = u.list.len().min(8);
                let mut hs = vec![58.];
                hs.extend(std::iter::repeat(34.).take(n));
                hs.push(40.);
                let g = f.group(ui, &hs);
                let (t, b) = match &u.win {
                    UpState::Idle => ("Windows updates".to_string(), "Looks for updates using Windows Update".to_string()),
                    UpState::Checking => ("Checking for updates…".into(), "This can take a minute".into()),
                    UpState::Current => ("Windows is up to date".into(), if u.reboot { "Restart to finish installing".into() } else { "Checked just now".into() }),
                    UpState::Available => (format!("{} update{} available", u.list.len(), if u.list.len() == 1 { "" } else { "s" }), "Installing asks for administrator approval".into()),
                    UpState::Working => ("Installing updates…".into(), format!("{:.0}%  {}", u.pct * 100., u.msg)),
                    UpState::Failed(e) => ("Windows updates".into(), e.clone()),
                };
                ui.c.text(r(g[0].x, g[0].cy() - 19., g[0].w - 130., 19.), &t, F(14., SEMI), th.text, Al::L);
                ui.c.text(r(g[0].x, g[0].cy() + 1., g[0].w - 130., 17.), &b, F(12., REG), th.text2, Al::L);
                let have = u.win == UpState::Available;
                if ui.button(hid("wupd", 0), r(g[0].right() - 120., g[0].cy() - 13., 120., 26.), if have { "Install Now" } else { "Check Now" }, have) && !matches!(u.win, UpState::Checking | UpState::Working) {
                    ui.cx.send(if have {
                        Cmd::Show(Popup::Alert(format!("Install {} Windows update{}?", u.list.len(), if u.list.len() == 1 { "" } else { "s" }), "Save your work first. Windows will ask for permission, and may need a restart afterwards.".into(), "Install".into(), Box::new(Cmd::WinUpdInstall)))
                    } else {
                        Cmd::WinUpdCheck
                    })
                }
                for (q, t) in g[1..].iter().zip(&u.list) {
                    ui.c.text(r(q.x, q.y, q.w, q.h), t, F(12.5, REG), th.text2, Al::L);
                }
                win_link(ui, g[n + 1], "Update history and options", "", "ms-settings:windowsupdate");
            }
            _ => {
                self.hero(ui, f, &crate::plat::os("Location, camera, microphone and device security are managed by Windows."));
                let mut g = f.group(ui, &[40., 40., 40.]);
                if crate::plat::mac() {
                    win_link(ui, g[0], "Accessibility", "Lets SimpleOS move windows and show app menus", "mac:accessibility");
                    win_link(ui, g[1], "Screen Recording", "Optional. Shows window titles", "mac:screen");
                    win_link(ui, g[2], "Files and folders", "", "mac:files");
                    g = f.group(ui, &[40., 40., 40.]);
                }
                win_link(ui, g[0], "Privacy", "", "ms-settings:privacy");
                win_link(ui, g[1], if crate::plat::mac() { "FileVault and security" } else { "Windows Security" }, "", "windowsdefender:");
                win_link(ui, g[2], "Sign-in options", "", "ms-settings:signinoptions");
            }
        }
        ui.cx.cfg = c;
    }
}
