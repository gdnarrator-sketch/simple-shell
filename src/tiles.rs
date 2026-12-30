//! App icons for the Mac looks: a tile and a picture on it, in four styles. The pictures are our own,
//! in `assets/apps`; other apps' icons are taken apart so they can wear the same styles.
use crate::config::IconStyle;
use crate::gfx::*;
use std::sync::OnceLock;

static ART: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/apps");

/// Where the tile sits in an icon 100 units wide.
pub const TR: R = R { x: 9., y: 8., w: 82., h: 82. };

/// How icons are dressed.
#[derive(Clone, Copy, PartialEq)]
pub struct Dress {
    pub st: IconStyle,
    pub dark: bool,
    pub tint: Col,
    /// Layered glass from Tahoe on; painted pieces before
    pub glass: bool,
}
/// The picture of one of our own icons, and the colors of its tile.
pub fn art(key: &str, px: u32) -> Option<(Pixmap, Col, Col)> {
    let src = ART.get_file(format!("{key}.svg"))?.contents_utf8()?;
    let tile = src.split("data-tile=\"").nth(1)?.split('"').next()?;
    let (a, b) = tile.split_once(' ')?;
    let t = resvg::usvg::Tree::from_str(src, &resvg::usvg::Options::default()).ok()?;
    let mut p = Pixmap::new(px, px)?;
    let k = px as f32 / 100.;
    let tr = tiny_skia::Transform::from_row(k * TR.w / 100., 0., 0., k * TR.h / 100., TR.x * k, TR.y * k);
    resvg::render(&t, tr, &mut p.as_mut());
    Some((p, crate::tweak::hex(a)?, crate::tweak::hex(b)?))
}
pub fn known(key: &str) -> bool {
    static K: OnceLock<Vec<String>> = OnceLock::new();
    K.get_or_init(|| ART.files().filter_map(|f| Some(f.path().file_stem()?.to_str()?.to_string())).collect()).iter().any(|k| k == key)
}
fn sat(c: Col) -> f32 {
    let (a, b) = (c.0.max(c.1).max(c.2) as f32, c.0.min(c.1).min(c.2) as f32);
    if a < 1. { 0. } else { (a - b) / a }
}
/// Changes a picture's colors one by one. `f` gets the color, its cover and how far down it is.
fn each(p: &mut Pixmap, f: impl Fn(Col, f32, f32) -> (Col, f32)) {
    let (w, h) = (p.width() as usize, p.height() as f32);
    for (i, q) in p.pixels_mut().iter_mut().enumerate() {
        if q.alpha() == 0 {
            continue;
        }
        let d = q.demultiply();
        let y = ((i / w) as f32 / h * 100. - TR.y) / TR.h;
        let (c, a) = f(Col(d.red(), d.green(), d.blue(), 255), d.alpha() as f32 / 255., y.clamp(0., 1.));
        let a = a.clamp(0., 1.);
        let v = |x: u8| (x as f32 * a) as u8;
        *q = tiny_skia::PremultipliedColorU8::from_rgba(v(c.0), v(c.1), v(c.2), (a * 255.) as u8).unwrap_or(*q)
    }
}
/// Lifts the drawing off a tile its maker painted: what differs from the tile's own colors stays.
/// None for photos and the like, where the whole picture is the drawing.
pub fn lift(p: &Pixmap, top: Col, bot: Col) -> Option<Pixmap> {
    let mut o = p.clone();
    each(&mut o, |c, a, y| {
        let g = top.mix(bot, y);
        let d = [(c.0, g.0), (c.1, g.1), (c.2, g.2)].iter().map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0) as f32 / 255.;
        (c, a * ((d - 0.10) / 0.22).clamp(0., 1.))
    });
    let full = |p: &Pixmap| p.pixels().iter().map(|q| q.alpha() as f32).sum::<f32>();
    let k = full(&o) / full(p).max(1.);
    (0.02..0.72).contains(&k).then_some(o)
}
/// Takes the shadow away where the drawing itself will be: glass shows what is behind it, not its own shadow.
fn cut(s: &mut Pixmap, art: &Pixmap) {
    if (s.width(), s.height()) != (art.width(), art.height()) { return }
    for (q, a) in s.pixels_mut().iter_mut().zip(art.pixels()) {
        let k = 255 - a.alpha() as u32;
        let f = |v: u8| (v as u32 * k / 255) as u8;
        *q = tiny_skia::PremultipliedColorU8::from_rgba(f(q.red()), f(q.green()), f(q.blue()), f(q.alpha())).unwrap_or(*q)
    }
}
/// A picture on its tile. `own` says the tile's colors belong to the icon, so they color it in the dark style.
pub fn draw(c: &mut Canvas, mut art: Pixmap, top: Col, bot: Col, own: bool, k: f32, d: Dress) {
    let mid = top.mix(bot, 0.5);
    let pale = sat(mid) < 0.16 && mid.luma() > 0.72;
    let gray = sat(mid) < 0.24;
    let night = d.st == IconStyle::Dark || (d.st == IconStyle::Default && d.dark && !own);
    // ---- the tile
    let clear = d.st == IconStyle::Clear && d.dark;
    if !clear { c.shadow(TR, k, 4.6, 1.7, Col::BLACK.a(if night || d.dark { 0.34 } else { 0.24 })) }
    match d.st {
        IconStyle::Default if !night => {
            c.rr_grad(TR, k, top, bot, false);
            if !pale && d.glass {
                // light falling in from above
                c.rr_grad(TR, k, Col::WHITE.a(0.16), Col::WHITE.a(0.), false);
            }
            c.stroke(TR, k, 0.5, Col::BLACK.a(if pale { 0.08 } else { 0.05 }));
        }
        IconStyle::Default | IconStyle::Dark => {
            c.rr_grad(TR, k, rgb(0x28282a), rgb(0x111112), false);
            c.stroke(TR.inset(0.3), k - 0.3, 0.6, Col::WHITE.a(0.14));
        }
        // measured from its owner's picture: a gray that leaves nearly half of what is behind
        IconStyle::Clear if d.dark => c.rr_grad(TR, k, rgb(0x6b6b6b).a(0.537), rgb(0x616161).a(0.537), false),
        IconStyle::Clear => c.rr_grad(TR, k, Col::WHITE.a(0.62), rgb(0xe6eaf0).a(0.40), false),
        IconStyle::Tinted if d.dark => c.rr_grad(TR, k, d.tint.mix(rgb(0x26262a), 0.78).a(0.74), d.tint.mix(rgb(0x0e0e10), 0.86).a(0.82), false),
        IconStyle::Tinted => c.rr_grad(TR, k, d.tint.mix(Col::WHITE, 0.16), d.tint.mix(Col::BLACK, 0.06), false),
    }
    // ---- the picture's colors
    match d.st {
        IconStyle::Dark => {
            let bright = |c: Col| {
                let m = c.0.max(c.1).max(c.2).max(1) as f32;
                // never so deep that it sinks into the black
                let u = |v: u8| (v as f32 / m * m.max(218.)) as u8;
                Col(u(c.0), u(c.1), u(c.2), 255)
            };
            each(&mut art, |c, a, y| {
                let l = c.luma();
                if pale && sat(c) < 0.3 && l < 0.5 {
                    (Col::WHITE.mix(rgb(0xc8cad0), l), a)
                } else if !gray && own {
                    // white parts take the tile's color, parts in the tile's color turn dark, shades between go between
                    let g = top.mix(bot, y);
                    let (v, w) = ([255. - c.0 as f32, 255. - c.1 as f32, 255. - c.2 as f32], [255. - g.0 as f32, 255. - g.1 as f32, 255. - g.2 as f32]);
                    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    let t = (dot(v, w) / dot(w, w).max(1.)).clamp(0., 1.);
                    let off = dot([v[0] - w[0] * t, v[1] - w[1] * t, v[2] - w[2] * t], [v[0] - w[0] * t, v[1] - w[1] * t, v[2] - w[2] * t]).sqrt();
                    if off < 62. { (bright(g).mix(rgb(0x141415), t), a) } else { (c, a) }
                } else {
                    (c, a)
                }
            })
        }
        IconStyle::Clear if d.dark => {
            // all white; how bright a part was becomes how much of it is there
            let shine = |c: Col| if pale { 1. - c.luma() } else { c.luma().max(sat(c) * 0.62) };
            let mut l: Vec<f32> = art.pixels().iter().filter(|q| q.alpha() > 150).map(|q| { let q = q.demultiply(); shine(Col(q.red(), q.green(), q.blue(), 255)) }).collect();
            l.sort_by(f32::total_cmp);
            let at = |k: f32| l.get(((l.len() as f32 - 1.).max(0.) * k) as usize).copied().unwrap_or(1.);
            // the brightest tenth is white, whatever it was
            let (lo, hi) = (at(0.02).min(at(0.9) - 0.12), at(0.9).max(0.2));
            each(&mut art, |c, a, y| {
                let v = ((shine(c) - lo) / (hi - lo).max(0.12)).clamp(0., 1.);
                (Col::WHITE, a * (0.42 + 0.52 * v) * (1.02 - 0.15 * y))
            })
        }
        IconStyle::Clear | IconStyle::Tinted => {
            let ink = match (d.st, d.dark) {
                (IconStyle::Tinted, true) => d.tint.mix(Col::WHITE, 0.42),
                (_, true) | (IconStyle::Tinted, false) => Col::WHITE,
                _ => rgb(0x33363d),
            };
            each(&mut art, |c, a, y| {
                let l = c.luma();
                // what stands out from its tile the most ends up the brightest
                let v = if pale { 1. - l } else { l.max(sat(c) * 0.55) };
                let v = (v * 1.15).clamp(0., 1.);
                (ink.mix(if d.dark { Col::BLACK } else { ink }, (1. - v) * 0.42 + 0.10 * y), a * (0.42 + 0.56 * v))
            })
        }
        _ => {}
    }
    // ---- a soft shadow lifts the picture off the tile
    let (w, h) = (art.width() as usize, art.height() as usize);
    let px = w as f32 / 100.;
    let mut l = Canvas::new(c.px.width(), c.px.height(), c.s);
    if w >= 32 && (clear || d.st != IconStyle::Clear) {
        let mut s = art.clone();
        each(&mut s, |_, a, _| (Col::BLACK, a));
        for (dy, o) in [(0.7, 0.10), (1.6, 0.08), (2.7, 0.05)] {
            l.image(&s, r(0., dy, 100., 100.), if night { o * 1.6 } else { o })
        }
        if clear { cut(&mut l.px, &art) }
    }
    if d.glass && w >= 48 {
        // glass catches light along its upper edges and loses a little along the lower ones
        let src: Vec<u8> = art.pixels().iter().map(|p| p.alpha()).collect();
        let n = (px * 0.75).round().max(1.) as usize;
        for (i, q) in art.pixels_mut().iter_mut().enumerate() {
            let (x, y, a) = (i % w, i / w, q.alpha());
            if a < 40 {
                continue;
            }
            let up = if y >= n { src[(y - n) * w + x] } else { 0 };
            let dn = if y + n < h { src[(y + n) * w + x] } else { 0 };
            let (li, sh) = (a.saturating_sub(up) as f32 / 255. * 0.42, a.saturating_sub(dn) as f32 / 255. * 0.12);
            let f = |v: u8| ((v as f32 + (a as f32 - v as f32) * li) * (1. - sh)) as u8;
            *q = tiny_skia::PremultipliedColorU8::from_rgba(f(q.red()), f(q.green()), f(q.blue()), a).unwrap_or(*q)
        }
    }
    l.image(&art, r(0., 0., 100., 100.), 1.);
    l.clip_window(TR.inset(-0.05), k);
    c.px.draw_pixmap(0, 0, l.px.as_ref(), &Default::default(), Default::default(), None);
    if clear {
        // one line of light along the top and the bottom, which runs out in the corners
        for i in 0..24 {
            let y = i as f32 / 24.;
            let n = ((y + 0.02 - 0.5) * 2.).abs().powi(3);
            c.push(r(0., TR.y - 0.5 + y * (TR.h + 1.), 100., (TR.h + 1.) / 24.), 1.);
            c.stroke(TR.inset(0.75), k - 0.75, 1.5, Col::WHITE.a(0.05 + n * if y < 0.5 { 0.19 } else { 0.13 }));
            c.pop()
        }
    }
    // ---- the tile's own edge
    if d.glass {
        let lit = match d.st {
            IconStyle::Clear if d.dark => 0.,
            IconStyle::Clear | IconStyle::Tinted => 0.34,
            _ if night => 0.12,
            _ if pale => 0.,
            _ => 0.30,
        };
        for i in 0..8 {
            let t = i as f32 / 7.;
            c.push(r(0., 7. + i as f32 * 10.6, 100., 10.6), 1.);
            c.stroke(TR.inset(0.45), k - 0.45, 0.9, Col::WHITE.a(lit * ((1. - t * 1.6).max(0.) + 0.45 * ((t - 0.6) / 0.4).max(0.))));
            c.pop()
        }
    }
}
