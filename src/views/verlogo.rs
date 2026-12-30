//! A picture for every version. It is worked out from the number alone, so an older version can already show the
//! picture of the one it is about to install.
use crate::gfx::*;

/// 0.7 is 70, 0.75 is 75, 1.0 is 100, and the small steps after that.
fn number(v: &str) -> (i32, i32) {
    let v = v.trim_start_matches('v').split('-').next().unwrap_or("");
    let mut p = v.split('.');
    let mut n = || p.next().unwrap_or("").chars().filter(|c| c.is_ascii_digit()).take(4).collect::<String>();
    let (a, b, c) = (n(), n(), n());
    let two: String = b.chars().chain("00".chars()).take(2).collect();
    (a.parse::<i32>().unwrap_or(0) * 100 + two.parse::<i32>().unwrap_or(0), c.parse().unwrap_or(0))
}
fn hue(h: f32, s: f32, l: f32) -> Col {
    let k = |n: f32| (n + h / 30.).rem_euclid(12.);
    let a = s * l.min(1. - l);
    let f = |n: f32| ((l - a * (k(n) - 3.).min(9. - k(n)).clamp(-1., 1.)) * 255.) as u8;
    Col(f(0.), f(8.), f(4.), 255)
}
/// Draws the picture of version `v` into the square `q`.
pub fn draw(c: &mut Canvas, v: &str, q: R) {
    let (n, step) = number(v);
    let h = (262. + (n - 75) as f32 * 47. + step as f32 * 31.).rem_euclid(360.);
    let k = q.w / 100.;
    let rad = 23. * k;
    c.shadow(q, rad, 9. * k, 3. * k, Col::BLACK.a(0.28));
    c.rr_grad(q, rad, hue(h - 8., 0.92, 0.70), hue(h + 16., 0.78, 0.34), true);
    // everything that is drawn on it stays on it
    c.push(q, 1.);
    let at = |x: f32, y: f32| (q.x + x * k, q.y + y * k);
    let (cx, cy) = at(66., 104.);
    let light = |a: f32| Col::WHITE.a(a);
    match (n / 5 + step).rem_euclid(4) {
        // a shell, opened like a fan
        3 => {
            for i in -5i32..=5 {
                let (r0, w) = ((96. - i.abs() as f32 * 3.) * k, 13f32.to_radians());
                let a = (i as f32 * 26. / 2. - 90.).to_radians();
                let mut p = vec![(cx, cy)];
                for j in 0..=8 {
                    let t = a - w / 2. * 0.96 + w * 0.96 * j as f32 / 8.;
                    let b = r0 + (1. - (j as f32 / 4. - 1.).powi(2)).max(0.).sqrt() * 10. * k;
                    p.push((cx + b * t.cos(), cy + b * t.sin()))
                }
                c.poly(&p, light(if i % 2 == 0 { 0.22 } else { 0.11 }))
            }
        }
        // rings of water
        0 => (1..7).for_each(|i| c.ring(cx, cy, i as f32 * 16. * k, 6. * k, light(0.30 - i as f32 * 0.035))),
        // waves
        1 => {
            for i in 0..5 {
                let y = 42. + i as f32 * 13.;
                let mut p: Vec<(f32, f32)> = (0..=40).map(|j| at(j as f32 * 2.5, y + (j as f32 * 0.30 + i as f32 * 1.1).sin() * 5.)).collect();
                p.extend([at(100., 100.), at(0., 100.)]);
                c.poly(&p, light(0.10))
            }
        }
        // pearls
        _ => (0..16).for_each(|i| {
            let t = i as f32 * 2.399;
            let d = 11. * (i as f32).sqrt();
            let (x, y) = at(58. + d * t.cos(), 62. + d * t.sin());
            c.circle(x, y, (3. + i as f32 * 0.42) * k, light(0.24))
        }),
    }
    // the pearl every version has
    let (px, py) = at(76., 25.);
    c.circle(px + 0.6 * k, py + 1.6 * k, 11.6 * k, Col::BLACK.a(0.16));
    c.circle(px, py, 11. * k, hue(h, 0.7, 0.93));
    c.circle(px - 3.2 * k, py - 3.6 * k, 4.4 * k, Col::WHITE);
    let t = crate::update::pretty(v);
    let (a, b) = t.split_once(' ').unwrap_or((&t, ""));
    let size = if a.len() > 5 { 21. } else if a.len() > 4 { 25. } else { 31. } * k;
    let y = if b.is_empty() { 58. } else { 46. };
    c.text(r(q.x + 10. * k, q.y + y * k, q.w - 14. * k, 34. * k), a, F(size, BOLD), Col::WHITE, Al::L);
    if !b.is_empty() {
        c.text(r(q.x + 11. * k, q.y + 77. * k, q.w - 14. * k, 14. * k), b, F(11.5 * k, SEMI), light(0.92), Al::L);
    }
    c.clip_window(q, rad);
    c.pop();
    c.stroke(q, rad, 0.7, light(0.28));
}
/// The round picture of a version, as a coin with only its number on it.
pub fn coin(c: &mut Canvas, v: &str, x: f32, y: f32, rad: f32) {
    let (n, step) = number(v);
    let q = R::center(x, y, 2. * rad, 2. * rad);
    // gold for 27; later ones move on from there
    let h = (34. + (n - 80) as f32 * 47. - step as f32 * 7.).rem_euclid(360.);
    c.shadow(q, rad, 5., 1.2, Col::BLACK.a(0.22));
    c.rr_grad(q, rad, hue(h + 8., 0.95, 0.66), hue(h - 12., 0.86, 0.30), true);
    c.push(q, 1.);
    let (cx, cy) = (x + rad * 0.3, y + rad * 1.3);
    for i in -4i32..=4 {
        let a = (i as f32 * 15. - 100.).to_radians();
        let w = 6.6f32.to_radians();
        let l = rad * 2.6;
        c.poly(&[(cx, cy), (cx + l * (a - w).cos(), cy + l * (a - w).sin()), (cx + l * (a + w).cos(), cy + l * (a + w).sin())], Col::WHITE.a(if i % 2 == 0 { 0.17 } else { 0.05 }))
    }
    let t = crate::update::pretty(v);
    let a = t.split([' ', '.']).next().unwrap_or("").to_string();
    let f = F(rad * 1.05, BOLD);
    c.text(R::center(x + 0.4, y + 1., 2. * rad, 2. * rad), &a, f, Col::BLACK.a(0.28), Al::C);
    c.text(q, &a, f, Col::WHITE, Al::C);
    c.clip_window(q, rad);
    c.pop();
    c.stroke(q.inset(0.4), rad, 0.8, Col::WHITE.a(0.30))
}
#[cfg(test)]
mod tests {
    #[test]
    fn numbers() {
        for (v, n) in [("0.7.1", (70, 1)), ("0.75.0-alpha.1", (75, 0)), ("0.8.0", (80, 0)), ("v1.0.0", (100, 0)), ("0.5.11", (50, 11)), ("", (0, 0)), ("x.y", (0, 0))] {
            assert_eq!(super::number(v), n, "{v}")
        }
    }
}
