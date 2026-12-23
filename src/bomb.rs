//! Zip bombs: small archives made to unpack into so much that a disk fills up or a program chokes.
//! Found without unpacking them: from what the archive says about itself, from parts that are used twice, and by
//! opening the archives inside it, each kind only once.
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::io::{Cursor, Read};

const GB: u64 = 1 << 30;
/// Ordinary things pack well too: empty disk pictures, long logs. It takes both a huge size and an absurd ratio.
fn absurd(packed: u64, out: u64) -> bool {
    let k = out / packed.max(1);
    (out > 2 * GB && k > 400) || (out > 50 * GB && k > 100) || out > 1 << 50
}
fn size(n: u64) -> String {
    const U: [&str; 6] = ["MB", "GB", "TB", "PB", "EB", "ZB"];
    let (mut v, mut i) = (n as f64 / 1e6, 0);
    while v >= 1000. && i < 5 {
        v /= 1000.;
        i += 1
    }
    if v < 10. { format!("{v:.1} {}", U[i]) } else { format!("{v:.0} {}", U[i]) }
}
fn said(packed: u64, out: u64) -> String {
    let p = if packed < 1_000_000 { format!("{} KB", packed / 1000 + 1) } else { size(packed) };
    format!("A zip bomb: {p} that would unpack to {}", size(out))
}
/// Why an archive is a bomb, if it is one. Looks at the beginning of the data, not at its name.
pub fn found(d: &[u8]) -> Option<String> {
    let mut room = 192u64 << 20;
    let out = measure(d, 0, &mut room, &mut HashMap::new())?;
    if out == u64::MAX {
        return Some("A zip bomb: its files overlap, so a little data is unpacked over and over".into());
    }
    absurd(d.len() as u64, out).then(|| said(d.len() as u64, out))
}
/// How much would come out in the end, archives inside included. None when it isn't an archive we read.
fn measure(d: &[u8], deep: u8, room: &mut u64, seen: &mut HashMap<(u32, u64), u64>) -> Option<u64> {
    match d {
        [b'P', b'K', 3 | 5, 4 | 6, ..] => zip(d, deep, room, seen),
        [b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c, ..] => {
            let z = sevenz_rust2::ArchiveReader::new(Cursor::new(d), sevenz_rust2::Password::empty()).ok()?;
            Some(z.archive().files.iter().fold(0u64, |a, f| a.saturating_add(f.size())))
        }
        [0x1f, 0x8b, ..] => stream(d, room, |r| Some(flate2::bufread::MultiGzDecoder::new(r))),
        [b'B', b'Z', b'h', ..] => stream(d, room, |r| Some(bzip2::bufread::MultiBzDecoder::new(r))),
        [0xfd, b'7', b'z', b'X', b'Z', ..] => stream(d, room, |r| Some(lzma_rust2::XzReader::new(r, true))),
        [0x28, 0xb5, 0x2f, 0xfd, ..] => stream(d, room, |r| ruzstd::decoding::StreamingDecoder::new(r).ok()),
        _ => None,
    }
}
fn zip(d: &[u8], deep: u8, room: &mut u64, seen: &mut HashMap<(u32, u64), u64>) -> Option<u64> {
    let mut z = zip::ZipArchive::new(Cursor::new(d)).ok()?;
    let mut spans = Vec::with_capacity(z.len().min(1 << 16));
    let mut sum = 0u64;
    let mut more = vec![];
    for i in 0..z.len() {
        let Ok(e) = z.by_index_raw(i) else { continue };
        sum = sum.saturating_add(e.size());
        if e.compressed_size() > 0 {
            spans.push((e.header_start(), e.header_start().saturating_add(30).saturating_add(e.compressed_size())))
        }
        let name = e.name().map(|n| n.to_lowercase()).unwrap_or_default();
        if deep < 6 && !e.encrypted() && [".zip", ".gz", ".jar", ".xz", ".bz2", ".zst", ".7z"].iter().any(|x| name.ends_with(x)) {
            more.push((i, e.crc32(), e.size()))
        }
    }
    // the same bytes read as many files: no program packs like that
    spans.sort_unstable();
    let twice = spans.windows(2).filter(|w| w[1].0 < w[0].1).count();
    if twice > 2 {
        return Some(u64::MAX);
    }
    for (i, crc, n) in more {
        let out = match seen.get(&(crc, n)) {
            Some(o) => *o,
            None => {
                if n > *room || n > 64 << 20 {
                    continue;
                }
                *room -= n;
                let mut b = Vec::new();
                if z.by_index(i).ok().is_none_or(|e| e.take(n + 1).read_to_end(&mut b).is_err()) {
                    continue;
                }
                let o = measure(&b, deep + 1, room, seen).unwrap_or(0);
                seen.insert((crc, n), o);
                o
            }
        };
        if out == u64::MAX {
            return Some(u64::MAX);
        }
        sum = sum.saturating_add(out)
    }
    Some(sum)
}
/// One long stream doesn't say how much is in it. Reads the beginning and works out the rest.
fn stream<'a, R: Read + 'a>(d: &'a [u8], room: &mut u64, open: impl FnOnce(std::io::BufReader<Tap<'a>>) -> Option<R>) -> Option<u64> {
    let took = Rc::new(Cell::new(0));
    let mut r = open(std::io::BufReader::with_capacity(16 << 10, Tap(d, took.clone())))?;
    let mut b = vec![0; 256 << 10];
    let mut out = 0u64;
    let most = (*room).min(96 << 20);
    while out < most {
        match r.read(&mut b) {
            Ok(0) | Err(_) => return Some(out),
            Ok(n) => out += n as u64,
        }
    }
    *room -= most.min(*room);
    // the rest will likely be as this was
    Some((out as f64 / (took.get() as f64).max(1.) * d.len() as f64) as u64)
}
/// Counts what is taken out of the archive.
struct Tap<'a>(&'a [u8], Rc<Cell<usize>>);
impl Read for Tap<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.set(self.1.get() + n);
        Ok(n)
    }
}
/// Watches what is written while unpacking, for archives that say less than they hold.
pub struct Watch {
    pub packed: u64,
    pub out: std::sync::atomic::AtomicU64,
}
impl Watch {
    pub fn new(packed: u64) -> Watch {
        Watch { packed, out: Default::default() }
    }
    pub fn wrote(&self, n: usize) -> std::io::Result<()> {
        let o = self.out.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed) + n as u64;
        if absurd(self.packed, o) { Err(std::io::Error::other("zip bomb")) } else { Ok(()) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn pack(l: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (n, d) in l {
            z.start_file(*n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            z.write_all(d).unwrap()
        }
        z.finish().unwrap().into_inner()
    }
    #[test]
    fn nested_bombs_are_found_and_ordinary_archives_are_not() {
        // 32 MB of nothing, sixteen times, in sixteen, in sixteen
        let mut z = pack(&[("0.dat", &vec![0; 32 << 20])]);
        for _ in 0..3 {
            let names: Vec<String> = (0..16).map(|i| format!("lib {i}.zip")).collect();
            z = pack(&names.iter().map(|n| (n.as_str(), &z[..])).collect::<Vec<_>>())
        }
        let t = std::time::Instant::now();
        let w = found(&z).unwrap();
        println!("{w} ({} bytes, {:?})", z.len(), t.elapsed());
        assert!(w.contains("138 GB"), "{w}");
        assert!(t.elapsed().as_secs() < 5);
        // a blank disk picture and a very repetitive log are fine
        assert_eq!(found(&pack(&[("disk.img", &vec![0; 64 << 20]), ("a.log", "all is well\n".repeat(400_000).as_bytes())])), None);
        assert_eq!(found(b"PK\x03\x04 not really"), None);
        assert_eq!(found(b""), None);
    }
    #[test]
    fn overlapping_files_are_found() {
        // four entries in the list at the end that all lead to the same data
        let z = pack(&[("a", &vec![0; 1 << 20]), ("b", b"b"), ("c", b"c"), ("d", b"d"), ("e", b"e")]);
        let mut z2 = z.clone();
        let mut at = vec![];
        for i in 0..z.len() - 4 {
            if &z[i..i + 4] == b"PK\x01\x02" {
                at.push(i)
            }
        }
        for i in &at {
            // same sizes and place as the first
            let first: Vec<u8> = z[at[0] + 16..at[0] + 28].to_vec();
            z2[i + 16..i + 28].copy_from_slice(&first);
            z2[i + 42..i + 46].copy_from_slice(&[0; 4])
        }
        assert!(found(&z2).unwrap().contains("overlap"));
        assert_eq!(found(&z), None)
    }
    #[test]
    fn streams_are_measured() {
        let mut g = flate2::write::GzEncoder::new(vec![], flate2::Compression::best());
        let z = vec![0; 1 << 20];
        for _ in 0..3000 {
            g.write_all(&z).unwrap()
        }
        let g = g.finish().unwrap();
        let t = std::time::Instant::now();
        assert!(found(&g).is_some(), "{} bytes", g.len());
        println!("{} bytes in {:?}", g.len(), t.elapsed());
        let mut s = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        s.write_all(&(0..4_000_000u32).flat_map(|i| (i.wrapping_mul(2654435761)).to_le_bytes()).collect::<Vec<_>>()).unwrap();
        assert_eq!(found(&s.finish().unwrap()), None)
    }
}
