//! Tray and clock flyouts of the systems other than the Mac.
use super::control::Control;
use super::menubar::wifi;
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use chrono::{Datelike, Local, NaiveDate, Timelike};

/// Room left around a flyout for its shadow.
const PAD: f32 = 46.;
fn grow(q: R) -> R {
    q.inset(-PAD)
}
fn bottom_right(cx: &Cx, w: f32, h: f32, gap: f32) -> R {
    let (sw, sh) = cx.screen;
    if cx.th.mate {
        // MATE's tray sits in the top panel
        return r(sw - w - 4., cx.th.bar_h + 3., w, h);
    }
    r(sw - w - gap, cx.by_panel(h, gap), w, h)
}
/// The flyout itself, without its margin.
pub fn tray_rect(cx: &Cx) -> R {
    let (sw, sh) = cx.screen;
    match cx.th.fam {
        Fam::Win10 if cx.th.eleven => bottom_right(cx, 360., 330., 12.),
        Fam::Win10 => r(sw - 360., if cx.panel_top() { cx.panel_y() + cx.th.panel_h } else { 0. }, 360., cx.panel_room()),
        Fam::Win7 => bottom_right(cx, 292., 374., 8.),
        Fam::Plasma => bottom_right(cx, 372., 452., 6.),
        _ => r(sw - 376. - 8., cx.th.bar_h + 8., 376., 396.),
    }
}
fn sh_(cx: &Cx) -> f32 {
    (cx.panel_room() - 24.).min(820.)
}
pub fn clock_rect(cx: &Cx) -> R {
    let w = cx.sys.plug.iter().filter_map(|o| o.widget.as_ref()).map(|w| 34. + w.lines.len() as f32 * 20.).sum::<f32>();
    match cx.th.fam {
        Fam::Win10 if cx.th.eleven => bottom_right(cx, 334., sh_(cx), 12.),
        Fam::Win10 => bottom_right(cx, 360., 440. + w, 0.),
        Fam::Win7 => bottom_right(cx, 340., 262. + w, 8.),
        Fam::Plasma => bottom_right(cx, 620., 420., 6.),
        _ => R::center(cx.screen.0 / 2., cx.th.bar_h + 8. + 230., 700., 460.),
    }
}
pub fn bounds(q: R) -> R {
    grow(q)
}

fn date_time(ui: &Ui, secs: bool) -> String {
    let c = &ui.cx.cfg;
    Local::now().format(match (c.clock_24h, secs) { (true, true) => "%H:%M:%S", (true, false) => "%H:%M", (false, true) => "%-I:%M:%S %p", _ => "%-I:%M %p" }).to_string()
}
/// A month grid. Returns how far the user asked to move.
fn month(ui: &mut Ui, q: R, off: i32, title: bool) -> i32 {
    let th = ui.cx.th.clone();
    let fam = th.fam;
    let now = Local::now();
    let m0 = now.year() * 12 + now.month0() as i32 + off;
    let first = NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1).unwrap_or(now.date_naive());
    let mut step = 0;
    let hh = 30.;
    if title {
        let t = first.format("%B %Y").to_string();
        let mid = matches!(fam, Fam::Gnome | Fam::Win7);
        let f = F(if fam == Fam::Win7 { 12.5 } else { 14.5 }, if fam == Fam::Gnome { BOLD } else if fam == Fam::Plasma { SEMI } else { REG });
        ui.c.text(r(q.x + if mid { 0. } else { 8. }, q.y, q.w, hh), &t, f, th.text, if mid { Al::C } else { Al::L });
        let sy: [&str; 2] = match fam { Fam::Win10 => ["chevron-up", "chevron-down"], Fam::Win7 => ["*play", "*play"], _ => ["chevron-left", "chevron-right"] };
        for i in 0..2 {
            let b = if mid { r(if i == 0 { q.x + 2. } else { q.right() - 30. }, q.y + 1., 28., 28.) } else { r(q.right() - 62. + i as f32 * 31., q.y + 1., 28., 28.) };
            let resp = ui.click(hid("calmv", i), b);
            if resp.hover {
                ui.c.rr(b, th.ctl_r.min(14.), th.hover)
            }
            if fam == Fam::Win7 {
                let (x, y, s) = (b.cx(), b.cy(), if i == 0 { -4. } else { 4. });
                ui.c.poly(&[(x - s * 0.7, y - 4.5), (x + s * 0.8, y), (x - s * 0.7, y + 4.5)], th.text.a(0.8))
            } else {
                ui.c.sym_w(sy[i], b.cx(), b.cy(), 16., th.text.a(0.8), 1.9);
            }
            if resp.clicked {
                step = i as i32 * 2 - 1
            }
        }
    }
    let y0 = q.y + if title { hh + 4. } else { 0. };
    let cw = q.w / 7.;
    let ch = (q.bottom() - y0) / 7.;
    let small = fam == Fam::Win7;
    let first_day = ui.cx.cfg.week_start as usize;
    let days = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    for (i, d) in (0..7).map(|i| &days[(i + first_day) % 7]).enumerate() {
        let t = if fam == Fam::Gnome { &d[..1] } else { *d };
        ui.c.text(r(q.x + i as f32 * cw, y0, cw, ch), t, F(if small { 11. } else { 12.5 }, if fam == Fam::Gnome { BOLD } else { REG }), if fam == Fam::Win10 { th.text } else { th.text2 }, Al::C);
    }
    let lead = (first.weekday().num_days_from_sunday() as i64 - first_day as i64).rem_euclid(7);
    for i in 0..42i64 {
        let d = first + chrono::Duration::days(i - lead);
        let c = r(q.x + (i % 7) as f32 * cw, y0 + ch + (i / 7) as f32 * ch, cw, ch);
        let today = d == now.date_naive();
        let mine = d.month() == first.month();
        let mut ink = th.text.a(if mine { 1. } else { 0.42 });
        if today {
            match fam {
                Fam::Win10 if th.eleven => {
                    ui.c.circle(c.cx(), c.cy(), ch.min(cw) * 0.44, th.accent);
                    ink = Col::WHITE
                }
                Fam::Win10 => {
                    ui.c.rect(c.inset(1.), th.accent);
                    ink = Col::WHITE
                }
                Fam::Gnome => {
                    ui.c.circle(c.cx(), c.cy(), ch * 0.46, th.accent);
                    ink = Col::WHITE
                }
                Fam::Plasma => {
                    ui.c.rr(c.inset(1.), 4., th.accent.a(0.35));
                    ui.c.stroke(c.inset(1.), 4., 1., th.accent)
                }
                _ => {
                    ui.c.rect(c, th.accent.a(0.12));
                    ui.c.stroke(c, 0., 1., th.accent);
                    ink = rgb(0x0066cc).mix(Col::WHITE, if th.dark { 0.5 } else { 0. })
                }
            }
        } else if ui.hot(c) {
            match fam {
                Fam::Win10 if !th.eleven => ui.c.stroke(c.inset(1.), 0., 2., th.text.a(0.35)),
                Fam::Win7 => ink = rgb(0x0066cc),
                _ => ui.c.rr(c.inset(1.), 99f32.min(ch / 2.), th.hover),
            }
        }
        ui.c.text(c, &d.day().to_string(), F(if small { 11.5 } else { 13. }, if today && fam == Fam::Gnome { BOLD } else { REG }), ink, Al::C);
    }
    step
}
/// Notifications as a plain list. Returns the height used.
fn notes(ui: &mut Ui, q: R) -> f32 {
    let th = ui.cx.th.clone();
    let mut y = q.y;
    let list = ui.cx.sys.notes.clone();
    if list.is_empty() {
        let ok = ui.cx.sys.notes_ok;
        ui.c.sym_w("bell", q.cx(), q.y + q.h * 0.4, 40., th.text3, 1.4);
        ui.c.text(r(q.x, q.y + q.h * 0.4 + 32., q.w, 20.), if ok { "No new notifications" } else { "Notification access is off" }, F(13., REG), th.text2, Al::C);
        if !ok && ui.button(hid("allow", 0), R::center(q.cx(), q.y + q.h * 0.4 + 72., 160., 30.), "Allow in Windows…", false) {
            ui.cx.send(Cmd::Uri("ms-settings:privacy-notifications".into()))
        }
        return q.h;
    }
    for n in &list {
        let lines = wrap(&crate::tongue::own(&n.body), F(12.5, REG), q.w - 72., 3).len().max(1) as f32;
        let b = r(q.x, y, q.w, 44. + lines * 16.);
        if b.bottom() > q.bottom() {
            break;
        }
        let resp = ui.click(hid("note", n.id as usize), b);
        ui.c.rr(b, th.module_r.min(12.), if th.fam == Fam::Gnome { th.text.a(if resp.hover { 0.12 } else { 0.08 }) } else { th.text.a(if resp.hover { 0.10 } else { 0.05 }) });
        let app = ui.cx.sys.apps.iter().find(|a| a.name == n.app).cloned().unwrap_or(App { name: n.app.clone(), ..Default::default() });
        let (st, dk) = (ui.cx.cfg.icon_style, th.dark);
        ui.cx.icons.app(ui.c, &app.key, &app.name, &app.path, r(b.x + 10., b.y + 11., 34., 34.), 1., st, dk);
        ui.c.text(r(b.x + 54., b.y + 9., b.w - 120., 18.), if n.title.is_empty() { &n.app } else { &n.title }, F(13., SEMI), th.text, Al::L);
        ui.c.text(r(b.x + 54., b.y + 9., b.w - 64., 18.), if resp.hover { "Dismiss" } else { &n.time }, F(11., REG), th.text2, Al::Rt);
        ui.c.para(r(b.x + 54., b.y + 28., b.w - 72., 16.), &crate::tongue::own(&n.body), F(12.5, REG), th.text2, 16., 3, Al::L);
        if resp.clicked {
            ui.cx.sys.notes.retain(|x| x.id != n.id);
            ui.cx.send(Cmd::DismissNote(n.id))
        }
        y += b.h + 6.;
    }
    y - q.y
}
fn widgets(ui: &mut Ui, x: f32, mut y: f32, w: f32) {
    let th = ui.cx.th.clone();
    for wd in ui.cx.sys.plug.iter().filter_map(|o| o.widget.clone()).collect::<Vec<_>>() {
        ui.c.rect(r(x, y, w, 1.), th.sep);
        ui.c.text(r(x, y + 7., w, 18.), &crate::tongue::own(&wd.title), F(12.5, SEMI), th.text, Al::L);
        for (i, (a, b)) in wd.lines.iter().enumerate() {
            let l = r(x, y + 26. + i as f32 * 20., w, 20.);
            ui.c.text(l, a, F(12.5, REG), th.text2, Al::L);
            ui.c.text(l, b, F(12.5, REG), th.text, Al::Rt);
        }
        y += 34. + wd.lines.len() as f32 * 20.;
    }
}
fn set_volume(ui: &mut Ui, v: f32) {
    ui.cx.sys.volume = v;
    if ui.cx.sys.muted {
        ui.cx.sys.muted = false;
        ui.cx.send(Cmd::Mute(false))
    }
    ui.cx.send(Cmd::Volume(v))
}
fn set_bright(ui: &mut Ui, v: f32) {
    ui.cx.sys.brightness = Some(v);
    ui.cx.send(Cmd::Brightness(v))
}
fn go(ui: &mut Ui, c: Cmd) {
    ui.cx.send(Cmd::Dismiss);
    ui.cx.send(c)
}
fn net_icon(ui: &mut Ui, x: f32, y: f32, k: f32, ink: Col) {
    match &ui.cx.sys.wifi {
        Some(w) => wifi(ui.c, x, y + 5.5 * k, k, if w.on { w.bars } else { 0 }, ink),
        None => ui.c.sym_w("ethernet-port", x, y, 17. * k, ink, 1.9),
    }
}

// ---------------------------------------------------------------- tray

pub fn tray(ui: &mut Ui) {
    let q = tray_rect(ui.cx);
    let th = ui.cx.th.clone();
    let t = ui.anim_from(hid("flyin", 0), 0., 1., 17.);
    match th.fam {
        Fam::Win10 if !th.eleven => ui.m.shift.0 = 60. * (1. - t),
        Fam::Gnome => ui.m.shift.1 = -10. * (1. - t),
        _ => ui.m.shift.1 = 12. * (1. - t),
    }
    ui.m.ghost = 1. - t;
    match th.fam {
        Fam::Win10 if th.eleven => quick11(ui, q),
        Fam::Win10 => action_center(ui, q),
        Fam::Win7 => tray7(ui, q),
        Fam::Plasma => tray_kde(ui, q),
        _ => quick(ui, q),
    }
}
/// Quick settings: tiles with captions, then the sliders.
fn quick11(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    ui.panel(q, 8., th.glass_menu);
    let c = Control::conn(ui);
    let foc = ui.cx.cfg.quiet();
    let names = [
        (c[0].0, if c[0].0 == "wifi" { c[0].2.clone() } else { c[0].1.to_string() }, c[0].3),
        ("bluetooth", "Bluetooth".into(), c[1].3),
        ("moon", "Do not disturb".into(), foc),
        ("contrast", "Dark mode".into(), th.dark),
        ("lock", "Lock".into(), false),
        ("camera", "Snip".into(), false),
    ];
    let tw = (q.w - 48. - 24.) / 3.;
    for (i, (s, n, on)) in names.into_iter().enumerate() {
        let b = r(q.x + 24. + (i % 3) as f32 * (tw + 12.), q.y + 24. + (i / 3) as f32 * 82., tw, 48.);
        let resp = ui.click(hid("tile", i), b);
        ui.c.rr(b, 4., if on { th.accent.mix(Col::WHITE, if resp.hover { 0.1 } else { 0. }) } else { th.group.mix(th.text, if resp.hover { 0.05 } else { 0. }) });
        ui.c.stroke(b, 4., 1., th.text.a(0.08));
        let ink = if on { Col::WHITE } else { th.text };
        if s == "wifi" { net_icon(ui, b.cx(), b.cy(), 1., ink) } else { ui.c.sym_w(s, b.cx(), b.cy(), 18., ink, 1.8) }
        ui.c.text(r(b.x - 6., b.bottom() + 5., b.w + 12., 18.), &fit(&n, F(12., REG), b.w + 10., false), F(12., REG), th.text, Al::C);
        if resp.clicked {
            match i {
                0 | 1 => Control::toggle_conn(ui, i, c[i].4.clone()),
                2 => ui.cx.cfg.hush(),
                3 => Control::dark(ui),
                4 => go(ui, Cmd::Lock),
                _ => go(ui, Cmd::Keys(vec![0x5B, 0x10, b'S'])),
            }
        }
    }
    let mut y = q.y + 186.;
    if let Some(mut v) = ui.cx.sys.brightness {
        ui.c.sym_w("sun", q.x + 36., y + 18., 18., th.text, 1.8);
        if ui.slider(hid("t-br", 0), r(q.x + 62., y, q.w - 98., 36.), &mut v) {
            set_bright(ui, v)
        }
    }
    y += 42.;
    let mut v = if ui.cx.sys.muted { 0. } else { ui.cx.sys.volume };
    ui.c.sym_w(if ui.cx.sys.muted { "volume-x" } else { "volume-2" }, q.x + 36., y + 18., 18., th.text, 1.8);
    if ui.slider(hid("t-vol", 0), r(q.x + 62., y, q.w - 98., 36.), &mut v) {
        set_volume(ui, v)
    }
    let foot = r(q.x, q.bottom() - 48., q.w, 48.);
    ui.c.rr4(foot.inset(0.5), [0., 0., 8., 8.], th.text.a(0.035));
    ui.c.rect(r(foot.x, foot.y, foot.w, 1.), th.text.a(0.08));
    if let Some((p, ch)) = ui.cx.sys.battery {
        super::menubar::battery(ui.c, foot.x + 24., foot.cy(), p, ch, th.text);
        ui.c.text(r(foot.x + 58., foot.y, 80., 48.), &format!("{p}%"), F(12., REG), th.text, Al::L);
    }
    let b = r(foot.right() - 52., foot.cy() - 18., 36., 36.);
    let resp = ui.click(hid("all11", 0), b);
    if resp.hover {
        ui.c.rr(b, 4., th.hover)
    }
    ui.c.sym_w("settings", b.cx(), b.cy(), 16., th.text, 1.8);
    if resp.clicked {
        go(ui, Cmd::Settings(String::new()))
    }
}
fn action_center(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    let bd = ui.bd.clone();
    ui.c.shadow(q, 0., 30., 0., Col::BLACK.a(0.4));
    ui.c.glass(q, 0., &bd, Glass { tint: rgb(if th.dark { 0x1f1f1f } else { 0xe9e9e9 }).a(0.90), lens: 0., rim: 0., sat: 1.5, frost: 1., side: 0. });
    if super::finder::files::link7(ui, hid("manage", 0), q.right() - 16. - measure("Manage notifications", F(12.5, REG)), q.y + 14., "Manage notifications", F(12.5, REG), Some(th.text2)) {
        go(ui, Cmd::Settings("Notifications".into()))
    }
    let foot = 262.;
    notes(ui, r(q.x + 12., q.y + 46., q.w - 24., q.h - foot - 90.));
    let y = q.bottom() - foot;
    if !ui.cx.sys.notes.is_empty() && super::finder::files::link7(ui, hid("clr", 0), q.right() - 16. - measure("Clear all notifications", F(12.5, REG)), y - 26., "Clear all notifications", F(12.5, REG), Some(th.text2)) {
        ui.cx.sys.notes.clear();
        ui.cx.send(Cmd::ClearNotes)
    }
    let c = Control::conn(ui);
    let gap = 4.;
    let tw = (q.w - 24. - 3. * gap) / 4.;
    let foc = ui.cx.cfg.quiet();
    let names = [
        (c[0].0, if c[0].0 == "wifi" { c[0].2.clone() } else { c[0].1.to_string() }, c[0].3),
        ("bluetooth", "Bluetooth".into(), c[1].3),
        ("moon", "Focus assist".into(), foc),
        ("contrast", "Dark mode".into(), th.dark),
        ("settings", "All settings".into(), false),
        ("cast", "Project".into(), false),
        ("camera", "Screen snip".into(), false),
        ("lock", "Lock".into(), false),
    ];
    for (i, (s, n, on)) in names.into_iter().enumerate() {
        let b = r(q.x + 12. + (i % 4) as f32 * (tw + gap), y + 8. + (i / 4) as f32 * (66. + gap), tw, 66.);
        let resp = ui.click(hid("tile", i), b);
        let base = if on { th.accent } else { th.text.a(0.13) };
        ui.c.rect(b, base);
        if resp.hover {
            ui.c.stroke(b, 0., 2., th.text.a(0.35))
        }
        let ink = if on { Col::WHITE } else { th.text };
        if s == "wifi" { net_icon(ui, b.x + 17., b.y + 18., 0.95, ink) } else { ui.c.sym_w(s, b.x + 17., b.y + 18., 18., ink, 1.8) }
        ui.c.text(r(b.x + 8., b.bottom() - 22., b.w - 10., 18.), &n, F(11.5, REG), ink, Al::L);
        if resp.clicked {
            match i {
                0 | 1 => Control::toggle_conn(ui, i, c[i].4.clone()),
                2 => ui.cx.cfg.hush(),
                3 => Control::dark(ui),
                4 => go(ui, Cmd::Settings(String::new())),
                5 => go(ui, Cmd::Keys(vec![0x5B, b'P'])),
                6 => go(ui, Cmd::Keys(vec![0x5B, 0x10, b'S'])),
                _ => go(ui, Cmd::Lock),
            }
        }
    }
    let mut yy = y + 156.;
    if let Some(mut v) = ui.cx.sys.brightness {
        ui.c.sym_w("sun", q.x + 28., yy + 18., 20., th.text, 1.8);
        if ui.slider(hid("t-br", 0), r(q.x + 54., yy, q.w - 80., 36.), &mut v) {
            set_bright(ui, v)
        }
    }
    yy += 44.;
    let mut v = if ui.cx.sys.muted { 0. } else { ui.cx.sys.volume };
    ui.c.sym_w(if ui.cx.sys.muted { "volume-x" } else { "volume-2" }, q.x + 28., yy + 18., 20., th.text, 1.8);
    if ui.slider(hid("t-vol", 0), r(q.x + 54., yy, q.w - 80., 36.), &mut v) {
        set_volume(ui, v)
    }
}
fn tray7(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    let i = box7(ui, q);
    let s = ui.cx.sys.clone();
    ui.c.text(r(i.x + 14., i.y + 10., 240., 18.), "Currently connected to:", F(12.5, REG), th.text, Al::L);
    super::icons7_net(ui, r(i.x + 16., i.y + 34., 34., 34.));
    let name = s.wifi.as_ref().filter(|w| w.on && !w.ssid.is_empty()).map(|w| w.ssid.clone()).unwrap_or(if s.online { "Network".into() } else { "Not connected".into() });
    ui.c.text(r(i.x + 60., i.y + 33., 200., 18.), &name, F(13., SEMI), th.text, Al::L);
    ui.c.text(r(i.x + 60., i.y + 51., 200., 18.), if s.online { "Internet access" } else { "No internet access" }, F(12., REG), th.text2, Al::L);
    ui.c.rect(r(i.x, i.y + 80., i.w, 1.), th.sep);
    if let Some(w) = &s.wifi {
        ui.c.text(r(i.x + 14., i.y + 86., 200., 18.), "Wireless Network Connection", F(12.5, REG), rgb(0x1a3f7a).mix(Col::WHITE, if th.dark { 0.7 } else { 0. }), Al::L);
        for (k, n) in w.nets.iter().take(4).enumerate() {
            let b = r(i.x + 6., i.y + 106. + k as f32 * 24., i.w - 12., 23.);
            let resp = ui.click(hid(&n.ssid, 33), b);
            if resp.hover {
                ui.c.rr_grad(b, 3., rgb(0xebf4fd).a(if th.dark { 0.15 } else { 1. }), rgb(0xd4e8fc).a(if th.dark { 0.15 } else { 1. }), false);
                ui.c.stroke(b, 3., 1., rgb(0xb8d6fb))
            }
            ui.c.text(r(b.x + 10., b.y, 150., b.h), &crate::tongue::own(&n.ssid), F(12.5, if n.connected { SEMI } else { REG }), th.text, Al::L);
            if n.connected {
                ui.c.text(r(b.x, b.y, b.w - 32., b.h), "Connected", F(12., SEMI), th.text, Al::Rt)
            } else {
                0.
            };
            for b_ in 0..5 {
                let h = 3. + b_ as f32 * 2.4;
                ui.c.rect(r(b.right() - 26. + b_ as f32 * 4., b.cy() + 6. - h, 3., h), if b_ <= n.bars { rgb(0x3aa23a) } else { th.text3 })
            }
            if resp.clicked {
                go(ui, Cmd::Uri("ms-settings:network-wifi".into()))
            }
        }
    } else {
        ui.c.text(r(i.x + 14., i.y + 96., i.w, 18.), "This PC has no wireless adapter.", F(12.5, REG), th.text2, Al::L);
    }
    let y = i.y + 212.;
    ui.c.rect(r(i.x, y, i.w, 1.), th.sep);
    for (k, (t, v)) in [("Volume", Some(if s.muted { 0. } else { s.volume })), ("Brightness", s.brightness)].into_iter().enumerate() {
        let yy = y + 8. + k as f32 * 38.;
        ui.c.text(r(i.x + 14., yy, 80., 30.), t, F(12.5, REG), th.text, Al::L);
        match v {
            Some(mut v) => {
                if ui.slider(hid(t, 34), r(i.x + 98., yy, i.w - 150., 30.), &mut v) {
                    if k == 0 { set_volume(ui, v) } else { set_bright(ui, v) }
                }
                ui.c.text(r(i.right() - 46., yy, 34., 30.), &format!("{:.0}", v * 100.), F(12., REG), th.text2, Al::Rt);
            }
            None => {
                ui.c.text(r(i.x + 98., yy, 160., 30.), "Not adjustable", F(12., REG), th.text2, Al::L);
            }
        }
    }
    foot7(ui, i, "Open Network and Sharing Center", Cmd::Settings("Network".into()));
}
/// Aero flyout: glass rim around a white panel. Returns the panel.
fn box7(ui: &mut Ui, q: R) -> R {
    let th = ui.cx.th.clone();
    let bd = ui.bd.clone();
    ui.c.shadow(q, 7., 24., 5., Col::BLACK.a(0.45));
    ui.c.glass(q, 7., &bd, th.glass_bar);
    ui.c.stroke(q, 7., 1., Col::BLACK.a(0.5));
    ui.c.stroke(q.inset(1.), 6., 1., Col::WHITE.a(0.5));
    let i = q.inset(7.);
    ui.c.rect(i, th.win);
    ui.c.stroke(i.inset(-1.), 1., 1., Col::BLACK.a(0.35));
    i
}
fn foot7(ui: &mut Ui, i: R, t: &str, c: Cmd) {
    let b = r(i.x, i.bottom() - 40., i.w, 40.);
    super::finder::files::band7(ui, b, true);
    let f = F(12.5, REG);
    if super::finder::files::link7(ui, hid("foot7", 0), b.cx() - measure(t, f) / 2., b.y + 11., t, f, None) {
        go(ui, c)
    }
}
fn tray_kde(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    ui.panel(q, th.panel_r, th.glass_menu);
    ui.c.rr4(r(q.x + 1., q.y + 1., q.w - 2., 42.), [6., 6., 0., 0.], th.toolbar);
    ui.c.rect(r(q.x, q.y + 43., q.w, 1.), th.sep);
    ui.c.text(r(q.x + 14., q.y, 250., 43.), "Status and Notifications", F(14.5, REG), th.text, Al::L);
    if ui.tool(hid("kcfg", 0), r(q.right() - 40., q.y + 6., 32., 31.), "sliders-horizontal", false, false).clicked {
        go(ui, Cmd::Settings("Control Center".into()))
    }
    let s = ui.cx.sys.clone();
    let mut y = q.y + 52.;
    for (k, (sym, n, st, on, c)) in Control::conn(ui).into_iter().enumerate() {
        let b = r(q.x + 6., y, q.w - 12., 46.);
        if ui.hot(b) {
            ui.c.rr(b, 4., th.accent.a(0.14));
            ui.c.stroke(b, 4., 1., th.accent.a(0.5))
        }
        if k == 0 && sym == "wifi" { net_icon(ui, b.x + 24., b.cy(), 1.1, th.text) } else { ui.c.sym_w(sym, b.x + 24., b.cy(), 22., th.text, 1.7) }
        ui.c.text(r(b.x + 48., b.y + 6., 200., 18.), n, F(13.5, REG), th.text, Al::L);
        ui.c.text(r(b.x + 48., b.y + 23., 200., 17.), &st, F(12., REG), th.text2, Al::L);
        if c.is_some() && ui.toggle(hid(n, 35), b.right() - 10., b.cy(), on) {
            Control::toggle_conn(ui, k, c)
        }
        y += 48.;
    }
    for (k, (t, sym, v)) in [("Volume", if s.muted { "volume-x" } else { "volume-2" }, Some(if s.muted { 0. } else { s.volume })), ("Display Brightness", "sun", s.brightness)].into_iter().enumerate() {
        ui.c.sym_w(sym, q.x + 30., y + 27., 22., th.text, 1.7);
        ui.c.text(r(q.x + 54., y + 4., 200., 18.), t, F(13., REG), th.text, Al::L);
        match v {
            Some(mut v) => {
                ui.c.text(r(q.x, y + 4., q.w - 16., 18.), &format!("{:.0}%", v * 100.), F(12.5, REG), th.text2, Al::Rt);
                if ui.slider(hid(t, 34), r(q.x + 58., y + 22., q.w - 76., 24.), &mut v) {
                    if k == 0 { set_volume(ui, v) } else { set_bright(ui, v) }
                }
            }
            None => {
                ui.c.text(r(q.x + 54., y + 23., 250., 18.), "Not adjustable on this display", F(12., REG), th.text2, Al::L);
            }
        }
        y += 54.;
    }
    let foc = ui.cx.cfg.quiet();
    for (k, (sym, t, on)) in [("bell-off", "Do Not Disturb", foc), ("moon", "Dark Appearance", th.dark)].into_iter().enumerate() {
        ui.c.sym_w(sym, q.x + 30., y + 18., 20., th.text, 1.7);
        ui.c.text(r(q.x + 54., y, 200., 36.), t, F(13., REG), th.text, Al::L);
        if ui.toggle(hid(t, 35), q.right() - 16., y + 18., on) {
            if k == 0 { ui.cx.cfg.hush() } else { Control::dark(ui) }
        }
        y += 38.;
    }
    ui.c.rect(r(q.x + 8., y + 3., q.w - 16., 1.), th.sep);
    Control::default().media(ui, r(q.x + 6., y + 8., q.w - 12., 60.), false);
}
fn quick(ui: &mut Ui, q: R) {
    let th = ui.cx.th.clone();
    ui.panel(q, 28., th.glass_menu);
    let i = q.inset(18.);
    let s = ui.cx.sys.clone();
    let round = |ui: &mut Ui, x: f32, sym: &str, k: usize| {
        let b = r(x, i.y, 38., 38.);
        let resp = ui.click(hid("qround", k), b);
        ui.c.circle(b.cx(), b.cy(), 19., th.text.a(if resp.hover { 0.18 } else { 0.10 }));
        ui.c.sym_w(sym, b.cx(), b.cy(), 16., th.text, 2.2);
        resp.clicked
    };
    if let Some((p, _)) = s.battery {
        let b = r(i.x, i.y, 84., 38.);
        ui.c.rr(b, 19., th.text.a(0.10));
        ui.c.sym_w("battery", b.x + 24., b.cy(), 19., th.text, 2.);
        ui.c.text(r(b.x + 38., b.y, 44., b.h), &format!("{p}%"), F(13., SEMI), th.text, Al::L);
    }
    for (k, (sy, c)) in [("power", None), ("lock", Some(Cmd::Lock)), ("settings", Some(Cmd::Settings(String::new()))), ("camera", Some(Cmd::Keys(vec![0x5B, 0x10, b'S'])))].into_iter().enumerate() {
        let x = i.right() - 38. - k as f32 * 46.;
        if round(ui, x, sy, k) {
            match c {
                Some(c) => go(ui, c),
                None => {
                    let k = ui.c.s;
                    ui.cx.send(Cmd::Show(Popup::Menu("start".into(), super::menubar::power_items(), (x * k, (i.y + 42.) * k, false))))
                }
            }
        }
    }
    let mut y = i.y + 52.;
    for (k, (sym, v)) in [(if s.muted { "volume-x" } else { "volume-2" }, Some(if s.muted { 0. } else { s.volume })), ("sun", s.brightness)].into_iter().enumerate() {
        ui.c.sym_w(sym, i.x + 12., y + 18., 17., th.text.a(if v.is_some() { 1. } else { 0.4 }), 2.1);
        if let Some(mut v) = v {
            if ui.slider(hid("qs", k), r(i.x + 38., y, i.w - 50., 36.), &mut v) {
                if k == 0 { set_volume(ui, v) } else { set_bright(ui, v) }
            }
        } else {
            ui.c.text(r(i.x + 38., y, i.w, 36.), "Brightness isn't adjustable", F(12.5, REG), th.text2, Al::L);
        }
        y += 42.;
    }
    y += 6.;
    let c = Control::conn(ui);
    let foc = ui.cx.cfg.quiet();
    let w = (i.w - 12.) / 2.;
    let tiles = [
        (c[0].0, c[0].1.to_string(), c[0].2.clone(), c[0].3),
        (c[1].0, c[1].1.to_string(), c[1].2.clone(), c[1].3),
        ("bell-off", "Do Not Disturb".into(), String::new(), foc),
        ("moon", "Dark Style".into(), String::new(), th.dark),
        ("cast", "Project".into(), String::new(), false),
        ("activity", "System Monitor".into(), String::new(), false),
    ];
    for (k, (sym, t, sub, on)) in tiles.into_iter().enumerate() {
        let b = r(i.x + (k % 2) as f32 * (w + 12.), y + (k / 2) as f32 * 64., w, 54.);
        let resp = ui.click(hid("qtile", k), b);
        let a = ui.anim(hid("qtilea", k), on as u8 as f32, 18.);
        ui.c.rr(b, 27., th.text.a(if resp.hover { 0.17 } else { 0.10 }).mix(th.accent.mix(Col::WHITE, if resp.hover { 0.1 } else { 0. }), a));
        let ink = if on { Col::WHITE } else { th.text };
        if sym == "wifi" { net_icon(ui, b.x + 25., b.cy(), 1., ink) } else { ui.c.sym_w(sym, b.x + 25., b.cy(), 17., ink, 2.2) }
        if sub.is_empty() {
            ui.c.text(r(b.x + 45., b.y, b.w - 52., b.h), &t, F(13., BOLD), ink, Al::L);
        } else {
            ui.c.text(r(b.x + 45., b.y + 10., b.w - 52., 17.), &t, F(13., BOLD), ink, Al::L);
            ui.c.text(r(b.x + 45., b.y + 26., b.w - 52., 16.), &sub, F(11.5, REG), ink.a(0.8), Al::L);
        }
        if resp.clicked {
            match k {
                0 | 1 => Control::toggle_conn(ui, k, c[k].4.clone()),
                2 => ui.cx.cfg.hush(),
                3 => Control::dark(ui),
                4 => go(ui, Cmd::Keys(vec![0x5B, b'P'])),
                _ => go(ui, Cmd::SysMon),
            }
        }
    }
}

// ---------------------------------------------------------------- clock

pub fn clock(ui: &mut Ui, off: &mut i32) {
    let q = clock_rect(ui.cx);
    let th = ui.cx.th.clone();
    let t = ui.anim_from(hid("flyin", 0), 0., 1., 17.);
    ui.m.shift.1 = if th.fam == Fam::Gnome { -10. } else { 14. } * (1. - t);
    ui.m.ghost = 1. - t;
    let now = Local::now();
    match th.fam {
        Fam::Win10 if th.eleven => {
            // notifications float above the calendar as a card of their own
            let ch = 392.;
            let c = r(q.x, q.bottom() - ch, q.w, ch);
            let n = r(q.x, q.y, q.w, q.h - ch - 12.);
            ui.panel(n, 8., th.glass_menu);
            ui.c.text(r(n.x + 16., n.y + 12., 200., 24.), "Notifications", F(13.5, SEMI), th.text, Al::L);
            if !ui.cx.sys.notes.is_empty() && ui.button(hid("clr11", 0), r(n.right() - 92., n.y + 11., 78., 26.), "Clear all", false) {
                ui.cx.sys.notes.clear();
                ui.cx.send(Cmd::ClearNotes)
            }
            let w = ui.cx.sys.plug.iter().filter_map(|o| o.widget.as_ref()).map(|w| 34. + w.lines.len() as f32 * 20.).sum::<f32>();
            notes(ui, r(n.x + 12., n.y + 46., n.w - 24., (n.h - 56. - w).max(60.)));
            widgets(ui, n.x + 16., n.bottom() - w - 6., n.w - 32.);
            ui.panel(c, 8., th.glass_menu);
            ui.c.text(r(c.x + 16., c.y, 260., 46.), &now.format("%A, %B %-d").to_string(), F(13.5, SEMI), th.text, Al::L);
            ui.c.rect(r(c.x, c.y + 46., c.w, 1.), th.sep);
            *off += month(ui, r(c.x + 12., c.y + 54., c.w - 24., ch - 66.), *off, true);
        }
        Fam::Win10 => {
            let bd = ui.bd.clone();
            ui.c.shadow(q, 0., 24., 0., Col::BLACK.a(0.4));
            ui.c.glass(q, 0., &bd, Glass { tint: rgb(if th.dark { 0x1f1f1f } else { 0xe9e9e9 }).a(0.93), lens: 0., rim: 0., sat: 1.5, frost: 1., side: 0. });
            let t = date_time(ui, true);
            ui.c.text(r(q.x + 22., q.y + 16., q.w - 40., 54.), &t, F(43., LIGHT), th.text, Al::L);
            if super::finder::files::link7(ui, hid("cdate", 0), q.x + 24., q.y + 74., &now.format("%A, %B %-d, %Y").to_string(), F(13.5, REG), Some(th.accent)) {
                *off = 0
            }
            ui.c.rect(r(q.x, q.y + 108., q.w, 1.), th.sep);
            *off += month(ui, r(q.x + 14., q.y + 116., q.w - 28., 314.), *off, true);
            widgets(ui, q.x + 24., q.y + 438., q.w - 48.);
        }
        Fam::Win7 => {
            let i = box7(ui, q);
            ui.c.text(r(i.x, i.y + 8., i.w, 20.), &now.format("%A, %B %-d, %Y").to_string(), F(12.5, REG), rgb(0x0066cc).mix(Col::WHITE, if th.dark { 0.4 } else { 0. }), Al::C);
            *off += month(ui, r(i.x + 10., i.y + 34., 172., 158.), *off, true);
            face7(ui, i.right() - 74., i.y + 96., 54.);
            let t = date_time(ui, true);
            ui.c.text(r(i.right() - 142., i.y + 160., 136., 22.), &t, F(14., REG), th.text, Al::C);
            widgets(ui, i.x + 16., i.y + 200., i.w - 32.);
            foot7(ui, i, "Change date and time settings...", Cmd::Uri("ms-settings:dateandtime".into()));
        }
        Fam::Plasma => {
            ui.panel(q, th.panel_r, th.glass_menu);
            let lw = 270.;
            ui.c.rr4(r(q.x + 1., q.y + 1., q.w - 2., 58.), [6., 6., 0., 0.], th.toolbar);
            ui.c.rect(r(q.x, q.y + 59., q.w, 1.), th.sep);
            ui.c.rect(r(q.x + lw, q.y + 59., 1., q.h - 60.), th.sep);
            ui.c.text(r(q.x + 14., q.y + 8., lw, 26.), &now.format("%A").to_string(), F(18., REG), th.text, Al::L);
            ui.c.text(r(q.x + 14., q.y + 33., lw, 18.), &now.format("%B %-d, %Y").to_string(), F(12.5, REG), th.text2, Al::L);
            let n = ui.cx.sys.notes.len();
            ui.c.text(r(q.x + 14., q.y + 66., lw, 22.), if n > 0 { "Notifications" } else { "" }, F(12.5, REG), th.text2, Al::L);
            if ui.cx.sys.plug.iter().any(|o| o.widget.is_some()) && n == 0 { widgets(ui, q.x + 14., q.y + 72., lw - 28.) } else { notes(ui, r(q.x + 8., q.y + 90., lw - 16., q.h - 100.)); }
            *off += month(ui, r(q.x + lw + 14., q.y + 12., q.w - lw - 28., q.h - 26.), *off, true);
        }
        _ => {
            ui.panel(q, 28., th.glass_menu);
            let lw = 366.;
            notes(ui, r(q.x + 16., q.y + 16., lw - 32., q.h - 76.));
            let foc = ui.cx.cfg.quiet();
            ui.c.text(r(q.x + 24., q.bottom() - 50., 120., 34.), "Do Not Disturb", F(13., REG), th.text, Al::L);
            if ui.toggle(hid("dnd", 0), q.x + 166., q.bottom() - 33., foc) {
                ui.cx.cfg.hush()
            }
            if !ui.cx.sys.notes.is_empty() && ui.button(hid("gclr", 0), r(q.x + lw - 94., q.bottom() - 50., 78., 34.), "Clear", false) {
                ui.cx.sys.notes.clear();
                ui.cx.send(Cmd::ClearNotes)
            }
            ui.c.rect(r(q.x + lw, q.y + 16., 1., q.h - 32.), th.sep);
            let x = q.x + lw + 18.;
            let w = q.right() - 18. - x;
            ui.c.text(r(x + 6., q.y + 16., w, 18.), &now.format("%A").to_string(), F(13., BOLD), th.text2, Al::L);
            ui.c.text(r(x + 6., q.y + 34., w, 28.), &now.format("%B %-d %Y").to_string(), F(19., BOLD), th.text, Al::L);
            *off += month(ui, r(x, q.y + 74., w, 250.), *off, true);
            ui.clip_push(r(x, q.y + 332., w, q.h - 344.));
            if ui.cx.sys.plug.iter().any(|o| o.widget.is_some()) {
                widgets(ui, x + 6., q.y + 336., w - 12.)
            } else {
                ui.c.rr(r(x, q.y + 336., w, 60.), 14., th.text.a(0.07));
                ui.c.text(r(x + 14., q.y + 336., w, 60.), "No Events", F(13., REG), th.text2, Al::L);
            }
            ui.clip_pop();
        }
    }
}
/// The glossy clock beside the Windows 7 calendar.
fn face7(ui: &mut Ui, x: f32, y: f32, k: f32) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    ui.c.shadow(R::center(x, y, k * 2., k * 2.), k, 8., 2., Col::BLACK.a(0.35));
    ui.c.rr_grad(R::center(x, y, k * 2., k * 2.), k, rgb(0x9fb2c8), rgb(0x4e647e), false);
    ui.c.rr_grad(R::center(x, y, k * 1.84, k * 1.84), k, rgb(0xffffff), rgb(0xdfe9f4), false);
    for i in 0..12 {
        let a = i as f32 / 12. * TAU;
        let l = if i % 3 == 0 { 0.20 } else { 0.11 };
        ui.c.line(&[(x + k * 0.84 * a.cos(), y + k * 0.84 * a.sin()), (x + k * (0.84 - l) * a.cos(), y + k * (0.84 - l) * a.sin())], if i % 3 == 0 { 2.4 } else { 1.4 }, rgb(0x33465c));
    }
    let n = Local::now();
    let s = n.second() as f32;
    let m = n.minute() as f32 + s / 60.;
    let h = (n.hour() % 12) as f32 + m / 60.;
    for (v, l, w, c) in [(h / 12., 0.46, 3.6, rgb(0x22344a)), (m / 60., 0.70, 2.6, rgb(0x22344a)), (s / 60., 0.76, 1., rgb(0x2f7fd0))] {
        let a = v * TAU - FRAC_PI_2;
        ui.c.line(&[(x, y), (x + k * l * a.cos(), y + k * l * a.sin())], w, c);
    }
    ui.c.circle(x, y, 3., rgb(0x22344a));
    ui.c.rr4(r(x - k * 0.74, y - k * 0.86, k * 1.48, k * 0.74), [k * 0.7, k * 0.7, k * 0.3, k * 0.3], Col::WHITE.a(0.30));
}
