//! Tips: a short tour, for the first day and after every update.
use super::*;

struct Tip { sym: &'static str, hue: u32, name: &'static str, words: &'static str, go: Option<(&'static str, fn() -> Cmd)> }
struct Part { name: &'static str, sym: &'static str, says: &'static str, tips: &'static [Tip] }
fn set(p: &str) -> Cmd { Cmd::Settings(p.into()) }
fn app(k: &str) -> Cmd { Cmd::App(k.into(), String::new()) }
const PARTS: &[Part] = &[
    Part { name: "Hello", sym: "hand", says: "Welcome to SimpleOS. Four things to know, and the rest finds itself.", tips: &[
        Tip { sym: "dock", hue: 0x1c1c1e, name: "The Dock", words: "Your apps live at the bottom. Hold one with the mouse for its menu, or drag it to another place. A small dot means it is open.", go: Some(("Settings", || set("Desktop & Dock"))) },
        Tip { sym: "panel-top", hue: 0x2f7df6, name: "The bar on top", words: "On the left are the menus of the app in front, on the right everything that is going on: sound, Wi-Fi, battery, the time.", go: Some(("Settings", || set("Control Center"))) },
        Tip { sym: "search", hue: 0x8e8e93, name: "Find anything", words: "Press the Windows key and type. Apps, files, notes, sums, settings: one field for all of it.", go: None },
        Tip { sym: "undo-2", hue: 0xf78a1d, name: "Nothing is for good", words: "Everything SimpleOS changes about Windows can be undone. General, all the way down: back to the Windows desktop.", go: Some(("Show", || set("General"))) }] },
    Part { name: "New in 27", sym: "sparkles", says: "A lot is new. These are the parts you will use every day.", tips: &[
        Tip { sym: "pencil", hue: 0xf5b51b, name: "Notes, Reminders, Calendar", words: "Three apps that stay on your PC. Type “Water the plants tomorrow 9am” into Reminders, and it understands.", go: Some(("Open", || app("reminders"))) },
        Tip { sym: "music", hue: 0xf44493, name: "Music and Photos", words: "Your own songs and pictures, by album and by month. Photos never touches the original.", go: Some(("Open", || app("music"))) },
        Tip { sym: "book-open", hue: 0xe2492f, name: "Reader", words: "PDFs, e-books and comics. Mark a line, write beside it, put your signature under it.", go: Some(("Open", || app("reader"))) },
        Tip { sym: "key-round", hue: 0x1e2330, name: "Passwords", words: "A locked list that opens with your face, finger or PIN, and makes strong new ones.", go: Some(("Open", || app("passwords"))) },
        Tip { sym: "zap", hue: 0x5e5ce6, name: "Shortcuts", words: "Several things with one click: a Focus, an app, the volume. Look at the ideas to begin with.", go: Some(("Open", || app("shortcuts"))) },
        Tip { sym: "film", hue: 0xff375f, name: "Simple Cut and Simple Design", words: "A video editor and a design app, both free in the App Store.", go: Some(("Get", || app("store"))) },
        Tip { sym: "mail", hue: 0x2f7df6, name: "Mail", words: "Every mailbox in one window, with a short summary of long letters made right here on your PC.", go: Some(("Open", || app("mail"))) }] },
    Part { name: "Windows and Desktops", sym: "app-window", says: "Many windows, one screen. This keeps them in order.", tips: &[
        Tip { sym: "layout-grid", hue: 0x5e5ce6, name: "Several desktops", words: "Win, Ctrl and D makes a new one, Win, Ctrl and an arrow goes there. Win and Tab shows them all.", go: Some(("Settings", || set("Windows & Hot Corners"))) },
        Tip { sym: "panels-top-left", hue: 0x0a84ff, name: "Drag to an edge", words: "Drag a window to the side of the screen and it takes half of it. A corner gives it a quarter.", go: Some(("Zones", || set("Windows & Hot Corners"))) },
        Tip { sym: "layers", hue: 0x5e5ce6, name: "Hot corners", words: "Push the pointer into a corner of the screen to see all windows, the desktop, or whatever you choose.", go: Some(("Settings", || set("Windows & Hot Corners"))) },
        Tip { sym: "camera", hue: 0x5e5ce6, name: "Pictures of the screen", words: "Win, Shift and S: choose a part of the screen, draw on it, or record it as a film.", go: Some(("Settings", || set("Screenshots & Clipboard"))) },
        Tip { sym: "clipboard", hue: 0x8e8e93, name: "What you copied before", words: "Win and V shows the last things you copied, text and pictures. Pin what you need often.", go: None }] },
    Part { name: "Make It Yours", sym: "palette", says: "It is your PC, so it should look like yours.", tips: &[
        Tip { sym: "contrast", hue: 0x1c1c1e, name: "Colors and glass", words: "Light, dark or by the sun; clear glass or tinted; an accent for everything or for each app its own.", go: Some(("Settings", || set("Appearance"))) },
        Tip { sym: "palette", hue: 0xe0559a, name: "Another look altogether", words: "Twenty looks from many years and systems. Your settings and apps stay the same in all of them.", go: Some(("Themes", || set("Themes"))) },
        Tip { sym: "store", hue: 0x883289, name: "Looks others made", words: "The Theme Store has themes, mods and small apps by other people. They can't see your files or who you are.", go: Some(("Open", || app("themestore"))) },
        Tip { sym: "image", hue: 0x1fb6e6, name: "Wallpapers that change with the day", words: "A picture for the day and one for the night, or one that moves.", go: Some(("Settings", || set("Wallpaper"))) }] },
    Part { name: "Friends", sym: "users", says: "Talk to people without giving your number away.", tips: &[
        Tip { sym: "message-circle", hue: 0x34c759, name: "iSender", words: "Messages that only you and your friends can read. No phone number, no email: a name and a number are enough.", go: Some(("Open", || app("isender"))) },
        Tip { sym: "user", hue: 0x5a6cf0, name: "One account, all your PCs", words: "With a Simple account, your look and your settings are the same everywhere. Locked with a key only you have.", go: Some(("Show", || set("Simple Account"))) },
        Tip { sym: "life-buoy", hue: 0xf0653c, name: "Ask somebody", words: "The community in iSender answers questions about SimpleOS.", go: Some(("Ask", || Cmd::App("isender".into(), "community".into()))) }] },
    Part { name: "Fast and Safe", sym: "shield", says: "Quick, quiet, and nobody looking over your shoulder.", tips: &[
        Tip { sym: "gauge", hue: 0x34c759, name: "Seventy-eight switches", words: "What makes Windows slow or nosy, one switch each, with a plain explanation and a way back.", go: Some(("Settings", || set("Performance"))) },
        Tip { sym: "shield", hue: 0x34c759, name: "SimpleOS Defender", words: "Looks at new programs before they start, beside Windows' own Defender, never in its place.", go: Some(("Settings", || set("Security"))) },
        Tip { sym: "gamepad", hue: 0x3a22c8, name: "Game Mode", words: "While you play, the game comes first and SimpleOS takes a nap. All your games are in one app.", go: Some(("Open", || app("games"))) },
        Tip { sym: "heart", hue: 0x1c1c1e, name: "SimpleCare", words: "Something feels wrong? Let it look for what makes the PC slow, full or unsafe.", go: Some(("Check", || set("SimpleCare & Warranty"))) }] },
];
pub struct Tips { at: usize, seen: f32 }
impl Tips { pub fn new(what: &str) -> Tips { Tips { at: if what == "new" { 1 } else { 0 }, seen: 0. } } }
impl Tool for Tips {
    fn pretend(&mut self) { self.seen = 9. }
    fn act(&mut self, _: &mut Cx, what: &str) { if let Some(n) = what.strip_prefix("part:").and_then(|n| n.parse::<usize>().ok()) { self.at = n.min(PARTS.len() - 1); self.seen = 0. } }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        self.seen += ui.dt.min(0.1);
        let sw = 214.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let mut y = k.q.y + 54.;
        for (i, x) in PARTS.iter().enumerate() {
            if row(ui, hid("tp-s", i), r(p.x + 10., y, p.w - 20., 32.), x.sym, th.accent, x.name, "", self.at == i).clicked && self.at != i { self.at = i; self.seen = 0. }
            y += 33.
        }
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let x = &PARTS[self.at];
        // ---- the one who talks
        let h = r(e.x + 16., e.y + k.bar, e.w - 32., 158.);
        let (a, b) = if th.dark { (rgb(0x35256b), rgb(0x1d1836)) } else { (rgb(0xeee5ff), rgb(0xd8c4ff)) };
        ui.c.rr_grad(h, 18., a, b, true);
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        let on = if ui.cx.cfg.calm() { 1. } else { let t = (self.seen * 3.).min(1.); if t < 1. { ui.m.animating = true } 1. - (1. - t).powi(3) };
        let z = 104. * (0.86 + 0.14 * on);
        ui.cx.icons.app(ui.c, "about", "SimpleOS", "", R::center(h.x + 92., h.cy(), z, z), on, st, dk);
        let bx = h.x + 178.;
        let bw = h.right() - bx - 24.;
        let l = wrap(x.says, F(20., BOLD), bw, 4);
        let bh = l.len() as f32 * 27. + 26.;
        let y0 = h.cy() - bh / 2.;
        ui.c.text(r(bx, y0, bw, 20.), x.name, F(13., SEMI), th.accent, Al::L);
        for (i, t) in l.iter().enumerate() { ui.c.text(r(bx, y0 + 26. + i as f32 * 27., bw, 27.), t, F(20., BOLD), th.text, Al::L); }
        // ---- what there is to know
        let v = r(e.x, h.bottom() + 8., e.w, e.bottom() - h.bottom() - 8.);
        const H: f32 = 86.;
        let id = hid("tp-l", self.at);
        let tot = x.tips.len() as f32 * (H + 8.) + 14.;
        let off = ui.scroll_begin(id, v, tot);
        for (i, t) in x.tips.iter().enumerate() {
            let q = r(e.x + 16., v.y + 6. + i as f32 * (H + 8.) - off, e.w - 32., H);
            ui.c.rr(q, 14., th.group);
            ui.c.stroke(q, 14., 0.7, th.pane_line);
            let s = R::center(q.x + 37., q.cy(), 40., 40.);
            ui.c.rr_grad(s, 10., rgb(t.hue).mix(Col::WHITE, 0.2), rgb(t.hue), false);
            ui.c.sym_w(t.sym, s.cx(), s.cy(), 21., Col::WHITE, 2.);
            let bw = t.go.map_or(0., |g| measure(g.0, F(13., REG)) + 34.);
            let w = q.w - 78. - if bw > 0. { bw + 26. } else { 16. };
            ui.c.text(r(q.x + 72., q.y + 11., w, 20.), t.name, F(14.2, SEMI), th.text, Al::L);
            ui.c.para(r(q.x + 72., q.y + 31., w, 16.4), t.words, F(12.3, REG), th.text2, 16.4, 3, Al::L);
            if let Some((n, f)) = t.go { if ui.button(hid("tp-go", self.at * 20 + i), r(q.right() - bw - 14., q.cy() - 14., bw, 28.), n, false) { ui.cx.send(f()) } }
        }
        ui.scroll_end(id, v, tot)
    }
}
