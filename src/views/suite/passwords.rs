//! Passwords: a locked list of logins, strong new ones, and the codes of two-step sign-in. The file is sealed with a
//! key that Windows keeps for this account; Windows Hello or the PIN opens the window. Nothing leaves this PC.
use super::*;
use crate::sender::crypt::{random, seal, unseal, Key as Seal};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Login {
    pub id: u64,
    pub name: String,
    pub user: String,
    pub pass: String,
    pub site: String,
    pub note: String,
    /// The secret behind the six digits
    pub otp: String,
    pub star: bool,
    pub at: i64,
}
// never into a log or a report of what went wrong
impl std::fmt::Debug for Login { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Login {}", self.id) } }
fn file() -> PathBuf { folder().join("passwords.vault") }
/// The key, made the first time. None when Windows doesn't give it out, so nothing is overwritten.
fn key() -> Option<Seal> {
    if let Some(k) = crate::vault::get("passwords") { return k.try_into().ok() }
    if file().exists() { return None }
    let k: Seal = random();
    crate::vault::put("passwords", &k).then_some(k)
}
fn read() -> Result<Vec<Login>, &'static str> {
    let k = key().ok_or("Windows doesn't have the key for these passwords any more. That happens after Windows was set up anew. A locked copy, if you made one, still opens.")?;
    let Ok(b) = std::fs::read(file()) else { return Ok(vec![]) };
    unseal(&k, &b).and_then(|b| serde_json::from_slice(&b).ok()).ok_or("The file with your passwords is damaged. The one before it is kept beside it, with the ending .old.")
}
fn write(l: &[Login]) -> bool {
    let (Some(k), Ok(b)) = (key(), serde_json::to_vec(l)) else { return false };
    let t = file().with_extension("new");
    if std::fs::write(&t, seal(&k, &b)).is_err() { return false }
    let _ = std::fs::rename(file(), file().with_extension("old"));
    std::fs::rename(t, file()).is_ok()
}
/// Letters and numbers that can be told apart, in groups, or everything mixed.
pub fn fresh_one(len: usize, signs: bool) -> String {
    const EASY: &[u8] = b"abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    const ALL: &[u8] = b"abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!#$%&*+-=?@_";
    let set = if signs { ALL } else { EASY };
    loop {
        let mut s = String::new();
        while s.len() < len {
            for b in random::<64>() {
                // numbers that would favor the first letters are left out
                if (b as usize) < 256 / set.len() * set.len() && s.len() < len { if !signs && len >= 12 && s.len() % 7 == 6 { s.push('-') } if s.len() < len { s.push(set[b as usize % set.len()] as char) } }
            }
        }
        let has = |f: fn(char) -> bool| s.chars().any(f);
        if len < 8 || has(|c| c.is_ascii_lowercase()) && has(|c| c.is_ascii_uppercase()) && has(|c| c.is_ascii_digit()) && !s.ends_with('-') && (!signs || has(|c| c.is_ascii_punctuation())) { return s }
    }
}
/// 0 weak, 1 fair, 2 strong
pub fn strength(p: &str) -> u8 {
    let kinds = [p.chars().any(|c| c.is_ascii_lowercase()), p.chars().any(|c| c.is_ascii_uppercase()), p.chars().any(|c| c.is_ascii_digit()), p.chars().any(|c| !c.is_ascii_alphanumeric())].iter().filter(|b| **b).count();
    let mut l: Vec<char> = p.to_lowercase().chars().collect();
    l.sort();
    l.dedup();
    let low = p.to_lowercase();
    let known = ["password", "passwort", "123456", "qwerty", "letmein", "iloveyou", "admin", "welcome", "abc123", "monkey", "dragon"].iter().any(|k| low.contains(k));
    if known || p.chars().count() < 9 || l.len() < 6 { 0 } else if p.chars().count() < 12 || kinds < 3 && p.chars().count() < 18 { 1 } else { 2 }
}
/// The secret in whatever was pasted: the address behind the square code, or the letters under it.
pub fn secret_of(s: &str) -> Option<Vec<u8>> {
    let s = if let Some(q) = s.trim().strip_prefix("otpauth://totp/") { q.split_once('?')?.1.split('&').find_map(|p| p.strip_prefix("secret="))?.to_string() } else { s.to_string() };
    let (mut bits, mut n, mut out) = (0u32, 0, vec![]);
    for c in s.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '=') {
        let v = match c.to_ascii_uppercase() { c @ 'A'..='Z' => c as u32 - 65, c @ '2'..='7' => c as u32 - 50 + 26, _ => return None };
        (bits, n) = (bits << 5 | v, n + 5);
        if n >= 8 { n -= 8; out.push((bits >> n) as u8); bits &= (1 << n) - 1 }
    }
    (out.len() >= 5).then_some(out)
}
/// The six digits for a moment, in seconds.
pub fn digits(secret: &[u8], at: i64) -> String {
    use hmac::{Hmac, Mac};
    let mut m = <Hmac<sha1::Sha1> as Mac>::new_from_slice(secret).expect("any length is fine");
    m.update(&((at / 30) as u64).to_be_bytes());
    let h = m.finalize().into_bytes();
    let o = (h[19] & 15) as usize;
    format!("{:06}", (u32::from_be_bytes([h[o], h[o + 1], h[o + 2], h[o + 3]]) & 0x7fff_ffff) % 1_000_000)
}
/// The lists other managers and browsers export.
pub fn csv(t: &str) -> Vec<Login> {
    let mut rows: Vec<Vec<String>> = vec![];
    let (mut row, mut f, mut q) = (vec![], String::new(), false);
    let mut c = t.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(x) = c.next() {
        match x {
            '"' if q && c.peek() == Some(&'"') => { f.push('"'); c.next(); }
            '"' => q = !q,
            ',' if !q => row.push(std::mem::take(&mut f)),
            '\r' if !q => {}
            '\n' if !q => { row.push(std::mem::take(&mut f)); rows.push(std::mem::take(&mut row)) }
            x => f.push(x),
        }
    }
    if !f.is_empty() || !row.is_empty() { row.push(f); rows.push(row) }
    if rows.is_empty() { return vec![] }
    let head: Vec<String> = rows.remove(0).iter().map(|h| h.trim().to_lowercase()).collect();
    let at = |l: &[&str]| l.iter().find_map(|k| head.iter().position(|h| h == k));
    let (n, u, p, s, o, m) = (at(&["name", "title"]), at(&["username", "login_username", "user", "email", "login"]), at(&["password", "login_password"]), at(&["url", "website", "login_uri", "uri", "site"]), at(&["otpauth", "login_totp", "totp"]), at(&["notes", "note", "comment"]));
    if p.is_none() { return vec![] }
    rows.iter().filter_map(|r| {
        let g = |i: Option<usize>| i.and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
        let l = Login { id: id(), name: { let n = g(n); if n.is_empty() { host(&g(s)) } else { n } }, user: g(u), pass: r.get(p?)?.clone(), site: g(s), otp: g(o), note: g(m), at: crate::clock::millis(), star: false };
        (!l.pass.is_empty() || !l.user.is_empty()).then_some(l)
    }).collect()
}
fn host(s: &str) -> String { let s = s.split("://").last().unwrap_or(s); s.split(['/', '?', ':']).next().unwrap_or("").trim_start_matches("www.").to_string() }
/// A copy that opens with words somebody chose, on any PC.
fn locked(l: &[Login], words: &str) -> Option<Vec<u8>> {
    let salt: [u8; 16] = random();
    Some([&b"SimpleOS passwords 1\n"[..], &salt, &seal(&stretch(words, &salt)?, &serde_json::to_vec(l).ok()?)].concat())
}
fn unlocked(b: &[u8], words: &str) -> Option<Vec<Login>> {
    let b = b.strip_prefix(b"SimpleOS passwords 1\n")?;
    serde_json::from_slice(&unseal(&stretch(words, b.get(..16)?)?, &b[16..])?).ok()
}
fn stretch(words: &str, salt: &[u8]) -> Option<Seal> {
    let mut k = [0u8; 32];
    // slow on purpose, so guessing is, too
    scrypt::scrypt(words.trim().as_bytes(), salt, &scrypt::Params::new(if cfg!(test) { 10 } else { 16 }, 8, 1, 32).ok()?, &mut k).ok()?;
    Some(k)
}
#[derive(Clone, Copy, PartialEq)]
enum See { All, Star, Codes, Weak }
enum Sheet { Edit(Box<Login>, bool), Copy(String), Back(Vec<u8>, String) }
type Asked = Arc<Mutex<Option<Result<(), String>>>>;
pub struct Passwords {
    l: Vec<Login>,
    open: bool,
    asked: Asked,
    waiting: bool,
    why: String,
    see: See,
    pick: u64,
    find: String,
    show: bool,
    sheet: Option<Sheet>,
    len: f32,
    signs: bool,
    note: (String, f32),
    used: Instant,
}
impl Passwords {
    pub fn new(_: &str) -> Passwords {
        let mut p = Passwords { l: vec![], open: false, asked: Default::default(), waiting: false, why: String::new(), see: See::All, pick: 0, find: String::new(), show: false, sheet: None, len: 20., signs: false, note: Default::default(), used: Instant::now() };
        p.knock();
        p
    }
    fn knock(&mut self) {
        if std::mem::replace(&mut self.waiting, true) { return }
        let a = self.asked.clone();
        std::thread::spawn(move || { let r = crate::plat::prove("SimpleOS would like to open your passwords."); *a.lock().unwrap() = Some(r); if let Some(w) = crate::views::terminal::WAKE.get() { w() } });
    }
    fn enter(&mut self) {
        match read() { Ok(l) => { self.l = l; self.sort(); self.open = true; self.used = Instant::now(); self.pick = self.shown().first().map_or(0, |l| l.id) } Err(e) => self.why = e.into() }
    }
    fn lock(&mut self) { self.l.clear(); (self.open, self.show, self.sheet, self.why) = (false, false, None, String::new()) }
    fn sort(&mut self) { self.l.sort_by_cached_key(|l| l.name.to_lowercase()) }
    fn keep(&mut self) { self.sort(); if !write(&self.l) { self.note = ("It couldn't be saved. Is the disk full?".into(), 6.) } }
    /// What is wrong with it, if anything.
    fn worry(&self, l: &Login) -> Option<String> {
        if l.pass.is_empty() { return None }
        let same = self.l.iter().filter(|o| o.id != l.id && o.pass == l.pass).count();
        if same > 0 { Some(format!("Also used for {}", if same == 1 { self.l.iter().find(|o| o.id != l.id && o.pass == l.pass).map_or(String::new(), |o| o.name.clone()) } else { format!("{same} others") })) } else if strength(&l.pass) == 0 { Some("Easy to guess".into()) } else { None }
    }
    fn shown(&self) -> Vec<&Login> {
        let w = self.find.trim().to_lowercase();
        self.l.iter().filter(|l| if w.is_empty() { match self.see { See::All => true, See::Star => l.star, See::Codes => !l.otp.is_empty(), See::Weak => self.worry(l).is_some() } } else { [&l.name, &l.user, &l.site].iter().any(|t| t.to_lowercase().contains(&w)) }).collect()
    }
    fn copy(&mut self, t: &str, what: &str) {
        crate::plat::set_clip_secret(t);
        self.note = (format!("{what} copied. The clipboard forgets it in a minute"), 3.5);
        let t = t.to_string();
        std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(60)); if crate::plat::clip_text().as_deref() == Some(t.as_str()) { crate::plat::set_clip_text("") } });
    }
}
fn badge(ui: &mut Ui, q: R, name: &str) {
    let n = name.to_lowercase().bytes().fold(7u32, |a, b| a.wrapping_mul(33).wrapping_add(b as u32));
    let l = [(0x5a8bff, 0x3a63e8), (0xff8a65, 0xe85a3a), (0x4cc38a, 0x259a62), (0xb06cf5, 0x8a45d8), (0xf5b942, 0xdf9112), (0xf0659a, 0xd23e78), (0x4bb8d6, 0x2590b0), (0x7d8796, 0x59626f)][n as usize % 8];
    ui.c.rr_grad(q, q.w * 0.24, rgb(l.0), rgb(l.1), false);
    ui.c.text(q, &name.chars().next().map_or("?".into(), |c| c.to_uppercase().to_string()), F(q.w * 0.48, BOLD), Col::WHITE, Al::C);
}
impl Tool for Passwords {
    fn has_sheet(&self) -> bool { self.sheet.is_some() }
    fn bye(&mut self) { self.lock() }
    fn fresh(&mut self) -> bool {
        // left alone for five minutes, it locks by itself
        if self.open && self.used.elapsed().as_secs() > 300 { self.lock(); return true }
        let Some(r) = self.asked.lock().unwrap().take() else { return false };
        self.waiting = false;
        match r { Ok(()) => self.enter(), Err(e) => self.why = e }
        true
    }
    fn pretend(&mut self) {
        let n = |i: u64, name: &str, user: &str, pass: &str, site: &str, otp: &str, star| Login { id: i, name: name.into(), user: user.into(), pass: pass.into(), site: site.into(), otp: otp.into(), star, note: String::new(), at: crate::clock::millis() - 86_400_000 * 40 };
        self.l = vec![n(1, "Cinema Club", "sam@example.com", "tulip-42", "https://cinema.example.com", "", false), n(2, "Climbing Hall", "sam", "kR7mPq-9xTvLw-c4HzNd", "https://hall.example.com", "", true), n(3, "Library", "20417733", "wBn4Kd-rT8yQm-Zp3XsV", "https://library.example.org", "", false), n(4, "Mail", "sam@example.com", "Hq6TzL-m2RkWv-8NpXcD", "https://mail.example.com", "JBSWY3DPEHPK3PXP", true), n(5, "Plant Shop", "sam@example.com", "tulip-42", "https://plants.example.com", "", false), n(6, "Train Tickets", "sam.lee", "Vd3KxM-w9PfTz-L6hRqB", "https://trains.example.com", "GEZDGNBVGY3TQOJQ", false)];
        (self.open, self.waiting, self.pick) = (true, false, 4);
    }
    fn act(&mut self, cx: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        if !self.open { return }
        match k {
            "delete" => { self.l.retain(|l| l.id.to_string() != v); self.pick = 0; self.keep() }
            "new" => self.sheet = Some(Sheet::Edit(Box::new(Login { pass: fresh_one(20, false), ..Default::default() }), true)),
            "copy" => self.sheet = Some(Sheet::Copy(String::new())),
            "file" => {
                let Ok(b) = std::fs::read(v) else { return };
                if b.starts_with(b"SimpleOS passwords") { self.sheet = Some(Sheet::Back(b, String::new())); return }
                let l = csv(&String::from_utf8_lossy(&b));
                let n = l.len();
                self.take(l);
                self.note = (if n == 0 { "There are no passwords in this file".into() } else { format!("{n} read. Delete the file now: anybody can read it") }, 8.)
            }
            "plain" => {
                let e = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
                let t = std::iter::once("name,url,username,password,otpauth,notes".to_string()).chain(self.l.iter().map(|l| [&l.name, &l.site, &l.user, &l.pass, &l.otp, &l.note].map(|s| e(s)).join(","))).collect::<Vec<_>>().join("\r\n");
                if let Some(p) = crate::plat::downloads().map(|d| crate::views::finder::unique(&d, "Passwords in the open", "csv")) { self.note = (if std::fs::write(&p, t).is_ok() { "Saved in Downloads. Delete it when you are done".into() } else { "It couldn't be saved".to_string() }, 6.) }
            }
            "lock" => self.lock(),
            _ => {}
        }
        let _ = cx;
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        if ui.i.pressed || !ui.i.keys.is_empty() || !ui.i.text.is_empty() { self.used = Instant::now() }
        if !self.open {
            let q = k.q;
            ui.c.sym_w("lock", q.cx(), q.cy() - 66., 46., th.text2, 1.7);
            ui.c.text(R::center(q.cx(), q.cy() - 12., q.w, 28.), "Passwords Are Locked", F(20., BOLD), th.text, Al::C);
            ui.c.para(R::center(q.cx(), q.cy() + 22., 380., 18.), if !self.why.is_empty() { &self.why } else { "Windows asks for your face, fingerprint or PIN." }, F(13., REG), th.text2, 18., 4, Al::C);
            if ui.button(hid("pw-open", 0), R::center(q.cx(), q.cy() + 92., 120., 30.), if self.waiting { "Waiting…" } else { "Unlock…" }, true) { self.why.clear(); self.knock() }
            return
        }
        if self.note.1 > 0. { self.note.1 -= ui.dt; ui.m.blink = true }
        let sw = 262.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let mut y = k.q.y + 54.;
        let q = r(p.x + 11., y, p.w - 22., 30.);
        ui.c.rr(q, if th.liquid { 15. } else { 7. }, th.text.a(0.06));
        ui.c.sym_w("search", q.x + 15., q.cy(), 13., th.text2, 2.4);
        ui.field(hid("pw-find", 0), r(q.x + 20., q.y, q.w - 28., q.h), &mut self.find, "Search", F(13., REG), true);
        y += 40.;
        let weak = self.l.iter().filter(|l| self.worry(l).is_some()).count();
        if let Some(i) = ui.segmented(hid("pw-see", 0), r(p.x + 11., y, p.w - 22., 26.), &["All", "Favorites", "Codes", "Weak"], self.see as usize, false) { self.see = [See::All, See::Star, See::Codes, See::Weak][i]; self.find.clear() }
        if weak > 0 { let c = R::center(p.right() - 21., y + 5., 14., 14.); ui.c.circle(c.cx(), c.cy(), 7., rgb(0xf78a1d)); ui.c.text(c, &weak.min(99).to_string(), F(8.8, BOLD), Col::WHITE, Al::C); }
        y += 36.;
        let l: Vec<Login> = self.shown().into_iter().cloned().collect();
        let v = r(p.x, y, p.w, p.bottom() - y - 6.);
        let id = hid("pw-list", 0);
        const H: f32 = 48.;
        let off = ui.scroll_begin(id, v, l.len() as f32 * H + 8.);
        for (i, x) in l.iter().enumerate() {
            let b = r(p.x + 9., v.y + i as f32 * H - off, p.w - 18., H - 2.);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let on = x.id == self.pick;
            let o = ui.click(hid("pw", x.id as usize), b);
            if on { ui.c.rr(b, 9., th.text.a(0.11)) } else if o.hover { ui.c.rr(b, 9., th.text.a(0.04)) }
            badge(ui, r(b.x + 9., b.cy() - 15., 30., 30.), &x.name);
            ui.c.text(r(b.x + 49., b.y + 6., b.w - 74., 18.), &fit(&crate::tongue::own(&x.name), F(13.2, SEMI), b.w - 74., false), F(13.2, SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 49., b.y + 24., b.w - 74., 16.), &fit(&crate::tongue::own(&x.user), F(11.8, REG), b.w - 74., false), F(11.8, REG), th.text2, Al::L);
            if self.worry(x).is_some() { ui.c.sym_w("triangle-alert", b.right() - 15., b.cy(), 13., rgb(0xf78a1d), 2.2) } else if x.star { ui.c.sym_w("*star", b.right() - 15., b.cy(), 12., rgb(0xf5b51b), 2.) }
            if o.clicked { self.pick = x.id; self.show = false }
        }
        ui.scroll_end(id, v, l.len() as f32 * H + 8.);
        // ---- one of them
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let cur = self.l.iter().find(|l| l.id == self.pick).cloned();
        let x1 = x;
        match group(ui, &mut x, k.cy, "pw-t", &[("plus", true), ("pencil", cur.is_some()), ("lock", true), ("ellipsis", true)]) {
            Some(0) => self.sheet = Some(Sheet::Edit(Box::new(Login { pass: fresh_one(self.len as usize, self.signs), ..Default::default() }), true)),
            Some(1) => self.sheet = cur.clone().map(|c| Sheet::Edit(Box::new(c), false)),
            Some(2) => return self.lock(),
            Some(3) => drop_down(ui, r(x1 - 40., k.cy - 18., 36., 36.), vec![
                Item::new("Bring In from a File…", Cmd::App("suite-pick".into(), "passwords\nLists from a browser, or a locked copy\n*.csv;*.sosp".into())), Item::sep(),
                Item::new("Save a Locked Copy…", todo("passwords", "copy")).dis(self.l.is_empty()),
                Item::new("Save as Open List…", Cmd::Show(Popup::Alert("Save every password where anybody can read it?".into(), "The list goes to your Downloads folder as plain text, for another password manager. Whoever sees the file has all your accounts. Delete it right after.".into(), "Save List".into(), Box::new(todo("passwords", "plain"))))).dis(self.l.is_empty())]),
            _ => {}
        }
        if ui.i.focused && ui.key(Key::Cmd('n')) { self.sheet = Some(Sheet::Edit(Box::new(Login { pass: fresh_one(20, false), ..Default::default() }), true)) }
        let Some(c) = cur else { empty(ui, e, if self.l.is_empty() { "No Passwords Yet" } else { "" }, if self.l.is_empty() { "Add one with the plus above, or bring in the list your browser exports with the dots." } else { "" }); return self.toast(ui, e) };
        let w = (e.w - 72.).min(470.);
        let x0 = e.cx() - w / 2.;
        let mut y = e.y + 78.;
        badge(ui, r(x0, y, 56., 56.), &c.name);
        ui.c.text(r(x0 + 72., y + 5., w - 110., 28.), &fit(&crate::tongue::own(&c.name), F(21., BOLD), w - 110., false), F(21., BOLD), th.text, Al::L);
        let when = plans::when(c.at / 1000 + crate::clock::zone(c.at / 1000) as i64).format("Changed %B %-d, %Y").to_string();
        ui.c.text(r(x0 + 72., y + 33., w - 110., 17.), &when, F(12., REG), th.text2, Al::L);
        let st = R::center(x0 + w - 14., y + 28., 30., 30.);
        ui.c.sym_w(if c.star { "*star" } else { "star" }, st.cx(), st.cy(), 18., if c.star { rgb(0xf5b51b) } else { th.text3 }, 1.9);
        if ui.click(hid("pw-star", 0), st).clicked { if let Some(l) = self.l.iter_mut().find(|l| l.id == c.id) { l.star = !l.star } self.keep() }
        y += 80.;
        let code = secret_of(&c.otp);
        let now = crate::clock::millis() / 1000;
        let six = code.as_ref().map(|s| digits(s, now));
        let mut rows: Vec<(&str, String, &str)> = vec![];
        if !c.user.is_empty() { rows.push(("User name", c.user.clone(), "copy")) }
        if !c.pass.is_empty() { rows.push(("Password", if self.show { c.pass.clone() } else { "•".repeat(12) }, "pass")) }
        if let Some(s) = &six { rows.push(("Code", format!("{} {}", &s[..3], &s[3..]), "code")) }
        if !c.site.is_empty() { rows.push(("Website", host(&c.site), "site")) }
        if !c.note.is_empty() { rows.push(("Note", c.note.clone(), "")) }
        let hs: Vec<f32> = rows.iter().map(|x| if x.2.is_empty() { 24. + wrap(&x.1, F(13.2, REG), w - 130., 8).len() as f32 * 18. } else { 46. }).collect();
        let b = r(x0, y, w, hs.iter().sum());
        ui.c.rr(b, 12., th.group);
        ui.c.stroke(b, 12., 0.7, th.pane_line);
        let mut yy = y;
        for (i, ((n, v, k), h)) in rows.iter().zip(&hs).enumerate() {
            let q = r(b.x + 14., yy, b.w - 28., *h);
            yy += h;
            if i > 0 { ui.c.rect(r(q.x, q.y, q.w, 0.7), th.sep) }
            ui.c.text(r(q.x, q.y, 100., 46.), n, F(12.8, REG), th.text2, Al::L);
            let f = if *k == "pass" && self.show { F(13., MONO) } else if *k == "code" { F(18., SEMI) } else { F(13.2, REG) };
            if k.is_empty() { ui.c.para(r(q.x + 102., q.y + 13., q.w - 102., 18.), v, f, th.text, 18., 8, Al::L); continue }
            let o = ui.click(hid("pw-r", i), r(q.x + 96., q.y + 4., q.w - 96. - if *k == "pass" { 36. } else { 0. }, q.h - 8.));
            if o.hover { ui.c.rr(r(q.x + 94., q.y + 5., q.w - 94. + 4., q.h - 10.), 8., th.text.a(0.045)) }
            ui.c.text(r(q.x + 102., q.y, q.w - 150., q.h), &fit(&crate::tongue::own(v), f, q.w - 150., true), f, if *k == "site" || *k == "code" { th.accent } else { th.text }, Al::L);
            match *k {
                "pass" => {
                    let e = R::center(q.right() - 12., q.cy(), 28., 28.);
                    ui.c.sym_w(if self.show { "eye-off" } else { "eye" }, e.cx(), e.cy(), 15.5, th.text2, 2.);
                    if ui.click(hid("pw-eye", 0), e).clicked { self.show = !self.show }
                    if o.hover { ui.c.sym_w("copy", q.right() - 40., q.cy(), 13.5, th.text2, 2.) }
                    if o.clicked { self.copy(&c.pass, "Password") }
                }
                "code" => {
                    // how long it is still good for
                    let t = 1. - (crate::clock::millis() % 30_000) as f32 / 30_000.;
                    let (cx, cy) = (q.right() - 12., q.cy());
                    ui.c.ring(cx, cy, 8., 2.4, th.text.a(0.12));
                    ui.c.arc(cx, cy, 8., -1.5708, -1.5708 + t * 6.283, 2.4, if t < 0.2 { rgb(0xf0453f) } else { th.accent });
                    ui.m.blink = true;
                    ui.m.pace = ui.m.pace.min(0.2);
                    if o.clicked { self.copy(six.as_ref().unwrap(), "Code") }
                }
                "site" => { if o.hover { ui.c.sym_w("arrow-up-right", q.right() - 12., q.cy(), 14., th.text2, 2.2) } if o.clicked { let u = if c.site.contains("://") { c.site.clone() } else { format!("https://{}", c.site) }; if u.starts_with("https://") || u.starts_with("http://") { ui.cx.send(Cmd::Uri(u)) } } }
                _ => { if o.hover { ui.c.sym_w("copy", q.right() - 12., q.cy(), 13.5, th.text2, 2.) } if o.clicked { self.copy(&c.user, "User name") } }
            }
        }
        y = b.bottom() + 14.;
        if let Some(t) = self.worry(&c) {
            let q = r(x0, y, w, 62.);
            ui.c.rr(q, 12., rgb(0xf78a1d).a(if th.dark { 0.16 } else { 0.11 }));
            ui.c.sym_w("triangle-alert", q.x + 24., q.cy(), 19., rgb(0xf78a1d), 2.);
            ui.c.text(r(q.x + 46., q.y + 12., q.w - 200., 19.), &t, F(13.2, SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 46., q.y + 31., q.w - 180., 17.), "Change it on the website, then here", F(12., REG), th.text2, Al::L);
            if ui.button(hid("pw-new", 0), r(q.right() - 116., q.cy() - 14., 102., 28.), "New One…", false) { let mut n = c.clone(); n.pass = fresh_one(20, false); self.sheet = Some(Sheet::Edit(Box::new(n), false)) }
        }
        self.toast(ui, e)
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let th = ui.cx.th.clone();
        self.used = Instant::now();
        match self.sheet.take() {
            Some(Sheet::Edit(mut l, new)) => {
                let p = leaf(ui, k.q, 500., 396., if new { "New Login" } else { "Login" });
                if ui.m.focus == 0 && new { ui.m.focus = hid("pw-e", 0) }
                let (x, w) = (p.x + 8., p.w - 32.);
                line(ui, hid("pw-e", 0), x, p.y + 50., w, "Name", &mut l.name, "Plant Shop");
                line(ui, hid("pw-e", 1), x, p.y + 86., w, "Website", &mut l.site, "https://");
                line(ui, hid("pw-e", 2), x, p.y + 122., w, "User name", &mut l.user, "Name or email");
                line(ui, hid("pw-e", 3), x, p.y + 158., w, "Password", &mut l.pass, "");
                let s = strength(&l.pass);
                let c = [rgb(0xf0453f), rgb(0xf5a51b), rgb(0x3bb45c)][s as usize];
                let b = r(x + 106., p.y + 192., 120., 4.);
                ui.c.rr(b, 2., th.text.a(0.10));
                if !l.pass.is_empty() { ui.c.rr(r(b.x, b.y, b.w * (s + 1) as f32 / 3., 4.), 2., c); ui.c.text(r(b.right() + 10., b.y - 7., 80., 18.), ["Weak", "Fair", "Strong"][s as usize], F(11.6, MED), c, Al::L); }
                // a new one, as long as the website allows
                ui.c.text(r(x, p.y + 208., 96., 28.), "Make one", F(13., REG), th.text2, Al::Rt);
                let mut t = (self.len - 8.) / 32.;
                let a = ui.slider(hid("pw-len", 0), r(x + 114., p.y + 212., 110., 20.), &mut t);
                if a { self.len = (8. + t * 32.).round() }
                ui.c.text(r(x + 232., p.y + 208., 60., 28.), &format!("{} letters", self.len), F(12., REG), th.text2, Al::L);
                ui.c.text(r(x + 300., p.y + 208., 60., 28.), "Signs", F(12., REG), th.text2, Al::Rt);
                let g = ui.toggle(hid("pw-signs", 0), x + 402., p.y + 222., self.signs);
                if g { self.signs = !self.signs }
                if ui.button(hid("pw-mix", 0), r(p.right() - 60., p.y + 209., 36., 26.), "↻", false) || a || g { l.pass = fresh_one(self.len as usize, self.signs) }
                line(ui, hid("pw-e", 4), x, p.y + 246., w, "Code secret", &mut l.otp, "From “can't scan the code?” on the website");
                line(ui, hid("pw-e", 5), x, p.y + 282., w, "Note", &mut l.note, "");
                let odd = !l.otp.trim().is_empty() && secret_of(&l.otp).is_none();
                if odd { ui.c.text(r(x + 108., p.y + 316., 240., 18.), "This secret can't be right", F(11.8, REG), rgb(0xe0592a), Al::L); }
                if !new && ui.button(hid("pw-del", 0), r(p.x + 20., p.bottom() - 44., 84., 27.), "Delete…", false) { ui.cx.send(Cmd::Show(Popup::Alert(format!("Delete the login for {}?", l.name), "The password is gone for good. Your account on the website stays.".into(), "Delete".into(), Box::new(todo("passwords", &format!("delete:{}", l.id)))))); return false }
                let ok = !odd && (!l.name.trim().is_empty() || !l.site.trim().is_empty());
                match answer(ui, p, "Save", ok) {
                    None => self.sheet = Some(Sheet::Edit(l, new)),
                    Some(true) => {
                        if l.name.trim().is_empty() { l.name = host(&l.site) }
                        l.at = crate::clock::millis();
                        if new { l.id = id(); self.l.push((*l).clone()) } else if let Some(o) = self.l.iter_mut().find(|o| o.id == l.id) { *o = (*l).clone() }
                        self.pick = l.id;
                        self.keep()
                    }
                    _ => {}
                }
            }
            Some(Sheet::Copy(mut w)) => {
                let p = leaf(ui, k.q, 430., 200., "Save a Locked Copy");
                ui.c.para(r(p.x + 24., p.y + 42., p.w - 48., 17.), "Choose words that open it. You need them on the other PC, and nobody can open the copy without them.", F(12.4, REG), th.text2, 17., 3, Al::L);
                crate::views::sender::secret(ui, hid("pw-w", 0), r(p.x + 24., p.y + 90., p.w - 48., 32.), &mut w, "At least twelve letters", F(13., REG));
                match answer(ui, p, "Save", w.trim().chars().count() >= 12) {
                    None => self.sheet = Some(Sheet::Copy(w)),
                    Some(true) => { let to = crate::plat::downloads().map(|d| crate::views::finder::unique(&d, "SimpleOS Passwords", "sosp")); let ok = to.zip(locked(&self.l, &w)).is_some_and(|(p, b)| std::fs::write(p, b).is_ok()); self.note = (if ok { "Saved in Downloads".into() } else { "It couldn't be saved".to_string() }, 5.) }
                    _ => {}
                }
            }
            Some(Sheet::Back(b, mut w)) => {
                let p = leaf(ui, k.q, 430., 170., "Open the Locked Copy");
                let go = crate::views::sender::secret(ui, hid("pw-b", 0), r(p.x + 24., p.y + 56., p.w - 48., 32.), &mut w, "The words you chose", F(13., REG));
                match answer(ui, p, "Open", !w.trim().is_empty()).or((go && !w.trim().is_empty()).then_some(true)) {
                    None => self.sheet = Some(Sheet::Back(b, w)),
                    Some(true) => match unlocked(&b, &w) { Some(l) => { let n = l.len(); self.take(l); self.note = (format!("{n} passwords are here again"), 5.) } None => { self.note = ("These words don't open it".into(), 4.); self.sheet = Some(Sheet::Back(b, String::new())) } },
                    _ => {}
                }
            }
            None => {}
        }
        self.sheet.is_some()
    }
}
impl Passwords {
    /// Adds what isn't here yet.
    fn take(&mut self, l: Vec<Login>) {
        for mut x in l { if !self.l.iter().any(|o| (&o.user, &o.pass, host(&o.site)) == (&x.user, &x.pass, host(&x.site))) { x.id = id() + self.l.len() as u64; self.l.push(x) } }
        self.keep()
    }
    fn toast(&self, ui: &mut Ui, e: R) {
        if self.note.1 <= 0. { return }
        let w = (measure(&self.note.0, F(12.6, MED)) + 32.).min(e.w - 20.);
        let b = R::center(e.cx(), e.bottom() - 34., w, 30.);
        ui.c.rr(b, 15., Col::BLACK.a(0.76));
        ui.c.text(b, &fit(&self.note.0, F(12.6, MED), w - 20., false), F(12.6, MED), Col::WHITE, Al::C);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_as_everybody_makes_them() {
        // the examples from the standard, cut to six digits
        let s = secret_of("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
        assert_eq!(s, b"12345678901234567890");
        assert_eq!([59, 1111111109, 2000000000].map(|t| digits(&s, t)), ["287082", "081804", "279037"]);
        assert_eq!(secret_of("otpauth://totp/Shop:sam?secret=gezd gnbv-gy3tqojq&issuer=Shop").unwrap(), b"1234567890");
        assert!(secret_of("not a secret 1!").is_none() && secret_of("").is_none());
    }
    #[test]
    fn strong_ones() {
        for (n, s) in [(8, false), (20, false), (20, true), (40, true)] { let p = fresh_one(n, s); assert_eq!(p.len(), n); assert!(n < 12 || strength(&p) == 2, "{n}") }
        assert_ne!(fresh_one(20, false), fresh_one(20, false));
        assert_eq!(["tulip-42", "Password12345!", "aaaaaaaaaaaaaaaa", "blueKettle7"].map(strength), [0, 0, 0, 1]);
    }
    #[test]
    fn lists_from_browsers() {
        let l = csv("name,url,username,password,note\r\nShop,https://www.shop.example/login,sam,\"a,\"\"b\"\"\",\r\n,https://b.example,ann,pw2,\"two\nlines\"\r\n");
        assert_eq!((l.len(), l[0].pass.as_str(), l[1].name.as_str(), l[1].note.as_str()), (2, "a,\"b\"", "b.example", "two\nlines"));
        assert!(csv("a,b\n1,2").is_empty() && csv("").is_empty());
    }
    #[test]
    fn locked_copies() {
        let l = vec![Login { id: 1, pass: "x".into(), ..Default::default() }];
        let b = locked(&l, "four quiet green ferns").unwrap();
        assert!(unlocked(&b, "four quiet green ferns ").as_ref() == Some(&l) && unlocked(&b, "four quiet green fern").is_none() && unlocked(b"xx", "a").is_none());
        assert!(!format!("{l:?}").contains('x') || !format!("{l:?}").contains("pass"));
    }
}
