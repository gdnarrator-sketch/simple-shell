//! Settings > Simple Account, once somebody is signed in, and the pages it leads to.
use super::*;
use crate::config::Pc;
use crate::sender::engine::{good_name, good_password, Do, Person, Phase};
use crate::views::sender::{face, secret};

/// What is typed on these pages.
#[derive(Default)]
pub(super) struct Mine {
    name: String,
    named: bool,
    pass: String,
    who: String,
    said: String,
}
/// Only what these pages show; the conversations can be long.
struct Seen { me: Person, password: bool, findable: bool, receipts: bool, born: Option<(i32, u32)>, codes: Option<(Vec<String>, String)>, found: Option<(String, Option<Vec<Person>>)>, blocked: usize, cloud: bool, minor: bool }
fn seen(said: &mut String) -> Option<Seen> {
    let e = crate::sender::get()?;
    let mut v = e.view.lock().unwrap();
    if let Some(s) = v.error.take() { *said = s }
    (v.phase == Phase::Ready).then(|| Seen { me: v.me.clone(), password: v.password, findable: v.findable, receipts: v.receipts, born: v.born, codes: v.codes.clone(), found: v.found.clone(), blocked: v.blocked.len(), cloud: v.cloud.is_some(), minor: v.born.is_some_and(|b| crate::sender::guard::age(b.0, b.1) < 18) })
}
fn send(d: Do) { if let Some(e) = crate::sender::get() { e.send(d) } }
/// The little picture in front of a row.
fn tile(ui: &mut Ui, n: &str, t: R) {
    let (th, st) = (form(ui), ui.cx.cfg.icon_style);
    let k = t.w * 0.235;
    let gray = |ui: &mut Ui| {
        ui.c.shadow(t, k, 1.6, 0.6, Col::BLACK.a(0.22));
        ui.c.rr_grad(t, k, rgb(0xa6a6ab), rgb(0x85858b), false)
    };
    let white = |ui: &mut Ui| {
        ui.c.shadow(t, k, 1.8, 0.6, Col::BLACK.a(0.24));
        ui.c.rr(t, k, Col::WHITE)
    };
    match n {
        "Personal Information" => { gray(ui); ui.c.sym_w("t-idcard", t.cx(), t.cy(), t.w * 0.76, Col::WHITE, 2.) }
        "Sign-In & Security" => { gray(ui); ui.c.sym_w("t-keyshield", t.cx(), t.cy(), t.w * 0.76, Col::WHITE, 2.) }
        "Payment & Shipping" => { gray(ui); ui.c.sym_w("t-paycard", t.cx(), t.cy(), t.w * 0.76, Col::WHITE, 2.) }
        "Simple Drive" => {
            white(ui);
            ui.c.sym_w("t-cloud", t.cx(), t.cy() - t.w * 0.03, t.w * 0.90, rgb(0x2f9bff), 2.);
            // lighter towards the top
            ui.clip_push(r(t.x, t.y, t.w, t.h * 0.47));
            ui.c.sym_w("t-cloud", t.cx(), t.cy() - t.w * 0.03, t.w * 0.90, rgb(0x62bdff), 2.);
            ui.clip_pop()
        }
        "Family" => {
            white(ui);
            ui.c.sym_w("t-side", t.cx() - t.w * 0.25, t.cy() + t.w * 0.01, t.w * 0.66, rgb(0xa06cf0), 2.);
            ui.c.sym_w("t-side", t.cx() + t.w * 0.25, t.cy() + t.w * 0.01, t.w * 0.66, rgb(0x35c8a0), 2.);
            ui.c.sym_w("t-family", t.cx(), t.cy() + t.w * 0.01, t.w * 0.82, Col::WHITE, 2.);
            ui.c.sym_w("t-family", t.cx(), t.cy() + t.w * 0.02, t.w * 0.70, rgb(0x3f8dff), 2.)
        }
        "Media & Purchases" => { let u = t.inset(-t.w * 0.03); ui.cx.icons.app(ui.c, "store", "App Store", "", u, 1., st, th.dark) }
        _ => mark(ui, t)
    }
}
/// Our own mark, white on black.
pub(super) fn mark(ui: &mut Ui, t: R) {
    let k = t.w * 0.235;
    ui.c.shadow(t, k, 1.8, 0.6, Col::BLACK.a(0.24));
    ui.c.rr_grad(t, k, rgb(0x1c1c1f), Col::BLACK, false);
    ui.c.sym_w("shell", t.cx(), t.cy(), t.w * 0.68, Col::WHITE, 2.5)
}
/// A row that leads somewhere, as high as it is drawn in the design.
fn leads(ui: &mut Ui, q: R, n: &str, end: &str) -> bool {
    let th = form(ui);
    let o = ui.click(hid(n, 791), r(q.x - 8., q.y, q.w + 16., q.h));
    if o.hover { ui.c.rr(r(q.x - 7., q.y + 2., q.w + 14., q.h - 4.), 8f32.min(th.ctl_r.max(2.)), th.text.a(if o.held { 0.08 } else { 0.04 })) }
    tile(ui, n, R::center(q.x + 10.5, q.cy(), 21., 21.));
    ui.c.text(r(q.x + 32., q.y, q.w - 60., q.h), n, F(13.3, REG), th.text, Al::L);
    if !end.is_empty() { ui.c.text(r(q.x, q.y, q.w - 17., q.h), end, F(13.3, REG), th.text2, Al::Rt); }
    ui.c.sym_w("chevron-right", q.right() - 4., q.cy(), 13., th.text3.a(1.3), 2.5);
    o.clicked
}
/// A computer, drawn: this one shows its own wallpaper, the others colors of their own.
fn computer(ui: &mut Ui, q: R, p: &Pc, own: bool) {
    let wall = ui.cx.wall.full.clone().filter(|_| own);
    let n = p.id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as usize;
    let (a, b) = [(0x5a8df2, 0xf0a08c), (0x2b3a67, 0xff9a5a), (0x1d6b6f, 0x9be0b4), (0x6a4fd0, 0xf5a3d0)][n % 4];
    let show = |ui: &mut Ui, v: R| match &wall { Some((w, _)) => ui.c.cover(w, v, 1.2), None => { ui.c.rr_grad(v, 1.2, rgb(a), rgb(b), true); ui.c.arc(v.x + v.w * 0.2, v.bottom() + v.h * 0.2, v.h * 0.9, -1.5, 0.2, v.h * 0.18, Col::WHITE.a(0.22)) } };
    if p.laptop {
        let s = r(q.cx() - 16.5, q.cy() - 12., 33., 22.);
        ui.c.rr4(s, [2.4, 2.4, 0.6, 0.6], rgb(0x17181c));
        show(ui, s.inset(1.2));
        ui.c.rr_grad(r(q.cx() - 19.8, s.bottom(), 39.6, 2.), 1., rgb(0xa9adb6), rgb(0x767a83), false)
    } else {
        let s = r(q.cx() - 18., q.cy() - 14., 36., 22.);
        ui.c.rect(r(q.cx() - 3., s.bottom(), 6., 5.), rgb(0x9da1aa));
        ui.c.rr(r(q.cx() - 8., s.bottom() + 4.2, 16., 1.8), 0.9, rgb(0xb4b8c0));
        ui.c.rr(s, 2.2, rgb(0x17181c));
        show(ui, s.inset(1.2))
    }
}
/// What stands under a name, small.
pub(super) fn note(ui: &mut Ui, f: &mut Form, t: &str) {
    let th = form(ui);
    f.y += ui.c.para(r(f.x + 10., f.y, f.w - 20., 15.5), t, F(11.6, REG), th.text2, 15.5, 5, Al::L) + 12.
}
impl Settings {
    /// The page itself. False when nobody is signed in.
    pub(super) fn mine(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) -> bool {
        let Some(v) = seen(&mut self.me.said) else { return false };
        let th = form(ui);
        self.me.named = false;
        let y = f.y + 5.;
        face(ui, &v.me.key, &v.me.name, R::center(f.x + f.w / 2., y + 47.5, 95., 95.));
        ui.c.text(r(f.x, y + 107., f.w, 26.), &v.me.name, F(17.6, BOLD), th.text, Al::C);
        ui.c.text(r(f.x, y + 134., f.w, 20.), &v.me.handle(), F(13.2, REG), th.text2, Al::C);
        f.y = y + 173.;
        const ONE: [&str; 3] = ["Personal Information", "Sign-In & Security", "Payment & Shipping"];
        const TWO: [&str; 4] = ["Simple Drive", "Family", "Media & Purchases", "Sign in with Simple"];
        let g = f.tall(ui, &[43.5; 3]);
        for (q, n) in g.iter().zip(ONE) { if leads(ui, *q, n, "") { self.show(n) } }
        let g = f.tall(ui, &[43.5; 4]);
        let n = c.family.len();
        let end = match n { 0 => "Set Up".to_string(), 1 => "1 person".into(), n => format!("{n} people") };
        for (q, n) in g.iter().zip(TWO) { if leads(ui, *q, n, if n == "Family" { &end } else { "" }) { self.show(n) } }
        // ---- devices
        f.y += 7.;
        f.head(ui, "Devices");
        let here = Pc { id: c.pc_id.clone(), name: window::pc_name(ui.cx), model: ui.cx.sys.host.model.clone(), laptop: ui.cx.sys.battery.is_some(), day: 0 };
        let mut l = vec![here];
        let mut others: Vec<Pc> = if c.sync { c.pcs.iter().filter(|p| p.id != c.pc_id).cloned().collect() } else { vec![] };
        others.sort_by_key(|p| -p.day);
        l.extend(others);
        let g = f.tall(ui, &vec![56.; l.len()]);
        let today = crate::clock::millis() / 86_400_000;
        for (i, (q, p)) in g.iter().zip(&l).enumerate() {
            let own = i == 0;
            let o = ui.click(hid("acc-pc", i), r(q.x - 8., q.y, q.w + 16., q.h));
            if o.hover { ui.c.rr(r(q.x - 7., q.y + 2., q.w + 14., q.h - 4.), 8f32.min(th.ctl_r.max(2.)), th.text.a(0.04)) }
            computer(ui, r(q.x + 1., q.y, 40., q.h), p, own);
            ui.c.text(r(q.x + 51., q.y + 9.5, q.w - 80., 20.), &fit(&p.name, F(13.3, REG), q.w - 80., false), F(13.3, REG), th.text, Al::L);
            let kind = if !p.model.is_empty() { p.model.as_str() } else if p.laptop { "Laptop" } else { "Desktop PC" };
            let sub = if own { format!("This {kind}") } else { format!("{kind}  ·  {}", match today - p.day { ..=0 => "used today".into(), 1 => "used yesterday".to_string(), n => format!("used {n} days ago") }) };
            ui.c.text(r(q.x + 51., q.y + 28., q.w - 80., 17.), &fit(&sub, F(11.6, REG), q.w - 80., false), F(11.6, REG), th.text2, Al::L);
            ui.c.sym_w("chevron-right", q.right() - 4., q.cy(), 13., th.text3.a(1.3), 2.5);
            if o.clicked {
                if own { self.show("About") } else {
                    let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
                    let id = p.id.clone();
                    ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), vec![Item::new("Take Off This List", Cmd::App("pc-drop".into(), id))], (x, y, false))))
                }
            }
        }
        // ---- what binds them together
        let ask = c.sync && v.cloud && crate::sync::asks();
        let g = f.group(ui, if ask { &[46., 76.] } else { &[46.] });
        c.sync = sw(ui, g[0], "Same look and settings on all your PCs", "Locked with your key. Your own pictures stay on each PC", c.sync);
        if ask {
            lab(ui, r(g[1].x, g[1].y, g[1].w, 40.), "Another PC of yours has settings already", "");
            let w = 170.;
            if ui.button(hid("syt", 0), r(g[1].x, g[1].y + 38., w, 28.), "Use Those Here", true) { ui.cx.send(Cmd::SyncPick(true)) }
            if ui.button(hid("syt", 1), r(g[1].x + w + 10., g[1].y + 38., w, 28.), "Keep These", false) { ui.cx.send(Cmd::SyncPick(false)) }
        }
        f.y += 4.;
        if ui.button(hid("acc-out", 0), r(f.x + f.w - 96., f.y, 96., 27.), "Sign Out…", false) {
            ui.cx.send(Cmd::Show(Popup::Alert("Sign out of your Simple account?".into(), "Your messages are deleted from this PC. Only your password or a backup code gets you back in, so make sure you have one.".into(), "Sign Out".into(), Box::new(Cmd::AccountOut))))
        }
        f.y += 40.;
        true
    }
    /// The pages it leads to.
    pub(super) fn mine_page(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let page = PANES[self.pane].0;
        let th = form(ui);
        // these say something without an account, too
        match page {
            "Payment & Shipping" => {
                self.hero(ui, f, "There is nothing to pay for. SimpleOS, its themes and the apps in its stores are free.");
                let g = f.group(ui, &[46., 46.]);
                lab(ui, g[0], "Cards on file", "SimpleOS has no place to keep one");
                val(ui, g[0], "None");
                lab(ui, g[1], "Addresses", "Nothing is ever sent to you by mail");
                val(ui, g[1], "None");
                note(ui, f, "If something asks for your card or your address in the name of SimpleOS, it isn't from us. Close it, and tell us in iSender's community.");
                return
            }
            "Media & Purchases" => {
                self.hero(ui, f, "What you have from the App Store and the Theme Store. All of it is free.");
                let g = f.group(ui, &[46., 46.]);
                if act(ui, g[0], "App Store", "Apps for Windows, and those made for SimpleOS", "Open") { ui.cx.send(Cmd::App("store".into(), String::new())) }
                if act(ui, g[1], "Theme Store", "Looks, mods and small apps other people made", "Open") { ui.cx.send(Cmd::App("themestore".into(), String::new())) }
                let g = f.group(ui, &[46., 46.]);
                let n = c.plugins.len() + c.mods.len();
                lab(ui, g[0], "Mods and plugins that are on", "They can't see your files or who you are");
                val(ui, g[0], &n.to_string());
                if act(ui, g[1], "Everything you added", "Turn it on or off, or remove it", "Show") { self.show("Mods") }
                return
            }
            _ => {}
        }
        let Some(v) = seen(&mut self.me.said) else {
            let g = f.group(ui, &[46.])[0];
            if act(ui, g, "You aren't signed in", "This page belongs to your Simple account", "Sign In…") { self.show("Simple Account") }
            return
        };
        match page {
            "Personal Information" => {
                if !std::mem::replace(&mut self.me.named, true) { self.me.name = v.me.name.clone() }
                let g = f.group(ui, &[54., 46., 46.]);
                lab(ui, g[0], "Name", "What friends see in iSender");
                let b = r(g[0].right() - 262., g[0].cy() - 14., 180., 28.);
                ui.c.rr(b, th.ctl_r.min(7.), th.ctl);
                let go = ui.field(hid("me-name", 0), b, &mut self.me.name, "Your name", F(13., REG), true).1;
                let ok = self.me.name.trim() != v.me.name;
                if (ui.button(hid("me-save", 0), r(g[0].right() - 74., g[0].cy() - 14., 74., 28.), "Change", ok) || go) && ok {
                    match good_name(&self.me.name) { Ok(n) => { send(Do::Rename(n.clone())); (self.me.name, self.me.said) = (n, "Your name was changed".into()) } Err(e) => self.me.said = e.into() }
                }
                lab(ui, g[1], "Your number", "It belongs to you alone and can't be chosen");
                val(ui, g[1], v.me.handle().rsplit('#').next().map(|n| format!("#{n}")).as_deref().unwrap_or(""));
                lab(ui, g[2], "Birthday", "Stays on your PCs. Nobody else sees it");
                const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
                val(ui, g[2], &v.born.map_or("Not set".into(), |b| format!("{} {}", M[(b.1.clamp(1, 12) - 1) as usize], b.0)));
                let g = f.group(ui, &[46., 46.]);
                if act(ui, g[0], "Your code", "Friends paste it into a new message to reach you, whatever your name is", "Copy") {
                    if let Some(p) = crate::sender::crypt::unhex::<32>(&v.me.key) { ui.cx.send(Cmd::CopyText(crate::sender::crypt::bech("npub", &p))); self.me.said = "Your code was copied. Anybody may have it.".into() }
                }
                if act(ui, g[1], "Name on this PC", &window::pc_name(ui.cx), "Change…") { self.show("About") }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, &crate::plat::os("Windows account"), "", "ms-settings:yourinfo")
            }
            "Sign-In & Security" => {
                let g = f.group(ui, &[46., 50.]);
                lab(ui, g[0], "Password", if v.password { "Asked every time iSender opens" } else { "None yet. Anybody at this PC can open iSender" });
                val(ui, g[0], if v.password { "On" } else { "Off" });
                let b = r(g[1].x, g[1].cy() - 15., g[1].w - 82., 30.);
                let go = secret(ui, hid("me-pass", 0), b, &mut self.me.pass, if v.password { "New password, or empty for none" } else { "Four random words, or ten letters with numbers" }, F(13., REG));
                if ui.button(hid("me-set", 0), r(g[1].right() - 74., g[1].cy() - 14., 74., 28.), if v.password { "Change" } else { "Set" }, !self.me.pass.is_empty()) || go {
                    let p = std::mem::take(&mut self.me.pass);
                    if p.is_empty() && !v.password { self.me.said = "Type a password first.".into() } else {
                        match if p.is_empty() { Ok(()) } else { good_password(&p) } {
                            Ok(()) => { self.me.said = if p.is_empty() { "The password is off".into() } else { "Your password was changed".into() }; send(Do::Password(p)) }
                            Err(e) => self.me.said = e.into(),
                        }
                    }
                }
                let g = f.group(ui, &[46.])[0];
                if act(ui, g, "Backup codes", "Eight new ones, saved to your Downloads folder. The old ones stop working", "Make New") { send(Do::Codes) }
                if let Some((l, at)) = &v.codes {
                    let g = f.group(ui, &[24. + l.len().div_ceil(2) as f32 * 20.])[0];
                    for (i, c) in l.iter().enumerate() { ui.c.text(r(g.x + (i % 2) as f32 * g.w / 2., g.y + 12. + (i / 2) as f32 * 20., g.w / 2., 20.), c, F(11.4, MONO), th.text, Al::L); }
                    note(ui, f, if at.is_empty() { "Write these down. One of them gets you back in if you lose this PC or forget your password." } else { "They are in your Downloads folder too. Whoever has them has your account, so keep them safe." });
                }
                let g = f.group(ui, &[46., 46.]);
                let on = sw(ui, g[0], "Found by name", if v.minor { "Off, because you are under 18. Give friends your code instead" } else { "Others can find you by typing your name" }, v.findable);
                if on != v.findable && !v.minor { send(Do::Findable(on)) }
                let on = sw(ui, g[1], "Read receipts", "Friends see when you have read their messages", v.receipts);
                if on != v.receipts { send(Do::Receipts(on)) }
                let g = f.group(ui, &[46.])[0];
                if act(ui, g, "Blocked people", &match v.blocked { 0 => "Nobody".into(), n => n.to_string() }, "Show") { ui.cx.send(Cmd::App("isender".into(), "settings".into())) }
                note(ui, f, "Nobody can reset your password, not even us, because nobody else has your key. Nobody from SimpleOS will ever ask you for a password or a code.")
            }
            "Family" => {
                self.hero(ui, f, "The people closest to you, one click away. They need a Simple account, too.");
                if !c.family.is_empty() {
                    let g = f.tall(ui, &vec![50.; c.family.len()]);
                    let mut gone = None;
                    for (i, (q, (k, n))) in g.iter().zip(&c.family).enumerate() {
                        face(ui, k, n, R::center(q.x + 17., q.cy(), 32., 32.));
                        ui.c.text(r(q.x + 44., q.y, q.w - 250., q.h), &fit(n, F(13.3, REG), q.w - 250., false), F(13.3, REG), th.text, Al::L);
                        if ui.button(hid("fam-say", i), r(q.right() - 190., q.cy() - 13., 98., 26.), "Message", false) { send(Do::Open(vec![k.clone()])); ui.cx.send(Cmd::App("isender".into(), String::new())) }
                        if ui.button(hid("fam-off", i), r(q.right() - 84., q.cy() - 13., 84., 26.), "Remove", false) { gone = Some(i) }
                    }
                    if let Some(i) = gone { c.family.remove(i); }
                    if c.family.len() > 1 {
                        let g = f.group(ui, &[46.])[0];
                        if act(ui, g, "Everybody at once", "Opens a group with all of them in iSender", "Message All") { send(Do::Open(c.family.iter().map(|p| p.0.clone()).collect())); ui.cx.send(Cmd::App("isender".into(), String::new())) }
                    }
                }
                f.head(ui, "Add Somebody");
                let g = f.group(ui, &[50.])[0];
                let b = r(g.x, g.cy() - 15., g.w - 82., 30.);
                ui.c.rr(b, th.ctl_r.min(7.), th.ctl);
                let go = ui.field(hid("fam-who", 0), b, &mut self.me.who, "Name with number, or their code", F(13., REG), true).1;
                if (ui.button(hid("fam-find", 0), r(g.right() - 74., g.cy() - 14., 74., 28.), "Find", true) || go) && !self.me.who.trim().is_empty() { self.me.who = self.me.who.trim().into(); send(Do::Look(self.me.who.clone())) }
                match &v.found {
                    Some((q, None)) if *q == self.me.who => { note(ui, f, "Looking…"); ui.m.blink = true }
                    Some((q, Some(l))) if *q == self.me.who && l.is_empty() => note(ui, f, "Nobody was found. Ask them for their name with its number: it is under Personal Information on their PC."),
                    Some((q, Some(l))) if *q == self.me.who => {
                        let l: Vec<&Person> = l.iter().filter(|p| p.key != v.me.key && !c.family.iter().any(|x| x.0 == p.key)).take(5).collect();
                        if !l.is_empty() {
                            let g = f.tall(ui, &vec![50.; l.len()]);
                            let mut add = None;
                            for (i, (q, p)) in g.iter().zip(&l).enumerate() {
                                face(ui, &p.key, &p.name, R::center(q.x + 17., q.cy(), 32., 32.));
                                ui.c.text(r(q.x + 44., q.y, q.w - 140., q.h), &fit(&p.handle(), F(13.3, REG), q.w - 140., false), F(13.3, REG), th.text, Al::L);
                                if ui.button(hid("fam-add", i), r(q.right() - 74., q.cy() - 13., 74., 26.), "Add", true) { add = Some((p.key.clone(), p.handle())) }
                            }
                            if let Some(a) = add { if c.family.len() < 12 { c.family.push(a) } self.me.who.clear() }
                        }
                    }
                    _ => {}
                }
                note(ui, f, "Only you see this list, on all your PCs. Nobody is told that they are on it, and it gives nobody any rights over you or your computer.")
            }
            _ => {
                self.hero(ui, f, "Apps can ask who you are. They get your name with its number and nothing else, and only after you said yes.");
                if c.signed.is_empty() {
                    let g = f.group(ui, &[46.])[0];
                    lab(ui, g, "No app knows your name", "");
                } else {
                    let g = f.group(ui, &vec![46.; c.signed.len()]);
                    let mut gone = None;
                    for (i, (q, (_, n))) in g.iter().zip(&c.signed).enumerate() { if act(ui, *q, n, "Knows your name with its number", "Stop") { gone = Some(i) } }
                    if let Some(i) = gone { c.signed.remove(i); }
                }
                note(ui, f, "Every app gets a different number for you, so two apps can't find out that you are the same person from it. Your password, messages, birthday and key never leave SimpleOS.")
            }
        }
        if !self.me.said.is_empty() {
            let w = f.w.min(measure(&self.me.said, F(12.4, MED)) + 28.);
            let b = r(f.x + (f.w - w) / 2., f.y + 2., w, 27.);
            ui.c.rr(b, 13.5, th.text.a(0.07));
            ui.c.text(b, &fit(&self.me.said, F(12.4, MED), w - 12., false), F(12.4, MED), th.text, Al::C);
            f.y += 40.
        }
    }
}
