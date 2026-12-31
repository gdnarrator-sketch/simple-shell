//! Shortcuts: several steps with one click, a key, at a time, or when something happens.
use super::*;
use crate::ways::{ideas, steps, sym, time, Recipe, Step, When, DAYS, DOING, SYMS};

pub struct Short {
    open: Option<u64>,
    ideas: bool,
    find: String,
    look: bool,
    /// The step that is held, and how far from its middle
    held: Option<(usize, f32)>,
    clock: String,
    seen: Option<(u64, usize)>,
}
impl Short {
    pub fn new(what: &str) -> Short { Short { open: what.strip_prefix("show:").and_then(|x| x.parse().ok()), ideas: false, find: String::new(), look: false, held: None, clock: String::new(), seen: None } }
    fn add(&mut self, ui: &mut Ui, mut n: Recipe) { n.id = id(); self.open = Some(n.id); self.ideas = false; ui.cx.cfg.recipes.push(n); ui.cx.send(Cmd::ConfigChanged) }
}
fn tile(ui: &mut Ui, b: R, k: f32, hue: u32) {
    let c = rgb(hue);
    ui.c.shadow(b, k, 9., 3., Col::BLACK.a(0.16));
    ui.c.rr_grad(b, k, c.mix(Col::WHITE, 0.20), c.mix(Col::BLACK, 0.06), false);
    ui.c.stroke(b, k, 0.8, Col::WHITE.a(0.20))
}
fn when_said(w: &When, h24: bool) -> String {
    match w {
        When::Asked => String::new(),
        When::Time(m, d) => format!("{}{}", time(*m, h24), match d { 127 => " every day".into(), 31 => " on weekdays".into(), 96 => " on weekends".into(), d => format!(", {}", ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].iter().enumerate().filter(|x| d & (1 << x.0) != 0).map(|x| *x.1).collect::<Vec<_>>().join(" ")) }),
        When::Login => "When I sign in".into(),
        When::App(_, n) => format!("When {} opens", if n.is_empty() { "an app" } else { n }),
        When::Focus(n) => format!("When {} starts", if n.is_empty() { "a Focus" } else { n }),
    }
}
/// What a step says in the list of an idea.
fn step_said(s: &Step) -> String { let k = &steps()[s.kind()]; match s { Step::App(_, n, _) if !n.is_empty() => format!("Open {n}"), Step::Focus(n) if !n.is_empty() => format!("Turn on {n}"), Step::Volume(v) => format!("Volume {v}%"), Step::Wait(n) => format!("Wait {}", secs(*n)), _ => k.0.into() } }
fn secs(n: u16) -> String { if n >= 60 && n % 60 == 0 { format!("{} min", n / 60) } else { format!("{n} s") } }

impl Tool for Short {
    fn act(&mut self, cx: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        if k == "show" { self.open = v.parse().ok(); self.ideas = false; return }
        if k == "drop" { cx.cfg.recipes.retain(|r| r.id.to_string() != v); self.open = None; return cx.send(Cmd::ConfigChanged) }
        if k == "twin" { if let Some(mut r) = cx.cfg.recipes.iter().find(|r| r.id.to_string() == v).cloned() { r.id = id(); r.name += " Copy"; r.key = None; cx.cfg.recipes.push(r); cx.send(Cmd::ConfigChanged) } return }
        let Some(r) = self.open.and_then(|o| cx.cfg.recipes.iter_mut().find(|r| r.id == o)) else { return };
        let (n, x) = v.split_once(':').unwrap_or((v, ""));
        let i: usize = n.parse().unwrap_or(usize::MAX);
        match k {
            "app" => if let (Some(s), Some((key, name))) = (r.steps.get_mut(i), x.split_once('\t')) { *s = Step::App(key.into(), name.into(), String::new()) },
            "focus" => if let Some(s) = r.steps.get_mut(i) { *s = Step::Focus(x.into()) },
            "set" => if let Some(s) = r.steps.get_mut(i) { *s = Step::Set(x.into()) },
            "when" => r.when = match n { "time" => When::Time(480, 127), "login" => When::Login, "app" => When::App(String::new(), String::new()), "focus" => When::Focus(String::new()), _ => When::Asked },
            "onapp" => if let Some((key, name)) = v.split_once('\t') { r.when = When::App(key.into(), name.into()) },
            "onfocus" => r.when = When::Focus(v.into()),
            "key" => { let c = v.chars().next(); r.key = c; let me = r.id; for o in cx.cfg.recipes.iter_mut().filter(|o| o.id != me && c.is_some() && o.key == c) { o.key = None } }
            _ => return,
        }
        cx.send(Cmd::ConfigChanged)
    }
    fn fresh(&mut self) -> bool { let n = *DOING.lock().unwrap(); if n != self.seen { self.seen = n; true } else { false } }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let q = k.q;
        super::top(ui, q, k.bar);
        if let Some(i) = self.open.and_then(|o| ui.cx.cfg.recipes.iter().position(|r| r.id == o)) { return self.edit(ui, k, i) }
        let mut x = q.right() - k.right - 12.;
        if super::group(ui, &mut x, k.cy, "sc-new", &[("plus", true)]).is_some() { self.add(ui, Recipe { name: "New Shortcut".into(), sym: "zap".into(), hue: 0x5e5ce6, ..Default::default() }); return }
        if !self.ideas { super::search(ui, &mut x, k.cy, hid("sc-find", 0), &mut self.find, 190.); }
        let sx = q.x + k.left.max(16.) + 4.;
        if let Some(n) = ui.segmented(hid("sc-tab", 0), r(sx, k.cy - 14., 216., 28.), &["My Shortcuts", "Ideas"], self.ideas as usize, false) { self.ideas = n == 1 }
        let v = r(q.x, q.y + k.bar, q.w, q.h - k.bar);
        let l: Vec<Recipe> = if self.ideas { ideas() } else { let f = self.find.to_lowercase(); ui.cx.cfg.recipes.iter().filter(|r| f.is_empty() || r.name.to_lowercase().contains(&f)).cloned().collect() };
        if l.is_empty() {
            super::empty(ui, v, if self.find.is_empty() { "No Shortcuts Yet" } else { "Nothing Found" }, if self.find.is_empty() { "A shortcut does several things with one click: open what you need, start a Focus, set the volume." } else { "" });
            if self.find.is_empty() && ui.button(hid("sc-look", 0), R::center(v.cx(), v.cy() + 62., 130., 28.), "Look at Ideas", true) { self.ideas = true }
            return
        }
        let cols = ((v.w - 32.) / 214.).floor().max(1.);
        let (w, h) = ((v.w - 48. - (cols - 1.) * 14.) / cols, if self.ideas { 164. } else { 124. });
        let all = 24. + (l.len() as f32 / cols).ceil() * (h + 14.);
        let off = ui.scroll_begin(hid("sc-l", self.ideas as usize), v, all);
        let doing = *DOING.lock().unwrap();
        for (n, r0) in l.iter().enumerate() {
            let b = r(v.x + 24. + (n as f32 % cols) * (w + 14.), v.y + 20. - off + (n as f32 / cols).floor() * (h + 14.), w, h);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let go = R::center(b.right() - 25., b.y + 25., 32., 32.);
            let run = ui.click(hid("sc-run", n), go);
            let o = ui.click(hid("sc-card", n), b);
            tile(ui, b, 18., r0.hue);
            if o.hover { ui.c.rr(b, 18., Col::WHITE.a(if o.held { 0.02 } else { 0.07 })) }
            ui.c.sym_w(sym(&r0.sym), b.x + 27., b.y + 27., 25., Col::WHITE, 2.);
            ui.c.circle(go.cx(), go.cy(), 14., Col::WHITE.a(if run.hover { 0.36 } else { 0.22 }));
            let on = doing.is_some_and(|d| d.0 == r0.id && r0.id > 0);
            ui.c.sym_w(if self.ideas { "plus" } else if on { "*square" } else { "*play" }, go.cx() + if self.ideas || on { 0. } else { 1. }, go.cy(), 13., Col::WHITE, 2.6);
            let low = if self.ideas { b.y + 52. } else { b.bottom() - 46. };
            ui.c.text(r(b.x + 15., low, b.w - 30., 20.), &fit(&crate::tongue::own(&r0.name), F(15., SEMI), b.w - 30., false), F(15., SEMI), Col::WHITE, Al::L);
            if self.ideas {
                ui.c.para(r(b.x + 15., low + 24., b.w - 30., 16.5), &r0.steps.iter().map(step_said).collect::<Vec<_>>().join(", then "), F(12., REG), Col::WHITE.a(0.88), 16.5, 4, Al::L);
            } else {
                let mut s = when_said(&r0.when, ui.cx.cfg.clock_24h);
                if s.is_empty() { s = format!("{} step{}", r0.steps.len(), if r0.steps.len() == 1 { "" } else { "s" }) }
                if let Some(c) = r0.key { s += &format!("  ·  Ctrl Alt {c}") }
                ui.c.text(r(b.x + 15., low + 20., b.w - 30., 17.), &fit(&s, F(12., REG), b.w - 30., false), F(12., REG), Col::WHITE.a(0.88), Al::L);
            }
            if o.right && !self.ideas {
                super::here(ui, vec![Item::new("Run", Cmd::App("recipe".into(), r0.id.to_string())).i("play"), Item::new("Edit", super::todo("shortcuts", &format!("show:{}", r0.id))).i("pencil"), Item::new("Duplicate", super::todo("shortcuts", &format!("twin:{}", r0.id))).i("copy"), Item::sep(), Item::new("Delete", super::todo("shortcuts", &format!("drop:{}", r0.id))).i("trash-2")])
            }
            if self.ideas { if run.clicked || o.clicked { self.add(ui, r0.clone()); break } }
            else if run.clicked { ui.cx.send(Cmd::App("recipe".into(), r0.id.to_string())) }
            else if o.clicked { self.open = Some(r0.id) }
        }
        ui.scroll_end(hid("sc-l", self.ideas as usize), v, all);

    }
}
impl Short {
    fn edit(&mut self, ui: &mut Ui, k: &Kit, i: usize) {
        let th = ui.cx.th.clone();
        let q = k.q;
        let was = ui.cx.cfg.recipes[i].clone();
        let mut me = was.clone();
        // ---- the bar: back, its picture and name, and the button that runs it
        let mut x = q.x + k.left.max(12.);
        if window::back(ui, hid("sc-back", 0), x + 18., k.cy) { self.open = None; self.look = false; return }
        x += 48.;
        let t = R::center(x + 15., k.cy, 30., 30.);
        if ui.click(hid("sc-look", 1), t).clicked { self.look = !self.look }
        tile(ui, t, 9., me.hue);
        ui.c.sym_w(sym(&me.sym), t.cx(), t.cy(), 17., Col::WHITE, 2.1);
        ui.field(hid("sc-name", i), r(x + 38., k.cy - 15., 280., 30.), &mut me.name, "Name", F(14.4, SEMI), true);
        let doing = DOING.lock().unwrap().filter(|d| d.0 == me.id);
        let go = r(q.right() - k.right - 100., k.cy - 15., 86., 30.);
        let o = ui.click(hid("sc-go", 0), go);
        let can = !me.steps.is_empty();
        ui.c.rr(go, 15., if can { th.accent.mix(Col::BLACK, if o.held { 0.16 } else { 0. }) } else { th.text.a(0.10) });
        ui.c.sym_w(if doing.is_some() { "*square" } else { "*play" }, go.x + 22., go.cy(), 12., if can { Col::WHITE } else { th.text3 }, 2.4);
        ui.c.text(r(go.x + 33., go.y, 50., go.h), if doing.is_some() { "Stop" } else { "Run" }, F(13., SEMI), if can { Col::WHITE } else { th.text3 }, Al::L);
        if o.clicked && can { ui.cx.send(Cmd::App("recipe".into(), if doing.is_some() { "stop".into() } else { me.id.to_string() })) }
        // ---- the steps there are, on the right
        let v = r(q.x, q.y + k.bar, q.w, q.h - k.bar);
        let lw = 236.;
        let lib = r(v.right() - lw, v.y, lw, v.h);
        ui.c.rect(lib, th.text.a(0.025));
        ui.c.rect(r(lib.x, lib.y, 0.7, lib.h), th.sep);
        super::heading(ui, lib.x + 18., lib.y + 12., lw, "Add a Step");
        let kinds = steps();
        let lv = r(lib.x, lib.y + 36., lib.w, lib.h - 36.);
        let off = ui.scroll_begin(hid("sc-lib", 0), lv, kinds.len() as f32 * 34. + 14.);
        for (n, s) in kinds.iter().enumerate() {
            let b = r(lv.x + 10., lv.y + n as f32 * 34. - off, lv.w - 20., 32.);
            let o = ui.click(hid("sc-add", n), b);
            if o.hover { ui.c.rr(b, 8., th.text.a(0.06)) }
            let t = R::center(b.x + 17., b.cy(), 22., 22.);
            ui.c.rr(t, 6., rgb(s.2));
            ui.c.sym_w(s.1, t.cx(), t.cy(), 13.4, Col::WHITE, 2.2);
            ui.c.text(r(b.x + 36., b.y, b.w - 60., b.h), s.0, F(12.8, REG), th.text, Al::L);
            if o.hover { ui.c.sym_w("plus", b.right() - 13., b.cy(), 13., th.text2, 2.4) }
            if o.clicked && me.steps.len() < 60 { me.steps.push(s.4.clone()) }
        }
        ui.scroll_end(hid("sc-lib", 0), lv, kinds.len() as f32 * 34. + 14.);
        // ---- when it runs, along the bottom
        let foot = r(v.x, v.bottom() - 58., v.w - lw, 58.);
        ui.c.rect(r(foot.x, foot.y, foot.w, 0.7), th.sep);
        self.when(ui, foot, &mut me);
        // ---- its steps, one under the other on a line
        let m = r(v.x, v.y, v.w - lw, v.h - 58.);
        if me.steps.is_empty() { super::empty(ui, m, "No Steps Yet", "Choose what it should do on the right. The steps run from top to bottom.") }
        const H: f32 = 58.;
        let all = me.steps.len() as f32 * H + 36.;
        let off = ui.scroll_begin(hid("sc-steps", i), m, all);
        let top = m.y + 20. - off;
        if me.steps.len() > 1 { ui.c.rect(r(m.x + 45., top + 20., 2., (me.steps.len() - 1) as f32 * H), th.text.a(0.12)) }
        let (mut gone, mut swap) = (None, None);
        for n in 0..me.steps.len() {
            let mut b = r(m.x + 24., top + n as f32 * H, m.w - 48., H - 12.);
            if let Some((h, d)) = self.held.filter(|h| h.0 == n) {
                b.y = (ui.i.mouse.1 - d).clamp(top - 10., top + (me.steps.len() - 1) as f32 * H + 10.);
                let to = (((b.y - top) / H).round().max(0.) as usize).min(me.steps.len() - 1);
                if to != h { swap = Some((h, to)) }
            }
            let held = self.held.is_some_and(|h| h.0 == n);
            let kind = &kinds[me.steps[n].kind()];
            let g = ui.click(hid("sc-hold", n), r(b.right() - 62., b.y, 26., b.h));
            if g.held && self.held.is_none() { self.held = Some((n, ui.i.mouse.1 - b.y)) }
            let on = doing.is_some_and(|d| d.1 == n);
            ui.c.shadow(b, 12., if held { 16. } else { 6. }, if held { 6. } else { 1.5 }, Col::BLACK.a(if held { 0.22 } else { 0.08 }));
            ui.c.rr(b, 12., if th.dark { th.win.mix(Col::WHITE, if held { 0.16 } else { 0.08 }).a(1.) } else { Col::WHITE });
            if on { ui.c.stroke(b, 12., 2., th.accent) }
            let t = R::center(b.x + 22., b.cy(), 27., 27.);
            ui.c.rr(t, 8., rgb(kind.2));
            ui.c.sym_w(kind.1, t.cx(), t.cy(), 16., Col::WHITE, 2.1);
            ui.c.text(r(b.x + 46., b.y, 190., b.h), kind.0, F(13.4, MED), th.text, Al::L);
            let at = b.x + 54. + measure(kind.0, F(13.4, MED));
            let end = b.right() - 70.;
            let c = b.cy();
            match me.steps[n].clone() {
                Step::App(_, name, _) => { let l = ui.cx.sys.known.clone(); ui.picker(hid("sc-app", n), end, c, if name.is_empty() { "Choose App" } else { &name }, || l.into_iter().map(|(k, a)| Item::new(&a, super::todo("shortcuts", &format!("app:{n}:{k}\t{a}")))).collect()) }
                Step::Focus(f) if !f.is_empty() => { let l = ui.cx.cfg.focuses.clone(); let l = if l.is_empty() { crate::ways::first() } else { l }; ui.picker(hid("sc-foc", n), end, c, &f, || l.iter().map(|m| Item::new(&m.name, super::todo("shortcuts", &format!("focus:{n}:{}", m.name))).on(m.name == f)).collect()) }
                Step::Set(s) => { let l = ui.cx.cfg.sets.clone(); ui.picker(hid("sc-set", n), end, c, if s.is_empty() { "Choose" } else { &s }, || if l.is_empty() { vec![Item::new("Save a set of windows first", Cmd::Settings("Windows & Hot Corners".into()))] } else { l.iter().map(|m| Item::new(&m.name, super::todo("shortcuts", &format!("set:{n}:{}", m.name))).on(m.name == s)).collect() }) }
                Step::Volume(p) => { let mut f = p as f32 / 100.; if ui.slider(hid("sc-vol", n), r(end - 170., b.y, 130., b.h), &mut f) { me.steps[n] = Step::Volume((f * 100.).round() as u8) } ui.c.text(r(end - 36., b.y, 36., b.h), &format!("{p}%"), F(12.4, REG), th.text2, Al::Rt); }
                Step::Awake(a) => { if ui.toggle(hid("sc-aw", n), end, c, a) { me.steps[n] = Step::Awake(!a) } }
                s => if let Some(mut t) = s.text() {
                    let w = if matches!(s, Step::Wait(_)) { 70. } else { (end - at).max(80.) };
                    let e = r(end - w, c - 14., w, 28.);
                    ui.c.rr(e, 7., th.ctl);
                    if ui.field(hid("sc-text", n * 100 + i), e, &mut t, kind.3, F(13., REG), true).0 { me.steps[n].put(&t) }
                    if matches!(s, Step::Wait(_)) { ui.c.text(r(e.x - 66., b.y, 58., b.h), "Seconds", F(12.4, REG), th.text2, Al::Rt); }
                },
            }
            ui.c.sym_w("menu", b.right() - 49., c, 14., th.text3, 2.);
            let xx = R::center(b.right() - 20., c, 26., 26.);
            let d = ui.click(hid("sc-del", n), xx);
            ui.c.sym_w("x", xx.cx(), xx.cy(), 14., if d.hover { th.text } else { th.text3 }, 2.2);
            if d.clicked { gone = Some(n) }
        }
        ui.scroll_end(hid("sc-steps", i), m, all);
        if let Some(n) = gone { me.steps.remove(n); }
        if let Some((a, b)) = swap { let s = me.steps.remove(a); me.steps.insert(b, s); if let Some(h) = &mut self.held { h.0 = b } }
        if !ui.i.down { self.held = None }
        // ---- its picture and color
        if self.look {
            let p = r(t.x - 6., k.q.y + k.bar - 2., 268., 176.);
            ui.c.shadow(p, 14., 22., 8., Col::BLACK.a(0.28));
            ui.c.rr(p, 14., if th.dark { rgb(0x2c2c30) } else { Col::WHITE });
            for (n, s) in SYMS.iter().enumerate() {
                let c = R::center(p.x + 27. + (n % 8) as f32 * 30.5, p.y + 26. + (n / 8) as f32 * 33., 28., 28.);
                let o = ui.click(hid("sc-sym", n), c);
                if me.sym == *s || o.hover { ui.c.rr(c, 8., th.text.a(if me.sym == *s { 0.14 } else { 0.06 })) }
                ui.c.sym_w(s, c.cx(), c.cy(), 17., th.text, 1.9);
                if o.clicked { me.sym = s.to_string() }
            }
            for (n, h) in [0xff453a, 0xff9f0a, 0xffc400, 0x30d158, 0x30b0c7, 0x0a84ff, 0x5e5ce6, 0xff375f].iter().enumerate() {
                let c = R::center(p.x + 27. + n as f32 * 30.5, p.bottom() - 28., 26., 26.);
                if ui.click(hid("sc-hue", n), c).clicked { me.hue = *h }
                ui.c.circle(c.cx(), c.cy(), 9.5, rgb(*h));
                if me.hue == *h { ui.c.ring(c.cx(), c.cy(), 12.2, 1.8, rgb(*h)) }
            }
            if ui.i.pressed && !p.has(ui.i.mouse) && !t.has(ui.i.mouse) { self.look = false }
        }
        if me != was { ui.cx.cfg.recipes[i] = me; ui.cx.send(Cmd::ConfigChanged) }
    }
    fn when(&mut self, ui: &mut Ui, b: R, me: &mut Recipe) {
        let th = ui.cx.th.clone();
        let c = b.cy();
        ui.c.text(r(b.x + 24., b.y, 60., b.h), "Runs", F(13., REG), th.text2, Al::L);
        let l = [("asked", "When I click it"), ("time", "At a time"), ("login", "When I sign in"), ("app", "When an app opens"), ("focus", "When a Focus starts")];
        let at = match me.when { When::Asked => 0, When::Time(..) => 1, When::Login => 2, When::App(..) => 3, When::Focus(_) => 4 };
        let w = measure(l[at].1, F(13., REG)) + 38.;
        ui.picker(hid("sc-when", 0), b.x + 62. + w, c, l[at].1, || l.iter().enumerate().map(|(n, x)| Item::new(x.1, super::todo("shortcuts", &format!("when:{}", x.0))).on(n == at)).collect());
        let x = b.x + 76. + w;
        match me.when.clone() {
            When::Time(m, d) => {
                let id_ = hid("sc-time", 0);
                if ui.m.focus != id_ { self.clock = time(m, ui.cx.cfg.clock_24h) }
                let e = r(x, c - 14., 76., 28.);
                ui.c.rr(e, 7., th.ctl);
                let mut s = std::mem::take(&mut self.clock);
                ui.field(id_, e, &mut s, "", F(13., REG), true);
                if let Some(t) = crate::ways::read_time(&s).filter(|_| ui.m.focus == id_) { me.when = When::Time(t, d) }
                self.clock = s;
                for (n, a) in DAYS.iter().enumerate() {
                    let k = R::center(x + 96. + n as f32 * 25., c, 22., 22.);
                    let on = d & (1 << n) != 0;
                    if ui.click(hid("sc-day", n), k).clicked { me.when = When::Time(m, d ^ (1 << n)) }
                    ui.c.circle(k.cx(), k.cy(), 11., if on { th.accent } else { th.text.a(0.08) });
                    ui.c.text(k, a, F(10.8, SEMI), if on { Col::WHITE } else { th.text2 }, Al::C);
                }
            }
            When::App(_, n) => { let l = ui.cx.sys.known.clone(); let t = if n.is_empty() { "Choose App".to_string() } else { n }; ui.picker(hid("sc-wapp", 0), x + measure(&t, F(13., REG)) + 38., c, &t, || l.into_iter().map(|(k, a)| Item::new(&a, super::todo("shortcuts", &format!("onapp:{k}\t{a}")))).collect()) }
            When::Focus(n) => { let l = ui.cx.cfg.focuses.clone(); let t = if n.is_empty() { "Choose Focus".to_string() } else { n }; ui.picker(hid("sc-wfoc", 0), x + measure(&t, F(13., REG)) + 38., c, &t, || l.iter().map(|m| Item::new(&m.name, super::todo("shortcuts", &format!("onfocus:{}", m.name)))).collect()) }
            _ => {}
        }
        // a key of its own
        let t = me.key.map_or("No key".to_string(), |k| format!("Ctrl Alt {k}"));
        ui.picker(hid("sc-key", 0), b.right() - 20., c, &t, || std::iter::once(Item::new("No key", super::todo("shortcuts", "key:")).on(me.key.is_none())).chain(('1'..='9').chain('A'..='Z').filter(|k| !"QV".contains(*k)).map(|k| Item::new(&format!("Ctrl Alt {k}"), super::todo("shortcuts", &format!("key:{k}"))).on(me.key == Some(k)))).collect());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::suite::rig::Rig;
    #[test]
    fn steps_are_added_moved_and_taken_away() {
        let mut g = Rig::new(940., 640.);
        let mut t = Short::new("");
        g.frame(&mut t);
        g.click(&mut t, (910., 26.)); // plus
        assert_eq!(g.cx.cfg.recipes.len(), 1);
        g.frame(&mut t);
        let row = |n: usize| (780., 52. + 36. + n as f32 * 34. + 16.);
        g.click(&mut t, row(1));
        g.click(&mut t, row(5));
        g.click(&mut t, row(7));
        let kinds = |g: &Rig| g.cx.cfg.recipes[0].steps.iter().map(|s| s.kind()).collect::<Vec<_>>();
        assert_eq!(kinds(&g), [1, 5, 7]);
        // the handle of the last one, up to the first
        let hold = |n: usize| (940. - 236. - 24. - 49., 72. + n as f32 * 58. + 23.);
        g.drag(&mut t, hold(2), hold(0));
        assert_eq!(kinds(&g), [7, 1, 5]);
        let x = hold(1);
        g.click(&mut t, (x.0 + 29., x.1));
        assert_eq!(kinds(&g), [7, 5]);
        t.act(&mut g.cx, "when:time");
        t.act(&mut g.cx, "key:W");
        assert_eq!((g.cx.cfg.recipes[0].when.clone(), g.cx.cfg.recipes[0].key), (When::Time(480, 127), Some('W')))
    }
}
