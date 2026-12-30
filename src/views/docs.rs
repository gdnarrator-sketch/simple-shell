//! The documentation window, dressed like the current system's own help.
use super::finder::files::{frame7, orb7};
use super::window::{self, lights_at, sidebar};
use crate::config::Fam;
use crate::docs::*;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

pub struct Docs {
    page: usize,
    back: Vec<usize>,
    q: String,
    blocks: Vec<Block>,
    copied: (usize, f32),
}
/// A run of text in one style.
#[derive(Clone)]
struct Bit(String, u8);
fn bits(s: &str) -> Vec<Bit> {
    let mut v = vec![];
    let mut cur = String::new();
    let mut st = 0u8;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        let flip = match c {
            '`' => 1,
            '*' if st != 1 && it.peek() == Some(&'*') => {
                it.next();
                2
            }
            _ => 0,
        };
        if flip == 0 {
            cur.push(c)
        } else {
            if !cur.is_empty() {
                v.push(Bit(std::mem::take(&mut cur), st))
            }
            st = if st == flip { 0 } else { flip }
        }
    }
    if !cur.is_empty() {
        v.push(Bit(cur, st))
    }
    v
}
const MONO: f32 = 12.5;
/// Fixed-pitch text laid out on a grid, whatever font is in use.
fn code_line(ui: &mut Ui, x: f32, y: f32, s: &str, dark: bool) {
    let k = |a: u32, b: u32| rgb(if dark { b } else { a });
    let (ink, kw, st, num, com) = (k(0x24292f, 0xe6edf3), k(0xcf222e, 0xff7b72), k(0x0a5cb8, 0xa5d6ff), k(0x0550ae, 0x79c0ff), k(0x6e7781, 0x8b949e));
    let ch: Vec<char> = s.chars().collect();
    let mut i = 0;
    let put = |ui: &mut Ui, i: usize, c: char, col: Col| {
        if c != ' ' {
            let t = c.to_string();
            let w = measure(&t, F(MONO, REG));
            ui.c.text_at(x + i as f32 * 7.4 + (7.4 - w) / 2., y, &t, F(MONO, REG), col)
        }
    };
    while i < ch.len() {
        let j;
        let col;
        if ch[i] == '/' && ch.get(i + 1) == Some(&'/') {
            j = ch.len();
            col = com
        } else if ch[i] == '"' || ch[i] == '`' {
            let e = ch[i];
            j = ch[i + 1..].iter().position(|c| *c == e).map_or(ch.len(), |p| i + p + 2);
            col = st
        } else if ch[i].is_alphabetic() || ch[i] == '_' {
            j = ch[i..].iter().position(|c| !c.is_alphanumeric() && *c != '_').map_or(ch.len(), |p| i + p);
            let w: String = ch[i..j].iter().collect();
            col = if ["fn", "let", "if", "else", "for", "in", "return", "const", "while", "true", "false"].contains(&w.as_str()) { kw } else { ink }
        } else if ch[i].is_ascii_digit() {
            j = ch[i..].iter().position(|c| !c.is_ascii_digit() && *c != '.').map_or(ch.len(), |p| i + p);
            col = num
        } else {
            j = i + 1;
            col = ink
        }
        for (n, c) in ch.iter().enumerate().take(j).skip(i) {
            put(ui, n, *c, col)
        }
        i = j.max(i + 1)
    }
}
/// Wrapped rich text. Draws when `go`, and always returns the height.
fn rich(ui: &mut Ui, x: f32, y: f32, w: f32, s: &str, z: f32, col: Col, go: bool) -> f32 {
    let th = ui.cx.th.clone();
    let lh = z * 1.55;
    let (mut cx, mut cy) = (0., 0.);
    for b in bits(s) {
        let f = F(z, if b.1 == 2 { BOLD } else { REG });
        let mut words: Vec<String> = vec![];
        let mut cur = String::new();
        for c in b.0.chars() {
            cur.push(c);
            if c == ' ' {
                words.push(std::mem::take(&mut cur))
            }
        }
        words.push(cur);
        for t in words.into_iter().filter(|t| !t.is_empty()) {
            let tw = measure(t.trim_end(), f);
            if cx > 0. && cx + tw > w {
                cx = 0.;
                cy += lh
            }
            if go {
                if b.1 == 1 {
                    ui.c.rr(r(x + cx - 2.5, y + cy + lh * 0.12, tw + 5., lh * 0.78), 4f32.min(th.ctl_r + 1.), th.text.a(0.09))
                }
                ui.c.text_at(x + cx, y + cy + lh * 0.70, t.trim_end(), f, col)
            }
            cx += measure(&t, f) + if b.1 == 1 { 3. } else { 0. };
        }
    }
    cy + lh
}
impl Docs {
    pub const SIZE: (f32, f32) = (960., 660.);
    pub fn new(p: &str) -> Docs {
        let mut d = Docs { page: usize::MAX, back: vec![], q: String::new(), blocks: vec![], copied: (usize::MAX, 0.) };
        d.show(p);
        d.back.clear();
        d
    }
    pub fn show(&mut self, p: &str) {
        self.to(INDEX.iter().position(|i| i.0 == p || i.0.trim_end_matches(".md") == p).unwrap_or(0))
    }
    fn to(&mut self, i: usize) {
        if i != self.page {
            if self.page != usize::MAX {
                self.back.push(self.page)
            }
            self.page = i;
            self.blocks = parse(page(INDEX[i].0))
        }
    }
    fn body(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let pad = if v.w > 640. { 36. } else { 22. };
        let w = (v.w - 2. * pad).min(720.);
        let x = v.x + pad;
        let id = hid("doc", self.page);
        let known = ui.m.anim.get(&hid("doch", self.page)).copied().unwrap_or(v.h);
        let off = ui.scroll_begin(id, v, known);
        let y0 = v.y + 20. - off;
        let mut y = y0;
        let z = if matches!(th.fam, Fam::Win7 | Fam::Plasma) { 13. } else { 14. };
        self.copied.1 -= ui.dt;
        let mut copy = None;
        for (n, b) in self.blocks.iter().enumerate() {
            let y1 = y;
            let on = move |h: f32| y1 + h > v.y - 20. && y1 < v.bottom() + 20.;
            match b {
                Block::Head(1, t) => {
                    let c = if th.fam == Fam::Win7 { rgb(0x003399).mix(Col::WHITE, if th.dark { 0.6 } else { 0. }) } else { th.text };
                    let f = F(27., if matches!(th.fam, Fam::Mac | Fam::Gnome) { BOLD } else { LIGHT });
                    ui.c.text(r(x, y, w, 40.), t, f, c, Al::L);
                    y += 50.
                }
                Block::Head(k, t) => {
                    y += 12.;
                    ui.c.text(r(x, y, w, 28.), t, F(if *k == 2 { 18.5 } else { 15. }, SEMI), th.text, Al::L);
                    y += if *k == 2 { 34. } else { 28. }
                }
                Block::Para(t) => y += rich(ui, x, y, w, t, z, th.text.a(0.9), on(300.)) + 9.,
                Block::Item(m, t) => {
                    if on(20.) {
                        ui.c.text_at(x + 4., y + z * 1.55 * 0.70, m, F(z, REG), th.text2);
                    }
                    y += rich(ui, x + 26., y, w - 26., t, z, th.text.a(0.9), on(200.)) + 4.
                }
                Block::Code(_, l) => {
                    let h = l.len() as f32 * 19. + 24.;
                    let q = r(x, y, w, h);
                    if on(h) {
                        let k = th.ctl_r.min(8.);
                        ui.c.rr(q, k, rgb(if th.dark { 0x14171c } else { 0xf4f6f8 }));
                        ui.c.stroke(q, k, 1., th.text.a(0.10));
                        ui.clip_push(q);
                        for (i, s) in l.iter().enumerate() {
                            let yy = y + 12. + i as f32 * 19.;
                            if yy > v.y - 20. && yy < v.bottom() {
                                code_line(ui, x + 14., yy + 13.5, s, th.dark)
                            }
                        }
                        ui.clip_pop();
                        let done = self.copied.0 == n && self.copied.1 > 0.;
                        if ui.button(hid("copycode", n), r(q.right() - 70., q.y + 7., 62., 24.), if done { "Copied" } else { "Copy" }, false) {
                            copy = Some((n, l.join("\n")))
                        }
                        if done {
                            ui.m.animating = true
                        }
                    }
                    y += h + 14.
                }
                Block::Table(t) => {
                    let cols = t.iter().map(|r| r.len()).max().unwrap_or(1);
                    // the first column takes what it needs, up to about half
                    let first = t.iter().map(|r| r.first().map_or(0., |s| bits(s).iter().map(|b| measure(&b.0, F(z - 0.5, REG)) + 8.).sum::<f32>())).fold(60., f32::max).min(w * 0.55) + 14.;
                    let rest = (w - first) / (cols as f32 - 1.).max(1.);
                    for (i, row) in t.iter().enumerate() {
                        let at = |c: usize| if c == 0 { (x + 8., first - 14.) } else { (x + first + (c - 1) as f32 * rest + 6., rest - 14.) };
                        let h = row.iter().enumerate().map(|(c, s)| rich(ui, 0., 0., at(c).1, s, z - 0.5, th.text, false)).fold(0., f32::max) + 9.;
                        if on(h) {
                            if i % 2 == 0 {
                                ui.c.rect(r(x, y, w, h), th.text.a(if i == 0 { 0.09 } else { 0.03 }))
                            }
                            for (c, s) in row.iter().enumerate() {
                                let (cx, cw) = at(c);
                                let s = if i == 0 { format!("**{s}**") } else { s.clone() };
                                rich(ui, cx, y + 4., cw, &s, z - 0.5, th.text.a(0.9), true);
                            }
                        }
                        y += h
                    }
                    ui.c.rect(r(x, y, w, 1.), th.sep);
                    y += 16.
                }
            }
        }
        // on to the next page
        if self.page + 1 < INDEX.len() {
            let t = format!("Next: {}", INDEX[self.page + 1].1);
            let bw = measure(&t, F(13., REG)) + 36.;
            if ui.button(hid("docnext", 0), r(x, y + 10., bw, 32.), &t, true) {
                self.to(self.page + 1);
                ui.m.scroll.remove(&hid("doc", self.page));
                ui.scroll_end(id, v, known);
                return;
            }
            y += 56.
        }
        ui.m.anim.insert(hid("doch", self.page), y - y0 + 50.);
        ui.scroll_end(id, v, known);
        if let Some((n, s)) = copy {
            self.copied = (n, 1.6);
            ui.cx.send(Cmd::CopyText(s))
        }
    }
    fn side(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let sf = r(v.x + 10., v.y, v.w - 20., 30.);
        ui.c.rr(sf, th.ctl_r.min(if th.liquid { 15. } else { 8. }), th.ctl);
        ui.c.sym_w("search", sf.x + 16., sf.cy(), 14., th.text2, 2.2);
        ui.field(hid("docq", 0), r(sf.x + 22., sf.y, sf.w - 28., sf.h), &mut self.q, "Search", F(13., REG), true);
        let s = self.q.to_lowercase();
        let l = r(v.x, v.y + 38., v.w, v.h - 42.);
        let hit = |i: usize| s.is_empty() || INDEX[i].1.to_lowercase().contains(&s) || page(INDEX[i].0).to_lowercase().contains(&s);
        let rows: Vec<usize> = (0..INDEX.len()).filter(|i| hit(*i)).collect();
        let id = hid("docside", 0);
        let tot = rows.len() as f32 * 34. + 120.;
        let off = ui.scroll_begin(id, l, tot);
        let mut y = l.y - off;
        let mut last = "";
        let mut go = None;
        for i in rows {
            let (_, t, ic, g) = INDEX[i];
            if g != last {
                ui.c.text(r(l.x + 18., y + 6., l.w, 20.), g, F(11.5, SEMI), th.text2, Al::L);
                y += 28.;
                last = g
            }
            let b = r(l.x + 8., y, l.w - 16., 32.);
            y += 34.;
            let resp = ui.click(hid(t, 61), b);
            let on = i == self.page;
            let mac = th.fam == Fam::Mac;
            match th.fam {
                Fam::Win10 | Fam::Win7 | Fam::Plasma if on || resp.hover => {
                    ui.c.rr(b, th.item_r, th.accent.a(if on { 0.28 } else { 0.12 }));
                    if on && th.fam == Fam::Win10 {
                        ui.c.rr(r(b.x, b.y + if th.eleven { 9. } else { 6. }, if th.eleven { 3. } else { 4. }, b.h - if th.eleven { 18. } else { 12. }), if th.eleven { 1.5 } else { 0. }, th.accent)
                    }
                }
                _ if on => ui.c.rr(b, th.item_r.max(6.), if mac { th.accent } else { th.text.a(0.11) }),
                _ if resp.hover => ui.c.rr(b, th.item_r.max(6.), th.hover),
                _ => {}
            }
            let ink = if on && mac { Col::WHITE } else { th.text };
            ui.c.sym_w(ic, b.x + 18., b.cy(), 16., ink.a(0.9), 2.);
            ui.c.text(r(b.x + 36., b.y, b.w - 40., b.h), t, F(13., REG), ink, Al::L);
            if resp.clicked {
                go = Some(i)
            }
        }
        ui.scroll_end(id, l, tot);
        if let Some(i) = go {
            self.to(i)
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let sw = 228.;
        let out;
        let grab;
        let step;
        if th.fam == Fam::Win7 {
            let (o, i) = frame7(ui, q, 62.);
            step = orb7(ui, "docb", (q.x + 25., q.y + 42.), "arrow-left", self.back.is_empty());
            ui.c.text(r(q.x + 52., q.y + 28., 400., 28.), "Help and Support", F(14., REG), Col::BLACK.a(0.8), Al::L);
            let p = r(i.x, i.y, sw, i.h);
            ui.c.rect(p, th.glass_side.tint);
            self.side(ui, r(p.x, p.y + 10., p.w, p.h - 10.));
            ui.c.rect(r(p.right(), p.y, 1., p.h), th.sep);
            self.body(ui, r(p.right() + 1., i.y, i.w - sw - 1., i.h));
            out = o;
            grab = r(q.x, q.y, q.w, 62.);
        } else {
            let mac = th.fam == Fam::Mac;
            let tb = if matches!(th.fam, Fam::Win10) { 36. } else { 48. };
            self.body(ui, r(q.x + sw, q.y + tb, q.w - sw, q.h - tb));
            if th.flat() { window::bar(ui, r(q.x + sw, q.y, q.w - sw, tb)) } else { ui.c.rect(r(q.x + sw, q.y, q.w - sw, tb), if mac && th.liquid { th.win } else { th.toolbar }) }
            let p = if mac { sidebar(ui, q, sw) } else {
                let p = r(q.x, q.y, sw, q.h);
                ui.c.rect(p, th.glass_side.tint.a(1.));
                p
            };
            self.side(ui, r(p.x, q.y + if mac { 54. } else { tb + 4. }, p.w, p.bottom() - q.y - if mac { 58. } else { tb + 8. }));
            let b = r(if mac { q.x + sw + 10. } else { q.x + 8. }, q.y + tb / 2. - 15., 32., 30.);
            step = if mac && th.liquid && !self.back.is_empty() { window::back(ui, hid("docb", 0), b.cx() + 2., b.cy()) } else { ui.tool(hid("docb", 0), b, "chevron-left", false, self.back.is_empty()).clicked };
            let t = r(if mac { b.right() + 8. } else { b.right() + 4. }, q.y, 300., tb);
            ui.c.text(if mac { r(t.x, t.y, 320., t.h) } else { t }, if mac { INDEX[self.page].1 } else { "Documentation" }, F(if mac { 15. } else { 13.5 }, if matches!(th.fam, Fam::Mac | Fam::Gnome) { BOLD } else { REG }), th.text, Al::L);
            let cy = if mac { q.y + lights_at(&th).1 } else { q.y + tb / 2. };
            out = ui.buttons(q, cy, ui.i.focused, true);
            grab = r(q.x, q.y, q.w, tb);
        }
        if step {
            if let Some(p) = self.back.pop() {
                self.page = p;
                self.blocks = parse(page(INDEX[p].0))
            }
        }
        window::end(ui, q);
        if out == 0 && ui.i.pressed && ui.m.active == 0 && grab.has(ui.i.mouse) {
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.key(Key::Cmd('w')) || ui.key(Key::Esc) && ui.m.focus == 0 {
            return 1;
        }
        out
    }
}
