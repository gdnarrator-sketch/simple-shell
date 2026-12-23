//! Icons that other apps put in the tray, drawn into whichever bar the current style has.
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;

/// Lays the icons out leftwards from `rx`. Returns where they start.
pub fn icons(ui: &mut Ui, q: R, mut rx: f32, size: f32, ink: Col, up: bool) -> f32 {
    let list = ui.cx.sys.tray.clone();
    let s = ui.c.s;
    let room = 7;
    let show = list.iter().filter(|t| !t.hidden && t.icon.is_some());
    for t in show.take(room) {
        let b = r(rx - size - 10., q.y, size + 10., q.h);
        let resp = ui.click(hid("trayi", t.id as usize), b);
        if resp.hover {
            ui.c.rr(b.inset(2.), 4., ink.a(0.12))
        }
        if let Some(p) = &t.icon {
            ui.c.image(p, R::center(b.cx(), b.cy(), size, size), 1.)
        }
        let at = ((b.cx() * s) as i32, (if up { b.y } else { b.bottom() } * s) as i32);
        let act = if ui.i.dbl && resp.down { Some(TrayAct::Double) } else if resp.clicked { Some(TrayAct::Click) } else if resp.right { Some(TrayAct::Menu) } else { None };
        if let Some(a) = act {
            ui.cx.send(Cmd::Tray(t.id, a, at))
        }
        rx = b.x;
    }
    rx
}
