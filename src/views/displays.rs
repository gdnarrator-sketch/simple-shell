//! Settings > Displays: the display itself, how large things are, light, colors and speed.
use super::*;

/// What stands in the little windows; written for this page.
const WORDS: &str = "Big letters or a lot of room? No two desks and no two pairs of eyes are the same, so take the size that feels right, and change your mind whenever you like. Nothing you have open gets lost.";
impl Settings {
    pub(super) fn displays(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = form(ui);
        if !std::mem::replace(&mut self.seen, true) { ui.cx.send(Cmd::App("display".into(), "read".into())) }
        let all = ui.cx.sys.screens.clone();
        self.screen = self.screen.min(all.len().saturating_sub(1));
        let s = all.get(self.screen).cloned().unwrap_or(Screen { name: "Display".into(), own: ui.cx.sys.battery.is_some(), w: 16, h: 10, ..Default::default() });
        let ask = |ui: &mut Ui, what: String| ui.cx.send(Cmd::App("display".into(), what));
        // ---- the displays themselves
        let mac = th.fam == Fam::Mac && !th.prefs_grid;
        let stage = r(f.x - if mac { 20. } else { 0. }, f.y - if mac { 8. } else { 0. }, f.w + if mac { 40. } else { 0. }, 158.);
        if mac {
            ui.c.rr_grad(stage, 0., th.text.a(0.), th.text.a(0.035), false);
            ui.c.rect(r(stage.x, stage.bottom(), stage.w, 0.7), th.sep)
        }
        let list = if all.is_empty() { vec![s.clone()] } else { all.clone() };
        let step = 170f32.min(stage.w / list.len() as f32);
        for (i, d) in list.iter().enumerate() {
            let x = stage.cx() + (i as f32 - (list.len() - 1) as f32 / 2.) * step;
            let b = R::center(x, stage.y + 70., 140., 116.);
            if list.len() > 1 {
                let p = ui.click(hid("dsp", i), b);
                if i == self.screen { ui.c.rr(b, 12., th.text.a(0.06)) } else if p.hover { ui.c.rr(b, 12., th.text.a(0.03)) }
                if p.clicked { self.screen = i }
            }
            machine(ui, x, stage.y + 62., d);
            ui.c.text(R::center(x, stage.y + 128., step, 20.), &fit(&d.name, F(13., SEMI), step - 8., true), F(13., if i == self.screen { BOLD } else { MED }), th.text, Al::C);
        }
        f.y = stage.bottom() + 20.;
        // ---- how large everything is
        let fits = |v: u32| (s.w * 100 / v.max(1), s.h * 100 / v.max(1));
        if c.res_list && !s.scales.is_empty() {
            // as numbers: what fits on the screen, or every size the display takes
            let rows: Vec<(String, bool, String)> = if self.sizes {
                s.sizes.iter().map(|z| (format!("{} × {}{}", z.0, z.1, if Some(z) == s.sizes.first() { " (Default)" } else { "" }), *z == (s.w, s.h), format!("size:{}:{}x{}", s.id, z.0, z.1))).collect()
            } else {
                s.scales.iter().map(|v| { let z = fits(*v); (format!("{} × {}{}", z.0, z.1, if *v == s.best { " (Default)" } else { "" }), *v == s.scale, format!("scale:{}:{v}", s.id)) }).collect()
            };
            let n = rows.len().min(10) as f32;
            let g = f.group(ui, &[n * 24. + 46.])[0];
            let v = r(g.x, g.y + 6., g.w, n * 24.);
            let id = hid("dsp-list", self.sizes as usize);
            let off = ui.scroll_begin(id, v, rows.len() as f32 * 24.);
            for (i, (t, on, what)) in rows.iter().enumerate() {
                let k = r(v.x, v.y + i as f32 * 24. - off, v.w, 24.);
                if k.bottom() < v.y || k.y > v.bottom() { continue }
                let p = ui.click(hid("dsl", i), k);
                if *on { ui.c.rr(k, 5., th.text.a(0.13)) } else if p.hover { ui.c.rr(k, 5., th.text.a(0.05)) }
                if i > 0 && !on && !rows[i - 1].1 { ui.c.rect(r(k.x + 8., k.y, k.w - 16., 0.6), th.sep) }
                ui.c.text(r(k.x + 8., k.y, k.w - 16., 24.), t, F(12.8, REG), th.text, Al::L);
                if p.clicked && !on { ask(ui, what.clone()) }
            }
            ui.scroll_end(id, v, rows.len() as f32 * 24.);
            let k = r(g.x, v.bottom() + 6., g.w, 30.);
            ui.c.text(k, "Show all resolutions", F(13., REG), th.text, Al::L);
            if ui.toggle(hid("dsall", 0), k.right(), k.cy(), self.sizes) { self.sizes = !self.sizes }
            f.y += 2.
        } else if s.scales.len() > 1 {
            let g = f.group(ui, &[116.])[0];
            // from the largest letters to the most room, at most five of them, Windows' own advice always among them
            let mut l: Vec<u32> = s.scales.clone();
            l.reverse();
            while l.len() > 5 {
                let far = |v: u32| if v == s.best || v == s.scale { 0 } else { v.abs_diff(s.best) };
                let n = (1..l.len() - 1).max_by_key(|i| far(l[*i])).unwrap();
                l.remove(n);
            }
            let w = g.w / l.len() as f32;
            let name = |i: usize| if l[i] == s.best { "Default" } else if i == 0 { "Larger Text" } else if i + 1 == l.len() { "More Space" } else { "" };
            // between the names a line that comes out of nothing
            let mut i = 0;
            while i < l.len() {
                let e = (i..l.len()).find(|j| !name(*j).is_empty()).unwrap_or(l.len());
                if e > i {
                    let q = r(g.x + w * i as f32 + 6., g.y + 80., w * (e - i) as f32 - 12., 1.);
                    let left = l[i] > s.best;
                    let n = 24;
                    for j in 0..n {
                        let t = (j as f32 + 0.5) / n as f32;
                        ui.c.rect(r(q.x + q.w * j as f32 / n as f32, q.y, q.w / n as f32 + 0.3, 0.9), th.text.a(0.34 * if left { t } else { 1. - t }))
                    }
                }
                i = e + 1
            }
            for (i, v) in l.iter().enumerate() {
                let k = R::center(g.x + w * (i as f32 + 0.5), g.y + 41., 45., 45.);
                let on = *v == s.scale;
                let p = ui.click(hid("dsc", i), R::center(k.cx(), g.cy(), w - 4., 108.));
                page(ui, k, i as f32 / (l.len() - 1).max(1) as f32);
                if on { ui.c.stroke(k.inset(-2.), 8., 2.4, th.accent) } else if p.hover { ui.c.stroke(k.inset(-2.), 8., 2.4, th.text.a(0.38)) }
                ui.c.text(R::center(k.cx(), g.y + 80., w, 18.), name(i), F(11.8, if on { BOLD } else { REG }), th.text, Al::C);
                // how much fits on the screen that way
                let t = ui.anim(hid("dsr", i), p.hover as u8 as f32, 16.);
                let z = fits(*v);
                if t > 0.02 { ui.c.text(R::center(k.cx(), g.y + 96., w + 20., 16.), &format!("{} × {}", z.0, z.1), F(11.3, REG), th.text2.a(t), Al::C); }
                if p.clicked && !on { ask(ui, format!("scale:{}:{v}", s.id)) }
            }
            f.y += 2.
        }
        // ---- light
        let bright = ui.cx.sys.brightness.filter(|_| self.screen == 0);
        let mut hs = vec![40.];
        if s.adapts.is_some() { hs.push(38.) }
        hs.push(62.);
        let g = f.group(ui, &hs);
        lab(ui, g[0], "Brightness", "");
        match bright {
            Some(mut v) => {
                let b = r(g[0].right() - 214., g[0].y, 192., g[0].h);
                ui.c.sym_w("t-sun", b.x - 14., b.cy(), 14., th.text2, 2.);
                ui.c.sym_w("t-sun", b.right() + 15., b.cy(), 18., th.text2, 2.);
                if ui.slider(hid("dbr", 0), b, &mut v) {
                    ui.cx.sys.brightness = Some(v);
                    ui.cx.send(Cmd::Brightness(v))
                }
            }
            None => val(ui, g[0], "Not adjustable on this display"),
        }
        if let Some(a) = s.adapts {
            let n = sw(ui, g[1], "Automatically adjust brightness", "", a);
            if n != a { ask(ui, format!("adapts:{}", if n { "on" } else { "off" })) }
        }
        let t = *g.last().unwrap();
        let n = sw(ui, t, "Simple Tone", "White gets a little warmer as the day ends, like paper.", c.tone);
        if n != c.tone {
            c.tone = n;
            ask(ui, "tone".into())
        }
        // ---- colors
        let g = f.group(ui, &[38.])[0];
        lab(ui, g, "Preset", "");
        let (std, xdr) = (if s.wide { "Standard (P3)" } else { "Standard (sRGB)" }.to_string(), format!("Simple XDR ({}{})", if s.wide { "P3" } else { "HDR" }, if s.nits > 0 { format!(", {} nits", s.nits) } else { String::new() }));
        match s.hdr {
            Some(on) => {
                let (id, a, b) = (s.id.clone(), std.clone(), xdr.clone());
                ui.picker(hid("dpre", 0), g.right(), g.cy(), if on { &xdr } else { &std }, || vec![Item::new(&a, Cmd::App("display".into(), format!("hdr:{id}:off"))).on(!on), Item::new(&b, Cmd::App("display".into(), format!("hdr:{id}:on"))).on(on)])
            }
            None => val(ui, g, &std),
        }
        // ---- speed
        let g = f.group(ui, &[38.])[0];
        lab(ui, g, "Refresh rate", "");
        let name = |r: u32, best: bool| if best { format!("Simple Motion ({r} Hertz)") } else { format!("{r} Hertz") };
        let top = s.rates.first().copied().unwrap_or(0);
        if s.rates.len() > 1 {
            let (id, l, now) = (s.id.clone(), s.rates.clone(), s.rate);
            ui.picker(hid("drat", 0), g.right(), g.cy(), &name(now, now == top), || l.iter().enumerate().map(|(i, r)| Item::new(&name(*r, i == 0), Cmd::App("display".into(), format!("rate:{id}:{r}"))).on(*r == now)).collect())
        } else {
            val(ui, g, &if s.rate > 0 { format!("{} Hertz", s.rate) } else { "Fixed".into() })
        }
        // ---- another display
        let g = f.group(ui, &[62.])[0];
        lab(ui, g, "When connected to TV", "Choose what to show, or use the TV as more desktop.");
        const TV: [(&str, &str); 5] = [("", "Ask What to Show"), ("clone", "The Same Picture"), ("extend", "More Desktop"), ("external", "Only the TV"), ("keep", "Leave It to Windows")];
        let now = c.on_tv.clone();
        let n = TV.iter().find(|t| t.0 == now).unwrap_or(&TV[0]).1;
        ui.picker(hid("dtv", 0), g.right(), g.y + 23., n, || {
            let set: [fn(&mut Config); 5] = [|c| c.on_tv.clear(), |c| c.on_tv = "clone".into(), |c| c.on_tv = "extend".into(), |c| c.on_tv = "external".into(), |c| c.on_tv = "keep".into()];
            TV.iter().zip(set).map(|(t, f)| Item::set(t.1, f).on(t.0 == now)).collect()
        });
        // ---- more
        f.y += 4.;
        let y = f.y;
        let q = R::center(f.x + f.w - 12., y + 12., 24., 24.);
        let p = ui.click(hid("dhelp", 0), q);
        ui.c.circle(q.cx(), q.cy(), 11.5, th.text.a(if p.hover { 0.14 } else { 0.08 }));
        ui.c.text(q, "?", F(13.5, SEMI), th.text, Al::C);
        if p.clicked { ui.cx.send(Cmd::Docs("displays.md".into())) }
        if ui.button(hid("dnight", 0), r(q.x - 104., y, 96., 24.), "Night Shift…", false) { ui.cx.send(Cmd::Uri("ms-settings:nightlight".into())) }
        if ui.button(hid("dadv", 0), r(q.x - 204., y, 92., 24.), "Advanced…", false) { (self.more, self.card) = (true, 0) }
        f.y += 40.
    }
}
impl Settings {
    /// What opens behind "Advanced…", over the window.
    pub(super) fn advanced(&mut self, ui: &mut Ui, q: R) {
        let th = form(ui);
        ui.c.rect(q, Col::BLACK.a(if th.dark { 0.45 } else { 0.24 }));
        let p = R::center(q.cx(), q.cy() - 20., 436., 316.);
        let k = th.win_r.max(12.);
        ui.c.shadow(p, k, 30., 10., Col::BLACK.a(0.40));
        ui.c.rr(p, k, th.win);
        ui.c.stroke(p, k, 0.7, th.text.a(0.12));
        let mut f = Form { x: p.x + 18., w: p.w - 36., y: p.y + 18., top: p.y };
        let mut c = ui.cx.cfg.clone();
        let g = f.group(ui, &[38.])[0];
        c.res_list = sw(ui, g, "Show resolutions as list", "", c.res_list);
        f.head(ui, "Several Displays");
        let on = |ui: &Ui, id: &str| ui.cx.sys.perf.on.iter().find(|x| x.0 == id).map(|x| x.1);
        let g = f.group(ui, &[46., 46.]);
        for (q, (id, n, d)) in g.iter().zip([("easycursor", "Pointer moves easily between displays", "Also where one is larger than the other"), ("winplaces", "Remember where windows were", "When a display is connected again")]) {
            let was = on(ui, id).unwrap_or(false);
            let n = sw(ui, *q, n, d, was);
            if n != was { ui.cx.send(Cmd::PerfSet(vec![(id, n)])) }
        }
        ui.c.rect(r(p.x, p.bottom() - 54., p.w, 0.7), th.sep);
        if ui.button(hid("dmore-w", 0), r(p.x + 18., p.bottom() - 40., 190., 26.), "More in Windows Settings…", false) { ui.cx.send(Cmd::Uri("ms-settings:display-advanced".into())) }
        if ui.button(hid("dmore-ok", 0), r(p.right() - 98., p.bottom() - 40., 80., 26.), "Done", true) || ui.key(Key::Esc) || ui.key(Key::Enter) { self.more = false }
        if c != ui.cx.cfg {
            ui.cx.cfg = c;
            ui.cx.send(Cmd::ConfigChanged)
        }
    }
}
/// The display with this desktop on it: a laptop, or one on a foot.
fn machine(ui: &mut Ui, x: f32, y: f32, d: &Screen) {
    let k = (d.w.max(1) as f32 / d.h.max(1) as f32).clamp(0.56, 2.4);
    let h = if k > 1.9 { 48. } else { 62. };
    let b = R::center(x, y - 4., h * k, h);
    let m = if d.own { 3. } else { 3.4 };
    let o = b.inset(-m);
    ui.c.shadow(o, 5., 10., 3., Col::BLACK.a(0.28));
    ui.c.rr(o, 5., rgb(0x17181a));
    let p = wall_view(ui.cx);
    ui.c.cover(&p, b, 2.5);
    if d.own {
        // the lower half: a thin wedge with a lip to open it
        let w = o.w + 26.;
        let y = o.bottom();
        ui.c.rr_grad(r(x - w / 2., y, w, 5.2), 2.4, rgb(0x55575b), rgb(0x232427), false);
        ui.c.rect(r(x - w / 2. + 2., y, w - 4., 1.1), rgb(0x8a8c91));
        ui.c.rr(r(x - 10., y, 20., 2.4), 1.2, rgb(0x2e2f32));
    } else {
        ui.c.rr_grad(r(x - 9., o.bottom(), 18., 13.), 0., rgb(0x7b7d82), rgb(0xb4b6ba), false);
        ui.c.rr(r(x - 22., o.bottom() + 12., 44., 3.4), 1.7, rgb(0x9a9ca1));
    }
}
/// A window with letters, from very large at 0 to very small at 1.
fn page(ui: &mut Ui, q: R, t: f32) {
    let k = 1.75 - 1.15 * t.sqrt();
    ui.c.shadow(q, 6., 5., 1.4, Col::BLACK.a(0.22));
    ui.c.rr(q, 6., Col::WHITE);
    ui.c.push(q, 1.);
    let bar = 11.5 * k;
    ui.c.rect(r(q.x, q.y, q.w, bar), rgb(0xf3f3f4));
    ui.c.rect(r(q.x, q.y + bar, q.w, 0.6), rgb(0xdadadd));
    let d = 3.1 * k;
    for (i, c) in [0xff5f57, 0xfebc2e, 0x28c840].iter().enumerate() { ui.c.circle(q.x + 7. * k + i as f32 * 9.6 * k, q.y + bar / 2., d, rgb(*c)) }
    let f = F(6.6 * k, MED);
    ui.c.para(r(q.x + 5. * k, q.y + bar + 2.5 * k, 74., 7.9 * k), WORDS, f, rgb(0x1d1d1f), 7.9 * k, 12, Al::L);
    ui.c.pop();
    ui.c.stroke(q, 6., 0.6, Col::BLACK.a(0.16))
}
