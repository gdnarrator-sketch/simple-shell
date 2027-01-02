//! Small windows that belong to a place in another one and go away by themselves (`NSPopover`).
use crate::appkit::inner::*;
use crate::base::*;
use crate::geo::*;
use crate::objc::*;
use crate::{m, msg};
use std::sync::Mutex;

#[derive(Default)] struct Pop { ctl: Id, size: Two, way: i64, win: Id, delegate: Id, over: Id, still: bool }
fn p(o: Id) -> &'static mut Pop { own(o) }
static OPEN: Mutex<Vec<Id>> = Mutex::new(vec![]);
fn told(o: Id, s: &str, note: &str) { let x = msg![Id; named("NSNotification").unwrap(), "notificationWithName:object:", ns(note) => Id, o => Id]; ask(p(o).delegate, s, x); msg![(); msg![Id; named("NSNotificationCenter").unwrap(), "defaultCenter"], "postNotification:", x => Id] }
fn wants(o: Id, v_: Id) -> Two { let x = p(o); if x.size.0 > 0. && x.size.1 > 0. { return x.size } let q = if x.ctl != 0 { msg![Two; x.ctl, "preferredContentSize"] } else { Two(0., 0.) }; if q.0 > 0. && q.1 > 0. { return q } let f = msg![Rect; v_, "frame"]; if f.w > 1. && f.h > 1. { return Two(f.w, f.h) } let z = msg![Two; v_, "fittingSize"]; Two(z.0.max(40.), z.1.max(20.)) }
/// Where it lies: beside the place it was asked for, on the side asked for, or the other one when there is no room.
fn spot(a: Rect, z: Two, edge: u64, screen: Two) -> Rect {
    let gap = 6.; let side = |e: u64| match e { 0 => r(a.x - z.0 - gap, a.y + (a.h - z.1) / 2., z.0, z.1), 2 => r(a.x + a.w + gap, a.y + (a.h - z.1) / 2., z.0, z.1), 3 => r(a.x + (a.w - z.0) / 2., a.y + a.h + gap, z.0, z.1), _ => r(a.x + (a.w - z.0) / 2., a.y - z.1 - gap, z.0, z.1) };
    let fits = |q: &Rect, e: u64| if e % 2 == 0 { q.x >= 0. && q.x + q.w <= screen.0 } else { q.y >= 0. && q.y + q.h <= screen.1 };
    let q = Some(side(edge)).filter(|q| fits(q, edge)).or(Some(side((edge + 2) % 4)).filter(|q| fits(q, (edge + 2) % 4))).unwrap_or(side(edge));
    r(q.x.clamp(4., (screen.0 - q.w - 4.).max(4.)), q.y.clamp(4., (screen.1 - q.h - 4.).max(4.)), q.w, q.h)
}
fn show(o: Id, at: Rect, over: Id, edge: u64) {
    let x = p(o); if x.win != 0 { close(o) } if x.ctl == 0 || over == 0 || v(over).win == 0 { return } let me = msg![Id; x.ctl, "view"]; if me == 0 { return }
    told(o, "popoverWillShow:", "NSPopoverWillShowNotification"); let from = v(over).win; let z = wants(o, me);
    let at = if at.w <= 0. && at.h <= 0. { bounds(over) } else { at }; let a = msg![Rect; from, "convertRectToScreen:", msg![Rect; over, "convertRect:toView:", at => Rect, 0 => Id] => Rect];
    let edge = if flipped(over) && edge % 2 == 1 { 4 - edge } else { edge }; let s = crate::screen::size(); let q = spot(a, z, edge, Two(s.0, s.1));
    let w = msg![Id; msg![Id; named("NSPanel").unwrap(), "alloc"], "initWithContentRect:styleMask:backing:defer:", q => Rect, 0x80 => u64, 2 => u64, false => bool]; x.win = w; x.over = over;
    msg![(); w, "setReleasedWhenClosed:", false => bool]; msg![(); w, "setLevel:", 101 => i64]; msg![(); w, "setHasShadow:", true => bool]; set_frame(me, r(0., 0., z.0, z.1)); msg![(); w, "setContentView:", me => Id]; msg![(); w, "setFrame:display:", q => Rect, true => bool];
    retain(o); OPEN.lock().unwrap().push(o); msg![(); w, "makeKeyAndOrderFront:", o => Id]; told(o, "popoverDidShow:", "NSPopoverDidShowNotification");
}
fn close(o: Id) { let x = p(o); if x.win == 0 { return } told(o, "popoverWillClose:", "NSPopoverWillCloseNotification"); let w = std::mem::take(&mut x.win); OPEN.lock().unwrap().retain(|q| *q != o); let none = msg![Id; msg![Id; named("NSView").unwrap(), "alloc"], "init"]; msg![(); w, "orderOut:", 0 => Id]; msg![(); w, "setContentView:", none => Id]; msg![(); w, "close"]; release(none); release(w);
    let back = if x.over != 0 { v(x.over).win } else { 0 }; if back != 0 && app().active { msg![(); back, "makeKeyWindow"] } told(o, "popoverDidClose:", "NSPopoverDidCloseNotification"); release(o) }
fn may(o: Id) -> bool { let d = p(o).delegate; d == 0 || !answers(d, sel("popoverShouldClose:")) || msg![bool; d, "popoverShouldClose:", o => Id] }
/// A press somewhere: those that go away by themselves do, unless it was in them or in one they opened.
pub fn pressed(w: Id) { let l = OPEN.lock().unwrap().clone(); let at = l.iter().position(|o| p(*o).win == w); for (i, o) in l.iter().enumerate().rev() { if at.is_some_and(|a| i <= a) { break } let x = p(*o); if x.way == 1 || x.way == 2 && x.over != 0 && v(x.over).win == w { if may(*o) { close(*o) } } } }
/// Another program came to the front.
pub fn left() { let l = OPEN.lock().unwrap().clone(); for o in l.into_iter().rev() { if p(o).way == 1 && may(o) { close(o) } } }
/// The Escape key. True if there was one to close.
pub fn escaped(w: Id) -> bool { let o = OPEN.lock().unwrap().iter().rev().copied().find(|o| p(*o).win == w && p(*o).way != 0); if let Some(o) = o && may(o) { close(o); return true } false }
pub fn begin() {
    class_with::<Pop>("NSPopover", "NSResponder", &[
        m!("init", |s| -> Id { s }), m!("showRelativeToRect:ofView:preferredEdge:", |s, q: Rect, o: Id, e: u64| -> () { show(s, q, o, e) }), m!("showRelativeToToolbarItem:", |s, i: Id| -> () { let w = app().key; if w != 0 { let c = msg![Id; w, "contentView"]; let b = bounds(c); show(s, r(b.w / 2., if flipped(c) { 0. } else { b.h }, 1., 1.), c, 1) } }),
        m!("close", |s| -> () { close(s) }), m!("performClose:", |s, o: Id| -> () { if may(s) { close(s) } }), m!("isShown", |s| -> bool { p(s).win != 0 }), m!("contentViewController", |s| -> Id { p(s).ctl }), m!("setContentViewController:", |s, c: Id| -> () { retain(c); let x = p(s); let was = std::mem::replace(&mut x.ctl, c); if x.win != 0 && c != 0 { msg![(); x.win, "setContentView:", msg![Id; c, "view"] => Id]; } if was != 0 { release(was) } }),
        m!("contentSize", |s| -> Two { let x = p(s); if x.size.0 > 0. || x.ctl == 0 { x.size } else { wants(s, msg![Id; x.ctl, "view"]) } }), m!("setContentSize:", |s, w: f64, h: f64| -> () { let x = p(s); x.size = Two(w, h); if x.win != 0 { let f = msg![Rect; x.win, "frame"]; msg![(); x.win, "setFrame:display:", r(f.x, f.y + f.h - h, w, h) => Rect, true => bool] } }),
        m!("behavior", |s| -> i64 { p(s).way }), m!("setBehavior:", |s, n: i64| -> () { p(s).way = n }), m!("animates", |s| -> bool { !p(s).still }), m!("setAnimates:", |s, y: bool| -> () { p(s).still = !y }), m!("delegate", |s| -> Id { p(s).delegate }), m!("setDelegate:", |s, d: Id| -> () { p(s).delegate = d }), m!("isDetached", |s| -> bool { false }),
        m!("setAppearance:", |s, a: Id| -> () {}), m!("appearance", |s| -> Id { 0 }), m!("effectiveAppearance", |s| -> Id { msg![Id; APP.load(std::sync::atomic::Ordering::Relaxed), "effectiveAppearance"] }), m!("positioningRect", |s| -> Rect { let o = p(s).over; if o == 0 { r(0., 0., 0., 0.) } else { bounds(o) } }), m!("setPositioningRect:", |s, q: Rect| -> () {}), m!("setHasFullSizeContent:", |s, y: bool| -> () {}), m!("hasFullSizeContent", |s| -> bool { false }), m!("setShouldHideAnchor:", |s, y: bool| -> () {}),
    ], &[]);
}
#[cfg(test)] mod tests { use super::*;
    #[test] fn a_popover_finds_room() { let s = Two(1000., 800.); assert_eq!(spot(r(500., 400., 40., 20.), Two(200., 100.), 1, s), r(420., 294., 200., 100.)); assert_eq!(spot(r(500., 50., 40., 20.), Two(200., 100.), 1, s).y, 76.); assert_eq!(spot(r(990., 400., 8., 20.), Two(200., 100.), 3, s).x, 796.); }
}
