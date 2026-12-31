//! The weather on the Dock: drops that sit on its glass, bend what is behind them and run down; snow that gathers on
//! its edge and melts under the pointer. Only when it really rains or snows where somebody lives.
use crate::gfx::*;
use crate::ui::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fall { Rain, Snow }
/// What falls, and how much of it, from the number the weather service gives.
pub fn falls(code: u32) -> Option<(Fall, f32)> {
    Some(match code {
        51 | 56 => (Fall::Rain, 0.30),
        53 | 57 | 61 | 80 => (Fall::Rain, 0.45),
        55 | 63 | 66 | 81 => (Fall::Rain, 0.70),
        65 | 67 | 82 | 95..=99 => (Fall::Rain, 1.),
        71 | 77 | 85 => (Fall::Snow, 0.45),
        73 => (Fall::Snow, 0.7),
        75 | 86 => (Fall::Snow, 1.),
        _ => return None,
    })
}
/// For pictures and tests: SS_SKY=rain or snow.
pub fn posed() -> Option<(Fall, f32)> {
    #[cfg(target_arch = "wasm32")]
    return None;
    #[cfg(not(target_arch = "wasm32"))]
    { static P: std::sync::OnceLock<Option<(Fall, f32)>> = std::sync::OnceLock::new(); *P.get_or_init(|| match std::env::var("SS_SKY").as_deref() { Ok("rain") => Some((Fall::Rain, 1.)), Ok("snow") => Some((Fall::Snow, 1.)), _ => None }) }
}
#[derive(Clone, Copy)]
struct Bead { x: f32, y: f32, r: f32, to: f32, v: f32, wait: f32, trail: f32 }
#[derive(Clone, Copy)]
struct Flake { x: f32, y: f32, r: f32, v: f32, sway: f32 }
#[derive(Default)]
pub struct Sky {
    beads: Vec<Bead>,
    flakes: Vec<Flake>,
    /// How high the snow lies, every few points along the edge
    snow: Vec<f32>,
    t: f32,
    next: f32,
    seed: u32,
    last: Option<std::time::Instant>,
}
const STEP: f32 = 7.;
impl Sky {
    fn any(&mut self) -> f32 {
        self.seed = (self.seed | 1).wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn dry(&mut self) { *self = Sky { seed: self.seed, ..Default::default() } }
    /// Draws it on the Dock: snow before its icons, rain after them.
    pub fn draw(&mut self, ui: &mut Ui, q: R, rad: f32, fall: Fall, much: f32, icons: &[(f32, f32, f32)]) {
        // time that went by, but never more than a moment: after a pause it goes on where it was
        let now = std::time::Instant::now();
        let dt = self.last.replace(now).map_or(0.016, |l| (now - l).as_secs_f32().min(0.1));
        self.step(ui, q, rad, fall, much, dt, icons);
        ui.m.blink = true
    }
    pub fn step(&mut self, ui: &mut Ui, q: R, rad: f32, fall: Fall, much: f32, dt: f32, icons: &[(f32, f32, f32)]) {
        self.t += dt;
        match fall { Fall::Rain => self.rain(ui, q, rad, much, dt, icons), Fall::Snow => self.snowing(ui, q, rad, much, dt) }
    }
    /// Drops gather, let go and run. Tells whether any is on its way.
    fn run(&mut self, q: R, rad: f32, much: f32, dt: f32) -> bool {
        self.snow.clear();
        self.flakes.clear();
        let most = (q.w / 26. * much).clamp(5., 46.) as usize;
        self.next -= dt;
        if self.next <= 0. && self.beads.iter().filter(|b| b.to > 1.6).count() < most {
            // it fills up quickly, and then drops come one by one
            let full = self.beads.len() * 10 > most * 7;
            self.next = if full { 0.7 + 2.4 * self.any() } else { 0.10 + 0.5 * self.any() } / much.max(0.2);
            let big = self.any();
            let (x, y) = (q.x + rad * 0.6 + self.any() * (q.w - rad * 1.2), q.y + 5. + self.any() * (q.h - 16.));
            let (to, wait) = (1.7 + big * big * 3.8, 1.5 + self.any() * 9.);
            // two drops never sit in each other
            if !self.beads.iter().any(|b| (b.x - x).hypot(b.y - y) < b.to + to + 1.5) { self.beads.push(Bead { x, y, r: 0., to, v: 0., wait, trail: 0. }) }
        }
        let (mut moving, mut left) = (false, vec![]);
        for b in &mut self.beads {
            if (b.to - b.r).abs() > 0.03 { b.r += (b.to - b.r) * (1. - (-14. * dt).exp()); moving = true }
            b.wait -= dt;
            if b.wait > 0. { continue }
            if b.to < 1.6 { b.to = 0.; continue }
            // it lets go, slowly at first, and grows thinner as it leaves a trail
            moving = true;
            b.v = (b.v + 46. * dt).min(16. + b.to * 13.);
            let s = b.v * dt;
            b.y += s;
            b.trail += s;
            if b.trail > 5. + b.to { b.trail = 0.; b.to *= 0.94; left.push(Bead { x: b.x, y: b.y - b.r * 1.7, r: 0.4, to: 0.9 + b.to * 0.12, v: 0., wait: 1.2, trail: 0. }) }
        }
        // what runs into a drop takes it along
        for i in 0..self.beads.len() {
            let a = self.beads[i];
            if a.v <= 0. { continue }
            for j in 0..self.beads.len() {
                let b = self.beads[j];
                if i != j && b.v <= 0. && b.to > 0. && (a.x - b.x).hypot(a.y - b.y) < a.r + b.r { self.beads[i].to = (a.to.powi(3) + b.to.powi(3)).cbrt().min(6.); self.beads[j].to = 0.; self.beads[j].r = 0. }
            }
        }
        self.beads.extend(left);
        self.beads.retain(|b| b.y < q.bottom() - 2. && b.x > q.x + 4. && b.x < q.right() - 4. && (b.to > 0. || b.r > 0.15));
        moving
    }
    fn rain(&mut self, ui: &mut Ui, q: R, rad: f32, much: f32, dt: f32, icons: &[(f32, f32, f32)]) {
        let moving = self.run(q, rad, much, dt);
        let bd = ui.bd.clone();
        let g = Glass { tint: Col::WHITE.a(0.10), lens: 0.55, rim: 0.7, sat: 1.15, frost: 0., side: 0.35 };
        for b in &self.beads {
            if b.r < 0.35 { continue }
            let long = 1. + (b.v / 90.).min(0.35);
            let o = R::center(b.x, b.y, b.r * 2., b.r * 2. * long);
            if b.r < 1.4 { ui.c.circle(b.x, b.y, b.r, Col::WHITE.a(0.30)); continue }
            ui.c.shadow(o, b.r, 2.2, 0.8, Col::BLACK.a(0.26));
            // on the glass it bends what is behind; an icon under it only gets lighter and darker
            if !icons.iter().any(|i| (i.0 - b.x).abs() < i.2 / 2. + b.r && (i.1 - b.y).abs() < i.2 / 2. + b.r) { ui.c.glass(o, b.r, &bd, g) }
            ui.c.rr_grad(o, b.r, Col::BLACK.a(0.16), Col::WHITE.a(0.34), false);
            ui.c.stroke(o, b.r, 0.5, Col::WHITE.a(0.30));
            // light through a drop falls on its far side
            ui.c.circle(b.x - b.r * 0.32, b.y - b.r * 0.36 * long, (b.r * 0.20).max(0.45), Col::WHITE.a(0.88));
            if b.r > 2.4 { ui.c.circle(b.x + b.r * 0.30, b.y + b.r * 0.42 * long, b.r * 0.30, Col::WHITE.a(0.16)) }
        }
        if moving { ui.m.pace = ui.m.pace.min(0.04) } else if ui.m.pace >= 0.24 { ui.m.pace = 0.35 }
    }
    fn snowing(&mut self, ui: &mut Ui, q: R, rad: f32, much: f32, dt: f32) {
        self.beads.clear();
        let n = ((q.w - rad) / STEP).max(2.) as usize;
        if self.snow.len() != n { self.snow = vec![0.; n] }
        let (x0, m) = (q.x + rad * 0.5, ui.i.mouse);
        let warm = ui.i.inside && (m.1 - q.y).abs() < 60.;
        // it falls, unevenly, and slides together where it is steep
        let high = 5.5 + 3. * much;
        for i in 0..n {
            let x = x0 + i as f32 * STEP;
            let full = high * (0.62 + 0.38 * (x * 0.021).sin() * (x * 0.0057 + 1.3).cos()) * ((i.min(n - 1 - i) as f32 + 0.6) / 4.).min(1.);
            let s = &mut self.snow[i];
            if warm && (m.0 - x).abs() < 46. { *s = (*s - dt * 14. * (1. - (m.0 - x).abs() / 46.)).max(0.) } else if *s < full { *s += dt * (0.05 + (full - *s) * 0.035) * much }
        }
        for i in 1..n { let d = self.snow[i] - self.snow[i - 1]; if d.abs() > 2.2 { let s = (d.abs() - 2.2) * 0.25 * d.signum(); self.snow[i] -= s; self.snow[i - 1] += s } }
        let most = (q.w / 46. * much).clamp(4., 34.) as usize;
        // it snows for a while, and whenever somebody is at the Dock; in between it only lies there
        let on = self.t % 100. < 25. || warm;
        if on && self.flakes.len() < most && self.any() < 0.35 { let f = Flake { x: q.x + self.any() * q.w, y: q.y - 74., r: 0.7 + self.any() * 1.3, v: 13. + self.any() * 15., sway: self.any() * 6.3 }; self.flakes.push(f) }
        let t = self.t;
        for f in &mut self.flakes {
            f.y += f.v * dt;
            let x = f.x + (t * 1.1 + f.sway).sin() * 5.;
            let a = ((f.y - (q.y - 74.)) / 26.).clamp(0., 1.) * 0.9;
            ui.c.circle(x, f.y, f.r, Col::WHITE.a(a))
        }
        self.flakes.retain(|f| f.y < q.y - 1.);
        if self.snow.iter().any(|s| *s > 0.25) {
            let top: Vec<(f32, f32)> = self.snow.iter().enumerate().map(|(i, s)| (x0 + i as f32 * STEP, q.y + 1.2 - s)).collect();
            // rounded between the points
            let mut l = vec![(x0 - 3., q.y + 1.8)];
            for w in top.windows(2) { l.push(w[0]); l.push(((w[0].0 + w[1].0) / 2., (w[0].1 + w[1].1) / 2. - 0.15)) }
            l.push(*top.last().unwrap());
            l.push((top.last().unwrap().0 + 3., q.y + 1.8));
            let low: Vec<(f32, f32)> = l.iter().map(|p| (p.0, p.1 + 0.9)).collect();
            ui.c.poly(&low, rgb(0xa9bfdc).a(0.85));
            ui.c.poly(&l, rgb(0xfbfdff))
        }
        if on || !self.flakes.is_empty() { ui.m.pace = ui.m.pace.min(0.05) } else if ui.m.pace >= 0.24 { ui.m.pace = 1. }
    }
}

/// A thin gray layer, thicker towards the top and the corners. The same every time, so it never flickers.
pub fn dust(n: u32) -> Pixmap {
    let mut p = Pixmap::new(n, n).unwrap();
    let mut s = 0x2545_f491u32;
    let mut any = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s >> 8) as f32 / (1u32 << 24) as f32 };
    let k = n as f32;
    let spots: Vec<(f32, f32, f32)> = (0..26).map(|_| (any() * k, any() * k, (0.05 + any() * 0.13) * k)).collect();
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32, y as f32);
            let film = 0.40 + 0.26 * (1. - fy / k) + 0.18 * ((fx / k - 0.5).abs() * 2.).powi(2);
            let cloud: f32 = spots.iter().map(|q| { let d = ((fx - q.0).powi(2) + (fy - q.1).powi(2)).sqrt() / q.2; (1. - d).max(0.) * 0.16 }).sum();
            let grain = (any() - 0.5) * 0.24 + if any() > 0.988 { 0.30 } else { 0. };
            let a = (film + cloud + grain).clamp(0., 0.92);
            let c = 0.72 + (any() - 0.5) * 0.16;
            let v = |c: f32| (c * a * 255.) as u8;
            p.pixels_mut()[(y * n + x) as usize] = tiny_skia::PremultipliedColorU8::from_rgba(v(c), v(c * 0.965), v(c * 0.90), (a * 255.) as u8).unwrap()
        }
    }
    p
}
/// Wipes with a soft finger at (`x`, `y`), from 0 to 1. Gives back how much of the dust is left.
pub fn wipe(p: &mut Pixmap, x: f32, y: f32, r: f32) -> f32 {
    let n = p.width() as f32;
    let (cx, cy, r) = (x * n, y * n, r * n);
    let w = p.width() as usize;
    let mut left = 0u64;
    for (i, c) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let d = ((i % w) as f32 - cx).hypot((i / w) as f32 - cy);
        if d < r { let k = ((d / r - 0.45) / 0.55).clamp(0., 1.); c.iter_mut().for_each(|v| *v = (*v as f32 * k) as u8) }
        left += c[3] as u64
    }
    left as f32 / (w * w) as f32 / 128.
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wiped_icon_gets_clean() {
        let mut p = dust(64);
        let all = wipe(&mut p, -9., -9., 0.1);
        assert!(all > 0.6);
        let mut left = all;
        for i in 0..12 { left = wipe(&mut p, 0.1 + 0.8 * ((i % 4) as f32 / 3.), 0.15 + 0.35 * (i / 4) as f32, 0.26) }
        assert!(left < all * 0.25, "{left} of {all}");
        assert!(p.data().chunks_exact(4).all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3]));
    }
    #[test]
    fn drops_gather_and_run() {
        let mut k = Sky::default();
        let q = r(0., 10., 400., 80.);
        let (mut most, mut low) = (0, 0.);
        for _ in 0..800 {
            k.run(q, 20., 1., 0.05);
            most = most.max(k.beads.len());
            for b in &k.beads { low = f32::max(low, b.y); assert!(b.y <= q.bottom() && b.r < 8.) }
        }
        assert!(most > 6 && low > 70., "{most} {low}")
    }
    #[test]
    fn only_wet_weather_falls() {
        assert!(falls(0).is_none() && falls(3).is_none() && falls(45).is_none());
        assert_eq!((falls(65).unwrap().0, falls(75).unwrap().0), (Fall::Rain, Fall::Snow));
    }
}
