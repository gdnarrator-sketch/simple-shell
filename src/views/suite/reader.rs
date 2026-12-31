//! Reader: PDFs, e-books and comics, with a marker, a pen, notes and your signature. The file itself stays as it is;
//! marks are kept beside it and go into a copy when you want one.
use super::*;
use std::collections::HashMap;
use std::io::Read as _;
use std::path::Path;
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};

/// Something with pages. Lives on a thread of its own.
pub trait Leaves {
    fn sizes(&mut self) -> Vec<(f32, f32)>;
    fn page(&mut self, i: usize, w: u32) -> Option<Pixmap>;
}
/// Off Windows the tools of Poppler draw the pages, for trying things out.
#[cfg(not(any(windows, target_os = "macos")))]
pub struct Tool2(PathBuf, usize);
#[cfg(not(any(windows, target_os = "macos")))]
impl Tool2 {
    pub fn open(p: &Path) -> Option<Tool2> {
        let o = std::process::Command::new("pdfinfo").arg(p).output().ok()?;
        let n = String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("Pages:")?.trim().parse().ok())?;
        Some(Tool2(p.into(), n))
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
impl Leaves for Tool2 {
    fn sizes(&mut self) -> Vec<(f32, f32)> {
        let o = std::process::Command::new("pdfinfo").args(["-l", "9999"]).arg(&self.0).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let mut l: Vec<(f32, f32)> = o.lines().filter(|l| l.starts_with("Page ") && l.contains("size:")).filter_map(|l| { let mut n = l.split("size:").nth(1)?.split_whitespace().filter_map(|w| w.parse().ok()); Some((n.next()?, n.next()?)) }).collect();
        l.resize(self.1, (612., 792.));
        l
    }
    fn page(&mut self, i: usize, w: u32) -> Option<Pixmap> {
        let n = (i + 1).to_string();
        let o = std::process::Command::new("pdftoppm").args(["-png", "-f", &n, "-l", &n, "-scale-to-x", &w.to_string(), "-scale-to-y", "-1"]).arg(&self.0).output().ok()?;
        crate::gfx::decode(&o.stdout, 8000)
    }
}
/// Pictures in an archive, one after another.
struct Comic(zip::ZipArchive<std::fs::File>, Vec<String>);
impl Comic {
    fn open(p: &Path) -> Option<Comic> {
        let z = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
        let mut l: Vec<String> = z.file_names().flatten().filter(|n| !n.contains("__MACOSX") && ["jpg", "jpeg", "png", "webp", "gif"].iter().any(|e| n.to_lowercase().ends_with(&format!(".{e}")))).map(|n| n.to_string()).collect();
        l.sort_by_cached_key(|n| natural(n));
        (!l.is_empty()).then_some(Comic(z, l))
    }
    fn raw(&mut self, i: usize) -> Option<Vec<u8>> { let mut b = vec![]; self.0.by_name(&self.1[i]).ok()?.take(64 << 20).read_to_end(&mut b).ok()?; Some(b) }
}
/// So that page 10 comes after page 9.
fn natural(s: &str) -> Vec<(u64, String)> {
    let mut v = vec![(0u64, String::new())];
    for c in s.to_lowercase().chars() {
        let l = v.last_mut().unwrap();
        if let Some(d) = c.to_digit(10) { if l.1.is_empty() { l.0 = l.0.saturating_mul(10).saturating_add(d as u64) } else { v.push((d as u64, String::new())) } } else { l.1.push(c) }
    }
    v
}
impl Leaves for Comic {
    fn sizes(&mut self) -> Vec<(f32, f32)> {
        (0..self.1.len()).map(|i| self.raw(i).and_then(|b| image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?.into_dimensions().ok()).map_or((600., 900.), |d| (d.0 as f32, d.1 as f32))).collect()
    }
    fn page(&mut self, i: usize, w: u32) -> Option<Pixmap> { crate::gfx::decode(&self.raw(i)?, w * 3) }
}

// ---------------------------------------------------------------- e-books

#[derive(Clone, Debug, PartialEq)]
pub enum Block { Head(u8, String), Para(String), Item(String), Quote(String), Pic(String), Rule }
#[derive(Clone, Debug, Default)]
pub struct Ebook { pub title: String, pub by: String, pub parts: Vec<(String, Vec<Block>)>, pub pics: HashMap<String, Vec<u8>> }
fn letters(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o += &r[..i];
        r = &r[i..];
        let Some(e) = r.find(';').filter(|e| *e < 12) else { o.push('&'); r = &r[1..]; continue };
        let k = &r[1..e];
        let c = match k { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", "nbsp" => "\u{a0}", "mdash" => "—", "ndash" => "–", "hellip" => "…", "lsquo" => "‘", "rsquo" => "’", "ldquo" => "“", "rdquo" => "”", "copy" => "©", "eacute" => "é", "egrave" => "è", "agrave" => "à", "ccedil" => "ç", "auml" => "ä", "ouml" => "ö", "uuml" => "ü", "Auml" => "Ä", "Ouml" => "Ö", "Uuml" => "Ü", "szlig" => "ß", "shy" => "", _ => "\u{0}" };
        if c != "\u{0}" { o += c } else if let Some(n) = k.strip_prefix("#x").or(k.strip_prefix("#X")).and_then(|h| u32::from_str_radix(h, 16).ok()).or(k.strip_prefix('#').and_then(|d| d.parse().ok())).and_then(char::from_u32) { o.push(n) } else { o += &r[..=e] }
        r = &r[e + 1..]
    }
    o + r
}
fn attr<'a>(tag: &'a str, k: &str) -> Option<&'a str> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(k)?;
        let r = tag[i + k.len()..].trim_start();
        let lone = i == 0 || tag.as_bytes()[i - 1].is_ascii_whitespace();
        if let (true, Some(r)) = (lone, r.strip_prefix('=')) { let r = r.trim_start(); let q = r.chars().next()?; if q == '"' || q == '\'' { return r[1..].split(q).next() } }
        at = i + k.len()
    }
}
/// The words of a page, and what each part of them is. Styles and programs are left out.
pub fn blocks(h: &str) -> Vec<Block> {
    let (mut out, mut cur, mut kind) = (vec![], String::new(), 'p');
    let mut r = h.find("<body").map_or(h, |i| &h[i..]);
    let mut quote = 0;
    fn flush(out: &mut Vec<Block>, cur: &mut String, kind: char, quote: i32) {
        let t = std::mem::take(cur).split_whitespace().collect::<Vec<_>>().join(" ");
        // only blanks, or a hard space alone
        let t = letters(&t);
        if t.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}').is_empty() { return }
        out.push(match kind { '1'..='6' => Block::Head(kind as u8 - b'0', t), 'l' => Block::Item(t), _ if quote > 0 => Block::Quote(t), _ => Block::Para(t) })
    }
    while let Some(i) = r.find('<') {
        cur += &r[..i];
        r = &r[i..];
        if r.starts_with("<!--") { r = r.find("-->").map_or("", |e| &r[e + 3..]); continue }
        let Some(e) = r.find('>') else { break };
        let tag = &r[1..e];
        r = &r[e + 1..];
        let end = tag.starts_with('/');
        let n = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_lowercase();
        match n.as_str() {
            "script" | "style" | "head" if !end && !tag.ends_with('/') => { let z = format!("</{n}"); r = r.find(&z).map_or("", |i| &r[i..]) }
            "br" => cur.push(' '),
            "p" | "div" | "section" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "ul" | "ol" | "table" | "figure" | "figcaption" | "pre" | "dt" | "dd" => {
                flush(&mut out, &mut cur, kind, quote);
                if n == "blockquote" { quote += if end { -1 } else { 1 } }
                kind = if end { if n == "p" && kind == 'l' { 'l' } else { 'p' } } else if n.len() == 2 && n.starts_with('h') { n.chars().nth(1).unwrap() } else if n == "li" { 'l' } else if n == "p" && kind == 'l' { 'l' } else { 'p' }
            }
            "td" | "th" => cur.push(' '),
            "hr" => { flush(&mut out, &mut cur, kind, quote); out.push(Block::Rule) }
            "img" | "image" => if let Some(s) = attr(tag, "src").or(attr(tag, "xlink:href")).or(attr(tag, "href")) { flush(&mut out, &mut cur, kind, quote); out.push(Block::Pic(letters(s))) },
            _ => {}
        }
    }
    cur += if r.starts_with('<') { "" } else { r };
    flush(&mut out, &mut cur, kind, quote);
    out
}
/// Where a link leads from a file in the book.
fn beside(from: &str, to: &str) -> String {
    let to = to.split('#').next().unwrap_or("");
    let mut v: Vec<&str> = from.split('/').collect();
    v.pop();
    let bytes: Vec<u8> = { let b = to.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' { if let Some(x) = to.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; continue } } o.push(b[i]); i += 1 } o };
    let to = String::from_utf8_lossy(&bytes).into_owned();
    let mut v: Vec<String> = v.into_iter().map(|n| n.to_string()).collect();
    for p in to.split('/') { match p { ".." => { v.pop(); } "." | "" => {} p => v.push(p.into()) } }
    v.join("/")
}
pub fn epub(p: &Path) -> Option<Ebook> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
    let mut get = |n: &str| -> Option<Vec<u8>> { let mut b = vec![]; z.by_name(n).ok()?.take(48 << 20).read_to_end(&mut b).ok()?; Some(b) };
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    let c = text(get("META-INF/container.xml")?);
    let opf = attr(&c[c.find("<rootfile ")?..], "full-path")?.to_string();
    let o = text(get(&opf)?);
    let inside = |k: &str| { let i = o.find(&format!("<{k}"))?; let r = &o[i..]; let a = r.find('>')? + 1; Some(letters(&r[a..a + r[a..].find('<')?]).trim().to_string()) };
    let mut b = Ebook { title: inside("dc:title").unwrap_or_default(), by: inside("dc:creator").unwrap_or_default(), ..Default::default() };
    let items: HashMap<String, (String, String)> = o.split("<item ").skip(1).filter_map(|t| { let t = &t[..t.find('>')?]; Some((attr(t, "id")?.to_string(), (beside(&opf, attr(t, "href")?), attr(t, "media-type").unwrap_or("").to_string()))) }).collect();
    // the names of the chapters stand in the old kind of contents or in the new one
    let mut names: HashMap<String, String> = HashMap::new();
    for (path, kind) in items.values() {
        if kind == "application/x-dtbncx+xml" { if let Some(n) = get(path).map(text) {
            for t in n.split("<navPoint").skip(1) { if let (Some(a), Some(s)) = (t.find("<text>").and_then(|i| Some(&t[i + 6..i + 6 + t[i + 6..].find('<')?])), t.find("<content").and_then(|i| attr(&t[i..], "src"))) { names.entry(beside(path, s)).or_insert(letters(a).trim().into()); } }
        } }
    }
    let spine = &o[o.find("<spine")?..];
    for t in spine.split("<itemref ").skip(1).take(3000) {
        let Some((path, _)) = t.find('>').and_then(|e| attr(&t[..e], "idref")).and_then(|i| items.get(i)) else { continue };
        let Some(h) = get(path).map(text) else { continue };
        let mut l = blocks(&h);
        for x in &mut l { if let Block::Pic(s) = x { let f = beside(path, s); if !b.pics.contains_key(&f) { if let Some(d) = get(&f) { b.pics.insert(f.clone(), d); } } *s = f } }
        if l.is_empty() { continue }
        let name = names.get(path).cloned().or(l.iter().find_map(|b| if let Block::Head(_, t) = b { Some(t.clone()) } else { None })).unwrap_or_default();
        b.parts.push((name, l))
    }
    (!b.parts.is_empty()).then_some(b)
}

// ---------------------------------------------------------------- what is kept

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Mark {
    pub page: usize,
    /// 0 marker, 1 pen, 2 words
    pub kind: u8,
    pub hue: u32,
    /// In widths of the page
    pub size: f32,
    pub at: Vec<(f32, f32)>,
    pub text: String,
}
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    pub path: String,
    pub title: String,
    pub by: String,
    /// Page, or chapter, and how far into it
    pub page: usize,
    pub part: f32,
    pub pages: usize,
    pub last: i64,
    pub marks: Vec<Mark>,
    pub stops: Vec<(usize, f32)>,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Library { pub books: Vec<Kept>, pub letters: f32, pub paper: u8, pub sign: Vec<Vec<(f32, f32)>> }
impl Default for Library { fn default() -> Library { Library { books: vec![], letters: 17., paper: 0, sign: vec![] } } }
/// Draws the marks of one page over it.
fn ink(c: &mut Canvas, q: R, l: &[Mark], page: usize) {
    for m in l.iter().filter(|m| m.page == page) {
        let p: Vec<(f32, f32)> = m.at.iter().map(|a| (q.x + a.0 * q.w, q.y + a.1 * q.w)).collect();
        match m.kind {
            2 => { let f = F(m.size * q.w, MED); let mut y = p[0].1; for l in m.text.lines() { c.raw_text_at(p[0].0, y + f.0, l, f, rgb(m.hue)); y += f.0 * 1.3 } }
            k => { let col = if k == 0 { rgb(m.hue).a(0.38) } else { rgb(m.hue) }; if p.len() == 1 { c.circle(p[0].0, p[0].1, m.size * q.w / 2., col) } else if p.len() > 1 { c.line(&p, m.size * q.w, col) } }
        }
    }
}
enum Ask { Page(usize, u32), Out(Vec<Mark>, PathBuf) }
#[derive(Default)]
struct Back { sizes: Option<Result<Vec<(f32, f32)>, bool>>, pages: Vec<(usize, u32, Option<Pixmap>)>, book: Option<Option<Ebook>>, out: Option<Result<PathBuf, String>> }
type Post = Arc<Mutex<Back>>;
fn wake() { if let Some(w) = crate::views::terminal::WAKE.get() { w() } }
fn serve(path: PathBuf, pass: String, rx: mpsc::Receiver<Ask>, post: Post) {
    std::thread::spawn(move || {
        let comic = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("cbz") || x.eq_ignore_ascii_case("zip"));
        let got: Result<Box<dyn Leaves>, bool> = if comic { Comic::open(&path).map(|c| Box::new(c) as _).ok_or(false) } else { crate::plat::leaves(&path, &pass) };
        let mut b = match got { Ok(b) => b, Err(e) => { post.lock().unwrap().sizes = Some(Err(e)); return wake() } };
        let sizes = b.sizes();
        post.lock().unwrap().sizes = Some(Ok(sizes.clone()));
        wake();
        while let Ok(a) = rx.recv() {
            let mut l = vec![a];
            while let Ok(a) = rx.try_recv() { l.push(a) }
            // the last asked for is what is looked at now
            l.reverse();
            l.truncate(14);
            for a in l {
                match a {
                    Ask::Page(i, w) => { let p = b.page(i, w); post.lock().unwrap().pages.push((i, w, p)); wake() }
                    Ask::Out(m, to) => {
                        let mut o = crate::pdf::Pdf::default();
                        for (i, s) in sizes.iter().enumerate() {
                            // pictures count in points of their own, and are far larger than paper
                            let k = if comic { 612. / s.0 } else { 1. };
                            let (w, h) = (s.0 * k, s.1 * k);
                            let Some(p) = b.page(i, (w * 2.4) as u32) else { continue };
                            let mut c = Canvas::new(p.width(), p.height(), 1.);
                            let q = r(0., 0., p.width() as f32, p.height() as f32);
                            c.rect(q, Col::WHITE);
                            c.image(&Rc::new(p), q, 1.);
                            ink(&mut c, q, &m, i);
                            c.flush();
                            o.page(w, h);
                            o.picture(&c.px, 0., 0., w, h)
                        }
                        post.lock().unwrap().out = Some(std::fs::write(&to, o.write()).map(|_| to).map_err(|_| "It couldn't be saved there".into()));
                        wake()
                    }
                }
            }
        }
    });
}
enum What { Wait, Locked(String, bool), Bad, Pages(Vec<(f32, f32)>), Words(Box<Ebook>) }
struct Open {
    k: Kept,
    what: What,
    tx: Option<mpsc::Sender<Ask>>,
    pics: HashMap<(usize, u32), Rc<Pixmap>>,
    asked: Vec<(usize, u32)>,
    zoom: f32,
    side: bool,
    /// 0 hand, 1 marker, 2 pen, 3 words, 4 signature, 5 rubber
    tool: u8,
    hue: [u32; 2],
    draw: Option<Mark>,
    type_: Option<(Mark, String)>,
    undo: Vec<Vec<Mark>>,
    /// Where it has to go once the page is laid out
    jump: Option<(usize, f32)>,
    lay: Option<((usize, u32, u32), Vec<(f32, f32, usize, Vec<String>)>, f32)>,
    art: HashMap<String, Option<Rc<Pixmap>>>,
    kept: std::time::Instant,
    /// Where the colors hang
    pal: f32,
}
pub struct Reader {
    b: Library,
    open: Option<Open>,
    post: Post,
    covers: HashMap<String, Option<Rc<Pixmap>>>,
    making: Arc<Mutex<Vec<(String, Option<Pixmap>)>>>,
    sign: Option<Vec<Vec<(f32, f32)>>>,
    note: (String, f32),
}
pub const ENDS: &[&str] = &["pdf", "epub", "cbz"];
const PAPER: [(u32, u32); 3] = [(0xffffff, 0x1c1c1e), (0xf6ecd8, 0x4a3b28), (0x1d1e21, 0xd4d5d8)];
impl Reader {
    pub fn new(what: &str) -> Reader {
        let mut r = Reader { b: load("reader"), open: None, post: Default::default(), covers: Default::default(), making: Default::default(), sign: None, note: Default::default() };
        r.b.books.retain(|b| Path::new(&b.path).exists());
        if !what.is_empty() { r.start(what, "") }
        r
    }
    fn start(&mut self, p: &str, pass: &str) {
        self.shut();
        self.post = Default::default();
        let k = self.b.books.iter().find(|b| b.path == p).cloned().unwrap_or_else(|| Kept { path: p.into(), title: Path::new(p).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), ..Default::default() });
        let words = p.to_lowercase().ends_with(".epub");
        let (tx, rx) = mpsc::channel();
        let post = self.post.clone();
        if words { let p = PathBuf::from(p); std::thread::spawn(move || { let b = epub(&p); post.lock().unwrap().book = Some(b); wake() }); } else { serve(p.into(), pass.into(), rx, post) }
        self.open = Some(Open { jump: Some((k.page, k.part)), k, what: What::Wait, tx: (!words).then_some(tx), pics: Default::default(), asked: vec![], zoom: 1., side: false, tool: 0, hue: [0xffd60a, 0x1f6fe8], draw: None, type_: None, undo: vec![], lay: None, art: Default::default(), kept: std::time::Instant::now(), pal: 0. })
    }
    fn store(&mut self) {
        if let Some(o) = &self.open {
            if matches!(o.what, What::Pages(_) | What::Words(_)) {
                let mut k = o.k.clone();
                k.last = crate::clock::millis();
                self.b.books.retain(|b| b.path != k.path);
                self.b.books.insert(0, k);
                self.b.books.truncate(200)
            }
        }
        save("reader", &self.b);
    }
    fn shut(&mut self) { if self.open.is_some() { self.store(); self.open = None } }
    fn cover(&mut self, p: &str) -> Option<Rc<Pixmap>> {
        if let Some(c) = self.covers.get(p) { return c.clone() }
        self.covers.insert(p.into(), None);
        let (m, p) = (self.making.clone(), p.to_string());
        std::thread::spawn(move || {
            let low = p.to_lowercase();
            let px = if low.ends_with(".epub") { epub(Path::new(&p)).and_then(|b| { let f = b.parts.iter().take(4).flat_map(|p| &p.1).find_map(|x| if let Block::Pic(s) = x { b.pics.get(s) } else { None }); f.and_then(|d| crate::gfx::decode(d, 420)) }) } else if low.ends_with(".cbz") { Comic::open(Path::new(&p)).and_then(|mut c| c.page(0, 140)) } else { crate::plat::leaves(Path::new(&p), "").ok().and_then(|mut l| l.page(0, 300)) };
            m.lock().unwrap().push((p, px));
            wake()
        });
        None
    }
    fn export(&mut self) {
        let Some(o) = &self.open else { return };
        let (Some(tx), Some(d)) = (&o.tx, crate::plat::downloads()) else { return };
        let to = crate::views::finder::unique(&d, &format!("{} marked", o.k.title.replace(['/', '\\', ':'], " ")), "pdf");
        let _ = tx.send(Ask::Out(o.k.marks.clone(), to));
        self.note = ("Making the copy…".into(), 60.)
    }
}
impl Tool for Reader {
    fn has_sheet(&self) -> bool { self.sign.is_some() || self.open.as_ref().is_some_and(|o| o.type_.is_some()) }
    fn bye(&mut self) { self.shut() }
    fn title(&self) -> Option<String> { self.open.as_ref().map(|o| o.k.title.clone()) }
    fn fresh(&mut self) -> bool {
        let mut any = false;
        for (p, px) in self.making.lock().unwrap().drain(..) { self.covers.insert(p, px.map(Rc::new)); any = true }
        let mut g = self.post.lock().unwrap();
        if let Some(o) = &mut self.open {
            if let Some(s) = g.sizes.take() { any = true; o.what = match s { Ok(s) if !s.is_empty() => { o.k.pages = s.len(); What::Pages(s) } Err(true) => What::Locked(String::new(), !matches!(o.what, What::Wait)), _ => What::Bad } }
            if let Some(b) = g.book.take() { any = true; o.what = match b { Some(b) => { if !b.title.is_empty() { o.k.title = b.title.clone() } o.k.by = b.by.clone(); o.k.pages = b.parts.len(); What::Words(Box::new(b)) } None => What::Bad } }
            for (i, w, p) in g.pages.drain(..) {
                any = true;
                o.asked.retain(|a| *a != (i, w));
                if let Some(p) = p { if w > 300 { o.pics.retain(|k, _| k.0 != i || k.1 <= 300) } o.pics.insert((i, w), Rc::new(p)); }
                // far away pages make room
                if o.pics.len() > 60 { let at = o.k.page as i64; o.pics.retain(|k, _| k.1 <= 300 || (k.0 as i64 - at).abs() < 6) }
            }
            if let Some(r) = g.out.take() { any = true; self.note = (match r { Ok(p) => format!("Saved in Downloads as “{}”", p.file_name().unwrap_or_default().to_string_lossy()), Err(e) => e }, 5.) }
        }
        any
    }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "file" => self.start(v, ""),
            "forget" => { self.b.books.retain(|b| b.path != v); save("reader", &self.b); }
            "sign" => self.sign = Some(vec![]),
            "unsign" => { self.b.sign.clear(); save("reader", &self.b); }
            "wipe" => if let Some(o) = &mut self.open { o.undo.push(std::mem::take(&mut o.k.marks)) },
            "export" => self.export(),
            "go" => if let Some(o) = &mut self.open { let p = v.parse().unwrap_or(0); let t = o.k.stops.iter().find(|s| s.0 == p).map_or(0., |s| s.1); (o.k.page, o.k.part, o.lay, o.jump) = (p, t, None, Some((p, t))) },
            "paper" => { self.b.paper = v.parse().unwrap_or(0) }
            "tool" => if let Some(o) = &mut self.open { o.tool = v.parse().unwrap_or(0) },
            "side" => if let Some(o) = &mut self.open { o.side = !o.side },
            "wait" => { for _ in 0..60 { std::thread::sleep(std::time::Duration::from_millis(50)); self.fresh(); } }
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        if self.note.1 > 0. { self.note.1 -= ui.dt; ui.m.blink = true }
        if self.open.is_some() { self.book(ui, k) } else { self.shelf(ui, k) }
        if self.note.1 > 0. {
            let w = (measure(&self.note.0, F(12.6, MED)) + 32.).min(k.q.w - 40.);
            let b = R::center(k.q.cx(), k.q.bottom() - 36., w, 30.);
            ui.c.rr(b, 15., Col::BLACK.a(0.74));
            ui.c.text(b, &fit(&self.note.0, F(12.6, MED), w - 20., true), F(12.6, MED), Col::WHITE, Al::C);
        }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let th = ui.cx.th.clone();
        if let Some(mut s) = self.sign.take() {
            let p = leaf(ui, k.q, 480., 290., "Your Signature");
            ui.c.text(r(p.x + 24., p.y + 38., p.w - 48., 18.), "Write it with the mouse, a finger or a pen. It stays on this PC.", F(12.2, REG), th.text2, Al::L);
            let b = r(p.x + 24., p.y + 66., p.w - 48., 160.);
            ui.c.rr(b, 10., Col::WHITE);
            ui.c.stroke(b, 10., 0.8, th.text.a(0.16));
            ui.c.rect(r(b.x + 24., b.bottom() - 40., b.w - 48., 1.), rgb(0xc9ccd2));
            let m = ((ui.i.mouse.0 - b.x) / b.w, (ui.i.mouse.1 - b.y) / b.w);
            if ui.i.pressed && b.has(ui.i.mouse) { s.push(vec![m]) } else if ui.i.down && b.has(ui.i.mouse) { if let Some(l) = s.last_mut() { if l.last().is_none_or(|a| (a.0 - m.0).hypot(a.1 - m.1) > 0.004) { l.push(m) } } }
            for l in &s { let l: Vec<_> = l.iter().map(|a| (b.x + a.0 * b.w, b.y + a.1 * b.w)).collect(); if l.len() > 1 { ui.c.line(&l, 2.6, rgb(0x14213d)) } }
            if ui.button(hid("rd-clear", 0), r(p.x + 24., p.bottom() - 44., 70., 27.), "Clear", false) { s.clear() }
            match answer(ui, p, "Keep", !s.is_empty()) { None => self.sign = Some(s), Some(true) => { self.b.sign = s; save("reader", &self.b); if let Some(o) = &mut self.open { o.tool = 4 } } _ => {} }
            return self.sign.is_some()
        }
        let Some(o) = &mut self.open else { return false };
        let Some((mut m, mut t)) = o.type_.take() else { return false };
        let p = leaf(ui, k.q, 380., 148., "Words on the Page");
        if ui.m.focus == 0 { ui.m.focus = hid("rd-w", 0) }
        let go = ui.field(hid("rd-w", 0), r(p.x + 24., p.y + 52., p.w - 48., 30.), &mut t, "Type here", F(13., REG), false).1;
        match answer(ui, p, "Put It There", !t.trim().is_empty()).or((go && !t.trim().is_empty()).then_some(true)) { None => o.type_ = Some((m, t)), Some(true) => { m.text = t; o.undo.push(o.k.marks.clone()); o.k.marks.push(m) } _ => {} }
        o.type_.is_some()
    }
}
impl Reader {
    fn shelf(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let q = k.q;
        top(ui, q, k.bar);
        name(ui, q.x + k.left + 14., q, 300., "Reader", "");
        let mut x = q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        if group(ui, &mut x, k.cy, "rd-o", &[("folder-open", true)]).is_some() || ui.i.focused && ui.key(Key::Cmd('o')) { ui.cx.send(Cmd::App("suite-pick".into(), "reader\nPDFs, e-books and comics\n*.pdf;*.epub;*.cbz".into())) }
        let v = r(q.x, q.y + k.bar, q.w, q.h - k.bar);
        let l = self.b.books.clone();
        if l.is_empty() {
            empty(ui, r(v.x, v.y, v.w, v.h - 60.), "Nothing to Read Yet", "Open a PDF, an e-book (EPUB) or a comic (CBZ). It stays where it is, and Reader remembers the page you were on.");
            if ui.button(hid("rd-first", 0), R::center(v.cx(), v.cy() + 34., 110., 30.), "Open…", true) { ui.cx.send(Cmd::App("suite-pick".into(), "reader\nPDFs, e-books and comics\n*.pdf;*.epub;*.cbz".into())) }
            return
        }
        let n = ((v.w - 30.) / 170.).floor().max(1.);
        let w = (v.w - 48. - (n - 1.) * 26.) / n;
        let h = w * 1.38 + 56.;
        let tot = (l.len() as f32 / n).ceil() * h + 24.;
        let id = hid("rd-shelf", 0);
        let off = ui.scroll_begin(id, v, tot);
        for (i, b) in l.iter().enumerate() {
            let c = r(v.x + 24. + (i as f32 % n) * (w + 26.), v.y + 20. + (i as f32 / n).floor() * h - off, w, w * 1.38);
            if c.bottom() + 60. < v.y || c.y > v.bottom() { continue }
            let o = ui.click(hid("rd-b", i), r(c.x, c.y, c.w, h - 12.));
            let p = self.cover(&b.path);
            let g = c.inset(if o.hover { -2. } else { 0. });
            ui.c.shadow(g, 5., if o.hover { 13. } else { 9. }, 4., Col::BLACK.a(0.28));
            match &p { Some(p) => ui.c.cover(p, g, 5.), None => { ui.c.rr_grad(g, 5., rgb(0xf3ede2), rgb(0xdfd3bf), false); ui.c.para(r(g.x + 14., g.y + 26., g.w - 28., 20.), &crate::tongue::own(&b.title), F(14.5, BOLD), rgb(0x54462f), 20., 5, Al::C); } }
            ui.c.stroke(g, 5., 0.6, Col::BLACK.a(0.16));
            ui.c.text(r(c.x, c.bottom() + 9., c.w, 18.), &fit(&crate::tongue::own(&b.title), F(12.8, SEMI), c.w, false), F(12.8, SEMI), th.text, Al::L);
            let far = if b.pages > 1 { format!("{}%", ((b.page as f32 + b.part.min(1.)) / b.pages as f32 * 100.).min(100.).round()) } else { String::new() };
            ui.c.text(r(c.x, c.bottom() + 26., c.w, 16.), &if b.by.is_empty() { far } else { format!("{far}  ·  {}", fit(&crate::tongue::own(&b.by), F(11.6, REG), c.w - 44., false)) }, F(11.6, REG), th.text2, Al::L);
            if o.clicked { let p = b.path.clone(); self.start(&p, "") }
            if o.right { here(ui, vec![Item::new("Show in Finder", Cmd::Finder(Path::new(&b.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())), Item::new("Take Off the Shelf", todo("reader", &format!("forget:{}", b.path)))]) }
        }
        ui.scroll_end(id, v, tot)
    }
    fn book(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let q = k.q;
        let mut o = self.open.take().unwrap();
        let words = matches!(o.what, What::Words(_));
        let ready = words || matches!(o.what, What::Pages(_));
        top(ui, q, k.bar);
        // ---- bar
        let mut x = q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let x1 = x;
        let stop = o.k.stops.iter().any(|s| s.0 == o.k.page);
        if ready {
            match group(ui, &mut x, k.cy, "rd-m", &[(if stop { "*bookmark" } else { "bookmark" }, true), ("ellipsis", true)]) {
                Some(0) => if stop { o.k.stops.retain(|s| s.0 != o.k.page) } else { o.k.stops.push((o.k.page, o.k.part)); o.k.stops.sort_by(|a, b| a.0.cmp(&b.0)) },
                Some(1) => {
                    let mut m = vec![];
                    if words { for (i, n) in ["White Paper", "Warm Paper", "Dark Paper"].into_iter().enumerate() { m.push(Item::new(n, todo("reader", &format!("paper:{i}"))).on(self.b.paper as usize == i)) } } else {
                        m.push(Item::new("Save a Copy with Marks", todo("reader", "export")));
                        m.push(Item::new("Remove All Marks", todo("reader", "wipe")).dis(o.k.marks.is_empty()));
                        m.push(Item::sep());
                        m.push(Item::new("New Signature…", todo("reader", "sign")));
                        m.push(Item::new("Forget My Signature", todo("reader", "unsign")).dis(self.b.sign.is_empty()))
                    }
                    if !o.k.stops.is_empty() { m.push(Item::sep()); for s in o.k.stops.iter().take(12) { m.push(Item::new(&format!("Go to {} {}", if words { "Chapter" } else { "Page" }, s.0 + 1), todo("reader", &format!("go:{}", s.0)))) } }
                    drop_down(ui, r(x1 - 40., k.cy - 18., 36., 36.), m)
                }
                _ => {}
            }
            match group(ui, &mut x, k.cy, "rd-z", &[("minus", true), ("plus", true)]) {
                Some(i) if words => self.b.letters = (self.b.letters + if i == 0 { -1. } else { 1. }).clamp(12., 32.),
                Some(i) => { o.jump = Some((o.k.page, o.k.part)); o.zoom = (o.zoom * if i == 0 { 0.84 } else { 1.19 }).clamp(0.4, 4.) }
                None => {}
            }
        }
        if ready && !words {
            let t = [("mouse-pointer", 0u8), ("highlighter", 1), ("pencil", 2), ("type", 3), ("signature", 4), ("eraser", 5), ("undo-2", 9)];
            let w = t.len() as f32 * 33. + 6.;
            let b = r(x - w, k.cy - 18., w, 36.);
            x -= w + 8.;
            window::capsule(ui, b);
            for (i, (s, n)) in t.iter().enumerate() {
                let c = r(b.x + 3. + i as f32 * 33., b.y + 3., 33., 30.);
                let on = o.tool == *n;
                let kc = ui.click(hid("rd-t", i), c);
                if on { ui.c.rr(c.inset(0.5), 14.5, th.accent) } else if kc.hover { ui.c.rr(c.inset(0.5), 14.5, th.text.a(0.06)) }
                let can = *n != 9 || !o.undo.is_empty();
                ui.c.sym_w(s, c.cx(), c.cy(), 16.5, if on { Col::WHITE } else { th.text.a(if can { 0.95 } else { 0.3 }) }, 1.9);
                if kc.clicked && can {
                    if *n == 9 { if let Some(m) = o.undo.pop() { o.k.marks = m } }
                    else if *n == 4 && self.b.sign.is_empty() { self.sign = Some(vec![]) }
                    else { o.tool = *n }
                }
                if on && (1..=3).contains(n) { o.pal = c.cx() }
            }
        }
        let mut tx = q.x + k.left + 14.;
        if window::back(ui, hid("rd-back", 0), tx + 8., k.cy) { self.open = Some(o); return self.shut() }
        tx += 36.;
        if ready && ui.tool(hid("rd-side", 0), R::center(tx + 8., k.cy, 30., 30.), "panel-left", o.side, false).clicked { o.side = !o.side; o.jump = Some((o.k.page, o.k.part)) }
        tx += 32.;
        let sub = if words { if let What::Words(b) = &o.what { b.parts.get(o.k.page).map(|p| if p.0.is_empty() { format!("Chapter {} of {}", o.k.page + 1, b.parts.len()) } else { p.0.clone() }).unwrap_or_default() } else { String::new() } } else if ready { format!("Page {} of {}", o.k.page + 1, o.k.pages) } else { String::new() };
        name(ui, tx, q, x - tx - 6., &o.k.title, &sub);
        let side = if o.side && ready { 168. } else { 0. };
        let v = r(q.x + side, q.y + k.bar, q.w - side, q.h - k.bar);
        let mut again = None;
        match &mut o.what {
            What::Wait => { ui.c.text(v, "Opening…", F(14., REG), th.text2, Al::C); }
            What::Bad => empty(ui, v, "This Can't Be Opened", "The file may be damaged, or protected against being read."),
            What::Locked(s, wrong) => {
                ui.c.sym_w("lock", v.cx(), v.cy() - 74., 34., th.text2, 1.8);
                ui.c.text(R::center(v.cx(), v.cy() - 34., v.w, 24.), "This document has a password", F(15.5, SEMI), th.text, Al::C);
                let go = crate::views::sender::secret(ui, hid("rd-pw", 0), R::center(v.cx() - 40., v.cy() + 6., 220., 32.), s, "Password", F(13., REG));
                if (ui.button(hid("rd-un", 0), r(v.cx() + 78., v.cy() - 8., 70., 28.), "Open", true) || go) && !s.is_empty() { again = Some(std::mem::take(s)) }
                if *wrong { ui.c.text(R::center(v.cx(), v.cy() + 40., v.w, 20.), "That isn't it", F(12.4, REG), rgb(0xe0592a), Al::C); }
            }
            _ => {}
        }
        if let Some(p) = again { let f = o.k.path.clone(); self.open = None; self.start(&f, &p); if let Some(n) = &mut self.open { n.what = What::Locked(String::new(), true) } return }
        match &o.what { What::Pages(_) => self.pages(ui, &mut o, v, r(q.x, v.y, side, v.h)), What::Words(_) => self.words(ui, &mut o, v, r(q.x, v.y, side, v.h)), _ => {} }
        if ready && o.kept.elapsed().as_secs() > 5 { o.kept = std::time::Instant::now(); self.open = Some(o); self.store(); return }
        self.open = Some(o)
    }
    fn pages(&mut self, ui: &mut Ui, o: &mut Open, v: R, side: R) {
        let th = ui.cx.th.clone();
        let What::Pages(sizes) = &o.what else { return };
        let sizes = sizes.clone();
        let s = ui.c.s;
        ui.c.rect(v, if th.dark { rgb(0x18181a) } else { rgb(0xdfe0e3) });
        let wide = sizes.iter().map(|s| s.0).fold(1., f32::max);
        let full = ((v.w - 48.).min(860.) * o.zoom).max(120.);
        let w = |i: usize| full * sizes[i].0 / wide;
        let h = |i: usize| w(i) * sizes[i].1 / sizes[i].0;
        let mut tops = vec![16f32];
        for i in 0..sizes.len() { tops.push(tops[i] + h(i) + 14.) }
        let tot = tops[sizes.len()] + 8.;
        let id = hid("rd-pages", 0);
        if let Some((p, t)) = o.jump.take() { let p = p.min(sizes.len() - 1); let y = (tops[p] - 8. + t * h(p)).clamp(0., (tot - v.h).max(0.)); ui.m.scroll.insert(id, (y, y, 0.)); }
        let mut off = ui.scroll_begin(id, v, tot);
        if ui.i.focused && ui.m.focus == 0 {
            let by = if ui.key(Key::Down) { 60. } else if ui.key(Key::Up) { -60. } else if ui.key(Key::PgDn) || ui.i.text == " " { v.h - 50. } else if ui.key(Key::PgUp) { 50. - v.h } else { 0. };
            if by != 0. { if let Some(x) = ui.m.scroll.get_mut(&id) { x.1 = (x.1 + by).clamp(0., (tot - v.h).max(0.)); off = off.max(0.); ui.m.animating = true } }
        }
        let mid = off + v.h * 0.35;
        let at = tops.partition_point(|t| *t <= mid).saturating_sub(1).min(sizes.len() - 1);
        (o.k.page, o.k.part) = (at, ((off - tops[at] + 8.) / h(at)).max(0.));
        let mut want = vec![];
        let mut hit = None;
        for i in 0..sizes.len() {
            let q = r((v.cx() - w(i) / 2.).round(), v.y + tops[i] - off, w(i), h(i));
            if q.bottom() < v.y - 400. || q.y > v.bottom() + 400. { continue }
            // widths go up in steps, so a little zooming doesn't draw everything again
            let px = ((q.w * s / 240.).ceil() * 240.).min(3000.) as u32;
            if !o.pics.contains_key(&(i, px)) { want.push((i, px)) }
            if q.bottom() < v.y || q.y > v.bottom() { continue }
            ui.c.shadow(q, 1., 6., 2., Col::BLACK.a(0.22));
            ui.c.rect(q, Col::WHITE);
            if let Some(p) = o.pics.get(&(i, px)).or_else(|| o.pics.iter().filter(|p| p.0 .0 == i).max_by_key(|p| p.0 .1).map(|p| p.1)) { ui.c.image(p, q, 1.) }
            ink(ui.c, q, &o.k.marks, i);
            if let Some(d) = &o.draw { ink(ui.c, q, std::slice::from_ref(d), i) }
            if q.has(ui.i.mouse) && v.has(ui.i.mouse) { hit = Some((i, q)) }
        }
        // ---- marks
        let m = ui.i.mouse;
        if let Some((i, q)) = hit {
            let p = ((m.0 - q.x) / q.w, (m.1 - q.y) / q.w);
            let bar = R::center(o.pal, v.y + 24., 146., 40.).has(m) && matches!(o.tool, 1..=3);
            if ui.i.pressed && !bar { match o.tool {
                1 | 2 => o.draw = Some(Mark { page: i, kind: o.tool - 1, hue: o.hue[(o.tool == 2) as usize], size: if o.tool == 1 { 0.024 } else { 0.0034 }, at: vec![p], text: String::new() }),
                3 => o.type_ = Some((Mark { page: i, kind: 2, hue: o.hue[1], size: 0.021, at: vec![(p.0, p.1 - 0.012)], text: String::new() }, String::new())),
                4 => {
                    o.undo.push(o.k.marks.clone());
                    let (x0, y0) = self.b.sign.iter().flatten().fold((1f32, 1f32), |a, b| (a.0.min(b.0), a.1.min(b.1)));
                    let x1 = self.b.sign.iter().flatten().fold(0f32, |a, b| a.max(b.0));
                    let z = 0.26 / (x1 - x0).max(0.2);
                    for l in &self.b.sign { o.k.marks.push(Mark { page: i, kind: 1, hue: 0x14213d, size: 0.0028, at: l.iter().map(|a| (p.0 + (a.0 - x0) * z - 0.13, p.1 + (a.1 - y0) * z - 0.03)).collect(), text: String::new() }) }
                    o.tool = 0
                }
                5 => if let Some(j) = o.k.marks.iter().rposition(|m| m.page == i && if m.kind == 2 { let w = measure(&crate::tongue::own(&m.text), F(m.size * q.w, MED)) / q.w; p.0 > m.at[0].0 - 0.01 && p.0 < m.at[0].0 + w + 0.01 && p.1 > m.at[0].1 - 0.01 && p.1 < m.at[0].1 + 0.04 } else { m.at.windows(2).any(|s| near(p, s[0], s[1]) < m.size / 2. + 0.008) || m.at.len() == 1 && near(p, m.at[0], m.at[0]) < 0.015 }) { o.undo.push(o.k.marks.clone()); o.k.marks.remove(j); },
                _ => {}
            } }
            if let Some(d) = o.draw.as_mut().filter(|d| d.page == i && ui.i.down) {
                // the marker draws straight lines, the pen anything
                if d.kind == 0 { d.at.truncate(1); let s = d.at[0]; d.at.push(if (p.1 - s.1).abs() < 0.03 { (p.0, s.1) } else { p }) } else if d.at.last().is_none_or(|a| (a.0 - p.0).hypot(a.1 - p.1) > 0.0012) { d.at.push(p) }
            }
        }
        if !ui.i.down { if let Some(d) = o.draw.take() { if d.at.len() > 1 || d.kind == 1 { o.undo.push(o.k.marks.clone()); o.k.marks.push(d) } } }
        o.undo.truncate(60);
        ui.scroll_end(id, v, tot);
        // ---- colors for the marker and the pen, over the pages
        if (1..=3).contains(&o.tool) {
            let hs: [u32; 5] = if o.tool == 1 { [0xffd60a, 0x5ee07a, 0x64c8ff, 0xff8ac2, 0xffa64d] } else { [0x1f6fe8, 0x16181d, 0xe5342b, 0x22a04b, 0x8a4be0] };
            let me = (o.tool != 1) as usize;
            let p = R::center(o.pal, v.y + 24., 136., 32.);
            ui.c.shadow(p, 16., 8., 2., Col::BLACK.a(0.2));
            ui.c.rr(p, 16., th.pane);
            ui.c.stroke(p, 16., 0.6, th.text.a(0.1));
            for (j, h) in hs.iter().enumerate() {
                let (cx, cy) = (p.x + 18. + j as f32 * 25., p.cy());
                ui.c.circle(cx, cy, 8., rgb(*h));
                if o.hue[me] == *h { ui.c.ring(cx, cy, 10.8, 1.7, rgb(*h)) }
                if ui.i.pressed && R::center(cx, cy, 24., 28.).has(ui.i.mouse) { o.hue[me] = *h }
            }
        }
        // ---- small pages
        if side.w > 0. {
            ui.c.rect(side, if th.dark { rgb(0x232325) } else { rgb(0xf1f1f3) });
            ui.c.rect(r(side.right() - 0.7, side.y, 0.7, side.h), th.sep);
            let (tw, id) = (108., hid("rd-small", 0));
            let mut t2 = vec![14f32];
            for (i, s) in sizes.iter().enumerate() { t2.push(t2[i] + (tw * s.1 / s.0).min(190.) + 30.) }
            let tot = t2[sizes.len()];
            let off = ui.scroll_begin(id, side, tot);
            for (i, s) in sizes.iter().enumerate() {
                let q = r(side.cx() - tw / 2., side.y + t2[i] - off, tw, (tw * s.1 / s.0).min(190.));
                if q.bottom() < side.y || q.y > side.bottom() { continue }
                ui.c.rect(q, Col::WHITE);
                match o.pics.iter().filter(|p| p.0 .0 == i).min_by_key(|p| p.0 .1) { Some(p) => ui.c.image(p.1, q, 1.), None => want.insert(0, (i, 240)) }
                ink(ui.c, q, &o.k.marks, i);
                ui.c.stroke(q.inset(if i == at { -2.5 } else { 0. }), if i == at { 3. } else { 0. }, if i == at { 2.4 } else { 0.6 }, if i == at { th.accent } else { th.text.a(0.2) });
                ui.c.text(r(q.x, q.bottom() + 6., q.w, 16.), &(i + 1).to_string(), F(11., if i == at { SEMI } else { REG }), th.text2, Al::C);
                if ui.click(hid("rd-sp", i), q).clicked { o.jump = Some((i, 0.)); ui.m.animating = true }
            }
            ui.scroll_end(id, side, tot)
        }
        if let Some(tx) = &o.tx { for a in want { if !o.asked.contains(&a) { if o.asked.len() > 24 { o.asked.clear() } o.asked.push(a); let _ = tx.send(Ask::Page(a.0, a.1)); } } }
    }
    fn words(&mut self, ui: &mut Ui, o: &mut Open, v: R, side: R) {
        let th = ui.cx.th.clone();
        let What::Words(b) = &o.what else { return };
        let (paper, ink) = PAPER[self.b.paper.min(2) as usize];
        let (paper, ink) = (rgb(paper), rgb(ink));
        ui.c.rect(v, paper);
        let mut at = o.k.page.min(b.parts.len() - 1);
        let w = (v.w - 80.).min(660.);
        let z = self.b.letters;
        let key = (at, w as u32, z as u32);
        if o.lay.as_ref().is_none_or(|l| l.0 != key) {
            let (mut y, mut l) = (30f32, vec![]);
            for (i, x) in b.parts[at].1.iter().enumerate() {
                let (f, lh, gap, ind) = style(x, z);
                match x {
                    Block::Pic(s) => {
                        let p = o.art.entry(s.clone()).or_insert_with(|| b.pics.get(s).and_then(|d| crate::gfx::decode(d, 1400)).map(Rc::new));
                        if let Some(p) = p { let k = (w / p.width() as f32).min(620. / p.height() as f32).min(1.); let h = p.height() as f32 * k; l.push((y, h, i, vec![])); y += h + 18. }
                    }
                    Block::Rule => { l.push((y, 24., i, vec![])); y += 34. }
                    Block::Head(_, t) | Block::Para(t) | Block::Item(t) | Block::Quote(t) => { if matches!(x, Block::Head(..)) && y > 40. { y += z * 0.8 } let t = raw_wrap(t, f, w - ind, 9999); let h = t.len() as f32 * lh; l.push((y, h, i, t)); y += h + gap }
                }
            }
            o.lay = Some((key, l, y + 90.));
            if o.jump.is_none() { o.jump = Some((at, o.k.part)) }
        }
        let (_, lay, tot) = o.lay.as_ref().unwrap();
        let id = hid("rd-words", 0);
        if let Some((_, t)) = o.jump.take() { let y = (t * tot).clamp(0., (tot - v.h).max(0.)); ui.m.scroll.insert(id, (y, y, 0.)); }
        let off = ui.scroll_begin(id, v, *tot);
        if ui.i.focused && ui.m.focus == 0 {
            let by = if ui.key(Key::Down) { 60. } else if ui.key(Key::Up) { -60. } else if ui.key(Key::PgDn) || ui.i.text == " " { v.h - 60. } else if ui.key(Key::PgUp) { 60. - v.h } else { 0. };
            if by != 0. { if let Some(x) = ui.m.scroll.get_mut(&id) { x.1 = (x.1 + by).clamp(0., (tot - v.h).max(0.)); ui.m.animating = true } }
        }
        o.k.part = off / tot;
        let x0 = v.cx() - w / 2.;
        for (y, h, i, t) in lay {
            let y = v.y + y - off;
            if y + h < v.y || y > v.bottom() { continue }
            let x = &b.parts[at].1[*i];
            let (f, lh, _, ind) = style(x, z);
            match x {
                Block::Pic(s) => if let Some(Some(p)) = o.art.get(s) { let k = h / p.height() as f32; ui.c.image_rr(p, r(v.cx() - p.width() as f32 * k / 2., y, p.width() as f32 * k, *h), 4., 1.) },
                Block::Rule => { ui.c.text(r(x0, y, w, 24.), "•   •   •", F(13., REG), ink.a(0.5), Al::C); }
                _ => {
                    if let Block::Quote(_) = x { ui.c.rr(r(x0 + 4., y, 3., *h), 1.5, ink.a(0.25)) }
                    if let Block::Item(_) = x { ui.c.circle(x0 + 9., y + lh / 2., 2.4, ink.a(0.7)) }
                    for (n, t) in t.iter().enumerate() { let y = y + n as f32 * lh; if y > v.y - lh && y < v.bottom() { ui.c.raw_text_at(x0 + ind, y + lh / 2. + f.0 * 0.36, t, f, ink.a(if matches!(x, Block::Quote(_)) { 0.8 } else { 1. })) } }
                }
            }
        }
        // ---- on to the next one
        let y = v.y + tot - 62. - off;
        let mut to = None;
        for (j, (t, can)) in [("Previous", at > 0), ("Next Chapter", at + 1 < b.parts.len())].into_iter().enumerate() {
            if !can { continue }
            let bw = if j == 0 { 92. } else { 124. };
            let q = if j == 0 { r(x0, y, bw, 30.) } else { r(x0 + w - bw, y, bw, 30.) };
            let k = ui.click(hid("rd-n", j), q);
            ui.c.rr(q, 15., ink.a(if k.hover { 0.14 } else { 0.08 }));
            ui.c.text(q, t, F(12.8, MED), ink, Al::C);
            if k.clicked { to = Some(if j == 0 { at - 1 } else { at + 1 }) }
        }
        ui.scroll_end(id, v, *tot);
        if ui.i.focused && ui.m.focus == 0 { if ui.key(Key::Right) && at + 1 < b.parts.len() { to = Some(at + 1) } if ui.key(Key::Left) && at > 0 { to = Some(at - 1) } }
        if side.w > 0. {
            ui.c.rect(side, if th.dark { rgb(0x232325) } else { rgb(0xf1f1f3) });
            ui.c.rect(r(side.right() - 0.7, side.y, 0.7, side.h), th.sep);
            let id = hid("rd-toc", 0);
            let tot = b.parts.len() as f32 * 31. + 16.;
            let off = ui.scroll_begin(id, side, tot);
            for (i, p) in b.parts.iter().enumerate() {
                let q = r(side.x + 8., side.y + 8. + i as f32 * 31. - off, side.w - 16., 30.);
                if q.bottom() < side.y || q.y > side.bottom() { continue }
                let n = if p.0.is_empty() { format!("Chapter {}", i + 1) } else { p.0.clone() };
                if row(ui, hid("rd-c", i), q, "", th.accent, &n, "", i == at).clicked { to = Some(i) }
            }
            ui.scroll_end(id, side, tot)
        }
        if let Some(t) = to { at = t; (o.k.page, o.k.part, o.lay, o.jump) = (at, 0., None, Some((at, 0.))); ui.m.animating = true }
    }
}
/// Letters, height of a line, room after it and how far in, for a part of a book.
fn style(b: &Block, z: f32) -> (F, f32, f32, f32) {
    match b {
        Block::Head(n, _) => { let k = z * [1.75, 1.45, 1.22, 1.1][(*n as usize - 1).min(3)]; (F(k, BOLD), k * 1.28, z * 0.8, 0.) }
        Block::Item(_) => (F(z, REG), z * 1.58, z * 0.4, 24.),
        Block::Quote(_) => (F(z * 0.97, REG), z * 1.55, z * 0.75, 22.),
        _ => (F(z, REG), z * 1.6, z * 0.75, 0.),
    }
}
fn near(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = if dx == 0. && dy == 0. { 0. } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.) };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn pages_of_a_book() {
        let b = blocks("<html><head><title>x</title><style>p{}</style></head><body><h1>One &amp; Two</h1><p>First\n  line<br/>goes on <b>here</b>&#8217;s</p><ul><li><p>a</p></li><li>b</li></ul><blockquote><p>said</p></blockquote><hr/><p>&nbsp;</p><img alt='p' src=\"../i/a%20b.png\"/>tail</body></html>");
        assert_eq!(b, [Block::Head(1, "One & Two".into()), Block::Para("First line goes on here’s".into()), Block::Item("a".into()), Block::Item("b".into()), Block::Quote("said".into()), Block::Rule, Block::Pic("../i/a%20b.png".into()), Block::Para("tail".into())]);
        assert_eq!(beside("OEBPS/text/c1.xhtml", "../i/a%20b.png#x"), "OEBPS/i/a b.png");
        assert!(natural("page 9.jpg") < natural("page 10.jpg"));
        assert!(blocks("<p").is_empty() && blocks("a < b").len() == 1);
    }
    fn zipped(name: &str, l: &[(&str, &[u8])]) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ss-{}-{name}", std::process::id()));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (n, b) in l { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(b).unwrap() }
        z.finish().unwrap();
        p
    }
    #[test]
    fn opens_an_epub() {
        let p = zipped("a.epub", &[("META-INF/container.xml", br#"<container><rootfiles><rootfile full-path="O/b.opf"/></rootfiles></container>"#), ("O/b.opf", br#"<package><metadata><dc:title id="t">Ferns</dc:title><dc:creator>M. Lind</dc:creator></metadata><manifest><item id="n" href="toc.ncx" media-type="application/x-dtbncx+xml"/><item href="t/1.html" id="a" media-type="x"/><item id="b" href="t/2.html" media-type="x"/></manifest><spine toc="n"><itemref idref="a"/><itemref idref="b"/></spine></package>"#), ("O/toc.ncx", br#"<navMap><navPoint id="1"><navLabel><text>The Start</text></navLabel><content src="t/1.html"/></navPoint></navMap>"#), ("O/t/1.html", b"<body><p>Hello</p></body>"), ("O/t/2.html", b"<body><h2>Later</h2><p>Bye</p></body>")]);
        let b = epub(&p).unwrap();
        assert_eq!((b.title.as_str(), b.by.as_str(), b.parts.len(), b.parts[0].0.as_str(), b.parts[1].0.as_str()), ("Ferns", "M. Lind", 2, "The Start", "Later"));
        std::fs::remove_file(p).unwrap()
    }
}
