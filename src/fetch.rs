//! Brings a video from a link onto this PC: straight, when the link is a file, or with yt-dlp, a free helper that one
//! gets from the App Store. It is only for videos one may save: one's own, and those whose makers allow it.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const HELPER: &str = "yt-dlp.yt-dlp";
#[derive(Default)]
pub struct Job {
    pub url: String,
    pub name: Mutex<String>,
    /// Out of ten thousand
    pub done: AtomicU32,
    pub stop: AtomicBool,
    pub over: Mutex<Option<Result<PathBuf, String>>>,
    /// Wanted by Simple Cut, which gets it at the end
    pub cut: bool,
}
pub static JOBS: Mutex<Vec<Arc<Job>>> = Mutex::new(vec![]);

/// A link that can be handed on: https, a real host, and nothing another program could take for an order.
pub fn link(s: &str) -> Option<String> {
    let s = s.trim();
    let u = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let rest = u.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let ok = host.contains('.') && !host.contains('@') && host.split(':').next()?.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) && !host.starts_with(['-', '.']) && !host.chars().next()?.is_ascii_digit();
    (ok && u.len() < 2000 && !u.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'<>`\\".contains(c))).then_some(u)
}
/// The link is a film or a sound file by itself.
pub fn plain(u: &str) -> Option<String> {
    let p = u.split(['?', '#']).next()?;
    let n = p.rsplit('/').next()?;
    let x = n.rsplit_once('.')?.1.to_lowercase();
    (crate::cut::FILMS.contains(&x.as_str()) || crate::cut::SOUNDS.contains(&x.as_str())).then(|| n.replace("%20", " ").chars().map(|c| if "\\/:*?\"<>|%".contains(c) || c.is_control() { ' ' } else { c }).take(100).collect())
}
/// What the helper is told. Its own settings file is left out, so that nothing else can slip in.
pub fn orders(url: &str, to: &Path, tools: Option<&Path>, all: bool) -> Vec<String> {
    let mut a: Vec<String> = ["--ignore-config", "--no-playlist", "--newline", "--no-colors", "--windows-filenames", "--no-mtime", "--no-overwrites", "--progress-template", "download:AT %(progress._percent_str)s", "--print", "before_dl:NAME %(title)s", "--print", "after_move:FILE %(filepath)s", "--no-simulate", "--progress"].map(String::from).to_vec();
    // everywhere: a kind every program can read. In full: the most pixels and pictures a second there are
    a.extend(if all { ["-f", "bv*+ba/b", "-S", "res,fps", "--merge-output-format", "mkv"] } else { ["-f", "bv*+ba/b", "-S", "vcodec:h264,res,fps,acodec:m4a", "--merge-output-format", "mp4"] }.map(String::from));
    if let Some(t) = tools { a.extend(["--ffmpeg-location".into(), t.to_string_lossy().into_owned()]) }
    a.extend(["-o".into(), to.join("%(title).90B [%(id)s].%(ext)s").to_string_lossy().into_owned(), "--".into(), url.into()]);
    a
}
/// Reads what the helper says. Gives back the file once it is there.
pub fn hear(j: &Job, l: &str) -> Option<PathBuf> {
    let l = l.trim();
    if let Some(p) = l.strip_prefix("AT ") { if let Ok(v) = p.trim().trim_end_matches('%').trim().parse::<f32>() { j.done.store((v * 100.).clamp(0., 9999.) as u32, Relaxed) } }
    if let Some(n) = l.strip_prefix("NAME ") { *j.name.lock().unwrap() = n.chars().take(120).collect() }
    l.strip_prefix("FILE ").map(PathBuf::from)
}
/// Why it didn't work, from the last line that says so.
pub fn why(l: &str) -> String {
    let t = l.to_lowercase();
    for (k, s) in [("private video", "This video is private"), ("sign in", "This site wants you to sign in first, so it can't be saved here"), ("unsupported url", "There is no video behind this link"), ("not available", "This video isn't available here"), ("unable to download", "The site didn't answer"), ("ffmpeg", "A part of the helper is missing. Remove it and get it again"), ("drm", "This video is protected and can't be saved")] { if t.contains(k) { return s.into() } }
    "This video couldn't be saved".into()
}
/// Starts, and goes on when the window is closed.
pub fn start(url: String, to: PathBuf, all: bool, cut: bool) -> Arc<Job> {
    let j = Arc::new(Job { name: Mutex::new(plain(&url).unwrap_or_else(|| url.trim_start_matches("https://").trim_start_matches("www.").chars().take(60).collect())), url, cut, ..Default::default() });
    JOBS.lock().unwrap().push(j.clone());
    let k = j.clone();
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(&to);
        let r = crate::plat::fetch(&k, &to, all);
        if r.is_ok() { k.done.store(10_000, Relaxed) }
        *k.over.lock().unwrap() = Some(r);
        if let Some(w) = crate::views::terminal::WAKE.get() { w() }
    });
    j
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links() {
        assert_eq!(link(" www.example.com/watch?v=abc ").as_deref(), Some("https://www.example.com/watch?v=abc"));
        for s in ["", "hello", "http://a.b/x", "https://127.0.0.1/a.mp4", "https://a.b/ --exec x", "https://u@a.b/x", "file:///c:/x", "-x.y", "https://a.b/\"&calc"] { assert_eq!(link(s), None, "{s}") }
        assert_eq!(plain("https://a.b/My%20Film.mp4?x=1").as_deref(), Some("My Film.mp4"));
        assert_eq!(plain("https://a.b/watch"), None)
    }
    #[test]
    fn what_the_helper_says() {
        let j = Job::default();
        assert_eq!(hear(&j, "NAME A Film"), None);
        assert_eq!(hear(&j, "AT  45.3%"), None);
        assert_eq!((j.name.lock().unwrap().as_str(), j.done.load(Relaxed)), ("A Film", 4530));
        assert_eq!(hear(&j, "FILE C:\\x\\A Film.mp4"), Some("C:\\x\\A Film.mp4".into()));
        let o = orders("https://a.b/x", Path::new("/tmp"), None, true);
        assert_eq!(&o[o.len() - 2..], ["--", "https://a.b/x"]);
        assert!(o[0] == "--ignore-config" && !o.iter().any(|a| a == "--exec"))
    }
}
