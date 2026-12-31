//! Settings > Simple Drive: setting it up, how it stands, and leaving it.
use super::*;
use crate::drive::{Phase, Setup};
use crate::plat::size_str;

/// What is typed while it is being set up. The password goes to Windows' vault and nowhere else.
#[derive(Default)]
pub struct Form2 {
    set: Setup,
    word: String,
    code: String,
    /// It runs on another PC already
    joins: bool,
}
const KINDS: [(&str, &str, &str); 4] = [
    ("peer", "Directly between your PCs", "Free, and nothing in between. They bring each other up to date whenever two of them are on in the same network."),
    ("folder", "A disk or network folder", "A USB disk you carry along, or a drive in your home network. Free, and nothing leaves the house."),
    ("dav", "Nextcloud or WebDAV", "Your own cloud, or one of the many providers that offer WebDAV."),
    ("s3", "Online storage (S3)", "Backblaze B2, Cloudflare R2, Hetzner, Wasabi and others. You pay them for what you use; several have some space for free."),
];
impl Settings {
    pub(super) fn drive(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let ask = |ui: &mut Ui, s: String| ui.cx.send(Cmd::App("drive".into(), s));
        if c.drive.on { return self.driving(ui, f, c) }
        self.hero(ui, f, "One folder that is the same on all your PCs. It is off until you turn it on here, and it will never ask you to.");
        let th = form(ui);
        // ---- what it does and doesn't
        let l = [("folder-check", "Desktop, Documents and Pictures stay where they are"), ("hard-drive", "Every file is really on this PC, whole, also without internet"), ("history", "Deleted files wait in a bin for 30 days, on every PC"), ("lock", "Files and their names are locked before they leave this PC"), ("hand", "If many files vanish at once, it stops and asks you first"), ("log-out", "Turning it off leaves every file where it is")];
        let g = f.group(ui, &[34.; 6]);
        for (q, (s, t)) in g.iter().zip(l) {
            ui.c.sym_w(s, q.x + 9., q.cy(), 16., th.accent, 2.);
            ui.c.text(r(q.x + 28., q.y, q.w - 28., q.h), t, F(13., REG), th.text, Al::L);
        }
        // ---- where
        // folders picked in Windows' own window come back through the settings
        for (a, b) in [(&mut self.dr.set.root, &c.drive.root), (&mut self.dr.set.at, &c.drive.at)] { if a.is_empty() && !b.is_empty() { *a = b.clone() } }
        self.dr.set.root = c.drive.root.clone();
        let d = &mut self.dr;
        if d.set.kind.is_empty() { d.set.kind = "peer".into() }
        if d.set.kind == "folder" { d.set.at = c.drive.at.clone() }
        f.head(ui, "Where Your Files Are Kept");
        let g = f.group(ui, &[58.; 4]);
        for (q, (k, n, t)) in g.iter().zip(KINDS) {
            let on = d.set.kind == k;
            let p = ui.click(hid(k, 1401), *q);
            let c = (q.x + 9., q.y + 17.);
            ui.c.circle(c.0, c.1, 7.5, if on { th.accent } else { th.ctl_hi });
            ui.c.ring(c.0, c.1, 7.5, 0.8, th.text.a(if on { 0. } else { 0.3 }));
            if on { ui.c.circle(c.0, c.1, 2.8, Col::WHITE) }
            ui.c.text(r(q.x + 28., q.y + 7., q.w - 30., 20.), n, F(13., if on { SEMI } else { REG }), th.text, Al::L);
            ui.c.para(r(q.x + 28., q.y + 26., q.w - 32., 14.), t, F(11., REG), th.text2, 14., 2, Al::L);
            if p.clicked && !on {
                d.set.kind = k.into();
                d.set.at.clear();
                d.word.clear()
            }
        }
        let short = |s: &str, none: &str| if s.is_empty() { none.to_string() } else { fit(s, F(12., REG), 260., true) };
        let line = |ui: &mut Ui, q: R, t: &str, v: &mut String, hint: &str| {
            lab(ui, q, t, "");
            ui.field(hid(t, 1402), r(q.right() - 262., q.cy() - 13., 262., 26.), v, hint, F(12.5, REG), false);
        };
        let secret = |ui: &mut Ui, q: R, t: &str, v: &mut String| {
            lab(ui, q, t, "");
            let b = r(q.right() - 262., q.cy() - 13., 262., 26.);
            let id = hid(t, 1402);
            let on = ui.m.focus == id;
            // dots stand in for what was typed
            if on || v.is_empty() { ui.field(id, b, v, "", F(12.5, REG), false); } else {
                let mut s = "•".repeat(v.chars().count().min(28));
                ui.field(id, b, &mut s, "", F(12.5, REG), false);
            }
        };
        match d.set.kind.as_str() {
            "peer" => {}
            "dav" => {
                let g = f.group(ui, &[40.; 3]);
                line(ui, g[0], "Address", &mut d.set.at, "https://cloud.example/remote.php/dav/files/me/Drive");
                line(ui, g[1], "Name", &mut d.set.user, "");
                secret(ui, g[2], "Password", &mut d.word);
            }
            "s3" => {
                let g = f.group(ui, &[40.; 5]);
                line(ui, g[0], "Endpoint", &mut d.set.at, "s3.us-west-004.backblazeb2.com");
                line(ui, g[1], "Region", &mut d.set.region, "From the endpoint");
                line(ui, g[2], "Bucket", &mut d.set.bucket, "my-simple-drive");
                line(ui, g[3], "Key ID", &mut d.set.user, "");
                secret(ui, g[4], "Key", &mut d.word);
            }
            _ => {
                let g = f.group(ui, &[46.])[0];
                if act(ui, g, "Folder that keeps them", &short(&d.set.at, "On a USB disk or a network drive"), "Choose…") { ask(ui, "at".into()) }
            }
        }
        // ---- this PC
        f.head(ui, "On This PC");
        let g = f.group(ui, if d.joins { &[46., 46., 46.][..] } else { &[46., 46.] });
        if act(ui, g[0], "Folder", &short(&d.set.root, "A new, empty folder called Simple Drive"), "Choose…") { ask(ui, "root".into()) }
        d.joins = sw(ui, g[1], "I use Simple Drive on another PC already", "Then this one joins, with the code from there", d.joins);
        // its row is there from the next picture on
        if let (true, Some(q)) = (d.joins, g.get(2)) { line(ui, *q, "Code", &mut d.code, "ABCDE-FGHJK-…") }
        f.y += 6.;
        let w = 130.;
        let word = if matches!(d.set.kind.as_str(), "folder" | "peer") { String::new() } else { d.word.clone() };
        let lacks = d.set.lacks(&word).or((d.joins && crate::drive::uncode(&d.code).is_none()).then_some("Enter the code from your other PC."));
        if let Some(t) = lacks { ui.c.text(r(f.x, f.y, f.w - w - 14., 28.), t, F(12., REG), th.text2, Al::Rt); }
        if ui.button(hid("drv-on", 0), r(f.x + f.w - w, f.y, w, 28.), "Turn On", lacks.is_none()) && lacks.is_none() {
            ask(ui, format!("on:{}", serde_json::json!({ "set": d.set, "word": word, "code": if d.joins { d.code.trim() } else { "" } })));
            (d.word, d.code) = Default::default()
        }
        f.y += 44.
    }
    fn driving(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = form(ui);
        let s = ui.cx.sys.drive.clone();
        let ask = |ui: &mut Ui, s: &str| ui.cx.send(Cmd::App("drive".into(), s.into()));
        let now = crate::clock::millis() / 1000;
        let ago = |t: i64| match now - t { ..60 => "just now".to_string(), n @ ..3600 => format!("{} min ago", n / 60), n @ ..86400 => format!("{} h ago", n / 3600), n => format!("{} days ago", n / 86400) };
        let (sym, col, t, d) = match &s.phase {
            Phase::Fine if s.alone => ("monitor", th.text2, "Waiting for your other PCs".to_string(), format!("They aren't on, or not in this network. {} files, {} are ready here", s.files, size_str(s.bytes))),
            Phase::Fine => ("circle-check", rgb(0x28a745), "Everything is the same everywhere".to_string(), format!("{} files, {}. Checked {}", s.files, size_str(s.bytes), ago(s.at))),
            Phase::Busy(i, n, p) => ("refresh-cw", th.accent, format!("{} of {}", (i + 1).min(*n), n), p.clone()),
            Phase::Paused => ("pause", th.text2, "Paused".into(), "Nothing is sent or fetched. Your files stay as they are.".into()),
            Phase::Asks(a, b) => ("hand", rgb(0xff9500), format!("{a} of your {b} files are gone"), "Nothing was deleted anywhere else yet. What did you mean?".into()),
            Phase::Lost => ("folder-x", rgb(0xff9500), "The folder isn't there".into(), format!("{} can't be found. Nothing was deleted anywhere. Is the disk connected?", c.drive.root)),
            Phase::Wrong(e) => ("cloud-off", rgb(0xff9500), "It can't go on right now".into(), e.clone()),
            Phase::Off => ("cloud", th.text2, "Starting…".into(), String::new()),
        };
        let asks = matches!(s.phase, Phase::Asks(..));
        let g = f.group(ui, &[if asks { 118. } else { 78. }])[0];
        ui.c.sym_w(sym, g.x + 20., g.y + 38., 30., col, 1.8);
        ui.c.text(r(g.x + 50., g.y + 17., g.w - 60., 20.), &fit(&t, F(14.5, SEMI), g.w - 60., true), F(14.5, SEMI), th.text, Al::L);
        ui.c.para(r(g.x + 50., g.y + 38., g.w - 60., 15.), &d, F(12., REG), th.text2, 15., 2, Al::L);
        if asks {
            if ui.button(hid("drv-back", 0), r(g.right() - 292., g.y + 80., 142., 26.), "Bring Them Back", true) { ask(ui, "back") }
            if ui.button(hid("drv-sure", 0), r(g.right() - 142., g.y + 80., 142., 26.), "Yes, Delete Them", false) { ask(ui, "sure") }
        }
        let g = f.group(ui, &[46., 46., 40.]);
        if act(ui, g[0], "Folder", &fit(&c.drive.root, F(11.5, REG), 300., true), "Open") { ask(ui, "open") }
        if act(ui, g[1], "Bin", &match s.binned { 0 => "Empty. Deleted files wait here for 30 days".to_string(), 1 => "One file, kept for 30 days".into(), n => format!("{n} files, kept for 30 days") }, "Open") { ask(ui, "bin") }
        lab(ui, g[2], "Kept on", "");
        val(ui, g[2], &fit(if c.drive.kind == "peer" { "Your PCs, nothing in between" } else { &c.drive.at }, F(13., REG), g[2].w * 0.6, true));
        if !s.both.is_empty() {
            f.head(ui, "Changed in Two Places");
            let l: Vec<_> = s.both.iter().rev().take(5).collect();
            let g = f.group(ui, &vec![34.; l.len()]);
            for (q, n) in g.iter().zip(l) { ui.c.text(*q, &fit(n, F(12.5, REG), q.w, true), F(12.5, REG), th.text, Al::L); }
        }
        f.head(ui, "Your Other PCs");
        let n = s.pcs.len().max(1);
        let g = f.group(ui, &[vec![36.; n], vec![46.]].concat());
        if s.pcs.is_empty() { ui.c.text(g[0], "None yet", F(13., REG), th.text2, Al::L); }
        for (q, p) in g.iter().zip(&s.pcs) {
            ui.c.sym_w("monitor", q.x + 9., q.cy(), 15., th.text2, 2.);
            ui.c.text(r(q.x + 26., q.y, q.w - 30., q.h), p, F(13., REG), th.text, Al::L);
        }
        if act(ui, *g.last().unwrap(), "Add another PC", if c.drive.kind == "peer" { "Choose the same there, and enter this code" } else { "It needs the same storage, and this code" }, "Show Code…") { ask(ui, "code") }
        let g = f.group(ui, &[46., 46.]);
        let p = sw(ui, g[0], "Pause", "Nothing is sent or fetched", c.drive.paused);
        if p != c.drive.paused { ask(ui, "pause") }
        if act(ui, g[1], "Turn off Simple Drive", "Every file stays where it is, on this PC and on the others", "Turn Off…") {
            ui.cx.send(Cmd::Show(Popup::Alert("Turn off Simple Drive on this PC?".into(), "Every file stays in its folder. It just won't be kept the same as on your other PCs. You can turn it on again whenever you like, with your code.".into(), "Turn Off".into(), Box::new(Cmd::App("drive".into(), "off".into())))))
        }
    }
}
