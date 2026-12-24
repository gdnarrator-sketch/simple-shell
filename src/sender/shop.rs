//! The Theme Store. What people share is cut into pieces and kept on iSender's own relay, signed by whoever made it.
//! It shows up for everybody once somebody of the team has looked at it and signed its fingerprint; a file with
//! another fingerprint isn't shown or used. Looking around and getting things takes no account.
use super::crypt::*;
use super::engine::APP;
use super::guard;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// Bytes in one piece, pieces asked for at once, and the most a file may have.
pub const PIECE: usize = 84 << 10;
pub const BATCH: usize = 16;
pub const LIST: &str = "simple-store";
pub const OK: &str = "simple-store-ok";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Theme,
    Wallpaper,
    Live,
}
impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Theme, Sort::Wallpaper, Sort::Live];
    pub fn name(self) -> &'static str {
        ["Themes", "Wallpapers", "Live Wallpapers"][self as usize]
    }
    pub fn most(self) -> usize {
        [8, 16, 24][self as usize] << 20
    }
    /// Whether the first bytes are what a file of this kind begins with.
    pub fn fits(self, d: &[u8]) -> bool {
        match self {
            Sort::Theme => d.starts_with(b"PK") || d.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'),
            Sort::Wallpaper => d.starts_with(b"\x89PNG") || d.starts_with(&[0xFF, 0xD8, 0xFF]) || d.get(8..12) == Some(b"WEBP") || d.get(4..8) == Some(b"ftyp"),
            Sort::Live => d.get(4..8) == Some(b"ftyp"),
        }
    }
}
/// Something on offer, as whoever shares it describes it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer {
    pub sort: Sort,
    pub name: String,
    pub by: String,
    pub about: String,
    pub sha: String,
    pub size: usize,
    /// Dark enough for OLED screens to rest
    pub oled: bool,
    /// A small JPEG, in base64
    pub pic: String,
    #[serde(skip)]
    pub from: String,
    #[serde(skip)]
    pub at: i64,
}
impl Offer {
    pub fn pieces(&self) -> usize {
        self.size.div_ceil(PIECE)
    }
    /// Why it can't be shared or shown, if it can't.
    pub fn wrong(&self) -> Option<&'static str> {
        let fine = |s: &str, n: usize| s.chars().count() <= n && !s.chars().any(|c| c.is_control());
        if self.name.trim().is_empty() || !fine(&self.name, 40) || !fine(&self.by, 40) || !fine(&self.about, 300) {
            return Some("Give it a name of up to 40 letters, and a description of up to 300.");
        }
        if guard::weigh(&format!("{} {} {}", self.name, self.by, self.about)) > 0 {
            return Some("Its name or description isn't fine for everybody.");
        }
        if self.size == 0 || self.size > self.sort.most() || self.pic.len() > 40_000 || self.sha.len() != 64 || !self.sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
            return Some(match self.sort { Sort::Theme => "Themes can be up to 8 MB.", Sort::Wallpaper => "Wallpapers can be up to 16 MB.", Sort::Live => "Live wallpapers can be up to 24 MB." });
        }
        None
    }
}
/// A file on its way here.
#[derive(Clone, Debug, Default)]
pub struct Coming {
    pub offer: Offer,
    pub got: BTreeMap<usize, Vec<u8>>,
    /// The batch that was asked for last, and when
    pub batch: usize,
    pub since: i64,
}
#[derive(Clone, Default)]
pub struct Shop {
    pub open: bool,
    /// By who shares it and its fingerprint, newest first
    pub all: Vec<Offer>,
    /// What the team has said about fingerprints: when, by whom, and whether it is fine
    pub said: HashMap<String, HashMap<String, (i64, bool)>>,
    pub coming: Option<Coming>,
    /// Files that are here now
    pub here: HashMap<String, PathBuf>,
    /// While sharing: how many pieces are gone, and how many there are
    pub going: Option<(usize, usize)>,
    pub note: String,
}
impl Shop {
    /// Whether the team has let it in. `team` says who that is now, so people who leave don't count any more.
    pub fn fine(&self, sha: &str, team: impl Fn(&str) -> bool) -> Option<bool> {
        self.said.get(sha).and_then(|s| s.iter().filter(|x| team(x.0)).max_by_key(|x| x.1 .0).map(|x| x.1 .1))
    }
    pub fn hear(&mut self, e: &Event) -> bool {
        if e.kind != APP || !e.true_() {
            return false;
        }
        let d = e.tag("d").unwrap_or("");
        if let Some(short) = d.strip_prefix("simple-store-ok-") {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&e.content) else { return false };
            let sha = v["sha"].as_str().unwrap_or("");
            if sha.len() != 64 || &sha[..20] != short {
                return false;
            }
            let s = self.said.entry(sha.into()).or_default().entry(e.pubkey.clone()).or_default();
            if s.0 < e.created_at {
                *s = (e.created_at, v["ok"].as_bool() == Some(true));
                return true;
            }
            return false;
        }
        let Some(short) = d.strip_prefix("simple-store-") else { return false };
        let old = self.all.iter().position(|o| o.from == e.pubkey && o.sha.starts_with(short));
        if old.is_some_and(|i| self.all[i].at >= e.created_at) || short.len() != 20 {
            return false;
        }
        if let Some(i) = old {
            self.all.remove(i);
        }
        // an empty one takes it back
        if let Ok(mut o) = serde_json::from_str::<Offer>(&e.content) {
            if o.wrong().is_none() && o.sha.starts_with(short) {
                (o.from, o.at) = (e.pubkey.clone(), e.created_at);
                let i = self.all.iter().position(|x| x.at < o.at).unwrap_or(self.all.len());
                self.all.insert(i, o);
                self.all.truncate(2000);
                return true;
            }
        }
        old.is_some()
    }
    /// A piece came in. Gives back the file once it is whole and what it should be.
    pub fn piece(&mut self, e: &Event) -> Option<Result<(Offer, Vec<u8>), &'static str>> {
        let c = self.coming.as_mut()?;
        let n: usize = e.tag("d")?.strip_prefix(&format!("simple-piece-{}-", &c.offer.sha[..20]))?.parse().ok()?;
        if e.pubkey != c.offer.from || n >= c.offer.pieces() || c.got.contains_key(&n) || !e.true_() {
            return None;
        }
        let b = B64.decode(&e.content).ok().filter(|b| b.len() <= PIECE)?;
        c.got.insert(n, b);
        c.since = now();
        if c.got.len() < c.offer.pieces() {
            return None;
        }
        let c = self.coming.take()?;
        let d: Vec<u8> = c.got.into_values().flatten().collect();
        Some(if hex(&sha(&d)) == c.offer.sha && d.len() == c.offer.size && c.offer.sort.fits(&d) { Ok((c.offer, d)) } else { Err("What arrived isn't what the team has looked at, so it was thrown away.") })
    }
}
/// The notes that share a file: the pieces first, the offer last.
pub fn notes(sec: &Key, o: &Offer, d: &[u8]) -> Option<Vec<Event>> {
    let mut v = vec![];
    for (i, p) in d.chunks(PIECE).enumerate() {
        let t = vec![vec!["d".to_string(), format!("simple-piece-{}-{i}", &o.sha[..20])], vec!["x".into(), format!("{}-{}", o.sha, i / BATCH)]];
        v.push(Event::signed(sec, APP, now(), t, B64.encode(p))?)
    }
    v.push(Event::signed(sec, APP, now(), vec![vec!["d".into(), format!("simple-store-{}", &o.sha[..20])], vec!["t".into(), LIST.into()]], serde_json::to_string(o).ok()?)?);
    Some(v)
}
pub fn verdict(sec: &Key, sha: &str, ok: bool) -> Option<Event> {
    Event::signed(sec, APP, now(), vec![vec!["d".into(), format!("simple-store-ok-{}", sha.get(..20)?)], vec!["t".into(), OK.into()]], serde_json::json!({ "sha": sha, "ok": ok }).to_string())
}
/// Takes an offer back.
pub fn gone(sec: &Key, sha: &str) -> Option<Event> {
    Event::signed(sec, APP, now(), vec![vec!["d".into(), format!("simple-store-{}", sha.get(..20)?)], vec!["t".into(), LIST.into()]], String::new())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(n: u8) -> (Key, String) {
        let s = sha(&[n]);
        (s, hex(&public(&s).unwrap()))
    }
    fn offer(d: &[u8]) -> Offer {
        Offer { sort: Sort::Wallpaper, name: "Dunes".into(), by: "Ann".into(), sha: hex(&sha(d)), size: d.len(), ..Default::default() }
    }
    #[test]
    fn a_file_goes_there_and_back() {
        let ((s, me), (ts, team), (xs, _)) = (key(1), key(2), key(3));
        let mut d = b"\x89PNG".to_vec();
        d.extend((0..300_000u32).map(|i| (i * 7 >> 3) as u8));
        let o = offer(&d);
        let l = notes(&s, &o, &d).unwrap();
        assert_eq!(l.len(), 5);
        let mut b = Shop::default();
        assert!(b.hear(l.last().unwrap()) && b.all[0].from == me && b.all.len() == 1);
        let is = |k: &str| k == team;
        assert_eq!(b.fine(&o.sha, is), None);
        // somebody who isn't on the team says it is fine
        b.hear(&verdict(&xs, &o.sha, true).unwrap());
        assert_eq!(b.fine(&o.sha, is), None);
        b.hear(&verdict(&ts, &o.sha, true).unwrap());
        assert_eq!(b.fine(&o.sha, is), Some(true));
        b.coming = Some(Coming { offer: b.all[0].clone(), ..Default::default() });
        // pieces out of order, one twice, one by somebody else
        let bad = Event::signed(&xs, APP, now(), l[0].tags.clone(), l[1].content.clone()).unwrap();
        assert!(b.piece(&bad).is_none() && b.coming.as_ref().unwrap().got.is_empty());
        for i in [2, 0, 0, 3] {
            assert!(b.piece(&l[i]).is_none())
        }
        assert_eq!(b.piece(&l[1]).unwrap().unwrap().1, d);
        // a piece that was changed
        b.coming = Some(Coming { offer: b.all[0].clone(), ..Default::default() });
        for e in &l[1..4] {
            assert!(b.piece(e).is_none())
        }
        let other = Event::signed(&s, APP, now(), l[0].tags.clone(), l[1].content.clone()).unwrap();
        assert!(b.piece(&other).unwrap().is_err());
        let mut e = gone(&s, &o.sha).unwrap();
        e = Event::signed(&s, APP, e.created_at + 1, e.tags, String::new()).unwrap();
        assert!(b.hear(&e) && b.all.is_empty());
    }
    #[test]
    fn what_is_wrong_stays_out() {
        let d = b"\x89PNG....";
        let good = offer(d);
        assert_eq!(good.wrong(), None);
        assert!(Offer { name: " ".into(), ..good.clone() }.wrong().is_some());
        assert!(Offer { size: 17 << 20, ..good.clone() }.wrong().is_some());
        assert!(Offer { sha: "../../x".into(), ..good.clone() }.wrong().is_some());
        assert!(Offer { about: "a\u{7}b".into(), ..good }.wrong().is_some());
        assert!(!Sort::Live.fits(b"MZ......") && Sort::Live.fits(b"\0\0\0\x20ftypisom") && !Sort::Theme.fits(b"MZ"));
    }
}
