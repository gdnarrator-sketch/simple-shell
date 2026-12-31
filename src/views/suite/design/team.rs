// Working on a design together: every change travels as it is made, and everybody sees where the others are.
struct Team {
    room: crate::room::Room,
    /// What everybody has, as far as this PC knows
    known: BTreeMap<String, serde_json::Value>,
    places: dz::Places,
    /// Records that wait for what they belong in
    late: Vec<(String, serde_json::Value)>,
    people: Vec<crate::room::Person>,
    up: usize,
    ready: bool,
    /// Shared from here, not joined
    own: bool,
    sent: u64,
    when: std::time::Instant,
    pics: HashSet<String>,
    news: std::sync::atomic::AtomicBool,
}
use std::collections::{BTreeMap, HashSet};
impl Team {
    fn new(code: &str, me: &str) -> Option<Team> {
        let room = crate::room::Room::join(code, if me.is_empty() { "Somebody" } else { me }, || if let Some(w) = crate::views::terminal::WAKE.get() { w() })?;
        Some(Team::with(room))
    }
    fn with(room: crate::room::Room) -> Team { Team { room, known: BTreeMap::new(), places: Default::default(), late: vec![], people: vec![], up: 0, ready: false, own: false, sent: 0, when: std::time::Instant::now(), pics: HashSet::new(), news: Default::default() } }
    fn news(&self) -> bool { let i = self.room.inbox.lock().unwrap(); !i.recs.is_empty() || !i.files.is_empty() || i.people != self.people || i.up != self.up || i.ready != self.ready || self.news.swap(false, std::sync::atomic::Ordering::Relaxed) }
}
/// Numbers of their own for everybody, so that two new shapes never share one.
fn far() -> u64 { u64::from_le_bytes({ let mut b = [0; 8]; b[..5].copy_from_slice(&crate::sender::crypt::random::<5>()); b }) << 12 }
/// The color somebody is seen in.
fn tone(h: u32) -> Col { from_hsv([h as f32 / 360., 0.72, 0.86]) }
impl Design {
    /// Takes in what others did, and sends on what was done here.
    fn sync(&mut self, ui: &mut Ui) {
        self.me = if ui.cx.cfg.user_name.is_empty() { ui.cx.sys.host.user.clone() } else { ui.cx.cfg.user_name.clone() };
        let (m, cur) = (ui.i.mouse, self.tab);
        let spot = cur.filter(|t| *t < self.open.len() && self.area.w > 0.).map(|_| self.to_page(m));
        // a hand that is in the middle of something finishes first
        let busy = self.grab.is_some();
        for (i, o) in self.open.iter_mut().enumerate() {
            let Some(t) = &mut o.team else { continue };
            ui.m.blink = true;
            ui.m.pace = ui.m.pace.min(0.10);
            let (recs, files) = { let mut b = t.room.inbox.lock().unwrap(); t.people = b.people.clone(); t.up = b.up; t.ready = b.ready; if busy { (vec![], std::mem::take(&mut b.files)) } else { (std::mem::take(&mut b.recs), std::mem::take(&mut b.files)) } };
            for (n, b) in files { t.pics.insert(n.clone()); if let Some(p) = decode(&b, 8192) { o.d.pics.insert(n, Arc::new(p)); o.rev += 1 } }
            if !recs.is_empty() {
                // a design that was empty here until now takes over the shared one entirely
                if t.known.is_empty() && o.past.is_empty() && o.d.pages.iter().all(|p| p.nodes.is_empty()) { o.d.pages.clear() }
                // what was drawn here a moment ago gets its layer first, or it would slide beneath everything else
                if !o.d.pages.is_empty() { dz::records(&mut o.d, &mut t.places); }
                for (k, v) in &recs { if v.is_null() { t.known.remove(k); } else { t.known.insert(k.clone(), v.clone()); } }
                let mut l = std::mem::take(&mut t.late);
                l.retain(|x| !recs.iter().any(|r| r.0 == x.0));
                l.extend(recs);
                t.late = dz::patch(&mut o.d.pages, &mut o.d.styles, &mut t.places, &l);
                // going back leaves what others did alone
                let mut no = vec![];
                for (p, _) in o.past.iter_mut().chain(&mut o.next) { let mut at = t.places.clone(); dz::patch(p, &mut no, &mut at, &l); if p.is_empty() { p.push(Page::default()) } }
                if o.d.pages.is_empty() { o.d.pages.push(Page::default()) }
                o.page = o.page.min(o.d.pages.len() - 1);
                let pages = &o.d.pages[o.page].nodes;
                o.sel.retain(|s| dz::find(pages, *s).is_some());
                o.rev += 1;
                o.changed = true
            }
            // who came by a code sends nothing before there is something: an empty page would only be in the way
            let blank = !t.own && t.known.is_empty() && o.past.is_empty() && o.d.pages.iter().all(|p| p.nodes.is_empty());
            if t.ready && !blank && t.sent != o.rev && t.when.elapsed().as_millis() > 110 {
                (t.sent, t.when) = (o.rev, std::time::Instant::now());
                if o.past.len() > 40 { o.past.drain(..o.past.len() - 40); }
                let now = dz::records(&mut o.d, &mut t.places);
                let mut l: Vec<_> = now.iter().filter(|(k, v)| t.known.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
                l.extend(t.known.keys().filter(|k| !now.contains_key(*k) && !t.late.iter().any(|x| x.0 == **k)).map(|k| (k.clone(), serde_json::Value::Null)));
                // an empty page never pushes away what others have drawn
                t.known = now;
                t.room.put(l);
                let all = serde_json::to_string(&o.d.pages).unwrap_or_default();
                for (n, p) in &o.d.pics {
                    if t.pics.contains(n) || !all.contains(&format!("\"{n}\"")) { continue }
                    t.pics.insert(n.clone());
                    // photos travel as JPEG, what is partly clear as PNG
                    let solid = p.data().chunks_exact(4).all(|c| c[3] == 255);
                    let q = if p.width().max(p.height()) > 2600 { shrink((**p).clone(), 2600) } else { (**p).clone() };
                    if let Some(b) = if solid { crate::pictures::to_jpeg(&q, 88).ok() } else { q.encode_png().ok() } { t.room.file(n, b) }
                }
            }
            if Some(i) == cur { if let Some(p) = spot { t.room.at(serde_json::json!({"p": o.d.pages[o.page].id, "x": p.0.round(), "y": p.1.round(), "s": o.sel.iter().take(20).collect::<Vec<_>>()})) } }
        }
    }
    /// Three people at work, for pictures of the window.
    fn pose_team(&mut self) {
        let Some(o) = self.cur() else { return };
        let page = { for i in 0..o.d.pages.len() { if o.d.pages[i].id == 0 { o.d.pages[i].id = o.d.id() } } o.d.pages[o.page].id };
        let f = o.nodes()[0].clone();
        let kid = |i: usize| f.kids.get(i).map(|k| k.id).unwrap_or(f.id);
        let l = [("Ada", 330, 0.3, 0.3, kid(1)), ("Noah", 150, 0.8, 0.55, kid(2)), ("Mina", 28, 0.5, 0.85, kid(3))];
        o.team = Some(Team::with(crate::room::Room::posed(l.iter().enumerate().map(|(i, (n, h, x, y, s))| crate::room::Person { who: format!("{i}a{i}"), name: n.to_string(), hue: *h, at: serde_json::json!({"p": page, "x": f.x + f.w * x, "y": f.y + f.h * y, "s": [s]}), seen: None }).collect())))
    }
    fn begin_room(&mut self) {
        let me = self.me.clone();
        let Some(o) = self.cur() else { return };
        o.d.next = far();
        let own = o.d.room.is_none();
        let code = o.d.room.clone().unwrap_or_else(crate::room::new_code);
        o.team = Team::new(&code, &me).map(|t| Team { own, ..t });
        o.d.room = Some(code);
        o.touch()
    }
    fn join(&mut self, code: &str) {
        let code = code.trim().to_string();
        if let Some(i) = self.open.iter().position(|o| o.d.room.as_deref() == Some(&code)) { self.tab = Some(i); return }
        let mut d = Doc::new();
        d.pages[0].nodes.clear();
        self.start(d, "Shared Design", None);
        if let Some(o) = self.cur() { o.d.room = Some(code) }
        self.begin_room();
        self.say("Getting the design…")
    }
    fn part(&mut self) { if let Some(o) = self.cur() { o.team = None; o.d.room = None; o.touch() } self.say("You work on your own copy now") }
    /// The round pictures of those who are here.
    fn faces(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let t = self.tab.unwrap();
        let mut l: Vec<(String, Col)> = vec![(self.me.clone(), th.accent)];
        if let Some(t) = &self.open[t].team { l.extend(t.people.iter().map(|p| (p.name.clone(), tone(p.hue)))) }
        let show = ((q.w - 26.) / 19.).floor().max(1.) as usize;
        for (i, (n, c)) in l.iter().take(show).enumerate().rev() {
            let (x, y) = (q.x + 14. + i as f32 * 19., q.cy());
            ui.c.circle(x, y, 15., if th.dark { rgb(0x2c2c30) } else { rgb(0xeceded) });
            ui.c.circle(x, y, 13., *c);
            ui.c.text(R::center(x, y, 26., 26.), &n.chars().next().unwrap_or('?').to_uppercase().to_string(), F(12.5, SEMI), Col::WHITE, Al::C);
        }
        if l.len() > show { ui.c.text(r(q.x + 14. + show as f32 * 19., q.y, 40., q.h), &format!("+{}", l.len() - show), F(11.5, SEMI), th.text2, Al::L); }
    }
    fn others(&mut self, ui: &mut Ui, a: R) {
        let o = &self.open[self.tab.unwrap()];
        let Some(t) = &o.team else { return };
        let page = o.d.pages[o.page].id;
        for p in t.people.iter().filter(|p| p.at["p"].as_u64() == Some(page)) {
            let c = tone(p.hue);
            for s in p.at["s"].as_array().into_iter().flatten().filter_map(|s| s.as_u64()) { self.outline(ui, s, c, 1.8) }
            let to = self.to_view((p.at["x"].as_f64().unwrap_or(0.) as f32, p.at["y"].as_f64().unwrap_or(0.) as f32));
            // it glides from one word to the next
            let h = u64::from_str_radix(&p.who, 16).unwrap_or(1) as usize;
            let (x, y) = (ui.anim(hid("ds-px", h), to.0, 14.), ui.anim(hid("ds-py", h), to.1, 14.));
            if !a.has((x, y)) { continue }
            let l = [(x, y), (x + 5., y + 15.), (x + 8., y + 9.), (x + 14., y + 6.)];
            ui.c.poly(&l, c);
            ui.c.line(&[l[0], l[1], l[2], l[3], l[0]], 1.3, Col::WHITE);
            let n = fit(&crate::tongue::own(&p.name), F(11., MED), 130., false);
            let b = r(x + 11., y + 15., measure(&n, F(11., MED)) + 14., 19.);
            ui.c.rr(b, 9.5, c);
            ui.c.text(b, &n, F(11., MED), Col::WHITE, Al::C);
        }
    }
    fn share_place(&self, a: R) -> R {
        let n = self.tab.and_then(|t| self.open.get(t)).and_then(|o| o.team.as_ref()).map(|t| t.people.len().min(7));
        r(a.right() - RW - 10. - 316., a.y + 16., 306., n.map_or(176., |n| 190. + n as f32 * 30.))
    }
    fn share_box(&mut self, ui: &mut Ui, a: R) {
        let th = ui.cx.th.clone();
        let q = self.share_place(a);
        self.pane(ui, q, 20.);
        let (x, w) = (q.x + 18., q.w - 36.);
        ui.c.text(r(x, q.y + 14., w, 22.), "Work on It Together", F(15., SEMI), th.text, Al::L);
        let me = self.me.clone();
        let t = self.tab.unwrap();
        let on = self.open[t].team.as_ref().map(|t| (t.room.code.clone(), t.people.clone(), t.up));
        let Some((code, people, up)) = on else {
            ui.c.para(r(x, q.y + 42., w, 70.), "Everybody with the code sees every change as it happens, and can make their own. As many people as you like, and only those with the code can read it.", F(12.2, REG), th.text2, 16.5, 5, Al::L);
            if ui.button(hid("ds-begin", 0), r(x, q.bottom() - 46., w, 30.), "Start Sharing", true) { self.begin_room() }
            return self.share_shut(ui, q, a)
        };
        let s = if up == 0 { "Connecting…".to_string() } else if people.is_empty() { "Connected. Nobody else is here yet.".into() } else { format!("{} here", if people.len() == 1 { "1 other person is".into() } else { format!("{} other people are", people.len()) }) };
        ui.c.circle(x + 4., q.y + 49., 4., if up > 0 { rgb(0x34c759) } else { rgb(0xffb340) });
        ui.c.text(r(x + 15., q.y + 39., w, 20.), &s, F(12.2, REG), th.text2, Al::L);
        let mut y = q.y + 66.;
        for (n, c, own) in std::iter::once((me, th.accent, true)).chain(people.iter().take(7).map(|p| (p.name.clone(), tone(p.hue), false))) {
            ui.c.circle(x + 12., y + 13., 12., c);
            ui.c.text(R::center(x + 12., y + 13., 24., 24.), &n.chars().next().unwrap_or('?').to_uppercase().to_string(), F(11.5, SEMI), Col::WHITE, Al::C);
            ui.c.text(r(x + 33., y, w - 33., 26.), &if own { format!("{n} (you)") } else { n }, F(12.8, REG), th.text, Al::L);
            y += 30.
        }
        y += 6.;
        let b = r(x, y, w - 74., 28.);
        ui.c.rr(b, 9., th.text.a(0.07));
        ui.c.text(r(b.x + 10., b.y, b.w - 18., b.h), &fit(&code, F(11.6, REG), b.w - 20., true), F(11.6, REG), th.text2, Al::L);
        if ui.button(hid("ds-copy", 0), r(b.right() + 6., y, 68., 28.), "Copy", true) { ui.cx.send(Cmd::CopyText(code)); self.say("The code was copied. Give it only to people who may change this design.") }
        y += 38.;
        if ui.button(hid("ds-send", 0), r(x, y, (w - 8.) / 2., 28.), "Open iSender", false) { ui.cx.send(Cmd::App("isender".into(), String::new())) }
        if ui.button(hid("ds-part", 0), r(x + (w + 8.) / 2., y, (w - 8.) / 2., 28.), "Stop Sharing…", false) { ui.cx.send(Cmd::Show(Popup::Alert("Stop sharing this design?".into(), "You keep your own copy. The others go on with theirs, and the code still works for them.".into(), "Stop Sharing".into(), Box::new(todo("design", "stop"))))) }
        self.share_shut(ui, q, a)
    }
    fn share_shut(&mut self, ui: &mut Ui, q: R, a: R) {
        let share = r(a.right() - 90., a.y + 10., 80., 50.);
        if ui.key(Key::Esc) || ui.i.pressed && !q.has(ui.i.mouse) && !share.has(ui.i.mouse) { self.sharing = false }
    }
}
