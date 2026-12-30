//! Camera: the picture of a webcam, a button, and a few looks. Photos go to Pictures, in a folder of their own.
use super::photos::{tint, Look, FILTERS};
use super::*;
use std::rc::Rc;
use std::time::Instant;

pub trait Cam {
    fn picture(&mut self) -> Option<Pixmap>;
    fn names(&self) -> Vec<String>;
    fn bad(&self) -> Option<String>;
}
pub struct Camera {
    cam: Option<Box<dyn Cam>>,
    which: usize,
    raw: Option<Pixmap>,
    now: Option<Rc<Pixmap>>,
    mirror: bool,
    filter: u8,
    wait: u8,
    due: Option<Instant>,
    flash: f32,
    last: Option<(PathBuf, Rc<Pixmap>)>,
    note: String,
}
impl Camera {
    pub fn new(_: &str) -> Camera { Camera { cam: crate::plat::cam(0), which: 0, raw: None, now: None, mirror: true, filter: 0, wait: 0, due: None, flash: 0., last: None, note: String::new() } }
    fn shoot(&mut self) {
        self.flash = 1.;
        let Some(mut p) = self.raw.clone() else { return };
        // a mirror is for looking; the photo is as others see you
        tint(&mut p, &Look { filter: self.filter, ..Default::default() });
        let r = (|| -> Option<PathBuf> {
            let d = PathBuf::from(crate::plat::known("Pictures")?).join("Camera");
            std::fs::create_dir_all(&d).ok()?;
            let to = crate::views::finder::unique(&d, &crate::clock::now().format("Photo %Y-%m-%d %H-%M-%S").to_string(), "jpg");
            std::fs::write(&to, crate::pictures::to_jpeg(&p, 94).ok()?).ok()?;
            Some(to)
        })();
        crate::sound::play("ding");
        match r { Some(to) => self.last = Some((to, Rc::new(crate::gfx::shrink(p, 200)))), None => self.note = "The photo couldn't be saved".into() }
    }
}
fn turned(p: &Pixmap) -> Pixmap { super::photos::cut(p, &Look { flip: true, ..Default::default() }).unwrap_or_else(|| p.clone()) }
impl Tool for Camera {
    fn bye(&mut self) { self.cam = None }
    fn fresh(&mut self) -> bool {
        let Some(c) = &mut self.cam else { return false };
        if let Some(b) = c.bad() { self.note = b; self.cam = None; return true }
        let Some(p) = c.picture() else { return false };
        let mut q = if self.mirror { turned(&p) } else { p.clone() };
        if self.filter > 0 { tint(&mut q, &Look { filter: self.filter, ..Default::default() }) }
        (self.raw, self.now) = (Some(p), Some(Rc::new(q)));
        true
    }
    fn pretend(&mut self) { let p = crate::wallpaper::draw("sequoia", false, 1280, 720); self.last = Some((PathBuf::new(), Rc::new(crate::gfx::shrink(crate::wallpaper::draw("kelp", false, 400, 260), 200)))); self.now = Some(Rc::new(p.clone())); self.raw = Some(p); self.note.clear() }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let q = k.q;
        ui.c.rect(q, rgb(0x0c0d0f));
        let foot = 92.;
        let v = r(q.x, q.y, q.w, q.h - foot);
        match &self.now {
            Some(p) => { let (pw, ph) = (p.width() as f32, p.height() as f32); let z = (v.w / pw).max(v.h / ph); ui.clip_push(v); ui.c.image(p, R::center(v.cx(), v.cy(), pw * z, ph * z), 1.); ui.clip_pop() }
            None => {
                let t = if !self.note.is_empty() { self.note.clone() } else if self.cam.is_some() { "Starting the camera…".into() } else { "No camera was found.".to_string() };
                ui.c.sym_w("camera", v.cx(), v.cy() - 40., 44., Col::WHITE.a(0.5), 1.6);
                ui.c.para(R::center(v.cx(), v.cy() + 14., 380., 18.), &t, F(13.4, REG), Col::WHITE.a(0.75), 18., 3, Al::C);
                if self.cam.is_none() {
                    if ui.button(hid("cm-again", 0), R::center(v.cx() - 80., v.cy() + 74., 110., 28.), "Try Again", false) { self.note.clear(); self.cam = crate::plat::cam(self.which) }
                    if ui.button(hid("cm-set", 0), R::center(v.cx() + 60., v.cy() + 74., 150., 28.), "Camera Settings", false) { ui.cx.send(Cmd::Uri("ms-settings:privacy-webcam".into())) }
                }
            }
        }
        if let Some(d) = self.due {
            let left = d.saturating_duration_since(Instant::now()).as_secs_f32();
            if left <= 0. { self.due = None; self.shoot() } else { ui.c.text(v, &(left.ceil() as u32).to_string(), F(130., BOLD), Col::WHITE.a(0.55 + 0.45 * left.fract()), Al::C); ui.m.animating = true }
        }
        if self.flash > 0. { ui.c.rect(v, Col::WHITE.a(self.flash)); self.flash -= ui.dt * 3.5; ui.m.animating = true }
        // ---- the controls
        let b = r(q.x, q.bottom() - foot, q.w, foot);
        ui.c.rect(b, rgb(0x17181b));
        for (i, (n, _)) in FILTERS.iter().enumerate() {
            let w = 62.;
            let x = b.cx() - FILTERS.len() as f32 * w / 2. + i as f32 * w;
            let c = r(x, v.bottom() - 34., w, 24.);
            let on = self.filter == i as u8;
            let o = ui.click(hid("cm-f", i), c);
            ui.c.rr(c.inset(1.), 11., if on { Col::WHITE.a(0.92) } else { Col::BLACK.a(if o.hover { 0.5 } else { 0.34 }) });
            ui.c.text(c, n, F(11.4, if on { SEMI } else { MED }), if on { Col::BLACK } else { Col::WHITE }, Al::C);
            if o.clicked { self.filter = i as u8 }
        }
        let (cx, cy) = (b.cx(), b.cy());
        let o = ui.click(hid("cm-go", 0), R::center(cx, cy, 70., 70.));
        ui.c.ring(cx, cy, 30., 3.4, Col::WHITE);
        ui.c.circle(cx, cy, if o.held { 22. } else { 25. }, Col::WHITE.a(if self.raw.is_some() { 1. } else { 0.4 }));
        let go = o.clicked || ui.i.focused && ui.i.text == " ";
        if go && self.raw.is_some() { if self.due.is_some() { self.due = None } else if self.wait == 0 { self.shoot() } else { self.due = Some(Instant::now() + std::time::Duration::from_secs(self.wait as u64)) } }
        if let Some((p, t)) = &self.last {
            let s = r(b.x + 24., cy - 23., 62., 46.);
            ui.c.cover(t, s, 8.);
            ui.c.stroke(s, 8., 1.2, Col::WHITE.a(0.4));
            if ui.click(hid("cm-last", 0), s).clicked { ui.cx.send(Cmd::App("photos".into(), p.to_string_lossy().into_owned())) }
        }
        let small = |ui: &mut Ui, i: usize, x: f32, s: &str, t: &str, on: bool| { let c = R::center(x, cy, 46., 46.); let o = ui.click(hid("cm-b", i), c); ui.c.circle(x, cy, 19., Col::WHITE.a(if on { 0.92 } else if o.hover { 0.2 } else { 0.11 })); let ink = if on { Col::BLACK } else { Col::WHITE }; if t.is_empty() { ui.c.sym_w(s, x, cy, 17., ink, 1.9) } else { ui.c.text(c, t, F(12.4, SEMI), ink, Al::C); } o.clicked };
        if small(ui, 0, cx + 74., "timer", &if self.wait > 0 { format!("{}s", self.wait) } else { String::new() }, self.wait > 0) { self.wait = match self.wait { 0 => 3, 3 => 10, _ => 0 } }
        if small(ui, 1, cx + 122., "flip", "", self.mirror) { self.mirror = !self.mirror }
        let names = self.cam.as_ref().map(|c| c.names()).unwrap_or_default();
        if names.len() > 1 && small(ui, 2, cx + 170., "refresh-cw", "", false) { self.which = (self.which + 1) % names.len(); self.cam = None; self.cam = crate::plat::cam(self.which) }
        if !self.note.is_empty() && self.now.is_some() { ui.c.text(r(v.x, v.y + 60., v.w, 22.), &self.note, F(13., SEMI), Col::WHITE, Al::C); }
    }
}
