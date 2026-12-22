# Drawing reference

Positions and sizes are in points. Later drawings cover earlier ones.

## Shapes

| Command | Draws |
|---|---|
| `rect(x, y, w, h, color)` | A box |
| `round(x, y, w, h, corner, color)` | A box with round corners |
| `gradient(x, y, w, h, corner, top, bottom)` | A box that fades from one color to another |
| `outline(x, y, w, h, corner, width, color)` | Just the edge of a box |
| `shadow(x, y, w, h, corner, blur, color)` | A soft shadow or glow |
| `glass(x, y, w, h, corner, color)` | See-through glass over the wallpaper. Bends in Liquid Glass looks |
| `circle(x, y, radius, color)` | A filled circle around x, y |
| `ring(x, y, radius, width, color)` | A circle's edge |
| `arc(x, y, radius, from, to, width, color)` | Part of a ring, in degrees. 0 is at the top |
| `line(x1, y1, x2, y2, width, color)` | A line |

## Text and pictures

| Command | Draws |
|---|---|
| `text(x, y, w, h, text, size, weight, align, color)` | One line, centered in height. `align` is `left`, `center` or `right`. `weight` is 200 to 900 |
| `symbol(name, x, y, size, color)` | A line icon around x, y, such as `wifi`, `search`, `battery`, `bell` or `moon` |
| `image(file, x, y, w, h, opacity)` | A picture from your mod's folder. Opacity is 0 to 1 |

## Filled in by the shell

| Command | Draws |
|---|---|
| `app(i, x, y, size)` | The icon of item i |
| `app_name(i, x, y, w, h, size, align, color)` | The name of item i |
| `user_name(x, y, w, h, size, align, color)` | The person's name |
| `avatar(x, y, size)` | The person's picture |
| `wallpaper(blurred, darken)` | The wallpaper, over the whole area. Lock screens only |

## Colors

| Written as | Means |
|---|---|
| `"#ff8800"` | A fixed color |
| `"#ff880080"` | The same, half see-through |
| `"white/50"` | Any color at 50% |
| `"accent"`, `"text"`, `"text2"` | The theme's own accent, text and lighter text |
| `"panel"`, `"window"` | The theme's taskbar and window color |
| `"white"`, `"black"`, `"clear"` | As they sound |

Bright magenta means the color name was not understood.

## Helpers

| Command | Gives |
|---|---|
| `ease(name, target, speed)` | A value that glides to `target`. Speed 5 is slow, 20 is quick |
| `clock()` | The time as text, 12 or 24 hour as the person prefers |
| `now()` | `hour`, `minute`, `second`, `day`, `month`, `year`, `weekday`, `day_name`, `month_name` |
| `time()` | Seconds since the mod started, for steady movement |
| `text_width(text, size, weight)` | How wide some text will be |

## Limits

| Limit | Amount |
|---|---|
| Drawings in one frame | 2,500 |
| Time for one frame | 0.12 seconds |
| Buttons | 200 |
| Script size | 256 KB |
