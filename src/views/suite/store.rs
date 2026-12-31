//! The App Store: apps made for SimpleOS, and free ones for Windows. Everything here is free, and nothing asks for an
//! account.
use super::*;
use crate::market::{self as mk, From as Src, Item as Ware, Shelf};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

#[derive(Clone, PartialEq, Debug)]
enum At { Discover, Ours, Arcade, Shelf(Shelf), Categories, Updates, App(String), Mine }
#[derive(Clone, Copy, PartialEq, Debug)]
enum State { No, Going, Have, Newer }
enum News { Have(HashSet<String>), Newer(HashMap<String, Vec<String>>), Found(String, Vec<(String, String)>), Done(String, bool, String), Without, Facts(String, HashMap<String, String>) }
pub struct Store {
    at: At,
    back: Vec<At>,
    find: String,
    /// What was searched in the catalogue, and what it found
    more: (String, Vec<(String, String)>, bool),
    typed: std::time::Instant,
    have: HashSet<String>,
    newer: HashMap<String, Vec<String>>,
    going: HashSet<String>,
    /// Microsoft's package manager isn't on this PC
    without: bool,
    news: Arc<Mutex<Vec<News>>>,
    page: usize,
    turned: std::time::Instant,
    art: HashMap<String, Arc<Pixmap>>,
    note: (String, f32),
    begun: bool,
    still: bool,
    /// What the catalogue says about one app, by id
    facts: HashMap<String, HashMap<String, String>>,
    /// Which screenshot is first, whether the whole text is out, and which lines of the table are open
    shot: usize,
    all: bool,
    out: u8,
    /// For pictures: how far down the page is, for a few rounds
    jump: (f32, u8),
}
/// The large cards: a word above, the title, a line below, where they lead, and their two colors.
const HEROES: [(&str, &str, &str, &str, u32, u32); 6] = [
    ("MADE FOR SIMPLEOS", "Cut a Film Tonight", "Simple Cut Professional is free, and as easy or as deep as you like.", "Simple Cut Professional", 0x5a1546, 0xe0405f),
    ("BETTER TOGETHER", "Design With Everybody", "Simple Design has no limit on how many people draw at once.", "Simple Design", 0x2b1a72, 0x7a4cf0),
    ("NEW", "Hand It Over", "Simple Drop gives files to a PC nearby, or to your phone.", "Simple Drop", 0x0b3a7a, 0x27a4ee),
    ("MADE FOR SIMPLEOS", "Every Video, One Place", "Simple Player goes on where you stopped.", "Simple Player", 0x2a1466, 0x5b46e8),
    ("MADE FOR SIMPLEOS", "Your Pictures, by Day", "Photos finds them, turns them and gives them better light.", "Photos", 0x0d4a57, 0x2fb3a0),
    ("OUR FAVORITES", "Everything We Make", "More than thirty apps for SimpleOS. All free, and none asks for an account.", "ours", 0x0b2c5e, 0x1f8fe0),
];
/// The app each large card shows; the last one shows them all.
const SHOWN: [&str; 5] = ["cut", "design", "drop", "video", "photos"];
fn key_of(i: &Ware) -> String { match i.from { Src::Ours(k) | Src::Extra(k) => k.into(), Src::Win(k) => k.into() } }
impl Store {
    pub fn new(what: &str) -> Store {
        let now = std::time::Instant::now();
        let mut s = Store { at: At::Discover, back: vec![], find: String::new(), more: Default::default(), typed: now, have: HashSet::new(), newer: HashMap::new(), going: HashSet::new(), without: false, news: Default::default(), page: 0, turned: now, art: HashMap::new(), note: Default::default(), begun: false, still: false, facts: HashMap::new(), shot: 0, all: false, out: 0, jump: (0., 0) };
        if !what.is_empty() { s.open(what) }
        s
    }
    fn open(&mut self, what: &str) { if let Some(id) = what.strip_prefix("get:") { return self.get(id, false) } let to = match what { "updates" => At::Updates, "mine" => At::Mine, "arcade" => At::Arcade, "categories" => At::Categories, "discover" => At::Discover, "ours" => At::Ours, w => mk::SHELVES.iter().find(|s| s.1.eq_ignore_ascii_case(w)).map(|s| At::Shelf(s.0)).unwrap_or(At::App(w.into())) }; self.go(to) }
    fn go(&mut self, to: At) { if self.at != to { self.back.push(std::mem::replace(&mut self.at, to)); if self.back.len() > 30 { self.back.remove(0); } (self.shot, self.all, self.out) = (0, false, 0) } self.find.clear() }
    fn say(&mut self, s: &str) { self.note = (s.into(), 4.) }
    /// Lets the package manager do something, and hears about it later.
    fn work(&self, a: Vec<String>, f: impl FnOnce(Result<(bool, String), String>) -> News + Send + 'static) {
        if self.still { return }
        let n = self.news.clone();
        std::thread::spawn(move || { let r = f(crate::plat::winget(&a)); n.lock().unwrap().push(r); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
    }
    fn look(&mut self) {
        let ids: Vec<&'static str> = mk::ALL.iter().filter_map(|i| if let Src::Win(k) = i.from { Some(k) } else { None }).collect();
        let l = ids.clone();
        self.work(["list", "--source", "winget"].map(String::from).to_vec(), move |r| match r { Ok((_, t)) => News::Have(mk::table(&t, l.into_iter()).into_keys().collect()), Err(_) => News::Without });
        self.work(["upgrade", "--source", "winget"].map(String::from).to_vec(), move |r| match r { Ok((_, t)) => News::Newer(mk::table(&t, ids.into_iter())), Err(_) => News::Without })
    }
    fn hear(&mut self, ui: &mut Ui) {
        if !std::mem::replace(&mut self.begun, true) { self.look() }
        let l = std::mem::take(&mut *self.news.lock().unwrap());
        for n in l {
            match n {
                News::Have(h) => self.have = h,
                News::Newer(m) => self.newer = m,
                News::Found(q, l) => if q == self.more.0 { self.more = (q, l, false) },
                News::Without => self.without = true,
                News::Facts(id, f) => { self.facts.insert(id, f); }
                News::Done(id, ok, why) => {
                    self.going.remove(&id);
                    let n = mk::ALL.iter().find(|i| i.from == Src::Win(mk_static(&id))).map_or(id.clone(), |i| i.name.into());
                    if ok { self.say(&why.replace("{}", &n)) } else { self.say(&format!("{n}: {why}")) }
                    self.look();
                    ui.cx.send(Cmd::App("apps-again".into(), String::new()))
                }
            }
        }
        // what is typed is looked up once the fingers rest
        let q = self.find.trim().to_string();
        if q.chars().count() > 2 && q != self.more.0 && self.typed.elapsed().as_millis() > 600 && !self.without {
            self.more = (q.clone(), vec![], true);
            self.work(vec!["search".into(), "--source".into(), "winget".into(), "--count".into(), "30".into(), q.clone()], move |r| News::Found(q, r.map(|t| mk::others(&t.1)).unwrap_or_default()))
        }
    }
    fn state(&self, cx: &Cx, from: Src) -> State {
        match from {
            Src::Ours(_) => State::Have,
            Src::Extra(k) => if cx.cfg.got.iter().any(|g| g == k) { State::Have } else if self.going.contains(k) { State::Going } else { State::No },
            Src::Win(k) => self.state_of(k),
        }
    }
    fn state_of(&self, id: &str) -> State { if self.going.contains(id) { State::Going } else if self.newer.contains_key(id) { State::Newer } else if self.have.contains(id) { State::Have } else { State::No } }
    fn get(&mut self, id: &str, new: bool) {
        if !mk::good(id) || !self.going.insert(id.into()) { return }
        let (i, i2) = (id.to_string(), id.to_string());
        self.work([if new { "upgrade" } else { "install" }, "--id", &i, "-e", "--source", "winget", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"].map(String::from).to_vec(), move |r| match r {
            Ok((true, _)) => News::Done(i2, true, if new { "{} is up to date".into() } else { "{} is ready".into() }),
            Ok((false, t)) => News::Done(i2, false, reason(&t)),
            Err(e) => News::Done(i2, false, e),
        })
    }
    /// The round button behind every app.
    fn button(&mut self, ui: &mut Ui, id: u64, right: f32, cy: f32, from: Src, name: &str, by: &str, dark: bool) {
        let th = ui.cx.th.clone();
        let s = self.state(ui.cx, from);
        let t = match s { State::No => "Get", State::Have => "Open", State::Newer => "Update", State::Going => "" };
        let f = F(12.6, BOLD);
        let b = r(right - 66., cy - 13.5, 66., 27.);
        if s == State::Going {
            let c = (b.right() - 14., cy);
            ui.c.ring(c.0, c.1, 10., 2.4, th.text.a(0.14));
            let a = (self.turned.elapsed().as_secs_f32() * 300.) % 360.;
            ui.c.arc(c.0, c.1, 10., a, a + 90., 2.4, th.accent);
            ui.m.blink = true;
            ui.m.pace = ui.m.pace.min(0.03);
            return
        }
        let o = ui.click(id, b);
        let fill = if dark { Col::WHITE.a(if o.hover { 0.34 } else { 0.24 }) } else if s == State::Newer { th.accent } else { th.text.a(if o.hover { 0.12 } else { 0.07 }) };
        ui.c.rr(b, 13.5, fill);
        ui.c.text(b, t, f, if dark || s == State::Newer { Col::WHITE } else { th.accent }, Al::C);
        if !o.clicked { return }
        match (s, from) {
            (State::Have, Src::Ours(k) | Src::Extra(k)) => ui.cx.send(Cmd::Launch(k.into(), name.into())),
            (State::Have, Src::Win(_)) => match ui.cx.sys.apps.iter().find(|a| a.name.to_lowercase().starts_with(&name.to_lowercase())).map(|a| (a.key.clone(), a.path.clone())) { Some((k, p)) => ui.cx.send(Cmd::Launch(k, p)), None => self.say("It is installed. You find it among your apps.") },
            (State::Newer, Src::Win(k)) => self.get(k, true),
            (_, Src::Extra(k)) => { self.going.insert(k.into()); ui.cx.send(Cmd::App("got".into(), format!("+{k}"))) }
            (_, Src::Win(k)) => self.ask(ui, k, name, by),
            _ => {}
        }
    }
    fn ask(&mut self, ui: &mut Ui, id: &str, name: &str, by: &str) {
        if self.without { return self.say("This needs Microsoft's App Installer. You find it in the Microsoft Store.") }
        ui.cx.send(Cmd::Show(Popup::Alert(format!("Get {name}?"), format!("It comes from {by} through winget, Microsoft's package manager, which checks the file before it runs. By getting it you accept its license. Windows may ask for permission."), "Get".into(), Box::new(todo("store", &format!("get:{id}"))))))
    }

    // ------------------------------------------------------------ pictures

    /// An app's picture. Apps from elsewhere get a tile with their first letter: their logos belong to them.
    fn icon(&self, ui: &mut Ui, i: &Ware, q: R) {
        let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
        match i.from { Src::Ours(k) | Src::Extra(k) => ui.cx.icons.app(ui.c, k, i.name, "", q, 1., st, dk), Src::Win(_) => {
            // the real one, once it is on this PC
            let real = ui.cx.sys.apps.iter().find(|a| a.name.to_lowercase().starts_with(&i.name.to_lowercase()) && !a.path.is_empty()).map(|a| (a.key.clone(), a.name.clone(), a.path.clone()));
            if let Some((k, n, p)) = real { return ui.cx.icons.app(ui.c, &k, &n, &p, q, 1., st, dk) }
            letter(ui, i.name, i.hue, q)
        } }
    }
    fn picture(&mut self, ui: &mut Ui, key: &str, w: u32, h: u32, make: impl FnOnce(&mut Ui) -> Pixmap) -> Arc<Pixmap> { let k = format!("{key} {w} {h}"); if let Some(p) = self.art.get(&k) { return p.clone() } if self.art.len() > 24 { self.art.clear() } let p = Arc::new(make(ui)); self.art.insert(k, p.clone()); p }
    fn hero(&mut self, ui: &mut Ui, n: usize, q: R) -> bool {
        let (over, title, line, to, a, b) = HEROES[n];
        let o = ui.click(hid("st-hero", n), q);
        let s = ui.c.s.max(1.);
        let left = 220f32.min(q.w * 0.36);
        let pw = q.w - left;
        let _ = s;
        let p = hero_pic(n, ui);
        ui.c.shadow(q, 14., 14., 4., Col::BLACK.a(if o.hover { 0.26 } else { 0.14 }));
        ui.c.push(q, 1.);
        ui.c.rr_grad(r(q.x, q.y, left + 14., q.h), 14., rgb(a).mix(Col::BLACK, 0.12), rgb(a).mix(rgb(b), 0.22).mix(Col::BLACK, 0.25), true);
        if let Some(p) = &p { let v = r(q.x + left, q.y, pw, q.h); ui.c.push(v, 1.); ui.c.cover(p, v, 0.); ui.c.pop() } else { ui.c.rr_grad(r(q.x + left, q.y, pw, q.h), 0., rgb(a).mix(rgb(b), 0.25), rgb(b), true) }
        ui.c.clip_window(q, 14.);
        ui.c.pop();
        let x = q.x + 26.;
        let w = left - 42.;
        ui.c.text(r(x, q.y + 44., w + 10., 18.), over, F(11.4, SEMI), Col::WHITE.a(0.88), Al::L);
        ui.c.para(r(x, q.y + 70., w + 8., 90.), title, F(24., MED), Col::WHITE, 29., 4, Al::L);
        let l = wrap(line, F(12.6, MED), w + 6., 5).len() as f32;
        ui.c.para(r(x, q.bottom() - 26. - l * 17., w + 8., 90.), line, F(12.6, MED), Col::WHITE.a(0.92), 17., 5, Al::L);
        if o.clicked { self.open(to) }
        o.hover
    }
    fn small(&mut self, ui: &mut Ui, n: usize, q: R, over: &str, title: &str, line: &str) -> bool {
        let th = ui.cx.th.clone();
        let o = ui.click(hid("st-small", n), q);
        ui.c.rr(q, 14., th.text.a(if o.hover { 0.06 } else { 0.035 }));
        let d = (q.h - 44.).min(q.w * 0.40);
        let w = q.w - d - 60.;
        ui.c.text(r(q.x + 26., q.y + 24., w + 10., 16.), over, F(10.8, SEMI), th.text2, Al::L);
        let t = wrap(title, F(22., MED), w, 3).len() as f32;
        ui.c.para(r(q.x + 26., q.y + 43., w + 4., 80.), title, F(22., MED), th.text, 27., 3, Al::L);
        ui.c.para(r(q.x + 26., q.y + 43. + t * 27. + 9., w, 60.), line, F(12.6, REG), th.text2, 17., 4, Al::L);
        let s = ui.c.s.max(1.);
        let px = (d * s) as u32;
        let p = self.picture(ui, &format!("round{n}"), px, px, |ui| round_art(ui, n, px));
        ui.c.image(&p, r(q.right() - d - 20., q.cy() - d / 2., d, d), 1.);
        o.clicked
    }
    /// Apps in columns, as wide as there is room.
    fn list(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, l: &[Ware], view: R, key: &str) -> f32 {
        let th = ui.cx.th.clone();
        let cols = (w / 300.).floor().clamp(1., 4.) as usize;
        let cw = (w - (cols - 1) as f32 * 26.) / cols as f32;
        for (n, i) in l.iter().enumerate() {
            let q = r(x + (n % cols) as f32 * (cw + 26.), y + (n / cols) as f32 * 72., cw, 72.);
            if q.bottom() < view.y || q.y > view.bottom() { continue }
            if n >= cols { ui.c.rect(r(q.x + 66., q.y, q.w - 66., 0.7), th.sep) }
            let k = hid(key, n) ^ hid(i.name, 0);
            let o = ui.click(k, r(q.x, q.y + 4., q.w - 74., q.h - 8.));
            self.icon(ui, i, r(q.x, q.cy() - 26., 52., 52.));
            ui.c.text(r(q.x + 66., q.cy() - 19., q.w - 146., 19.), &fit(i.name, F(13.8, SEMI), q.w - 148., false), F(13.8, SEMI), if o.hover { th.accent } else { th.text }, Al::L);
            ui.c.para(r(q.x + 66., q.cy() + 1., q.w - 146., 15.), i.what, F(11.8, REG), th.text2, 14.5, 2, Al::L);
            self.button(ui, k ^ 0x5, q.right(), q.cy(), i.from, i.name, i.by, false);
            if o.clicked { self.go(At::App(i.name.into())) }
        }
        l.len().div_ceil(cols) as f32 * 72.
    }
    fn heading(&self, ui: &mut Ui, x: f32, y: &mut f32, w: f32, t: &str) { let th = ui.cx.th.clone(); ui.c.rect(r(x, *y, w, 0.7), th.sep); ui.c.text(r(x, *y + 12., w, 26.), t, F(17., BOLD), th.text, Al::L); *y += 44. }

    // ------------------------------------------------------------ pages

    fn side(&mut self, ui: &mut Ui, k: &Kit) -> f32 {
        let th = ui.cx.th.clone();
        let sw = 212f32;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let b = r(p.x + 9., p.y + 50. - if p.y > k.q.y { 4. } else { 0. }, p.w - 18., 29.);
        ui.c.rr(b, if th.liquid { 14.5 } else { th.ctl_r.min(7.) }, th.text.a(0.06));
        ui.c.stroke(b, if th.liquid { 14.5 } else { th.ctl_r.min(7.) }, 0.7, th.text.a(0.10));
        ui.c.sym_w("search", b.x + 16., b.cy(), 13.5, th.text2, 2.2);
        let mut s = std::mem::take(&mut self.find);
        if ui.field(hid("st-find", 0), r(b.x + 22., b.y, b.w - 30., b.h), &mut s, "Search", F(13., REG), true).0 { self.typed = std::time::Instant::now() }
        self.find = s;
        let n = self.newer.len() + (ui.cx.sys.update.state == UpState::Available) as usize;
        let rows = [(At::Discover, "Discover", "star"), (At::Ours, "Made for SimpleOS", "sparkles"), (At::Arcade, "Arcade", "gamepad-2"), (At::Shelf(Shelf::Create), "Create", "paintbrush"), (At::Shelf(Shelf::Work), "Work", "send"), (At::Shelf(Shelf::Play), "Play", "rocket"), (At::Shelf(Shelf::Develop), "Develop", "wrench"), (At::Categories, "Categories", "layout-grid"), (At::Updates, "Updates", "download")];
        let mut y = b.bottom() + 17.;
        for (i, (at, name, s)) in rows.into_iter().enumerate() {
            let q = r(p.x + 9., y, p.w - 18., 36.);
            y += 38.;
            let on = self.at == at && self.find.is_empty();
            if row(ui, hid("st-row", i), q, s, th.accent, name, &if i == 8 && n > 0 { n.to_string() } else { String::new() }, on).clicked { self.go(at) }
        }
        // who is here
        let q = r(p.x + 9., p.bottom() - 58., p.w - 18., 48.);
        let o = ui.click(hid("st-me", 0), q);
        if o.hover || self.at == At::Mine { ui.c.rr(q, 10., th.text.a(0.05)) }
        let name = if ui.cx.cfg.user_name.is_empty() { ui.cx.sys.host.user.clone() } else { ui.cx.cfg.user_name.clone() };
        let c = (q.x + 25., q.cy());
        ui.c.push(R::center(c.0, c.1, 38., 38.), 1.);
        ui.c.rr_grad(R::center(c.0, c.1, 36., 36.), 18., rgb(0xffb340), rgb(0xe07b00), true);
        ui.c.pop();
        ui.c.text(R::center(c.0, c.1, 36., 36.), &name.chars().next().unwrap_or('?').to_uppercase().to_string(), F(16., SEMI), Col::WHITE, Al::C);
        if n > 0 { ui.c.circle(c.0 + 14., c.1 - 13., 8.5, rgb(0xff453a)); ui.c.text(R::center(c.0 + 14., c.1 - 13., 17., 17.), &n.to_string(), F(10.4, SEMI), Col::WHITE, Al::C); }
        ui.c.text(r(q.x + 53., q.y, q.w - 58., q.h), &fit(&name, F(13.2, SEMI), q.w - 60., false), F(13.2, SEMI), th.text, Al::L);
        if o.clicked { self.go(At::Mine) }
        sw
    }
    fn window(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        self.hear(ui);
        // one of ours is there at once
        if self.going.iter().any(|g| ui.cx.cfg.got.contains(g)) { let l = ui.cx.cfg.got.clone(); self.going.retain(|g| !l.contains(g)) }
        let sw = self.side(ui, k);
        let v = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let at = if self.find.trim().is_empty() { format!("{:?}", self.at) } else { "find".into() };
        let id = hid("st-page", 0) ^ hid(&at, 1);
        let tall = ui.m.anim.get(&(id ^ 1)).copied().unwrap_or(0.);
        if self.jump.1 > 0 { self.jump.1 -= 1; ui.m.scroll.insert(id, (self.jump.0, self.jump.0, 0.)); }
        let off = ui.scroll_begin(id, v, tall);
        let (x, w) = (v.x + 38., v.w - 76.);
        let mut y = v.y + 60. - off;
        let deep = !self.back.is_empty() && self.at == At::Mine && self.find.is_empty();
        if deep {
            let b = r(x - 6., y - 34., 74., 28.);
            let o = ui.click(hid("st-back", 0), b);
            ui.c.sym_w("chevron-left", b.x + 9., b.cy(), 16., th.accent, 2.4);
            ui.c.text(r(b.x + 18., b.y, 60., b.h), "Back", F(13.4, MED), th.accent.a(if o.hover { 0.7 } else { 1. }), Al::L);
            if o.clicked || ui.key(Key::Esc) { if let Some(a) = self.back.pop() { self.at = a } }
        }
        let title = |ui: &mut Ui, y: &mut f32, t: &str| { ui.c.text(r(x, *y, w, 40.), t, F(30., BOLD), ui.cx.th.text, Al::L); *y += 50. };
        if !self.find.trim().is_empty() { self.found(ui, x, w, &mut y, v) } else {
            match self.at.clone() {
                At::Discover => { title(ui, &mut y, "Discover"); self.discover(ui, x, w, &mut y, v) }
                At::Ours => {
                    title(ui, &mut y, "Made for SimpleOS");
                    ui.c.text(r(x, y - 12., w, 20.), "Our own apps. They are free, look like the rest of your PC, and keep what is yours on it.", F(13.6, REG), th.text2, Al::L);
                    y += 22.;
                    for (n, s) in mk::SHELVES.iter().enumerate() {
                        let l: Vec<Ware> = mk::ALL.iter().filter(|i| i.shelf == s.0 && !matches!(i.from, Src::Win(_))).copied().collect();
                        if l.is_empty() { continue }
                        self.heading(ui, x, &mut y, w, s.1);
                        y += self.list(ui, x, y, w, &l, v, ["st-o0", "st-o1", "st-o2", "st-o3", "st-o4"][n]) + 18.
                    }
                }
                At::Arcade => { title(ui, &mut y, "Arcade"); self.arcade(ui, x, w, &mut y, v) }
                At::Shelf(s) => {
                    let d = mk::SHELVES.iter().find(|k| k.0 == s).unwrap();
                    title(ui, &mut y, d.1);
                    ui.c.text(r(x, y - 12., w, 20.), d.3, F(13.6, REG), th.text2, Al::L);
                    y += 20.;
                    let (a, b): (Vec<Ware>, Vec<Ware>) = mk::ALL.iter().filter(|i| i.shelf == s).partition(|i| !matches!(i.from, Src::Win(_)));
                    if s == Shelf::Develop { self.kit(ui, x, w, &mut y) }
                    if !a.is_empty() { self.heading(ui, x, &mut y, w, "Made for SimpleOS"); y += self.list(ui, x, y, w, &a, v, "st-a") + 18. }
                    self.heading(ui, x, &mut y, w, "For Windows");
                    y += self.list(ui, x, y, w, &b, v, "st-b")
                }
                At::Categories => { title(ui, &mut y, "Categories"); self.categories(ui, x, w, &mut y) }
                At::Updates => { title(ui, &mut y, "Updates"); self.updates(ui, x, w, &mut y) }
                At::App(n) => match mk::ALL.iter().find(|i| i.name == n || key_of(i) == n).copied() { Some(i) => self.app_page(ui, x, w, &mut y, &i, v), None => self.at = At::Discover },
                At::Mine => {
                    title(ui, &mut y, "Your Apps");
                    let l: Vec<Ware> = mk::ALL.iter().filter(|i| match i.from { Src::Ours(_) => false, f => self.state(ui.cx, f) != State::No }).copied().collect();
                    if l.is_empty() { ui.c.text(r(x, y, w, 24.), "What you get here shows up on this page.", F(13.4, REG), th.text2, Al::L); y += 40. } else { y += self.list(ui, x, y, w, &l, v, "st-m") + 20. }
                    if ui.button(hid("st-acc", 0), r(x, y + 6., 150., 28.), "Simple Account…", false) { ui.cx.send(Cmd::Settings("Simple Account".into())) }
                    y += 44.
                }
            }
        }
        ui.m.anim.insert(id ^ 1, y + off - v.y + 34.);
        ui.scroll_end(id, v, tall);
        if self.find.trim().is_empty() { if let At::App(n) = self.at.clone() { if let Some(i) = mk::ALL.iter().find(|i| i.name == n || key_of(i) == n).copied() { self.page_head(ui, v, off, &i) } } }
        if self.note.1 > 0. {
            self.note.1 -= ui.dt;
            ui.m.animating = true;
            let f = F(13., MED);
            let t = fit(&self.note.0, f, v.w - 100., false);
            let b = R::center(v.cx(), v.bottom() - 40., measure(&t, f) + 38., 36.);
            ui.c.shadow(b, 18., 14., 4., Col::BLACK.a(0.35));
            ui.c.rr(b, 18., Col(34, 34, 38, 240));
            ui.c.text(b, &t, f, Col::WHITE, Al::C);
        }
        if !self.going.is_empty() || self.more.2 { ui.m.blink = true; ui.m.pace = ui.m.pace.min(0.1) }
    }
    fn discover(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32, v: R) {
        let th = ui.cx.th.clone();
        let h = (w * 0.386).clamp(230., 380.);
        // the next one looks in from the right
        let step = w + 20.;
        let hot = r(v.x, *y, v.w, h).has(ui.i.mouse) && ui.i.inside;
        if hot || self.still { self.turned = std::time::Instant::now() } else if self.turned.elapsed().as_secs() > 8 { self.page = (self.page + 1) % HEROES.len(); self.turned = std::time::Instant::now() }
        let at = ui.anim(hid("st-turn", 0), self.page as f32, 9.);
        ui.m.blink = true;
        for n in 0..HEROES.len() { let q = r(x + (n as f32 - at) * step, *y, w, h); if q.right() > v.x && q.x < v.right() { self.hero(ui, n, q); } }
        if hot { for (d, s) in [(-1i32, "chevron-left"), (1, "chevron-right")] {
            let to = self.page as i32 + d;
            if to < 0 || to >= HEROES.len() as i32 { continue }
            let b = R::center(if d < 0 { x + 4. } else { x + w - 4. }, *y + h / 2., 34., 34.);
            let o = ui.click(hid("st-arrow", (d + 1) as usize), b);
            ui.c.shadow(b, 17., 8., 2., Col::BLACK.a(0.3));
            ui.c.circle(b.cx(), b.cy(), 17., if th.dark { rgb(0x3a3a3f) } else { Col::WHITE });
            ui.c.sym_w(s, b.cx(), b.cy(), 16., th.text.a(if o.hover { 1. } else { 0.7 }), 2.4);
            if o.clicked { self.page = to as usize }
        } }
        *y += h + 26.;
        // ours come first, and all of them are one click away
        let ours: Vec<Ware> = ["cut", "design", "drop", "video", "photos", "paint", "isender", "notes", "shortcuts", "mail", "music", "games"].iter().filter_map(|k| mk::ALL.iter().find(|i| matches!(i.from, Src::Ours(x) | Src::Extra(x) if x == *k)).copied()).collect();
        let top = *y;
        self.heading(ui, x, y, w, "Made for SimpleOS");
        let b = r(x + w - 70., top + 12., 70., 26.);
        let o = ui.click(hid("st-ours", 0), b);
        ui.c.text(b, "See All", F(13.4, MED), th.accent.a(if o.hover { 0.7 } else { 1. }), Al::Rt);
        if o.clicked { self.go(At::Ours) }
        *y += self.list(ui, x, *y, w, &ours, v, "st-1") + 24.;
        let cw = (w - 20.) / 2.;
        let ch = (cw * 0.52).clamp(168., 230.);
        if self.small(ui, 1, r(x, *y, cw, ch), "GET STARTED", "New to SimpleOS?", "The apps that belong on every PC.") { self.go(At::Ours) }
        if self.small(ui, 0, r(x + cw + 20., *y, cw, ch), "TRY SOMETHING NEW", "Free Games for Everybody", "Races, railways and ice. Nothing to pay, ever.") { self.go(At::Arcade) }
        *y += ch + 30.;
        let l: Vec<Ware> = ["VLC", "Firefox", "Obsidian", "Blender", "LibreOffice", "Everything", "Signal", "Krita", "Steam"].iter().filter_map(|n| mk::ALL.iter().find(|i| i.name == *n).copied()).collect();
        self.heading(ui, x, y, w, "Free Apps for Windows");
        *y += self.list(ui, x, *y, w, &l, v, "st-2")
    }
    fn arcade(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32, v: R) {
        let h = (w * 0.27).clamp(170., 260.);
        let q = r(x, *y, w, h);
        let s = ui.c.s.max(1.);
        let (pw, ph) = ((w * s) as u32, (h * s) as u32);
        let p = self.picture(ui, "arcade", pw, ph, |_| arcade_art(pw, ph));
        ui.c.image_rr(&p, q, 14., 1.);
        ui.c.text(r(q.x + 28., q.y + 30., w, 18.), "NO ADS, NO COINS", F(11.4, SEMI), Col::WHITE.a(0.9), Al::L);
        ui.c.text(r(q.x + 28., q.y + 50., w, 36.), "Just Play", F(28., BOLD), Col::WHITE, Al::L);
        *y += h + 28.;
        let l: Vec<Ware> = mk::ALL.iter().filter(|i| ["Games", "SuperTuxKart", "SuperTux", "OpenTTD", "0 A.D.", "ScummVM", "RetroArch", "Steam", "Epic Games", "GOG Galaxy", "Roblox", "Prism Launcher"].contains(&i.name)).copied().collect();
        self.heading(ui, x, y, w, "Games and Where to Find Them");
        *y += self.list(ui, x, *y, w, &l, v, "st-g")
    }
    /// For people who make apps themselves.
    fn kit(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32) {
        let th = ui.cx.th.clone();
        let cw = (w - 40.) / 3.;
        for (i, (s, t, d)) in [("package", "Make an App", "How apps for SimpleOS are built, step by step"), ("folder-open", "Add From a File…", "An .sse app somebody gave you"), ("palette", "Theme Maker", "Every color, corner and glass")].into_iter().enumerate() {
            let c = r(x + i as f32 * (cw + 20.), *y, cw, 96.);
            let o = ui.click(hid("st-kit", i), c);
            ui.c.rr(c, 14., th.text.a(if o.hover { 0.07 } else { 0.035 }));
            ui.c.sym_w(s, c.x + 28., c.y + 28., 20., th.accent, 1.9);
            ui.c.text(r(c.x + 17., c.y + 44., cw - 24., 20.), t, F(13.6, SEMI), th.text, Al::L);
            ui.c.text(r(c.x + 17., c.y + 63., cw - 26., 18.), &fit(d, F(11.6, REG), cw - 30., false), F(11.6, REG), th.text2, Al::L);
            if o.clicked { ui.cx.send(match i { 0 => Cmd::Docs("apps".into()), 1 => Cmd::App("suite-pick".into(), "store\nApps for SimpleOS\n*.sse".into()), _ => Cmd::Maker(String::new()) }) }
        }
        *y += 122.
    }
    fn categories(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32) {
        let cols = if w > 760. { 3 } else { 2 };
        let cw = (w - (cols - 1) as f32 * 18.) / cols as f32;
        let l: Vec<(&str, &str, u32, u32, At)> = mk::SHELVES.iter().zip([(0xff6a5e, 0xd92d6c), (0x3aa0ff, 0x1f5fe0), (0x8f6bff, 0x5a35d6), (0x34c6a5, 0x12857a), (0xffa733, 0xe86a12)]).map(|(s, c)| (s.1, s.2, c.0, c.1, At::Shelf(s.0))).chain([("Arcade", "gamepad-2", 0xff5fa2, 0xa52be0, At::Arcade)]).collect();
        for (i, (n, s, a, b, to)) in l.into_iter().enumerate() {
            let q = r(x + (i % cols) as f32 * (cw + 18.), *y + (i / cols) as f32 * 132., cw, 114.);
            let o = ui.click(hid("st-cat", i), q);
            ui.c.shadow(q, 14., 9., 3., Col::BLACK.a(if o.hover { 0.26 } else { 0.12 }));
            ui.c.push(q, 1.);
            ui.c.rr_grad(q, 14., rgb(a), rgb(b), true);
            ui.c.sym_w(s, q.right() - 30., q.bottom() - 26., 104., Col::WHITE.a(0.20), 1.5);
            ui.c.clip_window(q, 14.);
            ui.c.pop();
            ui.c.text(r(q.x + 18., q.y + 14., cw, 26.), n, F(18., BOLD), Col::WHITE, Al::L);
            let c = match &to { At::Shelf(s) => mk::ALL.iter().filter(|i| i.shelf == *s).count(), _ => 12 };
            ui.c.text(r(q.x + 18., q.y + 38., cw, 20.), &format!("{c} apps"), F(12.2, MED), Col::WHITE.a(0.8), Al::L);
            if o.clicked { self.go(to) }
        }
        *y += 6f32.div_euclid(cols as f32) * 132.
    }
    fn updates(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32) {
        let th = ui.cx.th.clone();
        let up = ui.cx.sys.update.clone();
        let l: Vec<(Ware, Vec<String>)> = mk::ALL.iter().filter_map(|i| Some((*i, self.newer.get(&key_of(i))?.clone()))).collect();
        if l.len() > 1 && ui.button(hid("st-all", 0), r(x + w - 104., *y - 40., 104., 28.), "Update All", true) { for i in &l { self.get(&key_of(&i.0), true) } }
        if up.state == UpState::Available {
            let q = r(x, *y, w, 72.);
            ui.c.rr(q, 14., th.text.a(0.035));
            ui.cx.icons.app(ui.c, "about", "SimpleOS", "", r(q.x + 14., q.y + 10., 52., 52.), 1., ui.cx.cfg.icon_style, th.dark);
            ui.c.text(r(q.x + 80., q.y + 16., w, 20.), &format!("SimpleOS {}", crate::update::pretty(&up.version)), F(14., SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 80., q.y + 36., w, 18.), "Finder, Settings and all core apps come with it", F(12., REG), th.text2, Al::L);
            if ui.button(hid("st-os", 0), r(q.right() - 96., q.cy() - 13.5, 80., 27.), "Show", true) { ui.cx.send(Cmd::Settings("Software Update".into())) }
            *y += 92.
        }
        if self.without { ui.c.para(r(x, *y, w, 60.), "Apps for Windows come through winget, Microsoft's package manager. It isn't on this PC. It is part of “App Installer” in the Microsoft Store.", F(13., REG), th.text2, 18., 3, Al::L); if ui.button(hid("st-ms", 0), r(x, *y + 48., 190., 28.), "Open Microsoft Store…", false) { ui.cx.send(Cmd::Uri("ms-windows-store://pdp/?productid=9NBLGGH4NNS1".into())) } *y += 90.; return }
        if l.is_empty() && up.state != UpState::Available {
            ui.c.sym_w("circle-check", x + w / 2., *y + 90., 44., th.text.a(0.25), 1.6);
            ui.c.text(r(x, *y + 122., w, 24.), "Everything is up to date", F(16., SEMI), th.text, Al::C);
            *y += 180.;
            return
        }
        for (i, (a, n)) in l.iter().enumerate() {
            let q = r(x, *y, w, 72.);
            if i > 0 { ui.c.rect(r(q.x + 66., q.y, q.w - 66., 0.7), th.sep) }
            self.icon(ui, a, r(q.x, q.y + 10., 52., 52.));
            ui.c.text(r(q.x + 66., q.y + 17., w, 20.), a.name, F(14., SEMI), th.text, Al::L);
            let s = match &n[..] { [a, b, ..] => format!("Version {b}, you have {a}"), _ => "A newer version is there".into() };
            ui.c.text(r(q.x + 66., q.y + 37., w, 18.), &s, F(12., REG), th.text2, Al::L);
            self.button(ui, hid("st-up", i), q.right(), q.cy(), a.from, a.name, a.by, false);
            *y += 72.
        }
    }
    fn found(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32, v: R) {
        let th = ui.cx.th.clone();
        let q = self.find.trim().to_string();
        ui.c.text(r(x, *y, w, 40.), &fit(&format!("Results for “{q}”"), F(26., BOLD), w, false), F(26., BOLD), th.text, Al::L);
        *y += 50.;
        let l = mk::find(&q);
        if !l.is_empty() { *y += self.list(ui, x, *y, w, &l, v, "st-f") + 18. }
        self.heading(ui, x, y, w, "More From Microsoft's Catalogue");
        if self.more.2 || self.more.0 != q && q.chars().count() > 2 && !self.without { ui.c.text(r(x, *y, w, 22.), "Looking…", F(13., REG), th.text2, Al::L); *y += 30.; return }
        let l = self.more.1.clone();
        if l.is_empty() { ui.c.text(r(x, *y, w, 22.), "Nothing else has that name.", F(13., REG), th.text2, Al::L); *y += 30.; return }
        for (i, (n, id)) in l.iter().enumerate() {
            let b = r(x, *y, w, 52.);
            *y += 52.;
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            letter(ui, n, 0x7d8594, r(b.x, b.y + 8., 36., 36.));
            ui.c.text(r(b.x + 50., b.y + 8., w - 150., 18.), &fit(n, F(13.2, SEMI), w - 160., false), F(13.2, SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 50., b.y + 26., w - 150., 16.), &fit(id, F(11.4, REG), w - 160., true), F(11.4, REG), th.text2, Al::L);
            let s = self.state_of(id);
            if s == State::Going { ui.c.text(r(b.x, b.y, b.w, b.h), "Getting…", F(12.4, MED), th.text2, Al::Rt); continue }
            let k = r(b.right() - 66., b.cy() - 13.5, 66., 27.);
            let o = ui.click(hid("st-mo", i), k);
            ui.c.rr(k, 13.5, th.text.a(if o.hover { 0.12 } else { 0.07 }));
            ui.c.text(k, if s == State::Have { "There" } else { "Get" }, F(12.6, BOLD), th.accent, Al::C);
            if o.clicked && s == State::No { let by = id.split('.').next().unwrap_or("its maker").to_string(); self.ask(ui, id, n, &by) }
        }
    }
}
include!("store/page.rs");
/// The id as the shelves have it.
fn mk_static(id: &str) -> &'static str { mk::ALL.iter().find_map(|i| if let Src::Win(k) = i.from { (k == id).then_some(k) } else { None }).unwrap_or("") }
/// Why the package manager gave up, in words that help.
fn reason(t: &str) -> String {
    let l = t.to_lowercase();
    for (k, s) in [("0x8a150019", "It needs an administrator"), ("1602", "It was stopped"), ("0x800704c7", "It was stopped"), ("0x8a150011", "The file wasn't what its makers published, so it wasn't run"), ("hash", "The file wasn't what its makers published, so it wasn't run"), ("0x80072ee7", "There is no internet"), ("0x8a15002b", "There is nothing newer"), ("already installed", "It is there already")] { if l.contains(k) { return s.into() } }
    "It didn't work this time. Its installer may still be open".into()
}
fn letter(ui: &mut Ui, name: &str, hue: u32, q: R) {
    let k = q.w * 0.225;
    let c = rgb(hue);
    ui.c.shadow(q.inset(q.w * 0.04), k, q.w * 0.06, q.w * 0.02, Col::BLACK.a(0.25));
    let t = q.inset(q.w * 0.045);
    ui.c.rr_grad(t, k, c.mix(Col::WHITE, 0.30), c.mix(Col::BLACK, 0.10), false);
    ui.c.stroke(t.inset(0.5), k - 0.5, 0.8, Col::WHITE.a(0.25));
    ui.c.text(t, &name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string(), F(q.w * 0.46, BOLD), Col::WHITE, Al::C);
}
/// An app as it looks with something in it, drawn by itself. `acts` say what it should show.
fn look_at(ui: &mut Ui, a: &'static App, w: u32, h: u32, acts: &str) -> Pixmap {
    let k = w as f32 / a.size.0;
    let mut c = Canvas::new(w, h, k);
    let (i, mut m) = (Input { focused: true, ..Default::default() }, Mem::default());
    let (th, cmds) = (ui.cx.th.clone(), ui.cx.cmds.len());
    let mut t = (a.make)(ui.cx, "");
    t.pretend();
    for k in acts.split('|').filter(|k| !k.is_empty()) { t.act(ui.cx, k) }
    for _ in 0..3 {
        c.clear();
        let bd = ui.bd.clone();
        let mut u = Ui::new(&mut c, &i, &mut m, ui.cx, 0.2, bd);
        let q = r(0., 0., a.size.0, a.size.1);
        u.c.rect(q, if th.gate() { th.pane } else { th.win });
        let (left, right) = u.button_room(true);
        t.draw(&mut u, &Kit { q, cy: 26.5, bar: 52., left: if left > 0. { left + 8. } else { 0. }, right });
        u.buttons(q, if right > 0. { 16. } else { 26.5 }, true, true);
        u.cx.th = th.clone()
    }
    // it is only looked at: nothing it wanted happens
    ui.cx.cmds.truncate(cmds);
    c.px
}
/// One app's tile as a picture of its own, to be turned and laid anywhere.
fn tile(ui: &mut Ui, key: &str, px: u32) -> Pixmap { let mut c = Canvas::new(px, px, 1.); ui.cx.icons.app(&mut c, key, key, "", r(px as f32 * 0.02, px as f32 * 0.02, px as f32 * 0.96, px as f32 * 0.96), 1., crate::config::IconStyle::Default, false); c.px }
fn back(w: u32, h: u32, a: Col, b: Col, glow: (f32, f32, Col)) -> Pixmap {
    let mut p = Pixmap::new(w.max(1), h.max(1)).unwrap();
    crate::cut::look::rows(p.data_mut(), w as usize, |y, l| for (x, c) in l.chunks_exact_mut(4).enumerate() {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let k = (u * 0.6 + v * 0.5).clamp(0., 1.);
        let d = (((u - glow.0) * w as f32 / h as f32).hypot(v - glow.1) / 0.95).clamp(0., 1.);
        let g = (1. - d).powi(2) * 0.9;
        // a little noise, so that no bands show
        let n = (((x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177) >> 24) as f32 / 255. - 0.5;
        let m = a.mix(b, k).mix(glow.2, g);
        c.copy_from_slice(&[(m.0 as f32 + n * 5.).clamp(0., 255.) as u8, (m.1 as f32 + n * 5.).clamp(0., 255.) as u8, (m.2 as f32 + n * 5.).clamp(0., 255.) as u8, 255])
    });
    p
}
fn lay(o: &mut Pixmap, p: &Pixmap, x: f32, y: f32, size: f32, turn: f32, shade: f32) {
    let k = size / p.width() as f32;
    let t = |dx: f32, dy: f32| tiny_skia::Transform::from_translate(-(p.width() as f32) / 2., -(p.height() as f32) / 2.).post_scale(k, k).post_rotate(turn).post_translate(x + dx, y + dy);
    let q = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
    if shade > 0. {
        let mut s = p.clone();
        for c in s.data_mut().chunks_exact_mut(4) { c[0] = 0; c[1] = 0; c[2] = 0; c[3] = (c[3] as f32 * 0.55 * shade) as u8 }
        // its shadow, soft and a little lower
        let pad = (size * 0.4) as u32;
        let mut b = Pixmap::new(size as u32 + 2 * pad, size as u32 + 2 * pad).unwrap();
        let c = b.width() as f32 / 2.;
        b.draw_pixmap(0, 0, s.as_ref(), &q, tiny_skia::Transform::from_translate(-(p.width() as f32) / 2., -(p.height() as f32) / 2.).post_scale(k, k).post_rotate(turn).post_translate(c, c), None);
        crate::cut::look::blur(&mut b, size * 0.07);
        o.draw_pixmap((x - c) as i32, (y - c + size * 0.10) as i32, b.as_ref(), &Default::default(), Default::default(), None)
    }
    o.draw_pixmap(0, 0, p.as_ref(), &q, t(0., 0.), None)
}
static HERO: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/store");
/// The large pictures are painted beforehand (`preview heroes`), because painting all of them takes half a second.
/// They are unpacked beside the window, which opens in the meantime.
fn hero_pic(n: usize, ui: &mut Ui) -> Option<Arc<Pixmap>> {
    static HAVE: Mutex<Option<Vec<Option<Arc<Pixmap>>>>> = Mutex::new(None);
    let mut h = HAVE.lock().unwrap();
    let l = h.get_or_insert_with(|| {
        for n in 0..HEROES.len() {
            std::thread::spawn(move || {
                let p = HERO.get_file(format!("hero{n}.jpg")).and_then(|f| unpack(f.contents())).map(Arc::new);
                if let Some(l) = HAVE.lock().unwrap().as_mut() { l[n] = p }
                if let Some(w) = crate::views::terminal::WAKE.get() { w() }
            });
        }
        vec![None; HEROES.len()]
    });
    if l[n].is_none() { ui.m.blink = true; ui.m.pace = ui.m.pace.min(0.03) }
    l[n].clone()
}
fn unpack(b: &[u8]) -> Option<Pixmap> {
    let i = image::load_from_memory(b).ok()?.to_rgba8();
    Pixmap::from_vec(i.as_raw().clone(), tiny_skia::IntSize::from_wh(i.width(), i.height())?)
}
/// Paints them, for `preview heroes`.
pub fn hero_art(ui: &mut Ui, n: usize, w: u32, h: u32) -> Pixmap {
    let (fw, fh) = (w as f32, h as f32);
    let (_, _, _, _, a, b) = HEROES[n];
    let mut o = back(w, h, rgb(a).mix(rgb(b), 0.25), rgb(b), [(0.62, 0.35, rgb(0xffa24c)), (0.5, 0.3, rgb(0xff6ac8)), (0.7, 0.2, rgb(0x5ff0e0)), (0.4, 0.3, rgb(0xff7ad0)), (0.7, 0.3, rgb(0xd8f07a)), (0.7, 0.2, rgb(0x5ff0e0))][n]);
    match n {
        0..=4 => {
            // the app itself, leaning, with its picture before it
            let app = app(SHOWN[n]).unwrap();
            let pw = 1100u32.min(w * 2);
            let shot = look_at(ui, app, pw, (pw as f32 * app.size.1 / app.size.0) as u32, "");
            let mut c = Canvas::new(shot.width(), shot.height(), 1.);
            c.image_rr(&Arc::new(shot), r(0., 0., c.px.width() as f32, c.px.height() as f32), 26., 1.);
            lay(&mut o, &c.px, fw * 0.60, fh * 0.66, fw * (0.98 * (app.size.0 / app.size.1 / 1.55).min(1.)), if n % 2 == 0 { -7. } else { 6. }, 1.);
            let t = tile(ui, app.key, 256);
            lay(&mut o, &t, fw * 0.17, fh * 0.34, fh * 0.40, if n % 2 == 0 { -10. } else { 9. }, 1.)
        }
        _ => {
            // a floor of tiles
            let keys = ["notes", "photos", "music", "cut", "calendar", "design", "maps", "weather", "games", "isender", "mail", "paint", "press", "clock", "reader", "voice", "calc", "camera"];
            let s = fh * 0.36;
            let (sn, cs) = (-14f32).to_radians().sin_cos();
            for (i, k) in (0..5 * 7).map(|i| (i, keys[(i * 7 + i / 7 * 4) % keys.len()])) {
                let (cx, cy) = (((i % 7) as f32 - 3.) * s * 1.2, ((i / 7) as f32 - 2.) * s * 1.2);
                let (x, y) = (fw / 2. + cx * cs - cy * sn, fh / 2. + cx * sn + cy * cs);
                if x < -s || x > fw + s || y < -s || y > fh + s { continue }
                let t = tile(ui, k, 256);
                lay(&mut o, &t, x, y, s, -14., 0.8)
            }
        }
    }
    o
}
fn round(p: Pixmap) -> Pixmap { let (w, h) = (p.width() as f32, p.height() as f32); let mut c = Canvas::new(p.width(), p.height(), 1.); c.image_rr(&Arc::new(p), r(0., 0., w, h), w / 2., 1.); c.clip_window(r(0., 0., w, h), w / 2.); c.px }
fn round_art(ui: &mut Ui, n: usize, px: u32) -> Pixmap {
    let f = px as f32;
    let mut o = if n == 0 { back(px, px, rgb(0xff4f7a), rgb(0x7a2cf0), (0.3, 0.2, rgb(0xffb04c))) } else { back(px, px, rgb(0xf6b48a), rgb(0xc44fc0), (0.8, 0.9, rgb(0xff5f7a))) };
    let l: &[(&str, f32, f32, f32, f32)] = if n == 0 { &[("games", 0.5, 0.52, 0.52, -9.), ("calc", 0.12, 0.30, 0.34, 14.), ("clock", 0.90, 0.72, 0.36, 12.)] } else { &[("weather", 0.20, 0.64, 0.40, -16.), ("music", 0.42, 0.36, 0.42, -8.), ("notes", 0.66, 0.46, 0.44, 7.), ("photos", 0.92, 0.32, 0.38, 18.)] };
    for (k, x, y, s, t) in l { let i = tile(ui, k, 256); lay(&mut o, &i, x * f, y * f, s * f, *t, 1.) }
    round(o)
}
/// Falling blocks and stars in evening light.
fn arcade_art(w: u32, h: u32) -> Pixmap {
    let (fw, fh) = (w as f32, h as f32);
    let mut o = back(w, h, rgb(0x2a1a6e), rgb(0xc0307f), (0.78, 0.25, rgb(0xff9a4c)));
    let mut c = Canvas::new(w, h, 1.);
    let u = fh / 9.;
    let mut n = 7u32;
    for i in 0..46 {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let (gx, gy) = ((n >> 16) % ((fw / u) as u32).max(1), (n >> 8) % 9);
        if (gx as f32) * u < fw * 0.34 { continue }
        let q = r(gx as f32 * u + 1.5, gy as f32 * u + 1.5, u - 3., u - 3.);
        let k = [0xff5f6d, 0xffc04c, 0x4cd8a0, 0x4cb4ff, 0xb07cff][i % 5];
        c.shadow(q, u * 0.2, u * 0.16, u * 0.06, Col::BLACK.a(0.4));
        c.rr_grad(q, u * 0.2, rgb(k).mix(Col::WHITE, 0.25), rgb(k).mix(Col::BLACK, 0.12), false);
        c.stroke(q.inset(1.), u * 0.18, u * 0.03, Col::WHITE.a(0.45))
    }
    o.draw_pixmap(0, 0, c.px.as_ref(), &Default::default(), Default::default(), None);
    o
}
impl Tool for Store {
    fn draw(&mut self, ui: &mut Ui, k: &Kit) { self.window(ui, k) }
    fn fresh(&mut self) -> bool { !self.news.lock().unwrap().is_empty() }
    fn act(&mut self, cx: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "get" => self.get(v, false),
            "remove" => if mk::good(v) && self.going.insert(v.into()) { let i = v.to_string(); self.work(["uninstall", "--id", v, "-e", "--source", "winget", "--silent", "--disable-interactivity"].map(String::from).to_vec(), move |r| match r { Ok((true, _)) => News::Done(i, true, "{} is gone".into()), Ok((false, t)) => News::Done(i, false, reason(&t)), Err(e) => News::Done(i, false, e) }) },
            "file" => cx.send(Cmd::App("sse-add".into(), v.into())),
            "hero" => self.page = v.parse().unwrap_or(0),
            "find" => self.find = v.into(),
            "down" => self.jump = (v.parse().unwrap_or(0.), 4),
            _ => self.open(what),
        }
    }
    fn pretend(&mut self) { self.still = true; self.begun = true; self.have = ["Mozilla.Firefox", "VideoLAN.VLC"].map(String::from).into(); self.newer = [("VideoLAN.VLC".to_string(), vec!["3.0.20".to_string(), "3.0.21".to_string()])].into() }
}
