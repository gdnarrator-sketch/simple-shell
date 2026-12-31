//! Settings > Appearance, for the looks made of Liquid Glass.
use super::*;

fn mark<const N: usize>(c: &mut Config) { c.mark = N }
fn dirs<const N: usize>(c: &mut Config) { c.folder_color = N }
fn size<const N: usize>(c: &mut Config) { c.side_size = N as u8 }
const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
fn dot(c: Col) -> String { format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2) }
/// The colors around the wheel, for the choice that leaves every app its own.
pub(super) fn wheel(ui: &mut Ui, x: f32, y: f32, k: f32) {
    use std::f32::consts::TAU;
    const C: [u32; 9] = [0x2f7dfb, 0x5a4fe0, 0x8e2fb5, 0xe0207f, 0xf52a3d, 0xf5762a, 0xd6a93a, 0x58a84a, 0x1fa5a8];
    ui.c.circle(x, y, k, rgb(C[0]));
    let n = 45;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let (j, u) = ((t * 9.) as usize, (t * 9.).fract());
        let c = rgb(C[j % 9]).mix(rgb(C[(j + 1) % 9]), u);
        // a little into the next one, so that nothing shows between them
        let (a, b) = ((t - 0.5) * TAU, (t - 0.5 + 1.35 / n as f32) * TAU);
        ui.c.poly(&[(x, y), (x + k * a.cos(), y + k * a.sin()), (x + k * b.cos(), y + k * b.sin())], c)
    }
}
/// A small desktop: a menu that is open and a window coming in from the corner.
fn desk(ui: &mut Ui, b: R, dark: bool, dx: f32) {
    let look = ui.cx.cfg.look;
    let p = wall_thumb(ui.cx, look, dark);
    ui.c.cover(&p, b, 6.);
    let m = r(b.x + 2.5, b.y + 7., 38., 13.);
    ui.c.rr(m, 3.5, if dark { rgb(0x101440).a(0.62) } else { Col::WHITE.a(0.56) });
    ui.c.stroke(m, 3.5, 0.5, Col::WHITE.a(if dark { 0.16 } else { 0.6 }));
    let a = ui.cx.th.accent;
    ui.c.rr(r(m.x + 1.6, m.y + 1.8, m.w - 3.2, 5.6), 1.8, a);
    ui.c.circle(b.x + 5., b.y + 3.9, 1.5, Col::WHITE.a(0.95));
    let w = r(b.x + dx, b.y + 23.5, b.w - dx, b.h - 23.5);
    ui.c.shadow(w, 6., 4., 1., Col::BLACK.a(0.22));
    ui.c.rr4(w, [7., 0., 6., 0.], if dark { rgb(0x14161c) } else { rgb(0xfafafb) });
    for (i, c) in [0xec6a62, 0xf4be32, 0x3cc13c].into_iter().enumerate() { ui.c.circle(w.x + 12. + i as f32 * 10., w.y + 12., 3.1, rgb(c)) }
}
/// A page under a bar of buttons, both of them real glass over your own wallpaper.
fn page(ui: &mut Ui, b: R) {
    let th = ui.cx.th.clone();
    let p = wall_view(ui.cx);
    ui.c.cover(&p, b, 18.);
    let mut g = th.glass_dock;
    g.frost = g.frost.max(0.45);
    let t = |x: f32, w: f32| r(b.x + x, b.y + 8., w, 36.);
    let ink = if th.dark { Col::WHITE.a(0.96) } else { Col::BLACK.a(0.86) };
    let (x, y, z) = (t(8., 73.), t(89., 36.), t(133., b.w - 141.));
    for q in [x, y, z] {
        ui.c.shadow(q, 18., 7., 1.5, Col::BLACK.a(0.10));
        ui.c.glass_over(&p, b, q, 18., g);
        if !th.dark { ui.c.rr(q, 18., Col::WHITE.a(0.30 + 0.34 * ui.cx.cfg.glass)) }
    }
    ui.c.sym_w("share", x.x + 19., x.cy() - 0.5, 19., ink, 1.9);
    ui.c.sym_w("ellipsis", x.right() - 19., x.cy(), 19., ink, 2.6);
    ui.c.sym_w("copy", y.cx(), y.cy(), 19., ink, 1.9);
    ui.c.sym_w("search", z.x + 16., z.cy(), 15., ink.a(0.8), 2.1);
    ui.c.text(r(z.x + 32., z.y, z.w - 40., z.h), "Search", F(13., MED), ink.a(0.66), Al::L);
    let s = r(b.x, b.bottom() - 28., b.w, 28.);
    ui.c.rr4(s, [0., 0., 18., 18.], if th.dark { rgb(0x131414) } else { rgb(0xe6e4e0) });
    ui.c.push(s, 1.);
    ui.c.text(r(s.x + 16., s.y + 13., s.w - 30., 26.), "Welcome to SimpleOS", F(15.5, BOLD), th.text, Al::L);
    ui.c.pop()
}
/// A round choice with its words. Returns whether it was clicked.
fn choice(ui: &mut Ui, id: u64, q: R, t: &str, on: bool) -> bool {
    let th = form(ui);
    let o = ui.click(id, q);
    let c = (q.x + 8., q.cy());
    ui.c.circle(c.0, c.1, 8., if on { th.accent } else { th.ctl.a(if o.held { 2. } else { 1.4 }) });
    if on { ui.c.circle(c.0, c.1, 2.7, Col::WHITE) }
    ui.c.text(r(q.x + 21., q.y, q.w - 21., q.h), t, F(13., REG), th.text, Al::L);
    o.clicked
}
impl Settings {
    /// Hue, strength and brightness of a color of one's own.
    pub(super) fn mix(&mut self, ui: &mut Ui, q: R, key: &'static str, v: &mut [u8; 3]) {
        use crate::tweak::{from_hsv, to_hsv};
        let th = form(ui);
        let mut h = self.mixing.filter(|m| m.0 == key).map_or_else(|| to_hsv(Col(v[0], v[1], v[2], 255)), |m| m.1);
        let mut ch = false;
        for (i, n) in ["Hue", "Strength", "Brightness"].iter().enumerate() {
            let y = q.y + 6. + i as f32 * 33.;
            ui.c.text(r(q.x + 8., y, 90., 30.), n, F(12., REG), th.text2, Al::L);
            let s = r(q.x + 100., y + 3., q.w - 112., 24.);
            for j in 0..24 {
                let mut u = h;
                u[i] = j as f32 / 23.;
                ui.c.rect(r(s.x + j as f32 * s.w / 24., s.bottom() + 1., s.w / 24. + 0.5, 4.), from_hsv(u))
            }
            ch |= ui.slider(hid(n, match key { "mark" => 84, "blades" => 88, _ => 86 }), s, &mut h[i])
        }
        if ch {
            self.mixing = Some((key, h));
            let c = from_hsv(h);
            *v = [c.0, c.1, c.2]
        }
    }
    pub(super) fn looks(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = form(ui);
        let shade = |i: usize| rgb(if th.dark { ACCENTS[i].2 } else { ACCENTS[i].1 });
        let top = |q: R| r(q.x, q.y + 8.5, 200., 20.);
        let slide = th.glass_slider;
        let g = f.group(ui, if slide { &[86.5, 232.] } else { &[86.5] });
        // ---- light, dark, and which of them by the time of day
        lab(ui, top(g[0]), "Appearance", "");
        let modes = [("Auto", Mode::Auto), ("Light", Mode::Light), ("Dark", Mode::Dark)];
        let modes = if th.look != Look::Tahoe { [modes[1], modes[2], modes[0]] } else { modes };
        // a choice is marked at once; the pictures grow pale until the whole screen turns, as in the recording
        if let Some(t) = &mut self.turning { if t.1 >= 0. { t.1 += ui.dt.min(0.05) } ui.m.animating = true }
        let pale = self.turning.map_or(1., |t| 1. - 0.355 * ease(t.1.abs() / 0.45));
        if pale < 1. { ui.c.push(r(g[0].right() - 245., g[0].y, 245. + 8., g[0].h), pale) }
        let mut chosen = None;
        for (i, (n, m)) in modes.into_iter().enumerate() {
            let b = r(g[0].right() - 235. + i as f32 * 82., g[0].y + 13.5, 67.5, 44.);
            ui.c.shadow(b, 6., 3., 0.7, Col::BLACK.a(0.25));
            desk(ui, b, m == Mode::Dark, if m == Mode::Auto { 5.5 } else { 16. });
            if m == Mode::Auto {
                ui.c.push(r(b.cx(), b.y, b.w / 2., b.h), 1.);
                desk(ui, r(b.cx(), b.y, b.w, b.h), true, 5.5);
                ui.c.pop();
                // its right side is round like the left one
                let o = r(b.cx() - 8., b.y, b.w / 2. + 8., b.h);
                ui.c.push(r(b.cx(), b.y, b.w / 2., b.h), 1.);
                for (y, t) in [(o.y, 0.), (o.bottom(), 1.)] {
                    let k = 6.;
                    let mut v = vec![(o.right(), y)];
                    v.extend((0..=8).map(|j| {
                        let a = j as f32 / 8. * std::f32::consts::FRAC_PI_2;
                        (o.right() - k + k * a.sin(), y + if t == 0. { k - k * a.cos() } else { k * a.cos() - k })
                    }));
                    let bg = th.pane.mix(Col(th.group.0, th.group.1, th.group.2, 255), th.group.3 as f32 / 255.);
                    ui.c.poly(&v, bg)
                }
                ui.c.pop()
            }
            let on = self.turning.map_or(c.mode, |t| t.0) == m;
            let k = ui.click(hid(n, 5), r(b.x, b.y, b.w, b.h + 18.));
            if k.held { ui.c.rr(b, 6., rgb(0x7f7f7f).a(0.16)) }
            if on { ui.c.stroke(b.inset(-2.), 8.5, 3., th.accent) }
            ui.c.text(r(b.x - 6., b.y + 47.5, b.w + 12., 16.), n, F(11.3, if on { BOLD } else { REG }), if on { th.text } else { th.text2 }, Al::C);
            if k.clicked && !on { chosen = Some(m) }
        }
        if pale < 1. { ui.c.pop() }
        if let Some(m) = chosen {
            // nothing to wait for when nothing turns
            let same = Config { mode: m, ..c.clone() }.dark() == c.dark();
            if same || c.calm() || self.turning.is_some() { (c.mode, self.turning) = (m, None) } else { self.turning = Some((m, 0.)) }
        }
        if let Some((m, _)) = self.turning.filter(|t| t.1 >= 0.52) { (c.mode, self.turning) = (m, None) }
        // ---- how much of the glass is color
        if slide {
            lab(ui, top(g[1]), "Liquid Glass", "");
            let b = r(g[1].right() - 268., g[1].y + 10.5, 268., 180.);
            page(ui, b);
            glass_slider(ui, r(b.x, b.bottom() + 5., b.w, 32.), &mut c.glass)
        }
        // ---- colors
        f.head(ui, "Theme");
        let mut hs = vec![62., 38.];
        if c.mark == 9 { hs.push(112.) }
        let g = f.group(ui, &hs);
        lab(ui, top(g[0]), "Color", "");
        let blue = crate::theme::Theme::new(&Config { accent: 0, ..c.clone() }).accent;
        let now = if c.accent == 0 && c.multi { 0 } else { c.accent + 1 };
        let at = |i: usize| (g[0].right() - 12. - (8 - i) as f32 * 36., g[0].y + 22.);
        let over = (0..9).find(|i| { let p = at(*i); ui.i.inside && R::center(p.0, p.1, 34., 34.).has(ui.i.mouse) });
        for i in 0..9 {
            let (x, y) = at(i);
            if i == 0 { wheel(ui, x, y, 12.) } else {
                let k = if i == 1 { blue } else { shade(i - 1) };
                ui.c.circle(x, y, 12., k);
                ui.c.ring(x, y, 11.7, 0.6, Col::BLACK.a(0.10))
            }
            if now == i { ui.c.ring(x, y, 14.7, 2.6, th.accent) }
            if ui.click(hid("hue", i), R::center(x, y, 34., 34.)).clicked {
                (c.accent, c.multi) = (i.saturating_sub(1), i == 0)
            }
            if over.unwrap_or(now) == i {
                let n = if i == 0 { "Multicolor" } else { ACCENTS[i - 1].0 };
                ui.c.text(R::center(x.min(g[0].right() - 24.), y + 22.7, 90., 14.), n, F(11.3, REG), th.text2, Al::C);
            }
        }
        lab(ui, g[1], "Text highlight color", "");
        let soft = |i: usize| rgb(ACCENTS[i].1).mix(Col::WHITE, 0.62);
        let auto = if now == 0 { rgb(0xdcdcdc) } else { th.accent.mix(Col::WHITE, 0.62) };
        let own = Col(c.mark_own[0], c.mark_own[1], c.mark_own[2], 255);
        let (col, name) = match c.mark { 0 => (auto, "Automatic"), i @ 1..=8 => (soft(i - 1), ACCENTS[i - 1].0), _ => (own, "Custom") };
        let m = c.mark;
        self.hue(ui, g[1], hid("mark", 0), col, name, || {
            let mut v = vec![Item::set("Automatic", mark::<0>).i(&dot(auto)).on(m == 0), Item::sep()];
            let all: [fn(&mut Config); 8] = [mark::<1>, mark::<2>, mark::<3>, mark::<4>, mark::<5>, mark::<6>, mark::<7>, mark::<8>];
            v.extend(all.into_iter().enumerate().map(|(i, k)| Item::set(ACCENTS[i].0, k).i(&dot(soft(i))).on(m == i + 1)));
            v.extend([Item::sep(), Item::set("Choose Color…", mark::<9>).i(&dot(own)).on(m == 9)]);
            v
        });
        if let Some(q) = g.get(2) { self.mix(ui, *q, "mark", &mut c.mark_own) }
        // ---- icons and folders
        let tint = c.icon_style == IconStyle::Tinted;
        let more = tint || c.icon_style == IconStyle::Clear;
        let mut hs = vec![88.5];
        if more { hs.push(40.) }
        if tint { hs.push(40.) }
        hs.push(40.);
        if c.folder_color == 9 { hs.push(112.) }
        let g = f.group(ui, &hs);
        lab(ui, top(g[0]), "Icon & widget style", "");
        maker::icon_tiles(ui, g[0], c);
        if more { maker::icon_more(ui, &g[1..], c) }
        let q = g[1 + more as usize + tint as usize];
        lab(ui, q, "Folder color", "");
        let auto = th.folder.filter(|_| c.folder_color == 0).unwrap_or(if c.accent == 0 { blue } else { th.accent });
        let own = Col(c.folder_own[0], c.folder_own[1], c.folder_own[2], 255);
        let (col, name) = match c.folder_color { 0 => (auto, "Automatic"), i @ 1..=8 => (shade(i - 1), ACCENTS[i - 1].0), _ => (own, "Custom") };
        let m = c.folder_color;
        self.hue(ui, q, hid("dirs", 0), col, name, || {
            let mut v = vec![Item::set("Automatic", dirs::<0>).i(&dot(auto)).on(m == 0), Item::sep()];
            let all: [(usize, fn(&mut Config)); 8] = [(4, dirs::<4>), (5, dirs::<5>), (6, dirs::<6>), (7, dirs::<7>), (1, dirs::<1>), (2, dirs::<2>), (3, dirs::<3>), (8, dirs::<8>)];
            v.extend(all.into_iter().map(|(i, k)| Item::set(ACCENTS[i - 1].0, k).i(&dot(shade(i - 1))).on(m == i)));
            v.extend([Item::sep(), Item::set("Choose Color…", dirs::<9>).i(&dot(own)).on(m == 9)]);
            v
        });
        if c.folder_color == 9 { self.mix(ui, g[g.len() - 1], "folder", &mut c.folder_own) }
        // ---- windows
        f.head(ui, "Windows");
        let g = f.group(ui, &[38., 38.]);
        lab(ui, g[0], "Sidebar icon size", "");
        let m = c.side_size.min(2) as usize;
        ui.picker(hid("sidesz", 0), g[0].right() - 3.5, g[0].cy(), SIZES[m], || {
            let all: [fn(&mut Config); 3] = [size::<0>, size::<1>, size::<2>];
            all.into_iter().enumerate().map(|(i, k)| Item::set(SIZES[i], k).on(m == i)).collect()
        });
        ui.c.text(r(g[1].x, g[1].y, g[1].w - 50., g[1].h), "Tint window background with wallpaper color", F(13., REG), th.text, Al::L);
        c.wall_tint = sw(ui, g[1], "", "", c.wall_tint);
        let g = f.group(ui, &[105., 83.5]);
        ui.c.text(r(g[0].x, g[0].y + 8.5, g[0].w, 20.), "Show scroll bars", F(13., REG), th.text, Al::L);
        for (i, t) in ["Automatically based on mouse or trackpad", "When scrolling", "Always"].iter().enumerate() {
            if choice(ui, hid("bars", i), r(g[0].x, g[0].y + 31.5 + i as f32 * 22.4, 300., 22.), t, c.bars == i as u8) { c.bars = i as u8 }
        }
        ui.c.text(r(g[1].x, g[1].y + 8.5, g[1].w, 20.), "Click in the scroll bar to", F(13., REG), th.text, Al::L);
        for (i, t) in ["Jump to the next page", "Jump to the spot that's clicked"].iter().enumerate() {
            if choice(ui, hid("barc", i), r(g[1].x, g[1].y + 32. + i as f32 * 22.4, 300., 22.), t, c.bar_jump == (i == 1)) { c.bar_jump = i == 1 }
        }
        // ---- what only we have
        f.head(ui, "More");
        let g = f.group(ui, if slide { &[46., 40.] } else { &[46.] });
        c.liquid_glass = sw(ui, g[0], "Liquid Glass", "Turn it off for windows, menus and a Dock like before macOS 26", c.liquid_glass);
        if slide {
            let q = g[1];
            lab(ui, q, "Glass opacity", "");
            ui.slider(hid("glassv", 0), r(q.right() - 222., q.cy() - 15., 176., 30.), &mut c.glass_veil);
            ui.c.text(r(q.right() - 60., q.y, 60., q.h), &format!("{:.0} %", c.glass_veil * 100.), F(13., REG), th.text2, Al::Rt);
        }
        if slide {
            let g = f.group(ui, if c.glass_hue == 8 { &[52., 40.] } else { &[52.] });
            let q = g[0];
            lab(ui, q, "Glass color", "");
            for i in 0..9u8 {
                let (x, y) = (q.right() - 13. - (8 - i) as f32 * 29., q.cy());
                let o = ui.click(hid("ghue", i as usize), R::center(x, y, 27., 27.));
                match i {
                    0 => { ui.c.circle(x, y, 10., th.ctl); ui.c.line(&[(x - 6.5, y + 6.5), (x + 6.5, y - 6.5)], 1.6, th.text2) }
                    8 => crate::icons::wheel(ui.c, x, y, 10.),
                    _ => ui.c.circle(x, y, 10., rgb(crate::theme::ACCENTS[i as usize].1)),
                }
                if c.glass_hue == i { ui.c.ring(x, y, 13., 2.2, th.accent) }
                if o.clicked { c.glass_hue = i }
            }
            if let Some(q) = g.get(1) {
                lab(ui, *q, "Your own", "A color such as #3aa0a8");
                if let Some(k) = crate::tweak::hex(&c.glass_own) { ui.c.circle(q.right() - 112., q.cy(), 9., k) }
                ui.field(hid("gown", 0), r(q.right() - 94., q.cy() - 12., 94., 24.), &mut c.glass_own, "#3aa0a8", F(12.5, REG), false);
            }
        }
        self.letters(ui, f, c);
        maker::own_icons(ui, f, c, false)
    }
    /// What stands at the very end of the page.
    pub(super) fn looks_end(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = form(ui);
        let q = r(f.x, f.y + 2., f.w, 24.);
        f.y += 34.;
        let t = "More in Accessibility Settings…";
        let w = measure(t, F(13., REG)) + 24.;
        let h = r(q.right() - 24., q.y, 24., 24.);
        if ui.button(hid("moreacc", 0), r(h.x - 10. - w, q.y, w, 24.), t, false) { self.to(pane("Accessibility")) }
        let o = ui.click(hid("lookhelp", 0), h);
        ui.c.circle(h.cx(), h.cy(), 12., th.ctl.a(if o.held { 1.9 } else { 1.2 }));
        ui.c.text(h, "?", F(13.5, SEMI), th.text, Al::C);
        if o.clicked { ui.cx.send(Cmd::Docs("themes".into())) }
    }
    /// A pop-up with a dot of the color in front.
    fn hue(&mut self, ui: &mut Ui, q: R, id: u64, col: Col, name: &str, items: impl FnOnce() -> Vec<Item>) {
        let right = q.right() - 3.5;
        let x = right - measure(name, F(13., REG)) - 34. + 9. - 16.;
        ui.c.circle(x, q.cy(), 8., col);
        ui.c.ring(x, q.cy(), 7.7, 0.6, Col::BLACK.a(0.10));
        ui.picker(id, right, q.cy(), name, items)
    }
}
