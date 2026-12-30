//! Makes the screen larger around the pointer, and changes its colors for those who need other ones. Windows does the
//! work, on the graphics card; it needs a program that keeps telling it where to look.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Instant;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::Magnification::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How large it should be, in thousandths
static WANT: AtomicU32 = AtomicU32::new(1000);
static COLOR: AtomicU32 = AtomicU32::new(0);
static RUNS: AtomicBool = AtomicBool::new(false);

/// One step nearer, or away again.
pub fn step(by: i32) {
    let w = WANT.load(Relaxed) as f32 / 1000.;
    let n = if by == 0 { 1. } else if by > 0 { (w * 1.35).min(12.) } else if w / 1.35 < 1.12 { 1. } else { w / 1.35 };
    WANT.store((n * 1000.) as u32, Relaxed);
    wake()
}
pub fn colors(n: u8) { if COLOR.swap(n as u32, Relaxed) != n as u32 { wake() } }
fn wake() { if !RUNS.swap(true, Relaxed) { std::thread::spawn(|| { unsafe { run() }; RUNS.store(false, Relaxed) }); } }
/// Each row says what red, green, blue, opacity and one become.
fn matrix(n: u32) -> MAGCOLOREFFECT {
    let m = |r: [f32; 3], g: [f32; 3], b: [f32; 3], t: [f32; 3]| MAGCOLOREFFECT { transform: [r[0], r[1], r[2], 0., 0., g[0], g[1], g[2], 0., 0., b[0], b[1], b[2], 0., 0., 0., 0., 0., 1., 0., t[0], t[1], t[2], 0., 1.] };
    let z = [0.; 3];
    match n {
        1 => m([0.299; 3], [0.587; 3], [0.114; 3], z),
        2 => m([-1., 0., 0.], [0., -1., 0.], [0., 0., -1.], [1.; 3]),
        // what red and green eyes can't tell apart is moved over to blue and yellow
        3 => m([1., -0.2549, 0.3031], [0., 1.2549, -0.5451], [0., 0., 1.242], z),
        4 => m([1., -0.4, 0.4], [0., 1.4, -0.6], [0., 0., 1.2], z),
        5 => m([1.2, 0.1, 0.], [-0.4, 0.9, 0.], [0.2, 0., 1.], z),
        6 => m([1., 0., 0.], [0., 0.72, 0.], [0., 0., 0.42], z),
        _ => m([1., 0., 0.], [0., 1., 0.], [0., 0., 1.], z),
    }
}
unsafe fn run() {
    unsafe {
        if !MagInitialize().as_bool() { return }
        let (mut now, mut color, mut last) = (1f32, 0, Instant::now());
        loop {
            let want = WANT.load(Relaxed) as f32 / 1000.;
            let c = COLOR.load(Relaxed);
            if c != color { color = c; let _ = MagSetFullscreenColorEffect(&matrix(c)); }
            let dt = last.elapsed().as_secs_f32().min(0.05);
            last = Instant::now();
            now += (want - now) * (1. - (-dt * 14.).exp());
            if (now - want).abs() < 0.004 { now = want }
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            // the pointer stays where it is on the screen, so the edges can be reached
            let at = |v: i32, most: i32| ((v as f32 * (1. - 1. / now)) as i32).clamp(0, (most as f32 * (1. - 1. / now)) as i32);
            let _ = MagSetFullscreenTransform(now, at(p.x, GetSystemMetrics(SM_CXSCREEN)), at(p.y, GetSystemMetrics(SM_CYSCREEN)));
            if now == 1. && want == 1. {
                if color == 0 { break }
                // only colors: nothing moves, but they last no longer than we do
                std::thread::sleep(std::time::Duration::from_millis(250));
                continue
            }
            if DwmFlush().is_err() { std::thread::sleep(std::time::Duration::from_millis(8)) }
        }
        let _ = MagSetFullscreenTransform(1., 0, 0);
        let _ = MagUninitialize();
    }
}

#[cfg(test)]
mod tests {
    /// On real Windows: nearer and back, with other colors, and nothing stays that way.
    #[test]
    fn nearer_and_back() {
        for n in [1u8, 3, 0] { super::colors(n); std::thread::sleep(std::time::Duration::from_millis(120)) }
        super::step(1);
        std::thread::sleep(std::time::Duration::from_millis(500));
        super::step(0);
        std::thread::sleep(std::time::Duration::from_millis(1500));
        assert!(!super::RUNS.load(super::Relaxed), "it ends by itself")
    }
}
