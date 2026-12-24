//! The page of Simple Shell Defender in Settings.
use super::*;

impl Settings {
    pub(super) fn security(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        let th = ui.cx.th.clone();
        if crate::plat::mac() {
            self.hero(ui, f, "Simple Shell Defender is part of the Windows version. Your Mac is looked after by XProtect and Gatekeeper.");
            return;
        }
        let s = ui.cx.sys.shield.clone();
        // ---- how things stand
        let av = s.antivirus;
        let (col, t, b) = if !c.guard_on {
            (rgb(0x8e8e93), "Simple Shell Defender is off", "Windows' own antivirus still protects your PC".to_string())
        } else if av == Some(false) {
            (rgb(0xff9f0a), "Turn your antivirus back on", "Simple Shell Defender helps it, but can't replace it".into())
        } else {
            (rgb(0x30b45a), "Your PC is looked after", match s.checked {
                0 => "Works together with Windows' own antivirus".into(),
                1 => "1 file checked so far, together with Windows' own antivirus".to_string(),
                n => format!("{} files checked so far, together with Windows' own antivirus", crate::plat::count(n)),
            })
        };
        let g = f.group(ui, &[84.])[0];
        let i = R::center(g.x + 30., g.cy(), 48., 48.);
        ui.c.rr_grad(i, 13f32.min(th.ctl_r + 4.), col.mix(Col::WHITE, 0.2), col, false);
        ui.c.sym_w(if c.guard_on && av != Some(false) { "shield-check" } else { "shield" }, i.cx(), i.cy(), 27., Col::WHITE, 2.);
        ui.c.text(r(g.x + 68., g.cy() - 21., g.w - 190., 21.), t, F(15.5, SEMI), th.text, Al::L);
        ui.c.para(r(g.x + 68., g.cy() + 1., g.w - 190., 16.), &b, F(12., REG), th.text2, 15., 2, Al::L);
        let going = s.scan.is_some();
        if ui.button(hid("shscan", 0), r(g.right() - 108., g.cy() - 14., 108., 28.), if going { "Stop" } else { "Check Now" }, !going) {
            ui.cx.send(Cmd::Guard(if going { Guard::StopScan } else { Guard::Scan(vec![]) }))
        }
        if let Some((n, p)) = &s.scan {
            let g = f.group(ui, &[40.])[0];
            ui.c.text(r(g.x, g.y, 150., g.h), &format!("{} checked", crate::plat::count(*n as u64)), F(12.5, SEMI), th.text, Al::L);
            ui.c.text(r(g.x + 130., g.y, g.w - 130., g.h), p, F(12., REG), th.text2, Al::Rt);
        } else if !s.last.is_empty() {
            let g = f.group(ui, &[40.])[0];
            ui.c.text(g, &s.last, F(12.5, REG), th.text2, Al::L);
        }
        // ---- waiting for a decision
        if !s.open.is_empty() {
            f.head(ui, "Needs your decision");
            let l = &s.open[..s.open.len().min(20)];
            for (q, d) in f.group(ui, &vec![62.; l.len()]).into_iter().zip(l) {
                ui.c.text(r(q.x, q.y + 9., q.w - 176., 17.), &d.name, F(13., SEMI), th.text, Al::L);
                ui.c.text(r(q.x, q.y + 26., q.w - 176., 15.), &d.why, F(11.5, REG), th.text2, Al::L);
                ui.c.text(r(q.x, q.y + 41., q.w - 176., 15.), &d.path, F(11., REG), th.text2, Al::L);
                if ui.button(hid(&d.path, 93), r(q.right() - 170., q.cy() - 12., 94., 24.), if d.changed { "Repair" } else { "Quarantine" }, true) {
                    ui.cx.send(Cmd::Guard(if d.changed { Guard::Cure(d.path.clone()) } else { Guard::Box(d.path.clone()) }))
                }
                if ui.button(hid(&d.path, 94), r(q.right() - 70., q.cy() - 12., 70., 24.), "Keep", false) {
                    ui.cx.send(Cmd::Guard(Guard::Keep(d.sha.clone(), d.name.clone())))
                }
            }
        }
        // ---- what it does
        f.head(ui, "Protection");
        let g = f.group(ui, &[46., 46., 46.]);
        c.guard_on = sw(ui, g[0], "Check new files and programs", "Downloads, and programs before they open", c.guard_on);
        c.guard_startup = sw(ui, g[1], "Ask about new start-up programs", "Tells you when something adds itself", c.guard_startup);
        c.guard_unsigned = sw(ui, g[2], "Ask before opening unsigned downloads", "Once for each program. Harmful ones are always stopped", c.guard_unsigned);
        // ---- opened apps
        f.head(ui, "Opened apps");
        let g = f.group(ui, &vec![46.; 1 + s.trusted.len().min(20)]);
        c.guard_apps = sw(ui, g[0], "Keep opened apps out of Windows", "No administrator rights unless you say so", c.guard_apps);
        for (q, t) in g[1..].iter().zip(&s.trusted) {
            lab(ui, *q, t.rsplit('\\').next().unwrap_or(t), "Opens without a question");
            if ui.button(hid(t, 95), r(q.right() - 84., q.cy() - 12., 84., 24.), "Ask Again", false) {
                ui.cx.send(Cmd::Guard(Guard::Distrust(t.clone())))
            }
        }
        f.head(ui, "Installed apps");
        let g = f.group(ui, &[58.])[0];
        if act(ui, g, "Look for anything added to your apps", "Takes it out and keeps the app and its settings", "Check Apps") && !going {
            ui.cx.send(Cmd::Guard(Guard::ScanApps))
        }
        // ---- quarantine
        f.head(ui, "Quarantine");
        if s.boxed.is_empty() {
            let g = f.group(ui, &[40.])[0];
            ui.c.text(g, "Nothing is in quarantine", F(13., REG), th.text2, Al::L);
        } else {
            let l = &s.boxed[..s.boxed.len().min(30)];
            for (q, b) in f.group(ui, &vec![62.; l.len()]).into_iter().zip(l) {
                ui.c.text(r(q.x, q.y + 9., q.w - 176., 17.), &b.name, F(13., SEMI), th.text, Al::L);
                ui.c.text(r(q.x, q.y + 26., q.w - 176., 15.), &b.why.join(". "), F(11.5, REG), th.text2, Al::L);
                ui.c.text(r(q.x, q.y + 41., q.w - 176., 15.), &format!("{}  ·  {}", b.when, crate::plat::size_str(b.size)), F(11., REG), th.text2, Al::L);
                if ui.button(hid(&b.id, 91), r(q.right() - 170., q.cy() - 12., 84., 24.), "Bring Back", false) {
                    ui.cx.send(Cmd::Show(Popup::Alert(format!("Bring back “{}”?", b.name), format!("It was put away because: {}. Only do this if you're sure it's safe. It won't be asked about again.", b.why.join(". ")), "Bring Back".into(), Box::new(Cmd::Guard(Guard::Restore(b.id.clone()))))))
                }
                if ui.button(hid(&b.id, 92), r(q.right() - 80., q.cy() - 12., 80., 24.), "Delete", false) {
                    ui.cx.send(Cmd::Show(Popup::Alert(format!("Delete “{}” for good?", b.name), "You can't undo this.".into(), "Delete".into(), Box::new(Cmd::Guard(Guard::Delete(b.id.clone()))))))
                }
            }
        }
        // ---- second opinion
        f.head(ui, "Second opinion from VirusTotal");
        let g = f.group(ui, &[46., 46.]);
        let on = sw(ui, g[0], "Ask about new programs", if s.key { "Sends a program's fingerprint, never the program. Up to 4 a minute" } else { "Needs your own free key from virustotal.com" }, c.guard_online && s.key);
        if s.key {
            c.guard_online = on
        }
        lab(ui, g[1], "Your key", if s.key { "Stored, locked to your Windows account" } else if s.key_note.is_empty() { "Free keys are for private use" } else { &s.key_note });
        if s.key {
            if ui.button(hid("vtkey", 0), r(g[1].right() - 84., g[1].cy() - 12., 84., 24.), "Remove", false) {
                c.guard_online = false;
                ui.cx.send(Cmd::Guard(Guard::Key(String::new())))
            }
        } else {
            let q = r(g[1].right() - 210., g[1].cy() - 14., 146., 28.);
            ui.c.rr(q, th.ctl_r.min(7.), th.ctl);
            ui.field(hid("vtk", 0), q, &mut self.key, "Key", F(12.5, REG), true);
            if ui.button(hid("vtkey", 1), r(g[1].right() - 56., g[1].cy() - 12., 56., 24.), "Save", !self.key.is_empty()) && !self.key.is_empty() {
                ui.cx.send(Cmd::Guard(Guard::Key(std::mem::take(&mut self.key))));
                c.guard_online = true
            }
        }
        // ---- Windows' side
        f.head(ui, "Windows' own protection");
        let g = f.group(ui, &[46., 46.]);
        let w = |v: Option<bool>| match v {
            Some(true) => "On",
            Some(false) => "Needs your attention",
            None => "Open to see how it's doing",
        };
        win_link(ui, g[0], "Antivirus", w(av), "windowsdefender://threat");
        win_link(ui, g[1], "Firewall", w(s.firewall), "windowsdefender://network");
        // ---- history
        if !s.log.is_empty() {
            f.head(ui, "What happened");
            let l = &s.log[..s.log.len().min(12)];
            for (q, (a, b)) in f.group(ui, &vec![32.; l.len()]).into_iter().zip(l) {
                ui.c.text(r(q.x, q.y, q.w - 120., q.h), b, F(12.5, REG), th.text, Al::L);
                ui.c.text(q, a, F(11.5, REG), th.text2, Al::Rt);
            }
        }
        f.head(ui, "Good to know");
        f.y += ui.c.para(r(f.x, f.y, f.w, 18.), "Simple Shell Defender looks for disguised files, commands that destroy backups or switch off protection, and programs that collect passwords. No antivirus catches everything, so keep Windows' own switched on, and keep a backup.", F(12.5, REG), th.text2, 18., 5, Al::L) + 10.;
    }
}
