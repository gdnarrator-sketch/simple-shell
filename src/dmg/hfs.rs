//! The older of Apple's two file systems, HFS+.
use super::volume::{Body, Ext, Item, Kind, Squeeze};
use super::*;
use std::collections::HashMap;

struct Tree { ext: Vec<Ext>, node: usize, first: u32 }
struct Vol { at: u64, block: u64, over: HashMap<(u8, u32), Vec<(u32, Vec<(u32, u32)>)>> }
fn b16(d: &[u8], at: usize) -> Res<u16> { d.get(at..at + 2).map(|b| u16::from_be_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
/// Apple counted from 1904.
fn time(t: u32) -> i64 { if t == 0 { 0 } else { t as i64 - 2_082_844_800 } }
fn eight(d: &[u8], at: usize) -> Res<Vec<(u32, u32)>> { (0..8).map(|i| Ok((b32(d, at + i * 8)?, b32(d, at + i * 8 + 4)?))).collect() }

impl Vol {
    /// A file's pieces, those that had no room in its record too.
    fn fork(&self, d: &[u8], at: usize, id: u32, kind: u8) -> Res<(Vec<Ext>, u64)> {
        let size = b64(d, at)?;
        let blocks = b32(d, at + 12)? as u64;
        let mut l = eight(d, at + 16)?;
        if let Some(o) = self.over.get(&(kind, id)) { for (_, e) in o { l.extend(e) } }
        let (mut v, mut n) = (vec![], 0);
        for (s, c) in l {
            if c == 0 || n >= blocks { continue }
            v.push(Ext { from: n * self.block, at: self.at + s as u64 * self.block, len: c as u64 * self.block });
            n += c as u64
        }
        if n * self.block < size { return Err(odd(())) }
        Ok((v, size))
    }
}
fn tree(disk: &mut Disk, ext: Vec<Ext>) -> Res<Tree> {
    let h = volume::part(disk, &ext, 0, 512)?;
    let node = b16(&h, 14 + 18)? as usize;
    if !(512..=65536).contains(&node) || !node.is_power_of_two() { return Err(odd(())) }
    Ok(Tree { ext, node, first: b32(&h, 14 + 10)? })
}
/// Every record at the bottom of a tree, in order.
fn leaves(disk: &mut Disk, t: &Tree, f: &mut dyn FnMut(&[u8], &[u8]) -> Res<()>) -> Res<()> {
    let most = t.ext.iter().map(|e| e.len).sum::<u64>() / t.node as u64;
    let (mut n, mut seen) = (t.first, 0);
    while n != 0 {
        seen += 1;
        if seen > most { return Err(odd(())) }
        let b = volume::part(disk, &t.ext, n as u64 * t.node as u64, t.node)?;
        n = b32(&b, 0)?;
        if b[8] as i8 != -1 { return Err(odd(())) }
        let c = b16(&b, 10)? as usize;
        for i in 0..c {
            let at = |i: usize| t.node.checked_sub(2 * (i + 1)).ok_or_else(|| odd(())).and_then(|a| b16(&b, a)).map(|v| v as usize);
            let r = b.get(at(i)?..at(i + 1)?).ok_or_else(|| odd(()))?;
            let k = b16(r, 0)? as usize + 2;
            f(r.get(2..k).ok_or_else(|| odd(()))?, r.get(k + (k & 1)..).unwrap_or(&[]))?
        }
    }
    Ok(())
}
fn wide(d: &[u8]) -> String { char::decode_utf16(d.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]))).map(|c| c.unwrap_or('\u{fffd}')).collect() }

pub fn read(disk: &mut Disk, mut at: u64) -> Res<Option<(String, Vec<Item>)>> {
    let Ok(mut h) = disk.take(at + 1024, 512) else { return Ok(None) };
    // an old disk with the new one inside of it
    if h.starts_with(b"BD") && &h[0x7c..0x7e] == b"H+" {
        at += b16(&h, 28)? as u64 * 512 + b16(&h, 0x7e)? as u64 * b32(&h, 20)? as u64;
        h = disk.take(at + 1024, 512)?
    }
    if !h.starts_with(b"H+") && !h.starts_with(b"HX") { return Ok(None) }
    let block = b32(&h, 40)? as u64;
    if !(512..=1 << 20).contains(&block) { return Err(odd(())) }
    let mut v = Vol { at, block, over: HashMap::new() };
    if b64(&h, 192)? > 0 {
        let t = tree(disk, v.fork(&h, 192, 3, 0)?.0)?;
        let mut o: HashMap<(u8, u32), Vec<(u32, Vec<(u32, u32)>)>> = HashMap::new();
        leaves(disk, &t, &mut |k, d| { o.entry((*k.first().ok_or_else(|| odd(()))?, b32(k, 2)?)).or_default().push((b32(k, 6)?, eight(d, 0)?)); Ok(()) })?;
        for l in o.values_mut() { l.sort_by_key(|x| x.0) }
        v.over = o
    }
    // how squeezed files are squeezed
    let mut packed: HashMap<u32, Vec<u8>> = HashMap::new();
    if b64(&h, 352)? > 0 {
        let t = tree(disk, v.fork(&h, 352, 8, 0)?.0)?;
        leaves(disk, &t, &mut |k, d| {
            let n = b16(k, 10)? as usize;
            if b32(d, 0)? == 0x10 && k.get(12..12 + n * 2).is_some_and(|s| wide(s) == "com.apple.decmpfs") { let z = b32(d, 12)? as usize; packed.insert(b32(k, 2)?, d.get(16..16 + z).ok_or_else(|| odd(()))?.to_vec()); }
            Ok(())
        })?
    }
    let t = tree(disk, v.fork(&h, 272, 4, 0)?.0)?;
    let (mut l, mut name): (Vec<Item>, String) = (vec![], String::new());
    // files with more than one name lie in a folder nobody sees, and the names only point there
    let mut links: Vec<(usize, u32)> = vec![];
    leaves(disk, &t, &mut |k, d| {
        let parent = b32(k, 0)?;
        let n = b16(k, 4)? as usize;
        let s = wide(k.get(6..6 + n * 2).ok_or_else(|| odd(()))?);
        if l.len() >= volume::MANY { return Err("There are too many files on this disk image.".into()) }
        match b16(d, 0)? {
            1 => {
                let id = b32(d, 8)?;
                if parent == 1 { name = s; return Ok(()) }
                l.push(Item { id: id as u64, parent: parent as u64, name: s, kind: Kind::Folder, time: time(b32(d, 16)?), size: 0, body: Default::default() })
            }
            2 => {
                let id = b32(d, 8)?;
                let mode = b16(d, 42)?;
                let what = d.get(48..56).ok_or_else(|| odd(()))?;
                let (ext, size) = v.fork(d, 88, id, 0)?;
                let mut body = Body { ext, size, squeeze: None };
                let mut size = size;
                if d[41] & 0x20 != 0 { if let Some(p) = packed.get(&id) {
                    let (e, z) = v.fork(d, 168, id, 0xff)?;
                    size = le64(p, 8)?;
                    body.squeeze = Some(Squeeze { head: p.clone(), ext: e, size: z })
                } }
                let kind = if mode & 0xf000 == 0xa000 || what.starts_with(b"slnk") { Kind::Link } else { Kind::File };
                if what == b"hlnkhfs+" { links.push((l.len(), b32(d, 44)?)) }
                l.push(Item { id: id as u64, parent: parent as u64, name: s, kind, time: time(b32(d, 16)?), size, body })
            }
            _ => {}
        }
        Ok(())
    })?;
    if !links.is_empty() {
        let own: HashMap<String, usize> = l.iter().enumerate().filter(|(_, i)| i.name.starts_with("iNode")).map(|(n, i)| (i.name.clone(), n)).collect();
        for (n, k) in links { if let Some(o) = own.get(&format!("iNode{k}")) { let o = l[*o].clone(); (l[n].size, l[n].body, l[n].kind) = (o.size, o.body, o.kind) } }
    }
    l.retain(|i| i.parent != 2 || !i.name.starts_with("\0\0\0\0HFS+") && !i.name.starts_with(".HFS+") && !i.name.starts_with(".journal"));
    Ok(Some((name, l)))
}
