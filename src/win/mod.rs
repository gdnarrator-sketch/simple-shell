//! The Windows front end: owns every surface, routes input, and carries out commands.
mod install;
mod apart;
mod beneath;
mod eye;
mod arrange;
mod clips;
mod display;
mod drive;
pub mod reel;
pub mod pdf;
pub mod mic;
mod shots;
pub mod voices;
mod silent;
mod wobble;
mod ears;
pub mod apps;
pub mod desk;
pub mod fx;
pub mod gpu;
pub mod choose;
pub mod cutter;
pub mod film;
pub mod live;
pub mod perf;
pub mod shellio;
pub mod skin;
pub mod sounds;
mod startup;
mod shift;
mod desks;
mod zoom;
mod routine;
mod keep;
pub mod asks;
mod line;
mod unzip;
pub mod surface;
pub mod shield;
pub mod sysinfo;
pub mod tray;
pub mod update;
pub mod watch;
pub mod wayfarer;

use crate::config::*;
use crate::gfx::*;
use crate::icons::IconStore;
use crate::sys::*;
use crate::theme::Theme;
use crate::ui::*;
use crate::views::window::M;
use crate::views::{self, *};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use surface::Surface;
use watch::{Combo, Deco, Hot};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Updates from background threads.
pub enum Upd {
    /// What was found out about a window somebody asked about
    Facts(Box<crate::what::Facts>),
    /// A desktop to pack or to open, and one whose documents are out
    Packing(Box<views::packing::Packing>),
    /// An app asks for a file; more than one is fine; what lies in front of the sheet; it is done, and who goes on
    Asked(views::finder::ask::Wish),
    AskMany(isize),
    AskFront(isize),
    AskDone(isize),
    /// The pointer waits at the top edge of an app in full screen
    Reach,
    /// An app's own bar may have changed its color by now
    Tint(isize, [Col; 2]),
    Unpacked(Box<(crate::deskpack::Desk, Vec<Option<std::path::PathBuf>>, Option<std::path::PathBuf>)>),
    /// What fills the disk, by kind, and whether everything is counted
    Kinds(Vec<(String, u64)>, bool),
    /// What the Dock's glass covers besides the wallpaper
    Beneath(usize, Option<Arc<Backdrop>>),
    /// One of our windows is there, and its picture is wanted
    Sheet(isize),
    /// A picture read for a target, and several icons at once
    Pic(String, std::result::Result<String, String>),
    Pics(Vec<(String, String)>),
    Starts(Vec<StartApp>),
    Restored(std::result::Result<Box<Config>, String>),
    Sender(Option<crate::sender::engine::Note>),
    /// A typeface has arrived
    Fonts,
    Host(Host),
    Using(Vec<(bool, String)>),
    NoteApps(Vec<(String, u8)>),
    Audio(Option<(f32, bool)>),
    Outputs(Vec<(String, String, bool)>),
    Battery(Option<(u8, bool)>),
    Load(f32, f32),
    Trash(u32),
    Drives(Vec<Drive>),
    Wifi(Option<Wifi>),
    Line(crate::line::Line),
    Online(bool),
    Bright(Option<f32>),
    Media(Option<Media>),
    Notes(Option<Vec<Note>>),
    Bluetooth(Option<bool>),
    Gear(Vec<crate::ears::Gear>),
    Apps(Arc<Vec<App>>),
    Wins { windows: Vec<Win>, active: isize, app: String, menu: Vec<Item>, full: bool, decos: Vec<Deco> },
    Deco(isize, Option<(i32, i32, i32, i32)>),
    /// A window of another app is being dragged or resized
    Grabbed(isize),
    Hot(Hot),
    /// Apps that play sound
    Voices(Vec<Voice>),
    /// A picture of the screen is on disk; or why not
    Shot(std::result::Result<String, String>, Arc<Pixmap>),
    /// A recording has ended
    Reel(std::result::Result<String, String>),
    /// The seconds before a picture are over
    ShotGo(u32),
    Screens(Vec<Screen>),
    Drive(crate::drive::Stand),
    /// So many of so many files are gone at once
    DriveAsks(usize, usize),
    Wall(String, Pixmap),
    Picked(String),
    Theme(String),
    Procs(Vec<Proc>),
    MenuUp(isize),
    Plug(Vec<crate::plugins::Info>, Vec<crate::plugins::Out>),
    PlugHits(String, Vec<crate::plugins::Hit>),
    PlugDo(crate::plugins::Effect),
    PlugFile(String),
    ModFile(String),
    PlugDone(std::result::Result<String, String>),
    /// Changes the update status
    Up(Box<dyn FnOnce(&mut Update) + Send>),
    /// A new version is in place: start it
    Restart,
    /// title, details
    Tell(String, String),
    Perf(Box<dyn FnOnce(&mut Perf) + Send>),
    Tray(Vec<TrayIcon>),
    Wayfarer(Box<dyn FnOnce(&mut Wayfarer) + Send>),
    /// Installed: true when it worked
    WayfarerDone(bool),
    /// Changes what SimpleOS Defender shows
    Shield(Box<dyn FnOnce(&mut Shield) + Send>),
    /// A notice that may ask something; they come one after another
    Toast(notify::Toast),
    Pop(Popup),
    /// Windows gave us a file to open
    Handed(String, String),
    Do(Cmd),
    /// The next step of a shortcut
    Step(u32),
    /// Time to see whether solving things has helped
    Mended,
}
impl Upd {
    fn name(&self) -> &'static str {
        match self {
            Upd::Wins { .. } => "windows",
            Upd::Deco(..) | Upd::Grabbed(_) => "title bar",
            Upd::Hot(_) => "hotkey",
            Upd::Wall(..) => "wallpaper",
            Upd::MenuUp(_) => "menu",
            Upd::Load(..) | Upd::Battery(_) | Upd::Audio(_) => "status",
            Upd::Apps(_) => "apps",
            Upd::Media(_) | Upd::Notes(_) => "media",
            _ => "update",
        }
    }
}
/// Messages to the plugin thread.
enum PMsg {
    Enable(Vec<String>, bool),
    Act(String, String),
    Find(String),
    Facts(crate::plugins::Facts),
}
#[derive(Clone)]
pub struct Tx(mpsc::Sender<Upd>, u32);
impl Tx {
    pub fn send(&self, u: Upd) {
        let _ = self.0.send(u);
        self.wake()
    }
    fn wake(&self) {
        unsafe {
            let _ = PostThreadMessageW(self.1, WM_APP, WPARAM(0), LPARAM(0));
        }
    }
}

/// Set SS_TRACE=1 to log frame times to stderr.
fn trace_on() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("SS_TRACE").is_some())
}
static DESKTOP: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
struct Ev {
    h: isize,
    msg: u32,
    w: usize,
    l: isize,
}
thread_local! { static EVS: RefCell<Vec<Ev>> = const { RefCell::new(vec![]) }; }
unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let push = || EVS.with(|e| e.borrow_mut().push(Ev { h: h.0 as isize, msg, w: w.0, l: l.0 }));
    unsafe {
        match msg {
            WM_MOUSEACTIVATE if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                push();
                return LRESULT(0);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(h);
                push();
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                push();
                let _ = ReleaseCapture();
                return LRESULT(0);
            }
            WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEWHEEL | WM_CHAR | WM_CLOSE | WM_MOUSELEAVE | WM_CAPTURECHANGED => {
                push();
                return LRESULT(0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_ACTIVATE | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_SIZE => push(),
            m if m == WM_APP + 40 || m == WM_APP + 41 => push(),
            WM_WINDOWPOSCHANGED if h.0 as isize == DESKTOP.load(Relaxed) => live::sink(),
            WM_SYSCHAR => return LRESULT(0), // no beep for Alt combinations
            WM_ERASEBKGND => return LRESULT(1),
            WM_WINDOWPOSCHANGING if h.0 as isize == DESKTOP.load(Relaxed) => {
                // the desktop layer never rises above anything
                let p = &mut *(l.0 as *mut WINDOWPOS);
                p.hwndInsertAfter = HWND_BOTTOM;
                p.flags &= !SWP_NOZORDER;
            }
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                BeginPaint(h, &mut p);
                let _ = EndPaint(h, &p);
                push();
                return LRESULT(0);
            }
            WM_COPYDATA => if let Some((p, k)) = choose::take(l) { watch::hand(Upd::Handed(p, k)); return LRESULT(1) },
            WM_ENDSESSION if w.0 != 0 => desk::restore(),
            _ => {}
        }
        DefWindowProcW(h, msg, w, l)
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
    Skin(skin::Skin),
    Toast(notify::Toast),
    Hud(hud::Hud),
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
    Switch(switcher::Switcher),
    Alert(window::Alert),
    Stranger(stranger::Asks),
    Choose(views::choose::Choose),
    Crossing(crossing::Crossing),
    Mission(fx::Mission),
    Genie(fx::Genie),
    Finder(finder::Finder),
    Settings(crate::sealed::Panel),
    About(window::About),
    News(news::News),
    Diag(diag::Diag),
    Maker(Box<settings::maker::Maker>),
    Island(island::Island),
    Clips(views::clips::Clips),
    Airs(views::airs::Airs),
    Ears(views::ears::Ears),
    Peek(views::peek::Peek),
    Join(Box<views::join::Joiner>),
    What(views::what::What),
    Point(views::what::Point),
    Ribbon(views::ribbon::Ribbon),
    Packing(Box<views::packing::Packing>),
    Ask(Box<views::finder::ask::Ask>),
    Folder(folder::Folder),
    Stage(stage::Stage),
    Zones(views::zones::Zones),
    Shot(Box<shot::Shot>),
    Thumb(shot::Thumb),
    Rec(shot::Rec),
    Markup(Box<markup::Markup>),
    Movie(Box<movie::Movie>),
    Press(Box<press::Press>),
    Paint(Box<paint::Paint>),
    Clock(Box<clock::Clock>),
    Post(Box<post::Post>),
    Suite(Box<suite::Suite>),
    Float(clock::Float),
}
/// All of what a surface shows, in points.
fn around(ui: &Ui) -> R {
    let s = ui.c.s;
    r(ui.c.left_top().0, ui.c.left_top().1, ui.c.px.width() as f32 / s, ui.c.px.height() as f32 / s)
}
/// How long the screen shows one picture, as Windows' compositor counts.
fn beat() -> f32 {
    use windows::Win32::Graphics::Dwm::*;
    let mut t = DWM_TIMING_INFO { cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    let r = unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut t) }.ok().map(|_| t.rateRefresh);
    r.filter(|r| r.uiNumerator > 0 && r.uiDenominator > 0).map_or(1. / 60., |r| (r.uiDenominator as f32 / r.uiNumerator as f32).clamp(1. / 500., 1. / 24.))
}
impl V {
    /// Transient surfaces that close on an outside click.
    fn popup(&self) -> bool {
        matches!(self, V::Menu(_) | V::What(_) | V::Point(_) | V::Ribbon(_) | V::Control(_) | V::Notify(_) | V::Spot(_) | V::Launch(_) | V::Start(_) | V::Switch(_) | V::Alert(_) | V::Stranger(_) | V::Crossing(_) | V::Choose(_) | V::Clips(_) | V::Airs(_) | V::Ears(_) | V::Folder(_) | V::Shot(_))
    }
    fn window(&self) -> bool {
        matches!(self, V::Finder(_) | V::Settings(_) | V::About(_) | V::News(_) | V::Diag(_) | V::Sysmon(_) | V::Docs(_) | V::Terminal(_) | V::Maps(_) | V::Sse(_) | V::Space(_) | V::Sender(_) | V::Store(_) | V::Maker(_) | V::Markup(_) | V::Movie(_) | V::Press(_) | V::Paint(_) | V::Clock(_) | V::Post(_) | V::Suite(_) | V::Join(_) | V::Packing(_) | V::Ask(_))
    }
    /// Can be resized and zoomed
    fn sizes(&self) -> bool {
        matches!(self, V::Finder(_) | V::Sysmon(_) | V::Settings(_) | V::Docs(_) | V::Terminal(_) | V::Maps(_) | V::Sse(_) | V::Space(_) | V::Sender(_) | V::Store(_) | V::Maker(_) | V::Markup(_) | V::Movie(_) | V::Press(_) | V::Paint(_) | V::Clock(_) | V::Post(_) | V::Suite(_))
    }
    /// Takes the keyboard when it opens
    fn asks(&self) -> bool {
        matches!(self, V::What(_) | V::Point(_) | V::Ribbon(_) | V::Spot(_) | V::Launch(_) | V::Start(_) | V::Alert(_) | V::Stranger(_) | V::Crossing(_) | V::Choose(_) | V::Clips(_) | V::Airs(_) | V::Ears(_) | V::Folder(_) | V::Shot(_))
    }
    fn bounds(&self, cx: &Cx) -> Option<R> {
        Some(match self {
            V::Bar(_) => r(0., 0., cx.screen.0, cx.th.bar_h),
            V::Dock(_) => dock::Dock::bounds(cx),
            V::ModBar(_) => modview::ModBar::bounds(cx),
            V::Island(_) => island::Island::bounds(cx),
            V::Menu(m) => m.bounds(),
            V::Control(c) => c.bounds(cx),
            V::Notify(n) => n.bounds(cx),
            V::Spot(s) => s.bounds(cx),
            V::Launch(l) => l.bounds(cx),
            V::Switch(s) => s.bounds(cx),
            V::Alert(a) => a.bounds(cx),
            V::Stranger(a) => a.bounds(cx),
            V::Choose(a) => a.bounds(cx),
            V::Crossing(a) => a.bounds(cx),
            V::What(v) => v.bounds(cx),
            V::Ribbon(_) => views::ribbon::Ribbon::bounds(cx),
            V::Point(_) | V::Mission(_) | V::Setup(_) | V::Boot(_) | V::Desktop(_) | V::Shot(_) | V::Zones(_) => r(0., 0., cx.screen.0, cx.screen.1),
            V::Panel(_) => panel::Panel::bounds(cx),
            V::Start(s) => s.bounds(cx),
            V::Toast(t) => t.bounds(cx),
            V::Hud(h) => h.bounds(cx),
            V::Skin(s) => s.q.inset(-skin::PAD),
            V::Clips(c) => c.bounds(cx),
            V::Airs(a) => a.bounds(cx),
            V::Ears(a) => a.bounds(cx),
            V::Peek(a) => a.bounds(cx),
            V::Folder(f) => f.bounds(cx),
            V::Stage(_) => stage::Stage::bounds(cx),
            V::Thumb(t) => t.bounds(cx),
            V::Rec(_) => shot::Rec::bounds(cx),
            V::Float(_) => clock::Float::bounds(cx),
            _ => return None,
        })
    }
}
/// Notes anything that holds the shell up long enough to feel, in `slow.log`, to track down hitches.
#[derive(Default)]
struct Stalls {
    at: Option<Instant>,
    parts: Vec<(&'static str, f32)>,
    lines: u32,
}
impl Stalls {
    fn begin(&mut self) {
        self.at = Some(Instant::now());
        self.parts.clear()
    }
    fn mark(&mut self, k: &'static str) {
        let now = Instant::now();
        let ms = self.at.map_or(0., |t| (now - t).as_secs_f32() * 1000.);
        self.at = Some(now);
        if ms > 8. {
            self.parts.push((k, ms))
        }
    }
    fn end(&mut self) {
        let total: f32 = self.parts.iter().map(|p| p.1).sum();
        if total < 50. || self.lines > 400 {
            return;
        }
        self.lines += 1;
        let first = self.lines == 1;
        let t = format!("{}  {total:.0} ms  {}\n", chrono::Local::now().format("%H:%M:%S%.3f"), self.parts.iter().map(|p| format!("{} {:.0}", p.0, p.1)).collect::<Vec<_>>().join(", "));
        std::thread::spawn(move || {
            use std::io::Write;
            let f = dir().join("slow.log");
            let _ = std::fs::OpenOptions::new().create(true).write(true).append(!first).truncate(first).open(f).and_then(|mut f| f.write_all(t.as_bytes()));
        });
    }
}
/// One of the screens: where it begins among all of them, how large it is, and how large things are on it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Mon { x: i32, y: i32, w: i32, h: i32, s: f32 }
struct Pane {
    /// The screen it is on. Everything it draws counts from that screen's corner
    mon: Mon,
    s: Surface,
    v: V,
    /// 0..1 opacity target handling
    dying: bool,
    fade: f32,
    last: Instant,
    /// It was on the move in its last picture
    moving: bool,
    saved: Option<(i32, i32, i32, i32)>,
}
struct DecoPane {
    s: Surface,
    d: Deco,
    /// The app's own color beside its buttons, above and in the middle
    tint: Option<[Col; 2]>,
}
enum Grip {
    Move(isize, (i32, i32)),
    Size(isize, u8, RECT, (i32, i32)),
}
/// Well off any screen
const AWAY: i32 = -30_000;
struct Shell {
    cx: Cx,
    cfg: Config,
    panes: Vec<Pane>,
    decos: HashMap<isize, DecoPane>,
    tx: Tx,
    work: mpsc::Sender<Cmd>,
    wall: Option<Arc<Pixmap>>,
    wall_key: String,
    cap: Option<Arc<Backdrop>>,
    catcher: HWND,
    grip: Option<Grip>,
    ghosts: Vec<isize>,
    minis: HashMap<isize, (Arc<Pixmap>, R)>,
    nudged: HashMap<isize, (i32, i32, i32, i32)>,
    index: spotlight::Index,
    indexed: Instant,
    full: bool,
    /// The bar was called down over an app in full screen
    reach: bool,
    /// When the photograph under an open panel was taken
    cap_at: Instant,
    peek: bool,
    under: Option<Arc<Backdrop>>,
    /// It was said that no known Wi-Fi is near
    lone: bool,
    save_at: Option<Instant>,
    clock: String,
    tick: Instant,
    /// What rings: since when, and when it was last heard
    /// Which side of the headphones is in an ear
    ear: crate::ears::Ear,
    rings: Vec<(crate::clocks::Ring, Instant, Option<Instant>)>,
    /// A size or refresh rate that still has to be kept: the display, both as they were, since when
    trial: Option<(String, (u32, u32), u32, Instant)>,
    toned: Option<Instant>,
    hub: drive::Hub,
    /// How many displays there were
    many: i32,
    asked_tv: Option<Instant>,
    quit: bool,
    px: (i32, i32),
    plug: mpsc::Sender<PMsg>,
    local: Vec<Note>,
    mod_news: u64,
    mod_drawn: [u64; 2],
    covers: Vec<Surface>,
    setup: bool,
    /// The next update check was not asked for, so only speak up if there is news
    active_at: Instant,
    /// How long the screen shows one picture, in seconds
    beat: f32,
    /// Which panels have been drawn once out of sight
    warmed: usize,
    rested: bool,
    /// The version last offered, and when
    asked: Option<(String, Instant)>,
    /// Notices waiting for their turn
    queue: std::collections::VecDeque<notify::Toast>,
    checked: Option<Instant>,
    sf_tried: bool,
    born: Instant,
    help: crate::helper::Helpers,
    way: routine::Routine,
    keep: keep::Keep,
    /// The main screen, and the one that things are being done on
    home: Mon,
    mon: Mon,
    desks: crate::spaces::Spaces,
    /// The scene that is on as a screen saver
    saving: Option<live::What>,
    /// Being uninstalled, and whether the settings go too
    leaving: Option<bool>,
    places: arrange::Places,
    reel: Option<reel::Reel>,
    /// A picture or recording that waits for its time
    later: Option<(u32, shot::Pick)>,
    shot_n: u32,
}
fn hw(n: isize) -> HWND {
    HWND(n as *mut _)
}
/// The colors just left of the buttons of a window that paints its own bar. None if something else lies there.
/// Looks at the color there a few times, beside the shell: reading the screen back takes as long as a whole picture.
fn later(tx: &Tx, id: isize, q: (i32, i32, i32, i32)) {
    let tx = tx.clone();
    std::thread::spawn(move || for ms in [30, 90, 200, 400, 1200] { std::thread::sleep(Duration::from_millis(ms)); if let Some(c) = beside(hw(id), q) { tx.send(Upd::Tint(id, c)) } });
}
fn beside(h: HWND, q: (i32, i32, i32, i32)) -> Option<[Col; 2]> {
    unsafe {
        let s = GetDC(None);
        let at = |y: i32| {
            let p = POINT { x: q.0 - 3, y };
            if GetAncestor(WindowFromPoint(p), GA_ROOT) != h { return None }
            let c = GetPixel(s, p.x, p.y).0;
            (c != 0xffff_ffff).then(|| Col(c as u8, (c >> 8) as u8, (c >> 16) as u8, 255))
        };
        let c = at(q.1 + 4).zip(at((q.1 + q.3) / 2));
        ReleaseDC(None, s);
        c.map(|(a, b)| [a, b])
    }
}
fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
use crate::wallpaper::in_use as wall_id;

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
    fn pictured(&mut self, t: String, r: std::result::Result<String, String>) {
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
    /// The window of an .sse app. One that is open already comes to the front.
    fn sse(&mut self, id: &str, name: &str, size: (f32, f32), class: PCWSTR) {
        if let Some(n) = self.panes.iter().position(|p| matches!(&p.v, V::Sse(v) if v.id == id) && !p.dying) {
            let id = self.panes[n].s.hwnd.0 as isize;
            return self.activate(id);
        }
        let (w, h) = sse::Sse::size(&self.cx.th, size);
        self.window(V::Sse(Box::new(sse::Sse::new(id))), class, name, w, h);
        if let Some(p) = self.panes.last() {
            crate::sse::OPEN.lock().unwrap().insert(p.s.hwnd.0 as isize, (id.into(), name.into()));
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
            let id = self.panes[n].s.hwnd.0 as isize;
            return self.activate(id);
        }
        let e = self.isender();
        let (w, h) = crate::sealed::Window::SIZE;
        self.window(V::Sender(Box::new(crate::sealed::Window::new(e, to))), w!("SimpleShell.isender"), "iSender", w, h)
    }
    fn store(&mut self, to: &str) {
        if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Store(_)) && !p.dying) {
            if let V::Store(s) = &mut self.panes[n].v {
                s.go(to)
            }
            self.panes[n].s.dirty = true;
            let id = self.panes[n].s.hwnd.0 as isize;
            return self.activate(id);
        }
        let e = self.isender();
        let (w, h) = store::Store::SIZE;
        self.window(V::Store(Box::new(store::Store::new(e, to))), w!("SimpleShell.themestore"), "Theme Store", w, h)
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
        let quiet = crate::ways::hushed(&self.cx.cfg, "iSender") || self.setup;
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
                crate::helper::Hint::Saver => {
                    if !watched() { let n = self.cx.cfg.saver.clone(); self.saver(&n) }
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
    fn find(&self, h: isize) -> Option<usize> {
        self.panes.iter().position(|p| p.s.hwnd.0 as isize == h)
    }
    fn dirty(&mut self, f: impl Fn(&V) -> bool) {
        for p in &mut self.panes {
            if f(&p.v) {
                p.s.dirty = true
            }
        }
    }
    /// Notes which menu or panel is open so its button stays lit.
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
        self.panes.retain(|p| !matches!(p.v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_) | V::Desktop(_)));
        DESKTOP.store(0, Relaxed);
        if self.setup {
            return;
        }
        if self.cx.th.stock {
            desk::desktop_icons(!self.cx.cfg.hide_desktop_icons);
            return;
        }
        let own = self.cx.cfg.own_desktop;
        desk::desktop_icons(!own && !self.cx.cfg.hide_desktop_icons);
        if own {
            let (w, h) = self.px;
            if let Some(id) = self.add(V::Desktop(Default::default()), w!("SimpleShell.desktop"), "Desktop", (0, 0, w, h), WS_EX_TOOLWINDOW, false) {
                DESKTOP.store(id, Relaxed);
                unsafe {
                    let _ = SetWindowPos(hw(id), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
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
        self.other_bars()
    }
    /// Covers every screen and starts the welcome screens.
    fn begin_setup(&mut self) {
        self.dismiss();
        self.setup = true;
        self.layout();
        self.decos.clear();
        watch::SETUP.store(true, Relaxed);
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        for m in monitors().into_iter().filter(|m| (m.left, m.top) != (0, 0)) {
            if let Ok(s) = Surface::new(w!("SimpleShell.panel"), "", m.left, m.top, m.right - m.left, m.bottom - m.top, 1., ex | WS_EX_NOACTIVATE, true) {
                self.covers.push(s)
            }
        }
        self.paint_covers();
        let st = setup::Setup::new(&mut self.cx, &sysinfo::geo());
        let (w, h) = self.px;
        if let Some(id) = self.add(V::Setup(st), w!("SimpleShell.panel"), "Set Up SimpleOS", (0, 0, w, h), ex, false) {
            let n = self.panes.len() - 1;
            self.frame(n);
            self.focus(id)
        }
    }
    /// "Would you like to install Wayfarer?", for people who have just updated.
    fn ask_wayfarer(&mut self) {
        self.dismiss();
        // nothing else on screen while it asks; the bars come back with the answer
        self.panes.retain(|p| !matches!(p.v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_)));
        let st = setup::Setup::browser(&mut self.cx);
        let (w, h) = self.px;
        if let Some(id) = self.add(V::Setup(st), w!("SimpleShell.panel"), "Wayfarer", (0, 0, w, h), WS_EX_TOPMOST | WS_EX_TOOLWINDOW, false) {
            let n = self.panes.len() - 1;
            self.frame(n);
            self.focus(id)
        }
    }
    /// Covers every screen with a startup, lock or update page.
    fn begin_boot(&mut self, b: boot::Boot) {
        self.dismiss();
        if self.panes.iter().any(|p| matches!(p.v, V::Boot(_)) && !p.dying) {
            return;
        }
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        for m in monitors().into_iter().filter(|m| (m.left, m.top) != (0, 0)) {
            if let Ok(s) = Surface::new(w!("SimpleShell.panel"), "", m.left, m.top, m.right - m.left, m.bottom - m.top, 1., ex | WS_EX_NOACTIVATE, true) {
                self.covers.push(s)
            }
        }
        for s in &mut self.covers {
            s.c.clear();
            let q = r(0., 0., s.size().0 as f32, s.size().1 as f32);
            s.c.rect(q, Col::BLACK);
            s.present()
        }
        let (w, h) = self.px;
        if let Some(id) = self.add(V::Boot(b), w!("SimpleShell.panel"), "SimpleOS", (0, 0, w, h), ex, false) {
            self.frame(self.panes.len() - 1);
            self.focus(id)
        }
    }
    /// Keeps the screen on while it should be: for the dark screen, or because someone asked.
    fn hold(&self) {
        use windows::Win32::System::Power::*;
        let dark = self.panes.iter().any(|p| !p.dying && matches!(&p.v, V::Boot(b) if b.phase == boot::Phase::Aod));
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | if self.cx.cfg.awake { ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else if dark { ES_DISPLAY_REQUIRED } else { EXECUTION_STATE(0) });
        }
    }
    /// Starts a screen saver: a scene on the graphics card with the time above it.
    fn saver(&mut self, name: &str) {
        if self.panes.iter().any(|p| matches!(p.v, V::Boot(_)) && !p.dying) || self.setup { return }
        if !self.cx.cfg.calm() { shift::begin() }
        self.saving = live::what(name).filter(|_| !live::failed());
        self.show_live();
        self.begin_boot(boot::Boot::saver(name, self.saving.is_some()));
        self.hold()
    }
    fn end_boot(&mut self) {
        if self.setup {
            return self.end_setup();
        }
        self.covers.clear();
        if self.saving.take().is_some() { if !self.cx.cfg.calm() { shift::begin() } self.show_live() }
        for p in &mut self.panes {
            if matches!(p.v, V::Boot(_)) {
                p.dying = true
            }
        }
        self.hold()
    }
    fn lock_image(&mut self, on: bool) {
        self.cx.cfg.lock_image = on;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            shellio::com();
            if let Err(e) = update::lock_image(on.then(desk::wallpaper_path)) {
                tx.send(Upd::Tell("The lock screen wasn't changed".into(), e))
            }
        });
    }
    fn paint_covers(&mut self) {
        let c = if self.cx.th.dark { Col::BLACK } else { Col::WHITE };
        for s in &mut self.covers {
            let (w, h) = s.size();
            s.c.rect(r(0., 0., w as f32, h as f32), c);
            s.present()
        }
    }
    fn end_setup(&mut self) {
        self.setup = false;
        self.cx.cfg.setup_done = true;
        if self.cx.cfg.sf == 0 && crate::fonts::sf_suits(self.cx.cfg.look) { self.cx.cfg.sf = 1 }
        watch::SETUP.store(false, Relaxed);
        self.noises();
        self.covers.clear();
        self.layout();
        self.reserve();
        // the cover fades away over the finished desktop
        for p in &mut self.panes {
            if matches!(p.v, V::Setup(_) | V::Boot(_)) {
                p.dying = true;
                p.s.top()
            }
        }
    }
    fn add(&mut self, v: V, class: PCWSTR, title: &str, q: (i32, i32, i32, i32), ex: WINDOW_EX_STYLE, opaque: bool) -> Option<isize> {
        let mut s = Surface::new(class, title, q.0, q.1, q.2, q.3, self.cx.scale, ex, opaque).ok()?;
        let glass = self.cx.th.liquid && !self.cx.cfg.lite && !self.cx.cfg.calm();
        // going from one menu of the bar to the next is quicker than opening the first
        let fade = if glass && matches!(v, V::Control(_) | V::Airs(_) | V::Ears(_) | V::Peek(_)) { 0. } else if let (true, V::Menu(m)) = (glass, &v) { if m.owner.starts_with("m:") { 0.45 } else { 0.12 } } else if matches!(v, V::Menu(_) | V::Bar(_) | V::Dock(_) | V::ModBar(_) | V::Island(_) | V::Genie(_) | V::Mission(_) | V::Switch(_) | V::Panel(_) | V::Desktop(_) | V::Skin(_) | V::Toast(_) | V::Hud(_) | V::Start(_) | V::Boot(_) | V::Stage(_) | V::Shot(_) | V::Rec(_) | V::Float(_) | V::Airs(_) | V::Peek(_)) || self.cx.th.liquid && matches!(v, V::Spot(_)) || self.cx.cfg.calm() { 1. } else { 0. };
        if matches!(v, V::Genie(_)) {
            s.c = Canvas::new(q.2.max(1) as u32, q.3.max(1) as u32, self.cx.scale)
        }
        s.alpha = fade;
        let id = s.hwnd.0 as isize;
        self.panes.push(Pane { mon: self.mon, s, v, dying: false, fade, last: Instant::now(), moving: false, saved: None });
        Some(id)
    }
    /// Does something as if that screen were the only one.
    fn on<T>(&mut self, m: Mon, f: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.enter(m);
        let r = f(self);
        self.enter(was);
        r
    }
    fn enter(&mut self, m: Mon) -> Mon {
        self.px = (m.w, m.h);
        self.cx.scale = m.s;
        self.cx.screen = (m.w as f32 / m.s, m.h as f32 / m.s);
        std::mem::replace(&mut self.mon, m)
    }
    /// The bar on every other screen, and room for it there.
    fn other_bars(&mut self) {
        let home = self.home;
        self.panes.retain(|p| p.mon == home);
        let want = self.cx.cfg.bar_all && self.cx.th.bar_h > 0. && !self.setup && !self.cx.th.stock;
        let l: Vec<Mon> = if want { screens().into_iter().filter(|m| (m.x, m.y) != (0, 0)).collect() } else { vec![] };
        desk::keep_more(if self.cx.cfg.bar_hide > 0 { vec![] } else { l.iter().map(|m| (m.x, m.y, m.x + m.w, m.y + (self.cx.th.bar_h * m.s) as i32)).collect() });
        for m in l { self.on(m, |x| { x.panel(V::Bar(menubar::MenuBar::other())); }) }
    }
    fn panel(&mut self, v: V) -> Option<isize> {
        let s = self.cx.scale;
        let b = v.bounds(&self.cx)?;
        let focus = v.asks();
        let opaque = matches!(v, V::Mission(_) | V::Shot(_));
        let ex = if matches!(v, V::Stage(_)) { WINDOW_EX_STYLE(0) } else { WS_EX_TOPMOST } | WS_EX_TOOLWINDOW | if focus { WINDOW_EX_STYLE(0) } else { WS_EX_NOACTIVATE } | if matches!(v, V::Skin(_) | V::Hud(_) | V::Zones(_)) { WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) };
        let q = ((b.x * s) as i32 + self.mon.x, (b.y * s) as i32 + self.mon.y, (b.w * s).ceil() as i32, (b.h * s).ceil() as i32);
        let id = self.add(v, w!("SimpleShell.panel"), "SimpleOS", q, ex, opaque)?;
        if focus {
            self.frame(self.panes.len() - 1);
            self.focus(id);
        }
        Some(id)
    }
    fn focus(&self, id: isize) {
        unsafe {
            // An empty input event makes us the last process to receive input, which is
            // what Windows requires before it lets a hotkey-triggered window take focus
            SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], std::mem::size_of::<INPUT>() as i32);
            if SetForegroundWindow(hw(id)).as_bool() && GetForegroundWindow() == hw(id) {
                return;
            }
            // Borrow the current foreground thread's input state when Windows refuses
            let fg = GetWindowThreadProcessId(GetForegroundWindow(), None);
            let me = GetCurrentThreadId();
            if fg != 0 && fg != me && AttachThreadInput(me, fg, true).as_bool() {
                let _ = SetForegroundWindow(hw(id));
                let _ = AttachThreadInput(me, fg, false);
            }
        }
    }
    // ---------------------------------------------------------------- popups

    fn popup_open(&self) -> bool {
        self.panes.iter().any(|p| p.v.popup() && !p.dying)
    }
    /// Photographs what a panel is about to cover. Reading the screen back is slow, so only as much as needed.
    fn capture_screen(&mut self, area: Option<R>) {
        if self.popup_open() && self.cap.is_some() {
            return; // sliding between menus keeps the first picture
        }
        let (w, h) = self.px;
        let t0 = Instant::now();
        self.cap_at = t0;
        let s = self.cx.scale;
        let q = area.map_or(r(0., 0., w as f32, h as f32), |a| r(a.x * s, a.y * s, a.w * s, a.h * s).isect(r(0., 0., w as f32, h as f32)));
        let (x, y) = (q.x as i32, q.y as i32);
        // every pixel for a panel's worth, since clear glass shows it; half that for a whole large screen
        let k = if q.w * q.h > 3_000_000. { 2 } else { 1 };
        self.cap = surface::grab(x + self.mon.x, y + self.mon.y, (q.w as i32).max(k), (q.h as i32).max(k), k).map(|p| Backdrop::scaled(&Arc::new(p), x as f32, y as f32, self.cx.th.blur * s, k as f32));
        if trace_on() {
            eprintln!("  capture {:?}", t0.elapsed())
        }
    }
    /// The invisible sheet that notices clicks outside a menu. It is moved in and out of place
    /// instead of shown and hidden, because hiding a window can wait on others.
    fn catch(&self, on: bool) {
        let (x, y) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) };
        let x = if on { x } else { AWAY };
        unsafe {
            let _ = SetWindowPos(self.catcher, Some(HWND_TOPMOST), x, if on { y } else { AWAY }, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    fn dismiss(&mut self) {
        let mut focus = false;
        for p in &mut self.panes {
            if p.v.popup() && !p.dying {
                p.dying = true;
                focus |= p.v.asks();
                if matches!(p.v, V::Menu(_)) {
                    p.fade = p.fade.min(0.6)
                }
            }
        }
        watch::MENU_OPEN.store(false, Relaxed);
        self.set_open(None);
        self.catch(false);
        if focus && self.cx.sys.active != 0 {
            self.focus(self.cx.sys.active)
        }
    }
    /// What the Windows key opens: Spotlight in the glass looks, and the apps in the others.
    fn winkey(&self) -> Popup {
        if self.cx.th.liquid && self.cx.th.fam == Fam::Mac { Popup::Spotlight } else { Popup::Launchpad }
    }
    fn popup(&mut self, p: Popup) {
        // only the Mac and KDE have a separate search panel; the others search from the launcher
        let p = match p {
            Popup::Spotlight if matches!(self.cx.th.fam, Fam::Win10 | Fam::Win7 | Fam::Gnome) => Popup::Launchpad,
            Popup::About if self.cx.th.fam != Fam::Mac => return self.exec(Cmd::Settings("About".into()), 0),
            p => p,
        };
        let same = |v: &V| {
            matches!((v, &p), (V::Control(_), Popup::Control) | (V::Notify(_), Popup::Notifications) | (V::Launch(_) | V::Start(_), Popup::Launchpad) | (V::Mission(_), Popup::MissionControl) | (V::Clips(_), Popup::Clips) | (V::Airs(_), Popup::Networks(_)) | (V::Ears(_), Popup::Ears(_))) || matches!((v, &p), (V::Folder(f), Popup::Folder(k, _)) if f.key == *k)
        } || matches!((v, &p), (V::Spot(s), Popup::Spotlight | Popup::Launchpad) if s.is_apps() == matches!(p, Popup::Launchpad));
        // from one of its panels, Control Center goes back to all of it first
        if matches!(p, Popup::Control) { for x in self.panes.iter_mut().filter(|x| !x.dying) { if let V::Control(c) = &mut x.v { if c.back() { return x.s.dirty = true } } } }
        if self.panes.iter().any(|x| !x.dying && same(&x.v)) {
            for x in &mut self.panes {
                if let V::Mission(m) = &mut x.v {
                    m.closing = true;
                    x.s.dirty = true
                }
            }
            return self.dismiss();
        }
        let (sw, sh) = self.cx.screen;
        let area = match &p {
            // neighbouring menus share one picture
            Popup::Menu(o, ..) if o.starts_with("m:") => Some(r(0., 0., sw, sh * 0.75)),
            Popup::Menu(_, _, at) => Some(r(at.0 / self.cx.scale - 720., at.1 / self.cx.scale - 640., 1440., 1280.)),
            Popup::Control if self.cx.th.fam == Fam::Mac => Some(r(sw - 520., 0., 520., 760.)),
            Popup::Networks(at) | Popup::Ears(at) => Some(r(at - 420., 0., 900., 800.).isect(r(0., 0., sw, sh))),
            Popup::Spotlight if self.cx.th.liquid && self.cx.th.fam == Fam::Mac => Some(r(sw / 2. - 360., 0., 720., sh)),
            Popup::Clips => Some(r(sw / 2. - 330., 0., 660., sh)),
            Popup::Notifications if self.cx.th.fam != Fam::Gnome => Some(r(sw - 520., 0., 520., sh)),
            _ => None,
        };
        if matches!(p, Popup::Control | Popup::Notifications | Popup::Networks(_) | Popup::Ears(_)) {
            // before the picture is taken that the glass bends
            for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Toast(_))) { p.s.hide(); p.s.dirty = true }
        }
        self.capture_screen(area);
        // a power menu opened from Start keeps Start in place
        let nested = matches!(&p, Popup::Menu(o, ..) if o == "start");
        if !nested {
            self.dismiss();
        }
        match &p {
            Popup::Menu(o, ..) if o.contains(':') => self.set_open(Some(o.clone())),
            Popup::Control => self.set_open(Some("p:cc".into())),
            Popup::Networks(_) => self.set_open(Some("s:wifi".into())),
            Popup::Ears(_) => self.set_open(Some("s:ears".into())),
            Popup::Notifications => self.set_open(Some("p:nc".into())),
            Popup::Launchpad => self.set_open(Some("p:lp".into())),
            _ => {}
        }
        let v = match p {
            Popup::Clips => V::Clips(Default::default()),
            Popup::Networks(at) => V::Airs(views::airs::Airs::new(at)),
            Popup::Ears(at) => V::Ears(views::ears::Ears::new(at)),
            Popup::Folder(k, at) => {
                let at = if at == (0., 0.) {
                    let (c, s) = (cursor(), self.cx.scale);
                    (c.0 as f32 / s, c.1 as f32 / s)
                } else { at };
                V::Folder(folder::Folder::new(&k, at, &self.cx))
            }
            Popup::Menu(o, items, at) => {
                watch::MENU_OPEN.store(true, Relaxed);
                V::Menu(menu::Menu::new(&o, items, at, &self.cx))
            }
            Popup::Control => V::Control(Default::default()),
            Popup::Notifications => V::Notify(Default::default()),
            Popup::Spotlight => {
                if self.indexed.elapsed() > Duration::from_secs(180) {
                    self.indexed = Instant::now();
                    spotlight::build_index(self.index.clone())
                }
                V::Spot(spotlight::Spotlight::new(self.index.clone()))
            }
            Popup::Launchpad if self.cx.th.fam.panel() => V::Start(Default::default()),
            Popup::Launchpad if self.cx.th.liquid && self.cx.th.fam == Fam::Mac => V::Spot(spotlight::Spotlight::apps(self.index.clone())),
            Popup::Launchpad => V::Launch(Default::default()),
            Popup::MissionControl => {
                // needs its window handle before thumbnails can be registered
                let v = V::Mission(fx::Mission::new(HWND::default(), &Cx { sys: Sys::default(), ..self.empty_cx() }));
                if let Some(id) = self.panel(v) {
                    let m = fx::Mission::new(hw(id), &self.cx);
                    let n = self.find(id).unwrap();
                    self.panes[n].v = V::Mission(m);
                }
                return self.raise();
            }
            Popup::About => {
                let (w, h) = window::About::size(&self.cx.th);
                self.window(V::About(window::About), w!("SimpleShell.about"), "About This PC", w, h);
                return;
            }
            Popup::News => {
                self.cx.cfg.news = false;
                if !self.panes.iter().any(|p| matches!(p.v, V::News(_)) && !p.dying) {
                    let (w, h) = news::News::size(&self.cx.th, &self.cx.cfg.came_from);
                    self.window(V::News(news::News), w!("SimpleShell.news"), "What's New", w, h)
                }
                return;
            }
            Popup::Alert(title, body, ok, cmd) => V::Alert(window::Alert::new(title, body, ok, *cmd, None)),
            Popup::Stranger(s) => V::Stranger(stranger::Asks::new(*s)),
            Popup::Choose(p) => V::Choose(views::choose::Choose::new(*p)),
            Popup::MacApp(s) => V::Crossing(crossing::Crossing::new(*s)),
            Popup::Choice(title, body, ok, cmd, t, c) => V::Alert(window::Alert::new(title, body, ok, *cmd, Some((t, *c)))),
        };
        self.catch(true);
        self.raise();
        let full = matches!(v, V::Launch(_)) && !self.cx.th.liquid;
        self.panel(v);
        if full {
            self.raise()
        }
    }
    /// A throwaway context for constructing views that need one before their window exists.
    fn empty_cx(&self) -> Cx {
        Cx { cfg: self.cx.cfg.clone(), th: self.cx.th.clone(), sys: Sys::default(), cmds: vec![], icons: IconStore::new(|| {}), wall: self.cx.wall.clone(), walls: Default::default(), screen: self.cx.screen, scale: self.cx.scale, picture: None, runner: None, mods: Default::default() }
    }
    /// Bar and Dock stay above the click catcher.
    fn raise(&self) {
        for p in &self.panes {
            if matches!(p.v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_)) {
                p.s.top()
            }
        }
    }

    // ---------------------------------------------------------------- own windows

    fn window(&mut self, v: V, kind: PCWSTR, title: &str, w: f32, h: f32) {
        if self.mon != self.home { return self.on(self.home, |x| x.window(v, kind, title, w, h)) }
        // a window whose kind Windows hasn't heard of would simply not open
        class(kind);
        let s = self.cx.scale;
        let a = self.clear_area();
        let n = self.panes.iter().filter(|p| p.v.window()).count() as i32;
        // on a small screen it opens as large as there is room, and never beyond the edge
        let (rw, rh) = ((a.right - a.left) as f32 / s - 16., (a.bottom - a.top) as f32 / s - 12.);
        let (w, h) = if v.sizes() { (w.min(rw.max(560.)), h.min(rh.max(320.))) } else { (w, h) };
        let (dw, dh) = (((w + 2. * M) * s) as i32, ((h + 2. * M) * s) as i32);
        let x = a.left + (a.right - a.left - dw) / 2 + (n % 6) * (26. * s) as i32;
        let y = (a.top - (M * s) as i32 + 8).max(a.top + (a.bottom - a.top - dh) / 2 + (n % 6) * (26. * s) as i32);
        let edge = (M * s) as i32;
        let x = x.min(a.right - dw + edge).max(a.left - edge);
        let y = y.min(a.bottom - dh + edge).max(a.top - edge);
        if let Some(id) = self.add(v, kind, title, (x, y, dw, dh), WS_EX_APPWINDOW, false) {
            self.frame(self.panes.len() - 1);
            self.focus(id)
        }
    }
    /// A video takes on the shape of its picture, fills the screen, or gets small and stays in front.
    fn movie(&mut self, id: isize, want: Option<movie::Way>, shape: Option<(u32, u32)>) {
        use movie::Way;
        let Some(n) = self.find(id) else { return };
        let s = self.cx.scale;
        let m = (2. * M * s) as i32;
        let a = self.clear_area();
        let p = &mut self.panes[n];
        let V::Movie(v) = &mut p.v else { return };
        let cur = (p.s.x, p.s.y, p.s.size().0, p.s.size().1);
        if let Some((w, h)) = shape.filter(|_| v.way == Way::Window) {
            let (aw, ah) = ((a.right - a.left) as f32 * 0.72, (a.bottom - a.top) as f32 * 0.78 - 36. * s);
            let k = (aw / w as f32).min(ah / h as f32).min((1.5 * s).max(420. * s / w as f32));
            let (w, h) = ((w as f32 * k).max(380. * s) as i32 + m, (h as f32 * k + 36. * s).max(200. * s) as i32 + m);
            p.s.place(a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - h) / 2, w, h);
        }
        if let Some(to) = want {
            if v.way == Way::Window {
                v.was = Some(cur)
            }
            v.way = to;
            unsafe {
                let h = p.s.hwnd;
                let _ = SetWindowPos(h, Some(if to == Way::Window { HWND_NOTOPMOST } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                match to {
                    Way::Full => {
                        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
                        let q = i.rcMonitor;
                        p.s.place(q.left, q.top, q.right - q.left, q.bottom - q.top)
                    }
                    Way::Small => {
                        let (w, h) = ((400. * s) as i32 + m, (225. * s) as i32 + m);
                        p.s.place(a.right - w + m / 2 - (18. * s) as i32, a.bottom - h + m / 2 - (18. * s) as i32, w, h)
                    }
                    Way::Window => {
                        if let Some(o) = v.was.take() { p.s.place(o.0, o.1, o.2, o.3) }
                    }
                }
            }
        }
        self.panes[n].s.dirty = true
    }
    fn close(&mut self, id: isize) {
        if let Some(n) = self.find(id) {
            if self.panes[n].v.window() {
                if let V::Suite(v) = &mut self.panes[n].v { v.tool.bye() }
                self.panes[n].dying = true;
            }
        } else {
            unsafe {
                let _ = PostMessageW(Some(hw(id)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
            }
        }
    }
    fn minimize(&mut self, id: isize, fx: bool) {
        if id == 0 || unsafe { IsIconic(hw(id)).as_bool() } {
            return;
        }
        let own = self.find(id);
        if own.map_or(false, |n| !self.panes[n].v.window()) {
            return;
        }
        if fx && !self.cx.cfg.calm() {
            let shot = match own {
                Some(n) => {
                    let s = &mut self.panes[n].s;
                    let (w, h) = s.size();
                    Some((s.picture(), r(s.x as f32, s.y as f32, w as f32, h as f32)))
                }
                None => {
                    // The front window can be read straight off the screen, title bar included
                    let f = apps::frame(hw(id));
                    let on = f.left >= 0 && f.top >= 0 && f.right <= self.px.0 && f.bottom <= self.px.1;
                    if id == self.cx.sys.active && on {
                        surface::grab(f.left, f.top, f.right - f.left, f.bottom - f.top, 1).map(|p| (p, f))
                    } else {
                        surface::capture(hw(id))
                    }
                    .map(|(p, q)| (p, r(q.left as f32, q.top as f32, (q.right - q.left) as f32, (q.bottom - q.top) as f32)))
                }
            };
            if let Some((p, q)) = shot {
                let img = Arc::new(p);
                if self.minis.len() > 12 {
                    self.minis.clear()
                }
                self.minis.insert(id, (img.clone(), q));
                self.genie(id, img, q, false);
            }
        }
        unsafe {
            let off = TRUE;
            let _ = DwmSetWindowAttribute(hw(id), DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as *const _, 4);
            let _ = ShowWindowAsync(hw(id), SW_MINIMIZE);
        }
        self.decos.remove(&id);
    }
    fn genie(&mut self, id: isize, img: Arc<Pixmap>, from: R, rev: bool) {
        let s = self.cx.scale;
        let key = self.cx.sys.windows.iter().find(|w| w.id == id).map(|w| w.key.clone()).unwrap_or_default();
        let (sw, sh) = self.cx.screen;
        let find = |m: &HashMap<String, (f32, f32, f32)>| m.get(&format!("min:{id}")).or(m.get(&key)).copied();
        let spot = self.panes.iter().find_map(|p| match &p.v { V::Dock(d) => find(&d.spots), V::Panel(d) => find(&d.spots), V::ModBar(d) => find(&d.spots), _ => None }).unwrap_or((sw / 2., sh - 40., 48.));
        let g = fx::Genie { img, from, to: (spot.0 * s, spot.1 * s, spot.2 * s), t: 0., rev, id, genie: self.cx.cfg.minimize_effect_genie && self.cx.th.fam == Fam::Mac };
        let a = g.area();
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        self.add(V::Genie(g), w!("SimpleShell.panel"), "", (a.x as i32, a.y as i32, a.w as i32, a.h as i32), ex, false);
        let n = self.panes.len() - 1;
        self.frame(n);
    }
    fn activate(&mut self, id: isize) {
        if id == 0 {
            return;
        }
        if let Some(n) = self.desk_of(id) { self.desk_go(n) }
        if unsafe { IsIconic(hw(id)).as_bool() } {
            match self.minis.remove(&id).filter(|_| !self.cx.cfg.calm()) {
                Some((img, q)) => return self.genie(id, img, q, true), // restored when the effect lands
                None => unsafe {
                    let _ = ShowWindowAsync(hw(id), SW_RESTORE);
                },
            }
        }
        self.focus(id)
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
            None => unsafe {
                let z = IsZoomed(hw(id)).as_bool();
                let _ = ShowWindowAsync(hw(id), if z { SW_RESTORE } else { SW_MAXIMIZE });
            },
        }
    }
    /// Left, top, width, height.
    fn tile_box(&self, id: isize, t: Tile) -> (i32, i32, i32, i32) {
        let a = if matches!(t, Tile::Center) { self.clear_area() } else { desk::work_area() };
        let g = (if self.cx.th.liquid { 6. } else { 0. } * self.cx.scale) as i32;
        let (x, y, w, h) = (a.left + g, a.top + g, a.right - a.left - 2 * g, a.bottom - a.top - 2 * g);
        let (hw_, hh) = ((w - g) / 2, (h - g) / 2);
        let (x2, y2) = (x + hw_ + g, y + hh + g);
        match t {
            Tile::Fill => (x, y, w, h),
            Tile::Left => (x, y, hw_, h),
            Tile::Right => (x2, y, hw_, h),
            Tile::Top => (x, y, w, hh),
            Tile::Bottom => (x, y2, w, hh),
            Tile::Tl => (x, y, hw_, hh),
            Tile::Tr => (x2, y, hw_, hh),
            Tile::Bl => (x, y2, hw_, hh),
            Tile::Br => (x2, y2, hw_, hh),
            Tile::Center => {
                let f = match self.find(id) {
                    Some(n) => {
                        let s = &self.panes[n].s;
                        let m = (2. * M * self.cx.scale) as i32;
                        (s.size().0 - m, s.size().1 - m)
                    }
                    None => {
                        let f = apps::frame(hw(id));
                        (f.right - f.left, f.bottom - f.top)
                    }
                };
                (x + (w - f.0) / 2, y + (h - f.1) / 2, f.0, f.1)
            }
        }
    }
    fn tile(&mut self, id: isize, t: Tile) {
        let q = self.tile_box(id, t);
        self.put(id, q)
    }

    // ---------------------------------------------------------------- commands

    fn exec(&mut self, c: Cmd, from: isize) {
        // only menus and panels open on the screen they were asked for on
        if self.mon != self.home && !matches!(c, Cmd::Show(_) | Cmd::Dismiss) { return self.on(self.home, |x| x.exec(c, from)) }
        // the buttons for songs belong to our own player while it is the one shown
        if let Cmd::PlayPause | Cmd::Next | Cmd::Prev | Cmd::Seek(_) = &c {
            let ours = suite::music::NOW.lock().unwrap().as_ref().is_some_and(|n| self.cx.sys.media.as_ref().is_some_and(|m| m.title == n.title && m.app == n.app));
            if ours {
                let w = match c { Cmd::PlayPause => "toggle".into(), Cmd::Next => "next".into(), Cmd::Prev => "back".into(), Cmd::Seek(t) => format!("seek:{t}"), _ => String::new() };
                return self.exec(suite::todo("music", &w), from)
            }
        }
        match c {
            Cmd::Show(p) => self.popup(p),
            Cmd::Dismiss => self.dismiss(),
            Cmd::Finder(p) => {
                let f = finder::Finder::new(&p);
                let t = f.title().to_string();
                self.window(V::Finder(f), w!("SimpleShell.finder"), &t, 920., 560.)
            }
            Cmd::Settings(p) => {
                perf::survey(self.tx.clone());
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Settings(_)) && !p.dying) {
                    if let V::Settings(s) = &mut self.panes[n].v {
                        s.show(&p)
                    }
                    self.panes[n].s.dirty = true;
                    let id = self.panes[n].s.hwnd.0 as isize;
                    self.activate(id)
                } else {
                    let (w, h) = settings::Settings::size(&self.cx.th);
                    self.window(V::Settings(crate::sealed::Panel::new(&p)), w!("SimpleShell.settings"), self.cx.th.app_name("settings"), w, h)
                }
            }
            Cmd::Activate(id) => self.activate(id),
            Cmd::Minimize(id) => self.minimize(if id == 0 { from } else { id }, true),
            Cmd::CloseWin(id) => self.close(if id == 0 { from } else { id }),
            Cmd::Zoom(id) => self.zoom(id),
            Cmd::Tile(id, t) => self.tile(id, t),
            Cmd::HideOthers(k) => {
                let v: Vec<isize> = self.cx.sys.windows.iter().filter(|w| w.key != k && !w.min).map(|w| w.id).collect();
                v.into_iter().for_each(|i| self.minimize(i, false))
            }
            Cmd::HideApp(k) => {
                let v: Vec<isize> = self.cx.sys.windows.iter().filter(|w| w.key == k && !w.min).map(|w| w.id).collect();
                v.into_iter().for_each(|i| self.minimize(i, false))
            }
            Cmd::QuitFront => {
                let l: Vec<&Win> = self.cx.sys.windows.iter().filter(|w| !w.min).collect();
                match l.iter().find(|w| w.id == self.cx.sys.active).or(l.first()).map(|w| w.key.clone()) {
                    Some(k) => self.exec(Cmd::QuitApp(k), 0),
                    None if self.panes.iter().any(|p| matches!(p.v, V::Alert(_) | V::Stranger(_) | V::Crossing(_) | V::Choose(_)) && !p.dying) => {}
                    None => self.popup(menubar::leave_question()),
                }
            }
            Cmd::Diagnose => self.diagnose(crate::diag::Stage::Looking),
            Cmd::Mend => self.mend(),
            Cmd::QuitApp(k) => {
                let v: Vec<isize> = self.cx.sys.windows.iter().filter(|w| w.key == k).map(|w| w.id).collect();
                v.into_iter().for_each(|i| self.close(i))
            }
            Cmd::ShowAll => {
                let v: Vec<isize> = self.cx.sys.windows.iter().filter(|w| w.min).map(|w| w.id).collect();
                for i in v {
                    unsafe {
                        let _ = ShowWindowAsync(hw(i), SW_RESTORE);
                    }
                }
            }
            Cmd::MinimizeAll => {
                let v: Vec<isize> = self.cx.sys.windows.iter().filter(|w| !w.min).map(|w| w.id).collect();
                v.into_iter().for_each(|i| self.minimize(i, false))
            }
            Cmd::MenuCommand(h, id) => {
                self.focus(h);
                unsafe {
                    let _ = PostMessageW(Some(hw(h)), WM_COMMAND, WPARAM(id as usize), LPARAM(0));
                }
            }
            Cmd::Keys(k) => {
                if self.cx.sys.active != 0 {
                    self.focus(self.cx.sys.active)
                }
                let i = |v: u8, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(v as u16), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
                let v: Vec<INPUT> = k.iter().map(|v| i(*v, false)).chain(k.iter().rev().map(|v| i(*v, true))).collect();
                unsafe {
                    SendInput(&v, std::mem::size_of::<INPUT>() as i32);
                }
            }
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
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick("Pictures", &endings()) {
                        tx.send(Upd::Picked(p))
                    }
                });
            }
            Cmd::Picture(t) => {
                let (tx, now) = (self.tx.clone(), self.wall_now(&t));
                std::thread::spawn(move || {
                    let film = t == "store:live" || t == "film";
                    if let Some(p) = if film { pick("Videos", &crate::film::ENDINGS.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")) } else { pick("Pictures", &endings()) } {
                        let r = if t.starts_with("isender:") || t.starts_with("store:") { Ok(p.clone()) } else { crate::pictures::take(&t, std::path::Path::new(&p), &now) };
                        tx.send(Upd::Pic(t, r))
                    }
                });
            }
            Cmd::IconReset(k) => drop(self.cx.cfg.icons.remove(&k)),
            Cmd::IconPack(zip) => {
                let (tx, l, look) = (self.tx.clone(), crate::pictures::names(&self.cx), self.cx.cfg.look.name());
                std::thread::spawn(move || {
                    if let Some(p) = if zip { pick("Icon packs", "*.zip") } else { pick_folder() } {
                        tx.send(Upd::Pics(crate::pictures::matches(std::path::Path::new(&p), &l, look)))
                    }
                });
            }
            Cmd::FinderAct(a) => {
                if let Some(t) = a.strip_prefix("copytext:") {
                    return shellio::set_clip_text(t);
                }
                let act = self.cx.sys.active;
                let n = self.find(act).filter(|n| matches!(self.panes[*n].v, V::Finder(_)));
                match n {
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
                    let c = cursor();
                    self.grip = Some(Grip::Move(from, (c.0 - s.x, c.1 - s.y)));
                    self.drag_begin(from);
                    wobble::begin(from, vec![], self.cx.scale, (M * self.cx.scale) as i32, self.cx.th.win_r * self.cx.scale);
                }
            }
            Cmd::WindowsTaskbar => {
                self.peek = !self.peek;
                if self.peek {
                    // Windows gets its own taskbar back, whole: icons, app bars and all
                    desk::keep(None);
                    std::thread::spawn(|| {
                        tray::stop();
                        desk::open_explorer();
                        desk::show_taskbar(true)
                    });
                } else {
                    self.reserve();
                    self.takeover()
                }
            }
            Cmd::QuitShell => self.popup(menubar::quit_question()),
            Cmd::QuitNow => {
                let leaving = self.panes.iter().any(|p| matches!(&p.v, V::Boot(b) if b.phase == boot::Phase::Quit));
                if leaving || self.setup {
                    self.quit = true
                } else {
                    self.begin_boot(boot::Boot::quit(self.leaving.is_some()));
                    self.panes.retain(|p| !matches!(p.v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_) | V::Toast(_)));
                    self.decos.clear()
                }
            }
            Cmd::Tray(id, a, at) => {
                self.dismiss();
                tray::act(id, a, at)
            }
            Cmd::PerfRead => perf::survey(self.tx.clone()),
            Cmd::PerfSet(l) => {
                let p = &mut self.cx.sys.perf;
                crate::undo::note(&mut p.log, &p.on, &l, crate::clock::millis() / 1000);
                crate::undo::save(&p.log);
                perf::set(self.tx.clone(), l)
            }
            Cmd::Undo(n, all) => {
                let p = &mut self.cx.sys.perf;
                let l = crate::undo::back(&mut p.log, n, all, &p.on);
                crate::undo::save(&p.log);
                if !l.is_empty() {
                    perf::set(self.tx.clone(), l)
                }
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Cmd::Clip(n, a) => self.clip(n, &a),
            Cmd::Shot(a) => self.shot(&a),
            Cmd::SetSave(n) => self.group_save(n),
            Cmd::SetOpen(i) => self.group_open(i),
            Cmd::SetDrop(i) => {
                if i < self.cx.cfg.sets.len() {
                    self.cx.cfg.sets.remove(i);
                }
            }
            Cmd::Corner(i, a) => {
                if let Some(c) = self.cx.cfg.corners.get_mut(i) {
                    *c = a
                }
            }
            Cmd::Stage(on) => self.cx.cfg.stage = on,
            Cmd::StageApp(k, join) => self.stage_app(k, join),
            Cmd::AppVolume(k, v) => {
                if let Some(x) = self.cx.sys.voices.iter_mut().find(|x| x.key == k) {
                    x.volume = v
                }
                let _ = self.work.send(Cmd::AppVolume(k, v));
            }
            Cmd::AppMute(k, m) => {
                if let Some(x) = self.cx.sys.voices.iter_mut().find(|x| x.key == k) {
                    x.muted = m
                }
                let _ = self.work.send(Cmd::AppMute(k, m));
            }
            Cmd::CloseExplorer => self.cx.cfg.close_explorer = true,
            Cmd::WayfarerGet(e) => wayfarer::install(self.tx.clone(), e),
            Cmd::WayfarerOpen => {
                if let Some(p) = self.cx.sys.wayfarer.path.clone() {
                    let _ = self.work.send(Cmd::Open(p));
                }
            }
            Cmd::TaskManager | Cmd::SysMon => {
                self.dismiss();
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Sysmon(_)) && !p.dying) {
                    let id = self.panes[n].s.hwnd.0 as isize;
                    return self.activate(id);
                }
                let (w, h) = sysmon::Sysmon::SIZE;
                self.window(V::Sysmon(Default::default()), w!("SimpleShell.sysmon"), "System Monitor", w, h)
            }
            Cmd::App(k, a) => {
                // looking for networks is what the Wi-Fi menu does as it opens, so that mustn't close it again
                if k != "wifi" || a.starts_with("join") || a.starts_with("new") { self.dismiss() }
                match k.as_str() {
                    "terminal" => {
                        let (w, h) = terminal::Terminal::SIZE;
                        self.window(V::Terminal(terminal::Terminal::new(&a)), w!("SimpleShell.terminal"), "Terminal", w, h)
                    }
                    "widget" => {
                        let rows = widgets::rows(self.cx.screen.1 - self.cx.th.bar_h - self.cx.th.panel_h - 80.);
                        widgets::toggle(&mut self.cx.cfg.widgets, &a, rows)
                    }
                    "serial" => match sysinfo::serial() {
                        Some(s) => { let _ = self.tx.send(Upd::Tell("The serial number was copied".into(), s.clone())); self.exec(Cmd::CopyText(s), 0) }
                        None => { let _ = self.tx.send(Upd::Tell("No serial number".into(), "The maker of this PC didn't store one in it. Look for a sticker on its underside or back.".into())); }
                    },
                    // Windows' own blue menu, where another system or a stick can be started
                    "boot-choose" => { let _ = std::process::Command::new("shutdown").args(["/r", "/o", "/t", "0"]).spawn(); }
                    "wall-file" => { let _ = self.tx.send(Upd::Picked(a)); }
                    // a PC that isn't used any more
                    "pc-drop" => self.cx.cfg.pcs.retain(|p| p.id != a),
                    // somebody said yes to the question an app asked
                    "sse-name" => if let Some((id, n)) = a.split_once('\n') { if !self.cx.cfg.signed.iter().any(|s| s.0 == id) { self.cx.cfg.signed.push((id.into(), n.into())) } },
                    "dusted" | "ribbon" | "ribbon-on" | "ribbon-off" | "ribbon-forget" | "ribbon-back" | "what" | "what-here" | "what-at" | "pack" | "pack-write" | "pack-open" | "pack-file" | "pack-far" | "pack-err" | "pack-done" => self.keeps(&k, a),
                    // a document with the app whose menu it was in
                    "doc-in" => if let Some((exe, p)) = a.split_once('\n') {
                        if crate::deskpack::runs(p) { return }
                        if exe.is_empty() { self.exec(Cmd::Open(p.into()), 0) } else {
                            let (exe, p) = (exe.to_string(), p.to_string());
                            std::thread::spawn(move || shellio::open_with(&exe, &p));
                        }
                    }
                    "isender" => self.chat(&a),
                    "themestore" => self.store(&a),
                    "press" => {
                        let (w, h) = press::Press::SIZE;
                        self.window(V::Press(Box::new(press::Press::new())), w!("SimpleShell.press"), "News", w, h)
                    }
                    "paint" => {
                        let (w, h) = paint::Paint::SIZE;
                        let v = paint::Paint::new(&a);
                        let t = v.title().to_string();
                        self.window(V::Paint(Box::new(v)), w!("SimpleShell.paint"), &t, w, h)
                    }
                    // a picture from the file window of Windows, for the painting in front
                    "paint-pick" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            if let Some(p) = pick("Pictures and paintings", &format!("*.{};{}", paint::ENDING, endings())) { tx.send(Upd::Do(Cmd::App("paint-open".into(), p))) }
                        });
                    }
                    "paint-open" | "paint-do" => {
                        let at = |p: &Pane| matches!(p.v, V::Paint(_));
                        let id = self.panes.iter().rev().find(|p| at(p) && p.s.hwnd.0 as isize == self.cx.sys.active).or(self.panes.iter().rev().find(|p| at(p))).map(|p| p.s.hwnd.0 as isize);
                        if let Some(n) = id.and_then(|i| self.find(i)) {
                            if let V::Paint(v) = &mut self.panes[n].v {
                                if k == "paint-do" { v.export(&a) } else { v.open(std::path::Path::new(&a)) }
                            }
                            self.panes[n].s.dirty = true
                        }
                    }
                    "clock" => {
                        let (w, h) = clock::Clock::SIZE;
                        self.window(V::Clock(Box::new(clock::Clock::new(&a))), w!("SimpleShell.clock"), "Clock", w, h)
                    }
                    "mail" => {
                        let (w, h) = post::Post::SIZE;
                        self.window(V::Post(Box::new(post::Post::new(&self.cx, &a))), w!("SimpleShell.mail"), "Mail", w, h);
                        // straight to a new letter
                        if a.starts_with("to:") { self.exec(Cmd::App("mail-act".into(), a), 0) }
                    }
                    // files for a letter, from the window of Windows
                    "mail-pick" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || if let Some(p) = pick("All files", "*.*") { tx.send(Upd::Do(Cmd::App("mail-clip".into(), p))) });
                    }
                    "mail-act" => {
                        for p in &mut self.panes {
                            if let V::Post(v) = &mut p.v { v.act(&mut self.cx, &a); p.s.dirty = true; break }
                        }
                    }
                    "mail-clip" => {
                        for p in &mut self.panes {
                            if let V::Post(v) = &mut p.v { v.clip(std::path::Path::new(&a)); p.s.dirty = true; break }
                        }
                    }
                    "clock-ring" => {
                        for p in &mut self.panes {
                            if let V::Clock(c) = &mut p.v { c.ring(&a); p.s.dirty = true }
                        }
                    }
                    // the small stopwatch in front of everything
                    "clock-float" => {
                        self.cx.cfg.clocks.float ^= true;
                        self.float();
                        self.exec(Cmd::ConfigChanged, 0)
                    }
                    "clock-lap" | "clock-go" => {
                        let now = crate::clock::millis();
                        let w = &mut self.cx.cfg.clocks.watch;
                        if k == "clock-go" { w.press(now) } else if w.since.is_some() { w.laps.push(w.now(now)) }
                        self.exec(Cmd::ConfigChanged, 0)
                    }
                    "login" => {
                        let p: Vec<&str> = a.splitn(4, '\n').collect();
                        if let [on, key, name, path] = p[..] {
                            let on = on == "true";
                            if startup::own(name, path, on) {
                                self.cx.cfg.login.retain(|k| k != key);
                                if on { self.cx.cfg.login.push(key.into()) }
                                self.exec(Cmd::ConfigChanged, 0)
                            }
                        }
                    }
                    // the everyday apps
                    k if suite::app(k).is_some() => {
                        let app = suite::app(k).unwrap();
                        // these keep one list, so there is one window
                        if app.key != "text" { if let Some(n) = self.panes.iter().position(|p| !p.dying && matches!(&p.v, V::Suite(v) if v.app.key == k)) {
                            let id = self.panes[n].s.hwnd.0 as isize;
                            if !a.is_empty() { self.exec(Cmd::App("suite".into(), format!("{k}\n{a}")), 0) }
                            return self.activate(id)
                        } }
                        let file = a.starts_with("file:") || a.starts_with("show:");
                        if let Some(mut v) = suite::Suite::new(&mut self.cx, k, if file { "" } else { &a }) {
                            if file { v.tool.act(&mut self.cx, &a) }
                            let t = v.title();
                            let c = HSTRING::from(format!("SimpleShell.{k}"));
                            self.window(V::Suite(Box::new(v)), PCWSTR(c.as_ptr()), &t, app.size.0, app.size.1)
                        }
                    }
                    // pictures of an app's windows, above its icon
                    "peek" => {
                        let Some(at) = self.panes.iter().find_map(|p| if let V::Dock(d) = &p.v { d.spots.get(&a).copied() } else { None }) else { return };
                        if self.popup_open() || self.panes.iter().any(|p| matches!(&p.v, V::Peek(v) if v.key == a && !v.done)) { return }
                        self.panes.retain(|p| !matches!(p.v, V::Peek(_)));
                        let l: Vec<(isize, String, bool)> = self.cx.sys.windows.iter().filter(|w| w.key == a).take(8).map(|w| (w.id, w.title.clone(), w.min)).collect();
                        let mut v = vec![];
                        for (id, t, min) in l {
                            let own = self.find(id).filter(|n| self.panes[*n].v.window());
                            let pic = if let Some(m) = self.minis.get(&id).filter(|_| min) { Some(m.0.clone()) }
                                else if min { None }
                                else if let Some(n) = own { Some(Arc::new(self.panes[n].s.picture())) }
                                else { surface::capture(hw(id)).map(|p| Arc::new(p.0)) };
                            // small is enough, and quicker to draw
                            v.push((id, t, pic.map(|p| if p.width() > 700 { Arc::new(shrink((*p).clone(), 640)) } else { p })))
                        }
                        let v = views::peek::Peek::new(&self.cx, &a, (at.0, at.1 - at.2 / 2.), v);
                        let q = v.bounds(&self.cx);
                        self.capture_screen(Some(q));
                        self.panel(V::Peek(v));
                    }
                    // the window that joins a network
                    "join" => {
                        self.panes.retain(|p| !matches!(p.v, V::Join(_)));
                        self.window(V::Join(Box::new(views::join::Joiner::new(&a))), w!("SimpleShell.join"), "Wi-Fi", views::join::Joiner::W, 360.)
                    }
                    "join-kind" => for p in &mut self.panes { if let V::Join(v) = &mut p.v { v.choose(a.parse().unwrap_or(3)); p.s.dirty = true } },
                    "eject" if crate::images::open().iter().any(|o| o.root == a) => {
                        match crate::images::eject(&a) {
                            Some(Err(e)) => self.popup(Popup::Alert("The disk image is still open".into(), e, "OK".into(), Box::new(Cmd::Dismiss))),
                            _ => for p in &mut self.panes { if let V::Finder(f) = &mut p.v { f.left(&a); p.s.dirty = true } },
                        }
                    }
                    "eject" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || match shellio::eject(&a) {
                            Ok(()) => tx.send(Upd::Drives(shellio::drives())),
                            Err(e) => tx.send(Upd::Tell("The drive wasn't ejected".into(), e)),
                        });
                    }
                    "sse-out" => {
                        let id = a.trim_start_matches("sse:").to_string();
                        self.cx.cfg.dock_pins.retain(|p| p.key != format!("sse:{id}"));
                        if let Err(e) = crate::sse::remove(&id, false) { self.popup(Popup::Alert("The app is still here".into(), e.to_string(), "OK".into(), Box::new(Cmd::Dismiss))) }
                        self.exec(Cmd::ConfigChanged, 0);
                        self.exec(Cmd::App("apps-again".into(), String::new()), 0)
                    }
                    // a new letter with a file in it
                    "mail-with" => { self.exec(Cmd::App("mail".into(), "to:".into()), 0); self.exec(Cmd::App("mail-clip".into(), a), 0) }
                    "desk-go" => { self.dismiss(); if let Ok(n) = a.parse() { self.desk_go(n) } }
                    "desk-new" => self.desk_add(),
                    "desk-drop" => if let Ok(n) = a.parse() { self.desk_drop(n) },
                    "desk-send" => if let Some((Ok(id), Ok(n))) = a.split_once(' ').map(|x| (x.0.parse(), x.1.parse())) { self.desk_send(id, n) },
                    "desk-name" => if let Some((Ok(n), t)) = a.split_once(' ').map(|x| (x.0.parse::<usize>(), x.1)) { if let Some(d) = self.desks.list.get_mut(n) { d.name = t.chars().take(24).collect() } self.desks_keep() },
                    "desk-app" => if let Some((n, k)) = a.split_once(' ') {
                        match n.parse::<u8>() { Ok(n) => { self.cx.cfg.desk_apps.insert(k.into(), n); } Err(_) => { self.cx.cfg.desk_apps.remove(k); } }
                        self.exec(Cmd::ConfigChanged, 0)
                    }
                    "filter" => { self.cx.cfg.filter = a.parse().unwrap_or(0); self.exec(Cmd::ConfigChanged, 0) }
                    "saver" => { let n = if a.is_empty() { self.cx.cfg.saver.clone() } else { a }; self.saver(&n) }
                    "recipe" => self.recipe(&a),
                    "time-more" => self.time_more(&a),
                    "time-off" => self.time_off(),
                    "time-limit" => if let Some((m, k)) = a.split_once(':') {
                        match m.parse::<u16>().unwrap_or(0) { 0 => { self.cx.cfg.limits.remove(k); } m => { self.cx.cfg.limits.insert(k.into(), m); } }
                        self.exec(Cmd::ConfigChanged, 0)
                    }
                    "focus-with" => if let Some((n, k)) = a.split_once(':') {
                        if let Some(m) = n.parse::<usize>().ok().and_then(|n| self.cx.cfg.focuses.get_mut(n)) { if !m.with.iter().any(|w| w == k) { m.with.push(k.into()) } }
                        self.exec(Cmd::ConfigChanged, 0)
                    }
                    "focus-on" => { crate::ways::turn(&mut self.cx.cfg, Some(a.as_str()).filter(|a| !a.is_empty()), false); self.exec(Cmd::ConfigChanged, 0) }
                    "note-way" => if let Some((w, id)) = a.split_once(':') {
                        let w = w.parse::<u8>().unwrap_or(0).min(2);
                        for x in self.cx.sys.note_apps.iter_mut().filter(|x| x.0 == id) { x.2 = w }
                        let id = id.to_string();
                        std::thread::spawn(move || sysinfo::note_way(&id, w));
                        self.dirty(|v| matches!(v, V::Settings(_)))
                    }
                    // an answer to "there is one of that name already"
                    "move-on" => if let Ok((v, d, mv, how)) = serde_json::from_str::<(Vec<String>, String, bool, u8)>(&a) { shellio::transfer_as(v, d, mv, how) },
                    // Spotlight's microphone
                    "hear" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let t = sysinfo::hear();
                            if let Err(e) = &t { tx.send(Upd::Tell("Couldn't listen".into(), e.clone())) }
                            tx.send(Upd::Do(Cmd::App("heard".into(), t.unwrap_or_default())))
                        });
                    }
                    "heard" => for p in &mut self.panes { if let V::Spot(s) = &mut p.v { s.heard(&a); p.s.m.caret = a.chars().count(); p.s.dirty = true } },
                    "suite" => if let Some((k, w)) = a.split_once('\n') {
                        let at = |p: &Pane| !p.dying && matches!(&p.v, V::Suite(v) if v.app.key == k);
                        let id = self.panes.iter().rev().find(|p| at(p) && p.s.hwnd.0 as isize == self.cx.sys.active).or(self.panes.iter().rev().find(|p| at(p))).map(|p| p.s.hwnd.0 as isize);
                        if let Some(n) = id.and_then(|i| self.find(i)) {
                            if let V::Suite(v) = &mut self.panes[n].v { v.tool.act(&mut self.cx, w) }
                            self.panes[n].s.dirty = true
                        }
                    },
                    // a file for one of them, from the window of Windows: app, what they are called, and their endings
                    "suite-pick" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let l: Vec<&str> = a.split('\n').collect();
                            if let [k, n, e] = l[..] { if let Some(p) = pick(n, e) { tx.send(Upd::Do(suite::todo(k, &format!("file:{p}")))) } }
                        });
                    }
                    // several at once
                    "suite-picks" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let l: Vec<&str> = a.split('\n').collect();
                            if let [k, n, e] = l[..] { let l = picks(n, e); if !l.is_empty() { tx.send(Upd::Do(suite::todo(k, &format!("files:{}", l.join("|"))))) } }
                        });
                    }
                    "suite-folder" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || if let Some(p) = pick_folder() { tx.send(Upd::Do(suite::todo(&a, &format!("folder:{p}")))) });
                    }
                    // and where one is to be saved: app, a name, and the ending
                    "suite-save" => {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let l: Vec<&str> = a.split('\n').collect();
                            if let [k, n, e] = l[..] { if let Some(p) = pick_save(n, e) { tx.send(Upd::Do(suite::todo(k, &format!("save:{p}")))) } }
                        });
                    }
                    "wifi" => sysinfo::wifi_do(&a, self.tx.clone()),
                    "display" => self.display(&a),
                    "line" => line::act(&a, self.tx.clone(), self.cx.sys.line.last.clone()),
                    "drive" => self.drive(&a),
                    "clock-stop" => {
                        self.rings.clear();
                        if !a.is_empty() { self.exec(Cmd::App("clock".into(), a), 0) }
                    }
                    "clock-again" => {
                        let now = crate::clock::millis();
                        if let Some((r, ..)) = self.rings.pop() {
                            let c = &mut self.cx.cfg.clocks;
                            if r.timer { c.count((r.id / 1000) as u32, if r.name == "Timer" { "" } else { &r.name }, &r.sound, now) } else { c.snooze(r.id, now) }
                            self.exec(Cmd::ConfigChanged, 0)
                        }
                    }
                    "press-land" => {
                        self.cx.cfg.press.land = a;
                        self.cx.cfg.save();
                        self.dirty(|v| matches!(v, V::Press(_)))
                    }
                    "movie" => {
                        let (w, h) = movie::Movie::SIZE;
                        let v = movie::Movie::new(&a);
                        let t = v.name().to_string();
                        self.window(V::Movie(Box::new(v)), w!("SimpleShell.movie"), &t, w, h)
                    }
                    "film" => {
                        // from the menu over a video: the one in front
                        let id = self.panes.iter().rev().find(|p| matches!(p.v, V::Movie(_)) && p.s.hwnd.0 as isize == self.cx.sys.active).or(self.panes.iter().rev().find(|p| matches!(p.v, V::Movie(_)))).map(|p| p.s.hwnd.0 as isize);
                        if let Some(n) = id.and_then(|i| self.find(i)) {
                            if let V::Movie(v) = &mut self.panes[n].v { v.say(&a) }
                        }
                    }
                    "kinds" => {
                        let tx = self.tx.clone();
                        let root = std::env::var("SystemDrive").unwrap_or("C:".into()).to_lowercase();
                        let used = self.cx.sys.drives.iter().find(|d| d.root.to_lowercase().starts_with(&root)).or(self.cx.sys.drives.first()).map_or(0, |d| d.total.saturating_sub(d.free));
                        let drive = Some(std::path::PathBuf::from(&self.cx.cfg.drive.root)).filter(|_| self.cx.cfg.drive.on && !self.cx.cfg.drive.root.is_empty());
                        std::thread::spawn(move || crate::kinds::measure(drive, shellio::trash_size(), used, move |l, end| drop(tx.send(Upd::Kinds(l, end)))));
                    }
                    "kind" => {
                        let p = crate::kinds::biggest(&a);
                        match a.as_str() {
                            "Trash" => self.exec(Cmd::Finder("trash:".into()), 0),
                            "Mail" | "Music" | "Photos" | "iSender" => self.exec(Cmd::App(a.to_lowercase(), String::new()), 0),
                            "Simple Drive" => self.exec(Cmd::Settings(a), 0),
                            "Applications" => self.exec(Cmd::Uri("ms-settings:appsfeatures".into()), 0),
                            _ => self.exec(Cmd::App("space".into(), p.map(|p| p.to_string_lossy().into()).unwrap_or_default()), 0),
                        }
                    }
                    "trash-days" => {
                        self.cx.cfg.trash_days = a.parse().unwrap_or(0);
                        self.exec(Cmd::ConfigChanged, 0);
                        if self.cx.cfg.trash_days > 0 { let d = self.cx.cfg.trash_days; std::thread::spawn(move || sweep_trash(d)); }
                    }
                    // an app of ours is wanted, or not any more
                    "got" => {
                        let (on, k) = (a.starts_with('+'), a.trim_start_matches(['+', '-']).to_string());
                        if !crate::sys::EXTRAS.contains(&k.as_str()) { return }
                        self.cx.cfg.got.retain(|g| *g != k);
                        if on { self.cx.cfg.got.push(k.clone()) } else { self.cx.cfg.dock_pins.retain(|p| p.key != k) }
                        *apps::GOT.lock().unwrap() = self.cx.cfg.got.clone();
                        self.exec(Cmd::ConfigChanged, 0);
                        self.exec(Cmd::App("apps-again".into(), String::new()), 0)
                    }
                    "apps-again" => { let tx = self.tx.clone(); std::thread::spawn(move || tx.send(Upd::Apps(Arc::new(apps::installed())))); }
                    "space" => {
                        let (w, h) = space::Space::SIZE;
                        self.window(V::Space(space::Space::new(&a)), w!("SimpleShell.space"), "Disk Map", w, h)
                    }
                    "maps" => {
                        let (w, h) = maps::Maps::SIZE;
                        self.window(V::Maps(maps::Maps::new(&a)), w!("SimpleShell.maps"), "Maps", w, h)
                    }
                    // an app for the Mac is to go into Applications
                    "mac-add" => match crate::macshelf::had(&a) {
                        Some(t) => { let n = t.file_stem().unwrap_or_default().to_string_lossy().into_owned(); self.popup(Popup::Alert(format!("“{n}” is in Applications already"), "Replace it with this one? What it saved stays.".into(), "Replace".into(), Box::new(Cmd::App("mac-put".into(), a)))) }
                        None => self.exec(Cmd::App("mac-put".into(), a), 0),
                    },
                    "mac-put" => { crate::macshelf::add(&a); if !self.panes.iter().any(|p| matches!(p.v, V::Finder(_))) { self.exec(Cmd::Finder("apps:".into()), 0) } }
                    "mac-out" => {
                        let k = crate::macshelf::key(std::path::Path::new(&a));
                        self.cx.cfg.dock_pins.retain(|p| p.key != k);
                        Arc::make_mut(&mut self.cx.sys.apps).retain(|a| a.key != k);
                        crate::plat::trash(vec![a]);
                        self.exec(Cmd::ConfigChanged, 0)
                    }
                    "sse-add" => match crate::sse::question(&a) {
                        Ok((t, b, y)) => self.popup(Popup::Alert(t, b, y, Box::new(Cmd::App("sse-put".into(), a)))),
                        Err(e) => self.popup(Popup::Alert("This app can't be added".into(), e, "OK".into(), Box::new(Cmd::Dismiss))),
                    },
                    "sse-put" => match std::fs::read(&a).map_err(|e| e.to_string()).and_then(|b| crate::sse::install(&b)) {
                        Ok(i) => {
                            Arc::make_mut(&mut self.cx.sys.apps).retain(|a| !a.key.starts_with("sse:"));
                            Arc::make_mut(&mut self.cx.sys.apps).extend(crate::sse::added());
                            self.exec(Cmd::App(format!("sse:{}", i.id), String::new()), 0)
                        }
                        Err(e) => self.popup(Popup::Alert("This app can't be added".into(), e, "OK".into(), Box::new(Cmd::Dismiss))),
                    },
                    "calc" => self.sse(&k, "Calculator", (430., 430.), w!("SimpleShell.calc")),
                    k if k.starts_with("sse:") => {
                        let i = crate::sse::added_one(k).unwrap_or_default();
                        self.sse(k, &i.name, i.size, w!("SimpleShell.sse"))
                    }
                    _ => {}
                }
            }
            Cmd::Open(p) if paint::ours(&p) => self.exec(Cmd::App("paint".into(), p), 0),
            Cmd::Open(p) if views::packing::is(&p) => self.pack_read(p),
            Cmd::Open(p) if crate::images::mac_app(&p) || crate::crossing::tool(&p) => self.exec(Cmd::MacApp(p, false), 0),
            Cmd::MacApp(p, ask) => {
                let (tx, dark, accent, bar) = (self.tx.clone(), self.cx.th.dark, self.cx.th.accent, self.cx.th.fam == Fam::Mac);
                // looking into a large app takes a moment
                std::thread::spawn(move || {
                    let name = std::path::Path::new(&p).file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                    let run = crate::crossing::MacRun { way: crate::crossing::way(&p), look: crate::crossing::look(&p), win: crate::crossing::for_windows(&p), path: p, name };
                    if run.way.quiet && !ask && run.look.chance != crate::crossing::Chance::No { crate::crossing::start(&run, dark, hex(accent), bar); } else { tx.send(Upd::Pop(Popup::MacApp(Box::new(run)))) }
                });
            }
            Cmd::OpenWith(p) if self.cx.cfg.choose_own => {
                let (tx, apps) = (self.tx.clone(), self.cx.sys.apps.clone());
                std::thread::spawn(move || tx.send(Upd::Pop(Popup::Choose(Box::new(choose::gather(&p, &apps))))));
            }
            Cmd::ChooseWith(p, how, keep) => match how.strip_prefix("own:") {
                Some(k) if keep => { choose::always_mine(&choose::ending(&p), k); self.exec(Cmd::ChooseWith(p, how, false), 0) }
                Some("finder") => self.exec(Cmd::Open(p), 0),
                Some("paint") => self.exec(Cmd::App("paint".into(), p), 0),
                Some(k) => self.exec(Cmd::App(k.into(), format!("file:{p}")), 0),
                None => {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || if !choose::with(&p, &how, keep) { tx.send(Upd::Pop(Popup::Alert("This app couldn't open the file".into(), "It may have been moved or removed.".into(), "Choose Another".into(), Box::new(Cmd::OpenWith(p))))) });
                }
            },
            Cmd::ChooseOther(p, keep) => { std::thread::spawn(move || if let Some(a) = pick("Programs", "*.exe") { if keep { choose::always(&choose::ending(&p), &a); } shellio::open_with(&a, &p) }); }
            Cmd::MacStart(r) => {
                crate::crossing::keep(&r.path, &r.way);
                if !crate::crossing::start(&r, self.cx.th.dark, hex(self.cx.th.accent), self.cx.th.fam == Fam::Mac) {
                    self.popup(Popup::Alert(format!("“{}” couldn't be opened", r.name), "Its program couldn't be started.".into(), "OK".into(), Box::new(Cmd::Dismiss)))
                }
            }
            Cmd::Open(p) if crate::images::ours(&p) => {
                self.exec(Cmd::Finder(shot::folder(&p)), 0);
                crate::images::attach(&p)
            }
            Cmd::Open(p) if p.to_lowercase().ends_with(".sse") => self.exec(Cmd::App("sse-add".into(), p), 0),
            Cmd::Launch(k, p) if k.starts_with("mac:") => self.exec(Cmd::MacApp(p, false), 0),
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
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick("SimpleOS backup", "*.zip") {
                        let r = std::fs::read(p).map_err(|_| "The file couldn't be read.".to_string()).and_then(|b| crate::backup::load(&b, &dir()));
                        tx.send(Upd::Restored(r.map(Box::new)))
                    }
                });
            }
            Cmd::ResetAll => self.cx.cfg = crate::backup::fresh(&self.cx.cfg),
            Cmd::Aod => {
                self.begin_boot(boot::Boot::aod());
                self.hold()
            }
            Cmd::Starts => {
                let tx = self.tx.clone();
                std::thread::spawn(move || tx.send(Upd::Starts(startup::list())));
            }
            Cmd::StartSet(id, on) => {
                if id.starts_with("pc|") {
                    self.exec(Cmd::Uri("ms-settings:startupapps".into()), 0)
                } else if startup::set(&id, on) {
                    if let Some(s) = self.cx.sys.starts.iter_mut().find(|s| s.id == id) {
                        s.on = on
                    }
                }
            }
            Cmd::Uninstall(wipe) => {
                self.leaving = Some(wipe);
                let tx = self.tx.clone();
                std::thread::spawn(move || match startup::undo() {
                    Ok(()) => tx.send(Upd::Do(Cmd::QuitNow)),
                    Err(e) => tx.send(Upd::Tell("SimpleOS is still here".into(), e)),
                });
            }
            Cmd::OnTop(id, on) => {
                unsafe {
                    let _ = SetWindowPos(hw(id), Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                let v = &mut self.cx.sys.on_top;
                v.retain(|w| *w != id);
                if on {
                    v.push(id)
                }
            }
            Cmd::Clean(l) => {
                if l.contains(&"bin") {
                    self.exec(Cmd::EmptyTrash, 0)
                }
                crate::clean::round().go(l)
            }
            Cmd::TermShell(n) => self.cx.cfg.term_shell = n,
            Cmd::SetupDone => self.end_setup(),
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
            Cmd::WinUpdCheck => {
                self.cx.sys.update.win = UpState::Checking;
                update::windows_check(self.tx.clone())
            }
            Cmd::WinUpdInstall => update::windows_install(self.tx.clone()),
            Cmd::Guard(g) => shield::send(g),
            Cmd::LockImage(on) => self.lock_image(on),
            Cmd::EarlyStart(on) => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    shellio::com();
                    let (t, b) = match update::early(on) {
                        Ok(_) if on => ("Early start is on".into(), "SimpleOS will start as soon as you sign in.".into()),
                        Ok(_) => ("Early start is off".into(), "The sign-in task was removed.".into()),
                        Err(e) => ("Nothing was changed".into(), e),
                    };
                    tx.send(Upd::Tell(t, b))
                });
            }
            Cmd::SetupAgain => self.begin_setup(),
            Cmd::MakeFolder(d) => {
                let _ = std::fs::create_dir(finder::unique(std::path::Path::new(&d), "untitled folder", ""));
            }
            Cmd::TrashFiles(v) => shellio::trash(v),
            Cmd::ClipFiles(v, cut) => shellio::clip_files(&v, cut),
            Cmd::PasteInto(d) => {
                if let Some((v, mv)) = shellio::paste_files() {
                    shellio::transfer(v, d, mv)
                }
            }
            Cmd::PluginAct(id, a) if a == "\0enable" => {
                if !self.cx.cfg.plugins.contains(&id) {
                    self.cx.cfg.plugins.push(id)
                }
            }
            Cmd::PluginAct(id, a) => drop(self.plug.send(PMsg::Act(id, a))),
            Cmd::PluginFind(q) => drop(self.plug.send(PMsg::Find(q))),
            Cmd::PluginReload => drop(self.plug.send(PMsg::Enable(self.cx.cfg.plugins.clone(), true))),
            Cmd::PluginFolder => self.exec(Cmd::Finder(crate::plugins::dir().to_string_lossy().into()), 0),
            Cmd::PluginRemove(id) => {
                self.cx.cfg.plugins.retain(|x| x != &id);
                // the id came from our own listing, but never step outside the plugins folder
                if !id.is_empty() && !id.contains(['/', '\\', '.']) {
                    shellio::trash(vec![crate::plugins::dir().join(&id).to_string_lossy().into()])
                }
            }
            Cmd::PluginInstall => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick("Plugins", "*.zip") {
                        tx.send(Upd::PlugFile(p))
                    }
                });
            }
            Cmd::CopyText(t) => shellio::set_clip_text(&t),
            Cmd::Maker(t) => {
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Maker(_)) && !p.dying) {
                    if !t.is_empty() {
                        self.panes[n].v = V::Maker(Box::new(settings::maker::Maker::new(&t, &self.cx.cfg)));
                        self.panes[n].s.dirty = true
                    }
                    let id = self.panes[n].s.hwnd.0 as isize;
                    return self.activate(id);
                }
                let (w, h) = settings::maker::Maker::SIZE;
                self.window(V::Maker(Box::new(settings::maker::Maker::new(&t, &self.cx.cfg))), w!("SimpleShell.maker"), "Theme Maker", w, h)
            }
            Cmd::ThemeOpen => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick("Themes", "*.sstheme") {
                        tx.send(Upd::Theme(p))
                    }
                });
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
                    self.panes[n].s.dirty = true;
                    let id = self.panes[n].s.hwnd.0 as isize;
                    return self.activate(id);
                }
                let (w, h) = docs::Docs::SIZE;
                self.window(V::Docs(docs::Docs::new(&p)), w!("SimpleShell.docs"), "Documentation", w, h)
            }
            Cmd::ModOn(id) => {
                self.cx.cfg.mods.retain(|x| x != &id);
                self.cx.cfg.mods.push(id)
            }
            Cmd::ModOff(id) => self.cx.cfg.mods.retain(|x| x != &id),
            Cmd::ModReload => self.reload_mods(),
            Cmd::ModFolder => self.exec(Cmd::Finder(crate::mods::dir().to_string_lossy().into()), 0),
            Cmd::ModRemove(id) => {
                self.cx.cfg.mods.retain(|x| x != &id);
                if !id.is_empty() && !id.contains(['/', '\\', '.']) {
                    shellio::trash(vec![crate::mods::dir().join(&id).to_string_lossy().into()])
                }
            }
            Cmd::ModNew(theme) => {
                let own = self.cx.cfg.tweak.clone();
                match crate::mods::create(&crate::mods::dir(), if theme { "my-theme" } else { "my-mod" }, theme.then_some(&own)) {
                    Ok(p) => {
                        self.reload_mods();
                        self.exec(Cmd::Finder(p.to_string_lossy().into()), 0)
                    }
                    Err(e) => self.popup(Popup::Alert("The mod wasn't created".into(), e, "OK".into(), Box::new(Cmd::Dismiss))),
                }
            }
            Cmd::ModInstall => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(p) = pick("Mods", "*.zip") {
                        tx.send(Upd::ModFile(p))
                    }
                });
            }
            Cmd::PluginNew => match crate::plugins::create(&crate::plugins::dir()) {
                Ok(p) => {
                    let _ = self.plug.send(PMsg::Enable(self.cx.cfg.plugins.clone(), true));
                    self.exec(Cmd::Finder(p.to_string_lossy().into()), 0)
                }
                Err(e) => self.popup(Popup::Alert("The plugin wasn't created".into(), e, "OK".into(), Box::new(Cmd::Dismiss))),
            },
            Cmd::ConfigChanged => self.dirty(|v| matches!(v, V::Settings(_) | V::Clock(_) | V::Float(_))),
            c => {
                let _ = self.work.send(c);
            }
        }
    }

    // ---------------------------------------------------------------- frames

    fn frame(&mut self, n: usize) {
        let m = self.panes[n].mon;
        if m != self.mon { return self.on(m, |x| x.frame(n)) }
        let now = Instant::now();
        let p = &mut self.panes[n];
        // whole pictures of the screen, not whatever the clock happens to say: that is what makes a movement even. And
        // something that has been resting begins at its beginning, not with the time that went by before
        let gap = (now - p.last).as_secs_f32();
        let dt = if p.moving { ((gap / self.beat).round().max(1.) * self.beat).min(0.034_f32.max(self.beat)) } else if p.s.m.blink { gap.clamp(self.beat, 0.034_f32.max(self.beat)) } else { self.beat };
        p.last = now;
        p.s.dirty = false;
        let s = self.cx.scale;
        if let Some(b) = p.v.bounds(&self.cx) {
            p.s.place((b.x * s).round() as i32 + m.x, (b.y * s).round() as i32 + m.y, (b.w * s).ceil() as i32, (b.h * s).ceil() as i32);
            p.s.c.screen = (0., 0.);
            p.s.c.origin(b.x, b.y);
        } else {
            p.s.c.screen = (p.s.x as f32, p.s.y as f32);
        }
        // fades
        let to = if p.dying { 0. } else { 1. };
        if p.fade != to {
            let slow = if matches!(p.v, V::Setup(_) | V::Boot(_)) { 5. } else { 1. };
            // menus are there at once, and only their going takes a moment
            let menu = self.cx.th.liquid && matches!(p.v, V::Menu(_));
            let center = self.cx.th.liquid && matches!(p.v, V::Control(_));
            // measured on a Mac with macOS 27: questions come up within 0.3 seconds, and are gone at once
            let pops = self.cx.th.liquid && matches!(p.v, V::Alert(_));
            let k = if pops { if p.dying { 1. } else { dt / window::POP } } else if center { dt / if p.dying { 0.25 } else { 0.30 } } else if menu { if p.dying { dt / 0.22 } else { 1. } } else { dt / slow / if p.v.window() { if p.dying { 0.13 } else { 0.20 } } else if p.dying { 0.15 } else { 0.14 } };
            p.fade = if to > p.fade { (p.fade + k).min(1.) } else { (p.fade - k).max(0.) };
        }
        // glass doesn't fade, it swells: the light bends more and more until it is all there
        let melts = self.cx.th.liquid && !self.cx.cfg.lite && matches!(p.v, V::What(_) | V::Ribbon(_) | V::Control(_) | V::Airs(_) | V::Ears(_) | V::Peek(_) | V::Folder(_) | V::Clips(_) | V::Notify(_) | V::Spot(_));
        let deep = matches!(p.v, V::Control(_));
        let melt = if !melts || p.fade >= 1. { 1. } else if deep { if p.dying { p.fade.powf(2.5) } else { 1. - (1. - p.fade).powi(3) } } else if p.dying { p.fade.powf(1.5) } else { 1. - (1. - p.fade).powi(2) };
        p.s.alpha = if melts { 1. } else { let k = p.fade; k * k * (3. - 2. * k) };
        // our windows grow into their place, and shrink a little as they go
        if p.v.window() { p.s.zoom = if p.fade >= 1. || self.cx.cfg.calm() || self.cx.cfg.lite { 1. } else { 1. - (1. - p.fade).powi(3) * if p.dying { 0.04 } else { 0.07 } } }
        if matches!(p.v, V::Alert(_)) && self.cx.th.liquid && !p.dying { let (z, a) = window::pop(p.fade); p.s.alpha = a; p.s.zoom = if self.cx.cfg.calm() || self.cx.cfg.lite { 1. } else { z } }
        if let V::Control(c) = &mut p.v { (c.k, c.leave) = (melt, p.dying); if !p.dying { c.using = self.reel.is_some() } }
        if p.dying && !matches!(p.v, V::Genie(_)) {
            if !melts || p.fade <= 0. {
                if melts { p.s.alpha = 0. }
                p.moving = true;
                p.s.push();
                return;
            }
            // it can't be used any more
            (p.s.i.inside, p.s.i.pressed, p.s.i.released, p.s.i.right, p.s.i.down) = (false, false, false, false, false);
            p.s.i.keys.clear();
            p.s.i.text.clear()
        }
        let (dw, dh) = p.s.size();
        let (w, h) = (dw as f32 / s, dh as f32 / s);
        p.s.c.clear();
        if let V::Genie(g) = &mut p.v {
            let done = g.step(&mut p.s.c, dt);
            p.s.m.animating = true;
            let (id, rev) = (g.id, g.rev);
            p.s.present();
            if done {
                p.dying = true;
                p.fade = 0.;
                if rev {
                    unsafe {
                        let _ = ShowWindow(hw(id), SW_RESTORE);
                    }
                    self.focus(id)
                }
            }
            return;
        }
        let bd = if p.v.popup() || matches!(p.v, V::Skin(_) | V::Peek(_)) { self.cap.clone().unwrap_or_else(|| self.cx.wall.clone()) } else if matches!(p.v, V::Dock(_)) { self.under.clone().unwrap_or_else(|| self.cx.wall.clone()) } else { self.cx.wall.clone() };
        let usual = self.cx.th.accent;
        let app = match &p.v { V::Press(_) => "press", V::Paint(_) => "paint", V::Store(_) => "themestore", V::Suite(v) => v.app.key, _ => "" };
        if self.cx.cfg.multi && self.cx.cfg.accent == 0 { self.cx.th.own_color(app) }
        if let V::Bar(b) = &mut p.v { if b.drop.is_some() { let c = cursor(); b.near = c.1 >= p.s.y && c.1 < p.s.y + dh && c.0 >= p.s.x && c.0 < p.s.x + dw } }
        let mut ui = Ui::new(&mut p.s.c, &p.s.i, &mut p.s.m, &mut self.cx, dt, bd);
        let mut act = 0;
        match &mut p.v {
            V::Bar(v) => v.draw(&mut ui, w),
            V::Dock(v) => v.draw(&mut ui),
            V::ModBar(v) => v.draw(&mut ui),
            V::Island(v) => v.draw(&mut ui),
            V::Clips(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::What(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Ribbon(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Point(v) => v.draw(&mut ui),
            V::Packing(v) => act = v.draw(&mut ui, w, h),
            V::Ask(v) => { v.draw(&mut ui, w, h); }
            V::Airs(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Ears(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Peek(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Folder(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Stage(v) => v.draw(&mut ui),
            V::Zones(v) => v.draw(&mut ui),
            V::Shot(v) => v.draw(&mut ui),
            V::Thumb(v) => v.draw(&mut ui),
            V::Rec(v) => v.draw(&mut ui),
            V::Float(v) => v.draw(&mut ui),
            V::Markup(v) => act = v.draw(&mut ui, w, h),
            V::Movie(v) => act = v.draw(&mut ui, w, h),
            V::Press(v) => act = v.draw(&mut ui, w, h),
            V::Paint(v) => act = v.draw(&mut ui, w, h),
            V::Clock(v) => act = v.draw(&mut ui, w, h),
            V::Join(v) => act = v.draw(&mut ui, w, h),
            V::Post(v) => act = v.draw(&mut ui, w, h),
            V::Suite(v) => act = v.draw(&mut ui, w, h),
            V::Docs(v) => act = v.draw(&mut ui, w, h),
            V::Maker(v) => act = v.draw(&mut ui, w, h),
            V::Menu(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Control(v) => v.draw(&mut ui),
            V::Notify(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Spot(v) => { let a = around(&ui); ui.melt(melt, false, a, &mut |ui| v.draw(ui)) }
            V::Launch(v) => v.draw(&mut ui),
            V::Switch(v) => v.draw(&mut ui),
            V::Alert(v) => v.draw(&mut ui),
            V::Stranger(v) => v.draw(&mut ui),
            V::Choose(v) => v.draw(&mut ui),
            V::Crossing(v) => v.draw(&mut ui),
            V::Mission(v) => v.draw(&mut ui),
            V::Panel(v) => v.draw(&mut ui),
            V::Desktop(v) => v.draw(&mut ui),
            V::Setup(v) => v.draw(&mut ui),
            V::Boot(v) => v.draw(&mut ui),
            V::Skin(v) => v.draw(&mut ui),
            V::Toast(v) => v.draw(&mut ui),
            V::Hud(v) => v.draw(&mut ui),
            V::Start(v) => v.draw(&mut ui),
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
            V::Genie(_) => {}
        }
        ui.finish();
        self.cx.th.accent = usual;
        // input can change state after it was drawn, so follow it with one more frame
        let i = &p.s.i;
        let again = i.pressed || i.released || i.right || i.middle || i.wheel != 0. || !i.keys.is_empty() || !i.text.is_empty();
        p.s.i.end();
        p.s.dirty |= again;
        if p.fade < 1. {
            p.s.m.animating = true
        }
        p.moving = p.s.m.animating || again || p.fade < 1.;
        p.s.present();
        let id = p.s.hwnd.0 as isize;
        if matches!(&p.v, V::Skin(s) if s.gone) || matches!(&p.v, V::Toast(t) if t.done) || matches!(&p.v, V::Hud(t) if t.done) || matches!(&p.v, V::Thumb(t) if t.done) || matches!(&p.v, V::Peek(t) if t.done) {
            p.dying = true;
            p.fade = 0.
        }
        let picked = if let V::Shot(t) = &mut p.v { t.done.take().map(|d| (d, t.pic.clone())) } else { None };
        if picked.is_some() {
            // it mustn't be in the picture itself
            p.dying = true;
            p.fade = 0.;
            p.s.hide()
        }
        if let V::Bar(b) = &mut p.v {
            if std::mem::take(&mut b.up) { p.s.top() }
            if b.drop.is_some() && std::mem::take(&mut b.gone) { b.drop = None; p.s.m.animating = false; p.s.hide(); self.reach = false }
        }
        if let V::Mission(m) = &p.v {
            if m.done {
                p.dying = true;
                p.fade = 0.
            }
        }
        if let V::Suite(f) = &p.v {
            let t = f.title();
            if apps::title(p.s.hwnd) != t { unsafe { let _ = SetWindowTextW(p.s.hwnd, &HSTRING::from(t)); } }
        }
        if let V::Finder(f) = &p.v {
            if apps::title(p.s.hwnd) != f.title() {
                unsafe {
                    let _ = SetWindowTextW(p.s.hwnd, &HSTRING::from(f.title()));
                }
            }
        }
        if let V::Movie(v) = &mut p.v {
            let (w, s) = (v.want.take(), v.shape.take());
            if w.is_some() || s.is_some() {
                self.movie(id, w, s)
            }
        }
        let p = &mut self.panes[n];
        let wants = if let V::Sse(v) = &mut p.v { std::mem::take(&mut v.wants) } else { vec![] };
        for e in wants {
            self.update(Upd::PlugDo(e))
        }
        for c in std::mem::take(&mut self.cx.cmds) {
            self.exec(c, id)
        }
        if let Some((k, all)) = picked {
            return self.shot_done(k, all);
        }
        match act {
            1 => self.close(id),
            2 => self.minimize(id, true),
            3 => self.zoom(id),
            _ => {}
        }
    }
    fn deco_frame(&mut self, id: isize) {
        let th = self.cx.th.clone();
        let Some(p) = self.decos.get_mut(&id) else { return };
        p.s.dirty = false;
        let q = p.d.r;
        p.s.place(q.0, q.1, q.2 - q.0, q.3 - q.1);
        p.s.c.clear();
        let s = self.cx.scale;
        let (w, h) = ((q.2 - q.0) as f32 / s, (q.3 - q.1) as f32 / s);
        let wall = self.cx.wall.clone();
        let mut ui = Ui::new(&mut p.s.c, &p.s.i, &mut p.s.m, &mut self.cx, 0.016, wall);
        let act = p.d.active;
        let zoomed = unsafe { IsZoomed(hw(id)).as_bool() };
        if p.d.lights {
            // what lies beside the buttons goes on under ours, so theirs are gone
            let [a, b] = p.tint.unwrap_or(if th.dark { [rgb(0x202124); 2] } else { [rgb(0xdee1e6); 2] });
            let rad = if zoomed { 0. } else { 8. };
            ui.c.push(r(0., 0., w, h), 1.);
            ui.c.rr4(r(0., 0., w, h), [0., rad, 0., 0.], b);
            if a != b { ui.c.rr_grad(r(0., 0., (w - rad).max(1.), h * 0.5), 0., a, b, false) }
            ui.c.pop();
            let was = (ui.cx.th.dark, ui.cx.th.text);
            (ui.cx.th.dark, ui.cx.th.text) = (b.luma() < 0.5, if b.luma() < 0.5 { Col::WHITE } else { Col::BLACK });
            let hit = if th.fam == Fam::Mac {
                let all = 3. * ui.cx.th.light_d + 2. * ui.cx.th.light_gap;
                ui.lights((w - all) / 2., h / 2., act)
            } else { ui.buttons(r(0., 0., w, h), h / 2., act, true) };
            (ui.cx.th.dark, ui.cx.th.text) = was;
            let (press, free) = (ui.i.pressed, ui.m.active == 0);
            ui.finish();
            p.s.i.end();
            p.s.present();
            match hit {
                1 => self.close(id),
                2 => self.minimize(id, true),
                3 => self.zoom(id),
                _ if press && free => { self.focus(id); self.crown(id) }
                _ => {}
            }
            return;
        }
        let rad = if zoomed { 0. } else { th.win_r.min(8.) };
        let mut ink = if act { th.text } else { th.text3 };
        let c4 = [rad, rad, 0., 0.];
        match th.fam {
            Fam::Win7 => {
                let g = rgb(crate::theme::AERO[ui.cx.cfg.w7_glass.min(7)].1).mix(if th.dark { Col::BLACK } else { Col::WHITE }, if act { 0.42 } else { 0.68 });
                ui.c.rr4(r(0., 0., w, h), c4, g);
                ui.c.rr4(r(1., 1., w - 2., h * 0.45), c4, Col::WHITE.a(if th.dark { 0.10 } else { 0.34 }));
                ink = if th.dark { Col::WHITE } else { Col::BLACK.a(if act { 0.9 } else { 0.55 }) };
            }
            _ => ui.c.rr4(r(0., 0., w, h), c4, if act { th.toolbar } else if th.dark { rgb(0x262628) } else { rgb(0xf0f0f1) }),
        }
        let f = F(if th.fam == Fam::Mac || th.fam == Fam::Gnome { 13. } else { 12.5 }, if th.fam == Fam::Mac { SEMI } else if th.fam == Fam::Gnome { BOLD } else { REG });
        let hit = if th.fam == Fam::Mac {
            if h < ui.cx.th.light_d + 8. {
                ui.cx.th.light_d = 12.;
                ui.cx.th.light_gap = 8.
            }
            ui.lights((h - ui.cx.th.light_d).max(14.) / 2. + 2., h / 2., act)
        } else {
            ui.buttons(r(0., 0., w, h), h / 2., act, true)
        };
        let (l, rr) = ui.button_room(true);
        let side = l.max(rr) + 8.;
        let t = fit(&p.d.title, f, w - 2. * side, true);
        if matches!(th.fam, Fam::Win10 | Fam::Win7) {
            ui.c.text(r(10., 0., w - rr - 20., h), &p.d.title, f, ink, Al::L);
        } else {
            ui.c.text(r(side, 0., w - 2. * side, h), &t, f, ink, Al::C);
        }
        if th.fam != Fam::Win7 && th.fam != Fam::Win10 {
            ui.c.rect(r(0., h - 0.6, w, 0.6), th.sep);
        }
        let (press, dbl, free) = (ui.i.pressed, ui.i.dbl, ui.m.active == 0);
        ui.finish();
        self.cx.th.light_d = th.light_d;
        self.cx.th.light_gap = th.light_gap;
        p.s.i.end();
        p.s.present();
        match hit {
            1 => self.close(id),
            2 => self.minimize(id, true),
            3 => self.zoom(id),
            _ if press && free => {
                self.focus(id);
                // coming to the front puts it over its own title bar
                self.crown(id);
                if dbl {
                    self.zoom(id)
                } else {
                    self.far_begin(id);
                    if let Some(p) = self.decos.get_mut(&id) {
                        p.s.i.down = false
                    }
                }
            }
            _ => {}
        }
    }
    /// No window hides behind our bars, whoever draws its title bar. Windows keeps maximized ones clear by itself, but
    /// not those that were maximized in a moment when it had forgotten about the bars.
    fn below_bar(&mut self, decos: &[Deco]) {
        if self.full || self.setup || self.peek || self.cx.th.stock || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
            return;
        }
        let Some(a) = desk::wanted() else { return };
        let wins: Vec<isize> = self.cx.sys.windows.iter().filter(|w| !w.min).map(|w| w.id).filter(|id| self.find(*id).is_none()).collect();
        self.nudged.retain(|k, _| wins.contains(k));
        if let Some(id) = Some(watch::MOVED.swap(0, Relaxed)).filter(|i| *i != 0) { self.nudged.remove(&id); }
        // our own ones too, however they got there
        let m = (M * self.cx.scale) as i32;
        for p in self.panes.iter_mut().filter(|p| p.v.window() && !p.dying && p.s.visible) {
            let (w, h) = p.s.size();
            let (cx, cy) = (p.s.x + w as i32 / 2, p.s.y + h as i32 / 2);
            if a.top > 0 && p.s.y + m < a.top && cx >= 0 && cx < self.px.0 && cy >= 0 && cy < self.px.1 {
                p.s.y = a.top - m;
                p.s.push()
            }
        }
        for id in wins {
            let h = hw(id);
            unsafe {
                if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() {
                    continue;
                }
                let big = IsZoomed(h).as_bool();
                let mut o = RECT::default();
                if GetWindowRect(h, &mut o).is_err() {
                    continue;
                }
                let st = GetWindowLongW(h, GWL_STYLE) as u32;
                // what we look at: all of a maximized window, otherwise what can be seen of it, with the bar we draw on top
                let f = match decos.iter().find(|d| d.id == id) {
                    _ if big => (o.left, o.top, o.right, o.bottom),
                    Some(d) => { let f = apps::frame(h); (f.left, d.r.1.min(f.top), f.right, f.bottom) }
                    None => { let f = apps::frame(h); (f.left, f.top, f.right, f.bottom) }
                };
                let lip = desk::lip(h);
                // a game or a film in full screen behind the window in front stays as it is
                let whole = o.left <= 0 && o.top <= 0 && o.right >= self.px.0 && o.bottom >= self.px.1 && o.left > -self.px.0;
                let store = apps::class(h) == "ApplicationFrameWindow" && !(o.left < 0 && o.right > self.px.0);
                if whole && (lip == 0 || store) {
                    continue;
                }
                let Some(q) = desk::clear(f, self.px, (a.left, a.top, a.right, a.bottom), big, lip) else { continue };
                // a window that insists on its place is asked once, not every second
                if self.nudged.get(&id) == Some(&f) {
                    continue;
                }
                self.nudged.insert(id, f);
                let (x, y, w, t) = (o.left + q.0 - f.0, o.top + q.1 - f.1, (o.right - o.left) + (q.2 - q.0) - (f.2 - f.0), (o.bottom - o.top) + (q.3 - q.1) - (f.3 - f.1));
                let fixed = !big && st & WS_THICKFRAME.0 == 0;
                let _ = SetWindowPos(h, None, x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | if fixed { SWP_NOSIZE } else { Default::default() });
            }
        }
    }
    fn set_decos(&mut self, v: Vec<Deco>) {
        let on = self.cx.cfg.mac_titlebars && !self.full && !self.setup && !self.cx.th.stock;
        let ex = &self.cx.cfg.titlebar_exclude;
        let wins = &self.cx.sys.windows;
        // Windows' own look has these buttons anyway
        let own = matches!(self.cx.th.fam, Fam::Win10 | Fam::Win7);
        let v: Vec<Deco> = v.into_iter().filter(|d| on && !(d.lights && own) && !wins.iter().any(|w| w.id == d.id && ex.iter().any(|e| w.exe.to_lowercase().contains(&e.to_lowercase())))).collect();
        self.decos.retain(|k, _| v.iter().any(|d| d.id == *k));
        for d in v {
            let id = d.id;
            match self.decos.get_mut(&id) {
                Some(p) => {
                    if p.d != d {
                        // it is painted anew in its own time after it came to the front or went behind
                        if d.lights && (p.d.active != d.active || p.d.r.2 - p.d.r.0 != d.r.2 - d.r.0) { later(&self.tx, id, d.r) }
                        p.d = d;
                        p.s.dirty = true
                    }
                }
                None => {
                    let q = d.r;
                    if let Ok(s) = Surface::new(w!("SimpleShell.panel"), "", q.0, q.1, q.2 - q.0, q.3 - q.1, self.cx.scale, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, false) {
                        if d.lights { later(&self.tx, id, d.r) }
                        self.decos.insert(id, DecoPane { s, d, tint: None });
                    }
                }
            }
            self.crown(id)
        }
    }
    /// Our title bar sits directly above the window it belongs to.
    fn crown(&self, id: isize) {
        let Some(p) = self.decos.get(&id) else { return };
        unsafe {
            let h = p.s.hwnd;
            let top = GetWindowLongW(hw(id), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            let prev = GetWindow(hw(id), GW_HWNDPREV).unwrap_or_default();
            if prev != h {
                let pt = !prev.is_invalid() && GetWindowLongW(prev, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                let put = |after| drop(SetWindowPos(h, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE));
                if prev.is_invalid() || (pt && !top) {
                    // the plain way to the top ends right behind the window in use, which is just the one to cover
                    put(HWND_TOPMOST);
                    if !top {
                        put(HWND_NOTOPMOST);
                        // Windows doesn't let us cover the window in use, but that one may step behind ours
                        if GetWindow(hw(id), GW_HWNDPREV).unwrap_or_default() != h {
                            let _ = SetWindowPos(hw(id), Some(h), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                        }
                    }
                } else {
                    put(prev)
                }
            }
        }
    }

    // ---------------------------------------------------------------- input

    fn event(&mut self, e: Ev) {
        if let Some(m) = self.find(e.h).map(|n| self.panes[n].mon).filter(|m| *m != self.mon) { return self.on(m, |x| x.event(e)) }
        let (mx, my) = ((e.l & 0xffff) as i16 as f32, ((e.l >> 16) & 0xffff) as i16 as f32);
        let s = self.cx.scale;
        if trace_on() && e.msg != WM_MOUSEMOVE {
            eprintln!("  event {} {:#x} {:#x} {},{}", apps::class(hw(e.h)), e.msg, e.w, mx, my)
        }
        if e.h == self.catcher.0 as isize {
            if e.msg == WM_APP + 41 {
                self.exec(Cmd::Settings("Transfer or Reset".into()), 0);
                return;
            }
            if e.msg == WM_APP + 40 {
                let c = cursor();
                match e.l as u32 & 0xffff {
                    WM_LBUTTONUP => self.exec(Cmd::Settings("Themes".into()), 0),
                    WM_RBUTTONUP => {
                        let mut m = vec![Item::new("Settings", Cmd::Settings("".into())).i("settings"), Item::new("Performance", Cmd::Settings("Performance".into())).i("gauge"), Item::new("Themes", Cmd::Settings("Themes".into())).i("palette")];
                        if self.cx.sys.wayfarer.path.is_some() {
                            m.push(Item::new("Wayfarer", Cmd::WayfarerOpen).i("compass"))
                        }
                        m.extend([Item::sep(), Item::new("Run Diagnostics…", Cmd::Diagnose), Item::new("Quit SimpleOS", Cmd::Show(menubar::quit_question()))]);
                        self.popup(Popup::Menu("tray".into(), m, (c.0 as f32, c.1 as f32, true)))
                    }
                    _ => {}
                }
                return;
            }
            if matches!(e.msg, WM_LBUTTONDOWN | WM_RBUTTONUP) {
                self.dismiss()
            }
            return;
        }
        if matches!(e.msg, WM_DISPLAYCHANGE) {
            let n = unsafe { GetSystemMetrics(SM_CMONITORS) };
            if n != std::mem::replace(&mut self.many, n) {
                let tx = self.tx.clone();
                std::thread::spawn(move || tx.send(Upd::Screens(display::read())));
                self.toned = None;
                if n > 1 && self.born.elapsed() > Duration::from_secs(20) && !self.setup && self.trial.is_none() {
                    match self.cx.cfg.on_tv.as_str() {
                        "" => if !self.asked_tv.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
                            self.asked_tv = Some(Instant::now());
                            let mut t = notify::Toast::new("Displays", "Another display is connected", "What should it show?").icon("monitor");
                            (t.ask, t.no) = (Some(Cmd::App("display".into(), "show:extend".into())), Some(Cmd::App("display".into(), "show:clone".into())));
                            t.words = ("More Desktop".into(), "The Same".into());
                            self.queue.push_back(t)
                        },
                        how => display::show(how),
                    }
                }
            }
            return self.geometry();
        }
        let mods = |i: &mut Input| unsafe {
            i.shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
            i.ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            i.alt = GetKeyState(VK_MENU.0 as i32) < 0;
        };
        // ---- title bars on other apps
        if let Some(id) = self.decos.iter().find(|d| d.1.s.hwnd.0 as isize == e.h).map(|d| *d.0) {
            let i = &mut self.decos.get_mut(&id).unwrap().s.i;
            match e.msg {
                WM_MOUSEMOVE => {
                    i.mouse = (mx / s, my / s);
                    i.inside = true
                }
                WM_MOUSELEAVE => i.inside = false,
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    i.mouse = (mx / s, my / s);
                    i.inside = true;
                    i.pressed = true;
                    i.down = true;
                    i.dbl = e.msg == WM_LBUTTONDBLCLK
                }
                WM_LBUTTONUP => {
                    i.released = true;
                    i.down = false
                }
                _ => return,
            }
            return self.deco_frame(id);
        }
        let Some(n) = self.find(e.h) else { return };
        // ---- moving and resizing our own windows
        if let Some(g) = &self.grip {
            let c = cursor();
            match (e.msg, g) {
                (WM_MOUSEMOVE, Grip::Move(h, o)) => {
                    let (h, o) = (*h, *o);
                    if let Some(k) = self.find(h) {
                        let top = desk::wanted().unwrap_or_else(desk::work_area).top - (M * s) as i32;
                        let p = &mut self.panes[k].s;
                        p.x = c.0 - o.0;
                        p.y = (c.1 - o.1).max(top);
                        p.push();
                    }
                    return;
                }
                (WM_MOUSEMOVE, Grip::Size(h, ed, r0, c0)) => {
                    let (h, ed, r0, c0) = (*h, *ed, *r0, *c0);
                    let (dx, dy) = (c.0 - c0.0, c.1 - c0.1);
                    let least = self.find(h).and_then(|n| if let V::Sse(v) = &self.panes[n].v { Some(sse::Sse::size(&self.cx.th, v.info.min)) } else { None }).unwrap_or((560., 320.));
                    let min = ((least.0 + 2. * M) * s) as i32;
                    let minh = ((least.1 + 2. * M) * s) as i32;
                    let mut q = r0;
                    if ed & 1 != 0 { q.left = (q.left + dx).min(q.right - min) }
                    if ed & 2 != 0 { q.right = (q.right + dx).max(q.left + min) }
                    if ed & 4 != 0 { q.top = (q.top + dy).max(desk::wanted().unwrap_or_else(desk::work_area).top - (M * s) as i32).min(q.bottom - minh) }
                    if ed & 8 != 0 { q.bottom = (q.bottom + dy).max(q.top + minh) }
                    if let Some(k) = self.find(h) {
                        self.panes[k].s.place(q.left, q.top, q.right - q.left, q.bottom - q.top);
                        self.panes[k].s.dirty = true;
                    }
                    return;
                }
                (WM_LBUTTONUP, g) => {
                    let id = match g { Grip::Move(h, _) => { 
                        // drop at a screen edge to tile, as in Sequoia and later
                        let h = *h;
                        if let Some(t) = self.edge(c).filter(|_| self.find(h).map_or(false, |k| self.panes[k].v.sizes())) { self.tile(h, t) }
                        h
                    } Grip::Size(h, ..) => *h };
                    self.grip = None;
                    if let Some(k) = self.find(id) {
                        self.panes[k].s.i.down = false;
                        self.panes[k].s.i.released = true;
                        self.panes[k].s.dirty = true;
                    }
                    return;
                }
                _ => {}
            }
        }
        let p = &mut self.panes[n];
        let org = p.v.bounds(&self.cx).map_or((0., 0.), |b| (b.x, b.y));
        let pt = (mx / s + org.0, my / s + org.1);
        let (sw, sh) = p.s.size();
        let mut edge = 0u8;
        if p.v.window() {
            // which resize edge, if any, and whether we're over the soft shadow
            let (w, h) = (sw as f32 / s, sh as f32 / s);
            let q = r(M, M, w - 2. * M, h - 2. * M);
            if matches!(e.msg, WM_MOUSEMOVE | WM_LBUTTONDOWN) && !p.s.i.down {
                let near = q.inset(-6.).has(pt);
                if p.v.sizes() && near {
                    if pt.0 < q.x + 4. { edge |= 1 }
                    if pt.0 > q.right() - 4. { edge |= 2 }
                    if pt.1 < q.y + 3. { edge |= 4 }
                    if pt.1 > q.bottom() - 4. { edge |= 8 }
                }
                unsafe {
                    let c = match edge { 1 | 2 => IDC_SIZEWE, 4 | 8 => IDC_SIZENS, 5 | 10 => IDC_SIZENWSE, 6 | 9 => IDC_SIZENESW, _ => IDC_ARROW };
                    SetCursor(LoadCursorW(None, c).ok());
                    if !near {
                        // let the shadow pass clicks to whatever is underneath
                        let ex = GetWindowLongW(p.s.hwnd, GWL_EXSTYLE);
                        SetWindowLongW(p.s.hwnd, GWL_EXSTYLE, ex | WS_EX_TRANSPARENT.0 as i32);
                        self.ghosts.push(e.h);
                    }
                }
            }
        }
        let solid = p.s.alpha_at(mx as i32, my as i32);
        let i = &mut p.s.i;
        mods(i);
        let mut now = false; // events that must be seen by a frame of their own
        match e.msg {
            WM_MOUSEMOVE => {
                i.mouse = pt;
                i.inside = true
            }
            WM_MOUSELEAVE => i.inside = false,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if edge != 0 {
                    let q = RECT { left: p.s.x, top: p.s.y, right: p.s.x + sw, bottom: p.s.y + sh };
                    self.grip = Some(Grip::Size(e.h, edge, q, cursor()));
                    p.saved = None;
                    return;
                }
                // The soft shadow around a panel counts as outside it
                if p.v.popup() {
                    // pointing at windows takes every click
                    if solid < 200 && !matches!(p.v, V::Point(_)) {
                        return self.dismiss();
                    }
                }
                i.mouse = pt;
                i.inside = true;
                i.pressed = true;
                i.down = true;
                i.dbl = e.msg == WM_LBUTTONDBLCLK;
                now = true
            }
            WM_LBUTTONUP => {
                i.mouse = pt;
                i.released = true;
                i.down = false;
                now = true
            }
            WM_RBUTTONUP => {
                i.mouse = pt;
                i.inside = true;
                i.right = true;
                now = true
            }
            WM_MBUTTONUP => {
                i.mouse = pt;
                i.inside = true;
                i.middle = true;
                now = true
            }
            WM_CAPTURECHANGED => {
                if i.down {
                    i.down = false;
                }
            }
            WM_MOUSEWHEEL => i.wheel += ((e.w >> 16) as i16) as f32 / 120.,
            WM_CHAR => {
                if let Some(c) = char::from_u32(e.w as u32).filter(|c| !c.is_control()) {
                    i.text.push(c)
                }
                now = true
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let v = VIRTUAL_KEY(e.w as u16);
                let k = match v {
                    VK_UP => Key::Up,
                    VK_DOWN => Key::Down,
                    VK_LEFT => Key::Left,
                    VK_RIGHT => Key::Right,
                    VK_RETURN => Key::Enter,
                    VK_ESCAPE => Key::Esc,
                    VK_TAB => Key::Tab,
                    VK_BACK => Key::Back,
                    VK_DELETE => Key::Del,
                    VK_HOME => Key::Home,
                    VK_END => Key::End,
                    VK_PRIOR => Key::PgUp,
                    VK_NEXT => Key::PgDn,
                    v if (0x70..=0x7b).contains(&v.0) => Key::F((v.0 - 0x6f) as u8),
                    v if i.ctrl && !i.alt && ((b'0' as u16..=b'9' as u16).contains(&v.0) || (b'A' as u16..=b'Z' as u16).contains(&v.0)) => Key::Cmd((v.0 as u8 as char).to_ascii_lowercase()),
                    _ => return,
                };
                i.keys.push(k);
                now = true
            }
            WM_ACTIVATE => {
                i.focused = e.w & 0xffff != 0;
                // clicking another app closes Spotlight and friends
                // (activation can bounce once while the panel is first shown)
                // a question waits for its answer whatever happens around it
                if !i.focused && p.v.popup() && !matches!(p.v, V::Alert(_) | V::Stranger(_) | V::Crossing(_) | V::Choose(_)) && !p.dying && p.s.m.age > 0.3 {
                    // one panel took over from another
                    if self.find(e.l).is_some_and(|n| self.panes[n].v.popup() && !self.panes[n].dying) { return }
                    return self.dismiss();
                }
            }
            WM_CLOSE => return self.close(e.h),
            WM_PAINT => {
                if p.s.opaque {
                    p.s.blit()
                }
                return;
            }
            WM_SIZE => {}
            _ => return,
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
        // don't let a poll fight a slider that is being dragged
        let busy = self.panes.iter().any(|p| p.s.i.down && matches!(p.v, V::Control(_) | V::Settings(_)));
        match u {
            Upd::Using(u) => set!(using, u, V::Bar(_)),
            Upd::NoteApps(l) => {
                let l = l.into_iter().map(|(id, way)| {
                    let name = self.cx.sys.apps.iter().find(|a| a.key.eq_ignore_ascii_case(&id)).map(|a| a.name.clone()).unwrap_or_else(|| crate::sys::said_app(&id));
                    (id, name, way)
                }).collect::<Vec<_>>();
                let mut l: Vec<_> = l.into_iter().filter(|a| !a.1.is_empty()).collect();
                l.sort_by_key(|a| a.1.to_lowercase());
                set!(note_apps, l, V::Settings(_))
            }
            Upd::Host(h) => {
                self.cx.sys.host = h;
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
            Upd::Outputs(o) => set!(outputs, o, V::Settings(_) | V::Ears(_)),
            Upd::Battery(b) => set!(battery, b, V::Desktop(_) | V::Bar(_) | V::Panel(_) | V::Settings(_) | V::Notify(_)),
            Upd::Load(c, m) => {
                self.cx.sys.cpu = c;
                self.cx.sys.mem = m;
                for (h, v) in [(&mut self.cx.sys.cpu_hist, c), (&mut self.cx.sys.mem_hist, m)] {
                    h.push(v);
                    if h.len() > 60 {
                        h.remove(0);
                    }
                }
                let b = self.cx.sys.battery.map_or(-1, |b| b.0 as i64);
                let _ = self.plug.send(PMsg::Facts(crate::plugins::Facts { cpu: (c * 100.) as i64, mem: (m * 100.) as i64, battery: b }));
                self.dirty(|v| matches!(v, V::Notify(_) | V::Sysmon(_)))
            }
            Upd::Trash(t) => set!(trash, t, V::Dock(_) | V::Desktop(_)),
            Upd::Drives(d) => set!(drives, d, V::Finder(_) | V::Settings(_)),
            Upd::Line(l) => {
                self.cx.sys.line = l;
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Upd::Wifi(w) => {
                // networks, but none this PC knows: say so once, until it was connected again
                if let Some(w) = &w {
                    if !w.ssid.is_empty() { self.lone = false } else if w.on && self.cx.cfg.wifi_ask && !self.lone && !self.setup && self.cx.sys.wifi.as_ref().is_some_and(|o| o.on && o.ssid.is_empty()) && !w.nets.is_empty() && !w.nets.iter().any(|n| n.known) {
                        self.lone = true;
                        let mut t = notify::Toast::new("Wi-Fi", "Networks are available", "None of them is one you know. Choose one to join.").icon("wifi");
                        t.ask = Some(Cmd::Settings("Wi-Fi".into()));
                        t.words = ("Choose…".into(), "Not Now".into());
                        self.queue.push_back(t)
                    }
                }
                set!(wifi, w, V::Bar(_) | V::Panel(_) | V::Control(_) | V::Settings(_))
            }
            Upd::Online(o) => set!(online, o, V::Bar(_) | V::Panel(_) | V::Control(_) | V::Settings(_)),
            Upd::Bright(b) if !busy => set!(brightness, b, V::Control(_) | V::Settings(_)),
            Upd::Bright(_) => {}
            Upd::Bluetooth(b) => {
                if self.cx.sys.bluetooth != b { ears::look() }
                set!(bluetooth, b, V::Control(_) | V::Settings(_))
            }
            Upd::Gear(l) => {
                let playing = self.cx.sys.media.as_ref().is_some_and(|m| m.playing);
                if let Some(p) = l.iter().find_map(|g| g.pair) {
                    if let (Some(_), true) = (self.ear.now(p.worn, playing), self.cx.cfg.ear_pause) { self.exec(Cmd::PlayPause, 0) }
                } else { self.ear = Default::default() }
                set!(gear, l, V::Bar(_) | V::Ears(_) | V::Settings(_) | V::Island(_) | V::Control(_))
            }
            Upd::Media(m) => {
                *OTHER.lock().unwrap() = m.clone();
                // our own player comes first, unless it waits while another one plays
                let own = suite::music::NOW.lock().unwrap().clone();
                let m = match (own, m) { (Some(a), Some(b)) if !a.playing && b.playing => Some(b), (Some(a), _) => Some(a), (_, b) => b };
                let k = |m: &Option<Media>| m.as_ref().map(|m| (m.title.clone(), m.artist.clone(), m.playing, m.art.is_some()));
                if k(&m) != k(&self.cx.sys.media) {
                    self.cx.sys.media = m;
                    self.dirty(|v| matches!(v, V::Control(_) | V::Island(_)))
                } else if let (Some(a), Some(b)) = (&mut self.cx.sys.media, m) {
                    // players report their place roughly; small steps back and forth would make it stutter
                    if (a.at() - b.pos).abs() > 1.6 || a.len != b.len || a.seek != b.seek {
                        *a = b
                    }
                }
            }
            Upd::Procs(p) => {
                self.cx.sys.procs = p;
                self.dirty(|v| matches!(v, V::Sysmon(_)))
            }
            Upd::MenuUp(h) => {
                if self.setup || !self.cx.cfg.skin_menus || self.cx.th.stock {
                    return;
                }
                self.panes.retain(|p| !matches!(&p.v, V::Skin(s) if s.gone));
                if self.panes.iter().any(|p| matches!(&p.v, V::Skin(s) if s.owns(h))) {
                    return;
                }
                if let Some(k) = skin::Skin::take(h, self.cx.scale, self.cx.th.fam) {
                    if !self.panes.iter().any(|p| matches!(p.v, V::Skin(_))) {
                        self.capture_screen(None)
                    }
                    self.panel(V::Skin(k));
                    let n = self.panes.len() - 1;
                    self.frame(n)
                }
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
                crate::plugins::Effect::Notify(app, title, body) => {
                    let id = 0xF000_0000 + self.local.len() as u32;
                    self.local.insert(0, Note { id, app: app.clone(), title: title.clone(), body: body.clone(), time: chrono::Local::now().format("%-I:%M %p").to_string() });
                    self.local.truncate(20);
                    if !crate::ways::hushed(&self.cx.cfg, &app) && !(self.full && self.cx.cfg.game_quiet) && !self.setup {
                        self.panes.retain(|p| !matches!(p.v, V::Toast(_)));
                        self.panel(V::Toast(notify::Toast::new(&app, &title, &body)));
                    }
                }
                crate::plugins::Effect::Open(u) => drop(self.work.send(Cmd::Uri(u))),
                crate::plugins::Effect::Copy(t) => shellio::set_clip_text(&t),
            },
            Upd::ModFile(p) => {
                let (t, b) = match crate::mods::install(std::path::Path::new(&p), &crate::mods::dir()) {
                    Ok(i) => (format!("“{}” was added", i.name), "Turn it on in the list when you're ready.".to_string()),
                    Err(e) => ("That mod couldn't be added".into(), e),
                };
                self.reload_mods();
                self.popup(Popup::Alert(t, b, "OK".into(), Box::new(Cmd::Dismiss)))
            }
            Upd::PlugFile(p) => {
                let r = crate::plugins::install(std::path::Path::new(&p), &crate::plugins::dir());
                self.update(Upd::PlugDone(r.map(|i| i.name)))
            }
            Upd::Up(f) => {
                let was = self.cx.sys.update.clone();
                f(&mut self.cx.sys.update);
                let u = self.cx.sys.update.clone();
                self.dirty(|v| matches!(v, V::Settings(_) | V::Boot(_)));
                if u.windows_busy && !was.windows_busy {
                    self.begin_boot(boot::Boot::update())
                }
                if was.windows_busy && !u.windows_busy {
                    self.end_boot();
                    match &u.win {
                        UpState::Failed(e) => self.popup(Popup::Alert("Windows updates didn't finish".into(), e.clone(), "OK".into(), Box::new(Cmd::Dismiss))),
                        _ if u.reboot => self.popup(Popup::Alert("Restart to finish installing updates?".into(), "Save your work first. You can also restart later.".into(), "Restart".into(), Box::new(Cmd::Restart))),
                        _ => self.popup(Popup::Alert("Windows updates are installed".into(), "Your PC is up to date.".into(), "OK".into(), Box::new(Cmd::Dismiss))),
                    }
                }
                if let (UpState::Working, UpState::Failed(e)) = (&was.state, &u.state) {
                    self.end_boot();
                    self.popup(Popup::Alert("SimpleOS wasn't updated".into(), e.clone(), "OK".into(), Box::new(Cmd::Dismiss)))
                }
            }
            Upd::Restart => {
                // the guard sees the shell gone with the desktop still ours, and starts the new version
                self.cfg.save();
                std::process::exit(AGAIN)
            }
            Upd::Shield(f) => {
                f(&mut self.cx.sys.shield);
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Upd::Toast(t) => self.queue.push_back(t),
            Upd::Pop(p) => self.popup(p),
            Upd::Do(c) => self.exec(c, 0),
            Upd::Tell(t, b) => self.popup(Popup::Alert(t, b, "OK".into(), Box::new(Cmd::Dismiss))),
            Upd::Tray(t) => set!(tray, t, V::Bar(_) | V::Panel(_)),
            Upd::Perf(f) => {
                f(&mut self.cx.sys.perf);
                if self.cx.cfg.lite_auto && self.cx.sys.perf.read {
                    self.cx.cfg.lite = self.cx.sys.perf.low.is_some()
                }
                self.dirty(|v| matches!(v, V::Settings(_) | V::Setup(_)))
            }
            Upd::Wayfarer(f) => {
                f(&mut self.cx.sys.wayfarer);
                self.dirty(|v| matches!(v, V::Settings(_) | V::Setup(_)))
            }
            Upd::WayfarerDone(ok) => {
                let w = self.cx.sys.wayfarer.clone();
                if let (true, Some(p)) = (ok, w.path) {
                    // takes Edge's place in the Dock; Edge itself stays installed
                    let pins = &mut self.cx.cfg.dock_pins;
                    pins.retain(|x| x.name != "Wayfarer");
                    let at = pins.iter().position(|x| x.name.eq_ignore_ascii_case("microsoft edge"));
                    pins.retain(|x| !x.name.eq_ignore_ascii_case("microsoft edge"));
                    let pin = Pin { key: p.to_lowercase(), name: "Wayfarer".into(), path: p };
                    let at = at.unwrap_or(0).min(pins.len());
                    pins.insert(at, pin);
                    self.panes.retain(|p| !matches!(p.v, V::Toast(_)));
                    let mut t = notify::Toast::new("Wayfarer", "Wayfarer is ready", "It's in your Dock, taskbar or menu.");
                    t.icon = "compass".into();
                    self.panel(V::Toast(t));
                } else if !ok {
                    self.popup(Popup::Alert("Wayfarer wasn't installed".into(), w.error, "OK".into(), Box::new(Cmd::Dismiss)))
                }
            }
            Upd::PlugDone(r) => {
                let _ = self.plug.send(PMsg::Enable(self.cx.cfg.plugins.clone(), true));
                let (t, b) = match r {
                    Ok(n) => (format!("“{n}” was added"), "Turn it on in the list when you're ready.".to_string()),
                    Err(e) => ("That plugin couldn't be added".into(), e),
                };
                self.popup(Popup::Alert(t, b, "OK".into(), Box::new(Cmd::Dismiss)))
            }
            Upd::Notes(n) => {
                set!(notes_ok, n.is_some(), V::Notify(_) | V::Settings(_));
                // they always collect; whom a Focus lets through is heard, since Windows itself keeps quiet meanwhile
                let mut v = self.local.clone();
                v.extend(n.unwrap_or_default());
                if self.cx.cfg.focus && !self.setup && !self.full {
                    let new: Vec<Note> = v.iter().filter(|n| n.id < 0xF000_0000 && !self.cx.sys.notes.iter().any(|o| o.id == n.id) && !crate::ways::hushed(&self.cx.cfg, &n.app)).cloned().collect();
                    for n in new.into_iter().take(3) { self.queue.push_back(notify::Toast::new(&n.app, &n.title, &n.body).icon("bell")) }
                }
                set!(notes, v, V::Notify(_))
            }
            Upd::Apps(a) => {
                let mut l: Vec<(String, String)> = a.iter().map(|a| (a.key.clone(), a.name.clone())).collect();
                l.sort_by_key(|x| x.1.to_lowercase());
                self.cx.sys.known = l;
                self.cx.sys.apps = a;
                if !self.cx.cfg.pins_seeded {
                    self.seed()
                }
                // a freshly installed program is pinned by its file until Windows lists it properly
                for p in self.cx.cfg.dock_pins.iter_mut().filter(|p| p.key.ends_with(".exe")) {
                    if let Some(a) = self.cx.sys.apps.iter().find(|a| !a.exe.is_empty() && a.exe == p.key) {
                        *p = Pin { name: p.name.clone(), ..a.pin() }
                    }
                }
                self.dirty(|_| true)
            }
            Upd::Wins { windows, active, app, menu, full, decos } => {
                sink();
                self.cx.sys.windows = windows;
                self.cx.sys.covered = self.cx.sys.windows.iter().any(|w| watch::fills(HWND(w.id as *mut _)));
                {
                    let (bar, w) = ((self.cx.th.bar_h * self.cx.scale) as i32, self.px.0);
                    let was = std::mem::replace(&mut self.cx.sys.under_bar, self.cx.sys.windows.iter().any(|x| !x.min && x.rect.1 < bar - 1 && x.rect.3 > 0 && x.rect.0 < w - 8 && x.rect.2 > 8));
                    let wins = self.cx.sys.windows.clone();
                    for p in self.panes.iter_mut().filter(|p| p.mon != self.home) {
                        let (m, bar) = (p.mon, (self.cx.th.bar_h * p.mon.s) as i32);
                        let here = |x: &&Win| !x.min && x.rect.0 < m.x + m.w - 8 && x.rect.2 > m.x + 8 && x.rect.1 < m.y + bar - 1 && x.rect.3 > m.y;
                        if let V::Bar(b) = &mut p.v { let o = Some((wins.iter().any(|x| here(&x)), wins.iter().filter(here).any(|x| watch::covers_monitor(hw(x.id))))); if b.over != o { b.over = o; p.s.dirty = true } }
                    }
                    if was != self.cx.sys.under_bar { self.dirty(|v| matches!(v, V::Bar(_))) }
                }
                self.cx.sys.active = active;
                self.cx.sys.active_app = app;
                self.cx.sys.active_menu = menu;
                let ids: Vec<isize> = self.cx.sys.windows.iter().map(|w| w.id).collect();
                self.minis.retain(|k, _| ids.contains(k));
                // a menu of the bar that came down has the keyboard, and the app still fills the screen
                let full = (full || self.reach && self.cx.sys.covered && self.popup_open()) && self.cx.cfg.pause_in_games;
                if full != self.full {
                    self.full = full;
                    let c = &self.cx.cfg;
                    let game = full && !unsafe {
                        let mut pid = 0;
                        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
                        perf::watching(&apps::exe_of(pid).unwrap_or_default())
                    };
                    self.cx.sys.perf.gaming = game;
                    if game && c.game_mode {
                        perf::start(unsafe { GetForegroundWindow() }.0 as isize, c.game_priority, c.game_power, c.game_wifi)
                    } else {
                        std::thread::spawn(perf::stop);
                    }
                    watch::GAME.store(full, Relaxed);
                    self.reach = false;
                    for p in &mut self.panes { if let V::Bar(b) = &mut p.v { b.drop = None; (p.s.m.shift.1, p.s.m.ghost) = (0., 0.) } }
                    if full && self.cx.cfg.bar_touch { watch::reach(self.home.x, self.home.y, self.home.w, (self.cx.th.bar_h * self.home.s) as i32) }
                    shield::CALM.store(full, Relaxed);
                    if full {
                        self.dismiss();
                        for p in &mut self.panes {
                            if p.mon == self.home && matches!(p.v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_) | V::Stage(_)) {
                                p.s.hide()
                            }
                        }
                    }
                }
                self.below_bar(&decos);
                self.set_decos(decos);
                self.desks_saw();
                self.opened();
                self.windows_changed();
                self.dirty(|v| matches!(v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_) | V::Stage(_)))
            }
            Upd::Voices(l) if !busy => self.voices(l),
            Upd::Voices(_) => {}
            Upd::Shot(p, img) => self.shot_saved(p, img),
            Upd::Reel(r) => self.reel_done(r),
            Upd::ShotGo(n) => self.shot_go(n),
            Upd::Handed(p, k) => if !k.is_empty() { self.exec(Cmd::ChooseWith(p, format!("own:{k}"), false), 0) } else if crate::images::ours(&p) { self.exec(Cmd::Open(p), 0) } else { self.exec(Cmd::OpenWith(p), 0) },
            Upd::Beneath(0, b) => {
                self.under = b;
                self.dirty(|v| matches!(v, V::Dock(_)))
            }
            // what is under an open panel, as it is right now
            Upd::Beneath(_, b) => if let Some(b) = b.filter(|_| self.popup_open()) {
                // black where the photograph has colors, right after it opened: that is a window that wasn't drawn yet
                let s = self.cx.scale;
                let q = self.panes.iter().rev().find(|p| p.v.popup() && !p.dying).filter(|_| self.cap_at.elapsed().as_secs() < 2).and_then(|p| p.v.bounds(&self.cx));
// one window of several is enough to spoil it, so it is looked at piece by piece
                let dark = q.is_some_and(|q| {
                    let Some(c) = self.cap.as_ref() else { return false };
                    let (w, h) = (q.w * s / 10., q.h * s / 10.);
                    let n = (0..100).filter(|i| { let (x, y) = (q.x * s + (i % 10) as f32 * w, q.y * s + (i / 10) as f32 * h); b.luma(x, y, w, h) < 0.03 && c.luma(x, y, w, h) > 0.12 }).count();
                    n > 8
                });
                if !dark { self.cap = Some(b); self.dirty(|v| v.popup()) }
            },
            Upd::Sheet(id) => if let Some(p) = self.panes.iter().find(|p| p.s.hwnd.0 as isize == id) { p.s.sheet() } else if let Some(d) = self.decos.values().find(|d| d.s.hwnd.0 as isize == id) { d.s.sheet() },
            Upd::Drive(v) => set!(drive, v, V::Settings(_)),
            Upd::DriveAsks(a, b) => {
                let mut t = notify::Toast::new("Simple Drive", &format!("{a} of your {b} files are gone"), "Nothing was deleted anywhere yet. Did you mean to delete them?").icon("cloud-off");
                (t.ask, t.no) = (Some(Cmd::App("drive".into(), "back".into())), Some(Cmd::Settings("Simple Drive".into())));
                t.words = ("Bring Them Back".into(), "Look First".into());
                self.queue.push_back(t)
            }
            Upd::Screens(v) => set!(screens, v, V::Settings(_)),
            Upd::Grabbed(id) => {
                self.drag_begin(id);
                let l = self.decos.get(&id).map(|d| d.s.hwnd.0 as isize).into_iter().collect();
                let k = self.cx.scale;
                let round = if self.decos.contains_key(&id) { self.cx.th.win_r } else if self.cx.th.fam == Fam::Win7 || self.cx.th.fam == Fam::Win10 { 0. } else { 8. };
                if !self.full {
                    wobble::begin(id, l, k, 0, round * k)
                }
            }
            Upd::Deco(id, q) => match q {
                Some(q) => {
                    if let Some(p) = self.decos.get_mut(&id) {
                        let same = q.2 - q.0 == p.d.r.2 - p.d.r.0 && q.3 - q.1 == p.d.r.3 - p.d.r.1;
                        p.d.r = q;
                        if same && !p.s.dirty {
                            p.s.x = q.0;
                            p.s.y = q.1;
                            p.s.push()
                        } else {
                            p.s.dirty = true
                        }
                    }
                    self.crown(id)
                }
                None => {
                    self.decos.remove(&id);
                }
            },
            Upd::Hot(h) => self.hot(h),
            Upd::Wall(k, p) => {
                if k == self.wall_key {
                    let p = Arc::new(p);
                    self.cx.wall = Backdrop::new(&p, 0., 0., self.cx.th.blur * self.cx.scale);
                    self.cx.picture = Some(p.clone());
                    self.wall = Some(p);
                    self.dirty(|_| true)
                }
            }
            Upd::Theme(p) => self.open_theme(&p),
            Upd::Step(n) => self.go_on(n),
            Upd::Kinds(l, end) => {
                (self.cx.sys.kinds, self.cx.sys.weighed) = (l, end);
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Upd::Starts(l) => {
                self.cx.sys.starts = l;
                self.dirty(|v| matches!(v, V::Settings(_)))
            }
            Upd::Restored(r) => match r {
                Ok(c) => {
                    self.cx.cfg = *c;
                    self.reload_mods();
                    self.exec(Cmd::Show(Popup::Alert("Welcome back".into(), "Your settings, themes, icons and mods are as they were in the backup.".into(), "OK".into(), Box::new(Cmd::Dismiss))), 0)
                }
                Err(e) => self.exec(Cmd::Show(Popup::Alert("This backup can't be used".into(), e, "OK".into(), Box::new(Cmd::Dismiss))), 0),
            },
            Upd::Facts(f) => self.what_known(*f),
            Upd::Packing(p) => self.pack_window(*p),
            Upd::Asked(w) => self.asked(w),
            Upd::AskMany(d) => self.ask_many(d),
            Upd::AskFront(d) => self.ask_front(d),
            Upd::AskDone(h) => if h != 0 { self.focus(h) },
            Upd::Tint(id, c) => if let Some(p) = self.decos.get_mut(&id) { if p.tint != Some(c) { p.tint = Some(c); p.s.dirty = true } },
            Upd::Reach => if self.full && self.cx.cfg.bar_touch && !self.reach && !self.setup {
                self.reach = true;
                let home = self.home;
                for p in self.panes.iter_mut().filter(|p| p.mon == home) { if let V::Bar(b) = &mut p.v { (b.drop, b.gone, b.up, b.near) = (Some(1.), false, true, true); p.s.dirty = true; p.last = Instant::now() } }
            },
            Upd::Unpacked(u) => self.unpacked(u.0, u.1, u.2),
            Upd::Sender(n) => self.letter(n),
            Upd::Mended => self.diagnose(crate::diag::Stage::Tried),
            Upd::Fonts => {
                use_fonts(&self.cx.cfg);
                self.dirty(|_| true)
            }
            Upd::Pic(t, r) => self.pictured(t, r),
            Upd::Pics(l) => self.pictured_many(l),
            Upd::Picked(p) => {
                let v = &mut self.cx.cfg.photos;
                v.retain(|x| *x != p);
                v.insert(0, p.clone());
                v.truncate(12);
                self.cx.cfg.set_wall(Some(p));
                self.cx.cfg.live = None
            }
        }
    }
    fn hot(&mut self, h: Hot) {
        match h {
            Hot::Quit => self.exec(Cmd::QuitFront, 0),
            Hot::Launcher => {
                let p = self.winkey();
                self.popup(p)
            }
            Hot::Start => {
                if !self.panes.iter().any(|p| matches!(p.v, V::Launch(_) | V::Spot(_)) && !p.dying) {
                    let p = self.winkey();
                    self.popup(p)
                }
            }
            Hot::Spotlight => self.popup(Popup::Spotlight),
            Hot::Mission => self.popup(Popup::MissionControl),
            Hot::SysMon => self.exec(Cmd::SysMon, 0),
            Hot::Combo(c) => {
                let act = self.cx.sys.active;
                match c {
                    Combo::Control => self.popup(Popup::Control),
                    Combo::Notes => self.popup(Popup::Notifications),
                    Combo::Search => self.popup(Popup::Spotlight),
                    Combo::Files => self.exec(Cmd::Finder("".into()), 0),
                    Combo::Settings => self.exec(Cmd::Settings("".into()), 0),
                    Combo::Desktop => {
                        // the same keys bring everything back
                        if self.cx.sys.windows.iter().any(|w| !w.min) { self.exec(Cmd::MinimizeAll, 0) } else { self.exec(Cmd::ShowAll, 0) }
                    }
                    Combo::Power => {
                        let th = &self.cx.th;
                        let m = vec![Item::new("System Monitor", Cmd::SysMon), Item::new(th.app_name("settings"), Cmd::Settings("".into())), Item::new(th.app_name("finder"), Cmd::Finder("".into())), Item::new("Performance", Cmd::Settings("Performance".into())), Item::sep(), Item::sub("Power", menubar::power_items()), Item::sep(), Item::new("Run Diagnostics…", Cmd::Diagnose), Item::new("Quit SimpleOS", Cmd::Show(menubar::quit_question()))];
                        let up = th.panel_h > 0. && !self.cx.panel_top();
                        let y = if up { self.cx.panel_y() - 2. } else if th.panel_h > 0. { self.cx.panel_y() + th.panel_h } else { th.bar_h };
                        self.popup(Popup::Menu("panel".into(), m, (8. * self.cx.scale, y * self.cx.scale, up)))
                    }
                    Combo::Snap(_) if act == 0 => {}
                    Combo::Snap(k) => self.arrow(act, k),
                    Combo::Clips => self.popup(Popup::Clips),
                    Combo::Shot => self.shot(""),
                    Combo::What => self.exec(Cmd::App("what-here".into(), String::new()), 0),
                    Combo::Ribbon => self.exec(Cmd::App("ribbon".into(), String::new()), 0),
                    Combo::Zoom(by) => zoom::step(by as i32),
                    Combo::Desk(by) => self.desk_step(by as i32),
                    Combo::DeskNew => { self.desk_add(); let n = self.desks.list.len() - 1; self.desk_go(n) }
                    Combo::DeskShut => { let n = self.desks.at; self.desk_drop(n) }
                }
            }
            Hot::Recipe(k) => if let Some(r) = self.cx.cfg.recipes.iter().find(|r| r.key == Some(k)).map(|r| r.id) { self.recipe(&r.to_string()) },
            Hot::Volume(d) => {
                let s = &mut self.cx.sys;
                if d == 0 {
                    s.muted = !s.muted;
                    let m = s.muted;
                    let _ = self.work.send(Cmd::Mute(m));
                } else {
                    s.volume = (s.volume + d as f32 * 0.02).clamp(0., 1.);
                    if s.muted && d > 0 {
                        s.muted = false;
                        let _ = self.work.send(Cmd::Mute(false));
                    }
                    let _ = self.work.send(Cmd::Volume(self.cx.sys.volume));
                }
                match self.panes.iter_mut().find(|p| matches!(p.v, V::Hud(_)) && !p.dying) {
                    Some(p) => {
                        if let V::Hud(h) = &mut p.v {
                            h.t = 0.
                        }
                        p.s.dirty = true
                    }
                    None => drop(self.panel(V::Hud(Default::default()))),
                }
                self.dirty(|v| matches!(v, V::Bar(_) | V::Panel(_)))
            }
            Hot::Switch(back) => {
                if let Some(p) = self.panes.iter_mut().find(|p| matches!(p.v, V::Switch(_)) && !p.dying) {
                    if let V::Switch(s) = &mut p.v {
                        s.step(back)
                    }
                    p.s.dirty = true
                } else if !self.cx.sys.windows.is_empty() {
                    self.capture_screen(None);
                    self.dismiss();
                    let v = V::Switch(switcher::Switcher::open(&self.cx, back));
                    self.panel(v);
                }
            }
            Hot::SwitchEnd => {
                let t = self.panes.iter().find_map(|p| match &p.v {
                    V::Switch(s) if !p.dying => s.list.get(s.sel).map(|w| w.id),
                    _ => None,
                });
                self.dismiss();
                if let Some(id) = t {
                    self.activate(id)
                }
            }
            Hot::Key(k) => {
                if k == Key::Esc && !self.panes.iter().any(|p| matches!(p.v, V::Menu(_)) && !p.dying) {
                    return self.dismiss();
                }
                if let Some(n) = self.panes.iter().position(|p| matches!(p.v, V::Menu(_)) && !p.dying) {
                    self.panes[n].s.i.keys.push(k);
                    self.frame(n)
                }
            }
        }
    }
    /// First run: fill the Dock with familiar apps that are actually installed.
    fn seed(&mut self) {
        let want = ["microsoft edge", "google chrome", "firefox", "brave", "isender", "outlook (new)", "outlook", "mail", "calendar", "photos", "spotify", "discord", "steam", "visual studio code", "terminal", "notepad"];
        for w in want {
            if let Some(a) = self.cx.sys.apps.iter().find(|a| a.name.to_lowercase() == w) {
                if self.cx.cfg.dock_pins.len() < 13 && !self.cx.cfg.dock_pins.iter().any(|p| p.key == a.key) {
                    self.cx.cfg.dock_pins.push(a.pin())
                }
            }
        }
        self.cx.cfg.pins_seeded = !self.cx.sys.apps.is_empty();
    }
    fn geometry(&mut self) {
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let s = unsafe { GetDpiForSystem() } as f32 / 96.;
        let (w, h, s) = std::env::var_os("SS_SCREENS").and_then(|_| screens().first().map(|m| (m.w, m.h, m.s))).unwrap_or((w, h, s));
        let was = std::mem::replace(&mut self.home, Mon { x: 0, y: 0, w, h, s });
        self.enter(self.home);
        // what was on other screens is made anew, as those may be gone
        self.panes.retain(|p| p.mon == was);
        for p in &mut self.panes { p.mon = self.home }
        self.cx.sys.host.screen = format!("{w} × {h}");
        for p in &mut self.panes {
            p.s.c.s = s
        }
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let _ = SetWindowPos(self.catcher, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE);
        }
        if self.panes.iter().any(|p| matches!(p.v, V::Bar(_))) { self.other_bars() }
        self.wall_key.clear();
        self.wallpaper();
        self.reserve();
        self.dirty(|_| true)
    }
    fn dock_over(&self) -> bool { self.cx.cfg.dock_over && self.cx.th.liquid && self.cx.th.fam == Fam::Mac && !self.cx.cfg.lite }
    /// The room windows open in: all that is free, and clear of the Dock even where larger ones may go under it.
    fn clear_area(&self) -> RECT {
        let mut a = desk::work_area();
        if self.dock_over() {
            let d = (dock::Dock::reserve(&self.cx) * self.cx.scale) as i32;
            match self.cx.cfg.dock_pos { DockPos::Bottom => a.bottom -= d, DockPos::Left => a.left += d, DockPos::Right => a.right -= d }
        }
        a
    }
    /// Keeps maximised windows clear of the menu bar and Dock.
    fn reserve(&self) {
        if self.peek || self.setup {
            return;
        }
        if self.cx.th.stock {
            return desk::keep(None);
        }
        let (w, h) = self.px;
        let s = self.cx.scale;
        // the Dock is glass: what fills the screen goes on under it
        let d = if self.dock_over() { 0 } else { (dock::Dock::reserve(&self.cx) * s) as i32 };
        // so is a bar that makes way
        let b = if self.cx.cfg.bar_hide > 0 { 0 } else { (self.cx.th.bar_h * s) as i32 };
        let mut q = RECT { left: 0, top: b, right: w, bottom: h };
        if self.staging() {
            let d = (stage::W * s) as i32;
            if stage::right(&self.cx) { q.right -= d } else { q.left += d }
        }
        if let Some(m) = self.cx.mods.bar {
            let d = (m.size * s) as i32;
            match m.edge {
                crate::mods::Edge::Bottom => q.bottom -= d,
                crate::mods::Edge::Top => q.top += d,
                crate::mods::Edge::Left => q.left += d,
                crate::mods::Edge::Right => q.right -= d,
            }
            return desk::keep(Some(q));
        }
        if self.cx.th.fam.panel() && self.cx.cfg.panel_pos == crate::config::PanelPos::Top {
            q.top += d;
            return desk::keep(Some(q));
        }
        match if self.cx.th.fam == Fam::Mac { self.cx.cfg.dock_pos } else { DockPos::Bottom } {
            DockPos::Bottom => q.bottom -= d,
            DockPos::Left => q.left += d,
            DockPos::Right => q.right -= d,
        }
        // announcing a new work area waits on every open program, so never do it from here
        desk::keep(Some(q))
    }
    fn wallpaper(&mut self) {
        let live = self.cx.cfg.live.as_deref().and_then(live::what).filter(|_| !self.cx.cfg.lite && self.cx.cfg.mod_wallpaper.is_none());
        let key = if self.cx.th.stock { "stock".to_string() } else if let Some(n) = live { match n { live::What::Scene(n) => format!("live|{n}"), _ => self.cx.cfg.live.clone().unwrap_or_default() } } else { wall_id(&self.cx.cfg, self.cx.th.dark) };
        if key == self.wall_key {
            return;
        }
        self.wall_key = key.clone();
        // which picture was asked for last: one that comes too late is dropped
        static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = LAST.fetch_add(1, Relaxed) + 1;
        let (w, h) = (self.px.0 as u32, self.px.1 as u32);
        let tx = self.tx.clone();
        let lock = self.cx.cfg.lock_image && !self.cx.th.stock;
        std::thread::spawn(move || {
            if let Some(n) = key.strip_prefix("live|").and_then(|n| n.parse().ok()) {
                // the still the moving picture starts from: behind it, and in the glass above it
                let f = dir().join(format!("live-{n}-{w}x{h}.png"));
                let p = std::fs::read(&f).ok().and_then(|b| decode(&b, 20000)).unwrap_or_else(|| {
                    let p = crate::live::still(n, 21., w, h);
                    let _ = p.save_png(&f);
                    p
                });
                desk::set_wallpaper(&f.to_string_lossy());
                return tx.send(Upd::Wall(key, p));
            }
            if key.starts_with("film:") {
                let Some(p) = crate::film::picture(&key, w, h) else { return };
                if let Some(f) = crate::film::still(&key) {
                    desk::set_wallpaper(&f.to_string_lossy())
                }
                return tx.send(Upd::Wall(key, p));
            }
            if key == "stock" {
                // Windows' own picture, for the glass in our windows
                if let Some(img) = std::fs::read(desk::wallpaper_path()).ok().and_then(|b| decode(&b, 4096)) {
                    let mut c = Canvas::new(w, h, 1.);
                    c.cover(&img, r(0., 0., w as f32, h as f32), 0.);
                    tx.send(Upd::Wall(key, c.px));
                }
                return;
            }
            let built = crate::wallpaper::built_in(&key, false);
            if let Some((l, d)) = built {
                let hue = key.split_once('~').map_or("", |k| k.1);
                let f = dir().join(format!("scene-{l}{}{hue}-{}-{w}x{h}.png", if hue.is_empty() { "" } else { "~" }, if d { "dark" } else { "light" }));
                if !hue.is_empty() && !f.exists() {
                    // a color that changes: what is seen first, then the file for Windows, and only if it's still wanted
                    static FILE: Mutex<()> = Mutex::new(());
                    let p = crate::wallpaper::draw(&format!("{l}~{hue}"), d, w, h);
                    if LAST.load(Relaxed) != n { return }
                    tx.send(Upd::Wall(key.clone(), p.clone()));
                    std::thread::sleep(Duration::from_millis(350));
                    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
                    if LAST.load(Relaxed) != n { return }
                    for o in std::fs::read_dir(dir()).into_iter().flatten().flatten() { if o.file_name().to_string_lossy().starts_with(&format!("scene-{l}~")) { let _ = std::fs::remove_file(o.path()); } }
                    let _ = p.save_png(&f);
                    return desk::set_wallpaper(&f.to_string_lossy())
                }
                let p = match std::fs::read(&f).ok().and_then(|b| decode(&b, 20000)) {
                    Some(p) => p,
                    None => {
                        let p = crate::wallpaper::draw(l, d, w, h);
                        let _ = p.save_png(&f);
                        p
                    }
                };
                desk::set_wallpaper(&f.to_string_lossy());
                tx.send(Upd::Wall(key, p));
            } else if let Some((mode, path)) = key.split_once('|').filter(|k| k.0.starts_with("heic-")) {
                // Windows can't show HEIC itself, so it gets a PNG copy
                let Some(img) = std::fs::read(path).ok().and_then(|b| crate::heic::load(&b, mode == "heic-dark")) else { return };
                let img = shrink(img, w.max(h).max(1920) * 2);
                let h_ = path.bytes().chain(mode.bytes()).fold(5381u32, |a, b| a.wrapping_mul(33) ^ b as u32);
                let f = dir().join(format!("custom-{h_:08x}.png"));
                let _ = img.save_png(&f);
                desk::set_wallpaper(&f.to_string_lossy());
                let mut c = Canvas::new(w, h, 1.);
                c.cover(&img, r(0., 0., w as f32, h as f32), 0.);
                tx.send(Upd::Wall(key, c.px));
            } else if let Some(img) = std::fs::read(&key).ok().and_then(|b| decode(&b, 4096)) {
                desk::set_wallpaper(&key);
                let mut c = Canvas::new(w, h, 1.);
                c.cover(&img, r(0., 0., w as f32, h as f32), 0.);
                tx.send(Upd::Wall(key, c.px));
            }
            if lock {
                shellio::com();
                let _ = update::lock_image(Some(desk::wallpaper_path()));
            }
        });
    }
    fn apply(&mut self) {
        if self.cx.cfg == self.cfg {
            return;
        }
        // a Focus changes the look and the silence while it is on
        if (self.cx.cfg.focus, &self.cx.cfg.focus_name) != (self.cfg.focus, &self.cfg.focus_name) {
            let c = &mut self.cx.cfg;
            if c.focuses.is_empty() { c.focuses = crate::ways::first() }
            if c.focus && crate::ways::now(c).is_none() { c.focus_name = c.focuses[0].name.clone() }
            if !c.focus { (c.focus_name, c.focus_own) = Default::default() }
            crate::ways::settle(c)
        }
        // the old look stays in sight and dissolves while everything changes under it
        let next = Theme::new(&self.cx.cfg);
        if (next.dark != self.cx.th.dark || self.cx.cfg.look != self.cfg.look) && !self.full && !self.setup && !self.cx.cfg.calm() && self.cfg.setup_done { shift::begin() }
        let old = std::mem::replace(&mut self.cfg, self.cx.cfg.clone());
        let c = self.cfg.clone();
        self.cx.icons.wear(&c);
        if c.font != old.font || c.emoji_font != old.emoji_font || c.look != old.look {
            use_fonts(&c)
        }
        if c.awake != old.awake {
            self.hold()
        }
        if c.sound_system != old.sound_system {
            self.noises()
        }
        let (was, blur, fam) = (self.cx.th.dark, self.cx.th.blur, self.cx.th.fam);
        self.cx.th = Theme::new(&c);
        if self.cx.th.fam != fam {
            self.dress();
            // Settings is a different shape in each system
            let (w, h) = settings::Settings::size(&self.cx.th);
            let k = self.cx.scale;
            for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Settings(_))) {
                let (dw, dh) = (((w + 2. * M) * k) as i32, ((h + 2. * M) * k) as i32);
                let (ow, oh) = p.s.size();
                p.s.place((p.s.x + (ow - dw) / 2).max(-(M * k) as i32), (p.s.y + (oh - dh) / 2).max(-(M * k) as i32), dw, dh)
            }
            self.layout()
        } else if c.own_desktop != old.own_desktop || c.bar_all != old.bar_all || c.bar_hide != old.bar_hide || c.finder_bar != old.finder_bar || (c.panel_pos, c.panel_at) != (old.panel_pos, old.panel_at) || island::Island::on(&c) != island::Island::on(&old) {
            self.layout()
        }
        if self.setup && self.cx.th.dark != was {
            self.paint_covers()
        }
        if c.mods != old.mods || self.cx.th.dark != was {
            self.reload_mods()
        }
        if c.plugins != old.plugins {
            let _ = self.plug.send(PMsg::Enable(c.plugins.clone(), false));
        }
        if c.live.is_some() && old.live != c.live {
            self.cx.cfg.own_desktop = true
        }
        if self.cx.th.look != old.look && (self.cx.th.cin || self.cx.th.mate || matches!(old.look, Look::Budgie | Look::Cinnamon | Look::Mate | Look::Plasma) || self.cx.th.stock || old.look == Look::Default) && self.cx.th.fam == fam {
            // same bones, different shape
            self.dress();
            self.layout()
        }
        if self.cx.th.stock != (old.look == Look::Default) {
            self.swap_stock()
        }
        if old.stage && !self.staging() {
            self.stage_end()
        } else if self.staging() && !old.stage {
            self.windows_changed()
        }
        self.takeover();
        self.guard_settings();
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
        self.reserve();
        if c.hide_desktop_icons != old.hide_desktop_icons {
            desk::desktop_icons(!c.hide_desktop_icons && !c.own_desktop)
        }
        if c.launch_at_login != old.launch_at_login {
            desk::autostart(c.launch_at_login)
        }
        if !c.mac_titlebars || self.cx.th.stock {
            self.decos.clear()
        }
        for d in self.decos.values_mut() {
            d.s.dirty = true
        }
        self.save_at = Some(Instant::now() + Duration::from_millis(600));
        self.dirty(|_| true)
    }
    /// Brings everything that stands in for a part of Windows in line with the settings.
    fn takeover(&self) {
        let c = &self.cx.cfg;
        let on = !self.cx.th.stock && !self.peek;
        if on && c.own_tray {
            tray::start(self.tx.clone())
        } else if !on || !c.own_tray {
            std::thread::spawn(tray::stop);
        }
        if on && c.close_explorer && !self.setup {
            // nothing should flash up while it goes
            std::thread::spawn(desk::close_explorer);
        } else {
            std::thread::spawn(desk::open_explorer);
        }
        watch::CTRLQ.store(c.ctrl_q && on, Relaxed);
        watch::COMBOS.store(c.win_keys && on, Relaxed);
        watch::OSD.store(c.own_osd && on, Relaxed);
        if on { let own = c.choose_own; std::thread::spawn(move || choose::on(own)); }
        watch::KEYS_ON.store(c.mac_shortcuts && on, Relaxed);
        watch::SKIN.store(c.skin_menus && on, Relaxed);
        asks::ON.store(c.finder_asks && on && self.cx.th.fam == Fam::Mac, Relaxed);
        watch::SYSMON.store(c.sysmon_hotkey && on, Relaxed);
        watch::DESKS.store(c.desks && !c.stage && on, Relaxed);
        self.show_live()
    }
    /// The moving wallpaper runs only where someone can see it.
    fn show_live(&self) {
        if let Some(s) = &self.saving { return live::want(live::Want { scene: Some(s.clone()), fps: 60, still: false, top: true }) }
        let c = &self.cx.cfg;
        let scene = c.live.as_deref().and_then(live::what).filter(|_| !c.lite && !self.cx.th.stock && !self.setup && c.own_desktop && c.mod_wallpaper.is_none());
        let on_battery = self.cx.sys.battery.map_or(false, |b| !b.1);
        let covered = {
            let a = desk::work_area();
            self.cx.sys.windows.iter().any(|w| !w.min && w.rect.0 <= a.left + 8 && w.rect.1 <= a.top + 40 && w.rect.2 >= a.right - 8 && w.rect.3 >= a.bottom - 8)
        };
        let still = covered || c.live_fps == 0 || (on_battery && !c.live_battery) || self.panes.iter().any(|p| matches!(p.v, V::Boot(_)));
        live::want(live::Want { scene: scene.filter(|_| !self.full), fps: c.live_fps, still, top: false })
    }
    fn reload_mods(&self) {
        if let Some(r) = &self.cx.runner {
            r.enable(&self.cx.cfg.mods, self.cx.th.dark)
        }
    }
    /// Takes over what the mod thread has finished.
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
                self.layout();
            }
            self.reserve();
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
    /// Windows' sounds in our voice, or as they were.
    fn noises(&self) {
        let on = self.cx.cfg.sound_system && !self.cx.th.stock && self.cx.cfg.setup_done;
        std::thread::spawn(move || if on { sounds::ours() } else { sounds::back() });
    }
    /// To or from the Default look, where Windows' desktop is back as it was.
    fn swap_stock(&mut self) {
        self.noises();
        if self.cx.th.stock {
            desk::keep(None);
            std::thread::spawn(|| {
                desk::restore();
                // SimpleOS is still here, so a crash must still be noticed
                desk::save_before()
            });
            self.wall_key.clear()
        } else {
            desk::save_before();
            self.wall_key.clear()
        }
        self.own_icon(self.cx.th.stock)
    }
    /// Our own icon in the Windows taskbar: the only door to SimpleOS in the Default look.
    fn own_icon(&self, on: bool) {
        use windows::Win32::UI::Shell::*;
        unsafe {
            let mut n = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.catcher, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_APP + 40, ..Default::default() };
            n.hIcon = LoadIconW(GetModuleHandleW(None).ok().map(|m| m.into()), PCWSTR(1 as *const u16)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
            for (o, c) in n.szTip.iter_mut().zip("SimpleOS".encode_utf16()) {
                *o = c
            }
            let _ = Shell_NotifyIconW(if on { NIM_ADD } else { NIM_DELETE }, &n);
        }
    }
    /// Fonts and icon shapes that go with the style.
    fn dress(&mut self) {
        use_fonts(&self.cx.cfg);
        self.cx.icons.suit(&self.cx.th);
        self.cx.icons.wear(&self.cx.cfg);
        self.cx.icons.clear_masters();
    }
    /// Once-a-second upkeep.
    /// Looks at everything we need to work. What may take a while is looked at beside us.
    fn diagnose(&mut self, stage: crate::diag::Stage) {
        use crate::diag::*;
        let (stock, c) = (self.cx.th.stock, self.cx.cfg.clone());
        begin(&["bars", "room", "game", "taskbar", "keys", "explorer", "tray", "wall", "glass", "save", "crash", "net", "isender", "update"], stage);
        if !self.panes.iter().any(|p| matches!(p.v, V::Diag(_)) && !p.dying) {
            let (w, h) = diag::Diag::size(&self.cx.th, self.cx.screen.1);
            self.window(V::Diag(Default::default()), w!("SimpleShell.diag"), "Diagnostics", w, h)
        }
        if stock {
            for i in ["bars", "room", "taskbar"] {
                off(i, "The Default look uses Windows' own")
            }
        } else {
            let there = |f: fn(&V) -> bool| self.panes.iter().any(|p| f(&p.v) && !p.dying && unsafe { IsWindowVisible(p.s.hwnd).as_bool() });
            let bar = self.cx.th.bar_h <= 0. || there(|v| matches!(v, V::Bar(_)));
            let dock = there(|v| matches!(v, V::Dock(_) | V::Panel(_) | V::ModBar(_)));
            if self.full && watch::full_now() {
                ok("bars", "Hidden, because an app is in full screen")
            } else {
                test("bars", bar && dock, "They are on the screen", if bar { "The Dock or taskbar isn't on the screen" } else { "The menu bar isn't on the screen" }, true)
            }
            test("room", desk::room() != Some(false), "Maximized windows leave it free", "Windows gives their room to other windows, so maximized ones can cover them", true)
        }
        test("game", !self.full || watch::full_now(), if self.full { "An app is in full screen" } else { "No app is mistaken for a game" }, "An ordinary window is taken for a full-screen game, which hides the bars", true);
        let closed = c.close_explorer;
        if closed {
            off("explorer", "Closed, as chosen in Settings")
        } else {
            test("explorer", tray::real().is_some(), "Running", "Windows' own desktop isn't running, so Store apps and notifications don't work", true)
        }
        if stock || !c.own_tray {
            off("tray", "Windows shows them")
        } else {
            test("tray", tray::there(), "Apps can put them there", "Nobody takes the icons of other apps", true)
        }
        test("wall", self.cx.picture.is_some() || self.wall.is_some() || stock, "Loaded", "The picture couldn't be loaded", true);
        match gpu::name() {
            Some(n) => ok("glass", &n),
            None => off("glass", "Glass is drawn by the processor"),
        }
        match &self.cx.sys.update.state {
            UpState::Available => bad("update", &format!("{} is out", crate::update::pretty(&self.cx.sys.update.version)), true),
            UpState::Failed(e) => bad("update", e, true),
            _ => ok("update", &format!("SimpleOS {}", crate::update::pretty(crate::update::VERSION))),
        }
        std::thread::spawn(move || {
            if !stock {
                test("taskbar", desk::taskbar_hidden(), "Hidden", "Windows' taskbar is showing as well", true)
            }
            if stock || !c.mac_shortcuts {
                off("keys", "Left to Windows")
            } else {
                test("keys", watch::hears(), "The keyboard is heard", "Windows has stopped telling us about keys, so the Windows key opens its own Start", true)
            }
            common()
        });
        self.dirty(|v| matches!(v, V::Diag(_)))
    }
    /// Tries what we know against what was found, and looks again.
    fn mend(&mut self) {
        let l = crate::diag::sick();
        crate::diag::mending();
        for i in l {
            match i {
                "bars" | "game" => {
                    self.full = false;
                    watch::GAME.store(false, Relaxed);
                    shield::CALM.store(false, Relaxed);
                    self.layout();
                    self.raise()
                }
                "room" => drop(std::thread::spawn(desk::room_again)),
                "taskbar" => drop(std::thread::spawn(desk::hide_taskbar)),
                "keys" => watch::listen_again(),
                "explorer" => drop(std::thread::spawn(desk::explorer_back)),
                "tray" => {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        tray::stop();
                        tray::start(tx)
                    });
                }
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
    /// Alarms and timers whose moment has come, and the sound of those that still wait for an answer.
    fn ring(&mut self) {
        if self.cx.cfg.clocks.waits() {
            let v = self.cx.cfg.clocks.due(crate::clock::millis(), crate::clock::zone);
            if !v.is_empty() {
                for r in v {
                    let now = chrono::Local::now().format(if self.cx.cfg.clock_24h { "%H:%M" } else { "%-I:%M %p" }).to_string();
                    let mut t = notify::Toast::new("Clock", &r.name, &if r.timer { format!("The time is up. It is {now}.") } else { now }).icon("alarm-clock");
                    t.ask = Some(Cmd::App("clock-stop".into(), String::new()));
                    t.no = Some(if r.again { Cmd::App("clock-again".into(), String::new()) } else { Cmd::App("clock-stop".into(), "Alarms".into()) });
                    t.words = ("Stop".into(), if r.timer { "Repeat" } else if r.again { "Snooze" } else { "Open" }.into());
                    self.queue.push_back(t);
                    self.rings.push((r, Instant::now(), None))
                }
                self.exec(Cmd::ConfigChanged, 0)
            }
        }
        // appointments and reminders
        for (t, b, k) in suite::plans::due() {
            let (n, i) = if k == "calendar" { ("Calendar", "calendar") } else { ("Reminders", "list") };
            let mut t = notify::Toast::new(n, &t, &b).icon(i);
            t.ask = Some(Cmd::App(k.into(), String::new()));
            t.words = ("Open".into(), "Close".into());
            self.queue.push_back(t);
            crate::sound::play("ding")
        }
        // five minutes are enough for a room nobody is in
        self.rings.retain(|r| r.1.elapsed() < Duration::from_secs(300));
        if let Some((r, _, last)) = self.rings.last_mut() {
            if last.is_none_or(|t: Instant| t.elapsed() > Duration::from_millis(2600)) {
                *last = Some(Instant::now());
                crate::sound::play(crate::sound::RINGS.iter().find(|s| s.0 == r.sound).unwrap_or(&crate::sound::RINGS[0]).0)
            }
        }
    }
    /// Simple Drive: switching it on and off, and what it asks.
    fn drive(&mut self, what: &str) {
        use crate::drive::*;
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "root" | "at" => {
                let (tx, k) = (self.tx.clone(), k.to_string());
                std::thread::spawn(move || if let Some(p) = pick_folder() { tx.send(Upd::Do(Cmd::App("drive".into(), format!("is-{k}:{p}")))) });
            }
            // a folder of its own inside of what was chosen, so that nothing that is there already gets mixed in
            "is-root" => {
                let p = std::path::Path::new(v);
                self.cx.cfg.drive.root = if p.file_name().is_some_and(|n| n == "Simple Drive") { p.into() } else { p.join("Simple Drive") }.to_string_lossy().into()
            }
            "is-at" => self.cx.cfg.drive.at = v.into(),
            "on" => {
                // {"set": .., "word": .., "code": ..} from the form in Settings
                let Ok(j) = serde_json::from_str::<serde_json::Value>(v) else { return };
                let Ok(mut s) = serde_json::from_value::<Setup>(j["set"].clone()) else { return };
                let word = j["word"].as_str().unwrap_or("");
                let bad = |me: &mut Self, t: &str| me.popup(Popup::Alert("Simple Drive isn't on yet".into(), t.into(), "OK".into(), Box::new(Cmd::Dismiss)));
                if let Some(t) = s.lacks(word) { return bad(self, t) }
                let code = j["code"].as_str().unwrap_or("").trim();
                let key = if code.is_empty() { new_key() } else {
                    match uncode(code) { Some(k) => k, None => return bad(self, "This code isn't complete, or a letter is wrong. You find it on your other PC in Settings > Simple Drive.") }
                };
                if let Err(e) = std::fs::create_dir_all(&s.root) { return bad(self, &format!("The folder can't be made: {e}")) }
                if !crate::vault::put(drive::KEY, &key) || !crate::vault::put(drive::WORD, word.as_bytes()) { return bad(self, "Windows couldn't keep the password.") }
                let _ = std::fs::remove_file(crate::config::dir().join("drive.json"));
                (s.on, s.paused) = (true, false);
                self.cx.cfg.drive = s;
                self.hub.send(drive::Do::Set(self.cx.cfg.drive.clone()));
                if code.is_empty() { self.drive("code") }
            }
            "off" => {
                // every file stays where it is
                self.cx.cfg.drive.on = false;
                self.hub.send(drive::Do::Set(self.cx.cfg.drive.clone()));
                crate::vault::drop(drive::WORD)
            }
            "pause" => {
                self.cx.cfg.drive.paused ^= true;
                self.hub.send(drive::Do::Set(self.cx.cfg.drive.clone()))
            }
            "now" => self.hub.send(drive::Do::Now),
            "back" => self.hub.send(drive::Do::Back),
            "sure" => self.hub.send(drive::Do::Sure),
            "open" => { let r = self.cx.cfg.drive.root.clone(); if !r.is_empty() { self.exec(Cmd::Finder(r), 0) } }
            "bin" => { let r = std::path::Path::new(&self.cx.cfg.drive.root).join(".simple-drive").join("Bin"); if r.is_dir() { self.exec(Cmd::Finder(r.to_string_lossy().into()), 0) } }
            "code" => if let Some(k) = crate::vault::get(drive::KEY).and_then(|k| <[u8; 32]>::try_from(k).ok()) {
                let c = code(&k);
                self.popup(Popup::Alert("Your code for Simple Drive".into(), format!("{c}\n\nKeep it somewhere safe. Another PC needs it to join, and without it nobody can open your files on the storage, not even you."), "Copy".into(), Box::new(Cmd::CopyText(c))))
            },
            _ => {}
        }
        self.exec(Cmd::ConfigChanged, 0)
    }
    /// Reads the displays, or changes one: "rate:DISPLAY:165" and the like, from Settings.
    fn display(&mut self, what: &str) {
        let mut p = what.splitn(3, ':');
        let (k, id, v) = (p.next().unwrap_or(""), p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
        let now = self.cx.sys.screens.iter().find(|s| s.id == id).cloned();
        let tx = self.tx.clone();
        match (k, now) {
            ("read", _) => {}
            ("rate" | "size", Some(s)) => {
                let (size, rate, words) = if k == "rate" {
                    let Some(to) = v.parse().ok().filter(|r| *r != s.rate && s.rates.contains(r)) else { return };
                    (None, Some(to), format!("Keep {to} Hertz?"))
                } else {
                    let Some(to) = v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).filter(|z| *z != (s.w, s.h) && s.sizes.contains(z)) else { return };
                    (Some(to), None, format!("Keep {} × {}?", to.0, to.1))
                };
                self.trial = Some((id.clone(), (s.w, s.h), s.rate, Instant::now()));
                let mut t = notify::Toast::new("Displays", &words, "Without an answer it goes back in 15 seconds.").icon("monitor");
                (t.ask, t.no) = (Some(Cmd::App("display".into(), "keep".into())), Some(Cmd::App("display".into(), "back".into())));
                t.words = ("Keep".into(), "Go Back".into());
                self.queue.push_back(t);
                std::thread::spawn(move || {
                    if display::set_mode(&id, size, rate).is_none() { tx.send(Upd::Tell("The display wasn't changed".into(), "It didn't accept that.".into())) }
                    tx.send(Upd::Screens(display::read()))
                });
                return;
            }
            ("keep", _) => self.trial = None,
            ("back", _) => {
                if let Some((id, size, rate, _)) = self.trial.take() {
                    self.panes.retain(|p| !matches!(&p.v, V::Toast(t) if t.icon == "monitor"));
                    std::thread::spawn(move || {
                        display::set_mode(&id, Some(size), Some(rate));
                        tx.send(Upd::Screens(display::read()))
                    });
                    return;
                }
            }
            ("scale", Some(_)) => {
                let Ok(to) = v.parse() else { return };
                std::thread::spawn(move || {
                    display::set_scale(&id, to);
                    tx.send(Upd::Screens(display::read()))
                });
                return;
            }
            ("hdr", Some(_)) => {
                std::thread::spawn(move || {
                    display::set_hdr(&id, v == "on");
                    std::thread::sleep(Duration::from_millis(900));
                    tx.send(Upd::Screens(display::read()))
                });
                return;
            }
            ("adapts", _) => {
                std::thread::spawn(move || {
                    display::set_adapts(id == "on");
                    tx.send(Upd::Screens(display::read()))
                });
                return;
            }
            ("show", _) => return display::show(&id),
            ("tone", _) => {
                self.toned = None;
                return self.tone();
            }
            _ => return,
        }
        std::thread::spawn(move || tx.send(Upd::Screens(display::read())));
    }
    /// Keeps white as warm as the time of day asks for.
    fn tone(&mut self) {
        if self.toned.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { return }
        let first = self.toned.is_none();
        self.toned = Some(Instant::now());
        if !self.cx.cfg.tone {
            if first { std::thread::spawn(|| display::warm(0.)); }
            return;
        }
        let h = { use chrono::Timelike; let n = chrono::Local::now(); n.hour() as f32 + n.minute() as f32 / 60. };
        // from four in the afternoon until nine it gets warmer, and from six to nine in the morning back
        let k = if h >= 12. { ((h - 16.) / 5.).clamp(0., 1.) } else { 1. - ((h - 6.) / 3.).clamp(0., 1.) };
        std::thread::spawn(move || display::warm(k.max(0.12)));
    }
    /// Opens or closes the small stopwatch, as the person wants it, and keeps it in front of a game that came forward.
    fn float(&mut self) {
        let want = self.cx.cfg.clocks.float && !self.setup;
        let here = self.panes.iter().any(|p| matches!(p.v, V::Float(_)));
        if want && !here {
            // these work inside of a game too, and only while the stopwatch is there
            let key = |id: i32, k: char| unsafe { RegisterHotKey(None, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, k as u32) }.is_err();
            self.panel(V::Float(clock::Float::new((key(71, 'S'), key(72, 'L')))));
        } else if !want && here {
            self.panes.retain(|p| !matches!(p.v, V::Float(_)));
            unsafe {
                let _ = UnregisterHotKey(None, 71);
                let _ = UnregisterHotKey(None, 72);
            }
        } else if here && self.full {
            for p in self.panes.iter().filter(|p| matches!(p.v, V::Float(_))) { p.s.top() }
        }
    }
    fn upkeep(&mut self) {
        self.beat = beat();
        self.tick = Instant::now();
        sink();
        self.crown(self.cx.sys.active);
        self.helpers();
        self.routine();
        self.keep();
        if !self.setup {
            let (n, m) = (window::pc_name(&self.cx), self.cx.sys.host.model.clone());
            // not before the computer has said what it is
            if !self.cx.sys.host.ram.is_empty() && crate::sync::here(&mut self.cx.cfg, &n, &m, self.cx.sys.battery.is_some()) { self.exec(Cmd::ConfigChanged, 0) }
        }
        if !self.setup && crate::sync::tick(&mut self.cx.cfg) {
            self.dirty(|_| true)
        }
        for s in self.panes.iter_mut().map(|p| &mut p.s).chain(self.decos.values_mut().map(|d| &mut d.s)) {
            s.dirty |= s.again()
        }
        {
            // the update somebody put off until the night
            use chrono::Timelike;
            let u = &self.cx.sys.update;
            if u.state == UpState::Available && !self.cx.cfg.tonight.is_empty() && (2..5).contains(&chrono::Local::now().hour()) && !self.full && !self.setup {
                let same = self.cx.cfg.tonight == u.version;
                self.cx.cfg.tonight.clear();
                self.exec(Cmd::ConfigChanged, 0);
                if same { self.exec(Cmd::UpdateInstall, 0) }
            }
        }
        self.ring();
        self.float();
        self.ask_tick();
        self.tone();
        if self.trial.as_ref().is_some_and(|t| t.3.elapsed() > Duration::from_secs(15)) { self.display("back") }
        if !self.queue.is_empty() && !self.full && !self.setup && !self.panes.iter().any(|p| matches!(p.v, V::Toast(_) | V::Boot(_))) {
            let t = self.queue.pop_front().unwrap();
            // only Defender may speak up in silent mode
            if !self.cx.cfg.silent || t.icon.starts_with("shield") || t.icon == "alarm-clock" {
                self.panel(V::Toast(t));
            }
        }
        if self.save_at.map_or(false, |t| t < Instant::now()) {
            self.save_at = None;
            self.cfg.save()
        }
        if self.cx.cfg.mode == Mode::Auto && self.cx.cfg.dark() != self.cx.th.dark {
            self.cx.th = Theme::new(&self.cx.cfg);
            self.reload_mods();
            self.cx.icons.clear_masters();
            desk::set_dark(self.cx.th.dark);
            self.wallpaper();
            self.dirty(|_| true)
        }
        // healthy for a while: the previous version is no longer needed as a fallback
        if self.checked.is_none() && self.born.elapsed() > Duration::from_secs(30) {
            update::settled()
        }
        self.show_live();
        let calm = !self.setup && !self.full && !self.popup_open() && self.born.elapsed() > Duration::from_secs(4) && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_) | V::Setup(_)));
        // after an update, once
        if calm && self.cx.cfg.news {
            self.popup(Popup::News)
        }
        // people who had SimpleOS before Wayfarer get asked once
        if !self.panes.iter().any(|p| matches!(p.v, V::News(_))) && !self.setup && self.cx.cfg.setup_done && !self.cx.cfg.wayfarer_asked && self.born.elapsed() > Duration::from_secs(4) && !self.full && !self.popup_open() && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_) | V::Setup(_))) {
            if self.cx.sys.wayfarer.path.is_some() || self.cx.th.stock {
                self.cx.cfg.wayfarer_asked = true
            } else {
                self.ask_wayfarer()
            }
        }
        // Apple's font comes by itself: once it was agreed to in setup. Who had SimpleOS before that is asked one time.
        if calm && !self.cx.cfg.news && self.cx.cfg.wayfarer_asked && self.cx.cfg.font.is_empty() && self.cx.cfg.sf < 2 && self.born.elapsed() > Duration::from_secs(8) && crate::fonts::sf_suits(self.cx.cfg.look) && !std::mem::replace(&mut self.sf_tried, true) && !crate::fonts::has(crate::fonts::SF) && !crate::gfx::has_sf() {
            if self.cx.cfg.sf == 1 { self.exec(Cmd::FontGet(format!("{}?", crate::fonts::SF)), 0) } else {
                self.cx.cfg.sf = 2;
                self.exec(Cmd::Show(Popup::Alert("Write in SF Pro?".into(), format!("SimpleOS can get Apple's own font now. {} You can change this in Settings, Appearance.", crate::fonts::SF_SAYS), "Get It".into(), Box::new(Cmd::FontGet(crate::fonts::SF.into())))), 0)
            }
        }
        let due = self.checked.map_or(self.born.elapsed() > Duration::from_secs(30), |t| t.elapsed() > Duration::from_secs(300));
        if due {
            self.checked = Some(Instant::now());
            if self.cx.cfg.update_auto && !self.cx.cfg.update_repo.trim().is_empty() {
                update::check(self.tx.clone(), self.cx.cfg.update_repo.clone(), self.cx.cfg.update_test, true)
            }
        }
        let u = &self.cx.sys.update;
        let fresh = self.asked.as_ref().map_or(true, |(v, t)| *v != u.version || t.elapsed() > Duration::from_secs(86_400));
        if u.state == UpState::Available && self.cx.cfg.update_auto && fresh && !self.cx.cfg.silent && !self.setup && !self.full && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_))) {
            let v = u.version.clone();
            self.asked = Some((v.clone(), Instant::now()));
            self.panes.retain(|p| !matches!(p.v, V::Toast(_)));
            self.panel(V::Toast(notify::Toast::update(&v)));
        }
        for p in &mut self.panes {
            match &mut p.v {
                V::Toast(t) if t.ask.is_some() => p.s.top(),
                V::Finder(f) => p.s.dirty |= f.poll(),
                V::Desktop(d) => p.s.dirty |= d.poll(),
                _ => {}
            }
        }
    }
    fn guard_settings(&self) {
        let c = &self.cx.cfg;
        shield::ON.store(c.guard_on, Relaxed);
        apart::ON.store(c.guard_apps, Relaxed);
        wobble::ON.store(c.wobbly && !c.lite, Relaxed);
        watch::GRABS.store(c.snap_zones || (c.wobbly && !c.lite), Relaxed);
        watch::SHOTS.store(c.shot_keys && !self.cx.th.stock, Relaxed);
        clips::set(c.clips);
        watch::WHAT.store(c.what && !self.cx.th.stock, Relaxed);
        wobble::SOFT.store((c.wobble * 100.) as u32, Relaxed);
        silent::set(c.quiet());
        unzip::set(c.unzip, c.unzip_bin, &self.tx);
        crate::tongue::set(&c.tongue, system_tongue());
        zoom::colors(c.filter);
        watch::ZOOM.store(c.zoom && !self.setup, Relaxed);
        if !c.zoom { zoom::step(0) }
        watch::words(&c.words, c.recipes.iter().filter_map(|r| r.key).collect());
        shield::STARTUP.store(c.guard_on && c.guard_startup, Relaxed);
        shield::UNSIGNED.store(c.guard_unsigned, Relaxed);
        shield::ONLINE.store(c.guard_on && c.guard_online, Relaxed)
    }
    /// Nothing has moved for a while: hand memory back until something does.
    fn rest(&mut self) {
        self.rested = true;
        gpu::rest();
        self.cx.icons.rest();
        crate::gfx::forget_glass();
        // giving all memory back looks good in a list, but then the next click has to fetch it again
        if self.cx.cfg.lite { unsafe {
            use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        } }
    }
    fn unghost(&mut self) {
        if self.ghosts.is_empty() {
            return;
        }
        let c = cursor();
        let m = ((M - 6.) * self.cx.scale) as i32;
        let g = std::mem::take(&mut self.ghosts);
        for h in g {
            let Some(n) = self.find(h) else { continue };
            let s = &self.panes[n].s;
            let (w, hh) = s.size();
            let (x, y) = (c.0 - s.x, c.1 - s.y);
            let outer = x >= 0 && y >= 0 && x < w && y < hh;
            let inner = x >= m && y >= m && x < w - m && y < hh - m;
            if outer && !inner {
                self.ghosts.push(h)
            } else {
                unsafe {
                    let ex = GetWindowLongW(s.hwnd, GWL_EXSTYLE);
                    SetWindowLongW(s.hwnd, GWL_EXSTYLE, ex & !(WS_EX_TRANSPARENT.0 as i32));
                }
            }
        }
    }
    /// Says where the Dock's glass is, so that it can bend the windows under it too.
    fn look_beneath(&mut self) {
        let s = self.cx.scale;
        let w = self.panes.iter().find_map(|p| if let V::Dock(d) = &p.v { d.shelf.filter(|_| p.s.visible && !p.dying && !self.full && !self.cx.th.stock).map(|q| (q, p)) } else { None }).map(|(q, p)| {
            // a little more than the glass, which bends in what is beside it, and where the names of icons come up. The
            // Dock counts from the corner of the screen, not of its window. In steps, as magnification changes it all the time
            let step = 64.;
            let (px, py) = self.px;
            let lo = |v: f32| ((v / step).floor() * step).max(0.) as i32;
            let hi = |v: f32, m: i32| (((v / step).ceil() * step) as i32).min(m);
            let e = 44. * s;
            let names = 96. * s;
            use crate::config::DockPos::*;
            let up = |at| if self.cx.cfg.dock_pos == at { names } else { e };
            let area = [lo(q.x * s - up(Right)), lo(q.y * s - up(Bottom)), hi(q.right() * s + up(Left), px as i32), hi(q.bottom() * s + e, py as i32)];
            beneath::Want { area, dock: p.s.hwnd.0 as isize, wall: self.cx.wall.clone(), blur: self.cx.th.blur * s, thrifty: self.cx.cfg.lite || self.cx.sys.battery.is_some_and(|b| !b.1), beat: self.beat * 1000. }
        }).filter(|w| w.area[0] < w.area[2] && w.area[1] < w.area[3] && self.cx.wall.full.is_some());
        beneath::want(0, w, &self.tx);
        // the same for a panel or menu on the main screen
        let w = self.panes.iter().rev().find(|p| p.v.popup() && !p.dying && p.s.visible && !matches!(p.v, V::Shot(_) | V::Mission(_) | V::Switch(_))).filter(|p| p.mon.x == 0 && p.mon.y == 0 && self.cap.is_some() && self.cx.th.liquid && !self.cx.cfg.lite).and_then(|p| {
            let (pw, ph) = self.px;
            let (e, b) = (24. * s, p.v.bounds(&self.cx)?);
            let q = [((b.x * s - e) as i32).max(0), ((b.y * s - e) as i32).max(0), ((b.right() * s + e) as i32).min(pw), ((b.bottom() * s + e) as i32).min(ph)];
            let n = (q[2] - q[0]) as i64 * (q[3] - q[1]) as i64;
            (n > 0 && n < 3_500_000).then(|| beneath::Want { area: q, dock: p.s.hwnd.0 as isize, wall: self.cx.wall.clone(), blur: self.cx.th.blur * s, thrifty: self.cx.sys.battery.is_some_and(|b| !b.1), beat: self.beat * 1000. })
        });
        beneath::want(1, w, &self.tx)
    }
    /// A panel is open where messages come up.
    fn aside(&self) -> bool { self.panes.iter().any(|p| !p.dying && p.mon == self.home && matches!(p.v, V::Control(_) | V::Notify(_) | V::Airs(_) | V::Ears(_))) }
    /// Whether a pane needs another frame now.
    fn due(&self, p: &Pane) -> bool {
        let hidden = self.full && !matches!(&p.v, V::Bar(b) if b.drop.is_some()) && p.mon == self.home && matches!(p.v, V::Bar(_) | V::Dock(_) | V::Panel(_) | V::ModBar(_) | V::Island(_) | V::Stage(_));
        // a message waits while a panel lies in its place
        let hidden = hidden || matches!(p.v, V::Toast(_)) && self.aside();
        !hidden && (p.s.dirty || p.s.m.animating || (p.s.m.blink && p.last.elapsed().as_secs_f32() > p.s.m.pace) || p.fade != if p.dying { 0. } else { 1. })
    }
    /// How long the main loop may sleep when nothing calls it. Anything that happens wakes it anyway.
    fn nap(&self) -> u32 {
        let blink = self.panes.iter().any(|p| p.s.m.blink && p.s.visible);
        if self.full { 1000 } else if blink || self.cx.cfg.clock_seconds || idle() < Duration::from_secs(5) { 250 } else { 1000 }
    }
    fn run(&mut self, rx: mpsc::Receiver<Upd>) {
        let mut msg = MSG::default();
        let mut stalls = Stalls::default();
        // what people touch comes before whatever else the PC has to do
        unsafe { use windows::Win32::System::Threading::*; let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
        perf::awake();
        while !self.quit {
            let busy = self.panes.iter().any(|p| self.due(p));
            let nap = self.places();
            let wait = if busy { 0 } else if !self.ghosts.is_empty() { 30 } else { nap.unwrap_or_else(|| self.nap()) };
            unsafe {
                if wait > 0 {
                    MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        self.quit = true
                    }
                    if msg.message == WM_HOTKEY && msg.hwnd.is_invalid() {
                        match msg.wParam.0 { 71 => self.exec(Cmd::App("clock-go".into(), String::new()), 0), 72 => self.exec(Cmd::App("clock-lap".into(), String::new()), 0), _ => {} }
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            stalls.begin();
            loop {
                let v = EVS.with(|e| std::mem::take(&mut *e.borrow_mut()));
                if v.is_empty() {
                    break;
                }
                // consecutive moves on one window collapse into the last
                for (i, e) in v.iter().enumerate() {
                    if e.msg == WM_MOUSEMOVE && v.get(i + 1).map_or(false, |n| n.msg == WM_MOUSEMOVE && n.h == e.h) {
                        continue;
                    }
                    self.event(Ev { h: e.h, msg: e.msg, w: e.w, l: e.l })
                }
            }
            stalls.mark("input");
            while let Ok(u) = rx.try_recv() {
                let k = u.name();
                self.update(u);
                stalls.mark(k);
            }
            self.poll_mods();
            let mut song = self.cx.sys.media.as_ref().is_some_and(|m| m.app == "Music" && m.read.is_some());
            for p in &mut self.panes {
                match &mut p.v {
                    V::Sse(v) => p.s.dirty |= v.fresh(),
                    V::Terminal(t) => p.s.dirty |= t.fresh(),
                    V::Maps(m) => p.s.dirty |= m.fresh(),
                    V::Press(m) => p.s.dirty |= m.fresh(),
                    V::Paint(m) => p.s.dirty |= m.fresh(),
                    V::Post(m) => p.s.dirty |= m.fresh(),
                    V::Suite(m) => {
                        p.s.dirty |= m.tool.fresh();
                        if m.app.key == "music" { song = true }
                    }
                    _ => {}
                }
            }
            if self.cx.icons.pump() {
                self.dirty(|_| true)
            }
            stalls.mark("icons");
            self.unghost();
            if song {
                let k = |m: &Option<Media>| m.as_ref().map(|m| (m.title.clone(), m.playing, m.art.is_some(), m.len as i32));
                let own = suite::music::NOW.lock().unwrap().clone();
                let other = OTHER.lock().unwrap().clone();
                if k(&own.or(other.clone())) != k(&self.cx.sys.media) { self.update(Upd::Media(other)) }
            }
            if live::LIFTED.swap(false, Relaxed) { for p in self.panes.iter().filter(|p| matches!(p.v, V::Boot(_)) && !p.dying) { p.s.top() } }
            if shift::waits() && !self.panes.iter().any(|p| p.s.dirty && p.s.visible) { shift::ready() }
            if self.tick.elapsed() > Duration::from_secs(1) {
                self.upkeep()
            }
            stalls.mark("upkeep");
            let t = chrono::Local::now().format(if self.cx.cfg.clock_seconds { "%d%H%M%S" } else { "%d%H%M" }).to_string();
            if t != self.clock {
                self.clock = t;
                self.dirty(|v| matches!(v, V::Bar(_) | V::Panel(_)))
            }
            watch::MISSION.store(self.panes.iter().any(|p| matches!(&p.v, V::Mission(m) if !m.closing)), Relaxed);
            sysinfo::want_procs(self.panes.iter().any(|p| matches!(p.v, V::Sysmon(_))));
            voices::want(self.panes.iter().any(|p| (matches!(p.v, V::Control(_) | V::Settings(_)) || matches!(p.v, V::Dock(_)) && p.s.i.inside) && !p.dying));
            let sec = self.tick.elapsed() < Duration::from_millis(260);
            if sec {
                self.dirty(|v| matches!(v, V::Notify(_)))
            }
            self.apply();
            stalls.mark("settings");
            if busy {
                self.active_at = Instant::now();
                self.rested = false
            } else if !self.rested && self.active_at.elapsed() > Duration::from_secs(if self.cx.cfg.lite { 30 } else { 600 }) && !self.setup {
                self.rest()
            }
            if trace_on() {
                let on: Vec<String> = self.panes.iter().filter(|p| p.s.dirty || p.s.m.animating || p.fade < 1.).map(|p| format!("{}:{}{}{:.2}", apps::class(p.s.hwnd), p.s.dirty as u8, p.s.m.animating as u8, p.fade)).collect();
                eprintln!("wait {wait} {on:?} full={} wins={}", self.full, self.cx.sys.windows.len());
            }
            // while nobody does anything, what opens often is drawn once out of sight. Opening it is quick then
            if !busy && self.warmed < 99 && !self.setup && !self.full && !self.cx.cfg.lite && self.cx.wall.full.is_some() && self.born.elapsed() > Duration::from_secs(5) && self.active_at.elapsed() > Duration::from_millis(1500) {
                mark("warm");
                self.warmed = if crate::views::warm(&mut self.cx, self.warmed) { self.warmed + 1 } else { 99 }
            }
            let mut n = 0;
            let mut drew = false;
            while n < self.panes.len() {
                let p = &self.panes[n];
                if self.due(p) {
                    let t0 = Instant::now();
                    let trace = trace_on().then(|| apps::class(p.s.hwnd) + format!(" {:?}", p.s.size()).as_str());
                    if !(p.v.window() && unsafe { IsIconic(p.s.hwnd).as_bool() }) {
                        self.frame(n);
                        drew = true;
                        if self.born.elapsed().as_secs() < 60 { mark(&format!("drew {}", apps::class(self.panes[n].s.hwnd))) }
                        if let Some(t) = trace {
                            eprintln!("  frame {t} {:?}", t0.elapsed())
                        }
                    } else {
                        self.panes[n].s.dirty = false;
                        self.panes[n].s.m.animating = false
                    }
                }
                n += 1
            }
            self.panes.retain(|p| !(p.dying && p.fade <= 0.));
            if !self.popup_open() && !self.panes.iter().any(|p| p.v.popup() || matches!(p.v, V::Skin(_))) {
                self.cap = None
            }
            self.look_beneath();
            let d: Vec<isize> = self.decos.iter().filter(|d| d.1.s.dirty).map(|d| *d.0).collect();
            stalls.mark("drawing");
            for i in d {
                self.deco_frame(i)
            }
            stalls.mark("title bars");
            stalls.end();
            if drew {
                // pace to the display instead of spinning
                unsafe {
                    let t0 = Instant::now();
                    if DwmFlush().is_err() || t0.elapsed() < Duration::from_micros(200) {
                        std::thread::sleep(Duration::from_millis(8))
                    }
                    if trace_on() {
                        eprintln!("  flush {:?}", t0.elapsed())
                    }
                }
            }
        }
        self.cfg.save();
    }
}
/// Our desktop with its icons belongs under every window. Windows files a new window right behind the one in use when
/// it isn't allowed to come to the front, and if that one is the desktop, the icons end up on top of the app.
fn sink() {
    let d = DESKTOP.load(Relaxed);
    if d == 0 {
        return;
    }
    unsafe {
        if !IsWindow(Some(hw(d))).as_bool() {
            return;
        }
        let mut h = hw(d);
        for _ in 0..400 {
            let Ok(n) = GetWindow(h, GW_HWNDNEXT) else { return };
            h = n;
            if !IsIconic(h).as_bool() && apps::listed(h) && !matches!(apps::class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                let _ = SetWindowPos(hw(d), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                return;
            }
        }
    }
}
/// How long nobody has touched the mouse or keyboard.
fn idle() -> Duration {
    let mut l = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut l).as_bool() {
            return Duration::ZERO;
        }
        Duration::from_millis(windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(l.dwTime) as u64)
    }
}
/// Whether some app asks for the screen to stay on, as films and calls do.
fn watched() -> bool {
    use windows::Win32::System::Power::*;
    let mut s = 0u32;
    unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut s as *mut _ as *mut _), 4) }.is_ok() && s & ES_DISPLAY_REQUIRED.0 != 0
}
fn endings() -> String {
    crate::pictures::ENDINGS.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")
}
fn pick_folder() -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    shellio::com();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?;
        d.Show(None).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
fn pick(name: &str, spec: &str) -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    shellio::com();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let (n, p) = (HSTRING::from(name), HSTRING::from(spec));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }]).ok()?;
        d.Show(None).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
/// Any number of files.
fn picks(name: &str, spec: &str) -> Vec<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    shellio::com();
    let go = || -> windows::core::Result<Vec<String>> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            let (n, p) = (HSTRING::from(name), HSTRING::from(spec));
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }])?;
            d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
            d.Show(None)?;
            let l = d.GetResults()?;
            let mut v = vec![];
            for i in 0..l.GetCount()? { let p = l.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?; if let Ok(s) = p.to_string() { v.push(s) } CoTaskMemFree(Some(p.0 as *const _)) }
            Ok(v)
        }
    };
    go().unwrap_or_default()
}
/// The song another app plays, as Windows says.
static OTHER: Mutex<Option<Media>> = Mutex::new(None);
fn pick_save(name: &str, ending: &str) -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    shellio::com();
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL).ok()?;
        let (n, p, all, every) = (HSTRING::from(ending.to_uppercase()), HSTRING::from(format!("*.{ending}")), HSTRING::from("All files"), HSTRING::from("*.*"));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }, COMDLG_FILTERSPEC { pszName: PCWSTR(all.as_ptr()), pszSpec: PCWSTR(every.as_ptr()) }]).ok()?;
        d.SetDefaultExtension(&HSTRING::from(ending)).ok()?;
        d.SetFileName(&HSTRING::from(name)).ok()?;
        d.Show(None).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn cb(_: HMONITOR, _: HDC, q: *mut RECT, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<RECT>)).push(*q) };
        TRUE
    }
    let mut v: Vec<RECT> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}
/// Every screen with its place and scale.
fn screens() -> Vec<Mon> {
    // several screens on one large one, to try things out: left,top,width,height,percent;…
    if let Ok(t) = std::env::var("SS_SCREENS") {
        return t.split(';').filter_map(|q| { let v: Vec<i32> = q.split(',').filter_map(|n| n.parse().ok()).collect(); (v.len() == 5).then(|| Mon { x: v[0], y: v[1], w: v[2], h: v[3], s: v[4] as f32 / 100. }) }).collect()
    }
    monitors().into_iter().map(|q| {
        let (mut x, mut y) = (96, 96);
        unsafe { let _ = GetDpiForMonitor(MonitorFromRect(&q, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y); }
        Mon { x: q.left, y: q.top, w: q.right - q.left, h: q.bottom - q.top, s: x as f32 / 96. }
    }).collect()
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
                next = Instant::now() + Duration::from_secs(if on.is_empty() { 5 } else { 1 });
            }
            for e in h.effects() {
                tx.send(Upd::PlugDo(e))
            }
        }
    });
}
/// Makes a kind of window known to Windows. One it knows already stays as it is.
fn class(n: PCWSTR) {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: n,
            ..Default::default()
        });
    }
}
fn classes() {
        let mine: Vec<HSTRING> = suite::ALL.iter().map(|a| HSTRING::from(format!("SimpleShell.{}", a.key))).collect();
        for n in mine.iter().map(|n| PCWSTR(n.as_ptr())).chain([w!("SimpleShell.panel"), w!("SimpleShell.finder"), w!("SimpleShell.settings"), w!("SimpleShell.about"), w!("SimpleShell.news"), w!("SimpleShell.diag"), w!("SimpleShell.catch"), w!("SimpleShell.sysmon"), w!("SimpleShell.desktop"), w!("SimpleShell.docs"), w!("SimpleShell.terminal"), w!("SimpleShell.maps"), w!("SimpleShell.maker"), w!("SimpleShell.space"), w!("SimpleShell.markup"), w!("SimpleShell.movie"), w!("SimpleShell.press"), w!("SimpleShell.paint"), w!("SimpleShell.clock"), w!("SimpleShell.mail"), w!("SimpleShell.isender"), w!("SimpleShell.themestore"), w!("SimpleShell.calc"), w!("SimpleShell.packing"), w!("SimpleShell.sse")]) {
            class(n)
        }
}
/// How long the start takes, step by step, for our own measuring: SS_TIMES names a file it is written to.
pub fn mark(what: &str) {
    static T: std::sync::OnceLock<Option<(Instant, String)>> = std::sync::OnceLock::new();
    let Some((t, p)) = T.get_or_init(|| std::env::var("SS_TIMES").ok().map(|p| (Instant::now(), p))) else { return };
    use std::io::Write;
    let m = unsafe {
        use windows::Win32::System::ProcessStatus::*;
        let mut c = PROCESS_MEMORY_COUNTERS::default();
        let _ = GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &mut c, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
        (c.WorkingSetSize >> 20, c.PeakWorkingSetSize >> 20, c.PagefileUsage >> 20, c.PeakPagefileUsage >> 20)
    };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{:6} ms  in use {} (most {}), own {} (most {}) MB  {what}", t.elapsed().as_millis(), m.0, m.1, m.2, m.3); }
}
/// The shell process.
fn shell() {
    mark("start");
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    shellio::com();
    classes();
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let _ = std::fs::write(dir().join("crash.log"), format!("{}\n{i}\n", chrono::Local::now()));
        old(i)
    }));
    desk::save_before();
    let (mtx, rx) = mpsc::channel();
    let tx = Tx(mtx, unsafe { GetCurrentThreadId() });
    let (wtx, wrx) = mpsc::channel();
    sysinfo::worker(wrx, tx.clone());
    let mut cfg = Config::load();
    if cfg.update_repo.is_empty() {
        cfg.update_repo = option_env!("SS_REPO").unwrap_or("").into()
    }
    if cfg.launch_at_login {
        // entries written by older versions lack the startup screen
        desk::autostart(true)
    }
    crate::tongue::set(&cfg.tongue, system_tongue());
    mark("config");
    let (ptx, prx) = mpsc::channel();
    plugin_thread(tx.clone(), prx);
    let _ = ptx.send(PMsg::Enable(cfg.plugins.clone(), false));
    let th = Theme::new(&cfg);
    let (w, h, s) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), GetDpiForSystem() as f32 / 96.) };
    let (w, h, s) = std::env::var_os("SS_SCREENS").and_then(|_| screens().first().map(|m| (m.w, m.h, m.s))).unwrap_or((w, h, s));
    let all = unsafe { (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    // A small stand-in keeps start-up instant while the full wallpaper is prepared
    let mini = crate::wallpaper::render(cfg.look, th.dark, (w / 8) as u32, (h / 8) as u32);
    let wall = Backdrop::scaled(&Arc::new(mini), 0., 0., th.blur * s, 8.);
    mark("small wallpaper");
    let wk = tx.clone();
    let catcher = unsafe {
        let c = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("SimpleShell.catch"), None, WS_POPUP, 0, 0, all.0, all.1, None, None, None, None).unwrap_or_default();
        let _ = SetLayeredWindowAttributes(c, COLORREF(0), 1, LWA_ALPHA);
        c
    };
    watch::KEYS_ON.store(cfg.mac_shortcuts, Relaxed);
    watch::SYSMON.store(cfg.sysmon_hotkey, Relaxed);
    watch::SKIN.store(cfg.skin_menus, Relaxed);
    asks::ON.store(cfg.finder_asks && th.fam == Fam::Mac, Relaxed);
    { let own = cfg.choose_own; std::thread::spawn(move || choose::on(own)); }
    crate::mods::seed(&crate::mods::dir());
    crate::images::sweep();
    let mk = tx.clone();
    let runner = Arc::new(crate::mods::Runner::spawn(crate::mods::dir(), move || mk.wake()));
    // windows that were hidden on another desktop when we were stopped
    desks::bring_back();
    if !std::env::args().any(|a| a == "--safe") {
        runner.enable(&cfg.mods, cfg.dark());
    }
    mark("mods");
    let sys = Sys { cores: sysinfo::cores(), host: Host { user: std::env::var("USERNAME").unwrap_or_default(), ..Default::default() }, drives: shellio::drives(), notes_ok: true, line: line::before(), ..Default::default() };
    let mut sh = Shell {
        cx: Cx { cfg: cfg.clone(), th, sys, cmds: vec![], icons: IconStore::new(move || wk.wake()), wall, walls: Default::default(), screen: (w as f32 / s, h as f32 / s), scale: s, picture: None, runner: Some(runner), mods: Default::default() },
        cfg,
        panes: vec![],
        decos: Default::default(),
        tx: tx.clone(),
        work: wtx,
        wall: None,
        wall_key: String::new(),
        cap: None,
        catcher,
        grip: None,
        ghosts: vec![],
        minis: Default::default(),
        nudged: Default::default(),
        index: Default::default(),
        indexed: Instant::now(),
        full: false,
        reach: false,
        cap_at: Instant::now(),
        peek: false,
        under: None,
        lone: false,
        save_at: None,
        clock: String::new(),
        tick: Instant::now(),
        ear: Default::default(),
        rings: vec![],
        trial: None,
        toned: None,
        hub: drive::Hub::new(tx.clone()),
        asked_tv: None,
        many: unsafe { GetSystemMetrics(SM_CMONITORS) },
        quit: false,
        px: (w, h),
        plug: ptx,
        local: vec![],
        mod_news: 0,
        mod_drawn: [0; 2],
        covers: vec![],
        setup: false,
        asked: None,
        queue: Default::default(),
        active_at: Instant::now(),
        beat: beat(),
        warmed: 0,
        rested: false,
        checked: None,
        sf_tried: false,
        born: Instant::now(),
        help: Default::default(),
        way: Default::default(),
        keep: Default::default(),
        home: Mon { x: 0, y: 0, w, h, s },
        mon: Mon { x: 0, y: 0, w, h, s },
        desks: Default::default(),
        saving: None,
        leaving: None,
        places: Default::default(),
        reel: None,
        later: None,
        shot_n: 0,
    };
    mark("shell");
    sh.dress();
    if sh.cx.th.stock {
        desk::keep(None)
    }
    desk::keeper_start();
    if !sh.cx.cfg.setup_done {
        // begin in whatever mode Windows is already in
        if sysinfo::reg_dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0) {
            sh.cx.cfg.mode = Mode::Dark;
            sh.cx.th = Theme::new(&sh.cx.cfg)
        }
        sh.begin_setup()
    } else if sh.cx.cfg.boot_screen && std::env::args().any(|a| a == "--startup") {
        sh.setup = true;
        watch::SETUP.store(true, Relaxed);
        sh.begin_boot(boot::Boot::startup());
        if sh.cx.cfg.sound_boot && !sh.cx.cfg.quiet() {
            crate::sound::play("boot")
        }
    }
    mark("dressed");
    sh.cx.sys.wayfarer = wayfarer::find();
    let w = sh.cx.sys.wayfarer.path.clone();
    sh.cx.cfg.pin_core(w.as_deref());
    sh.cx.sys.perf.log = crate::undo::load();
    perf::stop();
    wobble::mend();
    mark("before survey");
    perf::survey(tx.clone());
    if sh.cx.th.stock {
        // look like Windows does right now
        sh.cx.cfg.mode = if sysinfo::reg_dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0) { Mode::Dark } else { Mode::Light };
        sh.cx.th = Theme::new(&sh.cx.cfg);
        desk::keep(None);
        sh.own_icon(true)
    }
    sh.wallpaper();
    if !sh.cx.th.stock {
        desk::set_dark(sh.cx.th.dark)
    }
    mark("wallpaper");
    if !sh.setup {
        sh.layout();
        mark("made");
        // the bar and the Dock are on the screen before anything else gets going
        for desk in [false, true] {
            for n in 0..sh.panes.len() {
                if matches!(sh.panes[n].v, V::Desktop(_)) == desk && sh.due(&sh.panes[n]) { sh.frame(n) }
            }
        }
    }
    mark("layout");
    sh.reserve();
    sh.takeover();
    sh.hold();
    if sh.cx.cfg.setup_done {
        std::thread::spawn(|| {
            shellio::com();
            startup::register();
            install::once();
            install::renamed()
        });
        sh.noises();
        sh.hub.send(drive::Do::Set(sh.cx.cfg.drive.clone()));
        crate::sealed::begin();
        if crate::sender::known() {
            sh.isender();
        }
    }
    mark("taken over");
    if let Some((t, b)) = update::went_back() {
        tx.send(Upd::Tell(t, b))
    }
    spotlight::build_index(sh.index.clone());
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(150));
        let d = crate::config::Config::load().trash_days;
        if d > 0 { sweep_trash(d) }
        std::thread::sleep(Duration::from_secs(6 * 3600))
    });
    *apps::GOT.lock().unwrap() = sh.cx.cfg.got.clone();
    let list: Arc<Mutex<Arc<Vec<App>>>> = Default::default();
    let (l2, t2) = (list.clone(), tx.clone());
    std::thread::spawn(move || loop {
        let v = Arc::new(apps::installed());
        let new = { *l2.lock().unwrap() != v };
        if new {
            *l2.lock().unwrap() = v.clone();
            t2.send(Upd::Apps(v))
        }
        std::thread::sleep(Duration::from_secs(60));
    });
    mark("index");
    sysinfo::spawn(tx.clone());
    sh.guard_settings();
    shield::start(tx.clone());
    let t = tx.clone();
    let _ = terminal::WAKE.set(Box::new(move || t.wake()));
    watch::spawn(tx, list, (M * s) as i32);
    watch::keyboard();
    // SS_OPEN=maps opens one of our apps right away, for tests and pictures
    if let Ok(a) = std::env::var("SS_OPEN") {
        crate::sealed::peek();
        for a in a.split(',') {
            sh.exec(if let Some(p) = a.strip_prefix("movie:") { Cmd::App("movie".into(), p.into()) } else if let Some(p) = a.strip_prefix("settings:") { Cmd::Settings(p.into()) } else if a == "settings" { Cmd::Settings("Desktop & Dock".into()) } else if a == "diagnostics" { Cmd::Diagnose } else if a == "join" { Cmd::App("join".into(), String::new()) } else if let Some(p) = a.strip_prefix("finder:") { Cmd::Finder(p.into()) } else if a.contains('\\') { Cmd::Open(a.into()) } else { Cmd::Launch(a.into(), String::new()) }, 0)
        }
    }
    voices::spawn(sh.tx.clone());
    ears::spawn(sh.tx.clone());
    {
        let tx = sh.tx.clone();
        crate::handoff::start(&views::window::pc_name(&sh.cx), sh.cx.sys.battery.is_some(), Box::new(move || tx.send(Upd::Do(Cmd::App("drop".into(), "ask".into())))));
    }
    mark("ready");
    let _ = shellio::ASK.set(sh.tx.clone());
    sh.run(rx);
    sh.stage_end();
    sh.desks_end();
    if let Some(r) = sh.reel.take() {
        r.stop();
        r.wait()
    }
    crate::sender::close();
    // Windows' desktop comes back behind the goodbye page
    live::want(Default::default());
    if silent::ON.load(Relaxed) {
        silent::switch(false)
    }
    sh.own_icon(false);
    desk::keeper_stop();
    desk::restore();
    std::thread::sleep(Duration::from_millis(250));
    let leaving = sh.leaving;
    drop(sh);
    if let Some(wipe) = leaving {
        startup::leave(wipe)
    }
}
/// Erases what has been in the Trash for longer than the person wants.
fn sweep_trash(days: u32) {
    let l: Vec<std::path::PathBuf> = shellio::trash_items().into_iter().map(|t| t.1.into()).collect();
    crate::kinds::sweep(&l, days, crate::clock::millis() / 1000);
}
/// The shell asks to be started again, as it does after an update.
const AGAIN: i32 = 75;
/// Starts the shell and brings Windows back if it crashes or hangs.
fn guard() {
    unsafe {
        let m = CreateMutexW(None, true, w!("Local\\SimpleShellGuard"));
        if m.is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        std::mem::forget(m);
        let _ = RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_F12.0 as u32);
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let mut crashes: Vec<Instant> = vec![];
    let spare = exe.with_file_name("simple-shell.old.exe");
    // the startup screen belongs to signing in, not to a restart after a crash
    let mut first = std::env::args().any(|a| a == "--startup");
    loop {
        let mut c = std::process::Command::new(&exe);
        c.arg("--shell");
        if std::mem::take(&mut first) {
            c.arg("--startup");
        }
        let Ok(mut child) = c.spawn() else { return };
        let (mut hung, mut n, mut code) = (0, 0, 0);
        let born = Instant::now();
        loop {
            if let Ok(Some(c)) = child.try_wait() {
                code = c.code().unwrap_or(1);
                break;
            }
            unsafe {
                MsgWaitForMultipleObjectsEx(None, 400, QS_ALLINPUT, MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0));
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_HOTKEY {
                        // emergency exit: works even when the shell itself is stuck
                        let _ = child.kill();
                        let _ = child.wait();
                        return desk::restore();
                    }
                }
                n += 1;
                if n % 8 == 0 {
                    if let Ok(h) = FindWindowW(w!("SimpleShell.catch"), None) {
                        let r = SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 3000, None);
                        hung = if r.0 == 0 { hung + 1 } else { 0 };
                        if hung >= 3 {
                            let _ = child.kill();
                        }
                    }
                }
            }
        }
        // A clean quit puts the desktop back and removes its record. Exit codes can't be
        // trusted for this: a process killed from outside may report success.
        // One that fails before it has touched anything says so with its code, and only counts right after an update.
        let stillborn = code != 0 && spare.exists() && born.elapsed() < Duration::from_secs(60);
        if !desk::altered() && !stillborn && code != AGAIN {
            return;
        }
        if code == AGAIN {
            continue;
        }
        crashes.retain(|t| t.elapsed() < Duration::from_secs(60));
        crashes.push(Instant::now());
        // a bad update: twice is enough to go back to the version before it
        if crashes.len() >= 2 && spare.exists() && update::go_back(&exe) {
            crashes.clear();
            continue;
        }
        if crashes.len() >= 3 {
            // something is persistently wrong: hand the desktop back rather than loop
            return desk::restore();
        }
    }
}
fn hex(c: crate::gfx::Col) -> u32 { (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32 }
pub fn main() {
    let a: Vec<String> = std::env::args().collect();
    // programs for the Mac run in a process of their own, before anything of the shell begins
    match a.get(1).map(|s| s.as_str()) {
        Some("--ferry") if a.len() > 2 => std::process::exit(ferry::ship(&a[2..])),
        Some("--ferry-look") if a.len() > 2 => std::process::exit(ferry::inspect(&a[2])),
        _ => {}
    }
    if let Some(c) = crate::sse::chore(&a) {
        std::process::exit(c)
    }
    crate::sse::ASIDE.store(true, std::sync::atomic::Ordering::Relaxed);
    match a.get(1).map(|s| s.as_str()) {
        Some("--restore") => {
            shellio::com();
            let _ = update::lock_image(None);
            desk::restore()
        }
        // these two run as administrator, after Windows has asked
        Some("--tweak") => std::process::exit(perf::helper(&a[2..])),
        Some("--repair-app") => std::process::exit(std::env::args().nth(2).map_or(1, |p| shield::helper(&p))),
        Some("--uninstall") => startup::asked(),
        Some("--choose") => std::process::exit(a.get(2).map_or(1, |p| choose::hand(p, a.get(3).map_or("", |s| s)))),
        Some("--install") => std::process::exit(install::quiet()),
        Some("--clean") => std::process::exit(crate::clean::helper(&a[2..])),
        Some("--install-windows-updates") => std::process::exit(update::helper()),
        Some("--sign-in-task") => std::process::exit(update::early_helper(a.get(2).map_or(false, |x| x == "on"), a.get(3).map_or("", |x| x))),
        Some("--shell") => {
            if a.iter().any(|x| x == "--test-menu") {
                skin::demo()
            }
            shell()
        }
        _ if install::due() => {
            if install::show() {
                guard()
            }
        }
        _ => guard(),
    }
}

/// The language Windows speaks, as far as it matters here.
fn system_tongue() -> &'static str {
    match unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff { 0x0c => "fr", 0x19 => "ru", _ => "en" }
}
