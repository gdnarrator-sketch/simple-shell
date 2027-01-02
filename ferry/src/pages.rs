//! Controllers that hold other controllers, and the size they wish for.
use crate::{appkit::v, base::*, geo::*, m, msg, objc::*};
const KIDS: usize = 41; const ABOVE: usize = 42; const WISH: usize = 43; const SHOWS: usize = 44;
fn kids(s: Id) -> Vec<Id> { items(get_assoc(s, KIDS)) }
fn set_kids(s: Id, l: Vec<Id>) { for k in kids(s) { if !l.contains(&k) { set_assoc(k, ABOVE, 0, 0) } } for k in &l { set_assoc(*k, ABOVE, s, 0) } let a = list(l); set_assoc(s, KIDS, a, 1) }
pub fn wish_size(s: Id) -> Option<Two> { let o = get_assoc(s, WISH); (o != 0).then(|| *own::<Two>(o)).filter(|t| t.0 > 0. && t.1 > 0.) }
pub fn begin() {
    extend("NSObject", &[m!("infoForBinding:", |s, n: Id| -> Id { 0 })], &[m!("exposeBinding:", |c, n: Id| -> () {})]);
    class_with::<Two>("FerrySize", "NSObject", &[], &[]);
    extend("NSViewController", &[
        m!("init", |s| -> Id { msg![Id; s, "initWithNibName:bundle:", 0 => Id, 0 => Id] }),
        m!("childViewControllers", |s| -> Id { let a = get_assoc(s, KIDS); if a == 0 { list(vec![]) } else { a } }), m!("parentViewController", |s| -> Id { get_assoc(s, ABOVE) }),
        m!("setChildViewControllers:", |s, a: Id| -> () { set_kids(s, items(a)) }), m!("addChildViewController:", |s, c: Id| -> () { let mut l = kids(s); l.push(c); set_kids(s, l) }),
        m!("insertChildViewController:atIndex:", |s, c: Id, i: usize| -> () { let mut l = kids(s); let n = l.len(); l.insert(i.min(n), c); set_kids(s, l) }),
        m!("removeChildViewControllerAtIndex:", |s, i: usize| -> () { let mut l = kids(s); if i < l.len() { l.remove(i); set_kids(s, l) } }),
        m!("removeFromParentViewController", |s| -> () { let p = get_assoc(s, ABOVE); if p != 0 { let l = kids(p).into_iter().filter(|k| *k != s).collect(); set_kids(p, l) } }),
        m!("preferredContentSize", |s| -> Two { wish_size(s).unwrap_or_default() }),
        m!("setPreferredContentSize:", |s, t: Two| -> () { if wish_size(s) == Some(t) { return } let o = put("FerrySize", t); set_assoc(s, WISH, o, 1); /* the view wants that much room too */ if msg![bool; s, "isViewLoaded"] { set_assoc(msg![Id; s, "view"], WISH, o, 1) } release(o); let p = get_assoc(s, ABOVE); if p != 0 { msg![(); p, "preferredContentSizeDidChangeForViewController:", s => Id] } if t.0 <= 0. || t.1 <= 0. || !msg![bool; s, "isViewLoaded"] { return } let w = msg![Id; msg![Id; s, "view"], "window"]; if w != 0 && msg![Id; w, "contentViewController"] == s { msg![(); w, "setContentSize:", t.0 => f64, t.1 => f64] } }),
        m!("preferredContentSizeDidChangeForViewController:", |s, c: Id| -> () {}), m!("updateViewConstraints", |s| -> () {}),
        m!("transitionFromViewController:toViewController:options:completionHandler:", |s, a: Id, b: Id, o: u64, done: Id| -> () {
            let (x, y) = (msg![Id; a, "view"], msg![Id; b, "view"]); let up = msg![Id; x, "superview"]; let f = v(x).f; retain(x); msg![(); a, "viewWillDisappear"]; msg![(); b, "viewWillAppear"];
            if v(y).f.w <= 0. { msg![(); y, "setFrame:", f => Rect] } if up != 0 { msg![(); up, "addSubview:", y => Id] } msg![(); x, "removeFromSuperview"]; msg![(); a, "viewDidDisappear"]; msg![(); b, "viewDidAppear"]; release(x); call(done, 0, 0, 0); }),
        m!("representedObject", |s| -> Id { get_assoc(s, 45) }), m!("setRepresentedObject:", |s, o: Id| -> () { set_assoc(s, 45, o, 1) }),
        m!("identifier", |s| -> Id { get_assoc(s, 46) }), m!("setIdentifier:", |s, o: Id| -> () { set_assoc(s, 46, o, 3) }),
        m!("viewIfLoaded", |s| -> Id { if msg![bool; s, "isViewLoaded"] { msg![Id; s, "view"] } else { 0 } }),
        m!("presentedViewControllers", |s| -> Id { let w = get_assoc(s, SHOWS); list(if w == 0 { vec![] } else { vec![msg![Id; w, "contentViewController"]] }) }), m!("presentingViewController", |s| -> Id { get_assoc(s, 47) }),
        m!("presentViewControllerAsSheet:", |s, c: Id| -> () { show(s, c, true) }), m!("presentViewControllerAsModalWindow:", |s, c: Id| -> () { show(s, c, false) }),
        m!("dismissViewController:", |s, c: Id| -> () { close(s) }), m!("dismissController:", |s, c: Id| -> () { let p = get_assoc(s, 47); if p != 0 { msg![(); p, "dismissViewController:", s => Id] } else { let w = msg![Id; msg![Id; s, "view"], "window"]; msg![(); w, "close"] } }),
    ], &[]);
}
fn show(s: Id, c: Id, sheet: bool) { let w = msg![Id; named("NSWindow").unwrap(), "windowWithContentViewController:", c => Id]; set_assoc(s, SHOWS, w, 1); set_assoc(c, 47, s, 0); let up = msg![Id; msg![Id; s, "view"], "window"]; if sheet && up != 0 { msg![(); up, "beginSheet:completionHandler:", w => Id, 0 => Id] } else { msg![(); w, "makeKeyAndOrderFront:", 0 => Id] } }
fn close(s: Id) { let w = get_assoc(s, SHOWS); if w == 0 { return } let up = msg![Id; w, "sheetParent"]; if up != 0 { msg![(); up, "endSheet:", w => Id] } else { msg![(); w, "close"] } set_assoc(s, SHOWS, 0, 1) }
