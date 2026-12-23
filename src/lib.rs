//! Simple Shell: a desktop shell for Windows and macOS that can look like either, or like Linux.
//! Everything except `win` and `mac` is platform independent and can be rendered off-screen.
pub mod config;
pub mod cure;
pub mod docs;
pub mod maps;
pub mod mods;
pub mod tweak;
pub mod gfx;
pub mod record;
pub mod heic;
pub mod icons;
pub mod live;
pub mod perf;
pub mod pack;
pub mod plat;
pub mod plugins;
#[cfg(unix)]
pub mod pty;
#[cfg(windows)]
#[path = "win/pty.rs"]
pub mod pty;
pub mod shield;
pub mod sys;
pub mod term;
pub mod theme;
pub mod ui;
pub mod update;
pub mod views;
pub mod wallpaper;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(windows)]
pub mod win;
pub mod wobble;
