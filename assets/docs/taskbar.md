# Make a taskbar or Dock

Your script gets a strip of the screen and draws whatever it likes there: any shape, any size, any edge.

## Ask for the space

```json
{
  "id": "my-bar",
  "name": "My Bar",
  "fps": 2,
  "taskbar": { "edge": "bottom", "size": 56, "room": 30 }
}
```

| Setting | What it means |
|---|---|
| `edge` | `bottom`, `top`, `left` or `right` |
| `size` | Space kept free of windows, 16 to 240 |
| `room` | Extra room to draw over windows, for things that pop out. 0 to 240 |
| `fps` | How often to redraw when nothing moves, 0.2 to 60. Low is kind to batteries |

The strip runs the full length of its edge. The top left corner is 0, 0 and its size is `c.w` by `c.h`.

## The smallest useful taskbar

```rhai
fn taskbar(c) {
    rect(0, 0, c.w, c.h, "panel/80");
    for i in 0..c.items.len() {
        let x = 10 + i * 48;
        let over = app_button(i, x, 0, 48, c.h);   // makes it clickable
        if over { round(x, 4, 48, c.h - 8, 8, "text/12"); }
        app(i, x + 6, c.h / 2 - 18, 36);           // draws the icon
        if c.items[i].open { rect(x + 14, c.h - 3, 20, 3, "accent"); }
    }
    button(c.w - 90, 0, 90, c.h, "clock");
    text(c.w - 90, 0, 80, c.h, clock(), 14, 600, "right", "text");
}
```

## What you are told

| Value | Meaning |
|---|---|
| `c.w`, `c.h` | Size of your strip |
| `c.dark` | True in dark mode |
| `c.inside`, `c.mouse_x`, `c.mouse_y` | The pointer, while it is over your strip |
| `c.cpu`, `c.memory`, `c.volume` | 0 to 100 |
| `c.battery` | 0 to 100, or -1 without a battery |
| `c.online` | True when connected |
| `c.items` | Pinned and running apps, in order |

Each item has `open`, `active` and `divider`. You are never told which app it is: you draw item number 3, and the shell puts the right icon there.

## Buttons

`app_button(i, x, y, w, h)` opens, shows or hides an app, and its right-click menu works by itself. `button(x, y, w, h, action)` does one of these:

| Action | What it does |
|---|---|
| `start` | Opens the launcher |
| `search` | Opens search |
| `tray` | Opens the control or tray panel |
| `clock` | Opens the calendar and notifications |
| `overview` | Shows all windows |
| `desktop` | Shows the desktop |
| `files` | Opens the file manager |
| `settings` | Opens Settings |
| `monitor` | Opens System Monitor |
| `power` | Opens the power menu |

Both answer true while the pointer is over them.

## Movement

`ease(name, target, speed)` glides to a new value and redraws until it gets there.

```rhai
fn taskbar(c) {
    for i in 0..c.items.len() {
        let x = 20 + i * 60;
        let over = app_button(i, x, 0, 60, c.h);
        let grow = ease(`grow${i}`, if over { 14.0 } else { 0.0 }, 14);
        app(i, x + 8 - grow / 2, c.h - 52 - grow, 44 + grow);
    }
}
```

## Good to know

- In the Mac and GNOME looks the top bar stays, and your taskbar takes the Dock's place.
- If two mods draw a taskbar, the one turned on last is used.
- Draw a `start` button and a `tray` button, or people can't reach those with the mouse.
