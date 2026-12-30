//! The games on this PC: what Steam, Epic, GOG and others have installed, from the lists those keep in plain files.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Game {
    /// Never the same twice: "steam:620"
    pub id: String,
    pub name: String,
    pub from: String,
    /// An address the shop's own program knows, or a program
    pub start: String,
    pub dir: String,
    pub size: u64,
    /// A tall picture, if one is there
    pub art: String,
}
/// What stands behind a key in Steam's lists: `"name"		"Portal 2"`.
fn value<'a>(t: &'a str, k: &str) -> Option<&'a str> {
    t.lines().find_map(|l| { let mut p = l.trim().split('"').filter(|s| !s.trim().is_empty()); (p.next()?.eq_ignore_ascii_case(k)).then(|| p.next()).flatten() })
}
pub fn steam(home: &Path) -> Vec<Game> {
    let lib = std::fs::read_to_string(home.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let mut dirs: Vec<PathBuf> = lib.lines().filter_map(|l| { let mut p = l.trim().split('"').filter(|s| !s.trim().is_empty()); (p.next()? == "path").then(|| p.next().map(|p| PathBuf::from(p.replace("\\\\", "\\")))).flatten() }).collect();
    if !dirs.iter().any(|d| d == home) { dirs.push(home.into()) }
    let mut out = vec![];
    for d in dirs {
        let apps = d.join("steamapps");
        for e in std::fs::read_dir(&apps).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !n.starts_with("appmanifest_") || !n.ends_with(".acf") { continue }
            let t = std::fs::read_to_string(e.path()).unwrap_or_default();
            let (Some(id), Some(name)) = (value(&t, "appid"), value(&t, "name")) else { continue };
            // the tools games share aren't games
            let low = name.to_lowercase();
            if low.contains("redistributable") || low.starts_with("proton") || low.contains("steam linux runtime") || low.starts_with("steamworks") { continue }
            let cache = home.join("appcache").join("librarycache");
            let art = [cache.join(format!("{id}_library_600x900.jpg")), cache.join(id).join("library_600x900.jpg"), cache.join(id).join("library_capsule.jpg")].into_iter().find(|p| p.exists());
            // newer versions keep them one folder deeper, under a name made of letters
            let art = art.or_else(|| std::fs::read_dir(cache.join(id)).ok()?.flatten().find_map(|d| ["library_600x900.jpg", "library_capsule.jpg"].iter().map(|n| d.path().join(n)).find(|p| p.exists())));
            out.push(Game { id: format!("steam:{id}"), name: name.into(), from: "Steam".into(), start: format!("steam://rungameid/{id}"), dir: apps.join("common").join(value(&t, "installdir").unwrap_or("")).to_string_lossy().into_owned(), size: value(&t, "SizeOnDisk").and_then(|s| s.parse().ok()).unwrap_or(0), art: art.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() })
        }
    }
    out
}
pub fn epic(lists: &Path) -> Vec<Game> {
    std::fs::read_dir(lists).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "item")).filter_map(|e| {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let game = v["AppCategories"].as_array().is_none_or(|a| a.iter().any(|c| c == "games")) && s("MainGameAppName") == s("AppName");
        let app = s("AppName");
        let fine = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
        if !game || !fine(&app) { return None }
        let whole = if fine(&s("CatalogNamespace")) && fine(&s("CatalogItemId")) { format!("{}%3A{}%3A{app}", s("CatalogNamespace"), s("CatalogItemId")) } else { app.clone() };
        Some(Game { id: format!("epic:{app}"), name: s("DisplayName"), from: "Epic Games".into(), start: format!("com.epicgames.launcher://apps/{whole}?action=launch&silent=true"), dir: s("InstallLocation"), size: v["InstallSize"].as_u64().unwrap_or(0), art: String::new() })
    }).collect()
}
/// Everything there is, by name.
pub fn all() -> Vec<Game> {
    let mut l = vec![];
    #[cfg(windows)]
    { l = crate::win::sysinfo::games() }
    #[cfg(not(windows))]
    if let Some(h) = std::env::var_os("SS_STEAM") { l.extend(steam(Path::new(&h))) }
    l.sort_by_cached_key(|g: &Game| g.name.to_lowercase());
    l.dedup_by(|a, b| a.id == b.id);
    l
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_of_shops() {
        let d = std::env::temp_dir().join(format!("ss-games-{}", std::process::id()));
        std::fs::create_dir_all(d.join("steamapps")).unwrap();
        std::fs::create_dir_all(d.join("appcache/librarycache/620")).unwrap();
        std::fs::write(d.join("appcache/librarycache/620/library_600x900.jpg"), "x").unwrap();
        std::fs::write(d.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}", d.display())).unwrap();
        std::fs::write(d.join("steamapps/appmanifest_620.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Fern Tycoon\"\n\t\"installdir\"\t\t\"Ferns\"\n\t\"SizeOnDisk\"\t\t\"1024\"\n}").unwrap();
        std::fs::write(d.join("steamapps/appmanifest_228980.acf"), "\"appid\" \"228980\"\n\"name\" \"Steamworks Common Redistributables\"").unwrap();
        let l = steam(&d);
        assert_eq!((l.len(), l[0].name.as_str(), l[0].start.as_str(), l[0].size), (1, "Fern Tycoon", "steam://rungameid/620", 1024));
        assert!(l[0].art.ends_with("library_600x900.jpg") && l[0].dir.ends_with("Ferns"));
        std::fs::write(d.join("a.item"), r#"{"AppName":"Kelp","MainGameAppName":"Kelp","DisplayName":"Kelp Run","CatalogNamespace":"ns","CatalogItemId":"it","InstallSize":5,"AppCategories":["public","games"]}"#).unwrap();
        std::fs::write(d.join("b.item"), r#"{"AppName":"a\" & calc","MainGameAppName":"a\" & calc","DisplayName":"Bad"}"#).unwrap();
        let l = epic(&d);
        assert_eq!((l.len(), l[0].start.as_str()), (1, "com.epicgames.launcher://apps/ns%3Ait%3AKelp?action=launch&silent=true"));
        std::fs::remove_dir_all(d).unwrap()
    }
}
