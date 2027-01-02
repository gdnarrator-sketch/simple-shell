use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use crate::looks::{Fam, Look};
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Light,
    Dark,
    Auto,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum DockPos {
    Bottom,
    Left,
    Right,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum IconStyle {
    Default,
    Dark,
    Clear,
    Tinted,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pin {
    pub key: String,
    pub name: String,
    pub path: String,
}

/// Something on the desktop, by its place on the grid there.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget {
    pub kind: String,
    pub col: i32,
    pub row: i32,
}
/// Where the taskbar or panel is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PanelPos {
    Bottom,
    Top,
    /// Wherever `panel_at` says, over the windows
    Set,
}
/// When it gets out of the way.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PanelHide {
    Never,
    /// While a window fills the screen
    Filled,
    Always,
}
/// One of somebody's PCs.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pc {
    pub id: String,
    pub name: String,
    pub model: String,
    pub laptop: bool,
    /// The day it was last used, counted from 1970
    pub day: i64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub look: Look,
    pub mode: Mode,
    pub accent: usize,
    /// Apps that were asked to open at sign-in from the Dock
    pub login: Vec<String>,
    /// Say so when there are Wi-Fi networks but none this PC knows
    pub wifi_ask: bool,
    /// Headphones: music stops when one side is taken out
    pub ear_pause: bool,
    /// Their sign in the bar while they are connected
    pub show_ears: bool,
    /// This version goes in during the night
    pub tonight: String,
    /// After a restart, apps that can are opened again
    pub reopen: bool,
    /// Every app keeps a color of its own, as long as none is chosen
    pub multi: bool,
    /// Behind selected text: 0 automatic, then the accent colors, 9 for `mark_own`
    pub mark: usize,
    pub mark_own: [u8; 3],
    /// Folders: 0 automatic, then the accent colors, 9 for `folder_own`
    pub folder_color: usize,
    pub folder_own: [u8; 3],
    /// Symbols in sidebars: 0 small, 1 medium, 2 large
    pub side_size: u8,
    /// The color of Blades: 0 goes with the accent, then the accent colors, 9 for `blades_own`, 10 as it was painted
    pub blades: usize,
    pub blades_own: [u8; 3],
    /// Windows take on a breath of the wallpaper's color
    pub wall_tint: bool,
    /// Scroll bars: 0 by mouse or touchpad, 1 when scrolling, 2 always
    pub bars: u8,
    /// A click beside the handle: 0 goes on by a page, 1 to that spot
    pub bar_jump: bool,
    /// 0 = ultra clear, 1 = fully tinted
    pub glass: f32,
    /// How much of what is behind the glass is hidden, on top of the slider
    pub glass_veil: f32,
    /// A color for the glass: 0 none, 1 to 7 the usual ones, 8 their own
    pub glass_hue: u8,
    pub glass_own: String,
    /// Off: the looks made of Liquid Glass are drawn like the one in `flat_look`
    pub liquid_glass: bool,
    pub flat_look: Look,
    /// The looks that came from the Theme Store
    pub looks: Vec<Look>,
    /// The News app: country, sources, saved stories
    pub press: crate::press::Choice,
    /// The Clock app: cities, alarms, timers, the stopwatch
    pub clocks: crate::clocks::Clocks,
    pub drive: crate::drive::Setup,
    /// Mailboxes. Their passwords are in Windows' vault
    pub mail: Vec<crate::post::Account>,
    /// Sizes of the display as a list of numbers
    pub res_list: bool,
    /// White gets a little warmer towards the evening
    pub tone: bool,
    /// What a display that is connected shows: empty asks, or clone, extend, external, keep
    pub on_tv: String,
    pub icon_style: IconStyle,
    /// Light or dark, for clear and tinted icons
    pub icon_shade: Mode,
    /// 0 follows the accent
    pub icon_tint: usize,
    /// Wallpaper: None follows the theme; otherwise a built-in name or a file path
    pub wallpaper: Option<String>,
    /// Each look keeps a wallpaper of its own
    pub wall_each: bool,
    pub look_walls: std::collections::BTreeMap<String, String>,
    /// People's own icons: an app, and the name of a picture of ours. "logo" is the SimpleOS mark
    pub icons: std::collections::BTreeMap<String, String>,
    /// Pictures of their own that were used lately, newest first
    pub photos: Vec<String>,
    pub dock_size: f32,
    pub dock_mag: bool,
    pub dock_mag_size: f32,
    pub dock_pos: DockPos,
    pub dock_autohide: bool,
    /// The wheel over an icon changes how loud that app is
    pub dock_wheel: bool,
    /// An app's menu in the Dock begins with the documents it had open lately
    pub dock_docs: bool,
    /// Rain and snow on the Dock when it rains or snows outside
    pub rain: bool,
    /// Dust on apps nobody has opened for months
    pub dust: bool,
    /// The Time Ribbon writes down which apps and files are open. Only when somebody has said yes
    pub ribbon: bool,
    /// The Windows key and the question mark say what is under the pointer
    pub what: bool,
    /// Pictures of an app's windows while the pointer rests on its icon
    /// Windows that fill the screen go on under the Dock
    pub dock_over: bool,
    pub dock_peek: bool,
    /// They stand above the icon like a fan of cards
    pub dock_fan: bool,
    pub dock_indicators: bool,
    pub dock_recents: bool,
    pub dock_bounce: bool,
    pub minimize_effect_genie: bool,
    pub dock_pins: Vec<Pin>,
    pub pins_seeded: bool,
    /// Our own apps have been put into the Dock once. Whoever takes them out again keeps them out
    pub pins_core: bool,
    /// The bar goes away: 0 never, 1 when a window lies over its place, 2 always
    pub bar_hide: u8,
    /// In full screen it comes while the pointer is at the top edge
    pub bar_touch: bool,
    /// The bar is on every screen
    pub bar_all: bool,
    pub menubar_background: bool,
    pub battery_percent: bool,
    pub show_wifi: bool,
    /// The bar along the top, and the Dynamic Island; None goes by the look
    pub finder_bar: Option<bool>,
    pub island: Option<bool>,
    /// Hangs from the edge of the screen instead of floating
    pub island_notch: bool,
    pub panel_pos: PanelPos,
    /// The dark screen with the time, minutes until it comes, and what it shows
    pub aod: bool,
    pub aod_after: u32,
    /// What moves on the screen when nobody is there: a live scene, "Pictures", or nothing; after how many minutes
    pub saver: String,
    pub saver_after: u32,
    pub saver_clock: bool,
    /// Easier to see: no transparency, stronger lines and letters, other colors for the whole screen, and zoom keys
    pub solid: bool,
    pub contrast: bool,
    pub filter: u8,
    pub zoom: bool,
    pub aod_media: bool,
    pub aod_battery: bool,
    /// 0 is Sunday
    pub week_start: u32,
    pub awake: bool,
    /// What was thrown away is erased after so many days; 0 never
    pub trash_days: u32,
    /// Apps of ours that were got from the App Store
    pub got: Vec<String>,
    /// The App Store was put into the Dock once
    pub pins_store: bool,
    pub unplug: bool,
    /// Minutes between reminders to look up, or 0
    pub breaks: u32,
    pub scroll_volume: bool,
    /// "" goes with the look, "inter" is the built-in one, or one of `fonts::FREE`
    pub font: String,
    /// SF Pro from Apple: 0 nobody asked yet, 1 yes, 2 Inter is fine
    pub sf: u8,
    pub emoji_font: bool,
    /// Simple account: the same settings on every PC
    pub sync: bool,
    /// The PCs of this account, which tell each other about themselves with the settings
    pub pcs: Vec<Pc>,
    /// Which of them this one is
    pub pc_id: String,
    /// The people somebody calls family: key, and name with number
    pub family: Vec<(String, String)>,
    /// Apps that may know the account's name: id, and what they are called
    pub signed: Vec<(String, String)>,
    /// When the shell starts, for messages, and for what Windows has to say
    pub sound_boot: bool,
    pub sound_chat: bool,
    pub sound_system: bool,
    /// 0 is the top, 1 the bottom
    pub panel_at: f32,
    pub panel_hide: PanelHide,
    /// Buttons at the bottom of Control Center, in the Mac looks
    pub controls: Vec<String>,
    pub show_sound: bool,
    pub show_search: bool,
    pub clock_24h: bool,
    pub clock_seconds: bool,
    pub clock_date: bool,
    pub mac_titlebars: bool,
    pub titlebar_exclude: Vec<String>,
    pub mac_shortcuts: bool,
    /// What happens in each corner of the screen, see `corners`
    pub corners: [String; 4],
    /// Folders in the Dock: what is in the pin of that key
    pub dock_folders: std::collections::BTreeMap<String, Vec<Pin>>,
    /// Remembers what was copied, until the computer is turned off
    pub clips: bool,
    /// Zones appear while a window is dragged with Shift held, and which ones
    pub snap_zones: bool,
    pub snap_layout: u8,
    pub sets: Vec<crate::zones::Set>,
    /// Stage Manager: the app in use in the middle, the others at the side
    pub stage: bool,
    /// Several desktops: whether, what they are called, and which apps have one of their own (255 is all)
    pub desks: bool,
    pub desk_names: Vec<String>,
    pub desk_apps: std::collections::BTreeMap<String, u8>,
    /// Print Screen opens our screenshot tool
    pub shot_keys: bool,
    /// What the screenshot tool remembers
    pub shot: crate::views::shot::Habits,
    pub hide_desktop_icons: bool,
    /// Where the icons on the desktop begin: true for the left. None follows the look
    pub desktop_left: Option<bool>,
    /// Icons somebody has put somewhere: column from that side, and row
    pub desktop_places: std::collections::BTreeMap<String, (u16, u16)>,
    pub widgets: Vec<Widget>,
    /// The place the weather is shown for: its name, and where it is
    pub city: String,
    pub city_at: (f32, f32),
    pub fahrenheit: bool,
    /// What is on the sticky note
    pub sticky: String,
    pub pause_in_games: bool,
    pub reduce_motion: bool,
    pub focus: bool,
    /// Windows bend while they are dragged, and how much
    pub wobbly: bool,
    pub wobble: f32,
    /// Nothing pops up or pings, from any app
    pub silent: bool,
    /// Kinds of Focus, which one is on, whether it came by itself, and what it changed: the mode and the silence
    pub focuses: Vec<crate::ways::Mode>,
    pub focus_name: String,
    pub focus_own: bool,
    pub focus_was: Option<(Mode, bool)>,
    /// Counts how long each app is in front, and how many minutes a day some may have
    pub screen_time: bool,
    pub limits: std::collections::BTreeMap<String, u16>,
    pub limits_ask: bool,
    /// What Spotlight leaves out
    pub spot_off: Vec<String>,
    /// Short words and what they become
    pub words: Vec<(String, String)>,
    /// Shortcuts of several steps
    pub recipes: Vec<crate::ways::Recipe>,
    pub launch_at_login: bool,
    pub finder_view: u8,
    /// Folders that are shown in a way of their own
    pub finder_views: std::collections::BTreeMap<String, u8>,
    pub finder_hidden: bool,
    pub finder_pathbar: bool,
    pub finder_extensions: bool,
    pub finder_icon_size: f32,
    // ---- Terminal
    pub term_size: f32,
    pub term_shell: String,
    /// Double-clicking an archive unpacks it
    pub archives_own: bool,
    /// Archives from the internet are unpacked as soon as they are there
    pub unzip: bool,
    /// What was unpacked goes to the Trash
    pub unzip_bin: bool,
    /// Our Finder comes up when an app asks for a file
    pub finder_asks: bool,
    /// Our own question which app opens a file
    pub choose_own: bool,
    /// The language SimpleOS speaks: "en", "fr", "ru", or nothing to go with Windows
    pub tongue: String,
    // ---- setup
    pub setup_done: bool,
    pub user_name: String,
    pub pc_name: String,
    pub region: String,
    // ---- desktop integration
    pub skin_menus: bool,
    pub own_desktop: bool,
    pub sysmon_hotkey: bool,
    // ---- Plasma
    pub plasma_floating: bool,
    pub plasma_opacity: f32,
    pub plasma_labels: bool,
    pub plasma_height: f32,
    // ---- GNOME
    pub gnome_dash: bool,
    pub gnome_buttons: bool,
    pub gnome_hot_corner: bool,
    pub gnome_center_clock: bool,
    // ---- Windows 10
    pub w10_search: bool,
    pub w10_transparent: bool,
    pub w10_accent_bar: bool,
    pub w10_labels: bool,
    pub w10_ribbon: bool,
    // ---- Windows 7
    pub w7_glass: usize,
    pub w7_strength: f32,
    pub w7_labels: bool,
    pub w7_small: bool,
    // ---- Cinnamon and MATE
    pub cin_labels: bool,
    pub cin_height: f32,
    pub mate_bottom: bool,
    // ---- performance
    /// No animations, blur or live pictures. Wayfarer reads this too
    pub lite: bool,
    /// Decide `lite` from the hardware until the person chooses
    pub lite_auto: bool,
    /// A moving wallpaper, by name
    pub live: Option<String>,
    pub live_fps: u32,
    pub live_battery: bool,
    /// What happens while a full-screen game runs
    pub game_mode: bool,
    pub game_priority: bool,
    pub game_power: bool,
    pub game_quiet: bool,
    /// No looking for other networks meanwhile
    pub game_wifi: bool,
    // ---- taking over from Windows
    /// Answer the apps that look for the Windows taskbar, tray icons included
    pub own_tray: bool,
    /// Also close Explorer's desktop while the shell runs
    pub close_explorer: bool,
    pub win_keys: bool,
    /// Ctrl+Q quits the app in front, like Command-Q on a Mac
    pub ctrl_q: bool,
    pub own_osd: bool,
    // ---- Wayfarer
    pub wayfarer_asked: bool,
    // ---- startup and updates
    pub boot_screen: bool,
    pub boot_lock: bool,
    pub lock_image: bool,
    pub update_repo: String,
    pub update_auto: bool,
    /// The version that ran last
    pub seen_version: String,
    /// The version before the last update, so What's New only tells what really is
    pub came_from: String,
    /// An update hasn't been introduced yet
    pub news: bool,
    /// Offer experimental builds instead of finished ones
    pub update_test: bool,
    // ---- SimpleOS Defender
    pub guard_on: bool,
    pub guard_startup: bool,
    /// Opened apps get no administrator rights without a yes
    pub guard_apps: bool,
    /// Ask before a downloaded program that nobody has signed opens for the first time
    pub guard_unsigned: bool,
    /// Ask VirusTotal about new programs, with the person's own key
    pub guard_online: bool,
    // ---- on a Mac
    pub mac_hide_dock: bool,
    pub mac_app_menus: bool,
    pub mac_keep_clear: bool,
    // ---- plugins
    pub plugins: Vec<String>,
    // ---- mods and customization
    /// Switched on, in order: later ones win
    pub mods: Vec<String>,
    pub tweak: crate::tweak::Tweak,
    /// The theme of their own that is on, by file name, and what its choices replaced
    pub custom: String,
    pub before: serde_json::Map<String, serde_json::Value>,
    #[serde(skip)]
    pub over: Option<std::sync::Arc<crate::custom::Custom>>,
    /// What the mods in use ask for; never saved
    #[serde(skip)]
    pub mod_tweak: crate::tweak::Tweak,
    #[serde(skip)]
    pub mod_wallpaper: Option<String>,
}
impl Default for Config {
    fn default() -> Self {
        Config {
            look: Look::GoldenGate,
            mode: Mode::Light,
            accent: 0,
            glass: 0.5,
            glass_veil: 0.,
            glass_hue: 0,
            glass_own: "#3aa0a8".into(),
            liquid_glass: true,
            flat_look: Look::Sequoia,
            looks: vec![],
            press: Default::default(),
            clocks: Default::default(),
            drive: Default::default(),
            mail: vec![],
            res_list: false,
            tone: false,
            on_tv: String::new(),
            icon_style: IconStyle::Default,
            icon_shade: Mode::Auto,
            icon_tint: 0,
            login: vec![],
            wifi_ask: true,
            ear_pause: true,
            show_ears: true,
            tonight: String::new(),
            reopen: false,
            multi: true,
            mark: 0,
            mark_own: [90, 160, 255],
            folder_color: 0,
            folder_own: [90, 160, 255],
            side_size: 1,
            blades: 0,
            blades_own: [38, 128, 128],
            wall_tint: true,
            bars: 0,
            bar_jump: false,
            wallpaper: None,
            wall_each: true,
            look_walls: Default::default(),
            icons: Default::default(),
            photos: vec![],
            dock_size: 52.,
            dock_mag: true,
            dock_mag_size: 86.,
            dock_pos: DockPos::Bottom,
            dock_autohide: false,
            dock_wheel: true,
            dock_docs: true,
            rain: true,
            dust: true,
            ribbon: false,
            what: true,
            dock_over: true,
            dock_peek: false,
            dock_fan: false,
            dock_indicators: true,
            dock_recents: true,
            dock_bounce: true,
            minimize_effect_genie: true,
            dock_pins: vec![],
            pins_seeded: false,
            pins_core: false,
            bar_hide: 0,
            bar_touch: true,
            bar_all: true,
            menubar_background: false,
            battery_percent: true,
            show_wifi: true,
            finder_bar: None,
            island: None,
            island_notch: false,
            panel_pos: PanelPos::Bottom,
            aod: false,
            aod_after: 5,
            saver: String::new(),
            saver_after: 10,
            saver_clock: true,
            solid: false,
            contrast: false,
            filter: 0,
            zoom: true,
            aod_media: true,
            aod_battery: false,
            week_start: 0,
            awake: false,
            trash_days: 0,
            got: vec![],
            pins_store: false,
            unplug: false,
            breaks: 0,
            scroll_volume: true,
            font: String::new(),
            sf: 0,
            emoji_font: false,
            sync: false,
            pcs: vec![],
            pc_id: String::new(),
            family: vec![],
            signed: vec![],
            sound_boot: true,
            sound_chat: true,
            sound_system: true,
            panel_at: 0.5,
            panel_hide: PanelHide::Never,
            controls: ["shot", "night"].map(String::from).to_vec(),
            show_sound: true,
            show_search: true,
            clock_24h: false,
            clock_seconds: false,
            clock_date: true,
            mac_titlebars: true,
            titlebar_exclude: vec![],
            mac_shortcuts: true,
            widgets: vec![],
            city: String::new(),
            city_at: (0., 0.),
            fahrenheit: true,
            sticky: String::new(),
            corners: Default::default(),
            dock_folders: Default::default(),
            clips: false,
            snap_zones: true,
            snap_layout: 0,
            sets: vec![],
            stage: false,
            desks: true,
            desk_names: vec![],
            desk_apps: Default::default(),
            shot_keys: true,
            shot: Default::default(),
            hide_desktop_icons: false,
            desktop_left: None,
            desktop_places: Default::default(),
            pause_in_games: true,
            reduce_motion: false,
            focus: false,
            silent: false,
            focuses: vec![],
            focus_name: String::new(),
            focus_own: false,
            focus_was: None,
            screen_time: false,
            limits: Default::default(),
            limits_ask: false,
            spot_off: vec![],
            words: vec![],
            recipes: vec![],
            wobbly: false,
            wobble: 0.6,
            launch_at_login: false,
            finder_view: 0,
            finder_views: Default::default(),
            finder_hidden: false,
            finder_pathbar: false,
            finder_extensions: true,
            archives_own: true,
            unzip: false,
            unzip_bin: false,
            finder_asks: true,
            choose_own: true,
            tongue: String::new(),
            term_size: 13.,
            term_shell: String::new(),
            finder_icon_size: 64.,
            setup_done: false,
            user_name: String::new(),
            pc_name: String::new(),
            region: String::new(),
            skin_menus: true,
            own_desktop: true,
            sysmon_hotkey: true,
            plasma_floating: true,
            plasma_opacity: 0.86,
            plasma_labels: false,
            plasma_height: 46.,
            gnome_dash: false,
            gnome_buttons: false,
            gnome_hot_corner: true,
            gnome_center_clock: true,
            w10_search: true,
            w10_transparent: true,
            w10_accent_bar: false,
            w10_labels: false,
            w10_ribbon: true,
            w7_glass: 0,
            w7_strength: 0.45,
            w7_labels: false,
            w7_small: false,
            cin_labels: false,
            cin_height: 40.,
            mate_bottom: true,
            lite: false,
            lite_auto: true,
            live: None,
            live_fps: 30,
            live_battery: false,
            game_mode: true,
            game_priority: true,
            game_power: true,
            game_quiet: true,
            game_wifi: true,
            own_tray: true,
            close_explorer: false,
            win_keys: true,
            ctrl_q: true,
            own_osd: true,
            wayfarer_asked: false,
            boot_screen: true,
            boot_lock: true,
            lock_image: false,
            update_repo: option_env!("SS_REPO").unwrap_or("").into(),
            update_auto: true,
            seen_version: String::new(),
            came_from: String::new(),
            news: false,
            update_test: false,
            guard_on: true,
            guard_startup: true,
            guard_apps: true,
            guard_unsigned: true,
            guard_online: false,
            mac_hide_dock: true,
            mac_app_menus: true,
            mac_keep_clear: true,
            plugins: vec![],
            mods: vec![],
            tweak: Default::default(),
            custom: String::new(),
            before: Default::default(),
            over: None,
            mod_tweak: Default::default(),
            mod_wallpaper: None,
        }
    }
}
pub fn dir() -> PathBuf {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_text("home", "").unwrap_or_default().into();
    #[cfg(not(target_arch = "wasm32"))]
    here()
}
#[cfg(not(target_arch = "wasm32"))]
fn here() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Ok(h) = std::env::var("HOME") {
        let p = PathBuf::from(h).join("Library/Application Support/SimpleShell");
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let b = std::env::var("APPDATA").or_else(|_| std::env::var("TMPDIR")).unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into());
    let p = PathBuf::from(b).join("SimpleShell");
    let _ = std::fs::create_dir_all(&p);
    p
}
impl Config {
    /// The look everything is drawn in: the chosen one, unless its Liquid Glass is switched off.
    pub fn style(&self) -> Look {
        if self.glassy() && !self.liquid_glass && self.over.is_none() && self.flat_look.fam() == Fam::Mac { self.flat_look } else { self.look }
    }
    /// Whether the chosen look is one of those made of Liquid Glass.
    pub fn glassy(&self) -> bool {
        matches!(self.look, Look::GoldenGate | Look::Tahoe | Look::SimpleOS)
    }
    /// Every pinned app, also the ones in folders.
    pub fn pins(&self) -> impl Iterator<Item = &Pin> {
        self.dock_pins.iter().flat_map(|p| match self.dock_folders.get(&p.key) {
            Some(f) => f.iter().collect::<Vec<_>>(),
            None => vec![p],
        })
    }
    pub fn pinned(&self, k: &str) -> bool {
        self.pins().any(|p| p.key == k)
    }
    /// Drops one pin onto another: both end up in a folder, in the place of the second.
    pub fn fold(&mut self, k: &str, onto: &str) {
        let folder = |k: &str| k.starts_with("folder:");
        if k == onto || folder(k) || !self.dock_pins.iter().any(|p| p.key == onto) {
            return;
        }
        let Some(i) = self.dock_pins.iter().position(|p| p.key == k) else { return };
        let p = self.dock_pins.remove(i);
        if folder(onto) {
            return self.dock_folders.entry(onto.into()).or_default().push(p);
        }
        let n = (1..).find(|n| !self.dock_folders.contains_key(&format!("folder:{n}"))).unwrap_or(1);
        let key = format!("folder:{n}");
        let Some(t) = self.dock_pins.iter_mut().find(|p| p.key == onto) else { return };
        let first = std::mem::replace(t, Pin { key: key.clone(), name: "Folder".into(), path: String::new() });
        self.dock_folders.insert(key, vec![first, p]);
    }
    /// Takes one app out of its folder and puts it beside it, or all of them with "". A folder for one app is none.
    pub fn unfold(&mut self, f: &str, k: &str) {
        let Some(at) = self.dock_pins.iter().position(|p| p.key == f) else { return };
        let Some(l) = self.dock_folders.get_mut(f) else { return };
        let mut out: Vec<Pin> = if k.is_empty() { std::mem::take(l) } else { l.iter().position(|p| p.key == k).map(|i| l.remove(i)).into_iter().collect() };
        if l.len() < 2 {
            let rest = std::mem::take(l);
            self.dock_folders.remove(f);
            self.dock_pins.remove(at);
            let mut all = rest;
            all.append(&mut out);
            for (i, p) in all.into_iter().enumerate() {
                self.dock_pins.insert(at + i, p)
            }
        } else if let Some(p) = out.pop() {
            self.dock_pins.insert(at + 1, p)
        }
    }
    /// Takes an app out of the Dock, wherever it is there; a folder goes with everything in it.
    pub fn unpin(&mut self, k: &str) {
        self.dock_pins.retain(|p| p.key != k);
        self.dock_folders.remove(k);
        let in_folder: Vec<String> = self.dock_folders.iter().filter(|f| f.1.iter().any(|p| p.key == k)).map(|f| f.0.clone()).collect();
        for f in in_folder {
            self.unfold(&f, k);
            self.dock_pins.retain(|p| p.key != k)
        }
    }
    /// Puts the apps that come with SimpleOS into the Dock, once, and Wayfarer in front of them as soon as it is there.
    pub fn pin_core(&mut self, wayfarer: Option<&str>) {
        if let Some(p) = wayfarer.filter(|_| !self.pins_core) {
            if !self.dock_pins.iter().any(|x| x.name == "Wayfarer" || x.path.eq_ignore_ascii_case(p)) {
                self.dock_pins.insert(0, Pin { key: p.to_lowercase(), name: "Wayfarer".into(), path: p.into() })
            }
        }
        if !std::mem::replace(&mut self.pins_store, true) && !self.dock_pins.iter().any(|x| x.key == "store") { self.dock_pins.push(Pin { key: "store".into(), name: "App Store".into(), path: String::new() }) }
        if !self.pins_core {
            self.pins_core = true;
            for (k, n) in [("isender", "iSender"), ("maps", "Maps"), ("terminal", "Terminal"), ("space", "Disk Map"), ("sysmon", "System Monitor")] {
                if !self.dock_pins.iter().any(|x| x.key == k) {
                    self.dock_pins.push(Pin { key: k.into(), name: n.into(), path: String::new() })
                }
            }
        }
    }
    pub fn load() -> Config {
        let mut c = std::fs::read_to_string(dir().join("config.json")).map_or_else(|_| Config::default(), |s| Config::read(&s));
        if !c.custom.is_empty() {
            c.over = crate::custom::load(&c.custom).map(std::sync::Arc::new);
            if c.over.is_none() {
                crate::custom::leave(&mut c)
            }
        }
        if c.seen_version != crate::update::VERSION {
            // whoever starts a test build wants the next one too
            c.update_test |= crate::update::testing();
            c.news = c.setup_done;
            c.came_from = std::mem::replace(&mut c.seen_version, crate::update::VERSION.into())
        }
        c
    }
    /// Reads settings, leaving out any this version doesn't know. Going back to an older version keeps the rest.
    pub fn read(s: &str) -> Config {
        let mut c = Config::parse(s);
        // whoever comes from SimpleOS keeps the look they had
        c.take_look(c.look);
        c
    }
    /// Adds a look from the store, if it isn't here already.
    pub fn take_look(&mut self, l: Look) {
        if !l.built_in() && !self.looks.contains(&l) {
            self.looks.push(l)
        }
    }
    fn parse(s: &str) -> Config {
        if let Ok(c) = serde_json::from_str(s) {
            return c;
        }
        let Ok(serde_json::Value::Object(m)) = serde_json::from_str(s) else { return Config::default() };
        let mut good = serde_json::Map::new();
        for (k, v) in m {
            let one = serde_json::Value::Object([(k.clone(), v.clone())].into_iter().collect());
            if serde_json::from_value::<Config>(one).is_ok() {
                good.insert(k, v);
            }
        }
        serde_json::from_value(serde_json::Value::Object(good)).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let t = dir().join("config.json.tmp");
            if std::fs::write(&t, s).is_ok() {
                let _ = std::fs::rename(t, dir().join("config.json"));
            }
        }
    }
    /// No animations: asked for, or because of lite mode
    /// The one button for quiet: turns Focus on, or everything of the kind off.
    pub fn hush(&mut self) {
        if self.focus || self.silent { (self.focus, self.silent) = (false, false) } else { self.focus = true }
    }
    /// The wallpaper chosen, for this look or for all of them.
    pub fn wall(&self) -> Option<&String> {
        self.wallpaper.as_ref().or_else(|| self.look_walls.get(self.look.id()))
    }
    /// Chooses a wallpaper; None is the look's own.
    pub fn set_wall(&mut self, w: Option<String>) {
        if self.wall_each && self.custom.is_empty() {
            self.wallpaper = None;
            match w {
                Some(w) => drop(self.look_walls.insert(self.look.id().into(), w)),
                None => drop(self.look_walls.remove(self.look.id())),
            }
        } else {
            self.wallpaper = w
        }
    }
    /// The color the glass has, if any
    pub fn glass_ink(&self) -> Option<crate::gfx::Col> {
        match self.glass_hue { 0 => None, i @ 1..=7 => Some(crate::gfx::rgb(crate::theme::ACCENTS[i as usize].1)), _ => crate::tweak::hex(&self.glass_own) }
    }
    pub fn quiet(&self) -> bool {
        self.focus || self.silent
    }
    pub fn calm(&self) -> bool {
        self.reduce_motion || self.lite
    }
    pub fn dark(&self) -> bool {
        match self.mode {
            Mode::Light => false,
            Mode::Dark => true,
            Mode::Auto => {
                use chrono::Timelike;
                let h = crate::clock::now().hour();
                !(7..19).contains(&h)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_in_the_dock() {
        let p = |k: &str| Pin { key: k.into(), name: k.into(), path: String::new() };
        let mut c = Config { dock_pins: ["a", "b", "c", "d"].map(p).to_vec(), ..Default::default() };
        let keys = |c: &Config| c.dock_pins.iter().map(|p| p.key.clone()).collect::<Vec<_>>().join(" ");
        c.fold("d", "b");
        assert_eq!((keys(&c), c.pins().map(|p| p.key.clone()).collect::<String>()), ("a folder:1 c".into(), "abdc".into()));
        c.fold("a", "folder:1");
        assert_eq!((keys(&c), c.dock_folders["folder:1"].len(), c.pinned("a")), ("folder:1 c".into(), 3, true));
        // folders don't go into folders, and nothing goes into itself
        c.fold("folder:1", "c");
        c.fold("c", "c");
        assert_eq!(keys(&c), "folder:1 c");
        c.unfold("folder:1", "d");
        assert_eq!((keys(&c), c.dock_folders["folder:1"].len()), ("folder:1 d c".into(), 2));
        c.unpin("b");
        assert_eq!((keys(&c), c.dock_folders.len()), ("a d c".into(), 0));
        c.fold("c", "a");
        c.unfold("folder:1", "");
        assert_eq!(keys(&c), "a c d");
        c.fold("c", "a");
        c.unpin("folder:1");
        assert_eq!((keys(&c), c.dock_folders.len()), ("d".into(), 0));
    }
    #[test]
    fn settings_from_a_newer_version_are_kept_where_possible() {
        let c = Config::read(r#"{"look":"Hologram","user_name":"Xan","setup_done":true,"dock_size":"huge","something_new":[1]}"#);
        assert_eq!((c.user_name.as_str(), c.setup_done, c.look, c.dock_size), ("Xan", true, Config::default().look, Config::default().dock_size));
        assert_eq!(Config::read("{broken"), Config::default());
    }
}
