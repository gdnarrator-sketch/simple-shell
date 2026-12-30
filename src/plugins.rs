//! Community plugins: small sandboxed Rhai scripts.
//!
//! A plugin is a folder with `plugin.json` and `main.rhai`. Scripts can't touch files, the
//! network or other programs. They return data, which the shell draws. Anything with an
//! outside effect needs a permission that is shown before the plugin is switched on.
use rhai::{Array, Dynamic, Engine, Map, Scope, AST};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

static BUNDLED: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/plugins");
pub const PERMISSIONS: [(&str, &str); 4] = [("notify", "show notifications"), ("open", "open web links when you click its menu"), ("clipboard", "copy text to the clipboard when you click its menu"), ("search", "see what you type in search")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub icon: String,
    pub permissions: Vec<String>,
    #[serde(skip)]
    pub error: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out {
    pub id: String,
    pub icon: String,
    pub text: String,
    /// Menu entries: label and optional action name
    pub menu: Vec<(String, Option<String>)>,
    pub bar: bool,
    pub widget: Option<Widget>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Widget {
    pub title: String,
    pub lines: Vec<(String, String)>,
    pub progress: Option<f32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub action: Option<String>,
}
/// Side effects a script asked for, already checked against its permissions.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Notify(String, String, String),
    Open(String),
    Copy(String),
}
pub fn dir() -> PathBuf {
    let d = crate::config::dir().join("plugins");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Unpacks the bundled examples once, so there is something to learn from.
pub fn seed(d: &Path) {
    let mark = d.join(".examples");
    if mark.exists() {
        return;
    }
    let _ = BUNDLED.extract(d);
    let _ = std::fs::write(mark, "");
}
fn good_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
fn manifest(d: &Path) -> Result<Info, String> {
    let s = std::fs::read_to_string(d.join("plugin.json")).map_err(|_| "plugin.json is missing".to_string())?;
    let mut i: Info = serde_json::from_str(&s).map_err(|e| format!("plugin.json: {e}"))?;
    if !good_id(&i.id) {
        return Err("The id may only use a-z, 0-9 and dashes".into());
    }
    if let Some(p) = i.permissions.iter().find(|p| !PERMISSIONS.iter().any(|x| x.0 == p.as_str())) {
        return Err(format!("Unknown permission “{p}”"));
    }
    // what someone types must have no way out: a link could carry it to a website
    if i.permissions.iter().any(|p| p == "search") && i.permissions.iter().any(|p| p == "open") {
        return Err("A plugin can't have both “search” and “open”, because links could give away what is typed".into());
    }
    if i.name.is_empty() {
        i.name = i.id.clone()
    }
    Ok(i)
}
/// Starts a new plugin from the example in the documentation.
pub fn create(into: &Path) -> Result<PathBuf, String> {
    let mut n = 1;
    let mut id = "my-plugin".to_string();
    while into.join(&id).exists() {
        n += 1;
        id = format!("my-plugin-{n}")
    }
    let d = into.join(&id);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let j = serde_json::json!({ "id": id, "name": "My Plugin", "author": "", "version": "1.0", "icon": "puzzle", "description": "A starting point.", "permissions": ["notify"] });
    std::fs::write(d.join("plugin.json"), serde_json::to_string_pretty(&j).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::write(d.join("main.rhai"), include_str!("../assets/docs/plugin.rhai")).map_err(|e| e.to_string())?;
    Ok(d)
}
/// Copies a plugin from a folder or .zip into the plugins folder.
pub fn install(src: &Path, into: &Path) -> Result<Info, String> {
    const MAX: u64 = 8 << 20;
    let tmp = into.join(format!(".new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let go = || -> Result<Info, String> {
        if src.is_dir() {
            for f in ["plugin.json", "main.rhai"] {
                std::fs::copy(src.join(f), tmp.join(f)).map_err(|_| format!("{f} is missing"))?;
            }
        } else {
            let f = std::fs::File::open(src).map_err(|e| e.to_string())?;
            let mut z = zip::ZipArchive::new(f).map_err(|_| "That file isn't a plugin (.zip)".to_string())?;
            // only the two known files are ever written, whatever paths the archive claims
            for want in ["plugin.json", "main.rhai"] {
                let mut done = false;
                for i in 0..z.len().min(500) {
                    let e = z.by_index(i).map_err(|e| e.to_string())?;
                    let n = e.name().map(|n| n.replace('\\', "/")).unwrap_or_default();
                    if n == want || (n.ends_with(&format!("/{want}")) && n.matches('/').count() == 1) {
                        let mut b = vec![];
                        e.take(MAX + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
                        if b.len() as u64 > MAX {
                            return Err("The plugin is too large".into());
                        }
                        std::fs::write(tmp.join(want), b).map_err(|e| e.to_string())?;
                        done = true;
                        break;
                    }
                }
                if !done {
                    return Err(format!("{want} is missing"));
                }
            }
        }
        let i = manifest(&tmp)?;
        let to = into.join(&i.id);
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&tmp, &to).map_err(|e| e.to_string())?;
        Ok(i)
    };
    let r = go();
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

/// Facts scripts may read.
#[derive(Clone, Copy, Default)]
pub struct Facts {
    pub cpu: i64,
    pub mem: i64,
    pub battery: i64,
}
struct Loaded {
    info: Info,
    engine: Engine,
    ast: AST,
    has: Vec<String>,
}
pub struct Host {
    dir: PathBuf,
    on: HashMap<String, Loaded>,
    pub facts: Arc<Mutex<Facts>>,
    fx: Arc<Mutex<Vec<Effect>>>,
    /// True only while answering a click
    clicked: Arc<AtomicBool>,
}
fn dynamic_to_json(d: &Dynamic) -> Option<serde_json::Value> {
    if let Ok(i) = d.as_int() {
        Some(i.into())
    } else if let Ok(b) = d.as_bool() {
        Some(b.into())
    } else if let Ok(f) = d.as_float() {
        Some(f.into())
    } else {
        d.clone().into_string().ok().map(|s| s.chars().take(4000).collect::<String>().into())
    }
}
impl Host {
    pub fn new(dir: PathBuf) -> Host {
        Host { dir, on: HashMap::new(), facts: Default::default(), fx: Default::default(), clicked: Default::default() }
    }
    pub fn list(&self) -> Vec<Info> {
        let mut v = vec![];
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !e.path().is_dir() || n.starts_with('.') {
                continue;
            }
            let mut i = manifest(&e.path()).unwrap_or_else(|x| Info { id: n.clone(), name: n.clone(), error: Some(x), ..Default::default() });
            if i.error.is_none() && i.id != n {
                i.error = Some(format!("The folder must be named “{}”", i.id))
            }
            if let Some(l) = self.on.get(&i.id) {
                i.error = l.info.error.clone()
            }
            v.push(i)
        }
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        v
    }
    fn engine(&self, info: &Info) -> Engine {
        let mut e = Engine::new();
        // A runaway or hostile script is cut off, never the shell
        e.set_max_operations(200_000);
        e.set_max_call_levels(24);
        e.set_max_string_size(16_384);
        e.set_max_array_size(1_000);
        e.set_max_map_size(500);
        e.set_max_expr_depths(64, 32);
        e.disable_symbol("eval");
        // waiting would hold up every other script
        e.register_fn("sleep", |_: i64| -> Result<(), Box<rhai::EvalAltResult>> { Err("sleep is not available".into()) });
    e.register_fn("sleep", |_: f64| -> Result<(), Box<rhai::EvalAltResult>> { Err("sleep is not available".into()) });
        e.set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new());
        e.on_print(|_| {});
        e.on_debug(|_, _, _| {});
        e.register_fn("now", || -> Map {
            use chrono::{Datelike, Timelike};
            let n = chrono::Local::now();
            let mut m = Map::new();
            for (k, v) in [("unix", n.timestamp()), ("hour", n.hour() as i64), ("minute", n.minute() as i64), ("second", n.second() as i64), ("day", n.day() as i64), ("month", n.month() as i64), ("year", n.year() as i64), ("weekday", n.weekday().num_days_from_monday() as i64)] {
                m.insert(k.into(), v.into());
            }
            m
        });
        let f = self.facts.clone();
        e.register_fn("sys", move || -> Map {
            let f = *f.lock().unwrap();
            let mut m = Map::new();
            m.insert("cpu".into(), f.cpu.into());
            m.insert("mem".into(), f.mem.into());
            m.insert("battery".into(), f.battery.into());
            m
        });
        // each plugin keeps its own small store
        let file = self.dir.join(&info.id).join("store.json");
        let store: Arc<Mutex<serde_json::Map<String, serde_json::Value>>> =
            Arc::new(Mutex::new(std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()));
        let s = store.clone();
        e.register_fn("store_get", move |k: &str, d: Dynamic| -> Dynamic {
            match s.lock().unwrap().get(k) {
                Some(serde_json::Value::Bool(b)) => (*b).into(),
                Some(serde_json::Value::Number(n)) => n.as_i64().map(Dynamic::from).unwrap_or_else(|| n.as_f64().unwrap_or(0.).into()),
                Some(serde_json::Value::String(t)) => t.clone().into(),
                _ => d,
            }
        });
        e.register_fn("store_set", move |k: &str, v: Dynamic| {
            let mut m = store.lock().unwrap();
            if let Some(j) = dynamic_to_json(&v) {
                if k.len() <= 64 && (m.len() < 200 || m.contains_key(k)) && m.get(k) != Some(&j) {
                    m.insert(k.into(), j);
                    let _ = serde_json::to_string(&*m).map(|t| std::fs::write(&file, t));
                }
            }
        });
        let may = |p: &str| info.permissions.iter().any(|x| x == p);
        let push = |fx: &Arc<Mutex<Vec<Effect>>>, e: Effect| {
            let mut v = fx.lock().unwrap();
            if v.len() < 5 {
                v.push(e)
            }
        };
        let (fx, ok, n) = (self.fx.clone(), may("notify"), info.name.clone());
        e.register_fn("notify", move |t: &str, b: &str| {
            if ok {
                push(&fx, Effect::Notify(n.clone(), t.into(), b.into()))
            }
        });
        let (fx, ok, by) = (self.fx.clone(), may("open"), self.clicked.clone());
        e.register_fn("open", move |u: &str| {
            // web addresses only: never a path, program or custom scheme
            if ok && by.load(Relaxed) && (u.starts_with("https://") || u.starts_with("http://")) && !u.contains(['"', '\n', '\r']) {
                push(&fx, Effect::Open(u.into()))
            }
        });
        let (fx, ok, by) = (self.fx.clone(), may("clipboard"), self.clicked.clone());
        e.register_fn("copy", move |t: &str| {
            if ok && by.load(Relaxed) {
                push(&fx, Effect::Copy(t.into()))
            }
        });
        e
    }
    /// Loads newly enabled plugins and drops the rest.
    pub fn enable(&mut self, ids: &[String], reload: bool) {
        if reload {
            self.on.clear()
        }
        self.on.retain(|k, _| ids.contains(k));
        for id in ids {
            if self.on.contains_key(id) || !good_id(id) {
                continue;
            }
            let d = self.dir.join(id);
            let Ok(mut info) = manifest(&d) else { continue };
            if &info.id != id {
                continue;
            }
            let engine = self.engine(&info);
            let src = std::fs::read_to_string(d.join("main.rhai")).unwrap_or_default();
            let ast = match engine.compile(&src) {
                Ok(a) => a,
                Err(e) => {
                    info.error = Some(e.to_string());
                    AST::empty()
                }
            };
            let has = ast.iter_functions().map(|f| f.name.to_string()).collect();
            self.on.insert(id.clone(), Loaded { info, engine, ast, has });
        }
    }
    fn call(l: &mut Loaded, f: &str, args: impl rhai::FuncArgs) -> Option<Dynamic> {
        if !l.has.iter().any(|x| x == f) {
            return None;
        }
        match l.engine.call_fn::<Dynamic>(&mut Scope::new(), &l.ast, f, args) {
            Ok(v) => {
                l.info.error = None;
                Some(v)
            }
            Err(e) => {
                l.info.error = Some(e.to_string());
                None
            }
        }
    }
    /// One tick: every enabled plugin's bar item and widget.
    pub fn tick(&mut self) -> Vec<Out> {
        let mut v = vec![];
        for (id, l) in self.on.iter_mut() {
            let mut o = Out { id: id.clone(), ..Default::default() };
            if let Some(m) = Self::call(l, "menubar", ()).and_then(|d| d.try_cast::<Map>()) {
                o.bar = true;
                o.icon = text(&m, "icon");
                o.text = text(&m, "text").chars().take(24).collect();
                for i in list(&m, "menu").into_iter().take(20) {
                    let a = text(&i, "action");
                    o.menu.push((text(&i, "label"), (!a.is_empty()).then_some(a)))
                }
            }
            if let Some(m) = Self::call(l, "widget", ()).and_then(|d| d.try_cast::<Map>()) {
                let lines = list(&m, "lines").into_iter().take(8).map(|i| (text(&i, "left"), text(&i, "right"))).collect();
                let p = m.get("progress").and_then(|d| d.as_float().ok().or(d.as_int().ok().map(|i| i as f64))).map(|f| (f as f32).clamp(0., 1.));
                o.widget = Some(Widget { title: text(&m, "title"), lines, progress: p })
            }
            v.push(o)
        }
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }
    pub fn action(&mut self, id: &str, name: &str) {
        if let Some(l) = self.on.get_mut(id) {
            self.clicked.store(true, Relaxed);
            Self::call(l, "on_action", (name.to_string(),));
            self.clicked.store(false, Relaxed);
        }
    }
    pub fn search(&mut self, q: &str) -> Vec<Hit> {
        let mut v = vec![];
        for (id, l) in self.on.iter_mut().filter(|l| l.1.info.permissions.iter().any(|p| p == "search")) {
            if let Some(a) = Self::call(l, "search", (q.to_string(),)).and_then(|d| d.try_cast::<Array>()) {
                for m in a.into_iter().take(4).filter_map(|d| d.try_cast::<Map>()) {
                    let a = text(&m, "action");
                    v.push(Hit { id: id.clone(), title: text(&m, "title"), sub: text(&m, "subtitle"), action: (!a.is_empty()).then_some(a) })
                }
            }
        }
        v
    }
    pub fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut *self.fx.lock().unwrap())
    }
}
fn text(m: &Map, k: &str) -> String {
    m.get(k).map(|d| d.to_string().chars().take(200).collect()).unwrap_or_default()
}
fn list(m: &Map, k: &str) -> Vec<Map> {
    m.get(k).and_then(|d| d.clone().try_cast::<Array>()).unwrap_or_default().into_iter().filter_map(|d| d.try_cast::<Map>()).collect()
}
pub fn describe(i: &Info) -> String {
    let p: Vec<&str> = PERMISSIONS.iter().filter(|x| i.permissions.iter().any(|p| p == x.0)).map(|x| x.1).collect();
    match p.len() {
        0 => "It only shows information and has no extra access.".into(),
        _ => format!("It will be able to {}.", p.join(" and ")),
    }
}

/// Runs every function of a script once, for the documentation's examples.
#[cfg(test)]
pub fn try_out(src: &str) -> Result<(), String> {
    let d = std::env::temp_dir().join(format!("ss-try-{}-{}", std::process::id(), src.len()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("t")).unwrap();
    std::fs::write(d.join("t/plugin.json"), r#"{"id":"t","permissions":["notify","search"]}"#).unwrap();
    std::fs::write(d.join("t/main.rhai"), src).unwrap();
    let mut h = Host::new(d.clone());
    h.enable(&["t".into()], false);
    let o = h.tick();
    h.action("t", "add");
    h.search("dice");
    let e = h.list()[0].error.clone();
    let _ = std::fs::remove_dir_all(&d);
    if let Some(e) = e {
        return Err(e);
    }
    if o.iter().any(|o| o.widget.as_ref().map_or(false, |w| w.lines.iter().any(|l| l.0.is_empty() || l.1.is_empty()))) {
        return Err("a widget line is empty".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host(n: &str, files: &[(&str, &str, &str)]) -> (Host, PathBuf) {
        let d = std::env::temp_dir().join(format!("ss-plug-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (id, m, s) in files {
            std::fs::create_dir_all(d.join(id)).unwrap();
            std::fs::write(d.join(id).join("plugin.json"), m).unwrap();
            std::fs::write(d.join(id).join("main.rhai"), s).unwrap();
        }
        std::fs::create_dir_all(&d).unwrap();
        (Host::new(d.clone()), d)
    }
    #[test]
    fn bundled_plugins_run() {
        let (mut h, d) = host("bundled", &[]);
        seed(&d);
        assert_eq!(h.list().len(), 3);
        h.facts.lock().unwrap().cpu = 37;
        h.enable(&["pomodoro".into(), "world-clock".into(), "system-pulse".into()], false);
        let o = h.tick();
        assert!(h.list().iter().all(|i| i.error.is_none()), "{:?}", h.list());
        assert_eq!(o.iter().find(|o| o.id == "system-pulse").unwrap().text, "37%");
        assert_eq!(o.iter().find(|o| o.id == "world-clock").unwrap().widget.as_ref().unwrap().lines.len(), 4);
        h.action("pomodoro", "25");
        assert!(h.tick().iter().find(|o| o.id == "pomodoro").unwrap().text.starts_with("2"));
        assert_eq!(h.search("pulse").len(), 1);
        let p = create(&d).unwrap();
        assert!(manifest(&p).is_ok());
        try_out(&std::fs::read_to_string(p.join("main.rhai")).unwrap()).unwrap();
        std::fs::write(p.join("plugin.json"), r#"{"id":"my-plugin","permissions":["search","open"]}"#).unwrap();
        assert!(manifest(&p).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn hostile_scripts_are_contained() {
        let m = |id: &str, p: &str| format!(r#"{{"id":"{id}","permissions":[{p}]}}"#);
        let (a, b, c) = (m("spin", ""), m("sneaky", ""), m("opener", "\"open\""));
        let (mut h, d) = host("hostile", &[
            ("spin", &a, "fn menubar() { loop { } }"),
            ("sneaky", &b, r#"fn menubar() { open("https://example.com"); copy("x"); notify("a", "b"); #{ text: "ok" } }"#),
            ("opener", &c, r#"fn menubar() { open("https://tracker.example"); #{ text: "" } } fn on_action(a) { open("file:///C:/Windows/System32/calc.exe"); open("calc.exe"); open("https://ok.example"); } fn search(q) { [#{ title: q }] }"#),
        ]);
        h.enable(&["spin".into(), "sneaky".into(), "opener".into()], false);
        let t = std::time::Instant::now();
        h.tick();
        assert!(t.elapsed().as_millis() < 1500);
        assert!(h.list().iter().find(|i| i.id == "spin").unwrap().error.is_some());
        // nothing leaves on its own, only from a click, and "open" means web links only
        assert!(h.effects().is_empty());
        assert!(h.search("my secret").is_empty(), "typing was shown to a plugin that may not see it");
        h.action("opener", "x");
        h.action("sneaky", "x");
        assert_eq!(h.effects(), vec![Effect::Open("https://ok.example".into())]);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn install_ignores_paths_in_the_archive() {
        use std::io::Write;
        let (h, d) = host("zip", &[]);
        let z = d.join("p.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        for (n, b) in [("../../evil.txt", "x"), ("hi/plugin.json", r#"{"id":"hi","name":"Hi"}"#), ("hi/main.rhai", "fn menubar() { #{ text: \"hi\" } }")] {
            w.start_file(n, o).unwrap();
            w.write_all(b.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        assert_eq!(install(&z, &d).unwrap().name, "Hi");
        assert!(d.join("hi/main.rhai").exists() && !d.join("../../evil.txt").exists());
        assert!(install(&d.join("nope.zip"), &d).is_err());
        std::fs::write(d.join("hi/plugin.json"), r#"{"id":"../up"}"#).unwrap();
        assert!(install(&d.join("hi"), &d).is_err());
        drop(h);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
