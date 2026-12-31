//! News: the front page of your country, from its own papers and broadcasters.
use super::window;
use crate::config::Fam;
use crate::gfx::*;
use crate::press::{self, Desk, Story};
use crate::sys::*;
use crate::ui::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const SIDE: f32 = 216.;
type Pics = Arc<Mutex<(HashMap<String, Option<Arc<Pixmap>>>, usize)>>;
#[derive(Clone, PartialEq, Debug)]
enum Page {
    Today,
    Kept,
    /// One source only
    One(String),
    Sources,
}
pub struct Press {
    desk: Arc<Mutex<Desk>>,
    pics: Pics,
    page: Page,
    asked: Option<Vec<(String, String)>>,
    when: std::time::Instant,
    find: String,
    add: (String, String),
    turn: usize,
}
fn wake() {
    if let Some(w) = super::terminal::WAKE.get() {
        w()
    }
}
impl Press {
    pub const SIZE: (f32, f32) = (1040., 700.);
    #[allow(clippy::new_without_default)]
    pub fn new() -> Press {
        Press { desk: Default::default(), pics: Default::default(), page: Page::Today, asked: None, when: std::time::Instant::now(), find: String::new(), add: Default::default(), turn: 0 }
    }
    /// Stories for pictures and tests, instead of asking anybody.
    pub fn pretend(&mut self, l: Vec<Story>, pics: Vec<(String, Arc<Pixmap>)>, cx: &Cx) {
        self.desk.lock().unwrap().all = l;
        self.pics.lock().unwrap().0.extend(pics.into_iter().map(|p| (p.0, Some(p.1))));
        self.asked = Some(self.wanted(cx))
    }
    pub fn sources(&mut self) {
        self.page = Page::Sources
    }
    pub fn fresh(&mut self) -> bool {
        let n = { let d = self.desk.lock().unwrap(); d.all.len() * 100 + d.open } + self.pics.lock().unwrap().0.len() * 100_000;
        std::mem::replace(&mut self.turn, n) != n
    }
    fn land(cx: &Cx) -> String {
        let c = &cx.cfg;
        if !c.press.land.is_empty() { c.press.land.clone() } else if c.region.is_empty() { "US".into() } else { c.region.clone() }
    }
    fn wanted(&self, cx: &Cx) -> Vec<(String, String)> {
        cx.cfg.press.sources(&Press::land(cx)).into_iter().filter(|s| !cx.cfg.press.off.contains(&s.1)).collect()
    }
    fn pic(&self, url: &str) -> Option<Arc<Pixmap>> {
        if url.is_empty() {
            return None;
        }
        let mut p = self.pics.lock().unwrap();
        if let Some(x) = p.0.get(url) {
            return x.clone();
        }
        // a few at a time, and what is on the screen first
        if p.1 >= 5 {
            return None;
        }
        p.1 += 1;
        p.0.insert(url.into(), None);
        let (all, url) = (self.pics.clone(), url.to_string());
        std::thread::spawn(move || {
            let i = crate::plat::ask(&url, 6 << 20).and_then(|b| decode(&b, 640)).map(Arc::new);
            let mut p = all.lock().unwrap();
            p.1 -= 1;
            // looks like a new one, so the window notices
            p.0.insert(format!("{url} "), None);
            p.0.insert(url, i);
            drop(p);
            wake()
        });
        None
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let want = self.wanted(ui.cx);
        if self.asked.as_ref() != Some(&want) || self.when.elapsed().as_secs() > 900 {
            let names: Vec<_> = want.iter().map(|s| s.0.clone()).collect();
            self.desk.lock().unwrap().all.retain(|s| names.contains(&s.from));
            press::gather(&self.desk, want.clone(), wake);
            (self.asked, self.when) = (Some(want), std::time::Instant::now())
        }
        let (all, open, quiet) = { let d = self.desk.lock().unwrap(); (d.all.clone(), d.open, d.quiet.clone()) };
        if open > 0 { ui.m.blink = true }
        // ---- the side
        let s = window::sidebar(ui, r(q.x, q.y, SIDE, q.h), SIDE);
        let act = ui.buttons(r(q.x, q.y, q.w, 52.), q.y + 26., ui.i.focused, true);
        let mut y = q.y + if th.fam == Fam::Mac { 58. } else { 18. };
        let land = Press::land(ui.cx);
        let mut l = vec![(Page::Today, "newspaper".to_string(), "Today".to_string()), (Page::Kept, "bookmark".into(), "Saved".into())];
        l.extend(self.wanted(ui.cx).into_iter().map(|s| (Page::One(s.0.clone()), "rss".into(), s.0)));
        l.push((Page::Sources, "sliders-horizontal".into(), "Sources and Country".into()));
        for (i, (p, sym, name)) in l.into_iter().enumerate() {
            if i == 2 || p == Page::Sources {
                ui.c.text(r(s.x + 20., y + 8., s.w - 40., 18.), if i == 2 { "Sources" } else { "Settings" }, F(11., SEMI), th.text2, Al::L);
                y += 28.
            }
            let b = r(s.x + 10., y, s.w - 20., 32.);
            let on = self.page == p;
            let resp = ui.click(hid(&name, 1301), b);
            if on || resp.hover {
                ui.c.rr(b, th.side_sel_r.max(4.), if on { th.accent.a(if ui.i.focused { 1. } else { 0.5 }) } else { th.text.a(0.06) })
            }
            let c = if on { Col::WHITE } else { th.text };
            ui.c.sym_w(&sym, b.x + 18., b.cy(), 15.5, if on { c } else { th.accent }, 2.);
            let f = F(13., if on { SEMI } else { REG });
            ui.c.text(r(b.x + 36., b.y, b.w - 44., b.h), &fit(&name, f, b.w - 44., false), f, c, Al::L);
            if resp.clicked {
                self.page = p;
                ui.m.scroll.remove(&hid("pr-sc", 0));
            }
            y += 34.
        }
        // ---- the page
        let c = r(q.x + SIDE, q.y, q.w - SIDE, q.h);
        if self.page == Page::Sources {
            self.setup(ui, c, &land)
        } else {
            self.front(ui, c, &all, open, &quiet, &land)
        }
        window::end(ui, q);
        act
    }
    fn front(&mut self, ui: &mut Ui, c: R, all: &[Story], open: usize, quiet: &[String], land: &str) {
        let th = ui.cx.th.clone();
        let now = chrono::Utc::now().timestamp();
        let find = self.find.trim().to_lowercase();
        let kept = ui.cx.cfg.press.kept.clone();
        let v: Vec<Story> = match &self.page {
            Page::Kept => kept.clone(),
            Page::One(n) => all.iter().filter(|s| s.from == *n).cloned().collect(),
            _ => all.to_vec(),
        }.into_iter().filter(|s| find.is_empty() || format!("{} {}", s.title, s.about).to_lowercase().contains(&find)).collect();
        let a = r(c.x, c.y + 52., c.w, c.h - 52.);
        let (pad, gap) = (30., 20.);
        let iw = c.w - 2. * pad;
        let cols = if iw > 640. { 3 } else { 2 };
        let w = (iw - (cols - 1) as f32 * gap) / cols as f32;
        let (ph, ch) = ((w * 0.56).round(), (w * 0.56).round() + 116.);
        let hero = self.page != Page::Kept && find.is_empty() && !v.is_empty();
        let hh = if hero { (iw * 0.36).min(270.) } else { 0. };
        let rest = v.len() - hero as usize;
        let tot = 82. + if hero { hh + 26. } else { 0. } + rest.div_ceil(cols) as f32 * (ch + 14.) + 40.;
        let id = hid("pr-sc", 0);
        let off = ui.scroll_begin(id, a, tot);
        let mut y = a.y - off;
        let date = crate::clock::now().format("%A, %B %-d").to_string();
        let title = match &self.page { Page::Kept => "Saved".into(), Page::One(n) => n.clone(), _ => "Today".to_string() };
        ui.c.text(r(a.x + pad, y, iw, 36.), &title, F(28., BOLD), th.text, Al::L);
        let sub = match &self.page {
            Page::Kept => format!("{} {}", v.len(), if v.len() == 1 { "story" } else { "stories" }),
            _ if !quiet.is_empty() && open == 0 => format!("{date}. No answer from {}", quiet.join(", ")),
            _ if open > 0 && all.is_empty() => "Asking the papers…".into(),
            _ => date,
        };
        ui.c.text(r(a.x + pad, y + 38., iw, 20.), &fit(&sub, F(13.5, REG), iw, false), F(13.5, REG), th.text2, Al::L);
        y += 78.;
        let mut keep: Option<Story> = None;
        if hero {
            let s = &v[0];
            let b = r(a.x + pad, y, iw, hh);
            if b.bottom() > a.y {
                let resp = ui.click(hid("pr-hero", 0), b);
                ui.c.shadow(b, 14., 18., 6., Col::BLACK.a(if resp.hover { 0.22 } else { 0.12 }));
                ui.c.rr(b, 14., if th.dark { rgb(0x2a2a2d) } else { Col::WHITE });
                let p = r(b.x, b.y, iw * 0.56, hh);
                self.photo(ui, s, p, [14., 0., 0., 14.]);
                let t = r(p.right() + 24., b.y + 22., b.right() - p.right() - 46., hh - 44.);
                ui.c.text(r(t.x, t.y, t.w, 16.), &s.from.to_uppercase(), F(11., BOLD), th.accent, Al::L);
                let n = ui.c.para(r(t.x, t.y + 22., t.w, 27.), &crate::tongue::own(&s.title), F(21., BOLD), th.text, 27., 4, Al::L);
                let left = (t.h - n - 22. - 34.).max(0.);
                ui.c.para(r(t.x, t.y + 30. + n, t.w, 19.), &crate::tongue::own(&s.about), F(13.5, REG), th.text2, 19., (left / 19.) as usize, Al::L);
                ui.c.text(r(t.x, t.bottom() - 16., t.w - 30., 16.), &press::ago(s.at, now), F(12., REG), th.text3, Al::L);
                if self.mark(ui, r(t.right() - 24., t.bottom() - 21., 26., 26.), kept.iter().any(|k| k.link == s.link), 0) { keep = Some(s.clone()) } else if resp.clicked { ui.cx.send(Cmd::Uri(s.link.clone())) }
            }
            y += hh + 26.
        }
        for (i, s) in v.iter().skip(hero as usize).enumerate() {
            let b = r(a.x + pad + (i % cols) as f32 * (w + gap), y + (i / cols) as f32 * (ch + 14.), w, ch);
            if b.bottom() < a.y - 60. || b.y > a.bottom() + 60. {
                continue;
            }
            let resp = ui.click(hid(&s.link, 1302), b);
            ui.c.shadow(b, 12., 10., 3., Col::BLACK.a(if resp.hover { 0.20 } else { 0.08 }));
            ui.c.rr(b, 12., if th.dark { rgb(0x2a2a2d) } else { Col::WHITE });
            self.photo(ui, s, r(b.x, b.y, b.w, ph), [12., 12., 0., 0.]);
            let t = r(b.x + 14., b.y + ph + 10., b.w - 28., ch - ph - 20.);
            ui.c.text(r(t.x, t.y, t.w, 14.), &fit(&s.from.to_uppercase(), F(10., BOLD), t.w, false), F(10., BOLD), th.accent, Al::L);
            ui.c.para(r(t.x, t.y + 17., t.w, 19.), &crate::tongue::own(&s.title), F(14.5, SEMI), th.text, 19., 3, Al::L);
            ui.c.text(r(t.x, t.bottom() - 14., t.w - 26., 14.), &press::ago(s.at, now), F(11.5, REG), th.text3, Al::L);
            if self.mark(ui, r(t.right() - 20., t.bottom() - 19., 24., 24.), kept.iter().any(|k| k.link == s.link), i + 1) { keep = Some(s.clone()) } else if resp.clicked { ui.cx.send(Cmd::Uri(s.link.clone())) }
        }
        if v.is_empty() && (open == 0 || self.page == Page::Kept) {
            let (t, d) = match &self.page {
                Page::Kept => ("Nothing saved yet", "The bookmark on a story keeps it here"),
                _ if !find.is_empty() => ("Nothing with those words", "Try another word"),
                _ if self.wanted(ui.cx).is_empty() => ("No sources", "Switch some on in Sources and Country"),
                _ => ("No news arrived", "Is this PC online?"),
            };
            ui.c.text(R::center(c.cx(), a.cy() - 12., c.w, 24.), t, F(17., SEMI), th.text, Al::C);
            ui.c.text(R::center(c.cx(), a.cy() + 14., c.w, 20.), d, F(13., REG), th.text2, Al::C);
        }
        ui.scroll_end(id, a, tot);
        if let Some(s) = keep {
            let k = &mut ui.cx.cfg.press.kept;
            match k.iter().position(|x| x.link == s.link) {
                Some(i) => drop(k.remove(i)),
                None => k.insert(0, s),
            }
            k.truncate(200);
            ui.cx.send(Cmd::ConfigChanged)
        }
        // ---- the bar
        let b = r(c.right() - 226., c.y + 12., 210., 28.);
        ui.field(hid("pr-find", 0), b, &mut self.find, "Search", F(13., REG), false);
        if ui.tool(hid("pr-again", 0), r(b.x - 38., c.y + 12., 28., 28.), "refresh-cw", false, open > 0).clicked { self.asked = None }
        let _ = land;
    }
    fn photo(&self, ui: &mut Ui, s: &Story, b: R, rad: [f32; 4]) {
        let th = ui.cx.th.clone();
        ui.c.push(b, 1.);
        match self.pic(&s.pic) {
            Some(p) => ui.c.cover(&p, b, 0.),
            None => {
                // no picture: the paper's initial on a color of its own
                let h = s.from.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
                let c = [rgb(0x3a6ea5), rgb(0xa5483a), rgb(0x3f8f63), rgb(0x7a57a8), rgb(0xb07a2a), rgb(0x2f8793)][h as usize % 6];
                ui.c.rr_grad(b, 0., c.mix(Col::WHITE, 0.10), c.mix(Col::BLACK, 0.22), true);
                let z = (b.h * 0.42).min(76.);
                ui.c.text(b, &s.from.chars().next().unwrap_or('N').to_string(), F(z, BOLD), Col::WHITE.a(0.88), Al::C);
            }
        }
        ui.c.pop();
        // the corners of the card, over the picture's
        let bg = th.win;
        for (i, k) in rad.into_iter().enumerate().filter(|k| k.1 > 0.) {
            let (sx, sy) = ([1., -1., -1., 1.][i], [1., 1., -1., -1.][i]);
            let (x, y) = (if sx > 0. { b.x } else { b.right() }, if sy > 0. { b.y } else { b.bottom() });
            let mut p = vec![(x, y)];
            for n in 0..=8 {
                let a = n as f32 / 8. * std::f32::consts::FRAC_PI_2;
                p.push((x + sx * k * (1. - a.sin()), y + sy * k * (1. - a.cos())))
            }
            ui.c.poly(&p, bg)
        }
    }
    fn mark(&self, ui: &mut Ui, q: R, on: bool, i: usize) -> bool {
        let th = ui.cx.th.clone();
        let p = ui.click(hid("pr-mark", i), q);
        ui.c.sym_w(if on { "*bookmark" } else { "bookmark" }, q.cx(), q.cy(), 15., if on { th.accent } else if p.hover { th.text } else { th.text3 }, 2.);
        p.clicked
    }
    fn setup(&mut self, ui: &mut Ui, c: R, land: &str) {
        let th = ui.cx.th.clone();
        let a = r(c.x, c.y + 52., c.w, c.h - 52.);
        let x = a.x + 30.;
        let w = c.w - 60.;
        let l = ui.cx.cfg.press.sources(land);
        let tot = 320. + l.len() as f32 * 44.;
        let id = hid("pr-sc", 0);
        let off = ui.scroll_begin(id, a, tot);
        let mut y = a.y - off;
        ui.c.text(r(x, y, w, 36.), "Sources and Country", F(28., BOLD), th.text, Al::L);
        ui.c.para(r(x, y + 42., w, 19.), "Your PC asks each source itself. Nobody else learns what you read, and nothing sorts the news for you: the newest comes first.", F(13.5, REG), th.text2, 19., 3, Al::L);
        y += 100.;
        let name = super::setup::country(land);
        ui.c.text(r(x, y, 200., 26.), "Country", F(13.5, SEMI), th.text, Al::L);
        let now = land.to_string();
        ui.picker(hid("pr-land", 0), x + w, y + 13., name, || super::setup::countries().map(|(n, k)| Item::new(n, Cmd::App("press-land".into(), k.into())).on(k == now)).collect());
        y += 40.;
        let b = r(x, y, w, l.len() as f32 * 44.);
        ui.c.rr(b, th.pane_r.max(8.), th.text.a(0.045));
        let mut p = ui.cx.cfg.press.clone();
        for (i, (n, u)) in l.iter().enumerate() {
            let q = r(b.x + 14., b.y + i as f32 * 44., b.w - 28., 44.);
            if i > 0 { ui.c.rect(r(q.x, q.y, q.w, 0.7), th.sep) }
            ui.c.text(r(q.x, q.y + 5., q.w - 120., 18.), n, F(13.5, MED), th.text, Al::L);
            let host = u.split('/').nth(2).unwrap_or("").trim_start_matches("www.");
            ui.c.text(r(q.x, q.y + 22., q.w - 120., 16.), host, F(11.5, REG), th.text2, Al::L);
            let on = !p.off.contains(u);
            if ui.toggle(hid(u, 1303), q.right(), q.cy(), on) {
                if on { p.off.push(u.clone()) } else { p.off.retain(|x| x != u) }
            }
            if p.own.iter().any(|o| o.1 == *u) && ui.tool(hid(u, 1304), r(q.right() - 76., q.cy() - 13., 26., 26.), "trash-2", false, false).clicked {
                p.own.retain(|o| o.1 != *u)
            }
        }
        y = b.bottom() + 22.;
        ui.c.text(r(x, y, w, 20.), "Add a source", F(13.5, SEMI), th.text, Al::L);
        y += 26.;
        ui.field(hid("pr-n", 0), r(x, y, 170., 30.), &mut self.add.0, "Name", F(13., REG), false);
        let (_, go) = ui.field(hid("pr-u", 0), r(x + 180., y, w - 270., 30.), &mut self.add.1, "https://… address of its RSS feed", F(13., REG), false);
        let u = self.add.1.trim().to_string();
        let ok = u.starts_with("https://") && u.len() > 12 && !l.iter().any(|s| s.1 == u);
        if (ui.button(hid("pr-add", 0), r(x + w - 80., y, 80., 30.), "Add", ok) || go) && ok {
            let host = u.split('/').nth(2).unwrap_or("Source").trim_start_matches("www.").to_string();
            let n = self.add.0.trim();
            p.own.push((if n.is_empty() { host } else { n.chars().take(40).collect() }, u));
            self.add = Default::default()
        }
        ui.scroll_end(id, a, tot);
        if p != ui.cx.cfg.press {
            ui.cx.cfg.press = p;
            ui.cx.send(Cmd::ConfigChanged)
        }
    }
}
