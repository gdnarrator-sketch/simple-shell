//! A bar whose chosen part can be taken along by a drop of glass, larger than the bar itself.
use crate::gfx::*;
use crate::ui::*;

#[derive(Default, Clone)]
pub struct Drop {
    at: Option<f32>,
    /// Stays where it is, for pictures
    pub still: Option<f32>,
}
impl Drop {
    /// `mids` are the middles of the parts, `w` how wide the chosen one is marked. `put` draws part `i` around `x`,
    /// `k` times its size. Gives back the part that was let go of.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ui: &mut Ui, id: u64, b: R, mids: &[f32], w: f32, sel: Option<usize>, col: Col, put: &dyn Fn(&mut Ui, usize, f32, f32, Col)) -> Option<usize> {
        let th = ui.cx.th.clone();
        let (n, m) = (mids.len(), ui.i.mouse.0);
        let near = |x: f32| (0..n).min_by(|a, b| (mids[*a] - x).abs().total_cmp(&(mids[*b] - x).abs())).unwrap_or(0);
        let own = mids.iter().any(|x| (x - m).abs() <= w / 2.);
        let area = r(mids[0] - w / 2., b.y, mids[n - 1] - mids[0] + w, b.h);
        let over = ui.i.inside && b.has(ui.i.mouse) && own;
        let p = if own || ui.m.active == id { ui.click(id, area) } else { Default::default() };
        if p.down { self.at = Some(mids[near(m)]) }
        let held = ui.m.active == id && ui.i.down;
        let rest = sel.map(|s| mids[s]);
        let to = if held { m.clamp(mids[0], mids[n - 1]) } else { rest.unwrap_or(self.at.unwrap_or(mids[0])) };
        let mut picked = None;
        if ui.i.released && ui.m.active == id && self.at.is_some() { picked = Some(near(m)) }
        let hot = self.at.is_some_and(|x| held || (x - to).abs() > 0.8);
        let mut t = ui.anim(id ^ 0x5bd1, hot as u8 as f32, 16.);
        if let Some(x) = self.at {
            let x = x + (to - x) * (1. - (-ui.dt * 18.).exp());
            self.at = if !held && t < 0.02 { None } else { Some(x) };
            ui.m.animating |= self.at.is_some()
        }
        if let Some(s) = &mut self.still { t = 1.; if *s < 0. { *s = (mids[1] + mids[2]) / 2. - 12. } }
        let at = self.still.or(self.at).or(rest);
        let (ph, rad) = (b.h - 12., (b.h - 12.) / 2.);
        if over && !held { let i = near(m); if Some(i) != sel { ui.c.rr(R::center(mids[i], b.cy(), w, ph), rad, th.text.a(0.09)) } }
        if let Some(x) = at.filter(|_| sel.is_some() || t > 0.03) { ui.c.rr(R::center(x, b.cy(), w, ph), rad, col.a(1. - t)) }
        for i in 0..n { put(ui, i, mids[i], 1., if Some(i) == sel && t < 0.5 { Col::WHITE } else { th.text }) }
        let Some(at) = at.filter(|_| t >= 0.03) else { return picked };
        let l = R::center(at, b.cy(), w + 20. * t, b.h - 6. + 14. * t);
        let rad = l.h / 2.;
        ui.c.shadow(l, rad, 12., 3., Col::BLACK.a(0.30 * t));
        ui.clip_push(l);
        // what the bar looks like behind it, a little lighter
        ui.c.rr(l, rad, if th.dark { rgb(0x2c2c2f) } else { rgb(0xf6f6f8) }.a(t));
        ui.c.rr_grad(l, rad, Col::WHITE.a(if th.dark { 0.07 } else { 0.5 } * t), Col::WHITE.a(0.), false);
        let side = 8.;
        let seen = |ui: &mut Ui, k: f32, c: Col, dx: f32| for (i, x) in mids.iter().enumerate() { put(ui, i, at + (x - at) * (1. + (k - 1.) * 0.6) + dx, k, c) };
        ui.clip_push(r(l.x + side, l.y, l.w - 2. * side, l.h));
        seen(ui, 1. + 0.16 * t, th.text.a(t), 0.);
        ui.clip_pop();
        // at its ends the light falls apart into colors, and what is behind bends
        for s in [-1f32, 1.] {
            ui.clip_push(if s < 0. { r(l.x, l.y, side, l.h) } else { r(l.right() - side, l.y, side, l.h) });
            for (c, d) in [(rgb(0x3d7bff), 2.2), (rgb(0xffb02e), -2.2), (th.text, 0.)] { seen(ui, 1.34, c.a(0.8 * t), s * (d - 5.)) }
            ui.clip_pop()
        }
        ui.clip_pop();
        ui.c.stroke(l, rad, 0.8, Col::BLACK.a(if th.dark { 0.65 } else { 0.22 } * t));
        ui.c.stroke(l.inset(1.), rad - 1., 1., Col::WHITE.a(if th.dark { 0.22 } else { 0.9 } * t));
        for (y, a, z) in [(l.y, 0xffa85c, 0x5cc8ff), (l.bottom() - 5., 0x5cc8ff, 0xffa85c)] {
            ui.clip_push(r(l.x, y, l.w, 5.));
            ui.c.stroke(l.inset(2.), rad - 2., 1., rgb(a).a(0.38 * t));
            ui.c.stroke(l.inset(3.), rad - 3., 1., rgb(z).a(0.26 * t));
            ui.clip_pop()
        }
        picked
    }
}
