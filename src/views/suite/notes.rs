//! Notes: folders, a list, and a page to write on. Everything stays in one file on this PC.
use super::*;
use crate::views::edit::{Opt, Page};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: u64,
    pub folder: u64,
    pub text: String,
    /// When it was changed, in seconds
    pub at: i64,
    pub pin: bool,
    /// In the bin since then, or 0
    pub gone: i64,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Book {
    pub folders: Vec<(u64, String)>,
    pub notes: Vec<Note>,
}
const DAYS: i64 = 30;
impl Book {
    pub fn read() -> Book {
        let mut b: Book = load("notes");
        let now = crate::clock::millis() / 1000;
        b.notes.retain(|n| n.gone == 0 || now - n.gone < DAYS * 86400);
        b
    }
}
/// The first line is the title, what follows shows below it.
pub fn heads(t: &str) -> (String, String) {
    let clean = |l: &str| l.trim_start_matches(['☐', '☑', '•', ' ']).trim().to_string();
    let mut l = t.lines().map(clean).filter(|l| !l.is_empty());
    (l.next().unwrap_or("New Note".into()), l.next().unwrap_or("No more text".into()))
}
/// Which notes are shown.
#[derive(Clone, Copy, PartialEq)]
enum In { All, Folder(u64), Bin }
pub struct Notes {
    b: Book,
    at: In,
    pick: u64,
    page: Page,
    find: String,
    name: Option<(u64, String)>,
    /// When it has to be written down
    due: Option<std::time::Instant>,
}
impl Notes {
    pub fn new(what: &str) -> Notes {
        let mut n = Notes { b: Book::read(), at: In::All, pick: 0, page: Page::default(), find: String::new(), name: None, due: None };
        if let Some(t) = what.strip_prefix("text:") { n.add(t) } else { n.first() }
        n
    }
    fn shown(&self) -> Vec<Note> {
        let w = self.find.to_lowercase();
        let mut l: Vec<Note> = self.b.notes.iter().filter(|n| match self.at { In::All => n.gone == 0, In::Folder(f) => n.gone == 0 && n.folder == f, In::Bin => n.gone > 0 }).filter(|n| w.is_empty() || n.text.to_lowercase().contains(&w)).cloned().collect();
        l.sort_by_key(|n| (!n.pin, -n.at));
        l
    }
    fn first(&mut self) { let id = self.shown().first().map_or(0, |n| n.id); self.open(id) }
    fn open(&mut self, id: u64) {
        self.pick = id;
        self.page = Page::new(self.b.notes.iter().find(|n| n.id == id).map_or("", |n| &n.text))
    }
    fn add(&mut self, t: &str) {
        let folder = if let In::Folder(f) = self.at { f } else { 0 };
        if self.at == In::Bin { self.at = In::All }
        let n = Note { id: id(), folder, text: t.into(), at: crate::clock::millis() / 1000, ..Default::default() };
        let i = n.id;
        self.b.notes.push(n);
        self.find.clear();
        self.open(i);
        self.keep()
    }
    fn keep(&mut self) { self.due.get_or_insert(std::time::Instant::now()); }
    fn write(&mut self) {
        if self.due.take().is_some() {
            // a page nobody wrote on isn't worth keeping
            let pick = self.pick;
            let mut b = self.b.clone();
            b.notes.retain(|n| n.id == pick || !n.text.trim().is_empty());
            save("notes", &b);
            self.b = b
        }
    }
    fn delete(&mut self, id: u64) {
        let now = crate::clock::millis() / 1000;
        if let Some(n) = self.b.notes.iter_mut().find(|n| n.id == id) { if n.gone > 0 || n.text.trim().is_empty() { let i = n.id; self.b.notes.retain(|n| n.id != i) } else { n.gone = now } }
        self.keep();
        self.first()
    }
}
impl Tool for Notes {
    fn bye(&mut self) { self.keep(); self.pick = 0; self.write() }
    fn has_sheet(&self) -> bool { self.name.is_some() }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        let id: u64 = v.split(',').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        match k {
            "text" => self.add(v),
            "show" => { self.find.clear(); self.at = In::All; self.open(id) }
            "delete" => self.delete(id),
            "back" => { if let Some(n) = self.b.notes.iter_mut().find(|n| n.id == id) { n.gone = 0 } self.keep(); self.first() }
            "pin" => { if let Some(n) = self.b.notes.iter_mut().find(|n| n.id == id) { n.pin = !n.pin } self.keep() }
            "move" => { let f = v.split(',').nth(1).and_then(|n| n.parse().ok()).unwrap_or(0); if let Some(n) = self.b.notes.iter_mut().find(|n| n.id == id) { n.folder = f } self.keep() }
            "rename" => self.name = self.b.folders.iter().find(|f| f.0 == id).cloned(),
            "drop" => { self.b.folders.retain(|f| f.0 != id); self.b.notes.iter_mut().filter(|n| n.folder == id).for_each(|n| n.folder = 0); self.at = In::All; self.keep() }
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let (sw, lw) = (196f32, 250f32);
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        // ---- folders
        let mut y = k.q.y + 54.;
        let live = |f: u64| self.b.notes.iter().filter(|n| n.gone == 0 && n.folder == f).count();
        let mut rows = vec![(In::All, "All Notes".to_string(), "notebook-pen", self.b.notes.iter().filter(|n| n.gone == 0).count()), (In::Folder(0), "Notes".into(), "folder", live(0))];
        rows.extend(self.b.folders.iter().map(|f| (In::Folder(f.0), f.1.clone(), "folder", live(f.0))));
        let bin = self.b.notes.iter().filter(|n| n.gone > 0).count();
        if bin > 0 { rows.push((In::Bin, "Recently Deleted".into(), "trash-2", bin)) }
        for (i, (at, n, s, c)) in rows.iter().enumerate() {
            let b = r(p.x + 10., y, p.w - 20., 30.);
            y += 31.;
            let o = row(ui, hid("nt-f", i), b, s, th.accent, n, &c.to_string(), self.at == *at);
            if o.clicked { self.write(); self.at = *at; self.first() }
            if let (true, In::Folder(f)) = (o.right, at) { if *f != 0 { here(ui, vec![Item::new("Rename…", todo("notes", &format!("rename:{f}"))), Item::new("Delete Folder", todo("notes", &format!("drop:{f}")))]) } }
        }
        let b = r(p.x + 10., p.bottom() - 40., p.w - 20., 30.);
        if row(ui, hid("nt-new", 0), b, "circle-plus", th.text2, "New Folder", "", false).clicked { self.name = Some((0, String::new())) }
        // ---- the list
        let l = r(k.q.x + sw, k.q.y, lw, k.q.h);
        ui.c.rect(r(l.right(), l.y, 0.7, l.h), th.sep);
        let list = self.shown();
        let title = rows.iter().find(|r| r.0 == self.at).map_or("Notes".into(), |r| r.1.clone());
        name(ui, l.x + 18., k.q, lw - 30., &title, &if list.len() == 1 { "1 note".into() } else { format!("{} notes", list.len()) });
        let v = r(l.x, l.y + k.bar, l.w, l.h - k.bar);
        let id = hid("nt-list", 0);
        let tot = list.len() as f32 * 63. + 12.;
        let off = ui.scroll_begin(id, v, tot);
        for (i, n) in list.iter().enumerate() {
            let b = r(v.x + 10., v.y + 4. + i as f32 * 63. - off, v.w - 20., 62.);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let o = ui.click(hid("nt-n", n.id as usize), b);
            let on = n.id == self.pick;
            if on { ui.c.rr(b, 8., if ui.i.focused { th.accent.a(if th.dark { 0.36 } else { 0.24 }) } else { th.text.a(0.10) }) } else if o.hover { ui.c.rr(b, 8., th.text.a(0.04)) }
            if i > 0 && !on && list[i - 1].id != self.pick { ui.c.rect(r(b.x + 14., b.y - 0.5, b.w - 24., 0.6), th.sep) }
            let (a, c) = heads(&n.text);
            let w = b.w - 28. - if n.pin { 16. } else { 0. };
            ui.c.text(r(b.x + 14., b.y + 9., w, 19.), &fit(&crate::tongue::own(&a), F(13.2, BOLD), w, false), F(13.2, BOLD), th.text, Al::L);
            if n.pin { ui.c.sym_w("*pin", b.right() - 16., b.y + 18., 12., th.accent, 2.) }
            let d = day(n.at, ui.cx.cfg.clock_24h);
            ui.c.text(r(b.x + 14., b.y + 30., b.w - 28., 17.), &fit(&format!("{d}   {}", crate::tongue::own(&c)), F(12., REG), b.w - 28., false), F(12., REG), th.text2, Al::L);
            if o.clicked && !on { self.write(); self.open(n.id) }
            if o.right {
                let i = n.id;
                let t = |s: &str| todo("notes", &format!("{s}:{i}"));
                let mut m = if n.gone > 0 { vec![Item::new("Put Back", t("back"))] } else {
                    let f = std::iter::once((0u64, "Notes".to_string())).chain(self.b.folders.clone()).map(|(f, s)| Item::new(&s, todo("notes", &format!("move:{i},{f}"))).on(n.folder == f)).collect();
                    vec![Item::new(if n.pin { "Unpin" } else { "Pin to Top" }, t("pin")), Item::sub("Move to", f), Item::new("Copy Text", Cmd::CopyText(n.text.clone()))]
                };
                m.extend([Item::sep(), Item::new(if n.gone > 0 { "Delete for Good" } else { "Delete" }, t("delete"))]);
                here(ui, m)
            }
        }
        ui.scroll_end(id, v, tot);
        // ---- the page
        let e = r(l.right() + 0.7, k.q.y, k.q.right() - l.right() - 0.7, k.q.h);
        top(ui, r(l.x, k.q.y, k.q.right() - l.x, 0.), k.bar);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let old = self.find.clone();
        search(ui, &mut x, k.cy, hid("nt-find", 0), &mut self.find, 170.);
        if old != self.find && !self.shown().iter().any(|n| n.id == self.pick) { self.first() }
        let live = self.b.notes.iter().find(|n| n.id == self.pick).filter(|n| n.gone == 0).is_some();
        match group(ui, &mut x, k.cy, "nt-t", &[("square-pen", true), ("circle-check", live), ("list", live), ("trash-2", self.pick != 0)]) {
            Some(0) => { self.write(); self.add(""); ui.m.focus = hid("nt-page", 0) }
            Some(1) => { self.page.boxes(); self.taken() }
            Some(2) => { self.page.bullets(); self.taken() }
            Some(3) => { let p = self.pick; self.delete(p) }
            _ => {}
        }
        if ui.i.focused && ui.key(Key::Cmd('n')) { self.write(); self.add(""); ui.m.focus = hid("nt-page", 0) }
        let body = r(e.x + 30., e.y + k.bar + 14., e.w - 36., e.h - k.bar - 20.);
        if self.pick == 0 { empty(ui, r(e.x, e.y + k.bar, e.w, e.h - k.bar), "No Note", "Write one with the pen above, or press Ctrl+N."); }
        else if !live {
            ui.c.text(r(e.x, e.bottom() - 40., e.w, 20.), "Put this note back to change it. After 30 days it goes away by itself.", F(12., REG), th.text2, Al::C);
            let was = std::mem::take(&mut ui.m.focus);
            let i = ui.i;
            static CALM: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
            ui.i = CALM.get_or_init(Default::default);
            self.page.draw(ui, hid("nt-page", 0), body, &opt());
            (ui.i, ui.m.focus) = (i, was)
        } else {
            let at = self.b.notes.iter().find(|n| n.id == self.pick).map_or(0, |n| n.at);
            ui.c.text(r(e.x, e.y + k.bar + 6., e.w, 16.), &crate::clock::at(at).format(if ui.cx.cfg.clock_24h { "%B %-d, %Y at %H:%M" } else { "%B %-d, %Y at %-I:%M %p" }).to_string(), F(11.2, REG), th.text3.a(1.2), Al::C);
            let body = r(body.x, body.y + 14., body.w, body.h - 14.);
            if self.page.draw(ui, hid("nt-page", 0), body, &opt()) { self.taken() }
        }
        if self.due.is_some_and(|d| d.elapsed().as_millis() > 900) { self.write() } else if self.due.is_some() { ui.m.blink = true }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let Some((id, mut s)) = self.name.take() else { return false };
        let p = leaf(ui, k.q, 380., 148., if id == 0 { "New Folder" } else { "Rename Folder" });
        if ui.m.focus == 0 { ui.m.focus = hid("nt-name", 0); ui.m.caret = s.chars().count() }
        let go = ui.field(hid("nt-name", 0), r(p.x + 24., p.y + 52., p.w - 48., 30.), &mut s, "Name", F(13., REG), false).1;
        let ok = !s.trim().is_empty();
        match answer(ui, p, "Save", ok).or((go && ok).then_some(true)) {
            None => self.name = Some((id, s)),
            Some(true) => {
                if id == 0 { let n = super::id(); self.b.folders.push((n, s.trim().into())); self.at = In::Folder(n); self.first() } else if let Some(f) = self.b.folders.iter_mut().find(|f| f.0 == id) { f.1 = s.trim().into() }
                self.keep()
            }
            _ => {}
        }
        self.name.is_some()
    }
}
impl Notes {
    /// What is on the page goes into the note.
    fn taken(&mut self) {
        let t = self.page.text();
        if let Some(n) = self.b.notes.iter_mut().find(|n| n.id == self.pick) { if n.text != t { (n.text, n.at) = (t, crate::clock::millis() / 1000) } }
        self.keep()
    }
}
fn opt() -> Opt { Opt { f: F(14.5, REG), lh: 22.5, hint: "", boxes: true, title: true, ..Default::default() } }
/// The time today, a weekday this week, else the date.
pub fn day(at: i64, h24: bool) -> String {
    let (t, n) = (crate::clock::at(at), crate::clock::now());
    match (n.date() - t.date()).num_days() {
        0 => t.format(if h24 { "%H:%M" } else { "%-I:%M %p" }).to_string(),
        1 => "Yesterday".into(),
        2..=6 => t.format("%A").to_string(),
        _ => t.format("%-m/%-d/%y").to_string(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        assert_eq!(heads("\n☐ milk\n\n☑ bread"), ("milk".into(), "bread".into()));
        assert_eq!(heads(""), ("New Note".into(), "No more text".into()));
    }
}
