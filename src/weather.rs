//! The weather for one place somebody typed in, from Open-Meteo: free, no account, nothing about the person sent.
//! Asked only while something shows it, at most every half hour.
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Now {
    /// Celsius: now, the day's high and low
    pub t: f32,
    pub hi: f32,
    pub lo: f32,
    /// What the sky does, as the World Meteorological Organization numbers it
    pub code: u32,
    pub day: bool,
    /// The next hours: hour of the day, Celsius, code
    pub hours: Vec<(u32, f32, u32)>,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub name: String,
    pub region: String,
    pub at: (f32, f32),
}
struct Kept {
    at: (f32, f32),
    asked: Instant,
    now: Option<Now>,
}
static LAST: Mutex<Option<Kept>> = Mutex::new(None);
static FOUND: Mutex<(String, Option<Vec<Place>>)> = Mutex::new((String::new(), None));

pub fn read(d: &[u8]) -> Option<Now> {
    let v: serde_json::Value = serde_json::from_slice(d).ok()?;
    let f = |v: &serde_json::Value| v.as_f64().map(|v| v as f32);
    let (c, d, h) = (&v["current"], &v["daily"], &v["hourly"]);
    let from = c["time"].as_str()?.get(..13)?.to_string();
    let times = h["time"].as_array()?;
    let i = times.iter().position(|t| t.as_str().is_some_and(|t| t.starts_with(&from))).unwrap_or(0);
    let hours = (i + 1..times.len().min(i + 7)).filter_map(|i| Some((times[i].as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i])?, h["weather_code"][i].as_u64()? as u32))).collect();
    Some(Now { t: f(&c["temperature_2m"])?, hi: f(&d["temperature_2m_max"][0])?, lo: f(&d["temperature_2m_min"][0])?, code: c["weather_code"].as_u64()? as u32, day: c["is_day"].as_u64() != Some(0), hours })
}
pub fn places(d: &[u8]) -> Vec<Place> {
    let v: serde_json::Value = serde_json::from_slice(d).unwrap_or_default();
    v["results"].as_array().into_iter().flatten().filter_map(|p| {
        let s = |k: &str| p[k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect::<String>();
        let region = [s("admin1"), s("country")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        Some(Place { name: s("name"), region, at: (p["latitude"].as_f64()? as f32, p["longitude"].as_f64()? as f32) })
    }).filter(|p| !p.name.is_empty()).take(5).collect()
}
/// What is known by now. Asks again in the background when that is old.
pub fn now(at: (f32, f32)) -> Option<Now> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_json("weather", &format!("{} {}", at.0, at.1));
    #[cfg(not(target_arch = "wasm32"))]
    look(at)
}
#[cfg(not(target_arch = "wasm32"))]
fn look(at: (f32, f32)) -> Option<Now> {
    if at == (0., 0.) {
        return None;
    }
    let mut g = LAST.lock().unwrap();
    let old = g.as_ref().is_none_or(|k| k.at != at || k.asked.elapsed() > if k.now.is_some() { Duration::from_secs(1800) } else { Duration::from_secs(120) });
    let have = g.as_ref().filter(|k| k.at == at).and_then(|k| k.now.clone());
    if old {
        *g = Some(Kept { at, asked: Instant::now(), now: have.clone() });
        std::thread::spawn(move || {
            // two decimals are a kilometer: enough for weather, and no more than that goes out
            let u = format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code,is_day&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=2", at.0, at.1);
            if let Some(n) = crate::plat::ask(&u, 256 << 10).as_deref().and_then(read) {
                if let Some(k) = LAST.lock().unwrap().as_mut().filter(|k| k.at == at) {
                    k.now = Some(n)
                }
            }
        });
    }
    have
}
/// Looks for places by name. None while looking.
pub fn find(q: &str) -> Option<Vec<Place>> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_json("places", q);
    #[cfg(not(target_arch = "wasm32"))]
    search(q)
}
#[cfg(not(target_arch = "wasm32"))]
fn search(q: &str) -> Option<Vec<Place>> {
    let q = q.trim().to_string();
    if q.chars().count() < 2 {
        return Some(vec![]);
    }
    let mut g = FOUND.lock().unwrap();
    if g.0 != q {
        *g = (q.clone(), None);
        std::thread::spawn(move || {
            // whoever is still typing isn't asked about
            std::thread::sleep(Duration::from_millis(350));
            if FOUND.lock().unwrap().0 != q {
                return;
            }
            let name: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            let l = crate::plat::ask(&format!("https://geocoding-api.open-meteo.com/v1/search?name={name}&count=5&language=en&format=json"), 64 << 10).map(|d| places(&d)).unwrap_or_default();
            let mut g = FOUND.lock().unwrap();
            if g.0 == q {
                g.1 = Some(l)
            }
        });
    }
    g.1.clone()
}
/// A symbol and a word for a code.
pub fn sky(code: u32, day: bool) -> (&'static str, &'static str) {
    match code {
        0 => if day { ("sun", "Sunny") } else { ("moon", "Clear") },
        1 | 2 => if day { ("cloud-sun", "Partly Cloudy") } else { ("cloud-moon", "Partly Cloudy") },
        3 => ("cloud", "Cloudy"),
        45 | 48 => ("cloud-fog", "Fog"),
        51..=57 => ("cloud-drizzle", "Drizzle"),
        61..=67 | 80..=82 => ("cloud-rain", "Rain"),
        71..=77 | 85 | 86 => ("cloud-snow", "Snow"),
        95..=99 => ("cloud-lightning", "Thunderstorm"),
        _ => ("cloud", "Cloudy"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_the_service_says() {
        let d = br#"{"current":{"time":"2026-12-24T01:15","temperature_2m":-1.5,"weather_code":71,"is_day":0},"hourly":{"time":["2026-12-24T00:00","2026-12-24T01:00","2026-12-24T02:00","2026-12-24T03:00"],"temperature_2m":[0,-1,-2,-3],"weather_code":[3,71,71,0]},"daily":{"temperature_2m_max":[3.1],"temperature_2m_min":[-4]}}"#;
        let n = read(d).unwrap();
        assert_eq!((n.t, n.hi, n.lo, n.code, n.day), (-1.5, 3.1, -4., 71, false));
        assert_eq!(n.hours, vec![(2, -2., 71), (3, -3., 0)]);
        assert_eq!(sky(n.code, n.day).1, "Snow");
        assert!(read(b"{}").is_none() && read(b"<html>").is_none());
        let p = places(br#"{"results":[{"name":"Memphis","latitude":35.15,"longitude":-90.05,"admin1":"Tennessee","country":"United States"},{"name":""}]}"#);
        assert_eq!((p.len(), p[0].region.as_str()), (1, "Tennessee, United States"));
    }
}
