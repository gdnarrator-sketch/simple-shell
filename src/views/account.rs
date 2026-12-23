//! The Simple account: one for iSender and for the same settings on every PC. Used by Settings and by setup.
use super::sender::{face, secret, Born};
use crate::config::Fam;
use crate::gfx::*;
use crate::sender::engine::{good_name, good_password, Do, Phase, View};
use crate::sender::guard;
use crate::sys::*;
use crate::ui::*;

#[derive(Default)]
pub struct Account {
    /// Making a new one rather than coming back
    new: bool,
    name: String,
    born: Born,
    lock: bool,
    pass: String,
    who: String,
    said: Option<String>,
    asked: bool,
    named: bool,
    turn: f32,
}
/// Our mark with a wreath of dots around it that turns slowly.
pub fn wreath(ui: &mut Ui, cx: f32, cy: f32, rad: f32, turn: &mut f32) {
    if !ui.cx.cfg.calm() {
        *turn += ui.dt.min(0.1) * 0.12;
        ui.m.blink = true;
        ui.m.pace = 0.05
    }
    let hues = [0x5a8bff, 0x7a6cff, 0xb96bff, 0xff6fb1, 0xff8a65, 0xffc857, 0x6fd38a, 0x3fc7d6];
    for arm in 0..8 {
        for i in 0..5 {
            let t = i as f32 / 4.;
            // the arms wind like the mark in the middle does
            let a = (arm as f32 + t * 0.9) / 8. * std::f32::consts::TAU + *turn;
            let d = rad * (0.70 + 0.30 * t);
            let (c, n) = (rgb(hues[arm]), rgb(hues[(arm + 1) % 8]));
            ui.c.circle(cx + d * a.cos(), cy + d * a.sin(), rad * (0.030 + 0.022 * (t * 3.1).sin().max(0.)), c.mix(n, t * 0.9))
        }
    }
    let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark);
    ui.cx.icons.app(ui.c, "about", "Simple Shell", "", R::center(cx, cy, rad * 0.9, rad * 0.9), 1., st, dk)
}
fn link(ui: &mut Ui, id: u64, cx: f32, cy: f32, t: &str) -> bool {
    let w = measure(t, F(13., MED));
    let q = R::center(cx, cy, w + 14., 24.);
    let resp = ui.click(id, q);
    let c = ui.cx.th.accent;
    ui.c.text(q, t, F(13., MED), if resp.hover { c.a(0.7) } else { c }, Al::C);
    resp.clicked
}
impl Account {
    /// Setup begins with a new account, Settings with coming back.
    pub fn new(new: bool) -> Account {
        Account { new, ..Default::default() }
    }
    fn look(&mut self, ui: &mut Ui) -> Option<View> {
        let Some(e) = crate::sender::get() else {
            if !std::mem::replace(&mut self.asked, true) {
                ui.cx.send(Cmd::Account)
            }
            ui.m.blink = true;
            return None;
        };
        let mut g = e.view.lock().unwrap();
        if let Some(s) = g.error.take() {
            self.said = Some(s)
        }
        // only what is needed here; conversations can be long
        Some(View { phase: g.phase, me: g.me.clone(), password: g.password, busy: g.busy.clone(), codes: g.codes.clone(), born: g.born, relays: g.relays.clone(), cloud: g.cloud.clone(), ..Default::default() })
    }
    fn send(d: Do) {
        if let Some(e) = crate::sender::get() {
            e.send(d)
        }
    }
    /// What the big button does. True when there is nothing left to do here.
    pub fn go(&mut self) -> bool {
        let phase = crate::sender::get().map(|e| { let v = e.view.lock().unwrap(); (v.phase, v.busy.is_some()) });
        match phase {
            Some((Phase::Ready, _)) => {
                Self::send(Do::CodesSeen);
                return true;
            }
            Some((_, true)) | None => return false,
            Some((Phase::Locked, _)) => {
                Self::send(Do::Unlock(std::mem::take(&mut self.pass)));
                return false;
            }
            _ => {}
        }
        self.said = None;
        let no = |s: &str| Some(s.to_string());
        if self.new {
            match (good_name(&self.name), if self.lock { good_password(&self.pass) } else { Ok(()) }, self.born.read()) {
                (Err(e), ..) | (_, Err(e), _) | (_, _, Err(e)) => self.said = no(e),
                (Ok(_), _, Ok(b)) if guard::age(b.0, b.1) < guard::LEAST => self.said = no("Accounts are for people of 13 and older. Everything else in Simple Shell is yours without one."),
                (Ok(n), _, Ok(b)) => Self::send(Do::Join(n, if self.lock { std::mem::take(&mut self.pass) } else { String::new() }, b)),
            }
        } else {
            let p = std::mem::take(&mut self.pass).trim().to_string();
            if p.is_empty() {
                self.said = no("The password or a backup code is missing.")
            } else if p.starts_with("nsec1") {
                Self::send(Do::EnterKey(p))
            } else {
                Self::send(Do::Enter(self.who.clone(), p))
            }
        }
        false
    }
    /// The page inside `q`. Gives back how tall it is, and whether it was skipped.
    pub fn draw(&mut self, ui: &mut Ui, q: R, setup: bool) -> (f32, bool) {
        let th = ui.cx.th.clone();
        if !self.named {
            self.named = true;
            let u = ui.cx.cfg.user_name.trim().to_string();
            self.name = good_name(if u.is_empty() { &ui.cx.sys.host.user } else { &u }).unwrap_or_default()
        }
        let v = self.look(ui);
        let w = q.w.min(380.);
        let x = q.cx() - w / 2.;
        let f = F(14., REG);
        let mut y = q.y + if setup { 0. } else { 14. };
        let ready = v.as_ref().is_some_and(|v| v.phase == Phase::Ready);
        if !ready {
            let rad = if setup { 50. } else { 62. };
            wreath(ui, q.cx(), y + rad, rad, &mut self.turn);
            y += rad * 2. + 14.
        }
        let Some(v) = v else { return (y - q.y + 200., false) };
        if let Some(b) = &v.busy {
            ui.c.text(r(q.x, y + 20., q.w, 24.), &format!("{b}…"), F(16., SEMI), th.text, Al::C);
            ui.c.text(r(q.x, y + 46., q.w, 20.), "This takes a moment.", F(13., REG), th.text2, Al::C);
            ui.m.blink = true;
            return (y - q.y + 120., false);
        }
        if ready {
            return (self.mine(ui, q, y, &v, setup) - q.y, false);
        }
        let mut go = false;
        if !setup {
            ui.c.text(r(q.x, y, q.w, 26.), if v.phase == Phase::Locked { "Welcome back." } else if self.new { "Your Simple account" } else { "One account for everything Simple Shell." }, F(18., BOLD), th.text, Al::C);
            y += 28.;
            let t = if v.phase == Phase::Locked { "Type your password to open your account on this PC." } else if self.new { "No email and no phone number. Your name gets a number that belongs only to you." } else { "Sign in to use iSender, and to have the same look and settings on all your PCs." };
            y += ui.c.para(r(q.cx() - w / 2. - 10., y, w + 20., 18.), t, F(12.8, REG), th.text2, 18., 3, Al::C) + 14.
        }
        let fh = 36.;
        if v.phase == Phase::Locked {
            go |= secret(ui, hid("ac-u", 0), r(x, y, w, fh), &mut self.pass, "Password", f);
            y += fh + 10.
        } else if self.new {
            go |= ui.field(hid("ac-n", 0), r(x, y, w, fh), &mut self.name, "Your name", f, false).1;
            y += fh + 9.;
            go |= self.born.draw(ui, r(x, y, w, fh), f);
            y += fh + 5.;
            y += ui.c.para(r(x, y, w, 15.), "Your birthday stays on this PC and keeps younger people safe in iSender. Nobody else sees it.", F(11.3, REG), th.text2, 15., 2, Al::C) + 8.;
            ui.c.text(r(x, y, w, 28.), "Protect it with a password", F(13.3, REG), th.text, Al::L);
            if ui.toggle(hid("ac-t", 0), x + w, y + 14., self.lock) {
                self.lock = !self.lock
            }
            y += 34.;
            if self.lock {
                go |= secret(ui, hid("ac-p", 0), r(x, y, w, fh), &mut self.pass, "Four random words, or ten letters with numbers", f);
                y += fh + 8.
            }
        } else {
            go |= ui.field(hid("ac-w", 0), r(x, y, w, fh), &mut self.who, "Name with number, like xemp#4821", f, false).1;
            y += fh + 9.;
            go |= secret(ui, hid("ac-q", 0), r(x, y, w, fh), &mut self.pass, "Password or backup code", f);
            y += fh + 10.
        }
        if let Some(s) = self.said.clone() {
            y += ui.c.para(r(x - 10., y, w + 20., 17.), &s, F(12.5, MED), rgb(if th.dark { 0xff7a72 } else { 0xc8322b }), 17., 3, Al::C) + 8.
        }
        if !setup {
            if ui.button(hid("ac-go", 0), r(x + w - 118., y, 118., 30.), "Continue", true) {
                go = true
            }
            y += 46.
        }
        if v.phase != Phase::Locked {
            if link(ui, hid("ac-m", 0), q.cx(), y + 12., if self.new { "I already have an account…" } else { "Create a new account…" }) {
                self.new = !self.new;
                self.said = None
            }
            y += 26.;
            if !self.new {
                if link(ui, hid("ac-f", 0), q.cx(), y + 12., "Forgot your password?") {
                    self.said = Some("Use one of the backup codes from the file in your Downloads folder instead of the password. The key at the end of that file works too. Nobody can reset it, not even us.".into())
                }
                y += 26.
            }
        }
        if go {
            self.go();
        }
        let mut skip = false;
        if setup {
            // like the other choices of setup: nothing here is needed to use Simple Shell
            let t = "Set Up Later";
            let tw = measure(t, F(13.5, MED));
            let by = (q.bottom() - 30.).max(y + 10.);
            let b = r(q.cx() - tw / 2. - 8., by, tw + 16., 26.);
            let resp = ui.click(hid("ac-l", 0), b);
            ui.c.text(b, t, F(13.5, MED), th.text2.a(if resp.hover { 1. } else { 0.8 }), Al::C);
            skip = resp.clicked
        } else {
            y += 10.;
            ui.c.sym_w("lock", q.cx(), y + 8., 15., th.accent, 2.);
            y += ui.c.para(r(q.cx() - 210., y + 20., 420., 16.), "Everything is locked on this PC before it leaves, with a key only you have. There is no company behind it that could read it, lose it, or sell it.", F(11.6, REG), th.text2, 16., 3, Al::C) + 30.
        }
        (y - q.y, skip)
    }
    /// Signed in.
    fn mine(&mut self, ui: &mut Ui, q: R, mut y: f32, v: &View, setup: bool) -> f32 {
        let th = ui.cx.th.clone();
        self.said = None;
        let s = if setup { 84. } else { 72. };
        face(ui, &v.me.key, &v.me.name, R::center(q.cx(), y + s / 2., s, s));
        y += s + 10.;
        ui.c.text(r(q.x, y, q.w, 26.), &v.me.handle(), F(19., BOLD), th.text, Al::C);
        y += 26.;
        ui.c.text(r(q.x, y, q.w, 18.), if setup { "You're all set. Friends find you by this name in iSender." } else { "Simple account" }, F(12.8, REG), th.text2, Al::C);
        y += 30.;
        if let (Some((l, at)), true) = (&v.codes, setup) {
            let w = q.w.min(460.);
            let b = r(q.cx() - w / 2., y, w, 172.);
            ui.c.rr(b, th.ctl_r.min(14.), th.text.a(0.05));
            ui.c.text(r(b.x, b.y + 12., b.w, 18.), if at.is_empty() { "Write down your backup codes" } else { "Your backup codes are in your Downloads folder" }, F(13.5, SEMI), th.text, Al::C);
            for (i, c) in l.iter().enumerate() {
                ui.c.text(r(b.x + 18. + (i % 2) as f32 * (b.w / 2. - 8.), b.y + 38. + (i / 2) as f32 * 21., b.w / 2. - 20., 20.), c, F(11.2, MONO), th.text, Al::L);
            }
            ui.c.para(r(b.x + 20., b.y + 130., b.w - 40., 16.), "One of them gets you back in if you lose this PC or forget your password. Whoever has them has your account, so keep them safe.", F(11.5, REG), th.text2, 16., 2, Al::C);
            y = b.bottom() + 16.
        }
        y
    }
    /// What an account can do, below its page in Settings.
    pub fn signed(&self) -> bool {
        crate::sender::get().is_some_and(|e| e.view.lock().unwrap().phase == Phase::Ready)
    }
    /// The row at the top of Settings' list.
    pub fn badge(ui: &mut Ui, u: R, on: bool) {
        let th = ui.cx.th.clone();
        let me = crate::sender::get().and_then(|e| { let v = e.view.lock().unwrap(); (v.phase != Phase::New).then(|| v.me.clone()) });
        let ink = if on && th.fam == Fam::Mac { Col::WHITE } else { th.text };
        let c = R::center(u.x + 24., u.cy(), 36., 36.);
        let (a, b) = match &me {
            Some(p) => {
                face(ui, &p.key, &p.name, c);
                (p.handle(), "Simple account")
            }
            None => {
                ui.c.rr_grad(c, 18., rgb(0xa9b2c0), rgb(0x838d9e), false);
                ui.c.sym_w("user", c.cx(), c.cy(), 19., Col::WHITE, 2.2);
                ("Sign in".to_string(), "with your Simple account")
            }
        };
        ui.c.text(r(u.x + 52., u.y + 7., u.w - 56., 17.), &a, F(13., SEMI), ink, Al::L);
        ui.c.text(r(u.x + 52., u.y + 24., u.w - 56., 15.), b, F(11., REG), if on && th.fam == Fam::Mac { ink.a(0.8) } else { th.text2 }, Al::L);
    }
}
