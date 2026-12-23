use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::{Arc, Mutex};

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
    sel: usize,
    pub index: Index,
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
fn score(n: &str, q: &str) -> i32 {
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
    pub fn draw(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        let b = self.bounds(ui.cx);
        if self.q != self.last {
            self.last = self.q.clone();
            self.plug = 0;
            ui.cx.send(Cmd::PluginFind(self.q.trim().to_lowercase()));
            self.search(ui.cx)
        }
        // plugin answers arrive a moment later
        if ui.cx.sys.plug_hits.0 == self.q.trim().to_lowercase() && self.plug != ui.cx.sys.plug_hits.1.len() {
            self.plug = ui.cx.sys.plug_hits.1.len();
            let keep = self.sel;
            self.search(ui.cx);
            self.sel = keep.min(self.hits.len().saturating_sub(1))
        }
        let max = b.h - 100. - 58.;
        let full = self.height();
        let hh = ui.anim(hid("spoth", 0), full.min(max), 22.);
        let q = r(b.x + 50., b.y + 50., 680., 58. + hh);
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
            ui.c.rect(r(q.x, q.y + 57.5, q.w, 0.6), th.sep);
            let v = r(q.x, q.y + 58., q.w, hh);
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
                let w = ui.c.text(r(row.x + 50., row.y, row.w - 200., 40.), &h.title, F(14.5, if h.group == "Calculator" { SEMI } else { REG }), ink, Al::L);
                if !h.sub.is_empty() {
                    ui.c.text(r(row.x + 60. + w, row.y, (row.w - 70. - w).max(10.), 40.), &format!("— {}", h.sub), F(13., REG), if on { Col::WHITE.a(0.75) } else { th.text2 }, Al::L);
                }
                if resp.clicked {
                    go = Some(i)
                }
            }
            ui.scroll_end(id, v, full);
        }
        if let Some(i) = go {
            let c = self.hits[i].cmd.clone();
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
