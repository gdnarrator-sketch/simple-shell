//! The controls over a video, the way macOS puts them over one in a page: three pieces of glass that go away while
//! it plays. The same ones serve a video in a page, a movie from the file manager, the whole screen, and a small
//! window that stays in front.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Film {
    pub name: String,
    pub pos: f32,
    pub len: f32,
    pub playing: bool,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub frame: Option<Arc<Pixmap>>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Play(bool),
    Seek(f32),
    Volume(f32, bool),
    /// Fills the screen, or gives it back
    Full,
    /// Moves into a small window, or back
    Small,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Page,
    Full,
    Small,
}
#[derive(Default)]
pub struct Player {
    pub asks: Vec<Ask>,
    /// Shows what is left instead of how long it is
    left: bool,
    at: (f32, f32),
    still: f32,
    /// Where it is being dragged to
    to: Option<f32>,
    seen: usize,
    bd: Option<Arc<Backdrop>>,
}
pub fn clock(t: f32) -> String {
    let t = t.max(0.) as u32;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{:02}:{:02}", t / 60, t % 60) }
}
pub const SPEEDS: &[f32] = &[0.5, 1., 1.25, 1.5, 2.];

/// An arrow around "15", backwards or forwards.
fn fifteen(ui: &mut Ui, cx: f32, cy: f32, k: f32, fwd: bool, col: Col) {
    use std::f32::consts::PI;
    let rad = 8.6 * k;
    // open at the top, on the side the arrow points to
    let (a, b) = if fwd { (-0.28 * PI, 1.36 * PI) } else { (-0.36 * PI, 1.28 * PI) };
    ui.c.arc(cx, cy, rad, a, b, 1.7 * k, col);
    let e = if fwd { b } else { a };
    let (x, y) = (cx + rad * e.cos(), cy + rad * e.sin());
    let d = if fwd { 1. } else { -1. };
    ui.c.poly(&[(x - d * 1.2 * k, y - 4.4 * k), (x + d * 5.0 * k, y - 0.6 * k), (x - d * 0.6 * k, y + 3.4 * k)], col);
    ui.c.text(R::center(cx, cy + 0.6 * k, 20. * k, 12. * k), "15", F(7.6 * k, BOLD), col, Al::C);
}
impl Player {
    fn glass(&self, ui: &mut Ui, q: R, a: f32) {
        let rad = q.h / 2.;
        ui.c.shadow(q, rad, 14., 2., Col::BLACK.a(0.28 * a));
        let lens = if ui.cx.th.liquid && !ui.cx.cfg.calm() { 0.9 } else { 0. };
        match &self.bd {
            Some(b) if !ui.cx.cfg.calm() => ui.c.glass(q, rad, b, Glass { tint: rgb(0x5a5a5e).a(0.52), lens, rim: 0.7, sat: 1.35, frost: 0.75, side: 0.2 }),
            _ => ui.c.rr(q, rad, rgb(0x57575b).a(0.92)),
        }
        if lens == 0. { ui.c.stroke(q.inset(0.4), rad, 0.7, Col::WHITE.a(0.18)) }
    }
    fn tap(&mut self, ui: &mut Ui, id: &str, q: R) -> (bool, Col) {
        let p = ui.click(hid(id, 0x91de), q);
        (p.clicked, Col::WHITE.a(if p.held { 0.6 } else if p.hover { 1. } else { 0.92 }))
    }
    /// The picture in `q`, and what floats over it. `rad` rounds its corners.
    pub fn draw(&mut self, ui: &mut Ui, q: R, rad: f32, f: &Film, place: Place) {
        let s = ui.c.s;
        ui.c.rr(q, rad, Col::BLACK);
        if let Some(p) = &f.frame {
            let k = (q.w / p.width() as f32).min(q.h / p.height() as f32);
            let v = R::center(q.cx(), q.cy(), p.width() as f32 * k, p.height() as f32 * k);
            ui.c.image_rr(p, v, if v.w > q.w - 2. && v.h > q.h - 2. { rad } else { 0. }, 1.);
        }
        // ---- when they show
        let over = ui.i.inside && q.has(ui.i.mouse);
        let busy = ui.i.pressed || ui.i.down || ui.i.wheel != 0.;
        if ui.i.mouse != self.at || busy {
            (self.at, self.still) = (ui.i.mouse, 0.)
        }
        self.still += ui.dt;
        let show = !f.playing || self.to.is_some() || (over && self.still < 2.6);
        let a = ui.anim(hid("film-a", 0), show as u8 as f32, 9.);
        if f.playing && show { ui.m.animating = true }
        if a > 0.01 {
            // the glass bends the film itself, in small, which is plenty for a blur
            let id = f.frame.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize) ^ (q.w.to_bits() as usize).rotate_left(9) ^ ((q.x + ui.c.screen.0).to_bits() as usize).rotate_left(3) ^ (q.y + ui.c.screen.1).to_bits() as usize;
            if self.seen != id || self.bd.is_none() {
                self.seen = id;
                let k = (s * 3.).max(3.);
                let mut c = Canvas::new((q.w * s / k).ceil().max(2.) as u32, (q.h * s / k).ceil().max(2.) as u32, s / k);
                c.rect(r(0., 0., q.w + 4., q.h + 4.), Col::BLACK);
                if let Some(p) = &f.frame {
                    let k = (q.w / p.width() as f32).min(q.h / p.height() as f32);
                    c.image(p, R::center(q.w / 2., q.h / 2., p.width() as f32 * k, p.height() as f32 * k), 1.)
                }
                let at = (ui.c.screen.0 + q.x * s, ui.c.screen.1 + q.y * s);
                self.bd = Some(Backdrop::scaled(&Arc::new(c.px), at.0, at.1, 12. * s, k))
            }
            ui.c.push(q, a);
            self.bits(ui, q, f, place, a);
            ui.c.pop()
        }
        // ---- the picture itself: a click plays, two fill the screen
        let p = ui.click(hid("film-pic", 0), q);
        if p.dbl && place != Place::Small {
            self.asks.push(Ask::Full)
        } else if p.clicked {
            self.asks.push(Ask::Play(!f.playing))
        }
        if ui.i.focused {
            let go = |d: f32| Ask::Seek((f.pos + d).clamp(0., f.len));
            if ui.i.text.contains(' ') { self.asks.push(Ask::Play(!f.playing)) }
            if ui.key(Key::Left) { self.asks.push(go(-5.)) }
            if ui.key(Key::Right) { self.asks.push(go(5.)) }
            if ui.i.text.contains(['m', 'M']) { self.asks.push(Ask::Volume(f.volume, !f.muted)) }
            if ui.i.text.contains(['f', 'F']) || (ui.key(Key::Esc) && place == Place::Full) { self.asks.push(Ask::Full) }
        }
    }
    fn bits(&mut self, ui: &mut Ui, q: R, f: &Film, place: Place, a: f32) {
        let k = if place == Place::Full { 1.25 } else { (q.w / 620.).clamp(0.72, 1.1) };
        let m = 12. * k;
        let small = q.w < 400.;
        // ---- left: the whole screen, a small window
        let h = 36. * k;
        let g = r(q.x + m, q.y + m, 84. * k, h);
        self.glass(ui, g, a);
        for (i, (n, ask)) in [(if place == Place::Full { "minimize" } else { "maximize-2" }, Ask::Full), ("picture-in-picture-2", Ask::Small)].into_iter().enumerate() {
            let b = r(g.x + 4. * k + i as f32 * 38. * k, g.y, 38. * k, h);
            let (hit, c) = self.tap(ui, n, b);
            ui.c.sym_w(n, b.cx(), b.cy(), 17. * k, c, 2.2);
            if hit { self.asks.push(ask) }
        }
        // ---- right: how loud
        let w = if small { 42. * k } else { 134. * k };
        let g = r(q.right() - m - w, q.y + m, w, h);
        self.glass(ui, g, a);
        let v = if f.muted { 0. } else { f.volume };
        let b = r(g.right() - 40. * k, g.y, 38. * k, h);
        let (hit, c) = self.tap(ui, "film-mute", b);
        ui.c.sym_w(if v == 0. { "volume-x" } else if v < 0.5 { "volume-1" } else { "volume-2" }, b.cx(), b.cy(), 18. * k, c, 2.2);
        if hit { self.asks.push(Ask::Volume(if f.volume < 0.03 { 0.6 } else { f.volume }, !f.muted)) }
        if !small {
            let t = r(g.x + 16. * k, g.y, 76. * k, h);
            if let Some(n) = self.rail(ui, "film-vol", t, v, 5. * k, 0.) { self.asks.push(Ask::Volume(n, false)) }
        }
        // ---- below: everything about time
        let h = 42. * k;
        let g = r(q.x + m, q.bottom() - m - h, q.w - 2. * m, h);
        self.glass(ui, g, a);
        let mut x = g.x + 8. * k;
        if !small {
            let b = r(x, g.y, 34. * k, h);
            let (hit, c) = self.tap(ui, "film-back", b);
            fifteen(ui, b.cx(), b.cy(), k, false, c);
            if hit { self.asks.push(Ask::Seek((f.pos - 15.).max(0.))) }
            x += 36. * k
        }
        let b = r(x, g.y, 34. * k, h);
        let (hit, c) = self.tap(ui, "film-play", b);
        ui.c.sym(if f.playing { "*pause" } else { "*play" }, b.cx() + if f.playing { 0. } else { 1. * k }, b.cy(), 21. * k, c);
        if hit { self.asks.push(Ask::Play(!f.playing)) }
        x += 36. * k;
        if !small {
            let b = r(x, g.y, 34. * k, h);
            let (hit, c) = self.tap(ui, "film-on", b);
            fifteen(ui, b.cx(), b.cy(), k, true, c);
            if hit { self.asks.push(Ask::Seek((f.pos + 15.).min(f.len))) }
            x += 38. * k
        }
        let font = F(12.5 * k, MED);
        let tw = measure(if f.len >= 3600. { "0:00:00" } else { "00:00" }, font).ceil() + 6. * k;
        let pos = self.to.map_or(f.pos, |t| t * f.len);
        ui.c.text(r(x, g.y, tw, h), &clock(pos), font, Col::WHITE, Al::C);
        x += tw + 10. * k;
        let more = r(g.right() - 42. * k, g.y, 34. * k, h);
        let (hit, c) = self.tap(ui, "film-more", more);
        ui.c.sym_w("chevrons-right", more.cx(), more.cy(), 18. * k, c, 2.4);
        if hit {
            let o = ui.to_screen(more.right(), more.y - 6.);
            let items = SPEEDS.iter().map(|v| Item::new(&if *v == 1. { "Normal speed".to_string() } else { format!("{v}×") }, Cmd::App("film".into(), format!("speed {v}"))).on(f.speed == *v))
                .chain(cfg!(target_arch = "wasm32").then(|| [Item::sep(), Item::new("Open in its own window", Cmd::App("film".into(), "window".into()))]).into_iter().flatten()).collect();
            ui.cx.send(Cmd::Show(Popup::Menu("film".into(), items, (o.0 / ui.c.s - 190., o.1 / ui.c.s - 190., false))))
        }
        let e = r(more.x - tw - 4. * k, g.y, tw, h);
        if ui.click(hid("film-left", 0), e).clicked { self.left ^= true }
        ui.c.text(e, &if self.left { format!("-{}", clock(f.len - pos)) } else { clock(f.len) }, font, Col::WHITE, Al::C);
        let t = r(x, g.y, e.x - 10. * k - x, h);
        let now = if f.len > 0. { pos / f.len } else { 0. };
        let was = self.to;
        self.to = self.rail(ui, "film-at", t, now, 6. * k, 1.).or(was.filter(|_| ui.i.down));
        if let Some(t) = self.to.filter(|_| self.to != was) { self.asks.push(Ask::Seek(t * f.len)) }
    }
    /// A line that fills up, with a knob where `knob` is 1 or the pointer is. Gives the new place while dragged.
    fn rail(&mut self, ui: &mut Ui, id: &str, q: R, v: f32, th: f32, knob: f32) -> Option<f32> {
        let i = hid(id, 0x7a11);
        let p = ui.click(i, r(q.x - 6., q.y, q.w + 12., q.h));
        let on = p.down || (ui.m.active == i && ui.i.down);
        let big = ui.anim(hid(id, 0x7a12), (on || p.hover) as u8 as f32, 16.);
        let new = on.then(|| ((ui.i.mouse.0 - q.x) / q.w).clamp(0., 1.));
        let v = new.unwrap_or(v).clamp(0., 1.);
        let th = th * (1. + 0.16 * big);
        let l = r(q.x, q.cy() - th / 2., q.w, th);
        ui.c.rr(l, th / 2., Col::WHITE.a(0.26));
        ui.c.rr(r(l.x, l.y, (l.w * v).max(th), th), th / 2., Col::WHITE.a(0.94));
        let a = knob.max(big);
        if a > 0.02 {
            let (w, h) = (th * 2.7, th * 2.);
            let x = q.x + w / 2. + (q.w - w) * v;
            let b = R::center(x, q.cy(), w, h);
            ui.c.shadow(b, h / 2., 5., 1., Col::BLACK.a(0.35 * a));
            ui.c.rr(b, h / 2., Col::WHITE.a(a))
        }
        new
    }
}
