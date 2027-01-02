//! What games ask for: OpenGL, sound, the screen's ways, gamepads, keyboard layouts.
use crate::appkit::{self, v, wn};
use crate::base::*;
use crate::c::{self, S, T, string};
use crate::geo::{Rect, Two};
use crate::objc::*;
use crate::{m, msg, run, screen, sync, table};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock, atomic::{AtomicBool, AtomicUsize, Ordering::*}};

// ---- OpenGL: the Mac's functions are the graphics driver's own, only called another way
/// Each name with what it takes: `i` whole numbers and places, `f` and `d` broken ones.
fn names() -> &'static HashMap<&'static str, &'static str> {
    static N: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    N.get_or_init(|| include_str!("gl.txt").lines().filter_map(|l| l.split_once(' ')).flat_map(|(s, n)| n.split(' ').map(move |n| (n, if s == "-" { "" } else { s }))).collect())
}
struct Gl { name: &'static str, to: AtomicUsize }
extern "sysv64" fn fetch(g: &Gl) -> usize {
    let p = sys::address(&format!("gl{}", g.name));
    if p == 0 { screen::say(&format!("The graphics driver doesn't have gl{}.", g.name)); std::process::exit(127) }
    g.to.store(p, Relaxed); p
}
/// A bridge from the Mac's way of calling to Windows' for a function that takes these things.
fn bridge(sig: &str, g: &'static Gl) -> Vec<u8> {
    let n = sig.len(); let room = (32 + 8 * n.saturating_sub(4) + 112 + 15) & !15;
    let mut o: Vec<u8> = vec![0x55, 0x48, 0x89, 0xe5, 0x48, 0x81, 0xec]; o.extend((room as u32).to_le_bytes());
    let (mut ni, mut nf, mut ns) = (0u8, 0u8, 0u8);
    // where each thing is put down: below the frame for what came in registers, above it for the rest
    let mut from = vec![];
    for k in sig.bytes() {
        if k == b'i' && ni < 6 {
            let at = -8 * (ni as i8 + 1);
            let (rex, reg) = [(0x48, 7), (0x48, 6), (0x48, 2), (0x48, 1), (0x4c, 0), (0x4c, 1)][ni as usize];
            o.extend([rex, 0x89, 0x45 | reg << 3, at as u8]); from.push(at as i32); ni += 1
        } else if k != b'i' && nf < 8 {
            let at = -48 - 8 * (nf as i8 + 1);
            o.extend([0xf2, 0x0f, 0x11, 0x45 | nf << 3, at as u8]); from.push(at as i32); nf += 1
        } else { from.push(16 + 8 * ns as i32); ns += 1 }
    }
    // the function's own place, looked up the first time
    o.extend([0x48, 0xbf]); o.extend((g as *const Gl as u64).to_le_bytes());
    o.extend([0x48, 0xb8]); o.extend((g.to.as_ptr() as u64).to_le_bytes());
    o.extend([0x48, 0x8b, 0x00, 0x48, 0x85, 0xc0, 0x75, 0x0c]);
    o.extend([0x48, 0xb8]); o.extend((fetch as *const () as u64).to_le_bytes()); o.extend([0xff, 0xd0]);
    o.extend([0x49, 0x89, 0xc2]); // mov r10, rax
    for (i, at) in from.iter().enumerate().skip(4) {
        o.extend([0x48, 0x8b, 0x85]); o.extend(at.to_le_bytes());
        o.extend([0x48, 0x89, 0x84, 0x24]); o.extend((32 + 8 * (i as i32 - 4)).to_le_bytes())
    }
    for (i, (at, k)) in from.iter().zip(sig.bytes()).enumerate().take(4) {
        if k == b'i' { let (rex, reg) = [(0x48, 1), (0x48, 2), (0x4c, 0), (0x4c, 1)][i]; o.extend([rex, 0x8b, 0x85 | reg << 3]) } else { o.extend([0xf2, 0x0f, 0x10, 0x85 | (i as u8) << 3]) }
        o.extend(at.to_le_bytes())
    }
    o.extend([0x41, 0xff, 0xd2, 0xc9, 0xc3]); o
}
/// An OpenGL function by its name, `_glClear` for one.
pub fn gl(n: &str) -> Option<usize> {
    let n = n.strip_prefix("_gl")?;
    let (n, sig) = names().get_key_value(n)?;
    if matches!(*n, "Flush" | "Finish") { return Some(flush as *const () as usize) }
    static ALL: Mutex<Option<(HashMap<&'static str, usize>, usize, usize)>> = Mutex::new(None);
    let mut a = ALL.lock().unwrap(); let (m, at, left) = a.get_or_insert_with(|| (HashMap::new(), 0, 0));
    if let Some(p) = m.get(n) { return Some(*p) }
    // a driver that is there already can say at once that it lacks something
    let to = if current() != 0 { let p = sys::address(&format!("gl{n}")); if p == 0 { return None } p } else { 0 };
    let code = bridge(sig, Box::leak(Box::new(Gl { name: n, to: AtomicUsize::new(to) })));
    if *left < code.len() + 16 { *at = crate::mem::take(0, 1 << 18, crate::mem::May { read: true, write: true, run: true })?; *left = 1 << 18 }
    let p = *at; unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), p as *mut u8, code.len()) }
    let n16 = (code.len() + 15) & !15; *at += n16; *left -= n16;
    let p = if std::env::var("FERRY_GL").is_ok_and(|f| f.contains("all")) { crate::traced(&format!("_gl{n}"), p) } else { p };
    m.insert(n, p); Some(p)
}
/// A context without a second picture shows what it has whenever it is told to go on; here there is always a second one.
extern "sysv64" fn flush() { let c = current(); if c == 0 { return } let p = sys::address("glFlush"); if p != 0 { let f: extern "system" fn() = unsafe { std::mem::transmute(p) }; f() } if !cn(c).f.double { sys::swap(cn(c).h) } }
pub fn has_gl(n: &str) -> bool { n.strip_prefix("_gl").is_some_and(|n| names().contains_key(n)) }

#[derive(Default, Clone)] pub struct Format { color: u32, alpha: u32, depth: u32, stencil: u32, many: u32, double: bool, core: bool, /** Metal needs the newest the driver has */ high: bool, list: Vec<(u32, u32)> }
#[derive(Default)] struct Context { h: usize, view: Id, f: Format, at: (i32, i32, i32, i32), every: i32 }
static CONTEXTS: Mutex<Vec<Id>> = Mutex::new(vec![]);
thread_local! { static NOW: std::cell::Cell<Id> = const { std::cell::Cell::new(0) }; }
pub fn current() -> Id { NOW.with(|n| n.get()) }
fn cn<'a>(o: Id) -> &'a mut Context { let _ = 0; own(o) }
fn read_format(a: *const u32) -> Format {
    let mut f = Format { color: 24, ..Default::default() }; let mut i = 0;
    unsafe { loop {
        let k = *a.add(i); if k == 0 { break } i += 1;
        let takes = matches!(k, 7 | 8 | 11 | 12 | 13 | 14 | 55 | 56 | 70 | 84 | 99 | 128);
        let val = if takes { i += 1; *a.add(i - 1) } else { 1 };
        match k { 5 => f.double = true, 8 => f.color = val, 11 => f.alpha = val, 12 => f.depth = val, 13 => f.stencil = val, 56 => f.many = val, 99 => f.core = val >= 0x3200, _ => () }
        f.list.push((k, val)); if i > 200 { break }
    } } f
}
/// Puts a context's picture where its view is.
fn place(o: Id, force: bool) {
    let x = cn(o); if x.h == 0 { return }
    if std::env::var_os("FERRY_EVENTS").is_some() { eprintln!("place {:x} view {} win {:x} {:?}", x.h, if x.view != 0 { name_of(x.view) } else { String::new() }, if x.view != 0 { v(x.view).win } else { 0 }, x.at) }
    if x.view == 0 || v(x.view).win == 0 || wn(v(x.view).win).h == 0 { if x.at.2 != 0 || force { sys::put(x.h, 0, (0, 0, 0, 0)); x.at = (0, 0, 0, 0) } return }
    let w = wn(v(x.view).win); let k = screen::scale(w.h);
    let t = appkit::to_win(x.view).rect(appkit::bounds(x.view)); let top = if w.content != 0 { v(w.content).f.h } else { w.f.h };
    let at = ((t.x * k).round() as i32, ((top - t.y - t.h) * k).round() as i32, ((t.w * k).round() as i32).max(1), ((t.h * k).round() as i32).max(1));
    if at != x.at || force { x.at = at; sys::put(x.h, w.h, at) }
}
/// The newest kind of context there is, for Metal. None where the driver is too old.
static NEWEST: AtomicUsize = AtomicUsize::new(0);
pub(crate) fn newest_of() -> usize { NEWEST.load(Relaxed) }
pub(crate) fn newest() -> usize { let mut h = 0; let hp = &mut h as *mut usize as usize; run::on_main(Box::new(move || unsafe { *(hp as *mut usize) = sys::make(&Format { color: 24, alpha: 8, double: true, core: true, high: true, ..Default::default() }, 0) })); NEWEST.store(h, Relaxed); h }
/// A place on a view for pictures that the context `of` draws.
pub(crate) fn window_on(view: Id, of: usize) -> Id { let mut h = 0; let hp = &mut h as *mut usize as usize; run::on_main(Box::new(move || unsafe { *(hp as *mut usize) = sys::twin(of) })); if h == 0 { return 0 } let c = new("NSOpenGLContext"); cn(c).h = h; cn(c).view = view; CONTEXTS.lock().unwrap().push(c); run::on_main(Box::new(move || place(c, true))); c }
pub(crate) fn window_of(c: Id) -> usize { cn(c).h }
pub(crate) fn place_one(c: Id, view: Id) { cn(c).view = view; if sync::on_main() { place(c, false) } }
pub fn place_all() { for o in CONTEXTS.lock().unwrap().clone() { place(o, false) } }
fn make_current(o: Id) { NOW.with(|n| n.set(o)); sys::current(if o == 0 { 0 } else { cn(o).h }) }
fn set_view(o: Id, view: Id) {
    let x = cn(o); x.view = view;
    // the app counts in points here, so the window has to as well
    if view != 0 && !msg![bool; view, "wantsBestResolutionOpenGLSurface"] { screen::flat() }
    place(o, true)
}
extern "sysv64" fn cgl_now() -> Id { current() }
extern "sysv64" fn cgl_set(o: Id) -> i32 { make_current(o); 0 }
extern "sysv64" fn cgl_flush(o: Id) -> i32 { if o != 0 { sys::swap(cn(o).h) } 0 }
extern "sysv64" fn cgl_ok(_: usize, _: usize, _: usize) -> i32 { 0 }
extern "sysv64" fn cgl_param(o: Id, k: u32, p: *const i32) -> i32 { if o != 0 && k == 222 { cn(o).every = unsafe { *p }; sys::every(cn(o).every) } 0 }
extern "sysv64" fn cgl_get(o: Id, k: u32, p: *mut i32) -> i32 { unsafe { *p = if o != 0 && k == 222 { cn(o).every } else { 1 } } 0 }
extern "sysv64" fn cgl_format(a: *const u32, o: *mut Id, n: *mut i32) -> i32 { unsafe { *o = put("NSOpenGLPixelFormat", read_format(a)); if !n.is_null() { *n = 1 } } 0 }
extern "sysv64" fn cgl_make(f: Id, s: Id, o: *mut Id) -> i32 { let c = new("NSOpenGLContext"); let c = msg![Id; c, "initWithFormat:shareContext:", f => Id, s => Id]; unsafe { *o = c } if c == 0 { 10_009 } else { 0 } }
extern "sysv64" fn cgl_drop(o: Id) -> i32 { release(o); 0 }

// ---- a beat with the screen's picture
#[derive(Default)] struct Link { f: usize, info: usize, block: Id, on: Arc<AtomicBool> }
#[repr(C)] #[derive(Default)] struct Stamp { version: u32, scale: i32, time: i64, host: u64, rate: f64, period: i64, smpte: [u32; 6], flags: u64, rest: u64 }
#[repr(C)] struct Time(i64, i32, i32);
fn hertz() -> f64 { sys::hertz().clamp(24., 1000.) }
extern "sysv64" fn cv_make(o: *mut Id) -> i32 { unsafe { *o = new("__CVDisplayLink") } 0 }
extern "sysv64" fn cv_make_for(_: u32, o: *mut Id) -> i32 { cv_make(o) }
extern "sysv64" fn cv_back(l: Id, f: usize, info: usize) -> i32 { let x = own::<Link>(l); x.f = f; x.info = info; 0 }
extern "sysv64" fn cv_block(l: Id, b: Id) -> i32 { own::<Link>(l).block = msg![Id; b, "copy"]; 0 }
extern "sysv64" fn cv_start(l: Id) -> i32 {
    let x = own::<Link>(l); if x.on.load(Relaxed) { return -6671 }
    let on = Arc::new(AtomicBool::new(true)); x.on = on.clone(); let (f, info, b) = (x.f, x.info, x.block); retain(l);
    sync::start(1 << 20, Box::new(move || {
        let step = 1e9 / hertz(); let mut next = crate::os::ticks() as f64 + step; let mut n = 0i64;
        while on.load(Relaxed) {
            let now = crate::os::ticks() as f64; if next > now { sys::nap((next - now) as u64) } else { next = now } next += step; n += 1;
            let s = |t: f64| Stamp { scale: 1_000_000, time: (n as f64 * step / 1000.) as i64, host: t as u64, rate: 1., period: (step / 1000.) as i64, flags: 0x107, ..Default::default() };
            let (a, b2, mut fl) = (s(now), s(next), 0u64); let p = pool_push();
            if f != 0 { let f: extern "sysv64" fn(Id, *const Stamp, *const Stamp, u64, *mut u64, usize) -> i32 = unsafe { std::mem::transmute(f) }; f(l, &a, &b2, 0, &mut fl, info); }
            else if b != 0 { let f: extern "sysv64" fn(Id, Id, *const Stamp, *const Stamp, u64, *mut u64) -> i32 = unsafe { std::mem::transmute(*((b + 16) as *const usize)) }; f(b, l, &a, &b2, 0, &mut fl); }
            pool_pop(p)
        }
        release(l)
    }), false); 0
}
extern "sysv64" fn cv_stop(l: Id) -> i32 { own::<Link>(l).on.store(false, Relaxed); 0 }
extern "sysv64" fn cv_on(l: Id) -> bool { if l == 0 { return false } own::<Link>(l).on.load(Relaxed) }
extern "sysv64" fn cv_period(_: Id) -> Time { Time((1e6 / hertz()) as i64, 1_000_000, 1) }
extern "sysv64" fn cv_real(_: Id) -> f64 { 1. / hertz() }
extern "sysv64" fn cv_zero(_: usize, _: usize, _: usize) -> i32 { 0 }
extern "sysv64" fn cv_drop(l: Id) { if l != 0 { release(l) } }

// ---- the screen's ways
extern "sysv64" fn modes(_: u32, _: Id) -> Id { retain(list(vec![autorelease(new("__CGDisplayMode"))])) }
extern "sysv64" fn mode(_: u32) -> Id { new("__CGDisplayMode") }
extern "sysv64" fn mode_w(_: Id) -> usize { screen::size().0 as usize }
extern "sysv64" fn mode_h(_: Id) -> usize { screen::size().1 as usize }
extern "sysv64" fn mode_pw(_: Id) -> usize { (screen::size().0 * screen::whole()) as usize }
extern "sysv64" fn mode_ph(_: Id) -> usize { (screen::size().1 * screen::whole()) as usize }
extern "sysv64" fn mode_hz(_: Id) -> f64 { hertz().round() }
extern "sysv64" fn mode_flags(_: Id) -> u32 { 7 }
extern "sysv64" fn mode_pix(_: Id) -> Id { held("--------RRRRRRRRGGGGGGGGBBBBBBBB") }
extern "sysv64" fn yes() -> usize { 1 }
extern "sysv64" fn zero(_: usize, _: usize, _: usize, _: usize) -> usize { 0 }
extern "sysv64" fn minus() -> i32 { -1 }
extern "sysv64" fn drop_(o: Id) { if o != 0 { release(o) } }
extern "sysv64" fn hold(o: Id) -> Id { if o != 0 { retain(o) } else { 0 } }
extern "sysv64" fn paper(_: u32) -> Two { let s = screen::size(); Two(s.0 * 0.2646, s.1 * 0.2646) }
extern "sysv64" fn table(_: u32, n: u32, r: *mut f32, g: *mut f32, b: *mut f32, k: *mut u32) -> i32 { let n = n.min(256); unsafe { for i in 0..n { for p in [r, g, b] { if !p.is_null() { *p.add(i as usize) = i as f32 / (n.max(2) - 1) as f32 } } } if !k.is_null() { *k = n } } 0 }
extern "sysv64" fn shield() -> i32 { 2_147_483_628 }
extern "sysv64" fn move_to(_: u32, x: f64, y: f64) -> i32 { screen::put_mouse(x, y); 0 }

// ---- sound
/// How numbers stand for sound.
#[repr(C)] #[derive(Clone, Copy, Default, Debug)] struct Kind { rate: f64, id: u32, flags: u32, packet: u32, frames: u32, frame: u32, ch: u32, bits: u32, rest: u32 }
const LPCM: u32 = u32::from_be_bytes(*b"lpcm");
impl Kind {
    fn usual() -> Kind { Kind { rate: 48000., id: LPCM, flags: 9, packet: 8, frames: 1, frame: 8, ch: 2, bits: 32, rest: 0 } }
    fn apart(&self) -> bool { self.flags & 32 != 0 }
    /// One number out of memory, between -1 and 1.
    unsafe fn one(&self, p: *const u8) -> f32 { unsafe { match (self.flags & 1 != 0, self.bits) { (true, 64) => *(p as *const f64) as f32, (true, _) => *(p as *const f32), (_, 8) => if self.flags & 4 != 0 { *(p as *const i8) as f32 / 128. } else { (*p as f32 - 128.) / 128. }, (_, 32) => *(p as *const i32) as f32 / 2147483648., (_, 24) => (i32::from_le_bytes([0, *p, *p.add(1), *p.add(2)])) as f32 / 2147483648., _ => if self.flags & 2 != 0 { i16::from_be(*(p as *const i16)) as f32 / 32768. } else { *(p as *const i16) as f32 / 32768. } } } }
}
/// From two to any number of loudspeakers: one goes to both, more than two keep the first two and mix the middle in.
fn to_two(v: &[f32]) -> (f32, f32) { match v.len() { 0 => (0., 0.), 1 => (v[0], v[0]), 2 => (v[0], v[1]), _ => (v[0] * 0.75 + v[2] * 0.5, v[1] * 0.75 + v[2] * 0.5) } }
#[repr(C)] struct Buf { ch: u32, size: u32, at: *mut u8 }
#[derive(Default)] struct Unit { k: Option<Kind>, f: usize, info: usize, on: Arc<AtomicBool>, loud: Option<f32> }
fn is_input(p: *const u32) -> bool { let _ = p; false }
extern "sysv64" fn au_find(after: usize, d: *const u32) -> usize { if after != 0 || d.is_null() || unsafe { *d } != u32::from_be_bytes(*b"auou") { 0 } else { 0xa0d10 } }
extern "sysv64" fn au_new(_: usize, o: *mut usize) -> i32 { unsafe { *o = Box::into_raw(Box::new(Unit { k: Some(Kind::usual()), ..Default::default() })) as usize } 0 }
extern "sysv64" fn au_drop(u: *mut Unit) -> i32 { au_stop(u); 0 }
extern "sysv64" fn au_set(u: *mut Unit, k: u32, scope: u32, el: u32, p: *const u8, n: u32) -> i32 {
    if u.is_null() { return -50 } let u = unsafe { &mut *u };
    match k { 8 if n >= 40 && (scope, el) != (2, 0) => { let f = unsafe { *(p as *const Kind) }; if f.id != LPCM || f.ch == 0 { return -10868 } u.k = Some(f) } 23 => unsafe { u.f = *(p as *const usize); u.info = *(p as *const usize).add(1) }, 2003 if el == 1 && unsafe { *(p as *const u32) } != 0 => return -10879, _ => () } 0
}
extern "sysv64" fn au_get(u: *mut Unit, k: u32, _scope: u32, _el: u32, p: *mut u8, n: *mut u32) -> i32 {
    let u = unsafe { &*u };
    unsafe { match k { 8 if *n >= 40 => { *(p as *mut Kind) = u.k.unwrap_or(Kind::usual()); *n = 40 } 14 => { *(p as *mut u32) = 512; *n = 4 } 2000 => { *(p as *mut u32) = 2; *n = 4 } 15 => { *(p as *mut f64) = 48000.; *n = 8 } 2001 | 2003 => { *(p as *mut u32) = u.on.load(Relaxed) as u32; *n = 4 } _ => return -10879 } } 0
}
extern "sysv64" fn au_info(_: usize, k: u32, _: u32, _: u32, n: *mut u32, w: *mut u8) -> i32 { let z = match k { 8 => 40, 14 | 2000 | 2001 | 2003 => 4, 15 => 8, _ => return -10879 }; unsafe { if !n.is_null() { *n = z } if !w.is_null() { *w = 1 } } 0 }
extern "sysv64" fn au_loud(u: *mut Unit, k: u32, _: u32, _: u32, x: f32, _: u32) -> i32 { if k == 14 || k == 0 { unsafe { (*u).loud = Some(x) } } 0 }
/// Units tied together. What plays is the one at the end, fed by whoever gives the sound; the ones between are passed by.
#[derive(Default)] struct Graph { all: Vec<([u32; 5], *mut Unit)>, on: bool }
extern "sysv64" fn gr_new(o: *mut *mut Graph) -> i32 { unsafe { *o = Box::into_raw(Box::default()) } 0 }
extern "sysv64" fn gr_add(g: &mut Graph, d: *const [u32; 5], n: *mut i32) -> i32 { let mut u = 0usize; au_new(0, &mut u); g.all.push((unsafe { *d }, u as *mut Unit)); unsafe { *n = g.all.len() as i32 } 0 }
extern "sysv64" fn gr_info(g: &mut Graph, n: i32, d: *mut [u32; 5], u: *mut *mut Unit) -> i32 { let Some(x) = g.all.get(n as usize - 1) else { return -10860 }; unsafe { if !d.is_null() { *d = x.0 } if !u.is_null() { *u = x.1 } } 0 }
extern "sysv64" fn gr_feed(g: &mut Graph, n: i32, _: u32, f: *const [usize; 2]) -> i32 { let Some(x) = g.all.get(n as usize - 1) else { return -10860 }; unsafe { (*x.1).f = (*f)[0]; (*x.1).info = (*f)[1] } 0 }
fn gr_end(g: &Graph) -> Option<*mut Unit> { let last = g.all.iter().find(|x| x.0[0] == u32::from_be_bytes(*b"auou"))?.1; if let Some(s) = g.all.iter().map(|x| x.1).find(|u| unsafe { (**u).f } != 0) && s != last { unsafe { ((*last).f, (*last).info, (*last).k) = ((*s).f, (*s).info, (*s).k) } } Some(last) }
extern "sysv64" fn gr_start(g: &mut Graph) -> i32 { g.on = true; gr_end(g).map_or(-10860, |u| au_start(u)) }
extern "sysv64" fn gr_stop(g: &mut Graph) -> i32 { g.on = false; gr_end(g).map_or(0, |u| au_stop(u)) }
extern "sysv64" fn gr_runs(g: &mut Graph, o: *mut u8) -> i32 { unsafe { *o = g.on as u8 } 0 }
extern "sysv64" fn gr_drop(g: *mut Graph) -> i32 { let g = unsafe { Box::from_raw(g) }; for x in &g.all { au_stop(x.1); } 0 }
extern "sysv64" fn au_start(u: *mut Unit) -> i32 {
    let u = unsafe { &mut *u }; if u.on.load(Relaxed) { return 0 }
    let (k, f, info) = (u.k.unwrap_or(Kind::usual()), u.f, u.info); if f == 0 { return -10851 }
    let on = Arc::new(AtomicBool::new(true)); u.on = on.clone(); let me = u as *const Unit as usize; let mut t = 0f64;
    let f: extern "sysv64" fn(usize, *mut u32, *const [u64; 8], u32, u32, *mut u32) -> i32 = unsafe { std::mem::transmute(f) };
    let (lines, each) = if k.apart() { (k.ch as usize, k.bits as usize / 8) } else { (1, k.frame as usize) };
    let mut mem: Vec<Vec<u8>> = vec![vec![]; lines]; let mut head = vec![0u8; 8 + 16 * lines];
    play(k.rate, on, Box::new(move |o| {
        let n = o.len() / 2; for m in &mut mem { m.clear(); m.resize(n * each, 0) }
        unsafe { *(head.as_mut_ptr() as *mut u32) = lines as u32; for (i, m) in mem.iter_mut().enumerate() { std::ptr::write_unaligned(head.as_mut_ptr().add(8 + 16 * i) as *mut Buf, Buf { ch: if k.apart() { 1 } else { k.ch }, size: m.len() as u32, at: m.as_mut_ptr() }) } }
        let mut stamp = [0u64; 8]; stamp[0] = t.to_bits(); stamp[1] = crate::os::ticks(); stamp[2] = 1f64.to_bits(); stamp[7] = 7; t += n as f64; let mut fl = 0;
        if f(info, &mut fl, &stamp, 0, n as u32, head.as_mut_ptr() as *mut u32) != 0 || fl & 16 != 0 { o.fill(0.); return }
        let b = k.bits as usize / 8; let loud = unsafe { (*(me as *const Unit)).loud.unwrap_or(1.) }; let mut x = [0f32; 16]; let ch = (k.ch as usize).min(16);
        for i in 0..n { for (c, x) in x[..ch].iter_mut().enumerate() { *x = unsafe { if k.apart() { k.one(mem[c].as_ptr().add(i * b)) } else { k.one(mem[0].as_ptr().add(i * each + c * b)) } } } let (l, r) = to_two(&x[..ch]); o[2 * i] = l * loud; o[2 * i + 1] = r * loud }
    })); 0
}
extern "sysv64" fn au_stop(u: *mut Unit) -> i32 { unsafe { (*u).on.store(false, Relaxed) } 0 }

/// Lets sound out, two loudspeakers, until `on` is false.
fn play(rate: f64, on: Arc<AtomicBool>, fill: Box<dyn FnMut(&mut [f32])>) { sync::start(1 << 20, Box::new(move || sys::sound(rate, &on, fill)), false); }

#[repr(C)] struct QBuf { cap: u32, at: *mut u8, size: u32, info: usize, pcap: u32, pd: usize, pn: u32 }
struct Queue { k: Kind, f: usize, info: usize, wait: Mutex<VecDeque<usize>>, on: Mutex<Arc<AtomicBool>>, pause: AtomicBool, loud: Mutex<f32> }
extern "sysv64" fn aq_new(k: *const Kind, f: usize, info: usize, _rl: usize, _mode: usize, _fl: u32, o: *mut usize) -> i32 { let k = unsafe { *k }; if k.id != LPCM { return -66681 } unsafe { *o = Box::into_raw(Box::new(Queue { k, f, info, wait: Mutex::default(), on: Mutex::default(), pause: AtomicBool::new(false), loud: Mutex::new(1.) })) as usize } 0 }
extern "sysv64" fn aq_none(_: usize, _: usize, _: usize, _: usize, _: usize, _: usize, o: *mut usize) -> i32 { unsafe { *o = 0 } -50 }
extern "sysv64" fn aq_buf(_: usize, n: u32, o: *mut usize) -> i32 { let at = c::malloc(n as usize); unsafe { std::ptr::write_bytes(at, 0, n as usize); *o = Box::into_raw(Box::new(QBuf { cap: n, at, size: 0, info: 0, pcap: 0, pd: 0, pn: 0 })) as usize } 0 }
extern "sysv64" fn aq_put(q: &Queue, b: usize, _: u32, _: usize) -> i32 { q.wait.lock().unwrap().push_back(b); 0 }
extern "sysv64" fn aq_start(q: &'static Queue, _: usize) -> i32 {
    q.pause.store(false, Relaxed); let mut g = q.on.lock().unwrap(); if g.load(Relaxed) { return 0 }
    let on = Arc::new(AtomicBool::new(true)); *g = on.clone(); let k = q.k; let (mut b, mut at) = (0usize, 0usize); let o2 = on.clone();
    play(k.rate, on, Box::new(move |o| {
        o.fill(0.); let loud = *q.loud.lock().unwrap(); let n = o.len() / 2; let (s, fr) = (k.bits as usize / 8, (k.frame as usize).max(1)); let mut i = 0;
        while i < n && o2.load(Relaxed) && !q.pause.load(Relaxed) {
            if b == 0 { match q.wait.lock().unwrap().pop_front() { Some(x) => { b = x; at = 0 } None => break } }
            let x = unsafe { &*(b as *const QBuf) }; let have = x.size as usize / fr;
            while i < n && at < have { let mut t = [0f32; 16]; let ch = (k.ch as usize).min(16); for (c, t) in t[..ch].iter_mut().enumerate() { *t = unsafe { k.one(x.at.add(at * fr + c * s)) } } let (l, r) = to_two(&t[..ch]); o[2 * i] = l * loud; o[2 * i + 1] = r * loud; i += 1; at += 1 }
            if at >= have { let done = b; b = 0; let f: extern "sysv64" fn(usize, &Queue, usize) = unsafe { std::mem::transmute(q.f) }; f(q.info, q, done) }
        }
    })); 0
}
extern "sysv64" fn aq_stop(q: &Queue, _: bool) -> i32 { q.on.lock().unwrap().store(false, Relaxed); q.wait.lock().unwrap().clear(); 0 }
extern "sysv64" fn aq_pause(q: &Queue) -> i32 { q.pause.store(true, Relaxed); 0 }
extern "sysv64" fn aq_reset(q: &Queue) -> i32 { q.wait.lock().unwrap().clear(); 0 }
extern "sysv64" fn aq_param(q: &Queue, k: u32, x: f32) -> i32 { if k == 1 { *q.loud.lock().unwrap() = x } 0 }
extern "sysv64" fn aq_ok(_: usize, _: usize, _: usize, _: usize) -> i32 { 0 }

fn four(s: &[u8; 4]) -> u32 { u32::from_be_bytes(*s) }
/// What a thing of the sound system says about itself: 1 is the system, 2 the loudspeakers, 3 what comes out of them.
fn about(o: u32, a: &[u32; 3]) -> Option<Vec<u8>> {
    let w = |v: &[u32]| Some(v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()); let id = |o: Id| Some(o.to_le_bytes().to_vec()); let inn = a[1] == four(b"inpt"); let s = a[0];
    if s == four(b"dev#") && o == 1 { return w(&[2]) } if [four(b"dOut"), four(b"sOut")].contains(&s) { return w(&[2]) } if s == four(b"dIn ") { return w(&[0]) }
    if s == four(b"lnam") || s == four(b"lmak") { return id(held(if s == four(b"lnam") { "Speakers" } else { "SimpleOS" })) } if s == four(b"uid ") { return id(held("SimpleOS.Speakers")) }
    if s == four(b"slay") { return if inn { w(&[0, 0]) } else { w(&[1, 0, 2, 0, 0, 0]) } } if s == four(b"stm#") { return if inn { Some(vec![]) } else { w(&[3]) } }
    if s == four(b"livn") || s == four(b"dflt") || s == four(b"sflt") { return w(&[1]) } if s == four(b"gone") || s == four(b"goin") || s == four(b"ltnc") || s == four(b"saft") { return w(&[0]) } if s == four(b"oink") { return w(&[u32::MAX]) }
    if s == four(b"nsrt") { return Some(48000f64.to_le_bytes().to_vec()) } if s == four(b"fsiz") { return w(&[512]) } if s == four(b"ssrc") { return w(&[four(b"ispk")]) } if s == four(b"tran") { return w(&[four(b"bltn")]) } if s == four(b"fsz#") || s == four(b"nsr#") { return if s == four(b"fsz#") { Some([64f64, 4096.].iter().flat_map(|v| v.to_le_bytes()).collect()) } else { Some([48000f64, 48000.].iter().flat_map(|v| v.to_le_bytes()).collect()) } }
    if s == four(b"sfmt") || s == four(b"pft ") { let k = Kind::usual(); return Some(unsafe { std::slice::from_raw_parts(&k as *const Kind as *const u8, 40) }.to_vec()) } if s == four(b"volm") { return Some(1f32.to_le_bytes().to_vec()) }
    None
}
extern "sysv64" fn ao_has(o: u32, a: &[u32; 3]) -> bool { about(o, a).is_some() }
extern "sysv64" fn ao_size(o: u32, a: &[u32; 3], _: u32, _: usize, n: *mut u32) -> i32 { match about(o, a) { Some(v) => { unsafe { *n = v.len() as u32 } 0 } None => four(b"who?") as i32 } }
extern "sysv64" fn ao_get(o: u32, a: &[u32; 3], _: u32, _: usize, n: *mut u32, p: *mut u8) -> i32 { match about(o, a) { Some(v) => unsafe { let k = v.len().min(*n as usize); std::ptr::copy_nonoverlapping(v.as_ptr(), p, k); *n = k as u32; 0 }, None => four(b"who?") as i32 } }

// ---- things that are plugged in: none are told for now
extern "sysv64" fn thing() -> Id { new("__IOThing") }
extern "sysv64" fn io_match(n: S) -> Id { let d = new("NSMutableDictionary"); set(d, ns("IOProviderClass"), ns(string(n))); d }
extern "sysv64" fn io_find(_: u32, _: Id, o: *mut u32) -> i32 { if !o.is_null() { unsafe { *o = 0 } } 0 }
extern "sysv64" fn io_lock(_: Id, _: u32, _: Id, o: *mut u32) -> i32 { static N: AtomicUsize = AtomicUsize::new(1); unsafe { *o = N.fetch_add(1, Relaxed) as u32 } sys::awake(true); 0 }
#[allow(clippy::too_many_arguments)] extern "sysv64" fn io_lock2(_: Id, _: Id, _: Id, _: Id, _: Id, _: f64, _: Id, o: *mut u32) -> i32 { io_lock(0, 0, 0, o) }
extern "sysv64" fn io_free(_: u32) -> i32 { sys::awake(false); 0 }
extern "sysv64" fn io_dict() -> Id { new("NSMutableDictionary") }

// ---- keyboards
extern "sysv64" fn tis_none() -> Id { 0 }
extern "sysv64" fn tis() -> Id { new("__TISInputSource") }
extern "sysv64" fn tis_get(_: Id, k: Id) -> Id { static D: OnceLock<Id> = OnceLock::new(); let k = text(k); if k.contains("KeyLayoutData") { *D.get_or_init(|| put("NSData", vec![0u8; 64])) } else if k.contains("SourceIs") { msg![Id; named("NSNumber").unwrap(), "numberWithBool:", true => bool] } else if k.contains("ModeID") || k.contains("Icon") || k.contains("BundleID") { 0 } else if k.contains("Languages") { list(vec![ns("en")]) } else if k.contains("Category") { ns("TISCategoryKeyboardInputSource") } else if k.contains("SourceType") { ns("TISTypeKeyboardLayout") } else if k.contains("ID") { ns("com.apple.keylayout.US") } else if k.contains("Name") { ns("U.S.") } else { 0 } }
extern "sysv64" fn ansi() -> u32 { four(b"ANSI") } extern "sysv64" fn forty() -> u8 { 40 }
#[allow(clippy::too_many_arguments)] extern "sysv64" fn uc_key(_: usize, code: u16, _: u16, mods: u32, _: u32, _: u32, _: *mut u32, max: usize, n: *mut usize, o: *mut u16) -> i32 {
    let v: Vec<u16> = sys::letter(code, mods & 2 != 0, mods & 8 != 0).encode_utf16().take(max).collect(); unsafe { *n = v.len(); std::ptr::copy_nonoverlapping(v.as_ptr(), o, v.len()) } 0
}
extern "sysv64" fn ls_open(u: Id, o: *mut Id) -> i32 { if !o.is_null() { unsafe { *o = 0 } } if screen::open(&text(u)) { 0 } else { -10814 } }

// ---- a few leftovers of CoreFoundation
extern "sysv64" fn cf_each(a: Id, at: isize, n: isize, f: extern "sysv64" fn(Id, usize), x: usize) { for o in items(a).into_iter().skip(at as usize).take(n as usize) { f(o, x) } }
extern "sysv64" fn cf_swap(a: Id, i: isize, j: isize) { own::<Arr>(a).swap(i as usize, j as usize) }
extern "sysv64" fn cf_values(a: Id, o: *mut Id) { for (i, x) in items(a).into_iter().enumerate() { unsafe { *o.add(i) = x } } }
extern "sysv64" fn cf_urlb(_: usize, p: *const u8, n: isize, _: u32, _: Id) -> Id { retain(crate::system::url(String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(p, n as usize) }).into_owned())) }

#[cfg(windows)]
pub(crate) mod sys {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::CString;
    use windows_sys::Win32::{Foundation::*, Graphics::{Gdi::*, OpenGL::*}, Media::{*, Audio::*}, System::{LibraryLoader::*, Power::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
    struct One { h: HWND, dc: HDC, rc: HGLRC, twin: bool }
    unsafe impl Send for One {}
    static ALL: Mutex<Vec<(usize, One)>> = Mutex::new(vec![]);
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn raw(n: &str) -> usize { let n = CString::new(n).unwrap(); let p = unsafe { wglGetProcAddress(n.as_ptr() as *const u8) }.map_or(0, |f| f as usize); if p <= 3 || p == usize::MAX { 0 } else { p } }
    pub fn address(n: &str) -> usize { let p = raw(n); if p != 0 { return p } let n = CString::new(n).unwrap(); unsafe { GetProcAddress(GetModuleHandleW(w("opengl32.dll").as_ptr()), n.as_ptr() as *const u8) }.map_or(0, |f| f as usize) }
    unsafe extern "system" fn proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { match m { WM_NCHITTEST => -1, WM_ERASEBKGND => 1, WM_PAINT => unsafe { ValidateRect(h, std::ptr::null()); 0 }, _ => unsafe { DefWindowProcW(h, m, a, b) } } }
    fn window() -> HWND { unsafe {
        static ONCE: std::sync::Once = std::sync::Once::new(); let n = w("SimpleOS.Mac.GL"); let i = GetModuleHandleW(std::ptr::null());
        ONCE.call_once(|| { let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_OWNDC, lpfnWndProc: Some(proc), hInstance: i, lpszClassName: n.as_ptr(), ..std::mem::zeroed() }; RegisterClassExW(&c); });
        CreateWindowExW(WS_EX_NOPARENTNOTIFY, n.as_ptr(), std::ptr::null(), WS_POPUP | WS_DISABLED | WS_CLIPSIBLINGS, 0, 0, 16, 16, std::ptr::null_mut(), std::ptr::null_mut(), i, std::ptr::null())
    } }
    fn plain(f: &Format) -> PIXELFORMATDESCRIPTOR { PIXELFORMATDESCRIPTOR { nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16, nVersion: 1, dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER, iPixelType: PFD_TYPE_RGBA, cColorBits: f.color.clamp(16, 32) as u8, cAlphaBits: f.alpha as u8, cDepthBits: f.depth.min(32) as u8, cStencilBits: f.stencil.min(8) as u8, iLayerType: PFD_MAIN_PLANE as u8, ..unsafe { std::mem::zeroed() } } }
    type Choose = unsafe extern "system" fn(HDC, *const i32, *const f32, u32, *mut i32, *mut u32) -> i32;
    type Make = unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC;
    /// The driver's newer ways in, asked of a context that is thrown away again.
    fn ways() -> (usize, usize) { static W: OnceLock<(usize, usize)> = OnceLock::new(); *W.get_or_init(|| unsafe {
        let h = window(); let d = GetDC(h); let p = plain(&Format { color: 24, depth: 16, ..Default::default() }); SetPixelFormat(d, ChoosePixelFormat(d, &p), &p);
        let (od, or) = (wglGetCurrentDC(), wglGetCurrentContext()); let r = wglCreateContext(d); wglMakeCurrent(d, r); let o = (raw("wglChoosePixelFormatARB"), raw("wglCreateContextAttribsARB")); wglMakeCurrent(od, or); wglDeleteContext(r); ReleaseDC(h, d); DestroyWindow(h); o
    }) }
    pub fn make(f: &Format, share: usize) -> usize { unsafe {
        let (choose, newer) = ways(); let h = window(); if h.is_null() { return 0 } let dc = GetDC(h); let p = plain(f); let mut pf = 0;
        if choose != 0 { let c: Choose = std::mem::transmute(choose); for many in [f.many as i32, 0] { let l = [0x2001, 1, 0x2010, 1, 0x2011, 1, 0x2013, 0x202b, 0x2014, f.color.clamp(16, 32) as i32, 0x201b, f.alpha as i32, 0x2022, f.depth.min(24) as i32, 0x2023, f.stencil.min(8) as i32, 0x2041, (many > 0) as i32, 0x2042, many, 0, 0]; let mut n = 0; if c(dc, l.as_ptr(), std::ptr::null(), 1, &mut pf, &mut n) != 0 && n > 0 { break } pf = 0 } }
        if pf == 0 { pf = ChoosePixelFormat(dc, &p) } let set = SetPixelFormat(dc, pf, &p); if std::env::var_os("FERRY_GPU").is_some() { eprintln!("gpu: ways {choose:x} {newer:x} format {pf} {set}") } if set == 0 { return 0 }
        let sh = ALL.lock().unwrap().iter().find(|a| a.0 == share).map_or(std::ptr::null_mut(), |a| a.1.rc); let mut rc: HGLRC = std::ptr::null_mut();
        if f.core && newer != 0 { let m: Make = std::mem::transmute(newer); for (a, b) in if f.high { &[(4, 6), (4, 5)][..] } else { &[(4, 1), (4, 0), (3, 3), (3, 2)][..] } { rc = m(dc, sh, [0x2091, *a, 0x2092, *b, 0x9126, 1, 0x2094, 2, 0, 0].as_ptr()); if std::env::var_os("FERRY_GPU").is_some() { eprintln!("gpu: {a}.{b} {} {}", !rc.is_null(), windows_sys::Win32::Foundation::GetLastError()) } if !rc.is_null() { break } } }
        if rc.is_null() { if f.core { return 0 } rc = wglCreateContext(dc); if rc.is_null() { return 0 } if !sh.is_null() { wglShareLists(sh, rc); } }
        ALL.lock().unwrap().push((h as usize, One { h, dc, rc, twin: false })); h as usize
    } }
    /// Another window that the same context can draw into.
    pub fn twin(of: usize) -> usize { unsafe { let Some((d, rc)) = ALL.lock().unwrap().iter().find(|a| a.0 == of).map(|a| (a.1.dc as usize, a.1.rc as usize)) else { return 0 }; let h = window(); if h.is_null() { return 0 } let dc = GetDC(h); let pf = GetPixelFormat(d as HDC); let mut p: PIXELFORMATDESCRIPTOR = std::mem::zeroed(); DescribePixelFormat(dc, pf, size_of::<PIXELFORMATDESCRIPTOR>() as u32, &mut p); if SetPixelFormat(dc, pf, &p) == 0 { return 0 } ALL.lock().unwrap().push((h as usize, One { h, dc, rc: rc as HGLRC, twin: true })); h as usize } }
    pub fn room(h: usize) -> (i32, i32) { unsafe { let mut r: windows_sys::Win32::Foundation::RECT = std::mem::zeroed(); GetClientRect(h as HWND, &mut r); (r.right, r.bottom) } }
    pub fn end(h: usize) { let mut a = ALL.lock().unwrap(); if let Some(i) = a.iter().position(|a| a.0 == h) { let o = a.swap_remove(i).1; drop(a); unsafe { if wglGetCurrentContext() == o.rc { wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut()); } if !o.twin { wglDeleteContext(o.rc); } PostMessageW(o.h, WM_CLOSE, 0, 0); } } }
    pub fn put(h: usize, over: usize, r: (i32, i32, i32, i32)) { unsafe { let h = h as HWND;
        if over == 0 { ShowWindow(h, SW_HIDE); return }
        if GetParent(h) != over as HWND { SetWindowLongW(h, GWL_STYLE, (WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS) as i32); SetParent(h, over as HWND); }
        SetWindowPos(h, HWND_TOP, r.0, r.1, r.2, r.3, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS);
    } }
    pub fn current(h: usize) { let a = ALL.lock().unwrap(); let (d, r) = a.iter().find(|a| a.0 == h).map_or((std::ptr::null_mut(), std::ptr::null_mut()), |a| (a.1.dc, a.1.rc)); drop(a); unsafe { wglMakeCurrent(d, r); } }
    pub fn swap(h: usize) { let d = ALL.lock().unwrap().iter().find(|a| a.0 == h).map(|a| a.1.dc as usize); if let Some(d) = d { unsafe { if std::env::var_os("FERRY_GL").is_some() { tell(h) } SwapBuffers(d as HDC); } } }
    /// For looking into pictures that stay away: what is in the middle of it, and where the window is.
    unsafe fn tell(h: usize) { unsafe {
        let (mut p, mut q, mut n) = ([0u8; 4], [0i32; 4], 0i32); let e = glGetError(); glGetIntegerv(0x8CA6, &mut n); glGetIntegerv(GL_VIEWPORT, q.as_mut_ptr());
        let mut r: windows_sys::Win32::Foundation::RECT = std::mem::zeroed(); GetWindowRect(h as HWND, &mut r);
        let mut l = vec![]; for (x, y) in [(200, 200), (700, 450), (900, 600), (720, 40)] { glReadPixels(x, y, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, p.as_mut_ptr() as *mut _); l.push(p) }
        eprintln!("gl {h:x} error {e:x} drawing into {n} port {q:?} pixels {l:?} window {},{} {},{} seen {}", r.left, r.top, r.right, r.bottom, IsWindowVisible(h as HWND))
    } }
    pub fn every(n: i32) { let p = raw("wglSwapIntervalEXT"); if p != 0 { let f: unsafe extern "system" fn(i32) -> i32 = unsafe { std::mem::transmute(p) }; unsafe { f(n); } } }
    pub fn hertz() -> f64 { static H: OnceLock<f64> = OnceLock::new(); *H.get_or_init(|| unsafe { let mut d: DEVMODEW = std::mem::zeroed(); d.dmSize = size_of::<DEVMODEW>() as u16; if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut d) != 0 && d.dmDisplayFrequency > 1 { d.dmDisplayFrequency as f64 } else { 60. } }) }
    /// Sleeps to the fraction of a millisecond where Windows can.
    pub fn nap(ns: u64) { thread_local! { static T: RefCell<usize> = const { RefCell::new(0) }; } T.with(|t| unsafe { let mut t = t.borrow_mut(); if *t == 0 { *t = CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 2, 0x1f0003) as usize } if *t == 0 { Sleep((ns / 1_000_000) as u32); return } let due = -((ns / 100).max(1) as i64); SetWaitableTimer(*t as HANDLE, &due, 0, None, std::ptr::null(), 0); WaitForSingleObject(*t as HANDLE, INFINITE); }) }
    pub fn awake(on: bool) { unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }); } }
    pub fn letter(code: u16, shift: bool, option: bool) -> String { unsafe {
        let Some(vk) = (8..255).find(|v| screen::mac_key(*v, false) == code && MapVirtualKeyW(*v, MAPVK_VK_TO_VSC) != 0) else { return String::new() };
        if screen::special(vk).is_some() { return String::new() }
        let mut s = [0u8; 256]; if shift { s[VK_SHIFT as usize] = 0x80 } if option { s[VK_CONTROL as usize] = 0x80; s[VK_MENU as usize] = 0x80 }
        let mut b = [0u16; 8]; let n = ToUnicode(vk, MapVirtualKeyW(vk, MAPVK_VK_TO_VSC), s.as_ptr(), b.as_mut_ptr(), 8, 4); String::from_utf16_lossy(&b[..n.unsigned_abs().min(1) as usize])
    } }
    pub fn sound(rate: f64, on: &AtomicBool, mut fill: Box<dyn FnMut(&mut [f32])>) { unsafe {
        const N: usize = 512; const K: usize = 5;
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: rate as u32, nAvgBytesPerSec: rate as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        let e = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()); let mut h: HWAVEOUT = std::ptr::null_mut(); SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        if waveOutOpen(&mut h, WAVE_MAPPER, &f, e as usize, 0, CALLBACK_EVENT) != 0 { CloseHandle(e); return quiet(rate, on, fill) }
        let mut mem = vec![[0f32; N * 2]; K]; let mut head: Vec<WAVEHDR> = mem.iter_mut().map(|m| WAVEHDR { lpData: m.as_mut_ptr() as *mut u8, dwBufferLength: (N * 8) as u32, ..std::mem::zeroed() }).collect();
        for b in &mut head { waveOutPrepareHeader(h, b, size_of::<WAVEHDR>() as u32); b.dwFlags |= WHDR_DONE }
        while on.load(Relaxed) { for i in 0..K { if std::ptr::read_unaligned(&raw const head[i].dwFlags) & WHDR_DONE != 0 && on.load(Relaxed) { fill(&mut mem[i]); for x in &mut mem[i] { *x = x.clamp(-1., 1.) } head[i].dwFlags &= !WHDR_DONE; if waveOutWrite(h, &mut head[i], size_of::<WAVEHDR>() as u32) != 0 { head[i].dwFlags |= WHDR_DONE; Sleep(10) } } } WaitForSingleObject(e, 50); }
        waveOutReset(h); for b in &mut head { waveOutUnprepareHeader(h, b, size_of::<WAVEHDR>() as u32); } waveOutClose(h); CloseHandle(e);
    } }
}
#[cfg(not(windows))]
pub(crate) mod sys {
    use super::*;
    pub fn address(_: &str) -> usize { 0 }
    pub fn make(_: &Format, _: usize) -> usize { 0 } pub fn twin(_: usize) -> usize { 0 } pub fn room(_: usize) -> (i32, i32) { (0, 0) } pub fn end(_: usize) {} pub fn put(_: usize, _: usize, _: (i32, i32, i32, i32)) {} pub fn current(_: usize) {} pub fn swap(_: usize) {} pub fn every(_: i32) {}
    pub fn hertz() -> f64 { 60. } pub fn nap(ns: u64) { std::thread::sleep(std::time::Duration::from_nanos(ns)) } pub fn awake(_: bool) {}
    pub fn letter(_: u16, _: bool, _: bool) -> String { String::new() }
    pub fn sound(rate: f64, on: &AtomicBool, fill: Box<dyn FnMut(&mut [f32])>) { quiet(rate, on, fill) }
}
/// Without loudspeakers the program still goes on in time.
fn quiet(rate: f64, on: &AtomicBool, mut fill: Box<dyn FnMut(&mut [f32])>) { let mut b = [0f32; 1024]; let t0 = crate::os::ticks(); let mut n = 0f64; while on.load(Relaxed) { fill(&mut b); n += 512.; let due = t0 as f64 + n * 1e9 / rate; let now = crate::os::ticks() as f64; if due > now { sys::nap((due - now) as u64) } } }

pub fn begin() {
    for n in ["__CGDisplayMode", "__IOThing", "__TISInputSource"] { class(n, "NSObject", &[], &[]); }
    class_with::<Link>("__CVDisplayLink", "NSObject", &[], &[]);
    class_with::<Format>("NSOpenGLPixelFormat", "NSObject", &[
        m!("initWithAttributes:", |s, a: *const u32| -> Id { *own::<Format>(s) = read_format(a); s }), m!("numberOfVirtualScreens", |s| -> i32 { 1 }), m!("CGLPixelFormatObj", |s| -> Id { s }), m!("initWithCGLPixelFormatObj:", |s, a: Id| -> Id { *own::<Format>(s) = own::<Format>(a).clone(); s }),
        m!("getValues:forAttribute:forVirtualScreen:", |s, p: *mut i32, k: u32, n: i32| -> () { let f = own::<Format>(s); unsafe { *p = f.list.iter().find(|l| l.0 == k).map_or(0, |l| l.1 as i32) } }),
    ], &[]);
    class_with::<Context>("NSOpenGLContext", "NSObject", &[
        m!("initWithFormat:shareContext:", |s, f: Id, o: Id| -> Id { if f == 0 { return 0 } let x = cn(s); x.f = own::<Format>(f).clone(); let sh = if o != 0 { cn(o).h } else { 0 }; let fm = x.f.clone(); let mut h = 0; let hp = &mut h as *mut usize as usize; run::on_main(Box::new(move || unsafe { *(hp as *mut usize) = sys::make(&fm, sh) })); if h == 0 { return 0 } x.h = h; CONTEXTS.lock().unwrap().push(s); s }),
        m!("initWithCGLContextObj:", |s, o: Id| -> Id { o }), m!("CGLContextObj", |s| -> Id { s }), m!("setView:", |s, o: Id| -> () { set_view(s, o) }), m!("view", |s| -> Id { cn(s).view }), m!("clearDrawable", |s| -> () { cn(s).view = 0; place(s, true) }), m!("update", |s| -> () { place(s, false) }), m!("setFullScreen", |s| -> () {}),
        m!("makeCurrentContext", |s| -> () { make_current(s) }), m!("flushBuffer", |s| -> () { if sync::on_main() { place(s, false) } sys::swap(cn(s).h) }), m!("pixelFormat", |s| -> Id { autorelease(put("NSOpenGLPixelFormat", cn(s).f.clone())) }), m!("currentVirtualScreen", |s| -> i32 { 0 }),
        m!("setValues:forParameter:", |s, p: *const i32, k: i64| -> () { if k == 222 { cn(s).every = unsafe { *p }; let was = current(); if was != s { make_current(s) } sys::every(cn(s).every); if was != s { make_current(was) } } }), m!("getValues:forParameter:", |s, p: *mut i32, k: i64| -> () { unsafe { *p = if k == 222 { cn(s).every } else { 1 } } }),
        m!("dealloc", |s| -> () { CONTEXTS.lock().unwrap().retain(|x| *x != s); if current() == s { make_current(0) } sys::end(cn(s).h); unsafe { let f: extern "sysv64" fn(Id, Sel) = std::mem::transmute(method(named("NSObject").unwrap(), sel("dealloc")).unwrap().0); f(s, sel("dealloc")) } }),
    ], &[m!("currentContext", |c| -> Id { current() }), m!("clearCurrentContext", |c| -> () { make_current(0) })]);
    fn pair(s: Id) -> (Id, Id) { PAIRS.lock().unwrap().iter().find(|p| p.0 == s).map_or((0, 0), |p| (p.1, p.2)) }
    fn set_pair(s: Id, f: impl Fn(&mut (Id, Id, Id))) { let mut l = PAIRS.lock().unwrap(); if !l.iter().any(|p| p.0 == s) { l.push((s, 0, 0)) } f(l.iter_mut().find(|p| p.0 == s).unwrap()) }
    class("NSOpenGLView", "NSView", &[
        m!("initWithFrame:pixelFormat:", |s, f: Rect, p: Id| -> Id { let s = crate::objc::framed(s, f); if s != 0 { set_pair(s, |x| x.1 = retain(p)) } s }), m!("setPixelFormat:", |s, p: Id| -> () { set_pair(s, |x| x.1 = retain(p)) }), m!("pixelFormat", |s| -> Id { pair(s).0 }),
        m!("openGLContext", |s| -> Id { let (f, c) = pair(s); if c != 0 || f == 0 { return c } let c = new("NSOpenGLContext"); let c = msg![Id; c, "initWithFormat:shareContext:", f => Id, 0 => Id]; set_pair(s, |x| x.2 = c); if c != 0 { set_view(c, s); make_current(c); msg![(); s, "prepareOpenGL"]; } c }),
        m!("setOpenGLContext:", |s, c: Id| -> () { set_pair(s, |x| x.2 = if c != 0 { retain(c) } else { 0 }); if c != 0 { set_view(c, s) } }), m!("clearGLContext", |s| -> () { set_pair(s, |x| x.2 = 0) }), m!("prepareOpenGL", |s| -> () {}), m!("reshape", |s| -> () {}), m!("update", |s| -> () { let c = pair(s).1; if c != 0 { place(c, false) } }), m!("isOpaque", |s| -> bool { true }),
        m!("lockFocus", |s| -> () { let c = msg![Id; s, "openGLContext"]; if c != 0 { make_current(c) } }),
    ], &[m!("defaultPixelFormat", |c| -> Id { let f = new("NSOpenGLPixelFormat"); own::<Format>(f).double = true; autorelease(f) })]);
    extend("NSString", &[m!("precomposedStringWithCanonicalMapping", |s| -> Id { s }), m!("decomposedStringWithCanonicalMapping", |s| -> Id { s }), m!("precomposedStringWithCompatibilityMapping", |s| -> Id { s })], &[]);
    extend("NSFileManager", &[m!("mountedVolumeURLsIncludingResourceValuesForKeys:options:", |s, k: Id, o: u64| -> Id { list(crate::system::volumes().iter().map(|v| crate::system::file_url(v)).collect()) })], &[]);
    extend("NSWindow", &[m!("ignoresMouseEvents", |s| -> bool { false }), m!("setHidesOnDeactivate:", |s, o: bool| -> () {}), m!("setColorSpace:", |s, o: Id| -> () {}), m!("setOneShot:", |s, o: bool| -> () {})], &[m!("windowNumbersWithOptions:", |c, o: u64| -> Id { list(vec![]) })]);
    extend("NSApplication", &[m!("userInterfaceLayoutDirection", |s| -> i64 { 0 })], &[]); extend("NSView", &[m!("setGridColor:", |s, c: Id| -> () {}), m!("setClippingResistancePriority:forOrientation:", |s, p: f32, o: i64| -> () {}), m!("setSegmentDistribution:", |s, n: i64| -> () {}), m!("setTabViewBorderType:", |s, n: u64| -> () {}), m!("setAcceptsTouchEvents:", |s, o: bool| -> () {}), m!("setCanDrawSubviewsIntoLayer:", |s, o: bool| -> () {}), m!("canDrawSubviewsIntoLayer", |s| -> bool { false }), m!("setAccessibilityElement:", |s, o: bool| -> () {}), m!("setTruncatesLastVisibleLine:", |s, o: bool| -> () {}), m!("setHorizontalScrollElasticity:", |s, o: i64| -> () {}), m!("setVerticalScrollElasticity:", |s, o: i64| -> () {}), m!("setImageAlignment:", |s, o: u64| -> () {}), m!("imageAlignment", |s| -> u64 { 0 }),  m!("setWantsBestResolutionOpenGLSurface:", |s, o: bool| -> () { let mut b = BEST.lock().unwrap(); b.retain(|x| *x != s); if o { b.push(s) } }), m!("wantsBestResolutionOpenGLSurface", |s| -> bool { BEST.lock().unwrap().contains(&s) })], &[]);
}
static PAIRS: Mutex<Vec<(Id, Id, Id)>> = Mutex::new(vec![]);
static BEST: Mutex<Vec<Id>> = Mutex::new(vec![]);
pub fn all() -> Vec<T> { let _ = (Rect::default(), is_input(std::ptr::null()), drop_ as *const ()); vec![table! {
    "_CGLGetCurrentContext" => cgl_now, "_CGLSetCurrentContext" => cgl_set, "_CGLFlushDrawable" => cgl_flush, "_CGLLockContext" => cgl_ok, "_CGLUnlockContext" => cgl_ok, "_CGLSetParameter" => cgl_param, "_CGLGetParameter" => cgl_get, "_CGLChoosePixelFormat" => cgl_format, "_CGLCreateContext" => cgl_make, "_CGLDestroyPixelFormat" => cgl_drop, "_CGLReleasePixelFormat" => cgl_drop, "_CGLDestroyContext" => cgl_drop, "_CGLReleaseContext" => cgl_drop, "_CGLRetainContext" => hold, "_CGLEnable" => cgl_ok, "_CGLDisable" => cgl_ok, "_CGLUpdateContext" => cgl_ok, "_CGLClearDrawable" => cgl_ok,
    "_CVDisplayLinkCreateWithActiveCGDisplays" => cv_make, "_CVDisplayLinkCreateWithCGDisplay" => cv_make_for, "_CVDisplayLinkSetOutputCallback" => cv_back, "_CVDisplayLinkSetOutputHandler" => cv_block, "_CVDisplayLinkStart" => cv_start, "_CVDisplayLinkStop" => cv_stop, "_CVDisplayLinkIsRunning" => cv_on, "_CVDisplayLinkRelease" => cv_drop, "_CVDisplayLinkRetain" => hold, "_CVDisplayLinkGetNominalOutputVideoRefreshPeriod" => cv_period, "_CVDisplayLinkGetActualOutputVideoRefreshPeriod" => cv_real, "_CVDisplayLinkSetCurrentCGDisplay" => cv_zero, "_CVDisplayLinkSetCurrentCGDisplayFromOpenGLContext" => cv_zero, "_CVDisplayLinkGetCurrentCGDisplay" => yes,
    "_CGDisplayCopyAllDisplayModes" => modes, "_CGDisplayCopyDisplayMode" => mode, "_CGDisplayModeGetWidth" => mode_w, "_CGDisplayModeGetHeight" => mode_h, "_CGDisplayModeGetPixelWidth" => mode_pw, "_CGDisplayModeGetPixelHeight" => mode_ph, "_CGDisplayModeGetRefreshRate" => mode_hz, "_CGDisplayModeGetIOFlags" => mode_flags, "_CGDisplayModeIsUsableForDesktopGUI" => yes, "_CGDisplayModeCopyPixelEncoding" => mode_pix, "_CGDisplayModeRelease" => drop_, "_CGDisplayModeRetain" => hold, "_CGDisplaySetDisplayMode" => zero,
    "_CGAcquireDisplayFadeReservation" => minus, "_CGReleaseDisplayFadeReservation" => zero, "_CGDisplayFade" => zero, "_CGCaptureAllDisplays" => zero, "_CGReleaseAllDisplays" => zero, "_CGDisplayCapture" => zero, "_CGDisplayRelease" => zero, "_CGDisplayIDToOpenGLDisplayMask" => yes, "_CGDisplayIOServicePort" => zero, "_CGDisplayMoveCursorToPoint" => move_to, "_CGDisplayScreenSize" => paper, "_CGGetDisplayTransferByTable" => table, "_CGSetDisplayTransferByTable" => zero, "_CGShieldingWindowLevel" => shield,
    "_AudioComponentFindNext" => au_find, "_NewAUGraph" => gr_new, "_AUGraphAddNode" => gr_add, "_AUGraphNodeInfo" => gr_info, "_AUGraphSetNodeInputCallback" => gr_feed, "_AUGraphStart" => gr_start, "_AUGraphStop" => gr_stop, "_AUGraphIsRunning" => gr_runs, "_DisposeAUGraph" => gr_drop, "_AUGraphOpen" => zero, "_AUGraphInitialize" => zero, "_AUGraphConnectNodeInput" => zero, "_AUGraphClose" => zero, "_AUGraphUninitialize" => zero, "_AUGraphUpdate" => zero, "_AUGraphClearConnections" => zero, "_AudioComponentInstanceNew" => au_new, "_AudioComponentInstanceDispose" => au_drop, "_AudioUnitInitialize" => zero, "_AudioUnitUninitialize" => zero, "_AudioUnitSetProperty" => au_set, "_AudioUnitGetProperty" => au_get, "_AudioUnitSetParameter" => au_loud, "_AudioUnitGetPropertyInfo" => au_info, "_AudioUnitRender" => minus, "_AudioUnitReset" => zero, "_AudioOutputUnitStart" => au_start, "_AudioOutputUnitStop" => au_stop,
    "_AudioQueueNewOutput" => aq_new, "_AudioQueueNewInput" => aq_none, "_AudioQueueAllocateBuffer" => aq_buf, "_AudioQueueEnqueueBuffer" => aq_put, "_AudioQueueStart" => aq_start, "_AudioQueueStop" => aq_stop, "_AudioQueueFlush" => aq_ok, "_AudioQueuePause" => aq_pause, "_AudioQueueReset" => aq_reset, "_AudioQueueDispose" => aq_stop, "_AudioQueueSetProperty" => aq_ok, "_AudioQueueSetParameter" => aq_param, "_AudioQueueFreeBuffer" => aq_ok,
    "_AudioObjectHasProperty" => ao_has, "_AudioObjectGetPropertyDataSize" => ao_size, "_AudioObjectGetPropertyData" => ao_get, "_AudioObjectSetPropertyData" => zero, "_AudioObjectAddPropertyListener" => zero, "_AudioObjectRemovePropertyListener" => zero,
    "_FFIsForceFeedback" => minus, "_FFCreateDevice" => minus, "_FFReleaseDevice" => minus, "_FFDeviceCreateEffect" => minus, "_FFDeviceGetForceFeedbackCapabilities" => minus, "_FFDeviceGetForceFeedbackProperty" => minus, "_FFDeviceReleaseEffect" => minus, "_FFDeviceSendForceFeedbackCommand" => minus, "_FFDeviceSetForceFeedbackProperty" => minus, "_FFEffectGetEffectStatus" => minus, "_FFEffectSetParameters" => minus, "_FFEffectStart" => minus, "_FFEffectStop" => minus,
    "_IOServiceMatching" => io_match, "_IOBSDNameMatching" => zero, "_IOServiceGetMatchingServices" => io_find, "_IOServiceGetMatchingService" => zero, "_IOServiceAddMatchingNotification" => minus, "_IOIteratorNext" => zero, "_IOIteratorIsValid" => yes, "_IOIteratorReset" => zero, "_IOObjectRelease" => zero, "_IOObjectRetain" => zero, "_IOObjectConformsTo" => zero, "_IOObjectIsEqualTo" => zero, "_IORegistryEntryCreateCFProperties" => minus, "_IORegistryEntryCreateCFProperty" => zero, "_IORegistryEntrySearchCFProperty" => zero, "_IORegistryEntryCreateIterator" => minus, "_IORegistryEntryGetParentEntry" => minus, "_IORegistryEntryFromPath" => zero, "_IONotificationPortCreate" => thing, "_IONotificationPortGetRunLoopSource" => zero, "_IONotificationPortDestroy" => zero, "_IODispatchCalloutFromMessage" => zero, "_IODisplayCreateInfoDictionary" => io_dict,
    "_IOPMAssertionCreateWithName" => io_lock, "_IOPMAssertionCreate" => minus, "_IOPMAssertionCreateWithDescription" => io_lock2, "_IOPMAssertionRelease" => io_free, "_UpdateSystemActivity" => zero,
    "_IOHIDManagerCreate" => thing, "_IOHIDManagerOpen" => zero, "_IOHIDManagerClose" => zero, "_IOHIDManagerCopyDevices" => zero, "_IOHIDManagerRegisterDeviceMatchingCallback" => zero, "_IOHIDManagerRegisterDeviceRemovalCallback" => zero, "_IOHIDManagerRegisterInputValueCallback" => zero, "_IOHIDManagerScheduleWithRunLoop" => zero, "_IOHIDManagerUnscheduleFromRunLoop" => zero, "_IOHIDManagerSetDeviceMatching" => zero, "_IOHIDManagerSetDeviceMatchingMultiple" => zero,
    "_IOHIDDeviceClose" => zero, "_IOHIDDeviceOpen" => minus, "_IOHIDDeviceCopyMatchingElements" => zero, "_IOHIDDeviceGetProperty" => zero, "_IOHIDDeviceGetReport" => minus, "_IOHIDDeviceGetService" => zero, "_IOHIDDeviceGetValue" => minus, "_IOHIDDeviceRegisterInputReportCallback" => zero, "_IOHIDDeviceRegisterRemovalCallback" => zero, "_IOHIDDeviceScheduleWithRunLoop" => zero, "_IOHIDDeviceSetReport" => minus, "_IOHIDDeviceUnscheduleFromRunLoop" => zero,
    "_IOHIDElementGetChildren" => zero, "_IOHIDElementGetCookie" => zero, "_IOHIDElementGetLogicalMax" => zero, "_IOHIDElementGetLogicalMin" => zero, "_IOHIDElementGetType" => zero, "_IOHIDElementGetTypeID" => yes, "_IOHIDElementGetUsage" => zero, "_IOHIDElementGetUsagePage" => zero, "_IOHIDValueGetIntegerValue" => zero,
    "_TISCopyCurrentKeyboardLayoutInputSource" => tis, "_TISCopyCurrentKeyboardInputSource" => tis, "_TISCopyCurrentASCIICapableKeyboardLayoutInputSource" => tis, "_TISCopyCurrentASCIICapableKeyboardInputSource" => tis, "_TISCopyInputMethodKeyboardLayoutOverride" => tis_none, "_TISGetInputSourceProperty" => tis_get, "_UCKeyTranslate" => uc_key, "_KBGetLayoutType" => ansi, "_LMGetKbdType" => forty, "_LMGetKbdLast" => forty,
    "_LSOpenCFURLRef" => ls_open, "_CFBundleGetVersionNumber" => zero, "_CFUUIDGetConstantUUIDWithBytes" => thing, "_CFArrayApplyFunction" => cf_each, "_CFArrayExchangeValuesAtIndices" => cf_swap, "_CFSetGetValues" => cf_values, "_CFURLCreateWithBytes" => cf_urlb,
}] }
