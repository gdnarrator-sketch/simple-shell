# Guide

The details behind the [README](../README.md). Everything here is about Windows unless it says otherwise.

## Run

Run `Simple-Shell-Setup.exe`. It puts SimpleOS into `%LOCALAPPDATA%\Programs\SimpleOS`, adds it to
the Start menu, and leaves a shortcut on your desktop. No administrator rights are needed. After that the
downloaded file can go. The `.zip` holds the same program without that step.

The first run covers the screen in white or black, matching Windows' light or
dark mode, and walks through setup. Picking a style restyles setup itself. Skip setup is on the first
page. Styles can be changed later in Settings > Themes.

| Do this | How |
|---|---|
| Quit and restore Windows | logo menu > Quit SimpleOS; in bottom-panel styles, right-click the panel |
| Emergency exit, even if the shell is stuck | Ctrl+Alt+Shift+F12 |
| Undo everything by hand | `simple-shell.exe --restore` |
| Start with Windows | System Settings > General > Open at login |
| Get the Windows taskbar back | Finder menu > Services > Show Windows Taskbar (again to replace it); in other looks, right-click the panel |

While running it hides the taskbar, reserves space for the bar and Dock, sets the wallpaper and
follows light/dark mode. The original values are saved to `%APPDATA%\SimpleShell\restore.json`
before anything changes, and put back on quit. The one exception is the Classic menus in File Explorer
switch: turn it off in Settings if you want Windows 11's own menu back. A small guard process restarts the shell if it
crashes or hangs, and gives the desktop back after three failures in a minute.

## Shortcuts

Ctrl+Shift+Esc: System Monitor (Task Manager is still on Ctrl+Alt+Del). Win: Spotlight in the glass looks (Ctrl+1 in it shows every app), the launcher in the others. Win+Space: Spotlight. Win+Tab: Mission Control. Alt+Tab: app switcher.
In Finder: Space = Quick Look, F2/Enter = rename, Del = Trash, Ctrl+1/2/3 = views, Ctrl+Shift+N = new folder.
Turn the global keys off under System Settings > Keyboard.

With Settings > Desktop & Dock (or Taskbar) > "Windows key shortcuts" on, Win+A, N, S, Q, E, I, X, D, M and Win+arrows open SimpleOS's panels, and
the volume keys show its volume display. Win+L, Ctrl+Alt+Del and everything else stay Windows' own.

## Windows

- **Stage Manager** (Window menu, Control Center or Settings > Desktop & Dock > Windows & Hot Corners) leaves the middle of the screen to the app you use. The others wait at the side opposite the Dock. Click one to swap; Shift+click keeps both in the middle. Windows you minimized yourself stay minimized
- **Hot corners** are off until you choose something for a corner. They do nothing while a mouse button is held or a game fills the screen
- **Snap zones**: hold Shift while you drag any window. Choose the layout in the same page of Settings
- **Win + arrows**: left and right for halves, then up or down for quarters. Up fills the screen, down minimizes
- **Window sets** save which windows are open and where. Opening a set starts the apps that aren't running. What is inside of an app, such as its documents or tabs, is up to the app
- **Dock folders**: drag an app onto another one, wait until it gives way, and let go. Click the name to change it

## Screenshots and recordings

**Print Screen** or **Win+Shift+S**. Drag over a part of the screen, or choose a window or the whole screen in the bar below. The picture is saved in Pictures > Screenshots and copied. Click the small picture in the corner to draw on it: pen, marker, arrow, box, oval, text, blocks, crop. The result is saved beside the original, which stays as it was. **Copy Text** reads the words with Windows' own reader; nothing leaves your PC.

Recordings are MP4 files in Videos > Screen Recordings, without sound. End one with Stop or with the same keys. Editions of Windows without media features need Microsoft's free Media Feature Pack.

## Clipboard history

**Win+V**, once you have turned it on. Type to search, Enter to paste, and pin what should stay when you clear the list. It is kept in memory only, so it is gone when SimpleOS closes. What password managers mark as private is never kept.

## Several desktops

Win+Ctrl+D makes a desktop, Win+Ctrl+Left and Right go to the one beside it, Win+Ctrl+F4 takes it away and moves its windows over. Win+Tab shows them all along the top: drag a window onto one, or press the plus. In the Dock, right-click an app > Options > Assign To keeps it on one desktop or on all of them.

Windows on other desktops are hidden, not closed. If SimpleOS is ever stopped in the middle, they come back when it starts again, or when you leave it. Turn desktops off in Settings > Windows & Hot Corners.

## Focus, Screen Time and Shortcuts

- **Settings > Focus**: each kind lets through whom you choose, can come at a time or while an app is in front, and can switch to dark. The moon in the bar changes it
- **Settings > Screen Time** is off until you turn it on. It writes down how long each app was in front, for 30 days, in `%APPDATA%\SimpleShell\time.json`, and nowhere else
- **Shortcuts** runs its steps from top to bottom: open something, set the volume, start a Focus, say a sentence. One can run by a click, with Ctrl+Alt and a key, at a time, when you sign in, or when an app opens
- **Settings > Keyboard > Text Replacement**: type the short word and a space. SimpleOS looks only at the last few letters, never saves them, and doesn't look at all while the list is empty

## Simple Drop

Open it from the Apps panel, or choose Share > Simple Drop in Finder. Everybody who has it open and may be seen shows up; click one to hand over your files. Your PC is hidden until you change **Who can see this PC**, and Windows may ask then whether other devices may reach it: allow private networks only.

Between two PCs everything is locked with keys made for that one time, and both show four digits. If the digits differ, press Decline. Files go into Downloads, never replace anything, and are marked as coming from elsewhere, so they are checked before they run.

For a phone, click the phone in the window. The page behind the code is a plain web page in your own network, so use it only in a Wi-Fi you trust. It ends when you close the code.

## Zoom and colors

Win and + makes the screen larger around the pointer, Win and - smaller, Win and 0 goes back. Color filters, contrast and transparency are in Settings > Accessibility.

## Performance

Settings > Performance (in Default: the SimpleOS tray icon > Performance). Each switch changes one Windows setting and
shows what that setting is now. The first time one is changed, its old value is noted in `%APPDATA%\SimpleShell\tweaks.json`;
"Put everything back" uses that. Quitting SimpleOS does not undo them, because they are your settings. Switches that say
"Asks for approval" need an administrator; a few count only after a restart.

Not offered: turning off Windows Defender, memory integrity or security updates.

## Default

The Default look leaves the taskbar, Start menu and wallpaper alone. SimpleOS is then an icon in the tray, with the
Performance page, Wayfarer, updates and all other looks a click away.

## Each look is its own system

The Mac looks have Finder, the menu bar and System Settings. The others don't: Windows 10 has a
ribbon File Explorer, Settings and the action center; Windows 7 has Aero windows and Control Panel;
Plasma has a Dolphin-style file manager and System Settings; GNOME has its Files, Settings and quick
settings. Icons, menus, dialogs, tray and clock panels follow the same rule.

## Startup and lock screens

Settings > Lock Screen. With "Open SimpleOS when I sign in" on, a startup screen and a lock
screen in the current look appear right after Windows signs you in. The lock page has no password
box, because Windows has already checked yours; Lock in the menus always uses Windows' real lock.

- "Start before other apps" adds a sign-in task and asks for administrator approval. The shell
  itself still runs with ordinary rights.
- "Use my wallpaper there" changes the picture on Windows' own lock screen, which is what you see
  before signing in. The old picture is kept and comes back when you turn this off or run `--restore`.
- The boot logo before Windows starts can't be changed safely. It belongs to the firmware and the
  signed Windows boot loader; replacing them breaks Secure Boot, BitLocker and some anti-cheat.

## Updates

Settings > Software Update.

- **SimpleOS** reads the latest release of the GitHub repository named there. It installs only
  when you press Update Now, only over HTTPS, and only if the file matches GitHub's SHA-256. If the
  new version keeps crashing, the old one is put back.
- **Windows** lists and installs updates through Microsoft's Windows Update service, with a progress
  screen in the current look. Installing asks for administrator approval. Updates that need a license
  agreement or a choice are left to Windows Settings. Windows' own updating stays on, and the screen
  Windows shows while restarting is still its own.

To publish an update: raise `version` in `Cargo.toml`, add a section to `CHANGELOG.md`, then press
Actions > Release > Run workflow on GitHub.

If a new version closes twice right after an update, SimpleOS puts the one before back in place, tells you, and doesn't offer that version again by itself.

## SimpleOS Defender

Settings > Security (in the Windows looks: Update & Security > SimpleOS Defender). It works beside the antivirus Windows
has and asks it too; it never turns it off, and it doesn't replace it.

- New files in Downloads, on the desktop, in the temporary folder and in start-up are looked at once they are complete.
  Programs are looked at before SimpleOS opens them, and once when they start by other means.
- What raises a question: a name that hides what the file is, commands that delete backups or switch protection off, programs
  that collect passwords and have a place to send them, code that goes into other programs. Unsigned, new or rare never do.
- Only what is certain goes to quarantine by itself: your antivirus knows it, or ten or more engines on VirusTotal do.
  Everything else is your choice. Quarantine is `%APPDATA%\SimpleShell\quarantine`, scrambled so that nothing there can run.
- **Check Apps** goes through installed programs. A signed program carries its maker's fingerprint of it, so later changes show.
  Repair removes a part that was added and counts only if that fingerprint fits again; otherwise the one changed file is put away
  and you repair the app from Settings > Apps. Its settings and saved data aren't touched either way.
- Modded games and patched programs were changed on purpose. Choose Keep, and they aren't asked about again.

It has no driver, so a program that is already running can act before it is noticed. Keep Windows' antivirus on, and keep backups.

### Opened apps

Apps you open from SimpleOS get your everyday rights and nothing more: no administrator rights, and no power to shut the PC down or change its clock. They can still use your files and their own settings, so everyday apps work as always. There is no cost while they run.

When an app asks for administrator rights, SimpleOS asks you first: **Are you SURE you trust this?** It names who signed the app. If you open it, SimpleOS compares Windows before and after, and tells you when a service, a driver or a web address redirection was added.

Left exactly as they were: Windows' own programs, Store apps (Windows keeps those apart itself), command lines, game launchers, and games with an anti-cheat driver. Apps opened from outside SimpleOS, and documents that open in an app, start the way Windows starts them. The switch is in **Settings > Security**.

## iSender

Open it from the Dock, the apps list or **Settings > Simple Account**. Type what you'd like to be called; that's the account. The number behind your name is worked out from your key, so nobody else can have it. Give friends the name with its number, or your code from iSender's settings.

**What stays private.** Messages are locked on your PC with NIP-44 encryption and put into a second envelope that doesn't say who sent it (NIP-59). The relays pass envelopes on and keep them for a while, so people who were away still get them. They can't read them. Like every website, a relay sees the internet address you connect from.

**What it can't do.** There is no forward secrecy: somebody who gets hold of your key can read old messages. Whoever has your backup codes or key has your account, and nobody can reset it. Relays may forget things after a time. What you write in the community is public. There are no calls yet.

**Younger people.** iSender is for people of 13 and older. Your birthday stays on your PC. If you are under 18, you can't be found by name, pictures from strangers are covered, and messages that aren't okay for your age are hidden until you decide. That happens on your PC; nothing is sent anywhere to be judged. The word lists are in English, and no filter catches everything. If somebody makes you uncomfortable, tell an adult you trust. In the US, the [CyberTipline](https://report.cybertip.org) helps too.

**The community** can be read without an account. It belongs to this project. Its owner is named in `community.json`, appoints administrators and the team, and they can remove messages, mute and ban there. They can't read private messages; a report shows them only what was reported.

## Simple account

The same account as iSender's. **Settings > Simple Account > Same look and settings everywhere** keeps your settings alike on all your PCs. They are locked with your key before they leave. Pictures, icons, themes, mods and everything about safety and Windows stay on each PC.

## Theme Maker

**Settings > Themes > Make a Theme**. Start from any look and change what you like; the picture beside it follows. **Share** writes a `.sstheme` file with your icons and wallpapers in it. A theme can't run anything or see anything. The whole list of what can be changed is in [`assets/docs/theme-maker.md`](../assets/docs/theme-maker.md).

## Theme Store

Themes, wallpapers and live wallpapers by other people, in one window. Getting them takes no account; sharing takes an iSender account. **Everything is looked at by somebody of our team before anybody else can see it**, and what you get is compared with the fingerprint they signed. Files travel over iSender's own relay and not over the public ones. Themes are settings and pictures, wallpapers are written again as plain pictures on your PC, and videos are played by Windows' own player. Pictures and videos lose their place, date and camera before they leave your PC.

Themes can have 8 MB, wallpapers 16 MB and videos 24 MB.

## Disk Map and cleaning up

Disk Map reads file names and sizes, nothing else. **Clean Up** removes caches and leftovers that apps make again by themselves, never your files, passwords or history. What needs Windows' permission carries a shield.

## Leaving

**Settings > General > Transfer or Reset**, or Windows' own list of installed apps. Your taskbar, sounds, wallpaper and every switch go back to how they were.

## Terminal

Open it from the apps list, or with **Open Terminal Here** on the desktop and in the file manager. **Ctrl+Shift+T** opens a tab, **Ctrl+Shift+C** and **Ctrl+Shift+V** copy and paste. The arrow beside the tabs chooses between PowerShell, Command Prompt, Linux (WSL) and Git Bash, whichever you have.

## Maps

Type a place and press Enter. **Directions** finds a way by car, on foot or by bike. Maps asks these services, and only for what you look at: OpenFreeMap for the map, OpenStreetMap's Nominatim for search, and FOSSGIS for directions. No account, and nothing about you is sent. Parts of the map you have seen are kept for a month, so they open without internet.

## Archives

Double-click a ZIP, 7z, RAR, TAR, GZ, XZ, BZ2, ZST, CAB or ISO file to extract it beside itself. Right-click files to compress them to a ZIP.

## Silent mode

**Settings > Focus > Silent mode** switches on Windows' Do Not Disturb, mutes the sound of notifications, and sends away pop-ups that background apps put in a corner by themselves. Music, games and calls stay audible. Notifications still collect in the background. A ping that an app plays itself, such as a chat app's, is part of that app's own sound and stays.

## Experimental builds

Settings > Software Update > Get experimental builds. They are published as pre-releases on GitHub and offered only to those who
turned this on. Turning it off offers the finished version, and settings it doesn't know are left out.

## Menus

Classic Windows menus are redrawn in the current style while Windows keeps handling the clicks and
keys. Windows 11's newer right-click menu, and menus drawn by browsers, Electron and Store apps, are
not classic menus and stay as they are. Settings > Themes has a switch that makes File Explorer use
classic menus, which can then be redrawn.

## Wallpapers

**Dynamic Wallpapers** are art and change with light and dark mode; Big Sur and everything after it start with one.
**Landscape** has the real places, by day and by night, and is what Catalina and everything before it start with.

Your own can be HEIC, JPEG, PNG, WebP and more. A HEIC holding several pictures uses its main one in light mode and its
darkest in dark mode; it does not follow the time of day.

**Live wallpapers** are drawn by the graphics card and stop while an app covers the screen, a game runs, or the
PC is on battery. Three of them are mostly black, for OLED screens. **Add Video** takes an MP4 or MOV; H.264
works on every PC. Windows N editions need Microsoft's free Media Feature Pack for videos. On a Mac, live
wallpapers aren't there yet.

## Widgets

Right-click the desktop and choose **Widgets**. Drag them where you like, right-click one to take it away.
The weather comes from [Open-Meteo](https://open-meteo.com), and only for the city you pick.

## Mods, plugins and customizing

- **Settings > Customize**: corners, glass, blur, shadows, sizes and nine colors, on top of any look.
- **Settings > Mods**: themes, taskbars and lock screens by other people.
- **Settings > Plugins**: menu bar items, widgets and search answers.

The documentation opens from both panes inside the shell. The same pages are in
[`assets/docs`](../assets/docs). Start with [Make things for SimpleOS](../assets/docs/start.md),
read how to [make an app](../assets/docs/apps.md) of your own, or [what mods can't do](../assets/docs/safety.md).

## If it feels slow

`%APPDATA%\SimpleShell\slow.log` lists each moment drawing was held up for more than 50 ms, and
which part did it. It is started afresh each run and holds no file names, titles or typed text.

## Build on Windows

    cargo build --release

The exe is `target\release\simple-shell.exe`. `cargo test` drives the real Finder view against scratch
folders. `cargo run --release --bin preview -- out 2` renders every theme to PNG on any OS.

## Layout

- `src/gfx.rs` renderer: continuous corners, text, shadows, glass with edge refraction
- `src/record.rs` compares each frame with the last and repaints only what changed
- `src/win/gpu.rs` the Direct3D shader behind Liquid Glass; `Lens::shade` in `src/gfx.rs` is the same material for the processor
- `src/ui.rs` immediate-mode toolkit; `src/views/` every screen; `src/theme.rs` per-release tokens
- `src/wallpaper.rs`, `src/icons.rs` procedural artwork
- `src/plugins.rs` script host; `src/heic.rs` HEIC decoding
- `src/mods.rs` mod scripts; `src/tweak.rs` every adjustable number and color; `src/docs.rs` the built-in documentation
- `src/win/` Win32 layer: surfaces, window tracking, system state, effects, restore
- `src/sender/` iSender: encryption, relays, conversations, the community, safety; `relay/` our relay
- `src/custom.rs` themes; `src/sound.rs` sounds, made from math; `src/emoji.rs` emoji in the system's colors
- `src/mac/` macOS layer: windows, Accessibility, system state, restore

## On a Mac

| Do this | How |
|---|---|
| Search | Option+Space |
| Launcher | Control+Option+Space |
| Quit and restore the Dock | logo menu > Quit SimpleOS |
| Emergency exit | Control+Option+Shift+F12 |
| Undo everything by hand | `"/Applications/SimpleOS.app/Contents/MacOS/simple-shell" --restore` |

It hides the Mac's Dock while it runs, and in the looks with a taskbar it also slides the menu bar
away. The old settings are saved first and put back on quit. macOS asks before allowing:

- **Accessibility**: moving, minimizing and closing other apps' windows, and showing the front app's menus
- **Automation (System Events)**: dark mode, hiding the menu bar, restart and shut down
- **Screen Recording** (optional): window titles instead of just app names
- **Files and folders**: your desktop icons, and files in the file manager and search

macOS doesn't allow these, so they are Windows only: restyled title bars and right-click menus on
other apps, reading other apps' notifications, what's playing, Bluetooth switches, joining Wi-Fi
networks, and a replacement for the login screen. Mission Control and Command+Tab stay the Mac's own.

## Known limits

- The bar and Dock appear on the primary display only.
- New title bars cover apps with a standard Windows caption. Chromium, Electron, Office and Store
  apps draw their own and are left alone, as are apps running as administrator.
- Classic Win32 menus appear in the menu bar. Other apps get a generic set that sends shortcuts.
- Wi-Fi network joining, Bluetooth pairing and similar open the matching Windows Settings page.
- iSender's windows and filters are in English. Its Mac version is new; please test.
- Reading notifications needs access granted in Windows privacy settings, and may be refused to
  an unpackaged app on some builds.

## Credits

Inter and Dancing Script typefaces (SIL OFL) and Lucide icons (ISC); licences are in `assets/`. If you have SF Pro
installed, it is used instead of Inter. Wallpapers and app icons are original. Not affiliated with
Apple, Microsoft, KDE or GNOME, and none of their artwork, logos, fonts or sounds are included.
