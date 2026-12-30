//! A folder of the Dock, opened.
use crate::config::Pin;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

pub struct Folder {
    pub key: String,
    /// Where it hangs: the middle of its icon, and the top of it
    at: (f32, f32),
    name: String,
}
const CELL: f32 = 92.;
impl Folder {
    pub fn new(key: &str, at: (f32, f32), cx: &Cx) -> Folder {
        let name = cx.cfg.dock_pins.iter().find(|p| p.key == key).map(|p| p.name.clone()).unwrap_or_default();
        Folder { key: key.into(), at, name }
    }
    fn list(&self, cx: &Cx) -> Vec<Pin> {
        cx.cfg.dock_folders.get(&self.key).cloned().unwrap_or_default()
    }
    fn place(&self, cx: &Cx) -> R {
        let n = self.list(cx).len().max(1);
        let cols = if n <= 4 { n.max(2) } else if n <= 9 { 3 } else { 4 };
        let (w, h) = ((cols as f32 * CELL + 28.).max(230.), n.div_ceil(cols) as f32 * CELL + 62.);
        let (sw, sh) = cx.screen;
        let x = (self.at.0 - w / 2.).clamp(8., (sw - w - 8.).max(8.));
        // above its icon, or below it where the bar is at the top
        let y = if self.at.1 > sh / 2. { self.at.1 - h - 14. } else { self.at.1 + 14. };
        r(x, y.clamp(cx.th.bar_h + 6., (sh - h - 8.).max(cx.th.bar_h + 6.)), w, h)
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        self.place(cx).inset(-46.)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let q = self.place(ui.cx);
        let th = ui.cx.th.clone();
        let list = self.list(ui.cx);
        if ui.key(Key::Esc) || list.is_empty() {
            ui.cx.send(Cmd::Dismiss)
        }
        ui.panel(q, if th.liquid { 28. } else { th.panel_r.min(14.) }, th.glass_menu);
        let id = hid("fname", 0);
        let f = r(q.x + 14., q.y + 10., q.w - 28., 32.);
        let editing = ui.m.focus == id;
        if editing { ui.c.rr(f, 8., th.text.a(0.10)) }
        let (changed, done) = if editing {
            ui.field(id, f, &mut self.name, "Folder", F(15., SEMI), true)
        } else {
            let resp = ui.click(hid("fedit", 0), f);
            ui.c.text(f, if self.name.is_empty() { "Folder" } else { &self.name }, F(15., SEMI), th.text.a(if resp.hover { 0.75 } else { 1. }), Al::C);
            if resp.clicked {
                ui.m.focus = id;
                ui.m.caret = self.name.chars().count();
                ui.m.sel_all = true;
                ui.m.animating = true
            }
            (false, false)
        };
        if done { ui.m.focus = 0 }
        if changed {
            ui.cx.send(Cmd::FolderName(self.key.clone(), self.name.trim().chars().take(40).collect()))
        }
        let cols = (((q.w - 28.) / CELL) as usize).max(1);
        let x0 = q.cx() - cols.min(list.len().max(1)) as f32 * CELL / 2.;
        let mut hint = None;
        for (i, p) in list.iter().enumerate() {
            let c = r(x0 + (i % cols) as f32 * CELL, q.y + 48. + (i / cols) as f32 * CELL, CELL, CELL);
            let resp = ui.click(hid(&p.key, 410), c);
            if resp.hover { ui.c.rr(c.inset(3.), 14., th.text.a(0.08)) }
            let ic = R::center(c.cx(), c.y + 36., 56., 56.);
            let ic = if resp.held { ic.inset(2.) } else { ic };
            let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
            ui.cx.icons.app(ui.c, &p.key, &p.name, &p.path, ic, 1., st, dk);
            let run = ui.cx.sys.windows.iter().find(|w| w.key == p.key).map(|w| w.id);
            if run.is_some() { ui.c.circle(c.cx(), c.y + 86., 1.9, th.text.a(0.75)) }
            ui.c.text(r(c.x + 4., c.y + 66., c.w - 8., 16.), &p.name, F(11.5, REG), th.text, Al::C);
            if resp.clicked {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(run.map_or(Cmd::Launch(p.key.clone(), p.path.clone()), Cmd::Activate))
            }
            if resp.middle {
                ui.cx.send(Cmd::Dismiss);
                ui.cx.send(Cmd::Launch(p.key.clone(), p.path.clone()))
            }
            if resp.right { hint = Some(p.clone()) }
        }
        if let Some(p) = hint {
            let at = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
            let m = vec![Item::new("Open", Cmd::Launch(p.key.clone(), p.path.clone())), Item::sep(), Item::new("Take Out of Folder", Cmd::PinOut(self.key.clone(), p.key.clone())), Item::new("Remove from Dock", Cmd::Unpin(p.key))];
            ui.cx.send(Cmd::Show(Popup::Menu("start".into(), m, (at.0, at.1, false))))
        }
    }
}
