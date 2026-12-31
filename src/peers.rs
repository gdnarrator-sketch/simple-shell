//! Simple Drive without any storage in between: the PCs of one person bring each other up to date whenever they are
//! on in the same network. Only PCs with the same key find each other, and nobody else learns that they are there.
use crate::drive::{holds, lock_piece, prove, read_piece, Key, Res, Store};
use crate::handoff::{frame, local, put, Line};
use std::collections::HashMap;
use std::net::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GROUP: Ipv4Addr = Ipv4Addr::new(239, 77, 52, 74);
const PORT: u16 = 52_734;
const MOST: usize = 24 << 20;
fn odd(e: impl std::fmt::Display) -> String { e.to_string() }

/// What this PC can hand out: its folder, and what it remembers about it.
#[derive(Clone)]
struct Mine { key: Key, root: PathBuf, memory: PathBuf, shelf: PathBuf }
pub struct Peers {
    me: Mine,
    id: Key,
    /// Where the others were last
    at: Mutex<Vec<SocketAddr>>,
    lines: Mutex<Vec<(SocketAddr, Line)>>,
    met: AtomicUsize,
    on: Arc<AtomicBool>,
    port: u16,
    search: bool,
}
impl Drop for Peers { fn drop(&mut self) { self.on.store(false, Relaxed) } }
/// The word PCs of one drive know each other by. It changes with every question, so nobody can follow it around.
fn call(key: &Key, salt: &[u8]) -> Vec<u8> { prove(key, &[b"find", salt])[..16].to_vec() }

impl Peers {
    pub fn open(key: Key, root: PathBuf, memory: PathBuf, shelf: PathBuf) -> Res<Peers> { Peers::on(Ipv4Addr::UNSPECIFIED, true, key, root, memory, shelf) }
    fn on(a: Ipv4Addr, search: bool, key: Key, root: PathBuf, memory: PathBuf, shelf: PathBuf) -> Res<Peers> {
        std::fs::create_dir_all(shelf.join("i")).map_err(odd)?;
        let l = TcpListener::bind((a, 0)).map_err(odd)?;
        l.set_nonblocking(true).map_err(odd)?;
        let port = l.local_addr().map_err(odd)?.port();
        let on = Arc::new(AtomicBool::new(true));
        let me = Mine { key, root, memory, shelf };
        let id = crate::drive::new_key();
        let (m, o) = (me.clone(), on.clone());
        std::thread::spawn(move || {
            let n = Arc::new(());
            while o.load(Relaxed) {
                match l.accept() {
                    Ok((s, from)) if local(from.ip()) && Arc::strong_count(&n) < 12 => {
                        let _ = s.set_nonblocking(false);
                        let (m, o, n) = (m.clone(), o.clone(), n.clone());
                        std::thread::spawn(move || { let _ = serve(s, &m, &o); drop(n) });
                    }
                    _ => std::thread::sleep(Duration::from_millis(150)),
                }
            }
        });
        if search {
            let o = on.clone();
            std::thread::spawn(move || {
                let Ok(u) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)) else { return };
                let _ = u.join_multicast_v4(&GROUP, &Ipv4Addr::UNSPECIFIED);
                let _ = u.set_read_timeout(Some(Duration::from_secs(1)));
                let mut b = [0u8; 128];
                while o.load(Relaxed) {
                    // salt, proof, and who asks
                    let Ok((n, from)) = u.recv_from(&mut b) else { continue };
                    if n != 80 || !local(from.ip()) || b[32..48] != call(&key, &b[..32])[..] || b[48..80] == id { continue }
                    let mut v = b[..32].to_vec();
                    v.push(1);
                    let mut say = call(&key, &v);
                    say.extend(port.to_le_bytes());
                    let _ = u.send_to(&say, from);
                }
            });
        }
        Ok(Peers { me, id, at: Default::default(), lines: Default::default(), met: AtomicUsize::new(0), on, port, search })
    }
    /// Asks around for half a second, and keeps who was there a moment ago.
    fn find(&self) {
        if !self.search { return }
        let Ok(u) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return };
        let _ = u.set_broadcast(true);
        let _ = u.set_read_timeout(Some(Duration::from_millis(120)));
        let salt = crate::drive::new_key();
        let mut q = salt.to_vec();
        q.extend(call(&self.me.key, &salt));
        q.extend(self.id);
        for a in [GROUP, Ipv4Addr::BROADCAST] { let _ = u.send_to(&q, (a, PORT)); }
        let mut v = salt.to_vec();
        v.push(1);
        let want = call(&self.me.key, &v);
        let (t, mut b, mut l) = (Instant::now(), [0u8; 64], vec![]);
        while t.elapsed() < Duration::from_millis(600) {
            let Ok((n, from)) = u.recv_from(&mut b) else { continue };
            if n != 18 || b[..16] != want[..] || !local(from.ip()) { continue }
            let a = SocketAddr::new(from.ip(), u16::from_le_bytes([b[16], b[17]]));
            if !l.contains(&a) { l.push(a) }
        }
        *self.at.lock().unwrap() = l
    }
    /// Asks one of the others, over the line that is open already if there is one.
    fn ask(&self, a: SocketAddr, what: &str) -> Res<Option<Vec<u8>>> {
        for again in [true, false] {
            let old = { let mut l = self.lines.lock().unwrap(); l.iter().position(|x| x.0 == a).map(|i| l.swap_remove(i).1) };
            let kept = old.is_some();
            let mut l = match old { Some(l) => l, None => meet(TcpStream::connect_timeout(&a, Duration::from_secs(3)).map_err(odd)?, &self.me.key, true)? };
            match l.say(what.as_bytes()).and_then(|_| l.hear(MOST)) {
                Ok(b) => {
                    self.lines.lock().unwrap().push((a, l));
                    return Ok(match b.split_first() { Some((1, b)) => Some(b.to_vec()), _ => None });
                }
                // it may only have been closed in the meantime
                Err(_) if kept && again => {}
                Err(e) => return Err(e),
            }
        }
        Err("The line was cut".into())
    }
}
impl Store for Peers {
    fn list(&self, under: &str) -> Res<Vec<String>> {
        if under != "i" { return Ok(vec![]) }
        self.find();
        let mut met = 0;
        for a in self.at.lock().unwrap().clone() {
            // its own list of files, under its own number
            let Ok(Some(b)) = self.ask(a, "book") else { continue };
            if b.len() < 16 { continue }
            let (id, book) = b.split_at(16);
            if !id.iter().all(u8::is_ascii_hexdigit) { continue }
            met += 1;
            let p = self.me.shelf.join("i").join(std::str::from_utf8(id).unwrap_or("x"));
            let _ = std::fs::write(p.with_extension("part"), book).and_then(|_| std::fs::rename(p.with_extension("part"), &p));
        }
        self.met.store(met, Relaxed);
        crate::drive::Folder(self.me.shelf.clone()).list("i")
    }
    fn get(&self, name: &str) -> Res<Option<Vec<u8>>> {
        if !name.starts_with("o/") { return crate::drive::Folder(self.me.shelf.clone()).get(name) }
        for a in self.at.lock().unwrap().clone() { if let Ok(Some(b)) = self.ask(a, name) { return Ok(Some(b)) } }
        Err("Some files wait for a PC that isn't on right now.".into())
    }
    // the pieces of files stay where they are: in the files
    fn put(&self, name: &str, b: &[u8]) -> Res<()> { if name.starts_with("o/") { Ok(()) } else { crate::drive::Folder(self.me.shelf.clone()).put(name, b) } }
    fn del(&self, name: &str) -> Res<()> { if name.starts_with("o/") { Ok(()) } else { crate::drive::Folder(self.me.shelf.clone()).del(name) } }
    fn met(&self) -> Option<usize> { Some(self.met.load(Relaxed)) }
}
/// Both show that they have the key, without showing it, and get keys for this one line.
fn meet(mut s: TcpStream, key: &Key, first: bool) -> Res<Line> {
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_nodelay(true);
    let mine = crate::drive::new_key();
    put(&mut s, &mine)?;
    let other = frame(&mut s, 32)?;
    if other.len() != 32 || other[..] == mine { return Err("Not something we understand".into()) }
    let (a, b): (&[u8], &[u8]) = if first { (&mine, &other) } else { (&other, &mine) };
    let (there, back) = (prove(key, &[b"there", a, b]), prove(key, &[b"back", a, b]));
    let mut l = if first { Line::new(s, there, back) } else { Line::new(s, back, there) };
    l.say(b"it's me")?;
    if l.hear(16).map_err(|_| "It has another key")? != b"it's me" { return Err("It has another key".into()) }
    Ok(l)
}
fn serve(s: TcpStream, me: &Mine, on: &AtomicBool) -> Res<()> {
    let mut l = meet(s, &me.key, false)?;
    l.patience(Duration::from_secs(90));
    let mut have: HashMap<String, (String, usize)> = HashMap::new();
    let mut read = None;
    while on.load(Relaxed) {
        let q = String::from_utf8(l.hear(256)?).map_err(odd)?;
        let a = if q == "book" {
            crate::drive::who(&me.memory).and_then(|id| Some([id.as_bytes(), &std::fs::read(me.shelf.join("i").join(&id)).ok()?].concat()))
        } else if let Some(n) = q.strip_prefix("o/") {
            // where each piece is, looked up again when that has changed
            let now = std::fs::metadata(&me.memory).and_then(|m| m.modified()).ok();
            if now != read || !have.contains_key(n) { read = now; have = holds(&me.memory) }
            have.get(n).and_then(|(p, i)| read_piece(&me.key, &me.root.join(p), *i, n)).map(|b| lock_piece(&me.key, &b))
        } else { None };
        match a { Some(b) => l.say(&[&[1], &b[..]].concat())?, None => l.say(&[0])? }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::{Drive, Stop};
    fn pc(n: &str, key: Key) -> (Drive, PathBuf, u16) {
        let d = std::env::temp_dir().join(format!("ss-peer-{}-{n}-{:x}", std::process::id(), crate::drive::new_key()[0]));
        std::fs::create_dir_all(d.join("f")).unwrap();
        let p = Peers::on(Ipv4Addr::LOCALHOST, false, key, d.join("f"), d.join("m.json"), d.join("shelf")).unwrap();
        let port = p.port;
        (Drive { root: d.join("f"), memory: d.join("m.json"), pc: n.into(), key, store: Box::new(p) }, d, port)
    }
    fn go(d: &Drive) -> Result<crate::drive::Told, Stop> { std::thread::sleep(Duration::from_millis(12)); d.sync(crate::clock::millis(), false, &AtomicBool::new(false), &mut |_, _, _| {}) }
    /// Tells each where the others are, in place of asking around
    fn know(d: &mut Drive, dir: &std::path::Path, key: Key, l: &[u16]) {
        let p = Peers::on(Ipv4Addr::LOCALHOST, false, key, dir.join("f"), dir.join("m.json"), dir.join("shelf")).unwrap();
        *p.at.lock().unwrap() = l.iter().map(|p| (Ipv4Addr::LOCALHOST, *p).into()).collect();
        d.store = Box::new(p)
    }
    #[test]
    fn pcs_bring_each_other_up_to_date() {
        let k = crate::drive::new_key();
        let (a, da, pa) = pc("Desk", k);
        let (mut b, db, pb) = pc("Laptop", k);
        let (mut c, dc, _) = pc("Attic", k);
        // a and b serve; the asking is done by a second one for each
        let mut a2 = Drive { root: a.root.clone(), memory: a.memory.clone(), pc: "Desk".into(), key: k, store: Box::new(crate::drive::Folder(da.join("x"))) };
        know(&mut a2, &da, k, &[pb]);
        let keep_b = std::mem::replace(&mut b.store, Box::new(crate::drive::Folder(db.join("x"))));
        know(&mut b, &db, k, &[pa]);
        let big: Vec<u8> = (0..(5u32 << 20)).map(|i| (i % 253) as u8).collect();
        std::fs::write(a.root.join("big.bin"), &big).unwrap();
        std::fs::write(a.root.join("note.txt"), "one").unwrap();
        go(&a2).unwrap();
        let t = go(&b).unwrap();
        assert_eq!((t.down, t.pcs.clone(), t.met), (2, vec!["Desk".to_string()], Some(1)));
        assert!(std::fs::read(b.root.join("big.bin")).unwrap() == big);
        // nothing is kept twice
        assert!(!db.join("shelf/o").exists());
        // a change goes back, and on to a third that never meets the first
        std::fs::write(b.root.join("note.txt"), "two").unwrap();
        go(&b).unwrap();
        assert_eq!(go(&a2).unwrap().down, 1);
        assert_eq!(std::fs::read(a.root.join("note.txt")).unwrap(), b"two");
        know(&mut c, &dc, k, &[pb]);
        assert_eq!(go(&c).unwrap().down, 2);
        assert_eq!(std::fs::read(c.root.join("note.txt")).unwrap(), b"two");
        // deleted in one place, gone everywhere, but in the bin
        std::fs::remove_file(b.root.join("note.txt")).unwrap();
        go(&b).unwrap();
        assert_eq!(go(&a2).unwrap().gone, 1);
        assert!(!a.root.join("note.txt").exists() && a2.binned().iter().any(|x| x.0.ends_with("note.txt")));
        // alone is no reason to complain, and nothing goes away
        know(&mut c, &dc, k, &[]);
        let t = go(&c).unwrap();
        assert_eq!((t.met, t.files), (Some(0), 2));
        drop(keep_b);
        for d in [da, db, dc] { let _ = std::fs::remove_dir_all(d); }
    }
    #[test]
    fn a_stranger_gets_nothing() {
        let (_a, da, pa) = pc("Desk", crate::drive::new_key());
        let s = TcpStream::connect((Ipv4Addr::LOCALHOST, pa)).unwrap();
        assert!(meet(s, &crate::drive::new_key(), true).is_err());
        let (k, l) = (crate::drive::new_key(), crate::drive::new_key());
        assert!(call(&k, b"salt") != call(&l, b"salt") && call(&k, b"salt") != call(&k, b"tlas"));
        let _ = std::fs::remove_dir_all(da);
    }
}
