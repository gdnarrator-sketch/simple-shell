//! The inside of the sealed box: how our own `.sse` apps reach the shell. There is nothing else they could reach.
use crate::bridge::*;
use crate::config::Config;
use crate::gfx::*;
use crate::record::{Keep, Op};
use crate::sender::engine::{Do, Engine, View};
use crate::sys::{Cmd, Popup};
use crate::ui::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

#[link(wasm_import_module = "own")]
extern "C" {
    fn own_measure(p: *const u8, n: usize, size: f32, weight: u32) -> f32;
    fn own_ask(p: *const u8, n: usize) -> i32;
    fn own_take(p: *mut u8, n: usize);
    fn own_picture(id: u32, w: u32, h: u32, p: *const u8);
    fn own_forget(id: u32);
    fn own_strokes(p: *const u8, n: usize);
    fn own_answer(p: *const u8, n: usize);
    fn own_now() -> i64;
    fn own_zone(at: i64) -> i32;
    fn own_random(p: *mut u8, n: usize);
    fn own_panic(p: *const u8, n: usize);
}
pub fn now() -> i64 {
    unsafe { own_now() }
}
pub fn zone(at: i64) -> i32 {
    unsafe { own_zone(at) }
}
/// Asks the shell for something by name. None when there is no answer.
pub fn ask(what: &str, more: &str) -> Option<Vec<u8>> {
    let q = format!("{what}\n{more}");
    unsafe {
        let n = own_ask(q.as_ptr(), q.len());
        if n < 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        own_take(b.as_mut_ptr(), b.len());
        Some(b)
    }
}
pub fn ask_text(what: &str, more: &str) -> Option<String> {
    ask(what, more).and_then(|b| String::from_utf8(b).ok())
}
pub fn ask_json<T: serde::de::DeserializeOwned>(what: &str, more: &str) -> Option<T> {
    ask(what, more).and_then(|b| serde_json::from_slice(&b).ok())
}
/// A picture: its size, then its pixels.
pub fn pixels(what: &str, more: &str) -> Option<Pixmap> {
    let b = ask(what, more)?;
    let n = |i: usize| b.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let mut p = Pixmap::new(n(0)?, n(4)?)?;
    (p.data().len() == b.len() - 8).then(|| p.data_mut().copy_from_slice(&b[8..]))?;
    Some(p)
}
thread_local! {
    static OPS: RefCell<Vec<Op>> = const { RefCell::new(vec![]) };
    static WIDTHS: RefCell<HashMap<(String, u32, u16), f32>> = RefCell::default();
    /// Pictures the shell has, by where they are here, and when they were last used
    static SENT: RefCell<HashMap<u32, (Keep, u32)>> = RefCell::default();
    static WORDS: RefCell<HashMap<String, Option<String>>> = RefCell::default();
    static DOS: RefCell<Vec<Do>> = const { RefCell::new(vec![]) };
}
pub fn log(op: Op) {
    OPS.with(|o| o.borrow_mut().push(op))
}
pub fn send(d: Do) {
    DOS.with(|l| l.borrow_mut().push(d))
}
pub fn measure(s: &str, f: F) -> f32 {
    if s.is_empty() {
        return 0.;
    }
    WIDTHS.with(|m| {
        let mut m = m.borrow_mut();
        let k = (s.to_string(), f.0.to_bits(), f.1);
        if let Some(w) = m.get(&k) {
            return *w;
        }
        let w = unsafe { own_measure(s.as_ptr(), s.len(), f.0, f.1 as u32) };
        if m.len() > 6000 {
            m.clear()
        }
        m.insert(k, w);
        w
    })
}
/// These words in the language of the person. The shell has the book.
pub fn say(s: &str) -> std::borrow::Cow<'_, str> {
    WORDS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 5000 { m.clear() }
        if !m.contains_key(s) { m.insert(s.into(), ask_text("tr", s).filter(|t| t != s)); }
        m[s].clone().map_or(std::borrow::Cow::Borrowed(s), std::borrow::Cow::Owned)
    })
}
fn random(b: &mut [u8]) -> Result<(), getrandom::Error> {
    unsafe { own_random(b.as_mut_ptr(), b.len()) }
    Ok(())
}
getrandom::register_custom_getrandom!(random);

/// One of our windows, whichever it is.
pub trait Front {
    /// Changes settings, rather than only asking for a few things
    const DEEP: bool = false;
    fn open(e: Arc<Engine>, what: &str) -> Self;
    fn go(&mut self, what: &str);
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8;
    fn watching(&self) -> Option<String>;
}
impl Front for crate::views::sender::Sender {
    fn open(e: Arc<Engine>, what: &str) -> Self {
        crate::views::sender::Sender::new(e, what)
    }
    fn go(&mut self, what: &str) {
        crate::views::sender::Sender::go(self, what)
    }
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        crate::views::sender::Sender::draw(self, ui, w, h)
    }
    fn watching(&self) -> Option<String> {
        self.watched()
    }
}
impl Front for crate::views::settings::Settings {
    const DEEP: bool = true;
    fn open(_: Arc<Engine>, what: &str) -> Self {
        crate::views::settings::Settings::new(what)
    }
    fn go(&mut self, what: &str) {
        self.show(what)
    }
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        crate::views::settings::Settings::draw(self, ui, w, h)
    }
    fn watching(&self) -> Option<String> {
        None
    }
}
pub struct Run<T> {
    v: T,
    e: Arc<Engine>,
    cx: Cx,
    m: Mem,
    c: Canvas,
    n: u32,
}
impl<T: Front> Run<T> {
    pub fn new() -> Run<T> {
        std::panic::set_hook(Box::new(|i| {
            let s = i.to_string();
            unsafe { own_panic(s.as_ptr(), s.len()) }
        }));
        let e = Arc::new(Engine::pretend(View::default()));
        let cfg = Config::default();
        let th = crate::theme::Theme::new(&cfg);
        let wall = paper();
        let cx = Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (1440., 900.), scale: 1., picture: None, runner: None, mods: Default::default() };
        Run { v: T::open(e.clone(), ""), e, cx, m: Mem::default(), c: Canvas::recording(1, 1, 1.), n: 0 }
    }
    pub fn turn(&mut self, b: &[u8]) {
        let t = match serde_json::from_slice::<Turn>(b) {
            Ok(t) => t,
            // the shell hears why, and goes on without the box
            Err(e) => panic!("what the shell said: {e}"),
        };
        self.n += 1;
        if let Some(s) = &t.cfg {
            self.cx.cfg = if T::DEEP { serde_json::from_str(s).unwrap_or_default() } else { Config::read(s) };
            self.cx.cfg.over = t.over.as_ref().and_then(|(_, x)| crate::custom::Custom::parse(x).ok()).map(Arc::new);
            (self.cx.cfg.mod_tweak, self.cx.cfg.mod_wallpaper) = (t.mod_tweak.clone(), t.mod_wallpaper.clone());
            self.cx.th = crate::theme::Theme::new(&self.cx.cfg);
            self.cx.icons.suit(&self.cx.th);
            let to = ask_text("tongue", "").unwrap_or_default();
            if to != crate::tongue::now() {
                crate::tongue::set(&to, "");
                WORDS.with(|w| w.borrow_mut().clear())
            }
            // what lies behind may have changed along with it
            self.cx.wall = paper()
        }
        if let Some((u, c)) = t.host {
            (self.cx.sys.host.user, self.cx.sys.host.computer) = (u, c)
        }
        if T::DEEP {
            crate::sender::put(t.engine.then(|| self.e.clone()))
        }
        if let Some(v) = t.view {
            *self.e.view.lock().unwrap() = v
        }
        self.e.view.lock().unwrap().cloud = t.cloud.then(|| (0, String::new()));
        if let Some(s) = t.sys {
            self.cx.sys = s
        }
        if T::DEEP {
            for (p, w) in self.cx.sys.plugins.iter_mut().zip(&t.wrong) {
                p.error = w.clone()
            }
        }
        if let Some(l) = t.mods {
            self.cx.mods.list = l
        }
        if let Some(g) = &t.go {
            self.v.go(g)
        }
        MAC.with(|m| m.set(t.mac));
        (self.cx.screen, self.cx.scale) = (t.screen, t.scale);
        self.c.s = t.scale;
        self.c.screen = t.at;
        self.c.origin(0., 0.);
        OPS.with(|o| o.borrow_mut().clear());
        let sync = self.cx.cfg.sync;
        let was = T::DEEP.then(|| self.cx.cfg.clone());
        let s = &self.cx.sys;
        let now = (s.volume, s.muted, s.brightness, s.bluetooth, s.update.state.clone());
        for n in &t.calls {
            // the number came from a menu entry this very program has made
            let f: fn(&mut Config) = unsafe { std::mem::transmute(*n as usize) };
            f(&mut self.cx.cfg)
        }
        let mut u = Ui::new(&mut self.c, &t.input, &mut self.m, &mut self.cx, t.dt, paper_now());
        let act = self.v.draw(&mut u, t.w, t.h);
        u.finish();
        let mut pen = Pen::default();
        let n = self.n;
        OPS.with(|o| {
            for op in o.borrow_mut().drain(..) {
                pen.op(&op, |k| {
                    let id = k.px() as *const Pixmap as usize as u32;
                    SENT.with(|m| {
                        m.borrow_mut().entry(id).or_insert_with(|| {
                            let p = k.px();
                            unsafe { own_picture(id, p.width(), p.height(), p.data().as_ptr()) }
                            (k.clone(), n)
                        }).1 = n
                    });
                    id
                })
            }
        });
        if n % 120 == 0 {
            SENT.with(|m| m.borrow_mut().retain(|id, x| {
                let keep = x.1 + 600 > n;
                if !keep {
                    unsafe { own_forget(*id) }
                }
                keep
            }))
        }
        unsafe { own_strokes(pen.0.as_ptr(), pen.0.len()) }
        let new = was.as_ref().is_some_and(|w| *w != self.cx.cfg);
        let left = new && was.as_ref().is_some_and(|w| w.over.is_some()) && self.cx.cfg.over.is_none();
        if new {
            self.cx.th = crate::theme::Theme::new(&self.cx.cfg);
            self.cx.icons.suit(&self.cx.th)
        }
        let s = &self.cx.sys;
        let quick = Quick { volume: (s.volume != now.0).then_some(s.volume), muted: (s.muted != now.1).then_some(s.muted), brightness: s.brightness.filter(|_| s.brightness != now.2), bluetooth: s.bluetooth.filter(|_| s.bluetooth != now.3), idle: s.update.state != now.4 && s.update.state == crate::sys::UpState::Idle };
        let cmds = std::mem::take(&mut self.cx.cmds);
        let (cmds, wants) = if T::DEEP { (cmds, vec![]) } else { (vec![], cmds.into_iter().filter_map(want).collect()) };
        let a = Answer {
            act,
            wants, cmds, left, quick,
            cfg: if new { serde_json::to_string(&self.cx.cfg).ok() } else { None },
            dos: DOS.with(|d| std::mem::take(&mut *d.borrow_mut())),
            sync: (sync != self.cx.cfg.sync).then_some(self.cx.cfg.sync),
            animating: self.m.animating,
            blink: self.m.blink,
            pace: self.m.pace,
            active: self.m.active != 0,
            watching: self.v.watching(),
        };
        let j = serde_json::to_vec(&a).unwrap_or_default();
        unsafe { own_answer(j.as_ptr(), j.len()) }
    }
}
thread_local! {
    pub static MAC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PAPER: RefCell<Option<Arc<Backdrop>>> = const { RefCell::new(None) };
}
fn paper_now() -> Arc<Backdrop> {
    PAPER.with(|p| p.borrow().clone()).unwrap_or_else(paper)
}
/// A tiny copy of the wallpaper, only for picking colors. The real one never comes in here.
fn paper() -> Arc<Backdrop> {
    let p = pixels("paper", "").unwrap_or_else(|| Pixmap::new(32, 20).unwrap());
    let b = Backdrop::new(&Arc::new(p), 0., 0., 0.);
    PAPER.with(|x| *x.borrow_mut() = Some(b.clone()));
    b
}
fn want(c: Cmd) -> Option<Want> {
    Some(match c {
        Cmd::CopyText(t) => Want::Copy(t),
        Cmd::DragWindow => Want::Drag,
        Cmd::Finder(p) => Want::Finder(p),
        Cmd::Picture(t) => Want::Picture(t),
        Cmd::Show(Popup::Alert(a, b, y, x)) => match *x {
            Cmd::Uri(u) => Want::Link(a, b, y, u),
            _ => return None,
        },
        Cmd::Settings(p) => Want::Settings(p),
        Cmd::Dismiss => Want::Dismiss,
        _ => return None,
    })
}
/// Makes the two functions the shell calls.
#[macro_export]
macro_rules! sealed {
    ($t:ty) => {
        static mut RUN: Option<$crate::guest::Run<$t>> = None;
        #[no_mangle]
        pub extern "C" fn own_room(n: usize) -> *mut u8 {
            Box::leak(vec![0u8; n].into_boxed_slice()).as_mut_ptr()
        }
        #[no_mangle]
        pub extern "C" fn own_turn(p: *mut u8, n: usize) {
            // one thread, and the shell never calls in again while this runs
            unsafe {
                let b = Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n));
                let r = &mut *std::ptr::addr_of_mut!(RUN);
                r.get_or_insert_with(|| $crate::guest::Run::new()).turn(&b)
            }
        }
    };
}
