//! What comes up when an app asks for a file: Finder as a sheet, after its designer's own drawing, in place of Windows'
//! dialog. `win/asks.rs` hides that one, and hands it what was chosen here.
use super::*;

/// What the app wants.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Wish {
    pub dialog: isize,
    pub title: String,
    /// Endings it takes, small and without a dot; none for all
    pub ends: Vec<String>,
    pub folder: bool,
    pub many: bool,
    pub start: Option<String>,
}
/// The endings in what a dialog says about its kinds of files, such as "Pictures (*.png;*.jpg)".
pub fn endings(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s.split(|c: char| matches!(c, ';' | ',' | '(' | ')' | ' ')).filter_map(|p| p.strip_prefix("*.")).map(|p| p.to_lowercase()).filter(|p| !p.is_empty()).collect();
    if v.iter().any(|p| p.contains('*')) { v.clear() }
    v.dedup();
    v
}
struct Row { path: String, list: Vec<Entry>, heads: Vec<(usize, String)>, sel: Option<usize>, err: Option<String> }
pub struct Ask {
    pub wish: Wish,
    /// Some once it is decided: the files, or none for Cancel
    pub done: Option<Vec<String>>,
    root: String,
    rows: Vec<Row>,
    back: Vec<String>,
    fwd: Vec<String>,
    list: bool,
    group: u8,
    search: String,
    /// More than one, in the last column that was clicked
    more: BTreeSet<String>,
    /// The list of places was used last, so what is chosen there is blue and the files are gray
    aside: bool,
    /// The folders above are shown, and all there is to know about a file
    up: bool,
    full: bool,
}
pub const SIZE: (f32, f32) = (880., 448.);
const SIDE: f32 = 148.;
const COL: f32 = 245.;
fn row(path: &str, group: u8, search: &str) -> Row {
    let (mut list, err) = match read(path, false) { Ok(l) => (l, None), Err(e) => (vec![], Some(e)) };
    if !search.is_empty() { let s = search.to_lowercase(); list.retain(|e| e.name.to_lowercase().contains(&s)) }
    let mut heads: Vec<(usize, String)> = vec![];
    if group > 0 {
        let mut l: Vec<((i64, String), Entry)> = list.into_iter().map(|e| (shelf::head_of(&e, group), e)).collect();
        l.sort_by(|a, b| a.0.0.cmp(&b.0.0).then_with(|| if group == 1 { a.0.1.cmp(&b.0.1) } else { std::cmp::Ordering::Equal }).then_with(|| natural(&a.1.name, &b.1.name)));
        list = vec![];
        for (h, e) in l { if heads.last().is_none_or(|x| x.1 != h.1) { heads.push((list.len(), h.1)) } list.push(e) }
    } else { list.sort_by(|a, b| natural(&a.name, &b.name)) }
    Row { path: path.into(), list, heads, sel: None, err }
}
/// A flat gray button.
fn plate(ui: &mut Ui, id: u64, q: R, on: bool) -> Resp {
    let k = if on { ui.click(id, q) } else { Resp::default() };
    let t = ui.cx.th.text;
    ui.c.rr(q, 6., t.a(if k.held { 0.17 } else { 0.092 } * if on { 1. } else { 0.45 }));
    k
}
impl Ask {
    pub fn new(wish: Wish) -> Ask {
        let root = wish.start.clone().filter(|p| Path::new(p).is_dir()).or_else(|| plat::known("Downloads")).or_else(|| plat::known("Home")).unwrap_or_default();
        let mut a = Ask { wish, done: None, root: String::new(), rows: vec![], back: vec![], fwd: vec![], list: false, group: 3, search: String::new(), more: Default::default(), aside: true, up: false, full: false };
        a.go(&root);
        a
    }
    fn go(&mut self, p: &str) {
        self.root = p.into();
        self.search.clear();
        self.rows = vec![row(p, self.group, "")];
        self.more.clear()
    }
    fn fresh(&mut self) { self.rows = vec![row(&self.root.clone(), self.group, &self.search)]; self.more.clear() }
    /// Whether the app would take it.
    fn fits(&self, e: &Entry) -> bool {
        if e.dir { return true }
        if self.wish.folder { return false }
        self.wish.ends.is_empty() || e.name.rsplit_once('.').is_some_and(|x| self.wish.ends.contains(&x.1.to_lowercase()))
    }
    fn picked(&self) -> Vec<String> {
        if !self.more.is_empty() { return self.more.iter().cloned().collect() }
        let last = self.rows.iter().rev().find_map(|r| r.sel.and_then(|s| r.list.get(s)));
        match last {
            Some(e) if self.wish.folder && e.dir || !self.wish.folder && !e.dir && self.fits(e) => vec![e.path.clone()],
            None if self.wish.folder && !self.root.contains(':') | Path::new(&self.root).is_dir() => vec![self.root.clone()],
            _ => vec![],
        }
    }
    /// For pictures of it: chooses by name, or "up" and "more".
    pub fn pretend(&mut self, n: &str) {
        match n { "up" => self.up = true, "more" => self.full = true, "list" => { self.list = true; self.fresh() } _ => if let Some((c, i)) = self.rows.iter().enumerate().find_map(|(c, r)| r.list.iter().position(|e| e.name == n).map(|i| (c, i))) { self.click(c, i, false) } }
    }
    fn click(&mut self, ci: usize, i: usize, ctrl: bool) {
        let e = self.rows[ci].list[i].clone();
        if !self.fits(&e) { return }
        self.aside = false;
        if self.wish.many && ctrl && !e.dir {
            if self.more.is_empty() { if let Some(o) = self.rows[ci].sel.map(|s| self.rows[ci].list[s].clone()).filter(|o| !o.dir) { self.more.insert(o.path); } }
            if !self.more.remove(&e.path) { self.more.insert(e.path); }
            return
        }
        self.more.clear();
        self.rows[ci].sel = Some(i);
        self.rows.truncate(ci + 1);
        if e.dir && !self.list { self.rows.push(row(&e.path, self.group, "")) }
    }
    /// Draws the sheet into a window that is as large with its shadow. True once something was decided.
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> bool {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, true, if th.dark { rgb(0x1e1e1e) } else { Col::WHITE });
        let p = r(q.x, q.y, SIDE, q.h);
        self.side(ui, p);
        let v = r(p.right(), q.y, q.w - SIDE, q.h);
        ui.c.rect(r(v.x - 0.5, q.y, 0.5, q.h), th.text.a(0.10));
        // ---- the row above
        let y = q.y + 20.;
        let ink = |on: bool| th.text.a(if on { 0.85 } else { 0.28 });
        let nav = r(q.x + 168., y, 46., 24.);
        ui.c.rr(nav, 6., th.text.a(0.092));
        ui.c.rect(r(nav.cx() - 0.4, y + 5., 0.8, 14.), th.text.a(0.22));
        for n in 0..2 {
            let on = !(if n == 0 { &self.back } else { &self.fwd }).is_empty();
            let b = r(nav.x + n as f32 * 23., y, 23., 24.);
            let k = if on { ui.click(hid("askn", n), b) } else { Resp::default() };
            if k.held { ui.c.rr(b, 6., th.text.a(0.09)) }
            ui.c.sym_w(if n == 0 { "chevron-left" } else { "chevron-right" }, b.cx() + if n == 0 { -1. } else { 1. }, b.cy(), 16.5, ink(on), 2.1);
            if k.clicked {
                let here = self.root.clone();
                let to = if n == 0 { self.fwd.push(here); self.back.pop() } else { self.back.push(here); self.fwd.pop() };
                if let Some(t) = to { self.go(&t) }
            }
        }
        let vb = r(q.x + 222., y, 65., 24.);
        let k = plate(ui, hid("askv", 0), vb, true);
        ui.c.sym_w(if self.list { "f-list" } else { "f-cols" }, vb.x + 21., vb.cy(), 18., ink(true), 1.8);
        ui.c.sym_w("chevron-down", vb.right() - 13.5, vb.cy(), 11., ink(true), 2.6);
        if k.clicked { self.list = !self.list; self.fresh() }
        let gb = r(q.x + 295.5, y, 65., 24.);
        let k = plate(ui, hid("askg", 0), gb, true);
        ui.c.sym_w("f-group", gb.x + 21., gb.cy(), 18., if self.group > 0 { ink(true) } else { th.text.a(0.5) }, 1.8);
        ui.c.sym_w("chevron-down", gb.right() - 13.5, gb.cy(), 11., ink(true), 2.6);
        if k.clicked { self.group = match self.group { 3 => 1, 1 => 0, _ => 3 }; self.fresh() }
        // where we are, and what lies above it
        let here = self.rows.iter().rev().find(|r| r.err.is_none()).map_or(self.root.clone(), |r| r.path.clone());
        let pb = r(q.x + 399., y, 230., 24.);
        let k = plate(ui, hid("askp", 0), pb, true);
        ui.cx.icons.file(ui.c, &here, "", true, R::center(pb.x + 20., pb.cy(), 17., 17.), th.accent);
        ui.c.text(r(pb.x + 31., pb.y, 164., pb.h), &fit(&crate::tongue::folder(&title_of(&here)), F(13., REG), 160., false), F(13., REG), th.text, Al::L);
        ui.c.sym_w("chevrons-up-down", pb.right() - 14., pb.cy(), 13., ink(true), 2.4);
        if k.clicked { self.up = !self.up }
        let sb = r(q.x + 667., y - 1., 194., 26.);
        ui.c.rr(sb, 6., if th.dark { Col::WHITE.a(0.05) } else { Col::WHITE });
        ui.c.stroke(sb, 6., 0.8, th.text.a(0.16));
        ui.c.sym_w("search", sb.x + 14., sb.cy(), 13., th.text.a(0.55), 2.);
        let was = self.search.clone();
        ui.field(hid("asks", 0), r(sb.x + 21., sb.y, sb.w - 28., sb.h), &mut self.search, "Search", F(13., REG), true);
        if was != self.search { self.fresh() }
        ui.c.rect(r(v.x, q.y + 64., v.w, 0.7), th.text.a(0.14));
        // ---- the files
        let body = r(v.x, q.y + 64.7, v.w, 318.);
        // while the folders above are shown, nothing below them hears a click
        let mouse = ui.m.active;
        if self.up && ui.m.active == 0 { ui.m.active = 1 }
        if self.list { self.files(ui, r(body.x, body.y, body.w, body.h), 0, body.w) } else {
            let last = self.rows.last().and_then(|r| r.sel.map(|s| r.list[s].clone())).filter(|e| !e.dir);
            // what is known about a file gets all the room that is left
            let used = self.rows.len() as f32 * COL;
            let rest = (body.w - used).max(COL * 1.1);
            let total = used + if last.is_some() { rest } else { 0. };
            let sx = ui.anim(hid("askx", 0), (total - body.w).max(0.), 16.);
            ui.clip_push(body);
            for ci in 0..self.rows.len() {
                let c = r(body.x + ci as f32 * COL - sx, body.y, COL, body.h);
                if c.right() > body.x { self.files(ui, c, ci, COL) }
                ui.c.rect(r(c.right() - 0.6, c.y, 0.6, c.h), th.text.a(0.14));
            }
            if let Some(e) = last { self.shown(ui, r(body.x + used - sx, body.y, rest, body.h), &e) }
            ui.clip_pop()
        }
        if self.up { ui.m.active = mouse }
        ui.c.rect(r(v.x, body.bottom(), v.w, 0.7), th.text.a(0.14));
        // ---- done
        let chosen = self.picked();
        if !self.wish.ends.is_empty() && !self.wish.folder {
            let t = self.wish.ends.iter().take(6).map(|e| e.to_uppercase()).collect::<Vec<_>>().join(", ");
            ui.c.text(r(v.x + 20., q.bottom() - 44., 330., 24.), &crate::tongue::own(&fit(&t, F(11.5, REG), 320., false)), F(11.5, REG), th.text.a(0.45), Al::L);
        }
        let no = r(q.right() - 186., q.bottom() - 44., 79., 24.);
        let yes = r(q.right() - 99., q.bottom() - 44., 79., 24.);
        if plate(ui, hid("asko", 0), no, true).clicked || ui.key(Key::Esc) { self.done = Some(vec![]) }
        ui.c.text(no, "Cancel", F(13., REG), th.text, Al::C);
        let on = !chosen.is_empty();
        let k = if on { ui.click(hid("asko", 1), yes) } else { Resp::default() };
        ui.c.rr(yes, 6., if on { if k.held { th.accent.mix(Col::BLACK, 0.15) } else { th.accent } } else { th.text.a(0.045) });
        ui.c.text(yes, if self.wish.folder { "Choose" } else { "Open" }, F(13., REG), if on { Col::WHITE } else { th.text.a(0.27) }, Al::C);
        if on && (k.clicked || ui.key(Key::Enter)) { self.done = Some(chosen) }
        if self.up { self.above(ui, pb, &here) }
        window::end(ui, q);
        self.keys(ui);
        if ui.i.pressed && ui.m.active == 0 && r(v.x, q.y, v.w, 64.).has(ui.i.mouse) { ui.cx.send(Cmd::DragWindow) }
        self.done.is_some()
    }
    fn keys(&mut self, ui: &mut Ui) {
        if ui.m.focus == hid("asks", 0) || self.rows.is_empty() { return }
        for k in ui.i.keys.clone() {
            let at = self.rows.iter().rposition(|r| r.sel.is_some()).unwrap_or(0);
            let n = self.rows[at].list.len();
            match k {
                Key::Down | Key::Up if n > 0 => {
                    let s = self.rows[at].sel;
                    let mut i = s.map_or(-1, |s| s as i64);
                    let d = if k == Key::Down { 1 } else { -1 };
                    if s.is_none() && d < 0 { i = n as i64 }
                    loop { i += d; if i < 0 || i >= n as i64 { return } if self.fits(&self.rows[at].list[i as usize]) { break } }
                    self.click(at, i as usize, false)
                }
                Key::Right if at + 1 < self.rows.len() => { if let Some(i) = (0..self.rows[at + 1].list.len()).find(|i| self.fits(&self.rows[at + 1].list[*i])) { self.click(at + 1, i, false) } }
                Key::Left if at > 0 => { self.rows[at].sel = None; self.rows.truncate(at + 1) }
                _ => {}
            }
        }
    }
    /// The folders above the one that is open, under its name.
    fn above(&mut self, ui: &mut Ui, b: R, here: &str) {
        let th = ui.cx.th.clone();
        let mut l: Vec<String> = vec![here.into()];
        if Path::new(here).is_absolute() { l.extend(Path::new(here).ancestors().skip(1).map(|p| p.to_string_lossy().to_string()).filter(|p| !p.is_empty())) }
        l.truncate(9);
        let m = r(b.x, b.y, b.w, l.len() as f32 * 24. + 10.);
        let bd = ui.bd.clone();
        ui.c.shadow(m, 12., 26., 9., Col::BLACK.a(0.28));
        ui.c.rr(m, 12., if th.dark { rgb(0x2b2b2c) } else { rgb(0xfbfbfb) });
        let _ = bd;
        ui.c.stroke(m, 12., 0.6, th.text.a(0.16));
        let mut to = None;
        for (n, p) in l.iter().enumerate() {
            let q = r(m.x + 5., m.y + 5. + n as f32 * 24., m.w - 10., 24.);
            let k = ui.click(hid("asku", n), q);
            let on = k.hover;
            if on { ui.c.rr(q, 7., th.accent) }
            ui.cx.icons.file(ui.c, p, "", true, R::center(q.x + 15., q.cy(), 17., 17.), th.accent);
            ui.c.text(r(q.x + 28., q.y, q.w - 34., q.h), &fit(&crate::tongue::folder(&title_of(p)), F(13., REG), q.w - 36., false), F(13., REG), if on { Col::WHITE } else { th.text }, Al::L);
            if k.clicked { to = Some(p.clone()) }
        }
        if let Some(p) = to { self.up = false; if p != self.root { self.back.push(self.root.clone()); self.fwd.clear(); self.go(&p) } } else if ui.i.pressed && !m.has(ui.i.mouse) { self.up = false }
    }
    fn side(&mut self, ui: &mut Ui, p: R) {
        let th = ui.cx.th.clone();
        let bd = ui.bd.clone();
        ui.c.glass(p, 0., &bd, Glass { rim: 0., lens: 0., ..th.glass_side });
        let k = |n: &str| plat::known(n);
        let mut l: Vec<(String, &'static str, f32, String)> = vec![("Recents".into(), "f-recents", 17., "recents:".into()), ("Shared".into(), "f-people", 21., "shared:".into()), ("#Favorites".into(), "", 0., String::new())];
        for (n, s, z) in [("Desktop", "f-desk", 19.), ("Documents", "f-doc", 18.), ("Downloads", "f-down", 17.5), ("Pictures", "image", 17.)] { if let Some(d) = k(n) { l.push((n.into(), s, z, d)) } }
        if l.last().is_some_and(|x| x.0 == "#Favorites") { l.pop(); }
        l.push(("#Locations".into(), "", 0., String::new()));
        if ui.cx.cfg.drive.on { l.push(("Simple Drive".into(), "cloud", 19., ui.cx.cfg.drive.root.clone())) }
        if let Some(h) = k("Home") { l.push((ui.cx.sys.host.user.clone(), "f-house", 19., h)) }
        for d in &ui.cx.sys.drives { l.push((format!("{} ({})", d.name, d.root.trim_end_matches('\\')), "f-disk", 19., d.root.clone())) }
        for o in crate::images::open() { l.push((o.name, "f-disk", 19., o.root)) }
        l.push(("#Tags".into(), "", 0., String::new()));
        for (n, t) in labels::TAGS.iter().enumerate() { l.push((t.0.into(), "", 0., format!("tag:{n}"))) }
        let tall: f32 = l.iter().map(|x| if x.0.starts_with('#') { 24. } else { 32. }).sum::<f32>() + 22.;
        let id = hid("askside", 0);
        let off = ui.scroll_begin(id, p, tall);
        let mut y = p.y + 10.5 - off;
        let mut place = false;
        for (i, (n, s, z, to)) in l.iter().enumerate() {
            if let Some(h) = n.strip_prefix('#') {
                ui.c.text(r(p.x + 16., y + 8., 120., 16.), h, F(11., SEMI), th.text.a(if th.dark { 0.42 } else { 0.47 }), Al::L);
                place = h != "Favorites";
                y += 24.;
                continue
            }
            let b = r(p.x + 10., y, p.w - 20., 32.);
            y += 32.;
            let on = *to == self.root;
            let lit = on && self.aside;
            if on { ui.c.rr(b, 8., if lit { th.accent } else { th.text.a(if th.dark { 0.15 } else { 0.093 }) }) }
            if let Some(c) = to.strip_prefix("tag:").and_then(|n| n.parse::<usize>().ok()) { ui.c.circle(p.x + 28.5, b.cy(), 6.2, rgb(labels::TAGS[c].1)) } else { ui.c.sym_w(s, p.x + 28.5, b.cy(), *z, if lit { Col::WHITE } else if place { th.text.a(0.55) } else { th.accent }, 1.75) }
            let f = F(13., if on && !lit { BOLD } else { MED });
            ui.c.text(r(p.x + 46., b.y, b.right() - p.x - 50., b.h), &fit(&crate::tongue::folder(n), f, b.right() - p.x - 52., false), f, if lit { Col::WHITE } else { th.text }, Al::L);
            let k = ui.click(hid("asksd", i), b);
            if k.down { self.aside = true; ui.m.focus = 0 }
            if k.clicked && !on { self.back.push(self.root.clone()); self.fwd.clear(); self.go(to) }
        }
        ui.scroll_end(id, p, tall)
    }
    /// One column, or the whole list.
    fn files(&mut self, ui: &mut Ui, c: R, ci: usize, wide: f32) {
        let th = ui.cx.th.clone();
        let Some(rw) = self.rows.get(ci) else { return };
        if let Some(e) = &rw.err { ui.c.para(r(c.x + 20., c.cy() - 20., c.w - 40., 17.), e, F(12.5, REG), th.text2, 17., 4, Al::C); return }
        const H: f32 = 22.;
        const HEAD: f32 = 28.;
        // from the last file of a group to the first of the next
        const GAP: f32 = 53.;
        let tops: Vec<f32> = { let mut y = 0.; let mut v = vec![]; for i in 0..rw.list.len() { if rw.heads.iter().any(|h| h.0 == i) { y += if i == 0 { HEAD + 6. } else { GAP } } v.push(y); y += H } v.push(y + 12.); v };
        let tall = *tops.last().unwrap();
        let id = hid(&rw.path, 900 + ci);
        let off = ui.scroll_begin(id, c, tall);
        let mut hit = None;
        for i in 0..rw.list.len() {
            let b = r(c.x + 10., c.y + tops[i] - off, wide - 21., H);
            if b.bottom() < c.y || b.y > c.bottom() { continue }
            let e = &self.rows[ci].list[i];
            let ok = self.fits(e);
            let on = self.rows[ci].sel == Some(i) && self.more.is_empty() || self.more.contains(&e.path);
            let front = !self.aside && (ci + 1 >= self.rows.len() || !e.dir || self.rows.get(ci + 1).is_some_and(|r| r.sel.is_none()));
            if on { ui.c.rr(b, 6., if front { rgb(0x0057dd) } else { th.text.a(0.13) }) }
            let ink = if on && front { Col::WHITE } else { th.text.a(if ok { 1. } else { 0.30 }) };
            let e = e.clone();
            ui.c.push(r(b.x + 2., b.y, 24., b.h), if ok { 1. } else { 0.35 });
            shelf::pic(ui, &e, R::center(b.x + 14., b.cy(), 16.5, 16.5), th.accent);
            ui.c.pop();
            let room = b.w - 27. - if self.list { 250. } else if e.dir { 20. } else { 8. };
            ui.c.text(r(b.x + 27., b.y, room + 4., b.h), &crate::tongue::own(&fit(&e.name, F(13., REG), room, true)), F(13., REG), ink, Al::L);
            if self.list {
                if let Some(t) = e.time { let d: chrono::DateTime<chrono::Local> = t.into(); ui.c.text(r(b.right() - 240., b.y, 140., b.h), &d.format("%b %-d, %Y at %-I:%M %p").to_string(), F(12., REG), ink.a(0.7), Al::L); }
                if !e.dir { ui.c.text(r(b.right() - 90., b.y, 82., b.h), &plat::size_str(e.size), F(12., REG), ink.a(0.7), Al::Rt); }
            }
            if e.dir { ui.c.sym_w("chevron-right", b.right() - 8.5, b.cy(), 11.5, ink.a(0.6), 2.4) }
            let k = ui.click(hid(&e.path, 912), b);
            if k.down { ui.m.focus = 0; hit = Some((i, k.dbl)) }
        }
        // the head of a group stays while its files go by
        let heads = self.rows[ci].heads.clone();
        for (n, (i, h)) in heads.iter().enumerate() {
            let own = if n == 0 { 0. } else { tops[*i] - 26.5 };
            let next = heads.get(n + 1).map_or(f32::MAX, |x| tops[x.0] - 26.5);
            if next <= off { continue }
            let y = c.y + (own - off).max(0.).min(next - off - HEAD);
            if y > c.bottom() { break }
            let b = r(c.x, y, wide - 0.6, HEAD);
            let stuck = own <= off;
            if stuck { ui.c.rect(b, if th.dark { rgb(0x1e1e1e) } else { Col::WHITE }.a(0.94)); ui.c.rect(r(b.x, b.bottom() - 0.6, b.w, 0.6), th.text.a(0.12)) }
            ui.c.text(r(b.x + 37., b.y, 200., b.h), h, F(11., SEMI), th.text.a(0.55), Al::L);
        }
        if self.rows[ci].list.is_empty() && !self.search.is_empty() { ui.c.text(c, "No Results", F(13., REG), th.text3, Al::C); }
        ui.scroll_end(id, c, tall);
        if let Some((i, twice)) = hit {
            let ctrl = ui.i.ctrl || ui.i.shift;
            let e = self.rows[ci].list[i].clone();
            self.click(ci, i, ctrl);
            if twice && self.fits(&e) {
                if e.dir && self.list { self.back.push(self.root.clone()); self.fwd.clear(); self.go(&e.path) } else if !e.dir { self.done = Some(vec![e.path]) }
            }
        }
    }
    /// The chosen file, large, with what is known about it.
    fn shown(&mut self, ui: &mut Ui, c: R, e: &Entry) {
        let th = ui.cx.th.clone();
        // with more to read, all of it moves up
        let c = c.off(0., -ui.anim(hid("askmore", 0), if self.full { 46. } else { 0. }, 14.));
        let b = R::center(c.cx(), c.y + 104.5, (c.w - 40.).min(300.), 187.5);
        match ui.cx.icons.thumb(&e.path) {
            Some(p) => { let q = ui.c.contain(&p, b, 6.); ui.c.stroke(q, 6., 0.6, th.text.a(0.16)) }
            None => ui.cx.icons.file(ui.c, &e.path, &e.name, false, R::center(b.cx(), b.cy(), 128., 128.), th.accent),
        }
        let (x, w) = (c.x + 10.5, c.w - 22.);
        ui.c.text(r(x, c.y + 226., w, 20.), &crate::tongue::own(&fit(&e.name, F(15., SEMI), w, true)), F(15., SEMI), th.text, Al::L);
        ui.c.text(r(x, c.y + 247., w, 18.), &format!("{} - {}", crate::tongue::tr(&kind(e)), plat::size_str(e.size)), F(13., REG), th.text.a(0.55), Al::L);
        ui.c.text(r(x, c.y + 271., 160., 18.), "Information", F(13., SEMI), th.text, Al::L);
        let t = if self.full { "Show Less" } else { "Show More" };
        let m = r(c.right() - 11.5 - 70., c.y + 271., 70., 18.);
        ui.c.text(m, t, F(11.5, REG), th.accent, Al::Rt);
        if ui.click(hid("askm", 0), m).clicked { self.full = !self.full }
        let folder = Path::new(&e.path).parent().map(|p| title_of(&p.to_string_lossy())).unwrap_or_default();
        let l: Vec<(&str, String)> = [("Created", when(e.added.or(e.time))), ("Modified", when(e.time)), ("Where", crate::tongue::folder(&folder).into_owned())].into();
        for (n, (a, t)) in l.into_iter().enumerate() {
            let y = c.y + 293. + n as f32 * 21.;
            if n > 0 && !self.full { break }
            ui.c.text(r(x, y, 100., 18.), a, F(11.5, MED), th.text.a(0.5), Al::L);
            ui.c.text(r(x + 90., y, w - 90., 18.), &t, F(11.5, MED), th.text, Al::Rt);
            ui.c.rect(r(x, y + 20., w, 0.7), th.text.a(0.14));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_what_an_app_takes() {
        assert_eq!(endings("Pictures (*.PNG;*.jpg)"), ["png", "jpg"]);
        assert_eq!(endings("Custom Files (*.jpg;*.jpeg;*.png)"), ["jpg", "jpeg", "png"]);
        assert!(endings("All Files (*.*)").is_empty() && endings("Everything").is_empty());
        let d = std::env::temp_dir().join("ss-ask");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("in")).unwrap();
        for n in ["a.png", "b.txt", "c.PNG"] { std::fs::write(d.join(n), "x").unwrap() }
        std::fs::write(d.join("in").join("z.png"), "x").unwrap();
        let p = d.to_string_lossy().to_string();
        let mut a = Ask::new(Wish { ends: vec!["png".into()], many: true, start: Some(p.clone()), ..Default::default() });
        let at = |a: &Ask, c: usize, n: &str| a.rows[c].list.iter().position(|e| e.name == n).unwrap();
        // what doesn't fit can't be chosen
        a.click(0, at(&a, 0, "b.txt"), false);
        assert!(a.picked().is_empty());
        a.click(0, at(&a, 0, "a.png"), false);
        assert_eq!(a.picked().len(), 1);
        a.click(0, at(&a, 0, "c.PNG"), true);
        assert_eq!(a.picked().len(), 2);
        // a folder opens beside it, and is nothing to upload
        a.click(0, at(&a, 0, "in"), false);
        assert!(a.rows.len() == 2 && a.picked().is_empty());
        a.click(1, 0, false);
        assert!(a.picked()[0].ends_with("z.png"));
        let mut f = Ask::new(Wish { folder: true, start: Some(p.clone()), ..Default::default() });
        assert_eq!(f.picked(), [p]);
        f.click(0, at(&f, 0, "in"), false);
        assert!(f.picked()[0].ends_with("in"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
