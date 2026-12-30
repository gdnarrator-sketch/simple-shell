//! Small pictures of an app's windows above its icon in the Dock.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

/// The icon under the pointer, as the Dock last saw it
pub static OVER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// How many of these are open
pub static SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
impl Drop for Peek { fn drop(&mut self) { SHOWN.fetch_sub(1, std::sync::atomic::Ordering::Relaxed); } }
pub struct Peek {
    pub key: String,
    /// The middle of the icon, and the top of it
    at: (f32, f32),
    pub list: Vec<(isize, String, Option<Arc<Pixmap>>)>,
    icon: (String, String),
    away: f32,
    t: f32,
    pub done: bool,
}
const PAD: f32 = 44.;
const TOP: f32 = 30.;
impl Peek {
    pub fn new(cx: &Cx, key: &str, at: (f32, f32), list: Vec<(isize, String, Option<Arc<Pixmap>>)>) -> Peek {
        SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let icon = cx.sys.windows.iter().find(|w| w.key == key).map(|w| (w.app.clone(), w.exe.clone())).unwrap_or_default();
        Peek { key: key.into(), at, list, icon, away: 0., t: 0., done: false }
    }
    /// How large one picture is, so that all of them fit side by side
    fn cell(&self, cx: &Cx) -> f32 {
        ((cx.screen.0 - 60.) / self.list.len().max(1) as f32 - 12.).clamp(70., 208.)
    }
    fn place(&self, cx: &Cx) -> R {
        let w = self.cell(cx);
        let (pw, ph) = (self.list.len().max(1) as f32 * (w + 12.) + 12., TOP + w * 0.62 + 12.);
        r((self.at.0 - pw / 2.).clamp(8., (cx.screen.0 - pw - 8.).max(8.)), (self.at.1 - ph - 12.).max(cx.th.bar_h + 8.), pw, ph)
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        let q = self.place(cx);
        r(q.x - PAD, q.y - PAD, q.w + 2. * PAD, q.h + PAD + 12.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let q = self.place(ui.cx);
        let near = ui.i.inside && r(q.x, q.y, q.w, q.h + 14.).has(ui.i.mouse) || *OVER.lock().unwrap_or_else(|e| e.into_inner()) == self.key;
        self.away = if near { 0. } else { self.away + ui.dt };
        self.t += ui.dt;
        ui.m.blink = true;
        ui.m.pace = 0.05;
        if self.away > 0.28 || self.list.is_empty() { self.done = true }
        // grows a little out of the Dock
        let k = if ui.cx.cfg.calm() { 1. } else { ease_out(self.t / 0.16) };
        if k < 1. { ui.m.animating = true }
        ui.panel(q, if th.liquid { 22. } else { 12. }, th.glass_menu);
        let w = self.cell(ui.cx);
        let mut gone = None;
        for (i, (id, title, pic)) in self.list.iter().enumerate() {
            let c = r(q.x + 6. + i as f32 * (w + 12.), q.y + 5., w + 12., q.h - 10.);
            let o = ui.click(hid("peek", *id as usize), c);
            if o.hover { ui.c.rr(c, 16., th.text.a(if o.held { 0.18 } else { 0.10 })) }
            ui.c.text(r(c.x + 8., c.y + 1., c.w - if o.hover { 32. } else { 16. }, 22.), &fit(title, F(11.8, MED), c.w - if o.hover { 36. } else { 18. }, true), F(11.8, MED), th.text, Al::L);
            let area = r(c.x + 6., c.y + TOP - 5., w, w * 0.62);
            match pic {
                Some(p) => {
                    let k = (area.w / p.width() as f32).min(area.h / p.height() as f32);
                    let s = R::center(area.cx(), area.cy(), p.width() as f32 * k, p.height() as f32 * k);
                    ui.c.shadow(s, 6., 6., 2., Col::BLACK.a(0.28));
                    ui.c.image_rr(p, s, 6., 1.)
                }
                None => {
                    ui.c.rr(area, 8., th.text.a(0.08));
                    let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                    ui.cx.icons.app(ui.c, &self.key, &self.icon.0, &self.icon.1, R::center(area.cx(), area.cy(), 44., 44.), 1., st, dk)
                }
            }
            let x = R::center(c.right() - 15., c.y + 12., 20., 20.);
            let over = ui.i.inside && x.has(ui.i.mouse);
            if o.hover {
                ui.c.circle(x.cx(), x.cy(), 8.5, th.text.a(if over { 0.26 } else { 0.13 }));
                ui.c.sym_w("x", x.cx(), x.cy(), 11., th.text, 2.8)
            }
            if o.clicked && over || o.middle {
                ui.cx.send(Cmd::CloseWin(*id));
                gone = Some(i)
            } else if o.clicked {
                ui.cx.send(Cmd::Activate(*id));
                self.done = true
            }
        }
        if let Some(i) = gone { self.list.remove(i); }
    }
}
