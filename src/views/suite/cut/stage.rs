// The window: how its parts are arranged in each of the four layouts, the film itself, and what plays it.
const DARK: Col = Col(17, 17, 20, 255);
fn px(h: f32) -> u32 { ((h.max(90.) as u32).div_ceil(90) * 90).min(1080) }
/// The film, tiny and out of focus.
fn aura(p: Option<&Pixmap>) -> Pixmap {
    let mut o = Pixmap::new(112, 70).unwrap();
    match p {
        Some(p) => { let q = shrink(p.clone(), 224); let t = tiny_skia::Transform::from_scale(112. / q.width() as f32, 70. / q.height() as f32); o.draw_pixmap(0, 0, q.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, t, None) }
        // nothing is there yet: evening light
        None => for y in 0..70 { for x in 0..112 { let (u, v) = (x as f32 / 111., y as f32 / 69.); let b = |cx: f32, cy: f32, r: f32| (1. - (((u - cx) * 1.5).powi(2) + (v - cy).powi(2)).sqrt() / r).clamp(0., 1.).powi(2); let (a, c, d) = (b(0.18, 0.2, 0.9), b(0.86, 0.35, 0.9), b(0.5, 1.05, 0.8)); let i = (y * 112 + x) * 4; let m = |k: f32, l: f32, n: f32, z: f32| (z + a * k + c * l + d * n).min(255.) as u8; o.data_mut()[i..i + 4].copy_from_slice(&[m(90., 214., 40., 14.), m(48., 92., 84., 14.), m(196., 70., 160., 22.), 255]) } },
    }
    ct::look::blur(&mut o, 9.);
    ct::look::grade(&mut o, &Grade { rich: 0.35, light: -0.36, ..Default::default() });
    // even a white film leaves the words readable
    for c in o.data_mut().chunks_exact_mut(4) { for v in &mut c[..3] { *v = (*v as f32 * 0.62 + 7.) as u8 } c[3] = 255 }
    o
}
impl Cut {
    fn window(&mut self, ui: &mut Ui, k: &Kit) {
        let old = ui.cx.th.clone();
        if self.dark.as_ref().is_none_or(|d| d.1 != old.accent || d.0.look != old.look) {
            let mut c = ui.cx.cfg.clone();
            c.mode = crate::config::Mode::Dark;
            let mut t = crate::theme::Theme::new(&c);
            t.accent = old.accent;
            self.dark = Some((t, old.accent))
        }
        ui.cx.th = self.dark.as_ref().unwrap().0.clone();
        self.hear();
        if self.note.1 > 0. { self.note.1 -= ui.dt; ui.m.animating = true }
        ui.c.rect(k.q, DARK);
        if let Some(i) = self.setup { return self.setup_page(ui, k, i) }
        if !self.open { return self.shelf_page(ui, k) }
        if self.kept.elapsed().as_secs() > 12 { self.kept = std::time::Instant::now(); self.keep() }
        let own = self.prefs.layout == 0;
        // the glass has something to bend
        if self.aura.as_ref().is_none_or(|a| a.0.elapsed().as_millis() > 260 && self.player.as_ref().is_some_and(|p| p.playing())) { self.aura = Some((std::time::Instant::now(), Arc::new(aura(self.pic.as_deref())))) }
        ui.c.cover(&self.aura.as_ref().unwrap().1, k.q, 0.);
        if !own { ui.c.rect(k.q, Col(12, 12, 14, 150)) }
        self.head(ui, k);
        let a = r(k.q.x, k.q.y + k.bar, k.q.w, k.q.h - k.bar);
        self.keys(ui);
        let area = k.q;
        match self.prefs.layout { 0 => self.simple(ui, a, area), 1 => self.pages(ui, a, area), 2 => self.panels(ui, a, area), _ => self.story(ui, a, area) }
        self.bringing(ui);
        if self.rev != self.shown && !self.still {
            self.shown = self.rev;
            let p = Arc::new(self.p.clone());
            if self.player.is_none() { self.player = Some(Player::new()) }
            let h = px(self.tl);
            self.player.as_mut().unwrap().show(p, h)
        }
        if let Some(p) = &self.player { let (q, new) = p.picture(); if new { self.pic = q; if !p.playing() { self.aura = None } } if p.playing() { ui.m.blink = true; ui.m.pace = 0.016 } }
        if self.seen.busy() > 0 || self.going.is_some() || self.mic.is_some() { ui.m.blink = true; ui.m.pace = ui.m.pace.min(0.12) }
        if ui.i.released { self.grab = None; self.hint = None; self.snapped = None }
        self.toast(ui, a)
    }
    fn toast(&mut self, ui: &mut Ui, a: R) {
        let k = ui.anim(hid("ct-note", 0), (self.note.1 > 0.) as u8 as f32, 12.);
        if k < 0.02 { return }
        let f = F(13., MED);
        let t = fit(&self.note.0, f, a.w - 120., false);
        let b = R::center(a.cx(), a.y + 26. - (1. - k) * 14., measure(&t, f) + 36., 34.);
        self.pane(ui, b, 17., a, 0.6);
        ui.c.text(b, &t, f, Col::WHITE.a(k), Al::C);
    }
    /// A piece of glass. `clear` from 0, frosted, to 1.
    fn pane(&self, ui: &mut Ui, q: R, rad: f32, area: R, clear: f32) {
        let _ = area;
        let Some(a) = self.aura.as_ref().filter(|_| !ui.cx.cfg.lite) else { ui.c.rr(q, rad, Col(30, 30, 34, 245)); return ui.c.stroke(q, rad, 0.8, Col::WHITE.a(0.1)) };
        let w = ui.c.size();
        let all = r(0., 0., w.0 as f32 / ui.c.s, w.1 as f32 / ui.c.s);
        ui.c.shadow(q, rad, 20., 6., Col::BLACK.a(0.34));
        ui.c.glass_over(&a.1, all, q, rad, Lens2 { tint: Col(30, 30, 36, (150. - 96. * clear) as u8), lens: 0.6 + 0.4 * clear, rim: 0.7 + 0.5 * clear, sat: 1.4, frost: 0.9 - 0.45 * clear, side: 0.3 });
        if clear > 0.4 { ui.c.rr_grad(q, rad, Col::WHITE.a(0.13 * clear), Col::WHITE.a(0.), false) }
    }
    fn head(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let mut x = k.q.x + k.left.max(14.) + 8.;
        let b = r(x, k.cy - 16., 34., 32.);
        if key(ui, hid("ct-home", 0), b, "house", Col::WHITE.a(0.9), true) { self.act_self("shelf"); }
        x += 40.;
        let f = F(13.5, SEMI);
        let n = fit(&crate::tongue::own(&self.p.name), f, 220., true);
        ui.c.text(r(x, k.cy - 16., 230., 32.), &n, f, Col::WHITE, Al::L);
        let s = format!("{} × {}  ·  {} fps", self.p.size.0, self.p.size.1, (self.p.fps * 100.).round() / 100.);
        let b = r(x + measure(&n, f) + 12., k.cy - 12., measure(&s, F(11.3, REG)) + 28., 24.);
        let o = ui.click(hid("ct-form", 0), b);
        ui.c.rr(b, 12., Col::WHITE.a(if o.hover { 0.16 } else { 0.08 }));
        ui.c.text(r(b.x + 10., b.y, b.w, b.h), &s, F(11.3, REG), Col::WHITE.a(0.75), Al::L);
        ui.c.sym_w("chevron-down", b.right() - 11., b.cy(), 10., Col::WHITE.a(0.7), 2.6);
        if o.clicked {
            let now = self.p.size;
            let mut l: Vec<Item> = [("Wide, 1080p", (1920, 1080)), ("Wide, 4K", (3840, 2160)), ("Upright, for phones", (1080, 1920)), ("Square", (1080, 1080)), ("Portrait, 4:5", (1080, 1350)), ("Cinema, 21:9", (2560, 1080))].iter().enumerate().map(|(i, s)| Item::new(s.0, todo("cut", &format!("size:{i}"))).on(now == s.1)).collect();
            l.push(Item::sep());
            for v in [23.976, 24., 25., 29.97, 30., 50., 59.94, 60., 120.] { l.push(Item::new(&format!("{v} pictures a second"), todo("cut", &format!("fps:{v}"))).on((self.p.fps - v).abs() < 0.005)) }
            drop_down(ui, b, l)
        }
        // from the right: share, more, forward and back
        let mut x = k.q.right() - k.right.max(14.);
        let b = r(x - 82., k.cy - 15., 82., 30.);
        let o = ui.click(hid("ct-out", 0), b);
        ui.c.rr(b, 15., th.accent.mix(Col::BLACK, if o.held { 0.2 } else { 0. }));
        if let Some(g) = &self.going {
            let v = g.st.done.load(std::sync::atomic::Ordering::Relaxed) as f32 / 10_000.;
            ui.c.push(b, 1.);
            ui.c.rect(r(b.x, b.y, b.w * v, b.h), Col::WHITE.a(0.25));
            ui.c.pop();
            ui.c.text(b, &format!("{:.0} %", v * 100.), F(12.8, SEMI), Col::WHITE, Al::C);
        } else { ui.c.text(b, "Export", F(12.8, SEMI), Col::WHITE, Al::C); }
        if o.clicked { if self.prefs.layout == 1 { self.page = 4 } else { self.deliver = true } }
        x = b.x - 8.;
        for (i, (s, on)) in [("ellipsis", true), ("redo-2", !self.next.is_empty()), ("undo-2", !self.past.is_empty())].into_iter().enumerate() {
            let b = r(x - 32., k.cy - 16., 32., 32.);
            x -= 34.;
            if key(ui, hid("ct-head", i), b, s, Col::WHITE.a(0.9), on) {
                match i {
                    1 => self.undo(true),
                    2 => self.undo(false),
                    _ => {
                        let m = |n: &str, w: &str| Item::new(n, todo("cut", w));
                        let lay = LAYOUTS.iter().enumerate().map(|(i, l)| m(l.0, &format!("layout:{i}")).on(self.prefs.layout == i)).collect();
                        let l = vec![m("New Project", "new").i("plus"), Item::new("Open…", self.picking()).i("folder-open"), Item::new("Add a Video From a Link…", Cmd::App("video".into(), "cutlink".into())).i("link-2"), m("Save", "save").i("save"), Item::sep(), Item::sub("Layout", lay), m("Storyline Without Gaps", "loose").on(self.p.magnet), m("Another Picture Track", "lane:0"), m("Another Sound Track", "lane:1"), Item::sep(), m("Save the Titles as Subtitles", "words")];
                        drop_down(ui, b, l)
                    }
                }
            }
        }
    }
    fn act_self(&mut self, w: &str) { if w == "shelf" { self.keep(); self.open = false; self.player = None } }
    fn picking(&self) -> Cmd { let all: Vec<String> = ct::FILMS.iter().chain(ct::PHOTOS).chain(ct::SOUNDS).chain(&[ct::ENDING, "srt"]).map(|x| format!("*.{x}")).collect(); Cmd::App("suite-picks".into(), format!("cut\nFilms, photos, sound and projects\n{}", all.join(";"))) }
    fn keys(&mut self, ui: &mut Ui) {
        if ui.m.focus != 0 || !ui.i.focused || self.grab.is_some() { return }
        let f = self.p.frame();
        let t = self.now();
        for c in ui.i.text.clone().chars() {
            match c { ' ' | 'k' => self.toggle(1.), 'l' => self.toggle_to(2.), 'j' => self.toggle_to(-1.), 's' => self.split(), 'b' => self.blade = !self.blade, 'v' => self.blade = false, 'm' => { self.mark(); self.p.marks.push(ct::Mark { at: t, ..Default::default() }) } '+' | '=' => self.zoom_at(1.3, None), '-' => self.zoom_at(1. / 1.3, None), '0' => self.fitted = false, _ => {} }
        }
        let step = if ui.i.shift { 1. } else { f };
        for k in ui.i.keys.clone() {
            match k {
                Key::Left => self.seek(t - step), Key::Right => self.seek(t + step), Key::Home => self.seek(0.), Key::End => { let e = self.p.end(); self.seek(e) }
                Key::Up | Key::Down => { let e = self.p.edges(&[]); let n = if k == Key::Up { e.iter().rev().find(|x| **x < t - f * 0.5) } else { e.iter().find(|x| **x > t + f * 0.5) }; if let Some(n) = n.copied() { self.seek(n) } }
                Key::Del | Key::Back => self.delete(ui.i.shift),
                Key::Esc => { self.sel.clear(); self.blade = false }
                Key::Cmd('z') => self.undo(ui.i.shift), Key::Cmd('y') => self.undo(true), Key::Cmd('b') => self.split(), Key::Cmd('s') => { self.changed = true; self.keep(); self.say("Saved") }
                Key::Cmd('c') => self.clipboard = self.sel.iter().filter_map(|i| self.p.clip(*i).cloned()).collect(),
                Key::Cmd('x') => { self.clipboard = self.sel.iter().filter_map(|i| self.p.clip(*i).cloned()).collect(); self.delete(false) }
                Key::Cmd('v') => self.paste(),
                Key::Cmd('a') => self.sel = self.p.ways().into_iter().filter_map(|w| self.p.lane(w)).flat_map(|l| &l.clips).map(|c| c.id).collect(),
                Key::Cmd('i') => ui.cx.send(self.picking()),
                Key::Cmd('e') => self.deliver = true,
                Key::Cmd('j') => self.part = Some(6),
                _ => {}
            }
        }
    }
    fn toggle(&mut self, v: f32) { if let Some(p) = &mut self.player { if p.playing() { p.pause() } else { p.play(v) } } }
    fn toggle_to(&mut self, v: f32) { if let Some(p) = &mut self.player { if p.playing() { p.pause() } p.play(v) } }

    // ------------------------------------------------------------ the four layouts

    /// Our own: the film in front of everything, a dock, and glass that comes when it is needed.
    fn simple(&mut self, ui: &mut Ui, a: R, area: R) {
        let th = ui.cx.th.clone();
        let tl = (a.h * 0.345).clamp(176., 260.);
        let t = r(a.x + 12., a.bottom() - tl - 12., a.w - 24., tl);
        let row = t.y - 58.;
        self.pane(ui, t, 24., area, 0.15);
        self.timeline(ui, r(t.x + 8., t.y + 6., t.w - 16., t.h - 12.), true);
        // drawers slide out from the sides
        let l = ui.anim(hid("ct-left", 0), self.part.is_some() as u8 as f32, 15.);
        let rr = ui.anim(hid("ct-right", 0), !self.sel.is_empty() as u8 as f32, 15.);
        let (lw, rw) = (272., 268.);
        let top = a.y + 2.;
        let room = r(a.x + 14. + l * (lw + 8.), top, a.w - 28. - l * (lw + 8.) - rr * (rw + 8.), row - top - 12.);
        self.viewer(ui, room);
        // where the row of controls is wider than the film, the drawers end above it
        let low = if room.w < 734. { row - 10. } else { t.y - 12. };
        if l > 0.02 { let q = r(a.x + 12. - (1. - l) * (lw + 20.), top, lw, low - top); self.pane(ui, q, 22., area, 0.2); if let Some(p) = self.part { self.library(ui, q, p, true) } }
        if rr > 0.02 { let q = r(a.right() - 12. - rw + (1. - rr) * (rw + 20.), top, rw, low - top); self.pane(ui, q, 22., area, 0.2); if rr > 0.5 { self.inspector(ui, q) } }
        // the dock, between the film and the timeline
        let mid = room.cx();
        let w = PARTS.len() as f32 * 46. + 16.;
        let left = 214.;
        let dock = r(mid - (left + 8. + w + 8. + 150.) / 2. + left + 8., row, w, 46.);
        let play = r(dock.x - 8. - left, row, left, 46.);
        self.pane(ui, play, 23., area, 0.7);
        self.transport(ui, play);
        self.pane(ui, dock, 23., area, 0.95);
        self.rim(ui, dock);
        let mids: Vec<f32> = (0..PARTS.len()).map(|i| dock.x + 31. + i as f32 * 46.).collect();
        let mut d = std::mem::take(&mut self.drip);
        let got = d.draw(ui, hid("ct-dock", 0), dock, &mids, 42., self.part, th.accent, &|ui, i, x, k, c| ui.c.sym_w(PARTS[i].0, x, dock.cy(), 19.5 * k, c, 1.8));
        self.drip = d;
        if let Some(i) = got { self.part = if self.part == Some(i) { None } else { Some(i) } }
        for (i, x) in mids.iter().enumerate() { if ui.hot(R::center(*x, dock.cy(), 42., 40.)) && self.drip.still.is_none() { let f = F(11.5, MED); let b = R::center(*x, dock.y - 16., measure(PARTS[i].1, f) + 18., 22.); ui.c.rr(b, 11., Col(20, 20, 24, 225)); ui.c.text(b, PARTS[i].1, f, Col::WHITE, Al::C); } }
        let tools = r(dock.right() + 8., row, 150., 46.);
        self.pane(ui, tools, 23., area, 0.7);
        self.tools(ui, tools)
    }
    /// Color where the light breaks at the edge of clear glass.
    fn rim(&self, ui: &mut Ui, q: R) {
        for (y, a, b) in [(q.y, 0x9fe8ff, 0xffd9a8), (q.bottom() - 7., 0xffb27a, 0x8fd0ff)] { ui.clip_push(r(q.x, y, q.w, 7.)); ui.c.stroke(q.inset(1.6), q.h / 2. - 1.6, 1.1, rgb(a).a(0.34)); ui.c.stroke(q.inset(2.8), q.h / 2. - 2.8, 1., rgb(b).a(0.22)); ui.clip_pop() }
        ui.c.stroke(q.inset(0.5), q.h / 2. - 0.5, 1., Col::WHITE.a(0.32))
    }
    fn block(&self, ui: &mut Ui, q: R, area: R) { self.pane(ui, q, 14., area, 0.05) }
    /// A page for each step, with a bar of them along the bottom.
    fn pages(&mut self, ui: &mut Ui, a: R, area: R) {
        let th = ui.cx.th.clone();
        let w = PAGES.len() as f32 * 92. + 12.;
        let b = R::center(a.cx(), a.bottom() - 28., w, 42.);
        let g = 6.;
        let v = r(a.x + 8., a.y, a.w - 16., a.h - 56.);
        let tl = (v.h * 0.42).max(190.);
        match self.page {
            0 => { let (l, m) = (r(v.x, v.y, v.w * 0.58, v.h), r(v.x + v.w * 0.58 + g, v.y, v.w * 0.42 - g, v.h)); self.block(ui, l, area); self.library(ui, l, 0, false); self.block(ui, m, area); self.framed(ui, m) }
            2 => {
                let (sh, wh) = (54., 236f32.min(v.h * 0.42));
                let up = r(v.x, v.y, v.w, v.h - sh - wh - 2. * g);
                let sc = 270f32.min(v.w * 0.3);
                let m = r(up.x, up.y, up.w - sc - g, up.h);
                self.block(ui, m, area);
                self.framed(ui, m);
                let s = r(up.right() - sc, up.y, sc, up.h);
                self.block(ui, s, area);
                self.scopes(ui, s);
                let strip = r(v.x, up.bottom() + g, v.w, sh);
                self.block(ui, strip, area);
                self.clips_strip(ui, strip);
                let q = r(v.x, strip.bottom() + g, v.w, wh);
                self.block(ui, q, area);
                self.color_room(ui, q)
            }
            3 => {
                let rw = 268.;
                let up = r(v.x, v.y, v.w - rw - g, v.h * 0.3);
                self.block(ui, up, area);
                self.framed(ui, up);
                let t = r(v.x, up.bottom() + g, v.w - rw - g, v.h - up.h - g);
                self.block(ui, t, area);
                let bar = r(t.x, t.y, t.w - 40., 40.);
                self.row(ui, bar);
                self.timeline(ui, r(t.x + 6., t.y + 40., t.w - 50., t.h - 46.), false);
                self.meters(ui, r(t.right() - 38., t.y + 10., 28., t.h - 20.));
                let i = r(v.right() - rw, v.y, rw, v.h);
                self.block(ui, i, area);
                self.tab = 2;
                self.inspector(ui, i)
            }
            _ => {
                let lw = 276.;
                let last = self.page == 4;
                let up = v.h - tl - g;
                // the form is taller than what it stands beside
                let l = r(v.x, v.y, lw, if last { v.h } else { up });
                self.block(ui, l, area);
                if last { self.form(ui, l) } else { let p = self.part.unwrap_or(0); self.library(ui, l, p, false) }
                let rw = if last { 0. } else { 268. };
                let m = r(l.right() + g, v.y, v.w - lw - rw - if last { g } else { 2. * g }, up);
                self.block(ui, m, area);
                self.framed(ui, m);
                if !last { let i = r(v.right() - rw, v.y, rw, up); self.block(ui, i, area); self.inspector(ui, i) }
                let t = if last { r(l.right() + g, v.y + up + g, v.w - lw - g, tl) } else { r(v.x, v.y + up + g, v.w, tl) };
                self.block(ui, t, area);
                self.row(ui, r(t.x, t.y, t.w, 40.));
                self.timeline(ui, r(t.x + 6., t.y + 40., t.w - 44., t.h - 46.), false);
                self.meters(ui, r(t.right() - 32., t.y + 46., 22., t.h - 58.))
            }
        }
        self.pane(ui, b, 21., area, 0.9);
        self.rim(ui, b);
        let mids: Vec<f32> = (0..PAGES.len()).map(|i| b.x + 52. + i as f32 * 92.).collect();
        let mut d = std::mem::take(&mut self.drip);
        let got = d.draw(ui, hid("ct-pages", 0), b, &mids, 88., Some(self.page), th.accent, &|ui, i, x, k, c| { let w = measure(PAGES[i].1, F(12. * k, MED)); ui.c.sym_w(PAGES[i].0, x - w / 2. - 3., b.cy(), 15. * k, c, 1.9); ui.c.text(r(x - w / 2. + 9., b.y, w + 10., b.h), PAGES[i].1, F(12. * k, MED), c, Al::L); });
        self.drip = d;
        if let Some(i) = got { self.page = i }
    }
    /// Four panels, with the tools standing between files and timeline.
    fn panels(&mut self, ui: &mut Ui, a: R, area: R) {
        let g = 6.;
        let v = r(a.x + 8., a.y, a.w - 16., a.h - 8.);
        let (lw, up) = ((v.w * 0.34).clamp(270., 420.), v.h * 0.52);
        let q = [r(v.x, v.y, lw, up), r(v.x + lw + g, v.y, v.w - lw - g, up), r(v.x, v.y + up + g, lw * 0.86, v.h - up - g)];
        for q in q { self.block(ui, q, area) }
        if self.sel.is_empty() { ui.c.text(q[0], "Click a clip to change it", F(13., REG), Col::WHITE.a(0.45), Al::C); } else { self.inspector(ui, q[0]) }
        self.framed(ui, q[1]);
        let p = self.part.unwrap_or(0);
        self.library(ui, q[2], p, false);
        let t = r(q[2].right() + g + 40. + g, q[2].y, v.right() - q[2].right() - 2. * g - 40., q[2].h);
        let s = r(q[2].right() + g, t.y, 40., t.h);
        self.block(ui, s, area);
        for (i, (n, on)) in [("mouse-pointer", !self.blade), ("scissors", self.blade), ("magnet", self.p.magnet), ("undo-2", false), ("trash-2", false), ("flag", false)].into_iter().enumerate() {
            let b = r(s.x + 4., s.y + 6. + i as f32 * 36., 32., 32.);
            if self.tool_key(ui, hid("ct-side", i), b, if n == "magnet" { "link-2" } else { n }, on) { match i { 0 => self.blade = false, 1 => self.blade = true, 2 => { self.prefs.loose = !self.prefs.loose; self.touch(); self.remember(); } 3 => self.undo(false), 4 => self.delete(false), _ => { let t = self.now(); self.mark(); self.p.marks.push(ct::Mark { at: t, ..Default::default() }) } } }
        }
        self.block(ui, t, area);
        self.row(ui, r(t.x, t.y, t.w, 40.));
        self.timeline(ui, r(t.x + 6., t.y + 40., t.w - 44., t.h - 46.), false);
        self.meters(ui, r(t.right() - 32., t.y + 46., 22., t.h - 58.))
    }
    /// Files, film and settings above, one storyline below.
    fn story(&mut self, ui: &mut Ui, a: R, area: R) {
        let g = 6.;
        let v = r(a.x + 8., a.y, a.w - 16., a.h - 8.);
        let tl = (v.h * 0.40).max(180.);
        let (lw, rw, up) = (290., 268., v.h - tl - g);
        let q = [r(v.x, v.y, lw, up), r(v.x + lw + g, v.y, v.w - lw - rw - 2. * g, up), r(v.right() - rw, v.y, rw, up)];
        for q in q { self.block(ui, q, area) }
        let p = self.part.unwrap_or(0);
        self.library(ui, q[0], p, false);
        self.framed(ui, q[1]);
        self.inspector(ui, q[2]);
        let t = r(v.x, v.y + up + g, v.w, tl);
        self.block(ui, t, area);
        self.row(ui, r(t.x, t.y, t.w, 40.));
        self.timeline(ui, r(t.x + 6., t.y + 40., t.w - 12., t.h - 46.), false)
    }

    // ------------------------------------------------------------ film and controls

    fn framed(&mut self, ui: &mut Ui, q: R) {
        self.viewer(ui, r(q.x + 8., q.y + 8., q.w - 16., q.h - 54.));
        let b = r(q.x, q.bottom() - 44., q.w, 42.);
        self.transport(ui, R::center(b.cx(), b.cy(), 214f32.min(b.w), 42.))
    }
    fn tool_key(&self, ui: &mut Ui, id: u64, b: R, s: &str, on: bool) -> bool {
        let o = ui.click(id, b);
        let ac = ui.cx.th.accent;
        if on { ui.c.rr(b, b.h / 2., ac) } else if o.hover { ui.c.rr(b, b.h / 2., Col::WHITE.a(0.13)) }
        ui.c.sym_w(s, b.cx(), b.cy(), 16.5, Col::WHITE.a(if on || o.hover { 1. } else { 0.82 }), 1.9);
        o.clicked
    }
    fn transport(&mut self, ui: &mut Ui, q: R) {
        let on = self.player.as_ref().is_some_and(|p| p.playing());
        let t = self.now();
        let e = self.p.edges(&[]);
        for (i, s) in ["skip-back", if on { "pause" } else { "play" }, "skip-forward"].into_iter().enumerate() {
            let b = R::center(q.x + 26. + i as f32 * 34., q.cy(), 32., 32.);
            let o = ui.click(hid("ct-play", i), b);
            if o.hover { ui.c.circle(b.cx(), b.cy(), 16., Col::WHITE.a(0.13)) }
            ui.c.sym_w(s, b.cx() + if s == "play" { 1. } else { 0. }, b.cy(), if i == 1 { 20. } else { 15. }, Col::WHITE, 2.);
            if o.clicked { match i { 1 => self.toggle(1.), 0 => if let Some(x) = e.iter().rev().find(|x| **x < t - 0.05) { self.seek(*x) }, _ => if let Some(x) = e.iter().find(|x| **x > t + 0.05) { self.seek(*x) } } }
        }
        ui.c.text(r(q.x + 118., q.y, 92., q.h), &self.p.code(t), F(13.4, SEMI), Col::WHITE, Al::L);
    }
    /// Cut, delete, and how much of the film is seen.
    fn tools(&mut self, ui: &mut Ui, q: R) {
        for (i, (s, on)) in [("scissors", self.blade), ("trash-2", false)].into_iter().enumerate() {
            let b = R::center(q.x + 25. + i as f32 * 34., q.cy(), 32., 32.);
            if self.tool_key(ui, hid("ct-tool", i), b, s, on) { if i == 0 { let t = self.now(); if !self.blade && self.p.ways().iter().any(|w| self.p.lane(*w).is_some_and(|l| l.clips.iter().any(|c| c.at < t && c.end() > t))) && !ui.i.shift { self.split() } else { self.blade = !self.blade } } else { self.delete(false) } }
        }
        let mut v = ((self.zoom / 2.).ln() / 200f32.ln()).clamp(0., 1.);
        let s = r(q.x + 82., q.cy() - 10., q.w - 100., 20.);
        if ui.slider(hid("ct-zoom", 0), s, &mut v) { let z = 2. * 200f32.powf(v); let k = z / self.zoom; self.zoom_at(k, None) }
    }
    /// The bar above the timeline in the three familiar layouts.
    fn row(&mut self, ui: &mut Ui, q: R) {
        let n = if self.prefs.layout == 1 && self.page == 3 { 0 } else { PARTS.len() };
        for i in 0..n {
            let b = r(q.x + 8. + i as f32 * 34., q.cy() - 15., 30., 30.);
            if self.tool_key(ui, hid("ct-part", i), b, PARTS[i].0, self.part.unwrap_or(0) == i) { self.part = Some(i) }
        }
        let t = r(q.right() - 158., q.y, 150., q.h);
        self.tools(ui, t)
    }
    fn viewer(&mut self, ui: &mut Ui, q: R) {
        if q.w < 40. || q.h < 40. { return }
        // the height that is worth making
        let h = q.h * ui.c.s;
        let slow = self.player.as_ref().is_some_and(|p| p.playing() && p.pace() < self.p.fps * 0.8 && p.pace() > 0.);
        let want = if slow { (px(self.tl) as f32 * 0.7).max(270.) } else if self.player.as_ref().is_some_and(|p| p.playing()) { px(self.tl) as f32 } else { h };
        if px(want) != px(self.tl) { self.tl = want; self.shown = 0 }
        let k = (q.w / self.p.size.0 as f32).min(q.h / self.p.size.1 as f32);
        let v = R::center(q.cx(), q.cy(), self.p.size.0 as f32 * k, self.p.size.1 as f32 * k);
        let rad = 14f32.min(v.h * 0.05);
        if self.p.end() == 0. && self.pic.is_none() || self.p.end() == 0. {
            let b = R::center(q.cx(), q.cy(), 340f32.min(q.w), 190f32.min(q.h));
            ui.c.sym_w("film", b.cx(), b.y + 34., 44., Col::WHITE.a(0.55), 1.5);
            let any = !self.p.media.is_empty();
            ui.c.text(r(b.x, b.y + 66., b.w, 26.), if any { "Drag a clip into the timeline" } else { "What are we making today?" }, F(18., BOLD), Col::WHITE, Al::C);
            ui.c.para(r(b.x, b.y + 95., b.w, 40.), if any { "Or press the plus on it, and it goes to the end." } else { "Bring in films, photos and music. The originals are never changed." }, F(12.8, REG), Col::WHITE.a(0.62), 17., 2, Al::C);
            if !any && ui.button(hid("ct-import", 9), R::center(b.cx(), b.y + 148., 130., 30.), "Import…", true) { ui.cx.send(self.picking()) }
            return
        }
        ui.c.shadow(v, rad, 34., 12., Col::BLACK.a(0.5));
        match &self.pic { Some(p) => ui.c.image_rr(p, v, rad, 1.), None => ui.c.rr(v, rad, Col::BLACK) }
        ui.c.stroke(v, rad, 0.8, Col::WHITE.a(0.10));
        if !self.player.as_ref().is_some_and(|p| p.playing()) { self.handles(ui, v) }
    }
    /// What is chosen can be taken and pulled right on the film.
    fn handles(&mut self, ui: &mut Ui, v: R) {
        let t = self.now();
        let Some(c) = self.one().cloned().filter(|c| t >= c.at - 1e-6 && t < c.end() && !matches!(c.what, What::Adjust)) else { return };
        if self.p.find(c.id).is_some_and(|f| f.0.0) { return }
        let d = t - c.at;
        let (fw, fh) = match &c.what {
            What::Media(m) => { let Some(m) = self.p.med(*m) else { return }; let (a, b) = (m.size.0.max(1) as f32 * (1. - c.crop[0] - c.crop[2]), m.size.1.max(1) as f32 * (1. - c.crop[1] - c.crop[3])); let k = if c.fill { (v.w / a).max(v.h / b) } else { (v.w / a).min(v.h / b) }; (a * k, b * k) }
            What::Title(k) => { let s = v.h / 1080.; let l: Vec<String> = k.text.split('\n').flat_map(|l| wrap(l, F(k.size, k.weight), v.w / s * 0.9, 20)).collect(); let w = l.iter().map(|x| measure(x, F(k.size, k.weight))).fold(20., f32::max); ((w + k.size * 0.84) * s, (l.len().max(1) as f32 * k.size * 1.18 + k.size * 0.44) * s) }
            _ => (v.w, v.h),
        };
        let z = c.val(2, d);
        let b = R::center(v.cx() + c.val(0, d) * v.w, v.cy() + c.val(1, d) * v.h, fw * z, fh * z);
        let ac = ui.cx.th.accent;
        let id = hid("ct-hold", 0);
        let corners = [(b.x, b.y), (b.right(), b.y), (b.right(), b.bottom()), (b.x, b.bottom())].map(|p| (p.0.clamp(v.x, v.right()), p.1.clamp(v.y, v.bottom())));
        let near = corners.iter().any(|p| (p.0 - ui.i.mouse.0).hypot(p.1 - ui.i.mouse.1) < 11.);
        let o = ui.click(id, b.isect(v).inset(-8.));
        if o.down && self.grab.is_none() { let m = ui.i.mouse; self.grab = Some(Grab::Hold(Arc::new(self.p.clone()), c.id, m, near)) }
        if let Some(Grab::Hold(was, i, from, size)) = self.grab.clone() {
            let m = ui.i.mouse;
            if ui.i.down && i == c.id && (m.0 - from.0).hypot(m.1 - from.1) > 2. {
                let w = was.clip(i).unwrap();
                let (x0, y0, z0) = (w.val(0, d), w.val(1, d), w.val(2, d));
                if self.past.last() != Some(&*was) { self.past.push((*was).clone()); self.next.clear() }
                let n = self.p.clip_mut(i).unwrap();
                if size {
                    let mid = (v.cx() + x0 * v.w, v.cy() + y0 * v.h);
                    let l = |p: (f32, f32)| (p.0 - mid.0).hypot(p.1 - mid.1).max(4.);
                    let mut k = z0 * l(m) / l(from);
                    if (k - 1.).abs() < 0.03 { k = 1. }
                    n.put(2, d, k.clamp(0.03, 12.))
                } else {
                    let (mut x, mut y) = (x0 + (m.0 - from.0) / v.w, y0 + (m.1 - from.1) / v.h);
                    // the middle holds on a little
                    if x.abs() < 0.012 { x = 0.; ui.c.line(&[(v.cx(), v.y), (v.cx(), v.bottom())], 1., rgb(0xff4fa0)) }
                    if y.abs() < 0.018 { y = 0.; ui.c.line(&[(v.x, v.cy()), (v.right(), v.cy())], 1., rgb(0xff4fa0)) }
                    n.put(0, d, x);
                    n.put(1, d, y)
                }
                self.touch()
            }
        }
        if (fw * z - v.w).abs() < 1. && (fh * z - v.h).abs() < 1. && !o.hover && c.val(0, d) == 0. { return }
        ui.c.stroke(b, 0., 1.4, ac);
        for p in corners { ui.c.circle(p.0, p.1, 5.5, Col::WHITE); ui.c.ring(p.0, p.1, 5.5, 1.4, ac) }
    }
    fn meters(&mut self, ui: &mut Ui, q: R) {
        let l = self.player.as_ref().map_or([0.; 2], |p| p.level());
        for i in 0..2 {
            let b = r(q.x + i as f32 * (q.w / 2. + 1.), q.y, q.w / 2. - 1., q.h);
            ui.c.rr(b, 3., Col::BLACK.a(0.4));
            let v = if l[i] <= 0.001 { 0. } else { (1. + (20. * l[i].log10()) / 60.).clamp(0., 1.) };
            let v = ui.anim(hid("ct-meter", i), v, if v > 0.5 { 30. } else { 9. });
            let n = (b.h / 4.) as usize;
            for k in 0..(n as f32 * v) as usize { let f = k as f32 / n as f32; ui.c.rect(r(b.x + 1., b.bottom() - 4. * (k + 1) as f32 + 1., b.w - 2., 2.8), if f > 0.95 { rgb(0xff453a) } else if f > 0.8 { rgb(0xffd60a) } else { rgb(0x32d74b) }) }
        }
    }
    /// How light and color are spread over the picture.
    fn scopes(&mut self, ui: &mut Ui, q: R) {
        ui.c.text(r(q.x + 14., q.y + 10., 200., 18.), "Light and color", F(12.3, SEMI), Col::WHITE.a(0.9), Al::L);
        let b = r(q.x + 14., q.y + 36., q.w - 28., q.h - 50.);
        ui.c.rr(b, 8., Col::BLACK.a(0.45));
        for i in 1..4 { ui.c.rect(r(b.x, b.y + b.h * i as f32 / 4., b.w, 0.6), Col::WHITE.a(0.10)) }
        let Some(p) = self.pic.clone() else { return };
        // each color for itself, from left to right as in the picture
        let (w, h) = (p.width() as usize, p.height() as usize);
        let cols = 64;
        let (cw, third) = ((b.w - 16.) / 3. / cols as f32, (b.w - 16.) / 3.);
        for ch in 0..3 { for x in 0..cols {
            let mut n = [0u16; 32];
            for y in (0..h).step_by((h / 90).max(1)) { n[p.data()[(y * w + x * w / cols) * 4 + ch] as usize / 8] += 1 }
            for (k, v) in n.iter().enumerate().filter(|v| *v.1 > 0) { let a = (*v as f32 / 14.).sqrt().min(1.) * 0.85; ui.c.rect(r(b.x + 4. + ch as f32 * (third + 4.) + x as f32 * cw, b.bottom() - 4. - (k + 1) as f32 * (b.h - 8.) / 32., cw + 0.3, (b.h - 8.) / 32.), [rgb(0xff5a4d), rgb(0x3ddc6a), rgb(0x4c8dff)][ch].a(a)) }
        } }
    }
}
