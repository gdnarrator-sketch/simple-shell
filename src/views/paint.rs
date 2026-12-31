//! Simple Paint: brushes, layers, and frames that turn into a film.
use super::window;
use crate::gfx::*;
use crate::paint::{Art, Brush, P};
use crate::sys::*;
use crate::tweak::{from_hsv, hex, to_hsv};
use crate::ui::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Brush(Brush),
    Fill,
    Line,
    Box,
    Oval,
    Pick,
    Hand,
}
const TOOLS: [(Tool, &str, &str); 11] = [
    (Tool::Brush(Brush::Pen), "brush", "Brush, B"),
    (Tool::Brush(Brush::Pencil), "pencil", "Pencil, P"),
    (Tool::Brush(Brush::Marker), "highlighter", "Marker, M"),
    (Tool::Brush(Brush::Air), "spray-can", "Airbrush, A"),
    (Tool::Brush(Brush::Eraser), "eraser", "Eraser, E"),
    (Tool::Fill, "paint-bucket", "Fill, G"),
    (Tool::Line, "minus", "Line, L"),
    (Tool::Box, "square", "Box, R. Shift makes it even"),
    (Tool::Oval, "circle", "Oval, O. Shift makes it round"),
    (Tool::Pick, "pipette", "Take a color, I"),
    (Tool::Hand, "hand", "Move around, H"),
];
const KEYS: &str = "bpmaeglroih";
const SWATCHES: [u32; 16] = [0x111113, 0x5b5b60, 0xa9a9ae, 0xffffff, 0x8b4a2b, 0xe5352b, 0xff8a1f, 0xffd02e, 0x3fb950, 0x0f7b5f, 0x2fb7d6, 0x1f6fff, 0x4b3bbf, 0x9a4bdb, 0xff5fa2, 0xf3c9a5];
const SIZES: [(&str, &str, u32, u32); 6] = [("Screen", "1920 × 1080", 1920, 1080), ("Square", "2048 × 2048", 2048, 2048), ("Phone", "1080 × 1920", 1080, 1920), ("Paper", "A4, 2480 × 3508", 2480, 3508), ("4K", "3840 × 2160", 3840, 2160), ("Pixel art", "64 × 64", 64, 64)];
pub const ENDING: &str = "simplepaint";
/// Whether a file is a project of ours, going by its name.
pub fn ours(p: &str) -> bool {
    p.rsplit_once('.').is_some_and(|x| x.1.eq_ignore_ascii_case(ENDING))
}
/// Where paintings are kept.
fn home() -> Option<PathBuf> {
    crate::plat::known("Pictures").map(|p| Path::new(&p).join("Simple Paint"))
}
#[derive(PartialEq, Clone)]
struct Stroke {
    from: P,
    /// Shapes are pulled from one corner to the other
    shape: bool,
    pts: Vec<P>,
}
pub struct Paint {
    art: Option<Art>,
    name: String,
    file: Option<PathBuf>,
    tool: Tool,
    hsv: [f32; 3],
    code: String,
    lately: Vec<[u8; 3]>,
    size: f32,
    see: f32,
    fill: bool,
    stroke: Option<Stroke>,
    zoom: f32,
    /// How far the middle of the picture is from the middle of the window
    pan: P,
    grab: Option<P>,
    /// The strip with the frames
    film: bool,
    onion: bool,
    playing: Option<f32>,
    fps: f32,
    fade: Option<f32>,
    small: HashMap<(usize, usize), (u64, Arc<Pixmap>)>,
    ghost: Option<(usize, u64, Arc<Pixmap>)>,
    mixer: Option<(u32, Arc<Pixmap>)>,
    hues: Arc<Pixmap>,
    shelf: Option<Vec<(PathBuf, String, Option<Arc<Pixmap>>)>>,
    busy: Arc<std::sync::Mutex<Option<String>>>,
    note: (String, f32),
    kept: std::time::Instant,
    /// Tests and pictures don't write anything
    pub keeps: bool,
}
impl Paint {
    pub const SIZE: (f32, f32) = (1160., 740.);
    pub fn new(path: &str) -> Paint {
        let hues = Pixmap::from_vec((0..180).flat_map(|i| { let c = from_hsv([i as f32 / 180., 1., 1.]); [c.0, c.1, c.2, 255] }).collect(), tiny_skia::IntSize::from_wh(180, 1).unwrap()).unwrap();
        let mut p = Paint { art: None, name: "Untitled".into(), file: None, tool: Tool::Brush(Brush::Pen), hsv: to_hsv(rgb(0x1f6fff)), code: String::new(), lately: vec![], size: 14., see: 1., fill: false, stroke: None, zoom: 0., pan: (0., 0.), grab: None, film: false, onion: true, playing: None, fps: 8., fade: None, small: HashMap::new(), ghost: None, mixer: None, hues: Arc::new(hues), shelf: None, busy: Default::default(), note: (String::new(), 0.), kept: std::time::Instant::now(), keeps: true };
        if !path.is_empty() { p.open(Path::new(path)) }
        p
    }
    pub fn title(&self) -> &str {
        if self.art.is_some() { &self.name } else { "Paint" }
    }
    pub fn start(&mut self, a: Art) {
        (self.art, self.zoom, self.pan) = (Some(a), 0., (0., 0.));
        self.small.clear();
        self.ghost = None
    }
    pub fn open(&mut self, p: &Path) {
        self.keep();
        let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or("Untitled".into());
        if ours(&p.to_string_lossy()) {
            match std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| Art::open(&b)) {
                Ok((a, fps)) => {
                    self.film = a.frames.len() > 1;
                    self.start(a);
                    (self.name, self.file, self.fps) = (name, Some(p.into()), fps)
                }
                Err(e) => self.say(&e),
            }
            return;
        }
        // a picture: it goes on as a project, the file itself stays as it is
        match std::fs::read(p).ok().and_then(|b| decode(&b, 4096)) {
            Some(i) => {
                self.start(Art::from(i));
                (self.name, self.file) = (name, None)
            }
            None => self.say("This picture can't be opened."),
        }
    }
    /// Writes the project if anything changed. It is done on leaving too, so nothing gets lost.
    pub fn keep(&mut self) -> bool {
        if !self.keeps {
            return true;
        }
        if self.art.as_ref().is_none_or(|a| !a.changed) { return true }
        let Some(to) = self.place() else { return false };
        let Some(a) = self.art.as_mut() else { return true };
        let r = a.save(&to, self.fps);
        a.changed = r.is_err();
        match r {
            Ok(()) => {
                self.name = to.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.file = Some(to);
                self.shelf = None;
                true
            }
            Err(e) => { self.say(&format!("It couldn't be saved: {e}")); false }
        }
    }
    fn place(&self) -> Option<PathBuf> {
        self.file.clone().or_else(|| {
            let d = home().filter(|d| std::fs::create_dir_all(d).is_ok())?;
            Some(super::finder::unique(&d, &self.name, ENDING))
        })
    }
    /// Every minute, on the side, in case the power goes.
    fn often(&mut self) {
        if !self.keeps || self.stroke.is_some() || self.playing.is_some() || self.kept.elapsed().as_secs() < 60 || self.art.as_ref().is_none_or(|a| !a.changed) { return }
        self.kept = std::time::Instant::now();
        let Some(to) = self.place() else { return };
        let Some(a) = self.art.as_mut() else { return };
        let (b, fps) = (a.twin(), self.fps);
        a.changed = false;
        self.name = to.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.file = Some(to.clone());
        let busy = self.busy.clone();
        std::thread::spawn(move || if let Err(e) = b.save(&to, fps) { *busy.lock().unwrap() = Some(format!("It couldn't be saved: {e}")) });
    }
    fn say(&mut self, s: &str) {
        self.note = (s.into(), 3.)
    }
    /// From the menu of the Export button.
    pub fn export(&mut self, what: &str) {
        let Some(a) = &self.art else { return };
        let Some(d) = home().filter(|d| std::fs::create_dir_all(d).is_ok()) else { return self.say("Your Pictures folder can't be written to.") };
        let to = super::finder::unique(&d, &self.name, what);
        let good = format!("Saved in Pictures, Simple Paint: {}", to.file_name().unwrap_or_default().to_string_lossy());
        let r = match what {
            "png" => a.flat(a.frame).encode_png().map_err(|e| e.to_string()),
            "jpg" => {
                // no see-through parts in a JPEG: white is behind them
                let mut p = Pixmap::new(a.w, a.h).unwrap();
                p.fill(tiny_skia::Color::WHITE);
                p.draw_pixmap(0, 0, a.flat(a.frame).as_ref(), &Default::default(), Default::default(), None);
                crate::pictures::to_jpeg(&p, 92)
            }
            _ => {
                // films take a while, so they are made on the side
                let frames: Vec<_> = (0..a.frames.len()).map(|n| Arc::new(a.flat(n))).collect();
                let (fps, busy, gif) = (self.fps, self.busy.clone(), what == "gif");
                self.say("Making the film…");
                std::thread::spawn(move || {
                    let r = if gif { crate::paint::gif(&frames, fps).and_then(|b| std::fs::write(&to, b).map_err(|e| e.to_string())) } else { crate::plat::film(&to, &frames, fps) };
                    *busy.lock().unwrap() = Some(r.map_or_else(|e| format!("That didn't work: {e}"), |_| good));
                    if let Some(w) = super::terminal::WAKE.get() { w() }
                });
                return;
            }
        };
        match r.and_then(|b| std::fs::write(&to, b).map_err(|e| e.to_string())) {
            Ok(()) => self.say(&good),
            Err(e) => self.say(&format!("That didn't work: {e}")),
        }
    }
    /// Something from the side arrived.
    pub fn fresh(&self) -> bool {
        self.busy.lock().unwrap().is_some()
    }
    fn col(&self) -> [u8; 3] {
        let c = from_hsv(self.hsv);
        [c.0, c.1, c.2]
    }
    fn used(&mut self) {
        let c = self.col();
        self.lately.retain(|x| *x != c);
        self.lately.insert(0, c);
        self.lately.truncate(8)
    }

    // ---------------------------------------------------------------- the window

    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        if let Some(s) = self.busy.lock().unwrap().take() { self.note = (s, 4.) }
        self.often();
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let tb = r(q.x, q.y, q.w, 52.);
        if self.art.is_none() {
            self.shelf(ui, r(q.x, tb.bottom(), q.w, q.h - 52.))
        } else {
            self.easel(ui, q)
        }
        let area = r(q.x, tb.bottom(), q.w, q.h - 52.);
        if self.note.1 > 0. {
            self.note.1 -= ui.dt;
            ui.m.animating = true;
            let f = F(12.5, MED);
            let a = (self.note.1 / 0.2).clamp(0., 1.);
            let t = R::center(area.cx(), area.y + 26., measure(&self.note.0, f) + 26., 28.);
            ui.c.rr(t, 14., Col::BLACK.a(0.72 * a));
            ui.c.text(t, &self.note.0, f, Col::WHITE.a(a), Al::C);
        }
        let (_, rr) = ui.button_room(true);
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.i.pressed && ui.m.active == 0 && tb.has(ui.i.mouse) {
            if ui.i.dbl { return 3 }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    /// New paintings, and the ones that are there.
    fn shelf(&mut self, ui: &mut Ui, a: R) {
        let th = ui.cx.th.clone();
        if self.shelf.is_none() {
            let mut v: Vec<(std::time::SystemTime, PathBuf)> = home().filter(|_| self.keeps).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter(|e| ours(&e.file_name().to_string_lossy())).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
            v.sort_by(|a, b| b.0.cmp(&a.0));
            v.truncate(60);
            self.shelf = Some(v.into_iter().map(|(_, p)| { let n = p.file_stem().unwrap_or_default().to_string_lossy().into_owned(); let i = Art::look(&p).map(Arc::new); (p, n, i) }).collect())
        }
        let l = self.shelf.clone().unwrap();
        ui.c.text(r(a.x + 40., a.y - 40., 300., 28.), "", F(13., REG), th.text, Al::L);
        let (pad, gap) = (40., 18.);
        let iw = a.w - 2. * pad;
        let cw = (iw - 5. * gap) / 6.;
        let cols = ((iw + gap) / (210. + gap)).floor().max(2.) as usize;
        let pw = (iw - (cols - 1) as f32 * gap) / cols as f32;
        let ph = (pw * 0.66).round() + 30.;
        let tot = 300. + if l.is_empty() { 0. } else { 50. + l.len().div_ceil(cols) as f32 * (ph + gap) };
        let id = hid("pt-shelf", 0);
        let off = ui.scroll_begin(id, a, tot);
        let mut y = a.y - off + 6.;
        ui.c.text(r(a.x + pad, y, iw, 38.), "What do you want to paint?", F(28., BOLD), th.text, Al::L);
        y += 58.;
        let mut go = None;
        for (i, (n, d, w, h)) in SIZES.iter().enumerate() {
            let b = r(a.x + pad + i as f32 * (cw + gap), y, cw, 150.);
            let resp = ui.click(hid("pt-new", i), b);
            ui.c.rr(b, th.pane_r.max(10.), th.text.a(if resp.hover { 0.09 } else { 0.05 }));
            let k = 62. / *w.max(h) as f32;
            let s = R::center(b.cx(), b.y + 54., *w as f32 * k, *h as f32 * k);
            ui.c.shadow(s, 3., 8., 2., Col::BLACK.a(0.22));
            ui.c.rr(s, 3., Col::WHITE);
            ui.c.sym_w("plus", s.cx(), s.cy(), 16., th.accent, 2.4);
            ui.c.text(r(b.x, b.y + 100., b.w, 18.), n, F(13.5, SEMI), th.text, Al::C);
            ui.c.text(r(b.x, b.y + 119., b.w, 16.), d, F(11.5, REG), th.text2, Al::C);
            if resp.clicked { go = Some((*w, *h)) }
        }
        y += 168.;
        if ui.button(hid("pt-open", 0), r(a.x + pad, y, 150., 30.), "Open a Picture…", false) { ui.cx.send(Cmd::App("paint-pick".into(), String::new())) }
        y += 56.;
        let mut open = None;
        if !l.is_empty() {
            ui.c.text(r(a.x + pad, y, iw, 24.), "Your paintings", F(17., SEMI), th.text, Al::L);
            y += 36.;
            for (i, (p, n, pic)) in l.iter().enumerate() {
                let b = r(a.x + pad + (i % cols) as f32 * (pw + gap), y + (i / cols) as f32 * (ph + gap), pw, ph);
                if b.bottom() < a.y || b.y > a.bottom() { continue }
                let resp = ui.click(hid("pt-old", i), b);
                let s = r(b.x, b.y, b.w, ph - 30.);
                ui.c.rr(s, 10., th.text.a(if resp.hover { 0.10 } else { 0.05 }));
                if let Some(pic) = pic {
                    let k = ((s.w - 20.) / pic.width() as f32).min((s.h - 20.) / pic.height() as f32);
                    let t = R::center(s.cx(), s.cy(), pic.width() as f32 * k, pic.height() as f32 * k);
                    ui.c.shadow(t, 2., 8., 2., Col::BLACK.a(0.25));
                    ui.c.image(pic, t, 1.)
                }
                ui.c.text(r(b.x, b.bottom() - 24., b.w, 20.), &fit(n, F(12.5, MED), b.w, true), F(12.5, MED), th.text, Al::C);
                if resp.clicked { open = Some(p.clone()) }
            }
        }
        ui.scroll_end(id, a, tot);
        if let Some((w, h)) = go {
            self.start(Art::new(w, h));
            (self.name, self.file) = ("Untitled".into(), None);
            if w < 100 { self.size = 1. }
        }
        if let Some(p) = open { self.open(&p) }
    }
    fn easel(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        let tb = r(q.x, q.y, q.w, 52.);
        let side = r(q.right() - 236., tb.bottom(), 236., q.h - 52.);
        let strip = if self.film { 112. } else { 0. };
        let area = r(q.x, tb.bottom(), q.w - side.w, q.h - 52. - strip);
        self.canvas(ui, area);
        window::bar(ui, tb);
        ui.c.rect(r(q.x, tb.bottom() - 0.7, q.w, 0.7), th.sep);
        // ---- the bar
        let (lr, rr) = ui.button_room(true);
        let mut x = q.x + lr + if lr == 0. { 16. } else { 8. };
        if ui.tool(hid("pt-back", 0), r(x, q.y + 10., 32., 32.), "layout-grid", false, false).clicked && self.keep() {
            self.art = None;
            self.playing = None;
            return;
        }
        x += 42.;
        ui.c.text(r(x, q.y + 8., 300., 20.), &fit(&crate::tongue::own(&self.name), F(14.5, BOLD), 300., true), F(14.5, BOLD), th.text, Al::L);
        let a = self.art.as_mut().unwrap();
        let sub = format!("{} × {}, {:.0} %", a.w, a.h, self.zoom * 100.);
        ui.c.text(r(x, q.y + 27., 300., 16.), &sub, F(11.5, REG), th.text2, Al::L);
        let can = a.can();
        let films = a.frames.len() > 1;
        let mut rx = q.right() - rr - 12. - 74.;
        let ex = r(rx, q.y + 13., 74., 26.);
        if ui.button(hid("pt-ex", 0), ex, "Export", true) {
            let it = |l: &str, k: &str| Item::new(l, Cmd::App("paint-do".into(), k.into()));
            let mut v = vec![it("Picture (PNG)", "png"), it("Picture (JPEG)", "jpg"), Item::sep()];
            for (l, k) in [("Film (MP4)", "mp4"), ("Film (GIF)", "gif")] { v.push(if films { it(l, k) } else { Item::off(l) }) }
            let (mx, my) = ui.to_screen(ex.right() - 170., ex.bottom() + 6.);
            ui.cx.send(Cmd::Show(Popup::Menu("picker".into(), v, (mx, my, false))))
        }
        rx -= 44.;
        if ui.tool(hid("pt-film", 0), r(rx, q.y + 10., 32., 32.), "film", self.film, false).clicked { self.film = !self.film }
        let mut step = None;
        for (i, (s, on)) in [("redo-2", can.1), ("undo-2", can.0)].into_iter().enumerate() {
            rx -= 36.;
            if ui.tool(hid("pt-un", i), r(rx, q.y + 10., 32., 32.), s, false, !on).clicked { step = Some(i == 1) }
        }
        if ui.i.focused {
            if ui.key(Key::Cmd('z')) { step = Some(!ui.i.shift) }
            if ui.key(Key::Cmd('y')) { step = Some(false) }
            if ui.key(Key::Cmd('s')) && self.keep() { self.say("Saved") }
        }
        if let (Some(back), None) = (step, &self.stroke) {
            let a = self.art.as_mut().unwrap();
            if back { a.undo() } else { a.redo() }
        }
        self.tools(ui, area);
        self.panel(ui, side);
        if self.film { self.strip(ui, r(q.x, area.bottom(), area.w, strip)) }
        if ui.i.focused && ui.m.focus == 0 {
            for c in ui.i.text.to_lowercase().chars() {
                match c {
                    '[' => self.size = (self.size * 0.85).max(1.),
                    ']' => self.size = (self.size * 1.18 + 0.4).min(400.),
                    ' ' if films => self.playing = if self.playing.is_some() { None } else { Some(0.) },
                    '0' => self.zoom = 0.,
                    c => if let Some(i) = KEYS.find(c) { self.tool = TOOLS[i].0 },
                }
            }
        }
    }
    fn tools(&mut self, ui: &mut Ui, area: R) {
        let th = ui.cx.th.clone();
        let n = TOOLS.len() as f32;
        let k = ((area.h - 28.) / (n * 38. + 12.)).min(1.);
        let b = R::center(area.x + 36., area.cy(), 48., (n * 38. + 12.) * k);
        ui.c.shadow(b, 16., 14., 3., Col::BLACK.a(0.20));
        ui.c.rr(b, 16., if th.dark { rgb(0x2b2b2e) } else { rgb(0xfbfbfc) });
        ui.c.stroke(b, 16., 0.6, th.text.a(0.12));
        for (i, (t, s, d)) in TOOLS.iter().enumerate() {
            let p = R::center(b.cx(), b.y + (6. + 19. + i as f32 * 38.) * k, 36., 34. * k);
            let resp = ui.click(hid("pt-tool", i), p);
            let on = self.tool == *t;
            if on { ui.c.rr(p, 10., th.accent) } else if resp.hover { ui.c.rr(p, 10., th.hover) }
            ui.c.sym_w(s, p.cx(), p.cy(), 18., if on { Col::WHITE } else { th.text.a(0.82) }, 1.9);
            if resp.clicked { self.tool = *t }
            if resp.hover {
                let f = F(12., MED);
                let t = r(b.right() + 8., p.cy() - 12., measure(d, f) + 18., 24.);
                ui.c.rr(t, 12., Col::BLACK.a(0.72));
                ui.c.text(t, d, f, Col::WHITE, Al::C);
            }
        }
    }
    fn canvas(&mut self, ui: &mut Ui, area: R) {
        let th = ui.cx.th.clone();
        ui.c.rect(area, if th.dark { rgb(0x19191b) } else { rgb(0xdededf) });
        let a = self.art.as_mut().unwrap();
        let (w, h) = (a.w as f32, a.h as f32);
        let room = r(area.x + 78., area.y + 26., area.w - 104., area.h - 52.);
        let fits = (room.w / w).min(room.h / h);
        if self.zoom <= 0. {
            self.zoom = fits;
            self.pan = (room.cx() - area.cx(), room.cy() - area.cy())
        }
        let m = ui.i.mouse;
        let over = ui.i.inside && area.has(m) && m.0 > area.x + 66.;
        if over && ui.i.wheel != 0. {
            // around the pointer: what is under it stays under it
            let z = (self.zoom * (ui.i.wheel * 0.18).exp()).clamp(fits.min(1.) * 0.4, 40f32.max(fits));
            let k = z / self.zoom;
            let d = (m.0 - area.cx() - self.pan.0, m.1 - area.cy() - self.pan.1);
            self.pan = (self.pan.0 + d.0 * (1. - k), self.pan.1 + d.1 * (1. - k));
            self.zoom = z
        }
        let z = self.zoom;
        let s = R::center(area.cx() + self.pan.0, area.cy() + self.pan.1, w * z, h * z);
        let id = hid("pt-canvas", 0);
        let resp = ui.click(id, r(area.x + 66., area.y, area.w - 66., area.h));
        // ---- what the hand does
        if self.tool == Tool::Hand {
            if resp.down { self.grab = Some(m) }
            if let (Some(g), true) = (self.grab, ui.i.down) {
                self.pan = (self.pan.0 + m.0 - g.0, self.pan.1 + m.1 - g.1);
                self.grab = Some(m)
            } else {
                self.grab = None
            }
        }
        let p = ((m.0 - s.x) / z, (m.1 - s.y) / z);
        let on = a.now().on;
        if resp.down && self.tool != Tool::Hand {
            ui.m.focus = 0;
            self.playing = None;
            match self.tool {
                _ if !on && self.tool != Tool::Pick => self.note = ("This layer is hidden".into(), 2.),
                Tool::Pick => {}
                Tool::Fill => {
                    a.fill(p, { let c = from_hsv(self.hsv); [c.0, c.1, c.2] }, self.see);
                    self.used()
                }
                _ => {
                    a.begin();
                    self.stroke = Some(Stroke { from: p, shape: !matches!(self.tool, Tool::Brush(_)), pts: vec![] })
                }
            }
        }
        if self.tool == Tool::Pick && ui.m.active == id && ui.i.down {
            if let Some(c) = self.art.as_mut().unwrap().color(p) { self.hsv = to_hsv(Col(c[0], c[1], c[2], 255)) }
        }
        if let Some(mut t) = self.stroke.take() {
            let c = self.col();
            let a = self.art.as_mut().unwrap();
            if t.shape {
                let mut e = p;
                if ui.i.shift {
                    let (dx, dy) = (p.0 - t.from.0, p.1 - t.from.1);
                    let d = dx.abs().max(dy.abs());
                    e = if self.tool == Tool::Line {
                        // every 45 degrees
                        let g = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
                        let l = dx.hypot(dy);
                        (t.from.0 + l * g.cos(), t.from.1 + l * g.sin())
                    } else {
                        (t.from.0 + d * dx.signum(), t.from.1 + d * dy.signum())
                    }
                }
                a.shape(match self.tool { Tool::Line => 0, Tool::Box => 1, _ => 2 }, t.from, e, self.size, self.fill, c, self.see)
            } else if let Tool::Brush(b) = self.tool {
                let last = t.pts.last().copied();
                if last.is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) * z > 0.7) {
                    t.pts.push(p);
                    curve(&t.pts, false, |q| a.stroke(q, b, self.size, c, self.see))
                }
                if !ui.i.down { curve(&t.pts, true, |q| a.stroke(q, b, self.size, c, self.see)) }
            }
            if ui.i.down {
                self.stroke = Some(t)
            } else {
                a.end();
                if self.tool != Tool::Brush(Brush::Eraser) { self.used() }
            }
            ui.m.animating = true
        }
        // ---- the film runs
        let a = self.art.as_mut().unwrap();
        if let Some(t) = &mut self.playing {
            *t += ui.dt * self.fps;
            if *t >= 1. {
                let n = (a.frame + *t as usize) % a.frames.len();
                *t = t.fract();
                a.go(n)
            }
            ui.m.animating = true
        }
        // ---- the picture
        ui.clip_push(area);
        ui.c.shadow(s, 2., 20., 4., Col::BLACK.a(0.30));
        // squares show through where nothing is painted
        if !a.frames[a.frame].layers.iter().any(|l| l.on && l.name == "Paper") {
            ui.c.rect(s, rgb(0xf4f4f4));
            ui.clip_push(s);
            let t = 12.;
            let v = r(s.x.max(area.x), s.y.max(area.y), 0., 0.);
            let (nx, ny) = (((area.w / t) as i32 + 2).min((s.w / t) as i32 + 1), ((area.h / t) as i32 + 2).min((s.h / t) as i32 + 1));
            for i in 0..ny { for j in (i % 2..nx).step_by(2) { ui.c.rect(r(v.x + j as f32 * t, v.y + i as f32 * t, t, t), rgb(0xdcdcdc)) } }
            ui.clip_pop()
        }
        let v = a.view();
        ui.c.image(&v, s, 1.);
        // the frame before, faintly
        if self.film && self.onion && self.playing.is_none() && a.frame > 0 {
            let k = (a.frame - 1, a.stamp(a.frame - 1, None));
            if self.ghost.as_ref().is_none_or(|g| (g.0, g.1) != k) {
                self.ghost = Some((k.0, k.1, Arc::new(a.flat(k.0))))
            }
            ui.c.image(&self.ghost.as_ref().unwrap().2, s, 0.22)
        }
        // how wide the brush is, under the pointer
        if over && matches!(self.tool, Tool::Brush(_)) && s.inset(-20.).has(m) {
            let k = (self.size * z / 2.).max(1.5);
            ui.c.ring(m.0, m.1, k + 0.8, 0.9, Col::WHITE.a(0.85));
            ui.c.ring(m.0, m.1, k, 0.9, Col::BLACK.a(0.75));
        }
        ui.clip_pop()
    }
    fn panel(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        ui.c.rect(q, th.win);
        ui.c.rect(r(q.x, q.y, 0.7, q.h), th.sep);
        let (x, w) = (q.x + 16., q.w - 32.);
        let mut y = q.y + 14.;
        // ---- the color
        let hue = (self.hsv[0] * 360.) as u32;
        if self.mixer.as_ref().is_none_or(|m| m.0 != hue) {
            let (mw, mh) = (68u32, 40u32);
            let b = (0..mw * mh).flat_map(|i| { let c = from_hsv([hue as f32 / 360., (i % mw) as f32 / (mw - 1) as f32, 1. - (i / mw) as f32 / (mh - 1) as f32]); [c.0, c.1, c.2, 255] }).collect();
            self.mixer = Some((hue, Arc::new(Pixmap::from_vec(b, tiny_skia::IntSize::from_wh(mw, mh).unwrap()).unwrap())))
        }
        let m = ui.i.mouse;
        let s = r(x, y, w, 118.);
        ui.c.image_rr(&self.mixer.as_ref().unwrap().1, s, 10., 1.);
        let id = hid("pt-sv", 0);
        if ui.click(id, s).down || ui.m.active == id && ui.i.down {
            self.hsv[1] = ((m.0 - s.x) / s.w).clamp(0., 1.);
            self.hsv[2] = 1. - ((m.1 - s.y) / s.h).clamp(0., 1.)
        }
        let c = from_hsv(self.hsv);
        let k = (s.x + self.hsv[1] * s.w, s.y + (1. - self.hsv[2]) * s.h);
        ui.c.circle(k.0.clamp(s.x + 7., s.right() - 7.), k.1.clamp(s.y + 7., s.bottom() - 7.), 8., Col::WHITE);
        ui.c.circle(k.0.clamp(s.x + 7., s.right() - 7.), k.1.clamp(s.y + 7., s.bottom() - 7.), 6., c);
        y += 128.;
        let s = r(x, y, w, 14.);
        ui.c.image_rr(&self.hues, s, 7., 1.);
        let id = hid("pt-hue", 0);
        if ui.click(id, s.inset(-4.)).down || ui.m.active == id && ui.i.down { self.hsv[0] = ((m.0 - s.x) / s.w).clamp(0., 0.999) }
        let kx = (s.x + self.hsv[0] * s.w).clamp(s.x + 7., s.right() - 7.);
        ui.c.circle(kx, s.cy(), 9., Col::WHITE);
        ui.c.circle(kx, s.cy(), 6.5, from_hsv([self.hsv[0], 1., 1.]));
        y += 26.;
        ui.c.rr(r(x, y, 40., 26.), 8., c);
        ui.c.stroke(r(x, y, 40., 26.), 8., 0.7, th.text.a(0.2));
        let fid = hid("pt-hex", 0);
        if ui.m.focus != fid { self.code = format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2) }
        if ui.field(fid, r(x + 48., y, w - 48., 26.), &mut self.code, "#1f6fff", F(12.5, REG), false).0 {
            if let Some(c) = hex(self.code.trim()) { self.hsv = to_hsv(c) }
        }
        y += 38.;
        let all: Vec<Col> = self.lately.iter().map(|c| Col(c[0], c[1], c[2], 255)).chain(SWATCHES.iter().map(|c| rgb(*c))).take(16).collect();
        let g = w / 8.;
        for (i, k) in all.iter().enumerate() {
            let b = R::center(x + (i % 8) as f32 * g + g / 2., y + (i / 8) as f32 * g + g / 2. - 3., g, g);
            if ui.click(hid("pt-sw", i), b).clicked { self.hsv = to_hsv(*k) }
            ui.c.circle(b.cx(), b.cy(), 9., *k);
            ui.c.ring(b.cx(), b.cy(), 9., 0.7, th.text.a(0.22));
        }
        y += g * 2. + 8.;
        // ---- the brush
        ui.c.rect(r(x, y, w, 0.7), th.sep);
        y += 10.;
        let mut v = ((self.size - 1.) / 299.).max(0.).powf(1. / 2.4);
        ui.c.text(r(x, y, w, 18.), "Size", F(12.5, REG), th.text2, Al::L);
        ui.c.text(r(x, y, w, 18.), &format!("{:.0}", self.size), F(12.5, REG), th.text, Al::Rt);
        if ui.slider(hid("pt-size", 0), r(x, y + 20., w, 18.), &mut v) { self.size = (1. + 299. * v.powf(2.4)).round() }
        y += 46.;
        ui.c.text(r(x, y, w, 18.), "Strength", F(12.5, REG), th.text2, Al::L);
        ui.c.text(r(x, y, w, 18.), &format!("{:.0} %", self.see * 100.), F(12.5, REG), th.text, Al::Rt);
        let mut v = self.see;
        if ui.slider(hid("pt-see", 0), r(x, y + 20., w, 18.), &mut v) { self.see = v.max(0.02) }
        y += 46.;
        if matches!(self.tool, Tool::Box | Tool::Oval) {
            ui.c.text(r(x, y, w, 22.), "Fill the shape", F(12.5, REG), th.text2, Al::L);
            if ui.toggle(hid("pt-fill", 0), x + w, y + 11., self.fill) { self.fill = !self.fill }
            y += 30.
        }
        // ---- the layers
        ui.c.rect(r(x, y, w, 0.7), th.sep);
        y += 8.;
        let a = self.art.as_mut().unwrap();
        let n = a.frames[a.frame].layers.len();
        ui.c.text(r(x, y, w, 24.), "Layers", F(13., SEMI), th.text, Al::L);
        let at = a.layer;
        let mut todo = 0;
        for (i, (s, off)) in [("plus", n >= 60), ("trash-2", n < 2), ("arrow-down", at == 0), ("arrow-up", at + 1 >= n)].into_iter().enumerate() {
            if ui.tool(hid("pt-la", i), r(x + w - 26. - i as f32 * 28., y - 1., 26., 26.), s, false, off).clicked { todo = i + 1 }
        }
        y += 30.;
        let (lon, lsee) = (a.now().on, a.now().see);
        let mut v = self.fade.unwrap_or(lsee);
        ui.c.text(r(x, y, 60., 18.), "See", F(12., REG), th.text2, Al::L);
        let fid = hid("pt-fade", 0);
        ui.slider(fid, r(x + 34., y, w - 78., 18.), &mut v);
        ui.c.text(r(x, y, w, 18.), &format!("{:.0} %", v * 100.), F(12., REG), th.text2, Al::Rt);
        if ui.m.active == fid && ui.i.down {
            self.fade = Some(v)
        } else if let Some(v) = self.fade.take().filter(|v| (v - lsee).abs() > 0.004) {
            a.see(lon, v)
        }
        y += 26.;
        let b = r(q.x, y, q.w, (q.bottom() - y - 6.).max(0.));
        let id = hid("pt-layers", 0);
        let off = ui.scroll_begin(id, b, n as f32 * 44. + 6.);
        for i in 0..n {
            let j = n - 1 - i;
            let k = r(q.x + 10., y - off + i as f32 * 44., q.w - 20., 40.);
            if k.bottom() < b.y || k.y > b.bottom() { continue }
            let resp = ui.click(hid("pt-layer", j), k);
            if j == at { ui.c.rr(k, 9., th.accent.a(0.22)) } else if resp.hover { ui.c.rr(k, 9., th.hover) }
            let z = (46. / a.w as f32).min(32. / a.h as f32);
            let t = R::center(k.x + 30., k.cy(), a.w as f32 * z, a.h as f32 * z);
            let p = small(&mut self.small, a, a.frame, Some(j), self.stroke.is_some());
            ui.c.rect(t, Col::WHITE);
            ui.c.image(&p, t, 1.);
            ui.c.stroke(t, 0., 0.7, th.text.a(0.25));
            let l = &a.frames[a.frame].layers[j];
            let l = (l.name.clone(), l.on, l.see);
            ui.c.text(r(k.x + 62., k.y, k.w - 96., k.h), &fit(&l.0, F(12.5, MED), k.w - 96., true), F(12.5, MED), if l.1 { th.text } else { th.text3 }, Al::L);
            if ui.tool(hid("pt-eye", j), r(k.right() - 32., k.y + 7., 26., 26.), if l.1 { "eye" } else { "eye-off" }, false, false).clicked {
                a.layer = j;
                a.see(!l.1, l.2)
            } else if resp.clicked {
                a.layer = j
            }
        }
        ui.scroll_end(id, b, n as f32 * 44. + 6.);
        match todo {
            1 => a.add_layer(),
            2 => a.drop_layer(),
            3 => a.move_layer(false),
            4 => a.move_layer(true),
            _ => {}
        }
    }
    /// The frames, one after the other.
    fn strip(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        ui.c.rect(q, th.win);
        ui.c.rect(r(q.x, q.y, q.w, 0.7), th.sep);
        let a = self.art.as_mut().unwrap();
        let n = a.frames.len();
        let cy = q.y + 22.;
        if ui.tool(hid("pt-play", 0), r(q.x + 14., cy - 14., 28., 28.), if self.playing.is_some() { "pause" } else { "play" }, false, n < 2).clicked {
            self.playing = if self.playing.is_some() { None } else { Some(0.) }
        }
        ui.c.text(r(q.x + 50., cy - 10., 120., 20.), &format!("{} of {n}", a.frame + 1), F(12.5, REG), th.text2, Al::L);
        let mut v = (self.fps - 1.) / 29.;
        if ui.slider(hid("pt-fps", 0), r(q.x + 120., cy - 9., 110., 18.), &mut v) { self.fps = (1. + 29. * v).round() }
        ui.c.text(r(q.x + 242., cy - 10., 90., 20.), &format!("{:.0} a second", self.fps), F(12.5, REG), th.text2, Al::L);
        ui.c.text(r(q.right() - 246., cy - 10., 190., 20.), "Show the frame before", F(12.5, REG), th.text2, Al::Rt);
        if ui.toggle(hid("pt-onion", 0), q.right() - 14., cy, self.onion) { self.onion = !self.onion }
        let z = 52. / a.h as f32;
        let fw = (a.w as f32 * z).clamp(26., 110.);
        let b = r(q.x + 14., q.y + 42., q.w - 28. - 112., 62.);
        let tot = n as f32 * (fw + 8.);
        // the one in front stays in sight
        let off = (a.frame as f32 * (fw + 8.) + fw / 2. - b.w / 2.).clamp(0., (tot - b.w).max(0.));
        let off = ui.anim(hid("pt-strip", 0), off, 14.);
        ui.clip_push(b);
        let mut go = None;
        for i in 0..n {
            let k = r(b.x + 2. + i as f32 * (fw + 8.) - off, b.y + 4., fw, 52.);
            if k.right() < b.x || k.x > b.right() { continue }
            let resp = ui.click(hid("pt-fr", i), k);
            ui.c.rr(k, 5., Col::WHITE);
            let p = small(&mut self.small, a, i, None, self.stroke.is_some() || self.playing.is_some());
            ui.c.image_rr(&p, k, 5., 1.);
            ui.c.stroke(k, 5., if i == a.frame { 2.4 } else { 0.7 }, if i == a.frame { th.accent } else { th.text.a(0.25) });
            if resp.clicked { go = Some(i) }
        }
        ui.clip_pop();
        if let Some(i) = go { self.playing = None; a.go(i) }
        for (i, (s, d)) in [("plus", "New"), ("copy", "Copy"), ("trash-2", "Delete")].iter().enumerate() {
            let k = r(q.right() - 118. + i as f32 * 36., q.y + 54., 32., 32.);
            let resp = ui.tool(hid("pt-fa", i), k, s, false, i == 2 && n < 2);
            if resp.hover { ui.c.text(r(k.x - 10., k.bottom() + 1., k.w + 20., 14.), d, F(10.5, REG), th.text2, Al::C); }
            if resp.clicked {
                self.playing = None;
                match i { 0 => a.add_frame(false), 1 => a.add_frame(true), _ => a.drop_frame() }
            }
        }
    }
    /// Something on it, for pictures of the window.
    pub fn pretend(&mut self) {
        self.keeps = false;
        let mut a = Art::new(1600, 1000);
        a.add_layer();
        for (i, (c, s)) in [([0xffu8, 0xb3, 0x47], 300f32), ([0xff, 0x6b, 0x6b], 210.), ([0x6a, 0x4c, 0x93], 150.)].into_iter().enumerate() {
            a.begin();
            let mut pts = vec![];
            for n in 0..40 {
                let t = n as f32 / 39.;
                pts.push((100. + 1400. * t, 420. + 170. * i as f32 + 110. * (t * 7. + i as f32).sin()));
                curve(&pts, false, |p| a.stroke(p, Brush::Air, s, c, 0.9))
            }
            a.end()
        }
        a.layer = 1;
        a.begin();
        a.shape(2, (1080., 110.), (1300., 330.), 2., true, [0xff, 0xd0, 0x2e], 1.);
        a.end();
        a.layer = 2;
        a.begin();
        let mut pts = vec![];
        for n in 0..60 {
            let t = n as f32 / 59. * 12.;
            pts.push((300. + t * 70. + 60. * t.cos(), 300. + 80. * (t * 1.3).sin()));
            curve(&pts, false, |p| a.stroke(p, Brush::Pen, 16., [0x1f, 0x3f, 0xbf], 1.))
        }
        a.end();
        a.add_frame(true);
        a.add_frame(true);
        self.start(a);
        self.name = "Dunes".into();
        self.film = true;
        self.lately = vec![[0xff, 0xb3, 0x47], [0xff, 0x6b, 0x6b]]
    }
}
impl Drop for Paint {
    fn drop(&mut self) {
        self.keep();
    }
}
/// Smooth between the places the pointer was seen at: bends around each, through the middles between them.
fn curve(pts: &[P], end: bool, mut to: impl FnMut(P)) {
    let mid = |a: P, b: P| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
    match pts {
        [] => {}
        [.., l] if end => to(*l),
        [p] => to(*p),
        [a, b] => to(mid(*a, *b)),
        [.., a, b, c] => {
            let (s, e) = (mid(*a, *b), mid(*b, *c));
            for i in 1..=8 {
                let t = i as f32 / 8.;
                let u = 1. - t;
                to((u * u * s.0 + 2. * u * t * b.0 + t * t * e.0, u * u * s.1 + 2. * u * t * b.1 + t * t * e.1))
            }
        }
    }
}
/// A small picture, made anew only when what it shows changed. While somebody paints, the old one will do.
fn small(m: &mut HashMap<(usize, usize), (u64, Arc<Pixmap>)>, a: &Art, n: usize, layer: Option<usize>, wait: bool) -> Arc<Pixmap> {
    let k = (n, layer.map_or(usize::MAX, |l| l));
    let s = a.stamp(n, layer);
    if let Some(x) = m.get(&k).filter(|x| wait || x.0 == s) {
        return x.1.clone();
    }
    let z = 160. / a.w.max(a.h) as f32;
    let p = Arc::new(a.small(n, layer, (a.w as f32 * z) as u32, (a.h as f32 * z) as u32));
    m.insert(k, (s, p.clone()));
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curves_run_through_the_middles() {
        let mut v = vec![];
        let p = [(0., 0.), (10., 0.), (10., 10.)];
        for n in 1..=3 { curve(&p[..n], false, |q| v.push(q)) }
        curve(&p, true, |q| v.push(q));
        assert_eq!((v[0], v[1], v[9], v[10], v.len()), ((0., 0.), (5., 0.), (10., 5.), (10., 10.), 11));
    }
}
