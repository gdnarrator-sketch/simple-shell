//! The window around an .sse app: its title bar, the wait before the first start, and what is shown when it fails.
use super::window::{bar, begin, end, lights_at};
use crate::config::Fam;
use crate::gfx::*;
use crate::plugins::Effect;
use crate::sse::{App, Info, Package, Wish};
use crate::sys::{Cmd, Popup};
use crate::theme::Theme;
use crate::ui::*;
use std::sync::mpsc;

type Made = Result<(Package, wasmtime::Module), (Info, String)>;
enum Stage {
    Wait(mpsc::Receiver<Made>, f32),
    Runs(Box<App>),
    Over(String),
}
pub struct Sse {
    pub id: String,
    pub info: Info,
    stage: Stage,
    title: String,
    /// What it wants from the shell, for whoever holds this window
    pub wants: Vec<Effect>,
}
fn strip(th: &Theme) -> f32 {
    if th.fam != Fam::Mac { 34. } else if th.flat() { 22. } else if th.liquid { 40. } else { 30. }
}
impl Sse {
    /// Opens an app by its id, or an .sse file by its path.
    pub fn new(id: &str) -> Sse {
        let (tx, rx) = mpsc::channel();
        let (i, info) = (id.to_string(), Info { name: "App".into(), size: (480., 360.), ..Default::default() });
        std::thread::spawn(move || {
            let r = crate::sse::find(&i).map_err(|e| (Info { name: "App".into(), ..Default::default() }, e)).and_then(|p| match App::prepare(&p) {
                Ok(m) => Ok((p, m)),
                Err(e) => Err((p.info, e)),
            });
            let _ = tx.send(r);
        });
        Sse { id: id.into(), info, stage: Stage::Wait(rx, 0.), title: String::new(), wants: vec![] }
    }
    /// The size of the whole window for an app whose inside is `s`.
    pub fn size(th: &Theme, s: (f32, f32)) -> (f32, f32) {
        (s.0, s.1 + strip(th))
    }
    /// True when it is done getting ready, so the window should draw.
    pub fn fresh(&mut self) -> bool {
        let Stage::Wait(rx, _) = &self.stage else { return false };
        match rx.try_recv() {
            Ok(Ok((p, m))) => {
                self.info = p.info.clone();
                self.stage = match App::open(&p, &m) {
                    Ok(a) => Stage::Runs(Box::new(a)),
                    Err(e) => Stage::Over(e),
                };
                true
            }
            Ok(Err((i, e))) => {
                self.info = i;
                self.stage = Stage::Over(e);
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(_) => {
                self.stage = Stage::Over("This app couldn't be made ready.".into());
                true
            }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        self.fresh();
        let th = ui.cx.th.clone();
        let q = begin(ui, w, h, ui.i.focused, th.win);
        let top = strip(&th);
        let name = if self.title.is_empty() { self.info.name.clone() } else { self.title.clone() };
        let act = if th.fam != Fam::Mac {
            ui.c.rect(r(q.x, q.y, q.w, top), th.toolbar);
            ui.c.text(r(q.x + 14., q.y, q.w - 160., top), &fit(&name, F(12.5, REG), q.w - 170., false), F(12.5, if th.fam == Fam::Gnome { BOLD } else { REG }), th.text, if th.fam == Fam::Win7 || th.eleven || th.fam == Fam::Win10 { Al::L } else { Al::C });
            ui.buttons(q, q.y + top / 2., ui.i.focused, true)
        } else if th.flat() {
            let b = r(q.x, q.y, q.w, top);
            bar(ui, b);
            super::settings::grid::title(ui, b, &name, "", th.text.a(0.85));
            ui.lights(q.x + 8., q.y + 11., ui.i.focused)
        } else {
            let x = lights_at(&th).0.min(16.);
            ui.c.text(r(q.x + 80., q.y, q.w - 160., top), &fit(&name, F(13., SEMI), q.w - 170., false), F(13., SEMI), th.text.a(if ui.i.focused { 0.85 } else { 0.45 }), Al::C);
            ui.lights(q.x + x, q.y + top / 2., ui.i.focused)
        };
        if act == 0 && ui.i.dbl && r(q.x + 80., q.y, q.w - 220., top).has(ui.i.mouse) {
            end(ui, q);
            return 3;
        }
        let a = r(q.x, q.y + top, q.w, q.h - top);
        match &mut self.stage {
            Stage::Wait(_, t) => {
                *t += ui.dt;
                // most are there before anybody could read this
                if *t > 0.25 {
                    let s = (*t * 2.4).sin() * 0.5 + 0.5;
                    ui.c.sym_w("package-open", a.cx(), a.cy() - 26., 40., th.accent.a(0.55 + 0.45 * s), 1.6);
                    ui.c.text(r(a.x, a.cy() + 8., a.w, 22.), "Getting it ready for this computer…", F(13., MED), th.text2, Al::C);
                }
                ui.m.animating = true
            }
            Stage::Runs(app) => match app.draw(ui, a) {
                Ok(l) => {
                    for w in l {
                        match w {
                            Wish::Title(t) => self.title = t,
                            Wish::Notify(t, b) => self.wants.push(Effect::Notify(self.info.name.clone(), t, b)),
                            Wish::Open(u) => self.wants.push(Effect::Open(u)),
                            Wish::SignIn => ui.cx.send(ask_name(&self.info)),
                            Wish::Copy(t) => ui.cx.send(Cmd::CopyText(t)),
                        }
                    }
                }
                Err(e) => {
                    ui.c.rect(a, th.win);
                    ui.m.animating = true;
                    self.stage = Stage::Over(e)
                }
            },
            Stage::Over(e) => {
                let red = if th.dark { rgb(0xff6961) } else { rgb(0xd9322b) };
                ui.c.sym_w("circle-x", a.cx(), a.cy() - 62., 38., red, 1.7);
                ui.c.text(r(a.x + 20., a.cy() - 34., a.w - 40., 24.), &fit(&format!("{} stopped", self.info.name), F(16., BOLD), a.w - 40., false), F(16., BOLD), th.text, Al::C);
                ui.c.para(r(a.x + 30., a.cy() - 6., a.w - 60., 36.), &format!("{e} Nothing else was affected."), F(12.5, REG), th.text2, 17., 2, Al::C);
                let e = R::center(a.cx(), a.cy() + 56., 124., if th.fam == Fam::Mac { 26. } else { 30. });
                if ui.button(hid("sse-again", 0), e, "Open Again", true) {
                    let id = self.id.clone();
                    *self = Sse { info: self.info.clone(), ..Sse::new(&id) };
                    ui.m.animating = true
                }
            }
        }
        end(ui, q);
        act
    }
}
/// The question whether an app may know the account's name.
fn ask_name(i: &crate::sse::Info) -> Cmd {
    let signed = crate::sender::get().is_some_and(|e| e.view.lock().unwrap().phase == crate::sender::engine::Phase::Ready);
    if !signed { return Cmd::Show(Popup::Alert("Sign in with Simple".into(), format!("{} would like to know who you are. You need a Simple account for that.", i.name), "Set Up…".into(), Box::new(Cmd::Settings("Simple Account".into())))) }
    Cmd::Show(Popup::Alert(format!("Sign in to {} with Simple?", i.name), "It gets your name with its number, and nothing else: no password, no messages, no birthday, no key. You can take it back in Settings under Simple Account.".into(), "Sign In".into(), Box::new(Cmd::App("sse-name".into(), format!("{}\n{}", i.id, i.name)))))
}
