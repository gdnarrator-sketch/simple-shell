//! A window for one video: the picture, and the glass controls over it.
use super::player::*;
use super::window;
use crate::config::Fam;
use crate::gfx::*;
use crate::sys::*;
use crate::ui::*;
use std::sync::Arc;

pub const ENDINGS: &[&str] = &["mp4", "m4v", "mov", "mkv", "avi", "wmv", "webm"];
/// Whether a file is a video this window is for, going by its name.
pub fn plays(path: &str) -> bool {
    crate::plat::REELS && path.rsplit_once('.').is_some_and(|x| ENDINGS.contains(&x.1.to_lowercase().as_str()))
}
/// What plays the video. Windows' own player stands behind it.
pub trait Reel {
    /// The size of the picture, once it is known
    fn size(&self) -> Option<(u32, u32)>;
    /// The picture that is due now, in `w` by `h` pixels, if it is a new one
    fn picture(&mut self, w: u32, h: u32) -> Option<Arc<Pixmap>>;
    /// Where it is, how long it is, whether it is playing
    fn now(&self) -> (f32, f32, bool);
    fn ask(&mut self, a: Ask);
    fn speed(&mut self, v: f32);
    /// It can't be played
    fn bad(&self) -> bool;
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Way {
    #[default]
    Window,
    Full,
    Small,
}
pub struct Movie {
    pub path: String,
    pub way: Way,
    /// Another size it wants, for the window to follow
    pub want: Option<Way>,
    /// Where the window was before it filled the screen or got small
    pub was: Option<(i32, i32, i32, i32)>,
    /// The shape of the picture became known: the window can take it on
    pub shape: Option<(u32, u32)>,
    shaped: bool,
    reel: Option<Box<dyn Reel>>,
    film: Film,
    player: Player,
}
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Movie {
    fn drop(&mut self) { if self.reel.is_some() && self.film.len > 0. { super::suite::player::remember(&self.path, self.film.pos, self.film.len) } }
}
impl Movie {
    pub const SIZE: (f32, f32) = (900., 552.);
    pub fn new(path: &str) -> Movie {
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut m = Movie::with(path, name, crate::plat::reel(path));
        // it goes on where it was left
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(t), Some(r)) = (super::suite::player::left_at(path), &mut m.reel) { r.ask(Ask::Seek(t)) }
        m
    }
    pub fn with(path: &str, name: String, reel: Option<Box<dyn Reel>>) -> Movie {
        Movie { path: path.into(), way: Way::Window, want: None, was: None, shape: None, shaped: false, reel, film: Film { name, playing: true, volume: 0.8, speed: 1., ..Default::default() }, player: Player::default() }
    }
    pub fn name(&self) -> &str {
        &self.film.name
    }
    /// From the menu behind the arrows.
    pub fn say(&mut self, what: &str) {
        if let Some(v) = what.strip_prefix("speed ").and_then(|v| v.parse::<f32>().ok()).filter(|v| SPEEDS.contains(v)) {
            self.film.speed = v;
            if let Some(r) = &mut self.reel { r.speed(v) }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, w: f32, h: f32) -> u8 {
        let th = ui.cx.th.clone();
        let full = self.way == Way::Full;
        let q = if full { r(0., 0., w, h) } else { window::begin(ui, w, h, ui.i.focused, rgb(0x0b0b0c)) };
        let mut act = 0;
        let bar = if self.way == Way::Window { 36. } else { 0. };
        if bar > 0. {
            let b = r(q.x, q.y, q.w, bar);
            ui.c.rect(b, rgb(0x1d1d20));
            let keep = (ui.cx.th.text, ui.cx.th.text2, ui.cx.th.dark);
            (ui.cx.th.text, ui.cx.th.text2, ui.cx.th.dark) = (Col::WHITE, Col::WHITE.a(0.6), true);
            act = ui.buttons(b, b.cy(), ui.i.focused, true);
            let (l, e) = ui.button_room(true);
            let side = l.max(e) + 10.;
            let f = F(13., if th.fam == Fam::Mac { SEMI } else { REG });
            ui.c.text(r(b.x + side, b.y, b.w - 2. * side, b.h), &fit(&self.film.name, f, b.w - 2. * side, true), f, Col::WHITE.a(0.86), Al::C);
            (ui.cx.th.text, ui.cx.th.text2, ui.cx.th.dark) = keep
        }
        let v = r(q.x, q.y + bar, q.w, q.h - bar);
        match &mut self.reel {
            Some(m) if !m.bad() => {
                (self.film.pos, self.film.len, self.film.playing) = m.now();
                if let Some((a, b)) = m.size() {
                    let k = (v.w / a as f32).min(v.h / b as f32) * ui.c.s;
                    let (pw, ph) = ((a as f32 * k).round().max(2.) as u32, (b as f32 * k).round().max(2.) as u32);
                    if let Some(p) = m.picture(pw, ph) { self.film.frame = Some(p) }
                    if !std::mem::replace(&mut self.shaped, true) { self.shape = Some((a, b)) }
                }
                self.player.draw(ui, v, 0., &self.film, match self.way { Way::Window => Place::Page, Way::Full => Place::Full, Way::Small => Place::Small });
                for a in std::mem::take(&mut self.player.asks) {
                    match a {
                        Ask::Full => self.want = Some(if full { Way::Window } else { Way::Full }),
                        Ask::Small => self.want = Some(if self.way == Way::Small { Way::Window } else { Way::Small }),
                        a => {
                            if let Ask::Volume(l, off) = a { (self.film.volume, self.film.muted) = (l, off) }
                            m.ask(a)
                        }
                    }
                }
                // as often as films change their picture
                ui.m.blink = true;
                ui.m.pace = if self.film.playing { 0.016 } else { 0.10 };
            }
            _ => {
                ui.c.rect(v, rgb(0x0b0b0c));
                ui.c.sym_w("film", v.cx(), v.cy() - 40., 44., Col::WHITE.a(0.4), 1.5);
                ui.c.text(R::center(v.cx(), v.cy() + 8., v.w - 40., 20.), "Windows can't play this video", F(15., SEMI), Col::WHITE.a(0.9), Al::C);
                ui.c.text(R::center(v.cx(), v.cy() + 30., v.w - 40., 18.), "Another app may know its format.", F(12.5, REG), Col::WHITE.a(0.6), Al::C);
                if ui.button(hid("mvopen", 0), R::center(v.cx(), v.cy() + 66., 150., 28.), "Open With…", true) {
                    ui.cx.send(Cmd::OpenWith(self.path.clone()))
                }
                if self.way != Way::Window && (ui.key(Key::Esc) || ui.i.pressed) { self.want = Some(Way::Window) }
            }
        }
        if !full { window::end(ui, q) }
        act
    }
}
