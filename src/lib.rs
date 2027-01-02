//! SimpleOS: a desktop shell for Windows and macOS that can look like either, or like Linux.
//! Everything except `win` and `mac` is platform independent and can be rendered off-screen.
#![deny(unreachable_patterns)]
pub mod backup;
pub mod bomb;
pub mod bridge;
pub mod clock;
pub mod clocks;
#[cfg(target_arch = "wasm32")]
pub mod guest;
#[cfg(not(target_arch = "wasm32"))]
pub mod sealed;
pub mod clean;
pub mod config;
pub mod clips;
pub mod corners;
pub mod convert;
pub mod diag;
pub mod disk;
pub mod cure;
pub mod custom;
pub mod docs;
pub mod beneath;
pub mod wifi;
pub mod line;
pub mod spare;
pub mod drive;
pub mod maps;
pub mod mods;
pub mod tweak;
pub mod emoji;
pub mod film;
pub mod fonts;
#[cfg(not(target_arch = "wasm32"))]
pub mod dmg;
pub mod macshelf;
pub mod gfx;
pub mod record;
pub mod heic;
pub mod helper;
pub mod vault;
pub mod icons;
pub mod live;
pub mod looks;
pub mod perf;
pub mod images;
pub mod crossing;
pub mod pack;
pub mod pictures;
#[cfg(not(target_arch = "wasm32"))]
pub mod design;
#[cfg(not(target_arch = "wasm32"))]
pub mod cut;
#[cfg(not(target_arch = "wasm32"))]
pub mod room;
#[cfg(not(target_arch = "wasm32"))]
pub mod handoff;
#[cfg(not(target_arch = "wasm32"))]
pub mod peers;
#[cfg(not(target_arch = "wasm32"))]
pub mod fetch;
#[cfg(not(target_arch = "wasm32"))]
pub mod market;
#[cfg(not(target_arch = "wasm32"))]
pub mod kinds;
pub mod paint;
pub mod plat;
pub mod post;
pub mod press;
pub mod plugins;
#[cfg(unix)]
pub mod pty;
#[cfg(windows)]
#[path = "win/pty.rs"]
pub mod pty;
/// There are no other programs inside the box.
#[cfg(target_arch = "wasm32")]
pub mod pty {
    pub struct Pty;
    pub fn shells() -> Vec<(String, String)> {
        vec![]
    }
    impl Pty {
        pub fn open(_: &str, _: &str, _: u16, _: u16, _: impl FnMut(&[u8]) + Send + 'static) -> Result<Pty, String> {
            Err(String::new())
        }
        pub fn write(&mut self, _: &[u8]) {}
        pub fn resize(&self, _: u16, _: u16) {}
        pub fn ended(&mut self) -> bool {
            true
        }
    }
}
pub mod sender;
pub mod shield;
pub mod sound;
#[cfg(not(target_arch = "wasm32"))]
pub mod sse;
pub mod sync;
#[cfg(not(target_arch = "wasm32"))]
pub mod pdf;
#[cfg(not(target_arch = "wasm32"))]
pub mod games;
pub mod sys;
#[cfg(not(target_arch = "wasm32"))]
pub mod tags;
pub mod term;
pub mod theme;
pub mod tiles;
pub mod ui;
pub mod undo;
pub mod zones;
pub mod update;
pub mod views;
pub mod weather;
pub mod wallpaper;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(windows)]
pub mod win;
pub mod wobble;
pub mod ways;
pub mod ribbon;
pub mod what;
#[cfg(not(target_arch = "wasm32"))]
pub mod deskpack;
pub mod labels;
pub mod spaces;
pub mod shelves;
pub mod ears;
pub mod tongue;
