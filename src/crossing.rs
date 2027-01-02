//! Apps for the Mac on this PC: what one needs, how it should run, and its start. The work itself is done by the layer
//! in the folder `ferry`, in a process of its own.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The keys of a Mac, as they can lie on the keys of a PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MacKey { Command, Option, Control, Fn }
use MacKey::*;
impl MacKey {
    pub fn name(self) -> &'static str { match self { Command => "Command", Option => "Option", Control => "Control", Fn => "Function" } }
    pub fn sign(self) -> &'static str { match self { Command => "⌘", Option => "⌥", Control => "⌃", Fn => "fn" } }
    fn word(self) -> &'static str { match self { Command => "cmd", Option => "opt", Control => "ctl", Fn => "fn" } }
    pub fn next(self) -> MacKey { match self { Command => Option, Option => Control, Control => Fn, Fn => Command } }
}
/// Ctrl, Alt, the Windows key, and the right Ctrl or Menu key where there is one.
pub type Lay = [MacKey; 4];
pub const LAYS: [(&str, Lay); 3] = [
    // every keyboard has the first three, so nothing that matters may lie on the fourth
    ("Like Windows", [Command, Option, Control, Fn]),
    ("Like a Mac", [Control, Command, Option, Fn]),
    ("Win key is fn", [Control, Option, Fn, Command]),
];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Way {
    pub keys: Lay,
    /// 0 as SimpleOS looks, 1 light, 2 dark
    pub look: u8,
    /// Goes on when its last window is closed, as on a Mac
    pub stay: bool,
    /// Opens without asking first
    pub quiet: bool,
}
impl Default for Way { fn default() -> Way { Way { keys: LAYS[0].1, look: 0, stay: false, quiet: false } } }
impl Way {
    pub fn lay(&self) -> std::option::Option<usize> { LAYS.iter().position(|l| l.1 == self.keys) }
    /// Without ⌘ nearly no shortcut works, and two keys for the same thing is one too few.
    pub fn whole(&self) -> bool { self.keys[..3].contains(&Command) || self.keys[3] == Command }
    /// Which key of the PC is that one of the Mac?
    pub fn on(&self, k: MacKey) -> std::option::Option<&'static str> { self.keys.iter().position(|x| *x == k).map(|i| ["Ctrl", "Alt", "Win", "right Ctrl"][i]) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Chance { Good, Some, Poor, #[default] No }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Look { pub chance: Chance, pub why: String, pub asks: usize, pub have: usize, pub lacks: Vec<String> }
/// What is asked before such an app opens.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct MacRun { pub path: String, pub name: String, pub way: Way, pub look: Look,
    /// Where its makers have it for Windows, if that is known
    pub win: String }

// ---- what is remembered
fn book() -> PathBuf { crate::config::dir().join("mac-apps.json") }
static WAYS: Mutex<std::option::Option<BTreeMap<String, Way>>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut BTreeMap<String, Way>) -> T) -> T { f(WAYS.lock().unwrap().get_or_insert_with(|| std::fs::read(book()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())) }
/// By its identifier, so that an app keeps its way when it is moved.
fn key(app: &str) -> String { let i = value(app, "CFBundleIdentifier"); if i.is_empty() { app.to_lowercase() } else { i } }
pub fn way(app: &str) -> Way { let k = key(app); with(|w| w.get(&k).cloned()).unwrap_or_else(|| Way { quiet: false, ..with(|w| w.get("").cloned()).unwrap_or_default() }) }
pub fn keep(app: &str, w: &Way) {
    let k = key(app);
    with(|m| { m.insert(k, w.clone()); m.insert(String::new(), w.clone()); if let Ok(t) = serde_json::to_vec_pretty(m) { let _ = std::fs::write(book(), t); } })
}

/// Whether it says of itself that it is a game.
pub fn game(app: &str) -> bool { value(app, "LSApplicationCategoryType").contains("games") || value(app, "CFBundleIdentifier").to_ascii_lowercase().starts_with("com.roblox.") }

// ---- the same for Windows
/// Apps whose makers have one for Windows too, by how their identifier begins, and the makers' own page for it.
const BOTH: [(&str, &str); 28] = [
    ("com.roblox.", "https://www.roblox.com/download"), ("com.google.Chrome", "https://www.google.com/chrome/"), ("org.mozilla.firefox", "https://www.mozilla.org/firefox/"), ("com.brave.Browser", "https://brave.com/download/"),
    ("com.spotify.client", "https://www.spotify.com/download/windows/"), ("com.hnc.Discord", "https://discord.com/download"), ("com.microsoft.VSCode", "https://code.visualstudio.com/download"), ("org.videolan.vlc", "https://www.videolan.org/vlc/"),
    ("com.valvesoftware.steam", "https://store.steampowered.com/about/"), ("com.epicgames.EpicGamesLauncher", "https://store.epicgames.com/download"), ("com.mojang.minecraftlauncher", "https://www.minecraft.net/download"), ("us.zoom.xos", "https://zoom.us/download"),
    ("com.tinyspeck.slackmacgap", "https://slack.com/downloads/windows"), ("md.obsidian", "https://obsidian.md/download"), ("com.figma.Desktop", "https://www.figma.com/downloads/"), ("org.blenderfoundation.blender", "https://www.blender.org/download/"),
    ("com.obsproject.obs-studio", "https://obsproject.com/download"), ("org.audacityteam.audacity", "https://www.audacityteam.org/download/windows/"), ("org.inkscape.Inkscape", "https://inkscape.org/release/"), ("org.gimp.", "https://www.gimp.org/downloads/"),
    ("org.godotengine.godot", "https://godotengine.org/download/windows/"), ("org.love2d.love", "https://love2d.org/"), ("org.drdteam.gzdoom", "https://zdoom.org/downloads"), ("io.openrct2.", "https://openrct2.io/"),
    ("net.WerWolv.ImHex", "https://imhex.werwolv.net/"), ("com.github.liji32.sameboy", "https://sameboy.github.io/downloads/"), ("com.endrift.mgba-qt", "https://mgba.io/downloads.html"), ("com.nesbox.tic", "https://tic80.com/"),
];
fn both(id: &str) -> &'static str { BOTH.iter().find(|b| id.to_ascii_lowercase().starts_with(&b.0.to_ascii_lowercase())).map_or("", |b| b.1) }
pub fn for_windows(app: &str) -> String { both(&value(app, "CFBundleIdentifier")).into() }

// ---- what is inside
/// One word out of an app's Info.plist, in either of its two forms.
fn value(app: &str, k: &str) -> String {
    let Ok(b) = std::fs::read(Path::new(app).join("Contents").join("Info.plist")) else { return String::new() };
    if b.starts_with(b"bplist") { return binary(&b, k).unwrap_or_default() }
    let s = String::from_utf8_lossy(&b);
    roxmltree::Document::parse_with_options(&s, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()
        .and_then(|x| x.descendants().find(|n| n.has_tag_name("key") && n.text() == Some(k))?.next_sibling_element()?.text().map(|t| t.trim().to_string())).unwrap_or_default()
}
/// The same from the packed form: only texts on the first level.
fn binary(b: &[u8], k: &str) -> std::option::Option<String> {
    let be = |b: &[u8]| b.iter().fold(0usize, |v, x| v << 8 | *x as usize);
    let t = b.get(b.len().checked_sub(32)?..)?;
    let (os, rs, tab) = (t[6] as usize, t[7] as usize, be(&t[24..32]));
    let at = |i: usize| Some(be(b.get(tab.checked_add(i.checked_mul(os)?)?..)?.get(..os)?));
    let head = |p: usize| -> std::option::Option<(u8, usize, usize)> { let c = *b.get(p)?; let n = (c & 15) as usize; if n < 15 { return Some((c >> 4, n, p + 1)) } let w = 1usize << (b.get(p + 1)? & 3); Some((c >> 4, be(b.get(p + 2..p + 2 + w)?), p + 2 + w)) };
    let word = |i: usize| -> std::option::Option<String> { let (kind, n, p) = head(at(i)?)?; match kind { 5 => Some(String::from_utf8_lossy(b.get(p..p.checked_add(n)?)?).into()), 6 => Some(String::from_utf16_lossy(&b.get(p..p.checked_add(n.checked_mul(2)?)?)?.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())), _ => None } };
    let (kind, n, p) = head(at(be(&t[16..24]))?)?;
    if kind != 13 || rs == 0 || n > 4096 { return None }
    let r = |j: usize| Some(be(b.get(p + j * rs..)?.get(..rs)?));
    (0..n).find(|j| r(*j).and_then(word).as_deref() == Some(k)).and_then(|j| word(r(n + j)?))
}
pub fn program(app: &str) -> std::option::Option<PathBuf> {
    let d = Path::new(app).join("Contents").join("MacOS");
    let n = crate::images::safe(&value(app, "CFBundleExecutable"));
    Some(d.join(&n)).filter(|p| !n.is_empty() && p.is_file()).or_else(|| std::fs::read_dir(&d).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file()))
}
/// A single program for the Mac, for a terminal.
pub fn tool(p: &str) -> bool {
    use std::io::Read;
    let mut b = [0u8; 16];
    let q = Path::new(p);
    !matches!(q.extension().and_then(|e| e.to_str()), Some("dylib" | "o" | "a" | "class")) && std::fs::File::open(q).and_then(|mut f| f.read_exact(&mut b)).is_ok() && (b[..4] == [0xcf, 0xfa, 0xed, 0xfe] && b[12] == 2 || b[..4] == [0xca, 0xfe, 0xba, 0xbe] && b[7] < 8 && b[6] == 0 && b[7] > 0)
}
/// Puts together what the layer found out about a program.
pub fn judge(t: &str, app: &str) -> Look {
    let mut l = Look::default();
    let (mut intel, mut libs) = (false, vec![]);
    for line in t.lines() {
        if let Some(r) = line.strip_prefix("made for: ") { intel = r.contains("Intel") }
        else if let Some(r) = line.strip_prefix("needs ") { if !r.ends_with(" (if there)") { libs.push(r.to_string()) } }
        else if let Some(r) = line.strip_prefix("asks for ") { let n: Vec<usize> = r.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect(); if n.len() > 1 { l.asks = n[0]; l.have = n[1] } }
        else if let Some(r) = line.strip_prefix("missing ") { l.lacks.push(r.into()) }
    }
    let says = |c: Chance, s: &str, mut l: Look| { l.chance = c; l.why = s.into(); l };
    if t.is_empty() { return says(Chance::No, "Its program couldn't be read.", l) }
    if !intel { return says(Chance::No, "It's made only for Macs with Apple's own chips. SimpleOS can run what's made for Intel Macs.", l) }
    let needs = |n: &str| libs.iter().any(|x| x.contains(n));
    let along = |n: &str| Path::new(app).join("Contents").join("Frameworks").join(n).exists();
    let swiftui = t.lines().any(|l| l.starts_with("has ") && l.contains("SwiftUI"));
    if needs("SwiftData") || needs("RealityKit") { return says(Chance::No, "It needs parts of macOS that SimpleOS doesn't have yet.", l) }
    let share = if l.asks == 0 { 0. } else { l.have as f32 / l.asks as f32 };
    if swiftui { return if share >= 0.97 { says(Chance::Some, "It's made with SwiftUI. SimpleOS has a SwiftUI of its own, which knows most of it. It may open, and some parts may look or work differently.", l) } else { let s = format!("{} of the {} things it asks for are here.", l.have, l.asks); says(Chance::Poor, &format!("It's made with SwiftUI, and some of what it uses isn't here yet. {s}"), l) } }
    if needs("Metal") && share >= 0.97 { return says(Chance::Some, "It draws with Metal, which SimpleOS translates for your graphics card. It may open, and some things may look wrong.", l) }
    if share >= 1. { return says(Chance::Good, "Everything it asks for is here.", l) }
    let s = format!("{} of the {} things it asks for are here.", l.have, l.asks);
    if share >= 0.96 { says(Chance::Some, &format!("{s} It may open, and some parts may not work."), l) } else { says(Chance::Poor, &format!("{s} It probably won't work."), l) }
}
/// Asks the layer about an app, in a process of its own, so that a damaged file harms nobody.
#[cfg(windows)]
pub fn look(app: &str) -> Look {
    use std::os::windows::process::CommandExt;
    let p = if Path::new(app).is_dir() { program(app) } else { Some(app.into()) };
    let Some(p) = p else { return Look { why: "There is no program in it.".into(), ..Default::default() } };
    let Ok(me) = std::env::current_exe() else { return Look::default() };
    let o = std::process::Command::new(me).arg("--ferry-look").arg(p).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).output();
    judge(&o.map_or(String::new(), |o| String::from_utf8_lossy(&o.stdout).into_owned()), app)
}
/// Starts it the way it was asked for.
#[cfg(windows)]
pub fn start(r: &MacRun, dark: bool, accent: u32, bar: bool) -> bool {
    use std::os::windows::process::CommandExt;
    let single = !Path::new(&r.path).is_dir();
    let p = if single { Some(PathBuf::from(&r.path)) } else { program(&r.path) };
    let (Some(p), Ok(me)) = (p, std::env::current_exe()) else { return false };
    let keys = r.way.keys.iter().map(|k| k.word()).collect::<Vec<_>>().join(",");
    let mut c;
    if single {
        // a program for a terminal gets one, which stays until a key is pressed
        c = std::process::Command::new("cmd.exe");
        c.raw_arg(format!("/d /c \"start \"\" /b /wait \"{}\" --ferry \"{}\" & echo. & pause\"", me.display(), p.display())).creation_flags(0x10);
    } else { c = std::process::Command::new(me); c.arg("--ferry").arg(&p); }
    let dark = match r.way.look { 1 => false, 2 => true, _ => dark };
    c.env("FERRY_KEYS", keys).env("FERRY_DARK", if dark { "1" } else { "0" }).env("FERRY_ACCENT", format!("{accent:06x}"));
    if bar { c.env("FERRY_BAR", "1"); }
    if !single { c.env("FERRY_APP", &r.path); }
    if r.way.stay { c.env("FERRY_STAY", "1"); }
    if let Some(d) = Path::new(&r.path).parent() { c.current_dir(d); }
    c.spawn().is_ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_every_keyboard_has() {
        // Command and Control have to lie on keys that small keyboards have as well
        let w = Way::default();
        assert!(w.keys[..3].contains(&Command) && w.keys[..3].contains(&Control) && w.keys[..3].contains(&Option));
        assert_eq!((w.on(Command), w.on(Control)), (Some("Ctrl"), Some("Win")));
        for (_, l) in LAYS { let w = Way { keys: l, ..Default::default() }; assert!(w.whole()) }
        assert_eq!(LAYS.iter().map(|l| l.1).collect::<std::collections::BTreeSet<_>>().len(), 3)
    }
    #[test]
    fn what_it_says_about_an_app() {
        let j = |t: &str| judge(t, "/nowhere.app").chance;
        assert_eq!(j("made for: Macs with Apple's chips\n"), Chance::No);
        assert_eq!(j("made for: Intel Macs, Macs with Apple's chips\nneeds /usr/lib/libSystem.B.dylib\nasks for 133 things, 133 are there\n"), Chance::Good);
        assert_eq!(j("made for: Intel Macs\nasks for 100 things, 98 are there\nmissing _a\nmissing _b\n"), Chance::Some);
        assert_eq!(j("made for: Intel Macs\nasks for 100 things, 50 are there\n"), Chance::Poor);
        assert_eq!(j("made for: Intel Macs\nneeds /System/Library/Frameworks/Metal.framework/Versions/A/Metal\nasks for 10 things, 10 are there\n"), Chance::Some);
        assert_eq!(j(""), Chance::No);
    }
}
/// While the sheet with the keys is open: which of the PC's keys are held, one bit each in the order of `Lay`.
pub static TRY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static HELD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
