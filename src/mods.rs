//! Mods: community themes, taskbars and lock screens.
//!
//! A mod's script draws a picture; it never sees whose computer it is on. App icons, app
//! names, the person's name and their picture are placed by number, and the shell fills them
//! in after the script has finished. Scripts have no files, network, clipboard, programs or
//! typed keys, no permissions to ask for, and nowhere to send anything.
use crate::gfx::*;
use crate::tweak::{hex, Tweak};
use rhai::{Dynamic, Engine, Map, Scope, AST};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

static BUNDLED: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/mods");
/// What a click may lead to. Each opens something of the shell's own.
pub const ACTIONS: &[(&str, &str)] = &[
    ("start", "Open the launcher"),
    ("search", "Open search"),
    ("tray", "Open the control or tray panel"),
    ("clock", "Open the calendar and notifications"),
    ("overview", "Show all windows"),
    ("desktop", "Show the desktop"),
    ("files", "Open the file manager"),
    ("settings", "Open Settings"),
    ("monitor", "Open System Monitor"),
    ("power", "Open the power menu"),
];
#[derive(Clone, Copy, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub enum Edge {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bar {
    pub edge: Edge,
    /// Space kept free of windows
    pub size: f32,
    /// Extra drawing room towards the middle of the screen
    pub room: f32,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub theme: bool,
    pub bar: Option<Bar>,
    pub lock: bool,
    pub wallpaper: Option<String>,
    pub fps: f32,
    pub error: Option<String>,
}
impl Info {
    pub fn parts(&self) -> String {
        [(self.theme, "Theme"), (self.bar.is_some(), "Taskbar"), (self.lock, "Lock screen"), (self.wallpaper.is_some(), "Wallpaper")].iter().filter(|p| p.0).map(|p| p.1).collect::<Vec<_>>().join("  ·  ")
    }
}
/// A color as written: fixed, or one that follows the current theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Rgba(Col),
    Theme(u8, f32),
}
const NAMES: [&str; 8] = ["accent", "text", "text2", "panel", "window", "white", "black", "clear"];
impl Ink {
    fn parse(s: &str) -> Ink {
        let (n, a) = match s.split_once('/') {
            Some((n, p)) => (n, p.trim().parse::<f32>().unwrap_or(100.).clamp(0., 100.) / 100.),
            None => (s, 1.),
        };
        if let Some(c) = hex(n) {
            return Ink::Rgba(c.a(a));
        }
        match NAMES.iter().position(|x| *x == n) {
            Some(i) => Ink::Theme(i as u8, a),
            // an obvious color beats a silent nothing
            None => Ink::Rgba(rgb(0xff00ff)),
        }
    }
    pub fn col(self, th: &crate::theme::Theme) -> Col {
        match self {
            Ink::Rgba(c) => c,
            Ink::Theme(i, a) => match i {
                0 => th.accent,
                1 => th.text,
                2 => th.text2,
                3 => th.glass_dock.tint,
                4 => th.win,
                5 => Col::WHITE,
                6 => Col::BLACK,
                _ => Col::CLEAR,
            }
            .a(a),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Draw {
    Round(R, f32, Ink),
    Gradient(R, f32, Ink, Ink),
    Outline(R, f32, f32, Ink),
    Shadow(R, f32, f32, Ink),
    Glass(R, f32, Ink),
    Circle(f32, f32, f32, Ink),
    Ring(f32, f32, f32, f32, Ink),
    Arc([f32; 6], Ink),
    Line([f32; 5], Ink),
    Text(R, String, F, u8, Ink),
    Symbol(String, f32, f32, f32, Ink),
    Image(String, R, f32),
    // filled in by the shell; the script only knows the number
    App(usize, R),
    AppName(usize, R, f32, u8, Ink),
    UserName(R, f32, u8, Ink),
    Avatar(R),
    Wallpaper(bool, f32),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    App(usize),
    Shell(&'static str),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub ops: Vec<Draw>,
    pub hits: Vec<(R, Act)>,
}
/// All a taskbar script learns about an item.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Item {
    pub open: bool,
    pub active: bool,
    pub small: bool,
}
/// Everything handed to a script. Nothing in here identifies anyone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub w: f32,
    pub h: f32,
    pub mouse: Option<(f32, f32)>,
    pub dark: bool,
    pub items: Vec<Item>,
    pub cpu: i64,
    pub mem: i64,
    /// -1 without a battery
    pub battery: i64,
    pub volume: i64,
    pub online: bool,
    pub h24: bool,
}
pub fn dir() -> PathBuf {
    let d = crate::config::dir().join("mods");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn seed(d: &Path) {
    let mark = d.join(".examples");
    if !mark.exists() {
        let _ = BUNDLED.extract(d);
        let _ = std::fs::write(mark, "");
    }
}
fn good_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
fn picture(n: &str) -> bool {
    let Some((a, b)) = n.rsplit_once('.') else { return false };
    !a.is_empty() && a.len() <= 40 && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && matches!(b, "png" | "jpg" | "jpeg" | "webp")
}
fn manifest(d: &Path, dark: bool) -> Result<(Info, Tweak), String> {
    let s = std::fs::read_to_string(d.join("mod.json")).map_err(|_| "mod.json is missing".to_string())?;
    let v: serde_json::Value = serde_json::from_str(s.trim_start_matches('\u{feff}')).map_err(|e| format!("mod.json: {e}"))?;
    let t = |k: &str, n: usize| v[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(n).collect::<String>();
    let mut i = Info { id: t("id", 41), name: t("name", 60), author: t("author", 60), version: t("version", 20), description: t("description", 300), ..Default::default() };
    if !good_id(&i.id) {
        return Err("The id may only use a-z, 0-9 and dashes".into());
    }
    if i.name.is_empty() {
        i.name = i.id.clone()
    }
    i.fps = (v["fps"].as_f64().unwrap_or(2.) as f32).clamp(0.2, 60.);
    if let Some(b) = v.get("taskbar") {
        let edge = match b["edge"].as_str().unwrap_or("bottom") {
            "bottom" => Edge::Bottom,
            "top" => Edge::Top,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => return Err("taskbar.edge must be bottom, top, left or right".into()),
        };
        i.bar = Some(Bar { edge, size: (b["size"].as_f64().unwrap_or(60.) as f32).clamp(16., 240.), room: (b["room"].as_f64().unwrap_or(0.) as f32).clamp(0., 240.) })
    }
    i.lock = v["lockscreen"].as_bool().unwrap_or(false);
    let tw = match v.get("theme") {
        Some(t) => {
            i.theme = true;
            Tweak::parse(t, dark)?
        }
        None => Tweak::default(),
    };
    if let Some(w) = v["wallpaper"].as_str() {
        if !picture(w) || !d.join(w).is_file() {
            return Err("wallpaper must name a picture inside the mod".into());
        }
        i.wallpaper = Some(w.into())
    }
    if !i.theme && i.bar.is_none() && !i.lock && i.wallpaper.is_none() {
        return Err("mod.json has no theme, taskbar, lockscreen or wallpaper".into());
    }
    Ok((i, tw))
}
/// Copies a mod from a folder or zip. Only mod.json, main.rhai and pictures are taken.
pub fn install(src: &Path, into: &Path) -> Result<Info, String> {
    const ONE: u64 = 8 << 20;
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    let ok = |n: &str| n == "mod.json" || n == "main.rhai" || picture(n);
    if src.is_dir() {
        for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten().take(400) {
            let n = e.file_name().to_string_lossy().to_string();
            // links are skipped, so a mod can't smuggle in another file
            if ok(&n) && e.file_type().map_or(false, |t| t.is_file()) && files.len() < 42 {
                let mut b = vec![];
                std::fs::File::open(e.path()).map_err(|e| e.to_string())?.take(ONE + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
                files.insert(n, b);
            }
        }
    } else {
        let mut z = zip::ZipArchive::new(std::fs::File::open(src).map_err(|e| e.to_string())?).map_err(|_| "That file isn't a mod (.zip)".to_string())?;
        for i in 0..z.len().min(400) {
            let e = z.by_index(i).map_err(|e| e.to_string())?;
            let n = e.name().map(|n| n.replace('\\', "/")).unwrap_or_default();
            if n.matches('/').count() > 1 || n.contains("..") {
                continue;
            }
            let n = n.rsplit('/').next().unwrap_or("").to_string();
            if ok(&n) && files.len() < 42 {
                let mut b = vec![];
                e.take(ONE + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
                files.insert(n, b);
            }
        }
    }
    if files.values().any(|b| b.len() as u64 > ONE) {
        return Err("A file in the mod is larger than 8 MB".into());
    }
    if !files.contains_key("mod.json") {
        return Err("mod.json is missing".into());
    }
    let tmp = into.join(format!(".new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let go = || -> Result<Info, String> {
        for (n, b) in &files {
            std::fs::write(tmp.join(n), b).map_err(|e| e.to_string())?
        }
        let (i, _) = manifest(&tmp, false)?;
        let to = into.join(&i.id);
        if to.exists() {
            std::fs::remove_dir_all(&to).map_err(|e| e.to_string())?
        }
        std::fs::rename(&tmp, &to).map_err(|e| e.to_string())?;
        Ok(i)
    };
    let r = go();
    let _ = std::fs::remove_dir_all(&tmp);
    r
}
/// Starts a new mod from an example, or from the person's own look.
pub fn create(into: &Path, name: &str, theme: Option<&Tweak>) -> Result<PathBuf, String> {
    let mut id = name.to_string();
    let mut n = 1;
    while into.join(&id).exists() {
        n += 1;
        id = format!("{name}-{n}")
    }
    let d = into.join(&id);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let (j, s) = match theme {
        Some(t) => (serde_json::json!({ "id": id, "name": "My Theme", "author": "", "version": "1.0", "description": "Made in Settings.", "theme": t.json() }), String::new()),
        None => (
            serde_json::json!({ "id": id, "name": "My Mod", "author": "", "version": "1.0", "description": "A starting point.", "fps": 2, "taskbar": { "edge": "bottom", "size": 56, "room": 0 }, "lockscreen": true, "theme": { "accent": "#ff6a3d" } }),
            include_str!("../assets/docs/starter.rhai").to_string(),
        ),
    };
    std::fs::write(d.join("mod.json"), serde_json::to_string_pretty(&j).unwrap_or_default()).map_err(|e| e.to_string())?;
    if !s.is_empty() {
        std::fs::write(d.join("main.rhai"), s).map_err(|e| e.to_string())?
    }
    Ok(d)
}

// ---------------------------------------------------------------- scripts

/// One run's worth of output, plus the little memory a script has.
#[derive(Default)]
struct Pad {
    f: Frame,
    s: Scene,
    ease: HashMap<String, f32>,
    dt: f32,
    moving: bool,
    until: Option<Instant>,
}
fn num(d: &Dynamic) -> f32 {
    let v = d.as_float().map(|f| f as f32).or(d.as_int().map(|i| i as f32)).unwrap_or(0.);
    if v.is_finite() { v.clamp(-10_000., 10_000.) } else { 0. }
}
type D = Dynamic;
fn q(x: &D, y: &D, w: &D, h: &D) -> R {
    r(num(x), num(y), num(w).max(0.), num(h).max(0.))
}
fn al(s: &str) -> u8 {
    match s { "center" => 1, "right" => 2, _ => 0 }
}
fn weight(d: &D) -> u16 {
    (num(d) as i32).clamp(200, 900) as u16
}
pub fn engine(pad: Arc<Mutex<PadBox>>) -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(400_000);
    e.set_max_call_levels(24);
    e.set_max_string_size(4_096);
    e.set_max_array_size(2_000);
    e.set_max_map_size(500);
    e.set_max_expr_depths(64, 32);
    e.disable_symbol("eval");
    // waiting would hold up every other script
    e.register_fn("sleep", |_: i64| -> Result<(), Box<rhai::EvalAltResult>> { Err("sleep is not available".into()) });
    e.register_fn("sleep", |_: f64| -> Result<(), Box<rhai::EvalAltResult>> { Err("sleep is not available".into()) });
    e.set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new());
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
    // whatever the work, a frame that takes too long is dropped
    let p = pad.clone();
    e.on_progress(move |n| if n % 512 == 0 && p.lock().unwrap().0.until.map_or(false, |t| Instant::now() > t) { Some(Dynamic::UNIT) } else { None });
    let put = move |p: &Arc<Mutex<PadBox>>, d: Draw| {
        let mut p = p.lock().unwrap();
        if p.0.f.ops.len() < 2_500 {
            p.0.f.ops.push(d)
        }
    };
    macro_rules! draw {
        ($n:literal, |$($a:ident : $t:ty),*| $b:expr) => {{
            let p = pad.clone();
            e.register_fn($n, move |$($a: $t),*| put(&p, $b));
        }};
    }
    draw!("rect", |x: D, y: D, w: D, h: D, c: &str| Draw::Round(q(&x, &y, &w, &h), 0., Ink::parse(c)));
    draw!("round", |x: D, y: D, w: D, h: D, k: D, c: &str| Draw::Round(q(&x, &y, &w, &h), num(&k).max(0.), Ink::parse(c)));
    draw!("gradient", |x: D, y: D, w: D, h: D, k: D, a: &str, b: &str| Draw::Gradient(q(&x, &y, &w, &h), num(&k).max(0.), Ink::parse(a), Ink::parse(b)));
    draw!("outline", |x: D, y: D, w: D, h: D, k: D, t: D, c: &str| Draw::Outline(q(&x, &y, &w, &h), num(&k).max(0.), num(&t).clamp(0.2, 60.), Ink::parse(c)));
    draw!("shadow", |x: D, y: D, w: D, h: D, k: D, b: D, c: &str| Draw::Shadow(q(&x, &y, &w, &h), num(&k).max(0.), num(&b).clamp(1., 80.), Ink::parse(c)));
    draw!("glass", |x: D, y: D, w: D, h: D, k: D, c: &str| Draw::Glass(q(&x, &y, &w, &h), num(&k).max(0.), Ink::parse(c)));
    draw!("circle", |x: D, y: D, k: D, c: &str| Draw::Circle(num(&x), num(&y), num(&k).clamp(0., 4000.), Ink::parse(c)));
    draw!("ring", |x: D, y: D, k: D, t: D, c: &str| Draw::Ring(num(&x), num(&y), num(&k).clamp(0., 4000.), num(&t).clamp(0.2, 400.), Ink::parse(c)));
    draw!("arc", |x: D, y: D, k: D, a: D, b: D, t: D, c: &str| Draw::Arc([num(&x), num(&y), num(&k).clamp(0., 4000.), num(&a), num(&b), num(&t).clamp(0.2, 400.)], Ink::parse(c)));
    draw!("line", |x: D, y: D, x2: D, y2: D, t: D, c: &str| Draw::Line([num(&x), num(&y), num(&x2), num(&y2), num(&t).clamp(0.2, 200.)], Ink::parse(c)));
    draw!("text", |x: D, y: D, w: D, h: D, s: D, z: D, b: D, a: &str, c: &str| Draw::Text(q(&x, &y, &w, &h), s.to_string().chars().filter(|c| !c.is_control()).take(200).collect(), F(num(&z).clamp(4., 400.), weight(&b)), al(a), Ink::parse(c)));
    draw!("symbol", |n: &str, x: D, y: D, z: D, c: &str| Draw::Symbol(n.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect(), num(&x), num(&y), num(&z).clamp(2., 600.), Ink::parse(c)));
    draw!("image", |n: &str, x: D, y: D, w: D, h: D, o: D| Draw::Image(if picture(n) { n.into() } else { String::new() }, q(&x, &y, &w, &h), num(&o).clamp(0., 1.)));
    draw!("app", |i: i64, x: D, y: D, z: D| Draw::App(i.max(0) as usize, q(&x, &y, &z, &z)));
    draw!("app_name", |i: i64, x: D, y: D, w: D, h: D, z: D, a: &str, c: &str| Draw::AppName(i.max(0) as usize, q(&x, &y, &w, &h), num(&z).clamp(4., 80.), al(a), Ink::parse(c)));
    draw!("user_name", |x: D, y: D, w: D, h: D, z: D, a: &str, c: &str| Draw::UserName(q(&x, &y, &w, &h), num(&z).clamp(4., 200.), al(a), Ink::parse(c)));
    draw!("avatar", |x: D, y: D, z: D| Draw::Avatar(q(&x, &y, &z, &z)));
    draw!("wallpaper", |b: bool, d: D| Draw::Wallpaper(b, num(&d).clamp(0., 1.)));
    let over = |p: &PadBox, q: R| p.0.s.mouse.map_or(false, |m| q.has(m));
    let p = pad.clone();
    e.register_fn("button", move |x: D, y: D, w: D, h: D, a: &str| -> bool {
        let q = q(&x, &y, &w, &h);
        let mut p = p.lock().unwrap();
        if let Some(a) = ACTIONS.iter().find(|x| x.0 == a).filter(|_| p.0.f.hits.len() < 200) {
            p.0.f.hits.push((q, Act::Shell(a.0)))
        }
        over(&p, q)
    });
    let p = pad.clone();
    e.register_fn("app_button", move |i: i64, x: D, y: D, w: D, h: D| -> bool {
        let q = q(&x, &y, &w, &h);
        let mut p = p.lock().unwrap();
        if i >= 0 && p.0.f.hits.len() < 200 {
            p.0.f.hits.push((q, Act::App(i as usize)))
        }
        over(&p, q)
    });
    let p = pad.clone();
    e.register_fn("ease", move |k: &str, to: D, speed: D| -> f64 {
        let to = num(&to);
        let mut p = p.lock().unwrap();
        let dt = p.0.dt;
        if p.0.ease.len() > 400 {
            p.0.ease.clear()
        }
        let v = p.0.ease.entry(k.chars().take(40).collect()).or_insert(to);
        *v += (to - *v) * (1. - (-num(&speed).clamp(0.5, 60.) * dt).exp());
        let done = (*v - to).abs() < 0.003;
        if done {
            *v = to
        }
        let v = *v;
        p.0.moving |= !done;
        v as f64
    });
    e.register_fn("text_width", |s: &str, z: D, b: D| -> f64 { raw_measure(&s.chars().take(200).collect::<String>(), F(num(&z).clamp(4., 400.), weight(&b))) as f64 });
    e.register_fn("now", || -> Map {
        use chrono::{Datelike, Timelike};
        let n = chrono::Local::now();
        let mut m = Map::new();
        for (k, v) in [("hour", n.hour()), ("minute", n.minute()), ("second", n.second()), ("day", n.day()), ("month", n.month()), ("year", n.year() as u32), ("weekday", n.weekday().num_days_from_monday())] {
            m.insert(k.into(), (v as i64).into());
        }
        m.insert("month_name".into(), n.format("%B").to_string().into());
        m.insert("day_name".into(), n.format("%A").to_string().into());
        m
    });
    let p = pad.clone();
    e.register_fn("clock", move || -> String { chrono::Local::now().format(if p.lock().unwrap().0.s.h24 { "%H:%M" } else { "%-I:%M" }).to_string() });
    let born = Instant::now();
    e.register_fn("time", move || -> f64 { born.elapsed().as_secs_f64() });
    e
}
/// Opaque holder so the script engine can be built by tests too.
#[derive(Default)]
pub struct PadBox(Pad);
/// Compiles without running, for checking examples and documentation.
pub fn check(src: &str) -> Result<(), String> {
    engine(Default::default()).compile(src).map(|_| ()).map_err(|e| e.to_string())
}
/// Draws one frame of whichever parts a script has, for tests and the documentation.
pub fn try_out(src: &str, w: f32, h: f32) -> Result<Vec<Frame>, String> {
    let pad: Arc<Mutex<PadBox>> = Default::default();
    let engine = engine(pad.clone());
    let ast = engine.compile(src).map_err(|e| e.to_string())?;
    let has = |n: &str| ast.iter_functions().any(|x| x.name == n && x.params.len() == 1);
    let parts: Vec<Part> = [(Part::Bar, "taskbar"), (Part::Lock, "lockscreen")].into_iter().filter(|p| has(p.1)).map(|p| p.0).collect();
    let mut l = Loaded { info: Info::default(), engine, ast, pad, bad: [0; 2], last: None };
    let it = |open, active, small| Item { open, active, small };
    let s = Scene { w, h, mouse: Some((w * 0.4, h * 0.6)), items: vec![it(true, true, false), it(true, false, false), it(false, false, true), it(false, false, false)], cpu: 30, mem: 60, battery: 80, volume: 50, online: true, ..Default::default() };
    parts.into_iter().map(|p| l.run(p, &s).map(|f| f.0).ok_or_else(|| l.info.error.clone().unwrap_or_default())).collect()
}
struct Loaded {
    info: Info,
    engine: Engine,
    ast: AST,
    pad: Arc<Mutex<PadBox>>,
    bad: [u32; 2],
    last: Option<Instant>,
}
impl Loaded {
    fn run(&mut self, part: Part, s: &Scene) -> Option<(Frame, bool)> {
        let now = Instant::now();
        let dt = self.last.map_or(0., |l| (now - l).as_secs_f32()).min(0.1);
        self.last = Some(now);
        {
            let mut p = self.pad.lock().unwrap();
            p.0.f = Frame::default();
            p.0.s = s.clone();
            p.0.dt = dt;
            p.0.moving = false;
            p.0.until = Some(now + Duration::from_millis(120));
        }
        let mut m = Map::new();
        m.insert("w".into(), (s.w as f64).into());
        m.insert("h".into(), (s.h as f64).into());
        m.insert("dark".into(), s.dark.into());
        m.insert("inside".into(), s.mouse.is_some().into());
        let at = s.mouse.unwrap_or((-1000., -1000.));
        m.insert("mouse_x".into(), (at.0 as f64).into());
        m.insert("mouse_y".into(), (at.1 as f64).into());
        for (k, v) in [("cpu", s.cpu), ("memory", s.mem), ("battery", s.battery), ("volume", s.volume)] {
            m.insert(k.into(), v.into());
        }
        m.insert("online".into(), s.online.into());
        let items: Vec<Dynamic> = s
            .items
            .iter()
            .map(|i| {
                let mut m = Map::new();
                m.insert("open".into(), i.open.into());
                m.insert("active".into(), i.active.into());
                m.insert("divider".into(), i.small.into());
                m.into()
            })
            .collect();
        m.insert("items".into(), items.into());
        let f = if part == Part::Bar { "taskbar" } else { "lockscreen" };
        match self.engine.call_fn::<Dynamic>(&mut Scope::new(), &self.ast, f, (m,)) {
            Ok(_) => {
                self.bad[part as usize] = 0;
                let p = self.pad.lock().unwrap();
                Some((p.0.f.clone(), p.0.moving))
            }
            Err(e) => {
                self.bad[part as usize] += 1;
                self.info.error = Some(if matches!(*e, rhai::EvalAltResult::ErrorTerminated(..) | rhai::EvalAltResult::ErrorTooManyOperations(..)) { format!("{f} took too long to draw") } else { e.to_string() });
                None
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Bar = 0,
    Lock = 1,
}
enum Msg {
    Enable(Vec<String>, bool),
    Scene(Part, Option<Scene>),
}
/// What the shell reads back.
#[derive(Clone, Default)]
pub struct State {
    pub list: Vec<Info>,
    pub tweak: Tweak,
    pub bar: Option<Bar>,
    pub lock: bool,
    pub wallpaper: Option<String>,
    /// Folder of the mod that draws each part, for its pictures
    pub from: [PathBuf; 2],
    pub frames: [Arc<Frame>; 2],
}
/// Runs mod scripts on their own thread, so a slow one can't make the shell stutter.
pub struct Runner {
    tx: mpsc::Sender<Msg>,
    state: Arc<Mutex<State>>,
    /// Goes up when the list or the parts in charge change
    pub news: Arc<AtomicU64>,
    pub drawn: [Arc<AtomicU64>; 2],
}
impl Runner {
    pub fn spawn(dir: PathBuf, wake: impl Fn() + Send + 'static) -> Runner {
        let (tx, rx) = mpsc::channel();
        let state: Arc<Mutex<State>> = Default::default();
        let news: Arc<AtomicU64> = Default::default();
        let drawn: [Arc<AtomicU64>; 2] = Default::default();
        let (st, nw, dr) = (state.clone(), news.clone(), drawn.clone());
        std::thread::spawn(move || run(dir, rx, st, nw, dr, wake));
        Runner { tx, state, news, drawn }
    }
    /// Loads these mods afresh, in order.
    pub fn enable(&self, ids: &[String], dark: bool) {
        let _ = self.tx.send(Msg::Enable(ids.to_vec(), dark));
    }
    pub fn scene(&self, p: Part, s: Option<Scene>) {
        let _ = self.tx.send(Msg::Scene(p, s));
    }
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
    pub fn frame(&self, p: Part) -> Arc<Frame> {
        self.state.lock().unwrap().frames[p as usize].clone()
    }
}
fn load(dir: &Path, id: &str, dark: bool) -> (Loaded, Tweak) {
    let d = dir.join(id);
    let (mut info, tw) = manifest(&d, dark).unwrap_or_else(|e| (Info { id: id.into(), name: id.into(), error: Some(e), ..Default::default() }, Tweak::default()));
    if info.error.is_none() && info.id != id {
        info.error = Some(format!("The folder must be named “{}”", info.id))
    }
    let pad: Arc<Mutex<PadBox>> = Default::default();
    let engine = engine(pad.clone());
    let mut ast = AST::empty();
    if info.error.is_none() && (info.bar.is_some() || info.lock) {
        let mut src = String::new();
        let _ = std::fs::File::open(d.join("main.rhai")).and_then(|f| f.take(256 << 10).read_to_string(&mut src));
        match engine.compile(&src) {
            Ok(a) => {
                for (want, f) in [(info.bar.is_some(), "taskbar"), (info.lock, "lockscreen")] {
                    if want && !a.iter_functions().any(|x| x.name == f && x.params.len() == 1) {
                        info.error = Some(format!("main.rhai needs fn {f}(c)"))
                    }
                }
                ast = a
            }
            Err(e) => info.error = Some(e.to_string()),
        }
    }
    let bad = if info.error.is_some() { [99; 2] } else { [0; 2] };
    (Loaded { info, engine, ast, pad, bad, last: None }, tw)
}
fn listing(dir: &Path, on: &[(Loaded, Tweak)]) -> Vec<Info> {
    let mut v: Vec<Info> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            match on.iter().find(|l| l.0.info.id == n) {
                Some(l) => l.0.info.clone(),
                None => manifest(&e.path(), false).map(|m| m.0).unwrap_or_else(|x| Info { id: n.clone(), name: n, error: Some(x), ..Default::default() }),
            }
        })
        .collect();
    v.sort_by_key(|i| i.name.to_lowercase());
    v
}
fn run(dir: PathBuf, rx: mpsc::Receiver<Msg>, st: Arc<Mutex<State>>, news: Arc<AtomicU64>, drawn: [Arc<AtomicU64>; 2], wake: impl Fn()) {
    let mut on: Vec<(Loaded, Tweak)> = vec![];
    let mut scenes: [Option<Scene>; 2] = [None, None];
    let mut next = [Instant::now(); 2];
    let mut fresh = [true; 2];
    let mut scan = Instant::now();
    loop {
        let now = Instant::now();
        let due = (0..2).filter(|p| scenes[*p].is_some()).map(|p| next[p]).chain([scan]).min().unwrap_or(scan);
        let m = rx.recv_timeout(due.saturating_duration_since(now).max(Duration::from_millis(1)));
        let mut msgs = vec![];
        match m {
            Ok(m) => msgs.push(m),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(_) => {}
        }
        msgs.extend(rx.try_iter());
        let mut changed = false;
        for m in msgs {
            match m {
                Msg::Enable(ids, dark) => {
                    // the last mod that offers a part is the one in charge of it
                    on = ids.iter().filter(|i| good_id(i)).take(24).map(|i| load(&dir, i, dark)).collect();
                    fresh = [true; 2];
                    changed = true
                }
                Msg::Scene(p, s) => {
                    let i = p as usize;
                    if scenes[i] != s {
                        scenes[i] = s;
                        fresh[i] = true
                    }
                }
            }
        }
        let boss = |on: &[(Loaded, Tweak)], p: usize| on.iter().rposition(|l| l.0.bad[p] < 4 && if p == 0 { l.0.info.bar.is_some() } else { l.0.info.lock });
        for (p, part) in [(0, Part::Bar), (1, Part::Lock)] {
            let now = Instant::now();
            let Some(n) = boss(&on, p) else { continue };
            let Some(s) = &scenes[p] else { continue };
            if !(fresh[p] || now >= next[p]) {
                continue;
            }
            fresh[p] = false;
            let l = &mut on[n].0;
            let err = l.info.error.clone();
            match l.run(part, s) {
                Some((f, moving)) => {
                    next[p] = now + if moving { Duration::from_millis(8) } else { Duration::from_secs_f32(1. / l.info.fps) };
                    let mut st = st.lock().unwrap();
                    if *st.frames[p] != f {
                        st.frames[p] = Arc::new(f);
                        drawn[p].fetch_add(1, Relaxed);
                        drop(st);
                        wake()
                    }
                }
                None => {
                    next[p] = now + Duration::from_millis(300);
                    changed |= err != l.info.error || l.bad[p] >= 4
                }
            }
        }
        if Instant::now() >= scan {
            scan = Instant::now() + Duration::from_secs(4);
            changed |= st.lock().unwrap().list != listing(&dir, &on)
        }
        if changed {
            let mut s = State { list: listing(&dir, &on), frames: st.lock().unwrap().frames.clone(), ..Default::default() };
            for (l, t) in &on {
                if l.info.error.is_none() || l.info.bar.is_some() || l.info.lock {
                    s.tweak.numbers.extend(t.numbers.clone());
                    s.tweak.colors.extend(t.colors.clone());
                }
                if let Some(w) = &l.info.wallpaper {
                    s.wallpaper = Some(dir.join(&l.info.id).join(w).to_string_lossy().into())
                }
            }
            if let Some(n) = boss(&on, 0) {
                s.bar = on[n].0.info.bar;
                s.from[0] = dir.join(&on[n].0.info.id)
            }
            if let Some(n) = boss(&on, 1) {
                s.lock = true;
                s.from[1] = dir.join(&on[n].0.info.id)
            }
            *st.lock().unwrap() = s;
            news.fetch_add(1, Relaxed);
            wake()
        }
    }
}
/// A picture belonging to a mod, safe to call with whatever name a script gave.
pub fn load_picture(from: &Path, name: &str) -> Option<Pixmap> {
    if !picture(name) {
        return None;
    }
    let p = from.join(name);
    if !std::fs::symlink_metadata(&p).map_or(false, |m| m.is_file() && m.len() <= 8 << 20) {
        return None;
    }
    decode(&std::fs::read(p).ok()?, 2560)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ss-mod-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(d: &Path, id: &str, m: &str, s: &str) {
        std::fs::create_dir_all(d.join(id)).unwrap();
        std::fs::write(d.join(id).join("mod.json"), m).unwrap();
        std::fs::write(d.join(id).join("main.rhai"), s).unwrap();
    }
    fn wait(f: impl Fn() -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(6) {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10))
        }
        false
    }
    fn scene() -> Scene {
        Scene { w: 800., h: 60., items: vec![Item::default(); 3], ..Default::default() }
    }
    #[test]
    fn bundled_mods_and_the_starter_draw() {
        let d = tmp("bundled");
        seed(&d);
        create(&d, "my-mod", None).unwrap();
        create(&d, "my-mod", Some(&Tweak::default())).unwrap();
        for e in std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.path().is_dir()) {
            for dark in [false, true] {
                let (l, _) = load(&d, &e.file_name().to_string_lossy(), dark);
                assert_eq!(l.info.error, None, "{:?}", e.path());
            }
            if let Ok(s) = std::fs::read_to_string(e.path().join("main.rhai")) {
                for f in try_out(&s, 1280., 80.).unwrap() {
                    assert!(f.ops.len() >= 5)
                }
            }
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_script_has_no_way_out() {
        // nothing that reads or changes anything outside the picture may exist under any likely name
        for s in [
            r#"open("https://x")"#, r#"copy("x")"#, r#"notify("a","b")"#, r#"store_set("a",1)"#, r#"store_get("a",1)"#, "sys()", r#"read_file("a")"#, r#"open_file("a")"#, r#"http_get("a")"#,
            r#"import "x" as y;"#, r#"eval("1")"#, "user()", r#"env("USERNAME")"#, r#"run("calc")"#, "c.user", "sleep(10)",
        ] {
            let src = format!("fn taskbar(c) {{ let z = {s}; if z != () {{ rect(0,0,1,1,\"white\"); }} throw \"got here\"; }}");
            match try_out(&src, 100., 50.) {
                Err(e) => assert!(!e.contains("got here") || s == "c.user", "{s} exists: {e}"),
                Ok(_) => panic!("{s} ran"),
            }
        }
        // what does get through names nobody
        let f = try_out(r#"fn taskbar(c) { text(0,0,9,9, c.to_string() + now().to_string(), 9, 400, "left", "text"); user_name(0,0,9,9,9,"left","text"); app_name(0,0,0,9,9,9,"left","text"); }"#, 10., 10.).unwrap();
        assert!(f[0].ops.iter().all(|o| matches!(o, Draw::Text(..) | Draw::UserName(..) | Draw::AppName(0, ..))));
        // buttons only do what is on the list
        let f = try_out(r#"fn taskbar(c) { button(0,0,9,9,"cmd.exe"); button(0,0,9,9,"shutdown"); button(0,0,9,9,"start"); image("../../secret.png",0,0,9,9,1); image("C:\\x.png",0,0,9,9,1); }"#, 10., 10.).unwrap();
        assert_eq!(f[0].hits, vec![(r(0., 0., 9., 9.), Act::Shell("start"))]);
        assert!(f[0].ops.iter().all(|o| matches!(o, Draw::Image(n, ..) if n.is_empty())));
        assert!(load_picture(Path::new("/"), "../etc/passwd").is_none() && load_picture(Path::new("/tmp"), "a/b.png").is_none());
    }
    #[test]
    fn runaway_mods_are_dropped() {
        let d = tmp("hostile");
        let bar = |id: &str| format!(r#"{{"id":"{id}","taskbar":{{"size":50}}}}"#);
        for (id, s) in [
            ("spin", "fn taskbar(c) { loop { } }"),
            ("grow", r#"fn taskbar(c) { let s = "x"; loop { s += s; } }"#),
            ("pile", "fn taskbar(c) { let a = []; loop { a.push(a); } }"),
            ("deep", "fn f() { f() } fn taskbar(c) { f(); }"),
            ("busy", r#"fn taskbar(c) { loop { text_width("wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww", 300, 900); } }"#),
        ] {
            put(&d, id, &bar(id), s);
            let t = Instant::now();
            assert!(try_out(s, 100., 50.).is_err(), "{id}");
            assert!(t.elapsed() < Duration::from_millis(900), "{id} {:?}", t.elapsed());
            let run = Runner::spawn(d.clone(), || {});
            run.enable(&[id.into()], false);
            run.scene(Part::Bar, Some(scene()));
            // after a few failures the usual taskbar takes over, with the reason in the list
            assert!(wait(|| { let s = run.state(); s.bar.is_none() && s.list.iter().any(|i| i.id == id && i.error.is_some()) }), "{id}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn install_takes_only_what_belongs() {
        use std::io::Write;
        let d = tmp("zip");
        let z = d.join("m.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        for (n, b) in [("../../evil.png", "x"), ("nice/mod.json", r##"{"id":"nice","theme":{"accent":"#112233"}}"##), ("nice/run.exe", "MZ"), ("nice/a.lnk", "x"), ("nice/sub/deep.png", "x"), ("nice/pic.png", "x")] {
            w.start_file(n, o).unwrap();
            w.write_all(b.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        assert_eq!(install(&z, &d).unwrap().id, "nice");
        let mut v: Vec<String> = std::fs::read_dir(d.join("nice")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        assert_eq!(v, ["mod.json", "pic.png"]);
        std::fs::write(d.join("nice/mod.json"), r#"{"id":"../../up","lockscreen":true}"#).unwrap();
        assert!(install(&d.join("nice"), &d).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
