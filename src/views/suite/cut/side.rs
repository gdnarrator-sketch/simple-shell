// The drawers: files, titles, transitions, effects, looks and sound; and everything about the clip that is chosen.
fn titles() -> Vec<(&'static str, Title, (f32, f32))> {
    let t = |text: &str, size, weight, back, moves| Title { text: text.into(), size, weight, back, moves, ..Default::default() };
    vec![
        ("Big and Bold", t("Your Title", 150., 800, 1, 3), (0., 0.)),
        ("Quiet", t("Your Title", 84., 500, 1, 1), (0., 0.)),
        ("Liquid Glass", t("Your Title", 96., 700, 4, 7), (0., 0.)),
        ("Word by Word", t("Say it one word at a time", 100., 800, 1, 5), (0., 0.)),
        ("Name", Title { align: 0, fill: [10, 122, 255], ..t("First Last\nWhat they do", 46., 600, 2, 6) }, (-0.28, 0.30)),
        ("Subtitle", Title { fill: [10; 3], ..t("What is being said", 54., 600, 3, 0) }, (0., 0.38)),
        ("Typewriter", t("It was a quiet evening…", 72., 500, 1, 4), (0., 0.)),
        ("The End", Title { color: [255, 226, 170], ..t("The End", 130., 700, 0, 2) }, (0., 0.)),
    ]
}
const FPAD: f32 = 14.;
impl Cut {
    fn label(&self, ui: &mut Ui, q: R, s: &str) { ui.c.text(r(q.x + FPAD, q.y + 11., q.w - 40., 22.), s, F(15., BOLD), Col::WHITE, Al::L); }
    fn library(&mut self, ui: &mut Ui, q: R, part: usize, close: bool) {
        self.label(ui, q, PARTS[part].1);
        if close { let b = R::center(q.right() - 21., q.y + 22., 24., 24.); let o = ui.click(hid("ct-shut", 0), b); ui.c.circle(b.cx(), b.cy(), 11., Col::WHITE.a(if o.hover { 0.2 } else { 0.10 })); ui.c.sym_w("x", b.cx(), b.cy(), 11., Col::WHITE.a(0.85), 2.4); if o.clicked { self.part = None } }
        let v = r(q.x + 4., q.y + 42., q.w - 8., q.h - 48.);
        match part { 0 => self.files(ui, v), 1 => self.title_cards(ui, v), 2 => self.joins(ui, v), 3 => self.effects(ui, v), 4 => self.looks_of(ui, v), 5 => self.sounds(ui, v), _ => self.helper(ui, v) }
    }
    /// A card that can be clicked, or taken to the timeline.
    #[allow(clippy::too_many_arguments)]
    fn card(&mut self, ui: &mut Ui, id: u64, c: R, make: impl Fn(&Cut) -> Clip, s: &str) -> bool {
        let o = ui.click(id, c);
        if o.down { self.grab = Some(Grab::Bring(make(self), s.into(), false)) }
        if o.hover { ui.c.stroke(c.inset(-1.5), 11., 1.6, Col::WHITE.a(0.55)) }
        o.clicked && (ui.i.mouse.0 - ui.m.press_at.0).hypot(ui.i.mouse.1 - ui.m.press_at.1) < 6.
    }
    fn files(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let b = r(v.x + FPAD - 4., v.y, v.w - 2. * FPAD + 8., 30.);
        let w = 78.;
        ui.c.rr(r(b.x, b.y, b.w - w - 6., 30.), 15., Col::WHITE.a(0.08));
        ui.c.sym_w("search", b.x + 15., b.cy(), 13., Col::WHITE.a(0.5), 2.2);
        let mut f = std::mem::take(&mut self.find);
        ui.field(hid("ct-find", 0), r(b.x + 21., b.y, b.w - w - 34., 30.), &mut f, "Search", F(12.6, REG), true);
        self.find = f;
        if ui.button(hid("ct-import", 0), r(b.right() - w, b.y + 1., w, 28.), "Import", true) { ui.cx.send(self.picking()) }
        let want = self.find.to_lowercase();
        let l: Vec<Media> = self.p.media.iter().filter(|m| want.is_empty() || m.name.to_lowercase().contains(&want)).cloned().collect();
        let v = r(v.x, v.y + 40., v.w, v.h - 40.);
        if l.is_empty() {
            ui.c.para(r(v.x + 24., v.y + 26., v.w - 48., 60.), if self.p.media.is_empty() { "Films, photos and music you bring in wait here. Click one to add it, or drag it where it belongs." } else { "Nothing here has that name." }, F(12.4, REG), Col::WHITE.a(0.55), 17., 5, Al::C);
            return
        }
        let cols = ((v.w - 2. * FPAD + 10.) / 122.).floor().max(2.) as usize;
        let w = (v.w - 2. * FPAD - (cols - 1) as f32 * 10.) / cols as f32;
        let h = w * 0.5625 + 24.;
        let id = hid("ct-files", 0);
        let tall = l.len().div_ceil(cols) as f32 * (h + 8.) + 10.;
        let off = ui.scroll_begin(id, v, tall);
        for (i, m) in l.iter().enumerate() {
            let c = r(v.x + FPAD + (i % cols) as f32 * (w + 10.), v.y + 3. - off + (i / cols) as f32 * (h + 8.), w, h);
            if c.bottom() < v.y || c.y > v.bottom() { continue }
            let p = r(c.x, c.y, w, h - 24.);
            let hot = ui.hot(p);
            // the pointer runs through the film
            let u = if hot { ((ui.i.mouse.0 - p.x) / p.w) as f64 } else { 0.12 };
            ui.c.rr_grad(p, 9., rgb(if m.sort == Sort::Sound { 0x2f9a57 } else { 0x3a3d46 }), rgb(if m.sort == Sort::Sound { 0x1c6b39 } else { 0x24262d }), false);
            match self.seen.thumb(m, m.secs * u) { Some(t) => ui.c.cover(&t, p, 9.), None => if m.sort != Sort::Sound { ui.c.sym_w("film", p.cx(), p.cy(), 18., Col::WHITE.a(0.4), 1.7) } }
            if m.sort == Sort::Sound { if let Some(wv) = self.seen.wave(m) { let n = (p.w / 3.) as usize; for k in 0..n { let a = wv.len() * k / n; let h = wv.get(a..(a + wv.len() / n + 1).min(wv.len())).unwrap_or(&[]).iter().copied().max().unwrap_or(0) as f32 / 255.; let h = (h * (p.h - 14.)).max(1.5); ui.c.rr(r(p.x + 1.5 + k as f32 * 3., p.cy() - h / 2., 2., h), 1., Col(205, 255, 220, 220)) } } }
            if hot && m.sort == Sort::Film { ui.c.rect(r(ui.i.mouse.0 - 0.6, p.y, 1.2, p.h), Col::WHITE) }
            if m.sort != Sort::Photo { let s = short(m.secs); let f = F(10., SEMI); let b = r(p.right() - measure(&s, f) - 14., p.bottom() - 19., measure(&s, f) + 9., 15.); ui.c.rr(b, 5., Col::BLACK.a(0.6)); ui.c.text(b, &s, f, Col::WHITE, Al::C); }
            let used = self.p.ways().into_iter().filter_map(|w| self.p.lane(w)).flat_map(|l| &l.clips).any(|c| c.media() == Some(m.id));
            if used { ui.c.rr(r(p.x + 6., p.bottom() - 6., p.w - 12., 2.4), 1.2, th.accent) }
            ui.c.text(r(c.x + 1., p.bottom() + 3., w, 18.), &fit(&crate::tongue::own(&m.name), F(11.2, MED), w - 2., true), F(11.2, MED), Col::WHITE.a(0.85), Al::L);
            let add = R::center(p.x + 15., p.y + 15., 22., 22.);
            if hot { ui.c.circle(add.cx(), add.cy(), 10., th.accent); ui.c.sym_w("plus", add.cx(), add.cy(), 12., Col::WHITE, 2.8) }
            let (id, m2) = (m.id, m.clone());
            if self.card(ui, hid("ct-file", id as usize), p, |me| me.p.clip_of(&m2, 0.), "film") { let c = self.p.clip_of(m, 0.); self.add(c) }
            if ui.i.right && hot { here(ui, vec![Item::new("Show in Finder", Cmd::Finder(Path::new(&m.path).parent().unwrap_or(Path::new("")).to_string_lossy().into())), Item::sep(), Item::new("Take Out of the Project", todo("cut", &format!("drop-media:{id}")))]) }
        }
        ui.scroll_end(id, v, tall)
    }
    /// Two columns of cards.
    fn grid(&mut self, ui: &mut Ui, v: R, key: &str, n: usize, h: f32, mut put: impl FnMut(&mut Cut, &mut Ui, usize, R)) {
        let w = (v.w - 2. * FPAD - 10.) / 2.;
        let cols = if v.w > 420. { ((v.w - 2. * FPAD + 10.) / 134.).floor() as usize } else { 2 };
        let w = if cols > 2 { (v.w - 2. * FPAD - (cols - 1) as f32 * 10.) / cols as f32 } else { w };
        let id = hid(key, 0);
        let tall = n.div_ceil(cols) as f32 * (h + 10.) + 8.;
        let off = ui.scroll_begin(id, v, tall);
        for i in 0..n { let c = r(v.x + FPAD + (i % cols) as f32 * (w + 10.), v.y + 3. - off + (i / cols) as f32 * (h + 10.), w, h); if c.bottom() > v.y && c.y < v.bottom() { put(self, ui, i, c) } }
        ui.scroll_end(id, v, tall)
    }
    fn title_cards(&mut self, ui: &mut Ui, v: R) {
        let l = titles();
        let n = l.len();
        self.grid(ui, v, "ct-titles", n + 2, 84., |me, ui, i, c| {
            let p = r(c.x, c.y, c.w, 62.);
            ui.c.rr_grad(p, 10., rgb(0x4d3b7c), rgb(0x24305c), true);
            let (name, make): (&str, Clip) = if i < n { let (nm, t, at) = &l[i]; (nm, Clip { name: nm.to_string(), what: What::Title(t.clone()), len: 4., x: at.0, y: at.1, ..Default::default() }) } else if i == n { ("Color", Clip { name: "Color".into(), what: What::Color([28, 30, 48], [94, 48, 140]), len: 4., ..Default::default() }) } else { ("Adjustment", Clip { name: "Adjustment".into(), what: What::Adjust, len: 6., ..Default::default() }) };
            match &make.what {
                What::Title(t) => {
                    let s = t.text.lines().next().unwrap_or("").to_string();
                    let f = F((t.size * 0.17).clamp(10., 21.), t.weight);
                    let s = fit(&s, f, p.w - 22., false);
                    let b = R::center(p.cx(), p.cy(), measure(&s, f) + 14., f.0 + 9.);
                    match t.back { 2 => ui.c.rr(b, 3., Col(t.fill[0], t.fill[1], t.fill[2], 255)), 3 => ui.c.rr(b, b.h / 2., Col(t.fill[0], t.fill[1], t.fill[2], 255)), 4 => { ui.c.rr(b, b.h / 2., Col::WHITE.a(0.20)); ui.c.stroke(b, b.h / 2., 1., Col::WHITE.a(0.7)) } _ => {} }
                    ui.c.text(p, &s, f, Col(t.color[0], t.color[1], t.color[2], 255), Al::C);
                }
                What::Color(a, z) => ui.c.rr_grad(p, 10., Col(a[0], a[1], a[2], 255), Col(z[0], z[1], z[2], 255), false),
                _ => ui.c.sym_w("palette", p.cx(), p.cy(), 22., Col::WHITE.a(0.9), 1.8),
            }
            ui.c.text(r(c.x + 1., p.bottom() + 3., c.w, 18.), name, F(11.4, MED), Col::WHITE.a(0.85), Al::L);
            let m = make.clone();
            if me.card(ui, hid("ct-title", i), p, |_| m.clone(), "type") { me.add(make) }
        })
    }
    fn joins(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        ui.c.para(r(v.x + FPAD, v.y, v.w - 2. * FPAD, 32.), "Click one to put it on the cut that is nearest to the line, or before the chosen clip.", F(11.6, REG), Col::WHITE.a(0.55), 15., 2, Al::L);
        let now = self.one().and_then(|c| c.join);
        let v2 = r(v.x, v.y + 40., v.w, v.h - 84.);
        self.grid(ui, v2, "ct-joins", ct::JOINS.len(), 78., |me, ui, i, c| {
            let p = r(c.x, c.y, c.w, 56.);
            let on = now.map(|j| j.0 as usize) == Some(i);
            ui.c.rr(p, 10., Col::WHITE.a(0.07));
            // both pictures, on the way
            let hot = ui.hot(p);
            let u = ui.anim(hid("ct-jn", i), if hot { 1. } else { 0.36 }, 3.5);
            let (a, z) = (rgb(0xff8a4c), rgb(0x4c7dff));
            let w = p.inset(5.);
            ui.c.push(w, 1.);
            ui.c.rr_grad(w, 6., a, rgb(0xd9407a), true);
            let e = u * u * (3. - 2. * u);
            match i { 1 => ui.c.rr(w, 6., Col::BLACK.a(1. - (2. * e - 1.).abs())), 2 => ui.c.rr(w, 6., Col::WHITE.a(1. - (2. * e - 1.).abs())), 3 | 4 => ui.c.rr_grad(r(w.x + w.w * (1. - e), w.y, w.w, w.h), 0., z, rgb(0x2fb6c9), true), 5 => ui.c.rr_grad(r(w.x, w.y, w.w * e, w.h), 0., z, rgb(0x2fb6c9), true), 6 | 11 => ui.c.circle(w.cx(), w.cy(), w.w * 0.62 * e, z), 7 => ui.c.rr_grad(R::center(w.cx(), w.cy(), w.w * e, w.h * e), 6., z, rgb(0x2fb6c9), true), 10 => for k in 0..5 { ui.c.rect(r(w.x, w.y + w.h * k as f32 / 5., w.w, w.h / 5. * e), z) }, _ => ui.c.rr_grad(w, 6., z.a(e), rgb(0x2fb6c9).a(e), true) }
            if i == 11 { ui.c.ring(w.cx(), w.cy(), w.w * 0.62 * e, 2., Col::WHITE.a(0.75)) }
            ui.c.pop();
            if on { ui.c.stroke(p, 10., 2., th.accent) }
            ui.c.text(r(c.x + 1., p.bottom() + 3., c.w, 18.), ct::JOINS[i].0, F(11.4, MED), Col::WHITE.a(0.85), Al::L);
            if ui.click(hid("ct-join", i), p).clicked { me.join_all(i as u8, 0.8, false) }
        });
        if ui.button(hid("ct-joinall", 0), r(v.x + FPAD, v.bottom() - 36., v.w - 2. * FPAD, 28.), "Dissolve Between All Clips", false) { let k = now.map_or(0, |j| j.0); self.join_all(k, 0.6, true) }
    }
    fn effects(&mut self, ui: &mut Ui, v: R) {
        self.grid(ui, v, "ct-fx", ct::FX.len(), 74., |me, ui, i, c| {
            let p = r(c.x, c.y, c.w, 52.);
            ui.c.rr_grad(p, 10., from_hsv([0.52 + i as f32 * 0.034, 0.48, 0.52]), from_hsv([0.60 + i as f32 * 0.034, 0.55, 0.28]), true);
            ui.c.sym_w(ct::FX[i].1, p.cx(), p.cy(), 21., Col::WHITE.a(0.95), 1.8);
            ui.c.text(r(c.x + 1., p.bottom() + 3., c.w, 18.), ct::FX[i].0, F(11.4, MED), Col::WHITE.a(0.85), Al::L);
            let o = ui.click(hid("ct-fxc", i), p);
            if o.hover { ui.c.stroke(p.inset(-1.5), 11., 1.6, Col::WHITE.a(0.55)) }
            if o.clicked { me.all(|c| c.fx.push(Fx { kind: i as u8, on: true, v: ct::FX[i].3 })); me.tab = 0 }
        })
    }
    fn looks_of(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let l = ct::look::looks();
        let now = self.one().map(|c| c.color);
        // on a picture of the clip itself
        let base = self.one().cloned().and_then(|c| { let m = c.media().and_then(|m| self.p.med(m)).cloned()?; self.seen.thumb(&m, c.inside(c.len * 0.4)) });
        let key = base.as_ref().map_or(0, |b| Arc::as_ptr(b) as usize);
        self.grid(ui, v, "ct-looks", l.len(), 88., |me, ui, i, c| {
            let p = r(c.x, c.y, c.w, 66.);
            thread_local!(static MADE: std::cell::RefCell<HashMap<(usize, usize), Arc<Pixmap>>> = Default::default());
            let pic = MADE.with(|m| { let mut m = m.borrow_mut(); if m.len() > 60 { m.clear() } m.entry((key, i)).or_insert_with(|| { let mut q = match &base { Some(b) => (**b).clone(), None => sample_view() }; ct::look::grade(&mut q, &Grade { look: i as u8, ..Default::default() }); Arc::new(q) }).clone() });
            ui.c.cover(&pic, p, 10.);
            if now.is_some_and(|g| g.look as usize == i) { ui.c.stroke(p, 10., 2.2, th.accent) }
            ui.c.text(r(c.x + 1., p.bottom() + 3., c.w, 18.), l[i].0, F(11.4, MED), Col::WHITE.a(0.85), Al::L);
            let o = ui.click(hid("ct-look", i), p);
            if o.hover { ui.c.stroke(p.inset(-1.5), 11., 1.6, Col::WHITE.a(0.55)) }
            if o.clicked { me.all(|c| { c.color.look = i as u8; c.color.much = 1. }) }
        })
    }
    fn sounds(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let mut y = v.y + 2.;
        let x = v.x + FPAD;
        let w = v.w - 2. * FPAD;
        // speak over the film
        let b = r(x, y, w, 58.);
        ui.c.rr(b, 12., Col::WHITE.a(0.07));
        let on = self.mic.is_some();
        let c = R::center(b.x + 29., b.cy(), 38., 38.);
        let o = ui.click(hid("ct-mic", 0), c);
        ui.c.circle(c.cx(), c.cy(), 19., rgb(0xff3b30).mix(Col::BLACK, if o.hover { 0.15 } else { 0. }));
        if on { let l = self.mic.as_ref().map_or(0., |m| m.0.level()); ui.c.ring(c.cx(), c.cy(), 20. + l * 8., 2., rgb(0xff3b30).a(0.6)); ui.c.rr(R::center(c.cx(), c.cy(), 13., 13.), 3., Col::WHITE) } else { ui.c.sym_w("mic", c.cx(), c.cy(), 17., Col::WHITE, 2.1) }
        ui.c.text(r(b.x + 58., b.y + 11., b.w - 60., 18.), if on { "Recording…" } else { "Speak Over It" }, F(13., SEMI), Col::WHITE, Al::L);
        ui.c.text(r(b.x + 58., b.y + 29., b.w - 60., 18.), &if on { short(self.mic.as_ref().map_or(0., |m| m.0.seconds() as f64)) } else { "The film plays while you talk".into() }, F(11.4, REG), Col::WHITE.a(0.6), Al::L);
        if o.clicked { self.speak() }
        y += 68.;
        let note = |ui: &mut Ui, y: f32, t: &str| ui.c.text(r(x, y, w, 18.), t, F(11.4, REG), Col::WHITE.a(0.55), Al::L);
        for (i, (s, t, d)) in [("activity", "Cut to the Beat", "Every cut lands on the music"), ("mic", "Even Out the Voices", "All clips become equally loud"), ("volume-1", "Music Steps Back", "While somebody speaks"), ("scissors", "Take Out the Pauses", "Where nothing is said")].into_iter().enumerate() {
            let b = r(x, y, w, 46.);
            let o = ui.click(hid("ct-snd", i), b);
            ui.c.rr(b, 12., Col::WHITE.a(if o.hover { 0.14 } else { 0.07 }));
            ui.c.sym_w(s, b.x + 23., b.cy(), 17., th.accent.mix(Col::WHITE, 0.35), 2.);
            ui.c.text(r(b.x + 44., b.y + 6., b.w - 50., 18.), t, F(12.6, SEMI), Col::WHITE, Al::L);
            ui.c.text(r(b.x + 44., b.y + 22., b.w - 50., 18.), d, F(11., REG), Col::WHITE.a(0.55), Al::L);
            if o.clicked { self.ask = ["cut to the beat", "even out the voices", "music steps back", "take out the pauses"][i].into(); self.answer(); self.say_last() }
            y += 52.
        }
        if y + 20. < v.bottom() { note(ui, y + 2., "Music and sounds you import go below the story."); }
    }
    fn say_last(&mut self) { if let Some((_, s)) = self.said.last().cloned() { self.say(&s) } }

    // ------------------------------------------------------------ the chosen clip

    /// One setting: its name, a slider, a number, and a diamond where it can move.
    #[allow(clippy::too_many_arguments)]
    fn slide(&mut self, ui: &mut Ui, q: R, y: &mut f32, name: &str, v: f32, lo: f32, hi: f32, rest: f32, show: &str, prop: Option<u8>) -> Option<f32> {
        let b = r(q.x + FPAD, *y, q.w - 2. * FPAD, 25.);
        *y += 25.;
        if b.bottom() < q.y - 60. || b.y > q.bottom() + 60. { return None }
        let id = hid(name, 91) ^ hid("ct-slide", prop.map_or(0, |p| p as usize + 1));
        let nw = 74.;
        let o = ui.click(id ^ 0x31, r(b.x, b.y, nw, b.h));
        ui.c.text(r(b.x, b.y, nw + 6., b.h), &fit(name, F(12., REG), nw + 4., false), F(12., REG), Col::WHITE.a(if (v - rest).abs() > 0.001 { 0.95 } else { 0.66 }), Al::L);
        let kw = if prop.is_some() { 18. } else { 0. };
        let s = r(b.x + nw + 6., b.y, b.w - nw - 6. - 44. - kw, b.h);
        let mut u = ((v - lo) / (hi - lo)).clamp(0., 1.);
        let was = u;
        if ui.i.pressed && r(s.x - 8., s.y, s.w + 16., s.h).has(ui.i.mouse) && ui.hot(b) { self.mark() }
        let ch = ui.slider(id, s, &mut u);
        let n = match show { "%" => format!("{:.0} %", v * 100.), "°" => format!("{:.0}°", v), "dB" => if v <= -59. { "Off".into() } else { format!("{v:+.1}") }, "s" => format!("{v:.1} s"), "×" => format!("{v:.2}×"), "n" => format!("{:.0}", v * 100.), _ => format!("{:+.0}", v * 100.) };
        ui.c.text(r(b.right() - 46. - kw, b.y, 44., b.h), &n, F(11.4, MED), Col::WHITE.a(0.8), Al::Rt);
        if let Some(p) = prop {
            let c = R::center(b.right() - 6., b.cy(), 16., 18.);
            let t = self.now();
            let one = self.one().cloned();
            let (moves, here) = one.as_ref().map_or((false, false), |c| (c.moves(p), c.keys.iter().any(|k| k.prop == p && (k.t - (t - c.at)).abs() < 0.03)));
            let k = ui.click(id ^ 0x77, c);
            let col = if here { rgb(0xffcf33) } else { Col::WHITE.a(if moves || k.hover { 0.9 } else { 0.32 }) };
            let (x, y) = (c.cx(), c.cy());
            let d = [(x - 4.5, y), (x, y - 4.5), (x + 4.5, y), (x, y + 4.5)];
            if moves { ui.c.poly(&d, col) } else { ui.c.line(&[d[0], d[1], d[2], d[3], d[0]], 1.3, col) }
            if k.clicked { self.mark(); if let Some(i) = self.sel.first().copied() { if let Some(c) = self.p.clip_mut(i) { let d = t - c.at; if here { c.keys.retain(|k| !(k.prop == p && (k.t - d).abs() < 0.03)) } else { let v = c.val(p, d); c.key(p, d, v) } } } }
        }
        if o.dbl { self.mark(); return Some(rest) }
        if ch && u != was { let mut n = lo + (hi - lo) * u; if (n - rest).abs() < (hi - lo) * 0.018 { n = rest } self.touch(); return Some(n) }
        None
    }
    fn inspector(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let Some(c) = self.one().cloned() else { ui.c.text(q, "Click a clip to change it", F(12.6, REG), Col::WHITE.a(0.45), Al::C); return };
        let lane = self.p.find(c.id).map(|f| f.0).unwrap_or((false, 0));
        let media = c.media().and_then(|m| self.p.med(m)).cloned();
        let sound = lane.0;
        let name = if self.sel.len() > 1 { format!("{} clips", self.sel.len()) } else { match &c.what { What::Title(_) => "Title".into(), What::Adjust => "Adjustment".into(), _ => c.name.clone() } };
        ui.c.text(r(q.x + FPAD, q.y + 11., q.w - 28., 20.), &fit(&name, F(14., BOLD), q.w - 90., true), F(14., BOLD), Col::WHITE, Al::L);
        ui.c.text(r(q.x + FPAD, q.y + 11., q.w - 2. * FPAD, 20.), &short(c.len), F(12., MED), Col::WHITE.a(0.6), Al::Rt);
        let tabs: &[&str] = if sound { &["Sound", "Speed"] } else if media.as_ref().is_some_and(|m| m.sort == Sort::Film) { &["Picture", "Color", "Sound", "Speed"] } else { &["Picture", "Color"] };
        let ids: &[usize] = if sound { &[2, 3] } else { &[0, 1, 2, 3] };
        let mut at = ids.iter().take(tabs.len()).position(|i| *i == self.tab).unwrap_or(0);
        let b = r(q.x + FPAD, q.y + 38., q.w - 2. * FPAD, 28.);
        ui.c.rr(b, 14., Col::WHITE.a(0.08));
        let w = b.w / tabs.len() as f32;
        let x = ui.anim(hid("ct-tabs", 0), at as f32, 18.);
        ui.c.rr(r(b.x + x * w + 2., b.y + 2., w - 4., 24.), 12., Col::WHITE.a(0.22));
        for (i, t) in tabs.iter().enumerate() { let k = r(b.x + i as f32 * w, b.y, w, b.h); ui.c.text(k, t, F(11.8, if i == at { SEMI } else { MED }), Col::WHITE.a(if i == at { 1. } else { 0.66 }), Al::C); if ui.click(hid("ct-tab", i), k).clicked { self.tab = ids[i]; at = i } }
        let v = r(q.x, q.y + 74., q.w, q.h - 82.);
        let id = hid("ct-insp", 0);
        let tall = ui.m.anim.get(&(id ^ 1)).copied().unwrap_or(0.);
        let off = ui.scroll_begin(id, v, tall);
        let mut y = v.y - off;
        match ids[at] { 0 => self.picture_tab(ui, v, &mut y, &c), 1 => self.color_tab(ui, v, &mut y, &c), 2 => self.sound_tab(ui, v, &mut y, &c), _ => self.speed_tab(ui, v, &mut y, &c) }
        ui.m.anim.insert(id ^ 1, y + off - v.y + 12.);
        ui.scroll_end(id, v, tall);
        let _ = th;
    }
    fn head2(&self, ui: &mut Ui, q: R, y: &mut f32, t: &str) { *y += 8.; ui.c.rect(r(q.x + FPAD, *y, q.w - 2. * FPAD, 0.7), Col::WHITE.a(0.10)); ui.c.text(r(q.x + FPAD, *y + 7., 200., 20.), t, F(12., SEMI), Col::WHITE.a(0.92), Al::L); *y += 30. }
    fn chips(&mut self, ui: &mut Ui, q: R, y: &mut f32, key: &str, l: &[&str], on: usize) -> Option<usize> {
        let mut x = q.x + FPAD;
        let mut got = None;
        for (i, t) in l.iter().enumerate() {
            let f = F(11.4, MED);
            let w = measure(t, f) + 18.;
            if x + w > q.right() - FPAD { x = q.x + FPAD; *y += 27. }
            let b = r(x, *y, w, 23.);
            let o = ui.click(hid(key, i), b);
            ui.c.rr(b, 11.5, if i == on { ui.cx.th.accent } else { Col::WHITE.a(if o.hover { 0.18 } else { 0.09 }) });
            ui.c.text(b, t, f, Col::WHITE, Al::C);
            if o.clicked { got = Some(i) }
            x += w + 6.
        }
        *y += 31.;
        got
    }
    fn each(&mut self, f: impl Fn(&mut Clip)) { for i in self.sel.clone() { if let Some(c) = self.p.clip_mut(i) { f(c) } } self.touch() }
    fn picture_tab(&mut self, ui: &mut Ui, q: R, y: &mut f32, c: &Clip) {
        let t = self.now();
        let d = (t - c.at).clamp(0., c.len);
        if let What::Title(k) = &c.what {
            let mut k = k.clone();
            let mut l: Vec<String> = k.text.split('\n').map(String::from).collect();
            for i in 0..=l.len().min(5) {
                let b = r(q.x + FPAD, *y, q.w - 2. * FPAD, 28.);
                if i == l.len() { let o = ui.click(hid("ct-line+", 0), r(b.x, b.y, 90., 20.)); ui.c.text(r(b.x, b.y - 2., 120., 20.), "+ Another line", F(11.4, MED), Col::WHITE.a(if o.hover { 0.95 } else { 0.55 }), Al::L); if o.clicked { self.mark(); l.push("More".into()); k.text = l.join("\n"); let k = k.clone(); self.each(|c| c.what = What::Title(k.clone())) } *y += 24.; break }
                ui.c.rr(b, 9., Col::WHITE.a(0.09));
                let id = hid("ct-words", i);
                let was = ui.m.focus == id;
                let mut s = l[i].clone();
                let (ch, enter) = ui.field(id, b, &mut s, if i > 0 { "Empty lines go away" } else { "Write something" }, F(13., MED), true);
                if !was && ui.m.focus == id { self.mark() }
                if ch { l[i] = s; k.text = l.join("\n"); let k = k.clone(); self.each(|c| c.what = What::Title(k.clone())) }
                if (enter || was && ui.m.focus != id) && i > 0 && l[i].trim().is_empty() { l.remove(i); k.text = l.join("\n"); let k = k.clone(); self.each(|c| c.what = What::Title(k.clone())); break }
                *y += 34.
            }
            let mut n = k.clone();
            if let Some(v) = self.slide(ui, q, y, "Letters", k.size / 100., 0.2, 3., 0.84, "%", None) { n.size = v * 100. }
            if let Some(v) = self.slide(ui, q, y, "Weight", k.weight as f32 / 100., 1., 9., 7., "n", None) { n.weight = (v.round() * 100.) as u16 }
            *y += 6.;
            self.dots(ui, q, y, "ct-ink", k.color, &mut n.color);
            ui.c.text(r(q.x + FPAD, *y, 100., 18.), "Behind it", F(11.6, REG), Col::WHITE.a(0.66), Al::L);
            *y += 21.;
            if let Some(i) = self.chips(ui, q, y, "ct-back", &ct::BACKS, k.back as usize) { self.mark(); n.back = i as u8 }
            if matches!(n.back, 2 | 3) { self.dots(ui, q, y, "ct-fill", k.fill, &mut n.fill) }
            ui.c.text(r(q.x + FPAD, *y, 100., 18.), "How it comes", F(11.6, REG), Col::WHITE.a(0.66), Al::L);
            *y += 21.;
            if let Some(i) = self.chips(ui, q, y, "ct-moves", &ct::MOVES, k.moves as usize) { self.mark(); n.moves = i as u8 }
            if n != k { self.each(|c| if matches!(c.what, What::Title(_)) { c.what = What::Title(n.clone()) }) }
            self.head2(ui, q, y, "Place")
        }
        if let What::Color(a, z) = c.what { let (mut a2, mut z2) = (a, z); self.dots(ui, q, y, "ct-ca", a, &mut a2); self.dots(ui, q, y, "ct-cz", z, &mut z2); if (a2, z2) != (a, z) { self.each(|c| c.what = What::Color(a2, z2)) } }
        if !matches!(c.what, What::Adjust) {
            for (p, n, lo, hi, rest, s) in [(2u8, "Size", 0.1, 4., 1., "%"), (0, "Left, right", -1., 1., 0., ""), (1, "Up, down", -1., 1., 0., ""), (3, "Turn", -180., 180., 0., "°"), (4, "See-through", 0., 1., 1., "%")] {
                if let Some(v) = self.slide(ui, q, y, n, c.val(p, d), lo, hi, rest, s, Some(p)) { self.each(|c| { let d = (t - c.at).clamp(0., c.len); c.put(p, d, v) }) }
            }
            if let Some(v) = self.slide(ui, q, y, "Round", c.round, 0., 1., 0., "%", None) { self.each(|c| c.round = v) }
            *y += 5.;
            let mut x = q.x + FPAD;
            for (i, (s, on)) in [("maximize", c.fill), ("flip", c.flip.0), ("arrow-up-down", c.flip.1)].into_iter().enumerate() {
                let b = r(x, *y, 34., 28.);
                let o = ui.click(hid("ct-flip", i), b);
                ui.c.rr(b, 9., if on { ui.cx.th.accent } else { Col::WHITE.a(if o.hover { 0.18 } else { 0.09 }) });
                ui.c.sym_w(s, b.cx(), b.cy(), 14.5, Col::WHITE, 1.9);
                if o.clicked { self.mark(); self.each(|c| match i { 0 => c.fill = !c.fill, 1 => c.flip.0 = !c.flip.0, _ => c.flip.1 = !c.flip.1 }) }
                x += 40.
            }
            ui.picker(hid("ct-blend", 0), q.right() - FPAD, *y + 14., crate::design::BLENDS[c.blend as usize % 16].0, || crate::design::BLENDS.iter().enumerate().map(|(i, b)| Item::new(b.0, todo("cut", &format!("blend:{i}"))).on(c.blend as usize == i)).collect());
            *y += 36.;
            // one touch, and a photo or film moves softly
            ui.c.text(r(q.x + FPAD, *y, 160., 18.), "Slow camera", F(11.6, REG), Col::WHITE.a(0.66), Al::L);
            *y += 21.;
            if let Some(i) = self.chips(ui, q, y, "ct-cam", &["None", "Closer", "Away", "Left", "Right"], usize::MAX) { self.mark(); self.each(|c| { c.keys.retain(|k| k.prop == 5 || k.prop == 4 || k.prop == 3); let e = c.len; let (a, z, x) = match i { 1 => (1., 1.18, 0.), 2 => (1.18, 1., 0.), 3 => (1.14, 1.14, 0.05), 4 => (1.14, 1.14, -0.05), _ => { c.scale = 1.; c.x = 0.; return } }; c.keys.push(ct::Key { prop: 2, t: 0., v: a, ease: 0 }); c.keys.push(ct::Key { prop: 2, t: e, v: z, ease: 0 }); if x != 0. { c.keys.push(ct::Key { prop: 0, t: 0., v: x, ease: 0 }); c.keys.push(ct::Key { prop: 0, t: e, v: -x, ease: 0 }) } }) }
            if c.media().is_some() {
                self.head2(ui, q, y, "Crop");
                for (i, n) in ["Left", "Top", "Right", "Bottom"].into_iter().enumerate() { if let Some(v) = self.slide(ui, q, y, n, c.crop[i], 0., 0.8, 0., "%", None) { self.each(|c| c.crop[i] = v.min(0.95 - c.crop[(i + 2) % 4])) } }
            }
        }
        if let Some((k, secs)) = c.join { self.head2(ui, q, y, "Transition before it"); if let Some(v) = self.slide(ui, q, y, ct::JOINS[k as usize % 12].0, secs, 0.1, 3., 0.8, "s", None) { self.each(|c| if let Some(j) = &mut c.join { j.1 = v.min(c.len as f32) }) } }
        for (i, f) in c.fx.iter().enumerate() {
            let k = ct::FX[f.kind as usize % ct::FX.len()];
            self.head2(ui, q, y, k.0);
            for (n, s) in [("x", 0), (if f.on { "eye" } else { "eye-off" }, 1)] { let b = R::center(q.right() - FPAD - 8. - s as f32 * 24., *y - 13., 22., 20.); let o = ui.click(hid("ct-fxb", i * 2 + s), b); ui.c.sym_w(n, b.cx(), b.cy(), 13., Col::WHITE.a(if o.hover { 1. } else { 0.6 }), 2.); if o.clicked { self.mark(); let id = c.id; if let Some(c) = self.p.clip_mut(id) { if s == 0 { c.fx.remove(i); } else { c.fx[i].on = !c.fx[i].on } } return } }
            for j in 0..3 { if !k.2[j].is_empty() { let key = format!("{}{}", k.2[j], " ".repeat(i)); if let Some(v) = self.slide(ui, q, y, &key, f.v[j], 0., 1., k.3[j], "%", None) { let id = c.id; if let Some(c) = self.p.clip_mut(id) { c.fx[i].v[j] = v } } } }
        }
        self.head2(ui, q, y, "Comes and goes");
        if let Some(v) = self.slide(ui, q, y, "Fades in", c.fade.0, 0., 4., 0., "s", None) { self.each(|c| c.fade.0 = v.min(c.len as f32 * 0.9)) }
        if let Some(v) = self.slide(ui, q, y, "Fades out", c.fade.1, 0., 4., 0., "s", None) { self.each(|c| c.fade.1 = v.min(c.len as f32 * 0.9)) }
    }
    /// A row of colors to choose from.
    fn dots(&mut self, ui: &mut Ui, q: R, y: &mut f32, key: &str, now: [u8; 3], out: &mut [u8; 3]) {
        let l: [u32; 11] = [0xffffff, 0x0a0a0c, 0xff453a, 0xff9f0a, 0xffd60a, 0x32d74b, 0x40c8e0, 0x0a84ff, 0x7d5cff, 0xff4f9a, 0xffe2aa];
        let w = (q.w - 2. * FPAD) / l.len() as f32;
        for (i, c) in l.into_iter().enumerate() {
            let k = R::center(q.x + FPAD + (i as f32 + 0.5) * w, *y + 11., w, 22.);
            let col = rgb(c);
            let o = ui.click(hid(key, i), k);
            ui.c.circle(k.cx(), k.cy(), if o.hover { 9.5 } else { 8.5 }, col);
            ui.c.ring(k.cx(), k.cy(), 8.5, 0.8, Col::WHITE.a(0.25));
            if [col.0, col.1, col.2] == now { ui.c.ring(k.cx(), k.cy(), 11., 1.8, Col::WHITE) }
            if o.clicked { self.mark(); *out = [col.0, col.1, col.2] }
        }
        *y += 30.
    }
    fn color_tab(&mut self, ui: &mut Ui, q: R, y: &mut f32, c: &Clip) {
        let b = r(q.x + FPAD, *y + 2., q.w - 2. * FPAD, 28.);
        if ui.button(hid("ct-heal", 0), b, "Balance by Itself", false) { self.heal_all() }
        *y += 40.;
        let g = c.color;
        let l: [(&str, f32); 8] = [("Light", g.light), ("Contrast", g.contrast), ("Highlights", g.bright), ("Shadows", g.dark), ("Warmth", g.warm), ("Tint", g.tint), ("Color", g.rich), ("Vibrance", g.alive)];
        for (i, (n, v)) in l.into_iter().enumerate() { if let Some(v) = self.slide(ui, q, y, n, v, -1., 1., 0., "", None) { self.each(|c| { let g = &mut c.color; *[&mut g.light, &mut g.contrast, &mut g.bright, &mut g.dark, &mut g.warm, &mut g.tint, &mut g.rich, &mut g.alive][i] = v }) } }
        if g.look > 0 { self.head2(ui, q, y, ct::look::looks()[g.look as usize % 12].0); if let Some(v) = self.slide(ui, q, y, "How much", g.much, 0., 1., 1., "%", None) { self.each(|c| c.color.much = v) } }
        self.head2(ui, q, y, "Wheels");
        let w = (q.w - 2. * FPAD) / 3.;
        for (i, n) in ["Shadows", "Middle", "Lights"].into_iter().enumerate() { self.wheel_at(ui, R::center(q.x + FPAD + (i as f32 + 0.5) * w, *y + w * 0.44, w - 8., w - 8.), i, g.wheels[i]); ui.c.text(r(q.x + FPAD + i as f32 * w, *y + w * 0.93, w, 16.), n, F(10.8, MED), Col::WHITE.a(0.7), Al::C); }
        *y += w + 18.
    }
    fn wheel_at(&mut self, ui: &mut Ui, b: R, i: usize, v: [f32; 3]) {
        let d = b.w.min(b.h);
        let b = R::center(b.cx(), b.cy(), d, d);
        let o = ui.click(hid("ct-wheel", i), b);
        ui.c.image(&self.wheel.clone(), b, 1.);
        ui.c.ring(b.cx(), b.cy(), d / 2., 1.2, Col::WHITE.a(0.2));
        let k = d / 2. - 5.;
        if o.down { self.mark(); self.grab = Some(Grab::Wheel(i)) }
        if matches!(self.grab, Some(Grab::Wheel(n)) if n == i) && ui.i.down {
            let (mut x, mut z) = ((ui.i.mouse.0 - b.cx()) / k, (ui.i.mouse.1 - b.cy()) / k);
            let l = x.hypot(z);
            if l > 1. { x /= l; z /= l }
            if l < 0.07 { (x, z) = (0., 0.) }
            self.each(|c| { c.color.wheels[i][0] = x * 0.6; c.color.wheels[i][1] = z * 0.6 })
        }
        if o.dbl { self.mark(); self.each(|c| c.color.wheels[i] = [0.; 3]) }
        let p = (b.cx() + v[0] / 0.6 * k, b.cy() + v[1] / 0.6 * k);
        ui.c.line(&[(b.cx(), b.cy()), p], 1., Col::WHITE.a(0.5));
        ui.c.circle(p.0, p.1, 5., Col::WHITE);
        ui.c.ring(p.0, p.1, 5., 1., Col::BLACK.a(0.4))
    }
    /// The page for color: three large wheels, and every slider beside them.
    fn color_room(&mut self, ui: &mut Ui, q: R) {
        let Some(c) = self.one().cloned() else { ui.c.text(q, "Click a clip above to give it color", F(13., REG), Col::WHITE.a(0.5), Al::C); return };
        let g = c.color;
        let d = (q.h - 74.).min(q.w * 0.17);
        for (i, n) in ["Shadows", "Middle", "Lights"].into_iter().enumerate() {
            let x = q.x + 22. + i as f32 * (d + 26.);
            ui.c.text(r(x, q.y + 10., d, 18.), n, F(12.2, SEMI), Col::WHITE.a(0.9), Al::C);
            self.wheel_at(ui, r(x, q.y + 32., d, d), i, g.wheels[i]);
            let mut u = (g.wheels[i][2] / 0.6 + 1.) / 2.;
            let s = r(x + 6., q.y + 38. + d, d - 12., 22.);
            if ui.i.pressed && s.has(ui.i.mouse) { self.mark() }
            if ui.slider(hid("ct-wl", i), s, &mut u) { let v = if (u - 0.5).abs() < 0.02 { 0. } else { (u * 2. - 1.) * 0.6 }; self.each(|c| c.color.wheels[i][2] = v) }
        }
        let x = q.x + 22. + 3. * (d + 26.);
        let w = (q.right() - x - 8.) / 2.;
        let l: [(&str, f32); 8] = [("Light", g.light), ("Contrast", g.contrast), ("Highlights", g.bright), ("Shadows", g.dark), ("Warmth", g.warm), ("Tint", g.tint), ("Color", g.rich), ("Vibrance", g.alive)];
        for k in 0..2 { let mut y = q.y + 34.; for (i, (n, v)) in l.into_iter().enumerate().skip(k * 4).take(4) { let b = r(x + k as f32 * w, q.y, w, q.h); if let Some(v) = self.slide(ui, b, &mut y, n, v, -1., 1., 0., "", None) { self.each(|c| { let g = &mut c.color; *[&mut g.light, &mut g.contrast, &mut g.bright, &mut g.dark, &mut g.warm, &mut g.tint, &mut g.rich, &mut g.alive][i] = v }) } y += 5. } }
        let mut y = q.bottom() - 40.;
        let names: Vec<&str> = ct::look::looks().iter().map(|l| l.0).collect();
        let n = names.len().min(((w * 2.) / 92.) as usize);
        if q.h > 214. { if let Some(i) = self.chips(ui, r(x, q.y, w * 2., q.h), &mut y, "ct-lk", &names[..n], g.look as usize) { self.mark(); self.each(|c| c.color.look = i as u8) } }
        if ui.button(hid("ct-heal", 1), r(q.right() - 142., q.y + 8., 128., 24.), "Balance by Itself", false) { self.heal_all() }
    }
    /// Every clip of the story as a small picture.
    fn clips_strip(&mut self, ui: &mut Ui, q: R) {
        let l = self.p.video[0].clips.clone();
        let mut x = q.x + 8.;
        for c in &l {
            let b = r(x, q.y + 6., 74., q.h - 12.);
            if b.right() > q.right() - 6. { break }
            let o = ui.click(hid("ct-strip", c.id as usize), b);
            match c.media().and_then(|m| self.p.med(m)).cloned().and_then(|m| self.seen.thumb(&m, c.inside(c.len * 0.3))) { Some(p) => { let mut q = (*p).clone(); if !c.color.plain() { ct::look::grade(&mut q, &c.color) } ui.c.cover(&Arc::new(q), b, 7.) } None => ui.c.rr(b, 7., Col::WHITE.a(0.1)) }
            if self.sel.contains(&c.id) { ui.c.stroke(b, 7., 2.2, rgb(0xffcf33)) } else if o.hover { ui.c.stroke(b, 7., 1.4, Col::WHITE.a(0.6)) }
            if o.clicked { self.sel = vec![c.id]; self.seek(c.at + c.len * 0.3) }
            x += 80.
        }
    }
    fn heal_all(&mut self) { self.mark(); let t = self.now(); let mut n = 0; for i in self.sel.clone() { if let Some(c) = self.p.clip(i).cloned() { if let Some(m) = c.media().and_then(|m| self.p.med(m)).cloned() { let at = c.inside(if t > c.at && t < c.end() { t - c.at } else { c.len * 0.4 }); self.seen.ask(Job::Heal(i, m, at)); n += 1 } } } if n == 0 { self.past.pop(); } }
    fn sound_tab(&mut self, ui: &mut Ui, q: R, y: &mut f32, c: &Clip) {
        let t = self.now();
        if c.apart && !self.p.find(c.id).is_some_and(|f| f.0.0) { ui.c.para(r(q.x + FPAD, *y + 4., q.w - 2. * FPAD, 40.), "Its sound was taken off and is a clip of its own.", F(12., REG), Col::WHITE.a(0.6), 16., 3, Al::L); *y += 44.; return }
        if let Some(v) = self.slide(ui, q, y, "Loudness", c.val(5, t - c.at), -60., 18., 0., "dB", Some(5)) { self.each(|c| { let d = (t - c.at).clamp(0., c.len); c.put(5, d, v) }) }
        if let Some(v) = self.slide(ui, q, y, "Left, right", c.pan, -1., 1., 0., "", None) { self.each(|c| c.pan = v) }
        if let Some(v) = self.slide(ui, q, y, "Fades in", c.fade.0, 0., 6., 0., "s", None) { self.each(|c| c.fade.0 = v.min(c.len as f32 * 0.9)) }
        if let Some(v) = self.slide(ui, q, y, "Fades out", c.fade.1, 0., 6., 0., "s", None) { self.each(|c| c.fade.1 = v.min(c.len as f32 * 0.9)) }
        self.head2(ui, q, y, "Tone");
        for (i, n) in ["Low", "Voice", "High"].into_iter().enumerate() { if let Some(v) = self.slide(ui, q, y, n, c.tone[i], -12., 12., 0., "dB", None) { self.each(|c| c.tone[i] = v) } }
        *y += 4.;
        if let Some(i) = self.chips(ui, q, y, "ct-tone", &["Clear voice", "Warm", "Telephone", "As it was"], usize::MAX) { self.mark(); self.each(|c| c.tone = [[-5., 3., 3.5], [4., 0., -3.], [-12., 8., -12.], [0.; 3]][i]) }
        self.head2(ui, q, y, "Behavior");
        for (i, (n, on)) in [("Silent", c.mute), ("Steps back while somebody speaks", c.duck)].into_iter().enumerate() {
            let b = r(q.x + FPAD, *y, q.w - 2. * FPAD, 26.);
            ui.c.para(r(b.x, b.y + if i == 0 { 5. } else { -1. }, b.w - 50., 15.), n, F(12., REG), Col::WHITE.a(0.85), 14., 2, Al::L);
            if ui.toggle(hid("ct-beh", i), b.right(), b.cy(), on) != on { self.mark(); self.each(|c| if i == 0 { c.mute = !on } else { c.duck = !on }) }
            *y += 32.
        }
        let film = !self.p.find(c.id).is_some_and(|f| f.0.0);
        if film { if ui.button(hid("ct-det", 0), r(q.x + FPAD, *y + 4., q.w - 2. * FPAD, 28.), "Take Off the Sound", false) { self.mark(); for i in self.sel.clone() { self.p.detach(i); } } *y += 40. }
    }
    fn speed_tab(&mut self, ui: &mut Ui, q: R, y: &mut f32, c: &Clip) {
        let v = (c.speed.max(0.05)).log2();
        let b = r(q.x + FPAD, *y, q.w - 2. * FPAD, 44.);
        ui.c.text(b, &format!("{}×", (c.speed * 100.).round() / 100.), F(26., BOLD), Col::WHITE, Al::C);
        *y += 48.;
        let mut u = ((v + 4.) / 8.).clamp(0., 1.);
        let s = r(q.x + FPAD, *y, q.w - 2. * FPAD, 24.);
        if ui.i.pressed && s.has(ui.i.mouse) { self.mark() }
        if ui.slider(hid("ct-speed", 0), s, &mut u) { let mut k = 2f32.powf(u * 8. - 4.); for n in [0.25, 0.5, 1., 2., 4.] { if (k / n).log2().abs() < 0.09 { k = n } } let k = (k * 100.).round() / 100.; for i in self.sel.clone() { self.p.set_speed(i, k) } self.touch() }
        *y += 32.;
        if let Some(i) = self.chips(ui, q, y, "ct-sp", &["¼×", "½×", "1×", "2×", "4×", "8×"], [0.25, 0.5, 1., 2., 4., 8.].iter().position(|k| *k == c.speed).unwrap_or(9)) { self.mark(); for id in self.sel.clone() { self.p.set_speed(id, [0.25, 0.5, 1., 2., 4., 8.][i]) } }
        for (i, (n, on)) in [("Backwards", c.back), ("The voice keeps its pitch", c.pitch)].into_iter().enumerate() {
            let b = r(q.x + FPAD, *y, q.w - 2. * FPAD, 26.);
            ui.c.text(b, n, F(12., REG), Col::WHITE.a(0.85), Al::L);
            if ui.toggle(hid("ct-spt", i), b.right(), b.cy(), on) != on { self.mark(); self.each(|c| if i == 0 { c.back = !on } else { c.pitch = !on }) }
            *y += 32.
        }
        if ui.button(hid("ct-frz", 0), r(q.x + FPAD, *y + 4., q.w - 2. * FPAD, 28.), "Freeze at the Line for 2 s", false) { let t = self.now(); self.mark(); if self.p.freeze(c.id, t, 2.).is_none() { self.past.pop(); self.say("Move the playhead over the clip first") } }
        *y += 40.
    }
}
/// A landscape to show the looks on, when no clip is chosen.
fn sample_view() -> Pixmap {
    let mut p = Pixmap::new(160, 90).unwrap();
    for y in 0..90 { for x in 0..160 {
        let (u, v) = (x as f32 / 160., y as f32 / 90.);
        let hill = 0.62 + 0.10 * (u * 5.).sin() + 0.04 * (u * 13. + 1.).sin();
        let near = 0.80 + 0.06 * (u * 4. + 2.).sin();
        let sun = (1. - ((u - 0.7).hypot((v - 0.42) * 0.56) / 0.10)).clamp(0., 1.);
        let c = if v > near { [52., 92. + 30. * v, 58.] } else if v > hill { [92., 118., 130.] } else { [120. + 120. * v + 60. * sun, 170. + 40. * v + 50. * sun, 225. - 60. * v] };
        let i = (y * 160 + x) * 4;
        p.data_mut()[i..i + 4].copy_from_slice(&[c[0] as u8, c[1].min(255.) as u8, c[2] as u8, 255])
    } }
    p
}
