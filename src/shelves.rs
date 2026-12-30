//! What sort of app something is, and which ones are opened the most.
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const KINDS: [&str; 9] = ["Utilities", "Developer Tools", "Social", "Productivity & Finance", "Entertainment", "Games", "Creativity", "Information & Reading", "Internet"];
/// Words in names that say it, the sure ones first.
const WORDS: [(usize, &[&str]); 9] = [
    (5, &["game", "steam", "roblox", "minecraft", "epic games", "gog", "battle.net", "riot", "valorant", "league of legends", "ubisoft", "ea app", "itch", "openttd", "chess", "solitaire", "xbox", "playnite", "retroarch", "dolphin", "fortnite", "osu!"]),
    (1, &["visual studio", "vs code", "code", "terminal", "powershell", "command prompt", "git", "docker", "python", "node.js", "java", "rust", "android studio", "intellij", "pycharm", "webstorm", "clion", "rider", "sublime", "notepad++", "postman", "wsl", "ubuntu", "debian", "studio 20", "cmake", "zed", "cursor", "neovim", "vim", "arduino", "unity hub", "unreal", "godot", "roblox studio", "theme maker"]),
    (2, &["discord", "slack", "teams", "zoom", "skype", "telegram", "signal", "whatsapp", "messenger", "isender", "element", "mumble", "teamspeak", "instagram", "tiktok", "facebook", "threads", "reddit", "contacts", "phone link"]),
    (6, &["photoshop", "illustrator", "indesign", "lightroom", "premiere", "after effects", "blender", "krita", "gimp", "inkscape", "paint", "figma", "davinci", "resolve", "obs", "audacity", "fl studio", "ableton", "cubase", "reaper", "kdenlive", "shotcut", "handbrake", "affinity", "canva", "clip studio", "simple design", "simple cut", "camera", "photos", "blackmagic", "capcut", "recorder", "voice recorder", "sketchbook", "cinema 4d", "zbrush", "substance"]),
    (4, &["spotify", "music", "vlc", "netflix", "youtube", "twitch", "plex", "media player", "movies", "itunes", "deezer", "tidal", "foobar", "winamp", "mpv", "disney", "prime video", "hulu", "simple player", "video", "podcast"]),
    (8, &["chrome", "firefox", "edge", "brave", "opera", "vivaldi", "wayfarer", "tor browser", "arc", "zen browser", "safari", "browser", "warp", "qbittorrent", "filezilla", "vpn"]),
    (3, &["word", "excel", "powerpoint", "outlook", "onenote", "office", "libreoffice", "notion", "obsidian", "todoist", "calendar", "reminders", "notes", "mail", "thunderbird", "evernote", "trello", "asana", "acrobat", "pdf", "quicken", "ynab", "calculator", "clock", "text editor", "notepad", "claude", "chatgpt", "copilot", "sheets", "docs", "drive", "dropbox", "onedrive", "shortcuts", "tips"]),
    (7, &["news", "weather", "maps", "reader", "kindle", "books", "calibre", "wikipedia", "dictionary", "stocks", "help", "documentation"]),
    (0, &["settings", "control panel", "task manager", "monitor", "disk", "cleaner", "7-zip", "winrar", "archive", "password", "backup", "character map", "snipping", "screenshot", "magnifier", "narrator", "registry", "device", "driver", "uninstall", "updater", "store", "finder", "explorer"]),
];
/// The kind of an app, by what it is called and where it lies.
pub fn kind(name: &str, path: &str) -> usize {
    let (n, p) = (name.to_lowercase(), path.to_lowercase().replace('/', "\\"));
    if ["\\steamapps\\", "\\epic games\\", "\\xboxgames\\", "\\riot games\\", "\\gog galaxy\\games\\", "steam://"].iter().any(|g| p.contains(g)) { return 5 }
    let word = |w: &str| n.match_indices(w).any(|(i, _)| n[..i].chars().last().is_none_or(|c| !c.is_alphanumeric()) && (w.len() > 4 || n[i + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric())));
    // the longest word that fits knows best: "Roblox Studio" is not a game
    WORDS.iter().flat_map(|(k, l)| l.iter().filter(|w| word(w)).map(move |w| (w.len(), *k))).max_by_key(|x| x.0).map_or(0, |x| x.1)
}

static USED: Mutex<Option<BTreeMap<String, u32>>> = Mutex::new(None);
fn file() -> std::path::PathBuf { crate::config::dir().join("used.json") }
fn with<T>(f: impl FnOnce(&mut BTreeMap<String, u32>) -> T) -> T { let mut g = USED.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(|| std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())) }
/// An app was opened. It is only counted here, on this PC.
pub fn opened(key: &str) {
    let b = with(|m| {
        *m.entry(key.into()).or_default() += 10;
        // what was a habit once fades
        if m.values().any(|v| *v > 1000) { for v in m.values_mut() { *v = *v * 3 / 4 } m.retain(|_, v| *v > 2) }
        serde_json::to_vec(m)
    });
    if let Ok(b) = b { let _ = std::fs::write(file(), b); }
}
pub fn most(n: usize) -> Vec<String> { with(|m| { let mut l: Vec<(&String, &u32)> = m.iter().collect(); l.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0))); l.into_iter().take(n).map(|x| x.0.clone()).collect() }) }
/// For pictures.
pub fn pretend(l: &[&str]) { with(|m| for (i, k) in l.iter().enumerate() { m.insert(k.to_string(), 900 - i as u32); }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apps_have_their_sort() {
        let k = |n: &str| KINDS[kind(n, "")];
        for (n, w) in [("Visual Studio Code", "Developer Tools"), ("Roblox Studio", "Developer Tools"), ("Roblox Player", "Games"), ("Discord", "Social"), ("Steam", "Games"), ("Simple Cut Professional", "Creativity"), ("Google Chrome", "Internet"), ("Microsoft Edge", "Internet"), ("Spotify", "Entertainment"), ("Calculator", "Productivity & Finance"), ("System Settings", "Utilities"), ("Whatever This Is", "Utilities"), ("Kindle", "Information & Reading"), ("Blackmagic RAW Player", "Creativity"), ("Media Player", "Entertainment")] { assert_eq!(k(n), w, "{n}") }
        assert_eq!(KINDS[kind("Portal 2", "D:\\SteamLibrary\\steamapps\\common\\Portal 2\\portal2.exe")], "Games");
    }
}
