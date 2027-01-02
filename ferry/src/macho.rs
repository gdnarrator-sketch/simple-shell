//! Reads a program made for the Mac (a Mach-O file), puts it into memory and ties it to what it needs.
use crate::mem::{self, May};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, String>;
fn bad<T>() -> Res<T> { Err("The program is damaged, or made in a way the layer doesn't know.".into()) }
pub fn le32(d: &[u8], at: usize) -> Res<u32> { d.get(at..).and_then(|d| d.get(..4)).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or(()).or_else(|_| bad()) }
pub fn le64(d: &[u8], at: usize) -> Res<u64> { d.get(at..).and_then(|d| d.get(..8)).map(|b| u64::from_le_bytes(b.try_into().unwrap())).ok_or(()).or_else(|_| bad()) }
fn be32(d: &[u8], at: usize) -> Res<u32> { le32(d, at).map(u32::swap_bytes) }
fn part(d: &[u8], at: usize, n: usize) -> Res<&[u8]> { at.checked_add(n).and_then(|e| d.get(at..e)).ok_or(()).or_else(|_| bad()) }
fn text(d: &[u8]) -> String { String::from_utf8_lossy(d.split(|b| *b == 0).next().unwrap_or(&[])).into_owned() }

pub const INTEL: u32 = 0x0100_0007;
pub const APPLE: u32 = 0x0100_000c;
/// The processors a file has code for, and where each part lies.
pub fn arches(d: &[u8]) -> Res<Vec<(u32, usize, usize)>> {
    match be32(d, 0)? {
        0xcafe_babe => (0..be32(d, 4)?.min(32) as usize).map(|i| { let a = 8 + i * 20; Ok((be32(d, a)?, be32(d, a + 8)? as usize, be32(d, a + 12)? as usize)) }).collect(),
        0xcffa_edfe => Ok(vec![(le32(d, 4)?, 0, d.len())]),
        0xcefa_edfe => Err("It is a program for very old Macs (32 bit). Those can't be opened.".into()),
        _ => Err("It isn't a program for the Mac.".into()),
    }
}
#[derive(Clone, Debug)]
pub struct Section { pub seg: String, pub name: String, pub at: u64, pub size: u64, pub kind: u8 }
#[derive(Clone, Debug)]
pub struct Segment { pub name: String, pub at: u64, pub size: u64, pub off: u64, pub fill: u64, pub may: i32 }
#[derive(Clone, Debug, PartialEq)]
pub enum Start { Main(u64), Thread(u64), None }
/// What a file says about itself.
#[derive(Clone, Debug)]
pub struct Head {
    pub kind: u32, pub segs: Vec<Segment>, pub secs: Vec<Section>, pub libs: Vec<(String, bool)>, pub rpaths: Vec<String>, pub start: Start,
    pub chain: Option<(usize, usize)>, pub info: Option<[(usize, usize); 5]>, pub trie: Option<(usize, usize)>, pub syms: Option<[usize; 4]>, pub own: Option<String>, pub locked: bool, pub stack: u64,
}
impl Head {
    pub fn read(d: &[u8]) -> Res<Head> {
        let mut h = Head { kind: le32(d, 12)?, segs: vec![], secs: vec![], libs: vec![], rpaths: vec![], start: Start::None, chain: None, info: None, trie: None, syms: None, own: None, locked: false, stack: 0 };
        let mut at = 32;
        let two = |at: usize| -> Res<(usize, usize)> { Ok((le32(d, at)? as usize, le32(d, at + 4)? as usize)) };
        for _ in 0..le32(d, 16)? {
            let (c, n) = (le32(d, at)?, le32(d, at + 4)? as usize);
            if n < 8 { return bad() }
            let name = |o: usize| -> Res<String> { Ok(text(part(d, at + o, n.saturating_sub(o))?)) };
            match c {
                0x19 => {
                    let seg = text(part(d, at + 8, 16)?);
                    h.segs.push(Segment { name: seg.clone(), at: le64(d, at + 24)?, size: le64(d, at + 32)?, off: le64(d, at + 40)?, fill: le64(d, at + 48)?, may: le32(d, at + 60)? as i32 });
                    for i in 0..le32(d, at + 64)? as usize {
                        let s = at + 72 + i * 80;
                        h.secs.push(Section { name: text(part(d, s, 16)?), seg: text(part(d, s + 16, 16)?), at: le64(d, s + 32)?, size: le64(d, s + 40)?, kind: le32(d, s + 64)? as u8 })
                    }
                }
                0x2 => h.syms = Some([le32(d, at + 8)? as usize, le32(d, at + 12)? as usize, le32(d, at + 16)? as usize, le32(d, at + 20)? as usize]),
                0xc | 0x8000_0018 | 0x8000_001f | 0x20 | 0x8000_0023 => h.libs.push((name(le32(d, at + 8)? as usize)?, c == 0x8000_0018)),
                0xd => h.own = Some(name(le32(d, at + 8)? as usize)?),
                0x8000_001c => h.rpaths.push(name(le32(d, at + 8)? as usize)?),
                0x8000_0028 => { h.start = Start::Main(le64(d, at + 8)?); h.stack = le64(d, at + 16)? }
                0x5 => h.start = Start::Thread(le64(d, at + 16 + 16 * 8)?),
                0x22 | 0x8000_0022 => h.info = Some([two(at + 8)?, two(at + 16)?, two(at + 24)?, two(at + 32)?, two(at + 40)?]),
                0x8000_0034 => h.chain = Some(two(at + 8)?),
                0x8000_0033 => h.trie = Some(two(at + 8)?),
                0x2c => h.locked = le32(d, at + 16)? != 0,
                _ => {}
            }
            at += n
        }
        Ok(h)
    }
    /// The names it asks others for, each with the number of the library that should have it.
    pub fn wants(&self, d: &[u8]) -> Res<Vec<(String, i32, bool)>> {
        let mut v = vec![];
        if let Some((o, n)) = self.chain { for i in chain_names(part(d, o, n)?)? { v.push((i.0, i.1, i.3)) } }
        if let Some(l) = self.info { for (k, (o, n)) in [(0, l[1]), (1, l[2]), (2, l[3])] { binds(part(d, o, n)?, k == 2, &mut |b| { if k != 1 { v.push((b.name.to_string(), b.lib, b.weak)) } Ok(()) })? } }
        v.sort(); v.dedup_by(|a, b| a.0 == b.0);
        Ok(v)
    }
}
fn uleb(d: &[u8], at: &mut usize) -> Res<u64> {
    let (mut v, mut s) = (0u64, 0);
    loop { let Some(b) = d.get(*at) else { return bad() }; *at += 1; if s < 64 { v |= ((b & 127) as u64) << s } s += 7; if b & 128 == 0 { return Ok(v) } }
}
fn sleb(d: &[u8], at: &mut usize) -> Res<i64> {
    let (mut v, mut s) = (0i64, 0);
    loop { let Some(b) = d.get(*at) else { return bad() }; *at += 1; if s < 64 { v |= ((b & 127) as i64) << s } s += 7; if b & 128 == 0 { if s < 64 && b & 64 != 0 { v |= -1 << s } return Ok(v) } }
}
struct Bind<'a> { seg: usize, off: u64, name: &'a str, lib: i32, add: i64, weak: bool }
/// The older list of ties: a small language of its own.
fn binds(d: &[u8], lazy: bool, f: &mut dyn FnMut(Bind) -> Res<()>) -> Res<()> {
    let (mut at, mut seg, mut off, mut name, mut lib, mut add, mut weak) = (0, 0usize, 0u64, String::new(), 0i32, 0i64, false);
    while at < d.len() {
        let (op, im) = (d[at] & 0xf0, (d[at] & 15) as u64);
        at += 1;
        let mut go = |off: &mut u64, n: u64| -> Res<()> { f(Bind { seg, off: *off, name: &name, lib, add, weak })?; *off = off.wrapping_add(8).wrapping_add(n); Ok(()) };
        match op {
            0x00 => if !lazy { break },
            0x10 => lib = im as i32,
            0x20 => lib = uleb(d, &mut at)? as i32,
            0x30 => lib = if im == 0 { 0 } else { (im as i32) - 16 },
            0x40 => { weak = im & 1 != 0; let e = d[at..].iter().position(|b| *b == 0).ok_or(()).or_else(|_| bad())?; name = String::from_utf8_lossy(&d[at..at + e]).into_owned(); at += e + 1 }
            0x50 => {}
            0x60 => add = sleb(d, &mut at)?,
            0x70 => { seg = im as usize; off = uleb(d, &mut at)? }
            0x80 => off = off.wrapping_add(uleb(d, &mut at)?),
            0x90 => go(&mut off, 0)?,
            0xa0 => { let n = uleb(d, &mut at)?; go(&mut off, n)? }
            0xb0 => go(&mut off, im * 8)?,
            0xc0 => { let (c, s) = (uleb(d, &mut at)?, uleb(d, &mut at)?); if c > 10_000_000 { return bad() } for _ in 0..c { go(&mut off, s)? } }
            _ => return bad(),
        }
    }
    Ok(())
}
fn rebases(d: &[u8], f: &mut dyn FnMut(usize, u64) -> Res<()>) -> Res<()> {
    let (mut at, mut seg, mut off) = (0, 0usize, 0u64);
    while at < d.len() {
        let (op, im) = (d[at] & 0xf0, (d[at] & 15) as u64);
        at += 1;
        let (n, skip) = match op {
            0x00 => break, 0x10 => (0, 0), 0x20 => { seg = im as usize; off = uleb(d, &mut at)?; (0, 0) }
            0x30 => { off = off.wrapping_add(uleb(d, &mut at)?); (0, 0) } 0x40 => { off = off.wrapping_add(im * 8); (0, 0) }
            0x50 => (im, 0), 0x60 => (uleb(d, &mut at)?, 0), 0x70 => (1, uleb(d, &mut at)?), 0x80 => (uleb(d, &mut at)?, uleb(d, &mut at)?), _ => return bad(),
        };
        if n > 50_000_000 { return bad() }
        for _ in 0..n { f(seg, off)?; off = off.wrapping_add(8).wrapping_add(skip) }
    }
    Ok(())
}
/// The names in the newer list of ties: name, library, what to add, whether it may be missing.
fn chain_names(d: &[u8]) -> Res<Vec<(String, i32, i64, bool)>> {
    let (io, so, n, f) = (le32(d, 8)? as usize, le32(d, 12)? as usize, le32(d, 16)? as usize, le32(d, 20)?);
    if le32(d, 24)? != 0 || n > 1_000_000 { return bad() }
    (0..n).map(|i| {
        let lib = |l: u32, big: bool| if big { if l > 0xfff0 { l as u16 as i16 as i32 } else { l as i32 } } else if l > 0xf0 { l as u8 as i8 as i32 } else { l as i32 };
        let (l, w, o, a) = match f {
            1 => { let v = le32(d, io + i * 4)?; (lib(v & 255, false), v >> 8 & 1, v >> 9, 0) }
            2 => { let v = le32(d, io + i * 8)?; (lib(v & 255, false), v >> 8 & 1, v >> 9, le32(d, io + i * 8 + 4)? as i32 as i64) }
            3 => { let v = le64(d, io + i * 16)?; (lib(v as u32 & 0xffff, true), (v >> 16) as u32 & 1, (v >> 32) as u32, le64(d, io + i * 16 + 8)? as i64) }
            _ => return bad(),
        };
        Ok((text(d.get(so + o as usize..).unwrap_or(&[])), l, a, w != 0))
    }).collect()
}
/// Something that is in memory now.
pub struct Image {
    pub path: PathBuf, pub head: Head, pub base: usize, pub slide: usize, pub size: usize, pub exports: HashMap<String, usize>,
    /// What each thread gets a copy of
    pub tls: Option<(usize, usize, usize)>,
}
impl Image {
    pub fn sec(&self, name: &str) -> Option<(usize, usize)> { self.head.secs.iter().find(|s| s.name == name && s.size > 0).map(|s| (self.slide.wrapping_add(s.at as usize), s.size as usize)) }
}
/// Puts it into memory as it is, without ties. Everything may be written until `seal`.
pub fn place(path: &Path, d: &[u8]) -> Res<Image> {
    let Some((_, o, n)) = arches(d)?.into_iter().find(|a| a.0 == INTEL) else { return Err("It is only made for Macs with Apple's own chips. The layer can run what is made for Intel Macs.".into()) };
    let d = part(d, o, n)?;
    let head = Head::read(d)?;
    if head.locked { return Err("It comes from Apple's App Store and is locked to one account.".into()) }
    let real: Vec<&Segment> = head.segs.iter().filter(|s| s.may != 0 || s.fill > 0).collect();
    let (Some(lo), Some(hi)) = (real.iter().map(|s| s.at).min(), real.iter().map(|s| s.at.saturating_add(s.size)).max()) else { return bad() };
    if hi <= lo || hi - lo > 4 << 30 { return bad() }
    let size = mem::up((hi - lo) as usize);
    let Some(base) = mem::take(0, size, May::RW) else { return Err("There isn't enough memory for it.".into()) };
    let slide = base.wrapping_sub(lo as usize);
    for s in &real {
        let f = part(d, s.off as usize, s.fill.min(s.size) as usize)?;
        unsafe { std::ptr::copy_nonoverlapping(f.as_ptr(), slide.wrapping_add(s.at as usize) as *mut u8, f.len()) }
    }
    let mut i = Image { path: path.into(), base, slide, size, exports: HashMap::new(), tls: None, head };
    exports(d, &mut i)?;
    // the template for what each thread has for itself
    let t: Vec<&Section> = i.head.secs.iter().filter(|s| matches!(s.kind, 0x11 | 0x12)).collect();
    if let (Some(a), Some(z)) = (t.iter().map(|s| s.at).min(), t.iter().map(|s| s.at + s.size).max()) {
        let full = t.iter().filter(|s| s.kind == 0x11).map(|s| s.at + s.size).max().unwrap_or(a);
        i.tls = Some((i.slide.wrapping_add(a as usize), (full - a) as usize, (z - a) as usize))
    }
    Ok(i)
}
fn exports(d: &[u8], i: &mut Image) -> Res<()> {
    let t = i.head.trie.or(i.head.info.map(|l| l[4])).filter(|t| t.1 > 0);
    if let Some((o, n)) = t {
        let d = part(d, o, n)?;
        let mut todo = vec![(0usize, String::new())];
        let mut seen = 0;
        while let Some((at, name)) = todo.pop() {
            seen += 1;
            if seen > 2_000_000 { return bad() }
            let mut p = at;
            let n = uleb(d, &mut p)? as usize;
            let kids = p + n;
            if n > 0 {
                let f = uleb(d, &mut p)?;
                // what only points to another library is looked for there
                if f & 8 == 0 { let a = uleb(d, &mut p)?; i.exports.insert(name.clone(), if f & 3 == 2 { a as usize } else { i.base.wrapping_add(a as usize) }); }
            }
            let mut p = kids;
            let Some(c) = d.get(p) else { return bad() };
            p += 1;
            for _ in 0..*c {
                let Some(e) = d.get(p..).and_then(|d| d.iter().position(|b| *b == 0)) else { return bad() };
                let s = format!("{name}{}", String::from_utf8_lossy(&d[p..p + e]));
                p += e + 1;
                todo.push((uleb(d, &mut p)? as usize, s))
            }
        }
    }
    // our own additions to Swift's library were named after they were built, and the packed list of names doesn't show that
    if (i.exports.is_empty() || path_ends(&i.path, "More.dylib")) && let Some([so, n, to, tn]) = i.head.syms {
        let names = part(d, to, tn)?;
        for k in 0..n {
            let e = part(d, so + k * 16, 16)?;
            if e[4] & 0xe0 == 0 && e[4] & 0x0e == 0x0e && e[4] & 1 != 0 { i.exports.insert(text(names.get(le32(e, 0)? as usize..).unwrap_or(&[])), i.slide.wrapping_add(le64(e, 8)? as usize)); }
        }
    }
    Ok(())
}
/// Ties it to what it needs. `find` gives the place of a name; for one that is nowhere it gives something that says so.
pub fn tie(d: &[u8], i: &Image, find: &mut dyn FnMut(&str, i32, bool) -> usize) -> Res<()> {
    let Some((_, o, n)) = arches(d)?.into_iter().find(|a| a.0 == INTEL) else { return bad() };
    let d = part(d, o, n)?;
    let inside = |a: usize| -> Res<*mut u64> { if a >= i.base && a + 8 <= i.base + i.size { Ok(a as *mut u64) } else { bad() } };
    let seg = |s: usize, o: u64| -> Res<*mut u64> { let Some(g) = i.head.segs.get(s) else { return bad() }; inside(i.slide.wrapping_add(g.at as usize).wrapping_add(o as usize)) };
    if let Some(l) = i.head.info {
        rebases(part(d, l[0].0, l[0].1)?, &mut |s, o| { let p = seg(s, o)?; unsafe { p.write_unaligned(p.read_unaligned().wrapping_add(i.slide as u64)) }; Ok(()) })?;
        for (k, lazy) in [(1, false), (3, true)] {
            binds(part(d, l[k].0, l[k].1)?, lazy, &mut |b| { let a = find(b.name, b.lib, b.weak); let p = seg(b.seg, b.off)?; unsafe { p.write_unaligned(if a == 0 { 0 } else { (a as i64).wrapping_add(b.add) as u64 }) }; Ok(()) })?
        }
        // the same thing in several libraries: all take the first one
        binds(part(d, l[2].0, l[2].1)?, false, &mut |b| { let a = find(b.name, -3, true); if a != 0 { let p = seg(b.seg, b.off)?; unsafe { p.write_unaligned((a as i64).wrapping_add(b.add) as u64) } } Ok(()) })?;
    }
    if let Some((o, n)) = i.head.chain {
        let c = part(d, o, n)?;
        let names: Vec<(usize, i64)> = chain_names(c)?.into_iter().map(|(n, l, a, w)| (find(&n, l, w), a)).collect();
        let so = le32(c, 4)? as usize;
        for k in 0..le32(c, so)? as usize {
            let o = le32(c, so + 4 + k * 4)? as usize;
            if o == 0 { continue }
            let s = so + o;
            let (page, kind, at, pages) = (le32(c, s + 4)? as usize & 0xffff, le32(c, s + 4)? >> 16, le64(c, s + 8)? as usize, le32(c, s + 20)? as usize & 0xffff);
            if !matches!(kind, 2 | 6) { return Err(format!("Its ties are of a kind the layer doesn't know ({kind}).")) }
            for p in 0..pages {
                let first = le32(c, s + 22 + p * 2).or_else(|_| le32(c, s + 20 + p * 2).map(|v| v >> 16))? & 0xffff;
                if first == 0xffff { continue }
                let mut a = i.base + at + p * page + first as usize;
                loop {
                    let q = inside(a)?;
                    let v = unsafe { q.read_unaligned() };
                    let next = (v >> 51 & 0xfff) as usize * 4;
                    let to = if v >> 63 != 0 {
                        let Some((t, add)) = names.get((v & 0xff_ffff) as usize) else { return bad() };
                        if *t == 0 { 0 } else { (*t as i64).wrapping_add(*add).wrapping_add((v >> 24 & 255) as i64) as u64 }
                    } else { let (t, high) = (v & 0xf_ffff_ffff, v >> 36 & 255); (if kind == 2 { i.slide } else { i.base } as u64).wrapping_add(t) | high << 56 };
                    unsafe { q.write_unaligned(to) };
                    if next == 0 { break }
                    a += next
                }
            }
        }
    }
    Ok(())
}
/// From now on each part may only do what it is meant to.
pub fn seal(i: &Image) {
    for s in &i.head.segs { if s.may != 0 && s.size > 0 { mem::allow(i.slide.wrapping_add(s.at as usize) & !4095, mem::up(s.size as usize), May::of(s.may)); } }
}

fn path_ends(p: &std::path::Path, e: &str) -> bool { p.to_string_lossy().ends_with(e) }
