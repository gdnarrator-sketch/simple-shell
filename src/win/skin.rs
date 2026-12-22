//! Redraws classic Windows menus in the current style.
//!
//! Nothing is injected into other programs. When a menu opens, its window is made invisible
//! but stays in charge of the mouse and keyboard; a click-through copy in our style is drawn
//! at exactly the same place and follows its highlight.
use crate::config::Fam;
use crate::gfx::*;
use crate::ui::*;
use windows::core::PWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Row {
    label: String,
    keys: String,
    q: R,
    sep: bool,
    check: bool,
    sub: bool,
    off: bool,
}
pub struct Skin {
    h: HWND,
    menu: HMENU,
    rows: Vec<Row>,
    pub q: R,
    ex: i32,
    t: f32,
    size: f32,
    pub gone: bool,
}
pub const PAD: f32 = 46.;
fn info(m: HMENU, i: u32) -> Option<(MENUITEMINFOW, String)> {
    let mut b = [0u16; 260];
    let mut mi = MENUITEMINFOW {
        cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_STRING | MIIM_SUBMENU | MIIM_STATE | MIIM_FTYPE,
        dwTypeData: PWSTR(b.as_mut_ptr()),
        cch: 259,
        ..Default::default()
    };
    unsafe { GetMenuItemInfoW(m, i, true, &mut mi).ok()? };
    let s = String::from_utf16_lossy(&b[..mi.cch.min(259) as usize]);
    Some((mi, s))
}
impl Skin {
    pub fn owns(&self, h: isize) -> bool {
        !self.gone && self.h.0 as isize == h
    }
    /// Takes over the menu window `h`, or leaves it alone if it can't be reproduced faithfully.
    pub fn take(h: isize, scale: f32, fam: Fam) -> Option<Skin> {
        unsafe {
            let h = HWND(h as *mut _);
            let mut m = 0usize;
            // MN_GETHMENU, with a short limit so a stuck app can't stall us
            SendMessageTimeoutW(h, 0x01E1, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 80, Some(&mut m));
            if m == 0 {
                return None;
            }
            let menu = HMENU(m as *mut _);
            let n = GetMenuItemCount(Some(menu));
            if !(1..=80).contains(&n) {
                return None;
            }
            let mut w = RECT::default();
            GetWindowRect(h, &mut w).ok()?;
            let d = |r_: RECT| r(r_.left as f32 / scale, r_.top as f32 / scale, (r_.right - r_.left) as f32 / scale, (r_.bottom - r_.top) as f32 / scale);
            let mut rows = vec![];
            for i in 0..n as u32 {
                let (mi, s) = info(menu, i)?;
                let mut q = RECT::default();
                GetMenuItemRect(None, menu, i, &mut q).ok()?;
                let sep = mi.fType.0 & MFT_SEPARATOR.0 != 0;
                // Owner-drawn items without text (icon pickers and the like) stay native
                if !sep && s.trim().is_empty() {
                    return None;
                }
                let (label, keys) = super::apps::tidy(&s);
                let keys = crate::views::menu::combo(&keys, fam);
                rows.push(Row { label, keys, q: d(q), sep, check: mi.fState.0 & MFS_CHECKED.0 != 0, sub: !mi.hSubMenu.is_invalid(), off: mi.fState.0 & 3 != 0 })
            }
            // A menu too long for the screen scrolls, which this copy can't follow
            if rows.last().map_or(true, |l| l.q.bottom() > w.bottom as f32 / scale + 4.) {
                return None;
            }
            let ex = GetWindowLongW(h, GWL_EXSTYLE);
            SetLastError(WIN32_ERROR(0));
            SetWindowLongW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as i32);
            if SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA).is_err() {
                SetWindowLongW(h, GWL_EXSTYLE, ex);
                return None;
            }
            // Our text can run wider than the original: shrink a little, then widen the panel
            let need = |z: f32| rows.iter().map(|l| measure(&l.label, F(z, REG)) + if l.keys.is_empty() { 0. } else { measure(&l.keys, F(z, REG)) + 18. } + if l.sub { 14. } else { 0. }).fold(0., f32::max) + 46.;
            let mut q = d(w);
            let size = [13., 12.5, 12., 11.5].into_iter().find(|z| need(*z) <= q.w).unwrap_or(11.5);
            q.w = q.w.max(need(size));
            Some(Skin { h, menu, rows, q, ex, t: 0., size, gone: false })
        }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        let alive = unsafe { IsWindowVisible(self.h).as_bool() };
        if !alive {
            self.gone = true;
            return;
        }
        ui.m.animating = true;
        self.t += ui.dt;
        if self.t < 0.8 {
            // Windows may fade menus in, which would bring the original back into view
            unsafe {
                let _ = SetLayeredWindowAttributes(self.h, COLORREF(0), 1, LWA_ALPHA);
            }
        }
        let th = ui.cx.th.clone();
        ui.panel(self.q, th.menu_r, Glass { tint: th.glass_menu.tint.a(1.15), ..th.glass_menu });
        let inset = if th.fam == Fam::Win10 { 0. } else { 5. };
        for (i, l) in self.rows.iter().enumerate() {
            let q = r(self.q.x + inset, l.q.y, self.q.w - 2. * inset, l.q.h);
            if l.sep {
                ui.c.rect(r(q.x + 9., q.cy(), q.w - 18., 0.9), th.text.a(0.15));
                continue;
            }
            let st = unsafe { GetMenuState(self.menu, i as u32, MF_BYPOSITION) };
            let hot = st != u32::MAX && st & MF_HILITE.0 != 0;
            let off = l.off;
            let mut ink = if off { th.text3 } else { th.text };
            if hot && !off {
                match th.fam {
                    Fam::Mac => {
                        ui.c.rr(q, th.item_r, th.accent);
                        ink = Col::WHITE
                    }
                    Fam::Plasma | Fam::Win7 => {
                        ui.c.rr(q, th.item_r, th.accent.a(0.26));
                        ui.c.stroke(q, th.item_r, 1., th.accent.a(0.8))
                    }
                    _ => ui.c.rr(q, th.item_r, th.text.a(0.11)),
                }
            }
            let f = F(self.size, REG);
            if l.check {
                ui.c.sym_w("check", q.x + 11., q.cy(), 12.5, ink, 3.)
            }
            let kw = if l.keys.is_empty() { 0. } else { measure(&l.keys, f) + 16. };
            ui.c.text(r(q.x + 23., q.y, q.w - 33. - kw, q.h), &l.label, f, ink, Al::L);
            ui.c.text(r(q.x, q.y, q.w - if l.sub { 24. } else { 11. }, q.h), &l.keys, f, if hot && th.fam == Fam::Mac { ink } else { th.text3.a(1.2) }, Al::Rt);
            if l.sub {
                ui.c.sym_w("chevron-right", q.right() - 11., q.cy(), 13., ink.a(0.75), 2.6)
            }
        }
    }
}
impl Drop for Skin {
    fn drop(&mut self) {
        // Windows reuses these windows, so hand it back the way it came
        unsafe {
            if IsWindow(Some(self.h)).as_bool() {
                let _ = SetLayeredWindowAttributes(self.h, COLORREF(0), 255, LWA_ALPHA);
                SetWindowLongW(self.h, GWL_EXSTYLE, self.ex);
            }
        }
    }
}
/// Development aid: `--test-menu` opens an ordinary Windows menu to try the skin on.
pub fn demo() {
    use windows::core::*;
    std::thread::spawn(|| unsafe {
        std::thread::sleep(std::time::Duration::from_secs(9));
        let w = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Menu test"), WS_POPUP | WS_VISIBLE, 300, 200, 10, 10, None, None, None, None).unwrap();
        let (m, s) = (CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
        for t in [w!("Name"), w!("Date modified"), w!("Size")] {
            let _ = AppendMenuW(s, MF_STRING, 7, t);
        }
        let _ = AppendMenuW(m, MF_STRING, 1, w!("&Open\tCtrl+O"));
        let _ = AppendMenuW(m, MF_STRING | MF_CHECKED, 2, w!("Show &grid"));
        let _ = AppendMenuW(m, MF_POPUP, s.0 as usize, w!("Sort by"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(m, MF_STRING | MF_GRAYED, 3, w!("Undo\tCtrl+Z"));
        let _ = AppendMenuW(m, MF_STRING, 4, w!("P&roperties\tAlt+Enter"));
        let _ = SetForegroundWindow(w);
        let c = TrackPopupMenu(m, TPM_RETURNCMD, 420, 260, None, w, None);
        let _ = std::fs::write(crate::config::dir().join("menu-test.txt"), c.0.to_string());
    });
}
