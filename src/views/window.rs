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
    ui.faint = !focused && th.liquid;
    let k = if focused { 1. } else { 0.6 };
    // the window in front stands high above the others: measured on both, its shadow is twice as wide and as dark
    if th.fam == Fam::Mac && !focused { ui.c.shadow(q, th.win_r, th.shadow_blur * 0.467, 6.3, th.shadow.a(0.585)) } else { ui.c.shadow(q, th.win_r, th.shadow_blur * (0.55 + 0.45 * k), if th.fam == Fam::Mac { 18. } else { 16. } * k, th.shadow.a(k)) }
    // the thin line around a window lies outside of it
    if th.fam == Fam::Mac { ui.c.stroke(q.inset(-0.5), th.win_r + 0.5, 0.5, Col::BLACK.a(if th.dark { 0.45 } else { 0.23 })) } else { ui.c.shadow(q, th.win_r, 2.5, 0., Col::BLACK.a(0.30)) }
    ui.c.push(q, 1.);
    ui.c.rect(q, bg);
    q
}
pub fn end(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    ui.c.clip_window(q, th.win_r);
    ui.c.pop();
    if th.fam != Fam::Mac { ui.c.stroke(q, th.win_r, 0.5, if th.dark { Col::BLACK.a(0.7) } else { Col::BLACK.a(0.14) }) }
    if th.dark {
        ui.c.stroke(q.inset(0.5), th.win_r - 0.5, 0.6, Col::WHITE.a(0.20));
    }
}
/// A title bar or toolbar's backdrop. Older ones are lit from above and end in a line.
pub fn bar(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    if !th.flat() {
        return ui.c.rect(q, th.toolbar);
    }
    let own = ui.cx.cfg.tweak.colors.contains_key("toolbar") || ui.cx.cfg.mod_tweak.colors.contains_key("toolbar") || ui.cx.cfg.over.as_ref().is_some_and(|o| o.look.contains_key("toolbar"));
    let t = th.toolbar;
    let (a, b) = match (own, ui.i.focused, th.dark) {
        (true, ..) => (t.mix(Col::WHITE, 0.10), t.mix(Col::BLACK, 0.05)),
        (_, false, false) => (rgb(0xf6f6f6), rgb(0xf6f6f6)),
        (_, false, true) => (rgb(0x2c2c2c), rgb(0x2c2c2c)),
        (_, _, true) => (rgb(0x3f3f3f), rgb(0x363636)),
        _ if th.aqua() => (rgb(0xeaeaea), rgb(0xb3b3b3)),
        // Mojave and Catalina turned the bar gray
        _ if matches!(th.look, crate::looks::Look::Mojave | crate::looks::Look::Catalina) => (rgb(0xe5e5e5), rgb(0xd2d2d2)),
        _ => (rgb(0xe9e7ea), rgb(0xd7d5d8)),
    };
    ui.c.rr_grad(q, 0., a, b, false);
    ui.c.rect(r(q.x, q.y, q.w, 0.7), Col::WHITE.a(if th.dark { 0.16 } else { 0.75 }));
    ui.c.rect(r(q.x, q.bottom() - 0.8, q.w, 0.8), if th.dark { Col::BLACK.a(0.75) } else { rgb(if th.aqua() { 0x686868 } else { 0xb1b0b2 }) });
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
            ui.c.stroke(p.inset(0.6), th.win_r - 8.6, 0.8, Col::WHITE.a(if th.dark { 0.14 } else { 0.9 }));
            p
        }
        Sidebar::Edge | Sidebar::Classic => {
            let p = r(q.x, q.y, w, q.h);
            // behind other windows it lies flat, and nothing shines through
            if ui.faint { ui.c.rect(p, if th.dark { rgb(0x272829) } else { rgb(0xf2f2f2) }) } else { ui.c.glass(p, 0., &bd, Glass { rim: 0., lens: 0., ..th.glass_side }) }
            ui.c.rect(r(p.right() - 0.5, p.y, 0.5, p.h), if th.dark { Col::BLACK.a(0.55) } else { Col::BLACK.a(0.13) });
            p
        }
    }
}
/// Top-left of the traffic lights for this theme.
pub fn lights_at(th: &Theme) -> (f32, f32) {
    (th.light_x, th.light_y)
}
/// Glass capsule behind toolbar groups on the Liquid Glass themes.
pub fn capsule(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    if !th.liquid {
        return;
    }
    let rad = q.h / 2.;
    if !ui.i.focused {
        // in a window behind others they lie flat
        ui.c.rr(q, rad, if th.dark { rgb(0x3e3f3f) } else { rgb(0xf0f0f0) });
        ui.c.stroke(q, rad, 0.6, if th.dark { Col::BLACK.a(0.45) } else { Col::BLACK.a(0.13) });
        return
    }
    // Measured from its designer's own drawing. Dark: a flat middle, light caught along the top and the bottom that
    // runs out toward the sides, where a dark line takes over. Light: white at the edges, a gray line at the sides.
    if th.dark {
        ui.c.rr(q, rad, rgb(0x404141));
        for (i, w, a) in [(3., 2.6, 0.022), (1.4, 0.8, 0.045), (0.75, 0.5, 0.17), (0.25, 0.5, 0.33)] { rim(ui, q, i, w, |n| Col::WHITE.a(a * n.powi(4))) }
        rim(ui, q, -0.2, 0.5, |n| Col::BLACK.a(0.62 * (1. - n * n)))
    } else {
        ui.c.shadow(q, rad, 7., 2., Col::BLACK.a(0.035));
        ui.c.rr(q, rad, rgb(0xf9f9f9));
        for (i, w, a) in [(5.2, 2.8, 0.35), (2.9, 2.2, 0.6), (1.1, 1.8, 0.95)] { rim(ui, q, i, w, |n| Col::WHITE.a(a * n * n)) }
        rim(ui, q, 0.25, 0.5, |n| Col::BLACK.a(0.075 + 0.16 * (1. - n).powi(3)))
    }
}
/// A line around a capsule whose color depends on where it looks: 1 straight up or down, 0 to the sides.
fn rim(ui: &mut Ui, q: R, inset: f32, wd: f32, col: impl Fn(f32) -> Col) {
    let q = q.inset(inset);
    let k = q.h / 2.;
    let (l, z) = (q.x + k, (q.right() - k).max(q.x + k));
    if z > l { for y in [q.y, q.bottom()] { ui.c.rect(r(l, y - wd / 2., z - l, wd), col(1.)) } }
    const N: usize = 9;
    for i in 0..N {
        let (a, b) = ([i, i + 1]).map(|n| n as f32 / N as f32 * std::f32::consts::FRAC_PI_2).into();
        let c = col(((a + b) / 2.).cos());
        for (x, sx) in [(l, -1.), (z, 1.)] { for sy in [-1., 1.] {
            // pieces that end where the next begins, so no spot is painted twice
            let at = |t: f32, e: f32| (x + sx * (k + e) * t.sin(), q.cy() + sy * (k + e) * t.cos());
            let e = wd / 2.;
            ui.c.poly(&[at(a, -e), at(a, e), at(b, e), at(b, -e)], c)
        } }
    }
}

/// The arrow of every page, as its designer drew it: arms of 6.4 points at right angles, 1.8 thick.
pub fn chev(ui: &mut Ui, x: f32, cy: f32, fwd: bool, ink: Col) { ui.c.sym_w(if fwd { "chevron-right" } else { "chevron-left" }, x, cy, 25.6, ink, 1.7) }
pub const PAIR: f32 = 73.5;
/// Back and forward in one piece of glass that begins at `x`. Says which one was clicked: true for forward.
pub fn pair(ui: &mut Ui, x: f32, cy: f32, key: &str, back: bool, fwd: bool) -> Option<bool> { pair_long(ui, x, cy, key, back, fwd).0 }
/// The same, and which one was held long enough to ask for the places behind it. While one is pressed the glass swells
/// a little and its arrow grows.
pub fn pair_long(ui: &mut Ui, x: f32, cy: f32, key: &str, back: bool, fwd: bool) -> (Option<bool>, Option<bool>) {
    let th = ui.cx.th.clone();
    let q = r(x, cy - 18., PAIR, 36.);
    let l: Vec<Resp> = [back, fwd].into_iter().enumerate().map(|(n, on)| if on { ui.click(hid(key, 700 + n), r(q.x + n as f32 * PAIR / 2., q.y, PAIR / 2., q.h)) } else { Resp::default() }).collect();
    let big = ui.anim(hid(key, 704), l.iter().any(|k| k.held) as u8 as f32, 20.);
    capsule(ui, q.inset(-1.1 * big));
    let line = ui.anim(hid(key, 705), !l.iter().any(|k| k.hover || k.held) as u8 as f32, 18.);
    ui.c.rect(r(q.x + 36.35, cy - 10., 0.8, 20.), th.text.a(if th.dark { 0.27 } else { 0.2 } * line));
    let ink = if th.dark { Col::WHITE } else { Col::BLACK };
    let (mut hit, mut long) = (None, None);
    for (n, on) in [back, fwd].into_iter().enumerate() {
        let k = l[n];
        let ball = ui.anim(hid(key, 706 + n), (k.hover && !k.held) as u8 as f32, 18.);
        let grown = ui.anim(hid(key, 708 + n), k.held as u8 as f32, 20.);
        if ball > 0.01 { ui.c.circle(q.x + if n == 0 { 19.6 } else { 54. }, cy, 15., th.text.a(if th.dark { 0.10 } else { 0.065 } * ball)) }
        let size = 25.6 * (1. + 0.09 * grown);
        ui.c.sym_w(if n == 1 { "chevron-right" } else { "chevron-left" }, q.x + if n == 0 { 18.2 } else { 54.9 }, cy, size, ink.a(if ui.faint { 0.33 } else if on { 1. } else { 0.31 }), 1.7);
        // held for half a second
        let id = hid(key, 710 + n);
        let mut t = ui.m.anim.get(&id).copied().unwrap_or(0.);
        if k.down { t = 0. }
        if k.held && t < 9. {
            t += ui.dt;
            ui.m.animating = true;
            if t > 0.5 { t = 10.; long = Some(n == 1) }
        }
        if k.clicked && t < 9. { hit = Some(n == 1) }
        ui.m.anim.insert(id, t);
    }
    (hit, long)
}
/// Only the way back, in a round piece of glass. The other looks have their own button for it.
pub fn back(ui: &mut Ui, id: u64, x: f32, cy: f32) -> bool {
    let th = ui.cx.th.clone();
    if !th.liquid { return ui.tool(id, R::center(x, cy, 30., 30.), "chevron-left", false, false).clicked }
    let q = R::center(x, cy, 36., 36.);
    capsule(ui, q);
    let k = ui.click(id, q);
    if k.hover || k.held { ui.c.circle(x, cy, 14., th.text.a(if k.held { 0.12 } else { 0.05 })) }
    chev(ui, x - 0.9, cy, false, if th.dark { Col::WHITE } else { Col::BLACK });
    k.clicked
}

// ---------------------------------------------------------------- alert

pub struct Alert {
    pub title: String,
    pub body: String,
    pub ok: String,
    pub cmd: Cmd,
    /// A second thing to do instead
    pub also: Option<(String, Cmd)>,
    /// Set when it asks about restarting, shutting down or logging out: when it came up. After a minute it goes ahead by itself.
    pub came: Option<std::time::Instant>,
}
/// How long a question takes to come up, in seconds, and how large and how solid it is on the way, `f` from 0 to 1.
/// Measured on a recording of macOS 27: it grows evenly out of its middle to nearly a fifth too large, and shrinks into place.
pub const POP: f32 = 0.30;
pub fn pop(f: f32) -> (f32, f32) {
    const TOP: f32 = 0.56;
    if f >= 1. { (1., 1.) } else if f < TOP { let u = f / TOP; ((1.19 * u.powf(1.1)).max(0.03), 0.16 + 0.50 * u) } else { let v = (1. - f) / (1. - TOP); (1. + 0.19 * v.powf(1.25), 1. - 0.34 * v) }
}
/// How long the question before a restart waits, in seconds.
const WAIT: u64 = 60;
impl Alert {
    pub fn new(title: String, body: String, ok: String, cmd: Cmd, also: Option<(String, Cmd)>) -> Alert {
        let leave = matches!(cmd, Cmd::Restart | Cmd::Shutdown | Cmd::LogOut) && title.starts_with("Are you sure you want to") && title.ends_with(" now?");
        Alert { title, body, ok, cmd, also, came: leave.then(std::time::Instant::now) }
    }
    /// The seconds left and the sentence about them.
    fn left(&self) -> Option<(u64, String)> {
        let n = WAIT.saturating_sub(self.came?.elapsed().as_secs());
        let s = if n == 1 { "second" } else { "seconds" };
        Some((n, match self.cmd { Cmd::Restart => format!("If you do nothing, the computer will restart automatically in {n} {s}."), Cmd::Shutdown => format!("If you do nothing, the computer will shut down automatically in {n} {s}."), _ => format!("If you do nothing, you will be logged out automatically in {n} {s}.") }))
    }
    /// The question before leaving, as macOS 27 asks it.
    fn leave(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let Some((n, t)) = self.left() else { return };
        ui.m.animating = true;
        ui.panel(q, 26., th.glass_menu);
        let (cx, cy) = (q.x + 52., q.y + 52.);
        ui.c.circle(cx, cy, 31., rgb(0x969899));
        match self.cmd {
            Cmd::Restart => { let (a, b, c) = ((cx - 14.9, cy), (cx + 8., cy - 13.8), (cx + 8., cy + 13.8)); ui.c.line(&[a, b, c, a, b], 1.7, Col::WHITE) }
            Cmd::Shutdown => ui.c.sym_w("power", cx, cy, 32., Col::WHITE, 1.3),
            _ => ui.c.sym_w("log-out", cx + 1., cy, 30., Col::WHITE, 1.3),
        }
        let w = q.w - 44.;
        let y = q.y + 99.5 + ui.c.para(r(q.x + 22., q.y + 99.5, w, 16.), &self.title, F(13., BOLD), th.text, 16., 4, Al::L);
        // as tall as with two digits, so nothing jumps while it counts
        ui.c.para(r(q.x + 22., y + 10., w, 16.), &t, F(13., REG), th.text, 16., 4, Al::L);
        if !matches!(self.cmd, Cmd::LogOut) {
            let cy = q.bottom() - 69.;
            let hit = ui.click(hid("al-re", 0), r(q.x + 18., cy - 12., w, 24.));
            let on = ui.cx.cfg.reopen;
            crate::sys::REOPEN.store(on, std::sync::atomic::Ordering::Relaxed);
            ui.c.rr(r(q.x + 18.5, cy - 11., 22., 22.), 7.5, th.accent.a(if th.dark { 0.48 } else { 0.35 }));
            ui.c.rr(r(q.x + 22., cy - 7.5, 15., 15.), 4.3, if on { th.accent } else if th.dark { rgb(0x363636) } else { Col::WHITE });
            if on { ui.c.line(&[(q.x + 25.6, cy + 0.4), (q.x + 28.5, cy + 3.6), (q.x + 33.6, cy - 3.8)], 1.8, Col::WHITE) }
            ui.c.text(r(q.x + 44.5, cy - 9., q.w - 50., 18.), "Reopen windows when logging in", F(13., REG), th.text, Al::L);
            if hit.clicked { ui.cx.cfg.reopen = !on }
        }
        if n == 0 { self.came = None; ui.cx.send(Cmd::Dismiss); ui.cx.send(self.cmd.clone()) }
    }
    /// A button of these windows: round at its ends.
    fn pill(ui: &mut Ui, id: u64, q: R, label: &str, main: bool) -> bool {
        let p = ui.click(id, q);
        let th = ui.cx.th.clone();
        let f = if main { th.accent } else { th.text.a(if th.dark { 0.085 } else { 0.075 }) };
        ui.c.rr(q, q.h / 2., if p.held { if main { f.mix(Col::BLACK, 0.16) } else { th.text.a(0.17) } } else { f });
        ui.c.snug(q.inset(4.), label, F(13., if main { MED } else { REG }), if main { Col::WHITE } else { th.text }, Al::C);
        p.clicked
    }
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
                ui.c.text(r(q.x + 12., q.y + 3., 300., 22.), "SimpleOS", F(12.5, REG), Col::BLACK.a(0.85), Al::L);
                let i = r(q.x + 7., q.y + 27., q.w - 14., q.h - 34.);
                ui.c.rect(i, th.win);
                ui.c.rect(r(i.x, i.bottom() - foot + 6., i.w, foot - 6.), th.win_alt);
                y += 16.;
            }
            _ => {
                ui.panel(q, 6., Glass { tint: th.toolbar, ..th.glass_menu });
                ui.c.rect(r(q.x, q.y + 28., q.w, 1.), th.sep);
                ui.c.text(r(q.x, q.y, q.w, 28.), "SimpleOS", F(13., REG), th.text, Al::C);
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
        if cx.th.flat() {
            let h = 74. + 17. * wrap(&self.title, F(13., BOLD), 306., 3).len() as f32 + 14. * wrap(&self.body, F(11., REG), 306., 6).len() as f32;
            return R::center(cx.screen.0 / 2., cx.screen.1 * 0.34, 420., h.max(124.)).inset(-60.);
        }
        if cx.th.liquid && self.came.is_some() {
            let t = self.left().map_or(String::new(), |t| t.1);
            let h = 99.5 + 10. + 16. * (wrap(&self.title, F(13., BOLD), 223., 4).len() + wrap(&t, F(13., REG), 223., 4).len()) as f32 + if matches!(self.cmd, Cmd::LogOut) { 61. } else { 92.5 };
            return R::center(cx.screen.0 / 2., cx.screen.1 * 0.36, 267., h).inset(-60.);
        }
        let (w, a, b) = if cx.th.liquid { (258., 214., 13.) } else { (234., 194., 11.) };
        let h = if cx.th.liquid { 152. } else { 154. } + 15. * wrap(&self.title, F(13., BOLD), a, 4).len() as f32 + (b + 3.) * wrap(&self.body, F(b, REG), a, 7).len() as f32 + if self.also.is_some() { 34. } else { 0. };
        R::center(cx.screen.0 / 2., cx.screen.1 * 0.36, w, h).inset(-60.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        if ui.cx.th.fam != Fam::Mac {
            return self.draw_wide(ui);
        }
        let q = self.bounds(ui.cx).inset(60.);
        let th = ui.cx.th.clone();
        if th.flat() {
            // a picture on the left, words beside it, buttons at the end
            ui.c.shadow(q, 5., 44., 14., Col::BLACK.a(0.45));
            ui.c.shadow(q, 5., 2.5, 0., Col::BLACK.a(0.35));
            ui.c.rr(q, 5., th.pane);
            if !th.dark {
                ui.c.push(r(q.x, q.y, q.w, 22.), 1.);
                ui.c.rr_grad(q, 5., if th.aqua() { rgb(0xe6e6e6) } else { rgb(0xececec) }, th.pane, false);
                ui.c.pop()
            }
            ui.c.stroke(q, 5., 0.6, Col::BLACK.a(0.25));
            let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, "about", "", "", r(q.x + 22., q.y + 16., 68., 68.), 1., st, dk);
            let t = ui.c.para(r(q.x + 104., q.y + 18., q.w - 124., 17.), &self.title, F(13., BOLD), th.text, 17., 3, Al::L);
            ui.c.para(r(q.x + 104., q.y + 25. + t, q.w - 124., 14.), &self.body, F(11., REG), th.text, 14., 6, Al::L);
            let y = q.bottom() - 40.;
            let wide = |t: &str| (measure(t, F(13., REG)) + 30.).max(82.);
            let (a, b) = (wide(&self.ok), wide("Cancel"));
            if ui.button(hid("al-ok", 0), r(q.right() - 20. - a, y, a, 22.), &self.ok, true) || ui.key(Key::Enter) {
                ui.cx.send(Cmd::Dismiss);
                return ui.cx.send(self.cmd.clone());
            }
            if ui.button(hid("al-no", 0), r(q.right() - 32. - a - b, y, b, 22.), "Cancel", false) || ui.key(Key::Esc) {
                return ui.cx.send(Cmd::Dismiss);
            }
            if let Some((t, c)) = self.also.clone() {
                let w = wide(&t);
                if ui.button(hid("al-also", 0), r(if q.x + 112. + w < q.right() - 32. - a - b { q.x + 104. } else { q.x + 20. }, y, w, 22.), &t, false) {
                    ui.cx.send(Cmd::Dismiss);
                    ui.cx.send(c)
                }
            }
            return;
        }
        if th.liquid && self.came.is_some() {
            self.leave(ui, q);
        } else {
        ui.panel(q, if th.liquid { 26. } else { th.panel_r.min(11.) }, Glass { tint: th.glass_menu.tint.a(1.12), ..th.glass_menu });
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        // centered until Tahoe moved everything to the left
        let (at, x0, bf) = if th.liquid { (Al::L, 22., 13.) } else { (Al::C, 20., 11.) };
        ui.cx.icons.app(ui.c, "about", "", "", if th.liquid { r(q.x + 15., q.y + 13., 64., 64.) } else { R::center(q.cx(), q.y + 48., 66., 66.) }, 1., st, dk);
        let th_ = ui.c.para(r(q.x + x0, q.y + if th.liquid { 86. } else { 94. }, q.w - 2. * x0, 15.), &self.title, F(13., BOLD), th.text, 15., 4, at);
        ui.c.para(r(q.x + x0, q.y + if th.liquid { 94. } else { 102. } + th_, q.w - 2. * x0, bf + 3.), &self.body, F(bf, REG), th.text, bf + 3., 7, at);
        }
        let press = |ui: &mut Ui, id: u64, q: R, t: &str, main: bool| if ui.cx.th.liquid { Alert::pill(ui, id, q, t, main) } else { ui.button(id, q, t, main) };
        let m = if th.liquid { 16. } else { 14. };
        let bw = (q.w - 2. * m - 8.) / 2.;
        let bh = if th.liquid { 28. } else { 25. };
        let mut y = q.bottom() - bh - m;
        if let Some((t, c)) = self.also.clone() {
            if press(ui, hid("al-also", 0), r(q.x + m, y, q.w - 2. * m, bh), &t, false) {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(c)
            }
            y -= bh + 8.
        }
        if press(ui, hid("al-no", 0), r(q.x + m, y, bw, bh), "Cancel", false) || ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        if press(ui, hid("al-ok", 0), r(q.x + m + 8. + bw, y, bw, bh), &self.ok, true) || ui.key(Key::Enter) {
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
    /// Yosemite to Monterey: tabs on top, the version's picture in a disc.
    fn tabbed(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, ui.i.focused, if th.dark { th.pane } else { rgb(if th.flat() { 0xf7f7f7 } else { 0xf6f3f6 }) });
        let bh = 38.;
        let b = r(q.x, q.y, q.w, bh);
        bar(ui, b);
        if !th.flat() {
            ui.c.rect(r(b.x, b.bottom() - 0.6, b.w, 0.6), th.sep)
        }
        let act = ui.lights(q.x + 13., q.y + 19., ui.i.focused);
        let tabs = [("Overview", ""), ("Displays", "Displays"), ("Storage", "Storage"), ("Support", "docs"), ("Service", "Software Update")];
        let f = F(13., REG);
        let ws: Vec<f32> = tabs.iter().map(|t| measure(t.0, f) + 20.).collect();
        let g = R::center(q.cx() + 0.5, q.y + 19., ws.iter().sum(), 19.);
        if th.flat() {
            ui.old_face(g, th.ctl_r, false, false, false)
        }
        let mut x = g.x;
        for (i, (n, to)) in tabs.iter().enumerate() {
            let t = r(x, g.y, ws[i], g.h);
            x += ws[i];
            if i == 0 {
                if th.flat() {
                    ui.c.push(t, 1.);
                    ui.c.rr(g, th.ctl_r, rgb(if th.dark { 0xcdcdcd } else { 0x6c6c6c }));
                    ui.c.pop()
                } else {
                    ui.c.rr(t.inset(-1.), 5., th.text.a(0.09))
                }
            } else if th.flat() {
                ui.c.rect(r(t.x, t.y, 0.6, t.h), Col::BLACK.a(0.12))
            }
            let ink = if i == 0 && th.flat() { if th.dark { rgb(0x2b2b2b) } else { Col::WHITE } } else { th.text };
            ui.c.text(t, n, f, ink, Al::C);
            if ui.click(hid("abt", i), t).clicked && i > 0 {
                ui.cx.send(if *to == "docs" { Cmd::Uri("https://github.com/gdnarrator-sketch/simple-shell".into()) } else { Cmd::Settings((*to).into()) })
            }
        }
        // the disc
        let c = R::center(q.x + 128., q.y + 184., 150., 150.);
        ui.c.shadow(c, 75., 5., 1.5, Col::BLACK.a(0.35));
        ui.c.circle(c.cx(), c.cy(), 75., rgb(if th.dark { 0xc9c9cd } else { 0xf4f4f6 }));
        ui.c.ring(c.cx(), c.cy(), 74.6, 0.8, Col::BLACK.a(0.14));
        let p = super::settings::wall_thumb(ui.cx, ui.cx.cfg.look, th.dark);
        let i = c.inset(6.);
        ui.c.push(i, 1.);
        ui.c.image(&*p, R::center(i.cx(), i.cy(), i.h * 1.6, i.h), 1.);
        ui.c.clip_window(i, i.w / 2.);
        ui.c.pop();
        // the words
        let x = q.x + 254.;
        let big = F(27., REG);
        let first = if th.look.blurb().starts_with("OS X") { "OS X " } else { "macOS " };
        let fw = ui.c.text(r(x, q.y + 77., 300., 34.), first, F(27., SEMI), th.text, Al::L);
        ui.c.text(r(x + fw + 1., q.y + 77., 320., 34.), &format!("{} look", th.look.name()), big, th.text, Al::L);
        ui.c.text(r(x, q.y + 108., 300., 16.), &format!("SimpleOS {}", crate::update::pretty(crate::update::VERSION)), F(11.5, REG), th.text, Al::L);
        let host = ui.cx.sys.host.clone();
        ui.c.text(r(x, q.y + 139., 320., 18.), &pc_name(ui.cx), F(12., SEMI), th.text, Al::L);
        let rows = [("Processor", host.cpu), ("Memory", host.ram), ("Display", host.screen), (if crate::plat::mac() { "macOS" } else { "Windows" }, host.os)];
        for (i, (a, b)) in rows.iter().enumerate() {
            let y = q.y + 158. + i as f32 * 19.;
            let aw = ui.c.text(r(x, y, 120., 18.), a, F(12., SEMI), th.text, Al::L);
            ui.c.text(r(x + aw + 9., y, q.right() - x - aw - 20., 18.), &fit(b, F(12., REG), q.right() - x - aw - 22., false), F(12., REG), th.text, Al::L);
        }
        if ui.button(hid("more", 0), r(x, q.y + 268., 114., 22.), "System Report…", false) {
            ui.cx.send(Cmd::Settings("About".into()))
        }
        if ui.button(hid("supd", 0), r(x + 124., q.y + 268., 130., 22.), "Software Update…", false) {
            ui.cx.send(Cmd::Settings("Software Update".into()))
        }
        ui.c.text(r(q.x, q.bottom() - 24., q.w, 14.), "Not affiliated with Apple or Microsoft.", F(10., REG), th.text3, Al::C);
        end(ui, q);
        act
    }
    /// Mavericks: a small gray box.
    fn small(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, ui.i.focused, th.pane);
        let b = r(q.x, q.y, q.w, 22.);
        bar(ui, b);
        let act = ui.lights(q.x + 8., q.y + 11., ui.i.focused);
        super::settings::grid::title(ui, b, &crate::plat::os("About This PC"), "", th.text.a(0.85));
        // our own mark, in brushed metal
        for (o, c) in [(1.4, Col::WHITE.a(0.9)), (0., rgb(if th.dark { 0xb9bbc0 } else { 0x8b8e95 }))] {
            ui.c.sym_w("shell", q.cx(), q.y + 86. + o, 84., c, 2.6)
        }
        ui.c.text(r(q.x, q.y + 130., q.w, 32.), "SimpleOS", F(25., BOLD), th.text, Al::C);
        ui.c.text(r(q.x, q.y + 163., q.w, 18.), &format!("Version {}", crate::update::pretty(crate::update::VERSION)), F(12., REG), th.text2, Al::C);
        if ui.button(hid("supd", 0), R::center(q.cx(), q.y + 197., 124., 20.), "Software Update…", false) {
            ui.cx.send(Cmd::Settings("Software Update".into()))
        }
        let host = ui.cx.sys.host.clone();
        for (i, (a, b)) in [("Processor", host.cpu), ("Memory", host.ram), ("Display", host.screen), ("System", host.os)].iter().enumerate() {
            let y = q.y + 223. + i as f32 * 27.;
            ui.c.text(r(q.x + 20., y, 102., 18.), a, F(12., BOLD), th.text, Al::Rt);
            ui.c.text(r(q.x + 131., y, q.w - 142., 18.), &fit(b, F(12., REG), q.w - 144., false), F(12., REG), th.text, Al::L);
        }
        if ui.button(hid("more", 0), R::center(q.cx(), q.y + 344., 100., 20.), "More Info…", false) {
            ui.cx.send(Cmd::Settings("About".into()))
        }
        ui.c.text(r(q.x, q.bottom() - 34., q.w, 14.), "Not affiliated with Apple or Microsoft.", F(10., REG), th.text2, Al::C);
        end(ui, q);
        act
    }
    pub fn size(th: &Theme) -> (f32, f32) {
        if th.aqua() { (307., 400.) } else if th.prefs_grid { (586., 354.) } else { (290., 420.) }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        if th.aqua() {
            return self.small(ui, w, h);
        }
        if th.prefs_grid {
            return self.tabbed(ui, w, h);
        }
        let q = begin(ui, w, h, ui.i.focused, th.toolbar);
        let act = if th.fam == Fam::Mac { ui.lights(q.x + 14., q.y + lights_at(&th).1 - 8., ui.i.focused) } else { ui.buttons(q, q.y + 16., ui.i.focused, false) };
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "about", "", "", R::center(q.cx(), q.y + 100., 128., 128.), 1., st, dk);
        let host = ui.cx.sys.host.clone();
        ui.c.text(r(q.x + 10., q.y + 170., q.w - 20., 28.), &pc_name(ui.cx), F(22., BOLD), th.text, Al::C);
        ui.c.text(r(q.x, q.y + 197., q.w, 16.), &crate::plat::os(&format!("SimpleOS {} on Windows", crate::update::pretty(crate::update::VERSION))), F(11., REG), th.text2, Al::C);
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
            ui.cx.send(Cmd::Settings("About".into()))
        }
        ui.c.text(r(q.x, q.bottom() - 34., q.w, 14.), "Not affiliated with Apple or Microsoft.", F(10., REG), th.text3, Al::C);
        end(ui, q);
        act
    }
}
