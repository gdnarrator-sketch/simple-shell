//! Simple Drop: hands files to another PC in the same network, or to a phone.
//!
//! Nobody sees this PC unless its owner turns that on, and nothing is taken in before somebody here says yes. Between
//! two PCs everything is locked with keys made for that one time. Both show the same four digits: if they differ,
//! somebody sits in between. What arrives goes into Downloads, marked as coming from elsewhere, and is never opened.
use crate::sender::crypt::{hex, new_key, public, random, sha, shared, unhex, Key};
use chacha20::cipher::{KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;
const GROUP: Ipv4Addr = Ipv4Addr::new(239, 77, 52, 73);
const PORT: u16 = 52_733;
const PART: usize = 256 << 10;
const MOST: usize = 5_000;
fn odd(e: impl std::fmt::Display) -> String { e.to_string() }

#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub id: String,
    pub name: String,
    pub laptop: bool,
    pub at: SocketAddr,
    pub seen: Instant,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The other side hasn't answered yet, or this one hasn't
    Asking,
    Going,
    Done,
    /// Why not
    No(String),
}
/// Something on its way, out or in.
#[derive(Clone, Debug)]
pub struct Deal {
    pub n: u64,
    pub out: bool,
    pub who: String,
    pub files: Vec<(String, u64)>,
    pub code: String,
    pub stage: Stage,
    pub done: u64,
    pub all: u64,
    /// Where it was put
    pub put: Vec<PathBuf>,
}
#[derive(Serialize, Deserialize)]
struct Card { v: u8, id: String, name: String, laptop: bool, port: u16 }
#[derive(Serialize, Deserialize)]
struct Offer { files: Vec<(String, u64)> }

#[derive(Default)]
struct State {
    near: Vec<Near>,
    deals: Vec<Deal>,
    answers: Vec<(u64, bool)>,
}
static ALL: Mutex<State> = Mutex::new(State { near: vec![], deals: vec![], answers: vec![] });
static NEXT: AtomicU64 = AtomicU64::new(1);
/// Counts up whenever something changed, for whoever draws it
pub static TURN: AtomicU64 = AtomicU64::new(0);
type Knock = Box<dyn Fn() + Send + Sync>;
static KNOCK: OnceLock<Knock> = OnceLock::new();
static ME: OnceLock<(String, String, bool)> = OnceLock::new();
/// Which round of being seen is on: zero for none. Older rounds end by themselves.
static SEEN: AtomicU64 = AtomicU64::new(0);
static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
static LOOKS: AtomicBool = AtomicBool::new(false);

fn turn() { TURN.fetch_add(1, Relaxed); }
/// Who this PC is, and what to do when somebody wants to hand something over.
pub fn start(name: &str, laptop: bool, knock: Knock) {
    let _ = ME.set((hex(&random::<8>()), if name.is_empty() { "PC".into() } else { name.chars().take(40).collect() }, laptop));
    let _ = KNOCK.set(knock);
}
fn me() -> (String, String, bool) { ME.get().cloned().unwrap_or_else(|| ("0".into(), "PC".into(), false)) }
pub fn my_name() -> String { me().1 }
pub fn near() -> Vec<Near> { ALL.lock().unwrap().near.iter().filter(|n| n.seen.elapsed() < Duration::from_secs(9)).cloned().collect() }
pub fn deals() -> Vec<Deal> { ALL.lock().unwrap().deals.clone() }
/// The question somebody has to answer, if there is one.
pub fn question() -> Option<Deal> { ALL.lock().unwrap().deals.iter().find(|d| !d.out && d.stage == Stage::Asking && !d.files.is_empty()).cloned() }
pub fn answer(n: u64, yes: bool) { ALL.lock().unwrap().answers.push((n, yes)); turn() }
/// Stops one that is on its way, or takes a finished one off the list.
pub fn clear(n: u64) { ALL.lock().unwrap().deals.retain(|d| d.n != n); turn() }
fn with(n: u64, f: impl FnOnce(&mut Deal)) -> bool {
    let mut a = ALL.lock().unwrap();
    let r = a.deals.iter_mut().find(|d| d.n == n).map(f).is_some();
    drop(a);
    turn();
    r
}

// ---------------------------------------------------------------- being seen, and looking around

/// Whether others can see this PC, and until when if not for good.
pub fn seen() -> (bool, Option<Duration>) {
    let u = *UNTIL.lock().unwrap();
    (SEEN.load(Relaxed) > 0, u.map(|u| u.saturating_duration_since(Instant::now())))
}
pub fn hide() { SEEN.store(0, Relaxed); *UNTIL.lock().unwrap() = None; turn() }
/// Lets others see this PC, for a while or until told otherwise.
pub fn show(long: Option<Duration>) -> Res<()> {
    *UNTIL.lock().unwrap() = long.map(|d| Instant::now() + d);
    if SEEN.load(Relaxed) > 0 { turn(); return Ok(()) }
    let l = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(odd)?;
    l.set_nonblocking(true).map_err(odd)?;
    let port = l.local_addr().map_err(odd)?.port();
    let round = NEXT.fetch_add(1, Relaxed);
    SEEN.store(round, Relaxed);
    let on = move || {
        if SEEN.load(Relaxed) != round { return false }
        if UNTIL.lock().unwrap().is_some_and(|u| u < Instant::now()) { hide(); return false }
        true
    };
    if let Ok(u) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)) {
        let _ = u.join_multicast_v4(&GROUP, &Ipv4Addr::UNSPECIFIED);
        let _ = u.set_read_timeout(Some(Duration::from_millis(700)));
        std::thread::spawn(move || {
            let (id, name, laptop) = me();
            let card = serde_json::to_vec(&Card { v: 1, id, name, laptop, port }).unwrap_or_default();
            let mut b = [0u8; 512];
            while on() {
                if let Ok((n, from)) = u.recv_from(&mut b) { if &b[..n] == b"simple-drop?1" && local(from.ip()) { let _ = u.send_to(&card, from); } }
            }
        });
    }
    std::thread::spawn(move || {
        while on() {
            match l.accept() {
                Ok((s, from)) if local(from.ip()) => {
                    // a handful at once, so nobody can bury this PC in questions
                    if ALL.lock().unwrap().deals.iter().filter(|d| !d.out && matches!(d.stage, Stage::Asking | Stage::Going)).count() >= 4 { continue }
                    let _ = s.set_nonblocking(false);
                    std::thread::spawn(move || { let _ = take(s); });
                }
                _ => std::thread::sleep(Duration::from_millis(120)),
            }
        }
    });
    turn();
    Ok(())
}
/// In the same house, not somewhere on the internet.
pub fn local(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.segments()[0] & 0xffc0 == 0xfe80 || a.segments()[0] & 0xfe00 == 0xfc00,
    }
}
/// Looks for others as long as somebody wants to know.
pub fn look(on: bool) {
    if LOOKS.swap(on, Relaxed) || !on { return }
    std::thread::spawn(|| {
        let Ok(u) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { LOOKS.store(false, Relaxed); return };
        let _ = u.set_broadcast(true);
        let _ = u.set_read_timeout(Some(Duration::from_millis(400)));
        let mine = me().0;
        let mut last: Option<Instant> = None;
        let mut b = [0u8; 1024];
        while LOOKS.load(Relaxed) {
            if last.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                last = Some(Instant::now());
                for a in [GROUP, Ipv4Addr::BROADCAST] { let _ = u.send_to(b"simple-drop?1", (a, PORT)); }
                let mut s = ALL.lock().unwrap();
                let n = s.near.len();
                s.near.retain(|n| n.seen.elapsed() < Duration::from_secs(9));
                if s.near.len() != n { turn() }
            }
            let Ok((n, from)) = u.recv_from(&mut b) else { continue };
            let Ok(c) = serde_json::from_slice::<Card>(&b[..n]) else { continue };
            if c.v != 1 || c.id == mine || !local(from.ip()) { continue }
            let mut s = ALL.lock().unwrap();
            let new = Near { name: plain(&c.name), id: c.id, laptop: c.laptop, at: SocketAddr::new(from.ip(), c.port), seen: Instant::now() };
            let i = s.near.iter().position(|x| x.id == new.id);
            match i {
                Some(i) => s.near[i] = new,
                None if s.near.len() < 40 => { s.near.push(new); turn() }
                _ => {}
            }
        }
    });
}
/// A name somebody else chose, without anything that isn't meant to be read.
fn plain(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')).take(40).collect();
    if t.trim().is_empty() { "Somebody".into() } else { t.trim().into() }
}

// ---------------------------------------------------------------- the line between two PCs

/// Everything on it is locked and counted, so nothing can be read, changed, left out or said twice.
pub(crate) struct Line {
    s: TcpStream,
    out: (Key, u64),
    back: (Key, u64),
}
fn tag(k: &Key, n: u64, b: &[u8]) -> Hmac<Sha256_> {
    let mut m = Hmac::<Sha256_>::new_from_slice(&sha(&[&k[..], b"seal"].concat())).expect("any length");
    m.update(&n.to_le_bytes());
    m.update(b);
    m
}
type Sha256_ = sha2::Sha256;
fn stir(k: &Key, n: u64, b: &mut [u8]) {
    let mut v = [0u8; 12];
    v[4..].copy_from_slice(&n.to_le_bytes());
    chacha20::ChaCha20::new(k.into(), &v.into()).apply_keystream(b)
}
impl Line {
    pub fn new(s: TcpStream, out: Key, back: Key) -> Line { Line { s, out: (out, 0), back: (back, 0) } }
    pub fn patience(&self, d: Duration) { let _ = self.s.set_read_timeout(Some(d)); }
    pub fn say(&mut self, b: &[u8]) -> Res<()> {
        let mut v = b.to_vec();
        stir(&self.out.0, self.out.1, &mut v);
        let t = tag(&self.out.0, self.out.1, &v).finalize().into_bytes();
        self.out.1 += 1;
        self.s.write_all(&(v.len() as u32).to_le_bytes()).and_then(|_| self.s.write_all(&v)).and_then(|_| self.s.write_all(&t)).map_err(odd)
    }
    pub fn hear(&mut self, most: usize) -> Res<Vec<u8>> {
        let mut v = frame(&mut self.s, most)?;
        let mut t = [0u8; 32];
        self.s.read_exact(&mut t).map_err(odd)?;
        tag(&self.back.0, self.back.1, &v).verify_slice(&t).map_err(|_| "Somebody changed this on the way")?;
        stir(&self.back.0, self.back.1, &mut v);
        self.back.1 += 1;
        Ok(v)
    }
}
pub(crate) fn frame(s: &mut impl Read, most: usize) -> Res<Vec<u8>> {
    let mut n = [0u8; 4];
    s.read_exact(&mut n).map_err(odd)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > most { return Err("Not something we understand".into()) }
    let mut v = vec![0; n];
    s.read_exact(&mut v).map_err(odd)?;
    Ok(v)
}
pub(crate) fn put(s: &mut impl Write, b: &[u8]) -> Res<()> { s.write_all(&(b.len() as u32).to_le_bytes()).and_then(|_| s.write_all(b)).map_err(odd) }
/// The keys for both ways and the four digits, from what both sides made for this one time.
fn agree(sec: &Key, from: &Key, to: &Key, other: &Key) -> Res<(Key, Key, String)> {
    let s = shared(sec, other).ok_or("The other side's key isn't one")?;
    let all = [&s[..], from, to].concat();
    let part = |w: &[u8]| sha(&[&all, w].concat());
    let n = u32::from_le_bytes(part(b"code")[..4].try_into().unwrap()) % 10_000;
    Ok((part(b"there"), part(b"back"), format!("{n:04}")))
}
/// The one who gives promises a key first and shows it last, so nobody in between can try out keys until the digits fit.
fn greet(mut s: TcpStream, name: &str) -> Res<(Line, String, String)> {
    let sec = new_key();
    let pb = public(&sec).ok_or("No key")?;
    put(&mut s, format!("{}\n{name}", hex(&sha(&pb))).as_bytes())?;
    let v = String::from_utf8(frame(&mut s, 512)?).map_err(odd)?;
    let (k, who) = v.split_once('\n').ok_or("Not something we understand")?;
    let other: Key = unhex(k).ok_or("Not something we understand")?;
    put(&mut s, hex(&pb).as_bytes())?;
    let (a, b, code) = agree(&sec, &pb, &other, &other)?;
    Ok((Line { s, out: (a, 0), back: (b, 0) }, plain(who), code))
}
fn welcome(mut s: TcpStream, name: &str) -> Res<(Line, String, String)> {
    let sec = new_key();
    let pb = public(&sec).ok_or("No key")?;
    let v = String::from_utf8(frame(&mut s, 512)?).map_err(odd)?;
    let (promise, who) = v.split_once('\n').ok_or("Not something we understand")?;
    let (promise, who) = (promise.to_string(), plain(who));
    put(&mut s, format!("{}\n{name}", hex(&pb)).as_bytes())?;
    let other: Key = unhex(std::str::from_utf8(&frame(&mut s, 128)?).map_err(odd)?).ok_or("Not something we understand")?;
    if hex(&sha(&other)) != promise { return Err("Somebody changed this on the way".into()) }
    let (a, b, code) = agree(&sec, &other, &pb, &other)?;
    Ok((Line { s, out: (b, 0), back: (a, 0) }, who, code))
}

// ---------------------------------------------------------------- giving

/// The files in what was picked, folders gone through, with the names they are to get.
pub fn gather(l: &[PathBuf]) -> Vec<(PathBuf, String, u64)> {
    fn go(p: &Path, name: String, deep: u8, out: &mut Vec<(PathBuf, String, u64)>) {
        let Ok(m) = std::fs::symlink_metadata(p) else { return };
        if out.len() >= MOST || m.file_type().is_symlink() { return }
        if m.is_dir() {
            if deep > 24 { return }
            let mut l: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().collect();
            l.sort_by_key(|e| e.file_name());
            for e in l { go(&e.path(), format!("{name}/{}", e.file_name().to_string_lossy()), deep + 1, out) }
        } else { out.push((p.to_path_buf(), name, m.len())) }
    }
    let mut v = vec![];
    for p in l { if let Some(n) = p.file_name() { go(p, n.to_string_lossy().to_string(), 0, &mut v) } }
    v
}
/// Offers files to somebody near. Everything after that shows up in `deals`.
pub fn give(to: &Near, l: &[PathBuf]) -> u64 {
    let n = NEXT.fetch_add(1, Relaxed);
    let files = gather(l);
    let all = files.iter().map(|f| f.2).sum();
    ALL.lock().unwrap().deals.insert(0, Deal { n, out: true, who: to.name.clone(), files: files.iter().map(|f| (f.1.clone(), f.2)).collect(), code: String::new(), stage: Stage::Asking, done: 0, all, put: vec![] });
    turn();
    let at = to.at;
    std::thread::spawn(move || {
        let r = send(n, at, files);
        with(n, |d| d.stage = match r { Ok(()) => Stage::Done, Err(e) => Stage::No(e) });
    });
    n
}
fn send(n: u64, at: SocketAddr, files: Vec<(PathBuf, String, u64)>) -> Res<()> {
    if files.is_empty() { return Err("There is nothing in it".into()) }
    let s = TcpStream::connect_timeout(&at, Duration::from_secs(6)).map_err(|_| "It can't be reached any more")?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_nodelay(true);
    let (mut l, _, code) = greet(s, &me().1)?;
    with(n, |d| d.code = code);
    l.say(&serde_json::to_vec(&Offer { files: files.iter().map(|f| (f.1.clone(), f.2)).collect() }).map_err(odd)?)?;
    // somebody has to look up and say yes
    let _ = l.s.set_read_timeout(Some(Duration::from_secs(125)));
    if l.hear(16).map_err(|_| "Nobody answered")? != b"yes" { return Err("Declined".into()) }
    with(n, |d| d.stage = Stage::Going);
    let mut b = vec![0u8; PART];
    let mut done = 0;
    let mut told = Instant::now();
    for (p, _, size) in &files {
        let mut f = std::fs::File::open(p).map_err(odd)?;
        let mut left = *size;
        while left > 0 {
            let k = f.read(&mut b[..PART.min(left as usize)]).map_err(odd)?;
            if k == 0 { return Err("A file changed while it was sent".into()) }
            l.say(&b[..k])?;
            left -= k as u64;
            done += k as u64;
            if told.elapsed() > Duration::from_millis(80) {
                told = Instant::now();
                if !with(n, |d| d.done = done) { return Err("Stopped".into()) }
            }
        }
    }
    with(n, |d| d.done = done);
    if l.hear(16)? == b"got" { Ok(()) } else { Err("It didn't arrive".into()) }
}

// ---------------------------------------------------------------- taking

/// A place under `d` for a name somebody else chose: no way out of the folder, no names Windows keeps for itself, and
/// nothing that is there already.
pub fn spot(d: &Path, name: &str) -> PathBuf {
    let mut parts: Vec<String> = name.split(['/', '\\']).filter_map(|p| {
        let c: String = p.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'..='\u{200f}') { '_' } else { c }).take(120).collect();
        let c = c.trim().trim_end_matches(['.', ' ']).to_string();
        if c.is_empty() || c == "." || c == ".." { return None }
        let stem = c.split('.').next().unwrap_or("").trim_end().to_uppercase();
        let taken = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
        Some(if taken { format!("_{c}") } else { c })
    }).collect();
    let last = parts.pop().unwrap_or("File".into());
    let mut at = d.to_path_buf();
    for p in parts.into_iter().take(24) { at = at.join(p) }
    let (stem, ext) = match last.rsplit_once('.') { Some((s, e)) if !s.is_empty() && e.len() < 12 => (s.to_string(), e.to_string()), _ => (last, String::new()) };
    (1..).map(|n| {
        let s = if n == 1 { stem.clone() } else { format!("{stem} {n}") };
        at.join(if ext.is_empty() { s } else { format!("{s}.{ext}") })
    }).find(|p| !p.exists()).unwrap()
}
/// Says that it came from elsewhere, so Windows and Simple Defender look at it before it runs.
fn mark(p: &Path) { if cfg!(windows) { let _ = std::fs::write(format!("{}:Zone.Identifier", p.display()), "[ZoneTransfer]\r\nZoneId=3\r\n"); } }
static WHERE: Mutex<Option<PathBuf>> = Mutex::new(None);
fn home() -> PathBuf { WHERE.lock().unwrap().clone().or_else(crate::plat::downloads).unwrap_or_else(std::env::temp_dir) }

fn take(s: TcpStream) -> Res<()> {
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_nodelay(true);
    let (mut l, who, code) = welcome(s, &me().1)?;
    let o: Offer = serde_json::from_slice(&l.hear(4 << 20)?).map_err(odd)?;
    if o.files.is_empty() || o.files.len() > MOST { return Err("Too much at once".into()) }
    let all = o.files.iter().try_fold(0u64, |a, f| a.checked_add(f.1)).ok_or("Too much at once")?;
    let n = NEXT.fetch_add(1, Relaxed);
    ALL.lock().unwrap().deals.insert(0, Deal { n, out: false, who, files: o.files.iter().map(|f| (f.0.chars().take(300).collect(), f.1)).collect(), code, stage: Stage::Asking, done: 0, all, put: vec![] });
    turn();
    if let Some(k) = KNOCK.get() { k() }
    // two minutes to say yes
    let end = Instant::now() + Duration::from_secs(120);
    let yes = loop {
        {
            let mut a = ALL.lock().unwrap();
            if let Some(i) = a.answers.iter().position(|x| x.0 == n) { break a.answers.remove(i).1 }
        }
        // whoever gave up asking has closed the line
        let _ = l.s.set_nonblocking(true);
        let gone = matches!(l.s.peek(&mut [0u8; 1]), Ok(0));
        let _ = l.s.set_nonblocking(false);
        if gone || Instant::now() > end { clear(n); return Err("Gone".into()) }
        std::thread::sleep(Duration::from_millis(100))
    };
    if !yes { let _ = l.say(b"no"); clear(n); return Ok(()) }
    let r = store(&mut l, n, &o, all);
    with(n, |d| match &r { Ok(p) => { d.stage = Stage::Done; d.put = p.clone() } Err(e) => d.stage = Stage::No(e.clone()) });
    r.map(|_| ())
}
fn store(l: &mut Line, n: u64, o: &Offer, all: u64) -> Res<Vec<PathBuf>> {
    let d = home();
    if crate::plat::drives().iter().filter(|v| !v.root.is_empty() && d.starts_with(&v.root)).max_by_key(|v| v.root.len()).is_some_and(|v| v.free > 0 && v.free < all.saturating_add(200 << 20)) {
        let _ = l.say(b"no");
        return Err("There isn't enough room on the disk".into())
    }
    l.say(b"yes")?;
    with(n, |d| d.stage = Stage::Going);
    let _ = l.s.set_read_timeout(Some(Duration::from_secs(40)));
    let (mut put, mut done, mut told) = (vec![], 0u64, Instant::now());
    // a folder that is there already isn't mixed with the new one
    let mut tops: Vec<(String, String)> = vec![];
    for (name, size) in &o.files {
        let name = match name.split_once('/') {
            Some((top, rest)) => {
                let t = match tops.iter().find(|t| t.0 == top) {
                    Some(t) => t.1.clone(),
                    None => {
                        let t = spot(&d, top).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("Folder".into());
                        tops.push((top.into(), t.clone()));
                        t
                    }
                };
                format!("{t}/{rest}")
            }
            None => name.clone(),
        };
        let to = spot(&d, &name);
        if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(odd)? }
        let half = to.with_file_name(format!("{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
        let mut go = || -> Res<()> {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&half).map_err(odd)?;
            let mut left = *size;
            while left > 0 {
                let b = l.hear(PART)?;
                if b.is_empty() || b.len() as u64 > left { return Err("Not something we understand".into()) }
                f.write_all(&b).map_err(odd)?;
                left -= b.len() as u64;
                done += b.len() as u64;
                if told.elapsed() > Duration::from_millis(80) {
                    told = Instant::now();
                    if !with(n, |d| d.done = done) { return Err("Stopped".into()) }
                }
            }
            f.sync_all().map_err(odd)?;
            drop(f);
            std::fs::rename(&half, &to).map_err(odd)
        };
        if let Err(e) = go() { let _ = std::fs::remove_file(&half); return Err(if e.contains("os error") { "The line was cut".into() } else { e }) }
        mark(&to);
        put.push(to)
    }
    with(n, |d| d.done = done);
    l.say(b"got")?;
    Ok(put)
}

// ---------------------------------------------------------------- phones

/// A page for phones in the same Wi-Fi, for as long as it is held. Its address can't be guessed.
pub struct Phone {
    pub url: String,
    pub give: Arc<Mutex<Vec<PathBuf>>>,
    pub got: Arc<Mutex<Vec<PathBuf>>>,
    /// Words for the phone, and what it wrote, the latest last
    pub say: Arc<Mutex<String>>,
    pub heard: Arc<Mutex<Vec<String>>>,
    /// Percent of what is coming in, or 255
    pub busy: Arc<AtomicU8>,
    on: Arc<AtomicBool>,
}
impl Drop for Phone { fn drop(&mut self) { self.on.store(false, Relaxed) } }
/// This PC's address in its own network. Nothing is sent to find that out.
pub fn address() -> Option<Ipv4Addr> {
    let u = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    u.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match u.local_addr().ok()?.ip() { IpAddr::V4(a) if local(a.into()) && !a.is_loopback() => Some(a), _ => None }
}
impl Phone {
    pub fn open(give: Vec<PathBuf>) -> Res<Phone> { Phone::at(address().ok_or("This PC isn't in a network")?, give) }
    fn at(a: Ipv4Addr, give: Vec<PathBuf>) -> Res<Phone> {
        let l = TcpListener::bind((a, 0)).map_err(odd)?;
        l.set_nonblocking(true).map_err(odd)?;
        let key = hex(&random::<12>());
        let p = Phone { url: format!("http://{a}:{}/{key}/", l.local_addr().map_err(odd)?.port()), give: Arc::new(Mutex::new(give)), got: Default::default(), say: Default::default(), heard: Default::default(), busy: Arc::new(AtomicU8::new(255)), on: Arc::new(AtomicBool::new(true)) };
        let (on, give, got, busy) = (p.on.clone(), p.give.clone(), p.got.clone(), p.busy.clone());
        let talk = (p.say.clone(), p.heard.clone());
        std::thread::spawn(move || {
            let n = Arc::new(());
            while on.load(Relaxed) {
                match l.accept() {
                    Ok((s, from)) if local(from.ip()) && Arc::strong_count(&n) < 18 => {
                        let _ = s.set_nonblocking(false);
                        let (key, give, got, busy, on, n, talk) = (key.clone(), give.clone(), got.clone(), busy.clone(), on.clone(), n.clone(), talk.clone());
                        std::thread::spawn(move || { let _ = serve(s, &key, &give, &got, &busy, &on, &talk.0, &talk.1); busy.store(255, Relaxed); turn(); drop(n) });
                    }
                    _ => std::thread::sleep(Duration::from_millis(80)),
                }
            }
        });
        Ok(p)
    }
}
fn reply(s: &mut TcpStream, code: &str, kind: &str, more: &str, len: u64) -> Res<()> {
    write!(s, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {len}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n{more}\r\n").map_err(odd)
}
fn kind_of(n: &str) -> &'static str {
    match n.rsplit('.').next().unwrap_or("").to_lowercase().as_str() { "jpg" | "jpeg" => "image/jpeg", "png" => "image/png", "heic" => "image/heic", "gif" => "image/gif", "mp4" => "video/mp4", "mov" => "video/quicktime", "mp3" => "audio/mpeg", "pdf" => "application/pdf", _ => "application/octet-stream" }
}
fn from_percent(s: &str) -> String {
    let (b, mut v, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(x)) => { v.push(x); i += 3 } (c, _) => { v.push(c); i += 1 } }
    }
    String::from_utf8_lossy(&v).into()
}
fn to_percent(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// As much text as goes over at once
pub const WORDS: usize = 64 << 10;
/// Text without anything a program could mistake for a command.
fn words(s: &str) -> String { s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect::<String>().trim().to_string() }
/// Whether it is one web address and nothing else.
pub fn address_in(s: &str) -> bool {
    let r = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or("");
    s.len() < 2000 && r.len() > 3 && r.starts_with(|c: char| c.is_alphanumeric()) && !s.chars().any(|c| c.is_whitespace() || c.is_control() || "\"<>\\^`{|}".contains(c)) && r.split(['/', '?', '#']).next().is_some_and(|h| h.contains('.') && !h.contains('@'))
}
fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn serve(s: TcpStream, key: &str, give: &Mutex<Vec<PathBuf>>, got: &Mutex<Vec<PathBuf>>, busy: &AtomicU8, on: &AtomicBool, say: &Mutex<String>, heard: &Mutex<Vec<String>>) -> Res<()> {
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    let mut out = s.try_clone().map_err(odd)?;
    let mut r = BufReader::new(s);
    let line = |r: &mut BufReader<TcpStream>| -> Res<String> { let mut v = vec![]; r.by_ref().take(8192).read_until(b'\n', &mut v).map_err(odd)?; Ok(String::from_utf8_lossy(&v).trim_end().to_string()) };
    let first = line(&mut r)?;
    let mut len = None;
    for _ in 0..100 {
        let h = line(&mut r)?;
        if h.is_empty() { break }
        if let Some((k, v)) = h.split_once(':') { if k.eq_ignore_ascii_case("content-length") { len = v.trim().parse::<u64>().ok() } }
    }
    let mut w = first.split(' ');
    let (way, path) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
    let Some(rest) = path.strip_prefix('/').and_then(|p| p.strip_prefix(key)) else { return reply(&mut out, "404 Not Found", "text/plain", "", 0) };
    let files = gather(&give.lock().unwrap().clone());
    match (way, rest) {
        ("GET", "/") => {
            let l: String = files.iter().enumerate().map(|(i, f)| format!("<a class=f href=\"f/{i}\" download><b>{}</b><i>{}</i></a>", safe(&f.1), crate::plat::size_str(f.2))).collect();
            let t = PAGE.replace("{NAME}", &safe(&me().1)).replace("{GIVE}", &if l.is_empty() { String::new() } else { format!("<h2>For you</h2><div class=l>{l}</div>") });
            reply(&mut out, "200 OK", "text/html; charset=utf-8", "", t.len() as u64)?;
            out.write_all(t.as_bytes()).map_err(odd)
        }
        ("GET", p) if p.starts_with("/f/") => {
            let Some(f) = p[3..].parse::<usize>().ok().and_then(|i| files.get(i)) else { return reply(&mut out, "404 Not Found", "text/plain", "", 0) };
            let name = f.1.rsplit('/').next().unwrap_or("File");
            let mut d = std::fs::File::open(&f.0).map_err(odd)?.take(f.2);
            reply(&mut out, "200 OK", kind_of(name), &format!("Content-Disposition: attachment; filename*=UTF-8''{}\r\n", to_percent(name)), f.2)?;
            let mut b = vec![0u8; PART];
            loop {
                let n = d.read(&mut b).map_err(odd)?;
                if n == 0 || !on.load(Relaxed) { return Ok(()) }
                out.write_all(&b[..n]).map_err(odd)?
            }
        }
        ("GET", "/now") => {
            let t = say.lock().unwrap().clone();
            reply(&mut out, "200 OK", "text/plain; charset=utf-8", "", t.len() as u64)?;
            out.write_all(t.as_bytes()).map_err(odd)
        }
        ("POST", "/say") => {
            let Some(len) = len.filter(|l| *l <= WORDS as u64) else { return reply(&mut out, "413 Content Too Large", "text/plain", "", 0) };
            let mut b = vec![0u8; len as usize];
            r.read_exact(&mut b).map_err(odd)?;
            let t = words(&String::from_utf8_lossy(&b));
            if !t.is_empty() { let mut h = heard.lock().unwrap(); h.push(t); if h.len() > 20 { h.remove(0); } }
            turn();
            reply(&mut out, "200 OK", "text/plain", "", 2)?;
            out.write_all(b"ok").map_err(odd)
        }
        ("POST", p) if p.starts_with("/up/") => {
            let Some(len) = len else { return reply(&mut out, "411 Length Required", "text/plain", "", 0) };
            let d = home();
            if crate::plat::drives().iter().filter(|v| !v.root.is_empty() && d.starts_with(&v.root)).max_by_key(|v| v.root.len()).is_some_and(|v| v.free > 0 && v.free < len.saturating_add(200 << 20)) { return reply(&mut out, "507 Insufficient Storage", "text/plain", "", 0) }
            let to = spot(&d, from_percent(&p[4..]).rsplit(['/', '\\']).next().unwrap_or("File"));
            let half = to.with_file_name(format!("{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
            let mut go = || -> Res<()> {
                let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&half).map_err(odd)?;
                let (mut b, mut left, mut was) = (vec![0u8; PART], len, 255);
                while left > 0 {
                    if !on.load(Relaxed) { return Err("Stopped".into()) }
                    let n = r.read(&mut b[..PART.min(left as usize)]).map_err(odd)?;
                    if n == 0 { return Err("The line was cut".into()) }
                    f.write_all(&b[..n]).map_err(odd)?;
                    left -= n as u64;
                    let now = ((len - left) * 100 / len.max(1)) as u8;
                    if now != was { was = now; busy.store(now, Relaxed); turn() }
                }
                drop(f);
                std::fs::rename(&half, &to).map_err(odd)
            };
            if let Err(e) = go() { let _ = std::fs::remove_file(&half); return Err(e) }
            mark(&to);
            got.lock().unwrap().push(to);
            turn();
            reply(&mut out, "200 OK", "text/plain", "", 2)?;
            out.write_all(b"ok").map_err(odd)
        }
        _ => reply(&mut out, "404 Not Found", "text/plain", "", 0),
    }
}
const PAGE: &str = r##"<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1,viewport-fit=cover"><title>Simple Drop</title><style>
:root{color-scheme:light dark;--b:#f2f2f7;--c:#fff;--t:#111;--g:#6b6b72;--a:#0a7aff}@media(prefers-color-scheme:dark){:root{--b:#000;--c:#1c1c1e;--t:#fff;--g:#98989f;--a:#3a93ff}}
*{box-sizing:border-box}body{margin:0;background:var(--b);color:var(--t);font:17px/1.35 -apple-system,system-ui,Roboto,sans-serif;padding:max(28px,env(safe-area-inset-top)) 18px 40px;max-width:560px;margin:auto}
h1{font-size:30px;letter-spacing:-.02em;margin:0 0 2px}p{color:var(--g);margin:0 0 22px}h2{font-size:15px;color:var(--g);font-weight:600;margin:28px 6px 8px}
label{display:block;background:var(--a);color:#fff;text-align:center;font-weight:600;padding:17px;border-radius:26px}label:active{opacity:.75}input{position:absolute;opacity:0;width:1px;height:1px}input:focus-visible+span{text-decoration:underline}
textarea{width:100%;border:0;border-radius:22px;background:var(--c);color:inherit;font:inherit;padding:15px 18px;resize:none;display:block;outline-color:var(--a)}button{border:0;border-radius:20px;background:var(--c);color:var(--a);font:inherit;font-weight:600;padding:12px 18px;margin:10px 0 0;width:100%}.s{background:var(--c);border-radius:22px;padding:15px 18px;white-space:pre-wrap;overflow-wrap:anywhere;-webkit-user-select:all;user-select:all}.s a{color:var(--a)}
.l{background:var(--c);border-radius:22px;overflow:hidden}.f{display:flex;gap:12px;justify-content:space-between;align-items:center;padding:15px 18px;color:inherit;text-decoration:none;position:relative}.f+.f{border-top:1px solid color-mix(in srgb,var(--g) 22%,transparent)}
.f b{font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.f i{font-style:normal;color:var(--g);font-size:15px;white-space:nowrap}.f u{position:absolute;left:0;bottom:0;height:3px;background:var(--a);width:0}
</style><h1>Simple Drop</h1><p>Connected to {NAME}</p><label><input id=i type=file multiple><span>Send to this PC</span></label><div id=o hidden><h2>Sent</h2><div class=l id=q></div></div><div id=pc hidden><h2>From the PC</h2><div class=s id=pt></div><button id=cp>Copy</button></div>{GIVE}<h2>Text or a link</h2><textarea id=t rows=3 maxlength=20000 aria-label="Text or a link"></textarea><button id=ts>Send Text</button><script>
const g=n=>document.getElementById(n),say=(b,w)=>{const o=b.textContent;b.textContent=w;setTimeout(()=>b.textContent=o,1600)};
g('ts').onclick=()=>{const v=g('t').value.trim();if(!v)return;fetch('say',{method:'POST',body:v}).then(r=>{if(r.ok)g('t').value='';say(g('ts'),r.ok?'Sent':'Too long')}).catch(()=>say(g('ts'),'Failed'))};
g('cp').onclick=()=>{const a=document.createElement('textarea');a.value=last;a.readOnly=true;a.style='position:fixed;opacity:0';document.body.append(a);a.select();a.setSelectionRange(0,a.value.length);say(g('cp'),document.execCommand('copy')?'Copied':'Hold the text to copy it');a.remove()};
let last='';const look=()=>fetch('now').then(r=>r.text()).then(x=>{if(x===last)return;last=x;const p=g('pt');p.textContent='';if(/^https?:\/\/[^\s"<>]+$/.test(x)){const a=document.createElement('a');a.href=x;a.rel='noreferrer';a.target='_blank';a.textContent=x;p.append(a)}else p.textContent=x;g('pc').hidden=!x}).catch(()=>{});look();setInterval(()=>{if(!document.hidden)look()},2000);
const q=document.getElementById('q'),i=document.getElementById('i');let w=Promise.resolve();
i.onchange=()=>{document.getElementById('o').hidden=false;for(const f of i.files){const d=document.createElement('div');d.className='f';const b=document.createElement('b'),s=document.createElement('i'),u=document.createElement('u');b.textContent=f.name;s.textContent='Waiting';d.append(b,s,u);q.prepend(d);
w=w.then(()=>new Promise(k=>{const x=new XMLHttpRequest();x.open('POST','up/'+encodeURIComponent(f.name));x.upload.onprogress=e=>{const p=Math.round(e.loaded/e.total*100);s.textContent=p+'%';u.style.width=p+'%'};x.onload=()=>{s.textContent=x.status==200?'Sent':x.status==507?'The PC is full':'Failed';u.style.width=0;k()};x.onerror=()=>{s.textContent='Failed';u.style.width=0;k()};x.send(f)}))}i.value=''}
</script></html>"##;
/// The squares of a code for a phone's camera, row by row.
pub fn squares(t: &str) -> Option<(usize, Vec<bool>)> {
    let c = qrcodegen::QrCode::encode_text(t, qrcodegen::QrCodeEcc::Medium).ok()?;
    let n = c.size();
    Some((n as usize, (0..n * n).map(|i| c.get_module(i % n, i / n)).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The tests share the list and the folder
    static ONE: Mutex<()> = Mutex::new(());
    fn room(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ss-drop-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn until(f: impl Fn() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 20, "too slow"); std::thread::sleep(Duration::from_millis(10)) } }
    fn listen() -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = l.local_addr().unwrap();
        std::thread::spawn(move || take(l.accept().unwrap().0));
        a
    }
    #[test]
    fn files_go_over_and_only_after_a_yes() {
        let _o = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let (a, b) = (room("a"), room("b"));
        *WHERE.lock().unwrap() = Some(b.clone());
        let big: Vec<u8> = (0..700_001u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(a.join("one.bin"), &big).unwrap();
        std::fs::create_dir_all(a.join("Trip/in")).unwrap();
        std::fs::write(a.join("Trip/in/two.txt"), "two").unwrap();
        std::fs::write(a.join("Trip/empty"), "").unwrap();
        std::fs::write(b.join("one.bin"), "mine").unwrap();
        std::fs::create_dir(b.join("Trip")).unwrap();
        let near = Near { id: "x".into(), name: "Desk".into(), laptop: false, at: listen(), seen: Instant::now() };
        let n = give(&near, &[a.join("one.bin"), a.join("Trip")]);
        until(|| question().is_some());
        let q = question().unwrap();
        assert_eq!(std::fs::read_dir(&b).unwrap().count(), 2, "nothing is written before the answer");
        assert_eq!((q.files.len(), q.all), (3, 700_004));
        assert_eq!(q.code.len(), 4);
        until(|| deals().iter().any(|d| d.n == n && d.code == q.code));
        answer(q.n, true);
        until(|| deals().iter().filter(|d| d.stage == Stage::Done).count() == 2);
        assert!(std::fs::read(b.join("one 2.bin")).unwrap() == big && std::fs::read(b.join("one.bin")).unwrap() == b"mine");
        assert_eq!(std::fs::read(b.join("Trip 2/in/two.txt")).unwrap(), b"two");
        assert!(b.join("Trip 2/empty").exists() && !b.join("Trip/in").exists());
        for d in deals() { clear(d.n) }
        // and a no leaves nothing behind
        let near = Near { at: listen(), ..near };
        let n = give(&near, &[a.join("one.bin")]);
        until(|| question().is_some());
        answer(question().unwrap().n, false);
        until(|| deals().iter().any(|d| d.n == n && d.stage == Stage::No("Declined".into())));
        assert_eq!(std::fs::read_dir(&b).unwrap().count(), 4);
        for d in deals() { clear(d.n) }
        *WHERE.lock().unwrap() = None;
        let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
    }
    #[test]
    fn names_can_t_lead_out_of_the_folder() {
        let d = room("n");
        let at = |n: &str| spot(&d, n).strip_prefix(&d).unwrap().to_string_lossy().replace('\\', "/");
        assert_eq!(at("../../etc/passwd"), "etc/passwd");
        assert_eq!(at("C:\\Windows\\win.ini"), "C_/Windows/win.ini");
        assert_eq!(at("a.txt:hidden"), "a.txt_hidden");
        assert_eq!((at("con.txt"), at("LPT1"), at("..."), at("ok. . ")), ("_con.txt".into(), "_LPT1".into(), "File".into(), "ok".into()));
        assert_eq!(at("photo\u{202e}gpj.exe"), "photo_gpj.exe");
        assert_eq!(plain("\u{202e}evil\n"), "evil");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn a_line_that_was_touched_is_noticed() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = l.local_addr().unwrap();
        let t = std::thread::spawn(move || greet(TcpStream::connect(a).unwrap(), "A").unwrap());
        let (mut w, who, code) = welcome(l.accept().unwrap().0, "B").unwrap();
        let (mut g, name, same) = t.join().unwrap();
        assert_eq!((who.as_str(), name.as_str()), ("A", "B"));
        assert_eq!(code, same);
        g.say(b"hello").unwrap();
        assert_eq!(w.hear(99).unwrap(), b"hello");
        // the same piece once more is not taken
        g.out.1 = 0;
        g.say(b"hello").unwrap();
        assert!(w.hear(99).is_err());
        // and a promise that isn't kept ends it
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = l.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut s = TcpStream::connect(a).unwrap();
            put(&mut s, format!("{}\nA", hex(&[1; 32])).as_bytes()).unwrap();
            let _ = frame(&mut s, 512);
            let _ = put(&mut s, hex(&public(&new_key()).unwrap()).as_bytes());
        });
        assert!(welcome(l.accept().unwrap().0, "B").is_err());
    }
    #[test]
    fn a_phone_gets_and_gives() {
        let _o = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let (a, b) = (room("pa"), room("pb"));
        *WHERE.lock().unwrap() = Some(b.clone());
        std::fs::write(a.join(if cfg!(windows) { "für dich & b.txt" } else { "für dich & <b>.txt" }), "for you").unwrap();
        let p = Phone::at(Ipv4Addr::LOCALHOST, vec![a.clone()]).unwrap();
        let (host, path) = p.url.strip_prefix("http://").unwrap().split_once('/').unwrap();
        let ask = |t: String| { let mut s = TcpStream::connect(host).unwrap(); s.write_all(t.as_bytes()).unwrap(); let mut v = String::new(); let _ = s.read_to_string(&mut v); v };
        assert!(ask("GET / HTTP/1.1\r\n\r\n".into()).starts_with("HTTP/1.1 404"));
        assert!(ask("GET /000000000000000000000000/ HTTP/1.1\r\n\r\n".into()).starts_with("HTTP/1.1 404"));
        let page = ask(format!("GET /{path} HTTP/1.1\r\n\r\n"));
        assert!(page.contains(if cfg!(windows) { "für dich &amp; b.txt" } else { "für dich &amp; &lt;b&gt;.txt" }) && !page.contains("<b>.txt"));
        assert!(ask(format!("GET /{path}f/0 HTTP/1.1\r\n\r\n")).ends_with("\r\n\r\nfor you"));
        assert!(ask(format!("POST /{path}up/..%2F..%2Fhi%20there.txt HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello")).contains("200 OK"));
        assert_eq!(std::fs::read(b.join("hi there.txt")).unwrap(), b"hello");
        assert_eq!(p.got.lock().unwrap().len(), 1);
        // words both ways
        *p.say.lock().unwrap() = "Grüße <3".into();
        assert!(ask(format!("GET /{path}now HTTP/1.1\r\n\r\n")).ends_with("\r\n\r\nGrüße <3"));
        assert!(ask(format!("POST /{path}say HTTP/1.1\r\nContent-Length: 8\r\n\r\n hi\u{7}\nyou")).contains("200 OK"));
        assert!(ask(format!("POST /{path}say HTTP/1.1\r\nContent-Length: 90000\r\n\r\n")).contains("413"));
        assert_eq!(*p.heard.lock().unwrap(), ["hi\nyou"]);
        assert!(address_in("https://example.com/a?b=c") && !address_in("https://example.com@evil.com") && !address_in("javascript:alert(1)") && !address_in("see https://example.com") && !address_in("file:///c:/x"));
        // one that breaks off leaves nothing
        let mut s = TcpStream::connect(host).unwrap();
        s.write_all(format!("POST /{path}up/half.txt HTTP/1.1\r\nContent-Length: 50\r\n\r\nhello").as_bytes()).unwrap();
        drop(s);
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(std::fs::read_dir(&b).unwrap().count(), 1);
        let (n, v) = squares(&p.url).unwrap();
        assert!(n >= 25 && v.len() == n * n && v[0] && v[6] && !v[7]);
        *WHERE.lock().unwrap() = None;
        let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
    }
}
