//! Settings > General > Software Update, for the looks made of Liquid Glass.
use super::nets::leaf;
use super::*;

/// A small i in a ring.
fn info(ui: &mut Ui, id: u64, x: f32, y: f32) -> bool {
    let th = form(ui);
    let o = ui.click(id, R::center(x, y, 26., 26.));
    let c = th.text.a(if o.hover { 0.8 } else { 0.52 });
    ui.c.ring(x, y, 9.6, 1.4, c);
    ui.c.circle(x, y - 4.2, 1.25, c);
    ui.c.line(&[(x - 1.5, y - 0.9), (x + 0.3, y - 0.9), (x + 0.3, y + 4.4)], 1.4, c);
    ui.c.line(&[(x - 1.9, y + 4.5), (x + 2.3, y + 4.5)], 1.4, c);
    o.clicked
}
/// What a release says about itself, without the marks GitHub's text has.
fn plain(n: &str, v: &str) -> Vec<String> {
    let v = crate::update::pretty(v);
    n.lines().map(|l| l.trim().trim_start_matches('#').trim().replace("**", "").replace('`', "")).filter(|l| !l.is_empty() && l.trim_start_matches("SimpleOS").trim() != v).map(|l| if let Some(l) = l.strip_prefix("- ").or(l.strip_prefix("* ")) { format!("•  {l}") } else { l }).collect()
}
fn width(t: &str) -> f32 { measure(t, F(13., REG)) + 13. }
impl Settings {
    pub(super) fn renew(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = form(ui);
        let u = ui.cx.sys.update.clone();
        let v = crate::update::pretty(crate::update::VERSION);
        let (have, going) = (u.state == UpState::Available, u.state == UpState::Working);
        let shown = if (have || going) && !u.version.is_empty() { u.version.as_str() } else { crate::update::VERSION };
        let new = crate::update::pretty(shown);
        let night = have && !c.tonight.is_empty() && c.tonight == u.version;
        let (t, b) = match &u.state {
            UpState::Idle => (format!("SimpleOS {v}"), "Not checked yet".into()),
            UpState::Checking => ("Checking for updates…".into(), format!("You have SimpleOS {v}")),
            UpState::Current => ("SimpleOS is up to date".into(), format!("SimpleOS {v}")),
            UpState::Available => (format!("SimpleOS {new}"), crate::plat::size_str(u.size)),
            UpState::Working => (format!("SimpleOS {new}"), if u.msg.is_empty() { "Installing…".into() } else { u.msg.clone() }),
            UpState::Failed(_) => ("The update didn't work".into(), format!("You have SimpleOS {v}")),
        };
        let say = match &u.state {
            UpState::Failed(e) => e.clone(),
            _ if night => "It will be installed tonight, between two and five, if this PC is on. SimpleOS starts again afterwards; your apps stay open.".into(),
            _ if have => plain(&u.notes, &u.version).into_iter().find(|l| l.len() > 12).map(|l| l.trim_start_matches("•  ").to_string()).unwrap_or("This update makes SimpleOS better.".into()),
            UpState::Current => format!("Checked {}", u.checked),
            _ if c.update_repo.trim().is_empty() => "Choose where updates come from under Automatic Updates.".into(),
            _ => String::new(),
        };
        let lines = if say.is_empty() { 0 } else { wrap(&say, F(12.4, REG), f.w - 24., 3).len() };
        let g = f.group(ui, &if lines > 0 { vec![61., 21. + lines as f32 * 16.] } else { vec![61.] });
        let q = g[0];
        super::super::verlogo::coin(ui.c, shown, q.x + 21., q.cy(), 21.5);
        // from the right: more, now, tonight
        let mut x = q.right();
        if have {
            if info(ui, hid("upi", 0), x - 11., q.cy()) { (self.more, self.card) = (true, 1) }
            x -= 28.
        }
        let ready = !matches!(u.state, UpState::Checking | UpState::Working) && !c.update_repo.trim().is_empty();
        if !going {
            let n = if have { "Update Now" } else { "Check Now" };
            let w = width(n);
            if ui.button(hid("upd", 0), r(x - w, q.cy() - 14., w, 28.), n, false) && ready { ui.cx.send(if have { Cmd::UpdateInstall } else { Cmd::UpdateCheck }) }
            x -= w + 8.;
            if have {
                let n = if night { "Not Tonight" } else { "Update Tonight" };
                let w = width(n);
                if ui.button(hid("upn", 0), r(x - w, q.cy() - 14., w, 28.), n, false) { c.tonight = if night { String::new() } else { u.version.clone() } }
                x -= w + 10.
            }
        }
        let room = x - q.x - 50.;
        ui.c.text(r(q.x + 50., q.cy() - 19., room, 20.), &fit(&t, F(13.4, MED), room, false), F(13.4, MED), th.text, Al::L);
        if going {
            let bar = r(q.x + 50., q.cy() + 5., room - 6., 6.);
            ui.c.rr(bar, 3., th.text.a(0.14));
            let k = ui.anim(hid("uppct", 0), u.pct.clamp(0.02, 1.), 8.);
            ui.c.rr(r(bar.x, bar.y, (bar.w * k).max(6.), 6.), 3., th.accent)
        } else { ui.c.text(r(q.x + 50., q.cy() + 1., room, 17.), &fit(&b, F(12.4, REG), room, false), F(12.4, REG), th.text2, Al::L); }
        if lines > 0 { ui.c.para(r(g[1].x + 2., g[1].y + 10., g[1].w - 4., 16.), &say, F(12.4, REG), th.text2, 16., 3, Al::L); }
        // ---- what Windows has
        if !crate::plat::mac() {
            f.head(ui, "Also Available");
            let g = f.group(ui, &[73.])[0];
            let some = u.win == UpState::Available;
            let sub = match &u.win {
                UpState::Idle => "Updates for Windows and its drivers, from Windows Update".into(),
                UpState::Checking => "Asking Windows Update… This can take a minute".into(),
                UpState::Current => if u.reboot { "Restart this PC to finish installing".into() } else { "Windows is up to date".to_string() },
                UpState::Available => match u.list.as_slice() { [a] => a.clone(), [a, b] => format!("{a} and {b}"), [a, r @ ..] => format!("{a} and {} more", r.len()), _ => "Windows updates".into() },
                UpState::Working => format!("Installing… {:.0}%  {}", u.pct * 100., u.msg),
                UpState::Failed(e) => e.clone(),
            };
            let mut x = g.right();
            if some { if info(ui, hid("upi", 1), x - 11., g.cy()) { (self.more, self.card) = (true, 6) } x -= 34. }
            let n = if some { "Update Now" } else { "Check Now" };
            let w = width(n);
            if ui.button(hid("wupd", 0), r(x - w, g.cy() - 14., w, 28.), n, false) && !matches!(u.win, UpState::Checking | UpState::Working) { ui.cx.send(if some { ask(u.list.len()) } else { Cmd::WinUpdCheck }) }
            let room = x - w - g.x - 14.;
            ui.c.text(r(g.x, g.y + 9., room, 20.), "Other Updates", F(13.4, REG), th.text, Al::L);
            ui.c.para(r(g.x, g.y + 30., room, 15.5), &sub, F(12., REG), th.text2, 15.5, 2, Al::L);
        }
        // ---- this version
        let g = f.group(ui, &[38.])[0];
        let k = ui.click(hid("upnews", 0), g);
        lab(ui, g, "Installed", "");
        ui.c.text(g, &format!("SimpleOS {v}"), F(13., REG), if k.hover { th.accent } else { th.text2 }, Al::Rt);
        if k.clicked { ui.cx.send(Cmd::Show(Popup::News)) }
        let g = f.group(ui, &[38., 38.]);
        for (i, (n, on)) in [("Automatic Updates", c.update_auto), ("Beta Updates", c.update_test)].into_iter().enumerate() {
            lab(ui, g[i], n, "");
            ui.c.text(r(g[i].x, g[i].y, g[i].w - 34., g[i].h), if on { "On" } else { "Off" }, F(13., REG), th.text2, Al::Rt);
            if info(ui, hid("upi", 2 + i), g[i].right() - 11., g[i].cy()) || ui.click(hid("uprow", i), r(g[i].x, g[i].y, g[i].w - 30., g[i].h)).clicked { (self.more, self.card) = (true, 2 + i as u8) }
        }
    }
    /// What the update is about: SimpleOS' own, or those of Windows.
    pub(super) fn renew_card(&mut self, ui: &mut Ui, q: R) {
        let th = form(ui);
        let u = ui.cx.sys.update.clone();
        let own = self.card == 1;
        let new = crate::update::pretty(&u.version);
        let rows: Vec<(String, String, String)> = if own { vec![(format!("SimpleOS {new}"), new.clone(), crate::plat::size_str(u.size))] } else { u.list.iter().map(|l| (l.clone(), String::new(), String::new())).collect() };
        let notes: Vec<String> = if own { plain(&u.notes, &u.version) } else { vec!["These come from Microsoft. Windows asks for permission before it installs them, and may need a restart.".into()] };
        let (rh, n) = (28., rows.len().clamp(1, 7) as f32);
        let long = notes.iter().map(|n| wrap(n, F(12.4, REG), 498., 8).len()).sum::<usize>() as f32;
        let p = leaf(ui, q, 560., if own { 186. + (long * 17.).clamp(34., 260.) } else { 220. + n * rh });
        let x = p.x + 18.;
        let w = p.w - 36.;
        ui.c.text(r(x + 6., p.y + 14., w, 20.), if own { "Updates are available for your SimpleOS" } else { "Updates are available for Windows" }, F(13.4, BOLD), th.text, Al::L);
        let b = r(x, p.y + 40., w, n * rh);
        ui.c.rr(b, 9., th.group);
        let id = hid("uplist", 0);
        let off = ui.scroll_begin(id, b, rows.len() as f32 * rh);
        for (i, (a, v, s)) in rows.iter().enumerate() {
            let q = r(b.x, b.y + i as f32 * rh - off, b.w, rh);
            let ink = if own { Col::WHITE } else { th.text };
            if own { ui.c.rr(q, 9., th.accent) } else if i % 2 == 1 { ui.c.rect(q, th.text.a(0.03)) }
            let k = R::center(q.x + 20., q.cy(), 17., 17.);
            ui.c.rr(k, 4.5, if own { Col::WHITE.a(0.24) } else { th.accent });
            ui.c.sym_w("check", k.cx(), k.cy(), 12., Col::WHITE, 3.6);
            let room = if own { q.w - 220. } else { q.w - 56. };
            ui.c.text(r(q.x + 42., q.y, room, q.h), &fit(a, F(13., REG), room, false), F(13., REG), ink, Al::L);
            ui.c.text(r(q.right() - 190., q.y, 80., q.h), v, F(13., REG), ink, Al::L);
            ui.c.text(r(q.right() - 100., q.y, 88., q.h), s, F(13., REG), ink, Al::Rt);
        }
        ui.scroll_end(id, b, rows.len() as f32 * rh);
        // ---- in words
        let d = r(x, b.bottom() + 14., w, p.bottom() - 60. - b.bottom() - 14.);
        ui.c.rr(d, 9., th.group);
        let head = if own { format!("SimpleOS {new}") } else { "Windows Update".into() };
        let hw = measure(&head, F(13., BOLD));
        ui.c.text(r(d.x + 11., d.y + 9., hw + 6., 18.), &head, F(13., BOLD), th.text, Al::L);
        ui.c.text(r(d.x + 11. + hw + 8., d.y + 9., 300., 18.), if own { "—  Restarts SimpleOS, not your PC" } else { "—  Restart May Be Required" }, F(13., REG), th.text2, Al::L);
        let v = r(d.x + 11., d.y + 31., d.w - 16., d.h - 38.);
        let f = F(12.4, REG);
        let l: Vec<String> = notes.iter().flat_map(|n| wrap(n, f, v.w - 12., 8)).collect();
        let id = hid("upwords", 0);
        let off = ui.scroll_begin(id, v, l.len() as f32 * 17.);
        for (i, t) in l.iter().enumerate() {
            let y = v.y + i as f32 * 17. - off;
            if y > v.y - 17. && y < v.bottom() { ui.c.text(r(v.x, y, v.w, 17.), t, f, th.text, Al::L); }
        }
        ui.scroll_end(id, v, l.len() as f32 * 17.);
        let y = p.bottom() - 43.;
        if own {
            let on = ui.cx.cfg.tonight == u.version;
            if ui.button(hid("cupn", 0), r(x, y, 126., 27.), if on { "Not Tonight" } else { "Update Tonight" }, false) {
                ui.cx.cfg.tonight = if on { String::new() } else { u.version.clone() };
                self.more = false;
                ui.cx.send(Cmd::ConfigChanged)
            }
        }
        if ui.button(hid("cupc", 0), r(p.right() - 204., y, 74., 27.), "Cancel", false) || ui.key(Key::Esc) { self.more = false }
        if ui.button(hid("cup", 0), r(p.right() - 120., y, 102., 27.), "Update Now", true) {
            self.more = false;
            ui.cx.send(if own { Cmd::UpdateInstall } else { ask(u.list.len()) })
        }
    }
    /// How updates come: by themselves, and which ones.
    pub(super) fn renew_how(&mut self, ui: &mut Ui, q: R) {
        let th = form(ui);
        let mut c = ui.cx.cfg.clone();
        let auto = self.card == 2;
        let p = leaf(ui, q, 460., if auto { 270. } else { 190. });
        let mut f = Form { x: p.x + 20., w: p.w - 40., y: p.y + 18., top: p.y };
        ui.c.text(r(f.x + 10., f.y, f.w, 24.), if auto { "Automatic Updates" } else { "Beta Updates" }, F(15., BOLD), th.text, Al::L);
        f.y += 34.;
        if auto {
            let g = f.group(ui, &[46., 46.]);
            c.update_auto = sw(ui, g[0], "Check every 5 minutes", "Asks before it installs anything, and uses almost nothing", c.update_auto);
            lab(ui, g[1], "Where updates come from", "A GitHub repository");
            let q = r(g[1].right() - 200., g[1].cy() - 14., 200., 28.);
            ui.c.rr(q, 7., th.ctl);
            if ui.field(hid("repo", 0), q, &mut c.update_repo, "owner/name", F(12.6, REG), true).0 { ui.cx.sys.update.state = UpState::Idle }
            f.y += ui.c.para(r(f.x + 10., f.y + 2., f.w - 20., 15.), "Finder, Settings, iSender, Mail, News, Clock and the other core apps are part of SimpleOS, so one update brings them all along.", F(11.6, REG), th.text2, 15., 3, Al::L);
        } else {
            let g = f.group(ui, &[58.])[0];
            let test = sw(ui, g, "Get beta versions", if crate::update::testing() { "You have one now. Off goes back to the finished version" } else { "New things first, with new bugs. You can always go back" }, c.update_test);
            if test != c.update_test {
                self.more = false;
                ui.cx.send(if test { Cmd::Show(Popup::Alert("Switch to beta versions?".into(), "They have what's still being tested: things can break or look unfinished. Your settings stay, and turning this off brings the finished version back.".into(), "Switch".into(), Box::new(Cmd::Channel(true)))) } else { Cmd::Channel(false) })
            }
        }
        self.done(ui, p);
        if c != ui.cx.cfg {
            ui.cx.cfg = c;
            ui.cx.send(Cmd::ConfigChanged)
        }
    }
}
fn ask(n: usize) -> Cmd {
    Cmd::Show(Popup::Alert(format!("Install {n} Windows update{}?", if n == 1 { "" } else { "s" }), "Save your work first. Windows will ask for permission, and may need a restart afterwards.".into(), "Install".into(), Box::new(Cmd::WinUpdInstall)))
}
