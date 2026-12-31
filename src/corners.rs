//! Hot corners: what happens when the pointer rests in a corner of the screen.
use crate::sys::{Cmd, Popup};
use std::time::{Duration, Instant};

/// Top left, top right, bottom left, bottom right.
pub const NAMES: [&str; 4] = ["Top left", "Top right", "Bottom left", "Bottom right"];
/// The names of the choices, and whether only Windows has it.
pub const ACTS: &[(&str, &str, bool)] = &[
    ("", "Nothing", false),
    ("mission", "Show All Windows", false),
    ("desktop", "Desktop", false),
    ("apps", "Apps", false),
    ("search", "Search", false),
    ("control", "Control Center", false),
    ("notes", "Notifications", false),
    ("clips", "Clipboard", true),
    ("ribbon", "Time Ribbon", true),
    ("pack", "Pack This Desktop", true),
    ("shot", "Screenshot", true),
    ("stage", "Stage Manager", true),
    ("aod", "Always On Display", false),
    ("lock", "Lock Screen", false),
    ("sleep", "Put to Sleep", false),
];
pub fn name(id: &str) -> &'static str {
    ACTS.iter().find(|a| a.0 == id).map_or("Nothing", |a| a.1)
}
/// The desktop is not among these: whether windows go or come back depends on what is open.
pub fn cmd(id: &str, stage: bool) -> Option<Cmd> {
    Some(match id {
        "mission" => Cmd::Show(Popup::MissionControl),
        "apps" => Cmd::Show(Popup::Launchpad),
        "search" => Cmd::Show(Popup::Spotlight),
        "control" => Cmd::Show(Popup::Control),
        "notes" => Cmd::Show(Popup::Notifications),
        "clips" => Cmd::Show(Popup::Clips),
        "ribbon" | "pack" => Cmd::App(id.into(), String::new()),
        "shot" => Cmd::Shot(String::new()),
        "stage" => Cmd::Stage(!stage),
        "aod" => Cmd::Aod,
        "lock" => Cmd::Lock,
        "sleep" => Cmd::Sleep,
        _ => return None,
    })
}
pub fn corner(p: (i32, i32), s: (i32, i32)) -> Option<usize> {
    let (l, r, t, b) = (p.0 <= 1, p.0 >= s.0 - 2, p.1 <= 1, p.1 >= s.1 - 2);
    // a second screen goes on past the edge
    if p.0 < -1 || p.1 < -1 || p.0 > s.0 || p.1 > s.1 {
        return None;
    }
    match (l, r, t, b) {
        (true, _, true, _) => Some(0),
        (_, true, true, _) => Some(1),
        (true, _, _, true) => Some(2),
        (_, true, _, true) => Some(3),
        _ => None,
    }
}
/// Tells a visit from a pointer that only rushes past.
#[derive(Default)]
pub struct Watch {
    at: Option<(usize, Instant)>,
    done: bool,
}
impl Watch {
    /// `free` is false while a button is held or something fills the screen.
    pub fn step(&mut self, c: Option<usize>, free: bool, now: Instant) -> Option<usize> {
        let Some(c) = c.filter(|_| free) else {
            // whoever lets go of a button in a corner didn't mean it: the pointer has to leave first
            if c.is_none() {
                *self = Default::default()
            } else {
                self.done = true
            }
            return None;
        };
        match self.at {
            Some((k, t)) if k == c => {
                if !self.done && now - t >= Duration::from_millis(110) {
                    self.done = true;
                    return Some(c);
                }
            }
            _ => self.at = Some((c, now)),
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_visit_counts_once() {
        let s = (1920, 1080);
        assert_eq!([(0, 0), (1919, 0), (0, 1079), (1919, 1079), (900, 0), (1925, 0)].map(|p| corner(p, s)), [Some(0), Some(1), Some(2), Some(3), None, None]);
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut w = Watch::default();
        assert_eq!(w.step(Some(1), true, t), None);
        assert_eq!(w.step(Some(1), true, t + ms(40)), None);
        assert_eq!(w.step(Some(1), true, t + ms(120)), Some(1));
        assert_eq!(w.step(Some(1), true, t + ms(900)), None);
        w.step(None, true, t + ms(950));
        w.step(Some(1), true, t + ms(1000));
        assert_eq!(w.step(Some(1), true, t + ms(1200)), Some(1));
        // dropping a window there does nothing
        let mut w = Watch::default();
        w.step(Some(0), false, t);
        w.step(Some(0), true, t + ms(300));
        assert_eq!(w.step(Some(0), true, t + ms(900)), None);
    }
    #[test]
    fn every_choice_does_something() {
        assert!(ACTS.iter().filter(|a| !matches!(a.0, "" | "desktop")).all(|a| cmd(a.0, false).is_some()))
    }
}
