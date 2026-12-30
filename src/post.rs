//! What the Mail app speaks and understands: IMAP and SMTP with the person's own provider, and letters themselves.
//! There is no server of ours in between, and pictures from the internet are never fetched, so nobody learns when a
//! letter was read.
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

pub type Res<T> = Result<T, String>;

// ---------------------------------------------------------------- accounts

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    /// How the person signs their letters
    pub name: String,
    pub mail: String,
    /// "imap.example.com:993"
    pub imap: String,
    /// "smtp.example.com:465"
    pub smtp: String,
}
/// The servers of an address, and what to know about its password.
pub fn guess(mail: &str) -> Option<(String, String, &'static str)> {
    let d = mail.trim().rsplit_once('@').filter(|x| !x.0.is_empty() && x.1.contains('.'))?.1.to_lowercase();
    const APP: &str = "This provider wants a password made for apps, not your usual one. You make it in your account's security settings.";
    let (i, s, w) = match d.as_str() {
        "gmail.com" | "googlemail.com" => ("imap.gmail.com:993", "smtp.gmail.com:465", "Google wants an app password, not your usual one. With 2-Step Verification on, you make it at myaccount.google.com/apppasswords"),
        "icloud.com" | "me.com" | "mac.com" => ("imap.mail.me.com:993", "smtp.mail.me.com:587", APP),
        "yahoo.com" | "ymail.com" | "yahoo.co.uk" | "yahoo.de" | "yahoo.fr" => ("imap.mail.yahoo.com:993", "smtp.mail.yahoo.com:465", APP),
        "aol.com" => ("imap.aol.com:993", "smtp.aol.com:465", APP),
        "outlook.com" | "hotmail.com" | "live.com" | "msn.com" | "outlook.de" | "hotmail.de" => ("outlook.office365.com:993", "smtp-mail.outlook.com:587", "Microsoft no longer lets apps in with a password. It only works once SimpleOS is registered with Microsoft."),
        "gmx.de" | "gmx.net" | "gmx.at" | "gmx.ch" => ("imap.gmx.net:993", "mail.gmx.net:465", "Allow IMAP in GMX first: E-Mail > Settings > POP3/IMAP."),
        "gmx.com" | "gmx.us" => ("imap.gmx.com:993", "mail.gmx.com:465", "Allow IMAP in GMX first: Settings > POP3 & IMAP."),
        "web.de" => ("imap.web.de:993", "smtp.web.de:465", "Allow IMAP in WEB.DE first: E-Mail > Settings > POP3/IMAP."),
        "t-online.de" => ("secureimap.t-online.de:993", "securesmtp.t-online.de:465", "Telekom wants the password for e-mail programs."),
        "fastmail.com" | "fastmail.fm" => ("imap.fastmail.com:993", "smtp.fastmail.com:465", APP),
        "mailbox.org" => ("imap.mailbox.org:993", "smtp.mailbox.org:465", ""),
        "posteo.de" | "posteo.net" => ("posteo.de:993", "posteo.de:465", ""),
        "zoho.com" => ("imap.zoho.com:993", "smtp.zoho.com:465", APP),
        "free.fr" => ("imap.free.fr:993", "smtp.free.fr:465", ""),
        "orange.fr" => ("imap.orange.fr:993", "smtp.orange.fr:465", ""),
        "libero.it" => ("imapmail.libero.it:993", "smtp.libero.it:465", APP),
        "yandex.com" | "yandex.ru" => ("imap.yandex.com:993", "smtp.yandex.com:465", APP),
        "proton.me" | "protonmail.com" => return Some((String::new(), String::new(), "Proton only works through its own Bridge program, which gives you the servers and a password.")),
        // most of the others follow the custom
        _ => return Some((format!("imap.{d}:993"), format!("smtp.{d}:465"), "")),
    };
    Some((i.into(), s.into(), w))
}
fn split(s: &str, port: u16) -> (String, u16) {
    s.trim().rsplit_once(':').and_then(|(h, p)| Some((h.to_string(), p.parse().ok()?))).unwrap_or((s.trim().into(), port))
}

// ---------------------------------------------------------------- the line to the server

pub trait Wire: Read + Write + Send {}
impl<T: Read + Write + Send> Wire for T {}
const OFF: &str = "The mail server can't be reached. Is this PC online?";
#[cfg(any(windows, target_os = "macos"))]
fn dial(host: &str, port: u16) -> Res<std::net::TcpStream> {
    use std::net::ToSocketAddrs;
    let t = std::time::Duration::from_secs(15);
    let a = (host, port).to_socket_addrs().map_err(|_| OFF)?;
    let s = a.into_iter().find_map(|a| std::net::TcpStream::connect_timeout(&a, t).ok()).ok_or(OFF)?;
    let _ = (s.set_read_timeout(Some(t * 3)), s.set_write_timeout(Some(t * 3)), s.set_nodelay(true));
    Ok(s)
}
#[cfg(any(windows, target_os = "macos"))]
fn wrap(host: &str, s: std::net::TcpStream) -> Res<Box<dyn Wire>> {
    let t = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(Box::new(t.connect(host, s).map_err(|_| "The mail server's certificate isn't right, so the connection was closed.")?))
}
struct Line {
    w: Box<dyn Wire>,
    b: Vec<u8>,
    at: usize,
}
impl Line {
    fn new(w: Box<dyn Wire>) -> Line {
        Line { w, b: vec![], at: 0 }
    }
    fn more(&mut self) -> Res<()> {
        if self.at > 0 && self.at == self.b.len() {
            self.b.clear();
            self.at = 0
        }
        let mut p = [0u8; 16 << 10];
        let n = self.w.read(&mut p).map_err(|_| "The mail server stopped answering.")?;
        if n == 0 { return Err("The mail server closed the connection.".into()) }
        self.b.extend_from_slice(&p[..n]);
        Ok(())
    }
    fn line(&mut self) -> Res<Vec<u8>> {
        loop {
            if let Some(i) = self.b[self.at..].iter().position(|c| *c == b'\n') {
                let l = self.b[self.at..self.at + i].to_vec();
                self.at += i + 1;
                return Ok(l.strip_suffix(b"\r").map(|l| l.to_vec()).unwrap_or(l));
            }
            if self.b.len() - self.at > 4 << 20 { return Err("The mail server sent something odd.".into()) }
            self.more()?
        }
    }
    fn take(&mut self, n: usize) -> Res<Vec<u8>> {
        if n > 80 << 20 { return Err("This letter is too large.".into()) }
        while self.b.len() - self.at < n { self.more()? }
        let v = self.b[self.at..self.at + n].to_vec();
        self.at += n;
        Ok(v)
    }
    fn put(&mut self, b: &[u8]) -> Res<()> {
        self.w.write_all(b).and_then(|_| self.w.flush()).map_err(|_| OFF.into())
    }
}

// ---------------------------------------------------------------- IMAP

/// What an answer is made of.
#[derive(Clone, PartialEq, Debug)]
enum It {
    Word(String),
    Text(Vec<u8>),
    List(Vec<It>),
}
impl It {
    fn text(&self) -> String {
        match self { It::Word(w) if w.eq_ignore_ascii_case("NIL") => String::new(), It::Word(w) => w.clone(), It::Text(t) => String::from_utf8_lossy(t).into_owned(), It::List(_) => String::new() }
    }
    fn list(&self) -> &[It] {
        match self { It::List(l) => l, _ => &[] }
    }
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Folder {
    /// As the server calls it
    pub id: String,
    pub name: String,
    pub kind: Kind,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Kind {
    Inbox,
    Star,
    Drafts,
    Sent,
    Archive,
    Junk,
    Bin,
    #[default]
    Other,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Head {
    pub uid: u32,
    pub from: (String, String),
    pub to: String,
    pub cc: String,
    pub reply: String,
    pub title: String,
    /// In seconds
    pub at: i64,
    pub id: String,
    pub refs: String,
    pub seen: bool,
    pub star: bool,
    pub answered: bool,
    pub clip: bool,
    /// The first words of the letter
    pub start: String,
}
pub struct Imap {
    l: Line,
    n: u32,
    can: String,
}
impl Imap {
    fn over(w: Box<dyn Wire>) -> Res<Imap> {
        let mut i = Imap { l: Line::new(w), n: 0, can: String::new() };
        let hi = String::from_utf8_lossy(&i.l.line()?).to_uppercase();
        if !hi.starts_with("* OK") && !hi.starts_with("* PREAUTH") { return Err("The mail server doesn't want to talk right now.".into()) }
        Ok(i)
    }
    #[cfg(any(windows, target_os = "macos"))]
    pub fn open(a: &Account, word: &str) -> Res<Imap> {
        let (h, p) = split(&a.imap, 993);
        let mut i = Imap::over(wrap(&h, dial(&h, p)?)?)?;
        i.enter(&a.mail, word)?;
        Ok(i)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    pub fn open(_: &Account, _: &str) -> Res<Imap> {
        Err(OFF.into())
    }
    /// One whole answer: words, "texts", lists, and pieces of a known length.
    fn answer(&mut self) -> Res<Vec<It>> {
        let mut stack: Vec<Vec<It>> = vec![vec![]];
        let mut l = self.l.line()?;
        loop {
            let mut i = 0;
            let mut again = None;
            while i < l.len() {
                match l[i] {
                    b' ' => i += 1,
                    b'(' => { if stack.len() > 60 { return Err("The mail server sent something odd.".into()) } stack.push(vec![]); i += 1 }
                    b')' => { if stack.len() > 1 { let v = stack.pop().unwrap(); stack.last_mut().unwrap().push(It::List(v)) } i += 1 }
                    b'"' => {
                        let mut t = vec![];
                        i += 1;
                        while i < l.len() && l[i] != b'"' { if l[i] == b'\\' && i + 1 < l.len() { i += 1 } t.push(l[i]); i += 1 }
                        i += 1;
                        stack.last_mut().unwrap().push(It::Text(t))
                    }
                    b'{' if l.ends_with(b"}") && l[i + 1..l.len() - 1].iter().all(|c| c.is_ascii_digit()) => {
                        let n = std::str::from_utf8(&l[i + 1..l.len() - 1]).ok().and_then(|n| n.parse().ok()).ok_or("The mail server sent something odd.")?;
                        again = Some(n);
                        break;
                    }
                    _ => {
                        // a word; what stands in square brackets belongs to it, spaces and all
                        let s = i;
                        let mut deep = 0;
                        while i < l.len() && (deep > 0 || !matches!(l[i], b' ' | b'(' | b')')) { match l[i] { b'[' => deep += 1, b']' => deep -= 1, _ => {} } i += 1 }
                        stack.last_mut().unwrap().push(It::Word(String::from_utf8_lossy(&l[s..i]).into_owned()))
                    }
                }
            }
            match again {
                Some(n) => { let t = self.l.take(n)?; stack.last_mut().unwrap().push(It::Text(t)); l = self.l.line()? }
                None => {
                    while stack.len() > 1 { let v = stack.pop().unwrap(); stack.last_mut().unwrap().push(It::List(v)) }
                    return Ok(stack.pop().unwrap());
                }
            }
        }
    }
    fn ask(&mut self, what: &str) -> Res<Vec<Vec<It>>> {
        self.send(what, None)
    }
    fn send(&mut self, what: &str, more: Option<&[u8]>) -> Res<Vec<Vec<It>>> {
        self.n += 1;
        let tag = format!("s{}", self.n);
        self.l.put(format!("{tag} {what}\r\n").as_bytes())?;
        let mut v = vec![];
        loop {
            let a = self.answer()?;
            match a.first() {
                Some(It::Word(w)) if *w == tag => {
                    let ok = a.get(1).is_some_and(|w| w.text().eq_ignore_ascii_case("OK"));
                    let why = a[2.min(a.len())..].iter().map(|w| w.text()).collect::<Vec<_>>().join(" ");
                    return if ok { Ok(v) } else { Err(why) };
                }
                Some(It::Word(w)) if w == "+" => if let Some(b) = more { self.l.put(b)?; self.l.put(b"\r\n")? },
                _ => v.push(a),
            }
        }
    }
    fn enter(&mut self, user: &str, word: &str) -> Res<()> {
        self.ask(&format!("LOGIN {} {}", quote(user), quote(word))).map_err(|e| if e == OFF || e.starts_with("The mail server") { e } else { "Name or password weren't accepted.".into() })?;
        for a in self.ask("CAPABILITY")? { self.can += &a.iter().map(|w| w.text().to_uppercase()).collect::<Vec<_>>().join(" ") }
        self.can.push(' ');
        Ok(())
    }
    fn does(&self, w: &str) -> bool {
        self.can.split(' ').any(|c| c == w)
    }
    pub fn folders(&mut self) -> Res<Vec<Folder>> {
        let mut v = vec![];
        for a in self.ask("LIST \"\" \"*\"")? {
            let [It::Word(s), It::Word(l), It::List(flags), sep, name] = &a[..] else { continue };
            if s != "*" || l != "LIST" { continue }
            let flags: Vec<String> = flags.iter().map(|f| f.text().to_lowercase()).collect();
            if flags.iter().any(|f| f == "\\noselect" || f == "\\nonexistent" || f == "\\all") { continue }
            let id = name.text();
            let long = utf7(&id);
            let short = long.rsplit(sep.text().chars().next().unwrap_or('/')).next().unwrap_or(&long).to_string();
            let has = |f: &str| flags.iter().any(|x| x == f);
            let low = short.to_lowercase();
            let is = |l: &[&str]| l.contains(&low.as_str());
            let kind = if id.eq_ignore_ascii_case("INBOX") { Kind::Inbox } else if has("\\flagged") { Kind::Star } else if has("\\sent") || is(&["sent", "sent items", "sent messages", "gesendet", "gesendete objekte", "envoyés", "enviados"]) { Kind::Sent } else if has("\\drafts") || is(&["drafts", "entwürfe", "brouillons", "borradores"]) { Kind::Drafts } else if has("\\trash") || is(&["trash", "deleted items", "deleted messages", "papierkorb", "gelöscht", "corbeille", "papelera"]) { Kind::Bin } else if has("\\junk") || is(&["junk", "spam", "junk e-mail", "bulk mail", "spamverdacht"]) { Kind::Junk } else if has("\\archive") || is(&["archive", "archiv"]) { Kind::Archive } else { Kind::Other };
            v.push(Folder { name: if kind == Kind::Inbox { "Inbox".into() } else { short }, id, kind })
        }
        v.sort_by(|a, b| (a.kind, a.name.to_lowercase()).cmp(&(b.kind, b.name.to_lowercase())));
        // of two that say they are the same, the first is
        let mut had = vec![];
        for f in &mut v { if f.kind != Kind::Other { if had.contains(&f.kind) { f.kind = Kind::Other } else { had.push(f.kind) } } }
        Ok(v)
    }
    /// Opens a folder; how many letters are in it.
    pub fn select(&mut self, id: &str) -> Res<u32> {
        let mut n = 0;
        for a in self.ask(&format!("SELECT {}", quote(id)))? {
            if a.get(2).is_some_and(|w| w.text() == "EXISTS") { n = a[1].text().parse().unwrap_or(0) }
        }
        Ok(n)
    }
    /// The heads of the letters from number `a` to `b`, the newest first.
    pub fn heads(&mut self, a: u32, b: u32) -> Res<Vec<Head>> {
        let what = "(UID FLAGS INTERNALDATE BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM TO CC REPLY-TO SUBJECT DATE MESSAGE-ID REFERENCES)])";
        let r = self.ask(&format!("FETCH {a}:{b} {what}"))?;
        let mut v: Vec<Head> = r.iter().filter_map(|a| head(a)).collect();
        v.sort_by(|a, b| (b.at, b.uid).cmp(&(a.at, a.uid)));
        Ok(v)
    }
    pub fn letter(&mut self, uid: u32) -> Res<Vec<u8>> {
        let r = self.ask(&format!("UID FETCH {uid} (BODY.PEEK[])"))?;
        r.iter().filter_map(|a| a.get(3)).flat_map(|l| l.list()).find_map(|i| match i { It::Text(t) if t.len() > 8 => Some(t.clone()), _ => None }).ok_or("This letter isn't on the server any more.".into())
    }
    pub fn flag(&mut self, uid: u32, flag: &str, on: bool) -> Res<()> {
        self.ask(&format!("UID STORE {uid} {}FLAGS.SILENT ({flag})", if on { '+' } else { '-' })).map(|_| ())
    }
    /// Into another folder. Nothing is ever deleted for good from here, except out of the bin.
    pub fn shift(&mut self, uid: u32, to: &str) -> Res<()> {
        if self.does("MOVE") { return self.ask(&format!("UID MOVE {uid} {}", quote(to))).map(|_| ()) }
        self.ask(&format!("UID COPY {uid} {}", quote(to)))?;
        self.wipe(uid)
    }
    pub fn wipe(&mut self, uid: u32) -> Res<()> {
        self.flag(uid, "\\Deleted", true)?;
        // without UIDPLUS a plain EXPUNGE could take letters along that somebody else marked
        if self.does("UIDPLUS") { self.ask(&format!("UID EXPUNGE {uid}")).map(|_| ()) } else { Ok(()) }
    }
    /// Keeps a letter that was sent, or one that isn't finished.
    pub fn keep(&mut self, folder: &str, flags: &str, b: &[u8]) -> Res<()> {
        self.send(&format!("APPEND {} ({flags}) {{{}}}", quote(folder), b.len()), Some(b)).map(|_| ())
    }
    /// The first words of letters, each cut short. Reading them this way doesn't mark them as read.
    pub fn starts(&mut self, l: &[u32]) -> Res<Vec<(u32, String)>> {
        if l.is_empty() { return Ok(vec![]) }
        let l: Vec<String> = l.iter().map(|u| u.to_string()).collect();
        let r = self.ask(&format!("UID FETCH {} (UID BODY.PEEK[HEADER.FIELDS (CONTENT-TYPE CONTENT-TRANSFER-ENCODING)] BODY.PEEK[TEXT]<0.6000>)", l.join(",")))?;
        Ok(r.iter().filter(|a| a.get(2).is_some_and(|w| w.text() == "FETCH")).filter_map(|a| {
            let l = a.get(3)?.list();
            let (mut uid, mut h, mut t) = (0, vec![], vec![]);
            for p in l.chunks_exact(2) {
                match (p[0].text().to_uppercase().as_str(), &p[1]) {
                    ("UID", v) => uid = v.text().parse().ok()?,
                    (k, It::Text(b)) if k.starts_with("BODY[HEADER") => h = b.clone(),
                    (k, It::Text(b)) if k.starts_with("BODY[TEXT") => t = b.clone(),
                    _ => {}
                }
            }
            while h.last().is_some_and(|c| matches!(c, b'\r' | b'\n')) { h.pop(); }
            h.extend_from_slice(b"\r\n\r\n");
            h.extend_from_slice(&t);
            Some((uid, start(&read(&h).text)))
        }).collect())
    }
    /// Letters for these words, or for one of our ready-made questions.
    pub fn find(&mut self, words: &str) -> Res<Vec<Head>> {
        let q = match words {
            "is:new" => "UNSEEN".into(),
            "is:flagged" => "FLAGGED".into(),
            "is:today" => format!("SINCE {}", crate::clock::now().format("%d-%b-%Y")),
            // plain letters go in quotes; for others the search is done by whoever has the list
            w if !w.is_ascii() => return Ok(vec![]),
            w => format!("TEXT {}", quote(w)),
        };
        let r = self.ask(&format!("UID SEARCH {q}"))?;
        let mut l: Vec<u32> = r.iter().filter(|a| a.get(1).is_some_and(|w| w.text() == "SEARCH")).flat_map(|a| a[2..].iter().filter_map(|w| w.text().parse().ok())).collect();
        l.sort();
        let l: Vec<String> = l.iter().rev().take(80).map(|u| u.to_string()).collect();
        if l.is_empty() { return Ok(vec![]) }
        let r = self.ask(&format!("UID FETCH {} (UID FLAGS INTERNALDATE BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM TO CC REPLY-TO SUBJECT DATE MESSAGE-ID REFERENCES)])", l.join(",")))?;
        let mut v: Vec<Head> = r.iter().filter_map(|a| head(a)).collect();
        v.sort_by_key(|h| std::cmp::Reverse(h.at));
        Ok(v)
    }
    pub fn bye(&mut self) {
        let _ = self.ask("LOGOUT");
    }
}
/// What a list shows of a letter: its first words on one line.
fn start(t: &str) -> String {
    let l: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('>') && !l.starts_with("http") && l.chars().any(|c| c.is_alphanumeric())).take(12).collect();
    l.join(" ").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(220).collect()
}
/// The sentences of a letter that say the most, in their own words and order. Nothing leaves the PC for it.
pub fn digest(t: &str) -> Vec<String> {
    let mut said: Vec<String> = vec![];
    for p in t.split("\n\n") {
        let p: String = p.lines().filter(|l| !l.trim_start().starts_with('>')).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        if p.starts_with("――― Forwarded") || p.ends_with("wrote:") { break }
        let c: Vec<char> = p.chars().collect();
        let mut from = 0;
        for i in 0..c.len() {
            // the end of a sentence, but not of "Mr.", "3.5" or "e.g."
            let end = i + 1 == c.len() || matches!(c[i], '.' | '!' | '?') && c[i + 1] == ' ' && c.get(i + 2).is_some_and(|n| !n.is_lowercase()) && !(c[i] == '.' && c[from..i].iter().rev().take_while(|x| x.is_alphabetic()).count() < 3 && c[..i].last().is_some_and(|x| x.is_alphabetic()));
            if end { said.push(c[from..=i].iter().collect::<String>().trim().to_string()); from = i + 1 }
        }
    }
    said.retain(|s| s.split(' ').count() > 3 && s.chars().count() < 400 && !s.contains("http"));
    said.dedup();
    if said.len() <= 2 { return said }
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3 && !["this", "that", "with", "have", "from", "your", "will", "they", "them", "then", "there", "would", "could", "about", "which", "what", "when", "were", "been", "also", "just", "more", "than", "into", "some"].contains(w)).map(str::to_string).collect::<Vec<_>>();
    let mut n = std::collections::HashMap::new();
    for s in &said { for w in words(s) { *n.entry(w).or_insert(0f32) += 1. } }
    let mut l: Vec<(usize, f32)> = said.iter().enumerate().map(|(i, s)| {
        let w = words(s);
        let mut k = w.iter().map(|w| n[w]).sum::<f32>() / (w.len() as f32).max(5.).sqrt();
        // dates, sums and questions are what a letter is usually about
        if s.chars().any(|c| c.is_ascii_digit()) { k *= 1.35 }
        if s.ends_with('?') { k *= 1.35 }
        if i == 0 { k *= 1.25 }
        (i, k)
    }).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    l.truncate(3);
    l.sort_by_key(|x| x.0);
    l.into_iter().map(|x| said[x.0].clone()).collect()
}
fn quote(s: &str) -> String {
    format!("\"{}\"", s.chars().filter(|c| !matches!(c, '\r' | '\n' | '\0')).collect::<String>().replace('\\', "\\\\").replace('"', "\\\""))
}
fn head(a: &[It]) -> Option<Head> {
    if a.get(2)?.text() != "FETCH" { return None }
    let l = a.get(3)?.list();
    let mut h = Head::default();
    let mut date = 0;
    let mut i = 0;
    while i + 1 < l.len() {
        let (k, v) = (l[i].text().to_uppercase(), &l[i + 1]);
        i += 2;
        match k.as_str() {
            "UID" => h.uid = v.text().parse().ok()?,
            "FLAGS" => for f in v.list() { match f.text().to_lowercase().as_str() { "\\seen" => h.seen = true, "\\flagged" => h.star = true, "\\answered" => h.answered = true, _ => {} } },
            "INTERNALDATE" => date = chrono::DateTime::parse_from_str(v.text().trim(), "%d-%b-%Y %H:%M:%S %z").map_or(0, |d| d.timestamp()),
            "BODYSTRUCTURE" => h.clip = clips(v),
            k if k.starts_with("BODY[") => {
                let It::Text(t) = v else { continue };
                let hs = headers(t).0;
                let get = |n: &str| hs.iter().find(|h| h.0 == n).map_or(String::new(), |h| h.1.clone());
                h.from = people(&get("from")).into_iter().next().unwrap_or_default();
                (h.to, h.cc, h.reply, h.title, h.id, h.refs) = (words(&get("to")), words(&get("cc")), words(&get("reply-to")), words(&get("subject")), get("message-id"), get("references"));
                h.at = chrono::DateTime::parse_from_rfc2822(get("date").split(" (").next().unwrap_or("")).map_or(0, |d| d.timestamp())
            }
            _ => {}
        }
    }
    // a date from the sender can be anything; the server saw when it came
    if h.at <= 0 || date > 0 && h.at > date + 86400 { h.at = date }
    (h.uid > 0).then_some(h)
}
/// Whether a letter has something attached, going by how it is built.
fn clips(b: &It) -> bool {
    match b {
        It::List(l) => l.first().is_some_and(|f| matches!(f, It::Text(t) if t.eq_ignore_ascii_case(b"attachment"))) || l.iter().any(clips),
        _ => false,
    }
}
/// Names of folders in the old way of writing letters beyond plain ones: "Entw&APw-rfe".
fn utf7(s: &str) -> String {
    use base64::Engine;
    let mut o = String::new();
    let mut r = s;
    while let Some(i) = r.find('&') {
        o += &r[..i];
        let Some(e) = r[i..].find('-') else { return s.into() };
        let c = &r[i + 1..i + e];
        if c.is_empty() { o.push('&') } else {
            let Ok(b) = base64::engine::general_purpose::STANDARD_NO_PAD.decode(c.replace(',', "/")).or_else(|_| lax().decode(c.replace(',', "/"))) else { return s.into() };
            o += &String::from_utf16_lossy(&b.chunks_exact(2).map(|x| u16::from_be_bytes([x[0], x[1]])).collect::<Vec<_>>())
        }
        r = &r[i + e + 1..]
    }
    o + r
}
fn lax() -> base64::engine::GeneralPurpose {
    use base64::engine::*;
    GeneralPurpose::new(&base64::alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true).with_decode_padding_mode(DecodePaddingMode::Indifferent))
}

// ---------------------------------------------------------------- letters

/// The lines above a letter, names in small letters, and what follows.
fn headers(b: &[u8]) -> (Vec<(String, String)>, &[u8]) {
    let mut v: Vec<(String, String)> = vec![];
    let mut at = 0;
    loop {
        let e = b[at..].iter().position(|c| *c == b'\n').map_or(b.len(), |i| at + i + 1);
        let l = &b[at..e];
        let t = String::from_utf8(l.to_vec()).unwrap_or_else(|_| l.iter().map(|c| *c as char).collect());
        let t = t.trim_end_matches(['\r', '\n']);
        at = e;
        if t.is_empty() { return (v, &b[at..]) }
        if t.starts_with([' ', '\t']) { if let Some(h) = v.last_mut() { h.1.push(' '); h.1 += t.trim() } } else if let Some((k, x)) = t.split_once(':') { v.push((k.trim().to_lowercase(), x.trim().into())) }
        if at >= b.len() { return (v, &b[b.len()..]) }
    }
}
/// "=?utf-8?Q?Gr=C3=BC=C3=9Fe?=" as a person reads it.
pub fn words(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    let mut last = false;
    while let Some(i) = r.find("=?") {
        let w = (|| {
            let mut p = r[i + 2..].splitn(3, '?');
            let (c, k, t) = (p.next()?, p.next()?, p.next()?);
            let e = t.find("?=")?;
            let b = match k { "B" | "b" => base64(t[..e].as_bytes()), "Q" | "q" => quoted(t[..e].replace('_', " ").as_bytes(), true), _ => return None };
            Some((letters(&b, c), i + 2 + c.len() + 1 + k.len() + 1 + e + 2))
        })();
        let Some((t, n)) = w else { o += &r[..i + 2]; r = &r[i + 2..]; last = false; continue };
        // the space between two such words isn't one
        if !(last && r[..i].trim().is_empty()) { o += &r[..i] }
        o += &t;
        r = &r[n..];
        last = true
    }
    (o + r).chars().filter(|c| !c.is_control()).collect()
}
fn base64(b: &[u8]) -> Vec<u8> {
    use base64::Engine;
    let c: Vec<u8> = b.iter().copied().filter(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/')).collect();
    let n = if c.len() % 4 == 1 { c.len() - 1 } else { c.len() };
    lax().decode(&c[..n]).unwrap_or_default()
}
fn quoted(b: &[u8], word: bool) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'=' {
            let h = |c: Option<&u8>| c.and_then(|c| (*c as char).to_digit(16)).map(|d| d as u8);
            if let (Some(x), Some(y)) = (h(b.get(i + 1)), h(b.get(i + 2))) { o.push(x << 4 | y); i += 3; continue }
            if !word {
                // a line that only looks broken
                let mut j = i + 1;
                while j < b.len() && matches!(b[j], b' ' | b'\t' | b'\r') { j += 1 }
                if j >= b.len() || b[j] == b'\n' { i = j + 1; continue }
            }
        }
        o.push(b[i]);
        i += 1
    }
    o
}
/// Bytes as letters, in the alphabet the letter says it uses.
fn letters(b: &[u8], set: &str) -> String {
    const WIN: [char; 32] = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
    let s = set.trim_matches(['"', '\'']).to_lowercase();
    if s.starts_with("utf-16") {
        let le = s.ends_with("le");
        return String::from_utf16_lossy(&b.chunks_exact(2).map(|x| if le { u16::from_le_bytes([x[0], x[1]]) } else { u16::from_be_bytes([x[0], x[1]]) }).collect::<Vec<_>>());
    }
    if let Ok(t) = std::str::from_utf8(b) { return t.into() }
    if s == "utf-8" { return String::from_utf8_lossy(b).into() }
    let nine = s == "iso-8859-15";
    b.iter().map(|c| match c { 0x80..=0x9f => WIN[*c as usize - 0x80], 0xa4 if nine => '€', c => *c as char }).collect()
}
/// "Ann Lee <ann@example.com>, bob@example.com" as names and addresses.
pub fn people(s: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    let (mut part, mut quote, mut deep) = (String::new(), false, 0);
    for c in s.chars().chain([',']) {
        match c {
            '"' => quote = !quote,
            '<' if !quote => deep += 1,
            '>' if !quote => deep -= 1,
            ',' | ';' if !quote && deep <= 0 => {
                let p = std::mem::take(&mut part);
                let (n, a) = match p.rsplit_once('<') { Some((n, a)) => (n.trim(), a.trim_end_matches(['>', ' ']).trim()), None => ("", p.trim()) };
                // a group's name stands before a colon
                let a = a.rsplit(':').next().unwrap_or(a).trim();
                if a.contains('@') && !a.contains(char::is_whitespace) { v.push((words(n.trim_matches(['"', ' ', '\''])).replace("\\\"", "\""), a.to_string())) }
                continue;
            }
            _ => {}
        }
        part.push(c)
    }
    v
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Clip {
    pub name: String,
    pub kind: String,
    pub bytes: Vec<u8>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Letter {
    pub text: String,
    /// Where its links lead: the words, the address
    pub links: Vec<(String, String)>,
    pub clips: Vec<Clip>,
    /// Pictures it wanted from the internet, which weren't fetched
    pub far: usize,
}
/// A value such as `text/html; charset="utf-8"`: the first word, and the parts after it.
fn parts(s: &str) -> (String, Vec<(String, String)>) {
    let mut v = vec![];
    let (mut cur, mut quote) = (String::new(), false);
    for c in s.chars().chain([';']) {
        if c == '"' { quote = !quote; continue }
        if c == ';' && !quote { v.push(std::mem::take(&mut cur)); continue }
        cur.push(c)
    }
    let first = v.remove(0).trim().to_lowercase();
    let mut l: Vec<(String, String)> = v.iter().filter_map(|p| p.split_once('=')).map(|(k, x)| (k.trim().to_lowercase(), x.trim().to_string())).collect();
    // long names come in pieces: name*0*=utf-8''a; name*1*=b
    for k in ["filename", "name"] {
        let mut whole = String::new();
        let mut set = String::from("utf-8");
        let mut any = false;
        for n in 0..40 {
            let Some((key, x)) = [format!("{k}*{n}*"), format!("{k}*{n}")].iter().chain((n == 0).then_some(&format!("{k}*"))).find_map(|q| l.iter().find(|y| y.0 == *q).cloned()) else { break };
            any = true;
            let x = if n == 0 && key.ends_with('*') { let mut p = x.splitn(3, '\''); match (p.next(), p.next(), p.next()) { (Some(c), Some(_), Some(r)) => { set = c.into(); r.to_string() } _ => x } } else { x };
            whole += &x
        }
        if any { let t = letters(&quoted(whole.replace('=', "=3D").replace('%', "=").as_bytes(), true), &set); l.retain(|y| y.0 != k); l.push((k.into(), t)) }
    }
    (first, l)
}
pub fn read(b: &[u8]) -> Letter {
    let mut l = Letter::default();
    let mut html = None;
    walk(b, 0, &mut l, &mut html);
    if l.text.trim().is_empty() {
        if let Some(h) = html { (l.text, l.links, l.far) = plain(&h) }
    } else {
        // the plain one is easier to read; links in it stand there as they are
        if let Some(h) = html { l.far = plain(&h).2 }
        l.links = found(&l.text);
    }
    l.text = l.text.replace("\r\n", "\n").trim().to_string();
    l
}
fn walk(b: &[u8], deep: usize, l: &mut Letter, html: &mut Option<String>) {
    let (hs, body) = headers(b);
    let get = |n: &str| hs.iter().find(|h| h.0 == n).map_or("", |h| h.1.as_str());
    let (kind, more) = parts(if get("content-type").is_empty() { "text/plain" } else { get("content-type") });
    let arg = |k: &str| more.iter().find(|m| m.0 == k).map(|m| m.1.clone());
    if let (true, Some(cut), true) = (kind.starts_with("multipart/"), arg("boundary"), deep < 12) {
        let cut = format!("--{cut}");
        let mut at = None;
        let mut i = 0;
        while i < body.len() {
            let e = body[i..].iter().position(|c| *c == b'\n').map_or(body.len(), |n| i + n + 1);
            if body[i..e].starts_with(cut.as_bytes()) {
                if let Some(s) = at { let end: usize = i; walk(body[s..end].strip_suffix(b"\r\n").or(body[s..end].strip_suffix(b"\n")).unwrap_or(&body[s..end]), deep + 1, l, html) }
                at = Some(e);
                if body[i + cut.len()..e].starts_with(b"--") { at = None; break }
            }
            i = e
        }
        if let Some(s) = at { walk(&body[s..], deep + 1, l, html) }
        return;
    }
    let raw = match get("content-transfer-encoding").trim().to_lowercase().as_str() { "base64" => base64(body), "quoted-printable" => quoted(body, false), _ => body.to_vec() };
    let (how, d) = parts(get("content-disposition"));
    let name = d.iter().find(|m| m.0 == "filename").map(|m| m.1.clone()).or(arg("name")).map(|n| words(&n));
    let set = arg("charset").unwrap_or("utf-8".into());
    match kind.as_str() {
        "text/plain" if how != "attachment" && name.is_none() => { if !l.text.is_empty() { l.text += "\n\n" } l.text += &letters(&raw, &set) }
        "text/html" if how != "attachment" && name.is_none() => *html = Some(format!("{}{}", html.take().unwrap_or_default(), letters(&raw, &set))),
        _ => {
            let n = name.unwrap_or(match kind.split('/').nth(1) { Some("rfc822") => "Letter.eml".into(), Some("calendar") => "Invitation.ics".into(), Some(e) => format!("Attachment.{}", e.split('+').next().unwrap_or(e)), None => "Attachment".into() });
            l.clips.push(Clip { name: tidy(&n), kind, bytes: raw })
        }
    }
}
/// A name that may become a file: without a path in it, and nothing hidden in its letters.
pub fn tidy(n: &str) -> String {
    let n: String = n.rsplit(['/', '\\']).next().unwrap_or(n).chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) || ('\u{200b}'..='\u{200f}').contains(&c) || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) { '_' } else { c }).collect();
    let n = n.trim_matches([' ', '.']).chars().take(140).collect::<String>();
    if n.is_empty() { "Attachment".into() } else { n }
}
fn found(t: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    for w in t.split(|c: char| c.is_whitespace() || "<>()\"".contains(c)) {
        let w = w.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'']);
        if (w.starts_with("https://") || w.starts_with("http://")) && w.len() > 11 && !v.iter().any(|x| x.1 == w) { v.push((w.into(), w.into())) }
        if v.len() == 200 { break }
    }
    v
}
fn entity(e: &str) -> Option<char> {
    if let Some(n) = e.strip_prefix('#') { return char::from_u32(if let Some(h) = n.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok()? } else { n.parse().ok()? }).map(|c| if c == '\u{a0}' { ' ' } else { c }) }
    Some(match e { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ', "auml" => 'ä', "ouml" => 'ö', "uuml" => 'ü', "Auml" => 'Ä', "Ouml" => 'Ö', "Uuml" => 'Ü', "szlig" => 'ß', "euro" => '€', "pound" => '£', "copy" => '©', "reg" => '®', "trade" => '™', "hellip" => '…', "ndash" => '–', "mdash" => '—', "lsquo" => '‘', "rsquo" => '’', "ldquo" => '“', "rdquo" => '”', "bdquo" => '„', "laquo" => '«', "raquo" => '»', "bull" => '•', "middot" => '·', "eacute" => 'é', "egrave" => 'è', "agrave" => 'à', "ccedil" => 'ç', "ecirc" => 'ê', "ntilde" => 'ñ', "oacute" => 'ó', "aacute" => 'á', "iacute" => 'í', "uacute" => 'ú', "deg" => '°', "times" => '×', "zwnj" | "zwj" | "shy" => '\u{200b}', _ => return None })
}
/// What a page says, without what it does: words, links, and how many pictures it wanted from elsewhere.
fn plain(h: &str) -> (String, Vec<(String, String)>, usize) {
    let mut o = String::new();
    let mut links = vec![];
    let mut far = 0;
    let mut open: Option<(String, usize)> = None;
    let mut r = h;
    let gap = |o: &mut String, n: usize| { while o.ends_with(' ') { o.pop(); } let have = o.chars().rev().take_while(|c| *c == '\n').count(); if !o.is_empty() { for _ in have..n { o.push('\n') } } };
    while !r.is_empty() {
        if let Some(t) = r.strip_prefix('<') {
            if let Some(c) = t.strip_prefix("!--") { r = c.find("-->").map_or("", |i| &c[i + 3..]); continue }
            // the end of the tag, not a > inside of what is quoted
            let mut q = None;
            let e = t.char_indices().find(|(_, c)| { match (q, c) { (None, '"' | '\'') => q = Some(*c), (Some(x), c) if x == *c => q = None, (None, '>') => return true, _ => {} } false }).map_or(t.len(), |x| x.0);
            let tag = &t[..e];
            r = t.get(e + 1..).unwrap_or("");
            let close = tag.starts_with('/');
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
            let attr = |k: &str| {
                let l = tag.to_ascii_lowercase();
                let mut at = 0;
                while let Some(i) = l[at..].find(k).map(|i| at + i) {
                    at = i + k.len();
                    if i > 0 && l.as_bytes()[i - 1].is_ascii_whitespace() {
                        if let Some(v) = tag[at..].trim_start().strip_prefix('=') {
                            let v = v.trim_start();
                            return Some(match v.chars().next() { Some(q @ ('"' | '\'')) => v[1..].split(q).next().unwrap_or("").to_string(), _ => v.split_whitespace().next().unwrap_or("").to_string() });
                        }
                    }
                }
                None
            };
            match name.as_str() {
                "style" | "script" | "head" | "title" if !close => { let end = format!("</{name}"); r = r.to_ascii_lowercase().find(&end).map_or("", |i| &r[i..]) }
                "br" => { while o.ends_with(' ') { o.pop(); } o.push('\n') }
                "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "table" | "ul" | "ol" | "blockquote" => gap(&mut o, 2),
                "div" | "tr" | "section" | "article" | "header" | "footer" | "center" => gap(&mut o, 1),
                "li" if !close => { gap(&mut o, 1); o += "•  " }
                "hr" => { gap(&mut o, 2); o += "―――"; gap(&mut o, 2) }
                "td" | "th" if close => if !o.ends_with([' ', '\n']) { o.push(' ') },
                "img" => if attr("src").is_some_and(|s| s.starts_with("http")) { far += 1 },
                "a" => {
                    if let Some((u, at)) = open.take() {
                        let t = o.get(at..).unwrap_or("").trim().to_string();
                        if !t.is_empty() && links.len() < 200 { links.push((t, u)) }
                    }
                    if !close { open = attr("href").map(|u| text(&u)).filter(|u| ["http://", "https://", "mailto:"].iter().any(|p| u.starts_with(p))).map(|u| (u, o.len())) }
                }
                _ => {}
            }
            continue;
        }
        let e = r.find('<').unwrap_or(r.len());
        for c in text(&r[..e]).chars() {
            match c {
                '\u{200b}' | '\u{200c}' | '\u{feff}' | '\u{34f}' | '\u{ad}' => {}
                c if c.is_whitespace() => if !o.is_empty() && !o.ends_with([' ', '\n']) { o.push(' ') },
                c => o.push(c),
            }
        }
        r = &r[e..]
    }
    // letters full of tables leave holes
    while o.contains("\n\n\n") { o = o.replace("\n\n\n", "\n\n") }
    (o.trim().into(), links, far)
}
fn text(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(i) = r.find('&') {
        o += &r[..i];
        r = &r[i + 1..];
        match r.find(';').filter(|e| *e < 12).and_then(|e| Some((entity(&r[..e])?, e))) { Some((c, e)) => { o.push(c); r = &r[e + 1..] } None => o.push('&') }
    }
    o + r
}

// ---------------------------------------------------------------- writing

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Draft {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub title: String,
    pub text: String,
    /// The one it answers: its number, and those before
    pub reply: String,
    pub refs: String,
    pub clips: Vec<(String, Vec<u8>)>,
}
/// A line above the letter, in plain letters only, so every server understands it.
fn plainly(s: &str) -> String {
    use base64::Engine;
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    if s.is_ascii() { return s }
    let mut v = vec![];
    let mut cur = String::new();
    for c in s.chars() { if cur.len() + c.len_utf8() > 42 { v.push(std::mem::take(&mut cur)) } cur.push(c) }
    v.push(cur);
    v.iter().map(|w| format!("=?utf-8?B?{}?=", base64::engine::general_purpose::STANDARD.encode(w))).collect::<Vec<_>>().join("\r\n ")
}
fn named(l: &[(String, String)]) -> String {
    l.iter().map(|(n, a)| if n.is_empty() { a.clone() } else if n.is_ascii() { format!("\"{}\" <{a}>", n.replace(['"', '\\'], "")) } else { format!("{} <{a}>", plainly(n)) }).collect::<Vec<_>>().join(",\r\n ")
}
fn coded(b: &[u8]) -> String {
    use base64::Engine;
    let s = base64::engine::general_purpose::STANDARD.encode(b);
    s.as_bytes().chunks(76).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("\r\n")
}
/// The letter as it travels. Who gets a hidden copy isn't in it.
pub fn write(a: &Account, d: &Draft, at: i64, zone: i32, luck: &str) -> Vec<u8> {
    let when = chrono::DateTime::from_timestamp(at, 0).unwrap_or_default().with_timezone(&chrono::FixedOffset::east_opt(zone).unwrap_or(chrono::FixedOffset::east_opt(0).unwrap()));
    let host = a.mail.rsplit('@').next().unwrap_or("localhost");
    let mut h = format!("From: {}\r\nTo: {}\r\n", named(&[(a.name.clone(), a.mail.clone())]), named(&people(&d.to)));
    if !people(&d.cc).is_empty() { h += &format!("Cc: {}\r\n", named(&people(&d.cc))) }
    h += &format!("Subject: {}\r\nDate: {}\r\nMessage-ID: <{luck}@{host}>\r\n", plainly(&d.title), when.format("%a, %d %b %Y %H:%M:%S %z"));
    let clean = |s: &str| s.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect::<String>();
    if !d.reply.is_empty() { h += &format!("In-Reply-To: {}\r\nReferences: {}\r\n", clean(&d.reply), clean(&format!("{} {}", d.refs, d.reply)).split_whitespace().collect::<Vec<_>>().join("\r\n ")) }
    h += "MIME-Version: 1.0\r\nUser-Agent: Simple Mail\r\n";
    let body = format!("Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n", coded(d.text.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes()));
    if d.clips.is_empty() {
        h.push_str(&body);
        return h.into_bytes();
    }
    let cut = format!("part-{luck}");
    h += &format!("Content-Type: multipart/mixed; boundary=\"{cut}\"\r\n\r\n--{cut}\r\n{body}");
    for (n, b) in &d.clips {
        let n = tidy(n);
        let name = if n.is_ascii() { format!("filename=\"{n}\"") } else { format!("filename*=utf-8''{}", n.bytes().map(|b| if b.is_ascii_alphanumeric() || b".-_".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()) };
        h += &format!("--{cut}\r\nContent-Type: application/octet-stream\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment;\r\n {name}\r\n\r\n{}\r\n", coded(b))
    }
    h += format!("--{cut}--\r\n").as_str();
    h.into_bytes()
}
struct Smtp {
    l: Line,
}
impl Smtp {
    /// The answer to what was sent: its number, and all of its lines.
    fn say(&mut self, what: &str) -> Res<(u16, String)> {
        if !what.is_empty() { self.l.put(format!("{what}\r\n").as_bytes())? }
        let mut t = String::new();
        loop {
            let l = String::from_utf8_lossy(&self.l.line()?).into_owned();
            let n = l.get(..3).and_then(|n| n.parse().ok()).ok_or("The mail server sent something odd.")?;
            t += l.get(4..).unwrap_or("");
            t.push('\n');
            if l.as_bytes().get(3) != Some(&b'-') { return Ok((n, t)) }
        }
    }
    fn post(&mut self, a: &Account, word: &str, to: &[String], letter: &[u8]) -> Res<()> {
        use base64::Engine;
        let p = base64::engine::general_purpose::STANDARD.encode(format!("\0{}\0{word}", a.mail));
        if self.say(&format!("AUTH PLAIN {p}"))?.0 != 235 { return Err("Name or password weren't accepted for sending.".into()) }
        let (n, t) = self.say(&format!("MAIL FROM:<{}>", a.mail))?;
        if n != 250 { return Err(format!("The server doesn't take letters from you: {}", t.trim())) }
        for r in to {
            let (n, t) = self.say(&format!("RCPT TO:<{r}>"))?;
            if !matches!(n, 250 | 251) { return Err(format!("{r} wasn't accepted: {}", t.trim())) }
        }
        if self.say("DATA")?.0 != 354 { return Err("The server didn't take the letter.".into()) }
        // a line with a dot alone would end it
        let mut b = Vec::with_capacity(letter.len() + 64);
        for l in letter.split_inclusive(|c| *c == b'\n') { if l.starts_with(b".") { b.push(b'.') } b.extend_from_slice(l) }
        if !b.ends_with(b"\r\n") { b.extend_from_slice(b"\r\n") }
        self.l.put(&b)?;
        let (n, t) = self.say(".")?;
        if n != 250 { return Err(format!("The letter wasn't sent: {}", t.trim())) }
        let _ = self.say("QUIT");
        Ok(())
    }
}
/// Everybody who gets it, hidden copies too.
pub fn all(d: &Draft) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for (_, a) in [&d.to, &d.cc, &d.bcc].iter().flat_map(|s| people(s)) { if !v.contains(&a) && a.is_ascii() && !a.contains(['<', '>']) { v.push(a) } }
    v
}
#[cfg(any(windows, target_os = "macos"))]
pub fn post(a: &Account, word: &str, to: &[String], letter: &[u8]) -> Res<()> {
    let (h, p) = split(&a.smtp, 465);
    let s = dial(&h, p)?;
    if p != 465 {
        // starts in the open and locks before anything is said; without the lock there is no letter
        let c = s.try_clone().map_err(|e| e.to_string())?;
        let mut o = Smtp { l: Line::new(Box::new(c)) };
        o.say("")?;
        o.say("EHLO simpleos")?;
        if o.say("STARTTLS")?.0 != 220 { return Err("This server doesn't lock the connection, so nothing was sent.".into()) }
        let mut o = Smtp { l: Line::new(wrap(&h, s)?) };
        o.say("EHLO simpleos")?;
        return o.post(a, word, to, letter);
    }
    let mut o = Smtp { l: Line::new(wrap(&h, s)?) };
    o.say("")?;
    o.say("EHLO simpleos")?;
    o.post(a, word, to, letter)
}
#[cfg(not(any(windows, target_os = "macos")))]
pub fn post(_: &Account, _: &str, _: &[String], _: &[u8]) -> Res<()> {
    let _ = Smtp::post;
    Err(OFF.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A server that says what it was told to, and remembers what it heard.
    struct Play(std::io::Cursor<Vec<u8>>, std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl Read for Play { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = b.len().min(7); self.0.read(&mut b[..n]) } }
    impl Write for Play { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.1.lock().unwrap().extend_from_slice(b); Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
    fn play(s: &str) -> (Box<dyn Wire>, std::sync::Arc<std::sync::Mutex<Vec<u8>>>) {
        let h = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        (Box::new(Play(std::io::Cursor::new(s.replace('\n', "\r\n").into_bytes()), h.clone())), h)
    }
    #[test]
    fn talks_to_a_mailbox() {
        let head = "From: =?utf-8?Q?J=C3=BCrgen_M?= <jm@example.com>\r\nSubject: =?utf-8?B?R3LDvMOfZQ==?=\r\n =?utf-8?Q?_aus_K=C3=B6ln?=\r\nTo: me@example.com\r\nDate: Tue, 29 Dec 2026 18:00:00 +0100\r\nMessage-ID: <a@b>\r\n\r\n";
        let (w, said) = play(&format!("* OK hello\ns1 OK in\n* CAPABILITY IMAP4rev1 MOVE UIDPLUS\ns2 OK done\n* LIST (\\HasNoChildren) \"/\" \"INBOX\"\n* LIST (\\HasNoChildren \\Drafts) \"/\" \"Entw&APw-rfe\"\n* LIST (\\Noselect) \"/\" \"[Gmail]\"\n* LIST (\\HasNoChildren) \"/\" \"[Gmail]/Tom & Jerry\"\n* LIST (\\Trash) \"/\" {{4}}\nBin1\ns3 OK done\n* FLAGS (\\Seen)\n* 2 EXISTS\ns4 OK [READ-WRITE] done\n* 2 FETCH (UID 77 FLAGS (\\Seen \\Flagged) INTERNALDATE \"29-Dec-2026 17:00:05 +0000\" BODYSTRUCTURE ((\"text\" \"plain\" NIL NIL NIL \"7bit\" 5 1)(\"image\" \"png\" NIL NIL NIL \"base64\" 90 NIL (\"attachment\" (\"filename\" \"a (1).png\")) NIL) \"mixed\") BODY[HEADER.FIELDS (FROM TO CC)] {{{}}}\n{})\ns5 OK done\ns6 NO not there\n", head.len(), head.replace("\r\n", "\n")));
        let mut i = Imap::over(w).unwrap();
        i.enter("me@example.com", "se\"cret").unwrap();
        let f = i.folders().unwrap();
        assert_eq!(f.iter().map(|f| (f.name.as_str(), f.kind)).collect::<Vec<_>>(), [("Inbox", Kind::Inbox), ("Entwürfe", Kind::Drafts), ("Bin1", Kind::Bin), ("Tom & Jerry", Kind::Other)]);
        assert_eq!(i.select("INBOX").unwrap(), 2);
        let h = i.heads(1, 2).unwrap().remove(0);
        assert_eq!((h.uid, h.from.0.as_str(), h.title.as_str(), h.seen, h.star, h.clip, h.at), (77, "Jürgen M", "Grüße aus Köln", true, true, true, 1_798_563_600));
        assert_eq!(i.shift(77, "x").unwrap_err(), "not there");
        let s = String::from_utf8(said.lock().unwrap().clone()).unwrap();
        assert!(s.starts_with("s1 LOGIN \"me@example.com\" \"se\\\"cret\"\r\n") && s.ends_with("s6 UID MOVE 77 \"x\"\r\n"), "{s}");
    }
    #[test]
    fn reads_letters() {
        let l = read(b"Content-Type: multipart/mixed; boundary=\"x\"\r\n\r\n--x\r\nContent-Type: multipart/alternative; boundary=y\r\n\r\n--y\r\nContent-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nSch=F6ne Gr=FC=\r\n=DFe, https://a.example/x.\r\n--y\r\nContent-Type: text/html\r\n\r\n<p>no<img src=\"https://spy.example/1.gif\"></p>\r\n--y--\r\n--x\r\nContent-Type: image/png\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename*0*=utf-8''B%C3%A4r; filename*1=\".png\"\r\n\r\niVBO\r\nRw==\r\n--x--\r\n");
        assert_eq!((l.text.as_str(), l.links[0].1.as_str(), l.far), ("Schöne Grüße, https://a.example/x.", "https://a.example/x", 1));
        assert_eq!((l.clips[0].name.as_str(), &l.clips[0].bytes[..]), ("Bär.png", &b"\x89PNG"[..]));
        let l = read("Content-Type: text/html; charset=utf-8\n\n<html><head><style>p{color:red}</style></head><body><h1>Hi&nbsp;Sam</h1><p>Your order <a href='https://shop.example/?a=1&amp;b=2'>is <b>here</b></a>.<br>Bye</p><ul><li>one<li>two</ul><script>evil('<p>')</script><a href=\"javascript:x()\">no</a></body></html>".as_bytes());
        assert_eq!((l.text.as_str(), l.links), ("Hi Sam\n\nYour order is here.\nBye\n\n•  one\n•  two\n\nno", vec![("is here".to_string(), "https://shop.example/?a=1&b=2".to_string())]));
        // nothing breaks it
        for b in [&b""[..], b"\n", b"Content-Type: multipart/mixed; boundary=\n\n--", b"Content-Type: multipart/mixed; boundary=a\n\n--a\n--a\n", b"a: =?utf-8?B?", b"Content-Type: text/html\n\n<a href=<<<&#xffffffff;&;", "Content-Type: text/html\n\n<ü ä='>".as_bytes()] { read(b); }
        for (a, b) in [("..\\..\\evil.exe", "evil.exe"), ("a\u{202e}gpj.exe", "a_gpj.exe"), ("", "Attachment"), ("x:y?.txt", "x_y_.txt")] { assert_eq!(tidy(a), b) }
        assert_eq!(people("\"Lee, Ann\" <ann@example.com>, bob@example.com; broken, =?utf-8?Q?=C3=96?= <o@example.com>"), [("Lee, Ann".into(), "ann@example.com".into()), (String::new(), "bob@example.com".into()), ("Ö".into(), "o@example.com".into())]);
    }
    #[test]
    fn a_letter_in_short() {
        let t = "Hi Sam,\n\nthe weather looks fine for Saturday. Did you see the film? We could take the boat at 10:30 and have lunch on the island. The boat leaves from the old harbor. Mr. Lee says hello.\n\nOn May 2, 2026, Sam wrote:\n> The boat is late. The boat is late again.\n";
        let d = digest(t);
        assert_eq!(d.len(), 3, "{d:?}");
        assert!(d.iter().any(|s| s.contains("10:30")) && !d.iter().any(|s| s.contains("late")), "{d:?}");
        assert!(digest("Thanks!").is_empty());
        assert_eq!(start("> old\n\nHello   there,\nhow are\nyou?\nhttps://x.example/1"), "Hello there, how are you?");
    }
    #[test]
    fn writes_letters_and_sends_them() {
        let a = Account { name: "Zoë".into(), mail: "zoe@example.com".into(), ..Default::default() };
        let d = Draft { to: "Ann <ann@example.com>".into(), bcc: "secret@example.com, ann@example.com".into(), title: "Grüße\r\nBcc: x@evil.example".into(), text: "Hallo\n.\nÄ".into(), reply: "<1@x>".into(), clips: vec![("Bär.txt".into(), b"honey".to_vec())], ..Default::default() };
        assert_eq!(all(&d), ["ann@example.com", "secret@example.com"]);
        let b = write(&a, &d, 1_798_563_600, 3600, "abc");
        let (h, _) = headers(&b);
        let get = |n: &str| h.iter().find(|x| x.0 == n).map(|x| words(&x.1));
        assert_eq!((get("subject").unwrap().as_str(), get("bcc"), get("date").unwrap().as_str(), get("in-reply-to").unwrap().as_str()), ("GrüßeBcc: x@evil.example", None, "Tue, 29 Dec 2026 18:00:00 +0100", "<1@x>"));
        let l = read(&b);
        assert_eq!((l.text.as_str(), l.clips[0].name.as_str(), &l.clips[0].bytes[..]), ("Hallo\n.\nÄ", "Bär.txt", &b"honey"[..]));
        let (w, said) = play("235 in\n250 ok\n250 ok\n250-more\n250 ok\n354 go\n250 sent\n221 bye\n");
        Smtp { l: Line::new(w) }.post(&a, "pw", &all(&d), b"Subject: x\r\n\r\n.dot\r\nend").unwrap();
        let s = String::from_utf8(said.lock().unwrap().clone()).unwrap();
        assert!(s.contains("\r\n..dot\r\nend\r\n.\r\n") && s.contains("RCPT TO:<secret@example.com>"), "{s}");
        assert!(guess("me@gmail.com").unwrap().2.contains("app password") && guess("me@firm.example").unwrap().0 == "imap.firm.example:993" && guess("me").is_none());
    }
}
