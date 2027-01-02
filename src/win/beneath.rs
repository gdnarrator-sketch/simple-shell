//! Follows what lies under glass, the Dock's and that of an open panel: other apps' windows and our own. Works on a
//! thread of its own, which sleeps as long as nothing there changes, and keeps up with it when it does.
use super::eye::{Eye, Light};
use super::{apps, Tx, Upd};
use crate::beneath::*;
use crate::gfx::{Backdrop, Pixmap};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Where to look: the area in pixels, the Dock's own window, the wallpaper, and how far glass blurs.
#[derive(Clone)]
pub struct Want {
    pub area: [i32; 4],
    pub dock: isize,
    pub wall: Arc<Backdrop>,
    pub blur: f32,
    pub thrifty: bool,
    /// Milliseconds from one picture of the screen to the next
    pub beat: f32,
}
impl PartialEq for Want {
    fn eq(&self, o: &Want) -> bool {
        (self.area, self.dock, self.wall.id, self.blur, self.thrifty) == (o.area, o.dock, o.wall.id, o.blur, o.thrifty)
    }
}
#[derive(Default)]
struct Desk {
    /// The Dock's, and that of a panel
    want: [Option<Want>; 2],
    /// Something moved since the last look
    stir: bool,
}
static DESK: Mutex<Desk> = Mutex::new(Desk { want: [None, None], stir: false });
static NEWS: Condvar = Condvar::new();
static BORN: std::sync::Once = std::sync::Once::new();
/// The part under the Dock of our own see-through windows. Windows can't copy those, but we have them.
static SHEETS: Mutex<Option<HashMap<(usize, isize), ([i32; 4], Vec<u8>)>>> = Mutex::new(None);

pub fn want(slot: usize, w: Option<Want>, tx: &Tx) {
    let mut d = DESK.lock().unwrap();
    if d.want[slot] == w { return }
    let any = w.is_some();
    d.want[slot] = w;
    d.stir = true;
    drop(d);
    NEWS.notify_all();
    if any {
        let tx = tx.clone();
        BORN.call_once(|| { std::thread::Builder::new().name("beneath".into()).spawn(move || run(tx)).ok(); })
    }
}
/// A window moved, came or went.
pub fn stir() {
    let mut d = DESK.lock().unwrap();
    if d.want.iter().any(|w| w.is_some()) && !d.stir {
        d.stir = true;
        drop(d);
        NEWS.notify_all()
    }
}
/// One of our own windows was shown or moved: keeps the part of it that lies there.
/// # Safety
/// `bits` holds `w` by `h` pixels.
pub unsafe fn sheet(id: isize, x: i32, y: i32, w: i32, h: i32, bits: *const u8, alpha: f32) {
    let l: [Option<[i32; 4]>; 2] = { let d = DESK.lock().unwrap(); std::array::from_fn(|n| d.want[n].as_ref().filter(|q| q.dock != id).map(|w| w.area)) };
    let mut any = false;
    for (slot, a) in l.into_iter().enumerate().filter_map(|(n, a)| a.map(|a| (n, a))) {
        let q = [x.max(a[0]), y.max(a[1]), (x + w).min(a[2]), (y + h).min(a[3])];
        let mut s = SHEETS.lock().unwrap();
        let all = s.get_or_insert_default();
        if q[0] >= q[2] || q[1] >= q[3] || bits.is_null() || alpha < 0.05 {
            any |= all.remove(&(slot, id)).is_some();
            continue
        }
        let n = (q[2] - q[0]) as usize * 4;
        let mut v = Vec::with_capacity(n * (q[3] - q[1]) as usize);
        for j in q[1]..q[3] {
            let o = ((j - y) as usize * w as usize + (q[0] - x) as usize) * 4;
            v.extend_from_slice(unsafe { std::slice::from_raw_parts(bits.add(o), n) })
        }
        if alpha < 0.995 { v.iter_mut().for_each(|b| *b = (*b as f32 * alpha) as u8) }
        all.insert((slot, id), (q, v));
        any = true
    }
    if any { stir() }
}
pub fn gone(id: isize) {
    if SHEETS.lock().unwrap().as_mut().is_some_and(|s| { let n = s.len(); s.retain(|k, _| k.1 != id); s.len() != n }) { stir() }
}
/// The windows below the Dock that reach into `a`, the front one first, with their rectangles.
fn there(dock: isize, a: [i32; 4]) -> Vec<(isize, RECT)> {
    struct Look { dock: isize, a: [i32; 4], below: bool, out: Vec<(isize, RECT)> }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let s = unsafe { &mut *(l.0 as *mut Look) };
        if h.0 as isize == s.dock {
            s.below = true;
            return TRUE
        }
        unsafe {
            if !s.below || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { return TRUE }
            let q = apps::frame(h);
            if q.left >= s.a[2] || q.right <= s.a[0] || q.top >= s.a[3] || q.bottom <= s.a[1] || q.right - q.left < 8 || q.bottom - q.top < 8 { return TRUE }
            let mut c = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4);
            if c != 0 || IsHungAppWindow(h).as_bool() { return TRUE }
            // the desktop itself is the wallpaper we have
            if matches!(apps::class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "SimpleShell.live") { return TRUE }
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            let mut own = 0;
            GetWindowThreadProcessId(h, Some(&mut own));
            // overlays that let clicks through are mostly empty glass
            if ex & WS_EX_TRANSPARENT.0 != 0 && ex & WS_EX_LAYERED.0 != 0 && own != std::process::id() { return TRUE }
            s.out.push((h.0 as isize, q));
            // nothing shows through a window that covers it all
            BOOL::from(!(q.left <= s.a[0] && q.top <= s.a[1] && q.right >= s.a[2] && q.bottom >= s.a[3] && ex & WS_EX_LAYERED.0 == 0))
        }
    }
    let mut l = Look { dock, a, below: false, out: vec![] };
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut l as *mut _ as isize)); }
    l.out.truncate(12);
    l.out
}
/// A bitmap that stays, so that every look doesn't ask for new memory.
#[derive(Default)]
struct Slate { dc: HDC, bmp: HBITMAP, bits: *mut u8, w: i32, h: i32 }
impl Slate {
    /// At least this large. `mem` for one whose pixels we read ourselves.
    fn fit(&mut self, w: i32, h: i32, mem: bool) -> bool {
        if w <= self.w && h <= self.h { return true }
        self.free();
        unsafe {
            let s = GetDC(None);
            self.dc = CreateCompatibleDC(Some(s));
            if mem {
                let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let mut b = std::ptr::null_mut();
                self.bmp = CreateDIBSection(Some(self.dc), &bi, DIB_RGB_COLORS, &mut b, None, 0).unwrap_or_default();
                self.bits = b as *mut u8
            } else {
                self.bmp = CreateCompatibleBitmap(s, w, h)
            }
            ReleaseDC(None, s);
            if self.bmp.is_invalid() { self.free(); return false }
            SelectObject(self.dc, self.bmp.into());
        }
        (self.w, self.h) = (w, h);
        true
    }
    fn free(&mut self) {
        unsafe {
            if !self.dc.is_invalid() { let _ = DeleteDC(self.dc); }
            if !self.bmp.is_invalid() { let _ = DeleteObject(self.bmp.into()); }
        }
        *self = Slate::default()
    }
}
/// Another app's window, as far as it lies in `a`, laid over `o`.
fn copy(h: HWND, q: RECT, a: [i32; 4], big: &mut Slate, part: &mut Slate, o: &mut Pixmap) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() { return false }
        let c = [q.left.max(a[0]), q.top.max(a[1]), q.right.min(a[2]), q.bottom.min(a[3])];
        let (w, hh) = (c[2] - c[0], c[3] - c[1]);
        if w <= 0 || hh <= 0 || !big.fit(r.right - r.left, r.bottom - r.top, false) || !part.fit(w, hh, true) { return false }
        if !PrintWindow(h, big.dc, PRINT_WINDOW_FLAGS(2)).as_bool() { return false }
        if BitBlt(part.dc, 0, 0, w, hh, Some(big.dc), c[0] - r.left, c[1] - r.top, SRCCOPY).is_err() { return false }
        // some apps hand out nothing but emptiness: better no window there than a black one
        if (1..8).all(|j| (1..8).all(|i| GetPixel(big.dc, (r.right - r.left) * i / 8, (r.bottom - r.top) * j / 8).0 == 0)) { return false }
        let _ = GdiFlush();
        for j in 0..hh {
            let l = std::slice::from_raw_parts(part.bits.add((j * part.w * 4) as usize), w as usize * 4);
            lay(o, l, w as usize, c[0] - a[0], c[1] - a[1] + j, true, true)
        }
        true
    }
}
/// Whether the mouse or the keyboard was used in the last moments.
fn touched(ms: u32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: 8, dwTime: 0 };
    unsafe { GetLastInputInfo(&mut i).as_bool() && windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) < ms }
}
/// What is known about one of the two places.
#[derive(Default)]
struct Spot {
    last: Vec<(isize, RECT)>,
    mark: u64,
    had: bool,
    /// Looks in a row that showed nothing new
    same: u32,
    /// The wallpaper there: which one, where, and it
    ground: Option<(u64, [i32; 4], Pixmap)>,
    /// How often a window of ours was asked for its picture
    asked: HashMap<isize, u32>,
}
fn run(tx: Tx) {
    super::shellio::com();
    let (mut big, mut part) = (Slate::default(), Slate::default());
    let mut spots: [Spot; 2] = Default::default();
    let mut nap = Duration::ZERO;
    // tried once: a PC without it gets pictures the old way
    let mut light: Option<Option<Light>> = None;
    let mut eyes: HashMap<isize, Option<Eye>> = HashMap::new();
    let mut before = Instant::now();
    loop {
        let want = {
            let mut d = DESK.lock().unwrap();
            loop {
                if d.want.iter().all(|w| w.is_none()) {
                    for (n, s) in spots.iter_mut().enumerate() { if std::mem::take(&mut s.had) { tx.send(Upd::Beneath(n, None)) } *s = Spot::default() }
                    big.free();
                    part.free();
                    eyes.clear();
                    d = NEWS.wait(d).unwrap();
                    continue
                }
                if d.stir || nap.is_zero() { break }
                let (g, t) = NEWS.wait_timeout(d, nap).unwrap();
                d = g;
                if t.timed_out() { break }
            }
            d.stir = false;
            d.want.clone()
        };
        let t0 = Instant::now();
        let mut rests = vec![];
        let mut busy = false;
        for (slot, w) in want.iter().enumerate() {
            let s = &mut spots[slot];
            let Some(w) = w else { if s.had { tx.send(Upd::Beneath(slot, None)) } *s = Spot::default(); if let Some(l) = SHEETS.lock().unwrap().as_mut() { l.retain(|k, _| k.0 != slot) } continue };
            let a = w.area;
            let l = there(w.dock, a);
            if l.is_empty() && slot == 0 {
                if s.had { s.had = false; s.mark = 0; tx.send(Upd::Beneath(slot, None)) }
                s.last.clear();
                rests.push(if w.thrifty { 1500 } else { 600 });
                continue
            }
            let moving = l != s.last;
            s.last = l.clone();
            if s.ground.as_ref().is_none_or(|g| g.0 != w.wall.id || g.1 != a) {
                s.ground = ground(&w.wall, a[0], a[1], (a[2] - a[0]) as u32, (a[3] - a[1]) as u32).map(|p| (w.wall.id, a, p))
            }
            let Some(mut o) = s.ground.as_ref().map(|g| g.2.clone()) else { rests.push(1000); continue };
            let (mut own, mut live, mut wait, mut hole) = (0, true, false, false);
            for (id, q) in l.iter().rev() {
                let h = HWND(*id as *mut _);
                unsafe { GetWindowThreadProcessId(h, Some(&mut own)); }
                let layered = unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 } & WS_EX_LAYERED.0 != 0;
                if own == std::process::id() && layered {
                    match SHEETS.lock().unwrap().as_ref().and_then(|s| s.get(&(slot, *id))) {
                        Some((r, v)) => lay(&mut o, v, (r[2] - r[0]) as usize, r[0] - a[0], r[1] - a[1], true, false),
                        None => {
                            // a panel waits for it, so that nothing vanishes under the glass for a moment
                            let n = s.asked.entry(*id).or_default();
                            *n += 1;
                            wait |= slot == 1 && *n < 4;
                            tx.send(Upd::Sheet(*id))
                        }
                    }
                    continue
                }
                let l = light.get_or_insert_with(|| Light::new().map_err(|e| if super::trace_on() { eprintln!("  no live pictures: {e}") }).ok());
                let seen = l.as_mut().is_some_and(|l| {
                    let room = eyes.len() < 10;
                    eyes.entry(*id).or_insert_with(|| if room { Eye::new(l, h).map_err(|e| if super::trace_on() { eprintln!("  not live: {e}") }).ok() } else { None }).as_mut().is_some_and(|e| e.lay(l, *q, a, &mut o))
                });
                if !seen {
                    let coming = eyes.get(id).is_some_and(|e| e.is_some());
                    live &= coming;
                    // a panel has a photograph of the screen from the moment it opened. Until every window is seen live
                    // that one stays: the old way gives black for apps that draw with the graphics card
                    if slot == 1 { hole = true; continue }
                    // the first picture of a window takes a moment. The Dock keeps what it has that long
                    let n = s.asked.entry(*id).or_default();
                    if coming && *n < 20 { *n += 1; wait = true; continue }
                    copy(h, *q, a, &mut big, &mut part, &mut o);
                }
            }
            if wait { rests.push(15); continue }
            if hole { rests.push(if live { 40 } else { 2000 }); continue }
            let p = print(&o);
            if p != s.mark || !s.had {
                (s.mark, s.had, s.same) = (p, true, 0);
                tx.send(Upd::Beneath(slot, Some(Backdrop::new(&Arc::new(o), a[0] as f32, a[1] as f32, w.blur))))
            } else { s.same += 1 }
            let cost = t0.elapsed().as_secs_f32() * 1000.;
            if super::trace_on() { eprintln!("  beneath {slot} {} windows {cost:.1} ms{}", l.len(), if live { " live" } else { "" }) }
            busy |= moving;
            // live pictures say themselves when there is something new. Otherwise, when nothing changes there and nobody
            // touches the PC, it looks less and less often
            rests.push(if live { 900 } else { rest(cost, moving, w.thrifty) * if moving || s.same < 4 || touched(2500) { 1 } else if s.same < 12 { 2 } else { 5 } })
        }
        eyes.retain(|_, e| e.as_ref().is_none_or(|e| e.used.elapsed().as_secs() < 3));
        if eyes.len() > 60 { eyes.retain(|_, e| e.is_some()) }
        // never more often than the screen shows pictures, on a battery every other one
        let w = want.iter().flatten().next();
        let beat = Duration::from_secs_f32(w.map_or(16., |w| w.beat * if w.thrifty { 2. } else { 1. }) / 1000.);
        let gone = before.elapsed();
        if gone < beat { std::thread::sleep(beat - gone) }
        before = Instant::now();
        nap = Duration::from_millis(rests.into_iter().min().unwrap_or(600));
        if busy { nap = nap.min(Duration::from_millis(1)) }
    }
}
