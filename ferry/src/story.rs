//! Storyboards: files that hold several scenes, each a window or a part of one, and the ways between them.
use crate::{appkit::{inner::*, v}, base::*, geo::*, m, msg, nib, objc::*, path, system};
use std::collections::HashMap;
#[derive(Default)] pub struct Board { dir: String, bundle: Id, names: HashMap<String, String>, first: String, menu: String }
#[derive(Default)] struct Way { kind: String, id: String, to: String, action: String, when: String }
#[derive(Default)] struct Step { id: Id, from: Id, to: Id, kind: String }
const BOARD: usize = 51; const TABLE: usize = 52; const WAYS: usize = 53; const FROM: usize = 54; const BOX: usize = 55; const TABS: usize = 56; const TAB_OF: usize = 57;
fn bd<'a>(s: Id) -> &'a mut Board { own(s) }
fn get(c: Id, k: &str) -> Id { msg![Id; c, "decodeObjectForKey:", ns(k) => Id] }
fn word(c: Id, k: &str) -> String { let o = get(c, k); if o != 0 && is(o, "NSString") { text(o) } else { String::new() } }
/// The storyboard of a name, looked for in the languages a bundle has.
pub fn named_board(n: &str, bundle: Id) -> Option<Id> {
    let b = if bundle == 0 { system::main_bundle() } else { bundle }; let at = text(msg![Id; b, "resourcePath"]); let n = n.trim_end_matches(".storyboard");
    let dir = ["", "Base.lproj/", "en.lproj/", "English.lproj/", "en-US.lproj/", "en-GB.lproj/"].iter().map(|d| format!("{at}/{d}{n}.storyboardc")).find(|p| path::host(p).is_dir())?;
    let i = msg![Id; named("NSDictionary").unwrap(), "dictionaryWithContentsOfFile:", ns(format!("{dir}/Info.plist")) => Id]; if i == 0 { return None }
    let g = |k: &str| msg![Id; i, "objectForKey:", ns(k) => Id]; let t = |k: &str| { let o = g(k); if o == 0 { String::new() } else { text(o) } };
    let m = g("NSViewControllerIdentifiersToNibNames"); let names = if m == 0 { HashMap::new() } else { pairs(m).into_iter().map(|(k, x)| (text(k), text(x))).collect() };
    Some(put("NSStoryboard", Board { dir, bundle: b, names, first: t("NSStoryboardDesignatedEntryPointIdentifier"), menu: t("NSStoryboardMainMenu") }))
}
fn scene(s: Id, id: &str, maker: Id) -> Id {
    let b = bd(s); let Some(n) = b.names.get(id).cloned() else { wish(format!("scene {id}")); return 0 };
    let own = autorelease(new("NSObject")); let Some(d) = nib::file_in(&b.dir, &n) else { return 0 };
    let c = nib::load_scene(&d, own, b.bundle, s, vec![], maker).map_or(0, |r| r.1);
    if c != 0 && is(c, "NSWindowController") && msg![Id; c, "window"] != 0 { let w = msg![Id; c, "window"]; msg![(); w, "setWindowController:", c => Id]; msg![(); c, "windowDidLoad"] } c
}
/// What a program starts with when its windows are in a storyboard.
pub fn begin_main(n: &str, a: Id) {
    let Some(s) = named_board(n, 0) else { wish(format!("storyboard {n}")); return }; let b = bd(s);
    if !b.menu.is_empty() && let Some(d) = nib::file_in(&b.dir, &b.menu) { nib::load_scene(&d, a, b.bundle, s, vec![], 0); }
    if !b.first.is_empty() { let c = scene(s, &b.first.clone(), 0); if c != 0 { retain(c); appear(c) } }
}
fn appear(c: Id) { if answers(c, sel("showWindow:")) { msg![(); c, "showWindow:", 0 => Id] } else { let w = msg![Id; named("NSWindow").unwrap(), "windowWithContentViewController:", c => Id]; retain(w); msg![(); w, "center"]; msg![(); w, "makeKeyAndOrderFront:", 0 => Id] } }
/// A controller is being read from a scene.
fn read(s: Id, c: Id) -> Id {
    if !is(c, "NSKeyedUnarchiver") { return s }
    let n = word(c, "NSNibName"); if !n.is_empty() { own::<Three>(s).1 = retain(ns(n)) } let t = get(c, "NSTitle"); if t != 0 { msg![(); s, "setTitle:", t => Id] }
    let i = word(c, "NSStoryboardIdentifier"); if !i.is_empty() { msg![(); s, "setIdentifier:", ns(i) => Id] }
    let t = get(c, "NSExternalObjectsTableForViewLoading"); if t != 0 { set_assoc(s, TABLE, t, 1) } let w = get(c, "NSStoryboardSegueTemplates"); if w != 0 { set_assoc(s, WAYS, w, 1); for w in items(w) { set_assoc(w, FROM, s, 0) } }
    for k in ["NSSplitView", "NSTabView", "NSView"] { let o = get(c, k); if o != 0 && is(o, "NSView") { msg![(); s, "setView:", o => Id]; break } } s
}
/// The view of a controller that came out of a storyboard. False where it has another origin.
pub fn load_view(s: Id) -> bool {
    let b = get_assoc(s, BOARD); if b == 0 { return false } let n = msg![Id; s, "nibName"]; if n == 0 { return false } let Some(d) = nib::file_in(&bd(b).dir, &text(n)) else { return false };
    let t = get_assoc(s, TABLE); let t = if t == 0 { vec![] } else { pairs(t).into_iter().map(|(k, o)| (text(k), o)).collect() };
    nib::load_scene(&d, s, bd(b).bundle, b, t, 0); let w = get_assoc(s, WAYS); if w != 0 { for w in items(w) { if own::<Way>(w).when == "IBSegueTriggerViewDidLoad" { go(w, s) } } } true
}
fn go(w: Id, sender: Id) {
    let x = own::<Way>(w); let s = get_assoc(w, FROM); let b = { let b = get_assoc(w, BOARD); if b != 0 { b } else { get_assoc(s, BOARD) } }; if s == 0 || b == 0 { return }
    let id = if x.id.is_empty() { 0 } else { ns(x.id.clone()) }; if !x.when.starts_with("IB") && !msg![bool; s, "shouldPerformSegueWithIdentifier:sender:", id => Id, sender => Id] { return }
    let to = scene(b, &x.to, 0); if to == 0 { return } let g = put("NSStoryboardSegue", Step { id: retain(id), from: s, to: retain(to), kind: x.kind.clone() }); msg![(); s, "prepareForSegue:sender:", g => Id, sender => Id];
    if x.kind.contains("Embed") { msg![(); s, "addChildViewController:", to => Id]; let p = get_assoc(w, BOX); let o = msg![Id; to, "view"]; if p != 0 && o != 0 { v(o).auto = true; v(o).mask = 18; msg![(); o, "setFrame:", bounds(p) => Rect]; msg![(); p, "addSubview:", o => Id] } } else { msg![(); g, "perform"] } release(g);
}
fn tab_list(s: Id) -> Vec<Id> { let l = get_assoc(s, TABS); if l == 0 { vec![] } else { items(l) } }
fn set_tabs(s: Id, l: Vec<Id>) { let a = list(l.clone()); set_assoc(s, TABS, a, 1); if !msg![bool; s, "isViewLoaded"] { return } let t = msg![Id; s, "view"]; if !is(t, "NSTabView") { return } for o in items(msg![Id; t, "tabViewItems"]) { if !l.contains(&o) { msg![(); t, "removeTabViewItem:", o => Id] } } for o in l { if !items(msg![Id; t, "tabViewItems"]).contains(&o) { msg![(); t, "addTabViewItem:", o => Id] } } }
/// The view behind a tab: that of its controller, once it is wanted.
pub fn tab_view(i: Id) -> Id { let c = get_assoc(i, TAB_OF); if c == 0 { 0 } else { msg![Id; c, "view"] } }
pub fn begin() {
    extend("NSDictionary", &[m!("getObjects:andKeys:count:", |s, o: *mut Id, k: *mut Id, n: usize| -> () { for (i, (a, b)) in pairs(s).into_iter().take(n).enumerate() { unsafe { if !k.is_null() { *k.add(i) = a } if !o.is_null() { *o.add(i) = b } } } }), m!("getObjects:andKeys:", |s, o: *mut Id, k: *mut Id| -> () { for (i, (a, b)) in pairs(s).into_iter().enumerate() { unsafe { if !k.is_null() { *k.add(i) = a } if !o.is_null() { *o.add(i) = b } } } })], &[]);
    extend("NSUserDefaults", &[m!("objectIsForcedForKey:", |s, k: Id| -> bool { false }), m!("objectIsForcedForKey:inDomain:", |s, k: Id, d: Id| -> bool { false })], &[]);
    extend("NSApplication", &[m!("setDockMenu:", |s, o: Id| -> () { set_assoc(s, 60, o, 1) }), m!("setServicesProvider:", |s, o: Id| -> () { set_assoc(s, 61, o, 0) }), m!("servicesProvider", |s| -> Id { get_assoc(s, 61) })], &[]);
    if named("NSImageRep").is_none() { class("NSImageRep", "NSObject", &[], &[]); } extend("NSBitmapImageRep", &[m!("isKindOfClass:", |s, c: usize| -> bool { c != 0 && (Some(c) == named("NSImageRep") || kind_of(class_of(s), c)) })], &[]);
    extend("NSBundle", &[], &[m!("pathForResource:ofType:inDirectory:", |c, n: Id, t: Id, d: Id| -> Id { if n == 0 || d == 0 { return 0 } let p = format!("{}/{}{}", text(d), text(n), if t == 0 || text(t).is_empty() { String::new() } else { format!(".{}", text(t)) }); if path::host(&p).exists() { ns(p) } else { 0 } })]);
    extend("NSOperationQueue", &[m!("underlyingQueue", |s| -> Id { own::<(Id, Id)>(s).0 }), m!("operationCount", |s| -> u64 { 0 }), m!("operations", |s| -> Id { list(vec![]) }), m!("setSuspended:", |s, b: bool| -> () {}), m!("isSuspended", |s| -> bool { false }), m!("setName:", |s, n: Id| -> () { set_assoc(s, 62, n, 3) }), m!("name", |s| -> Id { get_assoc(s, 62) }), m!("setQualityOfService:", |s, q: i64| -> () {}), m!("qualityOfService", |s| -> i64 { -1 })], &[]);
    class("OS_os_log", "NSObject", &[], &[]); unsafe { LOG[0] = named("OS_os_log").unwrap() }
    class_with::<Board>("NSStoryboard", "NSObject", &[
        m!("instantiateInitialController", |s| -> Id { let n = bd(s).first.clone(); if n.is_empty() { 0 } else { scene(s, &n, 0) } }), m!("instantiateControllerWithIdentifier:", |s, n: Id| -> Id { scene(s, &text(n), 0) }),
        m!("instantiateInitialControllerWithCreator:", |s, k: Id| -> Id { let n = bd(s).first.clone(); if n.is_empty() { 0 } else { scene(s, &n, k) } }), m!("instantiateControllerWithIdentifier:creator:", |s, n: Id, k: Id| -> Id { scene(s, &text(n), k) }),
    ], &[m!("storyboardWithName:bundle:", |c, n: Id, b: Id| -> Id { named_board(&text(n), b).map_or(0, |o| autorelease(o)) }), m!("mainStoryboard", |c| -> Id { let n = system::fact("NSMainStoryboardFile"); if n.is_empty() { 0 } else { named_board(&n, 0).map_or(0, |o| autorelease(o)) } })]);
    class_with::<Way>("NSStoryboardSegueTemplate", "NSObject", &[
        m!("initWithCoder:", |s, c: Id| -> Id { *own::<Way>(s) = Way { kind: nib::kind_here(c), id: word(c, "NSIdentifier"), to: word(c, "NSDestinationControllerIdentifier"), action: word(c, "NSAction"), when: word(c, "NSTrigger") }; s }),
        m!("setController:", |s, o: Id| -> () { set_assoc(s, FROM, o, 0) }), m!("setStoryboard:", |s, o: Id| -> () { set_assoc(s, BOARD, o, 1) }), m!("setContainerView:", |s, o: Id| -> () { set_assoc(s, BOX, o, 0) }), m!("perform:", |s, o: Id| -> () { go(s, o) }),
    ], &[]);
    class_with::<Step>("NSStoryboardSegue", "NSObject", &[
        m!("initWithIdentifier:source:destination:", |s, i: Id, a: Id, b: Id| -> Id { *own::<Step>(s) = Step { id: retain(i), from: a, to: retain(b), kind: String::new() }; s }), m!("identifier", |s| -> Id { own::<Step>(s).id }), m!("sourceController", |s| -> Id { own::<Step>(s).from }), m!("destinationController", |s| -> Id { own::<Step>(s).to }),
        m!("perform", |s| -> () { let x = own::<Step>(s); let part = answers(x.to, sel("view")) && answers(x.from, sel("presentViewControllerAsSheet:")); match x.kind.as_str() { k if part && k.contains("Sheet") => msg![(); x.from, "presentViewControllerAsSheet:", x.to => Id], k if part && k.contains("Modal") => msg![(); x.from, "presentViewControllerAsModalWindow:", x.to => Id], _ => appear(x.to) } }),
    ], &[m!("segueWithIdentifier:source:destination:performHandler:", |c, i: Id, a: Id, b: Id, k: Id| -> Id { autorelease(put("NSStoryboardSegue", Step { id: retain(i), from: a, to: retain(b), kind: String::new() })) })]);
    let extra = [
        m!("storyboard", |s| -> Id { get_assoc(s, BOARD) }), m!("setStoryboard:", |s, b: Id| -> () { set_assoc(s, BOARD, b, 1) }), m!("prepareForSegue:sender:", |s, g: Id, o: Id| -> () {}), m!("shouldPerformSegueWithIdentifier:sender:", |s, i: Id, o: Id| -> bool { true }),
        m!("performSegueWithIdentifier:sender:", |s, i: Id, o: Id| -> () { let n = text(i); let w = get_assoc(s, WAYS); if w != 0 { for w in items(w) { if own::<Way>(w).id == n { go(w, o) } } } }),
    ];
    extend("NSViewController", &extra, &[]); extend("NSWindowController", &extra, &[]);
    extend("NSViewController", &[m!("initWithCoder:", |s, c: Id| -> Id { read(s, c) })], &[]);
    extend("NSWindowController", &[m!("initWithCoder:", |s, c: Id| -> Id { s }), m!("contentViewController", |s| -> Id { let w = msg![Id; s, "window"]; if w == 0 { 0 } else { msg![Id; w, "contentViewController"] } }), m!("setContentViewController:", |s, o: Id| -> () { let w = msg![Id; s, "window"]; if w != 0 { msg![(); w, "setContentViewController:", o => Id] } })], &[]);
    extend("NSSplitViewController", &[m!("setSplitViewItems:", |s, l: Id| -> () { for i in items(msg![Id; s, "splitViewItems"]) { msg![(); s, "removeSplitViewItem:", i => Id] } for i in items(l) { msg![(); s, "addSplitViewItem:", i => Id] } }), m!("insertSplitViewItem:atIndex:", |s, i: Id, n: i64| -> () { let mut l = items(msg![Id; s, "splitViewItems"]); l.insert((n.max(0) as usize).min(l.len()), i); msg![(); s, "setSplitViewItems:", list(l) => Id] })], &[]);
    extend("NSTabViewItem", &[m!("viewController", |s| -> Id { get_assoc(s, TAB_OF) }), m!("setViewController:", |s, c: Id| -> () { set_assoc(s, TAB_OF, c, 1); if c != 0 && text(msg![Id; s, "label"]).is_empty() { let t = msg![Id; c, "title"]; if t != 0 { msg![(); s, "setLabel:", t => Id] } } }), m!("image", |s| -> Id { get_assoc(s, 58) }), m!("setImage:", |s, i: Id| -> () { set_assoc(s, 58, i, 1) })],
        &[m!("tabViewItemWithViewController:", |c, o: Id| -> Id { let i = autorelease(msg![Id; msg![Id; c, "alloc"], "initWithIdentifier:", 0 => Id]); msg![(); i, "setViewController:", o => Id]; i })]);
    class("NSTabViewController", "NSViewController", &[
        m!("loadView", |s| -> () { let t = view_new("NSTabView", r(0., 0., 500., 320.)); msg![(); s, "setView:", t => Id]; set_tabs(s, tab_list(s)) }), m!("tabView", |s| -> Id { msg![Id; s, "view"] }), m!("setTabView:", |s, t: Id| -> () { msg![(); s, "setView:", t => Id] }),
        m!("tabViewItems", |s| -> Id { list(tab_list(s)) }), m!("setTabViewItems:", |s, l: Id| -> () { set_tabs(s, items(l)) }), m!("addTabViewItem:", |s, i: Id| -> () { let mut l = tab_list(s); l.push(i); set_tabs(s, l) }), m!("insertTabViewItem:atIndex:", |s, i: Id, n: i64| -> () { let mut l = tab_list(s); l.insert((n.max(0) as usize).min(l.len()), i); set_tabs(s, l) }), m!("removeTabViewItem:", |s, i: Id| -> () { let l = tab_list(s).into_iter().filter(|o| *o != i).collect(); set_tabs(s, l) }),
        m!("addChildViewController:", |s, c: Id| -> () { let i = msg![Id; named("NSTabViewItem").unwrap(), "tabViewItemWithViewController:", c => Id]; msg![(); s, "addTabViewItem:", i => Id] }), m!("childViewControllers", |s| -> Id { list(tab_list(s).into_iter().map(|i| get_assoc(i, TAB_OF)).filter(|c| *c != 0).collect()) }),
        m!("tabStyle", |s| -> i64 { get_assoc(s, 59) as i64 }), m!("setTabStyle:", |s, k: i64| -> () { set_assoc(s, 59, k as usize, 0) }), m!("transitionOptions", |s| -> u64 { 0 }), m!("setTransitionOptions:", |s, k: u64| -> () {}), m!("canPropagateSelectedChildViewControllerTitle", |s| -> bool { true }), m!("setCanPropagateSelectedChildViewControllerTitle:", |s, b: bool| -> () {}),
        m!("selectedTabViewItemIndex", |s| -> i64 { let t = msg![Id; s, "view"]; if is(t, "NSTabView") { v(t).state.max(0) } else { 0 } }), m!("setSelectedTabViewItemIndex:", |s, i: i64| -> () { let t = msg![Id; s, "view"]; if is(t, "NSTabView") { msg![(); t, "selectTabViewItemAtIndex:", i => i64] } }),
        m!("tabViewItemForViewController:", |s, c: Id| -> Id { tab_list(s).into_iter().find(|i| get_assoc(*i, TAB_OF) == c).unwrap_or(0) }), m!("tabView:willSelectTabViewItem:", |s, t: Id, i: Id| -> () {}), m!("tabView:didSelectTabViewItem:", |s, t: Id, i: Id| -> () {}), m!("tabView:shouldSelectTabViewItem:", |s, t: Id, i: Id| -> bool { true }),
    ], &[]);
}
/// The system's log. Nothing is written to it.
pub static mut LOG: [usize; 8] = [0; 8];
extern "sysv64" fn log_new() -> Id { static ONE: std::sync::OnceLock<Id> = std::sync::OnceLock::new(); retain(*ONE.get_or_init(|| new("OS_os_log"))) }
pub fn all() -> Vec<crate::c::T> { vec![crate::table! { "_os_log_create" => log_new }] }
