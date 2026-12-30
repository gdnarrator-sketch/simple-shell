//! Reading GitHub releases and checking what was downloaded.
use sha2::{Digest, Sha256};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The way people say a version: 0.55.0-beta.2 is "0.55 beta 2". Inside, SimpleOS 27 counts on from Simple Shell:
/// 0.8.0-beta.1 is "27 Beta 1", and 0.8.1 is "27.1".
pub fn pretty(v: &str) -> String {
    let v = v.trim_start_matches('v');
    if let Some(r) = v.strip_prefix("0.8").filter(|r| r.is_empty() || r.starts_with('.') || r.starts_with('-')) {
        let (n, t) = r.split_once('-').unwrap_or((r, ""));
        let n = if n == ".0" { "" } else { n };
        let mut t = t.replace('.', " ");
        if let Some(c) = t.get_mut(..1) { c.make_ascii_uppercase() }
        return format!("27{n} {t}").trim_end().into();
    }
    let (n, t) = v.split_once('-').map_or((v, ""), |(a, b)| (a, b));
    let n = n.strip_suffix(".0").filter(|n| n.contains('.')).unwrap_or(n);
    if t.is_empty() { n.into() } else { format!("{n} {}", t.replace('.', " ")) }
}
/// The file a release must carry for this system.
pub const ASSET: &str = if cfg!(target_os = "macos") { "simple-shell-macos.zip" } else { "simple-shell-windows.zip" };
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex, from GitHub itself
    pub sha256: String,
}
/// `owner/name`, accepting a pasted GitHub address.
pub fn repo(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('/').trim_end_matches(".git");
    let s = s.strip_prefix("https://github.com/").or(s.strip_prefix("github.com/")).unwrap_or(s);
    let mut p = s.split('/');
    let (a, b) = (p.next()?, p.next()?);
    let ok = |x: &str| !x.is_empty() && x.len() <= 100 && !x.starts_with('.') && x.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (p.next().is_none() && ok(a) && ok(b)).then(|| format!("{a}/{b}"))
}
/// A version as something that can be put in order. What follows the first dot reads like decimals: 0.5.11 is a
/// small step after 0.5.1 and comes before 0.5.5, and 0.55 comes before 0.7. After 0.9 comes 1.0.
/// A test build comes before the finished one it leads to.
fn order(v: &str) -> (u64, String, String, u64) {
    let v = v.trim_start_matches('v');
    let (v, test) = v.split_once('-').map_or((v, None), |(a, b)| (a, Some(b)));
    let a = v.split('.').next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let part = |n: usize| v.split('.').nth(n).filter(|c| c.bytes().all(|b| b.is_ascii_digit())).unwrap_or("").trim_end_matches('0').to_string();
    let (b, c) = (part(1), part(2));
    // every beta comes after every alpha
    let t = test.map_or(u64::MAX, |t| t.rsplit('.').next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0) as u64 + if t.starts_with("alpha") { 0 } else { 1 << 32 });
    (a, b, c, t)
}
pub fn newer(a: &str, b: &str) -> bool {
    order(a) > order(b)
}
/// Whether this program is a test build.
pub fn testing() -> bool {
    VERSION.contains('-')
}
/// Whether to offer a release. Someone who left the experimental builds is offered the finished one even though
/// its number is lower.
pub fn offer(found: &str, have: &str, test: bool) -> bool {
    newer(found, have) || !test && have.contains('-') && !found.contains('-')
}
/// GitHub's last answer. Sending its tag back lets GitHub say "nothing new" in a few bytes, and such
/// answers don't count towards its hourly limit, so asking every few minutes costs next to nothing.
#[derive(Default)]
pub struct Last {
    pub tag: String,
    pub repo: String,
    pub found: Option<Release>,
}
pub static LAST: std::sync::Mutex<Last> = std::sync::Mutex::new(Last { tag: String::new(), repo: String::new(), found: None });
/// `ask` gets the address and the tag to send, and answers None for "nothing new".
pub fn latest_with(name: &str, test: bool, ask: impl FnOnce(&str, &str) -> Result<Option<(Vec<u8>, String)>, String>) -> Result<Release, String> {
    let r = repo(name).ok_or("Enter the repository as owner/name.")?;
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let id = if test { format!("{r} experimental") } else { r.clone() };
    if l.repo != id {
        *l = Last { repo: id, ..Default::default() }
    }
    let tag = if l.found.is_some() { l.tag.clone() } else { String::new() };
    match ask(&format!("https://api.github.com/repos/{r}/releases{}", if test { "?per_page=30" } else { "/latest" }), &tag)? {
        None => l.found.clone().ok_or("GitHub sent an unexpected answer.".into()),
        Some((b, tag)) => {
            let b = String::from_utf8_lossy(&b);
            let f = if test { parse_newest(&b)? } else { parse(&b)? };
            // a tag goes back into a request header, so only a plain one is kept
            l.tag = if tag.len() < 200 && tag.chars().all(|c| c.is_ascii_graphic()) { tag } else { String::new() };
            l.found = Some(f.clone());
            Ok(f)
        }
    }
}
/// The newest of all releases, experimental ones included, that this system can use.
pub fn parse_newest(json: &str) -> Result<Release, String> {
    newest_for(json, ASSET)
}
pub fn newest_for(json: &str, file: &str) -> Result<Release, String> {
    let v: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|_| "GitHub sent an unexpected answer.".to_string())?;
    v.iter().filter(|r| r["draft"] != true).filter_map(|r| pick(r, file).ok()).max_by_key(|r| order(&r.version)).ok_or("This repository has no builds for this system yet.".into())
}
/// Picks this system's download out of GitHub's "latest release" answer.
pub fn parse(json: &str) -> Result<Release, String> {
    parse_for(json, ASSET)
}
/// The same for another file, or for another program's repository.
pub fn parse_for(json: &str, file: &str) -> Result<Release, String> {
    pick(&serde_json::from_str(json).map_err(|_| "GitHub sent an unexpected answer.".to_string())?, file)
}
fn pick(v: &serde_json::Value, file: &str) -> Result<Release, String> {
    let version = v["tag_name"].as_str().ok_or("This repository has no releases yet.")?.trim_start_matches('v').to_string();
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let a = assets.iter().find(|a| a["name"].as_str() == Some(file)).ok_or(format!("The latest release has no {file}."))?;
    let url = a["browser_download_url"].as_str().unwrap_or("").to_string();
    if !url.starts_with("https://github.com/") {
        return Err("The download isn't hosted on GitHub.".into());
    }
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase();
    if sha256.len() != 64 {
        return Err("The release has no checksum, so it can't be verified.".into());
    }
    Ok(Release { version, notes: v["body"].as_str().unwrap_or("").chars().take(4000).collect(), url, size: a["size"].as_u64().unwrap_or(0), sha256 })
}
/// Whether this is the file GitHub vouched for.
pub fn verify(zip: &[u8], sha256: &str) -> Result<(), String> {
    let got: String = Sha256::digest(zip).iter().map(|b| format!("{b:02x}")).collect();
    if got != sha256 {
        return Err("The download was damaged or changed on the way. Nothing was installed.".into());
    }
    Ok(())
}
/// Checks the download and returns the Windows program inside.
pub fn unpack(zip: &[u8], sha256: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    verify(zip, sha256)?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|_| "The download isn't a valid zip.".to_string())?;
    let n = (0..z.len()).find(|i| z.by_index(*i).map_or(false, |f| f.name().map_or(false, |n| n.rsplit('/').next() == Some("simple-shell.exe")))).ok_or("The download has no simple-shell.exe.")?;
    let mut out = vec![];
    z.by_index(n).map_err(|e| e.to_string())?.take(200 << 20).read_to_end(&mut out).map_err(|e| e.to_string())?;
    if !out.starts_with(b"MZ") || out.len() < 100_000 {
        return Err("The download isn't a Windows program.".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_names() {
        assert!(newer("0.3.0", "0.2.9") && newer("v1.0", "0.9.9") && newer("1.0.0", "0.9.0"));
        // a small step after 0.5.1, and before 0.5.5
        assert!(newer("0.5.11", "0.5.1") && newer("0.5.5", "0.5.11") && !newer("0.5.11", "0.5.5") && newer("0.6.0", "0.5.99"));
        assert!(newer("0.5.5", "0.5.5-beta.2") && newer("0.5.5-beta.2", "0.5.5-beta.1") && newer("0.5.5-beta.10", "0.5.5-beta.2") && newer("0.5.5-beta.1", "0.5.11"));
        // 0.55 follows them all, whatever its first test build was called
        assert!(newer("0.55.0-beta.2", "0.5.5-beta.1") && newer("0.55.0-beta.2", "0.5.11") && newer("0.55.0-beta.3", "0.55.0-beta.2") && newer("0.55.0", "0.55.0-beta.9") && newer("0.56.0", "0.55.0"));
        assert!(newer("0.7.0-beta.1", "0.55.0-beta.2") && newer("0.7.0", "0.55.0") && newer("0.7.0", "0.7.0-beta.3") && newer("0.7.1", "0.7.0") && newer("0.7.0-beta.1", "0.5.11") && !newer("0.55.0", "0.7.0"));
        assert!(newer("0.75.0-alpha.1", "0.7.1") && newer("0.75.0-alpha.2", "0.75.0-alpha.1") && newer("0.75.0-beta.1", "0.75.0-alpha.12") && newer("0.75.0", "0.75.0-beta.3") && newer("0.8.0-beta.1", "0.75.0") && newer("1.0.0", "0.95.0"));
        assert_eq!((pretty("0.55.0-beta.2"), pretty("0.5.11"), pretty("0.55.0"), pretty("1.0.0")), ("0.55 beta 2".into(), "0.5.11".into(), "0.55".into(), "1.0".into()));
        assert_eq!((pretty("0.8.0-beta.1"), pretty("v0.8.0"), pretty("0.8.1"), pretty("0.75.0")), ("27 Beta 1".into(), "27".into(), "27.1".into(), "0.75".into()));
        assert!(newer("0.8.0-beta.1", "0.75.0"));
        assert!(offer("0.5.11", "0.5.5-beta.2", false) && !offer("0.5.11", "0.5.5-beta.2", true) && !offer("0.5.11", "0.5.11", false) && !offer("0.5.1", "0.5.11", false));
        assert!(!newer("0.3.0", "0.3.0") && !newer("0.3", "0.3.0") && !newer("junk", "0.1"));
        assert_eq!(repo("https://github.com/xan/simple-shell/"), Some("xan/simple-shell".into()));
        for bad in ["", "xan", "a/b/c", "../x", "a/b?c", "https://evil.example/a/b"] {
            assert_eq!(repo(bad), None, "{bad}");
        }
    }
    #[test]
    fn asking_again_is_cheap() {
        let body = r#"{"tag_name":"v9.9.9","body":"","assets":[{"name":"N","size":5,"digest":"sha256:D","browser_download_url":"https://github.com/x/y/z.zip"}]}"#.replace("N", ASSET).replace("sha256:D", &format!("sha256:{}", "a".repeat(64)));
        let a = latest_with("x/y", false, |u, t| { assert!(u.ends_with("/repos/x/y/releases/latest") && t.is_empty()); Ok(Some((body.clone().into_bytes(), "W/\"abc\"".into()))) }).unwrap();
        let b = latest_with("x/y", false, |_, t| { assert_eq!(t, "W/\"abc\""); Ok(None) }).unwrap();
        assert_eq!(a, b);
        assert!(latest_with("x/other", false, |_, t| { assert!(t.is_empty()); Ok(None) }).is_err());
    }
    #[test]
    fn experimental_builds_are_only_for_those_who_asked() {
        let one = |v: &str, pre: bool| format!(r#"{{"tag_name":"{v}","draft":false,"prerelease":{pre},"body":"","assets":[{{"name":"{ASSET}","size":5,"digest":"sha256:{}","browser_download_url":"https://github.com/x/y/z.zip"}}]}}"#, "a".repeat(64));
        let all = format!("[{},{},{{\"tag_name\":\"v9.0.0\",\"draft\":false,\"assets\":[]}},{}]", one("v0.5.11", false), one("v0.5.5-beta.2", true), one("v0.5.1", false));
        assert_eq!(parse_newest(&all).unwrap().version, "0.5.5-beta.2");
        let r = latest_with("x/z", true, |u, _| { assert!(u.contains("/releases?per_page=")); Ok(Some((all.clone().into_bytes(), String::new()))) });
        assert_eq!(r.unwrap().version, "0.5.5-beta.2");
        assert!(parse_newest("[]").is_err());
    }
    #[test]
    fn releases_must_be_verifiable() {
        let j = |d: &str, u: &str| format!(r#"{{"tag_name":"v0.4.0","body":"New","assets":[{{"name":"{ASSET}","size":5,"digest":"{d}","browser_download_url":"{u}"}}]}}"#);
        let good = "https://github.com/x/y/releases/download/v0.4.0/simple-shell-windows.zip";
        assert_eq!(parse(&j(&format!("sha256:{}", "a".repeat(64)), good)).unwrap().version, "0.4.0");
        assert!(parse(&j("", good)).is_err());
        assert!(parse(&j(&format!("sha256:{}", "a".repeat(64)), "https://evil.example/x.zip")).is_err());
        assert!(parse(r#"{"message":"Not Found"}"#).is_err());
    }
    #[test]
    fn a_changed_download_is_refused() {
        use std::io::Write;
        let mut b = vec![];
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut b));
        z.start_file("Simple Shell/simple-shell.exe", zip::write::SimpleFileOptions::default()).unwrap();
        let mut exe = b"MZ".to_vec();
        exe.resize(200_000, 7);
        z.write_all(&exe).unwrap();
        z.finish().unwrap();
        let h: String = Sha256::digest(&b).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(unpack(&b, &h).unwrap(), exe);
        let n = b.len() / 2;
        b[n] ^= 1;
        assert!(unpack(&b, &h).is_err());
    }
}
