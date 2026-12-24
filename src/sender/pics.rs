//! iSender's own pictures: the profile picture and the one that greets people. They come from the project's page on
//! GitHub, so they can change without a new version. Without them, the ones that are built in are shown.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What for, its fingerprint, and where it lies
static NOW: Mutex<BTreeMap<String, (String, PathBuf)>> = Mutex::new(BTreeMap::new());
fn at(dir: &Path, k: &str, sum: &str) -> PathBuf {
    dir.join("ours").join(format!("{k}-{}.png", &sum[..16]))
}
/// Takes the ones that are on this computer already, and forgets those that are no longer wanted.
pub fn keep(dir: &Path, l: &[(String, String, String)]) {
    let mut n = NOW.lock().unwrap();
    n.clear();
    for (k, _, sum) in l {
        let p = at(dir, k, sum);
        if p.exists() {
            n.insert(k.clone(), (sum.clone(), p));
        }
    }
    for e in std::fs::read_dir(dir.join("ours")).into_iter().flatten().flatten() {
        if !n.values().any(|v| v.1 == e.path()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
pub fn has(k: &str, sum: &str) -> bool {
    NOW.lock().unwrap().get(k).is_some_and(|v| v.0 == sum)
}
/// Checks the fingerprint, and keeps the picture drawn anew, so the file is a picture and nothing else.
pub fn put(dir: &Path, k: &str, sum: &str, d: &[u8]) -> bool {
    use sha2::Digest;
    if sha2::Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect::<String>() != sum {
        return false;
    }
    let Some(b) = crate::gfx::decode(d, 512).and_then(|p| p.encode_png().ok()) else { return false };
    let p = at(dir, k, sum);
    let ok = std::fs::create_dir_all(dir.join("ours")).and_then(|_| std::fs::write(&p, b)).is_ok();
    if ok {
        NOW.lock().unwrap().insert(k.into(), (sum.into(), p));
    }
    ok
}
/// Its name for the store of icons, if there is one.
pub fn key(k: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_text("ours", k);
    #[cfg(not(target_arch = "wasm32"))]
    NOW.lock().unwrap().get(k).map(|v| format!("ours:{k}:{}", &v.0[..16]))
}
pub fn file(key: &str) -> Option<PathBuf> {
    let k = key.strip_prefix("ours:")?.split(':').next()?;
    NOW.lock().unwrap().get(k).map(|v| v.1.clone())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_and_goes() {
        use sha2::Digest;
        let dir = std::env::temp_dir().join(format!("ss-ours-{}", std::process::id()));
        let png = crate::gfx::Pixmap::new(8, 8).unwrap().encode_png().unwrap();
        let sum: String = sha2::Sha256::digest(&png).iter().map(|b| format!("{b:02x}")).collect();
        let l = [("profile".to_string(), "a.png".to_string(), sum.clone())];
        keep(&dir, &l);
        assert!(!has("profile", &sum) && key("profile").is_none());
        assert!(!put(&dir, "profile", &"0".repeat(64), &png) && put(&dir, "profile", &sum, &png));
        assert!(has("profile", &sum) && file(&key("profile").unwrap()).unwrap().exists());
        // still there after a restart, gone when the page no longer names it
        keep(&dir, &l);
        assert!(has("profile", &sum));
        keep(&dir, &[]);
        assert!(!has("profile", &sum) && std::fs::read_dir(dir.join("ours")).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
