<p align="center"><img src="docs/images/banner.png" alt="Simple Shell: one desktop, any look"></p>

<p align="center"><b>A desktop shell that makes Windows or macOS look and work like the system you'd rather have.</b><br>
Written entirely in Rust. No web views, no code injected into other programs, no administrator rights.</p>

<p align="center">
<a href="../../releases/latest">Download</a> ·
<a href="docs/GUIDE.md">Guide</a> ·
<a href="assets/docs/start.md">Make a mod</a> ·
<a href="../../issues/new/choose">Report a problem</a>
</p>

## Ten looks

Golden Gate, Tahoe, Sequoia, Sonoma, Ventura, KDE Plasma, GNOME, Windows 10, Windows 7, and Windows 11 on a Mac.
Each one brings its own file manager, Settings, launcher, menus, icons, lock screen and setup.

| | |
|---|---|
| ![Golden Gate with Control Center and notifications](docs/images/goldengate-light-panels.jpg) | ![Windows 7 with Aero glass](docs/images/win7-light-finder.jpg) |
| ![KDE Plasma, dark](docs/images/plasma-dark-finder.jpg) | ![Windows 10 action center](docs/images/win10-light-panels.jpg) |
| ![Windows 11 style file manager](docs/images/win11-light-finder.jpg) | ![GNOME with the built-in documentation](docs/images/gnome-dark-docs.jpg) |

## Get it

**Windows 10 (2004 or later) and 11**

1. Download `simple-shell-windows.zip` from [Releases](../../releases/latest) and extract it.
2. Run `simple-shell.exe`. Windows may warn that it doesn't know the publisher: **More info > Run anyway**.
3. Pick a look. To leave, choose **Quit Simple Shell** in the logo menu, or press **Ctrl+Alt+Shift+F12**.

**macOS 11 or later (new, please test)**

1. Download `simple-shell-macos.zip`, open it, and move Simple Shell to Applications.
2. Open it once. macOS will refuse, because the app isn't signed with a paid Apple account.
3. Go to **System Settings > Privacy & Security**, scroll down, and press **Open Anyway**.
4. Allow Accessibility when asked. To leave, choose **Quit Simple Shell**, or press **Control+Option+Shift+F12**.

Quitting puts back your taskbar or Dock, wallpaper and other settings.

## Make it yours

![A taskbar mod and the Mods page](docs/images/tahoe-dark-mods.jpg)

- **Customize** changes corners, glass, blur, shadows, sizes and colors on any look.
- **Mods** redraw the taskbar or Dock, the lock screen, and the whole theme.
- **Plugins** add menu bar items, widgets and search answers.

The full documentation is inside the app, in **Settings > Mods** and **Settings > Plugins**.

### Mods are safe to try

A mod can only draw. It never sees your name, files, apps, window titles or what you type, and it has no way to use the internet.
[How that works](assets/docs/safety.md).

## Build it

```
cargo build --release
cargo test --release
```

`cargo run --release --bin preview -- out 2` renders every look to pictures on any system. See the [guide](docs/GUIDE.md) for the source layout.

## Credits

Inter and Dancing Script (SIL OFL), Lucide icons (ISC); licenses are in `assets/`. Wallpapers and app icons are original.
Not affiliated with Apple, Microsoft, KDE or GNOME. None of their artwork, logos, fonts or sounds are included.

Released under the [MIT License](LICENSE).
