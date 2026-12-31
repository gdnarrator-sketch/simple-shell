//! A place to write whole pages: select with the pointer, undo, scroll, tick boxes, line numbers and colors for code.
use crate::gfx::*;
use crate::ui::*;

/// What sets one page apart from another.
#[derive(Clone, Copy)]
pub struct Opt {
    pub f: F,
    pub lh: f32,
    pub hint: &'static str,
    pub numbers: bool,
    /// Long lines break at the edge
    pub wrap: bool,
    /// "☐ " and "☑ " at the start of a line are boxes to tick
    pub boxes: bool,
    /// The first line is a title, larger than the rest
    pub title: bool,
    pub color: Option<fn(&str, &crate::theme::Theme) -> Vec<(usize, usize, Col)>>,
}
impl Default for Opt {
    fn default() -> Opt { Opt { f: F(14., REG), lh: 21., hint: "", numbers: false, wrap: true, boxes: false, title: false, color: None } }
}
#[derive(Default)]
pub struct Page {
    ch: Vec<char>,
    pub caret: usize,
    anchor: usize,
    /// Where the caret wants to be, in points, while it goes up and down
    goal: Option<f32>,
    past: Vec<(Vec<char>, usize)>,
    next: Vec<(Vec<char>, usize)>,
    /// Single letters in a row are one step back
    typing: bool,
    lines: Vec<(usize, usize)>,
    laid: (u64, u32),
    n: u64,
    follow: bool,
    pull: bool,
}
const MOST: usize = 2_000_000;
impl Page {
    pub fn new(s: &str) -> Page {
        let ch: Vec<char> = s.replace("\r\n", "\n").chars().collect();
        Page { ch, n: 1, ..Default::default() }
    }
    pub fn text(&self) -> String { self.ch.iter().collect() }
    pub fn len(&self) -> usize { self.ch.len() }
    pub fn is_empty(&self) -> bool { self.ch.is_empty() }
    pub fn sel(&self) -> (usize, usize) { (self.caret.min(self.anchor), self.caret.max(self.anchor)) }
    pub fn select(&mut self, a: usize, b: usize) { (self.anchor, self.caret, self.follow) = (a.min(self.ch.len()), b.min(self.ch.len()), true) }
    pub fn picked(&self) -> String { let (a, b) = self.sel(); self.ch[a..b].iter().collect() }
    /// Which line of the text the caret is in, and how far, both from 1.
    pub fn at(&self) -> (usize, usize) {
        let l = self.ch[..self.caret].iter().filter(|c| **c == '\n').count();
        (l + 1, self.caret - self.ch[..self.caret].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1) + 1)
    }
    fn mark(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.past.push((self.ch.clone(), self.caret));
            // a long page keeps fewer steps
            let most = (40_000_000 / (self.ch.len() + 1)).clamp(4, 400);
            if self.past.len() > most { self.past.remove(0); }
        }
        self.typing = typing;
        self.next.clear();
        self.n += 1;
        self.follow = true
    }
    /// Puts text where the caret is, over what is selected.
    pub fn insert(&mut self, s: &str) {
        let one = s.chars().count() == 1 && !s.starts_with([' ', '\n']) && self.caret == self.anchor;
        self.mark(one);
        let (a, b) = self.sel();
        let new: Vec<char> = s.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).take(MOST - (self.ch.len() - (b - a)).min(MOST)).collect();
        let n = new.len();
        self.ch.splice(a..b, new);
        (self.caret, self.anchor) = (a + n, a + n)
    }
    /// Another text in place of this one, as a step that can be undone.
    pub fn set(&mut self, s: &str) {
        self.mark(false);
        self.ch = s.chars().collect();
        self.caret = self.caret.min(self.ch.len());
        self.anchor = self.caret
    }
    pub fn undo(&mut self) -> bool { Self::step(&mut self.past, &mut self.next, &mut self.ch, &mut self.caret).then(|| { self.anchor = self.caret; self.typing = false; self.n += 1; self.follow = true }).is_some() }
    pub fn redo(&mut self) -> bool { Self::step(&mut self.next, &mut self.past, &mut self.ch, &mut self.caret).then(|| { self.anchor = self.caret; self.typing = false; self.n += 1; self.follow = true }).is_some() }
    fn step(from: &mut Vec<(Vec<char>, usize)>, to: &mut Vec<(Vec<char>, usize)>, ch: &mut Vec<char>, caret: &mut usize) -> bool {
        let Some((c, k)) = from.pop() else { return false };
        to.push((std::mem::replace(ch, c), *caret));
        *caret = k.min(ch.len());
        true
    }
    /// The next place `w` stands, after the caret and then from the start.
    pub fn find(&mut self, w: &str, back: bool) -> bool {
        let w: Vec<char> = w.to_lowercase().chars().collect();
        if w.is_empty() || w.len() > self.ch.len() { return false }
        let low = |c: char| c.to_lowercase().next().unwrap_or(c);
        let hits: Vec<usize> = (0..=self.ch.len() - w.len()).filter(|i| w.iter().enumerate().all(|(j, c)| low(self.ch[i + j]) == *c)).collect();
        let (a, b) = self.sel();
        let h = if back { hits.iter().rev().find(|h| **h < a).or(hits.last()) } else { hits.iter().find(|h| **h >= b.max(a + (a != b) as usize)).or(hits.first()) };
        let Some(h) = h.copied() else { return false };
        self.select(h, h + w.len());
        true
    }
    pub fn count(&self, w: &str) -> usize {
        if w.is_empty() { 0 } else { self.text().to_lowercase().matches(&w.to_lowercase()).count() }
    }
    /// Makes boxes out of the chosen lines, or plain lines out of boxes.
    pub fn boxes(&mut self) { self.lead(&["☐ ", "☑ "], "☐ ") }
    pub fn bullets(&mut self) { self.lead(&["•  "], "•  ") }
    fn lead(&mut self, known: &[&str], put: &str) {
        let (a, b) = self.sel();
        self.mark(false);
        let t0 = self.ch[..a].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
        let t1 = self.ch[b..].iter().position(|c| *c == '\n').map_or(self.ch.len(), |i| b + i);
        let old: String = self.ch[t0..t1].iter().collect();
        let all = old.lines().filter(|l| !l.is_empty()).all(|l| known.iter().any(|k| l.starts_with(k))) && !old.trim().is_empty();
        let strip = |l: &str| ["☐ ", "☑ ", "•  "].iter().find_map(|k| l.strip_prefix(k)).unwrap_or(l).to_string();
        let new: Vec<String> = old.split('\n').map(|l| if all { strip(l) } else if l.is_empty() && old.contains('\n') { String::new() } else { format!("{put}{}", strip(l)) }).collect();
        let new: Vec<char> = new.join("\n").chars().collect();
        let n = new.len();
        self.ch.splice(t0..t1, new);
        (self.caret, self.anchor) = (t0 + n, t0 + n)
    }
    fn font(&self, o: &Opt, line: usize) -> (F, f32) {
        // the whole first paragraph is the title
        if o.title && self.lines.get(line).is_some_and(|l| !self.ch[..l.0].contains(&'\n')) { (F(o.f.0 * 1.62, BOLD), o.lh * 1.5) } else { (o.f, o.lh) }
    }
    fn wide(&self, a: usize, b: usize, f: F) -> f32 { measure(&shown(&self.ch[a..b.max(a)]), f) }
    fn lay(&mut self, o: &Opt, w: f32) {
        let k = (self.n, if o.wrap { (w * 4.) as u32 } else { 0 });
        if self.laid == k && !self.lines.is_empty() { return }
        self.laid = k;
        let mut out = vec![];
        let mut a = 0;
        loop {
            let end = self.ch[a..].iter().position(|c| *c == '\n').map_or(self.ch.len(), |i| a + i);
            let f = if o.title && out.is_empty() || o.title && !self.ch[..a].contains(&'\n') { F(o.f.0 * 1.62, BOLD) } else { o.f };
            let mut s = a;
            // letters are never narrower than a fifth of their height, so most lines need no measuring
            while o.wrap && (end - s) as f32 * f.0 * 0.95 > w && self.wide(s, end, f) > w {
                let (mut lo, mut hi) = (s + 1, end.min(s + (w / (f.0 * 0.18)) as usize + 2));
                while lo < hi {
                    let m = (lo + hi + 1) / 2;
                    if self.wide(s, m, f) <= w { lo = m } else { hi = m - 1 }
                }
                let cut = self.ch[s..lo].iter().rposition(|c| *c == ' ').map_or(lo, |i| s + i + 1);
                out.push((s, cut));
                s = cut
            }
            out.push((s, end));
            if end >= self.ch.len() { break }
            a = end + 1
        }
        self.lines = out
    }
    fn line_of(&self, i: usize) -> usize { self.lines.partition_point(|l| l.0 <= i).saturating_sub(1) }
    fn spot(&self, n: usize, x: f32, f: F) -> usize {
        let l = self.lines[n];
        let (mut lo, mut hi) = (l.0, l.1);
        while lo < hi {
            let m = (lo + hi) / 2;
            if (self.wide(l.0, m, f) + self.wide(l.0, m + 1, f)) / 2. < x { lo = m + 1 } else { hi = m }
        }
        // the space a line broke at belongs to it, but the caret stands before it
        if lo == l.1 && self.lines.get(n + 1).is_some_and(|k| k.0 == l.1) && lo > l.0 { lo - 1 } else { lo }
    }
    fn word(&self, i: usize, fwd: bool) -> usize {
        let w = |c: char| c.is_alphanumeric() || c == '_';
        let mut i = i;
        if fwd {
            while i < self.ch.len() && !w(self.ch[i]) { i += 1 }
            while i < self.ch.len() && w(self.ch[i]) { i += 1 }
        } else {
            while i > 0 && !w(self.ch[i - 1]) { i -= 1 }
            while i > 0 && w(self.ch[i - 1]) { i -= 1 }
        }
        i
    }
    fn go(&mut self, i: usize, keep: bool) {
        self.caret = i.min(self.ch.len());
        if !keep { self.anchor = self.caret }
        self.typing = false;
        self.follow = true
    }
    fn keys(&mut self, ui: &mut Ui, o: &Opt, rows: usize) -> bool {
        use crate::emoji::pieces;
        let (was, shift) = (self.n, ui.i.shift);
        for k in ui.i.keys.clone() {
            let n = self.line_of(self.caret);
            let (f, _) = self.font(o, n);
            let l = self.lines[n.min(self.lines.len() - 1)];
            let (a, b) = self.sel();
            let mut up = false;
            match k {
                Key::Left if a != b && !shift => self.go(a, false),
                Key::Right if a != b && !shift => self.go(b, false),
                Key::Left if ui.i.ctrl => { let i = self.word(self.caret, false); self.go(i, shift) }
                Key::Right if ui.i.ctrl => { let i = self.word(self.caret, true); self.go(i, shift) }
                Key::Left => { let s = self.caret.saturating_sub(24); let t: String = self.ch[s..self.caret].iter().collect(); let d = pieces(&t).last().map_or(0, |p| p.chars().count()); self.go(self.caret - d, shift) }
                Key::Right => { let e = (self.caret + 24).min(self.ch.len()); let t: String = self.ch[self.caret..e].iter().collect(); let d = pieces(&t).first().map_or(0, |p| p.chars().count()); self.go(self.caret + d, shift) }
                Key::Up | Key::Down | Key::PgUp | Key::PgDn => {
                    up = true;
                    let x = self.goal.unwrap_or_else(|| self.wide(l.0, self.caret, f));
                    self.goal = Some(x);
                    let d = match k { Key::Up => -1, Key::Down => 1, Key::PgUp => -(rows as i64), _ => rows as i64 };
                    let to = n as i64 + d;
                    let i = if to < 0 { 0 } else if to >= self.lines.len() as i64 { self.ch.len() } else { let g = self.font(o, to as usize).0; self.spot(to as usize, x, g) };
                    self.go(i, shift)
                }
                Key::Home => self.go(if ui.i.ctrl { 0 } else { l.0 }, shift),
                Key::End => self.go(if ui.i.ctrl { self.ch.len() } else if self.lines.get(n + 1).is_some_and(|k| k.0 == l.1) { l.1.saturating_sub(1).max(l.0) } else { l.1 }, shift),
                Key::Back | Key::Del => {
                    if a == b {
                        let to = if k == Key::Back {
                            if ui.i.ctrl { self.word(a, false) } else { let s = a.saturating_sub(24); let t: String = self.ch[s..a].iter().collect(); a - pieces(&t).last().map_or(0, |p| p.chars().count()) }
                        } else if ui.i.ctrl { self.word(a, true) } else { let e = (a + 24).min(self.ch.len()); let t: String = self.ch[a..e].iter().collect(); a + pieces(&t).first().map_or(0, |p| p.chars().count()) };
                        if to == a { continue }
                        self.anchor = to
                    }
                    let (a, b) = self.sel();
                    self.mark(b - a == 1);
                    self.ch.drain(a..b);
                    (self.caret, self.anchor) = (a, a)
                }
                Key::Enter => {
                    // lists and indents go on in the next line; an empty item ends them
                    let s = self.ch[..a].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
                    let t: String = self.ch[s..a].iter().collect();
                    let lead = ["☐ ", "☑ ", "•  "].into_iter().find(|m| t.starts_with(m));
                    match lead {
                        Some(m) if t == m => { self.anchor = s; self.insert("") }
                        Some(m) => self.insert(&format!("\n{}", if m == "☑ " { "☐ " } else { m })),
                        None => { let i: String = t.chars().take_while(|c| *c == ' ' || *c == '\t').collect(); self.insert(&format!("\n{i}")) }
                    }
                }
                Key::Tab => self.insert(if o.numbers { "    " } else { "\t" }),
                Key::Cmd('a') => { (self.anchor, self.caret) = (0, self.ch.len()) }
                Key::Cmd('c') | Key::Cmd('x') if a != b => {
                    crate::plat::set_clip_text(&self.picked());
                    if k == Key::Cmd('x') { self.insert("") }
                }
                Key::Cmd('v') => if let Some(t) = crate::plat::clip_text() { self.insert(&t) },
                Key::Cmd('z') => { if shift { self.redo(); } else { self.undo(); } }
                Key::Cmd('y') => { self.redo(); }
                _ => continue,
            }
            if !up { self.goal = None }
            self.lay(o, self.laid.1 as f32 / 4.)
        }
        let t: String = ui.i.text.chars().filter(|c| !c.is_control()).collect();
        if !t.is_empty() { self.insert(&t); self.goal = None }
        self.n != was
    }
    /// Draws it into `q` and takes what is typed. Says whether the text changed.
    pub fn draw(&mut self, ui: &mut Ui, id: u64, q: R, o: &Opt) -> bool {
        let _as_is = crate::tongue::as_is();
        let th = ui.cx.th.clone();
        let count = if o.numbers { self.ch.iter().filter(|c| **c == '\n').count() + 1 } else { 0 };
        let gut = if o.numbers { measure(&"0".repeat(count.to_string().len().max(2)), F(o.f.0 - 1.5, REG)) + 22. } else { 0. };
        let w = (q.w - gut - 14.).max(40.);
        self.lay(o, w);
        let on = ui.m.focus == id;
        let mut changed = on && ui.i.focused && self.keys(ui, o, ((q.h / o.lh) as usize).max(2) - 1);
        self.lay(o, w);
        let extra = if o.title { self.lines.iter().take_while(|l| !self.ch[..l.0].contains(&'\n')).count() as f32 * o.lh * 0.5 } else { 0. };
        let top = |s: &Page, n: usize| { let t = if o.title { s.lines.iter().take_while(|l| !s.ch[..l.0].contains(&'\n')).count() } else { 0 }; n as f32 * o.lh + n.min(t) as f32 * o.lh * 0.5 };
        let tot = self.lines.len() as f32 * o.lh + extra + 20.;
        if std::mem::take(&mut self.follow) { let y = top(self, self.line_of(self.caret)); ui.scroll_to(id, y, y + o.lh + 12., q.h) }
        let p = ui.click(id, q);
        let off = ui.scroll_begin(id, q, tot);
        let x0 = q.x + gut;
        let hit = |s: &Page, m: (f32, f32)| {
            let y = m.1 - q.y + off;
            let mut n = 0;
            while n + 1 < s.lines.len() && top(s, n + 1) <= y { n = if o.title { n + 1 } else { ((y / o.lh) as usize).min(s.lines.len() - 1) }; if !o.title { break } }
            (n, s.spot(n, m.0 - x0, s.font(o, n).0))
        };
        if p.down && ui.i.mouse.0 < q.right() - 13. {
            ui.m.focus = id;
            let (n, i) = hit(self, ui.i.mouse);
            let l = self.lines[n];
            let head = (l.0 == 0 || self.ch[l.0 - 1] == '\n') && l.1 >= l.0 + 2;
            if o.boxes && head && matches!(self.ch[l.0], '☐' | '☑') && ui.i.mouse.0 < x0 + o.f.0 * 1.35 {
                self.mark(false);
                self.ch[l.0] = if self.ch[l.0] == '☐' { '☑' } else { '☐' };
                self.follow = false;
                changed = true
            } else if ui.i.dbl {
                (self.anchor, self.caret) = (self.word((i + 1).min(self.ch.len()), false), self.word(i, true))
            } else {
                self.caret = i;
                if !ui.i.shift { self.anchor = i }
                self.pull = true
            }
            (self.goal, self.typing) = (None, false)
        } else if self.pull && ui.i.down && ui.m.active == id {
            self.caret = hit(self, ui.i.mouse).1;
            if ui.i.mouse.1 < q.y || ui.i.mouse.1 > q.bottom() { self.follow = true; ui.m.animating = true }
        } else if !ui.i.down { self.pull = false }
        if ui.i.pressed && on && !p.down && !q.has(ui.i.mouse) { ui.m.focus = 0 }
        if self.ch.is_empty() { ui.c.text(r(x0, q.y - off, w, o.lh), o.hint, o.f, th.text3, Al::L); }
        let (a, b) = self.sel();
        let from = if o.title { 0 } else { (off / o.lh) as usize };
        let mut no = if o.numbers { self.ch[..self.lines[from.min(self.lines.len() - 1)].0].iter().filter(|c| **c == '\n').count() } else { 0 };
        let here = self.line_of(self.caret);
        for n in from..self.lines.len() {
            let l = self.lines[n];
            let (f, lh) = self.font(o, n);
            let y = q.y + top(self, n) - off;
            let first = l.0 == 0 || self.ch[l.0 - 1] == '\n';
            if first { no += 1 }
            if y + lh < q.y { continue }
            if y > q.bottom() { break }
            if o.numbers && first { ui.c.text(r(q.x, y, gut - 14., lh), &no.to_string(), F(o.f.0 - 1.5, REG), if n == here && on { th.text2 } else { th.text3 }, Al::Rt); }
            if a < b && b > l.0 && a <= l.1 {
                let (s, e) = (a.max(l.0), b.min(l.1));
                let sx = self.wide(l.0, s, f);
                let mut w = self.wide(l.0, e, f) - sx;
                if b > l.1 { w += 5. }
                if w > 0. { ui.c.rr(r(x0 + sx, y + 0.5, w, lh - 1.), 2., if on { th.mark } else { th.text.a(0.12) }) }
            }
            let mut s = l.0;
            let mut x = x0;
            let mut ink = th.text;
            if o.boxes && first && l.1 > l.0 && matches!(self.ch[l.0], '☐' | '☑') {
                let k = o.f.0 * 0.45;
                let (cx, cy) = (x0 + k + 0.5, y + lh / 2.);
                if self.ch[l.0] == '☑' {
                    ui.c.circle(cx, cy, k, th.accent);
                    ui.c.sym_w("check", cx, cy, k * 1.25, Col::WHITE, 3.4);
                    ink = th.text2
                } else { ui.c.ring(cx, cy, k - 0.6, 1.3, th.text3.a(1.3)) }
                x += self.wide(l.0, l.0 + 1, f);
                s += 1
            }
            let t = shown(&self.ch[s..l.1]);
            match o.color {
                Some(c) => {
                    // a line that is broken in two is colored as one
                    let mut at = 0;
                    let ch: Vec<char> = t.chars().collect();
                    for (i, j, k) in c(&t, &th).into_iter().chain([(ch.len(), ch.len(), ink)]) {
                        let (i, j) = (i.clamp(at, ch.len()), j.min(ch.len()));
                        if i > at { let p: String = ch[at..i].iter().collect(); ui.c.text_at(x, y + lh / 2. + f.0 * 0.364, &p, f, ink); x += measure(&p, f) }
                        if j > i { let p: String = ch[i..j].iter().collect(); ui.c.text_at(x, y + lh / 2. + f.0 * 0.364, &p, f, k); x += measure(&p, f) }
                        at = at.max(j)
                    }
                }
                None => ui.c.text_at(x, y + lh / 2. + f.0 * 0.364, &t, f, ink),
            }
        }
        if on && ui.i.focused && a == b {
            ui.m.blink = true;
            if crate::clock::millis() / 530 % 2 == 0 {
                let (f, lh) = self.font(o, here);
                let x = x0 + self.wide(self.lines[here].0, self.caret, f);
                ui.c.rect(r(x, q.y + top(self, here) - off + lh / 2. - f.0 * 0.66, 1.5, f.0 * 1.32), th.accent)
            }
        }
        ui.scroll_end(id, q, tot);
        changed
    }
}
fn shown(c: &[char]) -> String {
    let mut s = String::with_capacity(c.len());
    for c in c { if *c == '\t' { s += "    " } else { s.push(*c) } }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put(p: &mut Page, s: &str) { s.chars().for_each(|c| p.insert(&c.to_string())) }
    #[test]
    fn steps_back_and_on() {
        let mut p = Page::default();
        put(&mut p, "hello");
        p.insert(" ");
        put(&mut p, "there");
        assert_eq!(p.text(), "hello there");
        // a word is one step
        p.undo();
        assert_eq!(p.text(), "hello ");
        p.undo();
        p.undo();
        assert_eq!(p.text(), "");
        assert!(!p.undo());
        p.redo();
        assert_eq!(p.text(), "hello");
        p.insert("!");
        assert!(!p.redo());
        p.select(0, 5);
        p.insert("bye");
        assert_eq!((p.text().as_str(), p.at()), ("bye!", (1, 4)));
    }
    #[test]
    fn lists_and_search() {
        let mut p = Page::new("milk\nbread\n\neggs");
        p.select(0, 10);
        p.boxes();
        assert_eq!(p.text(), "☐ milk\n☐ bread\n\neggs");
        p.select(0, 12);
        p.boxes();
        assert_eq!(p.text(), "milk\nbread\n\neggs");
        p.select(0, 0);
        assert!(p.find("E", false) && p.picked() == "e" && p.at().0 == 2);
        assert!(p.find("EGG", false) && p.find("egg", false) && p.picked() == "egg");
        assert!(p.find("milk", true) && !p.find("honey", false));
        assert_eq!(p.count("e"), 2);
        p.lay(&Opt { f: F(14., REG), ..Default::default() }, 30.);
        assert!(p.lines.len() > 4 && p.lines.windows(2).all(|w| w[0].1 <= w[1].0), "{:?}", p.lines);
    }
}
