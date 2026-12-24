//! Appearance overrides, set by the person in Settings or by a theme mod.
use crate::gfx::*;
use crate::theme::Theme;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Every setting: name, what it does, smallest and largest value.
pub const NUMBERS: &[(&str, &str, f32, f32)] = &[
    ("window_radius", "Window corners", 0., 40.),
    ("menu_radius", "Menu corners", 0., 24.),
    ("panel_radius", "Pop-up panel corners", 0., 40.),
    ("control_radius", "Button and field corners", 0., 24.),
    ("bar_height", "Top bar height", 20., 60.),
    ("taskbar_height", "Taskbar height", 28., 96.),
    ("glass", "Panel opacity", 0., 1.),
    ("blur", "Blur behind panels", 0., 120.),
    ("bend", "Liquid Glass edge bending", 0., 2.),
    ("shine", "Liquid Glass edge light", 0., 2.),
    ("saturation", "Color behind panels", 0., 2.5),
    ("shadow", "Shadow strength", 0., 1.),
    ("shadow_blur", "Shadow softness", 0., 90.),
    ("dock_padding", "Space around Dock icons", 0., 24.),
];
pub const COLORS: &[(&str, &str)] = &[
    ("accent", "Accent"),
    ("text", "Text"),
    ("window", "Window background"),
    ("toolbar", "Toolbars and title bars"),
    ("sidebar", "Side panels"),
    ("taskbar", "Taskbar or Dock"),
    ("topbar", "Top bar"),
    ("menu", "Menus and pop-ups"),
    ("control", "Buttons"),
];
/// Colors inside the built-in apps. They follow the look unless someone sets them.
pub const APP_COLORS: &[(&str, &str)] = &[
    ("terminal_background", "Terminal background"),
    ("terminal_text", "Terminal text"),
    ("terminal_cursor", "Terminal cursor"),
    ("map_land", "Map: land"),
    ("map_water", "Map: water"),
    ("map_park", "Map: parks"),
    ("map_road", "Map: roads"),
    ("map_building", "Map: buildings"),
    ("map_text", "Map: names"),
];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tweak {
    pub numbers: BTreeMap<String, f32>,
    pub colors: BTreeMap<String, [u8; 4]>,
}
pub fn hex(s: &str) -> Option<Col> {
    let s = s.strip_prefix('#')?;
    if !s.is_ascii() || !matches!(s.len(), 6 | 8) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(if s.len() == 6 { rgb(v) } else { Col((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8) })
}
pub fn to_hex(c: [u8; 4]) -> String {
    if c[3] == 255 { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) } else { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) }
}
impl Tweak {
    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty() && self.colors.is_empty()
    }
    /// Reads the `theme` part of a mod. Unknown names are errors, so typos don't pass silently.
    pub fn parse(v: &serde_json::Value, dark: bool) -> Result<Tweak, String> {
        let mut t = Tweak::default();
        let o = v.as_object().ok_or("theme must be a list of settings in { }")?;
        let mut all: Vec<(&String, &serde_json::Value)> = o.iter().filter(|(k, _)| *k != "light" && *k != "dark").collect();
        for side in ["light", "dark"] {
            if let Some(x) = o.get(side) {
                let x = x.as_object().ok_or(format!("theme.{side} must be a list of settings in {{ }}"))?;
                // both sides are checked, one is used
                for (k, v) in x {
                    Tweak::default().set(k, v)?;
                }
                if (side == "dark") == dark {
                    all.extend(x.iter())
                }
            }
        }
        for (k, v) in all {
            t.set(k, v)?
        }
        Ok(t)
    }
    fn set(&mut self, k: &str, v: &serde_json::Value) -> Result<(), String> {
        if let Some(n) = NUMBERS.iter().find(|n| n.0 == k) {
            let f = v.as_f64().ok_or(format!("theme.{k} must be a number"))? as f32;
            self.numbers.insert(k.into(), f.clamp(n.2, n.3));
        } else if COLORS.iter().chain(APP_COLORS).any(|c| c.0 == k) {
            let c = v.as_str().and_then(hex).ok_or(format!("theme.{k} must be a color like \"#3366ff\""))?;
            self.colors.insert(k.into(), [c.0, c.1, c.2, c.3]);
        } else {
            return Err(format!("theme has no setting called “{k}”"));
        }
        Ok(())
    }
    /// The same settings as text for a mod's `theme`.
    pub fn json(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        for (k, v) in &self.numbers {
            m.insert(k.clone(), (((*v as f64) * 100.).round() / 100.).into());
        }
        for (k, v) in &self.colors {
            m.insert(k.clone(), to_hex(*v).into());
        }
        serde_json::Value::Object(m)
    }
    pub fn apply(&self, th: &mut Theme) {
        for n in NUMBERS {
            let Some(v) = self.numbers.get(n.0).map(|v| v.clamp(n.2, n.3)).filter(|v| v.is_finite()) else { continue };
            match n.0 {
                "window_radius" => th.win_r = v,
                "menu_radius" => {
                    th.menu_r = v;
                    th.item_r = th.item_r.min(v)
                }
                "panel_radius" => {
                    th.panel_r = v;
                    th.module_r = v
                }
                "control_radius" => th.ctl_r = v,
                "bar_height" if th.bar_h > 0. => th.bar_h = v,
                "taskbar_height" if th.panel_h > 0. => th.panel_h = v,
                "glass" => {
                    for g in [&mut th.glass_dock, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control, &mut th.glass_side, &mut th.glass_bar] {
                        g.tint = Col(g.tint.0, g.tint.1, g.tint.2, (v * 255.) as u8)
                    }
                }
                "blur" => th.blur = v.max(1.),
                "bend" => {
                    for g in [&mut th.glass_dock, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control, &mut th.glass_side] {
                        g.lens = v
                    }
                }
                "shine" => {
                    for g in [&mut th.glass_dock, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control, &mut th.glass_side] {
                        g.rim = v
                    }
                }
                "saturation" => {
                    for g in [&mut th.glass_dock, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control, &mut th.glass_side, &mut th.glass_bar] {
                        g.sat = v
                    }
                }
                "shadow" => th.shadow = Col(th.shadow.0, th.shadow.1, th.shadow.2, (v * 255.) as u8),
                "shadow_blur" => th.shadow_blur = v,
                "dock_padding" => {
                    // counted from the tile, which sits a little inside its icon
                    let v = v + 4.7;
                    (th.dock_top, th.dock_bot, th.dock_side) = (v, v, v)
                }
                _ => {}
            }
        }
        for (k, c) in &self.colors {
            let c = Col(c[0], c[1], c[2], c[3]);
            // a color keeps the panel's own see-through level unless it names one
            let tint = |g: &mut Glass| g.tint = Col(c.0, c.1, c.2, if c.3 == 255 { g.tint.3 } else { c.3 });
            match k.as_str() {
                "accent" => th.accent = c,
                "text" => {
                    th.text = c;
                    th.text2 = c.a(0.62);
                    th.text3 = c.a(0.38);
                    th.sep = c.a(0.14)
                }
                "window" => {
                    th.win = c;
                    th.win_alt = c.mix(th.text, 0.03)
                }
                "toolbar" => th.toolbar = c,
                "sidebar" => tint(&mut th.glass_side),
                "taskbar" => tint(&mut th.glass_dock),
                "topbar" => tint(&mut th.glass_bar),
                "menu" => {
                    tint(&mut th.glass_menu);
                    tint(&mut th.glass_module);
                    tint(&mut th.glass_control)
                }
                "control" => {
                    th.ctl = c;
                    th.ctl_hi = c
                }
                _ => {}
            }
        }
    }
}

impl Theme {
    /// The value a setting has now, or nothing if this look doesn't use it.
    pub fn number(&self, k: &str) -> Option<f32> {
        let mac = self.fam == crate::config::Fam::Mac;
        Some(match k {
            "window_radius" => self.win_r,
            "menu_radius" => self.menu_r,
            "panel_radius" => self.panel_r,
            "control_radius" => self.ctl_r,
            "bar_height" if self.bar_h > 0. => self.bar_h,
            "taskbar_height" if self.panel_h > 0. => self.panel_h,
            "glass" => self.glass_dock.tint.3 as f32 / 255.,
            "blur" => self.blur,
            "bend" if mac => self.glass_dock.lens,
            "shine" if mac => self.glass_dock.rim,
            "saturation" => self.glass_dock.sat,
            "shadow" => self.shadow.3 as f32 / 255.,
            "shadow_blur" => self.shadow_blur,
            "dock_padding" if self.panel_h == 0. => ((self.dock_top + self.dock_bot) / 2. - 4.7).max(0.),
            _ => return None,
        })
    }
    pub fn color(&self, k: &str) -> Col {
        match k {
            "accent" => self.accent,
            "text" => self.text,
            "window" => self.win,
            "toolbar" => self.toolbar,
            "sidebar" => self.glass_side.tint,
            "taskbar" => self.glass_dock.tint,
            "topbar" => self.glass_bar.tint,
            "menu" => self.glass_menu.tint,
            _ => self.ctl_hi,
        }
    }
}
pub fn to_hsv(c: Col) -> [f32; 3] {
    let (a, b, d) = (c.0 as f32 / 255., c.1 as f32 / 255., c.2 as f32 / 255.);
    let (hi, lo) = (a.max(b).max(d), a.min(b).min(d));
    let k = hi - lo;
    let h = if k == 0. { 0. } else if hi == a { ((b - d) / k).rem_euclid(6.) } else if hi == b { (d - a) / k + 2. } else { (a - b) / k + 4. };
    [h / 6., if hi == 0. { 0. } else { k / hi }, hi]
}
pub fn from_hsv(v: [f32; 3]) -> Col {
    let f = |n: f32| {
        let k = (n + v[0].min(0.9999) * 6.).rem_euclid(6.);
        ((v[2] - v[2] * v[1] * k.min(4. - k).clamp(0., 1.)) * 255.).round() as u8
    };
    Col(f(5.), f(3.), f(1.), 255)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors_survive_the_mixer() {
        for c in [0xff0000, 0x00ff00, 0x3366ff, 0x808080, 0x000000, 0xffffff, 0xe5ae00] {
            let (a, b) = (rgb(c), from_hsv(to_hsv(rgb(c))));
            assert!((a.0 as i32 - b.0 as i32).abs() < 2 && (a.1 as i32 - b.1 as i32).abs() < 2 && (a.2 as i32 - b.2 as i32).abs() < 2, "{a:?} {b:?}");
        }
    }
    #[test]
    fn typos_are_reported_and_values_kept_in_range() {
        let t = |s: &str| Tweak::parse(&serde_json::from_str(s).unwrap(), true);
        assert!(t(r##"{"windw_radius": 3}"##).is_err());
        assert!(t(r##"{"accent": "red"}"##).is_err());
        assert!(t(r##"{"light": {"nope": 1}}"##).is_err());
        let v = t(r##"{"window_radius": 9000, "dark": {"accent": "#112233"}, "light": {"accent": "#ffffff"}}"##).unwrap();
        assert_eq!(v.numbers["window_radius"], 40.);
        assert_eq!(v.colors["accent"], [0x11, 0x22, 0x33, 255]);
        assert_eq!(Tweak::parse(&v.json(), true).unwrap(), v);
    }
}
