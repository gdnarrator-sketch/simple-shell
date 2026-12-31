//! Simple Player: every video on this PC in one place, going on where one stopped, and new ones from a link.
use super::*;
use crate::cut::{files::Files, Source, FILMS};
use crate::fetch;
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Kept { at: HashMap<String, (f32, f32, i64)>, hearts: Vec<String>, everywhere: bool, may: bool }
/// Where a film was left. Called when its window closes.
pub fn remember(path: &str, pos: f32, len: f32) {
    if len < 60. { return }
    let mut k: Kept = load("player");
    if pos < 5. || pos > len - 15. { k.at.remove(path); } else { k.at.insert(path.into(), (pos, len, crate::clock::millis() / 1000)); }
    if k.at.len() > 400 { let mut l: Vec<_> = k.at.iter().map(|x| (x.1 .2, x.0.clone())).collect(); l.sort(); for x in l.into_iter().take(100) { k.at.remove(&x.1); } }
    save("player", &k);
}
pub fn left_at(path: &str) -> Option<f32> { let k: Kept = load("player"); k.at.get(path).map(|a| a.0) }
#[derive(Clone)]
struct Film { path: String, name: String, dir: String, at: i64, size: u64 }
#[derive(Clone, PartialEq)]
enum See { Home, All, Love, Web, Dir(String) }
type Look = HashMap<String, (f64, (u32, u32), Option<Arc<Pixmap>>)>;
struct Desk { ask: Vec<String>, got: Look, new: bool, stop: bool, found: Option<Vec<Film>> }
pub struct Films {
    l: Vec<Film>,
    kept: Kept,
    see: See,
    find: String,
    desk: Arc<Mutex<Desk>>,
    asked: std::collections::HashSet<String>,
    got: Look,
    link: Option<String>,
    full: bool,
    note: (String, f32),
    helper: bool,
    looked: std::time::Instant,
    aura: Option<(String, Arc<Pixmap>)>,
    still: bool,
    /// The next one goes on to Simple Cut
    for_cut: bool,
}
impl Drop for Films { fn drop(&mut self) { self.desk.lock().unwrap().stop = true } }
/// Where videos from links go.
fn web() -> Option<PathBuf> { crate::plat::known("Videos").or_else(|| crate::plat::known("Movies")).map(|v| PathBuf::from(v).join("From the Web")) }
fn scan() -> Vec<Film> {
    let mut l = vec![];
    let mut q: Vec<(PathBuf, u8)> = ["Videos", "Movies", "Downloads", "Desktop"].iter().filter_map(|n| crate::plat::known(n)).map(|p| (PathBuf::from(p), 0)).collect();
    while let Some((d, deep)) = q.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, Ok(m)) = (e.path(), e.metadata()) else { continue };
            if m.is_dir() { if deep < 4 && !e.file_name().to_string_lossy().starts_with('.') { q.push((p, deep + 1)) } continue }
            if !p.extension().is_some_and(|x| FILMS.contains(&x.to_string_lossy().to_lowercase().as_str())) { continue }
            // what is still being written isn't a film yet
            if m.len() < 1000 || p.to_string_lossy().ends_with(".part") { continue }
            l.push(Film { name: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), dir: d.to_string_lossy().into_owned(), at: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs() as i64), size: m.len(), path: p.to_string_lossy().into_owned() })
        }
        if l.len() > 3000 { break }
    }
    l.sort_by_key(|f| -f.at);
    l
}
fn long(s: f64) -> String { let s = s as u64; if s >= 3600 { format!("{} h {} min", s / 3600, s / 60 % 60) } else if s >= 60 { format!("{} min", s / 60) } else { format!("{s} s") } }
impl Films {
    pub fn new(what: &str) -> Films {
        let desk = Arc::new(Mutex::new(Desk { ask: vec![], got: HashMap::new(), new: false, stop: false, found: None }));
        let d = desk.clone();
        std::thread::spawn(move || {
            let l = scan();
            { let mut g = d.lock().unwrap(); (g.found, g.new) = (Some(l), true) }
            let wake = || if let Some(w) = crate::views::terminal::WAKE.get() { w() };
            wake();
            let mut src = Files::new();
            loop {
                let p = { let mut g = d.lock().unwrap(); if g.stop { return } g.ask.pop() };
                let Some(p) = p else { std::thread::sleep(std::time::Duration::from_millis(120)); continue };
                let r = src.about(&p).map(|mut m| { m.id = crate::cut::eyes::PEAKS as u64 + p.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)); let pic = src.picture(&m, (m.secs * 0.12).min(90.), 300); (m.secs, m.size, pic) }).unwrap_or((0., (0, 0), None));
                { let mut g = d.lock().unwrap(); g.got.insert(p, r); g.new = true }
                wake()
            }
        });
        let mut f = Films { l: vec![], kept: load("player"), see: See::Home, find: String::new(), desk, asked: Default::default(), got: HashMap::new(), link: None, full: true, note: Default::default(), helper: crate::plat::fetcher(), looked: std::time::Instant::now(), aura: None, still: false, for_cut: false };
        f.full = !f.kept.everywhere;
        if what == "cutlink" { (f.link, f.for_cut) = (Some(String::new()), true) }
        if let Some(u) = what.strip_prefix("link:") { f.link = Some(u.into()) }
        f
    }
    fn say(&mut self, s: &str) { self.note = (s.into(), 4.5) }
    fn look(&mut self, p: &str) -> Option<(f64, (u32, u32), Option<Arc<Pixmap>>)> { if let Some(g) = self.got.get(p) { return Some(g.clone()) } if self.asked.insert(p.into()) { self.desk.lock().unwrap().ask.push(p.into()) } None }
    fn card(&mut self, ui: &mut Ui, f: &Film, q: R, id: u64) {
        let th = ui.cx.th.clone();
        let p = r(q.x, q.y, q.w, q.w * 0.5625);
        let o = ui.click(id, q);
        let g = self.look(&f.path);
        ui.c.shadow(p, 11., if o.hover { 16. } else { 8. }, 3., Col::BLACK.a(if o.hover { 0.42 } else { 0.24 }));
        ui.c.rr_grad(p, 11., rgb(0x3a3d46), rgb(0x23252b), false);
        match g.as_ref().and_then(|g| g.2.clone()) { Some(t) => ui.c.cover(&t, p, 11.), None => ui.c.sym_w("film", p.cx(), p.cy(), 24., Col::WHITE.a(0.35), 1.6) }
        if let Some((s, (_, h), _)) = &g { if *s > 0. {
            let f = F(10.6, SEMI);
            let mut x = p.right() - 7.;
            for t in [long(*s), if *h >= 2000 { "4K".into() } else if *h >= 1000 { "HD".into() } else { String::new() }] { if t.is_empty() { continue } let w = measure(&t, f) + 11.; let b = r(x - w, p.y + 7., w, 17.); ui.c.rr(b, 6., Col::BLACK.a(0.58)); ui.c.text(b, &t, f, Col::WHITE, Al::C); x -= w + 5. }
        } }
        if let Some((a, l, _)) = self.kept.at.get(&f.path) { let b = r(p.x + 9., p.bottom() - 9., p.w - 18., 3.4); ui.c.rr(b, 1.7, Col::WHITE.a(0.34)); ui.c.rr(r(b.x, b.y, (b.w * a / l.max(1.)).max(4.), b.h), 1.7, th.accent) }
        if o.hover { ui.c.circle(p.cx(), p.cy(), 22., Col::BLACK.a(0.45)); ui.c.ring(p.cx(), p.cy(), 22., 1., Col::WHITE.a(0.4)); ui.c.sym_w("*play", p.cx() + 1.5, p.cy(), 19., Col::WHITE, 1.) }
        ui.c.text(r(q.x + 2., p.bottom() + 6., q.w - 4., 18.), &fit(&crate::tongue::own(&f.name), F(12.8, SEMI), q.w - 6., false), F(12.8, SEMI), Col::WHITE.a(0.94), Al::L);
        ui.c.text(r(q.x + 2., p.bottom() + 23., q.w - 4., 16.), &crate::plat::size_str(f.size), F(11.4, REG), Col::WHITE.a(0.5), Al::L);
        if o.clicked { ui.cx.send(Cmd::App("movie".into(), f.path.clone())) }
        if o.right {
            let love = self.kept.hearts.contains(&f.path);
            here(ui, vec![Item::new("Play", Cmd::App("movie".into(), f.path.clone())).i("play"), Item::new("Edit in Simple Cut", cut_it(ui.cx, &f.path)).i("scissors"), Item::new(if love { "Not a Favorite" } else { "Favorite" }, todo("video", &format!("heart:{}", f.path))).i("heart"), Item::sep(), Item::new("Show in Finder", Cmd::Finder(f.dir.clone())), Item::new("Move to Trash", Cmd::TrashFiles(vec![f.path.clone()]))])
        }
    }
    fn window(&mut self, ui: &mut Ui, k: &Kit) {
        let th = night(ui);
        ui.cx.th = th.clone();
        if self.note.1 > 0. { self.note.1 -= ui.dt; ui.m.animating = true }
        {
            let mut g = self.desk.lock().unwrap();
            if let Some(l) = g.found.take().filter(|_| !self.still) { self.l = l }
            if std::mem::take(&mut g.new) { for (p, v) in std::mem::take(&mut g.got) { self.got.insert(p, v); } }
        }
        let jobs = fetch::JOBS.lock().unwrap().clone();
        for j in &jobs { let o = j.over.lock().unwrap().take(); if let Some(o) = o {
            fetch::JOBS.lock().unwrap().retain(|x| !Arc::ptr_eq(x, j));
            match o {
                Ok(p) => { let n = p.file_stem().unwrap_or_default().to_string_lossy().into_owned(); self.say(&format!("“{n}” is here")); self.l = scan(); if j.cut { let c = cut_it(ui.cx, &p.to_string_lossy()); ui.cx.send(c) } }
                Err(e) if e.is_empty() => {}
                Err(e) => self.say(&e),
            }
        } }
        if !jobs.is_empty() { ui.m.blink = true; ui.m.pace = ui.m.pace.min(0.2) }
        // the film one was watching lights the room
        let first = self.kept.at.iter().filter(|a| self.l.iter().any(|f| f.path == *a.0)).max_by_key(|a| a.1 .2).map(|a| a.0.clone()).or_else(|| self.l.first().map(|f| f.path.clone())).unwrap_or_default();
        let pic = if first.is_empty() { None } else { self.look(&first).and_then(|g| g.2) };
        if self.aura.as_ref().is_none_or(|a| a.0 != first && pic.is_some()) {
            let mut p = match &pic { Some(p) => shrink((**p).clone(), 90), None => { let mut p = Pixmap::new(90, 56).unwrap(); for y in 0..56 { for x in 0..90 { let i = (y * 90 + x) * 4; p.data_mut()[i..i + 4].copy_from_slice(&[(40 + x) as u8, (24 + y / 2) as u8, (90 - x / 3) as u8, 255]) } } p } };
            crate::cut::look::blur(&mut p, 9.);
            for c in p.data_mut().chunks_exact_mut(4) { for v in &mut c[..3] { *v = (*v as f32 * 0.42 + 8.) as u8 } }
            self.aura = Some((if pic.is_some() { first.clone() } else { "\0".into() }, Arc::new(p)))
        }
        ui.c.rect(k.q, rgb(0x121214));
        ui.c.cover(&self.aura.as_ref().unwrap().1, k.q, 0.);
        // ---- the side
        let sw = 206f32;
        let p = r(k.q.x + 8., k.q.y + 8., sw - 8., k.q.h - 16.);
        ui.c.glass_over(&self.aura.as_ref().unwrap().1, k.q, p, 18., crate::gfx::Glass { tint: Col(24, 24, 28, 120), lens: 0.6, rim: 0.7, sat: 1.3, frost: 0.9, side: 0.4 });
        let mut y = p.y + 48.;
        for (i, (s, n, v)) in [("house", "Home", See::Home), ("film", "All Videos", See::All), ("heart", "Favorites", See::Love), ("download", "From the Web", See::Web)].into_iter().enumerate() { let on = self.see == v; if row(ui, hid("vd-s", i), r(p.x + 9., y, p.w - 18., 31.), s, th.accent, n, "", on).clicked { self.see = v } y += 32. }
        let mut dirs: Vec<(String, usize)> = vec![];
        for f in &self.l { match dirs.iter_mut().find(|d| d.0 == f.dir) { Some(d) => d.1 += 1, None => dirs.push((f.dir.clone(), 1)) } }
        dirs.sort_by_key(|d| std::cmp::Reverse(d.1));
        if dirs.len() > 1 { y += 10.; heading(ui, p.x + 18., y, 150., "Folders"); y += 22.; for (i, d) in dirs.iter().enumerate() { if y > p.bottom() - 90. { break } let n = std::path::Path::new(&d.0).file_name().map_or(d.0.clone(), |n| n.to_string_lossy().into_owned()); let on = self.see == See::Dir(d.0.clone()); if row(ui, hid("vd-d", i), r(p.x + 9., y, p.w - 18., 31.), "folder", th.accent, &n, &d.1.to_string(), on).clicked { self.see = See::Dir(d.0.clone()) } y += 32. } }
        let b = r(p.x + 12., p.bottom() - 44., p.w - 24., 32.);
        let o = ui.click(hid("vd-link", 0), b);
        ui.c.rr(b, 16., Col::WHITE.a(if o.hover { 0.20 } else { 0.12 }));
        ui.c.sym_w("link-2", b.x + 20., b.cy(), 15., Col::WHITE, 2.);
        ui.c.text(r(b.x + 36., b.y, b.w, b.h), "Add From a Link…", F(12.8, SEMI), Col::WHITE, Al::L);
        if o.clicked { self.link = Some(String::new()); self.helper = crate::plat::fetcher() }
        // ---- the films
        let v = r(k.q.x + sw + 8., k.q.y, k.q.w - sw - 8., k.q.h);
        let mut x = k.q.right() - 14. - if k.right > 0. { k.right + 4. } else { 0. };
        search(ui, &mut x, k.cy, hid("vd-find", 0), &mut self.find, 200.);
        let q = self.find.trim().to_lowercase();
        let w0 = web().map(|w| w.to_string_lossy().into_owned()).unwrap_or_default();
        let l: Vec<Film> = self.l.iter().filter(|f| if !q.is_empty() { f.name.to_lowercase().contains(&q) } else { match &self.see { See::Home | See::All => true, See::Love => self.kept.hearts.contains(&f.path), See::Web => f.dir == w0, See::Dir(d) => f.dir == *d } }).cloned().collect();
        let home = self.see == See::Home && q.is_empty();
        let id = hid("vd-page", 0);
        let tall = ui.m.anim.get(&(id ^ 1)).copied().unwrap_or(0.);
        let view = r(v.x, v.y + k.bar, v.w, v.h - k.bar);
        let off = ui.scroll_begin(id, view, tall);
        let (x, w) = (v.x + 20., v.w - 44.);
        let mut y = view.y + 4. - off;
        for (i, j) in jobs.iter().enumerate() {
            let b = r(x, y, w, 58.);
            ui.c.rr(b, 14., Col::WHITE.a(0.09));
            let d = j.done.load(Relaxed) as f32 / 10_000.;
            ui.c.sym_w("download", b.x + 26., b.cy(), 18., Col::WHITE, 2.);
            ui.c.text(r(b.x + 50., b.y + 9., b.w - 150., 18.), &fit(&crate::tongue::own(&j.name.lock().unwrap()), F(12.8, SEMI), b.w - 170., false), F(12.8, SEMI), Col::WHITE, Al::L);
            let t = r(b.x + 50., b.y + 36., b.w - 160., 5.);
            ui.c.rr(t, 2.5, Col::WHITE.a(0.18));
            ui.c.rr(r(t.x, t.y, (t.w * d).max(5.), 5.), 2.5, th.accent);
            ui.c.text(r(t.right() + 8., b.y, 44., b.h), &format!("{:.0} %", d * 100.), F(12., MED), Col::WHITE.a(0.8), Al::Rt);
            let c = R::center(b.right() - 24., b.cy(), 26., 26.);
            if ui.click(hid("vd-stop", i), c).clicked { j.stop.store(true, Relaxed) }
            ui.c.sym_w("x", c.cx(), c.cy(), 14., Col::WHITE.a(0.8), 2.4);
            y += 68.
        }
        let mut list = l;
        if home {
            let mut on: Vec<(i64, Film)> = list.iter().filter_map(|f| Some((self.kept.at.get(&f.path)?.2, f.clone()))).collect();
            on.sort_by_key(|x| -x.0);
            if let Some(f) = on.first().map(|x| x.1.clone()).or_else(|| list.first().cloned()) {
                // the big one
                let b = r(x, y, w, (w * 0.40).clamp(200., 330.));
                let o = ui.click(hid("vd-big", 0), b);
                ui.c.shadow(b, 18., 22., 8., Col::BLACK.a(0.5));
                ui.c.rr(b, 18., rgb(0x25272d));
                let g = self.look(&f.path);
                if let Some(t) = g.as_ref().and_then(|g| g.2.clone()) { ui.c.cover(&t, b, 18.) }
                ui.c.push(b, 1.);
                ui.c.rr_grad(r(b.x, b.y + b.h * 0.35, b.w, b.h * 0.65), 0., Col::BLACK.a(0.), Col::BLACK.a(0.72), false);
                ui.c.clip_window(b, 18.);
                ui.c.pop();
                let at = self.kept.at.get(&f.path).copied();
                ui.c.text(r(b.x + 24., b.bottom() - 98., w, 18.), if at.is_some() { "GO ON WATCHING" } else { "NEWEST" }, F(11.2, BOLD), Col::WHITE.a(0.75), Al::L);
                ui.c.text(r(b.x + 24., b.bottom() - 80., w - 200., 32.), &fit(&crate::tongue::own(&f.name), F(23., BOLD), w - 210., false), F(23., BOLD), Col::WHITE, Al::L);
                if let Some((a, l, _)) = at { let t = r(b.x + 24., b.bottom() - 34., (w - 48.) * 0.36, 4.); ui.c.rr(t, 2., Col::WHITE.a(0.35)); ui.c.rr(r(t.x, t.y, t.w * a / l.max(1.), 4.), 2., Col::WHITE); ui.c.text(r(t.right() + 10., t.y - 8., 120., 20.), &format!("{} left", long((l - a) as f64)), F(11.6, MED), Col::WHITE.a(0.8), Al::L); }
                let c = (b.right() - 52., b.bottom() - 52.);
                ui.c.circle(c.0, c.1, 27., Col::WHITE.a(if o.hover { 1. } else { 0.9 }));
                ui.c.sym_w("*play", c.0 + 2., c.1, 22., rgb(0x111114), 1.);
                if o.clicked { ui.cx.send(Cmd::App("movie".into(), f.path.clone())) }
                y += b.h + 26.;
                list.retain(|x| x.path != f.path)
            }
        }
        if list.is_empty() && !home { ui.c.text(r(x, y + 60., w, 24.), if self.see == See::Web { "Videos you add from a link show up here" } else { "Nothing here yet" }, F(14., MED), Col::WHITE.a(0.5), Al::C); }
        if home && self.l.is_empty() { ui.c.sym_w("film", x + w / 2., y + 90., 46., Col::WHITE.a(0.4), 1.5); ui.c.text(r(x, y + 126., w, 24.), "Put videos into your Videos folder, or add one from a link", F(14., MED), Col::WHITE.a(0.6), Al::C); }
        if !list.is_empty() { ui.c.text(r(x, y, w, 24.), &match &self.see { _ if !q.is_empty() => "Found".to_string(), See::Home => "Recently Added".into(), See::All => "All Videos".into(), See::Love => "Favorites".into(), See::Web => "From the Web".into(), See::Dir(d) => std::path::Path::new(d).file_name().map_or(d.clone(), |n| n.to_string_lossy().into_owned()) }, F(16., BOLD), Col::WHITE, Al::L); y += 34. }
        let cols = (w / 232.).floor().max(2.) as usize;
        let cw = (w - (cols - 1) as f32 * 18.) / cols as f32;
        let ch = cw * 0.5625 + 54.;
        for (i, f) in list.iter().enumerate() { let q = r(x + (i % cols) as f32 * (cw + 18.), y + (i / cols) as f32 * ch, cw, ch - 12.); if q.bottom() > view.y && q.y < view.bottom() { self.card(ui, f, q, hid("vd-card", i)) } }
        y += list.len().div_ceil(cols) as f32 * ch;
        ui.m.anim.insert(id ^ 1, y + off - view.y + 20.);
        ui.scroll_end(id, view, tall);
        if self.note.1 > 0. { let f = F(13., MED); let t = fit(&self.note.0, f, v.w - 90., false); let b = R::center(v.cx(), v.bottom() - 38., measure(&t, f) + 38., 36.); ui.c.shadow(b, 18., 14., 4., Col::BLACK.a(0.4)); ui.c.rr(b, 18., Col(48, 48, 54, 245)); ui.c.text(b, &t, f, Col::WHITE, Al::C); }
    }
}
impl Films {
    /// The buttons at the foot of the sheet. Says whether it stays.
    fn finish(&mut self, ui: &mut Ui, p: R, need: bool, good: Option<String>) -> bool {
        let yes = if need { "Get the Helper…" } else { "Add" };
        match answer(ui, p, yes, if need { true } else { good.is_some() && self.kept.may }) {
            Some(false) => { self.link = None; return false }
            Some(true) if need => { ui.cx.send(Cmd::Show(Popup::Alert("Get yt-dlp?".into(), "It comes from its makers on GitHub through winget, Microsoft's package manager, along with FFmpeg, which puts picture and sound together. By getting it you accept their licenses.".into(), "Get".into(), Box::new(Cmd::App("store".into(), format!("get:{}", fetch::HELPER)))))) }
            Some(true) => if let (Some(u), Some(to)) = (good, web()) { fetch::start(u, to, self.full, std::mem::take(&mut self.for_cut)); self.link = None; self.see = See::Web; return false },
            None => {}
        }
        true
    }
}
/// A film is watched in the dark, whatever the rest looks like.
fn night(ui: &Ui) -> crate::theme::Theme { let mut c = ui.cx.cfg.clone(); c.mode = crate::config::Mode::Dark; let mut t = crate::theme::Theme::new(&c); t.accent = ui.cx.th.accent; t }
/// Opens a video in Simple Cut, or shows where to get that.
pub fn cut_it(cx: &Cx, p: &str) -> Cmd { if cx.cfg.got.iter().any(|g| g == "cut") { Cmd::App("cut".into(), format!("file:{p}")) } else { Cmd::App("store".into(), "cut".into()) } }
impl Tool for Films {
    fn draw(&mut self, ui: &mut Ui, k: &Kit) { self.window(ui, k) }
    fn fresh(&mut self) -> bool { self.desk.lock().unwrap().new || !fetch::JOBS.lock().unwrap().is_empty() }
    fn has_sheet(&self) -> bool { self.link.is_some() }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let Some(mut u) = self.link.clone() else { return false };
        let th = night(ui);
        let old = std::mem::replace(&mut ui.cx.th, th.clone());
        let p = leaf(ui, k.q, 470., 312., "Add a Video From a Link");
        let (x, w) = (p.x + 24., p.w - 48.);
        let b = r(x, p.y + 52., w, 32.);
        ui.c.rr(b, 9., th.ctl);
        if ui.m.focus == 0 { ui.m.focus = hid("vd-url", 0) }
        ui.field(hid("vd-url", 0), b, &mut u, "https://…", F(13.4, REG), true);
        let good = fetch::link(&u);
        let direct = good.as_deref().is_some_and(|g| fetch::plain(g).is_some());
        for (i, (n, d, on)) in [("Full quality", "As sharp and smooth as it gets", self.full), ("Works everywhere", "MP4 that every program can open", !self.full)].into_iter().enumerate() {
            let q = r(x + i as f32 * (w + 10.) / 2., p.y + 98., (w - 10.) / 2., 52.);
            let o = ui.click(hid("vd-q", i), q);
            ui.c.rr(q, 11., if on { th.accent.a(0.16) } else { th.text.a(if o.hover { 0.07 } else { 0.04 }) });
            if on { ui.c.stroke(q, 11., 1.4, th.accent) }
            ui.c.text(r(q.x + 13., q.y + 9., q.w - 20., 18.), n, F(12.8, SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 13., q.y + 27., q.w - 20., 16.), d, F(10.8, REG), th.text2, Al::L);
            if o.clicked { self.full = i == 0; self.kept.everywhere = i == 1; if !self.still { save("player", &self.kept); } }
        }
        let c = r(x, p.y + 166., 18., 18.);
        let o = ui.click(hid("vd-may", 0), r(x, c.y - 6., w, 40.));
        ui.check(c.x, c.cy(), self.kept.may, o.held);
        if o.clicked { self.kept.may = !self.kept.may }
        ui.c.para(r(x + 27., c.y - 1., w - 30., 34.), "This video is mine, or its maker allows me to save it. Most sites, YouTube among them, forbid it otherwise.", F(12., REG), th.text, 16., 2, Al::L);
        let need = !direct && !self.helper;
        if need { ui.c.para(r(x, p.y + 212., w, 34.), "Links to websites need yt-dlp, a free helper that isn't part of SimpleOS. It comes through winget.", F(11.8, REG), th.text2, 15.5, 2, Al::L); }
        self.link = Some(u);
        let said = self.finish(ui, p, need, good);
        ui.cx.th = old;
        said
    }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "heart" => { if self.kept.hearts.iter().any(|h| h == v) { self.kept.hearts.retain(|h| h != v) } else { self.kept.hearts.push(v.into()) } save("player", &self.kept); }
            "link" => { self.link = Some(v.into()); self.helper = crate::plat::fetcher() }
            "cutlink" => { (self.link, self.for_cut) = (Some(String::new()), true); self.helper = crate::plat::fetcher() }
            "web" => self.see = See::Web,
            _ => {}
        }
    }
    fn bye(&mut self) { let _ = self.looked; }
    fn pretend(&mut self) {
        self.still = true;
        let n = [("A Day at the Sea", 312.), ("Harbor at Dawn", 84.), ("The Long Way Home", 5460.), ("Lighthouse", 43.), ("Evening Tides", 731.), ("Birthday 2026", 1290.), ("Skate Park", 96.), ("First Snow", 388.)];
        self.desk.lock().unwrap().found = None;
        self.l = n.iter().enumerate().map(|(i, (n, _))| Film { path: format!("/v/{i}.mp4"), name: n.to_string(), dir: ["/v/Holidays", "/v/Family", "/v/Holidays"][i % 3].into(), at: 100 - i as i64, size: 48_000_000 * (i as u64 + 2) }).collect();
        for (i, (_, s)) in n.iter().enumerate() { self.got.insert(format!("/v/{i}.mp4"), (*s, (1920, if i % 3 == 2 { 2160 } else { 1080 }), Some(Arc::new(super::cut::sea(i))))); }
        self.kept = Kept { at: [("/v/2.mp4".to_string(), (2100., 5460., 50)), ("/v/4.mp4".to_string(), (300., 731., 20))].into(), ..Default::default() }
    }
}
