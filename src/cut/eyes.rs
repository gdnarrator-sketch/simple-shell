//! What the helper sees and hears: how loud it is along the way, where it is quiet, where the beat is, where one
//! picture ends and another begins, and what a picture needs. All of it is worked out on this PC.
use super::*;
use crate::gfx::Pixmap;

/// How loud a file is, fifty times a second, from 0 to 255.
pub const PEAKS: usize = 50;
pub fn peaks(m: &Media, src: &mut dyn Source, go: &dyn Fn(&[u8]) -> bool) -> Vec<u8> {
    let mut v = vec![];
    for s in 0..m.secs.ceil().min(6. * 3600.) as u32 {
        let k = RATE as usize / PEAKS;
        match src.second(m, s) {
            Some(b) => { for i in 0..PEAKS { let q = b.get(i * k..).unwrap_or(&[]); v.push(q.iter().take(k).step_by(3).map(|x| x[0].abs().max(x[1].abs())).fold(0f32, f32::max).clamp(0., 1.).mul_add(255., 0.) as u8) } }
            None => v.extend([0; PEAKS]),
        }
        if s % 4 == 3 && !go(&v) { return v }
    }
    v
}
/// Where nothing is heard for at least `least` seconds, leaving a little before and after.
pub fn quiet(p: &[u8], least: f64) -> Vec<(f64, f64)> {
    if p.is_empty() { return vec![] }
    // measured against how loud this recording is when somebody speaks
    let mut s = p.to_vec();
    s.sort_unstable();
    let (low, high) = (s[s.len() / 10] as f32, s[s.len() * 9 / 10] as f32);
    let edge = (low + (high - low) * 0.16).max(3.);
    let mut o = vec![];
    let mut a = None;
    for (i, v) in p.iter().chain([&255]).enumerate() {
        if (*v as f32) < edge && i < p.len() { a = a.or(Some(i)) } else if let Some(b) = a.take() {
            let (x, y) = (b as f64 / PEAKS as f64 + if b == 0 { 0. } else { 0.12 }, i as f64 / PEAKS as f64 - if i >= p.len() { 0. } else { 0.10 });
            if y - x >= least { o.push((x, y)) }
        }
    }
    o
}
/// The beats of a piece of music, in seconds, and how many there are in a minute.
pub fn beats(m: &Media, src: &mut dyn Source) -> (Vec<f64>, f32) {
    // how much more energy there is than a moment ago, a hundred times a second
    let hop = RATE as usize / 100;
    let mut e = vec![];
    let mut low = 0f32;
    for s in 0..(m.secs.ceil() as u32).min(900) {
        let Some(b) = src.second(m, s) else { break };
        for c in b.chunks(hop) { let (mut a, mut z) = (0f32, 0f32); for x in c { let v = (x[0] + x[1]) * 0.5; low += (v - low) * 0.025; a += low * low; z += v * v } e.push((a * 6. + z).sqrt() / hop as f32 * 20.) }
    }
    if e.len() < 300 { return (vec![], 0.) }
    let on: Vec<f32> = (0..e.len()).map(|i| if i < 2 { 0. } else { (e[i] - (e[i - 1] + e[i - 2]) * 0.5).max(0.) }).collect();
    let mean = on.iter().sum::<f32>() / on.len() as f32;
    let on: Vec<f32> = on.iter().map(|v| (v - mean).max(0.)).collect();
    // which distance fits best, with a liking for what people tap to
    let score = |lag: f32| -> f32 { let mut s = 0.; for i in 0..on.len() - lag as usize - 2 { let x = i as f32 + lag; let (k, f) = (x as usize, x.fract()); s += on[i] * (on[k] * (1. - f) + on[k + 1] * f) } let bpm = 6000. / lag; s * (-((bpm / 118.).log2() * 1.1).powi(2)).exp() };
    let mut best = (0f32, 50f32);
    let mut l = 30.;
    while l <= 100. { let s = score(l) + 0.5 * if l * 2. < on.len() as f32 / 2. { score(l * 2.) } else { 0. }; if s > best.0 { best = (s, l) } l += 0.5 }
    if best.0 <= 0. { return (vec![], 0.) }
    let mut l = best.1 - 0.5;
    let mut fine = best;
    while l <= best.1 + 0.5 { let s: f32 = [1., 2., 4.].iter().filter(|k| l * **k < on.len() as f32 / 2.).map(|k| score(l * k)).sum(); if s > fine.0 { fine = (s, l) } l += 0.02 }
    let lag = fine.1;
    // where they fall
    let at = |o: f32| { let mut s = 0.; let mut x = o; while (x as usize) < on.len() { let i = x as usize; s += on[i].max(on[(i + 1).min(on.len() - 1)] * 0.9); x += lag } s };
    let o = (0..lag as usize).map(|o| o as f32).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap_or(0.);
    let mut v = vec![];
    let mut x = o;
    while (x as usize) < on.len() {
        // each one goes to the strongest place nearby, so that it follows a drummer who isn't a machine
        let i = x as usize;
        let far = if v.len() < 8 { 9 } else { 5 };
        let k = (i.saturating_sub(far)..(i + far + 1).min(on.len())).max_by(|a, b| on[*a].total_cmp(&on[*b])).unwrap_or(i);
        let sure = on[k] > mean * 2.;
        if sure { x += (k as f32 - x) * 0.6 }
        v.push(if sure { k as f64 } else { x as f64 } / 100.);
        x += lag
    }
    (v, 6000. / lag)
}
fn small(p: &Pixmap) -> ([f32; 48], f32) {
    // twelve parts of the picture with the mean of each color, and how bright it is
    let (w, h) = (p.width() as usize, p.height() as usize);
    let mut s = [0f32; 48];
    let mut n = [0f32; 16];
    for y in (0..h).step_by((h / 36).max(1)) { for x in (0..w).step_by((w / 64).max(1)) { let i = y * 4 / h * 4 + x * 4 / w; let c = &p.data()[(y * w + x) * 4..]; for j in 0..3 { s[i * 3 + j] += c[j] as f32 } n[i] += 1. } }
    for i in 0..16 { for j in 0..3 { s[i * 3 + j] /= n[i].max(1.) * 255. } }
    (s, s.iter().sum::<f32>() / 48.)
}
/// Where the picture changes all at once, between two places of a file.
pub fn scenes(m: &Media, a: f64, b: f64, src: &mut dyn Source, stop: &dyn Fn() -> bool) -> Vec<f64> {
    let step = 0.2;
    let mut o = vec![];
    let mut last: Option<[f32; 48]> = None;
    let mut calm = 0.02f32;
    let far = |a: &[f32; 48], b: &[f32; 48]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / 48.;
    let mut t = a;
    while t < b && !stop() {
        let Some(p) = src.picture(m, t, 90) else { break };
        let s = small(&p).0;
        if let Some(l) = &last {
            let d = far(l, &s);
            if d > 0.085 && d > calm * 3.2 {
                // exactly which picture it is
                let (mut x, mut y, first) = (t - step, t, *l);
                while y - x > 0.6 / m.fps.max(10.) as f64 { let k = (x + y) / 2.; match src.picture(m, k, 90) { Some(q) => { let q = small(&q).0; if far(&first, &q) > far(&q, &s) { y = k } else { x = k } } None => break } }
                o.push(y)
            } else { calm = calm * 0.8 + d * 0.2 }
        }
        last = Some(s);
        t += step
    }
    o
}
/// The color a picture needs to look balanced.
pub fn heal(p: &Pixmap) -> Grade {
    let mut n = [[0u32; 256]; 4];
    let mut c = 0u32;
    for q in p.data().chunks_exact(4 * 5) { for j in 0..3 { n[j][q[j] as usize] += 1 } n[3][(q[0] as f32 * 0.2126 + q[1] as f32 * 0.7152 + q[2] as f32 * 0.0722) as usize] += 1; c += 1 }
    let at = |h: &[u32; 256], f: f32| { let mut s = 0; for (i, v) in h.iter().enumerate() { s += v; if s as f32 >= c as f32 * f { return i as f32 / 255. } } 1. };
    let (lo, mid, hi) = (at(&n[3], 0.02), at(&n[3], 0.5), at(&n[3], 0.98));
    let mean = |h: &[u32; 256]| h.iter().enumerate().map(|(i, v)| i as f32 * *v as f32).sum::<f32>() / c.max(1) as f32 / 255.;
    let (r, g, b) = (mean(&n[0]), mean(&n[1]), mean(&n[2]));
    let gray = ((r + g + b) / 3.).max(0.02);
    let sat = { let l = [r, g, b]; (l.iter().fold(0f32, |a, x| a.max(*x)) - l.iter().fold(1f32, |a, x| a.min(*x))) / gray };
    // only part of the way: an evening is meant to be warm
    Grade { light: ((0.44f32.max(mid * 0.7 + 0.13) / mid.max(0.04)).log2() * 0.42).clamp(-0.35, 0.55), contrast: ((0.86 - (hi - lo)) * 0.55).clamp(-0.1, 0.35), bright: if hi > 0.985 { -0.15 } else { 0. }, dark: if lo < 0.01 && mid < 0.2 { 0.12 } else { 0. }, warm: ((b - r) / gray * 0.55).clamp(-0.3, 0.3), tint: ((g - (r + b) / 2.) / gray * 0.6).clamp(-0.2, 0.2), alive: 0.12, rich: if sat < 0.06 { 0.05 } else { 0. }, ..Default::default() }
}
