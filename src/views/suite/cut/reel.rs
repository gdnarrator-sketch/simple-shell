// The timeline: tracks of clips, the line that shows where the film is, and everything that can be pulled about.
const RULER: f32 = 26.;
struct Rows { q: R, x0: f32, l: Vec<(Way, f32, f32)> }
impl Cut {
    fn zoom_at(&mut self, k: f32, at: Option<f64>) { let t = at.unwrap_or_else(|| self.now()); let z = (self.zoom * k).clamp(2., 400.); let k = z / self.zoom; self.from = (t - (t - self.from) / k as f64).max(0.); self.zoom = z; self.fitted = true }
    fn rows(&self, q: R, own: bool) -> Rows {
        let head = if own { 34. } else { 96. };
        let h = |w: Way| match w { (false, 0) => if own { 62. } else { 50. }, (false, _) => if own { 30. } else { 34. }, _ => 34. };
        let mut l = vec![];
        let ways: Vec<Way> = (0..self.p.video.len()).rev().map(|i| (false, i)).chain((0..self.p.audio.len()).map(|i| (true, i)))
            // empty tracks stay out of the way in our own layout, except one above and one below
            .filter(|w| !own || w.1 == 0 || *w == (false, 1) || self.p.lane(*w).is_some_and(|l| !l.clips.is_empty())).collect();
        let all: f32 = ways.iter().map(|w| h(*w) + 5.).sum::<f32>() - 5.;
        let room = q.h - RULER - 8.;
        let k = (room / all).clamp(0.45, 1.);
        let mut y = q.y + RULER + 4. + ((room - all * k) / 2.).max(0.);
        for w in ways { l.push((w, y, h(w) * k)); y += (h(w) + 5.) * k }
        Rows { q, x0: q.x + head, l }
    }
    fn x_of(&self, r: &Rows, t: f64) -> f32 { r.x0 + ((t - self.from) * self.zoom as f64) as f32 }
    fn t_of(&self, r: &Rows, x: f32) -> f64 { (self.from + ((x - r.x0) / self.zoom) as f64).max(0.) }
    /// Draws a moment to an edge that is near.
    fn draw_to(&mut self, t: f64, but: &[u64], len: f64) -> f64 {
        let now = self.now();
        let near = 8. / self.zoom as f64;
        let mut best = (near, 0., None);
        for e in self.p.edges(but).into_iter().chain([now]) { for off in [0., len] { let d = (t + off - e).abs(); if d < best.0 { best = (d, e - off, Some(e)) } if len == 0. { break } } }
        self.snapped = best.2;
        if best.2.is_some() { best.1 } else { t }
    }
    fn timeline(&mut self, ui: &mut Ui, q: R, own: bool) {
        let th = ui.cx.th.clone();
        let rows = self.rows(q, own);
        let width = q.right() - rows.x0 - 8.;
        let end = self.p.end();
        if !self.fitted && end > 0. && self.grab.is_none() { self.zoom = (width * 0.94 / end as f32).clamp(2., 120.); self.from = 0.; self.fitted = true }
        let m = ui.i.mouse;
        let over = ui.i.inside && q.has(m);
        if over && ui.i.wheel != 0. {
            if ui.i.ctrl || ui.i.alt { let t = self.t_of(&rows, m.0); self.zoom_at(1.18f32.powf(ui.i.wheel), Some(t)) } else { self.from = (self.from - (ui.i.wheel * 70. / self.zoom) as f64).clamp(0., (end - (width * 0.3 / self.zoom) as f64).max(0.)) }
        }
        let now = self.now();
        let playing = self.player.as_ref().is_some_and(|p| p.playing());
        // the film runs along with the line
        if playing { let x = self.x_of(&rows, now); if x > q.right() - 60. || x < rows.x0 { self.from = (now - (width * 0.12 / self.zoom) as f64).max(0.) } }
        let view = r(rows.x0, q.y, q.right() - rows.x0, q.h);
        // ---- names of the tracks
        for (w, y, h) in rows.l.clone() {
            let Some(l) = self.p.lane(w).cloned() else { continue };
            let b = r(q.x, y, rows.x0 - q.x - 6., h);
            if !own {
                ui.c.rr(b, 8., Col::WHITE.a(0.05));
                let n = if w.0 { format!("A{}", w.1 + 1) } else { format!("V{}", w.1 + 1) };
                ui.c.text(r(b.x + 8., b.y, 24., b.h), &n, F(11.5, BOLD), Col::WHITE.a(0.8), Al::L)
            } else { 0. };
            let l3 = if own { vec![(if w.0 { "volume-2" } else { "eye" }, !l.off, 0)] } else { vec![(if w.0 { "volume-2" } else { "eye" }, !l.off, 0), ("headphones", l.solo, 1), (if l.lock { "lock" } else { "lock-keyhole" }, l.lock, 2)] };
            for (i, (s, on, k)) in l3.into_iter().enumerate() {
                let c = if own { R::center(b.cx(), b.cy(), 24., 24.) } else { R::center(b.x + 40. + i as f32 * 19., b.cy(), 18., 20.) };
                let o = ui.click(hid("ct-lane", w.0 as usize * 1000 + w.1 * 10 + k), c);
                let s = if k == 0 && !on { if w.0 { "volume-x" } else { "eye-off" } } else { s };
                ui.c.sym_w(s, c.cx(), c.cy(), 13., if k > 0 && on { th.accent } else { Col::WHITE.a(if o.hover { 1. } else if k == 0 && on || k > 0 { 0.42 } else { 0.8 }) }, 2.);
                if o.clicked { self.mark(); if let Some(l) = self.p.lane_mut(w) { match k { 0 => l.off = !l.off, 1 => l.solo = !l.solo, _ => l.lock = !l.lock } } }
            }
        }
        ui.clip_push(view);
        self.ruler(ui, &rows, now);
        // ---- the clips
        let story = (false, 0);
        for (w, y, h) in rows.l.clone() {
            let b = r(rows.x0, y, view.w, h);
            ui.c.rr(r(b.x - 10., b.y, b.w + 20., b.h), 9., Col::WHITE.a(if w == story { 0.055 } else { 0.03 }));
            let Some(l) = self.p.lane(w).cloned() else { continue };
            for c in &l.clips {
                let (x0, x1) = (self.x_of(&rows, c.at), self.x_of(&rows, c.end()));
                if x1 < view.x - 4. || x0 > view.right() + 4. { continue }
                self.clip(ui, &rows, w, c, r(x0, y, (x1 - x0).max(2.), h), l.off, l.lock)
            }
        }
        // where something would land
        if let Some((w, at, len)) = self.hint {
            let row = rows.l.iter().find(|l| l.0 == w).copied().unwrap_or_else(|| { let t = rows.l.iter().find(|l| l.0.0 == w.0).copied().unwrap_or(rows.l[0]); (w, if w.0 { rows.l.last().map_or(t.1, |l| l.1 + l.2) } else { rows.l[0].1 - 10. }, 8.) });
            let x = self.x_of(&rows, at);
            if self.p.magnet && w == story { ui.c.rr(r(x - 2., row.1 - 3., 4., row.2 + 6.), 2., Col::WHITE) } else { let b = r(x, row.1, (len * self.zoom as f64) as f32, row.2); ui.c.rr(b, 8., th.accent.a(0.35)); ui.c.stroke(b, 8., 1.4, th.accent) }
        }
        if let Some(t) = self.snapped.filter(|_| self.grab.is_some()) { let x = self.x_of(&rows, t); ui.c.rect(r(x - 0.5, q.y + RULER, 1., q.h - RULER), rgb(0xffd60a)) }
        self.playhead(ui, &rows, now, own);
        ui.clip_pop();
        // ---- an empty place was clicked: the line goes there
        let body = r(rows.x0, q.y + RULER, view.w, q.h - RULER);
        let o = ui.click(hid("ct-empty", 0), body);
        if o.down && self.grab.is_none() { if !ui.i.shift { self.sel.clear() } self.grab = Some(Grab::Scrub) }
        self.pull(ui, &rows);
        // a menu for the timeline itself
        if o.right && body.has(m) && self.chip.take().is_none() { let t = self.t_of(&rows, m.0); self.seek(t); let i = |n: &str, w: &str| Item::new(n, todo("cut", w)); here(ui, vec![i("Cut Everything Here", "split").i("scissors"), i("Paste", "paste").dis(self.clipboard.is_empty()), Item::sep(), i("Another Picture Track", "lane:0"), i("Another Sound Track", "lane:1")]) }
        // the bar below, for long films
        let shown = (width / self.zoom) as f64;
        if end > shown * 1.05 {
            let t = r(rows.x0, q.bottom() - 5., view.w - 8., 4.);
            let b = r(t.x + t.w * (self.from / end.max(self.from + shown)) as f32, t.y, (t.w * (shown / end.max(self.from + shown)) as f32).max(24.), 4.);
            let o = ui.click(hid("ct-bar", 0), r(t.x, t.y - 4., t.w, 11.));
            ui.c.rr(b, 2., Col::WHITE.a(if o.hover || o.held { 0.5 } else { 0.22 }));
            if ui.m.active == hid("ct-bar", 0) && ui.i.down { self.from = (((m.0 - t.x) / t.w) as f64 * end - shown / 2.).clamp(0., (end - shown * 0.5).max(0.)) }
        }
    }
    fn ruler(&mut self, ui: &mut Ui, rows: &Rows, now: f64) {
        let q = r(rows.x0, rows.q.y, rows.q.right() - rows.x0, RULER);
        let step = [0.1, 0.2, 0.5, 1., 2., 5., 10., 15., 30., 60., 120., 300., 600., 1800.].into_iter().find(|s| *s * self.zoom as f64 > 62.).unwrap_or(3600.);
        let mut n = (self.from / step).floor() as i64;
        loop {
            let t = n as f64 * step;
            let x = self.x_of(rows, t);
            if x > q.right() { break }
            let s = if step < 1. { format!("{:.1}", t) } else { format!("{}:{:02}", t as i64 / 60, t as i64 % 60) };
            ui.c.text(r(x + 4., q.y + 1., 60., 16.), &s, F(10., MED), Col::WHITE.a(0.46), Al::L);
            for k in 0..5 { let x = x + (k as f64 * step / 5. * self.zoom as f64) as f32; ui.c.rect(r(x, q.bottom() - if k == 0 { 11. } else { 5. }, 0.8, if k == 0 { 9. } else { 3. }), Col::WHITE.a(if k == 0 { 0.36 } else { 0.2 })) }
            n += 1
        }
        for (i, k) in self.p.marks.clone().iter().enumerate() {
            let x = self.x_of(rows, k.at);
            let o = ui.click(hid("ct-mark", i), R::center(x, q.y + 17., 12., 14.));
            let c = [0xff9f0a, 0x32d74b, 0x64a8ff, 0xff5a90][k.hue as usize % 4];
            ui.c.poly(&[(x - 4., q.y + 12.), (x + 4., q.y + 12.), (x + 4., q.y + 19.), (x, q.y + 24.), (x - 4., q.y + 19.)], rgb(c));
            if o.clicked { self.seek(k.at) }
            if o.right { self.mark(); self.p.marks.remove(i); return }
        }
        let o = ui.click(hid("ct-ruler", 0), q);
        if o.down { self.grab = Some(Grab::Scrub) }
        let _ = now;
    }
    /// The line, with a drop of glass on it that says when it is.
    fn playhead(&mut self, ui: &mut Ui, rows: &Rows, now: f64, own: bool) {
        let x = self.x_of(rows, now);
        if x < rows.x0 - 1. { return }
        let held = matches!(self.grab, Some(Grab::Scrub));
        let k = ui.anim(hid("ct-line", 0), held as u8 as f32, 16.);
        let q = rows.q;
        ui.c.rect(r(x - 1.75, q.y + RULER - 4., 3.5, q.h - RULER), Col::BLACK.a(0.35));
        ui.c.rr(r(x - 0.85, q.y + RULER - 4., 1.7, q.h - RULER), 0.8, Col::WHITE);
        let s = if own || k > 0.3 { let c = self.p.code(now); if now < 3600. { c[3..].to_string() } else { c } } else { String::new() };
        let w = if s.is_empty() { 12. } else { measure(&s, F(10.8, SEMI)) + 16. + 8. * k };
        let b = R::center(x.max(rows.x0 + w / 2. - 2.), q.y + 12., w, 18. + 4. * k);
        let rad = b.h / 2.;
        ui.c.shadow(b, rad, 7. + 5. * k, 2., Col::BLACK.a(0.45));
        ui.c.rr(b, rad, Col(255, 255, 255, (236. - 90. * k) as u8));
        if k > 0.02 { ui.c.rr_grad(b, rad, Col::WHITE.a(0.5 * k), Col::WHITE.a(0.), false); self.rim(ui, b) }
        if !s.is_empty() { ui.c.text(b, &s, F(10.8 + 0.8 * k, SEMI), if k > 0.5 { rgb(0x0b0b0e) } else { rgb(0x18181b) }, Al::C); }
        ui.c.poly(&[(x - 3.6, b.bottom() - 0.6), (x + 3.6, b.bottom() - 0.6), (x, b.bottom() + 4.)], Col::WHITE.a(0.92))
    }
    #[allow(clippy::too_many_arguments)]
    fn clip(&mut self, ui: &mut Ui, rows: &Rows, w: Way, c: &Clip, b: R, off: bool, lock: bool) {
        let th = ui.cx.th.clone();
        let on = self.sel.contains(&c.id);
        let moving = matches!(&self.grab, Some(Grab::Move(_, l, _, true)) if l.contains(&c.id));
        let id = hid("ct-clip", c.id as usize);
        let o = ui.click(id, b);
        let view = r(rows.x0, b.y, rows.q.right() - rows.x0, b.h);
        let seen = b.isect(view);
        let see = if off || c.off { 0.35 } else if moving { 0.45 } else { 1. };
        let k = r(b.x + 0.75, b.y, (b.w - 1.5).max(1.), b.h);
        let rad = 8f32.min(k.w / 2.).min(k.h * 0.28);
        let media = c.media().and_then(|m| self.p.med(m)).cloned();
        let sound = w.0 || media.as_ref().is_some_and(|m| m.sort == Sort::Sound);
        ui.c.push(r(seen.x - 2., b.y - 2., seen.w + 4., b.h + 4.), see);
        let (top, low) = match &c.what { What::Title(_) => (0xb07cff, 0x7a45e6), What::Adjust => (0x45c4c0, 0x23918f), What::Color(..) => (0x8a8f99, 0x63676f), _ if sound => (0x3fbf6c, 0x238a49), _ => (0x3f6fb5, 0x29497c) };
        ui.c.rr_grad(k, rad, rgb(top), rgb(low), false);
        let name = match &c.what { What::Title(t) => t.text.lines().next().unwrap_or("").to_string(), What::Adjust => "Adjustment".into(), What::Color(..) => if c.name.is_empty() { "Color".into() } else { c.name.clone() }, _ => c.name.clone() };
        if let (Some(m), false) = (&media, sound) {
            // pictures of the film along the clip
            let wave = if m.sound && !c.apart && b.h > 44. { b.h * 0.26 } else { 0. };
            let h = b.h - wave;
            let cw = (h * m.size.0.max(1) as f32 / m.size.1.max(1) as f32).clamp(14., 220.);
            ui.c.push(r(k.x.max(view.x - 4.), k.y, k.w.min(view.w + 8.), k.h), 1.);
            let first = ((view.x - k.x) / cw).floor().max(0.) as usize;
            for i in first..((k.w / cw).ceil() as usize).min(first + 80) {
                let x = k.x + i as f32 * cw;
                if x > view.right() { break }
                let t = c.inside((((i as f32 + 0.4) * cw) / self.zoom) as f64);
                match self.seen.thumb(m, t) { Some(p) => ui.c.cover(&p, r(x, k.y, cw + 0.5, h), 0.), None => ui.c.rect(r(x, k.y, cw - 1., h), Col::WHITE.a(0.05)) }
            }
            if wave > 0. { ui.c.rect(r(k.x, k.y + h, k.w, wave), rgb(0x1d3354)); self.waves(ui, m, c, r(k.x, k.y + h, k.w, wave), view, Col(118, 170, 245, 255)) }
            ui.c.rr_grad(r(k.x, k.y, k.w, 18.), 0., Col::BLACK.a(0.5), Col::BLACK.a(0.), false);
            ui.c.pop()
        } else if let (Some(m), true) = (&media, sound) { self.waves(ui, m, c, r(k.x, k.y + if k.h > 26. { 11. } else { 2. }, k.w, k.h - if k.h > 26. { 13. } else { 4. }), view, Col(214, 255, 226, 235)) }
        if let What::Color(a, z) = &c.what { ui.c.rr_grad(k.inset(3.), rad - 2., Col(a[0], a[1], a[2], 255), Col(z[0], z[1], z[2], 255), false) }
        // what it is called, and what is special about it
        let mut x = seen.x.max(k.x) + 7.;
        if k.w > 34. {
            if let Some(s) = match &c.what { What::Title(_) => Some("type"), What::Adjust => Some("palette"), _ => None } { ui.c.sym_w(s, x + 5., if k.h < 36. { k.cy() } else { k.y + 10. }, 11., Col::WHITE, 2.2); x += 15. }
            let special = [(c.speed != 1.).then(|| format!("{}×", (c.speed * 100.).round() / 100.)), c.back.then(|| "◀".to_string()), c.hold.then(|| "Still".to_string())].into_iter().flatten().collect::<Vec<_>>().join(" ");
            let f = F(10.8, SEMI);
            let y = if k.h < 36. && !sound { k.cy() - 8. } else { k.y + 2. };
            let room = seen.right().min(k.right()) - x - 6.;
            let t = fit(&name, f, (room - if special.is_empty() { 0. } else { 34. }).max(0.), false);
            if room > 18. { ui.c.text(r(x, y, room, 16.), &t, f, Col::WHITE.a(0.96), Al::L); if !special.is_empty() { let w = measure(&special, F(10., BOLD)) + 9.; let b = r(x + measure(&t, f) + 6., y + 1.5, w, 13.); ui.c.rr(b, 4., Col::BLACK.a(0.5)); ui.c.text(b, &special, F(10., BOLD), rgb(0xffd60a), Al::C); } }
        }
        // where it swells and fades
        let z = self.zoom;
        for (l, v) in [(true, c.fade.0), (false, c.fade.1)] { if v > 0.01 { let d = (v * z).min(k.w); if l { ui.c.poly(&[(k.x, k.y), (k.x + d, k.y), (k.x, k.bottom())], Col::BLACK.a(0.45)) } else { ui.c.poly(&[(k.right(), k.y), (k.right() - d, k.y), (k.right(), k.bottom())], Col::BLACK.a(0.45)) } } }
        for q in &c.keys { let x = b.x + (q.t * z as f64) as f32; if view.x < x && x < view.right() { let y = b.bottom() - 6.; ui.c.poly(&[(x - 3.4, y), (x, y - 3.4), (x + 3.4, y), (x, y + 3.4)], Col::WHITE); } }
        ui.c.stroke(k, rad, 0.8, Col::WHITE.a(0.16));
        ui.c.pop();
        if on { ui.c.stroke(k.inset(-0.5), rad + 0.5, 2.2, rgb(0xffcf33)) } else if o.hover && self.grab.is_none() { ui.c.stroke(k, rad, 1.2, Col::WHITE.a(0.5)) }
        // ---- the way over into it
        if let Some(j) = c.join {
            let d = R::center(b.x + (j.1 * z / 2.).clamp(9., 40.).min(b.w / 2.), b.cy(), (j.1 * z).clamp(18., 80.).min(b.w), (b.h - 14.).clamp(14., 24.));
            ui.c.shadow(d, d.h / 2., 5., 1., Col::BLACK.a(0.4));
            ui.c.rr(d, d.h / 2., Col(255, 255, 255, 205));
            ui.c.sym_w(ct::JOINS[j.0 as usize % 12].1, d.cx(), d.cy(), 11.5, rgb(0x17171a), 2.1)
        }
        if lock { return }
        // ---- the pointer
        let m = ui.i.mouse;
        let edge = 7f32.min(b.w * 0.25);
        let (le, re) = (m.0 < b.x + edge, m.0 > b.right() - edge);
        if o.hover && self.grab.is_none() {
            if self.blade { let x = m.0; ui.c.rect(r(x - 0.6, b.y - 3., 1.2, b.h + 6.), rgb(0xff453a)); ui.c.sym_w("scissors", x + 9., b.y - 4., 13., Col::WHITE, 2.) }
            else if le || re { let x = if le { b.x + 3. } else { b.right() - 3. }; ui.c.rr(R::center(x, b.cy(), 4., b.h * 0.55), 2., Col::WHITE) }
            if on && b.w > 40. { for (i, x) in [(0, k.x + c.fade.0 * z), (1, k.right() - c.fade.1 * z)] { let p = R::center(x.clamp(k.x + 5., k.right() - 5.), k.y + 5., 9., 9.); ui.c.circle(p.cx(), p.cy(), 4.5, Col::WHITE); if ui.i.pressed && p.inset(-3.).has(m) { self.grab = Some(Grab::Fade(Arc::new(self.p.clone()), c.id, i == 0)); return } } }
        }
        if o.right { if !on { self.sel = vec![c.id] } let t = self.t_of(rows, m.0); self.seek(t); self.chip = Some(c.id); self.menu_of(ui, c.id) }
        if !o.down || self.grab.is_some() { return }
        let t = self.t_of(rows, m.0);
        if self.blade { let t = self.draw_to(t, &[], 0.); self.mark(); if self.p.split(c.id, t).is_none() { self.past.pop(); } return }
        if ui.i.shift || ui.i.ctrl { if on { self.sel.retain(|i| *i != c.id) } else { self.sel.push(c.id) } } else if !on { self.sel = vec![c.id] }
        if ui.i.dbl && matches!(c.what, What::Title(_)) { self.tab = 0 }
        let was = Arc::new(self.p.clone());
        self.grab = Some(if le || re { Grab::Trim(was, c.id, le) } else if ui.i.alt { Grab::Slip(was, c.id, t) } else { Grab::Move(was, self.sel.clone(), t, false) })
    }
    fn waves(&mut self, ui: &mut Ui, m: &Media, c: &Clip, q: R, view: R, col: Col) {
        let Some(w) = self.seen.wave(m) else { return };
        let g = ct::tone::loud(c.vol.min(12.));
        let (a, z) = (q.x.max(view.x), q.right().min(view.right()));
        let step = 2f32;
        let mut x = a - (a - q.x) % step;
        let s = c.speed as f64;
        while x < z {
            let (t0, t1) = (c.inside(((x - q.x) / self.zoom) as f64), c.inside(((x + step - q.x) / self.zoom) as f64));
            let (i, j) = ((t0.min(t1) * eyes::PEAKS as f64) as usize, (t0.max(t1) * eyes::PEAKS as f64) as usize + 1);
            let v = w.get(i.min(w.len())..j.min(w.len())).unwrap_or(&[]).iter().copied().max().unwrap_or(0) as f32 / 255. * g;
            let h = (v.min(1.).sqrt() * q.h).max(1.);
            ui.c.rect(r(x, q.cy() - h / 2., step - 0.6, h), if v > 1. { rgb(0xff8a7a) } else { col });
            x += step
        }
        let _ = s;
    }
    /// Whatever is held follows the pointer.
    fn pull(&mut self, ui: &mut Ui, rows: &Rows) {
        let Some(g) = self.grab.clone() else { return };
        if !ui.i.down && !ui.i.released { self.grab = None; return }
        let m = ui.i.mouse;
        let t = self.t_of(rows, m.0);
        // near the sides the timeline runs along
        if ui.i.down && !matches!(g, Grab::Hold(..) | Grab::Wheel(_)) && rows.q.has((m.0.clamp(rows.q.x, rows.q.right() - 1.), m.1)) {
            let d = if m.0 > rows.q.right() - 24. { 1. } else if m.0 < rows.x0 + 12. && self.from > 0. { -1. } else { 0. };
            if d != 0. && !matches!(g, Grab::Bring(..)) { self.from = (self.from + (d * ui.dt * 420. / self.zoom) as f64).max(0.); ui.m.animating = true }
        }
        let row = |y: f32| rows.l.iter().find(|l| y >= l.1 - 3. && y < l.1 + l.2 + 3.).map(|l| l.0);
        let once = |me: &mut Cut, was: &Arc<Project>| if me.past.last() != Some(&**was) { me.past.push((**was).clone()); me.next.clear() };
        match g {
            Grab::Scrub => { let t = if ui.i.shift { self.draw_to(t, &[], 0.) } else { t }; if self.player.as_ref().is_some_and(|p| p.playing()) { self.toggle(1.) } self.seek(t) }
            Grab::Trim(was, id, left) => {
                let t = self.draw_to(t, &[id], 0.);
                once(self, &was);
                self.p = (*was).clone();
                self.p.trim(id, left, t);
                self.touch();
                if let Some(c) = self.p.clip(id) { let (a, e) = (c.at, c.end() - self.p.frame()); if let Some(p) = &mut self.player { p.seek(if left { a } else { e }) } let s = short(e + self.p.frame() - a); let f = F(11., SEMI); let b = R::center(m.0, rows.q.y + RULER + 2., measure(&s, f) + 16., 20.); ui.c.rr(b, 10., Col(20, 20, 24, 230)); ui.c.text(b, &s, f, Col::WHITE, Al::C); }
            }
            Grab::Slip(was, id, from) => { once(self, &was); self.p = (*was).clone(); let s = self.p.clip(id).map_or(1., |c| c.speed as f64); self.p.slip(id, (from - t) * s); self.touch() }
            Grab::Fade(was, id, first) => { once(self, &was); let Some(c) = self.p.clip_mut(id) else { return }; let v = if first { t - c.at } else { c.end() - t }.clamp(0., c.len * 0.9) as f32; let v = if v < 0.06 { 0. } else { v }; if first { c.fade.0 = v } else { c.fade.1 = v } self.touch() }
            Grab::Move(was, ids, from, mut gone) => {
                if !gone && ((t - from).abs() * self.zoom as f64) < 4. && row(m.1) == was.find(ids.first().copied().unwrap_or(0)).map(|f| f.0) { return if ui.i.released && !ui.i.shift && !ui.i.ctrl { let t = self.t_of(rows, m.0); if ids.len() > 1 { self.sel = ids.iter().copied().filter(|i| self.p.clip(*i).is_some_and(|c| t >= c.at && t < c.end())).collect() } self.seek(t) } }
                gone = true;
                let Some((w, c)) = ids.first().and_then(|i| was.find(*i)) else { return };
                let (a, len, w) = (c.at, c.len, w);
                let all = ids.len() == 1;
                let to = row(m.1).filter(|r| r.0 == w.0).or_else(|| (m.1 < rows.l[0].1 && !w.0).then_some((false, self.p.video.len()))).or_else(|| (w.0 && m.1 > rows.l.last().map_or(0., |l| l.1 + l.2)).then_some((true, self.p.audio.len()))).unwrap_or(w);
                let story = self.p.magnet && to == (false, 0);
                let at = if story { a + t - from } else { self.draw_to(a + t - from, &ids, if all { len } else { 0. }) };
                if ui.i.down {
                    let mark = if story { let l: Vec<f64> = self.p.video[0].clips.iter().filter(|x| !ids.contains(&x.id)).flat_map(|x| [x.at, x.end()]).chain([a, a + len]).collect(); let near = if w == (false, 0) { if at > a { at + len } else { at } } else { at + len / 2. }; l.into_iter().min_by(|x, y| (x - near).abs().total_cmp(&(y - near).abs())).unwrap_or(0.) } else { at.max(0.) };
                    self.hint = Some((to, mark, len));
                    // it hangs on the pointer
                    let h = rows.l.iter().find(|l| l.0 == w).map_or(40., |l| l.2);
                    let b = r(self.x_of(rows, a + t - from), m.1 - h / 2., (len * self.zoom as f64) as f32, h);
                    ui.c.shadow(b, 8., 16., 6., Col::BLACK.a(0.5));
                    ui.c.rr(b, 8., Col(60, 110, 190, 150));
                    ui.c.stroke(b, 8., 1.4, Col::WHITE.a(0.8));
                    self.grab = Some(Grab::Move(was, ids, from, true))
                } else {
                    self.mark();
                    self.p.shift(&ids, at - a, Some(to));
                    self.hint = None
                }
            }
            Grab::Bring(c, _, true) => {
                let sound = c.media().and_then(|m| self.p.med(m)).is_some_and(|m| m.sort == Sort::Sound);
                if !rows.q.has(m) { self.hint = None; return }
                let mut w = row(m.1).filter(|w| w.0 == sound).unwrap_or(if sound { (true, 0) } else { (false, 1) });
                // titles lie over the story
                if matches!(c.what, What::Title(_) | What::Adjust) && w == (false, 0) { w = (false, 1) }
                let story = self.p.magnet && w == (false, 0);
                let at = if story { t } else { self.draw_to(t - 0.2, &[], c.len) }.max(0.);
                if ui.i.down { let mark = if story { let l: Vec<f64> = self.p.video[0].clips.iter().flat_map(|x| [x.at, x.end()]).chain([0.]).collect(); l.into_iter().min_by(|x, y| (x - t).abs().total_cmp(&(y - t).abs())).unwrap_or(0.) } else { at }; self.hint = Some((w, mark, c.len)) } else { self.mark(); let n = self.p.place(w, Clip { at, ..c }); self.sel = vec![n]; self.hint = None }
            }
            _ => {}
        }
    }
    /// What comes out of a drawer hangs on the pointer until it is let go.
    fn bringing(&mut self, ui: &mut Ui) {
        let Some(Grab::Bring(c, s, far)) = self.grab.clone() else { return };
        let m = ui.i.mouse;
        let far = far || (m.0 - ui.m.press_at.0).hypot(m.1 - ui.m.press_at.1) > 6.;
        if ui.i.down { self.grab = Some(Grab::Bring(c.clone(), s.clone(), far)) }
        if !far { return }
        let b = r(m.0 - 40., m.1 - 24., 108., 60.);
        ui.c.shadow(b, 10., 18., 7., Col::BLACK.a(0.5));
        ui.c.rr_grad(b, 10., rgb(0x4a4f5c), rgb(0x2d3038), false);
        match c.media().and_then(|m| self.p.med(m)).cloned().and_then(|m| self.seen.thumb(&m, 1.)) { Some(p) => ui.c.cover(&p, b, 10.), None => ui.c.sym_w(&s, b.cx(), b.cy() - 6., 20., Col::WHITE, 1.9) }
        ui.c.stroke(b, 10., 1.2, Col::WHITE.a(0.6))
    }
}
