//! Keeps Simple Drive going while the shell runs, on a thread of its own that gives way to everything else.
use super::{Tx, Upd};
use crate::drive::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use std::time::Duration;

pub enum Do {
    Set(Setup),
    /// Now, without waiting
    Now,
    /// The many missing files are meant to be gone
    Sure,
    /// They are not
    Back,
}
pub struct Hub {
    tx: mpsc::Sender<Do>,
    end: Arc<AtomicBool>,
}
pub const WORD: &str = "drive";
pub const KEY: &str = "drive-key";
impl Hub {
    pub fn new(up: Tx) -> Hub {
        let (tx, rx) = mpsc::channel();
        let end = Arc::new(AtomicBool::new(false));
        let e = end.clone();
        std::thread::Builder::new().name("drive".into()).spawn(move || run(up, rx, e)).ok();
        Hub { tx, end }
    }
    pub fn send(&self, d: Do) {
        // whatever it does now, the news comes first
        if matches!(d, Do::Set(_)) { self.end.store(true, Relaxed) }
        let _ = self.tx.send(d);
    }
}
fn open(s: &Setup) -> Option<Drive> {
    let key = crate::vault::get(KEY)?.try_into().ok()?;
    let word = crate::vault::get(WORD).map(|w| String::from_utf8_lossy(&w).into_owned()).unwrap_or_default();
    if s.kind == "peer" {
        let (root, memory) = (PathBuf::from(&s.root), crate::config::dir().join("drive.json"));
        let store = crate::peers::Peers::open(key, root.clone(), memory.clone(), crate::config::dir().join("drive-peers")).ok()?;
        return Some(Drive { root, memory, pc: std::env::var("COMPUTERNAME").unwrap_or("PC".into()), key, store: Box::new(store) })
    }
    Some(Drive { root: PathBuf::from(&s.root), memory: crate::config::dir().join("drive.json"), pc: std::env::var("COMPUTERNAME").unwrap_or("PC".into()), key, store: s.store(&word, super::update::talk) })
}
fn run(up: Tx, rx: mpsc::Receiver<Do>, end: Arc<AtomicBool>) {
    use windows::Win32::System::Threading::*;
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
    let mut set = Setup::default();
    let mut st = Stand::default();
    let mut d: Option<Drive> = None;
    let (mut sure, mut calm) = (false, 0u32);
    let mut wait = Duration::from_secs(3600);
    loop {
        match rx.recv_timeout(wait) {
            Ok(Do::Set(s)) => {
                end.store(false, Relaxed);
                if s != set { (d, calm) = (None, 0) }
                set = s
            }
            Ok(Do::Now) => calm = 0,
            Ok(Do::Sure) => sure = true,
            Ok(Do::Back) => { if let Some(d) = &d { let _ = d.forget(); } }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
        let mut say = |st: &Stand| up.send(Upd::Drive(st.clone()));
        if !set.on || set.paused {
            st.phase = if set.on { Phase::Paused } else { Phase::Off };
            if !set.on { st = Stand::default() }
            say(&st);
            wait = Duration::from_secs(3600);
            continue;
        }
        if d.is_none() { d = open(&set) }
        let Some(d) = &d else {
            st.phase = Phase::Wrong("The code of your Simple Drive is missing on this PC. Turn it off and on again, and enter the code.".into());
            say(&st);
            wait = Duration::from_secs(3600);
            continue;
        };
        // the line belongs to the game
        while super::shield::CALM.load(Relaxed) && !end.load(Relaxed) { std::thread::sleep(Duration::from_secs(1)) }
        let now = crate::clock::millis();
        let mut last = std::time::Instant::now() - Duration::from_secs(9);
        let r = d.sync(now, std::mem::take(&mut sure), &end, &mut |i, n, p| {
            while super::shield::CALM.load(Relaxed) && !end.load(Relaxed) { std::thread::sleep(Duration::from_secs(1)) }
            if last.elapsed() > Duration::from_millis(400) {
                last = std::time::Instant::now();
                st.phase = Phase::Busy(i, n, p.into());
                say(&st)
            }
        });
        wait = Duration::from_secs(30);
        match r {
            Ok(t) => {
                calm = if t.up + t.down + t.gone > 0 { 0 } else { calm + 1 };
                // nothing happened for ten minutes: every two is enough
                if calm > 20 { wait = Duration::from_secs(120) }
                st.alone = t.met == Some(0);
                st.both.extend(t.both);
                let n = st.both.len().saturating_sub(20);
                st.both.drain(..n);
                (st.phase, st.files, st.bytes, st.pcs, st.at, st.binned) = (Phase::Fine, t.files, t.bytes, t.pcs, now / 1000, d.binned().len())
            }
            Err(Stop::Many(a, b)) => {
                if !matches!(st.phase, Phase::Asks(..)) { up.send(Upd::DriveAsks(a, b)) }
                st.phase = Phase::Asks(a, b);
                wait = Duration::from_secs(300)
            }
            Err(Stop::Lost) => { st.phase = Phase::Lost; wait = Duration::from_secs(60) }
            Err(Stop::Other(e)) if e == "Stopped." => wait = Duration::from_millis(50),
            Err(Stop::Other(e)) => { st.phase = Phase::Wrong(e); wait = Duration::from_secs(60) }
        }
        say(&st)
    }
}
