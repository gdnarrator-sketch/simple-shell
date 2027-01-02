//! Reads Apple's disk images (.dmg) far enough to take single files out of an installer inside one. Nothing in it is
//! ever run: the image is unpacked, the package in it is looked up, and the wanted files are copied out.
use std::io::{Read, Seek, SeekFrom, Write};
mod disk;
mod hfs;
mod apfs;
pub mod volume;
use disk::Disk;
pub use volume::Volume;

type Res<T> = Result<T, String>;
fn odd<T>(_: T) -> String { "Apple's file is built in a way that SimpleOS doesn't know yet.".into() }
fn b32(d: &[u8], at: usize) -> Res<u32> { d.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn b64(d: &[u8], at: usize) -> Res<u64> { d.get(at..at + 8).map(|b| u64::from_be_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn le16(d: &[u8], at: usize) -> Res<u16> { d.get(at..at + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn le32(d: &[u8], at: usize) -> Res<u32> { d.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn le64(d: &[u8], at: usize) -> Res<u64> { d.get(at..at + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| odd(())) }
fn cut(d: &[u8], at: u64, n: u64) -> Res<&[u8]> { let e = at.checked_add(n).ok_or_else(|| odd(()))?; d.get(at as usize..e as usize).ok_or_else(|| odd(())) }
/// No image is unpacked beyond this, and no piece of one.
const MOST: u64 = 4 << 30;
const PIECE: u64 = 64 << 20;

/// The lists in an image that say where which piece of the disk is.
fn pieces(x: &[u8]) -> Res<Vec<Vec<u8>>> {
    let x = std::str::from_utf8(x).map_err(odd)?;
    let x = roxmltree::Document::parse_with_options(x, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(odd)?;
    let list = x.descendants().find(|n| n.has_tag_name("key") && n.text() == Some("blkx")).and_then(|n| n.next_sibling_element()).ok_or_else(|| odd(()))?;
    list.descendants().filter(|n| n.has_tag_name("data")).map(|n| {
        use base64::Engine;
        let t: String = n.text().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
        let m = base64::engine::general_purpose::STANDARD.decode(t).map_err(odd)?;
        if m.starts_with(b"mish") { Ok(m) } else { Err(odd(())) }
    }).collect()
}
/// One piece as it was before it was packed: `n` bytes of the disk.
fn squeezed(kind: u32, s: &[u8], n: u64) -> Res<Vec<u8>> {
    let all = |r: &mut dyn Read| -> Res<Vec<u8>> { let mut v = vec![]; r.take(n).read_to_end(&mut v).map_err(|_| "The disk image is damaged.".to_string())?; Ok(v) };
    let v = match kind {
        1 => s.to_vec(),
        0x8000_0004 => adc(s, n as usize)?,
        0x8000_0005 => all(&mut flate2::read::ZlibDecoder::new(s))?,
        0x8000_0006 => all(&mut bzip2::read::BzDecoder::new(s))?,
        0x8000_0007 => { let mut v = vec![]; lzfse_rust::LzfseRingDecoder::default().decode(&mut &*s, &mut Lid(&mut v, n as usize)).map_err(odd)?; v }
        0x8000_0008 => all(&mut lzma_rust2::XzReader::new(s, true))?,
        _ => return Err(odd(())),
    };
    if v.len() as u64 == n { Ok(v) } else { Err("The disk image is damaged.".into()) }
}
/// Apple's oldest way to pack: bytes as they are, or a look back at what came before.
fn adc(s: &[u8], n: usize) -> Res<Vec<u8>> {
    let mut v = Vec::with_capacity(n);
    let mut i = 0;
    while i < s.len() && v.len() < n {
        let b = s[i];
        let (len, back) = if b & 0x80 != 0 {
            let k = (b & 0x7f) as usize + 1;
            v.extend(s.get(i + 1..i + 1 + k).ok_or_else(|| odd(()))?);
            i += 1 + k;
            continue
        } else if b & 0x40 != 0 { let q = s.get(i + 1..i + 3).ok_or_else(|| odd(()))?; i += 3; ((b & 0x3f) as usize + 4, (q[0] as usize) << 8 | q[1] as usize) } else { let q = *s.get(i + 1).ok_or_else(|| odd(()))? as usize; i += 2; ((b >> 2 & 15) as usize + 3, (b as usize & 3) << 8 | q) };
        let from = v.len().checked_sub(back + 1).ok_or_else(|| odd(()))?;
        for k in 0..len { let c = v[from + k]; v.push(c) }
    }
    v.truncate(n);
    Ok(v)
}
/// Writes the disk that the image stands for, piece by piece.
pub fn unpack<W: Write + Seek>(d: &[u8], out: &mut W) -> Res<u64> {
    let k = d.len().checked_sub(512).map(|n| &d[n..]).filter(|k| k.starts_with(b"koly")).ok_or("That isn't a disk image.")?;
    let (fork, at, len) = (b64(k, 24)?, b64(k, 216)?, b64(k, 224)?);
    let mut end = 0;
    for m in pieces(cut(d, at, len)?)? {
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
                    squeezed(kind, s, n)?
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
fn package(d: &[u8], want: &dyn Fn(&str) -> bool, most: u64, out: &mut Vec<(String, Vec<u8>)>) -> Res<()> { payloads(d, &mut |s| cpio(open(s)?, want, most, out)) }
/// What an installer brings, one pack after the other.
fn payloads(d: &[u8], f2: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
    if d.len() < 28 { return Err(odd(())) }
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
        f2(s)?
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
fn cpio(s: Box<dyn Read + '_>, want: &dyn Fn(&str) -> bool, most: u64, out: &mut Vec<(String, Vec<u8>)>) -> Res<()> {
    each(s, &mut |n, _, size, r| {
        let last = n.rsplit('/').next().unwrap_or("").to_string();
        if want(&last) && size > 0 && size <= most { let mut b = vec![]; r.read_to_end(&mut b).map_err(odd)?; if b.len() as u64 != size { return Err(odd(())) } out.push((last, b)) }
        Ok(())
    })
}
/// Goes through an installer's files: name, kind (as Unix counts it), size, and what is in it.
fn each(mut s: Box<dyn Read + '_>, f: &mut dyn FnMut(&str, u64, u64, &mut dyn Read) -> Res<()>) -> Res<()> {
    fn skip(s: &mut dyn Read, n: u64) -> Res<()> { if std::io::copy(&mut s.take(n), &mut std::io::sink()).map_err(odd)? == n { Ok(()) } else { Err(odd(())) } }
    let oct = |b: &[u8]| std::str::from_utf8(b).ok().and_then(|t| u64::from_str_radix(t, 8).ok()).ok_or_else(|| odd(()));
    let hex = |b: &[u8]| std::str::from_utf8(b).ok().and_then(|t| u64::from_str_radix(t, 16).ok()).ok_or_else(|| odd(()));
    loop {
        let mut h = [0u8; 110];
        s.read_exact(&mut h[..76]).map_err(odd)?;
        let (mode, names, size, pad) = match &h[..6] {
            b"070707" => (oct(&h[18..24])?, oct(&h[59..65])?, oct(&h[65..76])?, false),
            b"070701" | b"070702" => { s.read_exact(&mut h[76..]).map_err(odd)?; (hex(&h[14..22])?, hex(&h[94..102])?, hex(&h[54..62])?, true) }
            _ => return Err(odd(())),
        };
        if names > 4096 { return Err(odd(())) }
        let mut n = vec![0; names as usize];
        s.read_exact(&mut n).map_err(odd)?;
        if pad { skip(&mut s, (4 - (110 + names) % 4) % 4)? }
        let n = String::from_utf8_lossy(&n).trim_end_matches('\0').to_string();
        if n == "TRAILER!!!" { return Ok(()) }
        let mut r = (&mut s).take(size);
        f(&n, mode, size, &mut r)?;
        let left = r.limit();
        skip(&mut s, left)?;
        if pad { skip(&mut s, (4 - size % 4) % 4)? }
    }
}
/// Takes the apps out of an installer (.pkg) into `root`. Nothing in it is run, and what it would put elsewhere stays
/// where it is. Says how many files those were.
#[cfg(not(target_arch = "wasm32"))]
pub fn installer(p: &std::path::Path, root: &std::path::Path, on: &mut dyn FnMut(u64) -> Res<()>) -> Res<usize> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    // SAFETY: only read, and every length in it is checked
    let d = unsafe { memmap2::Mmap::map(&f) }.map_err(|e| e.to_string())?;
    if !d.starts_with(b"xar!") { return Err("This isn't an installer that SimpleOS can read.".into()) }
    let (mut left, mut links) = (0, vec![]);
    payloads(&d, &mut |s| each(open(s)?, &mut |n, mode, size, r| {
        on(0)?;
        let parts: Vec<&str> = n.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        let Some(k) = parts.iter().position(|s| s.to_lowercase().ends_with(".app")) else { left += (mode >> 12 == 8) as usize; return Ok(()) };
        if parts.contains(&"..") { return Err("It has a file name that isn't safe.".into()) }
        let at = parts[k..].iter().fold(root.to_path_buf(), |a, n| a.join(crate::images::safe(n)));
        match mode >> 12 {
            4 => { std::fs::create_dir_all(&at).map_err(|e| e.to_string())? }
            10 if size < 4096 => { let mut t = String::new(); if r.read_to_string(&mut t).is_ok() { links.push((at, t)) } }
            8 => {
                if let Some(d) = at.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())? }
                let mut o = std::io::BufWriter::new(std::fs::File::create(&at).map_err(|e| e.to_string())?);
                let mut b = vec![0u8; 1 << 16];
                loop { let n = r.read(&mut b).map_err(odd)?; if n == 0 { break } o.write_all(&b[..n]).map_err(|e| format!("There is no room to unpack it: {e}"))?; on(n as u64)? }
                o.flush().map_err(|e| e.to_string())?
            }
            _ => {}
        }
        Ok(())
    }))?;
    // links to files beside them become copies, as on a disk image
    for (at, to) in links {
        if to.starts_with('/') { continue }
        let Some(mut q) = at.parent().map(|d| d.to_path_buf()) else { continue };
        for s in to.split('/') { match s { "" | "." => {} ".." => { q.pop(); } s => q.push(crate::images::safe(s)) } }
        if q.starts_with(root) && q.is_file() && !at.exists() { let _ = std::fs::hard_link(&q, &at).or_else(|_| std::fs::copy(&q, &at).map(|_| ())); }
    }
    if !std::fs::read_dir(root).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".app"))) { return Err("There is no app in it that SimpleOS could add. Nothing was changed.".into()) }
    Ok(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A small installer, made here: an app with a link in it, something for another place, and a name that wants out.
    #[test]
    fn takes_apps_from_an_installer() {
        let one = |n: &str, mode: u32, b: &[u8]| { let mut v = format!("070707{:06o}{:06o}{mode:06o}{:06o}{:06o}{:06o}{:06o}{:011o}{:06o}{:011o}", 1, 1, 0, 0, 1, 0, 0, n.len() + 1, b.len()).into_bytes(); v.extend(n.as_bytes()); v.push(0); v.extend(b); v };
        let pack = |l: &[(&str, u32, &[u8])]| {
            let mut c = vec![]; for (n, m, b) in l { c.extend(one(n, *m, b)) } c.extend(one("TRAILER!!!", 0, b""));
            let z = |b: &[u8]| { let mut e = flate2::write::ZlibEncoder::new(vec![], Default::default()); e.write_all(b).unwrap(); e.finish().unwrap() };
            let mut g = flate2::write::GzEncoder::new(vec![], Default::default()); g.write_all(&c).unwrap(); let g = g.finish().unwrap();
            let t = format!("<xar><toc><file id=\"1\"><name>x.pkg</name><file id=\"2\"><name>Payload</name><data><offset>0</offset><length>{}</length></data></file></file></toc></xar>", g.len()); let tz = z(t.as_bytes());
            let mut x = b"xar!\0\x1c\0\x01".to_vec(); x.extend((tz.len() as u64).to_be_bytes()); x.extend((t.len() as u64).to_be_bytes()); x.extend([0; 4]); x.extend(tz); x.extend(g); x
        };
        let d = std::env::temp_dir().join(format!("sshell-pkg-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("o")).unwrap(); let p = d.join("x.pkg");
        std::fs::write(&p, pack(&[("./Applications/Boats.app", 0o40755, b""), ("./Applications/Boats.app/Contents/Info.plist", 0o100644, b"<plist/>"), ("./Applications/Boats.app/Contents/MacOS/Boats", 0o100755, b"sail"), ("./Applications/Boats.app/Contents/MacOS/b", 0o120755, b"Boats"), ("./Library/Thing.txt", 0o100644, b"no")])).unwrap();
        assert_eq!(installer(&p, &d.join("o"), &mut |_| Ok(())), Ok(1));
        assert_eq!(std::fs::read_to_string(d.join("o/Boats.app/Contents/MacOS/Boats")).unwrap(), "sail");
        assert_eq!(std::fs::read_to_string(d.join("o/Boats.app/Contents/MacOS/b")).unwrap(), "sail");
        assert!(!d.join("o/Library").exists());
        std::fs::create_dir(d.join("q")).unwrap(); std::fs::write(&p, pack(&[("./A.app/../../../out", 0o100644, b"x")])).unwrap();
        assert!(installer(&p, &d.join("q"), &mut |_| Ok(())).is_err() && !d.join("out").exists());
        std::fs::write(&p, pack(&[("./usr/local/bin/x", 0o100644, b"x")])).unwrap();
        assert!(installer(&p, &d.join("q"), &mut |_| Ok(())).unwrap_err().starts_with("There is no app"));
        let good = std::fs::read(&p).unwrap(); for n in 0..good.len() { std::fs::write(&p, &good[..n]).unwrap(); let _ = installer(&p, &d.join("q"), &mut |_| Ok(())); }
        let _ = std::fs::remove_dir_all(d);
    }
    /// Real ones, where there are some: SS_DMGS=folder. Writes what came out beside them.
    #[test]
    fn opens_real_images() {
        let Some(d) = std::env::var_os("SS_DMGS") else { return };
        for e in std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "pkg")) {
            let (t0, to) = (std::time::Instant::now(), e.path().with_extension("out")); let _ = std::fs::remove_dir_all(&to);
            println!("{:?} {:?} {:?}", e.file_name(), installer(&e.path(), &to, &mut |_| Ok(())), t0.elapsed())
        }
        for e in std::fs::read_dir(d).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "dmg")) {
            let t0 = std::time::Instant::now();
            let mut v = match Volume::open(&e.path()) { Ok(v) => v, Err(w) => { println!("{:?}: {w}", e.file_name()); continue } };
            let t1 = t0.elapsed();
            let to = e.path().with_extension("out");
            let _ = std::fs::remove_dir_all(&to);
            let t = v.copy(&to, &mut |_| Ok(())).unwrap();
            println!("{:?} “{}” open {t1:?} all {:?}\n   {t:?}", e.file_name(), v.name, t0.elapsed())
        }
    }
    /// Damaged ones, made from a small real one: SS_DMG1=file. They may fail, but not crash or hang.
    #[test]
    fn damage_is_no_crash() {
        let Some(f) = std::env::var_os("SS_DMG1") else { return };
        let good = { let mut v = vec![]; unpack(&std::fs::read(f).unwrap(), &mut std::io::Cursor::new(&mut v)).unwrap(); v };
        let p = std::env::temp_dir().join("ss-dmg-bad.img");
        std::fs::write(&p, &good).unwrap();
        let mut f = std::fs::File::options().write(true).open(&p).unwrap();
        let (mut x, mut fine, mut bad) = (12345u64, 0, 0);
        // where the lists are kept, not the files: what isn't text or zeros near the start of each block
        for n in 0..400 {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let at = if n % 2 == 0 { (x >> 20) % (200 << 10).min(good.len() as u64) } else { (x >> 20) % good.len() as u64 };
            f.seek(SeekFrom::Start(at)).unwrap(); f.write_all(&[(x >> 50) as u8; 3]).unwrap();
            match Volume::open(&p) { Ok(v) => { let _ = v.list().len(); fine += 1 } Err(_) => bad += 1 }
            let k = (at as usize + 3).min(good.len());
            f.seek(SeekFrom::Start(at)).unwrap(); f.write_all(&good[at as usize..k]).unwrap();
        }
        println!("{fine} opened, {bad} refused");
        let _ = std::fs::remove_file(p);
    }
    #[test]
    fn old_packing_comes_out_right() {
        // "abc", then nine more from two places back, then four from a far look back
        assert_eq!(adc(&[0x82, b'a', b'b', b'c', 6 << 2, 2, 0x40, 0, 11], 16).unwrap(), b"abcabcabcabcabca");
        assert!(adc(&[0x40, 0, 9], 4).is_err());
        assert_eq!(crate::images::safe("a/b:c?. "), "a_b_c_");
        assert_eq!(crate::images::safe("con.txt"), "_con.txt");
        assert_eq!(crate::images::safe(".."), "_");
    }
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
