pub mod install;
pub mod account;
pub mod boot;
pub mod control;
pub mod crossing;
pub mod clips;
pub mod clock;
pub mod folder;
pub mod stage;
pub mod shot;
pub mod markup;
pub mod zones;
pub mod diag;
pub mod dock;
pub mod rain;
pub mod what;
pub mod ribbon;
#[cfg(not(target_arch = "wasm32"))]
pub mod packing;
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
pub mod ears;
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
pub mod choose;
pub mod stranger;
pub mod verlogo;
pub mod terminal;
pub mod tray;

/// Draws one of the panels that open often, out of sight and one per call, so that its letters, symbols and shadows are
/// there when somebody opens it. False when there is nothing left.
#[cfg(not(target_arch = "wasm32"))]
pub fn warm(cx: &mut crate::ui::Cx, n: usize) -> bool {
    use crate::gfx::*;
    use crate::ui::*;
    let s = cx.scale;
    let had = cx.cmds.len();
    let mut show = |cx: &mut Cx, b: R, f: &mut dyn FnMut(&mut Ui)| {
        let mut c = Canvas::lean((b.w * s).ceil().max(1.) as u32, (b.h * s).ceil().max(1.) as u32, s);
        c.origin(b.x, b.y);
        let (i, mut m, bd) = (Input::default(), Mem::default(), cx.wall.clone());
        for _ in 0..2 {
            c.clear();
            let mut u = Ui::new(&mut c, &i, &mut m, cx, 0.016, bd.clone());
            f(&mut u);
            u.finish();
            c.flush_to(&mut |_, _| {});
            cx.icons.pump();
        }
    };
    let mac = cx.th.fam == crate::config::Fam::Mac;
    let more = match n {
        0 if mac => { let mut v = control::Control::open(); let b = v.bounds(cx); show(cx, b, &mut |u| v.draw(u)); true }
        1 if mac => {
            let l = menubar::app_menus(cx);
            if let Some(m) = l.get(1) { let mut v = menu::Menu::new("m:1", m.1.clone(), (120. * s, 30. * s, false), cx); let b = v.bounds(); show(cx, b, &mut |u| v.draw(u)) }
            true
        }
        2 if mac => { let mut v = menu::Menu::new("m:logo", menubar::logo_menu(cx), (10. * s, 30. * s, false), cx); let b = v.bounds(); show(cx, b, &mut |u| v.draw(u)); true }
        3 if mac => { let mut v = spotlight::Spotlight::new(Default::default()); let b = v.bounds(cx); show(cx, b, &mut |u| v.draw(u)); true }
        4 => { let mut v = notify::Notify::default(); let b = v.bounds(cx); show(cx, b, &mut |u| v.draw(u)); true }
        0..=3 => true,
        _ => false,
    };
    // whatever they wanted to have done is not wanted yet
    cx.cmds.truncate(had);
    more
}
