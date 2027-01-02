//! “How do you want to open this?” When Windows knows no app for a file, or somebody asks for another one.
//! The sheet follows the rules of the glass it is made of: one piece of glass that floats above everything, nothing of glass
//! on top of it, round corners that share their middle with the sheet's own, and color only on what you will most likely press.
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

pub struct Choose {
    it: Pick,
    at: usize,
    more: bool,
    always: bool,
    face: bool,
}
const W: f32 = 420.;
const ROW: f32 = 48.;
const PAD: f32 = 12.;
/// A sheet that floats: glass in the glass looks, a solid surface in the others, where there was no such thing.
pub fn sheet(ui: &mut Ui, q: R) -> f32 {
    let th = ui.cx.th.clone();
    if th.liquid {
        // large glass lets less through than small glass, so that words on it stay easy to read
        ui.panel(q, 34., Glass { tint: th.glass_menu.tint.a(1.25), ..th.glass_menu });
        return 34.
    }
    let rad = if th.fam == Fam::Mac { th.panel_r.min(11.) } else { th.panel_r.min(26.) };
    ui.c.shadow(q, rad, 44., 14., Col::BLACK.a(0.42));
    ui.c.shadow(q, rad, 2.5, 0., Col::BLACK.a(0.35));
    ui.c.rr(q, rad, Col(th.win.0, th.win.1, th.win.2, 255));
    ui.c.stroke(q, rad, 0.8, th.text.a(0.18));
    rad
}
impl Choose {
    pub fn new(it: Pick) -> Choose { let more = it.apps.iter().all(|a| !a.good); Choose { it, at: 0, more, always: false, face: true } }
    fn shown(&self) -> usize { if self.more { self.it.apps.len() } else { self.it.apps.iter().filter(|a| a.good).count().max(1).min(self.it.apps.len()) } }
    fn rows(&self) -> f32 { (self.shown() as f32).clamp(1., 5.) }
    fn rest(&self) -> bool { !self.more && self.shown() < self.it.apps.len() }
    fn height(&self) -> f32 { 104. + self.rows() * ROW + if self.rest() { 34. } else { 0. } + if self.it.keeps { 46. } else { 8. } + 64. }
    pub fn bounds(&self, cx: &Cx) -> R { let h = self.height(); R::center(cx.screen.0 / 2., (cx.screen.1 * 0.45).max(h / 2. + 34.), W, h).inset(-60.) }
    fn open(&self, cx: &mut Cx) { if let Some(a) = self.it.apps.get(self.at) { cx.send(Cmd::Dismiss); cx.send(Cmd::ChooseWith(self.it.path.clone(), a.how.clone(), self.always && a.keeps)) } }
    pub fn draw(&mut self, ui: &mut Ui) {
        let q = self.bounds(ui.cx).inset(60.);
        let th = ui.cx.th.clone();
        let rad = sheet(ui, q);
        let dot = if self.it.ext.is_empty() { String::new() } else { format!(".{}", self.it.ext) };
        // ---- which file
        if self.face { let a = th.accent; ui.cx.icons.file(ui.c, &self.it.path, &self.it.name, false, r(q.x + 22., q.y + 22., 56., 56.), a) }
        let tx = q.x + 92.;
        let w = q.right() - tx - 22.;
        let t = ui.c.para(r(tx, q.y + 24., w, 20.), "How do you want to open this?", F(16., BOLD), th.text, 20., 2, Al::L);
        ui.c.text(r(tx, q.y + 27. + t, w, 17.), &fit(&self.it.name, F(13., REG), w, true), F(13., REG), th.text2, Al::L);
        let why = if self.it.new { format!("No app is set for {} files yet.", if dot.is_empty() { "such" } else { &dot }) } else { "Opens only this file, unless you say otherwise.".to_string() };
        ui.c.text(r(tx, q.y + 45. + t, w, 16.), &fit(&why, F(11.5, REG), w, true), F(11.5, REG), th.text2, Al::L);
        // ---- the apps: content, so without any glass of its own
        let n = self.shown();
        let l = r(q.x + PAD, q.y + 104., q.w - 2. * PAD, self.rows() * ROW);
        let inner = (rad - PAD).clamp(5., 22.);
        let off = ui.scroll_begin(hid("ch", 0), l, n as f32 * ROW);
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        let mut go = false;
        for i in 0..n {
            let a = self.it.apps[i].clone();
            let y = l.y + i as f32 * ROW - off;
            if y > l.bottom() || y + ROW < l.y { continue }
            let s = r(l.x, y, l.w, ROW);
            let e = ui.click(hid("ch-row", i), s);
            let on = i == self.at;
            if on { ui.c.rr(s.inset(1.), inner, if th.liquid { th.accent.a(0.88) } else { th.accent }) } else if e.hover { ui.c.rr(s.inset(1.), inner, th.text.a(0.07)) }
            let (c1, c2) = if on { (Col::WHITE, Col::WHITE.a(0.78)) } else { (th.text, th.text2) };
            ui.cx.icons.app(ui.c, &a.key, &a.name, &a.icon, r(s.x + 10., s.y + 7., 34., 34.), 1., st, dk);
            let wx = s.right() - s.x - 76.;
            if a.about.is_empty() { ui.c.text(r(s.x + 56., s.y, wx, ROW), &fit(&a.name, F(13.5, MED), wx, true), F(13.5, MED), c1, Al::L); } else {
                ui.c.text(r(s.x + 56., s.y + 7., wx, 18.), &fit(&a.name, F(13.5, MED), wx, true), F(13.5, MED), c1, Al::L);
                ui.c.text(r(s.x + 56., s.y + 25., wx, 15.), &fit(&a.about, F(11., REG), wx, true), F(11., REG), c2, Al::L);
            }
            if e.clicked { if on && e.dbl { go = true } self.at = i }
        }
        ui.scroll_end(hid("ch", 0), l, n as f32 * ROW);
        let mut y = l.bottom();
        if self.rest() {
            let s = r(l.x + 8., y + 5., l.w - 16., 26.);
            let e = ui.click(hid("ch-more", 0), s);
            ui.c.text(s, "More apps", F(12.5, MED), if e.hover { th.text } else { th.accent }, Al::L);
            if e.clicked { self.more = true; ui.m.animating = true }
            y += 34.
        }
        // ---- for good, or only this once
        if self.it.keeps {
            let can = self.it.apps.get(self.at).is_some_and(|a| a.keeps);
            let s = r(q.x + 22., y + 10., q.w - 44., 28.);
            let what = if dot.is_empty() { "Always open such files with this app".to_string() } else { format!("Always open {dot} files with this app") };
            ui.c.text(s, &fit(&what, F(13., REG), s.w - 60., true), F(13., REG), if can { th.text } else { th.text3 }, Al::L);
            if can { self.always = ui.toggle(hid("ch-keep", 0), s.right(), s.cy(), self.always) }
        }
        // ---- the answer: capsules, whose ends share their middle with the corners of the sheet
        if th.liquid { ui.cx.th.ctl_r = 20. }
        self.answer(ui, q, n, go);
        ui.cx.th.ctl_r = th.ctl_r
    }
    fn answer(&mut self, ui: &mut Ui, q: R, n: usize, go: bool) {
        let th = ui.cx.th.clone();
        let bh = if th.fam == Fam::Mac && !th.liquid { 25. } else { 34. };
        let by = q.bottom() - 18. - bh;
        if ui.button(hid("ch-other", 0), r(q.x + 18., by, 132., bh), "Another App…", false) { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::ChooseOther(self.it.path.clone(), self.always)); return }
        let bw = 104.;
        if ui.button(hid("ch-no", 0), r(q.right() - 18. - 2. * bw - 8., by, bw, bh), "Cancel", false) || ui.key(Key::Esc) { ui.cx.send(Cmd::Dismiss); return }
        if ui.key(Key::Down) { self.at = (self.at + 1).min(n.saturating_sub(1)) }
        if ui.key(Key::Up) { self.at = self.at.saturating_sub(1) }
        if !self.it.apps.is_empty() && (ui.button(hid("ch-yes", 0), r(q.right() - 18. - bw, by, bw, bh), "Open", true) || ui.key(Key::Enter) || go) { self.open(ui.cx) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn app(n: &str, good: bool) -> PickApp { PickApp { name: n.into(), good, keeps: true, ..Default::default() } }
    #[test]
    fn good_ones_first_and_all_when_there_are_none() {
        let c = Choose::new(Pick { apps: vec![app("a", true), app("b", false), app("c", false)], ..Default::default() });
        assert!(c.shown() == 1 && c.rest());
        let c = Choose::new(Pick { apps: vec![app("b", false), app("c", false)], ..Default::default() });
        assert!(c.shown() == 2 && !c.rest());
        // without any app there is still a place to say so
        let c = Choose::new(Pick::default());
        assert!(c.shown() == 0 && c.height() > 150.);
    }
}
