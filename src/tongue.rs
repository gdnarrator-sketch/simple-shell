//! SimpleOS in other languages. Everything is written in English in the code, and turned into another language in the
//! one place where words are measured and drawn. Orders, names of settings and what is compared stay English inside.
//!
//! What people write themselves must stay as it is, so it carries a mark that nobody sees: `own`.
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub const TONGUES: &[(&str, &str)] = &[("en", "English"), ("fr", "Français"), ("ru", "Русский")];
static NOW: AtomicU8 = AtomicU8::new(0);
/// In front of words that nobody may touch. It has no width and no picture.
const MARK: char = '\u{2060}';

/// The language to speak: what was chosen, or what Windows speaks if we know it.
pub fn set(chosen: &str, system: &str) {
    let find = |s: &str| TONGUES.iter().position(|t| s.to_lowercase().starts_with(t.0));
    let n = if chosen.is_empty() { find(system) } else { find(chosen) }.unwrap_or(0) as u8;
    NOW.store(n, Relaxed)
}
// tests run side by side, so there each thread has a language of its own
#[cfg(test)]
thread_local! { pub static HERE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
fn cur() -> u8 { HERE.with(|h| h.get()) }
#[cfg(not(test))]
fn cur() -> u8 { NOW.load(Relaxed) }
pub fn now() -> &'static str { TONGUES[cur() as usize % TONGUES.len()].0 }
pub fn english() -> bool { cur() == 0 }

thread_local! { static ASIS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
/// As long as this is held, everything is shown and measured as it is written: for places where people write.
pub struct AsIs(());
pub fn as_is() -> AsIs { ASIS.with(|a| a.set(a.get() + 1)); AsIs(()) }
/// Does something with words left as they are.
pub fn plain<T>(f: impl FnOnce() -> T) -> T { let _a = as_is(); f() }
impl Drop for AsIs { fn drop(&mut self) { ASIS.with(|a| a.set(a.get() - 1)) } }

/// Words of a person: they are shown exactly as they are.
pub fn own(s: &str) -> Cow<'_, str> {
    if english() || s.is_empty() || s.starts_with(MARK) { Cow::Borrowed(s) } else { Cow::Owned(format!("{MARK}{s}")) }
}
/// The name of a file or folder: only the few folders everybody has are called something else.
pub fn folder(s: &str) -> Cow<'_, str> {
    if matches!(s, "Desktop" | "Documents" | "Downloads" | "Music" | "Pictures" | "Videos" | "Movies" | "Applications" | "Trash" | "Recents" | "Home" | "Recycle Bin" | "Network") { Cow::Borrowed(s) } else { own(s) }
}
/// Without the mark, and whether there was one.
pub fn bare(s: &str) -> (&str, bool) { s.strip_prefix(MARK).map_or((s, false), |r| (r, true)) }

/// Words that were asked for and aren't in the book, to see what is left to do. Only our own tests look at it.
pub static MISS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static MISSED: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// A sentence with gaps, such as "{} of {}": its parts, and how it goes in the other language.
/// One with hardly a word of its own could be anything, so it counts only for numbers.
struct Gap { parts: Vec<&'static str>, to: &'static str, weak: bool }
struct Book { words: HashMap<&'static str, &'static str>, gaps: Vec<Gap>, met: HashMap<String, Option<String>> }
thread_local! { static BOOK: RefCell<(u8, Book)> = RefCell::new((0, Book { words: HashMap::new(), gaps: vec![], met: HashMap::new() })); }
static WORDS: &str = include_str!("../assets/lang/words.tsv");
/// The words themselves are kept once for all threads.
fn lines(n: u8) -> &'static [(&'static str, &'static str)] {
    use std::sync::OnceLock;
    static L: [OnceLock<Vec<(&'static str, &'static str)>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    L[n as usize % 3].get_or_init(|| {
        let line = |s: &'static str| -> &'static str { if s.contains("\\n") { Box::leak(s.replace("\\n", "\n").into_boxed_str()) } else { s } };
        WORDS.lines().filter_map(|l| { let mut c = l.split('\t'); let e = c.next()?; let t = c.nth(n as usize - 1)?; (!t.is_empty()).then(|| (line(e), line(t))) }).collect()
    })
}
impl Book {
    fn open(n: u8) -> Book {
        let mut b = Book { words: HashMap::new(), gaps: vec![], met: HashMap::new() };
        if n > 0 {
            for (e, t) in lines(n) {
                if e.contains("{}") { b.gaps.push(Gap { parts: e.split("{}").collect(), to: t, weak: e.starts_with("{}") && !e.contains('\n') && e.chars().filter(|c| c.is_alphabetic()).count() < 5 }) } else { b.words.insert(e, t); }
            }
            // the sentence that says the most fits best
            b.gaps.sort_by_key(|g| std::cmp::Reverse(g.parts.iter().map(|p| p.len()).sum::<usize>()));
        }
        b
    }
    fn say(&mut self, s: &str, n: u8) -> Option<String> {
        if let Some(t) = self.words.get(s) { return Some(t.to_string()) }
        if let Some(t) = self.met.get(s) { return t.clone() }
        let t = self.gapped(s, n, 0).or_else(|| self.pieces(s, n, 0)).or_else(|| dates(s, n)).or_else(|| self.loud(s)).map(|t| if t.contains(MARK) { t.replace(MARK, "") } else { t });
        #[cfg(not(target_arch = "wasm32"))]
        if t.is_none() && MISS.load(Relaxed) { MISSED.lock().unwrap().insert(s.into()); }
        if self.met.len() > 6000 { self.met.clear() }
        self.met.insert(s.to_string(), t.clone());
        t
    }
    /// A heading in capitals, whose words are in the book as usual.
    fn loud(&self, s: &str) -> Option<String> {
        if s.len() < 3 || s.len() > 60 || s.chars().any(|c| c.is_lowercase()) { return None }
        self.words.iter().find(|(e, _)| e.len() == s.len() && e.to_uppercase() == s).map(|(_, t)| t.to_uppercase())
    }
    fn word(&self, s: &str, n: u8, deep: u8) -> String {
        if s.starts_with(MARK) { return s.into() }
        self.words.get(s).map(|t| t.to_string()).or_else(|| dates(s, n)).or_else(|| if deep < 2 && s.contains(' ') { self.gapped(s, n, deep + 1).or_else(|| self.pieces(s, n, deep + 1)) } else { None }).unwrap_or_else(|| s.to_string())
    }
    fn gapped(&self, s: &str, n: u8, deep: u8) -> Option<String> {
        if s.len() > 600 { return None }
        self.gaps.iter().find_map(|g| { let c = caught(s, &g.parts)?; if g.weak && !c[0].starts_with(|c: char| c.is_ascii_digit() || "+-−".contains(c) || c == MARK) { return None } Some(filled(g.to, &c.iter().map(|c| self.word(c, n, deep)).collect::<Vec<_>>())) })
    }
    /// Words that stand in a row with something between them.
    fn pieces(&self, s: &str, n: u8, deep: u8) -> Option<String> {
        for sep in [" · ", " ·  ", "  ·  ", " — ", ", ", ": "] {
            if s.contains(sep) && s.len() < 300 {
                let l: Vec<&str> = s.split(sep).collect();
                let mut any = false;
                // each has to be known whole, or be a number
                let t: Option<Vec<String>> = l.iter().map(|p| if let Some(w) = self.words.get(p) { any = true; Some(w.to_string()) } else if let Some(w) = self.gapped(p, n, deep).or_else(|| dates(p, n)) { any = true; Some(w) } else if p.starts_with(MARK) || !p.chars().any(|c| c.is_alphabetic()) { Some(p.to_string()) } else { None }).collect();
                if let Some(t) = t.filter(|_| any) { return Some(t.join(if sep == ": " && n == 1 { " : " } else { sep })) }
            }
        }
        // several sentences, each known by itself
        if s.contains(". ") && deep < 2 && s.len() < 600 {
            let (mut o, mut any) = (vec![], false);
            for p in s.trim_end().split_inclusive(". ") {
                let p = p.trim_end();
                let dot = p.strip_suffix('.');
                let t = self.words.get(p).map(|t| t.to_string()).or_else(|| self.gapped(p, n, deep + 1)).or_else(|| dot.and_then(|d| self.words.get(d).map(|t| t.to_string()).or_else(|| self.gapped(d, n, deep + 1))).map(|t| t + "."));
                any |= t.is_some();
                o.push(t.unwrap_or_else(|| p.to_string()))
            }
            if any { return Some(o.join(" ")) }
        }
        // the dots after what asks for more, and the colon after a name
        for end in ["…", ":"] {
            if let Some(t) = s.strip_suffix(end).and_then(|b| self.words.get(b)) { return Some(format!("{t}{}{end}", if end == ":" && n == 1 { " " } else { "" })) }
        }
        None
    }
}
/// What stands in the gaps, if the sentence is this one.
fn caught<'a>(s: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    let mut rest = s.strip_prefix(parts[0])?;
    let last = parts[parts.len() - 1];
    if rest.len() < last.len() || !rest.ends_with(last) { return None }
    rest = &rest[..rest.len() - last.len()];
    let mut v = vec![];
    for p in &parts[1..parts.len() - 1] {
        // two gaps with nothing between them: the first takes the digits
        let i = if p.is_empty() { rest.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').unwrap_or(rest.len()) } else { rest.find(p)? };
        v.push(&rest[..i]);
        rest = &rest[i + p.len()..]
    }
    v.push(rest);
    // a gap may be empty only where a word gets its ending
    (v.iter().all(|c| c.len() < 200 && !c.contains('\n')) && !v[0].is_empty()).then_some(v)
}
/// Which of the forms goes with a number, from one digit to the next: one, few, many.
fn form(n: u8, v: &str) -> usize {
    let whole = !v.contains('.') && !v.contains(',');
    let k: u64 = v.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    match n {
        2 if !whole => 1,
        2 => match (k % 10, k % 100) { (_, 11..=14) => 2, (1, _) => 0, (2..=4, _) => 1, _ => 2 },
        _ => (v.chars().any(|c| c.is_ascii_digit()) && k >= 2) as usize,
    }
}
/// Puts what was caught into its places. `{}` takes the next, `{1}` one by its number, and `[a|b|c]` picks the form
/// that goes with the number caught last.
fn filled(to: &str, c: &[String]) -> String {
    let n = cur();
    let (mut o, mut i, mut num) = (String::with_capacity(to.len() + 20), 0, String::new());
    let mut rest = to;
    while let Some(k) = rest.find(['{', '[']) {
        o.push_str(&rest[..k]);
        let open = rest.as_bytes()[k];
        let Some(e) = rest[k..].find(if open == b'{' { '}' } else { ']' }) else { break };
        let body = &rest[k + 1..k + e];
        if open == b'{' {
            let j = body.parse::<usize>().unwrap_or_else(|_| { i += 1; i - 1 });
            let v = c.get(j).map_or("", |s| s.as_str());
            if v.chars().any(|c| c.is_ascii_digit()) { num = v.to_string() }
            o.push_str(v)
        } else if body.contains('|') {
            let f: Vec<&str> = body.split('|').collect();
            o.push_str(f[form(n, &num).min(f.len() - 1)])
        } else { o.push_str(&rest[k..k + e + 1]) }
        rest = &rest[k + e + 1..]
    }
    o.push_str(rest);
    o
}
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const FR_DAYS: [(&str, &str); 7] = [("lundi", "lun."), ("mardi", "mar."), ("mercredi", "mer."), ("jeudi", "jeu."), ("vendredi", "ven."), ("samedi", "sam."), ("dimanche", "dim.")];
const RU_DAYS: [(&str, &str); 7] = [("понедельник", "пн"), ("вторник", "вт"), ("среда", "ср"), ("четверг", "чт"), ("пятница", "пт"), ("суббота", "сб"), ("воскресенье", "вс")];
const FR_MONTHS: [(&str, &str); 12] = [("janvier", "janv."), ("février", "févr."), ("mars", "mars"), ("avril", "avr."), ("mai", "mai"), ("juin", "juin"), ("juillet", "juil."), ("août", "août"), ("septembre", "sept."), ("octobre", "oct."), ("novembre", "nov."), ("décembre", "déc.")];
/// By itself, beside a day, and short.
const RU_MONTHS: [(&str, &str, &str); 12] = [("январь", "января", "янв."), ("февраль", "февраля", "февр."), ("март", "марта", "марта"), ("апрель", "апреля", "апр."), ("май", "мая", "мая"), ("июнь", "июня", "июня"), ("июль", "июля", "июля"), ("август", "августа", "авг."), ("сентябрь", "сентября", "сент."), ("октябрь", "октября", "окт."), ("ноябрь", "ноября", "нояб."), ("декабрь", "декабря", "дек.")];
/// Days and months, in the order the language wants them. None when there is anything else in it.
fn dates(s: &str, n: u8) -> Option<String> {
    if s.len() > 60 || s.is_empty() || !s.is_ascii() && !s.contains(['·', '–', ' ', ' ']) { return None }
    let known = |w: &str, l: &[&str]| l.iter().position(|d| *d == w).map(|i| (i, true)).or_else(|| (w.len() == 3 || w == "Sept").then(|| l.iter().position(|d| d.starts_with(w)).map(|i| (i, false))).flatten());
    let (mut day, mut month, mut num, mut year, mut time): (Option<(usize, bool)>, Option<(usize, bool)>, Option<&str>, Option<&str>, Vec<&str>) = (None, None, None, None, vec![]);
    let l: Vec<&str> = s.split([' ', ',', '\u{a0}', '\u{202f}']).filter(|w| !w.is_empty()).collect();
    for w in &l {
        let digits = w.bytes().all(|b| b.is_ascii_digit());
        if let (None, Some(d)) = (day, known(w, &DAYS)) { day = Some(d) }
        else if let (None, Some(m)) = (month, known(w, &MONTHS)) { month = Some(m) }
        else if digits && w.len() <= 2 && num.is_none() && time.is_empty() { num = Some(w) }
        else if digits && w.len() == 4 && year.is_none() { year = Some(w) }
        else if w.contains(':') && w.bytes().all(|b| b.is_ascii_digit() || b == b':') || matches!(*w, "AM" | "PM" | "at") { if *w == "at" { time.push(if n == 1 { "à" } else { "в" }) } else { time.push(w) } }
        else { return None }
    }
    if day.is_none() && month.is_none() { return None }
    let mut o: Vec<String> = vec![];
    let head = |s: &str| { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
    if let Some((i, long)) = day {
        let t = if n == 1 { FR_DAYS[i] } else { RU_DAYS[i] };
        let t = if long { t.0 } else { t.1 };
        o.push(if n == 2 && (num.is_some() || month.is_some()) { format!("{t},") } else { t.into() })
    }
    if let Some(d) = num { o.push(d.trim_start_matches('0').into()) }
    if let Some((i, long)) = month {
        // May is as long as it is short, so what stands beside it decides
        let long = long && !(i == 4 && day.is_some_and(|d| !d.1));
        o.push(match n { 1 => if long { FR_MONTHS[i].0 } else { FR_MONTHS[i].1 }, _ => if num.is_some() { if long { RU_MONTHS[i].1 } else { RU_MONTHS[i].2 } } else if long { RU_MONTHS[i].0 } else { RU_MONTHS[i].2 } }.into())
    }
    if let Some(y) = year { o.push(y.into()) }
    let alone = num.is_none();
    let mut t = o.join(" ");
    if alone { t = head(&t) }
    if !time.is_empty() { t += "  "; t += &time.join(" ") }
    Some(t)
}
/// The days as single letters, from Sunday on.
pub fn week() -> [&'static str; 7] {
    match cur() { 1 => ["D", "L", "M", "M", "J", "V", "S"], 2 => ["В", "П", "В", "С", "Ч", "П", "С"], _ => ["S", "M", "T", "W", "T", "F", "S"] }
}
/// These words in the language of the person.
pub fn tr(s: &str) -> Cow<'_, str> {
    let n = cur();
    if n == 0 { return Cow::Borrowed(s) }
    if let Some(r) = s.strip_prefix(MARK) { return if r.contains(MARK) { Cow::Owned(r.replace(MARK, "")) } else { Cow::Borrowed(r) } }
    if ASIS.with(|a| a.get()) > 0 { return if s.contains(MARK) { Cow::Owned(s.replace(MARK, "")) } else { Cow::Borrowed(s) } }
    if s.len() < 2 || !s.bytes().any(|b| b.is_ascii_alphabetic()) { return Cow::Borrowed(s) }
    #[cfg(target_arch = "wasm32")]
    return crate::guest::say(s);
    #[cfg(not(target_arch = "wasm32"))]
    BOOK.with(|b| {
        let mut b = b.borrow_mut();
        if b.0 != n { *b = (n, Book::open(n)) }
        // spaces around it belong to the picture, not to the words
        let t = s.trim();
        match b.1.say(t, n) {
            None if t.contains(MARK) => Cow::Owned(s.replace(MARK, "")),
            None => Cow::Borrowed(s),
            Some(w) if t.len() == s.len() => Cow::Owned(w),
            Some(w) => { let a = s.len() - s.trim_start().len(); Cow::Owned(format!("{}{w}{}", &s[..a], &s[a + t.len()..])) }
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn with(l: &str, f: impl FnOnce()) { HERE.with(|h| h.set(TONGUES.iter().position(|t| t.0 == l).unwrap() as u8)); f(); HERE.with(|h| h.set(0)) }
    #[test]
    fn dates_in_order() {
        assert_eq!(dates("Thu Dec 31  4:57 AM", 1).unwrap(), "jeu. 31 déc.  4:57 AM");
        assert_eq!(dates("Thursday, December 31", 1).unwrap(), "jeudi 31 décembre");
        assert_eq!(dates("Thursday, December 31", 2).unwrap(), "четверг, 31 декабря");
        assert_eq!(dates("December 2026", 2).unwrap(), "Декабрь 2026");
        assert_eq!(dates("Mon", 2).unwrap(), "Пн");
        assert_eq!(dates("Dec 5, 2026", 1).unwrap(), "5 déc. 2026");
        assert!(dates("Maybe later", 1).is_none() && dates("31", 1).is_none() && dates("Monitor 3", 1).is_none());
    }
    #[test]
    fn what_people_write_stays() {
        with("fr", || {
            assert_eq!(tr("Settings"), "Réglages");
            assert_eq!(tr(&own("Settings")), "Settings");
            assert_eq!(tr(&format!("Open {}", own("Settings"))), "Ouvrir Settings");
            assert_eq!(tr("Best of Queen"), "Best of Queen");
            assert_eq!(tr("3 of 12"), "3 sur 12");
            { let _a = as_is(); assert_eq!(tr("Settings"), "Settings") }
            assert_eq!(tr("SETTINGS"), "RÉGLAGES");
            assert_eq!(tr("Was changed after its maker finished and signed it. Starts in a part that was added at the end, as infected programs do."), "A été modifié après avoir été terminé et signé par son auteur. Démarre dans une partie ajoutée à la fin, comme les programmes infectés.");
            assert_eq!(tr("Windows"), "Windows");
        });
        with("ru", || { for (e, r) in [("1 file", "1 файл"), ("3 files", "3 файла"), ("12 files", "12 файлов"), ("21 files", "21 файл")] { assert_eq!(tr(e), r) } });
        assert_eq!(tr("Settings"), "Settings");
    }
    #[test]
    fn numbers_choose_their_words() {
        assert_eq!(["1", "2", "5", "11", "21", "104", "0"].map(|k| form(2, k)), [0, 1, 2, 2, 0, 1, 2]);
        assert_eq!(["0", "1", "2"].map(|k| form(1, k)), [0, 0, 1]);
        assert_eq!(caught("3 changes suggested", &["", " change", " suggested"]).unwrap(), ["3", "s"]);
        assert_eq!(caught("1 change suggested", &["", " change", " suggested"]).unwrap(), ["1", ""]);
        assert!(caught("none of it", &["", " change", ""]).is_none());
    }
    #[test]
    fn every_line_is_whole() {
        let mut keys = std::collections::HashSet::new();
        for (i, l) in WORDS.lines().enumerate() {
            let c: Vec<&str> = l.split('\t').collect();
            assert_eq!(c.len(), 3, "line {}: {l}", i + 1);
            assert!(keys.insert(c[0]), "twice: {}", c[0]);
            let gaps = c[0].matches("{}").count();
            for t in &c[1..] {
                assert!(!t.trim().is_empty(), "line {}: {l}", i + 1);
                let mut next = 0;
                for (k, _) in t.match_indices('{') {
                    let b = &t[k + 1..k + t[k..].find('}').unwrap_or_else(|| panic!("line {}: {l}", i + 1))];
                    let j = b.parse().unwrap_or_else(|_| { assert!(b.is_empty(), "line {}: {l}", i + 1); next += 1; next - 1 });
                    assert!(j < gaps, "line {}: too many gaps in {t}", i + 1)
                }
            }
        }
    }
}
