//! Disk Map: what fills a disk, drawn as a map, the largest files, and a cleaner for what nobody needs.
use super::window;
use crate::clean;
use crate::disk::{self, Dir, Scan};
use crate::gfx::*;
use crate::plat::size_str;
use crate::sys::*;
use crate::ui::*;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use tiny_skia::Pixmap;

/// A folder, and one of its files if it's about that.
type Spot = (u32, Option<Box<str>>);
#[derive(Clone)]
struct Tile {
    q: R,
    at: Spot,
    size: u64,
    dir: bool,
}
pub struct Space {
    tab: usize,
    scan: Option<Arc<Scan>>,
    v: Vec<Dir>,
    top: Vec<(u32, Box<str>, u64)>,
    root: PathBuf,
    took: f32,
    at: u32,
    sel: Option<Spot>,
    tiles: Vec<Tile>,
    pic: Option<(u64, Rc<Pixmap>)>,
    /// Things sent to the bin, until they are really gone
    going: Vec<(Spot, PathBuf)>,
    ticked: Vec<&'static str>,
    looked: bool,
}
/// Kinds of files, each with a color that works on light and dark.
const KINDS: &[(&str, u32, &[&str])] = &[
    ("Video", 0xe0559a, &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "ts", "flv"]),
    ("Pictures", 0xf0a030, &["jpg", "jpeg", "png", "heic", "gif", "webp", "psd", "tif", "tiff", "raw", "cr2", "nef", "bmp", "svg", "ai", "blend"]),
    ("Audio", 0x9a6af0, &["mp3", "flac", "wav", "m4a", "ogg", "aac", "wem", "bnk", "opus"]),
    ("Archives", 0xb98a5a, &["zip", "7z", "rar", "iso", "cab", "gz", "xz", "zst", "tar", "msi", "msix", "vhdx", "vhd", "img", "wim", "esd", "dmg", "pkg"]),
    ("Apps", 0x2f9bf0, &["exe", "dll", "sys", "msu", "so", "dylib", "jar", "node", "pdb", "lib", "a", "rlib"]),
    ("Games", 0x35b56a, &["pak", "vpk", "ucas", "utoc", "bundle", "assets", "resource", "ress", "bsa", "ba2", "rpf", "forge", "wad", "gcf", "arc", "big", "dat"]),
    ("Documents", 0x18aab4, &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "csv", "epub", "pst", "ost", "db", "sqlite", "log", "json"]),
];
const OTHER: u32 = 0x8c93a3;
fn kind(n: &str) -> usize {
    let e = n.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase());
    KINDS.iter().position(|k| k.2.contains(&e.as_str())).unwrap_or(KINDS.len())
}
/// What Windows or macOS needs to run. It can be looked at, not thrown away from here.
fn needed(p: &Path) -> bool {
    let l = p.to_string_lossy().to_lowercase().replace('/', "\\");
    let l = l.trim_end_matches('\\');
    let deep = l.split('\\').filter(|s| !s.is_empty()).count();
    let win = std::env::var("WINDIR").unwrap_or_default().to_lowercase();
    if !win.is_empty() && l.starts_with(&win) {
        return true;
    }
    if crate::plat::mac() {
        return ["\\system", "\\usr", "\\bin", "\\sbin", "\\private", "\\library"].iter().any(|s| l.starts_with(s)) || deep < 2
            // somebody's home, and whole disks
            || (deep == 2 && ["\\users\\", "\\volumes\\"].iter().any(|s| l.starts_with(s)));
    }
    // the folders right on the disk, everybody's folders, and what the disk keeps for itself
    deep < 2 || (deep == 2 && ["users", "windows", "program files", "program files (x86)", "programdata", "recovery", "boot", "efi", "system volume information", "$recycle.bin", "pagefile.sys", "hiberfil.sys", "swapfile.sys", "bootmgr"].iter().any(|s| l.ends_with(&format!("\\{s}")))) || (deep == 3 && l.contains("\\users\\"))
}
impl Space {
    pub const SIZE: (f32, f32) = (1040., 660.);
    pub fn new(what: &str) -> Space {
        let mut s = Space { tab: 0, scan: None, v: vec![], top: vec![], root: PathBuf::new(), took: 0., at: 0, sel: None, tiles: vec![], pic: None, going: vec![], ticked: clean::ALL.iter().filter(|k| k.on).map(|k| k.id).collect(), looked: false };
        match what {
            "clean" => s.tab = 2,
            "" => {}
            p => s.open(Path::new(p)),
        }
        s
    }
    fn open(&mut self, p: &Path) {
        if let Some(s) = &self.scan {
            s.stop.store(true, std::sync::atomic::Ordering::Relaxed)
        }
        self.root = p.into();
        self.scan = Some(Scan::start(p));
        self.v.clear();
        self.top.clear();
        self.at = 0;
        self.sel = None
    }
    /// Waits for the map, for pictures and tests.
    pub fn settle(&mut self) {
        while self.scan.as_ref().is_some_and(|s| !s.over()) {
            std::thread::sleep(std::time::Duration::from_millis(5))
        }
        self.take()
    }
    pub fn go(&mut self, tab: usize) {
        self.tab = tab
    }
    /// Numbers for a picture instead of real ones.
    pub fn pretend(&mut self) {
        self.looked = true
    }
    fn take(&mut self) {
        let Some(s) = self.scan.as_ref().filter(|s| s.over()) else { return };
        if let Some(v) = s.end.lock().unwrap().take() {
            self.v = v;
            self.took = s.took.get().copied().unwrap_or(0.);
        }
        self.scan = None;
        self.rank()
    }
    fn rank(&mut self) {
        self.top = disk::largest(&self.v, 200).into_iter().map(|(d, k, n)| (d, self.v[d as usize].big[k].0.clone(), n)).collect();
        self.pic = None
    }
    fn path(&self, s: &Spot) -> PathBuf {
        let p = disk::path(&self.v, s.0);
        match &s.1 { Some(f) => p.join(&**f), None => p }
    }
    /// What is in a folder: folders and files together, largest first.
    fn items(&self, d: u32) -> Vec<(Spot, String, u64, bool)> {
        let x = &self.v[d as usize];
        let mut l: Vec<(Spot, String, u64, bool)> = x.kids.iter().map(|k| ((*k, None), self.v[*k as usize].name.to_string(), self.v[*k as usize].size, true)).chain(x.big.iter().map(|b| ((d, Some(b.0.clone())), b.0.to_string(), b.1, false))).collect();
        l.sort_by_key(|i| std::cmp::Reverse(i.2));
        l
    }
    fn lay(&self, d: u32, q: R, deep: u8, out: &mut Vec<Tile>) {
        let l = self.items(d);
        let small = self.v[d as usize].small.1;
        let mut sizes: Vec<u64> = l.iter().map(|i| i.2).collect();
        // the many small files take their place at the end
        sizes.push(small.min(*sizes.last().unwrap_or(&small)));
        for (b, i) in disk::squares(&sizes, q).into_iter().zip(&l) {
            if b.w < 2.5 || b.h < 2.5 || out.len() > 7000 {
                continue;
            }
            out.push(Tile { q: b, at: i.0.clone(), size: i.2, dir: i.3 });
            if i.3 && deep < 7 && b.w > 26. && b.h > 26. {
                let head = if b.w > 54. && b.h > 40. { 15. } else { 1.5 };
                self.lay(i.0 .0, r(b.x + 1.5, b.y + head, b.w - 3., b.h - head - 1.5), deep + 1, out)
            }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        if self.scan.is_some() {
            self.take();
            ui.m.blink = true;
            ui.m.pace = 0.1
        }
        self.gone(ui);
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let tb = r(q.x, q.y, q.w, 52.);
        window::bar(ui, tb);
        ui.c.rect(r(q.x, tb.bottom() - 0.7, q.w, 0.7), th.sep);
        let (lr, rr) = ui.button_room(true);
        ui.c.text(r(q.x + lr + if lr == 0. { 18. } else { 4. }, q.y, 170., 52.), "Disk Map", F(15., BOLD), th.text, Al::L);
        if let Some(i) = ui.segmented(hid("spt", 0), r(q.cx() - 170., q.y + 12., 340., 28.), &["Map", "Largest Files", "Clean Up"], self.tab, false) {
            self.tab = i
        }
        if self.tab < 2 && !self.v.is_empty() && ui.button(hid("spn", 0), r(q.right() - rr - 114., q.y + 13., 100., 26.), "Scan Again", false) {
            let p = self.root.clone();
            self.open(&p)
        }
        let body = r(q.x, tb.bottom(), q.w, q.h - 52.);
        match self.tab {
            2 => self.cleaner(ui, body),
            _ if self.v.is_empty() => self.choose(ui, body),
            1 => self.largest(ui, body),
            _ => self.map(ui, body),
        }
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.key(Key::Cmd('w')) {
            return 1;
        }
        if ui.i.pressed && ui.m.active == 0 && tb.has(ui.i.mouse) {
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    /// Takes thrown away things out of the map once they are really gone.
    fn gone(&mut self, ui: &mut Ui) {
        if self.going.is_empty() {
            return;
        }
        ui.m.blink = true;
        let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.going).into_iter().partition(|g| !g.1.exists());
        self.going = stay;
        for (s, _) in &gone {
            disk::forget(&mut self.v, s.0, s.1.as_deref());
            if self.sel.as_ref() == Some(s) {
                self.sel = None
            }
            if s.1.is_none() && self.at == s.0 {
                self.at = self.v[s.0 as usize].up
            }
        }
        if !gone.is_empty() {
            self.rank()
        }
    }
    /// The disks to choose from, and how far the reading is.
    fn choose(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        if let Some(s) = &self.scan {
            let (f, b) = (s.files.load(std::sync::atomic::Ordering::Relaxed), s.bytes.load(std::sync::atomic::Ordering::Relaxed));
            let l = self.root.to_string_lossy().to_lowercase();
            let used = ui.cx.sys.drives.iter().find(|d| d.root.to_lowercase() == l).map(|d| d.total - d.free);
            ui.c.text(r(v.x, v.cy() - 52., v.w, 26.), &format!("Reading {}", self.root.display()), F(18., SEMI), th.text, Al::C);
            let b2 = r(v.cx() - 170., v.cy() - 8., 340., 7.);
            ui.c.rr(b2, 3.5, th.ctl);
            if let Some(u) = used.filter(|u| *u > 0) {
                let k = ui.anim(hid("spp", 0), (b as f32 / u as f32).min(0.99), 6.);
                ui.c.rr(r(b2.x, b2.y, (b2.w * k).max(7.), 7.), 3.5, th.accent)
            }
            ui.c.text(r(v.x, v.cy() + 10., v.w, 18.), &format!("{} files  ·  {}", crate::plat::count(f), size_str(b)), F(12.5, REG), th.text2, Al::C);
            if ui.button(hid("sps", 0), R::center(v.cx(), v.cy() + 58., 90., 26.), "Stop", false) {
                s.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                self.scan = None
            }
            return;
        }
        let d = ui.cx.sys.drives.clone();
        let mut l: Vec<(String, String, Option<f32>, String)> = d.iter().map(|d| (format!("{} ({})", d.name, d.root.trim_end_matches('\\')), format!("{} free of {}", size_str(d.free), size_str(d.total)), Some(1. - d.free as f32 / d.total.max(1) as f32), d.root.clone())).collect();
        if let Some(h) = crate::plat::known("Home") {
            l.push(("Your folder".into(), h.clone(), None, h));
        }
        let rh = 64.;
        let top = v.cy() - (l.len() as f32 * (rh + 10.) + 60.) / 2.;
        ui.c.text(r(v.x, top, v.w, 28.), "What should be mapped?", F(20., SEMI), th.text, Al::C);
        ui.c.text(r(v.x, top + 28., v.w, 18.), "Nothing is changed. It only looks at names and sizes.", F(12.5, REG), th.text2, Al::C);
        for (i, (n, s, u, p)) in l.iter().enumerate() {
            let b = r(v.cx() - 230., top + 64. + i as f32 * (rh + 10.), 460., rh);
            let resp = ui.click(hid(p, 780), b);
            let k = th.pane_r.clamp(2., 16.);
            ui.c.rr(b, k, th.group);
            ui.c.stroke(b, k, 0.8, if resp.hover { th.accent } else { th.sep });
            let ic = r(b.x + 14., b.y + 11., 42., 42.);
            if u.is_some() { crate::icons::drive(ui.c, ic) } else { ui.cx.icons.file(ui.c, p, "Home", true, ic, th.accent) }
            ui.c.text(r(b.x + 70., b.y + 10., b.w - 90., 18.), n, F(14., SEMI), th.text, Al::L);
            ui.c.text(r(b.x + 70., b.y + if u.is_some() { 38. } else { 30. }, b.w - 90., 16.), &fit(s, F(11.5, REG), b.w - 100., true), F(11.5, REG), th.text2, Al::L);
            if let Some(u) = u {
                let g = r(b.x + 70., b.y + 30., b.w - 90., 6.);
                ui.c.rr(g, 3., th.ctl);
                ui.c.rr(r(g.x, g.y, (g.w * u).max(6.), 6.), 3., if *u > 0.9 { rgb(0xe8503a) } else { th.accent })
            }
            if resp.clicked {
                self.open(Path::new(p))
            }
        }
    }
    fn color(&self, t: &Tile, dark: bool) -> Col {
        let c = match &t.at.1 {
            Some(n) if !t.dir => KINDS.get(kind(n)).map_or(OTHER, |k| k.1),
            _ => OTHER,
        };
        rgb(c).mix(if dark { Col::BLACK } else { Col::WHITE }, if dark { 0.18 } else { 0.10 })
    }
    fn paint(&mut self, ui: &Ui, m: R) {
        let th = &ui.cx.th;
        let key = hid(&format!("{} {:?} {} {} {:?} {}", self.at, (m.w as i32, m.h as i32), th.dark, ui.c.s, th.look, self.v.len()), self.v[0].size as usize);
        if self.pic.as_ref().is_some_and(|p| p.0 == key) {
            return;
        }
        let mut tiles = vec![];
        self.lay(self.at, r(0., 0., m.w, m.h), 0, &mut tiles);
        let s = ui.c.s;
        let mut c = Canvas::new((m.w * s).ceil().max(1.) as u32, (m.h * s).ceil().max(1.) as u32, s);
        let k = th.ctl_r.min(5.);
        let ink = if th.dark { Col::WHITE } else { Col::BLACK };
        for t in &tiles {
            let b = t.q.inset(0.6);
            let rad = k.min(b.w.min(b.h) / 3.);
            if t.dir {
                ui_box(&mut c, b, rad, th.win.mix(ink, if th.dark { 0.11 } else { 0.07 }), ink.a(0.16));
                if b.w > 54. && b.h > 40. {
                    let n = &self.v[t.at.0 as usize].name;
                    c.text(r(b.x + 5., b.y, b.w - 8., 15.), &fit(n, F(9.6, SEMI), b.w - 10., false), F(9.6, SEMI), th.text.a(0.85), Al::L);
                }
                continue;
            }
            let a = self.color(t, th.dark);
            if b.w > 9. && b.h > 9. { c.rr_grad(b, rad, a.mix(Col::WHITE, 0.16), a.mix(Col::BLACK, 0.10), false) } else { c.rr(b, rad, a) }
            if b.w > 62. && b.h > 20. {
                let n = t.at.1.as_deref().unwrap_or("");
                c.text(r(b.x + 5., b.y + 2., b.w - 8., 14.), &fit(n, F(9.6, MED), b.w - 10., true), F(9.6, MED), Col::WHITE, Al::L);
                if b.h > 34. {
                    c.text(r(b.x + 5., b.y + 15., b.w - 8., 13.), &size_str(t.size), F(9., REG), Col::WHITE.a(0.8), Al::L);
                }
            }
        }
        self.tiles = tiles;
        self.pic = Some((key, Rc::new(c.px)))
    }
    fn map(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let (side, foot) = (296., 74.);
        // ---- the way here
        let up = self.v[self.at as usize].up;
        let bar = r(v.x, v.y, v.w, 34.);
        if ui.tool(hid("spu", 0), r(bar.x + 10., bar.y + 4., 28., 26.), "arrow-up", false, up == u32::MAX).clicked {
            self.sel = Some((self.at, None));
            self.at = up
        }
        let mut way = vec![];
        let mut i = self.at;
        while i != u32::MAX {
            way.push(i);
            i = self.v[i as usize].up
        }
        way.reverse();
        let mut x = bar.x + 46.;
        let from = way.len().saturating_sub(5);
        for (n, i) in way.iter().enumerate().skip(from) {
            let t = fit(&crate::tongue::folder(&self.v[*i as usize].name), F(12.5, MED), 190., true);
            let w = measure(&t, F(12.5, MED));
            let b = r(x - 5., bar.y + 5., w + 10., 24.);
            let resp = ui.click(hid("spw", *i as usize), b);
            if resp.hover {
                ui.c.rr(b, 5f32.min(th.ctl_r), th.hover)
            }
            ui.c.text(r(x, bar.y, w + 4., 34.), &t, F(12.5, if n + 1 == way.len() { SEMI } else { MED }), if n + 1 == way.len() { th.text } else { th.text2 }, Al::L);
            x += w + 8.;
            if n + 1 < way.len() {
                ui.c.sym_w("chevron-right", x + 3., bar.cy(), 11., th.text3, 2.4);
                x += 14.
            }
            if resp.clicked {
                self.at = *i;
                self.sel = None
            }
        }
        let d = &self.v[self.at as usize];
        ui.c.text(r(bar.x, bar.y, bar.w - 16., 34.), &format!("{}  ·  {} files", size_str(d.size), crate::plat::count(d.files as u64)), F(12., REG), th.text2, Al::Rt);
        let y = bar.bottom();
        ui.c.rect(r(v.x, y - 0.7, v.w, 0.7), th.sep);
        // ---- the list
        let l = r(v.x, y, side, v.h - 34. - foot);
        let items = self.items(self.at);
        let small = self.v[self.at as usize].small;
        let whole = self.v[self.at as usize].size.max(1);
        let rh = 40.;
        let tot = (items.len() + (small.0 > 0) as usize) as f32 * rh + 10.;
        let id = hid("spl", self.at as usize);
        let off = ui.scroll_begin(id, l, tot);
        let first = (off / rh) as usize;
        let mut go = None;
        for (i, (s, n, z, dir)) in items.iter().enumerate().skip(first).take((l.h / rh) as usize + 2) {
            let b = r(l.x + 8., l.y + 5. + i as f32 * rh - off, l.w - 16., rh - 2.);
            let resp = ui.click(hid(n, 781), b);
            let on = self.sel.as_ref() == Some(s);
            if on || resp.hover {
                ui.c.rr(b, th.item_r.min(8.), if on { th.accent } else { th.hover })
            }
            let ink = if on { Col::WHITE } else { th.text };
            ui.cx.icons.file(ui.c, "", n, *dir, r(b.x + 6., b.y + 7., 24., 24.), th.accent);
            let zs = size_str(*z);
            let zw = measure(&zs, F(11.5, MED));
            ui.c.text(r(b.x + 38., b.y + 4., b.w - 52. - zw, 18.), &fit(n, F(12.5, REG), b.w - 54. - zw, true), F(12.5, REG), ink, Al::L);
            ui.c.text(r(b.x, b.y + 4., b.w - 8., 18.), &zs, F(11.5, MED), ink.a(0.75), Al::Rt);
            let g = r(b.x + 38., b.y + 26., b.w - 46., 4.);
            ui.c.rr(g, 2., ink.a(0.12));
            let k = *z as f32 / whole as f32;
            ui.c.rr(r(g.x, g.y, (g.w * k).max(3.), 4.), 2., if on { Col::WHITE } else if *dir { th.accent } else { rgb(KINDS.get(kind(n)).map_or(OTHER, |k| k.1)) });
            if resp.down || resp.right {
                self.sel = Some(s.clone())
            }
            if resp.right {
                self.menu(ui, s)
            }
            if resp.clicked && ui.i.dbl && *dir {
                go = Some(s.0)
            }
        }
        if small.0 > 0 {
            let y = l.y + 5. + items.len() as f32 * rh - off;
            ui.c.text(r(l.x + 46., y, l.w - 60., rh), &format!("{} smaller files", crate::plat::count(small.0 as u64)), F(12., REG), th.text2, Al::L);
            ui.c.text(r(l.x, y, l.w - 16., rh), &size_str(small.1), F(11.5, MED), th.text2, Al::Rt);
        }
        ui.scroll_end(id, l, tot);
        ui.c.rect(r(l.right(), y, 0.7, l.h), th.sep);
        // ---- the map
        let m = r(l.right() + 8., y + 8., v.w - side - 16., l.h - 16.);
        self.paint(ui, m);
        if let Some((_, p)) = &self.pic {
            ui.c.image(p, r(m.x, m.y, p.width() as f32 / ui.c.s, p.height() as f32 / ui.c.s), 1.)
        }
        let resp = ui.click(hid("spm", 0), m);
        let at = (ui.i.mouse.0 - m.x, ui.i.mouse.1 - m.y);
        let over = if resp.hover { self.tiles.iter().rev().find(|t| t.q.has(at)).cloned() } else { None };
        if let Some(t) = self.sel.as_ref().and_then(|s| self.tiles.iter().find(|t| t.at == *s)) {
            let b = t.q.off(m.x, m.y);
            ui.c.stroke(b.inset(-0.5), 4f32.min(th.ctl_r), 2.4, if th.dark { Col::WHITE } else { Col::BLACK })
        }
        if let Some(t) = &over {
            let b = t.q.off(m.x, m.y);
            ui.c.stroke(b, 4f32.min(th.ctl_r), 1.6, th.accent);
            if resp.down || resp.right {
                self.sel = Some(t.at.clone())
            }
            if resp.right {
                self.menu(ui, &t.at.clone())
            }
            if resp.clicked && ui.i.dbl {
                go = Some(t.at.0)
            }
        }
        if let Some(i) = go {
            self.at = i;
            self.sel = None
        }
        self.foot(ui, r(v.x, v.bottom() - foot, v.w, foot), over.map(|t| t.at));
    }
    /// What is selected or under the pointer, and what can be done with it.
    fn foot(&mut self, ui: &mut Ui, f: R, over: Option<Spot>) {
        let th = ui.cx.th.clone();
        ui.c.rect(f, th.toolbar);
        ui.c.rect(r(f.x, f.y, f.w, 0.7), th.sep);
        // the legend
        let mut x = f.x + 16.;
        for (n, c) in KINDS.iter().map(|k| (k.0, k.1)).chain([("Other", OTHER)]) {
            ui.c.rr(r(x, f.y + 10., 10., 10.), 3f32.min(th.ctl_r), rgb(c));
            x += 15.;
            x += ui.c.text(r(x, f.y + 6., 90., 18.), n, F(11., REG), th.text2, Al::L) + 14.
        }
        ui.c.text(r(f.x, f.y + 6., f.w - 16., 18.), &format!("Read in {:.1} s", self.took), F(11., REG), th.text3, Al::Rt);
        let Some(s) = over.or(self.sel.clone()) else {
            ui.c.text(r(f.x + 16., f.y + 34., f.w, 22.), "Click something to see what it is. Double-click a folder to go in.", F(12.5, REG), th.text2, Al::L);
            return;
        };
        let p = self.path(&s);
        let size = match &s.1 { Some(n) => self.v[s.0 as usize].big.iter().find(|b| b.0 == *n).map_or(0, |b| b.1), None => self.v[s.0 as usize].size };
        let room = f.w - 330.;
        ui.c.text(r(f.x + 16., f.y + 28., room, 18.), &fit(&p.file_name().map_or(p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into()), F(13., SEMI), room - 100., true), F(13., SEMI), th.text, Al::L);
        ui.c.text(r(f.x + 16., f.y + 46., room, 17.), &fit(&format!("{}  ·  {}", size_str(size), p.display()), F(11.5, REG), room, true), F(11.5, REG), th.text2, Al::L);
        let s = self.sel.clone().unwrap_or(s);
        if ui.button(hid("spsh", 0), r(f.right() - 292., f.y + 34., 128., 26.), &format!("Show in {}", th.app_name("finder").split(' ').next().unwrap_or("Files")), false) {
            self.show(ui, &s)
        }
        if !needed(&self.path(&s)) && ui.button(hid("sptr", 0), r(f.right() - 156., f.y + 34., 140., 26.), "Move to Trash…", false) {
            self.bin(ui, &s)
        }
    }
    fn show(&self, ui: &mut Ui, s: &Spot) {
        ui.cx.send(Cmd::Finder(disk::path(&self.v, if s.1.is_some() { s.0 } else { self.v[s.0 as usize].up.min(s.0) }).to_string_lossy().into()))
    }
    fn bin(&mut self, ui: &mut Ui, s: &Spot) {
        let p = self.path(s);
        if needed(&p) {
            return;
        }
        let n = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        self.going.retain(|g| g.0 != *s);
        self.going.push((s.clone(), p.clone()));
        let what = if s.1.is_none() { format!("The folder and its {} files go to the {}. You can bring them back from there.", crate::plat::count(self.v[s.0 as usize].files as u64), ui.cx.th.app_name("trash")) } else { format!("It goes to the {}. You can bring it back from there.", ui.cx.th.app_name("trash")) };
        ui.cx.send(Cmd::Show(Popup::Alert(format!("Move “{n}” to the {}?", ui.cx.th.app_name("trash")), what, "Move".into(), Box::new(Cmd::TrashFiles(vec![p.to_string_lossy().into()])))))
    }
    fn menu(&mut self, ui: &mut Ui, s: &Spot) {
        let p = self.path(s).to_string_lossy().into_owned();
        let mut m = vec![Item::new("Open", if s.1.is_some() { Cmd::Open(p.clone()) } else { Cmd::Finder(p.clone()) }).i("external-link"), Item::new("Copy Path", Cmd::CopyText(p.clone())).i("copy")];
        if s.1.is_some() {
            m.insert(1, Item::new(&format!("Show in {}", ui.cx.th.app_name("finder")), Cmd::Finder(disk::path(&self.v, s.0).to_string_lossy().into())).i("folder"))
        }
        let (x, y) = ui.i.mouse;
        let at = ui.to_screen(x, y);
        ui.cx.send(Cmd::Show(Popup::Menu("space".into(), m, (at.0, at.1, false))))
    }
    fn largest(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let foot = 74.;
        let l = r(v.x, v.y, v.w, v.h - foot);
        let rh = 38.;
        let tot = self.top.len() as f32 * rh + 12.;
        let id = hid("spb", 0);
        let off = ui.scroll_begin(id, l, tot);
        let most = self.top.first().map_or(1, |t| t.2.max(1));
        let first = (off / rh) as usize;
        let mut right = None;
        for (i, (d, n, z)) in self.top.iter().enumerate().skip(first).take((l.h / rh) as usize + 2) {
            let b = r(l.x + 10., l.y + 6. + i as f32 * rh - off, l.w - 20., rh - 2.);
            let s: Spot = (*d, Some(n.clone()));
            let resp = ui.click(hid("spbr", i), b);
            let on = self.sel.as_ref() == Some(&s);
            if on || resp.hover {
                ui.c.rr(b, th.item_r.min(8.), if on { th.accent } else { th.hover })
            }
            let ink = if on { Col::WHITE } else { th.text };
            ui.c.text(r(b.x, b.y, 34., b.h), &(i + 1).to_string(), F(11.5, MED), ink.a(0.5), Al::Rt);
            ui.cx.icons.file(ui.c, "", n, false, r(b.x + 44., b.y + 6., 24., 24.), th.accent);
            let w = b.w - 330.;
            ui.c.text(r(b.x + 78., b.y + 3., w, 17.), &fit(n, F(12.8, MED), w, true), F(12.8, MED), ink, Al::L);
            ui.c.text(r(b.x + 78., b.y + 19., w, 15.), &fit(&disk::path(&self.v, *d).to_string_lossy(), F(10.8, REG), w, true), F(10.8, REG), ink.a(0.6), Al::L);
            let g = r(b.right() - 230., b.cy() - 3., 140., 6.);
            ui.c.rr(g, 3., ink.a(0.12));
            ui.c.rr(r(g.x, g.y, (g.w * *z as f32 / most as f32).max(6.), 6.), 3., if on { Col::WHITE } else { rgb(KINDS.get(kind(n)).map_or(OTHER, |k| k.1)) });
            ui.c.text(r(b.x, b.y, b.w - 12., b.h), &size_str(*z), F(12.5, SEMI), ink, Al::Rt);
            if resp.down || resp.right {
                self.sel = Some(s.clone())
            }
            if resp.right {
                right = Some(s)
            }
        }
        ui.scroll_end(id, l, tot);
        if let Some(s) = right {
            self.menu(ui, &s)
        }
        self.foot(ui, r(v.x, v.bottom() - foot, v.w, foot), None)
    }
    fn cleaner(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let round = clean::round();
        if !self.looked {
            self.looked = true;
            round.look()
        }
        let busy = round.busy.load(std::sync::atomic::Ordering::Relaxed);
        let sizes = round.sizes.lock().unwrap().clone();
        if busy || sizes.len() + 1 < clean::ALL.len() {
            ui.m.blink = true;
            ui.m.pace = 0.12
        }
        let foot = 84.;
        let l = r(v.x, v.y, v.w, v.h - foot);
        let x = l.x + 40.;
        let w = l.w - 80.;
        let rh = 56.;
        let tot = clean::ALL.len() as f32 * rh + 86.;
        let id = hid("spc", 0);
        let off = ui.scroll_begin(id, l, tot);
        let y = l.y + 18. - off;
        ui.c.text(r(x, y, w, 26.), "Clean up what nobody needs", F(20., SEMI), th.text, Al::L);
        ui.c.text(r(x, y + 26., w, 18.), "Caches and leftovers that apps make again by themselves. Your own files, passwords and history are never touched.", F(12.5, REG), th.text2, Al::L);
        let g = r(x, y + 56., w, clean::ALL.len() as f32 * rh);
        let k = th.pane_r.clamp(0., 16.);
        ui.c.rr(g, k, th.group);
        ui.c.stroke(g, k, 0.8, th.pane_line);
        for (i, c) in clean::ALL.iter().enumerate() {
            let b = r(g.x, g.y + i as f32 * rh, g.w, rh);
            if i > 0 {
                ui.c.rect(r(b.x + 16., b.y, b.w - 32., 0.7), th.sep)
            }
            let resp = ui.click(hid(c.id, 782), b);
            let on = self.ticked.contains(&c.id);
            let t = r(b.x + 18., b.cy() - 9., 18., 18.);
            let a = ui.anim(hid(c.id, 783), on as u8 as f32, 20.);
            ui.c.rr(t, 5f32.min(th.ctl_r), th.ctl.mix(th.accent, a));
            ui.c.stroke(t, 5f32.min(th.ctl_r), 0.9, th.text.a(0.22 * (1. - a)));
            if a > 0.05 {
                ui.c.sym_w("check", t.cx(), t.cy(), 13. * a, Col::WHITE, 3.4)
            }
            ui.c.sym_w(c.icon, b.x + 62., b.cy(), 20., th.text.a(0.8), 1.9);
            let tw = ui.c.text(r(b.x + 86., b.y + 10., b.w - 220., 18.), c.name, F(13.5, MED), th.text, Al::L);
            if c.admin {
                ui.c.sym_w("shield", b.x + 86. + tw + 14., b.y + 19., 12., th.text2, 2.2)
            }
            ui.c.text(r(b.x + 86., b.y + 28., b.w - 220., 16.), c.note, F(11.5, REG), th.text2, Al::L);
            let s = match (c.id, sizes.get(c.id)) {
                ("bin", _) => match ui.cx.sys.trash { 0 => "Empty".to_string(), n => format!("{n} item{}", if n == 1 { "" } else { "s" }) },
                (_, Some((0, _))) => "Nothing".into(),
                (_, Some((n, _))) => size_str(*n),
                _ => "Looking…".into(),
            };
            ui.c.text(r(b.x, b.y, b.w - 20., b.h), &s, F(13., SEMI), th.text.a(if s == "Nothing" || s == "Empty" || s == "Looking…" { 0.4 } else { 0.9 }), Al::Rt);
            if resp.clicked && !busy {
                if on { self.ticked.retain(|t| *t != c.id) } else { self.ticked.push(c.id) }
            }
        }
        ui.scroll_end(id, l, tot);
        // ---- the sum, and the button
        let f = r(v.x, v.bottom() - foot, v.w, foot);
        ui.c.rect(f, th.toolbar);
        ui.c.rect(r(f.x, f.y, f.w, 0.7), th.sep);
        let sum: u64 = self.ticked.iter().filter_map(|t| sizes.get(t)).map(|s| s.0).sum();
        let said = round.said.lock().unwrap().clone();
        let n = if busy { round.done.load(std::sync::atomic::Ordering::Relaxed) } else { sum };
        ui.c.text(r(f.x + 40., f.y + 14., 400., 30.), &size_str(n), F(24., SEMI), th.text, Al::L);
        ui.c.text(r(f.x + 40., f.y + 46., f.w - 300., 18.), &if busy { "freed so far".to_string() } else if said.is_empty() { "can be freed".to_string() } else { format!("can be freed. Last time: {said}") }, F(12., REG), th.text2, Al::L);
        let b = r(f.right() - 190., f.cy() - 16., 150., 32.);
        let ready = !busy && (sum > 0 || self.ticked.contains(&"bin") && ui.cx.sys.trash > 0);
        if ui.button(hid("spgo", 0), b, if busy { "Cleaning…" } else { "Clean Up" }, ready) && ready {
            let mut why = "This can't be undone, and nothing of yours is in it. Files that are in use stay.".to_string();
            if self.ticked.contains(&"bin") {
                why = format!("Everything in the {} is deleted for good, along with the caches you ticked.", th.app_name("trash"))
            }
            if self.ticked.contains(&"oldwin") {
                why += " You won't be able to go back to the previous Windows."
            }
            ui.cx.send(Cmd::Show(Popup::Alert(format!("Free {}?", if sum > 0 { size_str(sum) } else { "some room".into() }), why, "Clean Up".into(), Box::new(Cmd::Clean(self.ticked.clone())))))
        }
    }
}
fn ui_box(c: &mut Canvas, b: R, rad: f32, fill: Col, line: Col) {
    c.rr(b, rad, fill);
    c.stroke(b, rad, 0.7, line)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_system_is_safe_from_the_bin() {
        if crate::plat::mac() {
            for p in ["/", "/System", "/System/Library/Fonts", "/Users", "/Users/alex", "/Applications", "/Library/Fonts", "/private/var", "/usr/bin", "/Volumes/Backup"] {
                assert!(needed(Path::new(p)), "{p}")
            }
            for p in ["/Users/alex/Movies/a.mov", "/Users/alex/Downloads", "/Applications/Old.app", "/Volumes/Backup/Games"] {
                assert!(!needed(Path::new(p)), "{p}")
            }
            return;
        }
        for p in ["C:\\", "C:\\Windows", "C:\\Users", "C:\\Users\\Alex", "C:\\Program Files", "C:\\pagefile.sys", "D:\\"] {
            assert!(needed(Path::new(p)), "{p}")
        }
        for p in ["C:\\Users\\Alex\\Videos\\a.mp4", "D:\\Games", "C:\\Program Files\\Old App", "C:\\Users\\Alex\\Downloads"] {
            assert!(!needed(Path::new(p)), "{p}")
        }
    }
}
