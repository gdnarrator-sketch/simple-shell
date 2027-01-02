//! Live system state shown by the shell, and the commands views can issue.
use crate::config::{Config, Pin};
use crate::gfx::Pixmap;
use std::sync::Arc;

/// Chosen in the question before a restart: Windows opens those apps again that asked for it.
pub static REOPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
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
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Net {
    pub ssid: String,
    pub bars: u8,
    pub secure: bool,
    pub connected: bool,
    /// Joined before
    pub known: bool,
    /// Such as "WPA2 Personal"
    pub kind: String,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Wifi {
    pub on: bool,
    pub ssid: String,
    pub bars: u8,
    pub nets: Vec<Net>,
    /// Every network this PC knows, near or not, and how it is guarded
    pub known: Vec<(String, String)>,
    /// The adapter's own number
    pub mac: String,
    /// This PC as a hotspot for others: whether it is on, its name, and how many use it
    pub hotspot: Option<(bool, String, u32)>,
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    #[serde(skip)]
    pub art: Option<Arc<Pixmap>>,
    /// Where the song was, in seconds, when that was read, and how long it is. 0 when the player doesn't say
    pub pos: f32,
    #[serde(skip)]
    pub read: Option<std::time::Instant>,
    pub len: f32,
    pub seek: bool,
}
impl Media {
    /// Where the song is by now.
    pub fn at(&self) -> f32 {
        let run = if self.playing { self.read.map_or(0., |r| r.elapsed().as_secs_f32()) } else { 0. };
        (self.pos + run).min(self.len.max(0.))
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub time: String,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Drive {
    pub root: String,
    pub name: String,
    pub total: u64,
    pub free: u64,
    /// Can be taken out
    pub out: bool,
}
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Host {
    pub computer: String,
    pub user: String,
    pub cpu: String,
    pub ram: String,
    pub os: String,
    pub screen: String,
    /// What the maker calls this computer, and who that is
    pub model: String,
    pub maker: String,
}
/// A display, and what it can do.
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Screen {
    pub id: String,
    pub name: String,
    /// Part of a laptop
    pub own: bool,
    pub main: bool,
    pub w: u32,
    pub h: u32,
    pub rate: u32,
    /// From the fastest to the slowest
    pub rates: Vec<u32>,
    /// In percent: now, what Windows recommends, and every step there is
    pub scale: u32,
    pub best: u32,
    pub scales: Vec<u32>,
    /// Every size the display takes, in its own points, the largest first
    pub sizes: Vec<(u32, u32)>,
    /// None if it can't do it
    pub hdr: Option<bool>,
    pub nits: u32,
    /// More colors than sRGB has
    pub wide: bool,
    /// Follows the light in the room; None without a sensor
    pub adapts: Option<bool>,
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Sys {
    pub screens: Vec<Screen>,
    pub drive: crate::drive::Stand,
    pub volume: f32,
    pub muted: bool,
    pub audio: bool,
    pub outputs: Vec<(String, String, bool)>,
    pub voices: Vec<Voice>,
    pub brightness: Option<f32>,
    pub wifi: Option<Wifi>,
    pub bluetooth: Option<bool>,
    /// What belongs to this PC over Bluetooth
    pub gear: Vec<crate::ears::Gear>,
    pub battery: Option<(u8, bool)>,
    pub online: bool,
    pub media: Option<Media>,
    #[serde(skip)]
    pub notes: Vec<Note>,
    pub notes_ok: bool,
    /// What listens or looks right now: true for the camera, and the app's name
    pub using: Vec<(bool, String)>,
    /// The apps that send notifications: Windows' name for each, ours, and 0 banners, 1 only collected, 2 none
    pub note_apps: Vec<(String, String, u8)>,
    /// Every app by key and name, for lists to choose from
    pub known: Vec<(String, String)>,
    /// The last days in front of the screen
    pub spent: crate::ways::Spent,
    #[serde(skip)]
    pub windows: Vec<Win>,
    #[serde(skip)]
    pub apps: Arc<Vec<App>>,
    // numbers of windows stay outside of our sealed apps, which count with fewer digits
    #[serde(skip)]
    pub active: isize,
    pub active_app: String,
    #[serde(skip)]
    pub active_menu: Vec<Item>,
    /// Days since an app in the Dock was last opened
    pub unused: std::collections::HashMap<String, u16>,
    /// An app in full screen lies behind the bar, not the wallpaper
    pub covered: bool,
    /// A window lies where the bar is
    pub under_bar: bool,
    /// The screen is being recorded
    pub filming: bool,
    pub cpu: f32,
    pub mem: f32,
    pub drives: Vec<Drive>,
    /// What fills the first disk, by kind, and whether that is all of it
    pub kinds: Vec<(String, u64)>,
    pub weighed: bool,
    pub host: Host,
    pub trash: u32,
    #[serde(skip)]
    pub cpu_hist: Vec<f32>,
    #[serde(skip)]
    pub mem_hist: Vec<f32>,
    pub cores: u32,
    #[serde(skip)]
    pub procs: Vec<Proc>,
    pub plugins: Vec<crate::plugins::Info>,
    #[serde(skip)]
    pub plug: Vec<crate::plugins::Out>,
    pub update: Update,
    pub shield: Shield,
    #[serde(skip)]
    pub plug_hits: (String, Vec<crate::plugins::Hit>),
    #[serde(skip)]
    pub tray: Vec<TrayIcon>,
    pub perf: Perf,
    /// The way to the internet, as it was last measured
    pub line: crate::line::Line,
    pub wayfarer: Wayfarer,
    pub starts: Vec<StartApp>,
    /// The desktops, by name and with their windows, and the one that is seen
    #[serde(skip)]
    pub desks: Vec<(String, Vec<Win>)>,
    pub desk: usize,
    /// Windows kept in front
    #[serde(skip)]
    pub on_top: Vec<isize>,
    /// Messages waiting in iSender
    pub unread: u32,
}
/// An app that plays sound, with a volume of its own.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Voice {
    pub key: String,
    pub name: String,
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
}
/// A switch somebody changed: its number, which one, what to, when, and whether that was taken back.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Change {
    pub n: u32,
    pub id: String,
    pub to: bool,
    pub at: i64,
    pub back: bool,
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
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum TrayAct {
    Click,
    Double,
    Menu,
}
/// The performance page: which tweaks are on, and what this computer is.
#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Perf {
    pub read: bool,
    #[serde(with = "names")]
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
    /// The memory modules, as far as the PC says
    pub mem: Vec<crate::spare::Stick>,
    /// What was changed, the latest first
    pub log: Vec<Change>,
}
impl Perf {
    pub fn is(&self, id: &str) -> bool {
        self.on.iter().any(|x| x.0 == id && x.1)
    }
}
#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Wayfarer {
    /// Where it is installed, if it is
    pub path: Option<String>,
    /// The Firefox edition came along with this copy of SimpleOS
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
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Doubt {
    pub path: String,
    pub name: String,
    pub why: String,
    pub sha: String,
    /// Can be repaired rather than taken away
    pub changed: bool,
}
/// An app that could open a file.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PickApp { pub name: String, pub key: String, pub icon: String, pub about: String, /** what `ChooseWith` gets */ pub how: String, /** says itself that it opens such files */ pub good: bool, /** can be set for good */ pub keeps: bool }
/// A file, and the apps for it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pick { pub path: String, pub name: String, pub ext: String, pub apps: Vec<PickApp>, /** no app was set until now */ pub new: bool, pub keeps: bool }
/// A downloaded program that nobody has signed, about to open for the first time.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Stranger {
    pub path: String,
    pub name: String,
    pub sha: String,
    /// The website it came from, where that is known
    pub from: String,
    pub size: u64,
}
/// Where SimpleOS Defender stands.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
/// What can be asked of SimpleOS Defender.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// Opens a program nobody has signed; it isn't asked about again: path, fingerprint
    Meet(String, String),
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
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum UpState {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Working,
    Failed(String),
}
/// Where updates stand, for SimpleOS itself and for Windows.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Popup {
    Menu(String, Vec<Item>, (f32, f32, bool)),
    Control,
    Notifications,
    Spotlight,
    Launchpad,
    MissionControl,
    About,
    /// What the last update brought
    News,
    /// title, body, confirm label, action
    Alert(String, String, String, Box<Cmd>),
    /// The same with a third way: title, body, confirm label, action, other label, other action
    Choice(String, String, String, Box<Cmd>, String, Box<Cmd>),
    Stranger(Box<Stranger>),
    /// Which app should open a file
    Choose(Box<Pick>),
    /// An app for the Mac wants to open
    MacApp(Box<crate::crossing::MacRun>),
    /// What was copied lately
    Clips,
    /// The networks around here, under the sign in the bar that ends there
    Networks(f32),
    /// Headphones, under their sign in the bar
    Ears(f32),
    /// A folder in the Dock, above this point
    Folder(String, (f32, f32)),
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Cmd {
    Volume(f32),
    Mute(bool),
    Output(String),
    Brightness(f32),
    Wifi(bool),
    Bluetooth(bool),
    /// Connects one of the PC's Bluetooth things, or lets it go
    Gear(String, bool),
    PlayPause,
    /// Goes to a second of the song
    Seek(f32),
    Next,
    Prev,
    Launch(String, String),
    Open(String),
    OpenWith(String),
    /// Opens a file with the app that was picked there, for good if it says so
    ChooseWith(String, String, bool),
    /// Looks for an app on the PC first
    ChooseOther(String, bool),
    /// Opens an app for the Mac; with true the options are always shown
    MacApp(String, bool),
    MacStart(Box<crate::crossing::MacRun>),
    /// Starts something as administrator; Windows asks
    Elevate(String),
    /// Starts the account engine, for its page
    Account,
    /// Leaves the account on this PC
    AccountOut,
    /// Whose settings count when two PCs meet: true for the other one's
    SyncPick(bool),
    /// Fetches a free typeface or emoji, by name
    FontGet(String),
    Uri(String),
    Activate(isize),
    Minimize(isize),
    CloseWin(isize),
    Zoom(isize),
    Tile(isize, Tile),
    HideApp(String),
    /// Every app but this one
    HideOthers(String),
    QuitApp(String),
    /// Ctrl+Q: the app in front, then the next, and in the end the question whether to sign out
    QuitFront,
    /// Looks whether everything is well, and shows it
    Diagnose,
    /// Tries to solve what Diagnostics has found
    Mend,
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
    /// Asks for a picture file: "icon:<app>", "wall" or "wall-dark", with "mk-" in front for the Theme Maker
    Picture(String),
    IconReset(String),
    /// Asks for a folder and matches its pictures to apps by name
    /// Asks for an icon pack: a .zip, or a folder when false
    IconPack(bool),
    /// Opens the Theme Maker, with a theme of theirs or nothing
    Maker(String),
    /// Asks for a theme file and opens it there
    ThemeOpen,
    ThemeOn(String),
    ThemeDelete(String),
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
    PerfSet(#[serde(with = "names")] Vec<(&'static str, bool)>),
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
    /// One of SimpleOS's own apps, and what to open in it
    App(String, String),
    /// The command line new terminal tabs start
    TermShell(String),
    /// Cleans these kinds of leftovers
    Clean(#[serde(with = "words")] Vec<&'static str>),
    /// Reads what opens by itself at sign-in, and turns one of them on or off
    Starts,
    StartSet(String, bool),
    Backup,
    Restore,
    ResetAll,
    /// True to delete the settings too
    Uninstall(bool),
    /// The dark screen with the time, now
    Aod,
    /// Keeps a window in front of the others, or lets it go
    OnTop(isize, bool),
    /// Experimental builds on or off
    Channel(bool),
    /// The volume of one app, and whether it is silent
    AppVolume(String, f32),
    AppMute(String, bool),
    /// Something from the clipboard history: "paste", "copy", "pin", "drop" or "clear"
    Clip(u32, String),
    /// Puts a pin into another one's folder, making one if need be
    PinInto(String, String),
    /// Takes a pin out of a folder, back into the Dock
    PinOut(String, String),
    FolderName(String, String),
    /// Remembers the windows as they are, brings them back, or forgets them
    SetSave(String),
    SetOpen(usize),
    SetDrop(usize),
    /// Stage Manager on or off
    Stage(bool),
    StageApp(String, bool),
    /// The screenshot tool, or one kind right away: "area", "window", "screen", "record"; or a picture to draw on
    Shot(String),
    /// Takes back a change of a switch, or everything since then
    Undo(u32, bool),
    /// What a corner of the screen does
    Corner(usize, String),
}

/// A change to the settings, behind a menu entry. Entries made by one of our sealed apps are only known by number
/// out here; the app makes the change itself when it gets the number back.
#[allow(unpredictable_function_pointer_comparisons)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Here(fn(&mut Config)),
    There(u32),
}
impl serde::Serialize for Set {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(match self { Set::Here(f) => *f as usize as u32, Set::There(n) => *n })
    }
}
impl<'de> serde::Deserialize<'de> for Set {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Set, D::Error> {
        u32::deserialize(d).map(Set::There)
    }
}
/// The names of switches are part of the program; ones that come in from elsewhere are looked up among them.
fn known(s: &str) -> Option<&'static str> {
    crate::perf::ALL.iter().map(|t| t.id).chain(crate::clean::ALL.iter().map(|t| t.id)).find(|x| *x == s)
}
mod names {
    use serde::{Deserialize, Serialize};
    pub fn serialize<S: serde::Serializer>(v: &Vec<(&'static str, bool)>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<(&'static str, bool)>, D::Error> {
        Ok(Vec::<(String, bool)>::deserialize(d)?.into_iter().filter_map(|(n, b)| Some((super::known(&n)?, b))).collect())
    }
}
mod words {
    use serde::{Deserialize, Serialize};
    pub fn serialize<S: serde::Serializer>(v: &Vec<&'static str>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<&'static str>, D::Error> {
        Ok(Vec::<String>::deserialize(d)?.iter().filter_map(|n| super::known(n)).collect())
    }
}

/// A menu entry.
#[allow(unpredictable_function_pointer_comparisons)]
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
    pub set: Option<Set>,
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
        Item { label: l.into(), set: Some(Set::Here(f)), ..Default::default() }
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

/// Something that opens by itself at sign-in.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StartApp {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub on: bool,
    /// For every account, so it takes an administrator to change
    pub pc: bool,
}
/// The apps that come with SimpleOS, besides the file manager, Settings and System Monitor.
/// What comes with SimpleOS and is always as new as SimpleOS itself.
pub const CORE: &[&str] = &["finder", "settings", "isender", "maps", "terminal", "sysmon", "space", "maker", "docs", "calc", "clock", "mail", "press", "paint", "themestore", "notes", "reminders", "calendar", "contacts", "weather", "text", "shortcuts", "music", "photos", "reader", "passwords", "voice", "camera", "games", "tips", "design", "cut", "store", "video", "drop"];
/// Ours that are only there once somebody got them from the App Store.
pub const EXTRAS: &[&str] = &["design", "cut"];
pub const APPS: &[(&str, &str)] = &[("terminal", "Terminal"), ("maps", "Maps"), ("space", "Disk Map"), ("clock", "Clock"), ("mail", "Mail"), ("press", "News"), ("paint", "Simple Paint"), ("isender", "iSender"), ("calc", "Calculator"), ("shortcuts", "Shortcuts"), ("notes", "Notes"), ("reminders", "Reminders"), ("calendar", "Calendar"), ("contacts", "Contacts"), ("weather", "Weather"), ("text", "Text Editor"), ("music", "Music"), ("photos", "Photos"), ("reader", "Reader"), ("passwords", "Passwords"), ("voice", "Recorder"), ("camera", "Camera"), ("games", "Games"), ("tips", "Tips"), ("design", "Simple Design"), ("cut", "Simple Cut Professional"), ("store", "App Store"), ("video", "Simple Player"), ("drop", "Simple Drop"), ("themestore", "Theme Store")];
/// The serial number in what a computer's firmware says about it (SMBIOS): the fourth text of the block about the system.
pub fn serial(mut b: &[u8]) -> Option<String> {
    while b.len() > 4 {
        let (kind, len) = (b[0], b[1] as usize);
        if len < 4 || len > b.len() { return None }
        let texts = &b[len..];
        // its texts follow, each ended by a zero, and all of them by another
        let end = texts.windows(2).position(|w| w == [0, 0])? + 2;
        if kind == 1 && len > 7 {
            let n = b[7] as usize;
            let s = String::from_utf8_lossy(texts[..end].split(|c| *c == 0).nth(n.checked_sub(1)?)?).trim().to_string();
            let low = s.to_lowercase();
            return (s.len() > 3 && !["system serial", "to be filled", "default string", "o.e.m.", "none", "not specified", "123456789"].iter().any(|b| low.contains(b)) && s.chars().any(|c| c != '0')).then_some(s)
        }
        b = &texts[end..]
    }
    None
}
#[cfg(test)]
mod serials {
    #[test]
    fn found_in_firmware() {
        let mut b = vec![0u8, 5, 0, 0, 1];
        b.extend(b"Maker\0\0");
        let one = |s: &[u8]| { let mut v = b.clone(); v.extend([1, 8, 1, 0, 1, 2, 3, 4]); v.extend(b"Dell\0Tower\01.0\0"); v.extend(s); v.extend(b"\0\0"); v.extend([127, 4, 0, 0, 0, 0]); v };
        assert_eq!(super::serial(&one(b"7XK42Q3")).as_deref(), Some("7XK42Q3"));
        assert_eq!(super::serial(&one(b"To be filled by O.E.M.")), None);
        assert_eq!(super::serial(&b), None);
        assert_eq!(super::serial(&[1, 200, 0, 0, 0]), None);
    }
}

/// A name for an app that is only known by the one Windows has for it.
pub fn said_app(id: &str) -> String {
    let t = id.split('!').next().unwrap_or(id).split('_').next().unwrap_or(id);
    let t = t.rsplit(['\\', '/']).next().unwrap_or(t).trim_end_matches(".exe");
    let t = if t.contains(' ') { t } else { t.rsplit('.').next().unwrap_or(t) };
    // words that were written together
    let mut o = String::new();
    let mut low = false;
    for c in t.chars() {
        if c.is_uppercase() && low { o.push(' ') }
        low = c.is_lowercase();
        o.push(if c == '-' { ' ' } else { c })
    }
    o.trim().to_string()
}
#[cfg(test)]
mod said_tests {
    #[test]
    fn names_from_windows() {
        assert_eq!(super::said_app("Microsoft.WindowsStore_8wekyb3d8bbwe!App"), "Windows Store");
        assert_eq!(super::said_app("com.squirrel.Discord.Discord"), "Discord");
        assert_eq!(super::said_app("{1AC14E77}\\cmd.exe"), "cmd");
    }
}
