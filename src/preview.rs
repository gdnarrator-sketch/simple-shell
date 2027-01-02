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
    sys.wifi = Some(Wifi { on: true, ssid: "Home".into(), bars: 3, nets: vec![Net { ssid: "Home".into(), bars: 3, secure: true, connected: true, ..Default::default() }, Net { ssid: "Cafe Guest".into(), bars: 2, secure: false, connected: false, ..Default::default() }], ..Default::default() });
    sys.media = Some(Media { title: "Evening Tides".into(), artist: "The Lanterns".into(), playing: true, pos: 83., len: 214., seek: true, ..Default::default() });
    sys.outputs = vec![("a".into(), "Speakers (Realtek Audio)".into(), true), ("b".into(), "Headphones".into(), false)];
    {
        use simple_shell::ears::{Gear, Kind, Pair};
        let one = |id: &str, name: &str, kind, on, level| Gear { id: id.into(), name: name.into(), kind, on, level, pair: None };
        let mut b = one("1", "Studio Buds", Kind::Buds, true, Some(80));
        if std::env::var("SS_WHAT").as_deref() == Ok("over") { b = one("1", "Studio Over-Ear", Kind::Over, true, Some(35)) } else { b.pair = Some(Pair { left: Some((90, false)), right: Some((80, false)), case: Some((100, true)), worn: (true, false) }) }
        sys.gear = vec![b, one("2", "Quiet Mouse", Kind::Mouse, true, Some(64)), one("3", "Living Room", Kind::Speaker, false, None)];
        sys.outputs.push(("c".into(), "Headphones (Studio Buds)".into(), false));
        if !matches!(std::env::var("SS_WHAT").as_deref(), Ok("over" | "buds")) && std::env::var("SS_PAGE").as_deref() != Ok("Bluetooth") { sys.gear.clear(); sys.outputs.pop(); }
    }
    sys.drives = simple_shell::plat::drives();
    if std::env::var("SS_PAGE").is_ok_and(|p| p == "Storage") {
        sys.drives = vec![simple_shell::sys::Drive { root: "C:\\".into(), name: "Windows".into(), total: 994_660_000_000, free: 463_660_000_000, ..Default::default() }, simple_shell::sys::Drive { root: "E:\\".into(), name: "Camera Card".into(), total: 128_000_000_000, free: 61_000_000_000, out: true }];
        sys.kinds = [("Applications", 239.09), ("Developer", 1.77), ("Documents", 6.07), ("Games", 0.), ("Mail", 0.0051), ("iSender", 1.16), ("Movies", 0.4), ("Music", 0.0016), ("Photos", 0.2097), ("Trash", 0.9078), ("Windows", 28.2), ("System Data", 253.2)].map(|(n, g)| (n.to_string(), (g * 1e9) as u64)).to_vec();
        sys.weighed = true
    }
    sys.host = Host { computer: "Studio PC".into(), user: "Alex".into(), cpu: "AMD Ryzen 7 7800X3D".into(), ram: "32 GB".into(), os: "11 Pro 25H2".into(), screen: "2560 × 1440".into(), model: "Tower 5000".into(), maker: "Dell Inc.".into() };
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
            let mut v = control::Control::open();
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
/// What people feel: a panel that opens, twice, and a page that scrolls. Milliseconds for every frame.
fn feel(pw: f32, ph: f32, s: f32) {
    let (w, h) = (pw / s, ph / s);
    let (mut cx, _) = sample(Config { look: Look::GoldenGate, mode: Mode::Light, ..Default::default() }, w, h, s);
    if std::env::var_os("SS_WARM").is_some() { let t = std::time::Instant::now(); let mut n = 0; while simple_shell::views::warm(&mut cx, n) { n += 1 } println!("warmed in {n} steps, {:?}", t.elapsed()) }
    let run = |cx: &mut Cx, name: &str, b: R, own: bool, win: bool, wheel: f32, f: &mut dyn FnMut(&mut Ui, f32)| {
        if std::env::var("SS_FEEL").is_ok_and(|k| !name.contains(&k)) { return }
        let (dw, dh) = ((b.w * s).ceil() as u32, (b.h * s).ceil() as u32);
        let mut c = Canvas::recording(dw, dh, s);
        let mut dib = vec![0u32; (dw * dh) as usize];
        let mut m = Mem::default();
        let bd = cx.wall.clone();
        if win { c.screen = (b.x * s, b.y * s) } else { c.origin(b.x, b.y) }
        let mut t = vec![];
        simple_shell::record::PROF.with(|p| *p.borrow_mut() = Some(Default::default()));
        for n in 0..14 {
            let k = if wheel != 0. || win { 1. } else { ((n + 1) as f32 * 0.0167 / 0.14).min(1.) };
            let i = Input { inside: true, focused: true, mouse: if win { (b.w * 0.6, b.h * 0.5) } else { (b.x + b.w * 0.5, b.y + b.h * 0.5) }, wheel: if n % 3 == 0 && n > 0 { wheel } else { 0. }, ..Default::default() };
            let t0 = std::time::Instant::now();
            c.clear();
            let mut u = Ui::new(&mut c, &i, &mut m, cx, 0.0167, bd.clone());
            let k = 1. - (1. - k).powi(2);
            if own { f(&mut u, k) } else { let a = r(b.x, b.y, b.w, b.h); u.melt(k, false, a, &mut |u| f(u, 1.)) }
            u.finish();
            let d = c.flush();
            for b in &d { c.bgra_in(&mut dib, b) }
            t.push(t0.elapsed().as_secs_f32() * 1000.);
            cx.icons.pump();
            cx.cmds.clear();
        }
        let l: Vec<String> = t.iter().map(|t| format!("{t:.0}")).collect();
        let mut pr: Vec<_> = simple_shell::record::PROF.with(|p| p.borrow_mut().take()).unwrap().into_iter().filter(|p| p.1 > 3.).collect();
        pr.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("  {name:<18} {dw:>4}x{dh:<4} {}   {pr:.0?}", l.join(" "));
    };
    println!("{pw}x{ph} at {s}");
    for turn in ["first", "again"] {
        let mut v = control::Control::open(); let b = v.bounds(&cx);
        run(&mut cx, &format!("control {turn}"), b, true, false, 0., &mut |u, k| { (v.k, v.leave) = (k, false); v.draw(u) });
        let it = menubar::app_menus(&cx)[1].1.clone(); let mut v = menu::Menu::new("m:1", it, (120. * s, 30. * s, false), &cx); let b = v.bounds();
        run(&mut cx, &format!("menu {turn}"), b, false, false, 0., &mut |u, _| v.draw(u));
        let mut v = spotlight::Spotlight::new(Default::default()); let b = v.bounds(&cx);
        run(&mut cx, &format!("spotlight {turn}"), b, false, false, 0., &mut |u, _| v.draw(u));
        let mut v = notify::Notify::default(); let b = v.bounds(&cx);
        run(&mut cx, &format!("notify {turn}"), b, false, false, 0., &mut |u, _| v.draw(u));
        let mut v = dock::Dock::default(); let b = dock::Dock::bounds(&cx);
        run(&mut cx, &format!("dock {turn}"), b, true, false, 0., &mut |u, _| v.draw(u));
        let mut v = finder::Finder::new("");
        run(&mut cx, &format!("finder {turn}"), r(100., 90., 1060., 700.), true, true, 0., &mut |u, _| { v.draw(u, 1060., 700.); });
        let mut v = settings::Settings::new("Appearance");
        run(&mut cx, &format!("settings {turn}"), r(100., 60., 888., 768.), true, true, 0., &mut |u, _| { v.draw(u, 888., 768.); });
        run(&mut cx, &format!("  scrolling {turn}"), r(100., 60., 888., 768.), true, true, -1., &mut |u, _| { v.draw(u, 888., 768.); });
        let few = ["store", "notes"]; let all = ["notes", "reminders", "calendar", "contacts", "weather", "music", "photos", "text", "reader", "voice", "camera", "passwords", "games", "tips", "design", "cut", "video", "drop", "shortcuts", "store"];
        for k in if std::env::var_os("SS_ALL").is_some() { &all[..] } else { &few[..] }.iter().copied() {
            let t = std::time::Instant::now(); let Some(mut v) = suite::Suite::new(&mut cx, k, "") else { println!("  no {k}"); continue }; let (x, y) = v.app.size;
            if t.elapsed().as_millis() > 15 { println!("  {k} takes {:?} to begin", t.elapsed()) }
            run(&mut cx, &format!("{k} {turn}"), r(100., 60., x, y), true, true, 0., &mut |u, _| { v.draw(u, x, y); });
            run(&mut cx, "  scrolling", r(100., 60., x, y), true, true, -1., &mut |u, _| { v.draw(u, x, y); });
        }
    }
}
/// Invented networks, so that no real ones end up in a picture
fn networks() -> Wifi {
                        let n = |s: &str, bars, lock: bool, known| Net { ssid: s.into(), bars, secure: lock, connected: s == "Harbor House", known, kind: if lock { "WPA2 Personal".into() } else { "Open".into() } };
                        Wifi { on: true, ssid: "Harbor House".into(), bars: 3, nets: vec![n("Harbor House", 3, true, true), n("Library", 3, true, true), n("Attic", 2, true, false), n("Cafe Luna", 3, false, false), n("Flower Shop", 1, true, false), n("Garden 2.4", 2, true, false), n("Kite", 3, true, false), n("Moon Base", 1, true, false), n("Printer in the Hall", 2, true, false), n("River Hotel", 1, false, false), n("Third Floor", 2, true, false)], known: [("Grandma's House", "WPA2 Personal"), ("Harbor House", "WPA3 Personal"), ("Library", "WPA2 Personal"), ("River Hotel", "Open"), ("Sam's Phone", "WPA3 Personal")].map(|(a, b)| (a.to_string(), b.to_string())).into(), mac: "02:00:5e:10:20:30".into(), hotspot: Some((true, "Studio PC".into(), 1)) }
}
/// `preview sse file.sse out.png look mode x,y x,y+`: the window of an app, after a click at each place. With a + the
/// button stays down at the last one, and with a ! the picture is taken four frames after it.
fn an_app(a: &[String]) {
    let s: f32 = std::env::var("SS_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(2.);
    let mode = if a.get(5).map_or(false, |m| m == "dark") { Mode::Dark } else { Mode::Light };
    let look = a.get(4).and_then(|l| Look::ALL.iter().copied().find(|k| format!("{k:?}").to_lowercase() == *l)).unwrap_or(Look::GoldenGate);
    let (mut cx, mut d) = sample(Config { look, mode, liquid_glass: std::env::var_os("SS_FLAT").is_none(), ..Default::default() }, 1440., 900., s);
    let mut v = sse::Sse::new(&a[2]);
    while !v.fresh() { std::thread::sleep(std::time::Duration::from_millis(5)) }
    let (w, h) = sse::Sse::size(&cx.th, v.info.size);
    let (w, h) = (w + 128., h + 128.);
    let mut c = Canvas::recording((w * s) as u32, (h * s) as u32, s);
    c.screen = (200. * s, 40. * s);
    let (mut m, mut i) = (Mem::default(), Input { focused: true, inside: true, mouse: (-9., -9.), ..Default::default() });
    let mut go = |i: &mut Input, n: usize| for _ in 0..n {
        c.clear(); cx.icons.pump();
        let bd = cx.wall.clone();
        let mut u = Ui::new(&mut c, i, &mut m, &mut cx, 1. / 60., bd);
        v.draw(&mut u, w, h); u.finish(); c.flush(); i.end()
    };
    go(&mut i, 30);
    for p in &a[6.min(a.len())..] {
        let (x, y) = p.trim_end_matches(['+', '!']).split_once(',').unwrap();
        i.mouse = (x.parse().unwrap(), y.parse().unwrap());
        go(&mut i, 12);
        (i.pressed, i.down) = (true, true);
        go(&mut i, 12);
        if p.ends_with('+') { break }
        (i.released, i.down) = (true, false);
        go(&mut i, if p.ends_with('!') { 4 } else { 60 })
    }
    put(&mut d, &c.px, 200. * s, 40. * s);
    d.save_png(&a[3]).unwrap()
}
/// The project's own pictures: logo, banners and the sizes an app icon needs.
/// The switch, the slider and the button of a menu, picture by picture while they are used, at three times their size.
fn controls(out: &str, dark: bool) {
    let s = 6.;
    let (mut cx, _) = sample(Config { look: Look::GoldenGate, mode: if dark { Mode::Dark } else { Mode::Light }, ..Default::default() }, 1440., 900., s);
    let (w, h) = (300., 250.);
    let mut all = Canvas::new((w * s) as u32, (h * s) as u32, s);
    all.rect(r(0., 0., w, h), if dark { rgb(0x2a2a2c) } else { rgb(0xf4f4f4) });
    let bd = cx.wall.clone();
    let mut row = |cx: &mut Cx, y: f32, step: f32, n: usize, from: usize, f: &mut dyn FnMut(&mut Ui, f32, usize), mouse: &dyn Fn(usize) -> (f32, f32, bool, bool, bool)| {
        let mut m = Mem::default();
        let mut k = 0;
        let mut was = (0., 0.);
        for i in 0..n * 2 + from {
            let shown = i >= from && (i - from) % 2 == 0;
            let x = 10. + k as f32 * step;
            let (mx, my, down, pressed, released) = mouse(i);
            // the handle remembers where it was in the picture before, which stood further left
            let put = Input { inside: true, focused: true, mouse: (x + mx, y + my), down, pressed, released, ..Default::default() };
            for v in m.anim.iter_mut().filter(|v| *v.1 > 5. && was.0 > 0.) { *v.1 += x - was.0 }
            was = (x, y);
            let mut none = Canvas::new(1, 1, s);
            let c = if shown { &mut all } else { &mut none };
            let mut u = Ui::new(c, &put, &mut m, cx, 0.0167, bd.clone());
            f(&mut u, x, i);
            u.finish();
            if released { m.active = 0 }
            if shown { k += 1 }
        }
    };
    // a click that is held a little, off to on; then the other way, held long; then drawn across
    let mut on = false;
    row(&mut cx, 14., 48., 6, 0, &mut |u, x, _| if u.toggle(77, x + 36., 14., on) { on = !on }, &|i| (12., 0., (1..8).contains(&i), i == 1, i == 8));
    let mut on = true;
    row(&mut cx, 44., 48., 6, 0, &mut |u, x, _| if u.toggle(78, x + 36., 44., on) { on = !on }, &|i| (24., 0., i >= 1, i == 1, false));
    let mut on = false;
    row(&mut cx, 74., 48., 6, 4, &mut |u, x, _| if u.toggle(79, x + 36., 74., on) { on = !on }, &|i| (10. + (i as f32 - 6.).max(0.) * 3., 0., i >= 1, i == 1, false));
    let mut v = 0.95;
    row(&mut cx, 104., 95., 3, 2, &mut |u, x, _| { u.slider(80, r(x, 94., 80., 20.), &mut v); }, &|i| (30., 0., (1..5).contains(&i), i == 1, i == 5));
    let mut v = 0.4;
    row(&mut cx, 130., 95., 3, 10, &mut |u, x, _| { u.slider(81, r(x, 120., 80., 20.), &mut v); }, &|i| (40., 0., i >= 1, i == 1, false));
    for (k, (mx, down)) in [(-40., false), (60., false), (60., true)].into_iter().enumerate() {
        let i = Input { inside: true, focused: true, mouse: (10. + k as f32 * 95. + mx, 160.), down, pressed: down, ..Default::default() };
        let mut m = Mem::default();
        let mut u = Ui::new(&mut all, &i, &mut m, &mut cx, 0.0167, bd.clone());
        u.picker(5, 95. + k as f32 * 95., 160., "Always", Vec::new);
        u.finish()
    }
    for (k, faint) in [false, true].into_iter().enumerate() {
        let i = Input { focused: !faint, ..Default::default() };
        let mut m = Mem::default();
        let mut u = Ui::new(&mut all, &i, &mut m, &mut cx, 0.0167, bd.clone());
        u.faint = faint;
        let x = 10. + k as f32 * 145.;
        u.check(x, 190., true, false);
        u.check(x + 24., 190., false, false);
        u.toggle(6, x + 84., 190., true);
        u.toggle(7, x + 130., 190., false);
        u.finish()
    }
    all.px.save_png(out).unwrap()
}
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
        c.text_at(x, y + 214. * u, "SimpleOS", F(78. * u, BOLD), Col::WHITE);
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
        let mut ct = control::Control::open();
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
/// Writes down which words had no translation, when it is over.
struct Left;
impl Drop for Left {
    fn drop(&mut self) {
        use std::io::Write;
        if let (Ok(p), Ok(m)) = (std::env::var("SS_MISS"), simple_shell::tongue::MISSED.lock()) {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { for w in m.iter() { let _ = writeln!(f, "{}", w.replace('\n', "\\n")); } }
        }
    }
}
fn main() {
    let _left = Left;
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
    if a.get(1).map_or(false, |x| x == "sse") {
        return an_app(&a);
    }
    // the glass of Simple Design in every material and a few shapes, over the picture given
    if a.get(1).map_or(false, |x| x == "design-glass") {
        use simple_shell::design::*;
        let pic = Pixmap::load_png(&a[3]).unwrap();
        let (mut d, k) = (Doc::new(), 2.);
        let n = d.picture(pic);
        d.pages[0].nodes.push(Node { id: 1000, w: 1400., h: 875., fills: vec![Paint { fill: Fill::Image(n, 0), ..Default::default() }], ..Default::default() });
        let words = Words { text: "Liquid Glass".into(), size: 84., weight: 800, ..Default::default() };
        for (i, kind) in [1u8, 2, 3, 4, 5, 6].into_iter().enumerate() {
            let (x, y) = (40. + (i % 3) as f32 * 455., 40. + (i / 3) as f32 * 330.);
            let fx = || vec![Fx { on: true, e: Effect::Glass(Glass::real(kind)) }];
            let mut put = |x: f32, y: f32, w: f32, h: f32, round: f32, kind: Kind| { let id = d.id(); d.pages[0].nodes.push(Node { id, x, y, w, h, round: [round; 4], kind, fx: fx(), ..Default::default() }) };
            put(x, y, 230., 130., 30., Kind::Rect);
            put(x + 250., y, 130., 130., 0., Kind::Oval);
            put(x, y + 150., 200., 44., 22., Kind::Rect);
            put(x + 250., y + 145., 130., 130., 0., Kind::Star(5, 0.5));
            put(x, y + 215., 200., 60., 16., Kind::Rect);
        }
        let id = d.id();
        let (w, h) = size_of(&words, f32::MAX);
        d.pages[0].nodes.push(Node { id, x: 60., y: 700., w, h, kind: Kind::Text(words), fx: vec![Fx { on: true, e: Effect::Glass(Glass::real(3)) }], ..Default::default() });
        let t = std::time::Instant::now();
        let p = draw(&d, 0, tiny_skia::Transform::from_scale(k, k), 2800, 1750, true).unwrap();
        println!("{:?}", t.elapsed());
        return p.save_png(&a[2]).unwrap()
    }
    if a.get(1).map_or(false, |x| x == "bench") {
        let g = |i: usize, d: f32| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
        return bench(g(2, 2560.), g(3, 1440.), g(4, 1.));
    }
    if a.get(1).map_or(false, |x| x == "feel") {
        let g = |i: usize, d: f32| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
        return feel(g(2, 2560.), g(3, 1440.), g(4, 1.));
    }
    if a.get(1).map_or(false, |x| x == "heroes") {
        let (mut cx, _) = sample(Config { look: Look::GoldenGate, ..Default::default() }, 1440., 900., 1.);
        for n in 0..6 {
            let (i, mut m, bd) = (Input::default(), Mem::default(), cx.wall.clone());
            let mut c = Canvas::new(8, 8, 1.);
            let mut u = Ui::new(&mut c, &i, &mut m, &mut cx, 0.016, bd);
            let p = suite::store::hero_art(&mut u, n, 1360, 720);
            let rgb: Vec<u8> = p.data().chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            let f = std::fs::File::create(format!("assets/store/hero{n}.jpg")).unwrap();
            image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 86).encode(&rgb, 1360, 720, image::ExtendedColorType::Rgb8).unwrap();
        }
        return;
    }
    if a.get(1).map_or(false, |x| x == "controls") { return controls(a.get(2).map_or("controls.png", |s| s), a.get(3).is_some_and(|s| s == "dark")) }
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
            for scene in ["finder", "panels", "settings", "apps", "misc", "monitor", "plugins", "setup1", "setup2", "setup3", "setup4", "setup5", "setup6", "setup7", "setup0", "icons", "boot0", "boot1", "boot2", "boot3", "boot5", "docs", "custom", "mods", "neon", "orbit", "ask", "perf", "wayf", "live", "hud", "quit", "boot4", "setup8", "setup9", "setup11", "setup12", "setup13", "solo", "guard", "guard2", "warn", "term", "maps", "maps2", "maps3", "page", "news", "diag", "diag2", "convert", "maker", "island", "notch", "space", "clean", "big", "msg", "calc", "calc2", "stranger", "choose", "install", "cc", "desk", "store", "clips", "folder", "stage", "zones", "shot", "markup", "press", "press2", "paint", "paint0", "clock1", "clock2", "clock3", "clock4", "clock5", "clock6", "clock7", "clock8", "clock9", "mail1", "mail2", "mail3", "under", "hold", "app", "airs", "ears", "spot", "join", "peek", "melt", "what", "point", "ribbon", "pack", "sky", "dusty", "sheet", "crossing"] {
                if (matches!(scene, "perf" | "wayf" | "live" | "hud" | "quit" | "solo" | "guard" | "guard2" | "warn" | "term" | "maps" | "maps2" | "maps3" | "page" | "news" | "diag" | "diag2" | "convert" | "maker" | "island" | "notch" | "space" | "clean" | "big" | "msg" | "calc" | "calc2" | "stranger" | "install" | "cc" | "desk" | "store" | "clips" | "folder" | "stage" | "zones" | "shot" | "markup" | "press" | "press2" | "paint" | "paint0" | "clock1" | "clock2" | "clock3" | "clock4" | "clock5" | "clock6" | "clock7" | "clock8" | "clock9" | "mail1" | "mail2" | "mail3" | "app" | "airs" | "ears" | "spot" | "join" | "peek" | "melt" | "sheet" | "crossing" | "choose") || scene.starts_with("setup") || scene.starts_with("boot") || scene == "icons") && only.is_empty() {
                    continue;
                }
                let name = format!("{:?}-{:?}-{scene}", look, mode).to_lowercase();
                if !name.contains(&only) {
                    continue;
                }
                let mut cfg = Config { look, mode, ..Default::default() };
                if let Ok(l) = std::env::var("SS_LANG") { simple_shell::tongue::set(&l, ""); simple_shell::tongue::MISS.store(true, std::sync::atomic::Ordering::Relaxed); cfg.tongue = l }
                if matches!(scene, "island" | "notch") { cfg.finder_bar = Some(true) }
                // a theme file to wear
                if let Some(t) = std::env::var("SS_THEME").ok().and_then(|n| simple_shell::custom::load(&n)) {
                    std::sync::Arc::new(t).enter(&mut cfg, "");
                }
                if std::env::var("SS_FLAT").is_ok() { cfg.liquid_glass = false }
                if let Some(n) = std::env::var("SS_HUE").ok().and_then(|n| n.parse().ok()) { cfg.glass_hue = n }
                if let Some(n) = std::env::var("SS_TIMER").ok().and_then(|n| n.parse::<i64>().ok()) { cfg.clocks.timers = vec![simple_shell::clocks::Timer { id: 1, name: "Tea".into(), total: n * 1500, end: simple_shell::clock::millis() + n * 1000, ..Default::default() }] }
                if std::env::var("SS_TOP").is_ok() { cfg.panel_pos = simple_shell::config::PanelPos::Top }
                if let Ok(k) = std::env::var("SS_ICON") { cfg.icon_style = match k.as_str() { "clear" => IconStyle::Clear, "dark" => IconStyle::Dark, "tinted" => IconStyle::Tinted, _ => IconStyle::Default } }
                cfg.finder_view = if scene == "misc" { 1 } else { 0 };
                if let Some(n) = std::env::var("SS_ACCENT").ok().and_then(|n| n.parse().ok()) { cfg.accent = n; cfg.multi = false }
                if let Some(n) = std::env::var("SS_BLADES").ok().and_then(|n| n.parse().ok()) { cfg.blades = n }
                let _ = wallpaper::in_use(&cfg, mode == simple_shell::config::Mode::Dark);
                let (mut cx, mut d) = sample(cfg, w, h, s);
                cx.sys.filming = std::env::var_os("SS_FILM").is_some();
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
                cx.sys.perf.mem = vec![simple_shell::spare::Stick { mb: 16384, able: 4800, runs: 4800, part: "F5-6000J3038F16G".into() }; 2];
                // SS_LINE: a line in trouble, a good one, or one that is being measured
                if let Ok(k) = std::env::var("SS_LINE") {
                    use simple_shell::line::*;
                    let w = |usual, slow, lost| Some(Way { usual, slow, jitter: 1.5, lost });
                    let at = simple_shell::clock::millis() / 1000 - 1500;
                    let places: Vec<(String, f32)> = [("Virginia", 19.), ("Ohio", 27.), ("Montreal", 31.), ("Oregon", 78.), ("London", 88.), ("Tokyo", 171.)].map(|(n, v)| (n.to_string(), v)).into();
                    cx.sys.line.last = Some(match &*k {
                        "good" => Report { at, home: w(0.5, 0.9, 0.), out: w(6.2, 8., 0.), net: w(9.1, 11., 0.).unwrap(), down: w(16., 24., 0.), up: w(14., 21., 0.), down_speed: 912., up_speed: 41., places, ..Default::default() },
                        _ => Report { at, air: true, home: w(3.4, 46., 2.), out: w(11., 48., 0.), net: w(18., 61., 2.).unwrap(), down: w(214., 290., 0.), up: w(96., 140., 0.), down_speed: 238., up_speed: 11.7, places },
                    });
                    if k == "busy" { (cx.sys.line.doing, cx.sys.line.part) = ("Filling the line with a download".into(), 0.48) }
                }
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
                    cx.sys.screens = vec![Screen { id: "1".into(), name: "Built-in Display".into(), own: true, main: true, w: 2560, h: 1600, rate: 165, rates: vec![165, 120, 60], scale: 150, best: 150, scales: vec![100, 125, 150, 175, 200, 225], sizes: vec![(2560, 1600), (1920, 1200), (1680, 1050), (1280, 800)], hdr: Some(true), nits: 600, wide: true, adapts: Some(true) }];
                    if std::env::var_os("SS_TWO").is_some() { cx.sys.screens.push(Screen { id: "2".into(), name: "Studio 27".into(), w: 3840, h: 2160, rate: 60, rates: vec![144, 60], scale: 100, best: 150, scales: vec![100, 125, 150, 175, 200], ..Default::default() }) }
                    if let Ok(n) = std::env::var("SS_DRIVE") {
                        use simple_shell::drive::{Phase, Stand};
                        cx.cfg.drive.root = "C:\\Users\\sam\\Simple Drive".into();
                        if n != "0" {
                            cx.cfg.drive.on = true;
                            cx.cfg.drive.at = "s3.us-west-004.backblazeb2.com".into();
                            cx.sys.drive = Stand { phase: if n == "2" { Phase::Asks(212, 460) } else { Phase::Fine }, files: 460, bytes: 7 << 30, pcs: vec!["LAPTOP".into(), "LIVING-ROOM".into()], at: simple_shell::clock::millis() / 1000 - 40, both: vec!["Trip/Plan (from LAPTOP).txt".into()], binned: 12, ..Default::default() };
                        }
                    }
                    cx.cfg.res_list = std::env::var_os("SS_LIST").is_some();
                    {
                        cx.sys.wifi = Some(networks());
                        let u = &mut cx.sys.update;
                        (u.version, u.size, u.notes) = ("0.8.1".into(), 24_600_000, "## 27.1\n\nThis update makes the Dock's glass faster and fixes problems with Wi-Fi.\n\n- The Dock uses less power while windows move under it\n- Networks with a long name fit into the list\n- Mail opens large messages without a pause".into());
                        (u.win, u.list) = (UpState::Available, vec!["2026-12 Cumulative Update for Windows 11 (KB5072033)".into(), "Intel Net 23.110.0.5".into(), "Security Intelligence Update for Microsoft Defender".into()]);
                    }
                    if std::env::var_os("SS_NEW").is_some() { cx.sys.update.state = UpState::Available }
                    let mut v = settings::Settings::new(match scene { "perf" => "Performance", "wayf" => "Wayfarer", _ => "Wallpaper" });
                    if let Ok(p) = std::env::var("SS_PAGE") { v.show(&p) }
                    if std::env::var_os("SS_MORE").is_some() { v.sheet() }
                    if let Some(s) = std::env::var_os("SS_SEALED") {
                        *simple_shell::sealed::TRY.lock().unwrap() = Some(s).filter(|p| p.len() > 1).map(Into::into);
                        assert!(simple_shell::sealed::wait(1));
                        let mut v = simple_shell::sealed::Sealed::open(1, None, &std::env::var("SS_PAGE").unwrap_or("Wallpaper".into())).unwrap();
                        let p = frames(&mut cx, r(0., 0., dw + 92., dh + 92.), Some((60., 40.)), &mut Input { focused: true, ..Default::default() }, |u| { let t = std::time::Instant::now(); v.draw(u, dw + 92., dh + 92.).unwrap(); eprint!("{:.1} ", t.elapsed().as_secs_f32() * 1000.) });
                        p.save_png(format!("{out}/{name}.png")).unwrap();
                        eprintln!();
                        continue;
                    }
                    if let Some(n) = std::env::var("SS_ACC").ok().and_then(|n| n.parse().ok()) {
                        cx.cfg.accent = n;
                        cx.th = Theme::new(&cx.cfg);
                        cx.icons.suit(&cx.th)
                    }
                    let mut i = Input { focused: std::env::var_os("SS_BLUR").is_none(), ..Default::default() };
                    // the pointer, and how far it has scrolled
                    if let Some(a) = std::env::var("SS_AT").ok().map(|a| a.split(',').filter_map(|n| n.parse::<f32>().ok()).collect::<Vec<_>>()).filter(|a| a.len() >= 2) {
                        (i.inside, i.mouse) = (true, (a[0], a[1]));
                        if let Some(w) = a.get(2) {
                            let mut j = Input { wheel: -*w, ..Input { focused: true, inside: true, mouse: i.mouse, ..Default::default() } };
                            frames(&mut cx, r(0., 0., dw + 92., dh + 92.), Some((60., 40.)), &mut j, |u| { v.draw(u, dw + 92., dh + 92.); });
                        }
                        if std::env::var_os("SS_CLICK").is_some() {
                            for k in 0..2 {
                                let mut j = Input { focused: true, inside: true, mouse: i.mouse, pressed: k == 0, down: k == 0, released: k == 1, ..Default::default() };
                                frames(&mut cx, r(0., 0., dw + 92., dh + 92.), Some((60., 40.)), &mut j, |u| { v.draw(u, dw + 92., dh + 92.); });
                            }
                            let said = std::mem::take(&mut cx.cmds);
                            if let Some(Popup::Menu(_, items, at)) = said.into_iter().find_map(|c| if let Cmd::Show(p) = c { Some(p) } else { None }) {
                                let mut m = menu::Menu::new("picker", items, at, &cx);
                                let q = m.bounds();
                                let p = frames(&mut cx, q, None, &mut Input::default(), |u| m.draw(u));
                                p.save_png(format!("{out}/{name}-menu.png")).unwrap()
                            }
                        }
                    }
                    let far = std::env::var("SS_SCROLL").ok().and_then(|n| n.parse::<f32>().ok());
                    let p = frames(&mut cx, r(0., 0., dw + 92., dh + 92.), Some((60., 40.)), &mut i, |u| {
                        if let Some(w) = far { u.m.scroll.values_mut().for_each(|e| e.1 = w) }
                        v.draw(u, dw + 92., dh + 92.);
                    });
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
                        let mut v = window::Alert::new(title, body, ok, *cmd, None);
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
                if scene == "hold" {
                    let mut k = dock::Dock::default();
                    let b = dock::Dock::bounds(&cx);
                    frames(&mut cx, b, None, &mut Input::default(), |u| k.draw(u));
                    let (x, y, _) = k.spots[&cx.cfg.dock_pins[2].key];
                    let at = (x, y);
                    let mut t = 0;
                    let p = frames(&mut cx, b, None, &mut Input { inside: true, mouse: at, down: true, pressed: true, ..Default::default() }, |u| { t += 1; k.draw(u) });
                    put(&mut d, &p, (b.x * s).round(), (b.y * s).round());
                    let said = std::mem::take(&mut cx.cmds);
                    println!("{} menus", said.iter().filter(|c| matches!(c, Cmd::Show(Popup::Menu(..)))).count());
                    if let Some(Popup::Menu(o, items, at)) = said.into_iter().find_map(|c| if let Cmd::Show(p) = c { Some(p) } else { None }) {
                        let mut m = menu::Menu::new(&o, items, at, &cx);
                        let was = std::mem::replace(&mut cx.wall, Backdrop::new(&std::sync::Arc::new(d.clone()), 0., 0., cx.th.blur * s));
                        let q = m.bounds();
                        let p = frames(&mut cx, q, None, &mut Input::default(), |u| m.draw(u));
                        put(&mut d, &p, (q.x * s).round(), (q.y * s).round());
                        cx.wall = was
                    }
                    d.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                if scene == "under" {
                    let mut f = finder::Finder::new("");
                    win(&mut cx, &mut d, 60., 330., 760., 640., &mut |u| { f.draw(u, 760., 640.); });
                    let mut v = settings::Settings::new("Appearance");
                    let low = std::env::var("SS_LOW").ok().and_then(|v| v.parse().ok()).unwrap_or(180.);
                    win(&mut cx, &mut d, 640., low, 807., 892., &mut |u| { v.draw(u, 807., 892.); });
                    let b = dock::Dock::bounds(&cx);
                    let was = std::mem::replace(&mut cx.wall, Backdrop::new(&std::sync::Arc::new(d.clone()), 0., 0., cx.th.blur * s));
                    let mut k = dock::Dock::default();
                    let over = std::env::var("SS_OVER").ok().and_then(|v| v.parse::<f32>().ok());
                    let mut at = Input { inside: over.is_some(), mouse: (over.unwrap_or(0.), h - 40.), ..Default::default() };
                    let p = frames(&mut cx, b, None, &mut at, |u| k.draw(u));
                    put(&mut d, &p, (b.x * s).round(), (b.y * s).round());
                    cx.wall = was;
                    d.save_png(format!("{out}/{name}.png")).unwrap();
                    println!("{name}");
                    continue;
                }
                match scene {
                    "finder" | "misc" => {
                        let mut f = finder::Finder::new("");
                        if let Some(v) = std::env::var("SS_VIEW").ok().and_then(|v| v.parse().ok()) { cx.cfg.finder_view = v }
                        if std::env::var_os("SS_TAGS").is_some() {
                            use simple_shell::labels;
                            let home = simple_shell::plat::known("Home").unwrap_or_default();
                            for (n, f) in ["Pictures", "Coast.jpg", "Documents"].iter().enumerate() { let l = [format!("{home}/{f}")]; if labels::of(&l[0]).is_empty() { labels::flip(&l, n as u8 * 2); if n == 1 { labels::flip(&l, 5) } } }
                            if labels::smart().is_empty() { labels::keep(labels::Smart { id: 1, name: "Recent Pictures".into(), root: home, kind: 2, days: 30, ..Default::default() }) }
                        }
                        if let Ok(p) = std::env::var("SS_AT") { f = finder::Finder::new(&p) }
                        if let Ok(p) = std::env::var("SS_DMG") {
                            simple_shell::images::attach(&p);
                            while !simple_shell::pack::JOBS.lock().unwrap().iter().all(|j| j.over()) { std::thread::sleep(std::time::Duration::from_millis(20)) }
                            simple_shell::pack::JOBS.lock().unwrap().clear();
                            f = finder::Finder::new(&format!("{}{}", simple_shell::images::open()[0].root, std::env::var("SS_IN").unwrap_or_default()))
                        }
                        f.film(&std::env::var("SS_PICK").unwrap_or_default(), &cx);
                        for a in std::env::var("SS_DO").unwrap_or_default().split('|').filter(|a| !a.is_empty()) { f.act(a, &mut cx) }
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
                        for (i, t) in [("bars", "They are on the screen"), ("room", "Maximized windows leave it free"), ("game", "No app is mistaken for a game"), ("taskbar", "Hidden"), ("keys", "The keyboard is heard"), ("explorer", "Running"), ("tray", "Apps can put them there"), ("wall", "Loaded"), ("glass", "NVIDIA GeForce RTX 4060"), ("save", "A test file could be written and read"), ("crash", "Nothing in the last two days"), ("net", "GitHub answers"), ("update", "SimpleOS 0.7.1")] { diag::ok(i, t) }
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
                        let mut c = control::Control::open();
                        c.edit = scene == "island";
                        cx.cfg.controls.extend(["silent".into(), "isender".into(), format!("app:{}", cx.cfg.dock_pins[1].key)]);
                        let b = c.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| c.draw(u));
                    }
                    "page" => {
                        cx.sys.note_apps = [("Browser", 0), ("Calendar", 0), ("Chat", 1), ("Game Launcher", 2), ("Mail", 0), ("Music", 1)].map(|(n, w)| (n.to_string(), n.to_string(), w)).into();
                        cx.sys.notes_ok = true;
                        cx.sys.perf.read = true;
                        cx.sys.perf.on = simple_shell::perf::ALL.iter().enumerate().map(|(i, t)| (t.id, i % 3 != 0)).collect();
                        let p = std::env::var("SS_PAGE").unwrap_or("Focus".into());
                        if let Ok(l) = std::env::var("SS_SD") {
                            simple_shell::sender::pretend(letters(&l));
                            let day = simple_shell::clock::millis() / 86_400_000;
                            let pc = |id: &str, name: &str, model: &str, laptop, d| simple_shell::config::Pc { id: id.into(), name: name.into(), model: model.into(), laptop, day: day - d };
                            (cx.cfg.sync, cx.cfg.pc_id) = (true, "a".into());
                            cx.cfg.pcs = vec![pc("a", "Studio PC", "Tower 5000", false, 0), pc("b", "Travel Laptop", "Slim 14", true, 0), pc("c", "Living Room", "Mini PC", false, 6)];
                            if l == "family" { cx.cfg.family = vec![(simple_shell::sender::crypt::hex(&[7; 32]), "Mia#2041".into()), (simple_shell::sender::crypt::hex(&[90; 32]), "Jonas#7730".into())]; cx.cfg.signed = vec![("x".into(), "Chess Club".into())] }
                        }
                        let mut st = settings::Settings::new(p.split('?').next().unwrap());
                        if let Some((_, q)) = p.split_once('?') { st.type_in(q) }
                        if let Ok(n) = std::env::var("SS_TURN") { st.turn_to(if cx.th.dark { Mode::Light } else { Mode::Dark }, n.parse().unwrap()) }
                        if let Ok(n) = std::env::var("SS_OPEN") { st.open_one(n.parse().unwrap()) }
                        {
                            use simple_shell::ways;
                            let c = &mut cx.cfg;
                            c.focuses = ways::first();
                            (c.focuses[1].timed, c.focuses[2].timed, c.focuses[1].allow, c.focuses[3].with) = (true, true, vec!["Calendar".into(), "iSender".into()], vec!["game".into()]);
                            (c.focus, c.focus_name) = (p == "Focus", "Work".into());
                            c.words = [("omw", "On my way!"), ("ty", "Thank you so much, I really appreciate it."), ("adr", "12 Example Street, Lisbon")].map(|w| (w.0.into(), w.1.into())).into();
                            (c.screen_time, c.limits) = (true, [("game".to_string(), 60u16)].into());
                            cx.sys.known = [("game", "Space Miner"), ("notes", "Notes"), ("isender", "iSender"), ("cut", "Simple Cut Professional"), ("music", "Music")].map(|a| (a.0.to_string(), a.1.to_string())).into();
                            let day = simple_shell::clock::now().date();
                            for (n, k) in [1.0, 1.4, 0.7, 1.2, 0.9, 1.7, 0.3].iter().enumerate() {
                                let d = (day - chrono::Duration::days(n as i64)).format("%Y-%m-%d").to_string();
                                for (a, name, m) in [("wayfarer", "Wayfarer", 84.), ("cut", "Simple Cut Professional", 61.), ("isender", "iSender", 38.), ("music", "Music", 22.), ("notes", "Notes", 12.)] { cx.sys.spent.add(&d, a, name, (m * k * 60.) as u32); }
                            }
                        }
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
                    "choose" => {
                        let e = |k: &str| std::env::var(k).unwrap_or_default();
                        let a = |n: &str, k: &str, about: &str, good: bool| PickApp { name: n.into(), key: k.into(), about: about.into(), good, keeps: true, ..Default::default() };
                        let it = if e("SS_CH") == "dmg" { Pick { path: "C:/Users/me/Paper Boats.dmg".into(), name: "Paper Boats.dmg".into(), ext: "dmg".into(), new: true, keeps: true, apps: vec![a("Finder", "finder", "Shows what is on the disk image", true), a("Text Editor", "text", "Comes with SimpleOS", false)] } }
                            else { Pick { path: "C:/Users/me/harbour.svg".into(), name: "harbour.svg".into(), ext: "svg".into(), new: false, keeps: true, apps: vec![a("Photos", "photos", "Comes with SimpleOS", true), a("Paint", "paint", "Comes with SimpleOS", true), a("Maps", "maps", "", true), a("Calculator", "calc", "", false), a("Music", "music", "", false), a("Text Editor", "text", "Comes with SimpleOS", false)] } };
                        let mut c = simple_shell::views::choose::Choose::new(it);
                        let b = c.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| c.draw(u));
                    }
                    "crossing" => {
                        use simple_shell::crossing::*;
                        let e = |k: &str| std::env::var(k).unwrap_or_default();
                        let chance = match e("SS_CH").as_str() { "no" => Chance::No, "some" => Chance::Some, _ => Chance::Good };
                        let why = match chance { Chance::No => "It's made only for Macs with Apple's own chips. SimpleOS can run what's made for Intel Macs.", Chance::Some => "196 of the 201 things it asks for are here. It may open, and some parts may not work.", _ => "Everything it asks for is here." };
                        let keys = e("SS_LAY").parse::<usize>().map_or(LAYS[0].1, |i| LAYS[i].1);
                        let mut a = simple_shell::views::crossing::Crossing::new(MacRun { path: "/x/Paper Boats.app".into(), name: "Paper Boats".into(), way: Way { keys, ..Default::default() }, win: e("SS_WIN"), look: Look { chance, why: why.into(), ..Default::default() } });
                        HELD.store(e("SS_HELD").parse().unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
                        let b = a.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| a.draw(u));
                    }
                    "warn" => {
                        let mut a = window::Alert { title: "“invoice.pdf.exe” looks unsafe".into(), body: "Pretends to be a .pdf file, but opening it runs a program. If you don't know where it came from, put it in quarantine. You can bring it back at any time.".into(), ok: "Quarantine".into(), cmd: Cmd::Dismiss, also: Some(("Open Anyway".into(), Cmd::Dismiss)), came: None };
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
                    "sky" | "dusty" => {
                        if scene == "dusty" { for (i, p) in cx.cfg.dock_pins.iter().enumerate() { if i % 3 == 1 { cx.sys.unused.insert(p.key.clone(), 70 + i as u16 * 30); } } cx.sys.windows.clear() }
                        let mut k = dock::Dock::default();
                        let b = dock::Dock::bounds(&cx);
                        pop(&mut cx, &mut d.clone(), b, &mut idle, &mut |u| k.draw(u));
                        // some time goes by first
                        if scene == "sky" { let mut c = Canvas::new(8, 8, s); for _ in 0..(std::env::var("SS_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(26) * 20) { c.clear(); let bd = cx.wall.clone(); let mut m = Mem::default(); let i = Input::default(); let mut u = Ui::new(&mut c, &i, &mut m, &mut cx, 0.05, bd); k.pass(&mut u, 0.05); } }
                        let was = std::mem::replace(&mut cx.wall, Backdrop::new(&std::sync::Arc::new(d.clone()), 0., 0., cx.th.blur * s));
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| k.draw(u));
                        cx.wall = was;
                    }
                    "sheet" => {
                        // the sheet that comes up when an app asks for a file, over files made up here
                        use simple_shell::views::finder::ask::{Ask, Wish, SIZE};
                        let at = std::env::temp_dir().join("Documents");
                        let _ = std::fs::remove_dir_all(&at);
                        let _ = std::fs::create_dir_all(at.join("Garden").join("Seeds"));
                        let age = |n: u64| std::time::SystemTime::now() - std::time::Duration::from_secs(n * 86_400 + 60);
                        for (i, (n, d)) in [("Harbor at noon.png", 0), ("Window seat.png", 0), ("Boat.png", 1), ("Letter to Ida.txt", 1), ("Map of the old town.png", 1), ("Kitchen plan.png", 4), ("Lamp.png", 5), ("Receipt.pdf", 5), ("Shelf.png", 6), ("Tea.png", 20)].iter().enumerate() {
                            let p = at.join(n);
                            if n.ends_with("png") { let _ = wallpaper::draw(wallpaper::LAND[i % wallpaper::LAND.len()].0.id, i % 2 == 1, 640, 400).save_png(&p); } else { let _ = std::fs::write(&p, vec![b'a'; 4000 * (i + 1)]); }
                            if let Ok(f) = std::fs::File::options().append(true).open(&p) { let _ = f.set_modified(age(*d)); }
                        }
                        let _ = std::fs::File::open(at.join("Garden")).and_then(|f| f.set_modified(age(4)));
                        let mut v = Ask::new(Wish { start: Some(at.to_string_lossy().into()), many: true, ends: if std::env::var_os("SS_ENDS").is_some() { vec!["png".into(), "jpg".into()] } else { vec![] }, ..Default::default() });
                        if let Ok(n) = std::env::var("SS_SD") { for n in n.split(',') { v.pretend(n) } }
                        win(&mut cx, &mut d, 160., 90., SIZE.0 + 128., SIZE.1 + 128., &mut |u| { v.draw(u, SIZE.0 + 128., SIZE.1 + 128.); });
                    }
                    "what" => {
                        use simple_shell::what::Facts;
                        for (i, f) in [
                            Facts { id: 1, pid: 4, key: "x".into(), app: "Paper Studio".into(), exe: "C:\\Program Files\\Paper\\paper.exe".into(), title: "Poster.paper – Paper Studio".into(), about: "Paper Studio layout program".into(), maker: Some(Some("Paper Works GmbH".into())), mem: 412 << 20, parts: 3, age: Some(8000), size: Some(1300 << 20), ..Default::default() },
                            Facts { id: 2, pid: 4, key: "y".into(), app: "Runtime Broker".into(), exe: "C:\\Windows\\System32\\RuntimeBroker.exe".into(), maker: Some(Some("Microsoft Windows".into())), mem: 32 << 20, parts: 5, age: Some(90_000), ..Default::default() },
                            Facts { id: 3, pid: 4, key: "z".into(), app: "svchost".into(), exe: "C:\\Users\\Alex\\AppData\\Roaming\\svchost.exe".into(), maker: Some(None), mem: 88 << 20, parts: 1, age: Some(300), ..Default::default() },
                        ].into_iter().enumerate() {
                            let mut v = simple_shell::views::what::What::new(f, (120. + i as f32 * 420., 200. + i as f32 * 60.));
                            let b = v.bounds(&cx);
                            pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u));
                        }
                    }
                    "point" => {
                        let mut f = finder::Finder::new("");
                        win(&mut cx, &mut d, 160., 130., 760., 540., &mut |u| { f.draw(u, 760., 540.); });
                        let mut v = simple_shell::views::what::Point::new(vec![(1, r(160. + 26., 130. + 26., 708., 488.), "finder".into(), "Finder".into(), String::new())]);
                        let mut at = Input { inside: true, mouse: (520., 400.), ..Default::default() };
                        pop(&mut cx, &mut d, r(0., 0., w, h), &mut at, &mut |u| v.draw(u));
                    }
                    "ribbon" => {
                        use simple_shell::ribbon::{Book, Span};
                        cx.cfg.ribbon = std::env::var("SS_OFF").is_err();
                        let mut b = Book::default();
                        let day = simple_shell::views::ribbon::now().div_euclid(86_400) * 86_400;
                        let l: Vec<(String, String, String)> = cx.cfg.dock_pins.iter().filter(|p| p.key != "settings").map(|p| (p.key.clone(), p.name.clone(), p.path.clone())).collect();
                        let names = [("", "Trip to the lake – Wayfarer"), ("C:\\Users\\Alex\\Documents\\Budget.xlsx", "Budget.xlsx"), ("", "Inbox"), ("C:\\Users\\Alex\\Documents\\Essay on tea.docx", "Essay on tea"), ("", "Notes"), ("", "Weather")];
                        let mut t = day - 86_400 + 8 * 3600 + 700;
                        for i in 0..46usize {
                            let long = [900, 240, 1500, 420, 2300, 160, 700][i * 5 % 7];
                            let (k, n, e) = &l[(i * i + i / 3) % l.len().min(6)];
                            let (file, title) = names[(i * i + i / 3) % l.len().min(6)];
                            b.spans.push(Span { from: t, to: t + long, key: k.clone(), app: n.clone(), exe: e.clone(), title: title.into(), file: file.into() });
                            t += long + if i % 11 == 9 { 2600 } else { 20 };
                            if t > day - 1800 { break }
                        }
                        let mut v = simple_shell::views::ribbon::Ribbon::new(std::sync::Arc::new(b), Some(day - 86_400 + 13 * 3600));
                        let q = simple_shell::views::ribbon::Ribbon::bounds(&cx);
                        pop(&mut cx, &mut d, q, &mut idle, &mut |u| v.draw(u));
                    }
                    "pack" => {
                        use simple_shell::{deskpack::{Desk, Doc}, zones::Seat, views::packing::Packing};
                        let l: Vec<_> = cx.cfg.dock_pins.iter().take(5).cloned().collect();
                        let q = [[0., 0., 0.6, 1.], [0.6, 0., 0.4, 0.5], [0.6, 0.5, 0.4, 0.5]];
                        let seats = q.iter().enumerate().map(|(i, q)| { let p = &l[(i + 1) % l.len()]; Seat { key: p.key.clone(), name: p.name.clone(), path: String::new(), q: *q, full: false } }).collect();
                        let doc = |n: &str, s: u64| Doc { name: n.into(), size: s, ..Default::default() };
                        let d1 = Desk { name: "Biology Homework".into(), seats, docs: vec![doc("Cells and how they work.docx", 482_000), doc("Worksheet 4.pdf", 2_300_000), Doc { name: "Biology".into(), folder: true, ..Default::default() }], wall: "wall.jpg".into(), ..Default::default() };
                        let mut a = Packing::pack(d1.clone(), Some("w.jpg".into()));
                        let mut b = Packing::open(d1, "x.simpledesk".into(), false);
                        win(&mut cx, &mut d, 80., 120., Packing::W + 52., Packing::H + 52., &mut |u| { a.draw(u, Packing::W + 52., Packing::H + 52.); });
                        win(&mut cx, &mut d, 680., 160., Packing::W + 52., Packing::H + 52., &mut |u| { b.draw(u, Packing::W + 52., Packing::H + 52.); });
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
                        if let Some(p) = std::env::var_os("SS_BACK").and_then(|p| Pixmap::load_png(p).ok()) { d = p; cx.screen = (d.width() as f32 / s, d.height() as f32 / s) }
                        let (w, h) = cx.screen;
                        let mut v = shot::Shot::tool(std::sync::Arc::new(d.clone()), Some(shot::Mode::named(&what)), &cx.cfg.shot, cx.screen, vec![]);
                        v.demo(r(w * 0.3, h * 0.2, w * 0.3, h * 0.5));
                        if std::env::var_os("SS_MENU").is_some() { v.demo_menu() }
                        let mut i = Input { inside: true, focused: true, mouse: (700., 300.), ..Default::default() };
                        pop(&mut cx, &mut d, r(0., 0., w, h), &mut i, &mut |u| v.draw(u));
                        let mut t = shot::Thumb::new(&d, "x.png");
                        let b = t.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| t.draw(u));
                        let mut t = shot::Rec { since: std::time::Instant::now(), wait: 0 };
                        let b = shot::Rec::bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| t.draw(u));
                    }
                    "markup" => {
                        let mut v = markup::Markup::with(d.clone(), "Screenshot.png");
                        v.demo();
                        let (sw, sh) = markup::Markup::SIZE;
                        for _ in 0..2 { win(&mut cx, &mut d, 100., 10., sw + 128., sh + 128., &mut |u| { v.draw(u, sw + 128., sh + 128.); }); }
                    }
                    "melt" => {
                        // one opening, picture by picture
                        let mut c = control::Control::open();
                        c.k = std::env::var("SS_AT").ok().and_then(|n| n.parse().ok()).unwrap_or(0.5);
                        c.leave = std::env::var_os("SS_WHAT").is_some();
                        let b = c.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| c.draw(u));
                    }
                    "cc" => {
                        if std::env::var_os("SS_APPS").is_some() {
                            cx.sys.voices = [("Spotify", 0.8), ("Edge", 0.35), ("Discord", 1.0)].map(|(n, v)| Voice { key: n.into(), name: n.into(), exe: n.into(), volume: v, muted: n == "Edge" }).into();
                        }
                        let mut c = control::Control::open();
                        c.apps = std::env::var_os("SS_APPS").is_some();
                        // a picture behind it, to compare with a drawing, and one of its panels
                        if let Some(p) = std::env::var_os("SS_BACK").and_then(|p| Pixmap::load_png(p).ok()) { d = p; cx.wall = Backdrop::new(&Arc::new(d.clone()), 0., 0., cx.th.blur * s); cx.screen = (d.width() as f32 / s, d.height() as f32 / s); c.using = true; if std::env::var_os("SS_DUMP").is_some() { eprintln!("blur {}", cx.th.blur) } cx.sys.media = None; cx.cfg.focus = true; cx.cfg.focus_name = "Do Not Disturb".into(); cx.sys.brightness = Some(1.); cx.sys.volume = 0.22 }
                        c.page = std::env::var("SS_CC").ok().and_then(|n| n.parse().ok());
                        let b = c.bounds(&cx);
                        // pressed somewhere: "x,y" from the corner of the screen
                        let mut press = std::env::var("SS_PRESS").ok().and_then(|p| { let (x, y) = p.split_once(',')?; Some(Input { inside: true, down: true, pressed: true, mouse: (x.parse::<f32>().ok()?, y.parse::<f32>().ok()?), ..Default::default() }) });
                        pop(&mut cx, &mut d, b, press.as_mut().unwrap_or(&mut idle), &mut |u| c.draw(u));
                    }
                    "airs" => {
                        cx.sys.wifi = Some(networks());
                        cx.sys.using = vec![(false, "Recorder".into())];
                        for (i, (sym, a, b)) in [("*music", 0x1f1f24, 0x3a3a44), ("*cloud", 0x2f8ef0, 0x63b6ff), ("*shield", 0x23a55a, 0x57d38c), ("gamepad-2", 0x6a4be0, 0x9a80ff)].into_iter().enumerate() {
                            let mut c = Canvas::new(64, 64, 2.);
                            c.rr_grad(r(0., 0., 32., 32.), 8., rgb(b), rgb(a), false);
                            c.sym_w(sym, 16., 16., 20., Col::WHITE, 2.);
                            cx.sys.tray.push(TrayIcon { id: i as u32, tip: format!("App {i}"), icon: Some(std::sync::Arc::new(c.px)), hidden: false })
                        }
                        let mut v = airs::Airs::new(w - 220.);
                        if std::env::var_os("SS_WHAT").is_some() { v = v.open() }
                        let b = v.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u));
                    }
                    "ears" => {
                        let mut v = ears::Ears::new(w - 200.);
                        let b = v.bounds(&cx);
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| v.draw(u));
                    }
                    "peek" => {
                        let mut l = vec![];
                        for (i, (a, b)) in [(0xf5f6f8, 0x3478f6), (0x1f2430, 0x7ad0ff), (0xfff4dc, 0xe08a1e)].into_iter().enumerate() {
                            let mut c = Canvas::new(640, 420, 2.);
                            c.rr(r(0., 0., 320., 210.), 9., rgb(a));
                            c.rr(r(12., 34., 70., 164.), 6., rgb(b).a(0.25));
                            for n in 0..6 { c.rr(r(96., 40. + n as f32 * 24., 200. - (n * 37 % 90) as f32, 10.), 5., rgb(b).a(0.55)) }
                            for n in 0..3 { c.circle(14. + n as f32 * 13., 15., 4.5, [rgb(0xff5f57), rgb(0xfebc2e), rgb(0x28c840)][n]) }
                            l.push((i as isize + 1, ["Plans for the garden", "Notes from Tuesday", "Shopping"][i].to_string(), Some(std::sync::Arc::new(c.px))))
                        }
                        cx.cfg.dock_fan = std::env::var("SS_WHAT").as_deref() == Ok("fan");
                        *peek::OVER.lock().unwrap() = "x".into();
                        let mut v = peek::Peek::new(&cx, "x", (w * 0.47, h - 96.), l);
                        let b = v.bounds(&cx);
                        let mut i = Input { inside: true, mouse: (w * 0.47 + 200., h - 170.), ..Default::default() };
                        pop(&mut cx, &mut d, b, &mut i, &mut |u| { *peek::OVER.lock().unwrap() = "x".into(); v.draw(u) });
                    }
                    "join" => {
                        cx.sys.wifi = Some(networks());
                        let what = std::env::var("SS_WHAT").unwrap_or_default().replace('|', "\n");
                        let mut v = join::Joiner::new(&what);
                        let (w, h) = (join::Joiner::W + 128., 360. + 128.);
                        win(&mut cx, &mut d, 400., 200., w, h, &mut |u| { v.draw(u, w, h); });
                    }
                    "spot" => {
                        belongings();
                        let mut sp = spotlight::Spotlight::new(Default::default());
                        for (n, p) in [("Carbon.pdf", "/home/me/Documents"), ("Castle.jpg", "/home/me/Pictures"), ("Car Papers", "/home/me/Documents")] { sp.index.lock().unwrap().push((n.into(), format!("{p}/{n}"), !n.contains('.'))) }
                        sp.pose(std::env::var("SS_PAGE").ok().and_then(|p| p.parse().ok()).unwrap_or(0));
                        sp.q = std::env::var("SS_WHAT").unwrap_or_default();
                        let b = sp.bounds(&cx);
                        idle.focused = true;
                        pop(&mut cx, &mut d, b, &mut idle, &mut |u| { u.m.caret = 99; sp.draw(u) });
                    }
                    "app" => {
                        let k = std::env::var("SS_PAGE").unwrap_or("notes".into());
                        belongings();
                        (cx.cfg.city, cx.cfg.city_at) = ("Lisbon".into(), (38.72, -9.14));
                        let mut v = suite::Suite::new(&mut cx, &k, &std::env::var("SS_WHAT").unwrap_or_default()).expect("no such app");
                        if k == "shortcuts" {
                            use simple_shell::ways::{self, When};
                            cx.cfg.focuses = ways::first();
                            cx.cfg.recipes = ways::ideas();
                            for (i, r) in cx.cfg.recipes.iter_mut().enumerate() { r.id = i as u64 + 1; }
                            (cx.cfg.recipes[0].when, cx.cfg.recipes[1].key, cx.cfg.recipes[3].when) = (When::Time(450, 31), Some('W'), When::Time(1350, 127));
                            cx.cfg.recipes[4].when = When::App("x".into(), "Meetings".into());
                            if let Some(n) = std::env::var("SS_RUN").ok().and_then(|n| n.parse().ok()) { *ways::DOING.lock().unwrap() = Some((n, 2)) }
                        }
                        for w in std::env::var("SS_DO").unwrap_or_default().split('|').filter(|w| !w.is_empty()) { v.tool.act(&mut cx, w) }
                        v.tool.pretend();
                        let cut = std::env::var("SS_CUT").ok().and_then(|n| n.parse::<f32>().ok()).unwrap_or(0.);
                        let (w, h) = (v.app.size.0 + 128., v.app.size.1 + 128. - cut);
                        if cx.cfg.multi && cx.cfg.accent == 0 { cx.th.own_color(v.app.key) }
                        let mut turn = 0;
                        win(&mut cx, &mut d, 100., 0., w, h, &mut |u| {
                            if std::env::var_os("SS_SETTLE").is_some() { turn += 1; if turn < 6 { std::thread::sleep(std::time::Duration::from_millis(500)); v.tool.fresh(); } }
                            v.draw(u, w, h);
                        });
                    }
                    "mail1" | "mail2" | "mail3" => {
                        use simple_shell::post::*;
                        let mut v = simple_shell::views::post::Post::new(&cx, "");
                        if scene != "mail3" {
                            cx.cfg.mail = vec![Account { name: "Sam Miller".into(), mail: "sam@example.com".into(), ..Default::default() }];
                            let now = simple_shell::clock::millis() / 1000;
                            let l = [("Ann Lee", "Saturday: boat or train?", 1200, false, false, true), ("City Library", "Your book is ready to pick up", 5400, false, false, false), ("Jonas", "Photos from the lake", 26_000, true, true, true), ("Garden Club", "Seeds, spades and the spring list", 90_000, true, false, false), ("Rail Tickets", "Your ticket for Friday, 8:14", 180_000, true, true, true), ("Mia Santos", "Re: The recipe you asked for, with the two changes my mother makes", 260_000, true, false, false), ("Power Company", "Your bill for December", 400_000, true, false, true), ("Choir", "New time from January on", 900_000, true, false, false)];
                            let h = l.iter().enumerate().map(|(i, x)| Head { uid: 90 - i as u32, from: (x.0.into(), format!("{}@example.com", x.0.to_lowercase().replace(' ', "."))), to: "Sam Miller <sam@example.com>".into(), title: x.1.into(), at: now - x.2, seen: x.3, star: x.4, clip: x.5, answered: i == 5, start: ["Hi Sam, the weather looks fine for Saturday. We could take the boat at ten and have lunch on the island, or the train if you'd rather stay dry.", "The book you reserved has arrived. We keep it for you at the front desk until January 8.", "Here are the ones that came out well. The third is my favorite, with the fog still on the water.", "Bring what you can spare! We meet at the old greenhouse, and there is tea afterwards.", "Thank you for traveling with us. Your ticket is attached; please have it ready on your phone.", "She says less sugar, and never open the oven in the first half hour.", "Your bill is ready. The amount will be collected on January 5.", "We start at seven from January on, in the same room as always."][i].into(), ..Default::default() }).collect();
                            v.pretend(h, Letter { text: "Hi Sam,\n\nthe weather looks fine for Saturday. We could take the boat at ten and have lunch on the island, or the train if you'd rather stay dry. The boat is slower, but the view is worth it.\n\nI put the route into a file for you. Tell me which one you like and I'll get the tickets.\n\nSee you soon\nAnn".into(), links: vec![("Timetable of the boats".into(), "https://boats.example/timetable".into())], clips: vec![Clip { name: "Route.pdf".into(), kind: "application/pdf".into(), bytes: vec![0; 240_000] }, Clip { name: "Island.jpg".into(), kind: "image/jpeg".into(), bytes: vec![0; 1_900_000] }], far: 2 });
                            if scene == "mail2" { v.compose() }
                        }
                        let (pw, ph) = simple_shell::views::post::Post::SIZE;
                        win(&mut cx, &mut d, 50., 20., pw + 128., ph + 128., &mut |u| { v.draw(u, pw + 128., ph + 128.); });
                    }
                    s if s.starts_with("clock") => {
                        use simple_shell::clocks::*;
                        let n: usize = s[5..].parse().unwrap_or(1);
                        let mut v = simple_shell::views::clock::Clock::new(["World Clock", "World Clock", "Alarms", "Alarms", "Stopwatch", "Stopwatch", "Timers", "Timers", "Stopwatch"][n - 1]);
                        let now = 1_798_589_725_000i64;
                        v.stand = Some(now);
                        let c = &mut cx.cfg.clocks;
                        c.cities = ["Cupertino|United States", "New York|United States", "London|United Kingdom", "Tokyo|Japan"].map(String::from).into();
                        let z = |_: i64| -18000;
                        match n {
                            2 => v.choose(),
                            4 => {
                                c.set(Alarm { id: 1, h: 6, m: 45, name: "Bake the bread".into(), days: 0b0111110, ..Default::default() }, now, z);
                                c.set(Alarm { id: 2, h: 9, m: 30, days: 0b1000001, ..Default::default() }, now, z);
                                for i in 4..8 { c.set(Alarm { id: i, h: 19, m: 34, ..Default::default() }, now, z) }
                                c.set(Alarm { id: 3, h: 19, m: 40, name: "Take the bins out".into(), on: false, ..Default::default() }, now, z);
                                if std::env::var_os("SS_LENS").is_some() { v.hold(745.) }
                            }
                            6 | 9 => c.watch = Watch { since: Some(now - 13_740), done: 0, laps: vec![2330, 3320, 4180, 5380, 6450, 6900, 7170, 7440, 7660, 7920, 8140, 10360, 13220] },
                            8 => { c.count(900, "Tea", "ripple", now - 312_000); c.count(3600, "", "knock", now - 1000); c.timers[1].hold(now + 700_000) }
                            _ => {}
                        }
                        if n == 9 {
                            let real = simple_shell::clock::millis();
                            cx.cfg.clocks.watch.since = Some(real - 13_740);
                            let mut f = simple_shell::views::clock::Float::default();
                            let b = simple_shell::views::clock::Float::bounds(&cx);
                            let mut i = if std::env::var_os("SS_OVER").is_some() { Input { inside: true, mouse: (b.x + 60., b.y + 40.), ..Default::default() } } else { Input::default() };
                            pop(&mut cx, &mut d, b, &mut i, &mut |u| f.draw(u));
                        }
                        let (pw, ph) = simple_shell::views::clock::Clock::SIZE;
                        win(&mut cx, &mut d, 150., 20., pw + 128., ph + 128., &mut |u| { v.draw(u, pw + 128., ph + 128.); });
                    }
                    "paint" | "paint0" => {
                        let mut v = simple_shell::views::paint::Paint::new("");
                        v.keeps = false;
                        if scene == "paint" { v.pretend() }
                        let (pw, ph) = simple_shell::views::paint::Paint::SIZE;
                        win(&mut cx, &mut d, 60., 20., pw + 128., ph + 128., &mut |u| { v.draw(u, pw + 128., ph + 128.); });
                    }
                    "press" | "press2" => {
                        let mut v = simple_shell::views::press::Press::new();
                        let now = 1_798_588_000i64.max(0);
                        let t = [("A quiet winter market returns to the old harbor", "Forty stalls, one bakery that opens at four in the morning, and a ferry that waits for late shoppers.", "City Paper"), ("New night train links the coast with the mountains", "The first one leaves on Friday. Beds are sold out until March, seats are not.", "Public Radio"), ("Library lends out telescopes, and nobody brings them back late", "The waiting list is long, the sky is clear.", "City Paper"), ("Storm passes north of the islands", "Ferries run again from noon.", "The Observer"), ("Students rebuild a tram from 1926", "It took six years and one lucky find in a barn.", "Public Radio"), ("Why the bridge turns orange at dawn", "It isn't only the paint.", "The Observer"), ("Bakers agree on a price for bread", "Small shops had asked for it since autumn.", "City Paper")];
                        let mut pics = vec![];
                        let l = t.iter().enumerate().map(|(i, x)| {
                            let pic = if i % 3 == 2 { String::new() } else { format!("https://p.example/{i}.jpg") };
                            if !pic.is_empty() { pics.push((pic.clone(), Arc::new(wallpaper::draw(wallpaper::LAND[7 + i].0.id, i % 2 == 1, 640, 400)))) }
                            simple_shell::press::Story { title: x.0.into(), about: x.1.into(), link: format!("https://n.example/{i}"), pic, from: x.2.into(), at: chrono::Utc::now().timestamp() - 1500 * (i as i64 * i as i64 + 1) }
                        }).collect();
                        let _ = now;
                        cx.cfg.press.own = ["City Paper", "Public Radio", "The Observer"].iter().map(|n| (n.to_string(), format!("https://{}.example/feed", n.to_lowercase().replace(' ', "")))).collect();
                        cx.cfg.press.land = "XX".into();
                        v.pretend(l, pics, &cx);
                        if scene == "press2" { cx.cfg.press.land = "GB".into(); v.pretend(vec![], vec![], &cx); v.sources() }
                        let (pw, ph) = simple_shell::views::press::Press::SIZE;
                        win(&mut cx, &mut d, 130., 20., pw + 128., ph + 128., &mut |u| { v.draw(u, pw + 128., ph + 128.); });
                    }
                    "panels" => {
                        let mut c = control::Control::open();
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
                        let mut al = window::Alert { title: "Are you sure you want to restart your computer now?".into(), body: "Windows will ask open apps to close first.".into(), ok: "Restart".into(), cmd: Cmd::Restart, also: None, came: Some(std::time::Instant::now() - std::time::Duration::from_secs(9)) };
                        let b = al.bounds(&cx);
                        if std::env::var_os("SS_NOAL").is_none() { pop(&mut cx, &mut d, b, &mut idle, &mut |u| al.draw(u)); }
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
                        let mut sp = if std::env::var_os("SS_APPS").is_some() { simple_shell::shelves::pretend(&["notepad", "photos", "terminal", "calendar", "camera"]); spotlight::Spotlight::apps(Default::default()) } else { spotlight::Spotlight::new(Default::default()) };
                        if let Ok(k) = std::env::var("SS_APPS") { if let Ok(k) = k.parse() { sp.pose_apps(k) } }
                        sp.q = std::env::var("SS_Q").unwrap_or(if sp.is_apps() { String::new() } else { "ca".into() });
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
                if scene == "airs" { mb.open = Some("s:wifi".into()) }
                if scene == "ears" { mb.open = Some("s:ears".into()) }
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
                if !matches!(scene, "sky" | "dusty") { pop(&mut cx, &mut d, b, &mut i, &mut |u| dk.draw(u)); }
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
        let song = cx.sys.media.clone();
        if open && std::env::var_os("SS_TIMER").is_some() { cx.sys.media = None }
        let b = island::Island::bounds(cx);
        let mut i = Input { inside: open, mouse: (b.x + 340., b.y + 40.), ..Default::default() };
        pop(cx, d, b, &mut i, &mut |u| v.draw(u));
        cx.screen = keep;
        cx.sys.media = song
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
    v.town.releases(vec![("v0.5.11".into(), "SimpleOS 0.5.11 is here\n\n•  Icons and windows closer to the real ones\n•  Less memory".into(), now - 86400), ("v0.7.0".into(), "SimpleOS 0.7 is here\n\n•  iSender: private messages without anybody's server\n•  Theme Maker: build a theme without writing code\n•  Dynamic Island, own icons, own wallpapers\n•  Disk Map and a cleaner".into(), now - 3000)]);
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

/// Something in every one of the everyday apps, for their pictures.
fn belongings() {
    use simple_shell::views::suite::{folder, notes, people::Person, plans::{self, *}, save};
    let d = folder();
    let now = simple_shell::clock::now();
    let day = |n: i64, h: u32, m: u32| plans::wall((now.date() + chrono::Duration::days(n)).and_hms_opt(h, m, 0).unwrap());
    let t = |id: u64, list: u64, title: &str, at: i64, timed: bool, flag: bool, note: &str, again: u8, done: i64| Task { id, list, title: title.into(), note: note.into(), at, timed, flag, again, done };
    save("reminders", &Tasks { lists: vec![(1, "Reminders".into(), 0x2f7df6), (2, "Groceries".into(), 0x4cb34a), (3, "Garden".into(), 0xf78a1d)], tasks: vec![
        t(1, 1, "Call the dentist", day(0, 9, 30), true, false, "", 0, 0), t(2, 3, "Water the plants", day(0, 18, 0), true, false, "The fern needs less", 2, 0), t(3, 1, "Send the photos to Mia", day(0, 0, 0), false, true, "", 0, 0),
        t(4, 2, "Oat milk", 0, false, false, "", 0, 0), t(5, 2, "Two lemons", 0, false, false, "", 0, 0), t(6, 1, "Pack for the trip", day(3, 0, 0), false, true, "Rain jacket, charger, the blue book", 0, 0), t(7, 1, "Pay the rent", day(-1, 9, 0), true, false, "", 3, day(-1, 9, 0))] });
    let e = |id: u64, cal: u64, title: &str, a: i64, b: i64, all: bool, place: &str, again: u8| Event { id, cal, title: title.into(), a, b, all, place: place.into(), again, alert: 10, ..Default::default() };
    save("calendar", &Dates { books: vec![Book { id: 1, name: "Home".into(), hue: 0x2f7df6, ..Default::default() }, Book { id: 2, name: "Work".into(), hue: 0x9a56d6, ..Default::default() }, Book { id: 3, name: "Climbing Club".into(), hue: 0x4cb34a, ..Default::default() }], events: vec![
        e(1, 2, "Stand-up", day(-20, 9, 30), day(-20, 9, 45), false, "", 2), e(2, 2, "Design review", day(0, 11, 0), day(0, 12, 30), false, "Room 4", 0), e(3, 1, "Lunch with Mia", day(0, 12, 0), day(0, 13, 0), false, "Café Luna", 0), e(4, 1, "Mountains", day(3, 0, 0), day(6, 0, 0), true, "", 0),
        e(5, 3, "Bouldering", day(1, 18, 0), day(1, 20, 0), false, "Hall 2", 2), e(6, 1, "Jonas' birthday", day(-6, 0, 0), day(-5, 0, 0), true, "", 4), e(7, 2, "Planning", day(2, 14, 0), day(2, 15, 0), false, "", 0), e(8, 1, "Concert", day(-3, 20, 0), day(-3, 22, 30), false, "", 0), e(9, 2, "One on one", day(-2, 10, 0), day(-2, 10, 30), false, "", 0)] });
    let p = |id: u64, a: &str, b: &str, firm: &str, tel: &str, mail: &str, home: &str, born: &str, star: bool| Person { id, first: a.into(), last: b.into(), firm: firm.into(), phones: vec![tel.into()], mails: vec![mail.into()], home: home.into(), born: born.into(), star, ..Default::default() };
    save("contacts", &vec![p(1, "Mia", "Andersen", "Studio North", "+1 555 0134", "mia@example.com", "12 Harbor Lane, Portland", "1994-05-17", true), p(2, "Jonas", "Berg", "", "+1 555 0177", "jonas@example.com", "", "", false), p(3, "Amara", "Cole", "Cole & Co.", "+1 555 0102", "amara@example.com", "", "", true), p(4, "Leo", "Martins", "", "+1 555 0119", "leo@example.com", "", "", false), p(5, "Priya", "Shah", "Lakeside Clinic", "+1 555 0145", "priya@example.com", "", "", false)]);
    let n = |id: u64, folder: u64, text: &str, pin: bool| notes::Note { id, folder, text: text.into(), at: simple_shell::clock::millis() / 1000 - id as i64 * 40_000, pin, gone: 0 };
    save("notes", &notes::Book { folders: vec![(1, "Trips".into()), (2, "Recipes".into())], notes: vec![
        n(1, 1, "Mountains in January\n\nFour days, three friends, one stove.\n\n☑ Book the hut\n☑ Ask Jonas about the car\n☐ Rain jacket\n☐ Headlamps, and batteries for them\n☐ Print the map\n\nThe last bus down leaves at 16:40. If the weather turns, there is a smaller hut halfway that is never locked.", true),
        n(2, 2, "Lemon pasta\nZest first, then juice. Keep a cup of the water.", false), n(3, 0, "Book list\n• The blue one Mia talked about", false), n(4, 0, "Gift ideas\nA fern for Priya", false)] });
    let _ = std::fs::write("/tmp/fern.rs", "/// Waters every plant that needs it, and says how many did.\npub fn water(plants: &mut [Plant], today: Day) -> usize {\n    let mut done = 0;\n    for p in plants.iter_mut() {\n        // ferns like it wet, everything else can wait a while\n        let every = if p.name == \"fern\" { 2 } else { 7 };\n        if today - p.last >= every {\n            p.last = today;\n            done += 1\n        }\n    }\n    done\n}\n");
    let _ = d;
}
