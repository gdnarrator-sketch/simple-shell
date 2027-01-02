//! Pictures and colors that an app keeps together in one file, `Assets.car`.
use std::collections::HashMap;
use tiny_skia as sk;

fn be(b: &[u8], at: usize) -> Option<usize> { Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize) }
fn le(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?)) }
fn sh(b: &[u8], at: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)) }
/// A file of numbered blocks; some of them have names, and some are trees of further blocks.
struct Bom<'a> { b: &'a [u8], at: Vec<(usize, usize)>, names: HashMap<String, usize> }
impl<'a> Bom<'a> {
    fn open(b: &'a [u8]) -> Option<Bom<'a>> {
        if !b.starts_with(b"BOMStore") { return None } let (i, v) = (be(b, 16)?, be(b, 24)?); let n = be(b, i)?.min(b.len() / 8); let at = (0..n).map(|k| Some((be(b, i + 4 + k * 8)?, be(b, i + 8 + k * 8)?))).collect::<Option<_>>()?;
        let mut names = HashMap::new(); let mut p = v + 4; for _ in 0..be(b, v)?.min(64) { let n = *b.get(p + 4)? as usize; names.insert(String::from_utf8_lossy(b.get(p + 5..p + 5 + n)?).into_owned(), be(b, p)?); p += 5 + n } Some(Bom { b, at, names })
    }
    fn block(&self, i: usize) -> Option<&'a [u8]> { let (a, n) = *self.at.get(i)?; self.b.get(a..a.checked_add(n)?) }
    fn named(&self, n: &str) -> Option<&'a [u8]> { self.block(*self.names.get(n)?) }
    fn tree(&self, n: &str) -> Vec<(&'a [u8], &'a [u8])> { (|| { let t = self.named(n)?; if !t.starts_with(b"tree") { return None } let mut p = be(t, 8)?; let mut o = vec![]; let half = |b: &[u8], a: usize| b.get(a..a + 2).map(|x| u16::from_be_bytes([x[0], x[1]])); for _ in 0..40 { let b = self.block(p)?; if half(b, 0)? != 0 { break } p = be(b, 12)? } for _ in 0..100_000 { let b = self.block(p)?; for k in 0..half(b, 2)? as usize { let (v, q) = (be(b, 12 + k * 8)?, be(b, 16 + k * 8)?); if let (Some(k), Some(v)) = (self.block(q), self.block(v)) { o.push((k, v)) } } p = be(b, 4)?; if p == 0 { break } } Some(o) })().unwrap_or_default() }
}
pub enum Thing { Picture(sk::Pixmap), File(Vec<u8>, &'static str), Color([f64; 4]) }
pub struct One { pub name: String, pub scale: f64, pub dark: bool, pub plain: bool, pub size: (u32, u32), pub kind: String, id: u16, key: Vec<(u32, u16)>, b: Vec<u8>, head: usize, row: usize, from: Option<Link> }
/// A piece of a bigger picture that is kept elsewhere in the file.
struct Link { x: u32, y: u32, w: u32, h: u32, key: Vec<(u32, u16)> }
/// Everything in such a file, still packed.
pub struct Car { pub all: Vec<One>, names: HashMap<String, u16> }
fn unpack(kind: u32, b: &[u8], want: usize) -> Option<Vec<u8>> {
    Some(match kind { 0 => b.to_vec(), 1 => { let mut o = Vec::with_capacity(want); let mut i = 0; while i < b.len() && o.len() < want { let c = b[i]; i += 1; if c < 128 { let n = (c as usize + 1).min(b.len() - i); o.extend(&b[i..i + n]); i += n } else { o.extend(std::iter::repeat_n(*b.get(i)?, c as usize - 125)); i += 1 } } o }
        2 => { use std::io::Read; let mut o = vec![]; if b.starts_with(&[0x1f, 0x8b]) { flate2::read::GzDecoder::new(b).read_to_end(&mut o).ok()?; } else { flate2::read::ZlibDecoder::new(b).read_to_end(&mut o).ok()?; } o }
        3 | 4 | 8 => { let mut o = vec![]; if b.starts_with(b"bvx") { lzfse_rust::LzfseDecoder::default().decode_bytes(b, &mut o).ok()?; } else { o = short(b)? } o } _ => return None })
}
/// The small kind of packing, without a head of its own: some bytes as they are, then some that were there before.
pub fn short(b: &[u8]) -> Option<Vec<u8>> {
    let mut o: Vec<u8> = vec![]; let (mut i, mut d) = (0, 0); loop {
        let c = *b.get(i)? as usize; let n = |k: usize| b.get(i + k).map(|x| *x as usize); let (l, m, step);
        match c { 0x06 => return Some(o), 0x0e | 0x16 => { i += 1; continue } 0xe0 => (l, m, step) = (n(1)? + 16, 0, 2), 0xe1..=0xef => (l, m, step) = (c & 15, 0, 1), 0xf0 => (l, m, step) = (0, n(1)? + 16, 2), 0xf1..=0xff => (l, m, step) = (0, c & 15, 1), 0x70..=0x7f | 0xd0..=0xdf => return None,
            0xa0..=0xbf => { let w = n(1)? | n(2)? << 8; (l, m, step) = (c >> 3 & 3, ((c & 7) << 2 | w & 3) + 3, 3); d = w >> 2 }
            _ => { l = c >> 6; m = (c >> 3 & 7) + 3; match c & 7 { 7 => { d = n(1)? | n(2)? << 8; step = 3 } 6 => { if l == 0 { return None } step = 1 } x => { d = x << 8 | n(1)?; step = 2 } } } }
        i += step; o.extend(b.get(i..i + l)?); i += l; if m > 0 { if d == 0 || d > o.len() || o.len() + m > 1 << 28 { return None } for _ in 0..m { o.push(o[o.len() - d]) } }
    }
}
/// Rows with a list of where each one starts; every row is made of runs: one pixel many times, or many pixels once.
fn runs(d: &[u8], w: usize, h: usize, each: usize) -> Option<Vec<u8>> {
    let mut o = Vec::with_capacity(w * h * each); for y in 0..h { let mut p = le(d, 12 + y * 4)? as usize; let mut x = 0; while x < w { let c = le(d, p)?; let n = (c & 0x7fff_ffff) as usize; p += 4; if n == 0 || x + n > w { return None } if c >> 31 != 0 { let q = d.get(p..p + each)?; for _ in 0..n { o.extend(q) } p += each } else { o.extend(d.get(p..p + n * each)?); p += n * each } x += n } } Some(o)
}
/// A head, then one or more pieces that each hold some of the rows.
fn chain(b: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    if b.get(..4)? != b"dmp2" || sh(b, 8)? as usize != w { return None } let (kind, n, each) = (b[4], b[7], sh(b, 10)? as usize); let mut p = 12; let mut pal: &[u8] = &[]; if kind == 4 { let c = sh(b, 12)? as usize * 4; pal = b.get(16..16 + c)?; p = 16 + c }
    let mut o = vec![]; let mut y = 0; while y < h { let (l, m) = (le(b, p)? as usize, each.min(h - y)); if m == 0 { return None } o.extend(deep(b.get(p + 4..p + 4 + l)?, kind, n, pal, w, m)?); p += 4 + l; y += m } Some(o)
}
/// Small pictures as newer tools keep them: what is left of each pixel after guessing it from the ones beside it. Comes out as blue, green, red, alpha.
fn deep(b: &[u8], kind: u8, n: u8, all: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let size = w * h; if kind == 4 && n & 15 == 4 { let d = unpack(4, b, size)?; return d.get(..size)?.iter().map(|i| all.get(*i as usize * 4..*i as usize * 4 + 4)).collect::<Option<Vec<_>>>().map(|v| v.concat()) }
    let d = unpack(4, b, size * 7 + h)?; let mut o = vec![0; size * 4];
    if kind == 3 && n == 2 { for (q, s) in o.chunks_mut(4).zip(d.get(..size * 2)?.chunks(2)) { q.copy_from_slice(&[s[0], s[0], s[0], s[1]]) } return Some(o) }
    if kind == 3 && n == 4 { return (d.len() >= size * 4).then(|| d[..size * 4].to_vec()) }
    if kind == 3 && n == 18 { for (q, s) in o.chunks_mut(4).zip(d.get(..size * 4)?.chunks(4)) { q.copy_from_slice(&[s[1], s[1], s[1], s[3]]) } return Some(o) }
    let n = n & 15; let alpha = n == 2 || n == 4; let many = if n > 2 { 3 } else { 1 }; if kind != 2 || !(1..=4).contains(&n) { return None } let (a, d) = if alpha { let (a, d) = d.split_at_checked(size)?; (Some(a), d) } else { (None, &d[..]) }; let (ways, d) = d.split_at_checked(h)?; let (up, low) = d.split_at_checked(size * many)?; if low.len() < size * many { return None }
    let mut v = vec![[0i32; 3]; size]; for y in 0..h { for x in 0..w { let i = y * w + x; let (l, u) = (if x > 0 { v[i - 1] } else { [0; 3] }, if y > 0 { v[i - w] } else { [0; 3] }); let c = if x > 0 && y > 0 { v[i - w - 1] } else { [0; 3] };
        let g = match ways[y] { 0 => [0; 3], 1 => if (u[0] - c[0]).abs() <= (l[0] - c[0]).abs() { l } else { u }, 2 => l, 3 => u, 4 => std::array::from_fn(|k| (l[k] + u[k] + 1) >> 1), _ => return None };
        for k in 0..many { let r = (up[i * many + k] as i32) << 8 | low[i * many + k] as i32; v[i][k] = g[k] + if r & 1 != 0 { -(r >> 1) } else { r >> 1 } }
        let [l, co, cg] = v[i]; let t = l - (cg >> 1); let g = cg + t; let r = t - (co >> 1); let b = r + co; let q = &mut o[i * 4..i * 4 + 4]; let f = |x: i32| x.clamp(0, 255) as u8; q.copy_from_slice(&[f(r), f(g), f(b), a.map_or(255, |a| a[i])]) } }
    Some(o)
}
impl Car {
    pub fn open(b: &[u8]) -> Option<Car> {
        let m = Bom::open(b)?; let f = m.named("KEYFORMAT")?; let n = le(f, 8)? as usize; let keys: Vec<u32> = (0..n).map_while(|i| le(f, 12 + i * 4)).collect(); let place = |k: u32| keys.iter().position(|x| *x == k);
        let mut names = HashMap::new(); for (k, v) in m.tree("FACETKEYS") { let n = sh(v, 4)? as usize; for i in 0..n { if sh(v, 6 + i * 4)? == 17 { names.insert(String::from_utf8_lossy(k).trim_end_matches('\0').to_string(), sh(v, 8 + i * 4)?); } } }
        let back: HashMap<u16, &String> = names.iter().map(|(a, b)| (*b, a)).collect(); let dark: Vec<u16> = m.tree("APPEARANCEKEYS").into_iter().filter(|(k, _)| String::from_utf8_lossy(k).contains("Dark")).filter_map(|(_, v)| sh(v, 0)).collect(); let mut all = vec![];
        for (k, v) in m.tree("RENDITIONS") { let Some(()) = (|| { if !v.starts_with(b"ISTC") { return None } let val = |n: u32| place(n).and_then(|p| sh(k, p * 2)).unwrap_or(0); let id = val(17); let t = le(v, 168)? as usize; let head = 184 + t; let (mut p, mut row, mut from) = (184, 0, None); let key = |it: &mut dyn Iterator<Item = (u32, u16)>| { let mut k: Vec<(u32, u16)> = it.filter(|x| x.1 != 0).collect(); k.sort(); k }; while p + 8 <= head { let (kind, n) = (le(v, p)?, le(v, p + 4)? as usize); if kind == 1007 { row = le(v, p + 8)? as usize } if kind == 1010 && v.get(p + 8..p + 12) == Some(b"KLNI") { let q = p + 16; let k = (q + 22..p + 8 + n).step_by(4).map_while(|a| Some((sh(v, a)? as u32, sh(v, a + 2)?))).take_while(|x| x.0 != 0); from = Some(Link { x: le(v, q)?, y: le(v, q + 4)?, w: le(v, q + 8)?, h: le(v, q + 12)?, key: key(&mut { k }) }) } p += 8 + n }
            let kind: String = v.get(24..28)?.iter().rev().map(|c| *c as char).collect(); all.push(One { name: back.get(&id).map_or(String::new(), |s| s.to_string()), scale: (le(v, 20)? as f64 / 100.).max(1.), dark: dark.contains(&val(7)), plain: le(v, 8)? >> 4 & 15 == 2, size: (le(v, 12)?, le(v, 16)?), kind, id, key: key(&mut keys.iter().enumerate().filter_map(|(i, a)| Some((*a, sh(k, i * 2)?)))), b: v.to_vec(), head, row, from }); Some(()) })() else { continue }; }
        Some(Car { all, names })
    }
    /// The one that fits best: by name, for light or dark, sharp enough first.
    pub fn find(&self, n: &str, dark: bool) -> Vec<&One> { let Some(id) = self.names.get(n) else { return vec![] }; let mut l: Vec<&One> = self.all.iter().filter(|o| o.id == *id).collect(); l.sort_by_key(|o| std::cmp::Reverse(((o.dark == dark) as u32 * 4 + (!o.dark) as u32 * 2, if o.scale == 2. { 3 } else if o.scale == 1. { 2 } else { 1 }, if o.size.0 > 512 { 1 } else { o.size.0 }))); l }
    pub fn picture(&self, n: &str, dark: bool) -> Option<(sk::Pixmap, f64, bool)> { self.find(n, dark).into_iter().find_map(|o| match self.take(o)? { Thing::Picture(p) => Some((p, o.scale, o.plain || n.ends_with("Template"))), _ => None }) }
    pub fn color(&self, n: &str, dark: bool) -> Option<[f64; 4]> { self.find(n, dark).into_iter().find_map(|o| match self.take(o)? { Thing::Color(c) => Some(c), _ => None }) }
    pub fn file(&self, n: &str) -> Option<(Vec<u8>, &'static str)> { self.find(n, false).into_iter().find_map(|o| match self.take(o)? { Thing::File(d, k) => Some((d, k)), _ => None }) }
    /// Opens one, also when it is cut out of a bigger picture.
    pub fn take(&self, o: &One) -> Option<Thing> {
        let Some(f) = &o.from else { return o.open() }; let Thing::Picture(p) = self.all.iter().find(|x| x.from.is_none() && x.key == f.key)?.open()? else { return None };
        if f.w == 0 || f.h == 0 || f.x.checked_add(f.w)? > p.width() || f.y.checked_add(f.h)? > p.height() { return None } let top = p.height() - f.y - f.h; let mut n = sk::Pixmap::new(f.w, f.h)?; for y in 0..f.h { let a = ((top + y) * p.width() + f.x) as usize; n.pixels_mut()[(y * f.w) as usize..((y + 1) * f.w) as usize].copy_from_slice(&p.pixels()[a..a + f.w as usize]) } Some(Thing::Picture(n))
    }
    pub fn has(&self, n: &str) -> bool { self.names.contains_key(n) }
}
impl One {
    pub fn open(&self) -> Option<Thing> {
        let b = self.b.get(self.head..)?; let tag = b.get(..4)?;
        if tag == b"RLOC" { let n = le(b, 12)? as usize; let c: Vec<f64> = (0..n.min(5)).map_while(|i| b.get(16 + i * 8..24 + i * 8).map(|x| f64::from_le_bytes(x.try_into().unwrap()))).collect(); return Some(Thing::Color(match c[..] { [g, a] => [g, g, g, a], [r, g, b, a, ..] => [r, g, b, a], _ => return None })) }
        if tag == b"DWAR" { let n = le(b, 8)? as usize; let mut d = b.get(12..12 + n)?.to_vec(); if d.starts_with(b"bvx") { d = unpack(4, &d, 0)? } return Some(Thing::File(d, match self.kind.trim() { "PDF" => "pdf", "JPEG" => "jpg", "HEIF" => "heic", "SVG" => "svg", _ => "" })) }
        if tag != b"MLEC" { return None }
        let (kind, n) = (le(b, 8)?, le(b, 12)? as usize); let d = b.get(16..)?; let d = if d.starts_with(b"KCBC") { d } else { d.get(..n.min(d.len()))? }; let (w, h) = self.size; if w == 0 || h == 0 || w > 8192 || h > 8192 { return None } let each = match self.kind.as_str() { "GA8 " | "RGB5" => 2, "RGBW" => 8, _ => 4 };
        let row = if self.row >= w as usize * each { self.row } else { w as usize * each }; let want = row * h as usize; let mut px;
        if kind == 11 && d.starts_with(b"KCBC") { let mut o = vec![]; let mut p = 0; while d.get(p..p + 4) == Some(b"KCBC") { let n = le(d, p + 16)? as usize; o.extend(chain(d.get(p + 36..p + 20 + n)?, w as usize, le(d, p + 12)? as usize)?); p += 20 + n } return self.done(o, w as usize * 4, 4) }
        if kind == 11 { return self.done(chain(d.get(16..)?, w as usize, h as usize)?, w as usize * 4, 4) }
        if kind == 1 && matches!(le(d, 0)?, 3 | 4) && le(d, 4)? == w && le(d, 8)? == h { return self.done(runs(d, w as usize, h as usize, each)?, w as usize * each, each) }
        if kind == 8 { px = unpack(8, d, want)?; if le(&px, 0)? == 0xcafe_f00d { let c = sh(&px, 8)? as usize; let pal: Vec<[u8; 4]> = px.get(10..10 + c * 4)?.chunks(4).map(|c| c.try_into().unwrap()).collect(); let i = px.get(10 + c * 4..)?; let line = i.len() / h as usize; let mut o = Vec::with_capacity(w as usize * h as usize * 4); for y in 0..h as usize { for x in 0..w as usize { o.extend(pal.get(*i.get(y * line + x)? as usize).copied().unwrap_or_default()) } } return self.done(o, w as usize * 4, 4) } }
        else if d.starts_with(b"KCBC") { px = vec![]; let mut p = 0; while d.get(p..p + 4) == Some(b"KCBC") { let (rows, n) = (le(d, p + 12)? as usize, le(d, p + 16)? as usize); px.extend(unpack(kind, d.get(p + 20..p + 20 + n)?, rows * row)?); p += 20 + n } } else { px = unpack(kind, d, want)? }
        self.done(px, row, each)
    }
    fn done(&self, px: Vec<u8>, row: usize, each: usize) -> Option<Thing> { let (w, h) = self.size; let row = if px.len() < row * h as usize { px.len() / h as usize } else { row }; if row < w as usize * each { return None } let mut p = sk::Pixmap::new(w, h)?; for (y, l) in p.pixels_mut().chunks_mut(w as usize).enumerate() { for (x, o) in l.iter_mut().enumerate() { let s = px.get(y * row + x * each..y * row + (x + 1) * each)?; let [b, g, r, a] = if each == 8 { let f = |i: usize| { let v = u16::from_le_bytes([s[i], s[i + 1]]) as u32; if v >> 15 != 0 || v < 0x400 { 0 } else { (f32::from_bits((v << 13) + (112 << 23)) * 255. + 0.5) as u8 } }; [f(4), f(2), f(0), f(6)] } else if each == 4 { [s[0], s[1], s[2], s[3]] } else { [s[0], s[0], s[0], s[1]] }; *o = sk::PremultipliedColorU8::from_rgba(r.min(a), g.min(a), b.min(a), a)? } } Some(Thing::Picture(p)) }
}
#[cfg(test)] mod tests {
    /// SS_CAR names such a file, SS_CARS a folder for what comes out.
    #[test] fn a_file() { let Ok(f) = std::env::var("SS_CAR") else { return }; let c = super::Car::open(&std::fs::read(f).unwrap()).unwrap(); let mut n = 0; for o in &c.all { let t = c.take(o); let pack = super::le(&o.b, o.head + 8); let w = match &t { Some(super::Thing::Picture(p)) => { if let Ok(d) = std::env::var("SS_CARS") { let _ = p.save_png(format!("{d}/{n:03}-{}.png", o.name.replace('/', "_"))); } n += 1; "picture".into() } Some(super::Thing::File(d, k)) => format!("file {k} {}", d.len()), Some(super::Thing::Color(c)) => format!("color {c:?}"), None => format!("BAD {:?} pack {pack:?}", o.b.get(o.head..o.head + 4).map(String::from_utf8_lossy)) }; println!("{:?} {} {:?} x{} dark {} {w}{}", o.name, o.kind, o.size, o.scale, o.dark, if o.plain { " plain" } else { "" }) } }
}
