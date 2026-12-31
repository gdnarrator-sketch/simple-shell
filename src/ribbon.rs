//! The Time Ribbon: which apps and files were in front, and when. Names only, never a picture of the screen, and only
//! once somebody has turned it on. It stays on this PC, locked to its account, and is gone after two weeks.
use serde::{Deserialize, Serialize};

pub const DAYS: i64 = 14;
const MOST: usize = 30_000;

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Span {
    /// Seconds, by the clock on the wall here
    #[serde(rename = "a")]
    pub from: i64,
    #[serde(rename = "b")]
    pub to: i64,
    #[serde(rename = "k")]
    pub key: String,
    #[serde(rename = "n")]
    pub app: String,
    #[serde(rename = "e")]
    pub exe: String,
    #[serde(rename = "t")]
    pub title: String,
    /// The file, where it is known
    #[serde(rename = "f")]
    pub file: String,
}
impl Span {
    /// What makes it the same thing as another.
    fn same(&self, o: &Span) -> bool { self.key == o.key && if self.file.is_empty() { self.title == o.title } else { self.file == o.file } }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book { pub spans: Vec<Span> }

/// What is never written down: private windows, and anything that keeps passwords.
pub fn secret(app: &str, exe: &str, title: &str) -> bool {
    let (a, t) = (format!("{} {}", app, exe.rsplit(['\\', '/']).next().unwrap_or("")).to_lowercase(), title.to_lowercase());
    const VAULTS: [&str; 14] = ["1password", "bitwarden", "keepass", "lastpass", "dashlane", "nordpass", "proton pass", "protonpass", "enpass", "roboform", "keeper", "passwords", "authenticator", "credential"];
    // as the big browsers call it, in the languages their windows say it in
    const HIDDEN: [&str; 17] = ["inprivate", "incognito", "private browsing", "private window", "(private)", "privater modus", "privates fenster", "inkognito", "navigation privée", "navegación privada", "navegação anónima", "navegação privada", "navigazione anonima", "privénavigatie", "приватный просмотр", "инкогнито", "シークレット"];
    VAULTS.iter().any(|v| a.contains(v)) || HIDDEN.iter().any(|v| t.contains(v)) || title.trim().is_empty() && app.trim().is_empty()
}
/// The file a window shows, by its title and the files opened lately (name and where it is, the latest first).
pub fn file_in<'a>(title: &str, lately: &'a [(String, String)]) -> Option<&'a str> {
    let t = title.trim_start_matches(['*', '●', '•', ' ']).to_lowercase();
    let fits = |n: &str| {
        if n.chars().count() < 3 { return false }
        t.match_indices(n).any(|(i, _)| {
            let (a, b) = (t[..i].chars().next_back(), t[i + n.len()..].chars().next());
            !a.is_some_and(char::is_alphanumeric) && !b.is_some_and(char::is_alphanumeric)
        })
    };
    lately.iter().find(|(n, _)| fits(&n.to_lowercase())).or_else(|| lately.iter().find(|(n, _)| {
        // some apps leave the ending out, and then the name has to be all there is before the app's own
        n.rsplit_once('.').is_some_and(|(s, _)| { let s = s.to_lowercase(); s.chars().count() >= 4 && (t == s || [" - ", " – ", " — "].iter().any(|d| t.starts_with(&format!("{s}{d}")))) })
    })).map(|x| x.1.as_str())
}
impl Book {
    /// Somebody is at `s` now. What goes on without a break stays one piece.
    pub fn note(&mut self, now: i64, s: Span) {
        // the clock was set back: what is ahead of it can't have been
        while self.spans.last().is_some_and(|l| l.from > now + 5) { self.spans.pop(); }
        match self.spans.last_mut() {
            Some(l) if l.same(&s) && now - l.to <= 90 => { l.to = now; if l.title != s.title { l.title = s.title } }
            l => {
                // passing by isn't being there
                if l.is_some_and(|l| l.to - l.from < 4) { self.spans.pop(); }
                // back again after a glance at something else
                match self.spans.last_mut() {
                    Some(l) if l.same(&s) && now - l.to <= 12 => l.to = now,
                    _ => self.spans.push(Span { from: now, to: now, ..s })
                }
            }
        }
        if self.spans.len() > MOST { let n = self.spans.len() - MOST; self.spans.drain(..n); }
    }
    pub fn tidy(&mut self, now: i64) { self.spans.retain(|s| s.to > now - DAYS * 86_400) }
    pub fn forget(&mut self, from: i64, to: i64) { self.spans.retain(|s| s.to < from || s.from > to) }
    /// Everything of a day that begins at `d`.
    pub fn day(&self, d: i64) -> &[Span] {
        let a = self.spans.partition_point(|s| s.to < d);
        let b = self.spans.partition_point(|s| s.from < d + 86_400);
        &self.spans[a..b.max(a)]
    }
    /// What was in use around a moment, the nearest first, each thing once.
    pub fn around(&self, t: i64, reach: i64) -> Vec<&Span> {
        let mut l: Vec<(&Span, i64)> = self.day(t.div_euclid(86_400) * 86_400).iter().filter(|s| s.to >= t - reach && s.from <= t + reach / 6).map(|s| (s, if s.from <= t && t <= s.to { 0 } else if s.to < t { t - s.to } else { s.from - t })).collect();
        l.sort_by_key(|x| x.1);
        let mut o: Vec<&Span> = vec![];
        for (s, _) in l { if !o.iter().any(|x| x.same(s)) { o.push(s) } }
        o
    }
    /// The day before or after `d` that has something.
    pub fn next_day(&self, d: i64, by: i64) -> Option<i64> {
        let at = |s: i64| s.div_euclid(86_400) * 86_400;
        if by < 0 { self.spans.iter().rev().find(|s| s.to < d).map(|s| at(s.to)) } else { self.spans.iter().find(|s| s.from >= d + 86_400).map(|s| at(s.from)) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn s(key: &str, title: &str) -> Span { Span { key: key.into(), app: key.into(), title: title.into(), ..Default::default() } }
    #[test]
    fn a_day_becomes_pieces() {
        let mut b = Book::default();
        let d = 20_000 * 86_400;
        for i in 0..600 { b.note(d + 36_000 + i, s("word", "Letter")) }
        for i in 600..602 { b.note(d + 36_000 + i, s("mail", "Inbox")) }
        for i in 602..700 { b.note(d + 36_000 + i, s("word", "Letter")) }
        assert_eq!(b.spans.len(), 1, "a glance doesn't break it");
        for i in 700..900 { b.note(d + 36_000 + i, s("mail", "Inbox")) }
        // lunch
        for i in 5000..5100 { b.note(d + 36_000 + i, s("mail", "Inbox")) }
        assert_eq!(b.spans.len(), 3);
        assert_eq!(b.day(d).len(), 3);
        assert!(b.day(d - 86_400).is_empty() && b.day(d + 86_400).is_empty());
        let near = b.around(d + 36_000 + 710, 1800);
        assert_eq!(near.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["mail", "word"]);
        b.note(d + 3 * 86_400, s("web", "News"));
        assert_eq!((b.next_day(d, 1), b.next_day(d + 3 * 86_400, -1)), (Some(d + 3 * 86_400), Some(d)));
        b.forget(d, d + 86_399);
        assert_eq!(b.spans.len(), 1);
        b.tidy(d + 30 * 86_400);
        assert!(b.spans.is_empty())
    }
    #[test]
    fn private_things_stay_private() {
        assert!(secret("Microsoft Edge", "msedge.exe", "Recipes - [InPrivate] - Microsoft Edge"));
        assert!(secret("Bitwarden", "C:\\x\\Bitwarden.exe", "Vault") && secret("Passwords", "", "Passwords"));
        assert!(!secret("Notepad", "notepad.exe", "list.txt - Notepad"));
    }
    #[test]
    fn titles_lead_to_files() {
        let l: Vec<(String, String)> = [("Budget.xlsx", "C:\\a\\Budget.xlsx"), ("list.txt", "C:\\list.txt"), ("a.md", "C:\\a.md"), ("Essay on tea.docx", "D:\\Essay on tea.docx")].map(|(a, b)| (a.into(), b.into())).into();
        assert_eq!(file_in("*list.txt - Notepad", &l), Some("C:\\list.txt"));
        assert_eq!(file_in("Essay on tea - Word", &l), Some("D:\\Essay on tea.docx"));
        assert_eq!(file_in("mylist.txt - Notepad", &l), None);
        assert_eq!(file_in("Budgeting for beginners", &l), None);
    }
}
