//! Bluetooth things that belong to this PC: what they are, and how full they are. Headphones that tell more in the
//! open air (each side by itself, and their case) are read here too.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Small ones with a case
    Buds,
    Over,
    Speaker,
    Keyboard,
    Mouse,
    Pad,
    Phone,
    #[default]
    Other,
}
impl Kind {
    pub fn sym(self) -> &'static str {
        match self {
            Kind::Buds | Kind::Over => "headphones",
            Kind::Speaker => "speaker",
            Kind::Keyboard => "keyboard",
            Kind::Mouse => "mouse",
            Kind::Pad => "gamepad-2",
            Kind::Phone => "smartphone",
            Kind::Other => "bluetooth",
        }
    }
    pub fn plays(self) -> bool {
        matches!(self, Kind::Buds | Kind::Over | Kind::Speaker)
    }
    pub fn worn(self) -> bool {
        matches!(self, Kind::Buds | Kind::Over)
    }
}
/// How full one part is, in percent, and whether it is charging.
pub type Cell = Option<(u8, bool)>;
/// What a pair says about itself: left, right and case, and which side is in an ear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pair {
    pub left: Cell,
    pub right: Cell,
    pub case: Cell,
    pub worn: (bool, bool),
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
    /// Its number on the air: twelve digits
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub on: bool,
    pub level: Option<u8>,
    pub pair: Option<Pair>,
}
impl Gear {
    /// The number to show where there is room for one: the emptier side
    pub fn least(&self) -> Option<u8> {
        self.pair.and_then(|p| match (p.left, p.right) {
            (Some(a), Some(b)) => Some(a.0.min(b.0)),
            (a, b) => a.or(b).map(|c| c.0),
        }).or(self.level)
    }
}
/// The headphones in use: connected ones, those that sound comes from first.
pub fn worn<'a>(l: &'a [Gear], out: &str) -> Option<&'a Gear> {
    let mut v: Vec<&Gear> = l.iter().filter(|g| g.on && g.kind.worn()).collect();
    v.sort_by_key(|g| !out.contains(&g.name));
    v.first().copied()
}
/// What something is, from Windows' words for it, and from its name where those say little.
pub fn kind(cats: &[String], name: &str) -> Kind {
    let n = name.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
    let cat = |w: &str| cats.iter().any(|c| c.starts_with(w));
    let small = has(&["bud", "pods", "earphone", "in-ear", "ear (", "freeclip", "linkbuds", "wf-", "earfun", "liberty", "elite 7", "elite 8", "elite 10"]) && !has(&["max", "over-ear", "studio pro"]);
    if cat("Audio.Headphone") || cat("Audio.Headset") || cat("Audio.Handsfree") { return if small { Kind::Buds } else { Kind::Over } }
    if cat("Audio.Speaker") || cat("Audio.LoudSpeaker") || cat("Audio.Portable") { return Kind::Speaker }
    if cat("Input.Keyboard") { return Kind::Keyboard }
    if cat("Input.Mouse") || cat("Input.Trackpad") { return Kind::Mouse }
    if cat("Input.Game") { return Kind::Pad }
    if cat("Communication.") { return Kind::Phone }
    if small { return Kind::Buds }
    if has(&["headphone", "headset", "wh-", "quietcomfort"]) { return Kind::Over }
    if has(&["speaker", "soundbar", "boom", "soundlink", "soundcore motion"]) { return Kind::Speaker }
    if has(&["keyboard", "keychron"]) { return Kind::Keyboard }
    if has(&["mouse", "mx master", "trackball", "trackpad"]) { return Kind::Mouse }
    if has(&["controller", "gamepad", "joy-con"]) { return Kind::Pad }
    if has(&["phone", "pixel", "galaxy s", "galaxy a", "galaxy z"]) { return Kind::Phone }
    Kind::Other
}
/// The number on the air in one of Windows' names for a part of a device: twelve digits standing by themselves.
pub fn number(id: &str) -> Option<String> {
    id.split(|c: char| !c.is_ascii_alphanumeric()).rev().find(|p| p.len() == 12 && p.bytes().all(|b| b.is_ascii_hexdigit()) && p.bytes().any(|b| b != b'0')).map(str::to_uppercase)
        // some write it with a word in front, as in DEV_001122334455
        .or_else(|| id.to_uppercase().split("DEV_").nth(1).and_then(|s| s.get(..12)).filter(|p| p.bytes().all(|b| b.is_ascii_hexdigit())).map(String::from))
}
/// Its maker and model, as numbers, from the same names.
pub fn model(id: &str) -> Option<(u16, u16)> {
    let u = id.to_uppercase();
    let hex = |k: &str| u.split(k).nth(1).map(|s| s.chars().take_while(|c| c.is_ascii_hexdigit()).collect::<String>());
    // VID&0001004C: 0001 says who gives out the numbers, 004C is the maker
    let v = hex("VID&")?;
    Some((u16::from_str_radix(v.get(v.len().checked_sub(4)?..)?, 16).ok()?, u16::from_str_radix(hex("PID&")?.get(..4)?, 16).ok()?))
}
pub const APPLE: u16 = 0x004c;
/// What a pair calls out when it is near: its model, and how full each part is. `b` starts after the maker's number.
pub fn call(b: &[u8]) -> Option<(u16, Pair)> {
    // 07: a pair and its case; 19: 25 bytes follow; 01: in use, not looking for somebody to belong to
    if b.len() < 27 || b[0] != 7 || b[1] != 0x19 || b[2] != 1 { return None }
    let id = u16::from_le_bytes([b[3], b[4]]); // 0x2014 is sent 14 20
    let (st, lv, cs) = (b[5], b[6], b[7]);
    // the side that talks comes first; this bit says which one it is
    let turned = st & 0x20 == 0;
    let (hi, lo) = (lv >> 4, lv & 15);
    let (l, r) = if turned { (hi, lo) } else { (lo, hi) };
    let ch = cs >> 4;
    let (cl, cr) = if turned { (ch & 2 != 0, ch & 1 != 0) } else { (ch & 1 != 0, ch & 2 != 0) };
    let ear = st & 15;
    let worn = if turned { (ear & 8 != 0, ear & 2 != 0) } else { (ear & 2 != 0, ear & 8 != 0) };
    let cell = |n: u8, c: bool| (n <= 10).then_some((n * 10, c));
    Some((id, Pair { left: cell(l, cl), right: cell(r, cr), case: cell(cs & 15, ch & 4 != 0), worn }))
}
/// Whether that can be ours and not somebody's across the room: the same model, near, and as full as Windows says.
pub fn ours(model: u16, near: i16, p: &Pair, want: u16, level: Option<u8>) -> bool {
    let low = [p.left, p.right].iter().flatten().map(|c| c.0).min();
    model == want && near > -72 && level.zip(low).is_none_or(|(a, b)| a.abs_diff(b) <= 25)
}
/// Music stops when a side comes out, and goes on when it is back in.
#[derive(Default)]
pub struct Ear {
    was: Option<(bool, bool)>,
    stopped: bool,
}
impl Ear {
    /// Some(false) to stop, Some(true) to go on.
    pub fn now(&mut self, w: (bool, bool), playing: bool) -> Option<bool> {
        let n = |w: (bool, bool)| w.0 as u8 + w.1 as u8;
        let old = self.was.replace(w)?;
        if n(w) < n(old) && playing {
            self.stopped = true;
            return Some(false);
        }
        if n(w) > n(old) && std::mem::take(&mut self.stopped) && !playing { return Some(true) }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(st: u8, lv: u8, cs: u8) -> Vec<u8> {
        let mut b = vec![0u8; 27];
        b[..8].copy_from_slice(&[7, 0x19, 1, 0x14, 0x20, st, lv, cs]);
        b
    }
    #[test]
    fn a_pair_is_read_from_the_air() {
        // the left side talks: low half is left
        let (m, p) = call(&say(0x20 | 2, 0x85, 0x1a)).unwrap();
        assert_eq!(m, 0x2014);
        assert_eq!((p.left, p.right, p.case), (Some((50, true)), Some((80, false)), Some((100, false))));
        assert_eq!(p.worn, (true, false));
        // the right side talks: the other way round, and the case is shut and far away
        let (_, p) = call(&say(2, 0x85, 0x2f)).unwrap();
        assert_eq!((p.left, p.right, p.case, p.worn), (Some((80, true)), Some((50, false)), None, (false, true)));
        assert!(call(&say(0, 0, 0)[..20]).is_none() && call(&[0x10, 5, 1]).is_none());
        assert!(ours(0x2014, -50, &p, 0x2014, Some(60)) && !ours(0x200e, -50, &p, 0x2014, None) && !ours(0x2014, -90, &p, 0x2014, None) && !ours(0x2014, -50, &p, 0x2014, Some(100)));
    }
    #[test]
    fn names_say_what_things_are() {
        let id = r"BTHENUM\{0000110b-0000-1000-8000-00805f9b34fb}_VID&0001004C_PID&2014\7&2fc6f6b&0&A1B2C3D4E5F6_C00000000";
        assert_eq!(number(id).as_deref(), Some("A1B2C3D4E5F6"));
        assert_eq!(model(id), Some((APPLE, 0x2014)));
        assert_eq!(number(r"BTHLE\DEV_0A1B2C3D4E5F\8&1").as_deref(), Some("0A1B2C3D4E5F"));
        assert_eq!(number(r"Bluetooth#Bluetooth00:11:22"), None);
        assert_eq!(kind(&["Audio.Headphone".into()], "Galaxy Buds2 Pro"), Kind::Buds);
        assert_eq!(kind(&["Audio.Headset".into()], "WH-1000XM5"), Kind::Over);
        assert_eq!(kind(&[], "MX Master 3S"), Kind::Mouse);
        assert_eq!(kind(&["Communication.Phone.Smart".into()], "Anna"), Kind::Phone);
        let l = [Gear { name: "A".into(), on: true, kind: Kind::Over, ..Default::default() }, Gear { name: "B".into(), on: true, kind: Kind::Buds, ..Default::default() }];
        assert_eq!(worn(&l, "Headphones (B)").unwrap().name, "B");
        assert!(worn(&l[..0], "").is_none());
    }
    #[test]
    fn music_waits_for_the_ear() {
        let mut e = Ear::default();
        assert_eq!(e.now((true, true), true), None);
        assert_eq!(e.now((true, false), true), Some(false));
        assert_eq!(e.now((true, false), false), None);
        assert_eq!(e.now((true, true), false), Some(true));
        // what somebody stopped by hand stays stopped
        assert_eq!(e.now((false, false), false), None);
        assert_eq!(e.now((true, true), false), None);
    }
}
