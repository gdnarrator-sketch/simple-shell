//! The calculator of Simple Shell, and an example of a small .sse app.
use sse::*;

struct Calc {
    /// What is being typed, such as `12+3×4`
    line: String,
    /// It is an answer: the next digit starts over, the next sign goes on with it
    done: bool,
    old: Vec<(String, String)>,
    copied: i64,
}
impl Default for Calc {
    fn default() -> Calc {
        let old = load("history").map(|b| String::from_utf8_lossy(&b).lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect()).unwrap_or_default();
        Calc { line: String::new(), done: false, old, copied: 0 }
    }
}
const SIGNS: [char; 5] = ['+', '−', '×', '÷', '^'];

/// Reads a sum: ^ before × and ÷ before + and −, with brackets, and % as a hundredth.
struct Sum<'a> {
    s: std::iter::Peekable<std::str::Chars<'a>>,
    deep: u32,
}
impl Sum<'_> {
    fn all(&mut self) -> Option<f64> {
        let mut a = self.product()?;
        while let Some(c) = self.s.peek().copied().filter(|c| "+−".contains(*c)) {
            self.s.next();
            let b = self.product()?;
            a = if c == '+' { a + b } else { a - b }
        }
        Some(a)
    }
    fn product(&mut self) -> Option<f64> {
        let mut a = self.power()?;
        while let Some(c) = self.s.peek().copied().filter(|c| "×÷".contains(*c)) {
            self.s.next();
            let b = self.power()?;
            a = if c == '×' { a * b } else { a / b }
        }
        Some(a)
    }
    fn power(&mut self) -> Option<f64> {
        if self.s.next_if_eq(&'−').is_some() {
            return Some(-self.power()?);
        }
        let a = self.one()?;
        if self.s.next_if_eq(&'^').is_some() { Some(a.powf(self.power()?)) } else { Some(a) }
    }
    fn one(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 200 {
            return None;
        }
        let mut a = if self.s.next_if_eq(&'(').is_some() {
            let a = self.all()?;
            self.s.next_if_eq(&')');
            a
        } else {
            let mut t = String::new();
            while let Some(c) = self.s.next_if(|c| c.is_ascii_digit() || *c == '.' || *c == 'e') {
                t.push(c);
                if c == 'e' {
                    if let Some(c) = self.s.next_if(|c| "+−".contains(*c)) {
                        t.push(if c == '+' { '+' } else { '-' })
                    }
                }
            }
            t.parse().ok()?
        };
        while self.s.next_if_eq(&'%').is_some() {
            a /= 100.
        }
        Some(a)
    }
}
fn solve(s: &str) -> Option<f64> {
    let mut p = Sum { s: s.chars().peekable(), deep: 0 };
    let a = p.all()?;
    p.s.peek().is_none().then_some(a)
}
/// Twelve digits are shown, so 0.1 + 0.2 is 0.3.
fn show(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() { "Not a number".into() } else { "Too large".into() };
    }
    if v == 0. {
        return "0".into();
    }
    let e = v.abs().log10().floor() as i32;
    let s = if (-7..15).contains(&e) {
        let s = format!("{:.*}", (11 - e).clamp(0, 18) as usize, v);
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    } else {
        let s = format!("{v:.10e}");
        let (a, b) = s.split_once('e').unwrap();
        format!("{}e{}", a.trim_end_matches('0').trim_end_matches('.'), b)
    };
    s.replace('-', "−")
}
impl Calc {
    fn press(&mut self, c: char) {
        let sign = SIGNS.contains(&c);
        if self.done {
            self.done = false;
            if !(sign || c == '%') || solve(&self.line).is_none() {
                self.line.clear()
            }
        }
        let last = self.line.chars().last();
        if sign {
            if last.is_some_and(|l| SIGNS.contains(&l)) && !(c == '−' && last != Some('−')) {
                self.line.pop();
            }
            if self.line.is_empty() && c != '−' {
                self.line.push('0')
            }
        } else if c == '.' {
            let n: String = self.line.chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if n.contains('.') {
                return;
            }
            if n.is_empty() {
                self.line.push('0')
            }
        } else if c == '%' && !last.is_some_and(|l| l.is_ascii_digit() || l == ')' || l == '%') {
            return;
        }
        if self.line.chars().count() < 120 {
            self.line.push(c)
        }
    }
    fn answer(&mut self) {
        if self.done || self.line.is_empty() {
            return;
        }
        if let Some(v) = solve(&self.line) {
            let a = show(v);
            if a != self.line {
                self.old.retain(|o| o.0 != self.line);
                self.old.insert(0, (self.line.clone(), a.clone()));
                self.old.truncate(50);
                self.keep()
            }
            self.line = a;
            self.done = true
        }
    }
    fn keep(&self) {
        let s: Vec<String> = self.old.iter().map(|(a, b)| format!("{a}\t{b}")).collect();
        save("history", s.join("\n").as_bytes());
    }
    fn flip(&mut self) {
        let at = self.line.char_indices().rev().take_while(|(_, c)| c.is_ascii_digit() || *c == '.').last().map_or(self.line.len(), |x| x.0);
        let head = &self.line[..at];
        if let Some(h) = head.strip_suffix('−').filter(|h| h.is_empty() || h.ends_with(|c| SIGNS.contains(&c) || c == '(')) {
            self.line = format!("{h}{}", &self.line[at..])
        } else {
            self.line.insert(at, '−')
        }
        self.done = false
    }
}
impl App for Calc {
    fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) {
        // ---- the keyboard
        for c in ui.typed().chars() {
            match c {
                '0'..='9' | '.' | '+' | '%' | '^' | '(' | ')' => self.press(c),
                ',' => self.press('.'),
                '-' => self.press('−'),
                '*' | 'x' => self.press('×'),
                '/' | ':' => self.press('÷'),
                '=' => self.answer(),
                _ => {}
            }
        }
        if ui.key(Key::Enter) {
            self.answer()
        }
        if ui.key(Key::Back) {
            if self.done {
                self.line.clear()
            } else {
                self.line.pop();
            }
            self.done = false
        }
        if ui.key(Key::Esc) || ui.key(Key::Delete) {
            self.line.clear();
            self.done = false
        }
        let side = if w >= 380. { 168. } else { 0. };
        let (w, pad) = (w - side, 14.);
        // ---- what it says
        let top = (h * 0.27).clamp(78., 130.);
        let hint = if self.done { self.old.first().map(|o| o.0.clone()).unwrap_or_default() } else { solve(&self.line).map(show).filter(|a| *a != self.line).unwrap_or_default() };
        ui.text(area(pad, 12., w - 2. * pad, 20.), &hint, Font::new(14.), ui.tone(Tone::Soft), Side::Right);
        let t = if self.line.is_empty() { "0" } else { &self.line };
        let mut size = (top * 0.42).min(48.);
        while size > 17. && ui.measure(t, Font::new(size).light()) > w - 2. * pad {
            size -= 1.
        }
        let shown = area(pad, 32., w - 2. * pad, top - 38.);
        // the end of a long line matters most
        let mut cut = t;
        while ui.measure(cut, Font::new(size).light()) > shown.w && cut.chars().count() > 1 {
            cut = &cut[cut.chars().next().unwrap().len_utf8()..]
        }
        ui.text(shown, cut, Font::new(size).light(), ui.ink(), Side::Right);
        if ui.touch(1, shown).clicked && ui.copy(&self.line.replace('−', "-")) {
            self.copied = now()
        }
        if now() - self.copied < 1200 {
            ui.text(area(pad, 12., 80., 20.), "Copied", Font::new(12.).medium(), ui.accent(), Side::Left);
            ui.again(0.2)
        }
        // ---- the keys
        const KEYS: [[&str; 4]; 5] = [["C", "±", "%", "÷"], ["7", "8", "9", "×"], ["4", "5", "6", "−"], ["1", "2", "3", "+"], ["0", ".", "^", "="]];
        let gap = 7.;
        let (kw, kh) = ((w - 2. * pad - 3. * gap) / 4., (h - top - pad - 4. * gap) / 5.);
        let round = (ui.corner() * 1.6).min(kh / 2.);
        let mut hit = None;
        for (y, row) in KEYS.iter().enumerate() {
            for (x, k) in row.iter().enumerate() {
                let id = 10 + (y * 4 + x) as u32;
                let a = area(pad + x as f32 * (kw + gap), top + y as f32 * (kh + gap), kw, kh);
                let e = ui.touch(id, a);
                let glow = ui.ease(id, if e.held { 1. } else if e.over { 0.5 } else { 0. }, 24.);
                let main = x == 3;
                let (base, ink) = if main { (ui.accent(), Color::WHITE) } else if y == 0 { (ui.ink().alpha(0.16), ui.ink()) } else { (ui.ink().alpha(0.075), ui.ink()) };
                ui.fill(a, round, base);
                ui.fill(a, round, if main { Color::WHITE } else { ui.ink() }.alpha(0.16 * glow));
                ui.text(a, k, Font::new((kh * 0.42).clamp(15., 24.)).medium(), ink, Side::Middle);
                if e.clicked {
                    hit = Some(*k)
                }
            }
        }
        match hit {
            Some("C") => {
                self.line.clear();
                self.done = false
            }
            Some("±") => self.flip(),
            Some("=") => self.answer(),
            Some(k) => self.press(k.chars().next().unwrap()),
            None => {}
        }
        // ---- what was worked out before
        if side > 0. {
            ui.fill(area(w, 0., 1., h), 0., ui.tone(Tone::Line));
            ui.text(area(w + 14., 12., 90., 20.), "History", Font::new(13.).bold(), ui.ink(), Side::Left);
            if !self.old.is_empty() && ui.tool(2, area(w + side - 36., 10., 26., 24.), "trash-2", false) {
                self.old.clear();
                self.keep()
            }
            if self.old.is_empty() {
                ui.para(area(w + 14., 40., side - 28., 60.), "Your sums will be here.", Font::new(12.), ui.tone(Tone::Faint));
            }
            let mut take = None;
            let list = area(w + 1., 40., side - 1., h - 48.);
            let old = &self.old;
            ui.scroll(3, list, old.len() as f32 * 46., |ui, y| {
                for (i, (a, b)) in old.iter().enumerate() {
                    let q = area(w + 6., y + i as f32 * 46., side - 14., 44.);
                    if q.y + q.h < list.y || q.y > list.y + list.h {
                        continue;
                    }
                    let e = ui.touch(100 + i as u32, q);
                    if e.over {
                        ui.fill(q, 7., ui.tone(Tone::Hover))
                    }
                    ui.text(area(q.x + 8., q.y + 5., q.w - 16., 16.), a, Font::new(11.5), ui.tone(Tone::Soft), Side::Right);
                    ui.text(area(q.x + 8., q.y + 20., q.w - 16., 20.), b, Font::new(15.).medium(), ui.ink(), Side::Right);
                    if e.clicked {
                        take = Some(b.clone())
                    }
                }
            });
            if let Some(b) = take {
                (self.line, self.done) = (b, true)
            }
        }
    }
}
sse::start!(Calc);
