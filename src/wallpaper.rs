//! The built-in wallpapers: a piece of art and a landscape for the places the Mac looks are named after, kept as
//! HEIC files with a light and a dark picture, and scenes drawn by code. All of them are our own.
use crate::config::Look;
use crate::gfx::Pixmap;

type V = [f32; 3];
fn hex(v: u32) -> V {
    [((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32]
}
fn mix(a: V, b: V, t: f32) -> V {
    let t = t.clamp(0., 1.);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393)).wrapping_add(y.wrapping_mul(668265263)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffffff) as f32 / 16777215.
}
fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (u, v) = (x - ix, y - iy);
    let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
    let (i, j) = (ix as i32, iy as i32);
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u;
    a + (b - a) * v
}
fn fbm(mut x: f32, mut y: f32, n: u32) -> f32 {
    let (mut a, mut s) = (0.5, 0.);
    for _ in 0..n {
        s += a * noise(x, y);
        x = x * 2.03 + 17.;
        y = y * 2.03 + 9.;
        a *= 0.5;
    }
    s
}
fn grad(st: &[(f32, u32)], t: f32) -> V {
    for w in st.windows(2) {
        if t <= w[1].0 {
            return mix(hex(w[0].1), hex(w[1].1), ss(w[0].0, w[1].0, t));
        }
    }
    hex(st[st.len() - 1].1)
}

/// Dusk over a strait: fog banks rolling past the sweep of a suspension span.
fn golden(x: f32, y: f32, px: f32, dk: bool) -> V {
    let sky: &[(f32, u32)] = if dk {
        &[(0., 0x0b1030), (0.35, 0x2a1b52), (0.62, 0x7a2b57), (0.82, 0xc24a3c), (1., 0x3a1a3c)]
    } else {
        &[(0., 0x6fb4e8), (0.32, 0xf3c9a5), (0.55, 0xff9a62), (0.78, 0xf2683f), (1., 0xb93c4b)]
    };
    let mut c = grad(sky, y + 0.10 * (fbm(x * 1.6, y * 2., 3) - 0.5));
    let sun = ((x - 1.16).powi(2) + (y - 0.50).powi(2)).sqrt();
    c = mix(c, if dk { hex(0xffb27a) } else { hex(0xfff3d6) }, (-sun * sun * 14.).exp() * if dk { 0.35 } else { 0.85 });
    let steel = if dk { hex(0x5a1622) } else { hex(0xc93a24) };
    let lit = if dk { hex(0xff7a4a) } else { hex(0xff7d4d) };
    // Two pylons and the cables between them, all analytic
    let t1 = (0.46, 0.17, 0.030);
    let t2 = (1.30, 0.36, 0.015);
    let deck = |x: f32| 0.735 - 0.055 * (x - 0.46);
    let aa = px * 1.2;
    let cover = |d: f32| 1. - ss(-aa, aa, d);
    let cable = |x: f32| -> f32 {
        if x < t1.0 {
            t1.1 + (t1.0 - x) * 1.05
        } else if x < t2.0 {
            let u = (x - t1.0) / (t2.0 - t1.0);
            let sag = deck(x) - 0.03;
            let lin = t1.1 + (t2.1 - t1.1) * u;
            let mid = sag.min(lin + 0.41 * 4. * u * (1. - u));
            mid
        } else {
            t2.1 + (x - t2.0) * 0.62
        }
    };
    let cy = cable(x);
    let k = cover((y - cy).abs() / 1.35 - 0.0035);
    c = mix(c, steel, k);
    if y > cy && y < deck(x) {
        let sp = 0.0215;
        let q = ((x / sp).fract() - 0.5).abs() * sp;
        c = mix(c, steel, cover(q - 0.0006) * 0.55);
    }
    let dk_y = deck(x);
    c = mix(c, steel, cover((y - dk_y).abs() - 0.010));
    c = mix(c, lit, cover((y - dk_y + 0.0075).abs() - 0.0018) * 0.8);
    for (tx, ty, w) in [t1, t2] {
        for s in [-1f32, 1.] {
            let lx = tx + s * w * 0.9;
            let ww = w * (0.24 + 0.10 * (y - ty));
            if y > ty - 0.02 {
                let g = cover((x - lx).abs() - ww);
                c = mix(c, mix(steel, lit, ss(-ww, ww, x - lx) * 0.75), g);
            }
        }
        for i in 0..5 {
            let by = ty + 0.012 + i as f32 * (0.735 - ty) / 5.;
            let g = cover((y - by).abs() - w * 0.33).min(cover((x - tx).abs() - w));
            c = mix(c, mix(steel, lit, 0.25), g);
        }
    }
    // Fog banks in front
    for i in 0..5 {
        let f = i as f32;
        let base = 0.60 + f * 0.085;
        let n = fbm(x * (1.5 + f * 0.5) + f * 7.3, y * 1.4 + f * 3.1, 5);
        let edge = base + (n - 0.5) * 0.34;
        let a = ss(edge - 0.02, edge + 0.16, y) * (0.62 + 0.06 * f);
        let fc = if dk {
            mix(hex(0x8c4a72), hex(0x1c1440), f / 4.)
        } else {
            mix(hex(0xffe3cf), hex(0xe58c7a), f / 4.)
        };
        c = mix(c, mix(fc, if dk { hex(0xd9786a) } else { hex(0xffffff) }, (n - 0.35).max(0.) * 0.9), a);
    }
    c
}

/// An alpine lake under layered ridgelines, with long bands of moving light on the water.
fn tahoe(x: f32, y: f32, _px: f32, dk: bool) -> V {
    let hor = 0.47;
    let ridge = |x: f32, i: f32| hor - 0.02 - (0.30 - i * 0.062) * (0.25 + fbm(x * (1.7 + i * 0.7) + i * 11.7 + 1.9, i * 3.7, 5)) * 0.95;
    let sky: &[(f32, u32)] = if dk {
        &[(0., 0x030a1f), (0.5, 0x0c2a55), (1., 0x3a6d98)]
    } else {
        &[(0., 0x4aa3e6), (0.55, 0x9fd6f5), (1., 0xf5e6d8)]
    };
    let scene = |yy: f32| -> V {
        let mut c = grad(sky, yy / hor);
        if dk {
            let st = hash((x * 900.) as i32, (yy * 900.) as i32);
            if st > 0.9985 {
                c = mix(c, hex(0xffffff), 0.6 * (1. - yy / hor))
            }
        }
        for i in 0..4 {
            let f = i as f32;
            let e = ridge(x, f);
            let a = ss(e - 0.0016, e + 0.0016, yy);
            let far = if dk { hex(0x2f5d86) } else { hex(0x9cc3de) };
            let near = if dk { hex(0x04101f) } else { hex(0x1d4f78) };
            let mut m = mix(far, near, f / 3.);
            let snow = ss(0.0, 0.10, hor - 0.20 - yy + 0.10 * fbm(x * 9., yy * 14., 4));
            m = mix(m, if dk { hex(0x8fb4d6) } else { hex(0xffffff) }, snow * (1. - f / 3.5) * 0.85);
            m = mix(m, far, ss(e, hor, yy) * 0.45);
            c = mix(c, m, a);
        }
        c
    };
    if y < hor {
        return scene(y);
    }
    let d = (y - hor) / (1. - hor);
    let wv = (fbm(x * 3. / (0.15 + d), 9. / (0.08 + d), 4) - 0.5) * 0.10 * (0.3 + d);
    let refl = scene((hor - (y - hor) * 0.72 + wv).clamp(0., hor));
    let deep: &[(f32, u32)] = if dk {
        &[(0., 0x1a4a78), (0.4, 0x072a55), (1., 0x020b22)]
    } else {
        &[(0., 0x7cc8e8), (0.35, 0x1f8fcf), (0.75, 0x0a5fb0), (1., 0x0b3f8c)]
    };
    let mut c = mix(grad(deep, d), refl, 0.62 * (1. - ss(0., 0.75, d)));
    for i in 0..6 {
        let f = i as f32;
        let yy = 0.12 + f * 0.155 + 0.07 * ((x * (1.5 + f * 0.22) + f * 1.9).sin()) + 0.05 * fbm(x * 2., f * 5., 3);
        let t = d - yy;
        let g = (ss(-0.004, 0.004, t) * (-t.max(0.) * 13.).exp()) * (0.24 + 0.04 * f);
        c = mix(c, if dk { hex(0x3d8fd0) } else { hex(0xd4f6ff) }, g);
    }
    c
}

/// Shafts of light between giant trunks.
fn sequoia(x: f32, y: f32, px: f32, dk: bool) -> V {
    let bg: &[(f32, u32)] = if dk {
        &[(0., 0x06141a), (0.45, 0x14404a), (0.8, 0x1d5a55), (1., 0x07211f)]
    } else {
        &[(0., 0xf7d98a), (0.4, 0xf3e6b8), (0.75, 0xa8cf9b), (1., 0x4f8f68)]
    };
    let mut c = grad(bg, y + 0.12 * (fbm(x * 2., y * 2., 4) - 0.5));
    let gl = ((x - 1.05).powi(2) * 0.8 + (y - 0.18).powi(2)).sqrt();
    let glow = if dk { hex(0xa8e6dc) } else { hex(0xfffbe8) };
    c = mix(c, glow, (-gl * gl * 7.).exp() * if dk { 0.42 } else { 0.9 });
    for l in 0..4 {
        let f = l as f32;
        let sp = 0.13 + f * 0.085;
        let cell = (x + f * 0.37) / sp;
        for k in -1..=1 {
            let id = cell.floor() as i32 + k;
            let h = hash(id, l * 31 + 5);
            if h < 0.28 {
                continue;
            }
            let cx = (id as f32 + 0.5 + (hash(id, l * 7) - 0.5) * 0.7) * sp - f * 0.37;
            let flare = 1. + 1.5 * ss(0.70, 1.15, y).powi(2);
            let w = sp * (0.10 + 0.16 * h) * flare * (0.93 + 0.14 * fbm(id as f32 * 3., y * 5., 3));
            let d = (x - cx).abs() - w;
            let a = 1. - ss(-px * 1.2 - (3. - f) * 0.0012, px * 1.2 + (3. - f) * 0.0012, d);
            if a > 0. {
                let u = (x - cx) / w;
                let bark = fbm(x * 90. / (1. + f * 0.6), y * 5. + id as f32 * 9., 4);
                let far = if dk { hex(0x2a6a68) } else { hex(0xd8c892) };
                let near = if dk { hex(0x0a0d12) } else { hex(0x5e2a17) };
                let mut t = mix(far, near, 0.12 + f * 0.29);
                let rim = if dk { hex(0x5fb0a4) } else { hex(0xffb066) };
                let side = if cx < 1.05 { u } else { -u };
                t = mix(t, rim, ss(0.15, 1.0, side) * (0.62 - f * 0.08));
                t = mix(t, [0., 0., 0.], (bark - 0.42).max(0.) * (0.35 + f * 0.25));
                t = mix(t, if dk { hex(0x1d5a55) } else { hex(0xe8e6bd) }, ss(0.55, 1.05, y) * (0.55 - f * 0.14));
                c = mix(c, t, a);
            }
        }
        // Light shafts between layers
        let an = (x - 1.05) * 0.92 + (y - 0.05) * 0.55;
        let b = fbm(an * 9. + f * 4., f * 2.2, 3);
        c = mix(c, glow, ss(0.45, 0.72, b) * 0.15 * (1. - y * 0.55));
    }
    c
}

/// Vineyard hills folding away into evening haze.
fn sonoma(x: f32, y: f32, px: f32, dk: bool) -> V {
    let sky: &[(f32, u32)] = if dk {
        &[(0., 0x0d1030), (0.3, 0x2c2a63), (0.55, 0x8a4c7d)]
    } else {
        &[(0., 0x86c5f2), (0.25, 0xcfe7f4), (0.5, 0xffe3b0)]
    };
    let mut c = grad(sky, y + 0.05 * (fbm(x * 2., y * 4., 4) - 0.5));
    let cl = fbm(x * 1.6 + 3., y * 7., 5);
    c = mix(c, if dk { hex(0xc07a96) } else { hex(0xffffff) }, ss(0.5, 0.8, cl) * 0.55 * (1. - ss(0.2, 0.5, y)));
    let pal: [u32; 6] = if dk {
        [0x6a4a86, 0x4a3f7c, 0x33406e, 0x1f3f56, 0x12313c, 0x0a1c24]
    } else {
        [0xb7cfa8, 0x9cc77b, 0xd9cf6a, 0x7fb955, 0x3f9450, 0x1f6d49]
    };
    for i in 0..6 {
        let f = i as f32;
        let e = 0.40 + f * 0.098
            + 0.055 * (x * (2.1 + f * 0.33) + f * 2.4).sin()
            + 0.030 * (x * (4.3 - f * 0.3) + f * 1.1).sin();
        let a = ss(e - px, e + px, y);
        if a > 0. {
            let depth = y - e;
            let slope = (x * (2.1 + f * 0.33) + f * 2.4).cos();
            let mut m = hex(pal[i]);
            let hi = if dk { hex(0xd08fa8) } else { hex(0xfff2b0) };
            m = mix(m, hi, (0.40 - 0.05 * f) * ss(0.5, -0.9, slope) * (-depth * 7.).exp());
            m = mix(m, if dk { hex(0x050a18) } else { hex(0x0f4a3f) }, ss(-0.2, 1., slope) * 0.30 + depth * 0.7);
            if i % 2 == 1 || i == 4 {
                // Vine rows following the fold of the hill
                let row = ((x * 1.0 + depth * (1.6 + slope * 1.4)) * (52. - f * 5.)).sin();
                m = mix(m, if dk { hex(0x081420) } else { hex(0x2b6b3a) }, ss(0.1, 0.8, row) * 0.26 * ss(0., 0.05, depth));
            }
            c = mix(c, m, a);
        }
    }
    c
}

/// Pacific swell at golden hour: broad overlapping curls from coral to deep blue.
fn ventura(x: f32, y: f32, px: f32, dk: bool) -> V {
    let sky: &[(f32, u32)] = if dk {
        &[(0., 0x070b22), (0.6, 0x26184a), (1., 0x5a2350)]
    } else {
        &[(0., 0xffd9a0), (0.5, 0xffb27a), (1., 0xff8f6a)]
    };
    let mut c = grad(sky, y * 1.4);
    let sd = ((x - 0.42).powi(2) + (y - 0.27).powi(2)).sqrt();
    c = mix(c, if dk { hex(0xf2a37e) } else { hex(0xfff6de) }, 1. - ss(0.108 - px, 0.108 + px, sd));
    c = mix(c, if dk { hex(0xc4587a) } else { hex(0xfff0c8) }, (-(sd - 0.1).max(0.) * 5.5).exp() * 0.5);
    let pal: [(u32, u32); 7] = if dk {
        [(0x7c2f5e, 0x34184a), (0x9c3b50, 0x3a1a4c), (0x5a2f7a, 0x1d1744), (0x34408c, 0x121a44), (0x1f5a8c, 0x0b1c40), (0x17467a, 0x081532), (0x0f2f5c, 0x050c20)]
    } else {
        [(0xffa869, 0xf2703f), (0xff8a4c, 0xe2512f), (0xf66f55, 0xc23a4c), (0xc9628a, 0x7a3a86), (0x6f8fd8, 0x3a4fae), (0x3f9fdc, 0x1f5fb4), (0x2a7fc8, 0x123f8a)]
    };
    for (i, p) in pal.iter().enumerate() {
        let f = i as f32;
        let ph = x * (1.75 + f * 0.19) + f * 1.37 + 0.35 * (x * 3.1 + f).sin();
        let s = 0.5 + 0.5 * ph.sin();
        let e = 0.37 + f * 0.094 - 0.15 * s.powf(1.6) + 0.02 * (x * 6. + f * 2.).sin();
        let a = ss(e - px, e + px, y);
        let sh = ss(-0.10, 0.0, y - e) * (1. - a) * 0.20;
        c = mix(c, if dk { hex(0x05060f) } else { hex(0x7a2430) }, sh);
        if a > 0. {
            let d = y - e;
            let mut m = mix(hex(p.0), hex(p.1), ss(0., 0.24, d));
            m = mix(m, if dk { hex(0xffc4a6) } else { hex(0xfff3da) }, (-d * 85.).exp() * 0.65);
            let band = (d * 58. + ph * 1.2).sin();
            m = mix(m, hex(p.0), ss(0.3, 1., band) * 0.16 * (-d * 7.).exp());
            c = mix(c, m, a);
        }
    }
    c
}

/// Folded paper planes catching light, for Plasma.
fn plasma(x: f32, y: f32, px: f32, dk: bool) -> V {
    let g: &[(f32, u32)] = if dk { &[(0., 0x0b1026), (0.5, 0x1b2a5c), (1., 0x0a1a38)] } else { &[(0., 0x4aa8e8), (0.5, 0x7cc9f0), (1., 0xd9c6f2)] };
    let mut c = grad(g, (x * 0.35 + y * 0.7).min(1.));
    let pal: [(u32, u32); 7] = if dk {
        [(0x24407c, 0x16264f), (0x2d5fa8, 0x1a3468), (0x1f8fb8, 0x144a78), (0x5a3f98, 0x2a2058), (0x8a4a9c, 0x3a2460), (0x2a6fc0, 0x122c5c), (0x163a78, 0x0a1734)]
    } else {
        [(0x8fd6f8, 0x4aa6e6), (0x64bdf0, 0x2f86d8), (0x7fe0ea, 0x34aed0), (0xb6a4f0, 0x7a6ad8), (0xf0a8d8, 0xb070d0), (0x5aa8f0, 0x2a68cc), (0x3d86e0, 0x2450a8)]
    };
    for (i, p) in pal.iter().enumerate() {
        let f = i as f32;
        let a = -0.62 + f * 0.31 + 0.12 * (f * 2.1).sin();
        let (nx, ny) = (a.cos(), a.sin());
        let off = 0.35 + f * 0.17 - if i % 2 == 0 { 0.10 } else { 0. };
        let d = x * nx * 0.75 + (y - 0.1) * (1.15 - ny.abs() * 0.4) - off + 0.05 * (x * 2.2 + f).sin();
        let e = ss(-px, px, d);
        let sh = ss(-0.12, 0., d) * (1. - e);
        c = mix(c, [0., 0., 0.], sh * if dk { 0.40 } else { 0.16 });
        if e > 0. {
            let u = 0.5 + 0.5 * ((x * ny * 0.6 + y * nx * 0.5) * 3.2 + f * 1.3).sin();
            let mut m = mix(hex(p.0), hex(p.1), ss(0., 0.75, d * 1.7 + u * 0.4));
            m = mix(m, [255., 255., 255.], (-d * 130.).exp() * if dk { 0.35 } else { 0.7 });
            c = mix(c, m, e * 0.94);
        }
    }
    c
}
/// Soft overlapping petals of colour, for GNOME.
fn gnome(x: f32, y: f32, px: f32, dk: bool) -> V {
    let g: &[(f32, u32)] = if dk { &[(0., 0x1a1030), (0.6, 0x241a4a), (1., 0x101024)] } else { &[(0., 0xf8c8a0), (0.5, 0xf2a0a8), (1., 0xb48ce0)] };
    let mut c = grad(g, y * 0.8 + x * 0.12);
    let pal: [(u32, u32); 6] = if dk {
        [(0x4a2a88, 0x2a1858), (0x2f4aa8, 0x182458), (0x7a2f8c, 0x381448), (0x1f6a9c, 0x0e2a50), (0xa03f78, 0x481a40), (0x243a80, 0x0c1434)]
    } else {
        [(0xffb27a, 0xf07a70), (0xf58ab4, 0xc85aa8), (0xffd08a, 0xf59a6a), (0xa884f0, 0x6f58cc), (0x78a8f8, 0x4a68d0), (0xe07ac8, 0x8a48b8)]
    };
    let cs = [(0.25, 0.20, 0.52), (1.45, 0.28, 0.60), (0.75, 0.62, 0.50), (0.10, 0.98, 0.58), (1.62, 1.02, 0.66), (0.92, 1.20, 0.56)];
    for (i, (cx, cy, rr)) in cs.iter().enumerate() {
        let (dx, dy) = (x - cx, (y - cy) * 1.08);
        let a = dy.atan2(dx);
        let rad = rr * (1. + 0.07 * (a * 3. + i as f32 * 1.7).sin());
        let d = rad - (dx * dx + dy * dy).sqrt();
        let e = ss(-px * 1.5, px * 1.5, d);
        c = mix(c, [10., 5., 25.], ss(-0.10, 0., d) * (1. - e) * if dk { 0.45 } else { 0.18 });
        if e > 0. {
            let l = ((dx * -0.5 - dy * 0.8) / rr).clamp(-1., 1.) * 0.5 + 0.5;
            let mut m = mix(hex(pal[i].1), hex(pal[i].0), l);
            m = mix(m, [255., 240., 235.], (-d * 42.).exp() * if dk { 0.22 } else { 0.5 });
            c = mix(c, m, e * 0.93);
        }
    }
    c
}
/// Blue shafts of light through haze, for Windows 10.
fn beams(x: f32, y: f32, _px: f32, dk: bool) -> V {
    let g: &[(f32, u32)] = if dk { &[(0., 0x020814), (0.5, 0x04203f), (1., 0x010610)] } else { &[(0., 0x0a4a88), (0.5, 0x1a86c8), (1., 0x063a70)] };
    let mut c = grad(g, y * 0.8 + 0.1);
    let (sx, sy) = (1.98, 0.40);
    let (dx, dy) = (x - sx, y - sy);
    let a = dy.atan2(-dx);
    let dist = (dx * dx + dy * dy).sqrt();
    let b = 0.6 * noise(a * 13. + 3., 1.) + 0.4 * noise(a * 34., 4.);
    let shaft = ss(0.46, 0.95, b) * (-(a * 1.25).powi(2)).exp();
    let haze = fbm(x * 2.4, y * 2.4 + 1.3, 5);
    let k = shaft * (0.45 + 0.9 * haze) * (1. - 0.32 * dist).max(0.);
    c = mix(c, if dk { hex(0x3aa0f0) } else { hex(0xbfeaff) }, k * if dk { 0.75 } else { 0.9 });
    c = mix(c, if dk { hex(0x8fd0ff) } else { hex(0xffffff) }, (-dist * dist * 9.).exp() * 0.9);
    c = mix(c, [0., 0., 0.], (haze - 0.42).max(0.) * 0.30 + ((x - 0.9).powi(2) + (y - 0.5).powi(2)) * if dk { 0.22 } else { 0.10 });
    c
}
/// Aurora ribbons over deep teal, for Windows 7.
fn aurora(x: f32, y: f32, _px: f32, dk: bool) -> V {
    let (dx, dy) = ((x - 0.89) / 1.05, (y - 0.46) / 0.78);
    let rr = (dx * dx + dy * dy).sqrt();
    let g: &[(f32, u32)] = if dk { &[(0., 0x1c5a80), (0.55, 0x0c2c50), (1.2, 0x040e22)] } else { &[(0., 0x9be8f8), (0.45, 0x2f9fd6), (1.2, 0x0a3c80)] };
    let mut c = grad(g, rr);
    for i in 0..5 {
        let f = i as f32;
        let mid = 0.30 + f * 0.115 + 0.13 * (x * (1.6 + f * 0.25) + f * 1.3).sin() + 0.05 * (x * 4.1 - f).sin();
        let d = (y - mid) / (0.045 + 0.035 * (x * 2.3 + f * 2.).sin().abs());
        let w = if d < 0. { (-d * d * 5.).exp() } else { (-d * 0.85).exp() };
        let cols = [0x9cf57a, 0x5ae0ff, 0xffffff, 0x6ab8ff, 0xc8ff9a];
        let tex = 0.55 + 0.75 * noise(x * 26. + f * 5., y * 2.);
        c = mix(c, hex(cols[i]), w * tex * if dk { 0.22 } else { 0.34 });
    }
    c = mix(c, [255., 255., 255.], (-(dx * dx * 5. + dy * dy * 7.)).exp() * if dk { 0.12 } else { 0.35 });
    c
}

/// Sheets of silk drifting across the screen at dawn, each lit along its upper fold.
fn silk(x: f32, y: f32, px: f32, dk: bool) -> V {
    let mut c = if dk { mix(hex(0x0a1020), hex(0x1c2440), y) } else { mix(hex(0xfdeee4), hex(0xd9ecf5), (y * 1.3).min(1.)) };
    let (day, night) = ([0xf9cdb8, 0xf2a8a0, 0xb79ad6, 0x7f9be6, 0x55b8d8, 0x2f8fb5, 0x1d5f8f], [0x3a2f55, 0x3a2a60, 0x2c2f6e, 0x1f3f7a, 0x17506f, 0x113c58, 0x0b2540]);
    for i in 0..7 {
        let f = i as f32;
        let top = 0.24 + f * 0.105 + 0.075 * (x * 2.1 + f * 0.9).sin() + 0.030 * (x * 4.7 - f * 1.7).sin() - 0.10 * (x - 0.9) * (1. - f / 7.);
        let d = y - top;
        let a = (d / (px * 1.6) + 0.5).clamp(0., 1.);
        if a > 0. {
            let base = hex(if dk { night[i] } else { day[i] });
            let deep = mix(base, if dk { [4., 8., 20.] } else { [30., 60., 120.] }, (d * 2.3).min(0.55));
            let glow = (-d * 26.).exp() * (0.55 + 0.45 * (x * 3. + f).sin());
            c = mix(c, mix(deep, [255., 250., 244.], glow * if dk { 0.22 } else { 0.62 }), a);
        } else {
            // the sheet's shadow on the one behind
            c = mix(c, if dk { [0., 0., 0.] } else { [60., 50., 110.] }, (d * 34.).exp() * 0.16);
        }
    }
    c
}

/// Dewy green ridges fading into morning haze.
fn dew(x: f32, y: f32, px: f32, dk: bool) -> V {
    let mut c = if dk { mix(hex(0x071512), hex(0x123a2c), y) } else { mix(hex(0xe9f7e4), hex(0xa9dcb4), (y * 1.2).min(1.)) };
    let (sx, sy) = (1.28, 0.27);
    let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
    c = mix(c, if dk { hex(0xbfe8c8) } else { [255., 255., 246.] }, ((0.085 - d) / px / 2.).clamp(0., 1.) * if dk { 0.85 } else { 0.95 });
    c = mix(c, if dk { hex(0x3f8f68) } else { [255., 255., 240.] }, (-d * 3.2).exp() * if dk { 0.30 } else { 0.55 });
    let (day, night) = ([0x9bd6ab, 0x74c394, 0x4dab7a, 0x2f9165, 0x1d7452, 0x0f5540], [0x1b5240, 0x164636, 0x113a2d, 0x0c2e24, 0x08231b, 0x051912]);
    for i in 0..6 {
        let f = i as f32;
        let top = 0.44 + f * 0.092 + 0.060 * (x * (2.4 + f * 0.35) + f * 2.1).sin() + 0.022 * (x * 6.3 - f * 1.3).sin();
        let e = y - top;
        let a = (e / (px * 1.6) + 0.5).clamp(0., 1.);
        if a > 0. {
            let b = hex(if dk { night[i] } else { day[i] });
            let haze = (-e * 9.).exp() * (0.34 - f * 0.035);
            c = mix(c, mix(b, if dk { hex(0x4fae86) } else { hex(0xe6f8e6) }, haze.max(0.)), a)
        }
    }
    c
}
/// Broad ribbons sweeping round a corner, in moss and slate.
fn ribbons(x: f32, y: f32, px: f32, dk: bool) -> V {
    let (dx, dy) = (x + 0.25, y - 1.45);
    let d = (dx * dx * 0.62 + dy * dy).sqrt() + 0.035 * (x * 2.6 + y * 1.4).sin();
    let mut c = if dk { mix(hex(0x20231f), hex(0x14181a), y) } else { mix(hex(0xdfe5d3), hex(0xb9c7a6), y) };
    let (day, night) = ([0x5f7d3a, 0x7a9a45, 0x97b45f, 0xb6cb85, 0x49672f, 0x86a552], [0x33431f, 0x43572a, 0x566d38, 0x2a3719, 0x65804a, 0x3a4c25]);
    for i in 0..6 {
        let f = i as f32;
        let (r0, w) = (0.62 + f * 0.165, 0.060 + 0.030 * (f * 2.3).sin().abs());
        let e = (d - r0).abs() - w;
        let a = (0.5 - e / (px * 1.8)).clamp(0., 1.);
        c = mix(c, [0., 0., 0.], (-(e.max(0.)) * 28.).exp() * 0.10 * (1. - a));
        let t = ((d - r0) / w * 0.5 + 0.5).clamp(0., 1.);
        c = mix(c, mix(hex(if dk { night[i] } else { day[i] }), if dk { [10., 14., 10.] } else { [250., 252., 236.] }, t * 0.26), a);
    }
    c
}

/// Little drawings from the days of sixteen dots by sixteen, for people who like it plain.
static DOTS: [[&str; 16]; 10] = [
    // our mark, a line that winds in on itself
    ["................", "......#####.....", "....##.....##...", "...#.........#..", "..#....###....#.", "..#..##...##..#.", ".#...#......#..#", ".#..#...##..#..#", ".#..#..#..#.#..#", ".#..#..#...#...#", ".#...#..##....#.", "..#...##.....#..", "..#.......###...", "...##...........", ".....#####......", "................"],
    ["................", "....#...#.......", ".....#...#......", "....#...#.......", "................", ".############...", ".#..........###.", ".#..........#..#", ".#..........#..#", ".#..........#..#", ".#..........###.", ".#..........#...", "..#........#....", "...########.....", "................", "##############.."],
    ["................", "................", "......####......", ".....#....#.....", "....#......###..", "..###.........#.", ".#.............#", "#..............#", "#..............#", ".#............#.", "..############..", "................", "...#...#...#....", "..#...#...#.....", "................", "................"],
    ["................", "................", "......#####.....", "....##.....#...#", "...#........#.##", "..#..#.......##.", ".#...........#..", "#............#..", ".#...........#..", "..#..........##.", "...#........#.##", "....##.....#...#", "......#####.....", "................", "................", "................"],
    [".......##.......", ".......##.......", "......#..#......", "......#..#......", ".....#....#.....", "######....######", ".#............#.", "..#..........#..", "...#........#...", "....#......#....", "....#..##..#....", "...#..#..#..#...", "...#.#....#.#...", "..#.#......#.#..", "..##........##..", "................"],
    ["................", "..............##", "............##.#", "..........##..#.", "........##...#..", "......##....#...", "....##..#...#...", "..##...#...#....", "##....#....#....", ".##..#....#.....", "...##.....#.....", "....#.#..#......", "....##.#.#......", "....#...##......", "................", "................"],
    ["................", "....####........", "..##....#.......", ".#.....#........", ".#....#.........", "#....#..........", "#....#..........", "#....#.........#", "#.....#.......#.", "#......##...##..", ".#.......###..#.", ".#............#.", "..##........##..", "....########....", "................", "................"],
    ["................", "..####..........", ".#....#.........", "#..##..#........", "#.#..#..########", "#..##..#.......#", ".#....#..#.#.##.", "..####....#.#...", "................", "................", "................", "................", "................", "................", "................", "................"],
    ["............###.", "..........##..#.", "........##....#.", ".......#.....#..", "......#...#..#..", ".....#...#...#..", ".....#..#...#...", ".....#.#...#....", "......#...#.....", ".....#.###......", "....#...........", "...#............", "..#.............", ".#..............", "................", "................"],
    ["................", "....##..........", "..##..##........", ".#......#.......", "#........#......", "#..####...#....#", ".##....#...####.", "........#.......", "....##..........", "..##..##........", ".#......#.......", "#........#......", "#..####...#....#", ".##....#...####.", "........#.......", "................"],
];
fn pixels(x: f32, y: f32, px: f32, dk: bool) -> V {
    let (ground, ink) = if dk { (hex(0x232326), hex(0x8b8b92)) } else { (hex(0xecebe8), hex(0x55555c)) };
    let dot = 0.0068; // one dot
    // rows leaning to the right, every other one moved half a step along
    let (u, v) = (x * 0.970 + y * 0.242, y * 0.970 - x * 0.242);
    let step = 0.176;
    let j = (v / step).floor();
    let sh = if j as i32 & 1 == 0 { 0. } else { step * 0.5 };
    let i = ((u + sh) / step).floor();
    let (a, b) = ((u + sh) / step - i, v / step - j);
    let (ii, jj) = (i as i32, j as i32);
    let k = (ii * 3 + jj * 7).rem_euclid(DOTS.len() as i32) as usize;
    // turned back upright inside of its cell
    let (cx, cy) = ((a - 0.5) * step, (b - 0.5) * step);
    let t = (hash(ii, jj) - 0.5) * 0.34 - 0.244;
    let (c, s) = (t.cos(), t.sin());
    let (gx, gy) = ((cx * c - cy * s) / dot + 8., (cx * s + cy * c) / dot + 8.);
    let at = |p: i32, q: i32| (0..16).contains(&p) && (0..16).contains(&q) && DOTS[k][q as usize].as_bytes()[p as usize] == b'#';
    // how much of this pixel is ink, soft by one pixel at the edges of the dots
    let e = (px / dot).clamp(0.02, 1.) * 0.5;
    let mut ink_on = 0.;
    let part = |g: f32, p: i32| ((g + e).min(p as f32 + 1.) - (g - e).max(p as f32)).max(0.) / (2. * e);
    for q in (gy - e).floor() as i32..=(gy + e).floor() as i32 {
        for p in (gx - e).floor() as i32..=(gx + e).floor() as i32 {
            if at(p, q) {
                ink_on += part(gx, p) * part(gy, q)
            }
        }
    }
    mix(ground, ink, ink_on)
}

pub struct Pic {
    pub id: &'static str,
    pub name: &'static str,
    /// Where it is, for the landscapes
    pub place: &'static str,
}
macro_rules! land {
    ($id:literal, $name:literal, $place:literal) => {
        (Pic { id: $id, name: $name, place: $place }, crate::gfx::outside!(concat!("../assets/wallpapers/", $id, ".heic")), [crate::gfx::outside!(concat!("../assets/wallpapers/", $id, "-day.jpg")), crate::gfx::outside!(concat!("../assets/wallpapers/", $id, "-night.jpg"))])
    };
}
/// Art: one piece for each of the places, abstract, and what a look starts with
pub static ART: &[(Pic, &[u8], [&[u8]; 2])] = &[
    land!("art-blades", "Blades", ""),
    land!("art-golden-gate", "Golden Gate", ""),
    land!("art-tahoe", "Tahoe", ""),
    land!("art-sequoia", "Sequoia", ""),
    land!("art-sonoma", "Sonoma", ""),
    land!("art-ventura", "Ventura", ""),
    land!("art-monterey", "Monterey", ""),
    land!("art-big-sur", "Big Sur", ""),
];
/// Landscapes: the real place a look is named after, the file, and small copies for lists
pub static LAND: &[(Pic, &[u8], [&[u8]; 2])] = &[
    land!("golden-gate", "Golden Gate", "San Francisco"),
    land!("lake-tahoe", "Lake Tahoe", "Sierra Nevada"),
    land!("sequoia", "Sequoia Grove", "Sequoia National Park"),
    land!("sonoma", "Sonoma Hills", "Sonoma County"),
    land!("ventura", "Ventura Pier", "Ventura"),
    land!("monterey", "Monterey Bay", "Monterey"),
    land!("big-sur", "Big Sur Coast", "Big Sur"),
    land!("catalina", "Catalina Island", "Channel Islands"),
    land!("mojave", "Mojave Dunes", "Mojave Desert"),
    land!("high-sierra", "High Sierra", "Sierra Nevada"),
    land!("sierra", "Sierra Peaks", "Eastern Sierra"),
    land!("el-capitan", "El Capitan", "Yosemite Valley"),
    land!("yosemite", "Half Dome", "Yosemite Valley"),
    land!("mavericks", "Mavericks Wave", "Half Moon Bay"),
];
type Scene = fn(f32, f32, f32, bool) -> V;
pub static DRAWN: &[(Pic, Scene)] = &[
    (Pic { id: "dots", name: "Sixteen Dots", place: "" }, pixels),
    (Pic { id: "span", name: "Span", place: "" }, golden),
    (Pic { id: "still-water", name: "Still Water", place: "" }, tahoe),
    (Pic { id: "shafts", name: "Shafts", place: "" }, sequoia),
    (Pic { id: "folds", name: "Folds", place: "" }, sonoma),
    (Pic { id: "swell", name: "Swell", place: "" }, ventura),
    (Pic { id: "silk", name: "Silk", place: "" }, silk),
    (Pic { id: "beams", name: "Beams", place: "" }, beams),
    (Pic { id: "aurora", name: "Aurora", place: "" }, aurora),
    (Pic { id: "plasma", name: "Paper Planes", place: "" }, plasma),
    (Pic { id: "gnome", name: "Petals", place: "" }, gnome),
    (Pic { id: "dew", name: "Dew", place: "" }, dew),
    (Pic { id: "ribbons", name: "Ribbons", place: "" }, ribbons),
];
pub fn find(id: &str) -> Option<&'static Pic> {
    ART.iter().chain(LAND).map(|l| &l.0).chain(DRAWN.iter().map(|d| &d.0)).find(|p| p.id == id)
}
/// What a saved wallpaper means: a built-in picture and whether it is the dark one. None for a file.
/// "Tahoe:dark" is a look's own picture, "scene:silk" follows light and dark mode, "scene:silk:dark" doesn't.
pub fn built_in(key: &str, dark: bool) -> Option<(&'static str, bool)> {
    let (a, b) = key.split_once(':')?;
    if a == "scene" {
        let (id, m) = b.split_once(':').map_or((b, None), |(i, m)| (i, Some(m == "dark")));
        return Some((find(id)?.id, m.unwrap_or(dark)));
    }
    Some((find(Look::from_id(a)?.scene())?.id, b == "dark"))
}
/// The picture in use, as a file or a built-in one ready for `built_in`.
pub fn in_use(c: &crate::config::Config, dark: bool) -> String {
    let heic = |p: &str| [".heic", ".heif"].iter().any(|x| p.to_lowercase().ends_with(x));
    let m = if dark { "dark" } else { "light" };
    match c.mod_wallpaper.as_ref().or(c.wall()).map(|p| match crate::pictures::wall(p, dark) {
        Some(f) => f.to_string_lossy().into_owned(),
        None => p.clone(),
    }) {
        // dynamic HEIC files carry separate day and night pictures
        Some(p) if heic(&p) => format!("heic-{m}|{p}"),
        Some(p) => match built_in(&p, dark) {
            Some((id, d)) => format!("scene:{id}:{}", if d { "dark" } else { "light" }),
            None => p,
        },
        None => format!("scene:{}:{m}", c.look.scene()),
    }
}
pub fn render(look: Look, dark: bool, w: u32, h: u32) -> Pixmap {
    draw(look.scene(), dark, w, h)
}
pub fn draw(id: &str, dark: bool, w: u32, h: u32) -> Pixmap {
    // the pictures stay outside of our sealed apps, and there is only one copy of them
    #[cfg(target_arch = "wasm32")]
    return crate::guest::pixels("scene", &format!("{id} {dark} {w} {h}")).unwrap_or_else(|| Pixmap::new(w.max(1), h.max(1)).unwrap());
    #[cfg(not(target_arch = "wasm32"))]
    paint(id, dark, w, h)
}
#[cfg(not(target_arch = "wasm32"))]
fn paint(id: &str, dark: bool, w: u32, h: u32) -> Pixmap {
    let Some(l) = ART.iter().chain(LAND).find(|l| l.0.id == id) else { return code(DRAWN.iter().find(|d| d.0.id == id).map_or(silk, |d| d.1), dark, w, h) };
    // small ones come from the small copy, which reads in a moment
    let small = w <= 640;
    let p = if small { crate::gfx::decode(l.2[dark as usize], 640) } else { crate::heic::load(l.1, dark) };
    let Some(p) = p.or_else(|| crate::gfx::decode(l.2[dark as usize], 640)) else { return Pixmap::new(w.max(1), h.max(1)).unwrap() };
    let mut c = crate::gfx::Canvas::new(w.max(1), h.max(1), 1.);
    c.cover(&p, crate::gfx::r(0., 0., w as f32, h as f32), 0.);
    c.px
}
fn code(f: Scene, dark: bool, w: u32, h: u32) -> Pixmap {
    let mut p = Pixmap::new(w.max(1), h.max(1)).unwrap();
    let n = std::thread::available_parallelism().map_or(4, |v| v.get()).min(16);
    let rows = (h as usize).div_ceil(n * 4).max(1);
    // Scenes are composed for 16:9; other shapes crop around the centre.
    let (hf, wf) = (h as f32, w as f32);
    let unit = hf.max(wf * 9. / 16.);
    let (ox, oy) = ((unit * 16. / 9. - wf) / 2., (unit - hf) / 2.);
    let chunks: Vec<_> = p.data_mut().chunks_mut(rows * w as usize * 4).enumerate().collect();
    let q = std::sync::Mutex::new(chunks);
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| loop {
                let Some((ci, ch)) = q.lock().unwrap().pop() else { break };
                for (j, row) in ch.chunks_mut(w as usize * 4).enumerate() {
                    let yy = ci * rows + j;
                    let y = (yy as f32 + 0.5 + oy) / unit;
                    for (i, o) in row.chunks_exact_mut(4).enumerate() {
                        let x = (i as f32 + 0.5 + ox) / unit;
                        let c = f(x, y, 1. / unit, dark);
                        let dn = hash(i as i32, yy as i32) - 0.5; // dither against banding
                        for k in 0..3 {
                            o[k] = (c[k] + dn * 1.6 + 0.5).clamp(0., 255.) as u8
                        }
                        o[3] = 255;
                    }
                }
            });
        }
    });
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_look_has_a_picture() {
        for l in Look::ALL {
            assert!(find(l.scene()).is_some(), "{l:?}");
        }
        assert_eq!(built_in("Tahoe:dark", false), Some(("art-tahoe", true)));
        assert_eq!(built_in("scene:silk", true), Some(("silk", true)));
        assert_eq!(built_in("scene:silk:light", true), Some(("silk", false)));
        assert_eq!(built_in("C:\\Pictures\\a.png", true), None);
        assert_eq!(built_in("scene:nothing", true), None);
    }
    #[test]
    fn landscapes_open_by_day_and_by_night() {
        for l in ART.iter().chain(LAND) {
            let (a, b) = (draw(l.0.id, false, 960, 540), draw(l.0.id, true, 960, 540));
            let m = |p: &Pixmap| p.data().iter().step_by(97).map(|v| *v as f32).sum::<f32>();
            assert!(m(&a) > m(&b) * 1.2, "{}: the night picture should be darker", l.0.id);
        }
    }
}
