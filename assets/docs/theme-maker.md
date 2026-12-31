# Theme Maker

The Theme Maker builds a whole desktop theme without any code. You change something, and your real desktop changes with it.

Open it from **Settings > Themes > Theme Maker**, from **Edit** under one of your themes, or with the **Themes** button in Control Center.

## Make your first theme

1. On **Start**, pick a look to begin from. Every look in SimpleOS is there, exactly as it is, plus six finished themes to take apart.
2. Go through the pages on the left and move things. Turn on **Show on my desktop** to wear the theme while you work.
3. Choose **Light**, **Dark** or **Both** at the top, to change the two versions on their own or together.
4. On **Save and share**, name it and press **Save**. It then appears in **Settings > Themes**.

**Undo** and **Redo** go back as far as you like, and the round arrow beside a setting puts that one back to what the look had.

## Shortcuts for ideas

- **Surprise Me** makes a matching set of colors, corners and glass by chance. Press it until something looks right, then work from there.
- **Colors from the wallpaper** offers the colors that stand out in the picture behind your theme.
- **Copy from a look** takes one page from another look. You can put the Sequoia Dock into Windows 11 colors, or the Windows 7 glass into Plasma.

## How far you can go

There are 65 settings, and most take one value for light mode and another for dark. On top of that come the choices under *Behavior*, the icons and the wallpaper.

### Colors

| Setting | What it takes | What it's for |
|---|---|---|
| Accent | Color | Selected things, switches and buttons |
| Text | Color |  |
| Quiet text | Color | Notes and labels |
| Faint text | Color | Hints and shortcuts |
| Window | Color | Behind files and text |
| Window, second shade | Color | Every other row |
| Toolbars | Color |  |
| Settings page | Color |  |
| Boxes on a page | Color |  |
| Lines around boxes | Color |  |
| Dividing lines | Color |  |
| Fields and quiet buttons | Color |  |
| Raised buttons | Color |  |
| Under the pointer | Color |  |
| Selected, not in focus | Color |  |
| Shadows | Color |  |

Every color can be see-through.

### Glass

| Setting | What it takes | What it's for |
|---|---|---|
| Dock or taskbar | Glass |  |
| Menus and pop-ups | Glass |  |
| Side panels | Glass |  |
| Top bar | Glass |  |
| Control Center | Glass | The pieces of Control Center, where they differ from other widgets |
| Controls and widgets | Glass | The pieces inside Control Center and Notification Center |
| Blur behind glass | 1 to 90 pt |  |
| Liquid Glass | On or off | Glass that bends what's behind its edges |

Each piece of glass has its own color, how solid it is, how solid it gets with **Reduce transparency**, how frosted it is, how strong the colors behind it are, how much its edges bend the picture, and how bright its rim is.

### Windows

| Setting | What it takes |
|---|---|
| Window corners | 0 to 40 pt |
| Shadow softness | 0 to 90 pt |
| Window style: 0 new, 1 flat, 2 glossy | 0 to 2. Flat is Yosemite to Catalina, glossy is Mavericks |
| Color from the wallpaper | 0 to 30%, how much of the wallpaper's color a window takes on |
| Toolbar height | 38 to 76 pt |
| Side panel | Classic, floating or edge to edge |
| Button corners | 0 to 24 pt |
| Window buttons | 8 to 22 pt |
| Room between them | 2 to 20 pt |
| From the left | 6 to 40 pt |
| From the top | 8 to 40 pt |
| Close button | Color |
| Minimize button | Color |
| Zoom button | Color |

### Settings window

| Setting | What it takes |
|---|---|
| Side list width | 170 to 320 pt |
| Row height | 22 to 44 pt |
| Room between groups | 0 to 30 pt |
| Icon size | 14 to 30 pt |
| Room at the sides | 2 to 20 pt |
| Selected row corners | 0 to 22 pt |
| Search field corners | 0 to 14 pt |
| Box corners | 0 to 24 pt |
| Folder icons in the accent color | On or off |
| Settings as a grid of icons | On or off, the way it was until Monterey |

### Dock

| Setting | What it takes |
|---|---|
| Corners | 0 to 50% of an icon |
| Room above icons | 4 to 34 pt |
| Room below icons | 4 to 34 pt |
| Room at the ends | 4 to 40 pt |
| Room between icons | 0 to 50% of an icon |
| Distance from the screen's edge | 0 to 40 pt |
| Room around the dividing line | 10 to 120% of an icon |

### Taskbar

| Setting | What it takes |
|---|---|
| Height | 26 to 96 pt |

### Top bar

| Setting | What it takes |
|---|---|
| Height | 20 to 56 pt |
| Highlight corners | 0 to 28 pt |
| Highlight distance from the edges | 0 to 10 pt |

### Menus and pop-ups

| Setting | What it takes |
|---|---|
| Menu corners | 0 to 24 pt |
| Highlight corners | 0 to 18 pt |
| Row height | 18 to 38 pt |
| Room at the edges | 0 to 14 pt |
| Where words start | 4 to 30 pt |
| Where words start after an icon | 22 to 60 pt |
| Icons in menus | On or off |
| Pop-up panel corners | 0 to 44 pt |
| Control Center corners | 0 to 44 pt |

### Icons

| Setting | What it takes | What it's for |
|---|---|---|
| Glass app icons | On or off | Layered and lit at the edges; off gives painted ones |

Under it you choose one of four icon styles (default, dark, clear or tinted) and the tint.

You can also bring your own icons: for the SimpleOS mark in the corner, for the file manager, the app launcher, Settings and the trash, and for every app in the Dock or taskbar. Click one on the page and pick a picture. HEIC, ICO, PNG, WEBP, JPG, GIF, BMP, TIFF, SVG, ICNS, TGA and QOI all work, and see-through parts stay see-through. They travel with the theme.

### Wallpaper

Any built-in picture, or one of your own. A HEIC file is best, since one file can hold a picture for light mode and one for dark. You can also choose the two on their own.

A picture you choose here travels with the theme. SimpleOS writes it again first, so the place, date and camera that photos carry inside are left out.

### Behavior

These come along with a theme and go away with it. When someone turns the theme off, their own settings return.

| Setting in the file | What it does |
|---|---|
| `mode` | Light, dark, or by the time of day |
| `icon_style`, `icon_shade`, `icon_tint` | How app icons look |
| `multi`, `mark`, `mark_own` | A color of its own for every app, and the color behind selected text |
| `folder_color`, `folder_own` | The color of folders: 0 is automatic, 1 to 8 are the accent colors, 9 is your own |
| `blades`, `blades_own` | The color of the Blades wallpaper: 0 goes with the accent, 1 to 8 are the accent colors, 9 a color of your own, 10 as it was painted |
| `side_size`, `wall_tint` | How large symbols in sidebars are, and whether windows take on a breath of the wallpaper |
| `glass` | How solid all glass is |
| `dock_size`, `dock_mag`, `dock_mag_size` | Icon size, and how much icons grow under the pointer |
| `dock_pos`, `dock_autohide` | Which edge the Dock is on, and whether it hides |
| `dock_indicators`, `dock_recents`, `dock_bounce` | Dots under open apps, recent apps, bouncing |
| `minimize_effect_genie` | Windows flow into the Dock |
| `panel_pos`, `panel_at`, `panel_hide` | Where the taskbar or panel is, and when it hides |
| `finder_bar` | The bar with menus along the top, in any look |
| `island`, `island_notch` | The Dynamic Island, floating or as a notch |
| `menubar_background`, `bar_hide` | A backing for the top bar, and whether it hides: 0 never, 1 under windows, 2 always |
| `battery_percent`, `clock_seconds`, `clock_date` | What the bar shows |
| `plasma_floating`, `plasma_opacity`, `plasma_labels`, `plasma_height` | The Plasma panel |
| `gnome_dash`, `gnome_buttons`, `gnome_hot_corner`, `gnome_center_clock` | The GNOME top bar and windows |
| `w10_search`, `w10_transparent`, `w10_accent_bar`, `w10_labels`, `w10_ribbon` | The Windows 10 and 11 taskbar and File Explorer |
| `w7_glass`, `w7_strength`, `w7_labels`, `w7_small` | The Windows 7 glass and taskbar |
| `cin_labels`, `cin_height`, `mate_bottom` | The Cinnamon and MATE panels |
| `wobbly`, `wobble` | Windows that bend like jelly |
| `hide_desktop_icons` | An empty desktop |
| `icons` | Your own icons, by app |

## Six themes made with it

They are in **Settings > Themes** and on the Theme Maker's **Start** page. Nothing in them is special; each was made with the settings above.

| Theme | Starts from | What it shows |
|---|---|---|
| Neon Arcade | Tahoe | Strong tinted glass with bright rims, a colored shadow, a notch, wobbly windows |
| Paperback | Sonoma | No glass at all, square corners, a flat Dock sitting on the edge, painted icons |
| Cloud Nine | Windows 11 | A top bar and an island on Windows 11, big round corners, a clear taskbar |
| Moss | Plasma | One hue used everywhere, a tall floating panel |
| Blueprint | Ventura | Thin lines and no shadows, window buttons in one color, the Dock on the left |
| Espresso | Windows 7 | Windows 7 glass in another color, in light and dark |

## Share it

**Save and share** writes one `.sstheme` file to your Downloads folder, with your pictures inside if it has any. Send it to anyone. They open it with **Open a theme file…** on the same page, or put it in the `themes` folder.

A theme file holds settings and pictures, and nothing else. It can't run code, open files, use the network or see who you are, and SimpleOS drops anything in it that it doesn't know or that is out of range. So a theme from a stranger can be ugly, but it can't be dangerous.

## For the curious

The file is plain JSON. A value can be one thing, or a pair for light and dark:

```json
{
  "name": "My Theme",
  "author": "You",
  "based_on": "Tahoe",
  "wallpaper": "scene:silk",
  "look": {
    "accent": ["#d9228f", "#ff3fae"],
    "win_r": 30,
    "glass_dock": { "color": "#1c0838", "alpha": 0.34, "rim": 1.7 }
  },
  "choices": { "island": true, "island_notch": true }
}
```

Only what differs from the look you started with is written down, so a theme keeps improving when that look does.

Want something that moves or shows information? That is a mod or a plugin. See *Make a taskbar or Dock* and *Make a plugin*.
