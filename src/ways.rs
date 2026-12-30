//! What SimpleOS does by itself: kinds of Focus and when they come, shortcuts of several steps, short words that become
//! long ones, and how long each app was in front.
use crate::config::{Config, Mode as Look};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Days of the week as bits, Monday first; 127 is every day.
pub const DAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    pub name: String,
    pub sym: String,
    pub hue: u32,
    /// Whose notifications still come through, by the name they go by
    pub allow: Vec<String>,
    /// Comes by itself, from and to in minutes of the day, on these days
    pub timed: bool,
    pub from: u16,
    pub to: u16,
    pub days: u8,
    /// Comes while one of these is in front
    pub with: Vec<String>,
    /// 0 stays as it is, 1 light, 2 dark
    pub look: u8,
    pub silent: bool,
}
impl Default for Mode { fn default() -> Mode { Mode { name: "Focus".into(), sym: "moon".into(), hue: 0x5e5ce6, allow: vec![], timed: false, from: 22 * 60, to: 7 * 60, days: 127, with: vec![], look: 0, silent: false } } }
pub fn first() -> Vec<Mode> {
    let m = |n: &str, s: &str, h, from, to, days| Mode { name: n.into(), sym: s.into(), hue: h, from, to, days, ..Default::default() };
    vec![m("Do Not Disturb", "moon", 0x5e5ce6, 22 * 60, 7 * 60, 127), m("Work", "id-card", 0x32ade6, 9 * 60, 17 * 60, 31), Mode { look: 2, ..m("Sleep", "bed-double", 0x30b0c7, 23 * 60, 7 * 60, 127) }, Mode { silent: true, ..m("Gaming", "gamepad-2", 0xaf52de, 18 * 60, 21 * 60, 127) }, m("Reading", "book-open", 0xff9500, 20 * 60, 21 * 60, 127)]
}
impl Mode {
    /// Whether its time has come. A night belongs to the day it begins on.
    pub fn due(&self, day: u8, min: u16) -> bool {
        if !self.timed { return false }
        let on = |d: u8| self.days & (1 << (d % 7)) != 0;
        if self.from < self.to { on(day) && (self.from..self.to).contains(&min) } else { on(day) && min >= self.from || on(day + 6) && min < self.to }
    }
    pub fn lets(&self, app: &str) -> bool { let a = app.to_lowercase(); self.allow.iter().any(|x| { let x = x.to_lowercase(); x == a || a.contains(&x) || (a.len() > 3 && x.contains(&a)) }) }
}
/// Which kind of Focus should be on by itself: the one whose app is in front, then the one whose time it is.
pub fn due<'a>(l: &'a [Mode], day: u8, min: u16, front: &str) -> Option<&'a Mode> { l.iter().find(|m| !front.is_empty() && m.with.iter().any(|w| w == front)).or_else(|| l.iter().find(|m| m.due(day, min))) }
/// The kind that is on now.
pub fn now(c: &Config) -> Option<&Mode> { if c.focus { c.focuses.iter().find(|m| m.name == c.focus_name) } else { None } }
/// Whether what this app says has to wait.
pub fn hushed(c: &Config, app: &str) -> bool { c.silent && c.focus_was.is_none_or(|w| w.1) || c.focus && !now(c).is_some_and(|m| m.lets(app)) }
/// Turns a kind of Focus on, or off without a name. `own` says that it came by itself.
pub fn turn(c: &mut Config, name: Option<&str>, own: bool) {
    (c.focus, c.focus_name, c.focus_own) = (name.is_some(), name.unwrap_or("").into(), own && name.is_some());
    settle(c)
}
/// Brings the mode and the silence in line with the Focus that is on, and puts back what they were after it.
pub fn settle(c: &mut Config) {
    let m = now(c).map(|m| (m.look, m.silent)).unwrap_or((0, false));
    if let Some(w) = c.focus_was.take() { (c.mode, c.silent) = w }
    if m == (0, false) { return }
    c.focus_was = Some((c.mode, c.silent));
    match m.0 { 1 => c.mode = Look::Light, 2 => c.mode = Look::Dark, _ => {} }
    c.silent |= m.1
}
pub fn time(m: u16, day: bool) -> String { let (h, n) = (m / 60 % 24, m % 60); if day { format!("{h:02}:{n:02}") } else { format!("{}:{n:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }) } }
pub fn read_time(s: &str) -> Option<u16> {
    let t = s.trim().to_lowercase();
    let (pm, am) = (t.ends_with('p') || t.ends_with("pm"), t.ends_with('a') || t.ends_with("am"));
    let d = t.trim_end_matches(|c: char| c.is_alphabetic() || c == ' ');
    let (h, m) = d.split_once([':', '.']).unwrap_or((d, "0"));
    let (h, m): (u16, u16) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    let h = match (pm, am) { (true, _) if h < 12 => h + 12, (_, true) if h == 12 => 0, _ => h };
    (h < 24 && m < 60).then_some(h * 60 + m)
}

// ---------------------------------------------------------------- shortcuts

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// Key, name and where it is
    App(String, String, String),
    Link(String),
    Open(String),
    /// The name of a kind of Focus, or nothing to end it
    Focus(String),
    Dark(bool),
    Volume(u8),
    Say(String),
    Tell(String),
    Copy(String),
    Wait(u16),
    /// A saved set of windows
    Set(String),
    Play,
    Shot,
    Clear,
    Awake(bool),
    Lock,
}
/// Every kind of step: name, symbol, color, what its field asks for, and a new one.
pub fn steps() -> Vec<(&'static str, &'static str, u32, &'static str, Step)> {
    vec![
        ("Open App", "layout-grid", 0x0a84ff, "", Step::App(String::new(), String::new(), String::new())),
        ("Open Website", "globe", 0x32ade6, "https://", Step::Link(String::new())),
        ("Open File or Folder", "folder", 0x32ade6, "C:\\…", Step::Open(String::new())),
        ("Turn On Focus", "moon", 0x5e5ce6, "", Step::Focus("Do Not Disturb".into())),
        ("End Focus", "sun", 0x5e5ce6, "", Step::Focus(String::new())),
        ("Go Dark", "moon-star", 0x3a3a3c, "", Step::Dark(true)),
        ("Go Light", "sunrise", 0xffb340, "", Step::Dark(false)),
        ("Set Volume", "volume-2", 0xff2d55, "0 to 100", Step::Volume(30)),
        ("Play or Pause", "play", 0xff2d55, "", Step::Play),
        ("Say", "message-circle", 0x30d158, "What it says out loud", Step::Say(String::new())),
        ("Show a Note", "bell", 0xff453a, "What the note says", Step::Tell(String::new())),
        ("Copy Text", "copy", 0x8e8e93, "Text", Step::Copy(String::new())),
        ("Wait", "timer", 0x8e8e93, "Seconds", Step::Wait(5)),
        ("Bring Back Windows", "panels-top-left", 0x0a84ff, "Name of a saved set", Step::Set(String::new())),
        ("Take a Screenshot", "camera", 0xbf5af2, "", Step::Shot),
        ("Hide All Windows", "minimize", 0x64d2ff, "", Step::Clear),
        ("Keep Awake", "sun", 0xff9f0a, "", Step::Awake(true)),
        ("Lock", "lock", 0x8e8e93, "", Step::Lock),
    ]
}
impl Step {
    /// The number of its kind in `steps`.
    pub fn kind(&self) -> usize { let d = |s: &Step| std::mem::discriminant(s); steps().iter().position(|k| match (self, &k.4) { (Step::Focus(a), Step::Focus(b)) => a.is_empty() == b.is_empty(), (Step::Dark(a), Step::Dark(b)) => a == b, (a, b) => d(a) == d(b) }).unwrap_or(0) }
    /// What stands in its field.
    pub fn text(&self) -> Option<String> { Some(match self { Step::Link(s) | Step::Open(s) | Step::Say(s) | Step::Tell(s) | Step::Copy(s) | Step::Set(s) => s.clone(), Step::Volume(n) => n.to_string(), Step::Wait(n) => n.to_string(), _ => return None }) }
    pub fn put(&mut self, t: &str) { match self { Step::Link(s) | Step::Open(s) | Step::Say(s) | Step::Tell(s) | Step::Copy(s) | Step::Set(s) => *s = t.chars().take(2000).collect(), Step::Volume(n) => *n = t.trim().parse::<u32>().unwrap_or(0).min(100) as u8, Step::Wait(n) => *n = t.trim().parse::<u32>().unwrap_or(0).min(3600) as u16, _ => {} } }
}
/// Which shortcut runs, and which of its steps.
pub static DOING: std::sync::Mutex<Option<(u64, usize)>> = std::sync::Mutex::new(None);
/// Pictures a shortcut or a Focus can have.
pub const SYMS: [&str; 24] = ["zap", "moon", "bed-double", "id-card", "gamepad-2", "book-open", "music", "heart", "flame", "leaf", "star", "house", "sunrise", "moon-star", "film", "timer", "screen-share", "camera", "folder", "globe", "message-circle", "coffee", "graduation-cap", "dumbbell"];
pub fn sym(s: &str) -> &'static str { SYMS.iter().find(|x| **x == s).copied().unwrap_or("zap") }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum When {
    #[default]
    Asked,
    /// Minutes of the day, and on which days
    Time(u16, u8),
    Login,
    /// When this app is opened: its key and name
    App(String, String),
    Focus(String),
}
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe { pub id: u64, pub name: String, pub sym: String, pub hue: u32, pub steps: Vec<Step>, pub when: When, /** With Ctrl and Alt */ pub key: Option<char> }
/// Ready ones to begin with.
pub fn ideas() -> Vec<Recipe> {
    let k = |n: &str, s: &str, h: u32, l: Vec<Step>| Recipe { name: n.into(), sym: s.into(), hue: h, steps: l, ..Default::default() };
    let a = |k: &str, n: &str| Step::App(k.into(), n.into(), String::new());
    vec![
        k("Good Morning", "sunrise", 0xff9f0a, vec![Step::Focus(String::new()), Step::Dark(false), a("weather", "Weather"), a("calendar", "Calendar"), Step::Say("Good morning. Here is your day.".into())]),
        k("Deep Work", "zap", 0x5e5ce6, vec![Step::Focus("Work".into()), Step::Clear, a("notes", "Notes"), Step::Volume(20)]),
        k("Movie Night", "film", 0xff375f, vec![Step::Focus("Do Not Disturb".into()), Step::Dark(true), Step::Volume(70), Step::Awake(true), a("video", "Simple Player")]),
        k("Wind Down", "moon-star", 0x30b0c7, vec![Step::Dark(true), Step::Volume(15), Step::Focus("Sleep".into()), Step::Tell("Time to put the screen away.".into())]),
        k("Share My Screen", "screen-share", 0x30d158, vec![Step::Focus("Do Not Disturb".into()), Step::Clear, Step::Copy(String::new())]),
        k("Pomodoro", "timer", 0xff453a, vec![Step::Focus("Work".into()), Step::Wait(1500), Step::Focus(String::new()), Step::Say("Take five minutes.".into()), Step::Tell("Take five minutes.".into())]),
    ]
}

// ---------------------------------------------------------------- short words

/// Listens to what is typed only as far as the longest short word goes, and keeps nothing else.
#[derive(Default)]
pub struct Typed { l: String }
impl Typed {
    /// A letter came. Gives back how many letters to take away, and what to write, once a short word is complete.
    pub fn letter(&mut self, c: char, words: &[(String, String)]) -> Option<(usize, String)> {
        let end = c.is_whitespace() || ".,!?;:)".contains(c);
        if end {
            // the short word has to stand by itself
            let hit = words.iter().filter(|w| !w.0.is_empty() && self.l.ends_with(&w.0)).filter(|w| self.l[..self.l.len() - w.0.len()].chars().last().is_none_or(|b| !b.is_alphanumeric() || !w.0.chars().next().unwrap().is_alphanumeric())).max_by_key(|w| w.0.len());
            let r = hit.map(|w| (w.0.chars().count(), w.1.clone()));
            if r.is_some() || c.is_whitespace() { self.l.clear(); return r }
            // a sign may also be the beginning of a short word
        }
        self.l.push(c);
        let most = words.iter().map(|w| w.0.chars().count()).max().unwrap_or(0) + 1;
        while self.l.chars().count() > most { self.l.remove(0); }
        None
    }
    pub fn back(&mut self) { self.l.pop(); }
    pub fn forget(&mut self) { self.l.clear() }
}

// ---------------------------------------------------------------- time in front of the screen

/// Seconds for each app, by day ("2026-12-30").
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spent { pub days: BTreeMap<String, BTreeMap<String, u32>>, pub names: BTreeMap<String, String> }
impl Spent {
    pub fn add(&mut self, day: &str, key: &str, name: &str, secs: u32) -> u32 {
        while self.days.len() > 30 { let k = self.days.keys().next().unwrap().clone(); self.days.remove(&k); }
        if !name.is_empty() { self.names.insert(key.into(), name.into()); }
        let e = self.days.entry(day.into()).or_default().entry(key.into()).or_default();
        *e += secs;
        *e
    }
    /// The last seven days that have something, which is all that is ever shown.
    pub fn week(&self) -> Spent {
        let days: BTreeMap<_, _> = self.days.iter().rev().take(7).map(|(k, v)| (k.clone(), v.clone())).collect();
        let names = self.names.iter().filter(|n| days.values().any(|d: &BTreeMap<String, u32>| d.contains_key(n.0))).map(|(k, v)| (k.clone(), v.clone())).collect();
        Spent { days, names }
    }
    pub fn total(&self, day: &str) -> u32 { self.days.get(day).map_or(0, |d| d.values().sum()) }
    pub fn top(&self, day: &str) -> Vec<(String, String, u32)> { let mut l: Vec<_> = self.days.get(day).into_iter().flatten().map(|(k, s)| (k.clone(), self.names.get(k).cloned().unwrap_or(k.clone()), *s)).collect(); l.sort_by_key(|x| std::cmp::Reverse(x.2)); l }
}
pub fn long(s: u32) -> String { if s < 60 { "Less than a minute".into() } else if s < 3600 { format!("{} min", s / 60) } else { format!("{} h {} min", s / 3600, s / 60 % 60) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_night_begins_the_day_before() {
        let m = Mode { timed: true, days: 0b001_0000, ..Default::default() }; // Fridays, 22 to 7
        assert!(m.due(4, 22 * 60) && m.due(5, 6 * 60) && !m.due(5, 23 * 60) && !m.due(4, 6 * 60) && !m.due(4, 12 * 60));
        let w = Mode { timed: true, from: 540, to: 1020, days: 31, ..Default::default() };
        assert!(w.due(0, 540) && !w.due(0, 1020) && !w.due(6, 600));
        let l = vec![w.clone(), Mode { name: "Gaming".into(), with: vec!["game.exe".into()], ..Default::default() }];
        assert_eq!((due(&l, 0, 600, "game.exe").unwrap().name.as_str(), due(&l, 0, 600, "x").unwrap().name.as_str(), due(&l, 6, 600, "")), ("Gaming", "Focus", None));
        assert!(Mode { allow: vec!["iSender".into()], ..Default::default() }.lets("isender"))
    }
    #[test]
    fn a_focus_puts_back_what_it_changed() {
        let mut c = Config { focuses: first(), mode: Look::Light, ..Default::default() };
        turn(&mut c, Some("Sleep"), true);
        assert!(c.focus && c.focus_own && c.mode == Look::Dark && hushed(&c, "Mail"));
        turn(&mut c, Some("Gaming"), false);
        assert!(c.mode == Look::Light && c.silent && !c.focus_own);
        c.focuses[3].allow.push("Mail".into());
        assert!(!hushed(&c, "Mail") && hushed(&c, "Chat"), "whom one chose comes through");
        turn(&mut c, None, false);
        assert!(!c.focus && !c.silent && c.mode == Look::Light && c.focus_was.is_none() && !hushed(&c, "Chat"));
        c.silent = true;
        assert!(hushed(&c, "Mail"))
    }
    #[test]
    fn times() {
        for (s, m) in [("9", Some(540)), ("9:30 pm", Some(1290)), ("12am", Some(0)), ("12 pm", Some(720)), ("23:59", Some(1439)), ("24:00", None), ("x", None)] { assert_eq!(read_time(s), m, "{s}") }
        assert_eq!((time(0, false), time(1290, false), time(545, true)), ("12:00 AM".into(), "9:30 PM".into(), "09:05".into()))
    }
    #[test]
    fn short_words_become_long_ones() {
        let w = vec![("omw".to_string(), "On my way!".to_string()), (";mail".to_string(), "me@example.com".to_string())];
        let mut t = Typed::default();
        let mut say = |s: &str| s.chars().filter_map(|c| t.letter(c, &w)).last();
        assert_eq!(say("hello omw "), Some((3, "On my way!".into())));
        assert_eq!(say("comw "), None);
        assert_eq!(say("write to ;mail,"), Some((5, "me@example.com".into())));
        assert_eq!(say("omwx "), None);
        for c in "omx".chars() { t.letter(c, &w); }
        t.back();
        t.letter('w', &w);
        assert!(t.letter(' ', &w).is_some());
        assert!(t.l.is_empty())
    }
    #[test]
    fn steps_know_their_kind() { for (i, s) in steps().iter().enumerate() { assert_eq!(s.4.kind(), i, "{}", s.0) } }
}
