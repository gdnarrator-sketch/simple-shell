//! The screen of a terminal: takes what programs write and keeps the letters, colors and cursor that result.
//! It knows nothing about windows or processes, so it can be tested on its own.
use std::collections::VecDeque;

/// A color: the theme's own, one of 256, or an exact one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ink {
    #[default]
    Own,
    Pal(u8),
    Rgb(u8, u8, u8),
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    pub fg: Ink,
    pub bg: Ink,
    pub bold: bool,
    pub dim: bool,
    pub under: bool,
    pub strike: bool,
    pub flip: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// '\0' is the second half of a wide letter
    pub ch: char,
    pub st: Style,
}
impl Default for Cell {
    fn default() -> Cell {
        Cell { ch: ' ', st: Style::default() }
    }
}
pub type Line = Vec<Cell>;
/// How many lines that scrolled away are kept.
const PAST: usize = 5000;

pub struct Screen {
    pub w: usize,
    pub h: usize,
    pub lines: Vec<Line>,
    pub past: VecDeque<Line>,
    pub x: usize,
    pub y: usize,
    pub title: String,
    pub cursor: bool,
    /// Programs that fill the screen, like editors, get one of their own
    pub alt: bool,
    /// Arrow keys send another code, and pasted text is marked, when a program asks for it
    pub app_keys: bool,
    pub mark_paste: bool,
    /// What has to be written back to the program
    pub reply: Vec<u8>,
    st: Style,
    wrap: bool,
    full: bool,
    top: usize,
    bottom: usize,
    kept: (usize, usize, Style),
    other: Option<(Vec<Line>, usize, usize)>,
    tabs: Vec<bool>,
}
pub struct Term {
    pub s: Screen,
    p: vte::Parser,
}
/// Two cells wide in every terminal: Chinese, Japanese, Korean and most emoji.
fn wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x115f | 0x2e80..=0x303e | 0x3041..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1f64f | 0x1f680..=0x1f6ff | 0x1f900..=0x1f9ff | 0x20000..=0x3fffd)
}
/// Drawn on top of the letter before it.
fn on_top(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36f | 0x200b..=0x200f | 0xfe00..=0xfe0f | 0x20d0..=0x20ff)
}
impl Term {
    pub fn new(w: usize, h: usize) -> Term {
        let (w, h) = (w.max(2), h.max(1));
        Term {
            s: Screen {
                w,
                h,
                lines: vec![vec![Cell::default(); w]; h],
                past: VecDeque::new(),
                x: 0,
                y: 0,
                title: String::new(),
                cursor: true,
                alt: false,
                app_keys: false,
                mark_paste: false,
                reply: vec![],
                st: Style::default(),
                wrap: true,
                full: false,
                top: 0,
                bottom: h - 1,
                kept: (0, 0, Style::default()),
                other: None,
                tabs: (0..w).map(|i| i % 8 == 0).collect(),
            },
            p: vte::Parser::new(),
        }
    }
    pub fn feed(&mut self, b: &[u8]) {
        self.p.advance(&mut self.s, b)
    }
    pub fn resize(&mut self, w: usize, h: usize) {
        let (w, h) = (w.max(2), h.max(1));
        let s = &mut self.s;
        if (w, h) == (s.w, s.h) {
            return;
        }
        for l in s.lines.iter_mut().chain(s.other.iter_mut().flat_map(|o| o.0.iter_mut())) {
            l.resize(w, Cell::default())
        }
        while s.lines.len() > h {
            // empty lines below the cursor go first, then the top moves into the past
            if s.y + 1 < s.lines.len() && s.lines.last().unwrap().iter().all(|c| c.ch == ' ') {
                s.lines.pop();
            } else {
                let l = s.lines.remove(0);
                if !s.alt {
                    s.past.push_back(l)
                }
                s.y = s.y.saturating_sub(1)
            }
        }
        while s.lines.len() < h {
            match s.past.pop_back().filter(|_| !s.alt) {
                Some(mut l) => {
                    l.resize(w, Cell::default());
                    s.lines.insert(0, l);
                    s.y += 1
                }
                None => s.lines.push(vec![Cell::default(); w]),
            }
        }
        if let Some(o) = &mut s.other {
            o.0.resize(h, vec![Cell::default(); w]);
            o.1 = o.1.min(w - 1);
            o.2 = o.2.min(h - 1)
        }
        (s.w, s.h, s.top, s.bottom) = (w, h, 0, h - 1);
        s.x = s.x.min(w - 1);
        s.y = s.y.min(h - 1);
        s.full = false;
        s.tabs = (0..w).map(|i| i % 8 == 0).collect()
    }
}
impl Screen {
    fn blank(&self) -> Cell {
        // erasing paints with the current background, as programs expect
        Cell { ch: ' ', st: Style { bg: self.st.bg, ..Default::default() } }
    }
    fn up(&mut self, n: usize) {
        for _ in 0..n.min(self.h) {
            let l = self.lines.remove(self.top);
            if self.top == 0 && !self.alt {
                self.past.push_back(l);
                if self.past.len() > PAST {
                    self.past.pop_front();
                }
            }
            self.lines.insert(self.bottom, vec![self.blank(); self.w])
        }
    }
    fn down(&mut self, n: usize) {
        for _ in 0..n.min(self.h) {
            self.lines.remove(self.bottom);
            self.lines.insert(self.top, vec![self.blank(); self.w])
        }
    }
    fn feed_line(&mut self) {
        if self.y == self.bottom { self.up(1) } else if self.y + 1 < self.h { self.y += 1 }
    }
    fn go(&mut self, x: usize, y: usize) {
        self.x = x.min(self.w - 1);
        self.y = y.min(self.h - 1);
        self.full = false
    }
    fn clear(&mut self, y: usize, a: usize, b: usize) {
        let c = self.blank();
        if let Some(l) = self.lines.get_mut(y) {
            let b = b.min(l.len());
            if a < b {
                l[a..b].fill(c)
            }
        }
    }
    fn swap(&mut self, on: bool) {
        if on == self.alt {
            return;
        }
        if on {
            let l = std::mem::replace(&mut self.lines, vec![vec![Cell::default(); self.w]; self.h]);
            self.other = Some((l, self.x, self.y));
            self.go(0, 0)
        } else if let Some((l, x, y)) = self.other.take() {
            self.lines = l;
            self.go(x, y)
        }
        self.alt = on;
        (self.top, self.bottom) = (0, self.h - 1)
    }
    fn color(p: &mut dyn Iterator<Item = u16>) -> Option<Ink> {
        match p.next()? {
            5 => Some(Ink::Pal(p.next()? as u8)),
            2 => Some(Ink::Rgb(p.next()? as u8, p.next()? as u8, p.next()? as u8)),
            _ => None,
        }
    }
    fn sgr(&mut self, ps: &vte::Params) {
        // 38:2::r:g:b and 38;2;r;g;b mean the same
        let mut flat: Vec<u16> = vec![];
        for p in ps.iter() {
            if p.len() > 1 && matches!(p[0], 38 | 48) && p[1] == 2 && p.len() >= 6 {
                flat.extend([p[0], 2, p[3], p[4], p[5]])
            } else if p.len() > 1 && p[0] == 4 {
                flat.push(if p[1] == 0 { 24 } else { 4 })
            } else {
                flat.extend(p)
            }
        }
        if flat.is_empty() {
            flat.push(0)
        }
        let mut i = flat.into_iter();
        while let Some(n) = i.next() {
            let s = &mut self.st;
            match n {
                0 => *s = Style::default(),
                1 => s.bold = true,
                2 => s.dim = true,
                4 => s.under = true,
                7 => s.flip = true,
                9 => s.strike = true,
                22 => (s.bold, s.dim) = (false, false),
                24 => s.under = false,
                27 => s.flip = false,
                29 => s.strike = false,
                30..=37 => s.fg = Ink::Pal(n as u8 - 30),
                40..=47 => s.bg = Ink::Pal(n as u8 - 40),
                90..=97 => s.fg = Ink::Pal(n as u8 - 82),
                100..=107 => s.bg = Ink::Pal(n as u8 - 92),
                39 => s.fg = Ink::Own,
                49 => s.bg = Ink::Own,
                38 => {
                    if let Some(c) = Self::color(&mut i) {
                        s.fg = c
                    }
                }
                48 => {
                    if let Some(c) = Self::color(&mut i) {
                        s.bg = c
                    }
                }
                _ => {}
            }
        }
    }
    fn mode(&mut self, n: u16, on: bool) {
        match n {
            1 => self.app_keys = on,
            7 => self.wrap = on,
            25 => self.cursor = on,
            47 | 1047 | 1049 => self.swap(on),
            2004 => self.mark_paste = on,
            _ => {}
        }
    }
    /// The letters of a line, without the blanks at its end.
    pub fn text(l: &Line) -> String {
        l.iter().filter(|c| c.ch != '\0').map(|c| c.ch).collect::<String>().trim_end().to_string()
    }
}
impl vte::Perform for Screen {
    fn print(&mut self, c: char) {
        if on_top(c) {
            return;
        }
        let two = wide(c);
        if self.full && self.wrap || two && self.x + 1 >= self.w {
            self.x = 0;
            self.feed_line()
        }
        self.full = false;
        let (x, y, st) = (self.x, self.y, self.st);
        self.lines[y][x] = Cell { ch: c, st };
        if two && x + 1 < self.w {
            self.lines[y][x + 1] = Cell { ch: '\0', st }
        }
        let n = 1 + two as usize;
        if x + n >= self.w {
            self.x = self.w - 1;
            self.full = true
        } else {
            self.x += n
        }
    }
    fn execute(&mut self, b: u8) {
        match b {
            8 => self.go(self.x.saturating_sub(1), self.y),
            9 => {
                let x = (self.x + 1..self.w).find(|i| self.tabs[*i]).unwrap_or(self.w - 1);
                self.go(x, self.y)
            }
            10..=12 => {
                self.full = false;
                self.feed_line()
            }
            13 => self.go(0, self.y),
            _ => {}
        }
    }
    fn csi_dispatch(&mut self, ps: &vte::Params, mid: &[u8], _: bool, a: char) {
        let p: Vec<u16> = ps.iter().map(|p| p[0]).collect();
        let g = |i: usize, d: usize| p.get(i).copied().filter(|v| *v > 0).map_or(d, |v| v as usize);
        let raw = p.first().copied().unwrap_or(0);
        if mid == b"?" {
            if matches!(a, 'h' | 'l') {
                p.iter().for_each(|n| self.mode(*n, a == 'h'))
            }
            return;
        }
        if !mid.is_empty() {
            return;
        }
        let (x, y) = (self.x, self.y);
        match a {
            'A' => self.go(x, y.saturating_sub(g(0, 1))),
            'B' | 'e' => self.go(x, y + g(0, 1)),
            'C' | 'a' => self.go(x + g(0, 1), y),
            'D' => self.go(x.saturating_sub(g(0, 1)), y),
            'E' => self.go(0, y + g(0, 1)),
            'F' => self.go(0, y.saturating_sub(g(0, 1))),
            'G' | '`' => self.go(g(0, 1) - 1, y),
            'd' => self.go(x, g(0, 1) - 1),
            'H' | 'f' => self.go(g(1, 1) - 1, g(0, 1) - 1),
            'J' => {
                let w = self.w;
                match raw {
                    0 => {
                        self.clear(y, x, w);
                        (y + 1..self.h).for_each(|i| self.clear(i, 0, w))
                    }
                    1 => {
                        (0..y).for_each(|i| self.clear(i, 0, w));
                        self.clear(y, 0, x + 1)
                    }
                    2 => (0..self.h).for_each(|i| self.clear(i, 0, w)),
                    3 => self.past.clear(),
                    _ => {}
                }
            }
            'K' => match raw {
                0 => self.clear(y, x, self.w),
                1 => self.clear(y, 0, x + 1),
                _ => self.clear(y, 0, self.w),
            },
            'X' => self.clear(y, x, x + g(0, 1)),
            'P' | '@' => {
                let n = g(0, 1).min(self.w - x);
                let b = self.blank();
                let l = &mut self.lines[y];
                if a == 'P' {
                    l.drain(x..x + n);
                    l.resize(self.w, b)
                } else {
                    (0..n).for_each(|_| l.insert(x, b));
                    l.truncate(self.w)
                }
            }
            'L' | 'M' if y >= self.top && y <= self.bottom => {
                let t = std::mem::replace(&mut self.top, y);
                // lines taken out here don't belong to the past
                let alt = std::mem::replace(&mut self.alt, true);
                if a == 'L' { self.down(g(0, 1)) } else { self.up(g(0, 1)) }
                self.alt = alt;
                self.top = t
            }
            'S' => self.up(g(0, 1)),
            'T' => self.down(g(0, 1)),
            'r' => {
                let (t, b) = (g(0, 1) - 1, g(1, self.h).min(self.h) - 1);
                if t < b {
                    (self.top, self.bottom) = (t, b);
                    self.go(0, 0)
                }
            }
            'm' => self.sgr(ps),
            's' => self.kept = (x, y, self.st),
            'u' => {
                let k = self.kept;
                self.go(k.0, k.1);
                self.st = k.2
            }
            'n' if raw == 6 => self.reply.extend(format!("\x1b[{};{}R", y + 1, x + 1).bytes()),
            'n' if raw == 5 => self.reply.extend(b"\x1b[0n"),
            'c' if raw == 0 => self.reply.extend(b"\x1b[?62;22c"),
            _ => {}
        }
    }
    fn esc_dispatch(&mut self, mid: &[u8], _: bool, b: u8) {
        if !mid.is_empty() {
            return;
        }
        match b {
            b'7' => self.kept = (self.x, self.y, self.st),
            b'8' => {
                let k = self.kept;
                self.go(k.0, k.1);
                self.st = k.2
            }
            b'D' => self.feed_line(),
            b'E' => {
                self.x = 0;
                self.feed_line()
            }
            b'M' => {
                if self.y == self.top { self.down(1) } else { self.y = self.y.saturating_sub(1) }
            }
            b'c' => {
                self.swap(false);
                self.st = Style::default();
                (0..self.h).for_each(|i| self.clear(i, 0, self.w));
                self.go(0, 0);
                (self.top, self.bottom, self.cursor) = (0, self.h - 1, true)
            }
            _ => {}
        }
    }
    fn osc_dispatch(&mut self, p: &[&[u8]], _: bool) {
        // titles only; a program can't read or set anything else through here
        if let [b"0" | b"2", t, ..] = p {
            self.title = String::from_utf8_lossy(t).chars().filter(|c| !c.is_control()).take(120).collect()
        }
    }
}

/// What a key sends.
pub fn key(k: &crate::ui::Key, app: bool, shift: bool, ctrl: bool, alt: bool) -> Vec<u8> {
    use crate::ui::Key::*;
    let m = 1 + shift as u8 + alt as u8 * 2 + ctrl as u8 * 4;
    let arrow = |c: char| if m > 1 { format!("\x1b[1;{m}{c}") } else if app { format!("\x1bO{c}") } else { format!("\x1b[{c}") };
    let tilde = |n: u8| if m > 1 { format!("\x1b[{n};{m}~") } else { format!("\x1b[{n}~") };
    match k {
        Up => arrow('A'),
        Down => arrow('B'),
        Right => arrow('C'),
        Left => arrow('D'),
        Home => arrow('H'),
        End => arrow('F'),
        PgUp => tilde(5),
        PgDn => tilde(6),
        Del => tilde(3),
        Enter => "\r".into(),
        Esc => "\x1b".into(),
        Tab => if shift { "\x1b[Z" } else { "\t" }.into(),
        Back => if ctrl { "\x17" } else { "\x7f" }.into(),
        F(n @ 1..=4) => format!("\x1bO{}", (b'O' + n) as char),
        F(n) => tilde([15, 17, 18, 19, 20, 21, 23, 24].get(*n as usize - 5).copied().unwrap_or(24)),
        Cmd(c) if c.is_ascii_lowercase() => ((*c as u8 & 0x1f) as char).to_string(),
        Cmd(_) => String::new(),
    }
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn show(t: &Term) -> Vec<String> {
        t.s.lines.iter().map(Screen::text).collect()
    }
    #[test]
    fn letters_lines_and_wrapping() {
        let mut t = Term::new(6, 3);
        t.feed("héllo wörld\r\nab\tc".as_bytes());
        assert_eq!(show(&t), ["héllo", "wörld", "ab   c"]);
        t.feed(b"\r\nnext");
        assert_eq!((show(&t)[2].as_str(), t.s.past.len(), Screen::text(&t.s.past[0]).as_str()), ("next", 1, "héllo"));
        let mut t = Term::new(5, 2);
        t.feed("ab漢字c".as_bytes());
        assert_eq!(show(&t), ["ab漢", "字c"]);
        // a full line only wraps when something follows
        let mut t = Term::new(3, 2);
        t.feed(b"abc\rx");
        assert_eq!(show(&t), ["xbc", ""]);
    }
    #[test]
    fn moving_erasing_and_regions() {
        let mut t = Term::new(10, 5);
        t.feed(b"1\r\n2\r\n3\r\n4\r\n5\x1b[2;4r\x1b[4;1H\nX\x1b[r\x1b[1;1Hone\x1b[5;3Hend\x1b[1K!");
        assert_eq!(show(&t), ["one", "3", "4", "X", "     !"]);
        assert!(t.s.past.is_empty());
        t.feed(b"\x1b[2;1H\x1b[L\x1b[2J\x1b[Habcdef\x1b[1;3H\x1b[2P\x1b[@_");
        assert_eq!(show(&t)[0], "ab_ef");
        t.feed(b"\x1b[6n");
        assert_eq!(t.s.reply, b"\x1b[1;4R");
    }
    #[test]
    fn colors_and_the_other_screen() {
        let mut t = Term::new(20, 3);
        t.feed(b"\x1b[1;31mred\x1b[0;38;5;200mpink\x1b[48;2;1;2;3mx\x1b[m.\x1b]0;My title\x07");
        let l = &t.s.lines[0];
        assert!(l[0].st.bold && l[0].st.fg == Ink::Pal(1) && l[3].st.fg == Ink::Pal(200) && !l[3].st.bold && l[7].st.bg == Ink::Rgb(1, 2, 3) && l[8].st == Style::default());
        assert_eq!(t.s.title, "My title");
        t.feed(b"\x1b[?1049h\x1b[?25leditor\x1b[?1049l\x1b[?25h");
        assert_eq!((show(&t)[0].as_str(), t.s.cursor, t.s.x), ("redpinkx.", true, 9));
    }
    #[test]
    fn a_new_size_keeps_the_text() {
        let mut t = Term::new(10, 4);
        t.feed(b"1\r\n2\r\n3\r\n4");
        t.resize(8, 2);
        assert_eq!((show(&t), t.s.past.len(), t.s.y), (vec!["3".to_string(), "4".into()], 2, 1));
        t.resize(12, 4);
        assert_eq!((show(&t), t.s.y), (vec!["1".to_string(), "2".into(), "3".into(), "4".into()], 3));
    }
    #[test]
    fn noise_does_no_harm() {
        let mut t = Term::new(9, 4);
        let mut s = 7u32;
        for i in 0..200_000u32 {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let b = if s >> 28 == 0 { 0x1b } else if s >> 27 == 3 { b'[' } else { (s >> 20) as u8 };
            t.feed(&[b]);
            if i % 5000 == 0 {
                t.resize(2 + (s >> 26) as usize, 1 + (s >> 29) as usize)
            }
            t.s.reply.clear()
        }
        assert!(t.s.lines.len() == t.s.h && t.s.lines.iter().all(|l| l.len() == t.s.w) && t.s.x < t.s.w && t.s.y < t.s.h);
    }
    #[test]
    fn keys() {
        use crate::ui::Key;
        assert_eq!(key(&Key::Up, false, false, false, false), b"\x1b[A");
        assert_eq!(key(&Key::Up, true, false, false, false), b"\x1bOA");
        assert_eq!(key(&Key::Left, true, false, true, false), b"\x1b[1;5D");
        assert_eq!(key(&Key::Cmd('c'), false, false, true, false), [3]);
        assert_eq!(key(&Key::F(5), false, false, false, false), b"\x1b[15~");
        assert_eq!(key(&Key::F(1), false, false, false, false), b"\x1bOP");
    }
}
