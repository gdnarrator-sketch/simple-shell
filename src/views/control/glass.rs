//! Control Center on the glass looks, after its designer's own drawing: every size here was read off it, in points.
use super::*;

const G: f32 = 12.;
/// How wide a panel is that a tile has grown into.
const PW: f32 = 307.6;
/// Two lines at most, broken between words.
fn lines(s: &str, f: F, w: f32) -> Vec<String> {
    if measure(s, f) <= w { return vec![s.into()] }
    let l: Vec<&str> = s.split(' ').collect();
    for n in (1..l.len()).rev() {
        let a = l[..n].join(" ");
        if measure(&a, f) <= w { return vec![a, fit(&l[n..].join(" "), f, w, false)] }
    }
    vec![fit(s, f, w, false)]
}
/// Words that thin out towards their end by `k`, to make room for the arrow.
fn thin(ui: &mut Ui, q: R, s: &str, f: F, c: Col, k: f32) {
    let s = crate::tongue::own(s);
    if k < 0.01 || q.x + measure(&s, f) < q.right() - 26. { return ui.c.text_at(q.x, q.cy() + f.0 * 0.355, &s, f, c) }
    let from = q.right() - 26.;
    for n in 0..8 {
        let p = if n == 0 { r(q.x, q.y - 3., from - q.x, q.h + 6.) } else { r(from + (n - 1) as f32 * 3.5, q.y - 3., 3.5, q.h + 6.) };
        ui.clip_push(p);
        ui.c.text_at(q.x, q.cy() + f.0 * 0.355, &s, f, c.a(1. - k * (n as f32 / 7.)));
        ui.clip_pop()
    }
}
fn arrow(ui: &mut Ui, x: f32, y: f32, k: f32) { if k > 0.01 { ui.c.sym_w("chevron-right", x, y, 17., Col::WHITE.a(0.55 * k), 2.) } }
/// A small sun: a dot with dots around it.
fn dim(ui: &mut Ui, x: f32, y: f32) {
    ui.c.circle(x, y, 3.8, Col::WHITE);
    for n in 0..8 { let a = n as f32 * std::f32::consts::FRAC_PI_4; ui.c.circle(x + 6.8 * a.cos(), y + 6.8 * a.sin(), 0.8, Col::WHITE) }
}
/// Two triangles that point the way the song goes.
fn skip(ui: &mut Ui, x: f32, y: f32, way: f32, c: Col) {
    for n in [-1., 1.] { let m = x + n * 5.4; ui.c.poly(&[(m - 5. * way, y - 6.2), (m + 5.4 * way, y), (m - 5. * way, y + 6.2)], c) }
}
/// A line to drag along. Its handle only shows itself where it can be used.
fn line(ui: &mut Ui, id: u64, a: f32, b: f32, y: f32, v: &mut f32, seen: f32) -> bool {
    let resp = ui.click(id, r(a - 8., y - 10., b - a + 16., 20.));
    let held = resp.down || ui.m.active == id && ui.i.down;
    let mut ch = false;
    if held {
        let n = ((ui.i.mouse.0 - a - 9.) / (b - a - 18.)).clamp(0., 1.);
        ch = (n - *v).abs() > 0.001;
        *v = n
    }
    let k = ui.anim(hid("ccgrip", id as usize), if held { 1. } else { seen }, 20.);
    let at = a + 9. + (b - a - 18.) * *v;
    // without its handle the line ends exactly where the value is
    let end = (a + (b - a) * *v) * (1. - k) + at * k;
    ui.c.rr(r(a, y - 2., b - a, 4.), 2., Col::WHITE.a(0.18));
    if end > a + 1. { ui.c.rr(r(a, y - 2., (end - a).max(4.), 4.), 2., Col::WHITE) }
    if k > 0.01 { ui.c.rr(R::center(at, y, 18.5, 14.), 7., Col::WHITE.a(k)) }
    ch
}
impl Control {
    /// Back to all of it, if one of its panels is open.
    pub fn back(&mut self) -> bool { self.page.take().is_some() }
    pub(super) fn pill(&self) -> f32 { if self.using { 36. } else { 0. } }
    pub(super) fn glass(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let q = q.off(0., self.pill());
        let b = self.bounds(ui.cx);
        if ui.i.pressed && ui.i.inside { self.shine.0 = ui.i.mouse }
        if ui.i.down && self.shine.1 > 0.5 { self.shine.0 = ui.i.mouse }
        self.shine.1 = ui.anim(hid("ccshine", 0), if ui.i.down && ui.i.inside && !ui.cx.cfg.calm() { 1. } else { 0. }, if ui.i.down { 26. } else { 9. });
        if let Some(p) = self.page { self.shown = p }
        let e = ui.anim(hid("ccpage", 0), self.page.is_some() as u8 as f32, 13.);
        // what is behind goes soft at once, and the controls come up out of it; on the way out it is sharp first
        let soft = th.over_pic && !self.leave && if self.page.is_some() { e < 0.7 } else { e < 0.05 };
        if soft && ui.c.melt.is_none() {
            let bd = ui.bd.clone();
            ui.c.veil(r(b.x, b.y, b.w, (self.pill() + 458. + Self::tail(ui.cx, self.edit) + 30.).min(b.h)), &bd, 56.)
        }
        let k = self.k;
        if e < 0.004 { return ui.melt(k, soft, b, &mut |ui| self.tiles(ui, q, false)) }
        let p = r(q.right() + 5.6 - PW, q.y - self.pill() + 1., PW, self.tall(ui));
        if e > 0.996 { return ui.melt(k, false, b, &mut |ui| { self.module(ui, p, 22.); self.panel(ui, p) }) }
        // the tile glides up and grows while the others go
        static CALM: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
        let real = ui.i;
        ui.i = CALM.get_or_init(Input::default);
        ui.melt((1. - e * 1.5).clamp(0., 1.), soft, b, &mut |ui| self.tiles(ui, q, true));
        let u = (q.w - 3. * G) / 4.;
        let from = r(q.x, q.y + (4 + self.shown as usize) as f32 * (u + G), q.w, u);
        let at = from.lerp(p, e);
        self.module(ui, at, 26. + (22. - 26.) * e);
        let clip = at.inset(1.);
        if e < 0.6 {
            ui.c.push(clip, 1. - e / 0.6);
            self.slider(ui, r(at.x + (at.w - from.w) / 2., at.cy() - from.h / 2., from.w, from.h), self.shown);
            ui.c.pop()
        }
        if e > 0.12 {
            ui.c.push(clip, ((e - 0.12) / 0.6).min(1.));
            self.panel(ui, r(at.x + (at.w - p.w) / 2., at.cy() - p.h / 2., p.w, p.h));
            ui.c.pop()
        }
        ui.i = real;
        ui.m.animating = true
    }
    fn wide(&self, ui: &mut Ui, b: R, sym: &str, name: &str, sub: &str, on: bool, col: Col) -> (bool, bool) {
        let th = ui.cx.th.clone();
        self.module(ui, b, b.h / 2.);
        // whoever is asked first gets the click
        let hit = self.dot(ui, hid(name, 0), b.x + b.h / 2., b.cy(), 36., sym, on, col);
        let whole = ui.click(hid(name, 60), b);
        let k = ui.anim(hid(name, 61), whole.hover as u8 as f32, 18.);
        let (x, w) = (b.x + 55.7, b.w - 55.7 - 5.);
        let (tf, sf) = (F(13., SEMI), F(12., REG));
        let mut l: Vec<(String, bool)> = lines(&crate::tongue::tr(name), tf, w).into_iter().map(|s| (s, true)).collect();
        if !sub.is_empty() {
            let two = l.len() > 1;
            l.extend(lines(&crate::tongue::tr(sub), sf, w).into_iter().take(if two { 1 } else { 2 }).map(|s| (s, false)))
        }
        let step = if l.len() == 2 { 16. } else { 14. };
        let y0 = b.cy() - step * (l.len() - 1) as f32 / 2.;
        for (n, (s, head)) in l.iter().enumerate() {
            let at = r(x, y0 + n as f32 * step - 8., w, 16.);
            thin(ui, at, s, if *head { tf } else { sf }, if *head { th.text } else { Col::WHITE.a(0.72) }, k)
        }
        arrow(ui, b.right() - 18., b.cy(), k);
        (hit, whole.clicked)
    }
    fn round(&self, ui: &mut Ui, b: R, sym: &str, on: bool) -> bool {
        self.module(ui, b, b.h / 2.);
        let id = hid(sym, 88);
        let resp = ui.click(id, b);
        let t = ui.anim(hid(sym, 87), on as u8 as f32, 12.);
        if t > 0.01 { ui.c.circle(b.cx(), b.cy(), b.w / 2., Col::WHITE.a(t)) }
        if resp.held { ui.c.circle(b.cx(), b.cy(), b.w / 2., if on { Col::BLACK.a(0.12) } else { Col::WHITE.a(0.12) }) }
        strong(ui, sym, b.cx(), b.cy(), 25., Col::WHITE.a(0.96).mix(rgb(0x0c0c0d), t));
        resp.clicked
    }
    /// What is in the tile of the screen (0) or the sound (1).
    fn slider(&mut self, ui: &mut Ui, b: R, which: u8) {
        let over = ui.over(b);
        let k = ui.anim(hid("cctile", 10 + which as usize), over as u8 as f32, 18.);
        ui.c.text(r(b.x + 16., b.y + 9., 180., 18.), if which == 0 { "Display" } else { "Sound" }, F(13., SEMI), Col::WHITE, Al::L);
        arrow(ui, b.right() - 19.5, b.y + 18.2, k);
        let y = b.y + 41.6;
        if which == 0 { self.light(ui, b, y, 36., 38.5, k) } else { self.loud(ui, b, y, true, k) }
        // beside the line it leads on to more
        if ui.click(hid("cctile", which as usize), b).clicked && self.page.is_none() { self.page = Some(which) }
    }
    fn light(&mut self, ui: &mut Ui, b: R, y: f32, a: f32, z: f32, k: f32) {
        let Some(mut v) = ui.cx.sys.brightness else { ui.c.text(r(b.x + 16., y - 9., b.w - 32., 18.), "Not adjustable on this display", F(12., REG), Col::WHITE.a(0.6), Al::L); return };
        dim(ui, b.x + a - 13.5, y);
        ui.c.sym_w("*sun", b.right() - z + 14., y, 18., Col::WHITE, 2.4);
        if line(ui, hid("cc-br", 0), b.x + a, b.right() - z, y, &mut v, k) {
            ui.cx.sys.brightness = Some(v);
            ui.cx.send(Cmd::Brightness(v))
        }
    }
    fn loud(&mut self, ui: &mut Ui, b: R, y: f32, disc: bool, k: f32) {
        let s = ui.cx.sys.clone();
        if !s.audio { ui.c.text(r(b.x + 16., y - 9., b.w - 32., 18.), "No output device", F(12., REG), Col::WHITE.a(0.6), Al::L); return }
        let mut v = if s.muted { 0. } else { s.volume };
        let end = if disc { b.right() - 79. } else { b.right() - 40. };
        let m = ui.click(hid("ccmute", 0), R::center(b.x + 20.8, y, 24., 22.));
        ui.c.sym_w(if s.muted { "*volume-x" } else { "*volume" }, b.x + 21.8, y, 17., Col::WHITE, 2.2);
        ui.c.sym_w("*volume-2", end + 17., y, 19., Col::WHITE, 2.2);
        if m.clicked { ui.cx.sys.muted = !s.muted; ui.cx.send(Cmd::Mute(!s.muted)) }
        if line(ui, hid("cc-vol", 0), b.x + 33.5, end, y, &mut v, k) {
            ui.cx.sys.volume = v;
            if ui.cx.sys.muted { ui.cx.sys.muted = false; ui.cx.send(Cmd::Mute(false)) }
            ui.cx.send(Cmd::Volume(v))
        }
        if disc {
            let d = R::center(b.right() - 28., y, 26., 26.);
            let o = ui.click(hid("ccout", 0), d);
            ui.c.circle(d.cx(), d.cy(), 13., Col::WHITE.a(if o.held { 0.34 } else { 0.22 }));
            ui.c.sym_w("speaker", d.cx(), d.cy(), 15., Col::WHITE, 2.1);
            if o.clicked { self.page = Some(1) }
        }
    }
    fn tiles(&mut self, ui: &mut Ui, q: R, gone: bool) {
        let th = ui.cx.th.clone();
        let u = (q.w - 3. * G) / 4.;
        let two = u * 2. + G;
        let cell = |c: usize, rw: usize, w: f32, h: f32| r(q.x + c as f32 * (u + G), q.y + rw as f32 * (u + G), w, h);
        if self.using {
            // who is looking at the screen right now
            let f = F(13., SEMI);
            let w = measure("Screenshot", f) + 42.;
            let b = R::center(q.cx(), q.y - 24., w, 24.);
            self.module(ui, b, 12.);
            ui.c.circle(b.x + 18., b.cy(), 7.6, rgb(0x5e5ce6));
            ui.c.circle(b.x + 18., b.cy(), 3., Col::WHITE);
            ui.c.text(r(b.x + 30., b.y, b.w, b.h), "Screenshot", f, Col::WHITE, Al::L);
            if ui.click(hid("ccusing", 0), b).clicked { ui.cx.send(Cmd::Shot("stop".into())) }
        }
        for (i, (sym, n, s, on, c)) in Self::conn(ui).into_iter().enumerate() {
            let (hit, open) = self.wide(ui, cell(0, i, two, u), sym, n, &s, on, th.accent);
            if hit { Self::toggle_conn(ui, i, c) }
            if open {
                let at = q.x + 60.;
                if n == "Wi-Fi" { ui.cx.send(Cmd::Show(Popup::Networks(at))) } else { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::Settings(if i == 0 { "Network" } else { "Bluetooth" }.into())) }
            }
        }
        let b = cell(2, 0, two, two);
        self.module(ui, b, 28.);
        self.song(ui, b);
        let (hit, open) = self.wide(ui, cell(0, 2, two, u), "send", "Simple Drop", "Nearby", true, th.accent);
        if hit || open { ui.cx.send(Cmd::Dismiss); ui.cx.send(if hit { Cmd::App("drop".into(), String::new()) } else { Cmd::Settings("Simple Drop & Continuity".into()) }) }
        if self.round(ui, cell(2, 2, u, u), "panels-top-left", ui.cx.cfg.stage) { ui.cx.cfg.stage = !ui.cx.cfg.stage }
        if self.round(ui, cell(3, 2, u, u), "copy", false) { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::Show(Popup::MissionControl)) }
        if self.round(ui, cell(0, 3, u, u), "contrast", th.dark || ui.cx.cfg.mode == Mode::Dark) { Self::dark(ui) }
        if self.round(ui, cell(1, 3, u, u), "dock", ui.cx.cfg.dock_autohide) { ui.cx.cfg.dock_autohide = !ui.cx.cfg.dock_autohide }
        let on = ui.cx.cfg.quiet();
        let (hit, open) = self.wide(ui, cell(2, 3, two, u), "*moon", &focus_name(&ui.cx.cfg), if on { "On" } else { "" }, on, rgb(0x5e5ce6));
        if hit { ui.cx.cfg.hush() }
        if open { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::Settings("Focus".into())) }
        for n in 0..2 {
            let b = cell(0, 4 + n, q.w, u);
            if gone && self.shown == n as u8 { continue }
            self.module(ui, b, 26.);
            self.slider(ui, b, n as u8)
        }
        self.extras(ui, r(q.x, q.y + 6. * (u + G), q.w, u), u, G)
    }
    fn song(&mut self, ui: &mut Ui, q: R) {
        let md = ui.cx.sys.media.clone();
        let ar = r(q.x + 14., q.y + 14., 40., 40.);
        match md.as_ref().and_then(|m| m.art.clone()) {
            Some(p) => ui.c.cover(&p, ar, 10.),
            None => {
                ui.c.rr(ar, 10., Col::WHITE.a(0.10));
                ui.c.rr(R::center(ar.cx(), ar.cy(), 20., 20.), 5., Col::WHITE);
                ui.c.sym_w("*music", ar.cx(), ar.cy(), 13., rgb(0x1c1c1e), 2.2)
            }
        }
        match &md {
            Some(m) => {
                let (tf, sf) = (F(13., SEMI), F(12., REG));
                let w = q.w - 26.;
                ui.c.text(r(q.x + 14., q.y + 61., w, 17.), &crate::tongue::own(&fit(&m.title, tf, w, false)), tf, Col::WHITE, Al::L);
                ui.c.text(r(q.x + 14., q.y + 77., w, 16.), &crate::tongue::own(&fit(&m.artist, sf, w, false)), sf, Col::WHITE.a(0.72), Al::L)
            }
            None => ui.c.text(r(q.x + 14., q.y + 70., q.w - 28., 18.), "Music", F(13.5, SEMI), Col::WHITE, Al::L),
        };
        let y = q.y + 112.;
        let can = md.is_some();
        for (n, x, c) in [(0, 29., Cmd::Prev), (1, 70., Cmd::PlayPause), (2, 111., Cmd::Next)] {
            let k = ui.click(hid("ccsong", n), R::center(q.x + x, y, 34., 34.));
            let ink = Col::WHITE.a(if n == 1 { 0.96 } else if can { 0.9 } else { 0.42 } * if k.held { 0.6 } else { 1. });
            match n {
                1 => ui.c.sym_w(if md.as_ref().is_some_and(|m| m.playing) { "*pause" } else { "*play" }, q.x + x, y, 24., ink, 1.6),
                n => skip(ui, q.x + x, y, n as f32 - 1., ink),
            }
            if k.clicked { if can { ui.cx.send(c) } else if n == 1 { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::App("music".into(), String::new())) } }
        }
    }
    fn outs(ui: &Ui) -> (usize, usize) { (ui.cx.sys.outputs.len().min(5), if crate::plat::mac() { 0 } else { ui.cx.sys.voices.len().min(5) }) }
    /// How tall the panel is that a tile grows into.
    fn tall(&self, ui: &Ui) -> f32 {
        if self.shown == 0 { return 197. }
        let (o, v) = Self::outs(ui);
        118. + if o > 0 { 26. + o as f32 * 34. } else { 0. } + if v > 0 { 30. + v as f32 * 36. } else { 0. }
    }
    fn panel(&mut self, ui: &mut Ui, p: R) {
        let rule = |ui: &mut Ui, y: f32| ui.c.rect(r(p.x + 14., y, p.w - 28., 0.7), Col::WHITE.a(0.13));
        let head = ui.click(hid("cchead", 0), r(p.x, p.y, p.w, 46.));
        let name = ["Display", "Sound"][self.shown as usize];
        ui.c.text(r(p.x + 14., p.y + 12., 200., 18.), name, F(13.5, SEMI), Col::WHITE, Al::L);
        let sub = if self.shown == 0 { let (w, h) = ui.cx.screen; let s = ui.cx.scale; format!("{} × {}", (w * s).round(), (h * s).round()) } else { ui.cx.sys.outputs.iter().find(|o| o.2).map(|o| crate::tongue::own(&o.1).to_string()).unwrap_or_default() };
        ui.c.text(r(p.x + 14., p.y + 27.5, p.w - 60., 16.), &sub, F(12., REG), Col::WHITE.a(0.42), Al::L);
        ui.c.sym_w("chevron-right", p.right() - 17.6, p.y + 28., 17., Col::WHITE.a(if head.hover { 1. } else { 0.85 }), 2.);
        if head.clicked { self.page = None }
        let foot = r(p.x, p.bottom() - 34., p.w, 34.);
        if self.shown == 0 {
            self.light(ui, p, p.y + 59.6, 36.5, 37.5, 1.);
            for (n, (sym, name)) in [("contrast", "Dark Mode"), ("sunset", "Night Light"), ("airplay", "Mirroring")].into_iter().enumerate() {
                let (x, y) = (p.x + [52.3, 153.8, 255.3][n], p.y + 100.7);
                let on = n == 0 && ui.cx.th.dark;
                let k = ui.click(hid("ccdisp", n), r(x - 40., y - 20., 80., 72.));
                let t = ui.anim(hid("ccdisp", 10 + n), on as u8 as f32, 12.);
                ui.c.circle(x, y, 18., Col::WHITE.a(if k.held { 0.32 } else { 0.22 }).mix(Col::WHITE, t));
                strong(ui, sym, x, y, 19., Col::WHITE.mix(rgb(0x0c0c0d), t));
                ui.c.text(r(x - 48., y + 22., 96., 16.), name, F(12., SEMI), Col::WHITE.a(0.96), Al::C);
                if n == 0 { ui.c.text(r(x - 48., y + 36.5, 96., 16.), if on { "On" } else { "Off" }, F(12., REG), Col::WHITE.a(0.45), Al::C); }
                if k.clicked { match n { 0 => Self::dark(ui), _ => { ui.cx.send(Cmd::Dismiss); ui.cx.send(if n == 1 { Cmd::Uri("ms-settings:nightlight".into()) } else { Cmd::Keys(vec![0x5B, b'K']) }) } } }
            }
        } else {
            self.loud(ui, p, p.y + 59.6, false, 1.);
            let (o, v) = Self::outs(ui);
            let mut y = p.y + 80.;
            if o > 0 {
                ui.c.text(r(p.x + 14., y, 200., 16.), "Output", F(12., SEMI), Col::WHITE.a(0.45), Al::L);
                y += 21.;
                for (n, (id, name, on)) in ui.cx.sys.outputs.clone().into_iter().take(o).enumerate() {
                    let k = ui.click(hid("ccput", n), r(p.x + 6., y, p.w - 12., 34.));
                    ui.c.circle(p.x + 27., y + 17., 13., if on { Col::WHITE } else { Col::WHITE.a(if k.held { 0.32 } else { 0.22 }) });
                    ui.c.sym_w("speaker", p.x + 27., y + 17., 15., if on { ui.cx.th.accent } else { Col::WHITE }, 2.1);
                    ui.c.text(r(p.x + 48., y, p.w - 62., 34.), &crate::tongue::own(&fit(&name, F(13., MED), p.w - 66., false)), F(13., MED), Col::WHITE, Al::L);
                    if k.clicked && !on { for q in &mut ui.cx.sys.outputs { q.2 = q.0 == id } ui.cx.send(Cmd::Output(id)) }
                    y += 34.
                }
                y += 5.
            }
            if v > 0 {
                ui.c.text(r(p.x + 14., y + 4., 200., 16.), "Apps", F(12., SEMI), Col::WHITE.a(0.45), Al::L);
                y += 25.;
                for x in ui.cx.sys.voices.clone().iter().take(v) { super::super::settings::multi::voice(ui, r(p.x + 14., y, p.w - 28., 36.), x, 104.); y += 36. }
            }
        }
        rule(ui, foot.y);
        let k = ui.click(hid("ccfoot", self.shown as usize), foot);
        ui.c.text(r(foot.x + 14., foot.y, foot.w - 28., foot.h), if self.shown == 0 { "Display Settings…" } else { "Sound Settings…" }, F(13., MED), Col::WHITE.a(if k.hover { 1. } else { 0.9 }), Al::L);
        if k.clicked { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::Settings(if self.shown == 0 { "Displays" } else { "Sound" }.into())) }
    }
}
