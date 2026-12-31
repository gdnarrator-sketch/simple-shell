//! Mail: the person's own mailboxes, straight from their provider.
use super::window;
use crate::gfx::*;
use crate::post::{self, *};
use crate::sys::*;
use crate::ui::*;
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};

const SIDE: f32 = 198.;
const LIST: f32 = 397.;
const BAR: f32 = 52.;
const ROW: f32 = 80.;
enum Do {
    Folder(String),
    Read(u32),
    Flag(u32, &'static str, bool),
    /// Into the folder of that kind
    Shift(u32, Kind),
    More,
    Find(String),
    Send(Box<Draft>),
    Again,
    /// Into this very folder
    Move(u32, String),
}
/// What the thread behind the window knows.
#[derive(Default)]
struct State {
    n: u64,
    folders: Vec<Folder>,
    at: String,
    heads: Vec<Head>,
    /// How many letters are in the folder, and the lowest number that was fetched
    total: u32,
    low: u32,
    /// Shows what was found, for these words
    found: Option<String>,
    letter: Option<(u32, Arc<Letter>)>,
    busy: bool,
    wrong: Option<String>,
    sent: Option<Result<(), String>>,
    /// Signing in worked, or why not
    door: Option<Result<(), String>>,
}
type Shared = Arc<Mutex<State>>;
fn wake() {
    if let Some(w) = super::terminal::WAKE.get() { w() }
}
fn told(s: &Shared, f: impl FnOnce(&mut State)) {
    let mut g = s.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g);
    g.n += 1;
    drop(g);
    wake()
}
/// Talks with one mailbox until the window is gone.
fn serve(a: Account, word: String, rx: mpsc::Receiver<Do>, s: Shared) {
    let mut line: Option<Imap> = None;
    let mut todo = Some(Do::Folder("INBOX".into()));
    loop {
        let d = match todo.take() {
            Some(d) => d,
            None => match rx.recv_timeout(std::time::Duration::from_secs(120)) {
                Ok(d) => d,
                Err(mpsc::RecvTimeoutError::Timeout) => Do::Again,
                Err(_) => { if let Some(mut l) = line { l.bye() } return }
            },
        };
        told(&s, |s| s.busy = true);
        let mut go = |line: &mut Option<Imap>| -> post::Res<()> {
            if line.is_none() {
                let mut l = Imap::open(&a, &word)?;
                let f = l.folders()?;
                told(&s, |s| s.folders = f);
                let at = s.lock().unwrap().at.clone();
                if !at.is_empty() { l.select(&at)?; }
                *line = Some(l)
            }
            let l = line.as_mut().unwrap();
            let page = |l: &mut Imap, top: u32| -> post::Res<(Vec<Head>, u32)> { if top == 0 { return Ok((vec![], 1)) } let low = top.saturating_sub(49).max(1); Ok((l.heads(low, top)?, low)) };
            match &d {
                Do::Folder(id) => {
                    let n = l.select(id)?;
                    told(&s, |s| { if s.at != *id { (s.heads, s.letter) = (vec![], None) } (s.at, s.found) = (id.clone(), None) });
                    let (h, low) = page(l, n)?;
                    told(&s, |s| (s.heads, s.total, s.low) = (h, n, low))
                }
                Do::Again => {
                    let (at, found) = { let g = s.lock().unwrap(); (g.at.clone(), g.found.is_some()) };
                    let n = l.select(&at)?;
                    if !found {
                        let (h, low) = page(l, n)?;
                        told(&s, |s| {
                            // older ones that were fetched stay
                            let last = h.last().map_or(0, |h| h.uid);
                            let old: Vec<Head> = s.heads.iter().filter(|x| x.uid < last).cloned().collect();
                            s.low = if old.is_empty() { low } else { s.low.min(low) };
                            let mut h = h;
                            for x in &mut h { if let Some(o) = s.heads.iter().find(|o| o.uid == x.uid) { x.start = o.start.clone() } }
                            s.heads = h;
                            s.heads.extend(old);
                            s.total = n
                        })
                    }
                }
                Do::More => {
                    let low = s.lock().unwrap().low;
                    if low > 1 {
                        let (h, low) = page(l, low - 1)?;
                        told(&s, |s| { s.heads.extend(h); s.low = low })
                    }
                }
                Do::Read(uid) => {
                    let b = l.letter(*uid)?;
                    let t = Arc::new(post::read(&b));
                    let _ = l.flag(*uid, "\\Seen", true);
                    told(&s, |s| { if let Some(h) = s.heads.iter_mut().find(|h| h.uid == *uid) { h.seen = true } s.letter = Some((*uid, t)) })
                }
                Do::Flag(uid, f, on) => l.flag(*uid, f, *on)?,
                Do::Shift(uid, k) => {
                    let (to, here) = { let g = s.lock().unwrap(); (g.folders.iter().find(|f| f.kind == *k).map(|f| f.id.clone()), g.at.clone()) };
                    match to { Some(t) if t != here => l.shift(*uid, &t)?, _ if *k == Kind::Bin => l.wipe(*uid)?, _ => return Err("This mailbox has no such folder.".into()) }
                }
                Do::Move(uid, to) => l.shift(*uid, to)?,
                Do::Find(w) => {
                    let h = l.find(w)?;
                    told(&s, |s| { s.found = Some(w.clone()); (s.heads, s.low) = (h, 1) })
                }
                Do::Send(d) => {
                    let luck = format!("{:x}.{:x}", crate::clock::millis(), { let mut b = [0u8; 8]; let _ = getrandom::getrandom(&mut b); u64::from_le_bytes(b) });
                    let now = crate::clock::millis() / 1000;
                    let b = post::write(&a, d, now, crate::clock::zone(now), &luck);
                    let r = post::post(&a, &word, &post::all(d), &b);
                    let ok = r.is_ok();
                    told(&s, |s| s.sent = Some(r));
                    // Google files it by itself
                    if ok && !a.smtp.contains("gmail") {
                        let to = s.lock().unwrap().folders.iter().find(|f| f.kind == Kind::Sent).map(|f| f.id.clone());
                        if let Some(t) = to { let _ = l.keep(&t, "\\Seen", &b); }
                    }
                }
            }
            Ok(())
        };
        let mut r = go(&mut line);
        // a line that fell asleep: once more with a new one
        if r.is_err() && line.is_some() && !matches!(d, Do::Send(_)) { line = None; r = go(&mut line) }
        if let (Err(e), Do::Send(_)) = (&r, &d) { let e = e.clone(); told(&s, |s| s.sent = Some(Err(e))) }
        let fine = r.is_ok();
        told(&s, |s| { s.busy = false; s.wrong = r.err() });
        // the first words of each come after the list is there
        let l: Vec<u32> = s.lock().unwrap().heads.iter().filter(|h| h.start.is_empty()).map(|h| h.uid).take(60).collect();
        if let (true, Some(i)) = (fine && !l.is_empty(), &mut line) {
            if let Ok(v) = i.starts(&l) {
                told(&s, |s| for h in &mut s.heads { if let Some(x) = v.iter().find(|x| x.0 == h.uid) { h.start = if x.1.is_empty() { " ".into() } else { x.1.clone() } } })
            }
        }
    }
}
struct Paper {
    d: Draft,
    bcc: bool,
    sending: bool,
}
pub struct Post {
    who: usize,
    s: Shared,
    tx: Option<mpsc::Sender<Do>>,
    n: u64,
    pick: Option<u32>,
    find: String,
    paper: Option<Paper>,
    /// A new mailbox: name, address, password, both servers
    new: Option<[String; 5]>,
    asking: bool,
    note: (String, f32),
    /// Which groups at the side are open: favorites, ready-made searches, the mailbox itself
    open: [bool; 3],
    /// The side is put away
    slim: bool,
    /// Only what hasn't been read
    sift: bool,
    /// The search field is out
    seek: bool,
    /// The letter in short, and which one it is of
    sum: Option<(u32, Vec<String>)>,
}
fn ago(at: i64, h24: bool) -> String {
    let (t, n) = (crate::clock::at(at), crate::clock::now());
    match (n.date() - t.date()).num_days() {
        0 => t.format(if h24 { "%H:%M" } else { "%-I:%M %p" }).to_string(),
        1 => "Yesterday".into(),
        2..=6 => t.format("%A").to_string(),
        _ if t.format("%Y").to_string() == n.format("%Y").to_string() => t.format("%b %-d").to_string(),
        _ => t.format("%b %-d, %Y").to_string(),
    }
}
fn todo(what: &str) -> Cmd { Cmd::App("mail-act".into(), what.into()) }
/// A symbol in one of the glass groups.
fn key(ui: &mut Ui, id: u64, q: R, s: &str, ink: Col, on: bool) -> bool { key_s(ui, id, q, s, ink, on, 19.) }
fn key_s(ui: &mut Ui, id: u64, q: R, s: &str, ink: Col, on: bool, size: f32) -> bool {
    let k = ui.click(id, q);
    let th = ui.cx.th.clone();
    if on && (k.hover || k.held) { ui.c.rr(R::center(q.cx(), q.cy(), (q.w - 5.).min(31.), 31.), 15.5, th.text.a(if k.held { 0.13 } else { 0.06 })) }
    ui.c.sym_w(s, q.cx(), q.cy(), size, if on { ink } else { ink.a(0.36) }, if size < 16. { 2.4 } else { 1.8 });
    k.clicked && on
}
fn drop_down(ui: &mut Ui, q: R, l: Vec<Item>) {
    let (x, y) = ui.to_screen(q.x, q.bottom() + 5.);
    ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), l, (x, y, false))))
}
fn face(ui: &mut Ui, x: f32, y: f32, k: f32, name: &str) {
    let h = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    let c = [0x4a7fd6, 0xd0603f, 0x3d9a68, 0x8b5fc7, 0xc98a1f, 0x2f93a3, 0xc2517f][h as usize % 7];
    ui.c.rr_grad(R::center(x, y, 2. * k, 2. * k), k * 0.44, rgb(c).mix(Col::WHITE, 0.20), rgb(c), false);
    let l: String = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).take(2).collect::<String>().to_uppercase();
    ui.c.text(R::center(x, y, 2. * k, 2. * k), &l, F(k * 0.82, SEMI), Col::WHITE, Al::C);
}
impl Post {
    pub const SIZE: (f32, f32) = (1052., 684.);
    pub fn new(cx: &Cx, _: &str) -> Post {
        let mut p = Post { who: 0, s: Default::default(), tx: None, n: 0, pick: None, find: String::new(), paper: None, new: None, asking: false, note: (String::new(), 0.), open: [true, false, false], slim: false, sift: false, seek: false, sum: None };
        if cx.cfg.mail.is_empty() { p.new = Some(Default::default()) } else { p.open(cx, 0) }
        p
    }
    fn open(&mut self, cx: &Cx, n: usize) {
        let Some(a) = cx.cfg.mail.get(n).cloned() else { return };
        (self.who, self.pick, self.s) = (n, None, Default::default());
        let word = crate::vault::get(&format!("mail:{}", a.mail)).map(|w| String::from_utf8_lossy(&w).into_owned()).unwrap_or_default();
        let (tx, rx) = mpsc::channel();
        let s = self.s.clone();
        std::thread::spawn(move || serve(a, word, rx, s));
        self.tx = Some(tx)
    }
    fn ask(&self, d: Do) {
        if let Some(t) = &self.tx { let _ = t.send(d); }
    }
    pub fn fresh(&mut self) -> bool {
        let n = self.s.lock().unwrap_or_else(|e| e.into_inner()).n;
        std::mem::replace(&mut self.n, n) != n
    }
    /// A file for the letter that is being written.
    pub fn clip(&mut self, p: &Path) {
        let Some(w) = &mut self.paper else { return };
        let size = std::fs::metadata(p).map_or(0, |m| m.len());
        let sum: usize = w.d.clips.iter().map(|c| c.1.len()).sum();
        if size as usize + sum > 18 << 20 { self.note = ("Most providers take 25 MB at most, and files grow on the way. Use Simple Drive or a link for this one.".into(), 5.); return }
        if let Ok(b) = std::fs::read(p) { w.d.clips.push((p.file_name().unwrap_or_default().to_string_lossy().into(), b)) }
    }
    /// What was chosen in one of its menus.
    pub fn act(&mut self, cx: &mut Cx, what: &str) {
        let m = { let s = self.s.lock().unwrap_or_else(|e| e.into_inner()); self.pick.and_then(|p| s.heads.iter().find(|h| h.uid == p).cloned()) };
        let own = |me: &Post, f: &dyn Fn(&mut Head)| { if let Some(h) = me.s.lock().unwrap().heads.iter_mut().find(|h| Some(h.uid) == me.pick) { f(h) } };
        match (what, m) {
            (w, _) if w.starts_with("to:") && self.new.is_none() => {
                let me = cx.cfg.mail.get(self.who).map(|a| a.name.clone()).unwrap_or_default();
                self.paper = Some(Paper { d: Draft { to: w[3..].into(), text: format!("\n\n{me}"), ..Default::default() }, bcc: false, sending: false })
            }
            ("again", _) => self.ask(Do::Again),
            ("add", _) => self.new = Some(Default::default()),
            ("remove", _) => if let Some(a) = cx.cfg.mail.get(self.who) {
                cx.send(Cmd::Show(Popup::Alert(format!("Remove {}?", a.mail), "SimpleOS forgets this mailbox and its password. Your messages stay with your provider.".into(), "Remove".into(), Box::new(todo("forget")))))
            },
            ("forget", _) => if self.who < cx.cfg.mail.len() {
                let a = cx.cfg.mail.remove(self.who);
                crate::vault::drop(&format!("mail:{}", a.mail));
                (self.tx, self.s, self.pick) = (None, Default::default(), None);
                if cx.cfg.mail.is_empty() { self.new = Some(Default::default()) } else { self.open(cx, 0) }
                cx.send(Cmd::ConfigChanged)
            },
            ("flag", Some(m)) => { self.ask(Do::Flag(m.uid, "\\Flagged", !m.star)); own(self, &|h| h.star = !m.star) }
            ("seen", Some(m)) => { self.ask(Do::Flag(m.uid, "\\Seen", !m.seen)); own(self, &|h| h.seen = !m.seen) }
            (w, Some(m)) => if let Some(to) = w.strip_prefix("move:") {
                self.ask(Do::Move(m.uid, to.into()));
                self.s.lock().unwrap().heads.retain(|h| h.uid != m.uid);
                self.pick = None
            },
            _ => {}
        }
    }
    /// Letters for pictures of the window.
    pub fn pretend(&mut self, heads: Vec<Head>, l: Letter) {
        self.new = None;
        let mut s = self.s.lock().unwrap();
        s.folders = [("Inbox", Kind::Inbox), ("Starred", Kind::Star), ("Drafts", Kind::Drafts), ("Sent", Kind::Sent), ("Archive", Kind::Archive), ("Junk", Kind::Junk), ("Bin", Kind::Bin), ("Recipes", Kind::Other), ("Travel", Kind::Other)].map(|(n, k)| Folder { id: if k == Kind::Inbox { "INBOX".into() } else { n.into() }, name: n.into(), kind: k }).into();
        (s.at, s.total, s.low) = ("INBOX".into(), heads.len() as u32, 1);
        self.pick = heads.first().map(|h| h.uid);
        s.letter = self.pick.map(|p| (p, Arc::new(l)));
        s.heads = heads
    }
    pub fn compose(&mut self) {
        self.paper = Some(Paper { d: Draft { to: "Ann Lee <ann@example.com>".into(), title: "Re: Saturday".into(), text: "Hi Ann,\n\nyes, let's do that. I bring the bread.\n\nSam".into(), clips: vec![("Route.pdf".into(), vec![0; 240_000])], ..Default::default() }, bcc: false, sending: false })
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, if th.gate() { th.pane } else { th.win });
        let real = ui.i;
        static CALM: std::sync::OnceLock<Input> = std::sync::OnceLock::new();
        let over = self.paper.is_some() || self.new.is_some();
        if over { ui.i = CALM.get_or_init(|| Input { focused: true, ..Default::default() }) }
        self.box_(ui, q);
        let (_, rr) = ui.button_room(true);
        let mut out = 0;
        if self.paper.is_some() || !ui.cx.cfg.mail.is_empty() && self.new.is_some() { ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, true, true); }
        ui.i = real;
        if !over || self.new.is_some() && ui.cx.cfg.mail.is_empty() { out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true) }
        if self.new.is_some() { self.door(ui, q) } else if self.paper.is_some() { self.write(ui, q) }
        if self.note.1 > 0. {
            self.note.1 -= ui.dt;
            ui.m.animating = true;
            let f = F(12.5, MED);
            let a = (self.note.1 / 0.2).clamp(0., 1.);
            let t = R::center(q.cx(), q.bottom() - 34., (measure(&self.note.0, f) + 28.).min(q.w - 40.), 30.);
            ui.c.rr(t, 15., Col::BLACK.a(0.76 * a));
            ui.c.text(t, &fit(&self.note.0, f, t.w - 20., false), f, Col::WHITE.a(a), Al::C);
        }
        window::end(ui, q);
        if out == 0 && !over && ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, 52.).has(ui.i.mouse) {
            if ui.i.dbl { return 3 }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    fn box_(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let (folders, at, heads, total, low, found, letter, busy, wrong, sent) = {
            let mut s = self.s.lock().unwrap_or_else(|e| e.into_inner());
            (s.folders.clone(), s.at.clone(), s.heads.clone(), s.total, s.low, s.found.clone(), s.letter.clone(), s.busy, s.wrong.clone(), s.sent.take())
        };
        match sent {
            Some(Ok(())) => { self.paper = None; self.note = ("Sent".into(), 2.5) }
            Some(Err(e)) => { if let Some(p) = &mut self.paper { p.sending = false } self.note = (e, 6.) }
            None => {}
        }
        if busy { ui.m.blink = true }
        let awake = ui.i.focused;
        let mac = th.fam == crate::config::Fam::Mac;
        let dim = |c: Col| if awake { c } else { c.a(0.55) };
        // ---- the side
        let gone = ui.anim(hid("po-slim", 0), self.slim as u8 as f32, 18.);
        let sw = (SIDE * (1. - gone)).round();
        let cy = q.y + 26.5;
        let (left, right) = ui.button_room(true);
        if sw > 1. {
            let p = window::sidebar(ui, r(q.x, q.y, SIDE, q.h), SIDE);
            ui.clip_push(r(q.x, q.y + BAR, sw, q.h - BAR));
            let mut y = q.y + 50.;
            let count = heads.iter().filter(|h| !h.seen).count();
            let me = ui.cx.cfg.mail.get(self.who).cloned().unwrap_or_default();
            let icon = |k: Kind| match k { Kind::Inbox => "inbox", Kind::Star => "flag", Kind::Drafts => "file-text", Kind::Sent => "send", Kind::Archive => "archive", Kind::Junk => "archive-x", Kind::Bin => "trash-2", Kind::Other => "folder" };
            let fav = |k: Kind| matches!(k, Kind::Inbox | Kind::Sent | Kind::Drafts);
            let mut rows: Vec<(usize, String, &str, String)> = vec![];
            rows.extend(folders.iter().filter(|f| fav(f.kind)).map(|f| (0, f.name.clone(), icon(f.kind), f.id.clone())));
            rows.extend([("Unread", "mail", "is:new"), ("Flagged", "flag", "is:flagged"), ("Today", "calendar", "is:today")].map(|(n, i, q)| (1, n.to_string(), i, format!("?{q}"))));
            rows.extend(folders.iter().filter(|f| !fav(f.kind) && f.kind != Kind::Star).map(|f| (2, f.name.clone(), icon(f.kind), f.id.clone())));
            let v = r(p.x, q.y + BAR, p.w, p.bottom() - q.y - BAR - 4.);
            let tall = ui.m.anim.get(&hid("po-sideh", 0)).copied().unwrap_or(v.h);
            let off = ui.scroll_begin(hid("po-side", 0), v, tall);
            y -= off;
            let short = me.mail.split('@').nth(1).and_then(|d| d.split('.').next()).map(|d| { let mut c = d.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }).unwrap_or("Mailbox".into());
            for (g, t) in ["Favorites".to_string(), "Smart Mailboxes".into(), short].into_iter().enumerate() {
                let b = r(p.x + 8., y, p.w - 16., 20.);
                let k = ui.click(hid("po-g", g), b);
                ui.c.text(r(p.x + 18.5, y, p.w - 50., 20.), &fit(&t, F(11.2, BOLD), p.w - 56., false), F(11.2, BOLD), th.text3.a(if awake { 1.25 } else { 1.05 }), Al::L);
                if !self.open[g] || k.hover { ui.c.sym_w(if self.open[g] { "chevron-down" } else { "chevron-right" }, p.right() - 20., b.cy(), 11., th.text3, 2.6) }
                if k.clicked { self.open[g] = !self.open[g] }
                y += 21.;
                if self.open[g] {
                    for (_, name, ic, id) in rows.iter().filter(|x| x.0 == g) {
                        let b = r(p.x + 10., y, p.w - 20., 32.);
                        y += 32.;
                        let on = match id.strip_prefix('?') { Some(w) => found.as_deref() == Some(w), None => *id == at && found.is_none() };
                        let k = ui.click(hid(id, 1801 + g), b);
                        if on { ui.c.rr(b, 8., th.text.a(if awake { 0.125 } else { 0.06 })) } else if k.hover { ui.c.rr(b, 8., th.text.a(0.04)) }
                        ui.c.sym_w(ic, b.x + 19., b.cy(), 18., if awake { th.accent } else { th.text.a(0.5) }, 1.9);
                        let n = if id == "INBOX" && count > 0 { count.to_string() } else { String::new() };
                        let fo = F(13.2, if on { SEMI } else { MED });
                        ui.c.text(r(b.x + 37., b.y, b.w - 70., b.h), &fit(name, fo, b.w - 70., true), fo, if awake { th.text } else { th.text.a(0.62) }, Al::L);
                        ui.c.text(r(b.right() - 40., b.y, 30., b.h), &n, F(12., REG), th.text2, Al::Rt);
                        if k.clicked {
                            (self.pick, self.sum) = (None, None);
                            self.find.clear();
                            ui.m.scroll.remove(&hid("po-list", 0));
                            self.ask(match id.strip_prefix('?') { Some(w) => Do::Find(w.into()), None => Do::Folder(id.clone()) })
                        }
                    }
                }
                y += 11.
            }
            // the other mailboxes, each a line of its own
            for i in 0..ui.cx.cfg.mail.len() {
                if i == self.who { continue }
                let b = r(p.x + 10., y, p.w - 20., 28.);
                y += 28.;
                let m = ui.cx.cfg.mail[i].mail.clone();
                let k = ui.click(hid("po-acc", i), b);
                if k.hover { ui.c.rr(b, 8., th.text.a(0.05)) }
                ui.c.text(r(b.x + 8.5, b.y, b.w - 14., b.h), &fit(&m, F(11.8, MED), b.w - 14., true), F(11.8, MED), th.text2, Al::L);
                if k.clicked { self.open(ui.cx, i) }
            }
            ui.m.anim.insert(hid("po-sideh", 0), y + off - v.y + 12.);
            ui.scroll_end(hid("po-side", 0), v, tall);
            ui.clip_pop()
        }
        // ---- the bar along the top
        let lx = q.x + sw;
        if sw < SIDE - 1. { ui.c.rect(r(lx, q.y + BAR, q.right() - lx, q.h - BAR), if th.gate() { th.pane } else { th.win }) }
        ui.c.rect(r(lx, q.y, q.right() - lx, BAR), if th.gate() { if th.dark { th.pane.mix(Col::WHITE, 0.035) } else { th.pane } } else { th.win });
        ui.c.rect(r(lx, q.y + BAR, q.right() - lx, 0.7), th.sep);
        let t = R::center(if mac { (lx - 25.).max(q.x + left + 22.) } else { lx + 26. }, cy, 36., 36.);
        window::capsule(ui, t);
        if key(ui, hid("po-sidebar", 0), t, "panel-left", dim(th.text), true) { self.slim = !self.slim }
        let name = folders.iter().find(|f| f.id == at).map_or("Mail".into(), |f| f.name.clone());
        let title = match found.as_deref() { Some("is:new") => "Unread".into(), Some("is:flagged") => "Flagged".into(), Some("is:today") => "Today".into(), Some(w) => format!("“{w}”"), None => name };
        let new = heads.iter().filter(|h| !h.seen).count();
        let many = |n: usize| if n == 1 { "1 message".to_string() } else { format!("{n} messages") };
        let sub = if let Some(e) = &wrong { e.clone() } else if busy && heads.is_empty() { "Asking your provider…".into() } else if self.sift { "Filtered by: Unread".into() } else if found.is_some() { many(heads.len()) } else if new > 0 { format!("{}, {new} unread", many(total as usize)) } else { many(total as usize) };
        let tx = (if mac { t.right() } else { t.right() }).max(lx) + if sw < SIDE - 1. || !mac { 12. } else { 0. };
        let tx = if sw >= SIDE - 1. && mac { lx + 20.5 } else { tx };
        let m = self.pick.and_then(|p| heads.iter().find(|h| h.uid == p)).cloned();
        let mut act = None;
        // from the right edge to the left
        let mut x = q.right() - 8. - if right > 0. { right + 4. } else { 0. };
        let cap = |ui: &mut Ui, x: &mut f32, w: f32| { let b = r(*x - w, cy - 18., w, 36.); *x -= w + 8.; window::capsule(ui, b); b };
        let ink = dim(th.text);
        let line = |ui: &mut Ui, x: f32| ui.c.rect(r(x, cy - 10., 0.8, 20.), th.text.a(if awake { 0.16 } else { 0.24 }));
        let any = m.is_some();
        if self.seek {
            let b = cap(ui, &mut x, 206.);
            ui.c.sym_w("search", b.x + 18., cy, 16., th.text2, 2.2);
            let (ch, go) = ui.field(hid("po-find", 0), r(b.x + 26., b.y + 3., b.w - 56., 30.), &mut self.find, "Search", F(13., REG), true);
            if go && !self.find.trim().is_empty() { self.ask(Do::Find(self.find.trim().into())) }
            let shut = key(ui, hid("po-seek", 0), r(b.right() - 32., b.y, 30., 36.), "x", th.text2, true);
            if ch && self.find.is_empty() && found.is_some() || shut && found.is_some() { self.ask(Do::Folder(at.clone())) }
            if shut { self.seek = false; self.find.clear(); ui.m.focus = 0 }
        } else {
            let b = cap(ui, &mut x, 36.);
            if key(ui, hid("po-seek", 0), b, "search", ink, true) { self.seek = true; ui.m.focus = hid("po-find", 0) }
            // ---- the flag, and what else can be marked
            let b = cap(ui, &mut x, 73.);
            let on = m.as_ref().is_some_and(|m| m.star);
            if key(ui, hid("po-t", 7), r(b.x, b.y, 38., b.h), "*flag", if awake { rgb(if th.dark { 0xf2a33c } else { 0xe8912d }).a(if on || !any { 1. } else { 0.92 }) } else { ink }, any) { act = Some(7) }
            line(ui, b.x + 36.5);
            let k = r(b.x + 38., b.y, 34., b.h);
            if key_s(ui, hid("po-mark", 0), k, "chevron-down", ink, any, 13.) {
                let m = m.as_ref().unwrap();
                let l = vec![Item::new(if m.star { "Clear Flag" } else { "Flag" }, todo("flag")).i("flag"), Item::new(if m.seen { "Mark as Unread" } else { "Mark as Read" }, todo("seen")).i("mail")];
                drop_down(ui, k, l)
            }
            // ---- into another folder
            let b = cap(ui, &mut x, 48.5);
            let o = ui.click(hid("po-move", 0), b);
            let i = if any { ink.a(if o.held { 0.5 } else { 1. }) } else { th.text3 };
            ui.c.sym_w("folder", b.x + 17., cy, 19., i, 1.8);
            ui.c.sym_w("chevron-down", b.x + 37., cy + 0.5, 11., i, 2.4);
            if o.clicked && any {
                let l = folders.iter().filter(|f| f.id != at && !matches!(f.kind, Kind::Star | Kind::Drafts)).map(|f| Item::new(&f.name, Cmd::App("mail-act".into(), format!("move:{}", f.id))).i("folder")).collect();
                drop_down(ui, b, l)
            }
        }
        for (group, w, first) in [(&["archive", "trash-2", "archive-x"][..], 112., 4), (&["reply", "reply-all", "forward"][..], 115., 1), (&["square-pen"][..], 36., 0)] {
            if x - w < tx + 70. { continue }
            let b = cap(ui, &mut x, w);
            let n = group.len();
            for (i, s) in group.iter().enumerate() {
                let c = r(b.x + i as f32 * w / n as f32, b.y, w / n as f32, b.h);
                if i > 0 { line(ui, c.x) }
                if key(ui, hid("po-t", first + i), c, s, ink, any || first == 0) { act = Some(first + i) }
            }
        }
        if x - 90. > tx + 60. {
            ui.c.rect(r(x, cy - 13.5, 0.8, 27.), th.text.a(0.12));
            x -= 8.;
            let b = cap(ui, &mut x, 74.);
            if key(ui, hid("po-sift", 0), r(b.x, b.y, 37., b.h), "filter-lines", if self.sift { th.accent } else { ink }, true) { self.sift = !self.sift }
            let k = r(b.x + 37., b.y, 37., b.h);
            if key(ui, hid("po-more", 1), k, "ellipsis", ink, true) {
                drop_down(ui, k, vec![Item::new("Get New Mail", todo("again")).i("refresh-cw"), Item::new("Add Mailbox…", todo("add")).i("plus"), Item::sep(), Item::new("Remove This Mailbox…", todo("remove")).i("trash-2")])
            }
        }
        let room = (x - tx).max(60.);
        ui.c.text(r(tx, q.y + 10., room, 20.), &fit(&title, F(13.3, BOLD), room, false), F(13.3, BOLD), if awake { th.text } else { th.text3.a(1.1) }, Al::L);
        ui.c.text(r(tx, q.y + 26.5, room, 16.), &fit(&sub, F(11.3, REG), room, false), F(11.3, REG), if wrong.is_some() { rgb(0xe0592a) } else if awake { th.text2 } else { th.text3 }, Al::L);
        // ---- the list
        let lw = LIST.min((q.right() - lx) * 0.48);
        let l = r(lx, q.y + BAR + 0.7, lw, q.h - BAR - 0.7);
        ui.c.rect(r(l.right(), l.y, 0.7, l.h), th.sep);
        let id = hid("po-list", 0);
        let shown: Vec<&Head> = heads.iter().filter(|h| !self.sift || !h.seen || self.pick == Some(h.uid)).collect();
        let tot = 26. + shown.len() as f32 * ROW + if low > 1 { 50. } else { 8. };
        let off = ui.scroll_begin(id, l, tot);
        let h24 = ui.cx.cfg.clock_24h;
        for (i, m) in shown.iter().enumerate() {
            let b = r(l.x + 10., l.y + 13. + i as f32 * ROW - off, l.w - 20., ROW - 1.);
            if b.bottom() < l.y || b.y > l.bottom() { continue }
            let on = self.pick == Some(m.uid);
            let k = ui.click(hid("po-m", m.uid as usize), b);
            let lit = on && awake;
            if on { ui.c.rr(b, 8., if awake { th.accent.mix(rgb(if th.dark { 0x2f5fa8 } else { 0x4a6fb8 }), 0.4) } else { th.text.a(if th.dark { 0.16 } else { 0.135 }) }) } else if k.hover { ui.c.rr(b, 8., th.text.a(0.035)) }
            let (ink, soft) = if lit { (Col::WHITE, Col::WHITE.a(0.74)) } else { (th.text, th.text2) };
            if i > 0 && !on && self.pick != Some(shown[i - 1].uid) { ui.c.rect(r(b.x + 28., b.y - 0.8, b.w - 38., 0.6), th.sep) }
            if !m.seen { ui.c.circle(b.x + 14.5, b.y + 16.5, 4.2, if lit { Col::WHITE } else { th.accent }) }
            let who = if m.from.0.is_empty() { &m.from.1 } else { &m.from.0 };
            let t = ago(m.at, h24);
            let tw = measure(&t, F(11.6, REG));
            let mut e = b.right() - tw - 10.;
            ui.c.text(r(e, b.y + 8., tw + 4., 18.), &t, F(11.6, REG), soft, Al::L);
            for (s, y) in [("paperclip", m.clip), ("*flag", m.star), ("reply", m.answered)] { if y { e -= 17.; ui.c.sym_w(s, e + 7., b.y + 17., 11.5, if s == "*flag" { rgb(0xf2992e) } else { soft }, 2.2) } }
            let w = e - b.x - 36.;
            ui.c.text(r(b.x + 28., b.y + 6.5, w, 19.), &fit(&crate::tongue::own(who), F(13.4, BOLD), w, false), F(13.4, BOLD), ink, Al::L);
            let w = b.w - 40.;
            ui.c.text(r(b.x + 28., b.y + 25., w, 17.), &fit(&if m.title.is_empty() { "No subject".into() } else { crate::tongue::own(&m.title) }, F(12., MED), w, false), F(12., MED), ink, Al::L);
            ui.c.para(r(b.x + 28., b.y + 42.5, w, 14.2), if m.start.trim().is_empty() { if m.start.is_empty() { "" } else { "This message has no text." } } else { &m.start }, F(11.6, REG), soft, 14.2, 2, Al::L);
            if k.clicked && !on {
                (self.pick, self.sum) = (Some(m.uid), None);
                ui.m.scroll.remove(&hid("po-text", 0));
                self.ask(Do::Read(m.uid))
            }
        }
        if low > 1 && found.is_none() && !heads.is_empty() {
            let b = R::center(l.cx(), l.y + 13. + shown.len() as f32 * ROW - off + 26., 150., 26.);
            if ui.button(hid("po-more", 0), b, "Older Messages", false) && !busy { self.ask(Do::More) }
        }
        if shown.is_empty() && !busy { ui.c.text(r(l.x, l.y + l.h * 0.4, l.w, 24.), if self.sift { "No Unread Messages" } else { "No Messages" }, F(15., SEMI), th.text3, Al::C); }
        ui.scroll_end(id, l, tot);
        // ---- the letter
        let v = r(l.right() + 0.7, q.y, q.right() - l.right() - 0.7, q.h);
        let body = r(v.x, v.y + BAR + 0.7, v.w, v.h - BAR - 0.7);
        let read = m.as_ref().and_then(|m| letter.as_ref().filter(|l| l.0 == m.uid)).map(|l| l.1.clone());
        match (&m, &read) {
            (Some(m), Some(l)) => self.sheet(ui, body, m, l),
            (Some(_), None) => { ui.c.text(body, if wrong.is_some() { "This message can't be fetched right now" } else { "Fetching…" }, F(14., REG), th.text2, Al::C); }
            _ => {
                ui.c.text(R::center(body.cx(), body.cy() - 10., body.w, 26.), "No Message Selected", F(17., REG), th.text3, Al::C);
            }
        }
        if ui.i.focused && ui.m.focus == 0 {
            if ui.key(Key::Cmd('n')) { act = Some(0) }
            if m.is_some() { if ui.key(Key::Cmd('r')) { act = Some(1) } if ui.key(Key::Del) { act = Some(5) } }
            let n = ui.key(Key::Down) as i32 - ui.key(Key::Up) as i32;
            if n != 0 {
                let i = m.as_ref().and_then(|m| heads.iter().position(|h| h.uid == m.uid)).map_or(0, |i| (i as i32 + n).clamp(0, heads.len() as i32 - 1) as usize);
                if let Some(h) = heads.get(i).filter(|h| Some(h.uid) != self.pick) { self.pick = Some(h.uid); self.sum = None; self.ask(Do::Read(h.uid)); ui.scroll_to(id, i as f32 * ROW, i as f32 * ROW + ROW + 26., l.h) }
            }
        }
        let Some(a) = act else { return };
        let gone = |me: &mut Post, uid: u32| {
            let i = heads.iter().position(|h| h.uid == uid).unwrap_or(0);
            me.pick = heads.get(i + 1).or(if i > 0 { heads.get(i - 1) } else { None }).map(|h| h.uid);
            me.s.lock().unwrap().heads.retain(|h| h.uid != uid);
            if let Some(p) = me.pick { me.ask(Do::Read(p)) }
        };
        let me = ui.cx.cfg.mail.get(self.who).cloned().unwrap_or_default();
        let own = me.mail.to_lowercase();
        match (a, m) {
            (0, _) => self.paper = Some(Paper { d: Draft { text: format!("\n\n{}", me.name), ..Default::default() }, bcc: false, sending: false }),
            (1..=3, Some(m)) => {
                let text = read.map(|l| l.text.clone()).unwrap_or_default();
                let who = if m.from.0.is_empty() { m.from.1.clone() } else { m.from.0.clone() };
                let when = crate::clock::at(m.at).format("%B %-d, %Y").to_string();
                let bare = m.title.trim_start_matches(|c: char| c.is_whitespace()).to_string();
                let has = |p: &[&str]| p.iter().any(|p| bare.to_lowercase().starts_with(p));
                let back = if people(&m.reply).is_empty() { if m.from.0.is_empty() { m.from.1.clone() } else { format!("\"{}\" <{}>", m.from.0.replace('"', ""), m.from.1) } } else { m.reply.clone() };
                let d = if a == 3 {
                    let clips = letter.as_ref().filter(|l| l.0 == m.uid).map(|l| l.1.clips.iter().map(|c| (c.name.clone(), c.bytes.clone())).collect()).unwrap_or_default();
                    Draft { title: if has(&["fwd:", "wg:", "fw:"]) { bare.clone() } else { format!("Fwd: {bare}") }, text: format!("\n\n{}\n\n――― Forwarded letter ―――\nFrom: {who} <{}>\nDate: {when}\nSubject: {}\n\n{text}", me.name, m.from.1, m.title), clips, ..Default::default() }
                } else {
                    let others = if a == 2 { people(&format!("{}, {}", m.to, m.cc)).into_iter().filter(|p| p.1.to_lowercase() != own && p.1 != m.from.1).map(|p| if p.0.is_empty() { p.1 } else { format!("\"{}\" <{}>", p.0.replace('"', ""), p.1) }).collect::<Vec<_>>().join(", ") } else { String::new() };
                    Draft { to: back, cc: others, title: if has(&["re:", "aw:"]) { bare.clone() } else { format!("Re: {bare}") }, text: format!("\n\n{}\n\nOn {when}, {who} wrote:\n{}", me.name, text.lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n")), reply: m.id.clone(), refs: m.refs.clone(), ..Default::default() }
                };
                self.paper = Some(Paper { d, bcc: false, sending: false });
                ui.m.caret = 0;
                ui.m.focus = if a == 3 { hid("po-to", 0) } else { hid("po-w", 0) };
                if a != 3 { self.ask(Do::Flag(m.uid, "\\Answered", true)) }
            }
            (4..=6, Some(m)) => {
                self.ask(Do::Shift(m.uid, [Kind::Archive, Kind::Bin, Kind::Junk][a - 4]));
                gone(self, m.uid)
            }
            (7, Some(m)) => {
                self.ask(Do::Flag(m.uid, "\\Flagged", !m.star));
                if let Some(h) = self.s.lock().unwrap().heads.iter_mut().find(|h| h.uid == m.uid) { h.star = !m.star }
            }
            (_, Some(m)) => {
                self.ask(Do::Flag(m.uid, "\\Seen", !m.seen));
                if let Some(h) = self.s.lock().unwrap().heads.iter_mut().find(|h| h.uid == m.uid) { h.seen = !m.seen }
                self.note = (if m.seen { "Marked as new" } else { "Marked as read" }.into(), 1.6)
            }
            _ => {}
        }
    }
    fn sheet(&mut self, ui: &mut Ui, v: R, m: &Head, l: &Letter) {
        let th = ui.cx.th.clone();
        let (pad, w) = (28., (v.w - 56.).min(760.));
        let x = v.x + pad;
        let f = F(14.2, REG);
        let lh = 21.5;
        // long letters are cut into lines once and kept
        let text: Vec<String> = l.text.split('\n').flat_map(|p| if p.is_empty() { vec![String::new()] } else { wrap(&crate::tongue::own(p), f, w, 4000) }).collect();
        let links: Vec<&(String, String)> = l.links.iter().take(40).collect();
        let title = &*if m.title.is_empty() { "No subject".into() } else { crate::tongue::own(&m.title) };
        let tl = wrap(title, F(12.8, MED), w - 42., 4).len() as f32;
        let sum: Vec<String> = self.sum.iter().filter(|s| s.0 == m.uid).flat_map(|s| s.1.iter()).flat_map(|s| wrap(&crate::tongue::own(s), F(12.8, REG), w - 32., 6).into_iter().enumerate().map(|(i, t)| if i == 0 { crate::tongue::own(&format!("•  {t}")).into_owned() } else { crate::tongue::own(&format!("    {t}")).into_owned() })).collect();
        let short = self.sum.as_ref().is_some_and(|s| s.0 == m.uid);
        let sh = if short { 50. + sum.len().max(1) as f32 * 18. } else { 0. };
        let ch = if l.clips.is_empty() { 0. } else { (l.clips.len() as f32 / 2.).ceil() * 50. + 14. };
        let far = if l.far > 0 { 30. } else { 0. };
        let tot = 146. + tl * 17. + sh + ch + far + text.len() as f32 * lh + if links.is_empty() { 0. } else { 44. + links.len() as f32 * 40. } + 40.;
        let id = hid("po-text", 0);
        let off = ui.scroll_begin(id, v, tot);
        let mut y = v.y - off;
        ui.c.text(r(x, y + 14., 160., 20.), "1 Message", F(11.6, REG), th.text2, Al::L);
        let t = "Summarize";
        let tw = measure(t, F(12.4, BOLD));
        let b = r(x + w - tw - 24., y + 12., tw + 26., 24.);
        let k = ui.click(hid("po-sum", 0), b);
        let ink = if short { th.accent } else { th.text2.a(if k.hover { 1.5 } else { 1. }) };
        ui.c.sym_w("digest", b.x + 9., b.cy() + 0.5, 15.5, ink, 1.9);
        ui.c.text(r(b.x + 21., b.y, tw + 6., 24.), t, F(12.4, BOLD), ink, Al::L);
        if k.clicked { self.sum = if short { None } else { Some((m.uid, post::digest(&l.text))) } }
        y += 59.;
        let who = if m.from.0.is_empty() { m.from.1.clone() } else { m.from.0.clone() };
        face(ui, x + 14., y + 16., 16., &who);
        let tx = x + 42.;
        ui.c.text(r(tx, y - 3., w - 150., 20.), &fit(&who, F(14., SEMI), w - 150., false), F(14., SEMI), th.text, Al::L);
        ui.c.text(r(x + w - 130., y - 2., 130., 20.), &crate::clock::at(m.at).format(if ui.cx.cfg.clock_24h { "%b %-d, %Y  %H:%M" } else { "%b %-d, %Y  %-I:%M %p" }).to_string(), F(11.6, REG), th.text2, Al::Rt);
        ui.c.para(r(tx, y + 17., w - 42., 17.), title, F(12.8, MED), th.text, 17., 4, Al::L);
        let ty = y + 18.5 + tl * 17.;
        // the real addresses, always: a name can say anything
        for (i, (k, t)) in [("From:", m.from.1.clone()), ("To:", people(&m.to).iter().map(|p| p.1.clone()).collect::<Vec<_>>().join(", "))].into_iter().enumerate() {
            let q = r(tx, ty + i as f32 * 17., w - 42., 17.);
            let kw = measure(k, F(12.2, REG));
            ui.c.text(q, k, F(12.2, REG), th.text, Al::L);
            ui.c.text(r(q.x + kw + 7., q.y, q.w - kw - 7., 17.), &fit(&t, F(12.2, REG), q.w - kw - 7., true), F(12.2, REG), th.text2, Al::L);
        }
        y = ty + 45.;
        ui.c.rect(r(x, y, w, 0.8), th.sep);
        y += 16.;
        if short {
            let b = r(x, y, w, sh - 12.);
            ui.c.rr(b, 10., th.text.a(0.05));
            ui.c.text(r(b.x + 14., b.y + 8., b.w - 28., 16.), "In short, in the sender's own words. Made on this PC.", F(11.2, REG), th.text2, Al::L);
            if sum.is_empty() { ui.c.text(r(b.x + 14., b.y + 27., b.w - 28., 18.), "This message is short enough already.", F(12.8, REG), th.text, Al::L); }
            for (i, t) in sum.iter().enumerate() { ui.c.text(r(b.x + 14., b.y + 27. + i as f32 * 18., b.w - 20., 18.), t, F(12.8, REG), th.text, Al::L); }
            y += sh
        }
        for (i, c) in l.clips.iter().enumerate() {
            let b = r(x + (i % 2) as f32 * (w / 2.), y + (i / 2) as f32 * 50., w / 2. - 10., 42.);
            let k = ui.click(hid("po-clip", i), b);
            ui.c.rr(b, 9., th.text.a(if k.hover { 0.10 } else { 0.055 }));
            ui.c.sym_w(if c.kind.starts_with("image/") { "image" } else { "file-text" }, b.x + 20., b.cy(), 18., th.accent, 1.8);
            ui.c.text(r(b.x + 38., b.y + 5., b.w - 76., 17.), &fit(&crate::tongue::own(&c.name), F(12.5, MED), b.w - 76., true), F(12.5, MED), th.text, Al::L);
            ui.c.text(r(b.x + 38., b.y + 21., b.w - 70., 15.), &crate::plat::size_str(c.bytes.len() as u64), F(11., REG), th.text2, Al::L);
            ui.c.sym_w("download", b.right() - 20., b.cy(), 16., th.text2, 2.);
            if k.clicked {
                let (s, e) = c.name.rsplit_once('.').unwrap_or((&c.name, ""));
                self.note = match crate::plat::downloads().map(|d| super::finder::unique(&d, s, e)).filter(|p| std::fs::write(p, &c.bytes).is_ok()) { Some(p) => { mark(&p); (format!("Saved in Downloads: {}", p.file_name().unwrap_or_default().to_string_lossy()), 3.) } None => ("It couldn't be saved.".into(), 3.) }
            }
        }
        y += ch;
        if l.far > 0 {
            ui.c.sym_w("shield", x + 8., y + 9., 14., th.text2, 2.);
            ui.c.text(r(x + 22., y, w, 18.), &format!("{} not fetched, so the sender can't tell you read this.", if l.far == 1 { "One picture".to_string() } else { format!("{} pictures", l.far) }), F(11.8, REG), th.text2, Al::L);
            y += far
        }
        for (i, t) in text.iter().enumerate() {
            let k = y + i as f32 * lh;
            if k + lh < v.y || k > v.bottom() || t.is_empty() { continue }
            let old = t.starts_with('>');
            ui.c.text(r(x, k, w + 20., lh), t, f, if old { th.text2 } else { th.text }, Al::L);
        }
        y += text.len() as f32 * lh;
        if !links.is_empty() {
            ui.c.text(r(x, y + 18., w, 18.), "Links in this message", F(12., SEMI), th.text2, Al::L);
            y += 42.;
            for (i, (t, u)) in links.into_iter().enumerate() {
                let b = r(x, y + i as f32 * 40., w, 36.);
                if b.bottom() < v.y || b.y > v.bottom() { continue }
                let k = ui.click(hid("po-link", i), b);
                if k.hover { ui.c.rr(b, 8., th.text.a(0.05)) }
                let host = u.split('/').nth(2).unwrap_or(u.trim_start_matches("mailto:"));
                ui.c.text(r(b.x + 8., b.y + 3., b.w - 16., 17.), &fit(&crate::tongue::own(t), F(12.8, MED), b.w - 16., false), F(12.8, MED), th.accent, Al::L);
                ui.c.text(r(b.x + 8., b.y + 19., b.w - 16., 14.), &fit(host, F(11., REG), b.w - 16., true), F(11., REG), th.text2, Al::L);
                if k.clicked {
                    if let Some(a) = u.strip_prefix("mailto:") {
                        self.paper = Some(Paper { d: Draft { to: a.split('?').next().unwrap_or(a).into(), ..Default::default() }, bcc: false, sending: false })
                    } else {
                        ui.cx.send(Cmd::Show(Popup::Alert(format!("Open {host}?"), format!("{}\n\nBanks and shops never ask for a password in a letter. If you aren't sure, type the address yourself.", fit(u, F(11.5, REG), 420., true)), "Open".into(), Box::new(Cmd::Uri(u.clone())))))
                    }
                }
            }
        }
        ui.scroll_end(id, v, tot)
    }
    /// Writing a letter, on a sheet over the window.
    fn write(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        ui.c.rect(q, Col::BLACK.a(if th.dark { 0.45 } else { 0.24 }));
        let p = R::center(q.cx(), q.cy(), 760.0f32.min(q.w - 60.), q.h - 70.);
        ui.c.shadow(p, 16., 30., 10., Col::BLACK.a(0.4));
        ui.c.rr(p, 16., th.win);
        ui.c.stroke(p, 16., 0.7, th.text.a(0.12));
        let Some(mut w) = self.paper.take() else { return };
        let from = ui.cx.cfg.mail.get(self.who).cloned().unwrap_or_default();
        ui.c.text(r(p.x, p.y + 14., p.w, 24.), if w.d.reply.is_empty() { "New Letter" } else { "Answer" }, F(14., BOLD), th.text, Al::C);
        let can = !post::all(&w.d).is_empty() && !w.sending;
        let mut go = ui.button(hid("po-send", 0), r(p.right() - 96., p.y + 12., 80., 28.), if w.sending { "Sending…" } else { "Send" }, can) && can;
        let mut away = ui.button(hid("po-drop", 0), r(p.x + 16., p.y + 12., 80., 28.), "Cancel", false);
        let mut y = p.y + 54.;
        let f = F(13.3, REG);
        let line = |ui: &mut Ui, y: &mut f32, t: &str, id: &str, s: &mut String| {
            ui.c.text(r(p.x + 22., *y, 60., 30.), t, f, th.text2, Al::L);
            ui.field(hid(id, 0), r(p.x + 82., *y, p.w - 104. - if id == "po-to" { 60. } else { 0. }, 30.), s, "", f, true);
            ui.c.rect(r(p.x + 22., *y + 32., p.w - 44., 0.6), th.sep);
            *y += 35.
        };
        let y0 = y;
        line(ui, &mut y, "To", "po-to", &mut w.d.to);
        if !w.bcc && w.d.cc.is_empty() {
            let b = r(p.right() - 76., y0, 56., 30.);
            let k = ui.click(hid("po-cc", 0), b);
            ui.c.text(b, "Cc, Bcc", F(12., REG), if k.hover { th.accent } else { th.text2 }, Al::Rt);
            if k.clicked { w.bcc = true }
        } else {
            line(ui, &mut y, "Cc", "po-c", &mut w.d.cc);
            line(ui, &mut y, "Bcc", "po-b", &mut w.d.bcc)
        }
        line(ui, &mut y, "Subject", "po-s", &mut w.d.title);
        let foot = 52. + if w.d.clips.is_empty() { 0. } else { (w.d.clips.len() as f32 / 3.).ceil() * 36. };
        super::sender::paper(ui, hid("po-w", 0), r(p.x + 22., y + 10., p.w - 44., p.bottom() - foot - y - 16.), &mut w.d.text, "Write something nice", F(14.2, REG), 21., true);
        let mut drop = None;
        for (i, (n, b)) in w.d.clips.iter().enumerate() {
            let cw = (p.w - 44.) / 3.;
            let c = r(p.x + 22. + (i % 3) as f32 * cw, p.bottom() - foot + 2. + (i / 3) as f32 * 36., cw - 8., 30.);
            ui.c.rr(c, 8., th.text.a(0.06));
            ui.c.sym_w("paperclip", c.x + 14., c.cy(), 13., th.text2, 2.);
            let t = format!("{n}, {}", crate::plat::size_str(b.len() as u64));
            ui.c.text(r(c.x + 26., c.y, c.w - 50., c.h), &fit(&t, F(11.8, REG), c.w - 50., true), F(11.8, REG), th.text, Al::L);
            if ui.tool(hid("po-un", i), r(c.right() - 25., c.y + 4., 22., 22.), "x", false, false).clicked { drop = Some(i) }
        }
        if let Some(i) = drop { w.d.clips.remove(i); }
        if ui.tool(hid("po-add", 0), r(p.x + 16., p.bottom() - 44., 32., 32.), "paperclip", false, false).clicked { ui.cx.send(Cmd::App("mail-pick".into(), String::new())) }
        ui.c.text(r(p.x + 60., p.bottom() - 44., p.w - 80., 32.), &format!("From {} <{}>", from.name, from.mail), F(11.8, REG), th.text2, Al::Rt);
        if ui.key(Key::Esc) { away = true }
        if ui.i.ctrl && ui.key(Key::Enter) && can { go = true }
        if go {
            w.sending = true;
            self.ask(Do::Send(Box::new(w.d.clone())))
        }
        if away && !w.sending {
            // what was written isn't gone without a word
            if w.d.text.trim().len() > from.name.len() + 3 && w.d.reply.is_empty() { crate::plat::set_clip_text(&w.d.text); self.note = ("Closed. What you wrote is on the clipboard.".into(), 3.) }
            ui.m.focus = 0;
            return;
        }
        self.paper = Some(w)
    }
    /// Adding a mailbox.
    fn door(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let first = ui.cx.cfg.mail.is_empty();
        let mut n = self.new.take().unwrap_or_default();
        let door = self.s.lock().unwrap().door.take();
        if let Some(r) = door {
            self.asking = false;
            match r {
                Ok(()) => {
                    let a = Account { name: n[0].trim().into(), mail: n[1].trim().into(), imap: n[3].trim().into(), smtp: n[4].trim().into() };
                    if crate::vault::put(&format!("mail:{}", a.mail), n[2].as_bytes()) {
                        let l = &mut ui.cx.cfg.mail;
                        l.retain(|x| x.mail != a.mail);
                        l.push(a);
                        let k = l.len() - 1;
                        ui.cx.send(Cmd::ConfigChanged);
                        n[2].clear();
                        self.open(ui.cx, k);
                        return;
                    }
                    self.note = ("Windows couldn't keep the password.".into(), 4.)
                }
                Err(e) => self.note = (e, 6.),
            }
        }
        if first { ui.c.rect(q, th.win) } else { ui.c.rect(q, Col::BLACK.a(if th.dark { 0.45 } else { 0.24 })) }
        let g = post::guess(&n[1]);
        let hint = g.as_ref().map_or("", |g| g.2);
        let known = !g.as_ref().is_none_or(|g| g.0.starts_with("imap.") && n[1].trim().rsplit('@').next().is_some_and(|d| g.0 == format!("imap.{}:993", d.to_lowercase())));
        let p = R::center(q.cx(), q.cy() + 6., 440., 468.);
        if !first {
            ui.c.shadow(p, 16., 30., 10., Col::BLACK.a(0.4));
            ui.c.rr(p, 16., th.win);
            ui.c.stroke(p, 16., 0.7, th.text.a(0.12))
        }
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, "mail", "", "", R::center(p.cx(), p.y + 46., 64., 64.), 1., st, dk);
        ui.c.text(r(p.x, p.y + 84., p.w, 28.), "Add Your Mailbox", F(20., BOLD), th.text, Al::C);
        ui.c.text(r(p.x, p.y + 112., p.w, 18.), "This PC talks with your provider itself. We never see your letters.", F(12., REG), th.text2, Al::C);
        let mut y = p.y + 146.;
        let row = |ui: &mut Ui, y: &mut f32, t: &str, i: usize, s: &mut String, hint: &str| {
            ui.c.text(r(p.x + 28., *y, 92., 30.), t, F(13., REG), th.text, Al::L);
            let b = r(p.x + 124., *y, p.w - 152., 30.);
            let id = hid("po-n", i);
            if i == 2 && ui.m.focus != id && !s.is_empty() {
                let mut dots = "•".repeat(s.chars().count().min(26));
                ui.field(id, b, &mut dots, "", F(13., REG), false);
            } else { ui.field(id, b, s, hint, F(13., REG), false); }
            *y += 38.
        };
        let was = n[1].clone();
        let [a, b, c, d, e] = &mut n;
        row(ui, &mut y, "Your name", 0, a, "Sam Miller");
        row(ui, &mut y, "Address", 1, b, "sam@example.com");
        row(ui, &mut y, "Password", 2, c, "");
        if *b != was { if let Some(g) = post::guess(b) { (*d, *e) = (g.0, g.1) } }
        if !known && g.is_some() {
            row(ui, &mut y, "Incoming", 3, d, "imap.example.com:993");
            row(ui, &mut y, "Outgoing", 4, e, "smtp.example.com:465")
        }
        if !hint.is_empty() {
            ui.c.sym_w("info", p.x + 36., y + 12., 15., th.accent, 2.);
            y += ui.c.para(r(p.x + 52., y + 3., p.w - 84., 16.), hint, F(12., REG), th.text2, 16., 4, Al::L) + 12.
        }
        let ok = !self.asking && n[1].contains('@') && !n[2].is_empty() && n[3].contains('.') && n[4].contains('.');
        let y = y.max(p.y + 380.) + 14.;
        if !first && (ui.button(hid("po-n-no", 0), r(p.x + 28., y, 100., 30.), "Cancel", false) || ui.key(Key::Esc)) {
            n[2].clear();
            if ui.cx.cfg.mail.len() > 1 { self.open(ui.cx, 0) }
            return;
        }
        if (ui.button(hid("po-n-go", 0), r(p.right() - 148., y, 120., 30.), if self.asking { "Asking…" } else { "Sign In" }, ok) || ui.key(Key::Enter)) && ok {
            self.asking = true;
            let a = Account { name: n[0].trim().into(), mail: n[1].trim().into(), imap: n[3].trim().into(), smtp: n[4].trim().into() };
            let (w, s) = (n[2].clone(), self.s.clone());
            std::thread::spawn(move || { let r = Imap::open(&a, &w).map(|mut l| l.bye()); told(&s, |s| s.door = Some(r)) });
        }
        self.new = Some(n)
    }
}
/// Tells Windows that a file came from outside, so that it and our Defender look at it before it opens.
fn mark(p: &Path) {
    #[cfg(windows)]
    let _ = std::fs::write(format!("{}:Zone.Identifier", p.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    #[cfg(not(windows))]
    let _ = p;
}
