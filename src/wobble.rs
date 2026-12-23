//! Windows made of jelly: a sheet of 16 points on springs, and a picture bent over it.
use crate::gfx::R;

/// Points across and down.
const N: usize = 4;
/// Pieces the sheet is drawn in, each way.
const CELLS: usize = 18;
pub struct Sheet {
    p: [(f32, f32); N * N],
    v: [(f32, f32); N * N],
    /// Where it is held, 0 to 1 across the window
    grab: (f32, f32),
    pub held: bool,
    /// 0 stiff to 1 very soft
    soft: f32,
}
impl Sheet {
    pub fn new(q: R, grab: (f32, f32), soft: f32) -> Sheet {
        let mut s = Sheet { p: [(0., 0.); N * N], v: [(0., 0.); N * N], grab: (grab.0.clamp(0., 1.), grab.1.clamp(0., 1.)), held: true, soft: soft.clamp(0., 1.) };
        for i in 0..N * N {
            s.p[i] = Self::rest(q, i)
        }
        s
    }
    fn rest(q: R, i: usize) -> (f32, f32) {
        (q.x + q.w * (i % N) as f32 / (N - 1) as f32, q.y + q.h * (i / N) as f32 / (N - 1) as f32)
    }
    /// Moves on by `dt` seconds towards a window at `q`. True once it lies still.
    pub fn step(&mut self, q: R, dt: f32) -> bool {
        let steps = (dt.min(0.05) / 0.004).ceil().max(1.);
        let h = dt.min(0.05) / steps;
        for _ in 0..steps as usize {
            let was = self.p;
            for i in 0..N * N {
                let u = ((i % N) as f32 / (N - 1) as f32, (i / N) as f32 / (N - 1) as f32);
                let d = ((u.0 - self.grab.0).hypot(u.1 - self.grab.1) / 1.1).min(1.);
                // what is held follows the hand, the far end trails
                let far = if self.held { d * d * (3. - 2. * d) } else { 0.75 };
                let k = 2200. + (150. - 90. * self.soft - 2200.) * far;
                let damp = 2. * k.sqrt() * (0.85 + (0.30 - 0.12 * self.soft - 0.85) * far);
                let t = Self::rest(q, i);
                let mut f = (k * (t.0 - was[i].0), k * (t.1 - was[i].1));
                // neighbours pull each other along, which keeps the sheet smooth
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (x, y) = ((i % N) as i32 + dx, (i / N) as i32 + dy);
                    if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
                        let j = (y * N as i32 + x) as usize;
                        let tj = Self::rest(q, j);
                        f.0 += 45. * ((was[j].0 - tj.0) - (was[i].0 - t.0));
                        f.1 += 45. * ((was[j].1 - tj.1) - (was[i].1 - t.1))
                    }
                }
                self.v[i].0 += (f.0 - damp * self.v[i].0) * h;
                self.v[i].1 += (f.1 - damp * self.v[i].1) * h
            }
            for i in 0..N * N {
                self.p[i].0 += self.v[i].0 * h;
                self.p[i].1 += self.v[i].1 * h
            }
        }
        if self.held {
            // the hand never loses its spot
            let (g, a) = (self.at(self.grab.0, self.grab.1), (q.x + q.w * self.grab.0, q.y + q.h * self.grab.1));
            let e = (a.0 - g.0, a.1 - g.1);
            for i in 0..N * N {
                let u = ((i % N) as f32 / (N - 1) as f32, (i / N) as f32 / (N - 1) as f32);
                let k = 1. - ((u.0 - self.grab.0).hypot(u.1 - self.grab.1) / 1.3).min(1.);
                self.p[i].0 += e.0 * k;
                self.p[i].1 += e.1 * k
            }
        }
        (0..N * N).all(|i| {
            let t = Self::rest(q, i);
            (self.p[i].0 - t.0).abs() + (self.p[i].1 - t.1).abs() < 0.7 && self.v[i].0.abs() + self.v[i].1.abs() < 12.
        })
    }
    /// Keeps every point within `m` of where it belongs.
    pub fn within(&mut self, q: R, m: f32) {
        for i in 0..N * N {
            let t = Self::rest(q, i);
            self.p[i] = (self.p[i].0.clamp(t.0 - m, t.0 + m), self.p[i].1.clamp(t.1 - m, t.1 + m))
        }
    }
    /// The spot of the sheet that belongs to `u`, `v` of the window. Slightly outside is fine.
    pub fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let b = |t: f32| {
            let o = 1. - t;
            [o * o * o, 3. * o * o * t, 3. * o * t * t, t * t * t]
        };
        let (bu, bv) = (b(u), b(v));
        let mut o = (0., 0.);
        for i in 0..N * N {
            let k = bu[i % N] * bv[i / N];
            o.0 += k * self.p[i].0;
            o.1 += k * self.p[i].1
        }
        o
    }
}
/// A picture with colors multiplied by their opacity.
pub struct Pic<'a> {
    pub px: &'a [u32],
    pub w: usize,
    pub h: usize,
}
fn mix(a: u32, b: u32, t: u32) -> u32 {
    let rb = (((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8) & 0xff00ff;
    let ag = (((a >> 8) & 0xff00ff) * (256 - t) + ((b >> 8) & 0xff00ff) * t) & 0xff00ff00;
    rb | ag
}
impl Pic<'_> {
    /// `x` and `y` in 1/65536 of a pixel
    #[inline]
    fn get(&self, x: i32, y: i32) -> u32 {
        let (x0, y0) = (x >> 16, y >> 16);
        let cl = |v: i32, m: usize| v.clamp(0, m as i32 - 1) as usize;
        let (fx, fy) = ((x >> 8) as u32 & 255, (y >> 8) as u32 & 255);
        let (a, b) = (cl(y0, self.h) * self.w, cl(y0 + 1, self.h) * self.w);
        let (l, r) = (cl(x0, self.w), cl(x0 + 1, self.w));
        if fx | fy == 0 {
            return self.px[a + l];
        }
        mix(mix(self.px[a + l], self.px[a + r], fx), mix(self.px[b + l], self.px[b + r], fx), fy)
    }
}
/// Bends `pic` over the sheet. It covers the window and `pad` pixels around it, for a shadow. `out` is `w` wide and
/// its corner lies at `at`.
pub fn paint(s: &Sheet, pic: &Pic, q: R, pad: f32, out: &mut [u32], w: usize, at: (f32, f32)) {
    let h = out.len() / w;
    let mut grid = [[(0f32, 0f32, 0f32, 0f32); CELLS + 1]; CELLS + 1];
    for (j, row) in grid.iter_mut().enumerate() {
        for (i, g) in row.iter_mut().enumerate() {
            let (a, b) = (i as f32 / CELLS as f32, j as f32 / CELLS as f32);
            let (x, y) = (a * pic.w as f32, b * pic.h as f32);
            let p = s.at((x - pad) / q.w, (y - pad) / q.h);
            *g = (p.0 - at.0, p.1 - at.1, x, y)
        }
    }
    let grid = &grid;
    let parts = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4);
    let rows = h.div_ceil(parts);
    std::thread::scope(|sc| {
        for (n, band) in out.chunks_mut(rows * w).enumerate() {
            sc.spawn(move || {
                band.fill(0);
                let (y0, y1) = (n * rows, n * rows + band.len() / w);
                for j in 0..CELLS {
                    for i in 0..CELLS {
                        let (a, b, c, d) = (grid[j][i], grid[j][i + 1], grid[j + 1][i], grid[j + 1][i + 1]);
                        triangle([a, b, c], pic, band, w, y0, y1);
                        triangle([b, d, c], pic, band, w, y0, y1)
                    }
                }
            });
        }
    })
}
fn triangle(t: [(f32, f32, f32, f32); 3], pic: &Pic, out: &mut [u32], w: usize, y0: usize, y1: usize) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
    if area.abs() < 0.01 {
        return;
    }
    let lo = a.1.min(b.1).min(c.1).ceil().max(y0 as f32) as usize;
    let hi = a.1.max(b.1).max(c.1).ceil().clamp(0., y1 as f32) as usize;
    // how much the picture moves per pixel
    let g = |k: fn(&(f32, f32, f32, f32)) -> f32| {
        let (p, q, r) = (k(&a), k(&b), k(&c));
        (((q - p) * (c.1 - a.1) - (r - p) * (b.1 - a.1)) / area, ((r - p) * (b.0 - a.0) - (q - p) * (c.0 - a.0)) / area, p)
    };
    let (u, v) = (g(|p| p.2), g(|p| p.3));
    for y in lo..hi {
        let fy = y as f32;
        let (mut l, mut r) = (f32::MAX, f32::MIN);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if (p.1 <= fy) != (q.1 <= fy) {
                // both neighbours work an edge out the same way, so nothing falls between them
                let (p, q) = if p.1 < q.1 { (p, q) } else { (q, p) };
                let x = p.0 + (q.0 - p.0) * (fy - p.1) / (q.1 - p.1);
                l = l.min(x);
                r = r.max(x)
            }
        }
        if l >= r {
            continue;
        }
        let (x0, x1) = (l.ceil().clamp(0., w as f32) as usize, r.ceil().clamp(0., w as f32) as usize);
        let (dx, dy) = (x0 as f32 - a.0, fy - a.1);
        let mut pu = ((u.2 + u.0 * dx + u.1 * dy) * 65536.) as i32;
        let mut pv = ((v.2 + v.0 * dx + v.1 * dy) * 65536.) as i32;
        let (su, sv) = ((u.0 * 65536.) as i32, (v.0 * 65536.) as i32);
        let o = (y - y0) * w;
        for p in &mut out[o + x0.min(x1)..o + x1] {
            *p = pic.get(pu, pv);
            pu += su;
            pv += sv
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::r;
    #[test]
    fn follows_the_hand_and_comes_to_rest() {
        let mut q = r(100., 100., 800., 600.);
        let mut s = Sheet::new(q, (0.5, 0.02), 0.6);
        assert!(s.step(q, 0.016));
        for _ in 0..12 {
            q.x += 40.;
            s.step(q, 0.016);
        }
        let (top, low) = (s.at(0.5, 0.), s.at(0.5, 1.));
        assert!((top.0 - (q.x + 400.)).abs() < 60., "the held edge is {} away", top.0 - q.x - 400.);
        assert!(top.0 - low.0 > 60., "the far edge only trails by {}", top.0 - low.0);
        s.held = false;
        let mut n = 0;
        let mut over: f32 = 0.;
        while !s.step(q, 0.016) {
            n += 1;
            over = over.max(s.at(0.5, 1.).0 - q.x - 400.);
            assert!(n < 200, "never comes to rest");
        }
        assert!(over > 4., "it should swing past, not only {over}");
        assert!(n < 110, "takes {n} pictures to calm down");
    }
    #[test]
    fn a_calm_sheet_shows_the_same_picture() {
        let (w, h) = (200usize, 120usize);
        let px: Vec<u32> = (0..w * h).map(|i| 0xff000000 | (i as u32 * 7919) & 0xffffff).collect();
        let q = r(30., 20., w as f32, h as f32);
        let s = Sheet::new(q, (0.5, 0.), 0.5);
        let mut out = vec![0; 300 * 200];
        paint(&s, &Pic { px: &px, w, h }, q, 0., &mut out, 300, (0., 0.));
        let mut same = 0usize;
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let (a, b) = (out[(y + 20) * 300 + x + 30], px[y * w + x]);
                same += (0..4).all(|k| ((a >> (k * 8) & 255) as i32 - (b >> (k * 8) & 255) as i32).abs() < 40) as usize
            }
        }
        assert!(same as f32 / ((w - 4) * (h - 4)) as f32 > 0.9, "{same}");
        // no holes between the pieces
        let holes: Vec<_> = (21..20 + h - 1).flat_map(|y| (31..30 + w - 1).map(move |x| (x, y))).filter(|(x, y)| out[y * 300 + x] >> 24 < 250).collect();
        assert!(holes.is_empty(), "{} {:?} {:x}", holes.len(), &holes[..holes.len().min(8)], out[holes[0].1 * 300 + holes[0].0]);
    }
    #[test]
    fn quick_enough_for_every_frame() {
        let (w, h) = (1200usize, 800usize);
        let px = vec![0xff336699u32; w * h];
        let q = r(100., 100., w as f32, h as f32);
        let mut s = Sheet::new(q, (0.5, 0.), 0.8);
        s.step(q.off(60., 30.), 0.03);
        let mut out = vec![0; 1400 * 1000];
        let t = std::time::Instant::now();
        for _ in 0..10 {
            paint(&s, &Pic { px: &px, w, h }, q, 0., &mut out, 1400, (0., 0.));
        }
        println!("{:?} each", t.elapsed() / 10);
        if let Some(d) = std::env::var_os("SS_WOBBLE") {
            let px: Vec<u32> = (0..w * h).map(|i| if ((i % w) / 50 + (i / w) / 50) % 2 == 0 { 0xff4a90d9 } else { 0xfff4f4f8 }).collect();
            let mut s = Sheet::new(q, (0.5, 0.), 0.8);
            for k in 0..10 {
                s.step(q.off(k as f32 * 9., k as f32 * 4.), 0.016);
            }
            paint(&s, &Pic { px: &px, w, h }, q, 0., &mut out, 1400, (0., 0.));
            let mut p = tiny_skia::Pixmap::new(1400, 1000).unwrap();
            for (d, s) in p.data_mut().chunks_exact_mut(4).zip(&out) {
                d.copy_from_slice(&[(s >> 16) as u8, (s >> 8) as u8, *s as u8, (s >> 24) as u8])
            }
            p.save_png(std::path::Path::new(&d).join("wobble.png")).unwrap()
        }
    }
}
