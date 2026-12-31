//! Weather: now, the next hours, ten days, and what else the sky has to say. From Open-Meteo, for places you choose.
use super::*;
use crate::weather::{sky, Place};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Report {
    pub t: f32,
    pub feels: f32,
    pub code: u32,
    pub day: bool,
    pub wet: f32,
    pub wind: f32,
    pub from: f32,
    pub gust: f32,
    pub press: f32,
    pub uv: f32,
    pub see: f32,
    /// Hour of the day, degrees, code, chance of rain, daylight
    pub hours: Vec<(u32, f32, u32, f32, bool)>,
    /// Date, low, high, code, chance of rain
    pub days: Vec<(String, f32, f32, u32, f32)>,
    pub rise: String,
    pub set: String,
    /// Minutes since midnight there
    pub clock: u32,
}
pub fn read(d: &[u8]) -> Option<Report> {
    let v: serde_json::Value = serde_json::from_slice(d).ok()?;
    let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.) as f32;
    let (c, d, h) = (&v["current"], &v["daily"], &v["hourly"]);
    let time = c["time"].as_str()?;
    let hm = |s: &str| Some(s.get(11..13)?.parse::<u32>().ok()? * 60 + s.get(14..16)?.parse::<u32>().ok()?);
    let hs = h["time"].as_array()?;
    let i = hs.iter().position(|t| t.as_str().is_some_and(|t| t.get(..13) == time.get(..13))).unwrap_or(0);
    let hours = (i..hs.len().min(i + 25)).filter_map(|i| Some((hs[i].as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i]), h["weather_code"][i].as_u64()? as u32, f(&h["precipitation_probability"][i]), h["is_day"][i].as_u64() != Some(0)))).collect();
    let days = d["time"].as_array()?.iter().enumerate().filter_map(|(i, t)| Some((t.as_str()?.to_string(), f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), d["weather_code"][i].as_u64()? as u32, f(&d["precipitation_probability_max"][i])))).collect();
    let at = |k: &str| d[k][0].as_str().and_then(|s| s.get(11..16)).unwrap_or("").to_string();
    Some(Report { t: c["temperature_2m"].as_f64()? as f32, feels: f(&c["apparent_temperature"]), code: c["weather_code"].as_u64()? as u32, day: c["is_day"].as_u64() != Some(0), wet: f(&c["relative_humidity_2m"]), wind: f(&c["wind_speed_10m"]), from: f(&c["wind_direction_10m"]), gust: f(&c["wind_gusts_10m"]), press: f(&c["surface_pressure"]), uv: f(&d["uv_index_max"][0]), see: f(&h["visibility"][i]) / 1000., hours, days, rise: at("sunrise"), set: at("sunset"), clock: hm(time)? })
}
type Known = Arc<Mutex<(u64, Vec<((f32, f32), Option<Report>, bool)>)>>;
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Kept { places: Vec<Place> }
pub struct Sky {
    b: Kept,
    pick: usize,
    known: Known,
    seen: u64,
    find: String,
    asked: std::time::Instant,
}
impl Sky {
    pub fn new(cx: &mut Cx) -> Sky {
        let mut b: Kept = load("weather");
        let c = &cx.cfg;
        // the place the widgets use comes first
        if c.city_at != (0., 0.) && !b.places.iter().any(|p| p.at == c.city_at) { b.places.insert(0, Place { name: c.city.clone(), region: String::new(), at: c.city_at }) }
        let s = Sky { b, pick: 0, known: Default::default(), seen: 0, find: String::new(), asked: std::time::Instant::now() };
        s.fetch();
        s
    }
    fn fetch(&self) {
        let l: Vec<(f32, f32)> = self.b.places.iter().map(|p| p.at).collect();
        let k = self.known.clone();
        std::thread::spawn(move || for at in l {
            let u = format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m,wind_direction_10m,wind_gusts_10m,surface_pressure&hourly=temperature_2m,weather_code,precipitation_probability,is_day,visibility&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=10", at.0, at.1);
            let r = crate::plat::ask(&u, 512 << 10).as_deref().and_then(read);
            let mut g = k.lock().unwrap();
            g.0 += 1;
            match g.1.iter_mut().find(|x| x.0 == at) { Some(x) => if r.is_some() { x.1 = r }, None => { let bad = r.is_none(); g.1.push((at, r, bad)) } }
            drop(g);
            if let Some(w) = crate::views::terminal::WAKE.get() { w() }
        });
    }
    fn of(&self, at: (f32, f32)) -> (Option<Report>, bool) { self.known.lock().unwrap().1.iter().find(|x| x.0 == at).map_or((None, false), |x| (x.1.clone(), x.2)) }
}
/// The sky's own colors, by weather and time of day.
fn air(r: Option<&Report>) -> (Col, Col) {
    let Some(r) = r else { return (rgb(0x5b7fa8), rgb(0x86a6c8)) };
    let (a, b) = match (r.code, r.day) {
        (0..=2, true) => (0x2f7fd8, 0x7fbcf0),
        (0..=2, false) => (0x0c1433, 0x2f3f74),
        (3, true) => (0x5f7d9c, 0x9db3c8),
        (45 | 48, _) => (0x6d7680, 0xa4abb2),
        (71..=77 | 85 | 86, true) => (0x6d8cae, 0xc4d4e4),
        (95..=99, _) => (0x23273c, 0x4d5474),
        (_, true) => (0x46607c, 0x7d95ad),
        _ => (0x141c30, 0x3a4660),
    };
    (rgb(a), rgb(b))
}
impl Tool for Sky {
    fn pretend(&mut self) {
        let one = |t: f32, code: u32, day: bool, clock: u32| Report { t, feels: t - 1., code, day, wet: 62., wind: 14., from: 250., gust: 31., press: 1018., uv: 3.2, see: 22., clock, rise: "07:52".into(), set: "17:21".into(),
            hours: (0..25).map(|i| { let h = (clock / 60 + i) % 24; (h, t + 3. * ((h as f32 - 8.) / 24. * std::f32::consts::TAU).sin(), [code, code, 3, 61, 61, 2][(i / 2) as usize % 6], if i > 5 && i < 10 { 60. } else { 5. }, (8..17).contains(&h)) }).collect(),
            days: (0..10).map(|i| ((chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap() + chrono::Duration::days(i)).to_string(), t - 6. + (i as f32 * 1.7).sin() * 3., t + 2. + (i as f32 * 1.1).cos() * 4., [code, 2, 61, 3, 0, 0, 80, 2, 3, 1][i as usize], [0., 10., 80., 20., 0., 0., 60., 10., 25., 0.][i as usize])).collect() };
        let p = |n: &str, at| Place { name: n.into(), region: String::new(), at };
        self.b.places = vec![p("Lisbon", (38.72, -9.14)), p("Reykjavík", (64.15, -21.94)), p("Tokyo", (35.68, 139.69))];
        *self.known.lock().unwrap() = (1, vec![((38.72, -9.14), Some(one(16., 1, true, 14 * 60 + 41)), false), ((64.15, -21.94), Some(one(-2., 73, false, 14 * 60 + 41)), false), ((35.68, 139.69), Some(one(7., 0, false, 23 * 60 + 41)), false)])
    }
    fn fresh(&mut self) -> bool { let n = self.known.lock().unwrap().0; std::mem::replace(&mut self.seen, n) != n }
    fn act(&mut self, cx: &mut Cx, what: &str) {
        let (k, v) = what.split_once(':').unwrap_or((what, ""));
        let n: usize = v.parse().unwrap_or(usize::MAX);
        if n >= self.b.places.len() { return }
        match k {
            "drop" => { self.b.places.remove(n); self.pick = 0 }
            "first" => { let p = self.b.places.remove(n); (cx.cfg.city, cx.cfg.city_at) = (p.name.clone(), p.at); self.b.places.insert(0, p); self.pick = 0; cx.send(Cmd::ConfigChanged) }
            _ => {}
        }
        save("weather", &self.b);
    }
    fn draw(&mut self, ui: &mut Ui, k: &Kit) {
        let f_ = ui.cx.cfg.fahrenheit;
        let h24 = ui.cx.cfg.clock_24h;
        let deg = move |t: f32| format!("{:.0}°", if f_ { t * 1.8 + 32. } else { t });
        if self.asked.elapsed().as_secs() > 1200 { self.asked = std::time::Instant::now(); self.fetch() }
        let now = self.b.places.get(self.pick).cloned();
        let (rep, bad) = now.as_ref().map_or((None, false), |p| self.of(p.at));
        let (a, b) = air(rep.as_ref());
        ui.c.rr_grad(k.q, 0., a, b, false);
        let w = |x: f32| Col::WHITE.a(x);
        // ---- places
        let sw = 232.;
        ui.c.rect(r(k.q.x, k.q.y, sw, k.q.h), Col::BLACK.a(0.13));
        let q = r(k.q.x + 12., k.q.y + 54., sw - 24., 30.);
        ui.c.rr(q, 15., w(0.16));
        ui.c.sym_w("search", q.x + 16., q.cy(), 13.5, w(0.8), 2.4);
        let th = ui.cx.th.clone();
        (ui.cx.th.text, ui.cx.th.text3, ui.cx.th.accent) = (Col::WHITE, w(0.7), Col::WHITE);
        ui.field(hid("sky-find", 0), r(q.x + 22., q.y, q.w - 30., q.h), &mut self.find, "Search for a city", F(13., REG), true);
        ui.cx.th = th;
        let mut y = q.bottom() + 10.;
        if self.find.trim().chars().count() > 1 {
            match crate::weather::find(&self.find) {
                None => { ui.c.text(r(q.x + 6., y, q.w, 24.), "Looking…", F(12.6, REG), w(0.8), Al::L); ui.m.blink = true }
                Some(l) if l.is_empty() => { ui.c.text(r(q.x + 6., y, q.w, 24.), "No such place", F(12.6, REG), w(0.8), Al::L); }
                Some(l) => for (i, p) in l.into_iter().enumerate() {
                    let b = r(q.x, y, q.w, 42.);
                    y += 44.;
                    let o = ui.click(hid("sky-hit", i), b);
                    ui.c.rr(b, 10., w(if o.hover { 0.22 } else { 0.10 }));
                    ui.c.text(r(b.x + 12., b.y + 4., b.w - 20., 18.), &fit(&crate::tongue::own(&p.name), F(13., SEMI), b.w - 20., false), F(13., SEMI), w(1.), Al::L);
                    ui.c.text(r(b.x + 12., b.y + 21., b.w - 20., 16.), &fit(&crate::tongue::own(&p.region), F(11.4, REG), b.w - 20., false), F(11.4, REG), w(0.78), Al::L);
                    if o.clicked {
                        if !self.b.places.iter().any(|x| x.at == p.at) {
                            if ui.cx.cfg.city_at == (0., 0.) { (ui.cx.cfg.city, ui.cx.cfg.city_at) = (p.name.clone(), p.at); ui.cx.send(Cmd::ConfigChanged) }
                            self.b.places.push(p);
                            save("weather", &self.b);
                            self.fetch()
                        }
                        self.pick = self.b.places.len() - 1;
                        self.find.clear()
                    }
                },
            }
        } else {
            for (i, p) in self.b.places.clone().iter().enumerate() {
                let b = r(q.x, y, q.w, 74.);
                y += 82.;
                let (x, _) = self.of(p.at);
                let (c, d) = air(x.as_ref());
                let o = ui.click(hid("sky-p", i), b);
                ui.c.rr_grad(b, 13., c, d, false);
                ui.c.stroke(b, 13., if i == self.pick { 2. } else { 0.7 }, w(if i == self.pick { 0.85 } else { 0.22 }));
                ui.c.text(r(b.x + 13., b.y + 9., b.w - 84., 20.), &fit(&crate::tongue::own(&p.name), F(14.6, BOLD), b.w - 84., false), F(14.6, BOLD), w(1.), Al::L);
                if let Some(x) = &x {
                    let t = x.clock as i64;
                    ui.c.text(r(b.x + 13., b.y + 28., 120., 15.), &hour(t as u32 / 60, Some(t as u32 % 60), h24), F(11.2, MED), w(0.85), Al::L);
                    ui.c.text(r(b.x, b.y + 6., b.w - 12., 34.), &deg(x.t), F(29., REG), w(1.), Al::Rt);
                    ui.c.text(r(b.x + 13., b.bottom() - 23., b.w - 100., 16.), &fit(sky(x.code, x.day).1, F(11.6, MED), b.w - 110., false), F(11.6, MED), w(0.95), Al::L);
                    if let Some(d) = x.days.first() { ui.c.text(r(b.x, b.bottom() - 23., b.w - 12., 16.), &format!("H:{} L:{}", deg(d.2), deg(d.1)), F(11.4, MED), w(0.95), Al::Rt); }
                }
                if o.clicked { self.pick = i }
                if o.right { here(ui, vec![Item::new("Use for Widgets and the Lock Screen", todo("weather", &format!("first:{i}"))).dis(i == 0), Item::sep(), Item::new("Remove", todo("weather", &format!("drop:{i}")))]) }
            }
        }
        // ---- the chosen one
        let v = r(k.q.x + sw, k.q.y, k.q.w - sw, k.q.h);
        let (Some(p), Some(x)) = (&now, &rep) else {
            let t = if now.is_none() { "Search for your city" } else if bad { "The weather can't be reached right now" } else { "Asking for the weather…" };
            ui.c.text(R::center(v.cx(), v.cy(), v.w, 30.), t, F(18., SEMI), w(0.9), Al::C);
            return
        };
        let id = hid("sky", 0);
        let tall = 806.;
        let off = ui.scroll_begin(id, v, tall);
        let mut y = v.y + 40. - off;
        ui.c.text(r(v.x, y, v.w, 34.), &crate::tongue::own(&p.name), F(28., REG), w(1.), Al::C);
        ui.c.text(r(v.x + 8., y + 32., v.w, 78.), &deg(x.t), F(76., REG), w(1.), Al::C);
        ui.c.text(r(v.x, y + 112., v.w, 22.), sky(x.code, x.day).1, F(16.5, MED), w(0.92), Al::C);
        if let Some(d) = x.days.first() { ui.c.text(r(v.x, y + 134., v.w, 22.), &format!("H:{}  L:{}", deg(d.2), deg(d.1)), F(16.5, MED), w(0.95), Al::C); }
        y += 176.;
        let card = |ui: &mut Ui, q: R, s: &str, t: &str| {
            ui.c.rr(q, 15., Col::BLACK.a(0.13));
            ui.c.rr(q, 15., w(0.07));
            ui.c.sym_w(s, q.x + 18., q.y + 16., 11.5, w(0.72), 2.3);
            ui.c.text(r(q.x + 28., q.y + 7., q.w - 40., 18.), t, F(10.8, SEMI), w(0.72), Al::L);
        };
        let (cx, cw) = (v.x + 22., v.w - 44.);
        // hours
        let q = r(cx, y, cw, 122.);
        card(ui, q, "clock", "NEXT 24 HOURS");
        let hid_ = hid("sky-h", self.pick);
        let step = 53.;
        let most = (x.hours.len() as f32 * step + 16. - q.w).max(0.);
        let go = ui.m.anim.entry(hid_).or_insert(0.);
        *go = go.clamp(0., most);
        let sx = *go;
        for (s, d) in [("chevron-left", -1f32), ("chevron-right", 1.)] {
            let b = R::center(q.right() - 44. + if d > 0. { 26. } else { 0. }, q.y + 16., 22., 20.);
            let can = if d < 0. { sx > 1. } else { sx < most - 1. };
            if ui.click(hid(s, 77), b).clicked && can { *ui.m.anim.get_mut(&hid_).unwrap() = (sx + d * step * 6.).clamp(0., most) }
            ui.c.sym_w(s, b.cx(), b.cy(), 13., w(if can { 0.95 } else { 0.3 }), 2.6)
        }
        ui.clip_push(r(q.x + 6., q.y + 28., q.w - 12., q.h - 30.));
        for (i, (h, t, c, rain, day)) in x.hours.iter().enumerate() {
            let b = r(q.x + 8. + i as f32 * step - sx, q.y + 32., step, 88.);
            if b.right() < q.x || b.x > q.right() { continue }
            ui.c.text(r(b.x, b.y, b.w, 18.), &if i == 0 { "Now".into() } else { hour(*h, None, h24) }, F(12., SEMI), w(1.), Al::C);
            symbol(ui, sky(*c, *day).0, b.cx(), b.y + 36., 20.);
            if *rain >= 20. { ui.c.text(r(b.x, b.y + 47., b.w, 14.), &format!("{rain:.0}%"), F(10., SEMI), rgb(0x8fd8ff), Al::C); }
            ui.c.text(r(b.x, b.y + 62., b.w, 18.), &deg(*t), F(14., SEMI), w(1.), Al::C);
        }
        ui.clip_pop();
        y += 134.;
        // ten days on the left, details on the right
        let lw = (cw * 0.54).round();
        let q = r(cx, y, lw, 34. + x.days.len() as f32 * 35. + 4.);
        card(ui, q, "calendar", "10-DAY FORECAST");
        let (lo, hi) = (x.days.iter().map(|d| d.1).fold(f32::MAX, f32::min), x.days.iter().map(|d| d.2).fold(f32::MIN, f32::max));
        for (i, (d, a, b, c, rain)) in x.days.iter().enumerate() {
            let l = r(q.x + 14., q.y + 30. + i as f32 * 35., q.w - 28., 35.);
            ui.c.rect(r(l.x, l.y, l.w, 0.7), w(0.16));
            let n = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map_or(d.clone(), |d| d.format("%a").to_string());
            ui.c.text(r(l.x, l.y, 60., l.h), if i == 0 { "Today" } else { &n }, F(13.6, SEMI), w(1.), Al::L);
            symbol(ui, sky(*c, true).0, l.x + 70., l.cy() - if *rain >= 20. { 5. } else { 0. }, 17.);
            if *rain >= 20. { ui.c.text(r(l.x + 50., l.y + 20., 40., 13.), &format!("{rain:.0}%"), F(9.8, SEMI), rgb(0x8fd8ff), Al::C); }
            ui.c.text(r(l.x + 86., l.y, 36., l.h), &deg(*a), F(13.6, SEMI), w(0.66), Al::Rt);
            ui.c.text(r(l.right() - 36., l.y, 36., l.h), &deg(*b), F(13.6, SEMI), w(1.), Al::Rt);
            let t = r(l.x + 132., l.cy() - 2.2, l.w - 176., 4.4);
            ui.c.rr(t, 2.2, Col::BLACK.a(0.18));
            let s = (hi - lo).max(1.);
            let (x0, x1) = (t.x + (a - lo) / s * t.w, t.x + (b - lo) / s * t.w);
            let hue = |t: f32| if t < 0. { rgb(0x7cc7ff) } else if t < 12. { rgb(0x6fd6c8) } else if t < 22. { rgb(0xc9d85a) } else if t < 30. { rgb(0xffb43a) } else { rgb(0xff6a3c) };
            for j in 0..24 {
                let (u, u1) = (j as f32 / 24., (j + 1) as f32 / 24.);
                let c = hue(a + (b - a) * u).mix(hue(a + (b - a) * u1), 0.5);
                let z = r(x0 + (x1 - x0) * u, t.y, (x1 - x0) / 24. + 0.4, t.h);
                if j == 0 || j == 23 { ui.c.rr(r(z.x - 1., z.y, z.w + 2., z.h), 2.2, c) } else { ui.c.rect(z, c) }
            }
            if i == 0 { ui.c.circle((t.x + (x.t - lo) / s * t.w).clamp(t.x, t.right()), t.cy(), 3.8, Col::WHITE) }
        }
        let (gx, gw) = (q.right() + 12., cw - lw - 12.);
        let half = (gw - 12.) / 2.;
        let dir = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][((x.from + 22.5) / 45.) as usize % 8];
        let speed = |v: f32| if f_ { format!("{:.0} mph", v * 0.6214) } else { format!("{v:.0} km/h") };
        let see = if f_ { format!("{:.0} mi", x.see * 0.6214) } else { format!("{:.0} km", x.see) };
        let uv = match x.uv as u32 { 0..=2 => "Low", 3..=5 => "Moderate", 6..=7 => "High", 8..=10 => "Very high", _ => "Extreme" };
        let sun = |s: &str| if h24 { s.to_string() } else { s.split_once(':').map_or(s.into(), |(h, m)| hour(h.parse().unwrap_or(0), m.parse().ok(), false)) };
        let cards = [("sun", "UV INDEX", format!("{:.0}", x.uv), uv.to_string()), ("sunset", "SUNSET", sun(&x.set), format!("Sunrise {}", sun(&x.rise))), ("wind", "WIND", speed(x.wind), format!("From {dir}, gusts {}", speed(x.gust))), ("droplet", "HUMIDITY", format!("{:.0}%", x.wet), "In the air right now".into()), ("eye", "VISIBILITY", see, if x.see > 9. { "Clear view".into() } else { "Hazy".into() }), ("gauge", "PRESSURE", format!("{:.0}", x.press), "hPa".into())];
        for (i, (s, t, a, b)) in cards.iter().enumerate() {
            let q = r(gx + (i % 2) as f32 * (half + 12.), y + (i / 2) as f32 * 132., half, 120.);
            card(ui, q, s, t);
            ui.c.text(r(q.x + 14., q.y + 32., q.w - 20., 34.), &fit(a, F(25., REG), q.w - 22., false), F(25., REG), w(1.), Al::L);
            ui.c.para(r(q.x + 14., q.bottom() - 40., q.w - 22., 15.), b, F(11.8, MED), w(0.9), 15., 2, Al::L);
        }
        ui.c.text(r(v.x, y + 410., v.w, 16.), "Weather from Open-Meteo.com", F(11., REG), w(0.6), Al::C);
        ui.scroll_end(id, v, tall)
    }
}
fn symbol(ui: &mut Ui, s: &str, x: f32, y: f32, k: f32) {
    let c = match s { "sun" => rgb(0xffd64a), "cloud-sun" => rgb(0xffe48a), "moon" | "cloud-moon" => rgb(0xe8ecff), _ => Col::WHITE };
    ui.c.sym_w(if s == "sun" { "*sun" } else { s }, x, y, k, c, 2.)
}
fn hour(h: u32, m: Option<u32>, h24: bool) -> String {
    let m = m.map_or(String::new(), |m| format!(":{m:02}"));
    if h24 { format!("{h:02}{}", if m.is_empty() { "".into() } else { m }) } else { format!("{}{m} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) }
}
#[cfg(test)]
mod tests {
    #[test]
    fn a_report() {
        let d = br#"{"current":{"time":"2026-12-24T14:30","temperature_2m":5.2,"apparent_temperature":3,"weather_code":61,"is_day":1,"wind_speed_10m":20},"hourly":{"time":["2026-12-24T13:00","2026-12-24T14:00","2026-12-24T15:00"],"temperature_2m":[5,6,7],"weather_code":[3,61,61],"precipitation_probability":[0,80,90],"is_day":[1,1,0],"visibility":[1000,24000,3000]},"daily":{"time":["2026-12-24","2026-12-25"],"temperature_2m_max":[7,8],"temperature_2m_min":[1,2],"weather_code":[61,0],"precipitation_probability_max":[90,5],"uv_index_max":[1.2,2],"sunrise":["2026-12-24T07:58"],"sunset":["2026-12-24T16:12"]}}"#;
        let x = super::read(d).unwrap();
        assert_eq!((x.clock, x.hours.len(), x.days.len(), x.set.as_str(), x.see), (870, 2, 2, "16:12", 24.));
        assert_eq!((super::hour(0, None, false), super::hour(15, Some(5), false), super::hour(7, None, true)), ("12 AM".into(), "3:05 PM".into(), "07".into()));
        assert!(super::read(b"no").is_none());
    }
}
