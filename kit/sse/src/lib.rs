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
