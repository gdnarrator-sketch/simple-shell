//! Finder: icon, list and column views over the real file system.
use super::window::{self, capsule, lights_at, sidebar};
use crate::gfx::*;
use crate::plat;
use crate::sys::*;
use crate::config::Fam;
use crate::theme::Sidebar;
use crate::labels;
use crate::ui::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
#[path = "files.rs"]
pub mod files;
#[path = "classic.rs"]
pub mod classic;
#[path = "shelf.rs"]
pub mod shelf;
#[path = "ask.rs"]
pub mod ask;

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub time: Option<SystemTime>,
    /// When it came here
    pub added: Option<SystemTime>,
    /// An app rather than a file: its key, and where it is
    pub app: Option<(String, String)>,
    /// How far inside a folder that was opened in place
    pub depth: u8,
}
type Loaded = Arc<Mutex<Option<Result<Vec<Entry>, String>>>>;
struct Column {
    path: String,
    list: Vec<Entry>,
    sel: Option<usize>,
}
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Date,
    Added,
    Size,
    Kind,
}
pub struct Finder {
    pub path: String,
    back: Vec<String>,
    fwd: Vec<String>,
    all: Vec<Entry>,
    list: Vec<Entry>,
    err: Option<String>,
    sel: BTreeSet<usize>,
    anchor: usize,
    sort: Sort,
    asc: bool,
    search: String,
    searching: bool,
    /// Item being renamed (by path, never by list position) and the edited name
    rename: Option<(String, String)>,
    /// What is typed under Go to Folder, and the row that is chosen
    to: Option<(String, usize)>,
    /// Set when this frame's Enter was used by the rename box
    ate: bool,
    look: Option<LookAt>,
    info: Option<Entry>,
    /// The search that is being made into a folder
    smart: Option<labels::Smart>,
    cols: Vec<Column>,
    load: Option<Loaded>,
    stamp: Option<SystemTime>,
    check: f32,
    after: Option<String>,
    flags: (bool, bool),
    drag: bool,
    sidebar_on: bool,
    type_buf: (String, f32),
    grid: usize,
    names: String,
    /// Open ribbon tab, Windows 10 only
    tab: usize,
    /// The glass looks: folders opened in place, how things are grouped, where each group begins, and which date is shown
    glass: bool,
    unfold: BTreeSet<String>,
    group: u8,
    heads: Vec<(usize, String)>,
    changed: bool,
    /// The list is what is seen, so folders can be open in it
    tree: bool,
    /// The list of apps that is shown
    shown: usize,
}
struct LookAt {
    path: String,
    text: Option<Vec<String>>,
}

pub fn kind(e: &Entry) -> String {
    if e.dir {
        if e.name.to_lowercase().ends_with(".app") { return "Mac Application".into() }
        return "Folder".into();
    }
    if e.app.is_some() { return "Application".into() }
    let x = e.name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    match x.as_str() {
        "" => "Document".into(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => format!("{} image", x.to_uppercase()),
        "exe" | "lnk" | "appref-ms" => "Application".into(),
        "txt" | "log" => "Plain Text Document".into(),
        "md" => "Markdown Document".into(),
        "pdf" => "PDF Document".into(),
        "zip" | "7z" | "rar" => format!("{} archive", x.to_uppercase()),
        "mp3" | "wav" | "flac" | "m4a" => format!("{} audio", x.to_uppercase()),
        "mp4" | "m4v" => "MPEG-4 movie".into(),
        "mov" => "QuickTime movie".into(),
        "mkv" | "avi" | "webm" => format!("{} movie", x.to_uppercase()),
        "sse" => "SimpleOS App".into(),
        "iso" | "dmg" | "img" => "Disk Image".into(), "pkg" | "mpkg" => "Installer".into(),
        "doc" | "docx" => "Word Document".into(),
        "xls" | "xlsx" => "Spreadsheet".into(),
        "ppt" | "pptx" => "Presentation".into(),
        "simpledesign" => "Simple Design Project".into(),
        "simplecut" => "Simple Cut Project".into(),
        "blend" => "Blender File".into(),
        "rbxl" | "rbxlx" => "Roblox Experience".into(),
        _ => format!("{} file", x.to_uppercase()),
    }
}
/// The tags of a file, one behind the other. They end at `x`, or begin there.
fn dots(ui: &mut Ui, x: f32, cy: f32, l: &[u8], back: Col, ends: bool) {
    let n = l.len().min(3);
    for (i, t) in l.iter().rev().take(3).enumerate() {
        let x = if ends { x - (n - 1 - i) as f32 * 4.5 } else { x + i as f32 * 4.5 };
        ui.c.circle(x, cy, 5.4, back);
        ui.c.circle(x, cy, 4.4, rgb(labels::TAGS[*t as usize % 7].1))
    }
}
/// Finder ordering: digits compare by value, case is ignored.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |i: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = 0u128;
                    while let Some(v) = i.peek().and_then(|c| c.to_digit(10)) {
                        n = n.saturating_mul(10).saturating_add(v as u128);
                        i.next();
                    }
                    n
                };
                let o = take(&mut x).cmp(&take(&mut y));
                if o.is_ne() {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o.is_ne() {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}
fn read(path: &str, hidden: bool) -> Result<Vec<Entry>, String> {
    if path == "trash:" {
        return Ok(plat::trash_items().into_iter().map(|(name, path)| Entry { dir: Path::new(&path).is_dir(), name, path, ..Default::default() }).collect());
    }
    let known = |p: &Path| { let m = p.metadata().ok(); m.map(|m| Entry { name: p.file_name().unwrap_or_default().to_string_lossy().into(), path: p.to_string_lossy().into(), dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, time: m.modified().ok(), added: shelf::made(p), ..Default::default() }) };
    if let Some(n) = path.strip_prefix("tag:") {
        let mut v: Vec<Entry> = labels::tagged(n.parse().unwrap_or(0)).iter().filter_map(|p| known(Path::new(p))).collect();
        v.sort_by(|a, b| natural(&a.name, &b.name));
        return Ok(v)
    }
    if let Some(n) = path.strip_prefix("smart:") {
        let Some(s) = labels::smart().into_iter().find(|s| s.id.to_string() == n) else { return Err("This smart folder isn't there any more.".into()) };
        return Ok(s.find().into_iter().map(|(p, name, dir, size, time)| Entry { name, added: shelf::made(&p), path: p.to_string_lossy().into(), dir, size: if dir { 0 } else { size }, time, ..Default::default() }).collect())
    }
    if path == "recents:" { return Ok(shelf::recents()) }
    if path == "shared:" { return Ok(plat::shared().iter().filter_map(|p| known(Path::new(p))).filter(|e| e.dir || !e.name.eq_ignore_ascii_case("desktop.ini")).collect()) }
    if path == "apps:" { return Ok(vec![]) }
    if path == "computer:" {
        return Ok(plat::drives().into_iter().map(|d| Entry { name: format!("{} ({})", d.name, d.root.trim_end_matches('\\')), path: d.root, dir: true, size: d.total, ..Default::default() }).collect());
    }
    let rd = std::fs::read_dir(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "You don't have permission to see the contents of this folder.".to_string(),
        std::io::ErrorKind::NotFound => "This folder can't be found.".to_string(),
        _ => e.to_string(),
    })?;
    let mut v = vec![];
    let mac = crate::images::inside(path);
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !hidden && (mac && name.starts_with('.') || plat::is_hidden(&e) || name.eq_ignore_ascii_case("desktop.ini")) {
            continue;
        }
        let md = e.metadata().ok();
        let dir = md.as_ref().map_or(false, |m| m.is_dir()) || e.path().is_dir();
        v.push(Entry { name, path: e.path().to_string_lossy().into(), dir, size: md.as_ref().map_or(0, |m| m.len()), added: md.as_ref().and_then(|m| m.created().ok()), time: md.and_then(|m| m.modified().ok()), ..Default::default() });
    }
    v.sort_by(|a, b| natural(&a.name, &b.name));
    Ok(v)
}
fn when(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return "--".into() };
    let d: chrono::DateTime<chrono::Local> = t.into();
    let n = chrono::Local::now().date_naive();
    let hm = d.format("%-I:%M %p");
    if d.date_naive() == n {
        format!("Today at {hm}")
    } else if d.date_naive() == n - chrono::Duration::days(1) {
        format!("Yesterday at {hm}")
    } else {
        format!("{} at {hm}", d.format("%b %-d, %Y"))
    }
}
pub(super) fn title_of(p: &str) -> String {
    match p {
        "computer:" => "Computer".into(),
        "trash:" => "Trash".into(),
        "recents:" => "Recents".into(),
        "shared:" => "Shared".into(),
        "apps:" => "Applications".into(),
        p if p.starts_with("tag:") => p[4..].parse::<usize>().ok().and_then(|n| labels::TAGS.get(n)).map_or("Tag", |t| t.0).into(),
        p if p.starts_with("smart:") => labels::smart().into_iter().find(|s| s.id.to_string() == p[6..]).map_or("Smart Folder".into(), |s| s.name),
        _ => Path::new(p).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| {
            plat::drives().into_iter().find(|d| d.root.trim_end_matches('\\') == p.trim_end_matches('\\')).map_or(p.to_string(), |d| d.name)
        }),
    }
}
/// A name that does not collide in `dir`: "x", "x 2", "x 3"…
pub fn unique(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mk = |n: usize| {
        let s = if n == 1 { stem.to_string() } else { format!("{stem} {n}") };
        dir.join(if ext.is_empty() { s } else { format!("{s}.{ext}") })
    };
    (1..).map(mk).find(|p| !p.exists()).unwrap()
}

/// Folders looked at lately, newest first: (name, path).
static BEEN: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(vec![]);
pub fn been() -> Vec<(String, String)> {
    BEEN.lock().unwrap().clone()
}
impl Finder {
    pub fn new(path: &str) -> Finder {
        let start = if path.is_empty() { plat::known("Home").unwrap_or("computer:".into()) } else { path.to_string() };
        let mut f = Finder { path: start.clone(), ..Finder::blank() };
        f.sorted();
        f.names = title_of(&start);
        f.begin_load(false);
        f
    }
    fn blank() -> Finder {
        Finder {
            path: String::new(),
            back: vec![],
            fwd: vec![],
            all: vec![],
            list: vec![],
            err: None,
            sel: BTreeSet::new(),
            anchor: 0,
            sort: Sort::Name,
            asc: true,
            search: String::new(),
            searching: false,
            rename: None,
            to: None,
            ate: false,
            look: None,
            info: None,
            smart: None,
            cols: vec![],
            load: None,
            stamp: None,
            check: 0.,
            after: None,
            flags: (false, false),
            drag: false,
            sidebar_on: true,
            type_buf: Default::default(),
            grid: 1,
            names: String::new(),
            tab: 1,
            glass: false,
            unfold: BTreeSet::new(),
            group: 0,
            heads: vec![],
            changed: false,
            tree: false,
            shown: 0,
        }
    }
    pub fn title(&self) -> &str {
        &self.names
    }
    fn begin_load(&mut self, hidden: bool) {
        self.shown = 0;
        let slot: Loaded = Default::default();
        let (s, p) = (slot.clone(), self.path.clone());
        std::thread::spawn(move || {
            let r = read(&p, hidden);
            *s.lock().unwrap() = Some(r);
        });
        self.stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        self.flags.0 = hidden;
        self.load = Some(slot);
    }
    pub fn go(&mut self, p: &str, record: bool) {
        if p == self.path {
            return;
        }
        if record {
            self.back.push(std::mem::take(&mut self.path));
            self.fwd.clear();
        }
        self.path = p.into();
        self.names = title_of(p);
        self.unfold.clear();
        self.sorted();
        if self.real() {
            let mut b = BEEN.lock().unwrap();
            b.retain(|x| x.1 != p);
            b.insert(0, (self.names.clone(), p.into()));
            b.truncate(10)
        }
        self.sel.clear();
        self.search.clear();
        self.searching = false;
        self.rename = None;
        self.look = None;
        self.cols.clear();
        self.begin_load(self.flags.0);
    }
    /// Every folder comes back in the order it was left in. In Downloads the latest is on top.
    fn sorted(&mut self) { (self.sort, self.asc) = shelf::ORDER.lock().unwrap().get(&self.path).copied().unwrap_or(if shelf::downloads(&self.path) || self.path == "recents:" { (Sort::Added, true) } else { (Sort::Name, true) }) }
    fn order(&self, v: &mut [Entry]) {
        match self.sort {
            Sort::Name => {}
            Sort::Date => v.sort_by(|a, b| b.time.cmp(&a.time)),
            Sort::Added => v.sort_by(|a, b| b.added.cmp(&a.added)),
            Sort::Size => v.sort_by(|a, b| b.size.cmp(&a.size)),
            Sort::Kind => v.sort_by_key(kind),
        }
        if !self.asc { v.reverse() }
    }
    fn arrange(&mut self) {
        let keep: Vec<String> = self.sel.iter().filter_map(|i| self.list.get(*i)).map(|e| e.path.clone()).collect();
        let q = self.search.to_lowercase();
        let mut v: Vec<Entry> = self.all.iter().filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q)).cloned().collect();
        self.order(&mut v);
        self.list = v;
        self.dress(q.is_empty() && self.tree);
        if self.rename.as_ref().map_or(false, |(p, _)| !Path::new(p).exists()) {
            self.rename = None // the item went away underneath the edit
        }
        self.sel = self.list.iter().enumerate().filter(|(_, e)| keep.contains(&e.path)).map(|x| x.0).collect();
        if let Some(p) = &self.after {
            if let Some(i) = self.list.iter().position(|e| &e.path == p) {
                self.sel = [i].into();
                self.anchor = i;
                if self.flags.1 {
                    self.flags.1 = false;
                    self.rename = Some((self.list[i].path.clone(), self.list[i].name.clone()));
                }
                self.after = None;
            }
        }
    }
    /// Reloads when something else changed the folder. True if a redraw is needed.
    pub fn poll(&mut self) -> bool {
        if self.load.is_some() || !crate::pack::JOBS.lock().unwrap().is_empty() {
            return true;
        }
        let bin = self.path == "trash:";
        if self.found() || self.path == "apps:" { return false }
        if bin || std::fs::metadata(&self.path).and_then(|m| m.modified()).ok() != self.stamp {
            self.reload();
            return true;
        }
        false
    }
    fn reload(&mut self) {
        self.begin_load(self.flags.0)
    }
    fn picked(&self) -> Vec<Entry> {
        if let Some(c) = self.cols.iter().rev().find(|c| c.sel.is_some()) {
            return vec![c.list[c.sel.unwrap()].clone()];
        }
        self.sel.iter().filter_map(|i| self.list.get(*i)).cloned().collect()
    }
    fn open(&mut self, e: &Entry, cx: &mut Cx) {
        if self.path == "trash:" {
            return;
        }
        if let Some((k, p)) = &e.app {
            return cx.send(match k.as_str() { "settings" => Cmd::Settings("".into()), "sysmon" => Cmd::SysMon, "apps" => Cmd::Show(Popup::Launchpad), _ => Cmd::Launch(k.clone(), p.clone()) })
        }
        if if e.dir { crate::images::mac_app(&e.path) } else { crate::crossing::tool(&e.path) } { return cx.send(Cmd::MacApp(e.path.clone(), false)) }
        if e.dir && crate::macshelf::door(&e.path) { return self.go("apps:", true) }
        if e.dir {
            self.go(&e.path.clone(), true)
        } else if crate::images::ours(&e.path) {
            crate::images::attach(&e.path)
        } else {
            // disc images stay with the system, which can mount them
            if cx.cfg.archives_own && crate::pack::stem(&e.name).is_some() && !matches!(crate::shield::ending(&e.name).as_str(), "iso" | "cab") {
                return crate::pack::open(&e.path, None);
            }
            cx.send(Cmd::Open(e.path.clone()))
        }
    }
    /// That place is gone: whoever is in it goes home.
    pub fn left(&mut self, root: &str) {
        if Path::new(&self.path).starts_with(root) { self.known("Home") }
        self.back.retain(|p| !Path::new(p).starts_with(root));
        self.fwd.retain(|p| !Path::new(p).starts_with(root))
    }
    fn real(&self) -> bool {
        !matches!(self.path.as_str(), "trash:" | "computer:" | "apps:") && !self.found()
    }
    /// What is shown comes from all over, by a tag or a search.
    fn found(&self) -> bool { matches!(self.path.as_str(), "recents:" | "shared:") || self.path.starts_with("tag:") || self.path.starts_with("smart:") }
    pub fn act(&mut self, a: &str, cx: &mut Cx) {
        let p = self.picked();
        let paths: Vec<String> = p.iter().map(|e| e.path.clone()).collect();
        match a {
            "open" => p.iter().for_each(|e| self.open(e, cx)),
            "scan" => {
                cx.send(Cmd::Guard(Guard::Scan(p.iter().map(|e| e.path.clone()).collect())));
                cx.send(Cmd::Settings("Security".into()))
            }
            a if a.starts_with("into:") => self.go(&a[5..], true),
            "extract" => p.iter().filter(|e| crate::pack::stem(&e.name).is_some()).for_each(|e| crate::pack::open(&e.path, None)),
            "compress" if !paths.is_empty() && self.real() => crate::pack::make(paths),
            "toapps" => to_apps(paths, cx),
            "macway" => if let Some(e) = self.picked().first() { cx.send(Cmd::MacApp(e.path.clone(), true)) },
            "openwith" => {
                if let Some(e) = p.first() {
                    cx.send(Cmd::OpenWith(e.path.clone()))
                }
            }
            "newfolder" if self.real() => {
                let d = unique(Path::new(&self.path), if cx.th.fam == Fam::Mac { "untitled folder" } else { "New folder" }, "");
                match std::fs::create_dir(&d) {
                    Ok(_) => {
                        self.after = Some(d.to_string_lossy().into());
                        self.flags.1 = true;
                        self.reload()
                    }
                    Err(e) => self.err = Some(e.to_string()),
                }
            }
            "info" => self.info = p.into_iter().next(),
            "rename" if self.real() || self.found() => {
                if let Some(e) = p.first() {
                    self.rename = Some((e.path.clone(), e.name.clone()))
                }
            }
            "look" => {
                match p.first().filter(|e| !e.dir && self.look.is_none() && super::movie::plays(&e.path)) {
                    Some(e) => cx.send(Cmd::App("movie".into(), e.path.clone())),
                    None => self.look = if self.look.is_some() { None } else { p.first().map(Self::look_at) },
                }
            }
            "duplicate" if self.real() => {
                for e in &p {
                    let q = Path::new(&e.path);
                    let (stem, ext) = if e.dir { (e.name.clone(), String::new()) } else { (q.file_stem().unwrap_or_default().to_string_lossy().to_string(), q.extension().unwrap_or_default().to_string_lossy().to_string()) };
                    let t = unique(Path::new(&self.path), &format!("{stem} copy"), &ext);
                    let s = q.to_path_buf();
                    std::thread::spawn(move || copy_tree(&s, &t));
                }
            }
            s if s.starts_with("tag:") => { if s == "tag:" { labels::clear(&paths) } else { labels::flip(&paths, s[4..].parse().unwrap_or(0)) } if self.found() { self.reload() } }
            "smart" => self.smart = Some(labels::Smart { root: if self.real() { self.path.clone() } else { plat::known("Home").unwrap_or_default() }, words: self.search.clone(), name: if self.search.is_empty() { "Smart Folder".into() } else { self.search.clone() }, ..Default::default() }),
            s if s.starts_with("smart:") => if let Some(x) = labels::smart().into_iter().find(|x| x.id.to_string() == s[6..]) { self.smart = Some(x) },
            s if s.starts_with("unsmart:") => { labels::drop_smart(s[8..].parse().unwrap_or(0)); if self.path == s[2..] { self.known("Home") } }
            s if s.starts_with("sm:") => if let (Some(x), Some((k, v))) = (&mut self.smart, s[3..].split_once(':')) { match k { "kind" => x.kind = v.parse().unwrap_or(0), "days" => x.days = v.parse().unwrap_or(0), "mega" => x.mega = v.parse().unwrap_or(0), _ => x.root = v.into() } },
            "trash" if (self.real() || self.found()) && !paths.is_empty() => {
                self.sel.clear();
                self.look = None;
                plat::trash(paths)
            }
            "copy" | "cut" => plat::clip_files(&paths, a == "cut"),
            "copypath" => plat::set_clip_text(&paths.join("\r\n")),
            "paste" if self.real() => {
                if let Some((s, mv)) = plat::paste_files() {
                    if mv { carry(s, &self.path) } else { plat::transfer(s, self.path.clone(), false) }
                }
            }
            "refresh" => self.reload(),
            "goto" => self.to = Some((String::new(), 0)),
            "find" => self.searching = true,
            "all" => self.sel = (0..self.list.len()).collect(),
            a if a.starts_with("past:") => {
                // several steps at once
                let mut n = a[5..].split(':').filter_map(|n| n.parse::<usize>().ok());
                let (Some(on), Some(k)) = (n.next(), n.next()) else { return };
                for _ in 0..=k { self.act(if on == 1 { "fwd" } else { "back" }, cx) }
            }
            "back" => {
                if let Some(p) = self.back.pop() {
                    self.fwd.push(self.path.clone());
                    self.go(&p, false)
                }
            }
            "fwd" => {
                if let Some(p) = self.fwd.pop() {
                    self.back.push(self.path.clone());
                    self.go(&p, false)
                }
            }
            "up" => {
                if self.real() {
                    let up = Path::new(&self.path).parent().map(|p| p.to_string_lossy().to_string());
                    let me = self.path.clone();
                    self.go(&up.unwrap_or("computer:".into()), true);
                    self.after = Some(me)
                }
            }
            "term" => {
                if self.real() {
                    cx.send(Cmd::Launch("term:".into(), self.path.clone()))
                }
            }
            s if s.starts_with("go:") => self.go(&s[3..], true),
            s if s.starts_with("group:") => { self.group = s[6..].parse().unwrap_or(0); self.arrange() }
            s if s.starts_with("col:") => { self.changed = &s[4..] == "changed"; if matches!(self.sort, Sort::Date | Sort::Added) { self.sort = if self.changed { Sort::Date } else { Sort::Added } } self.arrange() }
            s if s.starts_with("view:") => {
                let n = s[5..].parse().unwrap_or(0);
                if self.glass { cx.cfg.finder_views.insert(self.path.clone(), n); while cx.cfg.finder_views.len() > 200 { cx.cfg.finder_views.pop_first(); } } else { cx.cfg.finder_view = n }
                cx.send(Cmd::ConfigChanged);
                self.cols.clear()
            }
            s if s.starts_with("convert:") && self.real() => crate::convert::start(paths, &s[8..]),
            s if s.starts_with("sort:") => {
                let n = match &s[5..] {
                    "date" => Sort::Date,
                    "added" => Sort::Added,
                    "size" => Sort::Size,
                    "kind" => Sort::Kind,
                    _ => Sort::Name,
                };
                self.asc = if n == self.sort { !self.asc } else { true };
                self.sort = n;
                shelf::ORDER.lock().unwrap().insert(self.path.clone(), (self.sort, self.asc));
                self.arrange()
            }
            _ => {}
        }
    }
    fn look_at(e: &Entry) -> LookAt {
        let ext = e.name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
        let txt = matches!(ext.as_str(), "txt" | "md" | "log" | "json" | "toml" | "rs" | "js" | "ts" | "py" | "c" | "cpp" | "h" | "cs" | "go" | "java" | "html" | "css" | "xml" | "yml" | "yaml" | "ini" | "cfg" | "bat" | "cmd" | "ps1" | "sh" | "csv");
        let text = (txt && !e.dir).then(|| {
            use std::io::Read;
            let mut b = vec![];
            if let Ok(f) = std::fs::File::open(&e.path) {
                let _ = f.take(64 << 10).read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).lines().take(1500).map(|l| l.replace('\t', "    ")).collect()
        });
        LookAt { path: e.path.clone(), text }
    }
    fn label(&self, e: &Entry, cx: &Cx) -> String {
        let hide = !cx.cfg.finder_extensions && !e.dir;
        let lnk = e.name.to_lowercase().ends_with(".lnk") || e.name.to_lowercase().ends_with(".url");
        match e.name.rsplit_once('.') {
            Some((s, _)) if (hide || lnk) && !s.is_empty() => crate::tongue::folder(s).into_owned(),
            _ => crate::tongue::folder(&e.name).into_owned(),
        }
    }
    fn commit_rename(&mut self) {
        if let Some((path, n)) = self.rename.take() {
            let from = Path::new(&path);
            let old = from.file_name().unwrap_or_default().to_string_lossy().to_string();
            let n = n.trim();
            if n.is_empty() || n == old {
                return;
            }
            if n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
                self.err = Some(format!("The name “{n}” can't be used. Try a name without \\ / : * ? \" < > |."));
                return;
            }
            let t = from.with_file_name(n);
            // Never replace an existing file; a change of letter case only is fine.
            if t.exists() && !old.eq_ignore_ascii_case(n) {
                self.err = Some(format!("The name “{n}” is already taken. Please choose a different name."));
                return;
            }
            match std::fs::rename(from, &t) {
                Ok(_) => {
                    labels::moved(&path, &t.to_string_lossy());
                    self.cols.clear();
                    self.after = Some(t.to_string_lossy().into());
                    self.reload()
                }
                Err(x) => self.err = Some(x.to_string()),
            }
        }
    }
    /// Chooses an item by name and gives its right-click menu; for pictures of the shell.
    pub fn film(&mut self, name: &str, cx: &Cx) -> Vec<Item> {
        self.sel = self.list.iter().position(|e| e.name == name).into_iter().collect();
        self.menu_for(true, cx)
    }
    fn menu_for(&self, on_item: bool, cx: &Cx) -> Vec<Item> {
        if self.path == "apps:" { return if on_item { self.app_menu(cx) } else { Finder { sel: BTreeSet::new(), cols: vec![], ..Finder::blank() }.app_menu(cx) } }
        let a = |l: &str, c: &str, i: &str| {
            let it = Item::new(l, Cmd::FinderAct(c.into()));
            if cx.th.every_icon() { it.i(i) } else { it }
        };
        if self.path == "trash:" {
            return vec![Item::new(if cx.th.app_name("trash") == "Recycle Bin" { "Empty Recycle Bin" } else { "Empty Trash…" }, Cmd::Show(Popup::Alert(format!("Are you sure you want to permanently erase the items in the {}?", cx.th.app_name("trash")), "You can't undo this action.".into(), "Empty".into(), Box::new(Cmd::EmptyTrash)))).dis(self.list.is_empty())];
        }
        let fam = cx.th.fam;
        // only what the chosen files can become
        let turn: Vec<Item> = {
            let p = self.picked();
            let n: Vec<&str> = p.iter().map(|e| e.name.as_str()).collect();
            if !self.real() || p.iter().any(|e| e.dir) { vec![] } else { crate::convert::targets(&n).into_iter().map(|(l, to)| Item::new(l, Cmd::FinderAct(format!("convert:{to}")))).collect() }
        };
        let into = |l: &str| { let it = Item::sub(l, turn.clone()); if cx.th.every_icon() { it.i("refresh-cw") } else { it } };
        if fam != Fam::Mac {
            let win = matches!(fam, Fam::Win10 | Fam::Win7);
            let one = self.picked().len() == 1;
            let packed = self.picked().iter().any(|e| !e.dir && crate::pack::stem(&e.name).is_some());
            if on_item {
                let own = if one { self.picked().first().filter(|e| !e.dir).and_then(|e| open_in(&e.path)) } else { None };
                return slot(own, vec![
                    a("Open", "open", ""),
                    a(if win { "Open with…" } else { "Open With…" }, "openwith", "").dis(!one),
                    a(if win { "Add to apps" } else { "Add to Applications" }, "toapps", ""),
                    a("Preview", "look", "").dis(!one),
                    Item::sep(),
                    a("Extract", "extract", ""),
                    a(if win { "Compress to ZIP" } else { "Compress" }, "compress", ""),
                    into(if win { "Convert file" } else { "Convert File" }),
                    self.tag_menu(false),
                    Item::sep(),
                    a("Cut", "cut", "").k("⌘X"),
                    a("Copy", "copy", "").k("⌘C"),
                    Item::sep(),
                    a(&if win { "Delete".to_string() } else { format!("Move to {}", cx.th.app_name("trash")) }, "trash", "").k("⌦"),
                    a(if win { "Rename" } else { "Rename…" }, "rename", "").k("F2").dis(!one),
                    Item::sep(),
                    a(if win { "Copy as path" } else { "Copy Location" }, "copypath", ""),
                    a(if win { "Check for threats" } else { "Check for Threats" }, "scan", ""),
                    a("Properties", "info", "").dis(!one),
                ]).into_iter().filter(|i| !i.label.starts_with("Add to ") || one && self.picked().first().is_some_and(|e| e.dir && crate::images::mac_app(&e.path) && !crate::macshelf::here(&e.path))).filter(|i| (packed || i.label != "Extract") && (!turn.is_empty() || !i.label.starts_with("Convert"))).collect();
            }
            let s = |l: &str, k: &str, c: Sort| Item::new(l, Cmd::FinderAct(format!("sort:{k}"))).on(self.sort == c);
            let z = |l: &str, f: fn(&mut crate::config::Config), on: bool| Item::set(l, f).on(on);
            let (v, i) = (cx.cfg.finder_view, cx.cfg.finder_icon_size);
            return vec![
                Item::sub("View", vec![
                    z(if win { "Large icons" } else { "Large Icons" }, |c| { c.finder_view = 0; c.finder_icon_size = 72. }, v == 0 && i > 60.),
                    z(if win { "Medium icons" } else { "Icons" }, |c| { c.finder_view = 0; c.finder_icon_size = 48. }, v == 0 && i <= 60.),
                    z("Details", |c| c.finder_view = 1, v == 1),
                ]),
                Item::sub("Sort by", vec![s("Name", "name", Sort::Name), s("Date modified", "date", Sort::Date), s("Type", "kind", Sort::Kind), s("Size", "size", Sort::Size)]),
                a("Refresh", "refresh", "").k("F5"),
                Item::sep(),
                a("Paste", "paste", "").k("⌘V"),
                Item::sep(),
                a(if win { "New folder" } else { "New Folder…" }, "newfolder", "").k("⇧⌘N"),
                a("Open in Terminal", "term", ""),
            ];
        }
        if on_item {
            let one = self.picked().len() == 1;
            let packed = self.picked().iter().any(|e| !e.dir && crate::pack::stem(&e.name).is_some());
            let own = if one { self.picked().first().filter(|e| !e.dir).and_then(|e| open_in(&e.path)) } else { None };
            let own = own.map(|i| if cx.th.every_icon() { i.i("app-window") } else { i });
            let mac = one && self.picked().first().is_some_and(|e| if e.dir { crate::images::mac_app(&e.path) } else { crate::crossing::tool(&e.path) });
            let mut l = vec![
                a("Open", "open", "external-link"),
                a("Open With…", "openwith", "app-window").dis(!one),
                Item::sep(),
                a(&format!("Move to {}", cx.th.app_name("trash")), "trash", "trash-2"),
                Item::sep(),
                a("Get Info", "info", "info").dis(!one),
                a("Rename", "rename", "pencil").dis(!one),
                a("Duplicate", "duplicate", "copy"),
                a("Extract", "extract", "package-open"),
                a("Compress", "compress", "package"),
                into("Convert File"),
                a("Quick Look", "look", "eye"),
                Item::sep(),
                self.tag_menu(cx.th.every_icon()),
                Item::sep(),
                a("Cut", "cut", "scissors"),
                a("Copy", "copy", "copy"),
                a("Copy as Pathname", "copypath", "clipboard"),
                a("Check for Threats", "scan", "shield"),
            ];
            if mac && one && self.picked().first().is_some_and(|e| e.dir && !crate::macshelf::here(&e.path)) { l.insert(1, a("Add to Applications", "toapps", "plus")) }
            if mac { l.insert(1, a("Mac App Options…", "macway", "sliders-horizontal")) }
            slot(own, l).into_iter().filter(|i| !(crate::plat::mac() && i.label == "Check for Threats") && (packed || i.label != "Extract") && (!turn.is_empty() || !i.label.starts_with("Convert"))).collect()
        } else {
            let s = |l: &str, k: &str, c: Sort| Item::new(l, Cmd::FinderAct(format!("sort:{k}"))).on(self.sort == c);
            vec![
                a("New Folder", "newfolder", "folder-plus"),
                Item::sep(),
                a("Paste", "paste", "clipboard"),
                Item::sep(),
                Item::sub("Sort By", vec![s("Name", "name", Sort::Name), s("Kind", "kind", Sort::Kind), s("Date Modified", "date", Sort::Date), s("Size", "size", Sort::Size)]),
                Item::sub("View", vec![
                    Item::new("as Icons", Cmd::FinderAct("view:0".into())).on(self.view(&cx.cfg) == 0),
                    Item::new("as List", Cmd::FinderAct("view:1".into())).on(self.view(&cx.cfg) == 1),
                    Item::new("as Columns", Cmd::FinderAct("view:2".into())).on(self.view(&cx.cfg) == 2),
                    Item::new("as Gallery", Cmd::FinderAct("view:3".into())).on(self.view(&cx.cfg) == 3),
                ]),
                a("New Smart Folder…", "smart", "sparkles"),
                Item::sep(),
                a("Open in Terminal", "term", "terminal"),
            ]
        }
    }
    fn tag_menu(&self, pic: bool) -> Item {
        let l: Vec<Vec<u8>> = self.picked().iter().map(|e| labels::of(&e.path)).collect();
        let mut v: Vec<Item> = labels::TAGS.iter().enumerate().map(|(n, t)| Item::new(t.0, Cmd::FinderAct(format!("tag:{n}"))).i(&format!("#{:06x}", t.1)).on(!l.is_empty() && l.iter().all(|x| x.contains(&(n as u8))))).collect();
        if l.iter().any(|x| !x.is_empty()) { v.push(Item::sep()); v.push(Item::new("Remove All", Cmd::FinderAct("tag:".into()))) }
        let it = Item::sub("Tags", v);
        if pic { it.i("tag") } else { it }
    }
    fn ctx(&self, ui: &mut Ui, on: bool) {
        let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1);
        let m = self.menu_for(on, ui.cx);
        ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (x, y, false))))
    }
    fn select(&mut self, i: usize, ui: &Ui) {
        if ui.i.ctrl {
            if !self.sel.remove(&i) {
                self.sel.insert(i);
            }
            self.anchor = i
        } else if ui.i.shift {
            let (a, b) = (self.anchor.min(i), self.anchor.max(i));
            self.sel = (a..=b).collect()
        } else {
            if !self.sel.contains(&i) {
                self.sel = [i].into()
            }
            self.anchor = i
        }
    }

    /// Returns 1 close, 2 minimise, 3 zoom.
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        // the card lies above the files, so what is pressed on it is its own
        if let Some((_, q, b)) = self.card(ui, w, h) { if ui.i.pressed && ui.i.inside && q.has(ui.i.mouse) && ui.m.active == 0 { ui.m.active = hid("offer", if b.has(ui.i.mouse) { 2 } else { 1 }) } }
        let out = self.draw_window(ui, w, h);
        self.offer(ui, w, h);
        self.packing(ui, w, h);
        out
    }
    /// On a disk image with an app: where the app belongs, with a button for those who don't like to drag.
    fn offer(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some((e, q, b)) = self.card(ui, w, h) else { return };
        let th = ui.cx.th.clone();
        let n = e.name[..e.name.len() - 4].to_string();
        let had = crate::macshelf::had(&e.path).is_some();
        let one = b.w > 0.;
        let rad = th.module_r.min(18.);
        ui.c.shadow(q, rad, 18., 5., Col::BLACK.a(0.28));
        ui.c.rr(q, rad, th.win_alt);
        ui.c.stroke(q, rad, 0.8, th.text.a(0.14));
        shelf::pic(ui, &e, r(q.x + 13., q.y + 12., 42., 42.), th.accent);
        let t = if !one { "Drag an app onto Applications to add it.".to_string() } else if had { format!("“{n}” is in Applications. You can eject this image.") } else { format!("Drag “{n}” onto Applications, or add it here.") };
        ui.c.para(r(q.x + 66., q.y + 17., q.w - 66. - b.w - 24., 16.), &t, F(12.5, MED), th.text, 16., 2, Al::L);
        if one && ui.button(hid("offer", 2), b, if had { "Open" } else { "Add" }, true) {
            if had { if let Some(p) = crate::macshelf::had(&e.path) { ui.cx.send(Cmd::MacApp(p.to_string_lossy().into(), false)) } } else { to_apps(vec![e.path.clone()], ui.cx) }
        }
        ui.click(hid("offer", 1), q);
    }
    /// The app that card is about, where the card is, and where its button is.
    fn card(&self, _ui: &Ui, w: f32, h: f32) -> Option<(Entry, R, R)> {
        if !crate::images::is(Path::new(&self.path)) || !crate::pack::JOBS.lock().unwrap().is_empty() || self.info.is_some() || self.look.is_some() || self.to.is_some() { return None }
        let mut l = self.all.iter().filter(|e| e.dir && e.name.to_lowercase().ends_with(".app"));
        let e = l.next()?.clone();
        let bw = if l.next().is_some() { 0. } else { 88. };
        let q = r(w - 64. - 16. - 372., h - 64. - 16. - 66., 372., 66.);
        Some((e, q, r(q.right() - bw - 13., q.cy() - 14., bw, 28.)))
    }
    /// What is being packed or unpacked, in a card at the bottom.
    fn packing(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let l = crate::pack::JOBS.lock().unwrap().clone();
        let th = ui.cx.th.clone();
        let mut y = h - 64. - 16.;
        for (i, j) in l.iter().enumerate() {
            if j.over() {
                // the window in front shows what came of it; the others only when none is in front
                if !ui.i.focused && j.seen.lock().unwrap().get_or_insert_with(std::time::Instant::now).elapsed().as_millis() < 900 { ui.m.animating = true; continue }
                crate::pack::JOBS.lock().unwrap().retain(|x| !std::sync::Arc::ptr_eq(x, j));
                match j.end.lock().unwrap().take() {
                    Some(Ok(p)) if crate::images::is(&p) => self.go(&p.to_string_lossy(), true),
                    Some(Ok(p)) if crate::macshelf::here(&p.to_string_lossy()) => { ui.cx.send(Cmd::App("apps-again".into(), String::new())); self.after = Some(p.to_string_lossy().into()); self.go("apps:", true) }
                    Some(Ok(p)) => {
                        self.after = Some(p.to_string_lossy().into());
                        self.reload()
                    }
                    Some(Err(e)) if e != "Stopped" => ui.cx.send(Cmd::Show(Popup::Alert(format!("{} didn't work", j.title), e, "OK".into(), Box::new(Cmd::Dismiss)))),
                    _ => {}
                }
                ui.m.animating = true;
                continue;
            }
            let q = r(w - 64. - 16. - 300., y - 58., 300., 58.);
            y -= 66.;
            let rad = th.module_r.min(14.);
            ui.c.shadow(q, rad, 18., 5., Col::BLACK.a(0.28));
            ui.c.rr(q, rad, th.win_alt);
            ui.c.stroke(q, rad, 0.8, th.text.a(0.14));
            ui.c.text(r(q.x + 14., q.y + 9., q.w - 60., 18.), &j.title, F(12.5, SEMI), th.text, Al::L);
            let b = r(q.x + 14., q.y + 36., q.w - 60., 6.);
            ui.c.rr(b, 3., th.text.a(0.13));
            // kinds that only the system can open don't say how far they are
            let k = j.part();
            if k > 0. {
                ui.c.rr(r(b.x, b.y, (b.w * k).max(6.), 6.), 3., th.accent)
            } else {
                let t = (std::time::SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0., |d| (d.as_millis() % 1400) as f32) / 1400. * (b.w + 60.) - 60.).max(0.);
                ui.c.rr(r(b.x + t, b.y, 60f32.min(b.w - t).max(0.), 6.), 3., th.accent)
            }
            let x = R::center(q.right() - 23., q.cy(), 24., 24.);
            let resp = ui.click(hid("packx", i), x);
            ui.c.circle(x.cx(), x.cy(), 10., th.text.a(if resp.hover { 0.2 } else { 0.1 }));
            ui.c.sym_w("x", x.cx(), x.cy(), 12., th.text, 2.6);
            if resp.clicked {
                j.stop.store(true, std::sync::atomic::Ordering::Relaxed)
            }
            ui.m.animating = true
        }
    }
    fn draw_window(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        // finish background loads and notice outside changes
        let mut done = None;
        if let Some(l) = &self.load {
            done = l.lock().unwrap().take();
            ui.m.animating = true;
        }
        if let Some(r) = done {
            self.load = None;
            match r {
                Ok(v) => {
                    self.all = v;
                    self.err = None
                }
                Err(e) => {
                    self.all.clear();
                    self.err = Some(e)
                }
            }
            self.arrange();
        }
        self.check += ui.dt;
        if self.check > 1.2 {
            self.check = 0.;
            self.poll();
        }
        if ui.cx.cfg.finder_hidden != self.flags.0 && self.load.is_none() {
            self.begin_load(ui.cx.cfg.finder_hidden)
        }
        if ui.cx.th.fam != Fam::Mac {
            return self.draw_other(ui, w, h);
        }
        let th = ui.cx.th.clone();
        let foc = ui.i.focused;
        self.glass = th.liquid;
        let tree = th.liquid && self.view(&ui.cx.cfg) == 1;
        if self.tree != tree { self.tree = tree; if self.load.is_none() { self.arrange() } }
        shelf::SEEN.store(self.view(&ui.cx.cfg), std::sync::atomic::Ordering::Relaxed);
        if self.path == "apps:" && self.shown != Arc::as_ptr(&ui.cx.sys.apps) as usize {
            self.load = None;
            self.shown = Arc::as_ptr(&ui.cx.sys.apps) as usize;
            self.all = shelf::apps(ui.cx);
            self.err = None;
            self.arrange()
        }
        let q = window::begin(ui, w, h, foc, th.win);
        let old = th.flat();
        let bar_h = if old { classic::BAR } else { 52. };
        let side = if self.sidebar_on { if old { classic::SIDE } else if th.liquid { shelf::SIDE + if th.sidebar == Sidebar::Floating { 14. } else { 0. } } else if th.sidebar == Sidebar::Classic { 184. } else { 212. } } else { 0. };
        let cx0 = q.x + side;
        let body = r(cx0, q.y + bar_h, q.right() - cx0, q.h - bar_h - if ui.cx.cfg.finder_pathbar { 26. } else { 0. });
        // toolbar background (classic themes tint it; the glass ones let content run under)
        let tb = if old { r(q.x, q.y, q.w, bar_h) } else { r(cx0, q.y, q.right() - cx0, bar_h) };
        if !old {
            ui.c.rect(tb, if th.liquid { th.win } else { th.toolbar })
        }
        self.content(ui, body);
        if self.sidebar_on {
            if th.liquid { self.side_glass(ui, q, side) } else { self.side(ui, if old { r(q.x, q.y + bar_h, q.w, q.h - bar_h) } else { q }, side) }
        }
        let mut out = if old { self.old_bar(ui, tb, side) } else if th.liquid { self.bar_glass(ui, q, tb) } else { self.toolbar(ui, q, tb, side) };
        if !th.liquid && !old {
            ui.c.rect(r(tb.x, tb.bottom() - 0.5, tb.w, 0.7), th.sep);
        }
        if ui.cx.cfg.finder_pathbar {
            self.pathbar(ui, r(cx0, q.bottom() - 26., q.right() - cx0, 26.))
        }
        if self.info.is_some() {
            self.info_sheet(ui, q)
        }
        if self.look.is_some() {
            self.look_sheet(ui, q)
        }
        if self.to.is_some() {
            self.goto_sheet(ui, q)
        }
        if self.smart.is_some() { self.smart_sheet(ui, q) }
        self.drag_ghost(ui);
        window::end(ui, q);
        self.keyboard(ui);
        if out == 0 && ui.i.pressed && ui.m.active == 0 && tb.has(ui.i.mouse) || (ui.i.pressed && ui.m.active == 0 && r(q.x, q.y, side, 40.).has(ui.i.mouse)) {
            if ui.i.dbl {
                out = 3
            } else {
                ui.cx.send(Cmd::DragWindow)
            }
        }
        out
    }
    fn content(&mut self, ui: &mut Ui, body: R) {
        let th = ui.cx.th.clone();
        if self.info.is_none() && self.look.is_none() {
            match self.view(&ui.cx.cfg) {
                1 if self.glass => self.list_glass(ui, body),
                1 => self.list_view(ui, body),
                2 if matches!(th.fam, Fam::Mac | Fam::Plasma) => self.column_view(ui, body),
                3 => self.gallery_view(ui, body),
                _ if self.glass => self.icons_glass(ui, body),
                _ => self.icon_view(ui, body),
            }
        } else {
            let keep = ui.m.active;
            if self.glass { if self.view(&ui.cx.cfg) == 1 { self.list_glass(ui, body) } else { self.icons_glass(ui, body) } } else { self.icon_view(ui, body) }
            ui.m.active = keep;
        }
        if let Some(e) = &self.err {
            let q = R::center(body.cx(), body.cy(), (body.w - 40.).min(420.), 90.);
            ui.c.sym("info", q.cx(), q.y, 30., th.text3);
            ui.c.para(r(q.x, q.y + 26., q.w, 18.), e, F(13., REG), th.text2, 18., 3, Al::C);
        } else if self.list.is_empty() && self.load.is_none() && self.view(&ui.cx.cfg) != 2 {
            let t = if !self.search.is_empty() { "No Results" } else if self.path == "trash:" { if matches!(th.fam, Fam::Win10 | Fam::Win7) { "This folder is empty." } else { "Trash is Empty" } } else if matches!(th.fam, Fam::Win10 | Fam::Win7) { "This folder is empty." } else { "Folder is Empty" };
            ui.c.text(body, t, F(15., MED), th.text3, Al::C);
        }
    }
    fn drag_ghost(&mut self, ui: &mut Ui) {
        let th = ui.cx.th.clone();
        // dragging files
        if self.drag {
            let n = self.sel.len();
            let m = ui.i.mouse;
            for (k, i) in self.sel.iter().take(4).enumerate().collect::<Vec<_>>().into_iter().rev() {
                if let Some(e) = self.list.get(*i).cloned() {
                    shelf::pic(ui, &e, r(m.0 + 6. + k as f32 * 6., m.1 + 4. + k as f32 * 6., 44., 44.), th.accent)
                }
            }
            if n > 1 {
                ui.c.circle(m.0 + 8., m.1 + 8., 10., rgb(0xff3b30));
                ui.c.text(R::center(m.0 + 8., m.1 + 8., 20., 20.), &n.to_string(), F(11., SEMI), Col::WHITE, Al::C);
            }
            if !ui.i.down {
                self.drag = false
            }
        }
    }
    fn known(&mut self, n: &str) {
        if let Some(p) = plat::known(n) {
            self.go(&p, true)
        }
    }
    /// "Go to Folder": a sheet with a field until Big Sur, a floating field with suggestions since.
    fn goto_sheet(&mut self, ui: &mut Ui, w: R) {
        let th = ui.cx.th.clone();
        let Some((mut t, mut at)) = self.to.take() else { return };
        let id = hid("goto", 0);
        let sheet = th.flat() || th.look == crate::config::Look::BigSur;
        // folders that go on the way it has been typed so far
        let typed = t.replace('/', std::path::MAIN_SEPARATOR_STR);
        let full = match typed.strip_prefix('~') { Some(r) => plat::known("Home").unwrap_or_default() + r, None => typed.clone() };
        let (dir, start) = full.rsplit_once(std::path::MAIN_SEPARATOR).map_or((String::new(), full.clone()), |(a, b)| (format!("{a}{}", std::path::MAIN_SEPARATOR), b.to_string()));
        let mut l: Vec<String> = if sheet || dir.is_empty() { vec![] } else { std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.to_lowercase().starts_with(&start.to_lowercase()) && !n.starts_with(['.', '$'])).collect() };
        l.sort();
        l.truncate(7);
        at = at.min(l.len().saturating_sub(1));
        for k in ui.i.keys.clone() {
            match k { Key::Down => at = (at + 1).min(l.len().saturating_sub(1)), Key::Up => at = at.saturating_sub(1), _ => {} }
        }
        let mut go = ui.key(Key::Enter);
        let mut shut = ui.key(Key::Esc);
        ui.m.focus = id;
        if sheet {
            let top = w.y + if th.flat() { classic::BAR } else { 52. };
            let q = r(w.cx() - 214., top, 428., 122.);
            ui.c.push(r(q.x - 60., q.y, q.w + 120., q.h + 80.), 1.);
            ui.c.shadow(q, 5., 30., 10., Col::BLACK.a(0.45));
            ui.c.rr(r(q.x, q.y - 10., q.w, q.h + 10.), if th.flat() { 5. } else { 10. }, th.pane);
            ui.c.stroke(r(q.x, q.y - 10., q.w, q.h + 10.), if th.flat() { 5. } else { 10. }, 0.6, Col::BLACK.a(0.3));
            ui.c.pop();
            ui.c.text(r(q.x + 20., q.y + 16., 300., 18.), "Go to the folder:", F(13., REG), th.text, Al::L);
            ui.field(id, r(q.x + 20., q.y + 40., q.w - 40., 22.), &mut t, "", F(13., REG), false);
            go |= ui.button(hid("gt", 1), r(q.right() - 20. - 72., q.y + 80., 72., 22.), "Go", true);
            shut |= ui.button(hid("gt", 0), r(q.right() - 20. - 72. - 88., q.y + 80., 78., 22.), "Cancel", false);
        } else {
            let q = r(w.cx() - 224., w.y + 96., 448., 44. + if l.is_empty() { 0. } else { 34. + l.len() as f32 * 24. });
            let k = if th.liquid { 22. } else { 11. };
            ui.c.shadow(q, k, 34., 12., Col::BLACK.a(0.4));
            ui.c.rr(q, k, th.win_alt.mix(th.win, 0.6).a(1.));
            ui.c.stroke(q, k, 0.6, th.text.a(0.16));
            ui.field(id, r(q.x + 10., q.y + 6., q.w - 50., 32.), &mut t, "~/Documents", F(16., REG), true);
            let x = R::center(q.right() - 21., q.y + 22., 18., 18.);
            ui.c.circle(x.cx(), x.cy(), 7.5, th.text.a(0.35));
            ui.c.sym_w("x", x.cx(), x.cy(), 9.5, th.win, 3.2);
            shut |= ui.click(hid("gt", 0), x).clicked;
            if !l.is_empty() {
                ui.c.rect(r(q.x, q.y + 44., q.w, 0.6), th.sep);
                ui.c.text(r(q.x + 14., q.y + 48., 200., 20.), "Go to:", F(11., SEMI), th.text2, Al::L);
            }
            let crumbs = dir.trim_end_matches(std::path::MAIN_SEPARATOR).replace(std::path::MAIN_SEPARATOR, " › ");
            for (i, n) in l.iter().enumerate() {
                let b = r(q.x + 8., q.y + 70. + i as f32 * 24., q.w - 16., 24.);
                let resp = ui.click(hid("gtr", i), b);
                if resp.down { at = i }
                if i == at { ui.c.rr(b, if th.liquid { 8. } else { 5. }, th.accent) }
                let ink = if i == at { Col::WHITE } else { th.text };
                let c = fit(&crumbs, F(13., REG), b.w * 0.55, true);
                let w = ui.c.text(r(b.x + 8., b.y, b.w * 0.6, b.h), &format!("{c} › "), F(13., REG), ink.a(0.75), Al::L);
                ui.c.text(r(b.x + 8. + w, b.y, b.w - w - 14., b.h), n, F(13., BOLD), ink, Al::L);
                go |= resp.clicked
            }
        }
        if go {
            // what was chosen from the list, else what was typed
            let to = match l.get(at) { Some(n) if !Path::new(&full).is_dir() || !start.is_empty() => format!("{dir}{n}"), _ => full.clone() };
            if Path::new(&to).is_dir() {
                ui.m.focus = 0;
                self.ate = true;
                let long = to.trim_end_matches(std::path::MAIN_SEPARATOR);
                return self.go(if long.is_empty() || long.ends_with(':') { &to } else { long }, true);
            }
        }
        if shut || ui.i.pressed && ui.m.focus == 0 {
            ui.m.focus = 0;
            self.ate = true;
            return;
        }
        ui.m.animating = true;
        self.to = Some((t, at))
    }
    fn keyboard(&mut self, ui: &mut Ui) {
        if std::mem::take(&mut self.ate) {
            return;
        }
        if ui.m.focus != 0 || self.rename.is_some() || self.to.is_some() || self.smart.is_some() {
            return;
        }
        let n = self.list.len();
        for k in ui.i.keys.clone() {
            let per = if self.view(&ui.cx.cfg) == 0 { self.grid } else { 1 };
            let cur = self.sel.iter().next_back().copied();
            let mut to = None;
            match k {
                Key::Down if ui.i.alt => self.act("open", ui.cx),
                Key::Up if ui.i.alt => self.act("up", ui.cx),
                Key::Down => to = Some(cur.map_or(0, |c| (c + per).min(n.saturating_sub(1)))),
                Key::Up => to = Some(cur.map_or(0, |c| if c >= per { c - per } else { c })),
                Key::Right if self.view(&ui.cx.cfg) == 3 => to = Some(cur.map_or(0, |c| (c + 1).min(n.saturating_sub(1)))),
                Key::Left if self.view(&ui.cx.cfg) == 3 => to = Some(cur.map_or(0, |c| c.saturating_sub(1))),
                Key::Right if per > 1 => to = Some(cur.map_or(0, |c| (c + 1).min(n.saturating_sub(1)))),
                Key::Left if per > 1 => to = Some(cur.map_or(0, |c| c.saturating_sub(1))),
                Key::Enter => {
                    // only the Mac renames on Enter
                    if ui.i.ctrl || ui.cx.th.fam != Fam::Mac {
                        self.act("open", ui.cx)
                    } else {
                        self.act("rename", ui.cx)
                    }
                }
                Key::Del => self.act("trash", ui.cx),
                Key::Back if ui.i.ctrl => self.act("trash", ui.cx),
                Key::Back => self.act("back", ui.cx),
                Key::F(2) => self.act("rename", ui.cx),
                Key::F(5) => self.reload(),
                Key::Esc => {
                    self.look = None;
                    self.info = None;
                    self.err = None;
                }
                Key::Cmd(c) => match c {
                    'c' => self.act("copy", ui.cx),
                    'x' => self.act("cut", ui.cx),
                    'v' => self.act("paste", ui.cx),
                    'a' => self.act("all", ui.cx),
                    'd' => self.act("duplicate", ui.cx),
                    'i' => self.act("info", ui.cx),
                    'o' => self.act("open", ui.cx),
                    'n' if ui.i.shift => self.act("newfolder", ui.cx),
                    'g' if ui.i.shift => self.act("goto", ui.cx),
                    '[' => self.act("back", ui.cx),
                    ']' => self.act("fwd", ui.cx),
                    ',' => ui.cx.send(Cmd::Settings("Finder".into())),
                    'h' if ui.i.shift => self.known("Home"),
                    'l' if ui.i.alt => self.known("Downloads"),
                    'n' => ui.cx.send(Cmd::Finder("".into())),
                    'w' => ui.cx.send(Cmd::CloseWin(0)),
                    'f' => {
                        self.searching = true;
                        ui.m.focus = hid("fsearch", 0)
                    }
                    '1' => self.act("view:0", ui.cx),
                    '2' => self.act("view:1", ui.cx),
                    '3' => self.act("view:2", ui.cx),
                    '4' => self.act("view:3", ui.cx),
                    _ => {}
                },
                _ => {}
            }
            if let Some(t) = to.filter(|_| n > 0) {
                self.sel = [t].into();
                self.anchor = t;
                if let Some(l) = &mut self.look {
                    *l = Self::look_at(&self.list[t])
                }
                let list = self.view(&ui.cx.cfg) == 1;
                let (rh, row, id) = if list { (if self.glass { 20. } else { 24. }, t, hid("flist", 0)) } else { (self.cell_h(ui.cx), t / self.grid.max(1), hid("ficon", 0)) };
                if self.view(&ui.cx.cfg) != 3 { ui.scroll_to(id, row as f32 * rh, (row + 1) as f32 * rh + 24., 300.) }
            }
        }
        self.type_buf.1 -= ui.dt;
        if !ui.i.text.is_empty() && !ui.i.ctrl {
            if ui.i.text == " " && self.type_buf.1 <= 0. && ui.cx.th.fam == Fam::Mac {
                return self.act("look", ui.cx);
            }
            if self.type_buf.1 <= 0. {
                self.type_buf.0.clear()
            }
            self.type_buf.0 += &ui.i.text.to_lowercase();
            self.type_buf.1 = 0.9;
            if let Some(i) = self.list.iter().position(|e| e.name.to_lowercase().starts_with(&self.type_buf.0)) {
                self.sel = [i].into();
                self.anchor = i
            }
        }
        if ui.i.dbl {
            // handled by the views
        }
    }
    fn toolbar(&mut self, ui: &mut Ui, q: R, tb: R, side: f32) -> u8 {
        let th = ui.cx.th.clone();
        let (lx, ly) = lights_at(&th);
        let (lr, rr) = ui.button_room(true);
        let out = ui.buttons(q, q.y + if rr > 0. { 16f32.max(if th.fam == crate::config::Fam::Gnome { 26. } else { 16. }) } else { ly }, ui.i.focused, true);
        let _ = lx;
        let cy = tb.cy();
        let mut x = tb.x + 12.;
        if side == 0. {
            x = q.x + lr.max(12.);
        }
        let sbx = if side > 0. { q.x + side - 38. } else { x };
        if ui.tool(hid("side", 0), R::center(sbx + 14., if side > 0. { q.y + ly } else { cy }, 30., 26.), "panel-left", false, false).clicked {
            self.sidebar_on = !self.sidebar_on
        }
        if side == 0. {
            x += 40.
        }
        // back / forward
        let bh = if th.liquid { 34. } else { 28. };
        capsule(ui, r(x, cy - bh / 2., 72., bh));
        if ui.tool(hid("back", 0), r(x + 2., cy - bh / 2. + 2., 34., bh - 4.), "chevron-left", false, self.back.is_empty()).clicked {
            self.act("back", ui.cx)
        }
        if ui.tool(hid("fwd", 0), r(x + 36., cy - bh / 2. + 2., 34., bh - 4.), "chevron-right", false, self.fwd.is_empty()).clicked {
            self.act("fwd", ui.cx)
        }
        x += 84.;
        // right cluster
        let mut rx = tb.right() - 12. - rr;
        let sid = hid("fsearch", 0);
        if self.searching || !self.search.is_empty() {
            let sw = 190.;
            let f = r(rx - sw, cy - bh / 2., sw, bh);
            capsule(ui, f);
            if !th.liquid {
                ui.c.rr(f, 6., th.ctl)
            }
            ui.c.sym_w("search", f.x + 16., cy, 14., th.text2, 2.4);
            if ui.field(sid, r(f.x + 22., f.y, f.w - 28., f.h), &mut self.search, "Search", F(13., REG), true).0 {
                self.arrange()
            }
            if ui.m.focus == sid && ui.key(Key::Esc) || (ui.i.pressed && !f.has(ui.i.mouse) && self.search.is_empty()) {
                self.search.clear();
                self.searching = false;
                ui.m.focus = 0;
                self.arrange()
            }
            rx -= sw + 10.;
            if !self.search.is_empty() && self.real() && tb.w - rr > 620. {
                let w = 58.;
                let f = r(rx - w, cy - bh / 2., w, bh);
                capsule(ui, f);
                let o = ui.click(hid("fsave", 0), f);
                ui.c.text(f, "Save…", F(12.6, MED), th.text.a(if o.hover { 0.6 } else { 1. }), Al::C);
                if o.clicked { self.act("smart", ui.cx) }
                rx -= w + 10.
            }
        } else {
            let f = r(rx - 34., cy - bh / 2., 34., bh);
            capsule(ui, f);
            if ui.tool(hid("sbtn", 0), f, "search", false, false).clicked {
                self.searching = true;
                ui.m.focus = sid;
            }
            rx -= 44.;
        }
        if tb.w - rr > 560. {
            let f = r(rx - 74., cy - bh / 2., 74., bh);
            capsule(ui, f);
            let none = self.picked().is_empty();
            if ui.tool(hid("tshare", 0), r(f.x + 2., f.y + 2., 34., bh - 4.), "eye", self.look.is_some(), none).clicked {
                self.act("look", ui.cx)
            }
            let more = ui.tool(hid("tmore", 0), r(f.x + 38., f.y + 2., 34., bh - 4.), "ellipsis", false, false);
            if more.clicked {
                let (x, y) = ui.to_screen(f.x + 38., f.bottom() + 4.);
                let m = self.menu_for(!none, ui.cx);
                ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), m, (x, y, false))))
            }
            rx -= 84.;
        }
        let v = self.view(&ui.cx.cfg) as usize;
        let f = r(rx - 142., cy - bh / 2., 142., bh);
        let narrow = tb.w - rr < 504.;
        if th.liquid && !narrow {
            capsule(ui, f);
            let p = ui.anim(hid("vseg", 0), v as f32, 20.);
            ui.c.rr(r(f.x + 3. + p * 34., f.y + 3., 34., bh - 6.), (bh - 6.) / 2., th.sel_dim);
        }
        for (i, s) in ["layout-grid", "list", "columns-3", "gallery-thumbnails"].iter().enumerate().filter(|_| !narrow) {
            if ui.tool(hid("view", i), r(f.x + 3. + i as f32 * 34., f.y + 3., 34., bh - 6.), s, v == i && !th.liquid, false).clicked {
                self.act(&format!("view:{i}"), ui.cx)
            }
        }
        if !narrow {
            rx -= 152.
        }
        ui.c.text(r(x, tb.y, (rx - x).max(20.), tb.h), &crate::tongue::folder(&self.names), F(15., BOLD), th.text.a(if ui.i.focused { 1. } else { 0.6 }), Al::L);
        out
    }
    fn side(&mut self, ui: &mut Ui, q: R, w: f32) {
        let th = ui.cx.th.clone();
        let p = sidebar(ui, q, w);
        let old = th.flat();
        let v = if old { r(p.x, p.y + 2., p.w, p.h - 4.) } else { r(p.x, p.y + 46., p.w, p.h - 50.) };
        let mut rows: Vec<(String, &str, String)> = vec![("#Favorites".into(), "", String::new())];
        for (n, i) in [("Home", "house"), ("Desktop", "monitor"), ("Documents", "file-text"), ("Downloads", "download"), ("Pictures", "image"), ("Music", "music"), ("Videos", "film")] {
            if let Some(k) = plat::known(n) {
                rows.push((if n == "Home" { ui.cx.sys.host.user.clone() } else { n.into() }, i, k))
            }
        }
        let d = &ui.cx.cfg.drive;
        if d.on { rows.push(("Simple Drive".into(), "cloud", d.root.clone())) }
        rows.push(("#Locations".into(), "", String::new()));
        rows.push(("Computer".into(), "monitor", "computer:".into()));
        for d in ui.cx.sys.drives.clone() {
            rows.push((format!("{} ({})", d.name, d.root.trim_end_matches('\\')), "hard-drive", d.root))
        }
        rows.push((th.app_name("trash").into(), "trash-2", "trash:".into()));
        let smart = labels::smart();
        if !smart.is_empty() { rows.push(("#Smart Folders".into(), "", String::new())); for s in &smart { rows.push((s.name.clone(), "sparkles", format!("smart:{}", s.id))) } }
        rows.push(("#Tags".into(), "", String::new()));
        for (n, t) in labels::TAGS.iter().enumerate() { rows.push((t.0.into(), "tag", format!("tag:{n}"))) }
        let total = rows.iter().map(|x| if x.0.starts_with('#') { 28. } else { 28. }).sum::<f32>() + 10.;
        let id = hid("fside", 0);
        let off = ui.scroll_begin(id, v, total);
        let mut y = v.y - off;
        let size = if th.liquid { 13.5 } else { 13. };
        for (i, (n, s, t)) in rows.iter().enumerate() {
            if old {
                let b = r(v.x, y, v.w, th.side_row);
                y += th.side_row;
                if let Some(h) = n.strip_prefix('#') {
                    Self::old_head(ui, b, h);
                    continue;
                }
                let drop = self.drag && b.has(ui.i.mouse) && ui.i.inside && t != "computer:" && !t.starts_with("smart:");
                let hit = Self::old_row(ui, b, hid("fs", i), n, s, *t == self.path, drop);
                if drop && ui.i.released {
                    let p: Vec<String> = self.picked().into_iter().map(|e| e.path).collect();
                    if t == "trash:" { plat::trash(p) } else if t == "apps:" { to_apps(p, ui.cx) } else if let Some(n) = t.strip_prefix("tag:") { labels::flip(&p, n.parse().unwrap_or(0)) } else { carry(p, t) }
                } else if hit && !self.drag {
                    self.go(t, true)
                }
                continue;
            }
            let b = r(v.x + 9., y, v.w - 18., 28.);
            y += 28.;
            if let Some(h) = n.strip_prefix('#') {
                ui.c.text(r(b.x + 8., b.y + 5., b.w, 20.), h, F(11., SEMI), th.text3.a(1.3), Al::L);
                continue;
            }
            let on = *t == self.path;
            let resp = ui.click(hid("fs", i), b);
            let drop = self.drag && b.has(ui.i.mouse) && ui.i.inside && t != "computer:" && !t.starts_with("smart:");
            if on || drop {
                ui.c.rr(b, if th.liquid { 8. } else { th.item_r }, if drop { th.accent } else { th.sel_dim })
            }
            let ic = if drop { Col::WHITE } else if th.side_icons_accent { th.accent } else { th.text.a(0.8) };
            if let Some(c) = t.strip_prefix("tag:").and_then(|n| n.parse::<usize>().ok()).map(|n| labels::TAGS[n].1) { ui.c.circle(b.x + 16., b.cy(), 5.6, rgb(c)) } else { ui.c.sym_w(s, b.x + 16., b.cy(), 16.5, ic, 2.) }
            if resp.right && t.starts_with("smart:") { let (x, y) = ui.to_screen(ui.i.mouse.0, ui.i.mouse.1); ui.cx.send(Cmd::Show(Popup::Menu("finder".into(), vec![Item::new("Edit Smart Folder…", Cmd::FinderAct(t.clone())), Item::new("Delete Smart Folder", Cmd::FinderAct(format!("un{t}")))], (x, y, false)))) }
            ui.c.text(r(b.x + 32., b.y, b.w - 38., b.h), n, F(size, if on && th.liquid { MED } else { REG }), if drop { Col::WHITE } else { th.text }, Al::L);
            if drop && ui.i.released {
                let p: Vec<String> = self.picked().into_iter().map(|e| e.path).collect();
                if t == "trash:" { plat::trash(p) } else if t == "apps:" { to_apps(p, ui.cx) } else if let Some(n) = t.strip_prefix("tag:") { labels::flip(&p, n.parse().unwrap_or(0)) } else { carry(p, t) }
            } else if resp.clicked && !self.drag {
                self.go(t, true)
            }
        }
        ui.scroll_end(id, v, total);
    }
    fn pathbar(&mut self, ui: &mut Ui, q: R) {
        let th = ui.cx.th.clone();
        ui.c.rect(q, if th.liquid { th.win } else { th.toolbar });
        ui.c.rect(r(q.x, q.y, q.w, 0.6), th.sep);
        let mut parts: Vec<(String, String)> = vec![];
        if self.real() {
            let mut p: Option<&Path> = Some(Path::new(&self.path));
            while let Some(x) = p {
                parts.push((title_of(&x.to_string_lossy()), x.to_string_lossy().into()));
                p = x.parent().filter(|x| !x.as_os_str().is_empty());
            }
            parts.reverse()
        } else {
            parts.push((self.names.clone(), self.path.clone()))
        }
        let st = if self.sel.is_empty() { format!("{} items", self.list.len()) } else { format!("{} of {} selected", self.sel.len(), self.list.len()) };
        let sw = measure(&st, F(11., REG)) + 20.;
        let mut x = q.x + 12.;
        let skip = if parts.len() > 5 { parts.len() - 5 } else { 0 };
        for (i, (n, p)) in parts.into_iter().enumerate().skip(skip) {
            let w = measure(&n, F(11.5, REG)).min(150.);
            if x + w + 30. > q.right() - sw {
                break;
            }
            if i > skip {
                ui.c.sym_w("chevron-right", x + 2., q.cy(), 10., th.text3, 2.6);
                x += 12.
            }
            let b = r(x, q.y, w + 22., q.h);
            ui.cx.icons.file(ui.c, &p, &n, true, r(x, q.cy() - 8., 16., 16.), th.accent);
            let resp = ui.click(hid("pb", i), b);
            ui.c.text(r(x + 20., q.y, 150., q.h), &n, F(11.5, REG), if resp.hover { th.text } else { th.text2 }, Al::L);
            if resp.dbl || resp.clicked {
                self.go(&p, true)
            }
            x += w + 26.
        }
        ui.c.text(r(q.right() - sw - 4., q.y, sw - 6., q.h), &st, F(11., REG), th.text2, Al::Rt);
    }
    fn cell_h(&self, cx: &Cx) -> f32 {
        cx.cfg.finder_icon_size + if self.glass { 52. } else { 48. }
    }
    fn begin_drag(&mut self, ui: &Ui, i: usize, held_down: bool) {
        if held_down && self.sel.contains(&i) && !self.drag && self.real() {
            let d = (ui.i.mouse.0 - ui.m.press_at.0, ui.i.mouse.1 - ui.m.press_at.1);
            if d.0 * d.0 + d.1 * d.1 > 40. {
                self.drag = true
            }
        }
    }
    /// Common pointer behaviour for one item cell.
    fn item(&mut self, ui: &mut Ui, i: usize, b: R) -> bool {
        let e = self.list[i].clone();
        let id = hid(&e.path, 11);
        let resp = ui.click(id, b);
        let mine = ui.m.active == id && ui.i.down;
        if resp.down {
            if self.rename.is_some() {
                self.commit_rename()
            }
            ui.m.focus = 0;
            self.select(i, ui)
        }
        self.begin_drag(ui, i, mine);
        if resp.clicked && !ui.i.ctrl && !ui.i.shift && !self.drag {
            self.sel = [i].into()
        }
        if resp.dbl {
            self.open(&e, ui.cx)
        }
        if resp.right {
            if !self.sel.contains(&i) {
                self.sel = [i].into()
            }
            self.ctx(ui, true)
        }
        let drop = self.drag && e.dir && !self.sel.contains(&i) && b.has(ui.i.mouse);
        if drop && ui.i.released {
            let p = self.picked().into_iter().map(|e| e.path).collect();
            if crate::macshelf::door(&e.path) { to_apps(p, ui.cx) } else { carry(p, &e.path) }
        }
        drop
    }
    fn background(&mut self, ui: &mut Ui, v: R) {
        if ui.hot(v) && ui.i.pressed {
            self.sel.clear();
            self.commit_rename();
            ui.m.focus = 0
        }
        if ui.hot(v) && ui.i.right {
            let hit = ui.cx.cmds.iter().any(|c| matches!(c, Cmd::Show(_)));
            if !hit {
                self.sel.clear();
                self.ctx(ui, false)
            }
        }
    }
    fn rename_box(&mut self, ui: &mut Ui, q: R, al: Al) {
        let th = ui.cx.th.clone();
        let id = hid("rename", 0);
        let Some((_, s)) = &mut self.rename else { return };
        if ui.m.focus != id {
            ui.m.focus = id;
            ui.m.caret = s.chars().count();
            ui.m.sel_all = true
        }
        let w = (measure(s, F(12.5, REG)) + 24.).clamp(60., q.w.max(160.));
        let b = if al == Al::C { R::center(q.cx(), q.cy(), w, 20.) } else { r(q.x - 7., q.cy() - 10., w, 20.) };
        ui.c.rr(b, 4., th.win);
        ui.c.stroke(b.inset(-2.), 5., 2.5, th.accent.a(0.6));
        let (_, enter) = ui.field(id, b, s, "", F(12.5, REG), true);
        if ui.key(Key::Esc) {
            self.rename = None;
            ui.m.focus = 0;
            self.ate = true
        } else if enter || ui.m.focus != id {
            self.commit_rename();
            ui.m.focus = 0;
            self.ate = true
        }
    }
    fn icon_view(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let sz = ui.cx.cfg.finder_icon_size;
        let ch = self.cell_h(ui.cx);
        let cols = ((v.w - 24.) / (sz + 48.)).floor().max(1.);
        self.grid = cols as usize;
        let cw = (v.w - 24.) / cols;
        let total = (self.list.len() as f32 / cols).ceil() * ch + 24.;
        let id = hid("ficon", 0);
        let off = ui.scroll_begin(id, v, total);
        for i in 0..self.list.len() {
            let c = r(v.x + 12. + (i % self.grid) as f32 * cw, v.y + 10. - off + (i / self.grid) as f32 * ch, cw, ch);
            if c.bottom() < v.y || c.y > v.bottom() {
                continue;
            }
            let e = self.list[i].clone();
            let ic = R::center(c.cx(), c.y + 6. + sz / 2., sz, sz);
            let drop = self.item(ui, i, r(c.cx() - sz / 2. - 14., c.y, sz + 28., ch - 6.));
            let on = self.sel.contains(&i);
            let mac = th.fam == Fam::Mac;
            if !mac {
                // the other systems light up the whole cell
                let b = r(c.cx() - sz / 2. - 15., c.y - 1., sz + 30., ch - 5.);
                let hov = ui.hot(b) && !self.drag;
                match th.fam {
                    Fam::Win10 | Fam::Win7 => self.wash(ui, b, on || drop, hov),
                    Fam::Plasma if on || drop || hov => {
                        ui.c.rr(b, 4., th.accent.a(if on || drop { 0.32 } else { 0.14 }));
                        ui.c.stroke(b, 4., 1., th.accent.a(if on { 1. } else { 0.5 }))
                    }
                    Fam::Gnome if on || drop || hov => ui.c.rr(b, 12., if on || drop { th.accent.a(0.28) } else { th.text.a(0.06) }),
                    _ => {}
                }
            } else if on || drop {
                ui.c.rr(ic.inset(-4.), 6., if drop { th.accent.a(0.35) } else { th.sel_dim })
            }
            shelf::pic(ui, &e, ic, th.accent);
            if self.rename.as_ref().map_or(false, |x| x.0 == e.path) {
                self.rename_box(ui, r(c.x, ic.bottom() + 8., c.w, 18.), Al::C);
                continue;
            }
            let f = F(12., REG);
            let mut l = wrap(&self.label(&e, ui.cx), f, cw - 12., 3);
            if l.len() > 2 {
                l.truncate(2);
                l[1] = fit(&format!("{}…", l[1]), f, cw - 12., true);
            }
            let tags = labels::of(&e.path);
            for (k, t) in l.iter().enumerate() {
                let tw = measure(t, f);
                if k == 0 { dots(ui, c.cx() - tw / 2. - 11., ic.bottom() + 16., &tags, th.win, true) }
                let b = R::center(c.cx(), ic.bottom() + 16. + k as f32 * 16., tw + 10., 16.5);
                if on && mac {
                    ui.c.rr(b, 4., if ui.i.focused { th.accent } else { th.sel_dim })
                }
                ui.c.text(b.inset(-2.), t, f, if on && mac && ui.i.focused { Col::WHITE } else { th.text }, Al::C);
            }
        }
        self.background(ui, v);
        ui.scroll_end(id, v, total);
    }
    fn list_view(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let hh = 26.;
        let (dw, sw, kw) = (180., 86., 130.);
        let mut cols = vec![("Name", Sort::Name, "name", v.x + 34.)];
        let mut x = v.right() - 16.;
        let wide = v.w > 560.;
        if wide {
            x -= kw;
            cols.push((if th.fam == Fam::Mac { "Kind" } else { "Type" }, Sort::Kind, "kind", x))
        }
        x -= sw;
        let sx = x;
        cols.push(("Size", Sort::Size, "size", x));
        x -= dw;
        cols.push((if th.fam == Fam::Mac { "Date Modified" } else { "Date modified" }, Sort::Date, "date", x));
        let name_w = x - v.x - 44.;
        for (n, s, k, cx) in &cols {
            let on = self.sort == *s;
            let b = r(*cx - 4., v.y, 90., hh);
            ui.c.text(r(*cx, v.y, 120., hh), n, F(11., if on { SEMI } else { MED }), if on { th.text } else { th.text2 }, Al::L);
            if on {
                ui.c.sym_w(if self.asc { "chevron-up" } else { "chevron-down" }, *cx + measure(n, F(11., SEMI)) + 12., v.y + hh / 2., 11., th.text2, 2.8)
            }
            if ui.click(hid(k, 60), b).clicked {
                self.act(&format!("sort:{k}"), ui.cx)
            }
        }
        ui.c.rect(r(v.x, v.y + hh - 0.6, v.w, 0.6), th.sep);
        let v = r(v.x, v.y + hh, v.w, v.h - hh);
        let rh = 24.;
        let total = self.list.len() as f32 * rh + 10.;
        let id = hid("flist", 0);
        let off = ui.scroll_begin(id, v, total);
        // alternating stripes continue past the last item
        let first = (off / rh) as usize;
        for k in first..first + (v.h / rh) as usize + 2 {
            if k % 2 == 1 && matches!(th.fam, Fam::Mac | Fam::Plasma) {
                ui.c.rr(r(v.x + 8., v.y + 4. + k as f32 * rh - off, v.w - 16., rh), 5., th.text.a(0.035))
            }
        }
        for i in first..(first + (v.h / rh) as usize + 2).min(self.list.len()) {
            let e = self.list[i].clone();
            let b = r(v.x + 8., v.y + 4. + i as f32 * rh - off, v.w - 16., rh);
            let drop = self.item(ui, i, b);
            let on = self.sel.contains(&i);
            let mac = th.fam == Fam::Mac;
            if matches!(th.fam, Fam::Win10 | Fam::Win7) {
                let hov = ui.hot(b);
                self.wash(ui, b, on || drop, hov)
            } else if !mac && (on || drop || ui.hot(b)) {
                ui.c.rr(b, th.item_r, th.accent.a(if on || drop { 0.32 } else { 0.10 }))
            } else if on || drop {
                ui.c.rr(b, 5., if ui.i.focused { th.accent } else { th.sel_dim })
            }
            let hi = mac && (on || drop) && ui.i.focused;
            let (ink, dim) = if hi { (Col::WHITE, Col::WHITE.a(0.8)) } else { (th.text, th.text2) };
            shelf::pic(ui, &e, r(b.x + 6., b.cy() - 9., 18., 18.), th.accent);
            let f = F(13., REG);
            if self.rename.as_ref().map_or(false, |x| x.0 == e.path) {
                self.rename_box(ui, r(v.x + 40., b.y, name_w, rh), Al::L)
            } else {
                let t = fit(&self.label(&e, ui.cx), f, name_w, true);
                let tags = labels::of(&e.path);
                let w = ui.c.text(r(v.x + 40., b.y, name_w + 2., rh), &t, f, ink, Al::L);
                if v.x + 40. + w + 24. < x { dots(ui, v.x + 40. + w + 13., b.cy(), &tags, if hi { th.accent } else { th.win }, false) }
            }
            let f = F(12.5, REG);
            ui.c.text(r(x, b.y, dw - 8., rh), &when(e.time), f, dim, Al::L);
            ui.c.text(r(sx, b.y, sw - 14., rh), &if e.dir && self.path != "computer:" { if th.fam == Fam::Mac { "--".into() } else { String::new() } } else { plat::size_str(e.size) }, f, dim, Al::L);
            if wide {
                ui.c.text(r(sx + sw, b.y, kw, rh), &kind(&e), f, dim, Al::L);
            }
        }
        self.background(ui, v);
        ui.scroll_end(id, v, total);
    }
    fn column_view(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        if self.cols.first().map_or(true, |c| c.path != self.path || c.list.len() != self.list.len()) && self.load.is_none() {
            self.cols = vec![Column { path: self.path.clone(), list: self.list.clone(), sel: None }]
        }
        let cw = 214.;
        let last = self.cols.last().and_then(|c| c.sel.map(|s| c.list[s].clone())).filter(|e| !e.dir);
        let total = self.cols.len() as f32 * cw + if last.is_some() { cw + 40. } else { 0. };
        let sx = ui.anim(hid("colx", 0), (total - v.w).max(0.), 16.);
        ui.clip_push(v);
        let mut push: Option<(usize, usize)> = None;
        for ci in 0..self.cols.len() {
            let cr = r(v.x + ci as f32 * cw - sx, v.y, cw, v.h);
            let n = self.cols[ci].list.len();
            let tot = n as f32 * 24. + 12.;
            let id = hid(&self.cols[ci].path, 500 + ci);
            let off = ui.scroll_begin(id, cr, tot);
            for i in 0..n {
                let b = r(cr.x + 6., cr.y + 6. + i as f32 * 24. - off, cw - 13., 24.);
                if b.bottom() < cr.y || b.y > cr.bottom() {
                    continue;
                }
                let e = self.cols[ci].list[i].clone();
                let on = self.cols[ci].sel == Some(i);
                let lastc = ci + 1 >= self.cols.len() || !e.dir;
                if on {
                    ui.c.rr(b, 5., if lastc { th.accent } else { th.sel_dim })
                }
                let ink = if on && lastc { Col::WHITE } else { th.text };
                shelf::pic(ui, &e, r(b.x + 5., b.cy() - 9., 18., 18.), th.accent);
                if self.rename.as_ref().map_or(false, |x| x.0 == e.path) {
                    self.rename_box(ui, r(b.x + 28., b.y, b.w - 46., 24.), Al::L);
                    continue;
                }
                let t = fit(&self.label(&e, ui.cx), F(13., REG), b.w - 48., true);
                ui.c.text(r(b.x + 28., b.y, b.w - 46., 24.), &t, F(13., REG), ink, Al::L);
                if e.dir {
                    ui.c.sym_w("chevron-right", b.right() - 10., b.cy(), 12., ink.a(0.6), 2.6)
                }
                let resp = ui.click(hid(&e.path, 12), b);
                if resp.down || resp.right {
                    push = Some((ci, i));
                    ui.m.focus = 0;
                }
                if resp.dbl && !e.dir {
                    ui.cx.send(Cmd::Open(e.path.clone()))
                }
                if resp.right {
                    self.cols[ci].sel = Some(i);
                    self.cols.truncate(ci + 1);
                    self.ctx(ui, true)
                }
            }
            ui.scroll_end(id, cr, tot);
            ui.c.rect(r(cr.right() - 0.6, cr.y, 0.6, cr.h), th.sep);
        }
        if let Some(e) = last {
            let x = v.x + self.cols.len() as f32 * cw - sx;
            let w = (v.right() - x).max(cw);
            let c = x + w / 2.;
            shelf::pic(ui, &e, R::center(c, v.y + 110., 150., 150.), th.accent);
            ui.c.para(r(x + 14., v.y + 206., w - 28., 18.), &crate::tongue::folder(&e.name), F(13.5, SEMI), th.text, 18., 2, Al::C);
            ui.c.text(r(x + 14., v.y + 244., w - 28., 16.), &format!("{} - {}", kind(&e), plat::size_str(e.size)), F(11.5, REG), th.text2, Al::C);
            ui.c.text(r(x + 14., v.y + 262., w - 28., 16.), &when(e.time), F(11.5, REG), th.text2, Al::C);
        }
        ui.clip_pop();
        if let Some((ci, i)) = push {
            self.cols.truncate(ci + 1);
            self.cols[ci].sel = Some(i);
            let e = self.cols[ci].list[i].clone();
            if e.dir {
                let list = read(&e.path, self.flags.0).unwrap_or_default();
                self.cols.push(Column { path: e.path, list, sel: None })
            }
            ui.m.animating = true
        }
    }
    /// One large, the others in a row under it.
    fn gallery_view(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        if self.list.is_empty() { return self.background(ui, v) }
        self.grid = 1;
        let at = self.sel.iter().next().copied().unwrap_or(0).min(self.list.len() - 1);
        let strip = r(v.x, v.bottom() - 92., v.w, 92.);
        let e = self.list[at].clone();
        let big = r(v.x, v.y, v.w, v.h - strip.h);
        let side = if v.w > 640. { 208. } else { 0. };
        let p = r(big.x + 20., big.y + 14., big.w - 40. - side, big.h - 28. - if side > 0. { 0. } else { 44. });
        let ext = e.name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
        let img = (!e.dir && crate::icons::is_image(&ext)).then(|| ui.cx.icons.raw(&format!("thumb:{}", e.path))).flatten();
        let id = hid("gbig", 0);
        let o = ui.click(id, p);
        match img {
            Some(i) => { ui.c.contain(&i, p, 8.); }
            None => { let s = (p.h * 0.7).min(p.w * 0.7).min(230.); shelf::pic(ui, &e, R::center(p.cx(), p.cy(), s, s), th.accent) }
        }
        if o.dbl { self.open(&e, ui.cx) }
        if o.right { self.sel = [at].into(); self.ctx(ui, true) }
        // what is known about it
        let q = if side > 0. { r(big.right() - side, big.y, side, big.h) } else { r(big.x, big.bottom() - 42., big.w, 42.) };
        let name = self.label(&e, ui.cx);
        if side > 0. {
            ui.c.rect(r(q.x, q.y, 0.6, q.h), th.sep);
            let mut y = q.y + 20.;
            y += ui.c.para(r(q.x + 16., y, q.w - 30., 18.), &name, F(14., SEMI), th.text, 18., 3, Al::L) + 3.;
            ui.c.text(r(q.x + 16., y, q.w - 30., 17.), &format!("{}{}", kind(&e), if e.dir { String::new() } else { format!(" - {}", plat::size_str(e.size)) }), F(12., REG), th.text2, Al::L);
            y += 34.;
            for (a, b) in [("Changed", when(e.time)), ("Where", Path::new(&e.path).parent().map(|p| title_of(&p.to_string_lossy())).unwrap_or_default())] {
                ui.c.text(r(q.x + 16., y, q.w - 30., 15.), a, F(11., SEMI), th.text3, Al::L);
                ui.c.para(r(q.x + 16., y + 15., q.w - 30., 16.), &b, F(12., REG), th.text, 16., 2, Al::L);
                y += 42.
            }
            ui.c.text(r(q.x + 16., y, 80., 15.), "Tags", F(11., SEMI), th.text3, Al::L);
            let has = labels::of(&e.path);
            for (n, t) in labels::TAGS.iter().enumerate() {
                let c = R::center(q.x + 23. + n as f32 * 23., y + 30., 20., 20.);
                if ui.click(hid("gtag", n), c).clicked { labels::flip(&[e.path.clone()], n as u8) }
                let on = has.contains(&(n as u8));
                ui.c.circle(c.cx(), c.cy(), 7., rgb(t.1).a(if on { 1. } else { 0.45 }));
                if on { ui.c.ring(c.cx(), c.cy(), 9.4, 1.6, rgb(t.1)) }
            }
        } else {
            ui.c.text(r(q.x, q.y, q.w, 18.), &name, F(13.5, SEMI), th.text, Al::C);
            ui.c.text(r(q.x, q.y + 18., q.w, 16.), &format!("{} - {}", kind(&e), plat::size_str(e.size)), F(11.5, REG), th.text2, Al::C);
        }
        // the row, with the one that is seen in the middle
        ui.c.rect(r(strip.x, strip.y, strip.w, 0.6), th.sep);
        const W: f32 = 76.;
        let all = self.list.len() as f32 * W;
        let to = if all < strip.w { (all - strip.w) / 2. } else { (at as f32 * W + W / 2. - strip.w / 2.).clamp(-8., all - strip.w + 8.) };
        let off = ui.anim(hid("gx", 0), to, 14.);
        ui.clip_push(strip);
        let first = (off / W).floor().max(0.) as usize;
        for i in first..(first + (strip.w / W) as usize + 2).min(self.list.len()) {
            let b = r(strip.x + i as f32 * W - off + 4., strip.y + 10., W - 8., W - 8.);
            let e = self.list[i].clone();
            let o = ui.click(hid(&e.path, 14), b);
            if i == at { ui.c.rr(b, 9., th.sel_dim); ui.c.stroke(b, 9., 2., th.accent) } else if o.hover { ui.c.rr(b, 9., th.text.a(0.05)) }
            shelf::pic(ui, &e, b.inset(7.), th.accent);
            if o.down { self.sel = [i].into(); self.anchor = i }
            if o.dbl { self.open(&e, ui.cx) }
            if o.right { self.sel = [i].into(); self.ctx(ui, true) }
        }
        ui.clip_pop();
        if strip.has(ui.i.mouse) && ui.i.wheel != 0. && ui.i.inside { let n = if ui.i.wheel < 0. { (at + 1).min(self.list.len() - 1) } else { at.saturating_sub(1) }; self.sel = [n].into(); self.anchor = n }
    }
    /// What a folder that fills itself looks for.
    fn smart_sheet(&mut self, ui: &mut Ui, w: R) {
        let th = ui.cx.th.clone();
        let Some(mut s) = self.smart.take() else { return };
        ui.c.rect(w, Col::BLACK.a(0.16));
        let q = R::center(w.cx(), w.cy(), 420., 336.);
        let k = if th.fam == Fam::Mac { 14. } else { th.win_r };
        ui.c.shadow(q, k, 30., 8., Col::BLACK.a(0.4));
        ui.c.rr(q, k, th.toolbar.a(1.));
        ui.c.stroke(q, k, 0.6, th.sep);
        ui.c.text(r(q.x + 22., q.y + 16., 300., 22.), if s.id == 0 { "New Smart Folder" } else { "Smart Folder" }, F(15., BOLD), th.text, Al::L);
        ui.c.text(r(q.x + 22., q.y + 38., q.w - 40., 18.), "Always shows what fits, wherever it is.", F(12., REG), th.text2, Al::L);
        let row = |ui: &mut Ui, n: usize, t: &str| { let y = q.y + 70. + n as f32 * 36.; ui.c.text(r(q.x + 22., y, 104., 28.), t, F(13., REG), th.text2, Al::Rt); r(q.x + 138., y, q.w - 160., 28.) };
        let b = row(ui, 0, "Name");
        ui.field(hid("sm-name", 0), b, &mut s.name, "Name", F(13., REG), false);
        let b = row(ui, 1, "Name contains");
        ui.field(hid("sm-words", 0), b, &mut s.words, "Any name", F(13., REG), false);
        let act = |k: &str, v: String| Cmd::FinderAct(format!("sm:{k}:{v}"));
        let wide = |t: &str, x: f32| x + measure(t, F(13., REG)) + 38.;
        let b = row(ui, 2, "Kind");
        let t = labels::KINDS[s.kind as usize % 8];
        ui.picker(hid("sm-kind", 0), wide(t, b.x), b.cy(), t, || labels::KINDS.iter().enumerate().map(|(n, t)| Item::new(t, act("kind", n.to_string())).on(n as u8 == s.kind)).collect());
        let b = row(ui, 3, "Changed");
        const D: [(u32, &str); 6] = [(0, "Whenever"), (1, "Since yesterday"), (7, "In the last 7 days"), (30, "In the last 30 days"), (90, "In the last 3 months"), (365, "In the last year")];
        let t = D.iter().find(|d| d.0 == s.days).unwrap_or(&D[0]).1;
        ui.picker(hid("sm-days", 0), wide(t, b.x), b.cy(), t, || D.iter().map(|d| Item::new(d.1, act("days", d.0.to_string())).on(d.0 == s.days)).collect());
        let b = row(ui, 4, "Size");
        const M: [(u32, &str); 5] = [(0, "Any size"), (10, "Over 10 MB"), (100, "Over 100 MB"), (1000, "Over 1 GB"), (5000, "Over 5 GB")];
        let t = M.iter().find(|d| d.0 == s.mega).unwrap_or(&M[0]).1;
        ui.picker(hid("sm-mega", 0), wide(t, b.x), b.cy(), t, || M.iter().map(|d| Item::new(d.1, act("mega", d.0.to_string())).on(d.0 == s.mega)).collect());
        let b = row(ui, 5, "Look in");
        let mut l: Vec<(String, String)> = ["Home", "Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"].iter().filter_map(|n| plat::known(n).map(|p| (n.to_string(), p))).collect();
        if !l.iter().any(|x| x.1 == s.root) { l.push((title_of(&s.root), s.root.clone())) }
        for d in &ui.cx.sys.drives { if d.root != s.root { l.push((format!("{} ({})", d.name, d.root.trim_end_matches('\\')), d.root.clone())) } }
        let t = l.iter().find(|x| x.1 == s.root).map(|x| x.0.clone()).unwrap_or_default();
        ui.picker(hid("sm-root", 0), wide(&t, b.x), b.cy(), &t, || l.iter().map(|x| Item::new(&x.0, act("root", x.1.clone())).on(x.1 == s.root)).collect());
        let ok = !s.name.trim().is_empty();
        let no = ui.button(hid("sm-no", 0), r(q.right() - 188., q.bottom() - 42., 78., 26.), "Cancel", false) || ui.key(Key::Esc);
        let yes = (ui.button(hid("sm-yes", 0), r(q.right() - 98., q.bottom() - 42., 78., 26.), "Save", ok) || ui.key(Key::Enter)) && ok;
        if no { self.ate = true; ui.m.focus = 0; return }
        if yes {
            if s.id == 0 { s.id = crate::clock::millis() as u64 }
            let to = format!("smart:{}", s.id);
            labels::keep(s);
            ui.m.focus = 0;
            self.ate = true;
            if self.path == to { self.names = title_of(&to); self.reload() } else { self.go(&to, true) }
            return
        }
        self.smart = Some(s)
    }
    fn info_sheet(&mut self, ui: &mut Ui, w: R) {
        let th = ui.cx.th.clone();
        let Some(e) = self.info.clone() else { return };
        ui.c.rect(w, Col::BLACK.a(0.16));
        let q = R::center(w.cx(), w.cy() + 10., 300., 330.);
        let k = if th.fam == Fam::Mac { 14. } else { th.win_r };
        ui.c.shadow(q, k, 30., 8., Col::BLACK.a(0.4));
        ui.c.rr(q, k, th.toolbar);
        ui.c.stroke(q, k, 0.6, th.sep);
        shelf::pic(ui, &e, r(q.x + 18., q.y + 18., 48., 48.), th.accent);
        ui.c.para(r(q.x + 78., q.y + 20., q.w - 96., 17.), &crate::tongue::folder(&e.name), F(13.5, SEMI), th.text, 17., 2, Al::L);
        ui.c.rect(r(q.x + 18., q.y + 78., q.w - 36., 0.6), th.sep);
        let par = Path::new(&e.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let made = std::fs::metadata(&e.path).and_then(|m| m.created()).ok();
        let sz = if e.dir { std::fs::read_dir(&e.path).map(|d| format!("{} items", d.count())).unwrap_or("--".into()) } else { format!("{} ({} bytes)", plat::size_str(e.size), e.size) };
        for (i, (a, b)) in [("Kind:", kind(&e)), ("Size:", sz), ("Where:", par), ("Created:", when(made)), ("Modified:", when(e.time))].iter().enumerate() {
            let y = q.y + 90. + i as f32 * 34.;
            ui.c.text(r(q.x + 10., y, 76., 16.), a, F(12., SEMI), th.text2, Al::Rt);
            ui.c.para(r(q.x + 92., y, q.w - 108., 15.), b, F(12., REG), th.text, 15., 2, Al::L);
        }
        if ui.button(hid("infoclose", 0), r(q.right() - 84., q.bottom() - 40., 66., 26.), if th.fam == Fam::Mac { "Done" } else { "OK" }, true) {
            self.info = None
        }
    }
    fn look_sheet(&mut self, ui: &mut Ui, w: R) {
        let th = ui.cx.th.clone();
        let Some(l) = &self.look else { return };
        let path = l.path.clone();
        let t = ui.anim_from(hid("ql", 0), 0., 1., 18.);
        let name = Path::new(&path).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let full = r(w.x + 46., w.y + 34., w.w - 92., w.h - 68.);
        let q = R::center(full.cx(), full.cy(), full.w * (0.90 + 0.10 * t), full.h * (0.90 + 0.10 * t));
        ui.c.shadow(q, 14., 44., 14., Col::BLACK.a(0.5 * t));
        ui.c.rr(q, 14., th.toolbar);
        ui.c.stroke(q, 14., 0.6, th.sep);
        let close = r(q.x + 10., q.y + 9., 24., 24.);
        let resp = ui.click(hid("qlx", 0), close);
        ui.c.circle(close.cx(), close.cy(), 9., th.ctl);
        ui.c.sym_w("x", close.cx(), close.cy(), 12., th.text, 2.8);
        ui.c.text(r(q.x + 44., q.y, q.w - 190., 42.), &name, F(13.5, SEMI), th.text, Al::L);
        let app = r(q.right() - 142., q.y + 8., 130., 26.);
        if ui.button(hid("qlo", 0), app, "Open", false) {
            ui.cx.send(Cmd::Open(path.clone()))
        }
        let v = r(q.x + 1., q.y + 43., q.w - 2., q.h - 56.);
        ui.c.rect(r(v.x, v.y - 0.6, v.w, 0.6), th.sep);
        if let Some(tx) = &l.text {
            let total = tx.len() as f32 * 18. + 24.;
            let id = hid("qlt", 0);
            let off = ui.scroll_begin(id, v, total);
            let a = (off / 18.) as usize;
            for (i, t) in tx.iter().enumerate().skip(a.saturating_sub(1)).take((v.h / 18.) as usize + 3) {
                ui.c.text(r(v.x + 18., v.y + 12. + i as f32 * 18. - off, v.w - 36., 18.), t, F(12.5, REG), th.text, Al::L);
            }
            ui.scroll_end(id, v, total);
        } else {
            let ext = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
            let img = crate::icons::is_image(&ext).then(|| ui.cx.icons.raw(&format!("thumb:{path}"))).flatten();
            if let Some(p) = img {
                ui.c.contain(&p, v.inset(12.), 4.);
            } else {
                let dir = Path::new(&path).is_dir();
                let s = (v.h * 0.6).min(180.);
                ui.cx.icons.file(ui.c, &path, &name, dir, R::center(v.cx(), v.cy() - 16., s, s), th.accent);
                let sz = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                ui.c.text(r(v.x, v.cy() + s / 2., v.w, 20.), &if dir { "Folder".into() } else { plat::size_str(sz) }, F(13., REG), th.text2, Al::C);
            }
        }
        if resp.clicked {
            self.look = None;
            ui.m.anim.remove(&hid("ql", 0));
        }
    }
}
/// Moves files into a folder, and their tags with them.
/// What was let go over Applications: apps for the Mac, or one of SimpleOS's own.
fn to_apps(l: Vec<String>, cx: &mut Cx) {
    for p in l {
        if crate::images::mac_app(&p) { if !crate::macshelf::here(&p) { cx.send(Cmd::App("mac-add".into(), p)) } }
        else if p.to_lowercase().ends_with(".sse") { cx.send(Cmd::App("sse-add".into(), p)) }
    }
}
fn carry(l: Vec<String>, to: &str) {
    for p in &l { if let Some(n) = Path::new(p).file_name() { let d = Path::new(to).join(n); if !d.exists() { labels::moved(p, &d.to_string_lossy()) } } }
    plat::transfer(l, to.into(), true)
}
fn copy_tree(s: &Path, d: &Path) {
    if s.is_dir() {
        let _ = std::fs::create_dir(d);
        if let Ok(rd) = std::fs::read_dir(s) {
            for e in rd.flatten() {
                if e.path() != d {
                    copy_tree(&e.path(), &d.join(e.file_name()))
                }
            }
        }
    } else {
        let _ = std::fs::copy(s, d);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_order() {
        let mut v = vec!["file10", "File2", "file1", "alpha"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["alpha", "file1", "File2", "file10"]);
    }
    #[test]
    fn rename_never_overwrites() {
        let d = std::env::temp_dir().join(format!("ss-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "a").unwrap();
        std::fs::write(d.join("b.txt"), "b").unwrap();
        let mut f = Finder::new(&d.to_string_lossy());
        f.load = None;
        f.all = read(&f.path, false).unwrap();
        f.arrange();
        f.rename = Some((f.list[0].path.clone(), "b.txt".into()));
        f.commit_rename();
        assert!(f.err.is_some());
        assert_eq!(std::fs::read_to_string(d.join("b.txt")).unwrap(), "b");
        f.err = None;
        f.rename = Some((f.list[0].path.clone(), "c.txt".into()));
        f.commit_rename();
        assert!(f.err.is_none() && d.join("c.txt").exists() && !d.join("a.txt").exists());
        assert_eq!(unique(&d, "b", "txt"), d.join("b 2.txt"));
        drop(f);
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// The app of ours that is made for a file stands right under Open.
fn slot(own: Option<Item>, mut v: Vec<Item>) -> Vec<Item> {
    if let Some(o) = own { v.insert(1, o) }
    v
}
#[cfg(not(target_arch = "wasm32"))]
use crate::views::suite::open_in;
#[cfg(target_arch = "wasm32")]
fn open_in(_: &str) -> Option<Item> { None }
