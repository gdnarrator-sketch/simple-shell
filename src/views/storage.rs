//! Settings > General > Storage: what fills the disk, what to do about it, and each kind on its own.
use super::*;
use crate::plat::size_str;

/// Kinds in the order of the page, with their color in the bar and their drawing: a filled one on gray, or an app's.
const KINDS: &[(&str, u32, &str)] = &[
    ("Applications", 0xef4a45, "t-grid"), ("Developer", 0xf6c344, "t-hammer"), ("Documents", 0xf19a37, "t-doc"), ("Games", 0xa357d7, "t-pad"), ("Simple Drive", 0x3c9bff, ""), ("Mail", 0x2f7bff, "*mail"), ("iSender", 0x5fc163, "*isender"),
    ("Movies", 0x6f56e8, "t-film"), ("Music", 0xfa4d6a, "*music"), ("Photos", 0x31b5a9, "*photos"), ("Trash", 0xa9a9ad, "t-trash"), ("System Data", 0x7b7b7e, "t-gear"), ("Windows", 0x969699, "t-window"),
];
fn tile(ui: &mut Ui, s: &str, t: R) {
    let (dark, st) = (ui.cx.th.dark, ui.cx.cfg.icon_style);
    if let Some(k) = s.strip_prefix('*') { return ui.cx.icons.app(ui.c, k, k, "", t.inset(-t.w * 0.04), 1., st, dark) }
    let k = t.w * 0.235;
    ui.c.shadow(t, k, 1.6, 0.6, Col::BLACK.a(0.22));
    if s.is_empty() {
        ui.c.rr(t, k, Col::WHITE);
        ui.c.sym_w("t-cloud", t.cx(), t.cy(), t.w * 0.80, rgb(0x2f95f5), 2.);
    } else {
        ui.c.rr_grad(t, k, rgb(0xa6a6ab), rgb(0x85858b), false);
        ui.c.sym_w(s, t.cx(), t.cy(), t.w * 0.62, Col::WHITE, 2.)
    }
}
impl Settings {
    pub(super) fn storage(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = form(ui);
        if !self.weighed {
            self.weighed = true;
            ui.cx.send(Cmd::App("kinds".into(), String::new()))
        }
        let d = ui.cx.sys.drives.clone();
        let kinds = ui.cx.sys.kinds.clone();
        let done = ui.cx.sys.weighed;
        for (i, d) in d.iter().enumerate() {
            let used = d.total.saturating_sub(d.free);
            // the first disk has its kinds, once they are known
            let l: Vec<(&str, u32, u64)> = if i > 0 { vec![] } else { KINDS.iter().filter_map(|k| kinds.iter().find(|x| x.0 == k.0).map(|x| (k.0, k.1, x.1))).filter(|k| k.2 > 0).collect() };
            let known: u64 = l.iter().map(|k| k.2).sum::<u64>().min(used);
            // the largest get a word under the bar, in the order of the bar
            let mut big: Vec<_> = l.iter().filter(|k| k.2 as f64 > d.total as f64 * 0.001).collect();
            let mut by: Vec<u64> = big.iter().map(|k| k.2).collect();
            by.sort_unstable_by(|a, b| b.cmp(a));
            if by.len() > 6 { let least = by[5]; big.retain(|k| k.2 >= least); big.truncate(6) }
            let g = f.group(ui, &[if i == 0 { 88. } else { 66. }])[0];
            let nm = if d.root.starts_with('/') { d.name.clone() } else { format!("{} ({})", d.name, d.root.trim_end_matches('\\')) };
            ui.c.text(r(g.x, g.y + 11., g.w * 0.6, 20.), &nm, F(13.5, REG), th.text, Al::L);
            let t = format!("{} of {} used", size_str(used).replace(".00 ", " "), size_str(d.total).replace(".00 ", " "));
            ui.c.text(r(g.x, g.y + 11., g.w, 20.), &t, F(13., REG), th.text2, Al::Rt);
            let b = r(g.x, g.y + 39., g.w, if i == 0 { 21. } else { 14. });
            ui.c.rr(b, 3.5, if th.dark { th.text.a(0.16) } else { rgb(0xd4d4d5) });
            let one = b.w / d.total.max(1) as f32;
            // every part keeps at least a sliver, and the bar ends where the disk is full
            let end = b.x + (used as f32 * one).max(4.);
            ui.c.push(r(b.x, b.y, end - b.x, b.h), 3.5);
            if l.is_empty() || !done { ui.c.rect(r(b.x, b.y, end - b.x, b.h), if th.dark { rgb(0x6b6b70) } else { rgb(0x9b9b9f) }); }
            let mut x = b.x;
            for (_, col, n) in l.iter().filter(|k| k.2 as f64 > d.total as f64 * 0.001) {
                let w = (*n as f32 * one * if known > 0 && done { used as f32 / l.iter().map(|k| k.2).sum::<u64>().max(1) as f32 } else { 1. }).max(1.4);
                ui.c.rect(r(x, b.y, w - 0.8, b.h), rgb(*col));
                ui.c.rect(r(x + w - 0.8, b.y, 0.8, b.h), if th.dark { rgb(0x2a2a2d) } else { Col::WHITE });
                x += w
            }
            ui.c.pop();
            let left = r(end, b.y, b.right() - end, b.h);
            if i == 0 && left.w > 70. { ui.c.text(left, &size_str(d.free), F(11.5, MED), th.text, Al::C); }
            if i > 0 { continue }
            let mut x = g.x;
            let fnt = F(11.3, REG);
            if !done && big.is_empty() { ui.c.text(r(g.x, g.y + 65., g.w, 16.), "Looking at what is on this disk…", fnt, th.text2, Al::L); ui.m.blink = true }
            for (n, col, _) in big {
                let w = measure(n, fnt);
                if x + 13. + w > g.right() { break }
                ui.c.circle(x + 4., g.y + 73., 4., rgb(*col));
                ui.c.text(r(x + 12.5, g.y + 65., w + 6., 16.), n, fnt, th.text2, Al::L);
                x += w + 24.
            }
        }
        f.y -= 4.;
        f.head(ui, "Recommendations");
        let on = ui.cx.cfg.drive.on;
        let l = [
            ("", "Store in Simple Drive", if on { "Your files in Simple Drive are the same on all your PCs. Move documents and photos there, and they come along." } else { "Keep documents, photos and other files the same on all your PCs, with nobody in between who could read them." }, if on { "Open…" } else { "Store in Simple Drive…" }),
            ("*space", "Optimize Storage", "Save space by removing temporary files, caches, and what updates left behind.", "Optimize…"),
            ("t-trash", "Empty Trash automatically", "Save space by automatically erasing items that have been in the Trash for more than 30 days.", if c.trash_days > 0 { "Turn Off" } else { "Turn On…" }),
        ];
        let bw = |b: &str| (measure(b, F(13., REG)) + 24.).max(64.);
        let lines = |w: f32, t: &str, b: &str| wrap(t, F(11.4, REG), w - 38. - bw(b) - 26., 5).len() as f32;
        let hs: Vec<f32> = l.iter().map(|k| 38. + 14.2 * lines(f.w - 20., k.2, k.3)).collect();
        let g = f.tall(ui, &hs);
        for (i, (q, (s, t, sub, b))) in g.iter().zip(l).enumerate() {
            tile(ui, s, r(q.x + 0.5, q.y + 11.5, 26., 26.));
            ui.c.text(r(q.x + 38., q.y + 9., q.w - 38. - bw(b), 18.), t, F(13., REG), th.text, Al::L);
            ui.c.para(r(q.x + 38., q.y + 27., q.w - 38. - bw(b) - 26., 14.2), sub, F(11.4, REG), th.text2, 14.2, 5, Al::L);
            if ui.button(hid("st-do", i), r(q.right() - bw(b), q.y + 7.5, bw(b), 24.), b, false) {
                match i {
                    0 => self.show("Simple Drive"),
                    1 => ui.cx.send(Cmd::App("space".into(), "clean".into())),
                    _ if c.trash_days > 0 => { c.trash_days = 0 }
                    _ => ui.cx.send(Cmd::Show(Popup::Alert("Erase items in the Trash after 30 days?".into(), "What has been in the Trash for longer than 30 days is erased now, and from then on by itself. This can't be undone.".into(), "Turn On".into(), Box::new(Cmd::App("trash-days".into(), "30".into()))))),
                }
            }
        }
        let l: Vec<_> = KINDS.iter().filter(|k| k.0 != "Simple Drive" || on).filter(|k| !matches!(k.0, "Games" | "Developer") || !done || kinds.iter().any(|x| x.0 == k.0 && x.1 > 0)).collect();
        let g = f.tall(ui, &vec![43.; l.len()]);
        for (i, (q, (n, _, s))) in g.iter().zip(l).enumerate() {
            tile(ui, s, R::center(q.x + 10., q.cy(), 20., 20.));
            ui.c.text(r(q.x + 30., q.y, q.w * 0.5, q.h), n, F(13., REG), th.text, Al::L);
            let v = kinds.iter().find(|x| x.0 == *n).map(|x| if x.1 == 0 { "Zero KB".into() } else { size_str(x.1) });
            ui.c.text(r(q.x, q.y, q.w - 30., q.h), &v.unwrap_or("Counting…".into()), F(13., REG), th.text2, Al::Rt);
            if *n == "System Data" { continue }
            let b = R::center(q.right() - 10., q.cy(), 20., 20.);
            let o = ui.click(hid("st-i", i), b);
            ui.c.sym_w("info", b.cx(), b.cy(), 17., if o.hover { th.text } else { th.text2 }, 1.7);
            if o.clicked { ui.cx.send(Cmd::App("kind".into(), n.to_string())) }
        }
        let g = f.group(ui, &[46.]);
        if act(ui, g[0], "Disk Map", "See what fills a disk, and the largest files on it", "Open") { ui.cx.send(Cmd::App("space".into(), String::new())) }
    }
}
