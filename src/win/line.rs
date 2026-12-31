//! Measures the way to the internet: router, provider, the open net, empty and full. Nothing about the person or
//! the PC goes along; the full line comes from Cloudflare's public speed test, and only when somebody asks for it.
use super::{update, Tx, Upd};
use crate::line::*;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::*;

/// An address that answers from a place near everybody.
const NEAR: [u8; 4] = [1, 1, 1, 1];
static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

struct Echo(windows::Win32::Foundation::HANDLE);
impl Echo {
    fn new() -> Option<Echo> { unsafe { IcmpCreateFile() }.ok().map(Echo) }
    /// Who answered, how fast, and whether it was the one asked. `far` limits how many machines it may pass.
    fn ask(&self, to: [u8; 4], far: u8) -> Option<([u8; 4], f32, bool)> {
        let opt = IP_OPTION_INFORMATION { Ttl: far, ..Default::default() };
        let mut b = [0u64; 32];
        let t = Instant::now();
        let n = unsafe { IcmpSendEcho(self.0, u32::from_ne_bytes(to), [7u8; 32].as_ptr() as *const _, 32, Some(&opt), b.as_mut_ptr() as *mut _, 256, 1000) };
        let took = t.elapsed().as_secs_f32() * 1000.;
        let r = unsafe { &*(b.as_ptr() as *const ICMP_ECHO_REPLY) };
        // 0 is an answer, 11013 says that it would have had to go further
        (n > 0 && matches!(r.Status, 0 | 11013)).then(|| (r.Address.to_ne_bytes(), took, r.Status == 0))
    }
}
impl Drop for Echo {
    fn drop(&mut self) { unsafe { let _ = IcmpCloseHandle(self.0); } }
}
fn knock(a: &SocketAddr) -> Option<f32> {
    let t = Instant::now();
    TcpStream::connect_timeout(a, Duration::from_millis(1000)).ok().map(|_| t.elapsed().as_secs_f32() * 1000.)
}
/// Some networks swallow echoes. There, opening a connection takes just as long.
struct Probe { echo: Option<Echo> }
impl Probe {
    fn new() -> Probe { Probe { echo: Echo::new().filter(|e| (0..3).any(|_| e.ask(NEAR, 128).is_some_and(|r| r.2))) } }
    fn one(&self) -> Option<f32> {
        match &self.echo {
            Some(e) => e.ask(NEAR, 128).filter(|r| r.2).map(|r| r.1),
            None => knock(&SocketAddr::from((NEAR, 443))),
        }
    }
    /// So many, evenly spread, or as many as fit until `end`.
    fn run(&self, n: usize, gap: u64, end: Option<Instant>) -> Vec<Option<f32>> {
        let mut l = vec![];
        while (end.is_some() || l.len() < n) && end.is_none_or(|e| Instant::now() < e) && !STOP.load(Relaxed) {
            let t = Instant::now();
            l.push(self.one());
            std::thread::sleep(Duration::from_millis(gap).saturating_sub(t.elapsed()))
        }
        l
    }
}
/// The box at home, and whether the way there goes over the air.
fn home() -> (Option<[u8; 4]>, bool) {
    let mut r = MIB_IPFORWARDROW::default();
    if unsafe { GetBestRoute(u32::from_ne_bytes(NEAR), None, &mut r) } != 0 { return (None, false) }
    let mut i = MIB_IF_ROW2 { InterfaceIndex: r.dwForwardIfIndex, ..Default::default() };
    let air = unsafe { GetIfEntry2(&mut i) }.is_ok() && i.Type == 71;
    let a = r.dwForwardNextHop.to_ne_bytes();
    // over a VPN there is no box to ask
    ((a != [0; 4] && inside(a)).then_some(a), air)
}
/// Fills the line for some seconds and asks meanwhile. The answers, and millions of bits a second.
fn full(p: &Probe, up: bool, secs: f32, cap: u64, on: &dyn Fn(f32)) -> (Option<Way>, f32) {
    let (go, moved) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicU64::new(0)));
    let l: Vec<_> = (0..if up { 4 } else { 6 }).map(|_| {
        let (go, moved) = (go.clone(), moved.clone());
        std::thread::spawn(move || {
            // a server that sends people away for a while gets one more try, with less
            let mut much = 50_000_000;
            while go.load(Relaxed) && !STOP.load(Relaxed) && moved.load(Relaxed) < cap {
                if let Err(e) = update::flood(up, much, &go, &moved) {
                    if cfg!(test) { println!("LINE flood up {up} {much}: {e:?}") }
                    if much < 50_000_000 { return }
                    much = 10_000_000
                }
            }
        })
    }).collect();
    // the way there has to be found, and then it takes a moment until the line is full
    let t = Instant::now();
    while moved.load(Relaxed) == 0 && t.elapsed() < Duration::from_secs(10) && !STOP.load(Relaxed) && !l.iter().all(|h| h.is_finished()) { std::thread::sleep(Duration::from_millis(50)) }
    // a very fast line would use up everything before the first question
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(1500) && moved.load(Relaxed) < cap / 5 { std::thread::sleep(Duration::from_millis(5)) }
    let (t, from) = (Instant::now(), moved.load(Relaxed));
    let (mut asks, mut end) = (vec![], t);
    while t.elapsed().as_secs_f32() < secs && !l.iter().all(|h| h.is_finished()) && !STOP.load(Relaxed) && moved.load(Relaxed) < cap {
        asks.extend(p.run(0, 50, Some(Instant::now() + Duration::from_millis(200))));
        end = Instant::now();
        on(t.elapsed().as_secs_f32() / secs)
    }
    let n = moved.load(Relaxed) - from;
    go.store(false, Relaxed);
    l.into_iter().for_each(|h| drop(h.join()));
    let rate = n as f32 * 8. / 1e6 / (end - t).as_secs_f32().max(0.05);
    if n < 200_000 || asks.len() < 2 { (None, 0.) } else { (Way::of(&asks), rate) }
}
fn places() -> Vec<(String, f32)> {
    let l: Vec<_> = PLACES.iter().map(|(name, id)| std::thread::spawn(move || {
        let a = format!("dynamodb.{id}.amazonaws.com:443").to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
        (0..4).filter_map(|_| knock(&a)).min_by(f32::total_cmp).map(|t| (name.to_string(), t))
    })).collect();
    let mut v: Vec<_> = l.into_iter().filter_map(|h| h.join().ok().flatten()).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}
fn check(tx: &Tx, whole: bool, old: Option<Report>) {
    let say = |doing: &str, part: f32| tx.send(Upd::Line(Line { doing: doing.into(), part, wrong: String::new(), last: old.clone() }));
    say("Looking for the way out", 0.02);
    let (gate, air) = home();
    let p = Probe::new();
    let mut r = Report { at: crate::clock::millis() / 1000, air, ..Default::default() };
    say("Asking your router", 0.06);
    if let (Some(e), Some(g)) = (Echo::new(), gate) {
        // boxes that don't answer at all aren't losing anything
        if (0..3).any(|_| e.ask(g, 128).is_some_and(|r| r.2)) {
            let l: Vec<_> = (0..40).take_while(|_| !STOP.load(Relaxed)).map(|_| { let a = e.ask(g, 128).filter(|r| r.2).map(|r| r.1); std::thread::sleep(Duration::from_millis(50)); a }).collect();
            r.home = Way::of(&l)
        }
        say("Asking your provider", 0.16);
        // the first machine on the way that isn't at home
        if let Some(t) = (2..8).find(|t| (0..2).any(|_| e.ask(NEAR, *t).is_some_and(|r| !r.2 && Some(r.0) != gate && !matches!(r.0, [192, 168, ..])))) {
            let l: Vec<_> = (0..12).filter_map(|_| { let a = e.ask(NEAR, t).map(|r| r.1); std::thread::sleep(Duration::from_millis(40)); a }).map(Some).collect();
            r.out = Way::of(&l)
        }
    }
    say("Asking the internet", 0.24);
    match Way::of(&p.run(50, 80, None)) {
        Some(w) => r.net = w,
        None => return tx.send(Upd::Line(Line { wrong: if STOP.load(Relaxed) { "" } else { "The internet didn't answer. Is this PC online?" }.into(), last: old, ..Default::default() })),
    }
    if whole {
        say("Filling the line with a download", 0.38);
        (r.down, r.down_speed) = full(&p, false, 6., 350_000_000, &|k| say("Filling the line with a download", 0.38 + k * 0.26));
        std::thread::sleep(Duration::from_millis(1200));
        say("Filling the line with an upload", 0.66);
        (r.up, r.up_speed) = full(&p, true, 6., 150_000_000, &|k| say("Filling the line with an upload", 0.66 + k * 0.22));
        std::thread::sleep(Duration::from_millis(600));
    }
    if STOP.load(Relaxed) { return tx.send(Upd::Line(Line { last: old, ..Default::default() })) }
    say("Finding the closest servers", 0.9);
    r.places = places();
    if let Ok(s) = serde_json::to_string(&r) { let _ = std::fs::write(file(), s); }
    tx.send(Upd::Line(Line { last: Some(r), ..Default::default() }))
}
fn file() -> std::path::PathBuf { crate::config::dir().join("line.json") }
/// What the last check found, also after a restart.
pub fn before() -> Line {
    Line { last: std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()), ..Default::default() }
}
/// `check`, `quick` without filling the line, or `stop`.
pub fn act(what: &str, tx: Tx, old: Option<Report>) {
    if what == "stop" { return STOP.store(true, Relaxed) }
    if BUSY.swap(true, Relaxed) { return }
    STOP.store(false, Relaxed);
    let whole = what == "check";
    std::thread::spawn(move || {
        check(&tx, whole, old);
        BUSY.store(false, Relaxed)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    /// On a PC with internet: every part of a check brings something back. SS_ONLINE turns it on.
    #[test]
    fn a_whole_check() {
        if std::env::var_os("SS_ONLINE").is_none() { return }
        let (g, air) = home();
        let p = Probe::new();
        let w = Way::of(&p.run(20, 50, None)).expect("nobody answered");
        println!("LINE home {g:?} air {air} echo {} net {w:?}", p.echo.is_some());
        let (d, s) = full(&p, false, 4., 60_000_000, &|_| {});
        println!("LINE down {s} Mbit/s {d:?}");
        let (u, t) = full(&p, true, 4., 30_000_000, &|_| {});
        println!("LINE up {t} Mbit/s {u:?}");
        let l = places();
        println!("LINE places {l:?}");
        assert!(w.usual > 0. && d.is_some() && s > 1. && u.is_some() && t > 1. && l.len() > 10);
        let r = Report { net: w, down: d, up: u, down_speed: s, up_speed: t, places: l, ..Default::default() };
        words(&r).iter().for_each(|w| println!("LINE {:?} {} / {}", w.how, w.title, w.text));
    }
}
