//! Settings > Focus, Screen Time, Spotlight, Internet Accounts, and text replacement.
use super::*;
use super::me::note;
use crate::ways::{self as wy, Mode as Way};

fn dot(ui: &mut Ui, t: R, s: &str, hue: u32) { side_tile(ui, t, rgb(hue)); ui.c.sym_w(s, t.cx(), t.cy(), t.w * 0.62, Col::WHITE, 2.1) }
/// Small round buttons in a row; says which one was clicked.
fn pills(ui: &mut Ui, x: f32, y: &mut f32, right: f32, key: &str, l: &[(String, bool)]) -> Option<usize> {
    let th = ui.cx.th.clone();
    let (x0, mut x, mut got) = (x, x, None);
    for (i, (t, on)) in l.iter().enumerate() {
        let f = F(12., MED);
        let w = measure(t, f) + 20.;
        if x + w > right { x = x0; *y += 30. }
        let b = r(x, *y, w, 24.);
        let o = ui.click(hid(key, i), b);
        ui.c.rr(b, 12., if *on { th.accent } else { th.text.a(if o.hover { 0.13 } else { 0.07 }) });
        ui.c.text(b, t, f, if *on { Col::WHITE } else { th.text }, Al::C);
        if o.clicked { got = Some(i) }
        x += w + 7.
    }
    *y += 24.;
    got
}
impl Settings {
    pub(super) fn focuses(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        if c.focuses.is_empty() { c.focuses = wy::first() }
        if let Some(i) = self.mode.filter(|i| *i < c.focuses.len()) { return self.one_mode(ui, f, c, i) }
        let g = f.group(ui, &vec![46.; c.focuses.len()]);
        for (i, (q, m)) in g.iter().zip(c.focuses.clone()).enumerate() {
            let on = c.focus && c.focus_name == m.name;
            let o = ui.click(hid("fc-row", i), r(q.x - 6., q.y, q.w - 50., q.h));
            dot(ui, R::center(q.x + 13., q.cy(), 26., 26.), &m.sym, m.hue);
            ui.c.text(r(q.x + 36., q.cy() - 16., 200., 17.), &m.name, F(13., REG), if o.hover { th.accent } else { th.text }, Al::L);
            let s = if on { "On".to_string() } else if m.timed { format!("{} to {}", wy::time(m.from, c.clock_24h), wy::time(m.to, c.clock_24h)) } else if let Some(w) = m.with.first() { format!("With {}", app_name(ui, w)) } else { "Off".into() };
            ui.c.text(r(q.x + 36., q.cy() + 1., 260., 16.), &s, F(11.4, REG), th.text2, Al::L);
            let t = on ^ ui.toggle(hid("fc-on", i), q.right() - 22., q.cy(), on);
            if t != on { c.focus = t; c.focus_name = if t { m.name.clone() } else { String::new() }; c.focus_own = false }
            ui.c.sym_w("chevron-right", q.right() - 6., q.cy(), 12., th.text2, 2.2);
            if o.clicked || ui.click(hid("fc-go", i), R::center(q.right() - 6., q.cy(), 20., 30.)).clicked { self.mode = Some(i); self.typed = [String::new(), String::new(), String::new()] }
        }
        if ui.button(hid("fc-new", 0), r(f.x + f.w - 126., f.y, 126., 26.), "Add Focus…", false) { let n = (1..).map(|n| if n == 1 { "My Focus".to_string() } else { format!("My Focus {n}") }).find(|n| !c.focuses.iter().any(|m| m.name == *n)).unwrap(); c.focuses.push(Way { name: n, sym: "star".into(), hue: 0xff375f, ..Default::default() }); self.mode = Some(c.focuses.len() - 1) }
        f.y += 40.;
        let g = f.group(ui, &[46.]);
        c.silent = sw(ui, g[0], "Silent mode", "No pop-ups or pings from SimpleOS. Music, games and calls stay on", c.silent);
        let g = f.group(ui, &[40.]);
        win_link(ui, g[0], &crate::plat::os("Windows Do Not Disturb"), "", "ms-settings:quiethours")
    }
    fn one_mode(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config, i: usize) {
        let th = ui.cx.th.clone();
        let mut m = c.focuses[i].clone();
        let was = m.clone();
        let b = r(f.x - 2., f.y - 4., 90., 24.);
        let o = ui.click(hid("fc-back", 0), b);
        ui.c.sym_w("chevron-left", b.x + 7., b.cy(), 14., th.accent, 2.3);
        ui.c.text(r(b.x + 16., b.y, 80., b.h), "All Focus", F(13., REG), th.accent.a(if o.hover { 0.7 } else { 1. }), Al::L);
        if o.clicked { self.mode = None; return }
        f.y += 28.;
        // what it is called and looks like
        let g = f.tall(ui, &[62., 38.]);
        dot(ui, R::center(g[0].x + 22., g[0].cy(), 40., 40.), &m.sym, m.hue);
        let e = r(g[0].x + 54., g[0].cy() - 14., g[0].w - 60., 28.);
        ui.c.rr(e, 7., th.ctl);
        ui.field(hid("fc-name", i), e, &mut m.name, "Name", F(14., SEMI), true);
        const SYMS: [&str; 12] = ["moon", "bed-double", "id-card", "gamepad-2", "book-open", "music", "zap", "heart", "flame", "leaf", "star", "house"];
        const HUES: [u32; 7] = [0x5e5ce6, 0x32ade6, 0x30b0c7, 0x34c759, 0xff9500, 0xff375f, 0xaf52de];
        let q = g[1];
        for (n, s) in SYMS.iter().enumerate() { let k = R::center(q.x + 11. + n as f32 * 24., q.cy(), 22., 22.); if ui.click(hid("fc-sym", n), k).clicked { m.sym = s.to_string() } if m.sym == *s { ui.c.circle(k.cx(), k.cy(), 11., th.text.a(0.12)) } ui.c.sym_w(s, k.cx(), k.cy(), 14., th.text, 2.) }
        for (n, h) in HUES.iter().enumerate() { let k = R::center(q.right() - 8. - (6 - n) as f32 * 20., q.cy(), 18., 18.); if ui.click(hid("fc-hue", n), k).clicked { m.hue = *h } ui.c.circle(k.cx(), k.cy(), 7., rgb(*h)); if m.hue == *h { ui.c.ring(k.cx(), k.cy(), 9.2, 1.6, rgb(*h)) } }
        // who may still knock
        f.head(ui, "Allowed Notifications");
        let mut l: Vec<(String, bool)> = m.allow.iter().map(|a| (a.clone(), true)).collect();
        for n in ["iSender", "Mail", "Calendar", "Clock"].map(String::from).into_iter().chain(ui.cx.sys.note_apps.iter().map(|a| a.1.clone())) { if !l.iter().any(|x| x.0 == n) { l.push((n, false)) } }
        l.truncate(24);
        let mut y = f.y;
        if let Some(n) = pills(ui, f.x, &mut y, f.x + f.w, "fc-allow", &l) { let a = l[n].0.clone(); if l[n].1 { m.allow.retain(|x| *x != a) } else { m.allow.push(a) } }
        f.y = y + 10.;
        note(ui, f, "Everything else waits in Notification Center until this Focus ends.");
        f.head(ui, "Set a Schedule");
        let g = f.group(ui, if m.timed { &[38., 40., 42.] } else { &[38.] });
        m.timed = sw(ui, g[0], "Turn on by itself", "", m.timed);
        if m.timed && g.len() > 2 {
            for (n, (label, v)) in [("From", &mut m.from), ("To", &mut m.to)].into_iter().enumerate() {
                let q = r(g[1].x + n as f32 * 170., g[1].y, 160., g[1].h);
                ui.c.text(r(q.x, q.y, 44., q.h), label, F(13., REG), th.text, Al::L);
                let b = r(q.x + 44., q.cy() - 13., 96., 26.);
                ui.c.rr(b, 7., th.ctl);
                let id = hid("fc-time", n);
                if ui.m.focus != id { self.typed[n] = wy::time(*v, c.clock_24h) }
                let mut s = self.typed[n].clone();
                ui.field(id, b, &mut s, "", F(13., REG), true);
                if let Some(t) = wy::read_time(&s).filter(|_| ui.m.focus == id) { *v = t }
                self.typed[n] = s
            }
            for (n, d) in wy::DAYS.iter().enumerate() {
                let k = R::center(g[2].x + 13. + n as f32 * 32., g[2].cy(), 26., 26.);
                let on = m.days & (1 << n) != 0;
                if ui.click(hid("fc-day", n), k).clicked { m.days ^= 1 << n }
                ui.c.circle(k.cx(), k.cy(), 13., if on { th.accent } else { th.text.a(0.08) });
                ui.c.text(k, d, F(11.6, SEMI), if on { Col::WHITE } else { th.text2 }, Al::C);
            }
        }
        f.head(ui, "While an App Is in Front");
        let open = ui.cx.sys.known.clone();
        let g = f.group(ui, &vec![36.; m.with.len() + 1]);
        for (n, w) in m.with.clone().iter().enumerate() { lab(ui, g[n], &app_name(ui, w), ""); let k = R::center(g[n].right() - 9., g[n].cy(), 22., 22.); if ui.click(hid("fc-unwith", n), k).clicked { m.with.remove(n); break } ui.c.sym_w("x", k.cx(), k.cy(), 13., th.text2, 2.2); }
        ui.picker(hid("fc-with", 0), g[g.len() - 1].right(), g[g.len() - 1].cy(), "Add App…", || open.into_iter().map(|(k, n)| Item::new(&n, Cmd::App("focus-with".into(), format!("{i}:{k}")))).collect());
        lab(ui, g[g.len() - 1], "Games, films, or whatever shouldn't be disturbed", "");
        f.head(ui, "And Then");
        let g = f.group(ui, &[40., 40.]);
        lab(ui, g[0], "Appearance", "");
        if let Some(n) = ui.segmented(hid("fc-look", 0), r(g[0].right() - 250., g[0].cy() - 12., 250., 24.), &["As it is", "Light", "Dark"], m.look as usize, false) { m.look = n as u8 }
        m.silent = sw(ui, g[1], "Silent mode too", "", m.silent);
        if c.focuses.len() > 1 && ui.button(hid("fc-del", 0), r(f.x + f.w - 118., f.y + 2., 118., 26.), "Delete Focus…", false) { c.focuses.remove(i); if c.focus_name == m.name { c.focus = false } self.mode = None; return }
        f.y += 40.;
        if m != was { if c.focus_name == was.name { c.focus_name = m.name.clone() } c.focuses[i] = m }
    }

    // ------------------------------------------------------------ screen time

    pub(super) fn screen_time(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        if !c.screen_time {
            self.hero(ui, f, "See how long each app was in front of you, and set a time for those that take too much of it. It is counted on this PC and never leaves it.");
            if ui.button(hid("tm-on", 0), r(f.x + f.w / 2. - 80., f.y + 4., 160., 28.), "Turn On Screen Time", true) { c.screen_time = true }
            f.y += 50.;
            return
        }
        let s = ui.cx.sys.spent.clone();
        let today = crate::clock::now().date();
        let at = today - chrono::Duration::days(self.back_days as i64);
        let day = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
        // the week, and the day that is looked at
        let g = f.tall(ui, &[216.])[0];
        ui.c.text(r(g.x, g.y + 12., 300., 18.), &if self.back_days == 0 { "Today".to_string() } else if self.back_days == 1 { "Yesterday".into() } else { at.format("%A, %B %-d").to_string() }, F(12., SEMI), th.text2, Al::L);
        ui.c.text(r(g.x, g.y + 30., 360., 34.), &wy::long(s.total(&day(at))), F(26., SEMI), th.text, Al::L);
        let week: Vec<(chrono::NaiveDate, u32)> = (0..7).rev().map(|n| { let d = today - chrono::Duration::days(n); (d, s.total(&day(d))) }).collect();
        let used: Vec<u32> = week.iter().map(|w| w.1).filter(|w| *w > 0).collect();
        let mean = used.iter().sum::<u32>() / used.len().max(1) as u32;
        ui.c.text(r(g.x, g.y + 12., g.w, 18.), &format!("Daily average {}", wy::long(mean)), F(12., REG), th.text2, Al::Rt);
        let most = week.iter().map(|w| w.1).max().unwrap_or(0).max(3600);
        let most = most.div_ceil(7200) as f32 * 7200.;
        let b = r(g.x, g.y + 78., g.w, 104.);
        for h in 0..=2 { let y = b.bottom() - b.h * h as f32 / 2.; ui.c.rect(r(b.x, y, b.w - 34., 0.6), th.text.a(0.10)); ui.c.text(r(b.right() - 34., y - 8., 34., 16.), &format!("{:.0} h", most / 3600. * h as f32 / 2.), F(10., REG), th.text2, Al::Rt); }
        let y = b.bottom() - b.h * mean as f32 / most;
        let w = (b.w - 40.) / 7.;
        for (n, (d, v)) in week.iter().enumerate() {
            let q = r(b.x + n as f32 * w, b.y, w, b.h);
            let o = ui.click(hid("tm-day", n), r(q.x, q.y, q.w, q.h + 24.));
            let on = 6 - n == self.back_days;
            let h = (b.h * *v as f32 / most).max(if *v > 0 { 3. } else { 0. });
            ui.c.rr4(R::center(q.cx(), b.bottom() - h / 2., (w * 0.56).min(44.), h), [5., 5., 1., 1.], if on { th.accent } else { th.accent.a(if o.hover { 0.55 } else { 0.36 }) });
            ui.c.text(r(q.x, b.bottom() + 5., w, 16.), &d.format("%a").to_string(), F(11., if on { SEMI } else { REG }), if on { th.text } else { th.text2 }, Al::C);
            if o.clicked { self.back_days = 6 - n }
        }
        if mean > 0 { let mut x = b.x; while x < b.right() - 40. { ui.c.rect(r(x, y, 4., 1.2), rgb(0x34c759)); x += 8. } }
        // each app, and its limit
        let l = s.top(&day(at));
        f.head(ui, "Apps");
        if l.is_empty() { note(ui, f, "Nothing was counted on this day."); } else {
            let g = f.group(ui, &vec![44.; l.len().min(14)]);
            let top = l[0].2.max(1) as f32;
            for (n, (q, (k, name, v))) in g.iter().zip(&l).enumerate() {
                let i = R::center(q.x + 13., q.cy(), 28., 28.);
                let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                ui.cx.icons.app(ui.c, k, name, "", i, 1., st, dk);
                ui.c.text(r(q.x + 36., q.y + 6., q.w - 250., 18.), &fit(name, F(13., REG), q.w - 252., false), F(13., REG), th.text, Al::L);
                let t = r(q.x + 36., q.y + 29., (q.w - 250.).max(60.), 4.);
                ui.c.rr(t, 2., th.text.a(0.08));
                ui.c.rr(r(t.x, t.y, (t.w * *v as f32 / top).max(4.), 4.), 2., th.accent);
                ui.c.text(r(q.right() - 210., q.y, 104., q.h), &wy::long(*v), F(12.4, REG), th.text2, Al::Rt);
                let lim = c.limits.get(k).copied();
                ui.picker(hid("tm-lim", n), q.right(), q.cy(), &lim.map_or("No limit".to_string(), |m| wy::long(m as u32 * 60)), || [0u16, 15, 30, 45, 60, 90, 120, 180, 240].iter().map(|m| Item::new(&if *m == 0 { "No limit".into() } else { wy::long(*m as u32 * 60) }, Cmd::App("time-limit".into(), format!("{m}:{k}"))).on(lim.unwrap_or(0) == *m)).collect());
            }
        }
        let g = f.group(ui, &[46., 46.]);
        c.limits_ask = sw(ui, g[0], "Hide the app at its limit", "Otherwise there is only a note. You can always go on for 15 minutes more", c.limits_ask);
        if act(ui, g[1], "Turn off Screen Time", "What was counted is deleted", "Turn Off…") { ui.cx.send(Cmd::Show(Popup::Alert("Turn off Screen Time?".into(), "Everything it counted is deleted.".into(), "Turn Off".into(), Box::new(Cmd::App("time-off".into(), String::new()))))) }
    }

    // ------------------------------------------------------------ screen saver

    pub(super) fn savers(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let names: Vec<String> = std::iter::once(String::new()).chain(crate::live::ALL.iter().map(|l| l.0.to_string())).chain(["Pictures".to_string()]).collect();
        // the one that is chosen, large
        let b = r(f.x + f.w / 2. - 150., f.y + 2., 300., 176.);
        let thumb = |ui: &mut Ui, n: &str, b: R, k: f32| match crate::live::index(n) {
            Some(i) => {
                let key = format!("live-{i}");
                let p = match ui.cx.walls.get(&key) { Some(p) => p.clone(), None => { let p = std::sync::Arc::new(crate::live::still(i, 21., 288, 180)); ui.cx.walls.insert(key, p.clone()); p } };
                ui.c.cover(&p, b, k)
            }
            None => { ui.c.rr_grad(b, k, rgb(if n.is_empty() { 0x3a3a3e } else { 0x3f86d8 }), rgb(if n.is_empty() { 0x1f1f22 } else { 0x7fc4e8 }), false); ui.c.sym_w(if n.is_empty() { "moon" } else { "images" }, b.cx(), b.cy(), b.h * 0.34, Col::WHITE.a(0.8), 1.8) }
        };
        ui.c.shadow(b, 12., 16., 5., Col::BLACK.a(0.22));
        thumb(ui, &c.saver, b, 12.);
        if !c.saver.is_empty() && c.saver_clock { ui.c.text(R::center(b.cx(), b.y + 46., 200., 40.), &crate::clock::now().format(if c.clock_24h { "%H:%M" } else { "%-I:%M" }).to_string(), F(30., SEMI), Col::WHITE.a(0.94), Al::C); }
        f.y += 190.;
        ui.c.text(r(f.x, f.y, f.w, 20.), if c.saver.is_empty() { "No Screen Saver" } else { &c.saver }, F(14., SEMI), th.text, Al::C);
        f.y += 28.;
        if !c.saver.is_empty() && ui.button(hid("sv-try", 0), r(f.x + f.w / 2. - 50., f.y, 100., 26.), "Preview", false) { ui.cx.send(Cmd::App("saver".into(), c.saver.clone())) }
        f.y += 40.;
        let n = ((f.w + 10.) / 118.).floor().max(2.);
        let w = (f.w - (n - 1.) * 10.) / n;
        for (i, name) in names.iter().enumerate() {
            let q = r(f.x + (i as f32 % n) * (w + 10.), f.y + (i as f32 / n).floor() * (w * 0.6 + 30.), w, w * 0.6);
            thumb(ui, name, q, 8.);
            if c.saver == *name { ui.c.stroke(q.inset(-2.), 10., 2.6, th.accent) }
            ui.c.text(r(q.x, q.bottom() + 5., q.w, 16.), if name.is_empty() { "None" } else { name }, F(11.4, if c.saver == *name { SEMI } else { REG }), th.text, Al::C);
            if ui.click(hid("sv-pick", i), q).clicked { c.saver = name.clone() }
        }
        f.y += (names.len() as f32 / n).ceil() * (w * 0.6 + 30.) + 8.;
        let g = f.group(ui, &[46., 46.]);
        lab(ui, g[0], "Start after", "Not during films, games or calls, and not on battery");
        let v = [2u32, 5, 10, 20, 60];
        if let Some(i) = ui.segmented(hid("sv-min", 0), r(g[0].right() - 260., g[0].cy() - 12., 260., 24.), &["2 min", "5 min", "10 min", "20 min", "1 h"], v.iter().position(|n| *n == c.saver_after).unwrap_or(2), false) { c.saver_after = v[i] }
        c.saver_clock = sw(ui, g[1], "Show the time", "", c.saver_clock);
    }

    // ------------------------------------------------------------ spotlight, words, accounts

    pub(super) fn spot(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        self.hero(ui, f, "Finds apps, files, settings and what you wrote, and does small things right away. Open it with the Windows key, or with the Windows key and Space.");
        f.head(ui, "What It Shows");
        let l = [("Applications", "layout-grid", 0x0a84ff, "Apps"), ("Files", "folder", 0x32ade6, "Files and folders"), ("Actions", "zap", 0x5e5ce6, "Actions and shortcuts"), ("Calculator", "calculator", 0xff9500, "Sums and conversions"), ("Notes", "notebook-pen", 0xffcc00, "Notes"), ("Reminders", "list", 0x0a84ff, "Reminders"), ("Calendar", "calendar", 0xff3b30, "Events"), ("Contacts", "user", 0x8e8e93, "Contacts"), ("Web", "globe", 0x34c759, "A web search at the end")];
        let g = f.group(ui, &vec![38.; l.len()]);
        for (q, (k, s, h, t)) in g.iter().zip(l) {
            dot(ui, R::center(q.x + 11., q.cy(), 21., 21.), s, h);
            let on = !c.spot_off.iter().any(|x| x == k);
            let id = hid("sp-on", 0) ^ hid(k, 3);
            ui.c.text(r(q.x + 31., q.y, q.w, q.h), t, F(13., REG), ui.cx.th.text, Al::L);
            if ui.toggle(id, q.right(), q.cy(), on) { if on { c.spot_off.push(k.into()) } else { c.spot_off.retain(|x| x != k) } }
        }
        let g = f.group(ui, &[46.]);
        c.clips = sw(ui, g[0], "Keep what I copy", "Spotlight can bring it back. Passwords are never kept", c.clips);
        note(ui, f, "What you type stays on this PC. Only when you choose the web search does it go to the search engine.");
    }
    pub(super) fn words(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        f.head(ui, "Text Replacement");
        let g = f.tall(ui, &vec![36.; c.words.len() + 1]);
        let mut gone = None;
        for (n, (q, w)) in g.iter().zip(c.words.clone()).enumerate() {
            ui.c.text(r(q.x, q.y, 130., q.h), &fit(&w.0, F(13., MED), 126., false), F(13., MED), th.text, Al::L);
            ui.c.sym_w("arrow-right", q.x + 142., q.cy(), 12., th.text2, 2.);
            ui.c.text(r(q.x + 160., q.y, q.w - 190., q.h), &fit(&w.1, F(13., REG), q.w - 192., false), F(13., REG), th.text2, Al::L);
            let k = R::center(q.right() - 9., q.cy(), 22., 22.);
            if ui.click(hid("wd-x", n), k).clicked { gone = Some(n) }
            ui.c.sym_w("x", k.cx(), k.cy(), 13., th.text2, 2.2)
        }
        if let Some(n) = gone { c.words.remove(n); }
        let q = g[g.len() - 1];
        let (a, b) = (r(q.x, q.cy() - 12.5, 124., 25.), r(q.x + 134., q.cy() - 12.5, q.w - 200., 25.));
        for (n, (b, h)) in [(a, "omw"), (b, "On my way!")].into_iter().enumerate() { ui.c.rr(b, 6., th.ctl); let mut s = std::mem::take(&mut self.typed[n]); ui.field(hid("wd-new", n), b, &mut s, h, F(12.8, REG), true); self.typed[n] = s }
        let ok = self.typed[0].trim().chars().count() > 1 && !self.typed[0].trim().contains(char::is_whitespace) && !self.typed[1].is_empty();
        if ui.button(hid("wd-add", 0), r(q.right() - 58., q.cy() - 12.5, 58., 25.), "Add", ok) && ok { let k = self.typed[0].trim().to_string(); c.words.retain(|w| w.0 != k); c.words.push((k, self.typed[1].clone())); self.typed = Default::default() }
        note(ui, f, "Works in every app: type the short word and a space. SimpleOS looks only at the last few letters, forgets them right away, and doesn't look at all while this list is empty.");
    }
    pub(super) fn nets_accounts(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        self.hero(ui, f, "Accounts that Mail, Calendar and the other apps use. Their passwords are kept by Windows, and only used to talk to your provider.");
        if !c.mail.is_empty() {
            let g = f.group(ui, &vec![46.; c.mail.len()]);
            for (q, a) in g.iter().zip(&c.mail) { dot(ui, R::center(q.x + 13., q.cy(), 26., 26.), "mail", 0x0a84ff); ui.c.text(r(q.x + 36., q.cy() - 16., q.w - 50., 17.), &a.mail, F(13., REG), th.text, Al::L); ui.c.text(r(q.x + 36., q.cy() + 1., q.w - 50., 16.), "Mail", F(11.4, REG), th.text2, Al::L); }
        }
        f.head(ui, "Add an Account");
        let g = f.group(ui, &[46., 46., 46.]);
        for (n, (q, (s, h, t, d))) in g.iter().zip([("mail", 0x0a84ff, "Mail", "Any provider with IMAP, also with an app password"), ("user", 0x5a6cf0, "Simple Account", "Keeps your settings the same on all your PCs"), ("cloud", 0x1f8fff, "Simple Drive", "The same files on all your PCs")]).enumerate() {
            dot(ui, R::center(q.x + 13., q.cy(), 26., 26.), s, h);
            ui.c.text(r(q.x + 36., q.cy() - 16., q.w - 130., 17.), t, F(13., REG), th.text, Al::L);
            ui.c.text(r(q.x + 36., q.cy() + 1., q.w - 130., 16.), d, F(11.4, REG), th.text2, Al::L);
            if ui.button(hid("na-add", n), r(q.right() - 76., q.cy() - 12., 76., 24.), if n == 0 { "Add…" } else { "Open" }, false) { match n { 0 => ui.cx.send(Cmd::App("mail".into(), "add".into())), 1 => self.show("Simple Account"), _ => self.show("Simple Drive") } }
        }
    }
}
fn app_name(ui: &Ui, exe: &str) -> String { ui.cx.sys.known.iter().find(|a| a.0 == exe).map(|a| a.1.clone()).unwrap_or_else(|| exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim_end_matches(".exe").into()) }
