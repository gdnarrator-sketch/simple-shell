//! A small immediate-mode toolkit with macOS controls.
use crate::config::{Config, Fam};
use crate::gfx::*;
use crate::icons::IconStore;
use crate::sys::*;
use crate::theme::Theme;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Tab,
    Back,
    Del,
    Home,
    End,
    PgUp,
    PgDn,
    F(u8),
    /// Ctrl (acting as Command) plus a letter
    Cmd(char),
}
#[derive(Clone, Default, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub inside: bool,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub dbl: bool,
    pub right: bool,
    /// The middle button, let go
    pub middle: bool,
    pub wheel: f32,
    pub keys: Vec<Key>,
    pub text: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub focused: bool,
}
impl Input {
    /// Clears one-shot events after a frame.
    pub fn end(&mut self) {
        self.pressed = false;
        self.released = false;
        self.dbl = false;
        self.right = false;
        self.middle = false;
        self.wheel = 0.;
        self.keys.clear();
        self.text.clear();
    }
}
#[derive(Default)]
pub struct Mem {
    pub anim: HashMap<u64, f32>,
    /// How fast each of them moves right now
    pub speed: HashMap<u64, f32>,
    pub scroll: HashMap<u64, (f32, f32, f32)>,
    pub active: u64,
    pub focus: u64,
    pub caret: usize,
    pub sel_all: bool,
    pub press_at: (f32, f32),
    /// A touchpad was used last: it scrolls by parts of a step
    pub pad: bool,
    /// Where the handle of a scroll bar is held, below 0 when it isn't
    pub grip: f32,
    pub animating: bool,
    /// A caret is showing: redraw a few times a second rather than every frame
    pub blink: bool,
    /// Seconds between pictures while blinking
    pub pace: f32,
    pub age: f32,
    /// Moves the finished picture, in points, without repainting it
    pub shift: (f32, f32),
    /// Extra transparency for the whole surface, 0 = none
    pub ghost: f32,
}
/// Shared application context.
pub struct Cx {
    pub cfg: Config,
    pub th: Theme,
    pub sys: Sys,
    pub cmds: Vec<Cmd>,
    pub icons: IconStore,
    pub wall: Arc<Backdrop>,
    pub walls: HashMap<String, Arc<Pixmap>>,
    /// Primary monitor in logical points
    pub screen: (f32, f32),
    pub scale: f32,
    /// The full wallpaper, once it is ready
    pub picture: Option<Arc<Pixmap>>,
    /// Runs mod scripts, where there are any
    pub runner: Option<Arc<crate::mods::Runner>>,
    pub mods: crate::mods::State,
}
impl Cx {
    /// A color someone chose for one of the built-in apps, in Customize or through a theme.
    pub fn app_color(&self, k: &str) -> Option<Col> {
        self.cfg.tweak.colors.get(k).or(self.cfg.mod_tweak.colors.get(k)).map(|c| Col(c[0], c[1], c[2], c[3]))
    }
    pub fn send(&mut self, c: Cmd) {
        self.cmds.push(c)
    }
    /// Scrolling on a bar turns the sound up or down.
    pub fn scroll_volume(&mut self, wheel: f32) {
        if self.cfg.scroll_volume && wheel != 0. && self.sys.audio {
            let v = (self.sys.volume + wheel.signum() * 0.02).clamp(0., 1.);
            self.sys.volume = v;
            if self.sys.muted {
                self.sys.muted = false;
                self.send(Cmd::Mute(false))
            }
            self.send(Cmd::Volume(v))
        }
    }
    /// Where the taskbar begins, measured from the top.
    pub fn panel_y(&self) -> f32 {
        use crate::config::PanelPos::*;
        let (top, end) = (self.th.bar_h, self.screen.1 - self.th.panel_h);
        match self.cfg.panel_pos {
            _ if !self.th.fam.panel() || self.th.panel_h < 1. => end,
            Bottom => end,
            Top => top,
            Set => (top + (end - top) * self.cfg.panel_at.clamp(0., 1.)).round(),
        }
    }
    /// Whether it is in the upper half, so what belongs to it opens downwards.
    pub fn panel_top(&self) -> bool {
        self.panel_y() + self.th.panel_h / 2. < self.screen.1 / 2.
    }
    /// Room for what it opens.
    pub fn panel_room(&self) -> f32 {
        if self.panel_top() { self.screen.1 - self.panel_y() - self.th.panel_h } else { self.panel_y() }
    }
    /// The top of something `h` tall that opens `gap` away from it.
    pub fn by_panel(&self, h: f32, gap: f32) -> f32 {
        if self.panel_top() { self.panel_y() + self.th.panel_h + gap } else { self.panel_y() - gap - h }
    }
}
pub struct Ui<'a> {
    pub c: &'a mut Canvas,
    pub i: &'a Input,
    pub m: &'a mut Mem,
    pub cx: &'a mut Cx,
    pub dt: f32,
    pub bd: Arc<Backdrop>,
    clip: Vec<R>,
    /// The window isn't the one in use, so what is switched on in it is gray
    pub faint: bool,
}
#[derive(Clone, Copy, Default)]
pub struct Resp {
    pub hover: bool,
    pub held: bool,
    pub clicked: bool,
    pub dbl: bool,
    pub right: bool,
    pub middle: bool,
    pub down: bool,
}
pub fn hid(s: &str, n: usize) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ (n as u64).wrapping_mul(0x9E3779B97F4A7C15);
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h | 1
}
pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

/// Moves `v` towards `to` like a weight on a spring that is damped just enough not to swing. `w` is how stiff it is.
/// Worked out exactly, so it takes the same way however long a picture takes.
pub fn spring(v: &mut f32, speed: &mut f32, to: f32, w: f32, dt: f32) {
    let x = *v - to;
    let e = (-w * dt).exp();
    let t = (*speed + w * x) * dt;
    *v = to + (x + t) * e;
    *speed = (*speed - w * t) * e
}
impl<'a> Ui<'a> {
    /// Dresses the theme for clear glass at `q`, and gives back the one to return to.
    pub fn over_glass(&mut self, q: R) -> crate::theme::Theme {
        let old = self.cx.th.clone();
        let s = self.c.s;
        let l = self.bd.luma(q.x * s, q.y * s, q.w * s, q.h * s);
        if let Some(t) = old.over_glass(&self.cx.cfg, l) {
            self.cx.th = t
        }
        old
    }
    pub fn new(c: &'a mut Canvas, i: &'a Input, m: &'a mut Mem, cx: &'a mut Cx, dt: f32, bd: Arc<Backdrop>) -> Ui<'a> {
        m.animating = false;
        m.blink = false;
        m.pace = 0.24;
        m.age += dt;
        let w = cx.wall.clone();
        cx.th.take_color(&w);
        if i.pressed {
            m.press_at = i.mouse;
        }
        Ui { c, i, m, cx, dt, bd, clip: vec![], faint: false }
    }
    /// Call when the frame is complete.
    pub fn finish(self) {
        if !self.i.down {
            self.m.active = 0
        }
    }
    pub fn hot(&self, q: R) -> bool {
        self.i.inside && q.has(self.i.mouse) && self.clip.last().map_or(true, |c| c.has(self.i.mouse)) && (self.m.active == 0)
    }
    /// Whether the pointer is in this spot, whoever gets its clicks.
    pub fn over(&self, q: R) -> bool { self.i.inside && q.has(self.i.mouse) && self.clip.last().is_none_or(|c| c.has(self.i.mouse)) }
    pub fn click(&mut self, id: u64, q: R) -> Resp {
        let over = self.i.inside && q.has(self.i.mouse) && self.clip.last().map_or(true, |c| c.has(self.i.mouse));
        let hover = over && (self.m.active == 0 || self.m.active == id);
        let down = hover && self.i.pressed;
        if down {
            self.m.active = id;
        }
        Resp {
            hover,
            held: self.m.active == id && over && self.i.down,
            clicked: over && self.i.released && self.m.active == id,
            dbl: hover && self.i.dbl,
            right: hover && self.i.right,
            middle: hover && self.i.middle,
            down,
        }
    }
    /// Eases a remembered value towards `to`; `rate` is per second.
    pub fn anim(&mut self, id: u64, to: f32, rate: f32) -> f32 {
        let motion = !self.cx.cfg.calm();
        let v = self.m.anim.entry(id).or_insert(to);
        if *v == to { return to }
        if !motion {
            *v = to;
            self.m.speed.remove(&id);
            return to
        }
        // a spring that never swings over: it sets off softly, and when it is sent elsewhere it keeps its speed
        let s = self.m.speed.entry(id).or_insert(0.);
        spring(v, s, to, rate * 1.7, self.dt);
        if (to - *v).abs() < 0.002 && s.abs() < 0.05 {
            *v = to;
            self.m.speed.remove(&id);
        } else {
            self.m.animating = true
        }
        *v
    }
    pub fn anim_from(&mut self, id: u64, from: f32, to: f32, rate: f32) -> f32 {
        self.m.anim.entry(id).or_insert(from);
        self.anim(id, to, rate)
    }
    /// Draws something made of glass that is only partly there. It doesn't just fade: at first the light hardly bends in
    /// it, then the edges swell, the color and the bright rim come, and what is on it shows up along with them.
    pub fn melt(&mut self, k: f32, soft: bool, area: R, draw: &mut dyn FnMut(&mut Ui)) {
        if k >= 1. || !self.cx.th.liquid || self.c.rec.is_none() { return if k > 0. { draw(self) } }
        if k <= 0. { return }
        static NOBODY: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
        let (i, dt) = (self.i, self.dt);
        // the first round only lays the glass, so nothing may be clicked and no time may pass in it
        (self.i, self.dt) = (NOBODY.get_or_init(Input::default), 0.);
        self.c.quick = true;
        self.c.melt = Some(Melt::Glass(k, soft));
        draw(self);
        (self.i, self.dt) = (i, dt);
        self.c.melt = Some(Melt::Rest);
        self.c.push(area, (k * 1.05).min(1.));
        draw(self);
        self.c.pop();
        self.c.melt = None
    }
    pub fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (self.c.screen.0 + x * self.c.s, self.c.screen.1 + y * self.c.s)
    }
    pub fn key(&self, k: Key) -> bool {
        self.i.keys.contains(&k)
    }

    // ---- surfaces

    /// Themed floating panel: shadow, glass and outline.
    pub fn panel(&mut self, q: R, rad: f32, g: Glass) { self.pane(q, rad, g, false) }
    /// `here`: it lies on what its own window shows, not on the desktop.
    fn pane(&mut self, q: R, rad: f32, g: Glass, here: bool) {
        let th = &self.cx.th;
        let (sh, liquid, hl) = (th.shadow, th.liquid, th.hairline());
        if g.side > 2.5 {
            // measured: frosted glass throws one wide, faint shadow, the smaller the piece the fainter. Clear glass throws none
            if g.side > 3.5 && g.side < 4.5 { self.c.shadow(q, rad, 33., 8., Col::BLACK.a(if th.dark { 0.18 } else { 0.12 } * (q.w.min(q.h) / 60.).clamp(0.3, 1.))) }
        } else {
            self.c.shadow(q, rad, if liquid { 32. } else { 28. }, 8., sh.a(0.62));
            self.c.shadow(q, rad, 3., 0.5, sh.a(0.40));
        }
        if here { self.c.glass_here(q, rad, g) } else {
            let bd = self.bd.clone();
            self.c.glass(q, rad, &bd, g)
        }
        if !liquid && th.fam == Fam::Win7 {
            self.c.stroke(q, rad, 1., hl);
            self.c.stroke(q.inset(1.), (rad - 1.).max(0.), 1., Col::WHITE.a(if th.dark { 0.14 } else { 0.55 }));
        } else if !liquid && th.fam != Fam::Mac {
            self.c.stroke(q, rad, 1., hl);
        } else if !liquid {
            let d = th.dark;
            let old = th.flat();
            self.c.stroke(q, rad, 0.5, hl);
            if !old || d {
                self.c.stroke(q.inset(0.5), rad - 0.5, 0.5, Col::WHITE.a(if d { 0.18 } else { 0.35 }))
            }
        }
    }

    // ---- glass inside a window

    /// One of the kinds of glass, as the look has it: 0 as in menus, 1 clear, 2 the Dock's, 3 as in Control Center.
    fn kind_of_glass(&self, kind: u32) -> Glass {
        let th = &self.cx.th;
        let real = th.glass_menu.side > 2.5;
        match kind {
            1 if real => Glass { tint: if th.dark { Col::BLACK } else { Col::WHITE }.a(0.004), lens: 1., rim: 1., sat: 1., frost: 1., side: 3. },
            1 | 2 if th.liquid => th.glass_dock,
            3 if th.liquid => th.glass_control,
            _ => th.glass_menu,
        }
    }
    /// What is written on it.
    pub fn on_glass(&self, kind: u32) -> Col { if matches!(kind, 1..=3) && self.cx.th.liquid { Col::WHITE.a(0.96) } else { self.cx.th.text } }
    /// Glass over what this window has drawn so far. `tint` colors it, `held` from 0 to 1 is how hard it is pressed.
    pub fn glass(&mut self, q: R, rad: f32, kind: u32, tint: Col, held: f32) {
        let mut g = self.kind_of_glass(kind).pressed(held);
        if tint.3 > 0 { g.tint = tint }
        let q = if g.side > 2.5 { Glass::grown(q, held) } else { q };
        let rad = rad.clamp(0., q.w.min(q.h) / 2.);
        // only what lies above the rest throws a shadow
        if kind == 0 { self.pane(q, rad, g, true) } else {
            if kind == 4 && g.side > 2.5 { self.c.shadow(q, rad, 16., 3., Col::BLACK.a(0.06)) }
            self.c.glass_here(q, rad, g)
        }
    }
    /// A button made of glass with a word or a symbol on it. Looks without Liquid Glass show their own button.
    pub fn glass_button(&mut self, id: u64, q: R, label: &str, sym: bool, kind: u32, main: bool) -> Resp {
        if !self.cx.th.liquid {
            if sym { self.c.rr(q, 7., self.cx.th.pane) }
            return if sym { self.tool(id, q, label, main, false) } else { Resp { clicked: self.button(id, q, label, main), ..Default::default() } }
        }
        let p = self.click(id, q);
        let k = self.anim(id ^ 0x6c65_6e73, p.held as u32 as f32, 16.);
        let (ac, ink) = (self.cx.th.accent, if main { Col::WHITE } else { self.on_glass(kind) });
        self.glass(q, q.h / 2., if kind == 0 { 4 } else { kind }, if main { ac.a(0.86) } else { Col::CLEAR }, k);
        if sym { self.c.sym_w(label, q.cx(), q.cy(), (q.h.min(q.w) * 0.48).min(26.), ink, 2.) } else { self.c.snug(q.inset(6.), label, F(13., MED), ink, Al::C); }
        p
    }

    // ---- scrolling

    pub fn scroll_begin(&mut self, id: u64, q: R, content: f32) -> f32 {
        let max = (content - q.h).max(0.);
        let over = self.i.inside && q.has(self.i.mouse);
        let e = self.m.scroll.entry(id).or_insert((0., 0., 0.));
        if over && self.i.wheel != 0. {
            self.m.pad = self.i.wheel.fract() != 0.;
            e.1 -= self.i.wheel * 72.;
            e.2 = 1.6;
        }
        e.1 = e.1.clamp(0., max);
        e.0 = e.0.min(max + 40.);
        // the page glides, and turning the wheel again while it does only makes it faster
        let s = self.m.speed.entry(id).or_insert(0.);
        spring(&mut e.0, s, e.1, if self.m.pad { 60. } else { 26. }, self.dt);
        if (e.1 - e.0).abs() < 0.25 && s.abs() < 12. {
            e.0 = e.1;
            *s = 0.
        } else {
            self.m.animating = true
        }
        let v = (e.0 * self.c.s).round() / self.c.s;
        self.c.push(q, 1.);
        let cl = self.clip.last().map_or(q, |c| c.isect(q));
        self.clip.push(cl);
        v
    }
    pub fn scroll_end(&mut self, id: u64, q: R, content: f32) {
        self.clip.pop();
        self.c.pop();
        let bar = r(q.right() - 13., q.y, 13., q.h);
        if content > q.h + 1. {
            let near = self.i.inside && bar.has(self.i.mouse);
            let h = (q.h * q.h / content).max(28.);
            let max = content - q.h;
            let sid = id ^ 0x55aa;
            let resp = self.click(sid, bar);
            let (always, by) = (self.cx.cfg.bars == 2, self.i.mouse.1);
            let within = self.i.inside && q.has(self.i.mouse);
            let e = self.m.scroll.get_mut(&id).unwrap();
            if resp.down {
                let y = q.y + (q.h - h) * (e.0 / max).clamp(0., 1.);
                self.m.grip = if (y..y + h).contains(&by) { by - y } else if self.cx.cfg.bar_jump { h / 2. } else {
                    // on by what fits in the window, less a line or two
                    e.1 = (e.1 + (q.h - 30.).max(20.) * if by < y { -1. } else { 1. }).clamp(0., max);
                    -1.
                }
            }
            if (resp.down || (self.m.active == sid && self.i.down)) && self.m.grip >= 0. {
                e.1 = ((by - q.y - self.m.grip) / (q.h - h)).clamp(0., 1.) * max;
                e.0 = e.1;
            }
            if resp.down || self.m.active == sid && self.i.down { e.2 = 1.6 }
            // with a mouse they show as soon as it is over the list, with a touchpad only in use
            let pad = self.m.pad || self.cx.cfg.bars == 1;
            if always || near && (!pad || e.2 > 0.) || within && !pad && self.cx.th.fam == Fam::Mac {
                e.2 = e.2.max(if near { 1.6 } else { 0.3 })
            }
            if e.2 > 0. {
                if !always {
                    e.2 -= self.dt;
                    self.m.animating |= !(within && !pad) || near;
                }
                let a = e.2.clamp(0., 0.3) / 0.3;
                let y = q.y + 3. + (q.h - h - 6.) * (e.0 / max).clamp(0., 1.);
                let w = if near { 9. } else { 6. };
                let col = self.cx.th.text.a(0.5 * a);
                self.c.rr(r(q.right() - w - 3., y, w, h), w / 2., col);
            }
        }
    }
    pub fn clip_push(&mut self, q: R) {
        self.c.push(q, 1.);
        let cl = self.clip.last().map_or(q, |c| c.isect(q));
        self.clip.push(cl);
    }
    pub fn clip_pop(&mut self) {
        self.clip.pop();
        self.c.pop();
    }
    pub fn scroll_to(&mut self, id: u64, y0: f32, y1: f32, view: f32) {
        let e = self.m.scroll.entry(id).or_insert((0., 0., 0.));
        if y0 < e.1 {
            e.1 = y0
        } else if y1 > e.1 + view {
            e.1 = y1 - view
        }
        self.m.animating = true;
    }

    // ---- controls

    /// The body of a button or pop-up on the Macs before Big Sur.
    pub fn old_face(&mut self, q: R, rad: f32, primary: bool, held: bool, off: bool) {
        let th = self.cx.th.clone();
        let a = if off { 0.55 } else { 1. };
        if th.aqua() {
            // brushed light from above, a brighter belly, a gray outline
            let (t, m, b, line) = match (primary && !off, held, th.dark) {
                (true, false, _) => (0xd9ebfc, 0xa4cdf5, 0xc9e8fe, 0x4f77a4),
                (_, true, false) => (0x9ec4ee, 0x6da6e4, 0xa6d6fb, 0x4f77a4),
                (_, true, true) => (0x3c6ea8, 0x2f5c94, 0x4c82c0, 0x101418),
                (_, _, true) => (0x6e6e72, 0x5a5a5e, 0x626266, 0x161618),
                _ => (0xffffff, 0xf1f1f1, 0xe9e9e9, 0x9c9c9c),
            };
            self.c.shadow(q, rad, 1.5, 0.8, Col::BLACK.a(0.16 * a));
            let up = r(q.x, q.y, q.w, (q.h / 2.).round());
            self.c.rr_grad(q, rad, rgb(m).mix(rgb(b), 0.1).a(a), rgb(b).a(a), false);
            self.c.push(up, 1.);
            self.c.rr_grad(r(q.x, q.y, q.w, q.h), rad, rgb(t).a(a), rgb(t).mix(rgb(m), 1.).a(a), false);
            self.c.pop();
            self.c.stroke(q, rad, 1., rgb(line).a(a));
            return;
        }
        self.c.shadow(q, rad, 1.6, 0.6, Col::BLACK.a(if th.dark { 0.45 } else { 0.24 } * a));
        if primary && !off {
            let k = if held { 0.16 } else { 0. };
            self.c.rr_grad(q, rad, th.accent.mix(Col::WHITE, 0.34).mix(Col::BLACK, k), th.accent.mix(Col::WHITE, 0.02).mix(Col::BLACK, k), false);
            return self.c.stroke(q, rad, 0.5, th.accent.mix(Col::BLACK, 0.2).a(0.6));
        }
        let f = if th.dark { rgb(if held { 0x7a7a7a } else { 0x656565 }) } else if held { rgb(0xe9e9e9) } else { Col::WHITE };
        self.c.rr_grad(q, rad, f.a(a), f.mix(Col::BLACK, 0.025).a(a), false);
        self.c.stroke(q, rad, 0.5, Col::BLACK.a(if th.dark { 0.5 } else { 0.13 }));
    }
    /// The color of what is switched on.
    pub fn lit(&self) -> Col {
        if !self.faint { self.cx.th.accent } else if self.cx.th.dark { rgb(0x5c5c5f) } else { rgb(0xcdcdcd) }
    }
    /// A handle that turns from white to clear glass while it is held: `g` says how far. `seen` draws what lies under
    /// it, as the glass shows it.
    fn lens(&mut self, k: R, g: f32, under: R, ink: Col, seen: &mut dyn FnMut(&mut Canvas, R)) {
        let dark = self.cx.th.dark;
        let rad = k.h / 2.;
        self.c.shadow(k, rad, 3. + 7. * g, 0.8 + 2.6 * g, Col::BLACK.a(0.26 - 0.10 * g));
        if g <= 0.01 { return self.c.rr(k, rad, Col::WHITE) }
        // light gathers in it
        self.c.rr_grad(k, rad, Col::WHITE, Col::WHITE.mix(Col::BLACK, 0.055 * g), false);
        self.c.push(k, g);
        seen(self.c, k);
        self.c.pop();
        // its rim, darker where it crosses what lies under it
        self.c.stroke(k, rad, 0.75, if dark { Col::BLACK.a(0.55 * g) } else { rgb(0x8c8c8c).a(0.85 * g) });
        // (not at the ends of the track, which are round)
        let x = (under.h * 0.32).min(under.w * 0.4);
        self.c.push(r(under.x + x, under.y, (under.w - 2. * x).max(0.1), under.h), 1.);
        self.c.stroke(k, rad, 0.9, ink.mix(Col::BLACK, 0.55).a(0.9 * g));
        self.c.pop();
        // light breaks into its colors in two corners
        let arc = |a: f32, b: f32, side: f32| -> Vec<(f32, f32)> {
            let c = (if side > 0. { k.right() - rad } else { k.x + rad }, k.cy());
            (0..=8).map(|i| { let t = (a + (b - a) * i as f32 / 8.).to_radians(); (c.0 + side * (rad - 1.3) * t.cos(), c.1 + (rad - 1.3) * t.sin()) }).collect()
        };
        self.c.line(&arc(-62., -14., 1.), 0.9, rgb(0x66e0ff).a(0.62 * g));
        self.c.line(&arc(22., 64., 1.), 0.8, rgb(0xffdc8a).a(0.60 * g));
        self.c.line(&arc(58., 20., -1.), 0.9, rgb(0x66e0ff).a(0.50 * g));
        self.c.line(&arc(-24., -66., -1.), 0.8, rgb(0xffdc8a).a(0.45 * g));
    }
    /// A check box in the style of the time, with its middle line at `cy`.
    pub fn check(&mut self, x: f32, cy: f32, on: bool, held: bool) {
        let th = self.cx.th.clone();
        if th.liquid {
            let b = R::center(x + 8., cy, 16., 16.);
            let f = if on { self.lit() } else if th.dark { Col::WHITE.a(0.16) } else { Col::BLACK.a(0.115) };
            self.c.rr(b, 4.6, if held { f.mix(Col::BLACK, 0.14) } else { f });
            if on { self.c.line(&[(b.x + 4.6, b.y + 8.6), (b.x + 7., b.y + 11.6), (b.x + 11.7, b.y + 4.5)], 1.9, if self.faint && !th.dark { rgb(0x262626) } else { Col::WHITE }) }
            return;
        }
        let b = R::center(x + 7., cy, 14., 14.);
        if on && !th.aqua() {
            self.c.rr_grad(b, 3., th.accent.mix(Col::WHITE, 0.32), th.accent.mix(Col::WHITE, 0.06), false);
            self.c.stroke(b, 3., 0.5, th.accent.mix(Col::BLACK, 0.2).a(0.5));
            self.c.line(&[(b.x + 3.7, b.y + 7.3), (b.x + 6.1, b.y + 10.2), (b.x + 10.4, b.y + 3.7)], 1.9, Col::WHITE);
            return;
        }
        self.old_face(b, 3., on, held, false);
        if on {
            // the tick swings out of its box
            self.c.line(&[(b.x + 3.4, b.y + 6.6), (b.x + 6.2, b.y + 10.6), (b.x + 13.4, b.y - 0.6)], 2.2, if th.dark { Col::WHITE } else { rgb(0x0a2034) });
        }
    }
    /// A pop-up button: a value, and arrows at its end.
    pub fn old_popup(&mut self, q: R, label: &str, held: bool) {
        let th = self.cx.th.clone();
        let rad = th.ctl_r;
        self.old_face(q, rad, false, held, false);
        let cap = r(q.right() - 17., q.y, 17., q.h);
        if th.aqua() {
            let c = th.text.a(0.75);
            let (x, y) = (q.right() - 10., q.cy());
            self.c.poly(&[(x - 3., y - 1.8), (x + 3., y - 1.8), (x, y - 5.6)], c);
            self.c.poly(&[(x - 3., y + 1.8), (x + 3., y + 1.8), (x, y + 5.6)], c);
        } else {
            self.c.push(cap, 1.);
            self.c.rr_grad(q, rad, th.accent.mix(Col::WHITE, 0.32), th.accent.mix(Col::WHITE, 0.04), false);
            self.c.pop();
            let (x, y) = (cap.cx() - 0.5, cap.cy());
            for s in [-1f32, 1.] {
                self.c.line(&[(x - 2.9, y + s * 2.2), (x, y + s * 5.), (x + 2.9, y + s * 2.2)], 1.5, Col::WHITE);
            }
        }
        self.c.text(r(q.x + 9., q.y, q.w - 28., q.h), label, F(13., REG), th.text, Al::L);
    }

    pub fn toggle(&mut self, id: u64, x: f32, cy: f32, on: bool) -> bool {
        let liquid = self.cx.th.liquid;
        let mac = self.cx.th.fam == Fam::Mac;
        // the Mac's small ones, as its settings use them
        let (w, h) = if liquid { (36., 16.) } else if self.cx.th.fam == Fam::Win10 { (44., 20.) } else if mac { (26., 15.) } else { (38., 22.) };
        let q = r(x - w, cy - h / 2., w, h);
        let resp = self.click(id, q.inset(-4.));
        let t = self.anim(id, on as u8 as f32, 16.);
        let th = &self.cx.th;
        if th.fam == Fam::Win10 {
            // outlined pill with a dot
            let c = th.text.a(0.75).mix(th.accent, t);
            if on {
                self.c.rr(q, h / 2., c)
            } else {
                self.c.stroke(q, h / 2., 2., c)
            }
            self.c.circle(q.x + 10. + t * (w - 20.), cy, 5., c.mix(Col::WHITE, t));
            return resp.clicked;
        }
        if th.fam == Fam::Win7 {
            // these styles predate switches, so draw a check box
            let b = r(x - 15., cy - 7.5, 15., 15.);
            self.c.rr(b, 2., th.ctl_hi);
            self.c.stroke(b, 2., 1., if resp.hover { th.accent } else { th.text.a(0.45) });
            if on {
                self.c.sym_w("check", b.cx(), b.cy(), 13., rgb(0x2a5db0).mix(Col::WHITE, if th.dark { 0.6 } else { 0. }), 3.6)
            }
            return resp.clicked;
        }
        if th.prefs_grid {
            // switches came with Ventura
            self.check(x - 14., cy, on, resp.held);
            return resp.clicked;
        }
        if liquid { return self.glass_switch(id, q, on, resp) }
        let off = if th.dark { Col::WHITE.a(0.20) } else { Col::BLACK.a(0.14) };
        self.c.rr(q, h / 2., off.mix(th.accent, t));
        let stretch = if resp.held { 3. } else { 0. };
        let e = if liquid { 2. } else if mac { 1. } else { 2. };
        let kw = if liquid { 21. } else { h - 2. * e } + stretch;
        let k = r(q.x + e + t * (w - kw - 2. * e), q.y + e, kw, h - 2. * e);
        self.c.shadow(k, k.h / 2., 3., 0.8, Col::BLACK.a(0.30));
        self.c.rr(k, k.h / 2., Col::WHITE);
        resp.clicked
    }
    /// The switch of the glass looks. Its handle turns clear while it is held, and can be drawn to the other side.
    fn glass_switch(&mut self, id: u64, q: R, on: bool, resp: Resp) -> bool {
        const FROM: u64 = 0x5a11_c0de;
        const MOVED: u64 = 0x6a22_d1ef;
        let mine = self.m.active == id && self.i.down;
        let mut flip = false;
        if resp.down { self.m.anim.insert(id ^ FROM, self.i.mouse.0); self.m.anim.insert(id ^ MOVED, 0.); }
        let from = self.m.anim.get(&(id ^ FROM)).copied().unwrap_or(0.);
        if mine {
            if (self.i.mouse.0 - from).abs() > 5. { self.m.anim.insert(id ^ MOVED, 1.); }
            // far enough over, it switches while it is still held
            if self.m.anim.get(&(id ^ MOVED)) == Some(&1.) && (self.i.mouse.0 > q.cx()) != on { flip = true }
        } else if resp.clicked && self.m.anim.get(&(id ^ MOVED)) != Some(&1.) { flip = true }
        let t = self.anim(id, (on != flip) as u8 as f32, 13.);
        let g = self.anim(id ^ 0x7b33, mine as u8 as f32, if mine { 17. } else { 14. });
        let (dark, lit) = (self.cx.th.dark, self.lit());
        let off = if dark { rgb(0x4a4a4d) } else { rgb(0xd9d9d9) };
        let c = off.mix(lit, t).mix(Col::BLACK, 0.09 * g);
        self.c.rr(q, q.h / 2., c);
        // resting, and clear: larger, around the same middle
        let mid = q.x + 12. + t * 12.;
        let k = R::center(mid, q.cy(), 21.2 + 12.8 * g, 13.2 + 8. * g);
        let deep = c.mix(Col::BLACK, 0.10);
        self.lens(k, g, q, c, &mut |cv, k| {
            // the glass shows the track smaller than it is
            let (a, b) = (mid + (q.x - mid) * 0.87, mid + (q.right() - mid) * 0.87);
            let (a, b) = (a.max(k.x + 0.8), b.min(k.right() - 0.8));
            let hh = q.h * 0.73;
            cv.rr(r(a, k.cy() - hh / 2., b - a, hh), hh / 2., deep)
        });
        flip
    }
    /// The slider of the glass looks: the handle stays within the track, glides to where one clicks, and is clear glass
    /// on its way.
    fn glass_slider(&mut self, id: u64, q: R, v: &mut f32) -> bool {
        const FROM: u64 = 0x5a11_c0de;
        let resp = self.click(id, r(q.x - 8., q.cy() - 12., q.w + 16., 24.));
        let act = resp.down || (self.m.active == id && self.i.down);
        let was = *v;
        let (lo, room) = (q.x + 10., (q.w - 20.).max(1.));
        if resp.down { self.m.anim.insert(id ^ FROM, self.i.mouse.0); }
        if act { *v = ((self.i.mouse.0 - lo) / room).clamp(0., 1.) }
        let drag = act && self.m.anim.get(&(id ^ FROM)).is_some_and(|x| (x - self.i.mouse.0).abs() > 2.);
        let at = self.anim(id ^ 0x2c44, *v, if drag { 60. } else { 15. });
        let g = self.anim(id ^ 0x7b33, (act || (at - *v).abs() > 0.012) as u8 as f32, if act { 20. } else { 14. });
        let th = self.cx.th.clone();
        let (lit, x) = (self.lit(), lo + at * room);
        let tr = r(q.x, q.cy() - 3., q.w, 6.);
        let rest = if th.dark { rgb(0x48484b) } else { rgb(0xd9d9d9) };
        self.c.rr(tr, 3., rest);
        self.c.rr(r(tr.x, tr.y, x - tr.x, 6.), 3., lit);
        let k = R::center(x, q.cy(), 20. + 7. * g, 16. + 3. * g);
        self.lens(k, g, r(tr.x, tr.y, x - tr.x, 6.), lit, &mut |cv, k| {
            cv.rect(r(x, k.cy() - 2.8, (k.right() - x - 1.).min(tr.right() - x).max(0.), 5.6), rest.a(0.5));
            let a = (k.x + 0.8).max(tr.x);
            if x > a { cv.rr(r(a, k.cy() - 2.8, x - a, 5.6), 2.8, lit.mix(Col::BLACK, 0.12)) }
        });
        (*v - was).abs() > 0.0005
    }
    pub fn slider(&mut self, id: u64, q: R, v: &mut f32) -> bool {
        if self.cx.th.liquid { return self.glass_slider(id, q, v) }
        let resp = self.click(id, r(q.x - 8., q.cy() - 12., q.w + 16., 24.));
        let act = resp.down || (self.m.active == id && self.i.down);
        let mut ch = false;
        if act {
            let n = ((self.i.mouse.0 - q.x) / q.w).clamp(0., 1.);
            ch = (n - *v).abs() > 0.0005;
            *v = n;
        }
        let th = self.cx.th.clone();
        if th.flat() {
            let tr = r(q.x, q.cy() - 1.5, q.w, 3.);
            let x = q.x + q.w * *v;
            self.c.rr(tr, 1.5, if th.dark { rgb(0x565656) } else { rgb(if th.aqua() { 0xa8a8a8 } else { 0xb9b9b9 }) });
            if !th.aqua() {
                self.c.rr(r(tr.x, tr.y, (q.w * *v).max(3.), 3.), 1.5, th.accent.mix(Col::WHITE, 0.12))
            }
            let k = R::center(x, q.cy(), 15., 15.);
            self.old_face(k, 7.5, th.aqua(), resp.held, false);
            return ch;
        }
        if th.fam == Fam::Mac && !th.liquid {
            // Ventura to Sequoia: a thin gray line and a narrow white handle
            self.c.rr(r(q.x, q.cy() - 1.5, q.w, 3.), 1.5, th.text.a(0.13));
            for x in [q.x, q.right() - 1.] {
                self.c.rect(r(x, q.cy() - 4., 1., 8.), th.text.a(0.16))
            }
            let k = R::center((q.x + q.w * *v).clamp(q.x + 4., q.right() - 4.), q.cy(), 8., 20.);
            self.c.shadow(k, 4., 2.5, 0.8, Col::BLACK.a(0.34));
            self.c.rr(k, 4., if th.dark { rgb(0xcfcfcf) } else { Col::WHITE });
            return ch;
        }
        let t = if th.liquid { 6. } else { 4. };
        let tr = r(q.x, q.cy() - t / 2., q.w, t);
        self.c.rr(tr, t / 2., th.ctl.a(1.6).mix(th.text, 0.06));
        self.c.rr(r(tr.x, tr.y, (q.w * *v).max(t), t), t / 2., th.accent);
        let kx = q.x + q.w * *v;
        match th.fam {
            Fam::Win10 if th.eleven => {
                self.c.circle(kx, q.cy(), 10., th.ctl_hi);
                self.c.ring(kx, q.cy(), 9.5, 1., th.text.a(0.16));
                self.c.circle(kx, q.cy(), if resp.held { 4.5 } else if resp.hover { 7. } else { 6. }, th.accent);
                return ch;
            }
            Fam::Win10 => {
                let k = R::center(kx, q.cy(), 8., 22.);
                self.c.rr(k, 4., th.accent);
                return ch;
            }
            Fam::Win7 => {
                let k = R::center(kx, q.cy(), 11., 20.);
                self.c.rr_grad(k, 2.5, Col::WHITE, rgb(0xcfdcec), false);
                self.c.stroke(k, 2.5, 1., rgb(0x5b7fa8));
                return ch;
            }
            _ => {}
        }
        let k = if th.liquid { R::center(kx.clamp(q.x + 9., q.right() - 9.), q.cy(), 20., 16.) } else { R::center(kx, q.cy(), 18., 18.) };
        self.c.shadow(k, k.h / 2., 5., 1., Col::BLACK.a(0.35));
        self.c.rr(k, k.h / 2., Col::WHITE);
        if act && th.liquid {
            // a pressed thumb turns to clear glass
            self.c.rr(k, k.h / 2., th.accent.a(0.22));
            self.c.stroke(k, k.h / 2., 1., Col::WHITE);
        }
        ch
    }
    pub fn button(&mut self, id: u64, q: R, label: &str, primary: bool) -> bool {
        let resp = self.click(id, q);
        let th = self.cx.th.clone();
        let rad = if th.gate() { 6.5 } else { th.ctl_r.min(q.h / 2.) };
        if th.fam == Fam::Win7 {
            // glossy two-tone button
            let base = if primary || resp.hover { rgb(0xbee6fd) } else { rgb(0xf0f0f0) }.mix(Col::BLACK, if th.dark { 0.55 } else { 0. });
            self.c.rr_grad(q, rad, base.mix(Col::WHITE, if th.dark { 0.12 } else { 0.55 }), base.mix(Col::BLACK, 0.12), false);
            self.c.rr4(r(q.x + 1., q.y + 1., q.w - 2., q.h * 0.46), [rad, rad, 0., 0.], Col::WHITE.a(if th.dark { 0.08 } else { 0.42 }));
            self.c.stroke(q, rad, 1., if primary { rgb(0x3c7fb1) } else { rgb(0x707070) });
            if resp.held {
                self.c.rr(q, rad, Col::BLACK.a(0.10))
            }
            self.c.snug(q.inset(4.), label, F(13., REG), th.text, Al::C);
            return resp.clicked;
        }
        if th.flat() {
            let h = q.h.min(22.);
            let f = R::center(q.cx(), q.cy(), q.w, h);
            self.old_face(f, rad, primary, resp.held, false);
            self.c.snug(f.inset(4.), label, F(13., REG), if primary && !th.aqua() { Col::WHITE } else { th.text }, Al::C);
            return resp.clicked;
        }
        let bg = if primary {
            th.accent
        } else if th.liquid || th.fam == Fam::Gnome || th.fam == Fam::Win10 {
            th.ctl
        } else {
            th.ctl_hi
        };
        if th.fam == Fam::Plasma {
            self.c.rr(q, rad, if primary { th.accent.a(0.35) } else { bg });
            self.c.stroke(q, rad, 1., if primary || resp.hover { th.accent } else { th.text.a(0.28) });
            if resp.held {
                self.c.rr(q, rad, th.accent.a(0.35))
            }
            self.c.snug(q.inset(4.), label, F(13., REG), th.text, Al::C);
            return resp.clicked;
        }
        if !primary && th.fam == Fam::Mac && !th.liquid {
            self.c.shadow(q, rad, 2., 0.6, Col::BLACK.a(0.28));
        }
        self.c.rr(q, rad, bg);
        if resp.held {
            self.c.rr(q, rad, Col::BLACK.a(0.14))
        } else if resp.hover && th.fam != Fam::Plasma {
            self.c.rr(q, rad, th.text.a(0.05))
        }
        self.c.snug(q.inset(4.), label, F(13., if primary { MED } else { REG }), if primary { Col::WHITE } else { th.text }, Al::C);
        resp.clicked
    }
    /// Toolbar button; round glass on Liquid Glass themes, borderless before that.
    pub fn tool(&mut self, id: u64, q: R, sym: &str, on: bool, off: bool) -> Resp {
        let mut resp = if off { Resp::default() } else { self.click(id, q) };
        if off {
            resp.clicked = false
        }
        let th = self.cx.th.clone();
        let rad = th.ctl_r.min(q.h.min(q.w) / 2.).max(if th.fam == Fam::Mac { 6. } else { 0. });
        if th.flat() {
            let f = R::center(q.cx(), q.cy(), q.w, 22.);
            self.old_face(f, th.ctl_r, false, resp.held, off);
            if on {
                self.c.rr(f, th.ctl_r, rgb(if th.dark { 0xcfcfcf } else { 0x6c6c6c }))
            }
            let ink = if on { rgb(if th.dark { 0x2c2c2c } else { 0xffffff }) } else { th.text.a(if off { 0.28 } else { 0.68 }) };
            self.c.sym_w(sym, f.cx(), f.cy(), 14.5, ink, 2.2);
            return resp;
        }
        if on {
            self.c.rr(q, rad, th.sel_dim)
        } else if resp.hover {
            self.c.rr(q, rad, th.hover)
        }
        if resp.held {
            self.c.rr(q, rad, th.hover)
        }
        let col = if off { th.text3 } else { th.text.a(0.82) };
        // the arrows of the glass looks have a shape of their own
        if th.liquid && matches!(sym, "chevron-left" | "chevron-right") { self.c.sym_w(sym, q.cx(), q.cy(), if q.h >= 28. { 25.6 } else { 21. }, col, 1.75) } else { self.c.sym_w(sym, q.cx(), q.cy(), 17., col, 1.9) }
        resp
    }
    pub fn segmented(&mut self, id: u64, q: R, items: &[&str], sel: usize, icons: bool) -> Option<usize> {
        let th = self.cx.th.clone();
        if th.flat() {
            let f = R::center(q.cx(), q.cy(), q.w, 22.);
            self.old_face(f, th.ctl_r, false, false, false);
            let w = f.w / items.len() as f32;
            let mut out = None;
            for (i, t) in items.iter().enumerate() {
                let b = r(f.x + i as f32 * w, f.y, w, f.h);
                let on = i == sel;
                if self.click(id + 1 + i as u64, b).clicked {
                    out = Some(i)
                }
                if on {
                    self.c.push(b, 1.);
                    if th.aqua() {
                        self.c.rr_grad(f, th.ctl_r, rgb(0x5d6167), rgb(0x878b92), false)
                    } else {
                        self.c.rr_grad(f, th.ctl_r, th.accent.mix(Col::WHITE, 0.30), th.accent.mix(Col::WHITE, 0.04), false)
                    }
                    self.c.pop()
                } else if i > 0 && i != sel + 1 {
                    self.c.rect(r(b.x, b.y, 0.7, b.h), Col::BLACK.a(0.14))
                }
                let ink = if on { Col::WHITE } else { th.text };
                if icons { self.c.sym_w(t, b.cx(), b.cy(), 14.5, ink.a(0.85), 2.) } else { self.c.snug(b, t, F(13., REG), ink, Al::C); }
            }
            return out;
        }
        let rad = if th.fam == Fam::Mac && !th.liquid { 6.5 } else { th.ctl_r.min(q.h / 2.) };
        self.c.rr(q, rad, th.ctl);
        let w = (q.w - 4.) / items.len() as f32;
        let p = self.anim(id, sel as f32, 20.);
        let k = r(q.x + 2. + p * w, q.y + 2., w, q.h - 4.);
        let rad = (rad - 2.).max(0.) + 2.;
        self.c.shadow(k, rad - 2., 3., 0.8, Col::BLACK.a(0.22));
        self.c.rr(k, rad - 2., if th.dark { rgb(0x68686c) } else { Col::WHITE });
        let mut out = None;
        for (i, t) in items.iter().enumerate() {
            let b = r(q.x + 2. + i as f32 * w, q.y, w, q.h);
            if self.click(id + 1 + i as u64, b).clicked {
                out = Some(i)
            }
            if icons {
                self.c.sym_w(t, b.cx(), b.cy(), 16., th.text.a(0.85), 1.9)
            } else {
                self.c.snug(b, t, F(12.5, if i == sel { MED } else { REG }), th.text, Al::C);
            }
        }
        out
    }
    /// Value button that opens a pop-up menu through the shell.
    pub fn picker(&mut self, id: u64, right: f32, cy: f32, label: &str, items: impl FnOnce() -> Vec<Item>) {
        let th = self.cx.th.clone();
        let w = measure(label, F(13., REG)) + if th.flat() { 38. } else { 34. };
        let q = r(right - w, cy - 11., w, 22.);
        if th.liquid {
            let w = measure(label, F(13., REG)) + 48.5;
            let q = r(right - w, cy - 12., w, 24.);
            let resp = self.click(id, q);
            // under the pointer the whole button shows; otherwise only the round part with the arrows does
            let k = |a: f32| if th.dark { Col::WHITE.a(a * 0.95) } else { Col::BLACK.a(a) };
            if resp.hover || resp.held { self.c.rr(q, 6., k(if resp.held { 0.20 } else { 0.095 })) } else { self.c.circle(q.right() - 13.5, cy, 10., k(0.075)) }
            self.c.text(r(q.x + 12.5, q.y, w - 46., 24.), label, F(13., REG), th.text, Al::L);
            self.c.sym_w("chevrons-up-down", q.right() - 13.7, cy, 12.4, th.text, 2.7);
            if resp.clicked {
                let l = items();
                // the row that is chosen lies right on the button
                let at = l.iter().position(|i| i.check).unwrap_or(0);
                let above: f32 = l[..at.min(l.len())].iter().map(|i| crate::views::menu::item_h(i, th.menu_row)).sum();
                let lead = if l.iter().any(|i| i.check) { 10. } else { 0. };
                let (x, y) = self.to_screen(q.x + 18. - th.menu_pad - th.menu_text - lead, cy - th.menu_row / 2. - th.menu_pad - above);
                self.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))));
            }
            return;
        }
        let resp = self.click(id, q);
        if th.flat() {
            self.old_popup(q, label, resp.held);
            if resp.clicked {
                let (x, y) = self.to_screen(q.x - 12., q.y - 4.);
                self.cx.send(Cmd::Show(Popup::Menu("picker".into(), items(), (x, y, false))));
            }
            return;
        }
        if resp.hover {
            self.c.rr(q, if th.liquid { 11. } else { 5. }, th.ctl);
        }
        self.c.text(r(q.x + 9., q.y, w - 28., 22.), label, F(13., REG), th.text, Al::L);
        let b = if th.liquid { R::center(q.right() - 10., cy, 20., 20.) } else { R::center(q.right() - 9., cy, 14., 16.) };
        self.c.rr(b, if th.liquid { 10. } else { 4. }, th.ctl);
        self.c.sym_w("chevrons-up-down", b.cx(), cy, 11., th.text, 2.6);
        if resp.clicked {
            let (x, y) = self.to_screen(q.x - 6., q.y - 4.);
            self.cx.send(Cmd::Show(Popup::Menu("picker".into(), items(), (x, y, false))));
        }
    }
    /// Single-line text entry. Returns (changed, submitted).
    pub fn field(&mut self, id: u64, q: R, s: &mut String, hint: &str, f: F, bare: bool) -> (bool, bool) {
        let th = self.cx.th.clone();
        let resp = self.click(id, q);
        if resp.down {
            self.m.focus = id;
            self.m.sel_all = resp.dbl;
            let mut n = s.chars().count();
            let ch: Vec<char> = s.chars().collect();
            while n > 0 && q.x + 7. + raw_measure(&ch[..n].iter().collect::<String>(), f) > self.i.mouse.0 + 3. {
                n -= 1
            }
            self.m.caret = n;
        } else if self.i.pressed && self.m.focus == id && !q.has(self.i.mouse) {
            self.m.focus = 0;
        }
        let foc = self.m.focus == id;
        let mut changed = false;
        let mut enter = false;
        let mut ch: Vec<char> = s.chars().collect();
        self.m.caret = if foc { self.m.caret.min(ch.len()) } else { self.m.caret };
        if foc {
            let wipe = |ch: &mut Vec<char>, m: &mut Mem| {
                if m.sel_all {
                    ch.clear();
                    m.caret = 0;
                    m.sel_all = false;
                    true
                } else {
                    false
                }
            };
            for k in self.i.keys.clone() {
                match k {
                    Key::Back => {
                        if !wipe(&mut ch, self.m) && self.m.caret > 0 {
                            self.m.caret -= 1;
                            ch.remove(self.m.caret);
                        }
                        changed = true
                    }
                    Key::Del => {
                        if !wipe(&mut ch, self.m) && self.m.caret < ch.len() {
                            ch.remove(self.m.caret);
                        }
                        changed = true
                    }
                    Key::Left => {
                        self.m.caret = if self.m.sel_all { 0 } else { self.m.caret.saturating_sub(1) };
                        self.m.sel_all = false
                    }
                    Key::Right => {
                        self.m.caret = if self.m.sel_all { ch.len() } else { (self.m.caret + 1).min(ch.len()) };
                        self.m.sel_all = false
                    }
                    Key::Home => {
                        self.m.caret = 0;
                        self.m.sel_all = false
                    }
                    Key::End => {
                        self.m.caret = ch.len();
                        self.m.sel_all = false
                    }
                    Key::Cmd('a') => self.m.sel_all = true,
                    Key::Cmd('c') => crate::plat::set_clip_text(&ch.iter().collect::<String>()),
                    Key::Cmd('v') => {
                        if let Some(t) = crate::plat::clip_text() {
                            wipe(&mut ch, self.m);
                            for x in t.chars().filter(|c| !c.is_control()) {
                                ch.insert(self.m.caret, x);
                                self.m.caret += 1;
                            }
                            changed = true
                        }
                    }
                    Key::Enter => enter = true,
                    _ => {}
                }
            }
            for x in self.i.text.chars().filter(|c| !c.is_control()) {
                wipe(&mut ch, self.m);
                ch.insert(self.m.caret, x);
                self.m.caret += 1;
                changed = true;
            }
            if changed {
                *s = ch.iter().collect();
            }
        }
        if !bare {
            let rad = if th.flat() { 0. } else if th.fam == Fam::Mac && !th.liquid { 6. } else { th.ctl_r.min(q.h / 2.) };
            if th.flat() {
                self.c.rr(q, rad, if th.dark { rgb(0x1f1f1f) } else { Col::WHITE });
                self.c.stroke(q, rad, 0.7, Col::BLACK.a(if th.dark { 0.6 } else { 0.28 }));
            } else if matches!(th.fam, Fam::Mac | Fam::Gnome) {
                self.c.rr(q, rad, th.ctl);
            } else {
                self.c.rr(q, rad, th.win);
                self.c.stroke(q, rad, if foc { 2. } else { 1. }, if foc { th.accent } else { th.text.a(0.42) });
            }
            if foc && matches!(th.fam, Fam::Mac | Fam::Gnome) {
                self.c.stroke(q.inset(-2.), rad + 2., 3., th.accent.a(0.45));
            }
        }
        let t = r(q.x + 7., q.y, q.w - 14., q.h);
        if s.is_empty() {
            self.c.text(t, hint, f, th.text3, Al::L);
        } else {
            let before: String = ch[..self.m.caret.min(ch.len())].iter().collect();
            let shift = if foc { (raw_measure(&before, f) - t.w + 4.).max(0.) } else { 0. };
            self.clip_push(t);
            if foc && self.m.sel_all {
                self.c.rr(r(t.x, q.cy() - f.0 * 0.68, raw_measure(s, f), f.0 * 1.36), 2., th.mark);
            }
            if foc {
                self.c.raw_text_at(t.x - shift, q.cy() + f.0 * 0.364, s, f, th.text)
            } else {
                self.c.text(t, &crate::tongue::own(s), f, th.text, Al::L);
            }
            self.clip_pop();
        }
        if foc && !self.m.sel_all {
            let before: String = ch[..self.m.caret.min(ch.len())].iter().collect();
            let x = t.x + raw_measure(&before, f).min(t.w - 2.);
            if crate::clock::millis() / 530 % 2 == 0 {
                self.c.rect(r(x, q.cy() - f.0 * 0.62, 1.5, f.0 * 1.24), th.accent);
            }
            self.m.blink = true;
        }
        (changed, enter)
    }
    /// Window buttons in the current style. `q` is the window, `cy` the title bar's centre line.
    /// Returns 1 close, 2 minimise, 3 zoom.
    pub fn buttons(&mut self, q: R, cy: f32, focused: bool, zoom: bool) -> u8 {
        let th = self.cx.th.clone();
        let two = zoom && (th.fam != Fam::Gnome || self.cx.cfg.gnome_buttons);
        let min = th.fam != Fam::Gnome || self.cx.cfg.gnome_buttons;
        // right to left: close, zoom, minimise
        let set: Vec<u8> = [(1u8, true), (3, two), (2, min)].into_iter().filter(|x| x.1).map(|x| x.0).collect();
        let mut out = 0;
        match th.fam {
            Fam::Mac => {
                let a = crate::views::window::lights_at(&th);
                return self.lights(q.x + a.0, cy, focused);
            }
            Fam::Win10 => {
                let h = ((cy - q.y) * 2.).min(32.);
                for (i, a) in set.iter().enumerate() {
                    let b = r(q.right() - (i + 1) as f32 * 46., q.y, 46., h);
                    let resp = self.click(hid("wb", *a as usize), b);
                    if resp.hover {
                        let c = if *a == 1 { rgb(if th.eleven { 0xc42b1c } else { 0xe81123 }) } else { th.text.a(if th.eleven { 0.06 } else { 0.10 }) };
                        self.c.rr4(b, [0., if i == 0 { th.win_r } else { 0. }, 0., 0.], c)
                    }
                    let c = if resp.hover && *a == 1 { Col::WHITE } else { th.text.a(if focused { 1. } else { 0.45 }) };
                    let (x, y) = (b.cx(), b.cy());
                    match a {
                        1 => {
                            self.c.line(&[(x - 5., y - 5.), (x + 5., y + 5.)], 1., c);
                            self.c.line(&[(x + 5., y - 5.), (x - 5., y + 5.)], 1., c);
                        }
                        3 => self.c.stroke(R::center(x, y, 10., 10.), if th.eleven { 2. } else { 0. }, 1., c),
                        _ => self.c.line(&[(x - 5., y), (x + 5., y)], 1., c),
                    }
                    if resp.clicked {
                        out = *a
                    }
                }
            }
            Fam::Win7 => {
                let ws = |a: u8| if a == 1 { 46. } else { 28. };
                let tot: f32 = set.iter().map(|a| ws(*a)).sum();
                let g = r(q.right() - tot - 7., q.y, tot, 19.);
                let mut x = g.right();
                for (i, a) in set.iter().enumerate() {
                    let w = ws(*a);
                    x -= w;
                    let b = r(x, g.y, w, g.h);
                    let resp = self.click(hid("wb", *a as usize), b);
                    let c = [0., 0., if i == 0 { 4. } else { 0. }, if i + 1 == set.len() { 4. } else { 0. }];
                    let red = *a == 1;
                    let base = if red && focused { rgb(0xc8493a) } else { th.glass_bar.tint.a(1.).mix(Col::WHITE, 0.35) };
                    let base = Col(base.0, base.1, base.2, if focused { 235 } else { 130 });
                    let lit = if resp.hover { 0.22 } else { 0. };
                    self.c.rr4(b, c, base.mix(Col::WHITE, lit));
                    self.c.rr4(r(b.x, b.y, b.w, b.h * 0.48), [0.; 4], Col::WHITE.a(0.34));
                    self.c.rect(r(b.x, b.y, 1., b.h - 2.), Col::BLACK.a(0.35));
                    let (cx_, cy_) = (b.cx(), b.cy() - 0.5);
                    let ink = Col::WHITE;
                    let sh = Col::BLACK.a(0.45);
                    for (o, k, wd) in [(0., sh, 3.4), (0., ink, 1.9)] {
                        let cy_ = cy_ + o;
                        match a {
                            1 => {
                                self.c.line(&[(cx_ - 3.6, cy_ - 3.2), (cx_ + 3.6, cy_ + 3.2)], wd, k);
                                self.c.line(&[(cx_ + 3.6, cy_ - 3.2), (cx_ - 3.6, cy_ + 3.2)], wd, k);
                            }
                            3 => self.c.stroke(R::center(cx_, cy_, 11. + wd - 1.9, 9. + wd - 1.9), 1., wd, k),
                            _ => self.c.line(&[(cx_ - 4., cy_ + 2.5), (cx_ + 4., cy_ + 2.5)], wd + 0.6, k),
                        }
                    }
                    if resp.clicked {
                        out = *a
                    }
                }
                self.c.rr4(r(g.x, g.bottom() - 1., g.w, 1.), [0.; 4], Col::BLACK.a(0.35));
            }
            Fam::Plasma | Fam::Gnome => {
                let gn = th.fam == Fam::Gnome;
                let st = if gn { 37. } else { 26. };
                for (i, a) in set.iter().enumerate() {
                    let c = (q.right() - if gn { 24. } else { 19. } - i as f32 * st, cy);
                    let d = if gn { 24. } else { 18. };
                    let resp = self.click(hid("wb", *a as usize), R::center(c.0, c.1, st, 28.));
                    if th.cin {
                        // the close button is always a filled dot in the accent color
                        let q = if *a == 1 && focused { th.accent.mix(Col::BLACK, if resp.hover { 0.14 } else { 0. }) } else { th.text.a(if resp.hover { 0.16 } else { 0. }) };
                        self.c.circle(c.0, c.1, 9.5, q);
                    } else if th.mate {
                        let q = R::center(c.0, c.1, 21., 19.);
                        if resp.hover || *a == 1 && focused {
                            let col = if *a == 1 { th.accent } else { th.ctl_hi };
                            self.c.rr_grad(q, 3., col.mix(Col::WHITE, 0.16), col.mix(Col::BLACK, if resp.held { 0.2 } else { 0.05 }), false);
                            self.c.stroke(q, 3., 1., col.mix(Col::BLACK, 0.32));
                        }
                    } else if gn {
                        self.c.circle(c.0, c.1, d / 2., th.text.a(if resp.held { 0.24 } else if resp.hover { 0.16 } else { 0.09 }));
                    } else if resp.hover || *a == 1 && focused {
                        let hot = if *a == 1 { rgb(0xda4453) } else { th.text };
                        self.c.circle(c.0, c.1, d / 2., if resp.hover { hot } else { Col::CLEAR });
                    }
                    let ink = if (th.cin || th.mate) && *a == 1 && focused { Col::WHITE } else if th.cin || th.mate { th.text.a(if focused { 0.9 } else { 0.5 }) } else if !gn && resp.hover { if *a == 1 { Col::WHITE } else { th.toolbar } } else { th.text.a(if focused { 0.95 } else { 0.5 }) };
                    let gl = gn || th.cin || th.mate;
                    let s = match (a, gl) {
                        (1, _) => "x",
                        (3, true) => "square",
                        (3, false) => "chevron-up",
                        (_, true) => "minus",
                        _ => "chevron-down",
                    };
                    self.c.sym_w(s, c.0, c.1, if *a == 3 && gl { 11. } else if gl && !gn { 13.5 } else { 15. }, ink, if gl { 2.4 } else { 1.9 });
                    if resp.clicked {
                        out = *a
                    }
                }
            }
        }
        out
    }
    /// Room the window buttons need at the (left, right) of a title bar.
    pub fn button_room(&self, zoom: bool) -> (f32, f32) {
        let th = &self.cx.th;
        let n = if zoom { 3. } else { 2. };
        match th.fam {
            Fam::Mac => (3. * th.light_d + 2. * th.light_gap + 32., 0.),
            Fam::Win10 => (0., 46. * n),
            Fam::Win7 => (0., 28. * n + 28.),
            Fam::Plasma => (0., 26. * n + 14.),
            Fam::Gnome => (0., if self.cx.cfg.gnome_buttons { 37. * n + 10. } else { 46. }),
        }
    }
    /// The Mac's three window buttons. Returns 1 close, 2 minimise, 3 zoom.
    pub fn lights(&mut self, x: f32, cy: f32, focused: bool) -> u8 {
        let th = self.cx.th.clone();
        let (d, g) = (th.light_d, th.light_gap);
        let area = r(x - 4., cy - d / 2. - 4., 3. * d + 2. * g + 8., d + 8.);
        let over = self.i.inside && area.has(self.i.mouse);
        let mut out = 0;
        let cols = [(th.light_1, 0x7a1510), (th.light_2, 0x7d4c00), (th.light_3, 0x0b5a14)];
        for (i, (a, s)) in cols.iter().enumerate() {
            let cx = x + d / 2. + i as f32 * (d + g);
            let q = R::center(cx, cy, d + g * 0.8, d + 6.);
            let resp = self.click(hid("light", i), q);
            if resp.clicked {
                out = i as u8 + 1
            }
            if th.liquid {
                self.bead(cx, cy, d, *a, i, focused || over);
                if resp.held { self.c.circle(cx, cy, d / 2., Col::BLACK.a(0.22)) }
                if over { self.bead_sign(cx, cy, d, *a, i) }
                continue;
            }
            if th.aqua() {
                // glass beads: a dark collar, light pooling low, a highlight on top
                let a = if focused || over { *a } else { rgb(0xc9c9cb) };
                self.c.circle(cx, cy + 0.6, d / 2., Col::WHITE.a(0.55));
                self.c.circle(cx, cy, d / 2., a.mix(Col::BLACK, 0.52));
                self.c.circle(cx, cy, d / 2. - 0.8, a.mix(Col::BLACK, 0.16));
                self.c.circle(cx, cy + 0.9, d / 2. - 1.5, a);
                self.c.circle(cx, cy + 2.2, d / 2. - 2.8, a.mix(Col::WHITE, 0.38));
                self.c.circle(cx, cy + 2.9, d / 2. - 4., a.mix(Col::WHITE, 0.60));
                self.c.rr(r(cx - 3.1, cy - d / 2. + 1.3, 6.2, 3.6), 1.8, Col::WHITE.a(0.62));
                if resp.held {
                    self.c.circle(cx, cy, d / 2., Col::BLACK.a(0.25))
                }
            } else if focused || over {
                self.c.circle(cx, cy, d / 2., a.mix(Col::BLACK, 0.13));
                self.c.circle(cx, cy, d / 2. - 0.5, *a);
                if resp.held {
                    self.c.circle(cx, cy, d / 2., Col::BLACK.a(0.22));
                }
            } else {
                self.c.circle(cx, cy, d / 2., if th.dark { rgb(0x55555a) } else { rgb(0xd2d2d5) });
            }
            if over {
                let k = d / 12.;
                let ink = rgb(*s).a(0.85);
                match i {
                    0 => {
                        self.c.line(&[(cx - 2.6 * k, cy - 2.6 * k), (cx + 2.6 * k, cy + 2.6 * k)], 1.25 * k, ink);
                        self.c.line(&[(cx + 2.6 * k, cy - 2.6 * k), (cx - 2.6 * k, cy + 2.6 * k)], 1.25 * k, ink);
                    }
                    1 => self.c.line(&[(cx - 3.2 * k, cy), (cx + 3.2 * k, cy)], 1.4 * k, ink),
                    _ => {
                        let e = 3. * k;
                        self.c.poly(&[(cx - e, cy - e), (cx + e * 0.45, cy - e), (cx - e, cy + e * 0.45)], ink);
                        self.c.poly(&[(cx + e, cy + e), (cx - e * 0.45, cy + e), (cx + e, cy - e * 0.45)], ink);
                    }
                }
            }
        }
        out
    }
    /// The light and the dark end of a glass button, its edge and its sign.
    fn bead_of(&self, a: Col, i: usize) -> [Col; 4] {
        if self.cx.cfg.accent == 7 {
            return if self.cx.th.dark { [0x8b8b90, 0xa4a4a9, 0xc9c9ce, 0x2c2c30] } else { [0x97979c, 0xb6b6bb, 0x4c4c52, 0x3b3b40] }.map(rgb);
        }
        if [0xec6765, 0xf2ca44, 0x65c466].map(rgb)[i] != a {
            // a theme's own colors
            return [a, a.mix(Col::WHITE, 0.22), if self.cx.th.dark { a.mix(Col::WHITE, 0.6) } else { a.mix(Col::BLACK, 0.45) }, a.mix(Col::BLACK, 0.5)];
        }
        if self.cx.th.dark {
            [[0xe25c4e, 0xdf7367, 0xffaa9e, 0x8a0000], [0xf0b500, 0xf7d055, 0xfff48a, 0xa04a00], [0x4cb900, 0x71c152, 0xb4f790, 0x0d5c00]][i].map(rgb)
        } else {
            [[0xe97366, 0xe58f87, 0xb40a0a, 0x9e0000], [0xf0bc50, 0xf7d564, 0x911808, 0xbf4c00], [0x7ccc49, 0xa7d887, 0x085109, 0x177d00]][i].map(rgb)
        }
    }
    /// One window button: a small lens, darker at its sides in light windows, lit above and below in dark ones.
    fn bead(&mut self, x: f32, y: f32, d: f32, a: Col, i: usize, awake: bool) {
        let dark = self.cx.th.dark;
        let [top, bot, edge, _] = if awake { self.bead_of(a, i) } else if dark { [0x4a4b4d, 0x595a5c, 0x8a8b8e, 0].map(rgb) } else { [0xe9eaed, 0xf1f1f3, 0x98989d, 0].map(rgb) };
        let k = d / 2.;
        if awake && !dark { self.c.circle(x, y + 0.9, k + 0.5, bot.a(0.16)) }
        self.c.rr_grad(R::center(x, y, d, d), k, top, bot, false);
        let n = 28;
        for j in 0..n {
            use std::f32::consts::TAU;
            let (p, q) = (j as f32 / n as f32 * TAU, (j as f32 + 1.) / n as f32 * TAU);
            let m = (p + q) / 2.;
            let s = if dark { m.sin().abs().powf(5.) * 0.95 } else { m.cos().abs().powf(2.2) * 0.95 + 0.05 };
            if s > 0.03 { self.c.line(&[(x + (k - 0.3) * p.cos(), y + (k - 0.3) * p.sin()), (x + (k - 0.3) * q.cos(), y + (k - 0.3) * q.sin())], 0.65, edge.a(s)) }
        }
    }
    fn bead_sign(&mut self, x: f32, y: f32, d: f32, a: Col, i: usize) {
        let ink = self.bead_of(a, i)[3];
        let k = d / 14.;
        match i {
            0 => for s in [-1., 1.] { self.c.line(&[(x - 2.6 * k, y - 2.6 * k * s), (x + 2.6 * k, y + 2.6 * k * s)], 2. * k, ink) },
            1 => self.c.line(&[(x - 3. * k, y), (x + 3. * k, y)], 2. * k, ink),
            _ => {
                let e = 3. * k;
                for s in [-1., 1.] {
                    let p = [(x + e * s, y + e * s), (x - 1.9 * k * s, y + e * s), (x + e * s, y - 1.9 * k * s)];
                    self.c.poly(&p, ink)
                }
            }
        }
    }
}
