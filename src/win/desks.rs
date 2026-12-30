//! Several desktops: which windows are hidden, how one gets from one to the next, and how all come back.
use super::*;
use crate::spaces::{Turn, ALL};

fn list() -> std::path::PathBuf { crate::config::dir().join("away.txt") }
/// Shows whatever we have hidden. For when we go, and for when we were stopped in the middle.
pub fn bring_back() {
    let Ok(t) = std::fs::read_to_string(list()) else { return };
    for l in t.lines() {
        let Some((h, p)) = l.split_once(' ') else { continue };
        let (Ok(h), Ok(p)) = (h.parse::<isize>(), p.parse::<u32>()) else { continue };
        let mut pid = 0;
        // the same number may belong to another window by now
        unsafe { if IsWindow(Some(hw(h))).as_bool() && GetWindowThreadProcessId(hw(h), Some(&mut pid)) != 0 && pid == p { let _ = ShowWindowAsync(hw(h), SW_SHOWNA); } }
    }
    let _ = std::fs::remove_file(list());
}
impl Shell {
    pub(super) fn desking(&self) -> bool { self.cx.cfg.desks && !self.cx.cfg.stage && !self.setup && !self.cx.th.stock && !self.peek }
    /// After every change of the open windows.
    pub(super) fn desks_saw(&mut self) {
        if !self.desking() { if self.desks.many() { self.desks_end() } return }
        if self.cx.cfg.desk_names.len() > 1 && !self.desks.many() { self.desks = crate::spaces::Spaces::with(&self.cx.cfg.desk_names) }
        if !self.desks.many() { self.cx.sys.desks.clear(); return }
        self.desks.gone(|id| unsafe { IsWindow(Some(hw(id))).as_bool() });
        let rules = self.cx.cfg.desk_apps.clone();
        let to = self.desks.saw(&self.cx.sys.windows, |k| rules.get(k).copied());
        self.desks_tell();
        if let Some(n) = to { self.desk_go(n) }
    }
    fn desks_tell(&mut self) {
        let l = &self.desks;
        self.cx.sys.desk = l.at;
        let now: Vec<(String, Vec<Win>)> = if l.many() { l.list.iter().enumerate().map(|(i, s)| (crate::spaces::title(s, i), s.wins.clone())).collect() } else { vec![] };
        if now != self.cx.sys.desks { self.cx.sys.desks = now; self.dirty(|v| matches!(v, V::Dock(_) | V::Panel(_) | V::Mission(_))) }
    }
    pub(super) fn desks_keep(&mut self) {
        let mut t = String::new();
        for id in &self.desks.away { let mut p = 0; unsafe { GetWindowThreadProcessId(hw(*id), Some(&mut p)) }; t += &format!("{id} {p}\n") }
        if t.is_empty() { let _ = std::fs::remove_file(list()); } else { let _ = std::fs::write(list(), t); }
        if self.desks.names() != self.cx.cfg.desk_names { self.cx.cfg.desk_names = self.desks.names(); self.save_at = Some(Instant::now() + Duration::from_millis(600)) }
        self.desks_tell()
    }
    fn desks_do(&mut self, t: Turn) {
        // written down first: whatever happens now, they can be brought back
        self.desks_keep();
        // from the back to the front: hiding them has turned their order around
        for id in t.show.into_iter().rev() {
            self.desk_show(id, true);
            unsafe { let _ = SetWindowPos(hw(id), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
        }
        for id in t.hide { self.desk_show(id, false) }
        if let Some(id) = t.front { self.focus(id) }
    }
    fn desk_show(&mut self, id: isize, on: bool) {
        if let Some(n) = self.find(id) {
            let s = &mut self.panes[n].s;
            s.away = !on;
            if on { s.dirty = true } else { s.hide() }
            return
        }
        unsafe { let _ = ShowWindowAsync(hw(id), if on { SW_SHOWNA } else { SW_HIDE }); }
    }
    pub(super) fn desk_go(&mut self, n: usize) {
        if !self.desking() || n >= self.desks.list.len() || n == self.desks.at { return }
        let way = if n > self.desks.at { 1 } else { -1 };
        let rules = self.cx.cfg.desk_apps.clone();
        if !self.cx.cfg.calm() && !self.full { shift::slide(way, desk::work_area()) }
        if let Some(t) = self.desks.go(n, |k| rules.get(k) == Some(&ALL)) { self.desks_do(t) }
    }
    pub(super) fn desk_step(&mut self, by: i32) { if let Some(n) = self.desks.next(by) { self.desk_go(n) } }
    pub(super) fn desk_add(&mut self) {
        if !self.desking() { return }
        if !self.desks.many() { self.desks.saw(&self.cx.sys.windows.clone(), |_| None); }
        self.desks.add();
        self.desks_keep()
    }
    pub(super) fn desk_drop(&mut self, n: usize) { if self.desks.many() { let t = self.desks.drop(n); self.desks_do(t) } }
    pub(super) fn desk_send(&mut self, id: isize, n: usize) { if self.desks.many() { let t = self.desks.send(id, n); self.desks_do(Turn { front: None, ..t }) } }
    /// The desktop a window waits on, if that isn't this one.
    pub(super) fn desk_of(&self, id: isize) -> Option<usize> { if !self.desks.away.contains(&id) { return None } self.desks.elsewhere().iter().find(|w| w.0.id == id).map(|w| w.1) }
    pub(super) fn desks_end(&mut self) {
        for id in std::mem::take(&mut self.desks.away) { self.desk_show(id, true) }
        self.desks = Default::default();
        self.cx.sys.desks.clear();
        self.cx.sys.desk = 0;
        let _ = std::fs::remove_file(list());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// On real Windows: a window we have hidden is back after we were stopped, and a strange number does no harm.
    #[test]
    fn hidden_windows_come_back() {
        unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), w!("away"), WS_POPUP, 0, 0, 90, 60, None, None, None, None).unwrap();
            let _ = ShowWindow(h, SW_SHOWNA);
            let _ = ShowWindow(h, SW_HIDE);
            let _ = std::fs::create_dir_all(crate::config::dir());
            std::fs::write(list(), format!("{} {}\n77 1\nnonsense\n", h.0 as isize, std::process::id())).unwrap();
            bring_back();
            let mut m = MSG::default();
            for _ in 0..20 { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } std::thread::sleep(Duration::from_millis(10)) }
            assert!(IsWindowVisible(h).as_bool() && !list().exists());
            let _ = DestroyWindow(h);
        }
    }
}
