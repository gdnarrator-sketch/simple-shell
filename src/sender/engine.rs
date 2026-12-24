//! iSender's engine: one thread that keeps the conversations, writes and opens envelopes, and talks to the relays.
//! The window only looks at `View` and sends `Do`.
use super::crypt::*;
use super::guard::{self, Band};
use super::shop::{self, Offer, Shop};
use super::town::{self, ModList, Report, Role, Town};
use super::wire::{In, Relay, RELAYS};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Our own kinds, only ever inside envelopes: parts of a picture, and "read up to here".
const PART: u32 = 1515;
const READ: u32 = 1516;
/// "What you wrote was flagged", the sender's own request for a review, a report, and the answer.
const FLAG: u32 = 1517;
const REPORT: u32 = 1519;
const CLEAR: u32 = 1520;
pub const APP: u32 = 30078;
/// What 0.7.0 wrote into a public profile.
const ABOUT: &str = "On iSender, the messenger of Simple Shell";
/// Bytes of a picture that fit through every relay with both envelopes around them.
const CHUNK: usize = 20_000;
pub const MOST_PEOPLE: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub relays: Vec<String>,
    /// How old, roughly, if their iSender told ours
    #[serde(default)]
    pub band: u8,
    /// Has an iSender account, and isn't just anybody on the same network
    #[serde(default)]
    pub ours: bool,
}
impl Person {
    /// The name with its number, which belongs to the key and can't be chosen.
    pub fn handle(&self) -> String {
        format!("{}#{}", if self.name.is_empty() { "someone" } else { &self.name }, number(&self.key))
    }
}
/// Four digits out of a key.
pub fn number(key: &str) -> String {
    let h = sha(key.as_bytes());
    format!("{:04}", u32::from_be_bytes(h[..4].try_into().unwrap()) % 10_000)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Fate {
    #[default]
    Sending,
    Sent,
    Read,
    Failed,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Msg {
    pub id: String,
    pub from: String,
    pub at: i64,
    pub text: String,
    pub reply: Option<String>,
    /// Name of a picture of this conversation, and its size
    pub pic: Option<(String, u32, u32)>,
    pub react: BTreeMap<String, String>,
    pub fate: Fate,
    /// Something that happened, not something said; begins after the name of who did it
    pub note: bool,
    /// Written in iSender's own name. Counts only for people on the team
    pub official: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    pub id: String,
    /// Everybody but me
    pub with: Vec<String>,
    pub title: String,
    pub msgs: Vec<Msg>,
    pub unread: u32,
    pub muted: bool,
    pub pinned: bool,
    /// Somebody new, who hasn't been let in yet
    pub request: bool,
    /// Messages go away after this many seconds
    pub fade: i64,
    /// What is behind the messages here: nothing, a name, or one of our pictures
    pub wall: String,
    pub titled: i64,
}
impl Chat {
    pub fn last(&self) -> i64 {
        self.msgs.last().map_or(0, |m| m.at)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    /// Nobody has an account on this computer yet
    #[default]
    New,
    /// It is there, behind a password
    Locked,
    Ready,
}
/// Everything the window shows.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub phase: Phase,
    pub me: Person,
    pub people: HashMap<String, Person>,
    pub chats: Vec<Chat>,
    pub blocked: Vec<String>,
    pub relays: Vec<(String, bool)>,
    pub password: bool,
    pub findable: bool,
    pub receipts: bool,
    /// We are on the team and write in the community as iSender
    pub official: bool,
    /// Who was found for what was typed; None while looking
    pub found: Option<(String, Option<Vec<Person>>)>,
    /// Month and year of birth, which never leave this account
    pub born: Option<(i32, u32)>,
    /// Messages that may not be all right for someone this age, and whether they have been looked at
    pub flags: HashMap<String, bool>,
    /// Flagged messages by sender that weren't a false alarm
    pub strikes: HashMap<String, Vec<String>>,
    /// Asks whether to block this person
    pub warn: Option<String>,
    /// What we wrote that has to be reviewed before we can write again
    pub held: Vec<String>,
    pub town: Town,
    #[serde(skip)]
    pub shop: Shop,
    /// Settings another computer of ours has left, and when
    #[serde(skip)]
    pub cloud: Option<(i64, String)>,
    /// Something slow is going on
    pub busy: Option<String>,
    pub error: Option<String>,
    /// Codes to show once, and where they were saved
    pub codes: Option<(Vec<String>, String)>,
    pub ticks: u64,
    /// To open the pictures of the conversations
    #[serde(skip)]
    pub store: Key,
    #[serde(skip)]
    pub dir: PathBuf,
}
impl View {
    pub fn name(&self, k: &str) -> String {
        if k == self.me.key {
            return self.me.name.clone();
        }
        match self.people.get(k).filter(|p| !p.name.is_empty()) {
            Some(p) => p.name.clone(),
            None => format!("Someone #{}", number(k)),
        }
    }
    /// Whether a message of the community speaks for iSender: it says so, and whoever signed it is on the team.
    pub fn speaks(&self, m: &Msg) -> bool {
        m.official && self.town.role(&m.from) >= Role::Team
    }
    /// Who a message of the community is from, as everybody sees it.
    pub fn by(&self, m: &Msg) -> String {
        if m.from.is_empty() { "Simple Shell".into() } else if self.speaks(m) { "iSender".into() } else { self.name(&m.from) }
    }
    pub fn title(&self, c: &Chat) -> String {
        if !c.title.is_empty() {
            return c.title.clone();
        }
        if c.with.is_empty() {
            return "Notes to Myself".into();
        }
        c.with.iter().map(|k| self.name(k)).collect::<Vec<_>>().join(", ")
    }
    pub fn band(&self) -> Band {
        self.born.map_or(Band::Unknown, |b| Band::of(guard::age(b.0, b.1)))
    }
    /// Both have written to each other and nobody is waiting at the door.
    pub fn friend(&self, k: &str) -> bool {
        self.chats.iter().any(|c| !c.request && c.with.len() == 1 && c.with[0] == k && c.msgs.iter().any(|m| m.from == k) && c.msgs.iter().any(|m| m.from == self.me.key))
    }
    /// Covered until they decide to look at it.
    pub fn covered(&self, m: &Msg) -> bool {
        self.flags.get(&m.id) == Some(&false)
    }
    pub fn unread(&self) -> u32 {
        self.chats.iter().filter(|c| !c.muted && !c.request).map(|c| c.unread).sum()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Do {
    /// A new account: name, a password if they want one, and year and month of birth
    Join(String, String, (i32, u32)),
    Born(i32, u32),
    /// Looks at a covered message; true says it was a false alarm
    Uncover(String, bool),
    WarnSeen,
    /// Tells the administrators about someone: who, why, and whether to block them too
    Report(String, String, bool),
    /// The community: whether its window is open, writing, reacting
    Town(bool),
    /// Write in the community as iSender, for the team
    Official(bool),
    /// Hang up on every relay and call again
    Reconnect,
    Post { chan: usize, text: String, reply: Option<String>, file: Option<PathBuf> },
    Like { chan: usize, id: String, with: String },
    /// For administrators
    Role(String, Role),
    Remove(String),
    Hush(String, i64),
    Ban(String, bool),
    Cleared(String),
    /// What the project's repository says
    Owner(String),
    Relays(Vec<String>),
    Releases(Vec<(String, String, i64)>),
    /// A picture of iSender's own has changed
    Redraw,
    /// Leaves our settings for our other computers
    Leave(String),
    /// Back into an account from elsewhere: name with number, and the password or a backup code
    Enter(String, String),
    /// A whole key, from a backup file
    EnterKey(String),
    Unlock(String),
    Look(String),
    /// Starts a conversation, or finds the one there is. Gives back nothing; the window goes by the people in it
    Open(Vec<String>),
    Say { chat: String, text: String, reply: Option<String> },
    Pic { chat: String, file: PathBuf },
    React(String, String, String),
    Unsend(String, String),
    Again(String, String),
    Seen(String),
    Accept(String),
    /// Forgets a conversation here
    Drop(String),
    Block(String, bool),
    Mute(String, bool),
    Pin(String, bool),
    Fade(String, i64),
    Wall(String, String),
    WallPic(String, PathBuf),
    Title(String, String),
    Rename(String),
    Password(String),
    Codes,
    CodesSeen,
    Findable(bool),
    Receipts(bool),
    /// Looks into the Theme Store, or away from it
    Shop(bool),
    ShopGet(Box<Offer>),
    ShopStop,
    /// Shares a file. Its size and fingerprint are filled in here
    ShopGive(Box<Offer>, PathBuf),
    /// The team lets something in, or keeps it out
    ShopSay(String, bool),
    /// Takes one's own back
    ShopTake(String),
    /// What the store had to say has been read
    ShopSeen,
    SignOut,
    Quit,
}
/// What the log on disk is made of. Each line is sealed with a key made from the account's.
#[derive(Serialize, Deserialize)]
enum Line {
    R(Event),
    Sent(String),
    Failed(String),
    Seen(String, i64),
    Person(Person),
    Mute(String, bool),
    Pin(String, bool),
    Accept(String),
    Drop(String, i64, Vec<String>),
    Block(String, bool),
    Fade(String, i64),
    Synced(i64),
    Findable(bool),
    Receipts(bool),
    Born(i32, u32),
    Fine(String),
    Look(String),
    Held(Vec<String>),
    Report(Report),
    Done(String),
    Wall(String, String),
    Official(bool),
}
#[derive(Serialize, Deserialize, Default)]
struct Kept {
    v: u8,
    name: String,
    /// The account key in the open, inside the vault
    #[serde(default, skip_serializing_if = "String::is_empty")]
    key: String,
    /// Or locked with the password
    #[serde(default, skip_serializing_if = "String::is_empty")]
    locked: String,
    public: String,
}
/// An envelope on its way.
struct Going {
    msg: String,
    event: Event,
    urls: Vec<String>,
    tries: u8,
    since: Instant,
}
/// A picture arriving in parts.
#[derive(Default)]
struct Parts {
    got: BTreeMap<usize, Vec<u8>>,
}
pub struct Options {
    pub dir: PathBuf,
    pub relays: Vec<String>,
    /// Where the account key is kept, by name
    pub vault: &'static str,
    /// Skips the slow part of passwords, for tests
    pub quick: bool,
    pub downloads: Option<PathBuf>,
    /// Fetches the project's public pages: who runs the community, and what is new
    pub fetch: Option<fn(&str) -> Option<Vec<u8>>>,
}
pub struct Engine {
    pub view: Arc<Mutex<View>>,
    tx: Sender<(String, In)>,
    run: Mutex<Option<std::thread::JoinHandle<()>>>,
}
impl Engine {
    pub fn pretend(v: View) -> Engine {
        Engine { view: Arc::new(Mutex::new(v)), tx: channel().0, run: Mutex::new(None) }
    }
    /// Until everything is on its way; a few seconds at most.
    pub fn wait(&self) {
        if let Some(t) = self.run.lock().unwrap().take() {
            let _ = t.join();
        }
    }
    pub fn start(o: Options, wake: impl Fn(Option<Note>) + Send + 'static) -> Engine {
        let view: Arc<Mutex<View>> = Default::default();
        let v = view.clone();
        // the first look at the vault decides what the window opens with, so it happens right here
        let mut w = Work::new(o, v, Box::new(wake));
        let tx = w.to.clone();
        w.begin();
        let run = std::thread::Builder::new().name("isender".into()).spawn(move || w.run()).ok();
        Engine { view, tx, run: Mutex::new(run) }
    }
    pub fn send(&self, d: Do) {
        #[cfg(target_arch = "wasm32")]
        return crate::guest::send(d);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.tx.send((String::new(), In::Ask(Box::new(d))));
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.send(Do::Quit);
    }
}
/// Something to tell the person about.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub chat: String,
    pub title: String,
    pub body: String,
}
/// The conversation of these people, whoever counts.
pub fn chat_id(all: &[String]) -> String {
    let mut v: Vec<&String> = all.iter().collect();
    v.sort();
    v.dedup();
    hex(&sha(v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(",").as_bytes()))[..32].to_string()
}
pub fn good_name(s: &str) -> Result<String, &'static str> {
    let n = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.chars().count() < 2 {
        return Err("At least two letters, please.");
    }
    if n.chars().count() > 24 {
        return Err("That is a little long. 24 letters at most.");
    }
    if !n.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-' | '\'')) {
        return Err("Letters, numbers, spaces and . _ - ' only.");
    }
    Ok(n)
}
/// Whether a password is worth having: it is all that stands between a stranger and the account.
pub fn good_password(s: &str) -> Result<(), &'static str> {
    let n = s.chars().count();
    let kinds = [s.chars().any(|c| c.is_lowercase()), s.chars().any(|c| c.is_uppercase()), s.chars().any(|c| c.is_ascii_digit()), s.chars().any(|c| !c.is_alphanumeric())].iter().filter(|x| **x).count();
    let same = s.chars().collect::<HashSet<_>>().len();
    if n < 10 || same < 6 || (kinds < 2 && n < 16) {
        return Err("Make it longer: four random words, or ten letters with numbers.");
    }
    Ok(())
}
fn norm(s: &str) -> String {
    s.trim().trim_start_matches('@').to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}
struct Work {
    o: Options,
    view: Arc<Mutex<View>>,
    wake: Box<dyn Fn(Option<Note>) + Send>,
    sec: Key,
    store: Key,
    pool: Vec<Relay>,
    from: Receiver<(String, In)>,
    to: Sender<(String, In)>,
    seen: HashSet<String>,
    /// Messages that came before what they answer or belong to
    early: Vec<Event>,
    going: HashMap<String, Going>,
    /// Conversations deleted here, and until when
    dropped: HashMap<String, i64>,
    parts: HashMap<String, Parts>,
    asked: HashMap<String, Instant>,
    /// Letters from people we don't know to be on iSender: when they were last asked about, how often, and what they wrote.
    /// Nothing of it is shown, told or kept, unless it turns out that they are.
    porch: HashMap<String, (Instant, u8, Vec<Event>)>,
    log: Option<std::fs::File>,
    synced: i64,
    looking: Option<(String, Instant, Vec<Person>)>,
    opening: Option<(Door, Instant, String)>,
    changed: bool,
    quiet: bool,
    /// When we last wrote in the community, and last asked for news
    paced: Option<Instant>,
    asked_news: Instant,
    /// Pieces of a file on their way to the store: waiting, and sent but not yet confirmed
    giving: Option<(VecDeque<Event>, HashSet<String>, usize)>,
    /// How often a batch was asked for
    begged: u8,
    /// The offers that were asked for by name
    shown: Vec<String>,
    /// The team's word has come in, so it is known what to ask for
    ripe: bool,
}
impl Work {
    fn new(o: Options, view: Arc<Mutex<View>>, wake: Box<dyn Fn(Option<Note>) + Send>) -> Work {
        let (to, from) = channel();
        Work { o, view, wake, sec: [0; 32], store: [0; 32], pool: vec![], from, to, seen: Default::default(), early: vec![], going: Default::default(), dropped: Default::default(), parts: Default::default(), asked: Default::default(), porch: Default::default(), log: None, synced: 0, looking: None, opening: None, changed: false, quiet: false, paced: None, asked_news: Instant::now(), giving: None, begged: 0, shown: vec![], ripe: false }
    }
    fn edit<T>(&mut self, f: impl FnOnce(&mut View) -> T) -> T {
        self.changed = true;
        let mut v = self.view.lock().unwrap();
        v.ticks += 1;
        f(&mut v)
    }
    fn read<T>(&self, f: impl FnOnce(&View) -> T) -> T {
        f(&self.view.lock().unwrap())
    }
    fn me(&self) -> String {
        self.read(|v| v.me.key.clone())
    }
    fn fail(&mut self, s: &str) {
        self.edit(|v| (v.error, v.busy) = (Some(s.into()), None))
    }

    // ------------------------------------------------------------ the account

    fn begin(&mut self) {
        let _ = std::fs::create_dir_all(&self.o.dir);
        if let Ok(b) = std::fs::read(self.o.dir.join("community.json")) {
            self.more(town::read_relays(&b));
            super::pics::keep(&self.o.dir, &town::read_pictures(&b))
        }
        let Some(k) = crate::vault::get(self.o.vault).and_then(|b| serde_json::from_slice::<Kept>(&b).ok()) else { return };
        let me = Person { key: k.public.clone(), name: k.name.clone(), relays: vec![], band: 0, ours: true };
        if !k.locked.is_empty() {
            self.edit(|v| (v.phase, v.me, v.password) = (Phase::Locked, me, true));
            return;
        }
        if let Some(s) = unhex(&k.key) {
            self.enter(s, &k.name, false)
        }
    }
    /// Writes the account key into the vault, locked if there is a password.
    fn keep(&mut self, password: Option<&str>) -> bool {
        let me = self.read(|v| v.me.clone());
        let mut k = Kept { v: 1, name: me.name.clone(), public: me.key.clone(), ..Default::default() };
        match password {
            None => k.key = hex(&self.sec),
            Some(p) => {
                let Some(d) = door(p, &me.key, self.o.quick) else { return false };
                k.locked = B64.encode(seal(&d.key, &self.sec))
            }
        }
        crate::vault::put(self.o.vault, &serde_json::to_vec(&k).unwrap_or_default())
    }
    /// The account is open: read what was kept, and connect.
    fn enter(&mut self, sec: Key, name: &str, fresh: bool) {
        let Some(p) = public(&sec) else { return self.fail("That key isn't valid.") };
        self.sec = sec;
        self.store = sha(&[b"isender store 1", &sec[..]].concat());
        let me = Person { key: hex(&p), name: name.into(), relays: self.o.relays.clone(), band: 0, ours: true };
        let was = self.read(|v| v.password);
        let (store, dir) = (self.store, self.o.dir.clone());
        self.edit(|v| *v = View { phase: Phase::Ready, me, password: was, findable: true, receipts: true, ticks: v.ticks, store, dir, ..Default::default() });
        self.quiet = true;
        self.replay();
        self.quiet = false;
        self.porch.clear();
        // lines from before the account was open don't know who we are
        self.pool.clear();
        for u in self.o.relays.clone() {
            self.line(&u);
        }
        let _ = fresh;
        if let Some(b) = std::fs::read(self.o.dir.join("community.json")).ok().and_then(|b| town::read_owner(&b)) {
            self.edit(|v| v.town.owner = b)
        }
        self.town_rules();
        let mine = json!({ "kinds": [APP], "authors": [self.me()], "#d": ["simple-settings"], "limit": 1 });
        for u in self.o.relays.clone() {
            self.line(&u).listen("cloud", mine.clone())
        }
        let old = json!({ "kinds": [0, 10050], "authors": [self.me()], "limit": 4 });
        for u in self.o.relays.clone() {
            self.line(&u).listen("old", old.clone())
        }
        self.sweep();
        self.news();
        self.edit(|v| (v.busy, v.error) = (None, None))
    }
    fn file(&self) -> PathBuf {
        self.o.dir.join(format!("{}.log", &self.me()[..16]))
    }
    /// Reads the log and lives through it again.
    fn replay(&mut self) {
        let p = self.file();
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        let mut bad = 0;
        for l in text.lines() {
            match B64.decode(l).ok().and_then(|b| unseal(&self.store, &b)).and_then(|b| serde_json::from_slice::<Line>(&b).ok()) {
                Some(l) => self.live(l),
                None => bad += 1,
            }
        }
        if bad > 0 {
            eprintln!("isender: {bad} lines of the log can't be read")
        }
        self.log = std::fs::OpenOptions::new().create(true).append(true).open(&p).ok();
        self.fade();
        // what never left is tried again, unless it is old
        let again: Vec<(String, String)> = self.read(|v| v.chats.iter().flat_map(|c| c.msgs.iter().filter(|m| m.from == v.me.key && m.fate == Fate::Sending && !m.note && m.at > now() - 3 * 86400).map(|m| (c.id.clone(), m.id.clone()))).collect());
        for (c, m) in again {
            self.again(&c, &m)
        }
    }
    fn write(&mut self, l: Line) {
        let Ok(b) = serde_json::to_vec(&l) else { return };
        let s = B64.encode(seal(&self.store, &b)) + "\n";
        if let Some(f) = &mut self.log {
            let _ = f.write_all(s.as_bytes());
        }
    }
    /// Does what a line of the log says, without writing it again.
    fn live(&mut self, l: Line) {
        match l {
            Line::R(e) => drop(self.accept(e)),
            Line::Sent(m) => self.fate(&m, Fate::Sent),
            Line::Failed(m) => self.fate(&m, Fate::Failed),
            Line::Seen(c, at) => self.chat(&c, |c| c.unread = c.msgs.iter().filter(|m| m.at > at && !m.note).count() as u32),
            Line::Person(p) => drop(self.edit(|v| v.people.insert(p.key.clone(), p))),
            Line::Mute(c, on) => self.chat(&c, |c| c.muted = on),
            Line::Pin(c, on) => self.chat(&c, |c| c.pinned = on),
            Line::Accept(c) => self.chat(&c, |c| c.request = false),
            Line::Drop(c, at, last) => {
                self.seen.extend(last);
                self.dropped.insert(c.clone(), at);
                self.edit(|v| {
                if let Some(i) = v.chats.iter().position(|x| x.id == c) {
                    v.chats[i].msgs.retain(|m| m.at > at);
                    if v.chats[i].msgs.is_empty() {
                        v.chats.remove(i);
                    }
                }
            })
            }
            Line::Block(k, on) => self.edit(|v| {
                v.blocked.retain(|b| *b != k);
                if on {
                    v.blocked.push(k)
                }
            }),
            Line::Fade(c, s) => self.chat(&c, |c| c.fade = s),
            Line::Wall(c, w) => self.chat(&c, |c| c.wall = w),
            Line::Synced(t) => self.synced = self.synced.max(t),
            Line::Findable(on) => self.edit(|v| v.findable = on),
            Line::Receipts(on) => self.edit(|v| v.receipts = on),
            Line::Official(on) => self.edit(|v| v.official = on),
            Line::Born(y, m) => self.edit(|v| v.born = Some((y, m))),
            Line::Look(id) => self.edit(|v| drop(v.flags.insert(id, true))),
            Line::Fine(id) => self.edit(|v| {
                v.flags.insert(id.clone(), true);
                v.strikes.values_mut().for_each(|s| s.retain(|x| *x != id))
            }),
            Line::Held(l) => self.edit(|v| v.held = l),
            Line::Report(r) => self.edit(|v| {
                if !v.town.reports.iter().any(|x| x.id == r.id) {
                    v.town.reports.push(r)
                }
            }),
            Line::Done(id) => self.edit(|v| v.town.reports.retain(|r| r.id != id)),
        }
    }
    fn mark(&mut self, l: Line) {
        // the log first: if it can't be written, at least this run goes on
        let again: Line = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        self.write(l);
        self.live(again)
    }
    fn chat(&mut self, id: &str, f: impl FnOnce(&mut Chat)) {
        self.edit(|v| {
            if let Some(c) = v.chats.iter_mut().find(|c| c.id == id) {
                f(c)
            }
        })
    }
    fn fate(&mut self, m: &str, f: Fate) {
        self.edit(|v| {
            for x in v.chats.iter_mut().flat_map(|c| c.msgs.iter_mut()).filter(|x| x.id == m) {
                if x.fate != Fate::Read || f == Fate::Read {
                    x.fate = f
                }
            }
        })
    }

    // ------------------------------------------------------------ relays

    fn line(&mut self, url: &str) -> &mut Relay {
        let i = match self.pool.iter().position(|r| r.url == url) {
            Some(i) => i,
            None => {
                let key = (self.sec != [0; 32]).then_some(self.sec);
                let mut r = Relay::start(url, key, self.to.clone());
                if self.o.relays.iter().any(|u| u == url) && key.is_some() {
                    r.listen("in", self.inbox())
                }
                self.pool.push(r);
                self.pool.len() - 1
            }
        };
        &mut self.pool[i]
    }
    /// Relays we didn't know yet. Gives back which those are.
    fn more(&mut self, l: Vec<String>) -> Vec<String> {
        let new: Vec<String> = l.into_iter().filter(|u| !self.o.relays.contains(u)).take(9usize.saturating_sub(self.o.relays.len())).collect();
        self.o.relays.extend(new.iter().cloned());
        new
    }
    fn inbox(&self) -> serde_json::Value {
        // the outside of an envelope is dated up to two days back
        let mut f = json!({ "kinds": [1059], "#p": [self.me()] });
        if self.synced > 0 {
            f["since"] = json!(self.synced - 3 * 86400)
        }
        f
    }
    /// The relays someone reads, and ours, which other iSenders read too.
    fn reach(&self, k: &str) -> Vec<String> {
        let mut v = self.o.relays.clone();
        if let Some(p) = self.read(|v| v.people.get(k).cloned()) {
            v.extend(p.relays.into_iter().filter(|r| r.starts_with("wss://") && r.len() < 120).take(3))
        }
        v.sort();
        v.dedup();
        v
    }
    fn publish(&mut self, e: Event) {
        let id = e.id.clone();
        for u in self.o.relays.clone() {
            self.line(&u).say(&e)
        }
        self.going.insert(id, Going { msg: String::new(), event: e, urls: self.o.relays.clone(), tries: 0, since: Instant::now() });
    }
    /// Tells the relays who we are: where to reach us, and our name if people may find us by it.
    fn announce(&mut self) {
        let (me, on) = self.read(|v| (v.me.clone(), v.findable));
        let r: Vec<Vec<String>> = self.o.relays.iter().take(4).map(|r| vec!["relay".to_string(), r.clone()]).collect();
        let s = self.sec;
        // one note of our own kind, and nothing that other apps on these relays look for: that only draws spam
        let mut t = vec![vec!["d".to_string(), "isender".to_string()]];
        if on {
            t.push(vec!["t".into(), format!("isender:{}", norm(&me.name))]);
            t.push(vec!["t".into(), format!("isender:{}", norm(&me.handle()))]);
        }
        t.extend(r);
        if let Some(e) = Event::signed(&s, APP, now(), t, json!({ "name": if on { me.name.as_str() } else { "" } }).to_string()) {
            self.publish(e)
        }
    }
    /// 0.7.0 also left a profile that every app on these relays could find. It is emptied, but only if iSender wrote it.
    fn unlist(&mut self, e: &Event) {
        if !e.true_() || e.pubkey != self.me() {
            return;
        }
        let ours = match e.kind {
            0 => e.content.contains(ABOUT),
            10050 => !e.tags.is_empty() && e.content.is_empty() && e.tags.iter().any(|t| t.get(1).is_some_and(|u| u.contains("isender-relay"))),
            _ => false,
        };
        if ours && self.seen.insert(format!("unlist {}", e.kind)) {
            let s = self.sec;
            if let Some(e) = Event::signed(&s, e.kind, now().max(e.created_at + 1), vec![], if e.kind == 0 { "{}".into() } else { String::new() }) {
                self.publish(e)
            }
        }
    }
    /// Whether what somebody writes may come in: we know each other already, or they really have an iSender account.
    fn known(&self, k: &str) -> bool {
        self.read(|v| k == v.me.key || v.people.get(k).is_some_and(|p| p.ours) || v.chats.iter().any(|c| !c.request && c.with.iter().any(|x| x == k)))
    }
    fn wait(&mut self, e: Event) {
        let k = e.pubkey.clone();
        if !self.porch.contains_key(&k) {
            if self.porch.len() >= 400 {
                // whoever has been there longest without turning out to be anybody
                if let Some(o) = self.porch.iter().min_by_key(|x| x.1 .0).map(|x| x.0.clone()) {
                    self.porch.remove(&o);
                }
            }
            self.asked.remove(&k);
            self.meet(&k)
        }
        let p = self.porch.entry(k).or_insert((Instant::now(), 0, vec![]));
        if p.2.len() < 60 && !p.2.iter().any(|x| x.id == e.id) {
            p.2.push(e)
        }
    }
    /// The answer may have been lost, or they have only just joined.
    fn ask_again(&mut self) {
        let l: Vec<String> = self.porch.iter().filter(|(_, p)| p.1 < 6 && p.0.elapsed() > Duration::from_secs(5 << (2 * p.1.min(5)))).map(|x| x.0.clone()).take(10).collect();
        for k in l {
            self.asked.remove(&k);
            self.meet(&k);
            if let Some(p) = self.porch.get_mut(&k) {
                (p.0, p.1) = (Instant::now(), p.1 + 1)
            }
        }
    }
    /// Requests that 0.7.0 let in from people who aren't on iSender. They are asked about again, and come back if they are.
    fn sweep(&mut self) {
        let l: Vec<(String, Vec<String>)> = self.read(|v| v.chats.iter().filter(|c| c.request && !c.with.iter().any(|k| v.people.get(k).is_some_and(|p| p.ours))).map(|c| (c.id.clone(), c.msgs.iter().map(|m| m.id.clone()).collect())).collect());
        if l.is_empty() {
            return;
        }
        let text = std::fs::read_to_string(self.file()).unwrap_or_default();
        let old: Vec<Event> = text.lines().filter_map(|t| match B64.decode(t).ok().and_then(|b| unseal(&self.store, &b)).and_then(|b| serde_json::from_slice::<Line>(&b).ok()) {
            Some(Line::R(e)) if e.kind == 14 && l.iter().any(|x| x.1.contains(&e.id)) => Some(e),
            _ => None,
        }).collect();
        self.edit(|v| v.chats.retain(|c| !l.iter().any(|x| x.0 == c.id)));
        self.shorten();
        for e in old {
            self.seen.remove(&e.id);
            self.wait(e)
        }
    }
    /// Puts the locked account key where a password or a code finds it again.
    fn leave_door(&mut self, secret: &str, who: &str) -> bool {
        let Some(d) = door(secret, who, self.o.quick) else { return false };
        let name = self.read(|v| v.me.name.clone());
        let b = B64.encode(seal(&d.key, json!({ "key": hex(&self.sec), "name": name, "born": self.read(|v| v.born) }).to_string().as_bytes()));
        match Event::signed(&d.sec, APP, now(), vec![vec!["d".into(), "isender-door".into()]], b) {
            Some(e) => self.publish(e),
            None => return false,
        }
        true
    }

    // ------------------------------------------------------------ writing

    fn rumor(&mut self, chat: &str, kind: u32, tags: Vec<Vec<String>>, text: String, at: i64) -> Option<(Event, Vec<String>, i64)> {
        let (with, me, fade) = self.read(|v| v.chats.iter().find(|c| c.id == chat).map(|c| (c.with.clone(), v.me.key.clone(), c.fade)))?;
        let mut t: Vec<Vec<String>> = with.iter().map(|k| vec!["p".to_string(), k.clone()]).collect();
        t.extend(tags);
        // friends' iSenders know roughly how old each other's people are; nobody else is told
        let band = self.read(|v| if with.iter().all(|k| v.friend(k)) { v.band().number() } else { 0 });
        if band > 0 && kind == 14 {
            t.push(vec!["age".into(), band.to_string()])
        }
        Some((Event::bare(&unhex(&me)?, kind, at, t, text), with, fade))
    }
    /// Seals a message for everyone in the conversation, and for our other computers.
    fn post(&mut self, e: &Event, with: &[String], fade: i64, own: bool) {
        let until = (fade > 0).then(|| e.created_at + fade);
        let mut to = with.to_vec();
        if own {
            to.push(e.pubkey.clone())
        }
        for k in to {
            let Some(w) = unhex(&k).and_then(|p| wrap(&self.sec, &p, e, until)) else { continue };
            let urls = self.reach(&k);
            for u in &urls {
                self.line(u).say(&w)
            }
            // sent means everywhere, our own other computers included
            let msg = e.id.clone();
            self.going.insert(w.id.clone(), Going { msg, event: w, urls, tries: 0, since: Instant::now() });
        }
    }
    fn say(&mut self, chat: &str, kind: u32, tags: Vec<Vec<String>>, text: String) {
        let Some((e, with, fade)) = self.rumor(chat, kind, tags, text, now()) else { return };
        self.write(Line::R(e.clone()));
        self.accept(e.clone());
        // writing to someone lets them in
        if self.read(|v| v.chats.iter().any(|c| c.id == chat && c.request)) {
            self.mark(Line::Accept(chat.into()))
        }
        self.post(&e, &with, fade, true)
    }
    fn again(&mut self, chat: &str, id: &str) {
        let Some(m) = self.read(|v| v.chats.iter().find(|c| c.id == chat).and_then(|c| c.msgs.iter().find(|m| m.id == id).cloned())) else { return };
        if let Some((name, w, h)) = &m.pic {
            let Some(b) = self.picture(name) else { return };
            self.fate(id, Fate::Sending);
            return self.send_pic(chat, &b, *w, *h, name.clone(), m.at);
        }
        let tags = m.reply.iter().map(|r| vec!["e".to_string(), r.clone()]).collect();
        let Some((e, with, fade)) = self.rumor(chat, 14, tags, m.text.clone(), m.at) else { return };
        if e.id == id {
            self.fate(id, Fate::Sending);
            self.post(&e, &with, fade, true)
        }
    }
    fn send_pic(&mut self, chat: &str, b: &[u8], w: u32, h: u32, name: String, at: i64) {
        let n = b.len().div_ceil(CHUNK);
        let head = vec![vec!["pic".to_string(), name.clone(), n.to_string(), w.to_string(), h.to_string()]];
        let Some((e, with, fade)) = self.rumor(chat, 14, head, String::new(), at) else { return };
        if !self.seen.contains(&e.id) {
            self.write(Line::R(e.clone()));
            self.accept(e.clone());
        }
        self.post(&e, &with, fade, true);
        for (i, c) in b.chunks(CHUNK).enumerate() {
            let Some((mut p, with, fade)) = self.rumor(chat, PART, vec![vec!["part".into(), name.clone(), i.to_string(), n.to_string()]], B64.encode(c), at) else { return };
            // counts for the same message, so it's sent only when every part is
            p.id = hex(&sha(serde_json::to_string(&(0, &p.pubkey, p.created_at, p.kind, &p.tags, &p.content)).unwrap().as_bytes()));
            let keep = e.id.clone();
            let before: HashSet<String> = self.going.keys().cloned().collect();
            self.post(&p, &with, fade, with.is_empty());
            for (k, g) in &mut self.going {
                if !before.contains(k) && !g.msg.is_empty() {
                    g.msg = keep.clone()
                }
            }
        }
    }
    fn pics(&self) -> PathBuf {
        self.o.dir.join("pictures")
    }
    fn picture(&self, name: &str) -> Option<Vec<u8>> {
        good_pic(name).then(|| std::fs::read(self.pics().join(name)).ok()).flatten().and_then(|b| unseal(&self.store, &b))
    }
    fn put_picture(&self, name: &str, b: &[u8]) {
        let _ = std::fs::create_dir_all(self.pics());
        let _ = std::fs::write(self.pics().join(name), seal(&self.store, b));
    }

    // ------------------------------------------------------------ reading

    /// Takes in a message, new or from the log. False when there is nothing to do with it.
    fn accept(&mut self, e: Event) -> bool {
        if !self.seen.insert(e.id.clone()) {
            return false;
        }
        let me = self.me();
        let mut all: Vec<String> = e.tags.iter().filter(|t| t.first().is_some_and(|x| x == "p")).filter_map(|t| t.get(1)).filter(|k| unhex::<32>(k).is_some()).cloned().collect();
        all.push(e.pubkey.clone());
        all.sort();
        all.dedup();
        // a letter that isn't even addressed to us, or to half the world
        if (!all.contains(&me)) || all.len() > MOST_PEOPLE + 1 || self.read(|v| v.blocked.contains(&e.pubkey)) {
            return false;
        }
        let id = chat_id(&all);
        let at = e.created_at.min(now() + 60);
        let mine = e.pubkey == me;
        let with: Vec<String> = all.into_iter().filter(|k| *k != me).collect();
        let known = self.read(|v| v.chats.iter().any(|c| c.id == id));
        // deleted here, or past its time: the relays may still have it
        if self.dropped.get(&id).is_some_and(|t| at < *t) || self.read(|v| v.chats.iter().any(|c| c.id == id && c.fade > 0 && at + c.fade < now())) {
            return false;
        }
        match e.kind {
            14 => {
                let pic = e.tags.iter().find(|t| t.len() == 5 && t[0] == "pic" && good_pic(&t[1])).map(|t| (t[1].clone(), t[3].parse().unwrap_or(1).clamp(1, 8000), t[4].parse().unwrap_or(1).clamp(1, 8000)));
                let subject = e.tag("subject").map(|s| s.chars().filter(|c| !c.is_control()).take(60).collect::<String>());
                let fade = e.tag("fade").and_then(|f| f.parse::<i64>().ok()).filter(|f| (0..=31 * 86400).contains(f));
                if e.content.trim().is_empty() && pic.is_none() && subject.is_none() && fade.is_none() {
                    return false;
                }
                for k in &with {
                    self.meet(k)
                }
                if let Some(b) = e.tag("age").and_then(|b| b.parse::<u8>().ok()).filter(|b| !mine && *b <= 4) {
                    self.edit(|v| {
                        if let Some(p) = v.people.get_mut(&e.pubkey) {
                            p.band = b
                        }
                    })
                }
                if !mine {
                    self.judge(&e, &id)
                }
                self.edit(|v| {
                    // someone we never wrote to waits at the door
                    let stranger = !mine && !v.chats.iter().any(|c| !c.request && c.with.contains(&e.pubkey));
                    if !known {
                        v.chats.push(Chat { id: id.clone(), with: with.clone(), request: stranger, ..Default::default() })
                    }
                    let c = v.chats.iter_mut().find(|c| c.id == id).unwrap();
                    let mut m = Msg { id: e.id.clone(), from: e.pubkey.clone(), at, text: e.content.chars().take(20_000).collect(), reply: e.tag("e").map(String::from), pic, fate: if mine { Fate::Sending } else { Fate::Sent }, ..Default::default() };
                    if let Some(s) = subject {
                        if at >= c.titled {
                            (c.title, c.titled) = (s.clone(), at)
                        }
                        if m.text.trim().is_empty() && m.pic.is_none() {
                            m.note = true;
                            m.text = if s.is_empty() { "removed the name".into() } else { format!("named the conversation “{s}”") }
                        }
                    }
                    if let Some(f) = fade {
                        c.fade = f;
                        if m.text.trim().is_empty() && m.pic.is_none() {
                            m.note = true;
                            m.text = match f { 0 => "keeps messages again".into(), f if f < 86400 => format!("lets messages disappear after {} hours", f / 3600), f => format!("lets messages disappear after {} day{}", f / 86400, if f < 2 * 86400 { "" } else { "s" }) }
                        }
                    }
                    let i = c.msgs.partition_point(|x| x.at <= m.at);
                    if mine {
                        // written on another computer of ours, so they are let in
                        c.request = false
                    } else if !m.note {
                        c.unread += 1
                    }
                    c.msgs.insert(i, m)
                });
                // reactions and removals that were faster than what they are about
                let (now_, later): (Vec<Event>, Vec<Event>) = std::mem::take(&mut self.early).into_iter().partition(|x| x.tag("e") == Some(&e.id));
                self.early = later;
                for x in now_ {
                    self.seen.remove(&x.id);
                    self.accept(x);
                }
                true
            }
            5 | 7 => {
                let Some(on) = e.tag("e").map(String::from) else { return false };
                let from = e.pubkey.clone();
                let done = self.edit(|v| {
                    let Some(c) = v.chats.iter_mut().find(|c| c.id == id) else { return false };
                    let Some(i) = c.msgs.iter().position(|m| m.id == on) else { return false };
                    if e.kind == 7 {
                        let r: String = e.content.chars().take(8).collect();
                        if r.is_empty() || r == "-" { c.msgs[i].react.remove(&from); } else { c.msgs[i].react.insert(from, if r == "+" { "👍".into() } else { r }); }
                    } else if c.msgs[i].from == from {
                        // only what one wrote oneself can be taken back
                        let old = c.msgs.remove(i);
                        let c = v.chats.iter_mut().find(|c| c.id == id).unwrap();
                        c.msgs.insert(i, Msg { id: old.id, from: old.from, at: old.at, text: "took a message back".into(), note: true, fate: Fate::Sent, ..Default::default() })
                    }
                    true
                });
                if !done && self.early.len() < 500 {
                    self.early.push(e)
                }
                done || !mine
            }
            READ => {
                let Some(on) = e.tag("e").map(String::from) else { return false };
                self.edit(|v| {
                    let me = v.me.key.clone();
                    if let Some(c) = v.chats.iter_mut().find(|c| c.id == id) {
                        let at = c.msgs.iter().find(|m| m.id == on).map_or(0, |m| m.at);
                        if mine {
                            // read on another computer of ours
                            c.unread = c.msgs.iter().filter(|m| m.at > at && m.from != me && !m.note).count() as u32
                        } else {
                            c.msgs.iter_mut().filter(|m| m.from == me && m.at <= at && m.fate != Fate::Failed && !m.note).for_each(|m| m.fate = Fate::Read)
                        }
                    }
                });
                true
            }
            PART => {
                self.part(&e);
                // parts are kept as the picture, not in the log
                false
            }
            _ => false,
        }
    }
    /// Whether a message is all right for someone of our age. Decided here, and told to nobody.
    fn judge(&mut self, e: &Event, chat: &str) {
        let (me, from) = self.read(|v| (v.band(), Band::from_number(v.people.get(&e.pubkey).map_or(0, |p| p.band))));
        let j = guard::judge(me, from, guard::weigh(&e.content));
        // strangers' pictures stay covered for younger people
        let pic = me.minor() && e.tag("pic").is_some() && !self.read(|v| v.friend(&e.pubkey));
        if !j.hide && !pic {
            return;
        }
        let (k, quiet) = (e.pubkey.clone(), self.quiet);
        let n = self.edit(|v| {
            v.flags.entry(e.id.clone()).or_insert(false);
            if !j.strike {
                return 0;
            }
            let s = v.strikes.entry(k.clone()).or_default();
            if !s.contains(&e.id) {
                s.push(e.id.clone())
            }
            let n = s.len();
            if n >= guard::ASK && !quiet {
                v.warn = Some(k.clone())
            }
            n
        });
        // it goes on and on: the sender's own iSender is told, looks for itself, and asks for a review
        if n >= guard::REVIEW && !quiet {
            let l = self.read(|v| v.strikes.get(&k).cloned().unwrap_or_default());
            if let (Some(to), Some(me)) = (unhex(&k), unhex(&self.me())) {
                let mut t: Vec<Vec<String>> = vec![vec!["p".into(), k.clone()], vec!["c".into(), chat.into()]];
                t.extend(l.iter().rev().take(20).map(|i| vec!["e".to_string(), i.clone()]));
                self.post_to(&Event::bare(&me, FLAG, now(), t, String::new()), &[to])
            }
        }
    }
    /// Seals something for these keys only.
    fn post_to(&mut self, e: &Event, to: &[Key]) {
        let s = self.sec;
        self.post_as(&s, e, to)
    }
    fn post_as(&mut self, sec: &Key, e: &Event, to: &[Key]) {
        for k in to {
            let Some(w) = wrap(sec, k, e, None) else { continue };
            let urls = self.reach(&hex(k));
            for u in &urls {
                self.line(u).say(&w)
            }
            self.going.insert(w.id.clone(), Going { msg: String::new(), event: w, urls, tries: 0, since: Instant::now() });
        }
    }
    /// The administrators' keys, or a word that there are none yet.
    fn deciders(&mut self) -> Vec<Key> {
        self.read(|v| v.town.deciders()).iter().filter_map(|k| unhex(k)).collect()
    }
    /// Somebody's iSender says that what we wrote was flagged. We believe our own eyes, not theirs.
    fn flagged(&mut self, e: &Event) {
        let ids: Vec<&String> = e.tags.iter().filter(|t| t.first().is_some_and(|x| x == "e")).filter_map(|t| t.get(1)).collect();
        let (l, adult) = self.read(|v| {
            let l: Vec<String> = v.chats.iter().filter(|c| c.with.contains(&e.pubkey)).flat_map(|c| &c.msgs).filter(|m| m.from == v.me.key && ids.contains(&&m.id) && guard::weigh(&m.text) > 0).map(|m| m.text.clone()).collect();
            (l, !v.band().minor())
        });
        if l.len() < guard::REVIEW || !self.read(|v| v.held.is_empty()) {
            return;
        }
        if !adult {
            return self.edit(|v| v.error = Some("Several of your messages were flagged as not all right. Please stop writing such things.".into()));
        }
        self.mark(Line::Held(l.clone()));
        self.ask_review(l)
    }
    fn ask_review(&mut self, texts: Vec<String>) {
        let me = self.read(|v| v.me.clone());
        let r = Report { id: hex(&random::<8>()), at: now(), who: me.key.clone(), name: me.handle(), why: "Flagged several times by someone under 18".into(), texts, held: true };
        let to = self.deciders();
        if let Some(k) = unhex(&me.key) {
            self.post_to(&Event::bare(&k, REPORT, now(), vec![], serde_json::to_string(&r).unwrap_or_default()), &to)
        }
    }
    /// Whether we may write at all right now.
    fn free(&mut self) -> bool {
        let no = self.read(|v| if !v.held.is_empty() { Some("You can't write until the administrators have looked at your flagged messages.") } else if v.town.banned(&v.me.key) { Some("This account was banned by the administrators.") } else { None });
        if let Some(s) = no {
            self.edit(|v| v.error = Some(s.into()));
        }
        no.is_none()
    }

    // ------------------------------------------------------------ the community

    fn town_rules(&mut self) {
        let l = self.read(|v| v.town.deciders());
        if l.is_empty() {
            return;
        }
        let f = json!({ "kinds": [APP], "authors": l, "#d": ["isender-team", "isender-mod"] });
        for u in self.o.relays.clone() {
            self.line(&u).listen("team", f.clone())
        }
    }
    /// The store lives on iSender's own relay; the public ones have no room for files.
    fn shop_lines(&self) -> Vec<String> {
        let l: Vec<String> = self.o.relays.iter().filter(|u| u.contains("isender-relay")).cloned().collect();
        if l.is_empty() { self.o.relays.iter().take(1).cloned().collect() } else { l }
    }
    fn shop_open(&mut self, on: bool) {
        self.edit(|v| v.shop.open = on);
        self.shown.clear();
        let (team, me, staff) = self.read(|v| {
            let mut t = vec![v.town.owner.clone()];
            t.extend(v.town.list.admins.iter().chain(&v.town.list.team).cloned());
            t.retain(|k| k.len() == 64);
            t.truncate(60);
            (t, v.me.key.clone(), v.phase == Phase::Ready && v.town.role(&v.me.key) >= Role::Team)
        });
        let mut ask = vec![];
        if !team.is_empty() {
            ask.push(json!({ "kinds": [APP], "authors": team, "#t": [shop::OK], "limit": 400 }))
        }
        if me.len() == 64 {
            ask.push(json!({ "kinds": [APP], "authors": [me], "#t": [shop::LIST], "limit": 60 }))
        }
        if staff {
            ask.push(json!({ "kinds": [APP], "#t": [shop::LIST], "limit": 100 }))
        }
        if on && ask.is_empty() {
            return;
        }
        for u in self.shop_lines() {
            let r = self.line(&u);
            if on {
                r.listen("shop", ask.clone().into())
            } else {
                r.hush("shop");
                r.hush("shop-in")
            }
        }
        if on {
            self.shop_in()
        }
    }
    /// The offers the team has let in, by name. Whatever nobody has looked at isn't even asked for.
    fn shop_in(&mut self) {
        let mut l = self.read(|v| {
            let mut l: Vec<(i64, String)> = v.shop.said.iter().filter(|(k, _)| v.shop.fine(k, |k| v.town.role(k) >= Role::Team) == Some(true)).map(|(k, s)| (s.values().map(|x| x.0).max().unwrap_or(0), format!("simple-store-{}", &k[..20]))).collect();
            l.sort_by_key(|x| std::cmp::Reverse(x.0));
            l.truncate(300);
            l.into_iter().map(|x| x.1).collect::<Vec<_>>()
        });
        l.sort();
        if l.is_empty() || l == self.shown {
            return;
        }
        let ask: Vec<serde_json::Value> = l.chunks(60).map(|c| json!({ "kinds": [APP], "#d": c })).collect();
        self.shown = l;
        for u in self.shop_lines() {
            self.line(&u).listen("shop-in", ask.clone().into())
        }
    }
    fn shop_say(&mut self, e: Event) {
        let urls = self.shop_lines();
        for u in &urls {
            self.line(u).say(&e)
        }
        self.going.insert(e.id.clone(), Going { msg: String::new(), event: e, urls, tries: 0, since: Instant::now() });
    }
    /// Asks for the first pieces that are still missing.
    fn shop_ask(&mut self) {
        let Some((from, sha, b)) = self.edit(|v| v.shop.coming.as_mut().map(|c| {
            c.batch = (0..c.offer.pieces()).find(|i| !c.got.contains_key(i)).unwrap_or(0) / shop::BATCH;
            c.since = now();
            (c.offer.from.clone(), c.offer.sha.clone(), c.batch)
        })) else { return };
        for u in self.shop_lines() {
            self.line(&u).listen("shop-piece", json!({ "kinds": [APP], "authors": [from], "#x": [format!("{sha}-{b}")] }))
        }
    }
    fn shop_piece(&mut self, e: Event) {
        let was = self.read(|v| v.shop.coming.as_ref().map(|c| c.got.len()));
        match self.edit(|v| v.shop.piece(&e)) {
            Some(Ok((o, d))) => {
                self.shop_lines().iter().for_each(|u| self.line(u).hush("shop-piece"));
                let dir = self.o.dir.join("store");
                let _ = std::fs::create_dir_all(&dir);
                let p = dir.join(format!("{}.{}", &o.sha[..20], match o.sort { shop::Sort::Theme => "sstheme", shop::Sort::Wallpaper => "img", shop::Sort::Live => "mp4" }));
                let ok = std::fs::write(&p, d).is_ok();
                self.edit(|v| if ok { drop(v.shop.here.insert(o.sha, p)) } else { v.shop.note = "It couldn't be saved. There may be no room left.".into() })
            }
            Some(Err(t)) => self.edit(|v| v.shop.note = t.into()),
            None => {
                let c = self.read(|v| v.shop.coming.as_ref().map(|c| (c.got.len(), c.batch, (0..c.offer.pieces()).find(|i| !c.got.contains_key(i)).unwrap_or(0) / shop::BATCH)));
                if let Some((n, asked, next)) = c {
                    if Some(n) != was {
                        self.begged = 0
                    }
                    if next != asked {
                        self.shop_ask()
                    }
                }
            }
        }
    }
    fn shop_give(&mut self, mut o: Offer, f: &std::path::Path) -> Result<(), String> {
        let n = std::fs::metadata(f).map_or(0, |m| m.len() as usize);
        o.size = n;
        o.sha = "0".repeat(64);
        if let Some(e) = o.wrong() {
            return Err(e.into());
        }
        let d = std::fs::read(f).map_err(|_| "That file can't be read.")?;
        if !o.sort.fits(&d) {
            return Err(match o.sort { shop::Sort::Theme => "That isn't a theme file.", shop::Sort::Wallpaper => "Use a PNG, JPEG, WebP or HEIC picture.", shop::Sort::Live => "Use an MP4 video." }.into());
        }
        o.sha = hex(&sha(&d));
        o.size = d.len();
        let l = shop::notes(&self.sec, &o, &d).ok_or("It couldn't be signed.")?;
        let n = l.len();
        self.edit(|v| (v.shop.going, v.shop.note) = (Some((0, n)), String::new()));
        self.giving = Some((l.into(), HashSet::new(), n));
        self.shop_push();
        Ok(())
    }
    /// A few pieces at a time, and the offer itself only when all of them are there.
    fn shop_push(&mut self) {
        let Some((l, out, n)) = &mut self.giving else { return };
        let mut now_ = vec![];
        while out.len() < 3 && !l.is_empty() && (l.len() > 1 || out.is_empty()) {
            let e = l.pop_front().unwrap();
            out.insert(e.id.clone());
            now_.push(e)
        }
        let (left, n) = (l.len() + out.len(), *n);
        self.edit(|v| v.shop.going = (left > 0).then_some((n - left, n)));
        if left == 0 {
            self.giving = None;
            return self.edit(|v| v.shop.note = "Shared. It shows up for everybody once the team has looked at it.".into());
        }
        for e in now_ {
            self.edit(|v| v.shop.hear(&e));
            self.shop_say(e)
        }
    }
    fn town_open(&mut self, on: bool) {
        self.edit(|v| v.town.open = on);
        let c: Vec<String> = (0..town::CHANNELS.len()).map(town::channel).collect();
        for u in self.o.relays.clone() {
            let r = self.line(&u);
            if on {
                r.listen("town", json!([{ "kinds": [town::POST], "#e": c, "limit": 400 }, { "kinds": [7], "#e": c, "limit": 800 }]))
            } else {
                r.hush("town")
            }
        }
    }
    fn town_hears(&mut self, e: Event) {
        if !self.edit(|v| v.town.hear(&e)) || e.kind != town::POST {
            return;
        }
        self.meet(&e.pubkey);
        // pictures are asked for when their message is seen
        if let Some(n) = e.tag("pic").filter(|n| good_pic(n) && !self.pics().join(n).exists()).map(String::from) {
            let f = json!({ "kinds": [PART], "authors": [e.pubkey], "#x": [n] });
            for u in self.o.relays.clone() {
                self.line(&u).listen(&format!("pic-{}", &n[..12]), f.clone())
            }
        }
    }
    fn town_post(&mut self, chan: usize, text: String, reply: Option<String>, file: Option<PathBuf>) {
        let me = self.me();
        let t = text.trim().to_string();
        let role = self.read(|v| v.town.role(&me));
        let no = if chan >= town::CHANNELS.len() || town::CHANNELS[chan].3 && role < Role::Team {
            Some("Only the team writes in this channel.".to_string())
        } else if role == Role::Member && guard::weigh(&t) > 0 {
            Some("This can't be said in the community, where people of every age read along.".into())
        } else if let Some(u) = self.read(|v| v.town.muted(&me)) {
            Some(format!("An administrator has muted you for another {} minutes.", (u - now()) / 60 + 1))
        } else if role == Role::Member && self.paced.is_some_and(|p| p.elapsed() < Duration::from_secs(2)) {
            Some("Slowly, please. One message every two seconds.".into())
        } else {
            None
        };
        if let Some(s) = no {
            return self.edit(|v| v.error = Some(s));
        }
        self.paced = Some(Instant::now());
        let mut tags = vec![vec!["e".to_string(), town::channel(chan), String::new(), "root".into()]];
        if let Some(r) = reply {
            tags.push(vec!["e".into(), r, String::new(), "reply".into()])
        }
        if role >= Role::Team && self.read(|v| v.official) {
            tags.push(vec!["as".into(), "isender".into()])
        }
        let s = self.sec;
        if let Some(f) = file {
            match small_picture(&f) {
                Ok((b, w, h)) => {
                    let name = format!("{}.jpg", &hex(&sha(&b))[..32]);
                    self.put_picture(&name, &b);
                    let n = b.len().div_ceil(CHUNK);
                    for (i, c) in b.chunks(CHUNK).enumerate() {
                        let p = Event::signed(&s, PART, now(), vec![vec!["x".into(), name.clone()], vec!["part".into(), name.clone(), i.to_string(), n.to_string()]], B64.encode(c));
                        p.into_iter().for_each(|p| self.publish(p))
                    }
                    tags.push(vec!["pic".into(), name, n.to_string(), w.to_string(), h.to_string()])
                }
                Err(e) => return self.fail(&e),
            }
        }
        if let Some(e) = Event::signed(&s, town::POST, now(), tags, t) {
            self.town_hears(e.clone());
            self.publish(e)
        }
    }
    /// Publishes our own list of decisions, changed by `f`.
    fn decide(&mut self, f: impl FnOnce(&mut ModList)) {
        let me = self.me();
        if self.read(|v| v.town.role(&me)) < Role::Admin {
            return self.fail("Only administrators can do that.");
        }
        let (at, mut l) = self.read(|v| v.town.mods.get(&me).cloned()).unwrap_or_default();
        f(&mut l);
        let n = l.removed.len();
        l.removed.drain(..n.saturating_sub(800));
        l.muted.retain(|_, t| *t > now());
        let s = self.sec;
        if let Some(e) = Event::signed(&s, APP, now().max(at + 1), vec![vec!["d".into(), "isender-mod".into()]], serde_json::to_string(&l).unwrap_or_default()) {
            self.edit(|v| v.town.rule(&e));
            self.publish(e)
        }
    }
    /// Asks who somebody is, once in a while.
    fn meet(&mut self, k: &str) {
        if self.quiet && self.read(|v| v.people.contains_key(k)) || self.asked.get(k).is_some_and(|t| t.elapsed() < Duration::from_secs(3600)) || k == self.me() {
            return;
        }
        self.asked.insert(k.into(), Instant::now());
        let f = json!({ "kinds": [0, 10050, APP], "authors": [k], "limit": 6 });
        for u in self.o.relays.clone() {
            self.line(&u).listen(&format!("who-{}", &k[..12]), f.clone())
        }
    }
    /// What a relay says about somebody. The newest word counts, and only signed ones.
    fn learn(&mut self, e: &Event) -> Option<Person> {
        if !e.true_() {
            return None;
        }
        let mut p = self.read(|v| v.people.get(&e.pubkey).cloned()).unwrap_or(Person { key: e.pubkey.clone(), ..Default::default() });
        let old = p.clone();
        match e.kind {
            0 | APP if e.kind == 0 || e.tag("d") == Some("isender") => {
                let j: serde_json::Value = serde_json::from_str(&e.content).ok()?;
                let n = j.get("name").and_then(|n| n.as_str()).or(j.get("display_name").and_then(|n| n.as_str())).unwrap_or("");
                let n: String = n.chars().filter(|c| !c.is_control()).take(24).collect();
                // what iSender itself wrote wins over a general profile
                if !n.trim().is_empty() && (e.kind == APP || p.name.is_empty()) {
                    p.name = n.trim().into()
                }
                if e.kind == APP {
                    p.ours = true;
                    let l: Vec<String> = e.tags.iter().filter(|t| t.first().is_some_and(|x| x == "relay")).filter_map(|t| t.get(1).cloned()).take(5).collect();
                    if !l.is_empty() {
                        p.relays = l
                    }
                }
            }
            10050 => p.relays = e.tags.iter().filter(|t| t.first().is_some_and(|x| x == "relay")).filter_map(|t| t.get(1).cloned()).take(5).collect(),
            _ => return None,
        }
        if e.pubkey == self.me() {
            // our own name, after coming back with nothing but the key
            if !p.name.is_empty() && self.read(|v| v.me.name.is_empty()) {
                self.edit(|v| v.me.name = p.name.clone());
                self.keep(None);
            }
            return Some(p);
        }
        // about people who only knock, nothing is kept
        if p != old && (p.ours || !self.porch.contains_key(&p.key)) {
            self.mark(Line::Person(p.clone()))
        }
        if p.ours {
            for r in self.porch.remove(&p.key).map_or(vec![], |x| x.2) {
                self.take(r)
            }
        }
        Some(p)
    }
    /// A letter that may come in.
    fn take(&mut self, r: Event) {
        if self.accept(r.clone()) {
            self.write(Line::R(r.clone()));
            if r.pubkey == self.me() {
                self.mark(Line::Sent(r.id.clone()))
            } else if r.kind == 14 {
                self.tell(&r)
            }
        }
    }
    fn hear(&mut self, url: String, i: In) {
        match i {
            In::Event(sub, e) if sub == "in" => {
                if self.seen.contains(&e.id) {
                    return;
                }
                self.seen.insert(e.id.clone());
                let Some(r) = unwrap(&self.sec, &e) else { return };
                if self.seen.contains(&r.id) || (r.kind == 5 || r.kind == 7) && self.early.iter().any(|x| x.id == r.id) {
                    return;
                }
                let me = self.me();
                let before = self.read(|v| v.blocked.contains(&r.pubkey) || v.town.banned(&r.pubkey));
                match r.kind {
                    FLAG if !before => return self.flagged(&r),
                    REPORT => {
                        // only for administrators, and only what fits on a page
                        if self.read(|v| v.town.role(&me)) >= Role::Admin && r.content.len() < 60_000 {
                            if let Ok(mut x) = serde_json::from_str::<Report>(&r.content) {
                                x.id = r.id.clone();
                                x.at = r.created_at;
                                // somebody who asks for a review of themselves has to be themselves
                                x.held &= x.who == r.pubkey;
                                x.texts.truncate(30);
                                let who = x.name.clone();
                                self.mark(Line::Report(x));
                                (self.wake)(Some(Note { chat: "reports".into(), title: "A report for the administrators".into(), body: format!("About {who}") }))
                            }
                        }
                        return;
                    }
                    CLEAR => {
                        if self.read(|v| v.town.role(&r.pubkey)) >= Role::Admin {
                            self.mark(Line::Held(vec![]))
                        }
                        return;
                    }
                    _ => {}
                }
                if before {
                } else if self.known(&r.pubkey) {
                    self.take(r)
                } else {
                    self.wait(r)
                }
            }
            In::Event(sub, e) if sub == "old" => self.unlist(&e),
            In::Event(sub, e) if sub.starts_with("who-") => drop(self.learn(&e)),
            In::Event(sub, e) if sub == "town" => self.town_hears(e),
            In::Event(sub, e) if sub == "team" => {
                let was = self.read(|v| (v.town.deciders(), v.town.list.clone()));
                if self.edit(|v| v.town.rule(&e)) {
                    let (d, l) = self.read(|v| (v.town.deciders(), v.town.list.clone()));
                    if d != was.0 {
                        self.town_rules()
                    }
                    if l != was.1 && self.read(|v| v.shop.open) {
                        self.shop_open(true)
                    }
                }
            }
            In::Event(sub, e) if sub == "shop" || sub == "shop-in" => {
                if self.edit(|v| v.shop.hear(&e)) && self.ripe {
                    self.shop_in()
                }
            }
            In::Caught(sub) if sub == "shop" => {
                self.ripe = true;
                self.shop_in()
            }
            In::Event(sub, e) if sub == "shop-piece" => self.shop_piece(e),
            In::Event(sub, e) if sub.starts_with("pic-") => {
                if e.kind == PART && e.true_() {
                    self.part(&e)
                }
            }
            In::Event(sub, e) if sub == "cloud" => {
                if e.kind == APP && e.true_() && e.pubkey == self.me() && e.tag("d") == Some("simple-settings") {
                    let k = unhex(&e.pubkey).and_then(|p| shared(&self.sec, &p));
                    if let Some(t) = k.and_then(|k| unlock(&k, &e.content)) {
                        if self.read(|v| v.cloud.as_ref().is_none_or(|c| c.0 < e.created_at)) {
                            self.edit(|v| v.cloud = Some((e.created_at, t)))
                        }
                    }
                }
            }
            In::Event(sub, e) if sub == "find" => {
                if let Some(p) = self.learn(&e) {
                    if let Some((q, _, l)) = &mut self.looking {
                        // the number is worked out from the key, never taken from what someone claims
                        let fits = q.contains('#').then(|| norm(&p.handle()) == *q).unwrap_or(norm(&p.name) == *q);
                        if fits && !l.iter().any(|x| x.key == p.key) {
                            l.push(p);
                            let r = (q.clone(), Some(l.clone()));
                            self.edit(|v| v.found = Some(r))
                        }
                    }
                }
            }
            In::Event(sub, e) if sub == "door" => {
                let Some((d, _, _)) = &self.opening else { return };
                if e.kind != APP || !e.true_() || Some(&e.pubkey) != public(&d.sec).map(|p| hex(&p)).as_ref() {
                    return;
                }
                let j = B64.decode(&e.content).ok().and_then(|b| unseal(&d.key, &b)).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
                let Some(j) = j else { return };
                let (Some(k), n) = (j["key"].as_str().and_then(unhex), j["name"].as_str().unwrap_or("").to_string()) else { return };
                let born = serde_json::from_value::<Option<(i32, u32)>>(j["born"].clone()).ok().flatten();
                let secret = self.opening.take().unwrap().2;
                self.welcome(k, &n, &secret);
                if let Some((y, m)) = born.filter(|_| self.read(|v| v.born.is_none())) {
                    self.mark(Line::Born(y, m))
                }
            }
            In::Caught(sub) if sub.starts_with("who-") || sub.starts_with("pic-") || sub == "find" || sub == "door" || sub == "cloud" || sub == "old" => {
                if sub != "door" && sub != "find" {
                    if let Some(r) = self.pool.iter_mut().find(|r| r.url == url) {
                        r.hush(&sub)
                    }
                }
            }
            In::Caught(sub) if sub == "in" => {
                if now() - self.synced > 600 {
                    self.mark(Line::Synced(now()))
                }
            }
            In::Taken(id, ok, why) => {
                if self.giving.as_mut().is_some_and(|g| g.1.remove(&id)) {
                    if ok || why.starts_with("duplicate") {
                        self.shop_push()
                    } else {
                        self.giving = None;
                        self.edit(|v| (v.shop.going, v.shop.note) = (None, "The store didn't take it. Please try again later.".into()))
                    }
                }
                // "I have that one already" is as good as yes
                if ok || why.starts_with("duplicate") {
                    if let Some(g) = self.going.remove(&id) {
                        if !g.msg.is_empty() && !self.going.values().any(|x| x.msg == g.msg) {
                            self.mark(Line::Sent(g.msg))
                        }
                    }
                } else if let Some(g) = self.going.get_mut(&id) {
                    g.urls.retain(|u| *u != url)
                }
            }
            In::Up | In::Down => {
                if matches!(i, In::Up) {
                    // whatever is still on its way goes out on the new line too
                    let mut l: Vec<Event> = self.going.values().filter(|g| g.urls.contains(&url)).map(|g| g.event.clone()).collect();
                    // who we are first, then what we said, in order
                    l.sort_by_key(|e| (e.kind == 1059 || e.tag("d") == Some("isender-door"), e.created_at));
                    let r = self.line(&url);
                    l.iter().for_each(|e| r.say(e))
                }
                let l: Vec<(String, bool)> = self.o.relays.iter().map(|u| (u.clone(), self.pool.iter().any(|r| r.url == *u && r.up()))).collect();
                self.edit(|v| v.relays = l)
            }
            _ => {}
        }
    }
    /// One part of a picture. When the last one is here, it becomes the picture.
    fn part(&mut self, e: &Event) {
        let Some(t) = e.tags.iter().find(|t| t.len() == 4 && t[0] == "part" && good_pic(&t[1])) else { return };
        let (Ok(i), Ok(n), Ok(b)) = (t[2].parse::<usize>(), t[3].parse::<usize>(), B64.decode(&e.content)) else { return };
        if n > 40 || i >= n || b.len() > CHUNK || self.parts.len() > 60 || self.pics().join(&t[1]).exists() {
            return;
        }
        let name = t[1].clone();
        let p = self.parts.entry(name.clone()).or_default();
        p.got.insert(i, b);
        if p.got.len() == n {
            let whole: Vec<u8> = p.got.values().flatten().copied().collect();
            self.parts.remove(&name);
            // named after what is in it, so nobody can slip in another
            if hex(&sha(&whole))[..32] == name[..32] && crate::gfx::decode(&whole, 64).is_some() {
                self.put_picture(&name, &whole);
                self.edit(|_| ())
            }
        }
    }
    fn tell(&mut self, e: &Event) {
        let n = self.read(|v| {
            let c = v.chats.iter().find(|c| c.msgs.iter().any(|m| m.id == e.id))?;
            if c.muted || e.created_at < now() - 3600 {
                return None;
            }
            let who = v.name(&e.pubkey);
            if c.request {
                return Some(Note { chat: c.id.clone(), title: "Message request".into(), body: format!("{who} would like to write to you") });
            }
            let m = c.msgs.iter().find(|m| m.id == e.id)?;
            let t = if m.pic.is_some() { "Sent a picture".to_string() } else { m.text.chars().take(200).collect() };
            Some(Note { chat: c.id.clone(), title: if c.with.len() > 1 { v.title(c) } else { who.clone() }, body: if c.with.len() > 1 { format!("{who}: {t}") } else { t } })
        });
        if let Some(n) = n {
            (self.wake)(Some(n))
        }
    }
    /// Messages of conversations that forget are taken out when their time is over.
    fn fade(&mut self) {
        let t = now();
        let old = self.read(|v| v.chats.iter().any(|c| c.fade > 0 && c.msgs.first().is_some_and(|m| m.at + c.fade < t)));
        if old {
            self.edit(|v| v.chats.iter_mut().filter(|c| c.fade > 0).for_each(|c| c.msgs.retain(|m| m.at + c.fade >= t)));
            self.shorten()
        }
    }
    /// Writes the log anew without what is gone.
    fn shorten(&mut self) {
        let keep: HashSet<String> = self.read(|v| v.chats.iter().flat_map(|c| c.msgs.iter().map(|m| m.id.clone())).collect());
        let p = self.file();
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        let out: String = text.lines().filter(|l| {
            !matches!(B64.decode(l).ok().and_then(|b| unseal(&self.store, &b)).and_then(|b| serde_json::from_slice::<Line>(&b).ok()), Some(Line::R(e)) if e.kind == 14 && !keep.contains(&e.id))
        }).fold(String::new(), |a, l| a + l + "\n");
        let t = p.with_extension("new");
        self.log = None;
        if std::fs::write(&t, out).is_ok() {
            let _ = std::fs::rename(&t, &p);
        }
        self.log = std::fs::OpenOptions::new().create(true).append(true).open(&p).ok()
    }

    // ------------------------------------------------------------ what the window asks for

    /// Back in, on a computer that didn't know the account.
    fn welcome(&mut self, k: Key, name: &str, password: &str) {
        let own = !password.is_empty() && tidy_code(password).is_none();
        self.enter(k, name, true);
        self.edit(|v| v.password = own);
        if !self.keep(own.then_some(password)) {
            self.fail("The account is open, but it couldn't be kept in the vault of this computer.")
        }
    }
    /// Takes a conversation away here. What the relays still have of it is not taken in again.
    fn forget(&mut self, c: String) {
        let (at, last) = self.read(|v| v.chats.iter().find(|x| x.id == c).map_or((0, vec![]), |c| (c.last(), c.msgs.iter().filter(|m| m.at == c.last()).map(|m| m.id.clone()).collect())));
        self.mark(Line::Drop(c, at, last))
    }
    /// Takes a person's reports off the list.
    fn reviewed(&mut self, k: &str) {
        let l: Vec<String> = self.read(|v| v.town.reports.iter().filter(|r| r.who == k).map(|r| r.id.clone()).collect());
        l.into_iter().for_each(|i| self.mark(Line::Done(i)))
    }
    fn codes(&mut self) {
        let l: Vec<String> = (0..8).map(|_| code()).collect();
        let me = self.read(|v| v.me.clone());
        let who = me.handle();
        for c in &l {
            self.leave_door(c, "code");
        }
        let mut t = format!("iSender backup codes for {who}\nMade on {}\n\nIf you lose this computer or forget your password, open iSender anywhere, choose\n\"I already have an account\" and type one of these codes:\n\n", chrono::Local::now().format("%B %-d, %Y"));
        for c in &l {
            t += &format!("    {c}\n")
        }
        t += &format!("\nIf no code works, for example because the relays forgot it, this key always does:\n\n    {}\n\nKeep this file somewhere safe. Whoever has it can read your messages and write as you.\n", bech("nsec", &self.sec));
        let d = self.o.downloads.clone().or_else(crate::plat::downloads).unwrap_or(self.o.dir.clone());
        let p = (1..).map(|i| d.join(format!("iSender backup codes{}.txt", if i == 1 { String::new() } else { format!(" {i}") }))).find(|p| !p.exists()).unwrap();
        let at = if std::fs::write(&p, t).is_ok() { p.to_string_lossy().into_owned() } else { String::new() };
        self.edit(|v| v.codes = Some((l, at)))
    }
    fn act(&mut self, d: Do) -> bool {
        match d {
            Do::Quit => {
                // a moment for what is still on its way
                let t = Instant::now();
                while !self.going.is_empty() && self.pool.iter().any(|r| r.up()) && t.elapsed() < Duration::from_secs(4) {
                    if let Ok((u, i)) = self.from.recv_timeout(Duration::from_millis(100)) {
                        if !matches!(i, In::Ask(_)) {
                            self.hear(u, i)
                        }
                    }
                }
                return false;
            }
            Do::Born(y, m) => {
                if guard::age(y, m) < guard::LEAST {
                    self.fail("iSender is for people of 13 and older. Everything else in Simple Shell is yours all the same.")
                } else if self.read(|v| v.born.is_none()) {
                    self.mark(Line::Born(y, m));
                    if self.read(|v| v.band().minor()) {
                        self.mark(Line::Findable(false));
                        self.announce()
                    }
                }
            }
            Do::Uncover(id, fine) => self.mark(if fine { Line::Fine(id) } else { Line::Look(id) }),
            Do::WarnSeen => self.edit(|v| v.warn = None),
            Do::Report(k, why, block) => {
                let to = self.deciders();
                let (name, texts, minor) = self.read(|v| {
                    let ids = v.strikes.get(&k).cloned().unwrap_or_default();
                    let t: Vec<String> = v.chats.iter().flat_map(|c| &c.msgs).chain(v.town.posts.iter().flatten()).filter(|m| m.from == k && (ids.contains(&m.id) || v.flags.contains_key(&m.id))).rev().take(20).map(|m| m.text.clone()).collect();
                    (v.people.get(&k).map_or(format!("#{}", number(&k)), |p| p.handle()), t, v.band().minor())
                });
                let r = Report { id: hex(&random::<8>()), at: now(), who: k.clone(), name, why: why.chars().take(300).collect(), texts, held: false };
                if to.is_empty() {
                    self.edit(|v| v.error = Some("There are no administrators to report to yet. Blocking works all the same.".into()))
                } else {
                    // from a key that is used once, so a report says nothing about who made it
                    let one = if minor { new_key() } else { self.sec };
                    if let Some(p) = public(&one) {
                        let e = Event::bare(&p, REPORT, now(), vec![], serde_json::to_string(&r).unwrap_or_default());
                        self.post_as(&one, &e, &to)
                    }
                }
                self.edit(|v| v.warn = None);
                if block {
                    return self.act(Do::Block(k, true));
                }
            }
            Do::Shop(on) => {
                if on && self.read(|v| v.phase != Phase::Ready) {
                    if let Some(b) = std::fs::read(self.o.dir.join("community.json")).ok().and_then(|b| town::read_owner(&b)) {
                        self.edit(|v| v.town.owner = b)
                    }
                    self.town_rules();
                    self.news()
                }
                self.shop_open(on)
            }
            Do::ShopGet(o) => {
                let team = self.read(|v| v.shop.fine(&o.sha, |k| v.town.role(k) >= Role::Team) == Some(true) || v.town.role(&v.me.key) >= Role::Team && v.phase == Phase::Ready);
                if team && o.wrong().is_none() {
                    self.begged = 0;
                    self.edit(|v| (v.shop.coming, v.shop.note) = (Some(shop::Coming { offer: *o, since: now(), ..Default::default() }), String::new()));
                    self.shop_ask()
                }
            }
            Do::ShopStop => {
                self.edit(|v| v.shop.coming = None);
                self.shop_lines().iter().for_each(|u| self.line(u).hush("shop-piece"))
            }
            Do::ShopGive(o, f) => {
                if !self.free() {
                    let t = self.edit(|v| v.error.take()).unwrap_or_default();
                    self.edit(|v| v.shop.note = t)
                } else if self.read(|v| v.phase == Phase::Ready) && self.giving.is_none() {
                    if let Err(e) = self.shop_give(*o, &f) {
                        self.edit(|v| (v.shop.going, v.shop.note) = (None, e))
                    }
                }
            }
            Do::ShopSay(k, ok) => {
                let s = self.sec;
                if self.read(|v| v.phase == Phase::Ready && v.town.role(&v.me.key) >= Role::Team) {
                    if let Some(e) = shop::verdict(&s, &k, ok) {
                        self.edit(|v| v.shop.hear(&e));
                        self.shop_say(e)
                    }
                }
            }
            Do::ShopSeen => self.edit(|v| v.shop.note.clear()),
            Do::ShopTake(k) => {
                let s = self.sec;
                if let Some(e) = shop::gone(&s, &k).filter(|_| self.read(|v| v.phase == Phase::Ready && v.shop.all.iter().any(|o| o.sha == k && o.from == v.me.key))) {
                    self.edit(|v| v.shop.hear(&e));
                    self.shop_say(e)
                }
            }
            Do::Town(on) => {
                // whoever has no account, or hasn't opened it yet, may still look around
                if on && self.read(|v| v.phase != Phase::Ready) {
                    if let Some(b) = std::fs::read(self.o.dir.join("community.json")).ok().and_then(|b| town::read_owner(&b)) {
                        self.edit(|v| v.town.owner = b)
                    }
                    self.town_rules();
                    self.news()
                }
                self.town_open(on)
            }
            Do::Post { chan, text, reply, file } => {
                if self.free() {
                    self.town_post(chan, text, reply, file)
                }
            }
            Do::Like { chan, id, with } => {
                if chan < town::CHANNELS.len() && self.free() {
                    let me = self.me();
                    let on = self.read(|v| v.town.posts[chan].iter().find(|m| m.id == id).and_then(|m| m.react.get(&me)) == Some(&with));
                    let s = self.sec;
                    let t = vec![vec!["e".to_string(), town::channel(chan)], vec!["e".into(), id], vec!["k".into(), town::POST.to_string()]];
                    if let Some(e) = Event::signed(&s, 7, now(), t, if on { "-".into() } else { with }) {
                        self.edit(|v| v.town.hear(&e));
                        self.publish(e)
                    }
                }
            }
            Do::Role(k, r) => {
                let me = self.me();
                if self.read(|v| v.town.role(&me)) != Role::Owner {
                    self.fail("Only the owner chooses who is on the team.")
                } else {
                    let (at, mut l) = self.read(|v| (v.town.listed, v.town.list.clone()));
                    l.admins.retain(|x| *x != k);
                    l.team.retain(|x| *x != k);
                    match r {
                        Role::Admin => l.admins.push(k),
                        Role::Team => l.team.push(k),
                        _ => {}
                    }
                    let s = self.sec;
                    if let Some(e) = Event::signed(&s, APP, now().max(at + 1), vec![vec!["d".into(), "isender-team".into()]], serde_json::to_string(&l).unwrap_or_default()) {
                        self.edit(|v| v.town.rule(&e));
                        self.publish(e);
                        self.town_rules()
                    }
                }
            }
            Do::Remove(id) => self.decide(|l| l.removed.push(id)),
            Do::Hush(k, secs) => self.decide(|l| drop(if secs > 0 { l.muted.insert(k, now() + secs) } else { l.muted.remove(&k) })),
            Do::Ban(k, on) => {
                self.decide(|l| {
                    l.banned.retain(|b| *b != k);
                    if on {
                        l.banned.push(k.clone())
                    }
                });
                self.reviewed(&k)
            }
            Do::Cleared(k) => {
                let me = self.me();
                if self.read(|v| v.town.role(&me)) >= Role::Admin {
                    if let (Some(to), Some(m)) = (unhex(&k), unhex(&me)) {
                        self.post_to(&Event::bare(&m, CLEAR, now(), vec![vec!["p".into(), k.clone()]], String::new()), &[to])
                    }
                    self.reviewed(&k)
                }
            }
            Do::Owner(k) => {
                if self.read(|v| v.town.owner != k) {
                    self.edit(|v| v.town.owner = k);
                    self.town_rules();
                    // a review that found nobody the first time
                    let l = self.read(|v| v.held.clone());
                    if !l.is_empty() {
                        self.ask_review(l)
                    }
                }
            }
            Do::Relays(l) => {
                let new = self.more(l);
                let ready = self.read(|v| v.phase == Phase::Ready);
                if !new.is_empty() && (ready || self.read(|v| v.town.open)) {
                    for u in &new {
                        self.line(u);
                    }
                    self.town_rules();
                    if self.read(|v| v.town.open) {
                        self.town_open(true)
                    }
                    if ready {
                        self.announce()
                    }
                }
            }
            Do::Releases(l) => self.edit(|v| v.town.releases(l)),
            Do::Redraw => self.edit(|_| ()),
            Do::Leave(t) => {
                let s = self.sec;
                if let Some(e) = unhex(&self.me()).and_then(|p| shared(&s, &p)).and_then(|k| lock(&k, &t)).and_then(|c| Event::signed(&s, APP, now(), vec![vec!["d".into(), "simple-settings".into()]], c)) {
                    self.edit(|v| v.cloud = Some((e.created_at, t)));
                    self.publish(e)
                }
            }
            Do::Join(n, p, born) => {
                if guard::age(born.0, born.1) < guard::LEAST {
                    self.fail("iSender is for people of 13 and older. Everything else in Simple Shell is yours all the same.");
                    return true;
                }
                let n = match good_name(&n) { Ok(n) => n, Err(e) => { self.fail(e); return true } };
                if !p.is_empty() {
                    if let Err(e) = good_password(&p) {
                        self.fail(e);
                        return true;
                    }
                }
                self.edit(|v| v.busy = Some("Making your account".into()));
                (self.wake)(None);
                self.enter(new_key(), &n, true);
                self.edit(|v| v.password = !p.is_empty());
                self.mark(Line::Born(born.0, born.1));
                if self.read(|v| v.band().minor()) {
                    // younger people are found by those they tell, not by everybody
                    self.mark(Line::Findable(false))
                }
                if !self.keep((!p.is_empty()).then_some(p.as_str())) {
                    self.fail("The account couldn't be kept in the vault of this computer, so please save the backup codes.")
                }
                self.announce();
                if !p.is_empty() {
                    let who = self.read(|v| v.me.handle());
                    self.leave_door(&p, &who);
                }
                self.codes()
            }
            Do::Enter(who, p) => {
                self.edit(|v| (v.busy, v.error) = (Some("Looking for your account".into()), None));
                (self.wake)(None);
                let (secret, who) = match tidy_code(&p) { Some(c) => (c, "code".to_string()), None => (p, norm(&who)) };
                let Some(d) = door(&secret, &who, self.o.quick) else { self.fail("That didn't work."); return true };
                let Some(k) = public(&d.sec) else { return true };
                self.opening = Some((d, Instant::now(), secret));
                let f = json!({ "kinds": [APP], "authors": [hex(&k)] });
                for u in self.o.relays.clone() {
                    self.line(&u).listen("door", f.clone())
                }
            }
            Do::EnterKey(s) => match unbech("nsec", &s).or_else(|| unhex(s.trim())) {
                Some(k) if public(&k).is_some() => {
                    let me = hex(&public(&k).unwrap());
                    self.welcome(k, "", "");
                    // the name is what the relays remember
                    let f = json!({ "kinds": [APP, 0], "authors": [me], "limit": 4 });
                    for u in self.o.relays.clone() {
                        self.line(&u).listen("who-me", f.clone())
                    }
                }
                _ => self.fail("That isn't a key from an iSender backup file."),
            },
            Do::Unlock(p) => {
                let Some(k) = crate::vault::get(self.o.vault).and_then(|b| serde_json::from_slice::<Kept>(&b).ok()) else { return true };
                let s = door(&p, &k.public, self.o.quick).and_then(|d| unseal(&d.key, &B64.decode(&k.locked).ok()?)).and_then(|b| b.try_into().ok());
                match s {
                    Some(s) => self.enter(s, &k.name, false),
                    None => self.fail("That isn't the password."),
                }
            }
            Do::Look(q) => {
                let t = q.trim().to_string();
                self.edit(|v| v.found = Some((t.clone(), None)));
                if let Some(k) = unbech("npub", &t).or_else(|| unhex(&t)) {
                    // somebody's code is exact; no search needed
                    let k = hex(&k);
                    self.asked.remove(&k);
                    self.meet(&k);
                    self.edit(|v| {
                        let p = v.people.get(&k).cloned().unwrap_or(Person { key: k, ..Default::default() });
                        v.found = Some((t, Some(vec![p])))
                    });
                    return true;
                }
                let n = norm(&t);
                self.looking = Some((n.clone(), Instant::now(), vec![]));
                let f = json!({ "kinds": [APP], "#t": [format!("isender:{n}")], "limit": 20 });
                for u in self.o.relays.clone() {
                    self.line(&u).listen("find", f.clone())
                }
            }
            Do::Open(mut l) => {
                let me = self.me();
                l.retain(|k| *k != me && unhex::<32>(k).is_some());
                l.truncate(MOST_PEOPLE);
                l.iter().for_each(|k| self.meet(k));
                let mut all = l.clone();
                all.push(me);
                let id = chat_id(&all);
                l.sort();
                self.edit(|v| {
                    v.found = None;
                    if !v.chats.iter().any(|c| c.id == id) {
                        v.chats.push(Chat { id, with: l, ..Default::default() })
                    }
                })
            }
            Do::Say { .. } | Do::Pic { .. } | Do::React(..) | Do::Title(..) if !self.free() => {}
            Do::Say { chat, text, reply } => {
                let t = text.trim();
                if !t.is_empty() {
                    // relays take only so much at once
                    let v: Vec<char> = t.chars().collect();
                    for (i, c) in v.chunks(6000).enumerate() {
                        self.say(&chat, 14, reply.iter().filter(|_| i == 0).map(|r| vec!["e".to_string(), r.clone()]).collect(), c.iter().collect())
                    }
                }
            }
            Do::Pic { chat, file } => match small_picture(&file) {
                Ok((b, w, h)) => {
                    let name = format!("{}.jpg", &hex(&sha(&b))[..32]);
                    self.put_picture(&name, &b);
                    self.send_pic(&chat, &b, w, h, name, now())
                }
                Err(e) => self.fail(&e),
            },
            Do::React(c, m, r) => {
                let me = self.me();
                let on = self.read(|v| v.chats.iter().find(|x| x.id == c).and_then(|x| x.msgs.iter().find(|y| y.id == m)).is_some_and(|y| y.react.get(&me) == Some(&r)));
                self.say(&c, 7, vec![vec!["e".into(), m]], if on { "-".into() } else { r })
            }
            Do::Unsend(c, m) => self.say(&c, 5, vec![vec!["e".into(), m]], String::new()),
            Do::Again(c, m) => self.again(&c, &m),
            Do::Seen(c) => {
                let l = self.read(|v| v.chats.iter().find(|x| x.id == c).filter(|x| x.unread > 0).map(|x| (x.msgs.iter().rev().find(|m| m.from != v.me.key && !m.note).map(|m| (m.id.clone(), m.at)), x.request, x.with.clone(), v.receipts)));
                if let Some((Some((m, at)), request, with, on)) = l {
                    self.mark(Line::Seen(c.clone(), at));
                    self.chat(&c, |c| c.unread = 0);
                    if !request {
                        if let Some((e, _, _)) = self.rumor(&c, READ, vec![vec!["e".into(), m]], String::new(), now()) {
                            self.seen.insert(e.id.clone());
                            // our other computers hear it in any case, the others only if they may
                            self.post(&e, if on { &with } else { &[] }, 86400, true);
                            self.going.values_mut().filter(|g| g.msg == e.id).for_each(|g| g.msg.clear())
                        }
                    }
                }
            }
            Do::Accept(c) => self.mark(Line::Accept(c)),
            Do::Drop(c) => {
                self.forget(c);
                self.shorten()
            }
            Do::Block(k, on) => {
                self.mark(Line::Block(k.clone(), on));
                if on {
                    if let Some(c) = self.read(|v| v.chats.iter().find(|c| c.with == [k.clone()]).map(|c| c.id.clone())) {
                        self.forget(c);
                        self.shorten()
                    }
                }
            }
            Do::Mute(c, on) => self.mark(Line::Mute(c, on)),
            Do::Pin(c, on) => self.mark(Line::Pin(c, on)),
            Do::Fade(c, s) => {
                self.say(&c, 14, vec![vec!["fade".into(), s.to_string()]], String::new());
                self.fade()
            }
            Do::Title(c, t) => self.say(&c, 14, vec![vec!["subject".into(), t.trim().chars().take(60).collect()]], String::new()),
            Do::Rename(n) => match good_name(&n) {
                Ok(n) => {
                    self.edit(|v| (v.me.name, v.error) = (n, None));
                    if !self.read(|v| v.password) {
                        self.keep(None);
                    } else if let Some(mut k) = crate::vault::get(self.o.vault).and_then(|b| serde_json::from_slice::<Kept>(&b).ok()) {
                        k.name = self.read(|v| v.me.name.clone());
                        crate::vault::put(self.o.vault, &serde_json::to_vec(&k).unwrap_or_default());
                    }
                    self.announce()
                }
                Err(e) => self.fail(e),
            },
            Do::Password(p) => {
                if p.is_empty() {
                    self.keep(None);
                    self.edit(|v| v.password = false)
                } else if let Err(e) = good_password(&p) {
                    self.fail(e)
                } else {
                    self.edit(|v| (v.busy, v.error) = (Some("Setting the password".into()), None));
                    (self.wake)(None);
                    let ok = self.keep(Some(&p));
                    let who = self.read(|v| v.me.handle());
                    self.leave_door(&p, &who);
                    self.edit(|v| (v.busy, v.password) = (None, ok))
                }
            }
            Do::Codes => {
                self.edit(|v| v.busy = Some("Making new codes".into()));
                (self.wake)(None);
                self.codes();
                self.edit(|v| v.busy = None)
            }
            Do::CodesSeen => self.edit(|v| v.codes = None),
            Do::Wall(c, w) => self.mark(Line::Wall(c, w.chars().take(60).collect())),
            Do::WallPic(c, p) => {
                let b = std::fs::read(&p).ok().and_then(|b| crate::gfx::decode(&b, 1600)).and_then(|p| crate::pictures::to_jpeg(&p, 84).ok());
                match b {
                    Some(b) => {
                        let n = format!("{}.jpg", &hex(&sha(&b))[..32]);
                        self.put_picture(&n, &b);
                        self.mark(Line::Wall(c, n))
                    }
                    None => self.fail("That picture can't be used."),
                }
            }
            Do::Findable(on) => {
                self.mark(Line::Findable(on));
                self.announce()
            }
            Do::Receipts(on) => self.mark(Line::Receipts(on)),
            Do::Reconnect => {
                if self.read(|v| v.phase == Phase::Ready) {
                    self.pool.clear();
                    for u in self.o.relays.clone() {
                        self.line(&u);
                    }
                    self.town_rules();
                    if self.read(|v| v.town.open) {
                        self.town_open(true)
                    }
                }
            }
            Do::Official(on) => self.mark(Line::Official(on)),
            Do::SignOut => {
                crate::vault::drop(self.o.vault);
                self.log = None;
                let _ = std::fs::remove_file(self.file());
                let _ = std::fs::remove_dir_all(self.pics());
                self.pool.clear();
                self.seen.clear();
                self.going.clear();
                (self.sec, self.store, self.synced) = ([0; 32], [0; 32], 0);
                self.edit(|v| *v = View { ticks: v.ticks, ..Default::default() })
            }
        }
        true
    }
    fn run(mut self) {
        let mut tick = Instant::now();
        loop {
            // asleep unless something comes in, or a second has passed
            let wait = if self.pool.is_empty() { Duration::from_secs(3600) } else { Duration::from_millis(1000) };
            let mut next = match self.from.recv_timeout(wait) {
                Ok(x) => Some(x),
                Err(RecvTimeoutError::Disconnected) => return,
                Err(_) => None,
            };
            while let Some((u, i)) = next {
                match i {
                    In::Ask(d) => {
                        if !self.act(*d) {
                            return;
                        }
                    }
                    i => self.hear(u, i),
                }
                next = self.from.try_recv().ok()
            }
            if tick.elapsed() > Duration::from_secs(1) {
                tick = Instant::now();
                self.minute()
            }
            if std::mem::take(&mut self.changed) {
                (self.wake)(None)
            }
        }
    }
    /// Asks the project's repository who runs the community and what is new, a few times a day.
    fn news(&mut self) {
        self.asked_news = Instant::now();
        let Some(f) = self.o.fetch else { return };
        let (to, dir) = (self.to.clone(), self.o.dir.clone());
        std::thread::spawn(move || {
            let ask = |d: Do| drop(to.send((String::new(), In::Ask(Box::new(d)))));
            if let Some(b) = f("https://raw.githubusercontent.com/gdnarrator-sketch/simple-shell/main/community.json") {
                if serde_json::from_slice::<serde_json::Value>(&b).is_ok_and(|v| v.is_object()) {
                    let _ = std::fs::write(dir.join("community.json"), &b);
                    ask(Do::Relays(town::read_relays(&b)));
                    if let Some(k) = town::read_owner(&b) {
                        ask(Do::Owner(k))
                    }
                    let l = town::read_pictures(&b);
                    super::pics::keep(&dir, &l);
                    for (k, file, sum) in l {
                        if super::pics::has(&k, &sum) {
                            continue;
                        }
                        if let Some(d) = f(&format!("https://raw.githubusercontent.com/gdnarrator-sketch/simple-shell/main/community/{file}")) {
                            if super::pics::put(&dir, &k, &sum, &d) {
                                ask(Do::Redraw)
                            }
                        }
                    }
                }
            }
            if let Some(b) = f("https://api.github.com/repos/gdnarrator-sketch/simple-shell/releases?per_page=20") {
                ask(Do::Releases(town::read_releases(&b)))
            }
        });
    }
    /// Once a second: what takes too long, what is forgotten, which lines aren't needed.
    fn minute(&mut self) {
        if self.read(|v| v.shop.coming.as_ref().is_some_and(|c| c.since + 8 < now())) {
            self.begged += 1;
            if self.begged > 5 {
                self.edit(|v| (v.shop.coming, v.shop.note) = (None, "It didn't arrive. Check your connection and try again.".into()))
            } else {
                self.shop_ask()
            }
        }
        if self.asked_news.elapsed() > Duration::from_secs(6 * 3600) && self.read(|v| v.phase == Phase::Ready) {
            self.news()
        }
        if self.looking.as_ref().is_some_and(|l| l.1.elapsed() > Duration::from_secs(7)) {
            let (_, _, l) = self.looking.take().unwrap();
            self.edit(|v| {
                if let Some(f) = &mut v.found {
                    f.1.get_or_insert(l);
                }
            });
            self.pool.iter_mut().for_each(|r| r.hush("find"))
        }
        if self.opening.as_ref().is_some_and(|o| o.1.elapsed() > Duration::from_secs(20)) {
            self.opening = None;
            self.pool.iter_mut().for_each(|r| r.hush("door"));
            self.fail("No account opens with that. Check the name with its number, and the password or code.")
        }
        let late: Vec<String> = self.going.iter().filter(|(_, g)| g.since.elapsed() > Duration::from_secs(20) || g.urls.is_empty()).map(|(k, _)| k.clone()).collect();
        for k in late {
            let g = self.going.get_mut(&k).unwrap();
            g.tries += 1;
            g.since = Instant::now();
            let any = self.pool.iter().any(|r| r.up());
            let g = self.going.get_mut(&k).unwrap();
            if !any {
                // no internet: wait for it, don't give up
                g.tries = 0;
                continue;
            }
            if g.tries > 3 || g.urls.is_empty() {
                let g = self.going.remove(&k).unwrap();
                if !g.msg.is_empty() {
                    self.mark(Line::Failed(g.msg))
                }
                continue;
            }
            let (e, urls) = (g.event.clone(), g.urls.clone());
            for u in urls {
                self.line(&u).say(&e)
            }
        }
        self.ask_again();
        self.fade();
        let own = self.o.relays.clone();
        self.pool.retain(|r| own.contains(&r.url) || r.used.elapsed() < Duration::from_secs(300) || !r.quiet())
    }
}
pub fn good_pic(n: &str) -> bool {
    n.len() == 36 && n.ends_with(".jpg") && n.as_bytes()[..32].iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
/// Any picture, made small enough to travel in envelopes, and without what cameras write into it.
fn small_picture(p: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    let b = std::fs::read(p).map_err(|_| "The picture couldn't be read.")?;
    let im = crate::gfx::decode(&b, 1280).ok_or("That isn't a picture iSender can send.")?;
    for (px, q) in [(1280, 80), (1280, 66), (1100, 60), (900, 56), (720, 50), (560, 45)] {
        let im = crate::gfx::shrink(im.clone(), px);
        let j = crate::pictures::to_jpeg(&im, q)?;
        if j.len() <= CHUNK * 7 {
            return Ok((j, im.width(), im.height()));
        }
    }
    Err("That picture is too large to send.".into())
}
pub fn default_relays() -> Vec<String> {
    static R: OnceLock<Vec<String>> = OnceLock::new();
    R.get_or_init(|| RELAYS.iter().map(|s| s.to_string()).collect()).clone()
}
impl View {
    /// A picture of a conversation, once all of it is here.
    pub fn picture(&self, name: &str) -> Option<Vec<u8>> {
        #[cfg(target_arch = "wasm32")]
        return crate::guest::ask("picture", name);
        #[cfg(not(target_arch = "wasm32"))]
        good_pic(name).then(|| std::fs::read(self.dir.join("pictures").join(name)).ok()).flatten().and_then(|b| unseal(&self.store, &b))
    }
}
#[cfg(test)]
mod tests {
    use super::super::wire::small;
    use super::*;
    fn at(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ss-isender-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    struct Desk {
        e: Engine,
        notes: Arc<Mutex<Vec<Note>>>,
    }
    fn desk(dir: &Path, vault: &'static str, relays: &[String]) -> Desk {
        let notes: Arc<Mutex<Vec<Note>>> = Default::default();
        let n = notes.clone();
        let e = Engine::start(Options { dir: dir.into(), relays: relays.to_vec(), vault, quick: true, downloads: Some(dir.into()), fetch: None }, move |x| n.lock().unwrap().extend(x));
        Desk { e, notes }
    }
    impl Desk {
        fn until<T>(&self, what: &str, f: impl Fn(&View) -> Option<T>) -> T {
            let t = Instant::now();
            loop {
                if let Some(x) = f(&self.e.view.lock().unwrap()) {
                    return x;
                }
                if t.elapsed() > Duration::from_secs(25) {
                    let v = self.e.view.lock().unwrap();
                    panic!("{what} never happened. {:?} {:?} {:?} {:#?}", v.found, v.error, v.relays, v.chats)
                }
                std::thread::sleep(Duration::from_millis(10))
            }
        }
        /// A notice follows a moment after the message can be seen.
        fn told(&self, what: &str, f: impl Fn(&Note) -> bool) {
            let t = Instant::now();
            while !self.notes.lock().unwrap().iter().any(&f) {
                assert!(t.elapsed() < Duration::from_secs(10), "no notice of {what}: {:?}", self.notes.lock().unwrap());
                std::thread::sleep(Duration::from_millis(10))
            }
        }
        fn do_(&self, d: Do) {
            self.e.send(d)
        }
        fn join(&self, n: &str, p: &str) -> Person {
            self.born(n, p, 1990)
        }
        fn born(&self, n: &str, p: &str, year: i32) -> Person {
            self.do_(Do::Join(n.into(), p.into(), (year, 1)));
            self.until("joining", |v| (v.phase == Phase::Ready && v.codes.is_some()).then(|| v.me.clone()))
        }
        fn chat(&self, with: &[&Person]) -> String {
            self.do_(Do::Open(with.iter().map(|p| p.key.clone()).collect()));
            let mut l: Vec<String> = with.iter().map(|p| p.key.clone()).collect();
            l.sort();
            self.until("the chat", |v| v.chats.iter().find(|c| c.with == l).map(|c| c.id.clone()))
        }
        fn say(&self, c: &str, t: &str) {
            self.do_(Do::Say { chat: c.into(), text: t.into(), reply: None })
        }
        fn hears(&self, t: &str) -> (Chat, Msg) {
            self.until(t, |v| v.chats.iter().find_map(|c| c.msgs.iter().find(|m| m.text == t).map(|m| (c.clone(), m.clone()))))
        }
    }
    #[test]
    fn three_people_talk() {
        let (r1, kept) = small::start();
        let (r2, _) = small::start();
        // one of the relays is always broken, and nobody should mind
        let relays = [r1, r2, "ws://127.0.0.1:9".to_string()];
        let (da, db, dc) = (at("a"), at("b"), at("c"));
        for k in ["ta", "tb", "tc", "ta2", "ta3"] {
            crate::vault::drop(k)
        }
        let (a, b, c) = (desk(&da, "ta", &relays), desk(&db, "tb", &relays), desk(&dc, "tc", &relays));
        a.do_(Do::Join("x".into(), String::new(), (1990, 1)));
        a.until("a short name is refused", |v| v.error.clone());
        a.do_(Do::Join("Ann".into(), "short".into(), (1990, 1)));
        a.until("a weak password is refused", |v| v.error.clone().filter(|e| e.contains("longer")));
        let ann = a.join("Ann", "four random words here");
        let ben = b.join("Ben", "");
        let cat = c.join("Cat", "");
        // ---- found by name, with the number that belongs to the key
        while !kept.lock().unwrap().iter().any(|e| e.tag("d") == Some("isender") && e.pubkey == ben.key) {
            std::thread::sleep(Duration::from_millis(10)) // he has only just joined
        }
        a.do_(Do::Look(ben.handle().to_uppercase()));
        let f = a.until("finding Ben", |v| v.found.clone().and_then(|f| f.1).filter(|l| !l.is_empty()));
        assert_eq!((f.len(), &f[0].key, f[0].name.as_str()), (1, &ben.key, "Ben"));
        a.do_(Do::Look("nobody here".into()));
        a.until("finding nobody", |v| v.found.clone().filter(|f| f.0 == "nobody here").and_then(|f| f.1).filter(|l| l.is_empty()));
        // ---- a first message is a request, an answer lets it in
        let id = a.chat(&[&ben]);
        a.say(&id, "Hello Ben");
        let (ch, m) = b.hears("Hello Ben");
        assert!(ch.request && ch.unread == 1 && m.from == ann.key);
        b.until("knowing Ann", |v| (v.name(&ann.key) == "Ann").then_some(()));
        a.until("it is sent", |v| (v.chats.first()?.msgs.first()?.fate == Fate::Sent).then_some(()));
        b.do_(Do::Say { chat: ch.id.clone(), text: "Hi Ann! 👋".into(), reply: Some(m.id.clone()) });
        let (_, r) = a.hears("Hi Ann! 👋");
        assert_eq!(r.reply.as_deref(), Some(m.id.as_str()));
        b.until("let in", |v| (!v.chats.first()?.request).then_some(()));
        b.told("the request", |n| n.title == "Message request");
        a.told("the answer", |n| n.title == "Ben" && n.body == "Hi Ann! 👋");
        // ---- read, reactions, taking back
        b.do_(Do::Seen(ch.id.clone()));
        a.until("read", |v| (v.chats.first()?.msgs.first()?.fate == Fate::Read).then_some(()));
        b.do_(Do::React(ch.id.clone(), m.id.clone(), "❤️".into()));
        a.until("a heart", |v| (v.chats.first()?.msgs.first()?.react.get(&ben.key).map(|s| s.as_str()) == Some("❤️")).then_some(()));
        b.do_(Do::React(ch.id.clone(), m.id.clone(), "❤️".into()));
        a.until("no heart", |v| v.chats.first()?.msgs.first()?.react.is_empty().then_some(()));
        a.say(&id, "oops");
        let (_, o) = b.hears("oops");
        // only Ann can take it back
        b.do_(Do::Unsend(ch.id.clone(), o.id.clone()));
        a.do_(Do::Unsend(id.clone(), o.id));
        b.hears("took a message back");
        // ---- a picture, in parts
        let p = da.join("p.png");
        let mut im = image::RgbImage::new(900, 600);
        im.enumerate_pixels_mut().for_each(|(x, y, c)| *c = image::Rgb([(x * 7 ^ y * 3) as u8, (x / 3) as u8, (y * x / 90) as u8]));
        im.save(&p).unwrap();
        a.do_(Do::Pic { chat: id.clone(), file: p });
        let b2 = b.until("the picture", |v| v.chats.first()?.msgs.iter().find_map(|m| m.pic.clone()).and_then(|p| v.picture(&p.0)));
        assert!(b2.len() > 21_000 && crate::gfx::decode(&b2, 2000).unwrap().width() > 400, "{}", b2.len());
        // ---- a group, with a name
        let g = a.chat(&[&ben, &cat]);
        a.say(&g, "All together");
        let (gc, _) = c.hears("All together");
        assert_eq!((gc.id.clone(), gc.with.len()), (g.clone(), 2));
        b.hears("All together");
        c.do_(Do::Title(g.clone(), "Trip".into()));
        a.until("the name", |v| (v.chats.iter().find(|x| x.id == g)?.title == "Trip").then_some(()));
        c.say(&g, "Works for me");
        a.hears("Works for me");
        b.hears("Works for me");
        // ---- nobody outside can read a word
        {
            let k = kept.lock().unwrap();
            let all = serde_json::to_string(&*k).unwrap();
            assert!(!all.contains("Hello Ben") && !all.contains("All together") && !all.contains("Works for me"));
            assert!(k.iter().filter(|e| e.kind == 1059).all(|e| ![&ann.key, &ben.key, &cat.key].contains(&&e.pubkey)), "an envelope says who it is from");
        }
        // ---- blocked
        b.do_(Do::Block(cat.key.clone(), true));
        b.until("blocking", |v| (v.blocked.len() == 1).then_some(()));
        let cb = c.chat(&[&ben]);
        c.say(&cb, "let me in");
        c.until("sent all the same", |v| (v.chats.iter().find(|x| x.id == cb)?.msgs.first()?.fate == Fate::Sent).then_some(()));
        a.say(&id, "after the block");
        b.hears("after the block");
        assert!(!b.e.view.lock().unwrap().chats.iter().any(|x| x.msgs.iter().any(|m| m.text == "let me in")));
        // ---- closed and opened again: everything is there, behind the password
        let codes = a.until("the codes", |v| v.codes.clone());
        assert_eq!(codes.0.len(), 8);
        let file = std::fs::read_to_string(&codes.1).unwrap();
        assert!(codes.0.iter().all(|c| file.contains(c)));
        let log = std::fs::read_to_string(da.join(format!("{}.log", &ann.key[..16]))).unwrap();
        assert!(!log.contains("Hello") && log.lines().count() > 10);
        assert!(!String::from_utf8_lossy(&crate::vault::get("ta").unwrap()).contains("\"key\""), "the key lies open");
        drop(a);
        let a = desk(&da, "ta", &relays);
        assert_eq!(a.e.view.lock().unwrap().phase, Phase::Locked);
        a.do_(Do::Unlock("wrong words entirely".into()));
        a.until("refused", |v| v.error.clone());
        a.do_(Do::Unlock("four random words here".into()));
        a.until("open again", |v| (v.phase == Phase::Ready && v.chats.len() == 2).then_some(()));
        let (x, _) = a.hears("Hi Ann! 👋");
        assert!(x.msgs.iter().any(|m| m.pic.is_some()) && x.msgs.iter().any(|m| m.note));
        // ---- on another computer: with the password, and with a code
        let d2 = desk(&at("a2"), "ta2", &relays);
        d2.do_(Do::Enter(ann.handle(), "four random words here".into()));
        d2.until("in by password", |v| (v.phase == Phase::Ready && v.me.key == ann.key && v.me.name == "Ann").then_some(()));
        d2.hears("Hi Ann! 👋");
        d2.hears("Works for me");
        let d3 = desk(&at("a3"), "ta3", &relays);
        d3.do_(Do::Enter(String::new(), codes.0[3].to_lowercase()));
        d3.until("in by code", |v| (v.phase == Phase::Ready && v.me.key == ann.key).then_some(()));
        d3.hears("after the block");
        // both hear what comes from now on
        b.say(&ch.id, "to every computer");
        a.hears("to every computer");
        d2.hears("to every computer");
        d3.hears("to every computer");
        // ---- deleted conversations stay deleted
        d2.do_(Do::Drop(id.clone()));
        d2.until("deleted", |v| (!v.chats.iter().any(|c| c.id == id)).then_some(()));
        drop(d2);
        let d2 = desk(&std::env::temp_dir().join(format!("ss-isender-{}-a2", std::process::id())), "ta2", &relays);
        d2.do_(Do::Unlock("four random words here".into()));
        d2.until("open", |v| (v.phase == Phase::Ready).then_some(()));
        b.say(&ch.id, "a new start");
        let (x, _) = d2.hears("a new start");
        assert_eq!(x.msgs.len(), 1);
        d3.do_(Do::SignOut);
        d3.until("signed out", |v| (v.phase == Phase::New && v.chats.is_empty()).then_some(()));
        assert!(crate::vault::get("ta3").is_none());
        for (k, d) in [("ta", da), ("tb", db), ("tc", dc)] {
            crate::vault::drop(k);
            let _ = std::fs::remove_dir_all(d);
        }
    }
    /// Against a real relay: `SS_RELAY=wss://… cargo test real_relay`. Without it there is nothing to do.
    #[test]
    fn real_relay() {
        let Ok(r) = std::env::var("SS_RELAY") else { return };
        let relays: Vec<String> = r.split(',').map(|s| s.to_string()).collect();
        for k in ["ra", "rb"] {
            crate::vault::drop(k)
        }
        let (a, b) = (desk(&at("ra"), "ra", &relays), desk(&at("rb"), "rb", &relays));
        let ann = a.join("Relay test A", "four random words here");
        let ben = b.join("Relay test B", "");
        a.do_(Do::Look(ben.handle()));
        a.until("finding B", |v| v.found.clone().and_then(|f| f.1).filter(|l| l.iter().any(|p| p.key == ben.key)));
        let id = a.chat(&[&ben]);
        a.say(&id, "Hello through a real relay");
        let (ch, m) = b.hears("Hello through a real relay");
        assert!(ch.request && m.from == ann.key);
        b.do_(Do::Say { chat: ch.id.clone(), text: "And back again".into(), reply: None });
        a.hears("And back again");
        // a picture with much detail
        let n = 900u32;
        let mut x = 7u32;
        let px: Vec<u8> = (0..n * n * 3).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 26) as u8 + 90 }).collect();
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 80).encode(&px, n, n, image::ExtendedColorType::Rgb8).unwrap();
        let f = std::env::temp_dir().join("ss-relay-big.jpg");
        std::fs::write(&f, jpg).unwrap();
        a.do_(Do::Pic { chat: id.clone(), file: f });
        assert_eq!(a.until("no complaint", |v| Some(v.error.clone())), None);
        let m = b.until("a picture", |v| v.chats.first()?.msgs.iter().find(|m| m.pic.is_some()).cloned());
        let name = m.pic.unwrap().0;
        b.until("all of it", |v| v.picture(&name).map(|b| println!("{} bytes", b.len())));
        println!("{:?}", a.until("status", |v| Some(v.relays.clone())));
    }
    #[test]
    fn the_store_shows_what_the_team_has_seen() {
        let (r, _) = small::start();
        let relays = [r];
        for k in ["so", "sm", "sg"] {
            crate::vault::drop(k)
        }
        let (own, maker, guest) = (desk(&at("so"), "so", &relays), desk(&at("sm"), "sm", &relays), desk(&at("sg"), "sg", &relays));
        let (o, m) = (own.join("Boss", ""), maker.join("Ann", ""));
        for d in [&own, &maker, &guest] {
            d.do_(Do::Owner(o.key.clone()));
            d.do_(Do::Shop(true))
        }
        let mut b = b"\x89PNG".to_vec();
        b.extend((0..1_700_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8));
        let f = std::env::temp_dir().join(format!("ss-store-{}.png", std::process::id()));
        std::fs::write(&f, &b).unwrap();
        let of = Offer { sort: shop::Sort::Wallpaper, name: "Noise".into(), by: "Ann".into(), ..Default::default() };
        maker.do_(Do::ShopGive(Box::new(Offer { name: "send nudes".into(), ..of.clone() }), f.clone()));
        maker.until("a bad name", |v| (!v.shop.note.is_empty()).then_some(()));
        maker.do_(Do::ShopGive(Box::new(of), f.clone()));
        let got = own.until("the offer", |v| v.shop.all.first().cloned());
        assert_eq!((got.from.as_str(), got.size), (m.key.as_str(), b.len()));
        let team = |v: &View, s: &str| v.shop.fine(s, |k| v.town.role(k) >= Role::Team);
        assert_eq!(team(&guest.e.view.lock().unwrap(), &got.sha), None);
        // nobody can get it, or let it in, before the team has
        guest.do_(Do::ShopGet(Box::new(got.clone())));
        maker.do_(Do::ShopSay(got.sha.clone(), true));
        std::thread::sleep(Duration::from_millis(300));
        assert!(guest.e.view.lock().unwrap().shop.coming.is_none() && team(&guest.e.view.lock().unwrap(), &got.sha).is_none());
        assert!(guest.e.view.lock().unwrap().shop.all.is_empty(), "it isn't even sent");
        own.do_(Do::ShopSay(got.sha.clone(), true));
        guest.until("the team's yes", |v| (team(v, &got.sha) == Some(true) && !v.shop.all.is_empty()).then_some(()));
        guest.do_(Do::ShopGet(Box::new(got.clone())));
        let p = guest.until("the file", |v| v.shop.here.get(&got.sha).cloned());
        assert!(std::fs::read(&p).unwrap() == b);
        maker.until("done", |v| v.shop.going.is_none().then_some(()));
        std::thread::sleep(Duration::from_millis(1100));
        maker.do_(Do::ShopTake(got.sha.clone()));
        guest.until("it gone", |v| v.shop.all.is_empty().then_some(()));
        let _ = std::fs::remove_file(f);
    }
    #[test]
    fn younger_people_are_safe_and_the_community_works() {
        use chrono::Datelike;
        let year = chrono::Local::now().year();
        let (r, kept) = small::start();
        let relays = [r];
        for k in ["ga", "gk", "go", "gt"] {
            crate::vault::drop(k)
        }
        let (adult, kid, own, teen) = (desk(&at("ga"), "ga", &relays), desk(&at("gk"), "gk", &relays), desk(&at("go"), "go", &relays), desk(&at("gt"), "gt", &relays));
        kid.do_(Do::Join("Tim".into(), String::new(), (year - 10, 1)));
        kid.until("too young", |v| v.error.clone().filter(|e| e.contains("13")));
        let (a, k, o, t) = (adult.join("Rex", ""), kid.born("Kim", "", year - 14), own.join("Boss", ""), teen.born("Lee", "", year - 14));
        for d in [&adult, &kid, &own, &teen] {
            d.do_(Do::Owner(o.key.clone()))
        }
        // a fourteen-year-old can't be found by name, and nothing on the relays tells their age
        adult.do_(Do::Look(k.handle()));
        assert!(adult.until("looking", |v| v.found.clone().and_then(|f| f.1)).is_empty());
        assert!(!serde_json::to_string(&*kept.lock().unwrap()).unwrap().contains("born"));
        // ---- a grown-up keeps writing what they shouldn't
        let c = adult.chat(&[&k]);
        adult.say(&c, "Hi Kim, nice to meet you");
        kid.hears("Hi Kim, nice to meet you");
        kid.say(&c, "Hi");
        adult.hears("Hi");
        adult.say(&c, "you are so sexy");
        let (_, m) = kid.hears("you are so sexy");
        assert!(kid.e.view.lock().unwrap().covered(&m));
        kid.do_(Do::Uncover(m.id.clone(), true));
        kid.until("a false alarm", |v| (!v.covered(&m) && v.strikes[&a.key].is_empty()).then_some(()));
        for i in 0..4 {
            adult.say(&c, &format!("send nudes {i}"))
        }
        kid.until("the question whether to block", |v| (v.warn.as_deref() == Some(a.key.as_str())).then_some(()));
        assert!(adult.e.view.lock().unwrap().held.is_empty(), "four isn't enough yet");
        adult.say(&c, "send nudes again");
        // the sender's own iSender sees it too, and stops
        assert_eq!(adult.until("held", |v| (!v.held.is_empty()).then(|| v.held.len())), 5);
        adult.say(&c, "please");
        adult.until("refused", |v| v.error.clone().filter(|e| e.contains("administrators")));
        // the owner gets it, with what was flagged and nothing about whom it was written to
        let rep = own.until("the review", |v| v.town.reports.iter().find(|r| r.held).cloned());
        assert!(rep.who == a.key && rep.texts.len() == 5 && rep.texts.iter().all(|t| t.starts_with("send nudes")));
        assert!(!serde_json::to_string(&rep).unwrap().contains(&k.key) && !rep.why.contains("Kim"));
        own.do_(Do::Cleared(a.key.clone()));
        adult.until("free again", |v| v.held.is_empty().then_some(()));
        own.until("off the list", |v| v.town.reports.is_empty().then_some(()));
        kid.do_(Do::Report(a.key.clone(), "Keeps asking for pictures".into(), true));
        let rep = own.until("the report", |v| v.town.reports.first().cloned());
        assert!(!rep.held && rep.why.contains("pictures") && !rep.texts.is_empty());
        kid.until("blocked", |v| v.blocked.contains(&a.key).then_some(()));
        // ---- between two of the same age, it isn't held against anyone
        let c2 = teen.chat(&[&k]);
        teen.say(&c2, "hey its Lee");
        kid.hears("hey its Lee");
        kid.say(&c2, "hey");
        teen.hears("hey");
        teen.until("friends", |v| v.friend(&k.key).then_some(()));
        teen.say(&c2, "that movie was lewd lol");
        let (_, m) = kid.hears("that movie was lewd lol");
        assert!(!kid.e.view.lock().unwrap().covered(&m), "leniency between people of an age");
        // ---- the community
        for d in [&adult, &kid, &own] {
            d.do_(Do::Town(true))
        }
        own.do_(Do::Post { chan: 1, text: "Welcome everyone".into(), reply: None, file: None });
        let said = |d: &Desk, i: usize, t: &str| {
            let t = t.to_string();
            d.until(&t.clone(), move |v| v.town.posts[i].iter().find(|m| m.text == t).cloned())
        };
        let w = said(&kid, 1, "Welcome everyone");
        kid.do_(Do::Like { chan: 1, id: w.id.clone(), with: "🎉".into() });
        own.until("the reaction", |v| (v.town.posts[1][0].react.len() == 1).then_some(()));
        kid.do_(Do::Post { chan: 0, text: "I post updates".into(), reply: None, file: None });
        kid.until("not here", |v| v.error.clone().filter(|e| e.contains("team")));
        adult.do_(Do::Post { chan: 2, text: "nudes anyone".into(), reply: None, file: None });
        adult.until("not said", |v| v.error.clone().filter(|e| e.contains("community")));
        adult.do_(Do::Post { chan: 2, text: "hello community".into(), reply: None, file: None });
        said(&kid, 2, "hello community");
        // ---- the team can speak as iSender, and nobody else
        own.do_(Do::Official(true));
        own.do_(Do::Post { chan: 1, text: "A word from iSender".into(), reply: None, file: None });
        let m = said(&kid, 1, "A word from iSender");
        assert_eq!(kid.e.view.lock().unwrap().by(&m), "iSender");
        own.do_(Do::Official(false));
        own.do_(Do::Post { chan: 1, text: "And from me".into(), reply: None, file: None });
        let m = said(&kid, 1, "And from me");
        {
            let v = kid.e.view.lock().unwrap();
            assert_eq!(v.by(&m), v.name(&o.key));
        }
        adult.do_(Do::Official(true));
        std::thread::sleep(Duration::from_millis(2100));
        adult.do_(Do::Post { chan: 2, text: "trust me".into(), reply: None, file: None });
        let m = said(&kid, 2, "trust me");
        assert!(!kid.e.view.lock().unwrap().speaks(&m));
        own.do_(Do::Role(t.key.clone(), Role::Admin));
        teen.until("made administrator", |v| (v.town.role(&t.key) == Role::Admin).then_some(()));
        let p = said(&own, 2, "hello community");
        teen.do_(Do::Remove(p.id));
        kid.until("removed", |v| (!v.town.posts[2].iter().any(|m| m.text == "hello community")).then_some(()));
        own.do_(Do::Ban(a.key.clone(), true));
        adult.until("banned", |v| v.town.banned(&a.key).then_some(()));
        adult.do_(Do::Post { chan: 2, text: "again".into(), reply: None, file: None });
        adult.until("banned means banned", |v| v.error.clone().filter(|e| e.contains("banned")));
        // ---- settings for one's other computers, readable by nobody else
        kid.do_(Do::Leave("{\"look\":\"Tahoe\"}".into()));
        std::thread::sleep(Duration::from_millis(400));
        assert!(!serde_json::to_string(&*kept.lock().unwrap()).unwrap().contains("Tahoe"));
        for k in ["ga", "gk", "go", "gt"] {
            crate::vault::drop(k);
            let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("ss-isender-{}-{k}", std::process::id())));
        }
    }
    /// Bots of the network the relays belong to find every new account. They don't get in; people on iSender do.
    #[test]
    fn spam_stays_out() {
        let (r1, kept) = small::start();
        let relays = [r1];
        let (dl, dm) = (at("sl"), at("sm"));
        for k in ["sl", "sm"] {
            crate::vault::drop(k)
        }
        let l = desk(&dl, "sl", &relays);
        let lee = l.join("Lee", "");
        while !kept.lock().unwrap().iter().any(|e| e.tag("d") == Some("isender") && e.pubkey == lee.key) {
            std::thread::sleep(Duration::from_millis(10))
        }
        assert!(!kept.lock().unwrap().iter().any(|e| matches!(e.kind, 0 | 10050)), "a new account isn't announced to other apps");
        // a bot with an ordinary profile, over a line of its own
        let (to, _from) = channel();
        let bot = new_key();
        let me = public(&bot).unwrap();
        let mut line = Relay::start(&relays[0], Some(bot), to);
        line.say(&Event::signed(&bot, 0, now(), vec![], json!({ "name": "Macintosh" }).to_string()).unwrap());
        line.say(&Event::signed(&bot, 10050, now(), vec![vec!["relay".into(), relays[0].clone()]], String::new()).unwrap());
        let letter = |t: &str| Event::bare(&me, 14, now(), vec![vec!["p".into(), lee.key.clone()]], t.into());
        for t in ["Hi! Win prizes", "Are you there?"] {
            line.say(&wrap(&bot, &unhex(&lee.key).unwrap(), &letter(t), None).unwrap())
        }
        // Mia is real, and writes after it
        let m = desk(&dm, "sm", &relays);
        m.join("Mia", "");
        let c = m.chat(&[&lee]);
        m.say(&c, "Hello Lee");
        let (ch, _) = l.hears("Hello Lee");
        assert!(ch.request);
        std::thread::sleep(Duration::from_millis(1500));
        let n = l.notes.lock().unwrap().clone();
        assert!(n.iter().filter(|n| n.title == "Message request").count() == 1 && n.iter().all(|n| !n.body.contains("Macintosh")), "{n:?}");
        assert_eq!(l.e.view.lock().unwrap().chats.len(), 1);
        // ---- what 0.7.0 let in goes away at the next start, and its profile is emptied
        l.do_(Do::Quit);
        drop(l);
        std::thread::sleep(Duration::from_millis(300));
        let k: Kept = serde_json::from_slice(&crate::vault::get("sl").unwrap()).unwrap();
        let sec: Key = unhex(&k.key).unwrap();
        let store = sha(&[b"isender store 1", &sec[..]].concat());
        let p = dl.join(format!("{}.log", &lee.key[..16]));
        let mut t = std::fs::read_to_string(&p).unwrap();
        t += &(B64.encode(seal(&store, &serde_json::to_vec(&Line::R(letter("Old spam"))).unwrap())) + "\n");
        std::fs::write(&p, t).unwrap();
        line.say(&Event::signed(&sec, 0, now(), vec![], json!({ "name": "Lee", "about": ABOUT }).to_string()).unwrap());
        while !kept.lock().unwrap().iter().any(|e| e.kind == 0 && e.pubkey == lee.key) {
            std::thread::sleep(Duration::from_millis(10))
        }
        let l = desk(&dl, "sl", &relays);
        l.hears("Hello Lee");
        assert_eq!(l.e.view.lock().unwrap().chats.len(), 1, "only Mia is left");
        assert!(l.e.view.lock().unwrap().chats[0].request);
        let t0 = Instant::now();
        while kept.lock().unwrap().iter().any(|e| e.kind == 0 && e.pubkey == lee.key && e.content.contains("Lee")) {
            assert!(t0.elapsed() < Duration::from_secs(10), "the profile stays");
            std::thread::sleep(Duration::from_millis(10))
        }
        // ---- once somebody turns out to be on iSender after all, what they wrote is there
        line.say(&Event::signed(&bot, APP, now(), vec![vec!["d".into(), "isender".into()]], json!({ "name": "Mac" }).to_string()).unwrap());
        l.hears("Old spam");
        for k in ["sl", "sm"] {
            crate::vault::drop(k)
        }
        let _ = (std::fs::remove_dir_all(&dl), std::fs::remove_dir_all(&dm));
    }
    #[test]
    fn names_and_passwords() {
        assert_eq!(good_name("  Ann   Lee ").unwrap(), "Ann Lee");
        assert!(good_name("a").is_err() && good_name("<b>x</b>").is_err() && good_name(&"x".repeat(25)).is_err());
        assert!(good_password("password").is_err() && good_password("aaaaaaaaaaaa1").is_err());
        assert!(good_password("four random words here").is_ok() && good_password("Blue7canoe!").is_ok());
        assert_eq!(number(&"ab".repeat(32)).len(), 4);
    }
}
