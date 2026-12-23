//! HEIC / HEIF pictures, including multi-image "dynamic" wallpapers.
use crate::gfx::{from_rgba, Pixmap};

pub fn is_heic(b: &[u8]) -> bool {
    b.len() > 12 && &b[4..8] == b"ftyp" && {
        let n = (u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize).clamp(12, b.len().min(256));
        b[8..n].chunks_exact(4).any(|c| matches!(c, b"heic" | b"heix" | b"mif1" | b"heim" | b"heis" | b"msf1"))
    }
}
/// Child boxes of `b[at..end]` as (type, body start, body end).
fn boxes(b: &[u8], mut at: usize, end: usize) -> Vec<([u8; 4], usize, usize)> {
    let mut v = vec![];
    while at + 8 <= end {
        let mut n = u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let ty: [u8; 4] = b[at + 4..at + 8].try_into().unwrap();
        let mut h = 8;
        if n == 1 && at + 16 <= end {
            n = u64::from_be_bytes(b[at + 8..at + 16].try_into().unwrap()) as usize;
            h = 16
        } else if n == 0 {
            n = end - at
        }
        if n < h || n > end - at {
            break;
        }
        v.push((ty, at + h, at + n));
        at += n
    }
    v
}
/// (offset of the primary item id, whether it is 32-bit, ids of the full pictures in the file)
fn pictures(b: &[u8]) -> Option<(usize, bool, Vec<u32>)> {
    let m = boxes(b, 0, b.len()).into_iter().find(|x| &x.0 == b"meta")?;
    let kids = boxes(b, m.1 + 4, m.2);
    let p = kids.iter().find(|x| &x.0 == b"pitm")?;
    let wide = *b.get(p.1)? != 0;
    let inf = kids.iter().find(|x| &x.0 == b"iinf")?;
    let skip = if *b.get(inf.1)? == 0 { 6 } else { 8 };
    let (mut grids, mut plain) = (vec![], vec![]);
    for (t, s, e) in boxes(b, inf.1 + skip, inf.2) {
        if &t != b"infe" || e < s + 12 {
            continue;
        }
        let (ver, hidden) = (b[s], b[s + 3] & 1 != 0);
        let (id, ty) = match ver {
            2 => (u16::from_be_bytes([b[s + 4], b[s + 5]]) as u32, s + 8),
            3 if e >= s + 14 => (u32::from_be_bytes(b[s + 4..s + 8].try_into().unwrap()), s + 10),
            _ => continue,
        };
        match &b[ty..ty + 4] {
            b"grid" if !hidden => grids.push(id),
            b"hvc1" if !hidden => plain.push(id),
            _ => {}
        }
    }
    Some((p.1 + 4, wide, if grids.is_empty() { plain } else { grids }))
}
fn decode(b: &[u8]) -> Option<Pixmap> {
    let i = heic_decoder::decode(b).ok()?;
    let rgb = i.to_rgb8().ok()?;
    let d: Vec<u8> = rgb.data.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    from_rgba(rgb.width as u32, rgb.height as u32, &d)
}
fn mean(p: &Pixmap) -> f32 {
    let d = p.data();
    let st = (d.len() / 4 / 4000).max(1) * 4;
    let v: Vec<f32> = d.chunks_exact(4).step_by(st / 4).map(|c| c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11).collect();
    v.iter().sum::<f32>() / v.len().max(1) as f32
}
/// How many full pictures are in the file.
pub fn count(b: &[u8]) -> usize {
    pictures(b).map_or(1, |p| p.2.len())
}
/// Decodes the picture. Dynamic wallpapers hold several; `dark` picks the darkest of them.
pub fn load(b: &[u8], dark: bool) -> Option<Pixmap> {
    let main = decode(b);
    if !dark {
        return main;
    }
    let Some((at, wide, ids)) = pictures(b) else { return main };
    if ids.len() < 2 {
        return main;
    }
    let mut best = main.map(|p| (mean(&p), p));
    let mut c = b.to_vec();
    // sample at most eight evenly spaced frames; these files can hold dozens of 6K pictures
    let st = ids.len().div_ceil(8);
    for id in ids.iter().step_by(st).chain(ids.last()) {
        if wide {
            c.get_mut(at..at + 4)?.copy_from_slice(&id.to_be_bytes())
        } else {
            c.get_mut(at..at + 2)?.copy_from_slice(&(*id as u16).to_be_bytes())
        }
        if let Some(p) = decode(&c) {
            let m = mean(&p);
            if best.as_ref().map_or(true, |x| m < x.0) {
                best = Some((m, p))
            }
        }
    }
    best.map(|x| x.1)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn day_and_night_frames() {
        let b = include_bytes!("../tests/dynamic.heic");
        assert!(is_heic(b));
        let (day, night) = (load(b, false).unwrap(), load(b, true).unwrap());
        assert_eq!((day.width(), day.height()), (128, 80));
        assert!(mean(&day) > 180. && mean(&night) < 60., "{} {}", mean(&day), mean(&night));
    }
    #[test]
    fn junk_is_refused() {
        assert!(!is_heic(b"\x89PNG\r\n\x1a\n0000"));
        assert!(load(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic", true).is_none());
    }
}
