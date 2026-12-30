//! The zones that show while a window is dragged with Shift held.
use crate::gfx::*;
use crate::ui::*;

#[derive(Default)]
pub struct Zones {
    pub list: Vec<R>,
    pub hot: Option<usize>,
}
impl Zones {
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let k = if th.liquid { 18. } else { (th.win_r).max(4.) };
        for (i, q) in self.list.iter().enumerate() {
            let t = ui.anim(hid("zone", i), (self.hot == Some(i)) as u8 as f32, 20.);
            ui.c.rr(*q, k, Col::WHITE.a(0.16).mix(th.accent.a(0.42), t));
            ui.c.stroke(q.inset(1.), k - 1., 1.5 + t, Col::WHITE.a(0.55 + 0.35 * t));
        }
    }
}
