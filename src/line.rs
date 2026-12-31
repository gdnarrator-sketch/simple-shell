//! Where the delay in games comes from: the way out of the house, step by step, empty and while it is full.
//! Measuring happens elsewhere. Here is what the numbers mean, in words, and what helps.
use serde::{Deserialize, Serialize};

/// Many answers from one place, in thousandths of a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Way {
    /// The one in the middle
    pub usual: f32,
    /// Nineteen of twenty were quicker than this
    pub slow: f32,
    /// From one answer to the next, on average
    pub jitter: f32,
    /// Out of a hundred
    pub lost: f32,
}
impl Way {
    /// None stands for an answer that never came.
    pub fn of(l: &[Option<f32>]) -> Option<Way> {
        let got: Vec<f32> = l.iter().flatten().copied().collect();
        if got.is_empty() { return None }
        let mut s = got.clone();
        s.sort_by(f32::total_cmp);
        let at = |k: f32| s[((s.len() - 1) as f32 * k).round() as usize];
        let jitter = if got.len() > 1 { got.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / (got.len() - 1) as f32 } else { 0. };
        Some(Way { usual: at(0.5), slow: at(0.95), jitter, lost: (l.len() - got.len()) as f32 * 100. / l.len() as f32 })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// Seconds since 1970
    pub at: i64,
    /// Over the air rather than over a cable
    pub air: bool,
    /// The box at home. Some don't answer
    pub home: Option<Way>,
    /// The first machine outside of the house
    pub out: Option<Way>,
    pub net: Way,
    /// While something downloads, and while something uploads
    pub down: Option<Way>,
    pub up: Option<Way>,
    /// Millions of bits a second
    pub down_speed: f32,
    pub up_speed: f32,
    /// Places where servers stand, the nearest first
    pub places: Vec<(String, f32)>,
}
/// How far a check is, and what the last one said.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    /// What it is doing, or empty when it does nothing
    pub doing: String,
    pub part: f32,
    pub wrong: String,
    pub last: Option<Report>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How { Good, Fair, Bad }
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub how: How,
    pub title: String,
    pub text: String,
}
/// How much slower answers get when the line is full.
pub fn grows(r: &Report) -> f32 {
    let f = |w: &Option<Way>| w.map_or(0., |w| (w.usual - r.net.usual).max(0.));
    f(&r.down).max(f(&r.up))
}
pub fn ms(v: f32) -> String { if v < 9.95 { format!("{v:.1} ms") } else { format!("{v:.0} ms") } }
pub fn speed(v: f32) -> String { if v < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") } }
/// A number to type into a router: a tenth less than the line can do, rounded to something one can remember.
pub fn cap(v: f32) -> String {
    let c = v * 0.9;
    let step = if c >= 200. { 10. } else if c >= 50. { 5. } else if c >= 10. { 1. } else { 0.5 };
    speed(((c / step).floor() * step).max(0.5))
}
/// What stands in the way, the worst first. Never empty.
pub fn words(r: &Report) -> Vec<Word> {
    let mut v = vec![];
    let w = |how, title: String, text: String| Word { how, title, text };
    let g = grows(r);
    if g >= 30. {
        let (what, then) = match (r.down, r.up) {
            (Some(d), Some(u)) if u.usual > d.usual => ("Uploads", u.usual),
            (Some(d), _) => ("Downloads", d.usual),
            (_, Some(u)) => ("Uploads", u.usual),
            _ => ("Downloads", 0.),
        };
        let limits = match (r.down_speed > 0., r.up_speed > 0.) {
            (true, true) => format!("{} Mbit/s for downloads and {} for uploads", cap(r.down_speed), cap(r.up_speed)),
            (true, _) => format!("{} Mbit/s for downloads", cap(r.down_speed)),
            _ => format!("{} Mbit/s for uploads", cap(r.up_speed)),
        };
        v.push(w(if g >= 100. { How::Bad } else { How::Fair }, format!("{what} lift your ping from {} to {}", ms(r.net.usual).trim_end_matches(" ms"), ms(then)),
            format!("Your router lets a long queue build up, and the game waits in it. In the router's settings, look for “SQM”, “Smart Queue” or “QoS”, turn it on, and enter {limits}. Without such a setting: pause downloads and cloud uploads while you play, on every device at home.")));
    }
    if let Some(h) = r.home {
        if h.lost >= 1. || h.usual > 8. || h.slow - h.usual > 15. {
            let bad = h.lost >= 3. || h.slow > 40.;
            let how = if h.lost >= 1. { format!("{:.0}% of packets get lost before your router", h.lost.ceil()) } else { format!("The way to your router takes up to {}", ms(h.slow)) };
            v.push(w(if bad { How::Bad } else { How::Fair }, how, if r.air {
                "That is your Wi-Fi. A cable to the router is the surest cure. Otherwise move closer, use the 5 or 6 GHz network, and leave “Keep Wi-Fi steady” on in Performance.".into()
            } else {
                "A cable should need less than one millisecond and lose nothing. Try another cable or another socket on the router, and update the network card's driver.".into()
            }));
        }
    }
    let far = r.net.lost >= 1. && r.home.is_none_or(|h| h.lost < 1.);
    if far {
        v.push(w(if r.net.lost >= 3. { How::Bad } else { How::Fair }, format!("{:.0}% of packets get lost outside your home", r.net.lost.ceil()), "No setting on this PC can change that. Check again at another time of day. If it stays, show this page to your internet provider.".into()))
    }
    if let (Some(h), Some(o)) = (r.home, r.out) {
        if o.usual - h.usual > 25. && !far {
            v.push(w(How::Fair, format!("Your provider's line takes {}", ms(o.usual - h.usual)), "That is usual for DSL, mobile and satellite connections, and it is there before any game starts. Fiber or cable would take a few.".into()))
        }
    }
    // one of the two couldn't be measured: then nothing is said about it
    let gap = match (r.down, r.up) { (None, Some(_)) => Some("The download couldn't be measured this time"), (Some(_), None) => Some("The upload couldn't be measured this time"), _ => None };
    if v.is_empty() {
        let t = if r.down.is_none() || r.up.is_none() { "Quick and steady" } else { "Quick and steady, even when it's full" };
        v.push(w(How::Good, t.into(), "Nothing on this PC slows it down, so no switch will lower your ping much. What is left is distance: pick the game server that is closest to you.".into()))
    }
    if let Some(t) = gap { v.push(w(How::Good, t.into(), "The server for it may be busy. Check again later to see how your ping holds up while the line is full.".into())) }
    v.sort_by_key(|x| match x.how { How::Bad => 0, How::Fair => 1, How::Good => 2 });
    v
}
/// Whether an address belongs to a home or to a provider's own network rather than to the open internet.
pub fn inside(a: [u8; 4]) -> bool {
    matches!(a, [10, ..] | [127, ..] | [192, 168, ..] | [169, 254, ..]) || a[0] == 172 && (16..32).contains(&a[1])
}
/// Where big server houses stand, by the name their owner gives them.
pub const PLACES: &[(&str, &str)] = &[
    ("Virginia", "us-east-1"), ("Ohio", "us-east-2"), ("California", "us-west-1"), ("Oregon", "us-west-2"), ("Montreal", "ca-central-1"), ("São Paulo", "sa-east-1"),
    ("London", "eu-west-2"), ("Paris", "eu-west-3"), ("Frankfurt", "eu-central-1"), ("Stockholm", "eu-north-1"), ("Milan", "eu-south-1"), ("Bahrain", "me-south-1"), ("Cape Town", "af-south-1"),
    ("Mumbai", "ap-south-1"), ("Singapore", "ap-southeast-1"), ("Seoul", "ap-northeast-2"), ("Tokyo", "ap-northeast-1"), ("Sydney", "ap-southeast-2"),
];

#[cfg(test)]
mod tests {
    use super::*;
    fn way(usual: f32, slow: f32, lost: f32) -> Way { Way { usual, slow, jitter: 1., lost } }
    #[test]
    fn answers_become_numbers() {
        let l: Vec<Option<f32>> = (0..20).map(|i| if i == 7 { None } else { Some(if i == 3 { 90. } else { 10. }) }).collect();
        let w = Way::of(&l).unwrap();
        assert!(w.usual == 10. && w.slow == 10. && (w.lost - 5.).abs() < 0.01 && w.jitter > 8.);
        assert!(Way::of(&[None, None]).is_none() && Way::of(&[]).is_none());
        assert_eq!(Way::of(&[Some(4.)]).unwrap().jitter, 0.);
    }
    #[test]
    fn a_full_line_is_named_first_with_numbers_for_the_router() {
        let r = Report { home: Some(way(1., 2., 0.)), net: way(14., 18., 0.), down: Some(way(210., 300., 0.)), up: Some(way(60., 80., 0.)), down_speed: 238., up_speed: 11.7, ..Default::default() };
        let w = words(&r);
        assert_eq!((w.len(), w[0].how), (1, How::Bad));
        assert_eq!(w[0].title, "Downloads lift your ping from 14 to 210 ms");
        assert!(w[0].text.contains("210 Mbit/s for downloads and 10 for uploads"), "{}", w[0].text);
        let u = words(&Report { up: Some(way(400., 500., 0.)), ..r });
        assert!(u[0].title.eq("Uploads lift your ping from 14 to 400 ms"));
    }
    #[test]
    fn wifi_and_cable_get_their_own_advice() {
        let r = Report { air: true, home: Some(way(3., 45., 0.)), net: way(16., 60., 0.), ..Default::default() };
        assert!(words(&r)[0].text.contains("Wi-Fi") && words(&r)[0].how == How::Bad);
        assert!(!words(&Report { air: false, ..r.clone() })[0].text.contains("Wi-Fi"));
        // what already got lost at home isn't blamed on the provider
        let r = Report { air: true, home: Some(way(3., 5., 4.)), net: way(16., 20., 4.), ..Default::default() };
        assert_eq!(words(&r).len(), 1);
    }
    #[test]
    fn a_good_line_is_told_so() {
        let r = Report { home: Some(way(0.6, 1., 0.)), out: Some(way(6., 8., 0.)), net: way(9., 11., 0.), down: Some(way(18., 24., 0.)), up: Some(way(15., 20., 0.)), down_speed: 900., up_speed: 40., ..Default::default() };
        let w = words(&r);
        assert!(w.len() == 1 && w[0].how == How::Good && w[0].title.contains("even when it's full"));
        // what wasn't measured isn't praised
        let w = words(&Report { down: None, ..r });
        assert!(w[0].title == "Quick and steady" && w[1].title.starts_with("The download couldn't"));
    }
    #[test]
    fn router_numbers_are_a_little_less() {
        assert_eq!([cap(940.), cap(100.), cap(20.), cap(3.), cap(0.2)], ["840", "90", "18", "2.5", "0.5"]);
        assert!(inside([192, 168, 0, 1]) && inside([172, 20, 0, 1]) && !inside([172, 32, 0, 1]) && !inside([1, 1, 1, 1]));
    }
}
