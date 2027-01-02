//! What goes between the shell and those of its own apps that run in a sealed box. The app draws with the same tools
//! as everything else, but its strokes are only written down; the shell reads them, checks every one, and draws them
//! itself. So the app never touches the screen, and it can be drawn by the graphics card like the rest.
use crate::config::Fam;
use crate::gfx::*;
use crate::icons::Outfit;
use crate::record::Op;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What the shell tells the app before each picture. Large things are only sent when they have changed.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Turn {
    /// Size of the window with its shadow, points per pixel, and where it is on the screen
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub at: (f32, f32),
    pub screen: (f32, f32),
    pub dt: f32,
    pub input: crate::ui::Input,
    pub cfg: Option<String>,
    /// The names of this computer and of who uses it
    pub host: Option<(String, String)>,
    pub view: Option<crate::sender::engine::View>,
    /// A conversation or page to go to
    pub go: Option<String>,
    pub mac: bool,
    // ---- only for Settings
    /// The theme in use, if it isn't one of the looks: its name, and what it says
    pub over: Option<(String, String)>,
    /// What the mods in use ask for
    pub mod_tweak: crate::tweak::Tweak,
    pub mod_wallpaper: Option<String>,
    pub sys: Option<crate::sys::Sys>,
    /// Why a plugin doesn't run, in their order
    pub wrong: Vec<Option<String>>,
    pub mods: Option<Vec<crate::mods::Info>>,
    /// Another PC has left settings
    pub cloud: bool,
    /// The account's engine runs
    pub engine: bool,
    /// Changes chosen in a menu this window has opened
    pub calls: Vec<u32>,
}
/// What Settings shows at once, before the system has caught up.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quick {
    pub volume: Option<f32>,
    pub muted: Option<bool>,
    pub brightness: Option<f32>,
    pub bluetooth: Option<bool>,
    pub idle: bool,
}
/// What the app wants done afterwards. Nothing else can be asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Want {
    Copy(String),
    Drag,
    Finder(String),
    Picture(String),
    /// Asks before it opens a page: title, text, button, address
    Link(String, String, String, String),
    Settings(String),
    Dismiss,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    /// 1 to close the window, 2 to put it away, 3 to fill the screen
    pub act: u8,
    pub wants: Vec<Want>,
    pub dos: Vec<crate::sender::engine::Do>,
    /// Settings it changed: whether they are kept the same on all PCs
    pub sync: Option<bool>,
    pub animating: bool,
    pub blink: bool,
    pub pace: f32,
    pub active: bool,
    /// Which conversation is being looked at
    pub watching: Option<String>,
    // ---- only for Settings
    pub cfg: Option<String>,
    /// It went back from somebody's theme to a plain look
    pub left: bool,
    pub cmds: Vec<crate::sys::Cmd>,
    pub quick: Quick,
}

// ---------------------------------------------------------------- strokes

const FAMS: [Fam; 5] = [Fam::Mac, Fam::Plasma, Fam::Gnome, Fam::Win10, Fam::Win7];

#[derive(Default)]
pub struct Pen(pub Vec<u8>);
impl Pen {
    fn b(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }
    fn f(&mut self, v: &[f32]) {
        for x in v {
            self.0.extend(x.to_le_bytes())
        }
    }
    fn r(&mut self, q: &R) {
        self.f(&[q.x, q.y, q.w, q.h])
    }
    fn c(&mut self, c: &Col) {
        self.0.extend([c.0, c.1, c.2, c.3])
    }
    fn s(&mut self, s: &str) {
        self.u(s.len() as u32);
        self.0.extend(s.as_bytes())
    }
    /// Writes one stroke down. `pic` gives a picture's number.
    pub fn op(&mut self, o: &Op, mut pic: impl FnMut(&crate::record::Keep) -> u32) {
        match o {
            Op::Rect(q, c) => { self.b(1); self.r(q); self.c(c) }
            Op::Rr(q, k, c) => { self.b(2); self.r(q); self.f(&[*k]); self.c(c) }
            Op::Rr4(q, k, c) => { self.b(3); self.r(q); self.f(k); self.c(c) }
            Op::Grad(q, k, a, b, d) => { self.b(4); self.r(q); self.f(&[*k]); self.c(a); self.c(b); self.b(*d as u8) }
            Op::Stroke(q, k, w, c) => { self.b(5); self.r(q); self.f(&[*k, *w]); self.c(c) }
            Op::Line(p, w, c) => { self.b(6); self.u(p.len() as u32); p.iter().for_each(|p| self.f(&[p.0, p.1])); self.f(&[*w]); self.c(c) }
            Op::Poly(p, c) => { self.b(7); self.u(p.len() as u32); p.iter().for_each(|p| self.f(&[p.0, p.1])); self.c(c) }
            Op::Circle(x, y, k, c) => { self.b(8); self.f(&[*x, *y, *k]); self.c(c) }
            Op::Ring(x, y, k, w, c) => { self.b(9); self.f(&[*x, *y, *k, *w]); self.c(c) }
            Op::Image(p, q, k, a) => { let n = pic(p); self.b(10); self.u(n); self.r(q); self.f(&[*k, *a]) }
            Op::Cover(p, q, k) => { let n = pic(p); self.b(11); self.u(n); self.r(q); self.f(&[*k]) }
            Op::Sym(n, x, y, z, c, w) => { self.b(12); self.s(n); self.f(&[*x, *y, *z, *w]); self.c(c) }
            Op::Text(x, y, s, f, c) => { self.b(13); self.f(&[*x, *y, f.0]); self.u(f.1 as u32); self.c(c); self.s(s) }
            Op::Shadow(q, k, b, d, c) => { self.b(14); self.r(q); self.f(&[*k, *b, *d]); self.c(c) }
            Op::Glass(q, k, _, g) => { self.b(15); self.r(q); self.f(&[*k, g.lens, g.rim, g.sat, g.frost, g.side]); self.c(&g.tint) }
            Op::Clip(q, k) => { self.b(16); self.r(q); self.f(&[*k]) }
            Op::Push { q, alpha, .. } => { self.b(17); self.r(q); self.f(&[*alpha]) }
            Op::Pop => self.b(18),
            Op::PopScaled(k, x, y) => { self.b(19); self.f(&[*k, *x, *y]) }
            Op::Over(p, a, q, k, g) => { let n = pic(p); self.b(22); self.u(n); self.r(a); self.r(q); self.f(&[*k, g.lens, g.rim, g.sat, g.frost, g.side]); self.c(&g.tint) }
            Op::Here(q, k, g) => { self.b(25); self.r(q); self.f(&[*k, g.lens, g.rim, g.sat, g.frost, g.side]); self.c(&g.tint) }
            Op::Mist(q, k) => { self.b(23); self.r(q); self.f(&[*k]) }
            Op::Glow(q, k, t, z, a) => { self.b(24); self.r(q); self.f(&[*k, t.0, t.1, *z, *a]) }
            Op::Veil(..) | Op::Speech(..) => {}
            #[cfg(target_arch = "wasm32")]
            Op::File(p, n, d, q, c) => { self.b(21); self.s(p); self.s(n); self.b(*d as u8); self.r(q); self.c(c) }
            #[cfg(target_arch = "wasm32")]
            Op::App(k, n, q, a, st, dark, d) => {
                self.b(20); self.s(k); self.s(n); self.r(q); self.f(&[*a]); self.b(*st as u8); self.b(*dark as u8);
                self.b(FAMS.iter().position(|f| *f == d.fam).unwrap_or(0) as u8);
                self.b(d.own as u8); self.b(d.glass as u8); self.c(&d.tint); self.b(d.shade.map_or(2, |s| s as u8)); self.b(d.set)
            }
        }
    }
}
/// The other end. Whatever makes no sense ends the picture.
struct Eye<'a>(&'a [u8]);
impl Eye<'_> {
    fn n<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (a, b) = self.0.split_at_checked(N)?;
        self.0 = b;
        a.try_into().ok()
    }
    fn b(&mut self) -> Option<u8> {
        self.n::<1>().map(|b| b[0])
    }
    fn u(&mut self) -> Option<u32> {
        self.n().map(u32::from_le_bytes)
    }
    fn f(&mut self) -> Option<f32> {
        let v = f32::from_le_bytes(self.n()?);
        Some(if v.is_finite() { v.clamp(-60_000., 60_000.) } else { 0. })
    }
    fn r(&mut self) -> Option<R> {
        Some(r(self.f()?, self.f()?, self.f()?.max(0.), self.f()?.max(0.)))
    }
    fn c(&mut self) -> Option<Col> {
        self.n::<4>().map(|c| Col(c[0], c[1], c[2], c[3]))
    }
    fn s(&mut self, most: usize) -> Option<&str> {
        let n = self.u()? as usize;
        if n > most {
            return None;
        }
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        std::str::from_utf8(a).ok()
    }
    fn p(&mut self) -> Option<Vec<(f32, f32)>> {
        let n = self.u()? as usize;
        if n > 20_000 {
            return None;
        }
        (0..n).map(|_| Some((self.f()?, self.f()?))).collect()
    }
}
/// Draws what an app has written down. `pic` finds its pictures, `glass` is what lies behind.
pub fn draw(d: &[u8], ui: &mut crate::ui::Ui, pic: impl Fn(u32) -> Option<Arc<Pixmap>>) -> Option<()> {
    let bd = ui.bd.clone();
    let (mut e, mut open, mut n) = (Eye(d), 0u32, 0u32);
    let mut go = || {
        while !e.0.is_empty() {
            n += 1;
            if n > 200_000 {
                return None;
            }
            let c = &mut *ui.c;
            match e.b()? {
                1 => c.rect(e.r()?, e.c()?),
                2 => c.rr(e.r()?, e.f()?, e.c()?),
                3 => c.rr4(e.r()?, [e.f()?, e.f()?, e.f()?, e.f()?], e.c()?),
                4 => c.rr_grad(e.r()?, e.f()?, e.c()?, e.c()?, e.b()? != 0),
                5 => c.stroke(e.r()?, e.f()?, e.f()?, e.c()?),
                6 => c.line(&e.p()?, e.f()?, e.c()?),
                7 => c.poly(&e.p()?, e.c()?),
                8 => c.circle(e.f()?, e.f()?, e.f()?, e.c()?),
                9 => c.ring(e.f()?, e.f()?, e.f()?, e.f()?, e.c()?),
                10 => {
                    let (p, q, k, a) = (e.u()?, e.r()?, e.f()?, e.f()?);
                    if let Some(p) = pic(p) {
                        c.image_rr(&p, q, k, a)
                    }
                }
                11 => {
                    let (p, q, k) = (e.u()?, e.r()?, e.f()?);
                    if let Some(p) = pic(p) {
                        c.cover(&p, q, k)
                    }
                }
                22 => {
                    let (p, a, q, k) = (e.u()?, e.r()?, e.r()?, e.f()?);
                    let g = Glass { lens: e.f()?, rim: e.f()?, sat: e.f()?, frost: e.f()?, side: e.f()?, tint: e.c()? };
                    if let Some(p) = pic(p) {
                        c.glass_over(&p, a, q, k, g)
                    }
                }
                12 => {
                    let n = e.s(80)?.to_string();
                    let (x, y, z, w, k) = (e.f()?, e.f()?, e.f()?, e.f()?, e.c()?);
                    c.sym_w(&n, x, y, z.clamp(0., 600.), k, w)
                }
                13 => {
                    let (x, y, z, w, k) = (e.f()?, e.f()?, e.f()?.clamp(1., 400.), e.u()?, e.c()?);
                    let s = e.s(64 << 10)?.to_string();
                    c.text_at(x, y, &s, F(z, w.min(2000) as u16), k)
                }
                14 => c.shadow(e.r()?, e.f()?, e.f()?.clamp(0., 200.), e.f()?, e.c()?),
                15 => {
                    let (q, k) = (e.r()?, e.f()?);
                    let g = Glass { lens: e.f()?, rim: e.f()?, sat: e.f()?, frost: e.f()?, side: e.f()?, tint: e.c()? };
                    c.glass(q, k, &bd, g)
                }
                25 => {
                    let (q, k) = (e.r()?, e.f()?);
                    c.glass_here(q, k, Glass { lens: e.f()?, rim: e.f()?, sat: e.f()?, frost: e.f()?, side: e.f()?, tint: e.c()? })
                }
                23 => c.mist(e.r()?, e.f()?.clamp(0., 40.)),
                24 => c.glow(e.r()?, e.f()?, (e.f()?, e.f()?), e.f()?.clamp(1., 400.), e.f()?.clamp(0., 1.)),
                16 => c.clip_window(e.r()?, e.f()?),
                17 => {
                    c.push(e.r()?, e.f()?);
                    open += 1
                }
                k @ (18 | 19) => {
                    let s = if k == 19 { Some((e.f()?, e.f()?, e.f()?)) } else { None };
                    if open == 0 {
                        return None;
                    }
                    open -= 1;
                    match s {
                        Some((k, x, y)) => c.pop_scaled(k.clamp(0.01, 20.), x, y),
                        None => c.pop(),
                    }
                }
                20 => {
                    let (k, n) = (e.s(400)?.to_string(), e.s(400)?.to_string());
                    let (q, a, st, dark) = (e.r()?, e.f()?, e.b()?, e.b()? != 0);
                    let was = ui.cx.icons.dress();
                    let d = Outfit { fam: *FAMS.get(e.b()? as usize)?, own: e.b()? != 0 || was.own, glass: e.b()? != 0, tint: e.c()?, shade: match e.b()? { 0 => Some(false), 1 => Some(true), _ => None }, set: e.b()?.min(2) };
                    if d != was {
                        ui.cx.icons.put_on(d)
                    }
                    use crate::config::IconStyle::*;
                    ui.cx.icons.app(ui.c, &k, &n, "", q, a, match st { 1 => Dark, 2 => Clear, 3 => Tinted, _ => Default }, dark);
                    if d != was {
                        ui.cx.icons.put_on(was)
                    }
                }
                21 => {
                    let (p, n) = (e.s(2000)?.to_string(), e.s(400)?.to_string());
                    let (d, q, c) = (e.b()? != 0, e.r()?, e.c()?);
                    ui.cx.icons.file(ui.c, &p, &n, d, q, c)
                }
                _ => return None,
            }
        }
        Some(())
    };
    let r = go();
    // whatever it left open is closed here
    for _ in 0..open {
        ui.c.pop()
    }
    r
}
