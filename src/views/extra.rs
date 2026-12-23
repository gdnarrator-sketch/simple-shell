//! Settings panes for performance, Wayfarer and moving wallpapers.
use super::*;
use crate::perf::{self, Tweak};

impl Settings {
    pub(super) fn performance(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let p = ui.cx.sys.perf.clone();
        let mac = crate::plat::mac();
        self.hero(ui, f, if mac { "Keeps Simple Shell light, and out of the way of games." } else { "Each switch changes one Windows setting. Nothing is hidden, and “Put everything back” undoes it all. How much a switch helps depends on your PC and your game, so try one at a time." });
        // ---- lite
        f.head(ui, "Lite mode");
        let g = f.group(ui, &[46., 46.]);
        let why = match (&p.low, c.lite_auto) {
            (Some(w), true) => format!("On because this computer has {w}"),
            (None, true) => "Your computer doesn't need it".into(),
            _ => "No blur, animations or live wallpapers. Wayfarer follows".to_string(),
        };
        let on = sw(ui, g[0], "Lite mode", &why, c.lite);
        if on != c.lite {
            c.lite = on;
            c.lite_auto = false
        }
        let auto = sw(ui, g[1], "Decide for me", "Turns it on for computers that would struggle", c.lite_auto);
        if auto != c.lite_auto {
            c.lite_auto = auto;
            if auto {
                c.lite = p.low.is_some()
            }
        }
        // ---- while playing
        f.head(ui, if p.gaming { "While a game is full screen: active now" } else { "While a game is full screen" });
        let rows: &[f32] = if mac { &[46.] } else { &[46., 46., 46., 46.] };
        let g = f.group(ui, rows);
        c.pause_in_games = sw(ui, g[0], "Stop drawing the shell", "The whole graphics card goes to the game", c.pause_in_games);
        if mac {
            return;
        }
        c.game_priority = sw(ui, g[1], "Give the game a higher priority", "And Simple Shell the lowest. Ends with the game", c.game_priority);
        c.game_power = sw(ui, g[2], "High performance power plan", "Only when plugged in. Your own plan comes back after", c.game_power);
        c.game_quiet = sw(ui, g[3], "Hold notifications", "From Simple Shell and its plugins", c.game_quiet);
        // ---- Windows' own settings
        if !p.read {
            f.head(ui, "Windows settings");
            let g = f.group(ui, &[44.])[0];
            lab(ui, g, "Reading your settings…", "");
            ui.m.blink = true;
            return;
        }
        let adv = perf::advice(&p.on);
        f.head(ui, "Recommended");
        let g = f.group(ui, &[58., 46.]);
        let admin = adv.iter().any(|a| perf::get(a.0).map_or(false, |t| t.admin));
        let (t, s) = if p.busy {
            ("Making the changes…".to_string(), "Windows may be asking for your approval".to_string())
        } else if adv.is_empty() {
            ("Everything we'd suggest is set".into(), if p.reboot { "Restart your PC for the last of it to take effect".into() } else { "Nothing to do".into() })
        } else {
            (format!("{} change{} suggested", adv.len(), if adv.len() == 1 { "" } else { "s" }), if admin { "Some need administrator approval, which Windows asks for once".into() } else { "No approval needed".into() })
        };
        ui.c.text(r(g[0].x, g[0].cy() - 19., g[0].w - 160., 19.), &t, F(14., SEMI), th.text, Al::L);
        ui.c.text(r(g[0].x, g[0].cy() + 1., g[0].w - 160., 17.), &s, F(12., REG), th.text2, Al::L);
        if !adv.is_empty() && ui.button(hid("pfall", 0), r(g[0].right() - 150., g[0].cy() - 14., 150., 28.), "Use Suggestions", true) && !p.busy {
            ui.cx.send(Cmd::PerfSet(adv.clone()))
        }
        if act(ui, g[1], "Put everything back", "Every setting here returns to what it was before", "Undo All") && !p.busy {
            ui.cx.send(Cmd::Show(Popup::Alert("Put every setting back?".into(), "They return to what they were before Simple Shell changed them.".into(), "Undo All".into(), Box::new(Cmd::PerfSet(vec![])))))
        }
        let mut last = "";
        let mut rows: Vec<&Tweak> = vec![];
        let flush = |ui: &mut Ui, f: &mut Form, name: &str, rows: &mut Vec<&Tweak>| {
            if rows.is_empty() {
                return;
            }
            f.head(ui, name);
            let g = f.group(ui, &vec![46.; rows.len()]);
            for (q, t) in g.iter().zip(rows.drain(..)) {
                let cur = p.is(t.id);
                let s = if t.admin { format!("{} ·  Asks for approval", t.sub) } else { t.sub.to_string() };
                let s = fit(&s, F(12., REG), q.w * 0.80, false);
                // a dot marks what still differs from the suggestion
                if t.want.map_or(false, |w| w != cur) {
                    ui.c.circle(q.x - 7., q.cy() - 8., 2.6, th.accent)
                }
                if sw(ui, *q, t.name, &s, cur) != cur && !p.busy {
                    ui.cx.send(Cmd::PerfSet(vec![(t.id, !cur)]))
                }
            }
        };
        for t in perf::ALL.iter().filter(|t| t.page == "Performance" && p.on.iter().any(|x| x.0 == t.id)) {
            if t.group != last {
                flush(ui, f, last, &mut rows);
                last = t.group
            }
            rows.push(t)
        }
        flush(ui, f, last, &mut rows);
        f.head(ui, "What isn't here");
        f.y += ui.c.para(r(f.x, f.y, f.w, 18.), "Turning off Windows Defender, memory integrity or security updates can add a few frames too. Simple Shell doesn't offer it, because it leaves your PC open. Neither do switches that are passed around online but do nothing on today's Windows, such as bigger icon caches, “unlocked” bandwidth or processor scheduling numbers.", F(12.5, REG), th.text2, 18., 6, Al::L) + 10.;
    }
    /// Windows' own settings that belong on this page, and the way to the rest.
    pub(super) fn from_windows(&mut self, ui: &mut Ui, f: &mut Form, page: &str) {
        if crate::plat::mac() {
            return;
        }
        let p = ui.cx.sys.perf.clone();
        let l: Vec<&Tweak> = if page == "Performance" { vec![] } else { perf::ALL.iter().filter(|t| t.page == page && p.on.iter().any(|x| x.0 == t.id)).collect() };
        let k: Vec<_> = perf::LINKS.iter().filter(|l| l.0 == page).collect();
        if !l.is_empty() {
            f.head(ui, if page == "Privacy & Security" { "What Windows and apps may know" } else { "Windows" });
            self.switches(ui, f, &l)
        }
        if !k.is_empty() {
            f.head(ui, "More");
            self.links(ui, f, &k)
        }
    }
    fn switches(&mut self, ui: &mut Ui, f: &mut Form, l: &[&'static Tweak]) {
        let p = ui.cx.sys.perf.clone();
        let g = f.group(ui, &l.iter().map(|t| if t.sub.is_empty() && !t.admin { 40. } else { 46. }).collect::<Vec<_>>());
        for (q, t) in g.iter().zip(l) {
            let cur = p.is(t.id);
            let s = match (t.sub, t.admin) { ("", true) => "Asks for approval".to_string(), (s, true) => format!("{s} ·  Asks for approval"), (s, _) => s.to_string() };
            let s = fit(&s, F(12., REG), q.w * 0.80, false);
            if sw(ui, *q, t.name, &s, cur) != cur && !p.busy {
                ui.cx.send(Cmd::PerfSet(vec![(t.id, !cur)]))
            }
        }
    }
    fn links(&mut self, ui: &mut Ui, f: &mut Form, l: &[&'static (&'static str, &'static str, &'static str, &'static str)]) {
        let th = ui.cx.th.clone();
        let g = f.group(ui, &vec![38.; l.len()]);
        for (q, x) in g.iter().zip(l) {
            lab(ui, *q, x.1, "");
            let e = ui.click(hid(x.3, 3), q.inset(-1.));
            ui.c.sym_w(if th.fam == Fam::Mac { "chevron-right" } else { "external-link" }, q.right() - 8., q.cy(), 15., th.text.a(if e.hover { 0.9 } else { 0.4 }), 2.1);
            if e.clicked {
                ui.cx.send(Cmd::Uri(x.3.into()))
            }
        }
    }
    /// Single settings that fit what is typed into the search field.
    pub(super) fn found(&mut self, ui: &mut Ui, f: &mut Form) -> bool {
        let q = self.search.trim().to_lowercase();
        if q.len() < 2 || crate::plat::mac() {
            return false;
        }
        let on = ui.cx.sys.perf.on.clone();
        let (l, k) = perf::find(&q);
        let l: Vec<&Tweak> = l.into_iter().filter(|t| on.iter().any(|x| x.0 == t.id)).take(12).collect();
        let k: Vec<_> = k.into_iter().take(12).collect();
        if l.is_empty() && k.is_empty() {
            return false;
        }
        if !l.is_empty() {
            f.head(ui, "Settings");
            self.switches(ui, f, &l)
        }
        if !k.is_empty() {
            f.head(ui, "Pages of Windows");
            self.links(ui, f, &k)
        }
        true
    }
    pub(super) fn takeover(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        if crate::plat::mac() {
            return;
        }
        f.head(ui, "In place of Windows");
        let g = f.group(ui, &[46., 46., 46., 46.]);
        c.own_tray = sw(ui, g[0], "Take the taskbar's place", "Apps put their tray icons here instead of in the Windows taskbar", c.own_tray);
        c.win_keys = sw(ui, g[1], "Windows key shortcuts", "Win+A, E, I, N, S, X, D and the arrows open Simple Shell's versions", c.win_keys);
        c.own_osd = sw(ui, g[2], "Volume display", "Drawn in your style when you press the volume keys", c.own_osd);
        let was = c.close_explorer;
        let on = sw(ui, g[3], "Close Windows' desktop completely", "Frees more memory, but Store apps and their notifications stop", was);
        if on != was {
            if on {
                ui.cx.send(Cmd::Show(Popup::Alert("Close Windows' desktop?".into(), "File Explorer's taskbar and desktop shut down while Simple Shell runs. Apps from the Microsoft Store, Windows Settings and Windows notifications won't work until you turn this off or quit.".into(), "Close It".into(), Box::new(Cmd::CloseExplorer))))
            } else {
                c.close_explorer = false
            }
        }
    }
    pub(super) fn wayfarer(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        let w = ui.cx.sys.wayfarer.clone();
        self.hero(ui, f, "Wayfarer is a private browser that takes on Simple Shell's look and follows its lite mode. It comes in two editions that you can switch between.");
        if let Some(p) = &w.path {
            f.head(ui, "Installed");
            let g = f.group(ui, &[52.])[0];
            logo(ui, r(g.x, g.cy() - 17., 34., 34.));
            ui.c.text(r(g.x + 46., g.cy() - 17., g.w - 140., 18.), &format!("Wayfarer, {} edition", if w.edition == "firefox" { "Firefox" } else { "Chromium" }), F(13.5, SEMI), th.text, Al::L);
            ui.c.text(r(g.x + 46., g.cy() + 1., g.w - 140., 16.), &fit(p, F(11.5, REG), g.w - 150., true), F(11.5, REG), th.text2, Al::L);
            if ui.button(hid("wfo", 0), r(g.right() - 84., g.cy() - 13., 84., 26.), "Open", true) {
                ui.cx.send(Cmd::WayfarerOpen)
            }
        }
        f.head(ui, if w.path.is_some() { "Editions" } else { "Install" });
        let g = f.group(ui, &[64., 64.]);
        for (i, (id, name, sub)) in EDITIONS.iter().enumerate() {
            let q = g[i];
            ui.c.text(r(q.x, q.cy() - 25., 300., 18.), name, F(13.5, SEMI), th.text, Al::L);
            if i == 0 {
                star(ui, q.x + measure(name, F(13.5, SEMI)) + 10., q.cy() - 16.);
            }
            ui.c.para(r(q.x, q.cy() - 6., q.w - 130., 15.), sub, F(12., REG), th.text2, 15., 2, Al::L);
            let have = w.path.is_some() && w.edition == *id;
            let b = r(q.right() - 104., q.cy() - 13., 104., 26.);
            if have {
                ui.c.text(b, "In use", F(12.5, REG), th.text2, Al::Rt)
            } else if ui.button(hid(id, 93), b, if w.busy.is_some() { "Working…" } else { "Install" }, w.path.is_none() && i == 0) && w.busy.is_none() {
                ui.cx.send(Cmd::WayfarerGet(id.to_string()));
                0.
            } else { 0. };
        }
        if let Some(p) = w.busy {
            let g = f.group(ui, &[34.])[0];
            crate::views::setup::bar(ui, r(g.x, g.cy() - 3., g.w, 6.), p, th.accent, th.text.a(0.14), 3.);
        }
        if !w.error.is_empty() {
            f.y += ui.c.para(r(f.x, f.y, f.w, 17.), &w.error, F(12.5, REG), rgb(0xe8503a), 17., 3, Al::L) + 8.;
        }
        if !crate::plat::mac() {
            f.head(ui, "Default browser");
            let g = f.group(ui, &[46.])[0];
            win_link(ui, g, "Choose your default browser", "Windows only lets you pick it yourself", "ms-settings:defaultapps");
        }
        let _ = c;
    }
    pub(super) fn live(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        if crate::plat::mac() {
            return;
        }
        let th = ui.cx.th.clone();
        f.head(ui, "Live Wallpapers");
        let cols = 3;
        let tw = (f.w - 24. - 24.) / 3.;
        let rh = tw * 0.62 + 30.;
        let n = crate::live::ALL.len() + 1;
        let g = f.group(ui, &[(n as f32 / cols as f32).ceil() * rh + 10.])[0];
        for i in 0..n {
            let b = r(g.x + (i % cols) as f32 * (tw + 12.), g.y + 12. + (i / cols) as f32 * rh, tw, tw * 0.62);
            let name = if i == 0 { "Off" } else { crate::live::ALL[i - 1].0 };
            let on = c.live.as_deref().unwrap_or("Off") == name;
            if i == 0 {
                ui.c.rr(b, 9., th.text.a(0.06));
                ui.c.sym_w("image", b.cx(), b.cy(), 26., th.text2, 1.8);
            } else {
                let k = format!("live-{i}");
                let p = match ui.cx.walls.get(&k) {
                    Some(p) => p.clone(),
                    None => {
                        let p = std::sync::Arc::new(crate::live::still(i - 1, 21., 288, 180));
                        ui.cx.walls.insert(k, p.clone());
                        p
                    }
                };
                ui.c.cover(&p, b, 9.);
                if c.lite {
                    ui.c.rr(b, 9., th.win.a(0.45))
                }
            }
            if on {
                ui.c.stroke(b.inset(-3.), 11.5, 2.5, th.accent)
            }
            ui.c.text(r(b.x, b.bottom() + 4., b.w, 17.), name, F(11.5, if on { SEMI } else { REG }), th.text, Al::C);
            if ui.click(hid(name, 94), b).clicked && !c.lite {
                c.live = (i > 0).then(|| name.to_string())
            }
        }
        if c.lite {
            let g = f.group(ui, &[40.])[0];
            lab(ui, g, "Lite mode keeps wallpapers still", "");
        } else if c.live.is_some() {
            let g = f.group(ui, &[46., 46.]);
            lab(ui, g[0], "Frames a second", "Fewer is easier on the graphics card");
            for (i, n) in [15u32, 30, 60].into_iter().enumerate() {
                if ui.button(hid("lvf", i), r(g[0].right() - (3 - i) as f32 * 52., g[0].cy() - 12., 48., 24.), &n.to_string(), c.live_fps == n) {
                    c.live_fps = n
                }
            }
            c.live_battery = sw(ui, g[1], "Keep moving on battery", "Always still while an app covers the screen or a game runs", c.live_battery);
        }
    }
}
pub const EDITIONS: [(&str, &str, &str); 2] = [
    ("firefox", "Firefox edition", "Mozilla's engine with its telemetry, accounts and sponsors taken out. Best for privacy and older PCs."),
    ("chromium", "Chromium edition", "Small and quick to start, using the Edge engine built into Windows. Runs Chrome's web pages and extensions."),
];
/// The mark beside what we recommend.
pub fn star(ui: &mut Ui, x: f32, cy: f32) -> f32 {
    let t = "Recommended";
    let f = F(10.5, SEMI);
    let q = r(x, cy - 8.5, measure(t, f) + 26., 17.);
    let a = ui.cx.th.accent;
    ui.c.rr(q, 8.5, a.a(0.16));
    ui.c.sym("*star", q.x + 11., q.cy() - 0.3, 10.5, a);
    ui.c.text(r(q.x + 19., q.y, q.w, q.h), t, f, a, Al::L);
    q.w
}
/// Wayfarer's icon: a road through evening hills.
pub fn logo(ui: &mut Ui, q: R) {
    let k = q.w / 100.;
    let c = &mut *ui.c;
    let at = |x: f32, y: f32| (q.x + x * k, q.y + y * k);
    c.push(q, 1.);
    c.rr_grad(q, 23. * k, rgb(0x5a7df2), rgb(0xffb489), false);
    c.circle(q.x + 50. * k, q.y + 50. * k, 14. * k, rgb(0xfff3d6));
    c.rr4(r(q.x, q.y + 56. * k, q.w, 44. * k), [0., 0., 23. * k, 23. * k], rgb(0x8a55b0));
    c.rr4(r(q.x, q.y + 66. * k, q.w, 34. * k), [0., 0., 23. * k, 23. * k], rgb(0x34226f));
    c.poly(&[at(48., 66.), at(53., 66.), at(50., 74.), at(60., 83.), at(74., 99.), at(30., 99.), at(38., 86.), at(44., 76.)], rgb(0xffc89a));
    c.pop();
}
