//! What lies under the Dock, put together from the wallpaper and the windows there, so that glass
//! bends all of it. The part that knows Windows is in `win/beneath.rs`.
use crate::gfx::{Backdrop, Pixmap};

/// A piece of the wallpaper, `w` by `h` pixels from the screen's pixel (`x`, `y`).
pub fn ground(wall: &Backdrop, x: i32, y: i32, w: u32, h: u32) -> Option<Pixmap> {
    let mut o = Pixmap::new(w, h)?;
    for (j, row) in o.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
        for (i, p) in row.chunks_exact_mut(4).enumerate() {
            let c = wall.clear((x + i as i32) as f32 + 0.5, (y + j as i32) as f32 + 0.5);
            p.copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255])
        }
    }
    Some(o)
}
/// Lays `top`, whose first pixel is at (`dx`, `dy`), over `o`. Colors are premultiplied; `bgr` says
/// that they come the way Windows orders them, `solid` that there is no transparency to heed.
pub fn lay(o: &mut Pixmap, top: &[u8], tw: usize, dx: i32, dy: i32, bgr: bool, solid: bool) {
    if tw == 0 { return }
    let (w, h) = (o.width() as i32, o.height() as i32);
    let th = (top.len() / 4 / tw) as i32;
    let (x0, x1) = (dx.max(0), (dx + tw as i32).min(w));
    if x0 >= x1 { return }
    let d = o.data_mut();
    for y in dy.max(0)..(dy + th).min(h) {
        let a = ((y - dy) as usize * tw + (x0 - dx) as usize) * 4;
        let b = (y as usize * w as usize + x0 as usize) * 4;
        let n = (x1 - x0) as usize * 4;
        for (s, p) in top[a..a + n].chunks_exact(4).zip(d[b..b + n].chunks_exact_mut(4)) {
            let s = if bgr { [s[2], s[1], s[0], s[3]] } else { [s[0], s[1], s[2], s[3]] };
            if solid || s[3] == 255 {
                p.copy_from_slice(&[s[0], s[1], s[2], 255])
            } else if s[3] > 0 {
                let k = 255 - s[3] as u32;
                for c in 0..3 { p[c] = (s[c] as u32 + (p[c] as u32 * k + 127) / 255).min(255) as u8 }
            }
        }
    }
}
/// Tells two pictures apart without keeping the first.
pub fn print(p: &Pixmap) -> u64 {
    p.data().chunks_exact(8).fold(0xcbf29ce484222325u64, |h, c| (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3).rotate_left(23))
}
/// How long to rest, in milliseconds, after a picture that took `cost`. Something that moves is
/// followed closely; something that lies still is looked at now and then, and a slow PC less often.
pub fn rest(cost: f32, moving: bool, thrifty: bool) -> u64 {
    let t = if moving { cost.clamp(8., 60.) } else { (cost * 10.).clamp(120., 900.) };
    (t * if thrifty { 2.5 } else { 1. }) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_lie_over_the_wallpaper() {
        let mut a = Pixmap::new(6, 4).unwrap();
        a.data_mut().chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[10, 20, 30, 255]));
        let was = print(&a);
        // two by two, blue first, hanging over the right and the lower edge
        lay(&mut a, &[200, 100, 50, 255].repeat(4), 2, 5, 3, true, false);
        let at = |p: &Pixmap, x: usize, y: usize| { let i = (y * 6 + x) * 4; p.data()[i..i + 4].to_vec() };
        assert_eq!(at(&a, 5, 3), [50, 100, 200, 255]);
        assert_eq!(at(&a, 4, 3), [10, 20, 30, 255]);
        assert_ne!(print(&a), was);
        // half see-through, and one that starts outside
        lay(&mut a, &[100, 0, 0, 128].repeat(4), 2, -1, -1, false, false);
        assert_eq!(at(&a, 0, 0), [105, 10, 15, 255]);
        // black without an alpha, as other apps' windows come
        lay(&mut a, &[0, 0, 0, 0], 1, 2, 2, true, true);
        assert_eq!(at(&a, 2, 2), [0, 0, 0, 255]);
        lay(&mut a, &[1, 1, 1, 255], 1, 40, 0, true, true);
        assert!(rest(5., true, false) < 20 && rest(5., false, false) >= 120 && rest(400., false, true) < 3000);
    }
}
