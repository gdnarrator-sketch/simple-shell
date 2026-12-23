//! Reads map tiles and draws them in the colors of the current look. The shapes come from OpenStreetMap by way of
//! OpenFreeMap, which asks for no account and no key; the drawing happens here.
use crate::gfx::Col;
use std::collections::HashMap;
use tiny_skia as sk;

/// A named place on the map, in parts of its tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub text: String,
    pub kind: Kind,
    /// Smaller is more important
    pub rank: i64,
    pub at: (f32, f32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Country,
    State,
    City,
    Town,
    Suburb,
    Water,
    Road,
    Poi,
}
#[derive(Clone, Debug)]
enum Val {
    S(String),
    N(f64),
}
/// 1 points, 2 lines, 3 areas
struct Feature {
    kind: u8,
    tags: Vec<(u32, u32)>,
    parts: Vec<Vec<(f32, f32)>>,
}
struct Layer {
    name: String,
    keys: Vec<String>,
    vals: Vec<Val>,
    list: Vec<Feature>,
}
pub struct Tile(Vec<Layer>);

/// Google's compact format, as far as map tiles use it.
struct Bits<'a>(&'a [u8]);
enum Field<'a> {
    Int(u64),
    Bytes(&'a [u8]),
    F64(f64),
    F32(f32),
}
impl<'a> Bits<'a> {
    fn int(&mut self) -> Option<u64> {
        let (mut v, mut s) = (0u64, 0);
        loop {
            let b = *self.0.first()?;
            self.0 = &self.0[1..];
            v |= ((b & 0x7f) as u64).checked_shl(s)?;
            if b < 0x80 {
                return Some(v);
            }
            s += 7;
            if s > 63 {
                return None;
            }
        }
    }
    fn next(&mut self) -> Option<(u64, Field<'a>)> {
        let k = self.int()?;
        let take = |me: &mut Self, n: usize| {
            let r = me.0.get(..n)?;
            me.0 = &me.0[n..];
            Some(r)
        };
        Some((k >> 3, match k & 7 {
            0 => Field::Int(self.int()?),
            1 => Field::F64(f64::from_le_bytes(take(self, 8)?.try_into().ok()?)),
            2 => {
                let n = self.int()? as usize;
                Field::Bytes(take(self, n)?)
            }
            5 => Field::F32(f32::from_le_bytes(take(self, 4)?.try_into().ok()?)),
            _ => return None,
        }))
    }
}
fn shape(b: &[u8], size: f32) -> Option<Vec<Vec<(f32, f32)>>> {
    let mut b = Bits(b);
    let (mut l, mut x, mut y) = (vec![], 0i64, 0i64);
    let zig = |v: u64| ((v >> 1) as i64) ^ -((v & 1) as i64);
    while !b.0.is_empty() {
        let c = b.int()?;
        let n = (c >> 3).min(1 << 20);
        match c & 7 {
            m @ (1 | 2) => {
                for _ in 0..n {
                    x += zig(b.int()?);
                    y += zig(b.int()?);
                    let p = (x as f32 / size, y as f32 / size);
                    if m == 1 { l.push(vec![p]) } else { l.last_mut()?.push(p) }
                }
            }
            7 => {
                if let Some(p) = l.last_mut() {
                    if let Some(a) = p.first().copied() {
                        p.push(a)
                    }
                }
            }
            _ => return None,
        }
    }
    Some(l)
}
impl Tile {
    pub fn read(b: &[u8]) -> Option<Tile> {
        let mut own = vec![];
        let b = if b.starts_with(&[0x1f, 0x8b]) {
            use std::io::Read;
            flate2::read::GzDecoder::new(b).take(32 << 20).read_to_end(&mut own).ok()?;
            &own[..]
        } else {
            b
        };
        let mut t = Bits(b);
        let mut out = vec![];
        while !t.0.is_empty() {
            let (3, Field::Bytes(l)) = t.next()? else { continue };
            let mut size = 4096f32;
            let mut o = Layer { name: String::new(), keys: vec![], vals: vec![], list: vec![] };
            let mut raw = vec![];
            let mut l = Bits(l);
            while !l.0.is_empty() {
                match l.next()? {
                    (1, Field::Bytes(b)) => o.name = String::from_utf8_lossy(b).into(),
                    (2, Field::Bytes(b)) => raw.push(b),
                    (3, Field::Bytes(b)) => o.keys.push(String::from_utf8_lossy(b).into()),
                    (4, Field::Bytes(b)) => {
                        let mut v = Bits(b);
                        o.vals.push(match v.next() {
                            Some((1, Field::Bytes(s))) => Val::S(String::from_utf8_lossy(s).into()),
                            Some((_, Field::F32(f))) => Val::N(f as f64),
                            Some((_, Field::F64(f))) => Val::N(f),
                            Some((6, Field::Int(i))) => Val::N(((i >> 1) as i64 ^ -((i & 1) as i64)) as f64),
                            Some((_, Field::Int(i))) => Val::N(i as i64 as f64),
                            _ => Val::N(0.),
                        })
                    }
                    (5, Field::Int(n)) => size = n.clamp(1, 1 << 20) as f32,
                    _ => {}
                }
            }
            for f in raw {
                let (mut kind, mut tags, mut geo) = (0, vec![], None);
                let mut f = Bits(f);
                while !f.0.is_empty() {
                    match f.next()? {
                        (2, Field::Bytes(b)) => {
                            let mut b = Bits(b);
                            while !b.0.is_empty() {
                                tags.push((b.int()? as u32, b.int()? as u32))
                            }
                        }
                        (3, Field::Int(k)) => kind = k as u8,
                        (4, Field::Bytes(b)) => geo = shape(b, size),
                        _ => {}
                    }
                }
                if let Some(parts) = geo {
                    o.list.push(Feature { kind, tags, parts })
                }
            }
            out.push(o)
        }
        Some(Tile(out))
    }
    fn layer(&self, n: &str) -> Option<&Layer> {
        self.0.iter().find(|l| l.name == n)
    }
}
impl Layer {
    fn val(&self, f: &Feature, k: &str) -> Option<&Val> {
        let k = self.keys.iter().position(|x| x == k)? as u32;
        f.tags.iter().find(|t| t.0 == k).and_then(|t| self.vals.get(t.1 as usize))
    }
    fn text(&self, f: &Feature, k: &str) -> &str {
        match self.val(f, k) {
            Some(Val::S(s)) => s,
            _ => "",
        }
    }
    fn num(&self, f: &Feature, k: &str) -> Option<f64> {
        match self.val(f, k) {
            Some(Val::N(n)) => Some(*n),
            _ => None,
        }
    }
}

/// The colors of a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub land: Col,
    pub water: Col,
    pub park: Col,
    pub wood: Col,
    pub town: Col,
    pub sand: Col,
    pub building: Col,
    pub road: Col,
    pub edge: Col,
    pub main: Col,
    pub main_edge: Col,
    pub rail: Col,
    pub border: Col,
    pub text: Col,
    pub halo: Col,
}
/// Which part of a tile to draw: past the last level the same shapes are drawn larger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The level being looked at
    pub z: u32,
    /// How many times larger than the tile, and which piece of it
    pub n: u32,
    pub x: u32,
    pub y: u32,
}
impl Cut {
    fn put(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 * self.n as f32 - self.x as f32, p.1 * self.n as f32 - self.y as f32)
    }
}
fn path(f: &Feature, c: &Cut, px: f32, area: bool) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    for p in &f.parts {
        if p.len() < 2 {
            continue;
        }
        let q: Vec<_> = p.iter().map(|p| c.put(*p)).collect();
        // pieces that lie outside aren't worth the time
        let far = |k: fn(&(f32, f32)) -> f32| (q.iter().map(k).fold(f32::MAX, f32::min), q.iter().map(k).fold(f32::MIN, f32::max));
        let (x, y) = (far(|p| p.0), far(|p| p.1));
        if x.1 < -0.1 || x.0 > 1.1 || y.1 < -0.1 || y.0 > 1.1 {
            continue;
        }
        b.move_to(q[0].0 * px, q[0].1 * px);
        q[1..].iter().for_each(|p| b.line_to(p.0 * px, p.1 * px));
        if area {
            b.close()
        }
    }
    b.finish()
}
/// Draws one tile, `px` pixels wide.
pub fn draw(t: &Tile, c: Cut, i: &Ink, px: u32) -> sk::Pixmap {
    let mut o = sk::Pixmap::new(px, px).unwrap();
    let col = |c: Col| sk::Color::from_rgba8(c.0, c.1, c.2, c.3);
    o.fill(col(i.land));
    let s = px as f32;
    // road widths are for a tile of 512
    let k = s / 512.;
    let fill = |o: &mut sk::Pixmap, l: &Layer, f: &Feature, cl: Col| {
        if f.kind != 3 || l.list.is_empty() {
            return;
        }
        if let Some(p) = path(f, &c, s, true) {
            let mut a = sk::Paint { anti_alias: true, ..Default::default() };
            a.set_color(col(cl));
            o.fill_path(&p, &a, sk::FillRule::EvenOdd, Default::default(), None)
        }
    };
    for (name, of) in [("landcover", 0), ("landuse", 1), ("park", 2)] {
        let Some(l) = t.layer(name) else { continue };
        for f in &l.list {
            let cl = match (of, l.text(f, "class")) {
                (0, "wood") => i.wood,
                (0, "grass" | "wetland") => i.park,
                (0, "sand") => i.sand,
                (0, "ice") => i.town.mix(Col::WHITE, 0.5),
                (0, _) => continue,
                (1, "residential" | "suburb" | "neighbourhood" | "commercial" | "industrial" | "retail") if c.z < 15 => i.town,
                (1, "cemetery" | "pitch" | "park" | "playground" | "zoo" | "theme_park" | "garden") => i.park,
                (1, "school" | "university" | "hospital" | "college") => i.town,
                (1, _) => continue,
                _ if c.z < 7 => continue,
                _ => i.park.a(0.55),
            };
            fill(&mut o, l, f, cl)
        }
    }
    let line = |o: &mut sk::Pixmap, f: &Feature, w: f32, cl: Col, dash: Option<[f32; 2]>, round: bool| {
        if f.kind != 2 {
            return;
        }
        let Some(p) = path(f, &c, s, false) else { return };
        let mut a = sk::Paint { anti_alias: true, ..Default::default() };
        a.set_color(col(cl));
        let cap = if round { sk::LineCap::Round } else { sk::LineCap::Butt };
        let st = sk::Stroke { width: (w * k).max(0.35), line_cap: cap, line_join: sk::LineJoin::Round, dash: dash.and_then(|d| sk::StrokeDash::new(vec![d[0] * k, d[1] * k], 0.)), ..Default::default() };
        o.stroke_path(&p, &a, &st, Default::default(), None)
    };
    // how much wider things are when looked at more closely
    let zoom = 1.45f32.powi(c.z as i32 - 14);
    if let Some(l) = t.layer("waterway") {
        l.list.iter().for_each(|f| line(&mut o, f, if l.text(f, "class") == "river" { 3.4 * zoom.max(0.4) } else { 1.4 * zoom.max(0.4) }, i.water, None, true))
    }
    if let Some(l) = t.layer("water") {
        l.list.iter().for_each(|f| fill(&mut o, l, f, i.water))
    }
    if let Some(l) = t.layer("aeroway") {
        for f in &l.list {
            let w = if l.text(f, "class") == "runway" { 12. } else { 4. };
            fill(&mut o, l, f, i.town);
            line(&mut o, f, w * zoom, i.town.mix(i.edge, 0.4), None, false)
        }
    }
    if let (Some(l), true) = (t.layer("building"), c.z >= 14) {
        l.list.iter().for_each(|f| fill(&mut o, l, f, i.building))
    }
    if let Some(l) = t.layer("transportation") {
        // width, whether it's a main road, order
        let road = |f: &Feature| -> Option<(f32, bool, u8)> {
            Some(match l.text(f, "class") {
                "motorway" => (7.6, true, 6),
                "trunk" => (7., true, 5),
                "primary" => (6.6, true, 4),
                "secondary" => (5.6, false, 3),
                "tertiary" => (4.6, false, 2),
                "minor" | "service" | "busway" if c.z >= 12 => (if l.text(f, "class") == "service" { 1.9 } else { 3.3 }, false, 1),
                _ => return None,
            })
        };
        for f in &l.list {
            match l.text(f, "class") {
                "rail" | "transit" if c.z >= 11 && l.text(f, "brunnel") != "tunnel" => line(&mut o, f, 1.5 * zoom.max(0.7), i.rail, None, false),
                "path" | "track" if c.z >= 15 => line(&mut o, f, 1.3 * zoom, i.edge, Some([4. * zoom, 3. * zoom]), false),
                _ => {}
            }
        }
        let mut l2: Vec<_> = l.list.iter().filter_map(|f| Some((f, road(f)?))).collect();
        l2.sort_by_key(|x| x.1 .2);
        let min = |z: f32| if c.z < 9 { 0.9 } else { z };
        for edge in [true, false] {
            for (f, (w, main, _)) in &l2 {
                let ramp = l.num(f, "ramp") == Some(1.);
                let w = (w * zoom * if ramp { 0.55 } else { 1. }).max(min(1.1));
                let (a, b) = if *main { (i.main, i.main_edge) } else { (i.road, i.edge) };
                let tunnel = l.text(f, "brunnel") == "tunnel";
                if edge {
                    if c.z >= 11 {
                        line(&mut o, f, w + 1.4 * zoom.clamp(0.7, 2.), b, tunnel.then_some([5. * zoom, 4. * zoom]), !tunnel)
                    }
                } else {
                    line(&mut o, f, w, if tunnel { a.mix(i.land, 0.45) } else { a }, None, true)
                }
            }
        }
    }
    if let Some(l) = t.layer("boundary") {
        for f in &l.list {
            let n = l.num(f, "admin_level").unwrap_or(9.);
            if l.num(f, "maritime") == Some(1.) {
                continue;
            }
            if n <= 2. {
                line(&mut o, f, 1.8, i.border, None, true)
            } else if n <= 4. {
                line(&mut o, f, 1., i.border.a(0.6), Some([5., 4.]), false)
            }
        }
    }
    o
}
/// The names on a tile, the most important first.
pub fn names(t: &Tile, c: Cut) -> Vec<Name> {
    let mut o = vec![];
    let lang = |l: &Layer, f: &Feature| ["name:en", "name_en", "name:latin", "name"].iter().map(|k| l.text(f, k)).find(|s| !s.is_empty()).unwrap_or("").to_string();
    let mut add = |text: String, kind, rank, p: (f32, f32)| {
        let at = c.put(p);
        if !text.is_empty() && (0. ..1.).contains(&at.0) && (0. ..1.).contains(&at.1) {
            o.push(Name { text, kind, rank, at })
        }
    };
    if let Some(l) = t.layer("place") {
        for f in &l.list {
            let Some(p) = f.parts.first().and_then(|p| p.first()) else { continue };
            let kind = match l.text(f, "class") {
                "continent" if c.z > 1 => continue,
                "country" | "continent" => Kind::Country,
                "state" | "province" if c.z >= 5 => Kind::State,
                "city" => Kind::City,
                "town" | "village" if c.z >= 8 => Kind::Town,
                "suburb" | "neighbourhood" | "quarter" | "hamlet" if c.z >= 11 => Kind::Suburb,
                _ => continue,
            };
            add(lang(l, f), kind, l.num(f, "rank").unwrap_or(20.) as i64, *p)
        }
    }
    if let Some(l) = t.layer("water_name") {
        for f in &l.list {
            let Some(p) = f.parts.first().and_then(|p| p.get(p.len() / 2)) else { continue };
            add(lang(l, f), Kind::Water, 5, *p)
        }
    }
    if let (Some(l), true) = (t.layer("transportation_name"), c.z >= 13) {
        let mut had = HashMap::new();
        for f in &l.list {
            let Some(p) = f.parts.iter().max_by_key(|p| p.len()).and_then(|p| p.get(p.len() / 2)) else { continue };
            let n = lang(l, f);
            // one name for each street and tile is plenty
            if had.insert(n.clone(), ()).is_none() {
                let r = match l.text(f, "class") { "motorway" | "trunk" => 1, "primary" => 2, "secondary" => 3, "tertiary" => 4, _ => 6 };
                if c.z >= 15 || r < 5 {
                    add(n, Kind::Road, r, *p)
                }
            }
        }
    }
    if let (Some(l), true) = (t.layer("poi"), c.z >= 15) {
        for f in &l.list {
            let Some(p) = f.parts.first().and_then(|p| p.first()) else { continue };
            let r = l.num(f, "rank").unwrap_or(99.) as i64;
            if r <= if c.z >= 17 { 60 } else if c.z >= 16 { 20 } else { 6 } {
                add(lang(l, f), Kind::Poi, r, *p)
            }
        }
    }
    o.sort_by_key(|n| (n.kind, n.rank));
    o
}

// ---------------------------------------------------------------- the globe, flattened

/// Where a point of the earth lies on the square map, 0 to 1 in both directions.
pub fn flat(lon: f64, lat: f64) -> (f64, f64) {
    let s = lat.clamp(-85.05, 85.05).to_radians().sin();
    ((lon + 180.) / 360., 0.5 - ((1. + s) / (1. - s)).ln() / (4. * std::f64::consts::PI))
}
pub fn globe(x: f64, y: f64) -> (f64, f64) {
    (x * 360. - 180., (std::f64::consts::PI * (1. - 2. * y)).sinh().atan().to_degrees())
}

/// A place someone searched for.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub sub: String,
    pub at: (f64, f64),
    /// How closely to look at it
    pub zoom: f64,
}
/// Reads the answer of a search.
pub fn places(json: &str) -> Vec<Place> {
    let v: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    v.iter()
        .filter_map(|p| {
            let n = |k: &str| p[k].as_str().and_then(|s| s.parse::<f64>().ok());
            let at = (n("lon")?, n("lat")?);
            let full = p["display_name"].as_str()?;
            let (name, sub) = full.split_once(", ").unwrap_or((full, ""));
            let b: Vec<f64> = p["boundingbox"].as_array().into_iter().flatten().filter_map(|s| s.as_str()?.parse().ok()).collect();
            let wide = if b.len() == 4 { (b[1] - b[0]).abs().max((b[3] - b[2]).abs() * 0.6) } else { 0.01 };
            Some(Place { name: name.into(), sub: sub.into(), at, zoom: (360. / wide.max(0.002)).log2().clamp(2., 17.) + 0.2 })
        })
        .collect()
}
/// A way from one place to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub line: Vec<(f64, f64)>,
    pub meters: f64,
    pub seconds: f64,
    /// What to do, and for how far
    pub steps: Vec<(String, f64)>,
}
pub fn route(json: &str) -> Option<Route> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let r = v["routes"].get(0)?;
    let line: Vec<(f64, f64)> = r["geometry"]["coordinates"].as_array()?.iter().filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect();
    let mut steps = vec![];
    for s in r["legs"].as_array().into_iter().flatten().flat_map(|l| l["steps"].as_array().into_iter().flatten()) {
        let m = &s["maneuver"];
        let road = s["name"].as_str().unwrap_or("");
        let on = if road.is_empty() { String::new() } else { format!(" onto {road}") };
        let side = m["modifier"].as_str().unwrap_or("");
        let t = match m["type"].as_str().unwrap_or("") {
            "depart" => if road.is_empty() { "Start".to_string() } else { format!("Start on {road}") },
            "arrive" => "You have arrived".into(),
            "roundabout" | "rotary" => format!("At the roundabout, take exit {}{on}", m["exit"].as_u64().unwrap_or(1)),
            "merge" => format!("Merge{on}"),
            "on ramp" | "off ramp" => format!("Take the ramp{on}"),
            "fork" => format!("Keep {}{on}", side.replace("slight ", "")),
            _ if side == "straight" || side.is_empty() => if road.is_empty() { continue } else { format!("Continue on {road}") },
            _ if side == "uturn" => format!("Turn around{on}"),
            _ => format!("Turn {side}{on}"),
        };
        steps.push((t, s["distance"].as_f64().unwrap_or(0.)))
    }
    (line.len() > 1).then(|| Route { line, meters: r["distance"].as_f64().unwrap_or(0.), seconds: r["duration"].as_f64().unwrap_or(0.), steps })
}
/// "3.4 km" or "2.1 mi"
pub fn far(m: f64, miles: bool) -> String {
    if miles {
        let mi = m / 1609.344;
        if mi < 0.1 { format!("{:.0} ft", (m * 3.28084 / 10.).round() * 10.) } else if mi < 10. { format!("{mi:.1} mi") } else { format!("{mi:.0} mi") }
    } else if m < 1000. {
        format!("{:.0} m", (m / 10.).round() * 10.)
    } else if m < 10_000. {
        format!("{:.1} km", m / 1000.)
    } else {
        format!("{:.0} km", m / 1000.)
    }
}
pub fn long(s: f64) -> String {
    let m = (s / 60.).round().max(1.) as u64;
    if m < 60 { format!("{m} min") } else { format!("{} hr {} min", m / 60, m % 60) }
}
/// Words in an address.
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const CITY: &[u8] = include_bytes!("../tests/city.mvt");
    pub fn ink() -> Ink {
        let c = |v| crate::gfx::rgb(v);
        Ink { land: c(0xf4f1ea), water: c(0xa8d4f0), park: c(0xcbe6bd), wood: c(0xc0dfb2), town: c(0xebe7de), sand: c(0xf3e8c8), building: c(0xe2ddd2), road: c(0xffffff), edge: c(0xd8d3c8), main: c(0xffdf8a), main_edge: c(0xe6bc58), rail: c(0xb8b4ac), border: c(0x9a8fa8), text: c(0x3a3a3c), halo: c(0xffffff) }
    }
    #[test]
    fn a_real_tile() {
        let t = Tile::read(CITY).unwrap();
        let c = Cut { z: 14, n: 1, x: 0, y: 0 };
        assert!(t.layer("transportation").unwrap().list.len() == 183 && t.layer("water").unwrap().list.len() == 4);
        let i = ink();
        let p = draw(&t, c, &i, 512);
        let share = |c: Col| p.pixels().iter().filter(|p| (p.red(), p.green(), p.blue()) == (c.0, c.1, c.2)).count() as f32 / (512. * 512.);
        assert!(share(i.water) > 0.005 && share(i.main) > 0.005 && share(i.wood) + share(i.park) > 0.02, "{} {} {}", share(i.water), share(i.main), share(i.wood));
        let n = names(&t, Cut { z: 16, n: 4, x: 1, y: 2 });
        assert!(!n.is_empty() && n.windows(2).all(|w| w[0].kind <= w[1].kind));
        if let Some(d) = std::env::var_os("SS_MAP") {
            draw(&t, c, &i, 1024).save_png(std::path::Path::new(&d).join("z14.png")).unwrap();
            draw(&t, Cut { z: 16, n: 4, x: 1, y: 2 }, &i, 1024).save_png(std::path::Path::new(&d).join("z16.png")).unwrap()
        }
    }
    #[test]
    fn damaged_tiles_do_no_harm() {
        for i in (0..CITY.len()).step_by(997) {
            let _ = Tile::read(&CITY[..i]);
            let mut b = CITY.to_vec();
            b[i] ^= 0x55;
            if let Some(t) = Tile::read(&b) {
                let _ = names(&t, Cut { z: 14, n: 1, x: 0, y: 0 });
            }
        }
    }
    #[test]
    fn there_and_back() {
        for (lo, la) in [(0., 0.), (13.4, 52.5), (-122.4, 37.8), (151.2, -33.9)] {
            let p = flat(lo, la);
            let g = globe(p.0, p.1);
            assert!((g.0 - lo).abs() < 1e-9 && (g.1 - la).abs() < 1e-9);
        }
    }
    #[test]
    fn answers() {
        let p = places(r#"[{"lat":"52.5170365","lon":"13.3888599","display_name":"Berlin, Germany","boundingbox":["52.33","52.67","13.08","13.76"]},{"lat":"x","lon":"1"}]"#);
        assert!(p.len() == 1 && p[0].name == "Berlin" && p[0].sub == "Germany" && (9.0..11.5).contains(&p[0].zoom), "{p:?}");
        let r = route(r#"{"routes":[{"distance":1500,"duration":200,"geometry":{"coordinates":[[1,2],[1.1,2.1]]},"legs":[{"steps":[{"name":"Main St","distance":500,"maneuver":{"type":"depart"}},{"name":"High St","distance":1000,"maneuver":{"type":"turn","modifier":"left"}},{"name":"","distance":0,"maneuver":{"type":"arrive"}}]}]}]}"#).unwrap();
        assert_eq!(r.steps.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["Start on Main St", "Turn left onto High St", "You have arrived"]);
        assert_eq!((far(1500., false), far(1500., true), long(200.), long(7300.)), ("1.5 km".into(), "0.9 mi".into(), "3 min".into(), "2 hr 2 min".into()));
        assert!(route("{}").is_none() && places("{}").is_empty());
    }
}
