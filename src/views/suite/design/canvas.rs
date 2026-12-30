// The canvas: what is drawn on it, and everything one does with the pointer and the keys.
impl Design {
    fn to_page(&self, m: P) -> P { let o = &self.open[self.tab.unwrap()]; ((m.0 - self.area.cx() - o.pan.0) / o.zoom, (m.1 - self.area.cy() - o.pan.1) / o.zoom) }
    fn to_view(&self, p: P) -> P { let o = &self.open[self.tab.unwrap()]; (p.0 * o.zoom + o.pan.0 + self.area.cx(), p.1 * o.zoom + o.pan.1 + self.area.cy()) }
    fn canvas(&mut self, ui: &mut Ui, a: R, cover: bool) {
        let t = self.tab.unwrap();
        if std::mem::take(&mut self.fresh) { let b = r(0., 0., a.w - LW - RW, a.h - 70.); self.open[t].fit(b, None) }
        if self.play.is_some() { return self.playing(ui, a) }
        // ---- the picture of the page, only made again when something changed
        let busy = self.grab.is_some() || ui.m.active != 0 && ui.i.down;
        let k = ui.c.s * if busy && self.slow > 34. { 0.5 } else { 1. };
        let o = &self.open[t];
        let (w, h) = ((a.w * k).round().max(1.) as u32, (a.h * k).round().max(1.) as u32);
        let key = (o.rev, o.page * 100 + t, (o.zoom * 10000.) as i32, (o.pan.0 * 8.) as i32, (o.pan.1 * 8.) as i32, w, h);
        if self.view.as_ref().is_none_or(|v| v.0 != key) {
            let now = std::time::Instant::now();
            let z = o.zoom * k;
            let tr = Transform::from_row(z, 0., 0., z, ((a.w / 2. + o.pan.0) * k).round(), ((a.h / 2. + o.pan.1) * k).round());
            if let Some(p) = dz::draw(&o.d, o.page, tr, w, h, true) { self.view = Some((key, Arc::new(p))) }
            let ms = now.elapsed().as_secs_f32() * 1000. / (k / ui.c.s).powi(2);
            self.slow = self.slow * 0.6 + ms * 0.4
        }
        if !busy && self.view.as_ref().is_some_and(|v| v.0 .5 != (a.w * ui.c.s).round() as u32) { ui.m.animating = true }
        ui.c.rect(a, if self.open[t].d.pages[self.open[t].page].show { col(self.open[t].d.pages[self.open[t].page].back) } else { ui.cx.th.win });
        if let Some((_, p)) = &self.view { ui.c.image(p, a, 1.) }
        ui.clip_push(a);
        self.gestures(ui, a, cover);
        self.marks(ui, a);
        ui.clip_pop();
        self.keys(ui)
    }
    /// Frames, handles, guides and remarks over the picture.
    fn marks(&mut self, ui: &mut Ui, a: R) {
        let th = ui.cx.th.clone();
        let t = self.tab.unwrap();
        let ac = th.accent;
        let o = &self.open[t];
        let z = o.zoom;
        // names over frames and sections, pins of remarks
        for n in o.nodes().iter().filter(|n| !n.hidden) {
            let p = self.to_view((n.x, n.y));
            match &n.kind {
                Kind::Frame | Kind::Section => { ui.c.text(r(p.0, p.1 - 19., (n.w * z).max(30.), 16.), &label(n), F(11., MED), if o.sel.contains(&n.id) { ac } else { Col::WHITE.a(0.72) }, Al::L); }
                Kind::Remark(s) => {
                    let c = R::center(p.0 + 12., p.1 + 12., 26., 26.);
                    ui.c.shadow(c, 13., 6., 2., Col::BLACK.a(0.3));
                    ui.c.rr4(c, [13., 13., 13., 3.], if o.sel.contains(&n.id) { ac } else { rgb(0xffcc33) });
                    ui.c.sym_w("*message-circle", c.cx(), c.cy(), 13., Col::WHITE, 2.);
                    if o.sel.contains(&n.id) || c.has(ui.i.mouse) {
                        let l = wrap(if s.is_empty() { "Write something…" } else { s }, F(12.3, REG), 190., 8);
                        let b = r(c.right() + 7., c.y, 210., l.len() as f32 * 17. + 16.);
                        ui.c.shadow(b, 12., 10., 3., Col::BLACK.a(0.25));
                        ui.c.rr(b, 12., th.pane);
                        for (i, s) in l.iter().enumerate() { ui.c.text(r(b.x + 10., b.y + 8. + i as f32 * 17., 190., 17.), s, F(12.3, REG), th.text, Al::L); }
                    }
                }
                Kind::Slice => { let q = r(p.0, p.1, n.w * z, n.h * z); dashed(ui, q, ac.a(0.8)) }
                _ => {}
            }
        }
        // what the pointer is over
        if self.grab.is_none() && self.typing.is_none() && matches!(self.tool, T::Move | T::Scale) && ui.i.inside && a.has(ui.i.mouse) {
            if let Some(h) = dz::hit(o.nodes(), self.to_page(ui.i.mouse), ui.i.ctrl, 3. / z).filter(|h| !o.sel.contains(h)) { self.outline(ui, h, ac.a(0.75), 1.4) }
        }
        for id in o.sel.clone() { self.outline(ui, id, ac, 1.4) }
        let o = &self.open[t];
        // the points of a line that is being worked on
        if let Some(n) = self.pen.and_then(|p| dz::find(o.nodes(), p)) {
            if let (Kind::Path(l), Some(w)) = (&n.kind, dz::way(o.nodes(), n.id)) {
                let at = |p: P| { let b = dz::around(&w, 0., 0.); let _ = b; let mut q = tiny_skia::Point::from_xy(p.0, p.1); w.map_point(&mut q); self.to_view((q.x, q.y)) };
                for p in l.iter().flat_map(|s| &s.pts) {
                    let c = at(p.p);
                    for h in [p.a, p.b] { if h != (0., 0.) { let e = at((p.p.0 + h.0, p.p.1 + h.1)); ui.c.line(&[c, e], 1., ac.a(0.8)); ui.c.circle(e.0, e.1, 3.6, Col::WHITE); ui.c.ring(e.0, e.1, 3.6, 1.2, ac) } }
                    let s = R::center(c.0, c.1, 7., 7.);
                    ui.c.rr(s, 1.5, Col::WHITE);
                    ui.c.stroke(s, 1.5, 1.3, ac)
                }
            }
        } else if self.typing.is_none() {
            if let Some(b) = o.bounds() {
                let (p, q) = (self.to_view((b.0, b.1)), self.to_view((b.2, b.3)));
                let f = r(p.0, p.1, q.0 - p.0, q.1 - p.1);
                if o.sel.len() > 1 { ui.c.stroke(f, 0., 1., ac) }
                for (x, y) in [(f.x, f.y), (f.right(), f.y), (f.x, f.bottom()), (f.right(), f.bottom())] { let s = R::center(x, y, 7.5, 7.5); ui.c.rr(s, 1.5, Col::WHITE); ui.c.stroke(s, 1.5, 1.3, ac) }
                let s = format!("{} × {}", said((b.2 - b.0).round()), said((b.3 - b.1).round()));
                let l = R::center(f.cx(), f.bottom() + 16., measure(&s, F(11., MED)) + 14., 18.);
                ui.c.rr(l, 6., ac);
                ui.c.text(l, &s, F(11., MED), Col::WHITE, Al::C);
            }
        }
        for (up, v) in &self.guides { let p = self.to_view((*v, *v)); ui.c.rect(if *up { r(p.0 - 0.5, a.y, 1., a.h) } else { r(a.x, p.1 - 0.5, a.w, 1.) }, rgb(0xff3b6b)) }
        if let Some(Grab::Band(p, _)) = &self.grab { let (p, m) = (self.to_view(*p), ui.i.mouse); let q = r(p.0.min(m.0), p.1.min(m.1), (p.0 - m.0).abs(), (p.1 - m.1).abs()); ui.c.rect(q, ac.a(0.12)); ui.c.stroke(q, 0., 1., ac) }
        self.others(ui, a);
        self.caret(ui)
    }
    fn outline(&self, ui: &mut Ui, id: u64, c: Col, w: f32) {
        let o = &self.open[self.tab.unwrap()];
        let (Some(n), Some(t)) = (dz::find(o.nodes(), id), dz::way(o.nodes(), id)) else { return };
        let p = |x: f32, y: f32| { let mut q = tiny_skia::Point::from_xy(x, y); t.map_point(&mut q); self.to_view((q.x, q.y)) };
        if matches!(n.kind, Kind::Remark(_)) { return }
        if matches!(n.kind, Kind::Line(_)) { return ui.c.line(&[p(0., 0.), p(n.w, n.h)], w, c) }
        ui.c.line(&[p(0., 0.), p(n.w, 0.), p(n.w, n.h), p(0., n.h), p(0., 0.)], w, c)
    }

    // ------------------------------------------------------------ the pointer

    fn gestures(&mut self, ui: &mut Ui, a: R, cover: bool) {
        let t = self.tab.unwrap();
        let (m, i) = (ui.i.mouse, ui.i);
        let over = i.inside && a.has(m) && !cover;
        // the wheel moves the page, with Ctrl it comes closer
        if over && i.wheel != 0. {
            let o = &mut self.open[t];
            if i.ctrl { let k = (1.15f32).powf(i.wheel); let z = (o.zoom * k).clamp(0.02, 64.); let k = z / o.zoom; let c = (m.0 - a.cx(), m.1 - a.cy()); o.pan = (c.0 - (c.0 - o.pan.0) * k, c.1 - (c.1 - o.pan.1) * k); o.zoom = z } else if i.shift { o.pan.0 += i.wheel * 60. } else { o.pan.1 += i.wheel * 60. }
        }
        let id = hid("ds-canvas", 0);
        let hit = if over || ui.m.active == id { ui.click(id, a) } else { Default::default() };
        let p = self.to_page(m);
        let z = self.open[t].zoom;
        if hit.down && over { ui.m.focus = 0; self.press(ui, p, z, m); if self.typing.is_some() { ui.m.focus = hid("ds-type", 0) } }
        if hit.right && over {
            let got = dz::hit(self.open[t].nodes(), p, i.ctrl, 3. / z);
            if let Some(g) = got { if !self.open[t].sel.contains(&g) { self.open[t].sel = vec![g] } } else { self.open[t].sel.clear() }
            self.menu_here(ui)
        }
        if hit.dbl && over && self.tool == T::Move { self.deeper(ui, p, z) }
        if self.grab.is_none() || matches!(self.grab, Some(Grab::Layer(..))) { return }
        ui.m.animating = true;
        if i.down { self.pull(ui, p, m) } else { self.let_go(ui, p) }
    }
    fn press(&mut self, ui: &mut Ui, p: P, z: f32, m: P) {
        let t = self.tab.unwrap();
        let (shift, ctrl) = (ui.i.shift, ui.i.ctrl);
        if self.typing.is_some() { self.typing = None; let o = &mut self.open[t]; let gone: Vec<u64> = o.sel.iter().filter(|i| dz::find(o.nodes(), **i).and_then(|n| n.words()).is_some_and(|w| w.text.is_empty())).copied().collect(); for g in gone { dz::take(o.nodes_mut(), g); o.sel.retain(|s| *s != g) } o.settle() }
        self.color = None;
        match self.tool {
            T::Hand => self.grab = Some(Grab::Pan(m, self.open[t].pan)),
            T::Move | T::Scale => {
                // a point of the line that is open
                if let Some((s, k, w)) = self.point_near(p, 7. / z) { self.open[t].mark(); self.grab = Some(Grab::Point(s, k, w)); return }
                self.pen = None;
                // the handles of what is chosen
                if let Some(b) = self.open[t].bounds() {
                    let s = 7. / z;
                    let near = |x: f32, y: f32| (p.0 - x).abs() <= s && (p.1 - y).abs() <= s;
                    let mut e = 0u8;
                    for (x, y, v) in [(b.0, b.1, 5u8), (b.2, b.1, 6), (b.0, b.3, 9), (b.2, b.3, 10)] { if near(x, y) { e = v } }
                    if e == 0 && p.0 > b.0 - s && p.0 < b.2 + s && p.1 > b.1 - s && p.1 < b.3 + s && (b.2 - b.0).min(b.3 - b.1) * z > 16. {
                        let c = 4. / z;
                        if (p.0 - b.0).abs() < c { e = 1 } else if (p.0 - b.2).abs() < c { e = 2 } else if (p.1 - b.1).abs() < c { e = 4 } else if (p.1 - b.3).abs() < c { e = 8 }
                    }
                    let one = self.open[t].one().cloned();
                    if e == 0 && self.open[t].sel.len() == 1 {
                        // just outside a corner it turns
                        let far = 20. / z;
                        let out = p.0 < b.0 || p.0 > b.2 || p.1 < b.1 || p.1 > b.3;
                        if out && [(b.0, b.1), (b.2, b.1), (b.0, b.3), (b.2, b.3)].iter().any(|c| (p.0 - c.0).hypot(p.1 - c.1) < far) {
                            let c = ((b.0 + b.2) / 2., (b.1 + b.3) / 2.);
                            self.open[t].mark();
                            self.grab = Some(Grab::Turn(c, (p.1 - c.1).atan2(p.0 - c.0).to_degrees(), one.map_or(0., |n| n.turn)));
                            return
                        }
                    }
                    if e > 0 {
                        self.open[t].mark();
                        let was = self.open[t].nodes().clone();
                        self.grab = Some(Grab::Size(e, p, was, b));
                        return
                    }
                }
                let o = &mut self.open[t];
                match dz::hit(o.nodes(), p, ctrl, 3. / z) {
                    Some(h) => {
                        if shift { if o.sel.contains(&h) { o.sel.retain(|s| *s != h) } else { o.sel.push(h) } } else if !o.sel.contains(&h) && !o.sel.iter().any(|s| dz::find(o.nodes(), *s).is_some_and(|n| dz::find(&n.kids, h).is_some())) { o.sel = vec![h] }
                        // with Alt a twin comes along
                        self.grab = Some(Grab::Move(p, o.nodes().clone(), false));
                        if ui.i.alt { o.mark(); let mut now = vec![]; for s in o.sel.clone() { if let (Some(n), Some((up, k))) = (dz::find(o.nodes(), s).cloned(), dz::above(o.nodes(), s)) { let n = o.d.twin(&n); now.push(n.id); if let Some(l) = dz::list_mut(o.nodes_mut(), up) { l.insert(k + 1, n) } } } o.sel = now; self.grab = Some(Grab::Move(p, self.open[t].nodes().clone(), true)) }
                    }
                    None => { let old = if shift { o.sel.clone() } else { vec![] }; o.sel = old.clone(); self.grab = Some(Grab::Band(p, old)) }
                }
            }
            T::Pen => self.pen_down(p, z),
            T::Text | T::OnPath => {
                let o = &mut self.open[t];
                let h = dz::hit(o.nodes(), p, true, 3. / z);
                if self.tool == T::Text { if let Some(h) = h.filter(|h| dz::find(o.nodes(), *h).is_some_and(|n| n.words().is_some())) { o.mark(); o.sel = vec![h]; let n = dz::find(o.nodes(), h).unwrap().words().unwrap().text.chars().count(); self.typing = Some((h, n)); self.tool = T::Move; return } }
                let line = if self.tool == T::OnPath { h.filter(|h| dz::find(o.nodes(), *h).is_some_and(|n| n.outline().is_some())) } else { None };
                if self.tool == T::OnPath && line.is_none() { return self.say("Click a line or a shape for the words to follow") }
                o.mark();
                let id = o.d.id();
                let n = line.and_then(|l| dz::find(o.nodes(), l)).cloned();
                let (x, y, w, h) = match &n { Some(n) => (n.x, n.y, n.w, n.h), None => (p.0.round(), (p.1 - 15.).round(), 10., 30.) };
                o.nodes_mut().push(Node { id, x, y, w, h, kind: Kind::Text(Words { along: line, ..Default::default() }), fills: vec![Paint::solid([20, 20, 24, 255])], ..Default::default() });
                o.sel = vec![id];
                o.touch();
                self.typing = Some((id, 0));
                self.tool = T::Move
            }
            T::Remark => {
                let o = &mut self.open[t];
                o.mark();
                let id = o.d.id();
                o.nodes_mut().push(Node { id, x: p.0, y: p.1, w: 24. / z, h: 24. / z, kind: Kind::Remark(String::new()), ..Default::default() });
                o.sel = vec![id];
                o.touch();
                self.typing = Some((id, 0));
                self.tool = T::Move
            }
            T::Image | T::Helper => {}
            tool => {
                let o = &mut self.open[t];
                o.mark();
                let id = o.d.id();
                let mut n = Node { id, x: p.0.round(), y: p.1.round(), w: 0.01, h: 0.01, ..Default::default() };
                let ink = Stroke { width: 2., place: 1, cap: 1, join: 1, ..Default::default() };
                match tool {
                    T::Frame => { n.kind = Kind::Frame; n.clip = true; n.shut = false; n.fills = vec![Paint::solid([255; 4])] }
                    T::Section => { n.kind = Kind::Section; n.shut = false; n.round = [6.; 4]; n.fills = vec![Paint::solid([255, 255, 255, 40])]; n.strokes = vec![Stroke { paint: Paint::solid([255, 255, 255, 90]), ..Default::default() }] }
                    T::Slice => n.kind = Kind::Slice,
                    T::Line | T::Arrow => { n.kind = Kind::Line(tool == T::Arrow); n.strokes = vec![ink] }
                    T::Oval => n.kind = Kind::Oval,
                    T::Poly => n.kind = Kind::Poly(3),
                    T::Star => n.kind = Kind::Star(5, 0.45),
                    T::Note => { n.kind = Kind::Note(Words { size: 16., auto: false, ..Default::default() }); (n.w, n.h) = (180., 180.); n.round = [4.; 4]; n.fills = vec![Paint::solid([255, 229, 138, 255])]; n.fx = vec![Fx { on: true, e: Effect::make(1) }] }
                    T::Pencil => { n.kind = Kind::Path(vec![Sub { pts: vec![Pt { p: (0., 0.), ..Default::default() }], closed: false }]); (n.x, n.y) = p; n.strokes = vec![Stroke { width: 3., ..ink }] }
                    _ => {}
                }
                if matches!(tool, T::Oval | T::Poly | T::Star | T::Rect) { n.fills = vec![Paint::default()] }
                o.nodes_mut().push(n);
                o.sel = vec![id];
                o.touch();
                if tool == T::Note { self.typing = Some((id, 0)); self.tool = T::Move } else { self.grab = Some(if tool == T::Pencil { Grab::Hand(id) } else { Grab::Make(id, p) }) }
            }
        }
    }
    /// Which point of the open line is near, and whether it is the point or one of its handles.
    fn point_near(&self, p: P, far: f32) -> Option<(usize, usize, u8)> {
        let o = self.tab.and_then(|t| self.open.get(t))?;
        let n = dz::find(o.nodes(), self.pen?)?;
        let q = dz::way(o.nodes(), n.id)?.invert()?;
        let mut m = tiny_skia::Point::from_xy(p.0, p.1);
        q.map_point(&mut m);
        let Kind::Path(l) = &n.kind else { return None };
        let near = |x: P| (x.0 - m.x).hypot(x.1 - m.y) <= far;
        for (s, sub) in l.iter().enumerate() { for (i, t) in sub.pts.iter().enumerate() {
            if near(t.p) { return Some((s, i, 0)) }
            for (k, h) in [(1u8, t.a), (2, t.b)] { if h != (0., 0.) && near((t.p.0 + h.0, t.p.1 + h.1)) { return Some((s, i, k)) } }
        } }
        None
    }
    fn pen_down(&mut self, p: P, z: f32) {
        let t = self.tab.unwrap();
        if let Some((s, 0, 0)) = self.point_near(p, 8. / z) {
            // back at the beginning: it closes
            let o = &mut self.open[t];
            o.mark();
            let id = self.pen.unwrap();
            if let Some(Kind::Path(l)) = dz::find_mut(o.nodes_mut(), id).map(|n| &mut n.kind) { if l[s].pts.len() > 2 { l[s].closed = true } }
            if let Some(n) = dz::find_mut(o.nodes_mut(), id) { if n.fills.is_empty() { n.fills = vec![Paint::default()] } tidy(n) }
            o.touch();
            self.pen = None;
            self.tool = T::Move;
            return
        }
        let o = &mut self.open[t];
        o.mark();
        let id = match self.pen {
            Some(i) if dz::find(o.nodes(), i).is_some() => i,
            _ => {
                let id = o.d.id();
                o.nodes_mut().push(Node { id, x: p.0, y: p.1, w: 1., h: 1., kind: Kind::Path(vec![Sub::default()]), strokes: vec![Stroke { width: 2., place: 1, cap: 1, join: 1, ..Default::default() }], ..Default::default() });
                self.pen = Some(id);
                o.sel = vec![id];
                id
            }
        };
        let n = dz::find_mut(o.nodes_mut(), id).unwrap();
        let q = (p.0 - n.x, p.1 - n.y);
        let mut at = (0, 0);
        if let Kind::Path(l) = &mut n.kind { let s = l.len() - 1; l[s].pts.push(Pt { p: q, ..Default::default() }); at = (s, l[s].pts.len() - 1) }
        o.touch();
        // pulled right away it becomes a curve
        self.grab = Some(Grab::Point(at.0, at.1, 3))
    }
    fn deeper(&mut self, ui: &mut Ui, p: P, z: f32) {
        let t = self.tab.unwrap();
        let o = &mut self.open[t];
        let Some(h) = dz::hit(o.nodes(), p, true, 3. / z) else { return };
        o.sel = vec![h];
        self.grab = None;
        let n = dz::find(o.nodes(), h).unwrap();
        if let Some(w) = n.words() { let c = w.text.chars().count(); o.mark(); self.typing = Some((h, c)); ui.m.focus = hid("ds-type", 0) }
        else if let Kind::Remark(s) = &n.kind { let c = s.chars().count(); o.mark(); self.typing = Some((h, c)); ui.m.focus = hid("ds-type", 0) }
        else if matches!(n.kind, Kind::Path(_)) { self.pen = Some(h) }
    }
    fn pull(&mut self, ui: &mut Ui, p: P, m: P) {
        let t = self.tab.unwrap();
        let shift = ui.i.shift;
        let Some(mut g) = self.grab.take() else { return };
        self.guides.clear();
        match &mut g {
            Grab::Pan(from, pan) => self.open[t].pan = (pan.0 + m.0 - from.0, pan.1 + m.1 - from.1),
            Grab::Move(from, was, on) => {
                let (mut dx, mut dy) = (p.0 - from.0, p.1 - from.1);
                let z = self.open[t].zoom;
                if !*on { if (dx * z).hypot(dy * z) < 4. { self.grab = Some(g); return } self.open[t].mark(); *on = true }
                if shift { if dx.abs() > dy.abs() { dy = 0. } else { dx = 0. } }
                let sel = self.open[t].sel.clone();
                // edges and middles of its neighbors draw it near
                let b = sel.iter().filter_map(|i| Some(dz::around(&dz::way(was, *i)?, dz::find(was, *i)?.w, dz::find(was, *i)?.h))).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
                let up = sel.first().and_then(|s| dz::above(was, *s)).and_then(|a| a.0);
                if let (Some(b), false) = (b, ui.i.ctrl) {
                    let base = up.and_then(|u| dz::way(was, u)).unwrap_or_default();
                    let near: &[Node] = match up { Some(u) => &dz::find(was, u).unwrap().kids, None => was };
                    let mut lines: Vec<(f32, f32, f32, f32)> = near.iter().filter(|n| !sel.contains(&n.id) && !n.hidden).map(|n| dz::around(&base.pre_concat(n.way()), n.w, n.h)).collect();
                    if let Some(u) = up.and_then(|u| dz::find(was, u)) { lines.push(dz::around(&base, u.w, u.h)) }
                    for up in [true, false] {
                        let mine = if up { [b.0 + dx, (b.0 + b.2) / 2. + dx, b.2 + dx] } else { [b.1 + dy, (b.1 + b.3) / 2. + dy, b.3 + dy] };
                        let best = lines.iter().flat_map(|l| if up { [l.0, (l.0 + l.2) / 2., l.2] } else { [l.1, (l.1 + l.3) / 2., l.3] }).flat_map(|v| mine.iter().map(move |x| (v - x, v))).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
                        match best { Some((d, v)) if d.abs() < 6. / z => { if up { dx += d } else { dy += d } self.guides.push((up, v)) } _ => if up { dx = (b.0 + dx).round() - b.0 } else { dy = (b.1 + dy).round() - b.1 } }
                    }
                }
                *self.open[t].nodes_mut() = was.clone();
                for id in sel.iter().filter(|s| !sel.iter().any(|o| o != *s && dz::find(was, *o).is_some_and(|n| dz::find(&n.kids, **s).is_some()))) {
                    let base = dz::above(was, *id).and_then(|a| a.0).and_then(|u| dz::way(was, u)).unwrap_or_default().invert().unwrap_or_default();
                    if let Some(n) = dz::find_mut(self.open[t].nodes_mut(), *id) { n.x += dx * base.sx + dy * base.kx; n.y += dx * base.ky + dy * base.sy }
                }
                self.open[t].touch()
            }
            Grab::Size(e, from, was, b) => {
                let (dx, dy) = (p.0 - from.0, p.1 - from.1);
                let mut n = *b;
                if *e & 1 != 0 { n.0 = (b.0 + dx).round() } if *e & 2 != 0 { n.2 = (b.2 + dx).round() } if *e & 4 != 0 { n.1 = (b.1 + dy).round() } if *e & 8 != 0 { n.3 = (b.3 + dy).round() }
                if ui.i.alt { if *e & 3 != 0 { let d = if *e & 1 != 0 { b.0 - n.0 } else { n.2 - b.2 }; (n.0, n.2) = (b.0 - d, b.2 + d) } if *e & 12 != 0 { let d = if *e & 4 != 0 { b.1 - n.1 } else { n.3 - b.3 }; (n.1, n.3) = (b.1 - d, b.3 + d) } }
                let (ow, oh) = ((b.2 - b.0).max(0.1), (b.3 - b.1).max(0.1));
                let all = self.tool == T::Scale;
                let (mut kx, mut ky) = (((n.2 - n.0).max(1.)) / ow, ((n.3 - n.1).max(1.)) / oh);
                if shift || all { let k = if *e & 3 == 0 { ky } else if *e & 12 == 0 { kx } else { kx.max(ky) }; (kx, ky) = (k, k) }
                // the side across stays where it is
                let (ax, ay) = (if ui.i.alt { (b.0 + b.2) / 2. } else if *e & 1 != 0 { b.2 } else { b.0 }, if ui.i.alt { (b.1 + b.3) / 2. } else if *e & 4 != 0 { b.3 } else { b.1 });
                *self.open[t].nodes_mut() = was.clone();
                for id in self.open[t].sel.clone() {
                    let base = dz::above(was, id).and_then(|a| a.0).and_then(|u| dz::way(was, u)).unwrap_or_default().invert().unwrap_or_default();
                    let mut a = tiny_skia::Point::from_xy(ax, ay);
                    base.map_point(&mut a);
                    if let Some(n) = dz::find_mut(self.open[t].nodes_mut(), id) {
                        let (cx, cy) = (n.x + n.w / 2., n.y + n.h / 2.);
                        let turned = (n.turn / 90.).round().rem_euclid(2.) == 1.;
                        let (w, h) = if turned { (n.w * ky, n.h * kx) } else { (n.w * kx, n.h * ky) };
                        dz::stretch(n, w, h, all);
                        let c = (a.x + (cx - a.x) * kx, a.y + (cy - a.y) * ky);
                        (n.x, n.y) = (c.0 - w / 2., c.1 - h / 2.)
                    }
                }
                self.open[t].settle()
            }
            Grab::Turn(c, from, was) => {
                let mut a = *was + (p.1 - c.1).atan2(p.0 - c.0).to_degrees() - *from;
                if shift { a = (a / 15.).round() * 15. }
                a = (a + 180.).rem_euclid(360.) - 180.;
                let id = self.open[t].sel[0];
                if let Some(n) = dz::find_mut(self.open[t].nodes_mut(), id) { n.turn = whole(a) }
                self.open[t].touch()
            }
            Grab::Band(from, old) => {
                let b = (from.0.min(p.0), from.1.min(p.1), from.0.max(p.0), from.1.max(p.1));
                let o = &mut self.open[t];
                let mut s = old.clone();
                for n in o.nodes().iter().filter(|n| !n.hidden && !n.locked) {
                    let a = dz::around(&n.way(), n.w, n.h);
                    let hit = a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1;
                    let whole = a.0 >= b.0 && a.2 <= b.2 && a.1 >= b.1 && a.3 <= b.3;
                    if n.kind == Kind::Frame && !whole && hit { for k in &n.kids { let a = dz::around(&n.way().pre_concat(k.way()), k.w, k.h); if a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1 && !s.contains(&k.id) { s.push(k.id) } } } else if hit && !s.contains(&n.id) { s.push(n.id) }
                }
                o.sel = s
            }
            Grab::Make(id, from) => {
                let (mut dx, mut dy) = (p.0 - from.0, p.1 - from.1);
                let o = &mut self.open[t];
                if let Some(n) = dz::find_mut(o.nodes_mut(), *id) {
                    if matches!(n.kind, Kind::Line(_)) {
                        if shift { let a = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4; let l = dx.hypot(dy); (dx, dy) = (l * a.cos(), l * a.sin()) }
                        (n.w, n.h) = (dx, dy)
                    } else {
                        if shift { let s = dx.abs().max(dy.abs()); (dx, dy) = (s * dx.signum(), s * dy.signum()) }
                        (n.x, n.y, n.w, n.h) = (from.0.round().min((from.0 + dx).round()), from.1.round().min((from.1 + dy).round()), dx.abs().round().max(0.01), dy.abs().round().max(0.01))
                    }
                }
                o.touch()
            }
            Grab::Hand(id) => {
                let o = &mut self.open[t];
                let z = o.zoom;
                if let Some(n) = dz::find_mut(o.nodes_mut(), *id) { let q = (p.0 - n.x, p.1 - n.y); if let Kind::Path(l) = &mut n.kind { if l[0].pts.last().is_none_or(|a| (a.p.0 - q.0).hypot(a.p.1 - q.1) * z > 2.5) { l[0].pts.push(Pt { p: q, ..Default::default() }) } } }
                o.touch()
            }
            Grab::Point(s, i, k) => {
                let (s, i, k) = (*s, *i, *k);
                let id = self.pen.unwrap_or(0);
                let o = &mut self.open[t];
                let q = dz::way(o.nodes(), id).and_then(|w| w.invert()).unwrap_or_default();
                let mut m = tiny_skia::Point::from_xy(p.0, p.1);
                q.map_point(&mut m);
                let alt = ui.i.alt;
                if let Some(Kind::Path(l)) = dz::find_mut(o.nodes_mut(), id).map(|n| &mut n.kind) { if let Some(t) = l.get_mut(s).and_then(|s| s.pts.get_mut(i)) {
                    let d = (m.x - t.p.0, m.y - t.p.1);
                    match k { 0 => t.p = (m.x, m.y), 1 => { t.a = d; if !alt { t.b = (-d.0, -d.1) } } _ => if k == 2 || d.0.hypot(d.1) * o_zoom(self.view.as_ref()) > 3. { t.b = d; if !alt { t.a = (-d.0, -d.1) } } }
                } }
                self.open[t].touch()
            }
            Grab::Layer(..) => {}
        }
        self.grab = Some(g)
    }
    fn let_go(&mut self, ui: &mut Ui, p: P) {
        let t = self.tab.unwrap();
        self.guides.clear();
        let Some(g) = self.grab.take() else { return };
        let z = self.open[t].zoom;
        match g {
            Grab::Make(id, from) => {
                let o = &mut self.open[t];
                if (p.0 - from.0).hypot(p.1 - from.1) * z < 4. {
                    // a click makes one of the usual size
                    if let Some(n) = dz::find_mut(o.nodes_mut(), id) { (n.w, n.h) = match n.kind { Kind::Frame => (390., 844.), Kind::Line(_) => (120., 0.), Kind::Section => (600., 400.), _ => (100., 100.) } }
                }
                // into the frame it was drawn in
                let (n, up) = (dz::find(o.nodes(), id).cloned(), o.nodes().iter().rev().find(|f| f.id != id && matches!(f.kind, Kind::Frame | Kind::Section) && from.0 >= f.x && from.1 >= f.y && from.0 <= f.x + f.w && from.1 <= f.y + f.h).map(|f| (f.id, f.x, f.y)));
                if let (Some(mut n), Some(u)) = (n, up) { if n.kind != Kind::Frame || n.w < 380. { dz::take(o.nodes_mut(), id); n.x -= u.1; n.y -= u.2; if let Some(f) = dz::find_mut(o.nodes_mut(), u.0) { f.kids.push(n) } } }
                o.settle();
                if !ui.i.shift || self.tool != T::Rect { self.tool = T::Move }
            }
            Grab::Hand(id) => { let o = &mut self.open[t]; if let Some(n) = dz::find_mut(o.nodes_mut(), id) { smooth(n, 1.6 / z); tidy(n) } o.sel = vec![]; o.settle() }
            Grab::Point(..) if self.tool == T::Move => { let id = self.pen.unwrap_or(0); let o = &mut self.open[t]; if let Some(n) = dz::find_mut(o.nodes_mut(), id) { tidy(n) } o.settle() }
            Grab::Move(_, _, true) => {
                // dropped on a frame it goes into it, dropped beside it, it comes out
                let o = &mut self.open[t];
                for id in o.sel.clone() {
                    let Some((up, _)) = dz::above(o.nodes(), id) else { continue };
                    if up.is_some_and(|u| dz::find(o.nodes(), u).is_some_and(|n| !matches!(n.kind, Kind::Frame | Kind::Section) || n.flow.is_some())) { continue }
                    let old = dz::way(o.nodes(), id).unwrap_or_default();
                    let n = dz::find(o.nodes(), id).unwrap();
                    if matches!(n.kind, Kind::Section) { continue }
                    let c = around_mid(&old, n.w, n.h);
                    let to = o.nodes().iter().rev().find(|f| f.id != id && !f.locked && matches!(f.kind, Kind::Frame | Kind::Section) && c.0 > f.x && c.1 > f.y && c.0 < f.x + f.w && c.1 < f.y + f.h && f.w * f.h > n.w * n.h).map(|f| f.id);
                    if to == up { continue }
                    let base = to.and_then(|u| dz::way(o.nodes(), u)).unwrap_or_default().invert().unwrap_or_default();
                    if let Some(mut n) = dz::take(o.nodes_mut(), id) { let c = around_mid(&base.pre_concat(old), n.w, n.h); (n.x, n.y) = (c.0 - n.w / 2., c.1 - n.h / 2.); if let Some(l) = dz::list_mut(o.nodes_mut(), to) { l.push(n) } }
                }
                o.settle()
            }
            _ => self.open[t].touch(),
        }
    }

    // ------------------------------------------------------------ the keys

    fn caret(&mut self, ui: &mut Ui) {
        let Some((id, at)) = self.typing else { return };
        let o = &self.open[self.tab.unwrap()];
        let Some(n) = dz::find(o.nodes(), id) else { self.typing = None; return };
        ui.m.blink = true;
        let Some(w) = n.words() else { return };
        if w.along.is_some() || crate::clock::millis() / 530 % 2 == 1 && at > 0 { return }
        let pad = if matches!(n.kind, Kind::Note(_)) { 14. } else { 0. };
        // lines break as they are drawn; the caret stands behind as many letters as came before it
        let f = F(w.size, w.weight);
        let room = if w.auto && pad == 0. { f32::MAX } else { n.w - 2. * pad };
        let (mut line, mut x, mut seen) = (0usize, 0f32, 0usize);
        'all: for (k, l) in w.text.split('\n').enumerate() {
            let parts = if l.is_empty() || room > 1e6 { vec![l.to_string()] } else { wrap(l, f, room.max(1.), 400) };
            if k > 0 { seen += 1; line += 1 }
            for (j, s) in parts.iter().enumerate() {
                if j > 0 { line += 1 }
                let c = s.chars().count();
                if at <= seen + c || j + 1 == parts.len() && at <= seen + c + 1 && k + 1 == w.text.split('\n').count() { x = measure(&s.chars().take(at.saturating_sub(seen)).collect::<String>(), f); let m = measure(s, f); x += match w.align { 1 => (n.w - 2. * pad - m) / 2., 2 => n.w - 2. * pad - m, _ => 0. }; break 'all }
                seen += c;
                // the space a line broke at isn't on either of them
                if j + 1 < parts.len() && l.chars().nth(seen - (w.text.split('\n').take(k).map(|s| s.chars().count() + 1).sum::<usize>())) == Some(' ') { seen += 1 }
            }
        }
        let t = dz::way(o.nodes(), id).unwrap_or_default();
        let p = |x: f32, y: f32| { let mut q = tiny_skia::Point::from_xy(x, y); t.map_point(&mut q); self.to_view((q.x, q.y)) };
        let y = pad + line as f32 * w.size * w.line;
        ui.c.line(&[p(pad + x, y + w.size * 0.08), p(pad + x, y + w.size * w.line - w.size * 0.08)], 1.8, ui.cx.th.accent)
    }
    fn typed(&mut self, ui: &mut Ui) {
        let Some((id, mut at)) = self.typing else { return };
        let Some(o) = self.cur() else { return };
        let Some(n) = dz::find_mut(o.nodes_mut(), id) else { self.typing = None; return };
        let mut c: Vec<char> = match &n.kind { Kind::Remark(s) => s.chars().collect(), _ => n.words().map_or(vec![], |w| w.text.chars().collect()) };
        let was = c.clone();
        at = at.min(c.len());
        let start = |c: &[char], at: usize| c[..at].iter().rposition(|x| *x == '\n').map_or(0, |i| i + 1);
        let stop = |c: &[char], at: usize| c[at..].iter().position(|x| *x == '\n').map_or(c.len(), |i| at + i);
        let mut end = false;
        for k in ui.i.keys.clone() {
            match k {
                Key::Esc => end = true,
                Key::Enter => { c.insert(at, '\n'); at += 1 }
                Key::Back => if at > 0 { at -= 1; c.remove(at); },
                Key::Del => if at < c.len() { c.remove(at); },
                Key::Left => at = at.saturating_sub(1),
                Key::Right => at = (at + 1).min(c.len()),
                Key::Home => at = start(&c, at),
                Key::End => at = stop(&c, at),
                Key::Up => { let s = start(&c, at); if s > 0 { let p = start(&c, s - 1); at = (p + at - s).min(s - 1) } }
                Key::Down => { let (s, e) = (start(&c, at), stop(&c, at)); if e < c.len() { at = (e + 1 + at - s).min(stop(&c, e + 1)) } }
                Key::Cmd('a') => at = c.len(),
                Key::Cmd('v') => if let Some(t) = crate::plat::clip_text() { for x in t.chars().filter(|x| *x == '\n' || !x.is_control()) { c.insert(at, x); at += 1 } },
                _ => {}
            }
        }
        for x in ui.i.text.chars().filter(|x| !x.is_control()) { c.insert(at, x); at += 1 }
        if c != was { let s: String = c.into_iter().collect(); if let Kind::Remark(r) = &mut n.kind { *r = s } else if let Some(w) = n.words_mut() { w.text = s } o.settle() }
        self.typing = if end { None } else { Some((id, at)) };
        if end { ui.m.focus = 0 }
    }
    fn keys(&mut self, ui: &mut Ui) {
        if self.typing.is_some() { return self.typed(ui) }
        if ui.m.focus != 0 || !ui.i.focused || self.color.is_some() { return }
        let (shift, alt) = (ui.i.shift, ui.i.alt);
        let a = self.area;
        for k in ui.i.keys.clone() {
            match k {
                Key::Cmd('z') => if let Some(o) = self.cur() { o.back(shift) },
                Key::Cmd('y') => if let Some(o) = self.cur() { o.back(true) },
                Key::Cmd('c') => self.copy(),
                Key::Cmd('x') => { self.copy(); self.drop_all() }
                Key::Cmd('v') => {
                    // words from elsewhere become a text
                    if self.clip.is_empty() { if let Some(s) = crate::plat::clip_text().filter(|s| !s.trim().is_empty()) { if let Some(o) = self.cur() { o.mark(); let id = o.d.id(); let at = (-o.pan.0 / o.zoom, -o.pan.1 / o.zoom); o.nodes_mut().push(Node { id, x: at.0.round(), y: at.1.round(), kind: Kind::Text(Words { text: s.chars().take(5000).collect(), ..Default::default() }), fills: vec![Paint::solid([20, 20, 24, 255])], ..Default::default() }); o.sel = vec![id]; o.settle() } } } else { self.paste(20.) }
                }
                Key::Cmd('d') => { self.copy(); self.paste(20.) }
                Key::Cmd('g') => if shift { self.apart() } else if alt { self.hold(Kind::Frame, "Frame") } else { self.hold(Kind::Group, "Group") },
                Key::Cmd('a') => if let Some(o) = self.cur() { o.sel = o.nodes().iter().filter(|n| !n.locked && !n.hidden).map(|n| n.id).collect() },
                Key::Cmd('s') => { let t = self.tab.unwrap(); self.open[t].changed = true; self.keep(t); if !self.open[t].changed { self.say("Saved in Documents, Simple Design") } }
                Key::Cmd('e') if shift => self.export(),
                Key::Cmd('j') => self.pick(T::Helper),
                Key::Cmd('k') if shift => self.pick_ui(ui, T::Image),
                Key::Cmd('0') => if let Some(o) = self.cur() { let k = 1. / o.zoom; o.zoom = 1.; o.pan = (o.pan.0 * k, o.pan.1 * k) },
                Key::Cmd('1') => if let Some(o) = self.cur() { o.fit(r(0., 0., a.w - LW - RW, a.h - 70.), None) },
                Key::Cmd('2') => if let Some(o) = self.cur() { let b = o.bounds(); o.fit(r(0., 0., a.w - LW - RW, a.h - 70.), b) },
                Key::Cmd('=') | Key::Cmd('+') | Key::Cmd('-') => if let Some(o) = self.cur() { let k = if k == Key::Cmd('-') { 0.8 } else { 1.25 }; o.zoom = (o.zoom * k).clamp(0.02, 64.); o.pan = (o.pan.0 * k, o.pan.1 * k) },
                Key::Cmd('\\') => { self.left = !self.left; self.right = self.left }
                Key::Back | Key::Del => self.drop_all(),
                Key::Up | Key::Down | Key::Left | Key::Right => { let s = if shift { 10. } else { 1. }; let d = match k { Key::Up => (0., -s), Key::Down => (0., s), Key::Left => (-s, 0.), _ => (s, 0.) }; self.all(|n| { n.x += d.0; n.y += d.1 }) }
                Key::Enter => { if let Some(id) = self.pen.take() { let o = self.cur().unwrap(); if let Some(n) = dz::find_mut(o.nodes_mut(), id) { tidy(n) } o.settle(); self.tool = T::Move } else if let Some(o) = self.cur() { if let Some(n) = o.one() { if let Some(w) = n.words() { let c = (n.id, w.text.chars().count()); o.mark(); self.typing = Some(c); ui.m.focus = hid("ds-type", 0) } else if matches!(n.kind, Kind::Path(_)) { self.pen = Some(n.id) } } } }
                Key::Esc => if self.pen.take().is_none() { if self.tool != T::Move { self.tool = T::Move } else if let Some(o) = self.cur() { o.sel.clear() } } else { self.tool = T::Move },
                _ => {}
            }
        }
        for c in ui.i.text.chars() {
            let t = match (c, shift) {
                ('v', _) => T::Move, ('h', _) => T::Hand, ('k', _) => T::Scale, ('f', _) => T::Frame, ('S', _) => T::Section, ('s', _) => T::Note, ('r', _) => T::Rect, ('l', _) => T::Line, ('L', _) => T::Arrow, ('o', _) => T::Oval, ('p', _) => T::Pen, ('P', _) => T::Pencil, ('t', _) => T::Text, ('c', _) => T::Remark,
                (']', _) => { self.stack(true, true); continue }
                ('[', _) => { self.stack(false, true); continue }
                (d, _) if d.is_ascii_digit() => { let v = d.to_digit(10).unwrap() as f32 / 10.; let v = if v == 0. { 1. } else { v }; self.all(|n| n.see = v); continue }
                _ => continue,
            };
            self.pick(t)
        }
    }

    // ------------------------------------------------------------ playing it

    fn playing(&mut self, ui: &mut Ui, a: R) {
        let t = self.tab.unwrap();
        let Some((now, mut k, to)) = self.play else { return };
        ui.c.rect(a, rgb(0x0c0c0e));
        let show = |me: &Design, ui: &mut Ui, id: u64, v: f32| -> Option<R> {
            let o = &me.open[t];
            let n = dz::find(o.nodes(), id)?;
            let z = ((a.w - 40.) / n.w).min((a.h - 60.) / n.h).min(1.5);
            let q = R::center(a.cx(), a.cy(), n.w * z, n.h * z);
            let p = dz::export(&o.d, o.page, Some(id), z * ui.c.s)?;
            ui.c.push(a, v);
            ui.c.image_rr(&Arc::new(p), q, n.round[0].max(if n.w < 500. { 34. } else { 10. }) * z, 1.);
            ui.c.pop();
            Some(q)
        };
        let q = show(self, ui, now, 1.);
        if let Some(to) = to { k = (k + ui.dt / 0.26).min(1.); show(self, ui, to, ease_out(k)); ui.m.animating = true; self.play = Some(if k >= 1. { (to, 1., None) } else { (now, k, Some(to)) }) }
        let (m, i) = (ui.i.mouse, ui.i);
        if let (Some(q), None) = (q, to) {
            let o = &self.open[t];
            let n = dz::find(o.nodes(), now).unwrap();
            let p = ((m.0 - q.x) / (q.w / n.w), (m.1 - q.y) / (q.h / n.h));
            fn lead(l: &[Node], p: P) -> Option<u64> { for n in l.iter().rev().filter(|n| !n.hidden) { let Some(t) = n.way().invert() else { continue }; let mut q = tiny_skia::Point::from_xy(p.0, p.1); t.map_point(&mut q); let on = q.x >= 0. && q.y >= 0. && q.x <= n.w && q.y <= n.h; if let Some(k) = lead(&n.kids, (q.x, q.y)) { return Some(k) } if on && n.link.is_some() { return n.link } } None }
            let go = lead(&n.kids, p).filter(|g| dz::find(o.nodes(), *g).is_some());
            if i.pressed && a.has(m) { if let Some(g) = go { self.play = Some((now, 0., Some(g))); ui.m.animating = true } }
        }
        let x = R::center(a.right() - 30., a.y + 28., 34., 34.);
        let o = ui.click(hid("ds-stop-play", 0), x);
        ui.c.circle(x.cx(), x.cy(), 17., Col::WHITE.a(if o.hover { 0.26 } else { 0.15 }));
        ui.c.sym_w("x", x.cx(), x.cy(), 16., Col::WHITE, 2.4);
        if o.clicked || ui.key(Key::Esc) { self.play = None; self.view = None }
    }
}
fn o_zoom(v: Option<&((u64, usize, i32, i32, i32, u32, u32), Arc<Pixmap>)>) -> f32 { v.map_or(1., |v| v.0 .2 as f32 / 10000.) }
fn dashed(ui: &mut Ui, q: R, c: Col) {
    let n = |l: f32| (l / 8.).ceil().min(400.) as i32;
    for i in 0..n(q.w) { let x = q.x + i as f32 * 8.; let w = 5f32.min(q.right() - x); if w > 0. { ui.c.rect(r(x, q.y, w, 1.), c); ui.c.rect(r(x, q.bottom(), w, 1.), c) } }
    for i in 0..n(q.h) { let y = q.y + i as f32 * 8.; let h = 5f32.min(q.bottom() - y); if h > 0. { ui.c.rect(r(q.x, y, 1., h), c); ui.c.rect(r(q.right(), y, 1., h), c) } }
}
/// Makes the box of a line fit its points again, without moving them.
fn tidy(n: &mut Node) {
    let Some(b) = n.outline().map(|o| o.bounds()) else { return };
    let (x, y) = (b.left(), b.top());
    if let Kind::Path(l) = &mut n.kind { for p in l.iter_mut().flat_map(|s| &mut s.pts) { p.p.0 -= x; p.p.1 -= y } }
    n.x += x;
    n.y += y;
    (n.w, n.h) = (b.width().max(1.), b.height().max(1.))
}
/// Turns a shaky line of many points into a calm one with few.
fn smooth(n: &mut Node, far: f32) {
    let Kind::Path(l) = &mut n.kind else { return };
    for s in l {
        let p: Vec<P> = s.pts.iter().map(|p| p.p).collect();
        if p.len() < 3 { continue }
        fn thin(p: &[P], far: f32, keep: &mut Vec<P>) {
            let (a, z) = (p[0], p[p.len() - 1]);
            let l = (z.0 - a.0).hypot(z.1 - a.1).max(1e-4);
            let d = |q: P| ((z.0 - a.0) * (a.1 - q.1) - (a.0 - q.0) * (z.1 - a.1)).abs() / l;
            let best = (1..p.len() - 1).max_by(|x, y| d(p[*x]).total_cmp(&d(p[*y])));
            match best { Some(i) if d(p[i]) > far => { thin(&p[..=i], far, keep); thin(&p[i..], far, keep) } _ => keep.push(z) }
        }
        let mut k = vec![p[0]];
        thin(&p, far, &mut k);
        let c = k.len();
        s.pts = (0..c).map(|i| {
            let (a, b) = (k[i.saturating_sub(1)], k[(i + 1).min(c - 1)]);
            let d = (b.0 - a.0, b.1 - a.1);
            let l = d.0.hypot(d.1).max(1e-4);
            let len = |q: P| (q.0 - k[i].0).hypot(q.1 - k[i].1) / 3.;
            let h = |v: f32| (d.0 / l * v, d.1 / l * v);
            Pt { p: k[i], a: if i > 0 { let v = h(-len(a)); v } else { (0., 0.) }, b: if i + 1 < c { h(len(b)) } else { (0., 0.) } }
        }).collect()
    }
}
