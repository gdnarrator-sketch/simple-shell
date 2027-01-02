//! The macOS front end: owns every surface, routes input, and carries out commands.
pub mod ax;
pub mod desk;
pub mod ffi;
pub mod shellio;
pub mod surface;
pub mod sysinfo;
pub mod update;

use crate::config::*;
use crate::gfx::*;
use crate::icons::IconStore;
use crate::sys::*;
use crate::theme::Theme;
use crate::ui::*;
use crate::views::window::M;
use crate::views::*;
use ffi::{class_app, each, ns, rc, Id, Obj, Pt};
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use surface::{Ev, Level, Surface, What, EVS};

/// Updates from background threads.
pub enum Upd {
    Sender(Option<crate::sender::engine::Note>),
    /// A typeface has arrived
    Fonts,
    /// A picture read for a target, and several icons at once
    Pic(String, Result<String, String>),
    Pics(Vec<(String, String)>),
    Starts(Vec<StartApp>),
    /// Something to do that a thread has got ready
    Do(Cmd),
    Tell(String, String),
    Restored(Result<Box<Config>, String>),
    Host(Host),
    Audio(Option<(f32, bool)>),
    Outputs(Vec<(String, String, bool)>),
    Battery(Option<(u8, bool)>),
    Media(Option<Media>),
    Load(f32, f32),
    Trash(u32),
    Drives(Vec<Drive>),
    Wifi(Option<Wifi>),
    Online(bool),
    Bright(Option<f32>),
    Apps(Arc<Vec<App>>),
    Wins(Vec<Win>, isize, String, bool),
    Menus(Vec<Item>),
    Wall(String, Pixmap),
    Procs(Vec<Proc>),
    Plug(Vec<crate::plugins::Info>, Vec<crate::plugins::Out>),
    PlugHits(String, Vec<crate::plugins::Hit>),
    PlugDo(crate::plugins::Effect),
    Up(Box<dyn FnOnce(&mut Update) + Send>),
    Restart,
    /// Time to see whether solving things has helped
    Mended,
}
enum PMsg {
    Enable(Vec<String>, bool),
    Act(String, String),
    Find(String),
    Facts(crate::plugins::Facts),
}
#[derive(Clone)]
pub struct Tx(mpsc::Sender<Upd>);
impl Tx {
    pub fn send(&self, u: Upd) {
        let _ = self.0.send(u);
    }
}
enum V {
    ModBar(modview::ModBar),
    Docs(docs::Docs),
    Bar(menubar::MenuBar),
    Dock(dock::Dock),
    Panel(panel::Panel),
    Desktop(desktop::Desktop),
    Setup(setup::Setup),
    Boot(boot::Boot),
    Toast(notify::Toast),
    Start(start::Start),
    Sysmon(sysmon::Sysmon),
    Terminal(terminal::Terminal),
    Maps(maps::Maps),
    Sse(Box<sse::Sse>),
    Space(space::Space),
    Sender(Box<crate::sealed::Window>),
    Store(Box<store::Store>),
    Menu(menu::Menu),
    Control(control::Control),
    Notify(notify::Notify),
    Spot(spotlight::Spotlight),
    Launch(launchpad::Launchpad),
    Alert(window::Alert),
    Stranger(stranger::Asks),
    Choose(crate::views::choose::Choose),
    Finder(finder::Finder),
    Settings(crate::sealed::Panel),
    About(window::About),
    News(news::News),
    Diag(diag::Diag),
    Maker(Box<settings::maker::Maker>),
    Island(island::Island),
    Folder(folder::Folder),
}
impl V {
    /// Transient surfaces that close on an outside click.
    fn popup(&self) -> bool {
        matches!(self, V::Menu(_) | V::Control(_) | V::Notify(_) | V::Spot(_) | V::Launch(_) | V::Start(_) | V::Alert(_) | V::Stranger(_) | V::Choose(_) | V::Folder(_))
    }
    fn window(&self) -> bool {
        matches!(self, V::Finder(_) | V::Settings(_) | V::About(_) | V::News(_) | V::Diag(_) | V::Sysmon(_) | V::Docs(_) | V::Terminal(_) | V::Maps(_) | V::Sse(_) | V::Space(_) | V::Sender(_) | V::Store(_) | V::Maker(_))
    }
    fn sizes(&self) -> bool {
        matches!(self, V::Finder(_) | V::Sysmon(_) | V::Settings(_) | V::Docs(_) | V::Terminal(_) | V::Maps(_) | V::Sse(_) | V::Space(_) | V::Sender(_) | V::Store(_) | V::Maker(_))
    }
    fn strip(&self) -> bool {
        matches!(self, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_))
    }
    fn level(&self) -> Level {
        match self {
            V::Desktop(_) => Level::Desktop,
            V::Setup(_) | V::Boot(_) => Level::Cover,
            v if v.window() => Level::Window,
            v if v.strip() => Level::Bar,
            _ => Level::Popup,
        }
    }
    fn bounds(&self, cx: &Cx) -> Option<R> {
        Some(match self {
            V::Bar(_) => r(0., 0., cx.screen.0, cx.th.bar_h),
            V::Dock(_) => dock::Dock::bounds(cx),
            V::ModBar(_) => modview::ModBar::bounds(cx),
            V::Island(_) => island::Island::bounds(cx),
            V::Folder(f) => f.bounds(cx),
            V::Menu(m) => m.bounds(),
            V::Control(c) => c.bounds(cx),
            V::Notify(n) => n.bounds(cx),
            V::Spot(s) => s.bounds(cx),
            V::Launch(l) => l.bounds(cx),
            V::Alert(a) => a.bounds(cx),
            V::Stranger(a) => a.bounds(cx),
            V::Choose(a) => a.bounds(cx),
            V::Setup(_) | V::Boot(_) | V::Desktop(_) => r(0., 0., cx.screen.0, cx.screen.1),
            V::Panel(_) => panel::Panel::bounds(cx),
            V::Start(s) => s.bounds(cx),
            V::Toast(t) => t.bounds(cx),
            _ => return None,
        })
    }
    /// The name and icon a window of ours goes by.
    fn who(&self) -> (&'static str, &'static str) {
        match self {
            V::Finder(_) => ("finder", "Finder"),
            V::Settings(_) => ("settings", "System Settings"),
            V::Sysmon(_) => ("sysmon", "System Monitor"),
            V::Terminal(_) => ("terminal", "Terminal"),
            V::Maps(_) => ("maps", "Maps"),
            V::Space(_) => ("space", "Disk Map"),
            V::Sender(_) => ("isender", "iSender"),
            V::Store(_) => ("themestore", "Theme Store"),
            V::Docs(_) => ("docs", "Documentation"),
            V::Maker(_) => ("maker", "Theme Maker"),
            _ => ("about", "Simple Shell"),
        }
    }
}
struct Pane {
    s: Surface,
    v: V,
    dying: bool,
    fade: f32,
    last: Instant,
    saved: Option<(i32, i32, i32, i32)>,
    mini: bool,
}
enum Grip {
    Move(isize, (i32, i32)),
    Size(isize, u8, (i32, i32, i32, i32), (i32, i32)),
}
struct Shell {
    cx: Cx,
    cfg: Config,
    panes: Vec<Pane>,
    tx: Tx,
    work: mpsc::Sender<Cmd>,
    /// Our own copy of the wallpaper, under the desktop icons
    back: Option<Surface>,
    wall: Option<Arc<Pixmap>>,
    wall_key: String,
    grip: Option<Grip>,
    index: spotlight::Index,
    indexed: Option<Instant>,
    others: Vec<Win>,
    /// Front window of another app
    front: isize,
    front_app: String,
    save_at: Option<Instant>,
    clock: String,
    tick: Instant,
    quit: bool,
    px: (i32, i32),
    plug: mpsc::Sender<PMsg>,
    local: Vec<Note>,
    mod_news: u64,
    mod_drawn: [u64; 2],
    setup: bool,
    full: bool,
    /// The version last offered, and when
    asked: Option<(String, Instant)>,
    checked: Option<Instant>,
    born: Instant,
    /// One of our windows that was asked to come up, until it is seen on top
    rising: Option<(isize, Instant)>,
    help: crate::helper::Helpers,
    /// The tool that keeps the screen on, while it runs
    /// Since when the Mac's Dock has been there although it shouldn't, and how often we have asked it to go
    docked: (Option<Instant>, u8),
    coffee: Option<std::process::Child>,
    /// Being uninstalled, and whether the settings go too
    leaving: Option<bool>,
    nudged: HashMap<isize, (i32, i32, i32, i32)>,
    frames: u64,
}
/// Set by the hotkey handler: 1 search, 2 launcher, 3 emergency exit.
static HOT: AtomicU32 = AtomicU32::new(0);
extern "C" fn on_hot(_: *const c_void, e: *const c_void, _: *mut c_void) -> i32 {
    let mut id = [0u32; 2];
    unsafe { ffi::GetEventParameter(e, ffi::four(b"----"), ffi::four(b"hkid"), std::ptr::null_mut(), 8, std::ptr::null_mut(), id.as_mut_ptr() as *mut c_void) };
    HOT.store(id[1], Relaxed);
    0
}
fn hotkeys() {
    const SHIFT: u32 = 1 << 9;
    const OPT: u32 = 1 << 11;
    const CTRL: u32 = 1 << 12;
    unsafe {
        let t = ffi::GetApplicationEventTarget();
        let mut h = std::ptr::null();
        ffi::InstallEventHandler(t, on_hot, 1, &[ffi::four(b"keyb"), 5], std::ptr::null_mut(), &mut h);
        for (n, code, m) in [(1u64, 49, OPT), (2, 49, OPT | CTRL), (3, 111, OPT | CTRL | SHIFT)] {
            let mut r = std::ptr::null();
            // a two-part id, packed the way it lies in memory
            ffi::RegisterEventHotKey(code, m, n << 32 | ffi::four(b"smsh") as u64, t, 0, &mut r);
        }
    }
}
fn app() -> Obj {
    class_app()
}
fn screen() -> ((f32, f32), f32, f32) {
    unsafe {
        let a: Id = msg_send![class!(NSScreen), screens];
        let Some(s) = each(a).first().copied() else { return ((1440., 900.), 1., 24.) };
        let f: ffi::Rc = msg_send![s, frame];
        let k: f64 = msg_send![s, backingScaleFactor];
        let v: ffi::Rc = msg_send![s, visibleFrame];
        let bar = (f.o.y + f.s.h - (v.o.y + v.s.h)).clamp(0., 60.);
        ((f.s.w as f32, f.s.h as f32), k as f32, bar as f32)
    }
}
/// The pointer in device pixels from the top left.
fn cursor(s: f32) -> (i32, i32) {
    let p: Pt = unsafe { msg_send![class!(NSEvent), mouseLocation] };
    ((p.x * s as f64) as i32, ((surface::screen_h() - p.y) * s as f64) as i32)
}
use crate::wallpaper::in_use as wall_id;
/// How long nobody has touched the mouse or keyboard.
fn idle() -> Duration {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(source: i32, kind: u32) -> f64;
    }
    Duration::from_secs_f64(unsafe { CGEventSourceSecondsSinceLastEventType(1, u32::MAX) }.clamp(0., 1e6))
}
/// Whether some app asks for the screen to stay on, as films and calls do.
fn watched() -> bool {
    ffi::run("/usr/bin/pmset", &["-g", "assertions"]).is_some_and(|s| s.lines().any(|l| l.contains("PreventUserIdleDisplaySleep") && l.trim_end().ends_with('1')))
}

impl Shell {
    /// The wallpaper a second picture is meant for.
    fn wall_now(&self, target: &str) -> String {
        if target.starts_with("mk-") {
            self.panes.iter().find_map(|p| if let V::Maker(m) = &p.v { m.t.wallpaper.clone() } else { None })
        } else {
            self.cx.cfg.wall().cloned()
        }.unwrap_or_default()
    }
    /// A picture someone chose has been read.
    fn pictured(&mut self, t: String, r: Result<String, String>) {
        if let (true, Ok(p)) = (t.starts_with("store:"), &r) {
            for x in &mut self.panes {
                if let V::Store(s) = &mut x.v {
                    s.picked(p);
                    x.s.dirty = true
                }
            }
            return;
        }
        if let (Some(to), Ok(p)) = (t.strip_prefix("isender:"), &r) {
            use crate::sender::engine::Do;
            let file = std::path::PathBuf::from(p);
            let e = self.isender();
            return match to.split_once(':') {
                Some(("wall", c)) => e.send(Do::WallPic(c.into(), file)),
                Some(("chat", c)) => e.send(Do::Pic { chat: c.into(), file }),
                Some(("town", c)) => e.send(Do::Post { chan: c.parse().unwrap_or(2), text: String::new(), reply: None, file: Some(file) }),
                _ => {}
            };
        }
        match r {
            Ok(n) => match t.strip_prefix("mk-") {
                Some(t) => {
                    for p in &mut self.panes {
                        if let V::Maker(m) = &mut p.v {
                            m.picture(t, n.clone());
                            p.s.dirty = true
                        }
                    }
                }
                None => crate::pictures::put(&t, n, &mut self.cx.cfg),
            },
            Err(e) => self.exec(Cmd::Show(Popup::Alert("This picture can't be used".into(), e, "OK".into(), Box::new(Cmd::Dismiss))), 0),
        }
    }
    /// iSender's engine, started when it is needed.
    fn isender(&mut self) -> Arc<crate::sender::engine::Engine> {
        let tx = self.tx.clone();
        crate::sender::open(move |n| tx.send(Upd::Sender(n)))
    }
    fn chat(&mut self, to: &str) {
        if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Sender(_)) && !p.dying) {
            if let V::Sender(s) = &mut self.panes[n].v {
                s.go(to)
            }
            self.panes[n].s.dirty = true;
            let id = self.panes[n].s.id();
            return self.activate(id);
        }
        let e = self.isender();
        let (w, h) = crate::sealed::Window::SIZE;
        self.window(V::Sender(Box::new(crate::sealed::Window::new(e, to))), "iSender", w, h)
    }
    fn store(&mut self, to: &str) {
        if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Store(_)) && !p.dying) {
            if let V::Store(s) = &mut self.panes[n].v {
                s.go(to)
            }
            self.panes[n].s.dirty = true;
            let id = self.panes[n].s.id();
            return self.activate(id);
        }
        let e = self.isender();
        let (w, h) = store::Store::SIZE;
        self.window(V::Store(Box::new(store::Store::new(e, to))), "Theme Store", w, h)
    }
    /// Something changed in iSender, and maybe somebody wrote.
    fn letter(&mut self, n: Option<crate::sender::engine::Note>) {
        self.dirty(|v| matches!(v, V::Sender(_) | V::Store(_) | V::Settings(_) | V::Setup(_)));
        let u = crate::sender::get().map_or(0, |e| e.view.lock().unwrap().unread());
        if self.cx.sys.unread != u {
            self.cx.sys.unread = u;
            self.dirty(|v| matches!(v, V::Dock(_) | V::Panel(_)))
        }
        let Some(n) = n else { return };
        let quiet = self.cx.cfg.quiet() || self.setup;
        if self.cx.cfg.sound_chat && !quiet {
            crate::sound::play("receive")
        }
        let seen = self.panes.iter().any(|p| p.s.i.focused && matches!(&p.v, V::Sender(s) if s.watching(&n.chat)));
        if !seen && !quiet && !self.full {
            self.panes.retain(|p| !matches!(p.v, V::Toast(_)));
            let mut t = notify::Toast::new("iSender", &n.title, &n.body).icon("message-circle");
            t.go = Some(Cmd::App("isender".into(), n.chat));
            self.panel(V::Toast(t));
        }
    }
    fn pictured_many(&mut self, l: Vec<(String, String)>) {
        let n = l.len();
        self.cx.cfg.icons.extend(l);
        let (t, b) = if n == 0 { ("No pictures matched".to_string(), "Name each picture after its app, such as “Discord.png” or “Finder.ico”.".to_string()) } else { (format!("{n} icon{} changed", if n == 1 { "" } else { "s" }), "Pictures were matched to apps by their names.".to_string()) };
        self.exec(Cmd::Show(Popup::Alert(t, b, "OK".into(), Box::new(Cmd::Dismiss))), 0)
    }
    /// Breaks, a charged battery, and the dark screen.
    fn helpers(&mut self) {
        let idle = idle();
        let covered = self.full || self.setup || self.panes.iter().any(|p| matches!(p.v, V::Boot(_)));
        let mut h = std::mem::take(&mut self.help);
        let l = h.tick(&self.cx.cfg, &self.cx.sys, idle, covered);
        self.help = h;
        for x in l {
            let t = match x {
                crate::helper::Hint::Dark => {
                    if !watched() {
                        self.exec(Cmd::Aod, 0)
                    }
                    continue;
                }
                crate::helper::Hint::Break(n) => notify::Toast::new("Little Helpers", "Time to look up", &format!("{n} minutes at the screen. Look at something far away for a moment.")).icon("eye"),
                crate::helper::Hint::Charged(p) => notify::Toast::new("Little Helpers", &format!("{p}% charged"), "Unplugging now makes the battery last for more years.").icon("battery-charging"),
            };
            if !self.panes.iter().any(|p| matches!(p.v, V::Toast(_))) {
                self.panel(V::Toast(t));
            }
        }
    }
    /// Adds a theme file someone shared, and opens it.
    fn open_theme(&mut self, p: &str) {
        let t = std::fs::read(p).map_err(|_| "The file couldn't be read.".to_string()).and_then(|s| crate::custom::Custom::open(&s));
        match t.and_then(|t| crate::custom::save("", &t).map_err(|e| e.to_string())) {
            Ok(s) => {
                self.exec(Cmd::ThemeOn(s.clone()), 0);
                self.exec(Cmd::Maker(s), 0)
            }
            Err(e) => self.exec(Cmd::Show(Popup::Alert("This theme can't be opened".into(), e, "OK".into(), Box::new(Cmd::Dismiss))), 0),
        }
    }
    fn find(&self, id: isize) -> Option<usize> {
        self.panes.iter().position(|p| p.s.id() == id)
    }
    fn dirty(&mut self, f: impl Fn(&V) -> bool) {
        for p in &mut self.panes {
            if f(&p.v) {
                p.s.dirty = true
            }
        }
    }
    fn theme(&self) -> Theme {
        let mut t = Theme::new(&self.cx.cfg);
        if t.bar_h > 0. {
            // cover the real menu bar completely, notch and all
            t.bar_h = t.bar_h.max(screen().2)
        }
        t
    }
    fn set_open(&mut self, o: Option<String>) {
        let over = o.as_deref() == Some("p:lp");
        for p in &mut self.panes {
            match &mut p.v {
                V::Bar(b) => b.open = o.clone(),
                V::Panel(b) => b.open = if over { Some("start".into()) } else { o.clone() },
                V::ModBar(b) => b.open = o.clone(),
                V::Dock(d) => d.reveal = over && self.cx.th.fam == Fam::Gnome,
                _ => continue,
            }
            p.s.dirty = true
        }
    }
    /// Builds the bars, Dock and desktop the current style calls for.
    fn layout(&mut self) {
        self.panes.retain(|p| !(p.v.strip() || matches!(p.v, V::Desktop(_))));
        self.back = None;
        if self.setup {
            return;
        }
        if self.cx.cfg.own_desktop {
            let (w, h) = self.px;
            let s = Surface::new("Wallpaper", 0, 0, w, h, self.cx.scale, Level::Desktop, true);
            self.back = Some(s);
            self.paint_back();
            self.add(V::Desktop(Default::default()), "Desktop", (0, 0, w, h));
            let n = self.panes.len() - 1;
            self.frame(n);
        }
        if self.cx.th.bar_h > 0. {
            self.panel(V::Bar(Default::default()));
        }
        self.panel(if self.cx.mods.bar.is_some() {
            V::ModBar(Default::default())
        } else if self.cx.th.fam.panel() {
            V::Panel(Default::default())
        } else {
            V::Dock(Default::default())
        });
        if island::Island::on(&self.cx.cfg) {
            self.panel(V::Island(Default::default()));
        }
        self.own_bars()
    }
    /// Nothing covers the desktop and nobody is leaving.
    fn quit_at_rest(&self) -> bool {
        self.leaving.is_none() && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_)))
    }
    /// The Mac's Dock and menu bar, in or out of the way.
    fn own_bars(&self) {
        let (d, m) = (self.cx.cfg.mac_hide_dock && !self.setup, self.cx.cfg.mac_hide_dock && !self.setup && self.cx.th.bar_h == 0.);
        std::thread::spawn(move || {
            desk::dock(d);
            desk::menubar(m)
        });
    }
    fn paint_back(&mut self) {
        if let (Some(b), Some(p)) = (&mut self.back, &self.wall) {
            let (w, h) = b.size();
            b.c.clear();
            b.c.image(p, r(0., 0., w as f32 / b.c.s, h as f32 / b.c.s), 1.);
            b.present()
        }
    }
    fn begin_setup(&mut self) {
        self.dismiss();
        self.setup = true;
        self.layout();
        let st = setup::Setup::new(&mut self.cx, &region());
        let (w, h) = self.px;
        let id = self.add(V::Setup(st), "Set Up Simple Shell", (0, 0, w, h));
        let n = self.panes.len() - 1;
        self.frame(n);
        self.focus(id)
    }
    fn begin_boot(&mut self, b: boot::Boot) {
        self.dismiss();
        if self.panes.iter().any(|p| matches!(p.v, V::Boot(_)) && !p.dying) {
            return;
        }
        let (w, h) = self.px;
        let id = self.add(V::Boot(b), "Simple Shell", (0, 0, w, h));
        self.frame(self.panes.len() - 1);
        self.focus(id)
    }
    /// Keeps the screen on while it should be, with the tool macOS has for that.
    fn hold(&mut self) {
        let dark = self.panes.iter().any(|p| !p.dying && matches!(&p.v, V::Boot(b) if b.phase == boot::Phase::Aod));
        let want = self.cx.cfg.awake || dark;
        if want && self.coffee.is_none() {
            self.coffee = std::process::Command::new("/usr/bin/caffeinate").args(["-d", "-i", "-w", &std::process::id().to_string()]).spawn().ok()
        } else if !want {
            if let Some(mut c) = self.coffee.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
    fn end_boot(&mut self) {
        if self.setup {
            return self.end_setup();
        }
        for p in &mut self.panes {
            if matches!(p.v, V::Boot(_)) {
                p.dying = true
            }
        }
        self.hold()
    }
    fn end_setup(&mut self) {
        let first = !self.cx.cfg.setup_done;
        self.setup = false;
        self.cx.cfg.setup_done = true;
        self.layout();
        for p in &mut self.panes {
            if matches!(p.v, V::Setup(_) | V::Boot(_)) {
                p.dying = true;
                p.s.top()
            }
        }
        if first && self.cx.cfg.mac_app_menus {
            ax::trusted(true);
        }
    }
    fn add(&mut self, v: V, title: &str, q: (i32, i32, i32, i32)) -> isize {
        let spaces = !v.window();
        let mut s = Surface::new(title, q.0, q.1, q.2, q.3, self.cx.scale, v.level(), spaces);
        let fade = if v.strip() || matches!(v, V::Menu(_) | V::Desktop(_) | V::Toast(_) | V::Start(_) | V::Boot(_)) || self.cx.cfg.calm() { 1. } else { 0. };
        s.alpha = fade;
        let id = s.id();
        self.panes.push(Pane { s, v, dying: false, fade, last: Instant::now(), saved: None, mini: false });
        id
    }
    fn panel(&mut self, v: V) -> Option<isize> {
        let s = self.cx.scale;
        let b = v.bounds(&self.cx)?;
        let focus = v.popup();
        let id = self.add(v, "Simple Shell", ((b.x * s) as i32, (b.y * s) as i32, (b.w * s).ceil() as i32, (b.h * s).ceil() as i32));
        self.frame(self.panes.len() - 1);
        if focus {
            self.focus(id)
        }
        Some(id)
    }
    fn focus(&mut self, id: isize) {
        if let Some(n) = self.find(id) {
            self.panes[n].s.focus();
        }
    }

    // ---------------------------------------------------------------- popups

    fn popup_open(&self) -> bool {
        self.panes.iter().any(|p| p.v.popup() && !p.dying)
    }
    fn dismiss(&mut self) {
        for p in &mut self.panes {
            if p.v.popup() && !p.dying {
                p.dying = true;
                if matches!(p.v, V::Menu(_)) {
                    p.fade = p.fade.min(0.6)
                }
            }
        }
        self.set_open(None)
    }
    fn popup(&mut self, p: Popup) {
        let p = match p {
            Popup::Spotlight if matches!(self.cx.th.fam, Fam::Win10 | Fam::Win7 | Fam::Gnome) => Popup::Launchpad,
            Popup::About if self.cx.th.fam != Fam::Mac => return self.exec(Cmd::Settings("About".into()), 0),
            Popup::MissionControl => {
                // the Mac's own is right here and works with every space
                self.dismiss();
                std::thread::spawn(|| ffi::run("/usr/bin/open", &["-a", "Mission Control"]));
                return;
            }
            p => p,
        };
        let same = |v: &V| matches!((v, &p), (V::Control(_), Popup::Control) | (V::Notify(_), Popup::Notifications) | (V::Spot(_), Popup::Spotlight) | (V::Launch(_) | V::Start(_), Popup::Launchpad)) || matches!((v, &p), (V::Folder(f), Popup::Folder(k, _)) if f.key == *k);
        if self.panes.iter().any(|x| !x.dying && same(&x.v)) {
            return self.dismiss();
        }
        if !matches!(&p, Popup::Menu(o, ..) if o == "start") {
            self.dismiss()
        }
        match &p {
            Popup::Menu(o, ..) if o.contains(':') => self.set_open(Some(o.clone())),
            Popup::Control => self.set_open(Some("p:cc".into())),
            Popup::Notifications => self.set_open(Some("p:nc".into())),
            Popup::Launchpad => self.set_open(Some("p:lp".into())),
            _ => {}
        }
        let v = match p {
            Popup::Menu(o, items, at) => V::Menu(menu::Menu::new(&o, items, at, &self.cx)),
            Popup::Control => V::Control(Default::default()),
            Popup::Notifications => V::Notify(Default::default()),
            Popup::Spotlight => {
                // looking through folders makes macOS ask, so wait until someone searches
                if self.indexed.map_or(true, |t| t.elapsed() > Duration::from_secs(180)) {
                    self.indexed = Some(Instant::now());
                    spotlight::build_index(self.index.clone())
                }
                V::Spot(spotlight::Spotlight::new(self.index.clone()))
            }
            Popup::Launchpad if self.cx.th.fam.panel() => V::Start(Default::default()),
            Popup::Launchpad => V::Launch(Default::default()),
            Popup::About => {
                let (w, h) = window::About::size(&self.cx.th);
                self.window(V::About(window::About), "About This Mac", w, h);
                return;
            }
            Popup::News => {
                self.cx.cfg.news = false;
                if !self.panes.iter().any(|p| matches!(p.v, V::News(_)) && !p.dying) {
                    let (w, h) = news::News::size(&self.cx.th, &self.cx.cfg.came_from);
                    self.window(V::News(news::News), "What's New", w, h)
                }
                return;
            }
            Popup::Alert(title, body, ok, cmd) => V::Alert(window::Alert::new(title, body, ok, *cmd, None)),
            Popup::MacApp(_) => return,
            Popup::Stranger(s) => V::Stranger(stranger::Asks::new(*s)),
            Popup::Choose(p) => V::Choose(crate::views::choose::Choose::new(*p)),
            Popup::Choice(title, body, ok, cmd, t, c) => V::Alert(window::Alert::new(title, body, ok, *cmd, Some((t, *c)))),
            Popup::MissionControl | Popup::Clips => return,
            Popup::Networks(_) | Popup::Ears(_) => return,
            Popup::Folder(k, at) => {
                let at = if at == (0., 0.) {
                    let (c, s) = (cursor(self.cx.scale), self.cx.scale);
                    (c.0 as f32 / s, c.1 as f32 / s)
                } else { at };
                V::Folder(folder::Folder::new(&k, at, &self.cx))
            }
        };
        self.panel(v);
    }
    fn tell(&mut self, t: &str, b: &str) {
        self.popup(Popup::Alert(t.into(), b.into(), "OK".into(), Box::new(Cmd::Dismiss)))
    }

    // ---------------------------------------------------------------- windows

    /// Room for windows in device pixels: left, top, right, bottom.
    fn area(&self) -> (i32, i32, i32, i32) {
        let (w, h) = self.px;
        let s = self.cx.scale;
        let mut q = (0, (self.cx.th.bar_h * s) as i32, w, h);
        if let Some(m) = self.cx.mods.bar {
            let d = (m.size * s) as i32;
            match m.edge {
                crate::mods::Edge::Bottom => q.3 -= d,
                crate::mods::Edge::Top => q.1 += d,
                crate::mods::Edge::Left => q.0 += d,
                crate::mods::Edge::Right => q.2 -= d,
            }
            return q;
        }
        let d = (dock::Dock::reserve(&self.cx) * s) as i32;
        if self.cx.th.fam.panel() && self.cx.cfg.panel_pos == crate::config::PanelPos::Top {
            q.1 += d;
            return q;
        }
        match if self.cx.th.fam == Fam::Mac { self.cx.cfg.dock_pos } else { DockPos::Bottom } {
            DockPos::Bottom => q.3 -= d,
            DockPos::Left => q.0 += d,
            DockPos::Right => q.2 -= d,
        }
        q
    }
    /// The window of an .sse app. One that is open already comes to the front.
    fn sse(&mut self, id: &str, name: &str, size: (f32, f32)) {
        if let Some(n) = self.panes.iter().position(|p| matches!(&p.v, V::Sse(v) if v.id == id) && !p.dying) {
            let id = self.panes[n].s.id();
            return self.focus(id);
        }
        let (w, h) = sse::Sse::size(&self.cx.th, size);
        self.window(V::Sse(Box::new(sse::Sse::new(id))), name, w, h)
    }
    fn window(&mut self, v: V, title: &str, w: f32, h: f32) {
        let s = self.cx.scale;
        let a = self.area();
        let n = self.panes.iter().filter(|p| p.v.window()).count() as i32;
        let (dw, dh) = (((w + 2. * M) * s) as i32, ((h + 2. * M) * s) as i32);
        let step = (n % 6) * (26. * s) as i32;
        let x = a.0 + (a.2 - a.0 - dw) / 2 + step;
        let y = (a.1 - (M * s) as i32 + 8).max(a.1 + (a.3 - a.1 - dh) / 2 + step);
        let id = self.add(v, title, (x, y, dw, dh));
        self.frame(self.panes.len() - 1);
        self.focus(id);
        self.merge()
    }
    /// Other apps' windows and ours, as one list.
    fn merge(&mut self) {
        let mut v: Vec<Win> = vec![];
        let mut key = 0;
        for p in self.panes.iter().filter(|p| p.v.window() && !p.dying) {
            let (k, app) = match &p.v {
                V::Sse(v) => (v.id.as_str(), v.info.name.as_str()),
                v => v.who(),
            };
            let title = if let V::Finder(f) = &p.v { f.title().to_string() } else { self.cx.th.app_name(k).to_string() };
            if p.s.i.focused {
                key = p.s.id()
            }
            v.push(Win { id: p.s.id(), title: if k == "docs" || matches!(p.v, V::Sse(_)) { app.into() } else { title }, key: k.into(), exe: String::new(), app: app.into(), min: p.mini, rect: (0, 0, 0, 0) })
        }
        let popup = self.popup_open();
        v.extend(self.others.iter().cloned());
        let (act, name) = if key != 0 { (key, v.iter().find(|w| w.id == key).map_or(String::new(), |w| w.app.clone())) } else { (self.front, if self.front_app == "macOS Finder" && self.front == 0 { String::new() } else { self.front_app.clone() }) };
        // opening one of our menus doesn't change what is in front
        let act = if popup && key == 0 { self.cx.sys.active } else { act };
        let name = if popup && key == 0 { self.cx.sys.active_app.clone() } else { name };
        let s = &mut self.cx.sys;
        if s.windows != v || s.active != act || s.active_app != name {
            s.windows = v;
            s.active = act;
            s.active_app = name;
            self.dirty(|v| v.strip())
        }
    }
    fn close(&mut self, id: isize) {
        match self.find(id) {
            Some(n) if self.panes[n].v.window() => {
                self.panes[n].dying = true;
                self.panes[n].s.i.focused = false;
                self.merge()
            }
            Some(_) => {}
            None => self.ask(id, |w, _| { w.press("AXCloseButton"); }),
        }
    }
    /// Does something to another app's window, away from the interface.
    fn ask(&mut self, id: isize, f: impl FnOnce(ax::El, &sysinfo::Spot) + Send + 'static) {
        let Some(s) = sysinfo::spot(id) else { return };
        if !ax::trusted(false) {
            ax::trusted(true);
            return self.tell("Allow Accessibility first", "macOS only lets Simple Shell move and close other apps' windows once you turn it on in System Settings > Privacy & Security > Accessibility.");
        }
        std::thread::spawn(move || {
            let w = if s.min { ax::El::app(s.pid).windows().into_iter().find(|w| w.minimized() && (s.title.is_empty() || w.title() == s.title)) } else { ax::find(s.pid, s.at, &s.title) };
            if let Some(w) = w {
                f(w, &s)
            }
        });
    }
    fn minimize(&mut self, id: isize) {
        match self.find(id) {
            Some(n) if self.panes[n].v.window() => {
                self.panes[n].mini = true;
                self.panes[n].s.i.focused = false;
                self.panes[n].s.hide();
                self.merge()
            }
            Some(_) => {}
            None if id != 0 => self.ask(id, |w, _| { w.set("AXMinimized", true); }),
            None => {}
        }
    }
    fn activate(&mut self, id: isize) {
        if let Some(n) = self.find(id) {
            self.panes[n].mini = false;
            self.panes[n].s.dirty = true;
            self.frame(n);
            self.focus(id);
            self.rising = Some((id, Instant::now()));
            return self.merge();
        }
        let Some(s) = sysinfo::spot(id) else { return };
        let key = self.others.iter().find(|w| w.id == id).map(|w| w.key.clone()).unwrap_or_default();
        std::thread::spawn(move || {
            autoreleasepool(|_| {
                if ax::trusted(false) {
                    let w = if s.min { ax::El::app(s.pid).windows().into_iter().find(|w| w.minimized() && (s.title.is_empty() || w.title() == s.title)) } else { ax::find(s.pid, s.at, &s.title) };
                    if let Some(w) = w {
                        if s.min {
                            w.set("AXMinimized", false);
                        }
                        w.set("AXMain", true);
                        w.act("AXRaise");
                        sysinfo::front(&s, &key);
                        // once more: coming to the front can bring another of its windows up first
                        w.act("AXRaise");
                        return;
                    }
                }
                if id & sysinfo::LONE != 0 {
                    // no window yet: opening it again is what brings one up
                    let _ = ffi::run("/usr/bin/open", &[&key]);
                } else {
                    sysinfo::front(&s, &key)
                }
            })
        });
    }
    fn zoom(&mut self, id: isize) {
        match self.find(id) {
            Some(n) => {
                if !self.panes[n].v.sizes() {
                    return;
                }
                let s = &self.panes[n].s;
                let cur = (s.x, s.y, s.size().0, s.size().1);
                match self.panes[n].saved.take() {
                    Some(o) => self.panes[n].s.place(o.0, o.1, o.2, o.3),
                    None => {
                        self.tile(id, Tile::Fill);
                        self.panes[n].saved = Some(cur)
                    }
                }
                self.panes[n].s.dirty = true
            }
            None => self.tile(id, Tile::Fill),
        }
    }
    fn tile(&mut self, id: isize, t: Tile) {
        let a = self.area();
        let g = if self.cx.th.liquid { (6. * self.cx.scale) as i32 } else { 0 };
        let (x, y, w, h) = (a.0 + g, a.1 + g, a.2 - a.0 - 2 * g, a.3 - a.1 - 2 * g);
        let (hw, hh) = ((w - g) / 2, (h - g) / 2);
        let (x2, y2) = (x + hw + g, y + hh + g);
        let m = (2. * M * self.cx.scale) as i32;
        let own = self.find(id);
        let size = match own {
            Some(n) => (self.panes[n].s.size().0 - m, self.panes[n].s.size().1 - m),
            None => sysinfo::spot(id).map_or((w / 2, h / 2), |s| ((s.at.s.w * self.cx.scale as f64) as i32, (s.at.s.h * self.cx.scale as f64) as i32)),
        };
        let q = match t {
            Tile::Fill => (x, y, w, h),
            Tile::Left => (x, y, hw, h),
            Tile::Right => (x2, y, hw, h),
            Tile::Top => (x, y, w, hh),
            Tile::Bottom => (x, y2, w, hh),
            Tile::Tl => (x, y, hw, hh),
            Tile::Tr => (x2, y, hw, hh),
            Tile::Bl => (x, y2, hw, hh),
            Tile::Br => (x2, y2, hw, hh),
            Tile::Center => (x + (w - size.0) / 2, y + (h - size.1) / 2, size.0, size.1),
        };
        match own {
            Some(n) => {
                let fixed = !self.panes[n].v.sizes();
                let s = &mut self.panes[n].s;
                let (w, h) = if fixed { s.size() } else { (q.2 + m, q.3 + m) };
                s.place(q.0 - m / 2, q.1 - m / 2, w, h);
                s.dirty = true
            }
            None => {
                let k = self.cx.scale as f64;
                self.ask(id, move |w, _| w.place(rc(q.0 as f64 / k, q.1 as f64 / k, q.2 as f64 / k, q.3 as f64 / k)))
            }
        }
    }
    /// Windows that were zoomed end up under our Dock or taskbar, since macOS doesn't know about
    /// it. Each is shortened once.
    fn keep_clear(&mut self) {
        if !self.cx.cfg.mac_keep_clear || self.full || !ax::trusted(false) || unsafe { let b: usize = msg_send![class!(NSEvent), pressedMouseButtons]; b != 0 } {
            return;
        }
        let a = self.area();
        let k = self.cx.scale as f64;
        self.nudged.retain(|i, _| self.others.iter().any(|w| w.id == *i));
        for w in self.others.clone() {
            let q = w.rect;
            let filled = q.3 >= self.px.1 - 4 && q.1 <= a.1 + (12. * k) as i32 && q.3 - q.1 > a.3 - a.1;
            if filled && q.2 > 0 && q.0 < self.px.0 && self.nudged.get(&w.id) != Some(&q) {
                self.nudged.insert(w.id, q);
                let to = rc(q.0.max(a.0) as f64 / k, a.1 as f64 / k, (q.2.min(a.2) - q.0.max(a.0)) as f64 / k, (a.3 - a.1) as f64 / k);
                self.ask(w.id, move |w, _| {
                    if !w.full() && w.normal() {
                        w.place(to)
                    }
                })
            }
        }
    }

    // ---------------------------------------------------------------- commands

    fn exec(&mut self, c: Cmd, from: isize) {
        match c {
            Cmd::Show(p) => self.popup(p),
            Cmd::Dismiss => self.dismiss(),
            Cmd::Finder(p) => {
                let f = finder::Finder::new(&p);
                let t = f.title().to_string();
                self.window(V::Finder(f), &t, 920., 560.)
            }
            Cmd::Settings(p) => {
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Settings(_)) && !p.dying) {
                    if let V::Settings(s) = &mut self.panes[n].v {
                        s.show(&p)
                    }
                    let id = self.panes[n].s.id();
                    self.activate(id)
                } else {
                    let (w, h) = settings::Settings::size(&self.cx.th);
                    let t = self.cx.th.app_name("settings");
                    self.window(V::Settings(crate::sealed::Panel::new(&p)), t, w, h)
                }
            }
            Cmd::Maker(t) => {
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Maker(_)) && !p.dying) {
                    if !t.is_empty() {
                        self.panes[n].v = V::Maker(Box::new(settings::maker::Maker::new(&t, &self.cx.cfg)));
                        self.panes[n].s.dirty = true
                    }
                    let id = self.panes[n].s.id();
                    return self.activate(id);
                }
                let (w, h) = settings::maker::Maker::SIZE;
                self.window(V::Maker(Box::new(settings::maker::Maker::new(&t, &self.cx.cfg))), "Theme Maker", w, h)
            }
            Cmd::ThemeOpen => {
                if let Some(p) = shellio::pick(&["sstheme"]) {
                    self.open_theme(&p)
                }
            }
            Cmd::ThemeOn(s) => {
                if let Some(t) = crate::custom::load(&s) {
                    std::sync::Arc::new(t).enter(&mut self.cx.cfg, &s)
                }
            }
            Cmd::ThemeDelete(s) => {
                if self.cx.cfg.custom == s {
                    crate::custom::leave(&mut self.cx.cfg)
                }
                if !s.is_empty() && !s.contains(['/', '\\', '.', ':']) {
                    let _ = std::fs::remove_file(crate::custom::folder().join(format!("{s}.sstheme")));
                }
                for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Maker(_))) {
                    p.dying = true
                }
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Cmd::Docs(p) => {
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Docs(_)) && !p.dying) {
                    if let V::Docs(d) = &mut self.panes[n].v {
                        d.show(&p)
                    }
                    let id = self.panes[n].s.id();
                    return self.activate(id);
                }
                let (w, h) = docs::Docs::SIZE;
                self.window(V::Docs(docs::Docs::new(&p)), "Documentation", w, h)
            }
            Cmd::App(k, a) => {
                self.dismiss();
                if k == "terminal" {
                    let (w, h) = terminal::Terminal::SIZE;
                    self.window(V::Terminal(terminal::Terminal::new(&a)), "Terminal", w, h)
                } else if k == "space" {
                    let (w, h) = space::Space::SIZE;
                    self.window(V::Space(space::Space::new(&a)), "Disk Map", w, h)
                } else if k == "widget" {
                    let rows = widgets::rows(self.cx.screen.1 - self.cx.th.bar_h - self.cx.th.panel_h - 80.);
                    widgets::toggle(&mut self.cx.cfg.widgets, &a, rows)
                } else if k == "isender" {
                    self.chat(&a)
                } else if k == "themestore" {
                    self.store(&a)
                } else if k == "maps" {
                    let (w, h) = maps::Maps::SIZE;
                    self.window(V::Maps(maps::Maps::new(&a)), "Maps", w, h)
                } else if k == "sse-add" {
                    let p = match crate::sse::question(&a) {
                        Ok((t, b, y)) => Popup::Alert(t, b, y, Box::new(Cmd::App("sse-put".into(), a))),
                        Err(e) => Popup::Alert("This app can't be added".into(), e, "OK".into(), Box::new(Cmd::Dismiss)),
                    };
                    self.exec(Cmd::Show(p), 0)
                } else if k == "sse-put" {
                    match std::fs::read(&a).map_err(|e| e.to_string()).and_then(|b| crate::sse::install(&b)) {
                        Ok(i) => {
                            Arc::make_mut(&mut self.cx.sys.apps).retain(|a| !a.key.starts_with("sse:"));
                            Arc::make_mut(&mut self.cx.sys.apps).extend(crate::sse::added());
                            self.exec(Cmd::App(format!("sse:{}", i.id), String::new()), 0)
                        }
                        Err(e) => self.exec(Cmd::Show(Popup::Alert("This app can't be added".into(), e, "OK".into(), Box::new(Cmd::Dismiss))), 0),
                    }
                } else if k == "calc" {
                    self.sse(&k, "Calculator", (430., 430.))
                } else if k.starts_with("sse:") {
                    let i = crate::sse::added_one(&k).unwrap_or_default();
                    self.sse(&k, &i.name, i.size)
                }
            }
            Cmd::Open(p) if p.to_lowercase().ends_with(".sse") => self.exec(Cmd::App("sse-add".into(), p), 0),
            Cmd::Launch(k, _) if k.starts_with("sse:") => self.exec(Cmd::App(k, String::new()), 0),
            Cmd::Account => drop(self.isender()),
            Cmd::AccountOut => {
                self.isender().send(crate::sender::engine::Do::SignOut);
                self.cx.cfg.sync = false;
                crate::sync::forget()
            }
            Cmd::SyncPick(theirs) => {
                crate::sync::choose(&mut self.cx.cfg, theirs);
                self.dirty(|_| true)
            }
            Cmd::FontGet(_) if crate::fonts::BUSY.lock().unwrap().is_some() => {}
            Cmd::FontGet(id) => {
                // one with a question mark comes by itself, and keeps quiet when it can't
                let (id, quiet) = match id.strip_suffix('?') { Some(i) => (i.to_string(), true), None => (id, false) };
                if id == crate::fonts::SF { self.cx.cfg.sf = 1 }
                let tx = self.tx.clone();
                *crate::fonts::BUSY.lock().unwrap() = Some(id.clone());
                std::thread::spawn(move || {
                    let r = crate::fonts::get(&id);
                    *crate::fonts::BUSY.lock().unwrap() = None;
                    tx.send(Upd::Fonts);
                    if let (Err(e), false) = (r, quiet) {
                        tx.send(Upd::Tell("The font wasn't added".into(), e))
                    }
                });
            }
            Cmd::Launch(k, _) if crate::sys::APPS.iter().any(|a| a.0 == k) => self.exec(Cmd::App(k, String::new()), 0),
            Cmd::Launch(k, _) if k == "sysmon" => self.exec(Cmd::SysMon, 0),
            Cmd::Launch(k, d) if k == "term:" => self.exec(Cmd::App("terminal".into(), d), 0),
            Cmd::Backup => {
                let (tx, c) = (self.tx.clone(), self.cx.cfg.clone());
                std::thread::spawn(move || {
                    let to = crate::plat::downloads().unwrap_or_else(dir);
                    match crate::backup::save(&c, &to) {
                        Ok(_) => tx.send(Upd::Do(Cmd::Finder(to.to_string_lossy().into()))),
                        Err(e) => tx.send(Upd::Tell("The backup wasn't made".into(), e)),
                    }
                });
            }
            Cmd::Restore => {
                if let Some(p) = shellio::pick(&["zip"]) {
                    let r = std::fs::read(p).map_err(|_| "The file couldn't be read.".to_string()).and_then(|b| crate::backup::load(&b, &dir()));
                    self.tx.send(Upd::Restored(r.map(Box::new)))
                }
            }
            Cmd::Uninstall(wipe) => {
                self.leaving = Some(wipe);
                desk::autostart(false);
                self.exec(Cmd::QuitNow, 0)
            }
            Cmd::Starts | Cmd::OnTop(..) => {}
            Cmd::StartSet(..) => self.exec(Cmd::Uri("ms-settings:startupapps".into()), 0),
            Cmd::ResetAll => self.cx.cfg = crate::backup::fresh(&self.cx.cfg),
            Cmd::Aod => {
                self.begin_boot(boot::Boot::aod());
                self.hold()
            }
            Cmd::Clean(l) => {
                if l.contains(&"bin") {
                    self.exec(Cmd::EmptyTrash, 0)
                }
                crate::clean::round().go(l)
            }
            Cmd::TermShell(n) => self.cx.cfg.term_shell = n,
            Cmd::Corner(i, a) => {
                if let Some(c) = self.cx.cfg.corners.get_mut(i) {
                    *c = a
                }
            }
            Cmd::TaskManager | Cmd::SysMon => {
                self.dismiss();
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Sysmon(_)) && !p.dying) {
                    let id = self.panes[n].s.id();
                    return self.activate(id);
                }
                let (w, h) = sysmon::Sysmon::SIZE;
                self.window(V::Sysmon(Default::default()), "System Monitor", w, h)
            }
            Cmd::Activate(id) => self.activate(id),
            Cmd::Minimize(id) => self.minimize(if id == 0 { from } else { id }),
            Cmd::CloseWin(id) => self.close(if id == 0 { from } else { id }),
            Cmd::Zoom(id) => self.zoom(id),
            Cmd::Tile(id, t) => self.tile(id, t),
            Cmd::HideApp(k) => self.each_app(&k, "hide"),
            Cmd::HideOthers(k) => {
                let mut v: Vec<String> = self.cx.sys.windows.iter().filter(|w| w.key != k && !w.min).map(|w| w.key.clone()).collect();
                v.sort();
                v.dedup();
                v.into_iter().for_each(|k| self.each_app(&k, "hide"))
            }
            Cmd::QuitFront => {
                let l: Vec<&Win> = self.cx.sys.windows.iter().filter(|w| !w.min).collect();
                match l.iter().find(|w| w.id == self.cx.sys.active).or(l.first()).map(|w| w.key.clone()) {
                    Some(k) => self.each_app(&k, "terminate"),
                    None => self.popup(menubar::leave_question()),
                }
            }
            Cmd::Diagnose => self.diagnose(crate::diag::Stage::Looking),
            Cmd::Mend => self.mend(),
            Cmd::QuitApp(k) => self.each_app(&k, "terminate"),
            Cmd::ShowAll => {
                for w in self.cx.sys.windows.clone().into_iter().filter(|w| w.min) {
                    self.activate(w.id)
                }
                unsafe { msg_send![&app(), unhideAllApplications: std::ptr::null_mut::<AnyObject>()] }
            }
            Cmd::MinimizeAll => {
                for w in self.cx.sys.windows.clone().into_iter().filter(|w| !w.min && w.id & sysinfo::LONE == 0) {
                    if self.find(w.id).is_some() {
                        self.minimize(w.id)
                    }
                }
                unsafe { msg_send![&app(), hideOtherApplications: std::ptr::null_mut::<AnyObject>()] }
            }
            Cmd::MenuCommand(_, n) => ax::choose(n),
            Cmd::Pin(p) => {
                if !self.cx.cfg.pinned(&p.key) {
                    self.cx.cfg.dock_pins.push(p)
                }
            }
            Cmd::Unpin(k) => self.cx.cfg.unpin(&k),
            Cmd::PinInto(k, to) => self.cx.cfg.fold(&k, &to),
            Cmd::PinOut(f, k) => self.cx.cfg.unfold(&f, &k),
            Cmd::FolderName(f, n) => {
                if let Some(p) = self.cx.cfg.dock_pins.iter_mut().find(|p| p.key == f) {
                    p.name = n
                }
            }
            Cmd::MovePin(k, to) => {
                let v = &mut self.cx.cfg.dock_pins;
                if let Some(i) = v.iter().position(|p| p.key == k) {
                    let p = v.remove(i);
                    let n = to.min(v.len());
                    v.insert(n, p)
                }
            }
            Cmd::PickWallpaper => {
                if let Some(p) = shellio::pick(crate::pictures::ENDINGS) {
                    let v = &mut self.cx.cfg.photos;
                    v.retain(|x| *x != p);
                    v.insert(0, p.clone());
                    v.truncate(12);
                    self.cx.cfg.set_wall(Some(p))
                }
            }
            Cmd::Picture(t) => {
                if let Some(p) = shellio::pick(crate::pictures::ENDINGS) {
                    let (tx, now) = (self.tx.clone(), self.wall_now(&t));
                    std::thread::spawn(move || {
                        let r = if t.starts_with("isender:") || t.starts_with("store:") { Ok(p.clone()) } else { crate::pictures::take(&t, std::path::Path::new(&p), &now) };
                        tx.send(Upd::Pic(t, r))
                    });
                }
            }
            Cmd::IconReset(k) => drop(self.cx.cfg.icons.remove(&k)),
            Cmd::IconPack(zip) => {
                if let Some(p) = shellio::pick(if zip { &["zip"] } else { &[] }) {
                    let (tx, l, look) = (self.tx.clone(), crate::pictures::names(&self.cx), self.cx.cfg.look.name());
                    std::thread::spawn(move || tx.send(Upd::Pics(crate::pictures::matches(std::path::Path::new(&p), &l, look))));
                }
            }
            Cmd::FinderAct(a) => {
                if let Some(t) = a.strip_prefix("copytext:") {
                    return shellio::set_clip_text(t);
                }
                let act = self.cx.sys.active;
                match self.find(act).filter(|n| matches!(self.panes[*n].v, V::Finder(_))) {
                    Some(n) => {
                        if let V::Finder(f) = &mut self.panes[n].v {
                            f.act(&a, &mut self.cx)
                        }
                        self.panes[n].s.dirty = true;
                        self.focus(act)
                    }
                    None => {
                        if let Some(p) = a.strip_prefix("go:") {
                            self.exec(Cmd::Finder(p.into()), 0)
                        }
                    }
                }
            }
            Cmd::DragWindow => {
                if let Some(n) = self.find(from) {
                    let s = &self.panes[n].s;
                    let c = cursor(self.cx.scale);
                    self.grip = Some(Grip::Move(from, (c.0 - s.x, c.1 - s.y)))
                }
            }
            Cmd::WindowsTaskbar => self.cx.cfg.mac_hide_dock = !self.cx.cfg.mac_hide_dock,
            Cmd::QuitShell => self.popup(menubar::quit_question()),
            Cmd::QuitNow => {
                let leaving = self.panes.iter().any(|p| matches!(&p.v, V::Boot(b) if b.phase == boot::Phase::Quit));
                if leaving || self.setup { self.quit = true } else { self.begin_boot(boot::Boot::quit(self.leaving.is_some())) }
            }
            Cmd::SetupDone => self.end_setup(),
            Cmd::SetupAgain => self.begin_setup(),
            Cmd::BootDone => self.end_boot(),
            Cmd::BootPreview => self.begin_boot(boot::Boot::preview()),
            Cmd::Channel(on) => {
                self.cx.cfg.update_test = on;
                self.exec(Cmd::UpdateCheck, 0)
            }
            Cmd::UpdateCheck => {
                self.cx.sys.update.state = UpState::Checking;
                update::check(self.tx.clone(), self.cx.cfg.update_repo.clone(), self.cx.cfg.update_test, false)
            }
            Cmd::UpdateInstall => {
                let u = &mut self.cx.sys.update;
                (u.state, u.pct, u.msg, u.windows_busy) = (UpState::Working, 0., String::new(), false);
                self.begin_boot(boot::Boot::update());
                update::install(self.tx.clone(), self.cx.cfg.update_repo.clone(), self.cx.cfg.update_test)
            }
            Cmd::MakeFolder(d) => drop(std::fs::create_dir(finder::unique(std::path::Path::new(&d), "untitled folder", ""))),
            Cmd::TrashFiles(v) => shellio::trash(v),
            Cmd::ClipFiles(v, cut) => shellio::clip_files(&v, cut),
            Cmd::PasteInto(d) => {
                if let Some((v, mv)) = shellio::paste_files() {
                    shellio::transfer(v, d, mv)
                }
            }
            Cmd::CopyText(t) => shellio::set_clip_text(&t),
            Cmd::PluginAct(id, a) if a == "\0enable" => {
                if !self.cx.cfg.plugins.contains(&id) {
                    self.cx.cfg.plugins.push(id)
                }
            }
            Cmd::PluginAct(id, a) => drop(self.plug.send(PMsg::Act(id, a))),
            Cmd::PluginFind(q) => drop(self.plug.send(PMsg::Find(q))),
            Cmd::PluginReload => self.reload_plugins(),
            Cmd::PluginFolder => self.exec(Cmd::Finder(crate::plugins::dir().to_string_lossy().into()), 0),
            Cmd::PluginRemove(id) => {
                self.cx.cfg.plugins.retain(|x| x != &id);
                self.bin(crate::plugins::dir(), &id)
            }
            Cmd::PluginInstall => {
                if let Some(p) = shellio::pick(&["zip"]) {
                    match crate::plugins::install(std::path::Path::new(&p), &crate::plugins::dir()) {
                        Ok(i) => self.tell(&format!("“{}” was added", i.name), "Turn it on in the list when you're ready."),
                        Err(e) => self.tell("That plugin couldn't be added", &e),
                    }
                    self.reload_plugins()
                }
            }
            Cmd::PluginNew => match crate::plugins::create(&crate::plugins::dir()) {
                Ok(p) => {
                    self.reload_plugins();
                    self.exec(Cmd::Finder(p.to_string_lossy().into()), 0)
                }
                Err(e) => self.tell("The plugin wasn't created", &e),
            },
            Cmd::ModOn(id) => {
                self.cx.cfg.mods.retain(|x| x != &id);
                self.cx.cfg.mods.push(id)
            }
            Cmd::ModOff(id) => self.cx.cfg.mods.retain(|x| x != &id),
            Cmd::ModReload => self.reload_mods(),
            Cmd::ModFolder => self.exec(Cmd::Finder(crate::mods::dir().to_string_lossy().into()), 0),
            Cmd::ModRemove(id) => {
                self.cx.cfg.mods.retain(|x| x != &id);
                self.bin(crate::mods::dir(), &id)
            }
            Cmd::ModNew(theme) => {
                let own = self.cx.cfg.tweak.clone();
                match crate::mods::create(&crate::mods::dir(), if theme { "my-theme" } else { "my-mod" }, theme.then_some(&own)) {
                    Ok(p) => {
                        self.reload_mods();
                        self.exec(Cmd::Finder(p.to_string_lossy().into()), 0)
                    }
                    Err(e) => self.tell("The mod wasn't created", &e),
                }
            }
            Cmd::ModInstall => {
                if let Some(p) = shellio::pick(&["zip"]) {
                    match crate::mods::install(std::path::Path::new(&p), &crate::mods::dir()) {
                        Ok(i) => self.tell(&format!("“{}” was added", i.name), "Turn it on in the list when you're ready."),
                        Err(e) => self.tell("That mod couldn't be added", &e),
                    }
                    self.reload_mods()
                }
            }
            // these belong to Windows
            Cmd::ConfigChanged => self.dirty(|v| matches!(v, V::Settings(_))),
            Cmd::WinUpdCheck | Cmd::WinUpdInstall | Cmd::LockImage(_) | Cmd::EarlyStart(_) | Cmd::ClassicMenus(_) | Cmd::Bluetooth(_) | Cmd::Gear(..) | Cmd::DismissNote(_) | Cmd::ClearNotes => {
                if matches!(c, Cmd::ClearNotes) {
                    self.local.clear()
                }
            }
            c => drop(self.work.send(c)),
        }
    }
    fn bin(&self, d: std::path::PathBuf, id: &str) {
        if !id.is_empty() && !id.contains(['/', '\\', '.']) {
            shellio::trash(vec![d.join(id).to_string_lossy().into()])
        }
    }
    fn reload_plugins(&self) {
        let _ = self.plug.send(PMsg::Enable(self.cx.cfg.plugins.clone(), true));
    }
    /// Hides or quits an app of someone else's, or closes ours.
    fn each_app(&mut self, k: &str, what: &str) {
        for id in self.panes.iter().filter(|p| p.v.window() && if let V::Sse(v) = &p.v { v.id == k } else { p.v.who().0 == k }).map(|p| p.s.id()).collect::<Vec<_>>() {
            if what == "hide" { self.minimize(id) } else { self.close(id) }
        }
        let Some(pid) = self.others.iter().find(|w| w.key == k).and_then(|w| sysinfo::spot(w.id)).map(|s| s.pid) else { return };
        unsafe {
            let a: Id = msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
            if !a.is_null() {
                let _: bool = if what == "hide" { msg_send![a, hide] } else { msg_send![a, terminate] };
            }
        }
    }

    // ---------------------------------------------------------------- frames

    fn frame(&mut self, n: usize) {
        self.frames += 1;
        let now = Instant::now();
        let p = &mut self.panes[n];
        let dt = (now - p.last).as_secs_f32().clamp(0.001, 0.034);
        p.last = now;
        p.s.dirty = false;
        let s = self.cx.scale;
        if let Some(b) = p.v.bounds(&self.cx) {
            p.s.place((b.x * s).round() as i32, (b.y * s).round() as i32, (b.w * s).ceil() as i32, (b.h * s).ceil() as i32);
            p.s.c.screen = (0., 0.);
            p.s.c.origin(b.x, b.y);
        } else {
            p.s.c.screen = (p.s.x as f32, p.s.y as f32);
        }
        let to = if p.dying { 0. } else { 1. };
        if p.fade != to {
            let slow = if matches!(p.v, V::Setup(_) | V::Boot(_)) { 5. } else { 1. };
            let k = dt / slow / if p.dying { 0.11 } else { 0.13 };
            p.fade = if to > p.fade { (p.fade + k).min(1.) } else { (p.fade - k).max(0.) };
        }
        p.s.alpha = p.fade;
        if p.dying {
            return p.s.push();
        }
        let (dw, dh) = p.s.size();
        let (w, h) = (dw as f32 / s, dh as f32 / s);
        p.s.c.clear();
        if matches!(p.v, V::Bar(_)) {
            // the Mac's menu bar is right underneath, so this one brings its own piece of wallpaper
            let f = r(0., 0., self.cx.screen.0, self.cx.screen.1);
            match &self.wall {
                Some(w) => p.s.c.image(w, f, 1.),
                None => p.s.c.rect(f, if self.cx.th.dark { rgb(0x20242c) } else { rgb(0x8fb4d8) }),
            }
        }
        let bd = self.cx.wall.clone();
        let mut ui = Ui::new(&mut p.s.c, &p.s.i, &mut p.s.m, &mut self.cx, dt, bd);
        let mut act = 0;
        match &mut p.v {
            V::Bar(v) => v.draw(&mut ui, w),
            V::Dock(v) => v.draw(&mut ui),
            V::ModBar(v) => v.draw(&mut ui),
            V::Island(v) => v.draw(&mut ui),
            V::Folder(v) => v.draw(&mut ui),
            V::Menu(v) => v.draw(&mut ui),
            V::Control(v) => v.draw(&mut ui),
            V::Notify(v) => v.draw(&mut ui),
            V::Spot(v) => v.draw(&mut ui),
            V::Launch(v) => v.draw(&mut ui),
            V::Alert(v) => v.draw(&mut ui),
            V::Stranger(v) => v.draw(&mut ui),
            V::Choose(v) => v.draw(&mut ui),
            V::Panel(v) => v.draw(&mut ui),
            V::Desktop(v) => v.draw(&mut ui),
            V::Setup(v) => v.draw(&mut ui),
            V::Boot(v) => v.draw(&mut ui),
            V::Toast(v) => v.draw(&mut ui),
            V::Start(v) => v.draw(&mut ui),
            V::Docs(v) => act = v.draw(&mut ui, w, h),
            V::Maker(v) => act = v.draw(&mut ui, w, h),
            V::Sysmon(v) => act = v.draw(&mut ui, w, h),
            V::Terminal(v) => act = v.draw(&mut ui, w, h),
            V::Maps(v) => act = v.draw(&mut ui, w, h),
            V::Sse(v) => act = v.draw(&mut ui, w, h),
            V::Space(v) => act = v.draw(&mut ui, w, h),
            V::Sender(v) => act = v.draw(&mut ui, w, h),
            V::Store(v) => act = v.draw(&mut ui, w, h),
            V::Finder(v) => act = v.draw(&mut ui, w, h),
            V::Settings(v) => act = v.draw(&mut ui, w, h),
            V::About(v) => act = v.draw(&mut ui, w, h),
            V::News(v) => act = v.draw(&mut ui, w, h),
            V::Diag(v) => act = v.draw(&mut ui, w, h),
        }
        ui.finish();
        let i = &p.s.i;
        let again = i.pressed || i.released || i.right || i.middle || i.wheel != 0. || !i.keys.is_empty() || !i.text.is_empty();
        p.s.i.end();
        p.s.dirty |= again;
        if p.fade < 1. {
            p.s.m.animating = true
        }
        p.s.present();
        let id = p.s.id();
        if matches!(&p.v, V::Toast(t) if t.done) {
            p.dying = true;
            p.fade = 0.
        }
        let wants = if let V::Sse(v) = &mut p.v { std::mem::take(&mut v.wants) } else { vec![] };
        for e in wants {
            self.update(Upd::PlugDo(e))
        }
        for c in std::mem::take(&mut self.cx.cmds) {
            self.exec(c, id)
        }
        match act {
            1 => self.close(id),
            2 => self.minimize(id),
            3 => self.zoom(id),
            _ => {}
        }
    }
    fn due(&self, p: &Pane) -> bool {
        !p.mini && (p.s.dirty || p.s.m.animating || (p.s.m.blink && p.last.elapsed().as_secs_f32() > p.s.m.pace) || p.fade != if p.dying { 0. } else { 1. })
    }

    // ---------------------------------------------------------------- input

    fn event(&mut self, e: Ev) {
        let s = self.cx.scale;
        let Some(n) = self.find(e.id) else { return };
        if let Some(g) = &self.grip {
            let c = cursor(s);
            match (&e.what, g) {
                (What::Move, Grip::Move(h, o)) => {
                    let (h, o) = (*h, *o);
                    let top = self.area().1 - (M * s) as i32;
                    if let Some(k) = self.find(h) {
                        let p = &mut self.panes[k].s;
                        p.x = c.0 - o.0;
                        p.y = (c.1 - o.1).max(top);
                        p.push()
                    }
                    return;
                }
                (What::Move, Grip::Size(h, ed, q, c0)) => {
                    let (h, ed, mut q, c0) = (*h, *ed, *q, *c0);
                    let (dx, dy) = (c.0 - c0.0, c.1 - c0.1);
                    let least = if let V::Sse(v) = &self.panes[n].v { sse::Sse::size(&self.cx.th, v.info.min) } else { (560., 320.) };
                    let (mw, mh) = (((least.0 + 2. * M) * s) as i32, ((least.1 + 2. * M) * s) as i32);
                    if ed & 1 != 0 { q.0 = (q.0 + dx).min(q.2 - mw) }
                    if ed & 2 != 0 { q.2 = (q.2 + dx).max(q.0 + mw) }
                    if ed & 4 != 0 { q.1 = (q.1 + dy).min(q.3 - mh) }
                    if ed & 8 != 0 { q.3 = (q.3 + dy).max(q.1 + mh) }
                    if let Some(k) = self.find(h) {
                        self.panes[k].s.place(q.0, q.1, q.2 - q.0, q.3 - q.1);
                        self.panes[k].s.dirty = true
                    }
                    return;
                }
                (What::Up, g) => {
                    let id = match g { Grip::Move(h, _) | Grip::Size(h, ..) => *h };
                    if let Grip::Move(..) = g {
                        // drop at a screen edge to tile
                        let w = self.px.0;
                        let t = if c.0 <= 2 { Some(Tile::Left) } else if c.0 >= w - 3 { Some(Tile::Right) } else if c.1 <= 2 { Some(Tile::Fill) } else { None };
                        if let Some(t) = t.filter(|_| self.find(id).map_or(false, |k| self.panes[k].v.sizes())) {
                            self.tile(id, t)
                        }
                    }
                    self.grip = None;
                    if let Some(k) = self.find(id) {
                        self.panes[k].s.i.down = false;
                        self.panes[k].s.i.released = true;
                        self.panes[k].s.dirty = true
                    }
                    return;
                }
                _ => {}
            }
        }
        // clicks elsewhere in the shell close a menu; the menu bar and panels handle their own
        if matches!(e.what, What::Down(_)) && self.popup_open() && !self.panes[n].v.popup() && !self.panes[n].v.strip() {
            self.dismiss()
        }
        let Some(n) = self.find(e.id) else { return };
        let p = &mut self.panes[n];
        let org = p.v.bounds(&self.cx).map_or((0., 0.), |b| (b.x, b.y));
        let pt = (e.at.0 + org.0, e.at.1 + org.1);
        let (sw, sh) = p.s.size();
        let mut edge = 0u8;
        if p.v.sizes() && matches!(e.what, What::Down(_)) {
            let q = r(M, M, sw as f32 / s - 2. * M, sh as f32 / s - 2. * M);
            if q.inset(-6.).has(pt) {
                if pt.0 < q.x + 4. { edge |= 1 }
                if pt.0 > q.right() - 4. { edge |= 2 }
                if pt.1 < q.y + 3. { edge |= 4 }
                if pt.1 > q.bottom() - 4. { edge |= 8 }
            }
        }
        let i = &mut p.s.i;
        i.shift = e.flags & (1 << 17) != 0;
        i.ctrl = e.flags & (1 << 20) != 0;
        i.alt = e.flags & (1 << 19) != 0;
        let mut now = true;
        match e.what {
            What::Move => {
                i.mouse = pt;
                i.inside = true;
                now = false
            }
            What::Leave => {
                i.inside = false;
                now = false
            }
            What::Down(dbl) => {
                if edge != 0 {
                    let q = (p.s.x, p.s.y, p.s.x + sw, p.s.y + sh);
                    self.grip = Some(Grip::Size(e.id, edge, q, cursor(s)));
                    p.saved = None;
                    return;
                }
                i.mouse = pt;
                i.inside = true;
                i.pressed = true;
                i.down = true;
                i.dbl = dbl
            }
            What::Up => {
                i.mouse = pt;
                i.released = true;
                i.down = false
            }
            What::Right => {
                i.mouse = pt;
                i.inside = true;
                i.right = true
            }
            What::Middle => {
                i.mouse = pt;
                i.inside = true;
                i.middle = true
            }
            What::Wheel(d) => {
                i.wheel += d;
                now = false
            }
            What::Key(code, text, f) => {
                let cmd = f & (1 << 20) != 0;
                let k = match code {
                    126 => Key::Up,
                    125 => Key::Down,
                    123 => Key::Left,
                    124 => Key::Right,
                    36 | 76 => Key::Enter,
                    53 => Key::Esc,
                    48 => Key::Tab,
                    51 => Key::Back,
                    117 => Key::Del,
                    115 => Key::Home,
                    119 => Key::End,
                    _ => match text.chars().next() {
                        Some(c) if cmd && c.is_ascii_alphanumeric() => Key::Cmd(c.to_ascii_lowercase()),
                        Some(c) if !cmd && !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c) => {
                            i.text.push_str(&text);
                            p.s.dirty = true;
                            return self.frame(n);
                        }
                        _ => return,
                    },
                };
                // a menu closes with Escape whatever has the keyboard
                if k == Key::Esc && p.v.popup() && matches!(p.v, V::Menu(_) | V::Control(_) | V::Notify(_)) {
                    return self.dismiss();
                }
                i.keys.push(k)
            }
        }
        p.s.dirty = true;
        if now {
            self.frame(n)
        }
    }

    // ---------------------------------------------------------------- state changes

    fn update(&mut self, u: Upd) {
        macro_rules! set {
            ($f:ident, $v:expr, $m:pat) => {{
                let v = $v;
                if self.cx.sys.$f != v {
                    self.cx.sys.$f = v;
                    self.dirty(|v| matches!(v, $m))
                }
            }};
        }
        let busy = self.panes.iter().any(|p| p.s.i.down && matches!(p.v, V::Control(_) | V::Settings(_)));
        match u {
            Upd::Host(h) => {
                let s = self.cx.sys.host.screen.clone();
                self.cx.sys.host = Host { screen: s, ..h };
                self.dirty(|_| true)
            }
            Upd::Audio(a) if !busy => {
                set!(audio, a.is_some(), V::Bar(_) | V::Panel(_) | V::Control(_));
                if let Some((v, m)) = a {
                    set!(volume, v, V::Bar(_) | V::Panel(_) | V::Control(_) | V::Settings(_));
                    set!(muted, m, V::Bar(_) | V::Panel(_) | V::Control(_) | V::Settings(_));
                }
            }
            Upd::Audio(_) => {}
            Upd::Outputs(o) => set!(outputs, o, V::Settings(_)),
            Upd::Battery(b) => set!(battery, b, V::Desktop(_) | V::Bar(_) | V::Panel(_) | V::Settings(_) | V::Notify(_)),
            Upd::Media(m) => {
                self.cx.sys.media = m;
                self.dirty(|v| matches!(v, V::Control(_) | V::Island(_)))
            }
            Upd::Load(c, m) => {
                let y = &mut self.cx.sys;
                y.cpu = c;
                y.mem = m;
                for (h, v) in [(&mut y.cpu_hist, c), (&mut y.mem_hist, m)] {
                    h.push(v);
                    if h.len() > 60 {
                        h.remove(0);
                    }
                }
                let b = y.battery.map_or(-1, |b| b.0 as i64);
                let _ = self.plug.send(PMsg::Facts(crate::plugins::Facts { cpu: (c * 100.) as i64, mem: (m * 100.) as i64, battery: b }));
                self.dirty(|v| matches!(v, V::Notify(_) | V::Sysmon(_)))
            }
            Upd::Trash(t) => set!(trash, t, V::Dock(_) | V::Desktop(_)),
            Upd::Drives(d) => set!(drives, d, V::Finder(_) | V::Settings(_)),
            Upd::Wifi(w) => set!(wifi, w, V::Bar(_) | V::Panel(_) | V::Control(_) | V::Settings(_)),
            Upd::Online(o) => set!(online, o, V::Bar(_) | V::Panel(_) | V::Control(_) | V::Settings(_)),
            Upd::Bright(b) if !busy => set!(brightness, b, V::Control(_) | V::Settings(_)),
            Upd::Bright(_) => {}
            Upd::Procs(p) => {
                self.cx.sys.procs = p;
                self.dirty(|v| matches!(v, V::Sysmon(_)))
            }
            Upd::Menus(m) => set!(active_menu, m, V::Bar(_)),
            Upd::Apps(a) => {
                self.cx.sys.apps = a;
                if !self.cx.cfg.pins_seeded {
                    self.seed()
                }
                self.dirty(|_| true)
            }
            Upd::Wins(w, a, n, full) => {
                self.others = w;
                self.front = a;
                self.front_app = n;
                self.full = full && self.cx.cfg.pause_in_games;
                self.merge();
                self.keep_clear()
            }
            Upd::Plug(i, o) => {
                set!(plugins, i, V::Settings(_));
                set!(plug, o, V::Bar(_) | V::Panel(_) | V::Notify(_))
            }
            Upd::PlugHits(q, h) => {
                self.cx.sys.plug_hits = (q, h);
                self.dirty(|v| matches!(v, V::Spot(_)))
            }
            Upd::PlugDo(e) => match e {
                crate::plugins::Effect::Notify(a, title, body) => {
                    self.local.insert(0, Note { id: 0xF000_0000 + self.local.len() as u32, app: a.clone(), title: title.clone(), body: body.clone(), time: chrono::Local::now().format("%-I:%M %p").to_string() });
                    self.local.truncate(20);
                    self.cx.sys.notes = self.local.clone();
                    if !self.cx.cfg.focus && !self.setup {
                        self.toast(&a, &title, &body)
                    }
                }
                crate::plugins::Effect::Open(u) => drop(self.work.send(Cmd::Uri(u))),
                crate::plugins::Effect::Copy(t) => shellio::set_clip_text(&t),
            },
            Upd::Up(f) => {
                let was = self.cx.sys.update.clone();
                f(&mut self.cx.sys.update);
                let u = self.cx.sys.update.clone();
                self.dirty(|v| matches!(v, V::Settings(_) | V::Boot(_)));
                if let (UpState::Working, UpState::Failed(e)) = (&was.state, &u.state) {
                    self.end_boot();
                    self.tell("Simple Shell wasn't updated", e)
                }
            }
            Upd::Starts(l) => {
                self.cx.sys.starts = l;
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Upd::Tell(t, b) => self.popup(Popup::Alert(t, b, "OK".into(), Box::new(Cmd::Dismiss))),
            Upd::Do(c) => self.exec(c, 0),
            Upd::Restored(r) => match r {
                Ok(c) => {
                    self.cx.cfg = *c;
                    self.reload_mods();
                    self.exec(Cmd::Show(Popup::Alert("Welcome back".into(), "Your settings, themes, icons and mods are as they were in the backup.".into(), "OK".into(), Box::new(Cmd::Dismiss))), 0)
                }
                Err(e) => self.exec(Cmd::Show(Popup::Alert("This backup can't be used".into(), e, "OK".into(), Box::new(Cmd::Dismiss))), 0),
            },
            Upd::Sender(n) => self.letter(n),
            Upd::Mended => self.diagnose(crate::diag::Stage::Tried),
            Upd::Fonts => {
                use_fonts(&self.cx.cfg);
                self.dirty(|_| true)
            }
            Upd::Pic(t, r) => self.pictured(t, r),
            Upd::Pics(l) => self.pictured_many(l),
            Upd::Restart => {
                // the guard sees the shell gone with its record in place, and starts the new version
                self.cfg.save();
                std::process::exit(0)
            }
            Upd::Wall(k, p) => {
                if k == self.wall_key {
                    let p = Arc::new(p);
                    self.cx.wall = Backdrop::new(&p, 0., 0., self.cx.th.blur * self.cx.scale);
                    self.cx.picture = Some(p.clone());
                    self.wall = Some(p);
                    self.paint_back();
                    self.dirty(|_| true)
                }
            }
        }
    }
    fn toast(&mut self, a: &str, t: &str, b: &str) {
        self.panes.retain(|p| !matches!(p.v, V::Toast(_)));
        self.panel(V::Toast(notify::Toast::new(a, t, b)));
    }
    /// First run: fill the Dock with familiar apps that are actually installed.
    fn seed(&mut self) {
        for w in ["safari", "google chrome", "firefox", "brave browser", "arc", "isender", "mail", "messages", "calendar", "notes", "photos", "music", "spotify", "discord", "steam", "visual studio code", "terminal"] {
            if let Some(a) = self.cx.sys.apps.iter().find(|a| a.name.to_lowercase() == w) {
                if self.cx.cfg.dock_pins.len() < 13 && !self.cx.cfg.dock_pins.iter().any(|p| p.key == a.key) {
                    self.cx.cfg.dock_pins.push(a.pin())
                }
            }
        }
        self.cx.cfg.pins_seeded = !self.cx.sys.apps.is_empty()
    }
    fn geometry(&mut self) {
        let (sc, k, _) = screen();
        let px = ((sc.0 * k) as i32, (sc.1 * k) as i32);
        if px == self.px && k == self.cx.scale {
            return;
        }
        self.px = px;
        self.cx.scale = k;
        self.cx.screen = sc;
        self.cx.sys.host.screen = format!("{} × {}", px.0, px.1);
        self.cx.th = self.theme();
        for p in &mut self.panes {
            p.s.c.s = k
        }
        self.wall_key.clear();
        self.wallpaper();
        self.layout();
        self.dirty(|_| true)
    }
    fn wallpaper(&mut self) {
        let key = wall_id(&self.cx.cfg, self.cx.th.dark);
        if key == self.wall_key {
            return;
        }
        self.wall_key = key.clone();
        let (w, h) = (self.px.0 as u32, self.px.1 as u32);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let built = crate::wallpaper::built_in(&key, false);
            let p = if let Some((l, d)) = built {
                let f = dir().join(format!("scene-{l}-{}-{w}x{h}.png", if d { "dark" } else { "light" }));
                std::fs::read(&f).ok().and_then(|b| decode(&b, 20000)).unwrap_or_else(|| {
                    let p = crate::wallpaper::draw(l, d, w, h);
                    let _ = p.save_png(&f);
                    p
                })
            } else {
                let img = match key.split_once('|').filter(|k| k.0.starts_with("heic-")) {
                    Some((m, path)) => std::fs::read(path).ok().and_then(|b| crate::heic::load(&b, m == "heic-dark")).map(|i| shrink(i, w.max(h) * 2)),
                    None => std::fs::read(&key).ok().and_then(|b| decode(&b, 5120)),
                };
                let Some(img) = img else { return };
                let mut c = Canvas::new(w, h, 1.);
                c.cover(&img, r(0., 0., w as f32, h as f32), 0.);
                c.px
            };
            tx.send(Upd::Wall(key, p))
        });
    }
    fn apply(&mut self) {
        if self.cx.cfg == self.cfg {
            return;
        }
        let old = std::mem::replace(&mut self.cfg, self.cx.cfg.clone());
        let c = self.cfg.clone();
        self.cx.icons.wear(&c);
        if c.font != old.font || c.emoji_font != old.emoji_font || c.look != old.look {
            use_fonts(&c)
        }
        if c.awake != old.awake {
            self.hold()
        }
        let (was, blur, fam, look) = (self.cx.th.dark, self.cx.th.blur, self.cx.th.fam, self.cx.th.look);
        self.cx.th = self.theme();
        if self.cx.th.fam != fam || self.cx.th.look != look {
            self.cx.icons.suit(&self.cx.th);
        self.cx.icons.wear(&self.cx.cfg);
            self.cx.icons.clear_masters();
            let (w, h) = settings::Settings::size(&self.cx.th);
            let k = self.cx.scale;
            for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Settings(_))) {
                let (dw, dh) = (((w + 2. * M) * k) as i32, ((h + 2. * M) * k) as i32);
                let (ow, oh) = p.s.size();
                p.s.place((p.s.x + (ow - dw) / 2).max(-(M * k) as i32), (p.s.y + (oh - dh) / 2).max(-(M * k) as i32), dw, dh)
            }
            self.layout()
        } else if c.own_desktop != old.own_desktop || c.finder_bar != old.finder_bar || (c.panel_pos, c.panel_at) != (old.panel_pos, old.panel_at) || island::Island::on(&c) != island::Island::on(&old) {
            self.layout()
        } else if c.mac_hide_dock != old.mac_hide_dock {
            self.own_bars()
        }
        if c.mods != old.mods || self.cx.th.dark != was {
            self.reload_mods()
        }
        if c.plugins != old.plugins {
            let _ = self.plug.send(PMsg::Enable(c.plugins.clone(), false));
        }
        if self.cx.th.dark != was || c.icon_style != old.icon_style {
            self.cx.icons.clear_masters()
        }
        if self.cx.th.dark != was || c.mode != old.mode {
            desk::set_dark(self.cx.th.dark)
        }
        if (self.cx.th.blur - blur).abs() > 0.01 {
            if let Some(p) = &self.wall {
                self.cx.wall = Backdrop::new(p, 0., 0., self.cx.th.blur * self.cx.scale)
            }
        }
        self.wallpaper();
        if c.launch_at_login != old.launch_at_login {
            desk::autostart(c.launch_at_login)
        }
        sysinfo::APP_MENUS.store(c.mac_app_menus, Relaxed);
        sysinfo::ISLAND.store(island::Island::on(&c), Relaxed);
        if c.mac_app_menus && !old.mac_app_menus && !self.setup {
            ax::trusted(true);
        }
        self.save_at = Some(Instant::now() + Duration::from_millis(600));
        self.dirty(|_| true)
    }
    fn reload_mods(&self) {
        if let Some(r) = &self.cx.runner {
            r.enable(&self.cx.cfg.mods, self.cx.th.dark)
        }
    }
    fn poll_mods(&mut self) {
        let Some(r) = self.cx.runner.clone() else { return };
        let n = r.news.load(Relaxed);
        if n != self.mod_news {
            self.mod_news = n;
            let had = self.cx.mods.bar;
            self.cx.mods = r.state();
            self.cx.cfg.mod_tweak = self.cx.mods.tweak.clone();
            self.cx.cfg.mod_wallpaper = self.cx.mods.wallpaper.clone();
            if had.is_some() != self.cx.mods.bar.is_some() {
                self.layout()
            }
            self.dirty(|_| true)
        }
        for i in 0..2 {
            let d = r.drawn[i].load(Relaxed);
            if d != self.mod_drawn[i] {
                self.mod_drawn[i] = d;
                self.dirty(|v| if i == 0 { matches!(v, V::ModBar(_)) } else { matches!(v, V::Boot(_)) })
            }
        }
    }
    /// Once-a-second upkeep.
    /// Looks at everything we need to work. What may take a while is looked at beside us.
    fn diagnose(&mut self, stage: crate::diag::Stage) {
        use crate::diag::*;
        let c = self.cx.cfg.clone();
        begin(&["bars", "game", "dock", "access", "wall", "save", "crash", "net", "isender", "update"], stage);
        if !self.panes.iter().any(|p| matches!(p.v, V::Diag(_)) && !p.dying) {
            let (w, h) = diag::Diag::size(&self.cx.th, self.cx.screen.1);
            self.window(V::Diag(Default::default()), "Diagnostics", w, h)
        }
        if self.cx.th.stock {
            off("bars", "The Default look uses the Mac's own")
        } else {
            let there = |f: fn(&V) -> bool| self.panes.iter().any(|p| f(&p.v) && !p.dying && p.s.visible);
            let bar = self.cx.th.bar_h <= 0. || there(|v| matches!(v, V::Bar(_)));
            let dock = there(|v| matches!(v, V::Dock(_) | V::Panel(_) | V::ModBar(_)));
            if self.full {
                ok("bars", "Hidden, because an app is in full screen")
            } else {
                test("bars", bar && dock, "They are on the screen", if bar { "The Dock or taskbar isn't on the screen" } else { "The menu bar isn't on the screen" }, true)
            }
        }
        ok("game", if self.full { "An app is in full screen" } else { "No app is in full screen" });
        if !c.mac_hide_dock || self.cx.th.stock {
            off("dock", "It stays, as chosen in Settings")
        } else {
            test("dock", !surface::dock_shown(), "Hidden", "The Mac's own Dock is showing as well", true)
        }
        test("access", ax::trusted(false), "Allowed", "Without it, windows can't be moved, closed or brought to the front. Turn Simple Shell on in the list that opens", true);
        test("wall", self.cx.picture.is_some() || self.wall.is_some() || self.cx.th.stock, "Loaded", "The picture couldn't be loaded", true);
        match &self.cx.sys.update.state {
            UpState::Available => bad("update", &format!("{} is out", crate::update::pretty(&self.cx.sys.update.version)), true),
            UpState::Failed(e) => bad("update", e, true),
            _ => ok("update", &format!("Simple Shell {}", crate::update::pretty(crate::update::VERSION))),
        }
        std::thread::spawn(common);
        self.dirty(|v| matches!(v, V::Diag(_)))
    }
    /// Tries what we know against what was found, and looks again.
    fn mend(&mut self) {
        let l = crate::diag::sick();
        crate::diag::mending();
        for i in l {
            match i {
                "bars" => self.layout(),
                "dock" => {
                    // the usual way to hide it begins anew
                    self.docked = (None, 0);
                    self.layout()
                }
                "access" => drop(ax::trusted(true)),
                "wall" => {
                    self.wall_key.clear();
                    self.wallpaper()
                }
                "isender" => {
                    if let Some(e) = crate::sender::get() {
                        e.send(crate::sender::engine::Do::Reconnect)
                    }
                }
                "update" => self.exec(Cmd::Settings("Software Update".into()), 0),
                _ => {}
            }
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            tx.send(Upd::Mended)
        });
        self.dirty(|v| matches!(v, V::Diag(_)))
    }
    fn upkeep(&mut self) {
        self.tick = Instant::now();
        self.helpers();
        if self.cx.cfg.mac_hide_dock && !self.setup && self.quit_at_rest() && surface::dock_shown() {
            let since = *self.docked.0.get_or_insert_with(Instant::now);
            if since.elapsed() > Duration::from_secs(4) && self.docked.1 < 4 {
                self.docked = (None, self.docked.1 + 1);
                std::thread::spawn(desk::dock_again);
            }
        } else {
            self.docked.0 = None
        }
        if !self.setup && crate::sync::tick(&mut self.cx.cfg) {
            self.dirty(|_| true)
        }
        if self.save_at.map_or(false, |t| t < Instant::now()) {
            self.save_at = None;
            self.cfg.save()
        }
        if self.cx.cfg.mode == Mode::Auto && self.cx.cfg.dark() != self.cx.th.dark {
            self.cx.th = self.theme();
            self.reload_mods();
            self.cx.icons.clear_masters();
            desk::set_dark(self.cx.th.dark);
            self.wallpaper();
            self.dirty(|_| true)
        }
        self.geometry();
        let old_enough = self.born.elapsed() > Duration::from_secs(30);
        if self.checked.is_none() && old_enough {
            if let Some(o) = update::old() {
                std::thread::spawn(move || std::fs::remove_dir_all(o));
            }
        }
        if self.checked.map_or(old_enough, |t| t.elapsed() > Duration::from_secs(300)) {
            self.checked = Some(Instant::now());
            if self.cx.cfg.update_auto && !self.cx.cfg.update_repo.trim().is_empty() {
                update::check(self.tx.clone(), self.cx.cfg.update_repo.clone(), self.cx.cfg.update_test, true)
            }
        }
        // macOS doesn't always let a window come up at the first try
        if let Some((id, t)) = self.rising {
            if t.elapsed() > Duration::from_millis(250) {
                self.rising = None;
                if let Some(n) = self.find(id).filter(|_| sysinfo::on_top() != std::process::id() as i32) {
                    self.panes[n].s.insist()
                }
            }
        }
        // after an update, once
        if self.cx.cfg.news && !self.setup && self.born.elapsed() > Duration::from_secs(4) && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_) | V::Setup(_))) {
            self.popup(Popup::News)
        }
        let u = &self.cx.sys.update;
        let fresh = self.asked.as_ref().map_or(true, |(v, t)| *v != u.version || t.elapsed() > Duration::from_secs(86_400));
        if u.state == UpState::Available && self.cx.cfg.update_auto && fresh && !self.setup && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_))) {
            let v = u.version.clone();
            self.asked = Some((v.clone(), Instant::now()));
            self.panes.retain(|p| !matches!(p.v, V::Toast(_)));
            self.panel(V::Toast(notify::Toast::update(&v)));
        }
        for p in &mut self.panes {
            match &mut p.v {
                V::Finder(f) => p.s.dirty |= f.poll(),
                V::Desktop(d) => p.s.dirty |= d.poll(),
                _ => {}
            }
        }
    }
    /// Takes one event from macOS, waiting at most this long.
    fn pump(&mut self, wait: f64) -> bool {
        unsafe {
            let d: Obj = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: wait];
            let e: Id = msg_send![&app(), nextEventMatchingMask: usize::MAX, untilDate: &*d, inMode: &*ns("kCFRunLoopDefaultMode"), dequeue: true];
            if e.is_null() {
                return false;
            }
            let _: () = msg_send![&app(), sendEvent: e];
            true
        }
    }
    fn run(&mut self, rx: &mpsc::Receiver<Upd>, until: Option<Duration>) {
        let start = Instant::now();
        let mut spot = (0, 0);
        let mut corner = crate::corners::Watch::default();
        while !self.quit && until.map_or(true, |u| start.elapsed() < u) {
            autoreleasepool(|_| {
                let busy = self.panes.iter().any(|p| self.due(p));
                if self.pump(if busy { 0. } else { 0.04 }) {
                    for _ in 0..200 {
                        if !self.pump(0.) {
                            break;
                        }
                    }
                }
                loop {
                    let v = EVS.with(|e| std::mem::take(&mut *e.borrow_mut()));
                    if v.is_empty() {
                        break;
                    }
                    let mut it = v.into_iter().peekable();
                    while let Some(e) = it.next() {
                        // consecutive moves on one window collapse into the last
                        if matches!(e.what, What::Move) && it.peek().map_or(false, |n| matches!(n.what, What::Move) && n.id == e.id) {
                            continue;
                        }
                        self.event(e)
                    }
                }
                match HOT.swap(0, Relaxed) {
                    1 if self.cx.cfg.mac_shortcuts && !self.setup => self.popup(Popup::Spotlight),
                    2 if self.cx.cfg.mac_shortcuts && !self.setup => self.popup(Popup::Launchpad),
                    3 => self.quit = true,
                    _ => {}
                }
                while let Ok(u) = rx.try_recv() {
                    self.update(u)
                }
                self.keyboard();
                let c = cursor(self.cx.scale);
                let held = unsafe { let b: usize = msg_send![class!(NSEvent), pressedMouseButtons]; b != 0 };
                if c != spot {
                    spot = c;
                    for p in &mut self.panes {
                        p.s.sieve(c, held && p.s.i.down)
                    }
                }
                if let Some(i) = corner.step(crate::corners::corner(c, self.px), !held && !self.full && !self.setup, Instant::now()) {
                    let a = self.cx.cfg.corners[i].clone();
                    if a == "desktop" {
                        let any = self.cx.sys.windows.iter().any(|w| !w.min);
                        self.exec(if any { Cmd::MinimizeAll } else { Cmd::ShowAll }, 0)
                    } else if let Some(c) = crate::corners::cmd(&a, false) {
                        self.exec(c, 0)
                    }
                }
                // a press in another app closes our menus
                if held && self.popup_open() && !self.over(c) {
                    self.dismiss()
                }
                self.poll_mods();
                for p in &mut self.panes {
                    match &mut p.v {
                        V::Sse(v) => p.s.dirty |= v.fresh(),
                        V::Terminal(t) => p.s.dirty |= t.fresh(),
                        V::Maps(m) => p.s.dirty |= m.fresh(),
                        _ => {}
                    }
                }
                if self.cx.icons.pump() {
                    self.dirty(|_| true)
                }
                if self.tick.elapsed() > Duration::from_secs(1) {
                    self.upkeep()
                }
                let t = chrono::Local::now().format(if self.cx.cfg.clock_seconds { "%d%H%M%S" } else { "%d%H%M" }).to_string();
                if t != self.clock {
                    self.clock = t;
                    self.dirty(|v| matches!(v, V::Bar(_) | V::Panel(_)))
                }
                sysinfo::WANT_PROCS.store(self.panes.iter().any(|p| matches!(p.v, V::Sysmon(_))), Relaxed);
                self.apply();
                let t0 = Instant::now();
                let mut n = 0;
                let mut drew = false;
                while n < self.panes.len() {
                    if self.due(&self.panes[n]) {
                        self.frame(n);
                        drew = true
                    }
                    n += 1
                }
                let before = self.panes.len();
                self.panes.retain(|p| !(p.dying && p.fade <= 0.));
                if self.panes.len() != before {
                    self.merge()
                }
                if drew {
                    unsafe {
                        let _: () = msg_send![class!(CATransaction), flush];
                    }
                    // pace to the display instead of spinning
                    std::thread::sleep(Duration::from_millis(8).saturating_sub(t0.elapsed()))
                }
            })
        }
        self.cfg.save()
    }
    /// On a real Mac, by the build: windows that are clicked in the Dock come to the front, and the Mac's Dock goes away.
    fn check(&mut self, rx: &mpsc::Receiver<Upd>) {
        let sec = Duration::from_secs;
        println!("accessibility {}", ax::trusted(false));
        println!("dock there before: {}", surface::dock_shown());
        desk::begin();
        self.exec(Cmd::Finder(String::new()), 0);
        self.run(rx, Some(sec(2)));
        let ours = self.panes.iter().find(|p| p.v.window()).map_or(0, |p| p.s.id());
        for a in ["TextEdit", "Calculator"] {
            let _ = ffi::run("/usr/bin/open", &["-a", a]);
            self.run(rx, Some(sec(4)));
        }
        let me = std::process::id() as i32;
        println!("another app on top: {}", sysinfo::on_top() != me);
        if let Some(n) = self.find(ours) {
            self.panes[n].s.focus()
        }
        self.run(rx, Some(Duration::from_millis(400)));
        println!("our window comes up at once: {}", sysinfo::on_top() == me);
        for w in sysinfo::pile() {
            println!("  {w}")
        }
        self.activate(ours);
        self.run(rx, Some(sec(2)));
        println!("our window comes up: {}", sysinfo::on_top() == me);
        for w in sysinfo::pile() {
            println!("  {w}")
        }
        for a in ["TextEdit", "Calculator"] {
            let Some(w) = self.others.iter().find(|w| w.app == a).cloned() else { println!("{a} has no window"); continue };
            self.activate(w.id);
            self.run(rx, Some(sec(2)));
            let pid = sysinfo::spot(w.id).map_or(0, |s| s.pid);
            println!("{a} comes up: {} and has the keyboard: {}", sysinfo::on_top() == pid, sysinfo::in_front() == pid)
        }
        // an old note that says it is done already
        let _ = std::fs::write(dir().join("before.json"), "{\"dock_changed\":true}");
        self.cx.cfg.mac_hide_dock = true;
        self.run(rx, Some(sec(12)));
        println!("dock hidden: {}", !surface::dock_shown());
        desk::restore();
        self.cx.cfg.mac_hide_dock = false;
        self.run(rx, Some(sec(4)));
        println!("dock back: {}", surface::dock_shown())
    }
    /// Whether the pointer is over something of ours.
    fn over(&self, c: (i32, i32)) -> bool {
        self.panes.iter().any(|p| {
            let (w, h) = p.s.size();
            let (x, y) = (c.0 - p.s.x, c.1 - p.s.y);
            !p.dying && x >= 0 && y >= 0 && x < w && y < h && p.s.picture().pixel(x as u32, y as u32).map_or(false, |c| c.alpha() > 0) && !matches!(p.v, V::Desktop(_))
        })
    }
    /// Notices windows gaining and losing the keyboard.
    fn keyboard(&mut self) {
        let mut any = false;
        for p in &mut self.panes {
            let k = p.s.is_key();
            if k != p.s.i.focused {
                p.s.i.focused = k;
                p.s.dirty = true;
                any = true
            }
        }
        if any {
            self.merge()
        }
    }
}
fn region() -> String {
    unsafe {
        let l: Obj = msg_send![class!(NSLocale), currentLocale];
        let c: Id = msg_send![&l, objectForKey: &*ns("kCFLocaleCountryCodeKey")];
        ffi::text(c)
    }
}
/// Runs plugin scripts away from the interface, so a slow one can't make it stutter.
fn plugin_thread(tx: Tx, rx: mpsc::Receiver<PMsg>) {
    std::thread::spawn(move || {
        let d = crate::plugins::dir();
        crate::plugins::seed(&d);
        let mut h = crate::plugins::Host::new(d);
        let mut on: Vec<String> = vec![];
        let mut next = Instant::now();
        loop {
            match rx.recv_timeout(next.saturating_duration_since(Instant::now()).max(Duration::from_millis(1))) {
                Ok(PMsg::Enable(v, again)) => {
                    on = v;
                    h.enable(&on, again);
                    next = Instant::now()
                }
                Ok(PMsg::Act(id, a)) => {
                    h.action(&id, &a);
                    next = Instant::now()
                }
                Ok(PMsg::Find(q)) => {
                    let r = if q.is_empty() { vec![] } else { h.search(&q) };
                    tx.send(Upd::PlugHits(q, r))
                }
                Ok(PMsg::Facts(f)) => *h.facts.lock().unwrap() = f,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            if next <= Instant::now() {
                let o = h.tick();
                tx.send(Upd::Plug(h.list(), o));
                next = Instant::now() + Duration::from_secs(if on.is_empty() { 5 } else { 1 })
            }
            for e in h.effects() {
                tx.send(Upd::PlugDo(e))
            }
        }
    });
}
fn shell(demo: Option<(Look, &str)>) {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let _ = std::fs::write(dir().join("crash.log"), format!("{}\n{i}\n", chrono::Local::now()));
        old(i)
    }));
    autoreleasepool(|_| unsafe {
        let a = app();
        // an accessory: no Dock icon and no menu bar of its own
        let _: bool = msg_send![&a, setActivationPolicy: 1isize];
        let _: () = msg_send![&a, finishLaunching];
    });
    if demo.is_none() {
        desk::begin();
        hotkeys()
    }
    let (mtx, rx) = mpsc::channel();
    let tx = Tx(mtx);
    let (wtx, wrx) = mpsc::channel();
    sysinfo::worker(wrx);
    let mut cfg = if demo.is_some() { Config { setup_done: true, mac_hide_dock: false, mac_app_menus: false, mac_keep_clear: false, ..Default::default() } } else { Config::load() };
    if let Some((l, _)) = demo {
        cfg.look = l
    }
    cfg.pin_core(None);
    if cfg.update_repo.is_empty() {
        cfg.update_repo = option_env!("SS_REPO").unwrap_or("").into()
    }
    let (ptx, prx) = mpsc::channel();
    plugin_thread(tx.clone(), prx);
    let _ = ptx.send(PMsg::Enable(cfg.plugins.clone(), false));
    let (sc, k, _) = screen();
    let px = ((sc.0 * k) as i32, (sc.1 * k) as i32);
    if !cfg.setup_done && desk::is_dark() {
        cfg.mode = Mode::Dark
    }
    let th = Theme::new(&cfg);
    // a small stand-in keeps start-up instant while the full wallpaper is prepared
    let mini = crate::wallpaper::render(cfg.look, th.dark, (px.0 / 8).max(1) as u32, (px.1 / 8).max(1) as u32);
    let wall = Backdrop::scaled(&Arc::new(mini), 0., 0., th.blur * k, 8.);
    crate::mods::seed(&crate::mods::dir());
    let runner = Arc::new(crate::mods::Runner::spawn(crate::mods::dir(), || {}));
    if !std::env::args().any(|a| a == "--safe") {
        runner.enable(&cfg.mods, cfg.dark())
    }
    let mut icons = IconStore::new(|| {});
    icons.fam = th.fam;
    let sys = Sys { cores: sysinfo::cores(), host: Host { user: std::env::var("USER").unwrap_or_default(), screen: format!("{} × {}", px.0, px.1), ..Default::default() }, drives: shellio::drives(), notes_ok: true, online: true, ..Default::default() };
    sysinfo::APP_MENUS.store(cfg.mac_app_menus, Relaxed);
    sysinfo::ISLAND.store(island::Island::on(&cfg), Relaxed);
    let mut sh = Shell {
        cx: Cx { cfg: cfg.clone(), th, sys, cmds: vec![], icons, wall, walls: Default::default(), screen: sc, scale: k, picture: None, runner: Some(runner), mods: Default::default() },
        cfg,
        panes: vec![],
        tx: tx.clone(),
        work: wtx,
        back: None,
        wall: None,
        wall_key: String::new(),
        grip: None,
        index: Default::default(),
        indexed: None,
        others: vec![],
        front: 0,
        front_app: String::new(),
        save_at: None,
        clock: String::new(),
        tick: Instant::now(),
        quit: false,
        px,
        plug: ptx,
        local: vec![],
        mod_news: 0,
        mod_drawn: [0; 2],
        setup: false,
        full: false,
        asked: None,
        checked: None,
        born: Instant::now(),
        rising: None,
        help: Default::default(),
        docked: (None, 0),
        coffee: None,
        leaving: None,
        nudged: Default::default(),
        frames: 0,
    };
    sh.cx.th = sh.theme();
    sh.wallpaper();
    if !sh.cx.cfg.setup_done {
        sh.begin_setup()
    } else if demo.is_none() && sh.cx.cfg.boot_screen && std::env::args().any(|a| a == "--startup") {
        sh.setup = true;
        sh.begin_boot(boot::Boot::startup());
        if sh.cx.cfg.sound_boot && !sh.cx.cfg.quiet() {
            crate::sound::play("boot")
        }
    } else {
        sh.layout()
    }
    sysinfo::spawn(tx, k);
    if let Some((_, what)) = demo {
        // used by the build to photograph the real thing
        for w in what.split(',') {
            match w {
                "files" => sh.exec(Cmd::Finder(String::new()), 0),
                "settings" => sh.exec(Cmd::Settings("Themes".into()), 0),
                "docs" => sh.exec(Cmd::Docs("start".into()), 0),
                "start" => sh.exec(Cmd::Show(Popup::Launchpad), 0),
                "tray" => sh.exec(Cmd::Show(Popup::Control), 0),
                "news" => sh.exec(Cmd::Show(Popup::News), 0),
                "setup" => sh.begin_setup(),
                _ => {}
            }
        }
        if what == "raise" {
            return sh.check(&rx);
        }
        sh.run(&rx, Some(Duration::from_secs(12)));
        println!("frames {}  windows seen {}  apps {}  icons ok", sh.frames, sh.others.len(), sh.cx.sys.apps.len());
        return;
    }
    if sh.cx.cfg.setup_done {
        desk::set_dark(sh.cx.th.dark);
        crate::sealed::begin();
        if crate::sender::known() {
            sh.isender();
        }
        // SS_OPEN=maps opens one of our apps right away, for tests and pictures
        if std::env::var_os("SS_OPEN").is_some() {
            crate::sealed::peek()
        }
        for a in std::env::var("SS_OPEN").iter().flat_map(|a| a.split(',')) {
            sh.exec(if a == "settings" { Cmd::Settings("Desktop & Dock".into()) } else if a.ends_with(".sse") { Cmd::Open(a.into()) } else { Cmd::Launch(a.into(), String::new()) }, 0)
        }
    }
    sh.run(&rx, None);
    crate::sender::close();
    let leaving = sh.leaving;
    drop(sh);
    desk::restore();
    if let Some(wipe) = leaving {
        if wipe {
            crate::vault::forget();
            let _ = std::fs::remove_dir_all(dir());
        }
        if let Some(b) = update::bundle() {
            shellio::trash(vec![b.to_string_lossy().into()])
        }
    }
}
/// Plays one of our sounds through macOS' own player.
pub fn play(name: &str, b: &[u8]) {
    let p = std::env::temp_dir().join(format!("simple-shell-{name}.wav"));
    if std::fs::write(&p, b).is_ok() {
        let _ = std::process::Command::new("/usr/bin/afplay").arg(&p).status();
    }
}
/// Starts the shell and brings the Mac's own back if it crashes.
fn guard() {
    // one at a time
    let Ok(f) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(dir().join("lock")) else { return };
    use std::os::fd::AsRawFd;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let mut first = std::env::args().any(|a| a == "--startup");
    let safe = std::env::args().any(|a| a == "--safe");
    let mut crashes: Vec<Instant> = vec![];
    loop {
        let mut c = std::process::Command::new(&exe);
        c.arg("--shell");
        if std::mem::take(&mut first) {
            c.arg("--startup");
        }
        if safe {
            c.arg("--safe");
        }
        let Ok(mut ch) = c.spawn() else { return desk::restore() };
        let _ = ch.wait();
        // a clean quit removes the record of what was changed
        if !desk::altered() {
            return;
        }
        crashes.retain(|t| t.elapsed() < Duration::from_secs(60));
        crashes.push(Instant::now());
        if crashes.len() >= 3 {
            // a bad update: go back to the version before it
            if let (Some(app), Some(old)) = (update::bundle(), update::old()) {
                let bad = app.with_file_name("Simple Shell (broken).app");
                let _ = std::fs::remove_dir_all(&bad);
                if old.exists() && std::fs::rename(&app, &bad).is_ok() && std::fs::rename(&old, &app).is_ok() {
                    crashes.clear();
                    continue;
                }
            }
            return desk::restore();
        }
    }
}
pub fn main() {
    let a: Vec<String> = std::env::args().collect();
    if let Some(c) = crate::sse::chore(&a) {
        std::process::exit(c)
    }
    crate::sse::ASIDE.store(true, std::sync::atomic::Ordering::Relaxed);
    match a.get(1).map(|s| s.as_str()) {
        Some("--restore") => desk::restore(),
        Some("--shell") => shell(None),
        // --demo <look> <what>: twelve seconds on screen, changing nothing
        Some("--demo") => {
            let l = a.get(2).and_then(|n| Look::ALL.iter().copied().find(|l| format!("{l:?}").eq_ignore_ascii_case(n))).unwrap_or(Look::GoldenGate);
            shell(Some((l, a.get(3).map_or("files", |s| s))))
        }
        _ => guard(),
    }
}
