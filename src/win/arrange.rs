//! Where windows go: hot corners, zones, sets of windows, and Stage Manager.
use super::*;
use crate::zones::{self, Set};

type Box4 = (i32, i32, i32, i32);
/// Everything this file remembers between two rounds.
#[derive(Default)]
pub struct Places {
    corner: crate::corners::Watch,
    /// The window that is being dragged
    drag: Option<isize>,
    /// A window of another app that we carry by the title bar we gave it
    far: Option<Far>,
    /// Windows that go somewhere in a moment: when, which, where, and whether to fill the screen
    settle: Vec<(Instant, isize, Box4, bool)>,
    /// Seats of a set whose app is still starting, until when, and the windows that were open before
    late: Vec<(zones::Seat, Instant)>,
    used: Vec<isize>,
    /// Where the arrow keys have put windows
    snapped: HashMap<isize, (Tile, Box4)>,
    /// Stage Manager: the apps in the middle, the windows we put aside, and what they looked like
    stage: Vec<String>,
    aside: Vec<isize>,
    pics: HashMap<isize, Arc<Pixmap>>,
    /// Apps at the side, the latest first
    order: Vec<String>,
    /// Until the windows have caught up with a click at the side
    calm: Option<Instant>,
}
struct Far {
    id: isize,
    /// From its corner to the pointer
    off: (i32, i32),
    from: (i32, i32),
    /// The pointer has really moved
    on: bool,
}
fn four(r: RECT) -> Box4 {
    (r.left, r.top, r.right, r.bottom)
}
fn near(a: Box4, b: Box4) -> bool {
    (a.0 - b.0).abs() < 12 && (a.1 - b.1).abs() < 12 && (a.2 - b.2).abs() < 12 && (a.3 - b.3).abs() < 12
}
pub(super) fn held() -> bool {
    unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { 2 } else { VK_LBUTTON.0 as i32 }) as u16 & 0x8000 != 0 }
}
/// Whether a grip on this window's frame moves it rather than changing its size.
fn moves(h: isize) -> bool {
    let c = cursor();
    let mut hit = 0usize;
    unsafe {
        SendMessageTimeoutW(hw(h), WM_NCHITTEST, WPARAM(0), LPARAM(((c.1 as u16 as isize) << 16) | c.0 as u16 as isize), SMTO_ABORTIFHUNG, 120, Some(&mut hit));
    }
    !(10..=17).contains(&hit)
}
impl Shell {
    fn gap(&self) -> i32 {
        (if self.cx.th.liquid { 6. } else { 0. } * self.cx.scale) as i32
    }
    /// Puts a window somewhere: left, top, width, height of what can be seen of it.
    pub(super) fn put(&mut self, id: isize, q: Box4) {
        match self.find(id) {
            Some(n) => {
                let m = (M * self.cx.scale) as i32;
                let fixed = !self.panes[n].v.sizes();
                let s = &mut self.panes[n].s;
                let (w, h) = if fixed { s.size() } else { (q.2 + 2 * m, q.3 + 2 * m) };
                s.place(q.0 - m, q.1 - m, w, h);
                s.dirty = true
            }
            None => unsafe {
                let h = hw(id);
                if IsZoomed(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                // allow for the invisible resize border Windows keeps around frames
                let (f, mut o) = (apps::frame(h), RECT::default());
                let _ = GetWindowRect(h, &mut o);
                let (l, tp, rt, b) = (f.left - o.left, f.top - o.top, o.right - f.right, o.bottom - f.bottom);
                let _ = SetWindowPos(h, None, q.0 - l, q.1 - tp, q.2 + l + rt, q.3 + tp + b, SWP_NOZORDER | SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE);
            },
        }
    }
    /// What a round of the main loop does here. Returns how long the shell may sleep, if less than usual.
    pub(super) fn places(&mut self) -> Option<u32> {
        let now = Instant::now();
        let mut nap = None;
        // ---- windows that were promised a place
        if !self.places.settle.is_empty() {
            nap = Some(30);
            let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.places.settle).into_iter().partition(|s| s.0 <= now);
            self.places.settle = rest;
            for (_, id, q, full) in due {
                match (full, self.find(id).is_some()) {
                    (false, _) => self.put(id, q),
                    (_, true) => self.tile(id, Tile::Fill),
                    _ => unsafe {
                        let _ = ShowWindowAsync(hw(id), SW_MAXIMIZE);
                    },
                }
            }
        }
        self.places.late.retain(|l| l.1 > now);
        if self.places.far.is_some() {
            self.carry();
            nap = Some(7)
        }
        // ---- a window on the move
        if let Some(id) = self.places.drag {
            self.dragged(id);
            nap = Some(7)
        }
        // ---- hot corners
        if self.cx.cfg.corners.iter().any(|c| !c.is_empty()) && !self.setup && !self.full && self.places.drag.is_none() {
            let p = cursor();
            let c = crate::corners::corner(p, self.px);
            let free = !self.full && !held() && self.grip.is_none() && !self.panes.iter().any(|p| matches!(p.v, V::Boot(_) | V::Setup(_) | V::Shot(_)));
            if let Some(i) = self.places.corner.step(c, free, now) {
                let a = self.cx.cfg.corners[i].clone();
                if a == "desktop" {
                    self.hot(Hot::Combo(Combo::Desktop))
                } else if let Some(c) = crate::corners::cmd(&a, self.cx.cfg.stage) {
                    self.exec(c, 0)
                }
            }
            nap = nap.or(Some(if c.is_some() { 40 } else if idle() < Duration::from_secs(3) { 120 } else { 400 }))
        }
        nap
    }

    // ---------------------------------------------------------------- zones

    pub(super) fn drag_begin(&mut self, id: isize) {
        if self.cx.cfg.snap_zones && !self.full && !self.setup && !self.cx.th.stock && (self.find(id).is_some() || moves(id)) {
            self.places.drag = Some(id)
        }
    }
    /// Somebody has taken hold of the title bar we put on another app's window. Windows' own way of moving things
    /// only starts when the app itself was clicked, so the window is carried from here.
    pub(super) fn far_begin(&mut self, id: isize) {
        let (c, f) = (cursor(), apps::frame(hw(id)));
        self.places.far = Some(Far { id, off: (c.0 - f.left, c.1 - f.top), from: c, on: false });
    }
    fn carry(&mut self) {
        let c = cursor();
        let Some(f) = &mut self.places.far else { return };
        let id = f.id;
        if !held() || unsafe { !IsWindow(Some(hw(id))).as_bool() } {
            let on = f.on;
            self.places.far = None;
            let sizes = unsafe { GetWindowLongW(hw(id), GWL_STYLE) } as u32 & WS_THICKFRAME.0 != 0;
            if let Some(t) = self.edge(c).filter(|_| on && sizes) {
                match t {
                    Tile::Fill => unsafe {
                        let _ = ShowWindowAsync(hw(id), SW_MAXIMIZE);
                    },
                    t => self.tile(id, t),
                }
            }
            return;
        }
        if !f.on {
            if (c.0 - f.from.0).abs() + (c.1 - f.from.1).abs() < 4 {
                return;
            }
            f.on = true;
            if unsafe { IsZoomed(hw(id)).as_bool() } {
                // it gets its own size back, and stays under the pointer
                let was = apps::frame(hw(id));
                let part = f.off.0 as f32 / (was.right - was.left).max(1) as f32;
                unsafe {
                    let _ = ShowWindow(hw(id), SW_RESTORE);
                }
                let now = apps::frame(hw(id));
                f.off.0 = (part * (now.right - now.left) as f32) as i32;
            }
            self.update(Upd::Grabbed(id));
            if self.cx.cfg.snap_zones && !self.full {
                self.places.drag = Some(id)
            }
        }
        let Some(f) = &self.places.far else { return };
        // the frame can be thinner than the window
        let (fr, mut o) = (apps::frame(hw(id)), RECT::default());
        unsafe {
            let _ = GetWindowRect(hw(id), &mut o);
        }
        let top = desk::work_area().top;
        let to = (c.0 - f.off.0, (c.1 - f.off.1).max(top));
        if (fr.left, fr.top) != to {
            unsafe {
                let _ = SetWindowPos(hw(id), None, to.0 - (fr.left - o.left), to.1 - (fr.top - o.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }
    fn zones_at(&self) -> (Vec<Box4>, Option<usize>) {
        let a = four(desk::work_area());
        let l = zones::layout(self.cx.cfg.snap_layout);
        // a little air between them reads better, even where windows sit side by side
        let q = l.iter().map(|z| zones::place(*z, a, self.gap().max((4. * self.cx.scale) as i32))).collect();
        (q, zones::hit(l, a, cursor()))
    }
    fn zones_on(&self) -> bool {
        self.panes.iter().any(|p| matches!(p.v, V::Zones(_)) && !p.dying)
    }
    fn dragged(&mut self, id: isize) {
        let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000 != 0 };
        let on = self.zones_on();
        if held() {
            if shift && !on {
                let s = self.cx.scale;
                let v = views::zones::Zones { list: self.zones_at().0.iter().map(|q| r(q.0 as f32 / s, q.1 as f32 / s, q.2 as f32 / s, q.3 as f32 / s)).collect(), hot: None };
                self.panel(V::Zones(v));
            } else if !shift && on {
                self.zones_off()
            }
            let hot = self.zones_at().1;
            for p in &mut self.panes {
                if let V::Zones(z) = &mut p.v {
                    if z.hot != hot {
                        z.hot = hot;
                        p.s.dirty = true
                    }
                }
            }
            return;
        }
        self.places.drag = None;
        if on {
            self.zones_off();
            if let Some(i) = self.zones_at().1 {
                let q = zones::place(zones::layout(self.cx.cfg.snap_layout)[i], four(desk::work_area()), self.gap());
                // the app first has to notice that it was let go of
                self.places.settle.push((Instant::now() + Duration::from_millis(if self.find(id).is_some() { 0 } else { 70 }), id, q, false))
            }
        }
    }
    fn zones_off(&mut self) {
        for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Zones(_))) {
            p.dying = true
        }
    }
    /// Where one of our windows goes when it is dropped at an edge of the screen.
    pub(super) fn edge(&self, c: (i32, i32)) -> Option<Tile> {
        if self.zones_on() {
            return None;
        }
        let (w, h) = self.px;
        let (hi, lo) = (c.1 < h / 5, c.1 > h * 4 / 5);
        match (c.0 <= 2, c.0 >= w - 3, c.1 <= 2) {
            (true, ..) => Some(if hi { Tile::Tl } else if lo { Tile::Bl } else { Tile::Left }),
            (_, true, _) => Some(if hi { Tile::Tr } else if lo { Tile::Br } else { Tile::Right }),
            (_, _, true) => Some(Tile::Fill),
            _ => None,
        }
    }
    /// The arrow keys with the Windows key.
    pub(super) fn arrow(&mut self, id: isize, k: u8) {
        let now = match self.find(id) {
            Some(n) => {
                let (s, m) = (&self.panes[n].s, (M * self.cx.scale) as i32);
                (s.x + m, s.y + m, s.x + s.size().0 - m, s.y + s.size().1 - m)
            }
            None => four(apps::frame(hw(id))),
        };
        let was = self.places.snapped.get(&id).filter(|s| near(s.1, now)).map(|s| s.0);
        let Some(t) = zones::arrow(was, k) else {
            self.places.snapped.remove(&id);
            return self.minimize(id, true);
        };
        self.tile(id, t);
        if self.places.snapped.len() > 60 {
            self.places.snapped.clear()
        }
        let q = self.tile_box(id, t);
        self.places.snapped.insert(id, (t, (q.0, q.1, q.0 + q.2, q.1 + q.3)));
    }

    // ---------------------------------------------------------------- sets of windows

    pub(super) fn group_save(&mut self, name: String) {
        let zoomed = |id: isize| unsafe { IsZoomed(hw(id)).as_bool() };
        let mut s = Set::take(&name, &self.cx.sys.windows, four(desk::work_area()), zoomed);
        if s.seats.is_empty() {
            return self.popup(Popup::Alert("No windows are open".into(), "Open the apps you want to bring back together, put them where you like them, and save again.".into(), "OK".into(), Box::new(Cmd::Dismiss)));
        }
        if s.name.is_empty() {
            s.name = s.title()
        }
        let l = &mut self.cx.cfg.sets;
        l.retain(|x| x.name != s.name);
        l.insert(0, s);
        l.truncate(12)
    }
    pub(super) fn group_open(&mut self, i: usize) {
        let Some(s) = self.cx.cfg.sets.get(i).cloned() else { return };
        self.dismiss();
        let (here, gone) = s.plan(&self.cx.sys.windows);
        let now = Instant::now();
        self.places.used = self.cx.sys.windows.iter().map(|w| w.id).collect();
        // from the back to the front, so that they lie on each other as they did
        for (id, n) in here.iter().rev() {
            unsafe {
                if IsIconic(hw(*id)).as_bool() {
                    self.minis.remove(id);
                    let _ = ShowWindowAsync(hw(*id), SW_RESTORE);
                }
                let _ = SetWindowPos(hw(*id), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
            self.places.aside.retain(|a| a != id);
            let q = self.seat(&s.seats[*n]);
            self.places.settle.push((now + Duration::from_millis(60), *id, q, s.seats[*n].full))
        }
        if let Some((id, _)) = here.first() {
            self.focus(*id)
        }
        for n in gone {
            let t = s.seats[n].clone();
            self.places.late.push((t.clone(), now + Duration::from_secs(25)));
            self.exec(if t.path.is_empty() { Cmd::Launch(t.key, String::new()) } else { Cmd::Launch(t.key.clone(), self.cx.sys.apps.iter().find(|a| a.key == t.key).map_or(t.path, |a| a.path.clone())) }, 0)
        }
    }
    /// A packed desktop: each document opens and its window takes the seat it had; apps without one just start.
    pub(super) fn set_out(&mut self, seats: Vec<zones::Seat>, docs: Vec<(usize, String)>) {
        let now = Instant::now();
        self.places.used = self.cx.sys.windows.iter().map(|w| w.id).collect();
        // the one that lay in front comes last
        for (n, s) in seats.iter().enumerate().rev() {
            let l: Vec<String> = docs.iter().filter(|d| d.0 == n).map(|d| d.1.clone()).collect();
            let app = self.cx.sys.apps.iter().find(|a| a.key == s.key).cloned();
            let own = matches!(s.key.as_str(), "finder" | "settings");
            if l.is_empty() && app.is_none() && !own { continue }
            self.places.late.push((s.clone(), now + Duration::from_secs(40)));
            for p in &l { self.exec(if std::path::Path::new(p).is_dir() { Cmd::Finder(p.clone()) } else { Cmd::Open(p.clone()) }, 0) }
            if l.is_empty() {
                match app { Some(a) => self.exec(Cmd::Launch(a.key, a.path), 0), None => self.exec(if s.key == "finder" { Cmd::Finder(String::new()) } else { Cmd::Settings(String::new()) }, 0) }
            }
        }
    }
    fn seat(&self, s: &zones::Seat) -> Box4 {
        let a = desk::work_area();
        let (w, h) = ((a.right - a.left) as f32, (a.bottom - a.top) as f32);
        (a.left + (s.q[0] * w).round() as i32, a.top + (s.q[1] * h).round() as i32, (s.q[2] * w).round().max(120.) as i32, (s.q[3] * h).round().max(80.) as i32)
    }
    /// The windows have changed: seats that were waiting for one are taken, and the stage is set.
    pub(super) fn windows_changed(&mut self) {
        if !self.places.late.is_empty() {
            let fresh: Vec<(isize, String)> = self.cx.sys.windows.iter().filter(|w| !w.min && !self.places.used.contains(&w.id)).map(|w| (w.id, w.key.clone())).collect();
            for (id, key) in fresh {
                if let Some(i) = self.places.late.iter().position(|l| l.0.key == key) {
                    let s = self.places.late.remove(i).0;
                    let q = self.seat(&s);
                    // many apps go to where they were last a moment after they appear
                    for ms in [120, 900] {
                        self.places.settle.push((Instant::now() + Duration::from_millis(ms), id, q, s.full))
                    }
                }
                self.places.used.push(id)
            }
        }
        self.stage_step()
    }

    // ---------------------------------------------------------------- Stage Manager

    pub(super) fn staging(&self) -> bool {
        self.cx.cfg.stage && !self.setup && !self.cx.th.stock && !self.peek
    }
    fn stage_step(&mut self) {
        let ids: Vec<isize> = self.cx.sys.windows.iter().map(|w| w.id).collect();
        self.places.aside.retain(|i| ids.contains(i));
        self.places.pics.retain(|k, _| ids.contains(k));
        if !self.staging() || self.full {
            return;
        }
        let act = self.cx.sys.active;
        let key = self.cx.sys.windows.iter().find(|w| w.id == act).map(|w| w.key.clone()).unwrap_or_default();
        if self.places.calm.is_some_and(|t| t > Instant::now()) && !self.places.stage.contains(&key) {
            return;
        }
        let before = self.places.stage.clone();
        let (go, come) = views::stage::change(&mut self.places.stage, &key, &self.cx.sys.windows, &self.places.aside);
        for id in go {
            self.put_aside(id)
        }
        let back: Vec<isize> = self.cx.sys.windows.iter().filter(|w| !w.min && self.places.stage.contains(&w.key)).map(|w| w.id).collect();
        self.places.aside.retain(|a| !back.contains(a));
        for id in come {
            self.places.aside.retain(|a| *a != id);
            unsafe {
                let _ = ShowWindowAsync(hw(id), SW_SHOWNOACTIVATE);
            }
        }
        for k in before.into_iter().filter(|k| !self.places.stage.contains(k)) {
            self.places.order.retain(|o| *o != k);
            self.places.order.insert(0, k)
        }
        self.stage_list()
    }
    fn put_aside(&mut self, id: isize) {
        // it may be on its way already
        if self.places.aside.contains(&id) || unsafe { IsIconic(hw(id)).as_bool() } {
            return;
        }
        let flip = views::stage::right(&self.cx);
        let shot = match self.find(id) {
            Some(n) => {
                let m = (M * self.cx.scale) as i32;
                let p = self.panes[n].s.picture();
                shot::cut(&p, m, m, p.width() as i32 - 2 * m, p.height() as i32 - 2 * m)
            }
            None => surface::capture(hw(id)).and_then(|(p, q)| {
                let f = apps::frame(hw(id));
                shot::cut(&p, f.left - q.left, f.top - q.top, f.right - f.left, f.bottom - f.top)
            }),
        };
        if let Some(p) = shot.filter(|p| p.width() > 170 && p.height() > 40) {
            self.places.pics.insert(id, Arc::new(views::stage::tilt(&p, flip)));
        }
        self.places.aside.push(id);
        self.minimize(id, false)
    }
    /// Who stands at the side now.
    fn stage_list(&mut self) {
        let mut keys: Vec<String> = vec![];
        for w in self.cx.sys.windows.iter().filter(|w| self.places.aside.contains(&w.id) && !self.places.stage.contains(&w.key)) {
            if !keys.contains(&w.key) {
                keys.push(w.key.clone())
            }
        }
        let at = |k: &String| self.places.order.iter().position(|o| o == k).unwrap_or(usize::MAX);
        keys.sort_by_key(at);
        let list: Vec<views::stage::Actor> = keys.into_iter().filter_map(|k| {
            let w = self.cx.sys.windows.iter().find(|w| w.key == k && self.places.aside.contains(&w.id))?;
            Some(views::stage::Actor { key: k, name: w.app.clone(), exe: w.exe.clone(), pic: self.places.pics.get(&w.id).cloned() })
        }).collect();
        match self.panes.iter_mut().find(|p| matches!(p.v, V::Stage(_)) && !p.dying) {
            Some(p) => {
                if let V::Stage(s) = &mut p.v {
                    s.list = list
                }
                p.s.dirty = true
            }
            None => drop(self.panel(V::Stage(views::stage::Stage { list }))),
        }
    }
    /// Somebody at the side was asked to the middle; `join` keeps the others there.
    pub(super) fn stage_app(&mut self, k: String, join: bool) {
        if join {
            if !self.places.stage.contains(&k) {
                self.places.stage.push(k.clone())
            }
        } else {
            for o in std::mem::replace(&mut self.places.stage, vec![k.clone()]).into_iter().filter(|o| *o != k) {
                self.places.order.retain(|x| *x != o);
                self.places.order.insert(0, o)
            }
        }
        self.places.calm = Some(Instant::now() + Duration::from_millis(500));
        let mine: Vec<isize> = self.cx.sys.windows.iter().filter(|w| w.key == k && self.places.aside.contains(&w.id)).map(|w| w.id).collect();
        let others: Vec<isize> = self.cx.sys.windows.iter().filter(|w| !w.min && !self.places.stage.contains(&w.key)).map(|w| w.id).collect();
        self.places.aside.retain(|a| !mine.contains(a));
        for id in mine.iter().rev() {
            unsafe {
                let _ = ShowWindowAsync(hw(*id), if Some(id) == mine.first() { SW_RESTORE } else { SW_SHOWNOACTIVATE });
            }
        }
        for id in others {
            self.put_aside(id)
        }
        if let Some(id) = mine.first() {
            self.focus(*id)
        }
        self.stage_list()
    }
    /// Everybody comes back when Stage Manager is switched off, and when the shell goes.
    pub(super) fn stage_end(&mut self) {
        for id in std::mem::take(&mut self.places.aside) {
            unsafe {
                let _ = ShowWindowAsync(hw(id), SW_SHOWNOACTIVATE);
            }
        }
        self.places.stage.clear();
        self.places.pics.clear();
        for p in self.panes.iter_mut().filter(|p| matches!(p.v, V::Stage(_))) {
            p.dying = true
        }
        if self.cx.sys.active != 0 {
            self.focus(self.cx.sys.active)
        }
    }
}
