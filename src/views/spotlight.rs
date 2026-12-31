use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::{Arc, Mutex};
mod glass;
mod grid;

pub struct Hit {
    group: &'static str,
    title: String,
    sub: String,
    icon: (String, String, String),
    file: Option<bool>,
    sym: &'static str,
    cmd: Cmd,
}
pub type Index = Arc<Mutex<Vec<(String, String, bool)>>>;
#[derive(Default)]
pub struct Spotlight {
    pub q: String,
    last: String,
    plug: usize,
    hits: Vec<Hit>,
    /// Shows only one kind, on the glass looks; and how many kinds there are to choose from
    only: String,
    kinds: Vec<&'static str>,
    sel: usize,
    pub index: Index,
    /// The glass one: seconds since it opened, how far its list is out, and which part or app it looks in
    t: f32,
    shown: f32,
    part: usize,
    inside: Option<(String, String)>,
    /// The second lines of the answers
    subs: Vec<String>,
    mine: Option<Vec<glass::Mine>>,
    /// One of the four parts was chosen with the arrow keys
    picked: bool,
    /// The microphone is on
    hears: bool,
    /// Opened from the Apps button: all apps are under it. Which sort of them, how far the sorts are moved, and the menu
    grid: bool,
    sort: Option<usize>,
    chips: f32,
    menu: bool,
}
/// Walks the user's folders in the background so file search is instant.
pub fn build_index(ix: Index) {
    std::thread::spawn(move || {
        let mut out = vec![];
        for k in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"] {
            let Some(root) = crate::plat::known(k) else { continue };
            let mut st = vec![(std::path::PathBuf::from(root), 0)];
            while let Some((d, n)) = st.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') || name == "node_modules" || name == "target" || name == "desktop.ini" {
                        continue;
                    }
                    let dir = e.file_type().map_or(false, |t| t.is_dir());
                    if dir && n < 6 {
                        st.push((e.path(), n + 1))
                    }
                    out.push((name, e.path().to_string_lossy().into(), dir));
                    if out.len() >= 60000 {
                        break;
                    }
                }
                if out.len() >= 60000 {
                    break;
                }
            }
        }
        *ix.lock().unwrap() = out;
    });
}
/// Arithmetic with + - * / ^ % and parentheses.
pub fn calc(s: &str) -> Option<f64> {
    struct P<'a>(std::iter::Peekable<std::str::Chars<'a>>, usize);
    impl P<'_> {
        fn sum(&mut self) -> Option<f64> {
            let mut a = self.mul()?;
            loop {
                match self.0.peek() {
                    Some('+') => {
                        self.0.next();
                        self.1 += 1;
                        a += self.mul()?
                    }
                    Some('-') => {
                        self.0.next();
                        self.1 += 1;
                        a -= self.mul()?
                    }
                    _ => return Some(a),
                }
            }
        }
        fn mul(&mut self) -> Option<f64> {
            let mut a = self.pow()?;
            loop {
                let c = *self.0.peek().unwrap_or(&' ');
                if !matches!(c, '*' | '/' | '%' | '×' | '÷') {
                    return Some(a);
                }
                self.0.next();
                self.1 += 1;
                let b = self.pow()?;
                a = match c {
                    '*' | '×' => a * b,
                    '%' => a % b,
                    _ => a / b,
                }
            }
        }
        fn pow(&mut self) -> Option<f64> {
            let neg = self.0.peek() == Some(&'-');
            if neg {
                self.0.next();
                return Some(-self.pow()?);
            }
            let a = self.atom()?;
            if self.0.peek() == Some(&'^') {
                self.0.next();
                self.1 += 1;
                return Some(a.powf(self.pow()?));
            }
            Some(a)
        }
        fn atom(&mut self) -> Option<f64> {
            if self.0.peek() == Some(&'(') {
                self.0.next();
                let v = self.sum()?;
                return (self.0.next() == Some(')')).then_some(v);
            }
            let mut t = String::new();
            while let Some(c) = self.0.peek().filter(|c| c.is_ascii_digit() || **c == '.') {
                t.push(*c);
                self.0.next();
            }
            t.parse().ok()
        }
    }
    let t: String = s.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    let mut p = P(t.chars().peekable(), 0);
    let v = p.sum()?;
    (p.0.next().is_none() && p.1 > 0 && v.is_finite()).then_some(v)
}
fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Files keep the names people gave them.
fn named(h: &Hit) -> std::borrow::Cow<'_, str> { if h.file.is_some() { crate::tongue::folder(&h.title) } else { h.title.as_str().into() } }
/// How well a name goes with what was typed, in English and in the language of the person.
fn score(n: &str, q: &str) -> i32 {
    let s = score_in(n, q);
    if crate::tongue::english() || s == 0 { s } else { s.min(score_in(&crate::tongue::tr(n), q)) }
}
fn score_in(n: &str, q: &str) -> i32 {
    let n = n.to_lowercase();
    if n == q {
        0
    } else if n.starts_with(q) {
        1
    } else if n.split([' ', '-', '_', '.']).any(|w| w.starts_with(q)) {
        2
    } else if n.contains(q) {
        3
    } else {
        // initials: "vsc" finds Visual Studio Code
        let ini: String = n.split(' ').filter_map(|w| w.chars().next()).collect();
        if q.len() > 1 && ini.starts_with(q) {
            2
        } else {
            99
        }
    }
}
impl Spotlight {
    pub fn new(index: Index) -> Spotlight {
        Spotlight { index, ..Default::default() }
    }
    fn height(&self) -> f32 {
        if self.hits.is_empty() {
            return 0.;
        }
        let mut h = 14.;
        let mut g = "";
        for x in &self.hits {
            if x.group != g {
                h += 26.;
                g = x.group
            }
            h += 40.
        }
        h
    }
    pub fn bounds(&self, cx: &Cx) -> R {
        if self.grid { return Self::grid_bounds(cx) }
        if cx.th.liquid && cx.th.fam == crate::config::Fam::Mac { return Self::glass_bounds(cx) }
        if cx.th.aqua() {
            // a menu under the bar's magnifier
            return r(cx.screen.0 - 560., cx.th.bar_h, 560., (cx.screen.1 - cx.th.bar_h - 10.).min(700.));
        }
        // fixed height so typing never resizes the surface
        r(cx.screen.0 / 2. - 340. - 50., cx.screen.1 * 0.20 - 50., 780., (cx.screen.1 * 0.8 + 40.).min(640.))
    }
    fn search(&mut self, cx: &Cx) {
        self.hits.clear();
        self.sel = 0;
        let q = self.q.trim().to_lowercase();
        if q.is_empty() {
            return;
        }
        if let Some(v) = calc(&q) {
            let t = format!("{}", (v * 1e10).round() / 1e10);
            self.hits.push(Hit { group: "Calculator", title: format!("= {t}"), sub: "Return to copy".into(), icon: Default::default(), file: None, sym: "calculator", cmd: Cmd::FinderAct(format!("copytext:{t}")) });
        }
        let own = [("finder", cx.th.app_name("finder"), Cmd::Finder("".into())), ("settings", cx.th.app_name("settings"), Cmd::Settings("".into())), ("sysmon", "System Monitor", Cmd::SysMon)];
        let mut a: Vec<(i32, Hit)> = vec![];
        if cx.sys.plug_hits.0 == q {
            for h in &cx.sys.plug_hits.1 {
                self.hits.push(Hit { group: "Plugins", title: h.title.clone(), sub: h.sub.clone(), icon: Default::default(), file: None, sym: "puzzle", cmd: h.action.as_ref().map_or(Cmd::Dismiss, |a| Cmd::PluginAct(h.id.clone(), a.clone())) })
            }
        }
        for (k, n, c) in own {
            let s = score(n, &q);
            if s < 99 {
                a.push((s, Hit { group: "Applications", title: n.into(), sub: String::new(), icon: (k.into(), n.into(), String::new()), file: None, sym: "", cmd: c }))
            }
        }
        for x in cx.sys.apps.iter() {
            let s = score(&x.name, &q);
            if s < 99 {
                a.push((s, Hit { group: "Applications", title: x.name.clone(), sub: String::new(), icon: (x.key.clone(), x.name.clone(), x.path.clone()), file: None, sym: "", cmd: Cmd::Launch(x.key.clone(), x.path.clone()) }))
            }
        }
        a.sort_by_key(|x| (x.0, x.1.title.len()));
        self.hits.extend(a.into_iter().take(5).map(|x| x.1));
        for (n, i, _) in super::settings::PANES.iter().filter(|p| score(p.0, &q) < 3).take(2) {
            self.hits.push(Hit { group: "System Settings", title: n.to_string(), sub: String::new(), icon: Default::default(), file: None, sym: i, cmd: Cmd::Settings(n.to_string()) })
        }
        if q.len() > 2 && !crate::plat::mac() {
            let (a, b) = crate::perf::find(&q);
            for t in a.into_iter().take(2) {
                self.hits.push(Hit { group: "System Settings", title: t.name.into(), sub: t.page.into(), icon: Default::default(), file: None, sym: "sliders-horizontal", cmd: Cmd::Settings(t.page.into()) })
            }
            for l in b.into_iter().take(2) {
                self.hits.push(Hit { group: "System Settings", title: l.1.into(), sub: "Windows".into(), icon: Default::default(), file: None, sym: "external-link", cmd: Cmd::Uri(l.3.into()) })
            }
        }
        if q.len() > 1 {
            let ix = self.index.lock().unwrap();
            let mut f: Vec<(i32, &(String, String, bool))> = ix.iter().map(|x| (score(&x.0, &q), x)).filter(|x| x.0 < 4).collect();
            f.sort_by_key(|x| (x.0, x.1 .0.len()));
            for (_, (n, p, d)) in f.into_iter().take(4) {
                let par = std::path::Path::new(p).parent().and_then(|x| x.file_name()).map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                self.hits.push(Hit { group: if *d { "Folders" } else { "Files" }, title: n.clone(), sub: par, icon: (p.clone(), n.clone(), String::new()), file: Some(*d), sym: "", cmd: if *d { Cmd::Finder(p.clone()) } else { Cmd::Open(p.clone()) } })
            }
            self.hits.sort_by_key(|h| match h.group { "Calculator" | "Plugins" => 0, "Applications" => 1, "System Settings" => 2, "Folders" => 3, _ => 4 });
        }
        self.hits.push(Hit { group: "Web", title: format!("Search the web for “{}”", self.q.trim()), sub: String::new(), icon: Default::default(), file: None, sym: "globe", cmd: Cmd::Uri(format!("https://www.google.com/search?q={}", enc(self.q.trim()))) });
    }
    /// Leaves one kind of answer, if one was chosen. The web is always there.
    fn narrow(&mut self) {
        self.kinds.clear();
        for h in &self.hits {
            if !self.kinds.contains(&h.group) && h.group != "Web" { self.kinds.push(h.group) }
        }
        if !self.kinds.contains(&self.only.as_str()) { self.only.clear() }
        if !self.only.is_empty() {
            let o = std::mem::take(&mut self.only);
            self.hits.retain(|h| h.group == o || h.group == "Web");
            self.only = o
        }
    }
    /// Spotlight until Monterey: a list with a preview beside it (`one` for the single list of the last two),
    /// or, on Mavericks, a menu that hangs from the bar.
    fn older(&mut self, ui: &mut Ui, one: bool) {
        let th = ui.cx.th.clone();
        let aqua = th.aqua();
        let b = self.bounds(ui.cx);
        ui.m.focus = hid("spot", 0);
        let n = self.hits.len();
        if ui.key(Key::Down) && n > 0 {
            self.sel = (self.sel + 1).min(n - 1)
        }
        if ui.key(Key::Up) {
            self.sel = self.sel.saturating_sub(1)
        }
        if ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        let mut go = (ui.key(Key::Enter) && n > 0).then_some(self.sel);
        let (rh, hh) = if aqua { (21., 0.) } else if one { (27., 24.) } else { (26., 17.) };
        let groups = { let mut g = ""; self.hits.iter().filter(|h| std::mem::replace(&mut g, h.group) != h.group).count() as f32 };
        let list_h = n as f32 * rh + groups * if aqua { 8. } else { hh } + if one { 10. } else { 0. };
        let blue = |ui: &mut Ui, q: R, k: f32| {
            if aqua { ui.c.rr_grad(q, 0., rgb(0x6c8bf0), rgb(0x264fe9), false) } else { ui.c.rr(q, k, ui.cx.th.accent.mix(rgb(0x3b7ce8), 0.4)) }
        };
        let row = |ui: &mut Ui, me: &Hit, q: R, x: f32, on: bool, small: f32| {
            let ink = if on { Col::WHITE } else { ui.cx.th.text };
            let ic = R::center(x + small / 2., q.cy(), small, small);
            let (st, dk, ac) = (ui.cx.cfg.icon_style, ui.cx.th.dark, ui.cx.th.accent);
            if let Some(d) = me.file {
                ui.cx.icons.file(ui.c, &me.icon.0, &me.icon.1, d, ic, ac)
            } else if !me.sym.is_empty() {
                ui.c.sym_w(me.sym, ic.cx(), ic.cy(), small * 0.8, ink.a(0.8), 2.)
            } else {
                ui.cx.icons.app(ui.c, &me.icon.0, &me.icon.1, &me.icon.2, ic, 1., st, dk)
            }
            let tx = x + small + 10.;
            let w = ui.c.text(r(tx, q.y, q.right() - tx - 8., q.h), &me.title, F(13., REG), ink, Al::L);
            (tx + w, ink)
        };
        if aqua {
            // under the magnifier, against the right side
            let q = r(b.right() - 36. - 430., b.y, 430., 31. + if n > 0 { list_h + 12. } else { 0. });
            ui.c.push(r(q.x - 60., q.y, q.w + 120., q.h + 60.), 1.);
            ui.panel(r(q.x, q.y - 10., q.w, q.h + 10.), 5., th.glass_menu);
            ui.c.pop();
            let head = r(q.x, q.y, q.w, 31.);
            blue(ui, head, 0.);
            ui.c.text(r(head.x, head.y, 114., 31.), "Spotlight", F(13., BOLD), Col::WHITE, Al::Rt);
            let f = r(q.x + 130., q.y + 5., 293., 21.);
            ui.c.rr(f, 10.5, Col::WHITE);
            ui.c.stroke(f, 10.5, 0.8, Col::BLACK.a(0.4));
            let keep = ui.cx.th.text;
            ui.cx.th.text = Col::BLACK.a(0.9);
            ui.field(hid("spot", 0), r(f.x + 4., f.y, f.w - 14., f.h), &mut self.q, "", F(13., REG), true);
            ui.cx.th.text = keep;
            ui.c.rect(r(q.x + 120.5, head.bottom(), 0.7, q.h - 31.), th.text.a(0.10));
            let (mut y, mut g) = (head.bottom() + 6., "");
            for (i, h) in self.hits.iter().enumerate() {
                let first = h.group != g;
                if first {
                    y += if i > 0 { 8. } else { 0. };
                    g = h.group
                }
                let w = r(q.x, y, q.w, rh);
                y += rh;
                let resp = ui.click(hid("sp", i), w);
                if resp.hover && ui.i.mouse != ui.m.press_at {
                    self.sel = i
                }
                let on = i == self.sel;
                if on {
                    blue(ui, w, 0.)
                }
                if first {
                    ui.c.text(r(w.x, w.y, 112., rh), g, F(12., REG), if on { Col::WHITE } else { th.text2 }, Al::Rt);
                }
                row(ui, h, w, q.x + 129., on, 16.);
                if resp.clicked {
                    go = Some(i)
                }
            }
        } else {
            let full = if one { list_h.min(b.h - 160.) } else { 386. };
            let vis = ui.anim(hid("spoth", 0), if n > 0 { full } else { 0. }, 22.);
            let q = r(b.x + 50., b.y + 50., 680., 56. + vis);
            ui.panel(q, if one { 11. } else { 9. }, Glass { tint: th.glass_menu.tint.a(if one { 1. } else { 1.15 }), ..th.glass_menu });
            ui.c.sym_w("search", q.x + 28., q.y + 28., 22., th.text.a(0.66), 2.1);
            ui.field(hid("spot", 0), r(q.x + 44., q.y + 8., q.w - 110., 40.), &mut self.q, "Spotlight Search", F(24., REG), true);
            if let (Some(h), false) = (self.hits.get(self.sel), self.q.is_empty()) {
                let x = q.x + 51. + raw_measure(&self.q, F(24., REG));
                if h.title.to_lowercase() != self.q.to_lowercase() && x < q.right() - 240. {
                    ui.c.text(r(x + 6., q.y + 9., q.right() - x - 60., 40.), &format!("— {}", h.title), F(14., REG), th.text2, Al::L);
                }
            }
            if n > 0 {
                ui.c.rect(r(q.x, q.y + 55.5, q.w, 0.7), th.text.a(0.14));
                let lw = if one { q.w } else { 289. };
                let v = r(q.x, q.y + 56., lw, vis);
                let id = hid("spots", 0);
                let off = ui.scroll_begin(id, v, list_h);
                let mut y = v.y - off + if one { 5. } else { 0. };
                let mut g = "";
                for (i, h) in self.hits.iter().enumerate() {
                    if h.group != g {
                        g = h.group;
                        if one {
                            if i > 0 {
                                ui.c.rect(r(q.x + 10., y + 1., q.w - 20., 0.7), th.text.a(0.10))
                            }
                            ui.c.text(r(q.x + 15., y + 4., 300., 19.), g, F(11., SEMI), th.text2, Al::L);
                        } else {
                            let k = r(v.x, y, v.w, hh);
                            ui.c.rect(k, th.text.a(0.055));
                            ui.c.text(r(k.x + 20., k.y, 260., hh), &g.to_uppercase(), F(10.5, REG), th.text.a(0.7), Al::L);
                        }
                        y += hh
                    }
                    let w = if one { r(q.x + 10., y, q.w - 20., rh) } else { r(v.x, y, v.w, rh) };
                    y += rh;
                    let resp = ui.click(hid("sp", i), w);
                    if resp.down || resp.hover && ui.i.wheel != 0. {
                        self.sel = i
                    }
                    let on = i == self.sel;
                    if on {
                        blue(ui, w, if one { 5. } else { 0. })
                    }
                    let (end, ink) = row(ui, h, w, if one { w.x + 7. } else { w.x + 19. }, on, 16.);
                    if one && !h.sub.is_empty() {
                        ui.c.text(r(end + 5., w.y, (w.right() - end - 12.).max(0.), rh), &format!("— {}", h.sub), F(13., REG), if on { ink.a(0.75) } else { th.text2 }, Al::L);
                    }
                    if resp.dbl || resp.clicked && one {
                        go = Some(i)
                    }
                }
                ui.scroll_end(id, v, list_h);
                if let (false, Some(h)) = (one, self.hits.get(self.sel)) {
                    // what is chosen, large
                    let p = r(q.x + lw, q.y + 56., q.w - lw, vis);
                    ui.c.rect(r(p.x, p.y, 0.7, p.h), th.text.a(0.14));
                    ui.c.push(p, (vis / full).min(1.));
                    let ic = R::center(p.cx(), p.y + 128., 128., 128.);
                    let (st, dk, ac) = (ui.cx.cfg.icon_style, th.dark, th.accent);
                    if let Some(d) = h.file {
                        ui.cx.icons.file(ui.c, &h.icon.0, &h.icon.1, d, ic, ac)
                    } else if !h.sym.is_empty() {
                        ui.c.sym_w(h.sym, ic.cx(), ic.cy(), 90., th.text.a(0.55), 1.4)
                    } else {
                        ui.cx.icons.app(ui.c, &h.icon.0, &h.icon.1, &h.icon.2, ic, 1., st, dk)
                    }
                    ui.c.para(r(p.x + 24., p.y + 212., p.w - 48., 24.), &named(h), F(18., REG), th.text, 24., 2, Al::C);
                    ui.c.rect(r(p.x + 40., p.y + 274., p.w - 80., 0.7), th.text.a(0.12));
                    ui.c.text(r(p.x, p.y + 284., p.cx() - p.x - 6., 18.), "Kind", F(11.5, REG), th.text2, Al::Rt);
                    ui.c.text(r(p.cx() + 6., p.y + 284., 160., 18.), if h.sub.is_empty() { h.group.trim_end_matches('s') } else { &h.sub }, F(11.5, REG), th.text, Al::L);
                    if ui.button(hid("spgo", 0), R::center(p.cx(), p.y + 332., 84., 22.), "Open", false) {
                        go = Some(self.sel)
                    }
                    ui.c.pop()
                }
            }
        }
        if self.q != self.last {
            ui.m.animating = true
        }
        if let Some(c) = go.and_then(|i| self.hits.get(i)).map(|h| h.cmd.clone()) {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(c)
        }
    }
    pub fn draw(&mut self, ui: &mut Ui) {
        if ui.cx.th.liquid && ui.cx.th.fam == crate::config::Fam::Mac { return self.draw_glass(ui) }
        let th = ui.cx.th.clone();
        let b = self.bounds(ui.cx);
        if self.q != self.last {
            self.last = self.q.clone();
            self.plug = 0;
            ui.cx.send(Cmd::PluginFind(self.q.trim().to_lowercase()));
            self.search(ui.cx);
            self.narrow()
        }
        // plugin answers arrive a moment later
        if ui.cx.sys.plug_hits.0 == self.q.trim().to_lowercase() && self.plug != ui.cx.sys.plug_hits.1.len() {
            self.plug = ui.cx.sys.plug_hits.1.len();
            let keep = self.sel;
            self.search(ui.cx);
            self.narrow();
            self.sel = keep.min(self.hits.len().saturating_sub(1))
        }
        let one = th.prefs_grid && !th.flat();
        if th.flat() || one {
            return self.older(ui, one);
        }
        // the glass ones have a row of kinds to choose from
        let row = if th.liquid && self.kinds.len() > 1 { 42. } else { 0. };
        let max = b.h - 100. - 58. - row;
        let full = self.height();
        let hh = ui.anim(hid("spoth", 0), full.min(max), 22.);
        let row = row * (hh / 60.).min(1.);
        let q = r(b.x + 50., b.y + 50., 680., 58. + row + hh);
        ui.panel(q, if th.liquid { 28. } else { th.panel_r.min(14.) }, th.glass_menu);
        ui.c.sym_w("search", q.x + 31., q.y + 29., 23., th.text.a(0.7), 2.1);
        ui.m.focus = hid("spot", 0);
        ui.field(hid("spot", 0), r(q.x + 48., q.y + 9., q.w - 70., 40.), &mut self.q, if th.fam == crate::config::Fam::Mac { "Spotlight Search" } else { "Search" }, F(23., REG), true);
        if self.q != self.last {
            ui.m.animating = true;
        }
        let n = self.hits.len();
        if ui.key(Key::Down) && n > 0 {
            self.sel = (self.sel + 1).min(n - 1)
        }
        if ui.key(Key::Up) {
            self.sel = self.sel.saturating_sub(1)
        }
        if ui.key(Key::Esc) {
            ui.cx.send(Cmd::Dismiss)
        }
        let mut go = (ui.key(Key::Enter) && n > 0).then_some(self.sel);
        if n > 0 {
            if row > 41. {
                let mut x = q.x + 18.;
                let old = self.only.clone();
                for (i, k) in std::iter::once("All").chain(self.kinds.clone()).enumerate() {
                    let on = if i == 0 { self.only.is_empty() } else { self.only == k };
                    let n = match k { "Applications" => "Apps", "System Settings" => "Settings", k => k };
                    let c = r(x, q.y + 60., measure(n, F(12.5, MED)) + 26., 28.);
                    let resp = ui.click(hid("spk", i), c);
                    ui.c.rr(c, 14., if on { th.accent } else { th.text.a(if resp.hover { 0.14 } else { 0.08 }) });
                    ui.c.text(c, n, F(12.5, MED), if on { Col::WHITE } else { th.text }, Al::C);
                    if resp.clicked { self.only = if i == 0 { String::new() } else { k.to_string() } }
                    x = c.right() + 7.
                }
                // Tab goes through them
                if ui.key(Key::Tab) {
                    let i = self.kinds.iter().position(|k| *k == self.only).map_or(0, |i| i + 1);
                    self.only = self.kinds.get(i).map_or(String::new(), |k| k.to_string())
                }
                if self.only != old {
                    self.search(ui.cx);
                    self.narrow();
                    ui.m.animating = true
                }
            }
            ui.c.rect(r(q.x, q.y + 57.5 + row, q.w, 0.6), th.sep);
            let v = r(q.x, q.y + 58. + row, q.w, hh);
            let id = hid("spots", 0);
            let off = ui.scroll_begin(id, v, full);
            let mut y = v.y + 6. - off;
            let mut g = "";
            let moved = ui.i.mouse != ui.m.press_at;
            for (i, h) in self.hits.iter().enumerate() {
                if h.group != g {
                    g = h.group;
                    ui.c.text(r(q.x + 20., y + 4., 300., 20.), g, F(11.5, SEMI), th.text2, Al::L);
                    y += 26.
                }
                let row = r(q.x + 8., y, q.w - 16., 40.);
                y += 40.;
                let resp = ui.click(hid("sp", i), row);
                if resp.down || (resp.hover && moved && ui.i.wheel != 0.) {
                    self.sel = i
                }
                let on = i == self.sel;
                if on {
                    ui.c.rr(row, if th.liquid { 14. } else { th.item_r.min(7.) }, th.accent)
                } else if resp.hover {
                    ui.c.rr(row, if th.liquid { 14. } else { th.item_r.min(7.) }, th.hover)
                }
                let ink = if on { Col::WHITE } else { th.text };
                let ic = R::center(row.x + 26., row.cy(), 32., 32.);
                let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
                if let Some(d) = h.file {
                    ui.cx.icons.file(ui.c, &h.icon.0, &h.icon.1, d, ic, th.accent)
                } else if !h.sym.is_empty() {
                    ui.c.rr(ic.inset(3.), 6.5, if on { Col::WHITE.a(0.25) } else { th.ctl });
                    ui.c.sym(h.sym, ic.cx(), ic.cy(), 16., ink)
                } else {
                    ui.cx.icons.app(ui.c, &h.icon.0, &h.icon.1, &h.icon.2, ic, 1., st, dk)
                }
                let w = ui.c.text(r(row.x + 50., row.y, row.w - 200., 40.), &named(h), F(14.5, if h.group == "Calculator" { SEMI } else { REG }), ink, Al::L);
                if !h.sub.is_empty() {
                    ui.c.text(r(row.x + 60. + w, row.y, (row.w - 70. - w).max(10.), 40.), &format!("— {}", h.sub), F(13., REG), if on { Col::WHITE.a(0.75) } else { th.text2 }, Al::L);
                }
                if resp.clicked {
                    go = Some(i)
                }
            }
            ui.scroll_end(id, v, full);
        }
        if let Some(c) = go.and_then(|i| self.hits.get(i)).map(|h| h.cmd.clone()) {
            ui.cx.send(Cmd::Dismiss);
            ui.cx.send(c)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic() {
        assert_eq!(calc("2+3*4"), Some(14.));
        assert_eq!(calc("(2+3)*4 - 2^3"), Some(12.));
        assert_eq!(calc("1,000 / 8"), Some(125.));
        assert_eq!(calc("-3+5"), Some(2.));
        assert_eq!(calc("42"), None);
        assert_eq!(calc("1/0"), None);
        assert_eq!(calc("2+"), None);
    }
    #[test]
    fn ranking() {
        assert!(score("Visual Studio Code", "vsc") < 99);
        assert!(score("Notepad", "note") < score("OneNote", "note"));
        assert_eq!(score("Paint", "xyz"), 99);
    }
}
