//! Plays the film while it is worked on: one thread makes pictures, another the sound, and the sound is the clock.
use super::*;
use crate::gfx::Pixmap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

pub trait Speaker: Send {
    /// How many samples were heard since it began
    fn heard(&self) -> u64;
}
#[derive(Default)]
struct Shared {
    want: Mutex<Want>,
    more: Condvar,
    pic: Mutex<Option<(f64, Arc<Pixmap>)>>,
    new: AtomicBool,
    stop: AtomicBool,
    level: [AtomicU32; 2],
    /// Pictures made in a second, times ten
    pace: AtomicU32,
}
#[derive(Default, Clone)]
struct Want { p: Arc<Project>, t: f64, h: u32, n: u64, play: Option<(Instant, f64, f32)> }
pub struct Player {
    s: Arc<Shared>,
    voice: Option<Box<dyn Speaker>>,
    /// Where it was when it began, when that was, and how fast it runs
    run: Option<(f64, Instant, f32)>,
    at: f64,
    p: Arc<Project>,
    count: Arc<AtomicU64>,
}
impl Drop for Player { fn drop(&mut self) { self.s.stop.store(true, Relaxed); self.s.more.notify_all() } }
impl Player {
    pub fn new() -> Player {
        let s: Arc<Shared> = Default::default();
        let t = s.clone();
        std::thread::spawn(move || {
            let mut src = files::Files::new();
            let mut last = 0u64;
            loop {
                let w = { let mut w = t.want.lock().unwrap(); while !t.stop.load(Relaxed) && w.play.is_none() && w.n == last { w = t.more.wait(w).unwrap() } w.clone() };
                if t.stop.load(Relaxed) { return }
                if w.h == 0 { last = w.n; std::thread::sleep(Duration::from_millis(15)); continue }
                let t0 = Instant::now();
                // while it plays, the picture for the moment it will be ready is made
                let at = match w.play { Some((i, a, v)) => a + (i.elapsed().as_secs_f64() + 0.012) * v as f64, None => w.t };
                let at = at.clamp(0., (w.p.end() - w.p.frame() * 0.5).max(0.));
                let q = show::picture(&w.p, w.p.snap(at) + 1e-5, w.h, &mut src);
                *t.pic.lock().unwrap() = Some((at, Arc::new(q)));
                t.new.store(true, Relaxed);
                last = w.n;
                let k = t0.elapsed().as_secs_f32();
                t.pace.store((10. / k.max(0.001)) as u32, Relaxed);
                if let Some(f) = crate::views::terminal::WAKE.get() { f() }
                if w.play.is_some() { let f = w.p.frame() as f32 - k; if f > 0.002 { std::thread::sleep(Duration::from_secs_f32(f - 0.001)) } }
            }
        });
        Player { s, voice: None, run: None, at: 0., p: Default::default(), count: Default::default() }
    }
    fn tell(&self, f: impl FnOnce(&mut Want)) { let mut w = self.s.want.lock().unwrap(); f(&mut w); w.n += 1; drop(w); self.s.more.notify_all() }
    pub fn show(&mut self, p: Arc<Project>, h: u32) { self.p = p.clone(); let t = self.at; self.tell(|w| { w.p = p; w.h = h; if w.play.is_none() { w.t = t } }) }
    pub fn seek(&mut self, t: f64) { let on = self.run.map(|r| r.2); if on.is_some() { self.pause() } self.at = t.clamp(0., self.p.end()); let t = self.at; self.tell(|w| w.t = t); if let Some(v) = on { self.play(v) } }
    pub fn playing(&self) -> bool { self.run.is_some() }
    pub fn play(&mut self, v: f32) {
        if self.p.end() <= 0. { return }
        if v > 0. && self.at >= self.p.end() - self.p.frame() { self.at = 0. }
        let (a, now) = (self.at, Instant::now());
        self.run = Some((a, now, v));
        self.tell(|w| w.play = Some((now, a, v)));
        // sound only at its own speed
        if v == 1. {
            let (s, n) = (self.s.clone(), Arc::new(AtomicI64::new((a * RATE as f64) as i64)));
            let mut src = files::Files::new();
            self.count = Default::default();
            self.voice = crate::plat::speaker(Box::new(move |o| {
                let p = s.want.lock().unwrap().p.clone();
                let at = n.fetch_add(o.len() as i64, Relaxed);
                let m = tone::mix(&p, at, o.len(), &mut src);
                for i in 0..2 { let l = m.iter().map(|x| x[i].abs()).fold(0f32, f32::max); s.level[i].store(l.to_bits(), Relaxed) }
                o.copy_from_slice(&m)
            }))
        }
    }
    pub fn pause(&mut self) {
        self.at = self.now();
        self.run = None;
        self.voice = None;
        for l in &self.s.level { l.store(0, Relaxed) }
        let t = self.at;
        self.tell(|w| { w.play = None; w.t = t })
    }
    /// Where the film is.
    pub fn now(&mut self) -> f64 {
        let Some((a, i, v)) = self.run else { return self.at };
        let gone = match &self.voice { Some(s) => { let h = s.heard() as f64 / RATE as f64; let own = i.elapsed().as_secs_f64(); if h > 0. && (own - h).abs() > 0.045 { let i2 = Instant::now() - Duration::from_secs_f64(h.max(0.)); self.run = Some((a, i2, v)); self.s.want.lock().unwrap().play = Some((i2, a, v)); h } else { own } } None => i.elapsed().as_secs_f64() };
        let t = a + gone * v as f64;
        if t >= self.p.end() || t < 0. { self.run = None; self.voice = None; self.at = if t < 0. { 0. } else { self.p.end() }; let t = self.at; self.tell(|w| { w.play = None; w.t = t }); return self.at }
        t
    }
    /// The newest picture, and whether it wasn't seen before.
    pub fn picture(&self) -> (Option<Arc<Pixmap>>, bool) { (self.s.pic.lock().unwrap().as_ref().map(|p| p.1.clone()), self.s.new.swap(false, Relaxed)) }
    pub fn fresh(&self) -> bool { self.s.new.load(Relaxed) }
    pub fn level(&self) -> [f32; 2] { [0, 1].map(|i| f32::from_bits(self.s.level[i].load(Relaxed))) }
    pub fn pace(&self) -> f32 { self.s.pace.load(Relaxed) as f32 / 10. }
}
