//! What was copied lately. It stays in memory, is never written to disk and never leaves the computer.
use crate::gfx::{shrink, Pixmap};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// How many are kept, besides the pinned ones, and how much memory all of them may take.
const MOST: usize = 50;
const ROOM: usize = 24 << 20;
const LONGEST: usize = 1 << 20;

#[derive(Clone)]
pub enum Kind {
    Text(String),
    /// The picture as a PNG file, its size, and a small one to look at
    Picture(Arc<Vec<u8>>, (u32, u32), Arc<Pixmap>),
    Files(Vec<String>),
}
#[derive(Clone)]
pub struct Clip {
    pub id: u32,
    pub kind: Kind,
    /// The app it was copied in
    pub app: String,
    pub at: i64,
    pub pin: bool,
}
impl Clip {
    fn size(&self) -> usize {
        match &self.kind {
            Kind::Text(s) => s.len(),
            Kind::Picture(b, _, t) => b.len() + t.data().len(),
            Kind::Files(f) => f.iter().map(|s| s.len()).sum(),
        }
    }
    fn same(&self, k: &Kind) -> bool {
        match (&self.kind, k) {
            (Kind::Text(a), Kind::Text(b)) => a == b,
            (Kind::Files(a), Kind::Files(b)) => a == b,
            (Kind::Picture(a, s, _), Kind::Picture(b, t, _)) => s == t && a == b,
            _ => false,
        }
    }
    /// What the list shows, in one line or two.
    pub fn label(&self) -> String {
        match &self.kind {
            Kind::Text(s) => s.split_whitespace().take(60).collect::<Vec<_>>().join(" "),
            Kind::Picture(_, (w, h), _) => format!("Picture, {w} × {h}"),
            Kind::Files(f) => {
                let n = f.first().map_or("", |p| p.rsplit(['\\', '/']).next().unwrap_or(p));
                if f.len() > 1 { format!("{n} and {} more", f.len() - 1) } else { n.to_string() }
            }
        }
    }
    fn matches(&self, q: &str) -> bool {
        q.is_empty() || self.app.to_lowercase().contains(q) || match &self.kind {
            Kind::Text(s) => s.to_lowercase().contains(q),
            Kind::Picture(..) => "picture image".contains(q),
            Kind::Files(f) => f.iter().any(|p| p.to_lowercase().contains(q)),
        }
    }
}
struct Store {
    list: Vec<Clip>,
    next: u32,
}
static S: Mutex<Store> = Mutex::new(Store { list: vec![], next: 1 });
/// Goes up with every change, so an open panel knows to look again.
pub static REV: AtomicU64 = AtomicU64::new(0);

pub fn picture(p: Pixmap) -> Option<Kind> {
    let size = (p.width(), p.height());
    let png = p.encode_png().ok()?;
    Some(Kind::Picture(Arc::new(png), size, Arc::new(shrink(p, 260))))
}
/// Puts something new on top. The same thing copied again only moves up.
pub fn add(kind: Kind, app: &str, at: i64) {
    match &kind {
        Kind::Text(s) if s.trim().is_empty() || s.len() > LONGEST => return,
        Kind::Files(f) if f.is_empty() => return,
        _ => {}
    }
    let mut g = S.lock().unwrap();
    let s = &mut *g;
    if let Some(i) = s.list.iter().position(|c| c.same(&kind)) {
        let mut c = s.list.remove(i);
        c.at = at;
        s.list.insert(0, c)
    } else {
        let c = Clip { id: s.next, kind, app: app.into(), at, pin: false };
        if c.size() > ROOM {
            return;
        }
        s.next += 1;
        s.list.insert(0, c)
    }
    trim(&mut s.list);
    REV.fetch_add(1, Relaxed);
}
/// Lets go of the oldest ones that nobody has pinned.
fn trim(l: &mut Vec<Clip>) {
    loop {
        let size: usize = l.iter().map(|c| c.size()).sum();
        if l.iter().filter(|c| !c.pin).count() <= MOST && size <= ROOM {
            return;
        }
        match l.iter().rposition(|c| !c.pin) {
            Some(i) if l.len() > 1 => drop(l.remove(i)),
            _ => return,
        }
    }
}
/// Pinned ones first, then the newest.
pub fn find(q: &str) -> Vec<Clip> {
    let q = q.trim().to_lowercase();
    let mut v: Vec<Clip> = S.lock().unwrap().list.iter().filter(|c| c.matches(&q)).cloned().collect();
    v.sort_by_key(|c| !c.pin);
    v
}
pub fn get(id: u32) -> Option<Clip> {
    S.lock().unwrap().list.iter().find(|c| c.id == id).cloned()
}
/// "pin", "drop", or "clear" for everything that isn't pinned. "forget" takes the pinned ones too.
pub fn change(id: u32, what: &str) {
    let l = &mut S.lock().unwrap().list;
    match what {
        "pin" => l.iter_mut().filter(|c| c.id == id).for_each(|c| c.pin = !c.pin),
        "drop" => l.retain(|c| c.id != id),
        "clear" => l.retain(|c| c.pin),
        "forget" => l.clear(),
        _ => return,
    }
    REV.fetch_add(1, Relaxed);
}
/// How long ago something was, in few words.
pub fn ago(at: i64, now: i64) -> String {
    match (now - at).max(0) {
        0..=59 => "Now".into(),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s @ 3600..=86_399 => format!("{} h ago", s / 3600),
        s => format!("{} d ago", s / 86_400),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_are_kept_in_order_and_within_bounds() {
        change(0, "forget");
        let t = |s: &str| Kind::Text(s.into());
        add(t("  \n"), "a", 0);
        assert!(find("").is_empty());
        for i in 0..60 {
            add(t(&format!("note {i}")), "Notepad", i)
        }
        let l = find("");
        assert_eq!((l.len(), l[0].label(), l[49].label()), (50, "note 59".into(), "note 10".into()));
        // the same again moves up instead of being there twice
        add(t("note 30"), "Notepad", 99);
        assert_eq!((find("").len(), find("")[0].label()), (50, "note 30".into()));
        // pinned ones stay on top and are not pushed out
        let id = find("note 10")[0].id;
        change(id, "pin");
        for i in 0..80 {
            add(t(&format!("more {i}")), "Mail", i)
        }
        assert_eq!((find("").len(), find("")[0].id), (51, id));
        change(0, "clear");
        assert_eq!(find("").len(), 1);
        // large pictures push out old things, but the newest always stays
        let mut p = Pixmap::new(1400, 1400).unwrap();
        let mut n = 7u32;
        p.data_mut().iter_mut().for_each(|b| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); *b = (n >> 24) as u8 | 1 });
        p.data_mut().chunks_exact_mut(4).for_each(|c| c[3] = 255);
        for i in 0..5 {
            p.data_mut()[0] = i;
            add(picture(p.clone()).unwrap(), "Paint", i as i64)
        }
        let size: usize = find("").iter().map(|c| c.size()).sum();
        assert!(size <= ROOM && find("picture").len() >= 1, "{size}");
        add(Kind::Files(vec!["C:\\a\\one.txt".into(), "C:\\a\\two.txt".into()]), "Explorer", 5);
        assert_eq!(find("two")[0].label(), "one.txt and 1 more");
        change(0, "forget");
        assert_eq!(ago(100, 4000), "1 h ago");
    }
}
