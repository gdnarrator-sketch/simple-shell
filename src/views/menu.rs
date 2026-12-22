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
}
fn item_h(i: &Item, liquid: bool) -> f32 {
    if i.sep {
        11.
    } else if i.head {
        22.
    } else if liquid {
        24.
    } else {
        22.
    }
}
fn pads(liquid: bool) -> f32 {
    if liquid {
        6.
    } else {
        5.
    }
}
fn width(items: &[Item]) -> f32 {
    let ic = items.iter().any(|i| !i.icon.is_empty());
    let w = items
        .iter()
        .map(|i| {
            let k = if i.keys.is_empty() { 0. } else { measure(&i.keys, F(13., REG)) + 26. };
            measure(&i.label, F(13., REG)) + k + if i.sub.is_empty() { 0. } else { 26. }
        })
        .fold(0f32, f32::max);
    (w + 46. + if ic { 23. } else { 0. }).clamp(120., 420.).ceil()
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
        let lq = cx.th.liquid;
        let items = spell(items, cx.th.fam);
        let w = width(&items);
        let h = items.iter().map(|i| item_h(i, lq)).sum::<f32>() + 2. * pads(lq);
        let (mut x, mut y) = (at.0 / cx.scale, at.1 / cx.scale);
        if at.2 {
            x -= w / 2.;
            y -= h;
        }
        let q = fit_screen(r(x, y, w, h), cx);
        Menu { owner: owner.into(), levels: vec![Level { items, q, hot: None, keys: false }], flash: None, armed: false }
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
        let lq = th.liquid;
        let pd = pads(lq);
        let mut open: Option<(usize, usize, R)> = None;
        let mut truncate: Option<usize> = None;
        let mut fire: Option<(usize, usize)> = None;
        let mut act: Option<(Option<Cmd>, Option<fn(&mut crate::config::Config)>)> = None;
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
            ui.panel(l.q, th.menu_r, th.glass_menu);
            let inner = l.q.inset(pd);
            let ic = l.items.iter().any(|i| !i.icon.is_empty());
            let chk = l.items.iter().any(|i| i.check);
            let mut y = inner.y;
            for n in 0..l.items.len() {
                let it = l.items[n].clone();
                let h = item_h(&it, lq);
                let q = r(inner.x, y, inner.w, h);
                y += h;
                if it.sep {
                    ui.c.rect(r(q.x + 10., q.cy(), q.w - 20., 0.8), th.text.a(0.14));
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
                let blink = self.flash.map_or(false, |f| f.0 == n && li == deepest && f.1 < 0.06);
                let hi = l.hot == Some(n) && !it.off && !blink;
                let ink = if hi { Col::WHITE } else if it.off { th.text3 } else { th.text };
                let mut ink = ink;
                if hi {
                    match th.fam {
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
                let mut x = q.x + if chk || !lq { 19. } else { 11. };
                if it.check {
                    ui.c.sym_w("check", q.x + 10., q.cy(), 12., ink, 3.);
                }
                if ic {
                    if !it.icon.is_empty() {
                        ui.c.sym_w(&it.icon, x + 8., q.cy(), 15., ink.a(0.9), 2.);
                    }
                    x += 23.;
                }
                ui.c.text(r(x, q.y, q.right() - x - 8., h), &it.label, F(13., REG), ink, Al::L);
                if !it.keys.is_empty() {
                    ui.c.text(r(x, q.y, q.right() - x - 10., h), &it.keys, F(13., REG), if hi && th.fam == Fam::Mac { Col::WHITE } else { th.text3.a(1.2) }, Al::Rt);
                }
                if !it.sub.is_empty() {
                    ui.c.sym_w("chevron-right", q.right() - 11., q.cy(), 13., ink.a(0.75), 2.6);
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
            let w = width(&items);
            let h = items.iter().map(|i| item_h(i, lq)).sum::<f32>() + 2. * pd;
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
                s(&mut ui.cx.cfg)
            }
            if let Some(c) = c {
                ui.cx.send(c)
            }
        }
    }
}
fn fit_screen(q: R, cx: &Cx) -> R {
    let (sw, sh) = cx.screen;
    r(q.x.min(sw - q.w - 5.).max(5.), q.y.min(sh - q.h - cx.th.panel_h.max(5.)).max((cx.th.bar_h - 1.).max(2.)), q.w, q.h)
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
