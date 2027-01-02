//! Make apps for SimpleOS.
//!
//! ```ignore
//! use sse::*;
//!
//! #[derive(Default)]
//! struct Hello { clicks: u32 }
//!
//! impl App for Hello {
//!     fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) {
//!         ui.text(area(0., 40., w, 30.), &format!("{} clicks", self.clicks), Font::new(20.).bold(), ui.ink(), Side::Middle);
//!         if ui.button(1, area(w / 2. - 60., 90., 120., 30.), "Click", true) {
//!             self.clicks += 1
//!         }
//!     }
//! }
//! sse::start!(Hello);
//! ```
//! `draw` runs once for every picture. Draw everything each time, and ask controls right there whether they were
//! used. Colors and controls follow the look somebody chose, so an app fits in everywhere.
#![allow(clippy::too_many_arguments)]

mod raw {
    #[link(wasm_import_module = "sse")]
    extern "C" {
        pub fn color(k: u32) -> u32;
        pub fn dark() -> u32;
        pub fn corner() -> f32;
        pub fn rect(x: f32, y: f32, w: f32, h: f32, r: f32, c: u32);
        pub fn shade(x: f32, y: f32, w: f32, h: f32, r: f32, a: u32, b: u32);
        pub fn outline(x: f32, y: f32, w: f32, h: f32, r: f32, wd: f32, c: u32);
        pub fn circle(x: f32, y: f32, r: f32, c: u32);
        pub fn arc(x: f32, y: f32, r: f32, a: f32, b: f32, wd: f32, c: u32);
        pub fn line(p: *const [f32; 2], n: usize, wd: f32, c: u32);
        pub fn shape(p: *const [f32; 2], n: usize, c: u32);
        pub fn text(p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32, size: f32, wt: u32, c: u32, al: u32) -> f32;
        pub fn para(p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32, size: f32, wt: u32, c: u32) -> f32;
        pub fn measure(p: *const u8, n: usize, size: f32, wt: u32) -> f32;
        pub fn symbol(p: *const u8, n: usize, x: f32, y: f32, size: f32, wd: f32, c: u32);
        pub fn picture(p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32, r: f32) -> u32;
        pub fn clip(x: f32, y: f32, w: f32, h: f32);
        pub fn unclip();
        pub fn button(id: u32, p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32, main: u32) -> u32;
        pub fn tool(id: u32, p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32, on: u32) -> u32;
        pub fn toggle(id: u32, x: f32, y: f32, on: u32) -> u32;
        pub fn slider(id: u32, x: f32, y: f32, w: f32, h: f32, v: f32) -> f32;
        pub fn field(id: u32, p: *mut u8, n: usize, room: usize, hp: *const u8, hn: usize, x: f32, y: f32, w: f32, h: f32, size: f32) -> u32;
        pub fn area(id: u32, x: f32, y: f32, w: f32, h: f32) -> u32;
        pub fn scroll(id: u32, x: f32, y: f32, w: f32, h: f32, tall: f32) -> f32;
        pub fn unscroll(id: u32, x: f32, y: f32, w: f32, h: f32, tall: f32);
        pub fn ease(id: u32, to: f32, rate: f32) -> f32;
        pub fn pointer(y: u32) -> f32;
        pub fn state(k: u32) -> u32;
        pub fn wheel() -> f32;
        pub fn key(k: u32) -> u32;
        pub fn typed(p: *mut u8, room: usize) -> usize;
        pub fn now() -> i64;
        pub fn zone() -> i32;
        pub fn random() -> i64;
        pub fn again(s: f32);
        pub fn part(p: *const u8, n: usize, to: *mut u8, room: usize) -> i32;
        pub fn load(p: *const u8, n: usize, to: *mut u8, room: usize) -> i32;
        pub fn save(p: *const u8, n: usize, from: *const u8, len: usize) -> u32;
        pub fn title(p: *const u8, n: usize);
        pub fn notify(a: *const u8, an: usize, b: *const u8, bn: usize) -> u32;
        pub fn copy(p: *const u8, n: usize) -> u32;
        pub fn open(p: *const u8, n: usize) -> u32;
        pub fn sign_in() -> u32;
        pub fn who(p: *mut u8, room: usize) -> usize;
        pub fn glass(x: f32, y: f32, w: f32, h: f32, r: f32, kind: u32, tint: u32, held: f32);
        pub fn glass_ink(kind: u32) -> u32;
        pub fn glass_button(id: u32, p: *const u8, n: usize, x: f32, y: f32, w: f32, h: f32, how: u32) -> u32;
        pub fn rise(id: u32, open: u32, x: f32, y: f32, w: f32, h: f32) -> f32;
        pub fn settle();
        pub fn panic(p: *const u8, n: usize);
    }
}
/// Red, green, blue and how solid, each 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);
impl Color {
    pub const WHITE: Color = Color(255, 255, 255, 255);
    pub const BLACK: Color = Color(0, 0, 0, 255);
    /// `Color::hex(0x7b4df0)`
    pub const fn hex(v: u32) -> Color {
        Color((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
    }
    /// The same color, `a` times as solid.
    pub fn alpha(self, a: f32) -> Color {
        Color(self.0, self.1, self.2, (self.3 as f32 * a.clamp(0., 1.)) as u8)
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0., 1.)) as u8;
        Color(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2), f(self.3, o.3))
    }
    /// Nothing at all. As the tint of glass it means that the glass keeps its own color.
    pub const CLEAR: Color = Color(0, 0, 0, 0);
    fn of(v: u32) -> Color {
        let b = v.to_be_bytes();
        Color(b[0], b[1], b[2], b[3])
    }
    fn n(self) -> u32 {
        u32::from_be_bytes([self.0, self.1, self.2, self.3])
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}
impl Area {
    pub fn inset(self, d: f32) -> Area {
        area(self.x + d, self.y + d, self.w - 2. * d, self.h - 2. * d)
    }
    pub fn has(self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.x + self.w && p.1 < self.y + self.h
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub size: f32,
    pub weight: u32,
}
impl Font {
    pub const fn new(size: f32) -> Font {
        Font { size, weight: 400 }
    }
    pub const fn light(self) -> Font {
        Font { weight: 300, ..self }
    }
    pub const fn medium(self) -> Font {
        Font { weight: 500, ..self }
    }
    pub const fn bold(self) -> Font {
        Font { weight: 700, ..self }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}
/// Colors of the look somebody chose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Text,
    Soft,
    Faint,
    Accent,
    Window,
    Pane,
    Group,
    Line,
    Hover,
    Selected,
    Toolbar,
}
/// The kinds of glass. SimpleOS draws them, and they follow the look and the glass slider somebody chose. In a look
/// without Liquid Glass they turn into its ordinary panels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Glass {
    /// Milky and easy to read on, as in menus. For bars, cards and everything with words
    #[default]
    Menu,
    /// The clearest. For a few large symbols over pictures
    Clear,
    /// As the Dock: clear, and more colorful
    Dock,
    /// Smoky, as in Control Center. Write on it with `ui.glass_ink(Glass::Control)`, which is white
    Control,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Tab,
    Back,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    /// Ctrl, or Command on a Mac, with a small letter
    With(char),
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub clicked: bool,
    pub over: bool,
    pub held: bool,
    pub double: bool,
    pub right: bool,
}
pub trait App {
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32);
}
pub struct Ui(());
macro_rules! s {
    ($s:expr) => {
        ($s.as_ptr(), $s.len())
    };
}
impl Ui {
    // ---- colors
    pub fn tone(&self, t: Tone) -> Color {
        let c = unsafe { raw::color(t as u32) }.to_be_bytes();
        Color(c[0], c[1], c[2], c[3])
    }
    /// The color of ordinary text
    pub fn ink(&self) -> Color {
        self.tone(Tone::Text)
    }
    pub fn accent(&self) -> Color {
        self.tone(Tone::Accent)
    }
    pub fn dark(&self) -> bool {
        unsafe { raw::dark() != 0 }
    }
    /// How round controls are in this look
    pub fn corner(&self) -> f32 {
        unsafe { raw::corner() }
    }
    // ---- drawing
    pub fn fill(&mut self, a: Area, round: f32, c: Color) {
        unsafe { raw::rect(a.x, a.y, a.w, a.h, round, c.n()) }
    }
    pub fn shade(&mut self, a: Area, round: f32, top: Color, bottom: Color) {
        unsafe { raw::shade(a.x, a.y, a.w, a.h, round, top.n(), bottom.n()) }
    }
    pub fn outline(&mut self, a: Area, round: f32, width: f32, c: Color) {
        unsafe { raw::outline(a.x, a.y, a.w, a.h, round, width, c.n()) }
    }
    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: Color) {
        unsafe { raw::circle(x, y, r, c.n()) }
    }
    /// Part of a ring, from one angle to another
    pub fn arc(&mut self, x: f32, y: f32, r: f32, from: f32, to: f32, width: f32, c: Color) {
        unsafe { raw::arc(x, y, r, from, to, width, c.n()) }
    }
    pub fn line(&mut self, p: &[(f32, f32)], width: f32, c: Color) {
        let p: Vec<[f32; 2]> = p.iter().map(|p| [p.0, p.1]).collect();
        unsafe { raw::line(p.as_ptr(), p.len(), width, c.n()) }
    }
    pub fn shape(&mut self, p: &[(f32, f32)], c: Color) {
        let p: Vec<[f32; 2]> = p.iter().map(|p| [p.0, p.1]).collect();
        unsafe { raw::shape(p.as_ptr(), p.len(), c.n()) }
    }
    /// One line of text. Gives back how wide it is; what doesn't fit is cut with “…”.
    pub fn text(&mut self, a: Area, t: &str, f: Font, c: Color, side: Side) -> f32 {
        let (p, n) = s!(t);
        unsafe { raw::text(p, n, a.x, a.y, a.w, a.h, f.size, f.weight, c.n(), side as u32) }
    }
    /// Text over several lines. Gives back how tall it is.
    pub fn para(&mut self, a: Area, t: &str, f: Font, c: Color) -> f32 {
        let (p, n) = s!(t);
        unsafe { raw::para(p, n, a.x, a.y, a.w, a.h, f.size, f.weight, c.n()) }
    }
    pub fn measure(&self, t: &str, f: Font) -> f32 {
        let (p, n) = s!(t);
        unsafe { raw::measure(p, n, f.size, f.weight) }
    }
    /// One of the shell's own symbols, such as "trash" or "plus"
    pub fn symbol(&mut self, name: &str, x: f32, y: f32, size: f32, c: Color) {
        let (p, n) = s!(name);
        unsafe { raw::symbol(p, n, x, y, size, 1.9, c.n()) }
    }
    /// A picture from the app's own files
    pub fn picture(&mut self, name: &str, a: Area, round: f32) -> bool {
        let (p, n) = s!(name);
        unsafe { raw::picture(p, n, a.x, a.y, a.w, a.h, round) != 0 }
    }
    pub fn clip(&mut self, a: Area, f: impl FnOnce(&mut Ui)) {
        unsafe { raw::clip(a.x, a.y, a.w, a.h) }
        f(self);
        unsafe { raw::unclip() }
    }
    // ---- controls: every one needs a number of its own
    pub fn button(&mut self, id: u32, a: Area, label: &str, main: bool) -> bool {
        let (p, n) = s!(label);
        unsafe { raw::button(id, p, n, a.x, a.y, a.w, a.h, main as u32) != 0 }
    }
    pub fn tool(&mut self, id: u32, a: Area, symbol: &str, on: bool) -> bool {
        let (p, n) = s!(symbol);
        unsafe { raw::tool(id, p, n, a.x, a.y, a.w, a.h, on as u32) != 0 }
    }
    // ---- glass: draw what lies under it first. An app never learns what that looks like through it
    /// A piece of glass with round corners.
    pub fn glass(&mut self, a: Area, round: f32, kind: Glass) {
        self.glass_held(a, round, kind, Color::CLEAR, 0.)
    }
    /// Glass in a color. How solid the color is says how much of it there is: `accent.alpha(0.3)` is a breath.
    pub fn glass_tinted(&mut self, a: Area, round: f32, kind: Glass, tint: Color) {
        self.glass_held(a, round, kind, tint, 0.)
    }
    /// The same with a finger on it, `held` from 0 to 1: it grows a little and lights up. For controls of your own.
    pub fn glass_held(&mut self, a: Area, round: f32, kind: Glass, tint: Color, held: f32) {
        unsafe { raw::glass(a.x, a.y, a.w, a.h, round, kind as u32, tint.n(), held) }
    }
    /// The color for words and symbols on this kind of glass
    pub fn glass_ink(&self, kind: Glass) -> Color {
        Color::of(unsafe { raw::glass_ink(kind as u32) })
    }
    /// A button of glass with round ends. The main one is filled with the accent color.
    pub fn glass_button(&mut self, id: u32, a: Area, label: &str, kind: Glass, main: bool) -> bool {
        let (p, n) = s!(label);
        unsafe { raw::glass_button(id, p, n, a.x, a.y, a.w, a.h, main as u32 | (kind as u32) << 2) != 0 }
    }
    /// A button of glass with a symbol, a circle when `a` is a square
    pub fn glass_tool(&mut self, id: u32, a: Area, symbol: &str, kind: Glass) -> bool {
        let (p, n) = s!(symbol);
        unsafe { raw::glass_button(id, p, n, a.x, a.y, a.w, a.h, 2 | (kind as u32) << 2) != 0 }
    }
    /// Several symbols on one piece of glass, as in toolbars. Uses the numbers from `id` on, one for each symbol, and
    /// gives back which was clicked. Its height is `a.h`; it is as wide as it needs to be, at most `a.w`.
    pub fn glass_tools(&mut self, id: u32, a: Area, symbols: &[&str], kind: Glass) -> Option<usize> {
        let w = (a.h * 1.16).min(a.w / symbols.len().max(1) as f32);
        let all = area(a.x, a.y, w * symbols.len() as f32, a.h);
        self.glass(all, a.h / 2., kind);
        let ink = self.glass_ink(kind);
        let mut hit = None;
        for (i, s) in symbols.iter().enumerate() {
            let q = area(a.x + i as f32 * w, a.y, w, a.h);
            let t = self.touch(id + i as u32, q);
            if t.over { self.fill(q.inset(3.), (a.h - 6.) / 2., ink.alpha(if t.held { 0.18 } else { 0.09 })) }
            self.symbol(s, q.x + w / 2., q.y + a.h / 2., (a.h * 0.48).min(22.), ink);
            if t.clicked { hit = Some(i) }
        }
        hit
    }
    /// A card: glass with room inside. `f` gets the area for what stands on it.
    pub fn glass_card(&mut self, a: Area, kind: Glass, f: impl FnOnce(&mut Ui, Area)) {
        self.glass(a, 20f32.min(a.w.min(a.h) / 2.), kind);
        f(self, a.inset(16.))
    }
    /// A list of pages at the side: symbol and name. Uses the numbers from `id` on. True when another one was chosen.
    pub fn glass_sidebar(&mut self, id: u32, a: Area, rows: &[(&str, &str)], chosen: &mut usize) -> bool {
        self.glass(a, 18f32.min(a.w / 2.), Glass::Menu);
        let (ink, accent, was) = (self.glass_ink(Glass::Menu), self.accent(), *chosen);
        for (i, (s, name)) in rows.iter().enumerate() {
            let q = area(a.x + 8., a.y + 8. + i as f32 * 32., a.w - 16., 30.);
            if q.y + q.h > a.y + a.h { break }
            let t = self.touch(id + i as u32, q);
            let on = *chosen == i;
            if on { self.fill(q, 9., accent) } else if t.over { self.fill(q, 9., ink.alpha(0.08)) }
            let c = if on { Color::WHITE } else { ink };
            self.symbol(s, q.x + 17., q.y + 15., 16., if on { c } else { accent });
            self.text(area(q.x + 33., q.y, q.w - 40., q.h), name, Font::new(13.), c, Side::Left);
            if t.clicked { *chosen = i }
        }
        *chosen != was
    }
    /// Something above everything else, such as a question. It comes up as such windows do on macOS 27, and while it is
    /// there nothing under it can be clicked. Call it last, and in every picture; Esc and a click beside it close it.
    /// `f` gets the area for what stands on it.
    pub fn glass_popup(&mut self, id: u32, open: &mut bool, a: Area, f: impl FnOnce(&mut Ui, Area, &mut bool)) {
        let up = unsafe { raw::rise(id, *open as u32, a.x, a.y, a.w, a.h) };
        if up <= 0. {
            return;
        }
        self.glass(a, 26f32.min(a.w.min(a.h) / 2.), Glass::Menu);
        f(self, a.inset(20.), open);
        if up >= 1. && (self.key(Key::Esc) || self.pressed() && !a.has(self.pointer())) {
            *open = false
        }
        unsafe { raw::settle() }
    }
    /// A switch whose right edge is at `x` and whose middle is at `y`
    pub fn toggle(&mut self, id: u32, x: f32, y: f32, on: &mut bool) -> bool {
        let c = unsafe { raw::toggle(id, x, y, *on as u32) != 0 };
        *on ^= c;
        c
    }
    /// From 0 to 1
    pub fn slider(&mut self, id: u32, a: Area, v: &mut f32) -> bool {
        let n = unsafe { raw::slider(id, a.x, a.y, a.w, a.h, *v) };
        let c = n != *v;
        *v = n;
        c
    }
    /// A line to type in. Gives back whether Enter was pressed.
    pub fn field(&mut self, id: u32, a: Area, t: &mut String, hint: &str, size: f32) -> bool {
        let n = t.len();
        let mut b = std::mem::take(t).into_bytes();
        b.resize(n + 4096, 0);
        let (hp, hn) = s!(hint);
        let e = unsafe { raw::field(id, b.as_mut_ptr(), n, b.len(), hp, hn, a.x, a.y, a.w, a.h, size) };
        b.truncate((e & 0x3fff_ffff) as usize);
        *t = String::from_utf8(b).unwrap_or_default();
        e >> 30 & 1 == 1
    }
    /// Any area can be clicked
    pub fn touch(&mut self, id: u32, a: Area) -> Touch {
        let b = unsafe { raw::area(id, a.x, a.y, a.w, a.h) };
        let f = |n: u32| b >> n & 1 == 1;
        Touch { clicked: f(0), over: f(1), held: f(2), double: f(3), right: f(4) }
    }
    /// `tall` is the height of everything inside; `f` gets the y where that begins.
    pub fn scroll(&mut self, id: u32, a: Area, tall: f32, f: impl FnOnce(&mut Ui, f32)) {
        let o = unsafe { raw::scroll(id, a.x, a.y, a.w, a.h, tall) };
        f(self, a.y - o);
        unsafe { raw::unscroll(id, a.x, a.y, a.w, a.h, tall) }
    }
    /// Moves smoothly towards `to`
    pub fn ease(&mut self, id: u32, to: f32, speed: f32) -> f32 {
        unsafe { raw::ease(id, to, speed) }
    }
    // ---- mouse and keyboard
    pub fn pointer(&self) -> (f32, f32) {
        unsafe { (raw::pointer(0), raw::pointer(1)) }
    }
    pub fn down(&self) -> bool {
        unsafe { raw::state(0) != 0 }
    }
    pub fn pressed(&self) -> bool {
        unsafe { raw::state(1) != 0 }
    }
    pub fn shift(&self) -> bool {
        unsafe { raw::state(4) != 0 }
    }
    pub fn focused(&self) -> bool {
        unsafe { raw::state(5) != 0 }
    }
    pub fn wheel(&self) -> f32 {
        unsafe { raw::wheel() }
    }
    pub fn key(&self, k: Key) -> bool {
        let n = match k {
            Key::Up => 0,
            Key::Down => 1,
            Key::Left => 2,
            Key::Right => 3,
            Key::Enter => 4,
            Key::Esc => 5,
            Key::Tab => 6,
            Key::Back => 7,
            Key::Delete => 8,
            Key::Home => 9,
            Key::End => 10,
            Key::PageUp => 11,
            Key::PageDown => 12,
            Key::With(c) => 100 + c as u32,
        };
        unsafe { raw::key(n) != 0 }
    }
    /// What was typed since the last picture
    pub fn typed(&self) -> String {
        let mut b = [0u8; 256];
        let n = unsafe { raw::typed(b.as_mut_ptr(), b.len()) }.min(b.len());
        String::from_utf8_lossy(&b[..n]).into_owned()
    }
    /// Asks for another picture after this many seconds, 0 for right away
    pub fn again(&mut self, seconds: f32) {
        unsafe { raw::again(seconds) }
    }
    // ---- what an app has to ask for in its description
    pub fn title(&mut self, t: &str) {
        let (p, n) = s!(t);
        unsafe { raw::title(p, n) }
    }
    pub fn notify(&mut self, title: &str, body: &str) -> bool {
        let ((a, an), (b, bn)) = (s!(title), s!(body));
        unsafe { raw::notify(a, an, b, bn) != 0 }
    }
    /// Asks somebody to sign in with Simple. Only right after a click, and only with `"account"` among the app's asks.
    pub fn sign_in(&mut self) -> bool {
        unsafe { raw::sign_in() != 0 }
    }
    /// Who is signed in: the name with its number, and an id that is always the same for this person in this app and
    /// different in every other. None until they said yes, and again after they took it back.
    pub fn who(&mut self) -> Option<(String, String)> {
        let mut b = [0u8; 400];
        let n = unsafe { raw::who(b.as_mut_ptr(), b.len()) }.min(b.len());
        let s = std::str::from_utf8(&b[..n]).ok()?;
        s.split_once('\n').map(|(a, b)| (a.into(), b.into()))
    }
    /// Only right after a click
    pub fn copy(&mut self, t: &str) -> bool {
        let (p, n) = s!(t);
        unsafe { raw::copy(p, n) != 0 }
    }
    /// Only right after a click, and only https addresses
    pub fn open(&mut self, address: &str) -> bool {
        let (p, n) = s!(address);
        unsafe { raw::open(p, n) != 0 }
    }
}
/// Milliseconds since 1970
pub fn now() -> i64 {
    unsafe { raw::now() }
}
/// Minutes the clock on the wall is ahead of world time
pub fn zone() -> i32 {
    unsafe { raw::zone() }
}
pub fn random() -> u64 {
    unsafe { raw::random() as u64 }
}
fn read(f: impl Fn(*mut u8, usize) -> i32) -> Option<Vec<u8>> {
    let n = usize::try_from(f(std::ptr::null_mut(), 0)).ok()?;
    let mut b = vec![0; n];
    f(b.as_mut_ptr(), n);
    Some(b)
}
/// One of the files that came with the app
pub fn part(name: &str) -> Option<Vec<u8>> {
    read(|p, n| unsafe { raw::part(name.as_ptr(), name.len(), p, n) })
}
/// What `save` put away under this name, also after a restart
pub fn load(name: &str) -> Option<Vec<u8>> {
    read(|p, n| unsafe { raw::load(name.as_ptr(), name.len(), p, n) })
}
/// Names are small letters, digits, - and _. An app has 16 MB in all.
pub fn save(name: &str, data: &[u8]) -> bool {
    unsafe { raw::save(name.as_ptr(), name.len(), data.as_ptr(), data.len()) != 0 }
}
#[doc(hidden)]
pub fn _run<T: App + Default>(slot: &mut Option<T>, w: f32, h: f32) {
    if slot.is_none() {
        std::panic::set_hook(Box::new(|i| {
            let s = i.to_string();
            unsafe { raw::panic(s.as_ptr(), s.len()) }
        }));
        *slot = Some(T::default())
    }
    slot.as_mut().unwrap().draw(&mut Ui(()), w, h)
}
/// Names the type that is the app.
#[macro_export]
macro_rules! start {
    ($t:ty) => {
        #[no_mangle]
        pub extern "C" fn sse_draw(w: f32, h: f32) {
            static mut APP: Option<$t> = None;
            // an app has one thread and is never drawn twice at once
            $crate::_run(unsafe { &mut *(&raw mut APP) }, w, h)
        }
    };
}
