use crate::config::{Config, Fam, Look, Mode};
use crate::gfx::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Sidebar {
    /// Sequoia and earlier, and every non-Mac theme: flush with the window
    Classic,
    /// Tahoe: inset floating glass panel
    Floating,
    /// Golden Gate: glass panel running edge to edge
    Edge,
}

/// Resolved visual tokens for a desktop style + appearance.
#[derive(Clone)]
pub struct Theme {
    pub look: Look,
    pub fam: Fam,
    pub dark: bool,
    pub liquid: bool,
    /// The rounder, centered take on the Windows 10 family
    pub eleven: bool,
    /// Cinnamon and MATE: Plasma's structure in their own clothes
    pub cin: bool,
    pub mate: bool,
    /// Windows draws its own desktop; only our windows are ours
    pub stock: bool,
    pub accent: Col,
    pub win_r: f32,
    pub sidebar: Sidebar,
    pub menu_r: f32,
    pub item_r: f32,
    pub panel_r: f32,
    pub module_r: f32,
    pub ctl_r: f32,
    pub light_d: f32,
    pub light_gap: f32,
    /// Height of the top bar; 0 when the style has none
    pub bar_h: f32,
    /// Space taken by a bottom panel; 0 when the style has none
    pub panel_h: f32,
    pub text: Col,
    pub text2: Col,
    pub text3: Col,
    pub win: Col,
    pub win_alt: Col,
    pub toolbar: Col,
    pub sep: Col,
    pub ctl: Col,
    pub ctl_hi: Col,
    pub group: Col,
    pub hover: Col,
    pub sel_dim: Col,
    pub side_icons_accent: bool,
    pub shadow: Col,
    pub shadow_blur: f32,
    pub blur: f32,
    pub glass_side: Glass,
    pub glass_dock: Glass,
    pub glass_bar: Glass,
    pub glass_menu: Glass,
    pub glass_module: Glass,
    /// The pieces of Control Center, which float over anything
    pub glass_control: Glass,
    /// Corners of the Dock, as part of its height
    pub dock_r: f32,
    /// Room above, below and beside the icons, and between them, as parts of an icon
    pub dock_top: f32,
    pub dock_bot: f32,
    pub dock_side: f32,
    pub dock_gap: f32,
    /// Distance from the screen's edge
    pub dock_edge: f32,
    /// Room around the dividing line
    pub dock_sep: f32,
    /// Where the window buttons start, and their middle line
    pub light_x: f32,
    pub light_y: f32,
    pub light_1: Col,
    pub light_2: Col,
    pub light_3: Col,
    /// The highlight behind an open menu's name: corners, and distance from the bar's edges
    pub bar_hl_r: f32,
    pub bar_hl_in: f32,
    pub menu_pad: f32,
    pub menu_row: f32,
    /// Where a menu's words start, without and with an icon
    pub menu_text: f32,
    pub menu_icon: f32,
    pub menu_icons: bool,
    /// Settings' side list
    pub side_w: f32,
    pub side_row: f32,
    pub side_gap: f32,
    pub side_sel_r: f32,
    pub side_in: f32,
    pub side_icon: f32,
    pub side_search_r: f32,
    /// Settings' page: background, and the boxes on it
    pub pane: Col,
    pub pane_line: Col,
    pub pane_r: f32,
    pub toolbar_h: f32,
    pub glass_slider: bool,
    /// Mac windows before Big Sur: 1 = flat, Yosemite to Catalina; 2 = Aqua, Mavericks
    pub era: f32,
    /// Settings opens as a grid of icons, the way it was until Monterey
    pub prefs_grid: bool,
    /// How much of the wallpaper's color its windows take on
    pub win_tint: f32,
    /// The wallpaper they took it from, and what they looked like before
    pub tinted: Option<(u64, [Col; 4])>,
    /// Dressed for clear glass over a picture that is not bright: white words, darker glass
    pub over_pic: bool,
    /// App icons made of layered glass rather than solid pieces
    pub icon_glass: bool,
    pub icon_tint: Col,
    /// Behind selected text
    pub mark: Col,
    /// Folders, when they aren't blue
    pub folder: Option<Col>,
    pub icon_shade: Option<bool>,
}
pub const ACCENTS: [(&str, u32, u32); 8] = [
    ("Blue", 0x006dfd, 0x1a78ff),
    ("Purple", 0x883289, 0x99459b),
    ("Pink", 0xf44493, 0xf34392),
    ("Red", 0xdb3035, 0xfd464c),
    ("Orange", 0xf57517, 0xf47618),
    ("Yellow", 0xfdbe20, 0xfdbb00),
    ("Green", 0x57b03d, 0x56af3c),
    ("Graphite", 0x8c8c8c, 0x818181),
];
/// Window tints for the Windows 7 style.
pub const AERO: [(&str, u32); 8] = [
    ("Sky", 0x74b8fc),
    ("Twilight", 0x0046ad),
    ("Sea", 0x32cdcd),
    ("Leaf", 0x14a600),
    ("Lime", 0x97d937),
    ("Pumpkin", 0xff9c00),
    ("Ruby", 0xce0f0f),
    ("Frost", 0xf0f4f8),
];
impl Theme {
    /// Everything at nothing, to be filled from a look's settings.
    pub fn blank(look: Look, dark: bool) -> Theme {
        let (z, n) = (0., Col::CLEAR);
        let g = Glass { tint: n, lens: z, rim: z, sat: 1., frost: 1., side: 0. };
        Theme {
            look,
            fam: look.fam(),
            dark,
            liquid: false,
            eleven: matches!(look, Look::Win11 | Look::Default),
            cin: matches!(look, Look::Cinnamon | Look::Budgie),
            mate: look == Look::Mate,
            stock: look == Look::Default,
            accent: n, win_r: z, sidebar: Sidebar::Classic, menu_r: z, item_r: z, panel_r: z, module_r: z, ctl_r: z,
            light_d: z, light_gap: z, light_x: z, light_y: z, light_1: n, light_2: n, light_3: n,
            bar_h: z, bar_hl_r: z, bar_hl_in: z, panel_h: z, menu_pad: z, menu_row: z, menu_text: z, menu_icon: z, menu_icons: true,
            side_w: z, side_row: z, side_gap: z, side_sel_r: z, side_in: z, side_icon: z, side_search_r: z,
            pane: n, pane_line: n, pane_r: z, toolbar_h: z,
            text: n, text2: n, text3: n, win: n, win_alt: n, toolbar: n, sep: n, ctl: n, ctl_hi: n, group: n, hover: n, sel_dim: n,
            side_icons_accent: true, shadow: n, shadow_blur: z, blur: z,
            glass_side: g, glass_dock: g, glass_bar: g, glass_menu: g, glass_module: g, glass_control: g,
            dock_r: z, dock_top: z, dock_bot: z, dock_side: z, dock_gap: z, dock_edge: z, dock_sep: z,
            era: z, prefs_grid: false, win_tint: z, tinted: None,
            glass_slider: false, over_pic: false, icon_glass: false, icon_tint: n, icon_shade: None, mark: n, folder: None,
        }
    }
    /// How tall System Preferences' bar is.
    pub fn grid_bar(&self) -> f32 {
        if self.aqua() { 55. } else if self.flat() { 38. } else { 52. }
    }
    /// Tahoe put a symbol before nearly every menu item. The next version kept them for places and settings.
    pub fn every_icon(&self) -> bool {
        self.liquid && !self.gate()
    }
    /// With no accent chosen, an app may have a color of its own.
    pub fn own_color(&mut self, app: &str) {
        if self.fam != Fam::Mac || !self.liquid { return }
        let n = match app { "press" => 3, "paint" => 4, "themestore" => 1, "notes" => 5, "reminders" => 4, "calendar" => 3, "music" => 2, "tips" | "games" => 1, "reader" | "contacts" => 4, "voice" => 3, _ => return };
        self.accent = rgb(if self.dark { ACCENTS[n].2 } else { ACCENTS[n].1 });
    }
    /// Golden Gate, and our own look that is made from it.
    pub fn gate(&self) -> bool {
        self.look.built_in()
    }
    pub fn flat(&self) -> bool {
        self.era >= 1.
    }
    pub fn aqua(&self) -> bool {
        self.era >= 2.
    }
    /// Windows take on a breath of the wallpaper's color.
    pub fn take_color(&mut self, w: &Backdrop) {
        if self.win_tint <= 0. || self.tinted.is_some_and(|t| t.0 == w.id) {
            return;
        }
        let was = self.tinted.map_or([self.toolbar, self.pane, self.win_alt, self.glass_side.tint], |t| t.1);
        let (n, step) = (w.px.len(), (w.px.len() / 400).max(1));
        let mut m = [0f32; 3];
        for p in w.px.iter().step_by(step) {
            for c in 0..3 {
                m[c] += p[c]
            }
        }
        let m = m.map(|v| v / n.div_ceil(step).max(1) as f32);
        let l = m[0] * 0.299 + m[1] * 0.587 + m[2] * 0.114;
        let k = self.win_tint;
        let on = |c: Col| {
            let f = |v: u8, i: usize| (v as f32 + (m[i] - l) * k).clamp(0., 255.) as u8;
            Col(f(c.0, 0), f(c.1, 1), f(c.2, 2), c.3)
        };
        (self.toolbar, self.pane, self.win_alt, self.glass_side.tint) = (on(was[0]), on(was[1]), on(was[2]), on(was[3]));
        self.tinted = Some((w.id, was))
    }
    /// Clear glass has no color of its own, so what is written on it follows the picture behind,
    /// whichever mode is on. `luma` says how bright that is.
    pub fn over_glass(&self, c: &Config, luma: f32) -> Option<Theme> {
        if !self.liquid || self.dark || luma > 0.60 || c.glass > 0.6 {
            return None;
        }
        Some(self.controls(c))
    }
    /// White on clear glass, whatever mode is on, the way Control Center always is.
    pub fn controls(&self, c: &Config) -> Theme {
        let d = Theme::new(&Config { mode: crate::config::Mode::Dark, ..c.clone() });
        let mut t = self.clone();
        (t.text, t.text2, t.text3, t.sep, t.ctl, t.hover, t.group) = (Col::WHITE.a(0.96), Col::WHITE.a(0.72), Col::WHITE.a(0.46), d.sep, d.ctl, d.hover, d.group);
        t.glass_module = self.glass_control;
        t.over_pic = true;
        t
    }
    pub fn new(c: &Config) -> Theme {
        let (look, dark) = (c.style(), c.dark());
        let mut th = Theme::blank(look, dark);
        crate::looks::fill(&mut th, look, dark, c.glass, c.over.as_ref().map(|o| &o.look));
        if c.accent != 0 {
            let ac = ACCENTS[c.accent.min(7)];
            th.accent = rgb(if dark { ac.2 } else { ac.1 })
        }
        if let (true, Some(ink)) = (th.liquid, c.glass_ink()) {
            for (i, g) in [&mut th.glass_dock, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control, &mut th.glass_bar, &mut th.glass_side].into_iter().enumerate() {
                // clear glass takes the color as a breath, milky glass keeps how milky it is
                let a = (g.tint.3 as f32 / 255.).max(0.20);
                g.tint = g.tint.a(1.).mix(if dark { ink.mix(Col::BLACK, 0.45) } else { ink.mix(Col::WHITE, 0.35) }, if i == 5 { 0.28 } else { 0.55 }).a(a)
            }
        }
        if th.liquid && c.glass_veil > 0. {
            let v = c.glass_veil.min(1.);
            for g in [&mut th.glass_dock, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control, &mut th.glass_side, &mut th.glass_bar] {
                if g.tint.3 > 0 {
                    let a = g.tint.3 as f32 / 255.;
                    g.tint = Col(g.tint.0, g.tint.1, g.tint.2, ((a + (1. - a) * v) * 255.) as u8)
                }
            }
        }
        // ---- what the person chose for this kind of desktop
        let alpha = |g: &mut Glass, a: f32| g.tint = Col(g.tint.0, g.tint.1, g.tint.2, (a * 255.) as u8);
        match th.fam {
            Fam::Plasma if th.cin && th.look != Look::Budgie && c.over.as_ref().is_none_or(|o| !o.look.contains_key("panel_h")) => th.panel_h = c.cin_height,
            Fam::Plasma if th.cin => {}
            Fam::Plasma if th.mate => {
                if !c.mate_bottom {
                    th.panel_h = 0.
                }
            }
            Fam::Plasma => {
                if c.over.as_ref().is_none_or(|o| !o.look.contains_key("panel_h")) {
                    th.panel_h = c.plasma_height + if c.plasma_floating { 8. } else { 0. }
                }
                if c.over.as_ref().is_none_or(|o| !o.look.contains_key("glass_dock")) {
                    alpha(&mut th.glass_dock, c.plasma_opacity)
                }
                th.glass_bar = th.glass_dock
            }
            Fam::Win10 => {
                if !c.w10_transparent {
                    alpha(&mut th.glass_dock, 1.)
                }
                if c.w10_accent_bar && !th.eleven {
                    th.glass_dock.tint = th.accent.mix(Col::BLACK, 0.45).a(th.glass_dock.tint.3 as f32 / 255.)
                }
                th.glass_bar = th.glass_dock
            }
            // a theme's own glass comes first; the window frames follow the taskbar's color unless they have one
            Fam::Win7 if c.over.as_ref().is_some_and(|o| o.look.contains_key("glass_dock") || o.look.contains_key("glass_bar")) => {
                let o = &c.over.as_ref().unwrap().look;
                if !o.contains_key("glass_bar") && o["glass_dock"].get("color").is_some() {
                    th.glass_bar = Glass { tint: th.glass_dock.tint.mix(Col::WHITE, 0.3), ..th.glass_dock }
                }
            }
            Fam::Win7 => {
                if c.w7_small {
                    th.panel_h = 32.
                }
                let g = rgb(AERO[c.w7_glass.min(7)].1);
                let s = 0.18 + 0.55 * c.w7_strength;
                th.glass_dock = Glass { tint: g.mix(Col::BLACK, if dark { 0.65 } else { 0.38 }).a(s + 0.10), lens: 0., rim: 0., sat: 1.35, frost: 1., side: 0. };
                th.glass_bar = Glass { tint: g.mix(if dark { Col::BLACK } else { Col::WHITE }, if dark { 0.55 } else { 0.25 }).a(s), ..th.glass_dock }
            }
            _ => {}
        }
        // the bar along the top can be left out of the Mac looks, and added to the ones without
        match c.finder_bar {
            Some(false) => th.bar_h = 0.,
            Some(true) if th.bar_h == 0. => (th.bar_h, th.bar_hl_r) = (26., th.item_r.min(6.)),
            _ => {}
        }
        if th.stock {
            (th.bar_h, th.panel_h) = (0., 0.)
        }
        if c.lite || c.solid {
            // flat and opaque: nothing to blur, nothing to blend
            let base = if dark { rgb(0x1a1a1d) } else { Col::WHITE };
            for g in [&mut th.glass_side, &mut th.glass_dock, &mut th.glass_bar, &mut th.glass_menu, &mut th.glass_module, &mut th.glass_control] {
                let t = g.tint;
                // the measured glass has next to no color of its own
                let own = if g.side > 4.5 && g.side < 5.5 { 1. } else if g.side > 2.5 { t.3 as f32 / 255. * 0.3 } else { (t.3 as f32 / 255.).max(0.5) };
                *g = Glass { tint: base.mix(Col(t.0, t.1, t.2, 255), own), lens: 0., rim: 0., sat: 1., frost: 1., side: 0. };
            }
            th.shadow_blur = th.shadow_blur.min(24.);
        }
        if c.contrast {
            th.text2 = th.text2.mix(th.text, 0.6).a((th.text2.3 as f32 / 255. * 1.35).min(1.));
            th.text3 = th.text3.mix(th.text, 0.5).a((th.text3.3 as f32 / 255. * 1.6).min(1.));
            th.sep = th.text.a(0.34);
            th.ctl = th.ctl.mix(th.text, 0.08).a((th.ctl.3 as f32 / 255. * 1.5).min(1.));
        }
        th.icon_shade = match c.icon_shade { Mode::Auto => None, m => Some(m == Mode::Dark) };
        // a mod's changes first, then the person's own, which always win
        c.mod_tweak.apply(&mut th);
        c.tweak.apply(&mut th);
        let pick = |n: usize, own: [u8; 3]| match n {
            0 => None,
            1..=8 => Some(rgb(if dark { ACCENTS[n - 1].2 } else { ACCENTS[n - 1].1 })),
            _ => Some(Col(own[0], own[1], own[2], 255)),
        };
        th.mark = pick(c.mark, c.mark_own).unwrap_or(th.accent).a(if dark { 0.5 } else { 0.34 });
        th.folder = if th.fam == Fam::Mac { pick(c.folder_color, c.folder_own).or((th.liquid && c.accent != 0).then_some(th.accent)) } else { None };
        if th.fam == Fam::Mac && !th.prefs_grid {
            match c.side_size {
                0 => (th.side_icon, th.side_row) = (th.side_icon * 0.8, th.side_row - 4.),
                1 => {}
                _ => (th.side_icon, th.side_row) = (th.side_icon * 1.2, th.side_row + 5.),
            }
        }
        if !c.wall_tint { th.win_tint = 0. }
        th.icon_tint = if c.icon_tint == 0 { th.accent } else { rgb(ACCENTS[c.icon_tint.min(8) - 1].1) };
        th
    }
    /// The panel outline used by the styles without Liquid Glass.
    pub fn hairline(&self) -> Col {
        match self.fam {
            Fam::Gnome => Col::BLACK.a(if self.dark { 0.35 } else { 0.10 }),
            Fam::Win10 if self.eleven => self.text.a(0.14),
            Fam::Win10 => self.text.a(0.24),
            Fam::Plasma if self.cin => Col::BLACK.a(if self.dark { 0.45 } else { 0.14 }),
            Fam::Plasma => self.text.a(0.22),
            _ if self.dark => Col::BLACK.a(0.6),
            Fam::Win7 => Col::BLACK.a(0.45),
            _ => Col::BLACK.a(0.16),
        }
    }
    /// Names the style uses for the shell's own apps.
    pub fn app_name<'a>(&self, key: &'a str) -> &'a str {
        match (self.fam, key) {
            (Fam::Mac, "finder") => "Finder",
            (Fam::Plasma | Fam::Gnome, "finder") => "Files",
            (_, "finder") => "File Explorer",
            (Fam::Gnome | Fam::Win10, "settings") => "Settings",
            (Fam::Win7, "settings") => "Control Panel",
            (_, "settings") if self.mate => "Control Center",
            (Fam::Mac, "settings") if self.prefs_grid => "System Preferences",
            (_, "settings") => "System Settings",
            (_, "sysmon") => "System Monitor",
            (Fam::Mac, "trash") => "Trash",
            (Fam::Plasma, "trash") if self.cin || self.mate => "Trash",
            (Fam::Plasma, "trash") => "Wastebin",
            (Fam::Gnome, "trash") => "Trash",
            (_, "trash") => "Recycle Bin",
            (Fam::Mac, "apps") if self.liquid => "Apps",
            (Fam::Mac, "apps") => "Launchpad",
            (Fam::Gnome, "apps") => "Show Apps",
            (Fam::Plasma, "apps") if self.cin || self.mate => "Menu",
            (Fam::Plasma, "apps") => "Application Launcher",
            (_, "apps") => "Start",
            (_, k) => k,
        }
    }
}
