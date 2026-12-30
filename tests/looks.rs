//! Every screen of every look, under a pointer that clicks everywhere.
use simple_shell::config::*;
use simple_shell::gfx::*;
use simple_shell::icons::IconStore;
use simple_shell::sys::*;
use simple_shell::theme::Theme;
use simple_shell::ui::*;
use simple_shell::views::*;

fn cx(look: Look, mode: Mode) -> Cx {
    let cfg = Config { look, mode, ..Default::default() };
    let th = Theme::new(&cfg);
    let mut p = Pixmap::new(64, 40).unwrap();
    p.data_mut().fill(255);
    let sys = Sys {
        audio: true,
        volume: 0.5,
        brightness: Some(0.5),
        battery: Some((50, true)),
        bluetooth: Some(true),
        wifi: Some(Wifi { on: true, ssid: "x".into(), bars: 2, nets: vec![Net { ssid: "x".into(), bars: 2, secure: true, connected: true, ..Default::default() }], ..Default::default() }),
        notes: vec![Note { id: 1, app: "a".into(), title: "t".into(), body: "b".into(), time: "now".into() }],
        notes_ok: true,
        ..Default::default()
    };
    let mut icons = IconStore::new(|| {});
    icons.fam = th.fam;
    Cx { cfg, th, sys, cmds: vec![], icons, wall: Backdrop::scaled(&std::sync::Arc::new(p), 0., 0., 20., 16.), walls: Default::default(), screen: (1024., 640.), scale: 1., picture: None, runner: None, mods: Default::default() }
}
fn poke(cx: &mut Cx, b: R, click: bool, seed: u32, mut f: impl FnMut(&mut Ui)) -> Vec<Cmd> {
    let mut c = Canvas::recording(b.w as u32, b.h as u32, 1.);
    c.origin(b.x, b.y);
    let mut m = Mem::default();
    let bd = cx.wall.clone();
    let mut z = seed | 1;
    let mut out = vec![];
    for n in 0..70 {
        z ^= z << 13;
        z ^= z >> 17;
        z ^= z << 5;
        let at = (b.x + (z % 1000) as f32 / 1000. * b.w, b.y + (z / 1000 % 1000) as f32 / 1000. * b.h);
        for down in [true, false] {
            let i = Input { inside: true, focused: true, mouse: at, pressed: click && down, down: click && down, released: click && !down, wheel: if n % 9 == 0 { -1. } else { 0. }, text: if n % 11 == 0 && down { "a".into() } else { String::new() }, ..Default::default() };
            c.clear();
            let mut u = Ui::new(&mut c, &i, &mut m, cx, 0.02, bd.clone());
            f(&mut u);
            u.finish();
            c.flush();
            out.append(&mut cx.cmds);
        }
    }
    out
}
/// Things a stray click must never do without asking first.
fn harmless(look: Look, what: &str, v: &[Cmd]) {
    for c in v {
        assert!(!matches!(c, Cmd::Restart | Cmd::Shutdown | Cmd::LogOut | Cmd::EmptyTrash | Cmd::WinUpdInstall | Cmd::Kill(..)), "{look:?} {what} sent {c:?}");
    }
}
#[test]
fn settings_survive_anything() {
    for look in Look::ALL.iter().copied() {
        for (i, p) in settings::PANES.iter().enumerate() {
            let mut x = cx(look, if i % 2 == 0 { Mode::Light } else { Mode::Dark });
            let mut s = settings::Settings::new(p.0);
            let (w, h) = settings::Settings::size(&simple_shell::theme::Theme::new(&simple_shell::config::Config { look, ..Default::default() }));
            let b = r(0., 0., w + 128., h + 128.);
            let v = poke(&mut x, b, true, std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(77) + i as u32, |u| {
                s.draw(u, b.w, b.h);
            });
            harmless(look, p.0, &v);
        }
    }
}
#[test]
fn theme_maker_survives_anything() {
    for (i, look) in Look::ALL.iter().copied().enumerate() {
        for (j, p) in ["Start", "Colors", "Glass", "Windows", "Settings", "Dock", "Taskbar", "Top bar", "Menus", "Icons", "Wallpaper", "Behavior", "Save and share"].iter().enumerate() {
            let mut x = cx(look, Mode::Light);
            let mut m = settings::maker::Maker::new("", &x.cfg);
            m.go(p);
            let (w, h) = settings::maker::Maker::SIZE;
            let b = r(0., 0., w + 128., h + 128.);
            let v = poke(&mut x, b, true, (i * 31 + j) as u32, |u| {
                m.draw(u, b.w, b.h);
            });
            harmless(look, p, &v);
            // whatever was clicked together still makes a theme that can be read back
            let t = simple_shell::custom::Custom::parse(&m.t.text()).unwrap();
            assert_eq!(t.look.len(), m.t.look.len(), "{look:?} {p}: a setting was written that can't be read");
        }
    }
}
#[test]
fn flyouts_and_startup_survive_anything() {
    for look in Look::ALL.iter().copied() {
        let mut x = cx(look, Mode::Dark);
        let mut c = control::Control::default();
        let b = c.bounds(&x);
        harmless(look, "tray", &poke(&mut x, b, true, 5, |u| c.draw(u)));
        let mut x = cx(look, Mode::Light);
        // the island, open under the pointer, and Control Center while it is being filled
        for notch in [false, true] {
            x.cfg.island_notch = notch;
            let mut v = island::Island::pose(true);
            let b = island::Island::bounds(&x);
            harmless(look, "island", &poke(&mut x, b, false, 7, |u| v.draw(u)));
        }
        let mut v = control::Control::default();
        v.edit = true;
        let b = v.bounds(&x);
        harmless(look, "controls", &poke(&mut x, b, true, 11, |u| v.draw(u)));
        let mut n = notify::Notify::default();
        let b = n.bounds(&x);
        harmless(look, "clock", &poke(&mut x, b, true, 6, |u| n.draw(u)));
        // Spotlight, empty, with something typed, and in each of its parts
        for part in 0..5 {
            let mut s = spotlight::Spotlight::new(Default::default());
            s.pose(part);
            if part == 0 { s.q = "ca".into() }
            let b = s.bounds(&x);
            harmless(look, "spotlight", &poke(&mut x, b, true, 13 + part as u32, |u| s.draw(u)));
        }
        x.sys.wifi = Some(simple_shell::sys::Wifi { on: true, nets: (0..9).map(|i| simple_shell::sys::Net { ssid: format!("Net {i}"), bars: i % 4, secure: i % 2 == 0, known: i < 3, kind: "WPA2 Personal".into(), ..Default::default() }).collect(), hotspot: Some((false, "PC".into(), 0)), ..Default::default() });
        let mut a = airs::Airs::new(900.).open();
        let b = a.bounds(&x);
        harmless(look, "networks", &poke(&mut x, b, true, 21, |u| a.draw(u)));
        for what in ["", "list", "word:{\"name\":\"a\",\"kind\":\"WPA2 Personal\",\"word\":\"\",\"hidden\":false}", "fail:a\nb"] {
            let mut j = join::Joiner::new(what);
            let b = r(0., 0., join::Joiner::W + 128., 488.);
            harmless(look, "join", &poke(&mut x, b, true, 23, |u| { j.draw(u, b.w, b.h); }));
        }
        for p in [boot::Phase::Boot, boot::Phase::Lock, boot::Phase::Welcome, boot::Phase::Update] {
            let mut x = cx(look, Mode::Light);
            let mut s = boot::Boot::at(p);
            harmless(look, "startup", &poke(&mut x, r(0., 0., 1024., 640.), true, 9, |u| s.draw(u)));
        }
    }
}
#[test]
fn a_lock_page_always_lets_you_out() {
    for look in Look::ALL.iter().copied() {
        let mut x = cx(look, Mode::Light);
        let mut s = boot::Boot::at(boot::Phase::Lock);
        let v = poke(&mut x, r(0., 0., 1024., 640.), true, 3, |u| {
            s.t += 0.1;
            s.draw(u)
        });
        assert_eq!(v.iter().filter(|c| **c == Cmd::BootDone).count(), 1, "{look:?}");
    }
}
#[test]
fn file_managers_draw_at_any_size() {
    for look in Look::ALL.iter().copied() {
        for (w, h) in [(560., 320.), (900., 600.), (1700., 1000.)] {
            let mut x = cx(look, Mode::Light);
            let mut f = finder::Finder::new("");
            let b = r(0., 0., w + 128., h + 128.);
            poke(&mut x, b, false, 21, |u| {
                f.draw(u, b.w, b.h);
            });
        }
    }
}
#[test]
fn mac_words_stay_on_the_mac() {
    for look in Look::ALL.iter().copied().filter(|l| l.fam() != Fam::Mac) {
        let x = cx(look, Mode::Light);
        assert!(!["finder", "settings", "trash", "apps"].iter().any(|k| ["Finder", "Launchpad"].contains(&x.th.app_name(k))), "{look:?}");
    }
}
