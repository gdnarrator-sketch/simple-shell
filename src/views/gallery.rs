//! The Wallpaper and Themes pages.
use super::*;
use crate::wallpaper::{self, Pic};
use std::sync::Arc;

/// A small copy of a built-in picture, kept.
pub fn pic(cx: &mut Cx, id: &str, dark: bool) -> Arc<Pixmap> {
    let k = if id == wallpaper::BLADES { format!("pic-{id}-{dark}-{:x}", wallpaper::dye()) } else { format!("pic-{id}-{dark}") };
    if let Some(p) = cx.walls.get(&k) {
        return p.clone();
    }
    let p = Arc::new(wallpaper::draw(id, dark, 320, 200));
    // while a color is being mixed only the last few are kept
    if id == wallpaper::BLADES { cx.walls.retain(|o, _| !o.starts_with(&format!("pic-{id}-{dark}-"))) }
    cx.walls.insert(k, p.clone());
    p
}
enum Tile {
    Scene(&'static Pic),
    Photo(String),
    Live(usize),
    Film(String, String),
    Add,
    AddFilm,
    More(&'static str),
}
/// The little mark on pictures that change with light and dark mode.
fn mark(ui: &mut Ui, b: R, sym: &str) {
    let (x, y) = (b.x + 12., b.bottom() - 11.5);
    ui.c.circle(x, y, 6.6, Col::BLACK.a(0.30));
    ui.c.sym_w(sym, x, y, 11.5, Col::WHITE, 2.4);
}
impl Settings {
    /// One row of pictures, or all of them.
    fn strip(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config, n: u8, title: &str, tiles: Vec<Tile>) {
        let th = ui.cx.th.clone();
        let all = self.open & (1 << n) != 0;
        let gap = 10.;
        let tw = ((f.w - 3. * gap) / 4.).min(150.);
        let hh = tw * 0.66;
        let cols = ((f.w + gap) / (tw + gap)).floor().max(1.) as usize;
        // ---- heading, with the rest one press away
        f.y += 14.;
        ui.c.text(r(f.x + if th.fam == Fam::Mac { 4. } else { 0. }, f.y, f.w * 0.6, 20.), title, F(if th.fam == Fam::Mac { 13. } else { 14. }, SEMI), th.text, Al::L);
        if tiles.len() > cols {
            let t = if all { "Show Less".to_string() } else { format!("Show All ({})", tiles.len()) };
            let w = measure(&t, F(12., REG)) + 8.;
            let b = r(f.x + f.w - w, f.y, w, 20.);
            let resp = ui.click(hid(title, 720), b);
            ui.c.text(b, &t, F(12., REG), if resp.hover { th.text } else { th.text2 }, Al::Rt);
            if resp.clicked {
                self.open ^= 1 << n
            }
        }
        f.y += 26.;
        let show = if all { tiles.len() } else { tiles.len().min(cols) };
        let now = wallpaper::in_use(c, th.dark);
        for (i, t) in tiles.iter().take(show).enumerate() {
            let b = r(f.x + (i % cols) as f32 * (tw + gap), f.y + (i / cols) as f32 * (hh + 28.), tw, hh);
            let k = 5.;
            let (name, on) = match t {
                Tile::Scene(p) => {
                    let (l, d) = (pic(ui.cx, p.id, false), pic(ui.cx, p.id, true));
                    ui.c.cover(&l, b, k);
                    ui.c.push(r(b.cx(), b.y, b.w / 2., b.h), 1.);
                    ui.c.cover(&d, b, k);
                    ui.c.pop();
                    mark(ui, b, "contrast");
                    (p.name.to_string(), c.live.is_none() && now.split(':').nth(1) == Some(p.id))
                }
                Tile::Photo(p) => {
                    ui.c.rr(b, k, th.text.a(0.07));
                    if let Some(t) = ui.cx.icons.thumb(p) {
                        ui.c.cover(&t, b, k)
                    }
                    let n = std::path::Path::new(p.rsplit(['\\', '/']).next().unwrap_or(p)).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                    (n, c.live.is_none() && c.wall() == Some(p))
                }
                Tile::Live(i) => {
                    let key = format!("live-{i}");
                    let p = match ui.cx.walls.get(&key) {
                        Some(p) => p.clone(),
                        None => {
                            let p = Arc::new(crate::live::still(*i, 21., 288, 180));
                            ui.cx.walls.insert(key, p.clone());
                            p
                        }
                    };
                    ui.c.cover(&p, b, k);
                    if c.lite {
                        ui.c.rr(b, k, th.win.a(0.45))
                    }
                    mark(ui, b, "play");
                    (crate::live::ALL[*i].0.to_string(), c.live.as_deref() == Some(crate::live::ALL[*i].0))
                }
                Tile::Film(id, n) => {
                    ui.c.rr(b, k, th.text.a(0.07));
                    if let Some(t) = crate::film::still(id).and_then(|p| ui.cx.icons.thumb(&p.to_string_lossy())) {
                        ui.c.cover(&t, b, k)
                    }
                    if c.lite {
                        ui.c.rr(b, k, th.win.a(0.45))
                    }
                    mark(ui, b, "play");
                    (n.clone(), c.live.as_deref() == Some(id))
                }
                Tile::More(_) => {
                    ui.c.rr(b, k, th.text.a(0.055));
                    let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                    ui.cx.icons.app(ui.c, "themestore", "Theme Store", "", R::center(b.cx(), b.cy() - 8., 38., 38.), 1., st, dk);
                    ui.c.text(r(b.x, b.cy() + 14., b.w, 16.), "Theme Store…", F(10.5, REG), th.text2, Al::C);
                    (String::new(), false)
                }
                Tile::AddFilm => {
                    ui.c.rr(b, k, th.text.a(0.055));
                    ui.c.sym_w("film", b.cx(), b.cy() - 9., 26., th.text.a(0.36), 1.9);
                    ui.c.circle(b.cx() + 14., b.cy() + 1., 6.6, th.text.a(0.36));
                    ui.c.sym_w("plus", b.cx() + 14., b.cy() + 1., 10., th.win, 3.);
                    ui.c.text(r(b.x, b.cy() + 12., b.w, 16.), "Add Video…", F(10.5, REG), th.text2, Al::C);
                    (String::new(), false)
                }
                Tile::Add => {
                    ui.c.rr(b, k, th.text.a(0.055));
                    ui.c.sym_w("image", b.cx(), b.cy() - 9., 26., th.text.a(0.36), 1.9);
                    ui.c.circle(b.cx() + 12., b.cy() + 1., 6.6, th.text.a(0.36));
                    ui.c.sym_w("plus", b.cx() + 12., b.cy() + 1., 10., th.win, 3.);
                    ui.c.text(r(b.x, b.cy() + 12., b.w, 16.), "Add Photo…", F(10.5, REG), th.text2, Al::C);
                    (String::new(), false)
                }
            };
            ui.c.stroke(b, k, 0.5, Col::BLACK.a(0.12));
            if on {
                ui.c.stroke(b.inset(-2.6), k + 2.6, 2.2, th.accent)
            }
            ui.c.text(r(b.x - 4., b.bottom() + 5., b.w + 8., 16.), &fit(&name, F(11., REG), b.w + 8., true), F(11., if on { SEMI } else { REG }), th.text, Al::C);
            if ui.click(hid(&format!("{title}{name}"), 7210 + if name.is_empty() { i } else { 0 }), b).clicked {
                match t {
                    Tile::Scene(p) => {
                        c.live = None;
                        // the look's own picture stays the look's own, so it changes along with it
                        c.set_wall((p.id != c.look.scene()).then(|| format!("scene:{}", p.id)))
                    }
                    Tile::Photo(p) => {
                        c.live = None;
                        c.set_wall(Some(p.clone()))
                    }
                    Tile::Live(i) if !c.lite => c.live = Some(crate::live::ALL[*i].0.into()),
                    Tile::Live(_) => {}
                    Tile::Film(id, _) if !c.lite => c.live = Some(id.clone()),
                    Tile::Film(..) => {}
                    Tile::AddFilm => ui.cx.send(Cmd::Picture("film".into())),
                    Tile::More(p) => ui.cx.send(Cmd::App("themestore".into(), (*p).into())),
                    Tile::Add => ui.cx.send(Cmd::PickWallpaper),
                }
            }
        }
        f.y += (show as f32 / cols as f32).ceil() * (hh + 28.) + 4.;
    }
    /// The color of Blades: with the accent, one of the colors, one of your own, or as it was painted.
    fn blades(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let mixes = c.blades == 9;
        let g = f.group(ui, if mixes { &[62., 112.] } else { &[62.] });
        let q = g[0];
        let to = match c.blades { 0 => "Your accent color", 10 => "As it was painted", 9 => "Your own", n => crate::theme::ACCENTS[n - 1].0 };
        lab(ui, q, "Color", to);
        const GOLD: u32 = 0xe08a2a;
        let auto = if c.accent == 0 && c.multi { rgb(GOLD) } else { th.accent };
        let own = Col(c.blades_own[0], c.blades_own[1], c.blades_own[2], 255);
        let mut x = q.right() - 12.;
        let l: Vec<(usize, Col)> = [0, 10].into_iter().chain(1..=9).map(|n| (n, match n { 0 => auto, 10 => rgb(GOLD), 9 => own, n => rgb(crate::theme::ACCENTS[n - 1].1) })).collect();
        for (n, k) in l.into_iter().rev() {
            let on = c.blades == n;
            let b = R::center(x, q.cy(), 23., 30.);
            let o = ui.click(hid("blades", n), b);
            let z = ui.anim(hid("bladesz", n), if o.held { 7.2 } else { 8. }, 24.);
            if n == 0 {
                // half of it the color it has now, half the wheel of all others: it changes by itself
                ui.c.circle(x, b.cy(), z, k);
                ui.c.sym_w("sparkles", x, b.cy(), 10., Col::WHITE, 2.2)
            } else if n == 9 {
                look::wheel(ui, x, b.cy(), z);
                ui.c.circle(x, b.cy(), z * 0.42, k)
            } else { ui.c.circle(x, b.cy(), z, k) }
            ui.c.ring(x, b.cy(), z - 0.3, 0.6, Col::BLACK.a(0.14));
            if on { ui.c.ring(x, b.cy(), 10.6, 1.8, if n == 9 { own } else { k }) }
            if o.clicked { c.blades = n }
            x -= if n == 10 { 26. } else { 24. }
        }
        if mixes { self.mix(ui, g[1], "blades", &mut c.blades_own) }
    }
    pub(super) fn wallpapers(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        // ---- the picture in use, and what it's called
        let b = r(f.x + 2., f.y + 4., 168., 105.);
        let now = wallpaper::in_use(c, th.dark);
        let built = wallpaper::built_in(&now, th.dark);
        let name = if let Some(l) = &c.live {
            if let Some((p, _)) = ui.cx.wall.full.clone() {
                ui.c.cover(&p, b, 7.)
            }
            if l.starts_with("film:") { crate::film::name(l) } else { l.clone() }
        } else if let Some((id, d)) = built {
            let p = pic(ui.cx, id, d);
            ui.c.cover(&p, b, 7.);
            let p = wallpaper::find(id).unwrap();
            if p.place.is_empty() || p.place == p.name { p.name.to_string() } else { format!("{}, {}", p.name, p.place) }
        } else {
            let path = now.split_once('|').map_or(now.as_str(), |p| p.1);
            ui.c.rr(b, 7., th.text.a(0.07));
            if let Some(t) = ui.cx.icons.thumb(path) {
                ui.c.cover(&t, b, 7.)
            }
            if c.wall().is_some_and(|w| w.starts_with("own:")) { "Your picture".into() } else { path.rsplit(['\\', '/']).next().unwrap_or("Your photo").to_string() }
        };
        ui.c.stroke(b, 7., 0.5, Col::BLACK.a(0.14));
        let mut g = Form { x: b.right() + 12., w: f.w - b.w - 14., y: b.y, top: b.y };
        let q = g.group(ui, &[38., 38.]);
        ui.c.text(q[0], &fit(&name, F(13., REG), q[0].w, true), F(13., REG), th.text, Al::L);
        let own = c.wall().is_none() && c.live.is_none();
        if sw(ui, q[1], "Follow the theme", "", own) != own {
            c.live = None;
            c.set_wall(own.then(|| format!("scene:{}", c.look.scene())));
            if !own {
                c.wallpaper = None
            }
        }
        let y = g.y - 5.;
        let mut x = f.x + f.w;
        for (t, p) in [("Lock Screen…", "Lock Screen"), ("Themes…", "Themes")] {
            let w = measure(t, F(13., REG)) + 26.;
            x -= w;
            if ui.button(hid(t, 722), r(x, y, w, 24.), t, false) {
                self.show(p)
            }
            x -= 8.;
        }
        f.y = b.bottom().max(y + 24.) + 14.;
        ui.c.rect(r(f.x - 20., f.y, f.w + 40., 0.7), th.sep);
        f.y += 12.;
        if built.is_some_and(|b| b.0 == wallpaper::BLADES) && c.live.is_none() { self.blades(ui, f, c) }
        let g = f.group(ui, &[46., 46.]);
        let each = sw(ui, g[0], "Each theme keeps its own", &format!("What you choose here is for {} only", c.look.name()), c.wall_each);
        if each != c.wall_each {
            // the picture stays, only who it belongs to changes
            let w = c.wall().cloned();
            c.wall_each = each;
            c.set_wall(w)
        }
        let two = c.wall().is_some_and(|w| crate::pictures::pair(w).is_some_and(|p| p.1.is_some()));
        if act(ui, g[1], "Your own picture", if two { "Has one for light and one for dark mode" } else { "HEIC is best: one file can hold a light and a dark picture" }, "Choose…") {
            ui.cx.send(Cmd::Picture("wall".into()))
        }
        if c.wall().is_some_and(|w| built_photo(w)) && ui.button(hid("wd", 0), r(g[1].right() - 200., g[1].cy() - 12., 112., 24.), "Dark Mode…", false) {
            ui.cx.send(Cmd::Picture("wall-dark".into()))
        }
        // ---- everything there is to choose from
        self.strip(ui, f, c, 1, "Dynamic Wallpapers", wallpaper::ART.iter().map(|l| &l.0).chain(wallpaper::DRAWN.iter().map(|l| &l.0)).map(Tile::Scene).collect());
        self.strip(ui, f, c, 0, "Landscape", wallpaper::LAND.iter().map(|l| Tile::Scene(&l.0)).collect());
        if !crate::plat::mac() {
            let oled = crate::live::OLED;
            self.strip(ui, f, c, 3, "Live Wallpapers", crate::film::all().into_iter().map(|(i, n)| Tile::Film(i, n)).chain((0..crate::live::ALL.len()).rev().filter(|i| !oled.contains(i)).map(Tile::Live)).chain([Tile::AddFilm, Tile::More("live")]).collect());
            self.strip(ui, f, c, 4, "Live Wallpapers for OLED", oled.into_iter().map(Tile::Live).chain([Tile::More("oled")]).collect());
            if c.lite {
                let g = f.group(ui, &[40.])[0];
                lab(ui, g, "Lite mode keeps wallpapers still", "");
            } else if c.live.is_some() {
                let g = f.group(ui, &[46., 46.]);
                lab(ui, g[0], "Frames a second", "Fewer is easier on the graphics card");
                for (i, n) in [0u32, 15, 30, 60].into_iter().enumerate() {
                    if ui.button(hid("lvf", i), r(g[0].right() - (4 - i) as f32 * 52., g[0].cy() - 12., 48., 24.), &if n == 0 { "Still".to_string() } else { n.to_string() }, c.live_fps == n) {
                        c.live_fps = n
                    }
                }
                c.live_battery = sw(ui, g[1], "Keep moving on battery", "Always still while an app covers the screen or a game runs", c.live_battery);
                if let Some(l) = c.live.clone().filter(|l| l.starts_with("film:")) {
                    let g = f.group(ui, &[46.])[0];
                    if act(ui, g, &crate::film::name(&l), "Your original file stays where it is", "Remove") {
                        c.live = None;
                        crate::film::remove(&l)
                    }
                }
            }
        }
        let mut v: Vec<Tile> = c.photos.iter().map(|p| Tile::Photo(p.clone())).collect();
        v.insert(0, Tile::Add);
        v.push(Tile::More("wallpapers"));
        self.strip(ui, f, c, 2, "Your Photos", v);
    }
    pub(super) fn widgets(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        use super::super::widgets::{one, KINDS};
        let th = ui.cx.th.clone();
        // ---- all there are, as they look; a click puts one on the desktop or takes it away
        let cols = if f.w > 640. { 4. } else { 3. };
        let g = 14.;
        let w = (f.w - (cols - 1.) * g) / cols;
        let k = (w / 164.).min(1.);
        for (i, (id, name, _, wide)) in KINDS.iter().enumerate() {
            let b = r(f.x + (i as f32 % cols) * (w + g), f.y + 4. + (i as f32 / cols).floor() * (164. * k + 34.), w, 164. * k);
            let resp = ui.click(hid(id, 970), b);
            let on = c.widgets.iter().any(|w| w.kind == *id);
            let ww = if *wide { 344. } else { 164. };
            let z = if *wide { (w / 344.).min(k) } else { k };
            let q = R::center(b.cx(), b.cy(), ww, 164.);
            ui.c.push(q.inset(-24.), 1.);
            one(ui, id, q);
            ui.c.pop_scaled(z, b.cx(), b.cy());
            ui.c.text(r(b.x, b.bottom() + 6., b.w, 18.), name, F(12.5, if on { SEMI } else { REG }), th.text, Al::C);
            let m = (b.right() - 8., b.cy() - 82. * z + 8.);
            if on {
                ui.c.circle(m.0, m.1, 10., th.accent);
                ui.c.sym_w("check", m.0, m.1, 12., Col::WHITE, 3.2)
            } else if resp.hover {
                ui.c.circle(m.0, m.1, 10., rgb(0x34c759));
                ui.c.sym_w("plus", m.0, m.1, 12., Col::WHITE, 3.2)
            }
            if resp.clicked {
                let h = ui.cx.screen.1 - th.bar_h - th.panel_h - 80.;
                super::super::widgets::toggle(&mut c.widgets, id, super::super::widgets::rows(h))
            }
        }
        f.y += (KINDS.len() as f32 / cols).ceil() * (164. * k + 34.) + 12.;
        f.head(ui, "Weather");
        let g = f.group(ui, &[46., 46.]);
        lab(ui, g[0], "City", if c.city.is_empty() { "Only the city you pick is looked up" } else { &c.city });
        let b = r(g[0].right() - 200., g[0].cy() - 13., 200., 26.);
        ui.field(hid("wd-city", 0), b, &mut self.town, "Search for a city", F(13., REG), false);
        c.fahrenheit = sw(ui, g[1], "Fahrenheit", "Off for Celsius", c.fahrenheit);
        if !self.town.trim().is_empty() {
            match crate::weather::find(&self.town) {
                None => {
                    let q = f.group(ui, &[36.])[0];
                    lab(ui, q, "Looking…", "");
                    ui.m.animating = true
                }
                Some(l) if l.is_empty() => {
                    let q = f.group(ui, &[36.])[0];
                    lab(ui, q, "No city by that name", "")
                }
                Some(l) => {
                    let q = f.group(ui, &vec![44.; l.len()]);
                    for (p, q) in l.iter().zip(&q) {
                        if act(ui, *q, &p.name, &p.region, "Use") {
                            (c.city, c.city_at) = (p.name.clone(), p.at);
                            self.town.clear()
                        }
                    }
                }
            }
        }
        f.head(ui, "Sticky note");
        let q = f.group(ui, &[46.])[0];
        let b = r(q.x, q.cy() - 13., q.w, 26.);
        ui.field(hid("wd-note", 0), b, &mut c.sticky, "What to write on it", F(13., REG), false);
        if c.sticky.chars().count() > 240 {
            c.sticky = c.sticky.chars().take(240).collect()
        }
        f.y += 4.;
        ui.c.text(r(f.x + 4., f.y, f.w, 18.), "Drag widgets on the desktop to move them. Right-click one to take it away. Weather by Open-Meteo.com.", F(11.5, REG), th.text2, Al::L);
        f.y += 26.
    }
    pub(super) fn themes(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let mut gone = None;
        for (t, v) in [("Built In", vec![Look::GoldenGate, Look::SimpleOS]), ("From the Theme Store", c.looks.clone())] {
            if v.is_empty() {
                continue
            }
            f.head(ui, t);
            let gap = 14.;
            let w = (f.w - gap) / 2.;
            let h = w * 0.60;
            for (i, l) in v.iter().enumerate() {
                let b = r(f.x + (i % 2) as f32 * (w + gap), f.y + 2. + (i / 2) as f32 * (h + 64.), w, h);
                let on = c.look == *l && c.custom.is_empty();
                let resp = ui.click(hid(l.name(), 723), r(b.x, b.y, b.w, b.h + 54.));
                super::super::setup::mini(ui, *l, th.dark, b);
                ui.c.stroke(b, 8., 0.6, Col::BLACK.a(0.16));
                if on {
                    ui.c.stroke(b.inset(-3.2), 11., 2.6, th.accent)
                } else if resp.hover {
                    ui.c.stroke(b.inset(-2.), 10., 1.4, th.text.a(0.25))
                }
                let nm = if *l == Look::GoldenGate { "macOS 27".to_string() } else if l.built_in() || l.fam() == Fam::Mac { l.name().to_string() } else { format!("{} {}", l.name(), l.version()) };
                let nw = ui.c.text(r(b.x + 2., b.bottom() + 6., b.w, 17.), nm.trim(), F(13., SEMI), th.text, Al::L);
                if on {
                    ui.c.sym_w("check", b.x + nw + 14., b.bottom() + 15., 13., th.accent, 3.2);
                }
                // what sets it apart, so two that look alike can be told apart
                ui.c.para(r(b.x + 2., b.bottom() + 23., b.w - 2., 14.), l.traits(), F(11., REG), th.text2, 14., 2, Al::L);
                // one from the store can go again
                let x = R::center(b.right() - 14., b.y + 14., 22., 22.);
                if !l.built_in() && !on && resp.hover {
                    let p = ui.click(hid(l.name(), 724), x);
                    ui.c.circle(x.cx(), x.cy(), 10., Col::BLACK.a(if p.hover { 0.7 } else { 0.5 }));
                    ui.c.sym_w("x", x.cx(), x.cy(), 11., Col::WHITE, 2.8);
                    if p.clicked {
                        gone = Some(*l);
                        continue
                    }
                }
                if resp.clicked && !on {
                    crate::custom::leave(c);
                    c.look = *l;
                }
            }
            f.y += v.len().div_ceil(2) as f32 * (h + 64.) + 2.;
        }
        if let Some(l) = gone {
            c.looks.retain(|x| *x != l)
        }
        f.y += 6.;
        let g = f.group(ui, &[46.])[0];
        if act(ui, g, "Theme Store", "20 more looks by us, and themes and wallpapers by other people", "Open") {
            ui.cx.send(Cmd::App("themestore".into(), String::new()))
        }
        for (title, mine) in [("Your themes", crate::custom::all()), ("Made in the Theme Maker", crate::custom::examples())] {
            if mine.is_empty() {
                continue
            }
            f.head(ui, title);
            let gap = 14.;
            let w = (f.w - gap) / 2.;
            let h = w * 0.60;
            for (i, (slug, t)) in mine.iter().enumerate() {
                let b = r(f.x + (i % 2) as f32 * (w + gap), f.y + 2. + (i / 2) as f32 * (h + 50.), w, h);
                let on = c.custom == *slug;
                let resp = ui.click(hid(slug, 724), b);
                mini_theme(ui, t, slug, th.dark, b);
                ui.c.stroke(if on { b.inset(-3.2) } else { b }, if on { 11. } else { 8. }, if on { 2.6 } else { 0.6 }, if on { th.accent } else { Col::BLACK.a(0.16) });
                ui.c.text(r(b.x + 2., b.bottom() + 6., b.w - 60., 17.), &crate::tongue::own(&t.name), F(13., SEMI), th.text, Al::L);
                let by = if t.author.is_empty() { format!("From {}", t.base().name()) } else { format!("By {}, from {}", t.author, t.base().name()) };
                ui.c.text(r(b.x + 2., b.bottom() + 23., b.w - 60., 15.), &fit(&by, F(11., REG), b.w - 60., false), F(11., REG), th.text2, Al::L);
                if ui.button(hid(slug, 725), r(b.right() - 54., b.bottom() + 10., 54., 24.), "Edit", false) {
                    ui.cx.send(Cmd::Maker(slug.clone()))
                } else if resp.clicked && !on {
                    ui.cx.send(Cmd::ThemeOn(slug.clone()))
                }
            }
            f.y += mine.len().div_ceil(2) as f32 * (h + 50.) + 4.;
        }
        let g = f.group(ui, &[46.])[0];
        let own = c.wall().is_none() && c.live.is_none();
        if sw(ui, g, "Each theme brings its own wallpaper", "Off keeps the picture you have when you change themes", own) != own {
            c.live = None;
            c.set_wall(own.then(|| format!("scene:{}", c.look.scene())));
            if !own {
                c.wallpaper = None
            }
        }
        self.style_options(ui, f, c);
        f.head(ui, "Make it yours");
        let g = f.group(ui, &[46., 46., 46., 46., 46.]);
        if act(ui, g[0], "Theme Maker", "Build your own from any of these, without code", "Open") {
            ui.cx.send(Cmd::Maker(String::new()))
        }
        if act(ui, g[1], "Customize", "Quick changes to corners, glass, colors and sizes", "Open") {
            self.show("Customize")
        }
        if act(ui, g[2], "Mods", "Themes, taskbars and lock screens by other people", "Open") {
            self.show("Mods")
        }
        if act(ui, g[3], "Documentation", "How to make a theme, taskbar or lock screen", "Read") {
            ui.cx.send(Cmd::Docs("themes".into()))
        }
        if act(ui, g[4], "Run setup again", "Walk through the welcome screens from the start", "Start…") {
            ui.cx.send(Cmd::SetupAgain)
        }
    }
}

/// Whether a wallpaper is somebody's picture, not one of ours.
fn built_photo(w: &str) -> bool {
    wallpaper::built_in(w, false).is_none()
}
/// A little desktop in someone's theme.
pub fn mini_theme(ui: &mut Ui, t: &crate::custom::Custom, slug: &str, dark: bool, b: R) {
    let mut x = Config { look: t.base(), mode: if dark { Mode::Dark } else { Mode::Light }, ..Default::default() };
    Arc::new(t.clone()).enter(&mut x, slug);
    let dark = x.dark();
    let id = t.wallpaper.as_deref().and_then(|w| wallpaper::built_in(w, dark)).map_or(t.base().scene(), |w| w.0);
    let own = t.wallpaper.as_deref().and_then(|w| crate::pictures::wall(w, dark)).and_then(|p| ui.cx.icons.thumb(&p.to_string_lossy()));
    let p = own.map_or_else(|| pic(ui.cx, id, dark), |p| Arc::new((*p).clone()));
    super::super::setup::mini_of(ui, &crate::theme::Theme::new(&x), &p, b)
}
