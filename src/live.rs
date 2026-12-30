//! Moving wallpapers. The graphics card draws them; the processor can draw the same picture for
//! previews and for the glass above them.
use crate::gfx::Pixmap;

pub const ALL: [(&str, &str); 9] = [("Northern Lights", "Curtains of light over a still night"), ("Tides", "Slow waves under a low sun"), ("Embers", "Sparks rising in the dark"), ("Drift", "Soft colors folding into each other"), ("Rain on Glass", "City lights through a wet window"), ("Event Horizon", "Light falling around a black hole"), ("Deep Space", "A nebula far away, and the odd shooting star"), ("Night Bloom", "A flower that breathes in the dark"), ("Liquid Color", "Paint that never stops flowing")];
/// The ones that are mostly black, where an OLED screen switches its pixels off.
pub const OLED: [usize; 3] = [5, 6, 7];
pub fn index(name: &str) -> Option<usize> {
    ALL.iter().position(|a| a.0 == name)
}
type V = [f32; 3];
fn mix(a: V, b: V, t: f32) -> V {
    let t = t.clamp(0., 1.);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn add(a: V, b: V, k: f32) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn fract(v: f32) -> f32 {
    v - v.floor()
}
fn hash(x: f32, y: f32) -> f32 {
    let mut p = [fract(x * 0.1031), fract(y * 0.1031), fract(x * 0.1031)];
    let d = p[0] * (p[1] + 33.33) + p[1] * (p[2] + 33.33) + p[2] * (p[0] + 33.33);
    p = [p[0] + d, p[1] + d, p[2] + d];
    fract((p[0] + p[1]) * p[2])
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
    let a = hash(i, j) + (hash(i + 1., j) - hash(i, j)) * u;
    let b = hash(i, j + 1.) + (hash(i + 1., j + 1.) - hash(i, j + 1.)) * u;
    a + (b - a) * v
}
/// One pixel. `x` runs 0..aspect, `y` 0..1 downwards, `px` is a pixel's size.
fn shade(n: usize, x: f32, y: f32, px: f32, asp: f32, t: f32) -> V {
    match n {
        0 => {
            let mut c = mix([0.012, 0.022, 0.065], [0.035, 0.085, 0.13], y);
            let (gx, gy) = ((x * 90.).floor(), (y * 90.).floor());
            let s = hash(gx, gy);
            if s > 0.965 {
                let (dx, dy) = (fract(x * 90.) - 0.5, fract(y * 90.) - 0.5);
                c = add(c, [0.8, 0.9, 1.], (-(dx * dx + dy * dy) * 60.).exp() * (0.35 + 0.35 * (t * 1.3 + s * 900.).sin()) * (1. - y));
            }
            for i in 0..3 {
                let f = i as f32;
                let base = 0.62 - f * 0.11 + 0.09 * (x * 1.6 + t * 0.11 + f * 2.1).sin() + 0.05 * (x * 3.7 - t * 0.17 + f).sin();
                let d = base - y;
                let ray = 0.55 + 0.45 * noise(x * 9. + f * 7. + t * 0.12, t * 0.10 + f * 3.);
                let v = if d < 0. { (d * 34.).exp() } else { (-d * (3.2 + f)).exp() };
                let col = mix([0.10, 0.95, 0.55], [0.45, 0.25, 0.95], (d * 2.2 + f * 0.18).clamp(0., 1.));
                c = add(c, col, v * ray * (0.40 - f * 0.07));
            }
            let h = 0.90 + 0.030 * (x * 3.1).sin() + 0.016 * (x * 7.7 + 1.).sin();
            mix(c, [0.008, 0.014, 0.030], (y - h) / px / 2. + 0.5)
        }
        1 => {
            let mut c = mix(mix([0.27, 0.34, 0.62], [0.98, 0.62, 0.48], y / 0.52), [1., 0.80, 0.56], ((y - 0.32) / 0.25).clamp(0., 1.));
            let d = ((x - asp * 0.64).powi(2) + (y - 0.47).powi(2)).sqrt();
            c = mix(c, [1., 0.95, 0.82], (0.085 - d) / px / 2. + 0.5);
            c = add(c, [1., 0.62, 0.34], (-d * 4.2).exp() * 0.30);
            for i in 0..6 {
                let f = i as f32;
                let h = 0.545 + f * 0.078 + (0.010 + f * 0.0045) * ((x * (5.2 - f * 0.45) + t * (0.24 + f * 0.07) + f * 1.9).sin() + 0.5 * (x * (9.5 - f) - t * (0.31 + f * 0.05)).sin());
                let e = y - h;
                let near = mix([0.86, 0.47, 0.46], [0.09, 0.12, 0.30], (f + 0.6) / 6.);
                let crest = (-e.max(0.) * 95.).exp() * (0.42 - f * 0.05);
                let track = (-((x - asp * 0.64) / (0.07 + f * 0.05)).powi(2)).exp() * (0.24 - f * 0.032).max(0.) * noise(x * 30., y * 140. - t * 1.2);
                let w = add(mix(near, [1., 0.86, 0.72], crest), [1., 0.74, 0.46], track * 1.6);
                c = mix(c, w, e / px / 2. + 0.5);
            }
            c
        }
        2 => {
            let g = noise(x * 1.7, y * 1.7 - t * 0.05);
            let mut c = mix([0.050, 0.020, 0.032], [0.24, 0.060, 0.028], (y * y * 1.1 * (0.55 + 0.6 * g)).min(1.));
            for l in 0..4 {
                let f = l as f32;
                let k = 5. + f * 3.;
                let (u, v) = (x * k + 0.5 * (t * 0.13 + f).sin(), y * k + t * (0.34 - f * 0.04) + f * 11.3);
                let (i, j) = (u.floor(), v.floor());
                let r = hash(i + f * 17., j);
                if r > 0.58 {
                    let (ox, oy) = (0.5 + 0.3 * (t * 0.6 + r * 60.).sin(), 0.5 + 0.2 * (t * 0.4 + r * 90.).cos());
                    let (dx, dy) = (u - i - ox, v - j - oy);
                    let q = dx * dx + dy * dy;
                    let life = (y * 1.5 - 0.10).clamp(0., 1.) * (0.6 + 0.4 * (t * 2.1 + r * 300.).sin());
                    c = add(c, [1., 0.46, 0.13], ((-q * 950. / (1. + f)).exp() * 1.3 + (-q * 55.).exp() * 0.10) * life);
                }
            }
            c
        }
        3 => {
            let mut c = [0.93, 0.62, 0.55];
            let l = [([0.98, 0.78, 0.45], 0.21, 0.13, 0.0), ([0.47, 0.42, 0.93], 0.17, 0.23, 2.0), ([0.25, 0.72, 0.86], 0.13, 0.19, 4.1), ([0.96, 0.42, 0.62], 0.19, 0.11, 5.3), ([0.36, 0.86, 0.68], 0.11, 0.16, 3.2)];
            for (col, a, b, p) in l {
                let (cx, cy) = (asp * (0.5 + 0.42 * (t * a + p).sin()), 0.5 + 0.40 * (t * b + p * 1.7).cos());
                let w = noise(x * 1.3 + p, y * 1.3 + t * 0.07) * 0.22;
                let d = (((x - cx) / 1.15).powi(2) + (y - cy).powi(2)).sqrt() + w;
                c = mix(c, col, 1. - ((d - 0.05) / 0.72).clamp(0., 1.));
            }
            c
        }
        5 => horizon(x, y, px, asp, t),
        6 => space(x, y, px, asp, t),
        7 => bloom(x, y, asp, t),
        8 => paint(x, y, t),
        _ => {
            // drops bend the lights behind them
            let (mut ox, mut oy, mut wet) = (0., 0., 0.);
            for l in 0..2 {
                let f = l as f32;
                let k = 7. + f * 6.;
                let u = x * k + f * 3.3;
                let i = u.floor();
                let v = y * k * 0.45 + t * (0.10 + 0.09 * hash(i, f)) + hash(i, 7. + f) * 9.;
                let j = v.floor();
                let r = hash(i + f * 31., j);
                if r > 0.42 {
                    let (dx, dy) = ((u - i - 0.5 - 0.22 * (r * 40.).sin()) / 1., (v - j - 0.5) / 0.45);
                    let q = (dx * dx + dy * dy).sqrt();
                    let s = 0.10 + 0.13 * fract(r * 7.);
                    if q < s {
                        let m = 1. - q / s;
                        ox += dx * m.sqrt() * 0.9;
                        oy += dy * m.sqrt() * 0.9;
                        wet = 1f32.min(wet + m * 2.)
                    }
                }
            }
            let (x2, y2) = (x - ox, y - oy);
            let mut c = mix([0.028, 0.040, 0.085], [0.075, 0.070, 0.125], y2);
            let cols: [V; 4] = [[1., 0.62, 0.25], [0.98, 0.30, 0.32], [0.30, 0.66, 1.], [1., 0.86, 0.60]];
            for i in 0..14 {
                let f = i as f32;
                let (h1, h2) = (hash(f, 3.), hash(f, 9.));
                let (cx, cy) = (asp * fract(h1 + t * 0.0025 * (h2 - 0.5)), 0.38 + 0.48 * h2);
                let rr = 0.045 + 0.055 * hash(f, 5.);
                let d = ((x2 - cx).powi(2) + (y2 - cy).powi(2)).sqrt();
                let edge = if wet > 0. { 0.35 } else { 0.55 };
                let v = 1. - ((d - rr * edge) / (rr * (1. - edge) * 1.5)).clamp(0., 1.);
                c = add(c, cols[i % 4], v * v * (0.20 + 0.16 * wet + 0.05 * (t * 0.7 + f * 2.).sin()));
            }
            add(c, [0.55, 0.65, 0.85], wet * 0.035)
        }
    }
}
fn fbm(mut x: f32, mut y: f32, n: usize) -> f32 {
    let (mut v, mut a) = (0., 0.5);
    for _ in 0..n {
        v += a * noise(x, y);
        (x, y) = (1.6 * x + 1.2 * y + 3.1, 1.6 * y - 1.2 * x + 1.7);
        a *= 0.5
    }
    v
}
/// One layer of stars: `k` cells to a screen's height.
fn stars(x: f32, y: f32, k: f32, px: f32, t: f32, s: f32) -> V {
    let (i, j) = ((x * k).floor(), (y * k).floor());
    let h = hash(i + s * 31.7, j + s * 11.3);
    if h < 0.80 {
        return [0.; 3];
    }
    let (ox, oy) = (0.2 + 0.6 * hash(i + 7.7, j + s), 0.2 + 0.6 * hash(i + s, j + 3.1));
    let d = ((x * k - i - ox).powi(2) + (y * k - j - oy).powi(2)).sqrt() / k;
    let m = (h - 0.80) * 5.;
    let size = px * (0.7 + 1.3 * m * m);
    let tw = 0.75 + 0.25 * (t * (0.6 + 2. * m) + h * 700.).sin();
    let v = ((-(d / size).powi(2)).exp() + 0.10 * m * (-d / (size * 4.)).exp() * (1. - d * k / 0.2).max(0.)) * (0.25 + 0.95 * m * m) * tw;
    let c = mix([0.70, 0.82, 1.], [1., 0.86, 0.70], hash(j, i + s));
    [c[0] * v, c[1] * v, c[2] * v]
}
/// Gas on its way around: streaks along the orbit, the inner ones faster. Two takes fade into each other,
/// so it never winds itself up.
fn gas(rr: f32, ang: f32, t: f32) -> f32 {
    let w = 2.4 / rr.max(0.3).powf(1.5);
    let mut v = 0.;
    for k in 0..2 {
        let p = fract(t / 24. + k as f32 * 0.5);
        let a = ang + (p - 0.5) * 24. * w * 0.22;
        let (c, s) = (a.cos(), a.sin());
        let n = 0.55 * noise(rr * 9. + c * 1.6 + k as f32 * 5., s * 1.6 + rr * 2.) + 0.30 * noise(rr * 24. + c * 2.6, s * 2.6 + 9.) + 0.15 * noise(rr * 60. + c * 4., s * 4.);
        v += n * (1. - (2. * p - 1.).abs())
    }
    v
}
/// Hot in the middle, cooling outwards.
fn heat(rr: f32, g: f32) -> V {
    let k = ((rr - 0.9) / 2.3).clamp(0., 1.);
    let c = mix([1., 0.93, 0.82], [1., 0.55, 0.20], k * 2.);
    let c = mix(c, [0.62, 0.13, 0.05], k * 2. - 1.);
    [c[0] * g, c[1] * g, c[2] * g]
}
fn horizon(x: f32, y: f32, px: f32, asp: f32, t: f32) -> V {
    // in units of the shadow, a little tilted
    let (u, v) = ((x - asp * 0.5) / 0.150, (y - 0.47) / 0.150);
    let (sn, cs) = (-0.20f32).sin_cos();
    let (u, v) = (u * cs - v * sn, u * sn + v * cs);
    let r = (u * u + v * v).sqrt();
    let mut c = [0.; 3];
    // the sky, bent around it
    if r > 1. {
        let k = 1. - 1.55 / (r * r);
        let (sx, sy) = (u * k * 0.150, v * k * 0.150);
        let fade = ((r - 1.) * 1.3).min(1.);
        c = add(c, stars(sx + 3. + t * 0.0012, sy + 5., 26., px, t, 1.), fade);
        c = add(c, stars(sx + 7. + t * 0.0007, sy + 2., 60., px, t, 2.), 0.7 * fade)
    }
    let ang = v.atan2(u);
    // light from the far side of the disk, lifted over the top and under the bottom
    let e = (r - 1.02).max(0.);
    let rr = 0.95 + e * 2.1;
    // 0 above the middle, 1 below it, with no seam between
    let near = { let k = (v * 2.5 + 0.5).clamp(0., 1.); k * k * (3. - 2. * k) };
    let up = 1. - 0.58 * near;
    let shape = (e * 26.).min(1.) * (-(e * 1.75).powi(2)).exp();
    let beam = 1. - 0.52 * u / r.max(0.2);
    c = add(c, heat(rr, gas(rr, ang, t)), shape * beam * up * 1.5);
    // the thin ring of light that went all the way around
    c = add(c, [1., 0.86, 0.70], (-((r - 1.035) / 0.022).powi(2)).exp() * 0.85 * beam);
    // the disk itself, nearly from the side: its near half passes in front
    let (qx, qy) = (u, v / 0.105);
    let q = (qx * qx + qy * qy).sqrt();
    let (a, b) = ((q - 1.55) / 0.35, (4.3 - q) / 2.6);
    if a > 0. && b > 0. && (v > 0. || r > 1.) {
        let dens = a.min(1.) * b.min(1.) * b.min(1.);
        let g = gas(q * 0.62, qy.atan2(qx), t);
        let beam = (1. - 0.62 * qx / q.max(0.2)).powf(1.6);
        let o = (dens * (0.55 + g) * 1.3).min(1.) * (0.45 + 0.41 * near);
        c = [c[0] * (1. - o), c[1] * (1. - o), c[2] * (1. - o)];
        c = add(c, heat(0.9 + (q - 1.55) * 0.80, g * g * 1.9 + 0.12), dens * beam * 1.5)
    }
    // a breath of glow
    c = add(c, [1., 0.42, 0.14], (-((r - 1.).max(0.) * 1.15)).exp() * 0.055 * if r > 1. { 1. } else { 0. });
    // bright light keeps its color instead of turning flat white
    c.map(|v| 1. - (-v * 1.35).exp())
}
fn space(x: f32, y: f32, px: f32, asp: f32, t: f32) -> V {
    let (u, v) = (x - asp * 0.5, y - 0.5);
    let (a, b) = (x * 1.5 + t * 0.004, y * 1.5 - t * 0.002);
    let wx = fbm(a + 1.7, b + 9.2, 4);
    let wy = fbm(a + 8.3, b + 2.8, 4);
    let n = fbm(a + 2.4 * wx + t * 0.008, b + 2.4 * wy, 5);
    // a band across the sky, dark lanes in it
    let band = (-((v + u * 0.42 - 0.06 + (wx - 0.5) * 0.5) * 2.5).powi(2)).exp();
    let g = ((n - 0.40) * 2.6).clamp(0., 1.) * band;
    let lane = ((fbm(a * 2.3 + 5., b * 2.3 + wy, 4) - 0.44) * 5.).clamp(0., 1.);
    let hue = ((wy - 0.32) * 2.6 + u * 0.25).clamp(0., 1.);
    let mut c = [0.; 3];
    let col = mix(mix([0.10, 0.30, 0.95], [0.62, 0.20, 0.92], hue * 2.), [1., 0.32, 0.42], hue * 2. - 1.);
    c = add(c, col, g * g * 0.95 * (1. - 0.75 * lane));
    c = add(c, [1., 0.82, 0.74], (g - 0.45).max(0.).powi(2) * 2.2 * (1. - lane));
    c = add(c, [0.05, 0.10, 0.28], band * 0.35 * n);
    let dim = 1. - 0.45 * g;
    c = add(c, stars(x + t * 0.0010, y, 70., px, t, 3.), 0.75 * dim);
    c = add(c, stars(x + t * 0.0020, y + 0.3, 34., px, t, 4.), dim);
    c = add(c, stars(x + t * 0.0034, y + 0.7, 13., px * 1.25, t, 5.), 1.);
    // now and then one falls
    let k = (t / 17.).floor();
    let s = fract(t / 17.) * 17.;
    if s < 1.5 {
        let (h1, h2) = (hash(k, 4.), hash(k, 8.));
        let (dx, dy) = (0.92, 0.39);
        let (hx, hy) = (asp * (0.1 + 0.6 * h1) + dx * s * 0.62, 0.06 + 0.4 * h2 + dy * s * 0.62);
        let along = (hx - x) * dx + (hy - y) * dy;
        let off = ((x - hx) * dy - (y - hy) * dx).abs();
        if along > 0. {
            c = add(c, [0.85, 0.93, 1.], (-(off / (px * 1.4)).powi(2)).exp() * (-along * 9.).exp() * (s * 5.).min(1.) * ((1.5 - s) * 2.).min(1.))
        }
    }
    c
}
fn bloom(x: f32, y: f32, asp: f32, t: f32) -> V {
    let (u, v) = ((x - asp * 0.5) / 0.36, (y - 0.5) / 0.36);
    let r = (u * u + v * v).sqrt();
    let ang = v.atan2(u);
    let mut c = [0.; 3];
    if r > 1.5 {
        return c;
    }
    // from the outer petals to the heart, each ring over the one before
    for l in 0..11 {
        let f = l as f32;
        let n = 15. - (f * 0.75).floor();
        let open = 1. + 0.030 * (t * 0.42 - f * 0.34).sin();
        let size = (1.12 - f * 0.098) * open;
        let a = ang + f * 0.77 + 0.030 * (t * 0.23 + f * 0.6).sin();
        let k = a * n / std::f32::consts::TAU;
        let id = k.floor();
        let m = (k - id - 0.5).abs() * 2.;
        let len = size * (0.93 + 0.07 * hash((id + 4. * n) % n, f));
        // round shoulders and a soft point
        let edge = len * (1. - m.powf(2.6)).max(0.).powf(0.42);
        let d = edge - r;
        if d <= 0. {
            continue;
        }
        let along = r / len;
        let fold = 1. - m;
        let side = (u * 0.80 + 0.5 + 0.10 * (t * 0.11).sin() + 0.06 * (f - 5.) * 0.2).clamp(0., 1.);
        let base = mix([1., 0.10, 0.24], [0.06, 0.40, 1.], side);
        let tip = mix([1., 0.62, 0.66], [0.55, 0.86, 1.], side);
        let vein = 0.86 + 0.14 * (m * 21. + along * 3.).sin();
        let lit = (0.05 + 1.25 * along.powf(2.4)) * (0.34 + 0.66 * fold.powf(0.7)) * vein;
        let rim = (-d * 34.).exp() * along;
        let far = 0.42 + 0.58 * (f / 10.).powf(0.6);
        let p = mix(base, tip, along.powi(6) * 0.55);
        let cover = (d * 90.).min(1.);
        let q = [p[0] * lit * far + tip[0] * rim * 0.42 * far, p[1] * lit * far + tip[1] * rim * 0.42 * far, p[2] * lit * far + tip[2] * rim * 0.42 * far];
        c = mix(c, q, cover)
    }
    // dust in the light
    for l in 0..2 {
        let f = l as f32;
        let k = 9. + f * 7.;
        let (a, b) = (u * k * 0.36 + (t * 0.09 + f).sin() * 0.3, v * k * 0.36 + t * (0.055 + 0.02 * f));
        let (i, j) = (a.floor(), b.floor());
        let h = hash(i + f * 13., j);
        if h > 0.86 {
            let d = ((a - i - 0.5).powi(2) + (b - j - 0.5).powi(2)).sqrt();
            c = add(c, mix([1., 0.5, 0.6], [0.5, 0.75, 1.], (u * 0.5 + 0.5).clamp(0., 1.)), (-d * d * 420.).exp() * 0.45 * (0.5 + 0.5 * (t * 0.8 + h * 90.).sin()) * (1.5 - r).clamp(0., 1.))
        }
    }
    c
}
/// The height of the paint, and where it was folded from.
fn pour(x: f32, y: f32, t: f32) -> (f32, f32, f32) {
    let (x, y) = (x * 1.25, y * 1.25);
    let s = t * 0.022;
    let ax = fbm(x * 1.05 + s, y * 1.05 + 1.3, 3);
    let ay = fbm(x * 1.05 + 5.2, y * 1.05 - s * 0.8 + 1.3, 3);
    let (px, py) = (x + 2.7 * (ax - 0.45), y + 2.7 * (ay - 0.45));
    let bx = fbm(px * 0.95 + 1.7 - s * 0.7, py * 0.95 + 9.2, 3);
    let by = fbm(px * 0.95 + 8.3, py * 0.95 + 2.8 + s * 0.6, 3);
    (fbm(x * 0.9 + 4.4 * bx, y * 0.9 + 4.4 * by, 3), ax, bx)
}
fn paint(x: f32, y: f32, t: f32) -> V {
    let (h, a, b) = pour(x, y, t);
    let e = 0.004;
    let (gx, gy) = ((pour(x + e, y, t).0 - h) / e, (pour(x, y + e, t).0 - h) / e);
    // through the colors and back again
    let k = fract((h * 2.3 + (a - 0.45) * 1.7 + (b - 0.45) * 0.9 + 0.12) * 0.5) * 2.;
    let k = (if k > 1. { 2. - k } else { k }).min(0.9999) * 7.;
    let pal: [V; 8] = [[0.03, 0.02, 0.09], [0.24, 0.09, 0.36], [0.10, 0.38, 0.60], [0.16, 0.80, 0.86], [0.98, 0.26, 0.62], [0.96, 0.16, 0.36], [1., 0.52, 0.16], [1., 0.86, 0.14]];
    let i = (k as usize).min(6);
    let f = k - i as f32;
    let f = f * f * (3. - 2. * f);
    let mut c = mix(pal[i], pal[i + 1], f);
    // darker where it runs deep
    let deep = ((b - 0.30) * 3.2).clamp(0., 1.);
    let hot = ((c[0] - c[2]) * 1.2).clamp(0., 1.);
    c = mix([c[0] * (0.30 + 0.42 * hot), c[1] * (0.22 + 0.10 * hot), c[2] * 0.46], c, 0.30 + 0.70 * deep);
    // fine streaks, the way paint is pulled
    let streak = (h * 78. + b * 21.).sin() * (h * 31. + a * 17.).sin();
    c = c.map(|v| v * (1. + 0.11 * streak));
    // wet: light from the upper left, and thin threads where colors meet
    let l = 1. / (1. + (gx * gx + gy * gy) * 0.10).sqrt();
    let s = ((-gx * 0.55 - gy * 0.62) * 0.30 * l + 0.55 * l).clamp(0., 1.);
    c = add([c[0] * (0.66 + 0.5 * s), c[1] * (0.66 + 0.5 * s), c[2] * (0.66 + 0.5 * s)], [1., 0.97, 0.95], s.powi(14) * 0.75);
    let th = (((h * 46. + a * 9.) * 1.).sin() * 0.5 + 0.5).powi(26) * ((gx * gx + gy * gy) * 0.05).min(1.);
    c = add(c, [1., 0.95, 0.92], th * 0.20);
    // a few drops on top
    for l in 0..2 {
        let q = 6. + l as f32 * 9.;
        let (u, v) = (x * q + a * 3., y * q + b * 3.);
        let (i, j) = (u.floor(), v.floor());
        let r = hash(i + l as f32 * 9., j);
        if r > 0.90 {
            let d = ((u - i - 0.5).powi(2) + (v - j - 0.5).powi(2)).sqrt() / (0.03 + 0.07 * fract(r * 37.).powi(2));
            let dc = pal[(fract(r * 91.) * 7.99) as usize];
            c = mix(c, add(dc, [1., 1., 1.], ((0.55 - ((u - i - 0.47).powi(2) + (v - j - 0.47).powi(2)).sqrt() * 9.).max(0.)) * 0.7), (1.12 - d) * 9.);
            c = add(c, [1., 1., 1.], (-((d - 1.05) * 9.).powi(2)).exp() * 0.12)
        }
    }
    c
}
/// A still from the scene, for previews and for the glass above it.
pub fn still(n: usize, t: f32, w: u32, h: u32) -> Pixmap {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::pixels("live", &format!("{n} {t} {w} {h}")).unwrap_or_else(|| Pixmap::new(w.max(1), h.max(1)).unwrap());
    #[cfg(not(target_arch = "wasm32"))]
    picture(n, t, w, h)
}
#[cfg(not(target_arch = "wasm32"))]
fn picture(n: usize, t: f32, w: u32, h: u32) -> Pixmap {
    let mut p = Pixmap::new(w.max(1), h.max(1)).unwrap();
    let asp = w as f32 / h as f32;
    let px = 1. / h as f32;
    let rows = (h as usize).div_ceil(16).max(1);
    std::thread::scope(|s| {
        for (ci, ch) in p.data_mut().chunks_mut(rows * w as usize * 4).enumerate() {
            s.spawn(move || {
                for (j, row) in ch.chunks_mut(w as usize * 4).enumerate() {
                    for (i, o) in row.chunks_exact_mut(4).enumerate() {
                        let c = shade(n, (i as f32 + 0.5) * px, ((ci * rows + j) as f32 + 0.5) * px, px, asp, t);
                        for k in 0..3 {
                            o[k] = (c[k].clamp(0., 1.) * 255. + 0.5) as u8
                        }
                        o[3] = 255
                    }
                }
            });
        }
    });
    p
}
/// Where a scene's program begins. The larger ones have one each, so starting one doesn't compile them all.
pub fn entry(n: usize) -> &'static str {
    ["ps\0", "ps5\0", "ps6\0", "ps7\0", "ps8\0"][n.saturating_sub(4).min(4)]
}
/// `shade`, line for line, for the graphics card.
pub const HLSL: &str = r#"
cbuffer P : register(b0) { float2 size; float t; float scene; };
float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1); }
float hash(float2 q) {
    float3 p = frac(float3(q.x, q.y, q.x) * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return frac((p.x + p.y) * p.z);
}
float noise(float2 q) {
    float2 i = floor(q), f = q - i;
    f = f * f * (3 - 2 * f);
    return lerp(lerp(hash(i), hash(i + float2(1, 0)), f.x), lerp(hash(i + float2(0, 1)), hash(i + float2(1, 1)), f.x), f.y);
}
float3 mx(float3 a, float3 b, float k) { return lerp(a, b, saturate(k)); }
float3 lights(float x, float y, float px) {
    float3 c = mx(float3(0.012, 0.022, 0.065), float3(0.035, 0.085, 0.13), y);
    float2 g = floor(float2(x, y) * 90);
    float s = hash(g);
    if (s > 0.965) {
        float2 d = frac(float2(x, y) * 90) - 0.5;
        c += float3(0.8, 0.9, 1) * exp(-dot(d, d) * 60) * (0.35 + 0.35 * sin(t * 1.3 + s * 900)) * (1 - y);
    }
    for (int i = 0; i < 3; i++) {
        float f = i;
        float base = 0.62 - f * 0.11 + 0.09 * sin(x * 1.6 + t * 0.11 + f * 2.1) + 0.05 * sin(x * 3.7 - t * 0.17 + f);
        float d = base - y;
        float ray = 0.55 + 0.45 * noise(float2(x * 9 + f * 7 + t * 0.12, t * 0.10 + f * 3));
        float v = d < 0 ? exp(d * 34) : exp(-d * (3.2 + f));
        c += mx(float3(0.10, 0.95, 0.55), float3(0.45, 0.25, 0.95), d * 2.2 + f * 0.18) * v * ray * (0.40 - f * 0.07);
    }
    float h = 0.90 + 0.030 * sin(x * 3.1) + 0.016 * sin(x * 7.7 + 1);
    return mx(c, float3(0.008, 0.014, 0.030), (y - h) / px / 2 + 0.5);
}
float3 tides(float x, float y, float px, float asp) {
    float3 c = mx(mx(float3(0.27, 0.34, 0.62), float3(0.98, 0.62, 0.48), y / 0.52), float3(1, 0.80, 0.56), (y - 0.32) / 0.25);
    float d = length(float2(x - asp * 0.64, y - 0.47));
    c = mx(c, float3(1, 0.95, 0.82), (0.085 - d) / px / 2 + 0.5);
    c += float3(1, 0.62, 0.34) * exp(-d * 4.2) * 0.30;
    for (int i = 0; i < 6; i++) {
        float f = i;
        float h = 0.545 + f * 0.078 + (0.010 + f * 0.0045) * (sin(x * (5.2 - f * 0.45) + t * (0.24 + f * 0.07) + f * 1.9) + 0.5 * sin(x * (9.5 - f) - t * (0.31 + f * 0.05)));
        float e = y - h;
        float3 nr = mx(float3(0.86, 0.47, 0.46), float3(0.09, 0.12, 0.30), (f + 0.6) / 6);
        float crest = exp(-max(e, 0) * 95) * (0.42 - f * 0.05);
        float q = (x - asp * 0.64) / (0.07 + f * 0.05);
        float track = exp(-q * q) * max(0.24 - f * 0.032, 0) * noise(float2(x * 30, y * 140 - t * 1.2));
        c = mx(c, mx(nr, float3(1, 0.86, 0.72), crest) + float3(1, 0.74, 0.46) * track * 1.6, e / px / 2 + 0.5);
    }
    return c;
}
float3 embers(float x, float y) {
    float g = noise(float2(x * 1.7, y * 1.7 - t * 0.05));
    float3 c = mx(float3(0.050, 0.020, 0.032), float3(0.24, 0.060, 0.028), y * y * 1.1 * (0.55 + 0.6 * g));
    for (int l = 0; l < 4; l++) {
        float f = l, k = 5 + f * 3;
        float2 u = float2(x * k + 0.5 * sin(t * 0.13 + f), y * k + t * (0.34 - f * 0.04) + f * 11.3), i = floor(u);
        float r = hash(i + float2(f * 17, 0));
        if (r > 0.58) {
            float2 d = u - i - float2(0.5 + 0.3 * sin(t * 0.6 + r * 60), 0.5 + 0.2 * cos(t * 0.4 + r * 90));
            float q = dot(d, d);
            float life = saturate(y * 1.5 - 0.10) * (0.6 + 0.4 * sin(t * 2.1 + r * 300));
            c += float3(1, 0.46, 0.13) * (exp(-q * 950 / (1 + f)) * 1.3 + exp(-q * 55) * 0.10) * life;
        }
    }
    return c;
}
float3 drift(float x, float y, float asp) {
    float3 c = float3(0.93, 0.62, 0.55);
    float3 cols[5] = { float3(0.98, 0.78, 0.45), float3(0.47, 0.42, 0.93), float3(0.25, 0.72, 0.86), float3(0.96, 0.42, 0.62), float3(0.36, 0.86, 0.68) };
    float3 ks[5] = { float3(0.21, 0.13, 0), float3(0.17, 0.23, 2), float3(0.13, 0.19, 4.1), float3(0.19, 0.11, 5.3), float3(0.11, 0.16, 3.2) };
    for (int i = 0; i < 5; i++) {
        float3 k = ks[i];
        float2 o = float2(asp * (0.5 + 0.42 * sin(t * k.x + k.z)), 0.5 + 0.40 * cos(t * k.y + k.z * 1.7));
        float d = length(float2((x - o.x) / 1.15, y - o.y)) + noise(float2(x * 1.3 + k.z, y * 1.3 + t * 0.07)) * 0.22;
        c = mx(c, cols[i], 1 - saturate((d - 0.05) / 0.72));
    }
    return c;
}
float3 rain(float x, float y, float asp) {
    float2 o = 0; float wet = 0;
    for (int l = 0; l < 2; l++) {
        float f = l, k = 7 + f * 6, u = x * k + f * 3.3, i = floor(u);
        float v = y * k * 0.45 + t * (0.10 + 0.09 * hash(float2(i, f))) + hash(float2(i, 7 + f)) * 9, j = floor(v);
        float r = hash(float2(i + f * 31, j));
        if (r > 0.42) {
            float2 d = float2(u - i - 0.5 - 0.22 * sin(r * 40), (v - j - 0.5) / 0.45);
            float q = length(d), s = 0.10 + 0.13 * frac(r * 7);
            if (q < s) { float m = 1 - q / s; o += d * sqrt(m) * 0.9; wet = min(1, wet + m * 2); }
        }
    }
    float2 p = float2(x, y) - o;
    float3 c = mx(float3(0.028, 0.040, 0.085), float3(0.075, 0.070, 0.125), p.y);
    float3 cols[4] = { float3(1, 0.62, 0.25), float3(0.98, 0.30, 0.32), float3(0.30, 0.66, 1), float3(1, 0.86, 0.60) };
    for (int n = 0; n < 14; n++) {
        float f = n, h1 = hash(float2(f, 3)), h2 = hash(float2(f, 9));
        float2 m = float2(asp * frac(h1 + t * 0.0025 * (h2 - 0.5)), 0.38 + 0.48 * h2);
        float rr = 0.045 + 0.055 * hash(float2(f, 5)), edge = wet > 0 ? 0.35 : 0.55;
        float v = 1 - saturate((length(p - m) - rr * edge) / (rr * (1 - edge) * 1.5));
        c += cols[n % 4] * v * v * (0.20 + 0.16 * wet + 0.05 * sin(t * 0.7 + f * 2));
    }
    return c + float3(0.55, 0.65, 0.85) * wet * 0.035;
}
float4 ps(float4 pos : SV_Position) : SV_Target {
    float px = 1 / size.y, asp = size.x / size.y;
    float2 p = pos.xy * px;
    int n = (int)(scene + 0.5);
    float3 c = n == 0 ? lights(p.x, p.y, px) : n == 1 ? tides(p.x, p.y, px, asp) : n == 2 ? embers(p.x, p.y) : n == 3 ? drift(p.x, p.y, asp) : rain(p.x, p.y, asp);
    return float4(c + (hash(pos.xy) - 0.5) / 255, 1);
}
static const float TAU = 6.2831853;
float fbm(float2 q, int n) {
    float v = 0, a = 0.5;
    [loop] for (int i = 0; i < n; i++) {
        v += a * noise(q);
        q = float2(1.6 * q.x + 1.2 * q.y + 3.1, 1.6 * q.y - 1.2 * q.x + 1.7);
        a *= 0.5;
    }
    return v;
}
float3 stars(float2 p, float k, float px, float s) {
    float2 i = floor(p * k);
    float h = hash(i + float2(s * 31.7, s * 11.3));
    if (h < 0.80) return 0;
    float2 o = float2(0.2 + 0.6 * hash(i + float2(7.7, s)), 0.2 + 0.6 * hash(i + float2(s, 3.1)));
    float d = length(p * k - i - o) / k, m = (h - 0.80) * 5, size = px * (0.7 + 1.3 * m * m);
    float tw = 0.75 + 0.25 * sin(t * (0.6 + 2 * m) + h * 700), e = d / size;
    float v = (exp(-e * e) + 0.10 * m * exp(-d / (size * 4)) * max(1 - d * k / 0.2, 0)) * (0.25 + 0.95 * m * m) * tw;
    return mx(float3(0.70, 0.82, 1), float3(1, 0.86, 0.70), hash(float2(i.y, i.x + s))) * v;
}
float gas(float rr, float ang) {
    float w = 2.4 / pow(max(rr, 0.3), 1.5), v = 0;
    [loop] for (int n = 0; n < 2; n++) {
        float p = frac(t / 24 + n * 0.5), a = ang + (p - 0.5) * 24 * w * 0.22;
        float2 q = float2(cos(a), sin(a));
        float m = 0.55 * noise(float2(rr * 9 + q.x * 1.6 + n * 5.0, q.y * 1.6 + rr * 2)) + 0.30 * noise(float2(rr * 24 + q.x * 2.6, q.y * 2.6 + 9)) + 0.15 * noise(float2(rr * 60 + q.x * 4, q.y * 4));
        v += m * (1 - abs(2 * p - 1));
    }
    return v;
}
float3 heat(float rr, float g) {
    float k = saturate((rr - 0.9) / 2.3);
    return mx(mx(float3(1, 0.93, 0.82), float3(1, 0.55, 0.20), k * 2), float3(0.62, 0.13, 0.05), k * 2 - 1) * g;
}
float3 horizon(float2 p, float px, float asp) {
    float2 u = float2(p.x - asp * 0.5, p.y - 0.47) / 0.150;
    float sn = sin(-0.20), cs = cos(-0.20);
    u = float2(u.x * cs - u.y * sn, u.x * sn + u.y * cs);
    float r = length(u), ang = atan2(u.y, u.x);
    float3 c = 0;
    if (r > 1) {
        float2 s = u * (1 - 1.55 / (r * r)) * 0.150;
        float fade = min((r - 1) * 1.3, 1);
        c += stars(s + float2(3 + t * 0.0012, 5), 26, px, 1) * fade + stars(s + float2(7 + t * 0.0007, 2), 60, px, 2) * 0.7 * fade;
    }
    float e = max(r - 1.02, 0), rr = 0.95 + e * 2.1, nr = saturate(u.y * 2.5 + 0.5);
    nr = nr * nr * (3 - 2 * nr);
    float sh = min(e * 26, 1) * exp(-e * e * 3.0625), beam = 1 - 0.52 * u.x / max(r, 0.2), g1 = (r - 1.035) / 0.022;
    c += heat(rr, gas(rr, ang)) * sh * beam * (1 - 0.58 * nr) * 1.5;
    c += float3(1, 0.86, 0.70) * exp(-g1 * g1) * 0.85 * beam;
    float2 qq = float2(u.x, u.y / 0.105);
    float q = length(qq), a = (q - 1.55) / 0.35, b = (4.3 - q) / 2.6;
    if (a > 0 && b > 0 && (u.y > 0 || r > 1)) {
        float dens = min(a, 1) * min(b, 1) * min(b, 1), g = gas(q * 0.62, atan2(qq.y, qq.x));
        float bm = pow(max(1 - 0.62 * qq.x / max(q, 0.2), 0), 1.6);
        c *= 1 - min(dens * (0.55 + g) * 1.3, 1) * (0.45 + 0.41 * nr);
        c += heat(0.9 + (q - 1.55) * 0.80, g * g * 1.9 + 0.12) * dens * bm * 1.5;
    }
    if (r > 1) c += float3(1, 0.42, 0.14) * exp(-(r - 1) * 1.15) * 0.055;
    return 1 - exp(-c * 1.35);
}
float3 space(float2 p, float px, float asp) {
    float2 u = float2(p.x - asp * 0.5, p.y - 0.5), a = float2(p.x * 1.5 + t * 0.004, p.y * 1.5 - t * 0.002);
    float2 w = float2(fbm(a + float2(1.7, 9.2), 4), fbm(a + float2(8.3, 2.8), 4));
    float n = fbm(a + 2.4 * w + float2(t * 0.008, 0), 5);
    float bd = (u.y + u.x * 0.42 - 0.06 + (w.x - 0.5) * 0.5) * 2.5, band = exp(-bd * bd);
    float g = saturate((n - 0.40) * 2.6) * band, lane = saturate((fbm(a * 2.3 + float2(5, w.y), 4) - 0.44) * 5), hue = saturate((w.y - 0.32) * 2.6 + u.x * 0.25), hot = max(g - 0.45, 0);
    float3 c = mx(mx(float3(0.10, 0.30, 0.95), float3(0.62, 0.20, 0.92), hue * 2), float3(1, 0.32, 0.42), hue * 2 - 1) * g * g * 0.95 * (1 - 0.75 * lane);
    c += float3(1, 0.82, 0.74) * hot * hot * 2.2 * (1 - lane) + float3(0.05, 0.10, 0.28) * band * 0.35 * n;
    float dim = 1 - 0.45 * g;
    c += stars(p + float2(t * 0.0010, 0), 70, px, 3) * 0.75 * dim + stars(p + float2(t * 0.0020, 0.3), 34, px, 4) * dim + stars(p + float2(t * 0.0034, 0.7), 13, px * 1.25, 5);
    float k = floor(t / 17), s = frac(t / 17) * 17;
    if (s < 1.5) {
        float2 dr = float2(0.92, 0.39), h = float2(asp * (0.1 + 0.6 * hash(float2(k, 4))), 0.06 + 0.4 * hash(float2(k, 8))) + dr * s * 0.62;
        float along = dot(h - p, dr), off = abs((p.x - h.x) * dr.y - (p.y - h.y) * dr.x) / (px * 1.4);
        if (along > 0) c += float3(0.85, 0.93, 1) * exp(-off * off) * exp(-along * 9) * min(s * 5, 1) * min((1.5 - s) * 2, 1);
    }
    return c;
}
float3 bloom(float2 p, float asp) {
    float2 u = float2(p.x - asp * 0.5, p.y - 0.5) / 0.36;
    float r = length(u), ang = atan2(u.y, u.x);
    float3 c = 0;
    if (r > 1.5) return c;
    [loop] for (int l = 0; l < 11; l++) {
        float f = l, n = 15 - floor(f * 0.75), size = (1.12 - f * 0.098) * (1 + 0.030 * sin(t * 0.42 - f * 0.34));
        float k = (ang + f * 0.77 + 0.030 * sin(t * 0.23 + f * 0.6)) * n / TAU, id = floor(k), m = abs(k - id - 0.5) * 2;
        float len = size * (0.93 + 0.07 * hash(float2(fmod(id + 4 * n, n), f)));
        float d = len * pow(max(1 - pow(max(m, 1e-4), 2.6), 1e-5), 0.42) - r;
        if (d > 0) {
            float al = r / len, side = saturate(u.x * 0.80 + 0.5 + 0.10 * sin(t * 0.11) + 0.012 * (f - 5));
            float3 base = mx(float3(1, 0.10, 0.24), float3(0.06, 0.40, 1), side), tip = mx(float3(1, 0.62, 0.66), float3(0.55, 0.86, 1), side);
            float lit = (0.05 + 1.25 * pow(max(al, 1e-4), 2.4)) * (0.34 + 0.66 * pow(max(1 - m, 1e-4), 0.7)) * (0.86 + 0.14 * sin(m * 21 + al * 3));
            float fa = 0.42 + 0.58 * pow(f / 10 + 1e-5, 0.6);
            c = mx(c, (mx(base, tip, pow(max(al, 1e-4), 6) * 0.55) * lit + tip * exp(-d * 34) * al * 0.42) * fa, d * 90);
        }
    }
    [loop] for (int z = 0; z < 2; z++) {
        float f = z, k = 9 + f * 7;
        float2 a = float2(u.x * k * 0.36 + sin(t * 0.09 + f) * 0.3, u.y * k * 0.36 + t * (0.055 + 0.02 * f)), i = floor(a);
        float h = hash(i + float2(f * 13, 0));
        if (h > 0.86) { float2 d = a - i - 0.5; c += mx(float3(1, 0.5, 0.6), float3(0.5, 0.75, 1), u.x * 0.5 + 0.5) * exp(-dot(d, d) * 420) * 0.45 * (0.5 + 0.5 * sin(t * 0.8 + h * 90)) * saturate(1.5 - r); }
    }
    return c;
}
float3 pour(float2 p) {
    p *= 1.25;
    float s = t * 0.022;
    float2 a = float2(fbm(float2(p.x * 1.05 + s, p.y * 1.05 + 1.3), 3), fbm(float2(p.x * 1.05 + 5.2, p.y * 1.05 - s * 0.8 + 1.3), 3)), q = p + 2.7 * (a - 0.45);
    float2 b = float2(fbm(float2(q.x * 0.95 + 1.7 - s * 0.7, q.y * 0.95 + 9.2), 3), fbm(float2(q.x * 0.95 + 8.3, q.y * 0.95 + 2.8 + s * 0.6), 3));
    return float3(fbm(p * 0.9 + 4.4 * b, 3), a.x, b.x);
}
static const float3 PAL[8] = { float3(0.03, 0.02, 0.09), float3(0.24, 0.09, 0.36), float3(0.10, 0.38, 0.60), float3(0.16, 0.80, 0.86), float3(0.98, 0.26, 0.62), float3(0.96, 0.16, 0.36), float3(1, 0.52, 0.16), float3(1, 0.86, 0.14) };
float3 paint(float2 p) {
    float3 o = pour(p);
    float h = o.x, a = o.y, b = o.z, e = 0.004;
    float2 g = float2(pour(p + float2(e, 0)).x - h, pour(p + float2(0, e)).x - h) / e;
    float k = frac((h * 2.3 + (a - 0.45) * 1.7 + (b - 0.45) * 0.9 + 0.12) * 0.5) * 2;
    k = min(k > 1 ? 2 - k : k, 0.9999) * 7;
    int i = min((int)k, 6);
    float f = k - i;
    float3 c = mx(PAL[i], PAL[i + 1], f * f * (3 - 2 * f));
    float hot = saturate((c.r - c.b) * 1.2);
    c = mx(c * float3(0.30 + 0.42 * hot, 0.22 + 0.10 * hot, 0.46), c, 0.30 + 0.70 * saturate((b - 0.30) * 3.2));
    c *= 1 + 0.11 * sin(h * 78 + b * 21) * sin(h * 31 + a * 17);
    float gg = dot(g, g), l = 1 / sqrt(1 + gg * 0.10), s = saturate((-g.x * 0.55 - g.y * 0.62) * 0.30 * l + 0.55 * l);
    c = c * (0.66 + 0.5 * s) + float3(1, 0.97, 0.95) * pow(s + 1e-5, 14) * 0.75;
    c += float3(1, 0.95, 0.92) * pow(sin(h * 46 + a * 9) * 0.5 + 0.5 + 1e-5, 26) * min(gg * 0.05, 1) * 0.20;
    [loop] for (int z = 0; z < 2; z++) {
        float2 u = p * (6 + z * 9) + float2(a, b) * 3, n = floor(u), m = u - n - 0.5;
        float r = hash(n + float2(z * 9, 0));
        if (r > 0.90) {
            float w = frac(r * 37), d = length(m) / (0.03 + 0.07 * w * w), y = (d - 1.05) * 9;
            c = mx(c, PAL[(int)(frac(r * 91) * 7.99)] + max(0.55 - length(m + 0.03) * 9, 0) * 0.7, (1.12 - d) * 9);
            c += exp(-y * y) * 0.12;
        }
    }
    return c;
}
float4 done(float3 c, float2 q) { return float4(c + (hash(q) - 0.5) / 255 * (dot(c, 1) > 0.004 ? 1 : 0), 1); }
float4 ps5(float4 pos : SV_Position) : SV_Target { return done(horizon(pos.xy / size.y, 1 / size.y, size.x / size.y), pos.xy); }
float4 ps6(float4 pos : SV_Position) : SV_Target { return done(space(pos.xy / size.y, 1 / size.y, size.x / size.y), pos.xy); }
float4 ps7(float4 pos : SV_Position) : SV_Target { return done(bloom(pos.xy / size.y, size.x / size.y), pos.xy); }
float4 ps8(float4 pos : SV_Position) : SV_Target { return done(paint(pos.xy / size.y), pos.xy); }
"#;
