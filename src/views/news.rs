//! What's New: a small box that opens once after an update, dressed as the look you use.
use super::window::{bar, begin, end, lights_at};
use crate::config::{Fam, Look};
use crate::gfx::*;
use crate::sys::Cmd;
use crate::theme::Theme;
use crate::ui::*;

/// The looks this version brings along.
const LOOKS: [Look; 9] = [Look::Monterey, Look::BigSur, Look::Catalina, Look::Mojave, Look::HighSierra, Look::Sierra, Look::ElCapitan, Look::Yosemite, Look::Mavericks];
/// The rest of it, one short line each.
const REST: [(&str, &str); 7] = [
    ("app-window", "UI Overhauls"),
    ("message-circle", "iSender and Simple Accounts"),
    ("paintbrush", "Theme Maker"),
    ("refresh-cw", "Convert File on Right-Click"),
    ("hard-drive", "Disk Map and Clean Up"),
    ("moon-star", "Always On Display and Dynamic Island"),
    ("wrench", "Bug Fixes"),
];
/// For people who already have 0.7.
const SMALL: [(&str, &str); 6] = [
    ("stethoscope", "Run Diagnostics, in Our Menu"),
    ("keyboard", "Ctrl+Q Quits the App in Front"),
    ("shield-check", "No More Spam in iSender"),
    ("message-circle", "Write as iSender, for the Team"),
    ("app-window", "Our Apps and Wayfarer in the Dock"),
    ("wrench", "Bug Fixes"),
];
/// What is new for whoever comes from this version.
fn rows(from: &str) -> Vec<(&'static str, String)> {
    if from.starts_with("0.7.") {
        return SMALL.iter().map(|x| (x.0, x.1.to_string())).collect();
    }
    std::iter::once(("palette", format!("{} Themes Added to macOS", LOOKS.len()))).chain(REST.iter().map(|x| (x.0, x.1.to_string()))).collect()
}
const PAGE: &str = "https://github.com/gdnarrator-sketch/simple-shell/blob/main/CHANGELOG.md";
const HERO: f32 = 124.;
const ROW: f32 = 25.;

#[derive(Default)]
pub struct News;
impl News {
    /// Looks with a title bar of their own get one above the picture.
    fn strip(th: &Theme) -> f32 {
        if th.fam != Fam::Mac { 34. } else if th.flat() { 22. } else { 0. }
    }
    pub fn size(th: &Theme, from: &str) -> (f32, f32) {
        (340., Self::strip(th) + HERO + 74. + rows(from).len() as f32 * ROW + 76.)
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, ui.i.focused, if th.prefs_grid { th.pane } else { th.win });
        let top = Self::strip(&th);
        // your wallpaper, as the lid of the box
        let hero = r(q.x, q.y + top, q.w, HERO);
        let full = ui.bd.full.as_ref().map(|f| f.0.clone());
        let pic = full.unwrap_or_else(|| super::settings::wall_thumb(ui.cx, th.look, th.dark));
        ui.c.cover(&pic, hero, 0.);
        ui.c.rr_grad(hero, 0., Col::BLACK.a(0.), Col::BLACK.a(0.22), false);
        ui.c.rect(r(hero.x, hero.bottom() - 0.6, hero.w, 0.6), Col::BLACK.a(0.18));
        // the mark jumps in
        let t = ui.anim_from(hid("newsl", 0), 0., 1., 6.);
        let s = 84. * (0.72 + 0.28 * t);
        let b = R::center(hero.cx(), hero.cy() + if top == 0. { 4. } else { 0. } + 10. * (1. - t), s, s);
        ui.c.shadow(b.inset(s * 0.1), s * 0.2, 20., 7., Col::BLACK.a(0.38 * t));
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "about", "", "", b, t, st, dk);
        // the window's own buttons
        let act = if th.fam != Fam::Mac {
            ui.c.rect(r(q.x, q.y, q.w, top), th.toolbar);
            ui.c.text(r(q.x + 14., q.y, q.w - 120., top), "What's New", F(12.5, if th.fam == Fam::Gnome { BOLD } else { REG }), th.text, if th.fam == Fam::Win7 || th.eleven || th.fam == Fam::Win10 { Al::L } else { Al::C });
            ui.buttons(q, q.y + top / 2., ui.i.focused, false)
        } else if th.flat() {
            let b = r(q.x, q.y, q.w, top);
            bar(ui, b);
            super::settings::grid::title(ui, b, "What's New", "", th.text.a(0.85));
            ui.lights(q.x + 8., q.y + 11., ui.i.focused)
        } else {
            let (x, y) = lights_at(&th);
            ui.lights(q.x + x.min(16.), q.y + y.min(20.), ui.i.focused)
        };
        // ---- the words
        let mut y = hero.bottom() + 15.;
        ui.c.text(r(q.x, y, q.w, 26.), &format!("Simple Shell {}", crate::update::pretty(crate::update::VERSION)), F(20., BOLD), th.text, Al::C);
        ui.c.text(r(q.x, y + 26., q.w, 16.), "Here's what's new", F(12.5, REG), th.text2, Al::C);
        y += 59.;
        for (i, (icon, t)) in rows(&ui.cx.cfg.came_from).iter().enumerate() {
            // one after the other
            let k = ((ui.anim_from(hid("newsr", 0), 0., 1., 3.) * 1.9 - i as f32 * 0.11) / 0.55).clamp(0., 1.);
            let x = q.x + 34. - 10. * (1. - k);
            ui.c.sym_w(icon, x + 9., y + ROW / 2., 16.5, th.accent.a(k), 2.1);
            ui.c.text(r(x + 29., y, q.right() - x - 40., ROW), t, F(13., REG), th.text.a(k), Al::L);
            y += ROW;
        }
        // ---- the way out
        let bh = if th.liquid { 30. } else if th.fam == Fam::Mac { 24. } else { 30. };
        let bw = (q.w - 2. * 24. - 10.) / 2.;
        let by = q.bottom() - 22. - bh;
        if ui.button(hid("newsa", 0), r(q.x + 24., by, bw, bh), "All Changes…", false) {
            ui.cx.send(Cmd::Uri(PAGE.into()))
        }
        let done = ui.button(hid("newsc", 0), r(q.x + 34. + bw, by, bw, bh), "Continue", true) || ui.key(Key::Enter) || ui.key(Key::Esc);
        end(ui, q);
        if done { 1 } else { act }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_line_has_its_picture() {
        for (i, _) in REST.iter().chain(&SMALL) {
            assert!(crate::gfx::has_sym(i), "{i}")
        }
        assert!(LOOKS.iter().all(|l| Look::ALL.contains(l)));
    }
}
