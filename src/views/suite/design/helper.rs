// The helper: says what one would like in words, and it draws or changes it. It works on this PC with a set of layouts and
// rules of its own; nothing is sent anywhere.
struct Taste { back: Rgba, ink: Rgba, dim: Rgba, card: Rgba, main: Rgba, on: Rgba, round: f32, glass: bool }
fn taste(t: &str) -> Taste {
    let dark = ["dark", "night", "black"].iter().any(|w| t.contains(w));
    let hue = [("red", 0xe5352b), ("orange", 0xff8a1f), ("yellow", 0xf2b705), ("green", 0x2fa84f), ("teal", 0x14a3a3), ("blue", 0x1f6fff), ("indigo", 0x4b3bbf), ("purple", 0x8a4bdb), ("pink", 0xf0529c), ("brown", 0x8b5a3c), ("gray", 0x6b7280)].iter().find(|c| t.contains(c.0)).map_or(0x1f6fff, |c| c.1);
    let c = |v: u32| c4(rgb(v));
    let glass = t.contains("glass");
    Taste { back: c(if dark { 0x111114 } else { 0xffffff }), ink: c(if dark { 0xffffff } else { 0x16181d }), dim: c(if dark { 0xa0a3ab } else { 0x6b7280 }), card: c(if dark { 0x1e1e23 } else { 0xf3f4f6 }), main: c(hue), on: c(if rgb(hue).luma() > 0.62 { 0x16181d } else { 0xffffff }), round: if t.contains("sharp") || t.contains("square") { 0. } else if t.contains("round") || glass { 22. } else { 14. }, glass }
}
/// A color that goes well beside another one: warm ones turn towards red and pink, cold ones towards violet.
fn beside(c: Rgba) -> [f32; 3] {
    let mut v = to_hsv(col(c));
    v[0] = (v[0] + if v[0] < 0.2 { 0.91 } else if v[0] < 0.42 { 0.12 } else if v[0] < 0.78 { 0.12 } else { 0.1 }) % 1.;
    v
}
struct Pen2<'a> { d: &'a mut Doc, t: Taste }
impl Pen2<'_> {
    fn node(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, c: Option<Rgba>) -> Node { Node { id: self.d.id(), name: name.into(), x, y, w, h, fills: c.map(Paint::solid).into_iter().collect(), ..Default::default() } }
    fn text(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: u16, c: Rgba, align: u8) -> Node {
        let k = Words { text: s.into(), size, weight, align, auto: false, ..Default::default() };
        let h = dz::size_of(&k, w).1;
        Node { id: self.d.id(), x, y, w, h, kind: Kind::Text(k), fills: vec![Paint::solid(c)], ..Default::default() }
    }
    fn button(&mut self, s: &str, x: f32, y: f32, w: f32, main: bool) -> Node {
        let (c, on, k) = (if main { self.t.main } else { self.t.card }, if main { self.t.on } else { self.t.ink }, self.t.round);
        let mut b = self.node("Button", x, y, w, 50., Some(c));
        b.kind = Kind::Frame;
        b.round = [k.min(25.); 4];
        if self.t.glass { b.fills[0].see = 0.55; b.fx = vec![Fx { on: true, e: Effect::Glass(Lens { depth: 14., ..Default::default() }) }] }
        let t = self.text(s, 0., 14., w, 17., 600, on, 1);
        b.kids = vec![t];
        b
    }
    fn field(&mut self, s: &str, x: f32, y: f32, w: f32) -> Node {
        let (c, d, k) = (self.t.card, self.t.dim, self.t.round);
        let mut b = self.node(s, x, y, w, 50., Some(c));
        b.kind = Kind::Frame;
        b.round = [k.min(16.); 4];
        let t = self.text(s, 16., 14.5, w - 32., 16., 400, d, 0);
        b.kids = vec![t];
        b
    }
    fn card(&mut self, title: &str, body: &str, x: f32, y: f32, w: f32, h: f32) -> Node {
        let (c, i, d, m, k) = (self.t.card, self.t.ink, self.t.dim, self.t.main, self.t.round);
        let mut b = self.node(title, x, y, w, h, Some(c));
        b.kind = Kind::Frame;
        b.clip = true;
        b.round = [k; 4];
        if self.t.glass { b.fills = vec![Paint { fill: Fill::Solid([255, 255, 255, 40]), ..Default::default() }]; b.fx = vec![Fx { on: true, e: Effect::Glass(Lens { depth: 26., frost: 6., ..Default::default() }) }] }
        let mut o = self.node("Mark", 18., 18., 40., 40., Some(m));
        o.round = [12.; 4];
        let t = self.text(title, 18., 70., w - 36., 18., 600, i, 0);
        let s = self.text(body, 18., 98., w - 36., 14., 400, d, 0);
        b.kids = vec![o, t, s];
        b
    }
    fn page(&mut self, name: &str, w: f32, h: f32) -> Node {
        let c = self.t.back;
        let mut f = self.node(name, 0., 0., w, h, Some(c));
        (f.kind, f.clip, f.shut) = (Kind::Frame, true, false);
        if self.t.glass {
            // glass wants something colorful behind it
            let m = self.t.main;
            let a = self.node("Glow", -w * 0.2, -h * 0.05, w * 0.9, w * 0.9, None);
            let b = self.node("Glow", w * 0.45, h * 0.45, w * 0.8, w * 0.8, None);
            let other = c4(from_hsv({ beside(m) }));
            for (mut n, c) in [(a, m), (b, other)] { n.kind = Kind::Oval; n.fills = vec![Paint::solid(c)]; n.fx = vec![Fx { on: true, e: Effect::Blur(60.) }]; f.kids.push(n) }
        }
        f
    }
}
impl Design {
    /// Draws what the words ask for, or changes what is chosen. Says what it did.
    fn answer(&mut self) {
        let Some((q, _)) = self.ask.clone() else { return };
        let t = q.to_lowercase();
        if t.trim().is_empty() { return }
        if self.tab.is_none() { self.start(Doc::new(), "Untitled", None) }
        let has = self.cur().is_some_and(|o| !o.sel.is_empty());
        let any = |l: &[&str]| l.iter().any(|w| t.contains(w));
        let new = any(&["make a", "make me", "create", "design a", "design me", "draw", "new ", "build", "generate", "add a"]);
        let first = if has && !new { self.tweak(&t) } else { None };
        let said = if let Some(s) = first { s } else if let Some(s) = self.make(&t, &q) { s } else if let Some(s) = self.tweak(&t) { s } else {
            "I can make screens (sign in, profile, settings, player, shop, chat, landing page, dashboard), cards, buttons, icons, posters and logos, and change what is chosen: “bigger”, “rounder”, “glass”, “blue”, “more space”, “dark”, “align left”.".into()
        };
        if let Some(a) = &mut self.ask { *a = (String::new(), said) }
    }
    fn tweak(&mut self, t: &str) -> Option<String> {
        let any = |l: &[&str]| l.iter().any(|w| t.contains(w));
        let much = if any(&["much", "a lot", "way "]) { 2.2 } else if any(&["a bit", "slightly", "a little"]) { 0.5 } else { 1. };
        self.cur().filter(|o| !o.sel.is_empty())?;
        let mut did: Vec<&str> = vec![];
        let hue = [("red", 0xe5352bu32), ("orange", 0xff8a1f), ("yellow", 0xffd02e), ("green", 0x34c759), ("teal", 0x14b8a6), ("blue", 0x1f6fff), ("indigo", 0x5856d6), ("purple", 0x9a4bdb), ("pink", 0xff5fa2), ("brown", 0x8b5a3c), ("white", 0xffffff), ("black", 0x111113), ("gray", 0x8e8e93)].into_iter().find(|c| t.split(|x: char| !x.is_alphabetic()).any(|w| w == c.0));
        fn deep(n: &mut Node, f: &dyn Fn(&mut Node)) { f(n); for k in &mut n.kids { deep(k, f) } }
        if any(&["glass"]) { did.push("made it glass"); self.all(|n| { n.fx.retain(|f| f.e.kind() != 0); n.fx.push(Fx { on: true, e: Effect::Glass(Lens { depth: (n.w.min(n.h) * 0.22).clamp(8., 40.), ..Default::default() }) }); for f in &mut n.fills { f.see = f.see.min(0.22) } }) }
        if any(&["refract", "bend"]) { did.push("bent the light more"); let d = if any(&["less"]) { -0.25 } else { 0.25 } * much; self.all(|n| for f in &mut n.fx { if let Effect::Glass(g) = &mut f.e { g.bend = (g.bend + d).clamp(-1., 1.) } }) }
        if any(&["shadow"]) { let no = any(&["no ", "without", "remove"]); did.push(if no { "took the shadow away" } else { "gave it a shadow" }); self.all(|n| { n.fx.retain(|f| f.e.kind() != 1); if !no { n.fx.push(Fx { on: true, e: Effect::Drop { x: 0., y: 8., blur: 24., spread: 0., col: [0, 0, 0, 60] } }) } }) }
        if any(&["bigger", "larger", "smaller"]) { let k = 1. + if any(&["smaller"]) { -0.17 } else { 0.2 } * much; did.push("changed the size"); self.all(|n| { let (cx, cy) = (n.x + n.w / 2., n.y + n.h / 2.); let (w, h) = (n.w * k, n.h * k); dz::stretch(n, w, h, true); (n.x, n.y) = (cx - w / 2., cy - h / 2.) }) }
        if any(&["round", "softer"]) { did.push("rounded the corners"); self.all(|n| deep(n, &|n| if n.round != [0.; 4] || matches!(n.kind, Kind::Rect | Kind::Frame) { let v = if any(&["less"]) { n.round[0] * 0.5 } else { (n.round[0] * 1.5 + 6. * much).min(n.w.min(n.h) / 2.) }; n.round = [v; 4] })) }
        if any(&["sharp", "square corner"]) { did.push("made the corners sharp"); self.all(|n| deep(n, &|n| n.round = [0.; 4])) }
        if any(&["space", "air", "looser"]) { did.push("gave it more room"); self.all(|n| if n.flow.is_none() && !n.kids.is_empty() { let h = n.h; let l = n.kids.len(); n.kids.sort_by(|a, b| a.y.total_cmp(&b.y)); for (i, k) in n.kids.iter_mut().enumerate() { k.y += i as f32 * 8. * much } n.h = h + (l - 1) as f32 * 8. * much } else if let Some(f) = &mut n.flow { f.gap += 8. * much; f.pad += 6. * much }) }
        if any(&["bold", "heavier"]) { did.push("made the words bolder"); self.all(|n| deep(n, &|n| if let Some(w) = n.words_mut() { w.weight = 700 })) }
        if any(&["dark mode", "darker", "make it dark"]) || t.trim() == "dark" { did.push("turned it dark"); self.all(|n| deep(n, &|n| for f in &mut n.fills { if let Fill::Solid(c) = &mut f.fill { let v = to_hsv(col(*c)); if v[1] < 0.25 { let k = from_hsv([v[0], v[1], 1. - v[2] * 0.93]); *c = [k.0, k.1, k.2, c[3]] } } })) }
        if any(&["gradient"]) { did.push("gave it a gradient"); let h = hue; self.all(|n| if let Some(f) = n.fills.first_mut() { let c = h.map_or(f.fill.first(), |h| c4(rgb(h.1))); let o = c4(from_hsv({ let mut v = beside(c); v[1] = v[1].max(0.5); v })); f.fill = Fill::Linear(vec![(0., c), (1., o)], 135.) }) }
        else if let Some(h) = hue { did.push("changed the color"); let c = c4(rgb(h.1)); self.all(|n| { if n.fills.is_empty() { n.fills.push(Paint::solid(c)) } else { for f in &mut n.fills { if !matches!(f.fill, Fill::Image(..)) { f.fill = Fill::Solid(c) } } } }) }
        for (w, i) in [("left", 0), ("center", 1), ("middle", 1), ("right", 2), ("top", 3), ("bottom", 5)] { if t.contains("align") && t.contains(w) { did.push("lined it up"); self.line_up(i); break } }
        if any(&["distribute", "evenly", "same space"]) { did.push("spread it evenly"); let b = self.cur().and_then(|o| o.bounds())?; self.line_up(if b.2 - b.0 > b.3 - b.1 { 6 } else { 7 }) }
        if any(&["remove", "delete"]) && did.is_empty() { did.push("took it away"); self.drop_all() }
        if did.is_empty() { None } else { Some(format!("Done: I {}. ⌘Z takes it back.", did.join(", "))) }
    }
    fn make(&mut self, t: &str, q: &str) -> Option<String> {
        let any = |l: &[&str]| l.iter().any(|w| t.contains(w));
        // a name in quotes, or after "for" or "called"
        let name = q.split(['"', '“', '”']).nth(1).map(String::from).or_else(|| ["called ", "named ", " for "].iter().find_map(|k| { let i = t.find(k)? + k.len(); let s: String = q.get(i..)?.split([',', '.', '\n']).next()?.trim().trim_start_matches("a ").trim_start_matches("an ").trim_start_matches("the ").into(); (!s.is_empty()).then_some(s) })).map(|s| { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }.chars().take(28).collect::<String>()).unwrap_or_default();
        let brand = if name.is_empty() { "Simple".to_string() } else { name.clone() };
        let a = self.area;
        let o = self.cur()?;
        let mut p = Pen2 { d: &mut o.d, t: taste(t) };
        let (ink, dim, main, card, on) = (p.t.ink, p.t.dim, p.t.main, p.t.card, p.t.on);
        let mut what = "";
        let mut out = if any(&["login", "log in", "sign in", "sign-in", "sign up", "register"]) {
            what = "a sign-in screen";
            let mut f = p.page("Sign In", 390., 844.);
            let mut l = p.node("Logo", 155., 130., 80., 80., Some(if p.t.glass { [255; 4] } else { main }));
            l.round = [22.; 4];
            f.kids.push(l);
            f.kids.push(p.text(&format!("Welcome to {brand}"), 24., 236., 342., 28., 700, ink, 1));
            f.kids.push(p.text("Good to see you. Sign in to go on.", 24., 276., 342., 16., 400, dim, 1));
            f.kids.push(p.field("Email", 24., 340., 342.));
            f.kids.push(p.field("Password", 24., 402., 342.));
            f.kids.push(p.text("Forgot your password?", 24., 464., 342., 14., 500, main, 2));
            f.kids.push(p.button("Sign In", 24., 508., 342., true));
            f.kids.push(p.button("Create an Account", 24., 570., 342., false));
            f
        } else if any(&["profile"]) {
            what = "a profile";
            let mut f = p.page("Profile", 390., 844.);
            let b = p.node("Cover", 0., 0., 390., 220., Some(main));
            f.kids.push(b);
            let mut c = p.node("Picture", 145., 170., 100., 100., Some(card));
            c.kind = Kind::Oval;
            c.strokes = vec![Stroke { paint: Paint::solid(p.t.back), width: 5., place: 2, ..Default::default() }];
            f.kids.push(c);
            f.kids.push(p.text(if name.is_empty() { "Alex Morgan" } else { &brand }, 24., 290., 342., 26., 700, ink, 1));
            f.kids.push(p.text("Draws, climbs, and drinks too much tea.", 24., 326., 342., 15., 400, dim, 1));
            for (i, (n, l)) in [("128", "Posts"), ("4.2K", "Followers"), ("311", "Following")].into_iter().enumerate() { let x = 24. + i as f32 * 114.; f.kids.push(p.text(n, x, 372., 114., 20., 700, ink, 1)); f.kids.push(p.text(l, x, 398., 114., 13., 400, dim, 1)) }
            f.kids.push(p.button("Follow", 24., 436., 166., true));
            f.kids.push(p.button("Message", 200., 436., 166., false));
            for i in 0..6 { let mut n = p.node("Picture", 24. + (i % 3) as f32 * 116., 510. + (i / 3) as f32 * 116., 110., 110., Some(card)); n.round = [12.; 4]; f.kids.push(n) }
            f
        } else if any(&["player", "music", "song"]) {
            what = "a music player";
            let mut f = p.page("Player", 390., 844.);
            let mut c = p.node("Cover", 40., 110., 310., 310., None);
            c.round = [26.; 4];
            c.fills = vec![Paint { fill: Fill::Linear(vec![(0., main), (1., c4(from_hsv({ beside(main) })))], 150.), ..Default::default() }];
            c.fx = vec![Fx { on: true, e: Effect::Drop { x: 0., y: 18., blur: 44., spread: -6., col: [0, 0, 0, 90] } }];
            f.kids.push(c);
            f.kids.push(p.text(if name.is_empty() { "Evening Tides" } else { &brand }, 40., 452., 310., 26., 700, ink, 0));
            f.kids.push(p.text("The Lanterns", 40., 488., 310., 18., 400, dim, 0));
            for (w, c) in [(310., card), (124., main)] { let mut b = p.node("Bar", 40., 546., w, 6., Some(c)); b.round = [3.; 4]; f.kids.push(b) }
            f.kids.push(p.text("1:23", 40., 560., 60., 13., 400, dim, 0));
            f.kids.push(p.text("-2:11", 290., 560., 60., 13., 400, dim, 2));
            let mut b = p.node("Play", 155., 616., 80., 80., Some(main));
            b.kind = Kind::Oval;
            f.kids.push(b);
            let mut t = p.node("Triangle", 183., 638., 32., 36., Some(on));
            (t.kind, t.turn) = (Kind::Poly(3), 90.);
            f.kids.push(t);
            for (x, a) in [(78., -90.), (276., 90.)] { let mut t = p.node("Skip", x, 643., 28., 26., Some(ink)); (t.kind, t.turn) = (Kind::Poly(3), a); f.kids.push(t) }
            f
        } else if any(&["settings", "preferences"]) {
            what = "a settings screen";
            let mut f = p.page("Settings", 390., 844.);
            f.kids.push(p.text("Settings", 24., 80., 342., 34., 700, ink, 0));
            let hues = [0x1f6fffu32, 0xe5352b, 0x34c759, 0xff8a1f, 0x9a4bdb, 0x8e8e93];
            for (g, l) in [["Account", "Notifications", "Privacy"], ["Appearance", "Language", "About"]].into_iter().enumerate() {
                let mut c = p.node("Group", 20., 146. + g as f32 * 186., 350., 168., Some(card));
                (c.kind, c.round) = (Kind::Frame, [18.; 4]);
                for (i, s) in l.into_iter().enumerate() {
                    let y = i as f32 * 56.;
                    let mut m = p.node("Sign", 14., y + 13., 30., 30., Some(c4(rgb(hues[g * 3 + i]))));
                    m.round = [8.; 4];
                    c.kids.push(m);
                    c.kids.push(p.text(s, 58., y + 17., 220., 17., 400, ink, 0));
                    if i > 0 { let k = p.node("Line", 58., y, 292., 1., Some([dim[0], dim[1], dim[2], 50])); c.kids.push(k) }
                    let mut s = p.node("Switch", 288., y + 14., 48., 28., Some(if (g + i) % 2 == 0 { c4(rgb(0x34c759)) } else { [dim[0], dim[1], dim[2], 90] }));
                    s.round = [14.; 4];
                    c.kids.push(s);
                    let mut k = p.node("Knob", if (g + i) % 2 == 0 { 310. } else { 290. }, y + 16., 24., 24., Some([255; 4]));
                    k.kind = Kind::Oval;
                    c.kids.push(k)
                }
                f.kids.push(c)
            }
            f
        } else if any(&["chat", "messenger", "messages"]) {
            what = "a chat";
            let mut f = p.page("Chat", 390., 844.);
            f.kids.push(p.text(if name.is_empty() { "Mia" } else { &brand }, 24., 64., 342., 18., 600, ink, 1));
            for (i, (s, me)) in [("Are you coming on Saturday?", false), ("Yes! Should I bring anything?", true), ("Only the good tea, please.", false), ("Two kinds of it, then.", true)].into_iter().enumerate() {
                let w = measure(s, F(16., REG)) + 34.;
                let mut b = p.node("Bubble", if me { 366. - w } else { 24. }, 130. + i as f32 * 62., w, 44., Some(if me { main } else { card }));
                (b.kind, b.round) = (Kind::Frame, [22.; 4]);
                b.kids.push(p.text(s, 17., 12., w, 16., 400, if me { on } else { ink }, 0));
                f.kids.push(b)
            }
            f.kids.push(p.field("Message", 24., 770., 342.));
            f
        } else if any(&["shop", "store", "product"]) {
            what = "a shop";
            let mut f = p.page("Shop", 390., 844.);
            f.kids.push(p.text(&brand, 24., 70., 300., 30., 700, ink, 0));
            f.kids.push(p.field("Search", 24., 124., 342.));
            for (i, (n, c)) in [("Desk Lamp", "$48"), ("Wool Throw", "$72"), ("Teapot", "$36"), ("Oak Stool", "$110")].into_iter().enumerate() {
                let (x, y) = (24. + (i % 2) as f32 * 176., 196. + (i / 2) as f32 * 262.);
                let mut b = p.node("Picture", x, y, 166., 186., Some(card));
                b.round = [p.t.round.max(4.); 4];
                f.kids.push(b);
                f.kids.push(p.text(n, x, y + 196., 166., 16., 600, ink, 0));
                f.kids.push(p.text(c, x, y + 218., 166., 15., 400, dim, 0))
            }
            f.kids.push(p.button("See Everything", 24., 744., 342., true));
            f
        } else if any(&["landing", "website", "web page", "homepage", "home page", "site"]) {
            what = "a landing page";
            let mut f = p.page(&format!("{brand}, landing page"), 1280., 960.);
            f.kids.push(p.text(&brand, 64., 36., 300., 22., 700, ink, 0));
            for (i, s) in ["Features", "Prices", "Help"].into_iter().enumerate() { f.kids.push(p.text(s, 760. + i as f32 * 104., 39., 100., 15., 500, dim, 0)) }
            f.kids.push(p.button("Get Started", 1076., 24., 140., true));
            f.kids.push(p.text(&format!("{brand} makes the hard part easy."), 190., 190., 900., 64., 800, ink, 1));
            f.kids.push(p.text("Everything in one place, quick, and without a manual. Try it for free and stay if you like it.", 340., 376., 600., 20., 400, dim, 1));
            f.kids.push(p.button("Try It Free", 470., 462., 160., true));
            f.kids.push(p.button("See How It Works", 650., 462., 190., false));
            for (i, (a, b)) in [("Fast", "It is there before you miss it, on old computers too."), ("Private", "What is yours stays with you. No accounts needed."), ("Yours", "Colors, shapes and sounds: change what you like.")].into_iter().enumerate() { f.kids.push(p.card(a, b, 64. + i as f32 * 392., 600., 368., 220.)) }
            f
        } else if any(&["dashboard", "statistics", "analytics"]) {
            what = "a dashboard";
            let mut f = p.page("Dashboard", 1280., 800.);
            let s = p.node("Side", 0., 0., 220., 800., Some(card));
            f.kids.push(s);
            f.kids.push(p.text(&brand, 26., 30., 180., 20., 700, ink, 0));
            for (i, s) in ["Overview", "Customers", "Orders", "Reports", "Settings"].into_iter().enumerate() { if i == 0 { let mut b = p.node("Chosen", 14., 82., 192., 40., Some([main[0], main[1], main[2], 40])); b.round = [10.; 4]; f.kids.push(b) } f.kids.push(p.text(s, 30., 92. + i as f32 * 46., 170., 15., 500, if i == 0 { main } else { dim }, 0)) }
            f.kids.push(p.text("Overview", 260., 34., 400., 30., 700, ink, 0));
            for (i, (a, b)) in [("Revenue", "$24,900"), ("Orders", "1,204"), ("Visitors", "18.3K"), ("Returns", "1.8 %")].into_iter().enumerate() { let mut c = p.node(a, 260. + i as f32 * 250., 100., 230., 118., Some(card)); (c.kind, c.round) = (Kind::Frame, [p.t.round; 4]); c.kids = vec![p.text(a, 20., 20., 190., 14., 500, dim, 0), p.text(b, 20., 50., 190., 32., 700, ink, 0)]; f.kids.push(c) }
            let mut c = p.node("Chart", 260., 242., 980., 330., Some(card));
            (c.kind, c.round) = (Kind::Frame, [p.t.round; 4]);
            for (i, v) in [0.4f32, 0.55, 0.48, 0.7, 0.62, 0.85, 0.78, 0.95, 0.72, 0.88, 0.8, 1.].into_iter().enumerate() { let mut b = p.node("Bar", 36. + i as f32 * 78., 290. - v * 230., 46., v * 230., Some(if i == 11 { main } else { [main[0], main[1], main[2], 110] })); b.round = [8., 8., 0., 0.]; c.kids.push(b) }
            f.kids.push(c);
            for i in 0..2 { f.kids.push(p.card(["Best sellers", "News"][i], ["Desk Lamp, Teapot and Oak Stool lead this week.", "Two new customers wrote a review today."][i], 260. + i as f32 * 500., 596., 480., 170.)) }
            f
        } else if any(&["poster", "flyer"]) {
            what = "a poster";
            let mut f = p.page(&format!("{brand}, poster"), 700., 990.);
            f.fills = vec![Paint { fill: Fill::Linear(vec![(0., main), (1., c4(from_hsv({ let mut v = beside(main); v[2] *= 0.75; v })))], 160.), ..Default::default() }];
            for i in 0..3 { let s = 520. - i as f32 * 130.; let mut c = p.node("Ring", 350. - s / 2., 400. - s / 2., s, s, None); c.kind = Kind::Oval; c.strokes = vec![Stroke { paint: Paint { see: 0.35 + i as f32 * 0.2, ..Paint::solid([255; 4]) }, width: 10., ..Default::default() }]; f.kids.push(c) }
            f.kids.push(p.text(&brand, 50., 700., 600., 78., 800, [255; 4], 0));
            f.kids.push(p.text("Friday, 8 PM. Doors open at seven.", 50., 890., 600., 22., 500, [255, 255, 255, 220], 0));
            f
        } else if any(&["logo", "icon"]) {
            what = "an icon to begin with";
            let mut f = p.page(&format!("{brand}, icon"), 512., 512.);
            f.round = [116.; 4];
            f.fills = vec![Paint { fill: Fill::Linear(vec![(0., main), (1., c4(from_hsv({ beside(main) })))], 150.), ..Default::default() }];
            let mut c = p.node("Circle", 96., 96., 230., 230., Some([255, 255, 255, 235]));
            c.kind = Kind::Oval;
            f.kids.push(c);
            let mut g = p.node("Glass", 196., 196., 220., 220., Some([255, 255, 255, 40]));
            g.round = [60.; 4];
            g.fx = vec![Fx { on: true, e: Effect::Glass(Lens { bend: 0.9, depth: 46., frost: 5., split: 0.4, ..Default::default() }) }];
            f.kids.push(g);
            f
        } else if any(&["card"]) { what = "a card"; p.card(if name.is_empty() { "A Good Title" } else { &brand }, "One or two sentences that say what this is about.", 0., 0., 300., 190.) }
        else if any(&["button"]) { what = "a button"; p.button(if name.is_empty() { "Continue" } else { &brand }, 0., 0., 200., true) }
        else if any(&["screen", "app", "page"]) {
            what = "a screen to begin with";
            let mut f = p.page(&brand, 390., 844.);
            f.kids.push(p.text(&brand, 24., 80., 342., 34., 700, ink, 0));
            for (i, (a, b)) in [("Today", "Three things are waiting for you."), ("Ideas", "What you saved lately."), ("Friends", "Mia and Jonas are here.")].into_iter().enumerate() { f.kids.push(p.card(a, b, 24., 146. + i as f32 * 176., 342., 160.)) }
            f.kids.push(p.button("New", 24., 754., 342., true));
            f
        } else { return None };
        // beside what is there already
        o.mark();
        let right = o.nodes().iter().map(|n| n.x + n.w).fold(f32::MIN, f32::max);
        let top = o.nodes().iter().map(|n| n.y).fold(f32::MAX, f32::min);
        if right > f32::MIN { (out.x, out.y) = (right + 80., top) }
        let b = (out.x, out.y, out.x + out.w, out.y + out.h);
        o.sel = vec![out.id];
        o.nodes_mut().push(out);
        o.settle();
        o.fit(r(0., 0., a.w - LW - RW, a.h - 70.), Some(b));
        Some(format!("Here is {what}. Everything in it can be changed. Tell me a color, or say “with glass”."))
    }
    fn ask_box(&self, a: R) -> R { R::center(a.cx(), a.bottom() - 36. - 24. - 60., 470., 88.) }
    fn helper(&mut self, ui: &mut Ui, a: R) {
        let th = ui.cx.th.clone();
        let q = self.ask_box(a);
        self.pane(ui, q, 24.);
        let Some((mut s, said)) = self.ask.clone() else { return };
        let f = r(q.x + 12., q.y + 11., q.w - 24., 34.);
        ui.c.rr(f, 17., th.text.a(0.07));
        ui.c.sym_w("sparkles", f.x + 18., f.cy(), 16., th.accent, 2.);
        let id = hid("ds-ask", 0);
        if ui.m.anim.insert(hid("ds-asked", 0), 1.).is_none() { ui.m.focus = id }
        let (_, enter) = ui.field(id, r(f.x + 28., f.y, f.w - 70., f.h), &mut s, "Make a sign-in screen for Harbor, dark, with glass", F(13.5, REG), true);
        let g = R::center(f.right() - 17., f.cy(), 26., 26.);
        let o = ui.click(hid("ds-askgo", 0), g);
        ui.c.circle(g.cx(), g.cy(), 13., if s.trim().is_empty() { th.text.a(0.14) } else { th.accent });
        ui.c.sym_w("arrow-up", g.cx(), g.cy(), 14., Col::WHITE, 2.8);
        ui.c.para(r(q.x + 22., q.y + 50., q.w - 44., 32.), if said.is_empty() { "Works on this PC, nothing is sent. Choose something first to change it, or ask for something new." } else { &said }, F(11.6, REG), th.text2, 15., 2, Al::L);
        self.ask = Some((s, said));
        if enter || o.clicked { self.answer(); ui.m.focus = id; ui.m.animating = true }
        if ui.key(Key::Esc) { self.ask = None; ui.m.focus = 0; ui.m.anim.remove(&hid("ds-asked", 0)); }
    }
    /// Something to look at, for pictures of the window.
    fn sample(&mut self) {
        self.keeps = false;
        if self.tab.is_some() { return }
        self.area = r(0., 0., 1240., 760.);
        self.start(Doc::new(), "Harbor App", None);
        for s in ["Make a sign-in screen for Harbor, purple, with glass", "Make a music player, orange"] { self.ask = Some((s.into(), String::new())); self.answer() }
        self.ask = None;
        self.open.push(Open::new(Doc::new(), "Poster"));
        let o = self.cur().unwrap();
        // a piece of glass over the player, chosen, with its properties beside it
        let id = o.d.id();
        let x = o.nodes()[1].x;
        o.nodes_mut().push(Node { id, name: "Lens".into(), x: x + 130., y: 250., w: 220., h: 220., round: [64.; 4], fills: vec![Paint { fill: Fill::Solid([255, 255, 255, 255]), on: true, see: 0.06 }], fx: vec![Fx { on: true, e: Effect::Glass(Lens { bend: 0.85, depth: 44., frost: 2., split: 0.5, light: 0.8, angle: -45. }) }], ..Default::default() });
        o.sel = vec![id];
        o.d.styles = vec![("Sunset".into(), Paint { fill: Fill::Linear(vec![(0., [255, 138, 31, 255]), (1., [240, 82, 156, 255])], 135.), ..Default::default() })];
        o.touch();
        self.fresh = true
    }
}
