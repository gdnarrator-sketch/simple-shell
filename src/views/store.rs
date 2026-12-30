//! The Theme Store: themes, wallpapers and moving wallpapers, ours and other people's. What others share shows up
//! once somebody of the team has looked at it. Looking around and getting things takes no account.
use super::settings::gallery::{mini_theme, pic};
use super::window;
use crate::custom::{self, Custom};
use crate::gfx::*;
use crate::live;
use crate::looks::Look;
use crate::sender::engine::{Do, Engine, Phase, View};
use crate::sender::shop::{Offer, Sort};
use crate::sender::town::Role;
use crate::sys::*;
use crate::theme::*;
use crate::ui::*;
use crate::wallpaper;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SIDE: f32 = 216.;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Sort(Sort),
    Oled,
    Mine,
    /// What the team has yet to look at
    Waiting,
    Share,
}
/// Something on a card.
#[derive(Clone)]
enum Card {
    Theme(String, Arc<Custom>),
    /// A whole look of ours
    Look(Look),
    Scene(&'static wallpaper::Pic),
    Live(usize),
    Offer(Arc<Offer>),
}
/// What a worker has got ready.
enum Ready {
    /// Put it on: a theme's name, a wallpaper, or a moving one
    Theme(String),
    Wall(String),
    Film(String),
    /// Ready to share: a small picture, and the file as it leaves this computer
    Pack(String, PathBuf, usize),
    No(String),
}
#[derive(Default)]
struct Parcel {
    sort: Sort,
    name: String,
    about: String,
    by: String,
    oled: bool,
    mine: bool,
    /// Which theme, or the file that was picked
    what: Option<String>,
    pic: Option<(String, Arc<Pixmap>)>,
    file: Option<(PathBuf, usize)>,
}
pub struct Store {
    e: Arc<Engine>,
    page: Page,
    find: String,
    card: Option<Card>,
    parcel: Parcel,
    said: Option<(String, f32)>,
    out: Arc<Mutex<Option<Ready>>>,
    busy: bool,
    /// Put on as soon as it is here
    use_it: Option<String>,
    examples: Option<Vec<(String, Arc<Custom>)>>,
}
impl Drop for Store {
    fn drop(&mut self) {
        self.e.send(Do::Shop(false))
    }
}
fn size(n: usize) -> String {
    crate::plat::size_str(n as u64)
}
/// A picture small enough to travel in the description.
fn small(p: &Pixmap) -> Option<(String, Arc<Pixmap>)> {
    use base64::Engine as _;
    let mut c = Canvas::new(480, 300, 1.);
    c.cover(p, r(0., 0., 480., 300.), 0.);
    let b = [82, 72, 62, 50, 38, 25].into_iter().filter_map(|q| crate::pictures::to_jpeg(&c.px, q).ok()).find(|b| b.len() < 29_000)?;
    Some((base64::engine::general_purpose::STANDARD.encode(b), Arc::new(c.px)))
}
impl Store {
    pub const SIZE: (f32, f32) = (1020., 680.);
    pub fn new(e: Arc<Engine>, what: &str) -> Store {
        e.send(Do::Shop(true));
        let mut s = Store { e, page: Page::Sort(Sort::Theme), find: String::new(), card: None, parcel: Parcel { ..Default::default() }, said: None, out: Default::default(), busy: false, use_it: None, examples: None };
        s.go(what);
        s
    }
    pub fn go(&mut self, what: &str) {
        self.page = match what {
            "wallpapers" => Page::Sort(Sort::Wallpaper),
            "live" => Page::Sort(Sort::Live),
            "oled" => Page::Oled,
            "mine" => Page::Mine,
            "waiting" => Page::Waiting,
            "share" => Page::Share,
            _ => return,
        };
        self.card = None
    }
    /// A file was picked for sharing.
    pub fn picked(&mut self, file: &str) {
        let (f, sort) = (PathBuf::from(file), self.parcel.sort);
        let name = f.file_stem().map_or(String::new(), |s| s.to_string_lossy().chars().take(40).collect());
        if self.parcel.name.is_empty() {
            self.parcel.name = name
        }
        self.parcel.what = Some(file.into());
        self.work(move || {
            let go = || -> Result<Ready, String> {
                let to = crate::config::dir().join("store");
                let _ = std::fs::create_dir_all(&to);
                if sort == Sort::Wallpaper {
                    // written again by us: without the place, the day and the camera
                    let k = crate::pictures::wall_in(&f)?;
                    let p = crate::pictures::wall(&k, false).ok_or("The picture couldn't be saved.")?;
                    let b = std::fs::read(&p).map_err(|e| e.to_string())?;
                    let (s, _) = decode(&b, 1200).as_ref().and_then(small).ok_or("The picture couldn't be opened.")?;
                    return Ok(Ready::Pack(s, p, b.len()));
                }
                let mut b = std::fs::read(&f).map_err(|_| "The file couldn't be read.")?;
                if !Sort::Live.fits(&b) {
                    return Err("Use an MP4 video.".into());
                }
                if b.len() > Sort::Live.most() {
                    return Err(format!("That video has {}. Up to 24 MB fit, which is about half a minute in Full HD.", size(b.len())));
                }
                let p = crate::plat::frame(&f)?;
                crate::film::plain(&mut b);
                let t = to.join("sharing.mp4");
                std::fs::write(&t, &b).map_err(|e| e.to_string())?;
                let (s, _) = small(&p).ok_or("The video couldn't be opened.")?;
                Ok(Ready::Pack(s, t, b.len()))
            };
            go().unwrap_or_else(Ready::No)
        })
    }
    fn work(&mut self, f: impl FnOnce() -> Ready + Send + 'static) {
        let o = self.out.clone();
        self.busy = true;
        std::thread::spawn(move || *o.lock().unwrap() = Some(f()));
    }
    fn say(&mut self, s: &str) {
        self.said = Some((s.into(), 5.))
    }
    pub fn busy(&self) -> bool {
        self.busy || self.said.is_some()
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let e = self.e.clone();
        let g = e.view.lock().unwrap();
        let v: &View = &g;
        self.settle(ui, v);
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let s = window::sidebar(ui, q, SIDE);
        self.side(ui, q, s, v);
        let fl = if th.sidebar == Sidebar::Floating { 8. } else { 0. };
        let c = r(q.x + SIDE + fl, q.y, q.w - SIDE - fl, q.h);
        match self.card.clone() {
            Some(x) => self.detail(ui, c, v, x),
            None if self.page == Page::Share => self.share(ui, c, v),
            None => self.shelf(ui, c, v),
        }
        if self.busy {
            ui.m.animating = true
        }
        if let Some((t, left)) = &mut self.said {
            *left -= ui.dt;
            ui.m.animating = true;
            let a = left.clamp(0., 0.4) / 0.4;
            let l = wrap(t, F(12.5, SEMI), 420., 4);
            let tw = l.iter().map(|x| measure(x, F(12.5, SEMI))).fold(0., f32::max);
            let b = R::center(c.cx(), q.bottom() - 26. - l.len() as f32 * 9., tw + 36., l.len() as f32 * 18. + 16.);
            ui.c.push(b.inset(-20.), a);
            ui.c.shadow(b, 17., 18., 5., Col::BLACK.a(0.3));
            ui.c.rr(b, 17., if th.dark { rgb(0x4a4a4e) } else { rgb(0x2c2c2e) });
            for (i, x) in l.iter().enumerate() {
                ui.c.text(r(b.x, b.y + 8. + i as f32 * 18., b.w, 18.), x, F(12.5, SEMI), Col::WHITE, Al::C);
            }
            ui.c.pop();
            if *left <= 0. {
                self.said = None
            }
        }
        let (_, rr) = ui.button_room(true);
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.key(Key::Cmd('w')) {
            return 1;
        }
        if ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, 52.).has(ui.i.mouse) {
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    /// Takes over what the worker and the engine have finished.
    fn settle(&mut self, ui: &mut Ui, v: &View) {
        if !v.shop.note.is_empty() {
            let t = v.shop.note.clone();
            self.say(&t);
            self.e.send(Do::ShopSeen);
            if t.starts_with("Shared") {
                self.parcel = Parcel { by: std::mem::take(&mut self.parcel.by), sort: self.parcel.sort, ..Default::default() };
                self.page = Page::Mine
            }
        }
        if let Some((o, p)) = self.use_it.as_ref().and_then(|k| Some((v.shop.all.iter().find(|o| o.sha == *k)?.clone(), v.shop.here.get(k)?.clone()))) {
            self.use_it = None;
            self.put_on(o, p)
        }
        let r = self.out.lock().unwrap().take();
        let Some(x) = r else { return };
        self.busy = false;
        let c = &mut ui.cx.cfg;
        match x {
            Ready::Theme(s) => {
                ui.cx.send(Cmd::ThemeOn(s));
                self.say("It's on. You find it again in Settings > Themes")
            }
            Ready::Wall(k) => {
                c.live = None;
                c.set_wall(Some(k));
                self.say("It's your wallpaper now")
            }
            Ready::Film(k) => {
                if c.lite {
                    self.say("It's in Settings > Wallpaper. Lite mode keeps wallpapers still")
                } else {
                    c.live = Some(k);
                    self.say("It's your wallpaper now")
                }
            }
            Ready::Pack(s, f, n) => {
                use base64::Engine as _;
                let p = base64::engine::general_purpose::STANDARD.decode(&s).ok().and_then(|b| decode(&b, 600)).map(Arc::new);
                self.parcel.pic = p.map(|p| (s, p));
                self.parcel.file = Some((f, n))
            }
            Ready::No(t) => {
                self.parcel.what = None;
                self.say(&t)
            }
        }
    }
    fn put_on(&mut self, o: Offer, p: PathBuf) {
        self.work(move || {
            let go = || -> Result<Ready, String> {
                let b = std::fs::read(&p).map_err(|_| "The file is gone. Please get it again.")?;
                Ok(match o.sort {
                    Sort::Theme => {
                        let mut t = Custom::open(&b)?;
                        t.name = o.name.clone();
                        // the same theme twice stays one theme
                        let n = custom::all().into_iter().find(|x| x.1.text() == t.text()).map(|x| x.0);
                        Ready::Theme(match n { Some(n) => n, None => custom::save("", &t).map_err(|e| e.to_string())? })
                    }
                    Sort::Wallpaper => Ready::Wall(crate::pictures::wall_of(&b)?),
                    Sort::Live => Ready::Film(crate::film::add(&p, &o.name)?),
                })
            };
            go().unwrap_or_else(Ready::No)
        })
    }
    fn side(&mut self, ui: &mut Ui, q: R, s: R, v: &View) {
        let th = ui.cx.th.clone();
        if ui.button_room(true).0 == 0. {
            ui.c.text(r(s.x + 16., q.y, 150., 52.), "Theme Store", F(15., BOLD), th.text, Al::L);
        }
        let f = r(s.x + 12., q.y + 52., s.w - 24., 28.);
        ui.c.rr(f, th.side_search_r.min(14.), th.ctl);
        ui.c.sym_w("search", f.x + 14., f.cy(), 13., th.text2, 2.2);
        ui.field(hid("st-f", 0), r(f.x + 24., f.y, f.w - 28., f.h), &mut self.find, "Search", F(12.8, REG), true);
        let me = v.town.role(&v.me.key) >= Role::Team && v.phase == Phase::Ready;
        let wait = v.shop.all.iter().filter(|o| self.fine(v, o).is_none()).count();
        let mut l = vec![(Page::Sort(Sort::Theme), "palette", "Themes"), (Page::Sort(Sort::Wallpaper), "image", "Wallpapers")];
        if !crate::plat::mac() {
            l.extend([(Page::Sort(Sort::Live), "film", "Live Wallpapers"), (Page::Oled, "moon-star", "For OLED Screens")])
        }
        if v.phase == Phase::Ready {
            l.push((Page::Mine, "user", "Shared by You"))
        }
        if me {
            l.push((Page::Waiting, "shield-check", "Waiting for the Team"))
        }
        let mut y = f.bottom() + 12.;
        for (p, sym, name) in l {
            if p == Page::Mine {
                ui.c.text(r(s.x + 20., y + 8., s.w - 40., 18.), "You", F(11., SEMI), th.text2, Al::L);
                y += 28.
            }
            let b = r(s.x + 10., y, s.w - 20., 32.);
            let on = self.page == p;
            let resp = ui.click(hid(name, 1101), b);
            if on || resp.hover {
                ui.c.rr(b, th.side_sel_r.max(4.), if on { th.accent.a(if ui.i.focused { 1. } else { 0.5 }) } else { th.text.a(0.06) })
            }
            let c = if on { Col::WHITE } else { th.text };
            ui.c.sym_w(sym, b.x + 18., b.cy(), 15.5, if on { c } else { th.accent }, 2.);
            ui.c.text(r(b.x + 36., b.y, b.w - 60., b.h), name, F(13., if on { SEMI } else { REG }), c, Al::L);
            if p == Page::Waiting && wait > 0 {
                ui.c.text(r(b.right() - 40., b.y, 30., b.h), &wait.to_string(), F(12., SEMI), if on { c } else { th.text2 }, Al::Rt);
            }
            if resp.clicked {
                (self.page, self.card) = (p, None);
                ui.m.scroll.remove(&hid("st-sc", 0));
            }
            y += 34.
        }
        if ui.button(hid("st-sh", 0), r(s.x + 14., s.bottom() - 46., s.w - 28., 32.), "Share Something", self.page != Page::Share) {
            (self.page, self.card) = (Page::Share, None)
        }
    }
    fn fine(&self, v: &View, o: &Offer) -> Option<bool> {
        v.shop.fine(&o.sha, |k| v.town.role(k) >= Role::Team)
    }
    fn cards(&mut self, v: &View) -> (Vec<Card>, Vec<Card>) {
        let has = |t: &str| self.find.trim().is_empty() || t.to_lowercase().contains(&self.find.trim().to_lowercase());
        let (mut ours, mut l) = (vec![], vec![]);
        let page = self.page;
        match page {
            Page::Sort(Sort::Theme) => {
                let ex = self.examples.get_or_insert_with(|| custom::examples().into_iter().map(|(s, t)| (s, Arc::new(t))).collect());
                ours.extend(Look::ALL.iter().filter(|l| !l.built_in() && has(&format!("{} {}", l.name(), l.blurb()))).map(|l| Card::Look(*l)));
                ours.extend(ex.iter().filter(|(_, t)| has(&t.name)).map(|(s, t)| Card::Theme(s.clone(), t.clone())))
            }
            Page::Sort(Sort::Wallpaper) => ours.extend(wallpaper::LAND.iter().map(|x| &x.0).chain(wallpaper::DRAWN.iter().map(|x| &x.0)).filter(|p| has(p.name)).map(Card::Scene)),
            Page::Sort(Sort::Live) => ours.extend((0..live::ALL.len()).rev().filter(|i| has(live::ALL[*i].0)).map(Card::Live)),
            Page::Oled => ours.extend(live::OLED.into_iter().filter(|i| has(live::ALL[*i].0)).map(Card::Live)),
            _ => {}
        }
        for o in &v.shop.all {
            let ok = self.fine(v, o);
            let show = match page {
                Page::Sort(s) => ok == Some(true) && o.sort == s,
                Page::Oled => ok == Some(true) && o.oled && o.sort != Sort::Theme,
                Page::Mine => o.from == v.me.key,
                Page::Waiting => ok.is_none(),
                Page::Share => false,
            };
            let mac = crate::plat::mac() && o.sort == Sort::Live;
            if show && !mac && has(&format!("{} {} {}", o.name, o.by, o.about)) && !v.blocked.contains(&o.from) && !v.town.banned(&o.from) {
                l.push(Card::Offer(Arc::new(o.clone())))
            }
        }
        (ours, l)
    }
    /// The picture of an offer, unpacked once.
    fn photo(ui: &mut Ui, o: &Offer) -> Option<Arc<Pixmap>> {
        use base64::Engine as _;
        let k = format!("store-{}", o.sha);
        if let Some(p) = ui.cx.walls.get(&k) {
            return Some(p.clone());
        }
        let p = Arc::new(base64::engine::general_purpose::STANDARD.decode(&o.pic).ok().and_then(|b| decode(&b, 600)).or_else(|| Pixmap::new(1, 1))?);
        ui.cx.walls.insert(k, p.clone());
        Some(p)
    }
    fn face(&self, ui: &mut Ui, x: &Card, b: R, rad: f32) {
        let th = ui.cx.th.clone();
        match x {
            Card::Theme(s, t) => mini_theme(ui, t, s, th.dark, b),
            Card::Look(l) => super::setup::mini(ui, *l, th.dark, b),
            Card::Scene(p) => {
                let p = if b.w > 320. {
                    let k = format!("store-big-{}-{}", p.id, th.dark);
                    match ui.cx.walls.get(&k) {
                        Some(p) => p.clone(),
                        None => {
                            let p = Arc::new(wallpaper::draw(p.id, th.dark, 1000, 600));
                            ui.cx.walls.insert(k, p.clone());
                            p
                        }
                    }
                } else {
                    pic(ui.cx, p.id, th.dark)
                };
                ui.c.cover(&p, b, rad)
            }
            Card::Live(i) => {
                let big = b.w > 320.;
                let k = format!("live-{i}{}", if big { "-big" } else { "" });
                let p = match ui.cx.walls.get(&k) {
                    Some(p) => p.clone(),
                    None => {
                        let (w, h) = if big { (800, 480) } else { (288, 180) };
                        let p = Arc::new(live::still(*i, 21., w, h));
                        ui.cx.walls.insert(k, p.clone());
                        p
                    }
                };
                ui.c.cover(&p, b, rad)
            }
            Card::Offer(o) => {
                ui.c.rr(b, rad, th.text.a(0.07));
                if let Some(p) = Store::photo(ui, o) {
                    ui.c.cover(&p, b, rad)
                }
            }
        }
        if matches!(x, Card::Live(_)) || matches!(x, Card::Offer(o) if o.sort == Sort::Live) {
            let (x, y) = (b.x + 14., b.bottom() - 14.);
            ui.c.circle(x, y, 8., Col::BLACK.a(0.35));
            ui.c.sym_w("play", x + 0.6, y, 8.5, Col::WHITE, 2.6)
        }
        ui.c.stroke(b, rad, 0.5, Col::BLACK.a(0.14))
    }
    fn words(x: &Card) -> (String, String) {
        match x {
            Card::Theme(_, t) => (t.name.clone(), "SimpleOS".into()),
            Card::Look(l) => (l.name().into(), "SimpleOS".into()),
            Card::Scene(p) => (p.name.into(), "SimpleOS".into()),
            Card::Live(i) => (live::ALL[*i].0.into(), "SimpleOS".into()),
            Card::Offer(o) => (o.name.clone(), if o.by.is_empty() { "Somebody".into() } else { o.by.clone() }),
        }
    }
    fn shelf(&mut self, ui: &mut Ui, c: R, v: &View) {
        let th = ui.cx.th.clone();
        let (title, sub) = match self.page {
            Page::Sort(Sort::Theme) => ("Themes", "Whole looks for your desktop. They are settings and pictures only, so none can run anything"),
            Page::Sort(Sort::Wallpaper) => ("Wallpapers", "Ours change with light and dark mode"),
            Page::Sort(Sort::Live) => ("Live Wallpapers", "They stop by themselves while an app covers the screen"),
            Page::Oled => ("For OLED Screens", "Mostly black, where these screens switch their pixels off"),
            Page::Mine => ("Shared by You", "Everybody sees it once the team has looked at it"),
            Page::Waiting => ("Waiting for the Team", "One person's yes is enough. Look at the file first"),
            Page::Share => return,
        };
        let (ours, l) = self.cards(v);
        let a = r(c.x, c.y + 52., c.w, c.h - 52.);
        let pad = 28.;
        let gap = 18.;
        let cols = (((c.w - 2. * pad + gap) / (220. + gap)).floor()).max(2.);
        let w = (c.w - 2. * pad - (cols - 1.) * gap) / cols;
        let hh = (w * 0.62).round();
        let rows = |n: usize| (n as f32 / cols).ceil() * (hh + 56.);
        let both = !ours.is_empty();
        let tot = 74. + rows(l.len()) + if both { 34. + rows(ours.len()) + if l.is_empty() { 0. } else { 34. } } else { 0. } + if l.is_empty() { 120. } else { 0. } + 20.;
        let id = hid("st-sc", 0);
        let off = ui.scroll_begin(id, a, tot);
        let mut y = a.y - off;
        ui.c.text(r(a.x + pad, y, a.w - 2. * pad, 34.), title, F(26., BOLD), th.text, Al::L);
        ui.c.text(r(a.x + pad, y + 36., a.w - 2. * pad, 20.), sub, F(13., REG), th.text2, Al::L);
        y += 74.;
        let mut open = None;
        let groups = if both { vec![("From the Community", &l), ("From SimpleOS", &ours)] } else { vec![("", &l)] };
        for (n, list) in groups {
            if !n.is_empty() && !(list.is_empty() && n == "From the Community") {
                ui.c.text(r(a.x + pad, y, a.w, 22.), n, F(15., SEMI), th.text, Al::L);
                y += 34.
            }
            if list.is_empty() {
                let (t, s) = match self.page {
                    _ if !self.find.trim().is_empty() => ("Nothing by that name", "Try another word"),
                    Page::Mine => ("You haven't shared anything yet", "Your own themes and wallpapers can go here, for free"),
                    Page::Waiting => ("All caught up", "Whatever people share next shows up here"),
                    _ => ("Nothing here from other people yet", "Be the first: press Share Something"),
                };
                let b = r(a.x + pad, y, a.w - 2. * pad, 100.);
                ui.c.rr(b, 12., th.text.a(0.035));
                ui.c.text(r(b.x, b.y + 28., b.w, 22.), t, F(14., SEMI), th.text, Al::C);
                ui.c.text(r(b.x, b.y + 50., b.w, 20.), s, F(12.5, REG), th.text2, Al::C);
                y += 120.;
                continue;
            }
            for (i, x) in list.iter().enumerate() {
                let b = r(a.x + pad + (i as f32 % cols) * (w + gap), y + (i as f32 / cols).floor() * (hh + 56.), w, hh);
                if b.bottom() + 50. < a.y || b.y > a.bottom() {
                    continue;
                }
                let (name, by) = Store::words(x);
                let resp = ui.click(hid(&format!("{name}{by}{n}"), 1102 + i), r(b.x, b.y, b.w, b.h + 42.));
                let z = ui.anim(hid(&format!("{name}{by}{n}"), 1103 + i), resp.hover as u8 as f32, 14.);
                if z > 0.01 {
                    ui.c.shadow(b, 9., 18. * z, 7. * z, Col::BLACK.a(0.26 * z))
                }
                self.face(ui, x, r(b.x, b.y - 2. * z, b.w, b.h), 9.);
                ui.c.text(r(b.x + 2., b.bottom() + 6., b.w - 4., 18.), &name, F(13., SEMI), th.text, Al::L);
                let state = match x {
                    Card::Offer(o) if self.page == Page::Mine => match self.fine(v, o) { Some(true) => "In the store".to_string(), Some(false) => "Not accepted".into(), None => "Waiting for the team".into() },
                    Card::Offer(o) if self.page == Page::Waiting => format!("{}, {}", o.sort.name(), size(o.size)),
                    _ => format!("By {by}"),
                };
                ui.c.text(r(b.x + 2., b.bottom() + 24., b.w - 4., 16.), &state, F(11.5, REG), th.text2, Al::L);
                if resp.clicked {
                    open = Some(x.clone())
                }
            }
            y += rows(list.len())
        }
        ui.scroll_end(id, a, tot);
        if open.is_some() {
            self.card = open
        }
    }
    fn detail(&mut self, ui: &mut Ui, c: R, v: &View, x: Card) {
        let th = ui.cx.th.clone();
        if ui.tool(hid("st-back", 0), r(c.x + 20., c.y + 12., 28., 28.), "chevron-left", false, false).clicked || ui.key(Key::Esc) {
            self.card = None;
            return;
        }
        let pw = (c.w - 72.).min((c.h - 250.) / 0.6);
        let b = r(c.cx() - pw / 2., c.y + 58., pw, pw * 0.6);
        ui.c.shadow(b, 14., 34., 14., Col::BLACK.a(0.28));
        self.face(ui, &x, b, 14.);
        let (name, by) = Store::words(&x);
        let y = b.bottom() + 24.;
        ui.c.text(r(b.x, y, b.w - 260., 30.), &name, F(22., BOLD), th.text, Al::L);
        let (sub, about) = match &x {
            Card::Offer(o) => (format!("By {by}   ·   {}", size(o.size)), o.about.clone()),
            Card::Look(l) => (format!("By {by}   ·   {}", l.blurb()), format!("{}. It gets updates only now and then.", l.traits())),
            Card::Theme(_, t) => (format!("By {by}   ·   From {}", t.base().name()), t.about.clone()),
            Card::Scene(_) => (format!("By {by}"), "One picture for light and one for dark mode.".into()),
            Card::Live(i) => (format!("By {by}   ·   Drawn live by your graphics card"), format!("{}.", live::ALL[*i].1)),
        };
        ui.c.text(r(b.x, y + 31., b.w - 260., 18.), &sub, F(12.5, REG), th.text2, Al::L);
        ui.c.para(r(b.x, y + 60., b.w - 40., 19.), &about, F(13.5, REG), th.text, 19., 4, Al::L);
        let b1 = r(b.right() - 120., y + 4., 120., 32.);
        let b2 = r(b1.x - 128., b1.y, 120., 32.);
        let o = match x {
            Card::Look(l) => {
                let (here, on) = (ui.cx.cfg.looks.contains(&l), ui.cx.cfg.look == l && ui.cx.cfg.custom.is_empty());
                if ui.button(hid("st-use", 0), b1, if on { "In Use" } else if here { "Use" } else { "Get" }, !on) && !on {
                    if here {
                        custom::leave(&mut ui.cx.cfg);
                        ui.cx.cfg.look = l;
                        self.say("It's on. Settings > Themes brings macOS 27 back")
                    } else {
                        ui.cx.cfg.take_look(l);
                        self.say("It's yours. Press Use to put it on")
                    }
                }
                return;
            }
            Card::Theme(s, _) => {
                let on = ui.cx.cfg.custom == s;
                if ui.button(hid("st-use", 0), b1, if on { "In Use" } else { "Use" }, !on) && !on {
                    ui.cx.send(Cmd::ThemeOn(s));
                    self.say("It's on. You find it again in Settings > Themes")
                }
                return;
            }
            Card::Scene(p) => {
                if ui.button(hid("st-use", 0), b1, "Use", true) {
                    let c = &mut ui.cx.cfg;
                    c.live = None;
                    c.set_wall((p.id != c.look.scene()).then(|| format!("scene:{}", p.id)));
                    self.say("It's your wallpaper now")
                }
                return;
            }
            Card::Live(i) => {
                let on = ui.cx.cfg.live.as_deref() == Some(live::ALL[i].0);
                if ui.button(hid("st-use", 0), b1, if on { "In Use" } else { "Use" }, !on) && !on {
                    if ui.cx.cfg.lite {
                        self.say("Lite mode keeps wallpapers still. Turn it off in Settings > Performance")
                    } else {
                        ui.cx.cfg.live = Some(live::ALL[i].0.into());
                        self.say("It's your wallpaper now")
                    }
                }
                return;
            }
            Card::Offer(o) => o,
        };
        let fine = self.fine(v, &o);
        let team = v.phase == Phase::Ready && v.town.role(&v.me.key) >= Role::Team;
        let mine = v.phase == Phase::Ready && o.from == v.me.key;
        let here = v.shop.here.contains_key(&o.sha);
        match &v.shop.coming {
            Some(k) if k.offer.sha == o.sha => {
                let p = k.got.len() as f32 / o.pieces().max(1) as f32;
                let t = r(b1.x, b1.cy() - 3., b1.w, 6.);
                ui.c.rr(t, 3., th.text.a(0.12));
                ui.c.rr(r(t.x, t.y, (t.w * p).max(6.), t.h), 3., th.accent);
                if ui.button(hid("st-stop", 0), b2, "Stop", false) {
                    self.use_it = None;
                    self.e.send(Do::ShopStop)
                }
                ui.m.animating = true
            }
            _ if self.busy => {
                ui.c.text(b1, "One moment…", F(13., REG), th.text2, Al::C);
            }
            _ if fine == Some(true) || team => {
                if ui.button(hid("st-get", 0), b1, if here { "Use" } else if fine == Some(true) { "Get" } else { "Look at It" }, true) {
                    if here {
                        self.use_it = Some(o.sha.clone());
                        ui.m.animating = true
                    } else {
                        // the team looks first; everybody else wants it on
                        if fine == Some(true) {
                            self.use_it = Some(o.sha.clone())
                        }
                        self.e.send(Do::ShopGet(Box::new((*o).clone())))
                    }
                }
            }
            _ => {
                ui.c.text(r(b1.x - 80., b1.y, 200., b1.h), if fine.is_some() { "Not accepted" } else { "Waiting for the team" }, F(13., SEMI), th.text2, Al::Rt);
            }
        }
        // ---- its maker may take it back, the team decides
        let foot = c.bottom() - 48.;
        let mut x = b.right();
        let mut small = |ui: &mut Ui, id: &str, t: &str, on: bool| {
            let w = measure(t, F(13., REG)) + 30.;
            x -= w + 8.;
            ui.button(hid(id, 0), r(x + 8., foot, w, 28.), t, on)
        };
        if team {
            if fine != Some(true) && here && small(ui, "st-yes", "Let It In", true) {
                self.e.send(Do::ShopSay(o.sha.clone(), true));
                self.say("Everybody can get it now")
            }
            if fine != Some(false) && small(ui, "st-no", if fine.is_some() { "Take It Out" } else { "Keep It Out" }, false) {
                self.e.send(Do::ShopSay(o.sha.clone(), false));
                self.card = None
            }
            if fine.is_none() {
                ui.c.text(r(b.x, foot, 420., 28.), if here { "It's on this computer now. Press Use to try it on, then decide." } else { "Look at the file before you let it in." }, F(12., REG), th.text2, Al::L);
            }
        }
        if mine && small(ui, "st-gone", "Take It Back", false) {
            self.e.send(Do::ShopTake(o.sha.clone()));
            self.card = None
        }
    }
    fn share(&mut self, ui: &mut Ui, c: R, v: &View) {
        let th = ui.cx.th.clone();
        let x = c.x + 36.;
        let w = c.w - 72.;
        ui.c.text(r(x, c.y + 52., w, 34.), "Share Something", F(26., BOLD), th.text, Al::L);
        ui.c.para(r(x, c.y + 90., w, 18.), "It's free for everybody, and shows up once somebody of the team has looked at it. Photos and videos lose where and when they were taken.", F(13., REG), th.text2, 18., 2, Al::L);
        if v.phase != Phase::Ready {
            ui.c.sym_w("user", c.cx(), c.cy() - 46., 44., th.text3, 1.5);
            ui.c.text(r(x, c.cy() - 10., w, 26.), "Sharing needs an iSender account", F(18., SEMI), th.text, Al::C);
            ui.c.text(r(x, c.cy() + 16., w, 20.), "A name and a password, no email. Getting things works without one.", F(13., REG), th.text2, Al::C);
            if ui.button(hid("st-acc", 0), r(c.cx() - 80., c.cy() + 52., 160., 32.), "Open iSender", true) {
                ui.cx.send(Cmd::App("isender".into(), String::new()))
            }
            return;
        }
        if self.parcel.by.is_empty() && self.parcel.name.is_empty() {
            self.parcel.by = v.me.name.clone()
        }
        let mac = crate::plat::mac();
        let kinds: &[&str] = if mac { &["Theme", "Wallpaper"] } else { &["Theme", "Wallpaper", "Live Wallpaper"] };
        if let Some(i) = ui.segmented(hid("st-k", 0), r(x, c.y + 140., 330f32.min(w), 28.), kinds, self.parcel.sort as usize, false) {
            let p = &mut self.parcel;
            (p.sort, p.what, p.pic, p.file) = (Sort::ALL[i], None, None, None)
        }
        let lw = (w * 0.44).min(300.);
        let b = r(x, c.y + 186., lw, lw * 0.62);
        ui.c.rr(b, 10., th.text.a(0.05));
        match &self.parcel.pic {
            Some((_, p)) => ui.c.cover(p, b, 10.),
            None => {
                ui.c.sym_w(["palette", "image", "film"][self.parcel.sort as usize], b.cx(), b.cy(), 34., th.text3, 1.6);
            }
        }
        ui.c.stroke(b, 10., 0.5, th.text.a(0.14));
        let mut y = b.bottom() + 12.;
        if self.parcel.sort == Sort::Theme {
            let l = custom::all();
            if l.is_empty() {
                ui.c.para(r(b.x, y, b.w, 17.), "You have no theme of your own yet. Build one in the Theme Maker, without writing code.", F(12.5, REG), th.text2, 17., 3, Al::L);
                if ui.button(hid("st-mk", 0), r(b.x, y + 58., 150., 28.), "Theme Maker…", false) {
                    ui.cx.send(Cmd::Maker(String::new()))
                }
            }
            for (s, t) in l.iter().take(6) {
                let q = r(b.x, y, b.w, 28.);
                let on = self.parcel.what.as_deref() == Some(s);
                let resp = ui.click(hid(s, 1120), q);
                if on || resp.hover {
                    ui.c.rr(q, 7., if on { th.accent } else { th.text.a(0.06) })
                }
                ui.c.text(r(q.x + 10., q.y, q.w - 20., q.h), &t.name, F(13., REG), if on { Col::WHITE } else { th.text }, Al::L);
                if resp.clicked {
                    self.theme(ui, s, t)
                }
                y += 30.
            }
        } else if ui.button(hid("st-pick", 0), r(b.x, y, b.w, 30.), if self.busy { "One moment…" } else if self.parcel.what.is_some() { "Choose Another…" } else if self.parcel.sort == Sort::Live { "Choose a Video…" } else { "Choose a Picture…" }, false) && !self.busy {
            ui.cx.send(Cmd::Picture(if self.parcel.sort == Sort::Live { "store:live" } else { "store:wall" }.into()))
        }
        if let Some((_, n)) = &self.parcel.file {
            ui.c.text(r(b.x, y + 34., b.w, 18.), &format!("{} to send", size(*n)), F(12., REG), th.text2, Al::C);
        }
        // ---- words
        let (fx, fw) = (b.right() + 28., x + w - b.right() - 28.);
        let mut fy = b.y;
        for (n, s, hint, max) in [("Name", &mut self.parcel.name, "What it's called", 40), ("Made by", &mut self.parcel.by, "The name people see", 40), ("About", &mut self.parcel.about, "A few words, if you like", 300)] {
            ui.c.text(r(fx, fy, fw, 18.), n, F(12., SEMI), th.text2, Al::L);
            let q = r(fx, fy + 20., fw, 30.);
            ui.c.rr(q, th.ctl_r.min(8.), th.ctl);
            ui.field(hid(n, 1130), q, s, hint, F(13.5, REG), true);
            if s.chars().count() > max {
                *s = s.chars().take(max).collect()
            }
            fy += 60.
        }
        if self.parcel.sort != Sort::Theme {
            ui.c.text(r(fx, fy, fw - 60., 30.), "Mostly black, for OLED screens", F(13., REG), th.text, Al::L);
            if ui.toggle(hid("st-ol", 0), fx + fw, fy + 15., self.parcel.oled) {
                self.parcel.oled = !self.parcel.oled
            }
            fy += 36.
        }
        ui.c.text(r(fx, fy, fw - 60., 30.), "I made this, or I may share it", F(13., REG), th.text, Al::L);
        if ui.toggle(hid("st-mine", 0), fx + fw, fy + 15., self.parcel.mine) {
            self.parcel.mine = !self.parcel.mine
        }
        fy += 48.;
        if let Some((n, all)) = v.shop.going {
            let t = r(fx, fy + 12., fw, 6.);
            ui.c.rr(t, 3., th.text.a(0.12));
            ui.c.rr(r(t.x, t.y, (t.w * n as f32 / all.max(1) as f32).max(6.), t.h), 3., th.accent);
            ui.c.text(r(fx, fy + 24., fw, 18.), "Sending. Leave this window open.", F(12., REG), th.text2, Al::L);
            ui.m.animating = true;
            return;
        }
        let p = &self.parcel;
        let ready = p.mine && p.pic.is_some() && p.file.is_some() && !p.name.trim().is_empty() && !self.busy;
        if ui.button(hid("st-go", 0), r(fx + fw - 120., fy, 120., 32.), "Share", ready) {
            if !ready {
                let t = if self.parcel.file.is_none() { "Choose what to share first" } else if self.parcel.name.trim().is_empty() { "Give it a name first" } else { "Please confirm that you may share it" };
                return self.say(t);
            }
            let p = &self.parcel;
            let o = Offer { sort: p.sort, name: p.name.trim().into(), by: p.by.trim().into(), about: p.about.trim().into(), oled: p.oled && p.sort != Sort::Theme, pic: p.pic.as_ref().unwrap().0.clone(), ..Default::default() };
            self.e.send(Do::ShopGive(Box::new(o), p.file.as_ref().unwrap().0.clone()))
        }
    }
    /// Packs one of their own themes, with a picture of how it looks.
    fn theme(&mut self, ui: &mut Ui, slug: &str, t: &Custom) {
        let (i, mut m) = (Input::default(), Mem::default());
        let mut c = Canvas::new(960, 600, 2.);
        let bd = ui.cx.wall.clone();
        let ui_dark = ui.cx.th.dark;
        let mut u = Ui::new(&mut c, &i, &mut m, ui.cx, 0., bd);
        mini_theme(&mut u, t, slug, ui_dark, r(0., 0., 480., 300.));
        let to = crate::config::dir().join("store");
        let _ = std::fs::create_dir_all(&to);
        let f = to.join("sharing.sstheme");
        let b = t.pack();
        if std::fs::write(&f, &b).is_err() {
            return self.say("The file couldn't be written");
        }
        let p = &mut self.parcel;
        (p.what, p.pic, p.file) = (Some(slug.into()), small(&c.px), Some((f, b.len())));
        p.name = t.name.clone();
        if !t.author.is_empty() {
            p.by = t.author.clone()
        }
        if p.about.is_empty() {
            p.about = t.about.clone()
        }
    }
    /// For pictures of this window.
    pub fn show(&mut self, what: &str, v: &View) {
        if what == "card" {
            self.card = v.shop.all.first().map(|o| Card::Offer(Arc::new(o.clone())))
        } else {
            self.go(what)
        }
    }
}
