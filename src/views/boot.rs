//! Full-screen startup, lock and update screens in each system's manner.
//!
//! These run after Windows has signed the person in, so they never ask for a password:
//! real locking stays with Windows.
use super::panel::mark;
use super::setup::{bar, ease};
use crate::config::*;
use crate::gfx::*;
use crate::sys::*;
use crate::theme::Theme;
use crate::ui::*;
use chrono::Local;

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Boot,
    Lock,
    Welcome,
    Update,
    /// Leaving: Windows' desktop is being put back behind this page
    Quit,
    /// The time on a dark screen, while nobody is there
    Aod,
    Done,
}
pub struct Boot {
    pub phase: Phase,
    pub t: f32,
    /// Shown from Settings: any key leaves at once
    pub demo: bool,
    seen: f32,
    /// Where the pointer lay when the dark screen came
    rest: Option<(f32, f32)>,
    /// Leaving for good
    pub gone: bool,
    custom: super::modview::ModLock,
    /// A screen saver: which, and whether its scene lies under this window
    pub saver: Option<(String, bool)>,
    shots: Option<(Vec<String>, usize, f32)>,
    /// The time cut from glass, and what it was cut for
    cut: Option<(String, std::sync::Arc<Pixmap>)>,
}
/// Room around the glass numerals for their shadow.
const PAD: f32 = 24.;
/// Averages over a square, three times, which comes close to a real blur.
fn soften(a: &mut Vec<f32>, w: usize, h: usize, k: usize) {
    if k == 0 { return }
    let mut b = vec![0f32; a.len()];
    let n = (2 * k + 1) as f32;
    for _ in 0..3 {
        for (row, out) in a.chunks_exact(w).zip(b.chunks_exact_mut(w)) {
            let mut s: f32 = row[..k.min(w)].iter().sum();
            for x in 0..w {
                if x + k < w { s += row[x + k] }
                if x > k { s -= row[x - k - 1] }
                out[x] = s / n
            }
        }
        let mut s = vec![0f32; w];
        for y in 0..k.min(h) { for x in 0..w { s[x] += b[y * w + x] } }
        for y in 0..h {
            for x in 0..w {
                if y + k < h { s[x] += b[(y + k) * w + x] }
                if y > k { s[x] -= b[(y - k - 1) * w + x] }
                a[y * w + x] = s[x] / n
            }
        }
    }
}
/// Numerals of clear glass: they bend what lies behind them, and catch the light along their edges.
fn numerals(t: &str, z: f32, at: (f32, f32), size: (f32, f32), s: f32, wall: &Backdrop) -> Pixmap {
    let (w, h) = ((size.0 * s) as u32, (size.1 * s) as u32);
    // drawn as ever, then a little taller than the typeface has them
    let tall = 1.24;
    let mut c = Canvas::new(w, (h as f32 / tall) as u32, s);
    c.text(r(0., 0., size.0, size.1 / tall), t, F(z, BOLD), Col::WHITE, Al::C);
    let flat = std::sync::Arc::new(c.px);
    let mut c = Canvas::new(w, h, 1.);
    c.image(&flat, r(0., 0., w as f32, h as f32), 1.);
    let mut o = c.px;
    let (w, h) = (w as usize, h as usize);
    let a: Vec<f32> = o.data().chunks_exact(4).map(|p| p[3] as f32 / 255.).collect();
    let u = z * s;
    let blur = |k: f32| { let mut b = a.clone(); soften(&mut b, w, h, (u * k).round().max(1.) as usize); b };
    let (dome, edge, shade) = (blur(0.030), blur(0.007), blur(0.045));
    let low = (u * 0.02) as usize;
    let d = o.data_mut();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let m = a[i];
            let get = |b: &[f32], x: usize, y: usize| b[y.min(h - 1) * w + x.min(w - 1)];
            let slope = |b: &[f32]| (get(b, x + 1, y) - get(b, x.saturating_sub(1), y), get(b, x, y + 1) - get(b, x, y.saturating_sub(1)));
            let sh = if y >= low { shade[i - low * w] * 0.30 } else { 0. };
            let mut p = [0f32; 3];
            if m > 0. {
                let g = slope(&dome);
                let k = u * u * 0.011;
                let (bx, by) = (at.0 * s + x as f32 - g.0 * k, at.1 * s + y as f32 - g.1 * k);
                // a little ground glass in it keeps the hour easy to read
                let (n, m) = (wall.clear(bx, by), wall.sample(bx, by));
                let q = [n[0] * 0.4 + m[0] * 0.6, n[1] * 0.4 + m[1] * 0.6, n[2] * 0.4 + m[2] * 0.6];
                // the light comes from above on the left, and a little of it leaves below on the right
                let e = slope(&edge);
                let l = (e.0 * e.0 + e.1 * e.1).sqrt();
                let face = if l > 1e-4 { (e.0 * 0.5 + e.1 * 0.86) / l } else { 0. };
                let rim = ((1. - edge[i]) * 2.).clamp(0., 1.).powf(1.4);
                let hi = rim * (face.max(0.).powi(2) * 0.95 + (-face).max(0.).powi(2) * 0.70 + 0.25);
                let mist = 0.56 + 0.12 * (1. - y as f32 / h as f32);
                for c in 0..3 { let v = q[c] * (1. - mist) + 255. * mist; p[c] = v + (255. - v) * hi.min(1.) }
            }
            let al = m + sh * (1. - m);
            for c in 0..3 { d[i * 4 + c] = (p[c] * m).min(255. * al) as u8 }
            d[i * 4 + 3] = (al * 255.) as u8
        }
    }
    o
}
/// Spinner shared by the Windows 10 screens: dots chasing round a circle.
fn dots(ui: &mut Ui, x: f32, y: f32, k: f32, t: f32, ink: Col) {
    for i in 0..5 {
        let u = (t * 0.62 - i as f32 * 0.055).rem_euclid(1.);
        let e = u + 0.13 * (u * std::f32::consts::TAU).sin();
        let a = e * std::f32::consts::TAU + 1.57;
        ui.c.circle(x + k * a.cos(), y + k * a.sin(), k * 0.13, ink.a((u * 7.).min(1.).min((1. - u) * 7.)));
    }
}
/// The glowing ring of Windows 7.
fn ring7(ui: &mut Ui, x: f32, y: f32, k: f32, t: f32) {
    ui.c.ring(x, y, k, k * 0.30, rgb(0x2a6fb0).a(0.45));
    for i in 0..12 {
        let a = t * 5.2 - i as f32 * 0.16;
        ui.c.arc(x, y, k, a, a + 0.18, k * 0.30, rgb(0xbfe8ff).a(1. - i as f32 / 12.));
    }
    ui.c.ring(x, y, k * 1.16, 0.8, Col::WHITE.a(0.6));
    ui.c.ring(x, y, k * 0.84, 0.8, Col::WHITE.a(0.6));
}
fn wheel(ui: &mut Ui, x: f32, y: f32, k: f32, t: f32, ink: Col) {
    ui.c.ring(x, y, k, k * 0.16, ink.a(0.18));
    ui.c.arc(x, y, k, t * 5., t * 5. + 1.7, k * 0.16, ink);
}
pub(super) fn pic(ui: &mut Ui) -> std::sync::Arc<Pixmap> {
    if let Some(p) = &ui.cx.picture {
        return p.clone();
    }
    let th = &ui.cx.th;
    let k = format!("big-{}-{}", ui.cx.cfg.look.name(), th.dark);
    if let Some(p) = ui.cx.walls.get(&k) {
        return p.clone();
    }
    let p = std::sync::Arc::new(crate::wallpaper::render(ui.cx.cfg.look, th.dark, 1280, 800));
    ui.cx.walls.retain(|k, _| !k.starts_with("big-"));
    ui.cx.walls.insert(k, p.clone());
    p
}
pub(super) fn avatar(ui: &mut Ui, x: f32, y: f32, k: f32, square: bool) {
    let n = super::settings::prefs::user(ui.cx).chars().next().unwrap_or('U').to_uppercase().to_string();
    let a = ui.cx.th.accent;
    let q = R::center(x, y, k * 2., k * 2.);
    if square {
        ui.c.shadow(q.inset(-8.), 8., 16., 4., Col::BLACK.a(0.5));
        ui.c.rr_grad(q.inset(-8.), 8., Col::WHITE.a(0.75), rgb(0x9fc4e6).a(0.65), true);
        ui.c.stroke(q.inset(-8.), 8., 1., Col::WHITE.a(0.8));
        ui.c.rr_grad(q, 2., a.mix(Col::WHITE, 0.35), a.mix(Col::BLACK, 0.2), true);
    } else {
        ui.c.rr_grad(q, k, a.mix(Col::WHITE, 0.18), a.mix(Col::BLACK, 0.14), false);
    }
    ui.c.text(q, &n, F(k * 0.95, if square { LIGHT } else { SEMI }), Col::WHITE, Al::C);
}

impl Boot {
    pub fn startup() -> Boot {
        Boot { phase: Phase::Boot, t: 0., demo: false, seen: 0., rest: None, gone: false, custom: Default::default(), saver: None, shots: None, cut: None }
    }
    pub fn preview() -> Boot {
        Boot { demo: true, ..Self::startup() }
    }
    pub fn update() -> Boot {
        Boot { phase: Phase::Update, ..Self::startup() }
    }
    /// `gone` when it is being uninstalled
    pub fn quit(gone: bool) -> Boot {
        Boot { phase: Phase::Quit, gone, ..Self::startup() }
    }
    pub fn aod() -> Boot {
        Boot { phase: Phase::Aod, ..Self::startup() }
    }
    pub fn saver(name: &str, under: bool) -> Boot { Boot { saver: Some((name.into(), under)), ..Self::aod() } }
    /// For still pictures.
    pub fn at(phase: Phase) -> Boot {
        Boot { phase, ..Self::startup() }
    }
    fn to(&mut self, p: Phase, ui: &mut Ui) {
        self.phase = p;
        self.t = 0.;
        ui.m.animating = true
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        self.t += ui.dt;
        let (sw, sh) = ui.cx.screen;
        let f = r(0., 0., sw, sh);
        let th = ui.cx.th.clone();
        let go = ui.i.pressed || !ui.i.keys.is_empty() || !ui.i.text.is_empty();
        if self.demo && ui.key(Key::Esc) {
            self.to(Phase::Done, ui)
        }
        match self.phase {
            Phase::Boot => {
                self.boot(ui, f, &th);
                self.custom.warm(ui);
                ui.m.animating = true;
                // hold until the wallpaper is ready, but not for ever
                if self.t > 2.6 && (ui.cx.picture.is_some() || self.t > 7.) {
                    self.to(if ui.cx.cfg.boot_lock { Phase::Lock } else { Phase::Welcome }, ui)
                }
            }
            Phase::Lock => {
                if self.custom.draw(ui) {
                    // however a mod draws this page, any key or click leaves it, and it says so
                    if self.t > 6. {
                        ui.c.rr(R::center(f.cx(), f.bottom() - 22., 210., 24.), 12., Col::BLACK.a(0.45));
                        ui.c.text(R::center(f.cx(), f.bottom() - 22., 210., 24.), "Click or press any key", F(12., REG), Col::WHITE.a(0.9), Al::C);
                    }
                } else {
                    self.lock(ui, f, &th)
                }
                ui.m.blink = true;
                if go && self.t > 0.25 {
                    super::modview::ModLock::end(ui);
                    self.to(Phase::Welcome, ui)
                }
            }
            Phase::Welcome if th.liquid => {
                // the page lifts off, and the desktop is there already
                let e = ease(self.t / 0.55);
                ui.c.push(f, 1. - e);
                self.glass_lock(ui, f, e);
                ui.c.pop();
                ui.m.animating = true;
                // the bar and the Dock come up while it leaves
                if self.seen == 0. { self.seen = 1.; ui.cx.send(Cmd::BootDone) }
                if self.t > 0.55 { self.phase = Phase::Done }
            }
            Phase::Welcome => {
                self.welcome(ui, f, &th);
                ui.m.animating = true;
                if self.t > 1.5 {
                    self.to(Phase::Done, ui)
                }
            }
            Phase::Update => {
                self.update_page(ui, f, &th);
                ui.m.animating = true;
                if ui.key(Key::Esc) {
                    ui.cx.send(Cmd::BootDone)
                }
            }
            Phase::Quit => {
                self.quit_page(ui, f, &th);
                ui.m.animating = true;
                // long enough to read, then the way back begins
                if self.t > 2.2 && self.seen == 0. {
                    self.seen = 1.;
                    ui.cx.send(Cmd::QuitNow)
                }
            }
            Phase::Aod => {
                ui.m.pace = 1.;
                if self.saver.is_some() { self.saver_page(ui, f) } else { self.aod_page(ui, f); ui.m.animating = self.t < 1.4 }
                ui.m.blink = true;
                // a mouse that is bumped wakes it; one that trembles doesn't
                let m = ui.i.mouse;
                let at = *self.rest.get_or_insert(m);
                let moved = (m.0 - at.0).abs() + (m.1 - at.1).abs() > 14.;
                if (go || moved) && self.t > 0.5 && self.seen == 0. {
                    self.seen = 1.;
                    ui.cx.send(Cmd::BootDone)
                }
            }
            Phase::Done => {
                if !th.liquid { self.welcome(ui, f, &th) }
                if self.seen == 0. {
                    self.seen = 1.;
                    ui.cx.send(Cmd::BootDone)
                }
            }
        }
        // each new page fades up from the last colour
        if !matches!(self.phase, Phase::Update | Phase::Aod) && !(th.liquid && self.phase == Phase::Welcome) && self.t < 0.4 && self.phase != Phase::Done {
            ui.m.animating = true;
            ui.c.rect(f, Col::BLACK.a(1. - ease(self.t / 0.4)))
        }
    }

    // ---------------------------------------------------------------- startup

    fn boot(&mut self, ui: &mut Ui, f: R, th: &Theme) {
        ui.c.rect(f, Col::BLACK);
        let p = ease(self.t / 2.6);
        let w = Col::WHITE;
        let (x, y) = (f.cx(), f.cy());
        match th.fam {
            Fam::Mac => {
                ui.c.sym_w("shell", x, y - 50., 104., w, 1.9);
                bar(ui, R::center(x, y + 80., 210., 5.), p, w.a(0.95), w.a(0.22), 2.5);
            }
            Fam::Win10 => {
                ui.c.sym_w("shell", x, y - 60., 124., rgb(0x1f8ae0), 1.8);
                dots(ui, x, y + 130., 24., self.t, w);
            }
            Fam::Win7 => {
                // a light gathering into the mark
                let g = ease(self.t / 1.8);
                for i in 0..14 {
                    ui.c.circle(x, y - 50., 150. * g * (1. - i as f32 / 15.), rgb(0x3f9fe8).a(0.020 * g))
                }
                for i in 0..4 {
                    let a = i as f32 * 1.571 + (1. - g) * 3.;
                    let d = (1. - g) * 150.;
                    ui.c.circle(x + d * a.cos(), y - 50. + d * a.sin(), 10. * (1. - g) + 1., rgb([0xf06a3a, 0x7fc83a, 0x3a9ff0, 0xf5c83a][i]).a((1. - g) * 2.))
                }
                ui.c.sym_w("shell", x, y - 50., 100., rgb(0xd8f0ff).a(((g - 0.5) * 2.).max(0.)), 1.9);
                ui.c.text(R::center(x, y + 96., 500., 30.), "Starting SimpleOS", F(20., REG), w.a(0.92), Al::C);
                ui.c.text(R::center(x, f.bottom() - 46., 600., 20.), "Not affiliated with Microsoft", F(12., REG), w.a(0.35), Al::C);
            }
            Fam::Plasma if th.cin => {
                ui.c.rect(f, rgb(0x1d1f21));
                super::mint::mark(ui.c, th, x, y - 40., 5.2, w);
                super::mint::pulse(ui, x, y + 84., self.t, w);
            }
            Fam::Plasma if th.mate => {
                ui.c.rr_grad(f, 0., rgb(0x3a4a22), rgb(0x1b2410), false);
                super::mint::mark(ui.c, th, x, y - 50., 5.6, w);
                bar(ui, R::center(x, y + 70., 220., 7.), p, rgb(0xb6cb85), w.a(0.16), 2.);
                ui.c.text(R::center(x, y + 98., 400., 22.), "MATE", F(14., SEMI), w.a(0.75), Al::C);
            }
            Fam::Plasma => {
                ui.c.rr_grad(f, 0., rgb(0x1b2a36), rgb(0x0c1218), false);
                mark(ui.c, Fam::Plasma, x, y - 40., 4.2, w, th.accent);
                wheel(ui, x, y + 90., 17., self.t, w);
            }
            Fam::Gnome => {
                ui.c.sym_w("shell", x, y - 30., 92., w, 1.9);
                wheel(ui, x, y + 100., 15., self.t, w);
            }
        }
    }

    // ---------------------------------------------------------------- lock

    /// The page of the newest looks. `off` goes from 0 to 1 as it leaves.
    fn glass_lock(&mut self, ui: &mut Ui, f: R, off: f32) {
        let p = pic(ui);
        // the picture settles as the page comes
        let come = if self.phase == Phase::Lock { ease((self.t / 0.9).min(1.)) } else { 1. };
        if come < 1. { ui.m.animating = true }
        let k = 1. + 0.05 * (1. - come) + 0.04 * off;
        ui.c.cover(&p, R::center(f.cx(), f.cy(), f.w * k, f.h * k), 0.);
        let now = Local::now();
        let c = ui.cx.cfg.clone();
        let w = Col::WHITE;
        let bd = ui.cx.wall.clone();
        let s = ui.c.s;
        ui.c.push(f, come * (1. - off));
        let up = -18. * (1. - come) - 70. * off;
        let soft = |ui: &mut Ui, q: R, s: &str, f: F, c: Col| { ui.c.text(q.off(0., 1.2), s, f, Col::BLACK.a(0.30), Al::C); ui.c.text(q, s, f, c, Al::C); };
        // the day, and the time below it
        let z = (f.h * 0.185).clamp(90., 230.);
        let top = f.h * 0.075;
        soft(ui, r(f.x, top + up, f.w, 30.), &now.format("%A, %B %-d").to_string(), F((f.h * 0.024).clamp(18., 27.), SEMI), w.a(0.96));
        let tm = now.format(if c.clock_24h { "%H:%M" } else { "%-I:%M" }).to_string();
        let size = (measure(&tm, F(z, BOLD)) + 2. * PAD + z * 0.1, z * 1.24 * 1.12);
        let at = ((f.cx() - size.0 / 2.).round(), (top + 20.).round());
        let key = format!("{tm} {z:.1} {s:.2} {}", bd.id);
        if self.cut.as_ref().is_none_or(|c| c.0 != key) { self.cut = Some((key, std::sync::Arc::new(numerals(&tm, z, at, size, s, &bd)))) }
        if let Some((_, g)) = &self.cut { let g = g.clone(); ui.c.image(&g, r(at.0, at.1 + up, size.0, size.1), 1.) }
        // what one wants to know at a glance
        let mut l: Vec<(String, String)> = vec![];
        if let Some(n) = crate::weather::now(c.city_at) { let (i, t) = crate::weather::sky(n.code, n.day); l.push((i.to_string(), format!("{:.0}°  {t}", if c.fahrenheit { n.t * 1.8 + 32. } else { n.t }))) }
        if let Some((b, on)) = ui.cx.sys.battery { l.push((if on { "battery-charging" } else { "battery" }.into(), format!("{b}%"))) }
        let n = ui.cx.sys.notes.len();
        if n > 0 && !c.quiet() { l.push(("bell".into(), format!("{n} notification{}", if n == 1 { "" } else { "s" }))) }
        let fo = F(14.5, SEMI);
        let ws: Vec<f32> = l.iter().map(|i| measure(&i.1, fo) + 24.).collect();
        let mut x = f.cx() - (ws.iter().sum::<f32>() + 26. * ws.len().saturating_sub(1) as f32) / 2.;
        let y = at.1 + size.1 + 14. + up;
        for ((i, t), iw) in l.iter().zip(&ws) {
            ui.c.sym_w(i, x + 9., y + 1.2, 17., Col::BLACK.a(0.28), 2.1);
            ui.c.sym_w(i, x + 9., y, 17., w.a(0.95), 2.1);
            for (o, c) in [(1.2, Col::BLACK.a(0.30)), (0., w.a(0.95))] { ui.c.text(r(x + 24., y - 11. + o, iw - 18., 22.), t, fo, c, Al::L); }
            x += iw + 26.
        }
        let down = 14. * (1. - come) + 60. * off;
        let y = f.bottom() - 118. + down;
        // the song that plays, on a piece of glass
        if let Some(m) = ui.cx.sys.media.clone().filter(|m| m.playing) {
            let q = R::center(f.cx(), y - 104., 340., 74.);
            ui.c.shadow(q, 22., 26., 8., Col::BLACK.a(0.22));
            ui.c.glass(q, 22., &bd, Glass { tint: Col::BLACK.a(0.16), ..ui.cx.th.glass_menu });
            let a = r(q.x + 11., q.y + 11., 52., 52.);
            match &m.art { Some(p) => ui.c.image_rr(p, a, 11., 1.), None => { ui.c.rr_grad(a, 11., rgb(0xfa5a7d), rgb(0xe0284f), false); ui.c.sym_w("music", a.cx(), a.cy(), 23., w, 2.) } }
            ui.c.text(r(a.right() + 13., q.y + 17., q.w - 122., 20.), &fit(&m.title, F(14.5, SEMI), q.w - 122., false), F(14.5, SEMI), w, Al::L);
            ui.c.text(r(a.right() + 13., q.y + 37., q.w - 122., 20.), &fit(&m.artist, F(13., REG), q.w - 122., false), F(13., REG), w.a(0.8), Al::L);
            // bars that move with nothing in particular
            for i in 0..4 { let t = self.t * (3.1 + i as f32 * 0.7) + i as f32 * 1.7; let h = 7. + 6. * (t.sin() * 0.5 + 0.5) + 4. * ((t * 1.7).sin() * 0.5 + 0.5); ui.c.rr(R::center(q.right() - 36. + i as f32 * 5.6, q.cy(), 3.2, h), 1.6, w.a(0.9)) }
            ui.m.pace = 0.05
        } else { ui.m.pace = 0.5 }
        avatar(ui, f.cx(), y, 30., false);
        ui.c.ring(f.cx(), y, 30.6, 1.2, w.a(0.45));
        let user = super::settings::prefs::user(ui.cx);
        soft(ui, R::center(f.cx(), y + 49., 400., 22.), &user, F(15.5, SEMI), w);
        // the hint breathes, so that nobody waits for nothing
        let a = 0.62 + 0.22 * (self.t * 1.6).sin();
        soft(ui, R::center(f.cx(), y + 73., 400., 20.), "Click or press any key", F(12.8, MED), w.a(a));
        ui.c.pop()
    }
    fn lock(&mut self, ui: &mut Ui, f: R, th: &Theme) {
        if th.liquid { return self.glass_lock(ui, f, 0.) }
        let p = pic(ui);
        ui.c.cover(&p, f, 0.);
        let now = Local::now();
        let c = &ui.cx.cfg;
        let tm = now.format(if c.clock_24h { "%H:%M" } else { "%-I:%M" }).to_string();
        let day = now.format("%A, %B %-d").to_string();
        let w = Col::WHITE;
        let user = super::settings::prefs::user(ui.cx);
        let bd = ui.cx.wall.clone();
        let soft = |ui: &mut Ui, q: R, s: &str, f: F, c: Col, al: Al| {
            ui.c.text(q.off(0., 1.5), s, f, Col::BLACK.a(0.28), al);
            ui.c.text(q, s, f, c, al);
        };
        match th.fam {
            Fam::Mac => {
                let z = (f.h * 0.155).clamp(80., 190.);
                soft(ui, r(f.x, f.y + f.h * 0.085, f.w, 30.), &now.format("%a %b %-d").to_string(), F(22., SEMI), w.a(0.95), Al::C);
                let q = r(f.x, f.y + f.h * 0.085 + 26., f.w, z * 1.15);
                if th.liquid {
                    // numerals cut from the same glass as the panels
                    ui.c.text(q.off(0., 2.), &tm, F(z, SEMI), Col::BLACK.a(0.16), Al::C);
                    ui.c.text(q, &tm, F(z, SEMI), w.a(0.66), Al::C);
                    ui.c.text(q.off(0., -1.), &tm, F(z, SEMI), w.a(0.22), Al::C);
                } else {
                    soft(ui, q, &tm, F(z, BOLD), w.a(0.94), Al::C);
                }
                let y = f.bottom() - 120.;
                avatar(ui, f.cx(), y, 27., false);
                soft(ui, R::center(f.cx(), y + 44., 400., 22.), &user, F(15., SEMI), w, Al::C);
                soft(ui, R::center(f.cx(), y + 68., 400., 20.), "Click or press any key", F(12.5, REG), w.a(0.85), Al::C);
            }
            Fam::Win10 if th.eleven => {
                let z = (f.h * 0.135).clamp(76., 150.);
                soft(ui, r(f.x, f.y + f.h * 0.10, f.w, z * 1.15), &tm, F(z, SEMI), w, Al::C);
                soft(ui, r(f.x, f.y + f.h * 0.10 + z * 1.12, f.w, 30.), &day, F(20., REG), w, Al::C);
            }
            Fam::Win10 => {
                let z = (f.h * 0.135).clamp(70., 150.);
                let x = f.x + f.w * 0.022 + 10.;
                let y = f.bottom() - z * 2.05 - 20.;
                soft(ui, r(x, y, f.w * 0.7, z * 1.2), &tm, F(z, LIGHT), w, Al::L);
                soft(ui, r(x + 6., y + z * 1.18, f.w * 0.7, z * 0.55), &day, F(z * 0.44, LIGHT), w, Al::L);
                let mut ix = f.right() - 40.;
                if let Some((b, ch)) = ui.cx.sys.battery {
                    super::menubar::battery(ui.c, ix - 24., f.bottom() - 42., b, ch, w);
                    ix -= 58.
                }
                super::menubar::wifi(ui.c, ix, f.bottom() - 34., 1.4, ui.cx.sys.wifi.as_ref().map_or(3, |w| w.bars), w);
            }
            Fam::Win7 => {
                ui.c.rect(f, rgb(0x0a3f78).a(0.25));
                let y = f.cy() - 60.;
                avatar(ui, f.cx(), y, 62., true);
                soft(ui, R::center(f.cx(), y + 102., 500., 32.), &user, F(24., REG), w, Al::C);
                soft(ui, R::center(f.cx(), y + 130., 500., 20.), "Locked", F(13.5, REG), w.a(0.9), Al::C);
                let q = R::center(f.cx(), y + 176., 150., 30.);
                ui.c.rr_grad(q, 4., w.a(0.55), rgb(0x5fa6e0).a(0.45), false);
                ui.c.stroke(q, 4., 1., w.a(0.75));
                ui.c.text(q, "Click to continue", F(13., REG), w, Al::C);
                soft(ui, R::center(f.cx(), f.bottom() - 60., 500., 30.), &format!("{tm}  ·  {day}"), F(16., REG), w.a(0.9), Al::C);
            }
            Fam::Plasma if th.mate => {
                // a plain dialog in the middle of the picture
                ui.c.rect(f, Col::BLACK.a(0.28));
                let q = R::center(f.cx(), f.cy(), 380., 250.);
                ui.c.shadow(q, 6., 30., 8., Col::BLACK.a(0.5));
                ui.c.rr(q, 6., th.toolbar);
                ui.c.stroke(q, 6., 1., th.text.a(0.25));
                ui.c.text(r(q.x, q.y + 20., q.w, 40.), &tm, F(34., REG), th.text, Al::C);
                ui.c.text(r(q.x, q.y + 62., q.w, 22.), &day, F(14., REG), th.text2, Al::C);
                avatar(ui, q.x + 72., q.y + 134., 27., false);
                ui.c.text(r(q.x + 116., q.y + 114., 220., 22.), &user, F(16., BOLD), th.text, Al::L);
                ui.c.text(r(q.x + 116., q.y + 136., 220., 20.), "This desktop is locked", F(12.5, REG), th.text2, Al::L);
                let b = r(q.right() - 116., q.bottom() - 46., 98., 30.);
                ui.c.rr_grad(b, 4., th.accent.mix(Col::WHITE, 0.12), th.accent, false);
                ui.c.text(b, "Unlock", F(13., SEMI), Col::WHITE, Al::C);
            }
            Fam::Plasma if th.cin => {
                ui.c.rect(f, Col::BLACK.a(0.34));
                let z = (f.h * 0.12).clamp(64., 130.);
                soft(ui, r(f.x + f.w * 0.06, f.h * 0.60, f.w * 0.8, z * 1.2), &tm, F(z, LIGHT), w, Al::L);
                soft(ui, r(f.x + f.w * 0.06 + 6., f.h * 0.60 + z * 1.15, f.w * 0.8, 34.), &day, F(24., REG), w, Al::L);
                let q = R::center(f.cx(), f.h * 0.36, 300., 190.);
                ui.c.rr(q, 14., rgb(0x1f2022).a(0.80));
                avatar(ui, q.cx(), q.y + 52., 30., false);
                ui.c.text(r(q.x, q.y + 92., q.w, 24.), &user, F(16.5, SEMI), w, Al::C);
                let b = R::center(q.cx(), q.bottom() - 34., 180., 34.);
                ui.c.rr(b, 7., th.accent);
                ui.c.text(b, "Unlock", F(13.5, SEMI), Col::WHITE, Al::C);
            }
            Fam::Plasma => {
                ui.c.glass(f, 0., &bd, Glass { tint: Col::BLACK.a(0.30), lens: 0., rim: 0., sat: 1.1, frost: 1., side: 0. });
                let z = (f.h * 0.095).clamp(56., 110.);
                soft(ui, r(f.x, f.h * 0.16, f.w, z * 1.2), &tm, F(z, REG), w, Al::C);
                soft(ui, r(f.x, f.h * 0.16 + z * 1.2, f.w, 34.), &day, F(24., REG), w, Al::C);
                let y = f.cy() + 40.;
                avatar(ui, f.cx(), y, 48., false);
                ui.c.ring(f.cx(), y, 51., 2., w.a(0.8));
                soft(ui, R::center(f.cx(), y + 76., 400., 24.), &user, F(17., REG), w, Al::C);
                let q = R::center(f.cx(), y + 118., 180., 34.);
                ui.c.rr(q, 4., th.toolbar);
                ui.c.stroke(q, 4., 1., th.accent);
                ui.c.text(q, "Unlock", F(13., REG), th.text, Al::C);
            }
            Fam::Gnome => {
                ui.c.glass(f, 0., &bd, Glass { tint: Col::BLACK.a(0.36), lens: 0., rim: 0., sat: 1.1, frost: 1., side: 0. });
                let z = (f.h * 0.115).clamp(64., 130.);
                soft(ui, r(f.x, f.h * 0.30, f.w, z * 1.2), &tm, F(z, LIGHT), w, Al::C);
                soft(ui, r(f.x, f.h * 0.30 + z * 1.15, f.w, 34.), &day, F(23., REG), w, Al::C);
                ui.c.text(R::center(f.cx(), f.bottom() - 80., 500., 24.), "Click or press a key to unlock", F(15., REG), w.a(0.8), Al::C);
            }
        }
    }
    fn welcome(&mut self, ui: &mut Ui, f: R, th: &Theme) {
        let p = pic(ui);
        ui.c.cover(&p, f, 0.);
        let bd = ui.cx.wall.clone();
        let w = Col::WHITE;
        let user = super::settings::prefs::user(ui.cx);
        if th.fam != Fam::Win7 {
            ui.c.glass(f, 0., &bd, Glass { tint: Col::BLACK.a(0.28), lens: 0., rim: 0., sat: 1.1, frost: 1., side: 0. })
        } else {
            ui.c.rect(f, rgb(0x0a3f78).a(0.25))
        }
        let (x, y) = (f.cx(), f.cy());
        match th.fam {
            Fam::Mac => {
                avatar(ui, x, y - 20., 46., false);
                ui.c.text(R::center(x, y + 52., 400., 28.), &user, F(20., SEMI), w, Al::C);
                wheel(ui, x, y + 92., 9., self.t, w);
            }
            Fam::Win10 => {
                avatar(ui, x, y - 90., 96., false);
                ui.c.text(R::center(x, y + 44., 700., 52.), &user, F(38., LIGHT), w, Al::C);
                dots(ui, x - 58., y + 104., 13., self.t, w);
                ui.c.text(r(x - 34., y + 90., 200., 28.), "Welcome", F(17., REG), w, Al::L);
            }
            Fam::Win7 => {
                ring7(ui, x - 74., y, 15., self.t);
                ui.c.text(r(x - 44., y - 21., 300., 42.), "Welcome", F(31., REG), w, Al::L);
            }
            Fam::Plasma if th.cin || th.mate => {
                super::mint::mark(ui.c, th, x, y - 40., 4.6, w);
                super::mint::pulse(ui, x, y + 84., self.t, w);
            }
            Fam::Plasma => {
                mark(ui.c, Fam::Plasma, x, y - 40., 4.2, w, th.accent);
                wheel(ui, x, y + 90., 17., self.t, w);
            }
            Fam::Gnome => {
                avatar(ui, x, y - 30., 60., false);
                ui.c.text(R::center(x, y + 62., 400., 32.), &user, F(22., BOLD), w, Al::C);
                wheel(ui, x, y + 110., 12., self.t, w);
            }
        }
    }

    // ---------------------------------------------------------------- leaving

    /// "Quitting SimpleOS", as each system would say goodbye.
    fn quit_page(&mut self, ui: &mut Ui, f: R, th: &Theme) {
        let (x, y) = (f.cx(), f.cy());
        let w = Col::WHITE;
        let t = if self.gone { "Removing SimpleOS" } else { "Quitting SimpleOS" };
        let sub = crate::plat::os("Putting your Windows desktop back");
        let p = ease(self.t / 2.2);
        match th.fam {
            Fam::Mac => {
                ui.c.rect(f, Col::BLACK);
                ui.c.sym_w("shell", x, y - 70., 104., w, 1.9);
                bar(ui, R::center(x, y + 50., 210., 5.), p, w.a(0.95), w.a(0.22), 2.5);
                ui.c.text(R::center(x, y + 88., 600., 28.), t, F(17., SEMI), w, Al::C);
                ui.c.text(R::center(x, y + 114., 600., 22.), &sub, F(13.5, REG), w.a(0.65), Al::C);
            }
            Fam::Win10 if th.eleven => {
                ui.c.rect(f, Col::BLACK);
                wheel(ui, x, y - 40., 24., self.t, w);
                ui.c.text(R::center(x, y + 24., 700., 36.), t, F(24., SEMI), w, Al::C);
                ui.c.text(R::center(x, y + 58., 700., 24.), &sub, F(15., REG), w.a(0.7), Al::C);
            }
            Fam::Win10 => {
                ui.c.rect(f, th.accent.mix(Col::BLACK, 0.32));
                dots(ui, x, y - 60., 26., self.t, w);
                ui.c.text(R::center(x, y + 14., 800., 40.), t, F(28., LIGHT), w, Al::C);
                ui.c.text(R::center(x, y + 52., 800., 26.), &sub, F(16., REG), w.a(0.8), Al::C);
            }
            Fam::Win7 => {
                let p = pic(ui);
                ui.c.cover(&p, f, 0.);
                ui.c.rect(f, rgb(0x0a3f78).a(0.35));
                let n = measure(t, F(27., REG));
                ring7(ui, x - n / 2. - 34., y, 15., self.t);
                ui.c.text(R::center(x, y - 2., n + 20., 42.), t, F(27., REG), w, Al::C);
                ui.c.text(R::center(x, y + 40., 700., 24.), &sub, F(14., REG), w.a(0.85), Al::C);
            }
            Fam::Plasma if th.cin => {
                ui.c.rect(f, rgb(0x1d1f21));
                super::mint::mark(ui.c, th, x, y - 60., 4.6, w);
                super::mint::pulse(ui, x, y + 44., self.t, w);
                ui.c.text(R::center(x, y + 92., 600., 28.), t, F(18., SEMI), w, Al::C);
                ui.c.text(R::center(x, y + 118., 600., 22.), &sub, F(13.5, REG), w.a(0.65), Al::C);
            }
            Fam::Plasma if th.mate => {
                ui.c.rr_grad(f, 0., rgb(0x3a4a22), rgb(0x1b2410), false);
                super::mint::mark(ui.c, th, x, y - 64., 5., w);
                bar(ui, R::center(x, y + 40., 220., 7.), p, rgb(0xb6cb85), w.a(0.16), 2.);
                ui.c.text(R::center(x, y + 78., 600., 26.), t, F(17., SEMI), w, Al::C);
                ui.c.text(R::center(x, y + 102., 600., 22.), &sub, F(13.5, REG), w.a(0.7), Al::C);
            }
            Fam::Plasma => {
                ui.c.rr_grad(f, 0., rgb(0x1b2a36), rgb(0x0c1218), false);
                mark(ui.c, Fam::Plasma, x, y - 60., 4.2, w, th.accent);
                wheel(ui, x, y + 40., 17., self.t, w);
                ui.c.text(R::center(x, y + 92., 600., 28.), t, F(18., REG), w, Al::C);
                ui.c.text(R::center(x, y + 118., 600., 22.), &sub, F(13.5, REG), w.a(0.65), Al::C);
            }
            Fam::Gnome => {
                ui.c.rect(f, rgb(0x17171a));
                ui.c.sym_w("shell", x, y - 60., 84., w, 1.9);
                wheel(ui, x, y + 34., 15., self.t, w);
                ui.c.text(R::center(x, y + 84., 600., 30.), t, F(20., BOLD), w, Al::C);
                ui.c.text(R::center(x, y + 112., 600., 22.), &sub, F(14., REG), w.a(0.65), Al::C);
            }
        }
    }

    // ---------------------------------------------------------------- the dark screen

    /// The time, over a scene that the graphics card draws under this window, or over one's own pictures.
    fn saver_page(&mut self, ui: &mut Ui, f: R) {
        let (name, under) = self.saver.clone().unwrap();
        if name == "Pictures" {
            let s = self.shots.get_or_insert_with(|| {
                let l = crate::plat::known("Pictures").map(|root| crate::labels::Smart { root, kind: 2, ..Default::default() }.find()).unwrap_or_default();
                let mut l: Vec<String> = l.into_iter().filter(|p| p.3 > 60_000).map(|p| p.0.to_string_lossy().into()).collect();
                // in another order every time
                let mut n = crate::clock::millis() as u64 | 1;
                for i in (1..l.len()).rev() { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); l.swap(i, (n >> 33) as usize % (i + 1)) }
                (l, 0, 0.)
            });
            ui.c.rect(f, Col::BLACK);
            s.2 += ui.dt;
            if s.2 > 9. && !s.0.is_empty() { (s.1, s.2) = ((s.1 + 1) % s.0.len(), 0.) }
            let at = |n: usize| s.0.get(n).cloned();
            let last = if s.1 == 0 { s.0.len().saturating_sub(1) } else { s.1 - 1 };
            let k = ease((s.2 / 1.4).min(1.));
            for (p, a) in [(at(last), 1.), (at(s.1), k)] {
                if a < 1. || k >= 1. || p == at(last) { if let Some(i) = p.and_then(|p| ui.cx.icons.raw(&format!("thumb:{p}"))) { ui.c.push(f, a); ui.c.cover(&i, f, 0.); ui.c.pop() } }
            }
            ui.m.animating = s.2 < 1.5;
        } else if !under { ui.c.rect(f, Col::BLACK) } else {
            // nearly nothing, so that the pointer still finds this window
            ui.c.rect(f, Col::BLACK.a(0.012));
            ui.m.animating = self.t < 1.4
        }
        if !ui.cx.cfg.saver_clock { return }
        let now = Local::now();
        let a = ease(((self.t - 0.2) / 1.1).clamp(0., 1.));
        let t = now.format(if ui.cx.cfg.clock_24h { "%H:%M" } else { "%-I:%M" }).to_string();
        for (o, c) in [(1.5, Col::BLACK.a(0.28 * a)), (0., Col::WHITE.a(0.94 * a))] {
            ui.c.text(R::center(f.cx(), f.h * 0.155 + o, 800., 30.), &now.format("%A, %B %-d").to_string(), F(21., SEMI), c, Al::C);
            ui.c.text(R::center(f.cx(), f.h * 0.155 + 72. + o, 1000., 130.), &t, F(108., SEMI), c, Al::C);
        }
    }
    fn aod_page(&mut self, ui: &mut Ui, f: R) {
        ui.c.rect(f, Col::BLACK);
        let now = Local::now();
        let c = ui.cx.cfg.clone();
        let mac = ui.cx.th.fam == Fam::Mac;
        // it wanders along a slow curve, a little every minute, so no spot of the screen wears out
        let n = (now.timestamp() / 60) as f32;
        let (dx, dy) = ((n * 0.61).sin() * f.w * 0.06, (n * 0.37).cos() * f.h * 0.07);
        let a = ease(((self.t - 0.1) / 1.2).clamp(0., 1.));
        let ink = rgb(0xd4d7de);
        let (x, y) = (f.cx() + dx, f.h * 0.40 + dy);
        let t = now.format(if c.clock_24h { "%H:%M" } else { "%-I:%M" }).to_string();
        ui.c.text(R::center(x, y - 78., 700., 30.), &now.format("%A, %B %-d").to_string(), F(20., MED), ink.a(0.50 * a), Al::C);
        ui.c.text(R::center(x, y, 900., 130.), &t, F(112., if mac { SEMI } else { LIGHT }), ink.a(0.62 * a), Al::C);
        let mut y = y + 92.;
        if let Some((p, on)) = ui.cx.sys.battery {
            let s = format!("{p}%");
            let w = measure(&s, F(14., MED));
            ui.c.sym_w(if on { "battery-charging" } else { "battery" }, x - w / 2. - 6., y, 19., if on { rgb(0x34c759) } else { ink }.a(0.55 * a), 1.9);
            ui.c.text(R::center(x + 10., y, w + 10., 20.), &s, F(14., MED), ink.a(0.5 * a), Al::C);
            y += 34.
        }
        if c.aod_media {
            let n = ui.cx.sys.notes.len();
            if n > 0 && !c.quiet() {
                let s = format!("{n} notification{}", if n == 1 { "" } else { "s" });
                let w = measure(&s, F(14., MED));
                ui.c.sym_w("bell", x - w / 2. - 8., y, 15., ink.a(0.5 * a), 2.);
                ui.c.text(R::center(x + 8., y, w + 10., 20.), &s, F(14., MED), ink.a(0.5 * a), Al::C);
                y += 34.
            }
            if let Some(m) = ui.cx.sys.media.clone().filter(|m| m.playing) {
                let l = fit(&format!("{}  ·  {}", m.title, m.artist), F(14., MED), 420., false);
                let w = measure(&l, F(14., MED));
                ui.c.sym_w("music", x - w / 2. - 9., y, 15., ink.a(0.5 * a), 2.);
                ui.c.text(R::center(x + 8., y, w + 10., 20.), &l, F(14., MED), ink.a(0.5 * a), Al::C);
            }
        }
    }

    // ---------------------------------------------------------------- updates

    fn update_page(&mut self, ui: &mut Ui, f: R, th: &Theme) {
        let u = ui.cx.sys.update.clone();
        let pct = ui.anim(hid("bupd", 0), u.pct, 3.);
        let n = format!("{:.0}%", pct * 100.);
        let win = u.windows_busy;
        let (x, y) = (f.cx(), f.cy());
        let w = Col::WHITE;
        let msg = if u.msg.is_empty() { "Getting ready".to_string() } else { u.msg.clone() };
        match th.fam {
            Fam::Mac => {
                ui.c.rect(f, Col::BLACK);
                ui.c.sym_w("shell", x, y - 60., 104., w, 1.9);
                bar(ui, R::center(x, y + 70., 230., 5.), pct, w.a(0.95), w.a(0.22), 2.5);
                ui.c.text(R::center(x, y + 100., 600., 22.), &msg, F(14., REG), w.a(0.8), Al::C);
            }
            Fam::Win10 => {
                ui.c.rect(f, rgb(0x0063b1));
                dots(ui, x, y - 74., 28., self.t, w);
                ui.c.text(R::center(x, y + 6., 800., 38.), &format!("Working on updates  {n} complete"), F(25., LIGHT), w, Al::C);
                ui.c.text(R::center(x, y + 44., 800., 34.), "Don't turn off your PC. This will take a while.", F(25., LIGHT), w, Al::C);
                ui.c.text(R::center(x, y + 92., 800., 24.), &msg, F(15., REG), w.a(0.8), Al::C);
            }
            Fam::Win7 => {
                let p = pic(ui);
                ui.c.cover(&p, f, 0.);
                ui.c.rect(f, rgb(0x0a3f78).a(0.35));
                ring7(ui, x - 170., y - 12., 15., self.t);
                ui.c.text(r(x - 138., y - 38., 500., 28.), "Configuring updates", F(19., REG), w, Al::L);
                ui.c.text(r(x - 138., y - 10., 500., 28.), &format!("{n} complete"), F(19., REG), w, Al::L);
                ui.c.text(r(x - 138., y + 18., 500., 28.), "Do not turn off your computer.", F(19., REG), w, Al::L);
                ui.c.text(R::center(x, y + 76., 700., 24.), &msg, F(13.5, REG), w.a(0.8), Al::C);
            }
            _ => {
                let kde = th.fam == Fam::Plasma;
                if th.cin { ui.c.rect(f, rgb(0x1d1f21)) } else if th.mate { ui.c.rr_grad(f, 0., rgb(0x3a4a22), rgb(0x1b2410), false) } else if kde { ui.c.rr_grad(f, 0., rgb(0x1b2a36), rgb(0x0c1218), false) } else { ui.c.rect(f, rgb(0x17171a)) }
                ui.c.sym_w("shell", x, y - 80., 84., w, 1.9);
                ui.c.text(R::center(x, y + 14., 700., 34.), "Installing Updates…", F(24., if kde { REG } else { BOLD }), w, Al::C);
                bar(ui, R::center(x, y + 54., 320., if kde { 6. } else { 8. }), pct, th.accent, w.a(0.18), 4.);
                ui.c.text(R::center(x, y + 86., 700., 24.), &format!("{n}  ·  {msg}"), F(14., REG), w.a(0.75), Al::C);
            }
        }
        if win {
            ui.c.text(R::center(x, f.bottom() - 40., 700., 20.), "Press Esc to keep using your PC while this finishes", F(12.5, REG), w.a(0.6), Al::C);
        }
    }
}
