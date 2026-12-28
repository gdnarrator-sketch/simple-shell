//! Zones a window can be dropped into, and sets of windows that come back the way they were.
use crate::sys::{Tile, Win};
use serde::{Deserialize, Serialize};

pub type Q = [f32; 4];
/// Parts of the screen as left, top, width, height.
pub const LAYOUTS: &[(&str, &[Q])] = &[
    ("Two halves", &[[0., 0., 0.5, 1.], [0.5, 0., 0.5, 1.]]),
    ("Large and small", &[[0., 0., 2. / 3., 1.], [2. / 3., 0., 1. / 3., 1.]]),
    ("Three columns", &[[0., 0., 1. / 3., 1.], [1. / 3., 0., 1. / 3., 1.], [2. / 3., 0., 1. / 3., 1.]]),
    ("Middle first", &[[0., 0., 0.25, 1.], [0.25, 0., 0.5, 1.], [0.75, 0., 0.25, 1.]]),
    ("Four quarters", &[[0., 0., 0.5, 0.5], [0.5, 0., 0.5, 0.5], [0., 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]),
    ("One and two", &[[0., 0., 0.6, 1.], [0.6, 0., 0.4, 0.5], [0.6, 0.5, 0.4, 0.5]]),
    ("Six", &[[0., 0., 1. / 3., 0.5], [1. / 3., 0., 1. / 3., 0.5], [2. / 3., 0., 1. / 3., 0.5], [0., 0.5, 1. / 3., 0.5], [1. / 3., 0.5, 1. / 3., 0.5], [2. / 3., 0.5, 1. / 3., 0.5]]),
];
pub fn layout(i: u8) -> &'static [Q] {
    LAYOUTS[(i as usize).min(LAYOUTS.len() - 1)].1
}
/// A zone in pixels: left, top, width, height. `gap` is left between zones and around them.
pub fn place(z: Q, a: (i32, i32, i32, i32), gap: i32) -> (i32, i32, i32, i32) {
    let (w, h) = ((a.2 - a.0) as f32, (a.3 - a.1) as f32);
    let (x0, y0) = (a.0 as f32 + z[0] * w, a.1 as f32 + z[1] * h);
    let (x1, y1) = (x0 + z[2] * w, y0 + z[3] * h);
    // a whole gap at the screen's edge, half of one on either side of a border
    let g = |v: f32, edge: bool| if edge { gap as f32 } else { v };
    let half = gap as f32 / 2.;
    let l = x0 + g(half, z[0] < 0.001);
    let t = y0 + g(half, z[1] < 0.001);
    let r = x1 - g(half, z[0] + z[2] > 0.999);
    let b = y1 - g(half, z[1] + z[3] > 0.999);
    (l.round() as i32, t.round() as i32, (r - l).round() as i32, (b - t).round() as i32)
}
/// The zone under the pointer.
pub fn hit(l: &[Q], a: (i32, i32, i32, i32), p: (i32, i32)) -> Option<usize> {
    let (x, y) = ((p.0 - a.0) as f32 / (a.2 - a.0).max(1) as f32, (p.1 - a.1) as f32 / (a.3 - a.1).max(1) as f32);
    let (x, y) = (x.clamp(0., 0.9999), y.clamp(0., 0.9999));
    l.iter().position(|z| x >= z[0] && x < z[0] + z[2] + 0.0001 && y >= z[1] && y < z[1] + z[3] + 0.0001)
}
/// Where an arrow key (0 left, 1 up, 2 right, 3 down) takes a window from where the last one has put it. None: away.
pub fn arrow(was: Option<Tile>, k: u8) -> Option<Tile> {
    use Tile::*;
    Some(match (was, k) {
        (Some(Left), 1) | (Some(Tr), 0) => Tl,
        (Some(Right), 1) | (Some(Tl), 2) => Tr,
        (Some(Left), 3) | (Some(Br), 0) => Bl,
        (Some(Right), 3) | (Some(Bl), 2) => Br,
        (Some(Tl), 3) | (Some(Bl), 1) => Left,
        (Some(Tr), 3) | (Some(Br), 1) => Right,
        (Some(Fill), 3) => Center,
        (_, 0) => Left,
        (_, 2) => Right,
        (_, 1) => Fill,
        _ => return None,
    })
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Seat {
    pub key: String,
    pub name: String,
    pub path: String,
    /// Its place, as parts of the free area
    pub q: Q,
    pub full: bool,
}
/// Windows as they were at some moment.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub name: String,
    pub seats: Vec<Seat>,
}
impl Set {
    /// Named after what is in it.
    pub fn title(&self) -> String {
        let mut l: Vec<&str> = vec![];
        for s in &self.seats {
            if !l.contains(&s.name.as_str()) { l.push(&s.name) }
        }
        match l[..] {
            [] => "Windows".into(),
            [a] => a.into(),
            [a, b] => format!("{a} and {b}"),
            [a, b, _] => format!("{a}, {b} and {}", l[2]),
            _ => format!("{}, {} and {} more", l[0], l[1], l.len() - 2),
        }
    }
    pub fn take(name: &str, wins: &[Win], a: (i32, i32, i32, i32), full: impl Fn(isize) -> bool) -> Set {
        let (w, h) = ((a.2 - a.0).max(1) as f32, (a.3 - a.1).max(1) as f32);
        let seats = wins.iter().filter(|x| !x.min && x.rect.2 > x.rect.0).take(16).map(|x| {
            let r = x.rect;
            let q = [(r.0 - a.0) as f32 / w, (r.1 - a.1) as f32 / h, (r.2 - r.0) as f32 / w, (r.3 - r.1) as f32 / h];
            Seat { key: x.key.clone(), name: x.app.clone(), path: x.exe.clone(), q, full: full(x.id) }
        }).collect();
        Set { name: name.into(), seats }
    }
    /// Which open window takes which seat, and which seats need their app started. Front windows are asked first.
    pub fn plan(&self, wins: &[Win]) -> (Vec<(isize, usize)>, Vec<usize>) {
        let mut used: Vec<isize> = vec![];
        let (mut here, mut gone) = (vec![], vec![]);
        for (i, s) in self.seats.iter().enumerate() {
            match wins.iter().find(|w| w.key == s.key && !used.contains(&w.id)) {
                Some(w) => {
                    used.push(w.id);
                    here.push((w.id, i))
                }
                None => gone.push(i),
            }
        }
        (here, gone)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zones_fill_the_screen_and_never_overlap() {
        let a = (0, 32, 1921, 1003);
        for (n, l) in LAYOUTS {
            let sum: f32 = l.iter().map(|z| z[2] * z[3]).sum();
            assert!((sum - 1.).abs() < 0.001, "{n}");
            let r: Vec<_> = l.iter().map(|z| place(*z, a, 8)).collect();
            for (i, p) in r.iter().enumerate() {
                assert!(p.0 >= a.0 && p.1 >= a.1 && p.0 + p.2 <= a.2 && p.1 + p.3 <= a.3, "{n} {p:?}");
                for q in &r[i + 1..] {
                    assert!(p.0 + p.2 <= q.0 || q.0 + q.2 <= p.0 || p.1 + p.3 <= q.1 || q.1 + q.3 <= p.1, "{n} {p:?} {q:?}")
                }
            }
            for y in (32..1003).step_by(37) {
                for x in (0..1921).step_by(41) {
                    assert!(hit(l, a, (x, y)).is_some())
                }
            }
        }
        assert_eq!(hit(layout(4), a, (1900, 40)), Some(1));
        assert_eq!(hit(layout(0), a, (5000, 40)), Some(1));
    }
    #[test]
    fn arrows_walk_through_halves_and_quarters() {
        use Tile::*;
        let go = |keys: &[u8]| keys.iter().fold(None, |t, k| arrow(t, *k));
        assert_eq!([go(&[0]), go(&[0, 1]), go(&[0, 1, 2]), go(&[0, 1, 2, 3, 3]), go(&[0, 1, 3]), go(&[1]), go(&[1, 3]), go(&[3])].map(|t| t.map(|t| format!("{t:?}"))), [Some(Left), Some(Tl), Some(Tr), Some(Br), Some(Left), Some(Fill), Some(Center), None].map(|t: Option<Tile>| t.map(|t| format!("{t:?}"))));
    }
    #[test]
    fn sets_find_their_windows_again() {
        let w = |id, key: &str, rect| Win { id, key: key.into(), app: key.into(), rect, ..Default::default() };
        let l = [w(1, "web", (0, 0, 960, 1000)), w(2, "code", (960, 0, 1920, 1000)), w(3, "web", (100, 100, 500, 500)), Win { min: true, ..w(4, "mail", (0, 0, 9, 9)) }];
        let s = Set::take("Work", &l, (0, 0, 1920, 1000), |i| i == 2);
        assert_eq!(s.seats.len(), 3);
        assert_eq!((s.seats[1].q, s.seats[1].full), ([0.5, 0., 0.5, 1.], true));
        assert_eq!(s.title(), "web and code");
        let (here, gone) = s.plan(&[w(9, "web", (0, 0, 1, 1)), w(8, "chat", (0, 0, 1, 1))]);
        assert_eq!((here, gone), (vec![(9, 0)], vec![1, 2]));
    }
}
