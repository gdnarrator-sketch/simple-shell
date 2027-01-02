<p align="center"><img src="docs/images/hero.svg" width="100%" alt="Simple Shell. One desktop, any look. An animated desktop that changes between Golden Gate, Windows 7, GNOME, Windows 11, KDE Plasma and Windows 10."></p>

<p align="center">
<a href="../../releases/latest/download/Simple-Shell-Setup.exe"><img src="docs/images/get-windows.svg" width="270" alt="Download for Windows"></a>
&nbsp;
<a href="../../releases/latest"><img src="docs/images/get-macos.svg" width="270" alt="Download for Mac"></a>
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

> **Simple Shell becomes SimpleOS.** 0.75 is the last version of Simple Shell. Its page and downloads stay here, and what you have installed keeps working. [SimpleOS](docs/SIMPLEOS.md) carries on from 0.8, on Windows, with your custom themes, plugins, the Theme Store and `.sse` apps.

https://github.com/user-attachments/assets/6cce951d-0fe4-49f6-904d-2c50f241b42d



A desktop shell that makes Windows or macOS look and work like the system you'd rather have.
Written entirely in Rust. No web views, no code injected into other programs. It runs without administrator rights; the few performance switches that need them ask each time.

<p align="center">
<img src="docs/images/card-looks.svg" width="49%" alt="Twenty-two looks. Each brings its own file manager, Settings, launcher, menus, icons and lock screen.">
<img src="docs/images/card-custom.svg" width="49%" alt="Customize anything. Corners, glass, blur, shadows, sizes and colors, on any look.">
<img src="docs/images/card-mods.svg" width="49%" alt="Mods and plugins. Redraw the taskbar, Dock and lock screen. Add menu bar items and widgets.">
<img src="docs/images/card-safe.svg" width="49%" alt="Mods are safe to try. They can only draw. They never see your files, apps or name, or use the internet.">
</p>

## The looks

**Mac**: Golden Gate, Tahoe, Sequoia, Sonoma, Ventura, Monterey, Big Sur, Catalina, Mojave, High Sierra, Sierra, El Capitan, Yosemite and Mavericks.
**Linux**: KDE Plasma, GNOME, Cinnamon and MATE.
**Windows**: 11, 10 and 7. Or **Default**: Windows' own desktop, with Simple Shell's settings added.

| | |
|:---:|:---:|
| ![Golden Gate with System Settings](docs/images/goldengate-light-panels.jpg)<br>**Golden Gate** | ![Windows 7 with Aero glass](docs/images/win7-light-finder.jpg)<br>**Windows 7** |
| ![Monterey with System Preferences](docs/images/monterey-light-settings.jpg)<br>**Monterey** | ![Mavericks with its glass Dock](docs/images/mavericks-light-finder.jpg)<br>**Mavericks** |
| ![KDE Plasma, dark](docs/images/plasma-dark-finder.jpg)<br>**KDE Plasma** | ![Windows 10 action center](docs/images/win10-light-panels.jpg)<br>**Windows 10** |
| ![Windows 11 style file manager](docs/images/win11-light-finder.jpg)<br>**Windows 11, on a Mac** | ![GNOME with the built-in documentation](docs/images/gnome-dark-docs.jpg)<br>**GNOME** |

## Get it

**Windows 10 (2004 or later) and 11**

1. Download `Simple-Shell-Setup.exe` from [Releases](../../releases/latest).
2. Open it. Windows may warn that it doesn't know the publisher: **More info > Run anyway**.
3. Pick a look. To leave, choose **Quit Simple Shell** in the logo menu, or press **Ctrl+Alt+Shift+F12**.

**macOS 11 or later.** 0.75 is the last version for the Mac.

1. Download `simple-shell-macos.zip`, open it, and move Simple Shell to Applications.
2. Open it once. macOS will refuse, because the app isn't signed with a paid Apple account.
3. Go to **System Settings > Privacy & Security**, scroll down, and press **Open Anyway**.
4. Allow Accessibility when asked. To leave, choose **Quit Simple Shell**, or press **Control+Option+Shift+F12**.

Quitting puts back your taskbar or Dock, wallpaper and other settings.

## Faster games, on your terms

**Settings > Performance** gathers the Windows switches that players look for: Nagle's algorithm, network throttling, Game Mode, background recording, sharing updates with strangers' PCs, and more. Each says what it does, none is hidden, and one button puts everything back. How much they help depends on your PC and your game, so there are no made-up numbers here.

**Lite mode** and **live wallpapers** are there too: the first for older computers, the second for the others.

## iSender, private messages

![iSender with a conversation](docs/images/isender.jpg)

Messages, groups and pictures that only the people you write to can open. No email, no phone number, no ads. They travel as closed envelopes over several relays, and [our own](relay) is open for everybody to read. There is a community in it for news, help and showing your desktop.

iSender asks for your age, keeps it on your PC, and hides what isn't okay for people under 18. [How it works, and what it can't do](docs/GUIDE.md#isender).

## Apps of its own

**Disk Map** shows what fills your disk and cleans up what nobody needs. **Terminal** and **Maps** come with the shell and wear its look, and every file manager opens and makes archives. **Convert File** in the right-click menu turns pictures, archives, sounds and documents into other kinds. **Simple Shell Defender** works beside Windows' own antivirus, and apps you open can't change Windows without your yes.

## Wayfarer, the browser

[Wayfarer](https://github.com/gdnarrator-sketch/wayfarer) comes with the shell and follows its look. Bookmarks and history come over from Chrome, Firefox and others.

## Make it yours

![The Theme Maker](docs/images/theme-maker.jpg)

- **Theme Maker** builds a whole theme without a line of code, starting from any look.
- **Your own icons and wallpapers**, for each look: HEIC, ICO, PNG, WEBP and more.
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

Inter and Dancing Script (SIL OFL), Lucide icons (ISC); licenses are in `assets/`. Wallpapers, app icons and sounds are original.
Not affiliated with Apple, Microsoft, KDE or GNOME. None of their artwork, logos, fonts or sounds are included.

Released under the [MIT License](LICENSE). What comes from others is named in [docs/NOTICES.md](docs/NOTICES.md).
