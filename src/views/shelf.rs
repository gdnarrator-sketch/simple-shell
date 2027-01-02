//! Finder in the glass looks, as its owner drew it: a flush sidebar, four views, groups, folders that open in place,
//! and a page with every app.
use super::*;
use std::collections::BTreeMap;

pub const SIDE: f32 = 148.;
/// Which way the folder in front is shown, for the check marks in the menu bar.
pub static SEEN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// How each folder was sorted, as long as we run
pub(super) static ORDER: Mutex<BTreeMap<String, (Sort, bool)>> = Mutex::new(BTreeMap::new());
pub(super) fn downloads(p: &str) -> bool { plat::known("Downloads").is_some_and(|d| d == p) }

/// The files of the last weeks, whatever folder they are in.
pub(super) fn recents() -> Vec<Entry> {
    let mut v = vec![];
    for n in ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"] {
        if let Some(root) = plat::known(n) { v.extend(labels::Smart { root, days: 45, ..Default::default() }.find().into_iter().filter(|f| !f.2)) }
    }
    v.sort_by_key(|f| std::cmp::Reverse(f.4));
    v.truncate(150);
    v.into_iter().map(|(p, name, dir, size, time)| Entry { name, dir, size, time, added: made(&p), path: p.to_string_lossy().into(), ..Default::default() }).collect()
}
pub(super) fn made(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).ok().and_then(|m| m.created().or_else(|_| m.modified()).ok()) }
/// The apps there are, ours and those from .SSE files among them.
pub(super) fn apps(cx: &Cx) -> Vec<Entry> {
    let mut v: Vec<Entry> = [("settings", cx.th.app_name("settings")), ("sysmon", "System Monitor"), ("apps", cx.th.app_name("apps"))].iter().map(|(k, n)| (k.to_string(), n.to_string(), String::new())).chain(cx.sys.apps.iter().map(|a| (a.key.clone(), a.name.clone(), a.path.clone()))).map(|(k, name, p)| Entry { path: format!("app:{k}"), name, app: Some((k, p)), ..Default::default() }).collect();
    v.sort_by(|a, b| natural(&a.name, &b.name));
    v.dedup_by(|a, b| a.path == b.path);
    v
}
/// The picture of a file or an app.
pub(super) fn pic(ui: &mut Ui, e: &Entry, q: R, accent: Col) {
    match &e.app {
        Some((k, p)) => { let (st, dk) = (ui.cx.cfg.icon_style, ui.cx.th.dark); ui.cx.icons.app(ui.c, k, &e.name, p, q, 1., st, dk) }
        None => ui.cx.icons.file(ui.c, &e.path, &e.name, e.dir, q, accent),
    }
}
/// What stands above a group.
pub(super) fn head_of(e: &Entry, by: u8) -> (i64, String) {
    match by {
        1 => (0, kind(e)),
        2 | 3 => {
            let Some(t) = (if by == 2 { e.added } else { e.time }) else { return (9999, "Earlier".into()) };
            let d: chrono::DateTime<chrono::Local> = t.into();
            let n = (chrono::Local::now().date_naive() - d.date_naive()).num_days().max(0);
            match n { 0 => (0, "Today".into()), 1 => (1, "Yesterday".into()), 2..=7 => (2, "Previous 7 Days".into()), 8..=30 => (3, "Previous 30 Days".into()), _ => { let m = d.format("%Y%m").to_string().parse::<i64>().unwrap_or(0); (300_000 - m, d.format("%B %Y").to_string()) } }
        }
        4 => { let s = e.size >> 20; if e.dir { (9, "Folders".into()) } else if s >= 1000 { (0, "Over 1 GB".into()) } else if s >= 100 { (1, "100 MB to 1 GB".into()) } else if s >= 10 { (2, "10 to 100 MB".into()) } else if s >= 1 { (3, "1 to 10 MB".into()) } else { (4, "Under 1 MB".into()) } }
        _ => labels::of(&e.path).first().map_or((99, "No Tags".into()), |t| (*t as i64, labels::TAGS[*t as usize % 7].0.into())),
    }
}
impl Finder {
    pub(super) fn view(&self, c: &crate::config::Config) -> u8 {
        if !self.glass { return c.finder_view }
        c.finder_views.get(&self.path).copied().unwrap_or(if self.path == "apps:" { 0 } else if downloads(&self.path) || self.path == "recents:" { 1 } else { c.finder_view })
    }
    /// Puts the list into groups, or opens folders in it.
    pub(super) fn dress(&mut self, tree: bool) {
        self.heads.clear();
        if self.group > 0 && self.glass {
            let by = self.group;
            let mut l: Vec<((i64, String), Entry)> = std::mem::take(&mut self.list).into_iter().map(|e| (head_of(&e, by), e)).collect();
            l.sort_by(|a, b| a.0.cmp(&b.0));
            for (i, (h, e)) in l.into_iter().enumerate() { if self.heads.last().is_none_or(|x| x.1 != h.1) { self.heads.push((i, h.1)) } self.list.push(e) }
            return
        }
        if !tree || self.unfold.is_empty() { return }
        let mut i = 0;
        while i < self.list.len() {
            let e = &self.list[i];
            if e.dir && self.unfold.contains(&e.path) && e.depth < 12 {
                let d = e.depth + 1;
                let mut v = read(&e.path.clone(), self.flags.0).unwrap_or_default();
                self.order(&mut v);
                for x in &mut v { x.depth = d }
                self.list.splice(i + 1..i + 1, v);
            }
            i += 1
        }
    }
    pub(super) fn side_glass(&mut self, ui: &mut Ui, q: R, w: f32) {
        let th = ui.cx.th.clone();
        let p = sidebar(ui, q, w);
        let k = |n: &str| plat::known(n);
        // name, symbol, its size, where, and whether it can be ejected
        type Row = (String, &'static str, f32, String, bool);
        let mut rows: Vec<Row> = vec![("Recents".into(), "f-recents", 18., "recents:".into(), false), ("Shared".into(), "f-people", 23., "shared:".into(), false), ("#Favorites".into(), "", 0., String::new(), false), ("Applications".into(), "f-apps", 17.5, "apps:".into(), false)];
        for (n, s, z) in [("Desktop", "f-desk", 20.), ("Documents", "f-doc", 18.5), ("Downloads", "f-down", 18.)] { if let Some(d) = k(n) { rows.push((n.into(), s, z, d, false)) } }
        rows.push(("#Locations".into(), "", 0., String::new(), false));
        rows.push(("Simple Drive".into(), "cloud", 21., if ui.cx.cfg.drive.on { ui.cx.cfg.drive.root.clone() } else { "drive:".into() }, false));
        if let Some(h) = k("Home") { rows.push((ui.cx.sys.host.user.clone(), "f-house", 20., h, false)) }
        for d in &ui.cx.sys.drives { rows.push((format!("{} ({})", d.name, d.root.trim_end_matches('\\')), "f-disk", 20., d.root.clone(), d.out)) }
        for o in crate::images::open() { rows.push((o.name, "f-disk", 20., o.root, true)) }
        let smart = labels::smart();
        if !smart.is_empty() { rows.push(("#Smart Folders".into(), "", 0., String::new(), false)); for s in &smart { rows.push((s.name.clone(), "sparkles", 17., format!("smart:{}", s.id), false)) } }
        rows.push(("#Tags".into(), "", 0., String::new(), false));
        for (n, t) in labels::TAGS.iter().enumerate() { rows.push((t.0.into(), "", 0., format!("tag:{n}"), false)) }
        let v = r(p.x, p.y + 50. - (p.y - q.y).min(8.), p.w, p.h - 50. + (p.y - q.y).min(8.));
        let total = rows.iter().map(|x| if x.0.starts_with('#') { 32. } else { 32. }).sum::<f32>() + 14.;
        let id = hid("fside", 1);
        let off = ui.scroll_begin(id, v, total);
        let mut y = v.y + 2.5 - off;
        let awake = ui.i.focused;
        let (mut place, mut section) = (false, true);
        for (i, (n, s, z, t, out)) in rows.iter().enumerate() {
            let b = r(p.x + 10., y, p.w - 20., 32.);
            y += 32.;
            if let Some(h) = n.strip_prefix('#') {
                (place, section) = (h != "Favorites", false);
                ui.c.text(r(p.x + 16., b.y + 13.5, b.w, 16.), h, F(11., SEMI), th.text.a(if th.dark { 0.42 } else { 0.47 }), Al::L);
                continue;
            }
            let _ = section;
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let on = *t == self.path;
            let ej = R::center(b.right() - 17., b.cy(), 20., 22.);
            let eject = *out && ui.click(hid("fej", i), ej).clicked;
            let resp = ui.click(hid("fsg", i), b);
            let drop = self.drag && b.has(ui.i.mouse) && ui.i.inside && !matches!(t.as_str(), "recents:" | "shared:" | "drive:") && !t.starts_with("smart:");
            if on || drop { ui.c.rr(b, 8., if drop { th.accent } else { th.text.a(if th.dark { 0.15 } else { 0.093 }) }) }
            let ink = if drop { Col::WHITE } else if place && !t.starts_with("tag:") { th.text.a(if awake { 0.62 } else { 0.5 }) } else { th.accent };
            if let Some(c) = t.strip_prefix("tag:").and_then(|n| n.parse::<usize>().ok()).map(|n| labels::TAGS[n].1) { ui.c.circle(p.x + 29., b.cy(), 5.6, rgb(c)) } else { ui.c.sym_w(s, p.x + 29., b.cy(), *z, ink, 1.75) }
            let f = F(13., if on { BOLD } else { MED });
            let room = b.right() - p.x - 46. - if *out { 30. } else { 6. };
            ui.c.text(r(p.x + 46., b.y, room + 2., b.h), &fit(n, f, room, false), f, if drop { Col::WHITE } else { th.text }, Al::L);
            if *out { ui.c.sym_w("f-eject", ej.cx(), ej.cy(), 11., th.text.a(if ej.has(ui.i.mouse) { 0.75 } else { 0.42 }), 1.) }
            if eject { ui.cx.send(Cmd::App("eject".into(), t.clone())); continue }
            if resp.right && t.starts_with("smart:") { let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1); ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), vec![Item::new("Edit Smart Folder…", Cmd::FinderAct(t.clone())), Item::new("Delete Smart Folder", Cmd::FinderAct(format!("un{t}")))], (x, y, false)))) }
            if drop && ui.i.released {
                let l: Vec<String> = self.picked().into_iter().map(|e| e.path).collect();
                if t == "apps:" { super::to_apps(l, ui.cx) }
                else if let Some(n) = t.strip_prefix("tag:") { labels::flip(&l, n.parse().unwrap_or(0)) } else { carry(l, t) }
            } else if resp.clicked && !self.drag {
                if t == "drive:" { ui.cx.send(Cmd::Settings("Simple Drive".into())) } else { self.go(t, true) }
            }
        }
        ui.scroll_end(id, v, total);
    }
    pub(super) fn bar_glass(&mut self, ui: &mut Ui, q: R, tb: R) -> u8 {
        let th = ui.cx.th.clone();
        let (lx, ly) = lights_at(&th);
        let (lr, rr) = ui.button_room(true);
        let _ = lx;
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { ly }, ui.i.focused, true);
        let cy = q.y + 26.;
        const H: f32 = 36.;
        let awake = if ui.i.focused { 1. } else { 0.75 };
        let key = |ui: &mut Ui, id: u64, b: R, s: &str, z: f32, off: bool, on: bool| -> Resp {
            let k = if off { Resp::default() } else { ui.click(id, b) };
            if on || k.held { ui.c.rr(R::center(b.cx(), b.cy(), 35., 28.), 14., th.text.a(if th.dark { 0.135 } else { 0.092 })) } else if k.hover { ui.c.rr(R::center(b.cx(), b.cy(), 35., 28.), 14., th.text.a(0.045)) }
            ui.c.sym_w(s, b.cx(), b.cy(), z, th.text.a(if off { 0.32 } else { awake }), 1.9);
            k
        };
        let mut x = tb.x + 8.;
        if !self.sidebar_on { x = q.x + lr.max(12.); }
        let (tap, long) = window::pair_long(ui, x, cy, "fd", !self.back.is_empty(), !self.fwd.is_empty());
        if let Some(on) = long {
            // the places behind the arrow, the nearest first
            let l = if on { &self.fwd } else { &self.back };
            let v = l.iter().rev().take(12).enumerate().map(|(n, p)| Item::new(&crate::tongue::folder(&super::title_of(p)), Cmd::FinderAct(format!("past:{}:{n}", on as u8))).i(&format!("~{p}"))).collect();
            let (px, py) = ui.to_screen(x + if on { 36. } else { 0. }, cy + 21.);
            ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), v, (px, py, false))))
        }
        match tap { Some(false) => self.act("back", ui.cx), Some(true) => self.act("fwd", ui.cx), None => {} }
        x += 73. + 12.5;
        let mut rx = tb.right() - 8. - rr;
        // ---- search
        let sid = hid("fsearch", 0);
        if self.searching || !self.search.is_empty() {
            let f = r(rx - 190., cy - H / 2., 190., H);
            capsule(ui, f);
            ui.c.sym_w("search", f.x + 18., cy, 15., th.text.a(0.7), 2.2);
            if ui.field(sid, r(f.x + 26., f.y + 2., f.w - 36., f.h - 4.), &mut self.search, "Search", F(13., REG), true).0 { self.arrange() }
            if ui.m.focus == sid && ui.key(Key::Esc) || (ui.i.pressed && !f.has(ui.i.mouse) && self.search.is_empty()) { self.search.clear(); self.searching = false; ui.m.focus = 0; self.arrange() }
            rx -= 198.;
            if !self.search.is_empty() && self.real() && tb.w - rr > 640. {
                let f = r(rx - 62., cy - H / 2., 62., H);
                capsule(ui, f);
                let o = ui.click(hid("fsave", 0), f);
                ui.c.text(f, "Save…", F(12.8, MED), th.text.a(if o.hover { 0.6 } else { 1. }), Al::C);
                if o.clicked { self.act("smart", ui.cx) }
                rx -= 70.
            }
        } else {
            let f = r(rx - H, cy - H / 2., H, H);
            capsule(ui, f);
            if key(ui, hid("sbtn", 0), f, "search", 18., false, false).clicked { self.searching = true; ui.m.focus = sid }
            rx -= H + 8.;
        }
        let room = tb.w - rr;
        let none = self.picked().is_empty();
        // ---- share, tags, more
        if room > 470. {
            let f = r(rx - 111., cy - H / 2., 111., H);
            capsule(ui, f);
            let at = |n: usize| r(f.x + 1. + n as f32 * 36.4, f.y, 36.4, H);
            let below = |ui: &mut Ui, b: R, m: Vec<Item>| { let (x, y) = ui.to_screen(b.x, f.bottom() + 5.); ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (x, y, false)))) };
            let app = self.path == "apps:";
            if key(ui, hid("tshare", 0), at(0), "share", 18., none || app, false).clicked { let m = self.share_menu(); below(ui, at(0), m) }
            if key(ui, hid("ttag", 0), at(1), "tag", 18., none || app, false).clicked { let m = self.tag_menu(false).sub; below(ui, at(1), m) }
            if key(ui, hid("tmore", 0), at(2), "ellipsis", 19., false, false).clicked { let m = self.menu_for(!none, ui.cx); below(ui, at(2), m) }
            rx -= 119.;
        }
        // ---- groups
        if room > 560. {
            let f = r(rx - 47., cy - H / 2., 47., H);
            capsule(ui, f);
            let k = ui.click(hid("tgroup", 0), f);
            if k.hover { ui.c.rr(f.inset(4.), 14., th.text.a(0.05)) }
            ui.c.sym_w("f-group", f.x + 18., cy, 19., if self.group > 0 { th.accent } else { th.text.a(awake) }, 1.9);
            ui.c.sym_w("chevron-down", f.x + 36., cy + 0.5, 10.5, th.text.a(awake), 2.8);
            if k.clicked {
                let (x, y) = ui.to_screen(f.x, f.bottom() + 5.);
                let l = ["None", "Kind", "Date Added", "Date Modified", "Size", "Tags"].iter().enumerate().map(|(n, t)| Item::new(t, Cmd::FinderAct(format!("group:{n}"))).on(self.group as usize == n)).collect();
                ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), l, (x, y, false))))
            }
            rx -= 55.;
        }
        // ---- the four views
        if room > 390. {
            let v = self.view(&ui.cx.cfg) as usize;
            let f = r(rx - 160., cy - H / 2., 160., H);
            capsule(ui, f);
            let at = |n: f32| r(f.x + 1.5 + n * 39.3, f.y, 39.3, H);
            let p = ui.anim(hid("vseg", 0), v as f32, 20.);
            ui.c.rr(R::center(at(p).cx(), cy, 35., 28.), 14., th.text.a(if th.dark { 0.135 } else { 0.092 }));
            for n in 1..4 { if v != n && v + 1 != n { ui.c.rect(r(at(n as f32).x - 0.4, cy - 10., 0.8, 20.), th.text.a(0.13)) } }
            for (n, (s, z)) in [("f-grid", 18.), ("f-list", 18.), ("f-cols", 20.5), ("f-gallery", 20.5)].iter().enumerate() { if key(ui, hid("view", n), at(n as f32), s, *z, false, false).clicked { self.act(&format!("view:{n}"), ui.cx) } }
            rx -= 168.
        }
        let w = (rx - x).max(20.);
        // a moment over the title, and the folder itself slides in beside it
        let f = F(15., BOLD);
        let name = fit(&crate::tongue::folder(&self.names), f, w, false);
        let over = ui.i.inside && !ui.i.down && r(x - 4., cy - 13., (measure(&name, f) + 30.).min(w), 26.).has(ui.i.mouse) && self.real();
        let tid = hid("ftitle", 1);
        let t = if over { ui.m.anim.get(&tid).copied().unwrap_or(0.) + ui.dt } else { 0. };
        if over && t < 1. { ui.m.animating = true }
        ui.m.anim.insert(tid, t);
        let k = ui.anim(hid("ftitle", 2), (t > 0.75) as u8 as f32, 13.);
        if k > 0.01 {
            ui.clip_push(r(x, cy - 12., 21. * k, 24.));
            ui.c.push(r(x, cy - 12., 21. * k, 24.), k.min(1.));
            let (p, n) = (self.path.clone(), self.names.clone());
            ui.cx.icons.file(ui.c, &p, &n, true, R::center(x + 7.5 - 21. * (1. - k), cy, 17., 17.), th.accent);
            ui.c.pop();
            ui.clip_pop();
        }
        ui.c.text(r(x + 20.5 * k, cy - 18., w, 36.), &name, f, th.text.a(if ui.i.focused { 0.86 } else { 0.42 }), Al::L);
        out
    }
    fn share_menu(&self) -> Vec<Item> {
        let l: Vec<String> = self.picked().into_iter().filter(|e| !e.dir).map(|e| e.path).collect();
        let mut v = vec![];
        if let Some(p) = l.first() { v.push(Item::new("Mail…", Cmd::App("mail-with".into(), p.clone())).i("mail")) }
        let all: Vec<String> = self.picked().into_iter().map(|e| e.path).collect();
        if !all.is_empty() { v.push(Item::new("Simple Drop…", Cmd::App("drop".into(), format!("files:{}", all.join("|")))).i("send")) }
        v.push(Item::new("Copy", Cmd::FinderAct("copy".into())).i("copy"));
        v.push(Item::new("Copy as Pathname", Cmd::FinderAct("copypath".into())).i("clipboard"));
        v.push(Item::new("Compress", Cmd::FinderAct("compress".into())).i("package"));
        v
    }
    pub(super) fn list_glass(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        const HEAD: f32 = 28.;
        const ROW: f32 = 20.;
        let kinds = v.w > 520.;
        let gray = th.text.a(if th.dark { 0.55 } else { 0.5 });
        let dx = v.right() - 197.5;
        let kx = if kinds { dx - 115. } else { dx };
        let sx = kx - 97.;
        let when_ = if self.changed { ("Date Modified", Sort::Date, "date") } else { ("Date Added", Sort::Added, "added") };
        let mut cols = vec![("Name", Sort::Name, "name", v.x + 55., sx), ("Size", Sort::Size, "size", sx + 6., kx)];
        if kinds { cols.push(("Kind", Sort::Kind, "kind", kx + 5.5, dx)) }
        cols.push((when_.0, when_.1, when_.2, dx + 5.5, v.right() - 10.));
        for (n, s, k, x, end) in &cols {
            let on = self.sort == *s;
            let b = r(*x - 5., v.y, *end - *x, HEAD);
            let f = F(11., if on { BOLD } else { REG });
            ui.c.text(r(*x, v.y, 120., HEAD), n, f, if on { th.text.a(0.92) } else { gray }, Al::L);
            if on { ui.c.sym_w(if self.asc { "chevron-down" } else { "chevron-up" }, *end - 11., v.y + HEAD / 2., 10., th.text.a(0.7), 2.4) }
            if *k != "name" { ui.c.rect(r(*x - 6., v.y + 6., 0.8, 16.), th.text.a(0.12)) }
            let o = ui.click(hid(k, 61), b);
            if o.clicked { self.act(&format!("sort:{k}"), ui.cx) }
            if o.right { let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1); ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), vec![Item::new("Date Added", Cmd::FinderAct("col:added".into())).on(!self.changed), Item::new("Date Modified", Cmd::FinderAct("col:changed".into())).on(self.changed)], (x, y, false)))) }
        }
        ui.c.rect(r(v.x, v.y + HEAD, v.w, 0.9), th.text.a(if th.dark { 0.13 } else { 0.11 }));
        let v = r(v.x, v.y + HEAD + 1., v.w, v.h - HEAD - 1.);
        // where each row stands, headings between them
        let heads = self.heads.clone();
        let above = |i: usize| heads.iter().filter(|h| h.0 <= i).count() as f32 * 30.;
        let total = self.list.len() as f32 * ROW + heads.len() as f32 * 30. + 12.;
        let id = hid("flist", 0);
        let off = ui.scroll_begin(id, v, total);
        for (i, h) in &heads { let y = v.y + 2. + *i as f32 * ROW + above(*i) - 30. - off; if y > v.y - 30. && y < v.bottom() { ui.c.text(r(v.x + 20., y + 8., 300., 18.), h, F(12., BOLD), th.text.a(0.75), Al::L); } }
        let first = if heads.is_empty() { (off / ROW) as usize } else { 0 };
        let many = (v.h / ROW) as usize + 3;
        for k in first..if heads.is_empty() { first + many } else { self.list.len() } {
            let b = r(v.x + 10., v.y + 1.5 + k as f32 * ROW + above(k) - off, v.w - 20., ROW);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            if k % 2 == 1 { ui.c.rr(b, 6., th.text.a(if th.dark { 0.046 } else { 0.044 })) }
            if k >= self.list.len() { continue }
            let e = self.list[k].clone();
            let ind = e.depth as f32 * 16.;
            let tri = r(v.x + 11. + ind, b.y, 17., ROW);
            let open = self.unfold.contains(&e.path);
            let fold = e.dir && e.app.is_none() && heads.is_empty();
            let turn = fold && ui.click(hid(&e.path, 15), tri).clicked;
            let drop = self.item(ui, k, b);
            let on = self.sel.contains(&k);
            let hi = (on || drop) && ui.i.focused;
            if on || drop { ui.c.rr(b, 6., if ui.i.focused { th.accent } else { th.text.a(0.12) }) }
            let (ink, dim) = if hi { (Col::WHITE, Col::WHITE.a(0.85)) } else { (th.text.a(0.88), gray) };
            if fold { ui.c.sym_w(if open { "chevron-down" } else { "chevron-right" }, v.x + 19. + ind, b.cy(), 10., if hi { ink } else { th.text.a(0.5) }, 2.8) }
            pic(ui, &e, R::center(v.x + 34. + ind, b.cy(), 16., 16.), th.accent);
            let name_w = sx - v.x - 47. - ind - 8.;
            if self.rename.as_ref().is_some_and(|x| x.0 == e.path) { self.rename_box(ui, r(v.x + 47. + ind, b.y, name_w, ROW), Al::L) } else {
                let f = F(13., REG);
                let tags = labels::of(&e.path);
                let w = ui.c.text(r(v.x + 47. + ind, b.y, name_w + 2., ROW), &fit(&self.label(&e, ui.cx), f, name_w - if tags.is_empty() { 0. } else { 22. }, true), f, ink, Al::L);
                dots(ui, v.x + 47. + ind + w + 12., b.cy(), &tags, if hi { th.accent } else { th.win }, false)
            }
            let f = F(13., REG);
            ui.c.text(r(sx, b.y, kx - sx - 5.5, ROW), &if e.dir && self.path != "computer:" || e.app.is_some() { "--".into() } else { plat::size_str(e.size) }, f, dim, Al::Rt);
            if kinds { ui.c.text(r(kx + 7.5, b.y, 104., ROW), &fit(&kind(&e), f, 100., true), f, dim, Al::L); }
            ui.c.text(r(dx + 7.5, b.y, 186., ROW), &fit(&when(if self.changed { e.time } else { e.added }), f, 184., false), f, dim, Al::L);
            if turn { if open { self.unfold.remove(&e.path); } else { self.unfold.insert(e.path.clone()); } self.arrange(); break }
        }
        self.background(ui, v);
        ui.scroll_end(id, v, total);
    }
    /// Where everything stands in the grid: the heading's height is added before each group.
    pub(super) fn icons_glass(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let sz = ui.cx.cfg.finder_icon_size;
        let ch = self.cell_h(ui.cx);
        let cols = ((v.w - 20.) / (sz + 58.)).floor().max(1.) as usize;
        self.grid = cols;
        let cw = (v.w - 20.) / cols as f32;
        let mut spots = Vec::with_capacity(self.list.len());
        let (mut y, mut c) = (4., 0);
        let mut titles = vec![];
        let mut heads = self.heads.iter().peekable();
        for i in 0..self.list.len() {
            if heads.peek().is_some_and(|h| h.0 == i) { if c > 0 { y += ch; c = 0 } titles.push((y, heads.next().unwrap().1.clone())); y += 34. }
            spots.push((c, y));
            c += 1;
            if c == cols { c = 0; y += ch }
        }
        if c > 0 { y += ch }
        let total = y + 16.;
        let id = hid("ficon", 0);
        let off = ui.scroll_begin(id, v, total);
        for (y, t) in titles { let y = v.y + y - off; if y > v.y - 34. && y < v.bottom() { ui.c.text(r(v.x + 20., y + 8., 300., 20.), &t, F(13., BOLD), th.text.a(0.8), Al::L); ui.c.rect(r(v.x + 20., y + 31., v.w - 40., 0.7), th.sep) } }
        for i in 0..self.list.len() {
            let c = r(v.x + 10. + spots[i].0 as f32 * cw, v.y + spots[i].1 - off, cw, ch);
            if c.bottom() < v.y || c.y > v.bottom() { continue }
            let e = self.list[i].clone();
            let ic = R::center(c.cx(), c.y + 24. + sz / 2., sz, sz);
            // an app's tile has air around it, as drawn
            let art = if e.app.is_some() { ic.inset(sz * 0.095) } else { ic };
            let f = F(12.6, REG);
            let drop = self.item(ui, i, r(ic.x - 8., ic.y - 4., sz + 16., ch - 24.));
            let on = self.sel.contains(&i);
            if on || drop { ui.c.rr(ic.inset(-3.), 9., if drop { th.accent.a(0.35) } else { th.text.a(0.11) }) }
            pic(ui, &e, art, th.accent);
            if self.rename.as_ref().is_some_and(|x| x.0 == e.path) { self.rename_box(ui, r(c.x, ic.bottom() + 6., c.w, 18.), Al::C); continue }
            let mut l = wrap(&self.label(&e, ui.cx), f, cw - 14., 3);
            if l.len() > 2 { l.truncate(2); l[1] = fit(&format!("{}…", l[1]), f, cw - 14., true); }
            let tags = labels::of(&e.path);
            for (k, t) in l.iter().enumerate() {
                let tw = measure(t, f);
                let b = R::center(c.cx(), ic.bottom() + 15. + k as f32 * 16., tw + 11., 17.);
                if k == 0 { dots(ui, c.cx() - tw / 2. - 11., b.cy(), &tags, th.win, true) }
                if on { ui.c.rr(b, 5., if ui.i.focused { th.accent } else { th.text.a(0.12) }) }
                ui.c.text(b.inset(-2.), t, f, if on && ui.i.focused { Col::WHITE } else { th.text.a(0.9) }, Al::C);
            }
        }
        self.background(ui, v);
        ui.scroll_end(id, v, total);
    }
    /// What can be done with an app.
    pub(super) fn app_menu(&self, cx: &Cx) -> Vec<Item> {
        let Some((k, p, name)) = self.picked().first().and_then(|e| e.app.clone().map(|a| (a.0, a.1, e.name.clone()))) else { return vec![Item::new("Get More Apps…", Cmd::App("store".into(), String::new())).i("shopping-bag"), Item::new("Look Again", Cmd::App("apps-again".into(), String::new())).i("refresh-cw")] };
        let ic = |i: Item, s: &str| if cx.th.every_icon() { i.i(s) } else { i };
        let mut v = vec![ic(Item::new("Open", Cmd::FinderAct("open".into())), "external-link")];
        if !matches!(k.as_str(), "settings" | "apps" | "sysmon") {
            v.push(ic(if cx.cfg.pinned(&k) { Item::new("Remove from Dock", Cmd::Unpin(k.clone())) } else { Item::new("Keep in Dock", Cmd::Pin(crate::config::Pin { key: k.clone(), name: name.clone(), path: p.clone() })) }, "dock"));
        }
        if let Some(id) = k.strip_prefix("sse:") { v.push(Item::sep()); v.push(ic(Item::new(&format!("Remove “{name}”…"), Cmd::Show(Popup::Alert(format!("Remove “{name}”?"), "The app is taken off this PC. What it saved stays, in case you add it again.".into(), "Remove".into(), Box::new(Cmd::App("sse-out".into(), id.into()))))), "trash-2")) }
        else if k.starts_with("mac:") {
            v.insert(1, ic(Item::new("Mac App Options…", Cmd::MacApp(p.clone(), true)), "sliders-horizontal"));
            v.push(Item::sep());
            if let Some(d) = Path::new(&p).parent() { v.push(ic(Item::new("Show Where It Is", Cmd::FinderAct(format!("go:{}", d.to_string_lossy()))), "folder")) }
            v.push(ic(Item::new(&format!("Move to {}", cx.th.app_name("trash")), Cmd::App("mac-out".into(), p.clone())), "trash-2"))
        }
        else if let Some(d) = Path::new(&p).parent().filter(|d| d.is_dir()) { v.push(Item::sep()); v.push(ic(Item::new("Show Where It Is", Cmd::FinderAct(format!("go:{}", d.to_string_lossy()))), "folder")); v.push(ic(Item::new("Uninstall…", Cmd::Uri("ms-settings:appsfeatures".into())), "trash-2")) }
        v
    }
}
