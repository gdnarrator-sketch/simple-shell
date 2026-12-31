//! Simple Drive: one folder that is the same on all of a person's PCs.
//!
//! It works with one folder of its own and never touches Desktop, Documents or Pictures. Files are always really
//! there, whole, on every PC. Everything is locked on this PC before it leaves, names included, so whoever keeps the
//! storage sees numbers and nothing else. What is deleted waits in a bin for thirty days on every PC, and when a lot
//! disappears at once nothing is deleted anywhere before the person says so.
use chacha20::cipher::{KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub type Res<T> = Result<T, String>;
pub type Key = [u8; 32];
/// Files travel in parts of this size.
const PART: usize = 4 << 20;
/// Our own things inside of the folder: the bin, and what isn't finished yet.
const OWN: &str = ".simple-drive";
const DAY: i64 = 86_400_000;
const KEEP: i64 = 30 * DAY;

// ---------------------------------------------------------------- the lock

fn mac(k: &[u8], parts: &[&[u8]]) -> Key {
    let mut m = Hmac::<Sha256>::new_from_slice(k).expect("any length");
    for p in parts { m.update(p) }
    m.finalize().into_bytes().into()
}
/// Locks `b`. The salt gives each piece keys of its own, so none is ever used twice for different things.
fn lock(k: &Key, salt: &Key, b: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(b.len() + 64);
    v.extend_from_slice(salt);
    v.extend_from_slice(b);
    chacha20::ChaCha20::new(&mac(k, &[b"lock", salt]).into(), &[0u8; 12].into()).apply_keystream(&mut v[32..]);
    let t = mac(&mac(k, &[b"seal", salt]), &[&v]);
    v.extend_from_slice(&t);
    v
}
fn open(k: &Key, b: &[u8]) -> Option<Vec<u8>> {
    let (body, t) = b.split_at_checked(b.len().checked_sub(32)?)?;
    let salt: Key = body.get(..32)?.try_into().ok()?;
    let mut m = Hmac::<Sha256>::new_from_slice(&mac(k, &[b"seal", &salt])).ok()?;
    m.update(body);
    // compares in the same time, whatever is wrong
    m.verify_slice(t).ok()?;
    let mut v = body[32..].to_vec();
    chacha20::ChaCha20::new(&mac(k, &[b"lock", &salt]).into(), &[0u8; 12].into()).apply_keystream(&mut v);
    Some(v)
}
fn random() -> Key {
    let mut k = [0; 32];
    getrandom::getrandom(&mut k).expect("random numbers");
    k
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
const LETTERS: &[u8; 32] = b"ABCDEFGHJKMNPQRSTVWXYZ0123456789";
/// The key as something a person can write down: groups of five, the last letter checks the others.
pub fn code(k: &Key) -> String {
    let mut bits = k.to_vec();
    bits.push(Sha256::digest(k)[0]);
    let mut s = String::new();
    for i in 0..53 {
        let v = (0..5).fold(0u8, |v, b| { let n = i * 5 + b; v << 1 | bits.get(n / 8).map_or(0, |x| x >> (7 - n % 8) & 1) });
        if i > 0 && i % 5 == 0 { s.push('-') }
        s.push(LETTERS[v as usize] as char)
    }
    s
}
pub fn uncode(s: &str) -> Option<Key> {
    let v: Vec<u8> = s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| match c.to_ascii_uppercase() { 'O' => '0', 'I' | 'L' => '1', 'U' => 'V', c => c }).map(|c| LETTERS.iter().position(|l| *l as char == c).map(|p| p as u8)).collect::<Option<_>>()?;
    if v.len() != 53 { return None }
    let mut b = [0u8; 34];
    for (i, x) in v.iter().enumerate() { for j in 0..5 { let n = i * 5 + j; if x >> (4 - j) & 1 == 1 { b[n / 8] |= 1 << (7 - n % 8) } } }
    let k: Key = b[..32].try_into().ok()?;
    // nine bits are left over, eight of them check
    (Sha256::digest(k)[0] == b[32]).then_some(k)
}
pub fn new_key() -> Key {
    random()
}
// ---- for PCs that bring each other up to date by themselves
pub fn prove(k: &Key, parts: &[&[u8]]) -> Key { mac(&mac(k, &[b"peers"]), parts) }
/// The number this PC goes by in the drive.
pub fn who(memory: &Path) -> Option<String> { Some(serde_json::from_slice::<Past>(&std::fs::read(memory).ok()?).ok()?.id).filter(|i| i.len() == 16) }
/// Which pieces are in which files here, and the how-manieth they are.
pub fn holds(memory: &Path) -> HashMap<String, (String, usize)> {
    let p: Past = std::fs::read(memory).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    p.files.into_iter().flat_map(|(n, f)| f.parts.unwrap_or_default().into_iter().enumerate().map(move |(i, x)| (x, (n.clone(), i)))).collect()
}
/// One piece out of a file, if the file is still what it was.
pub fn read_piece(k: &Key, p: &Path, i: usize, n: &str) -> Option<Vec<u8>> {
    use std::io::Seek;
    let mut f = std::fs::File::open(p).ok()?;
    f.seek(std::io::SeekFrom::Start(i as u64 * PART as u64)).ok()?;
    let mut b = vec![];
    f.take(PART as u64).read_to_end(&mut b).ok()?;
    (hex(&mac(k, &[b"name", &Sha256::digest(&b)])) == n).then_some(b)
}
pub fn lock_piece(k: &Key, b: &[u8]) -> Vec<u8> { lock(k, &mac(k, &[b"name", &Sha256::digest(b)]), b) }

// ---------------------------------------------------------------- where it is kept

/// A place that keeps pieces under names. It doesn't have to be trusted.
pub trait Store: Send {
    fn list(&self, under: &str) -> Res<Vec<String>>;
    fn get(&self, name: &str) -> Res<Option<Vec<u8>>>;
    fn put(&self, name: &str, b: &[u8]) -> Res<()>;
    fn del(&self, name: &str) -> Res<()>;
    /// How many other PCs were there just now, where that matters
    fn met(&self) -> Option<usize> { None }
}
/// A folder: a disk that travels along, or a drive in the network.
pub struct Folder(pub PathBuf);
impl Store for Folder {
    fn list(&self, under: &str) -> Res<Vec<String>> {
        if !self.0.is_dir() { return Err("The folder that keeps your files can't be reached.".into()) }
        let Ok(d) = std::fs::read_dir(self.0.join(under)) else { return Ok(vec![]) };
        Ok(d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.ends_with(".part")).map(|n| format!("{under}/{n}")).collect())
    }
    fn get(&self, name: &str) -> Res<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(name)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn put(&self, name: &str, b: &[u8]) -> Res<()> {
        let p = self.0.join(name);
        let t = p.with_extension("part");
        std::fs::create_dir_all(p.parent().unwrap_or(&self.0)).and_then(|_| std::fs::write(&t, b)).and_then(|_| std::fs::rename(&t, &p)).map_err(|e| e.to_string())
    }
    fn del(&self, name: &str) -> Res<()> {
        let _ = std::fs::remove_file(self.0.join(name));
        Ok(())
    }
}
/// Asks a server: method, address, headers, what is sent along. Gives the number of the answer and its content.
pub type Ask = fn(&str, &str, &[(String, String)], &[u8]) -> Res<(u16, Vec<u8>)>;
fn said(n: u16) -> String {
    match n {
        401 | 403 => "The storage refused. Is the name, the password or the key right?".into(),
        404 => "That place doesn't exist on the storage.".into(),
        413 | 507 => "The storage is full.".into(),
        429 | 503 => "The storage is busy. It is tried again soon.".into(),
        n => format!("The storage answered with error {n}."),
    }
}
/// What stands between `<tag>` and its end, whatever stands before a colon in the tag.
fn tags<'a>(x: &'a str, tag: &str) -> Vec<&'a str> {
    let mut v = vec![];
    let mut at = 0;
    while let Some(i) = x[at..].find('<') {
        let s = at + i + 1;
        let Some(e) = x[s..].find('>').map(|e| s + e) else { break };
        at = e + 1;
        let name = x[s..e].split([' ', '/']).next().unwrap_or("");
        if x[s..e].ends_with('/') || name.rsplit(':').next() != Some(tag) { continue }
        if let Some(z) = x[at..].find(&format!("</{name}>")) {
            v.push(&x[at..at + z]);
            at += z
        }
    }
    v
}
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
/// Nextcloud, and most boxes that keep files at home.
pub struct Dav {
    pub url: String,
    pub user: String,
    pub word: String,
    pub ask: Ask,
}
impl Dav {
    fn at(&self, n: &str) -> String {
        format!("{}/{n}", self.url.trim_end_matches('/'))
    }
    fn go(&self, how: &str, n: &str, more: &[(&str, &str)], b: &[u8]) -> Res<(u16, Vec<u8>)> {
        use base64::Engine;
        let mut h = vec![("Authorization".to_string(), format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.user, self.word))))];
        h.extend(more.iter().map(|x| (x.0.to_string(), x.1.to_string())));
        (self.ask)(how, &self.at(n), &h, b)
    }
}
impl Store for Dav {
    fn list(&self, under: &str) -> Res<Vec<String>> {
        let (n, b) = self.go("PROPFIND", &format!("{under}/"), &[("Depth", "1")], b"")?;
        if n == 404 { return Ok(vec![]) }
        if n != 207 { return Err(said(n)) }
        Ok(tags(&String::from_utf8_lossy(&b), "href").into_iter().filter_map(|h| { let h = h.trim(); (!h.ends_with('/')).then(|| h.rsplit('/').next().unwrap_or("").to_string()) }).filter(|n| !n.is_empty() && n != under).map(|n| format!("{under}/{n}")).collect())
    }
    fn get(&self, name: &str) -> Res<Option<Vec<u8>>> {
        match self.go("GET", name, &[], b"")? { (200, b) => Ok(Some(b)), (404, _) => Ok(None), (n, _) => Err(said(n)) }
    }
    fn put(&self, name: &str, b: &[u8]) -> Res<()> {
        let mut r = self.go("PUT", name, &[], b)?.0;
        if matches!(r, 403 | 404 | 409) {
            // the folder isn't there yet
            self.go("MKCOL", "", &[], b"")?;
            if let Some((d, _)) = name.split_once('/') { self.go("MKCOL", &format!("{d}/"), &[], b"")?; }
            r = self.go("PUT", name, &[], b)?.0
        }
        if (200..300).contains(&r) { Ok(()) } else { Err(said(r)) }
    }
    fn del(&self, name: &str) -> Res<()> {
        match self.go("DELETE", name, &[], b"")?.0 { 200..=299 | 404 => Ok(()), n => Err(said(n)) }
    }
}
/// Backblaze B2, Cloudflare R2, Hetzner, Wasabi, a box at home: everything that speaks like Amazon's S3.
pub struct S3 {
    /// "s3.us-west-004.backblazeb2.com"
    pub host: String,
    pub region: String,
    pub bucket: String,
    pub id: String,
    pub secret: String,
    pub ask: Ask,
}
impl S3 {
    /// The headers that prove who asks, as Amazon's Signature Version 4 wants them. `when` is "20130524T000000Z".
    fn sign(&self, how: &str, path: &str, query: &str, b: &[u8], when: &str) -> Vec<(String, String)> {
        let sum = hex(&Sha256::digest(b));
        let day = &when[..8];
        let scope = format!("{day}/{}/s3/aws4_request", self.region);
        let ask = format!("{how}\n{path}\n{query}\nhost:{}\nx-amz-content-sha256:{sum}\nx-amz-date:{when}\n\nhost;x-amz-content-sha256;x-amz-date\n{sum}", self.host);
        let what = format!("AWS4-HMAC-SHA256\n{when}\n{scope}\n{}", hex(&Sha256::digest(ask)));
        let k = [day.as_bytes(), self.region.as_bytes(), b"s3", b"aws4_request"].iter().fold(format!("AWS4{}", self.secret).into_bytes(), |k, p| mac(&k, &[p]).to_vec());
        vec![("x-amz-content-sha256".into(), sum), ("x-amz-date".into(), when.into()), ("Authorization".into(), format!("AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature={}", self.id, hex(&mac(&k, &[what.as_bytes()]))))]
    }
    fn go(&self, how: &str, name: &str, query: &str, b: &[u8]) -> Res<(u16, Vec<u8>)> {
        let path = if name.is_empty() { format!("/{}", self.bucket) } else { format!("/{}/{name}", self.bucket) };
        let h = self.sign(how, &path, query, b, &chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string());
        (self.ask)(how, &format!("https://{}{path}{}{query}", self.host, if query.is_empty() { "" } else { "?" }), &h, b)
    }
}
impl Store for S3 {
    fn list(&self, under: &str) -> Res<Vec<String>> {
        let mut v = vec![];
        let mut next = String::new();
        loop {
            // in the order of the alphabet, as the signature wants it
            let q = if next.is_empty() { format!("list-type=2&prefix={under}%2F") } else { format!("continuation-token={}&list-type=2&prefix={under}%2F", escape(&next)) };
            let (n, b) = self.go("GET", "", &q, b"")?;
            if n != 200 { return Err(said(n)) }
            let x = String::from_utf8_lossy(&b);
            v.extend(tags(&x, "Key").into_iter().map(unescape));
            match tags(&x, "NextContinuationToken").first() { Some(t) if v.len() < 1_000_000 => next = unescape(t), _ => return Ok(v) }
        }
    }
    fn get(&self, name: &str) -> Res<Option<Vec<u8>>> {
        match self.go("GET", name, "", b"")? { (200, b) => Ok(Some(b)), (404, _) => Ok(None), (n, _) => Err(said(n)) }
    }
    fn put(&self, name: &str, b: &[u8]) -> Res<()> {
        match self.go("PUT", name, "", b)?.0 { 200..=299 => Ok(()), n => Err(said(n)) }
    }
    fn del(&self, name: &str) -> Res<()> {
        match self.go("DELETE", name, "", b"")?.0 { 200..=299 | 404 => Ok(()), n => Err(said(n)) }
    }
}
fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// ---------------------------------------------------------------- what is where

/// How a person set it up. Passwords and the key aren't in here; Windows keeps them.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub on: bool,
    pub paused: bool,
    /// The folder on this PC
    pub root: String,
    /// "peer", "folder", "dav" or "s3"
    pub kind: String,
    /// The folder that keeps it, the address, or the host
    pub at: String,
    pub user: String,
    pub region: String,
    pub bucket: String,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Off,
    Paused,
    Busy(usize, usize, String),
    Fine,
    /// So many of so many files are missing: is that right?
    Asks(usize, usize),
    Lost,
    Wrong(String),
}
/// How it stands, for Settings.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stand {
    pub phase: Phase,
    pub files: usize,
    pub bytes: u64,
    pub pcs: Vec<String>,
    /// When it last agreed with the others, in seconds
    pub at: i64,
    pub both: Vec<String>,
    pub binned: usize,
    /// None of the others is on, where they need each other
    pub alone: bool,
}
impl Setup {
    /// What is missing before it can be switched on, in words.
    pub fn lacks(&self, word: &str) -> Option<&'static str> {
        let (at, https) = (self.at.trim(), self.at.trim().starts_with("https://"));
        if self.root.trim().is_empty() { return Some("Choose a folder on this PC.") }
        match self.kind.as_str() {
            "dav" if !https || at.len() < 12 => Some("The address starts with https://"),
            "dav" if self.user.is_empty() || word.is_empty() => Some("Name and password are missing."),
            "s3" if at.is_empty() || at.contains('/') || !at.contains('.') => Some("Enter the endpoint, such as s3.us-west-004.backblazeb2.com"),
            "s3" if self.bucket.is_empty() || self.user.is_empty() || word.is_empty() => Some("Bucket, key ID and key are missing."),
            "dav" | "s3" | "peer" => None,
            _ if at.is_empty() => Some("Choose the disk or network folder that keeps the files."),
            // in itself it would copy forever
            _ if Path::new(at).starts_with(&self.root) || Path::new(&self.root).starts_with(at) => Some("The two folders can't be inside of each other."),
            _ => None,
        }
    }
    pub fn store(&self, word: &str, ask: Ask) -> Box<dyn Store> {
        let at = self.at.trim().to_string();
        match self.kind.as_str() {
            "dav" => Box::new(Dav { url: at, user: self.user.clone(), word: word.into(), ask }),
            "s3" => {
                // most of them say their region in their address
                let r = if self.region.trim().is_empty() { at.split('.').nth(1).filter(|r| r.contains('-')).unwrap_or("auto").to_string() } else { self.region.trim().into() };
                Box::new(S3 { host: at, region: r, bucket: self.bucket.trim().into(), id: self.user.trim().into(), secret: word.trim().into(), ask })
            }
            _ => Box::new(Folder(PathBuf::from(at).join("Simple Drive storage"))),
        }
    }
}

/// A file as it was last left, by whichever PC.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    /// Counts up with every change, on all PCs together
    rev: u64,
    /// The PC that left it so
    by: String,
    size: u64,
    /// When it was changed, in milliseconds
    at: i64,
    /// Its parts, by the numbers they go by. None: deleted
    parts: Option<Vec<String>>,
}
impl File {
    fn beats(&self, o: &File) -> bool {
        (self.rev, &self.by) > (o.rev, &o.by)
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    pc: String,
    files: BTreeMap<String, File>,
}
/// What this PC remembers about the last time.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Past {
    id: String,
    files: BTreeMap<String, File>,
    /// Size and time each file had on this disk
    seen: HashMap<String, (u64, i64)>,
    /// Pieces nobody needs, and since when
    stale: HashMap<String, i64>,
    swept: i64,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Told {
    pub up: usize,
    pub down: usize,
    pub gone: usize,
    pub both: Vec<String>,
    pub files: usize,
    pub bytes: u64,
    pub pcs: Vec<String>,
    pub met: Option<usize>,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Stop {
    /// So many files are missing here at once that it asks first
    Many(usize, usize),
    /// The folder itself is gone
    Lost,
    Other(String),
}
impl From<String> for Stop {
    fn from(s: String) -> Stop {
        Stop::Other(s)
    }
}
pub struct Drive {
    pub root: PathBuf,
    /// Where this PC keeps its memory, outside of the folder
    pub memory: PathBuf,
    pub pc: String,
    pub key: Key,
    pub store: Box<dyn Store>,
}
fn stamp(m: &std::fs::Metadata) -> (u64, i64) {
    (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64))
}
/// Whether a name from another PC may become a file here: inside of the folder, and nothing Windows can't have.
fn fair(p: &str) -> bool {
    !p.is_empty() && p.len() < 900 && p.split('/').all(|s| {
        let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
        !s.is_empty() && s != "." && s != ".." && s != OWN && !s.ends_with(['.', ' ']) && !s.chars().any(|c| c < ' ' || "\\:*?\"<>|".contains(c)) && !(matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()))
    })
}
/// What other programs leave lying around for a moment only.
fn passing(n: &str) -> bool {
    let l = n.to_lowercase();
    l.starts_with("~$") || l.ends_with(".tmp") || l.ends_with(".crdownload") || l.ends_with(".part") || matches!(l.as_str(), "desktop.ini" | "thumbs.db" | ".ds_store")
}
impl Drive {
    fn own(&self) -> PathBuf {
        self.root.join(OWN)
    }
    fn past(&self) -> Past {
        let mut p: Past = std::fs::read(&self.memory).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if p.id.is_empty() { p.id = hex(&random()[..8]) }
        p
    }
    fn remember(&self, p: &Past) -> Res<()> {
        let t = self.memory.with_extension("part");
        serde_json::to_vec(p).map_err(|e| e.to_string()).and_then(|b| std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, &self.memory)).map_err(|e| e.to_string()))
    }
    fn walk(&self, d: &Path, under: &str, v: &mut BTreeMap<String, (u64, i64)>) -> std::io::Result<()> {
        for e in std::fs::read_dir(d)? {
            let e = e?;
            let n = e.file_name().to_string_lossy().into_owned();
            // links could lead anywhere, so they stay on this PC
            let t = e.file_type()?;
            if n == OWN || passing(&n) || t.is_symlink() { continue }
            let p = if under.is_empty() { n } else { format!("{under}/{n}") };
            if t.is_dir() { self.walk(&e.path(), &p, v)? } else if t.is_file() && fair(&p) { v.insert(p, stamp(&e.metadata()?)); }
        }
        Ok(())
    }
    /// The number of a piece. Without the key nobody can tell which file it is from.
    fn number(&self, b: &[u8]) -> Key {
        mac(&self.key, &[b"name", &Sha256::digest(b)])
    }
    /// Sends the parts of a file that the storage doesn't have yet.
    fn send(&self, p: &str, there: &mut BTreeSet<String>, end: &AtomicBool) -> Res<(Vec<String>, u64)> {
        let mut f = std::fs::File::open(self.root.join(p)).map_err(|e| e.to_string())?;
        let (mut v, mut size) = (vec![], 0u64);
        loop {
            if end.load(Relaxed) { return Err("Stopped.".into()) }
            let mut b = Vec::with_capacity(PART.min(1 << 20));
            (&mut f).take(PART as u64).read_to_end(&mut b).map_err(|e| e.to_string())?;
            if b.is_empty() { return Ok((v, size)) }
            size += b.len() as u64;
            let salt = self.number(&b);
            let n = hex(&salt);
            if !there.contains(&n) {
                self.store.put(&format!("o/{n}"), &lock(&self.key, &salt, &b))?;
                there.insert(n.clone());
            }
            v.push(n)
        }
    }
    /// Brings a file here, beside its place first, and checks every part.
    fn fetch(&self, f: &File, end: &AtomicBool) -> Res<PathBuf> {
        let d = self.own().join("coming");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let t = d.join(hex(&random()[..8]));
        let go = || -> Res<()> {
            let mut o = std::fs::File::create(&t).map_err(|e| e.to_string())?;
            let mut size = 0;
            for n in f.parts.iter().flatten() {
                if end.load(Relaxed) { return Err("Stopped.".into()) }
                let b = self.store.get(&format!("o/{n}"))?.ok_or("A part of a file isn't on the storage yet.")?;
                let b = open(&self.key, &b).filter(|b| hex(&self.number(b)) == *n).ok_or("A part of a file is damaged on the storage.")?;
                size += b.len() as u64;
                o.write_all(&b).map_err(|e| e.to_string())?
            }
            if size != f.size { return Err("A file came incomplete.".into()) }
            o.sync_all().map_err(|e| e.to_string())
        };
        go().inspect_err(|_| { let _ = std::fs::remove_file(&t); })?;
        Ok(t)
    }
    /// Puts a file of this PC into the bin of the day.
    fn bin(&self, p: &str, now: i64) -> Res<()> {
        let day = chrono::DateTime::from_timestamp_millis(now).unwrap_or_default().format("%Y-%m-%d").to_string();
        let d = self.own().join("Bin").join(day);
        let to = d.join(p);
        let to = if to.exists() { to.with_file_name(format!("{} {}", hex(&random()[..3]), to.file_name().unwrap_or_default().to_string_lossy())) } else { to };
        std::fs::create_dir_all(to.parent().unwrap_or(&d)).and_then(|_| std::fs::rename(self.root.join(p), &to)).map_err(|e| e.to_string())?;
        // folders that are empty now go too
        let mut e = self.root.join(p);
        while e.pop() && e != self.root && std::fs::remove_dir(&e).is_ok() {}
        Ok(())
    }
    /// Forgets what was here, not the files. The next round takes the storage and this folder as they are and puts them
    /// together: what is missing here comes back, and what others deleted but this PC still has goes back to them.
    pub fn forget(&self) -> Res<()> {
        let mut p = self.past();
        p.files.clear();
        p.seen.clear();
        self.remember(&p)
    }
    /// What waits in the bin: the path inside of it, the size.
    pub fn binned(&self) -> Vec<(String, u64)> {
        let mut v = BTreeMap::new();
        let _ = self.walk(&self.own().join("Bin"), "", &mut v);
        v.into_iter().map(|(p, s)| (p, s.0)).collect()
    }
    /// One round: looks what changed here and elsewhere, and makes both the same. `sure` answers a [`Stop::Many`].
    pub fn sync(&self, now: i64, sure: bool, end: &AtomicBool, tell: &mut dyn FnMut(usize, usize, &str)) -> Result<Told, Stop> {
        if !self.root.is_dir() { return Err(Stop::Lost) }
        let mut past = self.past();
        let mut told = Told::default();
        // ---- what the other PCs say
        let mut all: BTreeMap<String, File> = BTreeMap::new();
        for n in self.store.list("i")? {
            let Some(b) = self.store.get(&n)? else { continue };
            let Some(b) = open(&self.key, &b).and_then(|b| serde_json::from_slice::<Book>(&b).ok()) else {
                return Err(Stop::Other("The storage has files that were locked with another key. Is the code right?".into()));
            };
            if n != format!("i/{}", past.id) { told.pcs.push(b.pc) }
            for (p, f) in b.files {
                if fair(&p) && all.get(&p).is_none_or(|o| f.beats(o)) { all.insert(p, f); }
            }
        }
        for (p, f) in &past.files {
            if all.get(p).is_none_or(|o| f.beats(o)) { all.insert(p.clone(), f.clone()); }
        }
        // ---- what changed here
        let mut here = BTreeMap::new();
        self.walk(&self.root, "", &mut here).map_err(|e| Stop::Other(e.to_string()))?;
        let missing: Vec<String> = past.files.iter().filter(|(p, f)| f.parts.is_some() && !here.contains_key(*p)).map(|x| x.0.clone()).collect();
        let had = past.files.values().filter(|f| f.parts.is_some()).count();
        if !sure && missing.len() > 10 && missing.len() * 3 > had { return Err(Stop::Many(missing.len(), had)) }
        let changed: Vec<String> = here.iter().filter(|(p, s)| past.seen.get(*p) != Some(s)).map(|x| x.0.clone()).collect();
        let mut there: BTreeSet<String> = if changed.is_empty() { BTreeSet::new() } else { self.store.list("o")?.into_iter().filter_map(|n| n.strip_prefix("o/").map(String::from)).collect() };
        let top = |all: &BTreeMap<String, File>, p: &str| all.get(p).map_or(0, |f| f.rev) + 1;
        let mut dirty = false;
        for (i, p) in changed.iter().enumerate() {
            tell(i, changed.len(), p);
            let s = here[p];
            // somebody may still be writing it: the next round takes it
            let Ok((parts, size)) = self.send(p, &mut there, end).inspect_err(|e| if e == "Stopped." { end.store(true, Relaxed) }) else {
                if end.load(Relaxed) { return Err(Stop::Other("Stopped.".into())) }
                // a file that can't be read is one thing, a storage that can't be reached another
                if std::fs::File::open(self.root.join(p)).is_ok() { return Err(Stop::Other("The storage can't be reached. It is tried again soon.".into())) }
                continue;
            };
            if std::fs::metadata(self.root.join(p)).map(|m| stamp(&m)).ok() != Some(s) { continue }
            let was = past.files.get(p);
            let new = all.get(p).filter(|f| was != Some(f));
            let same = |f: &File| f.parts.as_ref() == Some(&parts);
            past.seen.insert(p.clone(), s);
            if all.get(p).is_some_and(|f| same(f)) {
                // the same on both sides already
                past.files.insert(p.clone(), all[p].clone());
                continue;
            }
            let mut p = p.clone();
            if new.is_some_and(|f| f.parts.is_some()) && was.is_none_or(|w| !same(w)) {
                // changed in two places: both stay, this one under a name that says where it is from
                let (d, n) = p.rsplit_once('/').map_or((String::new(), p.as_str()), |x| (format!("{}/", x.0), x.1));
                let (a, e) = n.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or((n, String::new()), |x| (x.0, format!(".{}", x.1)));
                let pc: String = self.pc.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(30).collect();
                let to = (1..).map(|i| format!("{d}{a} (from {}{}){e}", if pc.trim().is_empty() { "this PC" } else { pc.trim() }, if i == 1 { String::new() } else { format!(" {i}") })).find(|t| !self.root.join(t).exists() && !all.contains_key(t)).unwrap();
                if std::fs::rename(self.root.join(&p), self.root.join(&to)).is_err() { continue }
                past.seen.remove(&p);
                here.remove(&p);
                told.both.push(to.clone());
                here.insert(to.clone(), s);
                past.seen.insert(to.clone(), s);
                p = to
            }
            let f = File { rev: top(&all, &p), by: past.id.clone(), size, at: s.1, parts: Some(parts) };
            all.insert(p.clone(), f.clone());
            past.files.insert(p, f);
            told.up += 1;
            dirty = true
        }
        for p in missing {
            // deleted here, unless another PC changed it since: then it comes back
            if all.get(&p) == past.files.get(&p) {
                let f = File { rev: top(&all, &p), by: past.id.clone(), size: 0, at: now, parts: None };
                all.insert(p.clone(), f.clone());
                past.files.insert(p.clone(), f);
                past.seen.remove(&p);
                told.gone += 1;
                dirty = true
            } else {
                past.files.remove(&p);
                past.seen.remove(&p);
            }
        }
        // the parts are there, so now the others may know
        let publish = |past: &Past| -> Res<()> {
            let b = serde_json::to_vec(&Book { pc: self.pc.clone(), files: past.files.clone() }).map_err(|e| e.to_string())?;
            self.store.put(&format!("i/{}", past.id), &lock(&self.key, &random(), &b))
        };
        if dirty {
            publish(&past)?;
            self.remember(&past)?
        }
        // ---- what changed elsewhere
        let come: Vec<(String, File)> = all.iter().filter(|(p, f)| past.files.get(*p) != Some(f)).map(|(p, f)| (p.clone(), f.clone())).collect();
        let lots = come.iter().filter(|(p, f)| f.parts.is_none() && here.contains_key(p)).count();
        let mut wrong = None;
        for (i, (p, f)) in come.iter().enumerate() {
            tell(i, come.len(), p);
            let at = self.root.join(p);
            // touched since we looked: the next round decides
            let now_there = std::fs::metadata(&at).map(|m| stamp(&m)).ok();
            if now_there != past.seen.get(p).copied().filter(|_| now_there.is_some() || !here.contains_key(p)) && now_there.is_some() { continue }
            if f.parts.is_some() {
                let same = past.files.get(p).is_some_and(|o| o.parts == f.parts) && now_there.is_some();
                if !same {
                    let t = match self.fetch(f, end) {
                        Ok(t) => t,
                        Err(e) if e == "Stopped." => { let _ = self.remember(&past); return Err(Stop::Other(e)) }
                        Err(e) => { wrong.get_or_insert(e); continue }
                    };
                    if let Ok(o) = std::fs::File::options().write(true).open(&t) { let _ = o.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(f.at.max(0) as u64)); }
                    // what was here before isn't lost either
                    if now_there.is_some() && self.bin(p, now).is_err() { let _ = std::fs::remove_file(t); continue }
                    if std::fs::create_dir_all(at.parent().unwrap_or(&self.root)).and_then(|_| std::fs::rename(&t, &at)).is_err() { let _ = std::fs::remove_file(t); continue }
                    told.down += 1
                }
                if let Ok(m) = std::fs::metadata(&at) { past.seen.insert(p.clone(), stamp(&m)); }
            } else {
                if now_there.is_some() {
                    if !sure && lots > 10 && lots * 3 > here.len() { self.remember(&past)?; return Err(Stop::Many(lots, here.len())) }
                    if self.bin(p, now).is_err() { continue }
                    told.gone += 1
                }
                past.seen.remove(p);
            }
            past.files.insert(p.clone(), f.clone());
        }
        if !come.is_empty() { publish(&past)? }
        self.sweep(&mut past, &all, now)?;
        self.remember(&past)?;
        told.met = self.store.met();
        told.files = past.files.values().filter(|f| f.parts.is_some()).count();
        told.bytes = past.files.values().map(|f| f.size).sum();
        match wrong { Some(e) => Err(Stop::Other(e)), None => Ok(told) }
    }
    /// Once a day: empties what has waited for thirty days, in the bin and on the storage.
    fn sweep(&self, past: &mut Past, all: &BTreeMap<String, File>, now: i64) -> Res<()> {
        if now - past.swept < DAY { return Ok(()) }
        past.swept = now;
        let old = chrono::DateTime::from_timestamp_millis(now - KEEP).unwrap_or_default().format("%Y-%m-%d").to_string();
        for e in std::fs::read_dir(self.own().join("Bin")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.len() == 10 && n < old { let _ = std::fs::remove_dir_all(e.path()); }
        }
        let _ = std::fs::remove_dir_all(self.own().join("coming"));
        let used: BTreeSet<&String> = all.values().filter_map(|f| f.parts.as_ref()).flatten().collect();
        let there = self.store.list("o")?;
        let mut stale = HashMap::new();
        for n in there {
            let Some(k) = n.strip_prefix("o/").filter(|k| !used.contains(&k.to_string())) else { continue };
            let since = past.stale.get(k).copied().unwrap_or(now);
            if now - since > KEEP { self.store.del(&n)? } else { stale.insert(k.to_string(), since); }
        }
        past.stale = stale;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    #[derive(Clone, Default)]
    struct Shelf(Arc<std::sync::Mutex<BTreeMap<String, Vec<u8>>>>);
    impl Store for Shelf {
        fn list(&self, u: &str) -> Res<Vec<String>> { Ok(self.0.lock().unwrap().keys().filter(|k| k.starts_with(&format!("{u}/"))).cloned().collect()) }
        fn get(&self, n: &str) -> Res<Option<Vec<u8>>> { Ok(self.0.lock().unwrap().get(n).cloned()) }
        fn put(&self, n: &str, b: &[u8]) -> Res<()> { self.0.lock().unwrap().insert(n.into(), b.into()); Ok(()) }
        fn del(&self, n: &str) -> Res<()> { self.0.lock().unwrap().remove(n); Ok(()) }
    }
    struct Pc(Drive);
    impl Pc {
        fn new(n: &str, k: Key, s: &Shelf) -> Pc {
            let d = std::env::temp_dir().join(format!("ss-drive-{}-{n}-{}", std::process::id(), hex(&random()[..4])));
            std::fs::create_dir_all(d.join("f")).unwrap();
            Pc(Drive { root: d.join("f"), memory: d.join("memory.json"), pc: n.into(), key: k, store: Box::new(s.clone()) })
        }
        fn go(&self, t: i64) -> Result<Told, Stop> { self.0.sync(t, false, &AtomicBool::new(false), &mut |_, _, _| {}) }
        fn write(&self, p: &str, b: &[u8]) {
            let p = self.0.root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
            // clocks on some disks are coarse
            std::thread::sleep(std::time::Duration::from_millis(12))
        }
        fn read(&self, p: &str) -> Option<Vec<u8>> { std::fs::read(self.0.root.join(p)).ok() }
        fn del(&self, p: &str) { std::fs::remove_file(self.0.root.join(p)).unwrap() }
    }
    impl Drop for Pc { fn drop(&mut self) { let _ = std::fs::remove_dir_all(self.0.root.parent().unwrap()); } }
    #[test]
    fn the_same_folder_on_two_pcs() {
        let (s, k) = (Shelf::default(), random());
        let (a, b) = (Pc::new("Desk", k, &s), Pc::new("Laptop", k, &s));
        a.write("Trip/Plan.txt", b"by train");
        a.write("big.bin", &vec![7u8; PART + 100]);
        assert_eq!(a.go(1000).unwrap().up, 2);
        let t = b.go(2000).unwrap();
        assert_eq!((t.down, t.files, t.pcs), (2, 2, vec!["Desk".to_string()]));
        assert_eq!((b.read("Trip/Plan.txt").unwrap(), b.read("big.bin").unwrap().len()), (b"by train".to_vec(), PART + 100));
        // nothing to do is nothing done
        assert_eq!((a.go(3000).unwrap(), b.go(3000).unwrap().down), (Told { files: 2, bytes: (PART + 108) as u64, pcs: vec!["Laptop".into()], ..Default::default() }, 0));
        // the storage sees neither names nor words
        for (n, v) in s.0.lock().unwrap().iter() { assert!(!n.contains("Plan") && !v.windows(8).any(|w| w == b"by train" || w == b"Plan.txt")) }
        b.write("Trip/Plan.txt", b"by boat");
        b.go(4000).unwrap();
        a.go(5000).unwrap();
        assert_eq!(a.read("Trip/Plan.txt").unwrap(), b"by boat");
        // the one before waits in the bin
        assert_eq!(a.0.binned().len(), 1);
        a.del("Trip/Plan.txt");
        a.go(6000).unwrap();
        assert_eq!(b.go(7000).unwrap().gone, 1);
        assert!(b.read("Trip/Plan.txt").is_none() && b.0.binned().iter().any(|x| x.0.ends_with("Trip/Plan.txt")) && !b.0.root.join("Trip").exists());
        // and comes back when it is written again
        b.write("Trip/Plan.txt", b"on foot");
        b.go(8000).unwrap();
        a.go(9000).unwrap();
        assert_eq!(a.read("Trip/Plan.txt").unwrap(), b"on foot");
    }
    #[test]
    fn two_changes_at_once_both_stay() {
        let (s, k) = (Shelf::default(), random());
        let (a, b) = (Pc::new("Desk", k, &s), Pc::new("Laptop", k, &s));
        a.write("notes.txt", b"one");
        a.go(1).unwrap();
        b.go(2).unwrap();
        a.write("notes.txt", b"from the desk");
        b.write("notes.txt", b"from the couch");
        a.go(3).unwrap();
        assert_eq!(b.go(4).unwrap().both, ["notes (from Laptop).txt"]);
        a.go(5).unwrap();
        b.go(6).unwrap();
        for p in [&a, &b] { assert_eq!((p.read("notes.txt").unwrap(), p.read("notes (from Laptop).txt").unwrap()), (b"from the desk".to_vec(), b"from the couch".to_vec())) }
        // changed there, deleted here: the change wins
        a.write("notes.txt", b"newer");
        b.del("notes.txt");
        a.go(7).unwrap();
        b.go(8).unwrap();
        assert_eq!(b.read("notes.txt").unwrap(), b"newer");
    }
    #[test]
    fn a_lost_folder_deletes_nothing() {
        let (s, k) = (Shelf::default(), random());
        let (a, b) = (Pc::new("Desk", k, &s), Pc::new("Laptop", k, &s));
        for i in 0..30 { a.write(&format!("{i}.txt"), format!("{i}").as_bytes()) }
        a.go(1).unwrap();
        b.go(2).unwrap();
        for i in 0..25 { a.del(&format!("{i}.txt")) }
        assert_eq!(a.go(3), Err(Stop::Many(25, 30)));
        assert_eq!(b.go(4).unwrap().files, 30);
        // "bring them back"
        a.0.forget().unwrap();
        assert_eq!((a.go(5).unwrap().down, a.read("3.txt")), (25, Some(b"3".to_vec())));
        for i in 0..25 { a.del(&format!("{i}.txt")) }
        assert_eq!(a.go(5), Err(Stop::Many(25, 30)));
        // "yes, delete them", and the other PC wants to keep them
        assert_eq!(a.0.sync(5, true, &AtomicBool::new(false), &mut |_, _, _| {}).unwrap().gone, 25);
        assert_eq!(b.go(6), Err(Stop::Many(25, 30)));
        b.0.forget().unwrap();
        assert_eq!((b.go(7).unwrap().files, b.go(8).unwrap().files, a.go(9).unwrap().down), (30, 30, 25));
        std::fs::remove_dir_all(&a.0.root).unwrap();
        assert_eq!(a.go(7), Err(Stop::Lost));
    }
    #[test]
    fn a_new_pc_with_files_of_its_own_loses_none() {
        let (s, k) = (Shelf::default(), random());
        let (a, b) = (Pc::new("Desk", k, &s), Pc::new("Laptop", k, &s));
        a.write("same.txt", b"same");
        a.write("list.txt", b"desk");
        a.go(1).unwrap();
        b.write("same.txt", b"same");
        b.write("list.txt", b"laptop");
        b.write("mine.txt", b"mine");
        b.go(2).unwrap();
        a.go(3).unwrap();
        for p in [&a, &b] { assert_eq!([p.read("same.txt"), p.read("list.txt"), p.read("list (from Laptop).txt"), p.read("mine.txt")].map(|x| x.unwrap()), [b"same".to_vec(), b"desk".to_vec(), b"laptop".to_vec(), b"mine".to_vec()]) }
        // another key can't get in
        let c = Pc::new("Stranger", random(), &s);
        assert!(matches!(c.go(4), Err(Stop::Other(e)) if e.contains("code")));
    }
    #[test]
    fn old_pieces_are_swept_after_a_month() {
        let s = Shelf::default();
        let a = Pc::new("Desk", random(), &s);
        a.write("a.txt", b"first");
        a.go(DAY).unwrap();
        a.write("a.txt", b"second");
        a.go(2 * DAY).unwrap();
        let n = || s.0.lock().unwrap().keys().filter(|k| k.starts_with("o/")).count();
        a.go(3 * DAY + 5).unwrap();
        assert_eq!(n(), 2);
        a.go(40 * DAY).unwrap();
        assert_eq!((n(), a.read("a.txt").unwrap()), (1, b"second".to_vec()));
    }
    #[test]
    fn codes_and_names() {
        let k = random();
        let c = code(&k);
        assert_eq!((uncode(&c), uncode(&c.to_lowercase().replace('-', " "))), (Some(k), Some(k)));
        let mut w: Vec<char> = c.chars().collect();
        w[3] = if w[3] == 'A' { 'B' } else { 'A' };
        assert!(uncode(&w.iter().collect::<String>()).is_none() && uncode("no").is_none());
        for p in ["../x", "a/../../b", "C:/x", "a\\b", "con.txt", "a/", "", "x.", ".simple-drive/Bin", "a:b"] { assert!(!fair(p), "{p}") }
        assert!(fair("Ordner/Ünï cödé (1).txt"));
        let b = lock(&k, &random(), b"words");
        let mut x = b.clone();
        x[40] ^= 1;
        assert_eq!((open(&k, &b), open(&k, &x), open(&k, b"short")), (Some(b"words".to_vec()), None, None));
    }
    /// Amazon's own example, from the pages about Signature Version 4.
    #[test]
    fn signs_like_amazon() {
        fn no(_: &str, _: &str, _: &[(String, String)], _: &[u8]) -> Res<(u16, Vec<u8>)> { Err("no".into()) }
        let s = S3 { host: "examplebucket.s3.amazonaws.com".into(), region: "us-east-1".into(), bucket: String::new(), id: "AKIAIOSFODNN7EXAMPLE".into(), secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(), ask: no };
        let h = s.sign("GET", "/", "max-keys=2&prefix=J", b"", "20130524T000000Z");
        assert!(h[2].1.ends_with("Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"), "{}", h[2].1);
        let x = r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/Drive/o/</d:href></d:response><d:response><d:href>/dav/Drive/o/ab12</d:href><d:x/></d:response></d:multistatus>"#;
        assert_eq!(tags(x, "href"), ["/dav/Drive/o/", "/dav/Drive/o/ab12"]);
        assert_eq!(tags("<R><Key>o/1</Key><Key>a&amp;b</Key><NextContinuationToken/></R>", "Key").into_iter().map(unescape).collect::<Vec<_>>(), ["o/1", "a&b"]);
    }
}
