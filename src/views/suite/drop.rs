//! Simple Drop: files for another PC nearby, or for a phone.
use super::*;
use crate::handoff::{self as hand, Deal, Near, Phone, Stage};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

#[derive(Default)]
pub struct Drops {
    files: Vec<PathBuf>,
    size: u64,
    count: usize,
    seen: u64,
    phone: Option<Phone>,
    /// Words for the phone, being written
    say: String,
    code: Option<(usize, Vec<bool>)>,
    wrong: String,
    t: f32,
    /// Made up, for pictures
    near: Vec<Near>,
    deals: Vec<Deal>,
    ask: Option<Deal>,
    posed: bool,
}
fn count(n: usize) -> String { if n == 1 { "1 file".into() } else { format!("{n} files") } }
/// What is on its way, in a few words.
fn what(d: &Deal) -> String {
    let top = |s: &str| s.split('/').next().unwrap_or(s).to_string();
    let first = d.files.first().map(|f| top(&f.0)).unwrap_or_default();
    if d.files.iter().all(|f| top(&f.0) == first) { first } else { count(d.files.len()) }
}
impl Drops {
    pub fn new(what: &str) -> Drops {
        let mut d = Drops::default();
        hand::look(true);
        d.take(what);
        d
    }
    fn take(&mut self, what: &str) {
        if let Some(l) = what.strip_prefix("files:") { self.pick(l.split('|').filter(|p| !p.is_empty()).map(PathBuf::from).collect()) }
        if what == "phone" { self.call() }
    }
    fn pick(&mut self, l: Vec<PathBuf>) {
        for p in l { if !self.files.contains(&p) { self.files.push(p) } }
        self.weigh()
    }
    fn weigh(&mut self) {
        let l = hand::gather(&self.files);
        (self.count, self.size) = (l.len(), l.iter().map(|f| f.2).sum());
        if let Some(p) = &self.phone { *p.give.lock().unwrap() = self.files.clone() }
    }
    fn call(&mut self) {
        match Phone::open(self.files.clone()) {
            Ok(p) => { self.code = hand::squares(&p.url); self.phone = Some(p); self.wrong.clear() }
            Err(e) => self.wrong = e,
        }
    }
    fn people(&self) -> Vec<Near> { if self.posed { self.near.clone() } else { hand::near() } }
    fn list(&self) -> Vec<Deal> { if self.posed { self.deals.clone() } else { hand::deals() } }
}
fn pc(ui: &mut Ui, x: f32, y: f32, k: f32, laptop: bool, hue: u32, alpha: f32) {
    let c = rgb(hue);
    ui.c.shadow(R::center(x, y, 2. * k, 2. * k), k, 10., 3., Col::BLACK.a(0.16 * alpha));
    ui.c.push(R::center(x, y, 2. * k + 4., 2. * k + 4.), alpha);
    ui.c.rr_grad(R::center(x, y, 2. * k, 2. * k), k, c.mix(Col::WHITE, 0.24), c.mix(Col::BLACK, 0.04), false);
    ui.c.sym_w(if laptop { "laptop" } else { "monitor" }, x, y, k * 0.92, Col::WHITE, 1.9);
    ui.c.pop()
}
/// Everybody gets a color of their own, the same each time.
fn hue(id: &str) -> u32 { super::HUES[id.bytes().fold(5usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 7].1 }

impl Tool for Drops {
    fn act(&mut self, _cx: &mut Cx, what: &str) {
        match what {
            "ask" => {}
            "none" => hand::hide(),
            "soon" => { if let Err(e) = hand::show(Some(Duration::from_secs(600))) { self.wrong = e } }
            "all" => { if let Err(e) = hand::show(None) { self.wrong = e } }
            w => self.take(w),
        }
    }
    fn fresh(&mut self) -> bool { let n = hand::TURN.load(Relaxed); if n != self.seen { self.seen = n; true } else { false } }
    fn bye(&mut self) { hand::look(false); self.phone = None }
    fn pretend(&mut self) {
        let one = |id: &str, name: &str, laptop| Near { id: id.into(), name: name.into(), laptop, at: ([127, 0, 0, 1], 1).into(), seen: std::time::Instant::now() };
        self.posed = true;
        self.near = vec![one("a", "Living Room", false), one("bb", "Travel Laptop", true), one("c", "Studio", false)];
        let deal = |n, out, who: &str, f: &str, stage, done| Deal { n, out, who: who.into(), files: vec![(f.into(), 100)], code: "4821".into(), stage, done, all: 100, put: vec![] };
        self.deals = vec![deal(1, true, "Travel Laptop", "Holiday Film.mp4", Stage::Going, 62), deal(2, false, "Studio", "Poster.png", Stage::Done, 100)];
        if std::env::var("SS_RUN").as_deref() == Ok("ask") { self.ask = Some(Deal { files: vec![("Lake.jpg".into(), 1), ("Hills.jpg".into(), 1), ("Boat.jpg".into(), 12_400_000)], all: 12_400_002, ..deal(3, false, "Travel Laptop", "", Stage::Asking, 0) }) }
        if std::env::var("SS_RUN").as_deref() == Ok("phone") { self.code = hand::squares("http://192.168.0.20:51000/6d1f0c2b9a7e4d5538f1a0c2/") }
        (self.count, self.size, self.files) = (2, 48_300_000, vec!["Holiday Film.mp4".into(), "Notes.pdf".into()]);
    }
    fn has_sheet(&self) -> bool { self.phone.is_some() || (self.posed && self.code.is_some()) || self.ask.is_some() || (!self.posed && hand::question().is_some()) }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let q = k.q;
        super::top(ui, q, k.bar);
        super::name(ui, q.x + k.left.max(16.) + 6., q, 220., "Simple Drop", "");
        let mut x = q.right() - k.right - 12.;
        if let Some(i) = super::group(ui, &mut x, k.cy, "dr-bar", &[("smartphone", true), ("plus", true)]) {
            if i == 0 { self.call() } else { ui.cx.send(Cmd::App("suite-picks".into(), "drop\nAll files\n*.*".into())) }
        }
        let deals = self.list();
        let foot = 74.;
        let low = deals.len().min(3) as f32 * 52. + if deals.is_empty() { 0. } else { 14. };
        let v = r(q.x, q.y + k.bar, q.w, q.h - k.bar - foot - low);
        // ---- this PC, with waves going out while it looks around, and who is there
        let near = self.people();
        let (cx, cy) = (v.cx(), v.bottom() - 62.);
        ui.c.push(v, 1.);
        let calm = ui.cx.cfg.calm();
        if !calm { self.t += ui.dt; ui.m.animating = true }
        for i in 0..4 {
            let u = ((self.t * 0.16 + i as f32 / 4.) % 1.).max(if calm { (i as f32 + 1.) / 5. } else { 0. });
            ui.c.ring(cx, cy, 44. + u * v.h * 0.95, 1.4, th.accent.a(0.22 * (1. - u) * (u * 8.).min(1.)))
        }
        ui.c.pop();
        pc(ui, cx, cy, 34., false, 0x7a4fe0, 1.);
        ui.c.text(R::center(cx, cy + 46., 260., 18.), &if self.posed { "This PC".to_string() } else { hand::my_name() }, F(12., SEMI), th.text, Al::C);
        let n = near.len();
        for (i, p) in near.iter().take(9).enumerate() {
            let rows = n.div_ceil(5).max(1);
            let row = i / 5;
            let on = if row + 1 == rows { n - row * 5 } else { 5 };
            let a = (i % 5) as f32 - (on as f32 - 1.) / 2.;
            let t = ui.anim(hid(&p.id, 77), 1., 9.);
            let (x, y) = (cx + a * (v.w - 70.).min(560.) / 5.2 * if on < 4 { 1.35 } else { 1. }, v.y + 62. + row as f32 * 104. + a.abs() * 13. + (1. - t) * 14.);
            let b = R::center(x, y + 10., 104., 100.);
            let o = ui.click(hid(&p.id, 78), b);
            if o.hover { ui.c.rr(b, 18., th.text.a(if o.held { 0.10 } else { 0.05 })) }
            pc(ui, x, y, 31., p.laptop, hue(&p.id), t);
            // how much has gone there already
            if let Some(d) = deals.iter().find(|d| d.out && d.who == p.name && d.stage == Stage::Going) {
                let u = d.done as f32 / d.all.max(1) as f32;
                ui.c.ring(x, y, 36., 3., th.text.a(0.12));
                let e = -std::f32::consts::FRAC_PI_2;
                ui.c.arc(x, y, 36., e, e + u * std::f32::consts::TAU, 3., th.accent)
            }
            ui.c.text(R::center(x, y + 47., 104., 18.), &fit(&crate::tongue::own(&p.name), F(12., SEMI), 100., false), F(12., SEMI), th.text, Al::C);
            if o.clicked {
                if self.files.is_empty() { ui.cx.send(Cmd::App("suite-picks".into(), "drop\nAll files\n*.*".into())) }
                else if !self.posed { hand::give(p, &self.files); self.files.clear(); self.weigh() }
            }
        }
        if n == 0 {
            ui.c.text(R::center(v.cx(), v.y + 56., v.w - 40., 24.), "Looking for PCs Nearby", F(16., SEMI), th.text, Al::C);
            ui.c.para(R::center(v.cx(), v.y + 82., (v.w - 80.).min(380.), 18.), "The other PC has to be in the same network, with Simple Drop open and set to be seen. For a phone, click the phone above.", F(12.4, REG), th.text2, 18., 3, Al::C);
        }
        // ---- what is on its way
        let mut y = v.bottom();
        for d in deals.iter().take(3) {
            let b = r(q.x + 18., y, q.w - 36., 46.);
            ui.c.rr(b, 14., th.text.a(0.05));
            let (s, c) = match d.stage { Stage::Done => ("check", rgb(0x34c759)), Stage::No(_) => ("x", rgb(0xff453a)), _ if d.out => ("arrow-up", th.accent), _ => ("arrow-down", th.accent) };
            ui.c.circle(b.x + 23., b.cy(), 13., c.a(0.16));
            ui.c.sym_w(s, b.x + 23., b.cy(), 15., c, 2.4);
            let w = b.w - 210.;
            ui.c.text(r(b.x + 46., b.y + 6., w, 18.), &fit(&what(d), F(13., SEMI), w, true), F(13., SEMI), th.text, Al::L);
            let how = match &d.stage {
                Stage::Asking if d.code.is_empty() => format!("Asking {}…", d.who),
                Stage::Asking => format!("Waiting for {}, who sees the number {}", d.who, d.code),
                Stage::Going => format!("{} {}, {} of {}", if d.out { "To" } else { "From" }, d.who, crate::plat::size_str(d.done), crate::plat::size_str(d.all)),
                Stage::Done => format!("{} {}", if d.out { "Sent to" } else { "In Downloads, from" }, d.who),
                Stage::No(e) => format!("{}: {e}", d.who),
            };
            ui.c.text(r(b.x + 46., b.y + 23., w + 60., 17.), &fit(&how, F(11.6, REG), w + 60., false), F(11.6, REG), th.text2, Al::L);
            if d.stage == Stage::Going { let u = d.done as f32 / d.all.max(1) as f32; ui.c.rr(r(b.x + 46., b.bottom() - 4.5, (b.w - 64.) * u, 2.5), 1.2, th.accent) }
            let show = d.stage == Stage::Done && !d.out;
            if show && ui.button(hid("dr-show", d.n as usize), r(b.right() - 148., b.cy() - 12., 108., 24.), "Show in Finder", false) {
                if let Some(p) = d.put.first() { ui.cx.send(Cmd::Finder(p.parent().unwrap_or(p).to_string_lossy().into())) }
            }
            let e = R::center(b.right() - 20., b.cy(), 24., 24.);
            let o = ui.click(hid("dr-x", d.n as usize), e);
            if o.hover { ui.c.circle(e.cx(), e.cy(), 11., th.text.a(0.10)) }
            ui.c.sym_w("x", e.cx(), e.cy(), 13., th.text2, 2.4);
            if o.clicked { hand::clear(d.n) }
            y += 52.
        }
        // ---- what is to go, and who may see this PC
        let b = r(q.x, q.bottom() - foot, q.w, foot);
        ui.c.rect(r(b.x, b.y, b.w, 0.7), th.sep);
        if self.files.is_empty() {
            ui.c.text(r(b.x + 20., b.y + 16., 260., 20.), "Nothing chosen yet", F(13., SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 20., b.y + 35., 300., 18.), "Choose files, then click who gets them", F(11.8, REG), th.text2, Al::L);
        } else {
            for i in (0..self.count.min(3)).rev() {
                let p = R::center(b.x + 36. + i as f32 * 5., b.cy() - i as f32 * 3., 30., 38.);
                ui.c.shadow(p, 5., 5., 1.5, Col::BLACK.a(0.18));
                ui.c.rr(p, 5., if th.dark { rgb(0x4a4b50) } else { Col::WHITE });
                if i == 0 { ui.c.sym_w("file", p.cx(), p.cy(), 16., th.accent, 2.) }
            }
            let first = self.files[0].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            ui.c.text(r(b.x + 74., b.y + 16., 210., 20.), &fit(&if self.files.len() == 1 { first } else { count(self.count) }, F(13., SEMI), 210., true), F(13., SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 74., b.y + 35., 160., 18.), &format!("{}, click a PC", crate::plat::size_str(self.size)), F(11.8, REG), th.text2, Al::L);
            let c = r(b.x + 74. + 172., b.y + 34., 44., 20.);
            let o = ui.click(hid("dr-clear", 0), c);
            ui.c.text(c, "Clear", F(11.8, SEMI), if o.held { th.accent.a(0.6) } else { th.accent }, Al::L);
            if o.clicked { self.files.clear(); self.weigh() }
        }
        let (on, left) = if self.posed { (true, Some(Duration::from_secs(520))) } else { hand::seen() };
        let t = if !on { "Nobody".into() } else { left.map_or("Everybody Nearby".into(), |d| format!("Everybody, {} min", d.as_secs().div_ceil(60))) };
        ui.c.text(r(b.right() - 240., b.y + 13., 222., 18.), "Who can see this PC", F(11.8, REG), th.text2, Al::Rt);
        ui.picker(hid("dr-seen", 0), b.right() - 18., b.y + 45., &t, || vec![Item::new("Nobody", super::todo("drop", "none")).on(!on), Item::new("Everybody Nearby for 10 Minutes", super::todo("drop", "soon")).on(on && left.is_some()), Item::new("Everybody Nearby", super::todo("drop", "all")).on(on && left.is_none())]);
        if !self.wrong.is_empty() {
            let w = measure(&self.wrong, F(12., SEMI)) + 28.;
            let p = R::center(q.cx(), v.y + 20., w, 26.);
            ui.c.rr(p, 13., rgb(0xff453a).a(0.14));
            ui.c.text(p, &self.wrong, F(12., SEMI), rgb(0xff453a), Al::C);
            if ui.click(hid("dr-wrong", 0), p).clicked { self.wrong.clear() }
        }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let th = ui.cx.th.clone();
        if let Some(d) = if self.posed { self.ask.clone() } else { hand::question() } {
            let p = super::leaf(ui, k.q, 400., 246., "");
            pc(ui, p.cx(), p.y + 46., 27., false, hue(&d.who), 1.);
            ui.c.text(r(p.x + 24., p.y + 82., p.w - 48., 22.), &fit(&format!("{} wants to give you {}", d.who, what(&d)), F(14.5, BOLD), p.w - 48., false), F(14.5, BOLD), th.text, Al::C);
            ui.c.text(r(p.x + 24., p.y + 104., p.w - 48., 18.), &format!("{}, {}. It goes into Downloads", count(d.files.len()), crate::plat::size_str(d.all)), F(12.2, REG), th.text2, Al::C);
            // the same digits have to be on the other screen
            let c = R::center(p.cx(), p.y + 148., 132., 34.);
            ui.c.rr(c, 12., th.text.a(0.07));
            let s: String = d.code.chars().flat_map(|c| [c, ' ']).collect();
            ui.c.text(c, s.trim(), F(19., BOLD), th.text, Al::C);
            ui.c.text(r(p.x + 24., p.y + 168., p.w - 48., 18.), "Say yes only if they see the same number", F(11.6, REG), th.text2, Al::C);
            let no = ui.button(hid("dr-no", 0), R::center(p.cx() - 56., p.bottom() - 30., 104., 28.), "Decline", false) || ui.key(Key::Esc);
            let yes = ui.button(hid("dr-yes", 0), R::center(p.cx() + 56., p.bottom() - 30., 104., 28.), "Accept", true);
            if no || yes { if self.posed { self.ask = None } else { hand::answer(d.n, yes) } }
            return true;
        }
        let Some((n, sq)) = self.code.clone() else { self.phone = None; return false };
        let p = super::leaf(ui, k.q, 420., 496., "");
        ui.c.text(r(p.x + 24., p.y + 18., p.w - 48., 24.), "Point Your Phone's Camera Here", F(16., BOLD), th.text, Al::C);
        ui.c.para(r(p.x + 40., p.y + 44., p.w - 80., 17.), "It opens a page where you send files or text here, or get what you chose. The phone has to be in your Wi-Fi.", F(12.2, REG), th.text2, 17., 2, Al::C);
        let side = 236.;
        let b = R::center(p.cx(), p.y + 90. + side / 2., side, side);
        ui.c.rr(b, 20., Col::WHITE);
        // whole points on the screen, so a camera sees clean squares
        let u = ((side - 32.) * ui.c.s / n as f32).floor() / ui.c.s;
        let (x0, y0) = (b.cx() - u * n as f32 / 2., b.cy() - u * n as f32 / 2.);
        let ink = rgb(0x1b1430);
        for j in 0..n {
            let mut i = 0;
            while i < n {
                let mut e = i;
                while e < n && sq[j * n + e] { e += 1 }
                if e > i { ui.c.rect(r(x0 + i as f32 * u, y0 + j as f32 * u, (e - i) as f32 * u, u), ink) }
                i = e.max(i) + 1
            }
        }
        let (got, busy) = self.phone.as_ref().map_or((0, 255), |p| (p.got.lock().unwrap().len(), p.busy.load(Relaxed)));
        let heard = if self.posed { Some("https://en.wikipedia.org/wiki/Tea".to_string()) } else { self.phone.as_ref().and_then(|p| p.heard.lock().unwrap().last().cloned()) };
        // ---- words, both ways
        let f = r(p.x + 28., p.bottom() - 100., p.w - 56., 34.);
        ui.field(hid("dr-say", 0), f, &mut self.say, "Text or a link for the phone", F(13., REG), false);
        if self.say.len() > hand::WORDS / 4 { self.say = self.say.chars().take(hand::WORDS / 16).collect() }
        if let Some(p) = &self.phone { let mut s = p.say.lock().unwrap(); if *s != self.say { s.clone_from(&self.say) } }
        if let Some(t) = heard.filter(|_| busy == 255) {
            let c = r(p.x + 28., b.bottom() + 8., p.w - 56., 42.);
            ui.c.rr(c, 13., th.text.a(0.07));
            let link = hand::address_in(&t);
            let right = if link { 138. } else { 74. };
            let l = wrap(&t.replace('\n', " "), F(12., MED), c.w - right - 20., 2);
            for (i, s) in l.iter().enumerate() { ui.c.text(r(c.x + 13., c.cy() - l.len() as f32 * 7.5 + i as f32 * 15., c.w - right - 14., 15.), s, F(12., MED), th.text, Al::L); }
            if ui.button(hid("dr-copy", 0), r(c.right() - right + 8., c.cy() - 13., 58., 26.), "Copy", false) { ui.cx.send(Cmd::CopyText(t.clone())) }
            if link && ui.button(hid("dr-go", 0), r(c.right() - 66., c.cy() - 13., 58., 26.), "Open", false) { ui.cx.send(Cmd::Uri(t.clone())) }
            if ui.button(hid("dr-done", 0), R::center(p.cx(), p.bottom() - 32., 110., 28.), "Done", true) || ui.key(Key::Esc) { self.phone = None; self.code = None; return false }
            return true
        }
        let t = if busy < 255 { format!("Coming in, {busy}%") } else if got > 0 { format!("{} in Downloads", count(got)) } else if self.count > 0 { format!("{} ready for the phone", count(self.count)) } else { "Use it only in a Wi-Fi you trust. It ends when you close this.".into() };
        ui.c.text(r(p.x + 20., b.bottom() + 12., p.w - 40., 20.), &t, F(12., if got > 0 || busy < 255 { SEMI } else { REG }), if got > 0 || busy < 255 { th.text } else { th.text2 }, Al::C);
        if ui.button(hid("dr-done", 0), R::center(p.cx(), p.bottom() - 32., 110., 28.), "Done", true) || ui.key(Key::Esc) { self.phone = None; self.code = None; return false }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_what_is_coming() {
        let d = |l: &[&str]| what(&Deal { n: 1, out: false, who: "A".into(), files: l.iter().map(|n| (n.to_string(), 1)).collect(), code: String::new(), stage: Stage::Asking, done: 0, all: 1, put: vec![] });
        assert_eq!(d(&["a.txt"]), "a.txt");
        assert_eq!(d(&["Trip/a.txt", "Trip/b.txt"]), "Trip");
        assert_eq!(d(&["a.txt", "b.txt", "c.txt"]), "3 files");
    }
}
