//! Our own larger apps as `.sse` files. They run in the same sealed box as everybody else's, but draw their whole
//! window and speak to one part of the shell each: iSender's window to iSender's engine. The keys, the connection and
//! the files stay outside of the box.
use crate::bridge::{self, Answer, Turn, Want};
use crate::gfx::*;
use crate::sender::engine::{Do, Engine, View};
use crate::sse::{engine as machine, within, Package};
use crate::sys::{Cmd, Popup};
use crate::ui::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;
use wasmtime::{bail, format_err, Caller, Linker, Memory, Module, Result, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

const MEMORY: usize = 512 << 20;
const FIRST: Duration = Duration::from_secs(6);
const TURN: Duration = Duration::from_millis(if cfg!(test) { 20_000 } else { 2500 });
const PICTURES: usize = 160 << 20;

struct Host {
    limits: StoreLimits,
    e: Option<Arc<Engine>>,
    wall: Arc<Backdrop>,
    reply: Vec<u8>,
    strokes: Vec<u8>,
    answer: Vec<u8>,
    pics: HashMap<u32, Arc<Pixmap>>,
    held: usize,
    asks: u32,
    why: String,
    deep: bool,
    /// Pictures it asked for that aren't there yet, and those that are
    wish: Vec<String>,
    thumbs: HashMap<String, std::rc::Rc<Pixmap>>,
}
type Call<'a> = Caller<'a, Host>;
fn memory(c: &mut Call<'_>) -> Result<Memory> {
    c.get_export("memory").and_then(|e| e.into_memory()).ok_or_else(|| format_err!("no memory"))
}
fn bytes(c: &mut Call<'_>, p: u32, n: u32, most: usize) -> Result<Vec<u8>> {
    if n as usize > most {
        bail!("too much at once")
    }
    let m = memory(c)?;
    m.data(&*c).get(p as usize..p as usize + n as usize).map(|b| b.to_vec()).ok_or_else(|| format_err!("outside of memory"))
}
fn text(c: &mut Call<'_>, p: u32, n: u32) -> Result<String> {
    bytes(c, p, n, 256 << 10).map(|b| String::from_utf8_lossy(&b).into_owned())
}
fn flat(p: &Pixmap) -> Vec<u8> {
    [&p.width().to_le_bytes(), &p.height().to_le_bytes(), p.data()].concat()
}
/// What only Settings may ask for.
fn about(h: &mut Host, what: &str, more: &str) -> Option<Vec<u8>> {
    let js = |v: serde_json::Value| serde_json::to_vec(&v).ok();
    let mut p = more.split(' ');
    match what {
        "weather" => {
            let mut n = || p.next()?.parse::<f32>().ok();
            serde_json::to_vec(&crate::weather::now((n()?, n()?))?).ok()
        }
        "places" => serde_json::to_vec(&crate::weather::find(more)?).ok(),
        "font" => crate::fonts::has(more).then(Vec::new),
        "fetching" => crate::fonts::busy().map(String::into_bytes),
        "two" => crate::sync::asks().then(Vec::new),
        "home" => Some(crate::config::dir().to_string_lossy().into_owned().into_bytes()),
        "themes" => js(crate::custom::all().into_iter().map(|(s, t)| (s, t.text())).collect()),
        "films" => serde_json::to_vec(&crate::film::all()).ok(),
        "still" => crate::film::still(more).map(|p| p.to_string_lossy().into_owned().into_bytes()),
        "unfilm" => {
            crate::film::remove(more);
            Some(vec![])
        }
        "live" => {
            let mut n = || p.next()?.parse::<f32>().ok();
            let (i, t, w, y) = (n()? as usize, n()?, n()? as u32, n()? as u32);
            (i < crate::live::ALL.len() && w * y <= 1_000_000).then(|| flat(&crate::live::still(i, t, w.max(1), y.max(1))))
        }
        "scene" => {
            let (id, dark, w, h) = (p.next()?, p.next()? == "true", p.next()?.parse::<u32>().ok()?, p.next()?.parse::<u32>().ok()?);
            (w * h <= 4_000_000).then(|| flat(&crate::wallpaper::draw(id, dark, w.max(1), h.max(1))))
        }
        // icons and small pictures come when they are there; until then it asks again
        "raw" => match h.thumbs.get(more) {
            Some(p) => Some(flat(p)),
            None => {
                if h.wish.len() < 400 && !h.wish.iter().any(|w| w == more) {
                    h.wish.push(more.into())
                }
                None
            }
        },
        _ => None,
    }
}
/// Everything iSender's window may ask for while it draws.
fn asked(h: &mut Host, what: &str, more: &str) -> Option<Vec<u8>> {
    if h.deep {
        if let Some(b) = about(h, what, more) {
            return Some(b);
        }
    }
    Some(match what {
        "tongue" => crate::tongue::now().into(),
        "tr" => crate::tongue::tr(more).into_owned().into_bytes(),
        "paste" => crate::plat::clip_text()?.into_bytes(),
        "copy" => {
            crate::plat::set_clip_text(more);
            vec![]
        }
        "sound" => {
            let n = ["send", "receive", "start", "ding"].into_iter().find(|n| *n == more)?;
            crate::sound::play(n);
            vec![]
        }
        "unsync" => {
            crate::sync::forget();
            vec![]
        }
        "weigh" => vec![crate::sender::guard::weigh(more)],
        "ours" => crate::sender::pics::key(more)?.into_bytes(),
        "picture" => h.e.as_ref()?.view.lock().unwrap().picture(more)?,
        "save" => {
            let b = h.e.as_ref()?.view.lock().unwrap().picture(more)?;
            let p = crate::plat::downloads()?.join(format!("iSender {}.jpg", more.get(..8)?));
            std::fs::write(p, b).ok()?;
            vec![]
        }
        "paper" => {
            // small enough to show colors and nothing else; Settings shows it, so it gets a larger one
            let (w, y) = if h.deep { (480., 300.) } else { (32., 20.) };
            let mut c = Canvas::new(w as u32, y as u32, 1.);
            if let Some((p, _)) = &h.wall.full {
                c.image(p, r(0., 0., w, y), 1.)
            }
            flat(&c.px)
        }
        _ => return None,
    })
}
fn linker() -> Result<Linker<Host>> {
    let mut l = Linker::new(machine());
    const M: &str = "own";
    l.func_wrap(M, "own_measure", |mut c: Call, p: u32, n: u32, size: f32, w: u32| -> Result<f32> {
        let s = text(&mut c, p, n)?;
        Ok(if size.is_finite() { raw_measure(&s, F(size.clamp(1., 400.), w.min(2000) as u16)) } else { 0. })
    })?;
    l.func_wrap(M, "own_ask", |mut c: Call, p: u32, n: u32| -> Result<i32> {
        let s = text(&mut c, p, n)?;
        let h = c.data_mut();
        h.asks += 1;
        if h.asks > 4000 {
            bail!("too many questions for one picture")
        }
        let (what, more) = s.split_once('\n').unwrap_or((&s, ""));
        h.reply = match asked(h, what, more) {
            Some(b) => b,
            None => return Ok(-1),
        };
        Ok(h.reply.len() as i32)
    })?;
    l.func_wrap(M, "own_take", |mut c: Call, p: u32, n: u32| -> Result<()> {
        let b = std::mem::take(&mut c.data_mut().reply);
        let m = memory(&mut c)?;
        Ok(m.write(&mut c, p as usize, &b[..b.len().min(n as usize)])?)
    })?;
    l.func_wrap(M, "own_picture", |mut c: Call, id: u32, w: u32, h: u32, p: u32| -> Result<()> {
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            bail!("an odd picture")
        }
        let b = bytes(&mut c, p, w * h * 4, PICTURES)?;
        let x = c.data_mut();
        // colors never stronger than their cover, which is what drawing relies on
        let ok = b.chunks_exact(4).all(|q| q[0] <= q[3] && q[1] <= q[3] && q[2] <= q[3]);
        x.held += b.len();
        if !ok || x.held > PICTURES {
            bail!("an odd picture")
        }
        let mut px = Pixmap::new(w, h).ok_or_else(|| format_err!("an odd picture"))?;
        px.data_mut().copy_from_slice(&b);
        if let Some(old) = x.pics.insert(id, Arc::new(px)) {
            x.held -= old.data().len()
        }
        Ok(())
    })?;
    l.func_wrap(M, "own_forget", |mut c: Call, id: u32| {
        let x = c.data_mut();
        if let Some(p) = x.pics.remove(&id) {
            x.held -= p.data().len()
        }
    })?;
    l.func_wrap(M, "own_strokes", |mut c: Call, p: u32, n: u32| -> Result<()> {
        let b = bytes(&mut c, p, n, 16 << 20)?;
        c.data_mut().strokes = b;
        Ok(())
    })?;
    l.func_wrap(M, "own_answer", |mut c: Call, p: u32, n: u32| -> Result<()> {
        let b = bytes(&mut c, p, n, 4 << 20)?;
        c.data_mut().answer = b;
        Ok(())
    })?;
    l.func_wrap(M, "own_now", || crate::clock::millis())?;
    l.func_wrap(M, "own_zone", |at: i64| crate::clock::zone(at))?;
    l.func_wrap(M, "own_random", |mut c: Call, p: u32, n: u32| -> Result<()> {
        let mut b = vec![0; n.min(4096) as usize];
        getrandom::getrandom(&mut b).map_err(|_| format_err!("no luck"))?;
        let m = memory(&mut c)?;
        Ok(m.write(&mut c, p as usize, &b)?)
    })?;
    l.func_wrap(M, "own_panic", |mut c: Call, p: u32, n: u32| -> Result<()> {
        c.data_mut().why = text(&mut c, p, n)?.chars().take(400).collect();
        Ok(())
    })?;
    Ok(l)
}
/// Another file to use instead, while working on it.
pub static TRY: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
pub const NAMES: [&str; 2] = ["isender", "settings"];
fn find(n: usize) -> std::result::Result<Package, String> {
    match TRY.lock().unwrap().as_ref() {
        Some(p) => Package::read(&std::fs::read(p).map_err(|e| e.to_string())?),
        None => crate::sse::find(NAMES[n]),
    }
}
/// Whether its machine code is there. Until then, and if it fails, the same window runs outside of the box.
static DONE: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
fn load(n: usize) -> std::result::Result<Module, String> {
    find(n).and_then(|p| crate::sse::App::prepare(&p))
}
/// Which ones are ready from last time.
pub fn peek() {
    for n in 0..2 {
        DONE[n].store(find(n).is_ok_and(|p| crate::sse::prepared(&p)), Relaxed)
    }
}
/// Gets it ready once, away from the thread that draws. That takes seconds after an update, and nothing afterwards.
pub fn begin() {
    let _ = std::thread::Builder::new().name("sse-own".into()).spawn(|| {
        peek();
        std::thread::sleep(Duration::from_secs(12));
        crate::sse::tidy();
        for n in (0..2).filter(|n| !DONE[*n].load(Relaxed)) {
            match load(n) {
                Ok(_) => DONE[n].store(true, Relaxed),
                Err(e) => note(&e),
            }
        }
    });
}
/// Waits for it, for pictures and tests.
pub fn wait(n: usize) -> bool {
    let r = load(n).map_err(|e| eprintln!("{e}")).is_ok();
    DONE[n].store(r, Relaxed);
    r
}
/// Leaves a line about what went wrong, for Diagnostics and for whoever helps.
pub fn note(e: &str) {
    eprintln!("a sealed window: {e}");
    let _ = std::fs::write(crate::config::dir().join("sealed.log"), format!("{e}\n"));
}
pub struct Sealed {
    store: Store<Host>,
    room: TypedFunc<u32, u32>,
    turn: TypedFunc<(u32, u32), ()>,
    mem: Memory,
    e: Option<Arc<Engine>>,
    deep: bool,
    /// What it knows already
    sys: String,
    mods: Vec<crate::mods::Info>,
    cfg: Option<crate::config::Config>,
    ticks: Option<u64>,
    host: bool,
    paper: u64,
    go: Option<String>,
    first: bool,
    watching: Option<String>,
}
impl Sealed {
    /// 0 is iSender, 1 is Settings.
    pub fn open(n: usize, e: Option<Arc<Engine>>, what: &str) -> Option<Sealed> {
        let deep = n == 1;
        if !DONE[n].load(Relaxed) {
            return None;
        }
        let m = &load(n).map_err(|e| note(&e)).ok()?;
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(100_000).instances(1).memories(1).tables(8).trap_on_grow_failure(false).build();
        let none = Backdrop::new(&Arc::new(Pixmap::new(1, 1)?), 0., 0., 0.);
        let h = Host { limits, e: e.clone(), wall: none, reply: vec![], strokes: vec![], answer: vec![], pics: HashMap::new(), held: 0, asks: 0, why: String::new(), deep, wish: vec![], thumbs: HashMap::new() };
        let mut s = Store::new(machine(), h);
        s.limiter(|h| &mut h.limits);
        let i = within(FIRST, || {
            // counted from its own turn: one that ended before must not end this one
            s.set_epoch_deadline(1);
            let mut l = linker()?;
            // left over from a library and never called; a call would end the app
            l.define_unknown_imports_as_traps(m)?;
            l.instantiate(&mut s, m)
        }).map_err(|e| note(&format!("{e:?}"))).ok()?;
        let room = i.get_typed_func(&mut s, "own_room").ok()?;
        let turn = i.get_typed_func(&mut s, "own_turn").ok()?;
        let mem = i.get_memory(&mut s, "memory")?;
        if std::env::var_os("SS_OPEN").is_some() {
            eprintln!("{} runs in its box", NAMES[n])
        }
        Some(Sealed { store: s, room, turn, mem, e, deep, sys: String::new(), mods: vec![], cfg: None, ticks: None, host: true, paper: 0, go: (!what.is_empty()).then(|| what.into()), first: true, watching: None })
    }
    pub fn go(&mut self, what: &str) {
        self.go = Some(what.into())
    }
    pub fn watching(&self, c: &str) -> bool {
        self.watching.as_deref() == Some(c)
    }
    /// One picture. An error means it is over and the window has to go on without the box.
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> std::result::Result<u8, String> {
        let old = std::mem::replace(&mut self.paper, ui.cx.wall.id);
        let new = self.cfg.as_ref() != Some(&ui.cx.cfg) || old != self.paper;
        let cfg = new.then(|| serde_json::to_string(&ui.cx.cfg).unwrap_or_default());
        if new {
            self.cfg = Some(ui.cx.cfg.clone())
        }
        let deep = self.deep;
        if deep && self.e.is_none() {
            self.e = crate::sender::get()
        }
        let mut cloud = false;
        let view = self.e.as_ref().and_then(|e| {
            let mut v = e.view.lock().unwrap();
            cloud = v.cloud.is_some();
            let new = self.ticks != Some(v.ticks);
            self.ticks = Some(v.ticks);
            // told once, like in every other window
            new.then(|| {
                let x = if deep { View { phase: v.phase, me: v.me.clone(), relays: v.relays.clone(), password: v.password, born: v.born, busy: v.busy.clone(), error: v.error.clone(), codes: v.codes.clone(), ticks: v.ticks, ..Default::default() } } else { v.clone() };
                if !deep || x.phase != crate::sender::engine::Phase::Ready {
                    v.error = None
                }
                x
            })
        });
        let (mut sys, mut mods) = (None, None);
        if deep {
            let j = serde_json::to_string(&ui.cx.sys).unwrap_or_default();
            if j != self.sys {
                self.sys = j;
                sys = Some(tame(ui.cx.sys.clone()))
            }
            if self.mods != ui.cx.mods.list {
                self.mods = ui.cx.mods.list.clone();
                mods = Some(self.mods.clone())
            }
            // whatever it wished for may have come by now
            let h = self.store.data_mut();
            let icons = &mut ui.cx.icons;
            h.wish.retain(|k| match icons.raw(k) {
                Some(p) => {
                    if h.thumbs.len() > 500 {
                        h.thumbs.clear()
                    }
                    h.thumbs.insert(k.clone(), p);
                    false
                }
                None => true,
            })
        }
        let c = &ui.cx.cfg;
        let t = Turn {
            w, h, scale: ui.c.s, at: ui.c.screen, screen: ui.cx.screen, dt: ui.dt, input: ui.i.clone(), cfg, view,
            host: std::mem::take(&mut self.host).then(|| (ui.cx.sys.host.user.clone(), ui.cx.sys.host.computer.clone())),
            go: self.go.take(), mac: crate::plat::mac(),
            over: c.over.as_ref().filter(|_| new).map(|o| (c.custom.clone(), o.text())), mod_tweak: c.mod_tweak.clone(), mod_wallpaper: c.mod_wallpaper.clone(),
            wrong: if deep { ui.cx.sys.plugins.iter().map(|p| p.error.clone()).collect() } else { vec![] },
            engine: self.e.is_some(), sys, mods, cloud, calls: if deep { std::mem::take(&mut *LATER.lock().unwrap()) } else { vec![] },
        };
        let b = serde_json::to_vec(&t).map_err(|e| e.to_string())?;
        {
            let h = self.store.data_mut();
            h.wall = ui.cx.wall.clone();
            h.asks = 0;
            h.strokes.clear();
            h.answer.clear();
        }
        let (room, turn, first) = (self.room.clone(), self.turn.clone(), std::mem::take(&mut self.first));
        let r = within(if first { FIRST } else { TURN }, || -> Result<()> {
            self.store.set_epoch_deadline(1);
            let p = room.call(&mut self.store, b.len() as u32)?;
            self.mem.write(&mut self.store, p as usize, &b)?;
            turn.call(&mut self.store, (p, b.len() as u32))
        });
        if let Err(e) = r {
            let h = self.store.data();
            return Err(if h.why.is_empty() { e.root_cause().to_string() } else { h.why.clone() });
        }
        let h = self.store.data_mut();
        let (s, a) = (std::mem::take(&mut h.strokes), std::mem::take(&mut h.answer));
        let pics = &self.store.data().pics;
        bridge::draw(&s, ui, |n| pics.get(&n).cloned()).ok_or("It drew something that makes no sense.")?;
        if a.is_empty() {
            return Err("It didn't answer.".into());
        }
        let a: Answer = serde_json::from_slice(&a).map_err(|e| e.to_string())?;
        for d in a.dos {
            // starting and ending the engine is the shell's business
            if let (false, Some(e)) = (matches!(d, Do::Quit | Do::Owner(_) | Do::Relays(_) | Do::Releases(_) | Do::Leave(_)), &self.e) {
                e.send(d)
            }
        }
        for x in a.wants {
            ui.cx.send(match x {
                Want::Copy(t) => Cmd::CopyText(t),
                Want::Drag => Cmd::DragWindow,
                Want::Finder(p) => Cmd::Finder(p),
                Want::Picture(t) if t.starts_with("isender:") => Cmd::Picture(t),
                Want::Link(t, b, y, u) if u.starts_with("https://") || u.starts_with("http://") => Cmd::Show(Popup::Alert(t, b, y, Box::new(Cmd::Uri(u)))),
                Want::Settings(p) => Cmd::Settings(p),
                Want::Dismiss => Cmd::Dismiss,
                _ => continue,
            })
        }
        if deep {
            for x in a.cmds {
                if may(&x) {
                    ui.cx.send(x)
                }
            }
            if let Some(mut n) = a.cfg.and_then(|j| serde_json::from_str::<crate::config::Config>(&j).ok()) {
                let c = &mut ui.cx.cfg;
                (n.mod_tweak, n.mod_wallpaper) = (std::mem::take(&mut c.mod_tweak), c.mod_wallpaper.take());
                n.over = c.over.take().filter(|_| !a.left);
                *c = n;
                self.cfg = Some(c.clone())
            }
            let (s, q) = (&mut ui.cx.sys, a.quick);
            s.volume = q.volume.map_or(s.volume, |v| v.clamp(0., 1.));
            s.muted = q.muted.unwrap_or(s.muted);
            s.brightness = q.brightness.or(s.brightness);
            s.bluetooth = q.bluetooth.or(s.bluetooth);
            if q.idle {
                s.update.state = crate::sys::UpState::Idle
            }
        } else if let Some(s) = a.sync {
            ui.cx.cfg.sync = s
        }
        ui.m.animating |= a.animating;
        ui.m.blink |= a.blink;
        ui.m.pace = a.pace.clamp(0.02, 60.);
        if a.active && ui.m.active == 0 {
            ui.m.active = 1
        }
        self.watching = a.watching;
        Ok(a.act)
    }
}
/// Numbers that aren't any, such as a load before it was measured, can't be written down.
fn tame(mut s: crate::sys::Sys) -> crate::sys::Sys {
    let mut l = vec![&mut s.volume, &mut s.cpu, &mut s.mem, &mut s.perf.ram_gb, &mut s.update.pct];
    l.extend(s.brightness.as_mut());
    l.extend(s.wayfarer.busy.as_mut());
    l.extend(s.media.as_mut().into_iter().flat_map(|m| [&mut m.pos, &mut m.len]));
    for v in l {
        if !v.is_finite() {
            *v = 0.
        }
    }
    s
}
/// Changes a menu has to bring back to Settings.
pub static LATER: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(vec![]);
/// What Settings may have done. The rest, such as closing other programs or typing for somebody, it can't.
fn may(c: &Cmd) -> bool {
    use Cmd::*;
    matches!(c, Account | AccountOut | Aod | App(..) | Backup | Bluetooth(_) | BootPreview | Brightness(_) | Channel(_) | ClassicMenus(_) | CopyText(_) | Diagnose | Dismiss | Docs(_) | DragWindow | EarlyStart(_) | FontGet(_) | Finder(_) | Guard(_) | IconPack(_) | IconReset(_) | LockImage(_) | Maker(_) | ModFolder | ModInstall | ModNew(_) | ModOff(_) | ModOn(_) | ModReload | ModRemove(_) | Mute(_) | Output(_) | PerfRead | PerfSet(_) | PickWallpaper | Picture(_) | PluginAct(..) | PluginFolder | PluginInstall | PluginNew | PluginReload | PluginRemove(_) | QuitShell | ResetAll | Restore | Settings(_) | SetupAgain | Show(_) | StartSet(..) | Starts | SyncPick(_) | SysMon | TermShell(_) | ThemeDelete(_) | ThemeOn(_) | ThemeOpen | Uninstall(_) | UpdateCheck | UpdateInstall | Volume(_) | AppVolume(..) | AppMute(..) | Undo(..) | Corner(..) | SetSave(_) | SetOpen(_) | SetDrop(_) | WayfarerGet(_) | WayfarerOpen | Wifi(_) | WinUpdCheck | WinUpdInstall | Clean(_) | Launch(..))
        || matches!(c, Shot(a) if a.is_empty() || a == "folder")
        || matches!(c, Clip(0, a) if a == "forget")
        || matches!(c, Uri(u) if ["https://", "http://", "ms-", "windowsdefender:", "mac:", "x-apple."].iter().any(|p| u.starts_with(p)))
}
/// Settings, in the same way.
pub struct Panel {
    boxed: Option<Box<Sealed>>,
    plain: Option<Box<crate::views::settings::Settings>>,
    page: String,
}
impl Panel {
    pub fn new(what: &str) -> Panel {
        let boxed = Sealed::open(1, crate::sender::get(), what).map(Box::new);
        let plain = boxed.is_none().then(|| Box::new(crate::views::settings::Settings::new(what)));
        Panel { boxed, plain, page: what.into() }
    }
    pub fn show(&mut self, what: &str) {
        self.page = what.into();
        match (&mut self.boxed, &mut self.plain) {
            (Some(b), _) => b.go(what),
            (_, Some(p)) => p.show(what),
            _ => {}
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        if let Some(b) = &mut self.boxed {
            match b.draw(ui, w, h) {
                Ok(a) => return a,
                Err(e) => {
                    note(&e);
                    self.boxed = None;
                    ui.m.animating = true;
                    self.plain = Some(Box::new(crate::views::settings::Settings::new(&self.page)));
                    return 0;
                }
            }
        }
        self.plain.as_mut().map_or(1, |p| p.draw(ui, w, h))
    }
}
/// iSender's window: in its box when it can be, and otherwise as a part of the shell. Nobody sees a difference.
pub struct Window {
    e: Arc<Engine>,
    boxed: Option<Box<Sealed>>,
    plain: Option<Box<crate::views::sender::Sender>>,
}
impl Window {
    pub const SIZE: (f32, f32) = crate::views::sender::Sender::SIZE;
    pub fn new(e: Arc<Engine>, what: &str) -> Window {
        let boxed = Sealed::open(0, Some(e.clone()), what).map(Box::new);
        let plain = boxed.is_none().then(|| Box::new(crate::views::sender::Sender::new(e.clone(), what)));
        Window { e, boxed, plain }
    }
    pub fn go(&mut self, what: &str) {
        match (&mut self.boxed, &mut self.plain) {
            (Some(b), _) => b.go(what),
            (_, Some(p)) => p.go(what),
            _ => {}
        }
    }
    pub fn watching(&self, c: &str) -> bool {
        match (&self.boxed, &self.plain) {
            (Some(b), _) => b.watching(c),
            (_, Some(p)) => p.watching(c),
            _ => false,
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        if let Some(b) = &mut self.boxed {
            match b.draw(ui, w, h) {
                Ok(a) => return a,
                Err(e) => {
                    note(&e);
                    let at = b.watching.take().unwrap_or_default();
                    self.boxed = None;
                    // the half-drawn picture gives way to a whole one
                    ui.m.animating = true;
                    self.plain = Some(Box::new(crate::views::sender::Sender::new(self.e.clone(), &at)));
                    return 0;
                }
            }
        }
        self.plain.as_mut().map_or(1, |p| p.draw(ui, w, h))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isender_runs_in_its_box() {
        let _alone = crate::gfx::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        assert!(wait(0));
        let e = crate::sender::pretend(crate::sender::engine::View { ticks: 1, ..Default::default() });
        let mut w = Window::new(e.clone(), "");
        assert!(w.boxed.is_some());
        let cfg = crate::config::Config::default();
        let th = crate::theme::Theme::new(&cfg);
        let wall = Backdrop::new(&Arc::new(Pixmap::new(300, 200).unwrap()), 0., 0., 1.);
        let mut cx = Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (1440., 900.), scale: 1., picture: None, runner: None, mods: Default::default() };
        let (mut c, mut i, mut m) = (Canvas::recording(1108, 788, 1.), Input { focused: true, inside: true, ..Default::default() }, Mem::default());
        let bd = cx.wall.clone();
        let mut go = |i: &Input, w: &mut Window| {
            c.clear();
            let mut u = Ui::new(&mut c, i, &mut m, &mut cx, 0.02, bd.clone());
            let a = w.draw(&mut u, 1108., 788.);
            u.finish();
            (a, std::mem::take(&mut cx.cmds))
        };
        for _ in 0..3 {
            assert_eq!(go(&i, &mut w).0, 0)
        }
        // dragging it by its top reaches the shell
        i.mouse = (554., 74.);
        (i.pressed, i.down) = (true, true);
        assert_eq!(go(&i, &mut w).1, [Cmd::DragWindow]);
        (i.pressed, i.down, i.released) = (false, false, true);
        go(&i, &mut w);
        // Ctrl+W closes it
        i.released = false;
        i.keys = vec![Key::Cmd('w')];
        assert_eq!(go(&i, &mut w).0, 1);
        assert!(w.boxed.is_some(), "it stayed in its box");
    }
    /// The same clicks, wheel and keys on Settings inside and outside of the box have the same effect.
    #[test]
    fn settings_do_the_same_in_the_box() {
        use crate::views::settings::Settings;
        let _alone = crate::gfx::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        assert!(wait(1));
        let new = || {
            let cfg = crate::config::Config { setup_done: true, reduce_motion: true, ..Default::default() };
            let th = crate::theme::Theme::new(&cfg);
            let wall = Backdrop::new(&Arc::new(Pixmap::new(300, 200).unwrap()), 0., 0., 1.);
            Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (1440., 900.), scale: 1., picture: None, runner: None, mods: Default::default() }
        };
        // numbers behind menu entries are only the same within one program
        fn plain(v: &mut serde_json::Value) {
            match v {
                serde_json::Value::Object(o) => {
                    if let Some(s) = o.get_mut("set") {
                        *s = (!s.is_null()).into()
                    }
                    o.values_mut().for_each(plain)
                }
                serde_json::Value::Array(a) => a.iter_mut().for_each(plain),
                _ => {}
            }
        }
        let said = |c: Vec<Cmd>| {
            let mut v = serde_json::to_value(&c).unwrap();
            plain(&mut v);
            v
        };
        let mut x = 99u32;
        let mut rnd = |n: u32| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 8) % n };
        let (mut did, mut asked) = (0, 0);
        for page in ["General", "Appearance", "Desktop & Dock", "Control Center", "Sound", "Displays", "Themes", "Lock Screen", "Finder", "Performance", "Privacy & Security", "Notifications", "Battery", "Software Update", "Customize", "Focus", "Always On Display", "Plugins"] {
            let (mut ca, mut cb) = (new(), new());
            for c in [&mut ca, &mut cb] {
                (c.sys.active, c.sys.on_top, c.sys.cpu) = (51_319_764_736, vec![isize::MAX], f32::NAN)
            }
            let (mut a, mut b) = (Settings::new(page), Sealed::open(1, None, page).unwrap());
            let (w, h) = Settings::size(&ca.th);
            let (w, h) = (w + 128., h + 128.);
            let (mut ka, mut kb) = (Canvas::recording(w as u32, h as u32, 1.), Canvas::recording(w as u32, h as u32, 1.));
            let (mut ma, mut mb) = (Mem::default(), Mem::default());
            let mut last = ca.cfg.clone();
            for n in 0..90 {
                let mut i = Input { focused: true, inside: true, mouse: (300. + rnd(w as u32 - 380) as f32, 110. + rnd(h as u32 - 190) as f32), ..Default::default() };
                if n % 9 == 0 {
                    i.wheel = if rnd(3) == 0 { 2. } else { -3. }
                }
                for step in 0..3 {
                    (i.pressed, i.down, i.released) = (step == 1, step == 1, step == 2);
                    let bd = ca.wall.clone();
                    ka.clear();
                    let mut u = Ui::new(&mut ka, &i, &mut ma, &mut ca, 0.05, bd);
                    let ra = a.draw(&mut u, w, h);
                    u.finish();
                    let bd = cb.wall.clone();
                    kb.clear();
                    let mut u = Ui::new(&mut kb, &i, &mut mb, &mut cb, 0.05, bd);
                    let rb = b.draw(&mut u, w, h).unwrap();
                    u.finish();
                    let (sa, sb) = (said(std::mem::take(&mut ca.cmds)), said(std::mem::take(&mut cb.cmds)));
                    assert_eq!(sa, sb, "{page}, click {n} at {:?}", i.mouse);
                    assert!(ca.cfg == cb.cfg && ra == rb, "{page}, click {n} at {:?}: {} / {}", i.mouse, serde_json::to_string(&ca.cfg).unwrap(), serde_json::to_string(&cb.cfg).unwrap());
                    assert_eq!((ca.sys.volume, ca.sys.muted), (cb.sys.volume, cb.sys.muted));
                    asked += (sa != serde_json::json!([])) as u32;
                    i.wheel = 0.
                }
                if std::mem::replace(&mut last, ca.cfg.clone()) != ca.cfg {
                    did += 1
                }
                (ca.th, cb.th) = (crate::theme::Theme::new(&ca.cfg), crate::theme::Theme::new(&cb.cfg));
                // a look that is another size ends this window, as it would for real
                if Settings::size(&ca.th) != (w - 128., h - 128.) {
                    break;
                }
            }
        }
        eprintln!("{did} changes, {asked} requests");
        assert!(asked > 20)
    }
    #[test]
    fn nonsense_isnt_drawn() {
        let cfg = crate::config::Config::default();
        let th = crate::theme::Theme::new(&cfg);
        let wall = Backdrop::new(&Arc::new(Pixmap::new(30, 20).unwrap()), 0., 0., 1.);
        let mut cx = Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: crate::icons::IconStore::new(|| {}), wall, walls: Default::default(), screen: (300., 200.), scale: 1., picture: None, runner: None, mods: Default::default() };
        let (i, mut m, bd) = (Input::default(), Mem::default(), cx.wall.clone());
        let mut c = Canvas::recording(300, 200, 1.);
        let mut x = 7u32;
        for n in 0..3000u32 {
            let d: Vec<u8> = (0..n % 90).map(|k| { x = x.wrapping_mul(1664525).wrapping_add(1013904223 + k); if k == 0 { (n % 22) as u8 } else { (x >> 24) as u8 } }).collect();
            c.clear();
            let mut u = Ui::new(&mut c, &i, &mut m, &mut cx, 0.02, bd.clone());
            let _ = bridge::draw(&d, &mut u, |_| None);
            u.finish();
            c.flush();
        }
    }
}
