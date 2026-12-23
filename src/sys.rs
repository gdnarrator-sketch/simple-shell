//! Live system state shown by the shell, and the commands views can issue.
use crate::config::{Config, Pin};
use crate::gfx::Pixmap;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Win {
    pub id: isize,
    pub title: String,
    pub key: String,
    pub exe: String,
    pub app: String,
    pub min: bool,
    pub rect: (i32, i32, i32, i32),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub key: String,
    pub name: String,
    pub path: String,
    pub exe: String,
}
impl App {
    pub fn pin(&self) -> Pin {
        Pin { key: self.key.clone(), name: self.name.clone(), path: self.path.clone() }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub ssid: String,
    pub bars: u8,
    pub secure: bool,
    pub connected: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    pub on: bool,
    pub ssid: String,
    pub bars: u8,
    pub nets: Vec<Net>,
}
#[derive(Clone, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub art: Option<Arc<Pixmap>>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub time: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub root: String,
    pub name: String,
    pub total: u64,
    pub free: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Host {
    pub computer: String,
    pub user: String,
    pub cpu: String,
    pub ram: String,
    pub os: String,
    pub screen: String,
}
#[derive(Clone, Default)]
pub struct Sys {
    pub volume: f32,
    pub muted: bool,
    pub audio: bool,
    pub outputs: Vec<(String, String, bool)>,
    pub brightness: Option<f32>,
    pub wifi: Option<Wifi>,
    pub bluetooth: Option<bool>,
    pub battery: Option<(u8, bool)>,
    pub online: bool,
    pub media: Option<Media>,
    pub notes: Vec<Note>,
    pub notes_ok: bool,
    pub windows: Vec<Win>,
    pub apps: Arc<Vec<App>>,
    pub active: isize,
    pub active_app: String,
    pub active_menu: Vec<Item>,
    pub cpu: f32,
    pub mem: f32,
    pub drives: Vec<Drive>,
    pub host: Host,
    pub trash: u32,
    pub cpu_hist: Vec<f32>,
    pub mem_hist: Vec<f32>,
    pub cores: u32,
    pub procs: Vec<Proc>,
    pub plugins: Vec<crate::plugins::Info>,
    pub plug: Vec<crate::plugins::Out>,
    pub update: Update,
    pub shield: Shield,
    pub plug_hits: (String, Vec<crate::plugins::Hit>),
    pub tray: Vec<TrayIcon>,
    pub perf: Perf,
    pub wayfarer: Wayfarer,
}
/// An icon another app keeps in the tray.
#[derive(Clone)]
pub struct TrayIcon {
    pub id: u32,
    pub tip: String,
    pub icon: Option<Arc<Pixmap>>,
    pub hidden: bool,
}
impl PartialEq for TrayIcon {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id && self.tip == o.tip && self.hidden == o.hidden && self.icon.as_ref().map(Arc::as_ptr) == o.icon.as_ref().map(Arc::as_ptr)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrayAct {
    Click,
    Double,
    Menu,
}
/// The performance page: which tweaks are on, and what this computer is.
#[derive(Clone, Default, PartialEq)]
pub struct Perf {
    pub read: bool,
    pub on: Vec<(&'static str, bool)>,
    pub busy: bool,
    pub ram_gb: f32,
    pub gpu: String,
    pub gpu_mb: u32,
    /// Why lite mode suits this computer, if it does
    pub low: Option<String>,
    /// A full-screen game has the computer to itself right now
    pub gaming: bool,
    pub reboot: bool,
}
impl Perf {
    pub fn is(&self, id: &str) -> bool {
        self.on.iter().any(|x| x.0 == id && x.1)
    }
}
#[derive(Clone, Default, PartialEq)]
pub struct Wayfarer {
    /// Where it is installed, if it is
    pub path: Option<String>,
    /// The Firefox edition came along with this copy of Simple Shell
    pub bundled: bool,
    pub edition: String,
    pub busy: Option<f32>,
    pub error: String,
}
/// Something in quarantine.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Boxed {
    pub id: String,
    pub name: String,
    pub from: String,
    pub why: Vec<String>,
    pub at: i64,
    pub when: String,
    pub size: u64,
    pub sha: String,
}
/// A file that needs a decision.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doubt {
    pub path: String,
    pub name: String,
    pub why: String,
    pub sha: String,
    /// Can be repaired rather than taken away
    pub changed: bool,
}
/// Where Simple Shell Defender stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shield {
    pub boxed: Vec<Boxed>,
    /// Waiting for a decision
    pub open: Vec<Doubt>,
    pub log: Vec<(String, String)>,
    /// Files looked at so far
    pub checked: u64,
    /// While checking folders: how many files, and which one now
    pub scan: Option<(u32, String)>,
    /// How the last such check ended
    pub last: String,
    /// Windows' own antivirus and firewall, where known
    pub antivirus: Option<bool>,
    pub firewall: Option<bool>,
    /// A VirusTotal key is stored
    pub key: bool,
    pub key_note: String,
    /// Apps that may change the system without a question
    pub trusted: Vec<String>,
}
/// What can be asked of Simple Shell Defender.
#[derive(Clone, Debug, PartialEq)]
pub enum Guard {
    Refresh,
    /// These files and folders, or the usual places when empty
    Scan(Vec<String>),
    StopScan,
    /// Goes through installed apps for anything added to them
    ScanApps,
    /// Takes out what was added to an app
    Cure(String),
    Box(String),
    /// fingerprint, name
    Keep(String, String),
    OpenAnyway(String, String),
    /// Opens an app that may change the system: program, arguments, folder, and whether to ask again next time
    Trust(String, String, String, bool),
    Distrust(String),
    Restore(String),
    Delete(String),
    Key(String),
    DropStart(String),
    Starts,
    Seen,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpState {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Working,
    Failed(String),
}
/// Where updates stand, for Simple Shell itself and for Windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Update {
    pub state: UpState,
    pub version: String,
    pub notes: String,
    pub size: u64,
    pub checked: String,
    pub pct: f32,
    pub msg: String,
    pub win: UpState,
    /// Titles of the Windows updates on offer
    pub list: Vec<String>,
    pub windows_busy: bool,
    pub reboot: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub exe: String,
    pub cpu: f32,
    pub mem: u64,
    pub threads: u32,
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tile {
    Left,
    Right,
    Top,
    Bottom,
    Fill,
    Center,
    Tl,
    Tr,
    Bl,
    Br,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Popup {
    Menu(String, Vec<Item>, (f32, f32, bool)),
    Control,
    Notifications,
    Spotlight,
    Launchpad,
    MissionControl,
    About,
    /// title, body, confirm label, action
    Alert(String, String, String, Box<Cmd>),
    /// The same with a third way: title, body, confirm label, action, other label, other action
    Choice(String, String, String, Box<Cmd>, String, Box<Cmd>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Volume(f32),
    Mute(bool),
    Output(String),
    Brightness(f32),
    Wifi(bool),
    Bluetooth(bool),
    PlayPause,
    Next,
    Prev,
    Launch(String, String),
    Open(String),
    OpenWith(String),
    Uri(String),
    Activate(isize),
    Minimize(isize),
    CloseWin(isize),
    Zoom(isize),
    Tile(isize, Tile),
    HideApp(String),
    QuitApp(String),
    ShowAll,
    MinimizeAll,
    Finder(String),
    Settings(String),
    Show(Popup),
    Dismiss,
    MenuCommand(isize, u32),
    Keys(Vec<u8>),
    Lock,
    Sleep,
    Restart,
    Shutdown,
    LogOut,
    EmptyTrash,
    DismissNote(u32),
    ClearNotes,
    Pin(Pin),
    Unpin(String),
    MovePin(String, usize),
    ConfigChanged,
    PickWallpaper,
    TaskManager,
    WindowsTaskbar,
    SysMon,
    /// pid, force
    Kill(u32, bool),
    PluginAct(String, String),
    PluginFind(String),
    PluginInstall,
    PluginFolder,
    PluginReload,
    PluginRemove(String),
    PluginNew,
    CopyText(String),
    /// Opens the documentation at a page
    Docs(String),
    ModOn(String),
    ModOff(String),
    ModInstall,
    ModFolder,
    ModReload,
    ModRemove(String),
    /// True for a theme made from the current customization
    ModNew(bool),
    SetupDone,
    SetupAgain,
    ClassicMenus(bool),
    MakeFolder(String),
    TrashFiles(Vec<String>),
    ClipFiles(Vec<String>, bool),
    PasteInto(String),
    /// Asks first
    QuitShell,
    QuitNow,
    Tray(u32, TrayAct, (i32, i32)),
    /// Turns performance tweaks on or off, by id
    PerfSet(Vec<(&'static str, bool)>),
    PerfRead,
    /// Installs an edition of Wayfarer: "firefox" or "chromium"
    WayfarerGet(String),
    WayfarerOpen,
    CloseExplorer,
    BootDone,
    BootPreview,
    UpdateCheck,
    UpdateInstall,
    WinUpdCheck,
    WinUpdInstall,
    /// Put our picture on Windows' own lock screen, or put the old one back
    LockImage(bool),
    /// Register the sign-in task (asks for administrator approval)
    EarlyStart(bool),
    /// Posted back to the Finder window that opened a context menu
    FinderAct(String),
    DragWindow,
    Guard(Guard),
    /// One of Simple Shell's own apps, and what to open in it
    App(String, String),
    /// The command line new terminal tabs start
    TermShell(String),
    /// Experimental builds on or off
    Channel(bool),
}

/// A menu entry.
#[allow(unpredictable_function_pointer_comparisons)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub label: String,
    pub icon: String,
    pub keys: String,
    pub off: bool,
    pub check: bool,
    pub sep: bool,
    pub head: bool,
    pub sub: Vec<Item>,
    pub cmd: Option<Box<Cmd>>,
    pub set: Option<fn(&mut Config)>,
}
impl Item {
    pub fn new(l: &str, c: Cmd) -> Item {
        Item { label: l.into(), cmd: Some(Box::new(c)), ..Default::default() }
    }
    pub fn off(l: &str) -> Item {
        Item { label: l.into(), off: true, ..Default::default() }
    }
    pub fn sep() -> Item {
        Item { sep: true, ..Default::default() }
    }
    pub fn head(l: &str) -> Item {
        Item { label: l.into(), head: true, off: true, ..Default::default() }
    }
    pub fn sub(l: &str, s: Vec<Item>) -> Item {
        Item { label: l.into(), sub: s, ..Default::default() }
    }
    pub fn set(l: &str, f: fn(&mut Config)) -> Item {
        Item { label: l.into(), set: Some(f), ..Default::default() }
    }
    pub fn k(mut self, k: &str) -> Item {
        self.keys = k.into();
        self
    }
    pub fn i(mut self, k: &str) -> Item {
        self.icon = k.into();
        self
    }
    pub fn on(mut self, c: bool) -> Item {
        self.check = c;
        self
    }
    pub fn dis(mut self, c: bool) -> Item {
        self.off = c;
        self
    }
}
