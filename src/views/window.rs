//! Shared chrome for the shell's own windows, plus alerts and the About box.
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::theme::*;
use crate::ui::*;

/// Transparent margin around windows that holds the shadow.
pub const M: f32 = 64.;

pub fn begin(ui: &mut Ui, w: f32, h: f32, focused: bool, bg: Col) -> R {
    let q = r(M, M, w - 2. * M, h - 2. * M);
    let th = ui.cx.th.clone();
    let k = if focused { 1. } else { 0.6 };
    ui.c.shadow(q, th.win_r, th.shadow_blur * (0.55 + 0.45 * k), 16. * k, th.shadow.a(k));
    ui.c.shadow(q, th.win_r, 2.5, 0., Col::BLACK.a(0.30));
    ui.c.push(q, 1.);
    ui.c.rect(q, bg);
    q
}
pub fn end(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    ui.c.clip_window(q, th.win_r);
    ui.c.pop();
    ui.c.stroke(q, th.win_r, 0.5, if th.dark { Col::BLACK.a(0.7) } else { Col::BLACK.a(0.14) });
    if th.dark {
        ui.c.stroke(q.inset(0.5), th.win_r - 0.5, 0.6, Col::WHITE.a(0.20));
    }
}
/// Sidebar backdrop. Returns the rect for its content.
pub fn sidebar(ui: &mut Ui, q: R, w: f32) -> R {
    let th = ui.cx.th.clone();
    let bd = ui.cx.wall.clone();
    match th.sidebar {
        Sidebar::Floating => {
            let p = r(q.x + 8., q.y + 8., w - 8., q.h - 16.);
            ui.c.shadow(p, th.win_r - 8., 14., 3., Col::BLACK.a(0.16));
            ui.c.glass(p, th.win_r - 8., &bd, th.glass_side);
            ui.c.stroke(p, th.win_r - 8., 0.5, Col::BLACK.a(if th.dark { 0.4 } else { 0.08 }));
            p
        }
        Sidebar::Edge | Sidebar::Classic => {
            let p = r(q.x, q.y, w, q.h);
            ui.c.glass(p, 0., &bd, Glass { rim: 0., lens: 0., ..th.glass_side });
            ui.c.rect(r(p.right() - 0.5, p.y, 0.5, p.h), if th.dark { Col::BLACK.a(0.55) } else { Col::BLACK.a(0.13) });
            p
        }
    }
}
/// Top-left of the traffic lights for this theme.
pub fn lights_at(th: &Theme) -> (f32, f32) {
    match th.sidebar {
        Sidebar::Floating => (20., 27.),
        Sidebar::Edge => (18., 26.),
        Sidebar::Classic => (20., 26.),
    }
}
/// Glass capsule behind toolbar groups on the Liquid Glass themes.
pub fn capsule(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    if !th.liquid {
        return;
    }
    // toolbar groups are floating glass: a soft lift, a lit top edge, a shaded lower one
    let rad = q.h / 2.;
    ui.c.shadow(q, rad, 9., 1.5, Col::BLACK.a(if th.dark { 0.35 } else { 0.13 }));
    ui.c.rr(q, rad, if th.dark { rgb(0x37373b) } else { rgb(0xfdfdfe) });
    ui.c.stroke(q, rad, 0.6, if th.dark { Col::WHITE.a(0.16) } else { Col::BLACK.a(0.07) });
    ui.c.push(r(q.x, q.y, q.w, q.h * 0.5), 1.);
    ui.c.stroke(q.inset(0.6), rad, 1., Col::WHITE.a(if th.dark { 0.24 } else { 0.95 }));
    ui.c.pop();
}

// ---------------------------------------------------------------- alert

pub struct Alert {
    pub title: String,
    pub body: String,
    pub ok: String,
    pub cmd: Cmd,
    /// A second thing to do instead
    pub also: Option<(String, Cmd)>,
}
impl Alert {
    /// Size of the wide, left-aligned dialog the other systems use.
    fn wide(&self, cx: &Cx) -> R {
        let gn = cx.th.fam == Fam::Gnome;
        let w = if gn { 380. } else { 430. };
        let t = wrap(&self.title, F(if gn { 17. } else { 15.5 }, REG), w - 90., 3).len() as f32 * 21.;
        let b = wrap(&self.body, F(13., REG), w - 90., 6).len() as f32 * 18.;
        R::center(cx.screen.0 / 2., cx.screen.1 * 0.42, w, t + b + if gn && self.also.is_some() { 44. } else { 0. } + match cx.th.fam { Fam::Gnome => 124., Fam::Win10 if cx.th.eleven => 122., Fam::Win10 => 104., _ => 118. })
    }
    fn draw_wide(&mut self, ui: &mut Ui) {
        let q = self.wide(ui.cx);
        let th = ui.cx.th.clone();
        let gn = th.fam == Fam::Gnome;
        let (mut no, mut yes) = (ui.key(Key::Esc), ui.key(Key::Enter));
        let mut y = q.y + 24.;
        let foot = 48.;
        match th.fam {
            Fam::Gnome => ui.panel(q, 18., th.glass_menu),
            Fam::Win10 if th.eleven => {
                ui.c.shadow(q, 8., 40., 10., Col::BLACK.a(0.4));
                ui.c.rr(q, 8., th.win_alt);
                ui.c.rr4(r(q.x, q.y, q.w, q.h - 72.), [8., 8., 0., 0.], th.win);
                ui.c.stroke(q, 8., 1., th.text.a(0.16));
            }
            Fam::Win10 => {
                ui.c.shadow(q, 0., 30., 8., Col::BLACK.a(0.4));
                ui.c.rect(q, if th.dark { rgb(0x2b2b2b) } else { Col::WHITE });
                ui.c.stroke(q, 0., 1., th.accent);
            }
            Fam::Win7 => {
                let bd = ui.bd.clone();
                ui.c.shadow(q, 7., 28., 6., Col::BLACK.a(0.5));
                ui.c.glass(q, 7., &bd, th.glass_bar);
                ui.c.stroke(q, 7., 1., Col::BLACK.a(0.55));
                ui.c.stroke(q.inset(1.), 6., 1., Col::WHITE.a(0.5));
                ui.c.text(r(q.x + 12., q.y + 3., 300., 22.), "Simple Shell", F(12.5, REG), Col::BLACK.a(0.85), Al::L);
                let i = r(q.x + 7., q.y + 27., q.w - 14., q.h - 34.);
                ui.c.rect(i, th.win);
                ui.c.rect(r(i.x, i.bottom() - foot + 6., i.w, foot - 6.), th.win_alt);
                y += 16.;
            }
            _ => {
                ui.panel(q, 6., Glass { tint: th.toolbar, ..th.glass_menu });
                ui.c.rect(r(q.x, q.y + 28., q.w, 1.), th.sep);
                ui.c.text(r(q.x, q.y, q.w, 28.), "Simple Shell", F(13., REG), th.text, Al::C);
                y += 18.;
            }
        }
        if gn {
            y += ui.c.para(r(q.x + 30., y, q.w - 60., 22.), &self.title, F(17., BOLD), th.text, 22., 3, Al::C) + 8.;
            ui.c.para(r(q.x + 30., y, q.w - 60., 18.), &self.body, F(13.5, REG), th.text, 18., 6, Al::C);
            let w = (q.w - 48.) / 2.;
            no |= ui.button(hid("al-no", 0), r(q.x + 18., q.bottom() - 54., w, 36.), "Cancel", false);
            yes |= ui.button(hid("al-ok", 0), r(q.x + 30. + w, q.bottom() - 54., w, 36.), &self.ok, true);
        } else {
            let ten = th.fam == Fam::Win10;
            let x = if ten { q.x + 24. } else { q.x + 72. };
            if !ten {
                ui.c.sym_w("*triangle-alert", q.x + 42., y + 16., 36., rgb(0xf5c211), 1.);
                ui.c.text(R::center(q.x + 42., y + 19., 30., 30.), "!", F(19., BOLD), rgb(0x2b2b2b), Al::C);
            }
            let ink = if th.fam == Fam::Win7 { rgb(0x003399).mix(Col::WHITE, if th.dark { 0.7 } else { 0. }) } else { th.text };
            y += ui.c.para(r(x, y, q.right() - x - 20., 21.), &self.title, F(15.5, if ten { SEMI } else { REG }), ink, 21., 3, Al::L) + 8.;
            ui.c.para(r(x, y, q.right() - x - 20., 18.), &self.body, F(13., REG), th.text, 18., 6, Al::L);
            let (bw, bh) = (if ten { 120. } else { 88. }, if ten { 32. } else { 27. });
            let by = q.bottom() - bh - if ten { 18. } else { 15. };
            let rx = q.right() - 18.;
            // Windows puts the action first, KDE last
            let (a, b) = (r(rx - 2. * bw - 8., by, bw, bh), r(rx - bw, by, bw, bh));
            let (n, o) = if th.fam == Fam::Plasma { (a, b) } else { (b, a) };
            no |= ui.button(hid("al-no", 0), n, "Cancel", false);
            yes |= ui.button(hid("al-ok", 0), o, &self.ok, true);
        }
        if let Some((t, c)) = self.also.clone() {
            // away from the others, so it isn't pressed by habit
            let w = (measure(&t, F(13., REG)) + 28.).max(88.);
            let b = if gn { r(q.cx() - w / 2., q.bottom() - 98., w, 34.) } else { r(q.x + 18., q.bottom() - if th.fam == Fam::Win10 { 50. } else { 42. }, w, if th.fam == Fam::Win10 { 32. } else { 27. }) };
            if ui.button(hid("al-also", 0), b, &t, false) {
                ui.cx.send(Cmd::Dismiss);
                return ui.cx.send(c);
            }
        }
        if no {
            ui.cx.send(Cmd::Dismiss)
        } else if yes {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(self.cmd.clone())
        }
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        if cx.th.fam != Fam::Mac {
            return self.wide(cx).inset(-60.);
        }
        let h = 154. + 17. * wrap(&self.title, F(13., BOLD), 220., 3).len() as f32 + 16. * wrap(&self.body, F(11.5, REG), 212., 6).len() as f32 + if cx.th.liquid { 8. } else { 0. } + if self.also.is_some() { 38. } else { 0. };
        R::center(cx.screen.0 / 2., cx.screen.1 * 0.36, 260., h).inset(-60.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        if ui.cx.th.fam != Fam::Mac {
            return self.draw_wide(ui);
        }
        let q = self.bounds(ui.cx).inset(60.);
        let th = ui.cx.th.clone();
        ui.panel(q, if th.liquid { 26. } else { th.panel_r.min(14.) }, Glass { tint: th.glass_menu.tint.a(1.12), ..th.glass_menu });
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "about", "", "", R::center(q.cx(), q.y + 48., 68., 68.), 1., st, dk);
        let th_ = ui.c.para(r(q.x + 20., q.y + 90., q.w - 40., 18.), &self.title, F(13., BOLD), th.text, 17., 3, Al::C);
        ui.c.para(r(q.x + 24., q.y + 98. + th_, q.w - 48., 16.), &self.body, F(11.5, REG), th.text, 16., 6, Al::C);
        let bw = (q.w - 40.) / 2.;
        let bh = if th.liquid { 32. } else { 28. };
        let mut y = q.bottom() - bh - 16.;
        if let Some((t, c)) = self.also.clone() {
            if ui.button(hid("al-also", 0), r(q.x + 16., y, q.w - 32., bh), &t, false) {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(c)
            }
            y -= bh + 8.
        }
        if ui.button(hid("al-no", 0), r(q.x + 16., y, bw, bh), "Cancel", false) || ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        if ui.button(hid("al-ok", 0), r(q.x + 24. + bw, y, bw, bh), &self.ok, true) || ui.key(Key::Enter) {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(self.cmd.clone())
        }
    }
}

/// The name chosen in setup, or the real one.
pub fn pc_name(cx: &Cx) -> String {
    if cx.cfg.pc_name.trim().is_empty() { cx.sys.host.computer.clone() } else { cx.cfg.pc_name.trim().into() }
}
// ---------------------------------------------------------------- about

#[derive(Default)]
pub struct About;
impl About {
    pub const SIZE: (f32, f32) = (290., 420.);
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, ui.i.focused, th.toolbar);
        let act = if th.fam == Fam::Mac { ui.lights(q.x + 14., q.y + lights_at(&th).1 - 8., ui.i.focused) } else { ui.buttons(q, q.y + 16., ui.i.focused, false) };
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "about", "", "", R::center(q.cx(), q.y + 100., 128., 128.), 1., st, dk);
        let host = ui.cx.sys.host.clone();
        ui.c.text(r(q.x + 10., q.y + 170., q.w - 20., 28.), &pc_name(ui.cx), F(22., BOLD), th.text, Al::C);
        ui.c.text(r(q.x, q.y + 197., q.w, 16.), &crate::plat::os(&format!("Simple Shell {} on Windows", crate::update::pretty(crate::update::VERSION))), F(11., REG), th.text2, Al::C);
        let rows = [("Chip", &host.cpu), ("Memory", &host.ram), ("Display", &host.screen), (if crate::plat::mac() { "macOS" } else { "Windows" }, &host.os)];
        for (i, (a, b)) in rows.iter().enumerate() {
            let y = q.y + 226. + i as f32 * 19.;
            ui.c.text(r(q.x + 10., y, 82., 18.), a, F(11.5, MED), th.text, Al::Rt);
            ui.c.text(r(q.x + 99., y, q.w - 112., 18.), b, F(11.5, REG), th.text2, Al::L);
        }
        ui.c.text(r(q.x + 10., q.y + 302., 82., 18.), "Theme", F(11.5, MED), th.text, Al::Rt);
        let nm = format!("{} {}", th.look.name(), th.look.version()).trim().to_string();
        ui.c.text(r(q.x + 99., q.y + 302., 150., 18.), &nm, F(11.5, REG), th.text2, Al::L);
        if let (true, Some(n)) = (th.liquid, crate::plat::glass_card()) {
            ui.c.text(r(q.x + 10., q.y + 321., 82., 18.), "Glass", F(11.5, MED), th.text, Al::Rt);
            ui.c.text(r(q.x + 99., q.y + 321., q.w - 112., 18.), &fit(&n, F(11.5, REG), q.w - 112., false), F(11.5, REG), th.text2, Al::L);
        }
        if ui.button(hid("more", 0), R::center(q.cx(), q.y + 356., 98., 24.), "More Info…", false) {
            ui.cx.send(Cmd::Settings("General".into()))
        }
        ui.c.text(r(q.x, q.bottom() - 34., q.w, 14.), "Not affiliated with Apple or Microsoft.", F(10., REG), th.text3, Al::C);
        end(ui, q);
        act
    }
}
