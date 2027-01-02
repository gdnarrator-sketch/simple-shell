//! The strip of tools under a window's title. It is a view of its own above the content, so that an app's own fields and buttons can lie in it.
use crate::appkit::inner::*;
use crate::{base::*, geo::*, gfx::Font, m, msg, objc::*, screen as scr, tool::{bar_of, fill_bar}};
use crate::appkit::{add, all_below, bounds, dirty, now_cx, remove, set_win, v, wn};
use std::sync::atomic::{AtomicBool, Ordering::*};
/// Something about some tools changed.
pub static STALE: AtomicBool = AtomicBool::new(false);
pub fn stale() { STALE.store(true, Relaxed); menus() }
const ITEM: usize = 60;
/// How high the strip of a window is.
pub(crate) fn height(w: Id) -> f64 { wn(w).strip_h }
/// The view that a place in a window belongs to.
pub(crate) fn root(w: Id, at: Two) -> Id { let x = wn(w); if x.strip != 0 && at.1 >= x.f.h { x.strip } else { x.content } }
fn named_like(t: &str, k: &str) -> bool { t.starts_with(k) }
pub(crate) fn fresh(w: Id) {
    if std::env::var_os("FERRY_WINS").is_some() { eprintln!("looking at {w:x}"); eprintln!("window {w:x} {} data {:x} toolbar {:x} title {:?}", name_of(w), unsafe { *((w + 8) as *const usize) }, wn(w).toolbar, wn(w).title) }
    let x = wn(w); let b = x.toolbar; let mut want = b != 0 && is(b, "NSToolbar") && !bar_of(b).hidden && x.ctl == 0 && x.style & 1 != 0 && !x.full;
    let items = if want { fill_bar(b); bar_of(b).items.clone() } else { vec![] }; want &= items.iter().any(|i| tool(*i));
    let was = x.strip_h;
    if !want { if x.strip == 0 { return } set_win(x.strip, 0); release(x.strip); x.strip = 0; x.strip_h = 0. }
    else {
        if x.strip == 0 { x.strip = view_new("FerryStrip", Rect::default()); set_win(x.strip, w) }
        let s = x.strip; for k in v(s).subs.clone() { remove(k) }
        let style = msg![i64; w, "toolbarStyle"]; let mode = bar_of(b).mode; let words = mode == 3 || mode != 2 && !matches!(style, 3 | 4) && items.iter().any(|i| tool(*i) && !text(msg![Id; *i, "label"]).is_empty());
        let h = if mode == 3 { 34. } else if words { 56. } else { 42. };
        let mut at = vec![]; let mut loose = 0; let f = Font::of(11., 0.);
        for i in &items {
            let id = text(msg![Id; *i, "itemIdentifier"]);
            if !tool(*i) { let n = if named_like(&id, "NSToolbarFlexible") { loose += 1; 0. } else if named_like(&id, "NSToolbarSeparator") { 9. } else { 24. }; at.push((0, n, named_like(&id, "NSToolbarFlexible"))); continue }
            if msg![bool; *i, "isHidden"] { continue }
            let o = view_new("FerryTool", Rect::default()); let held_ = msg![Id; *i, "view"]; set_assoc(o, ITEM, *i, 1); let t = if words { text(msg![Id; *i, "label"]) } else { String::new() }; v(o).s = t.clone(); v(o).kind = mode as i64; v(o).state = (!bar_of(b).pick.is_empty() && bar_of(b).pick == id) as i64;
            let mut n = if words { f.width(&t).ceil() + 12. } else { 0. };
            if held_ != 0 { let mut q = v(held_).f; if q.w <= 0. || q.h <= 0. || !v(held_).auto { let z = msg![Two; held_, "fittingSize"]; if z.0 > 0. { q.w = z.0 } if z.1 > 0. { q.h = z.1 } } let (lo, hi) = (msg![Two; *i, "minSize"], msg![Two; *i, "maxSize"]); if lo.0 > 0. { q.w = q.w.max(lo.0) } if hi.0 > 0. && hi.0 >= lo.0 { q.w = q.w.min(hi.0) } if lo.1 > 0. { q.h = q.h.max(lo.1) } q.h = q.h.min(h - 6.); n = n.max(q.w + 8.); v(held_).f.w = q.w; v(held_).f.h = q.h }
            else if mode != 3 { let m = msg![Id; *i, "image"]; n = n.max(if m != 0 { let z = own::<Img>(m).size; (z.0 * side(words) / z.1.max(1.)).min(64.) + 12. } else { 20. }) }
            v(o).f = r(0., 0., n, h); at.push((o, n, false)); release_later(o);
        }
        // room that is left goes to the stretching gaps, or around everything where a window only chooses between pages
        let gap = if words { 4. } else { 6. }; let whole: f64 = at.iter().map(|a| a.1).sum::<f64>() + gap * (at.len().max(1) - 1) as f64; let left = (x.f.w - 16. - whole).max(0.); let each = if loose > 0 { left / loose as f64 } else { 0. }; let mut p = if loose == 0 && style == 2 { 8. + left / 2. } else { 8. };
        for (o, n, stretch) in at { let n = if stretch { each } else { n }; if o != 0 { if p + n > x.f.w + 1. { break } v(o).f = r(p.round(), 0., n, h); let k = msg![Id; get_assoc(o, ITEM), "view"]; if k != 0 { let q = v(k).f; let low = if words { 20. } else { 0. }; let z = r(((n - q.w) / 2.).round(), (low + (h - low - q.h) / 2.).round(), q.w, q.h); v(k).auto = true; add(o, k, None); v(k).f = z } add(s, o, None) } p += n + gap }
        v(s).f = r(0., x.f.h, x.f.w, h); x.strip_h = h;
    }
    x.lay = true; x.dirty = true; if x.h != 0 && was != x.strip_h { scr::resize(x.h, x.f.w, x.f.h + x.strip_h); crate::appkit::least_size(w); place_back(w); menus() }
}
fn release_later(o: Id) { autorelease(o); }
fn side(words: bool) -> f64 { if words { 24. } else { 20. } }
pub(crate) fn tool(i: Id) -> bool { let t = text(msg![Id; i, "itemIdentifier"]); !(t.starts_with("NSToolbarFlexible") || t.starts_with("NSToolbarSpace") || t.starts_with("NSToolbarSeparator") || t.starts_with("NSToolbarSidebarTracking")) }
/// The window got another size.
pub(crate) fn sized(w: Id) { if wn(w).strip != 0 { fresh(w) } }
/// Now and then each tool is asked whether it can be used.
pub(crate) fn look() {
    let l = WINS.lock().unwrap().clone(); if STALE.swap(false, Relaxed) { for w in &l { fresh(*w) } } else { for w in &l { if wn(*w).strip != 0 && wn(*w).ctl != 0 { fresh(*w) } } }
    static LAST: std::sync::Mutex<f64> = std::sync::Mutex::new(0.); { let mut t = LAST.lock().unwrap(); if time() - *t < 0.25 { return } *t = time(); }
    for w in l { let s = wn(w).strip; if s == 0 || !wn(w).shown { continue } for o in v(s).subs.clone() { let i = get_assoc(o, ITEM); if i == 0 || msg![Id; i, "view"] != 0 { continue } let off = !can(w, i); if v(o).off != off { v(o).off = off; dirty(o) } } }
}
fn can(w: Id, i: Id) -> bool { let (q, t) = (msg![Sel; i, "action"], msg![Id; i, "target"]); if msg![bool; i, "autovalidates"] { let t = if t != 0 { t } else { let f = wn(w).first; let c = crate::appkit::chain(if f != 0 { f } else { wn(w).content }, q); if c != 0 { c } else if answers(app().delegate, q) { app().delegate } else { 0 } }; if q != 0 && t == 0 { return answers(APP.load(Relaxed), q) } if t != 0 && answers(t, sel("validateToolbarItem:")) { return msg![bool; t, "validateToolbarItem:", i => Id] } if t != 0 && answers(t, sel("validateUserInterfaceItem:")) { return msg![bool; t, "validateUserInterfaceItem:", i => Id] } } msg![bool; i, "isEnabled"] }
pub fn begin() {
    class("FerryStrip", "NSView", &[m!("drawRect:", |s, q: Rect| -> () { let b = bounds(s); now_cx().rect(r(b.x, b.y, b.w, 0.5), gray(0.14)) })], &[]);
    class("FerryTool", "NSView", &[
        m!("drawRect:", |s, q: Rect| -> () {
            let (x, c) = (v(s), now_cx()); let b = bounds(s); let i = get_assoc(s, ITEM); let chosen = x.state != 0; if chosen || x.press { c.round(r(b.x, b.y + 3., b.w, b.h - 6.), 8., gray(if x.press { 0.14 } else { 0.08 })) }
            let ink = if x.off { gray(0.3) } else if chosen { accent() } else { gray(0.75) }; let f = Font::of(if x.kind == 3 { 13. } else { 11. }, if chosen { 0.23 } else { 0. });
            if msg![Id; i, "view"] == 0 && x.kind != 3 { let p = msg![Id; i, "image"]; if p != 0 { let z = own::<Img>(p).size; let words = !x.s.is_empty() || b.h > 50.; let n = side(words); let w = (z.0 * n / z.1.max(1.)).min(64.); let low = if words { 20. } else { 0. }; draw_image(c, p, r((b.w - w) / 2., low + (b.h - low - n) / 2., w, n), Some(ink)) } }
            if !x.s.is_empty() { let t = x.s.clone(); draw_label(c, &t, &f, if x.kind == 3 { b } else { r(b.x, b.y + 5., b.w, 15.) }, 1, ink) }
        }),
        m!("mouseDown:", |s, e: Id| -> () { if !v(s).off { v(s).press = true; dirty(s) } }), m!("mouseUp:", |s, e: Id| -> () { if !std::mem::take(&mut v(s).press) { return } dirty(s); if !bounds(s).has(crate::appkit::to_win(s).back().at(own::<Event>(e).at)) { return } let i = get_assoc(s, ITEM); let (q, t) = (msg![Sel; i, "action"], msg![Id; i, "target"]); if msg![Id; i, "view"] == 0 { retain(i); act(q, t, i); release(i) } }),
        m!("toolTip", |s| -> Id { msg![Id; get_assoc(s, ITEM), "toolTip"] }),
    ], &[]);
    let _ = all_below;
}
