# Make a theme

A theme is a `mod.json` with a `theme` part. There is no script.

## The easy way

1. Open **Settings > Customize** and move things until you like them.
2. Press **Save…** next to **Save as a theme mod**.
3. Open the new `my-theme` folder, put your name in `mod.json`, and share it.

## By hand

```json
{
  "id": "midnight-mint",
  "name": "Midnight Mint",
  "author": "You",
  "version": "1.0",
  "description": "Dark green glass.",
  "theme": {
    "window_radius": 18,
    "glass": 0.7,
    "accent": "#2fd6a3",
    "light": { "window": "#f4fffb" },
    "dark": { "window": "#0d1a17", "text": "#e6fff7" }
  },
  "wallpaper": "background.jpg"
}
```

- `id` must match the folder's name and use only a-z, 0-9 and dashes.
- Anything inside `light` or `dark` is used in that mode only.
- `wallpaper` is optional. It names a picture in the same folder.
- Colors are `#rrggbb`, or `#rrggbbaa` to make them see-through.

## Sizes and glass

| Setting | Range | What it changes |
|---|---|---|
| `window_radius` | 0 to 40 | Corners of windows |
| `menu_radius` | 0 to 24 | Corners of menus |
| `panel_radius` | 0 to 40 | Corners of pop-up panels |
| `control_radius` | 0 to 24 | Corners of buttons and fields |
| `bar_height` | 20 to 60 | Height of the top bar, in looks that have one |
| `taskbar_height` | 28 to 96 | Height of the taskbar, in looks that have one |
| `glass` | 0 to 1 | How solid panels are. 0 is clear, 1 is solid |
| `blur` | 0 to 120 | Blur behind panels |
| `bend` | 0 to 2 | How much Liquid Glass bends what is behind its edges |
| `shine` | 0 to 2 | Light along the edge of Liquid Glass |
| `saturation` | 0 to 2.5 | Strength of the colors behind panels |
| `shadow` | 0 to 1 | How dark shadows are |
| `shadow_blur` | 0 to 90 | How soft shadows are |
| `dock_padding` | 0 to 24 | Space around Dock icons |

## Colors

| Setting | What it changes |
|---|---|
| `accent` | Selections, switches and main buttons |
| `text` | Text, and the lighter shades made from it |
| `window` | Window background |
| `toolbar` | Toolbars and title bars |
| `sidebar` | Side panels |
| `taskbar` | Taskbar or Dock |
| `topbar` | Bar along the top |
| `menu` | Menus and pop-ups |
| `control` | Buttons |

## Terminal and Maps

A theme can also color the apps that come with Simple Shell. Without these, both follow the look by themselves.

| Setting | What it changes |
|---|---|
| `terminal_background` | Behind the text in Terminal |
| `terminal_text` | Ordinary text in Terminal |
| `terminal_cursor` | Terminal's cursor |
| `map_land` | Land in Maps. Towns and road edges follow it |
| `map_water` | Water |
| `map_park` | Parks and forests |
| `map_road` | Roads |
| `map_building` | Buildings |
| `map_text` | Names on the map |

A theme only hands over these colors. It never learns what you type in Terminal or where you look in Maps.

What someone sets in **Settings > Customize** always wins over a theme, so people can fine-tune yours.
