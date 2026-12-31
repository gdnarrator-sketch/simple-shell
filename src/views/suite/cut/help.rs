// The helper, handing the film over, choosing a layout, and the shelf of projects.
impl Cut {
    fn tell(&mut self, s: &str) { self.said.push((false, s.into())); if self.said.len() > 40 { self.said.remove(0); } self.say(s) }
    /// The clips a wish is about: the chosen ones, or the whole story.
    fn those(&self) -> Vec<Clip> { let l: Vec<Clip> = self.sel.iter().filter_map(|i| self.p.clip(*i).cloned()).collect(); if l.is_empty() { self.p.video[0].clips.clone() } else { l } }
    fn cut_pauses(&mut self, id: u64, l: &[(f64, f64)]) {
        let Some(c) = self.p.clip(id).cloned() else { return };
        let (a, b) = (c.from, c.from + c.len * c.speed as f64);
        let k: Vec<(f64, f64)> = l.iter().map(|x| (x.0.max(a), x.1.min(b))).filter(|x| x.1 - x.0 > 0.25).map(|x| (c.at + (x.0 - a) / c.speed as f64, c.at + (x.1 - a) / c.speed as f64)).collect();
        if k.is_empty() || c.back { return self.tell("There are no long pauses in it.") }
        self.mark();
        let mut gone = 0.;
        for (x, y) in k.iter().rev() {
            let last = if *y < c.end() - 0.05 { self.p.split(id, *y) } else { None };
            let mid = if *x > c.at + 0.05 { self.p.split(id, *x) } else { Some(id) };
            let _ = last;
            if let Some(m) = mid { self.p.remove(&[m], true); gone += y - x }
        }
        self.sel.clear();
        self.tell(&format!("{} pauses are gone. The film is {} shorter.", k.len(), short(gone)))
    }
    fn on_the_beat(&mut self, m: u64, l: &[f64], bpm: f32) {
        let Some(c) = self.p.audio.iter().flat_map(|l| &l.clips).find(|c| c.media() == Some(m)).cloned() else { return };
        if l.is_empty() { return self.tell("I can't make out a beat in this music.") }
        self.mark();
        let b: Vec<f64> = l.iter().map(|t| c.at + (t - c.from) / c.speed as f64).filter(|t| *t >= c.at - 0.01 && *t < c.end()).collect();
        let ids: Vec<u64> = self.p.video[0].clips.iter().map(|c| c.id).collect();
        for i in &ids {
            let Some(k) = self.p.clip(*i).cloned() else { continue };
            // each clip ends on the beat that is nearest to where it ended
            let most = self.p.room(&k).map_or(f64::MAX, |r| k.at + (r - k.from) / k.speed as f64);
            if let Some(t) = b.iter().filter(|t| **t > k.at + 0.3 && **t <= most).min_by(|x, y| (**x - k.end()).abs().total_cmp(&(**y - k.end()).abs())) { self.p.trim(*i, false, *t) }
        }
        self.p.marks.retain(|m| m.name != "Beat");
        for t in b.iter().step_by(4) { self.p.marks.push(ct::Mark { at: *t, name: "Beat".into(), hue: 2 }) }
        self.tell(&format!("The music has {bpm:.0} beats a minute. {} clips end on one now.", ids.len()))
    }
    /// Does what was asked for in words. It works with rules of its own on this PC, and sends nothing anywhere.
    fn answer(&mut self) {
        let raw = std::mem::take(&mut self.ask);
        let t = raw.to_lowercase();
        if t.trim().is_empty() { return }
        self.said.push((true, raw.trim().into()));
        let any = |l: &[&str]| l.iter().any(|w| t.contains(w));
        let much: f32 = if any(&["much ", "very", "a lot", "way "]) { 2. } else if any(&["bit", "little", "slightly"]) { 0.5 } else { 1. };
        let l = self.those();
        let ids: Vec<u64> = l.iter().map(|c| c.id).collect();
        let number = t.split(|c: char| !c.is_ascii_digit() && c != '.').find_map(|w| w.parse::<f32>().ok());
        let quoted = raw.split(['"', '“', '”']).nth(1).map(String::from);
        let med = |me: &Cut, c: &Clip| c.media().and_then(|m| me.p.med(m)).cloned();
        if let Some(s) = quoted.or_else(|| ["title saying ", "title that says ", "text saying ", "write "].iter().find_map(|k| t.find(k).map(|i| raw[i + k.len()..].trim().to_string()))).filter(|s| !s.is_empty() && any(&["title", "text", "write", "say", "caption"])) {
            let k = if any(&["glass"]) { 2 } else if any(&["subtitle", "caption"]) { 5 } else if any(&["word by word"]) { 3 } else if any(&["name"]) { 4 } else { 0 };
            let (n, mut k, at) = titles().swap_remove(k);
            k.text = s;
            self.add(Clip { name: n.into(), what: What::Title(k), len: number.unwrap_or(4.) as f64, x: at.0, y: at.1, ..Default::default() });
            return self.tell("The title is in. Drag it on the film, or change it on the right.")
        }
        if l.is_empty() && !any(&["vertical", "upright", "square", "wide", "layout", "export"]) { return self.tell("Put something into the film first, then I can help with it.") }
        if any(&["pause", "silence", "silent part", "quiet part", "dead air"]) {
            let mut n = 0;
            for c in &l { if let Some(m) = med(self, c).filter(|m| m.sound) { self.seen.ask(Job::Pauses(c.id, m)); n += 1 } }
            return self.tell(if n == 0 { "These clips have no sound." } else { "I'm listening for the pauses…" })
        }
        if any(&["beat", "rhythm", "to the music"]) {
            let music = self.p.audio.iter().rev().flat_map(|l| &l.clips).filter(|c| !c.apart).max_by(|a, b| a.len.total_cmp(&b.len)).cloned();
            return match music.and_then(|c| med(self, &c)) { Some(m) => { self.seen.ask(Job::Beats(m)); self.tell("I'm listening to the music…") } None => self.tell("Add some music first. Then I can cut to its beat.") }
        }
        if any(&["scene", "cut it up", "split it up"]) { for c in &l { if let Some(m) = med(self, c).filter(|m| m.sort == Sort::Film) { self.seen.ask(Job::Scenes(c.id, m, c.from, c.from + c.len * c.speed as f64)) } } return self.tell("I'm looking for the places where the picture changes…") }
        if any(&["even out", "level", "same loudness", "normalize", "equally loud"]) { self.mark(); let all: Vec<Clip> = l.iter().cloned().chain(self.p.audio[0].clips.iter().cloned()).collect(); for c in &all { if let Some(m) = med(self, c).filter(|m| m.sound) { self.seen.ask(Job::Level(c.id, m, c.from, c.from + c.len * c.speed as f64)) } } return self.tell("I'm making the clips equally loud.") }
        if any(&["step back", "steps back", "duck", "under the voice", "lower the music"]) { self.mark(); let mut n = 0; for c in self.p.audio.iter_mut().skip(1).flat_map(|l| &mut l.clips) { c.duck = true; n += 1 } return self.tell(if n == 0 { "There is no music on the lower sound tracks yet." } else { "The music goes down now whenever somebody speaks." }) }
        for (w, i, s) in [("vertical", 2, "upright"), ("upright", 2, "upright"), ("tiktok", 2, "upright"), ("reel", 2, "upright"), ("shorts", 2, "upright"), ("square", 3, "square"), ("widescreen", 0, "wide"), ("4k", 1, "wide, in 4K")] {
            if t.contains(w) { self.mark(); self.p.size = [(1920, 1080), (3840, 2160), (1080, 1920), (1080, 1080)][i]; for c in self.p.video.iter_mut().flat_map(|l| &mut l.clips) { if c.media().is_some() { c.fill = true } } return self.tell(&format!("The film is {s} now, and every clip fills it.")) }
        }
        if any(&["transition", "dissolve", "blend between", "smooth cut"]) { let k = ct::JOINS.iter().position(|j| t.contains(&j.0.to_lowercase())).unwrap_or(0); self.join_all(k as u8, number.unwrap_or(0.6), self.sel.is_empty()); return self.tell(&format!("{} is between the clips now.", ct::JOINS[k].0)) }
        if any(&["balance", "fix the color", "fix color", "auto color", "correct the color", "better color"]) { self.mark(); for c in &l { if let Some(m) = med(self, c) { self.seen.ask(Job::Heal(c.id, m, c.inside(c.len * 0.4))) } } return self.tell("I looked at every clip and balanced its light and color.") }
        if let Some(i) = ct::look::looks().iter().position(|k| t.contains(&k.0.to_lowercase())).or_else(|| [("cinema", 3), ("movie look", 3), ("film look", 3), ("black and white", 4), ("vintage", 9), ("retro", 9), ("sunset", 1), ("cold", 8), ("neon", 11)].iter().find(|k| t.contains(k.0)).map(|k| k.1)) {
            self.mark();
            for i2 in &ids { if let Some(c) = self.p.clip_mut(*i2) { c.color.look = i as u8; c.color.much = (0.8 * much).min(1.) } }
            return self.tell(&format!("It has the look “{}” now.", ct::look::looks()[i].0))
        }
        let mut did = vec![];
        self.mark();
        let mut go = |me: &mut Cut, f: &dyn Fn(&mut Clip), s: &'static str| { for i in &ids { if let Some(c) = me.p.clip_mut(*i) { f(c) } } did.push(s) };
        if any(&["warmer", "warm "]) || t.ends_with("warm") { go(self, &|c| c.color.warm = (c.color.warm + 0.2 * much).min(1.), "warmer") }
        if any(&["cooler", "colder"]) { go(self, &|c| c.color.warm = (c.color.warm - 0.2 * much).max(-1.), "cooler") }
        if any(&["brighter", "lighter"]) { go(self, &|c| c.color.light = (c.color.light + 0.15 * much).min(1.), "brighter") }
        if any(&["darker"]) { go(self, &|c| c.color.light = (c.color.light - 0.15 * much).max(-1.), "darker") }
        if any(&["contrast"]) { let k = if any(&["less", "softer"]) { -0.2 } else { 0.2 }; go(self, &move |c| c.color.contrast = (c.color.contrast + k * much).clamp(-1., 1.), if k > 0. { "stronger in contrast" } else { "softer" }) }
        if any(&["colorful", "vivid", "saturat"]) { let k = if any(&["less", "desat"]) { -0.25 } else { 0.25 }; go(self, &move |c| c.color.rich = (c.color.rich + k * much).clamp(-1., 1.), if k > 0. { "more colorful" } else { "less colorful" }) }
        if any(&["louder"]) { go(self, &|c| c.vol = (c.vol + 5. * much).min(18.), "louder") }
        if any(&["quieter", "softer sound"]) { go(self, &|c| c.vol = (c.vol - 5. * much).max(-60.), "quieter") }
        if any(&["mute"]) { go(self, &|c| c.mute = true, "silent") }
        if any(&["blur"]) { go(self, &|c| c.fx.push(Fx { kind: 0, on: true, v: ct::FX[0].3 }), "blurred") }
        if any(&["green screen", "remove the background", "chroma"]) { go(self, &|c| c.fx.push(Fx { kind: 5, on: true, v: ct::FX[5].3 }), "without its green background") }
        if any(&["backwards", "reverse"]) { go(self, &|c| c.back = !c.back, "backwards") }
        if any(&["fade in"]) { let s = number.unwrap_or(1.); go(self, &move |c| c.fade.0 = s, "fading in") }
        if any(&["fade out", "fades out"]) { let s = number.unwrap_or(1.); go(self, &move |c| c.fade.1 = s, "fading out") }
        if any(&["zoom in", "slow zoom", "ken burns"]) { go(self, &|c| { c.keys.retain(|k| k.prop != 2); let e = c.len; c.keys.push(ct::Key { prop: 2, t: 0., v: 1., ease: 0 }); c.keys.push(ct::Key { prop: 2, t: e, v: 1.18, ease: 0 }) }, "moving slowly closer") }
        if any(&["fill"]) { go(self, &|c| c.fill = true, "filling the frame") }
        let speed = if any(&["slow motion", "slow-mo", "slower", "half speed", "slow down"]) { Some(number.map_or(0.5, |n| if n >= 1. { 1. / n } else { n })) } else if any(&["faster", "speed up", "speed it up", "double", "timelapse", "time-lapse"]) { Some(number.unwrap_or(if t.contains("lapse") { 8. } else { 2. })) } else { None };
        if let Some(v) = speed { for i in &ids { let s = self.p.clip(*i).map_or(1., |c| c.speed); self.p.set_speed(*i, s * v) } did.push(if v < 1. { "slower" } else { "faster" }) }
        if did.is_empty() {
            self.past.pop();
            if any(&["export", "share", "finish"]) { self.deliver = true; return self.tell("Choose what it becomes, and I write it.") }
            return self.tell("I didn't understand that. Try: take out the pauses, cut to the beat, find the scenes, balance the colors, make it warmer, slow motion, black and white, title saying “Hello”, make it vertical.")
        }
        self.touch();
        self.tell(&format!("{} {} now.", if self.sel.is_empty() { "The whole story is" } else if ids.len() == 1 { "This clip is" } else { "These clips are" }, did.join(" and ")))
    }
    fn helper(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let b = r(v.x + FPAD - 4., v.bottom() - 42., v.w - 2. * FPAD + 8., 34.);
        let l = r(v.x, v.y, v.w, v.h - 50.);
        let f = F(12.2, REG);
        let id = hid("ct-help", 0);
        let w = l.w - 2. * FPAD;
        let hints = ["Take out the pauses", "Cut to the beat", "Find the scenes", "Balance the colors", "Black and white", "Make it vertical", "Slow motion"];
        let mut tall = 74. + hints.len() as f32 * 0.;
        let hs: Vec<f32> = self.said.iter().map(|s| wrap(&s.1, f, w * 0.80, 12).len() as f32 * 16. + 16.).collect();
        tall += hs.iter().map(|h| h + 8.).sum::<f32>() + 130.;
        let off = ui.scroll_begin(id, l, tall);
        let mut y = l.y - off;
        ui.c.para(r(l.x + FPAD, y, w, 60.), "Tell me what you want. I look at the pictures and listen to the sound here on your PC. Nothing is sent anywhere.", F(12., REG), Col::WHITE.a(0.62), 16., 4, Al::L);
        y += 62.;
        for (s, h) in self.said.clone().iter().zip(&hs) {
            let tw = wrap(&s.1, f, w * 0.80, 12).iter().map(|x| measure(x, f)).fold(0f32, f32::max) + 24.;
            let q = r(if s.0 { l.right() - FPAD - tw } else { l.x + FPAD }, y, tw, *h);
            ui.c.rr(q, 14., if s.0 { th.accent } else { Col::WHITE.a(0.12) });
            ui.c.para(r(q.x + 12., q.y + 8., tw - 20., h - 16.), &s.1, f, Col::WHITE, 16., 12, Al::L);
            y += h + 8.
        }
        if self.seen.busy() > 0 { ui.c.text(r(l.x + FPAD, y, w, 20.), "Working on it…", F(11.8, MED), Col::WHITE.a(0.5), Al::L); y += 22. }
        if let Some(i) = self.chips(ui, l, &mut y, "ct-hint", &hints, usize::MAX) { self.ask = hints[i].into(); self.answer(); if let Some(e) = ui.m.scroll.get_mut(&id) { e.1 = 1e6 } }
        ui.scroll_end(id, l, tall);
        ui.c.rr(b, 17., Col::WHITE.a(0.10));
        let mut s = std::mem::take(&mut self.ask);
        let (_, enter) = ui.field(hid("ct-ask", 0), r(b.x + 6., b.y, b.w - 42., b.h), &mut s, "Make it warmer…", F(12.8, REG), true);
        self.ask = s;
        let g = R::center(b.right() - 17., b.cy(), 26., 26.);
        let o = ui.click(hid("ct-go", 0), g);
        ui.c.circle(g.cx(), g.cy(), 13., th.accent.a(if self.ask.trim().is_empty() { 0.4 } else { 1. }));
        ui.c.sym_w("arrow-up", g.cx(), g.cy(), 14., Col::WHITE, 2.4);
        if enter || o.clicked { self.answer(); ui.m.focus = hid("ct-ask", 0); if let Some(e) = ui.m.scroll.get_mut(&id) { e.1 = 1e6 } }
    }
    fn speak(&mut self) {
        if let Some((m, p, at)) = self.mic.take() {
            if let Some(b) = m.bad() { return self.say(&b) }
            let secs = m.seconds() as f64;
            m.stop();
            if let Some(q) = &mut self.player { q.pause() }
            if secs < 0.3 { return }
            self.mark();
            let id = self.p.id();
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let m = Media { id, path: p.to_string_lossy().into_owned(), name, sort: Sort::Sound, secs, sound: true, ..Default::default() };
            let c = self.p.clip_of(&m, at);
            self.p.media.push(m);
            let w = self.p.free(true, at, at + secs, 0);
            let n = self.p.place(w, c);
            self.sel = vec![n];
            return
        }
        let Some(d) = home().map(|d| d.join("Voice")).filter(|d| std::fs::create_dir_all(d).is_ok()) else { return self.say("Your Movies folder can't be written to") };
        let p = crate::views::finder::unique(&d, &crate::clock::now().format("Voice %b %-d %H-%M-%S").to_string(), "wav");
        let at = self.now();
        match crate::plat::mic(p.clone()) { Some(m) => { self.mic = Some((m, p, at)); if self.p.end() > at { self.toggle_to(1.) } } None => self.say("No microphone was found") }
    }

    // ------------------------------------------------------------ handing it over

    fn write_out(&mut self) {
        let f = out::FORMS.iter().find(|f| f.0 == self.want.form).unwrap();
        let Some(d) = home().filter(|d| std::fs::create_dir_all(d).is_ok()) else { return self.say("Your Movies folder can't be written to") };
        let to = if f.2.is_empty() { (1..).map(|n| d.join(if n == 1 { format!("{} Pictures", self.p.name) } else { format!("{} Pictures {n}", self.p.name) })).find(|p| !p.exists()).unwrap() } else { crate::views::finder::unique(&d, &crate::tongue::own(&self.p.name), f.2) };
        let st: Arc<out::State> = Default::default();
        let (p, w, s, t) = (self.p.clone(), self.want, st.clone(), to.clone());
        std::thread::spawn(move || {
            let mut src = ct::files::Files::new();
            let r = out::write(&p, &w, &t, &mut src, &s);
            *s.over.lock().unwrap() = Some(r.map(|_| t));
            if let Some(w) = crate::views::terminal::WAKE.get() { w() }
        });
        self.going = Some(Going { want: self.want, st, name: to.file_name().unwrap_or_default().to_string_lossy().into_owned() })
    }
    /// What the film becomes.
    fn form(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        if let Some(g) = &self.going {
            let over = g.st.over.lock().unwrap().take();
            if let Some(o) = over { let n = g.name.clone(); self.going = None; match o { Ok(p) => { self.deliver = false; self.say(&format!("“{n}” is in Movies, Simple Cut")); ui.cx.send(Cmd::Finder(p.parent().unwrap_or(&p).to_string_lossy().into())) } Err(e) if e.is_empty() => self.say("Stopped"), Err(e) => self.say(&e) } }
        }
        ui.c.text(r(q.x + FPAD, q.y + 11., q.w, 22.), "Export", F(15., BOLD), Col::WHITE, Al::L);
        let mut y = q.y + 44.;
        if let Some(g) = &self.going {
            let v = g.st.done.load(std::sync::atomic::Ordering::Relaxed) as f32 / 10_000.;
            let (n, f) = (g.name.clone(), g.want.form);
            let _ = f;
            let c = (q.cx(), (q.y + q.h * 0.42).max(y + 70.));
            ui.c.ring(c.0, c.1, 50., 8., Col::WHITE.a(0.12));
            ui.c.arc(c.0, c.1, 50., -90., -90. + 360. * v.max(0.004), 8., th.accent);
            ui.c.text(R::center(c.0, c.1, 100., 30.), &format!("{:.0} %", v * 100.), F(21., BOLD), Col::WHITE, Al::C);
            ui.c.text(r(q.x + 10., c.1 + 66., q.w - 20., 20.), &fit(&n, F(12.6, MED), q.w - 30., true), F(12.6, MED), Col::WHITE.a(0.8), Al::C);
            ui.c.text(r(q.x + 10., c.1 + 86., q.w - 20., 20.), "You can go on working", F(11.6, REG), Col::WHITE.a(0.5), Al::C);
            if ui.button(hid("ct-stop", 0), R::center(c.0, c.1 + 128., 92., 28.), "Stop", false) { g.st.stop.store(true, std::sync::atomic::Ordering::Relaxed) }
            return
        }
        let names: Vec<&str> = out::FORMS.iter().map(|f| f.1).collect();
        let now = out::FORMS.iter().position(|f| f.0 == self.want.form).unwrap_or(0);
        if let Some(i) = self.chips(ui, q, &mut y, "ct-form2", &names, now) { self.want.form = out::FORMS[i].0; if out::FORMS[i].0 == out::Form::Gif { (self.want.h, self.want.fps) = (480, 15.) } }
        y += ui.c.para(r(q.x + FPAD, y - 4., q.w - 2. * FPAD, 34.), out::FORMS[now].3, F(11.8, REG), Col::WHITE.a(0.6), 15.5, 3, Al::L) + 10.;
        let film = self.want.form != out::Form::Wav;
        let cap = |ui: &mut Ui, y: &mut f32, t: &str| { ui.c.text(r(q.x + FPAD, *y, 160., 18.), t, F(11.8, SEMI), Col::WHITE.a(0.85), Al::L); *y += 21. };
        if film {
            cap(ui, &mut y, "Height");
            let hs = [480u32, 720, 1080, 1440, 2160];
            // an upright film counts its width
            let k = |h: u32| if self.p.size.1 > self.p.size.0 { h * self.p.size.1 / self.p.size.0 } else { h };
            let l = hs.map(k);
            if let Some(i) = self.chips(ui, q, &mut y, "ct-h", &["480p", "720p", "1080p", "1440p", "4K"], l.iter().position(|h| *h == self.want.h).unwrap_or(9)) { self.want.h = l[i] }
            cap(ui, &mut y, "Pictures a second");
            let fs = [15., 24., 25., 30., 50., 60.];
            if let Some(i) = self.chips(ui, q, &mut y, "ct-f", &["15", "24", "25", "30", "50", "60"], fs.iter().position(|f| (*f - self.want.fps).abs() < 0.05).unwrap_or(9)) { self.want.fps = fs[i] }
            if matches!(self.want.form, out::Form::Mp4 | out::Form::Hevc) { cap(ui, &mut y, "Quality"); if let Some(i) = self.chips(ui, q, &mut y, "ct-q", &["Small", "Good", "Best"], self.want.fine as usize) { self.want.fine = i as u8 } }
        }
        let s = self.want.size(&self.p);
        let t = if film { format!("{} × {}, {}, about {}", s.0, s.1, short(self.p.end()), crate::plat::size_str(self.want.weight(&self.p))) } else { format!("{}, about {}", short(self.p.end()), crate::plat::size_str(self.want.weight(&self.p))) };
        ui.c.para(r(q.x + FPAD, y + 2., q.w - 2. * FPAD, 32.), &t, F(12., REG), Col::WHITE.a(0.7), 16., 2, Al::L);
        let b = r(q.x + FPAD, q.bottom() - 42., q.w - 2. * FPAD, 30.);
        if ui.button(hid("ct-write", 0), b, "Export", self.p.end() > 0.) && self.p.end() > 0. { self.write_out() }
    }
    fn deliver_sheet(&mut self, ui: &mut Ui, k: &Kit) {
        let new = self.dark.as_ref().map_or_else(|| ui.cx.th.clone(), |d| d.0.clone());
        let old = std::mem::replace(&mut ui.cx.th, new);
        let p = R::center(k.q.cx(), k.q.cy(), 380., 452f32.min(k.q.h - 40.));
        self.pane(ui, p, 26., k.q, 0.15);
        self.form(ui, p.inset(6.));
        let b = R::center(p.right() - 24., p.y + 26., 24., 24.);
        let o = ui.click(hid("ct-dshut", 0), b);
        ui.c.circle(b.cx(), b.cy(), 11., Col::WHITE.a(if o.hover { 0.2 } else { 0.10 }));
        ui.c.sym_w("x", b.cx(), b.cy(), 11., Col::WHITE.a(0.85), 2.4);
        if o.clicked || ui.key(Key::Esc) || ui.i.pressed && !p.has(ui.i.mouse) { self.deliver = false }
        ui.cx.th = old
    }

    // ------------------------------------------------------------ setting up, and the shelf

    /// Which layout feels like home.
    fn setup_page(&mut self, ui: &mut Ui, k: &Kit, now: usize) {
        let th = ui.cx.th.clone();
        if self.aura.is_none() { self.aura = Some((std::time::Instant::now(), Arc::new(aura(None)))) }
        ui.c.cover(&self.aura.as_ref().unwrap().1, k.q, 0.);
        let q = k.q;
        let top = q.y + (q.h - 560.).max(40.) / 2.;
        ui.cx.icons.app(ui.c, "cut", "Simple Cut Professional", "", R::center(q.cx(), top + 34., 68., 68.), 1., crate::config::IconStyle::Default, true);
        ui.c.text(r(q.x, top + 78., q.w, 36.), "How do you like to cut?", F(27., BOLD), Col::WHITE, Al::C);
        ui.c.text(r(q.x, top + 113., q.w, 22.), "Everything works the same in each. You can change this at any time.", F(13.4, REG), Col::WHITE.a(0.66), Al::C);
        let w = ((q.w - 90.) / 4.).min(258.);
        let x0 = q.cx() - (w * 4. + 36.) / 2.;
        for (i, (n, d)) in LAYOUTS.into_iter().enumerate() {
            let c = r(x0 + i as f32 * (w + 12.), top + 156., w, 298.);
            let o = ui.click(hid("ct-lay", i), c);
            let on = now == i;
            self.pane(ui, c, 22., q, if on { 0.8 } else if o.hover { 0.5 } else { 0.2 });
            if on { ui.c.stroke(c.inset(-1.), 23., 2.4, th.accent) }
            let p = r(c.x + 14., c.y + 14., c.w - 28., (c.w - 28.) * 0.64);
            self.sketch(ui, p, i);
            let mut y = p.bottom() + 12.;
            ui.c.text(r(c.x + 14., y, c.w - 28., 20.), n, F(13.8, BOLD), Col::WHITE, Al::L);
            if i == 0 { let f = F(10.4, BOLD); let b = r(c.x + 14. + measure(n, F(13.8, BOLD)) + 8., y + 1.5, measure("Recommended", f) + 14., 17.); ui.c.rr(b, 8.5, th.accent); ui.c.text(b, "Recommended", f, Col::WHITE, Al::C); }
            y += 23.;
            ui.c.para(r(c.x + 14., y, c.w - 26., 70.), d, F(12., REG), Col::WHITE.a(0.68), 16., 5, Al::L);
            if o.clicked { self.setup = Some(i) }
        }
        let b = R::center(q.cx(), top + 502., 190., 38.);
        let o = ui.click(hid("ct-start", 0), b);
        ui.c.rr(b, 19., th.accent.mix(Col::BLACK, if o.held { 0.2 } else { 0. }));
        ui.c.text(b, if self.prefs.set { "Use This Layout" } else { "Start Cutting" }, F(14., SEMI), Col::WHITE, Al::C);
        if o.clicked || ui.key(Key::Enter) { self.prefs.layout = now; self.prefs.set = true; self.setup = None; self.remember(); self.touch(); self.changed = false }
    }
    /// The arrangement in small.
    fn sketch(&self, ui: &mut Ui, p: R, i: usize) {
        ui.c.rr(p, 9., Col(10, 10, 14, 170));
        let b = |ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, c: Col| ui.c.rr(r(p.x + p.w * x, p.y + p.h * y, p.w * w, p.h * h), 3.5, c);
        let (g, f) = (Col::WHITE.a(0.15), rgb(0x5b8cff));
        let reel = |ui: &mut Ui, x: f32, y: f32, w: f32, n: usize| for k in 0..n { let yy = y + k as f32 * 0.085; for (a, l, c) in [[(0.0, 0.34, 0x4f86e8), (0.36, 0.3, 0x4f86e8), (0.68, 0.32, 0x4f86e8)], [(0.1, 0.26, 0xa777f5), (0.5, 0.18, 0xa777f5), (0.74, 0.2, 0xa777f5)], [(0.0, 0.98, 0x3fbf6c), (0., 0., 0), (0., 0., 0)]][k % 3] { if l > 0. { b(ui, x + w * a, yy, w * l, 0.066, rgb(c)) } } };
        match i {
            0 => { ui.c.rr_grad(p.inset(0.), 9., Col(92, 70, 190, 120), Col(28, 90, 150, 90), true); b(ui, 0.24, 0.08, 0.52, 0.46, f); b(ui, 0.04, 0.08, 0.17, 0.46, g); b(ui, 0.79, 0.08, 0.17, 0.46, g); ui.c.rr(r(p.x + p.w * 0.33, p.y + p.h * 0.59, p.w * 0.34, p.h * 0.075), p.h * 0.0375, Col::WHITE.a(0.55)); b(ui, 0.04, 0.70, 0.92, 0.25, g); reel(ui, 0.07, 0.74, 0.86, 2) }
            1 => { b(ui, 0.03, 0.05, 0.24, 0.44, g); b(ui, 0.29, 0.05, 0.46, 0.44, f); b(ui, 0.77, 0.05, 0.2, 0.44, g); b(ui, 0.03, 0.52, 0.94, 0.33, g); reel(ui, 0.06, 0.56, 0.88, 3); for k in 0..5 { b(ui, 0.27 + k as f32 * 0.095, 0.90, 0.07, 0.045, if k == 1 { rgb(0xffcf33) } else { Col::WHITE.a(0.3) }) } }
            2 => { b(ui, 0.03, 0.05, 0.38, 0.46, g); b(ui, 0.43, 0.05, 0.54, 0.46, f); b(ui, 0.03, 0.55, 0.28, 0.40, g); b(ui, 0.33, 0.55, 0.05, 0.40, Col::WHITE.a(0.25)); b(ui, 0.40, 0.55, 0.57, 0.40, g); reel(ui, 0.42, 0.62, 0.53, 3) }
            _ => { b(ui, 0.03, 0.05, 0.27, 0.50, g); b(ui, 0.32, 0.05, 0.44, 0.50, f); b(ui, 0.78, 0.05, 0.19, 0.50, g); b(ui, 0.03, 0.59, 0.94, 0.36, g); reel(ui, 0.06, 0.70, 0.86, 2) }
        }
    }
    fn shelf_page(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        if self.aura.is_none() { self.aura = Some((std::time::Instant::now(), Arc::new(aura(None)))) }
        ui.c.cover(&self.aura.as_ref().unwrap().1, k.q, 0.);
        if self.shelf.is_none() {
            let mut l: Vec<(PathBuf, std::time::SystemTime)> = home().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == ct::ENDING)).filter_map(|p| { let t = p.metadata().ok()?.modified().ok()?; Some((p, t)) }).collect();
            l.sort_by_key(|p| std::cmp::Reverse(p.1));
            self.shelf = Some(l.into_iter().take(40).map(|(p, _)| { let s = std::fs::read(&p).ok().and_then(|b| Project::open(&b).ok()).map_or(String::new(), |q| format!("{}  ·  {} clips", short(q.end()), q.ways().into_iter().filter_map(|w| q.lane(w)).map(|l| l.clips.len()).sum::<usize>())); (p.clone(), p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), s) }).collect())
        }
        let q = k.q;
        let w = 620f32.min(q.w - 60.);
        let x = q.cx() - w / 2.;
        let mut y = q.y + 64f32.max(q.h * 0.12);
        ui.cx.icons.app(ui.c, "cut", "Simple Cut Professional", "", r(x, y, 76., 76.), 1., crate::config::IconStyle::Default, true);
        ui.c.text(r(x + 94., y + 8., w, 34.), "Simple Cut Professional", F(26., BOLD), Col::WHITE, Al::L);
        ui.c.text(r(x + 94., y + 42., w, 22.), "Cut films by hand, or just say what you want.", F(13.6, REG), Col::WHITE.a(0.68), Al::L);
        y += 104.;
        for (i, (s, t, d)) in [("plus", "New Project", "Empty, in full HD"), ("folder-open", "Open or Import…", "A project, films, photos or music"), ("panels-top-left", "Layout", LAYOUTS[self.prefs.layout].0)].into_iter().enumerate() {
            let cw = (w - 24.) / 3.;
            let c = r(x + i as f32 * (cw + 12.), y, cw, 104.);
            let o = ui.click(hid("ct-begin", i), c);
            self.pane(ui, c, 20., q, if o.hover { 0.9 } else { 0.4 });
            ui.c.circle(c.x + 32., c.y + 32., 16., if i == 0 { th.accent } else { Col::WHITE.a(0.16) });
            ui.c.sym_w(s, c.x + 32., c.y + 32., 16., Col::WHITE, 2.2);
            ui.c.text(r(c.x + 16., c.y + 55., cw - 24., 20.), t, F(13.6, SEMI), Col::WHITE, Al::L);
            ui.c.text(r(c.x + 16., c.y + 74., cw - 24., 18.), &fit(d, F(11.4, REG), cw - 26., false), F(11.4, REG), Col::WHITE.a(0.6), Al::L);
            if o.clicked { match i { 0 => self.begin(Project::default(), None), 1 => ui.cx.send(self.picking()), _ => self.setup = Some(self.prefs.layout) } }
        }
        y += 128.;
        let l = self.shelf.clone().unwrap_or_default();
        if l.is_empty() { return }
        ui.c.text(r(x, y, w, 20.), "Projects", F(13.6, SEMI), Col::WHITE.a(0.9), Al::L);
        let v = r(x, y + 28., w, q.bottom() - y - 44.);
        self.pane(ui, r(v.x, v.y, v.w, v.h.min(l.len() as f32 * 50. + 12.)), 18., q, 0.2);
        let id = hid("ct-shelf", 0);
        let tall = l.len() as f32 * 50. + 12.;
        let off = ui.scroll_begin(id, v, tall);
        for (i, (p, n, s)) in l.iter().enumerate() {
            let b = r(v.x + 6., v.y + 6. - off + i as f32 * 50., v.w - 12., 48.);
            let o = ui.click(hid("ct-proj", i), b);
            if o.hover { ui.c.rr(b, 13., Col::WHITE.a(0.10)) }
            ui.c.sym_w("film", b.x + 26., b.cy(), 19., Col::WHITE.a(0.85), 1.8);
            ui.c.text(r(b.x + 50., b.y + 6., b.w - 60., 20.), &fit(n, F(13.2, SEMI), b.w - 80., true), F(13.2, SEMI), Col::WHITE, Al::L);
            ui.c.text(r(b.x + 50., b.y + 24., b.w - 60., 18.), s, F(11.4, REG), Col::WHITE.a(0.55), Al::L);
            if o.clicked { let p = p.clone(); self.load_file(&p) }
            if o.right { here(ui, vec![Item::new("Show in Finder", Cmd::Finder(p.parent().unwrap_or(p).to_string_lossy().into())), Item::sep(), Item::new("Move to Trash", Cmd::TrashFiles(vec![p.to_string_lossy().into()]))]) }
        }
        ui.scroll_end(id, v, tall)
    }

    // ------------------------------------------------------------ for pictures of the window

    fn still_picture(&mut self, t: f64) {
        struct Made(HashMap<u64, Arc<Pixmap>>);
        impl ct::Source for Made {
            fn about(&mut self, _: &str) -> Option<Media> { None }
            fn picture(&mut self, m: &Media, _: f64, _: u32) -> Option<Arc<Pixmap>> { self.0.get(&m.id).cloned() }
            fn second(&mut self, _: &Media, _: u32) -> Option<Arc<Vec<[f32; 2]>>> { None }
        }
        let l = self.p.media.iter().filter_map(|m| Some((m.id, self.seen.thumbs.get(&(m.id, 0))?.clone()?))).collect();
        let mut s = Made(l);
        self.pic = Some(Arc::new(ct::show::picture(&self.p, t, 900, &mut s)));
        self.aura = None
    }
    /// A small film about the sea, made of drawings.
    fn pose(&mut self) {
        self.still = true;
        self.prefs = Prefs { set: true, ..Default::default() };
        self.setup = None;
        self.open = true;
        let mut p = Project { name: "A Day at the Sea".into(), magnet: true, ..Default::default() };
        let names = [("Morning.mp4", 14., Sort::Film), ("Harbor.mp4", 22., Sort::Film), ("Waves.mov", 31., Sort::Film), ("Lighthouse.jpg", 0., Sort::Photo), ("Evening.mp4", 18., Sort::Film), ("Summer Tune.mp3", 96., Sort::Sound), ("Voice 1.wav", 12., Sort::Sound)];
        for (i, (n, secs, sort)) in names.into_iter().enumerate() {
            let id = p.id();
            p.media.push(Media { id, name: n.into(), path: n.into(), secs, sort, size: if sort == Sort::Sound { (0, 0) } else { (1920, 1080) }, fps: 30., sound: sort != Sort::Photo, ..Default::default() });
            if sort != Sort::Sound { let q = Arc::new(sea(i)); for k in 0..80 { self.seen.thumbs.insert((id, k), Some(q.clone())); } }
            self.seen.asked.insert((id, WAVE));
            let w: Vec<u8> = (0..(secs * 50.) as usize).map(|k| { let t = k as f32 / 50.; let v = match i { 5 => 0.35 + 0.4 * (1. - (t * 2.).fract()).powi(3), 6 => 0.5 * ((t * 7.3).sin() * (t * 3.1).sin()).abs() + if (t * 0.6).fract() < 0.25 { 0. } else { 0.18 }, _ => 0.10 + 0.16 * ((t * 1.7 + i as f32).sin().abs() * (t * 9.).sin().abs()) }; (v * 255.) as u8 }).collect();
            if sort != Sort::Photo { self.seen.waves.insert(id, Arc::new(w)); }
        }
        let ids: Vec<u64> = p.media.iter().map(|m| m.id).collect();
        let clip = |p: &Project, i: usize, from: f64, len: f64| { let m = p.media.iter().find(|m| m.id == ids[i]).unwrap(); Clip { from, len, at: 1e6, ..p.clip_of(m, 0.) } };
        let mut story = vec![];
        for (i, from, len) in [(0, 1., 5.), (1, 3., 6.5), (3, 0., 3.5), (2, 5., 7.), (4, 2., 6.)] { let c = clip(&p, i, from, len); story.push(p.place((false, 0), c)) }
        p.clip_mut(story[1]).unwrap().join = Some((0, 0.9));
        p.clip_mut(story[3]).unwrap().join = Some((11, 1.2));
        p.clip_mut(story[4]).unwrap().color.look = 1;
        p.clip_mut(story[3]).unwrap().speed = 0.5;
        p.place((false, 1), Clip { what: What::Title(Title { text: "A Day at the Sea".into(), size: 128., weight: 800, back: 4, moves: 7, ..Default::default() }), at: 0.6, len: 4., ..Default::default() });
        p.place((false, 1), Clip { what: What::Title(Title { text: "The harbor, 9:40".into(), size: 54., weight: 600, back: 3, moves: 2, ..Default::default() }), at: 6.4, len: 3.2, y: 0.36, ..Default::default() });
        let c = clip(&p, 6, 0., 10.);
        p.place((true, 0), Clip { at: 5.4, ..c });
        let c = clip(&p, 5, 0., 28.);
        p.place((true, 1), Clip { at: 0., duck: true, vol: -6., fade: (1., 2.5), ..c });
        p.marks = vec![ct::Mark { at: 5., ..Default::default() }, ct::Mark { at: 15., hue: 1, ..Default::default() }];
        self.p = p;
        let mut pl = Player::new();
        pl.show(Arc::new(self.p.clone()), 0);
        pl.seek(2.6);
        self.player = Some(pl);
        self.still_picture(2.6)
    }
}
/// Drawings of the sea at different hours.
pub fn sea(n: usize) -> Pixmap {
    let (w, h) = (640usize, 360usize);
    let mut p = Pixmap::new(w as u32, h as u32).unwrap();
    let sky: [[[f32; 3]; 2]; 5] = [[[255., 196., 150.], [122., 160., 214.]], [[214., 232., 244.], [104., 164., 222.]], [[190., 222., 238.], [58., 128., 200.]], [[250., 226., 196.], [96., 142., 196.]], [[255., 138., 84.], [84., 58., 130.]]];
    let sea: [[[f32; 3]; 2]; 5] = [[[196., 150., 140.], [44., 72., 112.]], [[96., 158., 176.], [22., 74., 104.]], [[70., 168., 188.], [8., 70., 116.]], [[120., 160., 170.], [30., 76., 104.]], [[214., 96., 74.], [40., 28., 74.]]];
    let hz = [0.56, 0.62, 0.40, 0.66, 0.54][n % 5];
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let mut c = if v < hz { mix(sky[n % 5][1], sky[n % 5][0], (v / hz).powf(1.4)) } else {
            let d = (v - hz) / (1. - hz);
            let wave = ((u * 26. / (0.12 + d) + (v * 90.)).sin() * (u * 9. / (0.10 + d) - v * 60.).sin()) * 0.5;
            let mut c = mix(sea[n % 5][0], sea[n % 5][1], d.powf(0.7));
            // the light lies on the water
            let s = [0.68, 0.3, 0.5, 0.75, 0.42][n % 5];
            let g = (1. - ((u - s).abs() / (0.05 + d * 0.16))).max(0.) * (0.5 + wave);
            for i in 0..3 { c[i] += wave * 16. * d + g.max(0.) * [120., 96., 70.][i] }
            c
        };
        let s = ([0.68, 0.3, 0.5, 0.75, 0.42][n % 5], hz * [0.72, 0.4, 0.3, 0.5, 0.86][n % 5]);
        let d = ((u - s.0) * 1.78).hypot(v - s.1);
        if v < hz { let g = (-d * 5.).exp() * 90.; for i in 0..3 { c[i] += g * [1., 0.8, 0.5][i] } if d < 0.045 { c = [255., 244., 214.] } }
        // hills, boats, a lighthouse
        match n { 0 => if v < hz && v > hz - 0.10 * (0.5 + 0.5 * (u * 7.).sin()) - 0.02 { c = mix(c, [70., 74., 104.], 0.75) }, 1 => { for b in [0.2f32, 0.46, 0.8] { let (dx, dy) = (u - b, hz + 0.10 - v); if dy > 0. && dy < 0.02 + 0.03 && dx.abs() < 0.06 - dy * 0.6 { c = [240., 240., 236.] } if dy > 0.05 && dy < 0.34 && dx > -0.002 && dx < (0.34 - dy) * 0.18 { c = [250., 248., 240.] } if dy > 0.05 && dy < 0.36 && dx.abs() < 0.0022 { c = [90., 70., 60.] } } }
            3 => { let (dx, dy) = (u - 0.32, 0.80 - v); if dy > 0. && dy < 0.56 { let hw = 0.032 - dy * 0.022; if dx.abs() < hw { let red = ((dy * 9.) as i32) % 2 == 0; let l = 1. - (dx / hw * 0.5 + 0.5) * 0.35; c = if red { [214. * l, 60. * l, 48. * l] } else { [246. * l, 242. * l, 232. * l] } } if dy > 0.50 && dx.abs() < 0.028 { c = [60., 62., 76.] } } if v > 0.80 + 0.05 * ((u - 0.1) * 6.).cos() - 0.04 { c = [62., 74., 66.] } }
            _ => {} }
        let i = (y * w + x) * 4;
        p.data_mut()[i..i + 4].copy_from_slice(&[c[0].clamp(0., 255.) as u8, c[1].clamp(0., 255.) as u8, c[2].clamp(0., 255.) as u8, 255])
    } }
    p
}
