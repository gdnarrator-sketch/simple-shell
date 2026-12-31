//! One picture of the film: every clip that is there at a moment, laid over each other.
use super::look::{blur, effect, grade, rows};
use super::*;
use crate::gfx::{fit, measure, r, wrap, Al, Canvas, Col, Glass, Pixmap, F, R};
use tiny_skia::{BlendMode, FillRule, FilterQuality, Paint, Pattern, PixmapPaint, SpreadMode, Transform};

/// The picture at `t`, `h` pixels high.
pub fn picture(p: &Project, t: f64, h: u32, src: &mut dyn Source) -> Pixmap {
    let h = (h.clamp(16, 4320) + 1) & !1;
    let w = ((h as f32 * p.size.0 as f32 / p.size.1 as f32).round() as u32 + 1) & !1;
    let mut base = Pixmap::new(w.max(2), h).unwrap();
    base.fill(tiny_skia::Color::BLACK);
    for l in p.video.iter().filter(|l| !l.off) {
        // the end of a clip belongs to the next one
        let Some(c) = l.clips.iter().rev().find(|c| t >= c.at - 1e-6 && t < c.end() - 1e-6 && !c.off) else { continue };
        let d = t - c.at;
        match c.join.filter(|j| d < j.1 as f64) {
            Some((k, secs)) => {
                let a = l.clips.iter().find(|x| (x.end() - c.at).abs() < p.frame() * 0.6 && !x.off);
                let mut la = Pixmap::new(w, h).unwrap();
                let mut lb = la.clone();
                if let Some(a) = a { one(p, a, t - a.at, &mut la, src, Some(&base)) }
                one(p, c, d, &mut lb, src, Some(&base));
                let m = join(k, (d / secs.max(0.01) as f64) as f32, la, lb);
                base.draw_pixmap(0, 0, m.as_ref(), &PixmapPaint::default(), Transform::identity(), None)
            }
            None => one(p, c, d, &mut base, src, None),
        }
    }
    base
}
/// Draws one clip, `t` seconds after its start. `under` is what it lies over, where that isn't `to` itself.
fn one(p: &Project, c: &Clip, t: f64, to: &mut Pixmap, src: &mut dyn Source, under: Option<&Pixmap>) {
    let (w, h) = (to.width() as f32, to.height() as f32);
    let mut op = c.val(4, t).clamp(0., 1.);
    if c.fade.0 > 0. { op *= (t as f32 / c.fade.0).clamp(0., 1.) }
    if c.fade.1 > 0. { op *= ((c.len - t) as f32 / c.fade.1).clamp(0., 1.) }
    if op <= 0.002 { return }
    let mut pic: Pixmap;
    match &c.what {
        What::Media(m) => {
            let Some(m) = p.med(*m).filter(|m| m.sort != Sort::Sound) else { return };
            let need = (h * c.val(2, t).clamp(0.2, 2.)) as u32;
            let at = c.inside(t).clamp(0., if m.sort == Sort::Photo { 0. } else { (m.secs - 0.5 / m.fps.max(1.) as f64).max(0.) });
            let Some(q) = src.picture(m, at, need.clamp(16, 2160)) else { return missing(to, m) };
            pic = (*q).clone()
        }
        What::Color(a, b) => {
            pic = Pixmap::new(w as u32, h as u32).unwrap();
            let (a, b) = (*a, *b);
            rows(pic.data_mut(), w as usize, |y, r| { let u = y as f32 / h; let v: [u8; 3] = std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * u) as u8); for c in r.chunks_exact_mut(4) { c.copy_from_slice(&[v[0], v[1], v[2], 255]) } })
        }
        What::Title(k) => pic = title(k, w as u32, h as u32, t as f32, c.len as f32, under.unwrap_or(to)),
        What::Adjust => {
            let mut q = to.clone();
            grade(&mut q, &c.color);
            for f in &c.fx { effect(&mut q, f, t) }
            to.draw_pixmap(0, 0, q.as_ref(), &PixmapPaint { opacity: op, ..Default::default() }, Transform::identity(), None);
            return
        }
    }
    grade(&mut pic, &c.color);
    for f in &c.fx { effect(&mut pic, f, t) }
    let (pw, ph) = (pic.width() as f32, pic.height() as f32);
    let (l, u, rr, b) = (c.crop[0] * pw, c.crop[1] * ph, c.crop[2] * pw, c.crop[3] * ph);
    let (cw, ch) = ((pw - l - rr).max(1.), (ph - u - b).max(1.));
    let k = if c.fill { (w / cw).max(h / ch) } else { (w / cw).min(h / ch) } * c.val(2, t).max(0.001);
    let turn = c.val(3, t);
    let tr = Transform::from_translate(-(l + cw / 2.), -(u + ch / 2.)).post_scale(if c.flip.0 { -k } else { k }, if c.flip.1 { -k } else { k }).post_rotate(turn).post_translate(w / 2. + c.val(0, t) * w, h / 2. + c.val(1, t) * h);
    let same = (k - 1.).abs() < 1e-3;
    let q = if same && turn == 0. { FilterQuality::Nearest } else { FilterQuality::Bilinear };
    let mode = if c.blend == 0 { BlendMode::SourceOver } else { crate::design::blend(c.blend) };
    let paint = Paint { shader: Pattern::new(pic.as_ref(), SpreadMode::Pad, q, op, Transform::identity()), blend_mode: mode, anti_alias: turn != 0. || c.round > 0., ..Default::default() };
    if c.round > 0. {
        let rad = c.round * cw.min(ch) / 2.;
        if let Some(s) = crate::gfx::squircle(l, u, cw, ch, rad) { to.fill_path(&s, &paint, FillRule::Winding, tr, None) }
    } else if let Some(q) = tiny_skia::Rect::from_xywh(l, u, cw, ch) { to.fill_rect(q, &paint, tr, None) }
}
/// Its file isn't where it was.
fn missing(to: &mut Pixmap, m: &Media) {
    let mut c = Canvas::new(to.width(), to.height(), to.height() as f32 / 1080.);
    let w = to.width() as f32 / c.s;
    c.rect(r(0., 0., w, 1080.), Col(120, 24, 28, 255));
    c.text(r(80., 480., w - 160., 60.), "This file is missing", F(48., 700), Col::WHITE, Al::C);
    c.text(r(80., 550., w - 160., 40.), &fit(&m.name, F(30., 400), w - 160., true), F(30., 400), Col::WHITE.a(0.8), Al::C);
    to.draw_pixmap(0, 0, c.px.as_ref(), &PixmapPaint::default(), Transform::identity(), None)
}
fn ease(u: f32) -> f32 { let u = u.clamp(0., 1.); 1. - (1. - u).powi(3) }
fn soft(u: f32) -> f32 { let u = u.clamp(0., 1.); u * u * (3. - 2. * u) }
/// Goes a little too far, and comes back.
fn spring(u: f32) -> f32 { if u >= 1. { 1. } else { 1. - (-6.5 * u).exp() * (u * 9.5).cos() } }

/// A title, on nothing. It is laid out as if every film were 1080 high.
pub fn title(k: &Title, w: u32, h: u32, t: f32, len: f32, under: &Pixmap) -> Pixmap {
    let s = h as f32 / 1080.;
    let (vw, vh) = (w as f32 / s, 1080.);
    let mut c = Canvas::new(w, h, s);
    let f = F(k.size, k.weight);
    let words = if k.moves == 4 { let n = k.text.chars().count(); let n2 = ((t * 24.) as usize).min(n); k.text.chars().take(n2).collect::<String>() } else { k.text.clone() };
    let _as_is = crate::tongue::as_is();
    let lines = |x: &str| -> Vec<String> { x.split('\n').flat_map(|l| if l.is_empty() { vec![String::new()] } else { wrap(l, f, vw * 0.9, 40) }).collect() };
    let full = lines(&k.text);
    let ls = lines(&words);
    let lh = k.size * 1.18;
    let tw = full.iter().map(|l| measure(l, f)).fold(1., f32::max);
    let (bw, bh) = (tw, lh * full.len() as f32);
    let q = r((vw - bw) / 2., (vh - bh) / 2., bw, bh);
    // in, and out again at its end
    let (i, o) = ((t / 0.55).clamp(0., 1.), ((len - t) / 0.35).clamp(0., 1.));
    let out = soft(o);
    let col = Col(k.color[0], k.color[1], k.color[2], 255);
    let al = match k.align { 0 => Al::L, 2 => Al::Rt, _ => Al::C };
    let (mut alpha, mut grow, mut dy, mut dx) = (out, 1f32, 0f32, 0f32);
    match k.moves {
        1 | 5 => alpha *= if k.moves == 1 { soft(i) } else { 1. },
        2 => { alpha *= soft(i * 1.4); dy = (1. - ease(i)) * k.size * 0.7 }
        3 => { alpha *= soft(i * 3.); grow = 0.6 + 0.4 * spring(t / 0.7) }
        6 => { alpha *= soft(i * 1.6); dx = -(1. - ease(i)) * vw * 0.22 + (1. - out) * vw * 0.10 }
        7 => { alpha *= soft(i * 1.5); grow = 0.82 + 0.18 * ease(t / 0.8) + 0.03 * t / len.max(0.1) }
        _ => {}
    }
    let q = q.off(dx, dy);
    let pad = (k.size * 0.42, k.size * 0.22);
    let b = R { x: q.x - pad.0, y: q.y - pad.1, w: q.w + 2. * pad.0, h: q.h + 2. * pad.1 };
    let fill = Col(k.fill[0], k.fill[1], k.fill[2], 255);
    match k.back {
        2 => c.rr(b, k.size * 0.12, fill),
        3 => c.rr(b, b.h.min(k.size * 2.) / 2., fill),
        4 => {
            let z = grow;
            let g = r(b.cx() - b.w * z / 2., b.cy() - b.h * z / 2., b.w * z, b.h * z);
            let rad = (g.h / 2.).min(k.size * 0.8);
            c.shadow(g, rad, 30., 10., Col::BLACK.a(0.3));
            c.glass_over(&Arc::new(under.clone()), r(0., 0., vw, vh), g, rad, Glass { tint: Col(255, 255, 255, 26), lens: 1., rim: 1.2, sat: 1.35, frost: 0.35, side: 0.2 });
            c.stroke(g.inset(1.), rad - 1., 2., Col::WHITE.a(0.35))
        }
        _ => {}
    }
    let put = |c: &mut Canvas, col: Col| {
        let mut n = 0;
        for (y, l) in ls.iter().enumerate() {
            let a = r(q.x - 4., q.y + y as f32 * lh, q.w + 8., lh);
            if k.moves == 5 {
                // each word comes a moment after the one before
                let lw = measure(l, f);
                let mut x = match k.align { 0 => a.x + 4., 2 => a.right() - 4. - lw, _ => a.cx() - lw / 2. };
                for word in l.split_inclusive(' ') {
                    let u = ((t - n as f32 * 0.13) / 0.34).clamp(0., 1.);
                    c.text(r(x, a.y + (1. - ease(u)) * k.size * 0.35, measure(word, f) + 40., lh), word, f, col.a(soft(u)), Al::L);
                    x += measure(word, f);
                    n += 1
                }
            } else { c.text(a, l, f, col, al); }
        }
    };
    if k.back == 1 {
        let mut d = Canvas::new(w, h, s);
        put(&mut d, Col::BLACK);
        blur(&mut d.px, k.size * 0.09 * s);
        for (y, a) in [(0.03, 0.75), (0.05, 0.5)] { c.px.draw_pixmap(0, (k.size * y * s) as i32, d.px.as_ref(), &PixmapPaint { opacity: a, ..Default::default() }, Transform::identity(), None) }
    }
    if k.back == 4 && grow != 1. {
        let mut d = Canvas::new(w, h, s);
        put(&mut d, col);
        let m = Transform::from_translate(-(w as f32) / 2., -(h as f32) / 2.).post_scale(grow, grow).post_translate(w as f32 / 2., h as f32 / 2.);
        c.px.draw_pixmap(0, 0, d.px.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, m, None);
        grow = 1.
    } else { put(&mut c, col) }
    if alpha >= 0.999 && (grow - 1.).abs() < 1e-3 { return c.px }
    let mut o = Pixmap::new(w, h).unwrap();
    let m = Transform::from_translate(-(w as f32) / 2., -(h as f32) / 2.).post_scale(grow, grow).post_translate(w as f32 / 2., h as f32 / 2.);
    o.draw_pixmap(0, 0, c.px.as_ref(), &PixmapPaint { opacity: alpha.clamp(0., 1.), quality: if grow == 1. { FilterQuality::Nearest } else { FilterQuality::Bilinear }, ..Default::default() }, m, None);
    o
}
/// From one picture to the next; `u` runs from 0 to 1.
pub fn join(kind: u8, u: f32, a: Pixmap, b: Pixmap) -> Pixmap {
    let (w, h) = (a.width(), a.height());
    let (fw, fh) = (w as f32, h as f32);
    let u = u.clamp(0., 1.);
    let e = soft(u);
    let plain = PixmapPaint::default;
    let fine = |o: f32| PixmapPaint { opacity: o.clamp(0., 1.), quality: FilterQuality::Bilinear, ..Default::default() };
    let about = |z: f32, d: f32| Transform::from_translate(-fw / 2., -fh / 2.).post_scale(z, z).post_rotate(d).post_translate(fw / 2., fh / 2.);
    let mix = |mut a: Pixmap, b: &Pixmap, u: f32| { let d = b.data(); let k = (u * 256.) as u32; rows(a.data_mut(), w as usize, |y, r| for (c, s) in r.iter_mut().zip(&d[y * w as usize * 4..]) { *c = ((*c as u32 * (256 - k) + *s as u32 * k) >> 8) as u8 }); a };
    let new = || Pixmap::new(w, h).unwrap();
    match kind {
        1 | 2 => {
            let (mut p, k) = if u < 0.5 { (a, 1. - u * 2.) } else { (b, u * 2. - 1.) };
            let v = if kind == 1 { 0. } else { 255. };
            rows(p.data_mut(), w as usize, |_, r| for c in r.chunks_exact_mut(4) { for i in 0..3 { c[i] = (v + (c[i] as f32 - v) * k) as u8 } c[3] = (255. + (c[3] as f32 - 255.) * k) as u8 });
            p
        }
        3 => { let mut o = new(); let x = (ease(u) * fw) as i32; o.draw_pixmap(-x, 0, a.as_ref(), &plain(), Transform::identity(), None); o.draw_pixmap(w as i32 - x, 0, b.as_ref(), &plain(), Transform::identity(), None); o }
        4 => {
            let x = ((1. - ease(u)) * fw) as i32;
            let mut o = a;
            // its edge throws a shadow on what it slides over
            let sh = (fw * 0.05) as i32;
            rows(o.data_mut(), w as usize, |_, r| for (i, c) in r.chunks_exact_mut(4).enumerate() { let d = x - i as i32; if d >= 0 && d < sh { let k = 1. - (1. - d as f32 / sh as f32).powi(2) * 0.55; for v in &mut c[..3] { *v = (*v as f32 * k) as u8 } } });
            o.draw_pixmap(x, 0, b.as_ref(), &plain(), Transform::identity(), None);
            o
        }
        5 | 6 | 10 | 11 => {
            let (mut o, d) = (a, b.data());
            let far = (fw * fw + fh * fh).sqrt() / 2.;
            rows(o.data_mut(), w as usize, |y, r| for (x, c) in r.chunks_exact_mut(4).enumerate() {
                let (fx, fy) = (x as f32, y as f32);
                let (k, q) = match kind {
                    5 => ((e * (fw + fw * 0.06) - fx) / (fw * 0.06), 0),
                    6 => { let q = ((fx - fw / 2.).powi(2) + (fy - fh / 2.).powi(2)).sqrt(); ((e * (far + 8.) - q) / 3., 0) }
                    10 => { let n = fh / 9.; ((e * (n + 3.) - (fy % n)) / 2., 0) }
                    _ => {
                        // a drop that grows from the middle, never quite round, with a rim that bends the light
                        let (dx, dy) = (fx - fw / 2., fy - fh / 2.);
                        let an = dy.atan2(dx);
                        let wob = 1. + 0.10 * (1. - u) * ((an * 3. + u * 9.).sin() + 0.6 * (an * 5. - u * 13.).sin());
                        let rad = e * (far * 1.25) * wob;
                        let q = (dx * dx + dy * dy).sqrt();
                        let rim = (fh * 0.09).min(rad * 0.7).max(1.);
                        let in_ = rad - q;
                        let z = (1. - in_ / rim).clamp(0., 1.);
                        let z = 1. - (1. - z * z).max(0.).sqrt();
                        let s = 1. - z * 0.42;
                        let (sx, sy) = ((fw / 2. + dx * s) as i32, (fh / 2. + dy * s) as i32);
                        (in_ / 1.5, (sy.clamp(0, h as i32 - 1) * w as i32 + sx.clamp(0, w as i32 - 1)) * 4 + 1)
                    }
                };
                let k = k.clamp(0., 1.);
                if k <= 0. { continue }
                // 0 is the same place, anything else one more than where to look
                let i = if q > 0 { (q - 1) as usize } else { (y * w as usize + x) * 4 };
                for j in 0..4 { c[j] = (c[j] as f32 + (d[i + j] as f32 - c[j] as f32) * k) as u8 }
            });
            if kind == 11 { glint(&mut o, u, e, far) }
            o
        }
        7 => { let mut o = new(); o.draw_pixmap(0, 0, a.as_ref(), &fine(1.), about(1. + e * 0.9, 0.), None); let mut n = new(); n.draw_pixmap(0, 0, b.as_ref(), &fine(1.), about(0.72 + 0.28 * ease(u), 0.), None); o.draw_pixmap(0, 0, n.as_ref(), &fine(soft((u - 0.15) / 0.6)), Transform::identity(), None); o }
        8 => { let m = (1. - (2. * u - 1.).abs()) * fh * 0.05; let mut o = mix(a, &b, soft((u - 0.25) * 2.)); blur(&mut o, m); o }
        9 => { let mut o = new(); if u < 0.5 { let v = soft(u * 2.); o.draw_pixmap(0, 0, a.as_ref(), &fine(1.), about(1. + v * 0.8, v * 45.), None); let k = v * fh * 0.02; blur(&mut o, k) } else { let v = 1. - ease(u * 2. - 1.); o.draw_pixmap(0, 0, b.as_ref(), &fine(1.), about(1. + v * 0.8, -v * 45.), None); blur(&mut o, v * fh * 0.02) } o }
        _ => mix(a, &b, e),
    }
}
/// The light on the rim of the drop.
fn glint(o: &mut Pixmap, u: f32, e: f32, far: f32) {
    let (w, h) = (o.width() as f32, o.height() as f32);
    rows(o.data_mut(), w as usize, |y, r| for (x, c) in r.chunks_exact_mut(4).enumerate() {
        let (dx, dy) = (x as f32 - w / 2., y as f32 - h / 2.);
        let an = dy.atan2(dx);
        let rad = e * (far * 1.25) * (1. + 0.10 * (1. - u) * ((an * 3. + u * 9.).sin() + 0.6 * (an * 5. - u * 13.).sin()));
        let d = rad - (dx * dx + dy * dy).sqrt();
        let wd = h * 0.006;
        if d < 0. || d > wd * 2. { continue }
        let k = (1. - (d / wd - 1.).abs()) * (0.25 + 0.55 * ((an + 2.36).cos().max(0.) + (an - 0.78).cos().max(0.) * 0.6)) * (1. - u * 0.5);
        for v in &mut c[..3] { *v = (*v as f32 + (255. - *v as f32) * k) as u8 }
    })
}
