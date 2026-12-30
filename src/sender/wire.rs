//! Lines to the relays: one thread each, that connects, reconnects, and passes on what it hears.
use super::crypt::{now, Event, Key};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::{protocol::WebSocketConfig, Message, WebSocket};

/// Ours first (its code is in `relay/`), then free public ones. Any of them can go away; nothing depends on a single one.
pub const RELAYS: &[&str] = &["wss://isender-relay.gdnarrator.workers.dev", "wss://relay.damus.io", "wss://nos.lol", "wss://relay.primal.net", "wss://relay.0xchat.com", "wss://offchain.pub"];

#[derive(Debug)]
pub enum In {
    Event(String, Event),
    /// Everything stored so far has been sent
    Caught(String),
    /// An event's number, whether it was taken, and why not
    Taken(String, bool, String),
    Up,
    Down,
    /// Not from a relay at all: the window wants something
    Ask(Box<super::engine::Do>),
}
pub const DOWN: u8 = 0;
pub const UP: u8 = 1;
pub struct Relay {
    pub url: String,
    out: Sender<String>,
    pub state: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
    /// What to listen for, asked again after every reconnection
    subs: Arc<Mutex<Vec<(String, Value)>>>,
    pub used: Instant,
}
/// How long to listen before looking whether there is something to say: with nothing waiting, and with a queue.
const CALM: Duration = Duration::from_millis(220);
const BUSY: Duration = Duration::from_millis(25);
/// Sleeps until something comes in or the time is up. Windows rounds a socket's own time limit up to half a second, so this asks properly.
fn listen_for(s: &TcpStream, t: Duration) {
    let ms = t.as_millis() as i32;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        #[repr(C)]
        struct Poll(usize, i16, i16);
        #[link(name = "ws2_32")]
        extern "system" {
            fn WSAPoll(p: *mut Poll, n: u32, ms: i32) -> i32;
        }
        // POLLRDNORM; a closed line counts as something too
        if unsafe { WSAPoll(&mut Poll(s.as_raw_socket() as usize, 0x100, 0), 1, ms) } < 0 {
            std::thread::sleep(Duration::from_millis(20))
        }
    }
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        #[repr(C)]
        struct Poll(i32, i16, i16);
        #[cfg(target_os = "macos")]
        type Count = u32;
        #[cfg(not(target_os = "macos"))]
        type Count = std::ffi::c_ulong;
        extern "C" {
            fn poll(p: *mut Poll, n: Count, ms: i32) -> i32;
        }
        if unsafe { poll(&mut Poll(s.as_raw_fd(), 1, 0), 1, ms) } < 0 {
            std::thread::sleep(Duration::from_millis(20))
        }
    }
}
/// Says something and waits until it is out; only listening never waits.
fn tell(w: &mut WebSocket<Box<dyn Pipe>>, line: &TcpStream, m: Message) -> bool {
    let _ = line.set_nonblocking(false);
    let ok = w.send(m).is_ok();
    line.set_nonblocking(true).is_ok() && ok
}
trait Pipe: Read + Write + Send {}
impl<T: Read + Write + Send> Pipe for T {}

fn open(url: &str) -> Option<(WebSocket<Box<dyn Pipe>>, TcpStream)> {
    let (tls, rest) = match url.split_once("://")? {
        ("wss", r) => (true, r),
        ("ws", r) => (false, r),
        _ => return None,
    };
    let host = rest.split('/').next()?;
    let name = host.rsplit_once(':').map_or(host, |h| h.0);
    let at = if host.contains(':') { host.to_string() } else { format!("{host}:{}", if tls { 443 } else { 80 }) };
    let addr: Vec<_> = at.to_socket_addrs().ok()?.collect();
    // relays that only answer on one of the two kinds of address are common
    let s = addr.iter().find_map(|a| TcpStream::connect_timeout(a, Duration::from_secs(6)).ok())?;
    s.set_nodelay(true).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(12))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(12))).ok()?;
    let keep = s.try_clone().ok()?;
    let pipe: Box<dyn Pipe> = if tls {
        #[cfg(any(windows, target_os = "macos"))]
        {
            Box::new(native_tls::TlsConnector::new().ok()?.connect(name, s).ok()?)
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = name;
            return None;
        }
    } else {
        Box::new(s)
    };
    let c = WebSocketConfig { max_message_size: Some(1 << 20), max_frame_size: Some(1 << 20), ..Default::default() };
    let (w, _) = tungstenite::client::client_with_config(url, pipe, Some(c)).ok()?;
    keep.set_nonblocking(true).ok()?;
    Some((w, keep))
}
impl Relay {
    pub fn start(url: &str, me: Option<Key>, to: Sender<(String, In)>) -> Relay {
        let (out, rx) = channel();
        let r = Relay { url: url.into(), out, state: Default::default(), stop: Default::default(), subs: Default::default(), used: Instant::now() };
        let (u, st, stop, subs) = (r.url.clone(), r.state.clone(), r.stop.clone(), r.subs.clone());
        std::thread::spawn(move || {
            let mut wait = 1u64;
            while !stop.load(Relaxed) {
                if let Some((mut w, line)) = open(&u) {
                    // what was meant for the line before this one is asked again by the engine, once it hears of this one
                    while rx.try_recv().is_ok() {}
                    st.store(UP, Relaxed);
                    let t = Instant::now();
                    if to.send((u.clone(), In::Up)).is_err() {
                        return;
                    }
                    let gone = talk(&mut w, &line, &u, &rx, &to, &stop, &subs, me);
                    let _ = line.set_nonblocking(false);
                    let _ = w.close(None);
                    st.store(DOWN, Relaxed);
                    if gone || to.send((u.clone(), In::Down)).is_err() {
                        return;
                    }
                    if t.elapsed() > Duration::from_secs(60) {
                        wait = 1
                    }
                }
                let until = Instant::now() + Duration::from_secs(wait);
                while Instant::now() < until && !stop.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(200))
                }
                wait = (wait * 2).min(60)
            }
        });
        r
    }
    pub fn up(&self) -> bool {
        self.state.load(Relaxed) == UP
    }
    pub fn say(&mut self, e: &Event) {
        self.used = Instant::now();
        let _ = self.out.send(json!(["EVENT", e]).to_string());
    }
    /// Listens for something. The same name replaces what it stood for before.
    pub fn listen(&mut self, name: &str, what: Value) {
        self.used = Instant::now();
        let mut s = self.subs.lock().unwrap();
        s.retain(|x| x.0 != name);
        s.push((name.into(), what.clone()));
        if self.up() {
            let _ = self.out.send(request(name, &what));
        }
    }
    pub fn hush(&mut self, name: &str) {
        let mut s = self.subs.lock().unwrap();
        let n = s.len();
        s.retain(|x| x.0 != name);
        if s.len() < n && self.up() {
            let _ = self.out.send(json!(["CLOSE", name]).to_string());
        }
    }
    pub fn quiet(&self) -> bool {
        self.subs.lock().unwrap().is_empty()
    }
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed)
    }
}
fn request(name: &str, what: &Value) -> String {
    let mut v = vec![json!("REQ"), json!(name)];
    match what {
        Value::Array(a) => v.extend(a.iter().cloned()),
        x => v.push(x.clone()),
    }
    Value::Array(v).to_string()
}
/// True when nobody wants to hear from it any more.
fn talk(w: &mut WebSocket<Box<dyn Pipe>>, line: &TcpStream, url: &str, rx: &Receiver<String>, to: &Sender<(String, In)>, stop: &AtomicBool, subs: &Mutex<Vec<(String, Value)>>, me: Option<Key>) -> bool {
    let mut later: VecDeque<String> = subs.lock().unwrap().iter().map(|(n, s)| request(n, s)).collect();
    let (mut heard, mut pinged, mut sent) = (Instant::now(), Instant::now(), Instant::now() - Duration::from_secs(1));
    loop {
        if stop.load(Relaxed) {
            return true;
        }
        for m in rx.try_iter() {
            // asked twice while the line was coming up
            if !later.contains(&m) {
                later.push_back(m)
            }
        }
        // relays dislike floods, so events go out one at a time
        while let Some(m) = later.front() {
            let event = m.starts_with("[\"EVENT\"");
            if event && sent.elapsed() < Duration::from_millis(90) {
                break;
            }
            if !tell(w, line, Message::Text(m.clone())) {
                return false;
            }
            if event {
                sent = Instant::now()
            }
            later.pop_front();
        }
        match w.read() {
            Ok(Message::Text(t)) => {
                heard = Instant::now();
                let Ok(Value::Array(a)) = serde_json::from_str::<Value>(&t) else { continue };
                let s = |i: usize| a.get(i).and_then(|v| v.as_str()).unwrap_or("").to_string();
                let m = match s(0).as_str() {
                    "EVENT" => match a.get(2).and_then(|e| serde_json::from_value::<Event>(e.clone()).ok()) {
                        Some(e) => In::Event(s(1), e),
                        None => continue,
                    },
                    "EOSE" => In::Caught(s(1)),
                    "OK" => In::Taken(s(1), a.get(2).and_then(|v| v.as_bool()).unwrap_or(false), s(3)),
                    "AUTH" => {
                        // some relays hand envelopes only to the person they are for
                        if let Some(e) = me.and_then(|k| Event::signed(&k, 22242, now(), vec![vec!["relay".into(), url.into()], vec!["challenge".into(), s(1)]], String::new())) {
                            later.push_back(json!(["AUTH", e]).to_string());
                            later.extend(subs.lock().unwrap().iter().map(|(n, s)| request(n, s)))
                        }
                        continue;
                    }
                    _ => continue,
                };
                if to.send((url.into(), m)).is_err() {
                    return true;
                }
            }
            Ok(Message::Close(_)) => return false,
            Ok(_) => heard = Instant::now(),
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => listen_for(line, if later.is_empty() { CALM } else { BUSY }),
            Err(_) => return false,
        }
        if pinged.elapsed() > Duration::from_secs(40) {
            pinged = Instant::now();
            if !tell(w, line, Message::Ping(vec![])) {
                return false;
            }
        }
        // asleep, or the network changed: start over
        if heard.elapsed() > Duration::from_secs(100) {
            return false;
        }
    }
}

/// A little relay for tests, good enough to talk to ourselves.
#[cfg(any(test, debug_assertions, not(any(windows, target_os = "macos"))))]
pub mod small {
    use super::*;
    use std::net::TcpListener;
    type Seat = (String, Value, Sender<String>);
    fn fits(e: &Event, f: &Value) -> bool {
        let has = |k: &str, v: &str| f.get(k).and_then(|a| a.as_array()).is_none_or(|a| a.iter().any(|x| x.as_str() == Some(v)));
        f.get("kinds").and_then(|a| a.as_array()).is_none_or(|a| a.iter().any(|x| x.as_u64() == Some(e.kind as u64)))
            && has("authors", &e.pubkey)
            && has("ids", &e.id)
            && f.get("since").and_then(|s| s.as_i64()).is_none_or(|s| e.created_at >= s)
            && f.as_object().unwrap().iter().filter(|(k, _)| k.starts_with('#')).all(|(k, v)| v.as_array().is_some_and(|a| e.tags.iter().any(|t| t.first().is_some_and(|x| *x == k[1..]) && a.iter().any(|x| x.as_str() == t.get(1).map(|s| s.as_str())))))
    }
    pub fn start() -> (String, Arc<Mutex<Vec<Event>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", l.local_addr().unwrap());
        let kept: Arc<Mutex<Vec<Event>>> = Default::default();
        let seats: Arc<Mutex<Vec<Seat>>> = Default::default();
        let k2 = kept.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (kept, seats) = (k2.clone(), seats.clone());
                std::thread::spawn(move || {
                    let keep = s.try_clone().unwrap();
                    let Ok(mut w) = tungstenite::accept(s) else { return };
                    keep.set_nonblocking(true).unwrap();
                    let (tx, rx) = channel::<String>();
                    loop {
                        for m in rx.try_iter() {
                            let _ = keep.set_nonblocking(false);
                            if w.send(Message::Text(m)).is_err() || keep.set_nonblocking(true).is_err() {
                                return;
                            }
                        }
                        match w.read() {
                            Ok(Message::Text(t)) => {
                                let a: Vec<Value> = serde_json::from_str(&t).unwrap();
                                match a[0].as_str().unwrap() {
                                    "EVENT" => {
                                        let e: Event = serde_json::from_value(a[1].clone()).unwrap();
                                        let ok = e.true_() && t.len() < 140_000;
                                        let _ = tx.send(json!(["OK", e.id, ok, if ok { "" } else { "invalid: too large or badly signed" }]).to_string());
                                        if !ok {
                                            continue;
                                        }
                                        // held until it's kept, so nobody who asks right now misses it
                                        let all = seats.lock().unwrap();
                                        for (n, f, to) in all.iter() {
                                            if fits(&e, f) {
                                                let _ = to.send(json!(["EVENT", n, e]).to_string());
                                            }
                                        }
                                        let mut k = kept.lock().unwrap();
                                        if matches!(e.kind, 0 | 10000..=19999) {
                                            k.retain(|x| x.kind != e.kind || x.pubkey != e.pubkey)
                                        } else if matches!(e.kind, 30000..=39999) {
                                            k.retain(|x| x.kind != e.kind || x.pubkey != e.pubkey || x.tag("d") != e.tag("d"))
                                        }
                                        k.push(e)
                                    }
                                    "REQ" => {
                                        let n = a[1].as_str().unwrap().to_string();
                                        let mut s = seats.lock().unwrap();
                                        for f in &a[2..] {
                                            kept.lock().unwrap().iter().filter(|e| fits(e, f)).for_each(|e| drop(tx.send(json!(["EVENT", n, e]).to_string())));
                                            s.push((n.clone(), f.clone(), tx.clone()))
                                        }
                                        let _ = tx.send(json!(["EOSE", n]).to_string());
                                    }
                                    _ => {}
                                }
                            }
                            Ok(_) => {}
                            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => listen_for(&keep, Duration::from_millis(15)),
                            Err(_) => return,
                        }
                    }
                });
            }
        });
        (url, kept)
    }
}
