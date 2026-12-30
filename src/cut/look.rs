//! Color and effects, on the pixels of one picture. Pictures come premultiplied, as everywhere here.
use super::{Fx, Grade};
use crate::gfx::Pixmap;

/// The ready-made looks: name, and what they do.
pub fn looks() -> [(&'static str, Grade); 12] {
    let g = Grade::default();
    let w = |a: f32, r: f32| [a.cos() * r, a.sin() * r, 0.];
    [
        ("As Filmed", g),
        ("Golden Hour", Grade { light: 0.1, warm: 0.42, rich: 0.12, bright: -0.1, wheels: [w(3.9, 0.05), [0.; 3], w(0.9, 0.12)], ..g }),
        ("Night Drive", Grade { light: -0.18, contrast: 0.22, warm: -0.3, rich: 0.15, wheels: [w(4., 0.18), w(4.4, 0.05), w(0.7, 0.12)], ..g }),
        ("Teal & Amber", Grade { contrast: 0.16, rich: 0.1, wheels: [w(3.5, 0.18), [0.; 3], w(0.75, 0.18)], ..g }),
        ("Silver", Grade { rich: -1., contrast: 0.2, dark: -0.08, ..g }),
        ("Faded", Grade { contrast: -0.24, rich: -0.25, dark: 0.35, bright: -0.12, warm: 0.08, ..g }),
        ("Candy", Grade { rich: 0.45, light: 0.12, tint: 0.14, alive: 0.3, ..g }),
        ("Forest", Grade { tint: -0.24, rich: 0.08, contrast: 0.1, warm: 0.05, wheels: [w(2.6, 0.1), [0.; 3], [0.; 3]], ..g }),
        ("Winter", Grade { warm: -0.42, light: 0.14, rich: -0.18, bright: 0.1, ..g }),
        ("Old Film", Grade { rich: -0.45, warm: 0.4, contrast: 0.1, dark: 0.18, tint: 0.05, ..g }),
        ("Drama", Grade { contrast: 0.45, rich: -0.18, bright: -0.2, dark: -0.14, alive: 0.2, ..g }),
        ("Neon", Grade { contrast: 0.2, rich: 0.55, tint: 0.24, warm: -0.18, wheels: [w(4.6, 0.2), [0.; 3], w(5.6, 0.1)], ..g }),
    ]
}
/// Where a wheel leans to, as how much red, green and blue get.
fn lean(w: [f32; 3]) -> [f32; 3] { let f = |a: f32| (w[0] * a.cos() + w[1] * a.sin()) * 0.6 + w[2]; [f(0.), f(2.0944), f(4.18879)] }
impl Grade {
    pub fn plain(&self) -> bool { let g = Grade { much: self.much, ..Default::default() }; *self == g || self.look > 0 && self.much == 0. && Grade { look: 0, ..*self } == g }
}
/// The part that every channel goes through alone.
fn table(g: &Grade) -> [[f32; 256]; 3] {
    let (lo, mi, hi) = (lean(g.wheels[0]), lean(g.wheels[1]), lean(g.wheels[2]));
    let (gain, k) = (2f32.powf(g.light * 2.), 1. + g.contrast.max(-0.95) * if g.contrast > 0. { 1.2 } else { 0.8 });
    let bal = [1. + g.warm * 0.28 + g.tint * 0.08, 1. - g.tint * 0.16, 1. - g.warm * 0.30 + g.tint * 0.08];
    std::array::from_fn(|c| std::array::from_fn(|i| {
        // light is counted as light, not as numbers in a file
        let mut v = ((i as f32 / 255.).powf(2.2) * gain * bal[c]).powf(1. / 2.2);
        v = (v - 0.46) * k + 0.46;
        let (d, b) = ((1. - v).clamp(0., 1.).powi(3), v.clamp(0., 1.).powi(3));
        v += d * g.dark * 0.35 + b * g.bright * 0.35;
        v += d * lo[c] * 0.55 + b * hi[c] * 0.55 + (1. - (2. * v - 1.).abs().min(1.)) * mi[c] * 0.40;
        // the lights roll off softly
        if v > 0.9 { v = 0.9 + 0.1 * (1. - (-(v - 0.9) * 10.).exp()) }
        v.clamp(0., 1.)
    }))
}
/// Runs over the rows on several threads.
pub fn rows(p: &mut [u8], w: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let h = p.len() / (w * 4).max(1);
    let n = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 12).min(h.div_ceil(48).max(1));
    let k = h.div_ceil(n).max(1);
    if n == 1 { for (y, r) in p.chunks_exact_mut(w * 4).enumerate() { f(y, r) } return }
    std::thread::scope(|s| for (i, c) in p.chunks_mut(k * w * 4).enumerate() { let f = &f; s.spawn(move || for (y, r) in c.chunks_exact_mut(w * 4).enumerate() { f(i * k + y, r) }); })
}
fn one(p: &mut Pixmap, g: &Grade, much: f32) {
    let t = table(g);
    let (sat, alive) = (1. + if g.rich > 0. { g.rich * 1.2 } else { g.rich }, g.alive);
    let w = p.width() as usize;
    rows(p.data_mut(), w, |_, r| for c in r.chunks_exact_mut(4) {
        let a = c[3];
        if a == 0 { continue }
        let un = |v: u8| if a == 255 { v as usize } else { (v as usize * 255 / a as usize).min(255) };
        let was = [un(c[0]), un(c[1]), un(c[2])];
        let mut v = [t[0][was[0]], t[1][was[1]], t[2][was[2]]];
        let l = v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
        let k = if alive != 0. { let (hi, lo) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2])); sat * (1. + alive * (1. - (hi - lo)).max(0.)) } else { sat };
        for i in 0..3 {
            let x = l + (v[i] - l) * k;
            v[i] = if much < 1. { let o = was[i] as f32 / 255.; o + (x - o) * much } else { x };
            c[i] = (v[i].clamp(0., 1.) * a as f32 + 0.5) as u8
        }
    })
}
pub fn grade(p: &mut Pixmap, g: &Grade) {
    if g.plain() { return }
    if g.look > 0 && g.much > 0. { let l = looks(); one(p, &l[g.look as usize % l.len()].1, g.much) }
    let own = Grade { look: 0, much: 1., ..*g };
    if own != Grade::default() { one(p, &own, 1.) }
}
/// A soft picture: three passes of a box, which come close to a bell.
pub fn blur(p: &mut Pixmap, r: f32) {
    let r = r.min(200.);
    if r < 0.4 { return }
    let (w, h) = (p.width() as usize, p.height() as usize);
    let k = ((r * 1.0).round() as usize).max(1);
    let mut a = p.data().to_vec();
    pass(&mut a, w, k);
    let mut b = turned(&a, w, h);
    pass(&mut b, h, k);
    p.data_mut().copy_from_slice(&turned(&b, h, w))
}
/// Two boxes along every row.
fn pass(a: &mut [u8], w: usize, k: usize) {
    let (n, last) = (2 * k as u32 + 1, w - 1);
    let m = ((1u64 << 24) / n as u64) as u64;
    rows(a, w, |_, r| {
        let mut o = r.to_vec();
        for _ in 0..2 {
            let mut s = [0u32; 4];
            for i in 0..=2 * k { let q = i.saturating_sub(k).min(last) * 4; for j in 0..4 { s[j] += r[q + j] as u32 } }
            for x in 0..w {
                for j in 0..4 { o[x * 4 + j] = ((s[j] as u64 * m + (1 << 23)) >> 24).min(255) as u8 }
                let (i, u) = ((x + k + 1).min(last) * 4, x.saturating_sub(k) * 4);
                for j in 0..4 { s[j] = s[j] + r[i + j] as u32 - r[u + j] as u32 }
            }
            r.copy_from_slice(&o)
        }
    })
}
fn turned(a: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut b = vec![0u8; a.len()];
    rows(&mut b, h, |x, o| for (y, c) in o.chunks_exact_mut(4).enumerate() { c.copy_from_slice(&a[(y * w + x) * 4..][..4]) });
    b
}
fn noise(x: u32, y: u32, t: u32) -> f32 { let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ t.wrapping_mul(2_246_822_519); h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177); ((h ^ (h >> 16)) & 0xffff) as f32 / 65535. - 0.5 }
/// The hue, from 0 to 1, and how much color there is.
pub fn hue(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    if d < 1e-5 { return (0., 0., hi) }
    let h = if hi == r { ((g - b) / d).rem_euclid(6.) } else if hi == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
    (h / 6., d / hi, hi)
}
/// One effect at `t` seconds. `k` is how large the picture is against a height of 1080.
pub fn effect(p: &mut Pixmap, f: &Fx, t: f64) {
    if !f.on { return }
    let (w, h) = (p.width() as usize, p.height() as usize);
    let k = h as f32 / 1080.;
    let v = f.v;
    match f.kind {
        0 => blur(p, v[0] * v[0] * 90. * k),
        1 => { let mut b = p.clone(); blur(&mut b, 1.6 * k.max(0.4)); let b = b.data().to_vec(); let m = v[0] * 2.4; rows(p.data_mut(), w, |y, r| for (c, s) in r.chunks_exact_mut(4).zip(b[y * w * 4..].chunks_exact(4)) { for i in 0..3 { c[i] = (c[i] as f32 + (c[i] as f32 - s[i] as f32) * m).clamp(0., c[3] as f32) as u8 } }) }
        2 => rows(p.data_mut(), w, |y, r| for (x, c) in r.chunks_exact_mut(4).enumerate() { let (dx, dy) = ((x as f32 / w as f32 - 0.5) * 2., (y as f32 / h as f32 - 0.5) * 2.); let d = (dx * dx + dy * dy).sqrt() / 1.414; let s = v[1] * 0.9; let e = ((d - s) / (1.05 - s)).clamp(0., 1.); let m = 1. - e * e * (3. - 2. * e) * v[0]; for i in 0..3 { c[i] = (c[i] as f32 * m) as u8 } }),
        3 => { let n = (t * 24.) as u32; let z = (1.4 * k).max(1.); rows(p.data_mut(), w, |y, r| for (x, c) in r.chunks_exact_mut(4).enumerate() { let g = noise((x as f32 / z) as u32, (y as f32 / z) as u32, n) * v[0] * 74.; for i in 0..3 { c[i] = (c[i] as f32 + g).clamp(0., c[3] as f32) as u8 } }) }
        4 => {
            let mut b = p.clone();
            let from = v[1] * 255.;
            rows(b.data_mut(), w, |_, r| for c in r.chunks_exact_mut(4) { let l = c[0] as f32 * 0.21 + c[1] as f32 * 0.72 + c[2] as f32 * 0.07; let m = ((l - from) / (255. - from).max(1.)).clamp(0., 1.); for i in 0..3 { c[i] = (c[i] as f32 * m) as u8 } });
            blur(&mut b, 26. * k);
            let b = b.data().to_vec();
            rows(p.data_mut(), w, |y, r| for (c, s) in r.chunks_exact_mut(4).zip(b[y * w * 4..].chunks_exact(4)) { for i in 0..3 { let (a, g) = (c[i] as f32 / 255., s[i] as f32 / 255. * v[0] * 1.8); c[i] = ((1. - (1. - a) * (1. - g.min(1.))) * 255.).min(c[3] as f32) as u8 } })
        }
        5 => rows(p.data_mut(), w, |_, r| for c in r.chunks_exact_mut(4) {
            let (a, g, b) = (c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255.);
            let (hu, sa, va) = hue(a, g, b);
            let d = { let d = (hu - v[2]).abs(); d.min(1. - d) } * 2.;
            // how sure it is that this is the screen: the hue is near, and there is color at all
            let far = (d / (0.06 + v[0] * 0.6)).max((0.22 - sa) * 5.).max((0.10 - va) * 9.);
            let keep = ((far - 1.) / (0.05 + v[1] * 1.2) + 0.5).clamp(0., 1.);
            if keep < 1. { for x in c.iter_mut() { *x = (*x as f32 * keep) as u8 } }
            // the screen's light on what stands before it
            if (v[2] - 0.333).abs() < 0.12 && keep > 0. { c[1] = c[1].min(c[0].max(c[2])) } else if (v[2] - 0.62).abs() < 0.12 && keep > 0. { c[2] = c[2].min(c[0].max(c[1])) }
        }),
        6 => { let n = ((v[0] * v[0] * 120. * k) as usize).max(2); let s = p.data().to_vec(); rows(p.data_mut(), w, |y, r| { let sy = (y / n * n + n / 2).min(h - 1); for (x, c) in r.chunks_exact_mut(4).enumerate() { let sx = (x / n * n + n / 2).min(w - 1); c.copy_from_slice(&s[(sy * w + sx) * 4..][..4]) } }) }
        7 => { let m = (v[0].clamp(0.05, 0.95) * w as f32) as usize; rows(p.data_mut(), w, |_, r| for x in m..w { let s = (2 * m).saturating_sub(x + 1) * 4; let q: [u8; 4] = r[s..s + 4].try_into().unwrap(); r[x * 4..x * 4 + 4].copy_from_slice(&q) }) }
        8 => { let q = t as f32 * (2. + v[1] * 16.); let s = |n: f32| ((q * 1.7 + n).sin() + (q * 2.9 + n * 2.3).sin() * 0.6 + (q * 5.3 + n * 1.1).sin() * 0.3) / 1.9; let m = v[0] * 60. * k; let o = p.clone(); p.fill(tiny_skia::Color::TRANSPARENT); let z = 1. + v[0] * 0.13; let tr = tiny_skia::Transform::from_translate(-(w as f32) / 2., -(h as f32) / 2.).post_scale(z, z).post_translate(w as f32 / 2. + s(0.) * m, h as f32 / 2. + s(4.) * m); p.draw_pixmap(0, 0, o.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, tr, None); }
        9 => { let d = (v[0] * 40. * k) as i64; if d > 0 { let s = p.data().to_vec(); rows(p.data_mut(), w, |y, r| for x in 0..w { let at = |q: i64, i: usize| s[(y * w + q.clamp(0, w as i64 - 1) as usize) * 4 + i]; let a = r[x * 4 + 3]; r[x * 4] = at(x as i64 - d, 0).min(a); r[x * 4 + 2] = at(x as i64 + d, 2).min(a) }) } }
        10 => {
            effect(p, &Fx { kind: 9, on: true, v: [v[0] * 0.28, 0., 0.] }, t);
            let n = (t * 24.) as u32;
            let s = p.data().to_vec();
            let roll = ((t * 0.31).fract() * 1.3 - 0.15) as f32;
            rows(p.data_mut(), w, |y, r| {
                let f = y as f32 / h as f32;
                let e = (1. - ((f - roll) * 9.).abs()).max(0.);
                let d = ((noise(0, (y as f32 / (3. * k).max(1.)) as u32, n) * 5. + e * 42. * (f * 90. + t as f32 * 20.).sin()) * v[0] * k) as i64;
                let l = if (y as f32 / (3. * k).max(1.)) as u32 % 2 == 0 { 1. - 0.24 * v[0] } else { 1. };
                for (x, c) in r.chunks_exact_mut(4).enumerate() { let q = (y * w + (x as i64 + d).clamp(0, w as i64 - 1) as usize) * 4; let g = noise(x as u32 / 2, y as u32 / 2, n) * 46. * v[0]; for i in 0..3 { c[i] = (s[q + i] as f32 * l + g).clamp(0., c[3] as f32) as u8 } }
            })
        }
        11 => {
            // a bar of glass that stands before the picture, and bends what is behind it at its rims
            let (half, mid) = (v[1].max(0.05) * w as f32 / 2., v[2] * w as f32);
            let s = p.data().to_vec();
            let rim = (half * 0.55).max(4.);
            rows(p.data_mut(), w, |y, r| for x in 0..w {
                let d = x as f32 - mid;
                let e = half - d.abs();
                if e < 0. { continue }
                let u = (1. - e / rim).clamp(0., 1.);
                let z = 1. - (1. - u * u).max(0.).sqrt();
                let q = x as f32 - d.signum() * z * v[0] * rim * 1.6;
                let a = r[x * 4 + 3];
                for i in 0..3 {
                    let q = (q + (i as f32 - 1.) * z * v[0] * 9. * k).clamp(0., w as f32 - 1.001);
                    let (n, f) = (q as usize, q.fract());
                    let g = |n: usize| s[(y * w + n) * 4 + i] as f32;
                    let edge = if e < 1.6 * k.max(0.6) { 70. } else { 6. + 10. * u };
                    r[x * 4 + i] = (g(n) * (1. - f) + g(n + 1) * f + edge).min(a as f32) as u8
                }
            })
        }
        _ => {}
    }
}
