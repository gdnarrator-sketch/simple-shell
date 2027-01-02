//! NSGridView: views in rows and columns that line up.
use crate::appkit::*;
use crate::appkit::add;
use crate::base::*;
use crate::lists::*;
use crate::objc::*;
use crate::{m, msg};
use cassowary::{strength::*, Solver, Variable, WeightedRelation::*};
use std::collections::HashMap;
#[derive(Clone, Copy)] struct Line { size: f64, before: f64, after: f64, place: i64, hidden: bool }
const PLAIN: Line = Line { size: f64::MAX, before: 0., after: 0., place: 0, hidden: false };
pub struct Grid { cells: Vec<Vec<Id>>, rows: Vec<Line>, cols: Vec<Line>, gap: (f64, f64), place: (i64, i64), /** cells with a place of their own */ own: HashMap<(usize, usize), (i64, i64)>, /** how many columns a cell covers */ wide: HashMap<(usize, usize), usize> }
/// A row, a column or a cell as the program holds it: whose it is, and which.
#[derive(Default)] struct Part { of: Id, row: usize, col: usize }
fn grid(s: Id) -> &'static mut Grid { v(s).grid.get_or_insert_with(|| Box::new(Grid { cells: vec![], rows: vec![], cols: vec![], gap: (6., 6.), place: (2, 4), own: HashMap::new(), wide: HashMap::new() })) }
fn part(s: Id) -> &'static Part { own(s) }
fn hold(c: &str, of: Id, row: usize, col: usize) -> Id { autorelease(put(c, Part { of, row, col })) }
fn add_line(s: Id, l: Vec<Id>, row: bool) -> Id {
    let g = grid(s); let l: Vec<Id> = l.into_iter().map(|o| if o != 0 && is(o, "NSView") { o } else { 0 }).collect();
    for o in l.iter().filter(|o| **o != 0) { v(s).list.push(*o); v(*o).auto = false; if v(*o).sup != s { add(s, *o, None); if !v(s).list.contains(o) { v(s).list.push(*o) } } }
    if row { while g.cols.len() < l.len() { g.cols.push(PLAIN) } g.cells.push(l); g.rows.push(PLAIN) } else { while g.rows.len() < l.len() { g.rows.push(PLAIN); g.cells.push(vec![]) } let n = g.cols.len(); g.cols.push(PLAIN); for (i, o) in l.into_iter().enumerate() { g.cells[i].resize(n, 0); g.cells[i].push(o) } }
    let (r, c) = (g.rows.len() - 1, g.cols.len().saturating_sub(1)); relay(s); if row { hold("NSGridRow", s, r, 0) } else { hold("NSGridColumn", s, 0, c) }
}
fn at(s: Id) -> &'static mut Line { let p = part(s); let g = grid(p.of); relay(p.of); if is(s, "NSGridRow") { &mut g.rows[p.row] } else { &mut g.cols[p.col] } }
/// The rules by which the lines find their places.
pub(crate) fn rules(o: Id, vars: &HashMap<Id, [Variable; 4]>, s: &mut Solver) {
    let g = grid(o); let q = vars[&o]; let gone = |x: Id| x == 0 || v(x).hidden || !vars.contains_key(&x);
    let mut add = |k| { let _ = s.add_constraint(k); };
    let empty: Vec<bool> = g.rows.iter().map(|r| r.hidden).collect(); let shut: Vec<bool> = g.cols.iter().map(|c| c.hidden).collect();
    let mut lines = |l: &[Line], off: &[bool], m: usize, gap: f64| -> Vec<[Variable; 2]> {
        let mut out: Vec<[Variable; 2]> = vec![]; let mut last: Option<[Variable; 2]> = None;
        for (i, k) in l.iter().enumerate() { let e = [Variable::new(), Variable::new()]; out.push(e); if off[i] { continue } add(e[1] | GE(REQUIRED) | 0.); add(e[1] | LE(WEAK * 1.5) | 0.);
            match last { None => add(e[0] | EQ(REQUIRED) | (q[m] + k.before)), Some(p) => add(e[0] | EQ(REQUIRED) | (p[0] + p[1] + gap + k.before + l[i - 1].after)) } if k.size < 1e9 { add(e[1] | EQ(STRONG) | k.size) } last = Some(e) }
        if let Some(p) = last { add(p[0] + p[1] | EQ(MEDIUM * 5.) | (q[m] + q[m + 2])) } out
    };
    let cols = lines(&g.cols, &shut, 0, g.gap.0); let rows = lines(&g.rows, &empty, 1, g.gap.1);
    for (i, l) in g.cells.iter().enumerate() { for (j, x) in l.iter().enumerate() { if gone(*x) || empty[i] || shut[j] { continue }
        let (e, k) = (vars[x], g.own.get(&(i, j)).copied().unwrap_or((0, 0))); let pick = |a: i64, b: i64, c: i64| if a != 0 { a } else if b != 0 { b } else { c }; let last = (j + g.wide.get(&(i, j)).copied().unwrap_or(1) - 1).min(cols.len() - 1);
        for (m, from, to, p) in [(0, cols[j], cols[last], pick(k.0, g.cols[j].place, g.place.0)), (1, rows[i], rows[i], pick(k.1, g.rows[i].place, g.place.1))] {
            add(e[m] | GE(STRONG) | from[0]); add(to[0] + to[1] | GE(STRONG) | (e[m] + e[m + 2]));
            match p { 3 => add(e[m] + e[m + 2] | EQ(STRONG) | (to[0] + to[1])), 4 => add(e[m] * 2. + e[m + 2] | EQ(STRONG) | (from[0] + to[0] + to[1])), 5 => { add(e[m] | EQ(STRONG) | from[0]); add(e[m] + e[m + 2] | EQ(STRONG) | (to[0] + to[1])) } _ => add(e[m] | EQ(STRONG) | from[0]) }
        } } }
}
pub fn begin() {
    let m: &[M] = &[
        m!("initWithFrame:", |s, f: crate::geo::Rect| -> Id { let x = v(s); x.f = f; x.flow = true; grid(s); s }), m!("addRowWithViews:", |s, l: Id| -> Id { add_line(s, items(l).to_vec(), true) }), m!("addColumnWithViews:", |s, l: Id| -> Id { add_line(s, items(l).to_vec(), false) }),
        m!("numberOfRows", |s| -> i64 { grid(s).rows.len() as i64 }), m!("numberOfColumns", |s| -> i64 { grid(s).cols.len() as i64 }), m!("rowAtIndex:", |s, i: i64| -> Id { if (i as usize) < grid(s).rows.len() { hold("NSGridRow", s, i as usize, 0) } else { 0 } }), m!("columnAtIndex:", |s, i: i64| -> Id { if (i as usize) < grid(s).cols.len() { hold("NSGridColumn", s, 0, i as usize) } else { 0 } }),
        m!("cellAtColumnIndex:rowIndex:", |s, c: i64, r: i64| -> Id { hold("NSGridCell", s, r as usize, c as usize) }), m!("cellForView:", |s, o: Id| -> Id { for (i, l) in grid(s).cells.iter().enumerate() { if let Some(j) = l.iter().position(|x| *x == o) { return hold("NSGridCell", s, i, j) } } 0 }),
        m!("removeRowAtIndex:", |s, i: i64| -> () { let g = grid(s); if (i as usize) < g.rows.len() { g.rows.remove(i as usize); for o in g.cells.remove(i as usize) { if o != 0 { v(s).list.retain(|x| *x != o) } } g.own.clear(); g.wide.clear(); relay(s) } }),
        m!("insertRowAtIndex:withViews:", |s, i: i64, l: Id| -> Id { let r = add_line(s, items(l).to_vec(), true); let g = grid(s); let i = (i as usize).min(g.rows.len() - 1); let (a, b) = (g.cells.pop().unwrap(), g.rows.pop().unwrap()); g.cells.insert(i, a); g.rows.insert(i, b); own::<Part>(r).row = i; r }),
        m!("setRowSpacing:", |s, n: f64| -> () { grid(s).gap.1 = n; relay(s) }), m!("rowSpacing", |s| -> f64 { grid(s).gap.1 }), m!("setColumnSpacing:", |s, n: f64| -> () { grid(s).gap.0 = n; relay(s) }), m!("columnSpacing", |s| -> f64 { grid(s).gap.0 }),
        m!("setXPlacement:", |s, n: i64| -> () { grid(s).place.0 = n; relay(s) }), m!("xPlacement", |s| -> i64 { grid(s).place.0 }), m!("setYPlacement:", |s, n: i64| -> () { grid(s).place.1 = n; relay(s) }), m!("yPlacement", |s| -> i64 { grid(s).place.1 }), m!("setRowAlignment:", |s, n: i64| -> () {}), m!("rowAlignment", |s| -> i64 { 1 }),
        m!("indexOfRow:", |s, r: Id| -> i64 { part(r).row as i64 }), m!("indexOfColumn:", |s, r: Id| -> i64 { part(r).col as i64 }), m!("mergeCellsInHorizontalRange:verticalRange:", |s, h: Range, d: Range| -> () { grid(s).wide.insert((d.at, h.at), h.n); relay(s) }),
    ];
    class("NSGridView", "NSView", m, &[m!("gridViewWithViews:", |c, l: Id| -> Id { let s = msg![Id; msg![Id; c, "alloc"], "initWithFrame:", crate::geo::Rect::default() => crate::geo::Rect]; for r in items(l) { add_line(s, items(r).to_vec(), true); } autorelease(s) }), m!("gridViewWithNumberOfColumns:rows:", |c, a: i64, b: i64| -> Id { let s = msg![Id; msg![Id; c, "alloc"], "initWithFrame:", crate::geo::Rect::default() => crate::geo::Rect]; for _ in 0..b { add_line(s, vec![0; a as usize], true); } autorelease(s) })]);
    fn line(n: &str) { class_with::<Part>(n, "NSObject", &[
        m!("gridView", |s| -> Id { part(s).of }), m!("numberOfCells", |s| -> i64 { let g = grid(part(s).of); if is(s, "NSGridRow") { g.cols.len() as i64 } else { g.rows.len() as i64 } }), m!("cellAtIndex:", |s, i: i64| -> Id { let p = part(s); if is(s, "NSGridRow") { hold("NSGridCell", p.of, p.row, i as usize) } else { hold("NSGridCell", p.of, i as usize, p.col) } }),
        m!("setHeight:", |s, n: f64| -> () { at(s).size = n }), m!("height", |s| -> f64 { at(s).size }), m!("setWidth:", |s, n: f64| -> () { at(s).size = n }), m!("width", |s| -> f64 { at(s).size }), m!("setHidden:", |s, h: bool| -> () { let p = part(s); at(s).hidden = h; let g = grid(p.of); let l: Vec<Id> = if is(s, "NSGridRow") { g.cells[p.row].clone() } else { g.cells.iter().filter_map(|r| r.get(p.col).copied()).collect() }; for o in l { if o != 0 { msg![(); o, "setHidden:", h => bool] } } }), m!("isHidden", |s| -> bool { at(s).hidden }),
        m!("setTopPadding:", |s, n: f64| -> () { at(s).before = n }), m!("setBottomPadding:", |s, n: f64| -> () { at(s).after = n }), m!("setLeadingPadding:", |s, n: f64| -> () { at(s).before = n }), m!("setTrailingPadding:", |s, n: f64| -> () { at(s).after = n }), m!("setYPlacement:", |s, n: i64| -> () { at(s).place = n }), m!("setXPlacement:", |s, n: i64| -> () { at(s).place = n }), m!("setRowAlignment:", |s, n: i64| -> () {}),
        m!("mergeCellsInRange:", |s, r: Range| -> () { let p = part(s); if is(s, "NSGridRow") { grid(p.of).wide.insert((p.row, r.at), r.n); relay(p.of) } })], &[]); }
    line("NSGridRow"); line("NSGridColumn");
    fn spot(s: Id) -> &'static mut (i64, i64) { let p = part(s); relay(p.of); grid(p.of).own.entry((p.row, p.col)).or_insert((0, 0)) }
    class_with::<Part>("NSGridCell", "NSObject", &[
        m!("contentView", |s| -> Id { let p = part(s); grid(p.of).cells.get(p.row).and_then(|r| r.get(p.col)).copied().unwrap_or(0) }), m!("setContentView:", |s, o: Id| -> () { let p = part(s); let g = grid(p.of); let Some(r) = g.cells.get_mut(p.row) else { return }; if p.col >= r.len() { r.resize(p.col + 1, 0) } let was = std::mem::replace(&mut r[p.col], o); if was != 0 { remove(was) } if o != 0 { v(o).auto = false; add(p.of, o, None); v(p.of).list.push(o) } }),
        m!("setXPlacement:", |s, n: i64| -> () { spot(s).0 = n }), m!("setYPlacement:", |s, n: i64| -> () { spot(s).1 = n }), m!("setRowAlignment:", |s, n: i64| -> () {}), m!("setCustomPlacementConstraints:", |s, l: Id| -> () {}), m!("row", |s| -> Id { let p = part(s); hold("NSGridRow", p.of, p.row, 0) }), m!("column", |s| -> Id { let p = part(s); hold("NSGridColumn", p.of, 0, p.col) })], &[m!("emptyContentView", |c| -> Id { ns("") })]);
}
