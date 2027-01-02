//! Time zones, calendars and dates as text, both ways. The rules of the zones come from the public time zone database (crate `jiff-tzdb`).
use crate::base::*;
use crate::objc::*;
use crate::{m, msg, os, table};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
const EPOCH: f64 = 978_307_200.;

// ---- zones
struct Rules { at: Vec<(i64, u8)>, kinds: Vec<(i64, bool, String)>, tail: String }
/// Reads one zone of the database (the TZif format, RFC 8536).
fn read(b: &[u8]) -> Option<Rules> {
    let n = |b: &[u8], i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()) as usize);
    let size = |b: &[u8], w: usize| Some(44 + n(b, 32)? * (w + 1) + n(b, 36)? * 6 + n(b, 40)? + n(b, 28)? * (w + 4) + n(b, 24)? + n(b, 20)?);
    if b.get(..4)? != b"TZif" { return None } let (b, w) = if b[4] >= b'2' { (b.get(size(b, 4)?..)?, 8) } else { (b, 4) };
    let (many, kinds, chars) = (n(b, 32)?, n(b, 36)?, n(b, 40)?); let (a, i) = (44, 44 + many * w); let k = i + many; let c = k + kinds * 6;
    let word = |o: usize| { let s = &b[c + o..c + chars]; String::from_utf8_lossy(&s[..s.iter().position(|x| *x == 0).unwrap_or(s.len())]).into_owned() };
    b.get(..size(b, w)?)?;
    let at = (0..many).map(|j| { let p = &b[a + j * w..a + (j + 1) * w]; (if w == 8 { i64::from_be_bytes(p.try_into().unwrap()) } else { i32::from_be_bytes(p.try_into().unwrap()) as i64 }, b[i + j]) }).collect();
    let kinds = (0..kinds).map(|j| { let p = &b[k + j * 6..]; (i32::from_be_bytes(p[..4].try_into().unwrap()) as i64, p[4] != 0, word(p[5] as usize)) }).collect();
    let tail = if w == 8 { String::from_utf8_lossy(&b[size(b, 8)?..]).trim_matches('\n').to_string() } else { String::new() };
    Some(Rules { at, kinds, tail })
}
/// The rule for all years to come, like `EST5EDT,M3.2.0,M11.1.0`.
fn tail(t: &str, at: i64) -> Option<(i64, bool, String)> {
    fn name(s: &mut &str) -> String { if let Some(r) = s.strip_prefix('<') { let e = r.find('>').unwrap_or(r.len()); let n = r[..e].to_string(); *s = r.get(e + 1..).unwrap_or(""); return n } let e = s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len()); let n = s[..e].to_string(); *s = &s[e..]; n }
    fn secs(s: &mut &str) -> Option<i64> { let e = s.find(|c: char| !(c.is_ascii_digit() || c == ':' || c == '-' || c == '+')).unwrap_or(s.len()); let t = &s[..e]; *s = &s[e..]; if t.is_empty() { return None } let neg = t.starts_with('-'); let v = t.trim_start_matches(['-', '+']).split(':').zip([3600, 60, 1]).map(|(a, b)| a.parse::<i64>().unwrap_or(0) * b).sum::<i64>(); Some(if neg { -v } else { v }) }
    let mut s = t; let a = name(&mut s); if a.is_empty() { return None } let off = -secs(&mut s)?; if s.is_empty() { return Some((off, false, a)) }
    let b = name(&mut s); let sum = secs(&mut s).map_or(off + 3600, |v| -v); let mut r = s.trim_start_matches(',').split(',');
    let day = |r: &str, y: i64| -> Option<i64> { let (d, h) = r.split_once('/').unwrap_or((r, "2")); let mut h = h; let h = secs(&mut h)?; let d = if let Some(m) = d.strip_prefix('M') { let v: Vec<i64> = m.split('.').filter_map(|x| x.parse().ok()).collect(); let &[m, w, wd] = &v[..] else { return None }; let first = os::days(y, m, 1); let mut d = first + (wd - (first + 4).rem_euclid(7)).rem_euclid(7) + (w - 1) * 7; let next = if m == 12 { os::days(y + 1, 1, 1) } else { os::days(y, m + 1, 1) }; while d >= next { d -= 7 } d } else if let Some(j) = d.strip_prefix('J') { let j: i64 = j.parse().ok()?; let leap = os::days(y + 1, 1, 1) - os::days(y, 1, 1) == 366; os::days(y, 1, 1) + j - 1 + (leap && j > 59) as i64 } else { os::days(y, 1, 1) + d.parse::<i64>().ok()? }; Some(d * 86400 + h) };
    let (from, to) = (r.next()?, r.next()?); let y = os::date((at + off).div_euclid(86400)).0; let (f, e) = (day(from, y)? - off, day(to, y)? - sum);
    let on = if f < e { at >= f && at < e } else { at >= f || at < e }; Some(if on { (sum, true, b) } else { (off, false, a) })
}
fn rules(n: &str) -> Option<Arc<Rules>> {
    static KEPT: Mutex<Option<HashMap<String, Option<Arc<Rules>>>>> = Mutex::new(None);
    KEPT.lock().unwrap().get_or_insert_default().entry(n.into()).or_insert_with(|| jiff_tzdb::get(n).and_then(|x| read(x.1)).map(Arc::new)).clone()
}
/// `GMT+0530`, `UTC-5` and the like: how far that is.
fn fixed(n: &str) -> Option<i64> {
    let r = n.strip_prefix("GMT").or_else(|| n.strip_prefix("UTC"))?; if r.is_empty() { return Some(0) } let (sign, r) = match r.as_bytes()[0] { b'+' => (1, &r[1..]), b'-' => (-1, &r[1..]), _ => return None };
    let d: String = r.chars().filter(|c| *c != ':').collect(); if d.is_empty() || d.len() > 6 || !d.bytes().all(|b| b.is_ascii_digit()) { return None }
    let g = |a: usize, b: usize| d.get(a..b).map_or(0, |x| x.parse::<i64>().unwrap()); Some(sign * if d.len() <= 2 { g(0, d.len()) * 3600 } else { let k = d.len() - if d.len() > 4 { 4 } else { 2 }; g(0, k) * 3600 + g(k, k + 2) * 60 + if d.len() > 4 { g(k + 2, k + 4) } else { 0 } })
}
fn gmt(off: i64) -> String { if off == 0 { return "GMT".into() } let a = off.abs(); format!("GMT{}{:02}{:02}{}", if off < 0 { '-' } else { '+' }, a / 3600, a / 60 % 60, if a % 60 != 0 { format!("{:02}", a % 60) } else { String::new() }) }
/// How the clocks of a zone stand at a moment: seconds from UTC, whether it is summer time, and the short name. An empty name is the zone of this computer.
pub fn stand(zone: &str, t: i64) -> (i64, bool, String) {
    if zone.is_empty() { let (o, d) = os::zone(t); let n = here(); if n.contains('/') && let Some(r) = rules(n) { let s = by(&r, t); if s.0 == o { return s } } return (o, d, short(o)) }
    if let Some(o) = fixed(zone) { return (o, false, short(o)) } rules(zone).map_or((0, false, "GMT".into()), |r| by(&r, t))
}
fn short(o: i64) -> String { if o == 0 { return "GMT".into() } let a = o.abs(); format!("GMT{}{}{}", if o < 0 { '-' } else { '+' }, a / 3600, if a % 3600 != 0 { format!(":{:02}", a / 60 % 60) } else { String::new() }) }
fn by(r: &Rules, t: i64) -> (i64, bool, String) {
    let i = r.at.partition_point(|x| x.0 <= t); if i == r.at.len() && let Some(x) = tail(&r.tail, t) { return x }
    let k = if i == 0 { r.kinds.iter().position(|k| !k.1).unwrap_or(0) } else { r.at[i - 1].1 as usize }; r.kinds.get(k).cloned().unwrap_or((0, false, "GMT".into()))
}
/// The name of this computer's zone.
pub fn here() -> &'static str { static N: OnceLock<String> = OnceLock::new(); N.get_or_init(|| { if let Some(z) = std::env::var("FERRY_ZONE").ok().filter(|z| rules(z).is_some()) { return z } iana_time_zone::get_timezone().ok().filter(|z| rules(z).is_some()).unwrap_or_else(|| gmt(os::zone((now() + EPOCH) as i64).0)) }) }
/// The name as macOS writes it, when there is such a zone.
fn known(n: &str) -> Option<String> { if let Some(o) = fixed(n) { return Some(if n == "UTC" { "UTC".into() } else { gmt(o) }) } if let Some(z) = jiff_tzdb::get(n) { return Some(z.0.into()) } None }
const SHORTS: &[(&str, &str)] = &[("ADT", "America/Halifax"), ("AKDT", "America/Juneau"), ("AKST", "America/Juneau"), ("ART", "America/Argentina/Buenos_Aires"), ("AST", "America/Halifax"), ("BDT", "Asia/Dhaka"), ("BRST", "America/Sao_Paulo"), ("BRT", "America/Sao_Paulo"), ("BST", "Europe/London"), ("CAT", "Africa/Harare"), ("CDT", "America/Chicago"), ("CEST", "Europe/Paris"), ("CET", "Europe/Paris"), ("CLST", "America/Santiago"), ("CLT", "America/Santiago"), ("COT", "America/Bogota"), ("CST", "America/Chicago"), ("EAT", "Africa/Addis_Ababa"), ("EDT", "America/New_York"), ("EEST", "Europe/Athens"), ("EET", "Europe/Athens"), ("EST", "America/New_York"), ("GST", "Asia/Dubai"), ("HKT", "Asia/Hong_Kong"), ("HST", "Pacific/Honolulu"), ("ICT", "Asia/Bangkok"), ("IRST", "Asia/Tehran"), ("IST", "Asia/Kolkata"), ("JST", "Asia/Tokyo"), ("KST", "Asia/Seoul"), ("MDT", "America/Denver"), ("MSD", "Europe/Moscow"), ("MSK", "Europe/Moscow"), ("MST", "America/Phoenix"), ("NDT", "America/St_Johns"), ("NST", "America/St_Johns"), ("NZDT", "Pacific/Auckland"), ("NZST", "Pacific/Auckland"), ("PDT", "America/Los_Angeles"), ("PET", "America/Lima"), ("PHT", "Asia/Manila"), ("PKT", "Asia/Karachi"), ("PST", "America/Los_Angeles"), ("SGT", "Asia/Singapore"), ("TRT", "Europe/Istanbul"), ("WAT", "Africa/Lagos"), ("WEST", "Europe/Lisbon"), ("WET", "Europe/Lisbon"), ("WIT", "Asia/Jakarta")];
fn of_short(n: &str) -> Option<String> { if let Some(o) = fixed(n) { return Some(if n == "UTC" { "UTC".into() } else { gmt(o) }) } SHORTS.iter().find(|s| s.0 == n).map(|s| s.1.into()) }
fn zone_id(n: &str) -> Id { autorelease(put("NSTimeZone", Str(n.into()))) }
fn zn(o: Id) -> String { if o == 0 { String::new() } else { own::<Str>(o).0.clone() } }
fn unix(d: Id) -> i64 { if d == 0 { (now() + EPOCH).floor() as i64 } else { (*own::<f64>(d) + EPOCH).floor() as i64 } }
/// When the clocks are set the next time after this moment.
fn change(z: &str, t: i64) -> Option<i64> {
    let z = if z.is_empty() { here() } else { z }; if fixed(z).is_some() { return None } let s = stand(z, t); let (mut a, mut b) = (t, t); let end = t + 370 * 86400;
    loop { b += 7 * 86400; let n = stand(z, b); if (n.0, n.1) != (s.0, s.1) { break } a = b; if b > end { return None } }
    while b - a > 1 { let m = a + (b - a) / 2; let n = stand(z, m); if (n.0, n.1) == (s.0, s.1) { a = m } else { b = m } } Some(b)
}
fn long_zone(z: &str, t: i64, how: i64) -> String {
    let z = if z.is_empty() { here() } else { z }; let (o, d, s) = stand(z, t); let dst = if matches!(how, 2 | 3) { true } else if matches!(how, 0 | 1) { false } else { d };
    let base = match z { "America/New_York" | "America/Toronto" | "America/Detroit" => "Eastern", "America/Chicago" | "America/Winnipeg" => "Central", "America/Denver" | "America/Phoenix" | "America/Boise" | "America/Edmonton" => "Mountain", "America/Los_Angeles" | "America/Vancouver" => "Pacific", "America/Anchorage" | "America/Juneau" => "Alaska", "America/Halifax" => "Atlantic", "Europe/Berlin" | "Europe/Paris" | "Europe/Rome" | "Europe/Madrid" | "Europe/Vienna" | "Europe/Zurich" | "Europe/Amsterdam" | "Europe/Brussels" | "Europe/Stockholm" | "Europe/Oslo" | "Europe/Copenhagen" | "Europe/Prague" | "Europe/Warsaw" | "Europe/Budapest" => "Central European", "Europe/Athens" | "Europe/Helsinki" | "Europe/Kiev" | "Europe/Kyiv" | "Europe/Bucharest" | "Europe/Sofia" => "Eastern European", "Asia/Tokyo" => "Japan", "Asia/Seoul" => "Korean", "Asia/Shanghai" => "China", "Asia/Kolkata" => "India", "Europe/Moscow" => "Moscow", "Australia/Sydney" | "Australia/Melbourne" => "Australian Eastern", _ => "" };
    if matches!(how, 1 | 3 | 5) { return if s.bytes().all(|b| b.is_ascii_alphabetic()) { if how == 5 { s.chars().filter(|c| !matches!(c, 'S' | 'D')).collect() } else { s } } else { short(o) } }
    match z { "GMT" | "UTC" => "Greenwich Mean Time".into(), "Europe/London" => if dst { "British Summer Time".into() } else { "Greenwich Mean Time".into() }, _ if !base.is_empty() => if how == 4 { format!("{base} Time") } else { format!("{base} {} Time", if !dst { "Standard" } else if base.contains("European") { "Summer" } else { "Daylight" }) }, _ => { if o == 0 { "GMT".into() } else { let a = o.abs(); format!("GMT{}{:02}:{:02}", if o < 0 { '-' } else { '+' }, a / 3600, a / 60 % 60) } } }
}

// ---- the calendar. The parts of a date are kept by the number of their unit's bit: 1 era, 2 year, 3 month, 4 day, 5 hour, 6 minute, 7 second, 8 the old week, 9 weekday, 10 which of these weekdays of the month, 11 quarter, 12 week of the month, 13 week of the year, 14 the year that week belongs to, 15 nanoseconds
const UNSET: i64 = i64::MAX; type V = [i64; 16];
#[derive(Clone)] struct Cal { zone: String, first: i64, least: i64, id: String, loc: Id }
impl Default for Cal { fn default() -> Cal { Cal { zone: String::new(), first: 1, least: 1, id: "gregorian".into(), loc: 0 } } }
pub struct Comps { v: V, zone: Option<String>, cal: Id, leap: bool } impl Default for Comps { fn default() -> Comps { Comps { v: [UNSET; 16], zone: None, cal: 0, leap: false } } }
impl Drop for Comps { fn drop(&mut self) { release(self.cal) } }
fn cal(o: Id) -> &'static mut Cal { own(o) } fn cs(o: Id) -> &'static mut Comps { own(o) }
fn month_len(y: i64, m: i64) -> i64 { let (a, b) = if m == 12 { (y + 1, 1) } else { (y, m + 1) }; os::days(a, b, 1) - os::days(y, m, 1) }
fn weekday(d: i64) -> i64 { (d + 4).rem_euclid(7) + 1 }
impl Cal {
    /// Which week a day is in, when weeks are counted from day `from` (the first of a month or of a year).
    fn week(&self, d: i64, from: i64) -> i64 { let lead = (weekday(from) - self.first).rem_euclid(7); let skip = if 7 - lead >= self.least { 0 } else { 1 }; (d - from + lead).div_euclid(7) + 1 - skip }
    fn day_parts(&self, d: i64) -> V {
        let (y, m, da) = os::date(d); let mut v = [0; 16]; v[1] = (y > 0) as i64; v[2] = if y > 0 { y } else { 1 - y }; v[3] = m; v[4] = da; v[9] = weekday(d); v[10] = (da - 1) / 7 + 1; v[11] = (m - 1) / 3 + 1; v[12] = self.week(d, os::days(y, m, 1));
        let w = self.week(d, os::days(y, 1, 1)); let n = self.week(d, os::days(y + 1, 1, 1)); (v[14], v[13]) = if n >= 1 { (y + 1, n) } else if w < 1 { (y - 1, self.week(d, os::days(y - 1, 1, 1))) } else { (y, w) }; v[8] = v[13]; v
    }
    fn parts(&self, t: f64) -> V { let u = t + EPOCH; let s = u.floor() as i64; let l = s + stand(&self.zone, s).0; let mut v = self.day_parts(l.div_euclid(86400)); let q = l.rem_euclid(86400); v[5] = q / 3600; v[6] = q / 60 % 60; v[7] = q % 60; v[15] = ((u - s as f64) * 1e9).round() as i64; v }
    fn local(&self, t: f64) -> i64 { let s = (t + EPOCH).floor() as i64; s + stand(&self.zone, s).0 }
    fn moment(&self, l: i64) -> f64 { let a = stand(&self.zone, l - stand(&self.zone, l).0).0; let s = l - a; let b = stand(&self.zone, s).0; (if a == b { s } else { l - a.min(b) }) as f64 - EPOCH }
    fn day_of(&self, v: &V) -> i64 {
        let g = |i: usize, d: i64| if v[i] == UNSET { d } else { v[i] }; let has = |i: usize| v[i] != UNSET; let y = if g(1, 1) == 0 { 1 - g(2, 1) } else { g(2, 1) };
        let w = if has(13) { v[13] } else { g(8, UNSET) };
        if w != UNSET && !has(3) && !has(4) || has(14) && !has(2) { let y = g(14, y); let jan = os::days(y, 1, 1); let lead = (weekday(jan) - self.first).rem_euclid(7); let one = jan - lead + if 7 - lead >= self.least { 0 } else { 7 }; return one + (if w == UNSET { 1 } else { w } - 1) * 7 + (g(9, self.first) - self.first).rem_euclid(7) }
        let m0 = y * 12 + g(3, if has(11) { (v[11] - 1) * 3 + 1 } else { 1 }) - 1; let (y, m) = (m0.div_euclid(12), m0.rem_euclid(12) + 1); let one = os::days(y, m, 1);
        if !has(4) && has(9) { if has(10) { return if v[10] < 0 { let last = one + month_len(y, m) - 1; last - (weekday(last) - v[9]).rem_euclid(7) + (v[10] + 1) * 7 } else { one + (v[9] - weekday(one)).rem_euclid(7) + (v[10] - 1) * 7 } } if has(12) { let lead = (weekday(one) - self.first).rem_euclid(7); return one - lead + (v[12] - 1) * 7 + if 7 - lead >= self.least { 0 } else { 7 } + (v[9] - self.first).rem_euclid(7) } return one + (v[9] - weekday(one)).rem_euclid(7) }
        one + g(4, 1) - 1
    }
    fn join(&self, v: &V) -> f64 { let g = |i: usize| if v[i] == UNSET { 0 } else { v[i] }; self.moment(self.day_of(v) * 86400 + g(5) * 3600 + g(6) * 60 + g(7)) + g(15) as f64 / 1e9 }
    fn add(&self, t: f64, d: &V) -> f64 {
        let g = |i: usize| if d[i] == UNSET { 0 } else { d[i] }; let (months, days) = ((g(2) + g(14)) * 12 + g(11) * 3 + g(3), g(4) + g(9) + (g(8) + g(10) + g(12) + g(13)) * 7); let mut t = t;
        if months != 0 || days != 0 { let l = self.local(t); let part = (t + EPOCH).rem_euclid(1.); let (y, m, da) = os::date(l.div_euclid(86400)); let m0 = y * 12 + m - 1 + months; let (y, m) = (m0.div_euclid(12), m0.rem_euclid(12) + 1); t = self.moment((os::days(y, m, 1) + da.min(month_len(y, m)) - 1 + days) * 86400 + l.rem_euclid(86400)) + part }
        t + (g(5) * 3600 + g(6) * 60 + g(7)) as f64 + g(15) as f64 / 1e9
    }
    fn plus(&self, t: f64, unit: usize, n: i64) -> f64 { let mut d = [0; 16]; d[if unit == 1 { 2 } else { unit }] = if unit == 1 { n * 10000 } else { n }; self.add(t, &d) }
    fn start(&self, t: f64, unit: usize) -> f64 {
        if matches!(unit, 7 | 15) { return if unit == 7 { t.floor() } else { t } } let l = self.local(t); let d = l.div_euclid(86400); let (y, m, _) = os::date(d);
        if matches!(unit, 5 | 6) { return t - (l.rem_euclid(if unit == 5 { 3600 } else { 60 }) as f64 + (t - t.floor())) }
        let d = match unit { 1 => os::days(1, 1, 1), 2 => os::days(y, 1, 1), 11 => os::days(y, (m - 1) / 3 * 3 + 1, 1), 3 => os::days(y, m, 1), 8 | 12 | 13 => d - (weekday(d) - self.first).rem_euclid(7), 14 => { let mut v = [UNSET; 16]; v[14] = self.day_parts(d)[14]; v[13] = 1; self.day_of(&v) } _ => d };
        self.moment(d * 86400)
    }
    fn span(&self, unit: usize) -> usize { match unit { 9 | 10 => 4, u => u } }
    fn range(&self, small: usize, big: usize, t: f64) -> Option<(i64, i64)> {
        let p = self.parts(t); let y = if p[1] == 0 { 1 - p[2] } else { p[2] }; let (a, b) = (self.start(t, self.span(big)), self.plus(self.start(t, self.span(big)), self.span(big), 1));
        Some(match (small, big) { (4, 3) => (1, month_len(y, p[3])), (4, 2) => (1, os::days(y + 1, 1, 1) - os::days(y, 1, 1)), (4, 11) => (1, ((b - a) / 86400.).round() as i64), (4 | 9, 8 | 12 | 13) | (9, _) => (1, 7), (3, 2) => (1, 12), (3, 11) => ((p[11] - 1) * 3 + 1, 3), (11, 2) => (1, 4), (5, _) if matches!(big, 4 | 9) => (0, 24), (6, 5) | (7, 6) => (0, 60), (15, 7) => (0, 1_000_000_000),
            (12, 3) => { let one = os::days(y, p[3], 1); let (f, l) = (self.week(one, one), self.week(one + month_len(y, p[3]) - 1, one)); (f, l - f + 1) } (8 | 13, 2 | 14) => { let d = os::days(y, 12, 31); (1, self.week(d, os::days(y, 1, 1)).max(52)) } (8 | 13, 3) => { let one = os::days(y, p[3], 1); let (f, l) = (self.day_parts(one)[13], self.day_parts(one + month_len(y, p[3]) - 1)[13]); (f, if l >= f { l - f + 1 } else { 53 - f + l }) } (10, 3) => (1, (month_len(y, p[3]) - 1) / 7 + 1), (2, 1) => (1, 144683), _ => return None })
    }
    fn nth(&self, small: usize, big: usize, t: f64) -> Option<i64> {
        let p = self.parts(t); let y = if p[1] == 0 { 1 - p[2] } else { p[2] }; let d = self.local(t).div_euclid(86400);
        Some(match (small, big) { (4, 3) => p[4], (4, 2) => d - os::days(y, 1, 1) + 1, (4, 11) => d - self.local(self.start(t, 11)).div_euclid(86400) + 1, (4 | 9, 8 | 12 | 13) => (p[9] - self.first).rem_euclid(7) + 1, (3, 2) => p[3], (3, 11) => (p[3] - 1) % 3 + 1, (11, 2) => p[11], (5, 4 | 9) => p[5] + 1, (6, 5) => p[6] + 1, (7, 6) => p[7] + 1, (6, 4) => p[5] * 60 + p[6] + 1, (7, 4) => p[5] * 3600 + p[6] * 60 + p[7] + 1, (12, 3) => p[12], (8 | 13, 2 | 14) => p[13], (8 | 13, 3) => p[12], (9 | 10, 3) => p[10], (9, 2) => (d - os::days(y, 1, 1)) / 7 + 1, (4, 1) => d - os::days(1, 1, 1) + 1, (3, 1) => (y - 1) * 12 + p[3], (2, 1) => y, _ => return None })
    }
    /// From one moment to another, in these units, the big ones first.
    fn between(&self, a: f64, b: f64, units: u64) -> V {
        let mut o = [UNSET; 16]; let (mut t, sign) = (a, if b < a { -1 } else { 1 });
        for (i, size) in [(1, 1e15), (2, 365.2425 * 86400.), (14, 365.2425 * 86400.), (11, 91.3 * 86400.), (3, 30.44 * 86400.), (13, 604800.), (12, 604800.), (8, 604800.), (4, 86400.), (9, 86400.), (5, 3600.), (6, 60.), (7, 1.)] {
            if units & 1 << i == 0 { continue } if i == 1 { o[1] = 0; continue } let mut n = ((b - t).abs() / size) as i64 + 2; loop { let r = self.plus(t, i, n * sign); if n == 0 || if sign > 0 { r <= b + 1e-6 } else { r >= b - 1e-6 } { t = r; break } n -= 1 } o[i] = n * sign
        }
        if units & 1 << 15 != 0 { o[15] = ((b - t) * 1e9).round() as i64 } o
    }
    /// The next (or the last) moment whose clock and calendar look like this.
    fn next(&self, t: f64, want: &V, back: bool) -> Option<f64> {
        let has = |i: usize| want[i] != UNSET; let any = |l: &[usize]| l.iter().any(|i| has(*i)); let mut w = *want; if has(8) && !has(13) { w[13] = w[8] } w[8] = UNSET; w[15] = UNSET;
        if !any(&[4, 9, 10]) { if any(&[13, 12, 14]) { w[9] = self.first } else if any(&[1, 2, 3, 11]) { w[4] = 1 } } if !has(3) && !any(&[11, 13, 12, 4, 9, 10, 14]) && any(&[1, 2]) { w[3] = 1 } if has(11) && !has(3) && !any(&[4, 9, 10]) { w[3] = (w[11] - 1) * 3 + 1 }
        let day_set = any(&[1, 2, 3, 4, 9, 10, 11, 12, 13, 14]); let time = any(&[5, 6, 7]); if !day_set && !time { return None }
        let one = |x: i64, n: i64| if x == UNSET { (0..n).collect::<Vec<_>>() } else { vec![x] };
        let hours = if has(5) { vec![w[5]] } else if !time { vec![0] } else { one(UNSET, 24) }; let mins = if has(6) { vec![w[6]] } else if has(7) { one(UNSET, 60) } else { vec![0] }; let secs = vec![if has(7) { w[7] } else { 0 }];
        let l = self.local(t); let mut d = l.div_euclid(86400); let step = if back { -1 } else { 1 }; let far = if any(&[2, 14]) { let y = if has(2) { w[2] } else { w[14] }; let to = os::days(y, 1, 1); if (to - d) * step < -400 { return None } if (to - d).abs() > 400 { d = to - 10 * step; } 800 } else { 366 * 9 };
        for _ in 0..far {
            let p = self.day_parts(d); let ok = (1..15).all(|i| matches!(i, 5..=8) || w[i] == UNSET || w[i] == p[i] || i == 10 && w[10] < 0 && { let (y, m, da) = os::date(d); -((month_len(y, m) - da) / 7 + 1) == w[10] });
            if ok { let mut best = None; let order = |v: &Vec<i64>| -> Vec<i64> { if back { v.iter().rev().copied().collect() } else { v.clone() } };
                'f: for h in order(&hours) { for m in order(&mins) { for s in &secs { let q = d * 86400 + h * 3600 + m * 60 + s; if if back { q > l + 7200 } else { q < l - 7200 } { continue } let x = self.moment(q); if if back { x < t } else { x > t } { best = Some(x); break 'f } } } }
                if best.is_some() { return best } }
            d += step;
        }
        None
    }
}
fn bit(u: u64) -> usize { u.trailing_zeros().min(15) as usize }
fn comps(v: V, c: Option<Id>, units: u64) -> Id { let mut o = Comps::default(); for i in 1..16 { if units & 1 << i != 0 { o.v[i] = v[i] } } if let Some(c) = c { if units & 1 << 21 != 0 { o.zone = Some(cal(c).zone.clone()) } if units & 1 << 20 != 0 { o.cal = retain(c) } } autorelease(put("NSDateComponents", o)) }
fn with(c: Id, p: Id) -> Cal { let mut k = cal(c).clone(); if p != 0 && let Some(z) = &cs(p).zone { k.zone = z.clone() } k }
fn tm(d: Id) -> f64 { if d == 0 { now() } else { *own::<f64>(d) } }
fn dt(t: f64) -> Id { crate::system::date(t) }

// ---- dates as text
const D: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
#[derive(Clone)] struct Form { pat: String, date: i64, time: i64, cal: Cal, day: [String; 2], near: bool, base: Option<f64>, loose: bool, iso: Option<u64>, loc: Id, when: i64, months: Option<Vec<String>> }
impl Default for Form { fn default() -> Form { Form { pat: String::new(), date: 0, time: 0, cal: Cal::default(), day: ["AM".into(), "PM".into()], near: false, base: None, loose: false, iso: None, loc: 0, when: 0, months: None } } }
fn fm(o: Id) -> &'static mut Form { own(o) }
fn styled(d: i64, t: i64) -> (String, &'static str, String) { let a = ["", "M/d/yy", "MMM d, y", "MMMM d, y", "EEEE, MMMM d, y"][d.clamp(0, 4) as usize]; let b = ["", "h:mm a", "h:mm:ss a", "h:mm:ss a z", "h:mm:ss a zzzz"][t.clamp(0, 4) as usize]; (a.into(), if a.is_empty() || b.is_empty() { "" } else if d >= 3 { " 'at' " } else { ", " }, b.into()) }
impl Form {
    fn pattern(&self) -> String {
        if let Some(o) = self.iso { let on = |b: u32| o >> b & 1 != 0; let (dash, colon) = (if on(8) { "-" } else { "" }, if on(9) { ":" } else { "" }); let d: Vec<&str> = if on(2) { [on(0).then_some("YYYY"), Some("'W'ww"), on(4).then_some("ee")].into_iter().flatten().collect() } else { [on(0).then_some("yyyy"), on(1).then_some("MM"), on(4).then_some(if on(1) { "dd" } else { "DDD" })].into_iter().flatten().collect() };
            let mut s = d.join(dash); if on(5) { if !s.is_empty() { s += if on(7) { " " } else { "'T'" } } s += &["HH", "mm", "ss"].join(colon); if on(11) { s += ".SSS" } } if on(6) { s += if on(10) { "XXXXX" } else { "XX" } } return s }
        if !self.pat.is_empty() { return self.pat.clone() } let (a, m, b) = styled(self.date, self.time); format!("{a}{m}{b}")
    }
    fn text(&self, t: f64) -> String {
        if self.near && self.pat.is_empty() && self.date > 0 { let days = |t: f64| self.cal.local(t).div_euclid(86400); let w = match days(t) - days(now()) { 0 => "Today", 1 => "Tomorrow", -1 => "Yesterday", _ => "" }; if !w.is_empty() { let (_, m, b) = styled(self.date, self.time); return format!("{w}{}", if b.is_empty() { String::new() } else { self.write(&format!("{}{b}", if m.contains("at") { m } else { ", " }), t) }) } }
        self.write(&self.pattern(), t)
    }
    fn write(&self, f: &str, t: f64) -> String {
        let p = self.cal.parts(t); let u = (t + EPOCH).floor() as i64; let (off, _, _) = stand(&self.cal.zone, u); let c: Vec<char> = f.chars().collect(); let (mut o, mut i) = (String::new(), 0);
        let mon = |n: usize| -> String { let m = p[3] as usize - 1; if n == 4 && let Some(l) = &self.months { return l[m].clone() } match n { 3 => if M[m].len() > 4 { M[m][..3].into() } else { M[m][..3].into() }, 5 => M[m][..1].into(), _ => M[m].into() } }; let wd = |n: usize| -> String { let d = D[p[9] as usize - 1]; match n { 4 => d.into(), 5 => d[..1].into(), 6 => d[..2].into(), _ => d[..3].into() } };
        while i < c.len() {
            if c[i] == '\'' { if c.get(i + 1) == Some(&'\'') { o.push('\''); i += 2; continue } i += 1; while i < c.len() { if c[i] == '\'' { if c.get(i + 1) == Some(&'\'') { o.push('\''); i += 2; continue } break } o.push(c[i]); i += 1 } i += 1; continue }
            if !c[i].is_ascii_alphabetic() { o.push(c[i]); i += 1; continue }
            let n = c[i..].iter().take_while(|x| **x == c[i]).count(); let z = |v: i64| format!("{v:0n$}"); let yr = |v: i64| if n == 2 { format!("{:02}", v.rem_euclid(100)) } else { z(v) };
            let num_zone = |colon: bool, short: bool, zed: bool| { if zed && off == 0 { return "Z".to_string() } let a = off.abs(); let s = if off < 0 { '-' } else { '+' }; if short && a % 3600 == 0 { format!("{s}{:02}", a / 3600) } else { format!("{s}{:02}{}{:02}", a / 3600, if colon { ":" } else { "" }, a / 60 % 60) } };
            o += &match c[i] { 'G' => match n { 4 => if p[1] == 0 { "Before Christ" } else { "Anno Domini" }, 5 => if p[1] == 0 { "B" } else { "A" }, _ => if p[1] == 0 { "BC" } else { "AD" } }.into(), 'y' | 'u' => yr(p[2]), 'Y' => yr(p[14]), 'M' | 'L' => if n < 3 { z(p[3]) } else { mon(n) }, 'd' => z(p[4]), 'D' => z(self.cal.nth(4, 2, t).unwrap_or(1)), 'w' => z(p[13]), 'W' => z(p[12]), 'F' => z(p[10]), 'E' => wd(n), 'e' | 'c' => if n < 3 { z((p[9] - self.cal.first).rem_euclid(7) + 1) } else { wd(n) },
                'Q' | 'q' => match n { 1 | 2 => z(p[11]), 3 => format!("Q{}", p[11]), _ => format!("{} quarter", ["1st", "2nd", "3rd", "4th"][p[11] as usize - 1]) }, 'a' | 'b' | 'B' => self.day[(p[5] >= 12) as usize].clone(), 'H' => z(p[5]), 'h' => z((p[5] + 11) % 12 + 1), 'K' => z(p[5] % 12), 'k' => z(if p[5] == 0 { 24 } else { p[5] }), 'm' => z(p[6]), 's' => z(p[7]), 'S' => { let s = format!("{:09}", p[15].min(999_999_999)); if n <= 9 { s[..n].into() } else { format!("{s:0<n$}") } } 'A' => z(p[5] * 3_600_000 + p[6] * 60_000 + p[7] * 1000 + p[15] / 1_000_000),
                'z' => long_zone(&self.cal.zone, u, if n == 4 { 9 } else { -1 }).pipe(|l| if n == 4 { l } else { let s = stand(&self.cal.zone, u).2; if s.bytes().all(|b| b.is_ascii_alphabetic()) { s } else { short(off) } }), 'Z' => match n { 4 => if off == 0 { "GMT".into() } else { format!("GMT{}", num_zone(true, false, false)) }, 5 => num_zone(true, false, true), _ => num_zone(false, false, false) }, 'X' => num_zone(matches!(n, 3 | 5), n == 1, true), 'x' => num_zone(matches!(n, 3 | 5), n == 1, false), 'O' => if n == 1 { short(off) } else { format!("GMT{}", num_zone(true, false, false)) }, 'V' | 'v' => if c[i] == 'V' && n == 2 { if self.cal.zone.is_empty() { here().into() } else { self.cal.zone.clone() } } else if c[i] == 'V' && n >= 3 { let z = if self.cal.zone.is_empty() { here() } else { &self.cal.zone }; z.rsplit('/').next().unwrap().replace('_', " ") } else { long_zone(&self.cal.zone, u, if n >= 4 { 4 } else { 5 }) }, x => x.to_string().repeat(n) };
            i += n
        }
        o
    }
    /// Reads a date back from text. All of the text has to fit.
    fn read(&self, s: &str) -> Option<f64> { let (t, rest) = self.read_part(s)?; rest.trim().is_empty().then_some(t) }
    fn read_part<'a>(&self, s: &'a str) -> Option<(f64, &'a str)> {
        let pat = self.pattern(); let c: Vec<char> = pat.chars().collect(); let mut s = s.trim_start(); let (mut i, mut v, mut pm, mut zone, mut h12) = (0, [UNSET; 16], None, None::<i64>, false); let mut nano = 0.; let mut year_day = None; if c.is_empty() { return None }
        let word = |s: &mut &'a str, l: &[&str], short: bool| -> Option<usize> { let low = s.to_lowercase(); let hit = |w: &str| low.starts_with(&w.to_lowercase()); let (i, n) = l.iter().enumerate().find(|x| hit(x.1)).map(|x| (x.0, x.1.len())).or_else(|| l.iter().enumerate().find(|x| short && x.1.len() > 3 && hit(&x.1[..3])).map(|x| (x.0, 3)))?; *s = &s[n..]; if s.starts_with('.') && n == 3 { *s = &s[1..] } Some(i) };
        let digits = |s: &mut &'a str, most: usize| -> Option<(i64, usize)> { let t = s.trim_start(); let n = t.bytes().take(most).take_while(|b| b.is_ascii_digit()).count(); if n == 0 { return None } *s = &t[n..]; t[..n].parse().ok().map(|v| (v, n)) };
        let away = |s: &mut &'a str| -> Option<i64> { let t = s.trim_start(); for w in ["UTC", "GMT", "Z"] { if let Some(r) = t.strip_prefix(w) { if !r.starts_with(['+', '-']) { *s = r; return Some(0) } let mut r = r; let sg = if r.starts_with('-') { -1 } else { 1 }; r = &r[1..]; let n = r.bytes().take_while(|b| b.is_ascii_digit() || *b == b':').count(); let o = fixed(&format!("GMT+{}", &r[..n]))?; *s = &r[n..]; return Some(o * sg) } }
            if let Some(r) = t.strip_prefix(['+', '-', '−']) { let n = r.bytes().take(8).take_while(|b| b.is_ascii_digit() || *b == b':').count(); let o = fixed(&format!("GMT+{}", &r[..n]))?; *s = &r[n..]; return Some(if t.starts_with('+') { o } else { -o }) }
            let n = t.bytes().take_while(|b| b.is_ascii_alphabetic() || matches!(b, b'/' | b'_')).count(); let w = &t[..n]; let z = of_short(w).or_else(|| known(w))?; *s = &t[n..]; let st = stand(&z, (now() + EPOCH) as i64); let day = w.len() > 2 && w.ends_with("DT") || w == "BST" || w == "CEST" || w == "EEST"; Some(if w.contains('/') { st.0 } else { st.0 - st.1 as i64 * 3600 + day as i64 * 3600 }) };
        while i < c.len() {
            if c[i] == '\'' { let mut lit = String::new(); if c.get(i + 1) == Some(&'\'') { lit.push('\''); i += 2 } else { i += 1; while i < c.len() && c[i] != '\'' { lit.push(c[i]); i += 1 } i += 1 } let t = if lit.starts_with(' ') { s } else { s.trim_start() }; s = t.strip_prefix(lit.as_str()).or_else(|| t.trim_start().strip_prefix(lit.trim()))?; continue }
            if c[i].is_whitespace() { s = s.trim_start_matches(|c: char| c.is_whitespace()); i += 1; continue }
            if !c[i].is_ascii_alphabetic() { s = s.trim_start().strip_prefix(c[i])?; i += 1; continue }
            let n = c[i..].iter().take_while(|x| **x == c[i]).count(); let next = c.get(i + n).copied(); let tight = next.is_some_and(|x| "yYuMLdDHhKkmsSwWeQ".contains(x)) ; let most = if tight { n } else { 10 };
            match c[i] {
                'G' => { let k = word(&mut s, &["Before Christ", "Anno Domini", "BC", "AD"], false)?; v[1] = (k % 2) as i64 }
                'y' | 'u' | 'Y' => { let (x, k) = digits(&mut s, most)?; let x = if n == 2 && k <= 2 { let y = self.cal.parts(now())[2]; let base = y - 80; let c = base - base.rem_euclid(100) + x; if c < base { c + 100 } else { c } } else { x }; v[if c[i] == 'Y' { 14 } else { 2 }] = x }
                'M' | 'L' => if n < 3 { v[3] = digits(&mut s, most.min(2)).map(|x| x.0).filter(|m| (1..=12).contains(m))? } else { s = s.trim_start(); v[3] = word(&mut s, &M, true)? as i64 + 1 },
                'd' => v[4] = digits(&mut s, most.min(2)).map(|x| x.0).filter(|m| (1..=31).contains(m))?, 'D' => year_day = Some(digits(&mut s, most.min(3))?.0), 'w' => v[13] = digits(&mut s, 2)?.0, 'W' => v[12] = digits(&mut s, 1)?.0,
                'E' => { s = s.trim_start(); v[9] = word(&mut s, &D, true)? as i64 + 1 } 'e' | 'c' => if n < 3 { v[9] = (digits(&mut s, n.max(1))?.0 + self.cal.first - 2).rem_euclid(7) + 1 } else { s = s.trim_start(); v[9] = word(&mut s, &D, true)? as i64 + 1 }, 'Q' | 'q' => { s = s.trim_start().trim_start_matches('Q'); v[11] = digits(&mut s, 2)?.0 }
                'a' | 'b' | 'B' => { s = s.trim_start(); pm = Some(word(&mut s, &[&self.day[0], &self.day[1], "AM", "PM"], false)? % 2 == 1) }
                'H' | 'k' => v[5] = digits(&mut s, most.min(2)).map(|x| x.0).filter(|m| *m <= 24)? % 24, 'h' | 'K' => { h12 = true; v[5] = digits(&mut s, most.min(2)).map(|x| x.0).filter(|m| *m <= 12)? % 12 }
                'm' => v[6] = digits(&mut s, most.min(2)).map(|x| x.0).filter(|m| *m < 60)?, 's' => v[7] = digits(&mut s, most.min(2)).map(|x| x.0).filter(|m| *m <= 60)?, 'S' => { let (x, k) = digits(&mut s, 18)?; nano = x as f64 / 10f64.powi(k as i32) }
                'z' | 'Z' | 'X' | 'x' | 'O' | 'V' | 'v' => zone = Some(away(&mut s)?), _ => return None }
            i += n
        }
        if h12 && pm == Some(true) { v[5] += 12 } let mut k = self.cal.clone(); if let Some(z) = zone { k.zone = gmt(z) }
        if v[2] == UNSET && v[14] == UNSET { if let Some(b) = self.base { let p = k.parts(b); for i in [1, 2, 3, 4] { if v[i] == UNSET { v[i] = p[i] } } } else { v[2] = 2000 } } if let Some(d) = year_day { v[3] = 1; v[4] = d }
        if v[3] != UNSET && v[4] != UNSET && year_day.is_none() && !self.loose && v[4] > month_len(v[2].min(9999), v[3]) { return None } if v[3] != UNSET || v[4] != UNSET { v[9] = UNSET; v[12] = UNSET; v[13] = UNSET }
        Some((k.join(&v) + nano, s))
    }
}
trait Pipe: Sized { fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T { f(self) } } impl Pipe for String {}
/// A pattern with these fields, in the order of US English.
fn template(t: &str) -> String {
    let run = |l: &str| -> Option<String> { let c = t.chars().find(|c| l.contains(*c))?; let n = t.chars().filter(|x| *x == c).count(); Some(c.to_string().repeat(n)) };
    let (wd, mo, day, yr) = (run("Eec"), run("ML").map(|m| m.replace('L', "M")), run("d"), run("yYu")); let hour = run("jJCHhkK").map(|h| if h.starts_with(['j', 'J', 'C']) { "h".repeat(h.len().min(2)) } else { h }); let (mi, se, zo) = (run("m"), run("s"), run("zZvVOXx")); let wd = wd.map(|w| if w.len() < 3 { "EEE".into() } else { w });
    let words = mo.as_ref().is_some_and(|m| m.len() > 2); let yr = yr.map(|y| if words && y.len() != 2 { "y".into() } else { y });
    let d = if words { let mut s = mo.unwrap(); if let Some(d) = &day { s += " "; s += d } if let Some(y) = &yr { s += if day.is_some() { ", " } else { " " }; s += y } s } else { [mo, day, yr].into_iter().flatten().collect::<Vec<_>>().join("/") };
    let d = match (wd, d.is_empty()) { (Some(w), false) => format!("{w}, {d}"), (Some(w), true) => w, (None, _) => d };
    let twelve = hour.as_ref().is_some_and(|h| h.starts_with(['h', 'K'])) && !t.contains('J'); let mut h = [hour, mi, se].into_iter().flatten().collect::<Vec<_>>().join(":"); if t.contains('S') { h += "."; h += &"S".repeat(t.matches('S').count()) } if twelve { h += " a" } if let Some(z) = zo { if !h.is_empty() { h += " " } h += &z }
    if d.is_empty() { h } else if h.is_empty() { d } else { format!("{d}, {h}") }
}

// ---- how long, and how long ago
#[derive(Clone)] struct Long { units: u64, style: i64, pad: u64, most: i64, collapse: bool, approx: bool, left: bool, cal: Cal } impl Default for Long { fn default() -> Long { Long { units: 0, style: 0, pad: 1, most: 0, collapse: false, approx: false, left: false, cal: Cal::default() } } }
fn lg(o: Id) -> &'static mut Long { own(o) }
const NAMES: [(usize, &str, &str, &str); 7] = [(2, "year", "yr", "y"), (3, "month", "mo", "mo"), (13, "week", "wk", "w"), (4, "day", "day", "d"), (5, "hour", "hr", "h"), (6, "minute", "min", "m"), (7, "second", "sec", "s")];
fn said(f: &Long, v: &V) -> String {
    let mut l: Vec<(usize, i64)> = NAMES.iter().enumerate().filter(|(_, n)| v[n.0] != UNSET).map(|(i, n)| (i, v[n.0])).collect(); let neg = l.iter().any(|x| x.1 < 0); for x in &mut l { x.1 = x.1.abs() }
    let clock = f.style == 0 && l.iter().any(|x| x.0 >= 4); let (lead, mid, tail) = if f.pad & 1 != 0 { (true, !clock, !clock) } else { (f.pad & 2 != 0, f.pad & 4 != 0, f.pad & 8 != 0) };
    if lead { let keep = if clock && f.pad & 1 != 0 { 2 } else { 1 }; while l.len() > keep && l[0].1 == 0 { l.remove(0); } } if tail { while l.len() > 1 && l.last().unwrap().1 == 0 { l.pop(); } } if mid && l.len() > 2 { let e = l.len() - 1; let mut i = 0; l.retain(|x| { i += 1; i == 1 || i - 1 == e || x.1 != 0 }); } if f.most > 0 { l.truncate(f.most as usize) }
    let many = |n: i64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let s = match f.style { 0 if clock => { let (a, b): (Vec<&(usize, i64)>, Vec<&(usize, i64)>) = l.iter().partition(|x| x.0 < 4); let mut o: Vec<String> = a.iter().map(|x| format!("{}{}", x.1, NAMES[x.0].3)).collect(); let many = b.len(); if many > 0 { let all_pad = f.pad & (1 << 16) != 0; o.push(b.iter().enumerate().map(|(i, x)| if i > 0 || all_pad { format!("{:02}", x.1) } else { x.1.to_string() }).collect::<Vec<_>>().join(":")) } o.join(" ") }
        0 | 1 => l.iter().map(|x| format!("{}{}", x.1, NAMES[x.0].3)).collect::<Vec<_>>().join(" "), 2 => l.iter().map(|x| format!("{} {}", x.1, match NAMES[x.0].2 { "yr" if x.1 != 1 => "yrs", "mo" if x.1 != 1 => "mos", "wk" if x.1 != 1 => "wks", "day" if x.1 != 1 => "days", w => w })).collect::<Vec<_>>().join(", "), 5 => l.iter().map(|x| format!("{}{}", x.1, match NAMES[x.0].2 { "day" if x.1 != 1 => "days", w => w })).collect::<Vec<_>>().join(" "),
        4 => l.iter().map(|x| { let w = spell(x.1); format!("{w} {}{}", NAMES[x.0].1, if x.1 == 1 { "" } else { "s" }) }).collect::<Vec<_>>().join(", "), _ => l.iter().map(|x| many(x.1, NAMES[x.0].1)).collect::<Vec<_>>().join(", ") };
    format!("{}{}{s}{}", if f.approx { "About " } else { "" }, if neg { "-" } else { "" }, if f.left { " remaining" } else { "" })
}
fn spell(n: i64) -> String { const A: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"]; const B: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"]; match n { 0..=19 => A[n as usize].into(), 20..=99 => format!("{}{}", B[n as usize / 10 - 2], if n % 10 > 0 { format!("-{}", A[n as usize % 10]) } else { String::new() }), 100..=999 => format!("{} hundred{}", A[n as usize / 100], if n % 100 > 0 { format!(" {}", spell(n % 100)) } else { String::new() }), 1000..=999_999 => format!("{} thousand{}", spell(n / 1000), if n % 1000 > 0 { format!(" {}", spell(n % 1000)) } else { String::new() }), _ => n.to_string() } }
fn units_of(f: &Long, t: f64) -> u64 { if f.units != 0 { return f.units } let _ = t; 1 << 2 | 1 << 3 | 1 << 13 | 1 << 4 | 1 << 5 | 1 << 6 | 1 << 7 }
fn lasted(f: &Long, a: f64, b: f64) -> String { let u = units_of(f, b - a); let mut v = f.cal.between(a, b, u); if f.most > 0 { /* the last part shown is rounded */ let big: Vec<usize> = NAMES.iter().map(|n| n.0).filter(|i| v[*i] != UNSET).collect(); let first = big.iter().position(|i| v[*i] != 0).unwrap_or(0); if let Some(last) = big.get(first + f.most as usize - 1) { let half = match *last { 2 => 15778800., 3 => 1314000., 13 => 302400., 4 => 43200., 5 => 1800., 6 => 30., _ => 0.5 }; if *last != 7 { let keep = big[..first + f.most as usize].iter().fold(0, |a, i| a | 1u64 << i); v = f.cal.between(a, b + half * (b - a).signum(), keep); } } } said(f, &v) }
#[derive(Clone, Default)] struct Ago { named: bool, style: i64, cal: Cal }
fn ago(f: &Ago, k: usize, n: i64, sign_neg: bool) -> String {
    let i = NAMES.iter().position(|x| x.0 == k).unwrap_or(6); let (w, a) = (NAMES[i].1, n.abs()); if f.named { let s = match (k, n) { (7, 0) => "now", (6, 0) => "this minute", (5, 0) => "this hour", (4, 0) => "today", (4, 1) => "tomorrow", (4, -1) => "yesterday", (13, 0) => "this week", (13, 1) => "next week", (13, -1) => "last week", (3, 0) => "this month", (3, 1) => "next month", (3, -1) => "last month", (2, 0) => "this year", (2, 1) => "next year", (2, -1) => "last year", _ => "" }; if !s.is_empty() { return s.into() } }
    let u = match f.style { 2 => format!(" {}.", match NAMES[i].2 { "day" => if a == 1 { "day" } else { "days" }, w => w }).replace("day.", "day").replace("days.", "days"), 3 => match NAMES[i].3 { "m" => "min".to_string(), w => w.into() }, _ => format!(" {w}{}", if a == 1 { "" } else { "s" }) }; let num = if f.style == 1 { spell(a) } else { a.to_string() }; if sign_neg || n < 0 { format!("{num}{u} ago") } else { format!("in {num}{u}") }
}
fn since(f: &Ago, t: f64, from: f64) -> String { let u = 1 << 2 | 1 << 3 | 1 << 13 | 1 << 4 | 1 << 5 | 1 << 6 | 1 << 7; let v = f.cal.between(from, t, u); let k = NAMES.iter().map(|n| n.0).find(|i| v[*i] != 0).unwrap_or(7); if f.named && matches!(k, 4 | 5 | 6 | 7) { let d = f.cal.local(t).div_euclid(86400) - f.cal.local(from).div_euclid(86400); if k == 4 { return ago(f, 4, d, false) } } ago(f, k, v[k], t < from) }
#[derive(Default)] struct Span(f64, f64);

fn formed(f: &Form, d: Id) -> Id { if d == 0 { return 0 } ns(f.text(tm(d))) }
pub fn begin() {
    class_with::<Str>("NSTimeZone", "NSObject", &[
        m!("initWithName:", |s, n: Id| -> Id { match known(&text(n)) { Some(n) => { own::<Str>(s).0 = n; s } None => 0 } }), m!("initWithName:data:", |s, n: Id, d: Id| -> Id { msg![Id; s, "initWithName:", n => Id] }), m!("initWithCoder:", |s, c: Id| -> Id { let n = text(msg![Id; c, "decodeObjectForKey:", ns("NS.name") => Id]); own::<Str>(s).0 = known(&n).unwrap_or_default(); s }), m!("encodeWithCoder:", |s, c: Id| -> () { msg![(); c, "encodeObject:forKey:", msg![Id; s, "name"] => Id, ns("NS.name") => Id] }),
        m!("name", |s| -> Id { let n = zn(s); ns(if n.is_empty() { here().into() } else { n }) }), m!("data", |s| -> Id { let n = zn(s); let n = if n.is_empty() { here().to_string() } else { n }; crate::base::data(jiff_tzdb::get(&n).map_or(vec![], |x| x.1.to_vec())) }),
        m!("secondsFromGMT", |s| -> i64 { stand(&zn(s), unix(0)).0 }), m!("secondsFromGMTForDate:", |s, d: Id| -> i64 { stand(&zn(s), unix(d)).0 }), m!("abbreviation", |s| -> Id { ns(stand(&zn(s), unix(0)).2) }), m!("abbreviationForDate:", |s, d: Id| -> Id { ns(stand(&zn(s), unix(d)).2) }), m!("isDaylightSavingTime", |s| -> bool { stand(&zn(s), unix(0)).1 }), m!("isDaylightSavingTimeForDate:", |s, d: Id| -> bool { stand(&zn(s), unix(d)).1 }),
        m!("daylightSavingTimeOffset", |s| -> f64 { if stand(&zn(s), unix(0)).1 { 3600. } else { 0. } }), m!("daylightSavingTimeOffsetForDate:", |s, d: Id| -> f64 { if stand(&zn(s), unix(d)).1 { 3600. } else { 0. } }), m!("nextDaylightSavingTimeTransition", |s| -> Id { change(&zn(s), unix(0)).map_or(0, |t| dt(t as f64 - EPOCH)) }), m!("nextDaylightSavingTimeTransitionAfterDate:", |s, d: Id| -> Id { change(&zn(s), unix(d)).map_or(0, |t| dt(t as f64 - EPOCH)) }),
        m!("localizedName:locale:", |s, k: i64, l: Id| -> Id { ns(long_zone(&zn(s), unix(0), k)) }), m!("isEqual:", |s, o: Id| -> bool { let g = |o: Id| { let n = zn(o); if n.is_empty() { here().into() } else { n } }; is(o, "NSTimeZone") && g(s) == g(o) }), m!("isEqualToTimeZone:", |s, o: Id| -> bool { msg![bool; s, "isEqual:", o => Id] }), m!("hash", |s| -> usize { let n = zn(s); let n = if n.is_empty() { here().to_string() } else { n }; n.bytes().fold(5381, |a: usize, b| a.wrapping_mul(33) ^ b as usize) }),
        m!("copyWithZone:", |s, z: usize| -> Id { retain(s) }), m!("description", |s| -> Id { let n = zn(s); let x = stand(&n, unix(0)); ns(format!("{} ({}) offset {}{}", if n.is_empty() { here() } else { &n }, x.2, x.0, if x.1 { " (Daylight)" } else { "" })) }),
    ], &[
        m!("localTimeZone", |c| -> Id { zone_id("") }), m!("systemTimeZone", |c| -> Id { zone_id("") }), m!("defaultTimeZone", |c| -> Id { zone_id("") }), m!("setDefaultTimeZone:", |c, z: Id| -> () {}), m!("resetSystemTimeZone", |c| -> () {}), m!("timeZoneDataVersion", |c| -> Id { ns(jiff_tzdb::VERSION) }),
        m!("timeZoneWithName:", |c, n: Id| -> Id { known(&text(n)).map_or(0, |n| zone_id(&n)) }), m!("timeZoneWithName:data:", |c, n: Id, d: Id| -> Id { known(&text(n)).map_or(0, |n| zone_id(&n)) }), m!("timeZoneWithAbbreviation:", |c, n: Id| -> Id { of_short(&text(n)).map_or(0, |n| zone_id(&n)) }), m!("timeZoneForSecondsFromGMT:", |c, n: i64| -> Id { if n.abs() > 18 * 3600 { 0 } else { zone_id(&gmt(n)) } }),
        m!("knownTimeZoneNames", |c| -> Id { let mut l: Vec<&str> = jiff_tzdb::available().filter(|n| n.contains('/') && !n.starts_with("Etc/") && !n.starts_with("US/") || *n == "GMT").collect(); l.sort(); list(l.into_iter().map(ns).collect()) }), m!("abbreviationDictionary", |c| -> Id { dict(SHORTS.iter().map(|x| (ns(x.0), ns(x.1))).collect()) })]);

    macro_rules! parts_of { ($($i:literal $get:literal $set:literal)*) => { vec![$(m!($get, |s| -> i64 { cs(s).v[$i] }), m!($set, |s, n: i64| -> () { cs(s).v[$i] = n })),*] } }
    let mut pm = parts_of! { 1 "era" "setEra:" 2 "year" "setYear:" 3 "month" "setMonth:" 4 "day" "setDay:" 5 "hour" "setHour:" 6 "minute" "setMinute:" 7 "second" "setSecond:" 8 "week" "setWeek:" 9 "weekday" "setWeekday:" 10 "weekdayOrdinal" "setWeekdayOrdinal:" 11 "quarter" "setQuarter:" 12 "weekOfMonth" "setWeekOfMonth:" 13 "weekOfYear" "setWeekOfYear:" 14 "yearForWeekOfYear" "setYearForWeekOfYear:" 15 "nanosecond" "setNanosecond:" };
    pm.extend([m!("calendar", |s| -> Id { cs(s).cal }), m!("setCalendar:", |s, c: Id| -> () { retain(c); release(cs(s).cal); cs(s).cal = c }), m!("timeZone", |s| -> Id { cs(s).zone.as_ref().map_or(0, |z| zone_id(z)) }), m!("setTimeZone:", |s, c: Id| -> () { cs(s).zone = (c != 0).then(|| zn(c)) }), m!("isLeapMonth", |s| -> bool { cs(s).leap }), m!("setLeapMonth:", |s, b: bool| -> () { cs(s).leap = b }),
        m!("date", |s| -> Id { let c = cs(s).cal; let c = if c != 0 { c } else { msg![Id; named("NSCalendar").unwrap(), "currentCalendar"] }; msg![Id; c, "dateFromComponents:", s => Id] }), m!("valueForComponent:", |s, u: u64| -> i64 { cs(s).v[bit(u)] }), m!("setValue:forComponent:", |s, n: i64, u: u64| -> () { cs(s).v[bit(u)] = n }), m!("copyWithZone:", |s, z: usize| -> Id { let x = cs(s); put("NSDateComponents", Comps { v: x.v, zone: x.zone.clone(), cal: retain(x.cal), leap: x.leap }) }),
        m!("isEqual:", |s, o: Id| -> bool { is(o, "NSDateComponents") && cs(s).v == cs(o).v && cs(s).zone == cs(o).zone }), m!("hash", |s| -> usize { cs(s).v.iter().fold(7, |a: usize, b| a.wrapping_mul(31) ^ *b as usize) }), m!("isValidDate", |s| -> bool { let d = msg![Id; s, "date"]; d != 0 && { let v = cs(s).v; let p = Cal { zone: cs(s).zone.clone().unwrap_or_default(), ..Default::default() }.parts(tm(d)); (1..15).all(|i| v[i] == UNSET || v[i] == p[i]) } }), m!("isValidDateInCalendar:", |s, c: Id| -> bool { let d = msg![Id; c, "dateFromComponents:", s => Id]; let v = cs(s).v; let p = with(c, s).parts(tm(d)); (1..15).all(|i| v[i] == UNSET || v[i] == p[i]) }),
        m!("description", |s| -> Id { let n = ["", "Era", "Year", "Month", "Day", "Hour", "Minute", "Second", "Week", "Weekday", "Weekday Ordinal", "Quarter", "Week of Month", "Week of Year", "Year for Week of Year", "Nanosecond"]; let v = cs(s).v; ns(format!("<NSDateComponents: {s:#x}>{}", (1..16).filter(|i| v[*i] != UNSET).map(|i| format!("\n    {}: {}", n[i], v[i])).collect::<String>())) })]);
    class_with::<Comps>("NSDateComponents", "NSObject", &pm, &[]);

    fn names(l: &[&str], n: usize) -> Id { list(l.iter().map(|w| ns(&w[..n.min(w.len())])).collect()) }
    macro_rules! words { ($($n:literal => $e:expr),* $(,)?) => { vec![$(m!($n, |s| -> Id { $e })),*] } }
    let mut cm = words! { "eraSymbols" => names(&["BC", "AD"], 9), "longEraSymbols" => names(&["Before Christ", "Anno Domini"], 99), "monthSymbols" => names(&M, 99), "standaloneMonthSymbols" => names(&M, 99), "shortMonthSymbols" => names(&M, 3), "shortStandaloneMonthSymbols" => names(&M, 3), "veryShortMonthSymbols" => names(&M, 1), "veryShortStandaloneMonthSymbols" => names(&M, 1), "weekdaySymbols" => names(&D, 99), "standaloneWeekdaySymbols" => names(&D, 99), "shortWeekdaySymbols" => names(&D, 3), "shortStandaloneWeekdaySymbols" => names(&D, 3), "veryShortWeekdaySymbols" => names(&D, 1), "veryShortStandaloneWeekdaySymbols" => names(&D, 1), "quarterSymbols" => names(&["1st quarter", "2nd quarter", "3rd quarter", "4th quarter"], 99), "standaloneQuarterSymbols" => names(&["1st quarter", "2nd quarter", "3rd quarter", "4th quarter"], 99), "shortQuarterSymbols" => names(&["Q1", "Q2", "Q3", "Q4"], 9), "shortStandaloneQuarterSymbols" => names(&["Q1", "Q2", "Q3", "Q4"], 9), "AMSymbol" => ns("AM"), "PMSymbol" => ns("PM") };
    fn same(c: &Cal, a: f64, b: f64, u: u64) -> bool { c.start(a, c.span(bit(u))) == c.start(b, c.span(bit(u))) }
    fn off_day(c: &Cal, t: f64) -> bool { matches!(c.parts(t)[9], 1 | 7) }
    fn weekend(c: &Cal, t: f64, next: bool, back: bool) -> (f64, f64) { let p = c.parts(t); let day = c.start(t, 4); let a = if !next { c.plus(day, 4, if p[9] == 7 { 0 } else { -1 }) } else if back { c.plus(day, 4, -(if p[9] == 7 { 7 } else { p[9] })) } else { c.plus(day, 4, if p[9] == 7 { 7 } else { 7 - p[9] }) }; (a, c.plus(a, 4, 2) - a) }
    cm.extend([
        m!("initWithCalendarIdentifier:", |s, i: Id| -> Id { let i = text(i); if !i.is_empty() { if i.starts_with("iso") { cal(s).first = 2; cal(s).least = 4 } cal(s).id = i } s }), m!("initWithCoder:", |s, c: Id| -> Id { s }), m!("calendarIdentifier", |s| -> Id { ns(cal(s).id.clone()) }), m!("locale", |s| -> Id { let l = cal(s).loc; if l != 0 { l } else { msg![Id; named("NSLocale").unwrap(), "currentLocale"] } }), m!("setLocale:", |s, l: Id| -> () { cal(s).loc = retain(l) }), m!("timeZone", |s| -> Id { zone_id(&cal(s).zone) }), m!("setTimeZone:", |s, z: Id| -> () { cal(s).zone = zn(z) }), m!("firstWeekday", |s| -> usize { cal(s).first as usize }), m!("setFirstWeekday:", |s, n: usize| -> () { cal(s).first = n as i64 }), m!("minimumDaysInFirstWeek", |s| -> usize { cal(s).least as usize }), m!("setMinimumDaysInFirstWeek:", |s, n: usize| -> () { cal(s).least = n as i64 }),
        m!("copyWithZone:", |s, z: usize| -> Id { put("NSCalendar", cal(s).clone()) }), m!("isEqual:", |s, o: Id| -> bool { is(o, "NSCalendar") && { let (a, b) = (cal(s), cal(o)); (&a.zone, a.first, a.least, &a.id) == (&b.zone, b.first, b.least, &b.id) } }), m!("hash", |s| -> usize { cal(s).id.len() * 31 + cal(s).first as usize }),
        m!("components:fromDate:", |s, u: u64, d: Id| -> Id { comps(cal(s).parts(tm(d)), Some(s), u) }), m!("component:fromDate:", |s, u: u64, d: Id| -> i64 { cal(s).parts(tm(d))[bit(u)] }), m!("componentsInTimeZone:fromDate:", |s, z: Id, d: Id| -> Id { let mut c = cal(s).clone(); c.zone = zn(z); let o = comps(c.parts(tm(d)), None, !0); cs(o).zone = Some(c.zone); cs(o).cal = retain(s); o }), m!("dateFromComponents:", |s, p: Id| -> Id { if p == 0 { 0 } else { dt(with(s, p).join(&cs(p).v)) } }),
        m!("dateByAddingComponents:toDate:options:", |s, p: Id, d: Id, o: u64| -> Id { dt(cal(s).add(tm(d), &cs(p).v)) }), m!("dateByAddingUnit:value:toDate:options:", |s, u: u64, n: i64, d: Id, o: u64| -> Id { dt(cal(s).plus(tm(d), bit(u), n)) }), m!("components:fromDate:toDate:options:", |s, u: u64, a: Id, b: Id, o: u64| -> Id { if a == 0 || b == 0 { return 0 } comps(cal(s).between(tm(a), tm(b), u), None, u) }),
        m!("components:fromDateComponents:toDateComponents:options:", |s, u: u64, a: Id, b: Id, o: u64| -> Id { let (x, y) = (with(s, a).join(&cs(a).v), with(s, b).join(&cs(b).v)); comps(cal(s).between(x, y, u), None, u) }),
        m!("startOfDayForDate:", |s, d: Id| -> Id { dt(cal(s).start(tm(d), 4)) }), m!("isDateInToday:", |s, d: Id| -> bool { same(cal(s), tm(d), now(), 16) }), m!("isDateInYesterday:", |s, d: Id| -> bool { let c = cal(s); same(c, tm(d), c.plus(now(), 4, -1), 16) }), m!("isDateInTomorrow:", |s, d: Id| -> bool { let c = cal(s); same(c, tm(d), c.plus(now(), 4, 1), 16) }), m!("isDateInWeekend:", |s, d: Id| -> bool { off_day(cal(s), tm(d)) }), m!("isDate:inSameDayAsDate:", |s, a: Id, b: Id| -> bool { same(cal(s), tm(a), tm(b), 16) }), m!("isDate:equalToDate:toUnitGranularity:", |s, a: Id, b: Id, u: u64| -> bool { same(cal(s), tm(a), tm(b), u) }),
        m!("compareDate:toDate:toUnitGranularity:", |s, a: Id, b: Id, u: u64| -> i64 { let c = cal(s); let (a, b) = (c.start(tm(a), c.span(bit(u))), c.start(tm(b), c.span(bit(u)))); if a < b { -1 } else if a > b { 1 } else { 0 } }), m!("rangeOfUnit:startDate:interval:forDate:", |s, u: u64, o: *mut Id, len: *mut f64, d: Id| -> bool { let c = cal(s); let k = c.span(bit(u)); let a = c.start(tm(d), k); unsafe { if !o.is_null() { *o = dt(a) } if !len.is_null() { *len = c.plus(a, k, 1) - a } } true }),
        m!("rangeOfUnit:inUnit:forDate:", |s, a: u64, b: u64, d: Id| -> Range { cal(s).range(bit(a), bit(b), tm(d)).map_or(Range { at: i64::MAX as usize, n: 0 }, |x| Range { at: x.0 as usize, n: x.1 as usize }) }), m!("ordinalityOfUnit:inUnit:forDate:", |s, a: u64, b: u64, d: Id| -> usize { cal(s).nth(bit(a), bit(b), tm(d)).map_or(i64::MAX as usize, |x| x as usize) }),
        m!("minimumRangeOfUnit:", |s, u: u64| -> Range { let (a, n) = match bit(u) { 1 => (0, 2), 2 | 14 => (1, 140742), 3 => (1, 12), 4 => (1, 28), 5 => (0, 24), 6 | 7 => (0, 60), 9 => (1, 7), 10 | 12 => (1, 4), 11 => (1, 4), 15 => (0, 1_000_000_000), _ => (1, 52) }; Range { at: a, n } }), m!("maximumRangeOfUnit:", |s, u: u64| -> Range { let (a, n) = match bit(u) { 1 => (0, 2), 2 | 14 => (1, 144683), 3 => (1, 12), 4 => (1, 31), 5 => (0, 24), 6 | 7 => (0, 60), 9 => (1, 7), 10 => (1, 5), 12 => (1, 6), 11 => (1, 4), 15 => (0, 1_000_000_000), _ => (1, 53) }; Range { at: a, n } }),
        m!("dateBySettingHour:minute:second:ofDate:options:", |s, h: i64, m: i64, x: i64, d: Id, o: u64| -> Id { let c = cal(s); let l = c.local(tm(d)).div_euclid(86400); dt(c.moment(l * 86400 + h * 3600 + m * 60 + x)) }), m!("dateBySettingUnit:value:ofDate:options:", |s, u: u64, n: i64, d: Id, o: u64| -> Id { let c = cal(s); let t = tm(d); let p = c.parts(t); let i = bit(u); if p[i] == n { return dt(t) } let mut w = [UNSET; 16]; w[i] = n; c.next(t, &w, false).map_or(0, dt) }),
        m!("date:matchesComponents:", |s, d: Id, p: Id| -> bool { let c = with(s, p); let a = c.parts(tm(d)); let v = cs(p).v; (1..16).all(|i| v[i] == UNSET || v[i] == a[i]) }), m!("nextDateAfterDate:matchingComponents:options:", |s, d: Id, p: Id, o: u64| -> Id { with(s, p).next(tm(d), &cs(p).v, o & 4 != 0).map_or(0, dt) }), m!("nextDateAfterDate:matchingUnit:value:options:", |s, d: Id, u: u64, n: i64, o: u64| -> Id { let mut w = [UNSET; 16]; w[bit(u)] = n; cal(s).next(tm(d), &w, o & 4 != 0).map_or(0, dt) }), m!("nextDateAfterDate:matchingHour:minute:second:options:", |s, d: Id, h: i64, m: i64, x: i64, o: u64| -> Id { let mut w = [UNSET; 16]; w[5] = h; w[6] = m; w[7] = x; cal(s).next(tm(d), &w, o & 4 != 0).map_or(0, dt) }),
        m!("enumerateDatesStartingAfterDate:matchingComponents:options:usingBlock:", |s, d: Id, p: Id, o: u64, b: Id| -> () { let (c, w) = (with(s, p), cs(p).v); let f: extern "sysv64" fn(Id, Id, bool, *mut bool) = unsafe { std::mem::transmute(crate::appkit::block_code(b)) }; let (mut t, mut stop) = (tm(d), false); while !stop { let Some(n) = c.next(t, &w, o & 4 != 0) else { f(b, 0, false, &mut stop); break }; f(b, dt(n), true, &mut stop); t = n } }),
        m!("rangeOfWeekendStartDate:interval:containingDate:", |s, o: *mut Id, len: *mut f64, d: Id| -> bool { let c = cal(s); if !off_day(c, tm(d)) { return false } let w = weekend(c, tm(d), false, false); unsafe { if !o.is_null() { *o = dt(w.0) } if !len.is_null() { *len = w.1 } } true }), m!("nextWeekendStartDate:interval:options:afterDate:", |s, o: *mut Id, len: *mut f64, k: u64, d: Id| -> bool { let w = weekend(cal(s), tm(d), true, k & 4 != 0); unsafe { if !o.is_null() { *o = dt(w.0) } if !len.is_null() { *len = w.1 } } true }),
        m!("dateWithEra:year:month:day:hour:minute:second:nanosecond:", |s, e: i64, y: i64, mo: i64, d: i64, h: i64, mi: i64, x: i64, n: i64| -> Id { let mut v = [UNSET; 16]; (v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[15]) = (e, y, mo, d, h, mi, x, n); dt(cal(s).join(&v)) }),
    ]);
    class_with::<Cal>("NSCalendar", "NSObject", &cm, &[m!("currentCalendar", |c| -> Id { autorelease(new("NSCalendar")) }), m!("autoupdatingCurrentCalendar", |c| -> Id { autorelease(new("NSCalendar")) }), m!("calendarWithIdentifier:", |c, i: Id| -> Id { autorelease(msg![Id; new("NSCalendar"), "initWithCalendarIdentifier:", i => Id]) })]);

    let common = || vec![
        m!("timeZone", |s| -> Id { zone_id(&fm(s).cal.zone) }), m!("setTimeZone:", |s, z: Id| -> () { fm(s).cal.zone = zn(z) }), m!("stringFromDate:", |s, d: Id| -> Id { formed(fm(s), d) }), m!("dateFromString:", |s, t: Id| -> Id { if t == 0 { return 0 } fm(s).read(&text(t)).map_or(0, dt) }), m!("stringForObjectValue:", |s, d: Id| -> Id { if is(d, "NSDate") { formed(fm(s), d) } else { 0 } }), m!("editingStringForObjectValue:", |s, d: Id| -> Id { if is(d, "NSDate") { formed(fm(s), d) } else { 0 } }),
        m!("getObjectValue:forString:errorDescription:", |s, o: *mut Id, t: Id, e: *mut Id| -> bool { match fm(s).read(&text(t)) { Some(t) => { if !o.is_null() { unsafe { *o = dt(t) } } true } None => { if !e.is_null() { unsafe { *e = ns("The date couldn’t be read.") } } false } } }), m!("getObjectValue:forString:range:error:", |s, o: *mut Id, t: Id, r: *mut Range, e: *mut Id| -> bool { let w = text(t); let from = if r.is_null() { 0 } else { unsafe { (*r).at } }; let at = w.char_indices().scan(0, |n, (i, c)| { let k = *n; *n += c.len_utf16(); Some((k, i)) }).find(|x| x.0 >= from).map_or(w.len(), |x| x.1); match fm(s).read_part(&w[at..]) { Some((t, rest)) => { unsafe { if !o.is_null() { *o = dt(t) } if !r.is_null() { (*r).n = w[at..w.len() - rest.len()].encode_utf16().count() } } true } None => { error(e, "NSCocoaErrorDomain", 2048, "The value is invalid."); false } } }),
        m!("copyWithZone:", |s, z: usize| -> Id { let f = fm(s).clone(); let o = create(class_of(s), 0); *fm(o) = f; o })];
    let mut df = common();
    df.extend([m!("setDateFormat:", |s, f: Id| -> () { fm(s).pat = text(f) }), m!("dateFormat", |s| -> Id { ns(fm(s).pattern()) }), m!("setDateStyle:", |s, n: i64| -> () { fm(s).date = n; fm(s).pat.clear() }), m!("dateStyle", |s| -> i64 { fm(s).date }), m!("setTimeStyle:", |s, n: i64| -> () { fm(s).time = n; fm(s).pat.clear() }), m!("timeStyle", |s| -> i64 { fm(s).time }), m!("setLocalizedDateFormatFromTemplate:", |s, t: Id| -> () { fm(s).pat = template(&text(t)) }),
        m!("setLocale:", |s, l: Id| -> () { fm(s).loc = retain(l) }), m!("locale", |s| -> Id { let l = fm(s).loc; if l != 0 { l } else { msg![Id; named("NSLocale").unwrap(), "currentLocale"] } }), m!("setCalendar:", |s, c: Id| -> () { if c != 0 { let z = std::mem::take(&mut fm(s).cal.zone); fm(s).cal = cal(c).clone(); if !z.is_empty() { fm(s).cal.zone = z } } }), m!("calendar", |s| -> Id { autorelease(put("NSCalendar", fm(s).cal.clone())) }), m!("setLenient:", |s, b: bool| -> () { fm(s).loose = b }), m!("isLenient", |s| -> bool { fm(s).loose }), m!("setDefaultDate:", |s, d: Id| -> () { fm(s).base = (d != 0).then(|| tm(d)) }), m!("defaultDate", |s| -> Id { fm(s).base.map_or(0, dt) }), m!("setDoesRelativeDateFormatting:", |s, b: bool| -> () { fm(s).near = b }), m!("doesRelativeDateFormatting", |s| -> bool { fm(s).near }),
        m!("setFormatterBehavior:", |s, n: u64| -> () {}), m!("formatterBehavior", |s| -> u64 { 1040 }), m!("setFormattingContext:", |s, n: i64| -> () { fm(s).when = n }), m!("formattingContext", |s| -> i64 { fm(s).when }), m!("setGeneratesCalendarDates:", |s, b: bool| -> () {}), m!("generatesCalendarDates", |s| -> bool { false }), m!("setTwoDigitStartDate:", |s, d: Id| -> () {}), m!("setAMSymbol:", |s, t: Id| -> () { fm(s).day[0] = text(t) }), m!("setPMSymbol:", |s, t: Id| -> () { fm(s).day[1] = text(t) }), m!("AMSymbol", |s| -> Id { ns(fm(s).day[0].clone()) }), m!("PMSymbol", |s| -> Id { ns(fm(s).day[1].clone()) }), m!("setMonthSymbols:", |s, l: Id| -> () { let l: Vec<String> = items(l).into_iter().map(text).collect(); fm(s).months = (l.len() == 12).then_some(l) })]);
    df.extend(words! { "eraSymbols" => names(&["BC", "AD"], 9), "monthSymbols" => names(&M, 99), "standaloneMonthSymbols" => names(&M, 99), "shortMonthSymbols" => names(&M, 3), "shortStandaloneMonthSymbols" => names(&M, 3), "veryShortMonthSymbols" => names(&M, 1), "veryShortStandaloneMonthSymbols" => names(&M, 1), "weekdaySymbols" => names(&D, 99), "standaloneWeekdaySymbols" => names(&D, 99), "shortWeekdaySymbols" => names(&D, 3), "shortStandaloneWeekdaySymbols" => names(&D, 3), "veryShortWeekdaySymbols" => names(&D, 1), "veryShortStandaloneWeekdaySymbols" => names(&D, 1), "quarterSymbols" => names(&["1st quarter", "2nd quarter", "3rd quarter", "4th quarter"], 99), "shortQuarterSymbols" => names(&["Q1", "Q2", "Q3", "Q4"], 9) });
    if named("NSFormatter").is_none() { class("NSFormatter", "NSObject", &[], &[]); } let sup = "NSFormatter";
    class_with::<Form>("NSDateFormatter", sup, &df, &[m!("localizedStringFromDate:dateStyle:timeStyle:", |c, d: Id, a: i64, b: i64| -> Id { formed(&Form { date: a, time: b, ..Default::default() }, d) }), m!("dateFormatFromTemplate:options:locale:", |c, t: Id, o: u64, l: Id| -> Id { ns(template(&text(t))) }), m!("defaultFormatterBehavior", |c| -> u64 { 1040 }), m!("setDefaultFormatterBehavior:", |c, n: u64| -> () {})]);
    let mut is_ = common(); is_.extend([m!("init", |s| -> Id { let f = fm(s); f.iso = Some(1907); f.cal = Cal { zone: "GMT".into(), first: 2, least: 4, ..Default::default() }; s }), m!("formatOptions", |s| -> u64 { fm(s).iso.unwrap_or(0) }), m!("setFormatOptions:", |s, o: u64| -> () { fm(s).iso = Some(o) })]);
    class_with::<Form>("NSISO8601DateFormatter", sup, &is_, &[m!("stringFromDate:timeZone:formatOptions:", |c, d: Id, z: Id, o: u64| -> Id { formed(&Form { iso: Some(o), cal: Cal { zone: zn(z), first: 2, least: 4, ..Default::default() }, ..Default::default() }, d) })]);

    macro_rules! both { ($t:ty, $at:ident, $($get:literal $set:literal $k:ty, $f:ident);* $(;)?) => { vec![$(m!($get, |s| -> $k { $at(s).$f as $k }), m!($set, |s, n: $k| -> () { $at(s).$f = n as _ })),*] } }
    let mut lm = both! { Long, lg, "allowedUnits" "setAllowedUnits:" u64, units; "unitsStyle" "setUnitsStyle:" i64, style; "zeroFormattingBehavior" "setZeroFormattingBehavior:" u64, pad; "maximumUnitCount" "setMaximumUnitCount:" i64, most; "collapsesLargestUnit" "setCollapsesLargestUnit:" bool, collapse; "includesApproximationPhrase" "setIncludesApproximationPhrase:" bool, approx; "includesTimeRemainingPhrase" "setIncludesTimeRemainingPhrase:" bool, left };
    lm.extend([m!("stringFromTimeInterval:", |s, t: f64| -> Id { let mut f = lg(s).clone(); f.cal.zone = "GMT".into(); ns(lasted(&f, 0., t)) }), m!("stringFromDate:toDate:", |s, a: Id, b: Id| -> Id { ns(lasted(lg(s), tm(a), tm(b))) }), m!("stringFromDateComponents:", |s, c: Id| -> Id { let f = lg(s); let mut v = cs(c).v; if f.units != 0 { let t = f.cal.add(0., &v); let mut g = f.clone(); g.cal.zone = "GMT".into(); return ns(lasted(&g, 0., t)) } v[15] = UNSET; ns(said(f, &v)) }), m!("stringForObjectValue:", |s, c: Id| -> Id { if is(c, "NSDateComponents") { msg![Id; s, "stringFromDateComponents:", c => Id] } else { 0 } }), m!("setCalendar:", |s, c: Id| -> () { if c != 0 { lg(s).cal = cal(c).clone() } }), m!("calendar", |s| -> Id { autorelease(put("NSCalendar", lg(s).cal.clone())) }), m!("setFormattingContext:", |s, n: i64| -> () {}), m!("setAllowsFractionalUnits:", |s, b: bool| -> () {}), m!("setReferenceDate:", |s, d: Id| -> () {})]);
    class_with::<Long>("NSDateComponentsFormatter", sup, &lm, &[m!("localizedStringFromDateComponents:unitsStyle:", |c, d: Id, n: i64| -> Id { ns(said(&Long { style: n, ..Default::default() }, &cs(d).v)) })]);
    fn ag(o: Id) -> &'static mut Ago { own(o) }
    class_with::<Ago>("NSRelativeDateTimeFormatter", sup, &[m!("dateTimeStyle", |s| -> i64 { ag(s).named as i64 }), m!("setDateTimeStyle:", |s, n: i64| -> () { ag(s).named = n == 1 }), m!("unitsStyle", |s| -> i64 { ag(s).style }), m!("setUnitsStyle:", |s, n: i64| -> () { ag(s).style = n }), m!("setLocale:", |s, l: Id| -> () {}), m!("setFormattingContext:", |s, n: i64| -> () {}), m!("setCalendar:", |s, c: Id| -> () { if c != 0 { ag(s).cal = cal(c).clone() } }), m!("localizedStringFromTimeInterval:", |s, t: f64| -> Id { let n = now(); ns(since(ag(s), n + t, n)) }), m!("localizedStringForDate:relativeToDate:", |s, a: Id, b: Id| -> Id { ns(since(ag(s), tm(a), tm(b))) }), m!("stringForObjectValue:", |s, d: Id| -> Id { if is(d, "NSDate") { ns(since(ag(s), tm(d), now())) } else { 0 } }), m!("localizedStringFromDateComponents:", |s, c: Id| -> Id { let v = cs(c).v; let k = NAMES.iter().map(|n| n.0).find(|i| v[*i] != UNSET).unwrap_or(7); ns(ago(ag(s), k, if v[k] == UNSET { 0 } else { v[k] }, false)) })], &[]);

    fn sp(o: Id) -> &'static mut Span { own(o) }
    class_with::<Span>("NSDateInterval", "NSObject", &[m!("initWithStartDate:duration:", |s, d: Id, n: f64| -> Id { *sp(s) = Span(tm(d), n); s }), m!("initWithStartDate:endDate:", |s, a: Id, b: Id| -> Id { *sp(s) = Span(tm(a), tm(b) - tm(a)); s }), m!("startDate", |s| -> Id { dt(sp(s).0) }), m!("endDate", |s| -> Id { dt(sp(s).0 + sp(s).1) }), m!("duration", |s| -> f64 { sp(s).1 }), m!("containsDate:", |s, d: Id| -> bool { let t = tm(d); t >= sp(s).0 && t <= sp(s).0 + sp(s).1 }), m!("intersectsDateInterval:", |s, o: Id| -> bool { sp(s).0 <= sp(o).0 + sp(o).1 && sp(o).0 <= sp(s).0 + sp(s).1 }),
        m!("intersectionWithDateInterval:", |s, o: Id| -> Id { let (a, b) = (sp(s), sp(o)); let (x, y) = (a.0.max(b.0), (a.0 + a.1).min(b.0 + b.1)); if x > y { 0 } else { autorelease(put("NSDateInterval", Span(x, y - x))) } }), m!("compare:", |s, o: Id| -> i64 { let (a, b) = (sp(s), sp(o)); match (a.0, a.1).partial_cmp(&(b.0, b.1)) { Some(std::cmp::Ordering::Less) => -1, Some(std::cmp::Ordering::Greater) => 1, _ => 0 } }), m!("isEqual:", |s, o: Id| -> bool { is(o, "NSDateInterval") && sp(s).0 == sp(o).0 && sp(s).1 == sp(o).1 }), m!("isEqualToDateInterval:", |s, o: Id| -> bool { o != 0 && sp(s).0 == sp(o).0 && sp(s).1 == sp(o).1 }), m!("hash", |s| -> usize { (sp(s).0.to_bits() ^ sp(s).1.to_bits()) as usize }), m!("copyWithZone:", |s, z: usize| -> Id { retain(s) })], &[]);
    let mut iv = common(); iv.extend([m!("setDateStyle:", |s, n: i64| -> () { fm(s).date = n }), m!("setTimeStyle:", |s, n: i64| -> () { fm(s).time = n }), m!("setDateTemplate:", |s, t: Id| -> () { fm(s).pat = template(&text(t)) }), m!("setLocale:", |s, l: Id| -> () {}), m!("setCalendar:", |s, c: Id| -> () { if c != 0 { fm(s).cal = cal(c).clone() } }), m!("stringFromDate:toDate:", |s, a: Id, b: Id| -> Id { let f = fm(s); let (x, y) = (tm(a), tm(b)); let (p, q) = (f.text(x), f.text(y)); if p == q { return ns(p) } if f.time > 0 && f.date > 0 && same(&f.cal, x, y, 16) { let t = Form { date: 0, ..f.clone() }; return ns(format!("{p} – {}", t.text(y))) } ns(format!("{p} – {q}")) }), m!("stringFromDateInterval:", |s, i: Id| -> Id { msg![Id; s, "stringFromDate:toDate:", dt(sp(i).0) => Id, dt(sp(i).0 + sp(i).1) => Id] })]);
    class_with::<Form>("NSDateIntervalFormatter", sup, &iv, &[]);
}
// ---- the same for C
extern "sysv64" fn z_here() -> Id { put("NSTimeZone", Str(String::new())) }
extern "sysv64" fn z_name(z: Id) -> Id { msg![Id; z, "name"] }
extern "sysv64" fn z_make(_: usize, n: Id, short: bool) -> Id { let n = text(n); known(&n).or_else(|| if short { of_short(&n) } else { None }).map_or(0, |n| put("NSTimeZone", Str(n))) }
extern "sysv64" fn z_far(_: usize, s: f64) -> Id { put("NSTimeZone", Str(gmt(s as i64))) }
extern "sysv64" fn z_off(z: Id, t: f64) -> f64 { stand(&zn(z), (t + EPOCH).floor() as i64).0 as f64 }
extern "sysv64" fn z_sun(z: Id, t: f64) -> bool { stand(&zn(z), (t + EPOCH).floor() as i64).1 }
extern "sysv64" fn z_short(z: Id, t: f64) -> Id { held(stand(&zn(z), (t + EPOCH).floor() as i64).2) }
extern "sysv64" fn z_next(z: Id, t: f64) -> f64 { change(&zn(z), (t + EPOCH).floor() as i64).map_or(0., |t| t as f64 - EPOCH) }
extern "sysv64" fn z_known() -> Id { retain(msg![Id; named("NSTimeZone").unwrap(), "knownTimeZoneNames"]) }
extern "sysv64" fn df_make(_: usize, _: Id, d: i64, t: i64) -> Id { put("NSDateFormatter", Form { date: d, time: t, ..Default::default() }) }
extern "sysv64" fn df_text(_: usize, f: Id, d: Id) -> Id { retain(formed(fm(f), d)) }
extern "sysv64" fn df_at(_: usize, f: Id, t: f64) -> Id { held(fm(f).text(t)) }
extern "sysv64" fn df_set(f: Id, t: Id) { fm(f).pat = text(t) }
extern "sysv64" fn df_form(f: Id) -> Id { ns(fm(f).pattern()) }
extern "sysv64" fn df_read(_: usize, f: Id, t: Id, _: *mut Range) -> Id { fm(f).read(&text(t)).map_or(0, |t| put("NSDate", t)) }
extern "sysv64" fn df_read_at(f: Id, t: Id, _: *mut Range, o: *mut f64) -> bool { match fm(f).read(&text(t)) { Some(t) => { unsafe { *o = t } true } None => false } }
extern "sysv64" fn df_like(_: usize, t: Id, _: usize, _: Id) -> Id { held(template(&text(t))) }
extern "sysv64" fn df_prop(f: Id, k: Id, v: Id) { if is(v, "NSTimeZone") { fm(f).cal.zone = zn(v) } else if text(k).contains("Calendar") && is(v, "NSCalendar") { fm(f).cal = cal(v).clone() } else if text(k).contains("RelativeDate") { fm(f).near = true } }
extern "sysv64" fn cal_now() -> Id { new("NSCalendar") }
extern "sysv64" fn cal_make(_: usize, i: Id) -> Id { msg![Id; new("NSCalendar"), "initWithCalendarIdentifier:", i => Id] }
extern "sysv64" fn cal_zone(c: Id, z: Id) { cal(c).zone = zn(z) } extern "sysv64" fn cal_zone_of(c: Id) -> Id { put("NSTimeZone", Str(cal(c).zone.clone())) } extern "sysv64" fn cal_first(c: Id) -> isize { cal(c).first as isize } extern "sysv64" fn cal_first_set(c: Id, n: isize) { cal(c).first = n as i64 } extern "sysv64" fn cal_least(c: Id) -> isize { cal(c).least as isize } extern "sysv64" fn cal_id(c: Id) -> Id { ns(cal(c).id.clone()) }
extern "sysv64" fn cal_range(c: Id, a: u64, b: u64, t: f64) -> Range { cal(c).range(bit(a), bit(b), t).map_or(Range { at: usize::MAX, n: usize::MAX }, |x| Range { at: x.0 as usize, n: x.1 as usize }) }
extern "sysv64" fn cal_nth(c: Id, a: u64, b: u64, t: f64) -> isize { cal(c).nth(bit(a), bit(b), t).map_or(-1, |x| x as isize) }
#[repr(C)] #[derive(Clone, Copy)] struct Greg { year: i32, month: i8, day: i8, hour: i8, minute: i8, second: f64 }
extern "sysv64" fn greg_of(t: f64, z: Id) -> Greg { let p = Cal { zone: if z == 0 { "GMT".into() } else { zn(z) }, ..Default::default() }.parts(t); Greg { year: p[2] as i32, month: p[3] as i8, day: p[4] as i8, hour: p[5] as i8, minute: p[6] as i8, second: p[7] as f64 + p[15] as f64 / 1e9 } }
extern "sysv64" fn greg_at(g: Greg, z: Id) -> f64 { let mut v = [UNSET; 16]; (v[2], v[3], v[4], v[5], v[6], v[7]) = (g.year as i64, g.month as i64, g.day as i64, g.hour as i64, g.minute as i64, 0); Cal { zone: if z == 0 { "GMT".into() } else { zn(z) }, ..Default::default() }.join(&v) + g.second }
extern "sysv64" fn week_day(t: f64, z: Id) -> i32 { let p = Cal { zone: if z == 0 { "GMT".into() } else { zn(z) }, ..Default::default() }.parts(t)[9]; if p == 1 { 7 } else { p as i32 - 1 } }
pub fn all() -> Vec<crate::c::T> { vec![table! {
    "_CFTimeZoneCopySystem" => z_here, "_CFTimeZoneCopyDefault" => z_here, "_CFTimeZoneGetName" => z_name, "_CFTimeZoneCreateWithName" => z_make, "_CFTimeZoneCreateWithTimeIntervalFromGMT" => z_far, "_CFTimeZoneGetSecondsFromGMT" => z_off, "_CFTimeZoneIsDaylightSavingTime" => z_sun, "_CFTimeZoneCopyAbbreviation" => z_short, "_CFTimeZoneGetNextDaylightSavingTimeTransition" => z_next, "_CFTimeZoneCopyKnownNames" => z_known,
    "_CFDateFormatterCreate" => df_make, "_CFDateFormatterCreateStringWithDate" => df_text, "_CFDateFormatterCreateStringWithAbsoluteTime" => df_at, "_CFDateFormatterSetFormat" => df_set, "_CFDateFormatterGetFormat" => df_form, "_CFDateFormatterCreateDateFromString" => df_read, "_CFDateFormatterGetAbsoluteTimeFromString" => df_read_at, "_CFDateFormatterCreateDateFormatFromTemplate" => df_like, "_CFDateFormatterSetProperty" => df_prop,
    "_CFCalendarCopyCurrent" => cal_now, "_CFCalendarCreateWithIdentifier" => cal_make, "_CFCalendarSetTimeZone" => cal_zone, "_CFCalendarCopyTimeZone" => cal_zone_of, "_CFCalendarGetFirstWeekday" => cal_first, "_CFCalendarSetFirstWeekday" => cal_first_set, "_CFCalendarGetMinimumDaysInFirstWeek" => cal_least, "_CFCalendarGetIdentifier" => cal_id, "_CFCalendarGetRangeOfUnit" => cal_range, "_CFCalendarGetOrdinalityOfUnit" => cal_nth,
    "_CFAbsoluteTimeGetGregorianDate" => greg_of, "_CFGregorianDateGetAbsoluteTime" => greg_at, "_CFAbsoluteTimeGetDayOfWeek" => week_day,
}] }

#[cfg(test)] mod tests {
    use super::*;
    fn at(y: i64, m: i64, d: i64, h: i64, mi: i64, s: i64, z: &str) -> f64 { let mut v = [UNSET; 16]; (v[2], v[3], v[4], v[5], v[6], v[7]) = (y, m, d, h, mi, s); k(z).join(&v) }
    fn k(z: &str) -> Cal { Cal { zone: z.into(), ..Default::default() } }
    fn f(p: &str, z: &str) -> Form { Form { pat: p.into(), cal: k(z), ..Default::default() } }
    #[test] fn zones() {
        let t = |y, m, d, h| (at(y, m, d, h, 0, 0, "GMT") + EPOCH) as i64;
        assert_eq!(stand("America/New_York", t(2026, 1, 15, 12)), (-18000, false, "EST".into())); assert_eq!(stand("America/New_York", t(2026, 7, 15, 12)), (-14400, true, "EDT".into())); assert_eq!(stand("Europe/Berlin", t(2045, 7, 1, 0)).0, 7200); assert_eq!(stand("Asia/Kolkata", t(2026, 7, 1, 0)).0, 19800); assert_eq!(stand("Australia/Sydney", t(2050, 1, 1, 0)), (39600, true, "AEDT".into()));
        assert_eq!(change("America/New_York", t(2026, 1, 1, 0)), Some(t(2026, 3, 8, 7))); assert_eq!(fixed("GMT-0330"), Some(-12600)); assert_eq!(fixed("GMT+5"), Some(18000)); assert_eq!(gmt(-12600), "GMT-0330"); assert!(known("Nowhere/Land").is_none());
    }
    #[test] fn writing_and_reading() {
        let t = at(2026, 3, 5, 15, 7, 9, "America/Los_Angeles") + 0.25; let g = |p: &str| f(p, "America/Los_Angeles").text(t);
        assert_eq!(g("yyyy-MM-dd'T'HH:mm:ssZ"), "2026-03-05T15:07:09-0800"); assert_eq!(g("EEE, MMM d, yy h:mm a z"), "Thu, Mar 5, 26 3:07 PM PST"); assert_eq!(g("XXXXX ZZZZ SSS D"), "-08:00 GMT-08:00 250 64"); assert_eq!(g("zzzz"), "Pacific Standard Time"); assert_eq!(f("HH:mm XXX", "UTC").text(t), "23:07 Z");
        for p in ["yyyy-MM-dd'T'HH:mm:ssZ", "yyyyMMddHHmmss", "EEEE, MMMM d, yyyy 'at' h:mm:ss a z", "dd/MM/yy HH.mm.ss"] { let f = f(p, "America/Los_Angeles"); assert_eq!(f.read(&f.text(t)), Some(t.floor()), "{p}") }
        assert_eq!(f("yyyy-MM-dd", "UTC").read("2026-02-30"), None); assert_eq!(f("yyyy-MM-dd", "UTC").read("soon"), None); assert_eq!(f("HH:mm", "UTC").read("10:30"), Some(at(2000, 1, 1, 10, 30, 0, "UTC")));
        let iso = Form { iso: Some(1907), cal: k("GMT"), ..Default::default() }; assert_eq!(iso.text(t), "2026-03-05T23:07:09Z"); assert_eq!(iso.read("2026-03-05T15:07:09-08:00"), Some(t.floor())); assert_eq!(Form { iso: Some(1907 | 2048), cal: k("GMT"), ..Default::default() }.read("2026-03-05T23:07:09.250Z"), Some(t));
        assert_eq!(Form { date: 2, time: 1, cal: k("UTC"), ..Default::default() }.text(t), "Mar 5, 2026, 11:07 PM"); assert_eq!(template("MMMdjmm"), "MMM d, h:mm a"); assert_eq!(template("yMMMMEEEEd"), "EEEE, MMMM d, y"); assert_eq!(template("HHmm"), "HH:mm");
    }
    #[test] fn calendar() {
        let c = k("America/New_York"); let t = at(2026, 1, 31, 10, 0, 0, "America/New_York"); assert_eq!(c.plus(t, 3, 1), at(2026, 2, 28, 10, 0, 0, "America/New_York")); assert_eq!(c.plus(at(2026, 3, 7, 12, 0, 0, "America/New_York"), 4, 1) - at(2026, 3, 7, 12, 0, 0, "America/New_York"), 23. * 3600.);
        let p = c.parts(t); assert_eq!((p[9], p[12], p[13], p[14], p[11]), (7, 5, 5, 2026, 1)); let iso = Cal { first: 2, least: 4, ..k("UTC") }; let p = iso.parts(at(2027, 1, 2, 0, 0, 0, "UTC")); assert_eq!((p[13], p[14]), (53, 2026)); let mut v = [UNSET; 16]; (v[14], v[13], v[9]) = (2026, 53, 7); assert_eq!(iso.join(&v), at(2027, 1, 2, 0, 0, 0, "UTC"));
        assert_eq!(c.range(4, 3, at(2028, 2, 3, 0, 0, 0, "America/New_York")), Some((1, 29))); let mut w = [UNSET; 16]; w[5] = 9; assert_eq!(c.next(t, &w, false), Some(at(2026, 2, 1, 9, 0, 0, "America/New_York"))); assert_eq!(c.next(t, &w, true), Some(at(2026, 1, 31, 9, 0, 0, "America/New_York"))); let mut w = [UNSET; 16]; w[9] = 2; assert_eq!(c.next(t, &w, false), Some(at(2026, 2, 2, 0, 0, 0, "America/New_York"))); let mut w = [UNSET; 16]; w[3] = 2; w[4] = 29; assert_eq!(c.next(t, &w, false), Some(at(2028, 2, 29, 0, 0, 0, "America/New_York")));
        let v = c.between(t, at(2027, 3, 2, 11, 30, 0, "America/New_York"), 1 << 2 | 1 << 3 | 1 << 4 | 1 << 5 | 1 << 6); assert_eq!((v[2], v[3], v[4], v[5], v[6]), (1, 1, 2, 1, 30));
    }
    #[test] fn how_long() {
        let l = |u: u64, s: i64, t: f64| lasted(&Long { units: u, style: s, cal: k("GMT"), ..Default::default() }, 0., t); let hms = 32 | 64 | 128; assert_eq!(l(hms, 0, 3723.), "1:02:03"); assert_eq!(l(64 | 128, 0, 5.), "0:05"); assert_eq!(l(hms, 1, 3600.), "1h"); assert_eq!(l(hms, 3, 3660.), "1 hour, 1 minute"); assert_eq!(l(hms, 2, 7325.), "2 hr, 2 min, 5 sec");
        let a = Ago { cal: k("GMT"), ..Default::default() }; assert_eq!(since(&a, 0., 7200.), "2 hours ago"); assert_eq!(since(&a, 86400. * 3., 0.), "in 3 days"); assert_eq!(since(&Ago { named: true, cal: k("GMT"), ..Default::default() }, 0., 86400.), "yesterday");
    }
}
