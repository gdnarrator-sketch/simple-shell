// The page of one app, as its owner drew it: what it is, how it looks, what is new, what it knows about you.
/// What an app of ours shows on its pictures: a line, and what is done before the picture is taken.
fn scenes(k: &str) -> &'static [(&'static str, &'static str)] {
    match k {
        "cut" => &[("Your films, on a timeline that keeps itself tidy", "pose:0|pick:1"), ("Color, with a wheel for shadows and lights", "pose:0|layout:1|page:2|pick:1"), ("Say what you want, and it is done", "pose:0|part:6|ask:Make it warmer"), ("Titles that bend the light", "pose:0|pick:5|part:1"), ("At home, wherever you come from", "pose:0|layout:3|pick:2")],
        "design" => &[("Screens, posters and logos on endless pages", "pose"), ("Work on it with everybody", "pose|share"), ("Tools where your hand is", "pose:menu"), ("Glass you can bend yourself", "pose:drop")],
        _ => &[("Made for SimpleOS", "")],
    }
}
const PAD: f32 = 26.;
impl Store {
    /// The two round buttons, and the bar that comes when the top of the page is gone.
    fn page_head(&mut self, ui: &mut Ui, v: R, off: f32, i: &Ware) {
        let th = ui.cx.th.clone();
        let k = ui.anim(hid("st-bar", 0), (off > 104.) as u8 as f32, 14.);
        let b = r(v.x, v.y, v.w, 46.);
        if k > 0.01 {
            ui.c.push(r(b.x, b.y, b.w, b.h + 1.), k);
            ui.c.rect(b, if th.gate() { th.pane } else { th.win }.a(0.94));
            ui.c.rect(r(b.x, b.bottom(), b.w, 0.7), th.sep);
            let f = F(14., SEMI);
            let w = measure(i.name, f).min(b.w - 330.);
            let x = b.cx() - (w + 28.) / 2.;
            self.icon(ui, i, r(x, b.cy() - 10., 20., 20.));
            ui.c.text(r(x + 28., b.y, w + 8., b.h), &fit(i.name, f, w + 4., false), f, th.text, Al::L);
            ui.c.pop();
            if k > 0.6 { self.big_button(ui, hid("st-get", 9), r(b.right() - 126., b.cy() - 14., 66., 28.), i) }
        }
        for (n, s) in ["chevron-left", "share"].into_iter().enumerate() {
            let c = R::center(if n == 0 { b.x + 27. } else { b.right() - 29. }, b.cy(), 32., 32.);
            let o = ui.click(hid("st-round", n), c);
            ui.c.shadow(c, 16., 7., 1.5, Col::BLACK.a(if th.dark { 0.5 } else { 0.16 }));
            ui.c.circle(c.cx(), c.cy(), 16., if th.dark { rgb(0x3a3a3e) } else { Col::WHITE }.mix(th.text, if o.hover { 0.07 } else { 0. }));
            ui.c.ring(c.cx(), c.cy(), 16., 0.6, th.text.a(0.10));
            if n == 0 { window::chev(ui, c.cx() - 0.9, c.cy(), false, th.text.a(0.95)) } else { ui.c.sym_w(s, c.cx(), c.cy(), 16., th.text.a(0.9), 2.) }
            if !o.clicked { continue }
            if n == 0 { self.at = self.back.pop().unwrap_or(At::Discover) } else {
                let t = match i.from { Src::Win(id) => format!("{}: {}", i.name, self.facts.get(id).and_then(|f| f.get("homepage")).cloned().unwrap_or(format!("winget install {id}"))), _ => format!("{}, free in the App Store of SimpleOS", i.name) };
                ui.cx.send(Cmd::CopyText(t));
                self.say("Copied. You can send it to somebody now.")
            }
        }
        if ui.key(Key::Esc) { self.at = self.back.pop().unwrap_or(At::Discover) }
    }
    /// The blue one.
    fn big_button(&mut self, ui: &mut Ui, id: u64, b: R, i: &Ware) {
        let th = ui.cx.th.clone();
        let s = self.state(ui.cx, i.from);
        if s == State::Going { return self.button(ui, id, b.right(), b.cy(), i.from, i.name, i.by, false) }
        let o = ui.click(id, b);
        ui.c.rr(b, b.h / 2., th.accent.mix(Col::BLACK, if o.held { 0.18 } else if o.hover { 0.07 } else { 0. }));
        ui.c.text(b, match s { State::No => "Get", State::Newer => "Update", _ => "Open" }, F(13.6, SEMI), Col::WHITE, Al::C);
        // what it does is the same as for the small ones
        if o.clicked { self.press(ui, s, i.from, i.name, i.by) }
    }
    fn press(&mut self, ui: &mut Ui, s: State, from: Src, name: &str, by: &str) {
        match (s, from) {
            (State::Have, Src::Ours(k) | Src::Extra(k)) => ui.cx.send(Cmd::Launch(k.into(), name.into())),
            (State::Have, Src::Win(_)) => match ui.cx.sys.apps.iter().find(|a| a.name.to_lowercase().starts_with(&name.to_lowercase())).map(|a| (a.key.clone(), a.path.clone())) { Some((k, p)) => ui.cx.send(Cmd::Launch(k, p)), None => self.say("It is installed. You find it among your apps.") },
            (State::Newer, Src::Win(k)) => self.get(k, true),
            (_, Src::Extra(k)) => { self.going.insert(k.into()); ui.cx.send(Cmd::App("got".into(), format!("+{k}"))) }
            (_, Src::Win(k)) => self.ask(ui, k, name, by),
            _ => {}
        }
    }
    fn app_page(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32, i: &Ware, v: R) {
        let th = ui.cx.th.clone();
        let (x, w) = (x - 38. + PAD + 8., w + 76. - 2. * PAD - 16.);
        let blue = th.accent;
        let ours = !matches!(i.from, Src::Win(_));
        if let Src::Win(id) = i.from { if !self.facts.contains_key(id) { self.facts.insert(id.into(), HashMap::new()); let k = id.to_string(); self.work(["show", "--id", id, "-e", "--source", "winget"].map(String::from).to_vec(), move |r| News::Facts(k, r.map(|t| mk::facts(&t.1)).unwrap_or_default())) } }
        let f = if let Src::Win(id) = i.from { self.facts.get(id).cloned().unwrap_or_default() } else { HashMap::new() };
        let fact = |k: &str| f.get(k).filter(|v| !v.is_empty()).cloned();
        let link = |k: &str| fact(k).filter(|u| u.starts_with("https://") && !u.contains(char::is_whitespace));
        // ---- the top
        *y -= 12.;
        self.icon(ui, i, r(x + 2., *y, 104., 104.));
        ui.c.text(r(x + 146., *y - 1., w - 150., 34.), &fit(i.name, F(25., BOLD), w - 150., false), F(25., BOLD), th.text, Al::L);
        ui.c.text(r(x + 146., *y + 31., w - 150., 22.), i.what, F(14.6, REG), th.text2, Al::L);
        self.big_button(ui, hid("st-get", 0), r(x + 146., *y + 73., 64., 29.), i);
        let s = self.state(ui.cx, i.from);
        if s != State::No && s != State::Going && !matches!(i.from, Src::Ours(_)) {
            let b = r(x + 220., *y + 73., 90., 29.);
            let o = ui.click(hid("st-rm", 0), b);
            ui.c.text(r(b.x + 8., b.y, b.w, b.h), "Remove…", F(13., MED), blue.a(if o.hover { 0.7 } else { 1. }), Al::L);
            if o.clicked {
                let (what, more) = match i.from { Src::Extra(k) => (Cmd::App("got".into(), format!("-{k}")), "What you made with it stays."), Src::Win(k) => (todo("store", &format!("remove:{k}")), "Its own uninstaller takes it off this PC."), _ => (Cmd::Dismiss, "") };
                ui.cx.send(Cmd::Show(Popup::Alert(format!("Remove {}?", i.name), more.into(), "Remove".into(), Box::new(what))))
            }
        }
        *y += 122.;
        ui.c.rect(r(x, *y, w, 0.7), th.sep);
        // ---- five things at a glance
        let shelf = mk::SHELVES.iter().find(|s| s.0 == i.shelf).unwrap();
        let ver = if ours { crate::update::pretty(crate::update::VERSION) } else { fact("version").unwrap_or("–".into()) };
        let glance: [(&str, String, &str, String); 5] = if ours { [("AGE RATING", "4+".into(), "", "For Everybody".into()), ("CATEGORY", String::new(), shelf.2, shelf.1.into()), ("DEVELOPER", String::new(), "id-card", i.by.into()), ("LANGUAGE", "EN".into(), "", "English".into()), ("SIZE", "0".into(), "", "MB, Built In".into())] } else { [("VERSION", ver.clone(), "", "Newest".into()), ("CATEGORY", String::new(), shelf.2, shelf.1.into()), ("DEVELOPER", String::new(), "id-card", i.by.into()), ("COMES FROM", String::new(), "package", "winget".into()), ("PRICE", "Free".into(), "", fact("license").map_or("No Cost".into(), |l| fit(&l, F(12., REG), w / 5. - 10., false)))] };
        let cw = w / 5.;
        for (n, (a, b, s, c)) in glance.iter().enumerate() {
            let q = r(x + n as f32 * cw, *y + 14., cw, 70.);
            ui.c.text(r(q.x, q.y, cw, 18.), a, F(11.4, SEMI), th.text3, Al::C);
            if s.is_empty() { ui.c.text(r(q.x + 4., q.y + 20., cw - 8., 28.), &fit(b, F(21., SEMI), cw - 10., false), F(21., SEMI), th.text2, Al::C); } else { ui.c.sym_w(s, q.cx(), q.y + 34., 22., th.text2, 2.) }
            ui.c.text(r(q.x + 4., q.y + 48., cw - 8., 20.), &fit(c, F(12.2, REG), cw - 10., false), F(12.2, REG), th.text2, Al::C);
        }
        *y += 116.;
        // ---- how it looks
        if let Src::Ours(k) | Src::Extra(k) = i.from { if let Some(a) = app(k) { self.shots(ui, x, w, y, a, v) } }
        ui.c.sym_w("laptop", x + 12., *y + 11., 17., th.text2, 1.9);
        ui.c.text(r(x + 31., *y, 200., 22.), "PC", F(13.2, MED), th.text2, Al::L);
        *y += 62.;
        // ---- what it is, and who makes it
        let side = 150.;
        let t = if ours { i.about.to_string() } else { fact("description").unwrap_or(format!("{}. It is made by {} and is free.", i.what, i.by)) };
        let t = if matches!(i.from, Src::Win(_)) { t.chars().take(1400).collect() } else { t };
        let fd = F(13., REG);
        let tw = (w - side - 60.).min(690.);
        let lines = t.split('\n').map(|p| wrap(p, fd, tw, 60).len().max(1)).sum::<usize>();
        let most = if self.all { 60 } else { 4 };
        let mut n = 0;
        let mut yy = *y;
        for p in t.split('\n') { if n >= most { break } let l = wrap(p, fd, tw, 60).len().max(1).min(most - n); ui.c.para(r(x, yy, tw, 40.), p, fd, th.text, 18., l, Al::L); n += l; yy += l as f32 * 18. }
        if lines > most { let b = r(x + tw + 4., yy - 19., 40., 18.); if ui.click(hid("st-more", 0), b).clicked { self.all = true } ui.c.text(b, "more", F(13., MED), blue, Al::L); }
        let right = x + w;
        ui.c.text(r(right - 220., *y - 1., 220., 18.), i.by, F(13., MED), blue, Al::Rt);
        let mut sy = *y + 27.;
        for (n, s, u) in [("Website", "compass", if ours { Some("https://github.com/gdnarrator-sketch/simple-shell".to_string()) } else { link("homepage").or(link("publisher url")) }), ("Support", "circle-help", if ours { None } else { link("publisher support url") })] {
            if u.is_none() && !(ours && n == "Support") { continue }
            let b = r(right - 100., sy, 100., 22.);
            let o = ui.click(hid("st-link", 0) ^ hid(n, 1), b);
            let c = if o.hover { th.text } else { th.text2 };
            ui.c.text(r(b.x, b.y, b.w - 25., b.h), n, F(13.8, REG), c, Al::Rt);
            ui.c.sym_w(s, b.right() - 9., b.cy(), 16.5, c, 1.8);
            if o.clicked { ui.cx.send(match u { Some(u) => Cmd::Uri(u), None => Cmd::Docs(String::new()) }) }
            sy += 24.
        }
        *y = yy.max(sy) + 34.;
        // ---- the parts below, each with a line above it
        let head = |ui: &mut Ui, y: &mut f32, t: &str, more: &str, id: usize| -> bool {
            ui.c.rect(r(x, *y, w, 0.7), th.sep);
            ui.c.text(r(x, *y + 13., w, 26.), t, F(18.6, SEMI), th.text, Al::L);
            let mut hit = false;
            if !more.is_empty() { let f = F(13.4, MED); let b = r(right - measure(more, f) - 4., *y + 14., measure(more, f) + 6., 24.); let o = ui.click(hid("st-sec", id), b); ui.c.text(b, more, f, blue.a(if o.hover { 0.7 } else { 1. }), Al::L); hit = o.clicked }
            *y += 52.;
            hit
        };
        head(ui, y, "Ratings & Reviews", "", 0);
        ui.c.text(r(x, *y - 4., w, 20.), "This app hasn't received enough ratings or reviews to display an overview.", fd, th.text, Al::L);
        *y += 52.;
        let notes = fact("release notes url");
        if head(ui, y, "What's New", if ours { "Version History" } else if notes.is_some() { "Version History" } else { "" }, 1) { match &notes { Some(u) if u.starts_with("https://") => ui.cx.send(Cmd::Uri(u.clone())), _ => ui.cx.send(Cmd::Settings("Software Update".into())) } }
        let news = match i.from { Src::Extra(_) => "Its first version. Everything in it is new.".to_string(), Src::Ours(_) => "Part of SimpleOS, so it gets better with every update.".to_string(), _ => fact("release notes").map_or("Its makers didn't write down what changed.".into(), |n| n.lines().take(6).collect::<Vec<_>>().join(" ")) };
        let h = ui.c.para(r(x, *y - 4., w - 190., 90.), &news, fd, th.text, 18., 5, Al::L);
        ui.c.text(r(right - 190., *y - 4., 190., 20.), &format!("Version {ver}"), fd, th.text2, Al::Rt);
        *y += h.max(18.) + 34.;
        // ---- privacy
        if head(ui, y, "App Privacy", if ours { "See Details" } else if link("privacy url").is_some() { "See Details" } else { "" }, 2) { match link("privacy url") { Some(u) => ui.cx.send(Cmd::Uri(u)), None => ui.cx.send(Cmd::Settings("Privacy & Security".into())) } }
        let say = if ours { "SimpleOS says about itself what is written below. The code is open, so anybody can look whether it is true." } else { "SimpleOS doesn't know what this app collects, and its makers haven't told us. Their privacy policy says more." };
        let h = ui.c.para(r(x, *y - 4., w.min(820.), 60.), say, F(12.8, REG), th.text2, 18., 3, Al::L);
        *y += h + 10.;
        let c = r(x, *y, (w - 20.) / 2., if ours { 176. } else { 132. });
        ui.c.rr(c, 14., th.text.a(0.045));
        ui.c.sym_w(if ours { "shield-check" } else { "circle-help" }, c.cx(), c.y + 36., 34., blue, 1.7);
        ui.c.text(r(c.x, c.y + 60., c.w, 22.), if ours { "Data Not Collected" } else { "Not Stated" }, F(14.6, SEMI), th.text, Al::C);
        ui.c.para(r(c.x + 30., c.y + 86., c.w - 60., 40.), if ours { "Nothing you do in this app leaves your PC, unless you share it yourself." } else { "Look at the website before you give it anything important." }, F(12.8, REG), th.text2, 17., 2, Al::C);
        if ours { for (n, (s, t)) in [("map-pin", "No location"), ("chart", "No usage data")].into_iter().enumerate() { let q = r(c.x + 30. + n as f32 * (c.w - 60.) / 2., c.bottom() - 40., (c.w - 60.) / 2., 22.); ui.c.sym_w(if s == "chart" { "activity" } else { s }, q.x + 9., q.cy(), 14., th.text, 2.); ui.c.text(r(q.x + 25., q.y, q.w, q.h), t, F(12.8, REG), th.text, Al::L); } }
        *y = c.bottom() + 36.;
        head(ui, y, "Accessibility", "", 3);
        ui.c.text(r(x, *y - 4., w, 20.), if ours { "Works with Reduce Motion and every accent color." } else { "The developer has not yet indicated which accessibility features this app supports." }, F(12.8, REG), th.text2, Al::L);
        *y += 50.;
        // ---- the table
        head(ui, y, "Information", "", 4);
        let id = if let Src::Win(id) = i.from { id } else { "" };
        let l: Vec<(&str, String, Option<String>)> = vec![
            ("Seller", i.by.into(), None),
            ("Size", if ours { "Comes with SimpleOS".into() } else { "Its installer decides".into() }, None),
            ("Category", shelf.1.into(), None),
            ("Compatibility", "Works on this PC".into(), Some(if ours { "SimpleOS 27 or later".into() } else { fact("installer type").map_or("Windows 10 or later".into(), |t| format!("Windows, as {t}")) })),
            ("Languages", "English".into(), Some(if ours { "More languages are on their way.".into() } else { "Most apps for Windows speak more than one language.".into() })),
            if ours { ("Age Rating", "4+".into(), Some("Nothing in it that anybody would have to be kept from.".into())) } else { ("License", fact("license").unwrap_or("On its website".into()), link("license url")) },
            ("Copyright", if ours { "© 2026 SimpleOS".into() } else { fact("copyright").unwrap_or(format!("© {}", i.by)) }, None),
            if ours { ("Identifier", format!("simpleos.{}", key_of(i)), None) } else { ("Identifier", id.into(), None) },
        ];
        let cw = (w - 20.) / 2.;
        for (n, (a, b, more)) in l.iter().enumerate() {
            let q = r(x + (n % 2) as f32 * (cw + 20.), *y - 2., cw, 60.);
            let open = self.out & (1 << n) != 0;
            ui.c.text(r(q.x, q.y, cw, 18.), a, F(12.8, REG), th.text2, Al::L);
            ui.c.text(r(q.x, q.y + 18., cw - 24., 18.), &fit(b, fd, cw - 26., false), fd, th.text, Al::L);
            if let Some(m) = more {
                let o = ui.click(hid("st-info", n), r(q.x, q.y, cw, 38.));
                ui.c.sym_w(if open { "chevron-up" } else { "chevron-down" }, q.right() - 10., q.y + 10., 13., th.text2, 2.);
                if o.clicked { self.out ^= 1 << n }
                if open { ui.c.text(r(q.x, q.y + 35., cw, 18.), &fit(m, F(12.2, REG), cw - 10., false), F(12.2, REG), th.text2, Al::L); }
            }
            if n % 2 == 1 { *y += 66. }
        }
        *y += 10.;
        // what SimpleOS has itself for the same thing
        if !ours {
            self.heading(ui, x, y, w, "From SimpleOS");
            *y += self.list(ui, x, *y, w, &mk::own_for(i), v, "st-own") + 14.
        }
    }
    /// Pictures of the app on black, two at a time, and the next one looking in.
    fn shots(&mut self, ui: &mut Ui, x: f32, w: f32, y: &mut f32, a: &'static App, v: R) {
        let th = ui.cx.th.clone();
        let l = scenes(a.key);
        let cw = if l.len() > 1 { (w - 20.) / 2. } else { (w * 0.72).min(720.) };
        let h = cw * 0.625;
        let last = l.len().saturating_sub(2);
        self.shot = self.shot.min(last);
        let at = ui.anim(hid("st-shot", 0), self.shot as f32, 10.);
        let s = ui.c.s.clamp(1., 1.5);
        let (pw, ph) = ((cw * s) as u32, (h * s) as u32);
        let mut one = false;
        for (n, (t, acts)) in l.iter().enumerate() {
            let q = r(x + (n as f32 - at) * (cw + 20.), *y, cw, h);
            if q.right() < v.x || q.x > v.right() || q.y > v.bottom() || q.bottom() < v.y { continue }
            let key = format!("shot-{}-{n}-{}", a.key, th.dark);
            let had = self.art.contains_key(&format!("{key} {pw} {ph}"));
            // one after the other, so that the page is there at once
            if !had && one { ui.c.rr(q, 10., Col::BLACK); ui.m.blink = true; ui.m.pace = 0.02; continue }
            one |= !had;
            let p = self.picture(ui, &key, pw, ph, |ui| shot(ui, a, t, acts, pw, ph));
            ui.c.image_rr(&p, q, 10., 1.);
            ui.c.stroke(q, 10., 0.7, th.text.a(0.12))
        }
        if l.len() > 2 { for (d, s) in [(-1i32, "chevron-left"), (1, "chevron-right")] {
            let to = self.shot as i32 + d;
            if to < 0 || to > last as i32 { continue }
            let b = R::center(if d < 0 { x + 2. } else { x + w }, *y + h * 0.43, 27., 52.);
            let o = ui.click(hid("st-sh", (d + 1) as usize), b);
            ui.c.rr(b, 9., Col(150, 150, 154, if o.hover { 235 } else { 190 }));
            ui.c.sym_w(s, b.cx(), b.cy(), 21., rgb(0x1c1c1e), 2.4);
            if o.clicked { self.shot = to as usize }
        } }
        *y += h + 25.
    }
}
/// The app on black, with a line above it.
fn shot(ui: &mut Ui, a: &'static App, line: &str, acts: &str, w: u32, h: u32) -> Pixmap {
    let (fw, fh) = (w as f32, h as f32);
    let mut o = back(w, h, rgb(0x101014), rgb(0x050506), (0.5, 0.0, rgb(0x2b2b36)));
    let ih = fh * 0.80;
    let iw = (ih * a.size.0 / a.size.1).min(fw * 0.90);
    let ih = iw * a.size.1 / a.size.0;
    let p = look_at(ui, a, iw as u32, ih as u32, acts);
    let mut c = Canvas::new(w, h, 1.);
    let q = r((fw - iw) / 2., fh * 0.155, iw, ih);
    c.shadow(q, fw * 0.014, fw * 0.03, fw * 0.01, Col::BLACK.a(0.8));
    c.image_rr(&Arc::new(p), q, fw * 0.014, 1.);
    c.stroke(q, fw * 0.014, fw * 0.0014, Col::WHITE.a(0.16));
    let f = F(fw * 0.028, MED);
    c.text(r(0., fh * 0.045, fw, fh * 0.08), &fit(line, f, fw * 0.92, false), f, Col::WHITE.a(0.95), Al::C);
    o.draw_pixmap(0, 0, c.px.as_ref(), &Default::default(), Default::default(), None);
    o
}
