//! What fills the disk, by kind, for Settings > General > Storage; and what has been in the Trash for long.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Kinds in the order of the page: name, and its color in the bar.
pub const ALL: &[(&str, u32)] = &[("Applications", 0xef4a45), ("Developer", 0xf6c344), ("Documents", 0xf19a37), ("Games", 0xa357d7), ("Simple Drive", 0x3c9bff), ("Mail", 0x2f7bff), ("iSender", 0x5fc163), ("Movies", 0x6f56e8), ("Music", 0xfa4d6a), ("Photos", 0x31b5a9), ("Trash", 0x9a9a9f), ("Windows", 0x929295), ("System Data", 0x7c7c7f)];

/// Which folders count as what, on this PC.
fn places() -> Vec<(&'static str, Vec<PathBuf>)> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let home = var("USERPROFILE").or_else(|| var("HOME")).unwrap_or_default();
    let (local, roam) = (var("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local")), var("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming")));
    let (p, p86) = (var("ProgramFiles"), var("ProgramFiles(x86)"));
    let win = var("SystemRoot");
    let h = |l: &[&str]| l.iter().map(|n| home.join(n)).collect::<Vec<_>>();
    let mut games = vec![];
    for b in p.iter().chain(&p86) { for g in ["Steam/steamapps", "Epic Games", "GOG Galaxy/Games", "Riot Games", "Ubisoft/Ubisoft Game Launcher/games"] { games.push(b.join(g)) } }
    if let Some(d) = win.as_ref().and_then(|w| w.parent()) { for g in ["XboxGames", "Riot Games", "SteamLibrary/steamapps", "Games"] { games.push(d.join(g)) } }
    let mut dev = h(&[".cargo", ".rustup", ".gradle", ".m2", ".nuget", ".android", ".vscode", ".npm", ".docker", ".pyenv", "source", "go"]);
    dev.extend(["Android", "npm-cache", "pip", "Docker", "Yarn", "pnpm", "JetBrains", "Programs/Python", "Programs/Microsoft VS Code"].iter().map(|n| local.join(n)));
    for b in p.iter().chain(&p86) { for g in ["Microsoft Visual Studio", "Windows Kits", "dotnet", "nodejs", "Git", "Android", "JetBrains", "Microsoft SDKs"] { dev.push(b.join(g)) } }
    let own = crate::config::dir();
    let mut apps: Vec<PathBuf> = p.into_iter().chain(p86).collect();
    apps.extend([local.join("Programs"), roam.join("npm"), local.join("Discord"), local.join("Roblox")]);
    if win.is_none() { apps.extend(["/usr/share", "/opt", "/Applications"].map(PathBuf::from)) }
    vec![("Applications", apps), ("Developer", dev), ("Documents", h(&["Documents", "Desktop", "Downloads"])), ("Games", games), ("Simple Drive", vec![]), ("Mail", vec![own.join("mail")]), ("iSender", vec![own.join("isender")]), ("Movies", h(&["Videos", "Movies"])), ("Music", h(&["Music"])), ("Photos", h(&["Pictures"])), ("Windows", win.into_iter().collect())]
}
/// The first folder of a kind that is there, to look into.
pub fn biggest(kind: &str) -> Option<PathBuf> { places().into_iter().find(|p| p.0 == kind)?.1.into_iter().find(|p| p.is_dir()) }
/// Everything below a folder, leaving out what belongs to another kind.
fn weigh(p: &Path, not: &[PathBuf]) -> u64 {
    let mut sum = 0;
    let mut l = vec![p.to_path_buf()];
    while let Some(d) = l.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            // a link leads to something that is counted elsewhere
            let Ok(m) = e.metadata() else { continue };
            if m.is_symlink() { continue }
            if m.is_dir() { let q = e.path(); if !not.contains(&q) { l.push(q) } } else { sum += crate::disk::size(&m) }
        }
    }
    sum
}
/// Counts every kind and tells after each one. `used` is what is on that disk altogether.
pub fn measure(drive: Option<PathBuf>, trash: u64, used: u64, tell: impl Fn(Vec<(String, u64)>, bool) + Send + Sync + 'static) {
    let mut l = places();
    if let Some(d) = drive { if let Some(p) = l.iter_mut().find(|p| p.0 == "Simple Drive") { p.1.push(d) } }
    let all: Vec<PathBuf> = l.iter().flat_map(|p| p.1.clone()).collect();
    let work = Arc::new(Mutex::new(l));
    let got: Arc<Mutex<BTreeMap<&'static str, u64>>> = Arc::new(Mutex::new([("Trash", trash)].into()));
    let give = move |g: &BTreeMap<&'static str, u64>, end: bool| {
        let mut v: Vec<(String, u64)> = ALL.iter().filter_map(|k| g.get(k.0).map(|s| (k.0.to_string(), *s))).collect();
        if end { v.push(("System Data".into(), used.saturating_sub(v.iter().map(|x| x.1).sum()))) }
        v
    };
    let tell = Arc::new(tell);
    // two at a time: it is no hurry, and the disk has other work
    let t: Vec<_> = (0..2).map(|_| { let (work, got, all, tell) = (work.clone(), got.clone(), all.clone(), tell.clone()); std::thread::spawn(move || loop {
        let Some((n, l)) = work.lock().unwrap().pop() else { return };
        let s = l.iter().map(|p| weigh(p, &all)).sum::<u64>();
        let v = { let mut g = got.lock().unwrap(); g.insert(n, s); give(&g, false) };
        tell(v, false)
    }) }).collect();
    for t in t { let _ = t.join(); }
    let v = give(&got.lock().unwrap(), true);
    tell(v, true)
}
/// When something was thrown away, in seconds since 1970, from the note Windows keeps beside it.
pub fn thrown(note: &[u8]) -> Option<i64> {
    let n = |a: usize| note.get(a..a + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
    if !matches!(n(0)?, 1 | 2) { return None }
    Some((n(16)? / 10_000_000) as i64 - 11_644_473_600).filter(|t| *t > 0)
}
/// The note that belongs to something in the Trash. Nothing outside of the Trash has one.
pub fn note_of(p: &Path) -> Option<PathBuf> {
    let n = p.file_name()?.to_str()?;
    let at = p.parent()?.parent()?.file_name()?.to_str()?;
    if !at.eq_ignore_ascii_case("$Recycle.Bin") || !n.starts_with("$R") || n.len() < 3 { return None }
    Some(p.with_file_name(format!("$I{}", &n[2..])))
}
/// Erases what has been in the Trash for more than so many days. Says how many things that were.
pub fn sweep(items: &[PathBuf], days: u32, now: i64) -> usize {
    let mut n = 0;
    for p in items {
        let Some(i) = note_of(p) else { continue };
        let Some(t) = std::fs::read(&i).ok().and_then(|b| thrown(&b)) else { continue };
        if now - t <= days.max(1) as i64 * 86_400 { continue }
        let gone = if std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        if gone.is_ok() { let _ = std::fs::remove_file(i); n += 1 }
    }
    n
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_old_and_in_the_trash_goes() {
        let d = std::env::temp_dir().join(format!("kinds-{}", std::process::id()));
        let bin = d.join("$Recycle.Bin").join("S-1-5-21");
        std::fs::create_dir_all(&bin).unwrap();
        let now = 1_900_000_000i64;
        let put = |n: &str, age: i64| {
            std::fs::write(bin.join(format!("$R{n}")), "x").unwrap();
            let mut b = 2u64.to_le_bytes().to_vec();
            b.extend(1u64.to_le_bytes());
            b.extend((((now - age * 86_400) + 11_644_473_600) as u64 * 10_000_000).to_le_bytes());
            std::fs::write(bin.join(format!("$I{n}")), b).unwrap();
            bin.join(format!("$R{n}"))
        };
        let (old, new) = (put("OLD1.txt", 31), put("NEW1.txt", 3));
        let odd = bin.join("$RODD.txt");
        std::fs::write(&odd, "x").unwrap();
        let out = d.join("mine.txt");
        std::fs::write(&out, "x").unwrap();
        assert_eq!(sweep(&[old.clone(), new.clone(), odd.clone(), out.clone(), d.clone()], 30, now), 1);
        assert!(!old.exists() && !bin.join("$IOLD1.txt").exists() && new.exists() && odd.exists() && out.exists());
        assert_eq!(weigh(&bin, &[]) > 0, true);
        std::fs::remove_dir_all(d).unwrap()
    }
}
