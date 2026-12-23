//! Simple Shell: a desktop shell for Windows and macOS that can look like either, or like Linux.
//! Everything except `win` and `mac` is platform independent and can be rendered off-screen.
pub mod backup;
pub mod bomb;
pub mod clean;
pub mod config;
pub mod convert;
pub mod diag;
pub mod disk;
pub mod cure;
pub mod custom;
pub mod docs;
pub mod maps;
pub mod mods;
pub mod tweak;
pub mod emoji;
pub mod fonts;
pub mod gfx;
pub mod record;
pub mod heic;
pub mod helper;
pub mod vault;
pub mod icons;
pub mod live;
pub mod looks;
pub mod perf;
pub mod pack;
pub mod pictures;
pub mod plat;
pub mod plugins;
#[cfg(unix)]
pub mod pty;
#[cfg(windows)]
#[path = "win/pty.rs"]
pub mod pty;
pub mod sender;
pub mod shield;
pub mod sound;
pub mod sync;
pub mod sys;
pub mod term;
pub mod theme;
pub mod tiles;
pub mod ui;
pub mod update;
pub mod views;
pub mod wallpaper;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(windows)]
pub mod win;
pub mod wobble;
