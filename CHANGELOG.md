# What's new

## 0.5.11

- **Simple Shell Defender**, a light helper beside Windows' own antivirus, which stays on. It looks at new downloads and at programs before they open, puts harmful ones in quarantine, and tells you when something adds itself to start-up. A program being unsigned is never a reason to bother you
- **It repairs apps instead of removing them**: when something was added to an app after its maker signed it, Defender takes it out and checks that the maker's own fingerprint fits again. If it doesn't, only the changed file goes to quarantine. It also looks at Discord's start file and your browser shortcuts
- **Light**: a typical program takes a few hundredths of a second, unchanged files aren't checked twice, and it steps back while a game fills the screen
- **VirusTotal**, if you like: add your own free key and new programs are looked up by their fingerprint. The files themselves never leave your PC
- **Experimental builds**: Settings > Software Update has a switch to try what's being tested, and to come back
- Notices stay for five seconds, as meant, instead of much longer

## 0.5.1

- **Far less memory**: 31 to 40 MB on our Windows test machine, where 0.5.0 took 68 to 90 MB, and 66 MB instead of 249 MB in our 2560 x 1440 test. The picture on screen is the same. The wallpaper is held once instead of four times, app icons are kept compressed, and fonts are shared with Windows instead of copied
- **The graphics card only when it helps**: its driver alone takes a hundred megabytes and more, so it is started for heavy animation and let go a few seconds after. The processor draws the same glass the rest of the time, about twice as fast as before
- **Quieter when idle**: memory goes back to Windows while nothing is moving
- **Updates ask first**: Simple Shell looks at GitHub every 5 minutes and asks "Do you wish to update?" on top of everything. Later means not again for a day. Turn it off in Settings > Software Update

## 0.5.0

- **Liquid Glass, for real**: panels are now clear instead of frosted, and their edges bend whatever is behind them. On Windows a Direct3D shader on your graphics card draws it; without one, the processor draws the same thing
- **App icons**: your apps' own icons now fill the Dock's rounded tiles, however the maker drew them, instead of sitting small on a white square
- The Glass slider reaches fully clear, and its lower half is much more see-through
- About This PC shows which card is drawing the glass

## 0.4.0

- **macOS**: Simple Shell now runs on Macs, with all nine looks plus a Windows 11 style
- **Mods**: redraw the taskbar or Dock, the lock screen and the whole theme. Mods can only draw; they never see anything about you
- **Customize**: corners, glass, blur, shadows, sizes and colors on any look
- **Documentation** built in, dressed like the look you use
- **Run setup again** in Settings > General and Settings > Themes
- **Steadier**: waiting for Explorer and other programs no longer holds up drawing. `slow.log` records any hitch that is left
- Plugins see what you type in search only with your permission, and open links or copy text only when you click

## 0.3.0

- Every look has its own file manager, Settings, menus and icons
- Startup, lock and update screens
- Updates from GitHub
