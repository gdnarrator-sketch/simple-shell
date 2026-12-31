//! Headphones under their sign in the bar: how full each side is, their volume, and where the sound goes.
use crate::ears::*;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::collections::HashMap;
use tiny_skia::Pixmap;

const W: f32 = 300.;
const PAD: f32 = 46.;
#[derive(Default)]
pub struct Ears {
    /// The right end of the sign it hangs from
    pub at: f32,
    pics: Pics,
}
/// Our own drawings of what can be connected, made once for each size.
#[derive(Default)]
pub struct Pics(HashMap<(&'static str, bool, u32), std::sync::Arc<Pixmap>>);
impl Pics {
    pub fn draw(&mut self, c: &mut Canvas, what: &'static str, dark: bool, q: R, op: f32) {
        let px = (q.w * c.s).ceil().max(1.) as u32;
        let p = self.0.entry((what, dark, px)).or_insert_with(|| std::sync::Arc::new(picture(what, dark, px)));
        c.image(&p.clone(), q, op)
    }
}
fn picture(what: &str, dark: bool, px: u32) -> Pixmap {
    // white ones on light, graphite ones on dark: they always stand out a little
    let (hi, mid, lo, line) = if dark { ("#6d6f76", "#46484e", "#26272b", "#ffffff") } else { ("#ffffff", "#f1f2f5", "#c9ccd4", "#000000") };
    let body = match what {
        "left" | "right" => {
            // a smooth pebble with a soft tip, turned to the other side for the right ear
            let t = if what == "right" { "translate(100 0) scale(-1 1)" } else { "" };
            format!(r##"<g transform="{t}"><g transform="rotate(-24 50 50)"><rect x="64" y="35" width="24" height="26" rx="11" fill="url(#t)"/><rect x="60" y="38" width="8" height="20" rx="3" fill="#8f939c"/><rect x="16" y="20" width="50" height="60" rx="25" fill="url(#b)" stroke="{line}" stroke-opacity=".10" stroke-width="1"/><ellipse cx="34" cy="38" rx="10" ry="13" fill="#fff" fill-opacity=".35"/><rect x="24" y="52" width="4.5" height="13" rx="2.2" fill="#2b2d33" fill-opacity=".55"/></g></g>"##)
        }
        "case" => format!(r##"<rect x="10" y="23" width="80" height="56" rx="24" fill="url(#b)" stroke="{line}" stroke-opacity=".10" stroke-width="1"/><path d="M10 46h80" stroke="{line}" stroke-opacity=".22" stroke-width="1.4"/><path d="M34 23h32a24 24 0 0 1 21 13c-10-5-64-5-74 0a24 24 0 0 1 21-13z" fill="#fff" fill-opacity=".28"/><circle cx="50" cy="57" r="2.6" fill="#34c759"/>"##),
        "over" => format!(r##"<path d="M19 60C17 26 32 12 50 12s33 14 31 48" fill="none" stroke="url(#b)" stroke-width="9" stroke-linecap="round"/><path d="M19 60C17 26 32 12 50 12s33 14 31 48" fill="none" stroke="{line}" stroke-opacity=".08" stroke-width="10"/><rect x="25" y="50" width="12" height="35" rx="6" fill="#30323a"/><rect x="63" y="50" width="12" height="35" rx="6" fill="#30323a"/><rect x="9" y="46" width="21" height="42" rx="10" fill="url(#b)" stroke="{line}" stroke-opacity=".10"/><rect x="70" y="46" width="21" height="42" rx="10" fill="url(#b)" stroke="{line}" stroke-opacity=".10"/><rect x="13" y="51" width="5" height="24" rx="2.5" fill="#fff" fill-opacity=".35"/>"##),
        _ => format!(r##"<rect x="26" y="9" width="48" height="82" rx="16" fill="url(#b)" stroke="{line}" stroke-opacity=".10"/><circle cx="50" cy="60" r="17" fill="#30323a"/><circle cx="50" cy="60" r="8" fill="#565963"/><circle cx="50" cy="28" r="7" fill="#30323a"/>"##),
    };
    let s = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="b" x1=".2" y1="0" x2=".7" y2="1"><stop offset="0" stop-color="{hi}"/><stop offset=".55" stop-color="{mid}"/><stop offset="1" stop-color="{lo}"/></linearGradient><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5b5e67"/><stop offset="1" stop-color="#2c2e34"/></linearGradient></defs>{body}</svg>"##);
    let mut p = Pixmap::new(px, px).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
    if let Ok(t) = resvg::usvg::Tree::from_str(&s, &resvg::usvg::Options::default()) {
        let k = px as f32 / 100.;
        resvg::render(&t, tiny_skia::Transform::from_scale(k, k), &mut p.as_mut())
    }
    p
}
pub fn paint(v: u8, charging: bool) -> Col {
    if charging || v > 20 { rgb(0x34c759) } else if v > 10 { rgb(0xff9f0a) } else { rgb(0xff3b30) }
}
/// A small battery with its number beside it, in the middle of `x`.
pub fn cell(ui: &mut Ui, x: f32, y: f32, c: Cell) {
    let th = ui.cx.th.clone();
    let Some((v, ch)) = c else {
        ui.c.text(r(x - 40., y - 10., 80., 20.), "–", F(12.5, SEMI), th.text.a(0.4), Al::C);
        return;
    };
    let t = format!("{v}%");
    let tw = measure(&t, F(12.5, SEMI));
    let l = x - (tw + 32.) / 2.;
    ui.c.text(r(l, y - 10., tw + 2., 20.), &t, F(12.5, SEMI), th.text, Al::L);
    let b = r(l + tw + 5., y - 5.5, 23., 11.);
    ui.c.stroke(b, 3.6, 1., th.text.a(0.42));
    ui.c.rr(r(b.right() + 1.2, y - 2., 1.6, 4.), 0.8, th.text.a(0.42));
    let k = b.inset(2.);
    ui.c.rr(r(k.x, k.y, (k.w * v as f32 / 100.).max(2.), k.h), 2., paint(v, ch));
    if ch { ui.c.sym_w("*zap", b.cx(), y, 10., Col::WHITE, 2.) }
}
impl Ears {
    pub fn new(at: f32) -> Ears {
        Ears { at, ..Default::default() }
    }
    fn place(&self, cx: &Cx) -> R {
        let (sw, sh) = cx.screen;
        let y = cx.th.bar_h + 2.;
        r((self.at - W).min(sw - W - 6.).max(6.), y, W, (sh - y - 34.).clamp(200., 460.))
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let q = self.place(cx);
        r(q.x - PAD, cx.th.bar_h, q.w + 2. * PAD, q.h + 36.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = self.place(ui.cx);
        let out = ui.cx.sys.outputs.iter().find(|o| o.2).map(|o| o.1.clone()).unwrap_or_default();
        let gear = ui.cx.sys.gear.clone();
        if ui.key(Key::Esc) { ui.cx.send(Cmd::Dismiss) }
        let Some(g) = worn(&gear, &out).cloned() else { return ui.cx.send(Cmd::Dismiss) };
        let here = out.contains(&g.name);
        let theirs = ui.cx.sys.outputs.iter().find(|o| o.1.contains(&g.name)).map(|o| o.0.clone());
        let rest: Vec<Gear> = gear.iter().filter(|x| x.on && x.id != g.id && x.least().is_some()).take(4).cloned().collect();
        let offer = !here && theirs.is_some();
        let h = 212. + 34. + if offer { 34. } else { 0. } + if g.pair.is_some() { 34. } else { 0. } + if rest.is_empty() { 0. } else { 8. + rest.len() as f32 * 30. } + 68.;
        let p = r(q.x, q.y, W, h);
        ui.panel(p, if th.liquid { 19. } else { 9. }, th.glass_menu);
        let (x, right) = (p.x + 14., p.right() - 14.);
        ui.c.text(r(x, p.y + 11., W - 28., 20.), &fit(&g.name, F(13.5, BOLD), W - 28., false), F(13.5, BOLD), th.text, Al::C);
        ui.c.text(r(x, p.y + 28., W - 28., 18.), if here { "Playing here" } else { "Connected" }, F(11.5, REG), th.text2, Al::C);
        // ---- the things themselves
        let top = p.y + 56.;
        let t = ui.anim(hid("ears-in", 0), 1., 9.);
        let rise = (1. - t) * 12.;
        match (g.kind, g.pair) {
            (Kind::Buds, Some(b)) => {
                // what is in an ear stands a little higher
                for (i, (what, c, up)) in [("left", b.left, b.worn.0), ("right", b.right, b.worn.1)].into_iter().enumerate() {
                    let k = ui.anim(hid("ears-up", i), up as u8 as f32, 10.);
                    let cx = p.x + 62. + i as f32 * 78.;
                    self.pics.draw(ui.c, what, th.dark, R::center(cx, top + 45. - 5. * k + rise, 74., 74.), t * if c.is_some() { 1. } else { 0.35 });
                    cell(ui, cx, top + 106., c);
                    ui.c.text(r(cx - 40., top + 115., 80., 16.), if i == 0 { "Left" } else { "Right" }, F(11., REG), th.text2, Al::C);
                }
                let cx = p.x + W - 66.;
                self.pics.draw(ui.c, "case", th.dark, R::center(cx, top + 46. + rise, 84., 84.), t * if b.case.is_some() { 1. } else { 0.35 });
                cell(ui, cx, top + 106., b.case);
                ui.c.text(r(cx - 40., top + 115., 80., 16.), "Case", F(11., REG), th.text2, Al::C);
            }
            (k, _) => {
                if k == Kind::Buds {
                    for (what, d) in [("left", -36.), ("right", 36.)] { self.pics.draw(ui.c, what, th.dark, R::center(p.cx() + d, top + 47. + rise, 84., 84.), t) }
                } else {
                    self.pics.draw(ui.c, if k == Kind::Over { "over" } else { "speaker" }, th.dark, R::center(p.cx(), top + 48. + rise, 104., 104.), t)
                }
                match g.least() {
                    Some(v) => cell(ui, p.cx(), top + 116., Some((v, false))),
                    None => { ui.c.text(r(x, top + 106., W - 28., 20.), "They don't say how full they are", F(11.5, REG), th.text2, Al::C); }
                }
            }
        }
        let mut y = p.y + 200.;
        let sep = |ui: &mut Ui, y: f32| ui.c.rect(r(x, y - 0.4, right - x, 0.8), th.text.a(0.15));
        // ---- loudness
        let mut v = ui.cx.sys.volume;
        ui.c.sym_w("volume-1", x + 8., y + 12., 15., th.text.a(0.7), 2.);
        ui.c.sym_w("volume-2", right - 8., y + 12., 16., th.text.a(0.7), 2.);
        if ui.slider(hid("ears-vol", 0), r(x + 26., y, right - x - 52., 24.), &mut v) {
            ui.cx.sys.volume = v;
            ui.cx.send(Cmd::Volume(v))
        }
        y += 40.;
        if g.pair.is_some() {
            let b = r(p.x + 7., y, W - 14., 28.);
            let on = ui.cx.cfg.ear_pause;
            let o = ui.click(hid("ears-pause", 0), b);
            if o.hover { ui.c.rr(b, 10.5, th.text.a(0.11)) }
            ui.c.text(r(x, b.y, 220., b.h), "Pause When Taken Out", F(13., REG), th.text, Al::L);
            let k = ui.anim(hid("ears-pause", 1), on as u8 as f32, 16.);
            let s = r(right - 36., b.cy() - 9., 36., 18.);
            ui.c.rr(s, 9., th.text.a(0.16).mix(th.accent, k));
            ui.c.rr(r(s.x + 1.5 + 11. * k, s.y + 1.5, 22., 15.), 7.5, Col::WHITE);
            if o.clicked {
                ui.cx.cfg.ear_pause = !on;
                ui.cx.send(Cmd::ConfigChanged)
            }
            y += 34.
        }
        let line = |ui: &mut Ui, n: usize, y: f32, t: &str| {
            let b = r(p.x + 7., y, W - 14., 28.);
            let o = ui.click(hid("ears-line", n), b);
            if o.hover { ui.c.rr(b, 10.5, th.text.a(if o.held { 0.17 } else { 0.11 })) }
            ui.c.text(r(x, b.y, W - 28., b.h), t, F(13., REG), th.text, Al::L);
            o.clicked
        };
        if let (true, Some(id)) = (offer, theirs) {
            if line(ui, 0, y, "Play Sound Here") { ui.cx.send(Cmd::Output(id)) }
            y += 34.
        }
        if !rest.is_empty() {
            sep(ui, y + 1.);
            y += 8.;
            for g in &rest {
                ui.c.sym_w(g.kind.sym(), x + 9., y + 14., 16., th.text.a(0.75), 2.);
                ui.c.text(r(x + 28., y, 150., 28.), &fit(&g.name, F(12.5, REG), 150., false), F(12.5, REG), th.text, Al::L);
                cell(ui, right - 32., y + 14., g.least().map(|v| (v, false)));
                y += 30.
            }
        }
        sep(ui, y + 1.);
        y += 6.;
        if line(ui, 1, y, "Disconnect") {
            ui.cx.send(Cmd::Gear(g.id.clone(), false));
            ui.cx.send(Cmd::Dismiss)
        }
        y += 30.;
        if line(ui, 2, y, "Bluetooth Settings…") {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(Cmd::Settings("Bluetooth".into()))
        }
    }
}
