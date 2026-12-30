//! The same settings on every PC of a Simple account. They travel locked with the account's own key, over iSender's
//! relays, so only the person's own computers can read them.
use crate::config::Config;
use crate::sender::engine::{Do, Phase};
use serde_json::{Map, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What stays on its own PC: files, sizes, what Windows is told, and everything about safety.
const HERE: &[&str] = &[
    "desktop_places", "dock_folders", "sets", "clips", "stage", "widgets", "wallpaper", "look_walls", "wall_each", "icons", "photos", "dock_pins", "pins_seeded", "pins_core", "titlebar_exclude", "launch_at_login", "setup_done", "pc_name", "term_shell", "lite", "lite_auto", "live", "live_fps", "live_battery", "game_mode", "game_priority", "game_power", "game_quiet", "own_tray", "close_explorer", "ctrl_q", "wayfarer_asked",
    "boot_lock", "lock_image", "update_repo", "update_auto", "update_test", "seen_version", "came_from", "news", "guard_on", "guard_startup", "guard_apps", "guard_unsigned", "guard_online", "mac_hide_dock", "mac_app_menus", "mac_keep_clear", "plugins", "mods", "custom", "before", "over", "mod_tweak", "mod_wallpaper", "sync", "awake", "focus", "silent", "clocks", "tone", "res_list", "on_tv", "drive", "mail", "font", "emoji_font", "region", "pc_id", "signed",
];
/// What is shared, as text.
pub fn share(c: &Config) -> String {
    let Ok(Value::Object(mut m)) = serde_json::to_value(c) else { return String::new() };
    m.retain(|k, _| !HERE.contains(&k.as_str()));
    Value::Object(m).to_string()
}
/// Takes on what another PC shared, and nothing else.
pub fn take(c: &mut Config, s: &str) -> bool {
    let Ok(Value::Object(new)) = serde_json::from_str::<Value>(s) else { return false };
    let Ok(Value::Object(mut m)) = serde_json::to_value(&*c) else { return false };
    let known: Map<String, Value> = new.into_iter().filter(|(k, _)| !HERE.contains(&k.as_str()) && m.contains_key(k)).collect();
    m.extend(known);
    let mut n = Config::read(&Value::Object(m).to_string());
    (n.over, n.mod_tweak, n.mod_wallpaper) = (c.over.clone(), c.mod_tweak.clone(), c.mod_wallpaper.clone());
    if n == *c {
        return false;
    }
    *c = n;
    true
}
#[derive(Default)]
struct State {
    on: bool,
    /// What the other PCs know, and since when ours differs from it
    sent: String,
    differs: Option<Instant>,
    /// When what we took on or left was written
    at: i64,
}
static S: Mutex<Option<State>> = Mutex::new(None);
/// Another PC has settings and nobody has said yet whose count.
pub fn asks() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask("two", "").is_some();
    #[cfg(not(target_arch = "wasm32"))]
    S.lock().unwrap().as_ref().is_some_and(|s| s.on && s.sent.is_empty())
}
/// Once a second. True when the settings have changed because of another PC.
pub fn tick(c: &mut Config) -> bool {
    let mut g = S.lock().unwrap();
    let s = g.get_or_insert_with(Default::default);
    if !c.sync {
        *s = State::default();
        return false;
    }
    let Some(e) = crate::sender::get() else { return false };
    let (ready, cloud, up) = {
        let v = e.view.lock().unwrap();
        (v.phase == Phase::Ready, v.cloud.clone(), v.relays.iter().any(|r| r.1))
    };
    if !ready || !up {
        return false;
    }
    let mine = share(c);
    if !s.on {
        // what was agreed on last time counts as known
        s.on = true;
        if let Ok(t) = std::fs::read_to_string(crate::config::dir().join("synced.json")) {
            s.sent = t
        }
        s.differs = Some(Instant::now());
    }
    if let Some((at, t)) = cloud.filter(|x| x.0 > s.at) {
        if t == mine {
            s.at = at;
            keep(s, &mine);
            return false;
        }
        if s.sent.is_empty() {
            // the first time on this PC it's their choice
            return false;
        }
        s.at = at;
        // somebody is changing things right here: the newer word counts, and that is ours
        if mine == s.sent && take(c, &t) {
            let m = share(c);
            keep(s, &m);
            return true;
        }
        return false;
    }
    if mine == s.sent {
        s.differs = None;
        return false;
    }
    let since = *s.differs.get_or_insert_with(Instant::now);
    if since.elapsed() > Duration::from_secs(6) {
        s.at = crate::sender::crypt::now();
        e.send(Do::Leave(mine.clone()));
        keep(s, &mine);
        s.differs = None
    }
    false
}
fn keep(s: &mut State, t: &str) {
    s.sent = t.into();
    let _ = std::fs::write(crate::config::dir().join("synced.json"), t);
}
/// Puts this PC on the list the others see. True when that changed something.
pub fn here(c: &mut Config, name: &str, model: &str, laptop: bool) -> bool {
    if !c.sync || !crate::sender::get().is_some_and(|e| e.view.lock().unwrap().phase == Phase::Ready) { return false }
    sign(c, name, model, laptop, crate::clock::millis() / 86_400_000)
}
fn sign(c: &mut Config, name: &str, model: &str, laptop: bool, day: i64) -> bool {
    if c.pc_id.is_empty() { c.pc_id = format!("{:08x}", crate::clock::millis() as u32 ^ crate::ui::hid(name, model.len()) as u32) }
    let me = crate::config::Pc { id: c.pc_id.clone(), name: name.chars().take(60).collect(), model: model.chars().take(60).collect(), laptop, day };
    match c.pcs.iter_mut().find(|p| p.id == me.id) {
        Some(p) if *p == me => return false,
        Some(p) => *p = me,
        None => c.pcs.push(me),
    }
    // more than anybody has
    if c.pcs.len() > 24 { c.pcs.sort_by_key(|p| -p.day); c.pcs.truncate(24) }
    true
}
/// Their answer: the settings of the other PC, or the ones here.
pub fn choose(c: &mut Config, theirs: bool) {
    let mut g = S.lock().unwrap();
    let s = g.get_or_insert_with(Default::default);
    let cloud = crate::sender::get().and_then(|e| e.view.lock().unwrap().cloud.clone());
    if let Some((at, t)) = cloud {
        s.at = at;
        if theirs {
            take(c, &t);
            let m = share(c);
            keep(s, &m)
        } else {
            keep(s, "-")
        }
    }
}
/// Forgets the agreement, when the account leaves this PC.
pub fn forget() {
    #[cfg(target_arch = "wasm32")]
    crate::guest::ask("unsync", "");
    *S.lock().unwrap() = None;
    let _ = std::fs::remove_file(crate::config::dir().join("synced.json"));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcs_find_each_other() {
        let (mut a, mut b) = (Config::default(), Config::default());
        assert!(sign(&mut a, "Desk", "Tower", false, 9) && !sign(&mut a, "Desk", "Tower", false, 9));
        assert!(sign(&mut b, "Lap", "Slim 14", true, 9));
        b.pc_id = "other".into();
        b.pcs[0].id = "other".into();
        // each takes on the other's list and puts itself back on it
        assert!(take(&mut b, &share(&a)) && b.pcs.len() == 1 && b.pc_id == "other");
        assert!(sign(&mut b, "Lap", "Slim 14", true, 9) && b.pcs.len() == 2);
        assert!(take(&mut a, &share(&b)) && !sign(&mut a, "Desk", "Tower", false, 9) && a.pcs.len() == 2);
    }
    #[test]
    fn only_what_should_travel_does() {
        let a = Config { accent: 3, dock_size: 61., guard_on: true, user_name: "Ada".into(), update_repo: "me/x".into(), ..Default::default() };
        let t = share(&a);
        assert!(t.contains("\"accent\":3") && !t.contains("guard") && !t.contains("update_repo") && t.len() < 40_000);
        let mut b = Config { guard_on: false, update_repo: "them/y".into(), ..Default::default() };
        assert!(take(&mut b, &t) && b.accent == 3 && b.dock_size == 61. && !b.guard_on && b.update_repo == "them/y" && b.user_name == "Ada");
        assert!(!take(&mut b, &t));
        // a text with what isn't ours to change changes nothing of that
        assert!(!take(&mut b, r#"{"guard_on":true,"update_repo":"evil/z","plugins":["x"],"nonsense":1}"#));
        assert!(!take(&mut b, "nope") && b.update_repo == "them/y");
        // a value that makes no sense is left out, the rest is taken
        assert!(take(&mut b, r#"{"accent":"blue","dock_mag":true}"#) || b.dock_mag);
    }
}
