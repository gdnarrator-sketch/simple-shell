//! Moving wallpapers. The graphics card draws them; the processor can draw the same picture for
//! previews and for the glass above them.
use crate::gfx::Pixmap;

pub const ALL: [(&str, &str); 5] = [("Northern Lights", "Curtains of light over a still night"), ("Tides", "Slow waves under a low sun"), ("Embers", "Sparks rising in the dark"), ("Drift", "Soft colors folding into each other"), ("Rain on Glass", "City lights through a wet window")];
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
/// A still from the scene, for previews and for the glass above it.
pub fn still(n: usize, t: f32, w: u32, h: u32) -> Pixmap {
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
"#;
