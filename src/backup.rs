//! Everything someone made their own, in one file: settings, themes, pictures, mods and plugins. Nothing secret goes
//! in: no keys, no messages, nothing Simple Shell Defender put away.
use crate::config::{dir, Config};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const PARTS: &[&str] = &["themes", "pictures", "mods", "plugins"];
const MOST: u64 = 600 << 20;

fn files(d: &Path, at: &str, out: &mut Vec<(String, PathBuf)>, deep: u8) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = format!("{at}/{}", e.file_name().to_string_lossy());
        match e.file_type() {
            Ok(t) if t.is_dir() && deep < 6 => files(&e.path(), &n, out, deep + 1),
            Ok(t) if t.is_file() => out.push((n, e.path())),
            _ => {}
        }
    }
}
/// Writes the file into `to` and says what it's called.
pub fn save(c: &Config, to: &Path) -> Result<PathBuf, String> {
    let bad = |e: std::io::Error| format!("The file couldn't be written: {e}");
    let p = (1..).map(|i| to.join(format!("Simple Shell backup {}{}.zip", chrono::Local::now().format("%Y-%m-%d"), if i == 1 { String::new() } else { format!(" {i}") }))).find(|p| !p.exists()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).map_err(bad)?);
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut l = vec![];
    for k in PARTS {
        files(&dir().join(k), k, &mut l, 0)
    }
    let r = (|| -> Result<(), String> {
        z.start_file("config.json", o).map_err(|e| e.to_string())?;
        z.write_all(&serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?).map_err(bad)?;
        for (n, p) in l {
            let Ok(d) = std::fs::read(&p) else { continue };
            z.start_file(n, o).map_err(|e| e.to_string())?;
            z.write_all(&d).map_err(bad)?
        }
        Ok(())
    })();
    z.finish().map_err(|e| e.to_string())?;
    if r.is_err() {
        let _ = std::fs::remove_file(&p);
    }
    r.map(|_| p)
}
/// Whether a name in a backup is one we would have written.
fn fine(n: &str) -> bool {
    let mut p = n.split('/');
    let first = p.next().unwrap_or("");
    PARTS.contains(&first) && n.len() < 240 && !n.contains(['\\', ':', '\0']) && n.split('/').count() > 1 && n.split('/').all(|s| !s.is_empty() && s != "." && s != ".." && !s.ends_with(['.', ' ']))
}
/// Reads a backup into `to`. Returns its settings; the files are in place by then.
pub fn load(d: &[u8], to: &Path) -> Result<Config, String> {
    const NO: &str = "That isn't a Simple Shell backup.";
    if let Some(w) = crate::bomb::found(d) {
        return Err(w + ".");
    }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(d)).map_err(|_| NO)?;
    let mut s = String::new();
    z.by_name("config.json").map_err(|_| NO)?.take(8 << 20).read_to_string(&mut s).map_err(|_| NO)?;
    let mut room = MOST;
    for i in 0..z.len().min(20_000) {
        let Ok(e) = z.by_index(i) else { continue };
        let Ok(n) = e.name().map(|n| n.to_string()) else { continue };
        if !e.is_file() || !fine(&n) || e.size() > 64 << 20 || e.size() > room {
            continue;
        }
        room -= e.size();
        let p = to.join(&n);
        let mut b = vec![];
        if e.take(64 << 20).read_to_end(&mut b).is_ok() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, b);
        }
    }
    let mut c = Config::read(&s);
    if !c.custom.is_empty() {
        c.over = crate::custom::load(&c.custom).map(std::sync::Arc::new);
        if c.over.is_none() {
            crate::custom::leave(&mut c)
        }
    }
    Ok(c)
}
/// The settings as they were on the first day, but still theirs.
pub fn fresh(c: &Config) -> Config {
    Config { user_name: c.user_name.clone(), setup_done: true, wayfarer_asked: c.wayfarer_asked, launch_at_login: c.launch_at_login, seen_version: c.seen_version.clone(), came_from: c.came_from.clone(), dock_pins: c.dock_pins.clone(), dock_folders: c.dock_folders.clone(), pins_core: c.pins_core, look: c.look, ..Default::default() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_back_as_it_was() {
        let d = std::env::temp_dir().join(format!("ss-backup-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::create_dir_all(dir().join("mods/mine")).unwrap();
        std::fs::write(dir().join("mods/mine/mod.json"), "{}").unwrap();
        let c = Config { user_name: "Ada".into(), wobbly: true, ..Default::default() };
        let p = save(&c, &d).unwrap();
        let n = load(&std::fs::read(&p).unwrap(), &d.join("new")).unwrap();
        assert!(n.wobbly && n.user_name == "Ada" && d.join("new/mods/mine/mod.json").is_file());
        assert!(load(b"nope", &d).is_err());
        for n in ["../x", "mods/../../x", "config.json", "quarantine/a", "mods/C:/x", "mods", "mods//x", "mods/a."] {
            assert!(!fine(n), "{n}")
        }
        assert!(fresh(&c).user_name == "Ada" && !fresh(&c).wobbly);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
