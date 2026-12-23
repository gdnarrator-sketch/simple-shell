<p align="center"><img src="docs/images/hero.svg" width="100%" alt="Simple Shell. One desktop, any look. An animated desktop that changes between Golden Gate, Windows 7, GNOME, Windows 11, KDE Plasma and Windows 10."></p>

<p align="center">
<a href="../../releases/latest/download/simple-shell-windows.zip"><img src="docs/images/get-windows.svg" width="270" alt="Download for Windows"></a>
&nbsp;
<a href="../../releases/latest/download/simple-shell-macos.zip"><img src="docs/images/get-macos.svg" width="270" alt="Download for Mac"></a>
&nbsp;
<a href="https://discord.gg/QBcNkQenZs"><img src="docs/images/discord.svg" width="270" alt="Join the Discord"></a>
</p>

<p align="center">
<a href="docs/GUIDE.md">Guide</a> &nbsp;·&nbsp;
<a href="assets/docs/start.md">Make a mod</a> &nbsp;·&nbsp;
<a href="CHANGELOG.md">What's new</a> &nbsp;·&nbsp;
<a href="https://discord.gg/QBcNkQenZs">Discord</a> &nbsp;·&nbsp;
<a href="../../issues/new/choose">Report a problem</a>
</p>



https://github.com/user-attachments/assets/d0e2125a-74fd-486f-b6f4-aebdb19da4b4



A desktop shell that makes Windows or macOS look and work like the system you'd rather have.
Written entirely in Rust. No web views, no code injected into other programs. It runs without administrator rights; the few performance switches that need them ask each time.

<p align="center">
<img src="docs/images/card-looks.svg" width="49%" alt="Thirteen looks. Each brings its own file manager, Settings, launcher, menus, icons and lock screen.">
<img src="docs/images/card-custom.svg" width="49%" alt="Customize anything. Corners, glass, blur, shadows, sizes and colors, on any look.">
<img src="docs/images/card-mods.svg" width="49%" alt="Mods and plugins. Redraw the taskbar, Dock and lock screen. Add menu bar items and widgets.">
<img src="docs/images/card-safe.svg" width="49%" alt="Mods are safe to try. They can only draw. They never see your files, apps or name, or use the internet.">
</p>

## The looks

Golden Gate, Tahoe, Sequoia, Sonoma, Ventura, KDE Plasma, GNOME, Cinnamon, MATE, Windows 11, Windows 10 and Windows 7. Or **Default**: Windows' own desktop, with Simple Shell's settings added.

| | |
|:---:|:---:|
| ![Golden Gate with Control Center and notifications](docs/images/goldengate-light-panels.jpg)<br>**Golden Gate** | ![Windows 7 with Aero glass](docs/images/win7-light-finder.jpg)<br>**Windows 7** |
| ![KDE Plasma, dark](docs/images/plasma-dark-finder.jpg)<br>**KDE Plasma** | ![Windows 10 action center](docs/images/win10-light-panels.jpg)<br>**Windows 10** |
| ![Windows 11 style file manager](docs/images/win11-light-finder.jpg)<br>**Windows 11, on a Mac** | ![GNOME with the built-in documentation](docs/images/gnome-dark-docs.jpg)<br>**GNOME** |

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

## Faster games, on your terms

**Settings > Performance** gathers the Windows switches that players look for: Nagle's algorithm, network throttling, Game Mode, background recording, sharing updates with strangers' PCs, and more. Each says what it does, none is hidden, and one button puts everything back. How much they help depends on your PC and your game, so there are no made-up numbers here.

**Lite mode** and **live wallpapers** are there too: the first for older computers, the second for the others.

## Apps of its own

**Terminal** and **Maps** come with the shell and wear its look, and every file manager opens and makes archives. **Simple Shell Defender** works beside Windows' own antivirus, and apps you open can't change Windows without your yes.

## Wayfarer, the browser

[Wayfarer](https://github.com/gdnarrator-sketch/wayfarer) comes with the shell and follows its look. Bookmarks and history come over from Chrome, Firefox and others.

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
