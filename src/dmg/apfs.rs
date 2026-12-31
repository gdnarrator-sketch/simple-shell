//! The newer of Apple's two file systems, APFS. What is needed to list and read files; nothing is ever written.
use super::volume::{Body, Ext, Item, Kind, Squeeze};
use super::*;
use std::collections::{HashMap, HashSet};

struct Node { b: Vec<u8>, leaf: bool, keys: Vec<((usize, usize), (usize, usize))> }
struct Box_ { at: u64, block: u64 }
impl Box_ {
    fn block(&self, d: &mut Disk, n: u64) -> Res<Vec<u8>> { d.take(n.checked_mul(self.block).and_then(|a| a.checked_add(self.at)).ok_or_else(|| odd(()))?, self.block as usize) }
    fn node(&self, d: &mut Disk, n: u64) -> Res<Node> {
        let b = self.block(d, n)?;
        let (flags, count) = (le16(&b, 32)?, le32(&b, 36)? as usize);
        let (toc, tocs) = (56 + le16(&b, 40)? as usize, le16(&b, 42)? as usize);
        let keys0 = toc + tocs;
        let end = b.len() - if flags & 1 != 0 { 40 } else { 0 };
        let mut keys = vec![];
        for i in 0..count {
            let (k, v) = if flags & 4 != 0 {
                let e = toc + i * 4;
                ((le16(&b, e)? as usize, 0), (le16(&b, e + 2)? as usize, 0))
            } else {
                let e = toc + i * 8;
                ((le16(&b, e)? as usize, le16(&b, e + 2)? as usize), (le16(&b, e + 4)? as usize, le16(&b, e + 6)? as usize))
            };
            let (a, z) = (keys0 + k.0, end.checked_sub(v.0).ok_or_else(|| odd(()))?);
            // of a fixed size: the reader knows how much it takes
            let (kl, vl) = if flags & 4 != 0 { (16.min(b.len().saturating_sub(a)), end - z) } else { (k.1, v.1) };
            if a + kl > b.len() || z + vl > b.len() { return Err(odd(())) }
            keys.push(((a, kl), (z, vl)))
        }
        Ok(Node { leaf: flags & 2 != 0, b, keys })
    }
    /// Which block holds what has a number, in the latest state.
    fn map(&self, d: &mut Disk, at: u64) -> Res<HashMap<u64, u64>> {
        let h = self.block(d, at)?;
        let mut out: HashMap<u64, (u64, u64)> = HashMap::new();
        let (mut todo, mut seen) = (vec![le64(&h, 48)?], HashSet::new());
        while let Some(n) = todo.pop() {
            if !seen.insert(n) || seen.len() > 1 << 20 { return Err(odd(())) }
            let n = self.node(d, n)?;
            for (k, v) in &n.keys {
                if !n.leaf { todo.push(le64(&n.b, v.0)?); continue }
                let (oid, xid, flags, to) = (le64(&n.b, k.0)?, le64(&n.b, k.0 + 8)?, le32(&n.b, v.0)?, le64(&n.b, v.0 + 8)?);
                if flags & 1 == 0 && out.get(&oid).is_none_or(|o| o.0 <= xid) { out.insert(oid, (xid, to)); }
            }
        }
        Ok(out.into_iter().map(|(k, v)| (k, v.1)).collect())
    }
}
#[derive(Default)]
struct Inode { own: u64, time: i64, flags: u32, mode: u16, size: u64, whole: u64 }

pub fn read(disk: &mut Disk, at: u64) -> Res<Option<(String, Vec<Item>)>> {
    let Ok(h) = disk.take(at, 4096) else { return Ok(None) };
    if &h[32..36] != b"NXSB" { return Ok(None) }
    let block = le32(&h, 36)? as u64;
    if !(4096..=65536).contains(&block) || !block.is_power_of_two() { return Err(odd(())) }
    let c = Box_ { at, block };
    // the newest of the heads that are kept
    let mut head = c.block(disk, 0)?;
    let (n, base) = (le32(&head, 104)?, le64(&head, 112)?);
    if n & 1 << 31 == 0 { for i in 0..n.min(4096) as u64 {
        let Ok(b) = c.block(disk, base + i) else { continue };
        if &b[32..36] == b"NXSB" && le32(&b, 36)? as u64 == block && le64(&b, 16)? > le64(&head, 16)? && whole(&b) { head = b }
    } }
    let map = c.map(disk, le64(&head, 160)?)?;
    let mut why = None;
    for i in 0..100 {
        let id = le64(&head, 184 + i * 8)?;
        if id == 0 { break }
        let Some(b) = map.get(&id) else { continue };
        let v = c.block(disk, *b)?;
        if &v[32..36] != b"APSB" { continue }
        let name = String::from_utf8_lossy(v[704..960].split(|b| *b == 0).next().unwrap_or(&[])).into_owned();
        if le64(&v, 264)? & 1 == 0 { why = Some("This disk image is locked with a password. SimpleOS can't open those yet.".to_string()); continue }
        // what macOS itself needs to start
        if ["Preboot", "Recovery", "VM", "Update"].contains(&name.as_str()) && i > 0 { continue }
        return Ok(Some((name, files(disk, &c, &v)?)))
    }
    Err(why.unwrap_or_else(|| odd(())))
}
/// Whether a block is as it was written, by the sum Apple keeps in it.
fn whole(b: &[u8]) -> bool {
    let (mut lo, mut hi) = (0u64, 0u64);
    for w in b[8..].chunks_exact(4) { lo = (lo + u32::from_le_bytes(w.try_into().unwrap()) as u64) % 0xffff_ffff; hi = (hi + lo) % 0xffff_ffff }
    let a = 0xffff_ffff - (lo + hi) % 0xffff_ffff;
    let z = 0xffff_ffff - (lo + a) % 0xffff_ffff;
    b[..8] == (z << 32 | a).to_le_bytes()
}
fn files(disk: &mut Disk, c: &Box_, v: &[u8]) -> Res<Vec<Item>> {
    let hashed = le64(v, 56)? & 9 != 0;
    let map = c.map(disk, le64(v, 128)?)?;
    // a sealed disk says where its blocks are without the map
    let direct = le32(v, 116)? & 0x4000_0000 != 0;
    let find = |id: u64| if direct { Ok(id) } else { map.get(&id).copied().ok_or_else(|| odd(())) };
    let mut nodes: HashMap<u64, Inode> = HashMap::new();
    let mut names: Vec<(u64, u64, String, u8)> = vec![];
    let mut ext: HashMap<u64, Vec<Ext>> = HashMap::new();
    let mut extra: HashMap<(u64, u8), (u16, Vec<u8>)> = HashMap::new();
    let (mut todo, mut seen) = (vec![find(le64(v, 136)?)?], HashSet::new());
    while let Some(n) = todo.pop() {
        if !seen.insert(n) || seen.len() > 1 << 20 { return Err(odd(())) }
        let n = c.node(disk, n)?;
        for (k, v) in &n.keys {
            let (k, v) = (&n.b[k.0..k.0 + k.1], &n.b[v.0..v.0 + v.1]);
            if !n.leaf { todo.push(find(le64(v, 0)?)?); continue }
            let id = le64(k, 0)?;
            let (kind, id) = (id >> 60, id & (1 << 60) - 1);
            match kind {
                3 => {
                    let mut o = Inode { own: le64(v, 8)?, time: (le64(v, 24)? / 1_000_000_000) as i64, flags: le32(v, 68)?, mode: le16(v, 80)?, size: 0, whole: le64(v, 84)? };
                    // what else is known comes behind, each piece on a round place
                    if v.len() > 96 {
                        let m = le16(v, 92)? as usize;
                        let mut at = 96 + m * 4;
                        for i in 0..m {
                            let (t, z) = (*v.get(96 + i * 4).ok_or_else(|| odd(()))?, le16(v, 98 + i * 4)? as usize);
                            if t == 8 { o.size = le64(v, at)? }
                            at += z.div_ceil(8) * 8
                        }
                    }
                    nodes.insert(id, o);
                }
                4 => {
                    let z = le16(k, 8)? as usize;
                    let s = k.get(10..10 + z).ok_or_else(|| odd(()))?;
                    let what = match s.strip_suffix(b"\0").unwrap_or(s) { b"com.apple.fs.symlink" => 1, b"com.apple.decmpfs" => 2, b"com.apple.ResourceFork" => 3, _ => continue };
                    let z = le16(v, 2)? as usize;
                    extra.insert((id, what), (le16(v, 0)?, v.get(4..4 + z).ok_or_else(|| odd(()))?.to_vec()));
                }
                8 => {
                    let (from, len, to) = (le64(k, 8)?, le64(v, 0)? & (1 << 56) - 1, le64(v, 8)?);
                    if to != 0 { ext.entry(id).or_default().push(Ext { from, at: to.checked_mul(c.block).and_then(|a| a.checked_add(c.at)).ok_or_else(|| odd(()))?, len }) }
                }
                9 => {
                    let (a, z) = if hashed { (12, (le32(k, 8)? & 0x3ff) as usize) } else { (10, le16(k, 8)? as usize) };
                    let s = k.get(a..a + z).ok_or_else(|| odd(()))?;
                    if names.len() >= volume::MANY { return Err("There are too many files on this disk image.".into()) }
                    names.push((id, le64(v, 0)?, String::from_utf8_lossy(s.strip_suffix(b"\0").unwrap_or(s)).into_owned(), (le16(v, 16)? & 15) as u8))
                }
                _ => {}
            }
        }
    }
    for e in ext.values_mut() { e.sort_by_key(|e| e.from) }
    let mut l = vec![];
    for (parent, id, name, kind) in names {
        let Some(n) = nodes.get(&id) else { continue };
        let mut i = Item { id, parent, name, kind: Kind::File, time: n.time, size: n.size, body: Body { ext: ext.get(&n.own).cloned().unwrap_or_default(), size: n.size, squeeze: None } };
        if kind == 4 || n.mode & 0xf000 == 0x4000 { (i.kind, i.size, i.body) = (Kind::Folder, 0, Body::default()) }
        else if kind == 10 || n.mode & 0xf000 == 0xa000 {
            i.kind = Kind::Link;
            if let Some((_, d)) = extra.get(&(id, 1)) { i.body = Body { squeeze: Some(Squeeze { head: plain(d), ext: vec![], size: 0 }), ..Default::default() }; i.size = d.len() as u64 }
        } else if n.flags & 0x20 != 0 {
            if let Some((_, d)) = extra.get(&(id, 2)) {
                let mut q = Squeeze { head: d.clone(), ext: vec![], size: 0 };
                if let Some((f, r)) = extra.get(&(id, 3)) { if f & 1 != 0 { q.ext = ext.get(&le64(r, 0)?).cloned().unwrap_or_default(); q.size = le64(r, 8)? } }
                i.size = le64(d, 8)?.max(n.whole.min(le64(d, 8)?));
                i.body.squeeze = Some(q)
            }
        }
        l.push(i)
    }
    Ok(l)
}
/// Words that lie in the record itself, as if they were a squeezed file that isn't.
fn plain(d: &[u8]) -> Vec<u8> {
    let d = d.strip_suffix(b"\0").unwrap_or(d);
    let mut v = b"fpmc".to_vec();
    v.extend(9u32.to_le_bytes()); v.extend((d.len() as u64).to_le_bytes()); v.push(0xcc); v.extend(d);
    v
}
