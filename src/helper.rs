//! Little helpers that watch the clock: a break now and then, a word when the battery is charged enough, and the
//! dark screen with the time when nobody is there.
use crate::config::Config;
use crate::sys::Sys;
use std::time::{Duration, Instant};

pub struct Helpers {
    last: Instant,
    /// How long someone has been at it without a pause
    worked: Duration,
    told: bool,
}
impl Default for Helpers {
    fn default() -> Self {
        Helpers { last: Instant::now(), worked: Duration::ZERO, told: false }
    }
}
/// What there is to say or do.
#[derive(Debug, PartialEq)]
pub enum Hint {
    Break(u32),
    Charged(u8),
    Dark,
    Saver,
}
impl Helpers {
    /// Called about once a second. `idle` is how long nobody has touched anything, `busy` that a game, a film or a
    /// page of ours has the whole screen.
    pub fn tick(&mut self, c: &Config, s: &Sys, idle: Duration, busy: bool) -> Vec<Hint> {
        let gone = self.last.elapsed();
        self.last = Instant::now();
        self.step(c, s, idle, busy, gone)
    }
    fn step(&mut self, c: &Config, s: &Sys, idle: Duration, busy: bool, gone: Duration) -> Vec<Hint> {
        let mut v = vec![];
        // after a sleep, or a few minutes away, the pause has happened by itself
        if idle > Duration::from_secs(240) || gone > Duration::from_secs(120) {
            self.worked = Duration::ZERO
        } else {
            self.worked += gone
        }
        if c.breaks > 0 && !busy && !c.quiet() && self.worked >= Duration::from_secs(c.breaks as u64 * 60) {
            self.worked = Duration::ZERO;
            v.push(Hint::Break(c.breaks))
        }
        match s.battery {
            Some((p, true)) if p >= 80 && c.unplug && !self.told => {
                self.told = true;
                v.push(Hint::Charged(p))
            }
            Some((p, on)) if !on || p < 78 => self.told = false,
            _ => {}
        }
        let plugged = s.battery.is_none_or(|b| b.1);
        if !c.saver.is_empty() && !busy && plugged && idle >= Duration::from_secs(c.saver_after.max(1) as u64 * 60) { v.push(Hint::Saver) }
        else if c.aod && !busy && (plugged || c.aod_battery) && idle >= Duration::from_secs(c.aod_after.max(1) as u64 * 60) {
            v.push(Hint::Dark)
        }
        v
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_things_once_and_at_the_right_time() {
        let mut h = Helpers::default();
        let s1 = Duration::from_secs(1);
        let mut c = Config { breaks: 20, unplug: true, aod: true, aod_after: 5, ..Default::default() };
        let mut s = Sys { battery: Some((79, true)), ..Default::default() };
        let mut n = 0;
        for _ in 0..1200 {
            n += h.step(&c, &s, Duration::ZERO, false, s1).len()
        }
        assert_eq!(n, 1, "one break in twenty minutes");
        s.battery = Some((80, true));
        assert_eq!(h.step(&c, &s, Duration::ZERO, false, s1), [Hint::Charged(80)]);
        assert!(h.step(&c, &s, Duration::ZERO, false, s1).is_empty());
        assert_eq!(h.step(&c, &s, Duration::from_secs(300), false, s1), [Hint::Dark]);
        assert!(h.step(&c, &s, Duration::from_secs(300), true, s1).is_empty(), "not over a film");
        s.battery = Some((50, false));
        assert!(h.step(&c, &s, Duration::from_secs(300), false, s1).is_empty(), "not on battery");
        c.aod_battery = true;
        assert_eq!(h.step(&c, &s, Duration::from_secs(300), false, s1), [Hint::Dark]);
    }
}
