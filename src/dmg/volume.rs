//! What lies on a disk image: its files and folders by name, and how to read them.
use super::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const MANY: usize = 400_000;
/// A piece of a file: where in the file it belongs, and where on the disk it is.
#[derive(Clone, Copy, Debug)]
pub struct Ext { pub from: u64, pub at: u64, pub len: u64 }
#[derive(Clone, Default)]
pub struct Body { pub ext: Vec<Ext>, pub size: u64, pub squeeze: Option<Squeeze> }
/// macOS squeezes single files: a head that says how, with the file itself behind it or in a second part.
#[derive(Clone)]
pub struct Squeeze { pub head: Vec<u8>, pub ext: Vec<Ext>, pub size: u64 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Folder, File, Link }
#[derive(Clone)]
pub struct Item { pub id: u64, pub parent: u64, pub name: String, pub kind: Kind, pub time: i64, pub size: u64, pub body: Body }

/// Any part of something that lies in pieces.
pub fn part(d: &mut Disk, ext: &[Ext], at: u64, n: usize) -> Res<Vec<u8>> {
    if n as u64 > PIECE { return Err(odd(())) }
    let mut b = vec![0; n];
    let end = at.checked_add(n as u64).ok_or_else(|| odd(()))?;
    for e in ext {
        let (a, z) = (at.max(e.from), end.min(e.from.saturating_add(e.len)));
        if a < z { d.read(e.at + (a - e.from), &mut b[(a - at) as usize..(z - at) as usize])? }
    }
    Ok(b)
}
/// Writes a file out, and says how many bytes it had.
fn pour(d: &mut Disk, b: &Body, out: &mut dyn Write, on: &mut dyn FnMut(u64) -> Res<()>) -> Res<u64> {
    let mut put = |v: &[u8]| -> Res<()> { out.write_all(v).map_err(|e| format!("There is no room for it: {e}"))?; on(v.len() as u64) };
    let Some(q) = &b.squeeze else {
        let mut at = 0;
        while at < b.size {
            let n = (b.size - at).min(1 << 20);
            put(&part(d, &b.ext, at, n as usize)?)?;
            at += n
        }
        return Ok(at)
    };
    let (kind, size, rest) = (le32(&q.head, 4)?, le64(&q.head, 8)?, &q.head[16..]);
    const Z: u64 = 65536;
    let one = |kind: u32, s: &[u8], n: usize| -> Res<Vec<u8>> {
        let v = match kind {
            // pieces that wouldn't get smaller are left as they are, behind one byte that says so
            3 if s.first().is_some_and(|b| b & 15 == 15) => s[1..].to_vec(),
            7 if s.first() == Some(&6) => s[1..].to_vec(),
            11 if s.len() == n + 1 && s[0] == 0xff => s[1..].to_vec(),
            3 => { let mut v = vec![]; flate2::read::ZlibDecoder::new(s).take(n as u64).read_to_end(&mut v).map_err(odd)?; v }
            7 | 11 => {
                let mut v = vec![];
                let w;
                let s = if kind == 7 { let mut o = b"bvxn".to_vec(); o.extend((n as u32).to_le_bytes()); o.extend((s.len() as u32).to_le_bytes()); o.extend(s); o.extend(b"bvx$"); w = o; &w[..] } else { s };
                lzfse_rust::LzfseRingDecoder::default().decode(&mut &*s, &mut Lid(&mut v, n)).map_err(odd)?;
                v
            }
            _ => s.to_vec(),
        };
        if v.len() != n { Err(odd(())) } else { Ok(v) }
    };
    match kind {
        1 => put(rest.get(..size as usize).ok_or_else(|| odd(()))?)?,
        9 => put(rest.get(1..1 + size as usize).ok_or_else(|| odd(()))?)?,
        3 | 7 | 11 => { if size > PIECE { return Err(odd(())) } put(&one(kind, rest, size as usize)?)? }
        4 | 8 | 10 | 12 => {
            let n = size.div_ceil(Z);
            // where each piece begins and ends
            let mut l: Vec<(u64, u64)> = vec![];
            if kind == 4 {
                let base = b32(&part(d, &q.ext, 0, 4)?, 0)? as u64 + 4;
                let c = le32(&part(d, &q.ext, base, 4)?, 0)? as u64;
                if c != n || c > MANY as u64 { return Err(odd(())) }
                let t = part(d, &q.ext, base + 4, c as usize * 8)?;
                for i in 0..c as usize { l.push((base + le32(&t, i * 8)? as u64, le32(&t, i * 8 + 4)? as u64)) }
            } else {
                if n > MANY as u64 { return Err(odd(())) }
                let t = part(d, &q.ext, 0, (n as usize + 1) * 4)?;
                for i in 0..n as usize { let (a, z) = (le32(&t, i * 4)? as u64, le32(&t, i * 4 + 4)? as u64); l.push((a, z.checked_sub(a).ok_or_else(|| odd(()))?)) }
            }
            for (i, (at, len)) in l.into_iter().enumerate() {
                if len > 4 * Z || at + len > q.size { return Err(odd(())) }
                let s = part(d, &q.ext, at, len as usize)?;
                let n = (size - i as u64 * Z).min(Z) as usize;
                put(&if kind == 10 { s.get(1..).ok_or_else(|| odd(()))?.to_vec() } else { one(kind - 1, &s, n)? })?
            }
        }
        _ => return Err("It is packed in a way that SimpleOS doesn't know yet.".into()),
    }
    Ok(size)
}

pub struct Volume { pub name: String, disk: Disk, items: Vec<Item>, kids: HashMap<u64, Vec<usize>> }
/// What came out of it.
#[derive(Default, Debug, PartialEq)]
pub struct Tally { pub files: usize, pub folders: usize, pub bytes: u64, pub links: usize, pub failed: Vec<String> }
/// What is only there for the Mac's own bookkeeping.
const CHORES: &[&str] = &[".DS_Store", ".fseventsd", ".Trashes", ".Spotlight-V100", ".TemporaryItems", ".DocumentRevisions-V100", ".com.apple.timemachine.donotpresent"];
use crate::images::safe;
impl Volume {
    pub fn open(p: &Path) -> Res<Volume> {
        let mut disk = Disk::open(p)?;
        let mut why = None;
        for at in disk.parts() {
            for f in [hfs::read, apfs::read] {
                match f(&mut disk, at) {
                    Ok(Some((name, items))) => {
                        let mut kids: HashMap<u64, Vec<usize>> = HashMap::new();
                        for (n, i) in items.iter().enumerate() { kids.entry(i.parent).or_default().push(n) }
                        return Ok(Volume { name, disk, items, kids })
                    }
                    Ok(None) => {}
                    Err(e) => why = Some(e),
                }
            }
        }
        Err(why.unwrap_or("There is no disk in it that SimpleOS can read.".into()))
    }
    /// Everything on it, each with its place: "Folder/File".
    pub fn list(&self) -> Vec<(String, &Item)> {
        let mut v = vec![];
        self.walk(2, String::new(), 0, &mut v);
        v
    }
    fn walk<'a>(&'a self, id: u64, at: String, deep: u8, v: &mut Vec<(String, &'a Item)>) {
        if deep > 60 { return }
        for n in self.kids.get(&id).into_iter().flatten() {
            let i = &self.items[*n];
            if CHORES.contains(&i.name.as_str()) || v.len() >= MANY { continue }
            let p = if at.is_empty() { safe(&i.name) } else { format!("{at}/{}", safe(&i.name)) };
            v.push((p.clone(), i));
            if i.kind == Kind::Folder { self.walk(i.id, p, deep + 1, v) }
        }
    }
    pub fn bytes(&self) -> u64 { self.list().iter().map(|i| i.1.size).sum() }
    /// One file, as it was.
    pub fn file(&mut self, i: &Item, out: &mut dyn Write) -> Res<u64> { pour(&mut self.disk, &i.body, out, &mut |_| Ok(())) }
    /// Copies everything into a folder. A file that can't be read is left out and named.
    pub fn copy(&mut self, to: &Path, on: &mut dyn FnMut(u64) -> Res<()>) -> Res<Tally> {
        let l: Vec<(String, Item)> = self.list().into_iter().map(|(p, i)| (p, i.clone())).collect();
        let mut t = Tally::default();
        std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
        for (p, i) in &l {
            let at: PathBuf = p.split('/').fold(to.to_path_buf(), |a, n| a.join(n));
            match i.kind {
                Kind::Folder => { std::fs::create_dir_all(&at).map_err(|e| e.to_string())?; t.folders += 1 }
                Kind::Link => t.links += 1,
                Kind::File => {
                    let mut stop = None;
                    let r = std::fs::File::create(&at).map_err(|e| e.to_string()).and_then(|f| {
                        let mut f = std::io::BufWriter::new(f);
                        let n = pour(&mut self.disk, &i.body, &mut f, &mut |n| on(n).inspect_err(|e| stop = Some(e.clone())))?;
                        let f = f.into_inner().map_err(|e| e.to_string())?;
                        if i.time > 0 { let _ = f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(i.time as u64)); }
                        Ok(n)
                    });
                    if let Some(e) = stop { return Err(e) }
                    match r { Ok(n) => { t.files += 1; t.bytes += n } Err(e) => { let _ = std::fs::remove_file(&at); if e.starts_with("There is no room") { return Err(e) } t.failed.push(p.clone()) } }
                }
            }
        }
        // links to files beside them become copies; a Mac's shortcuts to its own folders lead nowhere here
        for (p, i) in l.iter().filter(|x| x.1.kind == Kind::Link) {
            let mut b = vec![];
            if i.size > 4096 || self.file(i, &mut b).is_err() { continue }
            let Ok(s) = String::from_utf8(b) else { continue };
            if s.trim_end_matches('/') == "/Applications" && !p.contains('/') { // where the apps go has a place here too
                let d = to.join(p); if std::fs::create_dir(&d).is_ok() { let _ = std::fs::write(d.join(crate::macshelf::MARK), ""); } continue }
            if s.starts_with('/') { continue }
            let mut at: Vec<String> = p.split('/').map(String::from).collect();
            at.pop();
            let mut fine = true;
            for n in s.split('/') { match n { "" | "." => {} ".." => fine &= at.pop().is_some(), n => at.push(safe(n)) } }
            let from = at.iter().fold(to.to_path_buf(), |a, n| a.join(n));
            let here = p.split('/').fold(to.to_path_buf(), |a, n| a.join(n));
            if fine && from.is_file() && !here.exists() { let _ = std::fs::hard_link(&from, &here).or_else(|_| std::fs::copy(&from, &here).map(|_| ())); }
        }
        Ok(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A file squeezed in each of the ways macOS has, on a plain disk made here.
    #[test]
    fn squeezed_files_come_out_whole() {
        let text: Vec<u8> = (0..150_000u32).flat_map(|i| format!("line {} ", i % 700).into_bytes()).take(150_000).collect();
        let small = &text[..900];
        let zip = |b: &[u8]| { let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default()); z.write_all(b).unwrap(); z.finish().unwrap() };
        let fse = |b: &[u8]| { let mut o = vec![]; lzfse_rust::encode_bytes(b, &mut o).unwrap(); o };
        let head = |k: u32, n: usize, b: &[u8]| { let mut v = b"fpmc".to_vec(); v.extend(k.to_le_bytes()); v.extend((n as u64).to_le_bytes()); v.extend(b); v };
        let raw = |t: u8, b: &[u8]| { let mut v = vec![t]; v.extend(b); v };
        // in a second part: a table, then the pieces
        let table = |l: Vec<Vec<u8>>| { let mut at = (l.len() as u32 + 1) * 4; let mut t = at.to_le_bytes().to_vec(); for p in &l { at += p.len() as u32; t.extend(at.to_le_bytes()) } for p in l { t.extend(p) } t };
        let old = |l: Vec<Vec<u8>>| { let mut t = (l.len() as u32).to_le_bytes().to_vec(); let mut at = 4 + l.len() as u32 * 8; for p in &l { t.extend(at.to_le_bytes()); t.extend((p.len() as u32).to_le_bytes()); at += p.len() as u32 } for p in l { t.extend(p) } let mut v = 256u32.to_be_bytes().to_vec(); v.resize(256, 0); v.extend((t.len() as u32).to_be_bytes()); v.extend(t); v };
        let bits = || text.chunks(65536);
        // LZVN by hand: 7 bytes as they are (E7), then the end
        let vn: Vec<u8> = { let mut v = vec![0xe7]; v.extend(b"seven!!"); v.push(6); v.extend([0; 7]); v };
        let cases: Vec<(Vec<u8>, Vec<u8>, &[u8])> = vec![
            (head(1, 900, small), vec![], small), (head(9, 900, &raw(0xcc, small)), vec![], small),
            (head(3, 900, &zip(small)), vec![], small), (head(3, 900, &raw(0xff, small)), vec![], small),
            (head(7, 900, &raw(6, small)), vec![], small), (head(7, 7, &vn), vec![], b"seven!!"), (head(11, 900, &fse(small)), vec![], small),
            (head(4, text.len(), &[]), old(bits().enumerate().map(|(i, b)| if i == 1 { raw(0xff, b) } else { zip(b) }).collect()), &text),
            (head(8, text.len(), &[]), table(bits().map(|b| raw(6, b)).collect()), &text),
            (head(10, text.len(), &[]), table(bits().map(|b| raw(0xcc, b)).collect()), &text),
            (head(12, text.len(), &[]), table(bits().map(fse).collect()), &text),
        ];
        for (n, (head, rest, want)) in cases.into_iter().enumerate() {
            let p = std::env::temp_dir().join(format!("ss-squeeze-{n}"));
            // the second part lies in two pieces, the later one first
            let cut = rest.len() / 2 / 512 * 512;
            let mut disk = vec![0u8; 512];
            disk.extend(&rest[cut..]);
            while disk.len() % 512 > 0 { disk.push(0) }
            let first = disk.len() as u64;
            disk.extend(&rest[..cut]);
            std::fs::write(&p, &disk).unwrap();
            let mut d = Disk::open(&p).unwrap();
            let ext = vec![Ext { from: 0, at: first, len: cut as u64 }, Ext { from: cut as u64, at: 512, len: (rest.len() - cut) as u64 }];
            let mut o = vec![];
            pour(&mut d, &Body { squeeze: Some(Squeeze { head, ext, size: rest.len() as u64 }), ..Default::default() }, &mut o, &mut |_| Ok(())).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert!(o == want, "{n}");
            let _ = std::fs::remove_file(p);
        }
    }
}
