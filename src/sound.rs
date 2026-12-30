//! SimpleOS's own sounds. They are made here out of plain math, so there is nothing to ship and nothing borrowed.
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Mutex, OnceLock};

const RATE: f32 = 44100.;
/// Every sound there is: a name, and what it is for.
pub const ALL: &[(&str, &str)] = &[
    ("boot", "Starting up"),
    ("send", "Message sent"),
    ("receive", "Message received"),
    ("info", "Notice"),
    ("warning", "Warning"),
    ("error", "Error"),
    ("question", "Question"),
    ("done", "Finished"),
    ("in", "Device connected"),
    ("out", "Device removed"),
    ("fail", "Device not recognized"),
    ("low", "Battery is low"),
    ("bin", "Trash emptied"),
    ("permission", "Permission asked"),
];
/// What an alarm or a timer can sound like. Each is one turn, and starts over until somebody stops it.
pub const RINGS: &[(&str, &str)] = &[("ripple", "Ripple"), ("sunup", "Sunup"), ("marimba", "Marimba"), ("lantern", "Lantern"), ("knock", "Knock"), ("beacon", "Beacon")];
struct Tape {
    l: Vec<f32>,
    r: Vec<f32>,
}
#[derive(Clone, Copy)]
enum Voice {
    /// Soft and long, like glass
    Bell,
    /// Short and wooden
    Wood,
    /// Breathes in and out
    Pad,
}
fn key(n: i32) -> f32 {
    440. * 2f32.powf((n - 69) as f32 / 12.)
}
impl Tape {
    fn new(sec: f32) -> Tape {
        let n = (sec * RATE) as usize;
        Tape { l: vec![0.; n], r: vec![0.; n] }
    }
    fn note(&mut self, at: f32, n: i32, amp: f32, len: f32, v: Voice, pan: f32) {
        let f = key(n);
        let parts: &[(f32, f32, f32)] = match v {
            Voice::Bell => &[(1., 1., 1.), (2.001, 0.32, 0.7), (3.01, 0.14, 0.45), (5.43, 0.05, 0.2)],
            Voice::Wood => &[(1., 1., 1.), (3.93, 0.28, 0.28), (9.2, 0.08, 0.1)],
            Voice::Pad => &[(0.997, 0.5, 1.), (1.003, 0.5, 1.), (2.002, 0.22, 0.8), (3.0, 0.09, 0.6), (4.01, 0.04, 0.5)],
        };
        let a = (at * RATE) as usize;
        let k = ((len * 3.2 * RATE) as usize).min(self.l.len().saturating_sub(a));
        let (pl, pr) = ((1. - pan).min(1.), (1. + pan).min(1.));
        for i in 0..k {
            let t = i as f32 / RATE;
            let mut s = 0.;
            for (m, g, d) in parts {
                if f * m > 15000. {
                    continue;
                }
                let e = match v {
                    Voice::Pad => (t / 0.35).min(1.).powi(2) * (-(t - 0.35).max(0.) / (len * d)).exp(),
                    _ => (t / 0.004).min(1.) * (-t / (len * d * 0.42)).exp(),
                };
                s += (TAU * f * m * t).sin() * g * e
            }
            self.l[a + i] += s * amp * pl;
            self.r[a + i] += s * amp * pr
        }
    }
    /// Air: noise through a filter whose middle moves from one pitch to another.
    fn air(&mut self, at: f32, len: f32, from: f32, to: f32, amp: f32, grain: bool) {
        let a = (at * RATE) as usize;
        let n = ((len * RATE) as usize).min(self.l.len().saturating_sub(a));
        let (mut x, mut low, mut band) = (0x1234567u32, 0f32, 0f32);
        let mut g = 1.;
        for i in 0..n {
            let t = i as f32 / n as f32;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let w = x as f32 / u32::MAX as f32 * 2. - 1.;
            let f = 2. * (std::f32::consts::PI * (from * (to / from).powf(t)) / RATE).sin();
            low += f * band;
            let high = w - low - 0.7 * band;
            band += f * high;
            // crumpling is many small creases
            if grain && i % 330 == 0 {
                g = (x >> 9 & 1023) as f32 / 1023.;
                g *= g
            }
            let s = band * amp * (std::f32::consts::PI * t).sin() * if grain { g } else { 1. };
            self.l[a + i] += s * (1. - t * 0.3);
            self.r[a + i] += s * (0.7 + t * 0.3)
        }
    }
    /// A small room around it, and an even loudness.
    fn finish(mut self, wet: f32, peak: f32) -> Vec<u8> {
        let n = self.l.len();
        for (b, ds) in [(&mut self.l, [1557, 1617, 1491, 1422]), (&mut self.r, [1580, 1640, 1514, 1445])] {
            let dry = b.clone();
            let mut out = vec![0f32; n];
            for d in ds {
                let (mut line, mut soft) = (vec![0f32; d], 0f32);
                for i in 0..n {
                    let y = line[i % d];
                    soft = y * 0.6 + soft * 0.4;
                    line[i % d] = dry[i] + soft * 0.78;
                    out[i] += y * 0.25
                }
            }
            for i in 0..n {
                b[i] = dry[i] + out[i] * wet
            }
        }
        let most = self.l.iter().chain(&self.r).fold(1e-6f32, |a, b| a.max(b.abs()));
        let tail = (0.03 * RATE) as usize;
        let mut w = Vec::with_capacity(44 + n * 4);
        let size = (n * 4) as u32;
        w.extend(b"RIFF");
        w.extend((36 + size).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(2u16.to_le_bytes());
        w.extend((RATE as u32).to_le_bytes());
        w.extend((RATE as u32 * 4).to_le_bytes());
        w.extend(4u16.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend(size.to_le_bytes());
        for i in 0..n {
            let e = ((n - i) as f32 / tail as f32).min(1.);
            for s in [self.l[i], self.r[i]] {
                w.extend(((s / most * peak * e * 32767.).round() as i16).to_le_bytes())
            }
        }
        w
    }
}
/// A sound as a WAV file.
pub fn wav(name: &str) -> Option<Vec<u8>> {
    use Voice::*;
    let t = match name {
        "boot" => {
            let mut t = Tape::new(3.6);
            for (i, n) in [38, 45, 50, 57, 62, 66].iter().enumerate() {
                t.note(0., *n, 0.34 - i as f32 * 0.03, 1.1, Pad, (i as f32 - 2.5) * 0.12)
            }
            t.air(0., 1.1, 300., 5200., 0.05, false);
            for (i, n) in [74, 81, 86, 88].iter().enumerate() {
                t.note(0.34 + i as f32 * 0.13, *n, 0.30 - i as f32 * 0.04, 1.5, Bell, i as f32 * 0.2 - 0.3)
            }
            return Some(t.finish(0.55, 0.62));
        }
        "send" => {
            let mut t = Tape::new(0.5);
            t.air(0., 0.2, 900., 4200., 0.35, false);
            t.note(0.02, 79, 0.5, 0.16, Wood, -0.15);
            t.note(0.085, 86, 0.42, 0.2, Wood, 0.15);
            t
        }
        "receive" => {
            let mut t = Tape::new(1.0);
            t.note(0., 81, 0.5, 0.35, Wood, 0.1);
            t.note(0.11, 76, 0.42, 0.35, Wood, -0.1);
            t.note(0.11, 88, 0.2, 0.6, Bell, 0.);
            t
        }
        "info" => {
            let mut t = Tape::new(1.2);
            t.note(0., 76, 0.5, 0.7, Bell, -0.1);
            t.note(0.03, 83, 0.25, 0.7, Bell, 0.1);
            t
        }
        "warning" => {
            let mut t = Tape::new(1.0);
            t.note(0., 72, 0.5, 0.4, Wood, -0.1);
            t.note(0.15, 69, 0.5, 0.5, Wood, 0.1);
            t.note(0.15, 57, 0.3, 0.5, Bell, 0.);
            t
        }
        "error" => {
            let mut t = Tape::new(1.0);
            for a in [0., 0.17] {
                t.note(a, 50, 0.6, 0.3, Wood, 0.);
                t.note(a, 56, 0.4, 0.3, Bell, 0.)
            }
            t
        }
        "question" => {
            let mut t = Tape::new(1.0);
            t.note(0., 72, 0.45, 0.4, Bell, -0.1);
            t.note(0.14, 79, 0.45, 0.6, Bell, 0.1);
            t
        }
        "done" => {
            let mut t = Tape::new(1.3);
            for (i, n) in [72, 76, 79, 84].iter().enumerate() {
                t.note(i as f32 * 0.08, *n, 0.4, 0.5, Bell, i as f32 * 0.12 - 0.18)
            }
            t
        }
        "in" | "out" => {
            let mut t = Tape::new(0.8);
            let l = if name == "in" { [67, 72] } else { [72, 67] };
            t.note(0., l[0], 0.5, 0.25, Wood, -0.1);
            t.note(0.1, l[1], 0.5, 0.35, Wood, 0.1);
            t
        }
        "fail" => {
            let mut t = Tape::new(1.0);
            t.note(0., 72, 0.5, 0.2, Wood, 0.);
            t.note(0.11, 72, 0.5, 0.2, Wood, 0.);
            t.note(0.22, 66, 0.5, 0.45, Wood, 0.);
            t
        }
        "low" => {
            let mut t = Tape::new(1.3);
            for (i, n) in [76, 72, 69].iter().enumerate() {
                t.note(i as f32 * 0.16, *n, 0.4, 0.5, Bell, 0.)
            }
            t
        }
        "bin" => {
            let mut t = Tape::new(0.75);
            t.air(0., 0.4, 2600., 1500., 0.8, true);
            t.air(0.16, 0.4, 3400., 900., 0.6, true);
            t
        }
        "permission" => {
            let mut t = Tape::new(1.3);
            for (i, n) in [65, 72, 79].iter().enumerate() {
                t.note(i as f32 * 0.03, *n, 0.35, 0.8, Bell, i as f32 * 0.15 - 0.15)
            }
            t
        }
        "ripple" => {
            let mut t = Tape::new(2.4);
            for (i, n) in [72, 79, 84, 88, 84, 79].iter().enumerate() { t.note(i as f32 * 0.11, *n, 0.42 - (i as f32 - 2.5).abs() * 0.05, 0.9, Bell, (i as f32 - 2.5) * 0.14) }
            t
        }
        "sunup" => {
            let mut t = Tape::new(2.6);
            for (i, n) in [60, 64, 67, 71].iter().enumerate() { t.note(i as f32 * 0.24, *n, 0.4, 0.9, Pad, 0.) }
            t.note(0.96, 83, 0.26, 0.9, Bell, 0.2);
            t
        }
        "marimba" => {
            let mut t = Tape::new(2.0);
            for (i, n) in [67, 71, 74, 79, 74, 71, 74, 83].iter().enumerate() { t.note(i as f32 * 0.14, *n, 0.5, 0.35, Wood, if i % 2 == 0 { -0.2 } else { 0.2 }) }
            t
        }
        "lantern" => {
            let mut t = Tape::new(2.8);
            for (i, n) in [81, 76, 73, 69].iter().enumerate() { t.note(i as f32 * 0.3, *n, 0.4, 1.0, Bell, 0.15 - i as f32 * 0.1) }
            t
        }
        "knock" => {
            let mut t = Tape::new(1.8);
            for at in [0., 0.16, 0.6, 0.76] { t.note(at, 55, 0.6, 0.22, Wood, 0.); t.note(at, 67, 0.25, 0.16, Wood, 0.) }
            t
        }
        "beacon" => {
            let mut t = Tape::new(1.6);
            for i in 0..4 { t.note(i as f32 * 0.17, if i % 2 == 0 { 88 } else { 81 }, 0.5, 0.22, Bell, 0.) }
            t
        }
        _ => return None,
    };
    Some(t.finish(0.22, 0.5))
}
/// The file of a sound, made once and kept.
fn kept(name: &'static str) -> Option<&'static [u8]> {
    static K: OnceLock<Mutex<HashMap<&'static str, &'static [u8]>>> = OnceLock::new();
    let mut k = K.get_or_init(Default::default).lock().ok()?;
    if let Some(b) = k.get(name) {
        return Some(b);
    }
    let b: &'static [u8] = Box::leak(wav(name)?.into_boxed_slice());
    k.insert(name, b);
    Some(b)
}
/// Plays one, without waiting for it. Making it the first time happens beside everything else.
pub fn play(name: &'static str) {
    #[cfg(target_arch = "wasm32")]
    crate::guest::ask("sound", name);
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        let Some(b) = kept(name) else { return };
        #[cfg(windows)]
        crate::win::sounds::play(b);
        #[cfg(target_os = "macos")]
        crate::mac::play(name, b);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = b;
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sound_is_one() {
        for (n, _) in ALL.iter().chain(RINGS) {
            let b = wav(n).unwrap();
            assert_eq!((&b[..4], u32::from_le_bytes(b[40..44].try_into().unwrap()) as usize), (&b"RIFF"[..], b.len() - 44));
            let s: Vec<i16> = b[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
            let most = s.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!((14000..22000).contains(&most), "{n} {most}");
            // no click at the end, and no offset
            assert!(s[s.len() - 20..].iter().all(|x| x.abs() < 200), "{n}");
            assert!((s.iter().map(|x| *x as f64).sum::<f64>() / s.len() as f64).abs() < 60., "{n}");
            if let Ok(d) = std::env::var("SS_SOUNDS") {
                std::fs::write(format!("{d}/{n}.wav"), b).unwrap()
            }
        }
        assert!(wav("nothing").is_none())
    }
}
