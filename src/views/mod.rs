pub mod install;
pub mod account;
pub mod boot;
pub mod control;
pub mod clips;
pub mod clock;
pub mod folder;
pub mod stage;
pub mod shot;
pub mod markup;
pub mod zones;
pub mod diag;
pub mod dock;
pub mod finder;
pub mod hud;
pub mod island;
pub mod launchpad;
pub mod menu;
pub mod menubar;
pub mod news;
pub mod notify;
pub mod settings;
pub mod spotlight;
pub mod switcher;
pub mod widgets;
pub mod window;
pub mod desktop;
pub mod movie;
pub mod panel;
pub mod player;
pub mod paint;
#[cfg(not(target_arch = "wasm32"))]
pub mod drop;
pub mod airs;
pub mod peek;
pub mod join;
pub mod post;
#[cfg(not(target_arch = "wasm32"))]
pub mod edit;
#[cfg(not(target_arch = "wasm32"))]
pub mod suite;
pub mod press;
pub mod sender;
pub mod setup;
pub mod start;
pub mod sysmon;
pub mod flyout;
pub mod docs;
pub mod mint;
pub mod modview;

/// Two little monitors, for the Windows 7 network flyout.
fn icons7_net(ui: &mut crate::ui::Ui, q: crate::gfx::R) {
    use crate::gfx::r;
    crate::icons::pc(ui.c, r(q.x, q.y, q.w * 0.72, q.w * 0.72));
    crate::icons::pc(ui.c, r(q.x + q.w * 0.32, q.y + q.w * 0.30, q.w * 0.72, q.w * 0.72));
}
pub mod maps;
pub mod space;
#[cfg(not(target_arch = "wasm32"))]
pub mod sse;
pub mod store;
pub mod stranger;
pub mod verlogo;
pub mod terminal;
pub mod tray;
