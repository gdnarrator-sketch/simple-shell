//! What is copied and what is dragged: NSPasteboard and Carbon's Pasteboard on top of Windows' clipboard, files dropped on a window, and dragging inside an app.
use crate::appkit::inner::*;
use crate::base::*;
use crate::c::T;
use crate::geo::*;
use crate::objc::*;
use crate::screen as sc;
use crate::system::{file_url, url_file};
use crate::{m, msg, path, run, table};
use std::sync::{Mutex, atomic::Ordering::*};

const TEXT: &str = "public.utf8-plain-text"; const WIDE: &str = "public.utf16-plain-text"; const FILE: &str = "public.file-url"; const PNG: &str = "public.png"; const TIFF: &str = "public.tiff"; const NAMES: &str = "NSFilenamesPboardType"; const GENERAL: &str = "Apple CFPasteboard general";
/// The same kind under its older names.
fn kind(t: &str) -> &str {
    match t {
        "NSStringPboardType" | "public.text" | "public.plain-text" | "com.apple.traditional-mac-plain-text" | "NSPasteboardTypeString" | "CorePasteboardFlavorType 0x54455854" => TEXT, "public.utf16-external-plain-text" | "CorePasteboardFlavorType 0x75743136" => WIDE,
        "NSURLPboardType" | "Apple URL pasteboard type" => "public.url", "NSTIFFPboardType" | "NeXT TIFF v4.0 pasteboard type" => TIFF, "Apple PNG pasteboard type" => PNG, "NSRTFPboardType" | "NeXT Rich Text Format v1.0 pasteboard type" | "NSPasteboardTypeRTF" => "public.rtf",
        "NSHTMLPboardType" | "Apple HTML pasteboard type" => "public.html", "NSPDFPboardType" | "Apple PDF pasteboard type" => "com.adobe.pdf", "CorePasteboardFlavorType 0x6675726C" => FILE, t => t,
    }
}
enum Val { Data(Vec<u8>), Thing(Id), Ask }
#[derive(Default)] struct Piece { who: usize, has: Vec<(String, Val)>, giver: Id }
#[derive(Default)] struct Board { name: String, items: Vec<Id>, owner: Id, count: i64, keeper: (usize, usize), seen: u32, dirty: bool, mine: bool, told: i64 }
static BOARDS: Mutex<Vec<(String, Id)>> = Mutex::new(vec![]);
fn bd<'a>(b: Id) -> &'a mut Board { own(b) }
fn pc<'a>(i: Id) -> &'a mut Piece { own(i) }
fn board(n: &str) -> Id {
    let n = match n { "com.apple.pasteboard.clipboard" | "NSGeneralPboard" => GENERAL, "NSDragPboard" | "NSPasteboardNameDrag" | "com.apple.pasteboard.drag" => "Apple CFPasteboard drag", n => n };
    if let Some(b) = BOARDS.lock().unwrap().iter().find(|b| b.0 == n) { return b.1 }
    let b = put("NSPasteboard", Board { name: n.into(), ..Default::default() }); BOARDS.lock().unwrap().push((n.into(), b)); b
}
fn lone() -> Id { use std::sync::atomic::AtomicUsize; static N: AtomicUsize = AtomicUsize::new(1); board(&format!("ferry.{}.{}", std::process::id(), N.fetch_add(1, Relaxed))) }
/// What another program copied since the last look.
fn fresh(b: Id) -> &'static mut Board {
    let x = bd(b); if x.name != GENERAL || x.dirty { return x } let n = sc::clip_count(); if n == x.seen && x.count != 0 { return x }
    x.seen = n; x.count += 1; x.owner = 0; x.mine = false; clear(x); let (t, p, f) = sc::clip_all();
    for f in f { x.items.push(piece(vec![(FILE, url_bytes(&f))])) }
    if x.items.is_empty() { let mut h = vec![]; if let Some(t) = t { h.push((TEXT, t.into_bytes())) } if let Some(p) = p { h.push((PNG, p)) } if !h.is_empty() { x.items.push(piece(h)) } }
    x
}
fn url_bytes(mac: &str) -> Vec<u8> { text(file_url(mac)).into_bytes() }
fn piece(h: Vec<(&str, Vec<u8>)>) -> Id { put("NSPasteboardItem", Piece { who: 1, has: h.into_iter().map(|(k, v)| (k.to_string(), Val::Data(v))).collect(), giver: 0 }) }
fn clear(x: &mut Board) { for i in x.items.drain(..) { release(i) } }
fn wipe(b: Id) -> i64 { let x = fresh(b); clear(x); x.owner = 0; x.mine = true; x.count += 1; changed(b); x.count }
/// Windows hears of it at the end of this round, when everything is in place.
fn changed(b: Id) {
    let x = bd(b); if x.name != GENERAL || std::mem::replace(&mut x.dirty, true) { return }
    run::later(Box::new(move || {
        let f: Vec<String> = files(b).iter().map(|f| path::host(f).to_string_lossy().into_owned()).collect(); let t = all_text(b); let p = bd(b).items.clone().into_iter().find_map(|i| bytes(b, i, PNG).or_else(|| bytes(b, i, TIFF))).and_then(|d| image_of(&d));
        sc::set_clip_all(t.as_deref(), p, &f); let x = bd(b); x.seen = sc::clip_count(); x.dirty = false;
    }))
}
fn all_text(b: Id) -> Option<String> { let l: Vec<String> = bd(b).items.clone().into_iter().filter_map(|i| words(b, i)).collect(); (!l.is_empty()).then(|| l.join("\n")) }
fn words(b: Id, i: Id) -> Option<String> { bytes(b, i, TEXT).map(|d| String::from_utf8_lossy(&d).into_owned()) }
/// What a piece holds under a name, asked of who promised it if it isn't there yet.
fn value(b: Id, i: Id, t: &str) -> Option<&'static Val> {
    let at = |k: &str| pc(i).has.iter().position(|h| h.0 == k); let mut n = at(t).or_else(|| pc(i).has.iter().position(|h| kind(&h.0) == kind(t)))?;
    if matches!(pc(i).has[n].1, Val::Ask) {
        let name = pc(i).has[n].0.clone(); let (g, who) = (pc(i).giver, pc(i).who); let x = bd(b);
        if g != 0 { msg![(); g, "pasteboard:item:provideDataForType:", b => Id, i => Id, ns(name.clone()) => Id] } else if x.keeper.0 != 0 { let f: extern "sysv64" fn(Id, usize, Id, usize) -> i32 = unsafe { std::mem::transmute(x.keeper.0) }; f(b, who, ns(name.clone()), x.keeper.1); } else if x.owner != 0 { msg![(); x.owner, "pasteboard:provideDataForType:", b => Id, ns(name.clone()) => Id] }
        n = at(&name)?; if matches!(pc(i).has[n].1, Val::Ask) { pc(i).has.remove(n); return None }
    }
    pc(i).has.get(n).map(|h| &h.1)
}
fn plain(v: &Val) -> Vec<u8> { match v { Val::Data(d) => d.clone(), Val::Thing(o) if is(*o, "NSString") => text(*o).into_bytes(), Val::Thing(o) if is(*o, "NSData") => raw(*o), Val::Thing(o) => crate::system::plist::write(*o).into_bytes(), Val::Ask => vec![] } }
fn bytes(b: Id, i: Id, t: &str) -> Option<Vec<u8>> {
    if let Some(v) = value(b, i, t) { return Some(plain(v)) }
    match kind(t) {
        WIDE => value(b, i, TEXT).map(|v| { let s = String::from_utf8_lossy(&plain(v)).into_owned(); let mut o = if t.contains("external") { vec![0xff, 0xfe] } else { vec![] }; o.extend(s.encode_utf16().flat_map(u16::to_le_bytes)); o }),
        TEXT => value(b, i, WIDE).map(|v| { let d = plain(v); let big = d.starts_with(&[0xfe, 0xff]); let u: Vec<u16> = d.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).filter(|c| *c != 0xfeff).collect(); String::from_utf16_lossy(&u).into_bytes() }),
        TIFF => value(b, i, PNG).map(plain), PNG => value(b, i, TIFF).map(plain), "public.url" => value(b, i, FILE).map(plain), _ => None,
    }
}
/// The files on a board, as paths of a Mac.
fn files(b: Id) -> Vec<String> {
    let mut l = vec![]; for i in bd(b).items.clone() { if let Some(u) = value(b, i, FILE).map(plain) { l.push(url_file(crate::system::url(String::from_utf8_lossy(&u).trim_end_matches('\0').to_string()))) } else if let Some(Val::Thing(a)) = value(b, i, NAMES) { l.extend(items_of(*a).into_iter().map(text)) } else if let Some(Val::Data(d)) = value(b, i, NAMES) { l.extend(items_of(crate::system::plist::read(d)).into_iter().map(text)) } }
    l
}
fn items_of(a: Id) -> Vec<Id> { if is(a, "NSArray") { items(a) } else { vec![] } }
fn names(b: Id, i: Id) -> Vec<String> { let mut l: Vec<String> = vec![]; for (k, _) in &pc(i).has { if !l.contains(k) { l.push(k.clone()) } } let has = |l: &Vec<String>, t: &str| l.iter().any(|k| kind(k) == t); let _ = b; if has(&l, TEXT) { for t in [TEXT, "NSStringPboardType"] { if !l.iter().any(|k| k == t) { l.push(t.into()) } } } if has(&l, PNG) && !has(&l, TIFF) { l.push(TIFF.into()) } l }
fn kinds_on(b: Id) -> Vec<String> { let mut l: Vec<String> = vec![]; for i in fresh(b).items.clone() { for k in names(b, i) { if !l.contains(&k) { l.push(k) } } } if l.iter().any(|k| k == FILE) && !l.iter().any(|k| k == NAMES) { l.push(NAMES.into()) } l }
fn given(i: Id, t: &str, v: Val) { let x = pc(i); let k = x.has.iter().position(|h| h.0 == t); match k { Some(n) => { if let Val::Thing(o) = std::mem::replace(&mut x.has[n].1, v) { release(o) } } None => x.has.push((t.into(), v)) } }
fn first_piece(b: Id) -> Id { let x = bd(b); if x.items.is_empty() { x.items.push(put("NSPasteboardItem", Piece { who: 1, ..Default::default() })) } x.items[0] }
fn hold(o: Id) -> Val { if is(o, "NSData") { Val::Data(raw(o)) } else if is(o, "NSString") { Val::Data(text(o).into_bytes()) } else { Val::Thing(retain(o)) } }
/// As a thing: a text, a list, a dictionary.
fn thing(b: Id, i: Id, t: &str) -> Id {
    match value(b, i, t) { Some(Val::Thing(o)) => *o, Some(v) => { let d = plain(v); if matches!(kind(t), TEXT | FILE | "public.url" | "public.html") { ns(String::from_utf8_lossy(&d).into_owned()) } else if d.starts_with(b"bplist") || d.starts_with(b"<?xml") { crate::system::plist::read(&d) } else { data(d) } } None => bytes(b, i, t).map_or(0, data) }
}
/// Something a program hands over to be copied or dragged, as a piece.
fn packed(b: Id, o: Id) -> Id {
    if is(o, "NSPasteboardItem") { return retain(o) }
    let p = put("NSPasteboardItem", Piece { who: 1, ..Default::default() });
    if answers(o, sel("writableTypesForPasteboard:")) { for t in items(msg![Id; o, "writableTypesForPasteboard:", b => Id]) { let v = msg![Id; o, "pasteboardPropertyListForType:", t => Id]; if v != 0 { given(p, &text(t), hold(v)) } } }
    else if is(o, "NSURL") { let t = text(o); if t.starts_with("file:") { given(p, FILE, Val::Data(t.into_bytes())) } else { given(p, "public.url", Val::Data(t.clone().into_bytes())); given(p, TEXT, Val::Data(t.into_bytes())) } }
    else if is(o, "NSImage") { let d = raw(msg![Id; o, "TIFFRepresentation"]); given(p, TIFF, Val::Data(d)) }
    else if is(o, "NSString") || is(o, "NSAttributedString") { given(p, TEXT, Val::Data(text(if is(o, "NSString") { o } else { msg![Id; o, "string"] }).into_bytes())) }
    else if is(o, "NSColor") { given(p, "com.apple.cocoa.pasteboard.color", Val::Thing(retain(o))) }
    p
}
fn read_as(b: Id, i: Id, c: Id, only_files: bool) -> Id {
    let is_c = |n: &str| named(n).is_some_and(|k| c == k); let file = || value(b, i, FILE).map(|v| String::from_utf8_lossy(&plain(v)).into_owned());
    if answers(c, sel("readableTypesForPasteboard:")) && !["NSString", "NSURL", "NSImage", "NSColor", "NSAttributedString", "NSPasteboardItem"].iter().any(|n| is_c(n)) {
        for t in items(msg![Id; c, "readableTypesForPasteboard:", b => Id]) { let t = text(t); if value(b, i, &t).is_none() { continue } let how = if answers(c, sel("readingOptionsForType:pasteboard:")) { msg![u64; c, "readingOptionsForType:pasteboard:", ns(t.clone()) => Id, b => Id] } else { 0 };
            let v = match how { 1 => ns(String::from_utf8_lossy(&bytes(b, i, &t).unwrap_or_default()).into_owned()), 2 => thing(b, i, &t), _ => bytes(b, i, &t).map_or(0, data) }; let o = msg![Id; c, "alloc"]; let o = msg![Id; o, "initWithPasteboardPropertyList:ofType:", v => Id, ns(t) => Id]; if o != 0 { return autorelease(o) } }
        return 0
    }
    if is_c("NSPasteboardItem") { return i } if is_c("NSURL") { return if let Some(f) = file() { crate::system::url(f) } else if only_files { 0 } else { value(b, i, "public.url").map_or(0, |v| crate::system::url(String::from_utf8_lossy(&plain(v)).into_owned())) } }
    if is_c("NSString") { return words(b, i).or_else(file).map_or(0, ns) } if is_c("NSAttributedString") { return words(b, i).map_or(0, |t| { let o = msg![Id; c, "alloc"]; autorelease(msg![Id; o, "initWithString:", ns(t) => Id]) }) }
    if is_c("NSImage") { let d = bytes(b, i, TIFF).or_else(|| file().and_then(|f| { let p = url_file(crate::system::url(f)); let e = p.rsplit('.').next()?.to_lowercase(); matches!(e.as_str(), "png" | "jpg" | "jpeg" | "tif" | "tiff" | "gif" | "icns").then(|| std::fs::read(path::host(&p)).ok())? })); return d.map_or(0, |d| { let o = msg![Id; c, "alloc"]; autorelease(msg![Id; o, "initWithData:", data(d) => Id]) }) }
    if is_c("NSColor") { if let Some(Val::Thing(o)) = value(b, i, "com.apple.cocoa.pasteboard.color") { return *o } }
    0
}
fn read_all(b: Id, a: Id, o: Id) -> Vec<Id> { let only = o != 0 && items(msg![Id; o, "allKeys"]).into_iter().any(|k| text(k).contains("FileURLsOnly") && { let v = msg![Id; o, "objectForKey:", k => Id]; v != 0 && msg![bool; v, "boolValue"] }); let c = items(a); fresh(b).items.clone().into_iter().filter_map(|i| c.iter().map(|c| read_as(b, i, *c, only)).find(|o| *o != 0)).collect() }
fn offered(b: Id, t: &str) -> bool { kinds_on(b).iter().any(|k| k == t || kind(k) == kind(t)) }

// ---- dragging
#[derive(Default, Clone)] struct Drag { board: Id, at: Two, win: Id, mask: u64, source: Id, n: i64, image: Id }
static WANTS: Mutex<Vec<(Id, Vec<String>)>> = Mutex::new(vec![]);
pub fn register(o: Id, t: Vec<String>) { let mut w = WANTS.lock().unwrap(); w.retain(|x| x.0 != o); if !t.is_empty() { w.push((o, t)) } }
pub fn registered(o: Id) -> Vec<String> { WANTS.lock().unwrap().iter().find(|w| w.0 == o).map_or(vec![], |w| w.1.clone()) }
fn takes(o: Id, have: &[String]) -> bool { registered(o).iter().any(|t| have.iter().any(|h| kind(h) == kind(t)) || have.iter().any(|h| h == FILE) && matches!(t.as_str(), "public.item" | "public.data" | "public.content" | "public.url" | "NSURLPboardType")) }
/// Who in a window takes what is over it.
fn goal(w: Id, p: Two, have: &[String]) -> Id {
    let c = wn(w).content; let mut o = if c != 0 { msg![Id; c, "hitTest:", p => Two] } else { 0 }; if o == 0 { o = c }
    while o != 0 { if takes(o, have) { return o } o = v(o).sup } if !takes(w, have) { return 0 }
    if answers(w, sel("performDragOperation:")) || answers(w, sel("draggingEntered:")) { return w } let d = wn(w).delegate; if d != 0 && (answers(d, sel("performDragOperation:")) || answers(d, sel("draggingEntered:"))) { d } else { 0 }
}
struct Over { who: Id, op: u64 }
fn over(x: &mut Over, who: Id, i: Id) {
    if who != x.who { if x.who != 0 && answers(x.who, sel("draggingExited:")) { msg![(); x.who, "draggingExited:", i => Id] } x.who = who; x.op = 0; if who != 0 && answers(who, sel("draggingEntered:")) { x.op = msg![u64; who, "draggingEntered:", i => Id] } }
    if who != 0 && answers(who, sel("draggingUpdated:")) { x.op = msg![u64; who, "draggingUpdated:", i => Id] }
}
fn drop_(x: &Over, i: Id) -> bool {
    let w = x.who; if w == 0 { return false } if x.op == 0 { if answers(w, sel("draggingExited:")) { msg![(); w, "draggingExited:", i => Id] } return false }
    if answers(w, sel("prepareForDragOperation:")) && !msg![bool; w, "prepareForDragOperation:", i => Id] { return false }
    let y = answers(w, sel("performDragOperation:")) && msg![bool; w, "performDragOperation:", i => Id]; if y && answers(w, sel("concludeDragOperation:")) { msg![(); w, "concludeDragOperation:", i => Id] } if answers(w, sel("draggingEnded:")) { msg![(); w, "draggingEnded:", i => Id] } y
}
fn info_(d: Drag) -> Id { use std::sync::atomic::AtomicI64; static N: AtomicI64 = AtomicI64::new(1); autorelease(put("__NSDraggingInfo", Drag { n: N.fetch_add(1, Relaxed), ..d })) }
/// Files that were let go over a window. Says whether somebody took them.
pub fn dropped(w: Id, l: &[String], p: Two) -> bool {
    if w == 0 { return false } let b = board("NSDragPboard"); let x = bd(b); clear(x); x.owner = 0; x.keeper = (0, 0); x.count += 1; for f in l { x.items.push(piece(vec![(FILE, url_bytes(f))])) } let have = kinds_on(b);
    let who = goal(w, p, &have); if who == 0 { return false } let i = info_(Drag { board: b, at: p, win: w, mask: 1 | 2 | 4 | 16, ..Default::default() }); let mut o = Over { who: 0, op: 0 }; over(&mut o, who, i); drop_(&o, i)
}
fn mouse() -> Two { let p = sc::mouse(); Two(p.0, sc::size().1 - p.1) }
fn answers_to(s: Id, n: &str) -> bool { s != 0 && answers(s, sel(n)) }
/// A drag inside the app, until the button is let go.
fn drag(b: Id, source: Id, view: Id, session: Id) -> u64 {
    let have = kinds_on(b); let mask = if answers_to(source, "draggingSession:sourceOperationMaskForDraggingContext:") { msg![u64; source, "draggingSession:sourceOperationMaskForDraggingContext:", session => Id, 1 => i64] } else if answers_to(source, "draggingSourceOperationMaskForLocal:") { msg![u64; source, "draggingSourceOperationMaskForLocal:", true => bool] } else { !0 };
    if answers_to(source, "draggingSession:willBeginAtPoint:") { msg![(); source, "draggingSession:willBeginAtPoint:", session => Id, mouse() => Two] }
    let i = info_(Drag { board: b, mask, source, ..Default::default() }); let mut o = Over { who: 0, op: 0 }; let mut done = 0; let _ = view;
    loop {
        let e = next_event(1 << 2 | 1 << 6 | 1 << 10, 1e12, true); let k = if e == 0 { 2 } else { own::<Event>(e).kind }; if k == 10 { if own::<Event>(e).code == 53 { if o.who != 0 && answers(o.who, sel("draggingExited:")) { msg![(); o.who, "draggingExited:", i => Id] } break } continue }
        let p = mouse(); let first = app().key; let mut l = app_windows(); l.sort_by_key(|w| *w != first); let w = l.into_iter().find(|w| wn(*w).shown && wn(*w).f.has(p)).unwrap_or(0);
        let d = own::<Drag>(i); d.win = w; if w != 0 { let f = wn(w).f; d.at = Two(p.0 - f.x, p.1 - f.y); let a = d.at; let who = goal(w, a, &have); over(&mut o, who, i) } else { over(&mut o, 0, i) }
        o.op &= mask; sc::cursor(if o.op == 0 { 7 } else { 0 }, false); if answers_to(source, "draggingSession:movedToPoint:") { msg![(); source, "draggingSession:movedToPoint:", session => Id, p => Two] }
        if k == 2 { if drop_(&o, i) { done = o.op & o.op.wrapping_neg() } break }
    }
    sc::cursor(0, false);
    if answers_to(source, "draggingSession:endedAtPoint:operation:") { msg![(); source, "draggingSession:endedAtPoint:operation:", session => Id, mouse() => Two, done => u64] } else if answers_to(source, "draggedImage:endedAt:operation:") { msg![(); source, "draggedImage:endedAt:operation:", 0 => Id, mouse() => Two, done => u64] }
    done
}
fn app_windows() -> Vec<Id> { WINS.lock().unwrap().clone() }
fn session(s: Id, l: Id, source: Id) -> Id {
    let b = board("NSDragPboard"); let x = bd(b); clear(x); x.owner = 0; x.keeper = (0, 0); x.count += 1; for i in items(l) { let o = if is(i, "NSDraggingItem") { *own::<Id>(i) } else { i }; let p = packed(b, o); bd(b).items.push(p) }
    let n = put("NSDraggingSession", b); retain(n); retain(s); if source != 0 { retain(source); } run::later(Box::new(move || { drag(b, source, s, n); release(n); release(s); if source != 0 { release(source) } })); autorelease(n)
}

// ---- drops between the rows of a table
fn table_drop(s: Id, i: Id, take: bool) -> u64 {
    let (src, rows) = (v(s).source, msg![i64; s, "numberOfRows"]); let p = to_win(s).back().at(own::<Drag>(i).at); let outline = is(s, "NSOutlineView"); let mut r = msg![i64; s, "rowAtPoint:", p => Two]; let mut how = 0u64;
    static LAST: Mutex<(Id, i64, u64)> = Mutex::new((0, 0, 0));
    if take { let (o, r, how) = *LAST.lock().unwrap(); if o != s { return 0 } return if outline { let it = if r >= 0 && r < rows { msg![Id; s, "itemAtRow:", r => i64] } else { 0 }; if answers_to(src, "outlineView:acceptDrop:item:childIndex:") { msg![bool; src, "outlineView:acceptDrop:item:childIndex:", s => Id, i => Id, it => Id, -1 => i64] as u64 } else { 0 } } else if answers_to(src, "tableView:acceptDrop:row:dropOperation:") { msg![bool; src, "tableView:acceptDrop:row:dropOperation:", s => Id, i => Id, r => i64, how => u64] as u64 } else { 0 } }
    if r < 0 { r = rows; how = 1 } *LAST.lock().unwrap() = (s, r, how); let was = (s, r, how);
    let op = if outline { let it = if r < rows { msg![Id; s, "itemAtRow:", r => i64] } else { 0 }; if answers_to(src, "outlineView:validateDrop:proposedItem:proposedChildIndex:") { msg![u64; src, "outlineView:validateDrop:proposedItem:proposedChildIndex:", s => Id, i => Id, it => Id, -1 => i64] } else { 0 } }
    else if answers_to(src, "tableView:validateDrop:proposedRow:proposedDropOperation:") { let ask = |r: i64, how: u64| msg![u64; src, "tableView:validateDrop:proposedRow:proposedDropOperation:", s => Id, i => Id, r => i64, how => u64]; let mut op = ask(r, how); if op == 0 && how == 0 { *LAST.lock().unwrap() = (s, r, 1); op = ask(r, 1) } op } else { 0 };
    let now = DROP_ROW.lock().unwrap().take(); if let Some((o, r, how)) = now && o == s { *LAST.lock().unwrap() = (s, r, how) } let _ = was; op
}
static DROP_ROW: Mutex<Option<(Id, i64, u64)>> = Mutex::new(None);

pub fn begin() {
    class_with::<Piece>("NSPasteboardItem", "NSObject", &[m!("setString:forType:", |s, t: Id, k: Id| -> bool { given(s, &text(k), Val::Data(text(t).into_bytes())); true }), m!("setData:forType:", |s, d: Id, k: Id| -> bool { given(s, &text(k), if d == 0 { Val::Ask } else { Val::Data(raw(d)) }); true }), m!("setPropertyList:forType:", |s, d: Id, k: Id| -> bool { given(s, &text(k), hold(d)); true }), m!("types", |s| -> Id { list(names(0, s).into_iter().map(ns).collect()) }),
        m!("setDataProvider:forTypes:", |s, o: Id, a: Id| -> bool { let g = retain(o); pc(s).giver = g; for t in items(a) { given(s, &text(t), Val::Ask) } true }), m!("availableTypeFromArray:", |s, a: Id| -> Id { let l = names(0, s); items(a).into_iter().find(|t| { let t = text(*t); l.iter().any(|k| kind(k) == kind(&t)) }).unwrap_or(0) }),
        m!("stringForType:", |s, k: Id| -> Id { bytes(board(GENERAL), s, &text(k)).map_or(0, |d| ns(String::from_utf8_lossy(&d).into_owned())) }), m!("dataForType:", |s, k: Id| -> Id { bytes(board(GENERAL), s, &text(k)).map_or(0, data) }), m!("propertyListForType:", |s, k: Id| -> Id { thing(board(GENERAL), s, &text(k)) })], &[]);
    let start = |b: Id, a: Id, o: Id| -> i64 { let n = wipe(b); let x = bd(b); x.owner = if o != 0 { watch(o) } else { 0 }; let p = first_piece(b); for t in items(a) { given(p, &text(t), Val::Ask) } n }; let _ = start;
    fn declare(b: Id, a: Id, o: Id, new: bool) -> i64 { let n = if new { wipe(b) } else { bd(b).count }; if new || o != 0 { bd(b).owner = if o != 0 { watch(o) } else { 0 } } let p = first_piece(b); for t in items(a) { given(p, &text(t), Val::Ask) } n }
    class_with::<Board>("NSPasteboard", "NSObject", &[
        m!("name", |s| -> Id { ns(bd(s).name.clone()) }), m!("clearContents", |s| -> i64 { wipe(s) }), m!("prepareForNewContentsWithOptions:", |s, o: u64| -> i64 { wipe(s) }), m!("declareTypes:owner:", |s, a: Id, o: Id| -> i64 { declare(s, a, o, true) }), m!("addTypes:owner:", |s, a: Id, o: Id| -> i64 { declare(s, a, o, false) }), m!("changeCount", |s| -> i64 { fresh(s).count }), m!("releaseGlobally", |s| -> () {}),
        m!("setString:forType:", |s, t: Id, k: Id| -> bool { if t == 0 { return false } given(first_piece(s), &text(k), Val::Data(text(t).into_bytes())); changed(s); true }), m!("setData:forType:", |s, d: Id, k: Id| -> bool { given(first_piece(s), &text(k), Val::Data(raw(d))); changed(s); true }), m!("setPropertyList:forType:", |s, d: Id, k: Id| -> bool { if d == 0 { return false } given(first_piece(s), &text(k), hold(d)); changed(s); true }),
        m!("stringForType:", |s, k: Id| -> Id { let t = text(k); let l = fresh(s).items.clone(); if kind(&t) == TEXT { return all_text(s).map_or(0, ns) } l.into_iter().find_map(|i| bytes(s, i, &t)).map_or(0, |d| ns(String::from_utf8_lossy(&d).into_owned())) }),
        m!("dataForType:", |s, k: Id| -> Id { let t = text(k); let l = fresh(s).items.clone(); if t == NAMES { let f = files(s); return if f.is_empty() { 0 } else { data(crate::system::plist::write(list(f.into_iter().map(ns).collect())).into_bytes()) } } l.into_iter().find_map(|i| bytes(s, i, &t)).map_or(0, data) }),
        m!("propertyListForType:", |s, k: Id| -> Id { let t = text(k); let l = fresh(s).items.clone(); if t == NAMES { let f = files(s); return if f.is_empty() { 0 } else { list(f.into_iter().map(ns).collect()) } } l.into_iter().map(|i| thing(s, i, &t)).find(|o| *o != 0).unwrap_or(0) }),
        m!("types", |s| -> Id { list(kinds_on(s).into_iter().map(ns).collect()) }), m!("availableTypeFromArray:", |s, a: Id| -> Id { items(a).into_iter().find(|t| offered(s, &text(*t))).unwrap_or(0) }), m!("canReadItemWithDataConformingToTypes:", |s, a: Id| -> bool { items(a).into_iter().any(|t| offered(s, &text(t))) }),
        m!("writeObjects:", |s, a: Id| -> bool { for o in items(a) { let p = packed(s, o); bd(s).items.push(p) } changed(s); true }), m!("readObjectsForClasses:options:", |s, a: Id, o: Id| -> Id { list(read_all(s, a, o)) }), m!("canReadObjectForClasses:options:", |s, a: Id, o: Id| -> bool { !read_all(s, a, o).is_empty() }), m!("pasteboardItems", |s| -> Id { list(fresh(s).items.clone()) }), m!("indexOfPasteboardItem:", |s, i: Id| -> i64 { bd(s).items.iter().position(|x| *x == i).map_or(-1, |n| n as i64) }),
    ], &[m!("generalPasteboard", |c| -> Id { board(GENERAL) }), m!("pasteboardWithName:", |c, n: Id| -> Id { board(&text(n)) }), m!("pasteboardWithUniqueName", |c| -> Id { lone() }), m!("typesFilterableTo:", |c, t: Id| -> Id { list(vec![t]) })]);
    class_with::<Drag>("__NSDraggingInfo", "NSObject", &[
        m!("draggingPasteboard", |s| -> Id { own::<Drag>(s).board }), m!("draggingLocation", |s| -> Two { own::<Drag>(s).at }), m!("draggedImageLocation", |s| -> Two { own::<Drag>(s).at }), m!("draggingDestinationWindow", |s| -> Id { own::<Drag>(s).win }), m!("draggingSourceOperationMask", |s| -> u64 { own::<Drag>(s).mask }), m!("draggingSource", |s| -> Id { own::<Drag>(s).source }), m!("draggingSequenceNumber", |s| -> i64 { own::<Drag>(s).n }), m!("draggedImage", |s| -> Id { own::<Drag>(s).image }),
        m!("numberOfValidItemsForDrop", |s| -> i64 { bd(own::<Drag>(s).board).items.len() as i64 }), m!("setNumberOfValidItemsForDrop:", |s, n: i64| -> () {}), m!("animatesToDestination", |s| -> bool { false }), m!("setAnimatesToDestination:", |s, y: bool| -> () {}), m!("draggingFormation", |s| -> i64 { 0 }), m!("setDraggingFormation:", |s, f: i64| -> () {}), m!("springLoadingHighlight", |s| -> i64 { 0 }), m!("resetSpringLoading", |s| -> () {}), m!("slideDraggedImageTo:", |s, p: Two| -> () {}), m!("namesOfPromisedFilesDroppedAtDestination:", |s, u: Id| -> Id { 0 }),
        m!("enumerateDraggingItemsWithOptions:forView:classes:searchOptions:usingBlock:", |s, o: u64, w: Id, c: Id, h: Id, b: Id| -> () { for (n, x) in read_all(own::<Drag>(s).board, c, h).into_iter().enumerate() { let i = autorelease(put("NSDraggingItem", retain(x))); let mut stop = false; call(b, i, n, &mut stop as *mut bool as usize); if stop { break } } }),
    ], &[]);
    class_with::<Id>("NSDraggingItem", "NSObject", &[m!("initWithPasteboardWriter:", |s, o: Id| -> Id { *own::<Id>(s) = retain(o); s }), m!("item", |s| -> Id { *own::<Id>(s) }), m!("setDraggingFrame:contents:", |s, q: Rect, o: Id| -> () {}), m!("setDraggingFrame:", |s, q: Rect| -> () {}), m!("draggingFrame", |s| -> Rect { Rect::default() }), m!("setImageComponentsProvider:", |s, b: Id| -> () {}), m!("imageComponents", |s| -> Id { list(vec![]) })], &[]);
    class_with::<Id>("NSDraggingSession", "NSObject", &[m!("draggingPasteboard", |s| -> Id { *own::<Id>(s) }), m!("draggingLocation", |s| -> Two { mouse() }), m!("draggingSequenceNumber", |s| -> i64 { 1 }), m!("setDraggingFormation:", |s, f: i64| -> () {}), m!("draggingFormation", |s| -> i64 { 0 }), m!("setAnimatesToStartingPositionsOnCancelOrFail:", |s, y: bool| -> () {}), m!("setDraggingLeaderIndex:", |s, n: i64| -> () {})], &[]);
    let reg = || [m!("registerForDraggedTypes:", |s, a: Id| -> () { let mut l = registered(s); l.extend(items(a).into_iter().map(text)); register(s, l) }), m!("unregisterDraggedTypes", |s| -> () { register(s, vec![]) }), m!("registeredDraggedTypes", |s| -> Id { list(registered(s).into_iter().map(ns).collect()) })];
    extend("NSView", &reg(), &[]); extend("NSWindow", &reg(), &[]);
    extend("NSView", &[m!("draggingEntered:", |s, i: Id| -> u64 { 0 }), m!("prepareForDragOperation:", |s, i: Id| -> bool { true }), m!("performDragOperation:", |s, i: Id| -> bool { false }), m!("concludeDragOperation:", |s, i: Id| -> () {}), m!("draggingExited:", |s, i: Id| -> () {}),
        m!("beginDraggingSessionWithItems:event:source:", |s, a: Id, e: Id, o: Id| -> Id { session(s, a, o) }), m!("dragImage:at:offset:event:pasteboard:source:slideBack:", |s, i: Id, a: Two, e: Id, b: Id, o: Id, y: bool| -> () { drag(b, o, s, 0); }), m!("dragFile:fromRect:slideBack:event:", |s, f: Id, q: Rect, y: bool, e: Id| -> bool { session(s, list(vec![file_url(&text(f))]), 0); true })], &[]);
    extend("NSWindow", &[m!("dragImage:at:offset:event:pasteboard:source:slideBack:", |s, i: Id, a: Two, e: Id, b: Id, o: Id, y: bool| -> () { drag(b, o, 0, 0); }), m!("beginDraggingSessionWithItems:event:source:", |s, a: Id, e: Id, o: Id| -> Id { session(s, a, o) })], &[]);
    if named("NSTableView").is_some() {
        for t in ["NSTableView", "NSOutlineView"] { if named(t).is_none() { continue } extend(t, &[m!("draggingEntered:", |s, i: Id| -> u64 { table_drop(s, i, false) }), m!("draggingUpdated:", |s, i: Id| -> u64 { table_drop(s, i, false) }), m!("performDragOperation:", |s, i: Id| -> bool { table_drop(s, i, true) != 0 }), m!("setDropRow:dropOperation:", |s, r: i64, k: u64| -> () { *DROP_ROW.lock().unwrap() = Some((s, r, k)) }), m!("setDropItem:dropChildIndex:", |s, o: Id, n: i64| -> () { let r = if o == 0 { -1 } else { msg![i64; s, "rowForItem:", o => Id] }; *DROP_ROW.lock().unwrap() = Some((s, r, 0)) })], &[]); }
    }
}

// ---- Carbon's side, which Qt and others use
extern "sysv64" fn create_(n: Id, o: *mut Id) -> i32 { unsafe { *o = retain(if n == 0 { lone() } else { board(&text(n)) }) } 0 }
extern "sysv64" fn sync(b: Id) -> u32 { if b == 0 { return 0 } let x = fresh(b); let new = x.told != x.count; x.told = x.count; new as u32 | if x.mine { 2 } else { 0 } }
extern "sysv64" fn clear_(b: Id) -> i32 { wipe(b); let x = bd(b); x.told = x.count; 0 }
extern "sysv64" fn count_(b: Id, o: *mut usize) -> i32 { unsafe { *o = fresh(b).items.len() } 0 }
extern "sysv64" fn ident_(b: Id, n: isize, o: *mut usize) -> i32 { match usize::try_from(n - 1).ok().and_then(|n| bd(b).items.get(n)) { Some(_) => { unsafe { *o = n as usize } 0 } None => -25132 } }
/// Pieces a program puts there carry the number it chose; asked for, they are numbered from one.
fn by(b: Id, who: usize, put_in: bool) -> Id { let l = &bd(b).items; if put_in { l.iter().copied().find(|i| pc(*i).who == who).unwrap_or(0) } else { l.iter().copied().find(|i| pc(*i).who == who).or_else(|| who.checked_sub(1).and_then(|n| l.get(n).copied())).unwrap_or(0) } }
extern "sysv64" fn flavors(b: Id, w: usize, o: *mut Id) -> i32 { let i = by(b, w, false); if i == 0 { return -25132 } unsafe { *o = retain(list(names(b, i).into_iter().map(ns).collect())) } 0 }
extern "sysv64" fn flags(_: Id, _: usize, _: Id, o: *mut u32) -> i32 { unsafe { if !o.is_null() { *o = 0 } } 0 }
extern "sysv64" fn flavor(b: Id, w: usize, t: Id, o: *mut Id) -> i32 { let i = by(b, w, false); if i == 0 { return -25132 } match bytes(b, i, &text(t)) { Some(d) => { unsafe { *o = put("NSData", d) } 0 } None => -25133 } }
extern "sysv64" fn put_(b: Id, w: usize, t: Id, d: Id, _: u32) -> i32 { let mut i = by(b, w, true); if i == 0 { i = put("NSPasteboardItem", Piece { who: w, ..Default::default() }); bd(b).items.push(i) } given(i, &text(t), if d == 0 { Val::Ask } else { Val::Data(raw(d)) }); changed(b); 0 }
extern "sysv64" fn keeper(b: Id, f: usize, c: usize) -> i32 { bd(b).keeper = (f, c); 0 }
extern "sysv64" fn name_(b: Id, o: *mut Id) -> i32 { unsafe { *o = held(bd(b).name.clone()) } 0 }
extern "sysv64" fn all_promises(b: Id) -> i32 { for i in bd(b).items.clone() { for t in pc(i).has.iter().filter(|h| matches!(h.1, Val::Ask)).map(|h| h.0.clone()).collect::<Vec<_>>() { value(b, i, &t); } } 0 }
extern "sysv64" fn whose(_: Id) -> usize { *named("NSPasteboard").as_ref().unwrap() }
pub fn all() -> Vec<T> { vec![table! {
    "_PasteboardCreate" => create_, "_PasteboardSynchronize" => sync, "_PasteboardClear" => clear_, "_PasteboardGetItemCount" => count_, "_PasteboardGetItemIdentifier" => ident_, "_PasteboardCopyItemFlavors" => flavors, "_PasteboardGetItemFlavorFlags" => flags, "_PasteboardCopyItemFlavorData" => flavor, "_PasteboardPutItemFlavor" => put_, "_PasteboardSetPromiseKeeper" => keeper, "_PasteboardCopyName" => name_, "_PasteboardResolvePromises" => all_promises, "_PasteboardGetTypeID" => whose,
}] }
