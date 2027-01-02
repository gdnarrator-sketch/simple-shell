//! Simple Design: shapes, drawings, words and pictures on endless pages, with real glass as one of the things a shape can be made of.
use super::*;
use crate::design::{self as dz, Doc, Effect, Fill, Flow, Fx, Glass as Lens, Kind, Node, Page, Paint, Pt, Rgba, Stroke, Sub, Words, P};
use crate::tweak::{from_hsv, hex, to_hsv};
use crate::views::drop::Drop as Drip;
use std::path::Path;
use std::sync::Arc;
use tiny_skia::Transform;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T { Move, Hand, Scale, Frame, Section, Slice, Rect, Line, Arrow, Oval, Poly, Star, Image, Pen, Pencil, Text, OnPath, Remark, Note, Helper }
type Tools = &'static [(T, &'static str, &'static str, &'static str)];
/// The groups along the bottom, and what is behind the small arrow beside each.
const GROUPS: [Tools; 7] = [
    &[(T::Move, "d-move", "Move", "V"), (T::Hand, "hand", "Hand tool", "H"), (T::Scale, "d-scale", "Scale", "K")],
    &[(T::Frame, "d-frame", "Frame", "F"), (T::Section, "d-section", "Section", "⇧S"), (T::Slice, "d-slice", "Slice", "⌃⇧S")],
    &[(T::Rect, "square", "Rectangle", "R"), (T::Line, "d-line", "Line", "L"), (T::Arrow, "move-up-right", "Arrow", "⇧L"), (T::Oval, "circle", "Ellipse", "O"), (T::Poly, "d-poly", "Polygon", ""), (T::Star, "star", "Star", ""), (T::Image, "image", "Image…", "⇧⌘K")],
    &[(T::Pen, "pen-tool", "Pen", "P"), (T::Pencil, "pencil", "Pencil", "⇧P")],
    &[(T::Text, "d-text", "Text", "T"), (T::OnPath, "d-onpath", "Text on path", "")],
    &[(T::Remark, "d-remark", "Comment", "C"), (T::Note, "d-note", "Sticky note", "S")],
    &[(T::Helper, "sparkles", "Helper", "⌘J")],
];
const MODES: [(&str, &str); 3] = [("d-brush", "Draw"), ("d-ruler", "Design"), ("code", "Dev Mode")];
struct Open {
    d: Doc,
    name: String,
    file: Option<PathBuf>,
    page: usize,
    zoom: f32,
    pan: P,
    sel: Vec<u64>,
    past: Vec<(Vec<Page>, Vec<u64>)>,
    next: Vec<(Vec<Page>, Vec<u64>)>,
    changed: bool,
    rev: u64,
    kept: std::time::Instant,
    team: Option<Team>,
}
#[derive(Clone)]
enum Grab {
    Pan(P, P),
    /// Where it began, and everything as it was
    Move(P, Vec<Node>, bool),
    /// Which side: 1 left, 2 right, 4 top, 8 bottom
    Size(u8, P, Vec<Node>, (f32, f32, f32, f32)),
    Turn(P, f32, f32),
    Band(P, Vec<u64>),
    /// A new shape is being pulled up
    Make(u64, P),
    Hand(u64),
    /// Point, and which part of it: 0 itself, 1 and 2 its handles
    Point(usize, usize, u8),
    Layer(u64, f32),
}
#[derive(Clone, Copy, PartialEq)]
enum At { Fill(usize), Stroke(usize), Effect(usize), Back }
pub struct Design {
    open: Vec<Open>,
    tab: Option<usize>,
    tool: T,
    last: [usize; 7],
    mode: usize,
    menu: Option<usize>,
    grab: Option<Grab>,
    drip: Drip,
    drip2: Drip,
    /// What the canvas looks like now, and what it was drawn from
    view: Option<((u64, usize, i32, i32, i32, u32, u32), Arc<Pixmap>)>,
    slow: f32,
    typing: Option<(u64, usize)>,
    edit: (u64, String),
    color: Option<(At, usize, [f32; 3], f32)>,
    pen: Option<u64>,
    guides: Vec<(bool, f32)>,
    clip: Vec<Node>,
    left: bool,
    right: bool,
    play: Option<(u64, f32, Option<u64>)>,
    name: Option<(u64, String)>,
    shelf: Option<Vec<(PathBuf, String, Option<Arc<Pixmap>>)>>,
    note: (String, f32),
    ask: Option<(String, String)>,
    scale: f32,
    form: usize,
    mixer: Option<(u32, Arc<Pixmap>)>,
    hues: Arc<Pixmap>,
    area: R,
    fresh: bool,
    /// The panel for working together is out
    sharing: bool,
    code: String,
    me: String,
    pub keeps: bool,
}
fn home() -> Option<PathBuf> { crate::plat::known("Documents").map(|p| Path::new(&p).join("Simple Design")) }
fn c4(c: Col) -> Rgba { [c.0, c.1, c.2, c.3] }
fn col(c: Rgba) -> Col { Col(c[0], c[1], c[2], c[3]) }
fn whole(v: f32) -> f32 { (v * 2.).round() / 2. }
fn said(v: f32) -> String { let s = format!("{v:.2}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }
impl Open {
    fn new(d: Doc, name: &str) -> Open { Open { d, name: name.into(), file: None, page: 0, zoom: 1., pan: (0., 0.), sel: vec![], past: vec![], next: vec![], changed: false, rev: 1, kept: std::time::Instant::now(), team: None } }
    fn nodes(&self) -> &Vec<Node> { &self.d.pages[self.page.min(self.d.pages.len() - 1)].nodes }
    fn nodes_mut(&mut self) -> &mut Vec<Node> { let i = self.page.min(self.d.pages.len() - 1); &mut self.d.pages[i].nodes }
    fn mark(&mut self) {
        self.past.push((self.d.pages.clone(), self.sel.clone()));
        if self.past.len() > 120 { self.past.remove(0); }
        self.next.clear();
        self.touch()
    }
    fn touch(&mut self) { self.changed = true; self.rev += 1 }
    fn settle(&mut self) { dz::settle(self.nodes_mut()); self.touch() }
    fn back(&mut self, on: bool) {
        let (a, b) = if on { (&mut self.next, &mut self.past) } else { (&mut self.past, &mut self.next) };
        if let Some((p, s)) = a.pop() { b.push((std::mem::replace(&mut self.d.pages, p), std::mem::replace(&mut self.sel, s))); self.page = self.page.min(self.d.pages.len() - 1); self.touch() }
    }
    fn one(&self) -> Option<&Node> { dz::find(self.nodes(), *self.sel.first()?) }
    /// The box around everything chosen, on the page.
    fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.sel.iter().filter_map(|i| Some(dz::around(&dz::way(self.nodes(), *i)?, dz::find(self.nodes(), *i)?.w, dz::find(self.nodes(), *i)?.h))).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    }
    fn fit(&mut self, a: R, b: Option<(f32, f32, f32, f32)>) {
        let all = b.or_else(|| self.nodes().iter().map(|n| dz::around(&n.way(), n.w, n.h)).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))));
        let Some(b) = all else { (self.zoom, self.pan) = (1., (0., 0.)); return };
        self.zoom = (a.w * 0.86 / (b.2 - b.0).max(1.)).min(a.h * 0.80 / (b.3 - b.1).max(1.)).clamp(0.02, 4.);
        self.pan = (-(b.0 + b.2) / 2. * self.zoom, -(b.1 + b.3) / 2. * self.zoom)
    }
}
impl Design {
    pub fn new(what: &str) -> Design {
        let hues = Pixmap::from_vec((0..180).flat_map(|i| { let c = from_hsv([i as f32 / 180., 1., 1.]); [c.0, c.1, c.2, 255] }).collect(), tiny_skia::IntSize::from_wh(180, 1).unwrap()).unwrap();
        let mut d = Design { open: vec![], tab: None, tool: T::Move, last: [0; 7], mode: 1, menu: None, grab: None, drip: Drip::default(), drip2: Drip::default(), view: None, slow: 0., typing: None, edit: (0, String::new()), color: None, pen: None, guides: vec![], clip: vec![], left: true, right: true, play: None, name: None, shelf: None, note: (String::new(), 0.), ask: None, scale: 1., form: 0, mixer: None, hues: Arc::new(hues), area: R::default(), fresh: true, sharing: false, code: String::new(), me: String::new(), keeps: true };
        if !what.is_empty() { d.load(Path::new(what)) }
        d
    }
    fn cur(&mut self) -> Option<&mut Open> { let i = self.tab?; self.open.get_mut(i) }
    fn say(&mut self, s: &str) { self.note = (s.into(), 3.5) }
    fn start(&mut self, d: Doc, name: &str, file: Option<PathBuf>) {
        let mut o = Open::new(d, name);
        o.file = file;
        if let Some(c) = o.d.room.clone().filter(|_| self.keeps) { o.d.next = far(); o.team = Team::new(&c, &self.me) }
        self.open.push(o);
        self.tab = Some(self.open.len() - 1);
        self.fresh = true
    }
    fn load(&mut self, p: &Path) {
        if let Some(i) = self.open.iter().position(|o| o.file.as_deref() == Some(p)) { self.tab = Some(i); return }
        let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or("Untitled".into());
        let Ok(b) = std::fs::read(p) else { return self.say("This file can't be read.") };
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(dz::ENDING)) {
            match Doc::open(&b) { Ok(d) => self.start(d, &name, Some(p.into())), Err(e) => self.say(&e) }
            return
        }
        // a picture lands in the design that is open, or begins one
        let Some(m) = decode(&b, 6000) else { return self.say("This kind of file can't be opened here.") };
        if self.tab.is_none() { self.start(Doc::new(), &name, None) }
        let Some(o) = self.cur() else { return };
        o.mark();
        let (w, h) = (m.width() as f32, m.height() as f32);
        let k = (900. / w.max(h)).min(1.);
        let at = (-o.pan.0 / o.zoom - w * k / 2., -o.pan.1 / o.zoom - h * k / 2.);
        let id = o.d.id();
        let pic = o.d.picture(m);
        o.nodes_mut().push(Node { id, name, x: at.0.round(), y: at.1.round(), w: (w * k).round(), h: (h * k).round(), fills: vec![Paint { fill: Fill::Image(pic, 0), ..Default::default() }], ..Default::default() });
        o.sel = vec![id];
        o.touch();
        self.tool = T::Move
    }
    fn keep(&mut self, i: usize) {
        if !self.keeps { return }
        let Some(o) = self.open.get_mut(i).filter(|o| o.changed) else { return };
        let Some(to) = o.file.clone().or_else(|| { let d = home().filter(|d| std::fs::create_dir_all(d).is_ok())?; Some(crate::views::finder::unique(&d, &o.name, dz::ENDING)) }) else { return self.say("Your Documents folder can't be written to.") };
        match o.d.save(&to) {
            Ok(()) => { o.name = to.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); (o.file, o.changed) = (Some(to), false); self.shelf = None }
            Err(e) => self.say(&format!("It couldn't be saved: {e}")),
        }
    }
    fn pick(&mut self, t: T) {
        if t == T::Helper { self.ask = if self.ask.is_some() { None } else { Some(Default::default()) }; return }
        (self.tool, self.menu, self.pen, self.typing) = (t, None, None, None);
        for (i, g) in GROUPS.iter().enumerate() { if let Some(k) = g.iter().position(|x| x.0 == t) { self.last[i] = k } }
        if matches!(t, T::Pen | T::Pencil) { self.color = None }
    }
    /// Changes everything that is chosen.
    fn all(&mut self, f: impl Fn(&mut Node)) {
        let Some(o) = self.cur() else { return };
        if o.sel.is_empty() { return }
        o.mark();
        for id in o.sel.clone() { if let Some(n) = dz::find_mut(o.nodes_mut(), id) { f(n) } }
        o.settle()
    }
    fn hold(&mut self, kind: Kind, name: &str) {
        let Some(o) = self.cur() else { return };
        if o.sel.is_empty() { return }
        o.mark();
        // in the order they lie on each other, wherever the first one is
        let Some((up, _)) = dz::above(o.nodes(), o.sel[0]) else { return };
        let mut ids = o.sel.clone();
        fn order(l: &[Node], ids: &[u64], v: &mut Vec<u64>) { for n in l { if ids.contains(&n.id) { v.push(n.id) } else { order(&n.kids, ids, v) } } }
        let mut v = vec![];
        order(o.nodes(), &ids, &mut v);
        ids = v;
        let base = up.and_then(|u| dz::way(o.nodes(), u)).unwrap_or_default().invert().unwrap_or_default();
        let mut kids = vec![];
        for i in ids {
            let w = dz::way(o.nodes(), i).unwrap_or_default();
            if let Some(mut n) = dz::take(o.nodes_mut(), i) { let c = around_mid(&base.pre_concat(w), n.w, n.h); (n.x, n.y) = (c.0 - n.w / 2., c.1 - n.h / 2.); kids.push(n) }
        }
        let id = o.d.id();
        let mut g = Node { id, name: name.into(), kind: kind.clone(), kids, shut: false, ..Default::default() };
        dz::refit(&mut g);
        if matches!(kind, Kind::Bool(_)) { g.fills = g.kids.first().map(|k| k.fills.clone()).unwrap_or_default() }
        if kind == Kind::Frame { g.clip = true; g.fills = vec![Paint::solid([255; 4])] }
        if let Some(l) = dz::list_mut(o.nodes_mut(), up) { l.push(g) }
        o.sel = vec![id];
        o.settle()
    }
    fn apart(&mut self) {
        let Some(o) = self.cur() else { return };
        o.mark();
        let mut now = vec![];
        for id in o.sel.clone() {
            let Some((up, at)) = dz::above(o.nodes(), id) else { continue };
            if !dz::find(o.nodes(), id).is_some_and(|n| n.holds()) { now.push(id); continue }
            let Some(g) = dz::take(o.nodes_mut(), id) else { continue };
            let t = g.way();
            let Some(l) = dz::list_mut(o.nodes_mut(), up) else { continue };
            for (i, mut k) in g.kids.into_iter().enumerate() {
                let c = around_mid(&t.pre_concat(k.way()), k.w, k.h);
                (k.x, k.y, k.turn) = (c.0 - k.w / 2., c.1 - k.h / 2., k.turn + g.turn);
                now.push(k.id);
                l.insert((at + i).min(l.len()), k)
            }
        }
        o.sel = now;
        o.settle()
    }
    fn drop_all(&mut self) {
        let Some(o) = self.cur() else { return };
        if o.sel.is_empty() { return }
        o.mark();
        for id in std::mem::take(&mut o.sel) { dz::take(o.nodes_mut(), id); }
        o.settle();
        self.pen = None
    }
    fn paste(&mut self, off: f32) {
        let l = self.clip.clone();
        let Some(o) = self.cur() else { return };
        if l.is_empty() { return }
        o.mark();
        let mut now = vec![];
        for n in &l { let mut n = o.d.twin(n); n.x += off; n.y += off; now.push(n.id); o.nodes_mut().push(n) }
        o.sel = now;
        o.settle()
    }
    fn copy(&mut self) {
        let Some(o) = self.cur() else { return };
        let l: Vec<Node> = o.sel.iter().filter_map(|i| { let mut n = dz::find(o.nodes(), *i)?.clone(); let w = dz::way(o.nodes(), *i)?; let c = around_mid(&w, n.w, n.h); (n.x, n.y) = (c.0 - n.w / 2., c.1 - n.h / 2.); Some(n) }).collect();
        if !l.is_empty() { self.clip = l }
    }
    fn stack(&mut self, up: bool, far: bool) {
        let Some(o) = self.cur() else { return };
        o.mark();
        for id in o.sel.clone() {
            let Some((p, i)) = dz::above(o.nodes(), id) else { continue };
            let Some(l) = dz::list_mut(o.nodes_mut(), p) else { continue };
            let n = l.remove(i);
            let to = match (up, far) { (true, true) => l.len(), (true, _) => (i + 1).min(l.len()), (_, true) => 0, _ => i.saturating_sub(1) };
            l.insert(to, n)
        }
        o.settle()
    }
    /// Lines up: 0 left, 1 middle, 2 right, 3 top, 4 middle, 5 bottom, 6 and 7 the same room between them.
    fn line_up(&mut self, how: usize) {
        let Some(o) = self.cur() else { return };
        // one alone goes by the frame it is in
        let one = o.sel.len() == 1;
        let b = if one { let Some((Some(u), _)) = dz::above(o.nodes(), o.sel[0]) else { return }; let n = dz::find(o.nodes(), u).unwrap(); dz::around(&dz::way(o.nodes(), u).unwrap(), n.w, n.h) } else { let Some(b) = o.bounds() else { return }; b };
        o.mark();
        let mut l: Vec<(u64, (f32, f32, f32, f32))> = o.sel.iter().filter_map(|i| { let n = dz::find(o.nodes(), *i)?; Some((*i, dz::around(&dz::way(o.nodes(), *i)?, n.w, n.h))) }).collect();
        let mut go = |id: u64, dx: f32, dy: f32| if let Some(n) = dz::find_mut(o.nodes_mut(), id) { n.x += dx; n.y += dy };
        if how < 6 {
            for (id, c) in l { match how { 0 => go(id, b.0 - c.0, 0.), 1 => go(id, (b.0 + b.2 - c.0 - c.2) / 2., 0.), 2 => go(id, b.2 - c.2, 0.), 3 => go(id, 0., b.1 - c.1), 4 => go(id, 0., (b.1 + b.3 - c.1 - c.3) / 2.), _ => go(id, 0., b.3 - c.3) } }
        } else if l.len() > 2 {
            let wide = how == 6;
            l.sort_by(|p, q| if wide { p.1 .0.total_cmp(&q.1 .0) } else { p.1 .1.total_cmp(&q.1 .1) });
            let used: f32 = l.iter().map(|c| if wide { c.1 .2 - c.1 .0 } else { c.1 .3 - c.1 .1 }).sum();
            let gap = (if wide { b.2 - b.0 } else { b.3 - b.1 } - used) / (l.len() - 1) as f32;
            let mut at = if wide { b.0 } else { b.1 };
            for (id, c) in l { if wide { go(id, at - c.0, 0.); at += c.2 - c.0 + gap } else { go(id, 0., at - c.1); at += c.3 - c.1 + gap } }
        }
        o.settle()
    }
    fn export(&mut self) {
        let (k, form) = (self.scale, self.form);
        let Some(d) = home().filter(|d| std::fs::create_dir_all(d).is_ok()) else { return self.say("Your Documents folder can't be written to.") };
        let Some(o) = self.cur() else { return };
        let ids: Vec<Option<u64>> = if o.sel.is_empty() { vec![None] } else { o.sel.iter().map(|i| Some(*i)).collect() };
        let mut done = vec![];
        for id in ids {
            let name = id.and_then(|i| dz::find(o.nodes(), i)).map_or(o.name.clone(), |n| label(n));
            let name: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).take(60).collect();
            let b = if form == 2 { dz::svg(&o.d, o.page, id).map(|s| s.into_bytes()) } else {
                dz::export(&o.d, o.page, id, k).and_then(|p| if form == 0 { p.encode_png().ok() } else { let mut q = Pixmap::new(p.width(), p.height())?; q.fill(tiny_skia::Color::WHITE); q.draw_pixmap(0, 0, p.as_ref(), &Default::default(), Default::default(), None); crate::pictures::to_jpeg(&q, 94).ok() })
            };
            let to = crate::views::finder::unique(&d, &name, ["png", "jpg", "svg"][form]);
            if b.is_some_and(|b| std::fs::write(&to, b).is_ok()) { done.push(to.file_name().unwrap_or_default().to_string_lossy().to_string()) }
        }
        self.say(&if done.is_empty() { "It couldn't be exported.".into() } else { format!("Saved in Documents, Simple Design: {}", done.join(", ")) })
    }
}
fn around_mid(t: &Transform, w: f32, h: f32) -> P { let b = dz::around(t, w, h); ((b.0 + b.2) / 2., (b.1 + b.3) / 2.) }
fn label(n: &Node) -> String {
    if !n.name.is_empty() { return n.name.clone() }
    if let Some(w) = n.words().filter(|w| !w.text.trim().is_empty()) { return w.text.lines().next().unwrap_or("").chars().take(40).collect() }
    match &n.kind { Kind::Frame => "Frame", Kind::Group => "Group", Kind::Section => "Section", Kind::Slice => "Slice", Kind::Rect => "Rectangle", Kind::Oval => "Ellipse", Kind::Poly(_) => "Polygon", Kind::Star(..) => "Star", Kind::Line(a) => if *a { "Arrow" } else { "Line" }, Kind::Path(_) => "Path", Kind::Text(_) => "Text", Kind::Bool(o) => ["Union", "Subtract", "Intersect", "Exclude"][(*o as usize).min(3)], Kind::Note(_) => "Sticky note", Kind::Remark(_) => "Comment" }.into()
}
fn sign(n: &Node) -> &'static str {
    match &n.kind { Kind::Frame => if n.flow.is_some() { "list" } else { "d-frame" }, Kind::Group => "layers", Kind::Section => "d-section", Kind::Slice => "d-slice", Kind::Oval => "circle", Kind::Poly(_) => "d-poly", Kind::Star(..) => "star", Kind::Line(a) => if *a { "move-up-right" } else { "d-line" }, Kind::Path(_) => "pen-tool", Kind::Text(_) => "d-text", Kind::Bool(_) => "d-union", Kind::Note(_) => "d-note", Kind::Remark(_) => "d-remark", Kind::Rect => if n.fills.iter().any(|f| matches!(f.fill, Fill::Image(..))) { "image" } else { "square" } }
}
include!("design/panels.rs");
include!("design/canvas.rs");
include!("design/helper.rs");
include!("design/team.rs");
impl Tool for Design {
    fn draw(&mut self, ui: &mut Ui, k: &Kit) { self.window(ui, k) }
    fn fresh(&mut self) -> bool { self.open.iter().any(|o| o.team.as_ref().is_some_and(|t| t.news())) }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        let n: usize = v.parse().unwrap_or(0);
        match k {
            "file" => self.load(Path::new(v)),
            "new" => self.start(Doc::new(), "Untitled", None),
            "blend" => self.all(|x| x.blend = n as u8),
            "glass" => self.all(|x| for (i, f) in x.fx.iter_mut().enumerate() { if let Effect::Glass(g) = &mut f.e { if i == n / 10 { *g = g.turned((n % 10) as u8) } } }),
            "effect" => self.all(|x| x.fx.push(Fx { on: true, e: Effect::make(n) })),
            "weight" => self.all(|x| if let Some(w) = x.words_mut() { w.weight = n as u16 }),
            "fill" => self.kind_of_fill(n),
            "group" => self.hold(Kind::Group, "Group"),
            "frame" => self.hold(Kind::Frame, "Frame"),
            "apart" => self.apart(),
            "bool" => self.hold(Kind::Bool(n as u8), ""),
            "front" => self.stack(true, n == 1),
            "back" => self.stack(false, n == 1),
            "delete" => self.drop_all(),
            "copy" => self.copy(),
            "paste" => self.paste(20.),
            "twin" => { self.copy(); self.paste(20.) }
            "scale" => self.scale = v.parse().unwrap_or(1.),
            "form" => self.form = n.min(2),
            "export" => self.export(),
            "zoom" => { let a = self.area; if let Some(o) = self.cur() { if n == 0 { o.fit(a, None) } else { let c = n as f32 / 100. / o.zoom; o.zoom *= c; o.pan = (o.pan.0 * c, o.pan.1 * c) } } }
            "page-drop" => if let Some(o) = self.cur() { if o.d.pages.len() > 1 && n < o.d.pages.len() { o.mark(); o.d.pages.remove(n); o.page = o.page.min(o.d.pages.len() - 1); o.sel.clear() } },
            "link" => { let id = v.parse::<u64>().ok(); self.all(|x| x.link = id) }
            "style" => { if let Some(p) = self.cur().and_then(|o| o.d.styles.get(n).map(|s| s.1.clone())) { self.all(|x| x.fills = vec![p.clone()]) } }
            "style-add" => if let Some(o) = self.cur() { if let Some(p) = o.one().and_then(|n| n.fills.first().cloned()) { let c = o.d.styles.len() + 1; o.d.styles.push((format!("Style {c}"), p)); o.touch() } },
            "style-drop" => if let Some(o) = self.cur() { if n < o.d.styles.len() { o.d.styles.remove(n); o.touch() } },
            // for pictures of the window
            "pose" => { self.sample(); if v == "menu" { self.menu = Some(2) } else if v == "drop" { self.drip.still = Some(-1.) } else { self.ask = Some((String::new(), String::new())); if let Some(o) = self.cur() { o.sel = vec![o.nodes()[0].id] } } }
            "stop" => self.part(),
            "share" => { self.sharing = true; self.pose_team() }
            "ask" => { self.ask = Some((v.into(), String::new())); self.answer() }
            _ => {}
        }
    }
    fn bye(&mut self) { for i in 0..self.open.len() { self.keep(i) } }
    fn title(&self) -> Option<String> { self.tab.and_then(|t| self.open.get(t)).map(|o| o.name.clone()) }
    fn pretend(&mut self) { self.sample() }
}

#[cfg(test)]
mod tests {
    use super::rig::Rig;
    use super::*;
    /// Two windows on one design, with a relay of their own between them.
    #[test]
    fn two_work_on_one_design() {
        let (url, _) = crate::sender::wire::small::start();
        let code = crate::room::new_code();
        let sit = |who: &str| crate::room::Room::on(&code, who, who, vec![url.clone()], Arc::new(|| {})).unwrap();
        let rect = |id: u64, x: f32| Node { id, x, y: 10., w: 40., h: 40., fills: vec![Paint::solid([255, 0, 0, 255])], ..Default::default() };
        let mut g = [Rig::new(1100., 760.), Rig::new(1100., 760.)];
        let mut a = Design::new("");
        let mut b = Design::new("");
        for (d, who, own) in [(&mut a, "aaaaa", true), (&mut b, "bbbbb", false)] {
            d.keeps = false;
            let mut doc = Doc::new();
            doc.pages[0].nodes = if own { vec![rect(1, 0.), rect(2, 100.)] } else { vec![] };
            doc.next = far();
            d.start(doc, "x", None);
            d.open[0].team = Some(Team { own, ..Team::with(sit(who)) })
        }
        let mut both = |a: &mut Design, b: &mut Design, what: &str, ok: &dyn Fn(&Design, &Design) -> bool| {
            let t = std::time::Instant::now();
            while !ok(a, b) { assert!(t.elapsed().as_secs() < 90, "{what} never happened"); g[0].frame(a); g[1].frame(b); std::thread::sleep(std::time::Duration::from_millis(10)) }
        };
        let same = |a: &Design, b: &Design| a.open[0].d.pages == b.open[0].d.pages;
        both(&mut a, &mut b, "the first sight", &|a, b| same(a, b) && b.open[0].nodes().len() == 2);
        // both change something at the same moment
        a.open[0].mark();
        a.open[0].nodes_mut()[0].x = 333.;
        b.open[0].mark();
        b.open[0].nodes_mut()[1].y = 77.;
        b.open[0].nodes_mut().push(rect(9_000_001, 5.));
        both(&mut a, &mut b, "both changes", &|a, b| same(a, b) && a.open[0].nodes().len() == 3 && a.open[0].nodes()[0].x == 333. && a.open[0].nodes()[1].y == 77.);
        // going back takes back only one's own
        a.open[0].back(false);
        a.open[0].rev += 1;
        both(&mut a, &mut b, "going back", &|a, b| same(a, b) && b.open[0].nodes()[0].x == 0. && b.open[0].nodes().len() == 3 && b.open[0].nodes()[1].y == 77.);
        both(&mut a, &mut b, "seeing each other", &|a, b| a.open[0].team.as_ref().unwrap().people.len() == 1 && b.open[0].team.as_ref().unwrap().people.len() == 1);
    }
}
