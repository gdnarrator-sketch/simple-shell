//! Text Editor: plain text and code with colors, in tabs. Keeps the file's line ends and never touches a file by itself.
use super::*;
use crate::views::edit::{Opt, Page};
use std::path::Path;

struct Tab {
    path: Option<PathBuf>,
    page: Page,
    /// Changed since it was saved
    new: bool,
    crlf: bool,
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Plain, Code(&'static [&'static str], &'static str), Marked, Mail }
/// How a file is colored, by its ending: the words that stand out, and how a remark begins.
pub fn kind(name: &str) -> Kind {
    const C: &[&str] = &["if", "else", "for", "while", "return", "break", "continue", "switch", "case", "default", "do", "struct", "enum", "class", "public", "private", "protected", "static", "const", "void", "int", "float", "double", "char", "bool", "long", "new", "delete", "try", "catch", "throw", "using", "namespace", "include", "define", "true", "false", "null", "nullptr", "this", "import", "package", "final", "extends", "implements", "interface", "abstract", "override", "virtual", "string", "var", "func", "type", "go", "defer", "range", "map", "chan", "foreach", "in", "async", "await", "let", "fn", "mut", "pub", "impl", "trait", "match", "use", "mod", "self", "Self", "crate", "where", "move", "ref", "as", "loop", "unsafe", "dyn", "super", "function", "typeof", "instanceof", "export", "from", "of", "yield", "undefined"];
    const PY: &[&str] = &["def", "class", "if", "elif", "else", "for", "while", "return", "import", "from", "as", "with", "try", "except", "finally", "raise", "lambda", "pass", "break", "continue", "in", "is", "not", "and", "or", "None", "True", "False", "global", "yield", "async", "await", "del", "self", "then", "fi", "do", "done", "echo", "export", "function", "case", "esac", "end", "local", "nil", "true", "false"];
    let e = name.rsplit_once('.').map_or("", |e| e.1).to_lowercase();
    match e.as_str() {
        "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "java" | "js" | "jsx" | "ts" | "tsx" | "go" | "swift" | "kt" | "php" | "css" | "scss" | "json" | "luau" | "zig" => Kind::Code(C, "//"),
        "py" | "sh" | "rb" | "toml" | "yaml" | "yml" | "ini" | "conf" | "ps1" | "r" | "pl" | "cfg" => Kind::Code(PY, "#"),
        "lua" | "sql" => Kind::Code(PY, "--"),
        "md" | "markdown" => Kind::Marked,
        "html" | "htm" | "xml" | "svg" | "xaml" => Kind::Mail,
        _ => Kind::Plain,
    }
}
fn paint(t: &str, words: &[&str], note: &str, dark: bool) -> Vec<(usize, usize, Col)> {
    let (kw, st, no, nu) = if dark { (0xff7ab2, 0xff8170, 0x7f8c98, 0xd9c97c) } else { (0xad3da4, 0xc4401d, 0x707f8c, 0x3344cc) };
    let c: Vec<char> = t.chars().collect();
    let note: Vec<char> = note.chars().collect();
    let mut v = vec![];
    let mut i = 0;
    while i < c.len() {
        if c[i..].starts_with(&note) { v.push((i, c.len(), rgb(no))); break }
        if matches!(c[i], '"' | '\'' | '`') {
            let q = c[i];
            let mut j = i + 1;
            while j < c.len() && c[j] != q { j += if c[j] == '\\' { 2 } else { 1 } }
            let e = (j + 1).min(c.len());
            // a lone apostrophe is a letter's own, or a lifetime
            if j < c.len() || q == '"' { v.push((i, e, rgb(st))); i = e; continue }
        }
        if c[i].is_alphanumeric() || c[i] == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.' && c[s].is_ascii_digit()) { i += 1 }
            let w: String = c[s..i].iter().collect();
            if c[s].is_ascii_digit() { v.push((s, i, rgb(nu))) } else if words.contains(&w.as_str()) { v.push((s, i, rgb(kw))) }
            continue
        }
        i += 1
    }
    v
}
fn brush(k: Kind) -> Option<fn(&str, &crate::theme::Theme) -> Vec<(usize, usize, Col)>> {
    match k {
        Kind::Plain => None,
        Kind::Code(_, "//") => Some(|t, th| { let Kind::Code(w, n) = kind("a.rs") else { return vec![] }; paint(t, w, n, th.dark) }),
        Kind::Code(_, "#") => Some(|t, th| { let Kind::Code(w, n) = kind("a.py") else { return vec![] }; paint(t, w, n, th.dark) }),
        Kind::Code(..) => Some(|t, th| { let Kind::Code(w, n) = kind("a.lua") else { return vec![] }; paint(t, w, n, th.dark) }),
        Kind::Marked => Some(|t, th| {
            let n = t.chars().count();
            let s = t.trim_start();
            if s.starts_with('#') { vec![(0, n, th.accent)] } else if s.starts_with('>') { vec![(0, n, th.text2)] } else if s.starts_with("- ") || s.starts_with("* ") { let a = n - s.chars().count(); vec![(a, a + 1, th.accent)] } else { paint(t, &[], "\u{0}", th.dark).into_iter().filter(|x| t.chars().nth(x.0) == Some('`')).collect() }
        }),
        Kind::Mail => Some(|t, th| {
            let (mut v, mut open) = (vec![], None);
            for (i, c) in t.chars().enumerate() { match c { '<' => open = Some(i), '>' => if let Some(a) = open.take() { v.push((a, i + 1, th.accent)) }, _ => {} } }
            v
        }),
    }
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Ways { size: f32, wrap: bool, numbers: bool }
impl Default for Ways { fn default() -> Ways { Ways { size: 13.5, wrap: true, numbers: true } } }
pub struct Text {
    tabs: Vec<Tab>,
    at: usize,
    find: Option<[String; 2]>,
    ways: Ways,
    note: (String, f32),
    /// A tab that is about to go with changes in it
    ask: Option<usize>,
    /// Texts that aren't saved yet are kept aside, so nothing is lost when the PC goes off
    aside: std::time::Instant,
    late: bool,
}
impl Text {
    pub fn new(what: &str) -> Text {
        let mut t = Text { tabs: vec![], at: 0, find: None, ways: load("texteditor"), note: Default::default(), ask: None, aside: std::time::Instant::now(), late: false };
        for (p, s, crlf) in load::<Vec<(String, String, bool)>>("texteditor-open") {
            let p = Some(PathBuf::from(p)).filter(|p| !p.as_os_str().is_empty());
            t.tabs.push(Tab { kind: p.as_ref().map_or(Kind::Plain, |p| kind(&p.to_string_lossy())), path: p, page: Page::new(&s), new: true, crlf })
        }
        if !what.is_empty() { t.open(Path::new(what)) }
        if t.tabs.is_empty() { t.blank() }
        t
    }
    fn blank(&mut self) { self.tabs.push(Tab { path: None, page: Page::default(), new: false, crlf: cfg!(windows), kind: Kind::Plain }); self.at = self.tabs.len() - 1 }
    fn put_aside(&mut self) {
        let l: Vec<(String, String, bool)> = self.tabs.iter().filter(|t| t.new).map(|t| (t.path.as_ref().map_or(String::new(), |p| p.to_string_lossy().into()), t.page.text(), t.crlf)).collect();
        save("texteditor-open", &l);
        (self.aside, self.late) = (std::time::Instant::now(), false)
    }
    fn say(&mut self, s: &str) { self.note = (s.into(), 3.) }
    pub fn open(&mut self, p: &Path) {
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_deref() == Some(p)) { self.at = i; return }
        if std::fs::metadata(p).map_or(0, |m| m.len()) > 8 << 20 { return self.say("This file is too large to edit here") }
        let Ok(b) = std::fs::read(p) else { return self.say("This file can't be read") };
        // sixteen-bit text has a mark in front; zeros elsewhere mean it isn't text
        let s = if b.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else if b.contains(&0) { return self.say("This isn't a text file") } else { String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect()) };
        let s = s.trim_start_matches('\u{feff}');
        let t = Tab { path: Some(p.into()), crlf: s.contains("\r\n"), page: Page::new(s), new: false, kind: kind(&p.to_string_lossy()) };
        if self.tabs.len() == 1 && self.tabs[0].path.is_none() && self.tabs[0].page.is_empty() { self.tabs.clear() }
        self.tabs.push(t);
        self.at = self.tabs.len() - 1
    }
    fn save_as(&mut self, p: &Path) {
        let t = &mut self.tabs[self.at];
        let s = t.page.text();
        let s = if t.crlf { s.replace('\n', "\r\n") } else { s };
        // first beside it, so a full disk doesn't cost the old file
        let part = p.with_extension("saving");
        let ok = std::fs::write(&part, &s).is_ok() && (std::fs::rename(&part, p).is_ok() || std::fs::write(p, &s).is_ok());
        let _ = std::fs::remove_file(&part);
        if ok { (t.new, t.kind, t.path) = (false, kind(&p.to_string_lossy()), Some(p.into())); self.late = true; self.say("Saved") } else { self.say("It couldn't be saved there") }
    }
    fn save(&mut self, cx: &mut Cx) {
        match self.tabs[self.at].path.clone() {
            Some(p) => self.save_as(&p),
            None => cx.send(Cmd::App("suite-save".into(), format!("text\n{}\ntxt", first(&self.tabs[self.at].page)))),
        }
    }
    fn shut(&mut self, i: usize) {
        self.tabs.remove(i);
        self.late = true;
        if self.tabs.is_empty() { self.blank() }
        self.at = self.at.min(self.tabs.len() - 1)
    }
}
fn first(p: &Page) -> String {
    let t: String = p.text().lines().find(|l| !l.trim().is_empty()).unwrap_or("Untitled").trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(40).collect();
    if t.trim().is_empty() { "Untitled".into() } else { t.trim().into() }
}
impl Tool for Text {
    fn title(&self) -> Option<String> { self.tabs.get(self.at).and_then(|t| t.path.as_ref()).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()) }
    fn has_sheet(&self) -> bool { self.ask.is_some() }
    fn bye(&mut self) { self.put_aside() }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "file" => self.open(Path::new(v)),
            "save" => self.save_as(Path::new(v)),
            "wrap" => self.ways.wrap = !self.ways.wrap,
            "numbers" => self.ways.numbers = !self.ways.numbers,
            "size" => self.ways.size = (self.ways.size + v.parse::<f32>().unwrap_or(0.)).clamp(9., 32.),
            "ends" => { let t = &mut self.tabs[self.at]; t.crlf = !t.crlf; t.new = true }
            _ => return,
        }
        save("texteditor", &self.ways);
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let q = k.q;
        top(ui, q, k.bar);
        // ---- tabs beside the window's buttons
        let mut x = q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let y0 = x;
        let hit = group(ui, &mut x, k.cy, "tx-t", &[("folder-open", true), ("save", true), ("search", true), ("ellipsis", true)]);
        let room = x - q.x - k.left - 46.;
        let w = (room / self.tabs.len() as f32).min(190.);
        let mut shut = None;
        for i in 0..self.tabs.len() {
            let t = &self.tabs[i];
            let b = r(q.x + k.left + 8. + i as f32 * w, k.cy - 15., w - 5., 30.);
            let o = ui.click(hid("tx-tab", i), b);
            let on = i == self.at;
            if on { ui.c.rr(b, 9., th.text.a(0.09)) } else if o.hover { ui.c.rr(b, 9., th.text.a(0.045)) }
            let n = t.path.as_ref().and_then(|p| p.file_name()).map_or(first(&t.page), |n| n.to_string_lossy().into_owned());
            let f = F(12.8, if on { SEMI } else { REG });
            ui.c.text(r(b.x + 24., b.y, b.w - 36., b.h), &fit(&n, f, b.w - 36., true), f, if on { th.text } else { th.text2 }, Al::L);
            let c = R::center(b.x + 13., b.cy(), 18., 18.);
            let s = ui.click(hid("tx-shut", i), c);
            if t.new && !s.hover && !o.hover { ui.c.circle(c.cx(), c.cy(), 3.4, th.text2) } else if on || o.hover { ui.c.sym_w("x", c.cx(), c.cy(), 11., th.text2.a(if s.hover { 1.5 } else { 1. }), 2.6) }
            if s.clicked { shut = Some(i) } else if o.clicked { self.at = i }
            if o.middle { shut = Some(i) }
        }
        if ui.tool(hid("tx-plus", 0), R::center(q.x + k.left + 24. + self.tabs.len() as f32 * w, k.cy, 26., 26.), "plus", false, false).clicked { self.blank() }
        if let Some(i) = shut { if self.tabs[i].new { self.at = i; self.ask = Some(i) } else { self.shut(i) } }
        let cmd = |ui: &Ui, c: char| ui.i.focused && ui.key(Key::Cmd(c));
        if hit == Some(0) || cmd(ui, 'o') { ui.cx.send(Cmd::App("suite-pick".into(), "text\nText and code\n*.*".into())) }
        if hit == Some(1) || cmd(ui, 's') { self.save(ui.cx) }
        if hit == Some(2) || cmd(ui, 'f') { self.find = if self.find.is_some() && hit.is_some() { None } else { ui.m.focus = hid("tx-find", 0); Some([self.tabs[self.at].page.picked(), String::new()]) } }
        if cmd(ui, 'n') || cmd(ui, 't') { self.blank() }
        if hit == Some(3) {
            let t = &self.tabs[self.at];
            let c = |s: &str| todo("text", s);
            drop_down(ui, r(y0 - 40., k.cy - 18., 36., 36.), vec![Item::new("Save As…", Cmd::App("suite-save".into(), format!("text\n{}\ntxt", first(&t.page)))), Item::sep(), Item::new("Larger Letters", c("size:1")), Item::new("Smaller Letters", c("size:-1")), Item::new("Wrap Long Lines", c("wrap")).on(self.ways.wrap), Item::new("Line Numbers", c("numbers")).on(self.ways.numbers), Item::sep(), Item::new("Windows Line Ends", c("ends")).on(t.crlf)])
        }
        // ---- find and replace
        let mut y = q.y + k.bar;
        if let Some(mut f) = self.find.take() {
            let b = r(q.x, y, q.w, 42.);
            y += 42.;
            ui.c.rect(b, th.text.a(0.03));
            ui.c.rect(r(b.x, b.bottom(), b.w, 0.7), th.sep);
            let page = &mut self.tabs[self.at].page;
            let n = page.count(&f[0]);
            let (_, go) = ui.field(hid("tx-find", 0), r(b.x + 16., b.y + 7., 220., 28.), &mut f[0], "Find", F(13., REG), false);
            ui.c.text(r(b.x + 244., b.y, 70., b.h), &if f[0].is_empty() { String::new() } else if n == 0 { "None".into() } else { format!("{n} found") }, F(12., REG), th.text2, Al::L);
            if ui.tool(hid("tx-prev", 0), R::center(b.x + 326., b.cy(), 26., 26.), "chevron-up", false, n == 0).clicked { page.find(&f[0], true); }
            if ui.tool(hid("tx-next", 0), R::center(b.x + 352., b.cy(), 26., 26.), "chevron-down", false, n == 0).clicked || go { page.find(&f[0], ui.i.shift); }
            ui.field(hid("tx-with", 0), r(b.x + 376., b.y + 7., 190., 28.), &mut f[1], "Replace with", F(13., REG), false);
            if ui.button(hid("tx-one", 0), r(b.x + 574., b.y + 8., 76., 26.), "Replace", false) && n > 0 {
                if page.picked().to_lowercase() == f[0].to_lowercase() { page.insert(&f[1]); self.tabs[self.at].new = true }
                self.tabs[self.at].page.find(&f[0], false);
            } else if ui.button(hid("tx-all", 0), r(b.x + 656., b.y + 8., 48., 26.), "All", false) && n > 0 {
                let t = page.text();
                let (low, w) = (t.to_lowercase(), f[0].to_lowercase());
                // lowercase can change how long a letter is; then only exact matches count
                let s = if low.len() == t.len() { let (mut o, mut i) = (String::new(), 0); while let Some(j) = low[i..].find(&w) { o += &t[i..i + j]; o += &f[1]; i += j + w.len() } o + &t[i..] } else { t.replace(&f[0], &f[1]) };
                page.set(&s);
                self.tabs[self.at].new = true;
                self.say(&format!("{n} replaced"))
            }
            if !(ui.key(Key::Esc) || ui.tool(hid("tx-done", 0), R::center(b.right() - 20., b.cy(), 26., 26.), "x", false, false).clicked) { self.find = Some(f) } else { ui.m.focus = hid("tx-page", self.at) }
        }
        // ---- the page
        let foot = 24.;
        let t = &mut self.tabs[self.at];
        let v = r(q.x + 12., y + 10., q.w - 14., q.bottom() - y - foot - 12.);
        if ui.m.focus == 0 && ui.i.focused && self.find.is_none() && !ui.i.pressed { ui.m.focus = hid("tx-page", self.at) }
        let code = !matches!(t.kind, Kind::Plain | Kind::Marked);
        let o = Opt { f: F(if code { self.ways.size - 0.8 } else { self.ways.size }, if code { MONO } else { REG }), lh: (self.ways.size * 1.5).round(), numbers: self.ways.numbers, wrap: self.ways.wrap, color: brush(t.kind), ..Default::default() };
        if t.page.draw(ui, hid("tx-page", self.at), v, &o) { t.new = true; self.late = true }
        let t = &self.tabs[self.at];
        if self.late { if self.aside.elapsed().as_secs() >= 3 { self.aside = std::time::Instant::now(); self.late = false; let l: Vec<(String, String, bool)> = self.tabs.iter().filter(|t| t.new).map(|t| (t.path.as_ref().map_or(String::new(), |p| p.to_string_lossy().into()), t.page.text(), t.crlf)).collect(); save("texteditor-open", &l); } else { ui.m.blink = true } }
        let f = r(q.x, q.bottom() - foot, q.w, foot);
        ui.c.rect(r(f.x, f.y, f.w, 0.7), th.sep);
        let (l, c) = t.page.at();
        let pick = t.page.sel();
        let words = if t.page.len() < 200_000 { format!("{} words, ", t.page.text().split_whitespace().count()) } else { String::new() };
        ui.c.text(r(f.x + 16., f.y, f.w - 32., f.h), &if self.note.1 > 0. { self.note.0.clone() } else if pick.0 != pick.1 { format!("{} letters selected", pick.1 - pick.0) } else { format!("Line {l}, column {c}") }, F(11.4, REG), th.text2, Al::L);
        ui.c.text(r(f.x + 16., f.y, f.w - 32., f.h), &format!("{words}{} letters   {}", t.page.len(), if t.crlf { "Windows" } else { "Unix" }), F(11.4, REG), th.text2, Al::Rt);
        if self.note.1 > 0. { self.note.1 -= ui.dt; ui.m.blink = true }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let Some(i) = self.ask else { return false };
        let th = ui.cx.th.clone();
        let p = leaf(ui, k.q, 420., 156., "Save the changes?");
        let n = self.tabs[i].path.as_ref().and_then(|p| p.file_name()).map_or("This text".into(), |n| format!("“{}”", n.to_string_lossy()));
        ui.c.para(r(p.x + 24., p.y + 46., p.w - 48., 18.), &format!("{n} has changes that are lost if you don't save them."), F(13., REG), th.text2, 18., 2, Al::L);
        if ui.button(hid("tx-lose", 0), r(p.x + 20., p.bottom() - 44., 100., 27.), "Don't Save", false) { self.ask = None; self.shut(i); return false }
        match answer(ui, p, "Save", true) {
            Some(true) => { self.ask = None; self.at = i; self.save(ui.cx); if !self.tabs[i].new { self.shut(i) } }
            Some(false) => self.ask = None,
            None => {}
        }
        self.ask.is_some()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors() {
        let Kind::Code(w, n) = kind("x.rs") else { panic!() };
        let v = paint("let a = \"x // y\"; // 12", w, n, false);
        assert_eq!(v.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), [(0, 3), (8, 16), (18, 23)]);
        assert_eq!(paint("fn f<'a>() { 42 }", w, n, false).iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), [(0, 2), (13, 15)]);
        assert!(kind("notes.txt") == Kind::Plain && kind("README") == Kind::Plain);
    }
    #[test]
    fn opens_and_saves() {
        let d = std::env::temp_dir().join(format!("ss-text-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.txt");
        std::fs::write(&p, "one\r\ntwo\r\n").unwrap();
        let mut t = Text::new(&p.to_string_lossy());
        assert!(t.tabs.len() == 1 && t.tabs[0].crlf && t.title().as_deref() == Some("a.txt"));
        t.tabs[0].page.select(0, 3);
        t.tabs[0].page.insert("1");
        t.save_as(&p);
        assert_eq!(std::fs::read(&p).unwrap(), b"1\r\ntwo\r\n");
        std::fs::write(d.join("b.bin"), [1, 0, 2]).unwrap();
        t.open(&d.join("b.bin"));
        assert_eq!((t.tabs.len(), t.note.0.as_str()), (1, "This isn't a text file"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
