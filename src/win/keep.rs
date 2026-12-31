//! Four things that remember: dust on forgotten apps, the Time Ribbon, What Is This?, and packed desktops.
use super::*;
use crate::deskpack::{self, Desk, Doc};
use crate::ribbon::{self, Book, Span};
use crate::views::{packing::Packing, ribbon::Ribbon, what::{Point, What}};
use crate::what::Facts;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Keep {
    /// The day each app in the Dock was last open, counted from 1970
    seen: Option<HashMap<String, i64>>,
    today: i64,
    /// The Time Ribbon, once it has been read
    book: Option<Book>,
    beat: Option<Instant>,
    kept: Option<Instant>,
    asked: Option<Instant>,
}
/// Files opened lately: name and place, the latest first.
static LATELY: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
fn dusts() -> PathBuf { crate::config::dir().join("opened.json") }
fn band() -> PathBuf { crate::config::dir().join("ribbon.dat") }

/// Windows keeps a shortcut for each document that is opened.
fn lately(most: usize) -> Vec<(String, String)> {
    static KNOWN: Mutex<Option<HashMap<String, (std::time::SystemTime, String)>>> = Mutex::new(None);
    let Some(d) = crate::plat::known("Recent") else { return vec![] };
    let mut l: Vec<(std::time::SystemTime, PathBuf, String)> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().strip_suffix(".lnk")?.to_string();
        Some((e.metadata().ok()?.modified().ok()?, e.path(), n))
    }).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0));
    let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let k = k.get_or_insert_with(HashMap::new);
    if k.len() > 500 { k.clear() }
    l.into_iter().take(most).filter_map(|(t, p, _)| {
        let id = p.to_string_lossy().into_owned();
        let to = match k.get(&id) {
            Some((at, to)) if *at == t => to.clone(),
            _ => { let to = shield::target(&p).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(); k.insert(id, (t, to.clone())); to }
        };
        // where the shortcut leads tells the whole name: its own can have lost the ending
        let name = to.rsplit('\\').next().filter(|n| !n.is_empty())?.to_string();
        Some((name, to))
    }).collect()
}
/// This PC, without saying which: only good for telling whether two are the same.
fn this_pc() -> String {
    use sha2::{Digest, Sha256};
    let s = format!("simpledesk {} {}", std::env::var("COMPUTERNAME").unwrap_or_default(), std::env::var("USERPROFILE").unwrap_or_default());
    Sha256::digest(s.as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// Written beside the old one first, so that a PC that goes out in the middle loses nothing.
fn whole(p: &Path, d: &[u8]) -> std::io::Result<()> {
    let t = p.with_extension("new");
    std::fs::write(&t, d)?;
    std::fs::rename(&t, p)
}
impl Shell {
    /// Once a second.
    pub(super) fn keep(&mut self) {
        let now = views::ribbon::now();
        self.dusting(now.div_euclid(86_400));
        self.ribboning(now)
    }

    // ---------------------------------------------------------------- dust

    fn dusting(&mut self, day: i64) {
        if !self.cx.cfg.dust {
            if !self.cx.sys.unused.is_empty() { self.cx.sys.unused.clear() }
            return
        }
        let first = self.keep.seen.is_none();
        if first { self.keep.seen = Some(std::fs::read(dusts()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()) }
        let seen = self.keep.seen.as_mut().unwrap();
        let mut news = first || self.keep.today != day;
        self.keep.today = day;
        for w in &self.cx.sys.windows {
            if seen.get(&w.key) != Some(&day) { seen.insert(w.key.clone(), day); news = true }
        }
        for p in &self.cx.cfg.dock_pins {
            // the day it came into the Dock counts as well
            if !seen.contains_key(&p.key) { seen.insert(p.key.clone(), day); news = true }
        }
        if !news { return }
        let pins = &self.cx.cfg.dock_pins;
        seen.retain(|k, d| day - *d < 400 || pins.iter().any(|p| p.key == *k));
        self.cx.sys.unused = pins.iter().filter_map(|p| Some((p.key.clone(), (day - seen.get(&p.key)?).clamp(0, 9999) as u16))).filter(|x| x.1 > 0).collect();
        let b = serde_json::to_vec(seen).unwrap_or_default();
        std::thread::spawn(move || drop(whole(&dusts(), &b)));
        self.dirty(|v| matches!(v, V::Dock(_)))
    }
    fn dusted(&mut self, key: &str) {
        let day = self.keep.today;
        if let Some(s) = &mut self.keep.seen { s.insert(key.into(), day); }
        self.cx.sys.unused.remove(key);
        // written down with the next change
        self.keep.today = 0
    }

    // ---------------------------------------------------------------- the ribbon

    fn book(&mut self) -> &mut Book {
        self.keep.book.get_or_insert_with(|| {
            let mut b: Book = std::fs::read(band()).ok().and_then(|b| shield::unlock(&b)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            b.tidy(views::ribbon::now());
            b
        })
    }
    fn ribboning(&mut self, now: i64) {
        if !self.cx.cfg.ribbon || self.setup { return }
        if self.keep.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            self.keep.asked = Some(Instant::now());
            std::thread::spawn(|| { let l = lately(60); *LATELY.lock().unwrap_or_else(|e| e.into_inner()) = l });
        }
        if self.keep.beat.is_some_and(|t| t.elapsed() < Duration::from_millis(1900)) { return }
        self.keep.beat = Some(Instant::now());
        if idle() > Duration::from_secs(120) && !watched() { return }
        let Some(w) = self.cx.sys.windows.iter().find(|w| w.id == self.cx.sys.active && !w.min).cloned() else { return };
        if ribbon::secret(&w.app, &w.exe, &w.title) || w.key == "isender" || self.panes.iter().any(|p| matches!(p.v, V::Boot(_))) { return }
        let file = self.shown(&w);
        self.book().note(now, Span { key: w.key, app: w.app, exe: w.exe, title: w.title.chars().take(200).collect(), file, ..Default::default() });
        if self.keep.kept.is_none_or(|k| k.elapsed() > Duration::from_secs(60)) { self.ribbon_write() }
    }
    fn ribbon_write(&mut self) {
        self.keep.kept = Some(Instant::now());
        let Some(b) = self.keep.book.clone() else { return };
        std::thread::spawn(move || {
            static ONE: Mutex<()> = Mutex::new(());
            let _one = ONE.lock();
            if let Some(d) = serde_json::to_vec(&b).ok().and_then(|d| shield::lock(&d)) { let _ = whole(&band(), &d); }
        });
    }
    /// The file or folder a window shows, or nothing.
    fn shown(&self, w: &Win) -> String {
        if let Some(n) = self.find(w.id) {
            return match &self.panes[n].v { V::Finder(f) if Path::new(&f.path).is_absolute() => f.path.clone(), _ => String::new() }
        }
        let l = LATELY.lock().unwrap_or_else(|e| e.into_inner());
        ribbon::file_in(&w.title, &l).unwrap_or("").to_string()
    }
    fn ribbon_open(&mut self) {
        if self.panes.iter().any(|p| matches!(p.v, V::Ribbon(_)) && !p.dying) { return self.dismiss() }
        let b = if self.cx.cfg.ribbon { self.book().clone() } else { Book::default() };
        self.show(V::Ribbon(Ribbon::new(Arc::new(b), None)), Some(Ribbon::bounds(&self.cx)))
    }
    fn show(&mut self, v: V, area: Option<R>) {
        self.capture_screen(area);
        self.dismiss();
        self.catch(true);
        self.raise();
        self.panel(v);
    }

    // ---------------------------------------------------------------- what is this?

    /// The windows on the screen, the front one first, without ours that lie over everything.
    fn stack(&self) -> Vec<isize> {
        let mut l: Vec<isize> = vec![];
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
                    let mut c = 0u32;
                    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4);
                    let through = GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
                    if c == 0 && !through { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize) }
                }
            }
            TRUE
        }
        unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut l as *mut _ as isize)); }
        l.retain(|h| {
            if *h == self.catcher.0 as isize { return false }
            if self.decos.iter().any(|d| d.1.s.hwnd.0 as isize == *h) { return false }
            self.find(*h).is_none_or(|n| { let v = &self.panes[n].v; v.window() || matches!(v, V::Dock(_) | V::Bar(_) | V::Panel(_) | V::Island(_)) })
        });
        l
    }
    fn four_of(&self, h: isize) -> (i32, i32, i32, i32) {
        // our own windows have room for their shadow around them, and the Dock is smaller than its sheet
        if let Some(n) = self.find(h) {
            let p = &self.panes[n];
            let mut q = RECT::default();
            unsafe { let _ = GetWindowRect(p.s.hwnd, &mut q); }
            let s = self.cx.scale;
            return match &p.v {
                V::Dock(d) => d.shelf.map_or((0, 0, 0, 0), |k| ((k.x * s) as i32, (k.y * s) as i32, (k.right() * s) as i32, (k.bottom() * s) as i32)),
                v if v.window() => { let m = (M * s) as i32; (q.left + m, q.top + m, q.right - m, q.bottom - m) }
                _ => (q.left, q.top, q.right, q.bottom),
            }
        }
        let f = apps::frame(hw(h));
        (f.left, f.top, f.right, f.bottom)
    }
    fn quick(&self, h: isize) -> Facts {
        let mut f = Facts { id: h, rect: self.four_of(h), ..Default::default() };
        if let Some(n) = self.find(h) {
            let (key, app, about) = match &self.panes[n].v {
                V::Dock(_) => ("simpleos", "The Dock", "Your apps, the ones that are open, and the Trash. Hold an icon for more."),
                V::Bar(_) | V::Panel(_) => ("simpleos", "The Bar", "The menus of the app in front, and signs for sound, networks and the time. Every sign opens with a click."),
                V::Island(_) => ("simpleos", "The Island", "What is going on right now: music, timers, calls."),
                _ => ("", "", ""),
            };
            (f.key, f.app, f.about) = (key.into(), app.into(), about.into());
            if app.is_empty() {
                let w = self.cx.sys.windows.iter().find(|w| w.id == h);
                f.key = w.map_or("simpleos".into(), |w| w.key.clone());
                f.app = w.map_or("SimpleOS".into(), |w| w.app.clone());
                f.title = w.map(|w| w.title.clone()).unwrap_or_default()
            }
            return f
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hw(h), Some(&mut pid)); }
        f.pid = pid;
        f.exe = apps::exe_of(pid).unwrap_or_default();
        f.title = apps::title(hw(h));
        // a window that takes no messages from us belongs to somebody with more rights
        f.high = unsafe { PostMessageW(Some(hw(h)), WM_NULL, WPARAM(0), LPARAM(0)) }.is_err();
        match self.cx.sys.windows.iter().find(|w| w.id == h) {
            Some(w) => { f.key = w.key.clone(); f.app = w.app.clone(); if f.exe.is_empty() { f.exe = w.exe.clone() } }
            None => {
                f.key = f.exe.to_lowercase();
                f.app = apps::describe(&f.exe).unwrap_or_else(|| f.exe.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string());
                if f.app.is_empty() { f.app = "A window of Windows".into() }
            }
        }
        f
    }
    fn what_at(&mut self, p: (i32, i32)) {
        let hit = self.stack().into_iter().find(|h| { let q = self.four_of(*h); p.0 >= q.0 && p.0 < q.2 && p.1 >= q.1 && p.1 < q.3 && !matches!(apps::class(hw(*h)).as_str(), "Progman" | "WorkerW") });
        let s = self.cx.scale;
        let at = (p.0 as f32 / s, p.1 as f32 / s);
        let mut f = match hit {
            Some(h) => self.quick(h),
            None => Facts { app: "The Desktop".into(), key: "simpleos".into(), about: "Your files and widgets lie here. A right click shows what can be done with it.".into(), ..Default::default() },
        };
        // an icon in the Dock stands for its app
        if let Some(d) = self.panes.iter().find_map(|p| if let V::Dock(d) = &p.v { Some(d) } else { None }).filter(|_| f.app == "The Dock") {
            let near = d.spots.iter().filter(|x| (x.1.0 - at.0).abs() < x.1.2 / 2. + 3.).min_by(|a, b| (a.1.0 - at.0).abs().total_cmp(&(b.1.0 - at.0).abs())).map(|x| x.0.clone());
            if let Some(k) = near {
                let w = self.cx.sys.windows.iter().find(|w| w.key == k).cloned();
                let a = self.cx.sys.apps.iter().find(|a| a.key == k).cloned();
                if let Some(w) = w { f = if self.find(w.id).is_some() { Facts { app: w.app, key: w.key, title: w.title, ..Default::default() } } else { self.quick(w.id) } }
                else if let Some(a) = a { f = Facts { key: a.key, app: a.name, exe: a.exe, title: "Not open".into(), ..Default::default() } }
                else { let n = self.cx.cfg.dock_pins.iter().find(|p| p.key == k).map_or(k.clone(), |p| p.name.clone()); f = Facts { key: k, app: n, ..Default::default() } }
            }
        }
        if !f.ours() {
            let (tx, f) = (self.tx.clone(), f.clone());
            std::thread::spawn(move || find_out(f, &mut |f| tx.send(Upd::Facts(Box::new(f)))));
        }
        let v = What::new(f, at);
        let area = v.bounds(&self.cx);
        self.show(V::What(v), Some(area))
    }
    fn what_point(&mut self) {
        let t0 = Instant::now();
        let s = self.cx.scale;
        let list = self.stack().into_iter().filter(|h| !matches!(apps::class(hw(*h)).as_str(), "Progman" | "WorkerW")).map(|h| {
            let f = self.quick(h);
            let q = f.rect;
            (h, r(q.0 as f32 / s, q.1 as f32 / s, (q.2 - q.0) as f32 / s, (q.3 - q.1) as f32 / s), f.key, f.app, f.exe)
        }).filter(|x| x.1.w > 8. && x.1.h > 8.).collect();
        if trace_on() { eprintln!("  pointing {:?}", t0.elapsed()) }
        self.dismiss();
        self.panel(V::Point(Point::new(list)));
    }
    pub(super) fn what_known(&mut self, f: Facts) {
        for p in &mut self.panes {
            if let V::What(w) = &mut p.v { if w.f.id == f.id && w.f.exe == f.exe { w.f = f.clone(); p.s.dirty = true } }
        }
    }

    // ---------------------------------------------------------------- packed desktops

    fn pack_ask(&mut self) {
        let zoomed = |id: isize| unsafe { IsZoomed(hw(id)).as_bool() };
        let a = desk::work_area();
        let wins: Vec<Win> = self.cx.sys.windows.iter().filter(|w| !w.min && w.key != "about" && w.rect.2 > w.rect.0 && !ribbon::secret(&w.app, &w.exe, &w.title)).take(16).cloned().collect();
        let mut set = crate::zones::Set::take("", &wins, (a.left, a.top, a.right, a.bottom), zoomed);
        for s in &mut set.seats { s.path.clear() }
        if set.seats.is_empty() {
            return self.popup(Popup::Alert("No windows are open".into(), "Open what belongs together, put it where you like it, and pack it then.".into(), "OK".into(), Box::new(Cmd::Dismiss)));
        }
        // the shell's own windows know their folder; the others are found by their titles, on a thread
        let own: Vec<String> = wins.iter().map(|w| if self.find(w.id).is_some() { self.shown(w) } else { String::new() }).collect();
        let titles: Vec<String> = wins.iter().map(|w| if self.find(w.id).is_some() { String::new() } else { w.title.clone() }).collect();
        let d = Desk { name: set.title(), made: crate::clock::millis() / 1000, pc: this_pc(), dark: Some(self.cx.th.dark), seats: set.seats, ..Default::default() };
        let wall = self.cx.cfg.wall().cloned().map(PathBuf::from).filter(|p| p.is_file());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let l = lately(200);
            let mut d = d;
            for (i, (own, t)) in own.iter().zip(&titles).enumerate() {
                let p = if own.is_empty() { ribbon::file_in(t, &l).unwrap_or("").to_string() } else { own.clone() };
                let Ok(m) = std::fs::metadata(&p) else { continue };
                let name = p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(&p).to_string();
                if d.docs.iter().any(|x| x.path == p) || d.docs.len() >= deskpack::MANY || m.is_file() && (deskpack::runs(&name) || m.len() > deskpack::ONE) { continue }
                d.docs.push(Doc { name, path: p, seat: Some(i), folder: m.is_dir(), size: if m.is_file() { m.len() } else { 0 }, ..Default::default() })
            }
            tx.send(Upd::Packing(Box::new(Packing::pack(d, wall))))
        });
    }
    pub(super) fn pack_window(&mut self, v: Packing) {
        self.panes.retain(|p| !matches!(p.v, V::Packing(_)));
        self.window(V::Packing(Box::new(v)), w!("SimpleShell.packing"), "Packed Desktop", Packing::W, Packing::H)
    }
    fn packing(&mut self, f: impl Fn(&mut Packing)) {
        for p in &mut self.panes { if let V::Packing(v) = &mut p.v { f(v); p.s.dirty = true } }
    }
    fn pack_write(&mut self) {
        let Some((d, wall)) = self.panes.iter().find_map(|p| if let V::Packing(v) = &p.v { Some((v.d.clone(), v.wall_file.clone().filter(|_| v.wall))) } else { None }) else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut d = d;
            d.name = d.name.trim().to_string();
            if d.name.is_empty() { d.name = "Desktop".into() }
            let safe: String = d.name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c }).collect();
            let Some(to) = pick_save(safe.trim(), deskpack::END) else { return };
            let far = |k: f32| tx.send(Upd::Do(Cmd::App("pack-far".into(), k.to_string())));
            far(0.);
            let mut last = Instant::now();
            let r = deskpack::write(&d, wall.as_deref(), Path::new(&to), &mut |k| { if last.elapsed() > Duration::from_millis(60) { last = Instant::now(); far(k) } true });
            tx.send(Upd::Do(Cmd::App(if r.is_ok() { "pack-done" } else { "pack-err" }.into(), r.err().unwrap_or(to))))
        });
    }
    pub(super) fn pack_read(&mut self, p: String) {
        let tx = self.tx.clone();
        std::thread::spawn(move || match deskpack::read(Path::new(&p)) {
            Ok(d) => { let same = d.pc == this_pc(); tx.send(Upd::Packing(Box::new(Packing::open(d, p.into(), same)))) }
            Err(e) => tx.send(Upd::Do(Cmd::Show(Popup::Alert("This desktop can't be opened".into(), e, "OK".into(), Box::new(Cmd::Dismiss))))),
        });
    }
    fn pack_open(&mut self) {
        let Some((d, from, same, wall)) = self.panes.iter().find_map(|p| if let V::Packing(v) = &p.v { Some((v.d.clone(), v.from.clone()?, v.same, v.wall)) } else { None }) else { return };
        let tx = self.tx.clone();
        self.packing(|v| v.far = Some(0.4));
        std::thread::spawn(move || {
            let safe: String = d.name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c }).collect();
            let into = crate::plat::known("Documents").map_or_else(|| crate::config::dir().join("desks"), PathBuf::from).join("Packed Desktops").join(match safe.trim_matches([' ', '.']) { "" => "Desktop", s => s });
            let mut d = d;
            for x in &mut d.docs { if x.off { x.entry.clear(); x.path.clear() } }
            match deskpack::unpack(&from, &d, same, &into, wall && !same) {
                Ok((l, w)) => tx.send(Upd::Unpacked(Box::new((d, l, w)))),
                Err(e) => tx.send(Upd::Do(Cmd::App("pack-err".into(), e))),
            }
        });
    }
    /// The documents are there: everything opens and goes to its place.
    pub(super) fn unpacked(&mut self, d: Desk, files: Vec<Option<PathBuf>>, wall: Option<PathBuf>) {
        for p in &mut self.panes { if matches!(p.v, V::Packing(_)) { p.dying = true } }
        if let Some(w) = wall {
            self.cx.cfg.set_wall(Some(w.to_string_lossy().into_owned()));
            self.cx.cfg.live = None;
            self.exec(Cmd::ConfigChanged, 0)
        }
        let mut seats = d.seats.clone();
        let mut open: Vec<(usize, String)> = vec![];
        for (x, f) in d.docs.iter().zip(files) {
            let (Some(i), Some(f)) = (x.seat, f) else { continue };
            open.push((i, f.to_string_lossy().into_owned()))
        }
        // the same app can go by another key on another PC
        for s in &mut seats {
            if !self.cx.sys.apps.iter().any(|a| a.key == s.key) { if let Some(a) = self.cx.sys.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&s.name)) { s.key = a.key.clone() } }
        }
        self.set_out(seats, open)
    }

    /// What the names of this file do.
    pub(super) fn keeps(&mut self, k: &str, a: String) {
        match k {
            "dusted" => self.dusted(&a),
            "ribbon" => self.ribbon_open(),
            "ribbon-on" => { self.cx.cfg.ribbon = true; self.exec(Cmd::ConfigChanged, 0); self.dismiss(); self.ribbon_open() }
            "ribbon-off" => {
                self.cx.cfg.ribbon = false;
                self.keep.book = None;
                let _ = std::fs::remove_file(band());
                self.exec(Cmd::ConfigChanged, 0);
                self.dismiss()
            }
            "ribbon-forget" => {
                let Some((x, y)) = a.split_once(' ').and_then(|x| Some((x.0.parse().ok()?, x.1.parse().ok()?))) else { return };
                self.book().forget(x, y);
                self.ribbon_write();
                let b = Arc::new(self.book().clone());
                for p in &mut self.panes { if let V::Ribbon(v) = &mut p.v { v.book = b.clone(); p.s.dirty = true } }
            }
            "ribbon-back" => {
                let Ok(s) = serde_json::from_str::<Span>(&a) else { return };
                // what is still open comes to the front
                let there = self.cx.sys.windows.iter().find(|w| w.key == s.key && (w.title == s.title || !s.file.is_empty() && self.shown(w) == s.file)).map(|w| w.id);
                let p = Path::new(&s.file);
                if let Some(id) = there { self.exec(Cmd::Activate(id), 0) }
                else if s.key == "finder" { self.exec(Cmd::Finder(if p.is_dir() { s.file } else { String::new() }), 0) }
                else if !s.file.is_empty() && p.exists() && !deskpack::runs(&s.file) { self.exec(Cmd::Open(s.file), 0) }
                else { let path = self.cx.sys.apps.iter().find(|a| a.key == s.key).map_or(s.exe, |a| a.path.clone()); self.exec(Cmd::Launch(s.key, path), 0) }
            }
            "what" => self.what_point(),
            "what-here" => { let c = cursor(); if self.panes.iter().any(|p| matches!(p.v, V::What(_)) && !p.dying) { self.dismiss() } else { self.what_at(c) } }
            "what-at" => if let Some(p) = a.split_once(' ').and_then(|x| Some((x.0.parse().ok()?, x.1.parse().ok()?))) { self.what_at(p) },
            "pack" => self.pack_ask(),
            "pack-write" => self.pack_write(),
            "pack-open" => self.pack_open(),
            "pack-file" => self.pack_read(a),
            "pack-far" => { let k = a.parse().unwrap_or(0.); self.packing(|v| v.far = Some(k)) }
            "pack-err" => self.packing(|v| { v.far = None; v.err = a.clone() }),
            "pack-done" => {
                for p in &mut self.panes { if matches!(p.v, V::Packing(_)) { p.dying = true } }
                let dir = Path::new(&a).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                let n = Path::new(&a).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let mut t = notify::Toast::new("Packed Desktop", &format!("“{n}” is packed"), "Open the file to have everything back.").icon("package");
                t.ask = Some(Cmd::Finder(dir));
                t.words = ("Show in Finder".into(), "OK".into());
                self.queue.push_back(t)
            }
            _ => {}
        }
    }
}
/// The slow part: who made it, how much it uses, how big it is.
fn find_out(mut f: Facts, tell: &mut dyn FnMut(Facts)) {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::ProcessStatus::*;
    let low = f.exe.to_lowercase();
    f.about = apps::describe(&f.exe).unwrap_or_default();
    unsafe {
        if let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let name = low.rsplit('\\').next().unwrap_or("").to_string();
            let mut ok = f.pid != 0 && Process32FirstW(s, &mut e).is_ok();
            while ok {
                let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
                let pid = e.th32ProcessID;
                if String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase() == name && (pid == f.pid || apps::exe_of(pid).is_some_and(|x| x.to_lowercase() == low)) {
                    if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                        let mut m = PROCESS_MEMORY_COUNTERS::default();
                        if GetProcessMemoryInfo(h, &mut m, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32).is_ok() { f.mem += m.WorkingSetSize as u64; f.parts += 1 }
                        let (mut a, mut b, mut k, mut u) = Default::default();
                        if pid == f.pid && GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u).is_ok() {
                            let began = (((a.dwHighDateTime as u64) << 32) | a.dwLowDateTime as u64) / 10_000_000;
                            // Windows counts from 1601
                            f.age = Some((crate::clock::millis().max(0) as u64 / 1000 + 11_644_473_600).saturating_sub(began))
                        }
                        let _ = CloseHandle(h);
                    }
                }
                ok = Process32NextW(s, &mut e).is_ok()
            }
            let _ = CloseHandle(s);
        }
    }
    tell(f.clone());
    // programs of Windows are signed in its catalog, which isn't looked at here: their place says enough
    f.maker = Some(shield::signer(Path::new(&f.exe)).or_else(|| f.windows().then(|| "Microsoft Windows".into())));
    tell(f.clone());
    let dir = Path::new(&f.exe).parent().map(Path::to_path_buf).unwrap_or_default();
    let l = dir.to_string_lossy().to_lowercase();
    // only a folder that is the app's own: beside it could lie anything
    if let Some(root) = ["\\program files\\", "\\program files (x86)\\", "\\appdata\\local\\programs\\"].iter().find_map(|r| { let i = l.find(r)? + r.len(); let s = dir.to_string_lossy(); let e = s.get(i..)?.find('\\').map_or(s.len(), |k| i + k); Some(PathBuf::from(s.get(..e)?)) }).filter(|_| !f.windows() && !l.contains("\\windowsapps")) {
        let (mut sum, mut n, mut todo) = (0u64, 0, vec![root]);
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                n += 1;
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() { todo.push(e.path()) } else { sum += m.len() }
            }
            if n > 60_000 { return }
        }
        f.size = Some(sum);
        tell(f)
    }
}
