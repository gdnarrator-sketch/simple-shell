//! Terminal: the command line in the look of the desktop around it.
use super::window;
use crate::config::*;
use crate::gfx::*;
use crate::plat;
use crate::pty::Pty;
use crate::sys::*;
use crate::term::{self, Ink, Line, Screen, Style, Term};
use crate::ui::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

/// Wakes the shell when a program has written something. Set once at the start.
pub static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

struct Tab {
    t: Arc<Mutex<Term>>,
    fresh: Arc<AtomicBool>,
    pty: Result<Pty, String>,
    name: String,
    /// Lines scrolled back
    back: usize,
    /// Selected from and to, as line and column counted from the oldest line kept
    sel: Option<((usize, usize), (usize, usize))>,
}
pub struct Terminal {
    tabs: Vec<Tab>,
    on: usize,
    dir: String,
    grid: (u16, u16),
    pulling: bool,
}
/// Background, text, cursor and the sixteen named colors.
struct Paint {
    bg: Col,
    fg: Col,
    cur: Col,
    pal: [u32; 16],
}
/// The colors in use, for the Customize page.
pub fn colors(ui: &Ui) -> [(&'static str, Col); 3] {
    let p = paint(ui);
    [("terminal_background", p.bg), ("terminal_text", p.fg), ("terminal_cursor", p.cur)]
}
fn paint(ui: &Ui) -> Paint {
    let th = &ui.cx.th;
    let (bg, fg, pal) = match th.fam {
        // each system's terminal has a face of its own
        Fam::Mac if th.dark => (0x1e1e22, 0xe8e8ec, [0x1d1f21, 0xff6b60, 0x4fd06a, 0xf5c84b, 0x4f9dff, 0xd27bff, 0x4fd4e0, 0xd8d8de, 0x74747c, 0xff8a80, 0x7be08e, 0xffdc7a, 0x82bbff, 0xe2a4ff, 0x86e6ee, 0xffffff]),
        Fam::Mac => (0xfdfdfe, 0x1d1d1f, [0x1d1d1f, 0xc92a20, 0x1a8a36, 0x9a6a00, 0x0a5fd8, 0x9a34c8, 0x0a8090, 0xb8b8be, 0x6e6e74, 0xe0493e, 0x2aa24a, 0xb58200, 0x2f7ff0, 0xb452e0, 0x1a98a8, 0x3a3a3e]),
        Fam::Gnome => (0x1d1d20, 0xffffff, [0x241f31, 0xe25c62, 0x33d17a, 0xf5c211, 0x5a9cf0, 0xb06cc8, 0x33c7de, 0xc0bfbc, 0x7a7780, 0xf66151, 0x57e389, 0xf8e45c, 0x78b2f5, 0xcf8fe0, 0x4fd2fd, 0xf6f5f4]),
        Fam::Plasma if th.mate => (0x2c2c2a, 0xe8e6de, [0x2e3436, 0xd8504a, 0x7fae4a, 0xc9a93a, 0x5c8ac8, 0x9a76a8, 0x3aa0a4, 0xd3d7cf, 0x7a7d78, 0xef5a55, 0x9acb62, 0xf0dc5a, 0x82aadc, 0xb58cba, 0x4ad6d8, 0xeeeeec]),
        Fam::Plasma if th.cin => (0x202421, 0xe4e8e4, [0x2a2f2b, 0xe06058, 0x5cc28a, 0xd8b850, 0x5aa0dc, 0xb080d0, 0x4cc0b8, 0xd0d6d0, 0x74807a, 0xf07a72, 0x80dca8, 0xf0d274, 0x80bcf0, 0xcaa0e6, 0x74dcd4, 0xffffff]),
        Fam::Plasma => (0x1f2226, 0xfcfcfc, [0x232629, 0xed3a3a, 0x1cc88a, 0xf67400, 0x3da0e9, 0xa865c8, 0x1abc9c, 0xdfe3e4, 0x7f8c8d, 0xf0604e, 0x42d8a4, 0xfdbc4b, 0x5fb8f5, 0xbf85e0, 0x3ad8ba, 0xffffff]),
        Fam::Win7 => (0x000000, 0xc8c8c8, WINDOWS),
        Fam::Win10 if th.eleven && !th.dark => (0xfafafa, 0x202020, [0x202020, 0xc4262c, 0x12800e, 0x946a00, 0x0043c8, 0x881798, 0x2a7a9a, 0xb4b4b4, 0x6a6a6a, 0xe0484e, 0x1a9a14, 0xb08a00, 0x2a68e8, 0xa430b4, 0x3a92b4, 0x404040]),
        Fam::Win10 => (0x0c0c0c, 0xdcdcdc, WINDOWS),
    };
    let own = |k: &str, d: u32| ui.cx.app_color(k).unwrap_or(rgb(d));
    let fg = own("terminal_text", fg);
    Paint { bg: own("terminal_background", bg), fg, cur: ui.cx.app_color("terminal_cursor").unwrap_or(if th.fam == Fam::Mac { th.accent } else { fg }), pal }
}
const WINDOWS: [u32; 16] = [0x0c0c0c, 0xd8404a, 0x23b41c, 0xc8a408, 0x3a72e8, 0xa040b0, 0x42a0dc, 0xcccccc, 0x7a7a7a, 0xe85866, 0x26d01c, 0xf4ecaa, 0x5a92ff, 0xc83ab0, 0x6ad8d8, 0xf2f2f2];
impl Paint {
    fn ink(&self, i: Ink, own: Col, bold: bool) -> Col {
        match i {
            Ink::Own => own,
            Ink::Rgb(a, b, c) => Col(a, b, c, 255),
            Ink::Pal(n @ 0..=7) if bold => rgb(self.pal[n as usize + 8]),
            Ink::Pal(n @ 0..=15) => rgb(self.pal[n as usize]),
            Ink::Pal(n @ 16..=231) => {
                let n = n - 16;
                let v = |k: u8| if k == 0 { 0 } else { 55 + k * 40 };
                Col(v(n / 36), v(n / 6 % 6), v(n % 6), 255)
            }
            Ink::Pal(n) => {
                let v = 8 + (n - 232) * 10;
                Col(v, v, v, 255)
            }
        }
    }
}
impl Tab {
    fn new(shell: &(String, String), dir: &str, g: (u16, u16)) -> Tab {
        let t = Arc::new(Mutex::new(Term::new(g.0 as usize, g.1 as usize)));
        let fresh = Arc::new(AtomicBool::new(true));
        let (t2, f2) = (t.clone(), fresh.clone());
        let pty = Pty::open(&shell.1, dir, g.0, g.1, move |b| {
            t2.lock().unwrap().feed(b);
            // one wake-up is enough until the picture has caught up
            if !f2.swap(true, Relaxed) {
                if let Some(w) = WAKE.get() {
                    w()
                }
            }
        });
        Tab { t, fresh, pty, name: shell.0.clone(), back: 0, sel: None }
    }
    fn send(&mut self, b: &[u8]) {
        if let Ok(p) = &mut self.pty {
            p.write(b)
        }
        self.back = 0;
        self.sel = None
    }
    fn paste(&mut self) {
        let Some(s) = plat::clip_text() else { return };
        // what is pasted must not be able to press Enter outside the marks
        let s = s.replace("\r\n", "\r").replace('\n', "\r").replace('\x1b', "");
        let m = self.t.lock().unwrap().s.mark_paste;
        self.send(if m { format!("\x1b[200~{s}\x1b[201~") } else { s }.as_bytes())
    }
    fn picked(&self) -> Option<String> {
        let (a, b) = self.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) })?;
        let t = self.t.lock().unwrap();
        let line = |i: usize| -> Option<&Line> { t.s.past.get(i).or_else(|| t.s.lines.get(i.checked_sub(t.s.past.len())?)) };
        let l: Vec<String> = (a.0..=b.0)
            .filter_map(|i| {
                let l = line(i)?;
                let (x, y) = (if i == a.0 { a.1 } else { 0 }, if i == b.0 { (b.1 + 1).min(l.len()) } else { l.len() });
                Some(Screen::text(&l.get(x..y.max(x))?.to_vec()))
            })
            .collect();
        Some(l.join("\n")).filter(|s| !s.is_empty())
    }
}
impl Terminal {
    pub const SIZE: (f32, f32) = (860., 540.);
    pub fn new(dir: &str) -> Terminal {
        Terminal { tabs: vec![], on: 0, dir: if dir.is_empty() { plat::known("Home").unwrap_or_default() } else { dir.into() }, grid: (0, 0), pulling: false }
    }
    /// Something was written since the last picture.
    pub fn fresh(&self) -> bool {
        self.tabs.iter().any(|t| t.fresh.load(Relaxed))
    }
    fn add(&mut self, c: &Config) {
        let l = crate::pty::shells();
        let s = l.iter().find(|s| s.0 == c.term_shell).or(l.first()).cloned().unwrap_or(("Terminal".into(), String::new()));
        self.tabs.push(Tab::new(&s, &self.dir, self.grid));
        self.on = self.tabs.len() - 1
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let p = paint(ui);
        let q = window::begin(ui, w, h, ui.i.focused, p.bg);
        // ---- title bar with the tabs
        let bh = if th.fam == Fam::Mac { 44. } else { 40. };
        let tb = r(q.x, q.y, q.w, bh);
        ui.c.rect(tb, if th.fam == Fam::Win7 { th.toolbar } else { th.toolbar.a(1.) });
        ui.c.rect(r(q.x, tb.bottom() - 0.7, q.w, 0.7), th.sep);
        let (lr, rr) = ui.button_room(true);
        let size = ui.cx.cfg.term_size.clamp(9., 28.);
        let (cw, ch) = (size * 0.6, (size * 1.32).round());
        let v = r(q.x + 10., tb.bottom() + 6., q.w - 18., q.h - bh - 10.);
        let g = (((v.w - 10.) / cw).max(2.) as u16, (v.h / ch).max(1.) as u16);
        if g != self.grid {
            self.grid = g;
            for t in &mut self.tabs {
                t.t.lock().unwrap().resize(g.0 as usize, g.1 as usize);
                if let Ok(p) = &t.pty {
                    p.resize(g.0, g.1)
                }
            }
        }
        if self.tabs.is_empty() {
            let c = ui.cx.cfg.clone();
            self.add(&c)
        }
        // a tab closes with its program, except when that never started
        let before = self.tabs.len();
        self.tabs.retain_mut(|t| t.pty.as_mut().map_or(true, |p| !p.ended()));
        if self.tabs.len() < before {
            self.on = self.on.min(self.tabs.len().saturating_sub(1));
            if self.tabs.is_empty() {
                window::end(ui, q);
                return 1;
            }
        }
        let x0 = q.x + lr.max(10.) + 4.;
        let room = q.right() - rr - 76. - x0;
        let tw = (room / self.tabs.len() as f32).min(190.);
        let (mut pick, mut shut) = (None, None);
        for (i, t) in self.tabs.iter().enumerate() {
            let b = r(x0 + i as f32 * tw, q.y + 6., tw - 5., bh - 12.);
            let e = ui.click(hid("ttab", i), b);
            let on = i == self.on;
            if on || e.hover {
                ui.c.rr(b, th.ctl_r.min(9.), th.text.a(if on { 0.11 } else { 0.05 }))
            }
            let title = {
                let s = t.t.lock().unwrap().s.title.clone();
                let s = s.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").to_string();
                if s.is_empty() || s.len() > 40 { t.name.clone() } else { s }
            };
            ui.c.text(r(b.x + 12., b.y, b.w - 36., b.h), &title, F(12.5, if on { SEMI } else { REG }), th.text, Al::L);
            if self.tabs.len() > 1 {
                let x = R::center(b.right() - 14., b.cy(), 18., 18.);
                let c = ui.click(hid("ttabx", i), x);
                ui.c.sym_w("x", x.cx(), x.cy(), 11., th.text.a(if c.hover { 1. } else { 0.5 }), 2.4);
                if c.clicked {
                    shut = Some(i)
                }
            }
            if e.clicked {
                pick = Some(i)
            }
        }
        if let Some(i) = pick {
            self.on = i
        }
        if let Some(i) = shut {
            self.tabs.remove(i);
            self.on = self.on.min(self.tabs.len() - 1)
        }
        let add = r(x0 + self.tabs.len() as f32 * tw, q.y + bh / 2. - 14., 28., 28.);
        let mut new = ui.tool(hid("tadd", 0), add, "plus", false, false).clicked;
        let m = r(add.right() + 2., add.y, 28., 28.);
        if ui.tool(hid("tset", 0), m, "chevron-down", false, false).clicked {
            let mut l = vec![Item::head("Command line")];
            l.extend(crate::pty::shells().into_iter().map(|s| Item::new(&s.0, Cmd::TermShell(s.0.clone())).on(s.0 == ui.cx.cfg.term_shell)));
            l.extend([
                Item::sep(),
                Item::set("Larger Text", |c| c.term_size = (c.term_size + 1.).min(28.)).k("⌘+"),
                Item::set("Smaller Text", |c| c.term_size = (c.term_size - 1.).max(9.)).k("⌘-"),
            ]);
            let at = ui.to_screen(m.x, m.bottom() + 4.);
            ui.cx.send(Cmd::Show(Popup::Menu("term".into(), l, (at.0, at.1, false))))
        }
        // ---- keys
        let keys = ui.i.keys.clone();
        let text = ui.i.text.clone();
        let (sh, ct, al) = (ui.i.shift, ui.i.ctrl, ui.i.alt);
        let n = self.tabs.len();
        for k in keys {
            let t = &mut self.tabs[self.on.min(n - 1)];
            match k {
                Key::Cmd('c') if sh || t.sel.is_some() => {
                    if let Some(s) = t.picked() {
                        plat::set_clip_text(&s)
                    }
                    t.sel = None
                }
                Key::Cmd('v') => t.paste(),
                Key::Cmd('t') if sh => new = true,
                Key::Cmd('w') if sh => shut = Some(self.on),
                Key::Cmd('0') => ui.cx.cfg.term_size = Config::default().term_size,
                Key::PgUp if sh => t.back += g.1 as usize / 2,
                Key::PgDn if sh => t.back = t.back.saturating_sub(g.1 as usize / 2),
                Key::Tab if ct => self.on = (self.on + if sh { n - 1 } else { 1 }) % n,
                k => {
                    let app = t.t.lock().unwrap().s.app_keys;
                    let b = term::key(&k, app, sh, ct && !matches!(k, Key::Cmd(_)), al);
                    if !b.is_empty() {
                        t.send(&b)
                    }
                }
            }
        }
        if let Some(i) = shut.filter(|i| *i < self.tabs.len()) {
            self.tabs.remove(i);
            if self.tabs.is_empty() {
                window::end(ui, q);
                return 1;
            }
            self.on = self.on.min(self.tabs.len() - 1)
        }
        if !text.is_empty() {
            let mut b = vec![];
            if al && !ct {
                b.push(0x1b)
            }
            b.extend(text.bytes());
            self.tabs[self.on].send(&b)
        }
        if new {
            let c = ui.cx.cfg.clone();
            self.add(&c)
        }
        // ---- the letters
        let t = &mut self.tabs[self.on];
        t.fresh.store(false, Relaxed);
        if let Err(e) = &t.pty {
            ui.c.para(v, e, F(13., REG), p.fg, 19., 4, Al::L);
        }
        let reply = std::mem::take(&mut t.t.lock().unwrap().s.reply);
        if !reply.is_empty() {
            if let Ok(p) = &mut t.pty {
                p.write(&reply)
            }
        }
        let past = { t.t.lock().unwrap().s.past.len() };
        if v.has(ui.i.mouse) && ui.i.wheel != 0. {
            let alt = t.t.lock().unwrap().s.alt;
            let n = (ui.i.wheel.abs() / 20.).ceil().clamp(1., 8.) as usize;
            if alt {
                // editors and pagers scroll by arrow keys
                let k = if ui.i.wheel > 0. { b"\x1bOA" } else { b"\x1bOB" };
                if let Ok(p) = &mut t.pty {
                    p.write(&k.repeat(n))
                }
            } else {
                t.back = if ui.i.wheel > 0. { t.back + n } else { t.back.saturating_sub(n) }
            }
        }
        t.back = t.back.min(past);
        let top = past - t.back;
        let at = |m: (f32, f32)| (top + (((m.1 - v.y) / ch).max(0.) as usize).min(g.1 as usize - 1), (((m.0 - v.x) / cw).max(0.) as usize).min(g.0 as usize - 1));
        if ui.i.pressed && v.has(ui.i.mouse) && ui.m.active == 0 {
            t.sel = None;
            self.pulling = true;
            let a = at(ui.i.mouse);
            ui.m.press_at = (a.0 as f32, a.1 as f32)
        }
        if self.pulling && ui.i.down {
            let (a, b) = ((ui.m.press_at.0 as usize, ui.m.press_at.1 as usize), at(ui.i.mouse));
            if a != b {
                t.sel = Some((a, b))
            }
        } else {
            self.pulling = false
        }
        if ui.i.right && v.has(ui.i.mouse) {
            // as in Windows' consoles: copies a selection, otherwise pastes
            match t.picked() {
                Some(s) => {
                    plat::set_clip_text(&s);
                    t.sel = None
                }
                None => t.paste(),
            }
        }
        let sel = t.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let s = t.t.lock().unwrap();
        ui.clip_push(r(q.x, tb.bottom(), q.w, q.h - bh));
        for row in 0..s.s.h {
            let i = top + row;
            let Some(l) = s.s.past.get(i).or_else(|| s.s.lines.get(i.wrapping_sub(past))) else { continue };
            let y = v.y + row as f32 * ch;
            let look = |st: &Style| {
                let (mut f, mut b) = (p.ink(st.fg, p.fg, st.bold), p.ink(st.bg, p.bg, false));
                if st.flip {
                    std::mem::swap(&mut f, &mut b)
                }
                (if st.dim { f.mix(b, 0.45) } else { f }, b)
            };
            let mut x = 0;
            while x < l.len().min(g.0 as usize) {
                let st = l[x].st;
                let mut e = x + 1;
                while e < l.len() && l[e].st == st {
                    e += 1
                }
                let (f, b) = look(&st);
                let bx = r(v.x + x as f32 * cw, y, (e - x) as f32 * cw, ch);
                if b != p.bg {
                    ui.c.rect(bx, b)
                }
                // letters outside the font are placed one by one, so that the columns stay in line
                let mut run = String::new();
                let mut from = x;
                for k in x..=e {
                    let c = if k < e { l[k].ch } else { '\u{1}' };
                    let plain = (c as u32) < 0x250 && c > '\u{1}' || (0x2500..0x25a0).contains(&(c as u32));
                    if plain {
                        if run.is_empty() {
                            from = k
                        }
                        run.push(c);
                        continue;
                    }
                    let t = run.trim_end();
                    if !t.is_empty() {
                        ui.c.text_at(v.x + from as f32 * cw, y + ch * 0.76, t, F(size, MONO), f)
                    }
                    run.clear();
                    if c > '\u{1}' {
                        ui.c.text_at(v.x + k as f32 * cw, y + ch * 0.76, &c.to_string(), F(size, MONO), f)
                    }
                }
                if st.under {
                    ui.c.rect(r(bx.x, y + ch * 0.86, bx.w, 1.), f)
                }
                if st.strike {
                    ui.c.rect(r(bx.x, y + ch * 0.52, bx.w, 1.), f)
                }
                x = e
            }
            if let Some((a, b)) = sel.filter(|(a, b)| i >= a.0 && i <= b.0) {
                let (x0, x1) = (if i == a.0 { a.1 } else { 0 }, if i == b.0 { b.1 + 1 } else { g.0 as usize });
                ui.c.rect(r(v.x + x0 as f32 * cw, y, (x1.max(x0) - x0) as f32 * cw, ch), th.accent.a(0.35))
            }
        }
        if s.s.cursor && t.back == 0 {
            let b = r(v.x + s.s.x as f32 * cw, v.y + s.s.y as f32 * ch, cw, ch);
            if ui.i.focused {
                ui.c.rect(if th.fam == Fam::Win10 { r(b.x, b.y + 1., 2., b.h - 2.) } else { b }, p.cur.a(if th.fam == Fam::Win10 { 1. } else { 0.75 }))
            } else {
                ui.c.stroke(b.inset(0.5), 0., 1., p.cur.a(0.6))
            }
        }
        // where in the past we are
        if t.back > 0 {
            let all = (past + s.s.h) as f32;
            let k = (v.h * s.s.h as f32 / all).max(24.);
            ui.c.rr(r(q.right() - 9., v.y + (v.h - k) * top as f32 / past as f32, 5., k), 2.5, p.fg.a(0.35))
        }
        drop(s);
        ui.clip_pop();
        let out = ui.buttons(q, q.y + if th.fam == Fam::Mac { bh / 2. } else { 16. }, ui.i.focused, true);
        window::end(ui, q);
        if ui.i.pressed && ui.m.active == 0 && tb.has(ui.i.mouse) {
            if ui.i.dbl {
                return 3;
            }
            ui.cx.send(Cmd::DragWindow)
        }
        out
    }
}
