//! The everyday apps. Each is a `Tool` that draws the inside of a window; the window itself, its bar, menus,
//! questions and the files they keep are the same for all of them.
use super::window;
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::path::PathBuf;

#[path = "suite/notes.rs"]
pub mod notes;
#[path = "suite/plans.rs"]
pub mod plans;
#[path = "suite/people.rs"]
pub mod people;
#[path = "suite/sky.rs"]
pub mod sky;
#[path = "suite/music.rs"]
pub mod music;
#[path = "suite/photos.rs"]
pub mod photos;
#[path = "suite/passwords.rs"]
pub mod passwords;
#[path = "suite/recorder.rs"]
pub mod recorder;
#[path = "suite/camera.rs"]
pub mod camera;
#[path = "suite/games.rs"]
pub mod games;
#[path = "suite/tips.rs"]
pub mod tips;
#[path = "suite/reader.rs"]
pub mod reader;
#[path = "suite/design.rs"]
pub mod design;
#[path = "suite/cut.rs"]
pub mod cut;
#[path = "suite/store.rs"]
pub mod store;
#[path = "suite/player.rs"]
pub mod player;
#[path = "suite/text.rs"]
pub mod text;
#[path = "suite/shortcuts.rs"]
pub mod shortcuts;
#[path = "suite/drop.rs"]
pub mod drop;

pub trait Tool {
    /// Fills the window. `k` has where things are.
    fn draw(&mut self, ui: &mut Ui, k: &Kit);
    /// Something was chosen in one of its menus, or came from outside.
    fn act(&mut self, _cx: &mut Cx, _what: &str) {}
    /// A sheet over the window. It gets the pointer; the rest doesn't. Says whether it stays.
    fn sheet(&mut self, _ui: &mut Ui, _k: &Kit) -> bool { false }
    fn has_sheet(&self) -> bool { false }
    /// News from a thread of its own
    fn fresh(&mut self) -> bool { false }
    /// About to be closed
    fn bye(&mut self) {}
    /// Its window's title, where it isn't the app's name
    fn title(&self) -> Option<String> { None }
    /// Made-up contents for pictures of the window
    fn pretend(&mut self) {}
}
/// Where the parts of the window are.
#[derive(Clone, Copy)]
pub struct Kit {
    pub q: R,
    /// The middle of the bar along the top, and how high it is
    pub cy: f32,
    pub bar: f32,
    /// Room the window's own buttons take on the left and on the right
    pub left: f32,
    pub right: f32,
}
type Make = fn(&mut Cx, &str) -> Box<dyn Tool>;
pub struct App {
    pub key: &'static str,
    pub name: &'static str,
    pub size: (f32, f32),
    pub make: Make,
}
pub const ALL: &[App] = &[
    App { key: "notes", name: "Notes", size: (980., 640.), make: |_, w| Box::new(notes::Notes::new(w)) },
    App { key: "reminders", name: "Reminders", size: (880., 620.), make: |_, w| Box::new(plans::Todo::new(w)) },
    App { key: "calendar", name: "Calendar", size: (1080., 720.), make: |_, w| Box::new(plans::Cal::new(w)) },
    App { key: "contacts", name: "Contacts", size: (820., 580.), make: |_, w| Box::new(people::People::new(w)) },
    App { key: "weather", name: "Weather", size: (980., 680.), make: |cx, _| Box::new(sky::Sky::new(cx)) },
    App { key: "music", name: "Music", size: (1000., 660.), make: |_, w| Box::new(music::Music::new(w)) },
    App { key: "photos", name: "Photos", size: (1080., 700.), make: |_, w| Box::new(photos::Photos::new(w)) },
    App { key: "reader", name: "Reader", size: (960., 740.), make: |_, w| Box::new(reader::Reader::new(w)) },
    App { key: "passwords", name: "Passwords", size: (860., 600.), make: |_, w| Box::new(passwords::Passwords::new(w)) },
    App { key: "voice", name: "Recorder", size: (820., 560.), make: |_, w| Box::new(recorder::Recorder::new(w)) },
    App { key: "camera", name: "Camera", size: (820., 600.), make: |_, w| Box::new(camera::Camera::new(w)) },
    App { key: "games", name: "Games", size: (920., 640.), make: |_, w| Box::new(games::Games::new(w)) },
    App { key: "tips", name: "Tips", size: (860., 660.), make: |_, w| Box::new(tips::Tips::new(w)) },
    App { key: "design", name: "Simple Design", size: (1240., 800.), make: |_, w| Box::new(design::Design::new(w)) },
    App { key: "cut", name: "Simple Cut Professional", size: (1240., 800.), make: |_, w| Box::new(cut::Cut::new(w)) },
    App { key: "store", name: "App Store", size: (1180., 724.), make: |_, w| Box::new(store::Store::new(w)) },
    App { key: "video", name: "Simple Player", size: (1100., 700.), make: |_, w| Box::new(player::Films::new(w)) },
    App { key: "shortcuts", name: "Shortcuts", size: (940., 640.), make: |_, w| Box::new(shortcuts::Short::new(w)) },
    App { key: "drop", name: "Simple Drop", size: (680., 600.), make: |_, w| Box::new(drop::Drops::new(w)) },
    App { key: "text", name: "Text Editor", size: (860., 640.), make: |_, w| Box::new(text::Text::new(w)) },
];
/// Which of them is made for a file, going by its ending.
pub fn made_for(path: &str) -> Option<&'static App> {
    let x = path.rsplit_once('.')?.1.to_lowercase();
    let x = x.as_str();
    app(match x {
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "webp" | "gif" | "bmp" | "tif" | "tiff" => "photos",
        x if reader::ENDS.contains(&x) => "reader",
        x if music::ENDS.contains(&x) => "music",
        "ics" => "calendar",
        "simpledesign" => "design",
        "simplecut" => "cut",
        "vcf" => "contacts",
        "txt" | "log" | "csv" | "ini" => "text",
        x if !x.contains(['/', '\\']) && text::kind(path) != text::Kind::Plain => "text",
        _ => return None,
    })
}
/// The line in a file's menu that opens it there.
pub fn open_in(path: &str) -> Option<Item> { made_for(path).map(|a| Item::new(&format!("Open in {}", a.name), Cmd::App(a.key.into(), format!("file:{path}")))) }
pub fn app(k: &str) -> Option<&'static App> { ALL.iter().find(|a| a.key == k) }

pub struct Suite {
    pub app: &'static App,
    pub tool: Box<dyn Tool>,
}
impl Suite {
    pub fn new(cx: &mut Cx, k: &str, what: &str) -> Option<Suite> {
        let app = app(k)?;
        Some(Suite { app, tool: (app.make)(cx, what) })
    }
    pub fn title(&self) -> String { self.tool.title().unwrap_or(self.app.name.into()) }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, if th.gate() { th.pane } else { th.win });
        let (left, right) = ui.button_room(true);
        let k = Kit { q, cy: q.y + 26.5, bar: 52., left: if left > 0. { left + 8. } else { 0. }, right };
        let real = ui.i;
        static CALM: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
        let over = self.tool.has_sheet();
        if over { ui.i = CALM.get_or_init(|| Input { focused: true, ..Default::default() }) }
        self.tool.draw(ui, &k);
        // an app may be dark whatever everything else is
        let out = ui.buttons(q, q.y + if right > 0. { 16. } else { 26.5 }, real.focused, true);
        ui.cx.th = th.clone();
        ui.i = real;
        if over {
            ui.c.rect(q, Col::BLACK.a(if th.dark { 0.42 } else { 0.22 }));
            if !self.tool.sheet(ui, &k) { ui.m.focus = 0 }
        }
        window::end(ui, q);
        if over { return 0 }
        if out == 0 && ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, k.bar).has(ui.i.mouse) {
            if ui.i.dbl { return 3 }
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.i.focused && ui.key(Key::Cmd('w')) { return 1 }
        out
    }
}
/// Something an app wants done by itself, through a menu.
pub fn todo(app: &str, what: &str) -> Cmd { Cmd::App("suite".into(), format!("{app}\n{what}")) }

// ---------------------------------------------------------------- files

pub fn folder() -> PathBuf {
    let d = crate::config::dir().join("apps");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn load<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    let p = folder().join(format!("{name}.json"));
    // the last good copy steps in for one that was cut off
    let read = |p: &std::path::Path| std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok());
    read(&p).or_else(|| read(&p.with_extension("old"))).unwrap_or_default()
}
pub fn save<T: serde::Serialize>(name: &str, v: &T) -> bool {
    let Ok(b) = serde_json::to_vec(v) else { return false };
    let p = folder().join(format!("{name}.json"));
    let t = p.with_extension("new");
    if std::fs::write(&t, b).is_err() { return false }
    let _ = std::fs::rename(&p, p.with_extension("old"));
    std::fs::rename(&t, &p).is_ok()
}
/// A number nothing else has.
pub fn id() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    crate::clock::millis() as u64 * 1000 + N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 1000
}

// ---------------------------------------------------------------- parts every app has

/// A symbol in the bar. Several next to each other share one piece of glass.
pub fn key(ui: &mut Ui, id: u64, q: R, s: &str, ink: Col, on: bool) -> bool {
    let k = ui.click(id, q);
    let th = ui.cx.th.clone();
    if on && (k.hover || k.held) { ui.c.rr(R::center(q.cx(), q.cy(), (q.w - 5.).min(31.), 31.), if th.liquid { 15.5 } else { th.ctl_r.min(8.) }, th.text.a(if k.held { 0.13 } else { 0.06 })) }
    ui.c.sym_w(s, q.cx(), q.cy(), 18.5, if on { ink } else { ink.a(0.36) }, 1.85);
    k.clicked && on
}
/// A group of symbols that ends at `x`, and moves `x` to its left. Says which one was clicked.
pub fn group(ui: &mut Ui, x: &mut f32, cy: f32, id: &str, l: &[(&str, bool)]) -> Option<usize> {
    let w = if l.len() == 1 { 36. } else { l.len() as f32 * 37. + 2. };
    let b = r(*x - w, cy - 18., w, 36.);
    *x -= w + 8.;
    window::capsule(ui, b);
    let ink = ui.cx.th.text.a(if ui.i.focused { 1. } else { 0.55 });
    let mut hit = None;
    for (i, (s, on)) in l.iter().enumerate() {
        let c = r(b.x + i as f32 * w / l.len() as f32, b.y, w / l.len() as f32, b.h);
        if i > 0 { ui.c.rect(r(c.x, cy - 10., 0.8, 20.), ink.a(0.16)) }
        if key(ui, hid(id, i), c, s, ink, *on) { hit = Some(i) }
    }
    hit
}
/// The search field in the bar, ending at `x`.
pub fn search(ui: &mut Ui, x: &mut f32, cy: f32, id: u64, s: &mut String, w: f32) -> bool {
    let b = r(*x - w, cy - 18., w, 36.);
    *x -= w + 8.;
    let th = ui.cx.th.clone();
    if th.liquid { window::capsule(ui, b) } else { ui.c.rr(b, th.ctl_r.min(8.), th.ctl) }
    ui.c.sym_w("search", b.x + 18., cy, 15., th.text2, 2.2);
    ui.field(id, r(b.x + 24., b.y + 3., b.w - 34., 30.), s, "Search", F(13., REG), true).0
}
/// A row in a sidebar. `n` stands at its end.
pub fn row(ui: &mut Ui, id: u64, b: R, sym: &str, tint: Col, name: &str, n: &str, on: bool) -> Resp {
    let th = ui.cx.th.clone();
    let k = ui.click(id, b);
    let awake = ui.i.focused;
    if on { ui.c.rr(b, th.side_sel_r.clamp(4., 8.), th.text.a(if awake { 0.125 } else { 0.06 })) } else if k.hover { ui.c.rr(b, th.side_sel_r.clamp(4., 8.), th.text.a(0.04)) }
    let mut x = b.x + 10.;
    if !sym.is_empty() { ui.c.sym_w(sym, b.x + 19., b.cy(), 17., if awake { tint } else { th.text.a(0.5) }, 1.9); x = b.x + 36. }
    let f = F(13.2, if on { SEMI } else { MED });
    let w = b.right() - x - if n.is_empty() { 8. } else { 14. + measure(n, F(12., REG)) };
    ui.c.text(r(x, b.y, w, b.h), &fit(name, f, w, true), f, if awake { th.text } else { th.text.a(0.62) }, Al::L);
    if !n.is_empty() { ui.c.text(r(b.right() - 60., b.y, 50., b.h), n, F(12., REG), th.text2, Al::Rt); }
    k
}
pub fn heading(ui: &mut Ui, x: f32, y: f32, w: f32, t: &str) {
    let c = ui.cx.th.text3.a(if ui.i.focused { 1.25 } else { 1.05 });
    ui.c.text(r(x, y, w, 20.), &fit(t, F(11.2, BOLD), w, false), F(11.2, BOLD), c, Al::L);
}
/// Opens a menu under `q`.
pub fn drop_down(ui: &mut Ui, q: R, l: Vec<Item>) {
    let (x, y) = ui.to_screen(q.x, q.bottom() + 5.);
    ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))))
}
/// Opens a menu where the pointer is.
pub fn here(ui: &mut Ui, l: Vec<Item>) {
    let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
    ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))))
}
/// The panel a sheet is on.
pub fn leaf(ui: &mut Ui, q: R, w: f32, h: f32, title: &str) -> R {
    let th = ui.cx.th.clone();
    let p = R::center(q.cx(), q.cy() - 6., w.min(q.w - 40.), h.min(q.h - 40.));
    let k = th.win_r.max(12.);
    ui.c.shadow(p, k, 30., 10., Col::BLACK.a(0.40));
    ui.c.rr(p, k, if th.gate() { th.pane } else { th.win });
    ui.c.stroke(p, k, 0.7, th.text.a(0.12));
    if !title.is_empty() { ui.c.text(r(p.x + 24., p.y + 16., p.w - 48., 24.), title, F(15., BOLD), th.text, Al::L); }
    p
}
/// Cancel and the blue button at the foot of a sheet: Some(true) for the blue one.
pub fn answer(ui: &mut Ui, p: R, yes: &str, can: bool) -> Option<bool> {
    let w = (measure(yes, F(13., REG)) + 30.).max(76.);
    if ui.button(hid("sheet-no", 0), r(p.right() - w - 110., p.bottom() - 44., 82., 27.), "Cancel", false) || ui.key(Key::Esc) { return Some(false) }
    if ui.button(hid("sheet-yes", 0), r(p.right() - w - 20., p.bottom() - 44., w, 27.), yes, can) && can { return Some(true) }
    None
}
/// A name and a field beside it.
pub fn line(ui: &mut Ui, id: u64, x: f32, y: f32, w: f32, name: &str, s: &mut String, hint: &str) -> (bool, bool) {
    let th = ui.cx.th.clone();
    ui.c.text(r(x, y, 96., 28.), name, F(13., REG), th.text2, Al::Rt);
    ui.field(id, r(x + 106., y, w - 106., 28.), s, hint, F(13., REG), false)
}
/// Nothing here yet.
pub fn empty(ui: &mut Ui, q: R, t: &str, sub: &str) {
    let th = ui.cx.th.clone();
    ui.c.text(R::center(q.cx(), q.cy() - 14., q.w - 20., 26.), t, F(17., SEMI), th.text3, Al::C);
    if !sub.is_empty() { ui.c.para(R::center(q.cx(), q.cy() + 16., (q.w - 60.).min(360.), 18.), sub, F(12.6, REG), th.text3, 18., 3, Al::C); }
}
/// The backdrop of the bar along the top, right of the sidebar.
pub fn top(ui: &mut Ui, q: R, bar: f32) {
    let th = ui.cx.th.clone();
    if !th.liquid { window::bar(ui, r(q.x, q.y, q.w, bar)); return }
    if th.dark { ui.c.rect(r(q.x, q.y, q.w, bar), Col::WHITE.a(0.035)) }
    ui.c.rect(r(q.x, q.y + bar, q.w, 0.7), th.sep)
}
pub fn name(ui: &mut Ui, x: f32, q: R, w: f32, t: &str, sub: &str) {
    let th = ui.cx.th.clone();
    let c = if ui.i.focused { th.text } else { th.text3.a(1.1) };
    let y = if sub.is_empty() { q.y + 16.5 } else { q.y + 10. };
    ui.c.text(r(x, y, w, 20.), &fit(t, F(13.6, BOLD), w, false), F(13.6, BOLD), c, Al::L);
    if !sub.is_empty() { ui.c.text(r(x, q.y + 26.5, w, 16.), &fit(sub, F(11.3, REG), w, false), F(11.3, REG), if ui.i.focused { th.text2 } else { th.text3 }, Al::L); }
}
/// The colors lists, calendars and notes can have.
pub const HUES: [(&str, u32); 8] = [("Red", 0xf0453f), ("Orange", 0xf78a1d), ("Yellow", 0xf5c21b), ("Green", 0x4cb34a), ("Teal", 0x2fa9b8), ("Blue", 0x2f7df6), ("Purple", 0x9a56d6), ("Gray", 0x8b8e95)];
pub fn hues(ui: &mut Ui, id: &str, x: f32, cy: f32, now: &mut u32) {
    for (i, h) in HUES.iter().enumerate() {
        let (x, c) = (x + 9. + i as f32 * 25., rgb(h.1));
        ui.c.circle(x, cy, 8.5, c);
        if *now == h.1 { ui.c.ring(x, cy, 11.2, 1.8, c) }
        if ui.click(hid(id, i), R::center(x, cy, 24., 24.)).clicked { *now = h.1 }
    }
}
pub fn mac(ui: &Ui) -> bool { ui.cx.th.fam == Fam::Mac }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_find_their_app() {
        let k = |p: &str| made_for(p).map(|a| a.key);
        assert_eq!(["a.JPG", "b.pdf", "c.flac", "d.ics", "e.vcf", "f.rs", "g.txt", "README.md"].map(k), [Some("photos"), Some("reader"), Some("music"), Some("calendar"), Some("contacts"), Some("text"), Some("text"), Some("text")]);
        assert_eq!(["x.exe", "C:\\a.b\\file", "none"].map(k), [None; 3]);
        // every one of them has a name for the Dock and a picture
        for a in ALL { assert!(crate::sys::APPS.iter().any(|x| *x == (a.key, a.name)) && crate::sys::CORE.contains(&a.key) && crate::tiles::known(a.key), "{}", a.key) }
    }
}

/// Drives a window with a pointer and keys that are made up.
#[cfg(test)]
pub mod rig {
    use super::*;
    pub struct Rig { pub cx: Cx, c: Canvas, m: Mem, pub i: Input, pub w: f32, pub h: f32 }
    impl Rig {
        pub fn new(w: f32, h: f32) -> Rig {
            let cfg = crate::config::Config { reduce_motion: true, ..Default::default() };
            let th = crate::theme::Theme::new(&cfg);
            let wall = Backdrop::new(&std::sync::Arc::new(Pixmap::new(64, 40).unwrap()), 0., 0., 4.);
            let cx = Cx { th, cfg, sys: Sys::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (1440., 900.), scale: 1., picture: None, runner: None, mods: Default::default() };
            Rig { cx, c: Canvas::new(w as u32, h as u32, 1.), m: Mem::default(), i: Input { focused: true, inside: true, ..Default::default() }, w, h }
        }
        pub fn frame(&mut self, t: &mut dyn Tool) {
            let bd = self.cx.wall.clone();
            let mut ui = Ui::new(&mut self.c, &self.i, &mut self.m, &mut self.cx, 0.03, bd);
            let k = Kit { q: r(0., 0., self.w, self.h), cy: 26., bar: 52., left: 80., right: 0. };
            t.draw(&mut ui, &k);
            ui.finish();
            self.i.end()
        }
        pub fn key(&mut self, t: &mut dyn Tool, k: Key) { self.i.keys.push(k); self.frame(t) }
        pub fn typed(&mut self, t: &mut dyn Tool, s: &str) { for c in s.chars() { self.i.text.push(c); self.frame(t) } }
        pub fn press(&mut self, t: &mut dyn Tool, p: (f32, f32)) { self.i.mouse = p; self.frame(t); (self.i.down, self.i.pressed) = (true, true); self.frame(t) }
        pub fn go(&mut self, t: &mut dyn Tool, p: (f32, f32)) { self.i.mouse = p; self.frame(t) }
        pub fn let_go(&mut self, t: &mut dyn Tool) { (self.i.down, self.i.released) = (false, true); self.frame(t); self.frame(t) }
        pub fn click(&mut self, t: &mut dyn Tool, p: (f32, f32)) { self.press(t, p); self.let_go(t) }
        pub fn drag(&mut self, t: &mut dyn Tool, a: (f32, f32), b: (f32, f32)) { self.press(t, a); for k in 1..=6 { let u = k as f32 / 6.; self.go(t, (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)) } self.let_go(t) }
    }
}
