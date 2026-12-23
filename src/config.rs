use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Look {
    GoldenGate,
    Tahoe,
    Sequoia,
    Sonoma,
    Ventura,
    Plasma,
    Gnome,
    Win10,
    Win7,
    Win11,
    Cinnamon,
    Mate,
    /// Windows' own desktop, untouched, with Simple Shell working behind it
    Default,
}
/// Which desktop's conventions a theme follows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fam {
    Mac,
    Plasma,
    Gnome,
    Win10,
    Win7,
}
impl Fam {
    /// One panel along the bottom instead of a menu bar and Dock
    pub fn panel(self) -> bool {
        matches!(self, Fam::Plasma | Fam::Win10 | Fam::Win7)
    }
}
impl Look {
    #[cfg(windows)]
    pub const ALL: &'static [Look] = &[Look::GoldenGate, Look::Tahoe, Look::Sequoia, Look::Sonoma, Look::Ventura, Look::Plasma, Look::Gnome, Look::Cinnamon, Look::Mate, Look::Win11, Look::Win10, Look::Win7, Look::Default];
    #[cfg(not(windows))]
    pub const ALL: &'static [Look] = &[Look::GoldenGate, Look::Tahoe, Look::Sequoia, Look::Sonoma, Look::Ventura, Look::Plasma, Look::Gnome, Look::Cinnamon, Look::Mate, Look::Win11, Look::Win10, Look::Win7];
    pub fn fam(self) -> Fam {
        match self {
            // Cinnamon and MATE share Plasma's bones: see Theme::cin and Theme::mate
            Look::Plasma | Look::Cinnamon | Look::Mate => Fam::Plasma,
            Look::Gnome => Fam::Gnome,
            Look::Win10 | Look::Win11 | Look::Default => Fam::Win10,
            Look::Win7 => Fam::Win7,
            _ => Fam::Mac,
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Look::GoldenGate => "macOS 27",
            Look::Tahoe => "macOS 26",
            Look::Sequoia => "macOS 15",
            Look::Sonoma => "macOS 14",
            Look::Ventura => "macOS 13",
            Look::Plasma => "KDE desktop",
            Look::Gnome => "Linux desktop",
            Look::Win10 => "Flat and familiar",
            Look::Win7 => "Glass and gloss",
            Look::Win11 => "Centered and rounded",
            Look::Cinnamon => "Linux Mint's desktop",
            Look::Mate => "Classic Linux desktop",
            Look::Default => "Windows' own desktop",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Look::GoldenGate => "Golden Gate",
            Look::Tahoe => "Tahoe",
            Look::Sequoia => "Sequoia",
            Look::Sonoma => "Sonoma",
            Look::Ventura => "Ventura",
            Look::Plasma => "Plasma",
            Look::Gnome => "GNOME",
            Look::Win10 => "Windows 10",
            Look::Win7 => "Windows 7",
            Look::Win11 => "Windows 11",
            Look::Cinnamon => "Cinnamon",
            Look::Mate => "MATE",
            Look::Default => "Default",
        }
    }
    pub fn version(self) -> &'static str {
        match self {
            Look::GoldenGate => "27",
            Look::Tahoe => "26",
            Look::Sequoia => "15",
            Look::Sonoma => "14",
            Look::Ventura => "13",
            Look::Plasma => "6",
            Look::Gnome => "49",
            Look::Win10 => "",
            Look::Cinnamon => "6",
            Look::Mate => "1.28",
            Look::Win7 | Look::Win11 | Look::Default => "",
        }
    }
}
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

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub look: Look,
    pub mode: Mode,
    pub accent: usize,
    /// 0 = ultra clear, 1 = fully tinted
    pub glass: f32,
    pub icon_style: IconStyle,
    /// Wallpaper: None follows the theme; otherwise a built-in name or a file path
    pub wallpaper: Option<String>,
    pub dock_size: f32,
    pub dock_mag: bool,
    pub dock_mag_size: f32,
    pub dock_pos: DockPos,
    pub dock_autohide: bool,
    pub dock_indicators: bool,
    pub dock_recents: bool,
    pub dock_bounce: bool,
    pub minimize_effect_genie: bool,
    pub dock_pins: Vec<Pin>,
    pub pins_seeded: bool,
    pub menubar_autohide: bool,
    pub menubar_background: bool,
    pub battery_percent: bool,
    pub show_wifi: bool,
    pub show_sound: bool,
    pub show_search: bool,
    pub clock_24h: bool,
    pub clock_seconds: bool,
    pub clock_date: bool,
    pub mac_titlebars: bool,
    pub titlebar_exclude: Vec<String>,
    pub mac_shortcuts: bool,
    pub hide_desktop_icons: bool,
    pub pause_in_games: bool,
    pub reduce_motion: bool,
    pub focus: bool,
    /// Windows bend while they are dragged, and how much
    pub wobbly: bool,
    pub wobble: f32,
    /// Nothing pops up or pings, from any app
    pub silent: bool,
    pub launch_at_login: bool,
    pub finder_view: u8,
    pub finder_hidden: bool,
    pub finder_pathbar: bool,
    pub finder_extensions: bool,
    pub finder_icon_size: f32,
    // ---- Terminal
    pub term_size: f32,
    pub term_shell: String,
    /// Double-clicking an archive unpacks it
    pub archives_own: bool,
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
    // ---- taking over from Windows
    /// Answer the apps that look for the Windows taskbar, tray icons included
    pub own_tray: bool,
    /// Also close Explorer's desktop while the shell runs
    pub close_explorer: bool,
    pub win_keys: bool,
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
    /// Offer experimental builds instead of finished ones
    pub update_test: bool,
    // ---- Simple Shell Defender
    pub guard_on: bool,
    pub guard_startup: bool,
    /// Opened apps get no administrator rights without a yes
    pub guard_apps: bool,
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
            glass: 0.45,
            icon_style: IconStyle::Default,
            wallpaper: None,
            dock_size: 52.,
            dock_mag: true,
            dock_mag_size: 86.,
            dock_pos: DockPos::Bottom,
            dock_autohide: false,
            dock_indicators: true,
            dock_recents: true,
            dock_bounce: true,
            minimize_effect_genie: true,
            dock_pins: vec![],
            pins_seeded: false,
            menubar_autohide: false,
            menubar_background: false,
            battery_percent: true,
            show_wifi: true,
            show_sound: true,
            show_search: true,
            clock_24h: false,
            clock_seconds: false,
            clock_date: true,
            mac_titlebars: true,
            titlebar_exclude: vec![],
            mac_shortcuts: true,
            hide_desktop_icons: false,
            pause_in_games: true,
            reduce_motion: false,
            focus: false,
            silent: false,
            wobbly: false,
            wobble: 0.6,
            launch_at_login: false,
            finder_view: 0,
            finder_hidden: false,
            finder_pathbar: true,
            finder_extensions: false,
            archives_own: true,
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
            own_tray: true,
            close_explorer: false,
            win_keys: true,
            own_osd: true,
            wayfarer_asked: false,
            boot_screen: true,
            boot_lock: true,
            lock_image: false,
            update_repo: option_env!("SS_REPO").unwrap_or("").into(),
            update_auto: true,
            seen_version: String::new(),
            update_test: false,
            guard_on: true,
            guard_startup: true,
            guard_apps: true,
            guard_online: false,
            mac_hide_dock: true,
            mac_app_menus: true,
            mac_keep_clear: true,
            plugins: vec![],
            mods: vec![],
            tweak: Default::default(),
            mod_tweak: Default::default(),
            mod_wallpaper: None,
        }
    }
}
pub fn dir() -> PathBuf {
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
    pub fn load() -> Config {
        let mut c = std::fs::read_to_string(dir().join("config.json")).map_or_else(|_| Config::default(), |s| Config::read(&s));
        if c.seen_version != crate::update::VERSION {
            // whoever starts a test build wants the next one too
            c.update_test |= crate::update::testing();
            c.seen_version = crate::update::VERSION.into()
        }
        c
    }
    /// Reads settings, leaving out any this version doesn't know. Going back to an older version keeps the rest.
    pub fn read(s: &str) -> Config {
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
                let h = chrono::Local::now().hour();
                !(7..19).contains(&h)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_from_a_newer_version_are_kept_where_possible() {
        let c = Config::read(r#"{"look":"Hologram","user_name":"Xan","setup_done":true,"dock_size":"huge","something_new":[1]}"#);
        assert_eq!((c.user_name.as_str(), c.setup_done, c.look, c.dock_size), ("Xan", true, Config::default().look, Config::default().dock_size));
        assert_eq!(Config::read("{broken"), Config::default());
    }
}
