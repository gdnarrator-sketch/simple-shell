//! SimpleOS Executables: apps that run inside a sealed box and are drawn by the shell.
//!
//! An `.sse` file holds a description, a WebAssembly program and its files. Before the first start the program is
//! turned into machine code for this very computer, by a separate process. From then on it opens at once and runs
//! at about the speed of any other program. It can't see files, the network or other apps. It gets a window, its
//! own small store, and whatever else it asked for and was shown before installing.
use crate::gfx::*;
use crate::ui::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wasmtime::*;

const MAGIC: &[u8; 4] = b"SSE1";
/// Bounds of a file: the description, one part once unpacked, and all of them together.
const HEAD: usize = 64 << 10;
const PART: usize = 32 << 20;
const WHOLE: usize = 64 << 20;
/// Memory of a running app, and how long one picture may take.
const MEMORY: usize = 256 << 20;
const PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 4000 } else { 400 });
/// The first picture may load things.
const START: Duration = Duration::from_millis(if cfg!(test) { 9000 } else { 3000 });
/// Calls into the shell for one picture.
const CALLS: u32 = 60_000;
const STORE: usize = 16 << 20;

/// What an app may ask for, and how that is put to people.
pub const ASKS: [(&str, &str); 4] = [("account", "ask for your Simple name, which you can refuse"), ("notify", "show notifications"), ("copy", "copy text to the clipboard when you click"), ("open", "open web pages when you click")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub about: String,
    /// Size of the window's inside, and the least it needs
    pub size: (f32, f32),
    pub min: (f32, f32),
    pub asks: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Part {
    name: String,
    /// Bytes in the file, and unpacked
    len: usize,
    raw: usize,
    sum: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Head {
    #[serde(flatten)]
    info: Info,
    parts: Vec<Part>,
}
#[derive(Clone, Debug, Default)]
pub struct Package {
    pub info: Info,
    pub parts: BTreeMap<String, Arc<Vec<u8>>>,
    /// Who signed it, if anybody did
    pub by: Option<String>,
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn sum(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}
/// Letters, digits, dots and dashes, so an id is always a safe file name.
pub fn good_id(s: &str) -> bool {
    (3..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-') && s.as_bytes()[0].is_ascii_lowercase() && !s.contains("..") && !s.ends_with('.')
}
impl Info {
    fn check(&mut self) -> Result<(), String> {
        if !good_id(&self.id) {
            return Err("Its id may only have small letters, digits, dots and dashes.".into());
        }
        let short = |s: &str, n: usize| s.chars().count() <= n && !s.chars().any(|c| c.is_control());
        if self.name.trim().is_empty() || !short(&self.name, 40) || !short(&self.version, 20) || !short(&self.author, 60) || self.about.chars().count() > 600 {
            return Err("Its name or description is missing or too long.".into());
        }
        if let Some(a) = self.asks.iter().find(|a| !ASKS.iter().any(|x| x.0 == a.as_str())) {
            return Err(format!("It asks for “{}”, which this version doesn't know. A newer SimpleOS may be needed.", fit(a, F(13., REG), 200., false)));
        }
        let ok = |v: f32, lo: f32, hi: f32, or: f32| if v.is_finite() && v > 0. { v.clamp(lo, hi) } else { or };
        self.size = (ok(self.size.0, 200., 1600., 480.), ok(self.size.1, 160., 1000., 360.));
        self.min = (ok(self.min.0, 160., self.size.0, 200f32.min(self.size.0)), ok(self.min.1, 120., self.size.1, 160f32.min(self.size.1)));
        Ok(())
    }
}
impl Package {
    pub fn read(d: &[u8]) -> Result<Package, String> {
        let bad = || "This isn't an app for SimpleOS, or it is damaged.".to_string();
        if d.len() < 104 || &d[..4] != MAGIC {
            return Err(bad());
        }
        let n = u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
        if n > HEAD || 104 + n > d.len() {
            return Err(bad());
        }
        let (key, sig, head) = (&d[8..40], &d[40..104], &d[104..104 + n]);
        let by = if key.iter().all(|b| *b == 0) {
            // not signed: a checksum, so at least damage is noticed
            if sig[..32] != Sha256::digest(head)[..] {
                return Err(bad());
            }
            None
        } else {
            use k256::schnorr::{signature::hazmat::PrehashVerifier, Signature, VerifyingKey};
            let ok = VerifyingKey::from_bytes(key).ok().zip(Signature::try_from(sig).ok()).is_some_and(|(k, s)| k.verify_prehash(&Sha256::digest(head), &s).is_ok());
            if !ok {
                return Err("Its signature doesn't match. Somebody changed this app after it was made.".into());
            }
            Some(hex(key))
        };
        let mut h: Head = serde_json::from_slice(head).map_err(|_| bad())?;
        h.info.check()?;
        let (mut at, mut all, mut parts) = (104 + n, 0usize, BTreeMap::new());
        if h.parts.len() > 512 {
            return Err(bad());
        }
        for p in &h.parts {
            all = all.saturating_add(p.raw);
            if p.raw > PART || all > WHOLE || p.name.len() > 120 || p.len > d.len() - at {
                return Err("It is larger than apps may be.".into());
            }
            let mut b = Vec::new();
            flate2::read::DeflateDecoder::new(&d[at..at + p.len]).take(p.raw as u64 + 1).read_to_end(&mut b).map_err(|_| bad())?;
            if b.len() != p.raw || sum(&b) != p.sum {
                return Err(bad());
            }
            at += p.len;
            parts.insert(p.name.clone(), Arc::new(b));
        }
        if at != d.len() || !parts.get("app.wasm").is_some_and(|w| w.starts_with(b"\0asm")) {
            return Err(bad());
        }
        Ok(Package { info: h.info, parts, by })
    }
    /// Puts the file together. With a secret key it is signed.
    pub fn write(&self, key: Option<&[u8; 32]>) -> Result<Vec<u8>, String> {
        let mut h = Head { info: self.info.clone(), parts: vec![] };
        h.info.check()?;
        let mut body = vec![];
        for (n, b) in &self.parts {
            let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::best());
            z.write_all(b).and_then(|_| z.finish()).map(|z| {
                h.parts.push(Part { name: n.clone(), len: z.len(), raw: b.len(), sum: sum(b) });
                body.extend(z)
            }).map_err(|e| e.to_string())?
        }
        let head = serde_json::to_vec(&h).map_err(|e| e.to_string())?;
        let mut out = MAGIC.to_vec();
        out.extend((head.len() as u32).to_le_bytes());
        match key {
            Some(k) => {
                use k256::schnorr::{signature::hazmat::PrehashSigner, Signature, SigningKey};
                let k = SigningKey::from_bytes(k).map_err(|_| "The key can't be used.")?;
                let s: Signature = k.sign_prehash(&Sha256::digest(&head)).map_err(|e| e.to_string())?;
                out.extend(k.verifying_key().to_bytes());
                out.extend(s.to_bytes())
            }
            None => {
                out.extend([0; 32]);
                out.extend(Sha256::digest(&head));
                out.extend([0; 32])
            }
        }
        out.extend(head);
        out.extend(body);
        Package::read(&out)?;
        Ok(out)
    }
}

// ---------------------------------------------------------------- machine code

fn config() -> Config {
    let mut c = Config::new();
    c.epoch_interruption(true).max_wasm_stack(256 << 10).memory_init_cow(true).wasm_backtrace_max_frames(None);
    c
}
pub(crate) fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| Engine::new(&config()).expect("the app engine"))
}
/// The alarm clock that ends an app's turn. It sleeps unless an app is running.
struct Watch {
    till: Mutex<Option<Instant>>,
    bell: Condvar,
}
fn watch() -> &'static Watch {
    static W: OnceLock<&'static Watch> = OnceLock::new();
    W.get_or_init(|| {
        let w: &'static Watch = Box::leak(Box::new(Watch { till: Mutex::new(None), bell: Condvar::new() }));
        std::thread::Builder::new().name("sse-watch".into()).stack_size(64 << 10).spawn(move || {
            let mut g = w.till.lock().unwrap();
            loop {
                g = match *g {
                    None => w.bell.wait(g).unwrap(),
                    Some(t) => {
                        let now = Instant::now();
                        if now >= t {
                            engine().increment_epoch();
                            *g = None;
                            g
                        } else {
                            w.bell.wait_timeout(g, t - now).unwrap().0
                        }
                    }
                }
            }
        }).expect("a thread");
        w
    })
}
pub(crate) fn within<T>(d: Duration, f: impl FnOnce() -> T) -> T {
    // one at a time, or one app would push back the end of another's turn
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let w = watch();
    *w.till.lock().unwrap() = Some(Instant::now() + d);
    w.bell.notify_one();
    let t = f();
    *w.till.lock().unwrap() = None;
    t
}
/// Turns a program into machine code. Runs in a process of its own, because the program may come from anybody.
pub fn compile(from: &Path, to: &Path) -> Result<(), String> {
    let b = std::fs::read(from).map_err(|e| e.to_string())?;
    let code = engine().precompile_module(&b).map_err(|e| e.to_string())?;
    let t = to.with_extension("part");
    std::fs::write(&t, code).and_then(|_| std::fs::rename(&t, to)).map_err(|e| e.to_string())
}
/// `--sse-prepare <program> <machine code>`: true if that is what this process was started for.
pub fn chore(a: &[String]) -> Option<i32> {
    if let Some(n) = a.iter().position(|x| x == "--sse-pack") {
        let r = a.get(n + 1).zip(a.get(n + 2)).zip(a.get(n + 3)).ok_or("--sse-pack <app.json> <app.wasm> <out.sse> [more files]".to_string()).and_then(|((j, w), o)| pack(Path::new(j), Path::new(w), Path::new(o), &a[n + 4..]));
        return Some(match r {
            Ok(n) => {
                println!("{n} bytes");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }
    let n = a.iter().position(|x| x == "--sse-prepare")?;
    let (from, to) = (a.get(n + 1)?, a.get(n + 2)?);
    Some(compile(Path::new(from), Path::new(to)).is_err() as i32)
}
/// Makes an `.sse` file out of a description, a program and other files.
fn pack(info: &Path, wasm: &Path, out: &Path, more: &[String]) -> Result<usize, String> {
    let get = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut p = Package { info: serde_json::from_slice(&get(info)?).map_err(|e| format!("{}: {e}", info.display()))?, ..Default::default() };
    p.parts.insert("app.wasm".into(), Arc::new(get(wasm)?));
    for m in more {
        let f = Path::new(m);
        p.parts.insert(f.file_name().and_then(|n| n.to_str()).ok_or("A file has an odd name.")?.into(), Arc::new(get(f)?));
    }
    let b = p.write(None)?;
    std::fs::write(out, &b).map_err(|e| e.to_string())?;
    Ok(b.len())
}
fn shelf() -> PathBuf {
    crate::config::dir().join("cache").join("apps")
}
/// Throws away machine code that belonged to an earlier version.
pub fn tidy() {
    for e in std::fs::read_dir(shelf()).into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().ends_with(concat!("-", env!("CARGO_PKG_VERSION"), ".code")) && e.metadata().is_ok_and(|m| m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(3600))) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
/// Whether an app has been made ready before, by this version.
pub fn prepared(p: &Package) -> bool {
    p.parts.get("app.wasm").is_some_and(|w| shelf().join(format!("{}-{}.code", &sum(w)[..32], env!("CARGO_PKG_VERSION"))).exists())
}
/// The machine code of a program, made now if it isn't there yet.
fn ready(wasm: &[u8]) -> Result<PathBuf, String> {
    let d = shelf();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let n = format!("{}-{}", &sum(wasm)[..32], env!("CARGO_PKG_VERSION"));
    let to = d.join(format!("{n}.code"));
    if to.exists() {
        return Ok(to);
    }
    let from = d.join(format!("{n}.{}.wasm", std::process::id()));
    std::fs::write(&from, wasm).map_err(|e| e.to_string())?;
    let r = if ASIDE.load(Relaxed) {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut c = std::process::Command::new(me);
        c.arg("--sse-prepare").arg(&from).arg(&to);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x4000);
        match c.spawn() {
            Ok(mut p) => {
                let t = Instant::now();
                loop {
                    match p.try_wait() {
                        Ok(Some(s)) if s.success() => break Ok(()),
                        Ok(Some(_)) | Err(_) => break Err("This app couldn't be made ready. It may be damaged.".to_string()),
                        Ok(None) if t.elapsed() > Duration::from_secs(60 + (wasm.len() >> 20) as u64 * 25) => {
                            let _ = p.kill();
                            let _ = p.wait();
                            break Err("This app took too long to get ready.".into());
                        }
                        Ok(None) => std::thread::sleep(Duration::from_millis(4)),
                    }
                }
            }
            Err(e) => Err(e.to_string()),
        }
    } else {
        compile(&from, &to)
    };
    let _ = std::fs::remove_file(&from);
    r.map(|_| to)
}
/// Whether programs are made ready in a process of their own. Off only for tests and pictures.
pub static ASIDE: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------- a running app

/// Something an app asked the shell to do, already checked against what it may.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Notify(String, String),
    Copy(String),
    Open(String),
    Title(String),
    /// Would like to know the account's name
    SignIn,
}
struct Host {
    limits: StoreLimits,
    /// The window being drawn. Only set while the app has its turn.
    ui: *mut Ui<'static>,
    /// What the person really does. Set as long as `ui` is
    real: Option<&'static Input>,
    /// Where the app's part of the window begins
    at: (f32, f32),
    salt: u64,
    may: Vec<String>,
    parts: BTreeMap<String, Arc<Vec<u8>>>,
    pics: BTreeMap<String, Option<Arc<Pixmap>>>,
    calls: u32,
    /// How much glass is in this picture so far, in points times points
    glass: f32,
    /// Something lies above everything else and wants all clicks: in the last picture, in this one, and whether it is being drawn now
    modal: (bool, bool, bool),
    /// How large what comes up is at the moment, and around where
    risen: Vec<(f32, f32, f32)>,
    open: Vec<u8>,
    /// Something was clicked during this picture, so copying and opening are allowed
    clicked: bool,
    wishes: Vec<Wish>,
    /// Name with number, and an id only this app gets, once somebody agreed
    who: String,
    home: PathBuf,
    /// Seconds until the next picture, if it asked for one
    again: Option<f32>,
}
type Call<'a> = Caller<'a, Host>;
fn n(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-30_000., 30_000.) } else { 0. }
}
/// Heights of lists may be larger than anything on a screen.
fn long(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0., 4e6) } else { 0. }
}
fn ink(c: u32) -> Col {
    Col((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}
fn face(size: f32, w: u32) -> F {
    F(n(size).clamp(6., 200.), match w { 0..=349 => LIGHT, 350..=449 => REG, 450..=549 => MED, 550..=649 => SEMI, _ => BOLD })
}
fn area(c: &Call, x: f32, y: f32, w: f32, h: f32) -> R {
    let a = c.data().at;
    r(n(x) + a.0, n(y) + a.1, n(w).clamp(0., 8000.), n(h).clamp(0., 8000.))
}
/// The window, for one call. An app that calls without end loses its turn.
fn ui<'a>(c: &mut Call<'_>) -> Result<&'a mut Ui<'static>> {
    let h = c.data_mut();
    h.calls += 1;
    if h.calls > CALLS {
        bail!("too many calls for one picture")
    }
    // SAFETY: `App::draw` sets the pointer for exactly as long as it holds the `Ui` itself and does nothing with it
    // meanwhile, and every call uses its own borrow only until it returns.
    let u = unsafe { h.ui.as_mut() }.ok_or_else(|| format_err!("drawing is only possible while a picture is made"))?;
    // what lies under something that came up can't be clicked
    static NOBODY: OnceLock<Input> = OnceLock::new();
    u.i = if h.modal.0 && !h.modal.2 { NOBODY.get_or_init(Input::default) } else { h.real.ok_or_else(|| format_err!("nobody is there"))? };
    Ok(u)
}
fn memory(c: &mut Call<'_>) -> Result<Memory> {
    c.get_export("memory").and_then(|e| e.into_memory()).ok_or_else(|| format_err!("no memory"))
}
fn bytes(c: &mut Call<'_>, p: u32, l: u32, most: usize) -> Result<Vec<u8>> {
    if l as usize > most {
        bail!("too much at once")
    }
    let m = memory(c)?;
    m.data(&*c).get(p as usize..(p as usize).saturating_add(l as usize)).map(|b| b.to_vec()).ok_or_else(|| format_err!("outside of memory"))
}
fn text(c: &mut Call<'_>, p: u32, l: u32) -> Result<String> {
    bytes(c, p, l, 16 << 10).map(|b| String::from_utf8_lossy(&b).chars().filter(|c| !c.is_control() || *c == '\n').collect())
}
/// Writes as much as fits and says how long all of it is.
fn give(c: &mut Call<'_>, b: &[u8], p: u32, room: u32) -> Result<u32> {
    let m = memory(c)?;
    let k = b.len().min(room as usize);
    m.write(&mut *c, p as usize, &b[..k])?;
    Ok(b.len() as u32)
}
fn drawer(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}
fn linker() -> Result<Linker<Host>> {
    let mut l: Linker<Host> = Linker::new(engine());
    const M: &str = "sse";
    // ---- drawing
    l.func_wrap(M, "color", |mut c: Call, k: u32| -> Result<u32> {
        let t = &ui(&mut c)?.cx.th;
        let q = match k { 0 => t.text, 1 => t.text2, 2 => t.text3, 3 => t.accent, 4 => t.win, 5 => t.pane, 6 => t.group, 7 => t.sep, 8 => t.hover, 9 => t.sel_dim, 10 => t.toolbar, _ => t.text };
        Ok(u32::from_be_bytes([q.0, q.1, q.2, q.3]))
    })?;
    l.func_wrap(M, "dark", |mut c: Call| -> Result<u32> { Ok(ui(&mut c)?.cx.th.dark as u32) })?;
    l.func_wrap(M, "corner", |mut c: Call| -> Result<f32> { Ok(ui(&mut c)?.cx.th.ctl_r.min(40.)) })?;
    l.func_wrap(M, "rect", |mut c: Call, x: f32, y: f32, w: f32, h: f32, rad: f32, col: u32| -> Result<()> {
        let q = area(&c, x, y, w, h);
        Ok(ui(&mut c)?.c.rr(q, n(rad).clamp(0., q.w.min(q.h) / 2.), ink(col)))
    })?;
    l.func_wrap(M, "shade", |mut c: Call, x: f32, y: f32, w: f32, h: f32, rad: f32, a: u32, b: u32| -> Result<()> {
        let q = area(&c, x, y, w, h);
        Ok(ui(&mut c)?.c.rr_grad(q, n(rad).clamp(0., q.w.min(q.h) / 2.), ink(a), ink(b), false))
    })?;
    l.func_wrap(M, "outline", |mut c: Call, x: f32, y: f32, w: f32, h: f32, rad: f32, wd: f32, col: u32| -> Result<()> {
        let q = area(&c, x, y, w, h);
        Ok(ui(&mut c)?.c.stroke(q, n(rad).clamp(0., q.w.min(q.h) / 2.), n(wd).clamp(0.2, 60.), ink(col)))
    })?;
    l.func_wrap(M, "circle", |mut c: Call, x: f32, y: f32, rad: f32, col: u32| -> Result<()> {
        let q = area(&c, x, y, 0., 0.);
        Ok(ui(&mut c)?.c.circle(q.x, q.y, n(rad).clamp(0., 4000.), ink(col)))
    })?;
    l.func_wrap(M, "arc", |mut c: Call, x: f32, y: f32, rad: f32, a: f32, b: f32, wd: f32, col: u32| -> Result<()> {
        let q = area(&c, x, y, 0., 0.);
        Ok(ui(&mut c)?.c.arc(q.x, q.y, n(rad).clamp(0.5, 4000.), n(a).clamp(-20., 20.), n(b).clamp(-20., 20.), n(wd).clamp(0.2, 200.), ink(col)))
    })?;
    fn points(c: &mut Call<'_>, p: u32, k: u32) -> Result<Vec<(f32, f32)>> {
        let b = bytes(c, p, k.saturating_mul(8), 8 * 4096)?;
        let a = c.data().at;
        Ok(b.chunks_exact(8).map(|b| (n(f32::from_le_bytes(b[..4].try_into().unwrap())) + a.0, n(f32::from_le_bytes(b[4..].try_into().unwrap())) + a.1)).collect())
    }
    l.func_wrap(M, "line", |mut c: Call, p: u32, k: u32, wd: f32, col: u32| -> Result<()> {
        let q = points(&mut c, p, k)?;
        Ok(if q.len() > 1 { ui(&mut c)?.c.line(&q, n(wd).clamp(0.2, 200.), ink(col)) })
    })?;
    l.func_wrap(M, "shape", |mut c: Call, p: u32, k: u32, col: u32| -> Result<()> {
        let q = points(&mut c, p, k)?;
        Ok(if q.len() > 2 { ui(&mut c)?.c.poly(&q, ink(col)) })
    })?;
    l.func_wrap(M, "text", |mut c: Call, p: u32, k: u32, x: f32, y: f32, w: f32, h: f32, size: f32, wt: u32, col: u32, al: u32| -> Result<f32> {
        let (s, q, f) = (text(&mut c, p, k)?, area(&c, x, y, w, h), face(size, wt));
        let u = ui(&mut c)?;
        let s = fit(&s.replace('\n', " "), f, q.w.max(1.), false);
        Ok(crate::tongue::plain(|| u.c.text(q, &s, f, ink(col), match al { 1 => Al::C, 2 => Al::Rt, _ => Al::L })))
    })?;
    l.func_wrap(M, "para", |mut c: Call, p: u32, k: u32, x: f32, y: f32, w: f32, h: f32, size: f32, wt: u32, col: u32| -> Result<f32> {
        let (s, q, f) = (text(&mut c, p, k)?, area(&c, x, y, w, h), face(size, wt));
        let lh = f.0 * 1.38;
        Ok(ui(&mut c)?.c.para(q, &s, f, ink(col), lh, ((q.h / lh).max(1.) as usize).min(400), Al::L))
    })?;
    l.func_wrap(M, "measure", |mut c: Call, p: u32, k: u32, size: f32, wt: u32| -> Result<f32> {
        let s = text(&mut c, p, k)?;
        ui(&mut c)?;
        Ok(crate::gfx::raw_measure(&s, face(size, wt)))
    })?;
    l.func_wrap(M, "symbol", |mut c: Call, p: u32, k: u32, x: f32, y: f32, size: f32, wd: f32, col: u32| -> Result<()> {
        let (s, q) = (text(&mut c, p, k)?, area(&c, x, y, 0., 0.));
        let u = ui(&mut c)?;
        Ok(if has_sym(&s) { u.c.sym_w(&s, q.x, q.y, n(size).clamp(4., 400.), ink(col), n(wd).clamp(0.4, 6.)) })
    })?;
    l.func_wrap(M, "picture", |mut c: Call, p: u32, k: u32, x: f32, y: f32, w: f32, h: f32, rad: f32| -> Result<u32> {
        let (s, q) = (text(&mut c, p, k)?, area(&c, x, y, w, h));
        let d = c.data_mut();
        let pic = match d.pics.get(&s) {
            Some(p) => p.clone(),
            None => {
                let p = d.parts.get(&s).and_then(|b| decode(b, 2048)).map(Arc::new);
                d.pics.insert(s, p.clone());
                p
            }
        };
        let u = ui(&mut c)?;
        Ok(match pic {
            Some(p) => {
                u.c.cover(&*p, q, n(rad).clamp(0., q.w.min(q.h) / 2.));
                1
            }
            None => 0,
        })
    })?;
    l.func_wrap(M, "clip", |mut c: Call, x: f32, y: f32, w: f32, h: f32| -> Result<()> {
        let q = area(&c, x, y, w, h);
        ui(&mut c)?.clip_push(q);
        if c.data().open.len() > 32 {
            bail!("too many areas inside each other")
        }
        c.data_mut().open.push(0);
        Ok(())
    })?;
    l.func_wrap(M, "unclip", |mut c: Call| -> Result<()> {
        if c.data_mut().open.last() == Some(&0) {
            c.data_mut().open.pop();
            ui(&mut c)?.clip_pop()
        }
        Ok(())
    })?;
    // ---- controls
    fn id(c: &Call, k: u32) -> u64 {
        (c.data().salt ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1
    }
    fn hit(c: &mut Call<'_>, yes: bool) -> u32 {
        c.data_mut().clicked |= yes;
        yes as u32
    }
    l.func_wrap(M, "button", |mut c: Call, k: u32, p: u32, len: u32, x: f32, y: f32, w: f32, h: f32, main: u32| -> Result<u32> {
        let (s, q, k) = (text(&mut c, p, len)?, area(&c, x, y, w, h), id(&c, k));
        let y = ui(&mut c)?.button(k, q, &s, main != 0);
        Ok(hit(&mut c, y))
    })?;
    l.func_wrap(M, "tool", |mut c: Call, k: u32, p: u32, len: u32, x: f32, y: f32, w: f32, h: f32, on: u32| -> Result<u32> {
        let (s, q, k) = (text(&mut c, p, len)?, area(&c, x, y, w, h), id(&c, k));
        let s = if has_sym(&s) { s } else { "circle".into() };
        let y = ui(&mut c)?.tool(k, q, &s, on != 0, false).clicked;
        Ok(hit(&mut c, y))
    })?;
    l.func_wrap(M, "toggle", |mut c: Call, k: u32, x: f32, y: f32, on: u32| -> Result<u32> {
        let (q, k) = (area(&c, x, y, 0., 0.), id(&c, k));
        let y = ui(&mut c)?.toggle(k, q.x, q.y, on != 0);
        Ok(hit(&mut c, y))
    })?;
    l.func_wrap(M, "slider", |mut c: Call, k: u32, x: f32, y: f32, w: f32, h: f32, v: f32| -> Result<f32> {
        let (q, k) = (area(&c, x, y, w.max(8.), h), id(&c, k));
        let mut v = n(v).clamp(0., 1.);
        ui(&mut c)?.slider(k, q, &mut v);
        Ok(v)
    })?;
    // the text stands in the app's memory: `p` with room for `room` bytes, `len` of them used. Gives back the new
    // length, plus 1 << 30 after Enter.
    l.func_wrap(M, "field", |mut c: Call, k: u32, p: u32, len: u32, room: u32, hp: u32, hl: u32, x: f32, y: f32, w: f32, h: f32, size: f32| -> Result<u32> {
        let (mut s, hint, q, k) = (text(&mut c, p, len)?, text(&mut c, hp, hl)?, area(&c, x, y, w, h), id(&c, k));
        let (new, enter) = ui(&mut c)?.field(k, q, &mut s, &hint, face(size, 400), false);
        if new {
            while s.len() > room as usize {
                s.pop();
            }
            give(&mut c, s.as_bytes(), p, room)?;
        }
        Ok(s.len() as u32 | if enter { 1 << 30 } else { 0 })
    })?;
    // bit 0 clicked, 1 over it, 2 held, 3 double, 4 right
    l.func_wrap(M, "area", |mut c: Call, k: u32, x: f32, y: f32, w: f32, h: f32| -> Result<u32> {
        let (q, k) = (area(&c, x, y, w, h), id(&c, k));
        let e = ui(&mut c)?.click(k, q);
        hit(&mut c, e.clicked);
        Ok(e.clicked as u32 | (e.hover as u32) << 1 | (e.held as u32) << 2 | (e.dbl as u32) << 3 | (e.right as u32) << 4)
    })?;
    l.func_wrap(M, "scroll", |mut c: Call, k: u32, x: f32, y: f32, w: f32, h: f32, tall: f32| -> Result<f32> {
        let (q, k) = (area(&c, x, y, w, h), id(&c, k));
        let o = ui(&mut c)?.scroll_begin(k, q, long(tall));
        if c.data().open.len() > 32 {
            bail!("too many areas inside each other")
        }
        c.data_mut().open.push(1);
        Ok(o)
    })?;
    l.func_wrap(M, "unscroll", |mut c: Call, k: u32, x: f32, y: f32, w: f32, h: f32, tall: f32| -> Result<()> {
        if c.data_mut().open.last() == Some(&1) {
            let (q, k) = (area(&c, x, y, w, h), id(&c, k));
            c.data_mut().open.pop();
            ui(&mut c)?.scroll_end(k, q, long(tall))
        }
        Ok(())
    })?;
    l.func_wrap(M, "ease", |mut c: Call, k: u32, to: f32, rate: f32| -> Result<f32> {
        let k = id(&c, k) ^ 2;
        Ok(ui(&mut c)?.anim(k, n(to), n(rate).clamp(0.1, 200.)))
    })?;
    // ---- glass. The app says where it lies and never learns what is behind it
    /// Whether there is room for one more piece: four windows full of it are plenty, and keep the shell quick.
    fn room_for(c: &mut Call<'_>, q: R) -> bool {
        let d = c.data_mut();
        d.glass += (q.w + 2. * 20.) * (q.h + 2. * 20.);
        d.glass < 6_000_000.
    }
    l.func_wrap(M, "glass", |mut c: Call, x: f32, y: f32, w: f32, h: f32, rad: f32, kind: u32, tint: u32, held: f32| -> Result<()> {
        let q = area(&c, x, y, w, h);
        let ok = room_for(&mut c, q);
        let u = ui(&mut c)?;
        if q.w < 1. || q.h < 1. { return Ok(()) }
        let rad = n(rad).clamp(0., q.w.min(q.h) / 2.);
        Ok(if ok { u.glass(q, rad, kind.min(3), ink(tint), n(held).clamp(0., 1.)) } else { u.c.rr(q, rad, u.cx.th.pane) })
    })?;
    l.func_wrap(M, "glass_ink", |mut c: Call, kind: u32| -> Result<u32> {
        let k = ui(&mut c)?.on_glass(kind);
        Ok(u32::from_be_bytes([k.0, k.1, k.2, k.3]))
    })?;
    // `how`: bit 0 the main one, bit 1 a symbol instead of words, from bit 2 on the kind of glass
    l.func_wrap(M, "glass_button", |mut c: Call, k: u32, p: u32, len: u32, x: f32, y: f32, w: f32, h: f32, how: u32| -> Result<u32> {
        let (s, q, k) = (text(&mut c, p, len)?, area(&c, x, y, w, h), id(&c, k));
        let (sym, ok) = (how & 2 != 0, room_for(&mut c, q));
        let s = if sym && !has_sym(&s) { "circle".into() } else { s };
        if q.w < 1. || q.h < 1. { return Ok(0) }
        let u = ui(&mut c)?;
        let y = if ok { u.glass_button(k, q, &s, sym, (how >> 2).min(3), how & 1 != 0).clicked } else if sym { u.tool(k, q, &s, false, false).clicked } else { u.button(k, q, &s, how & 1 != 0) };
        Ok(hit(&mut c, y))
    })?;
    // something that comes up above everything else, as questions do on a Mac. Gives back how far it is, 0 when it isn't there
    l.func_wrap(M, "rise", |mut c: Call, k: u32, open: u32, x: f32, y: f32, w: f32, h: f32| -> Result<f32> {
        let (q, k) = (area(&c, x, y, w, h), id(&c, k) ^ 4);
        let d = c.data_mut();
        if open != 0 { (d.modal.1, d.modal.2) = (true, true) }
        if d.open.len() > 32 { bail!("too many areas inside each other") }
        let u = ui(&mut c)?;
        if open == 0 { u.m.anim.insert(k, 0.); return Ok(0.) }
        let f = { let e = u.m.anim.entry(k).or_insert(0.); *e = (*e + u.dt / crate::views::window::POP).min(1.); *e };
        if f < 1. { u.m.animating = true }
        let (z, a) = if u.cx.th.liquid && !u.cx.cfg.lite { crate::views::window::pop(f) } else { (1., (f * 2.).min(1.)) };
        let z = if u.cx.cfg.calm() { 1. } else { z };
        u.c.push(q.inset(-50.), a);
        let d = c.data_mut();
        d.risen.push((z, q.cx(), q.cy()));
        d.open.push(2);
        Ok(f)
    })?;
    l.func_wrap(M, "settle", |mut c: Call| -> Result<()> {
        if c.data_mut().open.last() == Some(&2) {
            c.data_mut().open.pop();
            let (z, x, y) = c.data_mut().risen.pop().unwrap_or((1., 0., 0.));
            let u = ui(&mut c)?;
            if (z - 1.).abs() < 0.0005 { u.c.pop() } else { u.c.pop_scaled(z, x, y) }
            c.data_mut().modal.2 = false
        }
        Ok(())
    })?;
    // ---- what the person does
    l.func_wrap(M, "pointer", |mut c: Call, y: u32| -> Result<f32> {
        let (a, u) = (c.data().at, ui(&mut c)?);
        Ok(if y == 0 { u.i.mouse.0 - a.0 } else { u.i.mouse.1 - a.1 })
    })?;
    // 0 held, 1 pressed, 2 let go, 3 over the window, 4 Shift, 5 the window has the keyboard
    l.func_wrap(M, "state", |mut c: Call, k: u32| -> Result<u32> {
        let i = ui(&mut c)?.i;
        Ok(match k { 0 => i.down, 1 => i.pressed, 2 => i.released, 3 => i.inside, 4 => i.shift, _ => i.focused } as u32)
    })?;
    l.func_wrap(M, "wheel", |mut c: Call| -> Result<f32> { Ok(ui(&mut c)?.i.wheel) })?;
    l.func_wrap(M, "key", |mut c: Call, k: u32| -> Result<u32> {
        let u = ui(&mut c)?;
        let k = match k {
            0 => Key::Up, 1 => Key::Down, 2 => Key::Left, 3 => Key::Right, 4 => Key::Enter, 5 => Key::Esc, 6 => Key::Tab, 7 => Key::Back, 8 => Key::Del, 9 => Key::Home, 10 => Key::End, 11 => Key::PgUp, 12 => Key::PgDn,
            k => match char::from_u32(k.saturating_sub(100)) { Some(l @ 'a'..='z') if !"qw".contains(l) => Key::Cmd(l), _ => return Ok(0) },
        };
        Ok((u.i.focused && u.i.keys.contains(&k)) as u32)
    })?;
    l.func_wrap(M, "typed", |mut c: Call, p: u32, room: u32| -> Result<u32> {
        let u = ui(&mut c)?;
        let s = if u.i.focused { u.i.text.clone() } else { String::new() };
        give(&mut c, s.as_bytes(), p, room)
    })?;
    // ---- time and chance
    l.func_wrap(M, "now", || chrono::Utc::now().timestamp_millis())?;
    l.func_wrap(M, "zone", || chrono::Local::now().offset().local_minus_utc() / 60)?;
    l.func_wrap(M, "random", || {
        let mut b = [0u8; 8];
        let _ = getrandom::getrandom(&mut b);
        i64::from_le_bytes(b)
    })?;
    l.func_wrap(M, "again", |mut c: Call, s: f32| {
        let s = n(s).clamp(0., 3600.);
        let d = c.data_mut();
        d.again = Some(d.again.map_or(s, |a| a.min(s)))
    })?;
    // ---- its own files and store
    l.func_wrap(M, "part", |mut c: Call, p: u32, k: u32, to: u32, room: u32| -> Result<i32> {
        let s = text(&mut c, p, k)?;
        match c.data().parts.get(&s).cloned() {
            Some(b) => give(&mut c, &b, to, room).map(|n| n as i32),
            None => Ok(-1),
        }
    })?;
    l.func_wrap(M, "load", |mut c: Call, p: u32, k: u32, to: u32, room: u32| -> Result<i32> {
        let s = text(&mut c, p, k)?;
        if !drawer(&s) {
            return Ok(-1);
        }
        match std::fs::read(c.data().home.join(s)) {
            Ok(b) => give(&mut c, &b, to, room).map(|n| n as i32),
            Err(_) => Ok(-1),
        }
    })?;
    l.func_wrap(M, "save", |mut c: Call, p: u32, k: u32, from: u32, len: u32| -> Result<u32> {
        let (s, b) = (text(&mut c, p, k)?, bytes(&mut c, from, len, 4 << 20)?);
        if !drawer(&s) {
            return Ok(0);
        }
        let d = c.data().home.clone();
        let _ = std::fs::create_dir_all(&d);
        let used: usize = std::fs::read_dir(&d).map_or(0, |l| l.flatten().filter(|e| e.file_name() != *s).filter_map(|e| e.metadata().ok()).map(|m| m.len() as usize).sum());
        if used + b.len() > STORE {
            return Ok(0);
        }
        let t = d.join(format!("{s}.new"));
        Ok((if b.is_empty() { std::fs::remove_file(d.join(&s)) } else { std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, d.join(&s))) }).is_ok() as u32)
    })?;
    // ---- wishes
    l.func_wrap(M, "title", |mut c: Call, p: u32, k: u32| -> Result<()> {
        let s = text(&mut c, p, k)?.chars().take(80).collect();
        c.data_mut().wishes.retain(|w| !matches!(w, Wish::Title(_)));
        Ok(c.data_mut().wishes.push(Wish::Title(s)))
    })?;
    fn wish(c: &mut Call<'_>, ask: &str, click: bool, w: Wish) -> u32 {
        let d = c.data_mut();
        let ok = d.may.iter().any(|m| m == ask) && (!click || d.clicked) && d.wishes.len() < 8;
        if ok {
            d.wishes.push(w)
        }
        ok as u32
    }
    l.func_wrap(M, "notify", |mut c: Call, a: u32, al: u32, b: u32, bl: u32| -> Result<u32> {
        let (a, b) = (text(&mut c, a, al)?.chars().take(80).collect(), text(&mut c, b, bl)?.chars().take(240).collect());
        Ok(wish(&mut c, "notify", false, Wish::Notify(a, b)))
    })?;
    l.func_wrap(M, "copy", |mut c: Call, p: u32, k: u32| -> Result<u32> {
        let s = text(&mut c, p, k)?;
        Ok(wish(&mut c, "copy", true, Wish::Copy(s)))
    })?;
    l.func_wrap(M, "open", |mut c: Call, p: u32, k: u32| -> Result<u32> {
        let s = text(&mut c, p, k)?;
        let web = s.starts_with("https://") && s.len() < 2000 && !s.contains(['"', ' ', '\n', '\\', '<', '>', '^', '`']);
        Ok(if web { wish(&mut c, "open", true, Wish::Open(s)) } else { 0 })
    })?;
    l.func_wrap(M, "sign_in", |mut c: Call| -> Result<u32> { Ok(wish(&mut c, "account", true, Wish::SignIn)) })?;
    l.func_wrap(M, "who", |mut c: Call, p: u32, room: u32| -> Result<u32> {
        let s = c.data().who.clone();
        give(&mut c, s.as_bytes(), p, room)
    })?;
    l.func_wrap(M, "panic", |mut c: Call, p: u32, k: u32| -> Result<()> {
        let s = text(&mut c, p, k)?;
        bail!("{}", s.chars().take(300).collect::<String>())
    })?;
    Ok(l)
}
pub struct App {
    store: Store<Host>,
    draw: TypedFunc<(f32, f32), ()>,
    pub info: Info,
    first: bool,
}
impl App {
    /// Makes an app ready and opens it. Takes a moment the first time, so not for the thread that draws.
    pub fn prepare(p: &Package) -> Result<Module, String> {
        let code = ready(p.parts.get("app.wasm").ok_or("It has no program.")?)?;
        // SAFETY: the file was written by `compile`, and only our own folder is read.
        // Some systems don't let a file be run where it lies; then it is read into memory first.
        let m = unsafe { Module::deserialize_file(engine(), &code).or_else(|_| Module::deserialize(engine(), std::fs::read(&code)?)) }.map_err(|_| {
            // from another version of the engine: make it again next time
            let _ = std::fs::remove_file(&code);
            "This app has to be made ready again. Open it once more.".to_string()
        })?;
        Ok(m)
    }
    pub fn open(p: &Package, m: &Module) -> Result<App, String> {
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(100_000).instances(1).memories(1).tables(8).trap_on_grow_failure(false).build();
        let h = Host { limits, ui: std::ptr::null_mut(), real: None, at: (0., 0.), salt: hid(&p.info.id, 7), may: p.info.asks.clone(), parts: p.parts.clone(), pics: BTreeMap::new(), calls: 0, glass: 0., modal: (false, false, false), risen: vec![], open: vec![], clicked: false, wishes: vec![], who: String::new(), home: crate::config::dir().join("appdata").join(&p.info.id), again: None };
        let mut s = Store::new(engine(), h);
        s.limiter(|h| &mut h.limits);
        let odd = |e: Error| { let s = e.root_cause().to_string(); format!("This app can't run here: {}", if s.contains("unknown import") { "it was made for a newer SimpleOS." } else { &s }) };
        let i = within(START, || {
            // counted from its own turn: one that ended before must not end this one
            s.set_epoch_deadline(1);
            linker().and_then(|l| l.instantiate(&mut s, m))
        }).map_err(odd)?;
        let draw = i.get_typed_func::<(f32, f32), ()>(&mut s, "sse_draw").map_err(odd)?;
        Ok(App { store: s, draw, info: p.info.clone(), first: true })
    }
    /// One picture of the app, inside `q`. Fails if the app did something wrong, and then it is over.
    pub fn draw(&mut self, u: &mut Ui, q: R) -> Result<Vec<Wish>, String> {
        {
            let h = self.store.data_mut();
            h.ui = (u as *mut Ui).cast();
            // SAFETY: it is taken away again below, before the window's own borrow ends
            h.real = Some(unsafe { &*(u.i as *const Input) });
            h.at = (q.x, q.y);
            (h.calls, h.clicked, h.again, h.glass) = (0, false, None, 0.);
            h.modal = (h.modal.1, false, false);
            h.risen.clear();
            h.open.clear();
        }
        let who = u.cx.cfg.signed.iter().any(|s| s.0 == self.info.id).then(|| crate::sender::get().and_then(|e| { let v = e.view.lock().unwrap(); (v.phase == crate::sender::engine::Phase::Ready).then(|| known(&v.me.handle(), &v.me.key, &self.info.id)) })).flatten();
        self.store.data_mut().who = who.unwrap_or_default();
        u.clip_push(q);
        let real = u.i;
        let d = self.draw.clone();
        let e = within(if self.first { START } else { PATIENCE }, || {
            self.store.set_epoch_deadline(1);
            d.call(&mut self.store, (q.w, q.h))
        });
        self.first = false;
        let h = self.store.data_mut();
        (h.ui, h.real) = (std::ptr::null_mut(), None);
        u.i = real;
        // whatever it left open is closed here, so the shell's own drawing is never affected
        for k in h.open.drain(..).rev() {
            if k == 2 { u.c.pop() } else { u.clip_pop() }
        }
        u.clip_pop();
        if let Some(s) = h.again {
            if s < 0.02 {
                u.m.animating = true
            } else {
                u.m.pace = if u.m.blink { u.m.pace.min(s) } else { s };
                u.m.blink = true
            }
        }
        let w = std::mem::take(&mut h.wishes);
        match e {
            Ok(()) => Ok(w),
            Err(e) => Err(match e.downcast_ref::<Trap>() {
                Some(Trap::Interrupt) => "It took too long to answer.".into(),
                Some(Trap::StackOverflow) => "It ran out of room to think.".into(),
                Some(Trap::MemoryOutOfBounds | Trap::HeapMisaligned) => "It reached outside of its memory.".into(),
                Some(_) => "It stopped by itself.".into(),
                None => format!("{}", e.root_cause()),
            }),
        }
    }
}

/// What an app is told about somebody: the name, and a number that is different for every app.
fn known(name: &str, key: &str, app: &str) -> String {
    format!("{name}\n{}", &hex(&Sha256::digest(format!("simple sign in {key} {app}")))[..32])
}
// ---------------------------------------------------------------- which apps there are

/// By the names the shell knows them by.
static OURS: [(&str, &[u8]); 3] = [("calc", include_bytes!("../assets/apps/calculator.sse")), ("isender", include_bytes!("../assets/apps/isender.sse")), ("settings", include_bytes!("../assets/apps/settings.sse"))];

pub fn folder() -> PathBuf {
    crate::config::dir().join("apps")
}
/// One of the shell's own, or one that was installed. A path opens a file as it is.
pub fn find(id: &str) -> Result<Package, String> {
    if let Some(b) = OURS.iter().find(|o| o.0 == id) {
        return Package::read(b.1);
    }
    let id = id.strip_prefix("sse:").unwrap_or(id);
    let p = if good_id(id) { folder().join(format!("{id}.sse")) } else { PathBuf::from(id) };
    let len = std::fs::metadata(&p).map_err(|_| "The app isn't there any more.")?.len();
    if len as usize > WHOLE {
        return Err("It is larger than apps may be.".into());
    }
    Package::read(&std::fs::read(&p).map_err(|e| e.to_string())?)
}
/// The description only, without unpacking the program.
fn peek(p: &Path) -> Option<Info> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = [0; 104];
    f.read_exact(&mut h).ok()?;
    let n = u32::from_le_bytes(h[4..8].try_into().unwrap()) as usize;
    if &h[..4] != MAGIC || n > HEAD {
        return None;
    }
    let mut b = vec![0; n];
    f.read_exact(&mut b).ok()?;
    let mut i = serde_json::from_slice::<Head>(&b).ok()?.info;
    i.check().ok().map(|_| i)
}
/// The apps somebody added, for the launchers.
pub fn added() -> Vec<crate::sys::App> {
    std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let id = p.file_name()?.to_str()?.strip_suffix(".sse")?.to_string();
        let i = peek(&p).filter(|i| i.id == id)?;
        Some(crate::sys::App { key: format!("sse:{id}"), name: i.name, ..Default::default() })
    }).collect()
}
pub fn added_one(key: &str) -> Option<Info> {
    let id = key.strip_prefix("sse:").filter(|i| good_id(i))?;
    peek(&folder().join(format!("{id}.sse")))
}
/// Which app a window belongs to, for the list of windows.
pub static OPEN: Mutex<BTreeMap<isize, (String, String)>> = Mutex::new(BTreeMap::new());
/// Where the picture of an added app lies.
pub fn picture(key: &str) -> Option<PathBuf> {
    let id = key.strip_prefix("sse:").filter(|i| good_id(i))?;
    Some(folder().join(format!("{id}.png"))).filter(|p| p.exists())
}
/// What is asked before an app is added: title, text and the word on the button.
pub fn question(file: &str) -> Result<(String, String, String), String> {
    let p = find(file)?;
    let i = &p.info;
    let can: Vec<&str> = ASKS.iter().filter(|a| i.asks.iter().any(|x| x == a.0)).map(|a| a.1).collect();
    let who = if i.author.is_empty() { "It doesn't say who made it.".to_string() } else if p.by.is_some() { format!("Signed by {}.", i.author) } else { format!("It says it is by {}, but nobody has checked that.", i.author) };
    let may = match can.split_last() {
        None => String::new(),
        Some((l, [])) => format!(" It may {l}."),
        Some((l, r)) => format!(" It may {} and {l}.", r.join(", ")),
    };
    let new = find(&i.id).is_ok();
    Ok((format!("{} “{}”?", if new { "Replace" } else { "Add" }, i.name), format!("{who} It runs in a sealed box: it can't see your files, the internet or other apps.{may}"), if new { "Replace" } else { "Add" }.into()))
}
/// Puts an app into the shell's own folder. An id that belongs to us, or to somebody else's app, is refused.
pub fn install(d: &[u8]) -> Result<Info, String> {
    let p = Package::read(d)?;
    if p.info.id.starts_with("simple.") || p.info.id.starts_with("pearl.") {
        return Err("This app uses a name that belongs to SimpleOS.".into());
    }
    if let Ok(old) = find(&p.info.id) {
        if old.by.is_some() && old.by != p.by {
            return Err(format!("“{}” is already installed and comes from somebody else. Remove it first.", old.info.name));
        }
    }
    let to = folder().join(format!("{}.sse", p.info.id));
    let t = to.with_extension("part");
    std::fs::create_dir_all(folder()).and_then(|_| std::fs::write(&t, d)).and_then(|_| std::fs::rename(&t, &to)).map_err(|e| e.to_string())?;
    let pic = to.with_extension("png");
    // drawn anew, so nothing but a picture ends up beside the app
    match p.parts.get("icon.png").and_then(|b| decode(b, 256)).and_then(|i| i.encode_png().ok()) {
        Some(b) => std::fs::write(pic, b).map_err(|e| e.to_string())?,
        None => drop(std::fs::remove_file(pic)),
    }
    Ok(p.info)
}
pub fn remove(id: &str, data: bool) -> std::io::Result<()> {
    if !good_id(id) {
        return Ok(());
    }
    if data {
        let _ = std::fs::remove_dir_all(crate::config::dir().join("appdata").join(id));
    }
    let _ = std::fs::remove_file(folder().join(format!("{id}.png")));
    std::fs::remove_file(folder().join(format!("{id}.sse")))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A program with one memory of two pages, imports `sse.rect` and `sse.save`, and `body` as its `sse_draw`.
    fn tiny(body: &str) -> Vec<u8> {
        let code: Vec<u8> = body.split_whitespace().map(|x| u8::from_str_radix(x, 16).unwrap()).collect();
        let part = |id: u8, b: Vec<u8>| [vec![id, b.len() as u8 | 0x80, (b.len() >> 7) as u8], b].concat();
        let name = |s: &str| [vec![s.len() as u8], s.as_bytes().to_vec()].concat();
        let mut o = b"\0asm\x01\0\0\0".to_vec();
        o.extend(part(1, vec![3, 0x60, 2, 0x7d, 0x7d, 0, 0x60, 6, 0x7d, 0x7d, 0x7d, 0x7d, 0x7d, 0x7f, 0, 0x60, 4, 0x7f, 0x7f, 0x7f, 0x7f, 1, 0x7f]));
        o.extend(part(2, [vec![2], name("sse"), name("rect"), vec![0, 1], name("sse"), name("save"), vec![0, 2]].concat()));
        o.extend(part(3, vec![1, 0]));
        o.extend(part(5, vec![1, 0, 2]));
        o.extend(part(7, [vec![2], name("memory"), vec![2, 0], name("sse_draw"), vec![0, 2]].concat()));
        let f = [vec![0], code, vec![0x0b]].concat();
        o.extend(part(10, [vec![1, f.len() as u8 | 0x80, (f.len() >> 7) as u8], f].concat()));
        o
    }
    fn package(wasm: Vec<u8>) -> Package {
        let info = Info { id: "test.app".into(), name: "Test".into(), size: (300., 200.), ..Default::default() };
        Package { info, parts: [("app.wasm".to_string(), Arc::new(wasm)), ("note.txt".to_string(), Arc::new(b"hello".to_vec()))].into(), by: None }
    }
    fn shell() -> Cx {
        let cfg = crate::config::Config::default();
        let th = crate::theme::Theme::new(&cfg);
        let wall = Backdrop::new(&Arc::new(Pixmap::new(300, 200).unwrap()), 0., 0., 1.);
        Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (300., 200.), scale: 1., picture: None, runner: None, mods: Default::default() }
    }
    fn draw(p: &Package, times: usize) -> Result<Vec<Wish>, String> {
        let m = App::prepare(p)?;
        let mut a = App::open(p, &m)?;
        let mut cx = shell();
        let (mut c, i, mut mem) = (Canvas::new(300, 200, 1.), Input::default(), Mem::default());
        let bd = cx.wall.clone();
        let mut l = Ok(vec![]);
        for _ in 0..times {
            let mut u = Ui::new(&mut c, &i, &mut mem, &mut cx, 0.016, bd.clone());
            l = a.draw(&mut u, r(0., 0., 300., 200.));
            u.finish();
            if l.is_err() {
                break;
            }
        }
        l
    }
    #[test]
    fn files() {
        let p = package(tiny(""));
        let b = p.write(None).unwrap();
        let q = Package::read(&b).unwrap();
        assert_eq!((q.info.name.as_str(), q.by.is_none(), &**q.parts["note.txt"]), ("Test", true, &b"hello"[..]));
        // a changed byte anywhere is noticed, and nothing makes it fall over
        for i in 0..b.len() {
            let mut d = b.clone();
            d[i] ^= 0x41;
            if let Ok(x) = Package::read(&d) {
                assert_eq!(x.parts, q.parts, "byte {i}")
            }
            assert!(Package::read(&b[..i]).is_err());
        }
        // signed: whoever changes the description loses the signature
        let s = p.write(Some(&[7; 32])).unwrap();
        let by = Package::read(&s).unwrap().by.unwrap();
        assert_eq!(by.len(), 64);
        let at = s.windows(4).position(|w| w == b"Test").unwrap();
        let mut d = s.clone();
        d[at] = b'B';
        assert!(Package::read(&d).unwrap_err().contains("signature"));
        for bad in ["../up", "Big", "a", "a..b", "con/x", ""] {
            assert!(!good_id(bad), "{bad}")
        }
        assert!(good_id("ann.color-picker"));
        // files that unpack to more than they say
        let mut h: Head = Head { info: p.info.clone(), parts: vec![Part { name: "app.wasm".into(), len: 0, raw: 5, sum: String::new() }] };
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::best());
        z.write_all(&vec![0; 40 << 20]).unwrap();
        let z = z.finish().unwrap();
        h.parts[0].len = z.len();
        let j = serde_json::to_vec(&h).unwrap();
        let f = [&MAGIC[..], &(j.len() as u32).to_le_bytes(), &[0; 32], &Sha256::digest(&j), &[0; 32], &j, &z].concat();
        assert!(Package::read(&f).is_err());
    }
    #[test]
    fn sealed() {
        // an ordinary picture: rect(1,1,50,50,4,red)
        let num = |v: f32| format!("43 {} ", v.to_le_bytes().iter().map(|b| format!("{b:02x} ")).collect::<String>());
        let rect = format!("{}{}{}{}{} 41 7f 10 00 ", num(1.), num(1.), num(50.), num(50.), num(4.));
        draw(&package(tiny(&rect)), 3).unwrap();
        // numbers that aren't numbers, and sizes beyond reason
        let odd = format!("{}{}{}{}{} 41 7f 10 00 ", num(f32::NAN), num(f32::INFINITY), num(1e30), num(-5.), num(f32::NAN));
        draw(&package(tiny(&odd)), 1).unwrap();
        // going round and round
        let t = Instant::now();
        let e = draw(&package(tiny("03 40 0c 00 0b")), 1).unwrap_err();
        assert!(e.contains("too long") && t.elapsed() < Duration::from_secs(20), "{e}");
        // drawing without end
        let e = draw(&package(tiny(&format!("03 40 {rect} 0c 00 0b"))), 1).unwrap_err();
        assert!(e.contains("too many") || e.contains("too long"), "{e}");
        // reading far outside
        let e = draw(&package(tiny("41 80 80 80 80 04 28 02 00 1a")), 1).unwrap_err();
        assert!(e.contains("outside"), "{e}");
        // a name from outside of its memory goes nowhere
        let e = draw(&package(tiny("41 80 80 80 04 41 05 41 00 41 05 10 01 1a")), 1).unwrap_err();
        assert!(e.contains("outside"), "{e}");
        // giving up
        assert!(draw(&package(tiny("00")), 1).unwrap_err().contains("stopped"));
        // not a program at all
        assert!(App::prepare(&package(b"\0asm????".to_vec())).is_err());
        // one that wants more than there is
        let mut w = tiny("");
        let at = w.windows(4).position(|x| x == b"rect").unwrap();
        w[at..at + 4].copy_from_slice(b"exec");
        assert!(draw(&package(w), 1).unwrap_err().contains("can't run"));
    }
    /// Every page of the sample app with glass in it: it draws, a question comes up and keeps clicks from what lies under it.
    #[test]
    fn glass() {
        let p = Package::read(include_bytes!("../kit/gallery/gallery.sse")).unwrap();
        let m = App::prepare(&p).unwrap();
        let mut a = App::open(&p, &m).unwrap();
        let mut cx = shell();
        cx.cfg.look = crate::config::Look::GoldenGate;
        cx.th = crate::theme::Theme::new(&cx.cfg);
        assert!(cx.th.liquid);
        let (mut c, mut mem, mut i) = (Canvas::new(860, 560, 1.), Mem::default(), Input { focused: true, inside: true, ..Default::default() });
        let bd = cx.wall.clone();
        let rest = (600., 540.);
        // a click there, or only looking when the mouse rests
        let mut go = |at: (f32, f32)| {
            for n in 0..50 {
                let press = at != rest;
                (i.mouse, i.pressed, i.down, i.released) = (at, press && n == 1, press && n == 1, press && n == 2);
                c.clear();
                let mut u = Ui::new(&mut c, &i, &mut mem, &mut cx, 1. / 60., bd.clone());
                a.draw(&mut u, r(0., 0., 860., 560.)).unwrap();
                u.finish();
                i.end()
            }
            c.px.clone()
        };
        let kinds = go(rest);
        let at = |p: &Pixmap, x: u32, y: u32| { let c = p.pixel(x, y).unwrap(); [c.red(), c.green(), c.blue()] };
        // milky glass is brighter than the picture under it, the smoky one isn't
        let light = |c: [u8; 3]| c.iter().map(|v| *v as u32).sum::<u32>();
        assert!(light(at(&kinds, 500, 110)) > light(at(&kinds, 830, 110)) + 60, "{:?} {:?}", at(&kinds, 500, 110), at(&kinds, 830, 110));
        let pages: Vec<Pixmap> = (1..4).map(|n| { go((90., 40. + n as f32 * 32.)); go(rest) }).collect();
        assert!(pages[0].data() != kinds.data() && pages[1].data() != pages[0].data() && pages[2].data() != pages[1].data());
        go((300., 38.));
        let asked = go(rest);
        assert!(asked.data() != pages[2].data(), "the question is there");
        go((90., 40.));
        // what fades out may still be a breath away
        let off = |a: &Pixmap, b: &Pixmap| a.data().iter().zip(b.data()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        let back = go(rest);
        assert!(off(&back, &pages[2]) < 12 && off(&asked, &pages[2]) > 60, "a click beside it closes it and does nothing else: {} {}", off(&back, &pages[2]), off(&asked, &pages[2]));
        go((300., 38.));
        go((500., 340.));
        let after = go(rest);
        assert!(at(&after, 430, 250) == at(&pages[2], 430, 250), "and an answer takes it away");
    }
    #[test]
    fn calculator() {
        let p = find("calc").unwrap();
        assert_eq!(p.info.id, "simple.calculator");
        let t = Instant::now();
        App::prepare(&p).unwrap();
        println!("ready {:?}", t.elapsed());
        let t = Instant::now();
        App::open(&p, &App::prepare(&p).unwrap()).unwrap();
        println!("open {:?}", t.elapsed());
        let t = Instant::now();
        draw(&p, 200).unwrap();
        println!("one picture {:?}", t.elapsed() / 200);
        assert!(install(&p.write(None).unwrap()).unwrap_err().contains("belongs"));
    }
}
