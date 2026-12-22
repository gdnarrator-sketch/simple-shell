//! System Monitor: processes and live resource graphs, in place of Task Manager.
use super::window;
use crate::gfx::*;
use crate::plat::size_str;
use crate::sys::*;
use crate::ui::*;

#[derive(Clone, Copy, PartialEq)]
enum By {
    Name,
    Cpu,
    Mem,
    Threads,
    Pid,
}
pub struct Sysmon {
    tab: usize,
    by: By,
    down: bool,
    q: String,
    sel: Option<u32>,
}
impl Default for Sysmon {
    fn default() -> Self {
        Sysmon { tab: 0, by: By::Cpu, down: true, q: String::new(), sel: None }
    }
}
fn graph(ui: &mut Ui, q: R, v: &[f32], col: Col) {
    let th = ui.cx.th.clone();
    ui.c.rr(q, 6f32.min(th.ctl_r), if th.dark { Col::BLACK.a(0.35) } else { Col::BLACK.a(0.04) });
    for i in 1..4 {
        ui.c.rect(r(q.x, q.y + q.h * i as f32 / 4., q.w, 0.6), th.text.a(0.08));
        ui.c.rect(r(q.x + q.w * i as f32 / 4., q.y, 0.6, q.h), th.text.a(0.08));
    }
    let n = 60;
    let pts: Vec<_> = v.iter().rev().take(n).enumerate().map(|(i, v)| (q.right() - i as f32 * q.w / (n - 1) as f32, q.bottom() - 1. - v.clamp(0., 1.) * (q.h - 4.))).collect();
    if pts.len() > 1 {
        ui.clip_push(q);
        let mut f = pts.clone();
        f.push((pts.last().unwrap().0, q.bottom()));
        f.push((q.right(), q.bottom()));
        ui.c.poly(&f, col.a(0.20));
        ui.c.line(&pts, 1.8, col);
        ui.clip_pop();
    }
    ui.c.stroke(q, 6f32.min(th.ctl_r), 0.8, th.text.a(0.14));
}
impl Sysmon {
    pub const SIZE: (f32, f32) = (820., 560.);
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let q = window::begin(ui, w, h, ui.i.focused, th.win);
        let tb = r(q.x, q.y, q.w, 52.);
        ui.c.rect(tb, th.toolbar);
        ui.c.rect(r(q.x, tb.bottom() - 0.7, q.w, 0.7), th.sep);
        let (lr, rr) = ui.button_room(true);
        ui.c.text(r(q.x + lr + if lr == 0. { 18. } else { 4. }, q.y, 170., 52.), "System Monitor", F(15., BOLD), th.text, Al::L);
        if let Some(i) = ui.segmented(hid("smt", 0), r(q.cx() - 120., q.y + 12., 240., 28.), &["Processes", "Resources"], self.tab, false) {
            self.tab = i
        }
        let body = r(q.x, tb.bottom(), q.w, q.h - 52.);
        if self.tab == 0 {
            let f = r(q.right() - rr - 172., q.y + 12., 158., 28.);
            ui.field(hid("smq", 0), f, &mut self.q, "Search", F(13., REG), false);
            self.processes(ui, body)
        } else {
            self.resources(ui, body)
        }
        let out = ui.buttons(q, q.y + if rr > 0. { 16. } else { 26. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.i.pressed && ui.m.active == 0 && tb.has(ui.i.mouse) {
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
    fn processes(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let foot = 112.;
        let q = self.q.to_lowercase();
        let mut p: Vec<Proc> = ui.cx.sys.procs.iter().filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q)).cloned().collect();
        match self.by {
            By::Name => p.sort_by(|a, b| b.name.to_lowercase().cmp(&a.name.to_lowercase())),
            By::Cpu => p.sort_by(|a, b| a.cpu.total_cmp(&b.cpu).then(a.mem.cmp(&b.mem))),
            By::Mem => p.sort_by_key(|a| a.mem),
            By::Threads => p.sort_by_key(|a| a.threads),
            By::Pid => p.sort_by_key(|a| a.pid),
        }
        if self.down {
            p.reverse()
        }
        let cols = [("Process Name", By::Name, v.x + 40.), ("% CPU", By::Cpu, v.right() - 392.), ("Memory", By::Mem, v.right() - 296.), ("Threads", By::Threads, v.right() - 186.), ("PID", By::Pid, v.right() - 94.)];
        for (n, b, x) in cols {
            let c = r(x - 6., v.y, 86., 28.);
            let on = self.by == b;
            ui.c.text(r(x, v.y, 110., 28.), n, F(11.5, if on { SEMI } else { MED }), if on { th.text } else { th.text2 }, Al::L);
            if on {
                ui.c.sym_w(if self.down { "chevron-down" } else { "chevron-up" }, x + measure(n, F(11.5, SEMI)) + 11., v.y + 14., 11., th.text2, 2.8)
            }
            if ui.click(hid(n, 1), c).clicked {
                self.down = if on { !self.down } else { true };
                self.by = b
            }
        }
        ui.c.rect(r(v.x, v.y + 28., v.w, 0.7), th.sep);
        let l = r(v.x, v.y + 29., v.w, v.h - 29. - foot);
        let rh = 25.;
        let tot = p.len() as f32 * rh + 6.;
        let id = hid("sml", 0);
        let off = ui.scroll_begin(id, l, tot);
        let a = (off / rh) as usize;
        for (i, x) in p.iter().enumerate().skip(a).take((l.h / rh) as usize + 2) {
            let b = r(l.x + 8., l.y + 3. + i as f32 * rh - off, l.w - 16., rh);
            let resp = ui.click(hid("smr", x.pid as usize), b);
            let on = self.sel == Some(x.pid);
            if on {
                ui.c.rr(b, th.item_r.min(6.), th.accent)
            } else if i % 2 == 1 {
                ui.c.rr(b, th.item_r.min(6.), th.text.a(0.035))
            }
            let ink = if on { Col::WHITE } else { th.text };
            let ic = R::center(b.x + 17., b.cy(), 19., 19.);
            match ui.cx.icons.raw(&x.exe).filter(|_| !x.exe.is_empty()) {
                Some(p) => ui.c.image(&p, ic, 1.),
                None => ui.c.sym_w("cpu", ic.cx(), ic.cy(), 14., ink.a(0.5), 1.8),
            }
            let f = F(12.8, REG);
            ui.c.text(r(cols[0].2, b.y, cols[1].2 - cols[0].2 - 12., rh), &x.name, f, ink, Al::L);
            ui.c.text(r(cols[1].2, b.y, 80., rh), &format!("{:.1}", x.cpu), f, if !on && x.cpu > 50. { rgb(0xe8503a) } else { ink }, Al::L);
            ui.c.text(r(cols[2].2, b.y, 100., rh), &size_str(x.mem), f, ink, Al::L);
            ui.c.text(r(cols[3].2, b.y, 80., rh), &x.threads.to_string(), f, ink, Al::L);
            ui.c.text(r(cols[4].2, b.y, 80., rh), &x.pid.to_string(), f, ink.a(0.7), Al::L);
            if resp.down {
                self.sel = Some(x.pid)
            }
        }
        if p.is_empty() {
            ui.c.text(l, if q.is_empty() { "Reading processes…" } else { "No matching processes" }, F(14., MED), th.text3, Al::C);
        }
        ui.scroll_end(id, l, tot);
        // ---- footer: quit buttons and a glance at the machine
        let y = v.bottom() - foot;
        ui.c.rect(r(v.x, y, v.w, foot), th.toolbar);
        ui.c.rect(r(v.x, y, v.w, 0.7), th.sep);
        let s = self.sel.and_then(|id| ui.cx.sys.procs.iter().find(|p| p.pid == id).cloned());
        let name = s.as_ref().map(|p| p.name.clone()).unwrap_or("Select a process".into());
        ui.c.text(r(v.x + 18., y + 12., 210., 18.), &name, F(13., SEMI), if s.is_some() { th.text } else { th.text3 }, Al::L);
        for (i, t) in ["Quit", "Force Quit"].iter().enumerate() {
            if ui.button(hid(t, 2), r(v.x + 18. + i as f32 * 98., y + 42., 90., 26.), t, false) {
                if let Some(p) = &s {
                    let c = Cmd::Kill(p.pid, i == 1);
                    ui.cx.send(if i == 0 { c } else {
                        Cmd::Show(Popup::Alert(format!("Force “{}” to quit?", p.name), "You will lose any unsaved changes.".into(), "Force Quit".into(), Box::new(c)))
                    })
                }
            }
        }
        ui.c.text(r(v.x + 18., y + 78., 220., 16.), &format!("{} processes", ui.cx.sys.procs.len()), F(11.5, REG), th.text2, Al::L);
        let gw = (v.w - 260. - 30.) / 2.;
        let (ch, mh) = (ui.cx.sys.cpu_hist.clone(), ui.cx.sys.mem_hist.clone());
        for (i, (n, h, now, c)) in [("CPU", &ch, ui.cx.sys.cpu, rgb(0x2fb8f0)), ("Memory", &mh, ui.cx.sys.mem, rgb(0x9a6af0))].into_iter().enumerate() {
            let x = v.x + 250. + i as f32 * (gw + 12.);
            ui.c.text(r(x, y + 8., gw, 16.), n, F(11.5, SEMI), th.text2, Al::L);
            ui.c.text(r(x, y + 8., gw, 16.), &format!("{:.0}%", now * 100.), F(11.5, SEMI), th.text, Al::Rt);
            graph(ui, r(x, y + 28., gw, foot - 42.), h, c)
        }
    }
    fn resources(&mut self, ui: &mut Ui, v: R) {
        let th = ui.cx.th.clone();
        let s = ui.cx.sys.clone();
        let gh = (v.h - 190.) / 2.;
        for (i, (n, sub, h, now, c)) in [("Processor", format!("{}  ·  {} threads", s.host.cpu, s.cores), &s.cpu_hist, s.cpu, rgb(0x2fb8f0)), ("Memory", format!("{} installed", s.host.ram), &s.mem_hist, s.mem, rgb(0x9a6af0))].into_iter().enumerate() {
            let y = v.y + 12. + i as f32 * (gh + 40.);
            ui.c.text(r(v.x + 20., y, 110., 20.), n, F(14., SEMI), th.text, Al::L);
            ui.c.text(r(v.x + 120., y, v.w - 220., 20.), &sub, F(12., REG), th.text2, Al::L);
            ui.c.text(r(v.x + 20., y, v.w - 40., 20.), &format!("{:.0}%", now * 100.), F(16., SEMI), c, Al::Rt);
            graph(ui, r(v.x + 20., y + 26., v.w - 40., gh), h, c);
        }
        let y = v.bottom() - 92.;
        ui.c.text(r(v.x + 20., y, 200., 20.), "Storage", F(14., SEMI), th.text, Al::L);
        let n = s.drives.len().clamp(1, 4);
        let w = (v.w - 40. - (n - 1) as f32 * 14.) / n as f32;
        for (i, d) in s.drives.iter().take(4).enumerate() {
            let x = v.x + 20. + i as f32 * (w + 14.);
            let u = 1. - d.free as f32 / d.total.max(1) as f32;
            ui.c.text(r(x, y + 24., w, 16.), &format!("{} ({})", d.name, d.root.trim_end_matches('\\')), F(12., MED), th.text, Al::L);
            ui.c.rr(r(x, y + 45., w, 9.), 4f32.min(th.ctl_r), th.ctl);
            ui.c.rr(r(x, y + 45., (w * u).max(5.), 9.), 4f32.min(th.ctl_r), if u > 0.9 { rgb(0xe8503a) } else { rgb(0xf0a030) });
            ui.c.text(r(x, y + 59., w, 16.), &format!("{} free of {}", size_str(d.free), size_str(d.total)), F(11.5, REG), th.text2, Al::L);
        }
    }
}
