# What mods can't do

Mods come from strangers, so Simple Shell treats every one as if it might be hostile.

## Mods

A mod's script can only describe a picture. It has no commands for anything else, and there is no permission that adds any.

| A mod can't | Because |
|---|---|
| See your name, picture, apps, window titles or files | It places them by number. The shell fills them in after the script has finished |
| See what you type | Keys are never sent to a mod |
| Use the internet | No such command exists |
| Read or write files | Only pictures inside its own folder can be drawn, and only by name |
| Start programs or change settings | Buttons can only open Simple Shell's own panels |
| Freeze or crash the shell | It runs on its own thread, and a slow frame is thrown away |
| Lock you out | Any key leaves the lock screen, and right-click always offers to turn the mod off |
| Fake a password box | Nothing typed can reach it, and Simple Shell never asks for a password |

A script does see the time, light or dark mode, the pointer while it is over the mod, how many apps are shown and whether each is open, CPU, memory, battery, volume and whether you are online. It has nowhere to send any of it.

## Plugins

Plugins run in the same kind of sandbox: no files, no programs, no internet. Each extra ability is a permission that you see first.

- **Links** open only when you click the plugin's own menu, and only web addresses.
- **Copying** also needs your click.
- **Search** text is shown only to plugins with that permission, and those can't open links.

## Installing

Only `mod.json`, `main.rhai` and pictures are taken out of a mod's zip, and only `plugin.json` and `main.rhai` out of a plugin's. Programs, shortcuts and anything else are ignored.

A mod or plugin is always a `.zip` that you add in Settings. **If someone sends you an `.exe`, `.msi`, `.bat` or `.dmg` and calls it a mod, it isn't one. Don't open it.**
