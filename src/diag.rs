//! Run Diagnostics: looks at everything Simple Shell needs to work, one thing after the other, and can mend some of it.
use crate::config::dir;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Wait,
    Ok,
    Bad,
    /// Turned off, or not there on this computer
    Off,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    /// What was found, in one line
    pub what: String,
    pub mark: Mark,
    /// We know something to try
    pub fix: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Looking,
    Mending,
    /// It was mended, and looked at once more
    Tried,
}
#[derive(Clone, Default)]
pub struct Run {
    pub list: Vec<Check>,
    pub stage: Stage,
    pub since: Option<Instant>,
}
static NOW: Mutex<Option<Run>> = Mutex::new(None);
/// Everything that is looked at, in the order it is shown. What a system doesn't have is left out by its shell.
const ALL: &[(&str, &str, &str)] = &[
    ("bars", "app-window-mac", "Menu bar, Dock and taskbar"),
    ("room", "maximize", "Room for them beside windows"),
    ("game", "gamepad-2", "Full-screen detection"),
    ("taskbar", "app-window", "Windows' taskbar out of the way"),
    ("dock", "app-window", "The Mac's own Dock out of the way"),
    ("keys", "keyboard", "Windows key and shortcuts"),
    ("access", "accessibility", "Accessibility permission"),
    ("explorer", "folder", "Windows Explorer"),
    ("tray", "chevron-up", "Icons beside the clock"),
    ("wall", "image", "Wallpaper"),
    ("glass", "sparkles", "Graphics card"),
    ("save", "hard-drive", "Settings can be saved"),
    ("crash", "shield-check", "Crashes"),
    ("net", "globe", "Internet"),
    ("isender", "message-circle", "iSender"),
    ("update", "download", "Newest version"),
];
pub fn now() -> Run {
    NOW.lock().unwrap().clone().unwrap_or_default()
}
/// Begins anew with these.
pub fn begin(ids: &[&str], stage: Stage) {
    let list = ALL.iter().filter(|a| ids.contains(&a.0)).map(|a| Check { id: a.0, icon: a.1, name: a.2, what: String::new(), mark: Mark::Wait, fix: false }).collect();
    *NOW.lock().unwrap() = Some(Run { list, stage, since: Some(Instant::now()) })
}
pub fn mending() {
    if let Some(r) = NOW.lock().unwrap().as_mut() {
        r.stage = Stage::Mending
    }
}
/// For pictures.
pub fn pretend(r: Run) {
    *NOW.lock().unwrap() = Some(r)
}
fn put(id: &str, mark: Mark, what: String, fix: bool) {
    if let Some(c) = NOW.lock().unwrap().as_mut().and_then(|r| r.list.iter_mut().find(|c| c.id == id)) {
        (c.mark, c.what, c.fix) = (mark, what, fix)
    }
}
pub fn ok(id: &str, what: &str) {
    put(id, Mark::Ok, what.into(), false)
}
pub fn off(id: &str, what: &str) {
    put(id, Mark::Off, what.into(), false)
}
pub fn bad(id: &str, what: &str, fix: bool) {
    put(id, Mark::Bad, what.into(), fix)
}
/// Good when `yes`, or else this went wrong.
pub fn test(id: &str, yes: bool, good: &str, wrong: &str, fix: bool) {
    if yes { ok(id, good) } else { bad(id, wrong, fix) }
}
/// What can be mended, and hasn't been well.
pub fn sick() -> Vec<&'static str> {
    now().list.iter().filter(|c| c.mark == Mark::Bad && c.fix).map(|c| c.id).collect()
}
/// What is the same on every system. Takes a while, so it runs beside the shell.
pub fn common() {
    // ---- a file goes in, comes back, and is gone
    let p = dir().join("diagnostics.tmp");
    let well = std::fs::write(&p, "simple").is_ok() && std::fs::read(&p).is_ok_and(|b| b == b"simple");
    let _ = std::fs::remove_file(&p);
    test("save", well, "A test file could be written and read", "The settings folder can't be written to. Is the disk full, or does an antivirus block it?", false);
    // ---- crashes leave a note
    let p = dir().join("crash.log");
    let age = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok());
    match age.filter(|a| *a < Duration::from_secs(2 * 86400)) {
        None => ok("crash", "Nothing in the last two days"),
        Some(a) => {
            let h = a.as_secs() / 3600;
            bad("crash", &format!("It crashed {}. Copy the report and send it to us", if h == 0 { "within the last hour".into() } else if h == 1 { "an hour ago".into() } else { format!("{h} hours ago") }), false)
        }
    }
    // ---- where updates and the community come from
    let on = crate::plat::ask("https://raw.githubusercontent.com/gdnarrator-sketch/simple-shell/main/community.json", 1 << 16).is_some();
    test("net", on, "GitHub answers", "GitHub can't be reached, so there are no updates. Is the internet on, or does a firewall block Simple Shell?", false);
    // ---- the messenger, if there is an account
    if !crate::sender::known() {
        return off("isender", "No account on this computer");
    }
    let Some(e) = crate::sender::get() else { return off("isender", "Opens with the first message") };
    let t = Instant::now();
    loop {
        let (up, all) = {
            let v = e.view.lock().unwrap();
            if v.phase != crate::sender::engine::Phase::Ready {
                return off("isender", "Waits for your password");
            }
            (v.relays.iter().filter(|r| r.1).count(), v.relays.len())
        };
        if up > 0 {
            return ok("isender", &format!("Connected to {up} of {all} relays"));
        }
        if t.elapsed() > Duration::from_secs(6) {
            return bad("isender", "None of the relays answers, so messages can't come or go", on);
        }
        std::thread::sleep(Duration::from_millis(250))
    }
}
/// The findings as text, to send to somebody who can help. Without names, folders or anything else about the person.
pub fn report(os: &str, look: &str, screen: &str) -> String {
    let r = now();
    let mut t = format!("Simple Shell {} · {os} · {look} · {screen}\n", crate::update::VERSION);
    for c in &r.list {
        t += &format!("{}  {}{}\n", match c.mark { Mark::Ok => "OK     ", Mark::Bad => "PROBLEM", Mark::Off => "off    ", Mark::Wait => "?      " }, c.name, if c.what.is_empty() { String::new() } else { format!(": {}", c.what) })
    }
    if r.list.iter().any(|c| c.id == "crash" && c.mark == Mark::Bad) {
        let s = std::fs::read_to_string(dir().join("crash.log")).unwrap_or_default();
        t += &format!("\nLast crash:\n{}\n", clean(&s.chars().take(900).collect::<String>()))
    }
    t
}
/// Takes the person's name out of paths.
fn clean(s: &str) -> String {
    let mut s = s.to_string();
    for k in ["USERPROFILE", "HOME"] {
        if let Ok(h) = std::env::var(k) {
            if h.len() > 3 {
                s = s.replace(&h, "~").replace(&h.replace('\\', "\\\\"), "~")
            }
        }
    }
    for k in ["USERNAME", "USER"] {
        if let Ok(n) = std::env::var(k) {
            if n.len() > 2 {
                s = s.replace(&n, "someone")
            }
        }
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_and_tells() {
        assert!(ALL.iter().all(|a| crate::gfx::has_sym(a.1)), "{:?}", ALL.iter().find(|a| !crate::gfx::has_sym(a.1)));
        begin(&["bars", "keys", "save"], Stage::Looking);
        assert!(now().list.len() == 3 && now().list.iter().all(|c| c.mark == Mark::Wait));
        ok("bars", "They are there");
        bad("keys", "The keyboard isn't heard", true);
        bad("save", "Disk full", false);
        assert_eq!(sick(), ["keys"]);
        let t = report("Windows 11", "Tahoe", "1920x1080");
        assert!(t.contains("PROBLEM  Windows key") && t.contains("OK       Menu bar"));
        std::env::set_var("USERNAME", "Margarete");
        assert_eq!(clean("C:/Users/Margarete/x"), "C:/Users/someone/x");
    }
}
