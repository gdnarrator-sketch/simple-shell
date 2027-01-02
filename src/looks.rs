//! The looks. Each one is a settings file in `assets/looks` that names only what differs from the
//! look it is based on, so a new one is a file, an entry in `FILES`, a wallpaper and an icon.
use crate::gfx::*;
use crate::theme::{Sidebar, Theme};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// A look, by its place in `FILES`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Look(pub u8);

/// Which desktop's conventions a theme follows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fam {
    Mac,
    Plasma,
    Gnome,
    Win10,
    Win7,
}
impl Fam {
    /// Styles with a taskbar along the bottom instead of a menu bar and Dock.
    pub fn panel(self) -> bool {
        matches!(self, Fam::Plasma | Fam::Win10 | Fam::Win7)
    }
}
/// (name in saved settings, the file)
const FILES: &[(&str, &str)] = &[
    ("GoldenGate", include_str!("../assets/looks/golden-gate.json")),
    ("Tahoe", include_str!("../assets/looks/tahoe.json")),
    ("Sequoia", include_str!("../assets/looks/sequoia.json")),
    ("Sonoma", include_str!("../assets/looks/sonoma.json")),
    ("Ventura", include_str!("../assets/looks/ventura.json")),
    ("Monterey", include_str!("../assets/looks/monterey.json")),
    ("BigSur", include_str!("../assets/looks/big-sur.json")),
    ("Catalina", include_str!("../assets/looks/catalina.json")),
    ("Mojave", include_str!("../assets/looks/mojave.json")),
    ("HighSierra", include_str!("../assets/looks/high-sierra.json")),
    ("Sierra", include_str!("../assets/looks/sierra.json")),
    ("ElCapitan", include_str!("../assets/looks/el-capitan.json")),
    ("Yosemite", include_str!("../assets/looks/yosemite.json")),
    ("Mavericks", include_str!("../assets/looks/mavericks.json")),
    ("Plasma", include_str!("../assets/looks/plasma.json")),
    ("Gnome", include_str!("../assets/looks/gnome.json")),
    ("Cinnamon", include_str!("../assets/looks/cinnamon.json")),
    ("Mate", include_str!("../assets/looks/mate.json")),
    ("Win11", include_str!("../assets/looks/windows-11.json")),
    ("Win10", include_str!("../assets/looks/windows-10.json")),
    ("Win7", include_str!("../assets/looks/windows-7.json")),
    ("Budgie", include_str!("../assets/looks/budgie.json")),
    ("SimpleOS", include_str!("../assets/looks/simpleos.json")),
    ("Default", include_str!("../assets/looks/default.json")),
];
const BASE: &str = include_str!("../assets/looks/base.json");
/// The looks code asks about by name.
#[allow(non_upper_case_globals)]
impl Look {
    pub const GoldenGate: Look = Look(0);
    pub const Tahoe: Look = Look(1);
    pub const Sequoia: Look = Look(2);
    pub const Sonoma: Look = Look(3);
    pub const Ventura: Look = Look(4);
    pub const Monterey: Look = Look(5);
    pub const BigSur: Look = Look(6);
    pub const Catalina: Look = Look(7);
    pub const Mojave: Look = Look(8);
    pub const HighSierra: Look = Look(9);
    pub const Sierra: Look = Look(10);
    pub const ElCapitan: Look = Look(11);
    pub const Yosemite: Look = Look(12);
    pub const Mavericks: Look = Look(13);
    pub const Plasma: Look = Look(14);
    pub const Gnome: Look = Look(15);
    pub const Cinnamon: Look = Look(16);
    pub const Mate: Look = Look(17);
    pub const Win11: Look = Look(18);
    pub const Win10: Look = Look(19);
    pub const Win7: Look = Look(20);
    pub const Budgie: Look = Look(21);
    /// Ours
    pub const SimpleOS: Look = Look(22);
    /// Windows' own desktop, untouched, with SimpleOS working behind it
    pub const Default: Look = Look(23);
    // only Windows has a Windows desktop to leave alone, so it stays last
    const COUNT: usize = FILES.len() - if cfg!(windows) { 0 } else { 1 };
    pub const ALL: &'static [Look] = &{
        let mut a = [Look(0); Look::COUNT];
        let mut i = 0;
        while i < a.len() {
            a[i] = Look(i as u8);
            i += 1
        }
        a
    };
}
pub struct Info {
    pub name: String,
    pub version: String,
    pub blurb: String,
    /// What sets it apart, in a few words
    pub traits: String,
    /// The built-in picture that belongs to it
    pub scene: String,
    pub fam: Fam,
    all: Map<String, Value>,
}
/// Lays a look's settings over the ones it is based on.
fn over(mut base: Map<String, Value>, top: Map<String, Value>) -> Map<String, Value> {
    for (k, v) in top {
        match (base.get_mut(&k), v) {
            (Some(Value::Object(b)), Value::Object(t)) => b.extend(t),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
    base
}
fn read(file: &str) -> Map<String, Value> {
    let Ok(Value::Object(m)) = serde_json::from_str::<Value>(file) else { panic!("a look's settings can't be read") };
    match m.get("based_on").and_then(|b| b.as_str()).map(str::to_string) {
        Some(b) if b == "base" => over(read(BASE), m),
        Some(b) => {
            let f = FILES.iter().find(|f| read_name(f.1) == b).expect("a look is based on one that doesn't exist");
            over(read(f.1), m)
        }
        None => m,
    }
}
/// How other files refer to this one: its name in small letters with dashes.
fn read_name(file: &str) -> String {
    serde_json::from_str::<Value>(file).ok().and_then(|v| Some(v.get("name")?.as_str()?.to_lowercase().replace(' ', "-"))).unwrap_or_default()
}
fn infos() -> &'static [Info] {
    static I: OnceLock<Vec<Info>> = OnceLock::new();
    I.get_or_init(|| {
        FILES
            .iter()
            .map(|(_, f)| {
                let all = read(f);
                let s = |k: &str| all.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let fam = match s("family").as_str() {
                    "plasma" => Fam::Plasma,
                    "gnome" => Fam::Gnome,
                    "win10" => Fam::Win10,
                    "win7" => Fam::Win7,
                    _ => Fam::Mac,
                };
                Info { name: s("name"), version: s("version"), blurb: s("blurb"), traits: s("traits"), scene: s("scene"), fam, all }
            })
            .collect()
    })
}
impl Info {
    pub fn value(&self, k: &str) -> Option<&Value> {
        self.all.get(k)
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.all.keys()
    }
}
impl Look {
    pub fn info(self) -> &'static Info {
        &infos()[self.0 as usize]
    }
    pub fn id(self) -> &'static str {
        FILES[self.0 as usize].0
    }
    /// Part of SimpleOS. All the others come from the Theme Store.
    pub fn built_in(self) -> bool {
        matches!(self, Look::GoldenGate | Look::SimpleOS)
    }
    pub fn from_id(s: &str) -> Option<Look> {
        Look::ALL.iter().copied().find(|l| l.id().eq_ignore_ascii_case(s))
    }
    pub fn fam(self) -> Fam {
        self.info().fam
    }
    pub fn name(self) -> &'static str {
        &self.info().name
    }
    pub fn version(self) -> &'static str {
        &self.info().version
    }
    pub fn blurb(self) -> &'static str {
        &self.info().blurb
    }
    pub fn traits(self) -> &'static str {
        &self.info().traits
    }
    pub fn scene(self) -> &'static str {
        &self.info().scene
    }
}
impl std::fmt::Debug for Look {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.id())
    }
}
impl Serialize for Look {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}
impl<'de> Deserialize<'de> for Look {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Look, D::Error> {
        let s = String::deserialize(d)?;
        Look::from_id(&s).ok_or_else(|| serde::de::Error::custom("no such look"))
    }
}

/// A setting is one value, or a pair for light and dark.
fn side(v: &Value, dark: bool) -> &Value {
    match v {
        Value::Array(a) if a.len() == 2 => &a[dark as usize],
        v => v,
    }
}
fn num(v: &Value, dark: bool) -> Option<f32> {
    side(v, dark).as_f64().map(|v| v as f32)
}
/// Glass, with `t` saying how tinted the person wants it: 0 clear, 1 full.
fn glass(v: &Value, dark: bool, t: f32) -> Option<Glass> {
    let n = |k: &str, d: f32| v.get(k).and_then(|v| num(v, dark)).unwrap_or(d);
    let c = side(v.get("color")?, dark).as_str().and_then(crate::tweak::hex)?;
    let end = v.get("full_color").and_then(|f| crate::tweak::hex(side(f, dark).as_str()?));
    let (a, lens, rim, sat, frost, side) = (n("alpha", 1.), n("lens", 0.), n("rim", 0.), n("sat", 1.2), n("frost", 1.), n("side", 0.));
    // The measured glass: in the middle of the slider it is as on a Mac. Below it is clearer, above it takes its color.
    if let (true, Some(full)) = (side > 2.5, v.get("full").and_then(|v| num(v, dark))) {
        let (low, high) = ((t * 2.).min(1.), ((t - 0.5) * 2.).max(0.).powi(2));
        return Some(Glass { tint: end.map_or(c, |f| c.mix(f, high)).a(a + (full - a) * high), lens, rim, sat: 1., frost: frost * (0.7 + 0.3 * low), side });
    }
    Some(match v.get("full").and_then(|v| num(v, dark)) {
        // squared, so the lower half of the slider is properly see-through
        // and it may turn into another color on the way
        Some(full) => Glass { tint: end.map_or(c, |f| c.mix(f, t * t)).a(a + (full - a) * t * t), lens, rim, sat: sat - 0.1 * t, frost: (frost + (1. - frost) * t * t).min(1.), side },
        None => Glass { tint: c.a(a), lens, rim, sat, frost, side },
    })
}
macro_rules! settings {
    (numbers: $($n:ident)*; colors: $($c:ident)*; glass: $($g:ident)*; on_off: $($b:ident)*) => {
        /// Fills in one setting. False if there is no such one.
        fn put(th: &mut Theme, k: &str, v: &Value, dark: bool, t: f32) -> bool {
            match k {
                $(stringify!($n) => if let Some(v) = num(v, dark) { th.$n = v; return true },)*
                $(stringify!($c) => match side(v, dark) {
                    // a number is that much of the text color
                    Value::Number(n) => { th.$c = th.text.a(n.as_f64().unwrap_or(1.) as f32); return true }
                    Value::String(s) => if let Some(c) = crate::tweak::hex(s) { th.$c = c; return true },
                    _ => {}
                },)*
                $(stringify!($g) => if let Some(g) = glass(v, dark, t) { th.$g = g; return true },)*
                $(stringify!($b) => if let Some(b) = v.as_bool() { th.$b = b; return true },)*
                "sidebar" => {
                    th.sidebar = match v.as_str() { Some("floating") => Sidebar::Floating, Some("edge") => Sidebar::Edge, _ => Sidebar::Classic };
                    return true
                }
                "about" | "name" | "version" | "blurb" | "traits" | "family" | "scene" | "based_on" => return true,
                _ => {}
            }
            false
        }
        impl Theme {
            /// Every setting as text, to compare two themes.
            pub fn list(&self) -> Vec<String> {
                let mut v = vec![];
                $(v.push(format!("{} {:.3}", stringify!($n), self.$n));)*
                $(v.push(format!("{} {:?}", stringify!($c), self.$c));)*
                $(let g = self.$g; v.push(format!("{} {:?} {:.3} {:.3} {:.3} {:.3} {:.3}", stringify!($g), g.tint, g.lens, g.rim, g.sat, g.frost, g.side));)*
                $(v.push(format!("{} {}", stringify!($b), self.$b));)*
                v
            }
        }
    };
}
settings! {
    numbers: win_r menu_r item_r panel_r module_r ctl_r light_d light_gap light_x light_y bar_h bar_hl_r bar_hl_in panel_h
        menu_pad menu_row menu_text menu_icon side_w side_row side_gap side_sel_r side_in side_icon side_search_r pane_r toolbar_h
        dock_r dock_top dock_bot dock_side dock_gap dock_edge dock_sep blur shadow_blur era win_tint;
    colors: accent text text2 text3 win win_alt toolbar pane pane_line sep ctl ctl_hi group hover sel_dim shadow light_1 light_2 light_3;
    glass: glass_side glass_dock glass_bar glass_menu glass_module glass_control;
    on_off: liquid prefs_grid side_icons_accent glass_slider menu_icons icon_glass
}
/// Fills a theme from a look's settings. `clear` is the Liquid Glass slider, for the looks that have one.
pub fn fill(th: &mut Theme, look: Look, dark: bool, clear: f32, theirs: Option<&Map<String, Value>>) {
    let mixed = theirs.map(|t| over(look.info().all.clone(), t.clone()));
    let all = mixed.as_ref().unwrap_or(&look.info().all);
    let t = if all.get("glass_slider").and_then(|v| v.as_bool()) == Some(true) { clear } else { 0.30 };
    if let Some(v) = all.get("text") {
        put(th, "text", v, dark, t);
    }
    let mut control = false;
    for (k, v) in all {
        control |= k == "glass_control" && theirs.is_none_or(|t| t.contains_key(k) || !t.contains_key("glass_module"));
        // changed in one respect only, it is otherwise like the other pieces
        let part = (k == "glass_control" && v.get("color").is_none()).then(|| Some(Value::Object(over(all.get("glass_module")?.as_object()?.clone(), v.as_object()?.clone())))).flatten();
        let known = put(th, k, part.as_ref().unwrap_or(v), dark, t);
        debug_assert!(known, "{look:?} has a setting nobody knows: {k}")
    }
    if !control {
        th.glass_control = th.glass_module
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_look_is_whole() {
        for l in FILES.iter().enumerate().map(|(i, _)| Look(i as u8)) {
            for dark in [false, true] {
                let mut th = Theme::blank(l, dark);
                for (k, v) in &l.info().all {
                    assert!(put(&mut th, k, v, dark, 0.3), "{l:?}: {k}")
                }
                assert!(th.win.3 > 0 && th.text.3 > 0 && !l.name().is_empty() && !l.blurb().is_empty(), "{l:?}");
            }
        }
        let names = [(Look::GoldenGate, "GoldenGate"), (Look::Ventura, "Ventura"), (Look::Mate, "Mate"), (Look::Win7, "Win7"), (Look::Default, "Default")];
        assert!(names.iter().all(|(l, n)| l.id() == *n));
    }
    #[test]
    fn saved_names_still_load() {
        assert_eq!(serde_json::to_string(&Look::Win11).unwrap(), "\"Win11\"");
        assert!(serde_json::from_str::<Look>("\"Cinnamon\"").unwrap() == Look::Cinnamon);
        assert!(serde_json::from_str::<Look>("\"Lisa\"").is_err());
    }
    #[test]
    fn liquid_glass_only_from_tahoe_on() {
        let liquid: Vec<_> = Look::ALL.iter().filter(|l| Theme::new(&crate::config::Config { look: **l, ..Default::default() }).liquid).map(|l| l.name()).collect();
        assert_eq!(liquid, ["Golden Gate", "Tahoe", "SimpleOS"]);
    }
}
