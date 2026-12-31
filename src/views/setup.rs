//! First-run setup. Covers every screen, greets you, and takes on the style you pick.
use super::panel::mark;
use super::settings::wall_thumb;
use crate::config::*;
use crate::gfx::*;
use crate::sys::*;
use crate::theme::{Theme, ACCENTS};
use crate::ui::*;

const HELLO: usize = 0;
const REGION: usize = 1;
const THEME: usize = 2;
const LOOK: usize = 3;
const NAME: usize = 4;
const GREET: usize = 5;
const OPTIONS: usize = 6;
const TUNE: usize = 7;
const BROWSER: usize = 8;
const WORK: usize = 9;
const DONE: usize = 10;
/// Comes after the greeting; numbered last so the others keep theirs
const ACCOUNT: usize = 11;
/// How much glass, for the looks made of it
const GLASS: usize = 12;
/// The last thing the newest looks say, over the finished picture
const HI: usize = 13;
/// The pages in the order they come.
fn place(s: usize) -> usize {
    [HELLO, REGION, THEME, LOOK, GLASS, NAME, GREET, ACCOUNT, OPTIONS, TUNE, BROWSER, WORK, HI, DONE].iter().position(|x| *x == s).unwrap_or(0)
}
const STEPS: [(usize, &str); 7] = [(REGION, "Region"), (LOOK, "Appearance"), (NAME, "About you"), (ACCOUNT, "Account"), (OPTIONS, "Options"), (TUNE, "Performance"), (BROWSER, "Browser")];
const WORDS: [&str; 6] = ["hello", "hola", "bonjour", "ciao", "hallo", "olá"];
/// Name, 24-hour clock
const REGIONS: [(&str, &str, bool); 42] = [
    ("Argentina", "AR", true), ("Australia", "AU", false), ("Austria", "AT", true), ("Belgium", "BE", true), ("Brazil", "BR", true), ("Canada", "CA", false), ("Chile", "CL", true), ("China mainland", "CN", true),
    ("Colombia", "CO", false), ("Czechia", "CZ", true), ("Denmark", "DK", true), ("Egypt", "EG", false), ("Finland", "FI", true), ("France", "FR", true), ("Germany", "DE", true), ("Greece", "GR", true),
    ("India", "IN", false), ("Indonesia", "ID", true), ("Ireland", "IE", true), ("Israel", "IL", true), ("Italy", "IT", true), ("Japan", "JP", true), ("Kazakhstan", "KZ", true), ("Mexico", "MX", false), ("Netherlands", "NL", true),
    ("New Zealand", "NZ", false), ("Nigeria", "NG", true), ("Norway", "NO", true), ("Philippines", "PH", false), ("Poland", "PL", true), ("Portugal", "PT", true), ("Romania", "RO", true), ("Russia", "RU", true), ("South Africa", "ZA", true),
    ("South Korea", "KR", false), ("Spain", "ES", true), ("Sweden", "SE", true), ("Switzerland", "CH", true), ("Türkiye", "TR", true), ("Ukraine", "UA", true), ("United Kingdom", "GB", true), ("United States", "US", false),
];
/// Every country there is a choice of: name, two letters.
pub fn countries() -> impl Iterator<Item = (&'static str, &'static str)> {
    REGIONS.iter().map(|r| (r.0, r.1))
}
pub fn country(k: &str) -> &'static str {
    REGIONS.iter().find(|r| r.1 == k).map_or("Choose…", |r| r.0)
}
pub struct Setup {
    step: usize,
    t: f32,
    picked: bool,
    find: String,
    region: usize,
    sent: bool,
    /// 1 forwards, -1 backwards: which way content slides in
    dir: f32,
    /// Only the browser question, for people who already have SimpleOS
    solo: bool,
    /// 0 Firefox edition, 1 Chromium edition, 2 neither
    pick: usize,
    tune: bool,
    /// Our startup and lock screen in place of Windows'
    screens: bool,
    acc: super::account::Account,
}
impl Setup {
    /// `geo` is the two-letter region Windows is set to.
    pub fn new(cx: &mut Cx, geo: &str) -> Setup {
        if cx.cfg.user_name.is_empty() {
            let u = cx.sys.host.user.clone();
            let mut c = u.chars();
            cx.cfg.user_name = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        }
        if cx.cfg.pc_name.is_empty() {
            cx.cfg.pc_name = std::env::var("COMPUTERNAME").unwrap_or("My PC".into())
        }
        let region = REGIONS.iter().position(|r| r.1 == geo).unwrap_or(39);
        cx.cfg.clock_24h = REGIONS[region].2;
        Setup { step: HELLO, t: 0., picked: false, find: String::new(), region, sent: false, dir: 1., solo: false, pick: 0, tune: true, screens: true, acc: super::account::Account::new(true) }
    }
    /// One page for people who have just updated: would they like Wayfarer?
    pub fn browser(cx: &mut Cx) -> Setup {
        let keep = cx.cfg.clone();
        let mut s = Setup::new(cx, "");
        cx.cfg = keep;
        s.step = BROWSER;
        s.picked = true;
        s.solo = true;
        s
    }
    pub fn at(step: usize, cx: &mut Cx) -> Setup {
        let mut s = Setup::new(cx, "US");
        s.step = step;
        s.t = 1.8;
        s.picked = step > THEME;
        s
    }
    /// Jumps to a step as if just reached, for filming.
    pub fn film(&mut self, step: usize) {
        self.step = step;
        self.t = 0.;
        self.picked = false;
        self.dir = 1.;
    }
    fn go(&mut self, ui: &mut Ui, to: usize) {
        self.dir = if place(to) > place(self.step) { 1. } else { -1. };
        self.step = to;
        self.t = 0.;
        ui.m.focus = 0;
        ui.m.active = 0;
        ui.m.anim.remove(&hid("suin", 0));
        ui.m.animating = true;
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        self.t += ui.dt;
        let (sw, sh) = ui.cx.screen;
        let full = r(0., 0., sw, sh);
        let keep = ui.cx.th.clone();
        // Until a style is chosen everything is plain paper or plain ink
        let fam = if self.picked { keep.fam } else { Fam::Mac };
        if !self.picked && keep.fam != Fam::Mac {
            let c = Config { look: Look::GoldenGate, ..ui.cx.cfg.clone() };
            ui.cx.th = Theme::new(&c);
        }
        let dark = keep.dark;
        let paper = if dark { Col::BLACK } else { Col::WHITE };
        ui.c.rect(full, paper);
        match self.step {
            HELLO => self.hello(ui, full),
            GREET => self.greet(ui, full, fam),
            WORK | DONE => self.work(ui, full, fam),
            HI => self.hi(ui, full),
            _ => self.page(ui, full, fam),
        }
        // paper gives way to the chosen style
        let b = ui.anim_from(hid("subg", fam as usize), if fam == Fam::Mac { 0. } else { 1. }, 0., 5.);
        if b > 0.01 && self.step > HELLO {
            ui.c.rect(full, paper.a(b))
        }
        ui.cx.th = keep;
        if place(self.step) < place(WORK) {
            ui.m.blink = true
        }
    }

    // ---------------------------------------------------------------- greeting

    fn hello(&mut self, ui: &mut Ui, f: R) {
        self.backdrop(ui, f, Fam::Mac);
        let mut th = ui.cx.th.clone();
        (th.text, th.text2) = (Col::WHITE, Col::WHITE.a(0.82));
        ui.cx.th.text = Col::WHITE;
        let len = 2.7;
        let n = (self.t / len) as usize % WORDS.len();
        let t = self.t % len;
        ui.m.animating = true;
        let size = (f.w * 0.15).min(f.h * 0.27);
        script(ui, WORDS[n], f.cx(), f.cy() - size * 0.05, size, ease(t / 1.25), 1. - ((t - 2.25) / 0.4).clamp(0., 1.));
        let a = ((self.t - 1.3) / 0.6).clamp(0., 1.);
        let q = R::center(f.cx(), f.bottom() - 120., 170., 44.);
        ui.c.push(q.inset(-40.), a);
        let go = ui.button(hid("sugo", 0), q, "Get Started", true);
        ui.c.pop();
        let l = R::center(f.cx(), f.bottom() - 72., 130., 22.);
        let resp = ui.click(hid("suskip", 0), l);
        ui.c.text(l, "Skip setup", F(12.5, REG), if resp.hover { th.text } else { th.text2.a(a) }, Al::C);
        if resp.clicked || ui.key(Key::Esc) {
            self.sent = true;
            ui.cx.send(Cmd::SetupDone)
        } else if go || ui.key(Key::Enter) {
            self.go(ui, REGION)
        }
    }
    fn greet(&mut self, ui: &mut Ui, f: R, fam: Fam) {
        self.backdrop(ui, f, fam);
        let th = Self::ink(ui, fam);
        ui.m.animating = true;
        let t = self.t;
        let a = ease(t / 0.7) * (1. - ((t - 2.6) / 0.4).clamp(0., 1.));
        let s = format!("Hello, {}", ui.cx.cfg.user_name.trim());
        let y = f.cy() + (1. - ease(t / 0.9)) * 16.;
        let w = if matches!(fam, Fam::Win10 | Fam::Win7) { LIGHT } else { BOLD };
        let mut z = (f.w * 0.055).clamp(34., 76.);
        while measure(&s, F(z, w)) > f.w - 80. && z > 18. {
            z -= 2.
        }
        ui.c.text(R::center(f.cx(), y, f.w - 40., z * 1.4), &s, F(z, w), th.text.a(a), Al::C);
        let b = ease((t - 0.7) / 0.6) * a;
        ui.c.text(R::center(f.cx(), y + z * 0.95, f.w - 40., 30.), &format!("Nice to meet you. Setting up {}.", ui.cx.cfg.pc_name.trim()), F(17., REG), th.text2.a(b), Al::C);
        if t > 3. {
            self.go(ui, ACCOUNT)
        }
    }
    fn work(&mut self, ui: &mut Ui, f: R, fam: Fam) {
        self.backdrop(ui, f, fam);
        let th = Self::ink(ui, fam);
        ui.m.animating = true;
        // the bar tracks real work: the wallpaper and app list are prepared behind this screen
        let apps = ui.cx.sys.apps.len();
        let ready = apps > 0 || self.t > 9.;
        let p = ui.anim(hid("suwk", 0), if ready { (self.t / 4.6).min(1.) } else { (self.t / 5.).min(0.62) }, 4.);
        let msg = match (p * 4.) as i32 {
            0 => "Painting your wallpaper".to_string(),
            1 => "Reading your folders".into(),
            2 if apps > 0 => format!("Found {apps} apps"),
            2 => "Looking for your apps".into(),
            _ => "Arranging your desktop".into(),
        };
        let t = "Getting things ready";
        let c = f.cy();
        match fam {
            Fam::Mac => {
                let (st, dk) = (IconStyle::Default, th.dark);
                ui.cx.icons.app(ui.c, "about", "", "", R::center(f.cx(), c - 70., 110., 110.), 1., st, dk);
                bar(ui, R::center(f.cx(), c + 40., 240., 6.), p, th.text.a(0.85), th.text.a(0.16), 3.);
                ui.c.text(R::center(f.cx(), c + 72., 400., 22.), &msg, F(13., REG), th.text2, Al::C);
            }
            Fam::Win10 => {
                // five dots chasing round a circle
                for i in 0..5 {
                    let u = (self.t * 0.62 - i as f32 * 0.055).rem_euclid(1.);
                    let e = u + 0.13 * (u * std::f32::consts::TAU).sin();
                    let a = e * std::f32::consts::TAU + 1.57;
                    ui.c.circle(f.cx() + 26. * a.cos(), c - 50. + 26. * a.sin(), 3.4, th.text.a((u * 7.).min(1.).min((1. - u) * 7.)));
                }
                ui.c.text(R::center(f.cx(), c + 22., 600., 34.), t, F(24., LIGHT), th.text, Al::C);
                ui.c.text(R::center(f.cx(), c + 56., 600., 26.), &format!("{msg}  {:.0}%", p * 100.), F(15., REG), th.text2, Al::C);
            }
            Fam::Win7 => {
                let q = R::center(f.cx(), c, 460., 150.);
                aero(ui, q, "Set Up SimpleOS");
                ui.c.text(r(q.x + 24., q.y + 44., 400., 26.), t, F(16., REG), rgb(0x003399).mix(Col::WHITE, if th.dark { 0.6 } else { 0. }), Al::L);
                let b = r(q.x + 24., q.y + 82., q.w - 48., 16.);
                ui.c.rr_grad(b, 3., rgb(0xe6e6e6), rgb(0xcfcfcf), false);
                ui.c.rr_grad(r(b.x + 1., b.y + 1., (b.w - 2.) * p, b.h - 2.), 2., rgb(0x9af0a0), rgb(0x18b83a), false);
                ui.c.rect(r(b.x + 1., b.y + 1., (b.w - 2.) * p, 6.), Col::WHITE.a(0.45));
                ui.c.stroke(b, 3., 1., rgb(0x9a9a9a));
                ui.c.text(r(q.x + 24., q.y + 106., 400., 20.), &msg, F(12.5, REG), th.text2, Al::L);
            }
            _ => {
                mark(ui.c, Fam::Win10, f.cx(), c - 70., 3.6, th.text, th.accent);
                ui.c.text(R::center(f.cx(), c + 4., 600., 34.), t, F(24., if fam == Fam::Gnome { BOLD } else { REG }), th.text, Al::C);
                bar(ui, R::center(f.cx(), c + 44., 300., if fam == Fam::Gnome { 8. } else { 6. }), p, th.accent, th.text.a(0.16), 4.);
                ui.c.text(R::center(f.cx(), c + 74., 400., 22.), &msg, F(13., REG), th.text2, Al::C);
            }
        }
        if p > 0.995 && self.t > 4.8 && !self.sent {
            if fam == Fam::Mac && ui.cx.cfg.glassy() {
                return self.go(ui, HI);
            }
            self.sent = true;
            self.step = DONE;
            ui.cx.send(Cmd::SetupDone)
        }
    }
    /// The wallpaper as it will be, a word written over it, and one button.
    fn hi(&mut self, ui: &mut Ui, f: R) {
        let p = Self::big(ui, 1280, 800);
        ui.c.cover(&p, f, 0.);
        let size = (f.w * 0.105).min(f.h * 0.2);
        ui.m.animating = self.t < 3.;
        let t = ease(self.t / 1.5);
        ui.c.push(f, 0.22);
        script_in(ui, "welcome", f.cx(), f.cy() + size * 0.02, size, t, 1., [Col::BLACK; 5]);
        ui.c.pop();
        let w = Col::WHITE;
        script_in(ui, "welcome", f.cx(), f.cy(), size, t, 1., [w, rgb(0xfff4e2), rgb(0xfdeee6), rgb(0xf6ecf6), rgb(0xe8ecff)]);
        let a = ((self.t - 1.2) / 0.6).clamp(0., 1.);
        let q = R::center(f.cx(), f.bottom() - 118., 106., 36.);
        ui.c.push(q.inset(-20.), a);
        ui.c.shadow(q, 18., 10., 2., Col::BLACK.a(0.18));
        ui.c.glass_over(&p, f, q, 18., Glass { tint: Col::WHITE.a(0.62), lens: 1., rim: 1., sat: 1.4, frost: 0.8, side: 1. });
        ui.c.text(q, "Get Started", F(13., MED), Col::BLACK.a(0.88), Al::C);
        ui.c.pop();
        if (ui.click(hid("sugo", 1), q).clicked || ui.key(Key::Enter) || ui.key(Key::Esc)) && !self.sent {
            self.sent = true;
            self.step = DONE;
            self.t = 9.;
            ui.cx.send(Cmd::SetupDone)
        }
    }

    // ---------------------------------------------------------------- the pages

    /// Scenery behind the pages for each style.
    fn backdrop(&self, ui: &mut Ui, f: R, fam: Fam) {
        let th = ui.cx.th.clone();
        match fam {
            Fam::Gnome => ui.c.rect(f, th.win_alt),
            // as a new Mac greets: the picture out of focus, and a window in the middle of it
            Fam::Mac => {
                let p = Self::big(ui, 320, 200);
                ui.c.cover(&p, f, 0.);
                ui.c.rect(f, if th.dark { Col::BLACK.a(0.22) } else { Col::WHITE.a(0.12) })
            }
            Fam::Win10 if th.eleven => {
                let p = super::boot::pic(ui);
                ui.c.cover(&p, f, 0.);
                let bd = ui.cx.wall.clone();
                ui.c.glass(f, 0., &bd, Glass { tint: th.win_alt.a(if th.dark { 0.55 } else { 0.45 }), lens: 0., rim: 0., sat: 1.4, frost: 1., side: 0. });
            }
            Fam::Win10 => {
                ui.c.rr_grad(f, 0., rgb(0x0a4c86), rgb(0x06305c), true);
                ui.c.circle(f.right() * 0.86, f.y - 80., f.w * 0.34, Col::WHITE.a(0.025));
                ui.c.circle(f.right() * 0.95, f.y + 40., f.w * 0.22, Col::WHITE.a(0.03));
            }
            Fam::Plasma | Fam::Win7 => {
                let p = Self::big(ui, 1280, 800);
                ui.c.cover(&p, f, 0.);
            }
        }
    }
    /// The look's picture. A small one is blurred, for behind the Mac's window.
    fn big(ui: &mut Ui, w: u32, h: u32) -> std::sync::Arc<Pixmap> {
        let (now, c) = (ui.cx.th.look, &ui.cx.cfg);
        // with Liquid Glass off the picture stays that of the chosen look
        let (look, dark) = (if now == c.style() { c.look } else { now }, ui.cx.th.dark);
        let k = format!("big-{}-{dark}-{w}", look.name());
        if let Some(p) = ui.cx.walls.get(&k) {
            return p.clone();
        }
        let mut p = std::sync::Arc::new(crate::wallpaper::render(look, dark, w, h));
        if w < 600 {
            let bd = Backdrop::new(&p, 0., 0., 7.);
            let mut c = Canvas::new(w, h, 1.);
            c.glass(r(0., 0., w as f32, h as f32), 0., &bd, Glass { tint: Col::CLEAR, lens: 0., rim: 0., sat: 1.25, frost: 1., side: 0. });
            p = std::sync::Arc::new(c.px)
        }
        ui.cx.walls.retain(|k, _| !k.starts_with("big-"));
        ui.cx.walls.insert(k, p.clone());
        p
    }
    /// Colours for text placed straight on the backdrop.
    fn ink(ui: &Ui, fam: Fam) -> Theme {
        let mut th = ui.cx.th.clone();
        if th.eleven {
            return th;
        }
        if fam == Fam::Win10 || fam == Fam::Win7 || fam == Fam::Plasma {
            let w = fam != Fam::Plasma || th.dark;
            th.text = if w { Col::WHITE } else { rgb(0x10202c) };
            th.text2 = th.text.a(0.78);
        }
        th
    }
    fn page(&mut self, ui: &mut Ui, f: R, fam: Fam) {
        self.backdrop(ui, f, fam);
        let (title, sub) = match self.step {
            REGION => ("Select Your Country or Region", "This sets how your clock and dates appear."),
            THEME => ("Choose your desktop", "Pick a style. You can switch any time in Settings."),
            GLASS if !ui.cx.cfg.liquid_glass => ("Liquid Glass", "It's off. Windows, menus and the Dock look like they did before macOS 26. Settings has every earlier style."),
            GLASS => ("Liquid Glass", "Slide from clear to tinted to reveal content beneath or add more opacity."),
            LOOK => ("Make it yours", "Choose light or dark, and an accent color."),
            TUNE => ("Get the most from your PC", "Windows settings that help games and speed. You can change each one later in Settings."),
            BROWSER if self.solo => ("Would you like to install Wayfarer?", "A private browser that matches your desktop. New with this version of SimpleOS."),
            BROWSER => ("Choose your browser", "Wayfarer matches your desktop and keeps trackers out. Your current browser stays."),
            ACCOUNT if self.acc.signed() => ("Your Simple account", "One account for iSender and all your PCs."),
            ACCOUNT => ("Your Simple account", "For messages in iSender, and the same settings on all your PCs. No email needed."),
            NAME => ("Tell us your name", if crate::plat::mac() { "This stays on this Mac. Your Mac account isn't changed." } else { "This stays on this PC. Your Windows account isn't changed." }),
            _ => ("A few last choices", "These are all in Settings later."),
        };
        let slide = ui.anim_from(hid("suin", 0), 1., 0., 9.);
        let sx = slide * 40. * self.dir;
        let ok = self.step != NAME || !ui.cx.cfg.user_name.trim().is_empty();
        let last = self.step == BROWSER || (self.step == OPTIONS && crate::plat::mac());
        let solo = self.solo;
        let (back, yes) = if solo { ("Not Now", if self.pick < 2 { "Install" } else { "Continue" }) } else { ("Back", "") };
        let mut act = 0; // 1 next, -1 back
        let c;
        // the newest Macs set themselves up in a card with everything on its left edge
        let neo = fam == Fam::Mac && (!self.picked || ui.cx.cfg.glassy());
        match fam {
            Fam::Mac if neo => {
                let q;
                (q, c, act) = self.card(ui, f, title, sub, slide, sx, back, if solo { yes } else { "Continue" }, ok);
                let _ = q;
            }
            Fam::Mac => {
                let th = ui.cx.th.clone();
                let q = R::center(f.cx(), f.cy(), (f.w - 60.).min(if self.step == THEME { 1040. } else { 860. }), (f.h - 60.).min(680.));
                let k = th.win_r.max(10.) + 8.;
                ui.c.shadow(q, k, 60., 18., Col::BLACK.a(0.34));
                ui.c.rr(q, k, th.win);
                ui.c.stroke(q, k, 0.6, Col::BLACK.a(if th.dark { 0.6 } else { 0.10 }));
                if th.dark {
                    ui.c.stroke(q.inset(0.6), k - 0.6, 0.6, Col::WHITE.a(0.16))
                }
                // small screens do without the symbol
                let tall = q.h > 600.;
                let s = match self.step { REGION => "globe", THEME => "palette", LOOK => "contrast", NAME | ACCOUNT => "user", TUNE => "gauge", BROWSER => "compass", _ => "sliders-horizontal" };
                let top = if tall {
                    ui.c.sym_w(s, q.cx() + sx, q.y + 52., 44., th.accent.a(1. - slide), 1.5);
                    q.y + 84.
                } else {
                    q.y + 22.
                };
                ui.c.text(r(q.x + sx, top, q.w, 36.), title, F(26., BOLD), th.text.a(1. - slide), Al::C);
                ui.c.text(r(q.x + sx, top + 37., q.w, 22.), sub, F(13.5, REG), th.text2.a(1. - slide), Al::C);
                let w = (q.w - 96.).min(if self.step == THEME { 940. } else { 700. });
                let y = q.bottom() - 58.;
                c = r(q.cx() - w / 2., top + 74., w, y - top - 90.);
                if ui.button(hid("subk", 0), r(q.right() - 250., y, 104., 34.), back, false) {
                    act = -1
                }
                if ok_button(ui, r(q.right() - 134., y, 110., 34.), if solo { yes } else { "Continue" }, ok) {
                    act = 1
                }
            }
            Fam::Gnome => {
                let th = ui.cx.th.clone();
                let h = r(f.x, f.y, f.w, 47.);
                ui.c.rect(h, th.toolbar);
                ui.c.rect(r(f.x, h.bottom(), f.w, 1.), th.sep);
                ui.c.text(h, if solo { "Wayfarer" } else { STEPS.iter().find(|s| s.0 == self.step).map_or("", |s| s.1) }, F(14., BOLD), th.text, Al::C);
                if ui.button(hid("subk", 0), r(8., 7., 88., 33.), if solo { back } else { "Previous" }, false) {
                    act = -1
                }
                if ok_button(ui, r(f.right() - 86., 7., 78., 33.), if solo { yes } else { "Next" }, ok) {
                    act = 1
                }
                let s = match self.step { REGION => "globe", THEME => "palette", LOOK => "contrast", NAME | ACCOUNT => "user", TUNE => "gauge", BROWSER => "compass", _ => "sliders-horizontal" };
                let top = (f.h * 0.09).clamp(56., 100.);
                ui.c.sym_w(s, f.cx() + sx, top + 18., 46., th.accent, 1.6);
                ui.c.text(r(f.x + sx, top + 50., f.w, 38.), title, F(28., BOLD), th.text, Al::C);
                ui.c.text(r(f.x + sx, top + 88., f.w, 22.), sub, F(14.5, REG), th.text2, Al::C);
                let w = (f.w - 80.).min(700.);
                c = r(f.cx() - w / 2., top + 126., w, f.h - top - 126. - 24.);
            }
            Fam::Plasma => {
                let th = ui.cx.th.clone();
                let q = R::center(f.cx(), f.cy(), (f.w - 60.).min(980.), (f.h - 60.).min(680.));
                ui.c.shadow(q, 6., 50., 14., Col::BLACK.a(0.45));
                ui.c.rr(q, 6., th.win);
                ui.c.rr4(r(q.x, q.y, q.w, 34.), [6., 6., 0., 0.], th.toolbar);
                ui.c.text(r(q.x, q.y, q.w, 34.), "Welcome to SimpleOS", F(13., REG), th.text, Al::C);
                let s = r(q.x, q.y + 34., 200., q.h - 34.);
                ui.c.rr4(s, [0., 0., 0., 6.], th.toolbar);
                ui.c.rect(r(s.right(), s.y, 1., s.h), th.sep);
                if solo {
                    super::settings::extra::logo(ui, R::center(s.cx(), s.y + 90., 92., 92.));
                    ui.c.text(R::center(s.cx(), s.y + 160., s.w, 26.), "Wayfarer", F(17., SEMI), th.text, Al::C);
                }
                for (i, (n, t)) in STEPS.iter().enumerate().filter(|_| !solo) {
                    let b = r(s.x + 6., s.y + 10. + i as f32 * 38., s.w - 12., 35.);
                    let on = *n == self.step;
                    if on {
                        ui.c.rr(b, 4., th.accent.a(0.28));
                        ui.c.stroke(b, 4., 1., th.accent);
                    }
                    let done = place(*n) < place(self.step);
                    ui.c.sym_w(if done { "circle-check" } else { "circle" }, b.x + 18., b.cy(), 15., if done { rgb(0x27ae60) } else { th.text2 }, 2.);
                    ui.c.text(r(b.x + 36., b.y, 150., b.h), t, F(13., REG), th.text, Al::L);
                }
                let y = q.bottom() - 48.;
                ui.c.rect(r(s.right(), y, q.w - 200., 1.), th.sep);
                if ui.button(hid("subk", 0), r(q.right() - 212., y + 9., 96., 30.), back, false) {
                    act = -1
                }
                if ok_button(ui, r(q.right() - 108., y + 9., 96., 30.), if solo { yes } else { "Next" }, ok) {
                    act = 1
                }
                ui.c.text(r(s.right() + 24. + sx, q.y + 48., 600., 30.), title, F(22., REG), th.text, Al::L);
                ui.c.text(r(s.right() + 24. + sx, q.y + 78., 600., 20.), sub, F(13., REG), th.text2, Al::L);
                c = r(s.right() + 24., q.y + 110., q.right() - s.right() - 48., y - q.y - 118.);
            }
            Fam::Win10 if ui.cx.th.eleven => {
                // one rounded card in the middle, as Windows 11 sets itself up
                let th = ui.cx.th.clone();
                let q = R::center(f.cx(), f.cy(), (f.w - 60.).min(940.), (f.h - 50.).min(700.));
                ui.c.shadow(q, 8., 40., 12., Col::BLACK.a(0.28));
                ui.c.rr(q, 8., th.win.a(if th.dark { 0.94 } else { 0.90 }));
                ui.c.stroke(q, 8., 1., th.text.a(0.10));
                ui.c.text(r(q.x + sx, q.y + 34., q.w, 38.), title, F(26., SEMI), th.text, Al::C);
                ui.c.text(r(q.x + sx, q.y + 72., q.w, 22.), sub, F(14., REG), th.text2, Al::C);
                let y = q.bottom() - 60.;
                if ui.button(hid("subk", 0), r(q.right() - 262., y, 112., 34.), back, false) {
                    act = -1
                }
                if ok_button(ui, r(q.right() - 140., y, 112., 34.), if solo { yes } else if last { "Accept" } else { "Next" }, ok) {
                    act = 1
                }
                let w = (q.w - 80.).min(800.);
                c = r(q.cx() - w / 2., q.y + 108., w, y - q.y - 118.);
            }
            Fam::Win10 => {
                // white on blue, buttons bottom right
                let k = ui.cx.th.clone();
                let mut c10 = ui.cx.cfg.clone();
                c10.mode = Mode::Dark;
                ui.cx.th = Theme { accent: rgb(0x2f8fe0), win: rgb(0x0a3f70), win_alt: rgb(0x0a3f70), dark: k.dark, ..Theme::new(&c10) };
                let top = (f.h * 0.08).clamp(28., 86.);
                ui.c.text(r(f.x + sx, top, f.w, 46.), title, F(32., LIGHT), Col::WHITE, Al::C);
                ui.c.text(r(f.x + sx, top + 48., f.w, 24.), sub, F(15., REG), Col::WHITE.a(0.8), Al::C);
                let w = (f.w - 80.).min(780.);
                c = r(f.cx() - w / 2., top + 92., w, f.h - top - 92. - 100.);
                let y = f.bottom() - 72.;
                if ui.button(hid("subk", 0), r(f.right() - 300., y, 126., 34.), back, false) {
                    act = -1
                }
                if ok_button(ui, r(f.right() - 164., y, 126., 34.), if solo { yes } else if last { "Accept" } else { "Next" }, ok) {
                    act = 1
                }
            }
            Fam::Win7 => {
                let q = R::center(f.cx(), f.cy(), (f.w - 60.).min(820.), (f.h - 50.).min(660.));
                aero(ui, q, "Set Up SimpleOS");
                let th = ui.cx.th.clone();
                let b = R::center(q.x + 24., q.y + 16., 24., 24.);
                let resp = ui.click(hid("subk", 0), b);
                ui.c.circle(b.cx(), b.cy(), 12., if resp.hover { rgb(0x3f9af0) } else { rgb(0x2a6cb8) });
                ui.c.circle(b.cx(), b.cy() - 4., 8., Col::WHITE.a(0.25));
                ui.c.sym_w("arrow-left", b.cx(), b.cy(), 14., Col::WHITE, 3.);
                if resp.clicked {
                    act = -1
                }
                ui.c.text(r(q.x + 38. + sx, q.y + 46., 600., 26.), title, F(18., REG), rgb(0x003399).mix(Col::WHITE, if th.dark { 0.6 } else { 0. }), Al::L);
                ui.c.text(r(q.x + 38. + sx, q.y + 74., 600., 20.), sub, F(13., REG), th.text2, Al::L);
                let y = q.bottom() - 46.;
                ui.c.rect(r(q.x + 7., y, q.w - 14., 39.), th.win_alt);
                ui.c.rect(r(q.x + 7., y, q.w - 14., 1.), th.sep);
                if ok_button(ui, r(q.right() - 98., y + 8., 78., 24.), if solo { yes } else { "Next" }, ok) {
                    act = 1
                }
                c = r(q.x + 38., q.y + 104., q.w - 76., y - q.y - 112.);
            }
        }
        let c = c.off(sx, 0.);
        match self.step {
            REGION if neo => self.region_list(ui, c),
            REGION => self.region_page(ui, c),
            GLASS => self.glass_page(ui, c),
            THEME => self.theme_page(ui, c),
            LOOK => self.look_page(ui, c, fam),
            NAME => act = act.max(self.name_page(ui, c) as i32 * ok as i32),
            ACCOUNT => {
                let (_, skip) = self.acc.draw(ui, c, true);
                // whoever signs in is done with this page when they say so; everybody else may pass
                if skip {
                    act = 2
                } else if act == 1 && !self.acc.go() {
                    act = 0
                }
            }
            TUNE => self.tune_page(ui, c),
            BROWSER => self.browser_page(ui, c),
            _ => self.option_page(ui, c),
        }
        if ui.key(Key::Enter) && ok && !matches!(self.step, NAME | ACCOUNT) {
            act = 1
        }
        if act != 0 {
            let to = if act > 0 {
                match self.step {
                    ACCOUNT => OPTIONS,
                    // every other look is in the Theme Store
                    REGION | THEME => LOOK,
                    LOOK if ui.cx.cfg.glassy() && ui.cx.cfg.over.is_none() => GLASS,
                    LOOK | GLASS => NAME,
                    NAME => GREET,
                    // the pages after this change Windows settings, or need a Windows program
                    OPTIONS if !crate::plat::mac() => TUNE,
                    TUNE => BROWSER,
                    _ => WORK,
                }
            } else {
                match self.step {
                    OPTIONS => ACCOUNT,
                    ACCOUNT => NAME,
                    NAME if ui.cx.cfg.glassy() && ui.cx.cfg.over.is_none() => GLASS,
                    GLASS => LOOK,
                    LOOK => REGION,
                    s => s - 1,
                }
            };
            if solo {
                // "Back" is "Not now" on this page
                ui.cx.cfg.wayfarer_asked = true;
                if act == 1 && self.pick < 2 && !self.sent {
                    ui.cx.send(Cmd::WayfarerGet(super::settings::extra::EDITIONS[self.pick].0.into()))
                }
                if !self.sent {
                    self.sent = true;
                    ui.cx.send(Cmd::SetupDone)
                }
                return;
            }
            if to == WORK && !crate::plat::mac() {
                ui.cx.cfg.wayfarer_asked = true;
                if self.pick < 2 {
                    ui.cx.send(Cmd::WayfarerGet(super::settings::extra::EDITIONS[self.pick].0.into()))
                }
                let adv = crate::perf::advice(&ui.cx.sys.perf.on);
                if self.tune && !adv.is_empty() {
                    ui.cx.send(Cmd::PerfSet(adv))
                }
            }
            if to == WORK {
                (ui.cx.cfg.boot_screen, ui.cx.cfg.boot_lock) = (true, true);
                if !crate::plat::mac() && self.screens {
                    ui.cx.send(Cmd::LockImage(true));
                    if ui.cx.cfg.launch_at_login {
                        ui.cx.send(Cmd::EarlyStart(true))
                    }
                }
            }
            if act == 1 && matches!(self.step, REGION | THEME) {
                self.picked = true
            }
            self.go(ui, to)
        }
    }
    /// A white card of 800 by 600: a round button to go back, a symbol drawn in blue lines, the text
    /// under it to the left, and pale buttons in the corner. Gives the card, room for the page, and what was pressed.
    #[allow(clippy::too_many_arguments)]
    fn card(&mut self, ui: &mut Ui, f: R, title: &str, sub: &str, slide: f32, sx: f32, back: &str, yes: &str, ok: bool) -> (R, R, i32) {
        let th = ui.cx.th.clone();
        let q = R::center(f.cx(), f.cy(), (f.w - 60.).min(if self.step == THEME { 1000. } else { 800. }), (f.h - 90.).min(if self.step == THEME { 680. } else { 600. }));
        // the bar along the top: our mark, the network and the time
        let w = Col::WHITE.a(0.95);
        mark(ui.c, Fam::Mac, f.x + 27., f.y + 14., 1., w, w);
        let time = crate::clock::now().format(if ui.cx.cfg.clock_24h { "%H:%M" } else { "%-I:%M %p" }).to_string();
        let tw = ui.c.text(r(f.right() - 160., f.y, 146., 28.), &time, F(13., MED), w, Al::Rt);
        ui.c.sym_w("wifi", f.right() - 14. - tw.max(measure(&time, F(13., MED))) - 24., f.y + 14., 15., w, 2.2);
        let k = 28.;
        ui.c.shadow(q, k, 50., 16., Col::BLACK.a(0.30));
        ui.c.shadow(q, k, 4., 0.5, Col::BLACK.a(0.30));
        ui.c.rr(q, k, if th.dark { rgb(0x1e1e20) } else { Col::WHITE });
        ui.c.stroke(q, k, 0.6, if th.dark { Col::WHITE.a(0.18) } else { Col::BLACK.a(0.12) });
        let mut act = 0;
        let solo = back == "Not Now";
        if !solo {
            let b = R::center(q.x + 38., q.y + 38., 36., 36.);
            let resp = ui.click(hid("subk", 0), b);
            pale(ui, b, resp.held);
            ui.c.sym_w("chevron-left", b.cx() - 0.8, b.cy(), 18., th.text, 2.2);
            if resp.clicked {
                act = -1
            }
        }
        // wide pages use more of the card
        let side: f32 = match self.step { THEME => 40., OPTIONS | TUNE | BROWSER | ACCOUNT => 105., _ => 175. };
        let side = side.min(q.w * 0.22);
        let cw = q.w - 2. * side;
        let x = q.x + side + sx;
        let mut y = q.y + if matches!(self.step, THEME) { 24. } else { 62. };
        if self.step == REGION && q.h > 560. {
            let (a, b) = (rgb(0x3f8fe6), rgb(0x2257c8));
            globe(ui, x + 40., y + 46., 38., a.a(1. - slide), b.a(1. - slide));
            y += 110.;
        }
        let tx = if self.step == THEME { x + 24. } else { x };
        ui.c.text(r(tx, y, cw, 22.), title, F(17., BOLD), th.text.a(1. - slide), Al::L);
        y += 22.;
        if self.step != REGION {
            let h = ui.c.para(r(tx, y, cw.min(450.), 21.), sub, F(16.5, REG), th.text2.a(1. - slide), 21., 3, Al::L);
            y += h.max(21.)
        }
        let by = q.bottom() - 58.;
        let b = r(q.right() - 150., by, 130., 38.);
        let resp = ui.click(hid("sunx", 0), b);
        pale(ui, b, resp.held && ok);
        ui.c.text(b, yes, F(13., MED), if ok { th.text } else { th.text3 }, Al::C);
        if resp.clicked && ok {
            act = 1
        }
        if solo {
            let b = r(q.right() - 290., by, 130., 38.);
            let resp = ui.click(hid("subk", 0), b);
            pale(ui, b, resp.held);
            ui.c.text(b, back, F(13., MED), th.text, Al::C);
            if resp.clicked {
                act = -1
            }
        }
        if self.step == GLASS {
            let on = ui.cx.cfg.liquid_glass;
            let b = r(q.x + 20., by, 178., 38.);
            let resp = ui.click(hid("sugl", 0), b);
            pale(ui, b, resp.held);
            ui.c.text(b, if on { "Turn Off Liquid Glass" } else { "Turn On Liquid Glass" }, F(13., MED), th.text, Al::C);
            if resp.clicked {
                ui.cx.cfg.liquid_glass = !on
            }
        }
        if f.bottom() - q.bottom() > 60. {
            ui.c.text(R::center(f.cx(), q.bottom() + 40., 500., 18.), "Press Return to continue.", F(13., SEMI), Col::WHITE.a(0.95), Al::C);
        }
        let gap = match self.step { THEME => 12., REGION => 8., _ => 28. };
        (q, r(x, y + gap, cw, by - y - gap - 12.), act)
    }
    /// Countries in a plain list; a letter jumps to the first one that starts with it.
    fn region_list(&mut self, ui: &mut Ui, c: R) {
        let th = ui.cx.th.clone();
        let l = r(c.x, c.y, c.w, c.h.min(222.));
        ui.c.rect(l, if th.dark { rgb(0x28282a) } else { Col::WHITE });
        let (id, rh) = (hid("surl", 0), 20.);
        let tot = REGIONS.len() as f32 * rh + 4.;
        let mid = |n: usize| (n as f32 * rh - l.h / 2. + rh / 2.).clamp(0., (tot - l.h).max(0.));
        let was = self.region;
        if let Some(k) = ui.i.text.chars().next().filter(|k| k.is_alphabetic()) {
            let k = k.to_lowercase().to_string();
            // the same letter again goes on to the next one
            let n = REGIONS.len();
            if let Some(i) = (1..=n).map(|d| (was + d) % n).find(|i| REGIONS[*i].0.to_lowercase().starts_with(&k)) {
                self.region = i
            }
        }
        if ui.key(Key::Down) {
            self.region = (self.region + 1).min(REGIONS.len() - 1)
        }
        if ui.key(Key::Up) {
            self.region = self.region.saturating_sub(1)
        }
        if self.region != was || !ui.m.scroll.contains_key(&id) {
            let y = mid(self.region);
            ui.m.scroll.insert(id, (y, y, 0.));
        }
        let off = ui.scroll_begin(id, l, tot);
        for (i, g) in REGIONS.iter().enumerate() {
            let b = r(l.x, l.y + 2. + i as f32 * rh - off, l.w, rh);
            if b.bottom() < l.y || b.y > l.bottom() {
                continue;
            }
            let on = self.region == i;
            if on {
                ui.c.rect(b, th.accent.mix(Col::BLACK, 0.12))
            }
            ui.c.text(r(b.x + 9., b.y, b.w - 20., b.h), g.0, F(13., REG), if on { Col::WHITE } else { th.text }, Al::L);
            if ui.click(hid("sureg", i), b).clicked {
                self.region = i
            }
        }
        ui.scroll_end(id, l, tot);
        ui.c.stroke(l.inset(-1.5), 2., 3., th.accent.a(0.45));
        ui.cx.cfg.region = REGIONS[self.region].1.into();
        ui.cx.cfg.clock_24h = REGIONS[self.region].2;
    }
    /// The desktop with the real glass on it, and the slider under it.
    fn glass_page(&mut self, ui: &mut Ui, c: R) {
        let th = ui.cx.th.clone();
        let h = (c.h - 54.).min(302.);
        let b = r(c.x, c.y, (h * 1.49).min(c.w), h);
        super::settings::glass_picture(ui, b);
        if ui.cx.cfg.liquid_glass {
            let s = r(c.x, b.bottom() + 14., b.w, 36.);
            ui.c.rr(s, 9., th.text.a(0.055));
            let mut v = ui.cx.cfg.glass;
            super::settings::glass_slider(ui, s.inset(4.), &mut v);
            ui.cx.cfg.glass = v
        }
    }
    fn region_page(&mut self, ui: &mut Ui, c: R) {
        let th = ui.cx.th.clone();
        let w = c.w.min(460.);
        let c = r(c.cx() - w / 2., c.y, w, c.h.min(430.));
        ui.field(hid("sur", 0), r(c.x, c.y, c.w, 34.), &mut self.find, "Search", F(14., REG), false);
        let l = r(c.x, c.y + 44., c.w, c.h - 44.);
        let k = th.ctl_r.min(14.);
        ui.c.rr(l, k, if th.group.3 == 255 { th.group } else { th.text.a(0.045) });
        ui.c.stroke(l, k, 1., th.text.a(0.12));
        let q = self.find.to_lowercase();
        let v: Vec<usize> = (0..REGIONS.len()).filter(|i| REGIONS[*i].0.to_lowercase().contains(&q)).collect();
        let id = hid("surl", 0);
        let tot = v.len() as f32 * 38. + 8.;
        if !ui.m.scroll.contains_key(&id) {
            let y = (self.region as f32 * 38. - l.h / 2. + 19.).clamp(0., (tot - l.h).max(0.));
            ui.m.scroll.insert(id, (y, y, 0.));
        }
        let off = ui.scroll_begin(id, l, tot);
        for (n, i) in v.iter().enumerate() {
            let b = r(l.x + 5., l.y + 4. + n as f32 * 38. - off, l.w - 10., 36.);
            if b.bottom() < l.y || b.y > l.bottom() {
                continue;
            }
            let resp = ui.click(hid("sureg", *i), b);
            let on = self.region == *i;
            if on || resp.hover {
                ui.c.rr(b, k.min(9.), if on { th.accent } else { th.hover })
            }
            ui.c.text(r(b.x + 14., b.y, b.w - 50., b.h), REGIONS[*i].0, F(14.5, if on { MED } else { REG }), if on { Col::WHITE } else { th.text }, Al::L);
            if on {
                ui.c.sym_w("check", b.right() - 18., b.cy(), 16., Col::WHITE, 3.)
            }
            if resp.clicked {
                self.region = *i;
                ui.cx.cfg.region = REGIONS[*i].1.into();
                ui.cx.cfg.clock_24h = REGIONS[*i].2;
            }
        }
        ui.scroll_end(id, l, tot);
    }
    fn theme_page(&mut self, ui: &mut Ui, c: R) {
        let look = ui.cx.cfg.look;
        if let Some(l) = theme_grid(ui, c, self.picked.then_some(look)) {
            ui.cx.cfg.look = l;
            ui.cx.cfg.wallpaper = None;
            self.picked = true;
            ui.m.animating = true;
        }
    }
    fn look_page(&mut self, ui: &mut Ui, c: R, fam: Fam) {
        let th = ui.cx.th.clone();
        let w = ((c.w - 40.) / 3.).min(214.);
        let x0 = c.cx() - (3. * w + 40.) / 2.;
        let h = w * 0.64;
        let look = ui.cx.cfg.look;
        for (i, (n, m)) in [("Light", Mode::Light), ("Dark", Mode::Dark), ("Auto", Mode::Auto)].into_iter().enumerate() {
            let b = r(x0 + i as f32 * (w + 20.), c.y + 6., w, h);
            mini(ui, look, m == Mode::Dark, b);
            if m == Mode::Auto {
                ui.c.push(r(b.cx(), b.y - 1., b.w / 2. + 1., b.h + 2.), 1.);
                mini(ui, look, true, b);
                ui.c.pop();
            }
            let on = ui.cx.cfg.mode == m;
            if on {
                ui.c.stroke(b.inset(-5.), 13f32.min(th.ctl_r + 3.), 3., th.accent)
            }
            ui.c.text(r(b.x, b.bottom() + 10., b.w, 22.), n, F(14., if on { SEMI } else { REG }), th.text, Al::C);
            if ui.click(hid(n, 700), b).clicked {
                ui.cx.cfg.mode = m
            }
        }
        let y = c.y + h + 72.;
        let win7 = fam == Fam::Win7;
        ui.c.text(r(c.x, y, c.w, 22.), if win7 { "Window color" } else { "Accent color" }, F(14., SEMI), th.text, Al::C);
        for i in 0..8 {
            let x = c.cx() + (i as f32 - 3.5) * 42.;
            let col = if win7 { rgb(crate::theme::AERO[i].1) } else if i == 0 {
                let c = Config { accent: 0, ..ui.cx.cfg.clone() };
                Theme::new(&c).accent
            } else { rgb(if th.dark { ACCENTS[i].2 } else { ACCENTS[i].1 }) };
            let b = R::center(x, y + 48., 32., 32.);
            let on = if win7 { ui.cx.cfg.w7_glass == i } else { ui.cx.cfg.accent == i };
            let k = th.ctl_r.min(16.);
            if on {
                ui.c.stroke(b.inset(-4.), k + 4., 2.4, th.text.a(0.8))
            }
            ui.c.rr_grad(b, k, col.mix(Col::WHITE, 0.16), col, false);
            if ui.click(hid("suac", i), b.inset(-4.)).clicked {
                if win7 { ui.cx.cfg.w7_glass = i } else { ui.cx.cfg.accent = i }
            }
        }
        self.font_row(ui, r(c.x, y + 88., c.w, 44.))
    }
    /// The font that belongs to the look, when it isn't there already.
    fn font_row(&mut self, ui: &mut Ui, c: R) {
        use crate::fonts;
        let th = ui.cx.th.clone();
        let look = ui.cx.cfg.look;
        let (name, note) = match fonts::suits(look).and_then(fonts::free) {
            Some(f) => (f.name.to_string(), format!("The font that goes with this look. Free, {:.0} MB", f.size as f32 / 1e6)),
            None if look.fam() == Fam::Mac && !crate::plat::mac() => if ui.cx.cfg.sf < 2 { ("SF Pro".into(), "Comes straight from Apple when you continue, under Apple's terms".into()) } else { ("Inter".into(), "Free, and already here".into()) },
            None => return,
        };
        let w = c.w.min(if fonts::sf_suits(look) { 640. } else { 520. });
        let b = r(c.cx() - w / 2., c.y, w, c.h);
        let k = th.ctl_r.min(14.);
        ui.c.rr(b, k, if th.group.3 == 255 { th.group } else { th.text.a(0.045) });
        ui.c.stroke(b, k, 1., th.text.a(0.12));
        ui.c.sym_w("type", b.x + 24., b.cy(), 19., th.accent, 1.9);
        ui.c.text(r(b.x + 46., b.cy() - 18., b.w - 150., 18.), &name, F(13.5, MED), th.text, Al::L);
        ui.c.text(r(b.x + 46., b.cy(), b.w - 160., 16.), &note, F(11.3, REG), th.text2, Al::L);
        let bt = r(b.right() - 108., b.cy() - 14., 98., 28.);
        match fonts::suits(look) {
            Some(id) if fonts::has(id) => ui.c.sym_w("circle-check", bt.right() - 14., b.cy(), 19., rgb(0x34a853), 2.2),
            Some(id) => {
                let busy = fonts::BUSY.lock().unwrap().is_some();
                if ui.button(hid("sufn", 0), bt, if busy { "Getting it…" } else { "Get It" }, false) && !busy {
                    ui.cx.send(Cmd::FontGet(id.into()))
                }
            }
            None => {
                // it comes by itself after setup, unless somebody would rather not
                let no = ui.cx.cfg.sf == 2;
                if ui.button(hid("sufn", 0), bt, if no { "Use SF Pro" } else { "Use Inter" }, false) { ui.cx.cfg.sf = if no { 1 } else { 2 } }
                if !no {
                    let (t, f) = ("Apple means it for designing apps for its own systems.", F(11.6, REG));
                    let (tw, lw) = (measure(t, f), measure("Read the Terms", F(11.6, MED)));
                    let x = b.cx() - (tw + lw + 7.) / 2.;
                    ui.c.text(r(x, b.bottom() + 6., tw + 4., 18.), t, f, th.text2, Al::L);
                    let l = r(x + tw + 7., b.bottom() + 6., lw + 4., 18.);
                    let o = ui.click(hid("sufn", 1), l);
                    ui.c.text(l, "Read the Terms", F(11.6, MED), th.accent.a(if o.hover { 0.7 } else { 1. }), Al::L);
                    if o.clicked { ui.cx.send(Cmd::Uri(fonts::APPLE.into())) }
                }
            }
        }
    }
    fn name_page(&mut self, ui: &mut Ui, c: R) -> bool {
        let th = ui.cx.th.clone();
        let w = c.w.min(400.);
        let x = c.cx() - w / 2.;
        let a = ui.cx.cfg.user_name.clone();
        let ch = a.trim().chars().next().unwrap_or('?').to_uppercase().to_string();
        let y = c.y + 6.;
        // on the newest card everything keeps to the left
        let neo = th.fam == Fam::Mac && ui.cx.cfg.glassy();
        let (w, x) = if neo { (c.w, c.x) } else { (w, x) };
        let px = if neo { x + 44. } else { c.cx() };
        ui.c.circle(px, y + 44., 44., th.accent);
        ui.c.text(R::center(px, y + 44., 88., 88.), &ch, F(40., SEMI), Col::WHITE, Al::C);
        let mut next = false;
        for (i, (t, hint)) in [("What should we call you?", "Your name"), ("Name this PC", "My PC")].iter().enumerate() {
            let y = y + 112. + i as f32 * 78.;
            ui.c.text(r(x, y, w, 20.), t, F(13.5, MED), th.text, Al::L);
            let id = hid("sun", i);
            if i == 0 && ui.m.focus == 0 && self.t < 0.4 {
                ui.m.focus = id;
                ui.m.caret = a.chars().count();
                ui.m.sel_all = true
            }
            let mut v = if i == 0 { ui.cx.cfg.user_name.clone() } else { ui.cx.cfg.pc_name.clone() };
            let (ch, en) = ui.field(id, r(x, y + 26., w, 38.), &mut v, hint, F(15., REG), false);
            if ch {
                v = v.chars().take(40).collect();
                if i == 0 { ui.cx.cfg.user_name = v } else { ui.cx.cfg.pc_name = v }
            }
            if en {
                if i == 0 {
                    // stop here, or the next box would see the same Enter
                    self.focus(ui, hid("sun", 1));
                    break;
                }
                next = true
            } else if ui.key(Key::Tab) && ui.m.focus == id {
                self.focus(ui, hid("sun", 1 - i));
                break;
            }
        }
        ui.c.para(r(x, y + 276., w, 18.), &crate::plat::os("Shown on this desktop only. The PC's name on your network stays the same."), F(12., REG), th.text2, 17., 2, Al::L);
        next
    }
    fn focus(&self, ui: &mut Ui, id: u64) {
        ui.m.focus = id;
        ui.m.caret = 99;
        ui.m.sel_all = true;
        ui.m.animating = true
    }
    fn option_page(&mut self, ui: &mut Ui, c: R) {
        let th = ui.cx.th.clone();
        let mut g = ui.cx.cfg.clone();
        let w = c.w.min(600.);
        let x = c.cx() - w / 2.;
        let mac = crate::plat::mac();
        let mut rows: Vec<(&str, &str, &str, bool)> = vec![
            ("app-window", "Restyle window title bars", "Standard Windows apps match your chosen style", g.mac_titlebars),
            ("menu", "Restyle right-click and drop-down menus", "Replaces classic Windows menus with matching ones", g.skin_menus),
            ("monitor", "Use SimpleOS's desktop", "Icons and desktop menu are drawn by the shell", g.own_desktop),
            ("activity", "Use System Monitor instead of Task Manager", "Opens with Ctrl+Shift+Esc", g.sysmon_hotkey),
            ("keyboard", "Shell keyboard shortcuts", "Windows key, Win+Space and Alt+Tab", g.mac_shortcuts),
            ("power", "Open when I sign in", "Starts for your account only", g.launch_at_login),
        ];
        if !mac {
            rows.push(("lock", "Its own startup and lock screen", "Covers Windows' from sign-in on, with your picture before that. Windows asks once", self.screens))
        }
        let n = rows.len() as f32;
        if mac {
            rows[0] = ("menu", "Show the front app's menus", "Needs Accessibility permission, which macOS will ask about", g.mac_app_menus);
            rows[1] = ("dock", "Hide the Mac's own Dock", "It comes back when SimpleOS quits", g.mac_hide_dock);
            rows[3] = ("app-window", "Keep windows clear of the shell", "Filled windows stop above the Dock or taskbar", g.mac_keep_clear);
            rows[4].2 = "Option+Space opens search";
        }
        let rh = ((c.h - 6.) / n).min(60.);
        let k = th.ctl_r.min(14.);
        let box_ = r(x, c.y, w, rh * n);
        ui.c.rr(box_, k, if th.group.3 == 255 { th.group } else { th.text.a(0.045) });
        ui.c.stroke(box_, k, 1., th.text.a(0.12));
        let mut v = [false; 7];
        for (i, (s, t, d, on)) in rows.iter().enumerate() {
            let b = r(x + 16., c.y + i as f32 * rh, w - 32., rh);
            if i > 0 {
                ui.c.rect(r(b.x, b.y, b.w, 0.8), th.text.a(0.10))
            }
            ui.c.sym_w(s, b.x + 12., b.cy(), 21., th.accent, 1.8);
            ui.c.text(r(b.x + 38., b.cy() - 18., b.w - 100., 19.), t, F(14., MED), th.text, Al::L);
            ui.c.text(r(b.x + 38., b.cy() + 1., b.w - 100., 17.), d, F(12., REG), th.text2, Al::L);
            v[i] = ui.toggle(hid(t, 701), b.right(), b.cy(), *on) != *on;
        }
        if mac {
            [g.mac_app_menus, g.mac_hide_dock, g.own_desktop, g.mac_keep_clear, g.mac_shortcuts, g.launch_at_login, _] = v;
        } else {
            [g.mac_titlebars, g.skin_menus, g.own_desktop, g.sysmon_hotkey, g.mac_shortcuts, g.launch_at_login, self.screens] = v;
        }
        ui.cx.cfg = g;
    }
}
impl Setup {
    /// What we'd change in Windows, spelled out before anything happens.
    fn tune_page(&mut self, ui: &mut Ui, c: R) {
        let th = ui.cx.th.clone();
        let w = c.w.min(620.);
        let x = c.cx() - w / 2.;
        let k = th.ctl_r.min(14.);
        let p = ui.cx.sys.perf.clone();
        let adv = crate::perf::advice(&p.on);
        let list: Vec<&crate::perf::Tweak> = if p.read { adv.iter().filter_map(|a| crate::perf::get(a.0)).collect() } else { crate::perf::ALL.iter().filter(|t| t.want.is_some()).collect() };
        let head = r(x, c.y, w, 58.);
        let fill = if th.group.3 == 255 { th.group } else { th.text.a(0.045) };
        ui.c.rr(head, k, fill);
        ui.c.stroke(head, k, 1., th.text.a(0.12));
        ui.c.sym_w("gauge", head.x + 28., head.cy(), 22., th.accent, 1.8);
        ui.c.text(r(head.x + 54., head.cy() - 18., w - 130., 19.), "Use the suggested settings", F(14., MED), th.text, Al::L);
        let t = if self.tune && list.iter().any(|t| t.admin) { "Windows will ask for your approval once" } else if self.tune { "No approval needed" } else { "Nothing in Windows is changed" };
        ui.c.text(r(head.x + 54., head.cy() + 1., w - 130., 17.), t, F(12., REG), th.text2, Al::L);
        self.tune ^= ui.toggle(hid("sutune", 0), head.right() - 16., head.cy(), self.tune);
        let b = r(x, head.bottom() + 12., w, (c.bottom() - head.bottom() - 12.).max(80.));
        let rh = 34.;
        let tot = list.len() as f32 * rh + 14.;
        let v = r(b.x, b.y, b.w, b.h.min(tot));
        ui.c.rr(v, k, fill);
        ui.c.stroke(v, k, 1., th.text.a(0.12));
        if list.is_empty() {
            ui.c.text(v, "Your PC already has everything we'd suggest", F(13.5, REG), th.text2, Al::C);
            return;
        }
        let id = hid("sutl", 0);
        let off = ui.scroll_begin(id, v, tot);
        for (i, t) in list.iter().enumerate() {
            let q = r(v.x + 16., v.y + 7. + i as f32 * rh - off, v.w - 32., rh);
            let on = t.want == Some(true);
            let a = if self.tune { 1. } else { 0.45 };
            ui.c.sym_w(if on { "circle-check" } else { "circle-x" }, q.x + 9., q.cy(), 16., if on { rgb(0x2fa84f) } else { rgb(0xd0603a) }.a(a), 2.);
            let n = format!("{} {}", if on { "Turn on:" } else { "Turn off:" }, t.name);
            let tw = ui.c.text(r(q.x + 28., q.y, q.w - 30., q.h), &n, F(13., MED), th.text.a(a), Al::L);
            let room = q.w - 44. - tw;
            if room > 80. {
                ui.c.text(r(q.x + 40. + tw, q.y, room, q.h), &fit(t.sub, F(12., REG), room, false), F(12., REG), th.text2.a(a), Al::L);
            }
        }
        ui.scroll_end(id, v, tot);
    }
    fn browser_page(&mut self, ui: &mut Ui, c: R) {
        use super::settings::extra::{logo, star, EDITIONS};
        let th = ui.cx.th.clone();
        let g = 20.;
        let w = ((c.w - g) / 2.).min(330.);
        let h = (c.h - 50.).min(290.);
        let x0 = c.cx() - w - g / 2.;
        let k = th.ctl_r.min(18.).max(th.panel_r.min(18.) * 0.6);
        let points: [[&str; 3]; 2] = [["Stops trackers and never reports home", "Light on older PCs", "Firefox extensions"], ["Starts in a moment, very small", "Uses the engine Windows already has", "Chrome extensions from a folder"]];
        for (i, (_, name, _)) in EDITIONS.iter().enumerate() {
            let b = r(x0 + i as f32 * (w + g), c.y + 4., w, h);
            let resp = ui.click(hid(name, 712), b);
            let on = self.pick == i;
            ui.c.rr(b, k, if th.group.3 == 255 { th.group } else { th.text.a(if resp.hover { 0.07 } else { 0.045 }) });
            ui.c.stroke(b, k, if on { 2.5 } else { 1. }, if on { th.accent } else { th.text.a(if resp.hover { 0.3 } else { 0.14 }) });
            logo(ui, r(b.x + 22., b.y + 22., 54., 54.));
            if i == 1 {
                // the second edition's icon is cooler, to tell them apart
                ui.c.rr(r(b.x + 22., b.y + 22., 54., 54.), 12.4, rgb(0x1f8ad0).a(0.28));
            }
            if i == 0 {
                star(ui, b.x + 90., b.y + 34.);
            }
            ui.c.text(r(b.x + 90., b.y + if i == 0 { 46. } else { 38. }, w - 100., 24.), name, F(17., SEMI), th.text, Al::L);
            for (j, p) in points[i].iter().enumerate() {
                let y = b.y + 98. + j as f32 * 30.;
                ui.c.sym_w("check", b.x + 32., y + 11., 15., th.accent, 2.6);
                ui.c.text(r(b.x + 48., y, w - 58., 22.), p, F(13., REG), th.text, Al::L);
            }
            let t = if i == 0 { "About 100 MB to download" } else { "Under 3 MB to download" };
            let t = if i == 0 && ui.cx.sys.wayfarer.bundled { "Already here, nothing to download" } else { t };
            ui.c.text(r(b.x + 24., b.bottom() - 36., w - 40., 20.), t, F(12., REG), th.text2, Al::L);
            let d = (b.right() - 28., b.y + 30.);
            ui.c.ring(d.0, d.1, 9., 1.6, if on { th.accent } else { th.text.a(0.35) });
            if on {
                ui.c.circle(d.0, d.1, 5.2, th.accent)
            }
            if resp.clicked {
                self.pick = i
            }
        }
        if !self.solo {
            let l = R::center(c.cx(), c.y + h + 28., 230., 26.);
            let resp = ui.click(hid("sunob", 0), l);
            let t = if self.pick == 2 { "✓  Keep my browser" } else { "Keep my browser" };
            ui.c.text(l, t, F(13.5, if self.pick == 2 { SEMI } else { REG }), if resp.hover || self.pick == 2 { th.accent } else { th.text2 }, Al::C);
            if resp.clicked {
                self.pick = 2
            }
        } else {
            ui.c.text(R::center(c.cx(), c.y + h + 28., c.w, 22.), "It can bring your bookmarks and history over from Chrome, Edge or Firefox.", F(12.5, REG), th.text2, Al::C);
        }
    }
}
pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub(super) fn bar(ui: &mut Ui, q: R, p: f32, a: Col, b: Col, k: f32) {
    ui.c.rr(q, k, b);
    ui.c.rr(r(q.x, q.y, (q.w * p).max(q.h), q.h), k, a);
}
fn ok_button(ui: &mut Ui, q: R, t: &str, ok: bool) -> bool {
    if ok {
        return ui.button(hid("sunx", 0), q, t, true);
    }
    let th = ui.cx.th.clone();
    ui.c.rr(q, th.ctl_r.min(q.h / 2.), th.ctl);
    ui.c.text(q, t, F(13., REG), th.text3, Al::C);
    false
}
/// The pale button of the newest setup: hardly more than a shadow on white.
fn pale(ui: &mut Ui, q: R, held: bool) {
    let dark = ui.cx.th.dark;
    let k = q.h / 2.;
    ui.c.shadow(q, k, 9., 1.5, Col::BLACK.a(if dark { 0.35 } else { 0.10 }));
    ui.c.rr_grad(q, k, if dark { rgb(0x3a3a3d) } else { rgb(0xffffff) }, if dark { rgb(0x323235) } else { rgb(0xf7f7f8) }, false);
    if held {
        ui.c.rr(q, k, Col::BLACK.a(0.06))
    }
    ui.c.stroke(q, k, 0.6, if dark { Col::WHITE.a(0.16) } else { Col::BLACK.a(0.10) });
}
/// A globe of blue lines, our own drawing.
fn globe(ui: &mut Ui, x: f32, y: f32, k: f32, a: Col, b: Col) {
    let m = a.mix(b, 0.5);
    ui.c.ring(x, y, k, 4., m);
    // a meridian on each side, the equator and two circles beside it
    for s in [-1f32, 1.] {
        let v: Vec<(f32, f32)> = (0..=24).map(|i| { let t = (i as f32 / 24. - 0.5) * std::f32::consts::PI; (x + s * k * 0.46 * t.cos(), y + (k - 1.) * t.sin()) }).collect();
        ui.c.line(&v, 3., m)
    }
    for (d, c) in [(-0.45f32, a), (0.45, b)] {
        let w = (1. - d * d).sqrt() * (k - 1.);
        ui.c.line(&[(x - w, y + d * k), (x + w, y + d * k)], 3., c)
    }
    ui.c.line(&[(x - k + 1., y), (x + k - 1., y)], 3., m)
}
/// A glass-framed dialog in the Windows 7 manner.
fn aero(ui: &mut Ui, q: R, title: &str) {
    let th = ui.cx.th.clone();
    ui.c.shadow(q, 7., 40., 10., Col::BLACK.a(0.55));
    ui.c.rr(q, 7., th.glass_bar.tint.a(1.).mix(Col::WHITE, 0.25).a(0.78));
    ui.c.rr_grad(r(q.x, q.y, q.w, 32.), 7., Col::WHITE.a(0.55), Col::WHITE.a(0.10), false);
    ui.c.stroke(q, 7., 1., Col::BLACK.a(0.6));
    ui.c.stroke(q.inset(1.), 6., 1., Col::WHITE.a(0.6));
    ui.c.text(r(q.x + 44., q.y, q.w - 60., 32.), title, F(12.5, REG), Col::BLACK.a(0.85), Al::L);
    let i = r(q.x + 7., q.y + 32., q.w - 14., q.h - 39.);
    ui.c.rect(i, th.win);
    ui.c.stroke(i.inset(-1.), 0., 1., Col::BLACK.a(0.35));
}
/// Handwritten word revealed left to right as if being written.
fn script(ui: &mut Ui, s: &str, cx: f32, cy: f32, size: f32, t: f32, fade: f32) {
    script_in(ui, s, cx, cy, size, t, fade, [Col::WHITE; 5])
}
#[allow(clippy::too_many_arguments)]
fn script_in(ui: &mut Ui, s: &str, cx: f32, cy: f32, size: f32, t: f32, fade: f32, pal: [Col; 5]) {
    let f = F(size, HAND);
    let w = measure(s, f);
    let (x, y) = (cx - w / 2., cy + size * 0.28);
    let n = 40;
    let pad = size * 0.18;
    let sw = (w + 2. * pad) / n as f32;
    let head = t * (n as f32 + 6.);
    for i in 0..n {
        let a = ((head - i as f32) / 5.).clamp(0., 1.) * fade;
        if a <= 0. {
            continue;
        }
        let u = i as f32 / n as f32 * (pal.len() - 1) as f32;
        let c = pal[u as usize].mix(pal[(u as usize + 1).min(pal.len() - 1)], u.fract());
        let sl = r(x - pad + i as f32 * sw, cy - size * 0.75, sw, size * 1.5);
        ui.c.push(sl, 1.);
        ui.c.text_at(x, y, s, f, c.a(a));
        ui.c.pop();
    }
}
/// A tiny desktop in the given style, drawn from the same settings as the real one.
pub fn mini(ui: &mut Ui, l: Look, dark: bool, b: R) {
    let cfg = Config { look: l, mode: if dark { Mode::Dark } else { Mode::Light }, accent: 0, ..Default::default() };
    let p = wall_thumb(ui.cx, l, dark);
    mini_of(ui, &Theme::new(&cfg), &p, b)
}
pub fn mini_of(ui: &mut Ui, t: &Theme, p: &std::sync::Arc<Pixmap>, b: R) {
    let k = 8.;
    ui.c.push(b, 1.);
    ui.c.cover(p, b, 0.);
    // one unit is a point on a desktop 420 wide, so sizes keep their proportions
    let u = b.w / 420.;
    let ink = |a: f32| t.text.a(a);
    let (fam, own) = (ui.cx.icons.fam, ui.cx.icons.own);
    let set = crate::icons::SET.load(std::sync::atomic::Ordering::Relaxed);
    ui.cx.icons.fam = t.fam;
    ui.cx.icons.own = true;
    crate::icons::SET.store(if t.cin { 1 } else if t.mate { 2 } else { 0 }, std::sync::atomic::Ordering::Relaxed);
    let icon = |ui: &mut Ui, n: &str, x: f32, y: f32, d: f32| ui.cx.icons.app(ui.c, if n == "browser" { "store" } else { n }, n, "", R::center(x, y, d, d), 1., crate::config::IconStyle::Default, t.dark);
    // ---- the window: corners, buttons, side panel
    let win = r(b.x + if t.fam == Fam::Mac { 142. } else { 96. } * u, b.y + (t.bar_h.min(30.) + 18.) * u, 236. * u, 150. * u);
    let wr = t.win_r * u * 0.9;
    ui.c.shadow(win, wr, 26. * u, 9. * u, Col::BLACK.a(0.38));
    ui.c.rr(win, wr, if t.fam == Fam::Mac { t.pane } else { t.win });
    let side = t.glass_side.tint.a(1.).mix(t.accent, if t.liquid { 0.05 } else { 0. });
    let sw = 70. * u;
    match t.sidebar {
        _ if t.fam == Fam::Gnome => ui.c.rr4(r(win.x, win.y, sw, win.h), [wr, 0., 0., wr], t.glass_side.tint),
        crate::theme::Sidebar::Floating => {
            let q = r(win.x + 4. * u, win.y + 4. * u, sw - 4. * u, win.h - 8. * u);
            ui.c.shadow(q, wr - 4. * u, 6. * u, u, Col::BLACK.a(0.20));
            ui.c.rr(q, wr - 4. * u, side)
        }
        _ => {
            ui.c.rr4(r(win.x, win.y, sw, win.h), [wr, 0., 0., wr], side);
            ui.c.rect(r(win.x + sw, win.y, 0.6, win.h), Col::BLACK.a(0.14))
        }
    }
    let hd = 24. * u;
    if t.fam != Fam::Mac && t.fam != Fam::Gnome {
        ui.c.rr4(r(win.x, win.y, win.w, 17. * u), [wr, wr, 0., 0.], if t.fam == Fam::Win7 { t.glass_bar.tint.a(9.).mix(Col::WHITE, 0.35) } else { t.toolbar });
    }
    for i in 0..3 {
        let f = i as f32;
        match t.fam {
            Fam::Mac => {
                let d = t.light_d * 0.62 * u;
                ui.c.circle(win.x + (t.light_x * 0.55 + 3.) * u + f * (t.light_d + t.light_gap) * 0.62 * u, win.y + 13. * u, d / 2., [t.light_1, t.light_2, t.light_3][i])
            }
            Fam::Gnome if i == 0 => {
                ui.c.circle(win.right() - 11. * u, win.y + 11. * u, 5. * u, ink(0.12));
                ui.c.sym_w("x", win.right() - 11. * u, win.y + 11. * u, 7. * u, ink(0.8), 3.)
            }
            Fam::Gnome => {}
            Fam::Win7 => ui.c.rr4(r(win.right() - (21. + f * 13.) * u, win.y, if i == 0 { 17. } else { 12. } * u, 8. * u), [0., 0., 2. * u, 2. * u], if i == 0 { rgb(0xc9453a) } else { rgb(0xc9dcf0) }),
            _ => ui.c.sym_w(["x", "square", "minus"][i], win.right() - (10. + f * 16.) * u, win.y + 8.5 * u, 7. * u, ink(0.75), 2.4),
        }
    }
    for i in 0..5 {
        let y = win.y + (32. + i as f32 * 17. * if t.fam == Fam::Mac { t.side_row / 29. } else { 1. }) * u;
        let q = r(win.x + 9. * u, y - 6.5 * u, sw - 14. * u, 13. * u);
        if i == 1 {
            ui.c.rr(q, (if t.fam == Fam::Mac { t.side_sel_r } else { t.item_r } * 0.55 * u).min(6.5 * u), if t.fam == Fam::Mac { t.accent } else { t.accent.a(0.28) })
        }
        let c = if i == 1 && t.fam == Fam::Mac { Col::WHITE } else { ink(0.55) };
        ui.c.rr(R::center(q.x + 7. * u, y, 7. * u, 7. * u), 2. * u, if i == 1 && t.fam == Fam::Mac { c } else { t.accent.a(0.85) });
        ui.c.rr(r(q.x + 14. * u, y - 1.6 * u, [26., 32., 22., 29., 24.][i] * u, 3.2 * u), 1.6 * u, c.a(0.75));
    }
    // what's in it: a settings box and folders
    let g = r(win.x + sw + 12. * u, win.y + hd + 6. * u, win.w - sw - 22. * u, 34. * u);
    ui.c.rr(g, t.pane_r * 0.7 * u * (t.ctl_r > 0.) as u8 as f32, if t.fam == Fam::Mac { ink(0.045) } else { ink(0.05) });
    for i in 0..2 {
        let y = g.y + (9.5 + i as f32 * 15.) * u;
        ui.c.rr(r(g.x + 8. * u, y - 1.6 * u, [44., 34.][i] * u, 3.2 * u), 1.6 * u, ink(0.6));
        let q = r(g.right() - 23. * u, y - 4.5 * u, 16. * u, 9. * u);
        let kr = if t.fam == Fam::Win7 || t.fam == Fam::Plasma { 1.5 * u } else { 4.5 * u };
        ui.c.rr(q, kr, if i == 0 { t.accent } else { ink(0.2) });
        ui.c.rr(r(if i == 0 { q.right() - 8.4 * u } else { q.x + u }, q.y + u, 7.4 * u, 7. * u), (kr - u).max(0.5), Col::WHITE);
    }
    for i in 0..3 {
        icon(ui, "folder", g.x + (22. + i as f32 * 44.) * u, g.bottom() + 27. * u, 30. * u);
        ui.c.rr(R::center(g.x + (22. + i as f32 * 44.) * u, g.bottom() + 45. * u, 20. * u, 3. * u), 1.5 * u, ink(0.5));
    }
    // ---- an open menu in front: corners, highlight, how much shines through
    let glass = |ui: &mut Ui, q: R, rad: f32, g: Glass| {
        ui.c.shadow(q, rad, 12. * u, 4. * u, Col::BLACK.a(0.28));
        ui.c.rr(q, rad, g.tint.a(1.));
        if g.tint.3 < 250 {
            // the wallpaper, softened, under the tint
            ui.c.push(q, 1.);
            ui.c.cover(p, b, 0.);
            ui.c.pop();
            ui.c.rr(q, rad, g.tint.a(1.12))
        }
        ui.c.stroke(q, rad, 0.6, if t.liquid { Col::WHITE.a(if t.dark { 0.30 } else { 0.75 }) } else { Col::BLACK.a(0.18) })
    };
    let _ = &glass;
    if t.bar_h > 0. {
        let h = t.bar_h * 0.72 * u;
        let c = t.glass_bar.tint;
        ui.c.rect(r(b.x, b.y, b.w, h), if t.liquid { Col::BLACK.a(0.04) } else { c });
        let i = if t.fam == Fam::Gnome || t.liquid || c.luma() * (c.3 as f32 / 255.) < 0.3 { Col::WHITE } else { t.text };
        if t.fam == Fam::Gnome {
            ui.c.rr(R::center(b.cx(), b.y + h / 2., 34. * u, 3.6 * u), 1.8 * u, i.a(0.9));
            ui.c.rr(r(b.x + 8. * u, b.y + h / 2. - 2.5 * u, 18. * u, 5. * u), 2.5 * u, i.a(0.9));
        } else {
            ui.c.circle(b.x + 13. * u, b.y + h / 2., 4. * u, i.a(0.9));
            let mut x = b.x + 25. * u;
            for (n, w) in [24., 14., 15., 18., 14., 24.].iter().enumerate() {
                if n == 1 && !t.mate {
                    ui.c.rr(r(x - 5. * u, b.y + t.bar_hl_in * 0.7 * u, (w + 10.) * u, h - 1.4 * t.bar_hl_in * u), (t.bar_hl_r * u).min(h / 2.), i.a(0.20))
                }
                ui.c.rr(r(x, b.y + h / 2. - 1.8 * u, w * u, 3.6 * u), 1.8 * u, i.a(if n == 0 { 0.95 } else { 0.75 }));
                x += (w + 9.) * u
            }
        }
        for n in 0..3 {
            ui.c.rr(r(b.right() - [40., 52., 64.][n] * u, b.y + h / 2. - 2.4 * u, [32., 7., 7.][n] * u, 4.8 * u), 2.2 * u, i.a(0.8))
        }
        if t.fam == Fam::Mac {
            let m = r(b.x + 50. * u, b.y + h + u, 78. * u, 78. * u);
            glass(ui, m, t.menu_r * 0.7 * u, t.glass_menu);
            for n in 0..5 {
                let y = m.y + (10. + n as f32 * 14.5) * u;
                if n == 1 {
                    ui.c.rr(r(m.x + 3.5 * u, y - 6.4 * u, m.w - 7. * u, 12.8 * u), t.item_r * 0.7 * u, t.accent)
                }
                let c = if n == 1 { Col::WHITE } else { ink(0.75) };
                let x = m.x + if t.menu_icons { 17. } else { 9. } * u;
                if t.menu_icons {
                    ui.c.rr(R::center(m.x + 10.5 * u, y, 5. * u, 5. * u), 1.4 * u, c)
                }
                ui.c.rr(r(x, y - 1.6 * u, [34., 27., 38., 24., 31.][n] * u, 3.2 * u), 1.6 * u, c)
            }
        }
    }
    // ---- Dock or taskbar
    let apps = ["finder", "mail", "photos", "calendar", "maps", "music", "notes", "settings"];
    if !t.fam.panel() {
        let d = 25. * u;
        let (top, bot, sd) = (t.dock_top * 0.42 * u, t.dock_bot * 0.42 * u, t.dock_side * 0.42 * u);
        let step = d * (1. + t.dock_gap);
        let len = step * apps.len() as f32;
        let q = r(b.cx() - len / 2. - sd, b.bottom() - d - top - bot - 4. * u, len + 2. * sd, d + top + bot);
        glass(ui, q, q.h * t.dock_r, t.glass_dock);
        for (i, a) in apps.iter().enumerate() {
            icon(ui, a, q.x + sd + step * (i as f32 + 0.5), q.y + top + d / 2., d)
        }
    } else if t.panel_h > 0. {
        let float = t.fam == Fam::Plasma && !t.cin && !t.mate;
        let h = (t.panel_h - if float { 8. } else { 0. }) * 0.56 * u;
        let q = if float { r(b.x + 6. * u, b.bottom() - h - 6. * u, b.w - 12. * u, h) } else { r(b.x, b.bottom() - h, b.w, h) };
        if float { glass(ui, q, 4. * u, t.glass_dock) } else { ui.c.rect(q, t.glass_dock.tint.a(1.1)) }
        if t.fam == Fam::Win7 {
            ui.c.rect(r(q.x, q.y, q.w, h * 0.45), Col::WHITE.a(0.22));
        }
        let d = h * 0.72;
        let mid = if t.eleven { q.cx() - d * 1.25 * 3.5 } else { q.x + 4. * u };
        if t.fam == Fam::Win7 {
            ui.c.circle(mid + d * 0.6, q.cy(), h * 0.56, rgb(0x1a5a9a));
            ui.c.circle(mid + d * 0.6, q.cy() - u, h * 0.36, rgb(0x7ac0f0));
        } else {
            icon(ui, "apps", mid + d * 0.6, q.cy(), d * 0.95)
        }
        for (i, a) in apps.iter().take(if t.mate { 0 } else { 6 }).enumerate() {
            icon(ui, a, mid + d * 0.6 + (i + 1) as f32 * d * 1.25, q.cy(), d)
        }
        let i = if t.fam == Fam::Win7 || t.glass_dock.tint.luma() < 0.45 { Col::WHITE } else { t.text };
        ui.c.rr(r(q.right() - 38. * u, q.cy() - 2. * u, 30. * u, 4. * u), 2. * u, i.a(0.8));
        ui.c.rr(r(q.right() - 52. * u, q.cy() - 3. * u, 6. * u, 6. * u), 2. * u, i.a(0.8));
    }
    ui.cx.icons.fam = fam;
    ui.cx.icons.own = own;
    crate::icons::SET.store(set, std::sync::atomic::Ordering::Relaxed);
    ui.c.clip_window(b, k);
    ui.c.pop();
}
pub fn theme_grid(ui: &mut Ui, c: R, sel: Option<Look>) -> Option<Look> {
    let th = ui.cx.th.clone();
    let g = 18.;
    let lab = 42.;
    // three rows or four, whichever leaves the larger cards
    let fit = |rows: usize| {
        let n = Look::ALL.len().div_ceil(rows).max(3);
        let k = n as f32;
        (((c.w - (k - 1.) * g) / k).min(((c.h - rows as f32 * lab) / rows as f32 / 0.60).max(96.)).min(240.), n)
    };
    let ((cw, n), four) = (fit(3), fit(4));
    let (cw, n) = if four.0 > cw { four } else { (cw, n) };
    let k = n as f32;
    let ch = cw * 0.60;
    let x0 = c.cx() - (k * cw + (k - 1.) * g) / 2.;
    let mut out = None;
    for (i, l) in Look::ALL.iter().enumerate() {
        let b = r(x0 + (i % n) as f32 * (cw + g), c.y + 5. + (i / n) as f32 * (ch + lab), cw, ch);
        let resp = ui.click(hid(l.name(), 710), r(b.x, b.y, b.w, b.h + 34.));
        let t = ui.anim(hid(l.name(), 711), resp.hover as u8 as f32, 14.);
        let q = b.off(0., -2. * t);
        mini(ui, *l, th.dark, q);
        let on = sel == Some(*l);
        if on {
            ui.c.stroke(q.inset(-4.), 12f32.min(th.ctl_r + 5.), 3., th.accent)
        }
        ui.c.text(r(b.x - 6., b.bottom() + 4., b.w + 12., 17.), l.name(), F(13., if on { BOLD } else { SEMI }), th.text, Al::C);
        ui.c.text(r(b.x - 6., b.bottom() + 20., b.w + 12., 14.), l.blurb(), F(11., REG), th.text2, Al::C);
        if resp.clicked {
            out = Some(*l)
        }
    }
    out
}
