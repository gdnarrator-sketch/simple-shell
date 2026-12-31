//! What the App Store has: the apps made for SimpleOS, and free ones for Windows that come through Microsoft's own
//! package manager, which checks every file it loads. Every id here was looked up in its catalogue.
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shelf { Create, Work, Play, Develop, Tools }
/// What SimpleOS has itself for the same thing as an app for Windows.
pub fn own_for(i: &Item) -> Vec<Item> {
    let k: &[&str] = match i.name {
        "Blender" | "Inkscape" | "Krita" | "GIMP" | "Paint.NET" => &["design", "paint", "photos"],
        "Audacity" | "MuseScore" => &["voice", "music", "cut"],
        "OBS Studio" | "HandBrake" | "Shotcut" | "Kdenlive" => &["cut", "video", "camera"],
        "darktable" => &["photos", "design", "paint"],
        "VLC" | "Spotify" | "foobar2000" | "mpv" => &["video", "music", "cut"],
        "Thunderbird" => &["mail", "calendar", "contacts"],
        "LibreOffice" | "Obsidian" | "Notion" | "Joplin" => &["notes", "text", "reminders"],
        "Signal" | "Discord" | "Telegram" | "WhatsApp" | "Element" => &["isender", "mail", "drop"],
        _ => match i.shelf { Shelf::Create => &["design", "cut", "paint"], Shelf::Work => &["notes", "calendar", "shortcuts"], Shelf::Play => &["games", "video", "music"], Shelf::Develop => &["terminal", "text", "maker"], Shelf::Tools => &["drop", "space", "passwords"] },
    };
    k.iter().filter_map(|k| ALL.iter().find(|i| matches!(i.from, From::Ours(x) | From::Extra(x) if x == *k)).copied()).collect()
}
pub const SHELVES: [(Shelf, &str, &str, &str); 5] = [
    (Shelf::Create, "Create", "paintbrush", "Pictures, films, music and things that don't exist yet"),
    (Shelf::Work, "Work", "send", "Writing, planning, and talking to each other"),
    (Shelf::Play, "Play", "rocket", "Games, films and music"),
    (Shelf::Develop, "Develop", "wrench", "For those who make software"),
    (Shelf::Tools, "Utilities", "settings-2", "Small helpers that you soon can't be without"),
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From {
    /// One of ours, always there
    Ours(&'static str),
    /// One of ours that is only there when somebody wants it
    Extra(&'static str),
    Win(&'static str),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Item { pub from: From, pub name: &'static str, pub by: &'static str, pub what: &'static str, pub about: &'static str, pub shelf: Shelf, pub hue: u32 }
const fn w(id: &'static str, name: &'static str, by: &'static str, what: &'static str, shelf: Shelf, hue: u32) -> Item { Item { from: From::Win(id), name, by, what, about: "", shelf, hue } }
const fn o(key: &'static str, name: &'static str, what: &'static str, about: &'static str, shelf: Shelf, hue: u32) -> Item { Item { from: From::Ours(key), name, by: "SimpleOS", what, about, shelf, hue } }
use Shelf::*;
pub const ALL: &[Item] = &[
    Item { from: From::Extra("cut"), name: "Simple Cut Professional", by: "SimpleOS", what: "Films, cut by hand or with a word", about: "Cut films with a timeline that keeps itself tidy, twelve transitions, color wheels, titles made of glass, and a helper that takes out pauses, cuts to the beat and balances colors when you ask it to. It works on this PC and sends nothing anywhere. Choose the layout that feels like home, and export as MP4, HEVC, or raw.", shelf: Create, hue: 0xff4f7a },
    Item { from: From::Extra("design"), name: "Simple Design", by: "SimpleOS", what: "Shapes, drawings and glass, together", about: "Design screens, posters and logos on endless pages. Shapes, a pen, words, pictures, and Liquid Glass with refraction, depth and light you can set yourself. Work on it with as many people as you like: everybody sees every change as it happens. Export as PNG, JPEG or SVG.", shelf: Create, hue: 0x8a5cff },
    o("paint", "Simple Paint", "Paint, and make it move", "Brushes, layers, and frames that become a small film.", Create, 0xff9f0a),
    o("photos", "Photos", "Every picture, by day", "Look through your pictures, turn them, cut them and give them better light.", Create, 0x32ade6),
    o("voice", "Recorder", "Voice notes", "Records what you say, and cuts off what you don't need.", Create, 0xff453a),
    o("notes", "Notes", "Quick thoughts", "Notes that are there as soon as you need them.", Work, 0xffcc00),
    o("reminders", "Reminders", "What is still to do", "Lists that tell you when it is time.", Work, 0x0a84ff),
    o("calendar", "Calendar", "Your days", "Everything that is planned, by day, week and month.", Work, 0xff3b30),
    o("mail", "Mail", "Letters without a middleman", "Your mail comes straight from your provider.", Work, 0x0a84ff),
    o("text", "Text Editor", "Plain text and code", "Opens every kind of text, with colors for code.", Develop, 0x8e8e93),
    o("isender", "iSender", "Messages only you can read", "Chats, calls and communities. Locked so well that not even we can look in.", Work, 0x14b89a),
    o("press", "News", "What is going on", "News from many places, without following you around.", Work, 0xff375f),
    o("games", "Games", "Small ones for in between", "Merging, mines and more. No ads, no coins.", Play, 0x5e5ce6),
    o("music", "Music", "The songs on your PC", "Plays your own music, with words and covers.", Play, 0xfa2d55),
    o("video", "Simple Player", "Every video on your PC", "All your videos in one place. It goes on where you stopped, and brings in new ones from a link.", Play, 0x5b5bf0),
    o("maker", "Theme Maker", "Looks of your own", "Change every color, glass and corner of SimpleOS, and share it.", Develop, 0xbf5af2),
    o("terminal", "Terminal", "For those who type", "PowerShell and everything else that lives behind a prompt.", Develop, 0x30343c),
    o("space", "Disk Map", "What fills your disk", "Shows every folder by its size, and cleans up.", Tools, 0xff9f0a),
    o("drop", "Simple Drop", "Files to a PC or phone nearby", "Hand over files and folders to a PC in the same network, or to your phone with a code for its camera. Locked between PCs, and nothing is taken in before somebody says yes.", Tools, 0x1f8df5),
    o("shortcuts", "Shortcuts", "Many steps, one click", "Open an app, start a Focus and set the volume, all at once: by a click, a key, or at a time.", Work, 0x5e5ce6),
    o("weather", "Weather", "Today, and the days after", "Hour by hour and ten days ahead, without an account.", Tools, 0x2f8ef0),
    o("maps", "Maps", "Where things are", "Finds places and ways, drawn in the colors of your look.", Tools, 0x34c759),
    o("reader", "Reader", "PDFs, books and comics", "Remembers your page, and marks what matters.", Work, 0xff7a3c),
    o("contacts", "Contacts", "Everybody you know", "Names, numbers and birthdays, on this PC only.", Work, 0x9a8f80),
    o("camera", "Camera", "Pictures and films of you", "Takes photos and films with your PC's camera.", Create, 0x7d8594),
    o("clock", "Clock", "Alarms, timers, the world", "Alarms, several timers at once and a stopwatch with laps.", Tools, 0xff5a52),
    o("calc", "Calculator", "Sums, units and more", "From a quick sum to a scientific one.", Tools, 0xff8a3c),
    o("passwords", "Passwords", "Behind one lock", "Keeps your passwords and codes on this PC, locked.", Tools, 0x8e8e93),
    w("BlenderFoundation.Blender", "Blender", "Blender Foundation", "3D worlds, from shapes to films", Create, 0xe87d0d),
    w("GIMP.GIMP.3", "GIMP", "The GIMP Team", "Edits photos down to the last pixel", Create, 0x6b5b4b),
    w("KDE.Krita", "Krita", "Krita Foundation", "Painting for artists", Create, 0xd05ce3),
    w("Inkscape.Inkscape", "Inkscape", "Inkscape", "Drawings that stay sharp at any size", Create, 0x3b3f46),
    w("Audacity.Audacity", "Audacity", "Muse Group", "Records and cuts sound", Create, 0x2b50d8),
    w("OBSProject.OBSStudio", "OBS Studio", "OBS Project", "Streams and records your screen", Create, 0x32363f),
    w("HandBrake.HandBrake", "HandBrake", "HandBrake Team", "Turns films into other formats", Create, 0xc9352b),
    w("Musescore.Musescore", "MuseScore", "MuseScore", "Writes sheet music, and plays it", Create, 0x1d6fe0),
    w("darktable.darktable", "darktable", "darktable", "A darkroom for raw photos", Create, 0x4a4a4a),
    w("FreeCAD.FreeCAD", "FreeCAD", "FreeCAD", "Parts for the real world", Create, 0xc8372d),
    w("dotPDN.PaintDotNet", "Paint.NET", "dotPDN", "Quick and friendly picture editing", Create, 0x2d7dd2),
    w("TheDocumentFoundation.LibreOffice", "LibreOffice", "The Document Foundation", "Letters, tables and slides", Work, 0x18a303),
    w("Mozilla.Thunderbird", "Thunderbird", "Mozilla", "Mail, calendars and contacts", Work, 0x1f6ed4),
    w("Obsidian.Obsidian", "Obsidian", "Obsidian", "Notes that know each other", Work, 0x7c3aed),
    w("Notion.Notion", "Notion", "Notion Labs", "Notes and plans for teams", Work, 0x37352f),
    w("Zoom.Zoom", "Zoom", "Zoom", "Meetings with video", Work, 0x2d8cff),
    w("SlackTechnologies.Slack", "Slack", "Slack", "Chat for work", Work, 0x611f69),
    w("Discord.Discord", "Discord", "Discord", "Voice and chat for groups", Work, 0x5865f2),
    w("Telegram.TelegramDesktop", "Telegram", "Telegram", "Fast messages", Work, 0x2aabee),
    w("OpenWhisperSystems.Signal", "Signal", "Signal Foundation", "Private messages", Work, 0x3a76f0),
    w("SumatraPDF.SumatraPDF", "Sumatra PDF", "Krzysztof Kowalczyk", "Opens documents in no time", Work, 0xf2b200),
    w("Joplin.Joplin", "Joplin", "Joplin", "Notes and lists on all your devices", Work, 0x1071d3),
    w("Mozilla.Firefox", "Firefox", "Mozilla", "The web, on your side", Work, 0xff7139),
    w("Anki.Anki", "Anki", "Anki", "Cards that make things stay in your head", Work, 0x2f67ba),
    w("calibre.calibre", "calibre", "Kovid Goyal", "A library for your e-books", Work, 0x8a6d3b),
    w("Valve.Steam", "Steam", "Valve", "The largest shop for PC games", Play, 0x1b2838),
    w("EpicGames.EpicGamesLauncher", "Epic Games", "Epic Games", "A free game every week", Play, 0x2f2d2e),
    w("GOG.Galaxy", "GOG Galaxy", "GOG", "Games that are really yours", Play, 0x86328a),
    w("Roblox.Roblox", "Roblox", "Roblox", "Worlds made by players", Play, 0x393b3d),
    w("VideoLAN.VLC", "VLC", "VideoLAN", "Plays every film there is", Play, 0xff8800),
    w("Spotify.Spotify", "Spotify", "Spotify", "Music and podcasts", Play, 0x1db954),
    w("SuperTuxKart.SuperTuxKart", "SuperTuxKart", "SuperTuxKart Team", "Races with karts, free for all", Play, 0x2a78c8),
    w("SuperTux.SuperTux", "SuperTux", "SuperTux Team", "Run and jump through the ice", Play, 0x4ab5e8),
    w("OpenTTD.OpenTTD", "OpenTTD", "OpenTTD Team", "Build railways and roads", Play, 0x6f8f3f),
    w("WildfireGames.0AD", "0 A.D.", "Wildfire Games", "Ancient peoples at war", Play, 0x8a5a2b),
    w("ScummVM.ScummVM", "ScummVM", "ScummVM Team", "Plays old adventures again", Play, 0x3f7f2f),
    w("Libretro.RetroArch", "RetroArch", "Libretro", "Old consoles in one place", Play, 0x2b2b2b),
    w("PrismLauncher.PrismLauncher", "Prism Launcher", "Prism Launcher", "Keeps your Minecraft worlds in order", Play, 0x5b7fde),
    w("Stellarium.Stellarium", "Stellarium", "Stellarium", "The night sky over your house", Play, 0x203a6b),
    w("Plex.Plex", "Plex", "Plex", "Your films on every screen", Play, 0xe5a00d),
    w("PeterPawlowski.foobar2000", "foobar2000", "Peter Pawlowski", "Plays music, and nothing else", Play, 0x555a60),
    w("Microsoft.VisualStudioCode", "Visual Studio Code", "Microsoft", "Edits code in every language", Develop, 0x0078d4),
    w("ZedIndustries.Zed", "Zed", "Zed Industries", "A very fast editor", Develop, 0x1f4fd8),
    w("Git.Git", "Git", "The Git Project", "Remembers every version", Develop, 0xf05133),
    w("GitHub.GitHubDesktop", "GitHub Desktop", "GitHub", "Git without typing", Develop, 0x6e40c9),
    w("OpenJS.NodeJS.LTS", "Node.js", "OpenJS Foundation", "JavaScript outside of the browser", Develop, 0x5fa04e),
    w("Python.Python.3.13", "Python", "Python Software Foundation", "The language for nearly everything", Develop, 0x3776ab),
    w("Rustlang.Rustup", "Rust", "Rust Foundation", "What SimpleOS is made with", Develop, 0xb7410e),
    w("GoLang.Go", "Go", "Google", "Simple and quick", Develop, 0x00add8),
    w("GodotEngine.GodotEngine", "Godot", "Godot Foundation", "Make your own games", Develop, 0x478cbf),
    w("Google.AndroidStudio", "Android Studio", "Google", "Apps for Android", Develop, 0x3ddc84),
    w("JetBrains.Toolbox", "JetBrains Toolbox", "JetBrains", "IntelliJ, PyCharm and the others", Develop, 0xd6337c),
    w("Docker.DockerDesktop", "Docker Desktop", "Docker", "Software in boxes", Develop, 0x1d63ed),
    w("Notepad++.Notepad++", "Notepad++", "Don Ho", "Small, and knows many languages", Develop, 0x7fbf3f),
    w("WinMerge.WinMerge", "WinMerge", "WinMerge", "Shows what is different", Develop, 0xe0a800),
    w("WinSCP.WinSCP", "WinSCP", "Martin Prikryl", "Files on other servers", Develop, 0x2f8f4f),
    w("Kitware.CMake", "CMake", "Kitware", "Builds C and C++", Develop, 0x064f8c),
    w("7zip.7zip", "7-Zip", "Igor Pavlov", "Packs files very small", Tools, 0x3a3a3a),
    w("voidtools.Everything", "Everything", "voidtools", "Finds any file at once", Tools, 0xff7f27),
    w("ShareX.ShareX", "ShareX", "ShareX Team", "Pictures of your screen, and more", Tools, 0x2f8fd0),
    w("Microsoft.PowerToys", "PowerToys", "Microsoft", "Small extras for Windows", Tools, 0x4a7fd8),
    w("WinDirStat.WinDirStat", "WinDirStat", "WinDirStat Team", "Where the space went", Tools, 0x5fa85f),
    w("KeePassXCTeam.KeePassXC", "KeePassXC", "KeePassXC Team", "Passwords in one locked file", Tools, 0x4d8f3f),
    w("Bitwarden.Bitwarden", "Bitwarden", "Bitwarden", "Passwords on all your devices", Tools, 0x175ddc),
    w("LocalSend.LocalSend", "LocalSend", "Tien Do Nam", "Sends files to phones nearby", Tools, 0x009688),
    w("qBittorrent.qBittorrent", "qBittorrent", "The qBittorrent Project", "Loads torrents", Tools, 0x2f67ba),
    w("Transmission.Transmission", "Transmission", "Transmission Project", "Torrents, kept simple", Tools, 0xb0302b),
    w("REALiX.HWiNFO", "HWiNFO", "REALiX", "Everything about your PC's parts", Tools, 0x1f7fbf),
    w("Rufus.Rufus", "Rufus", "Pete Batard", "Makes sticks that start a PC", Tools, 0x6a7a8a),
    w("Balena.Etcher", "balenaEtcher", "Balena", "Writes images to sticks and cards", Tools, 0x2297de),
    w("File-New-Project.EarTrumpet", "EarTrumpet", "File-New-Project", "A volume for each app", Tools, 0xc0392b),
    w("AutoHotkey.AutoHotkey", "AutoHotkey", "AutoHotkey", "Keys that do what you want", Tools, 0x5a8f3f),
    w("flux.flux", "f.lux", "f.lux Software", "A warmer screen in the evening", Tools, 0xf0803c),
];
pub fn find(q: &str) -> Vec<Item> {
    let q = q.trim().to_lowercase();
    let mut l: Vec<(u8, Item)> = ALL.iter().filter_map(|i| { let n = i.name.to_lowercase(); let s = if n.starts_with(&q) { 0 } else if n.contains(&q) { 1 } else if i.by.to_lowercase().contains(&q) || i.what.to_lowercase().contains(&q) { 2 } else { return None }; Some((s, *i)) }).collect();
    l.sort_by_key(|x| x.0);
    l.into_iter().map(|x| x.1).collect()
}
/// An id as the catalogue has them. Nothing else is handed to another program.
pub fn good(id: &str) -> bool { id.len() < 120 && id.contains('.') && !id.starts_with(['-', '.']) && id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c)) }
/// Reads a table winget printed: for each id that is asked about, what stands after it. The headings are in the
/// language of the PC, so only the ids are looked for.
pub fn table<'a>(text: &str, ids: impl Iterator<Item = &'a str>) -> HashMap<String, Vec<String>> {
    let want: HashMap<String, &str> = ids.map(|i| (i.to_lowercase(), i)).collect();
    let mut o = HashMap::new();
    for l in text.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if let Some((k, i)) = w.iter().enumerate().find_map(|(k, x)| want.get(&x.to_lowercase()).map(|i| (k, *i))) { o.insert(i.to_string(), w[k + 1..].iter().map(|s| s.to_string()).collect()); }
    }
    o
}
/// What `winget show` says about an app: each line "name: value", and the lines that belong to a longer one.
pub fn facts(text: &str) -> HashMap<String, String> {
    let mut o: HashMap<String, String> = HashMap::new();
    let mut last = String::new();
    for l in text.lines() {
        if l.starts_with([' ', '\t']) && !last.is_empty() {
            // inside the part about the installer every line stands for itself
            if let Some((k, v)) = l.trim().split_once(": ").filter(|_| last == "installer") { o.insert(k.to_lowercase(), v.trim().into()); } else { let e = o.entry(last.clone()).or_default(); if !e.is_empty() { e.push('\n') } e.push_str(l.trim()) }
            continue
        }
        if let Some((k, v)) = l.split_once(':') { if k.len() < 40 { last = k.trim().to_lowercase(); o.insert(last.clone(), v.trim().into()); } }
    }
    o
}
/// What a search found that isn't on our shelves: name and id.
pub fn others(text: &str) -> Vec<(String, String)> {
    let mut o = vec![];
    let mut on = false;
    for l in text.lines() {
        // the line under the headings
        if l.trim().len() > 20 && l.trim().chars().all(|c| c == '-') { on = true; continue }
        if !on { continue }
        let Some(id) = l.split_whitespace().find(|w| good(w) && w.chars().any(|c| c.is_ascii_alphabetic()) && l.find(*w).is_some_and(|i| i > 3)) else { continue };
        let name = l[..l.find(id).unwrap()].trim().trim_end_matches('…').to_string();
        if !name.is_empty() && !ALL.iter().any(|i| matches!(i.from, From::Win(k) if k == id)) && !o.iter().any(|x: &(String, String)| x.1 == id) { o.push((name, id.to_string())) }
        if o.len() >= 30 { break }
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_item_is_in_order() {
        let mut seen = std::collections::HashSet::new();
        for i in ALL {
            assert!(seen.insert(i.name) && i.what.len() < 50, "{}", i.name);
            match i.from { From::Win(id) => assert!(good(id), "{id}"), From::Ours(k) | From::Extra(k) => assert!(crate::sys::APPS.iter().any(|a| a.0 == k) || k == "maker", "{k}") }
        }
        assert!(!good("--id.x") && !good("a b.c") && !good("x.y&calc") && !good("plain"));
        assert_eq!(find("vl")[0].name, "VLC")
    }
    #[test]
    fn facts_about_an_app() {
        let f = facts("Found VLC media player [VideoLAN.VLC]\nVersion: 3.0.21\nPublisher: VideoLAN\nHomepage: https://www.videolan.org/vlc/\nDescription:\n  VLC is a player.\n  It plays most files.\nLicense: GPL-2.0\nInstaller:\n  Installer Type: nullsoft\n  Installer Url: https://get.videolan.org/x.exe\n");
        assert_eq!((f["version"].as_str(), f["homepage"].as_str(), f["description"].as_str(), f["installer type"].as_str()), ("3.0.21", "https://www.videolan.org/vlc/", "VLC is a player.\nIt plays most files.", "nullsoft"))
    }
    #[test]
    fn tables_in_any_language() {
        let t = "Name            ID                 Version   Verfügbar Quelle\n-----------------------------------------------------------\nVLC media player VideoLAN.VLC      3.0.20    3.0.21    winget\nMozilla Firefox (x64 de) Mozilla.Firefox 133.0 134.0 winget\nSomething       Some.Thing         1.0                 winget\n";
        let m = table(t, ["VideoLAN.VLC", "Mozilla.Firefox", "Valve.Steam"].into_iter());
        assert_eq!((m.len(), m["VideoLAN.VLC"][1].as_str(), m["Mozilla.Firefox"][0].as_str()), (2, "3.0.21", "133.0"));
        assert_eq!(others(t), [("Something".to_string(), "Some.Thing".to_string())])
    }
}
