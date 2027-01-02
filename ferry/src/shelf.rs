//! NSCollectionView: things on a shelf, in rows that fill up by themselves or in an order of the program's own.
use crate::appkit::inner::*;
use crate::appkit::*;
use crate::appkit::add;
use crate::base::*;
use crate::geo::*;
use crate::gfx::tint;
use crate::objc::*;
use crate::{m, msg};
use std::collections::HashMap;
use std::sync::Mutex;
type At = (usize, usize); // section, item

// ---- where one thing lies
#[derive(Clone)] struct Spot { f: Rect, path: Id, alpha: f64, z: i64, hidden: bool, kind: u64, what: String }
impl Default for Spot { fn default() -> Spot { Spot { f: Rect::default(), path: 0, alpha: 1., z: 0, hidden: false, kind: 0, what: String::new() } } }
fn sp(s: Id) -> &'static mut Spot { own(s) }
fn path(at: At) -> Id { msg![Id; named("NSIndexPath").unwrap(), "indexPathForItem:inSection:", at.1 => usize, at.0 => usize] }
fn at(p: Id) -> At { (msg![i64; p, "section"] as usize, msg![i64; p, "item"] as usize) }
fn spot(p: At, f: Rect, kind: u64, what: &str) -> Id { autorelease(put("NSCollectionViewLayoutAttributes", Spot { f, path: retain(path(p)), kind, what: what.into(), ..Default::default() })) }

// ---- rows that fill up
#[derive(Clone)] struct Flow { size: Two, gap: f64, line: f64, edge: Rect, across: bool, head: Two, foot: Two, made: Vec<Id>, whole: Two }
impl Default for Flow { fn default() -> Flow { Flow { size: Two(50., 50.), gap: 10., line: 10., edge: Rect::default(), across: false, head: Two(0., 0.), foot: Two(0., 0.), made: vec![], whole: Two(0., 0.) } } }
fn fl(s: Id) -> &'static mut Flow { own(s) }
static VIEW_OF: Mutex<Vec<(Id, Id)>> = Mutex::new(vec![]); // layout, view
fn view_of(l: Id) -> Id { VIEW_OF.lock().unwrap().iter().find(|x| x.0 == l).map_or(0, |x| x.1) }
const HEAD: &str = "UICollectionElementKindSectionHeader"; const FOOT: &str = "UICollectionElementKindSectionFooter";
fn flow(s: Id) {
    let c = view_of(s); if c == 0 { return } let d = sh(c).delegate; let f = fl(s).clone(); for o in std::mem::take(&mut fl(s).made) { release(o) }
    let room = room(c); let wide = if f.across { room.h } else { room.w }; let mut y = 0.; let mut out = vec![];
    let turn = |x: f64, y: f64, w: f64, h: f64| if f.across { r(y, x, h, w) } else { r(x, y, w, h) };
    for n in 0..sections(c) {
        let has = |q: &str| d != 0 && answers(d, sel(q)); let n_ = n as i64;
        let e = if has("collectionView:layout:insetForSectionAtIndex:") { msg![Rect; d, "collectionView:layout:insetForSectionAtIndex:", c => Id, s => Id, n_ => i64] } else { f.edge }; let (top, left, low, right) = if f.across { (e.y, e.x, e.h, e.w) } else { (e.x, e.y, e.w, e.h) };
        let line = if has("collectionView:layout:minimumLineSpacingForSectionAtIndex:") { msg![f64; d, "collectionView:layout:minimumLineSpacingForSectionAtIndex:", c => Id, s => Id, n_ => i64] } else { f.line }; let gap = if has("collectionView:layout:minimumInteritemSpacingForSectionAtIndex:") { msg![f64; d, "collectionView:layout:minimumInteritemSpacingForSectionAtIndex:", c => Id, s => Id, n_ => i64] } else { f.gap };
        let band = |head: bool, z: Two| -> f64 { let z = if head && has("collectionView:layout:referenceSizeForHeaderInSection:") { msg![Two; d, "collectionView:layout:referenceSizeForHeaderInSection:", c => Id, s => Id, n_ => i64] } else if !head && has("collectionView:layout:referenceSizeForFooterInSection:") { msg![Two; d, "collectionView:layout:referenceSizeForFooterInSection:", c => Id, s => Id, n_ => i64] } else { z }; if f.across { z.0 } else { z.1 } };
        let h = band(true, f.head); if h > 0. { out.push(retain(spot((n, 0), turn(0., y, wide, h), 1, HEAD))); y += h } y += top;
        let k = count(c, n); let avail = (wide - left - right).max(1.); let mut i = 0; let own = has("collectionView:layout:sizeForItemAtIndexPath:"); let size = |i: usize| { let z = if own { msg![Two; d, "collectionView:layout:sizeForItemAtIndexPath:", c => Id, s => Id, path((n, i)) => Id] } else { f.size }; if f.across { Two(z.1, z.0) } else { z } };
        while i < k { let mut row = vec![size(i)]; let mut w = row[0].0; i += 1; while i < k { let z = size(i); if w + gap + z.0 > avail + 0.01 { break } w += gap + z.0; row.push(z); i += 1 }
            let sum: f64 = row.iter().map(|z| z.0).sum(); let tall = row.iter().map(|z| z.1).fold(0., f64::max); let full = i < k || row.len() > 1 && w + gap + row[0].0 > avail; let g = if row.len() > 1 && full { (avail - sum) / (row.len() - 1) as f64 } else { gap }; let mut x = left + if row.len() == 1 && full { ((avail - row[0].0) / 2.).max(0.) } else { 0. };
            for (j, z) in row.iter().enumerate() { out.push(retain(spot((n, i - row.len() + j), turn(x.round(), y + (tall - z.1) / 2., z.0, z.1), 0, ""))); x += z.0 + g } y += tall + if i < k { line } else { 0. } }
        y += low; let h = band(false, f.foot); if h > 0. { out.push(retain(spot((n, 0), turn(0., y, wide, h), 1, FOOT))); y += h }
    }
    fl(s).made = out; fl(s).whole = if f.across { Two(y, wide) } else { Two(wide, y) };
}

// ---- the shelf itself
#[derive(Default)] struct Shelf { source: Id, delegate: Id, layout: Id, kinds: HashMap<String, Id>, shown: Vec<(At, u64, String, Id)>, pool: Vec<(String, Id)>, chosen: Vec<At>, can: bool, many: bool, none: bool, colors: Id, stale: bool, seen: Rect }
struct Raw(Box<Shelf>); unsafe impl Send for Raw {}
static ALL: Mutex<Vec<(Id, Raw)>> = Mutex::new(vec![]);
fn sh(s: Id) -> &'static mut Shelf { let mut l = ALL.lock().unwrap(); if !l.iter().any(|x| x.0 == s) { l.push((s, Raw(Box::new(Shelf { stale: true, none: true, ..Default::default() })))) } let p: *mut Shelf = &mut *l.iter_mut().find(|x| x.0 == s).unwrap().1.0; unsafe { &mut *p } }
fn clip_of(s: Id) -> Id { let p = v(s).sup; if p != 0 && is(p, "NSClipView") { p } else { 0 } }
fn room(s: Id) -> Rect { let c = clip_of(s); if c != 0 { let x = v(c); r(x.b.0, x.b.1, x.f.w, x.f.h) } else { r(0., 0., v(s).f.w, v(s).f.h) } }
fn sections(s: Id) -> usize { let d = sh(s).source; if d == 0 { 0 } else if answers(d, sel("numberOfSectionsInCollectionView:")) { msg![i64; d, "numberOfSectionsInCollectionView:", s => Id].max(0) as usize } else { 1 } }
fn count(s: Id, n: usize) -> usize { let d = sh(s).source; if d == 0 { 0 } else { msg![i64; d, "collectionView:numberOfItemsInSection:", s => Id, n as i64 => i64].max(0) as usize } }
fn face(o: Id, kind: u64) -> Id { if kind == 0 { msg![Id; o, "view"] } else { o } }
fn name_of_(o: Id) -> String { let i = msg![Id; o, "identifier"]; if i == 0 { String::new() } else { text(i) } }
fn put_away(s: Id, x: (At, u64, String, Id)) { let (a, kind, _, o) = x; let f = face(o, kind); remove(f); if kind == 0 { let d = sh(s).delegate; if d != 0 && answers(d, sel("collectionView:didEndDisplayingItem:forRepresentedObjectAtIndexPath:")) { msg![(); d, "collectionView:didEndDisplayingItem:forRepresentedObjectAtIndexPath:", s => Id, o => Id, path(a) => Id] } } sh(s).pool.push((format!("{kind}{}", name_of_(o)), o)) }
fn again(s: Id) { sh(s).stale = true; relay(s) }
fn arrange(s: Id) {
    let l = sh(s).layout; if l == 0 || sh(s).source == 0 { return } let room = room(s); if !sh(s).stale && sh(s).seen == room { return } if room.w <= 0. || room.h <= 0. { return }
    let fresh = sh(s).stale || (sh(s).seen.w, sh(s).seen.h) != (room.w, room.h); if sh(s).stale { for x in std::mem::take(&mut sh(s).shown) { put_away(s, x) } } sh(s).stale = false; sh(s).seen = room;
    if fresh { msg![(); l, "prepareLayout"]; let z = msg![Two; l, "collectionViewContentSize"]; if clip_of(s) != 0 { set_frame(s, r(0., 0., z.0.max(room.w), z.1.max(room.h))) } }
    let want = r((room.x - room.w / 2.).max(0.), (room.y - room.h / 2.).max(0.), room.w * 2., room.h * 2.); let a = msg![Id; l, "layoutAttributesForElementsInRect:", want => Rect]; let a = if a == 0 { vec![] } else { items(a).to_vec() };
    let keys: Vec<(At, u64, String)> = a.iter().map(|x| { let p = msg![Id; *x, "indexPath"]; (at(p), msg![u64; *x, "representedElementCategory"], { let k = msg![Id; *x, "representedElementKind"]; if k == 0 { String::new() } else { text(k) } }) }).collect();
    let old = std::mem::take(&mut sh(s).shown); let (keep, gone): (Vec<_>, Vec<_>) = old.into_iter().partition(|x| keys.iter().any(|k| k.0 == x.0 && k.1 == x.1 && k.2 == x.2)); for x in gone { put_away(s, x) } sh(s).shown = keep;
    let d = sh(s).source;
    for (x, k) in a.iter().zip(keys) {
        let o = match sh(s).shown.iter().find(|y| y.0 == k.0 && y.1 == k.1 && y.2 == k.2) { Some(y) => y.3, None => {
            let o = match k.1 { 0 => msg![Id; d, "collectionView:itemForRepresentedObjectAtIndexPath:", s => Id, path(k.0) => Id], 1 if answers(d, sel("collectionView:viewForSupplementaryElementOfKind:atIndexPath:")) => msg![Id; d, "collectionView:viewForSupplementaryElementOfKind:atIndexPath:", s => Id, ns(k.2.clone()) => Id, path(k.0) => Id], _ => 0 }; if o == 0 { continue }
            retain(o); if k.1 == 0 { set_assoc(o, SHELF, s, 0); let on = sh(s).chosen.contains(&k.0); msg![(); o, "setSelected:", on => bool]; let g = sh(s).delegate; if g != 0 && answers(g, sel("collectionView:willDisplayItem:forRepresentedObjectAtIndexPath:")) { msg![(); g, "collectionView:willDisplayItem:forRepresentedObjectAtIndexPath:", s => Id, o => Id, path(k.0) => Id] } }
            sh(s).shown.push((k.0, k.1, k.2.clone(), o)); o } };
        let f = face(o, k.1); if f == 0 { continue } if v(f).sup != s { v(f).auto = true; v(f).mask = 0; add(s, f, None) } let q = msg![Rect; *x, "frame"]; if v(f).f != q { set_frame(f, q) } v(f).alpha = msg![f64; *x, "alpha"]; v(f).hidden = msg![bool; *x, "isHidden"]; if answers(o, sel("applyLayoutAttributes:")) { msg![(); o, "applyLayoutAttributes:", *x => Id] }
    }
    dirty(s)
}
const SHELF: usize = 0x5e1f; const ON: usize = 0x5e20; const LIT: usize = 0x5e21; const MEANS: usize = 0x5e22; const IMAGE: usize = 0x5e23; const FIELD: usize = 0x5e24;
fn make(s: Id, kind: u64, id: &str, key: String) -> Id {
    let tag = format!("{kind}{id}"); if let Some(i) = sh(s).pool.iter().position(|p| p.0 == tag) { let o = sh(s).pool.remove(i).1; if answers(o, sel("prepareForReuse")) { msg![(); o, "prepareForReuse"] } return autorelease(o) }
    let how = sh(s).kinds.get(&key).copied().unwrap_or(0);
    let o = if how != 0 && is_class(how) { let o = msg![Id; how, "alloc"]; if kind == 0 { msg![Id; o, "initWithNibName:bundle:", 0 => Id, 0 => Id] } else { msg![Id; o, "initWithFrame:", Rect::default() => Rect] } }
        else if how != 0 { let mut top: Id = 0; msg![bool; how, "instantiateWithOwner:topLevelObjects:", 0 => Id, &raw mut top => *mut Id]; if top == 0 { 0 } else { items(top).iter().copied().find(|o| is(*o, if kind == 0 { "NSCollectionViewItem" } else { "NSView" })).map_or(0, |o| retain(o)) } }
        else if kind == 0 { let c = named(id).unwrap_or_else(|| named("NSCollectionViewItem").unwrap()); msg![Id; msg![Id; c, "alloc"], "initWithNibName:bundle:", ns(id) => Id, 0 => Id] } else { 0 };
    if o != 0 { msg![(); o, "setIdentifier:", ns(id) => Id]; autorelease(o); } o
}
fn is_class(o: Id) -> bool { info(o).is_some() }
fn tell(s: Id, on: bool, l: &[At]) { let d = sh(s).delegate; if d == 0 || l.is_empty() { return } if on { if answers(d, sel("collectionView:didSelectItemsAtIndexPaths:")) { msg![(); d, "collectionView:didSelectItemsAtIndexPaths:", s => Id, set_of(l) => Id] } } else if answers(d, sel("collectionView:didDeselectItemsAtIndexPaths:")) { msg![(); d, "collectionView:didDeselectItemsAtIndexPaths:", s => Id, set_of(l) => Id] } }
fn set_of(l: &[At]) -> Id { msg![Id; named("NSSet").unwrap(), "setWithArray:", list(l.iter().map(|a| path(*a)).collect()) => Id] }
fn from_set(l: Id) -> Vec<At> { if l == 0 { vec![] } else { items(if is(l, "NSSet") { msg![Id; l, "allObjects"] } else { l }).iter().map(|p| at(*p)).collect() } }
fn choose(s: Id, l: Vec<At>) { let was = std::mem::replace(&mut sh(s).chosen, l); for x in sh(s).shown.iter().filter(|x| x.1 == 0) { let on = sh(s).chosen.contains(&x.0); if was.contains(&x.0) != on { msg![(); x.3, "setSelected:", on => bool]; dirty(face(x.3, 0)) } } }
fn under(s: Id, p: Two) -> Option<At> { sh(s).shown.iter().filter(|x| x.1 == 0).find(|x| v(face(x.3, 0)).f.has(p)).map(|x| x.0) }
/// The part of a shelf in view has moved.
pub(crate) fn moved(o: Id) { if is(o, "NSCollectionView") { relay(o) } }

pub fn begin() {
    class_with::<Spot>("NSCollectionViewLayoutAttributes", "NSObject", &[
        m!("frame", |s| -> Rect { sp(s).f }), m!("setFrame:", |s, f: Rect| -> () { sp(s).f = f }), m!("size", |s| -> Two { Two(sp(s).f.w, sp(s).f.h) }), m!("setSize:", |s, z: Two| -> () { sp(s).f.w = z.0; sp(s).f.h = z.1 }), m!("alpha", |s| -> f64 { sp(s).alpha }), m!("setAlpha:", |s, a: f64| -> () { sp(s).alpha = a }), m!("zIndex", |s| -> i64 { sp(s).z }), m!("setZIndex:", |s, z: i64| -> () { sp(s).z = z }), m!("isHidden", |s| -> bool { sp(s).hidden }), m!("setHidden:", |s, h: bool| -> () { sp(s).hidden = h }),
        m!("indexPath", |s| -> Id { sp(s).path }), m!("setIndexPath:", |s, p: Id| -> () { sp(s).path = retain(p) }), m!("representedElementCategory", |s| -> u64 { sp(s).kind }), m!("representedElementKind", |s| -> Id { if sp(s).what.is_empty() { 0 } else { ns(sp(s).what.clone()) } }), m!("copyWithZone:", |s, z: usize| -> Id { let o = create(class_of(s), 0); let x = sp(s).clone(); retain(x.path); *sp(o) = x; o }),
    ], &[m!("layoutAttributesForItemWithIndexPath:", |c, p: Id| -> Id { let o = autorelease(create(c, 0)); sp(o).path = retain(p); o }), m!("layoutAttributesForSupplementaryViewOfKind:withIndexPath:", |c, k: Id, p: Id| -> Id { let o = autorelease(create(c, 0)); sp(o).path = retain(p); sp(o).kind = 1; sp(o).what = text(k); o }), m!("layoutAttributesForDecorationViewOfKind:withIndexPath:", |c, k: Id, p: Id| -> Id { let o = autorelease(create(c, 0)); sp(o).path = retain(p); sp(o).kind = 2; sp(o).what = text(k); o })]);
    let base: &[M] = &[m!("prepareLayout", |s| -> () {}), m!("collectionView", |s| -> Id { view_of(s) }), m!("collectionViewContentSize", |s| -> Two { Two(0., 0.) }), m!("layoutAttributesForElementsInRect:", |s, q: Rect| -> Id { list(vec![]) }), m!("layoutAttributesForItemAtIndexPath:", |s, p: Id| -> Id { 0 }), m!("layoutAttributesForSupplementaryViewOfKind:atIndexPath:", |s, k: Id, p: Id| -> Id { 0 }),
        m!("invalidateLayout", |s| -> () { let c = view_of(s); if c != 0 { sh(c).seen = Rect::default(); relay(c) } }), m!("invalidateLayoutWithContext:", |s, c: Id| -> () { msg![(); s, "invalidateLayout"] }), m!("shouldInvalidateLayoutForBoundsChange:", |s, q: Rect| -> bool { false }), m!("registerClass:forDecorationViewOfKind:", |s, c: Id, k: Id| -> () {}), m!("initWithCoder:", |s, c: Id| -> Id { s })];
    class("NSCollectionViewLayout", "NSObject", base, &[m!("layoutAttributesClass", |c| -> Id { named("NSCollectionViewLayoutAttributes").unwrap() })]);
    class_with::<Flow>("NSCollectionViewFlowLayout", "NSCollectionViewLayout", &[
        m!("prepareLayout", |s| -> () { flow(s) }), m!("collectionViewContentSize", |s| -> Two { fl(s).whole }), m!("layoutAttributesForElementsInRect:", |s, q: Rect| -> Id { list(fl(s).made.iter().copied().filter(|a| { let f = sp(*a).f; f.x < q.x + q.w && f.x + f.w > q.x && f.y < q.y + q.h && f.y + f.h > q.y }).collect()) }),
        m!("layoutAttributesForItemAtIndexPath:", |s, p: Id| -> Id { let a = at(p); fl(s).made.iter().copied().find(|x| sp(*x).kind == 0 && at(sp(*x).path) == a).unwrap_or(0) }), m!("layoutAttributesForSupplementaryViewOfKind:atIndexPath:", |s, k: Id, p: Id| -> Id { let (a, k) = (at(p), text(k)); fl(s).made.iter().copied().find(|x| sp(*x).kind == 1 && sp(*x).what == k && at(sp(*x).path).0 == a.0).unwrap_or(0) }),
        m!("itemSize", |s| -> Two { fl(s).size }), m!("setItemSize:", |s, z: Two| -> () { fl(s).size = z; msg![(); s, "invalidateLayout"] }), m!("setEstimatedItemSize:", |s, z: Two| -> () { if z.0 > 0. { fl(s).size = z } }), m!("estimatedItemSize", |s| -> Two { Two(0., 0.) }), m!("minimumInteritemSpacing", |s| -> f64 { fl(s).gap }), m!("setMinimumInteritemSpacing:", |s, n: f64| -> () { fl(s).gap = n; msg![(); s, "invalidateLayout"] }), m!("minimumLineSpacing", |s| -> f64 { fl(s).line }), m!("setMinimumLineSpacing:", |s, n: f64| -> () { fl(s).line = n; msg![(); s, "invalidateLayout"] }),
        m!("sectionInset", |s| -> Rect { fl(s).edge }), m!("setSectionInset:", |s, e: Rect| -> () { fl(s).edge = e; msg![(); s, "invalidateLayout"] }), m!("scrollDirection", |s| -> i64 { fl(s).across as i64 }), m!("setScrollDirection:", |s, n: i64| -> () { fl(s).across = n == 1; msg![(); s, "invalidateLayout"] }), m!("headerReferenceSize", |s| -> Two { fl(s).head }), m!("setHeaderReferenceSize:", |s, z: Two| -> () { fl(s).head = z }), m!("footerReferenceSize", |s| -> Two { fl(s).foot }), m!("setFooterReferenceSize:", |s, z: Two| -> () { fl(s).foot = z }),
        m!("setSectionHeadersPinToVisibleBounds:", |s, b: bool| -> () {}), m!("setSectionFootersPinToVisibleBounds:", |s, b: bool| -> () {}),
        m!("initWithCoder:", |s, c: Id| -> Id { let n = |k: &str| msg![f64; c, "decodeDoubleForKey:", ns(k) => Id]; let z = |k: &str| { let o = msg![Id; c, "decodeObjectForKey:", ns(k) => Id]; if o == 0 { return Two(0., 0.) } let n: Vec<f64> = text(o).split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|t| t.parse().ok()).collect(); if n.len() == 2 { Two(n[0], n[1]) } else { Two(0., 0.) } }; let has = |k: &str| msg![bool; c, "containsValueForKey:", ns(k) => Id]; let f = fl(s); if has("NSItemSize") { f.size = z("NSItemSize") } if has("NSMinimumInteritemSpacing") { f.gap = n("NSMinimumInteritemSpacing") } if has("NSMinimumLineSpacing") { f.line = n("NSMinimumLineSpacing") } if has("NSScrollDirection") { f.across = msg![i64; c, "decodeIntegerForKey:", ns("NSScrollDirection") => Id] == 1 } if has("NSHeaderReferenceSize") { f.head = z("NSHeaderReferenceSize") } if has("NSFooterReferenceSize") { f.foot = z("NSFooterReferenceSize") } s }),
    ], &[]);
    class("NSCollectionViewItem", "NSViewController", &[
        m!("isSelected", |s| -> bool { get_assoc(s, ON) != 0 }), m!("setSelected:", |s, b: bool| -> () { set_assoc(s, ON, b as Id, 0) }), m!("highlightState", |s| -> i64 { get_assoc(s, LIT) as i64 }), m!("setHighlightState:", |s, n: i64| -> () { set_assoc(s, LIT, n as Id, 0) }), m!("collectionView", |s| -> Id { get_assoc(s, SHELF) }), m!("representedObject", |s| -> Id { get_assoc(s, MEANS) }), m!("setRepresentedObject:", |s, o: Id| -> () { set_assoc(s, MEANS, o, 1) }),
        m!("imageView", |s| -> Id { get_assoc(s, IMAGE) }), m!("setImageView:", |s, o: Id| -> () { set_assoc(s, IMAGE, o, 1) }), m!("textField", |s| -> Id { get_assoc(s, FIELD) }), m!("setTextField:", |s, o: Id| -> () { set_assoc(s, FIELD, o, 1) }), m!("prepareForReuse", |s| -> () {}), m!("applyLayoutAttributes:", |s, a: Id| -> () {}), m!("draggingImageComponents", |s| -> Id { list(vec![]) }), m!("preferredLayoutAttributesFittingAttributes:", |s, a: Id| -> Id { a }),
    ], &[]);
    class("NSCollectionView", "NSView", &[
        m!("isFlipped", |s| -> bool { true }), m!("layout", |s| -> () { arrange(s) }), m!("acceptsFirstResponder", |s| -> bool { true }), m!("drawRect:", |s, q: Rect| -> () { let c = sh(s).colors; if c != 0 && let Some(c) = items(c).first() { now_cx().rect(bounds(s), tint(*c)) } }),
        m!("dataSource", |s| -> Id { sh(s).source }), m!("setDataSource:", |s, o: Id| -> () { sh(s).source = o; again(s) }), m!("delegate", |s| -> Id { sh(s).delegate }), m!("setDelegate:", |s, o: Id| -> () { sh(s).delegate = o; again(s) }), m!("collectionViewLayout", |s| -> Id { sh(s).layout }),
        m!("setCollectionViewLayout:", |s, l: Id| -> () { let was = sh(s).layout; sh(s).layout = retain(l); let mut a = VIEW_OF.lock().unwrap(); a.retain(|x| x.0 != was && x.0 != l); a.push((l, s)); drop(a); if was != 0 { release(was) } again(s) }),
        m!("registerClass:forItemWithIdentifier:", |s, c: Id, i: Id| -> () { sh(s).kinds.insert(format!("0{}", text(i)), c); }), m!("registerNib:forItemWithIdentifier:", |s, n: Id, i: Id| -> () { sh(s).kinds.insert(format!("0{}", text(i)), retain(n)); }), m!("registerClass:forSupplementaryViewOfKind:withIdentifier:", |s, c: Id, k: Id, i: Id| -> () { sh(s).kinds.insert(format!("1{}{}", text(k), text(i)), c); }), m!("registerNib:forSupplementaryViewOfKind:withIdentifier:", |s, n: Id, k: Id, i: Id| -> () { sh(s).kinds.insert(format!("1{}{}", text(k), text(i)), retain(n)); }),
        m!("makeItemWithIdentifier:forIndexPath:", |s, i: Id, p: Id| -> Id { let i = text(i); make(s, 0, &i, format!("0{i}")) }), m!("makeSupplementaryViewOfKind:withIdentifier:forIndexPath:", |s, k: Id, i: Id, p: Id| -> Id { let i = text(i); make(s, 1, &i, format!("1{}{i}", text(k))) }),
        m!("reloadData", |s| -> () { sh(s).chosen.clear(); again(s) }), m!("reloadSections:", |s, l: Id| -> () { again(s) }), m!("reloadItemsAtIndexPaths:", |s, l: Id| -> () { again(s) }), m!("insertItemsAtIndexPaths:", |s, l: Id| -> () { again(s) }), m!("deleteItemsAtIndexPaths:", |s, l: Id| -> () { let l = from_set(l); sh(s).chosen.retain(|a| !l.contains(a)); again(s) }), m!("moveItemAtIndexPath:toIndexPath:", |s, a: Id, b: Id| -> () { again(s) }), m!("insertSections:", |s, l: Id| -> () { again(s) }), m!("deleteSections:", |s, l: Id| -> () { again(s) }), m!("moveSection:toSection:", |s, a: i64, b: i64| -> () { again(s) }),
        m!("performBatchUpdates:completionHandler:", |s, a: Id, b: Id| -> () { if a != 0 { call(a, 0, 0, 0); } again(s); if b != 0 { call(b, 1, 0, 0); } }),
        m!("numberOfSections", |s| -> i64 { sections(s) as i64 }), m!("numberOfItemsInSection:", |s, n: i64| -> i64 { count(s, n as usize) as i64 }), m!("itemAtIndexPath:", |s, p: Id| -> Id { let a = at(p); sh(s).shown.iter().find(|x| x.1 == 0 && x.0 == a).map_or(0, |x| x.3) }), m!("itemAtIndex:", |s, i: usize| -> Id { sh(s).shown.iter().find(|x| x.1 == 0 && x.0 == (0, i)).map_or(0, |x| x.3) }), m!("visibleItems", |s| -> Id { list(sh(s).shown.iter().filter(|x| x.1 == 0).map(|x| x.3).collect()) }), m!("indexPathsForVisibleItems", |s| -> Id { let l: Vec<At> = sh(s).shown.iter().filter(|x| x.1 == 0).map(|x| x.0).collect(); set_of(&l) }),
        m!("indexPathForItem:", |s, o: Id| -> Id { sh(s).shown.iter().find(|x| x.3 == o).map_or(0, |x| path(x.0)) }), m!("indexPathForItemAtPoint:", |s, p: Two| -> Id { under(s, p).map_or(0, path) }), m!("supplementaryViewForElementKind:atIndexPath:", |s, k: Id, p: Id| -> Id { let (k, a) = (text(k), at(p)); sh(s).shown.iter().find(|x| x.1 == 1 && x.2 == k && x.0.0 == a.0).map_or(0, |x| x.3) }), m!("frameForItemAtIndex:", |s, i: usize| -> Rect { let a = msg![Id; sh(s).layout, "layoutAttributesForItemAtIndexPath:", path((0, i)) => Id]; if a == 0 { Rect::default() } else { sp(a).f } }), m!("layoutAttributesForItemAtIndexPath:", |s, p: Id| -> Id { msg![Id; sh(s).layout, "layoutAttributesForItemAtIndexPath:", p => Id] }),
        m!("isSelectable", |s| -> bool { sh(s).can }), m!("setSelectable:", |s, b: bool| -> () { sh(s).can = b }), m!("allowsMultipleSelection", |s| -> bool { sh(s).many }), m!("setAllowsMultipleSelection:", |s, b: bool| -> () { sh(s).many = b }), m!("allowsEmptySelection", |s| -> bool { sh(s).none }), m!("setAllowsEmptySelection:", |s, b: bool| -> () { sh(s).none = b }),
        m!("selectionIndexPaths", |s| -> Id { set_of(&sh(s).chosen.clone()) }), m!("setSelectionIndexPaths:", |s, l: Id| -> () { choose(s, from_set(l)) }), m!("selectionIndexes", |s| -> Id { let m = autorelease(new("NSMutableIndexSet")); for a in &sh(s).chosen { msg![(); m, "addIndex:", a.1 => usize] } m }), m!("selectItemsAtIndexPaths:scrollPosition:", |s, l: Id, p: u64| -> () { let mut c = if sh(s).many { sh(s).chosen.clone() } else { vec![] }; c.extend(from_set(l)); choose(s, c) }), m!("deselectItemsAtIndexPaths:", |s, l: Id| -> () { let l = from_set(l); let c = sh(s).chosen.iter().copied().filter(|a| !l.contains(a)).collect(); choose(s, c) }), m!("deselectAll:", |s, o: Id| -> () { choose(s, vec![]) }),
        m!("selectAll:", |s, o: Id| -> () { if sh(s).many { let l: Vec<At> = (0..sections(s)).flat_map(|n| (0..count(s, n)).map(move |i| (n, i))).collect(); choose(s, l.clone()); tell(s, true, &l) } }), m!("scrollToItemsAtIndexPaths:scrollPosition:", |s, l: Id, p: u64| -> () { if let Some(a) = from_set(l).first() { let q = msg![Id; sh(s).layout, "layoutAttributesForItemAtIndexPath:", path(*a) => Id]; let c = clip_of(s); if q != 0 && c != 0 { let f = sp(q).f; let n = room(s); let y = if f.y < n.y { f.y } else if f.y + f.h > n.y + n.h { f.y + f.h - n.h } else { n.y }; let x = if f.x < n.x { f.x } else if f.x + f.w > n.x + n.w { f.x + f.w - n.w } else { n.x }; scroll_to(c, Two(x, y)) } } }),
        m!("backgroundColors", |s| -> Id { sh(s).colors }), m!("setBackgroundColors:", |s, l: Id| -> () { sh(s).colors = retain(l); dirty(s) }), m!("setBackgroundView:", |s, o: Id| -> () {}), m!("setBackgroundViewScrollsWithContent:", |s, b: bool| -> () {}), m!("registerForDraggedTypes:", |s, l: Id| -> () {}), m!("setDraggingSourceOperationMask:forLocal:", |s, n: u64, l: bool| -> () {}), m!("setContent:", |s, l: Id| -> () {}),
        m!("mouseDown:", |s, e: Id| -> () {
            if !sh(s).can { return } let p = msg![Two; s, "convertPoint:fromView:", msg![Two; e, "locationInWindow"] => Two, 0 => Id]; let flags = msg![u64; e, "modifierFlags"]; let was = sh(s).chosen.clone();
            let Some(a) = under(s, p) else { if sh(s).none && !was.is_empty() { choose(s, vec![]); tell(s, false, &was) } return }; let more = sh(s).many && flags & (1 << 20 | 1 << 17) != 0; let mut now = if more { was.clone() } else { vec![] }; if more && now.contains(&a) { now.retain(|x| *x != a) } else { now.push(a) }
            let d = sh(s).delegate; if !was.contains(&a) && d != 0 && answers(d, sel("collectionView:shouldSelectItemsAtIndexPaths:")) && from_set(msg![Id; d, "collectionView:shouldSelectItemsAtIndexPaths:", s => Id, set_of(&[a]) => Id]).is_empty() { return }
            let (off, on): (Vec<At>, Vec<At>) = (was.iter().copied().filter(|x| !now.contains(x)).collect(), now.iter().copied().filter(|x| !was.contains(x)).collect()); choose(s, now); tell(s, false, &off); tell(s, true, &on) }),
    ], &[]);
}
