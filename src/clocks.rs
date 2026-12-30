//! What the Clock app knows: cities and their time, where the sun stands, alarms, timers and the stopwatch.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, PartialEq, Debug)]
pub struct City {
    pub name: &'static str,
    pub land: &'static str,
    pub lat: f32,
    pub lon: f32,
    rule: &'static str,
}
/// Every city that can be picked, from A to Z.
pub fn cities() -> &'static [City] {
    static C: OnceLock<Vec<City>> = OnceLock::new();
    C.get_or_init(|| {
        include_str!("../assets/clock/cities.txt").lines().filter_map(|l| {
            let mut p = l.split('|');
            Some(City { name: p.next()?, land: p.next()?, lat: p.next()?.parse().ok()?, lon: p.next()?.parse().ok()?, rule: p.next()? })
        }).collect()
    })
}
pub fn city(key: &str) -> Option<&'static City> {
    let (n, l) = key.split_once('|')?;
    cities().iter().find(|c| c.name == n && c.land == l)
}
/// Letters without their accents, for searching.
pub fn plain(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfkd().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect::<String>().to_lowercase()
}
/// "+5:30" of a rule, as seconds, with the sign turned round: these rules count westward.
fn shift(s: &mut &str) -> i32 {
    let (k, r) = match s.as_bytes().first() { Some(b'-') => (1, &s[1..]), Some(b'+') => (-1, &s[1..]), _ => (-1, *s) };
    let n = r.find(|c: char| !c.is_ascii_digit() && c != ':').unwrap_or(r.len());
    let mut t = 0;
    for (i, p) in r[..n].split(':').enumerate() { t += p.parse::<i32>().unwrap_or(0) * [3600, 60, 1][i.min(2)] }
    *s = &r[n..];
    k * t
}
fn word(s: &mut &str) {
    let n = if s.starts_with('<') { s.find('>').map_or(s.len(), |i| i + 1) } else { s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len()) };
    *s = &s[n..]
}
/// The day "M3.2.0/2" means in a year: seconds since 1970, in the time of the wall.
fn turn(s: &str, year: i32) -> Option<i64> {
    use chrono::{Datelike, NaiveDate};
    let (d, mut t) = s.split_once('/').map_or((s, "2"), |x| x);
    let mut p = d.strip_prefix('M')?.split('.').map(|v| v.parse::<u32>().ok());
    let (m, w, wd) = (p.next()??, p.next()??, p.next()??);
    let first = NaiveDate::from_ymd_opt(year, m, 1)?;
    let mut day = 1 + (wd + 7 - first.weekday().num_days_from_sunday()) % 7 + 7 * (w - 1);
    while NaiveDate::from_ymd_opt(year, m, day).is_none() { day -= 7 }
    Some(NaiveDate::from_ymd_opt(year, m, day)?.and_hms_opt(0, 0, 0)?.and_utc().timestamp() - shift(&mut t) as i64)
}
impl City {
    pub fn key(&self) -> String {
        format!("{}|{}", self.name, self.land)
    }
    /// Seconds ahead of the world's time at a moment.
    pub fn ahead(&self, at: i64) -> i32 {
        let mut s = self.rule;
        word(&mut s);
        let std = shift(&mut s);
        if s.is_empty() {
            return std;
        }
        word(&mut s);
        let dst = if s.starts_with(',') { std + 3600 } else { shift(&mut s) };
        let mut p = s.trim_start_matches(',').split(',');
        let year = chrono::DateTime::from_timestamp(at + std as i64, 0).map_or(2027, |d| chrono::Datelike::year(&d));
        let (Some(a), Some(b)) = (p.next().and_then(|r| turn(r, year)), p.next().and_then(|r| turn(r, year))) else { return std };
        let (a, b) = (a - std as i64, b - dst as i64);
        let on = if a < b { at >= a && at < b } else { at >= a || at < b };
        if on { dst } else { std }
    }
}
/// Where the sun stands straight above: how far north, and the angle the world has turned, both in radians.
pub fn sun(at: i64) -> (f32, f32) {
    let d = (at - 946_728_000) as f64 / 86400.;
    let g = (357.529 + 0.98560028 * d).to_radians();
    let q = 280.459 + 0.98564736 * d;
    let l = (q + 1.915 * g.sin() + 0.020 * (2. * g).sin()).to_radians();
    let e = (23.439 - 0.00000036 * d).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos());
    let sid = (280.46061837 + 360.98564736629 * d).to_radians();
    ((e.sin() * l.sin()).asin() as f32, ((ra - sid).rem_euclid(std::f64::consts::TAU)) as f32)
}
/// How high the sun is, as a sine, at a place given in degrees.
pub fn height(s: (f32, f32), lat: f32, lon: f32) -> f32 {
    let (a, h) = (lat.to_radians(), lon.to_radians() - s.1);
    a.sin() * s.0.sin() + a.cos() * s.0.cos() * h.cos()
}
/// When the sun comes up and goes down on the day of `at` there. None where it does neither.
pub fn sunrise(c: &City, at: i64) -> Option<(i64, i64)> {
    let off = c.ahead(at) as i64;
    let noon = (at + off).div_euclid(86400) * 86400 + 43200 - off;
    // the sun's middle is a little under the edge of the sky when its rim shows
    let up = |t: i64| height(sun(t), c.lat, c.lon) + 0.01454;
    // the highest point of the day, near noon
    let top = (0..=72).map(|i| noon + (i - 36) * 600).max_by(|a, b| up(*a).total_cmp(&up(*b)))?;
    if up(top) < 0. { return None }
    let find = |k: i64| {
        let (mut a, mut b) = (0i64, 43200i64);
        if up(top + k * b) > 0. { return None }
        while b - a > 20 {
            let m = (a + b) / 2;
            if up(top + k * m) > 0. { a = m } else { b = m }
        }
        Some(top + k * a)
    };
    Some((find(-1)?, find(1)?))
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Alarm {
    pub id: u64,
    pub h: u32,
    pub m: u32,
    pub name: String,
    /// One bit for each day, from Sunday. None: only once
    pub days: u8,
    pub on: bool,
    pub snooze: bool,
    pub sound: String,
    /// When it rings next, in milliseconds; set while it is on
    pub next: i64,
}
impl Default for Alarm {
    fn default() -> Self {
        Alarm { id: 0, h: 7, m: 0, name: String::new(), days: 0, on: true, snooze: true, sound: "ripple".into(), next: 0 }
    }
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    pub id: u64,
    pub name: String,
    pub sound: String,
    /// Milliseconds
    pub total: i64,
    /// When it ends, or what is left while it waits
    pub end: i64,
    pub left: Option<i64>,
}
impl Timer {
    pub fn left(&self, now: i64) -> i64 {
        self.left.unwrap_or(self.end - now).max(0)
    }
    pub fn hold(&mut self, now: i64) {
        match self.left.take() {
            Some(l) => self.end = now + l,
            None => self.left = Some(self.left(now)),
        }
    }
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Watch {
    /// When it was started, while it runs
    pub since: Option<i64>,
    pub done: i64,
    /// The time at the end of each lap
    pub laps: Vec<i64>,
}
impl Watch {
    pub fn now(&self, now: i64) -> i64 {
        self.done + self.since.map_or(0, |s| (now - s).max(0))
    }
    pub fn press(&mut self, now: i64) {
        self.done = self.now(now);
        self.since = if self.since.is_some() { None } else { Some(now) }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Clocks {
    pub cities: Vec<String>,
    pub alarms: Vec<Alarm>,
    pub timers: Vec<Timer>,
    pub watch: Watch,
    /// The stopwatch stays in front of everything, and where
    pub float: bool,
    pub at: Option<(f32, f32)>,
    /// What the last new timer was set to, in seconds
    pub last: u32,
    pub sound: String,
}
impl Default for Clocks {
    fn default() -> Self {
        Clocks { cities: ["New York|United States", "London|United Kingdom", "Tokyo|Japan"].map(String::from).into(), alarms: vec![], timers: vec![], watch: Default::default(), float: false, at: None, last: 900, sound: "ripple".into() }
    }
}
/// What rings now.
#[derive(Clone, PartialEq, Debug)]
pub struct Ring {
    pub id: u64,
    pub timer: bool,
    pub name: String,
    pub sound: String,
    /// May ring again in nine minutes; for a timer, may start over
    pub again: bool,
}
/// The next moment it is `h`:`m` on one of `days`, after `now`. `zone` tells how far this place is ahead.
pub fn next(h: u32, m: u32, days: u8, now: i64, zone: impl Fn(i64) -> i32) -> i64 {
    let s = now.div_euclid(1000);
    let off = zone(s) as i64;
    let day = (s + off).div_euclid(86400);
    for d in day..day + 9 {
        // the first of January 1970 was a Thursday
        if days != 0 && days >> (d + 4).rem_euclid(7) & 1 == 0 {
            continue;
        }
        let wall = d * 86400 + h as i64 * 3600 + m as i64 * 60;
        let t = wall - zone(wall - off) as i64;
        if t > s {
            return t * 1000;
        }
    }
    0
}
impl Clocks {
    pub fn set(&mut self, mut a: Alarm, now: i64, zone: impl Fn(i64) -> i32) {
        a.next = if a.on { next(a.h, a.m, a.days, now, zone) } else { 0 };
        if a.id == 0 { a.id = now as u64 }
        self.alarms.retain(|x| x.id != a.id);
        self.alarms.push(a);
        self.alarms.sort_by_key(|a| (a.h, a.m))
    }
    pub fn count(&mut self, secs: u32, name: &str, sound: &str, now: i64) {
        self.timers.push(Timer { id: now as u64, name: name.trim().into(), sound: sound.into(), total: secs as i64 * 1000, end: now + secs as i64 * 1000, left: None });
        self.last = secs;
        self.sound = sound.into()
    }
    /// Whether there is anything to wait for, so that asking costs nothing when there isn't.
    pub fn waits(&self) -> bool {
        self.alarms.iter().any(|a| a.on) || self.timers.iter().any(|t| t.left.is_none())
    }
    /// What is due. An alarm from while the PC was off or asleep still rings if it is less than an hour old.
    pub fn due(&mut self, now: i64, zone: impl Fn(i64) -> i32) -> Vec<Ring> {
        let mut v = vec![];
        for a in self.alarms.iter_mut().filter(|a| a.on && a.next > 0 && a.next <= now) {
            if now - a.next < 3_600_000 {
                v.push(Ring { id: a.id, timer: false, name: if a.name.is_empty() { "Alarm".into() } else { a.name.clone() }, sound: a.sound.clone(), again: a.snooze })
            }
            if a.days == 0 { (a.on, a.next) = (false, 0) } else { a.next = next(a.h, a.m, a.days, now, &zone) }
        }
        self.timers.retain(|t| {
            let end = t.left.is_none() && t.end <= now;
            if end && now - t.end < 3_600_000 {
                v.push(Ring { id: t.total as u64, timer: true, name: if t.name.is_empty() { "Timer".into() } else { t.name.clone() }, sound: t.sound.clone(), again: true })
            }
            !end
        });
        v
    }
    /// Nine more minutes.
    pub fn snooze(&mut self, id: u64, now: i64) {
        if let Some(a) = self.alarms.iter_mut().find(|a| a.id == id) { (a.on, a.next) = (true, now + 540_000) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> i64 {
        chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp()
    }
    #[test]
    fn cities_know_their_time() {
        assert!(cities().len() > 500 && cities().iter().all(|c| c.lat.abs() <= 90. && c.lon.abs() <= 180. && !c.rule.is_empty()));
        let a = |k: &str, at: &str| city(k).unwrap_or_else(|| panic!("{k}")).ahead(t(at)) as f32 / 3600.;
        for (k, w, s) in [("New York|United States", -5., -4.), ("London|United Kingdom", 0., 1.), ("Tokyo|Japan", 9., 9.), ("Sydney|Australia", 11., 10.), ("Mumbai|India", 5.5, 5.5), ("St John’s|Canada", -3.5, -2.5), ("Santiago|Chile", -3., -4.), ("Dublin|Ireland", 0., 1.), ("Nuuk|Greenland", -2., -1.), ("Cupertino|United States", -8., -7.), ("Phoenix|United States", -7., -7.), ("Tehran|Iran", 3.5, 3.5)] {
            assert_eq!((a(k, "2027-01-15T12:00:00Z"), a(k, "2026-07-15T12:00:00Z")), (w, s), "{k}")
        }
        // the hour of the change itself: the second Sunday of March, two in the morning
        assert_eq!((a("New York|United States", "2027-03-14T06:59:59Z"), a("New York|United States", "2027-03-14T07:00:00Z")), (-5., -4.));
        assert_eq!((a("New York|United States", "2026-11-01T05:59:59Z"), a("New York|United States", "2026-11-01T06:00:00Z")), (-4., -5.));
    }
    #[test]
    fn the_sun_keeps_its_hours() {
        let c = city("New York|United States").unwrap();
        let (a, b) = sunrise(c, t("2026-12-29T17:00:00Z")).unwrap();
        // 7:19 and 4:37 on that day
        assert!((a - t("2026-12-29T12:19:00Z")).abs() < 150 && (b - t("2026-12-29T21:37:00Z")).abs() < 150, "{} {}", a - t("2026-12-29T12:19:00Z"), b - t("2026-12-29T21:37:00Z"));
        assert!(sunrise(city("Longyearbyen|Svalbard & Jan Mayen").unwrap_or(city("Tromsø|Norway").unwrap()), t("2026-12-29T12:00:00Z")).is_none());
        assert!((sun(t("2026-06-21T12:00:00Z")).0.to_degrees() - 23.43).abs() < 0.02);
    }
    #[test]
    fn alarms_and_timers_ring() {
        let z = |_: i64| -18000;
        // a Tuesday, 19:15 in New York
        let now = t("2026-12-30T00:15:00Z") * 1000;
        let at = |h, m, d| next(h, m, d, now, z) - now;
        assert_eq!((at(19, 16, 0), at(19, 15, 0), at(7, 0, 0)), (60_000, 86_400_000, (11 * 60 + 45) * 60_000));
        // only on Mondays
        assert_eq!(at(19, 16, 0b10), 6 * 86_400_000 + 60_000);
        let mut c = Clocks::default();
        c.set(Alarm { h: 19, m: 16, name: "Bread".into(), ..Default::default() }, now, z);
        c.count(30, "", "knock", now);
        assert!(c.waits() && c.due(now + 29_000, z).is_empty());
        let r = c.due(now + 30_000, z);
        assert_eq!((r[0].name.as_str(), r[0].timer, c.timers.len()), ("Timer", true, 0));
        let r = c.due(now + 60_000, z);
        assert_eq!((r[0].name.as_str(), c.alarms[0].on, c.waits()), ("Bread", false, false));
        c.snooze(r[0].id, now + 61_000);
        assert_eq!(c.due(now + 61_000 + 540_000, z).len(), 1);
        // the PC was off all night: too late to ring
        c.set(Alarm { h: 7, m: 0, days: 0x7f, ..Default::default() }, now, z);
        assert!(c.due(now + 20 * 3_600_000, z).is_empty() && c.waits());
        let mut w = Watch::default();
        w.press(1000);
        w.press(3500);
        w.press(9000);
        assert_eq!((w.now(9250), w.since.is_some()), (2750, true));
        let mut t = Timer { total: 5000, end: 5000, ..Default::default() };
        t.hold(2000);
        assert_eq!(t.left(9999), 3000);
        t.hold(10_000);
        assert_eq!((t.end, t.left(11_000)), (13_000, 2000));
    }
}
