//! Spotlight of the glass looks: a dark drop to type into, and under it what there is to choose from.
use super::*;
use crate::config::{Config, Mode};

pub(super) const W: f32 = 520.;
pub(super) const BAR: f32 = 86.;
pub(super) const GAP: f32 = 11.;
const REST: f32 = 0.87;
const TALL: f32 = 410.;
const FT: F = F(22., REG);
/// The four things it can be asked for alone
pub(super) const PARTS: [(&str, &str); 4] = [("Applications", "s-apps"), ("Files", "s-files"), ("Actions", "s-actions"), ("Clipboard", "s-clips")];
/// Something of one's own that can be found: which app it is in, its number there, and what it says
pub(super) struct Mine {
    app: &'static str,
    group: &'static str,
    id: u64,
    title: String,
    sub: String,
    text: String,
    reach: (String, String),
}
fn hit(group: &'static str, title: &str, sub: &str, sym: &'static str, cmd: Cmd) -> Hit {
    Hit { group, title: title.into(), sub: sub.into(), icon: Default::default(), file: None, sym, cmd }
}
/// For what is only a switch of ours
fn turn(k: &str) -> Cmd { Cmd::PluginAct("spotlight".into(), k.into()) }
fn flip(c: &mut Config, k: &str, dark: bool) {
    match k {
        "dark" => c.mode = if dark { Mode::Light } else { Mode::Dark },
        "focus" => c.hush(),
        "silent" => c.silent = !c.silent,
        "dock" => c.dock_autohide = !c.dock_autohide,
        _ => {}
    }
}
fn actions(cx: &Cx) -> Vec<Hit> {
    let mut v = vec![];
    let app = |k: &str, a: &str| Cmd::App(k.into(), a.into());
    v.push(hit("Actions", if cx.th.dark { "Turn On Light Mode" } else { "Turn On Dark Mode" }, "Appearance", "contrast", turn("dark")));
    v.push(hit("Actions", if cx.cfg.quiet() { "Turn Off Focus" } else { "Turn On Focus" }, "Notifications", "moon", turn("focus")));
    v.push(hit("Actions", if cx.cfg.silent { "Turn Off Silent Mode" } else { "Turn On Silent Mode" }, "Notifications", "bell-off", turn("silent")));
    v.push(hit("Actions", "Take a Screenshot", "Screen", "camera", Cmd::Shot("area".into())));
    v.push(hit("Actions", "Record the Screen", "Screen", "video", Cmd::Shot("record".into())));
    v.push(hit("Actions", "New Note", "Notes", "square-pen", app("notes", "text:")));
    v.push(hit("Actions", "New Mail", "Mail", "mail-plus", app("mail", "to:")));
    v.push(hit("Actions", "New Folder on the Desktop", "Finder", "folder-plus", Cmd::MakeFolder(crate::plat::known("Desktop").unwrap_or_default())));
    v.push(hit("Actions", "Show All Windows", "Desktop", "layout-grid", Cmd::Show(Popup::MissionControl)));
    v.push(hit("Actions", if cx.cfg.dock_autohide { "Keep the Dock on Screen" } else { "Hide the Dock" }, "Desktop", "dock", turn("dock")));
    if let Some(w) = &cx.sys.wifi { v.push(hit("Actions", if w.on { "Turn Wi-Fi Off" } else { "Turn Wi-Fi On" }, "Network", "t-wifi", Cmd::Wifi(!w.on))) }
    for r in &cx.cfg.recipes { v.push(hit("Actions", &r.name, "Shortcut", crate::ways::sym(&r.sym), app("recipe", &r.id.to_string()))) }
    for i in super::super::menubar::power_items() {
        let s = match i.label.as_str() { "Sleep" => "bed-double", "Lock Screen" => "lock", "Restart…" => "rotate-cw", "Shut Down…" => "power", l if l.starts_with("Log Out") => "log-out", _ => continue };
        if let Some(c) = i.cmd { v.push(hit("Actions", &i.label, "This PC", s, *c)) }
    }
    v.push(hit("Actions", "Empty Trash…", "Finder", "trash-2", Cmd::Show(Popup::Alert("Are you sure you want to permanently erase the items in the Trash?".into(), "You can't undo this action.".into(), "Empty Trash".into(), Box::new(Cmd::EmptyTrash)))));
    v
}
/// The day something was changed, as short as it can be said.
fn day(at: i64) -> String {
    let (d, n) = (crate::clock::at(at), crate::clock::now());
    match (n.date() - d.date()).num_days() { 0 => format!("Today, {}", d.format("%-I:%M %p")), 1 => "Yesterday".into(), _ => d.format("%b %-d, %Y").to_string() }
}
#[cfg(target_arch = "wasm32")]
fn gather() -> Vec<Mine> { vec![] }
/// Notes, reminders, dates and people, for as long as Spotlight is open. Passwords are never among them.
#[cfg(not(target_arch = "wasm32"))]
fn gather() -> Vec<Mine> {
    use super::super::suite::{load, notes, people, plans};
    let mut v = vec![];
    let first = |s: &str| s.lines().map(|l| l.trim_start_matches(['#', '-', '*', ' ', '>'])).find(|l| !l.is_empty()).unwrap_or("New Note").chars().take(80).collect::<String>();
    for n in notes::Book::read().notes.into_iter().filter(|n| n.gone == 0) {
        v.push(Mine { app: "notes", group: "Notes", id: n.id, title: first(&n.text), sub: format!("Note · {}", day(n.at)), text: n.text.to_lowercase(), reach: Default::default() })
    }
    for t in load::<plans::Tasks>("reminders").tasks.into_iter().filter(|t| t.done == 0) {
        v.push(Mine { app: "reminders", group: "Reminders", id: t.id, sub: if t.at > 0 { format!("Reminder · {}", plans::said(t.at, t.timed, false)) } else { "Reminder".into() }, text: format!("{} {}", t.title, t.note).to_lowercase(), title: t.title, reach: Default::default() })
    }
    for e in load::<plans::Dates>("calendar").events {
        v.push(Mine { app: "calendar", group: "Calendar", id: e.id, sub: format!("Event · {}", plans::said(e.a, !e.all, false)), text: format!("{} {} {}", e.title, e.place, e.note).to_lowercase(), title: e.title, reach: Default::default() })
    }
    for p in load::<Vec<people::Person>>("contacts") {
        v.push(Mine { app: "contacts", group: "Contacts", id: p.id, title: p.name(), sub: p.mails.first().or(p.phones.first()).cloned().unwrap_or("Contact".into()), text: format!("{} {} {} {}", p.name(), p.firm, p.mails.join(" "), p.phones.join(" ")).to_lowercase(), reach: (p.mails.first().cloned().unwrap_or_default(), p.phones.first().cloned().unwrap_or_default()) })
    }
    v
}
/// The apps of ours that Spotlight can look into
const INSIDE: [&str; 4] = ["notes", "reminders", "calendar", "contacts"];
impl Spotlight {
    pub(super) fn glass_bounds(cx: &Cx) -> R {
        let (w, h) = cx.screen;
        let y = (h * 0.215).max(cx.th.bar_h + 14.);
        r((w - W) / 2. - 64., y - 40., W + 128., (BAR + GAP + TALL + 104.).min(h - y + 40.))
    }
    fn own(&mut self, q: &str, only: &str) -> Vec<Hit> {
        let mine = self.mine.get_or_insert_with(gather);
        let mut l: Vec<(i32, &Mine)> = mine.iter().filter(|m| only.is_empty() || m.app == only).map(|m| (if q.is_empty() { 1 } else { score(&m.title, q).min(if m.text.contains(q) { 4 } else { 99 }) }, m)).filter(|m| m.0 < 99).collect();
        l.sort_by_key(|m| m.0);
        l.into_iter().take(if only.is_empty() { 6 } else { 60 }).map(|(_, m)| hit(m.group, &m.title, &m.sub, "", Cmd::App(m.app.into(), format!("show:{}", m.id)))).collect()
    }
    /// Fills the list for what is typed and for the part that is chosen.
    fn seek(&mut self, cx: &Cx) {
        let q = self.q.trim().to_lowercase();
        self.sel = 0;
        self.hits.clear();
        self.subs.clear();
        match (self.part, &self.inside) {
            (0, None) => {
                self.search(cx);
                if !q.is_empty() {
                    let web = self.hits.pop();
                    let own = self.own(&q, "");
                    let acts: Vec<Hit> = actions(cx).into_iter().filter(|a| score(&a.title, &q) < 3 && (q.chars().count() > 2 || score(&a.title, &q) < 2)).take(4).collect();
                    let n = self.hits.iter().take_while(|h| matches!(h.group, "Calculator" | "Plugins" | "Applications")).count();
                    self.hits.splice(n..n, acts.into_iter().chain(own));
                    self.hits.extend(web)
                }
            }
            (0, Some((k, name))) => {
                let (k, name) = (k.clone(), name.clone());
                if INSIDE.contains(&k.as_str()) { self.hits = self.own(&q, &k) } else if !q.is_empty() {
                    self.hits.push(hit("Web", &format!("Search {name} for “{}”", self.q.trim()), "", "globe", Cmd::Uri(format!("https://www.google.com/search?q={}", enc(&format!("{name} {}", self.q.trim()))))))
                }
            }
            (1, _) => {
                let ours = [("finder", cx.th.app_name("finder"), Cmd::Finder("".into())), ("settings", cx.th.app_name("settings"), Cmd::Settings("".into())), ("sysmon", "System Monitor", Cmd::SysMon)].into_iter().map(|(k, n, c)| (k.to_string(), n.to_string(), String::new(), c));
                let mut l: Vec<(i32, Hit)> = ours.chain(cx.sys.apps.iter().map(|a| (a.key.clone(), a.name.clone(), a.path.clone(), Cmd::Launch(a.key.clone(), a.path.clone())))).map(|(k, n, p, c)| (if q.is_empty() { 0 } else { score(&n, &q) }, Hit { group: "Applications", title: n.clone(), sub: String::new(), icon: (k, n, p), file: None, sym: "", cmd: c })).filter(|x| x.0 < 99).collect();
                l.sort_by_key(|x| (x.0, x.1.title.to_lowercase()));
                self.hits = l.into_iter().map(|x| x.1).collect()
            }
            (2, _) => {
                let file = |n: &str, p: &str, d: bool| Hit { group: if d { "Folders" } else { "Files" }, title: n.into(), sub: String::new(), icon: (p.into(), n.into(), String::new()), file: Some(d), sym: "", cmd: if d { Cmd::Finder(p.into()) } else { Cmd::Open(p.into()) } };
                if q.is_empty() {
                    for n in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"] { if let Some(p) = crate::plat::known(n) { self.hits.push(file(n, &p, true)) } }
                } else {
                    let ix = self.index.lock().unwrap();
                    let mut f: Vec<_> = ix.iter().map(|x| (score(&x.0, &q), x)).filter(|x| x.0 < 99).collect();
                    f.sort_by_key(|x| (x.0, x.1 .0.len()));
                    self.hits = f.into_iter().take(50).map(|(_, (n, p, d))| file(n, p, *d)).collect()
                }
            }
            (3, _) => self.hits = actions(cx).into_iter().filter(|a| q.is_empty() || score(&a.title, &q) < 99 || a.sub.to_lowercase().contains(&q)).collect(),
            _ => {
                use crate::clips::{ago, find, Kind};
                let now = crate::clock::millis() / 1000;
                self.hits = find(&q).into_iter().map(|c| hit("Clipboard", &c.label(), &if c.app.is_empty() { ago(c.at, now) } else { format!("{} · {}", c.app, ago(c.at, now)) }, match c.kind { Kind::Text(_) => "type", Kind::Picture(..) => "image", Kind::Files(_) => "file" }, Cmd::Clip(c.id, "paste".into()))).collect()
            }
        }
        if self.part == 0 && self.inside.is_none() {
            let off = &cx.cfg.spot_off;
            if !off.is_empty() { self.hits.retain(|h| !off.iter().any(|o| o == if h.group == "Folders" { "Files" } else { h.group })) }
            self.narrow()
        }
        // what a file's second line says: when it was changed, and where it is
        for h in &self.hits {
            self.subs.push(if h.file.is_some() {
                let p = std::path::Path::new(&h.icon.0);
                let place = p.parent().and_then(|x| x.file_name()).map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let at = std::fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| day(d.as_secs() as i64));
                match at { Some(a) if !place.is_empty() => format!("{a} · {place}"), Some(a) => a, None => place }
            } else { h.sub.clone() })
        }
    }
    /// What the chosen one is finished to in the bar, and what Return does with it.
    fn rest(&self) -> Option<(String, &'static str)> {
        let h = self.hits.get(self.sel)?;
        let what = match h.group { "Calculator" => "Copy", "Web" => "Search", "Clipboard" => "Paste", "Actions" | "Plugins" => "Run", _ => "Open" };
        if self.q.trim().is_empty() || h.group == "Web" { return (h.group == "Web").then(|| (String::new(), what)) }
        let title = if h.file.is_some() { h.title.clone() } else { crate::tongue::tr(&h.title).into_owned() };
        let (a, b): (Vec<char>, Vec<char>) = (self.q.chars().collect(), title.chars().collect());
        let same = a.len() <= b.len() && a.iter().zip(&b).all(|(x, y)| x.to_lowercase().eq(y.to_lowercase()));
        Some((if same { b[a.len()..].iter().collect() } else { format!(" — {title}") }, what))
    }
    pub(super) fn run(&mut self, ui: &mut Ui, i: usize) {
        let Some(h) = self.hits.get(i) else { return };
        let c = h.cmd.clone();
        ui.cx.send(Cmd::Dismiss);
        if let Cmd::PluginAct(a, k) = &c { if a == "spotlight" { let d = ui.cx.th.dark; return flip(&mut ui.cx.cfg, k, d) } }
        ui.cx.send(c)
    }
    fn enter(&mut self, part: usize, inside: Option<(String, String)>) {
        (self.part, self.inside) = (part, inside);
        self.q.clear();
        self.only.clear();
        self.last = "\u{0}".into()
    }
    /// Shows it as if it had been open for a while, for pictures of it.
    pub fn pose(&mut self, part: usize) {
        self.part = part;
        self.last = "\u{0}".into();
        self.t = 9.;
        self.shown = 1.
    }
    /// What was said into the microphone
    pub fn heard(&mut self, t: &str) {
        self.hears = false;
        if !t.is_empty() { self.q = t.trim().trim_end_matches('.').into() }
    }
    pub(super) fn draw_glass(&mut self, ui: &mut Ui) {
        // always light on dark: the bar is dark whatever the rest wears
        let t = ui.cx.th.controls(&ui.cx.cfg);
        let keep = std::mem::replace(&mut ui.cx.th, t);
        self.glass(ui);
        ui.cx.th = keep
    }
    fn glass(&mut self, ui: &mut Ui) {
        let b = self.bounds(ui.cx);
        let calm = ui.cx.cfg.calm();
        let white = |a: f32| Col::WHITE.a(a);
        let bar = r(b.cx() - W / 2., b.y + 40., W, BAR);
        self.t += ui.dt.min(0.034);
        if self.t < REST + 0.4 { ui.m.animating = true }
        // ---- keys
        if ui.key(Key::Esc) {
            if self.q.is_empty() && (self.part > 0 || self.inside.is_some()) { self.enter(0, None) } else { ui.cx.send(Cmd::Dismiss) }
        }
        for (i, _) in PARTS.iter().enumerate() { if !self.grid && ui.key(Key::Cmd((b'1' + i as u8) as char)) { self.enter(i + 1, None) } }
        if ui.key(Key::Back) && self.q.is_empty() && self.last.is_empty() && (self.part > 0 || self.inside.is_some()) { self.enter(0, None) }
        if ui.key(Key::Tab) && !self.grid {
            if let Some(h) = self.hits.get(self.sel).filter(|h| h.group == "Applications" && self.inside.is_none()) {
                let to = (h.icon.0.clone(), h.title.clone());
                self.enter(0, Some(to))
            }
        }
        let bare = self.q.trim().is_empty() && self.part == 0 && self.inside.is_none();
        // ---- the bar
        let k = if calm { 1. } else { ease_out(self.t / 0.13) };
        let whole = r(b.x, b.y, b.w, BAR + 80.);
        if k < 1. { ui.c.push(whole, k) }
        ui.c.shadow(bar, BAR / 2., 26., 9., Col::BLACK.a(0.34));
        let bd = ui.bd.clone();
        ui.c.glass(bar, BAR / 2., &bd, Glass { tint: Col::BLACK.a(0.30), lens: 0.5, rim: 0.35, sat: 1.15, frost: 1., side: 0.6 });
        // black at the top, clear at the bottom, never in steps
        ui.c.rr_grad(bar, BAR / 2., Col(2, 3, 4, 250), Col(2, 3, 4, 40), false);
        ui.c.stroke(bar, BAR / 2., 0.6, white(0.16));
        let mut x = bar.x + if self.grid { 73. } else { 38.5 };
        let chip = match (&self.inside, self.part) { (Some((_, n)), _) => Some((n.as_str(), "")), (None, p) if p > 0 => Some(PARTS[p - 1]), _ => None };
        if let Some((n, s)) = chip {
            let w = measure(n, F(15., MED)) + if s.is_empty() { 24. } else { 46. };
            let c = r(x - 10., bar.cy() - 16., w, 32.);
            ui.c.rr(c, 16., white(0.16));
            if !s.is_empty() { ui.c.sym_w(s, c.x + 20., c.cy(), 16., white(0.95), 1.9) }
            ui.c.text(r(c.x + if s.is_empty() { 12. } else { 34. }, c.y, w, c.h), n, F(15., MED), white(0.95), Al::L);
            x = c.right() + 12.
        }
        ui.m.focus = hid("spot", 0);
        let end = bar.right() - 92.;
        // the caret glows, and it is there all the time
        let ch: String = self.q.chars().take(ui.m.caret).collect();
        let cx = x + raw_measure(&ch, FT).min(end - x);
        let said = self.rest().filter(|_| !self.q.is_empty() && !self.grid);
        let ended = said.is_some() && ui.m.caret >= self.q.chars().count();
        let accent = std::mem::replace(&mut ui.cx.th.accent, white(if ended { 0. } else { 0.95 }));
        let old3 = std::mem::replace(&mut ui.cx.th.text3, white(0.50));
        let hint = match (self.part, &self.inside) { _ if self.hears => "Listening…".into(), (_, Some((_, n))) => format!("Search {n}"), (0, _) => "Search or Ask".to_string(), (p, _) => format!("Search {}", PARTS[p - 1].0) };
        let at_end = ui.m.caret >= self.q.chars().count();
        if said.is_none() || !at_end {
            for i in (1..7).rev() { let g = i as f32 * 1.7; ui.c.rr(r(cx - g, bar.cy() - 13. - g * 0.6, 1.6 + 2. * g, 26. + g * 1.2), g + 0.8, Col(150, 226, 205, 9)) }
        }
        ui.field(hid("spot", 0), r(x - 7., bar.cy() - 20., end - x + 14., 40.), &mut self.q, &hint, FT, true);
        (ui.cx.th.accent, ui.cx.th.text3) = (accent, old3);
        let fresh = self.q != self.last;
        if let (Some((more, what)), true, false) = (&said, at_end, fresh) {
            let x = x + raw_measure(&self.q, FT);
            let t = format!("{more} — {what}");
            let t = fit(&t, FT, end - x - 8., false);
            if x < end - 40. {
                ui.c.rr(r(x, bar.cy() - 13.5, measure(&t, FT) + 7., 26.), 7., white(0.15));
                ui.c.text(r(x, bar.cy() - 20., end - x, 40.), &t, FT, Col(196, 210, 216, 255), Al::L);
            }
            if ui.key(Key::Right) && !more.starts_with(" — ") && !more.is_empty() {
                self.q += more;
                ui.m.caret = self.q.chars().count()
            }
        }
        if self.grid { self.grid_bar(ui, bar) } else { match self.hits.get(self.sel).filter(|_| !self.q.is_empty()) {
            Some(h) => Self::face(ui, h, R::center(bar.right() - 54.5, bar.cy(), 33., 33.)),
            None => {
                let m = R::center(bar.right() - 46.5, bar.cy(), 40., 40.);
                let o = ui.click(hid("spmic", 0), m);
                if o.hover { ui.c.circle(m.cx(), m.cy(), 19., white(0.10)) }
                ui.c.sym_w("mic", m.cx(), m.cy(), 23., if self.hears { rgb(0xff5e57) } else { white(0.62) }, 1.5);
                if o.clicked { self.hears = true; ui.cx.send(Cmd::App("hear".into(), String::new())) }
            }
        } }
        if k < 1. { ui.c.pop_scaled(1.10 - 0.10 * k, bar.cx(), bar.cy() + 100.) }
        // ---- the answers
        if fresh {
            if !self.last.is_empty() || !self.q.is_empty() { self.t = self.t.max(REST) }
            self.last = self.q.clone();
            self.plug = 0;
            if self.part == 0 && self.inside.is_none() { ui.cx.send(Cmd::PluginFind(self.q.trim().to_lowercase())) }
            self.seek(ui.cx);
            ui.m.scroll.remove(&hid("spots", 0));
            ui.m.animating = true
        }
        if self.part == 0 && self.inside.is_none() && ui.cx.sys.plug_hits.0 == self.q.trim().to_lowercase() && self.plug != ui.cx.sys.plug_hits.1.len() {
            self.plug = ui.cx.sys.plug_hits.1.len();
            let old = self.sel;
            self.seek(ui.cx);
            self.sel = old.min(self.hits.len().saturating_sub(1));
            ui.m.animating = true
        }
        if self.grid { return self.page(ui, b, bar) }
        let n = if bare { PARTS.len() } else { self.hits.len() };
        if ui.key(Key::Down) || ui.key(Key::Up) { self.t = self.t.max(REST) }
        let chips = self.part == 0 && self.inside.is_none() && !bare && self.kinds.len() > 1;
        let head = if chips { 61. } else { 12. };
        let need = if bare { 213. } else if n == 0 { 76. } else { head + n as f32 * 62. + 10. };
        let room = (b.bottom() - bar.bottom() - GAP - 40.).min(TALL);
        let want = self.t >= REST && (n > 0 || !self.q.trim().is_empty() || self.part > 0);
        let to = want as u8 as f32;
        // comes a little too far, and settles
        self.shown = if calm { to } else if self.shown < to { (self.shown + ui.dt / 0.21).min(1.) } else { (self.shown - ui.dt / 0.12).max(to) };
        if self.shown != to { ui.m.animating = true }
        if self.shown <= 0. { ui.m.anim.remove(&hid("spoth", 0)); return }
        let h = ui.anim(hid("spoth", 0), need.min(room), 20.);
        let p = r(bar.x, bar.bottom() + GAP, W, h);
        let (a, s) = (self.shown, { let q = self.shown - 1.; 1. + 2.3 * q * q * q + 1.3 * q * q });
        let moving = self.shown < 1.;
        if moving { ui.c.push(r(b.x, p.y - 20., b.w, room + 60.), a) }
        ui.c.shadow(p, 33., 30., 10., Col::BLACK.a(0.26));
        ui.c.glass(p, 33., &bd, Glass { tint: Col(76, 80, 84, 138), lens: 0.45, rim: 0.45, sat: 1.1, frost: 1., side: 0.6 });
        ui.c.push(p, 1.);
        let mut go = (ui.key(Key::Enter) && n > 0).then_some(self.sel);
        if ui.key(Key::Down) && n > 0 { self.sel = if bare && !self.picked { 0 } else { (self.sel + 1).min(n - 1) }; self.picked = true }
        if ui.key(Key::Up) { self.sel = self.sel.saturating_sub(1); self.picked = true }
        if !bare { self.picked = false }
        if bare {
            for (i, (t, s)) in PARTS.iter().enumerate() {
                let q = r(p.x, p.y + 12. + i as f32 * 48., p.w, 48.);
                let o = ui.click(hid("sppart", i), q);
                if o.hover || self.picked && self.sel == i { ui.c.rr(r(q.x + 12., q.y + 1., q.w - 24., 46.), 21., white(if o.held { 0.18 } else { 0.11 })) }
                ui.c.sym_w(s, q.x + 43.5, q.cy(), 23.5, white(0.97), 1.55);
                ui.c.text(r(q.x + 81., q.y, 240., q.h), t, F(16.5, MED), white(0.97), Al::L);
                ui.c.text(r(q.x, q.y, q.w - 36., q.h), &format!("⌘{}", i + 1), F(16.5, REG), white(0.55), Al::Rt);
                if o.clicked || go == Some(i) && self.picked { self.enter(i + 1, None); self.picked = false; ui.m.animating = true }
            }
            go = None
        } else if n == 0 {
            let off = self.part == 4 && !ui.cx.cfg.clips;
            let t = if off { "Clipboard history is off" } else if self.part == 4 && self.q.is_empty() { "What you copy shows up here" } else if self.inside.is_some() && self.q.is_empty() { "Type what to look for" } else { "No Results" };
            ui.c.text(r(p.x + 30., p.y, p.w - 60., h), t, F(15., MED), white(0.7), if off { Al::L } else { Al::C });
            if off && ui.button(hid("spclip", 0), R::center(p.right() - 74., p.cy(), 92., 30.), "Turn On", true) { ui.cx.cfg.clips = true }
        } else {
            if chips {
                let mut x = p.x + 20.;
                let old = self.only.clone();
                for (i, k) in self.kinds.clone().into_iter().enumerate() {
                    let c = r(x, p.y + 20., measure(k, F(15., MED)) + 20.5, 26.);
                    let o = ui.click(hid("spk", i), c);
                    let on = self.only == k;
                    ui.c.rr(c, 12., white(if on { 0.92 } else if o.hover { 0.18 } else { 0.10 }));
                    ui.c.text(c, k, F(15., MED), if on { rgb(0x26282a) } else { white(0.96) }, Al::C);
                    if o.clicked { self.only = if on { String::new() } else { k.to_string() } }
                    x = c.right() + 8.
                }
                if self.only != old { self.seek(ui.cx); ui.m.animating = true; ui.m.scroll.remove(&hid("spots", 0)); }
            }
            let v = r(p.x, p.y + head, p.w, h - head);
            let id = hid("spots", 0);
            let full = self.hits.len() as f32 * 62. + 10.;
            if ui.key(Key::Down) || ui.key(Key::Up) { ui.scroll_to(id, self.sel as f32 * 62., self.sel as f32 * 62. + 72., v.h) }
            let off = ui.scroll_begin(id, v, full);
            for i in 0..self.hits.len() {
                let q = r(p.x + 12., v.y - off + i as f32 * 62., p.w - 24., 61.);
                if q.bottom() < v.y || q.y > v.bottom() { continue }
                let o = ui.click(hid("sp", i), q);
                let h = &self.hits[i];
                let on = i == self.sel;
                if on { ui.c.rr(q, 28., white(0.115)) } else if o.hover { ui.c.rr(q, 28., white(0.05)) }
                Self::face(ui, h, R::center(q.x + 31.5, q.cy(), 36., 36.));
                let sub = self.subs.get(i).map_or("", |s| s.as_str());
                let (mut right, f) = (q.right() - 14., F(17., MED));
                let reach = self.mine.as_ref().filter(|_| h.group == "Contacts").and_then(|m| m.iter().find(|m| m.group == "Contacts" && matches!(&h.cmd, Cmd::App(_, a) if *a == format!("show:{}", m.id)))).map(|m| m.reach.clone());
                let mut used = false;
                if let Some((mail, phone)) = reach {
                    for (s, to, c) in [("*phone", &phone, Cmd::Uri(format!("tel:{phone}"))), ("*mail", &mail, Cmd::App("mail".into(), format!("to:{mail}")))] {
                        if to.is_empty() { continue }
                        let c0 = (right - 13., q.cy());
                        let over = ui.i.inside && (ui.i.mouse.0 - c0.0).hypot(ui.i.mouse.1 - c0.1) < 13.;
                        ui.c.circle(c0.0, c0.1, 13., white(if over { 0.28 } else { 0.15 }));
                        ui.c.sym_w(s, c0.0, c0.1, 13., white(0.95), 2.);
                        if over && o.clicked { used = true; ui.cx.send(Cmd::Dismiss); ui.cx.send(c) }
                        right -= 34.
                    }
                } else if on && h.group == "Applications" && self.inside.is_none() {
                    // Tab goes on inside the app
                    let c = r(right - 27., q.cy() - 9., 27., 18.);
                    ui.c.rr(c, 5., white(0.20));
                    ui.c.text(c, "tab", F(11., SEMI), white(0.96), Al::C);
                    let t = format!("Search {}", h.title);
                    let w = measure(&t, F(10.5, MED)).min(190.);
                    ui.c.text(r(c.x - 8. - w, q.y, w, q.h), &t, F(10.5, MED), white(0.55), Al::Rt);
                    right = c.x - 14. - w
                }
                let x = p.x + 79.;
                let w = right - x - 8.;
                if sub.is_empty() { ui.c.text(r(x, q.y, w, q.h), &fit(&named(h), f, w, false), f, white(0.97), Al::L); } else {
                    ui.c.text(r(x, q.cy() - 20., w, 21.), &fit(&named(h), F(16., MED), w, false), F(16., MED), white(0.97), Al::L);
                    ui.c.text(r(x, q.cy() + 1., w, 17.), &fit(sub, F(13., REG), w, false), F(13., REG), white(0.60), Al::L);
                }
                if o.clicked && !used { go = Some(i) }
            }
            ui.scroll_end(id, v, full)
        }
        ui.c.clip_window(p, 33.);
        ui.c.pop();
        if moving { ui.c.pop_scaled(0.42 + 0.58 * s, p.cx(), p.y) }
        if let Some(i) = go { self.run(ui, i) }
    }
    /// The picture of an answer
    pub(super) fn face(ui: &mut Ui, h: &Hit, q: R) {
        let (st, dk, ac) = (ui.cx.cfg.icon_style, ui.cx.th.dark, ui.cx.th.accent);
        if let Some(d) = h.file { return ui.cx.icons.file(ui.c, &h.icon.0, &h.icon.1, d, q, ac) }
        if let Cmd::Clip(id, _) = &h.cmd {
            if let Some(crate::clips::Clip { kind: crate::clips::Kind::Picture(_, _, t), .. }) = crate::clips::get(*id) { return ui.c.cover(&t, q, 8.) }
        }
        if h.group == "Contacts" {
            let i: String = h.title.split(' ').filter_map(|w| w.chars().next()).take(2).flat_map(|c| c.to_uppercase()).collect();
            ui.c.rr_grad(q, q.w / 2., rgb(0xa9b8dc), rgb(0x7c8db8), false);
            ui.c.text(q, &i, F(q.w * 0.42, SEMI), Col::WHITE, Al::C);
            return;
        }
        let of = match h.group { "Notes" => "notes", "Reminders" => "reminders", "Calendar" => "calendar", "System Settings" => "settings", "Calculator" => "calc", _ => "" };
        if !of.is_empty() && of != "calc" { return ui.cx.icons.app(ui.c, of, "", "", q, 1., st, dk) }
        if h.sym.is_empty() { return ui.cx.icons.app(ui.c, &h.icon.0, &h.icon.1, &h.icon.2, q, 1., st, dk) }
        let (a, b) = match h.group { "Web" => (0x4aa3ff, 0x1d6fe0), "Calculator" => (0xffb340, 0xf08a00), "Clipboard" => (0x9aa1a8, 0x6e757c), "Plugins" => (0x9b7bff, 0x6b48e0), _ => (0x6f777f, 0x474d54) };
        let q = q.inset(q.w * 0.045);
        ui.c.rr_grad(q, q.w * 0.24, rgb(a), rgb(b), false);
        ui.c.sym_w(h.sym, q.cx(), q.cy(), q.w * 0.56, Col::WHITE, 2.)
    }
}
