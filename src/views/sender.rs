//! iSender's window: conversations, the community, and what keeps people safe. Everything it shows comes from the
//! engine's `View`; everything it wants goes there as a `Do`.
use super::window;
use crate::emoji;
use crate::gfx::*;
use crate::sender::engine::{chat_id, good_name, good_password, number, Chat, Do, Engine, Fate, Msg, Person, Phase, View};
use crate::sender::guard;
use crate::sender::town::{Role, CHANNELS};
use crate::sys::*;
use crate::theme::*;
use crate::ui::*;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use tiny_skia::Pixmap;

pub const HELP: &str = "https://report.cybertip.org";
const FACES: &[&str] = &["👍", "❤️", "😂", "😮", "😢", "🔥"];
const EMOJI: &[&str] = &[
    "😀", "😄", "😁", "😅", "😂", "🤣", "🙂", "😉", "😊", "😍", "🥰", "😘", "😜", "🤪", "🤔", "🤨", "😐", "😶", "🙄", "😏", "😴", "😷", "🤒", "🥳", "😎", "🤓", "😕", "😮", "😳", "🥺", "😢", "😭", "😤", "😡", "🤯", "😱", "🤗", "🫡", "🫠", "💀", "👻", "🤖",
    "👍", "👎", "👌", "✌️", "🤞", "🤙", "👋", "👏", "🙌", "🙏", "💪", "🫶", "👀", "🧠", "❤️", "🧡", "💛", "💚", "💙", "💜", "🖤", "🤍", "💔", "✨", "⭐", "🔥", "🎉", "🎂", "🎁", "🎮", "🎧", "🎵", "⚽", "🏀", "🏆", "🍕", "🍔", "🍩", "☕", "🌈", "☀️", "🌙", "🌊", "🌸", "🐶", "🐱", "🚀", "💻", "✅", "❌", "❓", "❗", "💯",
];
const BLUE: u32 = 0x0a7cff;
const GREEN: u32 = 0x2fb84f;
const TINTS: [(u32, u32); 8] = [(0xff9a5a, 0xf0603a), (0x5ac8fa, 0x2a86e8), (0xb18cff, 0x7a4fe0), (0x5fd08a, 0x25a063), (0xff8fb1, 0xe04a7d), (0xffcf5a, 0xe79a1a), (0x72d6d0, 0x1f9f9f), (0xa9b4c4, 0x6b7789)];
const SIDE: f32 = 286.;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Month and year of birth, out of two fields somebody typed into.
#[derive(Clone, Default)]
pub struct Born {
    pub month: String,
    pub year: String,
}
impl Born {
    pub fn read(&self) -> Result<(i32, u32), &'static str> {
        let m = self.month.trim().to_lowercase();
        let m = m.parse::<u32>().ok().filter(|m| (1..=12).contains(m)).or_else(|| (m.chars().count() >= 3).then(|| MONTHS.iter().position(|x| x.to_lowercase().starts_with(&m)).map(|i| i as u32 + 1)).flatten());
        let y = self.year.trim().parse::<i32>().ok().filter(|y| (1900..=chrono::Datelike::year(&crate::clock::now())).contains(y));
        match (m, y) {
            (Some(m), Some(y)) => Ok((y, m)),
            _ => Err("Please type the month and the year you were born."),
        }
    }
    /// The two fields next to each other.
    pub fn draw(&mut self, ui: &mut Ui, q: R, f: F) -> bool {
        let w = (q.w - 10.) * 0.58;
        let a = ui.field(hid("bo-m", 0), r(q.x, q.y, w, q.h), &mut self.month, "Month of birth", f, false).1;
        let b = ui.field(hid("bo-y", 0), r(q.x + w + 10., q.y, q.w - w - 10., q.h), &mut self.year, "Year", f, false).1;
        if self.year.chars().count() > 4 {
            self.year = self.year.chars().take(4).collect()
        }
        a || b
    }
}
#[derive(Clone, PartialEq, Debug)]
enum Page {
    Chats,
    New,
    Settings,
    Town(usize),
    Reports,
}
#[derive(Clone, PartialEq, Debug)]
enum Sheet {
    Person(String),
    Report(String),
    Block(String),
    Forget(String),
    Title(String),
    Name,
    Password,
    Out,
    Info,
    Pic(String),
    Emoji,
}
/// What was clicked: a message of a conversation, or of a channel.
#[derive(Clone)]
struct Pop {
    msg: Msg,
    chan: Option<usize>,
    at: (f32, f32),
    all: bool,
}
struct Lay {
    w: u32,
    lines: Vec<String>,
    wide: f32,
    big: bool,
}
pub struct Sender {
    pub e: Arc<Engine>,
    page: Page,
    chat: Option<String>,
    chan: usize,
    // ---- signing up and in
    signin: bool,
    name: String,
    born: Born,
    secret: bool,
    pass: String,
    who: String,
    said: Option<(String, f32)>,
    // ---- writing
    find: String,
    ask: String,
    asked: String,
    idle: f32,
    picked: Vec<Person>,
    drafts: HashMap<String, String>,
    reply: Option<Msg>,
    pop: Option<Pop>,
    sheet: Option<Sheet>,
    text: String,
    lay: HashMap<String, Lay>,
    pics: HashMap<String, Option<Rc<Pixmap>>>,
    more: usize,
    /// What was at the bottom, to stay there when something comes in
    low: (String, usize, f32),
    seen: (String, usize),
    town: bool,
    fresh: bool,
    /// Looking around the community without an account
    guest: bool,
    /// Messages of the community that are fine for anybody, by id
    mild: HashMap<String, bool>,
    /// The message that has just come, and how far it has slid in
    new: Option<(String, f32)>,
    bits: Vec<Bit>,
}
/// A piece of confetti, a heart, a snowflake.
struct Bit {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    turn: f32,
    what: std::result::Result<Col, &'static str>,
}
/// Backgrounds for conversations: a name, two colors, and a light in it.
pub const WALLS: &[(&str, u32, u32, u32)] = &[
    ("dawn", 0xffd9c2, 0xf7a6b8, 0xfff1d6),
    ("mint", 0xc9f2de, 0x7cc9c0, 0xf0fff4),
    ("sky", 0xcfe6ff, 0x7fb0f5, 0xffffff),
    ("lilac", 0xe6d9ff, 0xa98bea, 0xffe3f6),
    ("sand", 0xf4ead8, 0xdcbf95, 0xffffff),
    ("ocean", 0x1f6fb5, 0x0b2f5e, 0x4fd0d8),
    ("dusk", 0x5a3a8a, 0x1b1440, 0xff7a90),
    ("night", 0x1c2440, 0x070a16, 0x4a6bff),
];
/// Nothing pressed, nothing typed: what lies under a sheet gets.
fn quiet() -> &'static Input {
    static Q: OnceLock<Input> = OnceLock::new();
    Q.get_or_init(|| Input { mouse: (-9e5, -9e5), focused: true, ..Default::default() })
}
fn tint(k: &str) -> (Col, Col) {
    let t = TINTS[(k.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) >> 5) as usize % TINTS.len()];
    (rgb(t.0), rgb(t.1))
}
fn initials(n: &str) -> String {
    let w: Vec<&str> = n.split_whitespace().filter(|w| w.chars().next().is_some_and(|c| c.is_alphanumeric())).collect();
    match w.as_slice() {
        [] => "?".into(),
        [a] => a.chars().take(1).collect::<String>().to_uppercase(),
        [a, .., b] => (a.chars().take(1).collect::<String>() + b.chars().take(1).collect::<String>().as_str()).to_uppercase(),
    }
}
pub fn face(ui: &mut Ui, key: &str, name: &str, q: R) {
    if key.is_empty() {
        let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
        return ui.cx.icons.app(ui.c, "about", "", "", q, 1., st, dk);
    }
    let (a, b) = tint(key);
    ui.c.rr_grad(q, q.w / 2., a, b, false);
    ui.c.text(q, &initials(name), F(q.w * 0.40, SEMI), Col::WHITE, Al::C);
}
/// Two people in one circle, for groups.
fn faces(ui: &mut Ui, v: &View, c: &Chat, q: R) {
    match c.with.as_slice() {
        [] => {
            ui.c.rr_grad(q, q.w / 2., rgb(0x9aa4b2), rgb(0x6b7484), false);
            ui.c.sym_w("pencil", q.cx(), q.cy(), q.w * 0.42, Col::WHITE, 2.)
        }
        [k] => face(ui, k, &v.name(k), q),
        [a, b, ..] => {
            let s = q.w * 0.66;
            face(ui, b, &v.name(b), r(q.right() - s, q.y, s, s));
            let w = r(q.x, q.bottom() - s, s, s);
            ui.c.circle(w.cx(), w.cy(), s / 2. + 1.5, ui.cx.th.win);
            face(ui, a, &v.name(a), w)
        }
    }
}
fn clock(ui: &Ui, at: i64) -> String {
    let t = crate::clock::at(at);
    t.format(if ui.cx.cfg.clock_24h { "%H:%M" } else { "%-I:%M %p" }).to_string()
}
/// "Today", "Yesterday", a weekday, or the date.
fn day(at: i64) -> String {
    let t = crate::clock::at(at);
    match (crate::clock::now().date() - t.date()).num_days() {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => t.format("%A").to_string(),
        _ => t.format("%b %-d, %Y").to_string(),
    }
}
fn short(ui: &Ui, at: i64) -> String {
    match day(at).as_str() {
        "Today" => clock(ui, at),
        d => d.split(',').next().unwrap_or("").to_string(),
    }
}
/// The first address in a text.
fn link(s: &str) -> Option<String> {
    s.split_whitespace().find(|w| (w.starts_with("https://") || w.starts_with("http://")) && w.len() > 10).map(|w| w.trim_end_matches(['.', ',', ')', '!', '?', '"', '\'']).to_string())
}
/// Where a text breaks into lines, as ranges of its characters.
fn flow(ch: &[char], f: F, w: f32) -> Vec<(usize, usize)> {
    let _as_is = crate::tongue::as_is();
    let mut out = vec![];
    let mut a = 0;
    let wide = |a: usize, b: usize| measure(&ch[a..b].iter().collect::<String>(), f);
    loop {
        let end = ch[a..].iter().position(|c| *c == '\n').map_or(ch.len(), |i| a + i);
        while wide(a, end) > w {
            // the last word that fits, or as many letters as do
            let (mut lo, mut hi) = (a + 1, end);
            while lo < hi {
                let m = (lo + hi + 1) / 2;
                if wide(a, m) <= w { lo = m } else { hi = m - 1 }
            }
            let cut = ch[a..lo].iter().rposition(|c| *c == ' ').map_or(lo, |i| a + i + 1);
            out.push((a, cut));
            a = cut
        }
        out.push((a, end));
        if end >= ch.len() {
            return out;
        }
        a = end + 1
    }
}
/// Writing on several lines. Enter sends, Shift and Enter begins a new line. Gives back whether to send.
fn area(ui: &mut Ui, id: u64, q: R, s: &mut String, hint: &str, f: F, lh: f32) -> bool {
    paper(ui, id, q, s, hint, f, lh, false)
}
/// The same for whole letters, where Enter is a new line.
#[allow(clippy::too_many_arguments)]
pub(super) fn paper(ui: &mut Ui, id: u64, q: R, s: &mut String, hint: &str, f: F, lh: f32, long: bool) -> bool {
    let hint = crate::tongue::tr(hint);
    let _as_is = crate::tongue::as_is();
    let th = ui.cx.th.clone();
    let resp = ui.click(id, q);
    let mut ch: Vec<char> = s.chars().collect();
    let lines = flow(&ch, f, q.w);
    let line_at = |i: usize, l: &[(usize, usize)]| l.iter().rposition(|x| x.0 <= i).unwrap_or(0);
    let rows = (q.h / lh).floor().max(1.) as usize;
    let first = |caret: usize, l: &[(usize, usize)]| (line_at(caret, l) + 1).saturating_sub(rows).min(l.len().saturating_sub(rows));
    let spot = |l: (usize, usize), x: f32, ch: &[char]| (l.0..=l.1).min_by(|a, b| (measure(&ch[l.0..*a].iter().collect::<String>(), f) - x).abs().total_cmp(&(measure(&ch[l.0..*b].iter().collect::<String>(), f) - x).abs())).unwrap_or(l.0);
    if resp.down {
        ui.m.focus = id;
        ui.m.sel_all = resp.dbl;
        let n = first(ui.m.caret.min(ch.len()), &lines) + ((ui.i.mouse.1 - q.y) / lh).max(0.) as usize;
        ui.m.caret = spot(lines[n.min(lines.len() - 1)], ui.i.mouse.0 - q.x, &ch)
    }
    let on = ui.m.focus == id;
    let mut send = false;
    if on {
        ui.m.caret = ui.m.caret.min(ch.len());
        let wipe = |ch: &mut Vec<char>, m: &mut Mem| {
            if std::mem::take(&mut m.sel_all) {
                ch.clear();
                m.caret = 0;
                return true;
            }
            false
        };
        let put = |ch: &mut Vec<char>, m: &mut Mem, c: char| {
            if ch.len() < if long { 100_000 } else { 4000 } {
                ch.insert(m.caret, c);
                m.caret += 1
            }
        };
        for k in ui.i.keys.clone() {
            let l = flow(&ch, f, q.w);
            let n = line_at(ui.m.caret, &l);
            let x = measure(&ch[l[n].0..ui.m.caret.clamp(l[n].0, l[n].1.max(l[n].0))].iter().collect::<String>(), f);
            match k {
                Key::Enter if ui.i.shift || long => {
                    wipe(&mut ch, ui.m);
                    put(&mut ch, ui.m, '\n')
                }
                Key::Enter => send = true,
                Key::Back => {
                    if !wipe(&mut ch, ui.m) && ui.m.caret > 0 {
                        let before: String = ch[..ui.m.caret].iter().collect();
                        let n = emoji::pieces(&before).last().map_or(1, |p| p.chars().count());
                        ch.drain(ui.m.caret - n..ui.m.caret);
                        ui.m.caret -= n
                    }
                }
                Key::Del => {
                    if !wipe(&mut ch, ui.m) && ui.m.caret < ch.len() {
                        let after: String = ch[ui.m.caret..].iter().collect();
                        let n = emoji::pieces(&after).first().map_or(1, |p| p.chars().count());
                        ch.drain(ui.m.caret..ui.m.caret + n);
                    }
                }
                Key::Left => ui.m.caret -= if ui.m.caret > 0 { emoji::pieces(&ch[..ui.m.caret].iter().collect::<String>()).last().map_or(1, |p| p.chars().count()) } else { 0 },
                Key::Right => ui.m.caret += emoji::pieces(&ch[ui.m.caret..].iter().collect::<String>()).first().map_or(0, |p| p.chars().count()),
                Key::Up if n > 0 => ui.m.caret = spot(l[n - 1], x, &ch),
                Key::Down if n + 1 < l.len() => ui.m.caret = spot(l[n + 1], x, &ch),
                Key::Home => ui.m.caret = l[n].0,
                Key::End => ui.m.caret = l[n].1,
                Key::Cmd('a') => {
                    ui.m.sel_all = !ch.is_empty();
                    continue;
                }
                Key::Cmd('c') | Key::Cmd('x') if ui.m.sel_all => {
                    crate::plat::set_clip_text(&ch.iter().collect::<String>());
                    if k == Key::Cmd('c') {
                        continue;
                    }
                    wipe(&mut ch, ui.m);
                }
                Key::Cmd('v') => {
                    if let Some(t) = crate::plat::clip_text() {
                        wipe(&mut ch, ui.m);
                        t.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).for_each(|c| put(&mut ch, ui.m, c))
                    }
                }
                _ => continue,
            }
            ui.m.sel_all = false
        }
        for c in ui.i.text.chars().filter(|c| !c.is_control()) {
            wipe(&mut ch, ui.m);
            put(&mut ch, ui.m, c)
        }
        *s = ch.iter().collect();
        ui.m.blink = true
    }
    let lines = flow(&ch, f, q.w);
    let caret = if on { ui.m.caret.min(ch.len()) } else { 0 };
    let top = if on { first(caret, &lines) } else { 0 };
    if s.is_empty() {
        ui.c.text(r(q.x, q.y, q.w, lh), &hint, f, th.text3, Al::L);
    }
    for (i, l) in lines.iter().enumerate().skip(top).take(rows) {
        let b = r(q.x, q.y + (i - top) as f32 * lh, q.w, lh);
        let t: String = ch[l.0..l.1].iter().collect();
        if on && ui.m.sel_all {
            ui.c.rr(r(b.x, b.y, measure(&t, f), lh), 2., th.mark)
        }
        ui.c.text_at(b.x, b.cy() + f.0 * 0.364, &t, f, th.text);
        if on && !ui.m.sel_all && line_at(caret, &lines) == i && crate::clock::millis() / 530 % 2 == 0 {
            let x = b.x + measure(&ch[l.0..caret.min(l.1)].iter().collect::<String>(), f);
            ui.c.rect(r(x, b.y + 1.5, 1.5, lh - 3.), th.accent)
        }
    }
    send
}
fn rows(s: &str, f: F, w: f32) -> usize {
    let _as_is = crate::tongue::as_is();
    flow(&s.chars().collect::<Vec<_>>(), f, w).len()
}

impl Sender {
    pub const SIZE: (f32, f32) = (980., 660.);
    pub fn new(e: Arc<Engine>, what: &str) -> Sender {
        let mut s = Sender {
            e, page: Page::Chats, chat: None, chan: 2, signin: false, guest: false, mild: Default::default(), name: String::new(), born: Default::default(), secret: false, pass: String::new(), who: String::new(), said: None, find: String::new(), ask: String::new(), asked: String::new(), idle: 0., picked: vec![], drafts: Default::default(), reply: None, pop: None,
            sheet: None, text: String::new(), lay: Default::default(), pics: Default::default(), more: 120, low: Default::default(), seen: Default::default(), town: false, fresh: true, new: None, bits: vec![],
        };
        s.go(what);
        s
    }
    /// A place in the window: a conversation, "town", "settings", "reports", "new".
    pub fn go(&mut self, what: &str) {
        match what {
            "" => {}
            "town" => self.page = Page::Town(self.chan),
            "settings" => self.page = Page::Settings,
            "reports" => self.page = Page::Reports,
            "new" => self.page = Page::New,
            c => self.open(c),
        }
        if let Some(n) = what.strip_prefix("town:").and_then(|n| n.parse().ok()) {
            self.chan = n;
            self.page = Page::Town(n)
        }
    }
    fn open(&mut self, c: &str) {
        (self.page, self.chat) = (Page::Chats, Some(c.into()));
        (self.reply, self.pop, self.more) = (None, None, 120);
        self.low = Default::default();
        self.fresh = true
    }
    /// Shows a state for a picture.
    pub fn show(&mut self, what: &str, v: &View) {
        match what {
            "info" => self.sheet = Some(Sheet::Info),
            "person" => self.sheet = v.chats.first().map(|c| Sheet::Person(c.with[0].clone())),
            "report" => self.sheet = v.chats.first().map(|c| Sheet::Report(c.with[0].clone())),
            "emoji" => self.sheet = Some(Sheet::Emoji),
            "signin" => self.signin = true,
            "guest" => {
                self.guest = true;
                self.page = Page::Town(self.chan)
            }
            "pop" => self.pop = v.chats.first().and_then(|c| c.msgs.iter().rev().find(|m| m.from == v.me.key)).map(|m| Pop { msg: m.clone(), chan: None, at: (700., 300.), all: false }),
            _ => {}
        }
    }
    /// Whether this conversation is being looked at, so it needs no notification.
    pub fn watching(&self, c: &str) -> bool {
        self.page == Page::Chats && self.chat.as_deref() == Some(c)
    }
    /// The conversation that is open.
    pub fn watched(&self) -> Option<String> {
        self.chat.clone().filter(|_| self.page == Page::Chats)
    }
    fn err(&mut self, s: &str) {
        self.said = Some((s.into(), 7.))
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let e = self.e.clone();
        let mut g = e.view.lock().unwrap();
        if let Some(s) = g.error.take() {
            self.err(&s)
        }
        let v: &View = &g;
        // the community is listened to only while somebody looks at it
        self.guest &= v.phase != Phase::Ready;
        let town = (v.phase == Phase::Ready || self.guest) && matches!(self.page, Page::Town(_));
        if town != self.town {
            self.town = town;
            self.e.send(Do::Town(town))
        }
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let real = ui.i;
        let over = self.sheet.is_some() || self.pop.is_some() || v.phase == Phase::Ready && (v.codes.is_some() || v.warn.is_some() || v.born.is_none());
        if over {
            ui.i = quiet()
        }
        let top = r(q.x, q.y, q.w, 52.);
        match v.phase {
            Phase::Ready => self.main(ui, q, v),
            _ if self.guest => self.main(ui, q, v),
            p => self.welcome(ui, q, v, p),
        }
        if over {
            ui.i = real;
            ui.c.rect(q, Col::BLACK.a(if self.pop.is_some() { 0.06 } else { 0.28 }));
            if v.born.is_none() {
                self.ask_born(ui, q)
            } else if v.codes.is_some() {
                self.codes(ui, q, v)
            } else if v.warn.is_some() {
                self.warn(ui, q, v)
            } else if self.sheet.is_some() {
                self.sheet(ui, q, v)
            } else {
                self.popover(ui, q, v)
            }
        }
        self.toast(ui, q);
        let (_, rr) = ui.button_room(true);
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.key(Key::Cmd('w')) {
            return 1;
        }
        if ui.i.pressed && ui.m.active == 0 && top.has(ui.i.mouse) && !over {
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    /// What went wrong, for a few seconds.
    fn toast(&mut self, ui: &mut Ui, q: R) {
        let Some((s, t)) = &mut self.said else { return };
        *t -= ui.dt.min(0.5);
        ui.m.blink = true;
        let l = wrap(s, F(13., MED), 420., 3);
        let w = l.iter().map(|x| measure(x, F(13., MED))).fold(0., f32::max) + 62.;
        let b = R::center(q.cx(), q.bottom() - 96., w, 22. + l.len() as f32 * 18.);
        ui.c.shadow(b, 12., 20., 4., Col::BLACK.a(0.3));
        ui.c.rr(b, 12f32.min(ui.cx.th.ctl_r + 6.), rgb(0x2a2a2e));
        ui.c.sym_w("circle-alert", b.x + 22., b.cy(), 17., rgb(0xffb340), 2.2);
        for (i, x) in l.iter().enumerate() {
            ui.c.text(r(b.x + 42., b.y + 11. + i as f32 * 18., w, 18.), x, F(13., MED), Col::WHITE, Al::L);
        }
        if ui.click(hid("sd-er", 0), b).clicked || *t <= 0. {
            self.said = None
        }
    }

    // ---------------------------------------------------------------- the account

    fn welcome(&mut self, ui: &mut Ui, q: R, v: &View, p: Phase) {
        let th = ui.cx.th.clone();
        let f = F(14., REG);
        let w = 340.;
        let x = q.cx() - w / 2.;
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        let hello = crate::sender::pics::key("welcome").unwrap_or("isender".into());
        let logo = |ui: &mut Ui, y: f32| ui.cx.icons.app(ui.c, &hello, "iSender", "", R::center(q.cx(), y, 84., 84.), 1., st, dk);
        if self.fresh {
            self.fresh = false;
            if self.name.is_empty() {
                let u = ui.cx.cfg.user_name.trim().to_string();
                self.name = good_name(if u.is_empty() { &ui.cx.sys.host.user } else { &u }).unwrap_or_default()
            }
        }
        if let Some(b) = &v.busy {
            logo(ui, q.cy() - 70.);
            ui.c.text(r(q.x, q.cy(), q.w, 26.), &format!("{b}…"), F(17., SEMI), th.text, Al::C);
            ui.c.text(r(q.x, q.cy() + 28., q.w, 20.), "This takes a moment.", F(13., REG), th.text2, Al::C);
            ui.m.blink = true;
            return;
        }
        if p == Phase::Locked && !self.signin {
            logo(ui, q.cy() - 110.);
            ui.c.text(r(q.x, q.cy() - 44., q.w, 30.), &format!("Welcome back, {}", v.me.name), F(22., SEMI), th.text, Al::C);
            let ok = secret(ui, hid("sd-un", 0), r(x, q.cy() + 6., w, 36.), &mut self.pass, "Password", f);
            if ui.button(hid("sd-ub", 0), r(x, q.cy() + 54., w, 34.), "Open iSender", true) || ok {
                self.e.send(Do::Unlock(std::mem::take(&mut self.pass)))
            }
            if text_link(ui, hid("sd-ul", 0), q.cx(), q.cy() + 112., "Forgot your password? Use a backup code") {
                self.signin = true
            }
            return;
        }
        if self.signin {
            logo(ui, q.y + 130.);
            ui.c.text(r(q.x, q.y + 186., q.w, 30.), "Good to see you again", F(23., SEMI), th.text, Al::C);
            ui.c.para(r(q.cx() - 210., q.y + 220., 420., 19.), "Type your name with its number and your password. A backup code or the key from your backup file is enough by itself.", F(13., REG), th.text2, 19., 3, Al::C);
            let a = ui.field(hid("sd-iw", 0), r(x, q.y + 286., w, 36.), &mut self.who, "Name with number, like xemp#4821", f, false).1;
            let b = secret(ui, hid("sd-ip", 0), r(x, q.y + 332., w, 36.), &mut self.pass, "Password, backup code or key", f);
            if ui.button(hid("sd-ib", 0), r(x, q.y + 384., w, 34.), "Sign In", true) || a || b {
                let p = self.pass.trim().to_string();
                if p.is_empty() {
                    self.err("The password or a backup code is missing.")
                } else if p.starts_with("nsec1") {
                    self.pass.clear();
                    self.e.send(Do::EnterKey(p))
                } else {
                    self.pass.clear();
                    self.e.send(Do::Enter(self.who.clone(), p))
                }
            }
            if text_link(ui, hid("sd-il", 0), q.cx(), q.y + 444., if p == Phase::Locked { "Back" } else { "I'm new here" }) {
                self.signin = false
            }
            return;
        }
        let y = q.y + 24.;
        logo(ui, y + 84.);
        ui.c.text(r(q.x, y + 140., q.w, 34.), "Hello, what should we call you?", F(25., SEMI), th.text, Al::C);
        ui.c.text(r(q.x, y + 176., q.w, 20.), "No email, no phone number. Your name gets a number that belongs only to you.", F(13., REG), th.text2, Al::C);
        let mut ok = ui.field(hid("sd-n", 0), r(x, y + 216., w, 36.), &mut self.name, "Your name", f, false).1;
        ok |= self.born.draw(ui, r(x, y + 262., w, 36.), f);
        ui.c.para(r(x, y + 303., w, 15.), "It stays on this PC and keeps younger people safe. Nobody else sees it.", F(11.2, REG), th.text2, 15., 2, Al::C);
        let t = r(x, y + 336., w, 30.);
        ui.c.text(t, "Protect it with a password", F(13.5, REG), th.text, Al::L);
        if ui.toggle(hid("sd-t", 0), t.right(), t.cy(), self.secret) {
            self.secret = !self.secret
        }
        let mut y = t.bottom() + 6.;
        if self.secret {
            ok |= secret(ui, hid("sd-p", 0), r(x, y, w, 36.), &mut self.pass, "Four random words, or ten letters with numbers", f);
            y += 44.
        }
        if ui.button(hid("sd-j", 0), r(x, y + 10., w, 36.), "Continue", true) || ok {
            let n = good_name(&self.name);
            let p = if self.secret { good_password(&self.pass) } else { Ok(()) };
            match (n, p, self.born.read()) {
                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => self.err(e),
                (Ok(n), _, Ok(b)) if guard::age(b.0, b.1) >= guard::LEAST => {
                    let p = if self.secret { std::mem::take(&mut self.pass) } else { String::new() };
                    self.e.send(Do::Join(n, p, b))
                }
                _ => self.err("iSender is for people of 13 and older. Everything else in SimpleOS is yours all the same."),
            }
        }
        if text_link(ui, hid("sd-l", 0), q.cx(), y + 72., "I already have an account") {
            self.signin = true
        }
        if text_link(ui, hid("sd-g", 0), q.cx(), y + 98., "Just look around the community") {
            self.guest = true;
            self.page = Page::Town(self.chan)
        }
    }
    fn ask_born(&mut self, ui: &mut Ui, q: R) {
        let b = card(ui, q, 380., 214.);
        let th = ui.cx.th.clone();
        ui.c.text(r(b.x, b.y + 22., b.w, 24.), "When were you born?", F(17., SEMI), th.text, Al::C);
        ui.c.para(r(b.x + 30., b.y + 50., b.w - 60., 17.), "It stays on this PC and keeps younger people safe. Nobody else sees it.", F(12.5, REG), th.text2, 17., 3, Al::C);
        let ok = self.born.draw(ui, r(b.x + 30., b.y + 98., b.w - 60., 34.), F(13.5, REG));
        if ui.button(hid("sd-bo", 0), r(b.x + 30., b.y + 150., b.w - 60., 34.), "Continue", true) || ok {
            match self.born.read() {
                Ok((y, m)) => self.e.send(Do::Born(y, m)),
                Err(e) => self.err(e),
            }
        }
    }
    fn codes(&mut self, ui: &mut Ui, q: R, v: &View) {
        let Some((l, at)) = &v.codes else { return };
        let th = ui.cx.th.clone();
        let b = card(ui, q, 500., 408.);
        ui.c.sym_w("key-round", b.cx(), b.y + 40., 32., th.accent, 1.9);
        ui.c.text(r(b.x, b.y + 64., b.w, 28.), "Your backup codes", F(20., SEMI), th.text, Al::C);
        let t = if at.is_empty() { "Write these down. If you lose this computer or forget your password, one of them gets you back in.".to_string() } else { "They were saved to your Downloads folder. If you lose this computer or forget your password, one of them gets you back in.".into() };
        ui.c.para(r(b.x + 50., b.y + 96., b.w - 100., 18.), &t, F(13., REG), th.text2, 18., 3, Al::C);
        let g = r(b.x + 36., b.y + 148., b.w - 72., 124.);
        ui.c.rr(g, 10f32.min(th.pane_r + 4.), th.ctl);
        for (i, c) in l.iter().enumerate() {
            let x = g.x + 14. + (i % 2) as f32 * (g.w / 2.);
            ui.c.text(r(x, g.y + 10. + (i / 2) as f32 * 27., g.w / 2. - 18., 24.), c, F(11., MONO), th.text, Al::L);
        }
        ui.c.para(r(b.x + 40., b.y + 282., b.w - 80., 16.), "Whoever has this file can read your messages and write as you. Move it somewhere safe, like a USB stick.", F(11.8, REG), th.text2, 16., 2, Al::C);
        let y = b.bottom() - 58.;
        let w = (b.w - 72. - 20.) / 3.;
        if !at.is_empty() && ui.button(hid("sd-c1", 0), r(b.x + 36., y, w, 34.), "Show File", false) {
            if let Some(p) = std::path::Path::new(at).parent() {
                ui.cx.send(Cmd::Finder(p.to_string_lossy().into()))
            }
        }
        if ui.button(hid("sd-c2", 0), r(b.x + 46. + w, y, w, 34.), "Copy", false) {
            ui.cx.send(Cmd::CopyText(l.join("\n")))
        }
        if ui.button(hid("sd-c3", 0), r(b.x + 56. + 2. * w, y, w, 34.), "Done", true) {
            self.e.send(Do::CodesSeen)
        }
    }

    // ---------------------------------------------------------------- everyday

    fn main(&mut self, ui: &mut Ui, q: R, v: &View) {
        let th = ui.cx.th.clone();
        let s = window::sidebar(ui, q, SIDE);
        self.side(ui, q, s, v);
        let c = r(q.x + SIDE + if th.sidebar == Sidebar::Floating { 8. } else { 0. }, q.y, q.w - SIDE - if th.sidebar == Sidebar::Floating { 8. } else { 0. }, q.h);
        // the first conversation, so the window doesn't begin with nothing
        if self.page == Page::Chats && !self.chat.as_ref().is_some_and(|c| v.chats.iter().any(|x| x.id == *c)) {
            self.chat = order(v).iter().find(|c| !c.request).or(order(v).first()).map(|c| c.id.clone())
        }
        match self.page.clone() {
            Page::Chats => match self.chat.as_ref().and_then(|c| v.chats.iter().find(|x| x.id == *c)) {
                Some(x) => self.talk(ui, c, v, x),
                None => self.nobody(ui, c, v),
            },
            Page::New => self.begin(ui, c, v),
            Page::Settings => self.settings(ui, c, v),
            Page::Town(i) => self.channel(ui, c, v, i),
            Page::Reports => self.reports(ui, c, v),
        }
    }
    fn head(&self, ui: &mut Ui, c: R) -> (R, f32) {
        let th = ui.cx.th.clone();
        let t = r(c.x, c.y, c.w, 52.);
        ui.c.rect(r(t.x, t.bottom() - 0.7, t.w, 0.7), th.sep);
        (t, t.right() - ui.button_room(true).1 - 10.)
    }
    fn nobody(&mut self, ui: &mut Ui, c: R, v: &View) {
        let th = ui.cx.th.clone();
        self.head(ui, c);
        ui.c.sym_w("message-circle", c.cx(), c.cy() - 84., 52., th.text3, 1.4);
        ui.c.text(r(c.x, c.cy() - 40., c.w, 28.), "Say hello to somebody", F(20., SEMI), th.text, Al::C);
        ui.c.para(r(c.cx() - 200., c.cy() - 6., 400., 19.), &format!("Friends find you as {}. Give them that name, or your code from the settings.", v.me.handle()), F(13., REG), th.text2, 19., 3, Al::C);
        if ui.button(hid("sd-e1", 0), r(c.cx() - 160., c.cy() + 50., 154., 34.), "New Message", true) {
            self.page = Page::New
        }
        if ui.button(hid("sd-e2", 0), r(c.cx() + 6., c.cy() + 50., 154., 34.), "Copy My Name", false) {
            ui.cx.send(Cmd::CopyText(v.me.handle()))
        }
    }
    fn side(&mut self, ui: &mut Ui, q: R, s: R, v: &View) {
        let th = ui.cx.th.clone();
        let (lr, _) = ui.button_room(true);
        let y = q.y;
        if lr == 0. {
            ui.c.text(r(s.x + 16., y, 150., 52.), "iSender", F(15., BOLD), th.text, Al::L);
        }
        if !self.guest && ui.tool(hid("sd-new", 0), r(s.right() - 40., y + 12., 28., 28.), "square-pen", self.page == Page::New, false).clicked {
            (self.page, self.pop) = (Page::New, None);
            self.picked.clear();
            ui.m.focus = hid("sd-to", 0)
        }
        let town = matches!(self.page, Page::Town(_) | Page::Reports);
        let g = r(s.x + 12., y + 54., s.w - 24., 28.);
        if let Some(i) = ui.segmented(hid("sd-tab", 0), g, &["Chats", "Community"], town as usize, false) {
            self.page = if i == 0 { Page::Chats } else { Page::Town(self.chan) };
            // conversations need an account
            self.guest &= i == 1;
            self.fresh = true
        }
        let foot = 56.;
        let mut l = r(s.x, g.bottom() + 8., s.w, s.bottom() - g.bottom() - 8. - foot);
        if town {
            self.channels(ui, l, v)
        } else {
            let f = r(s.x + 12., l.y, s.w - 24., 28.);
            ui.c.rr(f, th.side_search_r.min(14.), th.ctl);
            ui.c.sym_w("search", f.x + 14., f.cy(), 13., th.text2, 2.2);
            ui.field(hid("sd-f", 0), r(f.x + 22., f.y, f.w - 26., f.h), &mut self.find, "Search", F(12.8, REG), true);
            l = r(l.x, l.y + 36., l.w, l.h - 36.);
            self.list(ui, l, v)
        }
        // ---- myself
        let b = r(s.x, s.bottom() - foot, s.w, foot);
        ui.c.rect(r(b.x + 12., b.y, b.w - 24., 0.7), th.sep);
        if self.guest {
            if ui.button(hid("sd-gj", 0), r(b.x + 14., b.y + 12., b.w - 28., 32.), "Create an Account", true) {
                (self.guest, self.page, self.fresh) = (false, Page::Chats, true)
            }
            return;
        }
        face(ui, &v.me.key, &v.me.name, r(b.x + 14., b.y + 11., 34., 34.));
        let up = v.relays.iter().any(|r| r.1) || v.relays.is_empty() && v.ticks == 0;
        ui.c.circle(b.x + 45., b.y + 42., 5.5, th.win);
        ui.c.circle(b.x + 45., b.y + 42., 4., if up { rgb(0x34c759) } else { rgb(0xffa52a) });
        ui.c.text(r(b.x + 58., b.y + 11., b.w - 106., 17.), &v.me.handle(), F(13., SEMI), th.text, Al::L);
        ui.c.text(r(b.x + 58., b.y + 28., b.w - 106., 15.), if up { "Connected" } else { "Connecting…" }, F(11.2, REG), th.text2, Al::L);
        if ui.tool(hid("sd-set", 0), r(b.right() - 42., b.y + 14., 28., 28.), "settings", self.page == Page::Settings, false).clicked {
            self.page = Page::Settings
        }
    }
    fn list(&mut self, ui: &mut Ui, l: R, v: &View) {
        let th = ui.cx.th.clone();
        let t = self.find.trim().to_lowercase();
        let all: Vec<&Chat> = order(v).into_iter().filter(|c| t.is_empty() || v.title(c).to_lowercase().contains(&t) || c.msgs.iter().any(|m| !v.covered(m) && m.text.to_lowercase().contains(&t))).collect();
        let (ask, rest): (Vec<&Chat>, Vec<&Chat>) = all.into_iter().partition(|c| c.request);
        let rh = 62.;
        let tot = rest.len() as f32 * rh + if ask.is_empty() { 0. } else { 30. + ask.len() as f32 * rh } + 10.;
        let id = hid("sd-sc", 0);
        let off = ui.scroll_begin(id, l, tot);
        let mut y = l.y + 2. - off;
        if v.chats.is_empty() {
            ui.c.text(r(l.x, l.y + 40., l.w, 20.), "No conversations yet", F(13., REG), th.text2, Al::C);
        }
        for (n, part) in [ask, rest].iter().enumerate() {
            if n == 0 && !part.is_empty() {
                ui.c.text(r(l.x + 18., y, l.w, 26.), "Message requests", F(11.5, SEMI), th.text2, Al::L);
                y += 26.
            }
            for c in part {
                let b = r(l.x + 8., y, l.w - 16., rh - 2.);
                y += rh;
                if b.bottom() < l.y || b.y > l.bottom() {
                    continue;
                }
                let resp = ui.click(hid(&c.id, 910), b);
                let on = self.page == Page::Chats && self.chat.as_ref() == Some(&c.id);
                if on || resp.hover {
                    ui.c.rr(b, th.item_r.clamp(0., 12.), if on { th.accent } else { th.hover })
                }
                let ink = if on { Col::WHITE } else { th.text };
                faces(ui, v, c, r(b.x + 20., b.y + 9., 42., 42.));
                if c.unread > 0 {
                    ui.c.circle(b.x + 10., b.cy(), 5., if on { Col::WHITE } else if c.muted { th.text3 } else { th.accent })
                }
                let x = b.x + 72.;
                let last = c.msgs.last();
                let tm = last.map_or(String::new(), |m| short(ui, m.at));
                let tw = ui.c.text(r(x, b.y + 9., b.right() - x - 8., 17.), &tm, F(11., REG), ink.a(0.62), Al::Rt);
                let mut room = b.right() - x - tw - 16.;
                for (is, sy) in [(c.pinned, "pin"), (c.muted, "bell-off")] {
                    if is {
                        ui.c.sym_w(sy, x + room - 4., b.y + 18., 11., ink.a(0.5), 2.2);
                        room -= 16.
                    }
                }
                ui.c.text(r(x, b.y + 9., room, 17.), &crate::tongue::own(&v.title(c)), F(13.5, SEMI), ink, Al::L);
                let line = last.map_or(String::new(), |m| {
                    let who = if m.from == v.me.key { "You".to_string() } else { v.name(&m.from) };
                    if v.covered(m) { "Hidden message".into() } else if m.note { format!("{who} {}", crate::tongue::own(&m.text)) } else {
                        let t = if m.pic.is_some() && m.text.is_empty() { "Picture".to_string() } else { crate::tongue::own(&m.text.replace('\n', " ")).into_owned() };
                        if m.from == v.me.key || c.with.len() > 1 { format!("{who}: {t}") } else { t }
                    }
                });
                ui.c.text(r(x, b.y + 28., b.right() - x - 10., 17.), &fit(&line, F(12.3, REG), b.right() - x - 10., false), F(12.3, REG), ink.a(0.66), Al::L);
                if resp.clicked {
                    self.open(&c.id.clone());
                    ui.m.focus = hid("sd-w", 0)
                }
            }
        }
        ui.scroll_end(id, l, tot)
    }

    // ---------------------------------------------------------------- a conversation

    fn lay<'a>(&'a mut self, m: &Msg, w: f32) -> &'a Lay {
        let k = w as u32;
        if !self.lay.get(&m.id).is_some_and(|l| l.w == k) {
            if self.lay.len() > 3000 {
                self.lay.clear()
            }
            let big = emoji::only(&m.text).is_some_and(|n| n <= 3);
            let f = if big { F(40., REG) } else { F(14., REG) };
            let lines = wrap(&crate::tongue::own(&m.text), f, w, 600);
            let wide = lines.iter().map(|l| measure(l, f)).fold(0., f32::max);
            self.lay.insert(m.id.clone(), Lay { w: k, lines, wide, big });
        }
        &self.lay[&m.id]
    }
    fn pic(&mut self, v: &View, n: &str) -> Option<Rc<Pixmap>> {
        if let Some(Some(p)) = self.pics.get(n) {
            return Some(p.clone());
        }
        let p = v.picture(n).and_then(|b| decode(&b, 1100)).map(Rc::new);
        if self.pics.len() > 24 {
            self.pics.clear()
        }
        self.pics.insert(n.into(), p.clone());
        p
    }
    fn talk(&mut self, ui: &mut Ui, c: R, v: &View, x: &Chat) {
        let th = ui.cx.th.clone();
        // ---- whom it is with
        let (t, right) = self.head(ui, c);
        let one = (x.with.len() == 1).then(|| x.with[0].clone());
        faces(ui, v, x, r(t.x + 16., t.y + 10., 32., 32.));
        let hb = r(t.x + 10., t.y + 6., (right - t.x - 60.).min(420.), 40.);
        let sub = match &one {
            Some(k) if v.blocked.contains(k) => "Blocked".to_string(),
            Some(k) => v.people.get(k).map_or(format!("#{}", number(k)), |p| p.handle()) + if v.friend(k) { "" } else { "  ·  not a friend yet" },
            None if x.with.is_empty() => "Only you can read this".into(),
            None => format!("{} people", x.with.len() + 1),
        };
        ui.c.text(r(t.x + 58., t.y + 9., right - t.x - 110., 18.), &crate::tongue::own(&v.title(x)), F(14., SEMI), th.text, Al::L);
        ui.c.text(r(t.x + 58., t.y + 27., right - t.x - 110., 15.), &if x.fade > 0 { format!("{sub}  ·  messages disappear") } else { sub }, F(11.3, REG), th.text2, Al::L);
        let hr = ui.click(hid("sd-hd", 0), hb);
        if ui.tool(hid("sd-in", 0), r(right - 34., t.y + 12., 28., 28.), "info", false, false).clicked || hr.clicked {
            self.sheet = Some(Sheet::Info)
        }
        // ---- the place to write
        let key = x.id.clone();
        let f = F(14., REG);
        let lh = 19.;
        let blocked = one.as_ref().is_some_and(|k| v.blocked.contains(k));
        let mut draft = self.drafts.remove(&key).unwrap_or_default();
        let aw = c.w - 150.;
        let n = rows(&draft, f, aw).min(6) as f32;
        let quote = self.reply.is_some() as u8 as f32 * 34.;
        let foot = if x.request { 112. } else if !v.held.is_empty() || blocked { 66. } else { 28. + n * lh + quote };
        let b = r(c.x, c.bottom() - foot, c.w, foot);
        let body = r(c.x, t.bottom(), c.w, b.y - t.bottom());
        self.messages(ui, body, v, x);
        self.fly(ui, body);
        ui.c.rect(r(b.x, b.y, b.w, 0.7), th.sep);
        if x.request {
            let who = v.name(x.msgs.iter().find(|m| m.from != v.me.key).map_or("", |m| m.from.as_str()));
            ui.c.text(r(b.x, b.y + 14., b.w, 20.), &format!("{who} would like to write to you"), F(14., SEMI), th.text, Al::C);
            ui.c.text(r(b.x, b.y + 34., b.w, 18.), "They can't see that you have read this until you accept.", F(12., REG), th.text2, Al::C);
            let w = 116.;
            let x0 = b.cx() - (w * 3. + 20.) / 2.;
            if ui.button(hid("sd-r1", 0), r(x0, b.y + 62., w, 32.), "Block", false) {
                self.sheet = one.clone().or(x.msgs.first().map(|m| m.from.clone())).map(Sheet::Block)
            }
            if ui.button(hid("sd-r2", 0), r(x0 + w + 10., b.y + 62., w, 32.), "Delete", false) {
                self.e.send(Do::Drop(key.clone()))
            }
            if ui.button(hid("sd-r3", 0), r(x0 + 2. * w + 20., b.y + 62., w, 32.), "Accept", true) {
                self.e.send(Do::Accept(key.clone()))
            }
        } else if !v.held.is_empty() {
            ui.c.sym_w("shield-alert", b.x + 34., b.cy(), 22., rgb(0xf08a1a), 2.);
            ui.c.para(r(b.x + 58., b.y + 14., b.w - 80., 18.), "You can't write for now. Several of your messages were flagged, and an administrator has to look at them first.", F(12.8, REG), th.text, 18., 2, Al::L);
        } else if blocked {
            ui.c.text(r(b.x, b.y, b.w - 130., b.h), "You blocked this person. They can't write to you.", F(13., REG), th.text2, Al::C);
            if ui.button(hid("sd-ub2", 0), r(b.right() - 130., b.cy() - 16., 110., 32.), "Unblock", false) {
                self.e.send(Do::Block(one.clone().unwrap(), false))
            }
        } else {
            let w = self.compose(ui, b, &mut draft, if x.with.is_empty() { "Note" } else { "Message" }, v, n * lh, quote);
            if w.0 {
                blip(ui);
                self.e.send(Do::Say { chat: key.clone(), text: draft.trim().to_string(), reply: self.reply.take().map(|m| m.id) });
                draft.clear();
                self.low.0.clear()
            }
            if w.1 {
                ui.cx.send(Cmd::Picture(format!("isender:chat:{key}")))
            }
        }
        if !draft.is_empty() {
            self.drafts.insert(key.clone(), draft);
        }
        // reading is seeing, once it is really on the screen
        if ui.i.focused && x.unread > 0 && !x.request && self.seen != (key.clone(), x.msgs.len()) {
            self.seen = (key.clone(), x.msgs.len());
            self.e.send(Do::Seen(key))
        }
    }
    /// The field with its buttons. Gives back whether to send, and whether a picture is wanted.
    fn compose(&mut self, ui: &mut Ui, b: R, s: &mut String, hint: &str, v: &View, th_: f32, quote: f32) -> (bool, bool) {
        let th = ui.cx.th.clone();
        if let Some(m) = self.reply.clone() {
            let y = b.y + 8.;
            ui.c.rr(r(b.x + 56., y + 2., 3., 24.), 1.5, th.accent);
            let t = format!("Replying to {}: {}", v.by(&m), if m.pic.is_some() { "Picture".into() } else { m.text.replace('\n', " ") });
            ui.c.text(r(b.x + 66., y, b.w - 130., 28.), &t, F(12.3, REG), th.text2, Al::L);
            if ui.tool(hid("sd-rx", 0), r(b.right() - 44., y + 2., 24., 24.), "x", false, false).clicked {
                self.reply = None
            }
        }
        let y = b.y + quote;
        let pic = ui.tool(hid("sd-pic", 0), r(b.x + 14., b.bottom() - 41., 30., 30.), "image", false, false).clicked;
        let p = r(b.x + 52., y + 7., b.w - 104., th_ + 14.);
        ui.c.rr(p, 17f32.min(th.ctl_r + 10.).min(p.h / 2.), th.ctl);
        ui.c.stroke(p, 17f32.min(th.ctl_r + 10.).min(p.h / 2.), 0.8, th.text.a(0.12));
        let mut send = area(ui, hid("sd-w", 0), r(p.x + 14., p.y + 7., p.w - 46. - 14. + 14., th_), s, hint, F(14., REG), 19.);
        if ui.tool(hid("sd-em", 0), r(p.right() - 31., p.bottom() - 30., 26., 26.), "smile", false, false).clicked {
            self.sheet = Some(Sheet::Emoji)
        }
        let ready = !s.trim().is_empty();
        let a = ui.anim(hid("sd-sa", 0), ready as u8 as f32, 18.);
        let sb = r(b.right() - 44., b.bottom() - 41., 30., 30.);
        ui.c.circle(sb.cx(), sb.cy(), 14., th.ctl_hi.mix(rgb(BLUE), a));
        ui.c.sym_w("arrow-up", sb.cx(), sb.cy(), 17., th.text3.mix(Col::WHITE, a), 2.8);
        send |= ui.click(hid("sd-sb", 0), sb).clicked;
        (send && ready, pic)
    }
    fn messages(&mut self, ui: &mut Ui, b: R, v: &View, x: &Chat) {
        let th = ui.cx.th.clone();
        let max = (b.w * 0.66).min(480.);
        let from = x.msgs.len().saturating_sub(self.more);
        let l = &x.msgs[from..];
        let group = x.with.len() > 1;
        // ---- how tall everything is
        let mut hs: Vec<(f32, f32, bool, bool)> = Vec::with_capacity(l.len());
        let mut tot = 14. + if from > 0 { 44. } else { 0. };
        for (i, m) in l.iter().enumerate() {
            let before = i.checked_sub(1).map(|i| &l[i]);
            let stamp = before.is_none_or(|p| m.at - p.at > 3600 || day(p.at) != day(m.at));
            let next = l.get(i + 1);
            let first = stamp || before.is_none_or(|p| p.from != m.from || p.note);
            let last = next.is_none_or(|n| n.from != m.from || n.note || n.at - m.at > 3600);
            let mut h = if stamp { 38. } else { 0. };
            h += if m.note {
                26.
            } else if v.covered(m) {
                108.
            } else {
                let mut k = 0.;
                if let Some((_, w, h)) = &m.pic {
                    k += pic_size(*w, *h, max).1
                }
                if !m.text.is_empty() {
                    let y = self.lay(m, max - 26.);
                    k += y.lines.len() as f32 * if y.big { 50. } else { 19. } + if y.big { 0. } else { 14. }
                }
                k + if m.reply.is_some() { 26. } else { 0. } + if group && first && m.from != v.me.key { 17. } else { 0. } + if m.react.is_empty() { 0. } else { 20. } + if last { 9. } else { 2.5 }
            };
            let mine = m.from == v.me.key;
            if mine && !m.note && (next.is_none() || m.fate == Fate::Failed) {
                h += 17.
            }
            hs.push((tot, h, first, last));
            tot += h
        }
        tot += 8.;
        let id = hid("sd-ms", 0);
        // ---- stay at the bottom, unless somebody has scrolled up to read
        let now = (x.id.clone(), x.msgs.len(), tot);
        if self.low != now {
            let at = ui.m.scroll.get(&id).map_or(0., |s| s.1);
            let was = (self.low.2 - b.h).max(0.);
            let same = self.low.0 == x.id;
            if let Some(m) = x.msgs.last().filter(|m| same && x.msgs.len() > self.low.1 && !m.note && crate::sender::crypt::now() - m.at < 30) {
                self.new = Some((m.id.clone(), 0.));
                if !v.covered(m) {
                    self.cheer(b, &m.text)
                }
            }
            if !same || at > was - 60. {
                let to = (tot - b.h).max(0.);
                let e = ui.m.scroll.entry(id).or_insert((0., 0., 0.));
                e.1 = to;
                if !same {
                    e.0 = to
                }
                ui.m.animating = true
            }
            self.low = now
        }
        let off = ui.scroll_begin(id, b, tot);
        let base = b.y - off + (b.h - tot).max(0.);
        self.wall(ui, b, v, &x.wall);
        let over = !x.wall.is_empty();
        if let Some((_, t)) = &mut self.new {
            *t += ui.dt.min(0.05) * 5.;
            ui.m.animating = true;
            if *t >= 1. || ui.cx.cfg.calm() {
                self.new = None
            }
        }
        if from > 0 && ui.button(hid("sd-mo", 0), R::center(b.cx(), base + 26., 130., 26.), "Show Earlier", false) {
            self.more += 200;
            // what was on top stays where it is
            let more = x.msgs.len().min(self.more) - (x.msgs.len() - from);
            if let Some(e) = ui.m.scroll.get_mut(&id) {
                e.1 += more as f32 * 30.
            }
        }
        for (i, m) in l.iter().enumerate() {
            let (y0, h, first, last) = hs[i];
            let mut y = base + y0;
            if y + h < b.y - 40. || y > b.bottom() + 40. {
                continue;
            }
            let before = i.checked_sub(1).map(|i| &l[i]);
            if before.is_none_or(|p| m.at - p.at > 3600 || day(p.at) != day(m.at)) {
                let t = format!("{}  {}", day(m.at), clock(ui, m.at));
                tag(ui, r(b.x, y + 12., b.w, 18.), &t, F(11.2, MED), over, Al::C);
                y += 38.
            }
            if m.note {
                let who = if m.from == v.me.key { "You".into() } else { v.name(&m.from) };
                tag(ui, r(b.x + 20., y, b.w - 40., 22.), &format!("{who} {}", m.text), F(11.8, REG), over, Al::C);
                continue;
            }
            if let Some((i, t)) = &self.new {
                if *i == m.id {
                    y += (1. - ease_out(*t)) * 26.
                }
            }
            self.bubble(ui, b, y, max, v, x, m, (first, last, i + 1 == l.len()))
        }
        ui.scroll_end(id, b, tot)
    }
    #[allow(clippy::too_many_arguments)]
    fn bubble(&mut self, ui: &mut Ui, b: R, mut y: f32, max: f32, v: &View, x: &Chat, m: &Msg, (first, last, end): (bool, bool, bool)) {
        let th = ui.cx.th.clone();
        let mine = m.from == v.me.key;
        let group = x.with.len() > 1;
        let left = b.x + 18. + if group { 36. } else { 0. };
        let right = b.right() - 20.;
        if v.covered(m) {
            let q = r(if mine { right - 380. } else { left }, y, 380., 98.);
            ui.c.rr(q, 16f32.min(th.win_r + 6.), th.ctl);
            ui.c.sym_w("eye-off", q.x + 22., q.y + 22., 17., th.text2, 2.);
            ui.c.text(r(q.x + 42., q.y + 11., q.w - 50., 18.), "This might not be okay", F(13.5, SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 42., q.y + 29., q.w - 50., 16.), "iSender hid it on your PC. What would you like to do?", F(11.8, REG), th.text2, Al::L);
            let w = (q.w - 24. - 18.) / 4.;
            for (i, n) in ["Show", "False Alarm", "Report", "Block"].iter().enumerate() {
                if ui.button(hid(&m.id, 920 + i), r(q.x + 12. + i as f32 * (w + 6.), q.y + 57., w, 29.), n, false) {
                    match i {
                        0 => self.e.send(Do::Uncover(m.id.clone(), false)),
                        1 => self.e.send(Do::Uncover(m.id.clone(), true)),
                        2 => self.sheet = Some(Sheet::Report(m.from.clone())),
                        _ => self.sheet = Some(Sheet::Block(m.from.clone())),
                    }
                }
            }
            return;
        }
        // what we write is blue among friends, and green to everybody else
        let friend = if group { x.with.iter().all(|k| v.friend(k)) } else { x.with.is_empty() || v.friend(&x.with[0]) };
        let (fill, ink) = match (mine, friend) {
            (true, true) => (rgb(BLUE), Col::WHITE),
            (true, false) => (rgb(GREEN), Col::WHITE),
            // whatever comes in is gray, over a background as well
            (false, _) => (if th.dark { rgb(0x3a3a3e) } else { rgb(0xe9e9ec) }, th.text),
        };
        if group && !mine && first {
            tag(ui, r(left + 12., y, 300., 16.), &v.name(&m.from), F(11.5, MED), !x.wall.is_empty(), Al::L);
            y += 17.
        }
        if let Some(a) = &m.reply {
            let t = x.msgs.iter().find(|n| n.id == *a).map_or("An earlier message".to_string(), |n| if v.covered(n) { "Hidden message".into() } else { format!("{}: {}", if n.from == v.me.key { "You".into() } else { v.name(&n.from) }, if n.pic.is_some() { "Picture".into() } else { n.text.replace('\n', " ") }) });
            let t = fit(&t, F(11.8, REG), max - 40., false);
            let w = measure(&t, F(11.8, REG)) + 34.;
            let q = r(if mine { right - w } else { left }, y, w, 22.);
            ui.c.rr(q, 11., th.win.a(0.85));
            ui.c.stroke(q, 11., 1., th.text.a(0.18));
            ui.c.sym_w("reply", q.x + 14., q.cy(), 11., th.text2, 2.2);
            ui.c.text(r(q.x + 24., q.y, w - 30., 22.), &t, F(11.8, REG), th.text2, Al::L);
            y += 26.
        }
        let mut area = r(if mine { right } else { left }, y, 0., 0.);
        let rad = 18f32.min(th.win_r.max(4.) + 8.);
        if let Some((n, w, h)) = &m.pic {
            let (w, h) = pic_size(*w, *h, max);
            let q = r(if mine { right - w } else { left }, y, w, h);
            match self.pic(v, n) {
                Some(p) => ui.c.cover(&p, q, rad),
                None => {
                    ui.c.rr(q, rad, th.ctl);
                    ui.c.sym_w("image", q.cx(), q.cy(), 26., th.text3, 1.6);
                    ui.m.blink = true
                }
            }
            area = q;
            y += h + if m.text.is_empty() { 0. } else { 3. }
        }
        if !m.text.is_empty() {
            let k = self.lay(m, max - 26.);
            let (n, wide, big) = (k.lines.len() as f32, k.wide, k.big);
            let (f, lh, w, h) = if big { (F(40., REG), 50., wide, n * 50.) } else { (F(14., REG), 19., wide + 26., n * 19. + 14.) };
            let q = r(if mine { right - w } else { left }, y, w, h);
            if !big {
                let small = 5f32.min(rad);
                // the corner by the edge is tight while one goes on writing
                let c = if mine { [rad, if first { rad } else { small }, if last { small } else { small }, rad] } else { [if first { rad } else { small }, rad, rad, small] };
                ui.c.rr4(q, c.map(|c| c.min(h / 2.)), fill)
            }
            let (tx, ty) = if big { (q.x, q.y) } else { (q.x + 13., q.y + 7.) };
            for (i, t) in self.lay[&m.id].lines.iter().enumerate() {
                let yy = ty + i as f32 * lh;
                if yy > b.y - lh && yy < b.bottom() {
                    ui.c.text_at(tx, yy + lh / 2. + f.0 * 0.364, t, f, if big { th.text } else { ink })
                }
            }
            area = if area.w > 0. { r(area.x.min(q.x), area.y, area.w.max(q.w), q.bottom() - area.y) } else { q }
        }
        if !m.react.is_empty() {
            let mut e: Vec<(&str, usize)> = vec![];
            for s in m.react.values() {
                match e.iter_mut().find(|x| x.0 == s) { Some(x) => x.1 += 1, None => e.push((s, 1)) }
            }
            let t = e.iter().map(|(s, n)| if *n > 1 { format!("{s} {n}") } else { s.to_string() }).collect::<Vec<_>>().join(" ");
            let w = measure(&t, F(13., REG)) + 16.;
            let q = r(if mine { area.x.max(right - area.w) - 6. } else { area.right() - w + 6. }.max(left - 6.), area.bottom() - 5., w, 23.);
            ui.c.rr(q.inset(-1.5), 13., th.win);
            ui.c.rr(q, 11.5, th.ctl_hi);
            ui.c.text(q, &t, F(13., REG), th.text, Al::C);
        }
        if group && !mine && last {
            face(ui, &m.from, &v.name(&m.from), r(b.x + 16., area.bottom() - 28., 28., 28.));
            if ui.click(hid(&m.id, 930), r(b.x + 16., area.bottom() - 28., 28., 28.)).clicked {
                self.sheet = Some(Sheet::Person(m.from.clone()))
            }
        }
        let foot = area.bottom() + if m.react.is_empty() { 0. } else { 20. };
        if mine && (end || m.fate == Fate::Failed) {
            let t = match m.fate { Fate::Sending => "Sending…", Fate::Sent => "Sent", Fate::Read => "Read", Fate::Failed => "Not delivered. Click to try again" };
            let c = if m.fate == Fate::Failed { rgb(0xe0383e) } else { th.text2 };
            let t = if x.with.is_empty() { "Saved" } else { t };
            if x.wall.is_empty() {
                ui.c.text(r(b.x, foot + 1., right - b.x - 2., 16.), t, F(11., REG), c, Al::Rt);
            } else {
                tag(ui, r(b.x, foot + 2., right - b.x - 2., 15.), t, F(10.5, MED), true, Al::Rt)
            }
            if m.fate == Fate::Sending {
                ui.m.blink = true
            }
        }
        let resp = ui.click(hid(&m.id, 931), area);
        if resp.clicked && m.fate == Fate::Failed {
            self.e.send(Do::Again(x.id.clone(), m.id.clone()))
        } else if resp.clicked && m.pic.is_some() && !resp.dbl {
            self.sheet = m.pic.clone().map(|p| Sheet::Pic(p.0))
        } else if resp.right || resp.dbl {
            self.pop = Some(Pop { msg: m.clone(), chan: None, at: ui.i.mouse, all: false })
        }
        // three dots beside it, for people who don't try the right button
        let hot = r(area.x - 34., area.y, area.w + 68., area.h.max(26.));
        if ui.hot(hot) && ui.m.active == 0 || ui.m.active == hid(&m.id, 932) {
            let d = r(if mine { area.x - 30. } else { area.right() + 4. }, area.cy() - 12., 24., 24.);
            if ui.tool(hid(&m.id, 932), d, "smile", false, false).clicked {
                self.pop = Some(Pop { msg: m.clone(), chan: None, at: ui.i.mouse, all: false })
            }
        }
    }
    /// What can be done with a message.
    fn popover(&mut self, ui: &mut Ui, q: R, v: &View) {
        let Some(p) = self.pop.clone() else { return };
        let th = ui.cx.th.clone();
        let m = &p.msg;
        let mine = m.from == v.me.key;
        let me = v.town.role(&v.me.key);
        let mut l: Vec<(&str, &str, u8)> = vec![("Reply", "reply", 0)];
        if !m.text.is_empty() {
            l.push(("Copy", "copy", 1))
        }
        if link(&m.text).is_some() {
            l.push(("Open Link…", "external-link", 2))
        }
        if m.pic.is_some() {
            l.push(("Save Picture", "download", 3))
        }
        if mine && p.chan.is_none() {
            l.push(("Take Back", "undo-2", 4))
        }
        if m.fate == Fate::Failed {
            l.push(("Try Again", "refresh-cw", 5))
        }
        if !mine && !m.from.is_empty() && !(p.chan.is_some() && v.speaks(m)) {
            l.push(("Report…", "flag", 6));
            l.push(("Block…", "ban", 7))
        }
        if p.chan.is_some() && !m.from.is_empty() && (me >= Role::Admin) {
            l.push(("Remove for Everybody", "trash-2", 8))
        }
        let cols = 11;
        let grid = if p.all { EMOJI.len().div_ceil(cols) as f32 * 32. + 10. } else { 0. };
        let w = if p.all { cols as f32 * 32. + 20. } else { 262. };
        let h = if p.all { grid + 10. } else { 52. + l.len() as f32 * 30. + 12. };
        let b = r((p.at.0 - 20.).clamp(q.x + 10., q.right() - w - 10.), (p.at.1 + 8.).min(q.bottom() - h - 10.).max(q.y + 10.), w, h);
        ui.c.shadow(b, 14., 26., 7., Col::BLACK.a(0.34));
        ui.c.rr(b, 14f32.min(th.menu_r + 4.), if th.dark { rgb(0x2c2c30) } else { rgb(0xfbfbfd) });
        ui.c.stroke(b, 14f32.min(th.menu_r + 4.), 0.7, th.text.a(0.14));
        let mut react = None;
        let mut done = ui.key(Key::Esc) || ui.i.pressed && !b.has(ui.i.mouse) || ui.i.right && !b.has(ui.i.mouse);
        if p.all {
            for (i, e) in EMOJI.iter().enumerate() {
                let c = r(b.x + 10. + (i % cols) as f32 * 32., b.y + 10. + (i / cols) as f32 * 32., 32., 32.);
                if emoji_button(ui, hid("sd-ea", i), c, e, 20.) {
                    react = Some(e.to_string())
                }
            }
        } else {
            for (i, e) in FACES.iter().enumerate() {
                if emoji_button(ui, hid("sd-ef", i), r(b.x + 8. + i as f32 * 35., b.y + 8., 35., 36.), e, 21.) {
                    react = Some(e.to_string())
                }
            }
            if ui.tool(hid("sd-ep", 0), r(b.x + 8. + 6. * 35., b.y + 10., 32., 32.), "plus", false, false).clicked {
                self.pop = Some(Pop { all: true, ..p.clone() });
                return;
            }
            ui.c.rect(r(b.x + 12., b.y + 48., b.w - 24., 0.7), th.sep);
            for (i, (n, s, k)) in l.iter().enumerate() {
                let c = r(b.x + 6., b.y + 54. + i as f32 * 30., b.w - 12., 30.);
                let resp = ui.click(hid("sd-pi", i), c);
                if resp.hover {
                    ui.c.rr(c, 8f32.min(th.item_r + 2.), th.accent)
                }
                let red = matches!(k, 6..=8);
                let ink = if resp.hover { Col::WHITE } else if red { rgb(0xe0383e) } else { th.text };
                ui.c.sym_w(s, c.x + 18., c.cy(), 15., ink, 2.);
                ui.c.text(r(c.x + 36., c.y, c.w - 40., c.h), n, F(13., REG), ink, Al::L);
                if resp.clicked {
                    done = true;
                    let chat = self.chat.clone().unwrap_or_default();
                    match k {
                        0 => {
                            self.reply = Some(m.clone());
                            ui.m.focus = hid("sd-w", 0)
                        }
                        1 => ui.cx.send(Cmd::CopyText(m.text.clone())),
                        2 => {
                            let u = link(&m.text).unwrap();
                            ui.cx.send(Cmd::Show(Popup::Alert("Open this link?".into(), format!("{}\n\nOnly open links from people you trust. Never type a password on a page somebody sent you.", fit(&u, F(11.5, REG), 420., true)), "Open".into(), Box::new(Cmd::Uri(u)))))
                        }
                        3 => self.save(v, m),
                        4 => self.e.send(Do::Unsend(chat, m.id.clone())),
                        5 => self.e.send(Do::Again(chat, m.id.clone())),
                        6 => self.sheet = Some(Sheet::Report(m.from.clone())),
                        7 => self.sheet = Some(Sheet::Block(m.from.clone())),
                        _ => self.e.send(Do::Remove(m.id.clone())),
                    }
                }
            }
        }
        if let Some(e) = react {
            done = true;
            match p.chan {
                Some(chan) => self.e.send(Do::Like { chan, id: m.id.clone(), with: e }),
                None => self.e.send(Do::React(self.chat.clone().unwrap_or_default(), m.id.clone(), e)),
            }
        }
        if done {
            self.pop = None
        }
    }
    fn save(&mut self, v: &View, m: &Msg) {
        let Some((n, b)) = m.pic.as_ref().and_then(|p| Some((p.0.clone(), v.picture(&p.0)?))) else { return self.err("The picture isn't here yet.") };
        #[cfg(target_arch = "wasm32")]
        let ok = b.len() > 0 && crate::guest::ask("save", &n).is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let ok = crate::plat::downloads().map(|d| d.join(format!("iSender {}.jpg", &n[..8]))).is_some_and(|p| std::fs::write(p, b).is_ok());
        self.err(if ok { "Saved to your Downloads folder." } else { "The picture couldn't be saved." })
    }

    // ---------------------------------------------------------------- someone new

    fn begin(&mut self, ui: &mut Ui, c: R, v: &View) {
        let th = ui.cx.th.clone();
        let (t, right) = self.head(ui, c);
        ui.c.text(r(t.x + 20., t.y, 300., 52.), "New Message", F(15., SEMI), th.text, Al::L);
        let ready = !self.picked.is_empty();
        if ui.button(hid("sd-go", 0), r(right - 96., t.y + 11., 90., 30.), "Start", ready) && ready {
            let mut all: Vec<String> = self.picked.drain(..).map(|p| p.key).collect();
            self.e.send(Do::Open(all.clone()));
            all.push(v.me.key.clone());
            self.open(&chat_id(&all));
            (self.ask, self.asked) = Default::default();
            ui.m.focus = hid("sd-w", 0);
            return;
        }
        // ---- to whom
        let mut x = c.x + 52.;
        let y = t.bottom() + 12.;
        ui.c.text(r(c.x + 20., y, 40., 30.), "To:", F(13.5, REG), th.text2, Al::L);
        let mut gone = None;
        for (i, p) in self.picked.iter().enumerate() {
            let n = p.handle();
            let w = measure(&n, F(12.8, MED)) + 34.;
            let b = r(x, y + 2., w, 26.);
            ui.c.rr(b, 13f32.min(th.ctl_r + 4.), th.accent.a(0.18));
            ui.c.text(r(b.x + 11., b.y, w, 26.), &n, F(12.8, MED), th.text, Al::L);
            ui.c.sym_w("x", b.right() - 13., b.cy(), 11., th.text2, 2.6);
            if ui.click(hid(&p.key, 940), b).clicked {
                gone = Some(i)
            }
            x += w + 6.
        }
        if let Some(i) = gone {
            self.picked.remove(i);
        }
        let hint = if self.picked.is_empty() { "Name with its number, like xemp#4821, or a code" } else { "Add somebody else" };
        let (typed, enter) = ui.field(hid("sd-to", 0), r(x, y, c.right() - x - 20., 30.), &mut self.ask, hint, F(13.5, REG), true);
        self.idle = if typed { 0. } else { self.idle + ui.dt };
        let q = self.ask.trim().to_string();
        if q.chars().count() >= 2 && q != self.asked && (enter || self.idle > 0.8) {
            self.asked = q.clone();
            self.e.send(Do::Look(q.clone()))
        } else if q != self.asked && !q.is_empty() {
            ui.m.blink = true
        }
        ui.c.rect(r(c.x, y + 40., c.w, 0.7), th.sep);
        // ---- people we know, then people who were found
        let low = q.to_lowercase();
        let mut l: Vec<(Person, bool)> = vec![];
        let mut known: Vec<String> = order(v).iter().filter(|c| !c.request).flat_map(|c| c.with.clone()).collect();
        known.dedup();
        for k in known {
            let p = v.people.get(&k).cloned().unwrap_or(Person { key: k.clone(), ..Default::default() });
            if !l.iter().any(|x| x.0.key == k) && !v.blocked.contains(&k) && (low.is_empty() || p.handle().to_lowercase().contains(&low)) {
                l.push((p, true))
            }
        }
        let mut busy = false;
        if let (Some((_, f)), false) = (&v.found, q.is_empty()) {
            match f {
                None => busy = true,
                Some(f) => f.iter().filter(|p| p.key != v.me.key).for_each(|p| if !l.iter().any(|x| x.0.key == p.key) { l.push((p.clone(), false)) }),
            }
        }
        let b = r(c.x, y + 41., c.w, c.bottom() - y - 41.);
        let id = hid("sd-ns", 0);
        let tot = l.len() as f32 * 52. + 90.;
        let off = ui.scroll_begin(id, b, tot);
        let mut yy = b.y + 8. - off;
        for (p, known) in &l {
            let g = r(b.x + 12., yy, b.w - 24., 50.);
            yy += 52.;
            let resp = ui.click(hid(&p.key, 941), g);
            let on = self.picked.iter().any(|x| x.key == p.key);
            if resp.hover {
                ui.c.rr(g, th.item_r.min(10.), th.hover)
            }
            face(ui, &p.key, &p.name, r(g.x + 8., g.y + 7., 36., 36.));
            ui.c.text(r(g.x + 56., g.y + 7., g.w - 100., 18.), &p.handle(), F(13.8, SEMI), th.text, Al::L);
            ui.c.text(r(g.x + 56., g.y + 25., g.w - 100., 16.), if *known { "You know each other" } else { "Found by name. Check the number with them" }, F(11.6, REG), th.text2, Al::L);
            if on {
                ui.c.sym_w("circle-check", g.right() - 24., g.cy(), 20., th.accent, 2.2)
            }
            if resp.clicked {
                if on {
                    self.picked.retain(|x| x.key != p.key)
                } else if self.picked.len() < crate::sender::engine::MOST_PEOPLE {
                    self.picked.push(p.clone());
                    self.ask.clear()
                } else {
                    self.err("Up to 10 other people fit into a conversation.")
                }
            }
        }
        if busy {
            ui.c.text(r(b.x, yy + 14., b.w, 20.), "Looking…", F(13., REG), th.text2, Al::C);
            ui.m.blink = true
        } else if l.is_empty() {
            let t = if q.is_empty() { "Type the name of a friend. With several people it becomes a group." } else { "Nobody found by that name. Ask them for their name with its number, or for their code. People under 18 can only be reached with their code." };
            ui.c.para(r(b.cx() - 200., yy + 30., 400., 19.), t, F(13., REG), th.text2, 19., 4, Al::C);
        }
        ui.scroll_end(id, b, tot)
    }

    // ---------------------------------------------------------------- the community

    fn channels(&mut self, ui: &mut Ui, l: R, v: &View) {
        let th = ui.cx.th.clone();
        let mut y = l.y + 4.;
        ui.c.text(r(l.x + 18., y, l.w - 30., 24.), "SimpleOS community", F(11.5, SEMI), th.text2, Al::L);
        y += 26.;
        for (i, (n, s, _, team)) in CHANNELS.iter().enumerate() {
            let b = r(l.x + 8., y, l.w - 16., 36.);
            y += 38.;
            let resp = ui.click(hid("sd-ch", i), b);
            let on = self.page == Page::Town(i);
            if on || resp.hover {
                ui.c.rr(b, th.item_r.min(10.), if on { th.accent } else { th.hover })
            }
            let ink = if on { Col::WHITE } else { th.text };
            ui.c.sym_w(s, b.x + 20., b.cy(), 16., ink.a(0.8), 2.);
            ui.c.text(r(b.x + 38., b.y, b.w - 60., b.h), n, F(13.5, MED), ink, Al::L);
            if *team {
                ui.c.sym_w("lock", b.right() - 16., b.cy(), 11., ink.a(0.45), 2.2)
            }
            if resp.clicked {
                (self.page, self.chan, self.reply) = (Page::Town(i), i, None);
                self.low = Default::default()
            }
        }
        if v.town.role(&v.me.key) >= Role::Admin {
            y += 14.;
            ui.c.text(r(l.x + 18., y, l.w - 30., 24.), v.town.role(&v.me.key).name(), F(11.5, SEMI), th.text2, Al::L);
            let b = r(l.x + 8., y + 26., l.w - 16., 36.);
            let resp = ui.click(hid("sd-rp", 0), b);
            let on = self.page == Page::Reports;
            if on || resp.hover {
                ui.c.rr(b, th.item_r.min(10.), if on { th.accent } else { th.hover })
            }
            let ink = if on { Col::WHITE } else { th.text };
            ui.c.sym_w("flag", b.x + 20., b.cy(), 16., ink.a(0.8), 2.);
            ui.c.text(r(b.x + 38., b.y, b.w - 60., b.h), "Reports", F(13.5, MED), ink, Al::L);
            let n = v.town.reports.len();
            if n > 0 {
                let t = n.to_string();
                let w = measure(&t, F(11., BOLD)) + 12.;
                let g = r(b.right() - w - 8., b.cy() - 9., w, 18.);
                ui.c.rr(g, 9., rgb(0xe0383e));
                ui.c.text(g, &t, F(11., BOLD), Col::WHITE, Al::C);
            }
            if resp.clicked {
                self.page = Page::Reports
            }
        }
    }
    fn channel(&mut self, ui: &mut Ui, c: R, v: &View, i: usize) {
        let th = ui.cx.th.clone();
        let (t, right) = self.head(ui, c);
        let (name, sym, what, team) = CHANNELS[i];
        ui.c.sym_w(sym, t.x + 30., t.cy(), 18., th.text, 2.);
        let w = ui.c.text(r(t.x + 48., t.y, 200., 52.), name, F(15., SEMI), th.text, Al::L);
        ui.c.text(r(t.x + 62. + w, t.y, right - t.x - 80. - w, 52.), what, F(12.3, REG), th.text2, Al::L);
        let me = v.town.role(&v.me.key);
        let can = !self.guest && (!team || me >= Role::Team);
        let f = F(14., REG);
        let key = format!("#{i}");
        let mut draft = self.drafts.remove(&key).unwrap_or_default();
        let n = rows(&draft, f, c.w - 150.).min(6) as f32;
        let quote = self.reply.is_some() as u8 as f32 * 34.;
        // the team chooses in whose name it writes
        let staff = me >= Role::Team;
        let pick = staff as u8 as f32 * 36.;
        let foot = if can { 28. + n * 19. + quote + pick } else { 44. };
        let b = r(c.x, c.bottom() - foot, c.w, foot);
        let body = r(c.x, t.bottom(), c.w, b.y - t.bottom());
        self.posts(ui, body, v, i);
        ui.c.rect(r(b.x, b.y, b.w, 0.7), th.sep);
        if staff {
            let w = ui.c.text(r(b.x + 54., b.y + 8., 90., 26.), "Write as", F(12.3, REG), th.text2, Al::L);
            let mine: String = if v.me.name.is_empty() { "Me".into() } else { v.me.name.chars().take(16).collect() };
            let l = [mine.as_str(), "iSender"];
            let sw = (l.iter().map(|t| measure(t, F(12.5, MED))).fold(0., f32::max) + 34.) * 2.;
            if let Some(k) = ui.segmented(hid("sd-as", 0), r(b.x + 64. + w, b.y + 8., sw, 26.), &l, v.official as usize, false) {
                self.e.send(Do::Official(k == 1))
            }
        }
        let b = r(b.x, b.y + pick, b.w, b.h - pick);
        if can {
            let w = self.compose(ui, b, &mut draft, &format!("Message #{name}"), v, n * 19., quote);
            if w.0 {
                blip(ui);
                self.e.send(Do::Post { chan: i, text: draft.trim().into(), reply: self.reply.take().map(|m| m.id), file: None });
                draft.clear();
                self.low.0.clear()
            }
            if w.1 {
                ui.cx.send(Cmd::Picture(format!("isender:town:{i}")))
            }
        } else {
            ui.c.text(b, if self.guest { "You're looking around. With an account you can write and react." } else { "Only the team writes here. Your reactions are welcome." }, F(12.5, REG), th.text2, Al::C);
        }
        if !draft.is_empty() {
            self.drafts.insert(key, draft);
        }
    }
    fn posts(&mut self, ui: &mut Ui, b: R, v: &View, chan: usize) {
        let th = ui.cx.th.clone();
        let guest = self.guest;
        if guest {
            // we don't know how old a guest is, so they see what is fine for everybody
            for m in &v.town.posts[chan] {
                self.mild.entry(m.id.clone()).or_insert_with(|| guard::weigh(&m.text) == 0);
            }
        }
        let l: Vec<&Msg> = v.town.posts[chan].iter().filter(|m| !v.blocked.contains(&m.from) && (!guest || self.mild[&m.id] && !v.town.banned(&m.from))).collect();
        let l = &l[l.len().saturating_sub(self.more)..];
        let w = b.w - 92.;
        let staff = v.town.role(&v.me.key) >= Role::Team;
        if l.is_empty() {
            let (a, t) = if v.relays.iter().any(|r| r.1) { ("Nothing here yet", if CHANNELS[chan].3 { "News will show up here." } else { "Be the first to write something." }) } else { ("Connecting…", "One moment.") };
            ui.c.sym_w(CHANNELS[chan].1, b.cx(), b.cy() - 50., 44., th.text3, 1.5);
            ui.c.text(r(b.x, b.cy() - 14., b.w, 26.), a, F(17., SEMI), th.text, Al::C);
            ui.c.text(r(b.x, b.cy() + 12., b.w, 20.), t, F(13., REG), th.text2, Al::C);
            return;
        }
        let mut hs = vec![];
        let mut tot = 12.;
        for (i, m) in l.iter().enumerate() {
            let p = i.checked_sub(1).map(|i| l[i]);
            let head = m.reply.is_some() || p.is_none_or(|p| p.from != m.from || v.speaks(p) != v.speaks(m) || m.at - p.at > 600);
            let mut h = if head { 12. + 20. } else { 3. };
            if m.reply.is_some() {
                h += 20.
            }
            if v.covered(m) {
                h += 24.
            } else {
                if !m.text.is_empty() {
                    let y = self.lay(m, w);
                    h += y.lines.len() as f32 * if y.big { 50. } else { 20. }
                }
                if let Some((_, pw, ph)) = &m.pic {
                    h += pic_size(*pw, *ph, 420.).1 + 6.
                }
            }
            if !m.react.is_empty() {
                h += 32.
            }
            hs.push((tot, h, head));
            tot += h
        }
        tot += 14.;
        let id = hid("sd-ps", chan);
        let now = (format!("#{chan}"), l.len(), tot);
        if self.low != now {
            let same = self.low.0 == now.0;
            let at = ui.m.scroll.get(&id).map_or(0., |s| s.1);
            if !same || at > (self.low.2 - b.h).max(0.) - 60. {
                let to = (tot - b.h).max(0.);
                let e = ui.m.scroll.entry(id).or_insert((0., 0., 0.));
                e.1 = to;
                if !same {
                    e.0 = to
                }
                ui.m.animating = true
            }
            self.low = now
        }
        let off = ui.scroll_begin(id, b, tot);
        let base = b.y - off + (b.h - tot).max(0.);
        for (i, m) in l.iter().enumerate() {
            let (y0, h, head) = hs[i];
            let mut y = base + y0;
            if y + h < b.y || y > b.bottom() {
                continue;
            }
            let row = r(b.x + 6., y + if head { 6. } else { 0. }, b.w - 12., h - if head { 6. } else { 0. });
            let resp = ui.click(hid(&m.id, 950), row);
            if resp.hover {
                ui.c.rr(row, 8f32.min(th.item_r), th.text.a(0.035))
            }
            let x = b.x + 70.;
            let (name, ours) = (v.by(m), v.speaks(m));
            if head {
                y += 12.;
                if let Some(a) = &m.reply {
                    let t = v.town.posts[chan].iter().find(|n| n.id == *a).map_or("An earlier message".into(), |n| format!("{}: {}", v.by(n), if n.pic.is_some() { "Picture".into() } else { n.text.replace('\n', " ") }));
                    ui.c.sym_w("reply", x + 6., y + 8., 12., th.text2, 2.2);
                    ui.c.text(r(x + 18., y, w - 20., 17.), &t, F(12., REG), th.text2, Al::L);
                    y += 20.
                }
                let fq = r(b.x + 20., y, 38., 38.);
                if ours {
                    let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                    ui.cx.icons.app(ui.c, &crate::sender::pics::key("profile").unwrap_or("isender".into()), "iSender", "", fq, 1., st, dk)
                } else {
                    face(ui, &m.from, &name, fq)
                }
                if !guest && !m.from.is_empty() && (!ours || staff) && ui.click(hid(&m.id, 951), fq).clicked {
                    self.sheet = Some(Sheet::Person(m.from.clone()))
                }
                let nw = ui.c.text(r(x, y, 260., 18.), &crate::tongue::own(&name), F(13.8, SEMI), th.text, Al::L);
                let mut nx = x + nw + 7.;
                let role = if m.from.is_empty() { Role::Team } else { v.town.role(&m.from) };
                if role > Role::Member {
                    let t = if m.from.is_empty() { "Updates" } else if ours { "Official" } else { role.name() };
                    let bw = measure(t, F(10., BOLD)) + 12.;
                    let g = r(nx, y + 2., bw, 15.);
                    ui.c.rr(g, 7.5f32.min(th.ctl_r + 2.), if role == Role::Team || ours { th.accent } else { rgb(0xd9822b) });
                    ui.c.text(g, t, F(10., BOLD), Col::WHITE, Al::C);
                    nx += bw + 7.
                }
                // among themselves, the team sees who it was
                let who = if ours && staff { format!("  ·  written by {}", v.name(&m.from)) } else { String::new() };
                ui.c.text(r(nx, y, 340., 18.), &format!("{} {}{who}", day(m.at), clock(ui, m.at)), F(11.2, REG), th.text2, Al::L);
                y += 20.
            } else {
                y += 3.;
                if resp.hover {
                    ui.c.text(r(b.x + 8., y, 54., 20.), &clock(ui, m.at), F(10., REG), th.text3, Al::Rt);
                }
            }
            if v.covered(m) {
                ui.c.text(r(x, y, w, 20.), "Hidden, because it might not be okay for you. Click to see what you can do.", F(12.8, REG), th.text2, Al::L);
                y += 24.
            } else {
                if !m.text.is_empty() {
                    self.lay(m, w);
                    let k = &self.lay[&m.id];
                    let (f, lh) = if k.big { (F(40., REG), 50.) } else { (f_text(), 20.) };
                    for (j, t) in k.lines.iter().enumerate() {
                        let yy = y + j as f32 * lh;
                        if yy > b.y - lh && yy < b.bottom() {
                            // the first line of what posts itself is its headline
                            let f = if m.from.is_empty() && j == 0 { F(14., SEMI) } else { f };
                            ui.c.text_at(x, yy + lh / 2. + f.0 * 0.364, t, f, th.text)
                        }
                    }
                    y += k.lines.len() as f32 * lh
                }
                if let Some((n, pw, ph)) = &m.pic {
                    let (pw, ph) = pic_size(*pw, *ph, 420.);
                    let q = r(x, y + 3., pw, ph);
                    match if guest { None } else { self.pic(v, n) } {
                        Some(p) => ui.c.cover(&p, q, 10f32.min(th.win_r)),
                        None if guest => {
                            ui.c.rr(q, 10f32.min(th.win_r), th.ctl);
                            ui.c.text(q, "Pictures are for people with an account", F(12., REG), th.text2, Al::C);
                        }
                        None => {
                            ui.c.rr(q, 10f32.min(th.win_r), th.ctl);
                            ui.c.sym_w("image", q.cx(), q.cy(), 26., th.text3, 1.6);
                            ui.m.blink = true
                        }
                    }
                    if ui.click(hid(&m.id, 952), q).clicked && !guest {
                        self.sheet = Some(Sheet::Pic(n.clone()))
                    }
                    y += ph + 6.
                }
            }
            if !m.react.is_empty() {
                let mut e: Vec<(&str, usize, bool)> = vec![];
                for (k, s) in &m.react {
                    let mine = *k == v.me.key;
                    match e.iter_mut().find(|x| x.0 == s) { Some(x) => { x.1 += 1; x.2 |= mine } None => e.push((s, 1, mine)) }
                }
                let mut x = x;
                for (j, (s, n, mine)) in e.iter().enumerate().take(12) {
                    let t = format!("{s} {n}");
                    let w = measure(&t, F(12.5, MED)) + 18.;
                    let g = r(x, y + 5., w, 24.);
                    ui.c.rr(g, 12f32.min(th.ctl_r + 4.), if *mine { th.accent.a(0.2) } else { th.ctl });
                    if *mine {
                        ui.c.stroke(g, 12f32.min(th.ctl_r + 4.), 1., th.accent)
                    }
                    ui.c.text(g, &t, F(12.5, MED), th.text, Al::C);
                    if ui.click(hid(&m.id, 960 + j), g).clicked && !guest {
                        self.e.send(Do::Like { chan, id: m.id.clone(), with: s.to_string() })
                    }
                    x += w + 6.
                }
            }
            if guest {
                continue;
            }
            if resp.right || resp.dbl {
                self.pop = Some(Pop { msg: (*m).clone(), chan: Some(chan), at: ui.i.mouse, all: false })
            } else if resp.clicked && v.covered(m) {
                self.sheet = Some(Sheet::Person(m.from.clone()))
            }
            if resp.hover || ui.m.active == hid(&m.id, 953) {
                let d = r(row.right() - 36., row.y + 3., 26., 26.);
                ui.c.rr(d, 8f32.min(th.ctl_r + 2.), th.win);
                if ui.tool(hid(&m.id, 953), d, "smile", false, false).clicked {
                    self.pop = Some(Pop { msg: (*m).clone(), chan: Some(chan), at: ui.i.mouse, all: false })
                }
            }
        }
        ui.scroll_end(id, b, tot)
    }
    fn reports(&mut self, ui: &mut Ui, c: R, v: &View) {
        let th = ui.cx.th.clone();
        let (t, right) = self.head(ui, c);
        ui.c.text(r(t.x + 20., t.y, 120., 52.), "Reports", F(15., SEMI), th.text, Al::L);
        ui.c.text(r(t.x + 100., t.y, right - t.x - 110., 52.), "Look closely, be fair, and keep what you read here to yourself.", F(12.3, REG), th.text2, Al::L);
        let b = r(c.x, t.bottom(), c.w, c.bottom() - t.bottom());
        if v.town.reports.is_empty() {
            ui.c.sym_w("circle-check", b.cx(), b.cy() - 40., 44., rgb(0x34a853), 1.6);
            ui.c.text(r(b.x, b.cy(), b.w, 26.), "Nothing to look at", F(17., SEMI), th.text, Al::C);
            return;
        }
        let id = hid("sd-rs", 0);
        let w = b.w - 72.;
        let hs: Vec<f32> = v.town.reports.iter().map(|r| 112. + r.texts.iter().map(|t| wrap(t, F(13., REG), w - 40., 4).len() as f32 * 18. + 10.).sum::<f32>()).collect();
        let tot = hs.iter().sum::<f32>() + hs.len() as f32 * 14. + 20.;
        let off = ui.scroll_begin(id, b, tot);
        let mut y = b.y + 16. - off;
        for (i, x) in v.town.reports.iter().enumerate().rev() {
            let g = r(b.x + 20., y, b.w - 40., hs[i]);
            y += hs[i] + 14.;
            ui.c.rr(g, th.pane_r.clamp(0., 14.), th.group);
            ui.c.stroke(g, th.pane_r.clamp(0., 14.), 0.8, th.pane_line);
            face(ui, &x.who, &x.name, r(g.x + 14., g.y + 12., 34., 34.));
            ui.c.text(r(g.x + 58., g.y + 11., g.w - 200., 18.), &crate::tongue::own(&x.name), F(14., SEMI), th.text, Al::L);
            ui.c.text(r(g.x + 58., g.y + 29., g.w - 72., 17.), &x.why, F(12.3, REG), th.text2, Al::L);
            ui.c.text(r(g.x, g.y + 11., g.w - 14., 18.), &format!("{} {}", day(x.at), clock(ui, x.at)), F(11.5, REG), th.text2, Al::Rt);
            let mut ty = g.y + 56.;
            for t in &x.texts {
                let l = wrap(&crate::tongue::own(t), F(13., REG), w - 40., 4);
                let h = l.len() as f32 * 18. + 6.;
                ui.c.rect(r(g.x + 16., ty, 3., h), rgb(0xe0383e).a(0.6));
                for (j, l) in l.iter().enumerate() {
                    ui.c.text(r(g.x + 28., ty + 3. + j as f32 * 18., w - 30., 18.), l, F(13., REG), th.text, Al::L);
                }
                ty += h + 4.
            }
            let by = g.bottom() - 42.;
            let mut bx = g.right() - 14.;
            for (k, n, wd) in [(0, "Ban", 80.), (1, if x.held { "It's Fine, Let Them Write" } else { "It's Fine" }, if x.held { 190. } else { 90. }), (2, "About Them…", 116.)] {
                bx -= wd;
                if ui.button(hid(&x.id, 970 + k), r(bx, by, wd, 30.), n, false) {
                    match k {
                        0 => self.e.send(Do::Ban(x.who.clone(), true)),
                        1 => self.e.send(Do::Cleared(x.who.clone())),
                        _ => self.sheet = Some(Sheet::Person(x.who.clone())),
                    }
                }
                bx -= 8.
            }
        }
        ui.scroll_end(id, b, tot)
    }

    // ---------------------------------------------------------------- settings

    fn settings(&mut self, ui: &mut Ui, c: R, v: &View) {
        let th = ui.cx.th.clone();
        let (t, _) = self.head(ui, c);
        ui.c.text(r(t.x + 20., t.y, 300., 52.), "Settings", F(15., SEMI), th.text, Al::L);
        let b = r(c.x, t.bottom(), c.w, c.bottom() - t.bottom());
        let w = (b.w - 60.).min(600.);
        let x = b.cx() - w / 2.;
        let id = hid("sd-ss", 0);
        let minor = v.band().minor();
        let tot = 700. + v.blocked.len() as f32 * 46. + v.relays.len() as f32 * 26.;
        let off = ui.scroll_begin(id, b, tot);
        let mut y = b.y + 22. - off;
        // ---- who I am
        face(ui, &v.me.key, &v.me.name, r(x, y, 60., 60.));
        ui.c.text(r(x + 76., y + 6., w - 180., 26.), &v.me.handle(), F(19., SEMI), th.text, Al::L);
        ui.c.text(r(x + 76., y + 32., w - 180., 18.), "The number belongs to your key. Nobody else can have it.", F(12.3, REG), th.text2, Al::L);
        if ui.button(hid("sd-s1", 0), r(x + w - 110., y + 14., 110., 30.), "Change Name…", false) {
            self.text = v.me.name.clone();
            self.sheet = Some(Sheet::Name)
        }
        y += 82.;
        let mut rows: Vec<(&str, &str, &str, u8)> = vec![
            ("copy", "Your code", "Friends paste it into a new message to reach you, whatever your name is", 1),
            ("lock", "Password", if v.password { "Asked every time iSender opens" } else { "None. Anybody at this PC can open iSender" }, 2),
            ("key-round", "Backup codes", "Eight new ones, saved to your Downloads folder", 3),
        ];
        rows.push(("search", "Found by name", if minor { "Off, because you are under 18. Give friends your code instead" } else { "Others can find you by typing your name" }, 4));
        rows.push(("eye", "Read receipts", "Friends see when you have read their messages", 5));
        let rh = 54.;
        let g = r(x, y, w, rows.len() as f32 * rh);
        ui.c.rr(g, th.pane_r.clamp(0., 14.), th.group);
        ui.c.stroke(g, th.pane_r.clamp(0., 14.), 0.8, th.pane_line);
        for (i, (s, n, d, k)) in rows.iter().enumerate() {
            let q = r(g.x, g.y + i as f32 * rh, g.w, rh);
            if i > 0 {
                ui.c.rect(r(q.x + 48., q.y, q.w - 60., 0.7), th.sep)
            }
            ui.c.sym_w(s, q.x + 26., q.cy(), 18., th.text.a(0.8), 1.9);
            ui.c.text(r(q.x + 48., q.y + 9., q.w - 190., 18.), n, F(13.5, MED), th.text, Al::L);
            ui.c.text(r(q.x + 48., q.y + 27., q.w - 190., 17.), d, F(11.7, REG), th.text2, Al::L);
            let bt = r(q.right() - 122., q.cy() - 14., 108., 28.);
            match k {
                1 => {
                    if ui.button(hid("sd-s2", 0), bt, "Copy", false) {
                        if let Some(p) = crate::sender::crypt::unhex::<32>(&v.me.key) {
                            ui.cx.send(Cmd::CopyText(crate::sender::crypt::bech("npub", &p)));
                            self.err("Your code was copied. Anybody may have it.")
                        }
                    }
                }
                2 => {
                    if ui.button(hid("sd-s3", 0), bt, if v.password { "Change…" } else { "Set…" }, false) {
                        self.text.clear();
                        self.sheet = Some(Sheet::Password)
                    }
                }
                3 => {
                    if ui.button(hid("sd-s4", 0), bt, "Make New", false) {
                        self.e.send(Do::Codes)
                    }
                }
                4 => {
                    if ui.toggle(hid("sd-s5", 0), q.right() - 14., q.cy(), v.findable) && !minor {
                        self.e.send(Do::Findable(!v.findable))
                    }
                }
                _ => {
                    if ui.toggle(hid("sd-s6", 0), q.right() - 14., q.cy(), v.receipts) {
                        self.e.send(Do::Receipts(!v.receipts))
                    }
                }
            }
        }
        y = g.bottom() + 22.;
        if !v.blocked.is_empty() {
            ui.c.text(r(x, y, w, 20.), "Blocked people", F(13., SEMI), th.text, Al::L);
            y += 26.;
            for k in &v.blocked {
                let n = v.people.get(k).map_or(format!("Someone #{}", number(k)), |p| p.handle());
                face(ui, k, &n, r(x, y + 4., 32., 32.));
                ui.c.text(r(x + 44., y, w - 160., 40.), &n, F(13.3, REG), th.text, Al::L);
                if ui.button(hid(k, 980), r(x + w - 100., y + 6., 100., 28.), "Unblock", false) {
                    self.e.send(Do::Block(k.clone(), false))
                }
                y += 46.
            }
            y += 10.
        }
        ui.c.text(r(x, y, w, 20.), "How your messages travel", F(13., SEMI), th.text, Al::L);
        y += 24.;
        y += ui.c.para(r(x, y, w, 17.), "They are locked on your PC, and only the PCs of the people you write to can open them. These public relays pass on the closed envelopes and see neither what is inside nor who sent it. They do see the internet address your PC connects from, like every website does. What you write in the community is public.", F(12.2, REG), th.text2, 17., 6, Al::L) + 8.;
        for (u, on) in &v.relays {
            ui.c.circle(x + 6., y + 11., 4., if *on { rgb(0x34c759) } else { th.text3 });
            ui.c.text(r(x + 20., y, w - 120., 22.), u.trim_start_matches("wss://"), F(12.5, REG), th.text, Al::L);
            ui.c.text(r(x, y, w, 22.), if *on { "Connected" } else { "Not reachable" }, F(12., REG), th.text2, Al::Rt);
            y += 26.
        }
        y += 14.;
        if ui.button(hid("sd-so", 0), r(x, y, 130., 32.), "Sign Out…", false) {
            self.sheet = Some(Sheet::Out)
        }
        ui.scroll_end(id, b, tot)
    }

    // ---------------------------------------------------------------- questions

    /// Somebody keeps sending what a younger person shouldn't get.
    fn warn(&mut self, ui: &mut Ui, q: R, v: &View) {
        let Some(k) = v.warn.clone() else { return };
        let th = ui.cx.th.clone();
        let b = card(ui, q, 470., 380.);
        ui.c.circle(b.cx(), b.y + 46., 26., rgb(0xf08a1a).a(0.18));
        ui.c.sym_w("shield-alert", b.cx(), b.y + 46., 28., rgb(0xf08a1a), 2.);
        ui.c.text(r(b.x + 20., b.y + 82., b.w - 40., 26.), &format!("Is {} making you uncomfortable?", v.name(&k)), F(17.5, SEMI), th.text, Al::C);
        ui.c.para(r(b.x + 40., b.y + 114., b.w - 80., 18.), "They keep sending things that aren't okay for somebody your age. You did nothing wrong. You never have to answer, send a picture, or keep a secret for anybody.", F(13., REG), th.text2, 18., 4, Al::C);
        let w = (b.w - 60. - 10.) / 2.;
        let y = b.y + 184.;
        if ui.button(hid("sd-w1", 0), r(b.x + 30., y, w, 36.), "Report and Block", true) {
            self.e.send(Do::Report(k.clone(), "Keeps sending things that aren't okay to someone under 18".into(), true))
        }
        if ui.button(hid("sd-w2", 0), r(b.x + 40. + w, y, w, 36.), "Block", false) {
            self.e.send(Do::WarnSeen);
            self.e.send(Do::Block(k.clone(), true))
        }
        if ui.button(hid("sd-w3", 0), r(b.x + 30., y + 44., w, 32.), "It Was a False Alarm", false) {
            v.strikes.get(&k).into_iter().flatten().for_each(|i| self.e.send(Do::Uncover(i.clone(), true)));
            self.e.send(Do::WarnSeen)
        }
        if ui.button(hid("sd-w4", 0), r(b.x + 40. + w, y + 44., w, 32.), "Not Now", false) {
            self.e.send(Do::WarnSeen)
        }
        self.help(ui, r(b.x + 30., b.bottom() - 100., b.w - 60., 82.))
    }
    fn help(&mut self, ui: &mut Ui, h: R) {
        let th = ui.cx.th.clone();
        ui.c.rr(h, 10f32.min(th.pane_r + 4.), th.ctl);
        ui.c.para(r(h.x + 14., h.y + 9., h.w - 130., 16.), "Talk to an adult you trust. In the US, the CyberTipline helps too: 1-800-843-5678. If you are in danger, call 911 or your local emergency number.", F(11.8, REG), th.text, 16., 4, Al::L);
        if ui.button(hid("sd-hp", 0), r(h.right() - 108., h.cy() - 15., 96., 30.), "Get Help", false) {
            ui.cx.send(Cmd::Uri(HELP.into()))
        }
    }
    fn sheet(&mut self, ui: &mut Ui, q: R, v: &View) {
        let Some(s) = self.sheet.clone() else { return };
        let th = ui.cx.th.clone();
        let mut done = ui.key(Key::Esc);
        let f = F(13.8, REG);
        let yes_no = |ui: &mut Ui, b: R, no: &str, yes: &str| -> (bool, bool) {
            let w = (b.w - 60. - 10.) / 2.;
            let y = b.bottom() - 58.;
            (ui.button(hid("sd-no", 0), r(b.x + 30., y, w, 34.), no, false), ui.button(hid("sd-ys", 0), r(b.x + 40. + w, y, w, 34.), yes, true))
        };
        match s {
            Sheet::Pic(n) => {
                ui.c.rect(q, Col::BLACK.a(0.55));
                if let Some(p) = self.pic(v, &n) {
                    ui.c.contain(&p, q.inset(44.), 10.);
                }
                done |= ui.i.pressed;
                if ui.button(hid("sd-sv", 0), r(q.cx() - 60., q.bottom() - 38., 120., 28.), "Save Picture", false) {
                    done = false;
                }
                let b = r(q.cx() - 60., q.bottom() - 38., 120., 28.);
                if b.has(ui.i.mouse) && ui.i.pressed {
                    self.save(v, &Msg { pic: Some((n.clone(), 1, 1)), ..Default::default() })
                }
            }
            Sheet::Emoji => {
                let cols = 11;
                let (w, h) = (cols as f32 * 34. + 20., EMOJI.len().div_ceil(cols) as f32 * 34. + 20.);
                let b = r(q.right() - w - 24., q.bottom() - h - 70., w, h);
                ui.c.shadow(b, 14., 26., 7., Col::BLACK.a(0.34));
                ui.c.rr(b, 14f32.min(th.menu_r + 4.), if th.dark { rgb(0x2c2c30) } else { rgb(0xfbfbfd) });
                ui.c.stroke(b, 14f32.min(th.menu_r + 4.), 0.7, th.text.a(0.14));
                for (i, e) in EMOJI.iter().enumerate() {
                    if emoji_button(ui, hid("sd-eg", i), r(b.x + 10. + (i % cols) as f32 * 34., b.y + 10. + (i / cols) as f32 * 34., 34., 34.), e, 21.) {
                        let k = match self.page { Page::Town(i) => format!("#{i}"), _ => self.chat.clone().unwrap_or_default() };
                        let d = self.drafts.entry(k).or_default();
                        let at = if ui.m.focus == hid("sd-w", 0) { ui.m.caret.min(d.chars().count()) } else { d.chars().count() };
                        *d = d.chars().take(at).collect::<String>() + *e + d.chars().skip(at).collect::<String>().as_str();
                        ui.m.focus = hid("sd-w", 0);
                        ui.m.caret = at + e.chars().count();
                        done |= !ui.i.shift
                    }
                }
                done |= ui.i.pressed && !b.has(ui.i.mouse)
            }
            Sheet::Report(k) => {
                let kid = v.band().minor();
                let b = card(ui, q, 460., if kid { 396. } else { 310. });
                ui.c.text(r(b.x + 20., b.y + 22., b.w - 40., 26.), &format!("Report {}", v.name(&k)), F(17.5, SEMI), th.text, Al::C);
                ui.c.para(r(b.x + 36., b.y + 52., b.w - 72., 18.), if kid { "The administrators see what this person wrote, but not who reported it. You did nothing wrong." } else { "The administrators of SimpleOS see what this person wrote and decide what happens." }, F(12.8, REG), th.text2, 18., 3, Al::C);
                let l = ["Sexual or inappropriate", "Harassing or threatening me", "Spam or a scam", "Pretends to be somebody else"];
                for (i, t) in l.iter().enumerate() {
                    let g = r(b.x + 30., b.y + 98. + i as f32 * 34., b.w - 60., 32.);
                    let on = self.text == *t;
                    let resp = ui.click(hid("sd-rr", i), g);
                    if on || resp.hover {
                        ui.c.rr(g, 8f32.min(th.ctl_r + 2.), if on { th.accent.a(0.18) } else { th.hover })
                    }
                    ui.c.ring(g.x + 18., g.cy(), 8., 1.6, if on { th.accent } else { th.text3 });
                    if on {
                        ui.c.circle(g.x + 18., g.cy(), 4.5, th.accent)
                    }
                    ui.c.text(r(g.x + 38., g.y, g.w - 40., g.h), t, F(13.3, REG), th.text, Al::L);
                    if resp.clicked {
                        self.text = t.to_string()
                    }
                }
                if kid {
                    self.help(ui, r(b.x + 30., b.y + 242., b.w - 60., 82.))
                }
                let (no, yes) = yes_no(ui, b, "Cancel", "Report and Block");
                if yes {
                    let why = if l.contains(&self.text.as_str()) { self.text.clone() } else { l[0].into() };
                    self.e.send(Do::Report(k, why, true));
                    self.err("Thank you. The administrators will look at it.")
                }
                done |= no || yes
            }
            Sheet::Block(k) => {
                let b = card(ui, q, 400., 178.);
                ui.c.text(r(b.x + 20., b.y + 22., b.w - 40., 26.), &format!("Block {}?", v.name(&k)), F(17., SEMI), th.text, Al::C);
                ui.c.para(r(b.x + 34., b.y + 54., b.w - 68., 18.), "They can't write to you any more, and they aren't told. You can change your mind in the settings.", F(12.8, REG), th.text2, 18., 3, Al::C);
                let (no, yes) = yes_no(ui, b, "Cancel", "Block");
                if yes {
                    self.e.send(Do::Block(k, true))
                }
                done |= no || yes
            }
            Sheet::Forget(c) => {
                let b = card(ui, q, 400., 170.);
                ui.c.text(r(b.x + 20., b.y + 22., b.w - 40., 26.), "Delete this conversation?", F(17., SEMI), th.text, Al::C);
                ui.c.para(r(b.x + 34., b.y + 54., b.w - 68., 18.), "It is gone from this PC for good. The other side keeps theirs.", F(12.8, REG), th.text2, 18., 3, Al::C);
                let (no, yes) = yes_no(ui, b, "Cancel", "Delete");
                if yes {
                    self.e.send(Do::Drop(c));
                    self.chat = None
                }
                done |= no || yes
            }
            Sheet::Title(c) => {
                let b = card(ui, q, 400., 168.);
                ui.c.text(r(b.x + 20., b.y + 20., b.w - 40., 26.), "Name of the group", F(17., SEMI), th.text, Al::C);
                let ok = ui.field(hid("sd-gt", 0), r(b.x + 30., b.y + 58., b.w - 60., 34.), &mut self.text, "Leave empty for the names of the people", f, false).1;
                let (no, yes) = yes_no(ui, b, "Cancel", "Save");
                if yes || ok {
                    self.e.send(Do::Title(c, self.text.trim().chars().take(60).collect()))
                }
                done |= no || yes || ok
            }
            Sheet::Name => {
                let b = card(ui, q, 400., 192.);
                ui.c.text(r(b.x + 20., b.y + 20., b.w - 40., 26.), "What should we call you?", F(17., SEMI), th.text, Al::C);
                let ok = ui.field(hid("sd-gn", 0), r(b.x + 30., b.y + 58., b.w - 60., 34.), &mut self.text, "Your name", f, false).1;
                ui.c.text(r(b.x + 20., b.y + 98., b.w - 40., 18.), "Your number stays the same.", F(12., REG), th.text2, Al::C);
                let (no, yes) = yes_no(ui, b, "Cancel", "Save");
                if yes || ok {
                    match good_name(&self.text) {
                        Ok(n) => {
                            self.e.send(Do::Rename(n));
                            done = true
                        }
                        Err(e) => self.err(e),
                    }
                }
                done |= no
            }
            Sheet::Password => {
                let b = card(ui, q, 430., 222.);
                ui.c.text(r(b.x + 20., b.y + 20., b.w - 40., 26.), if v.password { "Change your password" } else { "Set a password" }, F(17., SEMI), th.text, Al::C);
                ui.c.para(r(b.x + 34., b.y + 50., b.w - 68., 17.), "It is asked when iSender opens, and gets you in on another PC. Nobody can reset it for you, so keep your backup codes.", F(12.3, REG), th.text2, 17., 3, Al::C);
                let ok = secret(ui, hid("sd-gp", 0), r(b.x + 30., b.y + 108., b.w - 60., 34.), &mut self.text, if v.password { "New password, or empty for none" } else { "Four random words, or ten letters with numbers" }, f);
                let (no, yes) = yes_no(ui, b, "Cancel", "Save");
                if yes || ok {
                    let t = std::mem::take(&mut self.text);
                    match if t.is_empty() { Ok(()) } else { good_password(&t) } {
                        Ok(()) => {
                            self.e.send(Do::Password(t));
                            done = true
                        }
                        Err(e) => {
                            self.text = t;
                            self.err(e)
                        }
                    }
                }
                if no {
                    self.text.clear();
                    done = true
                }
            }
            Sheet::Out => {
                let b = card(ui, q, 420., 194.);
                ui.c.text(r(b.x + 20., b.y + 22., b.w - 40., 26.), "Sign out of iSender?", F(17., SEMI), th.text, Al::C);
                ui.c.para(r(b.x + 34., b.y + 54., b.w - 68., 18.), if v.password { "Your messages are deleted from this PC. Your password or a backup code gets you back in." } else { "Your messages are deleted from this PC. You have no password, so only a backup code gets you back in. Make sure you have one!" }, F(12.8, REG), th.text2, 18., 4, Al::C);
                let (no, yes) = yes_no(ui, b, "Cancel", "Sign Out");
                if yes {
                    ui.cx.cfg.sync = false;
                    crate::sync::forget();
                    self.e.send(Do::SignOut);
                    let e = self.e.clone();
                    *self = Sender::new(e, "");
                    self.fresh = false;
                    return;
                }
                done |= no
            }
            Sheet::Person(k) => {
                let me = v.town.role(&v.me.key);
                let role = v.town.role(&k);
                let staff = me >= Role::Admin && role < me && k != v.me.key;
                let h = 202. + if staff { 66. } else { 0. } + if me == Role::Owner && k != v.me.key { 58. } else { 0. };
                let b = card(ui, q, 420., h);
                let n = v.people.get(&k).map_or(v.name(&k), |p| p.handle());
                face(ui, &k, &v.name(&k), R::center(b.cx(), b.y + 52., 64., 64.));
                ui.c.text(r(b.x + 20., b.y + 92., b.w - 40., 26.), if k == v.me.key { v.me.handle() } else { n }.as_str(), F(17.5, SEMI), th.text, Al::C);
                let t = if v.friend(&k) { "Friend" } else { "Not a friend yet" };
                ui.c.text(r(b.x + 20., b.y + 116., b.w - 40., 18.), &if role > Role::Member { format!("{}  ·  {t}", role.name()) } else { t.into() }, F(12.5, REG), th.text2, Al::C);
                let mut y = b.y + 146.;
                if me == Role::Owner && k != v.me.key {
                    let i = match role { Role::Team => 1, Role::Admin => 2, _ => 0 };
                    if let Some(i) = ui.segmented(hid("sd-ro", 0), r(b.x + 30., y, b.w - 60., 30.), &["Member", "Team", "Administrator"], i, false) {
                        self.e.send(Do::Role(k.clone(), [Role::Member, Role::Team, Role::Admin][i]))
                    }
                    ui.c.text(r(b.x + 20., y + 31., b.w - 40., 18.), "Administrators read reports, remove messages, mute and ban.", F(11.5, REG), th.text2, Al::C);
                    y += 58.
                }
                if staff {
                    let muted = v.town.muted(&k).is_some();
                    let w = (b.w - 60. - 20.) / 3.;
                    if muted {
                        if ui.button(hid("sd-m0", 0), r(b.x + 30., y, 2. * w + 10., 32.), "Let Them Write Again", false) {
                            self.e.send(Do::Hush(k.clone(), 0))
                        }
                    } else {
                        for (i, (n, s)) in [("Mute 1 Hour", 3600), ("Mute 1 Day", 86400)].iter().enumerate() {
                            if ui.button(hid("sd-mu", i), r(b.x + 30. + i as f32 * (w + 10.), y, w, 32.), n, false) {
                                self.e.send(Do::Hush(k.clone(), *s))
                            }
                        }
                    }
                    let ban = v.town.banned(&k);
                    if ui.button(hid("sd-bn", 0), r(b.x + 50. + 2. * w, y, w, 32.), if ban { "Unban" } else { "Ban" }, false) {
                        self.e.send(Do::Ban(k.clone(), !ban))
                    }
                    ui.c.text(r(b.x + 20., y + 36., b.w - 40., 18.), "This counts for the community, not for private conversations.", F(11.5, REG), th.text2, Al::C);
                    y += 66.
                }
                if k != v.me.key {
                    let w = (b.w - 60. - 20.) / 3.;
                    if ui.button(hid("sd-p1", 0), r(b.x + 30., y, w, 34.), "Message", true) {
                        self.e.send(Do::Open(vec![k.clone()]));
                        self.open(&chat_id(&[k.clone(), v.me.key.clone()]));
                        done = true
                    }
                    let bl = v.blocked.contains(&k);
                    if ui.button(hid("sd-p2", 0), r(b.x + 40. + w, y, w, 34.), if bl { "Unblock" } else { "Block…" }, false) {
                        if bl { self.e.send(Do::Block(k.clone(), false)) } else { self.sheet = Some(Sheet::Block(k.clone())) }
                        return;
                    }
                    if ui.button(hid("sd-p3", 0), r(b.x + 50. + 2. * w, y, w, 34.), "Report…", false) {
                        self.text.clear();
                        self.sheet = Some(Sheet::Report(k));
                        return;
                    }
                }
                done |= ui.i.pressed && !b.has(ui.i.mouse) || close(ui, b)
            }
            Sheet::Info => {
                let Some(c) = self.chat.as_ref().and_then(|c| v.chats.iter().find(|x| x.id == *c)) else { self.sheet = None; return };
                let n = c.with.len().min(6) as f32;
                let b = card(ui, q, 440., 392. + n * 44.);
                ui.c.text(r(b.x + 20., b.y + 18., b.w - 40., 26.), &crate::tongue::own(&v.title(c)), F(17.5, SEMI), th.text, Al::C);
                let mut y = b.y + 54.;
                for k in c.with.iter().take(6) {
                    let g = r(b.x + 24., y, b.w - 48., 42.);
                    y += 44.;
                    let resp = ui.click(hid(k, 990), g);
                    if resp.hover {
                        ui.c.rr(g, th.item_r.min(10.), th.hover)
                    }
                    face(ui, k, &v.name(k), r(g.x + 8., g.y + 5., 32., 32.));
                    ui.c.text(r(g.x + 50., g.y, g.w - 80., g.h), &v.people.get(k).map_or(v.name(k), |p| p.handle()), F(13.5, MED), th.text, Al::L);
                    ui.c.sym_w("chevron-right", g.right() - 14., g.cy(), 13., th.text3, 2.4);
                    if resp.clicked {
                        self.sheet = Some(Sheet::Person(k.clone()));
                        return;
                    }
                }
                y += 6.;
                for (i, (n, on)) in [("Mute notifications", c.muted), ("Keep on top of the list", c.pinned)].iter().enumerate() {
                    let g = r(b.x + 32., y, b.w - 64., 34.);
                    y += 36.;
                    ui.c.text(g, n, F(13.3, REG), th.text, Al::L);
                    if ui.toggle(hid("sd-it", i), g.right(), g.cy(), *on) {
                        self.e.send(if i == 0 { Do::Mute(c.id.clone(), !on) } else { Do::Pin(c.id.clone(), !on) })
                    }
                }
                ui.c.text(r(b.x + 32., y, 200., 34.), "Messages disappear", F(13.3, REG), th.text, Al::L);
                let o = [("Off", 0), ("1 day", 86400), ("7 days", 7 * 86400), ("30 days", 30 * 86400)];
                let at = o.iter().position(|x| x.1 == c.fade).unwrap_or(0);
                if let Some(i) = ui.segmented(hid("sd-fa", 0), r(b.right() - 272., y + 3., 240., 28.), &o.map(|x| x.0), at, false) {
                    self.e.send(Do::Fade(c.id.clone(), o[i].1))
                }
                y += 42.;
                ui.c.text(r(b.x + 32., y, 200., 22.), "Background, only for you", F(13.3, REG), th.text, Al::L);
                y += 26.;
                let step = (b.w - 64. - 30.) / (WALLS.len() as f32 + 2.);
                for i in 0..WALLS.len() + 3 {
                    let g = r(b.x + 32. + i as f32 * step, y, 30., 30.);
                    let rad = 9f32.min(th.ctl_r + 3.);
                    let name = match i { 0 => "", 1 => "shell", i if i < WALLS.len() + 2 => WALLS[i - 2].0, _ => "+" };
                    match i {
                        0 => {
                            ui.c.rr(g, rad, th.ctl);
                            ui.c.sym_w("ban", g.cx(), g.cy(), 15., th.text2, 2.)
                        }
                        1 => {
                            let bd = ui.cx.wall.clone();
                            ui.c.glass(g, rad, &bd, Glass { tint: Col::CLEAR, lens: 0., rim: 0., sat: 1.3, frost: 1., side: 0. })
                        }
                        i if i < WALLS.len() + 2 => ui.c.rr_grad(g, rad, rgb(WALLS[i - 2].1), rgb(WALLS[i - 2].2), true),
                        _ => {
                            ui.c.rr(g, rad, th.ctl);
                            ui.c.sym_w("image", g.cx(), g.cy(), 15., th.text, 2.)
                        }
                    }
                    let on = c.wall == name || i == WALLS.len() + 2 && c.wall.ends_with(".jpg");
                    ui.c.stroke(if on { g.inset(-2.5) } else { g }, if on { rad + 2.5 } else { rad }, if on { 2.2 } else { 0.7 }, if on { th.accent } else { th.text.a(0.2) });
                    if ui.click(hid("sd-wa", i), g).clicked {
                        if name == "+" {
                            ui.cx.send(Cmd::Picture(format!("isender:wall:{}", c.id)))
                        } else {
                            self.e.send(Do::Wall(c.id.clone(), name.into()))
                        }
                    }
                }
                y += 48.;
                let group = c.with.len() > 1;
                let w = (b.w - 64. - if group { 10. } else { 0. }) / if group { 2. } else { 1. };
                if group && ui.button(hid("sd-i1", 0), r(b.x + 32., y, w, 32.), "Name the Group…", false) {
                    self.text = c.title.clone();
                    self.sheet = Some(Sheet::Title(c.id.clone()));
                    return;
                }
                if ui.button(hid("sd-i2", 0), r(b.right() - 32. - w, y, w, 32.), "Delete Conversation…", false) {
                    self.sheet = Some(Sheet::Forget(c.id.clone()));
                    return;
                }
                ui.c.para(r(b.x + 32., y + 42., b.w - 64., 16.), "Only the people above can read this. Everybody has their own copy.", F(11.6, REG), th.text2, 16., 2, Al::C);
                if ui.button(hid("sd-i3", 0), r(b.x + 32., b.bottom() - 48., b.w - 64., 32.), "Done", true) {
                    done = true
                }
                done |= ui.i.pressed && !b.has(ui.i.mouse)
            }
        }
        if done {
            self.sheet = None
        }
    }
}
/// Small words between the messages; over a background they get a little plate.
fn tag(ui: &mut Ui, q: R, s: &str, f: F, over: bool, al: Al) {
    if !over {
        let c = ui.cx.th.text2;
        ui.c.text(q, s, f, c, al);
        return;
    }
    let t = fit(s, f, q.w - 16., false);
    let w = measure(&t, f) + 16.;
    let x = match al { Al::L => q.x - 8., Al::C => q.cx() - w / 2., Al::Rt => q.right() - w + 8. };
    let b = r(x, q.cy() - 8.5, w, 17.);
    ui.c.rr(b, 8.5, Col::BLACK.a(0.34));
    ui.c.text(b, &t, f, Col::WHITE, Al::C);
}
impl Sender {
    /// What is behind a conversation.
    fn wall(&mut self, ui: &mut Ui, b: R, v: &View, w: &str) {
        let th = ui.cx.th.clone();
        if let Some((_, a, z, light)) = WALLS.iter().find(|x| x.0 == w) {
            // in the dark the bright ones step back
            let dim = |c: u32| if th.dark { rgb(c).mix(rgb(0x101016), 0.45) } else { rgb(c) };
            ui.c.rr_grad(b, 0., dim(*a), dim(*z), true);
            for (x, y, k, o) in [(0.86, 0.10, 0.42, 0.10), (0.86, 0.10, 0.28, 0.12), (0.08, 0.92, 0.50, 0.08), (0.08, 0.92, 0.34, 0.09)] {
                ui.c.circle(b.x + b.w * x, b.y + b.h * y, b.h.max(b.w) * k, dim(*light).a(o))
            }
        } else if w == "shell" {
            let bd = ui.cx.wall.clone();
            ui.c.glass(b, 0., &bd, Glass { tint: th.win.a(0.10), lens: 0., rim: 0., sat: 1.15, frost: 1., side: 0. })
        } else if w.ends_with(".jpg") {
            if let Some(p) = self.pic(v, w) {
                ui.c.cover(&p, b, 0.);
                if th.dark {
                    ui.c.rect(b, Col::BLACK.a(0.25))
                }
            }
        }
    }
    /// Some messages deserve a little more.
    fn cheer(&mut self, b: R, t: &str) {
        let l = t.to_lowercase();
        let has = |x: &[&str]| x.iter().any(|x| l.contains(x));
        let party = [0xff5a5f, 0xffc145, 0x3ecf8e, 0x4a9dff, 0xb57bff, 0xff8ad1];
        let kind: Vec<std::result::Result<Col, &'static str>> = if has(&["🎉", "🎊", "🥳", "🏆", "congrat", "happy new year"]) {
            party.iter().map(|c| Ok(rgb(*c))).collect()
        } else if has(&["🎂", "🎈", "happy birthday"]) {
            vec![Err("🎈"), Err("🎈"), Err("✨")]
        } else if has(&["❄", "⛄", "🎄", "merry christmas"]) {
            vec![Err("❄️"), Ok(Col::WHITE), Ok(Col::WHITE.a(0.8))]
        } else if has(&["🔥"]) {
            vec![Err("🔥"), Ok(rgb(0xffb347)), Ok(rgb(0xff7a3d))]
        } else if has(&["❤", "💕", "💖", "🥰", "😍", "love you"]) {
            vec![Err("❤️"), Err("💕"), Err("❤️")]
        } else {
            return;
        };
        let up = has(&["🎂", "🎈", "happy birthday", "🔥", "❤", "💕", "💖", "🥰", "😍", "love you"]);
        let mut s = b.x.to_bits() ^ t.len() as u32 ^ 0x9e3779b9;
        let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s >> 8) as f32 / (1 << 24) as f32 };
        self.bits = (0..if up { 34 } else { 90 }).map(|i| {
            let (x, d) = (b.x + rnd() * b.w, rnd());
            Bit { x, y: if up { b.bottom() + 20. + d * 260. } else { b.y - 20. - d * 320. }, vx: (rnd() - 0.5) * 50., vy: if up { -190. - rnd() * 130. } else { 150. + rnd() * 170. }, size: if up { 18. + rnd() * 16. } else { 6. + rnd() * 6. }, turn: rnd() * 6.3, what: kind[i % kind.len()] }
        }).collect()
    }
    fn fly(&mut self, ui: &mut Ui, b: R) {
        if self.bits.is_empty() {
            return;
        }
        if ui.cx.cfg.calm() {
            self.bits.clear();
            return;
        }
        ui.m.animating = true;
        let dt = ui.dt.min(0.05);
        ui.clip_push(b);
        for p in &mut self.bits {
            p.turn += dt * 5.;
            p.x += (p.vx + 26. * (p.turn * 0.7).sin()) * dt;
            p.y += p.vy * dt;
            // it fades towards the end of its way
            let left = if p.vy < 0. { (p.y - b.y) / (b.h * 0.35) } else { (b.bottom() - p.y) / (b.h * 0.25) }.clamp(0., 1.);
            match p.what {
                Ok(c) if p.vy > 0. => {
                    let w = p.size * (0.25 + 0.75 * p.turn.cos().abs());
                    ui.c.rr(R::center(p.x, p.y, w, p.size * 1.3), 1.5, c.a(left))
                }
                Ok(c) => ui.c.circle(p.x, p.y, p.size * 0.12, c.a(left)),
                Err(e) => ui.c.text_at(p.x - p.size / 2., p.y, e, F(p.size.round(), REG), Col::WHITE.a(left)),
            }
        }
        ui.clip_pop();
        self.bits.retain(|p| if p.vy < 0. { p.y > b.y - 30. } else { p.y < b.bottom() + 20. })
    }
    /// Lets it rain, for pictures.
    pub fn party(&mut self, b: R) {
        self.cheer(b, "🎉");
        for p in &mut self.bits {
            p.y -= 330. + (p.x * 7.) % 160.
        }
    }
}
fn blip(ui: &Ui) {
    if ui.cx.cfg.sound_chat && !ui.cx.cfg.quiet() {
        crate::sound::play("send")
    }
}
fn f_text() -> F {
    F(14., REG)
}
/// Newest first, pinned ones on top.
fn order(v: &View) -> Vec<&Chat> {
    let mut l: Vec<&Chat> = v.chats.iter().collect();
    l.sort_by_key(|c| (!c.pinned, std::cmp::Reverse(c.last().max(if c.msgs.is_empty() { i64::MAX } else { 0 }))));
    l
}
fn pic_size(w: u32, h: u32, max: f32) -> (f32, f32) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (max.min(360.) / w).min(300. / h).min(1.);
    ((w * k).max(60.), (h * k).max(40.))
}
fn close(ui: &mut Ui, b: R) -> bool {
    ui.tool(hid("sd-cx", 0), r(b.right() - 38., b.y + 10., 26., 26.), "x", false, false).clicked
}
fn emoji_button(ui: &mut Ui, id: u64, q: R, e: &str, size: f32) -> bool {
    let resp = ui.click(id, q);
    if resp.hover {
        ui.c.rr(q.inset(1.), 8., ui.cx.th.hover)
    }
    let k = ui.anim(id, resp.hover as u8 as f32, 20.);
    ui.c.text(q, e, F(size + 2. * k, REG), ui.cx.th.text, Al::C);
    resp.clicked
}
fn text_link(ui: &mut Ui, id: u64, cx: f32, cy: f32, t: &str) -> bool {
    let w = measure(t, F(13., MED));
    let q = R::center(cx, cy, w + 12., 24.);
    let resp = ui.click(id, q);
    let c = ui.cx.th.accent;
    ui.c.text(q, t, F(13., MED), if resp.hover { c.a(0.7) } else { c }, Al::C);
    resp.clicked
}
/// A sheet in the middle of the window.
fn card(ui: &mut Ui, q: R, w: f32, h: f32) -> R {
    let th = ui.cx.th.clone();
    let b = R::center(q.cx(), q.cy(), w, h);
    let rad = th.win_r.clamp(0., 18.);
    ui.c.shadow(b, rad, 40., 12., Col::BLACK.a(0.4));
    ui.c.rr(b, rad, th.win);
    ui.c.stroke(b, rad, 0.8, th.text.a(if th.dark { 0.2 } else { 0.1 }));
    b
}
/// A field that shows dots, and an eye to look at what was typed.
pub fn secret(ui: &mut Ui, id: u64, q: R, s: &mut String, hint: &str, f: F) -> bool {
    let eye = id ^ 0xe7e;
    let open = ui.m.anim.get(&eye).is_some_and(|v| *v > 0.5);
    let e = r(q.right() - 34., q.cy() - 13., 26., 26.);
    let hit = !s.is_empty() && ui.click(eye, e).clicked;
    if hit {
        ui.m.anim.insert(eye, if open { 0. } else { 1. });
    }
    let on = ui.m.focus == id;
    let enter;
    if open || s.is_empty() {
        enter = ui.field(id, q, s, hint, f, false).1
    } else {
        // the field works on dots; what they stand for changes along
        let n = s.chars().count();
        let mut dots = "•".repeat(n);
        let at = ui.m.caret.min(n);
        let all = ui.m.sel_all && on;
        let (changed, e) = ui.field(id, q, &mut dots, hint, f, false);
        enter = e;
        if changed {
            let old: Vec<char> = s.chars().collect();
            let new: Vec<char> = dots.chars().collect();
            *s = if all {
                new.into_iter().filter(|c| *c != '•').collect()
            } else {
                // whatever isn't a dot was typed right where the caret was
                let typed: Vec<char> = new.iter().copied().filter(|c| *c != '•').collect();
                let first = new.iter().position(|c| *c != '•').unwrap_or(ui.m.caret);
                let tail = new.len() - (first + typed.len()).min(new.len());
                let _ = at;
                old[..first.min(n)].iter().chain(&typed).chain(&old[n - tail.min(n)..]).collect()
            }
        }
    }
    if !s.is_empty() {
        let c = ui.cx.th.text2;
        ui.c.sym_w(if open { "eye-off" } else { "eye" }, e.cx(), e.cy(), 15., c, 2.)
    }
    enter
}
