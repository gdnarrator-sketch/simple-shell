//! The Dynamic Island: a small black shape at the top of the screen that shows what is playing and opens
//! under the pointer. It can also hang from the edge like a notch.
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct Island {
    /// How far it is open, and what it is heading for
    open: f32,
    over: f32,
    away: f32,
    /// Something to say for a moment: symbol, words, color, seconds left
    say: Option<(&'static str, String, Col, f32)>,
    was: Option<(bool, bool, bool, bool)>,
    /// Dragging along the song
    drag: Option<f32>,
    /// The song's color, kept until the picture changes
    tint: Option<(usize, Col)>,
    t: f32,
    /// Seconds since the song was stopped
    quiet: f32,
    shown: f32,
    /// The song it last knew, and how long its name still shows
    song: String,
    fresh: f32,
    /// What was connected a moment ago, and what has said that it is nearly empty
    gear: Option<Vec<String>>,
    low: Vec<String>,
}
const W: f32 = 400.;
const H: f32 = 190.;
fn clock(s: f32) -> String {
    let s = s.max(0.) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
impl Island {
    /// On with the Mac looks, off with the others, until the person decides.
    pub fn on(c: &crate::config::Config) -> bool {
        c.island.unwrap_or(c.look.fam() == Fam::Mac) && c.look != crate::config::Look::Default
    }
    pub fn bounds(cx: &Cx) -> R {
        r(((cx.screen.0 - W) / 2. - 20.).floor(), 0., W + 40., H + 30.)
    }
    /// For pictures: open or closed, right away.
    pub fn pose(open: bool) -> Island {
        Island { open: open as u8 as f32, over: 9. * open as u8 as f32, shown: 1., ..Default::default() }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let notch = ui.cx.cfg.island_notch;
        let calm = ui.cx.cfg.calm();
        let md = ui.cx.sys.media.clone();
        let playing = md.as_ref().is_some_and(|m| m.playing);
        self.t += ui.dt;
        self.quiet = if playing { 0. } else { self.quiet + ui.dt };
        // a new song shows its name for a moment
        if let Some(m) = md.as_ref().filter(|m| m.playing && m.title != self.song) {
            self.song = m.title.clone();
            self.fresh = 4.2
        }
        self.fresh = (self.fresh - ui.dt).max(0.);
        // ---- what just changed
        let now = (ui.cx.sys.battery.is_some_and(|b| b.1), ui.cx.cfg.focus, ui.cx.cfg.silent, ui.cx.sys.muted);
        if let Some(w) = self.was.replace(now) {
            let say = if now.0 && !w.0 {
                Some(("*zap", format!("{}%", ui.cx.sys.battery.map_or(0, |b| b.0)), rgb(0x34d058)))
            } else if now.2 != w.2 {
                Some((if now.2 { "bell-off" } else { "bell" }, if now.2 { "Silent" } else { "Sounds On" }.into(), rgb(0xff5a52)))
            } else if now.1 != w.1 {
                Some(("*moon", if now.1 { "Focus On" } else { "Focus Off" }.into(), rgb(0x8a86ff)))
            } else if now.3 != w.3 {
                Some((if now.3 { "volume-x" } else { "volume-2" }, if now.3 { "Muted" } else { "Sound On" }.into(), Col::WHITE))
            } else {
                None
            };
            if let Some((s, t, c)) = say {
                self.say = Some((s, t, c, 2.4))
            }
        }
        let on: Vec<crate::ears::Gear> = ui.cx.sys.gear.iter().filter(|g| g.on && g.kind.worn()).cloned().collect();
        if let Some(old) = self.gear.replace(on.iter().map(|g| g.id.clone()).collect()) {
            if let Some(g) = on.iter().find(|g| !old.contains(&g.id)) {
                self.say = Some(("headphones", g.least().map_or("Connected".into(), |v| format!("{v}%")), rgb(0x34d058), 3.));
            } else if let Some(g) = on.iter().find(|g| g.least().is_some_and(|v| v <= 10) && !self.low.contains(&g.id)) {
                self.low.push(g.id.clone());
                self.say = Some(("headphones", format!("{}%", g.least().unwrap_or(0)), rgb(0xff5a52), 3.));
            }
            self.low.retain(|i| on.iter().any(|g| &g.id == i && g.least().is_none_or(|v| v <= 20)))
        }
        if let Some(s) = &mut self.say {
            s.3 -= ui.dt;
            if s.3 <= 0. {
                self.say = None
            }
        }
        // ---- its shape: closed, saying something, or open
        let bar = th.bar_h;
        let (h0, y0) = if notch { (bar.max(26.) + 2., 0.) } else if bar > 0. { ((bar - 4.).max(22.), 2.) } else { (32., 7.) };
        // a paused song stays for a while, then the island goes away; a notch always stays
        let ms = crate::clock::millis();
        let timer = ui.cx.cfg.clocks.timers.iter().filter(|t| t.left.is_none() && t.end > ms).min_by_key(|t| t.end).map(|t| ((t.end - ms) as f32 / 1000., (t.end - ms) as f32 / t.total.max(1) as f32));
        let song = md.is_some() && (playing || self.quiet < 45.);
        let here = song || timer.is_some() || self.say.is_some() || self.open > 0.01;
        self.shown = ui.anim(hid("is-here", 0), (here || notch) as u8 as f32, 16.);
        let w0 = if self.say.is_some() { 232. } else if md.is_some() && (playing || self.quiet < 45.) { if self.fresh > 0. { (measure(&crate::tongue::own(&self.song), F(12.5, SEMI)) + 104.).clamp(236., 330.) } else if notch { 236. } else { 196. } } else if timer.is_some() { if notch { 204. } else { 128. } } else if notch { 156. } else { h0 };
        let w0 = ui.anim(hid("is-w", 0), w0, 18.);
        let k = self.open;
        let ease = 1. - (1. - k).powi(3);
        let (w, h) = (w0 + (372. - w0) * ease, h0 + (152. - h0) * ease);
        let w = w * (0.4 + 0.6 * self.shown);
        let cx_ = ui.cx.screen.0 / 2.;
        let q = r(cx_ - w / 2., if notch { 0. } else { y0 + 3. * ease - (1. - self.shown) * (h0 + 8.) }, w, h);
        // ---- opens under the pointer, and waits a little before closing
        let hot = ui.i.inside && q.inset(-3.).has(ui.i.mouse) && here;
        if hot || self.drag.is_some() {
            self.over += ui.dt;
            self.away = 0.
        } else {
            self.away += ui.dt;
            if self.away > 0.30 {
                self.over = 0.
            }
        }
        let want = self.over > 0.10 && md.is_some();
        let go = if want { 1. } else { 0. };
        if calm {
            self.open = go
        } else if (self.open - go).abs() > 0.004 {
            self.open += (go - self.open) * (1. - (-ui.dt * 13.).exp());
            ui.m.animating = true
        } else {
            self.open = go
        }
        if hot || self.over > 0. {
            ui.m.animating = self.over < 0.2 || self.away < 0.4 && self.away > 0. || ui.m.animating;
        }
        ui.m.blink = playing || timer.is_some() || self.say.is_some() || md.is_some() || self.over > 0.;
        // the bars dance at a dozen pictures a second, the time ticks at four
        ui.m.pace = if playing && k < 0.5 && !calm && !ui.cx.cfg.lite { 0.080 } else if self.say.is_some() || self.over > 0. { 0.05 } else { 0.24 };
        if self.shown < 0.02 {
            return;
        }
        // ---- the shape itself
        let rad = if notch { 9. + 19. * ease } else { (h0 / 2.) + (38. - h0 / 2.) * ease };
        if ease > 0.05 {
            ui.c.shadow(q, rad, 26., 8., Col::BLACK.a(0.38 * ease))
        }
        // where there is Liquid Glass, the black of an open one runs out into glass towards the bottom
        let glass = th.liquid && !ui.cx.cfg.lite && ease > 0.04;
        if glass {
            // a notch goes on above the screen
            let o = if notch { r(q.x, q.y - rad, q.w, q.h + rad) } else { q };
            let bd = ui.bd.clone();
            ui.c.glass(o, rad, &bd, Glass { tint: rgb(0x101012).a(0.16), lens: 1., rim: 1.1, sat: 1.5, frost: 0.55, side: 1. });
            let cut = (q.y + q.h * 0.40).floor();
            ui.c.rr4(r(o.x, o.y, o.w, cut - o.y), [rad, rad, 0., 0.], Col::BLACK);
            ui.c.push(r(o.x, cut, o.w, o.bottom() - cut + 1.), 1.);
            // three thin coats fade more gently than one
            for _ in 0..3 {
                ui.c.rr_grad(r(o.x, cut - rad, o.w, o.bottom() - cut + rad), rad, Col::BLACK, Col::BLACK.a(1. - 0.97 * ease), false)
            }
            ui.c.pop()
        }
        if notch {
            if !glass {
                ui.c.rr4(r(q.x, q.y - 1., q.w, q.h + 1.), [0., 0., rad, rad], Col::BLACK)
            }
            // the little outward curves where it meets the edge of the screen
            let s = 7.;
            for side in [-1f32, 1.] {
                let x = if side < 0. { q.x } else { q.right() };
                let n = 10;
                let mut p = vec![(x, 0.), (x + side * s, 0.)];
                for i in 0..=n {
                    let a = i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
                    p.push((x + side * s * (1. - a.sin()), s * (1. - a.cos())))
                }
                ui.c.poly(&p, Col::BLACK)
            }
        } else if !glass {
            ui.c.rr(q, rad, Col::BLACK);
            ui.c.stroke(q.inset(0.4), rad - 0.4, 0.7, Col::WHITE.a(0.10))
        }
        let ink = Col::WHITE;
        // ---- saying something
        if let (Some((s, t, c, left)), true) = (self.say.clone(), k < 0.3) {
            let a = (left / 0.3).min(1.) * (1. - k * 3.).max(0.);
            ui.c.sym_w(s, q.x + 20., q.cy(), 15., c.a(a), 2.3);
            ui.c.text(r(q.x + 34., q.y, q.w - 48., q.h), &t, F(12.5, SEMI), c.a(a), Al::Rt);
            return;
        }
        let orange = rgb(0xff9f0a);
        // a timer that runs: a ring that empties, and with music on in a bubble of its own beside it
        let ring = |ui: &mut Ui, x: f32, y: f32, d: f32, k: f32| {
            let up = -std::f32::consts::FRAC_PI_2;
            ui.c.ring(x, y, d, 2., orange.a(0.28));
            ui.c.arc(x, y, d, up, up + std::f32::consts::TAU * k.clamp(0.01, 0.999), 2., orange)
        };
        if let Some((left, part)) = timer {
            if song {
                if k < 0.5 {
                    let b = R::center(q.right() + 7. + h0 / 2., q.y + h0 / 2., h0, h0);
                    let o = ui.click(hid("is-timer", 0), b);
                    ui.c.circle(b.cx(), b.cy(), h0 / 2., Col::BLACK);
                    ring(ui, b.cx(), b.cy(), h0 / 2. - 4.5, part);
                    let t = if left >= 60. { format!("{}", (left / 60.).ceil() as i32) } else { format!("{}", left.ceil() as i32) };
                    ui.c.text(b, &t, F(10., SEMI), orange, Al::C);
                    if o.clicked { ui.cx.send(Cmd::App("clock".into(), "timers".into())) }
                }
            } else {
                let o = ui.click(hid("is-timer", 0), q);
                ring(ui, q.x + h0 / 2. + 1., q.cy(), h0 / 2. - 6., part);
                ui.c.text(r(q.x + 34., q.y, q.w - 46., q.h), &clock(left.ceil()), F(13., SEMI), orange, Al::Rt);
                if o.clicked { ui.cx.send(Cmd::App("clock".into(), "timers".into())) }
                return
            }
        }
        let Some(m) = md else { return };
        let tint = self.color(&m);
        // ---- small: the cover and dancing bars
        if k < 0.6 {
            let a = (1. - k / 0.6) * self.shown;
            let d = h0 - 9.;
            let b = r(q.x + 7., q.y + (h0 - d) / 2., d, d);
            ui.c.push(q, a);
            cover(ui, &m, b, d * 0.27);
            let n = (self.fresh / 0.4).min(1.) * ((4.2 - self.fresh) / 0.4).clamp(0., 1.);
            if n > 0. {
                let tw = q.w - 84.;
                ui.c.text(R::center(q.cx(), q.y + h0 / 2., tw, h0), &fit(&crate::tongue::own(&m.title), F(12.5, SEMI), tw, false), F(12.5, SEMI), Col::WHITE.a(0.95 * n), Al::C);
            }
            self.bars(ui, q.right() - 26., q.y + h0 / 2., h0 * 0.44, tint, playing && !calm);
            ui.c.pop()
        }
        // ---- open: the song, where it is, and the buttons
        if k > 0.35 {
            let a = ((k - 0.35) / 0.5).min(1.);
            ui.c.push(q, a);
            let top = q.y + if notch { 14. } else { 15. };
            let b = r(q.x + 18., top, 54., 54.);
            cover(ui, &m, b, 11.);
            let tw = q.w - 134.;
            ui.c.text(r(b.right() + 13., top + 7., tw, 19.), &fit(&crate::tongue::own(&m.title), F(14., SEMI), tw, false), F(14., SEMI), ink, Al::L);
            ui.c.text(r(b.right() + 13., top + 27., tw, 18.), &fit(&crate::tongue::own(&m.artist), F(13., REG), tw, false), F(13., REG), ink.a(0.6), Al::L);
            self.bars(ui, q.right() - 38., top + 27., 20., tint, playing && !calm);
            // the timeline
            let y = top + 74.;
            let len = m.len;
            let pos = self.drag.map_or_else(|| m.at(), |d| d * len);
            let bar = r(q.x + 62., y - 3., q.w - 124., 6.);
            if len > 0. {
                let id = hid("is-seek", 0);
                let resp = ui.click(id, bar.inset(-9.));
                let held = resp.down || self.drag.is_some() && ui.i.down;
                if held && m.seek {
                    self.drag = Some(((ui.i.mouse.0 - bar.x) / bar.w).clamp(0., 1.))
                } else if let Some(d) = self.drag.take() {
                    ui.cx.send(Cmd::Seek(d * len));
                    // where it was dropped, until the player answers
                    if let Some(x) = &mut ui.cx.sys.media {
                        x.pos = d * len;
                        x.read = Some(std::time::Instant::now())
                    }
                }
                let fat = ui.anim(hid("is-fat", 0), (resp.hover || held) as u8 as f32, 16.);
                let bar = bar.inset(-1.2 * fat);
                ui.c.rr(bar, bar.h / 2., ink.a(0.22));
                ui.c.rr(r(bar.x, bar.y, (bar.w * (pos / len).clamp(0., 1.)).max(bar.h), bar.h), bar.h / 2., ink.a(if held { 1. } else { 0.85 }));
                ui.c.text(r(q.x + 14., y - 8., 42., 16.), &clock(pos), F(11., MED), ink.a(0.6), Al::Rt);
                ui.c.text(r(q.right() - 56., y - 8., 44., 16.), &format!("-{}", clock(len - pos)), F(11., MED), ink.a(0.6), Al::L);
            } else {
                ui.c.rr(bar, 3., ink.a(0.14));
                ui.c.text(r(q.x + 10., y + 5., q.w - 20., 14.), "This app doesn't share its timeline", F(10., REG), ink.a(0.4), Al::C);
            }
            let y = q.y + q.h - 25.;
            for (x, s, z, c) in [(-62., "*skip-back", 19., Cmd::Prev), (0., if playing { "*pause" } else { "*play" }, 25., Cmd::PlayPause), (62., "*skip-forward", 19., Cmd::Next)] {
                let b = R::center(q.cx() + x, y, 44., 36.);
                let resp = ui.click(hid(s, 750), b);
                if resp.hover {
                    ui.c.circle(b.cx(), b.cy(), 17., ink.a(0.12))
                }
                ui.c.sym_w(s, b.cx(), b.cy(), if resp.held { z * 0.86 } else { z }, ink, 1.6);
                if resp.clicked && k > 0.8 {
                    if c == Cmd::PlayPause {
                        // answers at once; the player confirms a moment later
                        if let Some(x) = &mut ui.cx.sys.media {
                            x.pos = x.at();
                            x.read = Some(std::time::Instant::now());
                            x.playing = !x.playing
                        }
                    }
                    ui.cx.send(c)
                }
            }
            ui.c.pop()
        }
    }
    /// Dancing bars in the song's color, still while it is paused.
    fn bars(&self, ui: &mut Ui, x: f32, y: f32, h: f32, c: Col, go: bool) {
        for i in 0..5 {
            let f = i as f32;
            let k = if go { 0.30 + 0.70 * (0.5 + 0.5 * ((self.t * (5.1 + f * 1.3) + f * 1.9).sin() * 0.6 + (self.t * (8.7 - f) + f).sin() * 0.4)) } else { 0.18 };
            let w = h * 0.15;
            ui.c.rr(R::center(x + (f - 2.) * w * 1.75, y, w, (h * k).max(w)), w / 2., c)
        }
    }
    fn color(&mut self, m: &Media) -> Col {
        let id = m.art.as_ref().map_or(0, |a| std::sync::Arc::as_ptr(a) as usize);
        match self.tint {
            Some((i, c)) if i == id => c,
            _ => {
                let c = m.art.as_ref().and_then(|a| crate::custom::palette(a).first().copied()).unwrap_or(rgb(0x5ad1ff)).mix(Col::WHITE, 0.25);
                self.tint = Some((id, c));
                c
            }
        }
    }
}
fn cover(ui: &mut Ui, m: &Media, b: R, k: f32) {
    match &m.art {
        Some(p) => ui.c.cover(p, b, k),
        None => {
            ui.c.rr_grad(b, k, rgb(0xff8a5c), rgb(0xd8337f), true);
            ui.c.sym("music", b.cx(), b.cy(), b.w * 0.55, Col::WHITE)
        }
    }
}
