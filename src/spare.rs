//! Speed a PC already has and doesn't use: a fast display that runs slowly, memory below what it was made for,
//! one memory module where two would be twice as wide.
use crate::sys::{Cmd, Screen};
use serde::{Deserialize, Serialize};

/// One memory module.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stick {
    pub mb: u32,
    /// What it could do, as far as it says, and what it does. Millions a second
    pub able: u32,
    pub runs: u32,
    pub part: String,
}
/// What is written on a module, such as F5-6000J3038F16G or KF432C16BB: the speed it is sold with.
pub fn sold(part: &str) -> Option<u32> {
    let b = part.trim().to_uppercase().into_bytes();
    let digits = |i: usize, n: usize| b.get(i..i + n).filter(|s| s.iter().all(u8::is_ascii_digit)).and_then(|s| std::str::from_utf8(s).ok()?.parse::<u32>().ok());
    let fits = |v: u32| (2400..=9600).contains(&v).then_some(v);
    // KF4 and KF5: the kind of memory, then the speed in hundreds
    if b.starts_with(b"KF4") || b.starts_with(b"KF5") {
        return digits(3, 2).and_then(|v| fits(match v { 26 => 2666, 29 => 2933, 37 => 3733, v => v * 100 }));
    }
    // four digits by themselves, and after them the letter that begins the timings
    (0..b.len()).find_map(|i| {
        let alone = i == 0 || !b[i - 1].is_ascii_digit();
        let next = b.get(i + 4).is_some_and(|c| matches!(c, b'C' | b'J')) && b.get(i + 5).is_some_and(u8::is_ascii_digit);
        (alone && next).then(|| digits(i, 4)).flatten().and_then(fits)
    })
}
/// The modules in the table every PC keeps about itself. `t` is the table without the eight bytes Windows puts before it.
pub fn sticks(t: &[u8]) -> Vec<Stick> {
    let mut v = vec![];
    let mut at = 0;
    while let Some(h) = t.get(at..at + 4) {
        let (kind, len) = (h[0], h[1] as usize);
        if len < 4 || kind == 127 { break }
        let Some(b) = t.get(at..at + len) else { break };
        // words follow, each ended by a zero, and one more zero ends them all
        let mut words = vec![];
        let mut i = at + len;
        loop {
            let Some(n) = t.get(i..).and_then(|r| r.iter().position(|c| *c == 0)) else { return v };
            if n == 0 { i += if words.is_empty() { 2 } else { 1 }; break }
            words.push(String::from_utf8_lossy(&t[i..i + n]).trim().to_string());
            i += n + 1
        }
        let w = |o: usize| b.get(o..o + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]));
        let d = |o: usize| b.get(o..o + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) & 0x7fff_ffff);
        if kind == 17 {
            let mb = match w(0x0c) { 0 | 0xffff => 0, 0x7fff => d(0x1c), s if s & 0x8000 != 0 => 0, s => s as u32 };
            let sp = |o: usize, more: usize| match w(o) { 0xffff => d(more), s => s as u32 };
            if mb > 0 {
                let part = b.get(0x1a).and_then(|n| words.get((*n as usize).checked_sub(1)?)).cloned().unwrap_or_default();
                v.push(Stick { mb, able: sp(0x15, 0x54), runs: sp(0x20, 0x58), part })
            }
        }
        at = i
    }
    v
}
/// Something that could be faster, why, and a button for it where Windows allows one.
pub struct Find {
    pub sym: &'static str,
    pub name: String,
    pub text: String,
    pub fix: Option<(String, Cmd)>,
}
pub fn look(mem: &[Stick], screens: &[Screen]) -> Vec<Find> {
    let mut v = vec![];
    for s in screens {
        let top = s.rates.iter().copied().max().unwrap_or(0);
        // 59 and 60 are the same thing to an eye
        if s.rate > 0 && top > s.rate + 5 {
            v.push(Find {
                sym: "monitor",
                name: format!("“{}” runs at {} Hz, not {top}", s.name, s.rate),
                text: "Everything on it could move more smoothly".into(),
                fix: Some((format!("Use {top} Hz"), Cmd::App("display".into(), format!("rate:{}:{top}", s.id)))),
            })
        }
    }
    let runs = mem.iter().map(|m| m.runs).filter(|r| *r > 0).min().unwrap_or(0);
    // the slowest module sets the pace for all
    let able = mem.iter().map(|m| m.able.max(sold(&m.part).unwrap_or(0))).min().unwrap_or(0);
    if runs > 0 && able > runs + 100 {
        v.push(Find { sym: "zap", name: format!("Your memory is made for {able} and runs at {runs}"), text: "Turn on XMP, EXPO or DOCP in your PC's BIOS. Games that depend on the processor gain the most".into(), fix: None })
    }
    // memory that is soldered in shows up as several modules
    if mem.len() == 1 && mem[0].mb >= 4096 {
        v.push(Find { sym: "zap", name: "One memory module does all the work".into(), text: format!("A second one like it ({} GB) lets the processor use both at once", mem[0].mb / 1024), fix: None })
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table(l: &[(u16, u16, u16, &str)]) -> Vec<u8> {
        let mut t = vec![0u8, 0x18, 0, 0];
        t.resize(0x18, 0);
        t.extend(b"Maker\0Two\0\0");
        for (mb, able, runs, part) in l {
            let mut b = vec![0u8; 0x54];
            (b[0], b[1]) = (17, 0x54);
            b[0x0c..0x0e].copy_from_slice(&mb.to_le_bytes());
            b[0x15..0x17].copy_from_slice(&able.to_le_bytes());
            b[0x20..0x22].copy_from_slice(&runs.to_le_bytes());
            (b[0x10], b[0x1a]) = (1, 2);
            t.extend(b);
            t.extend(format!("DIMM 1\0{part} \0\0").as_bytes())
        }
        // one without any words, then the end
        t.extend([1, 6, 0, 0, 0, 0, 0, 0, 127, 4, 0, 0, 0, 0]);
        t
    }
    #[test]
    fn modules_are_read() {
        let t = table(&[(16384, 4800, 4800, "F5-6000J3038F16G"), (0, 0, 0, ""), (16384, 4800, 4800, "F5-6000J3038F16G")]);
        let s = sticks(&t);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], Stick { mb: 16384, able: 4800, runs: 4800, part: "F5-6000J3038F16G".into() });
        // broken off anywhere, it ends quietly
        for n in 0..t.len() { sticks(&t[..n]); }
        assert!(look(&s, &[])[0].name.contains("made for 6000 and runs at 4800"));
    }
    #[test]
    fn names_of_modules() {
        assert_eq!([sold("F4-3600C16-8GVKC"), sold("CMK32GX4M2E3200C16"), sold("KF432C16BB/8"), sold("KF560C36-16"), sold("M471A1K43CB1-CTD"), sold("CT8G4SFRA32A.C8FE"), sold("HMA81GS6CJR8N-VK"), sold("")], [Some(3600), Some(3200), Some(3200), Some(6000), None, None, None, None]);
    }
    #[test]
    fn only_what_is_missing_is_told() {
        let ok = |able, runs| Stick { mb: 8192, able, runs, part: String::new() };
        assert!(look(&[ok(3200, 3200), ok(3200, 3200)], &[]).is_empty() && look(&[], &[]).is_empty());
        // the slower of two is the limit
        assert!(look(&[ok(3200, 2666), ok(2666, 2666)], &[]).is_empty());
        assert_eq!(look(&[ok(3200, 3200)], &[]).len(), 1);
        let s = |rate, rates: &[u32]| Screen { id: "a".into(), name: "Desk".into(), rate, rates: rates.to_vec(), ..Default::default() };
        assert!(look(&[], &[s(60, &[60, 59]), s(144, &[144, 60])]).is_empty());
        let f = look(&[], &[s(60, &[144, 60])]);
        assert!(f.len() == 1 && f[0].fix.as_ref().unwrap().0 == "Use 144 Hz");
    }
}
