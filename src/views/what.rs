//! What Is This?: a card that says what a window is, who made it and whether it can go; and the way to point at one.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use crate::what::{since, Facts, Safe};

const W: f32 = 348.;
const PAD: f32 = 46.;
#[derive(Default)]
pub struct What {
    pub f: Facts,
    /// The pointer when it was asked, in points
    pub at: (f32, f32),
    h: f32,
}
fn size(b: u64) -> String { if b >= 1 << 30 { format!("{:.1} GB", b as f64 / (1u64 << 30) as f64) } else { format!("{} MB", (b >> 20).max(1)) } }
impl What {
    pub fn new(f: Facts, at: (f32, f32)) -> What { What { f, at, h: 0. } }
    fn place(&self, cx: &Cx, h: f32) -> R {
        let (w, sh) = cx.screen;
        // beside the pointer, never under it
        let x = if self.at.0 + 18. + W < w - 10. { self.at.0 + 18. } else { self.at.0 - 18. - W };
        r(x.clamp(10., (w - W - 10.).max(10.)), (self.at.1 - 30.).clamp(cx.th.bar_h + 8., (sh - h - 12.).max(cx.th.bar_h + 8.)), W, h)
    }
    pub fn bounds(&self, cx: &Cx) -> R { self.place(cx, 400.).inset(-PAD) }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        if ui.key(Key::Esc) { ui.cx.send(Cmd::Dismiss) }
        let f = self.f.clone();
        let says = f.says();
        let w = W - 40.;
        let text = if says.is_empty() { vec![] } else { wrap(&says, F(13., REG), w, 5) };
        let mut rows: Vec<(&str, String)> = vec![];
        if !f.ours() {
            rows.push(("Made by", f.made()));
            if let Some(a) = f.age { rows.push(("Running for", since(a))) }
            if f.mem > 0 { rows.push(("Memory", if f.parts > 1 { format!("{} in {} programs", size(f.mem), f.parts) } else { size(f.mem) })) }
            if let Some(s) = f.size { rows.push(("On the disk", size(s))) }
        }
        let close = f.close();
        let verdict = if close.is_empty() { vec![] } else { wrap(close, F(12.5, MED), w - 46., 3) };
        let h = 20. + 48. + 12. + if text.is_empty() { 0. } else { text.len() as f32 * 18. + 10. } + rows.len() as f32 * 23. + if rows.is_empty() { 0. } else { 10. } + if verdict.is_empty() { 0. } else { verdict.len() as f32 * 17. + 22. } + if f.ours() { 0. } else { 44. } + 8.;
        // room for one more line of facts comes softly, not with a jump
        self.h = ui.anim(hid("whath", 0), h, 20.);
        let full = self.place(ui.cx, h);
        let q = r(full.x, full.y, W, self.h);
        ui.panel(q, if th.liquid { 26. } else { th.panel_r.min(14.) }, th.glass_menu);
        ui.clip_push(q);
        let x = q.x + 20.;
        let mut y = q.y + 20.;
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, &f.key, &f.app, &f.exe, r(x, y, 48., 48.), 1., st, dk);
        ui.c.text(r(x + 60., y + 4., w - 60., 22.), &fit(&f.app, F(16., SEMI), w - 60., true), F(16., SEMI), th.text, Al::L);
        let sub = if f.title.is_empty() || f.title == f.app { f.exe.rsplit(['\\', '/']).next().unwrap_or("").to_string() } else { f.title.clone() };
        ui.c.text(r(x + 60., y + 26., w - 60., 18.), &fit(&sub, F(12.5, REG), w - 60., true), F(12.5, REG), th.text2, Al::L);
        y += 60.;
        for l in &text { ui.c.text(r(x, y, w, 18.), l, F(13., REG), th.text, Al::L); y += 18.; }
        if !text.is_empty() { y += 10. }
        if !rows.is_empty() { ui.c.rect(r(x, y - 3., w, 0.6), th.sep); y += 3.; }
        for (a, b) in &rows {
            ui.c.text(r(x, y, 100., 22.), a, F(12.5, REG), th.text2, Al::L);
            ui.c.text(r(x + 100., y, w - 100., 22.), &fit(b, F(12.5, MED), w - 100., true), F(12.5, MED), th.text, Al::Rt);
            y += 23.
        }
        if !rows.is_empty() { y += 7. }
        if !verdict.is_empty() {
            let (col, sign) = if f.fake() { (rgb(0xff3b30), "triangle-alert") } else { match f.safe() { _ if f.high => (rgb(0xff9f0a), "shield"), Safe::Yes => (rgb(0x34c759), "check"), Safe::Ask => (rgb(0xff9f0a), "triangle-alert"), Safe::No => (rgb(0xff3b30), "hand") } };
            let b = r(x, y, w, verdict.len() as f32 * 17. + 14.);
            ui.c.rr(b, 12., col.a(if th.dark { 0.20 } else { 0.13 }));
            ui.c.sym_w(sign, b.x + 18., b.cy(), 15., col.mix(if th.dark { Col::WHITE } else { Col::BLACK }, 0.16), 2.4);
            for (i, l) in verdict.iter().enumerate() { ui.c.text(r(b.x + 34., b.y + 7. + i as f32 * 17., w - 42., 17.), l, F(12.5, MED), th.text, Al::L); }
            y = b.bottom() + 12.
        }
        if !f.ours() {
            let quit = f.id != 0 && f.safe() != Safe::No && !f.high;
            let mut l: Vec<(&str, u8)> = vec![];
            if quit { l.push(("Close", 0)) }
            if !f.exe.is_empty() { l.push(("Show File", 1)); l.push((if f.windows() { "Task Details" } else { "Check It" }, 2)) }
            let bw = if l.is_empty() { 0. } else { (w - 8. * (l.len() as f32 - 1.)) / l.len() as f32 };
            for (i, (t, k)) in l.into_iter().enumerate() {
                if !ui.button(hid("whatb", k as usize), r(x + i as f32 * (bw + 8.), y, bw, 28.), t, false) { continue }
                ui.cx.send(Cmd::Dismiss);
                match k {
                    0 => ui.cx.send(Cmd::CloseWin(f.id)),
                    1 => ui.cx.send(Cmd::Finder(f.exe.rsplit_once(['\\', '/']).map(|x| x.0.to_string()).unwrap_or_default())),
                    _ if f.windows() => ui.cx.send(Cmd::SysMon),
                    _ => ui.cx.send(Cmd::Guard(Guard::Scan(vec![f.exe.clone()]))),
                }
            }
        }
        ui.clip_pop()
    }
}

/// Pointing at something: the windows as they lie on each other, the front one first, in points.
#[derive(Default)]
pub struct Point {
    pub list: Vec<(isize, R, String, String, String)>,
    on: isize,
    k: f32,
    /// The frame glides from one window to the next
    q: Option<R>,
}
impl Point {
    pub fn new(list: Vec<(isize, R, String, String, String)>) -> Point { Point { list, ..Default::default() } }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let (w, h) = ui.cx.screen;
        self.k = (self.k + ui.dt / 0.18).min(1.);
        if self.k < 1. { ui.m.animating = true }
        if ui.key(Key::Esc) || ui.i.right { ui.cx.send(Cmd::Dismiss) }
        // hardly there, but it takes the clicks
        ui.c.rect(r(0., 0., w, h), Col::BLACK.a(0.10 * self.k + 0.004));
        let m = ui.i.mouse;
        let hit = self.list.iter().find(|x| x.1.has(m)).cloned();
        if let Some((id, q, key, app, exe)) = &hit {
            let was = self.q.filter(|_| self.on != 0 && !ui.cx.cfg.calm()).unwrap_or(*q);
            let e = 1. - (-18. * ui.dt).exp();
            let mix = |a: f32, b: f32| a + (b - a) * e;
            let mut g = r(mix(was.x, q.x), mix(was.y, q.y), mix(was.w, q.w), mix(was.h, q.h));
            if (g.x - q.x).abs() + (g.y - q.y).abs() + (g.w - q.w).abs() + (g.h - q.h).abs() < 0.6 { g = *q } else { ui.m.animating = true }
            (self.q, self.on) = (Some(g), *id);
            let rad = if g.w >= w - 2. { 2. } else { 14. };
            ui.c.rr(g, rad, th.accent.a(0.14 * self.k));
            ui.c.stroke(g.inset(1.5), rad - 1., 3., th.accent.a(0.95 * self.k));
            let tw = measure(app, F(13.5, SEMI)).min(300.);
            let b = r((m.0 + 16.).min(w - tw - 62.).max(6.), (m.1 + 20.).min(h - 50.), tw + 54., 38.);
            ui.c.shadow(b, 19., 14., 4., Col::BLACK.a(0.30));
            ui.c.rr(b, 19., if th.dark { rgb(0x2a2b30) } else { rgb(0xfcfcfe) });
            let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, key, app, exe, r(b.x + 9., b.y + 7., 24., 24.), 1., st, dk);
            ui.c.text(r(b.x + 40., b.y, tw + 4., 38.), &fit(app, F(13.5, SEMI), 302., true), F(13.5, SEMI), th.text, Al::L);
        }
        let t = "Click what you want to know about";
        let tw = measure(t, F(13.5, MED));
        let b = R::center(w / 2., th.bar_h + 40., tw + 44., 36.);
        ui.panel(b, 18., th.glass_menu);
        ui.c.text(b, t, F(13.5, MED), th.text, Al::C);
        // when it is let go of: what comes next would take the rest of the click for one beside it
        if ui.i.released {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(Cmd::App("what-at".into(), format!("{} {}", (m.0 * ui.cx.scale) as i32, (m.1 * ui.cx.scale) as i32)))
        }
    }
}
