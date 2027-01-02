//! Gesture recognizers: clicks, drags and long presses that a view hears of without handling the mouse itself.
use crate::appkit::inner::*;
use crate::appkit::*;
use crate::base::*;
use crate::geo::*;
use crate::objc::*;
use crate::{m, msg};
use std::sync::Mutex;
struct Feel { target: Id, action: Sel, delegate: Id, on: bool, state: i64, view: Id, at: Two, from: Two, zero: Two, clicks: i64, mask: u64, hold: f64, since: f64, speed: Two, last: f64 }
impl Default for Feel { fn default() -> Feel { Feel { target: 0, action: 0, delegate: 0, on: true, state: 0, view: 0, at: Two(0., 0.), from: Two(0., 0.), zero: Two(0., 0.), clicks: 1, mask: 1, hold: 0.5, since: 0., speed: Two(0., 0.), last: 0. } } }
fn fe(s: Id) -> &'static mut Feel { own(s) }
static ALL: Mutex<Vec<(Id, Id)>> = Mutex::new(vec![]); // view, recognizer
fn of(v_: Id) -> Vec<Id> { ALL.lock().unwrap().iter().filter(|x| x.0 == v_).map(|x| x.1).collect() }
fn begins(g: Id) -> bool { let d = fe(g).delegate; if !msg![bool; g, "gestureRecognizerShouldBegin:", g => Id] { return false } d == 0 || !answers(d, sel("gestureRecognizerShouldBegin:")) || msg![bool; d, "gestureRecognizerShouldBegin:", g => Id] }
fn say(g: Id, state: i64) { fe(g).state = state; let (a, t) = (fe(g).action, fe(g).target); act(a, t, g); if state >= 3 { fe(g).state = 0 } }
fn way(g: Id, view: Id, d: Two) -> Two { if flipped(if view != 0 { view } else { fe(g).view }) { Two(d.0, -d.1) } else { d } }
/// The mouse did something over a view: those who wait for it there or further up hear of it.
pub(crate) fn felt(o: Id, e: Id) {
    if o == 0 || ALL.lock().unwrap().is_empty() { return } let d = own::<Event>(e).clone(); let busy = is(o, "NSControl") && !v(o).off && (is(o, "NSButton") || is(o, "NSSlider") || is(o, "NSTextField") && v(o).edit);
    let mut l = vec![]; let mut x = o; while x != 0 { if x == o || !busy { l.extend(of(x)) } x = v(x).sup }
    for g in l { let f = fe(g); if !f.on { continue } let now = time(); let bit = if matches!(d.kind, 3 | 4 | 7) { 2 } else { 1 };
        let (press, pan, click) = (is(g, "NSPressGestureRecognizer"), is(g, "NSPanGestureRecognizer"), is(g, "NSClickGestureRecognizer"));
        if !press && !pan && !click { f.at = d.at; perform(g, sel(match d.kind { 1 => "mouseDown:", 3 => "rightMouseDown:", 6 => "mouseDragged:", 7 => "rightMouseDragged:", 2 => "mouseUp:", _ => "rightMouseUp:" }), e, 0); continue }
        if f.mask & bit == 0 { continue } let was = f.at; f.at = d.at;
        match d.kind {
            1 | 3 => { f.from = d.at; f.zero = d.at; f.since = now; f.last = now; f.speed = Two(0., 0.); f.state = 0 }
            6 | 7 => { let t = (now - f.last).max(0.001); f.speed = Two((d.at.0 - was.0) / t, (d.at.1 - was.1) / t); f.last = now; if pan { if f.state == 0 && (d.at.0 - f.from.0).hypot(d.at.1 - f.from.1) > 3. { if begins(g) { say(g, 1) } } else if f.state > 0 { say(g, 2) } } }
            _ => { let still = (d.at.0 - f.from.0).hypot(d.at.1 - f.from.1) < 6.; if pan { if f.state > 0 { say(g, 3) } } else if click && still && d.clicks as i64 % f.clicks.max(1) == 0 && d.clicks > 0 { if begins(g) { say(g, 3) } } else if press && still && now - f.since >= f.hold && begins(g) { say(g, 1); say(g, 3) } }
        } }
}
pub fn begin() {
    class_with::<Feel>("NSGestureRecognizer", "NSObject", &[
        m!("initWithTarget:action:", |s, t: Id, q: Sel| -> Id { fe(s).target = t; fe(s).action = q; s }), m!("initWithCoder:", |s, c: Id| -> Id { s }), m!("target", |s| -> Id { fe(s).target }), m!("setTarget:", |s, t: Id| -> () { fe(s).target = t }), m!("action", |s| -> Sel { fe(s).action }), m!("setAction:", |s, q: Sel| -> () { fe(s).action = q }),
        m!("delegate", |s| -> Id { fe(s).delegate }), m!("setDelegate:", |s, o: Id| -> () { fe(s).delegate = o }), m!("isEnabled", |s| -> bool { fe(s).on }), m!("setEnabled:", |s, y: bool| -> () { fe(s).on = y }), m!("state", |s| -> i64 { fe(s).state }), m!("setState:", |s, n: i64| -> () { if n >= 1 && n <= 4 { say(s, n) } else { fe(s).state = 0 } }), m!("view", |s| -> Id { fe(s).view }),
        m!("locationInView:", |s, o: Id| -> Two { if o == 0 { fe(s).at } else { to_win(o).back().at(fe(s).at) } }), m!("gestureRecognizerShouldBegin:", |s, g: Id| -> bool { true }), m!("reset", |s| -> () { fe(s).state = 0 }), m!("setDelaysPrimaryMouseButtonEvents:", |s, y: bool| -> () {}), m!("setDelaysSecondaryMouseButtonEvents:", |s, y: bool| -> () {}), m!("setAllowedTouchTypes:", |s, n: u64| -> () {}),
        m!("mouseDown:", |s, e: Id| -> () {}), m!("mouseDragged:", |s, e: Id| -> () {}), m!("mouseUp:", |s, e: Id| -> () {}), m!("rightMouseDown:", |s, e: Id| -> () {}), m!("rightMouseDragged:", |s, e: Id| -> () {}), m!("rightMouseUp:", |s, e: Id| -> () {}),
    ], &[]);
    class("NSClickGestureRecognizer", "NSGestureRecognizer", &[m!("numberOfClicksRequired", |s| -> i64 { fe(s).clicks }), m!("setNumberOfClicksRequired:", |s, n: i64| -> () { fe(s).clicks = n }), m!("setNumberOfTouchesRequired:", |s, n: i64| -> () {}), m!("buttonMask", |s| -> u64 { fe(s).mask }), m!("setButtonMask:", |s, n: u64| -> () { fe(s).mask = n })], &[]);
    class("NSPressGestureRecognizer", "NSGestureRecognizer", &[m!("minimumPressDuration", |s| -> f64 { fe(s).hold }), m!("setMinimumPressDuration:", |s, n: f64| -> () { fe(s).hold = n }), m!("setAllowableMovement:", |s, n: f64| -> () {}), m!("setButtonMask:", |s, n: u64| -> () { fe(s).mask = n }), m!("setNumberOfTouchesRequired:", |s, n: i64| -> () {})], &[]);
    class("NSPanGestureRecognizer", "NSGestureRecognizer", &[m!("setButtonMask:", |s, n: u64| -> () { fe(s).mask = n }), m!("setNumberOfTouchesRequired:", |s, n: i64| -> () {}), m!("translationInView:", |s, o: Id| -> Two { let f = fe(s); way(s, o, Two(f.at.0 - f.zero.0, f.at.1 - f.zero.1)) }), m!("setTranslation:inView:", |s, p: Two, o: Id| -> () { let p = way(s, o, p); let f = fe(s); f.zero = Two(f.at.0 - p.0, f.at.1 - p.1) }), m!("velocityInView:", |s, o: Id| -> Two { way(s, o, fe(s).speed) })], &[]);
    class("NSMagnificationGestureRecognizer", "NSGestureRecognizer", &[m!("magnification", |s| -> f64 { 0. }), m!("setMagnification:", |s, n: f64| -> () {})], &[]);
    class("NSRotationGestureRecognizer", "NSGestureRecognizer", &[m!("rotation", |s| -> f64 { 0. }), m!("setRotation:", |s, n: f64| -> () {}), m!("rotationInDegrees", |s| -> f64 { 0. }), m!("setRotationInDegrees:", |s, n: f64| -> () {})], &[]);
    extend("NSView", &[m!("addGestureRecognizer:", |s, g: Id| -> () { if g == 0 { return } retain(g); fe(g).view = s; ALL.lock().unwrap().push((s, g)) }), m!("removeGestureRecognizer:", |s, g: Id| -> () { let n = { let mut l = ALL.lock().unwrap(); let n = l.len(); l.retain(|x| *x != (s, g)); n - l.len() }; for _ in 0..n { fe(g).view = 0; release(g) } }), m!("gestureRecognizers", |s| -> Id { list(of(s)) }), m!("setGestureRecognizers:", |s, l: Id| -> () { for g in of(s) { msg![(); s, "removeGestureRecognizer:", g => Id] } for g in items(l).to_vec() { msg![(); s, "addGestureRecognizer:", g => Id] } })], &[]);
}
/// A view that goes takes its recognizers along.
pub(crate) fn gone(s: Id) { let l: Vec<Id> = { let mut a = ALL.lock().unwrap(); if a.is_empty() { return } let l = a.iter().filter(|x| x.0 == s).map(|x| x.1).collect(); a.retain(|x| x.0 != s); l }; for g in l { fe(g).view = 0; release(g) } }
