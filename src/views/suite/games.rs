//! Games: everything installed in one place, with Game Mode, and two small games for a quiet minute.
use super::*;
use crate::games::{all, Game};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Kept { love: Vec<String>, last: Vec<(String, i64)>, hidden: Vec<String>, best: [u32; 2] }
#[derive(Clone, Copy, PartialEq)]
enum See { All, Recent, Love, Mines, Merge }
type Post = Arc<Mutex<(Option<Vec<Game>>, Vec<(String, Option<Pixmap>)>)>>;
pub struct Games {
    b: Kept,
    l: Vec<Game>,
    see: See,
    find: String,
    post: Post,
    art: HashMap<String, Option<Rc<Pixmap>>>,
    looking: bool,
    mines: Mines,
    merge: Merge,
}
impl Games {
    pub fn new(_: &str) -> Games {
        let g = Games { b: load("games"), l: vec![], see: See::All, find: String::new(), post: Default::default(), art: Default::default(), looking: true, mines: Mines::new(0), merge: Merge::new() };
        let p = g.post.clone();
        std::thread::spawn(move || { let l = all(); p.lock().unwrap().0 = Some(l); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
        g
    }
    fn play(&mut self, ui: &mut Ui, g: &Game) {
        self.b.last.retain(|l| l.0 != g.id);
        self.b.last.insert(0, (g.id.clone(), crate::clock::millis() / 1000));
        self.b.last.truncate(60);
        save("games", &self.b);
        ui.cx.send(if g.start.contains("://") { Cmd::Uri(g.start.clone()) } else { Cmd::Open(g.start.clone()) })
    }
    fn picture(&mut self, g: &Game) -> Option<Rc<Pixmap>> {
        if g.art.is_empty() { return None }
        if let Some(p) = self.art.get(&g.id) { return p.clone() }
        self.art.insert(g.id.clone(), None);
        let (p, id, f) = (self.post.clone(), g.id.clone(), g.art.clone());
        std::thread::spawn(move || { let px = std::fs::read(f).ok().and_then(|b| crate::gfx::decode(&b, 460)); p.lock().unwrap().1.push((id, px)); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
        None
    }
}
impl Tool for Games {
    fn fresh(&mut self) -> bool {
        let mut p = self.post.lock().unwrap();
        let any = p.0.is_some() || !p.1.is_empty();
        if let Some(l) = p.0.take() { (self.l, self.looking) = (l, false) }
        for (k, x) in p.1.drain(..) { self.art.insert(k, x.map(Rc::new)); }
        any
    }
    fn pretend(&mut self) {
        let n = |i: usize, name: &str, from: &str, gb: f32| Game { id: format!("x:{i}"), name: name.into(), from: from.into(), size: (gb * 1e9) as u64, art: format!("{i}"), ..Default::default() };
        self.l = vec![n(0, "Fern Tycoon", "Steam", 2.1), n(1, "Kelp Run", "Epic Games", 14.), n(2, "Low Orbit Racing", "Steam", 41.), n(3, "Night Bus", "GOG", 0.8), n(4, "Paper Harbor", "Steam", 6.4), n(5, "Quiet Mountain", "Steam", 22.)];
        for (i, k) in ["golden", "kelp", "tahoe", "monterey", "bigsur", "ventura"].iter().enumerate() { self.art.insert(format!("x:{i}"), Some(Rc::new(crate::wallpaper::draw(k, i % 2 == 1, 300, 450)))); }
        self.b.love = vec!["x:1".into()];
        self.b.last = vec![("x:2".into(), crate::clock::millis() / 1000 - 7200)];
        self.looking = false;
        self.merge.t = [2, 4, 8, 2, 16, 64, 4, 0, 128, 256, 32, 2, 512, 0, 4, 0];
        self.merge.score = 3120;
        self.mines.open(40, 7);
        self.mines.flag[3] = true
    }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "love" => { if self.b.love.iter().any(|l| l == v) { self.b.love.retain(|l| l != v) } else { self.b.love.push(v.into()) } save("games", &self.b); }
            "hide" => { if self.b.hidden.iter().any(|l| l == v) { self.b.hidden.retain(|l| l != v) } else { self.b.hidden.push(v.into()) } save("games", &self.b); }
            "see" => self.see = match v { "mines" => See::Mines, "merge" => See::Merge, _ => See::All },
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let sw = 206.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let mut y = k.q.y + 54.;
        for (i, (s, n, v)) in [("gamepad", "All Games", See::All), ("clock", "Played Lately", See::Recent), ("heart", "Favorites", See::Love)].into_iter().enumerate() {
            if row(ui, hid("gm-s", i), r(p.x + 10., y, p.w - 20., 30.), s, th.accent, n, "", self.see == v).clicked { self.see = v }
            y += 31.
        }
        y += 10.;
        heading(ui, p.x + 18., y, 150., "A Quiet Minute");
        y += 22.;
        for (i, (s, n, v)) in [("bomb", "Mines", See::Mines), ("grid-2x2", "Merge", See::Merge)].into_iter().enumerate() {
            if row(ui, hid("gm-q", i), r(p.x + 10., y, p.w - 20., 30.), s, th.accent, n, "", self.see == v).clicked { self.see = v; ui.m.focus = 0 }
            y += 31.
        }
        // ---- Game Mode, for all of them
        let g = r(p.x + 10., p.bottom() - 82., p.w - 20., 72.);
        ui.c.rr(g, 11., th.text.a(0.05));
        ui.c.text(r(g.x + 12., g.y + 9., 120., 18.), "Game Mode", F(12.8, SEMI), th.text, Al::L);
        ui.c.para(r(g.x + 12., g.y + 30., g.w - 24., 15.), "The game first, SimpleOS last. Ends with the game", F(11., REG), th.text2, 15., 2, Al::L);
        if ui.toggle(hid("gm-mode", 0), g.right() - 12., g.y + 18., ui.cx.cfg.game_mode) { ui.cx.cfg.game_mode = !ui.cx.cfg.game_mode; ui.cx.send(Cmd::ConfigChanged) }
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let v = r(e.x, e.y + k.bar, e.w, e.h - k.bar);
        match self.see {
            See::Mines => { name(ui, e.x + 20., k.q, 300., "Mines", &self.mines.words()); let b = self.b.best[0]; if group(ui, &mut x, k.cy, "gm-mn", &[("refresh-cw", true)]).is_some() { self.mines = Mines::new(self.mines.level) } if let Some(l) = ui.segmented(hid("gm-lv", 0), r(x - 200., k.cy - 14., 196., 28.), &["Easy", "Middle", "Hard"], self.mines.level, false) { self.mines = Mines::new(l) } self.mines.draw(ui, v, b); if let (true, Some(s)) = (self.mines.won, self.mines.took) { if self.mines.level == 2 && (b == 0 || s < b) { self.b.best[0] = s; save("games", &self.b); } } return }
            See::Merge => { name(ui, e.x + 20., k.q, 300., "Merge", &format!("{} points, best {}", self.merge.score, self.b.best[1].max(self.merge.score))); if group(ui, &mut x, k.cy, "gm-mg", &[("refresh-cw", true)]).is_some() { self.merge = Merge::new() } self.merge.draw(ui, v); if self.merge.score > self.b.best[1] && self.merge.over() { self.b.best[1] = self.merge.score; save("games", &self.b); } return }
            _ => {}
        }
        search(ui, &mut x, k.cy, hid("gm-find", 0), &mut self.find, 170.);
        let w = self.find.trim().to_lowercase();
        let mut l: Vec<Game> = self.l.iter().filter(|g| if !w.is_empty() { g.name.to_lowercase().contains(&w) } else { !self.b.hidden.contains(&g.id) && match self.see { See::Love => self.b.love.contains(&g.id), See::Recent => self.b.last.iter().any(|x| x.0 == g.id), _ => true } }).cloned().collect();
        if self.see == See::Recent { l.sort_by_key(|g| self.b.last.iter().position(|x| x.0 == g.id)) }
        name(ui, e.x + 20., k.q, 260., match self.see { See::Recent => "Played Lately", See::Love => "Favorites", _ => "All Games" }, &if self.looking { "Looking…".into() } else { match l.len() { 1 => "1 game".to_string(), n => format!("{n} games") } });
        if l.is_empty() { if !self.looking { empty(ui, v, "No Games Here", if self.see == See::All { "Games from Steam, Epic Games, GOG, Roblox and Minecraft show up here once they are installed." } else { "" }) } return }
        let n = ((v.w - 20.) / 152.).floor().max(2.);
        let cw = (v.w - 40. - (n - 1.) * 18.) / n;
        let ch = cw * 1.5 + 48.;
        let id = hid("gm-grid", 0);
        let tot = (l.len() as f32 / n).ceil() * ch + 20.;
        let off = ui.scroll_begin(id, v, tot);
        for (i, g) in l.iter().enumerate() {
            let q = r(v.x + 20. + (i as f32 % n) * (cw + 18.), v.y + 14. + (i as f32 / n).floor() * ch - off, cw, cw * 1.5);
            if q.bottom() + 40. < v.y || q.y > v.bottom() { continue }
            let o = ui.click(hid("gm", i), q);
            let q = q.inset(if o.hover { -3. } else { 0. });
            ui.c.shadow(q, 10., if o.hover { 16. } else { 8. }, 4., Col::BLACK.a(0.30));
            match self.picture(g) {
                Some(p) => ui.c.cover(&p, q, 10.),
                None => {
                    let c = g.name.bytes().fold(9u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as usize % 5;
                    let c = [(0x5a6cf0, 0x2b2f7a), (0xf0653c, 0x7a2335), (0x2fa98a, 0x12424d), (0xb06cf5, 0x3c2080), (0x55606f, 0x20242c)][c];
                    ui.c.rr_grad(q, 10., rgb(c.0), rgb(c.1), false);
                    ui.c.sym_w("gamepad", q.cx(), q.cy() - 24., q.w * 0.34, Col::WHITE.a(0.8), 1.5);
                    ui.c.para(r(q.x + 10., q.cy() + 14., q.w - 20., 19.), &crate::tongue::own(&g.name), F(14., BOLD), Col::WHITE, 19., 3, Al::C);
                }
            }
            if o.hover {
                let b = R::center(q.cx(), q.bottom() - 28., 84., 30.);
                ui.c.rr(b, 15., Col::WHITE.a(0.94));
                ui.c.sym_w("*play", b.x + 22., b.cy(), 12., Col::BLACK, 1.6);
                ui.c.text(r(b.x + 34., b.y, 44., b.h), "Play", F(13., SEMI), Col::BLACK, Al::L);
            }
            let love = self.b.love.contains(&g.id);
            if love { ui.c.sym_w("*heart", q.right() - 16., q.y + 16., 14., Col::WHITE, 2.) }
            ui.c.text(r(q.x, q.bottom() + 8., q.w, 18.), &fit(&crate::tongue::own(&g.name), F(12.8, SEMI), q.w, false), F(12.8, SEMI), th.text, Al::L);
            ui.c.text(r(q.x, q.bottom() + 25., q.w, 15.), &if g.size > 0 { format!("{}  ·  {}", g.from, crate::plat::size_str(g.size)) } else { g.from.clone() }, F(11.4, REG), th.text2, Al::L);
            if o.right { here(ui, vec![Item::new(if love { "Remove from Favorites" } else { "Add to Favorites" }, todo("games", &format!("love:{}", g.id))), Item::new("Show in Finder", Cmd::Finder(g.dir.clone())).dis(g.dir.is_empty()), Item::sep(), Item::new(if self.b.hidden.contains(&g.id) { "Show Again" } else { "Hide" }, todo("games", &format!("hide:{}", g.id)))]) } else if o.clicked { let g = g.clone(); self.play(ui, &g) }
        }
        ui.scroll_end(id, v, tot)
    }
}

// ---------------------------------------------------------------- mines

pub struct Mines { w: usize, h: usize, many: usize, bomb: Vec<bool>, seen: Vec<bool>, flag: Vec<bool>, laid: bool, lost: Option<usize>, won: bool, level: usize, since: Option<std::time::Instant>, took: Option<u32> }
impl Mines {
    fn new(level: usize) -> Mines {
        let (w, h, many) = [(9, 9, 10), (14, 12, 28), (20, 14, 56)][level.min(2)];
        Mines { w, h, many, bomb: vec![false; w * h], seen: vec![false; w * h], flag: vec![false; w * h], laid: false, lost: None, won: false, level, since: None, took: None }
    }
    fn near(&self, i: usize) -> Vec<usize> {
        let (x, y) = ((i % self.w) as i32, (i / self.w) as i32);
        (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))).filter(|p| *p != (x, y) && p.0 >= 0 && p.1 >= 0 && p.0 < self.w as i32 && p.1 < self.h as i32).map(|p| p.1 as usize * self.w + p.0 as usize).collect()
    }
    fn count(&self, i: usize) -> usize { self.near(i).iter().filter(|j| self.bomb[**j]).count() }
    /// The first field and those around it never hide one.
    fn open(&mut self, i: usize, seed: u64) {
        if self.flag[i] || self.lost.is_some() || self.won { return }
        if !self.laid {
            let mut z = seed | 1;
            let safe = [self.near(i), vec![i]].concat();
            let mut n = 0;
            while n < self.many { z ^= z << 13; z ^= z >> 7; z ^= z << 17; let j = (z >> 7) as usize % self.bomb.len(); if !self.bomb[j] && !safe.contains(&j) { self.bomb[j] = true; n += 1 } }
            (self.laid, self.since) = (true, Some(std::time::Instant::now()))
        }
        // on a number whose flags are all set, it opens the rest around it
        let l = if self.seen[i] { let n = self.near(i); if n.iter().filter(|j| self.flag[**j]).count() == self.count(i) { n } else { vec![] } } else { vec![i] };
        let mut todo: Vec<usize> = l.into_iter().filter(|j| !self.flag[*j]).collect();
        while let Some(j) = todo.pop() {
            if self.seen[j] || self.flag[j] { continue }
            self.seen[j] = true;
            if self.bomb[j] { self.lost = Some(j); return }
            if self.count(j) == 0 { todo.extend(self.near(j)) }
        }
        if (0..self.bomb.len()).all(|j| self.seen[j] != self.bomb[j]) { self.won = true; self.took = self.since.map(|s| s.elapsed().as_secs() as u32) }
    }
    fn words(&self) -> String { if self.won { format!("Done in {} seconds", self.took.unwrap_or(0)) } else if self.lost.is_some() { "Boom. Once more?".into() } else { format!("{} left", self.many as i32 - self.flag.iter().filter(|f| **f).count() as i32) } }
    fn draw(&mut self, ui: &mut Ui, v: R, best: u32) {
        let th = ui.cx.th.clone();
        let z = ((v.w - 50.) / self.w as f32).min((v.h - 76.) / self.h as f32).min(46.).floor();
        let b = R::center(v.cx(), v.cy() - 12., z * self.w as f32, z * self.h as f32);
        ui.c.rr(b.inset(-8.), 14., th.text.a(0.05));
        let hues = [0, 0x2f7df6, 0x3a9d4a, 0xe5342b, 0x7a4be0, 0xb0482a, 0x1f98a8, 0x333333, 0x888888];
        for i in 0..self.bomb.len() {
            let q = r(b.x + (i % self.w) as f32 * z, b.y + (i / self.w) as f32 * z, z, z).inset(1.);
            let o = ui.click(hid("mn", i), q);
            let over = self.lost.is_some() || self.won;
            if self.seen[i] || self.lost.is_some() && self.bomb[i] {
                ui.c.rr(q, 5., if self.lost == Some(i) { rgb(0xf0453f) } else { th.text.a(0.03) });
                if self.bomb[i] { ui.c.sym_w("bomb", q.cx(), q.cy(), z * 0.52, if self.lost == Some(i) { Col::WHITE } else { th.text.a(0.7) }, 2.) } else { let n = self.count(i); if n > 0 { ui.c.text(q, &n.to_string(), F(z * 0.46, BOLD), if n > 6 { th.text2 } else { rgb(hues[n]).mix(Col::WHITE, if th.dark { 0.3 } else { 0. }) }, Al::C); } }
            } else {
                ui.c.rr_grad(q, 5., if th.dark { rgb(0x5a5c62) } else { rgb(0xffffff) }, if th.dark { rgb(0x47494e) } else { rgb(0xe3e6ec) }, false);
                ui.c.stroke(q, 5., 0.6, th.text.a(if o.hover && !over { 0.4 } else { 0.12 }));
                if self.flag[i] { ui.c.sym_w("*flag", q.cx(), q.cy(), z * 0.46, rgb(0xf0453f), 2.) } else if self.won { ui.c.sym_w("*flag", q.cx(), q.cy(), z * 0.46, rgb(0x3bb45c), 2.) }
            }
            if o.right && !self.seen[i] && !over { self.flag[i] = !self.flag[i] } else if o.clicked { let s = crate::clock::millis() as u64 * 2654435761; self.open(i, s) }
        }
        let t = if self.won && self.level == 2 && best > 0 { format!("Your best on Hard is {best} seconds") } else { "Click opens a field, a right click puts a flag on it".into() };
        ui.c.text(r(v.x, b.bottom() + 16., v.w, 20.), &t, F(12.2, REG), th.text2, Al::C);
    }
}

// ---------------------------------------------------------------- merge

pub struct Merge { t: [u32; 16], score: u32, seed: u64, pop: Option<usize>, at: f32 }
impl Merge {
    fn new() -> Merge { let mut m = Merge { t: [0; 16], score: 0, seed: crate::clock::millis() as u64 | 1, pop: None, at: 1. }; m.add(); m.add(); m }
    fn add(&mut self) {
        let free: Vec<usize> = (0..16).filter(|i| self.t[*i] == 0).collect();
        if free.is_empty() { return }
        for _ in 0..3 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17 }
        let i = free[(self.seed >> 9) as usize % free.len()];
        self.t[i] = if (self.seed >> 40) % 10 == 0 { 4 } else { 2 };
        (self.pop, self.at) = (Some(i), 0.)
    }
    /// 0 left, 1 right, 2 up, 3 down. False when nothing moves.
    fn push(&mut self, way: u8) -> bool {
        let was = self.t;
        for l in 0..4 {
            let at = |i: usize| match way { 0 => l * 4 + i, 1 => l * 4 + 3 - i, 2 => i * 4 + l, _ => (3 - i) * 4 + l };
            let v: Vec<u32> = (0..4).map(|i| self.t[at(i)]).filter(|v| *v > 0).collect();
            let (mut o, mut i) = (vec![], 0);
            while i < v.len() { if i + 1 < v.len() && v[i] == v[i + 1] { o.push(v[i] * 2); self.score += v[i] * 2; i += 2 } else { o.push(v[i]); i += 1 } }
            for i in 0..4 { self.t[at(i)] = o.get(i).copied().unwrap_or(0) }
        }
        was != self.t
    }
    fn over(&self) -> bool { self.t.iter().all(|v| *v > 0) && (0..4).all(|w| { let mut m = Merge { t: self.t, score: 0, seed: 1, pop: None, at: 1. }; !m.push(w) }) }
    fn draw(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        if ui.i.focused { for (k, w) in [(Key::Left, 0), (Key::Right, 1), (Key::Up, 2), (Key::Down, 3)] { if ui.key(k) && self.push(w) { self.add() } } }
        let z = ((v.h - 80.).min(v.w - 60.) / 4.).min(104.).floor();
        let b = R::center(v.cx(), v.cy() - 14., z * 4., z * 4.);
        ui.c.rr(b.inset(-7.), 16., th.text.a(0.08));
        if self.at < 1. { self.at = (self.at + ui.dt * 7.).min(1.); ui.m.animating = true }
        for i in 0..16 {
            let q = r(b.x + (i % 4) as f32 * z, b.y + (i / 4) as f32 * z, z, z).inset(4.);
            ui.c.rr(q, 10., th.text.a(0.05));
            let n = self.t[i];
            if n == 0 { continue }
            let q = if self.pop == Some(i) { q.inset((1. - self.at) * z * 0.4) } else { q };
            let l = n.trailing_zeros() as usize;
            let c = [0xeef0f4, 0xe3ecff, 0xbcd4ff, 0x8fb6ff, 0x6c97ff, 0x6f7bff, 0x8a63f5, 0xa957ec, 0xd04fd0, 0xf0569c, 0xff7a59, 0xffb02e][l.min(11)];
            ui.c.rr_grad(q, 10., rgb(c).mix(Col::WHITE, 0.12), rgb(c), false);
            ui.c.text(q, &n.to_string(), F(z * if n > 999 { 0.28 } else if n > 99 { 0.33 } else { 0.40 }, BOLD), if l < 3 { rgb(0x2b3350) } else { Col::WHITE }, Al::C);
        }
        if self.over() { ui.c.rr(b.inset(-7.), 16., th.pane.a(0.72)); ui.c.text(R::center(b.cx(), b.cy(), b.w, 40.), "No Way On", F(28., BOLD), th.text, Al::C); }
        ui.c.text(r(v.x, b.bottom() + 16., v.w, 20.), "The arrow keys push everything to one side. Two of a kind become one", F(12.2, REG), th.text2, Al::C);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merging() {
        let mut m = Merge { t: [2, 2, 4, 0, 4, 4, 4, 4, 0, 0, 0, 2, 0, 0, 0, 0], score: 0, seed: 1, pop: None, at: 1. };
        assert!(m.push(0));
        assert_eq!((m.t, m.score), ([4, 4, 0, 0, 8, 8, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0], 20));
        assert!(m.push(1) && m.t[..8] == [0, 0, 0, 8, 0, 0, 0, 16]);
        m.t = [2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2];
        assert!(m.over() && !m.push(2));
    }
    #[test]
    fn mines() {
        for s in 1..40 {
            let mut m = Mines::new(1);
            m.open(30, s * 7919);
            assert!(m.lost.is_none() && m.bomb.iter().filter(|b| **b).count() == 28 && m.count(30) == 0);
            for i in 0..m.bomb.len() { if !m.bomb[i] { m.open(i, 1) } }
            assert!(m.won)
        }
    }
}
