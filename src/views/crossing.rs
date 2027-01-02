//! What is asked before an app for the Mac opens: how well it may run, which key is which, and how it should behave.
use crate::config::Fam;
use crate::crossing::*;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub struct Crossing {
    run: MacRun,
    face: Option<Arc<Pixmap>>,
    own: bool,
    game: bool,
    last: Option<usize>,
}
const W: f32 = 540.;
impl Drop for Crossing { fn drop(&mut self) { TRY.store(false, Relaxed); HELD.store(0, Relaxed) } }
impl Crossing {
    pub fn new(run: MacRun) -> Crossing {
        #[cfg(not(target_arch = "wasm32"))]
        let face = crate::images::face(std::path::Path::new(&run.path)).and_then(|b| decode(&b, 256)).map(Arc::new);
        #[cfg(target_arch = "wasm32")]
        let face = None;
        let own = run.way.lay().is_none();
        TRY.store(run.look.chance != Chance::No, Relaxed);
        let game = game(&run.path);
        Crossing { run, face, own, game, last: None }
    }
    fn size(&self) -> (f32, f32) { if self.run.look.chance == Chance::No { (460., 236.) } else { (W, 602.) } }
    pub fn bounds(&self, cx: &Cx) -> R { let (w, h) = self.size(); R::center(cx.screen.0 / 2., (cx.screen.1 * 0.46).max(h / 2. + 34.), w, h).inset(-60.) }
    pub fn draw(&mut self, ui: &mut Ui) {
        let q = self.bounds(ui.cx).inset(60.);
        let th = ui.cx.th.clone();
        super::choose::sheet(ui, q);
        // ---- what it is, and how well it may run
        let i = r(q.x + 24., q.y + 22., 56., 56.);
        if let Some(p) = &self.face { ui.c.image(p, i, 1.) } else {
            ui.c.rr_grad(i.inset(2.), 13f32.min(th.ctl_r + 6.), th.accent.mix(Col::WHITE, 0.3), th.accent, false);
            ui.c.sym_w(if std::path::Path::new(&self.run.path).extension().is_some_and(|e| e == "app") { "app-window" } else { "terminal" }, i.cx(), i.cy(), 30., Col::WHITE, 1.8)
        }
        let tx = i.right() + 16.;
        let no = self.run.look.chance == Chance::No;
        let n = self.run.name.clone();
        ui.c.text(r(tx, i.y - 1., q.right() - tx - 20., 22.), &fit(&if no { format!("“{n}” can't run here yet") } else { format!("Open “{n}”?") }, F(17., BOLD), q.right() - tx - 24., true), F(17., BOLD), th.text, Al::L);
        let (c, word) = match self.run.look.chance { Chance::Good => (rgb(0x34c759), "Made for the Mac. "), Chance::Some => (rgb(0xffb300), "Made for the Mac. "), _ => (rgb(0xff5a4e), "Made for the Mac. ") };
        ui.c.circle(tx + 5., i.y + 33.5, 4., c);
        ui.c.para(r(tx + 15., i.y + 25., q.right() - tx - 38., 16.), &format!("{word}{}", self.run.look.why), F(12.5, REG), th.text2, 16., 4, Al::L);
        let bh = if th.fam == Fam::Mac && !th.liquid { 25. } else { 32. };
        let by = q.bottom() - 20. - bh;
        let inside = std::path::Path::new(&self.run.path).is_dir();
        if inside && ui.button(hid("mx-in", 0), r(q.x + 22., by, 104., bh), "Look Inside", false) { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::Finder(self.run.path.clone())); return }
        // a program made for this PC is the better one, so that is said first; whether to open this one is theirs to decide
        let g = r(q.x + 22., i.y + 72., q.w - 44., 42.);
        ui.c.rr(g, 11f32.min(th.pane_r.max(4.)), th.accent.a(if th.dark { 0.24 } else { 0.11 }));
        ui.c.sym_w("monitor", g.x + 22., g.cy(), 18., th.accent, 1.9);
        let known = !self.run.win.is_empty();
        let bw = if known { 96. } else { 112. };
        ui.c.para(r(g.x + 42., g.cy() - 14., g.w - 42. - bw - 20., 14.), &if known { format!("{n} is made for Windows too, and runs better that way.") } else { "If it's made for Windows too, get that one: it runs better.".into() }, F(11.5, MED), th.text, 14., 2, Al::L);
        if ui.button(hid("mx-win", 0), r(g.right() - bw - 7., g.cy() - 13., bw, 26.), if known { "Get It…" } else { "Look for It…" }, false) {
            let to = if known { self.run.win.clone() } else { format!("https://www.google.com/search?q={}", web(&format!("{n} for Windows official site"))) };
            ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::Uri(to)); return
        }
        if no { if ui.button(hid("mx-ok", 0), r(q.right() - 22. - 104., by, 104., bh), "OK", true) || ui.key(Key::Esc) || ui.key(Key::Enter) { ui.cx.send(Cmd::Dismiss) } return }

        // ---- which key is which
        let x = q.x + 22.;
        let w = q.w - 44.;
        let y = q.y + 160.;
        ui.c.text(r(x + 2., y, w, 18.), "Which key is which", F(13., BOLD), th.text, Al::L);
        let names = [LAYS[0].0, LAYS[1].0, LAYS[2].0, "My Own"];
        let at = if self.own { 3 } else { self.run.way.lay().unwrap_or(3) };
        if let Some(k) = ui.segmented(hid("mx-lay", 0), r(x, y + 24., w, 28.), &names, at, false) {
            self.own = k == 3;
            if k < 3 { self.run.way.keys = LAYS[k].1 }
        }
        let g = r(x, y + 62., w, 148.);
        let pr = th.pane_r.clamp(0., 14.);
        ui.c.rr(g, pr, th.group);
        ui.c.stroke(g, pr, 0.8, th.pane_line);
        let held = HELD.load(Relaxed);
        ui.m.blink = true;
        ui.m.pace = 0.04;
        // the lowest row of a keyboard; the last key is drawn with a broken line, since many keyboards don't have it
        let kh = 64.;
        let ky = g.y + 14.;
        let (a, b, gap) = (78., 74., 6.);
        let space = g.w - 24. - a - b - b - 92. - 4. * gap;
        let mut kx = g.x + 12.;
        for (pc, slot, kw) in [("Ctrl", 0usize, a), ("Win", 2, b), ("Alt", 1, b), ("", 9, space), ("Right Ctrl", 3, 92.)] {
            let k = r(kx, ky, kw, kh);
            kx += kw + gap;
            let cap = if th.dark { Col::WHITE.a(0.13) } else { Col::WHITE };
            if slot == 9 { ui.c.rr(k, 8., cap.a(if th.dark { 0.07 } else { 0.7 })); ui.c.stroke(k, 8., 0.8, th.text.a(0.1)); ui.c.text(k, "Space", F(11., REG), th.text2, Al::C); continue }
            let on = held >> slot & 1 != 0;
            if on { self.last = Some(slot) }
            let mk = self.run.way.keys[slot];
            let e = if self.own { ui.click(hid("mx-key", slot), k) } else { Resp::default() };
            if e.clicked { self.turn(slot); self.last = Some(slot) }
            if slot != 3 { ui.c.shadow(k, 8., 3., 1., Col::BLACK.a(0.16)) }
            ui.c.rr(k, 8., if on { th.accent } else if slot == 3 { cap.a(if th.dark { 0.05 } else { 0.35 }) } else if e.hover { cap.mix(th.accent, 0.1) } else { cap });
            if slot == 3 { for (p, l, tall) in edges(k) { let mut t = 0.; while t < l { let d = 4f32.min(l - t); ui.c.rect(if tall { r(p.0, p.1 + t, 0.9, d) } else { r(p.0 + t, p.1, d, 0.9) }, th.text.a(0.28)); t += 7.5 } } } else { ui.c.stroke(k, 8., 0.8, th.text.a(0.12)) }
            let (ink, soft) = if on { (Col::WHITE, Col::WHITE.a(0.85)) } else { (th.text, th.text2) };
            ui.c.text(r(k.x + 8., k.y + 6., k.w - 12., 13.), pc, F(10.5, MED), soft, Al::L);
            ui.c.text(r(k.x, k.y + 18., k.w, 24.), mk.sign(), F(if mk == MacKey::Fn { 15. } else { 19. }, MED), ink, Al::C);
            ui.c.text(r(k.x, k.y + 43., k.w, 15.), mk.name(), F(11.5, BOLD), ink, Al::C);
        }
        ui.c.text(r(g.right() - 104., ky + kh + 3., 92., 13.), "if you have one", F(10., REG), th.text2, Al::C);
        ui.c.text(r(g.x + 14., ky + kh + 3., 300., 13.), if self.own { "Click a key to change what it does." } else { "Press one of these keys to see what it does." }, F(10.5, REG), th.text2, Al::L);
        let way = &self.run.way;
        let says = match self.last {
            Some(s) => { let pc = ["Ctrl", "Alt", "Win", "right Ctrl"][s]; match way.keys[s] { MacKey::Command => format!("Your {pc} key is ⌘ Command. Hold it with C to copy, V to paste and Q to quit the app."), MacKey::Option => format!("Your {pc} key is ⌥ Option. With the arrow keys it jumps from word to word."), MacKey::Control => format!("Your {pc} key is ⌃ Control. Mac apps rarely use it, except in a terminal."), MacKey::Fn => format!("Your {pc} key is fn. You rarely need it: Home, End, Page Up and Page Down work by themselves.") } }
            None => format!("⌘ Command is your {} key, and ⌃ Control is your {} key.", way.on(MacKey::Command).unwrap_or("?"), way.on(MacKey::Control).unwrap_or("?")),
        };
        ui.c.para(r(g.x + 14., g.bottom() - 40., g.w - 28., 16.), &says, F(12.5, MED), th.text, 16., 2, Al::L);

        // ---- how it should behave
        let y = g.bottom() + 16.;
        ui.c.text(r(x + 2., y, 120., 26.), "Look", F(13., REG), th.text, Al::L);
        if let Some(k) = ui.segmented(hid("mx-look", 0), r(q.right() - 22. - 290., y, 290., 26.), &["Automatic", "Light", "Dark"], self.run.way.look as usize, false) { self.run.way.look = k as u8 }
        for (k, t, s) in [(0, "Keep it open after its last window closes", "As on a Mac. Otherwise it quits, so it doesn't go on running unseen."), (1, "Open it right away next time", "To see this again, right-click the app and choose Mac App Options.")] {
            let c = y + 50. + k as f32 * 40.;
            let e = ui.click(hid("mx-tick", k), r(x, c - 13., w, 38.));
            let v = if k == 0 { &mut self.run.way.stay } else { &mut self.run.way.quiet };
            if e.clicked { *v ^= true }
            let v = *v;
            ui.check(x + 2., c, v, e.held);
            ui.c.text(r(x + 26., c - 10., w - 30., 20.), t, F(13., REG), th.text, Al::L);
            ui.c.text(r(x + 26., c + 8., w - 30., 15.), s, F(11., REG), th.text2, Al::L);
        }
        ui.c.para(r(x + 2., y + 124., w - 4., 14.), if self.game { "For fun and for games you play alone. Games played online may not allow this and could lock your account, so don't sign in to one here." } else { "It can reach your files like any other program. Open it only if you know where it came from." }, F(11., REG), th.text2, 14., 2, Al::L);
        // ---- the answer
        let whole = self.run.way.whole();
        let yes = ui.button(hid("mx-yes", 0), r(q.right() - 22. - 104., by, 104., bh), "Open", whole) || ui.key(Key::Enter);
        if ui.button(hid("mx-no", 0), r(q.right() - 22. - 104. - 10. - 104., by, 104., bh), "Cancel", false) || ui.key(Key::Esc) { ui.cx.send(Cmd::Dismiss) }
        else if yes && whole { ui.cx.send(Cmd::Dismiss); ui.cx.send(Cmd::MacStart(Box::new(self.run.clone()))) }
    }
    /// The next meaning for a key; the key that had it takes the old one, so that none gets lost.
    fn turn(&mut self, s: usize) { let k = &mut self.run.way.keys; let n = k[s].next(); if let Some(o) = k.iter().position(|x| *x == n) { k[o] = k[s] } k[s] = n }
}
/// Words as part of an address.
fn web(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn edges(k: R) -> [((f32, f32), f32, bool); 4] { [((k.x + 6., k.y), k.w - 12., false), ((k.x + 6., k.bottom() - 0.9), k.w - 12., false), ((k.x, k.y + 6.), k.h - 12., true), ((k.right() - 0.9, k.y + 6.), k.h - 12., true)] }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_in_an_address() { assert_eq!(web("Möwe & Co"), "M%C3%B6we%20%26%20Co") }
    #[test]
    fn own_keys_never_lose_one() {
        let mut c = Crossing { run: MacRun::default(), face: None, own: true, game: false, last: None };
        for i in 0..40 { c.turn(i * 7 % 4); let mut k = c.run.way.keys.to_vec(); k.sort(); k.dedup(); assert_eq!(k.len(), 4); assert!(c.run.way.whole()) }
    }
}
