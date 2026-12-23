use crate::config::{Config, Fam, Look};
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
    pub dock_r: f32,
    pub dock_pad: f32,
}
pub const ACCENTS: [(&str, u32, u32); 8] = [
    ("Blue", 0x007aff, 0x0a84ff),
    ("Purple", 0x9a4bc4, 0xb566dd),
    ("Pink", 0xf0468d, 0xf7599c),
    ("Red", 0xe0383e, 0xff5257),
    ("Orange", 0xf0801a, 0xf8932b),
    ("Yellow", 0xe5ae00, 0xffc726),
    ("Green", 0x4fa83a, 0x62ba46),
    ("Graphite", 0x82828a, 0x8c8c94),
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
    pub fn new(c: &Config) -> Theme {
        let look = c.look;
        let fam = look.fam();
        let dark = c.dark();
        let liquid = matches!(look, Look::GoldenGate | Look::Tahoe);
        let gg = look == Look::GoldenGate;
        let ac = ACCENTS[c.accent.min(7)];
        let mut accent = rgb(if dark { ac.2 } else { ac.1 });
        if c.accent == 0 {
            accent = match fam {
                Fam::Mac => accent,
                Fam::Plasma if look == Look::Cinnamon => rgb(if dark { 0x3fb56a } else { 0x35a854 }),
                Fam::Plasma if look == Look::Mate => rgb(if dark { 0x87a752 } else { 0x7a9a45 }),
                Fam::Plasma => rgb(0x3daee9),
                Fam::Gnome => rgb(0x3584e4),
                Fam::Win10 => rgb(0x0078d4),
                Fam::Win7 => rgb(0x2f79c9),
            }
        }
        let base = if dark { rgb(0x1a1a1d) } else { Col::WHITE };
        // The clarity slider exists on Golden Gate; Tahoe has its single stock look.
        let t = if gg { c.glass } else { 0.30 };
        // squared, so the lower half of the slider is properly see-through
        let gl = |clear: f32, full: f32, lens: f32, rim: f32, frost: f32| Glass {
            tint: base.a(clear + (full - clear) * t * t),
            lens: if liquid { lens * (1. - 0.35 * t) } else { 0. },
            rim: if liquid { rim } else { 0. },
            sat: 1.35 - 0.1 * t,
            frost: (frost + (1. - frost) * t * t).min(1.),
        };
        let flat = |a: f32| Glass { tint: if dark { rgb(0x26262a) } else { rgb(0xf6f6f8) }.a(a), lens: 0., rim: 0., sat: 1.6, frost: 1. };
        let solid = |v: u32, a: f32| Glass { tint: rgb(v).a(a), lens: 0., rim: 0., sat: 1.2, frost: 1. };
        let txt = if dark { Col::WHITE } else { Col::BLACK };
        let mut th = Theme {
            look,
            fam,
            dark,
            liquid,
            eleven: matches!(look, Look::Win11 | Look::Default),
            cin: look == Look::Cinnamon,
            mate: look == Look::Mate,
            stock: look == Look::Default,
            accent,
            win_r: if gg { 16. } else if liquid { 22. } else { 10. },
            sidebar: if gg { Sidebar::Edge } else if liquid { Sidebar::Floating } else { Sidebar::Classic },
            menu_r: if liquid { 13. } else { 7. },
            item_r: if liquid { 8. } else { 4.5 },
            panel_r: if liquid { 26. } else { 14. },
            module_r: if liquid { 24. } else { 12. },
            ctl_r: if liquid { 99. } else { 5.5 },
            light_d: if liquid { 14. } else { 12. },
            light_gap: if liquid { 9. } else { 8. },
            bar_h: if liquid { 28. } else { 25. },
            panel_h: 0.,
            text: txt.a(if dark { 0.92 } else { 0.87 }),
            text2: txt.a(if dark { 0.58 } else { 0.52 }),
            text3: txt.a(if dark { 0.34 } else { 0.30 }),
            win: if dark { rgb(0x1e1e20) } else { Col::WHITE },
            win_alt: if dark { rgb(0x28282a) } else { rgb(0xf4f5f5) },
            toolbar: if dark { rgb(0x2d2d30) } else { rgb(0xf7f7f8) },
            sep: txt.a(if dark { 0.12 } else { 0.10 }),
            ctl: if dark { Col::WHITE.a(0.13) } else { Col::BLACK.a(0.07) },
            ctl_hi: if dark { rgb(0x636366) } else { Col::WHITE },
            group: if dark { Col::WHITE.a(0.055) } else { Col::BLACK.a(0.032) },
            hover: txt.a(if dark { 0.09 } else { 0.06 }),
            sel_dim: txt.a(if dark { 0.16 } else { 0.10 }),
            side_icons_accent: look != Look::Tahoe,
            shadow: Col::BLACK.a(if gg { 0.50 } else if dark { 0.55 } else { 0.38 }),
            shadow_blur: if gg { 58. } else { 48. },
            blur: if liquid { 7. + 14. * t } else { 34. },
            glass_side: if liquid { gl(0.60, 0.95, 0.35, 0.9, 1.) } else { flat(if dark { 0.72 } else { 0.76 }) },
            glass_dock: if liquid { gl(if dark { 0.12 } else { 0.05 }, 0.78, 1.0, 1.0, 0.10) } else { flat(if dark { 0.42 } else { 0.36 }) },
            glass_bar: if liquid { gl(0.0, 0.7, 0., 0., 1.) } else { flat(if dark { 0.35 } else { 0.45 }) },
            glass_menu: if liquid { gl(if dark { 0.54 } else { 0.44 }, 0.95, 0.9, 0.95, 0.80) } else { flat(if dark { 0.80 } else { 0.78 }) },
            glass_module: if liquid { gl(if dark { 0.26 } else { 0.18 }, 0.88, 1.0, 1.0, 0.35) } else { flat(if dark { 0.55 } else { 0.62 }) },
            dock_r: if liquid { 0.36 } else { 0.30 },
            dock_pad: if liquid { 7. } else { 5. },
        };
        let d = |a: u32, b: u32| if dark { b } else { a };
        match fam {
            Fam::Mac => {}
            Fam::Plasma => {
                th.win_r = 6.;
                th.menu_r = 5.;
                th.item_r = 4.;
                th.panel_r = 7.;
                th.module_r = 5.;
                th.ctl_r = 4.;
                th.bar_h = 0.;
                th.panel_h = c.plasma_height + if c.plasma_floating { 8. } else { 0. };
                th.win = rgb(d(0xffffff, 0x141618));
                th.win_alt = rgb(d(0xf7f8f9, 0x1b1e20));
                th.toolbar = rgb(d(0xeff0f1, 0x292c30));
                th.text = rgb(d(0x232629, 0xfcfcfc));
                th.text2 = th.text.a(0.66);
                th.text3 = th.text.a(0.40);
                th.sep = th.text.a(0.16);
                th.ctl_hi = rgb(d(0xfcfcfc, 0x31363b));
                th.glass_side = solid(d(0xeff0f1, 0x202326), 1.);
                th.glass_dock = solid(d(0xeff0f1, 0x202326), c.plasma_opacity);
                th.glass_menu = solid(d(0xf5f6f7, 0x202326), 0.95);
                th.glass_module = solid(d(0xfcfcfc, 0x292c30), 0.94);
                th.glass_bar = th.glass_dock;
                th.shadow = Col::BLACK.a(0.42);
                th.shadow_blur = 40.;
                if th.cin {
                    // the panel and menus stay dark in both appearances, as Mint ships them
                    th.win_r = 10.;
                    th.menu_r = 10.;
                    th.item_r = 7.;
                    th.panel_r = 12.;
                    th.module_r = 10.;
                    th.ctl_r = 7.;
                    th.panel_h = c.cin_height;
                    th.win = rgb(d(0xffffff, 0x26262a));
                    th.win_alt = rgb(d(0xf6f6f7, 0x222226));
                    th.toolbar = rgb(d(0xebebed, 0x2e2e33));
                    th.text = rgb(d(0x303036, 0xf0f0f2));
                    th.ctl_hi = rgb(d(0xfafafa, 0x3c3c42));
                    th.glass_side = solid(d(0xf2f2f3, 0x222226), 1.);
                    th.glass_dock = solid(0x2f2f34, 0.98);
                    th.glass_menu = solid(d(0xfafafa, 0x2f2f34), 0.99);
                    th.glass_module = solid(d(0xffffff, 0x38383e), 1.);
                    th.glass_bar = th.glass_dock;
                }
                if th.mate {
                    th.win_r = 7.;
                    th.menu_r = 3.;
                    th.item_r = 2.;
                    th.panel_r = 4.;
                    th.module_r = 4.;
                    th.ctl_r = 3.;
                    th.bar_h = 26.;
                    th.panel_h = if c.mate_bottom { 28. } else { 0. };
                    th.win = rgb(d(0xffffff, 0x2b2b29));
                    th.win_alt = rgb(d(0xf5f4f2, 0x333331));
                    th.toolbar = rgb(d(0xe8e7e4, 0x3b3b38));
                    th.text = rgb(d(0x2e2e2b, 0xefefeb));
                    th.ctl_hi = rgb(d(0xf7f6f4, 0x4a4a46));
                    th.glass_side = solid(d(0xf0efec, 0x333331), 1.);
                    th.glass_dock = solid(d(0xe6e5e2, 0x363634), 0.98);
                    th.glass_menu = solid(d(0xfaf9f7, 0x3a3a37), 1.);
                    th.glass_module = solid(d(0xffffff, 0x42423f), 1.);
                    th.glass_bar = th.glass_dock;
                    th.shadow_blur = 28.;
                }
                if th.cin || th.mate {
                    th.text2 = th.text.a(0.66);
                    th.text3 = th.text.a(0.42);
                    th.sep = th.text.a(0.13);
                }
            }
            Fam::Gnome => {
                th.win_r = 14.;
                th.menu_r = 14.;
                th.item_r = 8.;
                th.panel_r = 28.;
                th.module_r = 24.;
                th.ctl_r = 9.;
                th.bar_h = 32.;
                th.win = rgb(d(0xffffff, 0x1d1d20));
                th.win_alt = rgb(d(0xfafafb, 0x222226));
                th.toolbar = rgb(d(0xfafafb, 0x222226));
                th.text = rgb(d(0x2f2f33, 0xffffff));
                th.text2 = th.text.a(0.62);
                th.text3 = th.text.a(0.40);
                th.ctl_hi = rgb(d(0xe9e9eb, 0x3b3b3f));
                th.group = rgb(d(0xffffff, 0x2e2e32));
                th.glass_side = solid(d(0xebebed, 0x2e2e32), 1.);
                th.glass_dock = solid(d(0x2a2a2e, 0x2a2a2e), 0.94);
                th.glass_menu = solid(d(0xffffff, 0x36363a), 1.);
                th.glass_module = solid(d(0xfafafb, 0x36363a), 1.);
                th.glass_bar = solid(0x000000, 1.);
                th.shadow = Col::BLACK.a(0.36);
                th.shadow_blur = 40.;
                th.dock_r = 0.34;
                th.dock_pad = 10.;
            }
            Fam::Win10 => {
                th.win_r = 0.;
                th.menu_r = 0.;
                th.item_r = 0.;
                th.panel_r = 0.;
                th.module_r = 0.;
                th.ctl_r = 0.;
                th.bar_h = 0.;
                th.panel_h = 40.;
                th.win = rgb(d(0xffffff, 0x191919));
                th.win_alt = rgb(d(0xf2f2f2, 0x202020));
                th.toolbar = rgb(d(0xffffff, 0x202020));
                th.text = rgb(d(0x000000, 0xffffff));
                th.ctl = th.text.a(0.14);
                th.ctl_hi = rgb(d(0xcccccc, 0x3d3d3d));
                th.group = Col::CLEAR;
                th.glass_side = solid(d(0xf2f2f2, 0x1f1f1f), 1.);
                let bar = if c.w10_accent_bar { accent.mix(Col::BLACK, 0.45) } else { rgb(d(0xe9ecef, 0x101010)) };
                th.glass_dock = Glass { tint: bar.a(if c.w10_transparent { 0.80 } else { 1. }), lens: 0., rim: 0., sat: 1.4, frost: 1. };
                th.glass_menu = solid(d(0xf2f2f2, 0x2b2b2b), 0.98);
                th.glass_module = solid(d(0xe6e6e6, 0x1f1f1f), 0.90);
                th.glass_bar = th.glass_dock;
                th.shadow = Col::BLACK.a(0.40);
                th.shadow_blur = 26.;
                if th.eleven {
                    th.win_r = 8.;
                    th.menu_r = 8.;
                    th.item_r = 4.;
                    th.panel_r = 8.;
                    th.module_r = 8.;
                    th.ctl_r = 4.;
                    th.panel_h = 48.;
                    th.win = rgb(d(0xfbfbfb, 0x272727));
                    th.win_alt = rgb(d(0xf3f3f3, 0x202020));
                    th.toolbar = rgb(d(0xf3f3f3, 0x202020));
                    th.group = rgb(d(0xffffff, 0x2d2d2d));
                    th.ctl_hi = rgb(d(0xfdfdfd, 0x3a3a3a));
                    th.ctl = th.text.a(0.09);
                    th.glass_side = solid(d(0xf3f3f3, 0x202020), 1.);
                    th.glass_dock = Glass { tint: rgb(d(0xf3f3f3, 0x202020)).a(if c.w10_transparent { 0.82 } else { 1. }), lens: 0., rim: 0., sat: 1.7, frost: 1. };
                    th.glass_menu = Glass { tint: rgb(d(0xf9f9f9, 0x2c2c2c)).a(0.94), lens: 0., rim: 0., sat: 1.6, frost: 1. };
                    th.glass_module = th.glass_menu;
                    th.glass_bar = th.glass_dock;
                    th.shadow = Col::BLACK.a(0.34);
                    th.shadow_blur = 44.;
                }
            }
            Fam::Win7 => {
                let g = rgb(AERO[c.w7_glass.min(7)].1);
                th.win_r = 7.;
                th.menu_r = 2.;
                th.item_r = 3.;
                th.panel_r = 7.;
                th.module_r = 4.;
                th.ctl_r = 3.;
                th.bar_h = 0.;
                th.panel_h = if c.w7_small { 32. } else { 42. };
                th.win = rgb(d(0xffffff, 0x1d1f23));
                th.win_alt = rgb(d(0xf0f0f0, 0x25282d));
                th.toolbar = rgb(d(0xf1f5fb, 0x2a2e35));
                th.ctl_hi = rgb(d(0xf3f3f3, 0x454a52));
                th.glass_side = solid(d(0xfcfdff, 0x22252a), 1.);
                let s = 0.18 + 0.55 * c.w7_strength;
                th.glass_dock = Glass { tint: g.mix(Col::BLACK, if dark { 0.65 } else { 0.38 }).a(s + 0.10), lens: 0., rim: 0., sat: 1.35, frost: 1. };
                th.glass_bar = Glass { tint: g.mix(if dark { Col::BLACK } else { Col::WHITE }, if dark { 0.55 } else { 0.25 }).a(s), ..th.glass_dock };
                th.glass_menu = solid(d(0xf4f6fa, 0x2a2d33), 0.98);
                th.glass_module = solid(d(0xfbfcfe, 0x2a2e35), 0.96);
                th.shadow = Col::BLACK.a(0.48);
                th.shadow_blur = 34.;
                th.blur = 22.;
            }
        }
        if th.stock {
            (th.bar_h, th.panel_h) = (0., 0.)
        }
        if c.lite {
            // flat and opaque: nothing to blur, nothing to blend
            for g in [&mut th.glass_side, &mut th.glass_dock, &mut th.glass_bar, &mut th.glass_menu, &mut th.glass_module] {
                let t = g.tint;
                *g = Glass { tint: base.mix(Col(t.0, t.1, t.2, 255), (t.3 as f32 / 255.).max(0.5)), lens: 0., rim: 0., sat: 1., frost: 1. };
            }
            th.shadow_blur = th.shadow_blur.min(24.);
        }
        // a mod's changes first, then the person's own, which always win
        c.mod_tweak.apply(&mut th);
        c.tweak.apply(&mut th);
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
