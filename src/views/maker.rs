//! The Theme Maker: every setting a look is made of, changed by clicking, with a picture of the result beside it.
use super::*;
use crate::custom::{self, Custom, Kind, Knob, KNOBS};
use crate::theme::Theme;
use crate::tweak::{from_hsv, hex, to_hex, to_hsv};
use serde_json::Value;
use std::sync::Arc;

pub struct Maker {
    pub t: Custom,
    slug: String,
    saved: Custom,
    undo: Vec<Custom>,
    redo: Vec<Custom>,
    /// The theme when the button went down, so a whole drag is one step back
    mark: Option<Custom>,
    page: &'static str,
    /// Which side changes apply to: both, light or dark
    side: Option<bool>,
    dark: bool,
    /// The color being mixed: setting, part of a glass, color, cover, and the text of its number
    mix: Option<(String, [f32; 3], f32, String)>,
    /// Shows it on the real desktop while editing
    live: bool,
    copying: bool,
    note: (String, f32),
    began: bool,
    /// What was on before, for closing without saving
    before: Option<(String, Option<Arc<Custom>>, Look)>,
    seed: u64,
}
fn sides(v: &Value, dark: bool) -> &Value {
    match v {
        Value::Array(a) if a.len() == 2 => &a[dark as usize],
        v => v,
    }
}
fn differ(v: &Value) -> bool {
    matches!(v, Value::Array(a) if a.len() == 2)
}
impl Maker {
    pub const SIZE: (f32, f32) = (1060., 690.);
    /// Opens a saved theme, or starts from a look.
    pub fn new(what: &str, cfg: &Config) -> Maker {
        let (slug, t) = match custom::load(what) {
            // the examples stay as they are; changing one makes a theme of your own
            Some(t) if what.starts_with("example:") => (String::new(), Custom { name: format!("My {}", t.name), author: cfg.user_name.clone(), ..t }),
            Some(t) => (what.to_string(), t),
            None => (String::new(), Custom { author: cfg.user_name.clone(), ..Custom::new(Look::from_id(what).unwrap_or(cfg.look), "My Theme") }),
        };
        let page = if slug.is_empty() && what.is_empty() { "Start" } else { "Colors" };
        Maker { saved: t.clone(), t, slug, undo: vec![], redo: vec![], mark: None, page, side: None, dark: cfg.dark(), mix: None, live: !what.is_empty(), copying: false, note: (String::new(), 0.), began: false, before: None, seed: 7 }
    }
    pub fn go(&mut self, p: &str) {
        if let Some(p) = self.pages().into_iter().find(|x| x.0 == p) {
            self.page = p.0
        }
    }
    fn pages(&self) -> Vec<(&'static str, &'static str, u32)> {
        let f = self.t.base().fam();
        let mut v = vec![("Start", "layout-grid", 0x0a7aff), ("Colors", "palette", 0xe0559a), ("Glass", "glass-water", 0x32ade6), ("Windows", "app-window-mac", 0x5e5ce6), ("Settings", "settings", 0x8e8e93)];
        v.push(if f.panel() { ("Taskbar", "panel-top", 0x1c1c1e) } else { ("Dock", "dock", 0x1c1c1e) });
        if self.t.get("bar_h").as_f64().unwrap_or(0.) > 0. {
            v.push(("Top bar", "panel-top", 0x34a0c0))
        }
        v.extend([("Menus", "list", 0xaf52de), ("Icons", "image", 0xff9500), ("Wallpaper", "wallpaper", 0x34c759), ("Behavior", "sliders-horizontal", 0xff6a3d), ("Save and share", "share", 0x0a9aff)]);
        v
    }
    fn say(&mut self, s: &str) {
        self.note = (s.into(), 4.)
    }
    fn change(&mut self, k: &str, v: Value) {
        self.t.set(k, v, self.side)
    }
    fn step(&mut self, back: bool) {
        let (a, b) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(t) = a.pop() {
            b.push(std::mem::replace(&mut self.t, t));
            self.mix = None
        }
    }
    /// The settings as this theme would have them.
    fn config(&self, cfg: &Config) -> Config {
        let mut c = cfg.clone();
        c.custom.clear();
        c.over = None;
        c.before.clear();
        c.tweak = Default::default();
        Arc::new(self.t.clone()).enter(&mut c, "draft");
        c.mode = if self.dark { Mode::Dark } else { Mode::Light };
        c
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        if !self.began {
            self.began = true;
            self.before = Some((ui.cx.cfg.custom.clone(), ui.cx.cfg.over.clone(), ui.cx.cfg.look))
        }
        if ui.i.pressed && self.mark.is_none() {
            self.mark = Some(self.t.clone())
        }
        let mac = th.fam == Fam::Mac;
        let q = window::begin(ui, w, h, ui.i.focused, if mac { th.pane } else { th.win });
        let bar = 52.;
        let nav = 178.;
        let look_w = (q.w * 0.40).clamp(330., 460.);
        // ---- side list
        let sb = window::sidebar(ui, r(q.x, q.y, q.w, q.h), nav);
        let mut y = q.y + bar + 6.;
        for (n, s, c) in self.pages() {
            let b = r(sb.x + 9., y, sb.w - 18., 31.);
            y += 32.;
            let on = self.page == n;
            if on {
                ui.c.rr(b, if mac { th.side_sel_r } else { th.item_r }, if mac { th.accent } else { th.accent.a(0.25) })
            }
            let t = R::center(b.x + 16., b.cy(), 20., 20.);
            ui.c.rr_grad(t, 5f32.min(th.ctl_r + 1.), rgb(c).mix(Col::WHITE, 0.22), rgb(c), false);
            ui.c.sym_w(s, t.cx(), t.cy(), 13., Col::WHITE, 2.3);
            ui.c.text(r(b.x + 32., b.y, b.w - 34., b.h), n, F(13., REG), if on && mac { Col::WHITE } else { th.text }, Al::L);
            if ui.click(hid(n, 730), b).clicked {
                self.page = n;
                self.mix = None;
                self.copying = false
            }
        }
        // ---- the settings
        let v = r(q.x + nav, q.y + bar, q.w - nav - look_w, q.h - bar);
        let id = hid("mkr", hid(self.page, 0) as usize);
        let known = ui.m.anim.get(&hid("mkh", hid(self.page, 0) as usize)).copied().unwrap_or(v.h);
        let off = ui.scroll_begin(id, v, known);
        let mut f = Form { x: v.x + 18., w: v.w - 36., y: v.y + 2. - off, top: v.y + 2. - off };
        self.body(ui, &mut f);
        let total = f.y + off - v.y + 16.;
        ui.m.anim.insert(hid("mkh", hid(self.page, 0) as usize), total);
        ui.scroll_end(id, v, known);
        // ---- the result
        self.preview(ui, r(q.right() - look_w, q.y + bar, look_w, q.h - bar));
        // ---- title bar
        let cy = q.y + if mac { th.light_y } else { 26. };
        let (_, rr) = ui.button_room(true);
        ui.c.text(r(q.x + nav + 18., cy - 14., 260., 28.), &format!("{}{}", self.t.name, if self.t == self.saved { "" } else { "  •" }), F(15., SEMI), th.text, Al::L);
        let mut x = q.right() - 14. - rr;
        let ok = !self.t.name.trim().is_empty();
        x -= 74.;
        if ui.button(hid("mk-save", 0), r(x, cy - 13., 74., 26.), "Save", ok) && ok || ui.key(Key::Cmd('s')) {
            self.save(ui)
        }
        // light, dark, or both at once
        x -= 178.;
        let seg = r(x, cy - 13., 166., 26.);
        ui.c.rr(seg, th.ctl_r.min(13.), th.ctl);
        for (i, (n, s)) in [("Both", None), ("Light", Some(false)), ("Dark", Some(true))].into_iter().enumerate() {
            let b = r(seg.x + 2. + i as f32 * 54., seg.y + 2., 54., 22.);
            if self.side == s {
                ui.c.shadow(b, th.ctl_r.min(11.), 3., 0.8, Col::BLACK.a(0.25));
                ui.c.rr(b, th.ctl_r.min(11.), th.ctl_hi)
            }
            ui.c.text(b, n, F(12., if self.side == s { MED } else { REG }), th.text, Al::C);
            if ui.click(hid(n, 731), b).clicked {
                self.side = s;
                self.mix = None;
                if let Some(d) = s {
                    self.dark = d
                }
            }
        }
        x -= 72.;
        window::capsule(ui, r(x, cy - 15., 62., 30.));
        if ui.tool(hid("mk-u", 0), r(x + 2., cy - 14., 29., 28.), "undo-2", false, self.undo.is_empty()).clicked || ui.key(Key::Cmd('z')) {
            self.step(true)
        }
        if ui.tool(hid("mk-r", 0), r(x + 31., cy - 14., 29., 28.), "redo-2", false, self.redo.is_empty()).clicked {
            self.step(false)
        }
        // ---- a finished drag or click is one step
        if !ui.i.down {
            if let Some(m) = self.mark.take() {
                if m != self.t {
                    self.undo.push(m);
                    self.redo.clear();
                    if self.undo.len() > 200 {
                        self.undo.remove(0);
                    }
                }
            }
        }
        if self.live {
            let now = Arc::new(self.t.clone());
            if ui.cx.cfg.over.as_ref() != Some(&now) || ui.cx.cfg.look != self.t.base() {
                if ui.cx.cfg.over.is_some() && ui.cx.cfg.look == now.base() && ui.cx.cfg.over.as_ref().is_some_and(|o| o.choices == now.choices && o.wallpaper == now.wallpaper) {
                    ui.cx.cfg.over = Some(now)
                } else {
                    let slug = if self.slug.is_empty() { "draft".to_string() } else { self.slug.clone() };
                    now.enter(&mut ui.cx.cfg, &slug)
                }
            }
        }
        if self.note.1 > 0. {
            self.note.1 -= ui.dt;
            ui.m.animating = true;
            let t = self.note.0.clone();
            let tw = measure(&t, F(13., MED)) + 32.;
            let b = R::center(q.x + nav + (q.w - nav - look_w) / 2., q.bottom() - 34., tw, 32.);
            let a = self.note.1.min(0.4) / 0.4;
            ui.c.rr(b, 16., Col::BLACK.a(0.78 * a));
            ui.c.text(b, &t, F(13., MED), Col::WHITE.a(a), Al::C);
        }
        let mut out = ui.buttons(q, q.y + if rr > 0. { if th.fam == Fam::Gnome { 26. } else { 16. } } else { th.light_y }, ui.i.focused, mac);
        window::end(ui, q);
        if ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, q.w, bar - 4.).has(ui.i.mouse) {
            ui.cx.send(Cmd::DragWindow)
        }
        if ui.key(Key::Cmd('w')) {
            out = 1
        }
        if out == 1 && self.live && self.slug.is_empty() {
            // never saved: the desktop goes back to what it was
            custom::leave(&mut ui.cx.cfg);
            if let Some((slug, over, look)) = self.before.take() {
                ui.cx.cfg.look = look;
                if let Some(o) = over {
                    o.enter(&mut ui.cx.cfg, &slug)
                }
            }
        }
        out
    }
    fn save(&mut self, ui: &mut Ui) {
        match custom::save(&self.slug, &self.t) {
            Ok(s) => {
                self.slug = s;
                self.saved = self.t.clone();
                Arc::new(self.t.clone()).enter(&mut ui.cx.cfg, &self.slug);
                self.live = true;
                self.say("Saved. It's in Settings > Themes")
            }
            Err(_) => self.say("It couldn't be saved. Is the disk full?"),
        }
    }
    fn body(&mut self, ui: &mut Ui, f: &mut Form) {
        match self.page {
            "Start" => self.start(ui, f),
            "Wallpaper" => self.wall(ui, f),
            "Behavior" => self.behavior(ui, f),
            "Save and share" => self.share(ui, f),
            p => {
                self.copy_from(ui, f, p);
                if p == "Colors" {
                    self.quick_colors(ui, f)
                }
                if p == "Icons" {
                    self.icon_choices(ui, f)
                }
                let list: Vec<&'static Knob> = KNOBS.iter().filter(|k| k.page == p).collect();
                // the glasses open up on their own; the rest are plain rows
                for k in list.iter().filter(|k| k.kind == Kind::Glass) {
                    self.glass(ui, f, k)
                }
                let rows: Vec<_> = list.into_iter().filter(|k| k.kind != Kind::Glass).collect();
                self.rows(ui, f, &rows)
            }
        }
    }
    /// Takes all of a page's settings from another look.
    fn copy_from(&mut self, ui: &mut Ui, f: &mut Form, p: &str) {
        let th = ui.cx.th.clone();
        f.y += 6.;
        let b = r(f.x, f.y, 150., 24.);
        if ui.button(hid("mk-copy", 0), b, if self.copying { "Never mind" } else { "Copy from a look…" }, false) {
            self.copying = !self.copying
        }
        ui.c.text(r(f.x + 160., f.y, f.w - 160., 24.), "Takes this whole page from another look", F(11.5, REG), th.text2, Al::L);
        f.y += 32.;
        if self.copying {
            let cols = 4;
            let w = (f.w - 3. * 8.) / 4.;
            for (i, l) in Look::ALL.iter().enumerate() {
                let b = r(f.x + (i % cols) as f32 * (w + 8.), f.y + (i / cols) as f32 * 30., w, 24.);
                if ui.button(hid(l.name(), 732), b, l.name(), false) {
                    for k in KNOBS.iter().filter(|k| k.page == p) {
                        match l.info().value(k.key) {
                            Some(v) => {
                                self.t.look.insert(k.key.into(), v.clone());
                            }
                            None => {
                                self.t.look.remove(k.key);
                            }
                        }
                    }
                    self.copying = false;
                    self.say(&format!("Taken from {}", l.name()))
                }
            }
            f.y += Look::ALL.len().div_ceil(cols) as f32 * 30. + 4.
        }
    }
    fn rows(&mut self, ui: &mut Ui, f: &mut Form, rows: &[&'static Knob]) {
        if rows.is_empty() {
            return;
        }
        let th = ui.cx.th.clone();
        f.y += 4.;
        let mut hs = vec![];
        // what is open now; a click below opens the next one from the next picture on
        let open = self.mix.as_ref().map(|m| m.0.clone());
        for k in rows {
            hs.push(if k.hint.is_empty() { 38. } else { 46. });
            if open.as_deref() == Some(k.key) {
                hs.push(176.)
            }
        }
        let g = f.group(ui, &hs);
        let mut n = 0;
        for k in rows {
            let q = g[n];
            n += 1;
            let now = self.t.get(k.key);
            let mine = self.t.look.contains_key(k.key);
            let room = r(q.x, q.y, q.w - 26., q.h);
            let cap = |ui: &mut Ui| {
                let nm = if differ(&now) { format!("{} ◐", k.name) } else { k.name.to_string() };
                ui.c.text(r(q.x, if k.hint.is_empty() { q.y } else { q.cy() - 17. }, q.w * 0.5, if k.hint.is_empty() { q.h } else { 17. }), &fit(&nm, F(13., REG), q.w * 0.5, false), F(13., if mine { MED } else { REG }), th.text, Al::L);
                if !k.hint.is_empty() {
                    ui.c.text(r(q.x, q.cy(), q.w * 0.62, 16.), &fit(k.hint, F(11., REG), q.w * 0.62, false), F(11., REG), th.text2, Al::L);
                }
            };
            cap(ui);
            match k.kind {
                Kind::Num(a, b, unit) => {
                    let v = sides(&now, self.dark).as_f64().unwrap_or(0.) as f32;
                    let mut t = ((v - a) / (b - a)).clamp(0., 1.);
                    let s = r(q.x + q.w * 0.47, q.cy() - 12., (q.w * 0.53 - 82.).max(40.), 24.);
                    if ui.slider(hid(k.key, 733), s, &mut t) {
                        let x = a + t * (b - a);
                        let x = if unit == "%" { (x * 100.).round() / 100. } else { (x * 2.).round() / 2. };
                        self.change(k.key, (((x as f64) * 1000.).round() / 1000.).into())
                    }
                    let s = if unit == "%" { format!("{:.0}%", v * 100.) } else if v >= 99. { "round".into() } else { format!("{}{}", (v * 10.).round() / 10., if unit.is_empty() { "" } else { " pt" }) };
                    ui.c.text(r(room.right() - 56., q.y, 52., q.h), &s, F(12., REG), th.text2, Al::Rt);
                }
                Kind::Flag => {
                    let v = now.as_bool().unwrap_or(false);
                    if ui.toggle(hid(k.key, 734), room.right() - 4., q.cy(), v) {
                        self.t.look.insert(k.key.into(), (!v).into());
                    }
                }
                Kind::Side => {
                    let v = now.as_str().unwrap_or("classic").to_string();
                    let mut x = room.right() - 4.;
                    for (s, l) in [("edge", "Edge to edge"), ("floating", "Floating"), ("classic", "Plain")] {
                        let w = measure(l, F(13., REG)) + 20.;
                        x -= w;
                        if ui.button(hid(l, 735), r(x, q.cy() - 12., w, 24.), l, v == s) {
                            self.t.look.insert(k.key.into(), s.into());
                        }
                        x -= 6.
                    }
                }
                _ => {
                    let c = self.color_of(ui, k.key);
                    if swatch(ui, k.key, r(room.right() - 48., q.cy() - 11., 44., 22.), c) {
                        self.pick(k.key, c)
                    }
                    ui.c.text(r(room.right() - 150., q.y, 94., q.h), &to_hex([c.0, c.1, c.2, 255]), F(12., REG), th.text2, Al::Rt);
                }
            }
            if mine && undo(ui, k.key, &q) {
                self.t.look.remove(k.key);
                self.mix = None
            }
            if open.as_deref() == Some(k.key) {
                let q = g[n];
                n += 1;
                if let Some(c) = self.mixer(ui, q, true) {
                    self.change(k.key, to_hex([c.0, c.1, c.2, c.3]).into())
                }
            }
        }
    }
    /// A color setting as it looks now: written out, or a share of the text color.
    fn color_of(&self, ui: &Ui, k: &str) -> Col {
        let v = self.t.get(k);
        match sides(&v, self.dark) {
            Value::String(s) => hex(s).unwrap_or(Col::BLACK),
            Value::Number(n) => {
                let t = self.t.get("text");
                sides(&t, self.dark).as_str().and_then(hex).unwrap_or(Col::BLACK).a(n.as_f64().unwrap_or(1.) as f32)
            }
            _ => Theme::new(&self.config(&ui.cx.cfg)).accent,
        }
    }
    fn pick(&mut self, k: &str, c: Col) {
        self.mix = if self.mix.as_ref().is_some_and(|m| m.0 == k) { None } else { Some((k.into(), to_hsv(c), c.3 as f32 / 255., to_hex([c.0, c.1, c.2, 255]))) }
    }
    /// Sliders for the open color. Returns the new color when it changed.
    fn mixer(&mut self, ui: &mut Ui, q: R, cover: bool) -> Option<Col> {
        let th = ui.cx.th.clone();
        let (_, mut v, mut a, mut t) = self.mix.clone()?;
        let mut ch = false;
        for (i, n) in ["Hue", "Strength", "Brightness", "Opacity"].iter().enumerate().take(if cover { 4 } else { 3 }) {
            let y = q.y + 4. + i as f32 * 31.;
            ui.c.text(r(q.x + 6., y, 90., 28.), n, F(12., REG), th.text2, Al::L);
            let s = r(q.x + 84., y + 2., q.w - 112., 22.);
            // a ribbon showing where the slider leads
            let steps = 32;
            for j in 0..steps {
                let u = j as f32 / (steps - 1) as f32;
                let mut w = v;
                let c = if i < 3 { w[i] = u; from_hsv(w) } else { from_hsv(w).a(u) };
                ui.c.rect(r(s.x + j as f32 * s.w / steps as f32, s.bottom() + 1., s.w / steps as f32 + 0.5, 4.), c)
            }
            ch |= ui.slider(hid(n, 736), s, if i < 3 { &mut v[i] } else { &mut a });
        }
        let y = q.bottom() - 40.;
        for (i, c) in ACCENTS.iter().map(|a| rgb(a.1)).chain([Col::WHITE, Col::BLACK]).enumerate() {
            let b = R::center(q.x + 16. + i as f32 * 21., y + 13., 16., 16.);
            ui.c.circle(b.cx(), b.cy(), 7.5, c);
            ui.c.ring(b.cx(), b.cy(), 7.5, 0.7, th.text.a(0.25));
            if ui.click(hid("mk-sw", i), b.inset(-2.)).clicked {
                v = to_hsv(c);
                ch = true
            }
        }
        if ch {
            let c = from_hsv(v);
            t = to_hex([c.0, c.1, c.2, 255])
        }
        let b = r(q.right() - 104., y + 1., 96., 24.);
        ui.c.rr(b, th.ctl_r.min(6.), th.ctl);
        let (typed, _) = ui.field(hid("mk-hex", 0), b, &mut t, "#rrggbb", F(12.5, REG), true);
        if typed {
            if let Some(c) = hex(&if t.starts_with('#') { t.clone() } else { format!("#{t}") }) {
                v = to_hsv(c);
                ch = true
            }
        }
        if let Some(m) = &mut self.mix {
            (m.1, m.2, m.3) = (v, a, t)
        }
        let c = from_hsv(v);
        ch.then(|| Col(c.0, c.1, c.2, if cover { (a * 255.).round() as u8 } else { 255 }))
    }
    fn glass(&mut self, ui: &mut Ui, f: &mut Form, k: &'static Knob) {
        let th = ui.cx.th.clone();
        f.head(ui, k.name);
        let key = format!("{}.color", k.key);
        let open = self.mix.as_ref().is_some_and(|m| m.0 == key);
        let v = self.t.get(k.key);
        let liquid = self.t.get("liquid").as_bool().unwrap_or(false);
        let night = self.dark;
        let part = |p: &str, d: f32| v.get(p).map(|v| sides(v, night).as_f64().unwrap_or(d as f64) as f32).unwrap_or(d);
        let mut hs = vec![40., 38.];
        if open {
            hs.insert(1, 146.)
        }
        hs.extend([38., 38.]);
        if liquid {
            hs.extend([38., 38.])
        }
        let g = f.group(ui, &hs);
        // ---- ready-made kinds
        let q = g[0];
        let mut x = q.x;
        for (n, a, frost, lens, rim, s) in [("Clear", 0.08, 0.15, 1., 1., 1.35), ("Frosted", 0.42, 1., 0., 0., 1.6), ("Milky", 0.80, 1., 0., 0., 1.4), ("Solid", 1., 1., 0., 0., 1.)] {
            let w = measure(n, F(12.5, REG)) + 20.;
            if ui.button(hid(k.key, hid(n, 0) as usize), r(x, q.cy() - 12., w, 24.), n, false) {
                for (p, v) in [("alpha", a), ("full", a), ("frost", frost), ("lens", lens), ("rim", rim), ("sat", s)] {
                    self.t.set_glass(k.key, p, (((v as f64) * 100.).round() / 100.).into(), self.side)
                }
            }
            x += w + 6.
        }
        let c = v.get("color").and_then(|c| sides(c, self.dark).as_str()).and_then(hex).unwrap_or(Col::WHITE);
        if self.t.look.contains_key(k.key) && undo(ui, k.key, &q) {
            self.t.look.remove(k.key);
            self.mix = None
        }
        if swatch(ui, &key, r(q.right() - 74., q.cy() - 11., 44., 22.), c) {
            self.pick(&key, c)
        }
        let mut n = 1;
        if open {
            if let Some(c) = self.mixer(ui, g[1], false) {
                self.t.set_glass(k.key, "color", to_hex([c.0, c.1, c.2, 255]).into(), self.side)
            }
            n = 2
        }
        let mut list = vec![("alpha", "Tint", 1f32, 0.5f32), ("frost", "Frost", 1., 1.), ("sat", "Color behind", 2.5, 1.2)];
        if liquid {
            list.extend([("lens", "Bending at the edge", 2., 0.), ("rim", "Light on the edge", 2., 0.)])
        }
        for (p, name, top, d) in list {
            let q = g[n];
            n += 1;
            let now = part(p, d);
            ui.c.text(r(q.x, q.y, q.w * 0.45, q.h), name, F(13., REG), th.text, Al::L);
            let mut t = now / top;
            if ui.slider(hid(k.key, hid(p, 1) as usize), r(q.x + q.w * 0.42, q.cy() - 12., q.w * 0.58 - 64., 24.), &mut t) {
                let x: Value = (((t * top) as f64 * 100.).round() / 100.).into();
                self.t.set_glass(k.key, p, x.clone(), self.side);
                if p == "alpha" && v.get("full").is_some() {
                    // Liquid Glass blends towards this one; moving both keeps the slider honest
                    self.t.set_glass(k.key, "full", x, self.side)
                }
            }
            ui.c.text(r(q.right() - 50., q.y, 46., q.h), &format!("{:.0}%", now * 100.), F(12., REG), th.text2, Al::Rt);
        }
    }
    fn start(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        f.y += ui.c.para(r(f.x + 4., f.y + 4., f.w - 8., 18.), "Pick a look to start from. It arrives exactly as it is, and everything about it can be changed.", F(13., REG), th.text2, 18., 3, Al::L) + 14.;
        let gap = 12.;
        let w = (f.w - gap) / 2.;
        let h = w * 0.6;
        for (i, l) in Look::ALL.iter().filter(|l| **l != Look::Default).enumerate() {
            let b = r(f.x + (i % 2) as f32 * (w + gap), f.y + (i / 2) as f32 * (h + 30.), w, h);
            crate::views::setup::mini(ui, *l, self.dark, b);
            let on = self.t.base() == *l;
            ui.c.stroke(if on { b.inset(-3.) } else { b }, if on { 11. } else { 8. }, if on { 2.4 } else { 0.6 }, if on { th.accent } else { Col::BLACK.a(0.16) });
            ui.c.text(r(b.x + 2., b.bottom() + 6., w, 17.), l.name(), F(12.5, if on { SEMI } else { REG }), th.text, Al::L);
            if ui.click(hid(l.name(), 737), r(b.x, b.y, b.w, b.h + 24.)).clicked && (!on || !self.t.look.is_empty()) {
                self.t.based_on = l.id().into();
                self.t.look.clear();
                self.t.choices.clear();
                self.t.wallpaper = None;
                self.say(&format!("Starting from {}. Undo brings the old one back", l.name()))
            }
        }
        f.y += (Look::ALL.len() - cfg!(windows) as usize).div_ceil(2) as f32 * (h + 30.) + 6.;
        f.head(ui, "Or take one of these apart");
        for (i, (slug, t)) in custom::examples().iter().enumerate() {
            let b = r(f.x + (i % 2) as f32 * (w + gap), f.y + (i / 2) as f32 * (h + 30.), w, h);
            gallery::mini_theme(ui, t, slug, self.dark, b);
            ui.c.stroke(b, 8., 0.6, Col::BLACK.a(0.16));
            ui.c.text(r(b.x + 2., b.bottom() + 6., w, 17.), &t.name, F(12.5, REG), th.text, Al::L);
            if ui.click(hid(slug, 737), r(b.x, b.y, b.w, b.h + 24.)).clicked {
                let (name, author) = (self.t.name.clone(), self.t.author.clone());
                self.t = Custom { name, author, about: String::new(), ..t.clone() };
                self.say(&format!("Starting from {}. Undo brings the old one back", t.name))
            }
        }
        f.y += custom::examples().len().div_ceil(2) as f32 * (h + 30.) + 6.;
        let mine = custom::all();
        if !mine.is_empty() {
            f.head(ui, "Your themes");
            let g = f.group(ui, &vec![42.; mine.len()]);
            for (q, (slug, t)) in g.iter().zip(&mine) {
                if act(ui, *q, &t.name, &format!("Based on {}", t.base().name()), if *slug == self.slug { "Open now" } else { "Edit" }) && *slug != self.slug {
                    *self = Maker { live: true, ..Maker::new(slug, &ui.cx.cfg) }
                }
            }
        }
    }
    fn quick_colors(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        f.head(ui, "Colors from the wallpaper");
        let id = self.t.wallpaper.as_deref().and_then(|w| crate::wallpaper::built_in(w, self.dark)).map_or(self.t.base().scene(), |w| w.0);
        let p = gallery::pic(ui.cx, id, self.dark);
        let g = f.group(ui, &[58.])[0];
        ui.c.cover(&p, r(g.x, g.y + 9., 64., 40.), 5.);
        for (i, c) in custom::palette(&p).into_iter().enumerate() {
            let b = R::center(g.x + 92. + i as f32 * 34., g.cy(), 26., 26.);
            ui.c.circle(b.cx(), b.cy(), 12., c);
            ui.c.ring(b.cx(), b.cy(), 12., 0.8, th.text.a(0.2));
            if ui.click(hid("mk-pal", i), b.inset(-2.)).clicked {
                self.change("accent", to_hex([c.0, c.1, c.2, 255]).into())
            }
        }
        if ui.button(hid("mk-sup", 0), r(g.right() - 104., g.cy() - 13., 104., 26.), "Surprise Me", false) {
            self.surprise()
        }
    }
    /// A new look by chance, within what goes together.
    fn surprise(&mut self) {
        let mut next = || {
            self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.seed >> 33) % 10_000) as f32 / 10_000.
        };
        let hue = next();
        let (sat, tint) = (0.55 + 0.35 * next(), 0.03 + 0.09 * next());
        let round = [0., 6., 12., 18., 26.][(next() * 4.99) as usize];
        let hx = |h: f32, s: f32, v: f32| { let c = from_hsv([h.rem_euclid(1.), s, v]); Value::from(to_hex([c.0, c.1, c.2, 255])) };
        let two = |a: Value, b: Value| Value::Array(vec![a, b]);
        let clear = 0.2 + 0.6 * next();
        let t = &mut self.t;
        t.look.insert("accent".into(), two(hx(hue, sat, 0.82), hx(hue, sat * 0.9, 0.96)));
        t.look.insert("win".into(), two(hx(hue, tint * 0.35, 1.), hx(hue, tint * 2.2, 0.13)));
        t.look.insert("win_alt".into(), two(hx(hue, tint * 0.6, 0.97), hx(hue, tint * 2.2, 0.16)));
        t.look.insert("pane".into(), two(hx(hue, tint * 0.6, 0.98), hx(hue, tint * 2.2, 0.14)));
        t.look.insert("toolbar".into(), two(hx(hue, tint, 0.96), hx(hue, tint * 2.2, 0.19)));
        for k in ["glass_dock", "glass_menu", "glass_side", "glass_bar", "glass_module"] {
            t.set_glass(k, "color", two(hx(hue, tint * 1.4, 0.98), hx(hue, tint * 2.6, 0.17)), None);
            if k == "glass_dock" {
                t.set_glass(k, "alpha", (((clear as f64) * 100.).round() / 100.).into(), None)
            }
        }
        for (k, m) in [("win_r", 1.), ("menu_r", 0.5), ("item_r", 0.33), ("panel_r", 1.), ("module_r", 0.9), ("ctl_r", 0.6), ("pane_r", 0.5), ("side_sel_r", 0.36)] {
            t.look.insert(k.into(), ((round * m) as f64).round().into());
        }
        t.look.insert("dock_r".into(), (((round / 26. * 0.42) as f64 * 100.).round() / 100.).into());
        self.mix = None
    }
    fn wall(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        f.y += 4.;
        let g = f.group(ui, &[46.])[0];
        let own = self.t.wallpaper.is_some();
        if sw(ui, g, "Bring a wallpaper along", "Off keeps the picture that belongs to the look", own) != own {
            self.t.wallpaper = if own { None } else { Some(format!("scene:{}", self.t.base().scene())) }
        }
        let gap = 10.;
        let w = (f.w - 2. * gap) / 3.;
        let h = w * 0.62;
        let all: Vec<_> = crate::wallpaper::LAND.iter().map(|l| &l.0).chain(crate::wallpaper::DRAWN.iter().map(|d| &d.0)).collect();
        for (i, p) in all.iter().enumerate() {
            let b = r(f.x + (i % 3) as f32 * (w + gap), f.y + (i / 3) as f32 * (h + 27.), w, h);
            let pic = gallery::pic(ui.cx, p.id, self.dark);
            ui.c.cover(&pic, b, 6.);
            let on = self.t.wallpaper.as_deref().and_then(|w| crate::wallpaper::built_in(w, false)).is_some_and(|w| w.0 == p.id);
            if on {
                ui.c.stroke(b.inset(-2.6), 8.6, 2.2, th.accent)
            }
            ui.c.text(r(b.x, b.bottom() + 5., b.w, 16.), p.name, F(11., if on { SEMI } else { REG }), th.text, Al::C);
            if ui.click(hid(p.id, 738), b).clicked {
                self.t.wallpaper = Some(format!("scene:{}", p.id))
            }
        }
        f.y += all.len().div_ceil(3) as f32 * (h + 27.) + 4.;
        f.head(ui, "Your own picture");
        let own = self.t.wallpaper.as_deref().and_then(crate::pictures::pair).map(|(_, d)| d.is_some());
        let g = f.group(ui, if own.is_some() { &[96., 46., 46.][..] } else { &[46.] });
        if own.is_some() {
            for (i, (n, d)) in [("Light", false), ("Dark", true)].into_iter().enumerate() {
                let b = r(g[0].x + i as f32 * 130., g[0].y + 8., 116., 64.);
                ui.c.rr(b, 6., th.text.a(0.07));
                if let Some(t) = crate::pictures::wall(self.t.wallpaper.as_deref().unwrap(), d).and_then(|p| ui.cx.icons.thumb(&p.to_string_lossy())) {
                    ui.c.cover(&t, b, 6.)
                }
                ui.c.text(r(b.x, b.bottom() + 3., b.w, 16.), n, F(11., REG), th.text2, Al::C);
            }
        }
        if act(ui, g[own.is_some() as usize], "Choose a picture", "It travels with the theme. HEIC is best: one file can hold a light and a dark one", "Choose…") {
            ui.cx.send(Cmd::Picture("mk-wall".into()))
        }
        if own.is_some() && act(ui, g[2], "Another one for dark mode", crate::pictures::HINT, "Choose…") {
            ui.cx.send(Cmd::Picture("mk-wall-dark".into()))
        }
    }
    /// A picture of theirs arrived, for the wallpaper or an icon.
    pub fn picture(&mut self, target: &str, name: String) {
        self.undo.push(self.t.clone());
        self.redo.clear();
        match target.strip_prefix("icon:") {
            Some(app) => {
                let o = self.t.choices.entry("icons").or_insert_with(|| Value::Object(Default::default()));
                if let Value::Object(o) = o {
                    o.insert(app.into(), name.into());
                }
            }
            None => self.t.wallpaper = Some(name),
        }
    }
    /// Draws rows that change `Config`, and keeps what changed as the theme's choices.
    fn choose(&mut self, ui: &mut Ui, f: &mut Form, draw: impl FnOnce(&mut Ui, &mut Form, &mut Config)) {
        let was = self.config(&ui.cx.cfg);
        let mut c = was.clone();
        draw(ui, f, &mut c);
        if c == was {
            return;
        }
        if let (Ok(Value::Object(a)), Ok(Value::Object(b))) = (serde_json::to_value(&was), serde_json::to_value(&c)) {
            for k in custom::CHOICES {
                if *k == "icons" {
                    // people's own icons show through here, but only the theme's belong to it
                    if let (Some(Value::Object(o)), Some(left)) = (self.t.choices.get_mut("icons"), b["icons"].as_object()) {
                        o.retain(|k, _| left.contains_key(k));
                    }
                    if self.t.choices.get("icons").and_then(|o| o.as_object()).is_some_and(|o| o.is_empty()) {
                        self.t.choices.remove("icons");
                    }
                } else if a.get(*k) != b.get(*k) {
                    self.t.choices.insert((*k).into(), b[*k].clone());
                }
            }
        }
    }
    fn icon_choices(&mut self, ui: &mut Ui, f: &mut Form) {
        if self.t.base().fam() == Fam::Mac {
            self.choose(ui, f, icon_styles)
        }
        self.choose(ui, f, |ui, f, c| own_icons(ui, f, c, true))
    }
    fn behavior(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        f.y += ui.c.para(r(f.x + 4., f.y + 4., f.w - 8., 18.), "These come along with the theme. When someone turns it off, their own settings return.", F(13., REG), th.text2, 18., 3, Al::L) + 8.;
        let base = self.t.base();
        self.choose(ui, f, |ui, f, c| {
            if !base.fam().panel() {
                f.head(ui, "Dock");
                let g = f.group(ui, &[46., 38., 46., 38., 38.]);
                lab(ui, g[0], "Icon size", "");
                let mut v = (c.dock_size - 32.) / 64.;
                if ui.slider(hid("mk-ds", 0), r(g[0].right() - 190., g[0].y, 190., 46.), &mut v) {
                    c.dock_size = (32. + v * 64.).round()
                }
                c.dock_mag = sw(ui, g[1], "Icons grow under the pointer", "", c.dock_mag);
                lab(ui, g[2], "To this size", "");
                let mut v = (c.dock_mag_size - 48.) / 80.;
                if ui.slider(hid("mk-dm", 0), r(g[2].right() - 190., g[2].y, 190., 46.), &mut v) {
                    c.dock_mag_size = (48. + v * 80.).round()
                }
                lab(ui, g[3], "Where it sits", "");
                for (i, (n, p)) in [("Left", DockPos::Left), ("Bottom", DockPos::Bottom), ("Right", DockPos::Right)].into_iter().enumerate() {
                    if ui.button(hid(n, 739), r(g[3].right() - (3 - i) as f32 * 68., g[3].cy() - 12., 64., 24.), n, c.dock_pos == p) {
                        c.dock_pos = p
                    }
                }
                c.dock_autohide = sw(ui, g[4], "Hides until the pointer gets there", "", c.dock_autohide);
            }
            f.head(ui, "Extras");
            let g = f.group(ui, &[46., 38., 38., 38.]);
            c.wobbly = sw(ui, g[0], "Wobbly windows", "Windows bend like jelly while you drag them", c.wobbly);
            c.hide_desktop_icons = sw(ui, g[1], "Empty desktop", "", c.hide_desktop_icons);
            c.clock_date = sw(ui, g[2], "Date beside the clock", "", c.clock_date);
            c.clock_seconds = sw(ui, g[3], "Seconds on the clock", "", c.clock_seconds);
        });
        self.choose(ui, f, |ui, f, c| {
            f.head(ui, "Top of the screen");
            Settings::new("Themes").top(ui, f, c)
        });
        let mut s = Settings::new("Themes");
        // the options that only exist in this kind of desktop
        let keep = ui.cx.th.clone();
        ui.cx.th = Theme { fam: base.fam(), cin: matches!(base, Look::Cinnamon | Look::Budgie), mate: base == Look::Mate, eleven: base == Look::Win11, look: base, ..keep.clone() };
        let shown = ui.cx.th.clone();
        self.choose(ui, f, |ui, f, c| {
            // drawn in the current look, whatever desktop they are for
            let _ = &shown;
            s.style_options_as(ui, f, c, &shown, &keep)
        });
        ui.cx.th = th
    }
    fn share(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        f.y += 4.;
        let g = f.group(ui, &[42., 42., 42.]);
        for (q, (n, s, hint, max)) in g.iter().zip([("Name", &mut self.t.name, "My Theme", 40), ("Made by", &mut self.t.author, "Your name, if you like", 40), ("About", &mut self.t.about, "A few words", 200)]) {
            ui.c.text(r(q.x, q.y, 80., q.h), n, F(13., REG), th.text, Al::L);
            let b = r(q.x + 84., q.cy() - 13., q.w - 84., 26.);
            ui.c.rr(b, th.ctl_r.min(6.), th.ctl);
            ui.field(hid(n, 740), b, s, hint, F(13., REG), true);
            if s.chars().count() > max {
                *s = s.chars().take(max).collect()
            }
        }
        let g = f.group(ui, &[46., 46., 46., 46.]);
        if act(ui, g[0], "Save", "Keeps it on this computer and turns it on", "Save") {
            self.save(ui)
        }
        if act(ui, g[1], "Share", "Puts one small file in Downloads, ready to send", "Make File") {
            match crate::plat::downloads().map(|d| d.join(format!("{}.sstheme", self.t.slug()))) {
                Some(p) if std::fs::write(&p, self.t.pack()).is_ok() => {
                    self.say("Ready in Downloads");
                    ui.cx.send(Cmd::Finder(p.parent().unwrap().to_string_lossy().into()))
                }
                _ => self.say("The file couldn't be written"),
            }
        }
        if act(ui, g[2], "Open someone's theme", "Settings and pictures only, so it can't run anything", "Choose…") {
            ui.cx.send(Cmd::ThemeOpen)
        }
        if act(ui, g[3], "Guide", "What everything does, with ideas to try", "Read") {
            ui.cx.send(Cmd::Docs("theme-maker".into()))
        }
        if !self.slug.is_empty() {
            let g = f.group(ui, &[46., 46.]);
            if act(ui, g[0], "Make a copy", "Leaves this one as it is", "Duplicate") {
                self.t.name = fit(&format!("{} copy", self.t.name), F(13., REG), 9999., false);
                self.slug.clear();
                self.save(ui)
            }
            if act(ui, g[1], "Delete this theme", "Moves its file away for good", "Delete…") {
                ui.cx.send(Cmd::Show(Popup::Alert(format!("Delete “{}”?", self.t.name), "Your desktop goes back to the look it's based on.".into(), "Delete".into(), Box::new(Cmd::ThemeDelete(self.slug.clone())))))
            }
        }
        let n = self.t.look.len() + self.t.choices.len();
        f.y += 4.;
        ui.c.text(r(f.x, f.y, f.w, 18.), &format!("{n} change{} from {}", if n == 1 { "" } else { "s" }, self.t.base().name()), F(12., REG), th.text2, Al::C);
        f.y += 22.
    }
    fn preview(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let c = self.config(&ui.cx.cfg);
        let t = Theme::new(&c);
        ui.c.rect(r(q.x, q.y, 0.7, q.h), th.sep);
        let b = r(q.x + 16., q.y + 6., q.w - 32., (q.w - 32.) * 0.66);
        let id = self.t.wallpaper.as_deref().and_then(|w| crate::wallpaper::built_in(w, self.dark)).map_or(self.t.base().scene(), |w| w.0);
        let p = gallery::pic(ui.cx, id, self.dark);
        crate::views::setup::mini_of(ui, &t, &p, b);
        ui.c.stroke(b, 8., 0.7, Col::BLACK.a(0.2));
        // ---- real pieces at their real size, dressed in the theme
        let s = r(b.x, b.bottom() + 12., b.w, (q.bottom() - b.bottom() - 106.).max(60.));
        ui.c.push(s, 1.);
        ui.c.cover(&p, s, 0.);
        let old = std::mem::replace(&mut ui.cx.th, t.clone());
        let icons = ui.cx.icons.fam;
        ui.cx.icons.suit(&t);
        let bd = crate::gfx::Backdrop::scaled(&p, 0., 0., t.blur * 0.3, 1.);
        let _ = bd;
        let m = r(s.x + 14., s.y + 14., 158., 5. * t.menu_row + 2. * t.menu_pad);
        let k = m.h.min(s.h - 28.);
        let _ = k;
        let tint = |g: Glass| Glass { tint: g.tint.a(1.35), lens: 0., rim: 0., ..g };
        ui.panel(m, t.menu_r, tint(t.glass_menu));
        for (i, (n, s)) in [("New Window", "app-window"), ("Open", "folder-open"), ("Get Info", "info"), ("Duplicate", "copy"), ("Close", "x")].iter().enumerate() {
            let q = r(m.x + t.menu_pad, m.y + t.menu_pad + i as f32 * t.menu_row, m.w - 2. * t.menu_pad, t.menu_row);
            let on = i == 1;
            if on {
                ui.c.rr(q, t.item_r, if t.fam == Fam::Mac { t.accent } else { t.accent.a(0.3) })
            }
            let ink = if on && t.fam == Fam::Mac { Col::WHITE } else { t.text };
            let mut x = q.x + t.menu_text;
            if t.menu_icons {
                ui.c.sym_w(s, x + 8., q.cy(), 15., ink.a(0.9), 2.);
                x = q.x + t.menu_icon
            }
            ui.c.text(r(x, q.y, q.right() - x, q.h), n, F(13., REG), ink, Al::L);
        }
        let g = r(m.right() + 14., s.y + 14., s.right() - m.right() - 28., 108.);
        ui.c.shadow(g, t.pane_r, 14., 4., t.shadow);
        ui.c.rr(g, t.pane_r, if t.fam == Fam::Mac { t.pane } else { t.win });
        ui.c.text(r(g.x + 12., g.y + 6., g.w, 26.), "Switch", F(13., REG), t.text, Al::L);
        ui.toggle(hid("mk-t", 0), g.right() - 12., g.y + 19., true);
        let mut v = 0.62;
        ui.slider(hid("mk-s", 0), r(g.x + 14., g.y + 38., g.w - 28., 24.), &mut v);
        ui.button(hid("mk-b", 0), r(g.x + 12., g.bottom() - 36., (g.w - 32.) / 2., 25.), "Cancel", false);
        ui.button(hid("mk-b", 1), r(g.x + 20. + (g.w - 32.) / 2., g.bottom() - 36., (g.w - 32.) / 2., 25.), "OK", true);
        if s.h > 190. {
            let d = 46.;
            for (i, a) in ["finder", "mail", "photos", "music", "calendar", "settings"].iter().enumerate() {
                let x = s.cx() + (i as f32 - 2.5) * (d + 5.);
                let y = (m.bottom().max(g.bottom()) + s.bottom()) / 2.;
                if y - d / 2. > m.bottom().max(g.bottom()) {
                    ui.cx.icons.app(ui.c, a, a, "", R::center(x, y, d, d), 1., c.icon_style, t.dark)
                }
            }
        }
        ui.cx.th = old;
        let back = ui.cx.th.clone();
        ui.cx.icons.suit(&back);
        ui.cx.icons.fam = icons;
        ui.c.clip_window(s, 8.);
        ui.c.pop();
        // ---- light or dark, and on the desktop itself
        let y = q.bottom() - 82.;
        let g = r(b.x, y, b.w, 34.);
        ui.c.text(r(g.x + 2., g.y, g.w, g.h), "Show on my desktop", F(13., REG), th.text, Al::L);
        if ui.toggle(hid("mk-live", 0), g.right() - 2., g.cy(), self.live) {
            self.live = !self.live;
            if !self.live {
                custom::leave(&mut ui.cx.cfg);
                if let Some((slug, over, look)) = self.before.clone() {
                    ui.cx.cfg.look = look;
                    if let Some(o) = over {
                        o.enter(&mut ui.cx.cfg, &slug)
                    }
                }
            }
        }
        let g = r(b.x, y + 34., b.w, 34.);
        ui.c.text(r(g.x + 2., g.y, g.w, g.h), "Dark picture", F(13., REG), th.text, Al::L);
        if ui.toggle(hid("mk-dark", 0), g.right() - 2., g.cy(), self.dark) {
            self.dark = !self.dark;
            self.mix = None;
            if self.side.is_some() {
                self.side = Some(self.dark)
            }
        }
    }
}
fn swatch(ui: &mut Ui, k: &str, b: R, c: Col) -> bool {
    let th = ui.cx.th.clone();
    let rad = th.ctl_r.min(6.);
    // a checkered corner says there's something to see through
    if c.3 < 250 {
        ui.c.rr(b, rad, Col::WHITE);
        for i in 0..10 {
            ui.c.rect(r(b.x + 2. + (i % 5) as f32 * 8., b.y + 2. + (i / 5) as f32 * 9. + (i % 2) as f32 * 4.5, 4., 4.5), Col::BLACK.a(0.18))
        }
    }
    ui.c.rr(b, rad, c);
    ui.c.stroke(b, rad, 1., th.text.a(0.25));
    ui.click(hid(k, 741), b.inset(-3.)).clicked
}
/// The four ways icons can be dressed, and what the last two are made of.
pub(super) fn icon_styles(ui: &mut Ui, f: &mut Form, c: &mut Config) {
    let th = ui.cx.th.clone();
    f.head(ui, "Icons");
    let more = matches!(c.icon_style, IconStyle::Clear | IconStyle::Tinted);
    let mut hs = vec![92.];
    if more {
        hs.push(40.)
    }
    if c.icon_style == IconStyle::Tinted {
        hs.push(40.)
    }
    let g = f.group(ui, &hs);
    let t = Theme::new(&Config { mode: ui.cx.cfg.mode, ..c.clone() });
    for (i, (n, s)) in [("Default", IconStyle::Default), ("Dark", IconStyle::Dark), ("Clear", IconStyle::Clear), ("Tinted", IconStyle::Tinted)].into_iter().enumerate() {
        let w = g[0].w / 4.;
        let b = r(g[0].x + i as f32 * w, g[0].y + 8., w, 76.);
        let on = c.icon_style == s;
        if s == IconStyle::Clear || s == IconStyle::Tinted {
            // something for see-through icons to show
            ui.c.rr_grad(R::center(b.cx(), b.y + 28., 58., 52.), 12., rgb(0x6fa3c8), rgb(0x8a7a90), true)
        }
        let old = (ui.cx.icons.fam, ui.cx.icons.glass, ui.cx.icons.tint, ui.cx.icons.shade);
        (ui.cx.icons.fam, ui.cx.icons.glass, ui.cx.icons.tint, ui.cx.icons.shade) = (Fam::Mac, t.icon_glass, t.icon_tint, t.icon_shade);
        if ui.cx.icons.tint != old.2 || ui.cx.icons.shade != old.3 || ui.cx.icons.glass != old.1 {
            ui.cx.icons.clear_masters()
        }
        ui.cx.icons.app(ui.c, "weather", "weather", "", R::center(b.cx(), b.y + 28., 46., 46.), 1., s, th.dark);
        (ui.cx.icons.fam, ui.cx.icons.glass, ui.cx.icons.tint, ui.cx.icons.shade) = old;
        if on {
            ui.c.stroke(R::center(b.cx(), b.y + 27.6, 47., 47.), 13., 2.4, th.accent)
        }
        ui.c.text(r(b.x, b.y + 57., b.w, 16.), n, F(11.5, if on { SEMI } else { REG }), th.text, Al::C);
        if ui.click(hid(n, 7), b).clicked {
            c.icon_style = s
        }
    }
    if more && g.len() > 1 { icon_more(ui, &g[1..], c) }
}
/// What goes with clear and tinted icons.
pub(super) fn icon_more(ui: &mut Ui, g: &[R], c: &mut Config) {
    let th = ui.cx.th.clone();
    let t = Theme::new(&Config { mode: ui.cx.cfg.mode, ..c.clone() });
    if !g.is_empty() {
        lab(ui, g[0], "Light or dark", "");
        for (i, (n, m)) in [("Light", Mode::Light), ("Dark", Mode::Dark), ("Auto", Mode::Auto)].into_iter().enumerate() {
            let x = g[0].right() - (3 - i) as f32 * 66.;
            let on = c.icon_shade == m;
            ui.c.circle(x + 8., g[0].cy(), 7.5, if on { th.accent } else { th.ctl.a(1.5) });
            if on {
                ui.c.circle(x + 8., g[0].cy(), 3., Col::WHITE)
            }
            ui.c.text(r(x + 20., g[0].y, 44., g[0].h), n, F(13., REG), th.text, Al::L);
            if ui.click(hid(n, 742), r(x, g[0].y, 62., g[0].h)).clicked {
                c.icon_shade = m
            }
        }
    }
    if c.icon_style == IconStyle::Tinted && g.len() > 1 {
        lab(ui, g[1], "Icon color", "");
        for i in 0..=ACCENTS.len() {
            let x = g[1].right() - 11. - (ACCENTS.len() - i) as f32 * 25.;
            let col = if i == 0 { t.accent } else { rgb(ACCENTS[i - 1].1) };
            ui.c.circle(x, g[1].cy(), 8.5, col);
            if i == 0 {
                ui.c.text(R::center(x, g[1].cy(), 17., 17.), "A", F(10., BOLD), Col::WHITE, Al::C);
            }
            if c.icon_tint == i {
                ui.c.ring(x, g[1].cy(), 11., 1.8, col)
            }
            if ui.click(hid("ictint", i), R::center(x, g[1].cy(), 23., 23.)).clicked {
                c.icon_tint = i
            }
        }
    }
}
/// Four small tiles at the right end of a row, one for each style.
pub(super) fn icon_tiles(ui: &mut Ui, q: R, c: &mut Config) {
    let th = ui.cx.th.clone();
    let t = Theme::new(&Config { mode: ui.cx.cfg.mode, ..c.clone() });
    for (i, (n, s)) in [("Default", IconStyle::Default), ("Dark", IconStyle::Dark), ("Clear", IconStyle::Clear), ("Tinted", IconStyle::Tinted)].into_iter().enumerate() {
        let b = R::center(q.right() - 18. - (3 - i) as f32 * 51.3, q.y + 28., 29.5, 29.5);
        let on = c.icon_style == s;
        if s == IconStyle::Clear { ui.c.rr_grad(b.inset(1.), 6.5, rgb(0x86888c), rgb(0x6d6f73), false) }
        let old = (ui.cx.icons.fam, ui.cx.icons.glass, ui.cx.icons.tint, ui.cx.icons.shade);
        (ui.cx.icons.fam, ui.cx.icons.glass, ui.cx.icons.tint, ui.cx.icons.shade) = (Fam::Mac, t.icon_glass, t.icon_tint, t.icon_shade);
        if ui.cx.icons.tint != old.2 || ui.cx.icons.shade != old.3 || ui.cx.icons.glass != old.1 { ui.cx.icons.clear_masters() }
        ui.cx.icons.app(ui.c, "weather", "weather", "", b.inset(-1.5), 1., s, th.dark);
        (ui.cx.icons.fam, ui.cx.icons.glass, ui.cx.icons.tint, ui.cx.icons.shade) = old;
        if on { ui.c.stroke(b.inset(-3.), 10., 2.8, th.accent) }
        ui.c.text(R::center(b.cx(), q.y + 54., 60., 16.), n, F(11.3, if on { BOLD } else { REG }), if on { th.text } else { th.text2 }, Al::C);
        if ui.click(hid(n, 7), R::center(b.cx(), q.y + 38., 50., 58.)).clicked { c.icon_style = s }
    }
}

/// People's own icons for the shell and the apps in the Dock or taskbar.
pub(super) fn own_icons(ui: &mut Ui, f: &mut Form, c: &mut Config, maker: bool) {
    let th = ui.cx.th.clone();
    f.head(ui, "Your own icons");
    let mut l: Vec<(String, String, String)> = vec![("logo".into(), "SimpleOS".into(), String::new())];
    l.extend(["finder", "apps", "settings", "trash"].map(|k| (k.to_string(), ui.cx.th.app_name(k).to_string(), String::new())));
    l.extend(ui.cx.cfg.pins().map(|p| (p.key.clone(), p.name.clone(), p.path.clone())));
    // ones that were changed and aren't in the Dock now
    for k in c.icons.keys() {
        if !l.iter().any(|x| x.0 == *k) {
            let n = ui.cx.sys.apps.iter().find(|a| a.key == *k).map_or(k.rsplit(['\\', '/']).next().unwrap_or(k).to_string(), |a| a.name.clone());
            l.push((k.clone(), n, String::new()))
        }
    }
    let cols = 6;
    let rows = l.len().div_ceil(cols);
    let g = f.group(ui, &[rows as f32 * 78. + 12., 46., 46.]);
    let w = g[0].w / cols as f32;
    let (st, dark) = (c.icon_style, th.dark);
    ui.cx.icons.wear(c);
    for (i, (key, name, path)) in l.iter().enumerate() {
        let b = r(g[0].x + (i % cols) as f32 * w, g[0].y + 8. + (i / cols) as f32 * 78., w, 74.);
        let resp = ui.click(hid(key, 760), b);
        if resp.hover {
            ui.c.rr(b.inset(2.), 9f32.min(th.ctl_r.max(4.)), th.text.a(0.06))
        }
        let q = R::center(b.cx(), b.y + 28., 42., 42.);
        if key == "logo" {
            ui.c.sym_w("shell", q.cx(), q.cy(), 34., th.text, 2.)
        } else {
            ui.cx.icons.app(ui.c, key, name, path, q, 1., st, dark)
        }
        ui.c.text(r(b.x + 2., b.y + 53., b.w - 4., 15.), &fit(name, F(10.5, REG), b.w - 6., false), F(10.5, REG), th.text2, Al::C);
        let mine = c.icons.contains_key(key);
        if mine {
            let x = R::center(q.right() + 2., q.y, 18., 18.);
            let rx = ui.click(hid(key, 761), x);
            ui.c.circle(x.cx(), x.cy(), 8.5, if rx.hover { rgb(0xe0443a) } else { rgb(0x8e8e93) });
            ui.c.sym_w("x", x.cx(), x.cy(), 10., Col::WHITE, 3.);
            if rx.clicked {
                c.icons.remove(key);
                continue;
            }
            if rx.hover {
                continue;
            }
        }
        if resp.clicked {
            ui.cx.send(Cmd::Picture(format!("{}icon:{key}", if maker { "mk-" } else { "" })))
        }
    }
    let was = ui.cx.cfg.clone();
    ui.cx.icons.wear(&was);
    lab(ui, g[1], "Click an icon to change it", &format!("Opens {}", crate::pictures::HINT));
    if maker {
        lab(ui, g[2], "They travel with the theme", "Other apps: change them from their menu in the Dock or taskbar")
    } else {
        if act(ui, g[2], "Use an icon pack", "Pictures named after apps are matched to yours", "Folder…") {
            ui.cx.send(Cmd::IconPack(false))
        }
        if ui.button(hid("ic-zip", 0), r(g[2].right() - 158., g[2].cy() - 12., 74., 24.), "Zip File…", false) {
            ui.cx.send(Cmd::IconPack(true))
        }
    }
}
