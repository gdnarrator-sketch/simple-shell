// The parts around the canvas: tabs, pages and layers, properties, and the tools along the bottom.
const TABS_H: f32 = 52.;
const LW: f32 = 236.;
const RW: f32 = 244.;
impl Design {
    fn window(&mut self, ui: &mut Ui, k: &Kit) {
        for i in 0..self.open.len() { if self.open[i].changed && self.grab.is_none() && self.open[i].kept.elapsed().as_secs() > 45 { self.open[i].kept = std::time::Instant::now(); self.keep(i) } }
        self.sync(ui);
        self.tabs(ui, k);
        let a = r(k.q.x, k.q.y + TABS_H, k.q.w, k.q.h - TABS_H);
        self.area = a;
        match self.tab { Some(t) if t < self.open.len() => self.studio(ui, a), _ => { self.tab = None; self.shelf_page(ui, a) } }
        if self.note.1 > 0. {
            self.note.1 -= ui.dt;
            ui.m.animating = true;
            let f = F(12.5, MED);
            let v = (self.note.1 / 0.2).clamp(0., 1.);
            let t = R::center(a.cx(), a.y + 34., measure(&self.note.0, f) + 28., 30.);
            ui.c.rr(t, 15., Col::BLACK.a(0.74 * v));
            ui.c.text(t, &self.note.0, f, Col::WHITE.a(v), Al::C);
        }
    }
    fn tabs(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let (y, q) = (k.q.y, k.q);
        ui.c.rect(r(q.x, y, q.w, TABS_H), if th.dark { rgb(0x232326) } else { rgb(0xeef0f1) });
        let mut x = q.x + k.left.max(12.);
        let h = R::center(x + 17., y + TABS_H / 2., 32., 28.);
        let o = ui.click(hid("ds-home", 0), h);
        if self.tab.is_none() || o.hover { ui.c.rr(h, 14., th.text.a(0.09)) }
        ui.c.sym_w("house", h.cx(), h.cy(), 16., th.text.a(0.8), 1.9);
        if o.clicked { for i in 0..self.open.len() { self.keep(i) } self.tab = None; self.shelf = None }
        x = h.right() + 6.;
        let w = ((q.right() - k.right.max(20.) - x - 40.) / self.open.len().max(1) as f32).clamp(70., 176.);
        let mut gone = None;
        for i in 0..self.open.len() {
            let t = r(x, y + 10., w - 4., TABS_H - 20.);
            let o = ui.click(hid("ds-tab", i), t);
            let on = self.tab == Some(i);
            if on { crate::views::window::capsule(ui, t) } else if o.hover { ui.c.rr(t, 15., th.text.a(0.06)) }
            ui.c.sym_w("pen-tool", t.x + 16., t.cy(), 14., if on { th.accent } else { th.text2 }, 1.9);
            let close = R::center(t.right() - 14., t.cy(), 18., 18.);
            ui.c.text(r(t.x + 28., t.y, t.w - 52., t.h), &self.open[i].name, F(12.5, MED), if on { th.text } else { th.text2 }, Al::L);
            if on || o.hover {
                let c = ui.i.inside && close.has(ui.i.mouse);
                if c { ui.c.circle(close.cx(), close.cy(), 8.5, th.text.a(0.12)) }
                ui.c.sym_w("x", close.cx(), close.cy(), 11.5, th.text2, 2.4);
                if o.clicked && c { gone = Some(i); break }
            }
            if o.middle { gone = Some(i); break }
            if o.clicked { self.tab = Some(i); self.view = None; self.color = None }
            x += w
        }
        if let Some(i) = gone { self.keep(i); self.open.remove(i); self.tab = if self.open.is_empty() { None } else { Some(self.tab.unwrap_or(0).min(self.open.len() - 1)) }; self.view = None; (self.typing, self.color, self.grab) = (None, None, None) }
        let p = R::center(x + 16., y + TABS_H / 2., 28., 28.);
        let o = ui.click(hid("ds-new", 0), p);
        if o.hover { ui.c.circle(p.cx(), p.cy(), 14., th.text.a(0.09)) }
        ui.c.sym_w("plus", p.cx(), p.cy(), 15., th.text2, 2.2);
        if o.clicked { self.start(Doc::new(), "Untitled", None) }
        ui.c.rect(r(q.x, y + TABS_H - 0.7, q.w, 0.7), th.sep)
    }
    /// The designs that are there, and new ones.
    fn shelf_page(&mut self, ui: &mut Ui, a: R) {
        let th = ui.cx.th.clone();
        if self.shelf.is_none() {
            let mut l: Vec<(PathBuf, std::time::SystemTime)> = home().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == dz::ENDING)).filter_map(|p| { let t = p.metadata().ok()?.modified().ok()?; Some((p, t)) }).collect();
            l.sort_by_key(|p| std::cmp::Reverse(p.1));
            self.shelf = Some(l.into_iter().take(60).map(|(p, _)| { let s = Doc::look(&p).map(Arc::new); let n = p.file_stem().unwrap_or_default().to_string_lossy().into_owned(); (p, n, s) }).collect())
        }
        ui.c.text(r(a.x + 34., a.y + 24., 500., 32.), "Simple Design", F(26., BOLD), th.text, Al::L);
        ui.c.text(r(a.x + 34., a.y + 56., 600., 20.), "Shapes, drawings, words and pictures, and glass that bends the light.", F(13., REG), th.text2, Al::L);
        let l = self.shelf.clone().unwrap();
        let cols = ((a.w - 56.) / 226.).floor().max(1.) as usize;
        let w = (a.w - 68. - (cols - 1) as f32 * 18.) / cols as f32;
        let h = w * 0.625 + 34.;
        let v = r(a.x, a.y + 92., a.w, a.h - 92.);
        let id = hid("ds-shelf", 0);
        let off = ui.scroll_begin(id, v, (l.len() + 1).div_ceil(cols) as f32 * (h + 14.) + 20.);
        for i in 0..=l.len() {
            let c = r(a.x + 34. + (i % cols) as f32 * (w + 18.), v.y - off + (i / cols) as f32 * (h + 14.), w, h);
            if c.bottom() < v.y || c.y > v.bottom() { continue }
            let p = r(c.x, c.y, w, h - 34.);
            let o = ui.click(hid("ds-card", i), c);
            if i == 0 {
                ui.c.rr(p, 14., th.accent.a(if o.hover { 0.18 } else { 0.11 }));
                ui.c.sym_w("plus", p.cx(), p.cy(), 34., th.accent, 2.);
                ui.c.text(r(c.x, p.bottom() + 6., w, 20.), "New design", F(13., SEMI), th.text, Al::L);
                if o.clicked { self.start(Doc::new(), "Untitled", None) }
                continue
            }
            let (path, name, pic) = &l[i - 1];
            ui.c.shadow(p, 14., 8., 2., Col::BLACK.a(if o.hover { 0.22 } else { 0.10 }));
            ui.c.rr(p, 14., rgb(0x646464));
            if let Some(m) = pic { ui.c.cover(m, p, 14.) }
            ui.c.text(r(c.x, p.bottom() + 6., w, 20.), &fit(name, F(13., SEMI), w, false), F(13., SEMI), th.text, Al::L);
            if o.clicked { let p = path.clone(); self.load(&p) }
            if o.right { here(ui, vec![Item::new("Show in Finder", Cmd::Finder(path.parent().unwrap_or(path).to_string_lossy().into())), Item::sep(), Item::new("Move to Trash", Cmd::TrashFiles(vec![path.to_string_lossy().into()]))]) }
        }
        ui.scroll_end(id, v, (l.len() + 1).div_ceil(cols) as f32 * (h + 14.) + 20.);
        let j = r(a.right() - 470., a.y + 32., 308., 30.);
        ui.c.rr(j, 15., th.text.a(0.06));
        let (mut c, id2) = (self.code.clone(), hid("ds-code", 0));
        let (_, enter) = ui.field(id2, r(j.x + 8., j.y, j.w - 76., j.h), &mut c, "Code of a shared design", F(12.6, REG), true);
        self.code = c;
        let ok = crate::room::is_code(&self.code);
        if ui.button(hid("ds-join", 0), r(j.right() - 62., j.y + 3., 58., 24.), "Join", ok) || enter { if ok { let c = std::mem::take(&mut self.code); self.join(&c) } else if !self.code.trim().is_empty() { self.say("That isn't a code of a design") } }
        let b = r(a.right() - 150., a.y + 32., 116., 30.);
        if ui.button(hid("ds-open", 0), b, "Open…", false) { ui.cx.send(Cmd::App("suite-pick".into(), format!("design\nDesigns and pictures\n*.{};*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.heic", dz::ENDING))) }
    }
    /// A piece of glass over the canvas.
    fn pane(&self, ui: &mut Ui, q: R, rad: f32) {
        let th = ui.cx.th.clone();
        ui.c.shadow(q, rad, 18., 5., Col::BLACK.a(if th.dark { 0.38 } else { 0.18 }));
        let Some((_, p)) = self.view.as_ref().filter(|_| th.liquid && !ui.cx.cfg.lite) else { ui.c.rr(q, rad, th.pane); return ui.c.stroke(q, rad, 0.7, th.sep) };
        // the measured glass, a little more solid than in menus: there is small writing on it, and anything can lie under it
        let g = if th.glass_menu.side > 2.5 { Lens2 { tint: if th.dark { Col(32, 32, 34, 165) } else { Col(252, 252, 253, 175) }, ..th.glass_menu } } else { Lens2 { tint: if th.dark { Col(30, 30, 33, 172) } else { Col(250, 251, 253, 178) }, lens: 0.75, rim: 0.8, sat: 1.35, frost: 0.95, side: 0.4 } };
        ui.c.glass_over(p, self.area, q, rad, g)
    }
    /// The dock along the bottom: clear glass that bends the design under it, with color where the light breaks at its rim.
    fn drop_pane(&self, ui: &mut Ui, q: R, rad: f32) {
        let th = ui.cx.th.clone();
        let Some((_, p)) = self.view.as_ref().filter(|_| th.liquid && !ui.cx.cfg.lite) else { return self.pane(ui, q, rad) };
        if th.glass_dock.side > 2.5 { ui.c.shadow(q, rad, 33., 8., Col::BLACK.a(0.14)); return ui.c.glass_over(p, self.area, q, rad, th.glass_dock) }
        ui.c.shadow(q, rad, 26., 8., Col::BLACK.a(if th.dark { 0.42 } else { 0.22 }));
        ui.c.shadow(q, rad, 3., 0.5, Col::BLACK.a(0.20));
        ui.c.glass_over(p, self.area, q, rad, Lens2 { tint: if th.dark { Col(22, 22, 26, 66) } else { Col(255, 255, 255, 74) }, lens: 1., rim: 1.25, sat: 1.5, frost: 0.42, side: 0.15 });
        // a sheen above, a glow of what is under it below
        ui.c.push(r(q.x, q.y, q.w, q.h), 1.);
        ui.c.rr_grad(q, rad, Col::WHITE.a(if th.dark { 0.16 } else { 0.42 }), Col::WHITE.a(0.), false);
        ui.c.pop();
        for (y, a, b) in [(q.y, 0x9fe8ff, 0xffd9a8), (q.bottom() - 7., 0xffb27a, 0x8fd0ff)] {
            ui.clip_push(r(q.x, y, q.w, 7.));
            ui.c.stroke(q.inset(1.6), rad - 1.6, 1.1, rgb(a).a(0.34));
            ui.c.stroke(q.inset(2.8), rad - 2.8, 1., rgb(b).a(0.22));
            ui.clip_pop()
        }
        ui.c.stroke(q.inset(0.5), rad - 0.5, 1., Col::WHITE.a(if th.dark { 0.34 } else { 0.85 }));
        ui.c.stroke(q, rad, 0.6, Col::BLACK.a(if th.dark { 0.5 } else { 0.16 }))
    }
    fn studio(&mut self, ui: &mut Ui, a: R) {
        let (l, rr) = (r(a.x + 10., a.y + 10., LW, a.h - 20.), r(a.right() - RW - 10., a.y + 10., RW, a.h - 20.));
        let dock = { let w = GROUPS.len() as f32 * 56. + 24. + 118.; R::center(a.cx(), a.bottom() - 36., w, 48.) };
        let play = self.play.is_some();
        // whether the pointer is over one of the panes, so that the canvas leaves it alone
        let m = ui.i.mouse;
        let cover = !play && (self.left && l.has(m) || self.right && rr.has(m) || dock.inset(-6.).has(m) || self.menu.is_some() || self.color.is_some() && self.color_box(a).has(m) || self.ask.is_some() && self.ask_box(a).has(m) || self.sharing && self.share_place(a).has(m));
        self.canvas(ui, a, cover);
        if play { return }
        if self.left { self.pane(ui, l, 20.); self.layers(ui, l) }
        if self.right { self.pane(ui, rr, 20.); if self.mode == 2 { self.dev(ui, rr) } else { self.props(ui, rr) } }
        self.toolbar(ui, dock);
        if self.color.is_some() { self.colors(ui, a) }
        if self.ask.is_some() { self.helper(ui, a) }
        if self.sharing { self.share_box(ui, a) }
    }
    fn toolbar(&mut self, ui: &mut Ui, b: R) {
        let th = ui.cx.th.clone();
        self.drop_pane(ui, b, 24.);
        let x0 = b.x + 10.;
        let sel = GROUPS.iter().position(|g| g.iter().any(|t| t.0 == self.tool));
        let last = self.last;
        let mids: Vec<f32> = (0..GROUPS.len()).map(|i| x0 + i as f32 * 56. + 20.).collect();
        let mut drip = std::mem::take(&mut self.drip);
        let got = drip.draw(ui, hid("ds-drop", 0), b, &mids, 38., sel.or((self.ask.is_some()).then_some(6)), th.accent, &|ui, i, x, k, c| ui.c.sym_w(GROUPS[i][last[i].min(GROUPS[i].len() - 1)].1, x, b.cy(), 19. * k, c, 1.8));
        self.drip = drip;
        if let Some(i) = got { let t = GROUPS[i][self.last[i].min(GROUPS[i].len() - 1)].0; self.pick_ui(ui, t) }
        for (i, g) in GROUPS.iter().enumerate().filter(|g| g.1.len() > 1) {
            let c = r(mids[i] + 20., b.cy() - 15., 15., 30.);
            let o = ui.click(hid("ds-more", i), c);
            if o.hover || self.menu == Some(i) { ui.c.rr(c, 7., th.text.a(0.12)) }
            ui.c.sym_w("chevron-down", c.cx(), c.cy(), 10., th.text.a(0.75), 2.8);
            if o.down { self.menu = if self.menu == Some(i) { None } else { Some(i) } }
            if self.menu == Some(i) { self.tool_menu(ui, i, g, r(c.x, b.y, c.w, b.h)) }
        }
        let x = x0 + GROUPS.len() as f32 * 56. + 6.;
        ui.c.rect(r(x, b.y + 9., 0.8, b.h - 18.), th.text.a(0.14));
        let mids: Vec<f32> = (0..3).map(|i| x + 24. + i as f32 * 36.).collect();
        let mut drip = std::mem::take(&mut self.drip2);
        if let Some(i) = drip.draw(ui, hid("ds-mode", 0), b, &mids, 33., Some(self.mode), th.accent, &|ui, i, x, k, c| ui.c.sym_w(MODES[i].0, x, b.cy(), 17. * k, c, 1.8)) {
            self.mode = i;
            if i == 0 { self.pick(T::Pencil) } else { self.pick(T::Move) }
        }
        self.drip2 = drip
    }
    fn pick_ui(&mut self, ui: &mut Ui, t: T) {
        if t == T::Image { ui.cx.send(Cmd::App("suite-pick".into(), "design\nPictures\n*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.heic;*.tif;*.tiff".into())); self.menu = None; return }
        self.pick(t)
    }
    /// The tools behind a small arrow.
    fn tool_menu(&mut self, ui: &mut Ui, i: usize, g: Tools, c: R) {
        let w = g.iter().map(|t| measure(t.2, F(13.5, REG)) + measure(t.3, F(12.5, REG))).fold(0f32, f32::max) + 108.;
        let h = g.len() as f32 * 28. + 16.;
        let q = r((c.x - 34.).max(self.area.x + 8.), c.y - h - 8., w, h);
        let keep = std::mem::replace(&mut ui.cx.th.dark, true);
        self.pane(ui, q, 15.);
        ui.cx.th.dark = keep;
        ui.c.rr(q, 15., Col(18, 18, 20, 120));
        let ac = ui.cx.th.accent;
        for (n, t) in g.iter().enumerate() {
            let b = r(q.x + 7., q.y + 8. + n as f32 * 28., q.w - 14., 28.);
            let o = ui.click(hid("ds-tool", i * 20 + n), b);
            let on = self.last[i] == n;
            let any = (0..g.len()).any(|n| r(b.x, q.y + 8. + n as f32 * 28., b.w, 28.).has(ui.i.mouse));
            if o.hover || on && !any { ui.c.rr(b, 9., ac) }
            if on { ui.c.sym_w("check", b.x + 13., b.cy(), 13., Col::WHITE, 2.6) }
            ui.c.sym_w(t.1, b.x + 36., b.cy(), 16.5, Col::WHITE, 1.7);
            ui.c.text(r(b.x + 53., b.y, b.w, b.h), t.2, F(13.5, REG), Col::WHITE, Al::L);
            ui.c.text(r(b.x, b.y, b.w - 10., b.h), t.3, F(12.5, REG), Col::WHITE.a(0.62), Al::Rt);
            if o.clicked { self.last[i] = n; self.pick_ui(ui, t.0) }
        }
        if ui.i.pressed && !q.has(ui.i.mouse) && !c.has(ui.i.mouse) || ui.key(Key::Esc) { self.menu = None }
    }

    // ------------------------------------------------------------ pages and layers

    fn layers(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let Some(t) = self.tab else { return };
        let (x, w) = (q.x + 14., q.w - 28.);
        let nm = self.open[t].name.clone();
        ui.c.text(r(x, q.y + 10., w - 60., 26.), &fit(&nm, F(14.5, SEMI), w - 60., false), F(14.5, SEMI), th.text, Al::L);
        let b = R::center(q.right() - 22., q.y + 23., 26., 26.);
        let o = ui.click(hid("ds-file", 0), b);
        if o.hover { ui.c.circle(b.cx(), b.cy(), 13., th.text.a(0.1)) }
        ui.c.sym_w("ellipsis", b.cx(), b.cy(), 16., th.text, 2.2);
        if o.down {
            let has = !self.open[t].sel.is_empty();
            drop_down(ui, b, vec![Item::new("Open…", Cmd::App("suite-pick".into(), format!("design\nDesigns and pictures\n*.{};*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.heic", dz::ENDING))), Item::new("Place a Picture…", Cmd::App("suite-pick".into(), "design\nPictures\n*.png;*.jpg;*.jpeg;*.webp;*.heic".into())), Item::sep(), Item::new("Group", todo("design", "group")).k("⌘G").dis(!has), Item::new("Frame Around It", todo("design", "frame")).k("⌥⌘G").dis(!has), Item::new("Ungroup", todo("design", "apart")).k("⇧⌘G").dis(!has), Item::sep(), Item::new("Export", todo("design", "export")).k("⇧⌘E")])
        }
        let mut y = q.y + 46.;
        ui.c.rect(r(q.x, y, q.w, 0.7), th.text.a(0.10));
        ui.c.text(r(x, y + 8., 100., 22.), "Pages", F(12., SEMI), th.text, Al::L);
        let b = R::center(q.right() - 22., y + 19., 22., 22.);
        let o = ui.click(hid("ds-addpage", 0), b);
        if o.hover { ui.c.circle(b.cx(), b.cy(), 11., th.text.a(0.1)) }
        ui.c.sym_w("plus", b.cx(), b.cy(), 14., th.text, 2.);
        if o.clicked { let o = &mut self.open[t]; o.mark(); let n = o.d.pages.len() + 1; let back = o.d.pages[o.page].back; o.d.pages.push(Page { name: format!("Page {n}"), back, ..Default::default() }); o.page = n - 1; o.sel.clear(); self.fresh = true }
        y += 34.;
        for i in 0..self.open[t].d.pages.len().min(8) {
            let b = r(q.x + 7., y, q.w - 14., 25.);
            let o = ui.click(hid("ds-page", i), b);
            if self.open[t].page == i { ui.c.rr(b, 9., th.text.a(0.10)) } else if o.hover { ui.c.rr(b, 9., th.text.a(0.05)) }
            if !self.rename(ui, u64::MAX - i as u64, r(x - 4., b.y, w, b.h)) {
                let n = self.open[t].d.pages[i].name.clone();
                ui.c.text(r(x, b.y, w, b.h), &n, F(12.5, if self.open[t].page == i { SEMI } else { REG }), th.text, Al::L);
                if o.dbl { self.name = Some((u64::MAX - i as u64, n)); ui.m.focus = hid("ds-name", 0); ui.m.sel_all = true }
            }
            if o.clicked && self.open[t].page != i { let o = &mut self.open[t]; o.page = i; o.sel.clear(); self.fresh = true; self.typing = None }
            if o.right { here(ui, vec![Item::new("Delete Page", todo("design", &format!("page-drop:{i}"))).dis(self.open[t].d.pages.len() < 2)]) }
            y += 26.
        }
        y += 7.;
        ui.c.rect(r(q.x, y, q.w, 0.7), th.text.a(0.10));
        ui.c.text(r(x, y + 8., 100., 22.), "Layers", F(12., SEMI), th.text, Al::L);
        y += 34.;
        let v = r(q.x, y, q.w, q.bottom() - y - 8.);
        let mut rows: Vec<(u64, usize, String, &'static str, bool, bool, bool, bool, bool)> = vec![];
        fn walk(l: &[Node], deep: usize, off: bool, v: &mut Vec<(u64, usize, String, &'static str, bool, bool, bool, bool, bool)>) {
            for n in l.iter().rev() { v.push((n.id, deep, label(n), sign(n), !n.kids.is_empty(), n.shut, n.hidden, n.locked, off || n.hidden)); if !n.shut { walk(&n.kids, deep + 1, off || n.hidden, v) } }
        }
        walk(self.open[t].nodes(), 0, false, &mut rows);
        let full = rows.len() as f32 * 26. + 8.;
        let id = hid("ds-layers", 0);
        let off = ui.scroll_begin(id, v, full);
        let mut land = None;
        for (i, (nid, deep, name, sym, kids, shut, hidden, locked, pale)) in rows.iter().enumerate() {
            let b = r(q.x + 7., v.y - off + i as f32 * 26., q.w - 14., 25.);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let o = ui.click(hid("ds-layer", *nid as usize), b);
            let on = self.open[t].sel.contains(nid);
            if on { ui.c.rr(b, 9., th.accent.a(0.24)) } else if o.hover { ui.c.rr(b, 9., th.text.a(0.06)) }
            let x = b.x + 8. + *deep as f32 * 14.;
            let ink = if *pale { th.text.a(0.35) } else { th.text };
            if *kids { ui.c.sym_w(if *shut { "chevron-right" } else { "chevron-down" }, x + 2., b.cy(), 10., th.text2, 2.6) }
            ui.c.sym_w(sym, x + 17., b.cy(), 13.5, ink.a(0.7), 1.9);
            let right = if o.hover || *hidden || *locked { 46. } else { 8. };
            if !self.rename(ui, *nid, r(x + 24., b.y + 1., b.right() - x - 28., b.h - 2.)) { ui.c.text(r(x + 29., b.y, b.right() - x - 29. - right, b.h), name, F(12.5, REG), ink, Al::L); }
            let m = ui.i.mouse;
            let mut used = false;
            for (n, (s, show)) in [(if *hidden { "eye-off" } else { "eye" }, *hidden), (if *locked { "lock" } else { "lock" }, *locked)].into_iter().enumerate() {
                if !o.hover && !show { continue }
                let c = R::center(b.right() - 14. - n as f32 * 19., b.cy(), 18., 20.);
                ui.c.sym_w(s, c.cx(), c.cy(), 12.5, th.text.a(if show { 0.9 } else { 0.4 }), 2.);
                if o.clicked && c.has(m) { used = true; let o = &mut self.open[t]; o.mark(); if let Some(x) = dz::find_mut(o.nodes_mut(), *nid) { if n == 0 { x.hidden = !x.hidden } else { x.locked = !x.locked } } }
            }
            if o.down && *kids && m.0 < x + 9. && m.0 > x - 8. { used = true; if let Some(x) = dz::find_mut(self.open[t].nodes_mut(), *nid) { x.shut = !x.shut } self.grab = None }
            else if o.dbl { self.name = Some((*nid, name.clone())); ui.m.focus = hid("ds-name", 0); ui.m.sel_all = true; self.grab = None }
            else if o.down && !used {
                let o = &mut self.open[t];
                if ui.i.shift || ui.i.ctrl { if on { o.sel.retain(|s| s != nid) } else { o.sel.push(*nid) } } else if !on { o.sel = vec![*nid] }
                self.grab = Some(Grab::Layer(*nid, m.1));
                self.color = None
            }
            if o.right { if !on { self.open[t].sel = vec![*nid] } self.menu_here(ui) }
            if let Some(Grab::Layer(g, from)) = &self.grab { if (m.1 - from).abs() > 5. && b.inset(-1.).has((b.cx(), m.1)) && g != nid { land = Some((*nid, m.1 > b.cy(), b)) } }
        }
        ui.scroll_end(id, v, full);
        if let Some(Grab::Layer(g, from)) = self.grab.clone() {
            if let Some((_, low, b)) = land { ui.c.rr(r(b.x + 6., if low { b.bottom() } else { b.y - 1. }, b.w - 12., 2.), 1., th.accent) }
            if !ui.i.down {
                self.grab = None;
                if let Some((at, low, _)) = land.filter(|_| (ui.i.mouse.1 - from).abs() > 5.) { self.move_layer(g, at, low) }
            }
            ui.m.animating = true
        }
    }
    /// Puts a layer beside another one, or into it if that one holds others and is open.
    fn move_layer(&mut self, id: u64, at: u64, below: bool) {
        let Some(o) = self.cur() else { return };
        if dz::find(o.nodes(), id).is_none_or(|n| dz::find(&n.kids, at).is_some()) { return }
        let old = dz::way(o.nodes(), id).unwrap_or_default();
        o.mark();
        let Some(mut n) = dz::take(o.nodes_mut(), id) else { return };
        let into = below && dz::find(o.nodes(), at).is_some_and(|x| x.holds() && !x.shut);
        let (up, i) = if into { (Some(at), dz::find(o.nodes(), at).unwrap().kids.len()) } else { let (u, i) = dz::above(o.nodes(), at).unwrap_or((None, 0)); (u, if below { i } else { i + 1 }) };
        // it stays where it was on the page
        let base = up.and_then(|u| dz::way(o.nodes(), u)).unwrap_or_default().invert().unwrap_or_default();
        let c = around_mid(&base.pre_concat(old), n.w, n.h);
        (n.x, n.y) = (c.0 - n.w / 2., c.1 - n.h / 2.);
        if let Some(l) = dz::list_mut(o.nodes_mut(), up) { l.insert(i.min(l.len()), n) }
        o.settle()
    }
    fn rename(&mut self, ui: &mut Ui, id: u64, q: R) -> bool {
        let Some((n, mut s)) = self.name.clone().filter(|n| n.0 == id) else { return false };
        let th = ui.cx.th.clone();
        ui.c.rr(q, 6., th.win);
        let f = hid("ds-name", 0);
        let (_, enter) = ui.field(f, q, &mut s, "Name", F(12.5, REG), true);
        if enter || ui.m.focus != f || ui.key(Key::Esc) {
            self.name = None;
            ui.m.focus = 0;
            if let Some(o) = self.cur().filter(|_| !s.trim().is_empty()) {
                o.mark();
                if n > u64::MAX - 1000 { if let Some(p) = o.d.pages.get_mut((u64::MAX - n) as usize) { p.name = s.trim().into() } } else if let Some(x) = dz::find_mut(o.nodes_mut(), n) { x.name = s.trim().into() }
            }
        } else { self.name = Some((n, s)) }
        true
    }
    fn menu_here(&mut self, ui: &mut Ui) {
        let Some(o) = self.cur() else { return };
        let (n, many) = (o.sel.len(), o.sel.len() > 1);
        let holds = o.one().is_some_and(|n| n.holds());
        let t = |s: &str| todo("design", s);
        let frames: Vec<(u64, String)> = { fn all(l: &[Node], v: &mut Vec<(u64, String)>) { for n in l { if n.kind == Kind::Frame { v.push((n.id, label(n))) } all(&n.kids, v) } } let mut v = vec![]; all(o.nodes(), &mut v); v };
        let now = o.one().and_then(|n| n.link);
        let mut lk = vec![Item::new("Nowhere", t("link:")).on(now.is_none()), Item::sep()];
        lk.extend(frames.iter().take(20).map(|f| Item::new(&f.1, t(&format!("link:{}", f.0))).on(now == Some(f.0))));
        here(ui, vec![Item::new("Copy", t("copy")).k("⌘C").dis(n == 0), Item::new("Paste", t("paste")).k("⌘V"), Item::new("Duplicate", t("twin")).k("⌘D").dis(n == 0), Item::sep(), Item::new("Bring to Front", t("front:1")).k("]").dis(n == 0), Item::new("Bring Forward", t("front:0")).k("⌘]").dis(n == 0), Item::new("Send Backward", t("back:0")).k("⌘[").dis(n == 0), Item::new("Send to Back", t("back:1")).k("[").dis(n == 0), Item::sep(), Item::new("Group", t("group")).k("⌘G").dis(n == 0), Item::new("Ungroup", t("apart")).k("⇧⌘G").dis(!holds), Item::sub("Combine Shapes", ["Union", "Subtract", "Intersect", "Exclude"].iter().enumerate().map(|(i, s)| Item::new(s, t(&format!("bool:{i}")))).collect()).dis(!many), Item::sub("When Clicked, Go To", lk).dis(n == 0), Item::sep(), Item::new("Delete", t("delete")).k("⌫").dis(n == 0)])
    }

    // ------------------------------------------------------------ properties

    /// A number with its sign in front. The sign can be pulled sideways, the number typed, and sums work too.
    #[allow(clippy::too_many_arguments)]
    fn num(&mut self, ui: &mut Ui, key: usize, q: R, sign: &str, v: f32, least: f32, step: f32) -> Option<f32> {
        let th = ui.cx.th.clone();
        let id = hid("ds-num", key);
        let on = ui.m.focus == id;
        let s = r(q.x, q.y, 22., q.h);
        let pull = ui.click(id ^ 0x77, s);
        ui.c.rr(q, 8., th.text.a(if on { 0.03 } else { 0.065 }));
        if on { ui.c.stroke(q, 8., 1.2, th.accent) }
        if sign.len() > 2 { ui.c.sym_w(sign, s.cx(), s.cy(), 12.5, th.text2, 1.9) } else { ui.c.text(s, sign, F(11.5, REG), th.text2, Al::C); }
        if pull.down { self.edit = (id ^ 0x77, format!("{v}")); if let Some(o) = self.cur() { o.mark() } }
        if ui.m.active == id ^ 0x77 && ui.i.down && self.edit.0 == id ^ 0x77 {
            let n = self.edit.1.parse::<f32>().unwrap_or(v) + ((ui.i.mouse.0 - ui.m.press_at.0) / 2.).round() * step;
            return Some(n.max(least)).filter(|n| (n - v).abs() > 0.0001)
        }
        let t = r(q.x + 17., q.y, q.w - 19., q.h);
        if !on {
            ui.c.text(r(t.x + 7., t.y, t.w - 8., t.h), &said(v), F(12.3, REG), th.text, Al::L);
            if ui.click(id, t).down { ui.m.focus = id; ui.m.sel_all = true; ui.m.caret = 99; self.edit = (id, said(v)) }
            return None
        }
        let mut s = if self.edit.0 == id { self.edit.1.clone() } else { said(v) };
        let up = ui.key(Key::Up) as i32 - ui.key(Key::Down) as i32;
        let (_, enter) = ui.field(id, t, &mut s, "", F(12.3, REG), true);
        self.edit = (id, s.clone());
        let read = |s: &str| s.trim().trim_end_matches(['%', '°']).parse::<f32>().ok().or_else(|| crate::views::spotlight::calc(s).map(|v| v as f32));
        if up != 0 { let n = (read(&s).unwrap_or(v) + up as f32 * step * if ui.i.shift { 10. } else { 1. }).max(least); self.edit.1 = said(n); if let Some(o) = self.cur() { o.mark() } return Some(n) }
        if enter || ui.m.focus != id || ui.key(Key::Tab) {
            ui.m.focus = 0;
            self.edit.0 = 0;
            let n = read(&s)?.max(least);
            if (n - v).abs() > 0.0001 { if let Some(o) = self.cur() { o.mark() } return Some(n) }
        }
        None
    }
    fn title(ui: &mut Ui, q: R, y: f32, t: &str, plus: bool) -> bool {
        let th = ui.cx.th.clone();
        ui.c.rect(r(q.x, y, q.w, 0.7), th.text.a(0.10));
        ui.c.text(r(q.x + 14., y + 9., 160., 22.), t, F(12.3, SEMI), th.text, Al::L);
        if !plus { return false }
        let b = R::center(q.right() - 22., y + 20., 22., 22.);
        let o = ui.click(hid("ds-plus", 0) ^ hid(t, 5), b);
        if o.hover { ui.c.circle(b.cx(), b.cy(), 11., th.text.a(0.1)) }
        ui.c.sym_w("plus", b.cx(), b.cy(), 14., th.text, 2.);
        o.clicked
    }
    fn small(ui: &mut Ui, id: u64, q: R, sym: &str, on: bool) -> bool {
        let th = ui.cx.th.clone();
        let o = ui.click(id, q);
        if on { ui.c.rr(q, 7., th.accent.a(0.22)) } else if o.hover { ui.c.rr(q, 7., th.text.a(0.09)) }
        ui.c.sym_w(sym, q.cx(), q.cy(), 14., if on { th.accent } else { th.text.a(0.8) }, 1.9);
        o.clicked
    }
    /// A color, how much of it shows, an eye and a minus. Says 1 when the color was clicked, 2 for the eye, 3 for the minus.
    fn swatch(&mut self, ui: &mut Ui, key: usize, q: R, p: &Paint) -> (u8, Option<f32>) {
        let th = ui.cx.th.clone();
        let b = r(q.x, q.y, q.w - 104., q.h);
        ui.c.rr(b, 8., th.text.a(0.065));
        let o = ui.click(hid("ds-sw", key), b);
        let s = R::center(b.x + 15., b.cy(), 16., 16.);
        match &p.fill {
            Fill::Solid(c) => ui.c.rr(s, 4.5, Col(c[0], c[1], c[2], 255)),
            Fill::Linear(l, _) | Fill::Radial(l) => ui.c.rr_grad(s, 4.5, col(l.first().map_or([0; 4], |x| x.1)), col(l.last().map_or([0; 4], |x| x.1)), false),
            Fill::Image(i, _) => if let Some(m) = self.tab.and_then(|t| self.open[t].d.pics.get(i).cloned()) { ui.c.cover(&m, s, 4.5) },
        }
        ui.c.stroke(s, 4.5, 0.6, th.text.a(0.22));
        let n = match &p.fill { Fill::Solid(c) => format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]), Fill::Linear(..) => "Linear".into(), Fill::Radial(_) => "Radial".into(), Fill::Image(..) => "Picture".into() };
        ui.c.text(r(b.x + 29., b.y, b.w - 30., b.h), &n, F(12.3, REG), if p.on { th.text } else { th.text.a(0.4) }, Al::L);
        let see = self.num(ui, 9000 + key, r(b.right() + 4., q.y, 54., q.h), "%", p.see * 100., 0., 1.).map(|v| v.min(100.) / 100.);
        let eye = Self::small(ui, hid("ds-eye", key), R::center(q.right() - 35., q.cy(), 20., 22.), if p.on { "eye" } else { "eye-off" }, false);
        let less = Self::small(ui, hid("ds-less", key), R::center(q.right() - 12., q.cy(), 20., 22.), "minus", false);
        (if less { 3 } else if eye { 2 } else if o.clicked { 1 } else { 0 }, see)
    }
    fn top(&mut self, ui: &mut Ui, q: R) -> f32 {
        let th = ui.cx.th.clone();
        let t = self.tab.unwrap();
        // who is here, play, and share; under it going back, and the zoom
        self.faces(ui, r(q.x + 12., q.y + 9., q.w - 120., 30.));
        let y = q.y + 58.;
        let frame = self.open[t].one().filter(|n| n.kind == Kind::Frame).map(|n| n.id).or_else(|| self.open[t].nodes().iter().find(|n| n.kind == Kind::Frame).map(|n| n.id));
        let b = R::center(q.right() - 92., q.y + 24., 30., 30.);
        let o = ui.click(hid("ds-play", 0), b);
        if o.hover && frame.is_some() { ui.c.circle(b.cx(), b.cy(), 15., th.text.a(0.1)) }
        ui.c.sym_w("play", b.cx() + 1., b.cy(), 16., th.text.a(if frame.is_some() { 0.9 } else { 0.28 }), 2.);
        if o.clicked { if let Some(f) = frame { self.play = Some((f, 1., None)); self.typing = None } }
        let b = r(q.right() - 72., q.y + 10., 60., 28.);
        let o = ui.click(hid("ds-share", 0), b);
        ui.c.rr(b, 14., th.accent.mix(Col::BLACK, if o.held { 0.14 } else { 0. }));
        ui.c.text(b, "Share", F(12.6, SEMI), Col::WHITE, Al::C);
        if o.clicked { self.sharing = !self.sharing; self.color = None }
        let can = (!self.open[t].past.is_empty(), !self.open[t].next.is_empty());
        for (i, (s, on)) in [("undo-2", can.0), ("redo-2", can.1)].into_iter().enumerate() {
            let b = R::center(q.x + 24. + i as f32 * 30., y, 28., 28.);
            let o = ui.click(hid("ds-top", i), b);
            if o.hover && on { ui.c.circle(b.cx(), b.cy(), 14., th.text.a(0.1)) }
            ui.c.sym_w(s, b.cx(), b.cy(), 15.5, th.text.a(if on { 0.9 } else { 0.28 }), 2.);
            if o.clicked && on { self.open[t].back(i == 1); self.typing = None }
        }
        let z = format!("{:.0} %", self.open[t].zoom * 100.);
        let b = r(q.right() - 74., y - 13., 62., 26.);
        let o = ui.click(hid("ds-zoom", 0), b);
        if o.hover { ui.c.rr(b, 13., th.text.a(0.08)) }
        ui.c.text(r(b.x, b.y, b.w - 18., b.h), &z, F(12.3, MED), th.text, Al::Rt);
        ui.c.sym_w("chevron-down", b.right() - 10., b.cy(), 10., th.text2, 2.6);
        if o.down { drop_down(ui, b, [("Show Everything", 0), ("25 %", 25), ("50 %", 50), ("100 %", 100), ("200 %", 200), ("400 %", 400)].iter().map(|z| Item::new(z.0, todo("design", &format!("zoom:{}", z.1)))).collect()) }
        q.y + 80.
    }
    fn props(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let t = self.tab.unwrap();
        let top = self.top(ui, q);
        let v = r(q.x, top, q.w, q.bottom() - top - 6.);
        let id = hid("ds-props", 0);
        let high = ui.m.anim.get(&hid("ds-proph", 0)).copied().unwrap_or(900.);
        let off = ui.scroll_begin(id, v, high);
        let mut y = top - off;
        let start = y;
        let (x, w) = (q.x + 14., q.w - 28.);
        let half = (w - 8.) / 2.;
        if let Some(n0) = self.open[t].one().cloned() {
            let mut n = n0.clone();
            let many = self.open[t].sel.len();
            // ---- lining up
            ui.c.rect(r(q.x, y, q.w, 0.7), th.text.a(0.10));
            for (i, s) in ["d-al", "d-ac", "d-ar", "d-at", "d-am", "d-ab"].iter().enumerate() { if Self::small(ui, hid("ds-line", i), R::center(x + 12. + i as f32 * 30., y + 20., 26., 24.), s, false) { self.line_up(i); ui.m.animating = true } }
            y += 38.;
            // ---- where and how large
            let l = if many > 1 { format!("{many} selected") } else { label(&n) };
            ui.c.text(r(x, y, w, 20.), &fit(&l, F(12.3, SEMI), w, false), F(12.3, SEMI), th.text, Al::L);
            y += 25.;
            let cell = |i: usize, y: f32| r(x + (i % 2) as f32 * (half + 8.), y, half, 26.);
            if let Some(v) = self.num(ui, 1, cell(0, y), "X", n.x, f32::MIN, 1.) { n.x = v }
            if let Some(v) = self.num(ui, 2, cell(1, y), "Y", n.y, f32::MIN, 1.) { n.y = v }
            y += 32.;
            if let Some(v) = self.num(ui, 3, cell(0, y), "W", n.w, if matches!(n.kind, Kind::Line(_)) { f32::MIN } else { 1. }, 1.) { let h = n.h; dz::stretch(&mut n, v, h, false) }
            if let Some(v) = self.num(ui, 4, cell(1, y), "H", n.h, if matches!(n.kind, Kind::Line(_)) { f32::MIN } else { 1. }, 1.) { let w = n.w; dz::stretch(&mut n, w, v, false) }
            y += 32.;
            if let Some(v) = self.num(ui, 5, cell(0, y), "d-rotate", n.turn, f32::MIN, 1.) { n.turn = (v + 180.).rem_euclid(360.) - 180. }
            match &mut n.kind {
                Kind::Rect | Kind::Frame | Kind::Section => { let k = n.round[0]; if let Some(v) = self.num(ui, 6, cell(1, y), "d-corner", k, 0., 1.) { n.round = [v; 4] } }
                Kind::Poly(c) | Kind::Star(c, _) => { let k = *c as f32; if let Some(v) = self.num(ui, 6, cell(1, y), "star", k, 3., 1.) { *c = v.min(60.) as u32 } }
                _ => {}
            }
            y += 32.;
            if let Kind::Star(_, k) = &mut n.kind { let s = *k * 100.; if let Some(v) = self.num(ui, 7, cell(0, y), "%", s, 2., 1.) { *k = v.min(100.) / 100. } y += 32. }
            // ---- how it lies over the rest
            if let Some(v) = self.num(ui, 8, cell(0, y), "%", n.see * 100., 0., 1.) { n.see = v.min(100.) / 100. }
            let b = cell(1, y);
            let o = ui.click(hid("ds-blend", 0), b);
            ui.c.rr(b, 8., th.text.a(0.065));
            ui.c.text(r(b.x + 9., b.y, b.w - 24., b.h), dz::BLENDS[n.blend as usize % 16].0, F(12.3, REG), th.text, Al::L);
            ui.c.sym_w("chevron-down", b.right() - 11., b.cy(), 10., th.text2, 2.6);
            if o.down { drop_down(ui, b, dz::BLENDS.iter().enumerate().map(|(i, s)| Item::new(s.0, todo("design", &format!("blend:{i}"))).on(i == n.blend as usize)).collect()) }
            y += 38.;
            // ---- lining up what is in a frame
            if matches!(n.kind, Kind::Frame | Kind::Section) {
                if Self::title(ui, q, y, "Auto layout", n.flow.is_none()) { n.flow = Some(Flow::default()) }
                y += 36.;
                if let Some(mut f) = n.flow {
                    for (i, s) in ["arrow-down", "arrow-right"].iter().enumerate() { if Self::small(ui, hid("ds-flow", i), r(x + i as f32 * 30., y, 27., 26.), s, f.down == (i == 0)) { f.down = i == 0 } }
                    for (i, s) in (if f.down { ["d-al", "d-ac", "d-ar"] } else { ["d-at", "d-am", "d-ab"] }).iter().enumerate() { if Self::small(ui, hid("ds-flowa", i), r(x + 70. + i as f32 * 29., y, 27., 26.), s, f.align == i as u8) { f.align = i as u8 } }
                    if Self::small(ui, hid("ds-flowx", 0), r(x + w - 24., y, 24., 26.), "minus", false) { n.flow = None } else {
                        y += 32.;
                        if let Some(v) = self.num(ui, 10, cell(0, y), "|", f.gap, 0., 1.) { f.gap = v }
                        if let Some(v) = self.num(ui, 11, cell(1, y), "□", f.pad, 0., 1.) { f.pad = v }
                        n.flow = Some(f)
                    }
                    y += 34.
                }
                let mut c = n.clip;
                let b = r(x, y, w, 24.);
                if ui.click(hid("ds-clip", 0), b).clicked { c = !c }
                ui.check(x, b.cy(), c, false);
                ui.c.text(r(x + 22., y, w, 24.), "Cut off what reaches out", F(12.3, REG), th.text, Al::L);
                n.clip = c;
                y += 32.
            }
            // ---- words
            if let Some(mut k) = n.words().cloned() {
                Self::title(ui, q, y, "Text", false);
                y += 36.;
                if let Some(v) = self.num(ui, 20, cell(0, y), "T", k.size, 1., 1.) { k.size = v.min(2000.) }
                if let Some(v) = self.num(ui, 21, cell(1, y), "≡", k.line * 100., 40., 1.) { k.line = v / 100. }
                y += 32.;
                let b = cell(0, y);
                let names = [(400u16, "Regular"), (500, "Medium"), (600, "Semibold"), (700, "Bold"), (800, "Heavy")];
                let o = ui.click(hid("ds-weight", 0), b);
                ui.c.rr(b, 8., th.text.a(0.065));
                ui.c.text(r(b.x + 9., b.y, b.w - 24., b.h), names.iter().find(|x| x.0 == k.weight).map_or("Regular", |x| x.1), F(12.3, REG), th.text, Al::L);
                ui.c.sym_w("chevron-down", b.right() - 11., b.cy(), 10., th.text2, 2.6);
                if o.down { drop_down(ui, b, names.iter().map(|x| Item::new(x.1, todo("design", &format!("weight:{}", x.0))).on(x.0 == k.weight)).collect()) }
                for (i, s) in ["d-al", "d-ac", "d-ar"].iter().enumerate() { if Self::small(ui, hid("ds-al", i), r(x + half + 8. + i as f32 * 31., y, 28., 26.), s, k.align == i as u8) { k.align = i as u8 } }
                if let Some(m) = n.words_mut() { *m = k }
                y += 38.
            }
            // ---- colors
            if !matches!(n.kind, Kind::Slice | Kind::Remark(_)) {
                if !matches!(n.kind, Kind::Line(_) | Kind::Group) {
                    if Self::title(ui, q, y, "Fill", true) { n.fills.push(Paint::default()) }
                    y += 36.;
                    let mut gone = None;
                    for i in (0..n.fills.len()).rev() {
                        let (k, see) = self.swatch(ui, 100 + i, r(x, y, w, 26.), &n.fills[i].clone());
                        if let Some(s) = see { n.fills[i].see = s }
                        match k { 1 => self.pick_color(At::Fill(i)), 2 => n.fills[i].on = !n.fills[i].on, 3 => gone = Some(i), _ => {} }
                        y += 31.
                    }
                    if let Some(i) = gone { n.fills.remove(i); self.color = None }
                    y += 5.
                }
                if Self::title(ui, q, y, "Stroke", true) { n.strokes.push(Stroke::default()) }
                y += 36.;
                let mut gone = None;
                for i in 0..n.strokes.len() {
                    let (k, see) = self.swatch(ui, 200 + i, r(x, y, w, 26.), &n.strokes[i].paint.clone());
                    if let Some(s) = see { n.strokes[i].paint.see = s }
                    match k { 1 => self.pick_color(At::Stroke(i)), 2 => n.strokes[i].paint.on = !n.strokes[i].paint.on, 3 => gone = Some(i), _ => {} }
                    y += 31.;
                    let s = &mut n.strokes[i];
                    let mut st = s.clone();
                    if let Some(v) = self.num(ui, 210 + i * 4, r(x, y, 62., 26.), "—", st.width, 0., 1.) { st.width = v }
                    if let Some(v) = self.num(ui, 211 + i * 4, r(x + 68., y, 62., 26.), "┄", st.dash, 0., 1.) { st.dash = v; st.gap = v }
                    for (j, t) in ["In", "Mid", "Out"].iter().enumerate() {
                        let b = r(x + 136. + j as f32 * 27., y, 26., 26.);
                        let o = ui.click(hid("ds-place", i * 4 + j), b);
                        if st.place == j as u8 { ui.c.rr(b, 7., th.accent.a(0.22)) } else if o.hover { ui.c.rr(b, 7., th.text.a(0.08)) }
                        ui.c.text(b, t, F(10.5, MED), if st.place == j as u8 { th.accent } else { th.text2 }, Al::C);
                        if o.clicked { st.place = j as u8 }
                    }
                    *s = st;
                    y += 33.
                }
                if let Some(i) = gone { n.strokes.remove(i); self.color = None }
                y += 5.;
                if Self::title(ui, q, y, "Effects", true) { let b = r(q.right() - 34., y + 9., 22., 22.); drop_down(ui, b, Effect::ALL.iter().enumerate().map(|(i, s)| Item::new(s, todo("design", &format!("effect:{i}")))).collect()) }
                y += 36.;
                let mut gone = None;
                for i in 0..n.fx.len() {
                    let mut f = n.fx[i];
                    ui.c.text(r(x, y, w - 50., 26.), Effect::ALL[f.e.kind()], F(12.3, MED), if f.on { th.text } else { th.text.a(0.4) }, Al::L);
                    if Self::small(ui, hid("ds-fxe", i), R::center(x + w - 35., y + 13., 20., 22.), if f.on { "eye" } else { "eye-off" }, false) { f.on = !f.on }
                    if Self::small(ui, hid("ds-fxm", i), R::center(x + w - 12., y + 13., 20., 22.), "minus", false) { gone = Some(i) }
                    y += 28.;
                    y = self.effect(ui, r(x, y, w, 0.), i, &mut f);
                    n.fx[i] = f
                }
                if let Some(i) = gone { n.fx.remove(i); }
                y += 4.
            }
            if n != n0 { self.put(n0, n) }
        } else {
            // ---- the page itself
            Self::title(ui, q, y, "Page", false);
            y += 36.;
            let g = self.open[t].d.pages[self.open[t].page].clone();
            let (k, see) = self.swatch(ui, 1, r(x, y, w, 26.), &Paint { fill: Fill::Solid(g.back), on: g.show, see: g.back[3] as f32 / 255. });
            let o = &mut self.open[t];
            let i = o.page;
            if let Some(s) = see { o.d.pages[i].back[3] = (s * 255.) as u8; o.touch() }
            match k { 1 => self.pick_color(At::Back), 2 | 3 => { o.mark(); o.d.pages[i].show = !g.show } _ => {} }
            y += 38.
        }
        let o = &self.open[t];
        let st: Vec<(String, Paint)> = o.d.styles.clone();
        let can = o.one().is_some_and(|n| !n.fills.is_empty());
        if Self::title(ui, q, y, "Styles", can) { ui.cx.send(todo("design", "style-add")) }
        y += 34.;
        if st.is_empty() { ui.c.text(r(x, y, w, 20.), "A fill you want to use again: + keeps it", F(11.3, REG), th.text2, Al::L); y += 22. }
        for (i, (n, p)) in st.iter().enumerate() {
            let b = r(q.x + 8., y, q.w - 16., 26.);
            let o = ui.click(hid("ds-style", i), b);
            if o.hover { ui.c.rr(b, 8., th.text.a(0.07)) }
            let c = col(p.fill.first());
            ui.c.circle(x + 9., b.cy(), 8., c);
            if let Fill::Linear(l, _) | Fill::Radial(l) = &p.fill { ui.c.rr_grad(R::center(x + 9., b.cy(), 16., 16.), 8., c, col(l.last().map_or([0; 4], |s| s.1)), false) }
            ui.c.text(r(x + 26., b.y, w - 26., b.h), n, F(12.3, REG), th.text, Al::L);
            if o.clicked { ui.cx.send(todo("design", &format!("style:{i}"))) }
            if o.right { here(ui, vec![Item::new("Delete Style", todo("design", &format!("style-drop:{i}")))]) }
            y += 27.
        }
        y += 8.;
        Self::title(ui, q, y, "Export", false);
        y += 36.;
        for (i, (l, s)) in [(format!("{}x", said(self.scale)), vec!["0.5", "1", "2", "3", "4"]), (["PNG", "JPEG", "SVG"][self.form].to_string(), vec!["PNG", "JPEG", "SVG"])].into_iter().enumerate() {
            let b = r(x + i as f32 * (half + 8.), y, half, 26.);
            let o = ui.click(hid("ds-exp", i), b);
            ui.c.rr(b, 8., th.text.a(0.065));
            ui.c.text(r(b.x + 9., b.y, b.w, b.h), &l, F(12.3, REG), th.text, Al::L);
            ui.c.sym_w("chevron-down", b.right() - 11., b.cy(), 10., th.text2, 2.6);
            if o.down { drop_down(ui, b, s.iter().enumerate().map(|(j, s)| if i == 0 { Item::new(&format!("{s}x"), todo("design", &format!("scale:{s}"))) } else { Item::new(s, todo("design", &format!("form:{j}"))) }).collect()) }
        }
        y += 33.;
        let what = self.open[t].one().map_or(self.open[t].name.clone(), label);
        if ui.button(hid("ds-export", 0), r(x, y, w, 28.), &fit(&format!("Export {what}"), F(13., REG), w - 20., false), false) { self.export() }
        y += 40.;
        ui.m.anim.insert(hid("ds-proph", 0), y - start);
        ui.scroll_end(id, v, high)
    }
    /// The sliders of one effect.
    fn effect(&mut self, ui: &mut Ui, q: R, i: usize, f: &mut Fx) -> f32 {
        let th = ui.cx.th.clone();
        let mut y = q.y;
        if let Effect::Glass(g) = &f.e {
            let b = r(q.x + 80., y, q.w - 80., 24.);
            ui.c.text(r(q.x, y, 74., 24.), "Material", F(11.6, REG), th.text2, Al::L);
            let o = ui.click(hid("ds-glass", i), b);
            ui.c.rr(b, 7., th.text.a(if o.hover { 0.10 } else { 0.065 }));
            ui.c.text(r(b.x + 9., b.y, b.w - 24., b.h), dz::Glass::KINDS[g.kind.min(6) as usize], F(11.8, REG), th.text, Al::L);
            ui.c.sym_w("chevron-down", b.right() - 11., b.cy(), 10., th.text2, 2.6);
            if o.down { drop_down(ui, b, [1, 2, 3, 4, 5, 6, 0].iter().map(|k| Item::new(dz::Glass::KINDS[*k], todo("design", &format!("glass:{}", i * 10 + k))).on(g.kind as usize == *k)).collect()) }
            y += 29.
        }
        let mut bar = |me: &mut Design, ui: &mut Ui, n: usize, t: &str, v: f32, a: f32, b: f32| -> f32 {
            ui.c.text(r(q.x, y, 74., 24.), t, F(11.6, REG), th.text2, Al::L);
            let mut k = ((v - a) / (b - a)).clamp(0., 1.);
            let id = hid("ds-fx", i * 20 + n);
            let was = ui.m.active == id;
            let mut o = v;
            if ui.slider(id, r(q.x + 80., y, q.w - 122., 24.), &mut k) { if !was { if let Some(o) = me.cur() { o.mark() } } o = a + k * (b - a) }
            ui.c.text(r(q.x + q.w - 38., y, 38., 24.), &if b <= 1. { format!("{:.0}", o * 100.) } else { format!("{o:.0}") }, F(11.6, REG), th.text, Al::Rt);
            y += 25.;
            o
        };
        match &mut f.e {
            Effect::Glass(g) if g.kind > 0 => {
                // as on a Mac at 100, so only what one may want less of
                g.bend = bar(self, ui, 0, "Refraction", g.bend, 0., 1.);
                g.light = bar(self, ui, 4, "Light", g.light, 0., 1.)
            }
            Effect::Glass(g) => {
                g.bend = bar(self, ui, 0, "Refraction", g.bend, -1., 1.);
                g.depth = bar(self, ui, 1, "Depth", g.depth, 1., 100.);
                g.frost = bar(self, ui, 2, "Frost", g.frost, 0., 40.);
                g.split = bar(self, ui, 3, "Dispersion", g.split, 0., 1.);
                g.light = bar(self, ui, 4, "Light", g.light, 0., 1.);
                g.angle = bar(self, ui, 5, "Light from", g.angle, -180., 180.)
            }
            Effect::Drop { x, y: dy, blur, spread, .. } => { *x = bar(self, ui, 0, "X", *x, -60., 60.).round(); *dy = bar(self, ui, 1, "Y", *dy, -60., 60.).round(); *blur = bar(self, ui, 2, "Blur", *blur, 0., 100.); *spread = bar(self, ui, 3, "Spread", *spread, -30., 50.) }
            Effect::Inner { x, y: dy, blur, .. } => { *x = bar(self, ui, 0, "X", *x, -60., 60.).round(); *dy = bar(self, ui, 1, "Y", *dy, -60., 60.).round(); *blur = bar(self, ui, 2, "Blur", *blur, 0., 100.) }
            Effect::Blur(v) | Effect::Behind(v) => *v = bar(self, ui, 0, "Blur", *v, 0., 80.),
            Effect::Adjust { light, contrast, color, warm, hue } => { *light = bar(self, ui, 0, "Light", *light, -1., 1.); *contrast = bar(self, ui, 1, "Contrast", *contrast, -1., 1.); *color = bar(self, ui, 2, "Colors", *color, -1., 1.); *warm = bar(self, ui, 3, "Warmth", *warm, -1., 1.); *hue = bar(self, ui, 4, "Hue", *hue, -180., 180.) }
            Effect::Grain(v) => *v = bar(self, ui, 0, "Strength", *v, 0., 1.),
        }
        if let Effect::Drop { col: c, .. } | Effect::Inner { col: c, .. } = f.e {
            let b = r(q.x + 80., y + 1., 50., 22.);
            ui.c.text(r(q.x, y, 74., 24.), "Color", F(11.6, REG), th.text2, Al::L);
            ui.c.rr(b, 7., col(c));
            ui.c.stroke(b, 7., 0.6, th.text.a(0.25));
            if ui.click(hid("ds-fxc", i), b).clicked { self.pick_color(At::Effect(i)) }
            y += 27.
        }
        y + 6.
    }
    /// Writes what the panel changed back to everything that is chosen.
    fn put(&mut self, was: Node, now: Node) {
        // pulling a slider and typing a number have already kept the way back
        let quick = self.edit.0 != 0 || was.fx.len() == now.fx.len() && was.fx != now.fx;
        let Some(o) = self.cur() else { return };
        if !quick { o.mark() }
        let ids = o.sel.clone();
        for (i, id) in ids.iter().enumerate() {
            let Some(n) = dz::find_mut(o.nodes_mut(), *id) else { continue };
            if i == 0 { *n = now.clone(); continue }
            if was.fills != now.fills { n.fills = now.fills.clone() }
            if was.strokes != now.strokes { n.strokes = now.strokes.clone() }
            if was.fx != now.fx { n.fx = now.fx.clone() }
            if was.see != now.see { n.see = now.see }
            if was.round != now.round { n.round = now.round }
            if was.turn != now.turn { n.turn = now.turn }
            if was.w != now.w || was.h != now.h { let (w, h) = (if was.w != now.w { now.w } else { n.w }, if was.h != now.h { now.h } else { n.h }); dz::stretch(n, w, h, false) }
            if was.x != now.x { n.x = now.x }
            if was.y != now.y { n.y = now.y }
            if let (Some(a), Some(b)) = (now.words(), n.words_mut()) { (b.size, b.weight, b.align, b.line) = (a.size, a.weight, a.align, a.line) }
        }
        o.settle()
    }

    // ------------------------------------------------------------ colors

    fn paint_at(&mut self, at: At) -> Option<Paint> {
        let o = self.cur()?;
        Some(match at {
            At::Back => Paint::solid(o.d.pages[o.page].back),
            At::Fill(i) => o.one()?.fills.get(i)?.clone(),
            At::Stroke(i) => o.one()?.strokes.get(i)?.paint.clone(),
            At::Effect(i) => match o.one()?.fx.get(i)?.e { Effect::Drop { col, .. } | Effect::Inner { col, .. } => Paint::solid(col), _ => return None },
        })
    }
    fn set_paint(&mut self, at: At, p: Paint) {
        let Some(o) = self.cur() else { return };
        if at == At::Back { let i = o.page; o.d.pages[i].back = p.fill.first(); return o.touch() }
        for id in o.sel.clone() {
            let Some(n) = dz::find_mut(o.nodes_mut(), id) else { continue };
            match at {
                At::Fill(i) => if let Some(f) = n.fills.get_mut(i) { *f = p.clone() },
                At::Stroke(i) => if let Some(s) = n.strokes.get_mut(i) { s.paint = p.clone() },
                At::Effect(i) => if let Some(Effect::Drop { col, .. } | Effect::Inner { col, .. }) = n.fx.get_mut(i).map(|f| &mut f.e) { *col = p.fill.first() },
                At::Back => {}
            }
        }
        o.touch()
    }
    fn pick_color(&mut self, at: At) {
        if self.color.is_some_and(|c| c.0 == at) { self.color = None; return }
        let Some(p) = self.paint_at(at) else { return };
        let c = p.fill.first();
        self.color = Some((at, 0, to_hsv(col(c)), c[3] as f32 / 255.))
    }
    fn kind_of_fill(&mut self, k: usize) {
        let Some((at, ..)) = self.color else { return };
        let Some(mut p) = self.paint_at(at) else { return };
        let c = p.fill.first();
        let old = match &p.fill { Fill::Linear(s, _) | Fill::Radial(s) => s.clone(), _ => vec![(0., c), (1., c4(col(c).mix(if col(c).luma() > 0.5 { Col::BLACK } else { Col::WHITE }, 0.45)))] };
        p.fill = match k { 0 => Fill::Solid(c), 1 => Fill::Linear(old, 180.), _ => Fill::Radial(old) };
        if let Some(o) = self.cur() { o.mark() }
        self.set_paint(at, p)
    }
    fn color_box(&self, a: R) -> R { r(a.right() - RW - 10. - 232., a.y + 60., 222., 372.) }
    fn colors(&mut self, ui: &mut Ui, a: R) {
        let th = ui.cx.th.clone();
        let Some((at, mut stop, mut hsv, mut al)) = self.color else { return };
        let Some(mut p) = self.paint_at(at) else { self.color = None; return };
        let q = self.color_box(a);
        self.pane(ui, q, 18.);
        let (x, w) = (q.x + 14., q.w - 28.);
        let mut y = q.y + 12.;
        let was = p.clone();
        if matches!(at, At::Fill(_) | At::Stroke(_)) {
            let now = match p.fill { Fill::Linear(..) => 1, Fill::Radial(_) => 2, Fill::Image(..) => 3, _ => 0 };
            if let Some(i) = ui.segmented(hid("ds-kind", 0), r(x, y, w, 26.), &["Solid", "Linear", "Radial"], now, false) { if i != now { self.kind_of_fill(i); self.color = Some((at, 0, hsv, al)); return } }
            y += 36.
        }
        let mut first = false;
        if let Fill::Linear(s, _) | Fill::Radial(s) = &mut p.fill {
            // ---- the stops
            let b = r(x + 7., y, w - 14., 18.);
            for i in 0..36 { let t = i as f32 / 35.; ui.c.rect(r(b.x + b.w * i as f32 / 36., b.y, b.w / 36. + 0.8, b.h), col(at_stop(s, t))) }
            ui.c.stroke(b, 3., 0.6, th.text.a(0.25));
            stop = stop.min(s.len() - 1);
            let mut hit = false;
            for i in 0..s.len() {
                let c = R::center(b.x + b.w * s[i].0, b.cy(), 15., 24.);
                let id = hid("ds-stop", i);
                let o = ui.click(id, c);
                hit |= o.hover;
                if o.down { stop = i; let c = s[i].1; hsv = to_hsv(col(c)); al = c[3] as f32 / 255.; first = true }
                if ui.m.active == id && ui.i.down { s[i].0 = ((ui.i.mouse.0 - b.x) / b.w).clamp(0., 1.) }
                ui.c.rr(c, 5., Col::WHITE);
                ui.c.rr(c.inset(2.5), 3., { let k = s[i].1; Col(k[0], k[1], k[2], 255) });
                ui.c.stroke(c, 5., if i == stop { 1.8 } else { 0.7 }, if i == stop { th.accent } else { Col::BLACK.a(0.3) })
            }
            let o = ui.click(hid("ds-strip", 0), b);
            if o.down && !hit && s.len() < 12 { let t = ((ui.i.mouse.0 - b.x) / b.w).clamp(0., 1.); let c = at_stop(s, t); s.push((t, c)); stop = s.len() - 1; hsv = to_hsv(col(c)); al = c[3] as f32 / 255.; first = true }
            if ui.key(Key::Del) || ui.key(Key::Back) && ui.m.focus == 0 { if s.len() > 2 { s.remove(stop); stop = 0 } }
            y += 30.;
            if let Fill::Linear(_, g) = &mut p.fill { let mut k = *g / 360.; ui.c.text(r(x, y, 50., 22.), "Angle", F(11.6, REG), th.text2, Al::L); if ui.slider(hid("ds-angle", 0), r(x + 50., y, w - 90., 22.), &mut k) { *g = (k * 72.).round() * 5. } ui.c.text(r(x + w - 38., y, 38., 22.), &format!("{g:.0}°"), F(11.6, REG), th.text, Al::Rt); y += 26. }
        }
        if let Fill::Image(_, f) = &mut p.fill { if let Some(i) = ui.segmented(hid("ds-fit", 0), r(x, y, w, 26.), &["Fill", "Fit", "Stretch", "Tile"], *f as usize, false) { *f = i as u8 } y += 40. } else {
            let hue = (hsv[0] * 360.) as u32;
            if self.mixer.as_ref().is_none_or(|m| m.0 != hue) {
                let (mw, mh) = (64u32, 44u32);
                let b = (0..mw * mh).flat_map(|i| { let c = from_hsv([hue as f32 / 360., (i % mw) as f32 / (mw - 1) as f32, 1. - (i / mw) as f32 / (mh - 1) as f32]); [c.0, c.1, c.2, 255] }).collect();
                self.mixer = Some((hue, Arc::new(Pixmap::from_vec(b, tiny_skia::IntSize::from_wh(mw, mh).unwrap()).unwrap())))
            }
            let m = ui.i.mouse;
            let s = r(x, y, w, 132.);
            ui.c.image_rr(&self.mixer.as_ref().unwrap().1, s, 10., 1.);
            let id = hid("ds-sv", 0);
            let mut new = false;
            let o = ui.click(id, s);
            first |= o.down;
            if o.down || ui.m.active == id && ui.i.down { hsv[1] = ((m.0 - s.x) / s.w).clamp(0., 1.); hsv[2] = 1. - ((m.1 - s.y) / s.h).clamp(0., 1.); new = true }
            let k = ((s.x + hsv[1] * s.w).clamp(s.x + 7., s.right() - 7.), (s.y + (1. - hsv[2]) * s.h).clamp(s.y + 7., s.bottom() - 7.));
            ui.c.circle(k.0, k.1, 8., Col::WHITE);
            ui.c.circle(k.0, k.1, 6., from_hsv(hsv));
            y += 143.;
            for i in 0..2 {
                let b = r(x, y, w, 13.);
                let id = hid("ds-hue", i);
                let o = ui.click(id, b.inset(-3.));
                first |= o.down;
                if i == 0 { ui.c.image_rr(&self.hues, b, 6.5, 1.) } else {
                    for n in 0..(b.w / 6.5) as i32 { for z in 0..2 { if (n + z) % 2 == 0 { ui.c.rect(r(b.x + n as f32 * 6.5, b.y + z as f32 * 6.5, 6.5, 6.5), th.text.a(0.16)) } } }
                    let c = from_hsv(hsv);
                    for n in 0..24 { ui.c.rect(r(b.x + b.w * n as f32 / 24., b.y, b.w / 24. + 0.6, b.h), c.a(n as f32 / 23.)) }
                }
                if o.down || ui.m.active == id && ui.i.down { let v = ((m.0 - b.x) / b.w).clamp(0., 1.); if i == 0 { hsv[0] = v.min(0.999) } else { al = v } new = true }
                let kx = b.x + b.w * if i == 0 { hsv[0] } else { al };
                ui.c.circle(kx.clamp(b.x + 6., b.right() - 6.), b.cy(), 8., Col::WHITE);
                ui.c.circle(kx.clamp(b.x + 6., b.right() - 6.), b.cy(), 6., if i == 0 { from_hsv([hsv[0], 1., 1.]) } else { from_hsv(hsv) });
                y += 22.
            }
            let c = from_hsv(hsv);
            let mut c = [c.0, c.1, c.2, (al * 255.) as u8];
            let id = hid("ds-hex", 0);
            let mut s = if ui.m.focus == id { self.edit.1.clone() } else { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) };
            let b = r(x, y + 2., 96., 26.);
            ui.c.rr(b, 8., th.text.a(0.07));
            let (ch, _) = ui.field(id, b, &mut s, "", F(12.3, REG), true);
            if ui.m.focus == id { self.edit = (id, s.clone()) }
            if ch { if let Some(k) = hex(&format!("#{}", s.trim_start_matches('#'))) { hsv = to_hsv(k); c = [k.0, k.1, k.2, c[3]]; new = true; first = true } }
            ui.c.text(r(x + 104., y + 2., 60., 26.), &format!("{:.0} %", al * 100.), F(12., REG), th.text2, Al::L);
            if new { match &mut p.fill { Fill::Solid(k) => *k = c, Fill::Linear(s, _) | Fill::Radial(s) => if let Some(k) = s.get_mut(stop) { k.1 = c }, _ => {} } }
        }
        let x = R::center(q.right() - 20., q.bottom() - 20., 24., 24.);
        if Self::small(ui, hid("ds-cx", 0), x, "check", false) || ui.key(Key::Esc) || ui.key(Key::Enter) && ui.m.focus == 0 { self.color = None; return }
        if first { if let Some(o) = self.cur() { o.mark() } }
        if p != was { self.set_paint(at, p) }
        self.color = Some((at, stop, hsv, al));
        // a click beside it closes it
        if ui.i.pressed && !q.has(ui.i.mouse) && !(self.right && r(a.right() - RW - 10., a.y, RW + 10., a.h).has(ui.i.mouse)) { self.color = None }
    }
    /// What a developer needs: the same thing in words.
    fn dev(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let t = self.tab.unwrap();
        let mut y = self.top(ui, q);
        let (x, w) = (q.x + 14., q.w - 28.);
        let Some(n) = self.open[t].one().cloned() else { ui.c.para(r(x, y + 16., w, 60.), "Choose something to see its size, its colors and its code.", F(12.3, REG), th.text2, 17., 3, Al::L); return };
        Self::title(ui, q, y, &fit(&label(&n), F(12.3, SEMI), 150., false), false);
        y += 36.;
        let c = dz::css(&n);
        let lines: Vec<String> = c.lines().flat_map(|l| wrap(l, F(11.5, REG), w - 20., 6)).collect();
        let h = (lines.len() as f32 * 17. + 18.).min(q.bottom() - y - 90.);
        let b = r(x, y, w, h);
        ui.c.rr(b, 10., th.text.a(0.07));
        ui.clip_push(b);
        for (i, l) in lines.iter().enumerate() {
            let yy = b.y + 9. + i as f32 * 17.;
            if let Some((k, v)) = l.split_once(':') { let kw = ui.c.text(r(b.x + 10., yy, w, 17.), &format!("{k}:"), F(11.5, REG), th.accent, Al::L); ui.c.text(r(b.x + 10. + kw, yy, w - 20. - kw, 17.), v, F(11.5, REG), th.text, Al::L); } else { ui.c.text(r(b.x + 10., yy, w - 20., 17.), l, F(11.5, REG), th.text, Al::L); }
        }
        ui.clip_pop();
        y = b.bottom() + 12.;
        if ui.button(hid("ds-css", 0), r(x, y, (w - 8.) / 2., 28.), "Copy CSS", true) { ui.cx.send(Cmd::CopyText(c)); self.say("CSS copied") }
        if ui.button(hid("ds-svg", 0), r(x + (w + 8.) / 2., y, (w - 8.) / 2., 28.), "Copy SVG", false) { if let Some(s) = dz::svg(&self.open[t].d, self.open[t].page, Some(n.id)) { ui.cx.send(Cmd::CopyText(s)); self.say("SVG copied") } }
    }
}
type Lens2 = crate::gfx::Glass;
/// The color of a gradient at a place.
fn at_stop(s: &[(f32, Rgba)], t: f32) -> Rgba {
    let mut l = s.to_vec();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    if t <= l[0].0 { return l[0].1 }
    for w in l.windows(2) { if t <= w[1].0 { let k = (t - w[0].0) / (w[1].0 - w[0].0).max(1e-4); let mut c = [0; 4]; for i in 0..4 { c[i] = (w[0].1[i] as f32 * (1. - k) + w[1].1[i] as f32 * k) as u8 } return c } }
    l.last().unwrap().1
}
