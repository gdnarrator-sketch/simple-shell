//! Places and sizes, as macOS hands them around.
#[repr(C)] #[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Two(pub f64, pub f64);
#[repr(C)] #[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub const fn r(x: f64, y: f64, w: f64, h: f64) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn has(self, p: Two) -> bool { p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h }
    pub fn inset(self, a: f64, b: f64) -> Rect { r(self.x + a, self.y + b, self.w - a * 2., self.h - b * 2.) }
    pub fn meet(self, o: Rect) -> Rect { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); r(x, y, ((self.x + self.w).min(o.x + o.w) - x).max(0.), ((self.y + self.h).min(o.y + o.h) - y).max(0.)) }
    pub fn join(self, o: Rect) -> Rect { if self.w <= 0. || self.h <= 0. { return o } if o.w <= 0. || o.h <= 0. { return self } let (x, y) = (self.x.min(o.x), self.y.min(o.y)); r(x, y, (self.x + self.w).max(o.x + o.w) - x, (self.y + self.h).max(o.y + o.h) - y) }
    pub fn empty(self) -> bool { self.w <= 0. || self.h <= 0. }
}
/// a b c d x y
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)] pub struct Turn(pub f64, pub f64, pub f64, pub f64, pub f64, pub f64);
pub const STILL: Turn = Turn(1., 0., 0., 1., 0., 0.);
impl Turn {
    /// First this, then the other.
    pub fn then(self, o: Turn) -> Turn { Turn(self.0 * o.0 + self.1 * o.2, self.0 * o.1 + self.1 * o.3, self.2 * o.0 + self.3 * o.2, self.2 * o.1 + self.3 * o.3, self.4 * o.0 + self.5 * o.2 + o.4, self.4 * o.1 + self.5 * o.3 + o.5) }
    pub fn at(self, p: Two) -> Two { Two(p.0 * self.0 + p.1 * self.2 + self.4, p.0 * self.1 + p.1 * self.3 + self.5) }
    pub fn back(self) -> Turn { let d = self.0 * self.3 - self.1 * self.2; if d == 0. { return self } Turn(self.3 / d, -self.1 / d, -self.2 / d, self.0 / d, (self.2 * self.5 - self.3 * self.4) / d, (self.1 * self.4 - self.0 * self.5) / d) }
    pub fn rect(self, q: Rect) -> Rect { let p = [self.at(Two(q.x, q.y)), self.at(Two(q.x + q.w, q.y)), self.at(Two(q.x, q.y + q.h)), self.at(Two(q.x + q.w, q.y + q.h))]; let f = |g: fn(f64, f64) -> f64, k: fn(&Two) -> f64| p.iter().map(k).reduce(g).unwrap(); let (x, y) = (f(f64::min, |p| p.0), f(f64::min, |p| p.1)); r(x, y, f(f64::max, |p| p.0) - x, f(f64::max, |p| p.1) - y) }
}
