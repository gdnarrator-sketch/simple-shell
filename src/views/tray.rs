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
/// The bar of the glass looks: as many as fit before `end`, a finger's width apart, and the rest behind an arrow.
pub fn row(ui: &mut Ui, q: R, mut rx: f32, end: f32, ink: Col) -> f32 {
    let list: Vec<_> = ui.cx.sys.tray.iter().filter(|t| !t.hidden && t.icon.is_some()).cloned().collect();
    if list.is_empty() { return rx }
    const W: f32 = 34.;
    let s = ui.c.s;
    let fits = ((rx - end) / W).floor().max(2.) as usize;
    let (now, more) = if list.len() > fits { list.split_at(fits - 1) } else { (&list[..], &[][..]) };
    for t in now {
        let b = r(rx - W, q.y, W, q.h);
        let resp = ui.click(hid("trayi", t.id as usize), b);
        if resp.hover || resp.held { ui.c.rr(b.inset(2.), (q.h / 2. - 2.).max(4.), ink.a(if resp.held { 0.2 } else { 0.12 })) }
        if let Some(p) = &t.icon { ui.c.image(p, R::center(b.cx(), b.cy(), 17., 17.), 1.) }
        let at = ((b.cx() * s) as i32, (b.bottom() * s) as i32);
        let act = if ui.i.dbl && resp.down { Some(TrayAct::Double) } else if resp.clicked { Some(TrayAct::Click) } else if resp.right { Some(TrayAct::Menu) } else { None };
        if let Some(a) = act { ui.cx.send(Cmd::Tray(t.id, a, at)) }
        rx = b.x
    }
    if !more.is_empty() {
        let b = r(rx - 26., q.y, 26., q.h);
        let resp = ui.click(hid("traymore", 0), b);
        if resp.hover { ui.c.rr(b.inset(2.), (q.h / 2. - 2.).max(4.), ink.a(0.12)) }
        ui.c.sym_w("chevron-left", b.cx(), b.cy(), 14., ink, 2.6);
        if resp.down {
            let at = ((b.cx() * s) as i32, (b.bottom() * s) as i32);
            let l = more.iter().map(|t| { let n = t.tip.lines().next().unwrap_or("").trim(); Item::sub(if n.is_empty() { "An app without a name" } else { n }, vec![Item::new("Open", Cmd::Tray(t.id, TrayAct::Double, at)), Item::new("Click", Cmd::Tray(t.id, TrayAct::Click, at)), Item::new("Its Menu…", Cmd::Tray(t.id, TrayAct::Menu, at))]) }).collect();
            ui.cx.send(Cmd::Show(Popup::Menu("s:tray".into(), l, (b.x * s, b.bottom() * s, false))))
        }
        rx = b.x
    }
    rx
}
