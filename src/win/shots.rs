//! Pictures and recordings of the screen, the clipboard history, and the volume of each app: the shell's side of them.
use super::*;
use shot::{Mode, Pick};

/// Where it goes, and under which name.
fn place(video: bool, h: &shot::Habits) -> std::path::PathBuf {
    let own = match h.to.as_str() { "desktop" => shellio::known("Desktop"), "documents" => shellio::known("Documents"), _ => None }.map(std::path::PathBuf::from);
    let n = chrono::Local::now().format(if video { "Screen Recording %Y-%m-%d at %H.%M.%S" } else { "Screenshot %Y-%m-%d at %H.%M.%S" }).to_string();
    let ending = if video { "mp4" } else if h.jpeg { "jpg" } else { "png" };
    if let Some(d) = own { return finder::unique(&d, &n, ending) }
    let d = shellio::known(if video { "Videos" } else { "Pictures" }).map(std::path::PathBuf::from).or_else(crate::plat::downloads).unwrap_or_else(dir).join(if video { "Screen Recordings" } else { "Screenshots" });
    let _ = std::fs::create_dir_all(&d);
    finder::unique(&d, &n, ending)
}
/// Reads the words in a picture with Windows' own reader. Nothing leaves the computer.
fn words(p: &Pixmap) -> std::result::Result<String, String> {
    use windows::Graphics::Imaging::*;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    let go = || -> Result<String> {
        let e = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let most = OcrEngine::MaxImageDimension()?;
        let p = if p.width().max(p.height()) > most { shrink(p.clone(), most) } else { p.clone() };
        let b: Vec<u8> = p.data().chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], 255]).collect();
        let w = DataWriter::new()?;
        w.WriteBytes(&b)?;
        let s = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.width() as i32, p.height() as i32)?;
        let r = e.RecognizeAsync(&s)?.join()?;
        Ok(r.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| t.to_string()).collect::<Vec<_>>().join("\n"))
    };
    go().map_err(|_| "Windows can't read text in pictures yet. Settings › Time & Language › Language & Region adds it for your language.".into())
}
fn picture(p: &str) -> Option<Pixmap> {
    decode(&std::fs::read(p).ok()?, 16_000)
}
impl Shell {
    pub(super) fn shot(&mut self, a: &str) {
        if let Some(p) = a.strip_prefix("draw:") {
            for t in self.panes.iter_mut().filter(|p| matches!(p.v, V::Thumb(_))) {
                t.dying = true
            }
            let Some(m) = markup::Markup::open(p) else { return };
            let (w, h) = markup::Markup::SIZE;
            let t = m.title();
            return self.window(V::Markup(Box::new(m)), w!("SimpleShell.markup"), &t, w, h);
        }
        if let Some(p) = a.strip_prefix("copy:") {
            let p = p.to_string();
            std::thread::spawn(move || {
                if let Some(i) = picture(&p) {
                    clips::put_picture(&i)
                }
                let _ = std::fs::remove_file(p);
            });
            return;
        }
        if let Some(p) = a.strip_prefix("text:") {
            let i = picture(p);
            let _ = std::fs::remove_file(p);
            if let Some(i) = i { self.read_words(i) }
            return;
        }
        if a == "folder" {
            let p = place(false, &Default::default()).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            return self.exec(Cmd::Finder(p), 0);
        }
        // what waits for its time doesn't come
        if a == "no" || self.later.is_some() {
            self.later = None;
            for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Rec(_))) { p.dying = true }
            return
        }
        // the same key ends a recording
        if a == "stop" || self.reel.is_some() {
            if let Some(r) = &self.reel {
                r.stop()
            }
            return;
        }
        if self.setup || self.panes.iter().any(|p| matches!(p.v, V::Boot(_)) || matches!(p.v, V::Shot(_)) && !p.dying) {
            return;
        }
        self.panes.retain(|p| !matches!(p.v, V::Thumb(_)));
        // with every menu that is open right now
        let Some(p) = surface::whole(self.px.0, self.px.1, a == "screen:now" && self.cx.cfg.shot.pointer) else { return };
        let p = Arc::new(p);
        // the apps in the Dock that have windows: one that isn't put away first
        let its = dock::items(&self.cx);
        let tiles = self.panes.iter().find_map(|p| if let V::Dock(d) = &p.v { Some(d) } else { None }).map_or(vec![], |d| its.into_iter().filter(|i| !i.wins.is_empty()).filter_map(|mut i| {
            let (x, y, z) = *d.spots.get(&i.key)?;
            i.wins.sort_by_key(|w| self.cx.sys.windows.iter().position(|x| x.id == *w && !x.min).unwrap_or(usize::MAX));
            Some((R::center(x, y, z, z), i.name, i.wins))
        }).collect());
        self.dismiss();
        if a == "screen:now" {
            return self.shot_now(Pick::Picture(0, 0, self.px.0, self.px.1), p);
        }
        let s = if a == "quick" { let mut s = shot::Shot::new(p, Mode::Area); s.quick = true; s } else { shot::Shot::tool(p, (!a.is_empty()).then(|| Mode::named(a)), &self.cx.cfg.shot, self.cx.screen, tiles) };
        self.panel(V::Shot(Box::new(s)));
    }
    /// Copies the words in a picture.
    fn read_words(&mut self, i: Pixmap) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            shellio::com();
            let r = words(&i);
            match r {
                Ok(t) if t.trim().is_empty() => tx.send(Upd::Tell("No text was found".into(), "There are no words in this picture that Windows can read.".into())),
                Ok(t) => {
                    shellio::set_clip_text(&t);
                    tx.send(Upd::Toast(notify::Toast::new("Screenshot", "Text copied", &fit(&t.replace('\n', " "), F(12., REG), 420., false)).icon("scan-text")))
                }
                Err(e) => tx.send(Upd::Tell("The text wasn't copied".into(), e)),
            }
        });
    }
    /// The time is up: takes the picture, or begins to record.
    pub(super) fn shot_go(&mut self, n: u32) {
        let Some((_, k)) = self.later.take_if(|l| l.0 == n) else { return };
        for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Rec(_))) { p.dying = true; p.fade = 0.; p.s.hide() }
        if let Some(p) = surface::whole(self.px.0, self.px.1, self.cx.cfg.shot.pointer) { self.shot_now(k, Arc::new(p)) }
    }
    /// Something was chosen: at once, or after the seconds somebody wants to have before.
    pub(super) fn shot_done(&mut self, k: Pick, all: Arc<Pixmap>) {
        self.dismiss();
        let mut ms = self.cx.cfg.shot.wait as u64 * 1000;
        let wait = self.cx.cfg.shot.wait;
        if let Pick::Window(id) | Pick::RecordWindow(id) = k {
            // one that was put away comes back first
            unsafe { if IsIconic(hw(id)).as_bool() { let _ = ShowWindow(hw(id), SW_SHOWNOACTIVATE); ms = ms.max(700) } }
        }
        if ms == 0 { return self.shot_now(k, all) }
        self.shot_n += 1;
        let (n, tx) = (self.shot_n, self.tx.clone());
        self.later = Some((n, k));
        if wait > 0 { if let Some(id) = self.panel(V::Rec(shot::Rec { since: Instant::now(), wait })) { unsafe { let _ = SetWindowDisplayAffinity(hw(id), WDA_EXCLUDEFROMCAPTURE); } } }
        std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(ms)); tx.send(Upd::ShotGo(n)) });
    }
    /// Takes it out of the picture of the screen.
    fn shot_now(&mut self, k: Pick, all: Arc<Pixmap>) {
        let h = self.cx.cfg.shot.clone();
        let p = match k {
            Pick::Words(x, y, w, h) => {
                if let Some(p) = shot::cut(&all, x, y, w, h) { self.read_words(p) }
                return;
            }
            Pick::Record(..) | Pick::RecordWindow(_) => {
                let what = match k { Pick::RecordWindow(id) => reel::What::Window(id), Pick::Record(x, y, w, h) => reel::What::Part(x, y, w, h), _ => return };
                // the bar has a button to stop; only where there is none, a pill of its own has one
                self.cx.sys.filming = true;
                self.dirty(|v| matches!(v, V::Bar(_)));
                let bar = self.cx.th.fam == Fam::Mac && self.panes.iter().any(|p| matches!(p.v, V::Bar(_)));
                if let Some(id) = (!bar).then(|| self.panel(V::Rec(shot::Rec { since: Instant::now(), wait: 0 }))).flatten() {
                    unsafe {
                        // seen by people, not by the recording; Windows before 2004 can't do that and shows black instead
                        let _ = SetWindowDisplayAffinity(hw(id), WDA_EXCLUDEFROMCAPTURE);
                    }
                }
                self.reel = Some(reel::Reel::begin(self.tx.clone(), what, place(true, &h), h.pointer));
                return;
            }
            Pick::Picture(x, y, w, h) => shot::cut(&all, x, y, w, h),
            Pick::Window(id) => match self.find(id) {
                Some(n) => Some(self.panes[n].s.picture()),
                None => {
                    let f = apps::frame(hw(id));
                    let on = f.left >= 0 && f.top >= 0 && f.right <= self.px.0 && f.bottom <= self.px.1;
                    let seen = || shot::cut(&all, f.left, f.top, f.right - f.left, f.bottom - f.top);
                    // the one in front as it is on the screen, title bar of ours included; others from behind what covers them
                    if on && self.cx.sys.windows.iter().find(|w| !w.min).is_some_and(|w| w.id == id) {
                        seen()
                    } else {
                        surface::capture(hw(id)).and_then(|(p, q)| shot::cut(&p, f.left - q.left, f.top - q.top, f.right - f.left, f.bottom - f.top)).or_else(seen)
                    }
                }
            },
        };
        let Some(p) = p else { return };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            clips::put_picture(&p);
            if h.to == "clipboard" { return tx.send(Upd::Toast(notify::Toast::new("Screenshot", "Copied", "The picture is on the clipboard.").icon("clipboard"))) }
            let to = place(false, &h);
            let b = if h.jpeg { crate::pictures::to_jpeg(&p, 92) } else { p.encode_png().map_err(|e| e.to_string()) };
            let r = b.and_then(|b| std::fs::write(&to, b).map_err(|e| e.to_string()));
            tx.send(Upd::Shot(r.map(|_| to.to_string_lossy().to_string()), Arc::new(p)))
        });
    }
    pub(super) fn shot_saved(&mut self, r: std::result::Result<String, String>, p: Arc<Pixmap>) {
        match r {
            Ok(path) => {
                self.panes.retain(|p| !matches!(p.v, V::Thumb(_)));
                if self.cx.cfg.shot.to == "open" { return self.shot(&format!("draw:{path}")) }
                if !self.cx.cfg.shot.thumb { return }
                self.panel(V::Thumb(shot::Thumb::new(&p, &path)));
            }
            Err(e) => self.popup(Popup::Alert("The picture wasn't saved".into(), format!("It's still on the clipboard, so you can paste it. {e}"), "OK".into(), Box::new(Cmd::Dismiss))),
        }
    }
    pub(super) fn reel_done(&mut self, r: std::result::Result<String, String>) {
        self.reel = None;
        self.cx.sys.filming = false;
        self.dirty(|v| matches!(v, V::Bar(_)));
        for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Rec(_))) {
            p.dying = true
        }
        match r {
            Ok(p) => {
                let mut t = notify::Toast::new("Screenshot", "Recording saved", "Click to watch it.").icon("video");
                t.go = Some(Cmd::Open(p));
                self.queue.push_back(t)
            }
            Err(e) => self.popup(Popup::Alert("Nothing was recorded".into(), e, "OK".into(), Box::new(Cmd::Dismiss))),
        }
    }
    // ---------------------------------------------------------------- clipboard history

    pub(super) fn clip(&mut self, n: u32, a: &str) {
        match (a, crate::clips::get(n)) {
            ("paste" | "copy", Some(c)) => {
                self.dismiss();
                let paste = a == "paste" && self.cx.sys.active != 0;
                std::thread::spawn(move || {
                    clips::put(&c);
                    if paste {
                        clips::paste()
                    }
                });
            }
            ("paste" | "copy", None) => {}
            _ => {
                crate::clips::change(n, a);
                self.dirty(|v| matches!(v, V::Clips(_)))
            }
        }
    }
    // ---------------------------------------------------------------- volumes

    pub(super) fn voices(&mut self, mut l: Vec<Voice>) {
        for v in &mut l {
            v.name = if v.key == voices::SYSTEM {
                "System Sounds".into()
            } else if let Some(a) = self.cx.sys.apps.iter().find(|a| !a.exe.is_empty() && a.exe.eq_ignore_ascii_case(&v.key)) {
                a.name.clone()
            } else if let Some(w) = self.cx.sys.windows.iter().find(|w| w.exe.eq_ignore_ascii_case(&v.key)) {
                w.app.clone()
            } else {
                let n = std::path::Path::new(&v.exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let mut c = n.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        }
        if l != self.cx.sys.voices {
            self.cx.sys.voices = l;
            self.dirty(|v| matches!(v, V::Control(_) | V::Settings(_)))
        }
    }
}
