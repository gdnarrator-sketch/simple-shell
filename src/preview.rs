//! Renders shell scenes to PNG without a desktop: `preview <out-dir> [scale]`.
use simple_shell::{mods, theme};
use simple_shell::config::*;
use simple_shell::gfx::*;
use simple_shell::icons::IconStore;
use simple_shell::sys::*;
use simple_shell::theme::Theme;
use simple_shell::ui::*;
use simple_shell::views::*;
use simple_shell::wallpaper;
use std::sync::Arc;

pub fn sample(cfg: Config, w: f32, h: f32, s: f32) -> (Cx, Pixmap) {
    use_fonts(&cfg);
    let th = Theme::new(&cfg);
    let own = std::env::var("SS_BG").ok().and_then(|p| Pixmap::load_png(p).ok()).filter(|p| p.width() == (w * s) as u32 && p.height() == (h * s) as u32);
    let wall = if let Some(p) = own { p } else { match cfg.wallpaper.as_deref().and_then(|k| wallpaper::built_in(k, th.dark)) {
        Some((id, d)) => wallpaper::draw(id, d, (w * s) as u32, (h * s) as u32),
        None => wallpaper::render(cfg.look, th.dark, (w * s) as u32, (h * s) as u32),
    } };
    let bd = Backdrop::new(&Arc::new(wall.clone()), 0., 0., th.blur * s);
    let mut sys = Sys { volume: 0.62, audio: true, brightness: Some(0.8), battery: Some((84, false)), online: true, bluetooth: Some(true), cpu: 0.23, mem: 0.58, notes_ok: true, trash: 3, ..Default::default() };
    sys.wifi = Some(Wifi { on: true, ssid: "Home".into(), bars: 3, nets: vec![Net { ssid: "Home".into(), bars: 3, secure: true, connected: true }, Net { ssid: "Cafe Guest".into(), bars: 2, secure: false, connected: false }] });
    sys.media = Some(Media { title: "Evening Tides".into(), artist: "The Lanterns".into(), playing: true, pos: 83., len: 214., seek: true, ..Default::default() });
    sys.outputs = vec![("a".into(), "Speakers (Realtek Audio)".into(), true), ("b".into(), "Headphones".into(), false)];
    sys.drives = simple_shell::plat::drives();
    sys.host = Host { computer: "Studio PC".into(), user: "Alex".into(), cpu: "AMD Ryzen 7 7800X3D".into(), ram: "32 GB".into(), os: "11 Pro 25H2".into(), screen: "2560 × 1440".into() };
    let apps = ["Mail", "Photos", "Calendar", "Maps", "Terminal", "Notepad", "Calculator", "Camera", "Clock", "Microsoft Store", "Paint", "Weather", "Media Player", "Snipping Tool", "Task Manager", "Movies & TV", "Browser", "Editor", "Sound Recorder", "Control Panel", "Get Help", "Zed", "Krita", "Blender"];
    sys.apps = Arc::new(apps.iter().map(|n| App { key: n.to_string(), name: n.to_string(), path: n.to_string(), exe: String::new() }).collect());
    let win = |id, app: &str, t: &str, min| Win { id, title: t.into(), key: app.into(), exe: app.into(), app: app.into(), min, rect: (0, 0, 800, 600) };
    sys.windows = vec![Win { key: "finder".into(), app: "Finder".into(), ..win(1, "Finder", "Documents", false) }, win(2, "Terminal", "Terminal", false), win(3, "Photos", "Sunset", false), win(4, "Notepad", "Ideas.txt", true)];
    sys.active = 1;
    sys.active_app = "Finder".into();
    sys.notes = vec![Note { id: 1, app: "Mail".into(), title: "Priya Shah".into(), body: "The new mockups are in the shared folder. Let me know what you think before Thursday.".into(), time: "2m ago".into() }, Note { id: 2, app: "Calendar".into(), title: "Design review".into(), body: "Starts in 15 minutes".into(), time: "12m ago".into() }];
    let mut cfg = cfg;
    cfg.dock_pins = sys.apps.iter().take(10).map(|a| a.pin()).collect();
    if std::env::var("SS_CORE").is_ok() {
        (cfg.dock_pins, cfg.came_from) = (vec![], "0.7.0".into());
        cfg.pin_core(Some("C:\\Wayfarer\\Wayfarer.exe"));
        cfg.dock_pins.extend(sys.apps.iter().take(4).map(|a| a.pin()))
    }
    let mut icons = IconStore::new(|| {});
    icons.suit(&th);
    icons.own = true;
    sys.cpu_hist = (0..60).map(|i| 0.22 + 0.16 * (i as f32 * 0.7).sin() + 0.1 * (i as f32 * 0.23).cos()).collect();
    sys.mem_hist = (0..60).map(|i| 0.55 + 0.03 * (i as f32 * 0.2).sin()).collect();
    sys.cores = 16;
    sys.procs = [("Browser", 12.4, 812), ("Editor", 6.1, 430), ("simple-shell", 0.3, 61), ("Music", 2.2, 210), ("System", 0.8, 24), ("Terminal", 0.1, 38), ("Chat", 1.4, 356), ("Search Indexer", 0.0, 92)].iter().enumerate().map(|(i, p)| Proc { pid: 1200 + i as u32 * 316, name: p.0.into(), exe: String::new(), cpu: p.1, mem: p.2 << 20, threads: 8 + i as u32 * 5, mine: true }).collect();
    let pd = std::env::temp_dir().join("ss-preview-plugins");
    let _ = std::fs::create_dir_all(&pd);
    simple_shell::plugins::seed(&pd);
    let mut ph = simple_shell::plugins::Host::new(pd);
    cfg.plugins = vec!["system-pulse".into(), "world-clock".into()];
    ph.facts.lock().unwrap().cpu = 23;
    ph.enable(&cfg.plugins, false);
    sys.plugins = ph.list();
    sys.plug = ph.tick();
    (Cx { cfg, th, sys, cmds: vec![], icons, wall: bd, walls: Default::default(), screen: (w, h), scale: s, picture: None, runner: None, mods: Default::default() }, wall)
}
/// Runs a view for a few frames so easing settles.
pub fn frames(cx: &mut Cx, b: R, screen: Option<(f32, f32)>, i: &mut Input, mut f: impl FnMut(&mut Ui)) -> Pixmap {
    let s = cx.scale;
    let mut c = Canvas::recording((b.w * s) as u32, (b.h * s) as u32, s);
    let mut m = Mem::default();
    let bd = cx.wall.clone();
    match screen {
        Some(p) => c.screen = (p.0 * s, p.1 * s),
        None => c.origin(b.x, b.y),
    }
    for n in 0..60 {
        c.clear();
        cx.icons.pump();
        let mut u = Ui::new(&mut c, i, &mut m, cx, 0.03, bd.clone());
        f(&mut u);
        u.finish();
        c.flush();
        i.end();
        if n < 3 {
            std::thread::sleep(std::time::Duration::from_millis(15))
        }
    }
    c.px
}
fn put(d: &mut Pixmap, p: &Pixmap, x: f32, y: f32) {
    d.draw_pixmap(x.round() as i32, y.round() as i32, p.as_ref(), &Default::default(), Default::default(), None);
}
/// A piece of glass over a checkerboard, as a photo of a real one shows it: `preview optics <out.png> [look] [radius]`.
fn optics(a: &[String]) {
    use tiny_skia::{ColorU8, Pixmap};
    let (w, h) = (900u32, 172u32);
    let mut p = Pixmap::new(w, h).unwrap();
    for (i, q) in p.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (i as i32 % w as i32, i as i32 / w as i32);
        let v = if ((x - 4).div_euclid(6) + (y - 2).div_euclid(6)).rem_euclid(2) == 0 { 235 } else { 20 };
        *q = ColorU8::from_rgba(v, v, v, 255).premultiply();
    }
    let look = a.get(3).and_then(|l| Look::ALL.iter().find(|x| format!("{x:?}").eq_ignore_ascii_case(l))).copied().unwrap_or(Look::GoldenGate);
    let th = Theme::new(&Config { look, mode: Mode::Light, ..Default::default() });
    let bg = std::sync::Arc::new(p);
    let bd = Backdrop::new(&bg, 0., 0., th.blur * 2.);
    let mut c = Canvas::new(w, h, 2.);
    c.image(&bg, r(0., 0., w as f32 / 2., h as f32 / 2.), 1.);
    let rad = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(20.);
    let g = if a.len() > 5 { Glass { tint: Col(151, 151, 151, 64), sat: 1., frost: 0., lens: 1., rim: 1., side: 1., ..th.glass_dock } } else { th.glass_dock };
    c.glass(r(7.2 / 2., 9.6 / 2., 420., 153. / 2.), rad, &bd, g);
    c.px.save_png(&a[2]).unwrap();
}
/// Frame times per view with the pointer moving: `preview bench <width> <height> <scale>` in device pixels.
fn bench(pw: f32, ph: f32, s: f32) {
    let (w, h) = (pw / s, ph / s);
    println!("{pw}x{ph} at {s}");
    {
        for blur in [30., 90.] {
            let k = if pw * ph > 3e6 { 2 } else { 1 };
            let q = Arc::new(Pixmap::new(pw as u32 / k, ph as u32 / k).unwrap());
            let t = std::time::Instant::now();
            let _ = Backdrop::scaled(&q, 0., 0., blur * s, k as f32);
            println!("  backdrop blur {blur}: {:?}", t.elapsed());
        }
        let t = std::time::Instant::now();
        let _ = wallpaper::render(Look::Tahoe, false, pw as u32, ph as u32);
        println!("  wallpaper: {:?}", t.elapsed());
    }
    for look in [Look::Tahoe, Look::Win10] {
        let (mut cx, _) = sample(Config { look, mode: Mode::Light, ..Default::default() }, w, h, s);
        let run = |cx: &mut Cx, name: &str, b: R, win: bool, f: &mut dyn FnMut(&mut Ui)| {
            let (dw, dh) = ((b.w * s).ceil() as u32, (b.h * s).ceil() as u32);
            let mut c = Canvas::recording(dw, dh, s);
            let mut dib = vec![0u32; (dw * dh) as usize];
            let mut m = Mem::default();
            let bd = cx.wall.clone();
            if win { c.screen = (b.x * s, b.y * s) } else { c.origin(b.x, b.y) }
            let mut t = vec![];
            let (mut sw, mut view, mut first) = (0., 0., 0.);
            simple_shell::record::PROF.with(|p| *p.borrow_mut() = Some(Default::default()));
            for n in 0..40 {
                let k = n as f32 / 40.;
                let at = if win { (b.w * k, b.h * (0.3 + 0.4 * k)) } else { (b.x + b.w * k, b.y + b.h * 0.5) };
                let mut i = Input { inside: true, focused: true, mouse: at, ..Default::default() };
                let t0 = std::time::Instant::now();
                c.clear();
                let mut u = Ui::new(&mut c, &i, &mut m, cx, 0.008, bd.clone());
                f(&mut u);
                u.finish();
                i.end();
                let tv = t0.elapsed().as_secs_f32() * 1000.;
                if n > 4 { view += tv / 35. }
                let d = c.flush();
                let t1 = std::time::Instant::now();
                for b in &d { c.bgra_in(&mut dib, b) }
                if n == 0 {
                    first = t0.elapsed().as_secs_f32() * 1000.;
                    if std::env::var_os("SS_FIRST").is_some() {
                        let mut p: Vec<_> = simple_shell::record::PROF.with(|p| p.borrow().clone()).unwrap().into_iter().filter(|p| p.1 > 1.).collect();
                        p.sort_by(|a, b| b.1.total_cmp(&a.1));
                        println!("    first {name}: view {tv:.1} {p:.1?}");
                    }
                }
                if n > 4 {
                    t.push(t0.elapsed().as_secs_f32() * 1000.);
                    sw += t1.elapsed().as_secs_f32() * 1000. / 35.;
                }
                cx.icons.pump();
                cx.cmds.clear();
            }
            let mut pr: Vec<_> = simple_shell::record::PROF.with(|p| p.borrow_mut().take()).unwrap().into_iter().map(|(k, v)| (k, v / 40.)).filter(|p| p.1 > 0.1).collect();
            pr.sort_by(|a, b| b.1.total_cmp(&a.1));
            t.sort_by(|a, b| a.total_cmp(b));
            println!("  {name:<10} {dw:>4}x{dh:<4} median {:>6.2} ms  worst {:>6.2}  (layout {view:.2}, copy {:.2}, first {first:.1}) {pr:.1?}", t[t.len() / 2], t[t.len() - 1], sw);
        };
        println!("{look:?}");
        let full = r(0., 0., w, h);
        let mut v = desktop::Desktop::default();
        run(&mut cx, "desktop", full, false, &mut |u| v.draw(u));
        if cx.th.fam.panel() {
            let mut v = panel::Panel::default();
            let b = panel::Panel::bounds(&cx);
            run(&mut cx, "panel", b, false, &mut |u| v.draw(u));
            let mut v = start::Start::default();
            let b = v.bounds(&cx);
            run(&mut cx, "start", b, false, &mut |u| v.draw(u));
        } else {
            let mut v = menubar::MenuBar::default();
            let b = r(0., 0., w, cx.th.bar_h);
            run(&mut cx, "bar", b, false, &mut |u| v.draw(u, w));
            let mut v = dock::Dock::default();
            let b = dock::Dock::bounds(&cx);
            run(&mut cx, "dock", b, false, &mut |u| v.draw(u));
            let mut v = control::Control::default();
            let b = v.bounds(&cx);
            run(&mut cx, "control", b, false, &mut |u| v.draw(u));
            let mut v = launchpad::Launchpad::default();
            let b = v.bounds(&cx);
            run(&mut cx, "launchpad", b, false, &mut |u| v.draw(u));
        }
        let mut v = notify::Notify::default();
        let b = v.bounds(&cx);
        run(&mut cx, "notify", b, false, &mut |u| v.draw(u));
        let it = menubar::app_menus(&cx)[1].1.clone();
        let mut v = menu::Menu::new("m:1", it, (120. * s, 30. * s, false), &cx);
        let b = v.bounds();
        run(&mut cx, "menu", b, false, &mut |u| v.draw(u));
        let mut v = finder::Finder::new("");
        run(&mut cx, "files", r(100., 90., 1060., 700.), true, &mut |u| { v.draw(u, 1060., 700.); });
        let mut v = settings::Settings::new("Appearance");
        run(&mut cx, "settings", r(100., 60., 888., 768.), true, &mut |u| { v.draw(u, 888., 768.); });
        let mut v = sysmon::Sysmon::default();
        run(&mut cx, "monitor", r(100., 60., 948., 688.), true, &mut |u| { v.draw(u, 948., 688.); });
    }
}
/// The project's own pictures: logo, banners and the sizes an app icon needs.
fn art(out: &str) {
    std::fs::create_dir_all(out).unwrap();
    let (mut cx, _) = sample(Config { look: Look::Tahoe, ..Default::default() }, 1280., 800., 1.);
    let logo = |cx: &mut Cx, c: &mut Canvas, q: R| cx.icons.app(c, "about", "", "", q, 1., IconStyle::Default, false);
    for n in [16, 32, 64, 128, 256, 512, 1024] {
        let mut c = Canvas::new(n, n, 1.);
        // the tile fills 82% of its square; app icons want a little less air
        let k = n as f32;
        c.origin(0., 0.);
        logo(&mut cx, &mut c, r(-0.06 * k, -0.06 * k, 1.12 * k, 1.12 * k));
        c.px.save_png(format!("{out}/logo-{n}.png")).unwrap();
    }
    // Discord crops icons to a circle, so the color runs to the edge
    let mut c = Canvas::new(1024, 1024, 1.);
    c.rr_grad(r(0., 0., 1024., 1024.), 0., rgb(0x6cb8f8), rgb(0x4a5cf0), true);
    c.sym_w("shell", 512., 512., 600., Col::BLACK.a(0.12), 2.6);
    c.sym_w("shell", 512., 500., 600., Col::WHITE, 2.4);
    c.px.save_png(format!("{out}/logo-round.png")).unwrap();
    for (name, w, h) in [("banner", 1600., 560.), ("social", 1280., 640.), ("discord-banner", 1920., 1080.)] {
        let mut c = Canvas::new(w as u32, h as u32, 1.);
        let f = r(0., 0., w, h);
        c.rr_grad(f, 0., rgb(0x101a3a), rgb(0x243a9a), true);
        for i in 0..16 {
            let k = i as f32 / 16.;
            c.circle(w * 0.80, h * 0.55, h * (1.05 - k * 0.9), rgb(0x5aa8ff).a(0.030));
            c.circle(w * 0.98, h * 1.05, h * (0.9 - k * 0.8), rgb(0xff8a5a).a(0.030));
        }
        let u = w / 1600.;
        let i = Input::default();
        let mut m = Mem::default();
        let bd = cx.wall.clone();
        let mut ui = Ui::new(&mut c, &i, &mut m, &mut cx, 0.01, bd);
        let cw = 330. * u;
        for (k, (l, d)) in [(Look::Ventura, false), (Look::Gnome, true), (Look::Win7, false), (Look::Plasma, false), (Look::Win11, false), (Look::GoldenGate, false)].into_iter().enumerate() {
            let (col, row) = ((k % 2) as f32, (k / 2) as f32);
            let q = r(w - (720. - col * 352.) * u + row * 18. * u, (h - 3. * 206. * u) / 2. + row * 212. * u - 10. * u + col * 46. * u, cw, cw * 0.6);
            ui.c.shadow(q, 14. * u, 40. * u, 14. * u, Col::BLACK.a(0.45));
            setup::mini(&mut ui, l, d, q);
            ui.c.stroke(q, 10. * u, 1.5, Col::WHITE.a(0.35));
        }
        ui.finish();
        let x = 84. * u;
        let y = h / 2. - 150. * u;
        logo(&mut cx, &mut c, r(x - 14. * u, y - 14. * u, 150. * u, 150. * u));
        c.text_at(x, y + 214. * u, "Simple Shell", F(78. * u, BOLD), Col::WHITE);
        c.text_at(x + 3. * u, y + 262. * u, "One desktop, any look.", F(30. * u, MED), Col::WHITE.a(0.86));
        c.text_at(x + 3. * u, y + 302. * u, "Windows and macOS, written in Rust", F(21. * u, REG), Col::WHITE.a(0.62));
        c.px.save_png(format!("{out}/{name}.png")).unwrap();
    }
}
fn th_rows(v: &[Item], row: f32) -> f32 {
    v.iter().map(|i| if i.sep { if row < 21. { 12. } else { 11. } } else { row }).sum()
}
/// Moving pictures of the real interface, 1920x1200 at 30 frames a second: `preview film <dir> [name]`. Needs ffmpeg.
fn film(out: &str, only: &str) {
    use std::io::Write;
    std::fs::create_dir_all(out).unwrap();
    let (w, h, s) = (1440., 900., 4. / 3.);
    let clip = |name: &str| {
        let f = format!("{out}/{name}.mp4");
        std::process::Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "1920x1200", "-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "8", "-pix_fmt", "yuv444p", &f])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let glide = |a: (f32, f32), b: (f32, f32), t: f32| {
        let k = t.clamp(0., 1.);
        let k = k * k * (3. - 2. * k);
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    };
    // one frame of one view, over whatever is already in the picture
    fn step(cx: &mut Cx, c: &mut Canvas, m: &mut Mem, i: &Input, f: impl FnOnce(&mut Ui)) {
        cx.icons.pump();
        c.clear();
        let bd = cx.wall.clone();
        let mut u = Ui::new(c, i, m, cx, 1. / 30., bd);
        f(&mut u);
        u.finish();
        c.flush();
    }
    let want = |n: &str| only.is_empty() || only == n;
    let stage = |look: Look, mode: Mode, files: bool| {
        let (mut cx, mut d) = sample(Config { look, mode, ..Default::default() }, w, h, s);
        if files {
            let mut f = finder::Finder::new("");
            let p = frames(&mut cx, r(0., 0., 1060., 640.), Some((238., 70.)), &mut Input { focused: true, ..Default::default() }, |u| { f.draw(u, 1060., 640.); });
            put(&mut d, &p, 238. * s, 70. * s);
        }
        if cx.th.bar_h > 0. {
            let mut mb = menubar::MenuBar::default();
            let b = r(0., 0., w, cx.th.bar_h);
            let p = frames(&mut cx, b, None, &mut Input::default(), |u| mb.draw(u, w));
            put(&mut d, &p, 0., 0.);
        }
        (cx, d)
    };
    if want("setup") {
        let (mut cx, _) = sample(Config { look: Look::GoldenGate, mode: Mode::Light, ..Default::default() }, w, h, s);
        let mut st = setup::Setup::at(0, &mut cx);
        st.film(0);
        let mut c = Canvas::recording(1920, 1200, s);
        c.origin(0., 0.);
        let mut m = Mem::default();
        let mut p = clip("setup");
        for n in 0..165 {
            if n == 72 { st.film(2) }
            let t = n as f32 - 72.;
            let at = glide((1130., 836.), (620., 395.), (t - 8.) / 26.);
            let mut i = Input { inside: n >= 72, focused: true, mouse: at, ..Default::default() };
            i.pressed = n == 114;
            i.down = n == 114 || n == 115;
            i.released = n == 116;
            let was = cx.cfg.look;
            step(&mut cx, &mut c, &mut m, &i, |u| st.draw(u));
            if cx.cfg.look != was {
                cx.th = Theme::new(&cx.cfg);
                { let t = cx.th.clone(); cx.icons.suit(&t) }
                cx.wall = Backdrop::new(&Arc::new(wallpaper::render(cx.cfg.look, cx.th.dark, 1920, 1200)), 0., 0., cx.th.blur * s);
            }
            p.stdin.as_mut().unwrap().write_all(c.px.data()).unwrap();
        }
        drop(p.stdin.take());
        p.wait().unwrap();
    }
    for (name, look, mode) in [("dock", Look::GoldenGate, Mode::Light), ("start", Look::Win11, Mode::Dark), ("neon", Look::Tahoe, Mode::Dark), ("control", Look::Tahoe, Mode::Dark)] {
        if !want(name) { continue }
        let (mut cx, d) = stage(look, mode, name != "start");
        if name == "neon" {
            let dir = std::env::temp_dir().join("ss-preview-mods");
            mods::seed(&dir);
            let run = Arc::new(mods::Runner::spawn(dir, || {}));
            run.enable(&["neon-bar".to_string()], true);
            std::thread::sleep(std::time::Duration::from_millis(300));
            cx.mods = run.state();
            cx.runner = Some(run);
            cx.cfg.mods = vec!["neon-bar".into()];
        }
        let mut p = clip(name);
        let mut dk = dock::Dock::default();
        let mut pn = panel::Panel::default();
        let mut sm = start::Start::default();
        let mut mb = modview::ModBar::default();
        let mut ct = control::Control::default();
        let b = match name { "dock" | "control" => dock::Dock::bounds(&cx), "neon" => modview::ModBar::bounds(&cx), _ => panel::Panel::bounds(&cx) };
        let b2 = if name == "control" { ct.bounds(&cx) } else { sm.bounds(&cx) };
        let mk = |b: R| { let mut c = Canvas::recording((b.w * s) as u32, (b.h * s) as u32, s); c.origin(b.x, b.y); c };
        let (mut c, mut c2) = (mk(b), mk(b2));
        let (mut m, mut m2) = (Mem::default(), Mem::default());
        for n in -40i32..105 {
            let t = n as f32;
            let at = match name {
                "dock" => glide((280., 736.), (1160., 862.), t / 88.),
                "neon" => glide((60., 736.), (900., 874.), t / 88.),
                _ => glide((1000., 600.), (700., 420.), t / 50.),
            };
            let at = if matches!(name, "dock" | "neon") { (at.0, if t < 14. { 736. + 126. * (t / 14.).clamp(0., 1.) } else { 866. }) } else { at };
            let i = Input { inside: n >= 0 && at.1 > 796., focused: true, mouse: at, ..Default::default() };
            step(&mut cx, &mut c, &mut m, &i, |u| match name { "dock" | "control" => dk.draw(u), "neon" => mb.draw(u), _ => pn.draw(u) });
            if name == "neon" { std::thread::sleep(std::time::Duration::from_millis(20)) }
            let mut f = d.clone();
            put(&mut f, &c.px, b.x * s, b.y * s);
            if n >= 12 && matches!(name, "start" | "control") {
                let i = Input { inside: true, focused: true, mouse: at, ..Default::default() };
                step(&mut cx, &mut c2, &mut m2, &i, |u| if name == "start" { sm.draw(u) } else { ct.draw(u) });
                let k = ((t - 11.) / 9.).min(1.);
                let e = 1. - (1. - k).powi(3);
                let y = b2.y * s + (1. - e) * if name == "start" { 70. } else { -30. };
                let pt = tiny_skia::PixmapPaint { opacity: e, ..Default::default() };
                f.draw_pixmap((b2.x * s).round() as i32, y.round() as i32, c2.px.as_ref(), &pt, Default::default(), None);
                if name == "start" { put(&mut f, &c.px, b.x * s, b.y * s) }
            }
            if n < 0 { continue }
            p.stdin.as_mut().unwrap().write_all(f.data()).unwrap();
        }
        drop(p.stdin.take());
        p.wait().unwrap();
        println!("{name}");
    }
    if want("orbit") {
        let (mut cx, _) = sample(Config { look: Look::Tahoe, mode: Mode::Dark, ..Default::default() }, w, h, s);
        let dir = std::env::temp_dir().join("ss-preview-mods");
        mods::seed(&dir);
        let run = Arc::new(mods::Runner::spawn(dir, || {}));
        run.enable(&["orbit-lock".to_string()], true);
        std::thread::sleep(std::time::Duration::from_millis(300));
        cx.mods = run.state();
        cx.runner = Some(run);
        let mut b = boot::Boot::at(boot::Phase::Lock);
        let mut c = Canvas::recording(1920, 1200, s);
        c.origin(0., 0.);
        let mut m = Mem::default();
        let mut p = clip("orbit");
        for n in 0..125 {
            step(&mut cx, &mut c, &mut m, &Input::default(), |u| b.draw(u));
            std::thread::sleep(std::time::Duration::from_millis(20));
            if n >= 40 { p.stdin.as_mut().unwrap().write_all(c.px.data()).unwrap() }
        }
        drop(p.stdin.take());
        p.wait().unwrap();
    }
    // resting desktops, one per look
    if want("looks") {
        for look in Look::ALL.iter().copied() {
            for mode in [Mode::Light, Mode::Dark] {
                let (mut cx, mut d) = stage(look, mode, true);
                let (b, p);
                if cx.th.fam.panel() {
                    let mut v = panel::Panel::default();
                    b = panel::Panel::bounds(&cx);
                    p = frames(&mut cx, b, None, &mut Input::default(), |u| v.draw(u));
                } else {
                    let mut v = dock::Dock::default();
                    b = dock::Dock::bounds(&cx);
                    p = frames(&mut cx, b, None, &mut Input::default(), |u| v.draw(u));
                }
                put(&mut d, &p, b.x * s, b.y * s);
                d.save_png(format!("{out}/{:?}-{:?}.png", look, mode).to_lowercase()).unwrap();
            }
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if let Some(c) = simple_shell::sse::chore(&a) {
        std::process::exit(c)
    }
    if a.get(1).map_or(false, |x| x == "live") {
        let g = |i: usize, d: f32| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
        return simple_shell::live::still(g(3, 0.) as usize, g(4, 21.), g(5, 1600.) as u32, g(6, 900.) as u32).save_png(&a[2]).unwrap();
    }
    if a.get(1).map_or(false, |x| x == "optics") {
        return optics(&a);
    }
    if a.get(1).map_or(false, |x| x == "bench") {
        let g = |i: usize, d: f32| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
        return bench(g(2, 2560.), g(3, 1440.), g(4, 1.));
    }
    if a.get(1).map_or(false, |x| x == "art") {
        return art(a.get(2).map_or("art", |s| s));
    }
    if a.get(1).map_or(false, |x| x == "film") {
        return film(a.get(2).map_or("film", |s| s), a.get(3).map_or("", |s| s));
    }
    let out = a.get(1).cloned().unwrap_or("preview".into());
    let s: f32 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1.);
    let only = a.get(3).cloned().unwrap_or_default();
    std::fs::create_dir_all(&out).unwrap();
    let (w, h) = (1440., 900.);
    for look in Look::ALL.iter().copied() {
        for mode in [Mode::Light, Mode::Dark] {
            for scene in ["finder", "panels", "settings", "apps", "misc", "monitor", "plugins", "setup1", "setup2", "setup3", "setup4", "setup5", "setup6", "setup7", "setup0", "icons", "boot0", "boot1", "boot2", "boot3", "boot5", "docs", "custom", "mods", "neon", "orbit", "ask", "perf", "wayf", "live", "hud", "quit", "boot4", "setup8", "setup9", "setup11", "setup12", "setup13", "solo", "guard", "guard2", "warn", "term", "maps", "maps2", "maps3", "page", "news", "diag", "diag2", "convert", "maker", "island", "notch", "space", "clean", "big", "msg", "calc", "calc2", "stranger", "install", "cc", "desk", "store", "clips", "folder", "stage", "zones", "shot", "markup"] {
                if (matches!(scene, "perf" | "wayf" | "live" | "hud" | "quit" | "solo" | "guard" | "guard2" | "warn" | "term" | "maps" | "maps2" | "maps3" | "page" | "news" | "diag" | "diag2" | "convert" | "maker" | "island" | "notch" | "space" | "clean" | "big" | "msg" | "calc" | "calc2" | "stranger" | "install" | "cc" | "desk" | "store" | "clips" | "folder" | "stage" | "zones" | "shot" | "markup") || scene.starts_with("setup") || scene.starts_with("boot") || scene == "icons") && only.is_empty() {
                    continue;
                }
                let name = format!("{:?}-{:?}-{scene}", look, mode).to_lowercase();
                if !name.contains(&only) {
                    continue;
                }
                let mut cfg = Config { look, mode, ..Default::default() };
                if matches!(scene, "island" | "notch") { cfg.finder_bar = Some(true) }
                // a theme file to wear
                if let Some(t) = std::env::var("SS_THEME").ok().and_then(|n| simple_shell::custom::load(&n)) {
                    std::sync::Arc::new(t).enter(&mut cfg, "");
                }
                if std::env::var("SS_FLAT").is_ok() { cfg.liquid_glass = false }
                if std::env::var("SS_TOP").is_ok() { cfg.panel_pos = simple_shell::config::PanelPos::Top }
                cfg.finder_view = if scene == "misc" { 1 } else { 0 };
                let (mut cx, mut d) = sample(cfg, w, h, s);
                if matches!(scene, "page" | "setup11") {
                    simple_shell::sender::pretend(letters(&std::env::var("SS_SD").unwrap_or("join".into())));
                }
                if matches!(scene, "mods" | "neon" | "orbit") {
                    let dir = std::env::temp_dir().join("ss-preview-mods");
                    mods::seed(&dir);
                    let run = std::sync::Arc::new(mods::Runner::spawn(dir, || {}));
                    run.enable(&[if scene == "orbit" { "orbit-lock" } else { "neon-bar" }.to_string()], mode == Mode::Dark);
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    cx.mods = run.state();
                    cx.runner = Some(run);
                    if scene != "orbit" { cx.cfg.mods = vec!["neon-bar".into()] }
                }
                if scene == "orbit" {
                    let mut b = boot::Boot::at(boot::Phase::Lock);
                    for _ in 0..4 {
                        frames(&mut cx, r(0., 0., w, h), None, &mut Input::default(), |u| { b.t = 1.; b.draw(u) });
                        std::thread::sleep(std::time::Duration::from_millis(150));
                    }
                    let p = frames(&mut cx, r(0., 0., w, h), None, &mut Input::default(), |u| { b.t = 1.; b.draw(u) });
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                cx.sys.perf = Perf { read: true, on: simple_shell::perf::ALL.iter().map(|t| (t.id, t.id == "p2p" || t.id == "tips" || t.id == "gamemode" || t.id == "mouse")).collect(), ram_gb: 16., gpu: "NVIDIA GeForce RTX 4060".into(), gpu_mb: 8192, ..Default::default() };
                cx.sys.wayfarer = Wayfarer { bundled: true, path: (scene == "wayf").then(|| "C:\\Users\\Alex\\AppData\\Local\\Programs\\Wayfarer\\Wayfarer.exe".into()), edition: "firefox".into(), ..Default::default() };
                if scene == "maker" {
                    let (dw, dh) = settings::maker::Maker::SIZE;
                    let mut v = settings::maker::Maker::new("", &cx.cfg);
                    if let Ok(p) = std::env::var("SS_PAGE") { v.go(&p) }
                    let p = frames(&mut cx, r(0., 0., dw + 128., dh + 128.), Some((60., 40.)), &mut Input { focused: true, ..Default::default() }, |u| { v.draw(u, dw + 128., dh + 128.); });
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if matches!(scene, "perf" | "wayf" | "live") {
                    let (dw, dh) = settings::Settings::size(&cx.th);
                    let mut v = settings::Settings::new(match scene { "perf" => "Performance", "wayf" => "Wayfarer", _ => "Wallpaper" });
                    if let Ok(p) = std::env::var("SS_PAGE") { v.show(&p) }
                    if let Some(s) = std::env::var_os("SS_SEALED") {
                        *simple_shell::sealed::TRY.lock().unwrap() = Some(s).filter(|p| p.len() > 1).map(Into::into);
                        assert!(simple_shell::sealed::wait(1));
                        let mut v = simple_shell::sealed::Sealed::open(1, None, &std::env::var("SS_PAGE").unwrap_or("Wallpaper".into())).unwrap();
                        let p = frames(&mut cx, r(0., 0., dw + 92., dh + 92.), Some((60., 40.)), &mut Input { focused: true, ..Default::default() }, |u| { let t = std::time::Instant::now(); v.draw(u, dw + 92., dh + 92.).unwrap(); eprint!("{:.1} ", t.elapsed().as_secs_f32() * 1000.) });
                        p.save_png(format!("{out}/{name}.png")).unwrap();
                        eprintln!();
                        continue;
                    }
                    let p = frames(&mut cx, r(0., 0., dw + 92., dh + 92.), Some((60., 40.)), &mut Input { focused: true, ..Default::default() }, |u| { v.draw(u, dw + 92., dh + 92.); });
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if scene == "hud" || scene == "quit" {
                    let popup = menubar::quit_question();
                    let p = if scene == "hud" {
                        let mut v = hud::Hud::default();
                        let b = v.bounds(&cx);
                        frames(&mut cx, b, None, &mut Input::default(), |u| { v.t = 0.5; v.draw(u) })
                    } else {
                        let Popup::Alert(title, body, ok, cmd) = popup else { continue };
                        let mut v = window::Alert { title, body, ok, cmd: *cmd, also: None };
                        let b = v.bounds(&cx);
                        frames(&mut cx, b, None, &mut Input { focused: true, ..Default::default() }, |u| v.draw(u))
                    };
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if scene == "solo" {
                    let mut st = setup::Setup::browser(&mut cx);
                    let p = frames(&mut cx, r(0., 0., w, h), None, &mut Input { focused: true, ..Default::default() }, |u| { st.draw(u) });
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if let Some(n) = scene.strip_prefix("setup") {
                    let mut i = Input { focused: true, ..Default::default() };
                    let mut st = setup::Setup::at(n.parse().unwrap(), &mut cx);
                    let p = frames(&mut cx, r(0., 0., w, h), None, &mut i, |u| st.draw(u));
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if let Some(n) = scene.strip_prefix("boot") {
                    cx.sys.update = Update { pct: 0.46, msg: "Installing 2 of 4".into(), windows_busy: true, ..Default::default() };
                    let mut i = Input::default();
                    let mut b = boot::Boot::at([boot::Phase::Boot, boot::Phase::Lock, boot::Phase::Welcome, boot::Phase::Update, boot::Phase::Quit][n.parse::<usize>().unwrap()]);
                    let p = frames(&mut cx, r(0., 0., w, h), None, &mut i, |u| {
                        b.t = b.t.min(1.3);
                        b.draw(u)
                    });
                    p.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if scene == "icons" {
                    let mut c = Canvas::new(1400, 640, 1.);
                    c.image(&d, r(0., 0., 1440., 900.), 1.);
                    let v = ["finder", "apps", "settings", "sysmon", "trash-full", "about", "Calculator", "Notepad", "Terminal", "Photos", "Camera", "Clock", "Calendar", "Mail", "Maps", "Weather", "Media Player", "Movies & TV", "Microsoft Store", "Paint", "Snipping Tool", "Voice Recorder", "Get Help", "folder"];
                    for (i, k) in v.iter().enumerate() {
                        let q = r(20. + (i % 8) as f32 * 172., 20. + (i / 8) as f32 * 205., 160., 160.);
                        cx.icons.app(&mut c, k, k, "", q, 1., cx.cfg.icon_style, cx.th.dark);
                    }
                    c.px.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                let mut idle = Input::default();
                let win = |cx: &mut Cx, d: &mut Pixmap, x: f32, y: f32, ww: f32, hh: f32, f: &mut dyn FnMut(&mut Ui)| {
                    let mut i = Input { focused: true, ..Default::default() };
                    let p = frames(cx, r(0., 0., ww, hh), Some((x, y)), &mut i, |u| f(u));
                    put(d, &p, x * cx.scale, y * cx.scale)
                };
                match scene {
                    "finder" | "misc" => {
                        let mut f = finder::Finder::new("");
                        win(&mut cx, &mut d, 180., 90., 1060., 640., &mut |u| {
                            f.draw(u, 1060., 640.);
                        });
                    }
                    "convert" => {
                        let mut f = finder::Finder::new("");
                        win(&mut cx, &mut d, 180., 90., 1060., 640., &mut |u| { f.draw(u, 1060., 640.); });
                        let it = f.film("Coast.jpg", &cx);
                        win(&mut cx, &mut d, 180., 90., 1060., 640., &mut |u| { f.draw(u, 1060., 640.); });
                        let n = it.iter().position(|i| i.label.starts_with("Convert")).unwrap_or(0);
                        let mut m = menu::Menu::new("ctx", it.clone(), (640. * s, 330. * s, false), &cx);
                        let q = m.bounds();
                        // rest on the entry so that its choices open
                        let y = q.y + 24. + cx.th.menu_row * 0.9 + th_rows(&it[..n], cx.th.menu_row) + cx.th.menu_row / 2.;
                        let mut i = Input { inside: true, mouse: (q.x + 60., y), ..Default::default() };
                        frames(&mut cx, q, None, &mut i, |u| m.draw(u));
                        let b = m.bounds();
                        let p = frames(&mut cx, b, None, &mut i, |u| m.draw(u));
                        put(&mut d, &p, (b.x * s).round(), (b.y * s).round());
                    }
                    "monitor" => {
                        let mut f = sysmon::Sysmon::default();
                        win(&mut cx, &mut d, 200., 90., 948., 688., &mut |u| {
                            f.draw(u, 948., 688.);
                        });
                    }
                    "plugins" => {
                        let v = if cx.th.fam == Fam::Mac { [(-10., 30., "Themes"), (620., 30., "Plugins")] } else { [(-40., -40., ""), (380., 110., "Desktop & Dock")] };
                        for (x, y, p) in v {
                            let mut st = settings::Settings::new(p);
                            let (w, h) = settings::Settings::size(&cx.th);
                            let (w, h) = (w + 128., h + 128.);
                            win(&mut cx, &mut d, x, y, w, h, &mut |u| {
                                st.draw(u, w, h);
                            });
                        }
                    }
                    "space" | "clean" | "big" => {
                        let p = std::env::var("SS_MAP").unwrap_or("/usr".into());
                        let mut v = space::Space::new(if scene == "clean" { "clean" } else { &p });
                        if scene == "clean" {
                            let r = simple_shell::clean::round();
                            v.pretend();
                            *r.sizes.lock().unwrap() = [("temp", 1_842_000_000), ("updates", 6_310_000_000), ("own", 41_000_000), ("browsers", 2_260_000_000), ("apps", 734_000_000), ("crash", 96_000_000), ("shaders", 1_120_000_000), ("thumbs", 58_000_000), ("oldwin", 0)].map(|(k, n)| (k, (n, 1))).into_iter().collect();
                        } else {
                            v.settle();
                            if scene == "big" { v.go(1) }
                        }
                        let (sw, sh) = space::Space::SIZE;
                        win(&mut cx, &mut d, 130., 20., sw + 128., sh + 128., &mut |u| { v.draw(u, sw + 128., sh + 128.); });
                    }
                    "msg" => {
                        let what = std::env::var("SS_SD").unwrap_or("chat".into());
                        let e = simple_shell::sender::pretend(letters(&what));
                        let mut v = sender::Sender::new(e.clone(), match what.as_str() { "new" | "settings" | "reports" => &what, "town" => "town:0", "town2" => "town:2", _ => "" });
                        if what == "group" { let id = e.view.lock().unwrap().chats[1].id.clone(); v.go(&id) }
                        if what == "request" { let id = e.view.lock().unwrap().chats[2].id.clone(); v.go(&id) }
                        if what == "covered" { let id = e.view.lock().unwrap().chats[3].id.clone(); v.go(&id) }
                        { let g = e.view.lock().unwrap(); v.show(&what, &g) }
                        let (sw, sh) = sender::Sender::SIZE;
                        if what == "wall" { v.party(r(450., 120., 700., 500.)) }
                        let sealed = std::env::var_os("SS_SEALED");
                        *simple_shell::sealed::TRY.lock().unwrap() = sealed.clone().filter(|p| p.len() > 1).map(Into::into);
                        if sealed.is_some() && simple_shell::sealed::wait(0) {
                            let mut v = simple_shell::sealed::Sealed::open(0, Some(e.clone()), match what.as_str() { "town" => "town:0", "town2" => "town:2", x => x }).unwrap();
                            for _ in 0..2 { win(&mut cx, &mut d, 150., 20., sw + 128., sh + 128., &mut |u| { let t = std::time::Instant::now(); v.draw(u, sw + 128., sh + 128.).unwrap(); eprint!("{:.1} ", t.elapsed().as_secs_f32() * 1000.) }); }
                            eprintln!()
                        } else {
                        for _ in 0..2 { win(&mut cx, &mut d, 150., 20., sw + 128., sh + 128., &mut |u| { let t = std::time::Instant::now(); v.draw(u, sw + 128., sh + 128.); if std::env::var_os("SS_TIME").is_some() { eprint!("{:.1} ", t.elapsed().as_secs_f32() * 1000.) } }); }
                        }
                    }
                    "store" => {
                        let what = std::env::var("SS_SD").unwrap_or_default();
                        let e = simple_shell::sender::pretend(offers(if what == "guest" { "guest" } else { "" }));
                        let mut v = store::Store::new(e.clone(), &what);
                        { let g = e.view.lock().unwrap(); v.show(&what, &g) }
                        let (sw, sh) = store::Store::SIZE;
                        for _ in 0..2 { win(&mut cx, &mut d, 150., 20., sw + 128., sh + 128., &mut |u| { v.draw(u, sw + 128., sh + 128.); }); }
                    }
                    "term" => {
                        let mut v = terminal::Terminal::new("");
                        for _ in 0..2 {
                            win(&mut cx, &mut d, 200., 60., 988., 668., &mut |u| { v.draw(u, 988., 668.); });
                            std::thread::sleep(std::time::Duration::from_millis(900))
                        }
                    }
                    "maps" | "maps2" | "maps3" => {
                        let t = include_bytes!("../tests/city.mvt");
                        let l: Vec<_> = (0..9).map(|i| ((14, 9578 + i % 3, 5519 + i / 3), &t[..])).collect();
                        let mut v = maps::staged(&l, (9579.55 / 16384., 5520.5 / 16384.), if scene == "maps" { 14.6 } else if scene == "maps2" { 16.2 } else { 13.9 });
                        if scene == "maps2" { v.demo(true) }
                        if scene == "maps3" { v.demo(false) }
                        for _ in 0..2 {
                            win(&mut cx, &mut d, 160., 30., 1148., 788., &mut |u| { v.draw(u, 1148., 788.); });
                            std::thread::sleep(std::time::Duration::from_millis(1500))
                        }
                    }
                    "calc" | "calc2" => {
                        let mut v = sse::Sse::new("calc");
                        while !v.fresh() { std::thread::sleep(std::time::Duration::from_millis(5)) }
                        let (vw, vh) = sse::Sse::size(&cx.th, v.info.size);
                        let (vw, vh) = if scene == "calc2" { (280. + 128., vh + 148.) } else { (vw + 128., vh + 128.) };
                        let mut i = Input { focused: true, text: "12.5*3+0.1/7=".into(), ..Default::default() };
                        for _ in 0..2 {
                            let p = frames(&mut cx, r(0., 0., vw, vh), Some((420., 120.)), &mut i, |u| { v.draw(u, vw, vh); });
                            put(&mut d, &p, 420. * cx.scale, 120. * cx.scale);
                            i = Input { focused: true, inside: true, mouse: (164., 330.), ..Default::default() }
                        }
                    }
                    "docs" => {
                        let mut v = docs::Docs::new("taskbar");
                        win(&mut cx, &mut d, 180., 40., 1088., 788., &mut |u| { v.draw(u, 1088., 788.); });
                    }
                    "custom" | "mods" => {
                        if scene == "custom" { cx.cfg.tweak.colors.insert("accent".into(), [240, 90, 40, 255]); cx.th = theme::Theme::new(&cx.cfg); }
                        let mut st = settings::Settings::new(if scene == "mods" { "Mods" } else { "Customize" });
                        let (w, h) = settings::Settings::size(&cx.th);
                        let (w, h) = (w + 128., h + 128.);
                        win(&mut cx, &mut d, 200., 20., w, h, &mut |u| { st.draw(u, w, h); });
                    }
                    "diag" | "diag2" => {
                        use simple_shell::diag::{self, Stage};
                        diag::begin(&["bars", "room", "game", "taskbar", "keys", "explorer", "tray", "wall", "glass", "save", "crash", "net", "isender", "update"], Stage::Looking);
                        for (i, t) in [("bars", "They are on the screen"), ("room", "Maximized windows leave it free"), ("game", "No app is mistaken for a game"), ("taskbar", "Hidden"), ("keys", "The keyboard is heard"), ("explorer", "Running"), ("tray", "Apps can put them there"), ("wall", "Loaded"), ("glass", "NVIDIA GeForce RTX 4060"), ("save", "A test file could be written and read"), ("crash", "Nothing in the last two days"), ("net", "GitHub answers"), ("update", "Simple Shell 0.7.1")] { diag::ok(i, t) }
                        diag::off("isender", "No account on this computer");
                        if scene == "diag2" {
                            diag::bad("room", "Windows gives their room to other windows, so maximized ones can cover them", true);
                            diag::bad("keys", "Windows has stopped telling us about keys, so the Windows key opens its own Start", true);
                            diag::bad("crash", "It crashed 3 hours ago. Copy the report and send it to us", false)
                        }
                        let mut r = diag::now();
                        r.since = None;
                        diag::pretend(r);
                        let mut v = simple_shell::views::diag::Diag::default();
                        let (w, h) = simple_shell::views::diag::Diag::size(&cx.th, 900.);
                        win(&mut cx, &mut d, 400., 0., w + 128., h + 128., &mut |u| { v.draw(u, w + 128., h + 128.); });
                    }
                    "news" => {
                        let mut v = simple_shell::views::news::News;
                        let (w, h) = simple_shell::views::news::News::size(&cx.th, &cx.cfg.came_from);
                        win(&mut cx, &mut d, 500., 120., w + 128., h + 128., &mut |u| { v.draw(u, w + 128., h + 128.); });
                    }
                    "settings" => {
                        let grid = cx.th.prefs_grid;
                        let mut st = settings::Settings::new(if grid { "" } else { "Appearance" });
                        let (sw, sh) = if grid { settings::Settings::size(&cx.th) } else { (760., 640.) };
                        win(&mut cx, &mut d, if grid { -50. } else { 40. }, 60., sw + 128., sh + 128., &mut |u| {
                            st.draw(u, sw + 128., sh + 128.);
                        });
                        let mut ab = window::About;
                        let (aw, ah) = window::About::size(&cx.th);
                        win(&mut cx, &mut d, if grid { 1500. - aw - 128. } else { 940. }, 150., aw + 128., ah + 128., &mut |u| {
                            ab.draw(u, aw + 128., ah + 128.);
                        });
                    }
                    _ => {}
                }
                let pop = |cx: &mut Cx, d: &mut Pixmap, b: R, i: &mut Input, f: &mut dyn FnMut(&mut Ui)| {
                    let p = frames(cx, b, None, i, |u| f(u));
                    put(d, &p, (b.x * cx.scale).round(), (b.y * cx.scale).round())
                };
                match scene {
                    "island" | "notch" => {
                        let mut c = control::Control::default();
                        c.edit = scene == "island";
                        cx.cfg.controls.extend(["silent".into(), "isender".into(), format!("app:{}", cx.cfg.dock_pins[1].key)]);
                        let b = c.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| c.draw(u));
                    }
                    "page" => {
                        cx.sys.perf.read = true;
                        cx.sys.perf.on = simple_shell::perf::ALL.iter().enumerate().map(|(i, t)| (t.id, i % 3 != 0)).collect();
                        let p = std::env::var("SS_PAGE").unwrap_or("Focus".into());
                        let mut st = settings::Settings::new(p.split('?').next().unwrap());
                        if let Some((_, q)) = p.split_once('?') { st.type_in(q) }
                        let (w, h) = settings::Settings::size(&cx.th);
                        let (w, h) = (w + 128., h + 128. + 200.);
                        win(&mut cx, &mut d, 20., -40., w, h, &mut |u| {
                            st.draw(u, w, h);
                        });
                    }
                    "guard" | "guard2" => {
                        cx.sys.shield = Shield {
                            checked: 1284,
                            antivirus: Some(true),
                            firewall: Some(true),
                            last: "Checked 1,284 files. Nothing harmful found".into(),
                            boxed: vec![Boxed { id: "a".into(), name: "invoice.pdf.exe".into(), why: vec!["Pretends to be a .pdf file, but opening it runs a program".into()], when: "Dec 22, 6:41 PM".into(), size: 482_000, ..Default::default() }],
                            open: vec![Doubt { path: "C:\\Program Files\\Paint Studio\\studio.exe".into(), name: "studio.exe".into(), why: "Was changed after its maker finished and signed it.".into(), changed: true, ..Default::default() }],
                            log: vec![("6:41 PM".into(), "Quarantined “invoice.pdf.exe”".into())],
                            ..Default::default()
                        };
                        if let Ok(w) = std::env::var("SS_UP") {
                            cx.cfg.update_repo = "gdnarrator-sketch/simple-shell".into();
                            cx.sys.update = Update { state: if w == "now" { UpState::Current } else if w == "go" { UpState::Working } else { UpState::Available }, version: w.clone(), size: 25_300_000, pct: 0.62, msg: "Downloading, 15.7 of 25.3 MB".into(), checked: "today at 9:41".into(), notes: "**Apps of a new kind**\n- `.sse` apps run in a sealed box and open at once\n- A calculator, the first of them\n\n**Faster**\n- The Dock draws more than twice as fast\n- Less memory\n- One more".into(), ..Default::default() };
                            if w == "go" { cx.sys.update.version = "0.8.0".into() }
                        }
                        let mut st = settings::Settings::new(if scene == "guard" { "Security" } else { "Software Update" });
                        let (w, h) = settings::Settings::size(&cx.th);
                        let (w, h) = (w + 128., h + 128. + 200.);
                        win(&mut cx, &mut d, 20., -40., w, h, &mut |u| {
                            st.draw(u, w, h);
                        });
                        let mut t = notify::Toast::shield("Something was added to “studio.exe”", "Was changed after its maker finished and signed it. Starts in a part that was added at the end.", Some((("Repair".into(), Cmd::Dismiss), ("Keep".into(), Cmd::Dismiss))));
                        let b = t.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| t.draw(u));
                    }
                    "install" => {
                        for (n, step) in [install::Step::Ask, install::Step::Busy(0.6, "Copying".into())].into_iter().enumerate() {
                            let mut v = install::Install { step, desktop: true, have: None };
                            let (w, h) = (install::SIZE.0 + 128., install::SIZE.1 + 128.);
                            win(&mut cx, &mut d, 100. + n as f32 * 520., 120., w, h, &mut |u| { v.draw(u, w, h); });
                        }
                    }
                    "stranger" => {
                        let mut a = stranger::Asks::new(Stranger { name: "PaintBuddy-Setup.exe".into(), from: "paintbuddy.example".into(), size: 18_400_000, ..Default::default() });
                        let b = a.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| a.draw(u));
                    }
                    "warn" => {
                        let mut a = window::Alert { title: "“invoice.pdf.exe” looks unsafe".into(), body: "Pretends to be a .pdf file, but opening it runs a program. If you don't know where it came from, put it in quarantine. You can bring it back at any time.".into(), ok: "Quarantine".into(), cmd: Cmd::Dismiss, also: Some(("Open Anyway".into(), Cmd::Dismiss)) };
                        let b = a.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| a.draw(u));
                    }
                    "ask" => {
                        let mut t = notify::Toast::update("0.5.2");
                        let b = t.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| t.draw(u));
                    }
                    "desk" => {
                        let l = if cx.th.fam == Fam::Mac { 4 } else { 3 };
                        for k in widgets::KINDS { widgets::toggle(&mut cx.cfg.widgets, k.0, l) }
                        cx.cfg.sticky = "Buy milk. Call Sam about Friday.".into();
                        let mut v = desktop::Desktop::default();
                        pop(&mut cx, &mut d, r(0., 0., w, h), &mut idle, &mut |u| v.draw(u));
                    }
                    "clips" => {
                        use simple_shell::clips as cl;
                        cx.cfg.clips = true;
                        cl::add(cl::Kind::Files(vec!["C:\\Users\\Alex\\Documents\\Budget.xlsx".into(), "C:\\Users\\Alex\\Documents\\Trip.docx".into()]), "Explorer", simple_shell::clock::millis() / 1000 - 9000);
                        cl::add(cl::Kind::Text("#0A84FF".into()), "Photos", simple_shell::clock::millis() / 1000 - 4000);
                        let now = simple_shell::clock::millis() / 1000;
                        if let Some(k) = cl::picture(d.clone()) { cl::add(k, "Edge", now - 700) }
                        cl::add(cl::Kind::Text("https://github.com/gdnarrator-sketch/simple-shell".into()), "Edge", now - 200);
                        cl::add(cl::Kind::Text("Meet at the lake at seven, and bring the blue blanket.".into()), "iSender", now - 10);
                        let mut v = simple_shell::views::clips::Clips::default();
                        let b = v.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u));
                    }
                    "folder" => {
                        let l: Vec<_> = cx.cfg.dock_pins.iter().skip(2).take(5).cloned().collect();
                        for p in &l[1..] { cx.cfg.fold(&p.key, &if cx.cfg.dock_folders.is_empty() { l[0].key.clone() } else { "folder:1".into() }) }
                        let c = cx.cfg.clone();
                        cx.icons.wear(&c);
                        if let Some(p) = cx.cfg.dock_pins.iter_mut().find(|p| p.key == "folder:1") { p.name = "Every Day".into() }
                        let mut k = dock::Dock::default();
                        let b = dock::Dock::bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| k.draw(u));
                        let mut v = folder::Folder::new("folder:1", (w / 2. - 150., h - 86.), &cx);
                        let b = v.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u));
                    }
                    "stage" => {
                        let pic = std::sync::Arc::new(d.clone());
                        let list = cx.sys.windows.iter().take(4).map(|w| stage::Actor { key: w.key.clone(), name: w.app.clone(), exe: w.exe.clone(), pic: Some(std::sync::Arc::new(stage::tilt(&pic, false))) }).collect();
                        let mut v = stage::Stage { list };
                        let b = stage::Stage::bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u));
                    }
                    "zones" => {
                        let list = simple_shell::zones::layout(5).iter().map(|z| simple_shell::zones::place(*z, (0, cx.th.bar_h as i32, w as i32, h as i32 - 80), 8)).map(|q| r(q.0 as f32, q.1 as f32, q.2 as f32, q.3 as f32)).collect();
                        let mut v = simple_shell::views::zones::Zones { list, hot: Some(1) };
                        pop(&mut cx, &mut d, r(0., 0., w, h), &mut idle, &mut |u| v.draw(u));
                    }
                    "shot" => {
                        let what = std::env::var("SS_SD").unwrap_or_default();
                        let mut v = shot::Shot::new(std::sync::Arc::new(d.clone()), shot::Mode::named(&what));
                        v.demo(r(260., 150., 620., 380.));
                        let mut i = Input { inside: true, focused: true, mouse: (700., 300.), ..Default::default() };
                        pop(&mut cx, &mut d, r(0., 0., w, h), &mut i, &mut |u| v.draw(u));
                        let mut t = shot::Thumb::new(&d, "x.png");
                        let b = t.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| t.draw(u));
                        let mut t = shot::Rec { since: std::time::Instant::now() };
                        let b = shot::Rec::bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| t.draw(u));
                    }
                    "markup" => {
                        let mut v = markup::Markup::with(d.clone(), "Screenshot.png");
                        v.demo();
                        let (sw, sh) = markup::Markup::SIZE;
                        for _ in 0..2 { win(&mut cx, &mut d, 100., 10., sw + 128., sh + 128., &mut |u| { v.draw(u, sw + 128., sh + 128.); }); }
                    }
                    "cc" => {
                        if std::env::var_os("SS_APPS").is_some() {
                            cx.sys.voices = [("Spotify", 0.8), ("Edge", 0.35), ("Discord", 1.0)].map(|(n, v)| Voice { key: n.into(), name: n.into(), exe: n.into(), volume: v, muted: n == "Edge" }).into();
                        }
                        let mut c = control::Control::default();
                        c.apps = std::env::var_os("SS_APPS").is_some();
                        let b = c.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| c.draw(u));
                    }
                    "panels" => {
                        let mut c = control::Control::default();
                        let b = c.bounds(&cx).off(-370., 0.);
                        let keep = cx.screen;
                        cx.screen.0 -= 370.;
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| c.draw(u));
                        cx.screen = keep;
                        let mut n = notify::Notify::default();
                        let b = n.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| n.draw(u));
                        if cx.th.fam == Fam::Mac {
                        let it = menubar::app_menus(&cx)[1].1.clone();
                        let mut m = menu::Menu::new("m:1", it, (120. * s, cx.th.bar_h * s, false), &cx);
                        let b = m.bounds();
                        let mut i = Input { inside: true, mouse: (190., 100.), ..Default::default() };
                        pop(&mut cx, &mut d, b, &mut i, &mut |u| m.draw(u));
                        }
                        let mut al = window::Alert { title: "Are you sure you want to restart your computer now?".into(), body: "Windows will ask open apps to close first.".into(), ok: "Restart".into(), cmd: Cmd::Dismiss, also: None };
                        let b = al.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| al.draw(u));
                    }
                    "apps" if cx.th.fam.panel() => {
                        let mut l = start::Start::default();
                        let b = l.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| l.draw(u));
                    }
                    "apps" => {
                        let mut l = launchpad::Launchpad::default();
                        let b = l.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| l.draw(u));
                    }
                    "misc" => {
                        for (x, y, p) in [(-40., 20., "Lock Screen"), (560., 20., "Software Update")] {
                            cx.sys.update = Update { state: UpState::Available, version: "0.4.0".into(), size: 4_700_000, notes: "Faster animations\nNew wallpapers".into(), win: UpState::Current, ..Default::default() };
                            let mut st = settings::Settings::new(p);
                            let (w, h) = settings::Settings::size(&cx.th);
                            let (w, h) = (w + 128., h + 128.);
                            let q = frames(&mut cx, r(0., 0., w, h), Some((x, y)), &mut Input { focused: true, ..Default::default() }, |u| {
                                st.draw(u, w, h);
                            });
                            put(&mut d, &q, x * s, y * s);
                        }
                        let mut sp = spotlight::Spotlight::new(Default::default());
                        sp.q = "ca".into();
                        let b = sp.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| sp.draw(u));
                    }
                    _ => {}
                }
                if matches!(scene, "mods" | "neon") {
                    if cx.th.bar_h > 0. {
                        let mut mb = menubar::MenuBar::default();
                        let b = r(0., 0., w, cx.th.bar_h);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| mb.draw(u, w));
                    }
                    let mut v = modview::ModBar::default();
                    let b = modview::ModBar::bounds(&cx);
                    let mut i = Input { inside: true, mouse: (210., h - 25.), ..Default::default() };
                    for _ in 0..6 {
                        frames(&mut cx, b, None, &mut i, |u| v.draw(u));
                        std::thread::sleep(std::time::Duration::from_millis(80));
                    }
                    pop(&mut cx, &mut d, b, &mut i, &mut |u| v.draw(u));
                    d.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if cx.th.fam.panel() {
                    if cx.th.bar_h > 0. {
                        let mut mb = menubar::MenuBar::default();
                        let b = r(0., 0., w, cx.th.bar_h);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| mb.draw(u, w));
                    }
                    if matches!(scene, "island" | "notch") {
                        islands(&mut cx, &mut d, scene == "notch", &pop)
                    }
                    let mut pn = panel::Panel::default();
                    let b = panel::Panel::bounds(&cx);
                    pop(&mut cx, &mut d, b, &mut idle, &mut |u| pn.draw(u));
                    d.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                let bar = r(0., 0., w, cx.th.bar_h);
                let mut mb = menubar::MenuBar::default();
                if scene == "panels" {
                    mb.open = Some("m:1".into())
                }
                pop(&mut cx, &mut d, bar, &mut idle, &mut |u| mb.draw(u, w));
                if matches!(scene, "island" | "notch") {
                    islands(&mut cx, &mut d, scene == "notch", &pop)
                } else if scene == "panels" {
                    let mut v = island::Island::pose(false);
                    let b = island::Island::bounds(&cx);
                    pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u))
                }
                let mut dk = dock::Dock::default();
                let b = dock::Dock::bounds(&cx);
                let mut i = Input { inside: scene != "apps", mouse: (w * 0.47, h - 30.), ..Default::default() };
                pop(&mut cx, &mut d, b, &mut i, &mut |u| dk.draw(u));
                d.save_png(format!("{out}/{name}.png")).unwrap();
                println!("{name}");
            }
        }
    }
}

/// The island closed and open, side by side.
fn islands(cx: &mut Cx, d: &mut Pixmap, notch: bool, pop: &dyn Fn(&mut Cx, &mut Pixmap, R, &mut Input, &mut dyn FnMut(&mut Ui))) {
    cx.cfg.island_notch = notch;
    for (n, open) in [(-0.5f32, false), (0., true)] {
        let mut v = island::Island::pose(open);
        let keep = cx.screen;
        cx.screen.0 += n * keep.0;
        let b = island::Island::bounds(cx);
        let mut i = Input { inside: open, mouse: (b.x + 340., b.y + 40.), ..Default::default() };
        pop(cx, d, b, &mut i, &mut |u| v.draw(u));
        cx.screen = keep
    }
}

/// Made-up people and what they say, for pictures.
/// Things other people might share, for pictures of the Theme Store.
fn offers(what: &str) -> simple_shell::sender::engine::View {
    use base64::Engine as _;
    use simple_shell::sender::shop::{Offer, Sort};
    let mut v = letters("chat");
    v.town.owner = v.me.key.clone();
    if what == "guest" {
        v.phase = simple_shell::sender::engine::Phase::New
    }
    let j = |p: tiny_skia::Pixmap| base64::engine::general_purpose::STANDARD.encode(simple_shell::pictures::to_jpeg(&p, 60).unwrap());
    let l = [(Sort::Wallpaper, "Quiet Harbor", "Noor", j(wallpaper::draw(wallpaper::LAND[2].0.id, true, 480, 300)), true), (Sort::Live, "Paint Trails", "Jonas", j(simple_shell::live::still(8, 40., 480, 300)), true), (Sort::Live, "Slow Orbit", "Ida", j(simple_shell::live::still(6, 90., 480, 300)), false), (Sort::Wallpaper, "Ridge at Dawn", "Mika", j(wallpaper::draw(wallpaper::LAND[4].0.id, false, 480, 300)), true)];
    for (i, (sort, name, by, pic, ok)) in l.into_iter().enumerate() {
        let sha = format!("{i:064x}").replace('0', "a");
        if ok {
            v.shop.said.entry(sha.clone()).or_default().insert(v.me.key.clone(), (1, true));
        }
        v.shop.all.push(Offer { sort, name: name.into(), by: by.into(), about: "Made on a rainy Sunday. Looks best with a dark theme and the Dock hidden.".into(), sha, size: 6_300_000 + i * 900_000, oled: i > 0, pic, from: format!("{i:064x}"), at: 100 - i as i64 })
    }
    v
}
fn letters(what: &str) -> simple_shell::sender::engine::View {
    use simple_shell::sender::{crypt::{hex, sha}, engine::*, town::{Report, TeamList}};
    let k = |n: &str| hex(&sha(n.as_bytes()));
    let now = chrono::Local::now().timestamp();
    let me = k("me0");
    let mut v = View { phase: Phase::Ready, me: Person { key: me.clone(), name: "Xemp".into(), ..Default::default() }, findable: true, receipts: true, born: Some((2000, 5)), ticks: 5, ..Default::default() };
    if what == "join" || what == "signin" {
        v.phase = Phase::New;
        return v;
    }
    for n in ["Maya", "Jonas", "Ava Lin", "Rico", "Theo"] {
        v.people.insert(k(n), Person { key: k(n), name: n.into(), ..Default::default() });
    }
    let mut id = 0;
    let mut m = |from: &str, ago: i64, t: &str| { id += 1; Msg { id: format!("m{id}"), from: from.into(), at: now - ago * 60, text: t.into(), fate: Fate::Read, ..Default::default() } };
    let maya = k("Maya");
    let mut a = vec![m(&maya, 190, "Did you see the new version?"), m(&me, 188, "Just installed it. The Dynamic Island shows my music now 🎵"), m(&maya, 187, "Wait, on Windows??"), m(&maya, 187, "How"), m(&me, 40, "One desktop, any look 😄 I made my own theme in ten minutes, without writing a single line. Want me to send it to you?"), m(&maya, 38, "Yes please!"), m(&maya, 38, "❤️"), m(&me, 3, "Here you go. Put it into the Theme Maker and change whatever you like."), ];
    a[2].react.insert(me.clone(), "😂".into());
    a[4].react.insert(maya.clone(), "🔥".into());
    a[7].reply = Some(a[5].id.clone());
    let all = |l: &[&str]| { let mut x: Vec<String> = l.iter().map(|n| k(n)).collect(); x.push(k("me0")); chat_id(&x) };
    v.chats.push(Chat { id: all(&["Maya"]), with: vec![maya.clone()], msgs: a, ..Default::default() });
    let (j, l) = (k("Jonas"), k("Ava Lin"));
    v.chats.push(Chat { id: all(&["Jonas", "Ava Lin"]), with: vec![j.clone(), l.clone()], title: "Weekend trip".into(), unread: 2, msgs: vec![m(&j, 95, "Train or car?"), m(&l, 92, "Train! We can play something on the way"), m(&me, 90, "I'm in 🙌"), m(&l, 12, "Leaving at 8:40 then"), m(&j, 11, "Way too early 😴")], pinned: true, ..Default::default() });
    v.chats.push(Chat { id: all(&["Theo"]), with: vec![k("Theo")], request: true, unread: 1, msgs: vec![m(&k("Theo"), 30, "Hey, I saw your theme in #showcase. How did you do the clock?")], ..Default::default() });
    let mut r = vec![m(&k("Rico"), 60, "hey"), m(&me, 58, "hi, do I know you?"), m(&k("Rico"), 57, "(something that isn't okay)")];
    r[1].fate = Fate::Failed;
    v.flags.insert(r[2].id.clone(), false);
    v.chats.push(Chat { id: all(&["Rico"]), with: vec![k("Rico")], msgs: r, ..Default::default() });
    if what == "guest" { v.phase = Phase::New; v.me = Default::default(); v.chats.clear() }
    v.relays = [("wss://isender-relay.example.workers.dev", true), ("wss://relay.damus.io", true), ("wss://nos.lol", true), ("wss://offchain.pub", false)].map(|x| (x.0.to_string(), x.1)).to_vec();
    v.town.owner = me.clone();
    v.town.list = TeamList { admins: vec![maya.clone()], team: vec![j.clone()] };
    v.town.releases(vec![("v0.5.11".into(), "Simple Shell 0.5.11 is here\n\n•  Icons and windows closer to the real ones\n•  Less memory".into(), now - 86400), ("v0.7.0".into(), "Simple Shell 0.7 is here\n\n•  iSender: private messages without anybody's server\n•  Theme Maker: build a theme without writing code\n•  Dynamic Island, own icons, own wallpapers\n•  Disk Map and a cleaner".into(), now - 3000)]);
    v.town.posts[0][1].react = [(j.clone(), "🎉"), (l.clone(), "🎉"), (me.clone(), "🔥")].map(|x| (x.0, x.1.to_string())).into_iter().collect();
    v.town.posts[2] = vec![m(&l, 50, "Morning everybody ☀️"), m(&k("Rico"), 44, "Is there a way to put the taskbar on top?"), m(&maya, 42, "Yes: Settings, Desktop & Dock, Position. It even hides when a window fills the screen."), m(&maya, 41, "And you can drag it to a set place"), m(&k("Rico"), 40, "🔥")];
    v.town.posts[2][2].reply = Some(v.town.posts[2][1].id.clone());
    let mut says = m(&maya, 20, "Version 0.7.1 is out. It keeps spam away from iSender, and puts our apps into your Dock.");
    says.official = true;
    v.town.posts[2].push(says);
    v.official = what == "town2";
    v.town.reports = vec![Report { id: "r1".into(), at: now - 900, who: k("Rico"), name: "Rico#0412".into(), why: "Flagged several times by someone under 18".into(), texts: vec!["(a message that was flagged)".into(), "(another message that was flagged, long enough to need a second line when it is shown in the list of reports for the administrators)".into()], held: true }];
    match what {
        "codes" => v.codes = Some(((0..8).map(|_| simple_shell::sender::crypt::code()).collect(), "/home/a/Downloads/iSender backup codes.txt".into())),
        "wall" => { v.chats[1].wall = "dusk".into(); v.chats[1].pinned = false; v.chats[0].wall = "lilac".into() }
        "wall2" => { v.chats[1].wall = "shell".into() }
        "warn" => (v.warn, v.born) = (Some(k("Rico")), Some((2012, 1))),
        "held" => v.held = vec!["m1".into()],
        "born" => v.born = None,
        "empty" => v.chats.clear(),
        _ => {}
    }
    v
}
