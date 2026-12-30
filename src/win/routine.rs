//! What happens by itself: kinds of Focus that come and go, shortcuts step by step, and the time each app was in front.
use super::*;
use crate::ways::{self, Recipe, Spent, Step, When, DOING};

#[derive(Default)]
pub struct Routine {
    /// The Focus that should be on by itself, as of the last look
    due: Option<String>,
    /// The minute whose shortcuts have run
    minute: Option<i64>,
    /// The Focus that was on, for shortcuts that start with one
    focus: String,
    /// Apps that were open, for shortcuts that start with one
    open: Option<Vec<String>>,
    /// Signing in was noticed
    began: bool,
    /// The shortcut that runs, which step comes next, and a number a stop makes worthless
    job: Option<(Recipe, usize)>,
    turn: u32,
    spent: Option<Spent>,
    /// Time that isn't written down yet, and since when
    rest: Duration,
    last: Option<Instant>,
    kept: Option<Instant>,
    /// Seconds an app got on top of its limit today, and the ones somebody was told about
    more: HashMap<String, u32>,
    told: Vec<String>,
}
fn book() -> std::path::PathBuf { crate::config::dir().join("time.json") }

impl Shell {
    /// Once a second.
    pub(super) fn routine(&mut self) {
        let t = chrono::Local::now().naive_local();
        use chrono::{Datelike, Timelike};
        let (day, min) = (t.weekday().num_days_from_monday() as u8, (t.hour() * 60 + t.minute()) as u16);
        if self.setup { return }
        // ---- signing in
        if !std::mem::replace(&mut self.way.began, true) && std::env::args().any(|a| a == "--startup") {
            self.trigger(|w| *w == When::Login)
        }
        // ---- the clock
        let now = t.and_utc().timestamp() / 60;
        if self.way.minute != Some(now) {
            // not what the PC has slept through
            let first = self.way.minute.replace(now).is_none();
            if !first { self.trigger(|w| matches!(w, When::Time(m, d) if *m == min && d & (1 << day) != 0)) }
        }
        // ---- a Focus that comes by itself
        let front = self.front().map(|w| w.key.clone()).unwrap_or_default();
        let due = ways::due(&self.cx.cfg.focuses, day, min, &front).map(|m| m.name.clone());
        if due != self.way.due {
            self.way.due = due.clone();
            let c = &mut self.cx.cfg;
            match due {
                // one that was chosen by hand stays
                Some(n) if !c.focus || c.focus_own => { ways::turn(c, Some(&n), true); self.exec(Cmd::ConfigChanged, 0) }
                None if c.focus && c.focus_own => { ways::turn(c, None, false); self.exec(Cmd::ConfigChanged, 0) }
                _ => {}
            }
        }
        let is = if self.cx.cfg.focus { self.cx.cfg.focus_name.clone() } else { String::new() };
        if is != self.way.focus {
            self.way.focus = is.clone();
            if !is.is_empty() { self.trigger(|w| *w == When::Focus(is.clone())) }
        }
        self.count(&t.format("%Y-%m-%d").to_string())
    }
    fn front(&self) -> Option<&Win> { self.cx.sys.windows.iter().find(|w| w.id == self.cx.sys.active && !w.min) }
    /// The windows that are open have changed.
    pub(super) fn opened(&mut self) {
        let mut l: Vec<String> = self.cx.sys.windows.iter().map(|w| w.key.clone()).collect();
        l.sort();
        l.dedup();
        let old = self.way.open.replace(l.clone());
        let Some(old) = old else { return };
        if self.setup { return }
        for k in l.iter().filter(|k| !old.contains(k) && !matches!(k.as_str(), "finder" | "about")) { crate::shelves::opened(k) }
        for k in l.into_iter().filter(|k| !old.contains(k)) { self.trigger(|w| matches!(w, When::App(a, _) if *a == k)) }
    }
    fn trigger(&mut self, f: impl Fn(&When) -> bool) {
        if let Some(r) = self.cx.cfg.recipes.iter().find(|r| f(&r.when)).map(|r| r.id) { self.recipe(&r.to_string()) }
    }

    // ------------------------------------------------------------ shortcuts

    pub(super) fn recipe(&mut self, what: &str) {
        self.way.turn += 1;
        self.way.job = None;
        *DOING.lock().unwrap() = None;
        if let Some(r) = self.cx.cfg.recipes.iter().find(|r| r.id.to_string() == what).cloned() {
            self.way.job = Some((r, 0));
            self.go_on(self.way.turn)
        }
    }
    pub(super) fn go_on(&mut self, turn: u32) {
        if turn != self.way.turn { return }
        // one step at a time, so each has begun before the next
        let Some((r, n)) = self.way.job.take() else { return };
        let Some(s) = r.steps.get(n).cloned() else { *DOING.lock().unwrap() = None; return };
        *DOING.lock().unwrap() = Some((r.id, n));
        self.way.job = Some((r, n + 1));
        let mut wait = 350;
        let talk = matches!(s, Step::Say(_));
        match s {
            Step::Wait(n) => wait = n as u64 * 1000,
            Step::Say(t) => {
                let tx = self.tx.clone();
                std::thread::spawn(move || { say(&t); tx.send(Upd::Step(turn)) });
            }
            s => self.step(s),
        }
        if talk { return }
        let tx = self.tx.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(wait)); tx.send(Upd::Step(turn)) });
    }
    fn step(&mut self, s: Step) {
        match s {
            Step::App(k, _, p) => {
                let p = self.cx.sys.apps.iter().find(|a| a.key == k).map(|a| a.path.clone()).unwrap_or(p);
                if !k.is_empty() { self.exec(Cmd::Launch(k, p), 0) }
            }
            Step::Link(u) => {
                let u = u.trim();
                let u = if u.contains("://") { u.to_string() } else { format!("https://{u}") };
                if u.starts_with("https://") || u.starts_with("http://") { self.exec(Cmd::Uri(u), 0) }
            }
            Step::Open(p) => { let p = p.trim().trim_matches('"').to_string(); if std::path::Path::new(&p).is_dir() { self.exec(Cmd::Finder(p), 0) } else if !p.is_empty() { self.exec(Cmd::Open(p), 0) } }
            Step::Focus(n) => { ways::turn(&mut self.cx.cfg, Some(n.as_str()).filter(|n| !n.is_empty()), false); self.exec(Cmd::ConfigChanged, 0) }
            Step::Dark(d) => { self.cx.cfg.mode = if d { Mode::Dark } else { Mode::Light }; self.exec(Cmd::ConfigChanged, 0) }
            Step::Volume(v) => {
                (self.cx.sys.volume, self.cx.sys.muted) = (v as f32 / 100., false);
                for c in [Cmd::Mute(false), Cmd::Volume(v as f32 / 100.)] { let _ = self.work.send(c); }
            }
            Step::Play => self.exec(Cmd::PlayPause, 0),
            Step::Tell(t) => { let t = notify::Toast::new("Shortcuts", if t.is_empty() { "Done" } else { &t }, "").icon("zap"); self.queue.push_back(t) }
            Step::Copy(t) => shellio::set_clip_text(&t),
            Step::Set(n) => if let Some(i) = self.cx.cfg.sets.iter().position(|s| s.name == n) { self.group_open(i) },
            Step::Shot => self.shot("screen:now"),
            Step::Clear => self.exec(Cmd::MinimizeAll, 0),
            Step::Awake(a) => { self.cx.cfg.awake = a; self.exec(Cmd::ConfigChanged, 0) }
            Step::Lock => self.exec(Cmd::Lock, 0),
            Step::Wait(_) | Step::Say(_) => {}
        }
    }

    // ------------------------------------------------------------ time in front of the screen

    fn count(&mut self, day: &str) {
        let gone = self.way.last.replace(Instant::now()).map_or(Duration::ZERO, |l| l.elapsed());
        if !self.cx.cfg.screen_time { return }
        if self.way.spent.is_none() {
            self.way.spent = Some(std::fs::read(book()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
            self.cx.sys.spent = self.way.spent.clone().unwrap().week();
        }
        // nobody there, or the PC was asleep: that isn't time in front of it
        if gone > Duration::from_secs(20) || idle() > Duration::from_secs(120) && !watched() { return }
        self.way.rest += gone;
        let secs = self.way.rest.as_secs() as u32;
        let Some((id, key, name)) = self.front().map(|w| (w.id, w.key.clone(), w.app.clone())) else { self.way.rest = Duration::ZERO; return };
        if secs == 0 { return }
        self.way.rest -= Duration::from_secs(secs as u64);
        let all = self.way.spent.as_mut().unwrap().add(day, &key, &name, secs);
        if self.way.kept.is_none_or(|k| k.elapsed() > Duration::from_secs(60)) { self.time_keep() }
        let Some(lim) = self.cx.cfg.limits.get(&key).map(|m| *m as u32 * 60 + self.way.more.get(&key).copied().unwrap_or(0)) else { return };
        if all < lim { return self.way.told.retain(|k| *k != key) }
        if self.cx.cfg.limits_ask && !self.full { self.minimize(id, true) }
        if self.way.told.contains(&key) && !self.cx.cfg.limits_ask { return }
        if self.queue.iter().any(|t| t.app == "Screen Time") || self.panes.iter().any(|p| matches!(&p.v, V::Toast(t) if t.app == "Screen Time")) { return }
        self.way.told.push(key.clone());
        let mut t = notify::Toast::new("Screen Time", &format!("That was {name} for today"), &format!("{} so far.", ways::long(all))).icon("hourglass");
        t.ask = Some(Cmd::App("time-more".into(), key));
        t.words = ("15 More Minutes".into(), "OK".into());
        self.queue.push_back(t)
    }
    pub(super) fn time_more(&mut self, key: &str) {
        let all = self.way.spent.as_ref().map_or(0, |s| s.days.values().next_back().and_then(|d| d.get(key)).copied().unwrap_or(0));
        let lim = self.cx.cfg.limits.get(key).copied().unwrap_or(0) as u32 * 60;
        self.way.more.insert(key.into(), all.saturating_sub(lim) + 900);
        self.way.told.retain(|k| k != key);
        if let Some(w) = self.cx.sys.windows.iter().find(|w| w.key == key).map(|w| w.id) { self.focus(w) }
    }
    pub(super) fn time_keep(&mut self) {
        let Some(s) = &self.way.spent else { return };
        self.way.kept = Some(Instant::now());
        self.cx.sys.spent = s.week();
        if let Ok(b) = serde_json::to_vec(s) {
            let t = book().with_extension("new");
            if std::fs::write(&t, b).is_ok() { let _ = std::fs::rename(&t, book()); }
        }
        self.dirty(|v| matches!(v, V::Settings(_)))
    }
    pub(super) fn time_off(&mut self) {
        self.cx.cfg.screen_time = false;
        self.way.spent = None;
        self.cx.sys.spent = Default::default();
        let _ = std::fs::remove_file(book());
        self.exec(Cmd::ConfigChanged, 0)
    }
}
/// Reads a text aloud with the voice Windows has for it, and comes back when it is done.
fn say(t: &str) {
    use windows::Win32::Media::Speech::{ISpVoice, SpVoice, SPF_IS_NOT_XML};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    shellio::com();
    unsafe {
        let Ok(v) = CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL) else { return };
        let _ = v.Speak(&HSTRING::from(t), SPF_IS_NOT_XML.0 as u32, None);
    }
}
