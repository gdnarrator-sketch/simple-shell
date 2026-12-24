//! The community: one public place for everybody who uses Simple Shell, with five channels. What is said here is
//! signed, not secret. Who runs it is written in the project's own repository, so nobody can appoint themselves.
use super::crypt::*;
use super::engine::{Msg, Person};
use super::guard;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub const POST: u32 = 42;
/// name, symbol, what it is for, and whether only the team writes there
pub const CHANNELS: &[(&str, &str, &str, bool)] = &[
    ("updates", "rocket", "Every new version of Simple Shell, as it comes out", true),
    ("announcements", "bell", "News from the team", true),
    ("general", "message-circle", "Talk about anything. Pictures are welcome", false),
    ("help", "circle-help", "Ask, and somebody who knows will answer", false),
    ("showcase", "palette", "Your themes, icons and desktops", false),
];
/// A channel's number is made from its name, so every iSender finds the same one.
pub fn channel(i: usize) -> String {
    hex(&sha(format!("isender community 1: {}", CHANNELS[i].0).as_bytes()))
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role {
    #[default]
    Member,
    /// Writes announcements
    Team,
    /// Also removes messages, mutes, bans and reads reports
    Admin,
    Owner,
}
impl Role {
    pub fn name(self) -> &'static str {
        ["Member", "Team", "Administrator", "Owner"][self as usize]
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TeamList {
    pub admins: Vec<String>,
    pub team: Vec<String>,
}
/// What one administrator has decided. Everybody's decisions count together.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ModList {
    pub banned: Vec<String>,
    /// Until when
    pub muted: BTreeMap<String, i64>,
    pub removed: Vec<String>,
}
/// Something an administrator should look at.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Report {
    pub id: String,
    pub at: i64,
    /// Who it is about
    pub who: String,
    pub name: String,
    pub why: String,
    /// Only what that person wrote and what was flagged
    pub texts: Vec<String>,
    /// They can't write until someone has looked
    pub held: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Town {
    pub open: bool,
    pub owner: String,
    pub posts: [Vec<Msg>; 5],
    pub list: TeamList,
    pub mods: HashMap<String, (i64, ModList)>,
    pub listed: i64,
    pub reports: Vec<Report>,
    pub names: HashMap<String, Person>,
    #[serde(skip)]
    ids: HashSet<String>,
    /// Reactions that came before what they are about
    #[serde(skip)]
    early: Vec<Event>,
    #[serde(skip)]
    pace: HashMap<String, VecDeque<i64>>,
}
impl Town {
    pub fn role(&self, k: &str) -> Role {
        if !self.owner.is_empty() && k == self.owner {
            Role::Owner
        } else if self.list.admins.iter().any(|a| a == k) {
            Role::Admin
        } else if self.list.team.iter().any(|a| a == k) {
            Role::Team
        } else {
            Role::Member
        }
    }
    pub fn banned(&self, k: &str) -> bool {
        self.role(k) == Role::Member && self.mods.values().any(|m| m.1.banned.iter().any(|b| b == k))
    }
    pub fn muted(&self, k: &str) -> Option<i64> {
        self.mods.values().filter_map(|m| m.1.muted.get(k)).max().copied().filter(|t| *t > now() && self.role(k) == Role::Member)
    }
    fn removed(&self, id: &str) -> bool {
        self.mods.values().any(|m| m.1.removed.iter().any(|r| r == id))
    }
    /// Who may read reports and decide.
    pub fn deciders(&self) -> Vec<String> {
        let mut v = self.list.admins.clone();
        if !self.owner.is_empty() {
            v.push(self.owner.clone())
        }
        v.sort();
        v.dedup();
        v
    }
    /// Takes in what the owner or an administrator has published. False when it isn't theirs to say.
    pub fn rule(&mut self, e: &Event) -> bool {
        if e.kind != 30078 || !e.true_() {
            return false;
        }
        match e.tag("d") {
            Some("isender-team") if e.pubkey == self.owner && e.created_at > self.listed => {
                let Ok(l) = serde_json::from_str(&e.content) else { return false };
                (self.list, self.listed) = (l, e.created_at);
                // whoever is no administrator any more has no say any more
                let ok: Vec<String> = self.deciders();
                self.mods.retain(|k, _| ok.contains(k))
            }
            Some("isender-mod") if self.role(&e.pubkey) >= Role::Admin && self.mods.get(&e.pubkey).is_none_or(|m| m.0 < e.created_at) => {
                let Ok(l) = serde_json::from_str(&e.content) else { return false };
                self.mods.insert(e.pubkey.clone(), (e.created_at, l));
            }
            _ => return false,
        }
        self.sweep();
        true
    }
    fn sweep(&mut self) {
        let mut p = std::mem::take(&mut self.posts);
        for l in &mut p {
            l.retain(|m| m.from.is_empty() || !self.removed(&m.id) && !self.banned(&m.from))
        }
        self.posts = p
    }
    /// A message or a reaction. Everything that doesn't belong is left out here, on every computer.
    pub fn hear(&mut self, e: &Event) -> bool {
        if self.ids.contains(&e.id) || !e.true_() || e.created_at > now() + 300 || self.banned(&e.pubkey) {
            return false;
        }
        let root = e.tags.iter().filter(|t| t.first().is_some_and(|x| x == "e")).filter_map(|t| t.get(1)).find_map(|t| (0..CHANNELS.len()).find(|i| channel(*i) == *t));
        let Some(i) = root else { return false };
        let target = e.tags.iter().rev().find(|t| t.first().is_some_and(|x| x == "e")).and_then(|t| t.get(1)).filter(|t| **t != channel(i)).cloned();
        match e.kind {
            7 => {
                let Some(t) = target else { return false };
                let Some(m) = self.posts[i].iter_mut().find(|m| m.id == t) else {
                    if self.early.len() < 2000 {
                        self.early.push(e.clone())
                    }
                    return false;
                };
                let r: String = e.content.chars().take(8).collect();
                // the latest word of each person counts
                if r == "-" || r.is_empty() { m.react.remove(&e.pubkey); } else { m.react.insert(e.pubkey.clone(), if r == "+" { "👍".into() } else { r }); }
                self.ids.insert(e.id.clone());
                true
            }
            POST => {
                let role = self.role(&e.pubkey);
                if CHANNELS[i].3 && role < Role::Team || role == Role::Member && (guard::weigh(&e.content) > 0 || self.muted(&e.pubkey).is_some_and(|t| e.created_at < t && e.created_at > t - 31 * 86400)) || self.removed(&e.id) {
                    return false;
                }
                // a flood is somebody's, not everybody's
                let p = self.pace.entry(e.pubkey.clone()).or_default();
                p.retain(|t| (t - e.created_at).abs() < 10);
                if p.len() >= 6 && role == Role::Member {
                    return false;
                }
                p.push_back(e.created_at);
                let pic = e.tags.iter().find(|t| t.len() == 5 && t[0] == "pic" && super::engine::good_pic(&t[1])).map(|t| (t[1].clone(), t[3].parse().unwrap_or(1).clamp(1, 8000), t[4].parse().unwrap_or(1).clamp(1, 8000)));
                if e.content.trim().is_empty() && pic.is_none() {
                    return false;
                }
                self.ids.insert(e.id.clone());
                self.put(i, Msg { id: e.id.clone(), from: e.pubkey.clone(), at: e.created_at, text: e.content.chars().take(4000).collect(), reply: target, pic, official: e.tag("as") == Some("isender"), ..Default::default() });
                true
            }
            _ => false,
        }
    }
    fn put(&mut self, i: usize, m: Msg) {
        let id = m.id.clone();
        let l = &mut self.posts[i];
        let at = l.partition_point(|x| x.at <= m.at);
        l.insert(at, m);
        if l.len() > 500 {
            l.remove(0);
        }
        let (ours, rest): (Vec<Event>, Vec<Event>) = std::mem::take(&mut self.early).into_iter().partition(|e| e.tags.iter().any(|t| t.get(1) == Some(&id)));
        self.early = rest;
        for e in ours {
            self.hear(&e);
        }
    }
    /// New versions of Simple Shell are posted by themselves, from the project's own list.
    pub fn releases(&mut self, l: Vec<(String, String, i64)>) {
        for (tag, text, at) in l {
            let id = hex(&sha(format!("isender release {tag}").as_bytes()));
            if self.ids.insert(id.clone()) {
                self.put(0, Msg { id, at, text, ..Default::default() })
            }
        }
    }
}
/// Reads GitHub's list of releases into something worth reading in a channel.
pub fn read_releases(d: &[u8]) -> Vec<(String, String, i64)> {
    let Ok(serde_json::Value::Array(a)) = serde_json::from_slice(d) else { return vec![] };
    a.iter().take(20).filter_map(|r| {
        let tag = r["tag_name"].as_str()?;
        let at = chrono::DateTime::parse_from_rfc3339(r["published_at"].as_str()?).ok()?.timestamp();
        let mut t = format!("{} is here{}\n", r["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(tag), if r["prerelease"].as_bool() == Some(true) { ", for testers" } else { "" });
        let mut n = 0;
        for l in r["body"].as_str().unwrap_or("").lines() {
            // the list, without what is only for GitHub's page
            let s = l.trim();
            if !(s.starts_with("- ") || s.starts_with("* ")) || n >= 8 {
                continue;
            }
            n += 1;
            let plain: String = s[2..].replace(['*', '`'], "").chars().take(180).collect();
            t += &format!("\n•  {plain}")
        }
        Some((tag.to_string(), t, at))
    }).collect()
}
/// The owner's key, from the project's repository.
pub fn read_owner(d: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(d).ok()?;
    let s = v["owner"].as_str()?;
    unbech("npub", s).or_else(|| unhex(s)).map(|k| hex(&k))
}
/// More relays, from the same page, so a new one doesn't need a new version. Only safe lines, and not too many.
pub fn read_relays(d: &[u8]) -> Vec<String> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(d) else { return vec![] };
    let ok = |s: &str| s.len() < 120 && s.strip_prefix("wss://").is_some_and(|h| h.contains('.') && !h.starts_with('.') && h.chars().all(|c| c.is_ascii_alphanumeric() || "-./_".contains(c)));
    v["relays"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(|s| s.trim_end_matches('/').to_string()).filter(|s| ok(s)).take(4).collect()
}
/// iSender's own pictures, from the same page, so changing one doesn't need a new version either: what it is for,
/// its file in the `community` folder, and the fingerprint the file must have.
pub fn read_pictures(d: &[u8]) -> Vec<(String, String, String)> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(d) else { return vec![] };
    let word = |s: &str, dot: bool| (1..=60).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || dot && b == b'.') && !s.contains("..");
    v["pictures"].as_object().into_iter().flatten().filter_map(|(k, p)| {
        let (f, s) = (p["file"].as_str()?, p["sha256"].as_str()?.to_lowercase());
        let good = PICTURES.contains(&k.as_str()) && word(f, true) && [".png", ".jpg", ".webp"].iter().any(|e| f.ends_with(e)) && s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        good.then(|| (k.clone(), f.to_string(), s))
    }).collect()
}
/// What can be changed that way: the profile picture, and the one that greets people.
pub const PICTURES: &[&str] = &["profile", "welcome"];
#[cfg(test)]
mod tests {
    use super::*;
    fn post(k: &Key, i: usize, t: &str) -> Event {
        Event::signed(k, POST, now(), vec![vec!["e".into(), channel(i), String::new(), "root".into()]], t.into()).unwrap()
    }
    fn list<T: Serialize>(k: &Key, d: &str, l: &T, at: i64) -> Event {
        Event::signed(k, 30078, at, vec![vec!["d".into(), d.into()]], serde_json::to_string(l).unwrap()).unwrap()
    }
    #[test]
    fn who_may_do_what() {
        let (own, adm, bob, eve) = (new_key(), new_key(), new_key(), new_key());
        let p = |k: &Key| hex(&public(k).unwrap());
        let mut t = Town { owner: read_owner(format!(r#"{{"owner":"{}"}}"#, bech("npub", &public(&own).unwrap())).as_bytes()).unwrap(), ..Default::default() };
        assert_eq!(t.role(&p(&own)), Role::Owner);
        // only the owner appoints
        let l = TeamList { admins: vec![p(&adm)], team: vec![] };
        assert!(!t.rule(&list(&eve, "isender-team", &TeamList { admins: vec![p(&eve)], team: vec![] }, 5)));
        assert!(t.rule(&list(&own, "isender-team", &l, 5)) && t.role(&p(&adm)) == Role::Admin);
        // members write in three channels, the team in all
        let hi = post(&bob, 2, "Hi all");
        assert!(t.hear(&hi) && !t.hear(&hi));
        assert!(!t.hear(&post(&bob, 0, "Fake update")) && t.hear(&post(&adm, 1, "Real news")));
        assert!(!t.hear(&post(&bob, 2, "send nudes")));
        let mut forged = post(&bob, 2, "I said this");
        forged.pubkey = p(&adm);
        assert!(!t.hear(&forged));
        // reactions, also ones that come first
        let e = post(&bob, 3, "How do I change icons?");
        let r = Event::signed(&eve, 7, now(), vec![vec!["e".into(), channel(3)], vec!["e".into(), e.id.clone()]], "👍".into()).unwrap();
        assert!(!t.hear(&r) && t.hear(&e));
        assert_eq!(t.posts[3][0].react.len(), 1);
        // removing, muting, banning
        let m = ModList { removed: vec![hi.id.clone()], muted: [(p(&bob), now() + 3600)].into_iter().collect(), banned: vec![p(&eve)] };
        assert!(!t.rule(&list(&bob, "isender-mod", &m, 6)));
        assert!(t.rule(&list(&adm, "isender-mod", &m, 6)));
        assert!(t.posts[2].is_empty() && !t.hear(&hi) && t.banned(&p(&eve)) && t.muted(&p(&bob)).is_some());
        assert!(!t.hear(&post(&bob, 2, "still here")) && !t.hear(&post(&eve, 2, "me too")));
        // an administrator who is let go loses the say
        assert!(t.rule(&list(&own, "isender-team", &TeamList::default(), 9)));
        assert!(!t.banned(&p(&eve)) && t.hear(&post(&eve, 2, "back again")));
        // floods stop
        let n = (0..20).filter(|i| t.hear(&post(&eve, 2, &format!("spam {i}")))).count();
        assert!(n <= 6, "{n}");
    }
    #[test]
    fn relays_can_be_added_later() {
        let l = read_relays(br#"{"owner":"","relays":["wss://a.example.org/","ws://open.example.org","wss://x y.org","wss://localhost","https://b.org","wss://c.example.org/path"]}"#);
        assert_eq!(l, ["wss://a.example.org", "wss://c.example.org/path"]);
        let sum = "ab".repeat(32);
        let page = format!(r#"{{"pictures":{{"profile":{{"file":"face-2.png","sha256":"{sum}"}},"welcome":{{"file":"../up.png","sha256":"{sum}"}},"dock":{{"file":"a.png","sha256":"{sum}"}}}}}}"#);
        assert_eq!(read_pictures(page.as_bytes()), [("profile".to_string(), "face-2.png".to_string(), sum)]);
        assert!(read_pictures(page.replace("abab", "zz").as_bytes()).is_empty() && read_pictures(b"[]").is_empty());
        assert!(read_owner(br#"{"owner":""}"#).is_none() && read_relays(b"{}").is_empty());
    }
    #[test]
    fn versions_post_themselves() {
        let d = serde_json::to_vec(&serde_json::json!([{ "tag_name": "v0.7.0", "name": "Simple Shell 0.7", "prerelease": false, "published_at": "2026-12-23T08:00:00Z", "body": "## New\n- **Dynamic Island** for music\n- `iSender`\n\n| a | b |" }])).unwrap();
        let mut t = Town::default();
        t.releases(read_releases(&d));
        t.releases(read_releases(&d));
        assert_eq!(t.posts[0].len(), 1);
        assert_eq!(t.posts[0][0].text, "Simple Shell 0.7 is here\n\n•  Dynamic Island for music\n•  iSender");
    }
}
