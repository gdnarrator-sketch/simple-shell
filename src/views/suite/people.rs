//! Contacts: names, numbers, addresses and birthdays, on this PC only. Reads and writes the .vcf files phones export.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: u64,
    pub first: String,
    pub last: String,
    pub firm: String,
    pub phones: Vec<String>,
    pub mails: Vec<String>,
    pub home: String,
    pub born: String,
    pub note: String,
    pub star: bool,
}
impl Person {
    pub fn name(&self) -> String {
        let n = format!("{} {}", self.first, self.last).trim().to_string();
        if !n.is_empty() { n } else if !self.firm.is_empty() { self.firm.clone() } else { self.mails.first().or(self.phones.first()).cloned().unwrap_or("No Name".into()) }
    }
    fn key(&self) -> String { if self.last.is_empty() { self.name() } else { format!("{} {}", self.last, self.first) }.to_lowercase() }
}
/// Reads a card file with any number of people in it.
pub fn cards(t: &str) -> Vec<Person> {
    let t = t.replace("\r\n", "\n").replace("=\n", "").replace("\n ", "").replace("\n\t", "");
    let mut out = vec![];
    let mut p = Person::default();
    let un = |s: &str| s.replace("\\n", "\n").replace("\\,", ",").replace("\\;", ";").trim().to_string();
    for l in t.lines() {
        let Some((k, v)) = l.split_once(':') else { continue };
        let up = k.to_uppercase();
        let name = up.split(';').next().unwrap_or("").rsplit('.').next().unwrap_or("").to_string();
        let v = if up.contains("QUOTED-PRINTABLE") { quoted(v) } else { v.to_string() };
        match name.as_str() {
            "BEGIN" => p = Person::default(),
            "N" => { let mut n = v.split(';'); (p.last, p.first) = (un(n.next().unwrap_or("")), un(n.next().unwrap_or(""))) }
            "FN" if p.first.is_empty() && p.last.is_empty() => { let n = un(&v); let (a, b) = n.rsplit_once(' ').unwrap_or((&n, "")); (p.first, p.last) = (a.into(), b.into()) }
            "ORG" => p.firm = un(v.split(';').next().unwrap_or("")),
            "TEL" => p.phones.push(un(v.trim_start_matches("tel:"))),
            "EMAIL" => p.mails.push(un(&v)),
            "ADR" => p.home = v.split(';').map(&un).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
            "BDAY" => { let d: String = v.chars().filter(char::is_ascii_digit).collect(); p.born = if d.len() == 8 { format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]) } else { un(&v) } }
            "NOTE" => p.note = un(&v),
            "END" => { p.id = id(); if p.name() != "No Name" { out.push(std::mem::take(&mut p)) } }
            _ => {}
        }
    }
    out
}
fn quoted(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i] == b'=' && i + 2 < b.len() + 0 { if let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; continue } }
        o.push(b[i]);
        i += 1
    }
    String::from_utf8_lossy(&o).into_owned()
}
pub fn card(l: &[Person]) -> String {
    let e = |s: &str| s.replace('\\', "\\\\").replace('\n', "\\n").replace(',', "\\,").replace(';', "\\;");
    l.iter().map(|p| {
        let mut s = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nN:{};{};;;\r\nFN:{}\r\n", e(&p.last), e(&p.first), e(&p.name()));
        if !p.firm.is_empty() { s += &format!("ORG:{}\r\n", e(&p.firm)) }
        for t in &p.phones { s += &format!("TEL:{}\r\n", e(t)) }
        for t in &p.mails { s += &format!("EMAIL:{}\r\n", e(t)) }
        if !p.home.is_empty() { s += &format!("ADR:;;{};;;;\r\n", e(&p.home)) }
        if !p.born.is_empty() { s += &format!("BDAY:{}\r\n", e(&p.born)) }
        if !p.note.is_empty() { s += &format!("NOTE:{}\r\n", e(&p.note)) }
        s + "END:VCARD\r\n"
    }).collect()
}
pub struct People {
    b: Vec<Person>,
    pick: u64,
    find: String,
    edit: Option<(Person, [String; 9])>,
    note: String,
}
impl People {
    pub fn new(_: &str) -> People {
        let mut b: Vec<Person> = load("contacts");
        b.sort_by_key(Person::key);
        People { pick: b.first().map_or(0, |p| p.id), b, find: String::new(), edit: None, note: String::new() }
    }
    fn keep(&mut self) { self.b.sort_by_key(Person::key); save("contacts", &self.b); }
    fn open(&mut self, p: Person) {
        let s = [p.first.clone(), p.last.clone(), p.firm.clone(), p.phones.join(", "), p.mails.join(", "), p.home.clone(), p.born.clone(), p.note.clone(), String::new()];
        self.edit = Some((p, s))
    }
}
impl Tool for People {
    fn has_sheet(&self) -> bool { self.edit.is_some() }
    fn act(&mut self, _: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "show" => { self.find.clear(); self.edit = None; if let Ok(n) = v.parse() { self.pick = n } }
            "delete" => { self.b.retain(|p| p.id.to_string() != v); self.pick = self.b.first().map_or(0, |p| p.id); self.keep() }
            "file" => if let Ok(t) = std::fs::read(v) {
                let l = cards(&String::from_utf8_lossy(&t));
                self.note = if l.is_empty() { "There are no contacts in this file".into() } else { format!("{} added", l.len()) };
                self.b.extend(l);
                self.keep()
            },
            "export" => if let Some(p) = crate::plat::downloads().map(|d| crate::views::finder::unique(&d, "Contacts", "vcf")) { self.note = if std::fs::write(&p, card(&self.b)).is_ok() { "Saved in Downloads".into() } else { "It couldn't be saved".into() } },
            _ => {}
        }
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let th = ui.cx.th.clone();
        let sw = 250.;
        let p = window::sidebar(ui, r(k.q.x, k.q.y, sw, k.q.h), sw);
        let q = r(p.x + 11., k.q.y + 54., p.w - 22., 30.);
        ui.c.rr(q, if th.liquid { 15. } else { 7. }, th.text.a(0.06));
        ui.c.sym_w("search", q.x + 15., q.cy(), 13., th.text2, 2.4);
        ui.field(hid("pp-find", 0), r(q.x + 20., q.y, q.w - 28., q.h), &mut self.find, "Search", F(13., REG), true);
        let w = self.find.to_lowercase();
        let l: Vec<Person> = self.b.iter().filter(|p| w.is_empty() || p.name().to_lowercase().contains(&w) || p.firm.to_lowercase().contains(&w) || p.phones.iter().chain(&p.mails).any(|t| t.to_lowercase().contains(&w))).cloned().collect();
        let v = r(p.x, q.bottom() + 8., p.w, p.bottom() - q.bottom() - 48.);
        let id = hid("pp-list", 0);
        let mut rows: Vec<Result<&Person, char>> = vec![];
        let mut last = ' ';
        for x in &l { let c = x.key().chars().next().and_then(|c| c.to_uppercase().next()).filter(|c| c.is_alphabetic()).unwrap_or('#'); if c != last { rows.push(Err(c)); last = c } rows.push(Ok(x)) }
        let hs = |r: &Result<&Person, char>| if r.is_ok() { 32. } else { 24. };
        let tot = rows.iter().map(hs).sum::<f32>() + 8.;
        let off = ui.scroll_begin(id, v, tot);
        let mut y = v.y - off;
        for x in &rows {
            let b = r(p.x + 10., y, p.w - 20., hs(x) - 1.);
            y += hs(x);
            if b.bottom() < v.y || b.y > v.bottom() { continue }
            match x {
                Err(c) => heading(ui, b.x + 8., b.y + 2., 60., &c.to_string()),
                Ok(x) => {
                    let o = row(ui, hid("pp", x.id as usize), b, "", th.accent, &x.name(), "", x.id == self.pick);
                    if x.star { ui.c.sym_w("*star", b.right() - 14., b.cy(), 11., rgb(0xf5b51b), 2.) }
                    if o.clicked { self.pick = x.id }
                    if o.right { here(ui, vec![Item::new("Delete…", Cmd::Show(Popup::Alert(format!("Delete {}?", x.name()), "The contact is taken off this PC.".into(), "Delete".into(), Box::new(todo("contacts", &format!("delete:{}", x.id))))))]) }
                }
            }
        }
        ui.scroll_end(id, v, tot);
        ui.c.text(r(p.x + 18., p.bottom() - 34., p.w - 30., 20.), &if self.note.is_empty() { format!("{} contacts", self.b.len()) } else { self.note.clone() }, F(11.6, REG), th.text2, Al::L);
        // ---- one of them
        let e = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let mut x = k.q.right() - 8. - if k.right > 0. { k.right + 4. } else { 0. };
        let cur = self.b.iter().find(|p| p.id == self.pick).cloned();
        let y0 = x;
        match group(ui, &mut x, k.cy, "pp-t", &[("plus", true), ("pencil", cur.is_some()), ("ellipsis", true)]) {
            Some(0) => { self.open(Person::default()) }
            Some(1) => self.open(cur.clone().unwrap()),
            Some(2) => drop_down(ui, r(y0 - 40., k.cy - 18., 36., 36.), vec![Item::new("Import a .vcf File…", Cmd::App("suite-pick".into(), "contacts\nContact files\n*.vcf".into())), Item::new("Export All to Downloads", todo("contacts", "export")).dis(self.b.is_empty())]),
            _ => {}
        }
        let Some(c) = cur else { return empty(ui, e, "No Contacts", "Add one with the plus above, or import the .vcf file your phone exports.") };
        let mut y = e.y + 74.;
        let f = R::center(e.cx(), y + 42., 84., 84.);
        crate::views::sender::face(ui, &c.id.to_string(), &c.name(), f);
        y += 94.;
        ui.c.text(r(e.x, y, e.w, 28.), &crate::tongue::own(&c.name()), F(21., BOLD), th.text, Al::C);
        if !c.firm.is_empty() && c.firm != c.name() { ui.c.text(r(e.x, y + 27., e.w, 20.), &crate::tongue::own(&c.firm), F(13.4, REG), th.text2, Al::C); }
        y += 58.;
        let acts: Vec<(&str, &str, Option<Cmd>)> = vec![("mail", "Mail", c.mails.first().map(|m| Cmd::App("mail".into(), format!("to:{m}")))), ("phone", "Call", c.phones.first().map(|p| Cmd::Uri(format!("tel:{}", p.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect::<String>())))), ("map-pin", "Map", (!c.home.is_empty()).then(|| Cmd::App("maps".into(), c.home.clone())))];
        for (i, (s, t, a)) in acts.into_iter().enumerate() {
            let b = R::center(e.cx() + (i as f32 - 1.) * 78., y + 22., 68., 48.);
            let o = ui.click(hid("pp-a", i), b);
            let on = a.is_some();
            ui.c.rr(b, 11., th.text.a(if o.hover && on { 0.10 } else { 0.055 }));
            let ink = if on { th.accent } else { th.text3 };
            ui.c.sym_w(if s == "phone" { "message-circle" } else { s }, b.cx(), b.y + 17., 17., ink, 2.);
            ui.c.text(r(b.x, b.y + 28., b.w, 15.), t, F(11., MED), ink, Al::C);
            if let (true, Some(a)) = (o.clicked, a) { ui.cx.send(a) }
        }
        y += 64.;
        let w = (e.w - 80.).min(430.);
        let bx = e.cx() - w / 2.;
        let mut l: Vec<(&str, String)> = c.phones.iter().map(|p| ("phone", p.clone())).chain(c.mails.iter().map(|m| ("email", m.clone()))).collect();
        for (k, v) in [("address", &c.home), ("birthday", &c.born), ("note", &c.note)] { if !v.is_empty() { l.push((k, if k == "birthday" { chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").map_or(v.clone(), |d| d.format("%B %-d, %Y").to_string()) } else { v.clone() })) } }
        for (i, (k, v)) in l.iter().enumerate() {
            let n = wrap(v, F(13.4, REG), w - 24., 4).len() as f32;
            let b = r(bx, y, w, 32. + n * 18.);
            y += b.h + 6.;
            if b.bottom() > e.bottom() - 8. { break }
            let o = ui.click(hid("pp-l", i), b);
            ui.c.rr(b, 10., th.text.a(if o.hover { 0.07 } else { 0.04 }));
            ui.c.text(r(b.x + 12., b.y + 6., w, 15.), k, F(11., REG), th.text2, Al::L);
            ui.c.para(r(b.x + 12., b.y + 22., w - 24., 18.), v, F(13.4, REG), th.text, 18., 4, Al::L);
            if o.hover { ui.c.sym_w("copy", b.right() - 16., b.y + 16., 13., th.text2, 2.) }
            if o.clicked { ui.cx.send(Cmd::CopyText(v.clone())); self.note = "Copied".into() }
        }
    }
    fn sheet(&mut self, ui: &mut Ui, k: &Kit) -> bool {
        let Some((mut p, mut s)) = self.edit.take() else { return false };
        let new = p.id == 0;
        let l = leaf(ui, k.q, 460., 416., if new { "New Contact" } else { "Edit Contact" });
        if ui.m.focus == 0 { ui.m.focus = hid("pp-e", 0); ui.m.caret = s[0].chars().count() }
        for (i, (n, h)) in [("First name", ""), ("Last name", ""), ("Company", ""), ("Phone", "Several with commas"), ("Email", "Several with commas"), ("Address", ""), ("Birthday", "2001-05-17"), ("Note", "")].into_iter().enumerate() { line(ui, hid("pp-e", i), l.x + 8., l.y + 50. + i as f32 * 36., l.w - 32., n, &mut s[i], h); }
        let y = l.y + 50. + 8. * 36. + 12.;
        let th = ui.cx.th.clone();
        ui.c.text(r(l.x + 8., y - 12., 96., 24.), "Favorite", F(13., REG), th.text2, Al::Rt);
        if ui.toggle(hid("pp-star", 0), l.x + 154., y, p.star) { p.star = !p.star }
        let ok = s[..5].iter().any(|s| !s.trim().is_empty());
        match answer(ui, l, "Save", ok) {
            None => self.edit = Some((p, s)),
            Some(true) => {
                let many = |s: &str| s.split([',', '\n']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
                let t = |i: usize| s[i].trim().to_string();
                (p.first, p.last, p.firm, p.phones, p.mails, p.home, p.born, p.note) = (t(0), t(1), t(2), many(&s[3]), many(&s[4]), t(5), t(6), t(7));
                if new { p.id = id(); self.b.push(p.clone()) } else if let Some(o) = self.b.iter_mut().find(|o| o.id == p.id) { *o = p.clone() }
                self.pick = p.id;
                self.keep()
            }
            _ => {}
        }
        self.edit.is_some()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_files() {
        let l = cards("BEGIN:VCARD\r\nVERSION:2.1\r\nN;ENCODING=QUOTED-PRINTABLE:M=C3=BCller;Eva;;;\r\nTEL;CELL:+49 30 1\r\nitem1.EMAIL;type=INTERNET:eva@example.com\r\nBDAY:19900517\r\nEND:VCARD\r\nBEGIN:VCARD\nFN:Sam van Dyke\nEND:VCARD\nBEGIN:VCARD\nEND:VCARD\n");
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].name().as_str(), l[0].born.as_str(), l[0].mails[0].as_str(), l[1].last.as_str()), ("Eva Müller", "1990-05-17", "eva@example.com", "Dyke"));
        let mut p = l[0].clone();
        p.note = "a, b;\nc".into();
        let b = cards(&card(&[p.clone()]));
        assert_eq!((&b[0].note, &b[0].phones, b[0].name()), (&p.note, &p.phones, p.name()));
    }
}
