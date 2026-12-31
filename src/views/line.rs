//! Settings > Network: where the ping comes from, step by step, and what helps.
use super::*;
use crate::line::{self, How, Report, Way};

/// Short is quick. A quarter of a second fills the row.
fn long(v: f32) -> f32 { ((v.max(0.) + 1.).ln() / 251f32.ln()).clamp(0.015, 1.) }
fn tint(v: f32) -> Col { rgb(if v < 60. { 0x30b158 } else if v < 110. { 0xf5a40c } else { 0xf0483e }) }
fn since(at: i64) -> String {
    let m = (crate::clock::millis() / 1000 - at).max(0) / 60;
    match m { 0 => "just now".into(), 1 => "a minute ago".into(), 2..=59 => format!("{m} minutes ago"), 60..=119 => "an hour ago".into(), 120..=1439 => format!("{} hours ago", m / 60), 1440..=2879 => "yesterday".into(), _ => format!("{} days ago", m / 1440) }
}
impl Settings {
    pub(super) fn connection(&mut self, ui: &mut Ui, f: &mut Form) {
        if crate::plat::mac() { return }
        let th = ui.cx.th.clone();
        let l = ui.cx.sys.line.clone();
        let go = |ui: &mut Ui, w: &str| ui.cx.send(Cmd::App("line".into(), w.into()));
        f.head(ui, "Where Your Ping Comes From");
        let busy = !l.doing.is_empty();
        let q = f.group(ui, &[64.])[0];
        let (t, s) = if busy { (l.doing.clone(), String::new()) } else if !l.wrong.is_empty() { ("The check didn't work".to_string(), l.wrong.clone()) } else if let Some(r) = &l.last { ("Check the connection again".into(), format!("Last checked {}", since(r.at))) } else { ("Check your connection".into(), "Half a minute, up to 500 MB".into()) };
        ui.c.text(r(q.x, q.cy() - if busy { 17. } else { 19. }, q.w - if busy { 100. } else { 174. }, 19.), &t, F(14., SEMI), th.text, Al::L);
        if busy {
            let b = r(q.x, q.cy() + 9., q.w - 110., 5.);
            ui.c.rr(b, 2.5, th.text.a(0.13));
            ui.c.rr(r(b.x, b.y, (b.w * l.part).max(5.), 5.), 2.5, th.accent);
            if ui.button(hid("ln-x", 0), r(q.right() - 84., q.cy() - 13., 84., 26.), "Stop", false) { go(ui, "stop") }
        } else {
            ui.c.text(r(q.x, q.cy() + 1., q.w - 170., 17.), &fit(&s, F(12., REG), q.w - 172., false), F(12., REG), th.text2, Al::L);
            if ui.button(hid("ln-q", 0), r(q.right() - 156., q.cy() - 13., 74., 26.), "Quick", false) { go(ui, "quick") }
            if ui.button(hid("ln-c", 0), r(q.right() - 74., q.cy() - 13., 74., 26.), "Check", true) { go(ui, "check") }
        }
        let Some(rep) = l.last else {
            f.y += 4.;
            f.y += ui.c.para(r(f.x + 10., f.y, f.w - 20., 16.), "“Check” also fills the line for a moment, with Cloudflare's public speed test, because that is when ping often gets bad. “Quick” leaves that out. Best without a game or a download running. Nothing is sent to us.", F(11.5, REG), th.text2, 16., 4, Al::L) + 6.;
            return;
        };
        // ---- what it means
        let w = line::words(&rep);
        let hs: Vec<f32> = w.iter().map(|x| 34. + 16. * wrap(&x.text, F(12., REG), f.w - 56., 8).len() as f32 + 11.).collect();
        for (q, x) in f.tall(ui, &hs).iter().zip(&w) {
            let c = rgb(match x.how { How::Good => 0x30b158, How::Fair => 0xf5a40c, How::Bad => 0xf0483e });
            ui.c.circle(q.x + 11., q.y + 21., 11., c);
            ui.c.sym_w(if x.how == How::Good { "check" } else { "zap" }, q.x + 11., q.y + 21., 13., Col::WHITE, 2.6);
            ui.c.text(r(q.x + 32., q.y + 10., q.w - 32., 20.), &fit(&x.title, F(13.5, SEMI), q.w - 34., false), F(13.5, SEMI), th.text, Al::L);
            ui.c.para(r(q.x + 32., q.y + 31., q.w - 34., 16.), &x.text, F(12., REG), th.text2, 16., 8, Al::L);
        }
        // ---- the numbers
        f.head(ui, "Step by Step");
        self.steps(ui, f, &rep);
        if !rep.places.is_empty() {
            f.head(ui, "Closest Server Places");
            let n = rep.places.len().min(5);
            for (q, (name, v)) in f.group(ui, &vec![38.; n]).iter().zip(&rep.places) { bar(ui, *q, name, *v, "") }
            f.y += 2.;
            f.y += ui.c.para(r(f.x + 10., f.y, f.w - 20., 16.), "Measured to Amazon's server houses. Many games stand there or close by, but not all. If a game lets you pick a region, take one from the top.", F(11.5, REG), th.text2, 16., 3, Al::L) + 4.;
        }
    }
    fn steps(&mut self, ui: &mut Ui, f: &mut Form, rep: &Report) {
        let mut l: Vec<(String, Way, String)> = vec![];
        let more = |w: &Way| {
            let mut s = vec![];
            if w.slow - w.usual >= 5. { s.push(format!("up to {}", line::ms(w.slow))) }
            if w.lost >= 1. { s.push(format!("{:.0}% lost", w.lost.ceil())) }
            s.join(", ")
        };
        if let Some(h) = &rep.home { l.push((if rep.air { "Router, by Wi-Fi" } else { "Your router" }.into(), *h, more(h))) }
        if let Some(o) = &rep.out { l.push(("Your provider".into(), *o, more(o))) }
        l.push(("The internet".into(), rep.net, more(&rep.net)));
        if let Some(d) = &rep.down { l.push(("While downloading".into(), *d, format!("{} Mbit/s", line::speed(rep.down_speed)))) }
        if let Some(u) = &rep.up { l.push(("While uploading".into(), *u, format!("{} Mbit/s", line::speed(rep.up_speed)))) }
        for (q, (name, w, m)) in f.group(ui, &vec![38.; l.len()]).iter().zip(&l) { bar(ui, *q, name, w.usual, m) }
    }
    /// Speed the PC has and doesn't use.
    pub(super) fn unused(&mut self, ui: &mut Ui, f: &mut Form) {
        let th = ui.cx.th.clone();
        let l = crate::spare::look(&ui.cx.sys.perf.mem, &ui.cx.sys.screens);
        if l.is_empty() { return }
        f.head(ui, "Speed You Already Have");
        let room = |x: &crate::spare::Find| x.fix.as_ref().map_or(0., |b| measure(&b.0, F(13., REG)) + 40.);
        let (big, small) = (F(13., MED), F(12., REG));
        let w = f.w - 56.;
        let lines: Vec<(usize, usize)> = l.iter().map(|x| (wrap(&x.name, big, w - room(x), 2).len(), wrap(&x.text, small, w - room(x), 3).len())).collect();
        let hs: Vec<f32> = lines.iter().map(|n| 18. + 18. * n.0 as f32 + 16. * n.1 as f32).collect();
        for (i, ((q, x), n)) in f.tall(ui, &hs).iter().zip(l).zip(lines).enumerate() {
            let k = room(&x);
            ui.c.sym_w(x.sym, q.x + 10., q.cy(), 19., rgb(0xf5a40c), 2.);
            ui.c.para(r(q.x + 32., q.y + 9., q.w - 34. - k, 18.), &x.name, big, th.text, 18., n.0, Al::L);
            ui.c.para(r(q.x + 32., q.y + 9. + 18. * n.0 as f32, q.w - 34. - k, 16.), &x.text, small, th.text2, 16., n.1, Al::L);
            if let Some((t, c)) = x.fix {
                if ui.button(hid("spare", i), r(q.right() - k + 12., q.cy() - 13., k - 12., 26.), &t, true) { ui.cx.send(c) }
            }
        }
    }
}
/// A name, how long an answer takes as a bar, and the number.
fn bar(ui: &mut Ui, q: R, name: &str, v: f32, more: &str) {
    let th = ui.cx.th.clone();
    let (a, z) = (q.x + q.w * 0.34, q.right() - 62.);
    ui.c.text(r(q.x, q.y, a - q.x - 8., q.h), &fit(name, F(13., REG), a - q.x - 10., false), F(13., REG), th.text, Al::L);
    let m = if more.is_empty() { 0. } else { measure(more, F(11.5, REG)) + 10. };
    let w = (z - a - 118.).max(40.);
    ui.c.rr(r(a, q.cy() - 3., w, 6.), 3., th.text.a(0.09));
    ui.c.rr(r(a, q.cy() - 3., (w * long(v)).max(6.), 6.), 3., tint(v));
    if m > 0. { ui.c.text(r(a + w + 10., q.y, 112., q.h), &fit(more, F(11.5, REG), 112., false), F(11.5, REG), th.text2, Al::L); }
    ui.c.text(r(z, q.y, 62., q.h), &line::ms(v), F(13., MED), th.text, Al::Rt);
}
