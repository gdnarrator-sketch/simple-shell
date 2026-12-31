//! Reads Apple's disk images (.dmg) far enough to take single files out of an installer inside one. Nothing in it is
//! ever run: the image is unpacked, the package in it is looked up, and the wanted files are copied out.
use std::io::{Read, Seek, SeekFrom, Write};

type Res<T> = Result<T, String>;
fn odd<T>(_: T) -> String { "Apple's file is built in a way that SimpleOS doesn't know yet.".into() }
fn b32(d: &[u8], at: usize) -> Res<u32> { d.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn b64(d: &[u8], at: usize) -> Res<u64> { d.get(at..at + 8).map(|b| u64::from_be_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn cut(d: &[u8], at: u64, n: u64) -> Res<&[u8]> { let e = at.checked_add(n).ok_or_else(|| odd(()))?; d.get(at as usize..e as usize).ok_or_else(|| odd(())) }
/// No image is unpacked beyond this, and no piece of one.
const MOST: u64 = 4 << 30;
const PIECE: u64 = 64 << 20;

/// Writes the disk that the image stands for, piece by piece.
pub fn unpack<W: Write + Seek>(d: &[u8], out: &mut W) -> Res<u64> {
    let k = d.len().checked_sub(512).map(|n| &d[n..]).filter(|k| k.starts_with(b"koly")).ok_or("That isn't a disk image.")?;
    let (fork, at, len) = (b64(k, 24)?, b64(k, 216)?, b64(k, 224)?);
    let x = std::str::from_utf8(cut(d, at, len)?).map_err(odd)?;
    let x = roxmltree::Document::parse_with_options(x, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(odd)?;
    let list = x.descendants().find(|n| n.has_tag_name("key") && n.text() == Some("blkx")).and_then(|n| n.next_sibling_element()).ok_or_else(|| odd(()))?;
    let mut end = 0;
    for n in list.descendants().filter(|n| n.has_tag_name("data")) {
        use base64::Engine;
        let t: String = n.text().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
        let m = base64::engine::general_purpose::STANDARD.decode(t).map_err(odd)?;
        if !m.starts_with(b"mish") { return Err(odd(())) }
        let (first, base) = (b64(&m, 8)?, b64(&m, 24)?);
        for i in 0..b32(&m, 200)? as usize {
            let c = 204 + i * 40;
            let (kind, sec, count, off, clen) = (b32(&m, c)?, b64(&m, c + 8)?, b64(&m, c + 16)?, b64(&m, c + 24)?, b64(&m, c + 32)?);
            let to = first.checked_add(sec).and_then(|s| s.checked_mul(512)).filter(|t| *t < MOST).ok_or_else(|| odd(()))?;
            let n = count.checked_mul(512).filter(|n| *n < MOST).ok_or_else(|| odd(()))?;
            if to + n > MOST { return Err(odd(())) }
            let b: Vec<u8> = match kind {
                // nothing but zeros, a remark, the end
                0 | 2 | 0x7fff_fffe | 0xffff_ffff => { end = end.max(to + if kind == 0 || kind == 2 { n } else { 0 }); continue }
                _ => {
                    let s = cut(d, fork.checked_add(base).and_then(|b| b.checked_add(off)).ok_or_else(|| odd(()))?, clen)?;
                    if kind != 1 && n > PIECE { return Err(odd(())) }
                    let all = |r: &mut dyn Read| -> Res<Vec<u8>> { let mut v = vec![]; r.take(n).read_to_end(&mut v).map_err(|_| "Apple's file arrived damaged.".to_string())?; Ok(v) };
                    match kind {
                        1 => s.to_vec(),
                        0x8000_0005 => all(&mut flate2::read::ZlibDecoder::new(s))?,
                        0x8000_0006 => all(&mut bzip2::read::BzDecoder::new(s))?,
                        0x8000_0007 => { let mut v = vec![]; lzfse_rust::LzfseRingDecoder::default().decode(&mut &*s, &mut Lid(&mut v, n as usize)).map_err(odd)?; v }
                        0x8000_0008 => all(&mut lzma_rust2::XzReader::new(s, true))?,
                        _ => return Err(odd(())),
                    }
                }
            };
            if b.len() as u64 != n { return Err("Apple's file arrived damaged.".into()) }
            out.seek(SeekFrom::Start(to)).and_then(|_| out.write_all(&b)).map_err(|e| format!("There is no room to unpack it: {e}"))?;
            end = end.max(to + n)
        }
    }
    Ok(end)
}
/// Takes in no more than it was told to.
struct Lid<'a>(&'a mut Vec<u8>, usize);
impl Write for Lid<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { if self.0.len() + b.len() > self.1 { return Err(std::io::ErrorKind::InvalidData.into()) } self.0.extend_from_slice(b); Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

/// The files inside every installer on that disk that `want` asks for by name.
pub fn from_packages(disk: &[u8], want: &dyn Fn(&str) -> bool, most: u64) -> Res<Vec<(String, Vec<u8>)>> {
    let mut out = vec![];
    let mut at = 0;
    // files start on a block of the disk
    while at + 28 < disk.len() {
        if &disk[at..at + 4] == b"xar!" { let _ = package(&disk[at..], want, most, &mut out); }
        at += 512
    }
    Ok(out)
}
fn package(d: &[u8], want: &dyn Fn(&str) -> bool, most: u64, out: &mut Vec<(String, Vec<u8>)>) -> Res<()> {
    let head = u16::from_be_bytes([d[4], d[5]]) as u64;
    let (small, big) = (b64(d, 8)?, b64(d, 16)?);
    if big > PIECE { return Err(odd(())) }
    let mut t = String::new();
    flate2::read::ZlibDecoder::new(cut(d, head, small)?).take(big).read_to_string(&mut t).map_err(odd)?;
    let t = roxmltree::Document::parse(&t).map_err(odd)?;
    let heap = head + small;
    for f in t.descendants().filter(|n| n.has_tag_name("file")) {
        let kid = |n: roxmltree::Node<'_, '_>, k: &str| n.children().find(|c| c.has_tag_name(k)).and_then(|c| c.text()).map(|t| t.trim().to_string());
        if kid(f, "name").as_deref() != Some("Payload") { continue }
        let Some(q) = f.children().find(|c| c.has_tag_name("data")) else { continue };
        let num = |k: &str| kid(q, k).and_then(|v| v.parse::<u64>().ok()).ok_or_else(|| odd(()));
        let s = cut(d, heap + num("offset")?, num("length")?)?;
        cpio(open(s)?, want, most, out)?
    }
    Ok(())
}
fn open(s: &[u8]) -> Res<Box<dyn Read + '_>> {
    Ok(match s {
        [0x1f, 0x8b, ..] => Box::new(flate2::read::MultiGzDecoder::new(s)),
        [b'p', b'b', b'z', b'x', ..] => Box::new(Pbzx { left: s.get(12..).ok_or_else(|| odd(()))?, now: Box::new(std::io::empty()) }),
        [b'B', b'Z', b'h', ..] => Box::new(bzip2::read::MultiBzDecoder::new(s)),
        [b'0', b'7', b'0', b'7', ..] => Box::new(s),
        [0x78, ..] => Box::new(flate2::read::ZlibDecoder::new(s)),
        _ => return Err(odd(())),
    })
}
/// Apple's own wrapping: pieces, each packed for itself or left as it is.
struct Pbzx<'a> { left: &'a [u8], now: Box<dyn Read + 'a> }
impl Read for Pbzx<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let n = self.now.read(b)?;
            if n > 0 || b.is_empty() || self.left.len() < 16 { return Ok(n) }
            let n = u64::from_be_bytes(self.left[8..16].try_into().unwrap());
            let l = &self.left[16..];
            if n > l.len() as u64 { return Err(std::io::ErrorKind::UnexpectedEof.into()) }
            let (a, rest) = l.split_at(n as usize);
            self.left = rest;
            self.now = if a.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0]) { Box::new(lzma_rust2::XzReader::new(a, true)) } else { Box::new(a) }
        }
    }
}
fn cpio(mut s: Box<dyn Read + '_>, want: &dyn Fn(&str) -> bool, most: u64, out: &mut Vec<(String, Vec<u8>)>) -> Res<()> {
    fn skip(s: &mut dyn Read, n: u64) -> Res<()> { if std::io::copy(&mut s.take(n), &mut std::io::sink()).map_err(odd)? == n { Ok(()) } else { Err(odd(())) } }
    let oct = |b: &[u8]| std::str::from_utf8(b).ok().and_then(|t| u64::from_str_radix(t, 8).ok()).ok_or_else(|| odd(()));
    let hex = |b: &[u8]| std::str::from_utf8(b).ok().and_then(|t| u64::from_str_radix(t, 16).ok()).ok_or_else(|| odd(()));
    loop {
        let mut h = [0u8; 110];
        s.read_exact(&mut h[..76]).map_err(odd)?;
        let (names, size, pad) = match &h[..6] {
            b"070707" => (oct(&h[59..65])?, oct(&h[65..76])?, false),
            b"070701" | b"070702" => { s.read_exact(&mut h[76..]).map_err(odd)?; (hex(&h[94..102])?, hex(&h[54..62])?, true) }
            _ => return Err(odd(())),
        };
        if names > 4096 { return Err(odd(())) }
        let mut n = vec![0; names as usize];
        s.read_exact(&mut n).map_err(odd)?;
        if pad { skip(&mut s, (4 - (110 + names) % 4) % 4)? }
        let n = String::from_utf8_lossy(&n).trim_end_matches('\0').to_string();
        if n == "TRAILER!!!" { return Ok(()) }
        let last = n.rsplit('/').next().unwrap_or("").to_string();
        if want(&last) && size > 0 && size <= most {
            let mut b = vec![];
            (&mut s).take(size).read_to_end(&mut b).map_err(odd)?;
            if b.len() as u64 != size { return Err(odd(())) }
            out.push((last, b))
        } else { skip(&mut s, size)? }
        if pad { skip(&mut s, (4 - size % 4) % 4)? }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn zip(b: &[u8]) -> Vec<u8> { let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default()); z.write_all(b).unwrap(); z.finish().unwrap() }
    fn entry(n: &str, b: &[u8], newc: bool) -> Vec<u8> {
        let mut o = if newc { format!("070701{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}", 1, 0o100644, 0, 0, 1, 0, b.len(), 0, 0, 0, 0, n.len() + 1, 0) } else { format!("070707{:06o}{:06o}{:06o}{:06o}{:06o}{:06o}{:06o}{:011o}{:06o}{:011o}", 1, 1, 0o100644, 0, 0, 1, 0, 0, n.len() + 1, b.len()) }.into_bytes();
        o.extend(n.bytes()); o.push(0);
        if newc { while o.len() % 4 > 0 { o.push(0) } }
        o.extend(b);
        if newc { while o.len() % 4 > 0 { o.push(0) } }
        o
    }
    /// A disk image like Apple's: a package on a disk, cut into pieces that are packed in different ways.
    pub fn image(files: &[(&str, &[u8])], wrap: u8) -> Vec<u8> {
        let mut c: Vec<u8> = files.iter().flat_map(|f| entry(f.0, f.1, wrap == 1)).collect();
        c.extend(entry("TRAILER!!!", b"", wrap == 1));
        let load = match wrap {
            0 => { let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::default()); z.write_all(&c).unwrap(); z.finish().unwrap() }
            _ => {
                let mut o = b"pbzx".to_vec();
                o.extend((1u64 << 24).to_be_bytes());
                for (i, p) in c.chunks(1000).enumerate() {
                    let q = if i % 2 == 0 { let mut z = lzma_rust2::XzWriter::new(vec![], lzma_rust2::XzOptions::with_preset(1)).unwrap(); z.write_all(p).unwrap(); z.finish().unwrap() } else { p.to_vec() };
                    o.extend((1u64 << 24).to_be_bytes()); o.extend((q.len() as u64).to_be_bytes()); o.extend(q)
                }
                o
            }
        };
        let toc = format!("<?xml version=\"1.0\"?><xar><toc><file id=\"1\"><name>Fonts.pkg</name><type>directory</type><file id=\"2\"><data><length>{0}</length><encoding style=\"application/octet-stream\"/><offset>20</offset><size>{0}</size></data><name>Payload</name></file></file></toc></xar>", load.len());
        let z = zip(toc.as_bytes());
        let mut disk = vec![0u8; 4096];
        disk.extend(b"xar!"); disk.extend(28u16.to_be_bytes()); disk.extend(1u16.to_be_bytes());
        disk.extend((z.len() as u64).to_be_bytes()); disk.extend((toc.len() as u64).to_be_bytes()); disk.extend(1u32.to_be_bytes());
        disk.extend(z); disk.extend([7u8; 20]); disk.extend(load);
        while disk.len() % 512 > 0 { disk.push(0) }
        let (mut d, mut m, mut n) = (vec![], vec![], 0u32);
        m.extend(0u32.to_be_bytes()); m.extend([0; 4]); m.extend(0u64.to_be_bytes()); m.extend(8u64.to_be_bytes()); m.extend([0; 16]); n += 1;
        for (i, p) in disk[4096..].chunks(1024).enumerate() {
            let (k, q) = match i % 5 {
                0 => (0x8000_0005u32, zip(p)),
                1 => (1, p.to_vec()),
                2 => { let mut z = bzip2::write::BzEncoder::new(vec![], bzip2::Compression::best()); z.write_all(p).unwrap(); (0x8000_0006, z.finish().unwrap()) }
                3 => { let mut o = vec![]; lzfse_rust::encode_bytes(p, &mut o).unwrap(); (0x8000_0007, o) }
                _ => { let mut z = lzma_rust2::XzWriter::new(vec![], lzma_rust2::XzOptions::with_preset(1)).unwrap(); z.write_all(p).unwrap(); (0x8000_0008, z.finish().unwrap()) }
            };
            m.extend(k.to_be_bytes()); m.extend([0; 4]); m.extend((8 + i as u64 * 2).to_be_bytes()); m.extend((p.len() as u64 / 512).to_be_bytes()); m.extend((d.len() as u64).to_be_bytes()); m.extend((q.len() as u64).to_be_bytes());
            d.extend(q); n += 1
        }
        let mut h = b"mish".to_vec(); h.resize(200, 0); h.extend(n.to_be_bytes()); h.extend(m);
        use base64::Engine;
        let x = format!("<?xml version=\"1.0\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist><dict><key>resource-fork</key><dict><key>blkx</key><array><dict><key>Data</key><data>\n{}\n</data></dict></array></dict></dict></plist>", base64::engine::general_purpose::STANDARD.encode(&h));
        let at = d.len() as u64;
        d.extend(x.bytes());
        let mut k = b"koly".to_vec(); k.resize(512, 0);
        k[216..224].copy_from_slice(&at.to_be_bytes()); k[224..232].copy_from_slice(&(x.len() as u64).to_be_bytes());
        d.extend(k);
        d
    }
    #[test]
    fn takes_fonts_out_of_an_image() {
        let big: Vec<u8> = (0..60_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        for wrap in [0, 1] {
            let d = image(&[("./Library/Fonts/Other.otf", b"no"), ("./Library/Fonts/SF-Pro.ttf", &big), ("./x/SF-Pro-Italic.ttf", b"slanted")], wrap);
            let mut o = std::io::Cursor::new(vec![]);
            unpack(&d, &mut o).unwrap();
            let l = from_packages(o.get_ref(), &|n| n.starts_with("SF-"), 1 << 20).unwrap();
            assert_eq!(l.iter().map(|f| (f.0.as_str(), f.1.len())).collect::<Vec<_>>(), [("SF-Pro.ttf", 60_000), ("SF-Pro-Italic.ttf", 7)]);
            assert_eq!(l[0].1, big);
            // too large a file is left alone, and damage is noticed or harmless, never a crash
            assert_eq!(from_packages(o.get_ref(), &|_| true, 100).unwrap().len(), 2);
            for i in (0..d.len()).step_by(97) { let mut b = d.clone(); b[i] ^= 0x5a; let mut o = std::io::Cursor::new(vec![]); if unpack(&b, &mut o).is_ok() { let _ = from_packages(o.get_ref(), &|_| true, 1 << 20); } }
            for i in (0..d.len()).step_by(997) { assert!(unpack(&d[..i], &mut std::io::Cursor::new(vec![])).is_err()) }
        }
    }
    /// The real one from Apple; only where the internet lets us: SS_APPLE=file
    #[test]
    fn opens_apples_own() {
        let Some(p) = std::env::var_os("SS_APPLE") else { return };
        let d = std::fs::read(p).unwrap();
        let mut o = tempish();
        let n = unpack(&d, &mut o.1).unwrap();
        let m = unsafe { memmap2::Mmap::map(&o.1) }.unwrap();
        let l = from_packages(&m, &|n| n.starts_with("SF-"), 64 << 20).unwrap();
        println!("image {} disk {n} files {}: {:?}", d.len(), l.len(), l.iter().map(|f| (f.0.clone(), f.1.len())).collect::<Vec<_>>());
        let f = l.iter().find(|f| f.0 == "SF-Pro.ttf").expect("SF-Pro.ttf");
        assert!(rustybuzz::Face::from_slice(&f.1, 0).is_some());
        drop(m); drop(o.1);
        let _ = std::fs::remove_file(o.0);
        crate::fonts::sf_from(&d).unwrap();
        assert!(crate::fonts::has(crate::fonts::SF))
    }
    fn tempish() -> (std::path::PathBuf, std::fs::File) { let p = std::env::temp_dir().join("ss-dmg-test"); let f = std::fs::File::options().read(true).write(true).create(true).truncate(true).open(&p).unwrap(); (p, f) }
}
