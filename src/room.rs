//! Working on one thing together. Whoever has the code is in: it is the key everything is locked with, so the relays
//! that pass it on can't read a word. There is no limit to how many take part.
//!
//! A shared thing is a heap of small records with names. Everybody keeps all of them. A record that was changed later
//! wins over an earlier one, so all heaps end up the same, whatever the order things arrive in.
use crate::sender::crypt::{self, Event, Key};
use crate::sender::wire::{In, Relay};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Passed on and forgotten: changes as they happen, and where people are
const LIVE: u32 = 20_078;
/// Kept, the newest of each name: the whole heap, and pictures
const KEPT: u32 = 30_078;
const PART: usize = 18_000;
const NAME: &str = "simple";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Rec {
    v: Value,
    /// Counts up with every change anybody knows of
    c: u64,
    w: String,
}
type Heap = BTreeMap<String, Rec>;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub who: String,
    pub name: String,
    pub hue: u32,
    /// Where they are, in whatever way the app counts
    pub at: Value,
    #[serde(skip)]
    pub seen: Option<Instant>,
}
/// What came in since it was last looked at.
#[derive(Default)]
pub struct Inbox {
    /// Changed records, and null for those that are gone
    pub recs: Vec<(String, Value)>,
    pub files: Vec<(String, Vec<u8>)>,
    pub people: Vec<Person>,
    pub up: usize,
    /// What was kept has arrived, or there is nothing
    pub ready: bool,
}
enum Say {
    Put(Vec<(String, Value)>),
    At(Value),
    File(String, Vec<u8>),
}
pub struct Room {
    pub code: String,
    pub who: String,
    tx: Sender<Say>,
    pub inbox: Arc<Mutex<Inbox>>,
}
pub fn new_code() -> String { crypt::bech(NAME, &crypt::new_key()) }
pub fn is_code(s: &str) -> bool { crypt::unbech(NAME, s.trim()).is_some() }
/// This PC's name in a room. It says nothing about the PC, and differs from room to room.
pub fn seat(code: &str) -> String {
    let f = crate::config::dir().join("seat");
    let own = std::fs::read_to_string(&f).ok().filter(|s| s.len() == 32).unwrap_or_else(|| { let s = crypt::hex(&crypt::random::<16>()); let _ = std::fs::create_dir_all(crate::config::dir()); let _ = std::fs::write(&f, &s); s });
    crypt::hex(&crypt::sha(format!("{own}{code}").as_bytes())[..5])
}
fn pack(h: &Heap) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    let _ = z.write_all(&serde_json::to_vec(h).unwrap_or_default());
    z.finish().unwrap_or_default()
}
fn unpack(b: &[u8]) -> Option<Heap> {
    use std::io::Read;
    let mut o = vec![];
    // a bomb in the mail stays a small one
    flate2::read::ZlibDecoder::new(b).take(200_000_000).read_to_end(&mut o).ok()?;
    serde_json::from_slice(&o).ok()
}
/// A part of something larger: which whole it belongs to, and what is in it.
type Parts = HashMap<String, (String, usize, HashMap<usize, Vec<u8>>)>;
struct Desk {
    key: Key,
    sign: Key,
    public: String,
    who: String,
    name: String,
    hue: u32,
    pool: Vec<Relay>,
    heap: Heap,
    clock: u64,
    /// Not kept anywhere yet, since when, and since when nothing was added
    due: Option<(Instant, Instant)>,
    stamp: i64,
    spot: Value,
    told: Instant,
    parts: Parts,
    seen: HashSet<String>,
    files: HashSet<String>,
    /// Waiting to be sent, a few each second, so that no relay shuts the door
    queue: std::collections::VecDeque<Event>,
    paced: Instant,
    inbox: Arc<Mutex<Inbox>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}
impl Room {
    pub fn join(code: &str, name: &str, wake: impl Fn() + Send + Sync + 'static) -> Option<Room> { Room::on(code, &seat(code), name, crate::sender::engine::default_relays(), Arc::new(wake)) }
    /// A room nobody hears of, with these people in it: for pictures of the window.
    pub fn posed(people: Vec<Person>) -> Room {
        let code = crypt::bech(NAME, &[7; 32]);
        let r = Room::on(&code, "00000", "", vec![], Arc::new(|| {})).unwrap();
        *r.inbox.lock().unwrap() = Inbox { people: people.into_iter().map(|p| Person { seen: Some(Instant::now()), ..p }).collect(), up: 1, ready: true, ..Default::default() };
        r
    }
    pub(crate) fn on(code: &str, who: &str, name: &str, relays: Vec<String>, wake: Arc<dyn Fn() + Send + Sync>) -> Option<Room> {
        let key = crypt::unbech(NAME, code.trim())?;
        // everybody signs with the same key, made from the code, so what is kept can be renewed by anybody
        let sign = crypt::sha(&[b"room signs".as_slice(), &key].concat());
        let public = crypt::hex(&crypt::public(&sign)?);
        let (tx, rx) = channel();
        let inbox: Arc<Mutex<Inbox>> = Default::default();
        let hue = u32::from_str_radix(&who[..4], 16).unwrap_or(0) % 360;
        let mut d = Desk { key, sign, public, who: who.into(), name: name.into(), hue, pool: vec![], heap: Heap::new(), clock: 0, due: None, stamp: 0, spot: Value::Null, told: Instant::now() - Duration::from_secs(60), parts: HashMap::new(), seen: HashSet::new(), files: HashSet::new(), queue: Default::default(), paced: Instant::now(), inbox: inbox.clone(), wake };
        std::thread::spawn(move || d.run(relays, rx));
        Some(Room { code: code.trim().into(), who: who.into(), tx, inbox })
    }
    pub fn put(&self, l: Vec<(String, Value)>) { if !l.is_empty() { let _ = self.tx.send(Say::Put(l)); } }
    pub fn at(&self, v: Value) { let _ = self.tx.send(Say::At(v)); }
    pub fn file(&self, name: &str, b: Vec<u8>) { let _ = self.tx.send(Say::File(name.into(), b)); }
}
impl Desk {
    fn run(&mut self, relays: Vec<String>, rx: Receiver<Say>) {
        let (tx, wire) = channel();
        for u in relays {
            let mut r = Relay::start(&u, None, tx.clone());
            r.listen("live", json!({"kinds": [LIVE], "authors": [self.public], "since": crypt::now() - 3}));
            r.listen("kept", json!({"kinds": [KEPT], "authors": [self.public], "#t": ["s", "f"], "limit": 400}));
            self.pool.push(r)
        }
        let begun = Instant::now();
        let mut open = true;
        loop {
            loop {
                match rx.try_recv() {
                    Ok(Say::Put(l)) => self.put(l),
                    Ok(Say::At(v)) => { if v != self.spot { self.spot = v; if self.told.elapsed() > Duration::from_millis(90) { self.here() } else { self.told -= Duration::from_secs(5) } } }
                    Ok(Say::File(n, b)) => self.file(n, b),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => { open = false; break }
                }
            }
            if !open {
                // the last word: everything is kept before the door closes
                self.live(json!({"bye": self.who}));
                if self.due.is_some() { self.keep() }
                let t = Instant::now();
                while !self.queue.is_empty() && t.elapsed() < Duration::from_secs(20) { self.pace(); std::thread::sleep(Duration::from_millis(20)) }
                std::thread::sleep(Duration::from_millis(400));
                return
            }
            match wire.recv_timeout(Duration::from_millis(40)) {
                Ok((_, In::Up)) => { self.told = Instant::now() - Duration::from_secs(60); self.live(json!({"hello": self.who})) }
                Ok((_, In::Event(_, e))) => self.take(e),
                Ok((_, In::Caught(n))) if n == "kept" => { self.inbox.lock().unwrap().ready = true; (self.wake)() }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            if self.told.elapsed() > Duration::from_secs(4) { self.here() }
            if let Some((first, last)) = self.due { if last.elapsed() > Duration::from_secs(4) || first.elapsed() > Duration::from_secs(25) { self.keep() } }
            self.pace();
            let mut i = self.inbox.lock().unwrap();
            let up = if self.pool.is_empty() { 1 } else { self.pool.iter().filter(|r| r.up()).count() };
            let n = i.people.len();
            i.people.retain(|p| p.seen.is_some_and(|s| s.elapsed() < Duration::from_secs(14)));
            // nobody answers: it can be worked on all the same
            let late = !i.ready && begun.elapsed() > Duration::from_secs(9);
            i.ready |= late;
            let news = i.up != up || i.people.len() != n || late;
            i.up = up;
            drop(i);
            if news { (self.wake)() }
        }
    }
    fn pace(&mut self) {
        if self.paced.elapsed() < Duration::from_millis(70) { return }
        self.paced = Instant::now();
        if self.pool.iter().any(|r| r.up()) { if let Some(e) = self.queue.pop_front() { for r in self.pool.iter_mut().filter(|r| r.up()) { r.say(&e) } } }
    }
    /// Says something to those who are here right now.
    fn live(&mut self, v: Value) {
        let Some(c) = crypt::lock(&self.key, &v.to_string()) else { return };
        let Some(e) = Event::signed(&self.sign, LIVE, crypt::now(), vec![vec!["t".into(), "l".into()]], c) else { return };
        self.seen.insert(e.id.clone());
        for r in self.pool.iter_mut().filter(|r| r.up()) { r.say(&e) }
    }
    fn here(&mut self) {
        self.told = Instant::now();
        let p = Person { who: self.who.clone(), name: self.name.clone(), hue: self.hue, at: self.spot.clone(), seen: None };
        self.live(json!({"at": p}))
    }
    fn put(&mut self, l: Vec<(String, Value)>) {
        self.clock += 1;
        let mut out: Vec<(String, Rec)> = vec![];
        let mut n = 0;
        for (k, v) in l {
            if self.heap.get(&k).is_some_and(|r| r.v == v) { continue }
            let r = Rec { v, c: self.clock, w: self.who.clone() };
            let z = r.v.to_string().len() + k.len() + 60;
            if n + z > 40_000 && !out.is_empty() { let o = std::mem::take(&mut out); self.live(json!({"r": o})); n = 0 }
            self.heap.insert(k.clone(), r.clone());
            n += z;
            // one that is too large for a word goes with the whole
            if z < 40_000 { out.push((k, r)) }
        }
        if !out.is_empty() { self.live(json!({"r": out})) }
        let now = Instant::now();
        self.due = Some((self.due.map_or(now, |d| d.0), now))
    }
    fn merge(&mut self, l: Vec<(String, Rec)>) {
        let mut news = vec![];
        for (k, r) in l {
            self.clock = self.clock.max(r.c);
            if self.heap.get(&k).is_none_or(|o| (o.c, &o.w) < (r.c, &r.w)) { if self.heap.get(&k).is_none_or(|o| o.v != r.v) { news.push((k.clone(), r.v.clone())) } self.heap.insert(k, r); }
        }
        if !news.is_empty() { self.inbox.lock().unwrap().recs.extend(news); (self.wake)() }
    }
    fn kept(&mut self, d: String, t: &str, body: String) {
        let Some(c) = crypt::lock(&self.key, &body) else { return };
        if let Some(e) = Event::signed(&self.sign, KEPT, self.stamp, vec![vec!["d".into(), d], vec!["t".into(), t.into()]], c) { self.seen.insert(e.id.clone()); self.queue.push_back(e) }
    }
    /// Cuts something up and has it kept, its parts first, and what holds them together last.
    fn whole(&mut self, name: &str, t: &str, b: &[u8]) {
        // of two with one name the relays keep the newer, and they count in seconds
        self.stamp = crypt::now().max(self.stamp + 1);
        let sum = crypt::hex(&crypt::sha(b)[..8]);
        let n = b.len().div_ceil(PART);
        for (i, p) in b.chunks(PART).enumerate() { self.kept(format!("{name}/{i}"), "c", json!({"s": sum, "i": i, "of": name, "b": B64.encode(p)}).to_string()) }
        self.kept(name.into(), t, json!({"s": sum, "n": n, "of": name}).to_string())
    }
    fn keep(&mut self) {
        self.due = None;
        // an older one that still waits is no use any more
        self.queue.retain(|e| !e.tag("d").is_some_and(|d| d.starts_with("s/")));
        let b = pack(&self.heap);
        self.whole(&format!("s/{}", self.who), "s", &b)
    }
    fn file(&mut self, name: String, b: Vec<u8>) {
        if b.len() > 12_000_000 || !self.files.insert(name.clone()) { return }
        self.whole(&format!("f/{name}"), "f", &b)
    }
    fn take(&mut self, e: Event) {
        if e.pubkey != self.public || !self.seen.insert(e.id.clone()) || !e.true_() { return }
        if self.seen.len() > 50_000 { self.seen.clear() }
        let Some(v) = crypt::unlock(&self.key, &e.content).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
        if e.kind == LIVE {
            if let Some(l) = v.get("r").and_then(|r| serde_json::from_value(r.clone()).ok()) { return self.merge(l) }
            if let Some(mut p) = v.get("at").and_then(|p| serde_json::from_value::<Person>(p.clone()).ok()) {
                if p.who == self.who || p.who.len() > 40 { return }
                p.name = p.name.chars().filter(|c| !c.is_control()).take(40).collect();
                p.seen = Some(Instant::now());
                let mut i = self.inbox.lock().unwrap();
                match i.people.iter_mut().find(|o| o.who == p.who) { Some(o) => *o = p, None => i.people.push(p) }
                drop(i);
                return (self.wake)()
            }
            if v.get("hello").is_some_and(|w| w != &json!(self.who)) {
                // somebody came: they get what isn't kept yet
                self.here();
                if self.due.is_some() { self.keep() }
            }
            if let Some(w) = v.get("bye").and_then(|w| w.as_str()) { self.inbox.lock().unwrap().people.retain(|p| p.who != w); (self.wake)() }
            return
        }
        let (Some(of), Some(sum)) = (v["of"].as_str().map(String::from), v["s"].as_str().map(String::from)) else { return };
        if let Some(n) = v["n"].as_u64().map(|n| n as usize).filter(|n| *n > 0 && *n < 1000) {
            if of.strip_prefix("f/").is_some_and(|f| self.files.contains(f)) { return }
            let old = self.parts.entry(of.clone()).or_insert_with(|| (sum.clone(), n, HashMap::new()));
            if old.0 != sum { *old = (sum.clone(), n, HashMap::new()) }
            old.1 = n;
            // asked for by name, in handfuls
            for (k, c) in (0..n).collect::<Vec<_>>().chunks(20).enumerate() {
                let f = json!({"kinds": [KEPT], "authors": [self.public], "#d": c.iter().map(|i| format!("{of}/{i}")).collect::<Vec<_>>()});
                let name = format!("{}{k}", &sum[..8.min(sum.len())]);
                for r in &mut self.pool { r.listen(&name, f.clone()) }
            }
            return
        }
        let (Some(i), Some(b)) = (v["i"].as_u64(), v["b"].as_str().and_then(|b| B64.decode(b).ok())) else { return };
        let p = self.parts.entry(of.clone()).or_insert_with(|| (sum.clone(), 0, HashMap::new()));
        if p.0 != sum { if p.1 > 0 { return } *p = (sum.clone(), 0, HashMap::new()) }
        p.2.insert(i as usize, b);
        if p.1 == 0 || p.2.len() < p.1 { return }
        let all: Vec<u8> = (0..p.1).filter_map(|i| p.2.get(&i)).flatten().copied().collect();
        let n = p.1;
        self.parts.remove(&of);
        for k in 0..n.div_ceil(20) { let name = format!("{}{k}", &sum[..8.min(sum.len())]); for r in &mut self.pool { r.hush(&name) } }
        if crypt::hex(&crypt::sha(&all)[..8]) != sum { return }
        if let Some(f) = of.strip_prefix("f/") { if self.files.insert(f.into()) { self.inbox.lock().unwrap().files.push((f.into(), all)); (self.wake)() } } else if let Some(h) = unpack(&all) { self.merge(h.into_iter().collect()) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sender::wire::small;
    fn wait<T>(what: &str, r: &Room, mut f: impl FnMut(&mut Inbox) -> Option<T>) -> T {
        let t = Instant::now();
        loop {
            if let Some(x) = f(&mut r.inbox.lock().unwrap()) { return x }
            assert!(t.elapsed() < Duration::from_secs(25), "{what} never happened");
            std::thread::sleep(Duration::from_millis(15))
        }
    }
    fn heap(r: &Room, have: &mut BTreeMap<String, Value>, want: impl Fn(&BTreeMap<String, Value>) -> bool, what: &str) {
        wait(what, r, |i| { for (k, v) in i.recs.drain(..) { if v.is_null() { have.remove(&k); } else { have.insert(k, v); } } want(have).then_some(()) })
    }
    #[test]
    fn many_work_on_one_thing_and_latecomers_get_it_all() {
        let (url, kept) = small::start();
        let code = new_code();
        assert!(is_code(&code) && !is_code("simple1nonsense"));
        let sit = |w: &str| Room::on(&code, w, w, vec![url.clone()], Arc::new(|| {})).unwrap();
        let (a, b) = (sit("aaaa1"), sit("bbbb2"));
        wait("seeing each other", &a, |i| i.people.iter().any(|p| p.who == "bbbb2").then_some(()));
        let (mut ha, mut hb) = (BTreeMap::new(), BTreeMap::new());
        a.put(vec![("n/1".into(), json!({"x": 1})), ("n/2".into(), json!({"x": 2}))]);
        heap(&b, &mut hb, |h| h.len() == 2, "a's shapes at b");
        b.put(vec![("n/1".into(), json!({"x": 9})), ("n/2".into(), Value::Null)]);
        heap(&a, &mut ha, |h| h.get("n/1") == Some(&json!({"x": 9})) && !h.contains_key("n/2"), "b's change at a");
        let pic: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 251) as u8).collect();
        a.file("pic1", pic.clone());
        assert_eq!(wait("the picture at b", &b, |i| i.files.pop()), ("pic1".to_string(), pic.clone()));
        b.at(json!([4, 5]));
        wait("where b is", &a, |i| i.people.iter().any(|p| p.at == json!([4, 5])).then_some(()));
        // both leave, and a third comes later
        drop((a, b));
        let t = Instant::now();
        while !kept.lock().unwrap().iter().any(|e| e.tag("t") == Some("s")) { assert!(t.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(50)) }
        std::thread::sleep(Duration::from_millis(1500));
        let c = sit("cccc3");
        let mut hc = BTreeMap::new();
        heap(&c, &mut hc, |h| h.get("n/1") == Some(&json!({"x": 9})), "everything at c");
        assert!(!hc.contains_key("n/2"), "what was deleted stays deleted");
        assert_eq!(wait("the picture at c", &c, |i| i.files.pop()).1, pic);
        // nobody outside can read any of it
        assert!(kept.lock().unwrap().iter().all(|e| !e.content.contains('{') && !e.tags.iter().flatten().any(|t| t.contains(&code))))
    }
}
