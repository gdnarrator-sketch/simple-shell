//! General as drawn for SimpleOS, and four pages it leads to.
use super::*;

/// Every page's little picture, in the size asked for.
pub(super) fn emblem(ui: &mut Ui, n: &str, t: R) {
    let k = t.w * 0.235;
    let big = t.w > 40.;
    let face = |ui: &mut Ui, a: Col, b: Col| {
        ui.c.shadow(t, k, if big { 4. } else { 1.6 }, if big { 1.4 } else { 0.6 }, Col::BLACK.a(0.24));
        ui.c.rr_grad(t, k, a, b, false)
    };
    let (gray, blue) = ((rgb(0xa6a6ab), rgb(0x85858b)), (rgb(0x2a94ff), rgb(0x0a78fa)));
    let (c, s, z) = match n {
        "General" => (gray, "t-cog", 0.86),
        "About" => (gray, "t-laptop", 0.86),
        "Software Update" => (gray, "t-renew", 0.86),
        "Storage" => (gray, "t-disk", 0.82),
        "Startup Disk" => (gray, "t-startdisk", 0.82),
        "AutoFill & Passwords" => (gray, "t-keydots", 0.84),
        "Date & Time" => (blue, "t-days", 0.80),
        "Language & Region" => (blue, "globe", 0.70),
        "Login Items" => (gray, "t-list", 0.78),
        "Sharing" => (gray, "t-walk", 0.84),
        "Lock Screen" => ((rgb(0x3a3a3e), rgb(0x1c1c1f)), "t-lock", 0.74),
        "Security" => ((rgb(0x5ad878), rgb(0x2fb850)), "t-shield", 0.80),
        "Performance" => ((rgb(0x5ad878), rgb(0x2fb850)), "t-gauge", 0.78),
        "Plugins" => ((rgb(0xffb02e), rgb(0xff8f0a)), "t-puzzle", 0.80),
        "Wayfarer" => ((rgb(0x8577ff), rgb(0x5d4ee6)), "t-compass", 0.84),
        "Simple Drop & Continuity" => {
            face(ui, Col::WHITE, rgb(0xf4f5f8));
            return ui.c.sym_w("t-drop", t.cx(), t.cy(), t.w * 0.86, rgb(0x1b86ff), 2.)
        }
        "SimpleCare & Warranty" => return me::mark(ui, t),
        n => { let p = PANES[pane(n)]; ((rgb(p.2).mix(Col::WHITE, 0.18), rgb(p.2)), p.1, 0.62) }
    };
    face(ui, c.0, c.1);
    ui.c.sym_w(s, t.cx(), t.cy(), t.w * z, Col::WHITE, if big { 1.6 } else { 2. })
}
/// Where the maker of a PC answers questions about its warranty.
fn maker(n: &str) -> Option<(&'static str, &'static str)> {
    const L: [(&str, &str, &str); 14] = [("dell", "Dell", "https://www.dell.com/support"), ("alienware", "Alienware", "https://www.dell.com/support"), ("hewlett", "HP", "https://support.hp.com"), ("hp", "HP", "https://support.hp.com"), ("lenovo", "Lenovo", "https://support.lenovo.com"), ("asus", "ASUS", "https://www.asus.com/support"), ("acer", "Acer", "https://www.acer.com/support"), ("micro-star", "MSI", "https://www.msi.com/support"), ("msi", "MSI", "https://www.msi.com/support"), ("microsoft", "Microsoft", "https://support.microsoft.com"), ("samsung", "Samsung", "https://www.samsung.com/support"), ("gigabyte", "Gigabyte", "https://www.gigabyte.com/Support"), ("razer", "Razer", "https://support.razer.com"), ("framework", "Framework", "https://frame.work/support")];
    let n = n.to_lowercase();
    L.iter().find(|l| n.starts_with(l.0)).map(|l| (l.1, l.2))
}
impl Settings {
    /// General, as it was drawn.
    pub(super) fn overall(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = form(ui);
        let q = f.tall(ui, &[153.])[0];
        emblem(ui, "General", R::center(q.cx(), q.y + 43., 51., 51.));
        ui.c.text(r(q.x, q.y + 76., q.w, 28.), "General", F(21., BOLD), th.text, Al::C);
        ui.c.para(r(q.x - 2., q.y + 105., q.w + 4., 16.8), "Manage your overall setup and preferences for SimpleOS, such as software updates, device language, Simple Drop, and more.", F(12.4, REG), th.text2, 16.8, 2, Al::C);
        const L: [&[&str]; 5] = [
            &["About", "Software Update", "Storage"],
            &["SimpleCare & Warranty", "Simple Drop & Continuity"],
            &["AutoFill & Passwords", "Date & Time", "Language & Region", "Login Items", "Sharing", "Startup Disk"],
            &["Lock Screen", "Security", "Performance", "Plugins", "Wayfarer"],
            &["Little Helpers", "Screenshots & Clipboard", "Backup", "Transfer or Reset"],
        ];
        for l in L {
            let l: Vec<&'static str> = l.iter().copied().filter(|n| !(crate::plat::mac() && matches!(*n, "Security" | "Startup Disk"))).collect();
            let g = f.tall(ui, &vec![46.; l.len()]);
            for (q, n) in g.iter().zip(l) {
                let o = ui.click(hid(n, 790), r(q.x - 8., q.y, q.w + 16., q.h));
                if o.hover { ui.c.rr(r(q.x - 7., q.y + 2., q.w + 14., q.h - 4.), 8f32.min(th.ctl_r.max(2.)), th.text.a(if o.held { 0.08 } else { 0.04 })) }
                emblem(ui, n, R::center(q.x + 13.5, q.cy(), 23.5, 23.5));
                ui.c.text(r(q.x + 37.5, q.y, q.w - 60., q.h), title_of(&th, n), F(13.4, REG), th.text, Al::L);
                if n == "Software Update" && ui.cx.sys.update.state == UpState::Available {
                    ui.c.circle(q.right() - 24., q.cy(), 8.5, rgb(0xff3b30));
                    ui.c.text(R::center(q.right() - 24., q.cy(), 17., 17.), "1", F(10.5, SEMI), Col::WHITE, Al::C);
                }
                ui.c.sym_w("chevron-right", q.right() - 5., q.cy(), 13., th.text3.a(1.3), 2.5);
                if o.clicked { self.show(n) }
            }
        }
        let g = f.group(ui, &[46.])[0];
        if act(ui, g, &crate::plat::os("Return to the Windows desktop"), if crate::plat::mac() { "Brings back the Dock and menu bar" } else { "Restores the taskbar, wallpaper and work area" }, "Quit") { ui.cx.send(Cmd::QuitShell) }
    }
    pub(super) fn care(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        match PANES[self.pane].0 {
            "SimpleCare & Warranty" => {
                self.hero(ui, f, "Help when something is wrong, from SimpleOS and from whoever made this PC. SimpleCare is free and part of SimpleOS.");
                f.head(ui, "SimpleCare");
                let g = f.group(ui, &[46.; 4]);
                if act(ui, g[0], "Check this PC", "Looks for what makes it slow, full or unsafe, and offers to solve it", "Check…") { ui.cx.send(Cmd::Diagnose) }
                if act(ui, g[1], "Look for viruses", "SimpleOS Defender, beside Windows' own", "Open") { self.show("Security") }
                if act(ui, g[2], "Keep a copy of your settings", "In one file, for the day you need it", "Backup…") { self.show("Backup") }
                if act(ui, g[3], "Ask somebody", "The iSender community answers questions about SimpleOS", "Ask…") { ui.cx.send(Cmd::App("isender".into(), "community".into())) }
                f.head(ui, "Warranty");
                let h = ui.cx.sys.host.clone();
                let m = maker(&h.maker);
                let g = f.group(ui, &if m.is_some() { vec![38., 46., 46.] } else { vec![38., 46.] });
                lab(ui, g[0], "This PC", "");
                val(ui, g[0], &match (m.map(|m| m.0).unwrap_or(h.maker.trim()), h.model.as_str()) { ("", "") => "Built by hand".to_string(), (a, b) => format!("{a} {b}").trim().to_string() });
                if act(ui, g[1], "Serial number", "The maker asks for it. SimpleOS sends it nowhere", "Copy") { ui.cx.send(Cmd::App("serial".into(), String::new())) }
                if let Some((n, u)) = m { if act(ui, g[2], &format!("{n} Support"), "How long the warranty lasts, repairs and drivers", "Open Page") { ui.cx.send(Cmd::Uri(u.into())) } }
                let g = f.group(ui, &[46.])[0];
                lab(ui, g, "SimpleOS itself", "Free software without a warranty. Uninstalling it brings Windows back as it was");
            }
            "Simple Drop & Continuity" => self.drop_page(ui, f, c),
            "AutoFill & Passwords" => {
                self.hero(ui, f, "Your passwords, locked away on this PC. Only you can open them, and nobody from SimpleOS will ever ask for one.");
                let g = f.group(ui, &[46., 46.]);
                if act(ui, g[0], "Passwords", "Keeps them, makes strong ones, and shows the codes of two-step sign-in", "Open") { ui.cx.send(Cmd::App("passwords".into(), String::new())) }
                if act(ui, g[1], "Passwords in Wayfarer", "The browser fills in what it knows by itself", "Open Wayfarer") { ui.cx.send(Cmd::WayfarerOpen) }
                let g = f.group(ui, &[40., 40.]);
                win_link(ui, g[0], "Passkeys on this PC", "", "ms-settings:savedpasskeys");
                win_link(ui, g[1], "Face, fingerprint and PIN", "", "ms-settings:signinoptions")
            }
            _ => {
                self.hero(ui, f, "The disk this PC starts from. If there is another system on it, or on a stick, you can choose it at the next start.");
                let th = form(ui);
                let l: Vec<_> = ui.cx.sys.drives.iter().take(1).cloned().collect();
                for d in l {
                    let g = f.group(ui, &[64.])[0];
                    emblem(ui, "Storage", R::center(g.x + 22., g.cy(), 38., 38.));
                    ui.c.text(r(g.x + 54., g.y + 13., g.w - 70., 20.), &format!("{} ({})", d.name, d.root.trim_end_matches('\\')), F(13.4, SEMI), th.text, Al::L);
                    ui.c.text(r(g.x + 54., g.y + 33., g.w - 70., 17.), &format!("Windows {}  ·  {} free", ui.cx.sys.host.os, crate::plat::size_str(d.free)), F(11.8, REG), th.text2, Al::L);
                    ui.c.sym_w("check", g.right() - 10., g.cy(), 15., th.accent, 3.)
                }
                let g = f.group(ui, &[46.])[0];
                if act(ui, g, "Start from something else", "Restarts into Windows' blue menu, where disks and sticks are listed", "Restart…") {
                    ui.cx.send(Cmd::Show(Popup::Alert("Restart to choose a disk?".into(), "Save your work first: every open app is closed. The blue menu that comes up belongs to Windows. Choose “Use a device”, or “Continue” to come back here.".into(), "Restart".into(), Box::new(Cmd::App("boot-choose".into(), String::new())))))
                }
                let g = f.group(ui, &[40.])[0];
                win_link(ui, g, "Recovery options of Windows", "", "ms-settings:recovery")
            }
        }
    }
    fn drop_page(&mut self, ui: &mut Ui, f: &mut Form, c: &mut Config) {
        self.hero(ui, f, "Your things on all your devices, and a quick way to hand something to somebody else.");
        f.head(ui, "Continuity");
        let g = f.group(ui, &[46., 46., 46.]);
        if act(ui, g[0], "Simple Drive", "The same files on all your PCs", "Open") { self.show("Simple Drive") }
        if act(ui, g[1], "Simple Drop", "Hands files to a PC nearby, or to your phone", "Open") { ui.cx.send(Cmd::App("drop".into(), String::new())) }
        c.sync = sw(ui, g[2], "Same look and settings on all your PCs", "Needs a Simple account. Locked with your key", c.sync);
        let g = f.group(ui, &[40.])[0];
        win_link(ui, g, "Phone connected to Windows", "", "ms-settings:mobile-devices")
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn makers() {
        assert_eq!(super::maker("Dell Inc.").unwrap().0, "Dell");
        assert_eq!(super::maker("Micro-Star International Co., Ltd.").unwrap().0, "MSI");
        assert!(super::maker("").is_none() && super::maker("Shuttle").is_none());
    }
}
