//! Reminders and Calendar. Times are those on the wall: an appointment at nine stays at nine.
use super::*;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};

pub fn wall(t: NaiveDateTime) -> i64 { t.and_utc().timestamp() }
pub fn when(t: i64) -> NaiveDateTime { chrono::DateTime::from_timestamp(t, 0).unwrap_or_default().naive_utc() }
fn now() -> i64 { wall(crate::clock::now()) }
fn today() -> NaiveDate { crate::clock::now().date() }
const AGAIN: [&str; 5] = ["Never", "Every Day", "Every Week", "Every Month", "Every Year"];
/// The same moment, one step of a repeat later.
fn next(t: NaiveDateTime, how: u8, n: i32) -> Option<NaiveDateTime> {
    match how {
        1 => t.checked_add_signed(Duration::days(n as i64)),
        2 => t.checked_add_signed(Duration::weeks(n as i64)),
        3 => t.checked_add_months(chrono::Months::new(n as u32)),
        _ => t.checked_add_months(chrono::Months::new(12 * n as u32)),
    }
}
/// What somebody types for a day or a time: "tomorrow 9", "fri 14:30", "12/24", "Dec 24 6pm". Gives the moment and whether a time was in it.
pub fn moment(s: &str, base: NaiveDate) -> Option<(NaiveDateTime, bool)> {
    let s = s.trim().to_lowercase().replace(',', " ").replace(" at ", " ");
    if s.is_empty() { return None }
    let (mut day, mut time, mut set) = (base, None, false);
    const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let w: Vec<&str> = s.split_whitespace().collect();
    let mut i = 0;
    while i < w.len() {
        let t = w[i];
        i += 1;
        if t == "today" || t == "now" { set = true; continue }
        if t == "tomorrow" { day = base + Duration::days(1); set = true; continue }
        if let Some(n) = DAYS.iter().position(|d| t.starts_with(d) && t.chars().all(char::is_alphabetic)) {
            let d = (n as i64 - base.weekday().num_days_from_monday() as i64).rem_euclid(7);
            day = base + Duration::days(if d == 0 { 7 } else { d });
            set = true;
            continue
        }
        if let Some(m) = MONTHS.iter().position(|m| t.starts_with(m)) {
            let d: u32 = w.get(i)?.trim_end_matches(char::is_alphabetic).parse().ok()?;
            i += 1;
            let y = w.get(i).and_then(|y| y.parse::<i32>().ok()).filter(|y| (1900..2200).contains(y));
            if y.is_some() { i += 1 }
            let d1 = NaiveDate::from_ymd_opt(y.unwrap_or(base.year()), m as u32 + 1, d)?;
            day = if y.is_none() && d1 < base { NaiveDate::from_ymd_opt(base.year() + 1, m as u32 + 1, d)? } else { d1 };
            set = true;
            continue
        }
        if let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") { day = d; set = true; continue }
        if let Some((a, b)) = t.split_once('/') {
            let (b, y) = b.split_once('/').map_or((b, None), |(b, y)| (b, y.parse::<i32>().ok().map(|y| if y < 100 { 2000 + y } else { y })));
            let d1 = NaiveDate::from_ymd_opt(y.unwrap_or(base.year()), a.parse().ok()?, b.parse().ok()?)?;
            day = if y.is_none() && d1 < base { NaiveDate::from_ymd_opt(base.year() + 1, d1.month(), d1.day())? } else { d1 };
            set = true;
            continue
        }
        // 9, 9:30, 9pm, 14:30, and "9 pm"
        let half = |t: &str| if t.ends_with("pm") { Some(12) } else if t.ends_with("am") { Some(0) } else { None };
        let mut h = half(t);
        let n = t.trim_end_matches(['a', 'p', 'm']);
        let (a, b) = n.split_once(':').unwrap_or((n, "0"));
        let (mut a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
        if h.is_none() { if let Some(x) = w.get(i).filter(|x| **x == "am" || **x == "pm") { h = half(x); i += 1 } }
        if let Some(h) = h { if a == 0 || a > 12 { return None } a = a % 12 + h }
        time = Some(chrono::NaiveTime::from_hms_opt(a, b, 0)?);
        set = true
    }
    set.then(|| (day.and_time(time.unwrap_or_default()), time.is_some()))
}
/// "Today, 9:00 AM" and the like.
pub fn said(t: i64, timed: bool, h24: bool) -> String {
    let w = when(t);
    let d = match (w.date() - today()).num_days() { 0 => "Today".into(), 1 => "Tomorrow".into(), -1 => "Yesterday".into(), 2..=6 => w.format("%A").to_string(), _ if w.year() == today().year() => w.format("%b %-d").to_string(), _ => w.format("%b %-d, %Y").to_string() };
    if timed { format!("{d}, {}", w.format(if h24 { "%H:%M" } else { "%-I:%M %p" })) } else { d }
}

// ---------------------------------------------------------------- reminders

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: u64,
    pub list: u64,
    pub title: String,
    pub note: String,
    /// When it is due, or 0
    pub at: i64,
    pub timed: bool,
    pub flag: bool,
    pub again: u8,
    /// When it was done, or 0
    pub done: i64,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tasks {
    pub lists: Vec<(u64, String, u32)>,
    pub tasks: Vec<Task>,
}
impl Default for Tasks {
    fn default() -> Tasks { Tasks { lists: vec![(1, "Reminders".into(), 0xf78a1d)], tasks: vec![] } }
}
impl Tasks {
    /// Ticks one off. One that repeats comes back at its next time instead.
    pub fn tick(&mut self, id: u64, now: i64) {
        let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) else { return };
        if t.done > 0 { t.done = 0; return }
        if t.again > 0 && t.at > 0 {
            let mut old = t.clone();
            let first = when(t.at);
            let mut n = 1;
            while let Some(x) = next(first, t.again, n) { t.at = wall(x); if t.at > now || n > 5000 { break } n += 1 }
            (old.id, old.done, old.again) = (super::id(), now, 0);
            self.tasks.push(old)
        } else { t.done = now }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum See { Today, Later, All, Flagged, Done, List(u64) }
pub struct Todo {
    b: Tasks,
    see: See,
    edit: Option<(Task, String)>,
    list: Option<(u64, String, u32)>,
    new: String,
    find: String,
}
impl Todo {
    pub fn new(_: &str) -> Todo { Todo { b: load("reminders"), see: See::Today, edit: None, list: None, new: String::new(), find: String::new() } }
    fn keep(&self) { save("reminders", &self.b); }
    fn shown(&self, s: See) -> Vec<Task> {
        let end = wall(today().and_hms_opt(23, 59, 59).unwrap());
        let mut l: Vec<Task> = self.b.tasks.iter().filter(|t| match s {
            See::Today => t.done == 0 && t.at > 0 && t.at <= end,
            See::Later => t.done == 0 && t.at > 0,
            See::All => t.done == 0,
            See::Flagged => t.done == 0 && t.flag,
            See::Done => t.done > 0,
            See::List(l) => t.list == l && t.done == 0,
        }).cloned().collect();
        if s == See::Done { l.sort_by_key(|t| -t.done) } else { l.sort_by_key(|t| (t.at == 0, t.at, t.id)) }
        l
    }
}
impl Tool for Todo {
    fn has_sheet(&self) -> bool { self.edit.is_some() || self.list.is_some() }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        let id: u64 = v.parse().unwrap_or(0);
        match k {
            "show" | "edit" => self.edit = self.b.tasks.iter().find(|t| t.id == id).map(|t| (t.clone(), if t.at > 0 { said(t.at, t.timed, false) } else { String::new() })),
            "flag" => { if let Some(t) = self.b.tasks.iter_mut().find(|t| t.id == id) { t.flag = !t.flag } self.keep() }
            "delete" => { self.b.tasks.retain(|t| t.id != id); self.keep() }
            "list" => self.list = self.b.lists.iter().find(|l| l.0 == id).cloned(),
            "droplist" => { self.b.lists.retain(|l| l.0 != id); self.b.tasks.retain(|t| t.list != id); if self.b.lists.is_empty() { self.b.lists = Tasks::default().lists } self.see = See::Today; self.keep() }
            "again" => { let (id, n) = v.split_once(',').unwrap_or((v, "0")); if let Some(t) = self.b.tasks.iter_mut().find(|t| t.id.to_string() == id) { t.again = n.parse().unwrap_or(0) } self.keep() }
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let h24 = ui.cx.cfg.clock_24h;
        let sw = 246.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        // ---- the five cards
        let cards = [(See::Today, "Today", "calendar", 0x2f7df6), (See::Later, "Scheduled", "clock", 0xf0453f), (See::All, "All", "inbox", 0x5b5e66), (See::Flagged, "Flagged", "*flag", 0xf78a1d), (See::Done, "Completed", "check", 0x7b7e86)];
        let (cw, ch) = ((p.w - 30.) / 2., 56.);
        for (i, (s, n, sym, c)) in cards.iter().enumerate() {
            let b = r(p.x + 11. + (i % 2) as f32 * (cw + 8.), k.q.y + 54. + (i / 2) as f32 * (ch + 8.), cw, ch);
            let on = self.see == *s;
            let o = ui.click(hid("td-c", i), b);
            ui.c.rr(b, 10., if on { rgb(*c) } else if th.dark { Col::WHITE.a(if o.hover { 0.12 } else { 0.08 }) } else { Col::WHITE.a(if o.hover { 0.95 } else { 0.72 }) });
            ui.c.circle(b.x + 20., b.y + 19., 11.5, if on { Col::WHITE } else { rgb(*c) });
            ui.c.sym_w(sym, b.x + 20., b.y + 19., 13., if on { rgb(*c) } else { Col::WHITE }, 2.3);
            ui.c.text(r(b.x, b.y + 7., b.w - 11., 24.), &self.shown(*s).len().to_string(), F(19., BOLD), if on { Col::WHITE } else { th.text }, Al::Rt);
            ui.c.text(r(b.x + 10., b.bottom() - 21., b.w - 14., 17.), n, F(12.2, SEMI), if on { Col::WHITE } else { th.text2 }, Al::L);
            if o.clicked { self.see = *s }
        }
        let mut y = k.q.y + 54. + 3. * (ch + 8.) + 6.;
        heading(ui, p.x + 18., y, p.w - 30., "My Lists");
        y += 22.;
        for (id, n, c) in self.b.lists.clone() {
            let b = r(p.x + 10., y, p.w - 20., 31.);
            y += 32.;
            let on = self.see == See::List(id);
            let o = row(ui, hid("td-l", id as usize), b, "", rgb(c), &format!("        {n}"), &self.shown(See::List(id)).len().to_string(), on);
            ui.c.circle(b.x + 20., b.cy(), 10., rgb(c));
            ui.c.sym_w("list", b.x + 20., b.cy(), 11.5, Col::WHITE, 2.4);
            if o.clicked { self.see = See::List(id) }
            if o.right { here(ui, vec![Item::new("Edit List…", todo("reminders", &format!("list:{id}"))), Item::new("Delete List and Its Reminders", todo("reminders", &format!("droplist:{id}")))]) }
        }
        if row(ui, hid("td-new", 0), r(p.x + 10., p.bottom() - 40., p.w - 20., 30.), "circle-plus", th.text2, "Add List", "", false).clicked { self.list = Some((0, String::new(), HUES[5].1)) }
        // ---- the list
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        search(ui, &mut x, k.cy, hid("td-find", 0), &mut self.find, 170.);
        let into = match self.see { See::List(l) => l, _ => self.b.lists[0].0 };
        if group(ui, &mut x, k.cy, "td-t", &[("plus", self.see != See::Done)]).is_some() { ui.m.focus = hid("td-add", 0) }
        let (title, hue) = match self.see { See::List(l) => self.b.lists.iter().find(|x| x.0 == l).map_or(("List".into(), 0x2f7df6), |x| (x.1.clone(), x.2)), s => cards.iter().find(|c| c.0 == s).map_or(("".into(), 0), |c| (c.1.to_string(), c.3)) };
        ui.c.text(r(e.x + 26., e.y + k.bar + 2., e.w - 60., 36.), &title, F(26., BOLD), rgb(hue), Al::L);
        let w = self.find.to_lowercase();
        let l: Vec<Task> = if w.is_empty() { self.shown(self.see) } else { self.b.tasks.iter().filter(|t| t.title.to_lowercase().contains(&w) || t.note.to_lowercase().contains(&w)).cloned().collect() };
        let v = r(e.x, e.y + k.bar + 46., e.w, e.h - k.bar - 46.);
        let hs: Vec<f32> = l.iter().map(|t| 34. + if t.note.is_empty() { 0. } else { 17. } + if t.at > 0 { 17. } else { 0. }).collect();
        let add = self.see != See::Done;
        let tot = hs.iter().sum::<f32>() + if add { 44. } else { 0. } + 16.;
        let sid = hid("td-list", 0);
        let off = ui.scroll_begin(sid, v, tot);
        let mut y = v.y - off;
        let t0 = now();
        for (t, h) in l.iter().zip(&hs) {
            let b = r(v.x + 18., y, v.w - 36., *h);
            y += h;
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            let c = rgb(self.b.lists.iter().find(|l| l.0 == t.list).map_or(0x2f7df6, |l| l.2));
            let o = ui.click(hid("td-row", t.id as usize), r(b.x + 34., b.y, b.w - 34., b.h));
            if o.hover { ui.c.rr(r(b.x + 34., b.y + 1., b.w - 34., b.h - 3.), 7., th.text.a(0.035)) }
            let d = ui.click(hid("td-done", t.id as usize), r(b.x, b.y, 32., b.h));
            let (cx, cy) = (b.x + 16., b.y + 17.);
            if t.done > 0 { ui.c.circle(cx, cy, 5.6, c) }
            ui.c.ring(cx, cy, 8.8, 1.4, if t.done > 0 || d.hover { c } else { th.text3.a(1.3) });
            let mut tx = b.x + 42.;
            ui.c.text(r(tx, b.y + 7., b.w - 80., 20.), &fit(&crate::tongue::own(&t.title), F(14., REG), b.w - 80., false), F(14., REG), if t.done > 0 { th.text2 } else { th.text }, Al::L);
            if t.flag { ui.c.sym_w("*flag", b.right() - 14., cy, 13., rgb(0xf78a1d), 2.) }
            let mut yy = b.y + 26.;
            if !t.note.is_empty() { ui.c.text(r(tx, yy, b.w - 60., 17.), &fit(&crate::tongue::own(&t.note.replace('\n', " ")), F(12.2, REG), b.w - 60., false), F(12.2, REG), th.text2, Al::L); yy += 17. }
            if t.at > 0 {
                let late = t.done == 0 && if t.timed { t.at < t0 } else { when(t.at).date() < today() };
                let s = said(t.at, t.timed, h24);
                tx += ui.c.text(r(tx, yy, 300., 17.), &s, F(12.2, REG), if late { rgb(0xf0453f) } else { th.text2 }, Al::L);
                if t.again > 0 { ui.c.sym_w("refresh-cw", tx + 12., yy + 8.5, 10.5, th.text2, 2.2); ui.c.text(r(tx + 20., yy, 150., 17.), AGAIN[t.again.min(4) as usize], F(12.2, REG), th.text2, Al::L); }
            }
            if d.clicked { self.b.tick(t.id, t0); self.keep() }
            if o.clicked { self.edit = Some((t.clone(), if t.at > 0 { said(t.at, t.timed, h24) } else { String::new() })) }
            if o.right {
                let i = t.id;
                let c = |s: &str| todo("reminders", &format!("{s}:{i}"));
                here(ui, vec![Item::new("Edit…", c("edit")), Item::new(if t.flag { "Remove Flag" } else { "Flag" }, c("flag")), Item::sub("Repeat", AGAIN.iter().enumerate().map(|(n, s)| Item::new(s, todo("reminders", &format!("again:{i},{n}"))).on(t.again as usize == n)).collect()), Item::sep(), Item::new("Delete", c("delete"))])
            }
        }
        if add && w.is_empty() {
            let b = r(v.x + 18., y + 4., v.w - 36., 32.);
            ui.c.ring(b.x + 16., b.cy(), 8.8, 1.4, th.text3.a(0.8));
            let go = ui.field(hid("td-add", 0), r(b.x + 35., b.y, b.w - 40., b.h), &mut self.new, "New reminder. A day or time at the end counts: “Water the plants tomorrow 9am”", F(14., REG), true).1;
            if go && !self.new.trim().is_empty() {
                let (title, at) = split(self.new.trim(), today());
                let soon = if self.see == See::Today { wall(today().and_hms_opt(0, 0, 0).unwrap()) } else { 0 };
                self.b.tasks.push(Task { id: super::id(), list: into, title, at: at.map_or(soon, |a| wall(a.0)), timed: at.is_some_and(|a| a.1), flag: self.see == See::Flagged, ..Default::default() });
                self.new.clear();
                self.keep()
            }
        }
        if l.is_empty() && !add { empty(ui, v, "Nothing Done Yet", "") }
        ui.scroll_end(sid, v, tot);
        if ui.i.focused && ui.key(Key::Cmd('n')) { ui.m.focus = hid("td-add", 0) }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        if let Some((id, mut n, mut c)) = self.list.take() {
            let p = leaf(ui, k.q, 380., 190., if id == 0 { "New List" } else { "Edit List" });
            if ui.m.focus == 0 { ui.m.focus = hid("td-ln", 0); ui.m.caret = n.chars().count() }
            let go = ui.field(hid("td-ln", 0), r(p.x + 24., p.y + 52., p.w - 48., 30.), &mut n, "Name", F(13., REG), false).1;
            hues(ui, "td-lc", p.x + 26., p.y + 108., &mut c);
            let ok = !n.trim().is_empty();
            match answer(ui, p, "Save", ok).or((go && ok).then_some(true)) {
                None => self.list = Some((id, n, c)),
                Some(true) => {
                    if id == 0 { let i = super::id(); self.b.lists.push((i, n.trim().into(), c)); self.see = See::List(i) } else if let Some(l) = self.b.lists.iter_mut().find(|l| l.0 == id) { (l.1, l.2) = (n.trim().into(), c) }
                    self.keep()
                }
                _ => {}
            }
            return self.list.is_some()
        }
        let Some((mut t, mut s)) = self.edit.take() else { return false };
        let th = ui.cx.th.clone();
        let p = leaf(ui, k.q, 460., 322., "Reminder");
        let (x, w) = (p.x + 8., p.w - 32.);
        line(ui, hid("td-e", 0), x, p.y + 52., w, "Title", &mut t.title, "");
        line(ui, hid("td-e", 1), x, p.y + 90., w, "Notes", &mut t.note, "");
        line(ui, hid("td-e", 2), x, p.y + 128., w, "When", &mut s, "tomorrow 9am, fri 14:30, Dec 24");
        let m = moment(&s, today());
        let same = s == said(t.at, t.timed, ui.cx.cfg.clock_24h) && t.at > 0;
        let hint = if s.trim().is_empty() { "No date".into() } else if same { said(t.at, t.timed, ui.cx.cfg.clock_24h) } else { m.map_or("I can't read that as a day or time".into(), |m| said(wall(m.0), m.1, ui.cx.cfg.clock_24h)) };
        ui.c.text(r(x + 108., p.y + 157., w - 110., 17.), &hint, F(11.6, REG), if m.is_none() && !same && !s.trim().is_empty() { rgb(0xe0592a) } else { th.text2 }, Al::L);
        ui.c.text(r(x, p.y + 182., 96., 28.), "Repeat", F(13., REG), th.text2, Al::Rt);
        if let Some(i) = ui.segmented(hid("td-again", 0), r(x + 106., p.y + 183., w - 106., 26.), &["Never", "Day", "Week", "Month", "Year"], t.again as usize, false) { t.again = i as u8 }
        ui.c.text(r(x, p.y + 220., 96., 28.), "Flag", F(13., REG), th.text2, Al::Rt);
        if ui.toggle(hid("td-flag", 0), x + 146., p.y + 234., t.flag) { t.flag = !t.flag }
        let ok = !t.title.trim().is_empty() && (s.trim().is_empty() || same || m.is_some());
        match answer(ui, p, "Save", ok) {
            None => self.edit = Some((t, s)),
            Some(true) => {
                if s.trim().is_empty() { (t.at, t.timed) = (0, false) } else if !same { if let Some(m) = m { (t.at, t.timed) = (wall(m.0), m.1) } }
                if let Some(o) = self.b.tasks.iter_mut().find(|o| o.id == t.id) { *o = t }
                self.keep()
            }
            _ => {}
        }
        self.edit.is_some()
    }
}
/// Takes a day or time off the end of what was typed.
fn split(s: &str, base: NaiveDate) -> (String, Option<(NaiveDateTime, bool)>) {
    let w: Vec<&str> = s.split_whitespace().collect();
    for n in (1..=4.min(w.len().saturating_sub(1))).rev() {
        let end = w[w.len() - n..].join(" ");
        // a bare number at the end belongs to the title: "Buy eggs 12"
        if end.chars().all(|c| c.is_ascii_digit()) { continue }
        if let Some(m) = moment(&end, base) {
            let mut t = &w[..w.len() - n];
            if t.last().is_some_and(|l| ["at", "on", "by"].contains(l)) && t.len() > 1 { t = &t[..t.len() - 1] }
            return (t.join(" "), Some(m))
        }
    }
    (s.into(), None)
}

// ---------------------------------------------------------------- calendar

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: u64,
    pub cal: u64,
    pub title: String,
    pub place: String,
    pub note: String,
    pub a: i64,
    pub b: i64,
    pub all: bool,
    pub again: u8,
    /// Every so many steps of the repeat
    pub step: i32,
    /// The repeat ends then, or 0
    pub until: i64,
    /// Minutes before it, or -1
    pub alert: i32,
}
impl Default for Event {
    fn default() -> Event { Event { id: 0, cal: 1, title: String::new(), place: String::new(), note: String::new(), a: 0, b: 0, all: false, again: 0, step: 1, until: 0, alert: -1 } }
}
impl Event {
    /// Every time it takes place between two moments.
    pub fn between(&self, from: i64, to: i64) -> Vec<(i64, i64)> {
        let len = (self.b - self.a).max(0);
        // one that lasts no time still counts
        let hit = |a: i64| a < to && a + len.max(1) > from;
        if self.again == 0 { return if hit(self.a) { vec![(self.a, self.b.max(self.a))] } else { vec![] } }
        let first = when(self.a);
        let step = self.step.max(1);
        // start near the span rather than years before it
        let gone = (from - len - self.a).max(0) / 86400;
        let skip = (gone / (match self.again { 1 => 1, 2 => 7, 3 => 31, _ => 366 } * step as i64) - 1).max(0) as i32;
        let mut v = vec![];
        for n in skip..skip + 800 {
            let Some(t) = next(first, self.again, n * step) else { continue };
            let a = wall(t);
            if a >= to || self.until > 0 && a > self.until { break }
            if hit(a) { v.push((a, a + len)) }
        }
        v
    }
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Book {
    pub id: u64,
    pub name: String,
    pub hue: u32,
    /// Where a calendar somebody follows comes from
    pub url: String,
    pub hidden: bool,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Dates {
    pub books: Vec<Book>,
    pub events: Vec<Event>,
}
impl Default for Dates {
    fn default() -> Dates { Dates { books: vec![Book { id: 1, name: "Home".into(), hue: 0x2f7df6, ..Default::default() }, Book { id: 2, name: "Work".into(), hue: 0x9a56d6, ..Default::default() }], events: vec![] } }
}
/// Reads the calendar format every service exports. Times with a zone's name count as the wall's here.
pub fn ics(t: &str, cal: u64) -> Vec<Event> {
    let t = t.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut out = vec![];
    let mut e: Option<Event> = None;
    let un = |s: &str| s.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\");
    let time = |s: &str| -> Option<(i64, bool)> {
        let d = NaiveDate::parse_from_str(s.get(..8)?, "%Y%m%d").ok()?;
        if s.len() < 15 { return Some((wall(d.and_hms_opt(0, 0, 0)?), true)) }
        let w = wall(d.and_hms_opt(s.get(9..11)?.parse().ok()?, s.get(11..13)?.parse().ok()?, 0)?);
        Some((if s.ends_with('Z') { w + crate::clock::zone(w) as i64 } else { w }, false))
    };
    for l in t.lines() {
        let Some((k, v)) = l.split_once(':') else { continue };
        let k0 = k.split(';').next().unwrap_or("").to_uppercase();
        match (k0.as_str(), v.trim(), &mut e) {
            ("BEGIN", "VEVENT", _) => e = Some(Event { id: out.len() as u64 + 1, cal, ..Default::default() }),
            ("END", "VEVENT", Some(_)) => { let mut x = e.take().unwrap(); if x.b < x.a { x.b = x.a + if x.all { 86400 } else { 0 } } if x.a != 0 && out.len() < 20_000 { out.push(x) } }
            ("SUMMARY", v, Some(e)) => e.title = un(v),
            ("LOCATION", v, Some(e)) => e.place = un(v),
            ("DESCRIPTION", v, Some(e)) => e.note = un(v).chars().take(2000).collect(),
            ("DTSTART", v, Some(e)) => if let Some((t, all)) = time(v) { (e.a, e.all) = (t, all) },
            ("DTEND", v, Some(e)) => if let Some((t, _)) = time(v) { e.b = t },
            ("RRULE", v, Some(e)) => for p in v.split(';') {
                match p.split_once('=') {
                    Some(("FREQ", f)) => e.again = match f { "DAILY" => 1, "WEEKLY" => 2, "MONTHLY" => 3, "YEARLY" => 4, _ => 0 },
                    Some(("INTERVAL", n)) => e.step = n.parse().unwrap_or(1),
                    Some(("UNTIL", u)) => e.until = time(u).map_or(0, |t| t.0 + if t.1 { 86399 } else { 0 }),
                    Some(("COUNT", n)) => if let (Ok(n), true) = (n.parse::<i32>(), e.again > 0 && e.a > 0) { e.until = next(when(e.a), e.again, (n - 1).max(0) * e.step.max(1)).map_or(0, wall) },
                    _ => {}
                }
            },
            _ => {}
        }
    }
    out
}
type Kept = std::sync::Arc<std::sync::Mutex<(u64, Vec<Event>)>>;
pub struct Cal {
    b: Dates,
    /// Those from calendars that are followed
    far: Kept,
    seen: u64,
    day: NaiveDate,
    /// 0 day, 1 week, 2 month, 3 year
    view: usize,
    edit: Option<(Event, [String; 2])>,
    book: Option<Book>,
    tasks: Tasks,
    find: String,
}
impl Cal {
    pub fn new(what: &str) -> Cal {
        let mut c = Cal { b: load("calendar"), far: Default::default(), seen: 0, day: today(), view: 2, edit: None, book: None, tasks: load("reminders"), find: String::new() };
        if let Some(d) = what.strip_prefix("day:").and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) { (c.day, c.view) = (d, 0) }
        c.fetch();
        c
    }
    fn fetch(&self) {
        let l: Vec<Book> = self.b.books.iter().filter(|b| !b.url.is_empty()).cloned().collect();
        let far = self.far.clone();
        if l.is_empty() { let mut f = far.lock().unwrap(); f.1.clear(); f.0 += 1; return }
        std::thread::spawn(move || {
            let mut all = vec![];
            for b in l {
                let p = folder().join(format!("follow-{}.ics", b.id));
                let url = b.url.replacen("webcal://", "https://", 1);
                if let Some(d) = crate::plat::ask(&url, 8 << 20).filter(|d| d.windows(15).any(|w| w == b"BEGIN:VCALENDAR")) { let _ = std::fs::write(&p, d); }
                if let Ok(t) = std::fs::read(&p) { all.extend(ics(&String::from_utf8_lossy(&t), b.id)) }
            }
            let mut f = far.lock().unwrap();
            (f.0, f.1) = (f.0 + 1, all);
            drop(f);
            if let Some(w) = crate::views::terminal::WAKE.get() { w() }
        });
    }
    fn keep(&self) { save("calendar", &self.b); }
    /// What takes place on a day, whole days first.
    fn on(&self, d: NaiveDate) -> Vec<(Event, i64, i64, Col)> {
        let a = wall(d.and_hms_opt(0, 0, 0).unwrap());
        let far = self.far.lock().unwrap();
        let mut v: Vec<(Event, i64, i64, Col)> = vec![];
        for e in self.b.events.iter().chain(far.1.iter()) {
            let Some(b) = self.b.books.iter().find(|b| b.id == e.cal && !b.hidden) else { continue };
            for (s, t) in e.between(a, a + 86400) { v.push((e.clone(), s, t, rgb(b.hue))) }
        }
        for t in self.tasks.tasks.iter().filter(|t| t.done == 0 && t.at >= a && t.at < a + 86400) {
            v.push((Event { id: 0, title: t.title.clone(), a: t.at, b: t.at, all: !t.timed, note: "reminder".into(), ..Default::default() }, t.at, t.at, rgb(self.tasks.lists.iter().find(|l| l.0 == t.list).map_or(0xf78a1d, |l| l.2))))
        }
        v.sort_by_key(|e| (!e.0.all, e.1));
        v
    }
    fn fresh_event(&mut self, a: NaiveDateTime, all: bool) {
        let cal = self.b.books.iter().find(|b| b.url.is_empty()).map_or(1, |b| b.id);
        self.show(Event { cal, a: wall(a), b: wall(a) + if all { 86400 } else { 3600 }, all, alert: if all { -1 } else { 10 }, ..Default::default() })
    }
    fn show(&mut self, e: Event) {
        let f = |t: i64, all: bool| when(t).format(if all { "%b %-d, %Y" } else { "%b %-d, %Y %-I:%M %p" }).to_string();
        let t = [f(e.a, e.all), f(if e.all { (e.b - 86400).max(e.a) } else { e.b }, e.all)];
        self.edit = Some((e, t))
    }
    fn chip(&mut self, ui: &mut Ui, id: u64, q: R, e: &(Event, i64, i64, Col), h24: bool) {
        let th = ui.cx.th.clone();
        let o = ui.click(id, q);
        let solid = e.0.all;
        let k = if q.h < 24. { 4. } else { 6. };
        ui.c.rr(q, k, if solid { e.3.a(if o.hover { 1. } else { 0.88 }) } else { e.3.a(if o.hover { 0.30 } else { 0.18 }) });
        if !solid { ui.c.rr(r(q.x + 2., q.y + 2.5, 3., q.h - 5.), 1.5, e.3) }
        let ink = if solid { Col::WHITE } else if th.dark { e.3.mix(Col::WHITE, 0.55) } else { e.3.mix(Col::BLACK, 0.42) };
        let task = e.0.note == "reminder" && e.0.id == 0;
        let x = q.x + if solid { 6. } else { 9. };
        let tm = when(e.1).format(if h24 { "%H:%M" } else { "%-I:%M" }).to_string();
        let title = if e.0.title.is_empty() { "New Event" } else { &e.0.title };
        if q.h < 34. {
            let tw = if solid || q.w < 90. { 0. } else { measure(&tm, F(10.6, REG)) + 6. };
            ui.c.text(r(x, q.y, q.w - tw - 12., q.h.min(18.)), &fit(&crate::tongue::own(&format!("{}{title}", if task { "○ " } else { "" })), F(11.2, SEMI), q.w - tw - 12., false), F(11.2, SEMI), ink, Al::L);
            if tw > 0. { ui.c.text(r(q.x, q.y, q.w - 5., q.h.min(18.)), &tm, F(10.6, REG), ink.a(0.8), Al::Rt); }
        } else {
            ui.c.para(r(x, q.y + 3., q.w - 12., 15.), &crate::tongue::own(title), F(11.8, SEMI), ink, 15., ((q.h - 18.) / 15.).max(1.) as usize, Al::L);
            if q.h > 40. { ui.c.text(r(x, q.bottom() - 18., q.w - 12., 15.), &fit(&if e.0.place.is_empty() { tm } else { format!("{tm}  {}", e.0.place) }, F(10.8, REG), q.w - 12., false), F(10.8, REG), ink.a(0.85), Al::L); }
        }
        if o.clicked && !task && self.b.events.iter().any(|x| x.id == e.0.id && x.cal == e.0.cal) { self.show(e.0.clone()) }
    }
    fn month(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let h24 = ui.cx.cfg.clock_24h;
        let first = self.day.with_day(1).unwrap();
        let start = first - Duration::days(first.weekday().num_days_from_sunday() as i64);
        let w = v.w / 7.;
        for i in 0..7 { ui.c.text(r(v.x + i as f32 * w, v.y, w - 8., 22.), &(start + Duration::days(i as i64)).format("%a").to_string(), F(11.8, REG), th.text2, Al::Rt); }
        let g = r(v.x, v.y + 24., v.w, v.h - 24.);
        let h = g.h / 6.;
        for n in 0..42 {
            let d = start + Duration::days(n);
            let c = r(g.x + (n % 7) as f32 * w, g.y + (n / 7) as f32 * h, w, h);
            if matches!(n % 7, 0 | 6) { ui.c.rect(c, th.text.a(0.022)) }
            ui.c.rect(r(c.x, c.y, c.w, 0.7), th.sep);
            if n % 7 > 0 { ui.c.rect(r(c.x, c.y, 0.7, c.h), th.sep.a(0.7)) }
            let now = d == today();
            let t = if d.day() == 1 { d.format("%b %-d").to_string() } else { d.day().to_string() };
            if now { ui.c.circle(c.right() - 15., c.y + 14., 10.5, rgb(0xf0453f)) }
            ui.c.text(if now { R::center(c.right() - 15., c.y + 14., 22., 20.) } else { r(c.x, c.y + 4., c.w - 8., 20.) }, &t, F(12.8, if now { SEMI } else { REG }), if now { Col::WHITE } else if d.month() == self.day.month() { th.text } else { th.text3 }, if now { Al::C } else { Al::Rt });
            let l = self.on(d);
            let room = ((c.h - 28.) / 19.).max(0.) as usize;
            for (i, e) in l.iter().take(if l.len() > room { room.saturating_sub(1) } else { room }).enumerate() { self.chip(ui, hid("cal-e", (n as usize) * 40 + i), r(c.x + 3., c.y + 26. + i as f32 * 19., c.w - 6., 17.5), e, h24) }
            if l.len() > room && room > 0 { ui.c.text(r(c.x + 6., c.y + 26. + (room - 1) as f32 * 19., c.w - 12., 17.), &format!("{} more", l.len() - room + 1), F(11., REG), th.text2, Al::L); }
            let o = ui.click(hid("cal-d", n as usize), c);
            if o.dbl && ui.m.active == hid("cal-d", n as usize) { self.fresh_event(d.and_hms_opt(9, 0, 0).unwrap(), false) } else if o.clicked { if r(c.x, c.y, c.w, 26.).has(ui.i.mouse) || l.len() > room { (self.day, self.view) = (d, 0) } else { self.day = d } }
            if self.day == d && !now { ui.c.stroke(c.inset(1.), 3., 1.4, th.accent.a(0.55)) }
        }
    }
    fn days(&mut self, ui: &mut Ui, v: R, n: i64) {
        let th = ui.cx.th.clone();
        let h24 = ui.cx.cfg.clock_24h;
        let start = if n == 7 { self.day - Duration::days(self.day.weekday().num_days_from_sunday() as i64) } else { self.day };
        let gut = 54.;
        let w = (v.w - gut - 8.) / n as f32;
        let lists: Vec<Vec<(Event, i64, i64, Col)>> = (0..n).map(|i| self.on(start + Duration::days(i))).collect();
        let whole = lists.iter().map(|l| l.iter().filter(|e| e.0.all).count()).max().unwrap_or(0).min(5) as f32;
        for i in 0..n {
            let d = start + Duration::days(i);
            let x = v.x + gut + i as f32 * w;
            let now = d == today();
            let (a, b) = (d.format(if n == 1 { "%A" } else { "%a" }).to_string(), d.day().to_string());
            let aw = measure(&a, F(13., REG));
            let x0 = x + (w - aw - 30.) / 2.;
            ui.c.text(r(x0, v.y, aw + 4., 28.), &a, F(13., REG), th.text2, Al::L);
            if now { ui.c.circle(x0 + aw + 18., v.y + 14., 12., rgb(0xf0453f)) }
            ui.c.text(R::center(x0 + aw + 18., v.y + 14., 28., 24.), &b, F(15., SEMI), if now { Col::WHITE } else { th.text }, Al::C);
            for (j, e) in lists[i as usize].iter().filter(|e| e.0.all).take(5).enumerate() { self.chip(ui, hid("cal-w", i as usize * 40 + j), r(x + 2., v.y + 33. + j as f32 * 20., w - 4., 18.), e, h24) }
        }
        if whole > 0. { ui.c.text(r(v.x, v.y + 33., gut - 8., 18.), "all-day", F(10.8, REG), th.text2, Al::Rt); }
        let g = r(v.x, v.y + 36. + whole * 20., v.w, v.h - 36. - whole * 20.);
        ui.c.rect(r(g.x, g.y, g.w, 0.7), th.sep);
        const H: f32 = 48.;
        let id = hid("cal-hours", 0);
        // the first look is at the morning
        if !ui.m.scroll.contains_key(&id) { ui.m.scroll.insert(id, (H * 7.5, H * 7.5, 0.)); }
        let off = ui.scroll_begin(id, g, 24. * H + 12.);
        let y0 = g.y + 6. - off;
        for h in 0..24 {
            let y = y0 + h as f32 * H;
            if y < g.y - H || y > g.bottom() { continue }
            ui.c.rect(r(g.x + gut, y, g.w - gut, 0.6), th.sep.a(0.9));
            if h > 0 { ui.c.text(r(g.x, y - 8., gut - 8., 16.), &if h24 { format!("{h:02}:00") } else { format!("{} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) }, F(10.8, REG), th.text2, Al::Rt); }
        }
        for i in 0..n {
            let d = start + Duration::days(i);
            let x = g.x + gut + i as f32 * w;
            if i > 0 { ui.c.rect(r(x, g.y, 0.6, g.h), th.sep) }
            let zero = wall(d.and_hms_opt(0, 0, 0).unwrap());
            let l: Vec<(Event, i64, i64, Col)> = lists[i as usize].iter().filter(|e| !e.0.all).cloned().collect();
            // those that overlap stand side by side
            let span = |e: &(Event, i64, i64, Col)| ((e.1 - zero).max(0) as f32 / 3600. * H, ((e.2 - zero).min(86400) as f32 / 3600. * H).max((e.1 - zero).max(0) as f32 / 3600. * H + 19.));
            let mut col = vec![0usize; l.len()];
            for a in 0..l.len() { while (0..a).any(|b| col[b] == col[a] && span(&l[b]).1 > span(&l[a]).0 && span(&l[b]).0 < span(&l[a]).1) { col[a] += 1 } }
            for (j, e) in l.iter().enumerate() {
                let (a, b) = span(e);
                let many = (0..l.len()).filter(|k| span(&l[*k]).1 > a && span(&l[*k]).0 < b).map(|k| col[k] + 1).max().unwrap_or(1) as f32;
                let cw = (w - 5.) / many;
                self.chip(ui, hid("cal-h", i as usize * 60 + j), r(x + 2. + col[j] as f32 * cw, y0 + a + 0.8, cw - 1.5, b - a - 1.6), e, h24)
            }
            if d == today() {
                let y = y0 + (now() - zero) as f32 / 3600. * H;
                ui.c.rect(r(x, y - 0.7, w, 1.5), rgb(0xf0453f));
                ui.c.circle(x, y, 4., rgb(0xf0453f));
                ui.m.blink = true;
                ui.m.pace = 20.
            }
            let o = ui.click(hid("cal-slot", i as usize), r(x, g.y, w, g.h));
            if o.dbl && ui.m.active == hid("cal-slot", i as usize) {
                let m = (((ui.i.mouse.1 - y0) / H * 2.).floor().clamp(0., 47.) * 30.) as u32;
                self.fresh_event(d.and_hms_opt(m / 60, m % 60, 0).unwrap(), false)
            }
        }
        ui.scroll_end(id, g, 24. * H + 12.)
    }
    fn year(&mut self, ui: &mut Ui, v: R) {
        let (w, h) = (v.w / 4., v.h / 3.);
        for m in 0..12 {
            let d = NaiveDate::from_ymd_opt(self.day.year(), m as u32 + 1, 1).unwrap();
            let q = r(v.x + (m % 4) as f32 * w + 10., v.y + (m / 4) as f32 * h + 4., w - 20., h - 12.);
            if let Some(d) = small(ui, 100 + m * 50, q, d, self.day, true) { self.day = d; self.view = 0 }
        }
    }
}
/// A small month. Says which day was clicked.
fn small(ui: &mut Ui, id: usize, q: R, m: NaiveDate, on: NaiveDate, head: bool) -> Option<NaiveDate> {
    let th = ui.cx.th.clone();
    let first = m.with_day(1).unwrap();
    let start = first - Duration::days(first.weekday().num_days_from_sunday() as i64);
    let top = if head { 24. } else { 0. };
    if head { ui.c.text(r(q.x + 4., q.y, q.w, 22.), &first.format("%B").to_string(), F(14., BOLD), if m.month() == today().month() && m.year() == today().year() { rgb(0xf0453f) } else { th.text }, Al::L); }
    let (w, h) = (q.w / 7., ((q.h - top) / 7.).min(24.));
    for (i, d) in crate::tongue::week().iter().enumerate() { ui.c.text(r(q.x + i as f32 * w, q.y + top, w, h), d, F(10., SEMI), th.text3.a(1.2), Al::C); }
    let mut hit = None;
    for n in 0..42 {
        let d = start + Duration::days(n);
        if head && d.month() != m.month() { continue }
        let c = r(q.x + (n % 7) as f32 * w, q.y + top + (n / 7 + 1) as f32 * h, w, h);
        let (now, pick) = (d == today(), d == on && !head);
        let k = (w.min(h) / 2. - 0.5).min(10.5);
        if now { ui.c.circle(c.cx(), c.cy(), k, rgb(0xf0453f)) } else if pick { ui.c.circle(c.cx(), c.cy(), k, th.text.a(0.14)) }
        ui.c.text(c, &d.day().to_string(), F(if h < 19. { 10. } else { 11.2 }, if now { BOLD } else { REG }), if now { Col::WHITE } else if d.month() == m.month() { th.text } else { th.text3 }, Al::C);
        if ui.click(hid("cal-small", id + n as usize), c).clicked { hit = Some(d) }
    }
    hit
}
impl Tool for Cal {
    fn has_sheet(&self) -> bool { self.edit.is_some() || self.book.is_some() }
    fn fresh(&mut self) -> bool { let n = self.far.lock().unwrap().0; std::mem::replace(&mut self.seen, n) != n }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        let id: u64 = v.parse().unwrap_or(0);
        match k {
            "day" => if let Ok(d) = NaiveDate::parse_from_str(v, "%Y-%m-%d") { (self.day, self.view) = (d, 0) },
            "show" => if let Some(e) = self.b.events.iter().find(|e| e.id == id).cloned() { let d = when(e.a).date(); (self.day, self.view) = (d, 0) },
            "view" => self.view = (id as usize).min(3),
            "new" => self.fresh_event(self.day.and_hms_opt(9, 0, 0).unwrap(), false),
            "book" => self.book = self.b.books.iter().find(|b| b.id == id).cloned(),
            "drop" => { self.b.books.retain(|b| b.id != id); self.b.events.retain(|e| e.cal != id); if self.b.books.iter().all(|b| !b.url.is_empty()) { self.b.books.insert(0, Dates::default().books.remove(0)) } self.keep(); self.fetch() }
            "file" => if let Ok(t) = std::fs::read(v) {
                let cal = self.b.books.iter().find(|b| b.url.is_empty()).map_or(1, |b| b.id);
                self.b.events.extend(ics(&String::from_utf8_lossy(&t), cal).into_iter().map(|e| Event { id: super::id(), ..e }));
                self.keep()
            },
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let sw = 206.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let mut y = k.q.y + 54.;
        heading(ui, p.x + 18., y, 140., "Calendars");
        y += 22.;
        for b in self.b.books.clone() {
            let q = r(p.x + 10., y, p.w - 20., 28.);
            y += 29.;
            let o = ui.click(hid("cal-b", b.id as usize), q);
            if o.hover { ui.c.rr(q, 7., th.text.a(0.04)) }
            let c = R::center(q.x + 17., q.cy(), 15., 15.);
            if b.hidden { ui.c.stroke(c, 4., 1.4, rgb(b.hue)) } else { ui.c.rr(c, 4., rgb(b.hue)); ui.c.sym_w("check", c.cx(), c.cy(), 11., Col::WHITE, 3.4) }
            ui.c.text(r(q.x + 33., q.y, q.w - 50., q.h), &fit(&crate::tongue::own(&b.name), F(13., MED), q.w - 54., false), F(13., MED), th.text, Al::L);
            if !b.url.is_empty() { ui.c.sym_w("rss", q.right() - 14., q.cy(), 11., th.text3, 2.2) }
            if o.clicked { if let Some(x) = self.b.books.iter_mut().find(|x| x.id == b.id) { x.hidden = !x.hidden } self.keep() }
            if o.right { here(ui, vec![Item::new("Edit…", todo("calendar", &format!("book:{}", b.id))), Item::new("Delete Calendar and Its Events", todo("calendar", &format!("drop:{}", b.id)))]) }
        }
        if row(ui, hid("cal-add", 0), r(p.x + 10., y + 2., p.w - 20., 28.), "circle-plus", th.text2, "Add Calendar", "", false).clicked { self.book = Some(Book { hue: HUES[3].1, ..Default::default() }) }
        let m = r(p.x + 12., p.bottom() - 190., p.w - 24., 176.);
        ui.c.text(r(m.x + 4., m.y - 24., m.w, 20.), &self.day.format("%B %Y").to_string(), F(12.4, BOLD), th.text, Al::L);
        if let Some(d) = small(ui, 0, m, self.day, self.day, false) { self.day = d }
        // ---- the bar
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        search(ui, &mut x, k.cy, hid("cal-find", 0), &mut self.find, 150.);
        if group(ui, &mut x, k.cy, "cal-new", &[("plus", true)]).is_some() || ui.i.focused && ui.key(Key::Cmd('n')) {
            let h = crate::clock::now().hour().min(22) + 1;
            self.fresh_event(self.day.and_hms_opt(h, 0, 0).unwrap(), false)
        }
        if let Some(i) = ui.segmented(hid("cal-v", 0), r(x - 232., k.cy - 14., 232., 28.), &["Day", "Week", "Month", "Year"], self.view, false) { self.view = i }
        x -= 244.;
        let _ = x;
        let t = match self.view { 3 => self.day.format("%Y").to_string(), 0 => self.day.format("%B %-d, %Y").to_string(), _ => self.day.format("%B %Y").to_string() };
        ui.c.text(r(e.x + 22., e.y + k.bar + 6., 360., 34.), &t, F(24., BOLD), th.text, Al::L);
        let ax = e.right() - 22.;
        let mv = |d: NaiveDate, v: usize, s: i32| match v { 0 => d + Duration::days(s as i64), 1 => d + Duration::days(7 * s as i64), v => { let n = if v == 2 { 1 } else { 12 }; if s > 0 { d.checked_add_months(chrono::Months::new(n)) } else { d.checked_sub_months(chrono::Months::new(n)) }.unwrap_or(d) } };
        if ui.tool(hid("cal-next", 0), R::center(ax - 10., e.y + k.bar + 23., 28., 26.), "chevron-right", false, false).clicked || ui.i.focused && ui.m.focus == 0 && ui.key(Key::Right) { self.day = mv(self.day, self.view, 1) }
        if ui.button(hid("cal-today", 0), R::center(ax - 60., e.y + k.bar + 23., 66., 24.), "Today", false) { self.day = today() }
        if ui.tool(hid("cal-prev", 0), R::center(ax - 110., e.y + k.bar + 23., 28., 26.), "chevron-left", false, false).clicked || ui.i.focused && ui.m.focus == 0 && ui.key(Key::Left) { self.day = mv(self.day, self.view, -1) }
        let v = r(e.x + 10., e.y + k.bar + 46., e.w - 20., e.h - k.bar - 54.);
        if !self.find.trim().is_empty() { return self.hits(ui, v) }
        match self.view { 0 => self.days(ui, v, 1), 1 => self.days(ui, v, 7), 2 => self.month(ui, v), _ => self.year(ui, v) }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let th = ui.cx.th.clone();
        if let Some(mut b) = self.book.take() {
            let new = b.id == 0;
            let p = leaf(ui, k.q, 440., 236., if new { "Add Calendar" } else { "Calendar" });
            line(ui, hid("cal-bn", 0), p.x + 8., p.y + 52., p.w - 32., "Name", &mut b.name, "");
            line(ui, hid("cal-bn", 1), p.x + 8., p.y + 90., p.w - 32., "Follow", &mut b.url, "Address of an .ics calendar, or empty");
            hues(ui, "cal-bc", p.x + 116., p.y + 142., &mut b.hue);
            let ok = !b.name.trim().is_empty() && (b.url.is_empty() || ["https://", "webcal://"].iter().any(|s| b.url.starts_with(s)));
            match answer(ui, p, "Save", ok) {
                None => self.book = Some(b),
                Some(true) => { if new { b.id = super::id(); self.b.books.push(b) } else if let Some(x) = self.b.books.iter_mut().find(|x| x.id == b.id) { *x = b } self.keep(); self.fetch() }
                _ => {}
            }
            return self.book.is_some()
        }
        let Some((mut e, mut t)) = self.edit.take() else { return false };
        let new = e.id == 0;
        let p = leaf(ui, k.q, 480., 408., if new { "New Event" } else { "Event" });
        let (x, w) = (p.x + 8., p.w - 32.);
        if new && ui.m.focus == 0 && e.title.is_empty() { ui.m.focus = hid("cal-x", 0); ui.m.caret = 0 }
        line(ui, hid("cal-x", 0), x, p.y + 52., w, "Title", &mut e.title, "New Event");
        line(ui, hid("cal-x", 1), x, p.y + 88., w, "Place", &mut e.place, "");
        ui.c.text(r(x, p.y + 124., 96., 28.), "All day", F(13., REG), th.text2, Al::Rt);
        if ui.toggle(hid("cal-all", 0), x + 146., p.y + 138., e.all) { e.all = !e.all }
        line(ui, hid("cal-x", 2), x, p.y + 158., w, "Starts", &mut t[0], "");
        line(ui, hid("cal-x", 3), x, p.y + 194., w, "Ends", &mut t[1], "");
        let a = moment(&t[0], today());
        let b = moment(&t[1], a.map_or(today(), |a| a.0.date()));
        ui.c.text(r(x, p.y + 230., 96., 28.), "Repeat", F(13., REG), th.text2, Al::Rt);
        if let Some(i) = ui.segmented(hid("cal-again", 0), r(x + 106., p.y + 231., w - 106., 26.), &["Never", "Day", "Week", "Month", "Year"], e.again as usize, false) { e.again = i as u8 }
        ui.c.text(r(x, p.y + 266., 96., 28.), "Alert", F(13., REG), th.text2, Al::Rt);
        const M: [i32; 5] = [-1, 0, 10, 60, 1440];
        if let Some(i) = ui.segmented(hid("cal-al", 0), r(x + 106., p.y + 267., w - 106., 26.), &["None", "On time", "10 min", "1 hour", "1 day"], M.iter().position(|m| *m == e.alert).unwrap_or(0), false) { e.alert = M[i] }
        let mine: Vec<Book> = self.b.books.iter().filter(|b| b.url.is_empty()).cloned().collect();
        ui.c.text(r(x, p.y + 302., 96., 28.), "Calendar", F(13., REG), th.text2, Al::Rt);
        let mut bx = x + 108.;
        for b in &mine {
            let bw = measure(&crate::tongue::own(&b.name), F(12.6, REG)) + 30.;
            if bx + bw > p.right() - 20. { break }
            let q = r(bx, p.y + 303., bw, 25.);
            let on = e.cal == b.id;
            if on { ui.c.rr(q, 7., rgb(b.hue).a(0.22)) }
            ui.c.circle(q.x + 12., q.cy(), 5., rgb(b.hue));
            ui.c.text(r(q.x + 22., q.y, bw, q.h), &crate::tongue::own(&b.name), F(12.6, if on { SEMI } else { REG }), th.text, Al::L);
            if ui.click(hid("cal-xb", b.id as usize), q).clicked { e.cal = b.id }
            bx += bw + 4.
        }
        if !new && ui.button(hid("cal-del", 0), r(p.x + 20., p.bottom() - 44., 76., 27.), "Delete", false) { self.b.events.retain(|x| x.id != e.id); self.keep(); return false }
        let ok = matches!((&a, &b), (Some(a), Some(b)) if b.0 >= a.0 || e.all && b.0.date() >= a.0.date());
        if !ok { ui.c.text(r(p.x + 108., p.bottom() - 41., 160., 20.), if a.is_none() || b.is_none() { "Check the times" } else { "It ends before it starts" }, F(12., REG), rgb(0xe0592a), Al::L); }
        match answer(ui, p, if new { "Add" } else { "Save" }, ok) {
            None => self.edit = Some((e, t)),
            Some(true) => {
                let (a, b) = (a.unwrap().0, b.unwrap().0);
                let day = |d: NaiveDateTime| wall(d.date().and_hms_opt(0, 0, 0).unwrap());
                (e.a, e.b) = if e.all { (day(a), day(b) + 86400) } else { (wall(a), wall(b)) };
                if e.title.trim().is_empty() { e.title = "New Event".into() }
                self.day = a.date();
                if new { e.id = super::id(); self.b.events.push(e) } else if let Some(x) = self.b.events.iter_mut().find(|x| x.id == e.id) { *x = e }
                self.keep()
            }
            _ => {}
        }
        self.edit.is_some()
    }
}
impl Cal {
    fn hits(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let w = self.find.trim().to_lowercase();
        let (from, to) = (now() - 400 * 86400, now() + 800 * 86400);
        let mut l: Vec<(Event, i64)> = { let far = self.far.lock().unwrap(); self.b.events.iter().chain(far.1.iter()).filter(|e| e.title.to_lowercase().contains(&w) || e.place.to_lowercase().contains(&w)).flat_map(|e| e.between(from, to).into_iter().take(12).map(|t| (e.clone(), t.0)).collect::<Vec<_>>()).collect() };
        l.sort_by_key(|e| (e.1 < now(), if e.1 < now() { -e.1 } else { e.1 }));
        l.truncate(100);
        if l.is_empty() { return empty(ui, v, "No Events Found", "") }
        let id = hid("cal-hits", 0);
        let off = ui.scroll_begin(id, v, l.len() as f32 * 44.);
        for (i, (e, t)) in l.iter().enumerate() {
            let q = r(v.x + 8., v.y + i as f32 * 44. - off, v.w - 16., 42.);
            if q.bottom() < v.y || q.y > v.bottom() { continue }
            let c = rgb(self.b.books.iter().find(|b| b.id == e.cal).map_or(0x888888, |b| b.hue));
            let o = ui.click(hid("cal-hit", i), q);
            if o.hover { ui.c.rr(q, 8., th.text.a(0.045)) }
            ui.c.rr(r(q.x + 8., q.y + 8., 4., q.h - 16.), 2., c);
            ui.c.text(r(q.x + 22., q.y + 4., q.w - 40., 19.), &fit(&crate::tongue::own(&e.title), F(13.4, SEMI), q.w - 40., false), F(13.4, SEMI), th.text, Al::L);
            ui.c.text(r(q.x + 22., q.y + 22., q.w - 40., 16.), &said(*t, !e.all, ui.cx.cfg.clock_24h), F(12., REG), th.text2, Al::L);
            if o.clicked { (self.day, self.view) = (when(*t).date(), 0); self.find.clear() }
        }
        ui.scroll_end(id, v, l.len() as f32 * 44.)
    }
}
/// What is due since the last look: a title, words below it, and the app that has it. Called now and then by the shell.
pub fn due() -> Vec<(String, String, &'static str)> {
    let t = now();
    let last: i64 = load::<Vec<i64>>("told").first().copied().unwrap_or(t);
    if t - last < 20 && t >= last { return vec![] }
    // after a long pause only the last day counts
    let from = last.max(t - 86400).min(t);
    save("told", &vec![t]);
    let mut v = vec![];
    let d: Dates = load("calendar");
    for e in d.events.iter().filter(|e| e.alert >= 0 && d.books.iter().any(|b| b.id == e.cal && !b.hidden)) {
        let early = e.alert as i64 * 60;
        // a whole day has no hour of its own; nine in the morning suits most
        let shift = if e.all { 9 * 3600 } else { 0 } - early;
        for (a, _) in e.between(from - shift, t - shift + 1) { if a + shift > from && a + shift <= t { v.push((e.title.clone(), format!("{}{}", said(a, !e.all, false), if e.place.is_empty() { String::new() } else { format!("  ·  {}", e.place) }), "calendar")) } }
    }
    for x in load::<Tasks>("reminders").tasks.iter().filter(|x| x.done == 0 && x.at > 0) {
        let a = x.at + if x.timed { 0 } else { 9 * 3600 };
        if a > from && a <= t { v.push((x.title.clone(), if x.note.is_empty() { "Reminder".into() } else { x.note.clone() }, "reminders")) }
    }
    v.truncate(6);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(y: i32, m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, d).unwrap() }
    #[test]
    fn typed_times() {
        let b = d(2026, 12, 29); // a Tuesday
        let t = |s: &str| moment(s, b).map(|m| (m.0.format("%Y-%m-%d %H:%M").to_string(), m.1));
        for (s, w, h) in [("tomorrow 9am", "2026-12-30 09:00", true), ("fri 14:30", "2027-01-01 14:30", true), ("Tue", "2027-01-05 00:00", false), ("12/24", "2027-12-24 00:00", false), ("Dec 31, 2026 11:15 PM", "2026-12-31 23:15", true), ("12 am", "2026-12-29 00:00", true), ("2027-02-03", "2027-02-03 00:00", false), ("jan 2 7", "2027-01-02 07:00", true)] { assert_eq!(t(s), Some((w.into(), h)), "{s}") }
        for s in ["", "soon", "25:00", "13pm", "2/31"] { assert_eq!(t(s), None, "{s}") }
        assert_eq!(split("Water the plants tomorrow at 9am", b).0, "Water the plants");
        assert_eq!(split("Buy eggs 12", b), ("Buy eggs 12".into(), None));
    }
    #[test]
    fn repeats() {
        let e = |a: NaiveDate, again, until| Event { a: wall(a.and_hms_opt(9, 0, 0).unwrap()), b: wall(a.and_hms_opt(10, 0, 0).unwrap()), again, until, ..Default::default() };
        let on = |e: &Event, x: NaiveDate| { let z = wall(x.and_hms_opt(0, 0, 0).unwrap()); e.between(z, z + 86400).len() };
        let w = e(d(2020, 1, 1), 2, 0);
        assert_eq!((on(&w, d(2026, 12, 30)), on(&w, d(2026, 12, 29)), on(&w, d(2019, 12, 25))), (1, 0, 0));
        // the 31st falls on the last day of shorter months
        let m = e(d(2026, 1, 31), 3, 0);
        assert_eq!((on(&m, d(2026, 2, 28)), on(&m, d(2026, 3, 31)), on(&m, d(2026, 3, 30))), (1, 1, 0));
        let u = e(d(2026, 1, 1), 1, wall(d(2026, 1, 5).and_hms_opt(23, 0, 0).unwrap()));
        assert_eq!((on(&u, d(2026, 1, 5)), on(&u, d(2026, 1, 6))), (1, 0));
        let y = e(d(2024, 2, 29), 4, 0);
        assert_eq!(on(&y, d(2026, 2, 28)), 1);
    }
    #[test]
    fn ticking_off() {
        let at = wall(d(2026, 12, 20).and_hms_opt(8, 0, 0).unwrap());
        let mut t = Tasks { tasks: vec![Task { id: 1, list: 1, title: "x".into(), at, timed: true, again: 1, ..Default::default() }, Task { id: 2, ..Default::default() }], ..Default::default() };
        let n = wall(d(2026, 12, 29).and_hms_opt(12, 0, 0).unwrap());
        t.tick(1, n);
        assert_eq!((when(t.tasks[0].at).date(), t.tasks[0].done, t.tasks.len()), (d(2026, 12, 30), 0, 3));
        t.tick(2, n);
        t.tick(2, n);
        assert_eq!(t.tasks[1].done, 0);
    }
    #[test]
    fn calendars_from_elsewhere() {
        let t = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Europe/Berlin:20261224T180000\r\nDTEND;TZID=Europe/Berlin:20261224T200000\r\nSUMMARY:Dinner\\, at\r\n  home\r\nRRULE:FREQ=YEARLY;COUNT=3\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20270101\r\nSUMMARY:New Year\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let l = ics(t, 7);
        assert_eq!((l.len(), l[0].title.as_str(), l[0].again, l[1].all, l[1].b - l[1].a), (2, "Dinner, at home", 4, true, 86400));
        assert_eq!(l[0].between(wall(d(2020, 1, 1).and_hms_opt(0, 0, 0).unwrap()), wall(d(2040, 1, 1).and_hms_opt(0, 0, 0).unwrap())).len(), 3);
    }
}
