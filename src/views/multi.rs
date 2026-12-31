//! Settings pages for corners, windows, pictures of the screen, the clipboard, and what was changed.
use super::*;
use crate::{corners, perf, zones};

pub const WINDOWS: &str = "Windows & Hot Corners";
pub const SHOTS: &str = "Screenshots & Clipboard";
impl Settings {
    pub(super) fn windows_page(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let mac = crate::plat::mac();
        f.head(ui, "Hot Corners");
        self.corners(ui, f, c);
        if mac {
            return;
        }
        f.head(ui, "Desktops");
        let g = f.group(ui, &[46.])[0];
        c.desks = sw(ui, g, "Several desktops", "Each with its own windows. Win Ctrl D makes one, Win Ctrl and an arrow goes to the next", c.desks);
        f.head(ui, "Stage Manager");
        let g = f.group(ui, &[46.])[0];
        c.stage = sw(ui, g, "Stage Manager", "The app you use has the middle, the others wait at the side", c.stage);
        f.head(ui, "Snapping");
        let hs: &[f32] = if c.snap_zones { &[46., 78.] } else { &[46.] };
        let g = f.group(ui, hs);
        c.snap_zones = sw(ui, g[0], "Snap zones", "Hold Shift while you drag a window, and drop it into a zone", c.snap_zones);
        if g.len() > 1 {
            let th = ui.cx.th.clone();
            let n = zones::LAYOUTS.len() as f32;
            let w = ((g[1].w - 8. * (n - 1.)) / n).min(84.);
            let x0 = g[1].x + (g[1].w - n * w - 8. * (n - 1.)) / 2.;
            for (i, (name, l)) in zones::LAYOUTS.iter().enumerate() {
                let q = r(x0 + i as f32 * (w + 8.), g[1].cy() - 26., w, 52.);
                let resp = ui.click(hid(name, 951), q);
                let on = c.snap_layout as usize == i;
                ui.c.rr(q, 6., th.text.a(if resp.hover { 0.10 } else { 0.05 }));
                if on { ui.c.stroke(q, 6., 2., th.accent) }
                for z in l.iter() {
                    let k = q.inset(5.);
                    let p = r(k.x + z[0] * k.w, k.y + z[1] * k.h, z[2] * k.w, z[3] * k.h).inset(1.);
                    ui.c.rr(p, 2., if on { th.accent.a(0.75) } else { th.text.a(0.28) })
                }
                if resp.clicked { c.snap_layout = i as u8 }
            }
        }
        f.head(ui, "Going Back and Finding Out");
        let g = f.group(ui, &[46., 46., 46.]);
        let on = sw(ui, g[0], "Time Ribbon", "Windows key and J. Go back to a moment and open again what was open. Names only, kept on this PC", c.ribbon);
        if on != c.ribbon { ui.cx.send(Cmd::App(if on { "ribbon-on" } else { "ribbon-off" }.into(), String::new())) }
        c.what = sw(ui, g[1], "What Is This?", "Windows key and the question mark. Says what the window under the pointer is", c.what);
        if act(ui, g[2], "Pack this desktop", "The open windows, their documents and the wallpaper in one file", "Pack…") { ui.cx.send(Cmd::App("pack".into(), String::new())) }
        f.head(ui, "Window Sets");
        let n = c.sets.len();
        let mut hs = vec![46.];
        hs.extend(vec![44.; n]);
        let g = f.group(ui, &hs);
        if act(ui, g[0], "Save the windows that are open", "One click brings those apps back, each where it was", "Save") {
            ui.cx.send(Cmd::SetSave(String::new()))
        }
        let th = ui.cx.th.clone();
        for (i, q) in g.iter().skip(1).enumerate() {
            let s = &mut c.sets[i];
            let id = hid("setname", i);
            let b = r(q.x - 4., q.cy() - 13., q.w - 250., 26.);
            if ui.m.focus == id { ui.c.rr(b, 6., th.text.a(0.08)) }
            let mut t = s.name.clone();
            if ui.field(id, b, &mut t, "Name", F(13., REG), true).0 && t.chars().count() < 60 { s.name = t }
            // what is in it
            let mut keys: Vec<(&str, &str, &str)> = vec![];
            for x in &s.seats {
                if !keys.iter().any(|k| k.0 == x.key) { keys.push((&x.key, &x.name, &x.path)) }
            }
            for (k, (key, name, path)) in keys.iter().take(4).enumerate() {
                let (st, dk) = (c.icon_style, th.dark);
                ui.cx.icons.app(ui.c, key, name, path, R::center(q.right() - 230. + k as f32 * 25., q.cy(), 22., 22.), 1., st, dk)
            }
            if ui.button(hid("setopen", i), r(q.right() - 116., q.cy() - 12., 76., 24.), "Open", false) {
                ui.cx.send(Cmd::SetOpen(i))
            }
            if ui.tool(hid("setdrop", i), r(q.right() - 28., q.cy() - 13., 28., 26.), "trash-2", false, false).clicked {
                ui.cx.send(Cmd::SetDrop(i))
            }
        }
    }
    /// The screen in small, with a choice beside each of its corners.
    fn corners(&mut self, ui: &mut Ui, f: &mut Form, c: &Config) {
        let q = f.group(ui, &[128.])[0];
        let th = ui.cx.th.clone();
        let s = R::center(q.cx(), q.cy(), 156., 97.);
        ui.c.rr(s.inset(-3.), 9., Col::BLACK.a(0.85));
        let p = wall_thumb(ui.cx, c.look, th.dark);
        ui.c.cover(&p, s, 6.);
        let mac = crate::plat::mac();
        for i in 0..4 {
            let (right, low) = (i % 2 == 1, i > 1);
            let id = c.corners[i].as_str();
            let on = !id.is_empty();
            let at = (if right { s.right() - 9. } else { s.x + 9. }, if low { s.bottom() - 9. } else { s.y + 9. });
            ui.c.circle(at.0, at.1, 5., Col::WHITE.a(if on { 1. } else { 0.35 }));
            if on { ui.c.circle(at.0, at.1, 3.2, th.accent) }
            let name = corners::name(id);
            let w = measure(name, F(13., REG)) + if th.flat() { 38. } else { 34. };
            let x = if right { s.right() + 14. + w } else { s.x - 14. };
            let now = id.to_string();
            ui.picker(hid("corner", i), x, if low { s.bottom() - 14. } else { s.y + 14. }, name, || corners::ACTS.iter().filter(|a| !(a.2 && mac)).map(|a| Item::new(a.1, Cmd::Corner(i, a.0.into())).on(a.0 == now)).collect());
        }
    }
    pub(super) fn shots_page(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        if crate::plat::mac() {
            let g = f.group(ui, &[46.])[0];
            return win_link(ui, g, "Screenshots", "Press ⇧⌘5, or ⇧⌘4 for a part of the screen", "ms-settings:easeofaccess-keyboard");
        }
        f.head(ui, "Screenshots");
        let g = f.group(ui, &[46., 46., 46.]);
        c.shot_keys = sw(ui, g[0], "Print Screen opens the screenshot tool", "So does Win+Shift+S. For pictures and recordings", c.shot_keys);
        if act(ui, g[1], "Take a screenshot now", "You can draw on it, hide parts of it, and copy the text in it", "Open") {
            ui.cx.send(Cmd::Shot(String::new()))
        }
        if act(ui, g[2], "Where they are", "Pictures › Screenshots, and Videos › Screen Recordings", "Show") {
            ui.cx.send(Cmd::Shot("folder".into()))
        }
        f.head(ui, "Clipboard History");
        let g = f.group(ui, if c.clips { &[46., 46.] } else { &[46.] });
        c.clips = sw(ui, g[0], "Remember what I copy", "Win+V shows it. Kept in memory only, without passwords", c.clips);
        if g.len() > 1 && act(ui, g[1], "Forget everything", "Pinned things too", "Forget") {
            ui.cx.send(Cmd::Clip(0, "forget".into()))
        }
    }
    /// How loud each app is.
    pub(super) fn voices(&mut self, ui: &mut Ui, f: &mut Form) {
        let l = ui.cx.sys.voices.clone();
        if crate::plat::mac() || l.is_empty() {
            return;
        }
        f.head(ui, "Apps");
        let g = f.group(ui, &vec![44.; l.len()]);
        for (q, v) in g.iter().zip(&l) {
            voice(ui, *q, v, 200.)
        }
    }
    /// Every switch that was changed here, with the way back.
    pub(super) fn changes(&mut self, ui: &mut Ui, f: &mut Form) {
        let p = ui.cx.sys.perf.clone();
        if p.log.is_empty() {
            return;
        }
        f.head(ui, "Changes");
        let now = crate::clock::millis() / 1000;
        let l: Vec<&Change> = p.log.iter().filter(|c| perf::get(&c.id).is_some()).take(if self.open & 64 != 0 { 60 } else { 6 }).collect();
        let g = f.group(ui, &vec![44.; l.len()]);
        for (q, c) in g.iter().zip(&l) {
            let t = perf::get(&c.id).unwrap();
            let when = crate::clips::ago(c.at, now);
            let s = format!("Turned {}, {when}{}", if c.to { "on" } else { "off" }, if c.back { ", and taken back" } else { "" });
            lab(ui, *q, t.name, &s);
            let open = crate::undo::open(&p.log, c, &p.on);
            if open && !p.busy && ui.button(hid("chg", c.n as usize), r(q.right() - 70., q.cy() - 12., 70., 24.), "Undo", false) {
                ui.cx.send(Cmd::Undo(c.n, false))
            }
            // back to how everything was before this one
            let later = p.log.iter().any(|x| x.n > c.n && !x.back);
            if open && later && !p.busy {
                let b = R::center(q.right() - 92., q.cy(), 28., 26.);
                let e = ui.tool(hid("chgall", c.n as usize), b, "history", false, false);
                if e.clicked {
                    let n = p.log.iter().filter(|x| x.n >= c.n && !x.back).count();
                    ui.cx.send(Cmd::Show(Popup::Alert(format!("Take back {n} changes?"), format!("“{}” and everything you changed after it go back to how they were.", t.name), "Take Back".into(), Box::new(Cmd::Undo(c.n, true)))))
                }
            }
        }
        if p.log.len() > 6 {
            let t = if self.open & 64 != 0 { "Show Less" } else { "Show All" };
            if ui.button(hid("chgmore", 0), r(f.x, f.y, 100., 24.), t, false) {
                self.open ^= 64
            }
            f.y += 34.
        }
    }
}
/// One app with its volume: its icon, name, a slider, and a button that silences it.
pub fn voice(ui: &mut Ui, q: R, v: &Voice, w: f32) {
    let th = ui.cx.th.clone();
    let ic = R::center(q.x + 13., q.cy(), 24., 24.);
    if v.exe.is_empty() {
        ui.c.sym_w("bell", ic.cx(), ic.cy(), 17., th.text2, 2.)
    } else {
        match ui.cx.icons.raw(&v.exe) {
            Some(p) => ui.c.image(&p, ic, 1.),
            None => ui.c.sym_w("app-window", ic.cx(), ic.cy(), 17., th.text2, 2.),
        }
    }
    ui.c.text(r(q.x + 34., q.y, q.w - w - 76., q.h), &v.name, F(13., REG), th.text, Al::L);
    let b = R::center(q.right() - 12., q.cy(), 26., 26.);
    if ui.tool(hid(&v.key, 961), b, if v.muted { "volume-x" } else { "volume-2" }, false, false).clicked {
        ui.cx.sys.voices.iter_mut().filter(|x| x.key == v.key).for_each(|x| x.muted = !v.muted);
        ui.cx.send(Cmd::AppMute(v.key.clone(), !v.muted))
    }
    let mut k = if v.muted { 0. } else { v.volume };
    if ui.slider(hid(&v.key, 960), r(q.right() - w - 32., q.y, w, q.h), &mut k) {
        ui.cx.sys.voices.iter_mut().filter(|x| x.key == v.key).for_each(|x| (x.volume, x.muted) = (k, false));
        if v.muted {
            ui.cx.send(Cmd::AppMute(v.key.clone(), false))
        }
        ui.cx.send(Cmd::AppVolume(v.key.clone(), k))
    }
}
