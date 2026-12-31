//! The two windows of Pack a Desktop: what goes into the file, and what comes out of it.
use super::window::{begin, end};
use crate::deskpack::{self, Desk};
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::path::PathBuf;

pub struct Packing {
    pub d: Desk,
    /// Where it was read from. None while one is being packed
    pub from: Option<PathBuf>,
    /// It was packed on this PC
    pub same: bool,
    /// The wallpaper goes along, and the file it is
    pub wall: bool,
    pub wall_file: Option<PathBuf>,
    /// How far the work is, and what went wrong
    pub far: Option<f32>,
    pub err: String,
    first: bool,
}
fn weight(b: u64) -> String { match b { 0 => String::new(), 1..1024 => "1 KB".into(), 1024..0x10_0000 => format!("{} KB", b >> 10), 0x10_0000..0x4000_0000 => format!("{:.1} MB", b as f64 / 1048576.), _ => format!("{:.2} GB", b as f64 / 1073741824.) } }
impl Packing {
    pub const W: f32 = 520.;
    pub const H: f32 = 520.;
    pub fn pack(d: Desk, wall_file: Option<PathBuf>) -> Packing { Packing { d, from: None, same: true, wall: wall_file.is_some(), wall_file, far: None, err: String::new(), first: true } }
    pub fn open(d: Desk, from: PathBuf, same: bool) -> Packing { let wall = !d.wall.is_empty(); Packing { d, from: Some(from), same, wall, wall_file: None, far: None, err: String::new(), first: true } }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, ui.i.focused, th.win);
        let act = self.inside(ui, q);
        end(ui, q);
        act
    }
    fn inside(&mut self, ui: &mut Ui, q: R) -> u8 {
        let th = ui.cx.th.clone();
        let new = self.from.is_none();
        if ui.click(hid("dpbar", 0), r(q.x, q.y, q.w, 44.)).down { ui.cx.send(Cmd::DragWindow) }
        let act = ui.buttons(q, q.y + 26., ui.i.focused, false);
        ui.c.text(r(q.x + 80., q.y + 14., q.w - 160., 24.), if new { "Pack This Desktop" } else { "Packed Desktop" }, F(14., SEMI), th.text, Al::C);
        let x = q.x + 28.;
        let w = q.w - 56.;
        let mut y = q.y + 58.;
        // ---- a small picture of it: the windows where they stand
        let pic = r(x, y, 200., 116.);
        ui.c.shadow(pic, 14., 12., 4., Col::BLACK.a(0.22));
        ui.c.rr_grad(pic, 14., th.accent.mix(Col::WHITE, 0.35), th.accent.mix(rgb(0x1b1540), 0.45), false);
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        for s in self.d.seats.iter().rev() {
            let a = pic.inset(5.);
            let p = if s.full { a } else { r(a.x + s.q[0].clamp(0., 0.9) * a.w, a.y + s.q[1].clamp(0., 0.9) * a.h, (s.q[2] * a.w).max(24.), (s.q[3] * a.h).max(20.)).isect(a) };
            ui.c.shadow(p, 5., 5., 1.5, Col::BLACK.a(0.30));
            ui.c.rr(p, 5., if th.dark { rgb(0x34363d) } else { rgb(0xffffff) }.a(0.94));
            let k = p.w.min(p.h).min(34.) * 0.66;
            ui.cx.icons.app(ui.c, &s.key, &s.name, "", R::center(p.cx(), p.cy(), k, k), 1., st, dk)
        }
        let tx = pic.right() + 20.;
        let tw = q.right() - 28. - tx;
        if new {
            ui.c.text(r(tx, pic.y + 2., tw, 18.), "Name", F(12., REG), th.text2, Al::L);
            if std::mem::take(&mut self.first) { ui.m.focus = hid("dpname", 0); ui.m.caret = self.d.name.chars().count() }
            ui.field(hid("dpname", 0), r(tx, pic.y + 22., tw, 30.), &mut self.d.name, "Homework", F(13.5, REG), false);
        } else {
            for (i, l) in wrap(&crate::tongue::own(&self.d.name), F(18., SEMI), tw, 2).iter().enumerate() { ui.c.text(r(tx, pic.y + 4. + i as f32 * 23., tw, 23.), l, F(18., SEMI), th.text, Al::L); }
        }
        let n = self.d.seats.len();
        let docs = self.d.docs.iter().filter(|d| !d.off && !d.folder).count();
        let size: u64 = self.d.docs.iter().filter(|d| !d.off && !d.folder).map(|d| d.size).sum();
        let s = |n: usize, w: &str| if n == 1 { format!("1 {w}") } else { format!("{n} {w}s") };
        ui.c.text(r(tx, pic.bottom() - 40., tw, 18.), &s(n, "window"), F(12.5, REG), th.text2, Al::L);
        ui.c.text(r(tx, pic.bottom() - 21., tw, 18.), &format!("{}{}", s(docs, "document"), if size > 0 { format!(", {}", weight(size)) } else { String::new() }), F(12.5, REG), th.text2, Al::L);
        y = pic.bottom() + 18.;
        // ---- what goes along
        let missing: Vec<String> = if new { vec![] } else { let mut l: Vec<String> = self.d.seats.iter().filter(|s| !here(ui.cx, s)).map(|s| s.name.clone()).collect(); l.dedup(); l };
        let foot = q.bottom() - 62.;
        let list = r(x, y, w, foot - 12. - y - if missing.is_empty() { 0. } else { 24. });
        ui.c.rr(list, 14., th.text.a(if th.dark { 0.07 } else { 0.045 }));
        let rows = self.d.docs.len() + usize::from(self.wall_file.is_some() || !self.d.wall.is_empty());
        if rows == 0 { ui.c.text(list, "No documents were found in these windows", F(12.5, REG), th.text2, Al::C); }
        let id = hid("dplist", 0);
        let full = rows as f32 * 38. + 12.;
        let off = ui.scroll_begin(id, list, full);
        let busy = self.far.is_some();
        for i in 0..rows {
            let b = r(list.x + 8., list.y + 6. + i as f32 * 38. - off, list.w - 16., 36.);
            if b.bottom() < list.y || b.y > list.bottom() { continue }
            let o = ui.click(hid("dprow", i), b);
            if o.hover && !busy { ui.c.rr(b, 9., th.hover) }
            let (on, sym, name, sub) = match self.d.docs.get(i) {
                Some(d) => (!d.off, if d.folder { "folder" } else { "file-text" }, d.name.clone(), if d.folder { "Folder, by its place only".into() } else { weight(d.size) }),
                None => (self.wall, "image", "Wallpaper".into(), String::new()),
            };
            tick(ui, r(b.x + 8., b.cy() - 9., 18., 18.), on);
            ui.c.sym_w(sym, b.x + 46., b.cy(), 16., th.text.a(0.7), 1.9);
            let sw = measure(&sub, F(11.5, REG));
            ui.c.text(r(b.x + 64., b.y, b.w - 84. - sw, b.h), &fit(&name, F(13., REG), b.w - 84. - sw, true), F(13., REG), th.text.a(if on { 1. } else { 0.5 }), Al::L);
            ui.c.text(r(b.x, b.y, b.w - 10., b.h), &sub, F(11.5, REG), th.text2, Al::Rt);
            if o.clicked && !busy { match self.d.docs.get_mut(i) { Some(d) => d.off ^= true, None => self.wall ^= true } }
        }
        ui.scroll_end(id, list, full);
        if !missing.is_empty() {
            let t = format!("Not on this PC: {}", missing.join(", "));
            ui.c.text(r(x + 2., list.bottom() + 6., w, 18.), &fit(&t, F(12., REG), w, false), F(12., REG), th.text2, Al::L);
        }
        // ---- the foot
        let word = if !self.err.is_empty() { self.err.clone() } else if let Some(k) = self.far { format!("{} %", (k * 100.) as u32) } else if new { "Only documents go along, never programs".into() } else if self.same { "Packed on this PC".into() } else { "From another PC. Open it only if you know who made it".into() };
let l = wrap(&word, F(11.5, REG), w - 214., 2);
        let col = if self.err.is_empty() { th.text2 } else { rgb(0xff3b30) };
        for (i, t) in l.iter().enumerate() { ui.c.text(r(x, foot + 27. - l.len() as f32 * 7.5 + i as f32 * 15., w - 210., 15.), t, F(11.5, REG), col, Al::L); }
        if let Some(k) = self.far { let b = r(x, foot + 6., w, 4.); ui.c.rr(b, 2., th.text.a(0.12)); ui.c.rr(r(b.x, b.y, (b.w * k).max(4.), 4.), 2., th.accent) }
        if ui.button(hid("dpno", 0), r(q.right() - 28. - 192., foot + 12., 90., 30.), "Cancel", false) || ui.key(Key::Esc) { return 1 }
        if !busy && (ui.button(hid("dpgo", 0), r(q.right() - 28. - 94., foot + 12., 94., 30.), if new { "Pack" } else { "Open" }, true) || ui.key(Key::Enter)) {
            self.err.clear();
            ui.cx.send(Cmd::App(if new { "pack-write" } else { "pack-open" }.into(), String::new()))
        }
        act
    }
}
/// Whether an app of a packed desktop is on this PC.
pub fn here(cx: &Cx, s: &crate::zones::Seat) -> bool {
    matches!(s.key.as_str(), "finder" | "settings") || cx.sys.apps.iter().any(|a| a.key == s.key || a.name.eq_ignore_ascii_case(&s.name)) || cx.sys.windows.iter().any(|w| w.key == s.key)
}
fn tick(ui: &mut Ui, b: R, on: bool) {
    let th = ui.cx.th.clone();
    if on { ui.c.circle(b.cx(), b.cy(), 9., th.accent); ui.c.sym_w("check", b.cx(), b.cy(), 11., Col::WHITE, 3.4) } else { ui.c.ring(b.cx(), b.cy(), 8.3, 1.4, th.text.a(0.35)) }
}
/// Its own file ending is all it takes to know one.
pub fn is(p: &str) -> bool { p.to_lowercase().ends_with(&format!(".{}", deskpack::END)) }
