//! The sound of the film: every clip that is heard at a moment, mixed into two channels.
use super::*;

pub type Pair = [f32; 2];
pub fn loud(db: f32) -> f32 { if db <= -59. { 0. } else { 10f32.powf(db / 20.) } }
/// Reads the sound of one file at any place between its samples.
struct Tape<'a> { src: &'a mut dyn Source, m: &'a Media, had: Vec<(u32, Option<Arc<Vec<Pair>>>)> }
impl Tape<'_> {
    fn one(&mut self, i: i64) -> Pair {
        if i < 0 { return [0.; 2] }
        let (s, k) = ((i / RATE as i64) as u32, (i % RATE as i64) as usize);
        let at = match self.had.iter().position(|h| h.0 == s) {
            Some(p) => p,
            None => { let b = self.src.second(self.m, s); if self.had.len() > 3 { self.had.remove(0); } self.had.push((s, b)); self.had.len() - 1 }
        };
        self.had[at].1.as_ref().and_then(|b| b.get(k)).copied().unwrap_or([0.; 2])
    }
    fn at(&mut self, x: f64) -> Pair {
        let i = x.floor();
        let f = (x - i) as f32;
        let a = self.one(i as i64);
        if f < 1e-4 { return a }
        let b = self.one(i as i64 + 1);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }
}
/// What a clip sounds like by itself, from `s0` samples after its start.
fn raw(c: &Clip, m: &Media, s0: i64, n: usize, src: &mut dyn Source) -> Vec<Pair> {
    let mut t = Tape { src, m, had: vec![] };
    let (rate, sp) = (RATE as f64, c.speed as f64);
    let all = (c.len * rate) as i64;
    let first = c.from * rate;
    let place = |s: f64| if c.back { first + (all as f64 - s) * sp } else { first + s * sp };
    if c.pitch && (sp - 1.).abs() > 0.01 {
        // short pieces that each run as fast as they were recorded, laid over each other
        const G: i64 = 2400;
        let w: Vec<f32> = (0..2 * G).map(|i| 0.5 - 0.5 * (i as f32 / (2 * G) as f32 * std::f32::consts::TAU).cos()).collect();
        let dir = if c.back { -1. } else { 1. };
        return (0..n as i64).map(|i| {
            let s = s0 + i;
            if s < 0 || s >= all { return [0.; 2] }
            let g = s.div_euclid(G);
            let mut o = [0f32; 2];
            for k in [g - 1, g] { let u = s - k * G; let v = t.at(place(((k + 1) * G) as f64) + (u - G) as f64 * dir); let w = w[u as usize]; o[0] += v[0] * w; o[1] += v[1] * w }
            o
        }).collect()
    }
    (0..n as i64).map(|i| { let s = s0 + i; if s < 0 || s >= all { [0.; 2] } else { t.at(place(s as f64)) } }).collect()
}
/// Low, middle and high tones, louder or quieter.
struct Shelf { b: [f32; 3], a: [f32; 2], z: [[f32; 2]; 2] }
impl Shelf {
    fn new(kind: u8, hz: f32, db: f32) -> Shelf {
        let a = 10f32.powf(db / 40.);
        let w = std::f32::consts::TAU * hz / RATE as f32;
        let (s, c) = w.sin_cos();
        let (b, d): ([f32; 3], [f32; 3]) = if kind == 1 {
            let al = s / (2. * 0.7);
            ([1. + al * a, -2. * c, 1. - al * a], [1. + al / a, -2. * c, 1. - al / a])
        } else {
            let al = s / 2. * 2f32.sqrt();
            let q = 2. * a.sqrt() * al;
            let g = if kind == 0 { 1. } else { -1. };
            ([a * ((a + 1.) - g * (a - 1.) * c + q), g * 2. * a * ((a - 1.) - g * (a + 1.) * c), a * ((a + 1.) - g * (a - 1.) * c - q)], [(a + 1.) + g * (a - 1.) * c + q, g * -2. * ((a - 1.) + g * (a + 1.) * c), (a + 1.) + g * (a - 1.) * c - q])
        };
        Shelf { b: b.map(|v| v / d[0]), a: [d[1] / d[0], d[2] / d[0]], z: [[0.; 2]; 2] }
    }
    fn run(&mut self, l: &mut [Pair]) {
        for p in l { for i in 0..2 { let x = p[i]; let y = self.b[0] * x + self.z[i][0]; self.z[i][0] = self.b[1] * x - self.a[0] * y + self.z[i][1]; self.z[i][1] = self.b[2] * x - self.a[1] * y; p[i] = y } }
    }
}
/// Which clips are heard between two moments, with how loud their lane is.
fn heard(p: &Project, a: f64, b: f64) -> Vec<(&Clip, &Media, f32)> {
    let solo = p.video.iter().chain(&p.audio).any(|l| l.solo);
    p.video.iter().chain(&p.audio).filter(|l| if solo { l.solo } else { !l.off }).flat_map(|l| l.clips.iter().map(move |c| (c, l.vol))).filter(|(c, _)| !c.off && !c.mute && !c.apart && !c.hold && c.at < b && c.end() > a).filter_map(|(c, v)| { let m = p.med(c.media()?)?; m.sound.then_some((c, m, v)) }).collect()
}
fn lay(l: &[(&Clip, &Media, f32)], from: i64, n: usize, src: &mut dyn Source) -> Vec<Pair> {
    let mut o = vec![[0f32; 2]; n];
    for (c, m, lane) in l {
        let s0 = from - (c.at * RATE as f64).round() as i64;
        let tone = c.tone.iter().any(|t| t.abs() > 0.05);
        // the filters need a moment before they are right
        let pre = if tone { 2400 } else { 0 };
        let mut v = raw(c, m, s0 - pre as i64, n + pre, src);
        if tone { for (k, hz) in [(0u8, 180.), (1, 1400.), (2, 5200.)] { if c.tone[k as usize].abs() > 0.05 { Shelf::new(k, hz, c.tone[k as usize]).run(&mut v) } } }
        let steady = !c.moves(5);
        let g0 = loud(c.vol + lane);
        // a clip that begins or ends in the middle of a sound would click
        let least = 0.004f64;
        let (fi, fo) = ((c.fade.0 as f64).max(least), (c.fade.1 as f64).max(least));
        let (pl, pr) = ((1. - c.pan).min(1.), (1. + c.pan).min(1.));
        for (i, (o, v)) in o.iter_mut().zip(&v[pre..]).enumerate() {
            let t = (s0 + i as i64) as f64 / RATE as f64;
            if t < 0. || t >= c.len { continue }
            let f = (t / fi).min((c.len - t) / fo).clamp(0., 1.) as f32;
            let g = if steady { g0 } else { loud(c.val(5, t) + lane) } * (f * std::f32::consts::FRAC_PI_2).sin();
            o[0] += v[0] * g * pl;
            o[1] += v[1] * g * pr
        }
    }
    o
}
/// `n` pairs of the film's sound, from sample `from` on.
pub fn mix(p: &Project, from: i64, n: usize, src: &mut dyn Source) -> Vec<Pair> {
    let r = RATE as f64;
    let l = heard(p, from as f64 / r, (from + n as i64) as f64 / r);
    let (back, front): (Vec<_>, Vec<_>) = l.into_iter().partition(|c| c.0.duck);
    let mut o = lay(&front, from, n, src);
    if !back.is_empty() {
        let mut b = lay(&back, from, n, src);
        // how much is said, a little before and after: the music goes down before the first word
        const STEP: usize = 960;
        let (pre, post) = (24 * STEP, 14 * STEP);
        let wide = heard(p, (from - pre as i64) as f64 / r, (from + (n + post) as i64) as f64 / r).into_iter().filter(|c| !c.0.duck).collect::<Vec<_>>();
        if !wide.is_empty() {
            // on a grid of its own, so that the pieces fit together
            let g0 = (from - pre as i64).div_euclid(STEP as i64) * STEP as i64;
            let v = lay(&wide, g0, n + pre + post + STEP, src);
            let say: Vec<f32> = v.chunks(STEP).map(|c| { let e = (c.iter().step_by(4).map(|x| x[0] * x[0] + x[1] * x[1]).sum::<f32>() / (c.len() as f32 / 2.)).sqrt(); (e / 0.035).clamp(0., 1.) }).collect();
            let near = |i: i64| (-20..=12i64).map(|k| say.get((i + k).max(0) as usize).copied().unwrap_or(0.) * (1. - (k as f32 / 21.).abs()).sqrt()).fold(0f32, f32::max);
            let calm: Vec<f32> = (0..say.len() as i64 + 1).map(near).collect();
            for (i, b) in b.iter_mut().enumerate() {
                let x = (from + i as i64 - g0) as usize;
                let (a, f) = (x / STEP, (x % STEP) as f32 / STEP as f32);
                let (u, w) = (calm.get(a).copied().unwrap_or(0.), calm.get(a + 1).copied().unwrap_or(0.));
                let d = 1. - (u + (w - u) * f) * 0.76;
                b[0] *= d;
                b[1] *= d
            }
        }
        for (o, b) in o.iter_mut().zip(b) { o[0] += b[0]; o[1] += b[1] }
    }
    let g = loud(p.vol);
    for s in o.iter_mut().flatten() { let x = *s * g; *s = if x.abs() > 0.8 { x.signum() * (0.8 + 0.2 * (1. - (-(x.abs() - 0.8) * 5.).exp())) } else { x } }
    o
}
