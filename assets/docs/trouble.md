# Fix problems

## My mod shows a red message

That is the reason it isn't running. Common ones:

| Message | What to do |
|---|---|
| The folder must be named … | Rename the folder to match `id` in `mod.json` |
| main.rhai needs fn taskbar(c) | Add the function, or remove `taskbar` from `mod.json` |
| theme has no setting called … | Check the spelling in **Make a theme** |
| took too long to draw | Draw less, or shorten a loop |
| Function not found | A command is misspelled, or is missing a value. Compare it with the **Drawing reference** |

Lines and columns in a message are places in `main.rhai`.

## Nothing changes when I save

Press **Reload** in Settings. Files are read again only then.

## Everything is bright magenta

A color wasn't understood. Colors need quotes and a `#`, as in `"#ff8800"`.

## Things are in the wrong place

`x` and `y` mean the top left corner for boxes and text, but the center for circles, rings, arcs and symbols.

## I can't reach Settings any more

- Right-click an empty part of the taskbar and choose **Turn Off This Mod**.
- Or open search and type **Settings**.
- On Windows, **Ctrl + Alt + Shift + F12** closes Simple Shell and brings the normal desktop back.
- Start it with `simple-shell --safe` to leave every mod off for that session.

## Simple Shell feels slow

Open `slow.log` in the settings folder (`%APPDATA%\SimpleShell` on Windows, `~/Library/Application Support/SimpleShell` on a Mac). Each line is a moment when drawing was held up, and by what. Include it when you report a problem. It holds only times and the names of parts of the shell.
