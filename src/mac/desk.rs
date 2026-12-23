//! What Simple Shell changes on a Mac while it runs, and putting it back.
use super::ffi::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Before {
    /// As `defaults` printed them; None when they were never set
    hide: Option<String>,
    delay: Option<String>,
    menubar: Option<bool>,
    dock_changed: bool,
}
fn file() -> PathBuf {
    crate::config::dir().join("before.json")
}
fn load() -> Before {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save(b: &Before) {
    if let Ok(s) = serde_json::to_string_pretty(b) {
        let _ = std::fs::write(file(), s);
    }
}
/// True while the changes are in effect, including after a crash.
pub fn altered() -> bool {
    file().exists()
}
fn read(k: &str) -> Option<String> {
    run("/usr/bin/defaults", &["read", "com.apple.dock", k]).map(|s| s.trim().into())
}
fn write(k: &str, ty: &str, v: &str) {
    let _ = run("/usr/bin/defaults", &["write", "com.apple.dock", k, ty, v]);
}
static DOING: Mutex<()> = Mutex::new(());
/// Writes the record that marks the shell as running.
pub fn begin() {
    if !altered() {
        save(&Before::default())
    }
}
/// Hides the Mac's Dock by giving it a very long reveal delay, or brings it back.
pub fn dock(hide: bool) {
    let _g = DOING.lock().unwrap();
    let mut b = load();
    if hide == b.dock_changed {
        return;
    }
    if hide {
        b.hide = read("autohide");
        b.delay = read("autohide-delay");
        b.dock_changed = true;
        save(&b);
        write("autohide", "-bool", "true");
        write("autohide-delay", "-float", "1000");
    } else {
        write("autohide", "-bool", if b.hide.as_deref() == Some("1") { "true" } else { "false" });
        match &b.delay {
            Some(d) => write("autohide-delay", "-float", d),
            None => drop(run("/usr/bin/defaults", &["delete", "com.apple.dock", "autohide-delay"])),
        }
        b.dock_changed = false;
        save(&b);
    }
    restart()
}
/// The Dock reads its settings when it starts; they need a moment to be written.
fn restart() {
    std::thread::sleep(std::time::Duration::from_millis(350));
    let _ = run("/usr/bin/killall", &["Dock"]);
}
/// The Dock is there although it should be out of the way: our note about it was old, or it overwrote what we set.
pub fn dock_again() {
    let _g = DOING.lock().unwrap();
    let mut b = load();
    if !b.dock_changed {
        (b.hide, b.delay, b.dock_changed) = (read("autohide"), read("autohide-delay").filter(|d| d != "1000"), true);
        save(&b)
    }
    write("autohide", "-bool", "true");
    write("autohide-delay", "-float", "1000");
    restart()
}
fn menubar_hidden() -> Option<bool> {
    script("tell application \"System Events\" to get autohide menu bar of dock preferences").map(|s| s.trim() == "true")
}
/// The looks with a taskbar have no bar along the top, so the Mac's own slides away too.
pub fn menubar(hide: bool) {
    let _g = DOING.lock().unwrap();
    let mut b = load();
    if hide == b.menubar.is_some() {
        return;
    }
    let set = |v: bool| script(&format!("tell application \"System Events\" to set autohide menu bar of dock preferences to {v}"));
    if hide {
        let Some(was) = menubar_hidden() else { return };
        b.menubar = Some(was);
        save(&b);
        if !was {
            set(true);
        }
    } else {
        if b.menubar == Some(false) {
            set(false);
        }
        b.menubar = None;
        save(&b)
    }
}
/// Puts everything back. Safe to call more than once.
pub fn restore() {
    if altered() {
        dock(false);
        menubar(false);
        let _ = std::fs::remove_file(file());
    }
}
pub fn is_dark() -> bool {
    run("/usr/bin/defaults", &["read", "-g", "AppleInterfaceStyle"]).map_or(false, |s| s.contains("Dark"))
}
pub fn set_dark(d: bool) {
    std::thread::spawn(move || {
        if is_dark() != d {
            script(&format!("tell application \"System Events\" to tell appearance preferences to set dark mode to {d}"));
        }
    });
}
fn agent() -> PathBuf {
    super::shellio::home().join("Library/LaunchAgents/app.simpleshell.plist")
}
/// Starts with the person's session, or stops doing so.
pub fn autostart(on: bool) {
    let f = agent();
    if !on {
        let _ = std::fs::remove_file(f);
        return;
    }
    let Ok(e) = std::env::current_exe() else { return };
    let e = e.to_string_lossy().replace('&', "&amp;").replace('<', "&lt;");
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let _ = std::fs::write(
        f,
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>app.simpleshell</string>\n<key>ProgramArguments</key><array><string>{e}</string><string>--startup</string></array>\n<key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n"),
    );
}
