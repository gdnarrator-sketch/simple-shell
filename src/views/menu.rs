//! Pull-down, pop-up and context menus with submenus.
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

const PAD: f32 = 52.;
pub struct Level {
    items: Vec<Item>,
    q: R,
    hot: Option<usize>,
    keys: bool,
}
pub struct Menu {
    pub owner: String,
    pub levels: Vec<Level>,
    flash: Option<(usize, f32)>,
    armed: bool,
    /// The Dock's menus point at their icon
    tip: Option<(f32, f32)>,
}
/// The icon in the Dock whose menu is open.
pub static OF: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
impl Drop for Menu {
    fn drop(&mut self) {
        if self.owner.starts_with("dock") { OF.lock().unwrap_or_else(|e| e.into_inner()).clear() }
    }
}
pub(crate) fn item_h(i: &Item, row: f32) -> f32 {
    if i.sep {
        if row < 21. { 12. } else { 11. }
    } else if i.head {
        if i.keys.is_empty() { 22. } else { 28. }
    } else {
        row
    }
}
/// Some items carry their symbol in every version, such as the places in Go.
fn pictured(i: &Item, th: &crate::theme::Theme) -> bool {
    i.icon.starts_with(['!', '#', '~']) || th.menu_icons && !i.icon.is_empty()
}
fn width(items: &[Item], th: &crate::theme::Theme) -> f32 {
    let ic = items.iter().any(|i| pictured(i, th));
    let chk = th.fam == Fam::Mac && items.iter().any(|i| i.check);
    let w = items
        .iter()
        .map(|i| {
            let f = F(if th.flat() { 14. } else { 13. }, REG);
            let k = if i.keys.is_empty() { 0. } else { measure(&i.keys, f) + 26. };
            measure(&i.label, f) + k + if i.sub.is_empty() { 0. } else { 26. }
        })
        .fold(0f32, f32::max);
    (w + 2. * (th.menu_pad + th.menu_text) + if th.fam == Fam::Mac { 4. } else { -2. } + if ic { th.menu_icon - th.menu_text } else { 0. } + if chk { 10. } else { 0. }).clamp(120., 420.).ceil()
}
/// Mac styles show shortcut symbols; the others spell the keys out.
pub fn combo(k: &str, fam: Fam) -> String {
    if fam == Fam::Mac {
        return k.into();
    }
    let mut out = String::new();
    for (g, name) in [('⌘', "Ctrl+"), ('⌃', "Ctrl+"), ('⌥', "Alt+"), ('⇧', "Shift+")] {
        if k.contains(g) && !out.contains(name) {
            out += name
        }
    }
    for c in k.chars().filter(|c| !"⌘⌃⌥⇧".contains(*c)) {
        match c {
            '⌦' | '⌫' => out += "Del",
            c => out.push(c),
        }
    }
    out
}
fn spell(mut items: Vec<Item>, fam: Fam) -> Vec<Item> {
    items.iter_mut().for_each(|i| i.keys = combo(&i.keys, fam));
    items
}
impl Menu {
    /// `at` is in screen device pixels; `up` anchors the bottom edge there.
    pub fn new(owner: &str, items: Vec<Item>, at: (f32, f32, bool), cx: &Cx) -> Menu {
        let items = spell(items, cx.th.fam);
        let w = width(&items, &cx.th);
        let h = items.iter().map(|i| item_h(i, cx.th.menu_row)).sum::<f32>() + 2. * cx.th.menu_pad;
        let (mut x, mut y) = (at.0 / cx.scale, at.1 / cx.scale);
        if at.2 {
            x -= w / 2.;
            y -= h;
        }
        let mut tip = None;
        let w = if owner.starts_with("dock-") && cx.th.fam == Fam::Mac {
            // it stands a little to the side, like a word somebody says
            let t = (at.0 / cx.scale, at.1 / cx.scale);
            tip = Some(t);
            let w = w.max(200.);
            (x, y) = match owner { "dock-l" => (t.0 + 9., t.1 - 27.), "dock-r" => (t.0 - 9. - w, t.1 - 27.), _ => (t.0 - 27., t.1 - 9. - h) };
            w
        } else { w };
        let q = fit_screen(r(x, y, w, h), cx);
        // one that had to move too far points nowhere
        let tip = tip.filter(|t| match owner { "dock-l" | "dock-r" => t.1 > q.y + 18. && t.1 < q.bottom() - 18., _ => t.0 > q.x + 18. && t.0 < q.right() - 18. });
        Menu { owner: owner.into(), levels: vec![Level { items, q, hot: None, keys: false }], flash: None, armed: false, tip }
    }
    pub fn bounds(&self) -> R {
        let mut b = self.levels[0].q;
        for l in &self.levels {
            let (x, y) = (b.x.min(l.q.x), b.y.min(l.q.y));
            b = r(x, y, b.right().max(l.q.right()) - x, b.bottom().max(l.q.bottom()) - y);
        }
        let b = b.inset(-PAD);
        r(b.x.floor(), b.y.floor(), b.w.ceil() + 1., b.h.ceil() + 1.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let pd = th.menu_pad;
        let mut open: Option<(usize, usize, R)> = None;
        let mut truncate: Option<usize> = None;
        let mut fire: Option<(usize, usize)> = None;
        let mut act: Option<(Option<Cmd>, Option<Set>)> = None;
        // Dragging from the menu bar onto an item and releasing selects it, as on the Mac.
        if self.levels.iter().any(|l| l.q.has(ui.i.mouse)) {
            self.armed = true;
        }
        if let Some((n, t)) = &mut self.flash {
            *t += ui.dt;
            ui.m.animating = true;
            if *t > 0.14 {
                let l = self.levels.last().unwrap();
                let it = &l.items[*n];
                act = Some((it.cmd.as_deref().cloned(), it.set));
            }
        }
        let deepest = self.levels.len() - 1;
        for k in &ui.i.keys {
            let l = &mut self.levels[deepest];
            let n = l.items.len();
            let sel = |i: &Item| !i.sep && !i.off;
            match k {
                Key::Down | Key::Up if l.items.iter().any(sel) => {
                    let mut i = l.hot.unwrap_or(if *k == Key::Down { n - 1 } else { 0 });
                    loop {
                        i = if *k == Key::Down { (i + 1) % n } else { (i + n - 1) % n };
                        if sel(&l.items[i]) {
                            break;
                        }
                    }
                    l.hot = Some(i);
                    l.keys = true;
                }
                Key::Enter => {
                    if let Some(h) = l.hot {
                        fire = Some((deepest, h))
                    }
                }
                Key::Left if deepest > 0 => truncate = Some(deepest),
                Key::Esc => ui.cx.cmds.push(Cmd::Dismiss),
                _ => {}
            }
        }
        for li in 0..self.levels.len() {
            let child_hot = self.levels.get(li + 1).is_some();
            let l = &mut self.levels[li];
            let flush = th.flat() && li == 0 && (self.owner.starts_with("m:") || self.owner.starts_with("s:"));
            if flush {
                // hangs from the bar: only the lower corners are round
                ui.c.push(r(l.q.x - 60., l.q.y, l.q.w + 120., l.q.h + 60.), 1.);
                ui.panel(r(l.q.x, l.q.y - 12., l.q.w, l.q.h + 12.), th.menu_r, th.glass_menu);
                ui.c.pop()
            } else if let Some(t) = self.tip.filter(|_| li == 0) {
                let bd = ui.bd.clone();
                ui.c.shadow(l.q, th.menu_r, 26., 6., Col::BLACK.a(if th.dark { 0.42 } else { 0.24 }));
                ui.c.speech(l.q, th.menu_r, t, &bd, Glass { lens: th.glass_menu.lens.min(0.7), ..th.glass_menu }, Col::BLACK.a(if th.dark { 0.55 } else { 0.24 }))
            } else {
                ui.panel(l.q, th.menu_r, th.glass_menu)
            }
            let inner = if th.flat() { r(l.q.x, l.q.y + pd, l.q.w, l.q.h - 2. * pd) } else { l.q.inset(pd) };
            let ic = l.items.iter().any(|i| pictured(i, &th));
            let chk = l.items.iter().any(|i| i.check);
            let mut y = inner.y;
            for n in 0..l.items.len() {
                let it = l.items[n].clone();
                let h = item_h(&it, th.menu_row);
                let q = r(inner.x, y, inner.w, h);
                y += h;
                if it.sep {
                    if th.flat() {
                        ui.c.rect(r(q.x + 1., q.cy() - 0.5, q.w - 2., if th.aqua() { 1. } else { 2. }), th.text.a(if th.aqua() { 0.16 } else { 0.10 }))
                    } else {
                        ui.c.rect(r(q.x + 10., q.cy(), q.w - 20., 0.8), th.text.a(0.14))
                    }
                    continue;
                }
                if it.head && !it.keys.is_empty() {
                    // a panel's title, with its value at the other end
                    ui.c.text(r(q.x + 10., q.y, q.w - 20., h), &it.label, F(13., BOLD), th.text, Al::L);
                    ui.c.text(r(q.x + 10., q.y, q.w - 20., h), &it.keys, F(13., REG), th.text2, Al::Rt);
                    continue;
                }
                if it.head {
                    ui.c.text(r(q.x + 10., q.y, q.w, h), &it.label, F(11., SEMI), th.text2, Al::L);
                    continue;
                }
                let over = ui.i.inside && q.has(ui.i.mouse) && self.flash.is_none();
                if over && (!l.keys || ui.i.pressed) {
                    if l.hot != Some(n) {
                        l.hot = Some(n);
                        if child_hot {
                            truncate = Some(li + 1)
                        }
                    }
                    if !it.sub.is_empty() && !it.off && !child_hot {
                        open = Some((li, n, q))
                    }
                } else if !l.q.has(ui.i.mouse) && !child_hot && l.hot == Some(n) && !l.keys && self.flash.is_none() {
                    l.hot = None
                }
                let blink = self.flash.map_or(false, |f| f.0 == n && li == deepest && f.1 < 0.066);
                let hi = l.hot == Some(n) && !it.off && !blink;
                let ink = if hi { Col::WHITE } else if it.off { th.text3 } else { th.text };
                let mut ink = ink;
                if hi {
                    match th.fam {
                        Fam::Mac if th.aqua() => ui.c.rr_grad(q, 0., rgb(0x6c8bf0), rgb(0x264fe9), false),
                        Fam::Mac if th.flat() => ui.c.rect(q, th.accent.mix(rgb(0x4078e5), 0.5)),
                        Fam::Mac => ui.c.rr(q, th.item_r, th.accent),
                        Fam::Plasma => {
                            ui.c.rr(q, th.item_r, th.accent.a(0.32));
                            ui.c.stroke(q, th.item_r, 1., th.accent);
                            ink = th.text
                        }
                        Fam::Win7 => {
                            ui.c.rr_grad(q, 3., th.accent.a(0.10), th.accent.a(0.26), false);
                            ui.c.stroke(q, 3., 1., th.accent.a(0.65));
                            ink = th.text
                        }
                        _ => {
                            ui.c.rr(q, th.item_r, th.text.a(0.11));
                            ink = th.text
                        }
                    }
                }
                let chk = if chk && th.fam == Fam::Mac && !th.flat() { 10. } else { 0. };
                let mut x = q.x + th.menu_text + chk;
                if it.check {
                    ui.c.sym_w("check", q.x + if th.flat() { 11. } else { 10. }, q.cy(), 12., ink, 3.);
                }
                if ic {
                    // on the Mac, words without an icon start where the icons do
                    let dx = th.menu_icon - th.menu_text;
                    if let Some(c) = it.icon.strip_prefix('#') {
                        let c = rgb(u32::from_str_radix(c, 16).unwrap_or(0));
                        ui.c.circle(x + 7., q.cy(), 6.5, c);
                        ui.c.ring(x + 7., q.cy(), 6.2, 0.6, Col::BLACK.a(0.12));
                        x += 21.
                    } else if let Some(p) = it.icon.strip_prefix('~') {
                        // the picture of a folder
                        if p.contains(':') && !p.contains(['\\', '/']) { ui.c.sym_w(if p.starts_with("recents") { "f-recents" } else { "folder" }, x + 8., q.cy(), 15., ink.a(0.85), 2.) } else { ui.cx.icons.file(ui.c, p, "", true, R::center(x + 8., q.cy(), 16., 16.), th.accent) }
                        x += 22.
                    } else if pictured(&it, &th) || th.fam != Fam::Mac {
                        ui.c.sym_w(it.icon.trim_start_matches('!'), if th.fam == Fam::Mac { x + dx - 16. } else { x + 8. }, q.cy(), 15., ink.a(0.9), 2.);
                        x += dx;
                    }
                }
                ui.c.text(r(x, q.y, q.right() - x - 8., h), &it.label, F(if th.flat() { 14. } else { 13. }, REG), ink, Al::L);
                if !it.keys.is_empty() {
                    ui.c.text(r(x, q.y, q.right() - x - 10., h), &it.keys, F(if th.flat() { 14. } else { 13. }, REG), if hi && th.fam == Fam::Mac { Col::WHITE } else if th.flat() { ink } else { th.text3.a(1.2) }, Al::Rt);
                }
                if !it.sub.is_empty() {
                    if th.flat() {
                        let x = q.right() - 12.;
                        ui.c.poly(&[(x - 4., q.cy() - 4.5), (x + 4., q.cy()), (x - 4., q.cy() + 4.5)], ink)
                    } else {
                        ui.c.sym_w("chevron-right", q.right() - 11., q.cy(), 13., ink.a(0.75), 2.6)
                    }
                }
                if over && !it.off && it.sub.is_empty() && ui.i.released && self.armed {
                    fire = Some((li, n))
                }
            }
        }
        if let Some((li, n)) = fire {
            if !self.levels[li].items[n].sub.is_empty() {
                open = Some((li, n, r(self.levels[li].q.x, self.levels[li].q.y, self.levels[li].q.w, 24.)));
            } else if self.flash.is_none() {
                self.levels.truncate(li + 1);
                self.flash = Some((n, 0.));
                ui.m.animating = true;
            }
        } else if let Some(t) = truncate {
            self.levels.truncate(t);
            ui.m.animating = true;
        }
        if let Some((li, n, q)) = open {
            self.levels.truncate(li + 1);
            let items = spell(self.levels[li].items[n].sub.clone(), ui.cx.th.fam);
            let w = width(&items, &th);
            let h = items.iter().map(|i| item_h(i, th.menu_row)).sum::<f32>() + 2. * pd;
            let p = self.levels[li].q;
            let mut x = p.right() - 3.;
            if x + w > ui.cx.screen.0 - 4. {
                x = p.x - w + 3.
            }
            let q = fit_screen(r(x, q.y - pd, w, h), ui.cx);
            self.levels.push(Level { items, q, hot: None, keys: false });
            ui.m.animating = true;
        }
        if let Some((c, s)) = act {
            self.flash = None;
            ui.cx.send(Cmd::Dismiss);
            if let Some(s) = s {
                match s {
                    Set::Here(f) => f(&mut ui.cx.cfg),
                    // it belongs to a window in its box, which makes the change itself
                    #[cfg(not(target_arch = "wasm32"))]
                    Set::There(n) => {
                        crate::sealed::LATER.lock().unwrap().push(n);
                        ui.cx.cmds.push(Cmd::ConfigChanged)
                    }
                    #[cfg(target_arch = "wasm32")]
                    Set::There(_) => {}
                }
            }
            if let Some(c) = c {
                ui.cx.send(c)
            }
        }
    }
}
fn fit_screen(q: R, cx: &Cx) -> R {
    let (sw, sh) = cx.screen;
    use crate::config::PanelPos::*;
    let (a, b) = match cx.cfg.panel_pos {
        _ if !cx.th.fam.panel() => (cx.th.bar_h - 1., 5.),
        Bottom => (cx.th.bar_h - 1., cx.th.panel_h),
        Top => (cx.th.bar_h + cx.th.panel_h, 5.),
        Set => (cx.th.bar_h - 1., 5.),
    };
    r(q.x.min(sw - q.w - 5.).max(5.), q.y.min(sh - q.h - b.max(5.)).max(a.max(2.)), q.w, q.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_match_the_style() {
        assert_eq!(combo("⇧⌘N", Fam::Mac), "⇧⌘N");
        assert_eq!(combo("⇧⌘N", Fam::Win10), "Ctrl+Shift+N");
        assert_eq!(combo("⌃⌥⇧F12", Fam::Plasma), "Ctrl+Alt+Shift+F12");
        assert_eq!(combo("⌥Enter", Fam::Gnome), "Alt+Enter");
        assert_eq!(combo("Space", Fam::Win7), "Space");
        assert_eq!(combo("", Fam::Win7), "");
    }
}
