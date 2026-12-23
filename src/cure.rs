//! Finds what was added to an app after its maker finished it, and takes it out again.
//!
//! A signed program carries the fingerprint its maker took of it. When the contents no longer fit, something changed
//! them. The usual infection adds a part at the end and makes the program start there; undoing that is tried step by
//! step, and a repair only counts when the maker's own fingerprint fits again. Nothing is ever guessed into place.
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384};

fn u16at(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?) as usize)
}
fn u32at(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize)
}
fn put(d: &mut [u8], o: usize, v: usize) {
    d[o..o + 4].copy_from_slice(&(v as u32).to_le_bytes())
}
/// Where things are in a program's header.
#[derive(Clone, Debug)]
struct Head {
    count: usize,
    entry: usize,
    image: usize,
    sum: usize,
    /// The entry that points at the signature
    sig: usize,
    table: usize,
    align: usize,
    first: usize,
}
impl Head {
    fn of(d: &[u8]) -> Option<Head> {
        let h = u32at(d, 0x3c)?;
        if !d.starts_with(b"MZ") || d.get(h..h + 4)? != b"PE\0\0" {
            return None;
        }
        let o = h + 24;
        let dirs = o + if u16at(d, o)? == 0x20b { 112 } else { 96 };
        let table = o + u16at(d, h + 20)?;
        let count = u16at(d, h + 6)?;
        if count == 0 || count > 96 || d.len() < table + count * 40 || d.len() < dirs + 40 {
            return None;
        }
        Some(Head { count: h + 6, entry: o + 16, image: o + 56, sum: o + 64, sig: dirs + 32, table, align: u32at(d, o + 32)?.max(1), first: count })
    }
    /// Memory size, memory place, file size, file place, flags of a section
    fn part(&self, d: &[u8], i: usize) -> Option<[usize; 5]> {
        let s = self.table + i * 40;
        Some([u32at(d, s + 8)?, u32at(d, s + 12)?, u32at(d, s + 16)?, u32at(d, s + 20)?, u32at(d, s + 36)?])
    }
}
/// The maker's fingerprint, and where the signature lies in the file.
#[derive(Clone, Debug, PartialEq)]
struct Seal {
    print: Vec<u8>,
    at: usize,
    len: usize,
}
/// The fingerprint inside a signature: a type's name followed by its bytes, as the standard writes it.
fn print_in(b: &[u8]) -> Option<Vec<u8>> {
    // the part that says "what follows is about a Windows program"
    const ABOUT: &[u8] = &[0x06, 0x0a, 0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x0f];
    let from = find(b, ABOUT)? + ABOUT.len();
    let near = &b[from..b.len().min(from + 400)];
    for (id, n) in [
        (&[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0x04, 0x20][..], 32usize),
        (&[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02, 0x05, 0x00, 0x04, 0x30][..], 48),
        (&[0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14][..], 20),
    ] {
        if let Some(i) = find(near, id) {
            return near.get(i + id.len()..i + id.len() + n).map(|s| s.to_vec());
        }
    }
    None
}
fn find(b: &[u8], w: &[u8]) -> Option<usize> {
    b.windows(w.len()).position(|x| x == w)
}
/// Reads the signature the header points at, or looks for one an infection cut loose.
fn seal(d: &[u8], h: &Head) -> Option<Seal> {
    let at = |o: usize| -> Option<Seal> {
        let l = u32at(d, o)?;
        // revision 2.0, a standard signature
        if l < 64 || l > 1 << 22 || d.get(o + 4..o + 8)? != [0, 2, 2, 0] {
            return None;
        }
        Some(Seal { print: print_in(d.get(o + 8..o + l)?)?, at: o, len: (l + 7) & !7 })
    };
    let o = u32at(d, h.sig)?;
    if o > 0 {
        if let Some(mut s) = at(o) {
            s.len = u32at(d, h.sig + 4)?.max(s.len);
            return Some(s);
        }
    }
    // it always starts at a multiple of eight, after the contents
    let end = (0..h.first).filter_map(|i| h.part(d, i)).map(|p| p[3]).min().unwrap_or(0);
    let mut i = (end + 7) & !7;
    while i + 16 < d.len() {
        if d[i + 4..i + 8] == [0, 2, 2, 0] && d[i + 8] == 0x30 {
            if let Some(s) = at(i) {
                return Some(s);
            }
        }
        i += 8
    }
    None
}
/// Takes a program's fingerprint the way the signing standard says: everything but the checksum and the signature.
fn print_of<D: Digest>(d: &[u8], h: &Head, at: usize, len: usize) -> Option<Vec<u8>> {
    let mut x = D::new();
    x.update(d.get(..h.sum)?);
    x.update(d.get(h.sum + 4..h.sig)?);
    x.update(d.get(h.sig + 8..at)?);
    x.update(d.get((at + len).min(d.len())..)?);
    Some(x.finalize().to_vec())
}
fn fits(d: &[u8], h: &Head, s: &Seal) -> bool {
    let p = match s.print.len() {
        20 => print_of::<Sha1>(d, h, s.at, s.len),
        48 => print_of::<Sha384>(d, h, s.at, s.len),
        _ => print_of::<Sha256>(d, h, s.at, s.len),
    };
    p.as_ref() == Some(&s.print)
}
/// Whether a signed program is still what its maker signed. None when it isn't signed at all.
pub fn intact(d: &[u8]) -> Option<bool> {
    let h = Head::of(d)?;
    let s = seal(d, &h)?;
    Some(u32at(d, h.sig)? == s.at && fits(d, &h, &s))
}
/// Whether a program begins in a part that was hung on at the end and may rewrite itself, as infected ones do.
pub fn starts_at_the_end(d: &[u8]) -> bool {
    (|| {
        let h = Head::of(d)?;
        let l = h.part(d, h.first.checked_sub(1).filter(|i| *i > 1)?)?;
        let e = u32at(d, h.entry)?;
        Some(e >= l[1] && e < l[1] + l[0].max(l[2]) && l[4] & 0xa000_0000 == 0xa000_0000)
    })()
    .unwrap_or(false)
}
/// Gives back the program as its maker signed it, if that can be proven.
pub fn cure(d: &[u8]) -> Option<Vec<u8>> {
    let mut o = rebuild(d)?;
    let h = Head::of(&o)?;
    let c = checksum(&o, h.sum);
    put(&mut o, h.sum, c);
    Some(o)
}
/// The simple sum in a program's header, which isn't part of what is signed.
fn checksum(d: &[u8], at: usize) -> usize {
    let mut s = 0u64;
    for (i, c) in d.chunks(2).enumerate() {
        if i * 2 == at || i * 2 == at + 2 {
            continue;
        }
        s += c[0] as u64 | (*c.get(1).unwrap_or(&0) as u64) << 8;
        s = (s & 0xffff) + (s >> 16)
    }
    ((s & 0xffff) + (s >> 16)) as usize + d.len()
}
fn rebuild(d: &[u8]) -> Option<Vec<u8>> {
    let h = Head::of(d)?;
    let s = seal(d, &h)?;
    if intact(d)? {
        return None;
    }
    // the original ended with its signature; whatever comes after was added
    let end = (s.at + s.len).min(d.len());
    let mut o = d[..end].to_vec();
    put(&mut o, h.sig, s.at);
    put(&mut o, h.sig + 4, end - s.at);
    if fits(&o, &h, &s) {
        return Some(o);
    }
    let parts: Vec<[usize; 5]> = (0..h.first).filter_map(|i| h.part(d, i)).collect();
    // parts whose contents lie past the signature can't have been there
    let mut keep = parts.len();
    while keep > 1 && parts[keep - 1][3] >= s.at && parts[keep - 1][2] > 0 {
        keep -= 1
    }
    let added: Vec<usize> = (keep..parts.len()).collect();
    if added.is_empty() {
        return None;
    }
    let foreign: Vec<&[u8]> = added.iter().filter_map(|i| d.get(parts[*i][3]..(parts[*i][3] + parts[*i][2]).min(d.len()))).collect();
    for i in &added {
        let t = h.table + i * 40;
        o[t..t + 40].fill(0)
    }
    o[h.count..h.count + 2].copy_from_slice(&(keep as u16).to_le_bytes());
    let last = parts[keep - 1];
    // the usual size in memory, or the one the added part was put behind
    let mut sizes = vec![(last[1] + last[0].max(1)).div_ceil(h.align) * h.align, parts[keep][1]];
    sizes.dedup();
    // where the program began before: the intruder has to know it, to start the real one afterwards
    let runs = |v: usize| parts[..keep].iter().any(|p| p[4] & 0x2000_0000 != 0 && v >= p[1] && v < p[1] + p[0]);
    let now = u32at(d, h.entry)?;
    let base = if u16at(d, h.entry - 16)? == 0x20b { u32at(d, h.entry + 8)? } else { u32at(d, h.entry + 12)? };
    let mut tries = vec![now];
    for f in foreign {
        let at = parts[keep][1];
        for i in 0..f.len().saturating_sub(3) {
            let v = u32at(f, i)?;
            // as it is, as a full address, or as the distance of a jump back
            for c in [v, v.wrapping_sub(base) & 0xffff_ffff, (at + i + 4).wrapping_add(v as u32 as i32 as usize) & 0xffff_ffff] {
                if runs(c) && !tries.contains(&c) {
                    tries.push(c)
                }
            }
        }
    }
    // the header is hashed first, so each try costs a whole pass: keep that within a few seconds
    let most = ((3usize << 30) / o.len().max(1)).clamp(8, 4000);
    for flags in [None, Some(last[4] & !0x8000_0000)] {
        if let Some(f) = flags {
            put(&mut o, h.table + (keep - 1) * 40 + 36, f)
        }
        for size in &sizes {
            put(&mut o, h.image, *size);
            for e in tries.iter().take(most / sizes.len()) {
                put(&mut o, h.entry, *e);
                if fits(&o, &h, &s) {
                    return Some(o);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- apps made of scripts

/// Discord starts through one short line. Password thieves like to add their own below it.
pub const DISCORD: &str = "module.exports = require('./core.asar');";
pub fn is_discord_start(path: &str) -> bool {
    let p = path.replace('\\', "/").to_lowercase();
    p.ends_with("/index.js") && p.contains("/discord_desktop_core")
}
/// Whether that file does more than start Discord, and whether what was added sends something out.
pub fn discord_changed(text: &str) -> (bool, bool) {
    let t = text.trim().trim_end_matches(';').replace('"', "'");
    let own = t == DISCORD.trim_end_matches(';');
    let l = text.to_lowercase();
    let out = ["webhook", "authorization", "token", "password", "atob(", "fromcharcode", "eval(", "_0x", "child_process", "https.request"].iter().filter(|w| l.contains(*w)).count() >= 2;
    (!own, !own && out)
}
/// What a browser's shortcut has after the program, if it doesn't belong there.
pub fn extra_in_shortcut(target: &str, args: &str) -> Option<&'static str> {
    let t = target.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    if !["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "wayfarer.exe"].contains(&t.as_str()) {
        return None;
    }
    let a = args.to_lowercase();
    // app windows and profiles are ordinary
    if a.contains("--app=") || a.contains("--app-id=") {
        return None;
    }
    if a.contains("--load-extension") {
        Some("Loads an extension into your browser every time it opens")
    } else if a.contains("--remote-debugging") {
        Some("Lets other programs control your browser")
    } else if a.split_whitespace().any(|w| w.trim_matches('"').starts_with("http")) {
        Some("Opens a website every time you open your browser")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A small program in two parts, signed the way the standard describes, except that nobody vouches for it.
    fn signed(wide: bool) -> Vec<u8> {
        let mut d = vec![0u8; 0x400];
        d[..2].copy_from_slice(b"MZ");
        put(&mut d, 0x3c, 0x80);
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x86] = 3;
        let opt = if wide { 240usize } else { 224 };
        d[0x94..0x96].copy_from_slice(&(opt as u16).to_le_bytes());
        let o = 0x98;
        d[o..o + 2].copy_from_slice(&if wide { 0x20bu16 } else { 0x10b }.to_le_bytes());
        put(&mut d, o + 16, 0x1234);
        put(&mut d, o + if wide { 24 } else { 28 }, 0x40_0000);
        put(&mut d, o + 32, 0x1000);
        put(&mut d, o + 56, 0x4000);
        put(&mut d, o + if wide { 108 } else { 92 }, 16);
        for (i, (va, raw, fl)) in [(0x1000, 0x400, 0x6000_0020usize), (0x2000, 0xa00, 0x4000_0040), (0x3000, 0xc00, 0x4000_0040)].into_iter().enumerate() {
            let t = o + opt + i * 40;
            d[t..t + 4].copy_from_slice(b".par");
            for (k, v) in [(8, 0x500), (12, va), (16, [0x600, 0x200, 0x200][i]), (20, raw), (36, fl)] {
                put(&mut d, t + k, v)
            }
        }
        d.extend((0..0xa00).map(|i| (i * 7 % 251) as u8));
        let h = Head::of(&d).unwrap();
        let at = d.len();
        let len = 0x80;
        put(&mut d, h.sig, at);
        put(&mut d, h.sig + 4, len);
        let p = print_of::<Sha256>(&d, &h, at, 0).unwrap();
        let mut c = vec![0u8; len];
        put(&mut c, 0, len);
        c[4..8].copy_from_slice(&[0, 2, 2, 0]);
        let body: Vec<u8> = [&[0x30, 0x70][..], &[0x06, 0x0a, 0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x0f], &[0x30, 0x31, 0x30, 0x0d, 0x06, 0x09], &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0x04, 0x20], &p].concat();
        c[8..8 + body.len()].copy_from_slice(&body);
        d.extend(c);
        let c = checksum(&d, h.sum);
        put(&mut d, h.sum, c);
        d
    }
    /// Adds a part at the end that runs first and knows where the program really begins.
    fn infect(d: &[u8], hide_seal: bool, how: u8) -> Vec<u8> {
        let mut d = d.to_vec();
        let h = Head::of(&d).unwrap();
        let old = u32at(&d, h.entry).unwrap();
        let raw = d.len();
        let (n, place) = (h.first, u32at(&d, h.image).unwrap());
        let t = h.table + n * 40;
        for (k, v) in [(8, 0x200), (12, place), (16, 0x200), (20, raw), (36, 0xe000_0020)] {
            put(&mut d, t + k, v)
        }
        d[h.count] = n as u8 + 1;
        put(&mut d, h.entry, place + 0x10);
        put(&mut d, h.image, place + 0x1000);
        put(&mut d, h.sum, 0x1111);
        if hide_seal {
            put(&mut d, h.sig, 0);
            put(&mut d, h.sig + 4, 0)
        }
        let mut v = vec![0x90u8; 0x200];
        match how {
            0 => put(&mut v, 0x40, old),
            1 => put(&mut v, 0x41, old + 0x40_0000),
            _ => put(&mut v, 0x43, (old as i64 - (place + 0x43 + 4) as i64) as u32 as usize),
        }
        d.extend(v);
        d
    }
    #[test]
    fn an_added_part_is_found_and_taken_out() {
        for wide in [true, false] {
            let good = signed(wide);
            assert_eq!(intact(&good), Some(true));
            assert!(!starts_at_the_end(&good) && cure(&good).is_none());
            for hide in [false, true] {
                for how in 0..3 {
                    let bad = infect(&good, hide, how);
                    assert_eq!(intact(&bad), Some(false));
                    assert!(starts_at_the_end(&bad));
                    let back = cure(&bad).unwrap_or_else(|| panic!("{wide} {hide} {how}"));
                    assert!(back == good, "{wide} {hide} {how}");
                }
            }
        }
    }
    #[test]
    fn an_unusual_size_in_memory() {
        let mut g = signed(true);
        let h = Head::of(&g).unwrap();
        put(&mut g, h.image, 0x9000);
        let at = u32at(&g, h.sig).unwrap();
        let p = print_of::<Sha256>(&g, &h, at, 0x80).unwrap();
        let k = find(&g[at..], &[0x05, 0x00, 0x04, 0x20]).unwrap() + at + 4;
        g[k..k + 32].copy_from_slice(&p);
        let c = checksum(&g, h.sum);
        put(&mut g, h.sum, c);
        assert_eq!(intact(&g), Some(true));
        assert_eq!(cure(&infect(&g, true, 1)), Some(g))
    }
    #[test]
    fn no_proof_no_repair() {
        let mut d = infect(&signed(true), false, 0);
        d[0x500] ^= 1; // the program itself was changed as well
        assert_eq!((intact(&d), cure(&d)), (Some(false), None));
        assert_eq!(intact(b"MZ"), None);
        let g = signed(true);
        for i in (0..g.len()).step_by(3) {
            let _ = (intact(&g[..i]), cure(&g[..i]));
        }
        // something merely hung on behind the signature
        let mut t = g.clone();
        t.extend(b"more");
        assert_eq!(cure(&t), Some(g));
    }
    #[test]
    fn apps_made_of_scripts() {
        assert_eq!(discord_changed("module.exports = require('./core.asar');\n"), (false, false));
        assert_eq!(discord_changed("require('C:/x/betterdiscord.asar');\nmodule.exports = require(\"./core.asar\");"), (true, false));
        assert_eq!(discord_changed("const w='https://discord.com/api/webhooks/1'; send(token); module.exports = require('./core.asar');"), (true, true));
        assert!(is_discord_start(r"C:\Users\x\AppData\Local\Discord\app-1.0.9\modules\discord_desktop_core-1\discord_desktop_core\index.js"));
        assert!(extra_in_shortcut(r"C:\x\chrome.exe", "http://search.example").is_some() && extra_in_shortcut(r"C:\x\chrome.exe", "--profile-directory=\"Profile 1\"").is_none());
        assert!(extra_in_shortcut(r"C:\x\chrome.exe", "--app=https://mail.example").is_none() && extra_in_shortcut(r"C:\x\notepad.exe", "http://x").is_none());
    }
    /// Set SS_SIGNED to a folder with really signed programs.
    #[test]
    fn real_signatures() {
        let Some(root) = std::env::var_os("SS_SIGNED") else { return };
        let (mut todo, mut n) = (vec![std::path::PathBuf::from(root)], [0, 0, 0]);
        while let Some(p) = todo.pop() {
            for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
                if e.file_type().map_or(false, |t| t.is_dir()) {
                    todo.push(e.path())
                } else if matches!(e.path().extension().and_then(|x| x.to_str()), Some("exe" | "dll")) {
                    let Ok(d) = std::fs::read(e.path()) else { continue };
                    let r = intact(&d);
                    n[match r { None => 0, Some(true) => 1, _ => 2 }] += 1;
                    if r == Some(false) {
                        println!("CHANGED {}", e.path().display())
                    }
                    // hang a harmless part on a real program, then take it out again
                    let h = Head::of(&d);
                    if let (Some(true), Some(_)) = (r, h.filter(|h| d.len() < 6 << 20 && d[h.table + h.first * 40..][..40].iter().all(|b| *b == 0))) {
                        let back = cure(&infect(&d, n[1] % 2 == 0, 2));
                        // a few makers leave the sum in the header empty; nothing reads it
                        let same = back.map_or(false, |mut b| {
                            let c = u32at(&d, Head::of(&d).unwrap().sum).unwrap();
                            let x = b == d;
                            put(&mut b, Head::of(&d).unwrap().sum, c);
                            if !x && b == d {
                                println!("SUM ONLY")
                            }
                            b == d
                        });
                        println!("{} {}", if same { "REPAIRED" } else { "FAILED" }, e.path().display())
                    }
                }
            }
        }
        // for trying the whole path by hand: writes an infected copy of one file
        if let (Some(a), Some(b)) = (std::env::var_os("SS_INFECT"), std::env::var_os("SS_INFECTED")) {
            std::fs::write(b, infect(&std::fs::read(a).unwrap(), false, 2)).unwrap()
        }
        println!("SIGNED unsigned {}, intact {}, changed {}", n[0], n[1], n[2])
    }
}
