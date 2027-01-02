# Make things for SimpleOS

There are two kinds of add-on. Both are a folder with two small text files, so any text editor will do. For a program with a window of its own, see **Make an app**.

| Kind | What it can do | Where to turn it on |
|---|---|---|
| Mod | Redraw the taskbar or Dock, redraw the lock screen, change every color and size, bring a wallpaper | Settings > Mods |
| Plugin | Put something in the menu bar or panel, show a widget, send a notification | Settings > Plugins |

## Your first mod, in two minutes

1. Open **Settings > Mods** and press **New Mod**. A folder called `my-mod` opens.
2. Turn on **My Mod** in the list. The taskbar changes at once.
3. Open `main.rhai` in a text editor. Find `let size = 40;` and make it `56`.
4. Save, then press **Reload** in Settings > Mods.

That is the whole loop: edit, save, reload.

## What is in the folder

| File | What it is for |
|---|---|
| `mod.json` | The name, the author, and which parts the mod changes |
| `main.rhai` | The script that draws. Only needed for a taskbar or lock screen |
| Pictures | Up to 40 `.png`, `.jpg` or `.webp` files, 8 MB each |

## If something goes wrong

You can't break the shell with a mod. A script that fails is switched off and the normal taskbar comes back, with the reason shown in red under the mod's name. Right-clicking an empty part of any taskbar always offers **Turn Off This Mod**.

## The script language

Scripts are written in Rhai, which looks a lot like JavaScript. This is most of what you need:

```rhai
let size = 40;                       // a value you can change
let name = `Size is ${size}`;        // text with a value in it
if size > 30 { size = 30; } else { size += 1; }
for i in 0..5 { circle(i * 20, 10, 4, "accent"); }

fn dot(x) { circle(x, 10, 4, "white"); }   // your own command
dot(120);
```

Division between two whole numbers drops the remainder, so write `c.w / 2.0` when you want halves.
