//! Themes people make: a look to start from, and what they changed. Settings only, never code.
use crate::config::{dir, Config, Look};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
    pub name: String,
    pub author: String,
    pub about: String,
    /// The look it starts from
    pub based_on: String,
    /// A built-in picture, such as "scene:silk"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<String>,
    /// What differs from that look
    pub look: Map<String, Value>,
    /// Choices from Settings that belong to it, such as where the Dock sits
    pub choices: Map<String, Value>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Smallest, largest, and how it's written: "pt", "%" or ""
    Num(f32, f32, &'static str),
    Color,
    Glass,
    Flag,
    Side,
}
/// One thing the Theme Maker can change.
pub struct Knob {
    pub key: &'static str,
    pub page: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}
const fn n(page: &'static str, key: &'static str, name: &'static str, a: f32, b: f32, unit: &'static str) -> Knob {
    Knob { key, page, name, hint: "", kind: Kind::Num(a, b, unit) }
}
const fn c(page: &'static str, key: &'static str, name: &'static str, hint: &'static str) -> Knob {
    Knob { key, page, name, hint, kind: Kind::Color }
}
const fn g(key: &'static str, name: &'static str, hint: &'static str) -> Knob {
    Knob { key, page: "Glass", name, hint, kind: Kind::Glass }
}
const fn b(page: &'static str, key: &'static str, name: &'static str, hint: &'static str) -> Knob {
    Knob { key, page, name, hint, kind: Kind::Flag }
}
pub const KNOBS: &[Knob] = &[
    c("Colors", "accent", "Accent", "Selected things, switches and buttons"),
    c("Colors", "text", "Text", ""),
    c("Colors", "text2", "Quiet text", "Notes and labels"),
    c("Colors", "text3", "Faint text", "Hints and shortcuts"),
    c("Colors", "win", "Window", "Behind files and text"),
    c("Colors", "win_alt", "Window, second shade", "Every other row"),
    c("Colors", "toolbar", "Toolbars", ""),
    c("Colors", "pane", "Settings page", ""),
    c("Colors", "group", "Boxes on a page", ""),
    c("Colors", "pane_line", "Lines around boxes", ""),
    c("Colors", "sep", "Dividing lines", ""),
    c("Colors", "ctl", "Fields and quiet buttons", ""),
    c("Colors", "ctl_hi", "Raised buttons", ""),
    c("Colors", "hover", "Under the pointer", ""),
    c("Colors", "sel_dim", "Selected, not in focus", ""),
    c("Colors", "shadow", "Shadows", ""),
    g("glass_dock", "Dock or taskbar", ""),
    g("glass_menu", "Menus and pop-ups", ""),
    g("glass_side", "Side panels", ""),
    g("glass_bar", "Top bar", ""),
    g("glass_control", "Control Center", "The pieces of Control Center, where they differ from other widgets"),
    g("glass_module", "Controls and widgets", "The pieces inside Control Center and Notification Center"),
    n("Glass", "blur", "Blur behind glass", 1., 90., "pt"),
    b("Glass", "liquid", "Liquid Glass", "Glass that bends what's behind its edges"),
    n("Windows", "era", "Window style: 0 new, 1 flat, 2 glossy", 0., 2., ""),
    n("Windows", "win_tint", "Color from the wallpaper", 0., 0.3, "%"),
    b("Settings", "prefs_grid", "Settings as a grid of icons", "The way it was until Monterey"),
    n("Windows", "win_r", "Window corners", 0., 40., "pt"),
    n("Windows", "shadow_blur", "Shadow softness", 0., 90., "pt"),
    n("Windows", "toolbar_h", "Toolbar height", 38., 76., "pt"),
    Knob { key: "sidebar", page: "Windows", name: "Side panel", hint: "", kind: Kind::Side },
    n("Windows", "ctl_r", "Button corners", 0., 24., "pt"),
    n("Windows", "light_d", "Window buttons", 8., 22., "pt"),
    n("Windows", "light_gap", "Room between them", 2., 20., "pt"),
    n("Windows", "light_x", "From the left", 6., 40., "pt"),
    n("Windows", "light_y", "From the top", 8., 40., "pt"),
    c("Windows", "light_1", "Close button", ""),
    c("Windows", "light_2", "Minimize button", ""),
    c("Windows", "light_3", "Zoom button", ""),
    n("Settings", "side_w", "Side list width", 150., 320., "pt"),
    n("Settings", "side_row", "Row height", 22., 44., "pt"),
    n("Settings", "side_gap", "Room between groups", 0., 30., "pt"),
    n("Settings", "side_icon", "Icon size", 14., 30., "pt"),
    n("Settings", "side_in", "Room at the sides", 2., 20., "pt"),
    n("Settings", "side_sel_r", "Selected row corners", 0., 22., "pt"),
    n("Settings", "side_search_r", "Search field corners", 0., 14., "pt"),
    n("Settings", "pane_r", "Box corners", 0., 24., "pt"),
    b("Settings", "side_icons_accent", "Folder icons in the accent color", ""),
    n("Dock", "dock_r", "Corners", 0., 0.5, "%"),
    n("Dock", "dock_top", "Room above icons", 4., 34., "pt"),
    n("Dock", "dock_bot", "Room below icons", 4., 34., "pt"),
    n("Dock", "dock_side", "Room at the ends", 4., 40., "pt"),
    n("Dock", "dock_gap", "Room between icons", 0., 0.5, "%"),
    n("Dock", "dock_edge", "Distance from the screen's edge", 0., 40., "pt"),
    n("Dock", "dock_sep", "Room around the dividing line", 0.1, 1.2, "%"),
    n("Taskbar", "panel_h", "Height", 26., 96., "pt"),
    n("Top bar", "bar_h", "Height", 20., 56., "pt"),
    n("Top bar", "bar_hl_r", "Highlight corners", 0., 28., "pt"),
    n("Top bar", "bar_hl_in", "Highlight distance from the edges", 0., 10., "pt"),
    n("Menus", "menu_r", "Menu corners", 0., 24., "pt"),
    n("Menus", "item_r", "Highlight corners", 0., 18., "pt"),
    n("Menus", "menu_row", "Row height", 18., 38., "pt"),
    n("Menus", "menu_pad", "Room at the edges", 0., 14., "pt"),
    n("Menus", "menu_text", "Where words start", 4., 30., "pt"),
    n("Menus", "menu_icon", "Where words start after an icon", 22., 60., "pt"),
    b("Menus", "menu_icons", "Icons in menus", ""),
    n("Menus", "panel_r", "Pop-up panel corners", 0., 44., "pt"),
    n("Menus", "module_r", "Control Center corners", 0., 44., "pt"),
    b("Icons", "icon_glass", "Glass app icons", "Layered and lit at the edges; off gives painted ones"),
];
/// Choices a theme may bring along. Nothing here says anything about the person or changes the system.
pub const CHOICES: &[&str] = &[
    "dock_size", "dock_mag", "dock_mag_size", "dock_pos", "dock_autohide", "dock_indicators", "dock_recents", "dock_bounce", "minimize_effect_genie", "icon_style", "icon_shade", "icon_tint", "multi", "mark", "mark_own", "folder_color", "folder_own", "side_size", "blades", "blades_own", "wall_tint", "glass", "menubar_background", "bar_hide", "battery_percent", "clock_seconds",
    "clock_date", "plasma_floating", "plasma_opacity", "plasma_labels", "plasma_height", "gnome_dash", "gnome_buttons", "gnome_hot_corner", "gnome_center_clock", "w10_search", "w10_transparent", "w10_accent_bar", "w10_labels", "w10_ribbon", "w7_glass", "w7_strength",
    "w7_labels", "w7_small", "cin_labels", "cin_height", "mate_bottom", "panel_pos", "panel_at", "panel_hide", "finder_bar", "island", "island_notch", "wobbly", "wobble", "hide_desktop_icons", "mode", "icons",
];
fn number_ok(k: &Knob, v: f64) -> Value {
    let Kind::Num(a, b, _) = k.kind else { return v.into() };
    // zero means "none", which some looks use for a bar they don't have
    let v = if v == 0. { 0. } else { v.clamp(a as f64, (b as f64).max(if k.key.ends_with("_r") { 99. } else { 0. })) };
    ((v * 1000.).round() / 1000.).into()
}
/// Keeps what is known and within bounds, whoever wrote the file.
fn clean(m: &Map<String, Value>) -> Map<String, Value> {
    let color = |v: &Value| v.as_str().and_then(crate::tweak::hex).is_some() || v.as_f64().is_some_and(|f| (0. ..=1.).contains(&f));
    let each = |v: &Value, f: &dyn Fn(&Value) -> Option<Value>| match v {
        Value::Array(a) if a.len() == 2 => Some(Value::Array(vec![f(&a[0])?, f(&a[1])?])),
        v => f(v),
    };
    let mut out = Map::new();
    for k in KNOBS {
        let Some(v) = m.get(k.key) else { continue };
        let good = match k.kind {
            Kind::Num(..) => each(v, &|v| v.as_f64().map(|f| number_ok(k, f))),
            Kind::Color => each(v, &|v| color(v).then(|| v.clone())),
            Kind::Flag => v.as_bool().map(Value::Bool),
            Kind::Side => v.as_str().filter(|s| ["classic", "floating", "edge"].contains(s)).map(|s| s.into()),
            Kind::Glass => v.as_object().map(|o| {
                let mut g = Map::new();
                for (n, v) in o {
                    let v = match n.as_str() {
                        "color" | "full_color" => each(v, &|v| v.as_str().and_then(crate::tweak::hex).map(|_| v.clone())),
                        "side" => each(v, &|v| v.as_f64().map(|f| f.clamp(0., 6.).into())),
                        "alpha" | "full" | "frost" => each(v, &|v| v.as_f64().map(|f| f.clamp(0., 1.).into())),
                        "lens" | "rim" => each(v, &|v| v.as_f64().map(|f| f.clamp(0., 2.).into())),
                        "sat" => each(v, &|v| v.as_f64().map(|f| f.clamp(0., 2.5).into())),
                        _ => None,
                    };
                    if let Some(v) = v {
                        g.insert(n.clone(), v);
                    }
                }
                Value::Object(g)
            }),
        };
        if let Some(v) = good {
            out.insert(k.key.into(), v);
        }
    }
    out
}
fn short(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string()
}
impl Custom {
    pub fn new(base: Look, name: &str) -> Custom {
        Custom { name: name.into(), based_on: base.id().into(), ..Default::default() }
    }
    pub fn base(&self) -> Look {
        Look::from_id(&self.based_on).unwrap_or(Look::GoldenGate)
    }
    pub fn parse(s: &str) -> Result<Custom, String> {
        if s.len() > 256 << 10 {
            return Err("That file is too big for a theme.".into());
        }
        let c: Custom = serde_json::from_str(s).map_err(|_| "That isn't a SimpleOS theme.".to_string())?;
        if Look::from_id(&c.based_on).is_none() {
            return Err("It starts from a look this version doesn't have.".into());
        }
        let name = short(&c.name, 40);
        let wallpaper = c.wallpaper.filter(|w| w.len() < 80 && (crate::wallpaper::built_in(w, false).is_some() || crate::pictures::pair(w).is_some()));
        // read them the way settings are read, so a wrong kind of value is left out
        let mut choices = Map::new();
        for (k, mut v) in c.choices {
            if let (true, Some(o)) = (k == "icons", v.as_object_mut()) {
                // only pictures that are ours by name
                let old = std::mem::take(o);
                o.extend(old.into_iter().filter(|(k, v)| k.len() < 300 && v.as_str().is_some_and(crate::pictures::ours)).take(300))
            }
            let one = Value::Object([(k.clone(), v.clone())].into_iter().collect());
            if CHOICES.contains(&k.as_str()) && serde_json::from_value::<Config>(one).is_ok() {
                choices.insert(k, v);
            }
        }
        Ok(Custom { name: if name.is_empty() { "Untitled".into() } else { name }, author: short(&c.author, 40), about: short(&c.about, 200), based_on: c.based_on, wallpaper, look: clean(&c.look), choices })
    }
    pub fn text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    /// The pictures it brings along.
    pub fn pictures(&self) -> Vec<String> {
        let mut v: Vec<String> = self.choices.get("icons").and_then(|i| i.as_object()).into_iter().flatten().filter_map(|(_, v)| v.as_str().map(String::from)).collect();
        if let Some((a, b)) = self.wallpaper.as_deref().and_then(crate::pictures::pair) {
            v.push(a.into());
            v.extend(b.map(String::from))
        }
        v.sort();
        v.dedup();
        v
    }
    /// The file to share: plain settings, or an archive when pictures belong to it.
    pub fn pack(&self) -> Vec<u8> {
        use std::io::Write;
        let v = self.pictures();
        if v.is_empty() {
            return self.text().into_bytes();
        }
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let _ = z.start_file("theme.json", o).and_then(|_| Ok(z.write_all(self.text().as_bytes())?));
        for n in v {
            if let Some(d) = crate::pictures::path(&n).and_then(|p| std::fs::read(p).ok()) {
                let _ = z.start_file(format!("pictures/{n}"), o.compression_method(zip::CompressionMethod::Stored)).and_then(|_| Ok(z.write_all(&d)?));
            }
        }
        z.finish().map_or(vec![], |c| c.into_inner())
    }
    /// Reads a shared file. Its pictures are opened and written again by us, under names of ours.
    pub fn open(d: &[u8]) -> Result<Custom, String> {
        use std::io::Read;
        const NO: &str = "That isn't a SimpleOS theme.";
        if !d.starts_with(b"PK") {
            return Custom::parse(std::str::from_utf8(d).map_err(|_| NO)?);
        }
        if let Some(w) = crate::bomb::found(d) {
            return Err(w + ".");
        }
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(d)).map_err(|_| NO)?;
        let mut get = |n: &str, most: u64| -> Option<Vec<u8>> {
            let mut b = vec![];
            z.by_name(n).ok()?.take(most + 1).read_to_end(&mut b).ok()?;
            (b.len() as u64 <= most).then_some(b)
        };
        let mut t = Custom::parse(std::str::from_utf8(&get("theme.json", 256 << 10).ok_or(NO)?).map_err(|_| NO)?)?;
        let wall = t.wallpaper.as_deref().and_then(crate::pictures::pair).map(|(a, b)| (a.to_string(), b.map(String::from)));
        if let Some((a, b)) = wall {
            let mut one = |n: &str| get(&format!("pictures/{n}"), 48 << 20).and_then(|d| crate::pictures::wall_of(&d).ok());
            t.wallpaper = one(&a).map(|a| match b.and_then(|b| one(&b)).as_deref().and_then(crate::pictures::pair) {
                Some((b, _)) => format!("{a},{b}"),
                None => a,
            })
        }
        if let Some(Value::Object(old)) = t.choices.remove("icons") {
            let mut seen = std::collections::HashMap::<String, Option<String>>::new();
            let new: Map<_, _> = old.into_iter().filter_map(|(k, v)| {
                let n = v.as_str()?.to_string();
                let p = seen.entry(n.clone()).or_insert_with(|| get(&format!("pictures/{n}"), 8 << 20).and_then(|d| crate::pictures::icon_of(&d).ok()));
                Some((k, p.clone()?.into()))
            }).collect();
            if !new.is_empty() {
                t.choices.insert("icons".into(), Value::Object(new));
            }
        }
        Ok(t)
    }
    pub fn slug(&self) -> String {
        let s: String = self.name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
        if s.is_empty() { "theme".into() } else { s.chars().take(48).collect() }
    }
    /// A setting as it is now: theirs, or the look's.
    pub fn get(&self, key: &str) -> Value {
        let base = self.base().info().value(key);
        match (self.look.get(key), base) {
            (Some(Value::Object(o)), Some(Value::Object(b))) => {
                let mut b = b.clone();
                b.extend(o.clone());
                Value::Object(b)
            }
            (Some(v), _) => v.clone(),
            (None, Some(v)) => v.clone(),
            _ => Value::Null,
        }
    }
    /// Changes one setting, for light, dark or both.
    pub fn set(&mut self, key: &str, v: Value, side: Option<bool>) {
        let v = match side {
            None => v,
            Some(d) => {
                let now = self.get(key);
                pair(&now, v, d)
            }
        };
        self.look.insert(key.into(), v);
    }
    /// Changes one part of a glass.
    pub fn set_glass(&mut self, key: &str, part: &str, v: Value, side: Option<bool>) {
        let now = self.get(key);
        let v = match side {
            None => v,
            Some(d) => pair(now.get(part).unwrap_or(&Value::Null), v, d),
        };
        let o = self.look.entry(key.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(o) = o {
            o.insert(part.into(), v);
        }
    }
    /// Brings the choices into the settings, and remembers what they were.
    pub fn enter(self: &Arc<Self>, c: &mut Config, slug: &str) {
        leave(c);
        let Ok(Value::Object(mut all)) = serde_json::to_value(&*c) else { return };
        let mut before = Map::new();
        for (k, v) in &self.choices {
            if CHOICES.contains(&k.as_str()) {
                let mut v = v.clone();
                if let (Value::Object(mine), Some(Value::Object(old))) = (&mut v, all.get(k)) {
                    // the theme's icons on top of theirs
                    for (k, i) in old {
                        mine.entry(k.clone()).or_insert_with(|| i.clone());
                    }
                }
                if let Some(old) = all.insert(k.clone(), v) {
                    before.insert(k.clone(), old);
                }
            }
        }
        if let Ok(n) = serde_json::from_value::<Config>(Value::Object(all)) {
            *c = Config { mod_tweak: std::mem::take(&mut c.mod_tweak), mod_wallpaper: c.mod_wallpaper.take(), ..n };
            c.before = before
        }
        c.look = self.base();
        c.custom = slug.into();
        c.over = Some(self.clone());
        if let Some(w) = &self.wallpaper {
            c.before.insert("wallpaper".into(), c.wallpaper.take().into());
            c.wallpaper = Some(w.clone())
        }
    }
}
/// Back to a plain look, with the settings as they were before the theme.
pub fn leave(c: &mut Config) {
    if c.custom.is_empty() && c.over.is_none() {
        return;
    }
    let before = std::mem::take(&mut c.before);
    let kept = before.contains_key("wallpaper");
    if let (Ok(Value::Object(mut all)), false) = (serde_json::to_value(&*c), before.is_empty()) {
        all.extend(before);
        if let Ok(n) = serde_json::from_value::<Config>(Value::Object(all)) {
            *c = Config { mod_tweak: std::mem::take(&mut c.mod_tweak), mod_wallpaper: c.mod_wallpaper.take(), ..n }
        }
    }
    if !kept && c.over.as_ref().is_some_and(|o| o.wallpaper.is_some() && o.wallpaper == c.wallpaper) {
        c.wallpaper = None
    }
    c.custom.clear();
    c.over = None
}
fn pair(now: &Value, v: Value, dark: bool) -> Value {
    let (mut l, mut d) = match now {
        Value::Array(a) if a.len() == 2 => (a[0].clone(), a[1].clone()),
        x => (x.clone(), x.clone()),
    };
    if dark { d = v } else { l = v }
    if l == d { l } else { Value::Array(vec![l, d]) }
}
pub fn folder() -> PathBuf {
    let d = dir().join("themes");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Themes that come along, to show what can be done and to take apart.
static EXAMPLES: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/themes");
pub fn examples() -> Vec<(String, Custom)> {
    let mut v: Vec<_> = EXAMPLES.files().filter_map(|f| Some((format!("example:{}", f.path().file_stem()?.to_str()?), Custom::parse(f.contents_utf8()?).ok()?))).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
pub fn load(slug: &str) -> Option<Custom> {
    if let Some(n) = slug.strip_prefix("example:") {
        return Custom::parse(EXAMPLES.get_file(format!("{n}.sstheme"))?.contents_utf8()?).ok();
    }
    if slug.is_empty() || slug.contains(['/', '\\', '.', ':']) {
        return None;
    }
    Custom::parse(&std::fs::read_to_string(folder().join(format!("{slug}.sstheme"))).ok()?).ok()
}
/// Every saved theme by its file name, in order.
pub fn all() -> Vec<(String, Custom)> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_json::<Vec<(String, String)>>("themes", "").unwrap_or_default().into_iter().filter_map(|(s, t)| Some((s, Custom::parse(&t).ok()?))).collect();
    #[cfg(not(target_arch = "wasm32"))]
    saved()
}
#[cfg(not(target_arch = "wasm32"))]
fn saved() -> Vec<(String, Custom)> {
    let mut v: Vec<_> = std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().strip_suffix(".sstheme")?.to_string();
        Some((n.clone(), load(&n)?))
    }).collect();
    v.sort_by_key(|t| t.1.name.to_lowercase());
    v
}
/// Saves under `slug`, or under a free name when there is none yet. Returns the name used.
pub fn save(slug: &str, c: &Custom) -> std::io::Result<String> {
    let n = if slug.is_empty() {
        let s = c.slug();
        (1..).map(|i| if i == 1 { s.clone() } else { format!("{s}-{i}") }).find(|n| !folder().join(format!("{n}.sstheme")).exists()).unwrap()
    } else {
        slug.to_string()
    };
    std::fs::write(folder().join(format!("{n}.sstheme")), c.text())?;
    Ok(n)
}
/// The colors that stand out in a picture, strongest first.
pub fn palette(p: &crate::gfx::Pixmap) -> Vec<crate::gfx::Col> {
    use crate::gfx::Col;
    let mut bins = [[0f32; 4]; 24];
    for q in p.pixels().iter().step_by((p.pixels().len() / 9000).max(1)) {
        let h = crate::tweak::to_hsv(Col(q.red(), q.green(), q.blue(), 255));
        let w = h[1] * h[1] * h[2];
        let b = &mut bins[((h[0] * 24.) as usize).min(23)];
        for (i, v) in [q.red(), q.green(), q.blue()].into_iter().enumerate() {
            b[i] += v as f32 * w
        }
        b[3] += w
    }
    let mut v: Vec<_> = bins.iter().filter(|b| b[3] > 0.).collect();
    v.sort_by(|a, b| b[3].total_cmp(&a[3]));
    let mut out: Vec<Col> = vec![];
    for b in v {
        let h = crate::tweak::to_hsv(Col((b[0] / b[3]) as u8, (b[1] / b[3]) as u8, (b[2] / b[3]) as u8, 255));
        if out.iter().all(|c| { let d = (crate::tweak::to_hsv(*c)[0] - h[0]).abs(); d.min(1. - d) > 0.07 }) {
            // bright and strong enough to work as an accent
            out.push(crate::tweak::from_hsv([h[0], h[1].clamp(0.62, 0.92), h[2].clamp(0.72, 0.95)]))
        }
    }
    out.truncate(6);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    #[test]
    fn pictures_travel_with_a_theme() {
        let icon = crate::pictures::icon_of(br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#0af"/></svg>"##).unwrap();
        let wall = crate::pictures::wall_of(crate::wallpaper::LAND[1].1).unwrap();
        let mut t = Custom::new(Look::Tahoe, "Mine");
        t.wallpaper = Some(wall.clone());
        t.choices.insert("icons".into(), serde_json::json!({ "finder": icon, "logo": icon, "bad": "../../x.png" }));
        let b = t.pack();
        assert!(b.starts_with(b"PK"));
        let o = Custom::open(&b).unwrap();
        // the wallpaper's names may differ, since it is written again; the pictures are there
        assert!(crate::pictures::wall(o.wallpaper.as_deref().unwrap(), true).unwrap().is_file());
        assert_eq!(o.choices["icons"].as_object().unwrap().len(), 2);
        // worn over the person's own icons, and off again
        let mut c = Config { wallpaper: Some("scene:silk".into()), icons: [("mail".to_string(), icon.clone()), ("finder".to_string(), "0000000000000000.png".to_string())].into_iter().collect(), ..Default::default() };
        let was = c.icons.clone();
        Arc::new(o).enter(&mut c, "mine");
        assert_eq!((c.icons.len(), &c.icons["finder"]), (3, &icon));
        leave(&mut c);
        assert_eq!((c.icons, c.wallpaper.as_deref()), (was, Some("scene:silk")));
        assert!(Custom::open(b"PK\x03\x04").is_err() && Custom::open(&[0xff, 0xfe]).is_err());
    }
    #[test]
    fn examples_are_whole() {
        let v = examples();
        assert_eq!(v.len(), EXAMPLES.files().count(), "one can't be read");
        for (n, t) in v {
            // nothing in them was thrown away as unknown or out of bounds
            let raw: Custom = serde_json::from_str(EXAMPLES.get_file(format!("{}.sstheme", &n[8..])).unwrap().contents_utf8().unwrap()).unwrap();
            let count = |c: &Custom| (c.look.len(), c.choices.len(), c.look.values().filter_map(|v| v.as_object()).map(|o| o.len()).sum::<usize>());
            assert_eq!((count(&raw), &raw.wallpaper), (count(&t), &t.wallpaper), "{n}");
            assert!(t.wallpaper.is_some() && load(&n).is_some());
        }
    }
    #[test]
    fn the_guide_names_every_setting() {
        let g = crate::docs::page("theme-maker.md");
        for k in KNOBS {
            assert!(g.contains(&format!("| {} |", k.name)), "{} isn't in the guide", k.name)
        }
        for k in CHOICES {
            assert!(g.contains(&format!("`{k}`")), "{k} isn't in the guide")
        }
    }
    #[test]
    fn a_template_is_the_look_itself() {
        for l in Look::ALL {
            for mode in [crate::config::Mode::Light, crate::config::Mode::Dark] {
                let plain = Config { look: *l, mode, ..Default::default() };
                let mut c = plain.clone();
                Arc::new(Custom::new(*l, "Mine")).enter(&mut c, "mine");
                assert_eq!(format!("{:?}", Theme::new(&c).list()), format!("{:?}", Theme::new(&plain).list()), "{l:?}");
                // and writing every value back changes nothing either
                let mut m = Custom::new(*l, "Mine");
                for k in KNOBS {
                    let v = m.get(k.key);
                    if !v.is_null() {
                        m.look.insert(k.key.into(), v);
                    }
                }
                let m = Custom::parse(&m.text()).unwrap();
                Arc::new(m).enter(&mut c, "mine");
                assert_eq!(format!("{:?}", Theme::new(&c).list()), format!("{:?}", Theme::new(&plain).list()), "{l:?} written out");
            }
        }
    }
    #[test]
    fn every_setting_of_a_look_has_a_knob() {
        let skip = ["about", "name", "version", "blurb", "traits", "family", "scene", "based_on", "glass_slider"];
        for l in Look::ALL {
            for k in l.info().keys() {
                assert!(skip.contains(&k.as_str()) || KNOBS.iter().any(|n| n.key == k), "{k} can't be changed in the Theme Maker");
            }
        }
    }
    #[test]
    fn strange_files_are_harmless() {
        assert!(Custom::parse("{}").is_err() && Custom::parse("no").is_err());
        let c = Custom::parse(r##"{"name":"A\u0000B","based_on":"Tahoe","wallpaper":"C:\\secret.png","look":{"win_r":9999,"accent":"javascript:","evil":1,"dock_r":[0.2,"x"],"glass_dock":{"alpha":7,"zap":1}},"choices":{"guard_on":false,"dock_size":70,"dock_pos":"Left","user_name":"x","dock_mag":"maybe"}}"##).unwrap();
        assert_eq!(c.name, "AB");
        assert!(c.wallpaper.is_none() && !c.look.contains_key("evil") && !c.look.contains_key("accent") && !c.look.contains_key("dock_r"));
        assert_eq!(c.look["win_r"], 99.);
        assert_eq!(c.look["glass_dock"]["alpha"], 1.);
        assert_eq!(c.choices.keys().collect::<Vec<_>>(), ["dock_pos", "dock_size"]);
        let mut f = Config { dock_size: 40., ..Default::default() };
        Arc::new(c).enter(&mut f, "x");
        assert!(f.guard_on && f.dock_size == 70. && f.user_name.is_empty());
        leave(&mut f);
        assert!(f.dock_size == 40. && f.custom.is_empty());
    }
    #[test]
    fn light_and_dark_can_differ() {
        let mut c = Custom::new(Look::Sequoia, "Two");
        c.set("accent", "#ff0000".into(), Some(true));
        assert_eq!(c.get("accent"), serde_json::json!(["#007aff", "#ff0000"]));
        c.set("accent", "#ff0000".into(), Some(false));
        assert_eq!(c.get("accent"), "#ff0000");
        c.set_glass("glass_dock", "alpha", 0.9.into(), None);
        assert_eq!(c.look["glass_dock"], serde_json::json!({"alpha": 0.9}));
        assert_eq!(c.get("glass_dock")["sat"], 1.6);
    }
}
