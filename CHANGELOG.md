# What's new

## 27 Beta 5

The one that opens the first apps made for the Mac. This is an early test: a few apps work, most don't yet. This is still a beta.

SimpleOS stuck, or not for you? **Ctrl+Alt+Shift+F12** brings Windows back right away.

- **Mac apps, a first look**: open a disk image in Finder, double-click the app, and SimpleOS tells you how likely it is to work before you open it. It isn't an emulator: programs for Intel Macs run on your processor as they are, and SimpleOS answers what they ask of macOS with its own code
- **What works**: programs for the terminal, games and apps that draw with OpenGL or Metal, apps made with Qt, and apps written in Objective-C with windows, menus and documents. Opened in our tests: the game engines LÖVE, Godot 3 and Godot 4, SuperTuxKart, Luanti, GZDoom with the free game Freedoom, TIC-80, DOSBox Staging, the emulators SameBoy and Snes9x, the modelers SolveSpace and Goxel, KeePassXC, QDirStat, Celestia, Keka, Halloy, Transmission, MacDown, Flycut and more. Opening isn't the same as every button working, so expect rough edges
- **Apps in Swift and SwiftUI**: Swift's own libraries come along, and SimpleOS has a SwiftUI of its own, written from scratch. In our tests Pearcleaner, Applite, Sentinel, CodeEdit, DevToys and Stats opened, and you can click through the first of them. Some of their parts still look different or do nothing
- **Metal**: shaders made for Apple's Metal, ready-made or as text, are translated for your graphics card while the app runs. This needs a graphics driver with OpenGL 4.5, which cards from about the last ten years have
- **Drag it to Applications**: open a disk image, drag the app onto Applications (or press Add), and it's there: in Finder's Applications, in Launchpad and in Spotlight. Installers (.pkg) open the same way; SimpleOS only takes the apps out of them and never runs anything they bring. Move an app to the Trash to remove it
- **Copy, paste and drag**: text, pictures and files go between Mac apps and Windows over the clipboard, and you can drop files from Finder onto a Mac app's window
- **What doesn't yet**: apps made only for Apple's own chips, terminals for the Mac, and apps that need SwiftData or Apple's newest additions. SimpleOS says so instead of opening them to nothing. Games you play online may not allow this way of playing and could lock your account, so use the version for Windows for those
- **The Windows version first**: before a Mac app opens, SimpleOS suggests looking for the one made for Windows, and knows the makers' own page for many. You can still open the Mac one
- **You choose which key is which**: before an app opens for the first time, a small keyboard shows where Command, Option and Control are. By default Ctrl is Command, so Ctrl+C and Ctrl+V work as you are used to, and the Windows key is Control. Press a key and it lights up and says what it does
- **Their menus are in the bar** at the top, like those of every other app. Mac apps that live in the menu bar sit beside the clock, and their shortcuts work everywhere
- **Disk images open right away**: open a .dmg from your browser and Finder shows what is on it. Windows doesn't ask about it any more
- **How do you want to open this?** For files no app is set for, SimpleOS asks in its own glass window instead of Windows' one. It also comes up for Open With. Pick an app once, or for all files of that kind; nothing you chose in Windows is changed. You can turn it off in Settings > Finder
- **Liquid Glass, measured**: the Dock, menus and Control Center in the Golden Gate look bend, blur and color what is behind them by rules we measured on a Mac with macOS 27, in over a thousand pictures. Beside the real Dock, over the same wallpaper, ours is now off by 2 of 255 steps of brightness on average; it was 12 before. In Settings > Appearance, the middle of the glass slider is how a Mac comes
- **Simple Design has the same glass**: a Liquid Glass effect is now made of Regular, Clear, Control Center or Dock, on any shape and on words, with its look taken from those measurements. Designs you already have keep the glass they were made with; choose another Material to change it. Simple Design's own panels are made of it too
- **Glass for app makers**: apps in `.sse` files can use the real glass: buttons, toolbars, cards, sidebars and pop-ups that swell when pressed. The app never learns what lies behind it. How to make an app is in the documentation now, and there is a sample that shows every piece
- **Restart, Shut Down and Log Out** ask in the window of macOS 27, which counts down from 60 and then goes ahead. You can have your windows opened again afterwards; Windows does that for the apps that support it
- **Control Center opens without a black flash**

## 27 Beta 4

The one about how everything looks and moves. Settings, Finder, Control Center and the Screenshot tool are drawn again after their designer's own recordings, and there is now one kind of glass everywhere. This is still a beta.

SimpleOS stuck, or not for you? **Ctrl+Alt+Shift+F12** brings Windows back right away.

- **One glass for everything**: the Dock, Control Center, menus and buttons bend and blur what is behind them by the same rules, whether that is one color or a busy window. It lights up from where you press it
- **What moves under glass moves in it**, right away and smoothly. This needs Windows 11; on Windows 10 it follows a little later
- **Blades in any color**: the wallpaper goes with your accent color, or with one you pick in Settings > Wallpaper
- **A new Control Center**, which opens more like a liquid. Display and Sound grow into panels of their own
- **A new Screenshot tool** (Print Screen): the whole screen, a window or a part of it, as a picture or a recording. You can also click an open app in the Dock to take its window
- **Stop a recording from the bar**: there is a button for it beside the clock
- **Finder opens when an app asks for a file**. Upload in your browser, and our Finder comes up instead of Windows' dialog. Saving under a name stays with Windows, and you can turn it off in Settings > Finder
- **Disk images from the Mac open in Finder** (.dmg), with everything on them and a button to eject. Mac apps can be looked into, but they don't run on Windows
- **Traffic lights on more apps**: browsers like Edge, Chrome and Helium, and other apps that paint their own bar. They sit at the right there, because tabs begin at the left
- **Reach the bar in full screen**: rest the pointer at the top edge of a game or a full-screen app, and it comes down so you can quit an app or open a menu
- **The Dock grows as it should**, also over the lines between icons
- **New switches, sliders and pop-up buttons**, and windows behind others step back: paler, with a smaller shadow
- **Finder**: hold the arrows to see where you have been
- **A switch for SF Pro**, once it is there

## 27 Beta 3

The fast one. This beta looks for what really slows your games and your PC down, and leaves out the switches that only sound good. This is still a beta, and what a switch brings depends on your PC, so try them one at a time.

SimpleOS stuck, or not for you? **Ctrl+Alt+Shift+F12** brings Windows back right away.

- **Where Your Ping Comes From** (Settings > Network): measures your Wi-Fi, your router, your provider and the internet, also while the line is full, and says what helps. If your router lets a queue build up, it gives you the numbers to type into it
- **The closest server places**, with their ping, for games that let you pick a region
- **Wi-Fi stays steady while you play**: no search for other networks, which can make ping jump. It ends with the game
- **Simple Drive waits** until the game is over
- **Speed You Already Have**: says when a 144 Hz display runs at 60, when your memory runs slower than it was made for, or when a second module would help
- **Five new switches** for the network, and honest words for an old one: “Send small packets at once” does nothing in most games, so we no longer suggest it
- **SimpleOS itself rests more**: it looks around when something happens instead of many times a second, and hardly at all while you play or are away. The Dock's glass looks less often at what is beneath it when nothing moves there
- **The bar and the Dock come first**: at the start they are on the screen before anything else gets going
- **French and Russian**: SimpleOS follows the language of Windows, or the one you choose in Settings > Language & Region. The tools of Simple Design, the helper in Simple Cut and a few longer explanations are still in English. What people write is never touched
- **Windows have a new shadow and new corners**: softer and wider below, with one thin line around, and corners that ease into the edge
- **Explanations in Performance are shown whole**, not cut off
- **Archives unpack by themselves** when they arrive in Downloads, if you turn that on in Settings > Finder. They can move to the Trash afterwards
- Fixed: in Simple Design, a shape you had just drawn could slide beneath the others while somebody else worked on the same design

## 27 Beta 2

The beta that feels faster. It starts softly where it used to jump, and it brings five new ideas of our own. This is still a beta: headphones, sharing with a phone or a second PC, and the bar on several screens have met few real devices so far, so please tell us how they do on yours.

SimpleOS stuck, or not for you? **Ctrl+Alt+Shift+F12** brings Windows back right away.

- **Headphones**: how full the left one, the right one and the case are, under their own sign in the bar. AirPods and some Beats can also pause the music when you take one out
- **Bluetooth** in Settings lists what belongs to this PC, how full it is, and connects headphones and speakers with one click
- **Simple Drop**: hand files or folders to another PC nearby. Both screens show the same number, nothing is taken in before somebody says yes, and nobody sees your PC until you allow it
- **Your phone too**: point its camera at a code, and send photos to the PC or get files from it. No app needed. Text and links go both ways too
- **Simple Drive without any storage**: your PCs bring each other up to date directly, whenever two of them are on in the same network. Nothing in between, and nothing to pay
- **An app's windows fanned out** above its icon in the Dock like cards, if you turn that on
- **The Dock's glass bends whatever is under it**: windows, text and pictures, not only the wallpaper. So do the names above the icons, which have a new look
- **Windows filled to the screen run on beneath the Dock**. You can turn that off in Desktop & Dock
- **SF Pro without any work**: setup says where it comes from, and SimpleOS gets it from Apple's own server, opens the disk image and uses it. Rather Inter? One click
- **The App Store shows our own apps first**, on a page of their own, and beside apps for Windows that do the same
- **A new lock screen** for the glass looks: the hour is cut from real glass that bends your wallpaper, with the weather, the battery and the song that plays. It lifts off when you come in
- **A new icon for Settings**
- **Everything moves more smoothly**: panels, menus and scrolling start softly and never jump, windows grow into their place, and each picture is made for the exact moment your display shows it. The App Store opens at once
- **More than twenty new switches** in Performance, each with what it changes and a way back
- **Rain on the Glass**: when it rains where you live (pick your city in Weather), drops gather on the Dock, bend what is behind them and run down. Snow lies on its edge and melts under the pointer
- **What Is This?** (Windows key and the question mark): who made the window under the pointer, how much memory it uses, and whether you can close it. It also says when something only pretends to be a part of Windows
- **Pack a Desktop**: the open windows, their documents and the wallpaper in one file, for later or for another PC. Programs never go along
- **Time Ribbon** (Windows key and J): walk back through your day and open again what was open. Names only, no pictures, on this PC only, and off until you turn it on
- **Dust** settles on apps in the Dock you haven't opened for two months. Rub it off, or let the app go
- **The bar on every screen**, with its menus and panels where you click them. One switch turns that off
- **A bar that makes way**: it can hide when a window lies over its place, or always, and comes back at the top edge
- **Recent documents in the Dock**: a right click on an app lists what it had open lately
- A message no longer covers Control Center while that is open
- Fixed: the Wi-Fi menu closed as soon as it opened
- Fixed: the window that joins a network by its name didn't open
- Fixed: the Windows key over an app in full screen opened the Dock and closed it again
- **Windows open as large as a small screen allows**, and keep their order when you come back to a desktop

## 27 Beta 1

The first version of **SimpleOS**, which carries on from Simple Shell. This is a beta: a lot in it is new and has met few PCs so far. Inside it is version 0.8. Your settings, themes, plugins and `.sse` apps come along, and so does the look you use.

- **SimpleOS 27 wears the newest macOS look.** Our own SimpleOS look is one click away in Settings > Themes. Every other look is free in the Theme Store, with a new one: Budgie
- **News**: the front page of your country, from its own papers and broadcasters. Your PC asks them itself, nobody sorts the stories for you, and you can add any feed
- **Simple Paint**: brushes, layers and filling, and frames that turn into a film. Export as PNG, JPEG, GIF or MP4, free and at full size
- **Clock**: the world with day and night, alarms, several timers at once, and a stopwatch with laps. The stopwatch can stay in front of a game in full screen: Ctrl+Alt+S starts and stops it, Ctrl+Alt+L is a lap
- **Settings in a new order**, with filled icons. **Displays** shows your screens and sets the size of everything, HDR and the refresh rate. Simple Motion is the fastest your display can do
- **Mail**: your own mailboxes in one window, straight from your provider. Pictures from the internet stay out, so nobody can tell that you read something. Summarize picks the sentences that matter, on your PC
- **Simple Drive**: a folder that is the same on all your PCs, encrypted before it leaves them, in storage you choose. It asks before many files disappear, and never takes over your Desktop or Documents
- **Fifteen everyday apps**, all on your PC and without an account: **Notes**, **Reminders** (it understands “tomorrow 9am”), **Calendar** (follows other calendars, reads .ics files), **Contacts**, **Weather**, **Music**, **Photos** with simple edits that never touch the original, **Text Editor** with colors for code, **Reader** for PDFs, e-books and comics with marks and your signature, **Recorder**, **Camera**, **Passwords** with the codes of two-step sign-in, **Games** and **Tips**. Right-click a file in Finder to open it in the one made for it
- **Simple Account** has a page of its own: your information, sign-in and security, Family, your devices, and which apps know your name. **Sign in with Simple** lets an `.sse` app ask for your name, and only you say yes
- **General is tidier**: Lock Screen, Security, Performance, Plugins and Wayfarer moved into it, beside the new SimpleCare & Warranty, AutoFill & Passwords and Startup Disk
- **The bar on top is clear**: the wallpaper shows through it as it is, and no window can slide under it any more
- **A new Spotlight**, and the Windows key opens it. It finishes what you type, finds apps, files, notes, reminders, dates and people, runs actions such as dark mode or a screenshot, and keeps what you copied. Tab goes on inside the app
- **The apps that sit beside Windows' clock** are in the bar, with their own menus, so you never need Windows' taskbar
- **A new Wi-Fi menu**: known and other networks, this PC as a hotspot, and joining by name
- **Glass swells instead of fading**: Control Center, menus and other panels bend the light a little at first, then more and more, until the glass is all there
- **Simple Design**: frames, shapes, a pen for curves, text on lines, pictures, layers, auto layout, combined shapes, color adjustments and blending, in one simple window. **Liquid Glass is a property** of every shape, with sliders for refraction, depth, frost, dispersion and light. Click through a design like a real app, copy CSS or SVG, export PNG, JPEG or SVG. A helper on your PC makes screens and changes them when you ask
- **Small pictures of an app's windows** above its icon in the Dock, if you turn them on
- **A light in the bar** says when an app uses your microphone or camera, and which one
- **The wheel over an icon in the Dock** makes only that app louder or quieter
- **Your timer runs in the island**, and in a bubble beside it while music plays
- **Glass in a color of your choice**, and banners, a quiet list or nothing for each app that sends notifications
- **Moving a file onto one of the same name** asks in our own window: replace, keep both or stop
- **The Dock's glass bends what is under it**, windows and films included, not only the wallpaper. Hold an icon and its menu comes up, the same one a right click opens
- **New window buttons**, clear ones in windows behind others, and gray ones with the Graphite color
- **Appearance** has colors for selected text and folders, the size of sidebar symbols, and when scroll bars show
- **Wi-Fi** in Settings shows known and other networks, joins and forgets them. **Software Update** can wait until the night
- **Simple Tone**: white gets a little warmer as the day ends
- **A new logo**, in the bar, on the start screen and on the program itself
- **Finder, drawn anew**: Recents and Shared at the side, folders that open in place, groups, a gallery, tags in seven colors, and smart folders that fill themselves. **Applications** shows every app; drop an `.sse` file on it to add one
- **The Apps button** opens all your apps under a search field, by sort, with the ones you use most on top. Typing finds notes, dates and files too
- **From light to dark without a jump**: the whole screen dissolves into the new look, other apps included
- **Several desktops**, each with its own windows. Win+Ctrl+D makes one, Win+Ctrl and an arrow goes to the next. Drag windows between them in Mission Control, and give an app a desktop of its own in the Dock
- **Focus** in different kinds: who still gets through, when it comes by itself, and whether the screen goes dark with it
- **Shortcuts**: several steps with one click, a key, at a time, or when an app opens
- **Screen Time** for each app, with limits. It is counted on your PC and stays there
- **Text replacement**: short words that become long ones, in every app
- **Screen savers** from the live wallpapers or your own pictures, **zoom** with Win and +, color filters, stronger contrast and less transparency
- **Clear icons** that let the wallpaper through
- **App Store**: Simple Design, Simple Cut Professional and well-known Windows apps, with updates in one place. Windows apps come through winget, from their makers
- **Simple Cut Professional**: a video editor that is easy to start with. Choose its layout: our own, or one that feels like the big editors. Titles, transitions, color wheels, sound that ducks under voices, film without loss, and a helper that works on your PC
- **Simple Player**: all your videos in one place. It goes on where you stopped, and brings in films from a link if you may have them
- **Work on a design together**: share a code, and everybody's pointer and changes show up live, encrypted. No limit on people
- **Storage** shows what fills your disk, by kind, and can empty the Recycle Bin by itself
- SimpleOS is for Windows only

## 0.75

The biggest version so far, and the last one of Simple Shell. **SimpleOS** carries on from 0.8, on Windows, with the newest macOS look and everything you added: your themes, plugins and `.sse` apps. Simple Shell stays here for everybody who loves it, and what you have installed keeps working.

**New since the second test build**

- **Videos in a window of their own**: pick one and press Space, or right-click and choose Preview. Glass controls float over the picture, with 15 seconds back and on, speed, the whole screen, and a small window that stays in front (Windows)
- **Liquid Glass, remastered**: a thicker edge that folds in more of the picture and splits its colors a little, a line of light in the color of what's behind, and a Dock that is as clear in light mode as in dark mode
- **How much glass?** Settings > Appearance shows your desktop with the real Dock on it, a slider from clear to tinted, and one for the opacity. Setup asks too
- **Liquid Glass can be turned off.** Golden Gate and Tahoe then look like Sequoia, or any earlier macOS you pick, and keep their wallpaper
- **Setup looks like the newest Mac's**, up to the last “welcome”
- **The names above the Dock** are drops of glass with a point
- **The island and the notch** run out into glass when they open, and say the name of a new song for a moment
- **App icons fill their tile** if they bring a color of their own
- **Blades**, a new wallpaper in yellow and orange, for Golden Gate
- Spotlight can show one kind of answer only: Tab goes through apps, settings, files and folders

**Windows and desktop**

- **Stage Manager**, **hot corners** in every look, **snap zones** when you hold Shift, and **window sets** that bring your apps back where they were
- **Folders in the Dock**, and a middle click opens another window of an app
- **Widgets**: clock, calendar, weather, forecast, battery, this PC, music and a note
- **Your desktop, your order**: drag icons anywhere, tidy them up, or hide them

**Tools**

- **Clipboard history** with Win+V, once you turn it on. It stays in memory, and passwords from password managers are left out
- **Screenshots** with Print Screen or Win+Shift+S, to draw on, cut, and copy text from. **Screen recording** as an MP4, without sound for now
- **A volume for each app**, in Control Center and in Settings > Sound

**Make it yours**

- **The Theme Store**: themes, wallpapers and live wallpapers by other people, free, without an account. Somebody of our team looks at each one first
- **Art for every place**, from Big Sur to Golden Gate, with a light and a dark picture. **Your own videos as live wallpapers**, and four new ones by us
- **Icon packs** from a .zip or a folder

**Under the hood**

- **`.sse` apps** run in a sealed box where they can't see your files, the internet or other apps. Calculator is the first, and iSender and Settings are made this way now
- **The download is a setup now.** Open it once and Simple Shell is in your Start menu and on your desktop
- **Every tweak can be taken back**, one by one, in Settings > Performance
- **If a new version doesn't start, the one before comes back by itself**
- **Our own question for unsigned downloads**, with where they came from and what the check found
- iSender's community can be read without an account
- The Dock draws more than twice as fast
- Solved: maximized windows could end up under the bar at the top and behind the Dock. Our title bars stay in front of the windows they belong to

## 0.75 alpha 2

The second test build. Everything from alpha 1 is in it.

- **Stage Manager**: the app you use has the middle of the screen, the others wait at the side as small pictures. Click one to swap, or hold Shift to have both. In the Window menu, in Control Center and in Settings
- **Hot corners, in every look**: rest the pointer in a corner to see all windows, the desktop, your apps, the clipboard and more. A different one for each corner
- **Snap zones**: hold Shift while you drag a window, and drop it into one of the zones. Seven layouts. Win and the arrow keys reach the quarters now too, and our own windows snap into quarters at the edges of the screen
- **Window sets**: save the windows that are open, and one click brings those apps back later, each where it was
- **Folders in the Dock**: hold an app over another one and let go. Drop more in, name it, or take them out again. In every look with a Dock or taskbar
- **Middle click** on an app in the Dock or taskbar opens another window of it
- **Clipboard history**, with Win+V: the last 50 things you copied, text, pictures and files. Search it, pin what you need often. It is off until you turn it on, it stays in memory, and passwords from password managers are left out
- **Our own screenshot tool**, with Print Screen or Win+Shift+S: an area, a window or the screen. Afterwards you can draw on the picture, put blocks over what nobody should read, cut it, and copy the text in it
- **Screen recording**, of the whole screen or a part of it, as an MP4. Without sound for now
- **A volume for each app**, in Control Center behind the arrow beside Sound, and in Settings > Sound
- **Every tweak can be taken back.** Settings > Performance lists what you changed and when. Undo one of them, or everything since a certain point
- **If a new version doesn't start, the one before comes back by itself** after the second try, and tells you so
- **Golden Gate's glass** is thicker, and the symbols in Control Center are bolder
- Solved: **the buttons in the setup window didn't react to clicks** in alpha 1
- Solved: the title bars we put on other apps' windows could slip behind them, for example when you clicked them. They stay in front now, and windows follow them smoothly
- Escape closes the overview of all windows

## 0.75 alpha 1

The first test build on the way to 0.75. Things can break or look unfinished.

- **Apps of a new kind: `.sse`.** They run in a sealed box where they can't see your files, the internet or other apps, take on whichever look you use, and open at once. Double-click one to add it. Before it is added you see who says they made it and what it may do
- **Calculator**, the first of them, with a history that stays
- **iSender and Settings are `.sse` apps now.** They look and feel the same, but run in the sealed box: the key to your account stays outside of iSender's window, and pictures people send you are opened inside of it. If a box ever fails, the window goes on without it
- **The download is a setup now.** Open it once and Simple Shell is in your Start menu and on your desktop, without a folder to dig in
- **The Theme Store**: themes, wallpapers and live wallpapers by other people, free, and without an account. Somebody of our team looks at each one before it shows up. Share your own from the same window
- **Liquid Glass, measured again.** Its edges now bend like the real one's, compared pixel by pixel with pictures of a real Dock and of the Control Centers of Tahoe and Golden Gate, which each have their own glass. It is a little faster than before
- **Control Center** in the new glass, with the sizes and sliders of the real one
- **Art for every place**: Golden Gate, Tahoe, Sequoia, Sonoma, Ventura, Monterey and Big Sur each start with an abstract wallpaper of their own now, painted by us, with a light and a dark picture in one HEIC. The landscapes of the real places are one row below in Settings > Wallpaper. Sixteen Dots is new too, for people who like it plain
- **Your own videos as live wallpapers**, and four new ones by us: Liquid Color, and three for OLED screens, Event Horizon, Deep Space and Night Bloom
- **Widgets** on the desktop: clock, calendar, weather, forecast, battery, this PC, music and a note
- **A new setup**, closer to a Mac's. It can also put our startup and lock screens in place
- **Read iSender's community without an account**
- **Your desktop, your order**: drag icons anywhere, let them begin on the left or on the right, and tidy them up again from the right-click menu. If there are many, they get a little smaller so that all of them fit. Hiding them is in the same menu
- **Icon packs**: pick a .zip or a folder, and its pictures are matched to your apps
- **The Dock draws more than twice as fast** while icons grow and shrink under the pointer. It looks exactly as before, in every look and theme
- **Our own question for unsigned downloads.** Before a downloaded program that nobody has signed opens for the first time, you see where it came from and what the check found. Each program is asked about once, and “Don't show ever again” turns it off. Harmful ones are always stopped
- Simple Shell Defender notices new scheduled tasks that give orders to Windows by themselves
- **A new update page**, and a picture of its own for every version
- iSender's own pictures can change without a new version
- Solved: maximized windows, such as Wayfarer, Edge or Discord, could end up under the bar at the top and behind the Dock, because Windows took their room back
- The places in Windows 7's Start menu, like Computer and Documents, and the folders in Windows 11's have a right-click menu now
- Solved: with administrator rights for everything, some programs opened from Simple Shell stopped with “unable to start correctly”

## 0.7.1

A quick one, because of spam, with a few things on top.

- **No more spam in iSender.** Bots of the network its relays belong to could write to new accounts. Now only people with an iSender account can, and what bots have sent so far disappears by itself
- New accounts no longer show up in other apps of that network. If you joined with 0.7, the profile it left there is emptied
- **Our apps are in the Dock from the start**: iSender, Maps, Terminal, Disk Map and System Monitor, and Wayfarer if you have it. Take out the ones you don't want, and they stay out
- **The menu bar, Dock and taskbar stay with maximized windows.** On some PCs a maximized window was mistaken for a game in full screen: the bars went away or flickered, and the Windows key opened Windows' own Start
- **The team can write as iSender** in the community. A switch above the text field chooses between your own name and iSender's. Nobody outside the team can use it
- **Run Diagnostics**, in the Simple Shell menu. It checks everything Simple Shell needs: the bars, the room for them, the Windows key, updates, iSender and more. Green means OK. If something isn't, it offers to solve it, and there is a report to copy for whoever helps you. The report has no names or folders in it
- **Ctrl+Q quits the app in front**, like Command-Q on a Mac. Press it again for the next one. When nothing is left, it asks whether you want to sign out. You can turn it off in Settings
- Windows' own Start menu no longer comes up instead of ours when an app run as administrator is in front

## 0.7

The largest update so far. Everything from 0.55 beta 2 is in it as well.

**iSender, private messages**
- Messages, groups of up to 11, pictures, replies and reactions. They are locked on your PC, and only the people you write to can open them
- **No email, no phone number.** Your name gets a number, such as `xemp#4821`, that belongs to you alone. A password is up to you, and backup codes land in your Downloads folder
- It runs over several relays that pass on closed envelopes, one of them ours. They can't read anything, and their code is open
- Blue bubbles for friends, green for everybody else. Chat backgrounds, confetti, messages that disappear
- **The community**: one place with five channels, for new versions, announcements, talk, help and showing your desktop
- **Safe for younger people**: iSender asks for your age and keeps it on your PC. What isn't okay for somebody under 18 is hidden before they see it, and they decide: false alarm, report or block. Whoever keeps at it can't write until an administrator has looked

**A Simple account**, the same one as iSender's. Sign in under Settings or in setup, or skip it. It can keep your look and settings the same on all your PCs, locked with your own key

**Your own themes, without code**
- **Theme Maker**: start from any look, move sliders, pick colors, and see it change as you go. Six example themes and a guide come along
- **Your own icons** for apps and for Simple Shell itself, one at a time or a whole folder: HEIC, ICO, PNG, WEBP and more
- **Your own wallpaper for each look**, and new ones of the places the Mac looks are named after, drawn by us as HEIC, by day and by night

**Nine more Macs**
- Monterey, Big Sur, Catalina, Mojave, High Sierra, Sierra, El Capitan, Yosemite and Mavericks. Each has its own Dock, menus, windows, Finder, Spotlight, notifications and System Preferences, and its own HEIC wallpaper by day and by night

**Closer to the real thing**
- Every Mac look was measured against pictures of the real one: Dock, top bar, menus, alerts, Control Center, and Settings down to its switches, sliders and the order of its pages
- **Liquid Glass is new from the ground up**: how it bends, how its edge is lit, and how frosted it is
- Icons in default, dark, clear and tinted
- **Dynamic Island**, or a notch: what's playing, skip, and move through the song. It can go with any look, and so can the top bar
- **Control Center** takes the buttons you want
- **Sounds of its own**: starting up, messages, and Windows' warnings in our voice, put back when you quit
- Fonts that go with each look, and round, shiny emoji if you like

**New tools**
- **Disk Map** shows what fills a disk, and **Clean Up** clears caches and what old updates left behind
- **Always On Display**, and Little Helpers: keep the PC awake, a note at 80% charge, breaks for your eyes, windows that stay on top
- The taskbar can sit at the top or anywhere you like, and hide when a window needs the room
- **Convert File** in the file managers' right-click menu: pictures, archives, sounds, films, tables and pages. It only offers what fits. Making a RAR needs WinRAR; opening one doesn't
- **What's New**: a small box after an update, in the look you use. It is also in Settings > Software Update
- **Backup and restore**, a proper **uninstall**, also from Windows' Installed apps, and a list of what starts by itself
- Simple Shell Defender finds zip bombs, also in themes and backups

**Fixed**
- Mac: the Dock now hides by itself when Simple Shell starts, and clicking a window or an app brings it to the front
- Uninstall is easy to find: Settings > General, or Windows' Installed apps
- Desktop icons could end up on top of an app you had just opened
- A right click on an app in the Start menu did nothing in some looks, and pinned it without a word in others. Now there is a menu
- Setup in the Windows 11 look was hard to read in light mode

## 0.55 beta 2

New since the first test build:

- **Terminal**, our own: tabs, PowerShell, Command Prompt, Linux and Git Bash, full color, and a look that follows your desktop
- **Maps**, our own: search, zoom, and directions by car, on foot or by bike, drawn in your desktop's colors. The map comes from OpenStreetMap
- **An archiver in every file manager**: open and extract ZIP, 7z, RAR, TAR and more with a double-click, and compress with a right-click. It uses all processor cores
- **Opened apps stay out of Windows**: they start without administrator rights. One that wants to change Windows gets the question "Are you SURE you trust this?", and afterwards you're told what it added. Games with anti-cheat and the launchers that start them are left alone
- **Silent mode** in Settings > Focus: no pop-ups and no notification sounds from any app, while music, games and calls stay on
- **Windows' settings, in ours**: 46 switches of Windows sit on the page where you'd look for them, every other page of Windows' Settings is linked, and search finds them all
- **18 more performance switches**, in setup too. Each says what it does, and "Put everything back" still undoes them all
- **Wobbly windows**, for fun: Settings > Plugins
- **Themes can color Terminal and Maps**. They still can't see or do anything
- **Cleaner app icons** on the Mac looks: see-through icons sit on a plain white tile, or a near-black one in dark mode, without the gloss
- **Wayfarer blocks ads and updates itself**, in both editions
- The top bar no longer goes missing now and then after a start
- Everything from 0.5.11, Simple Shell Defender included

From the first test build:

- **Three more looks**: Cinnamon and MATE, each with its own panels, menus, file manager, Settings, icons and lock screen; and **Default**, which leaves Windows' own desktop as it is and adds Simple Shell's settings to it
- **Performance page** in Settings: Nagle's algorithm, network throttling, Game Mode, background recording, mouse acceleration, Edge in the background, sharing updates with other PCs (off by default) and more. Every switch says what it does, and "Put everything back" restores exactly what you had
- **While a game is full screen** the shell stops drawing, the game gets a higher priority and the fast power plan, and all of it ends with the game
- **Wayfarer** comes with the shell and takes Edge's place in the Dock. Pick the Firefox edition (recommended, nothing of Mozilla's services left in it) or the Chromium one. Edge itself stays installed
- **The taskbar is replaced, not just hidden**: apps hand their tray icons to Simple Shell. Show Windows Taskbar brings the real one back
- **More of Windows' own panels replaced**: Win+A, N, S, Q, E, I, X, D, M and the arrow keys open Simple Shell's versions, and so do the volume keys
- **Live wallpapers**: five scenes, drawn by the graphics card. They pause behind windows, in games and on battery
- **Lite mode** for slower computers: no blur, animation or live wallpapers. It turns itself on where it would help, and Wayfarer follows
- **Quitting asks first**, and shows "Quitting Simple Shell" in the look you use while your desktop is put back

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
