//! Stage Manager: the app in use has the middle to itself, the others wait at the side as small pictures.
use crate::config::DockPos;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

pub struct Actor {
    pub key: String,
    pub name: String,
    pub exe: String,
    pub pic: Option<Arc<Pixmap>>,
}
#[derive(Default)]
pub struct Stage {
    pub list: Vec<Actor>,
}
/// How wide the side is.
pub const W: f32 = 176.;
const PIC: (f32, f32) = (134., 88.);
const STEP: f32 = 122.;
/// The others stand opposite the Dock.
pub fn right(cx: &Cx) -> bool {
    cx.cfg.dock_pos == DockPos::Left && !cx.th.fam.panel()
}
/// What a window looks like from the side: the edge towards the middle is further away.
pub fn tilt(p: &Pixmap, flip: bool) -> Pixmap {
    let (w, h) = (PIC.0 as u32 * 2, PIC.1 as u32 * 2);
    // all of it fits, whatever its shape
    let k = (w as f32 / p.width() as f32).min(h as f32 / p.height() as f32);
    let (pw, ph) = ((p.width() as f32 * k).max(8.), (p.height() as f32 * k).max(8.));
    let mut c = Canvas::new(pw.ceil() as u32, ph.ceil() as u32, 1.);
    c.image_rr(&Arc::new(shrink(p.clone(), 2 * w)), r(0., 0., pw, ph), 14., 1.);
    c.stroke(r(0.5, 0.5, pw - 1., ph - 1.), 14., 1.4, Col::WHITE.a(0.35));
    let s = c.px;
    let (sw, sh) = (s.width() as i32, s.height() as i32);
    let mut o = Pixmap::new(w, h).unwrap();
    let (sd, od) = (s.data(), o.data_mut());
    let far = 0.86;
    let wide = pw * 0.94;
    let at = |x: i32, y: i32| -> [f32; 4] {
        if x < 0 || y < 0 || x >= sw || y >= sh { return [0.; 4] }
        let i = ((y * sw + x) * 4) as usize;
        [sd[i] as f32, sd[i + 1] as f32, sd[i + 2] as f32, sd[i + 3] as f32]
    };
    for x in 0..w as i32 {
        let t = if flip { (w as f32 - 0.5 - x as f32) / wide } else { (x as f32 + 0.5) / wide };
        if t > 1.01 { continue }
        // things get smaller with distance, and so do steps along them
        let z = 1. / (1. + (1. / far - 1.) * t);
        let u = (t * z / far).min(1.05);
        let u = if flip { 1. - u } else { u };
        let hh = ph * z;
        for y in 0..h as i32 {
            let v = (y as f32 + 0.5 - (h as f32 - hh) / 2.) / hh;
            if !(-0.02..=1.02).contains(&v) { continue }
            let (fx, fy) = (u * sw as f32 - 0.5, v * sh as f32 - 0.5);
            let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
            let (a, b) = (fx - ix as f32, fy - iy as f32);
            let (p0, p1, p2, p3) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
            let i = ((y * w as i32 + x) * 4) as usize;
            for n in 0..4 {
                od[i + n] = ((p0[n] * (1. - a) + p1[n] * a) * (1. - b) + (p2[n] * (1. - a) + p3[n] * a) * b).round() as u8
            }
        }
    }
    o
}
/// Who leaves and who comes back when `active` is used: ids to put aside, and ids to bring back.
/// `aside` are the windows we put away ourselves; ones people minimized stay where they are.
pub fn change(stage: &mut Vec<String>, active: &str, wins: &[Win], aside: &[isize]) -> (Vec<isize>, Vec<isize>) {
    if active.is_empty() {
        return (vec![], vec![]);
    }
    if !stage.iter().any(|k| k == active) {
        *stage = vec![active.to_string()]
    }
    let on = |w: &Win| stage.contains(&w.key);
    (wins.iter().filter(|w| !w.min && !on(w)).map(|w| w.id).collect(), wins.iter().filter(|w| w.min && on(w) && aside.contains(&w.id)).map(|w| w.id).collect())
}
impl Stage {
    pub fn bounds(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        r(if right(cx) { w - W - 30. } else { 0. }, cx.th.bar_h, W + 30., h - cx.th.bar_h)
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let b = Self::bounds(ui.cx);
        let flip = right(ui.cx);
        let th = ui.cx.th.clone();
        let room = b.h - if ui.cx.cfg.dock_pos == DockPos::Bottom || th.fam.panel() { super::dock::Dock::reserve(ui.cx) } else { 0. };
        let n = self.list.len().min((room / STEP) as usize);
        let y0 = b.y + (room - n as f32 * STEP) / 2.;
        for (i, a) in self.list.iter().take(n).enumerate() {
            let x = if flip { b.right() - PIC.0 - 20. } else { b.x + 20. };
            let to = y0 + i as f32 * STEP + 8.;
            let y = ui.anim_from(hid(&a.key, 501), to, to, 16.);
            let inn = ui.anim_from(hid(&a.key, 502), 0., 1., 14.);
            let q = r(x + (1. - inn) * if flip { 60. } else { -60. }, y, PIC.0, PIC.1);
            let resp = ui.click(hid(&a.key, 500), q);
            let k = ui.anim(hid(&a.key, 503), if resp.held { -0.03 } else if resp.hover { 0.07 } else { 0. }, 18.);
            let q = R::center(q.cx(), q.cy(), q.w * (1. + k), q.h * (1. + k));
            match &a.pic {
                Some(p) => ui.c.image(p, q, inn),
                None => {
                    ui.c.rr(q.inset(4.), 9., if th.dark { rgb(0x2c2c30) } else { rgb(0xf2f2f5) }.a(0.95 * inn));
                    ui.c.stroke(q.inset(4.), 9., 0.7, th.text.a(0.2 * inn))
                }
            }
            let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
            let ic = R::center(if flip { q.right() - 14. } else { q.x + 14. }, q.bottom() - 4., 38., 38.);
            ui.cx.icons.app(ui.c, &a.key, &a.name, &a.exe, ic, inn, st, dk);
            if resp.hover {
                let f = F(12., MED);
                let s = fit(&a.name, f, 120., true);
                let w = measure(&s, f) + 16.;
                let t = r(q.cx() - w / 2., q.bottom() + 5., w, 20.);
                ui.c.rr(t, 10., Col::BLACK.a(0.55));
                ui.c.text(t, &s, f, Col::WHITE, Al::C);
            }
            if resp.clicked {
                ui.cx.send(Cmd::StageApp(a.key.clone(), ui.i.shift))
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_app_at_a_time() {
        let w = |id, k: &str, min| Win { id, key: k.into(), min, ..Default::default() };
        let mut s = vec![];
        let l = [w(1, "web", false), w(2, "code", false), w(3, "web", false), w(4, "mail", true)];
        assert_eq!(change(&mut s, "web", &l, &[]), (vec![2], vec![])); // mail was minimized by its owner
        assert_eq!(s, ["web"]);
        let l = [w(1, "web", false), w(2, "code", true), w(3, "web", false), w(4, "mail", true)];
        assert_eq!(change(&mut s, "web", &l, &[2]), (vec![], vec![]));
        assert_eq!(change(&mut s, "code", &l, &[2]), (vec![1, 3], vec![2]));
        // two together
        s.push("web".into());
        assert_eq!(change(&mut s, "web", &l, &[2]), (vec![], vec![2]));
        assert_eq!(s.len(), 2);
        assert_eq!(change(&mut s, "", &l, &[2]), (vec![], vec![]));
    }
    #[test]
    fn tilted_pictures_keep_their_place() {
        let mut p = Pixmap::new(600, 400).unwrap();
        p.data_mut().fill(255);
        let near = |t: &Pixmap, x: u32| (0..t.height()).filter(|y| t.pixel(x, *y).unwrap().alpha() > 128).count();
        let t = tilt(&p, false);
        assert!(near(&t, 30) > near(&t, 220));
        let t = tilt(&p, true);
        assert!(near(&t, 30) < near(&t, 220));
    }
}
