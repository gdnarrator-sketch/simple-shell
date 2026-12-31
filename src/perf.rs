//! The performance tweaks SimpleOS offers. This list is all there is: the part that runs as
//! administrator takes nothing but ids from it.

/// A Windows setting the person can change here, and what we'd suggest.
pub struct Tweak {
    pub id: &'static str,
    /// The page of our Settings it belongs on
    pub page: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    /// The state we recommend. None: a matter of taste, so left as found
    pub want: Option<bool>,
    /// Needs administrator approval
    pub admin: bool,
    pub reboot: bool,
}
const fn t(id: &'static str, group: &'static str, name: &'static str, sub: &'static str, want: Option<bool>, admin: bool, reboot: bool) -> Tweak {
    Tweak { id, page: "Performance", group, name, sub, want, admin, reboot }
}
/// A setting of Windows that lives on another page, next to ours. Nothing is suggested there.
const fn p(page: &'static str, id: &'static str, name: &'static str, sub: &'static str, admin: bool) -> Tweak {
    Tweak { id, page, group: "", name, sub, want: None, admin, reboot: false }
}
pub static ALL: &[Tweak] = &[
    t("gamemode", "Games", "Windows Game Mode", "Holds back updates and background work while you play", Some(true), false, false),
    t("dvr", "Games", "Record games in the background", "Xbox Game Bar's always-on recording. Costs some performance", Some(false), false, false),
    t("mmcss", "Games", "Put games first", "More processor and graphics time for games", Some(true), true, true),
    t("gpusched", "Games", "Hardware-accelerated GPU scheduling", "The graphics card manages its own memory. Needs a recent card and driver", Some(true), true, true),
    t("windowed", "Games", "Faster windowed games", "Uses the newer display path for older DirectX games", Some(true), false, false),
    t("mouse", "Games", "Mouse acceleration", "Moves the pointer further when you move faster. Many players turn it off", None, false, false),
    t("timer", "Games", "Precise timers for every program", "How Windows worked before 2020. Can smooth out some games, uses more power", None, true, true),
    t("fso", "Games", "Full-screen optimizations", "Lets Windows show full-screen games like windows. Turn off only if a game stutters", None, false, false),
    t("vrr", "Games", "Variable refresh rate for older games", "For screens with G-Sync or FreeSync", None, false, false),
    t("mpo", "Games", "Overlay planes", "Lets the graphics card layer windows. Turn off only if the screen flickers", None, true, true),
    t("nagle", "Network", "Send small packets at once", "Turns off Nagle's algorithm. Only for the few games that use TCP; most use UDP and feel nothing", None, true, true),
    t("throttle", "Network", "Full network speed during media", "Lifts Windows' limit on network traffic while sound or video plays, also in a game", Some(true), true, true),
    t("nicbatch", "Network", "Network card hands packets over in groups", "Off passes each one on at once: up to a millisecond less, a little more work for the processor", None, true, true),
    t("cablesave", "Network", "Save energy on the network cable", "Off can end short dropouts and stutter on a cable", None, true, true),
    t("nicsleep", "Network", "Let Windows switch the network card off", "To save power. Off helps when the internet is slow to come back after a break", None, true, true),
    t("wifisave", "Network", "Let Wi-Fi doze between packets", "Plugged in. Off answers faster", Some(false), false, false),
    t("bgdown", "Network", "Background downloads at full speed", "For Windows and Store updates. Off leaves four fifths of the line to you", None, true, false),
    t("p2p", "Network", "Share updates with other PCs", "Delivery Optimization uploads Windows updates from your PC to others", Some(false), true, false),
    t("bgapps", "Background", "Store apps in the background", "Turning this off can stop their notifications", None, false, false),
    t("edge", "Background", "Microsoft Edge in the background", "Edge starts with Windows and stays after you close it", Some(false), true, false),
    t("tips", "Background", "Tips, suggestions and ads in Windows", "Includes apps Windows installs by itself", Some(false), false, false),
    t("adid", "Background", "Advertising ID", "Lets apps follow what you do to pick ads", Some(false), false, false),
    t("saver", "Background", "Slow down background programs", "Windows' power throttling. Turning it off uses more battery", None, true, true),
    t("diagtrack", "Background", "Usage data service", "Collects how you use Windows and sends it to Microsoft", Some(false), true, true),
    t("widgets", "Background", "Widgets and news", "Keeps a browser running in the background for the news panel", Some(false), true, true),
    t("sysmain", "Background", "Load often-used apps ahead", "SysMain. Helps on hard disks, does little on fast SSDs", None, true, true),
    t("indexing", "Background", "Search index", "Without it Windows is quieter, but searching inside files is slow", None, true, true),
    t("wer", "Background", "Send crash reports", "Windows gathers and sends details when an app crashes", None, true, false),
    t("startdelay", "Speed", "Wait before opening start-up apps", "Windows holds them back for some seconds after you sign in", Some(false), false, false),
    t("menudelay", "Speed", "Pause before menus open", "The short wait before a submenu appears", Some(false), false, false),
    t("anim", "Speed", "Animate windows", "When they open, close and minimize in Windows", None, false, false),
    t("restartapps", "Speed", "Reopen apps after a restart", "Windows opens again what was running", None, false, false),
    t("hiber", "Speed", "Fast startup", "Starts sooner, but shutting down doesn't fully reset Windows", None, true, false),
    t("endtasks", "Speed", "Close stuck apps when shutting down", "Without asking. Work you haven't saved is lost", None, false, false),
    t("parking", "Power", "Let processor cores sleep", "Off keeps every core awake when plugged in: less delay, more heat", None, false, false),
    t("usbsleep", "Power", "Let USB devices sleep", "Off helps when a mouse or headset drops out", None, false, false),
    // ---- the second lot: speed
    t("epp", "Power", "Quick to speed up", "Plugged in, the processor jumps to full speed at once instead of thinking about it. A little warmer", Some(true), false, false),
    t("boost", "Power", "Full turbo when it counts", "Plugged in, the processor may use its highest speed right away. Louder fans on some laptops", None, false, false),
    t("mincpu", "Power", "Never slow the processor down", "Plugged in, it stays at full speed all the time. For desktops: more power, more heat", None, false, false),
    t("disksleep", "Power", "Let hard disks fall asleep", "Off means no wait of several seconds until an old disk spins up again", None, false, false),
    t("foldertypes", "Speed", "Guess what kind of folder it is", "Windows looks into every folder to choose a layout. Off makes large ones open much faster in its own dialogs", Some(false), false, false),
    t("tasksanim", "Speed", "Animate the taskbar and buttons", "In Windows' own bar and dialogs", None, false, false),
    t("lastaccess", "Speed", "Note when a file was last read", "An extra write for each file you open", Some(false), true, true),
    t("shortnames", "Speed", "Old eight-letter names for files", "Every new file gets a second name for programs from the nineties", Some(false), true, true),
    t("quickquit", "Speed", "Wait less for services when shutting down", "Two seconds instead of five", Some(true), true, false),
    t("hung", "Speed", "Give up on stuck apps sooner", "Two seconds instead of five until Windows offers to close them", None, false, false),
    t("foreground", "Speed", "Longer turns for the app in front", "Fewer switches between programs. Helps some games and older processors, does nothing on others", None, true, false),
    t("quietservices", "Background", "Services nobody asked for start by themselves", "Offline maps and Windows' AI service. Off means: only when something needs them", Some(false), true, true),
    t("searchart", "Background", "Pictures and tips in the search field", "Loaded from the internet every day", Some(false), false, false),
    t("startads", "Background", "Recommendations in Windows' Start", "Suggested apps, tips and websites", Some(false), false, false),
    t("settingsads", "Background", "Suggestions in Windows' Settings", "Offers for Microsoft 365 and OneDrive on its pages", Some(false), false, false),
    t("quietedge", "Background", "News, shopping and offers in Edge", "Its sidebar, feed and coupons. Edge then says that it is managed, which only means this", Some(false), true, false),
    t("clicktodo", "Background", "Click to Do", "The AI menu over pictures and text", Some(false), true, true),
    t("appai", "Background", "AI buttons in Paint and Notepad", "", None, true, false),
    t("dragtray", "Background", "Share bar while you drag a file", "It drops down from the top edge", None, false, false),
    t("ipv4", "Network", "Prefer the older internet addresses", "Helps where the newer kind, IPv6, is set up badly. Leave it if pages open quickly", None, true, true),
    t("linksleep", "Power", "Let the graphics card's connection rest", "PCI Express power saving, when plugged in", None, false, false),
    // ---- settings of Windows, on the page where people would look for them
    p("Appearance", "transparency", "Transparency in Windows", "In Windows' own menus and apps", false),
    p("Appearance", "titlecolor", "Accent color on title bars", "In apps that draw their own", false),
    p("Appearance", "scrollbars", "Always show scroll bars", "In Windows' own apps", false),
    p("Desktop & Dock", "snap", "Snap windows", "Drag to an edge to fill half the screen", false),
    p("Desktop & Dock", "snapassist", "Suggest what to put beside it", "After you snap a window", false),
    p("Desktop & Dock", "snapbar", "Layouts on the maximize button", "Shown when you point at it", false),
    p("Desktop & Dock", "endtask", "End task in the taskbar's menu", "Closes a stuck app with a right click, in Windows 11's own bar", false),
    p("Desktop & Dock", "shake", "Shake to minimize others", "Shake a window's title bar", false),
    p("Displays", "easycursor", "Pointer moves easily between displays", "Also where one is larger than the other", false),
    p("Displays", "winplaces", "Remember where windows were", "When a display is connected again, on Windows 11", false),
    p("Displays", "winaway", "Minimize windows of a display that is taken away", "On Windows 11", false),
    p("Displays", "dpifix", "Fix blurry apps", "Sharpens older apps after the scale changes", false),
    p("Notifications", "toasts", "Notifications from apps", "Windows' pop-ups from every app", false),
    p("Notifications", "notelock", "On the lock screen", "", false),
    p("Notifications", "welcome", "Welcome screens after updates", "Windows showing what's new", false),
    p("Notifications", "finish", "Reminders to finish setting up", "Ask for a Microsoft account, OneDrive and more", false),
    p("Sound", "ducking", "Lower other sounds during calls", "", false),
    p("Sound", "startsound", "Play a sound when Windows starts", "", true),
    p("Finder", "winext", "File extensions in Windows' own dialogs", "In Open and Save windows", false),
    p("Finder", "openpc", "Open File Explorer at This PC", "Instead of Home", false),
    p("Finder", "compactlist", "Compact lists in File Explorer", "Less room between files", false),
    p("Finder", "winhidden", "Hidden files there too", "", false),
    p("Finder", "recent", "Remember recently opened files", "In Windows' menus and dialogs", false),
    p("Finder", "syncads", "Offers in File Explorer", "Notices about OneDrive and other services", false),
    p("Finder", "autoplay", "AutoPlay for drives and cards", "Asks what to do when you plug one in", false),
    p("Finder", "longpaths", "Long file paths", "Lets newer apps use paths over 260 characters", true),
    p("Keyboard", "cliphistory", "Clipboard history", "Windows key + V shows what you copied before", false),
    p("Keyboard", "prtsc", "Print Screen opens screen capture", "", false),
    p("Keyboard", "sticky", "Press Shift five times for Sticky Keys", "Often gets in the way of games", false),
    p("Keyboard", "autocorrect", "Correct misspelled words", "While typing in Windows' own apps", false),
    p("Keyboard", "spelling", "Mark misspelled words", "", false),
    p("Keyboard", "numlock", "Num Lock on when you sign in", "", false),
    p("Lock Screen", "locktips", "Fun facts and tips", "Text from Microsoft on Windows' lock screen", false),
    p("Storage", "storagesense", "Clean up temporary files by itself", "Storage Sense, when space runs low", false),
    p("Date & Time", "winseconds", "Seconds in Windows' own clock", "", false),
    p("Date & Time", "utc", "The PC's clock runs on world time", "Only for PCs that also start Linux", true),
    p("Date & Time", "autotime", "Set the time automatically", "", true),
    p("Software Update", "verbose", "Say what Windows does while it starts", "Instead of only “Please wait”", true),
    p("Software Update", "bluedetail", "More detail on a blue screen", "The error's number and the file it came from", true),
    p("Software Update", "early", "Get new features as soon as they're ready", "Otherwise they come with the regular updates", true),
    p("Software Update", "msupdate", "Updates for other Microsoft products", "Office and others, with Windows Update", true),
    p("Software Update", "updnotice", "Say when a restart is needed", "", true),
    p("Privacy & Security", "camera", "Camera", "Which apps may use it is up to you below", false),
    p("Privacy & Security", "mic", "Microphone", "", false),
    p("Privacy & Security", "location", "Location", "", false),
    p("Privacy & Security", "speech", "Online speech recognition", "Sends what you dictate to Microsoft", false),
    p("Privacy & Security", "typing", "Learn from my typing and handwriting", "Keeps a personal word list", false),
    p("Privacy & Security", "tailored", "Tips and ads based on usage data", "", false),
    p("Privacy & Security", "launches", "Keep track of apps you open", "To sort Windows' Start menu", false),
    p("Privacy & Security", "langlist", "Let websites see my language list", "", false),
    p("Privacy & Security", "feedback", "Windows may ask for feedback", "", false),
    p("Privacy & Security", "websearch", "Web results in Windows Search", "Sends what you type in Windows' Start menu to Bing", false),
    p("Privacy & Security", "telemetry", "Optional diagnostic data", "Off sends only what Windows requires", true),
    p("Privacy & Security", "recall", "Recall snapshots", "Pictures of your screen that Windows can search", true),
    p("Privacy & Security", "activity", "Activity history", "", true),
    p("Privacy & Security", "remotehelp", "Remote Assistance", "Lets someone you invite control this PC", true),
];
/// Everything else in Windows' own Settings: page of ours, name, words to find it by, address.
pub static LINKS: &[(&str, &str, &str, &str)] = &[
    ("Wi-Fi", "Known networks", "forget saved wifi", "ms-settings:network-wifisettings"),
    ("Wi-Fi", "Mobile hotspot", "share internet tethering", "ms-settings:network-mobilehotspot"),
    ("Wi-Fi", "Airplane mode", "flight radio", "ms-settings:network-airplanemode"),
    ("Bluetooth", "Add a device", "pair headphones", "ms-settings:connecteddevices"),
    ("Bluetooth", "Phone Link", "android iphone mobile", "ms-settings:mobile-devices"),
    ("Network", "Ethernet", "cable ip address dns", "ms-settings:network-ethernet"),
    ("Network", "Proxy", "server", "ms-settings:network-proxy"),
    ("Network", "Dial-up", "modem", "ms-settings:network-dialup"),
    ("Network", "Data usage", "metered limit", "ms-settings:datausage"),
    ("Network", "Advanced network settings", "adapter reset", "ms-settings:network-advancedsettings"),
    ("Battery", "Battery saver", "energy low", "ms-settings:batterysaver"),
    ("Battery", "Energy recommendations", "carbon", "ms-settings:energyrecommendations"),
    ("About", "Name and specifications", "about rename pc product key", "ms-settings:about"),
    ("Storage", "Storage Sense and its schedule", "disk space cleanup", "ms-settings:storagesense"),
    ("Date & Time", "Time zone and setting the clock", "clock time zone", "ms-settings:dateandtime"),
    ("Language & Region", "Languages and keyboards", "format country", "ms-settings:regionlanguage"),
    ("General", "Installed apps", "uninstall remove programs", "ms-settings:appsfeatures"),
    ("General", "Default apps", "file types open with browser", "ms-settings:defaultapps"),
    ("Login Items", "Every startup app", "login autostart boot", "ms-settings:startupapps"),
    ("General", "Optional features", "add fonts tools", "ms-settings:optionalfeatures"),
    ("General", "Printers and scanners", "print", "ms-settings:printers"),
    ("General", "Accounts", "microsoft account profile picture", "ms-settings:yourinfo"),
    ("General", "Email and accounts", "mail calendar", "ms-settings:emailandaccounts"),
    ("General", "Other users", "family add account", "ms-settings:otherusers"),
    ("Backup", "Back up documents and pictures", "onedrive sync settings", "ms-settings:backup"),
    ("Sharing", "Nearby sharing", "airdrop send files devices", "ms-settings:crossdevice"),
    ("Language & Region", "Region and formats", "country dates numbers currency", "ms-settings:regionformatting"),
    ("Language & Region", "Speech", "voice", "ms-settings:speech"),
    ("Sharing", "Remote Desktop", "rdp", "ms-settings:remotedesktop"),
    ("About", "Activation", "license key", "ms-settings:activation"),
    ("General", "For developers", "developer mode", "ms-settings:developers"),
    ("Transfer or Reset", "Recovery", "reset this pc advanced startup", "ms-settings:recovery"),
    ("Transfer or Reset", "Troubleshoot", "fix problems", "ms-settings:troubleshoot"),
    ("General", "Video playback", "hdr streaming", "ms-settings:videoplayback"),
    ("General", "Offline maps", "download", "ms-settings:maps"),
    ("Appearance", "Colors", "accent dark light", "ms-settings:colors"),
    ("Appearance", "Text size", "bigger font accessibility", "ms-settings:easeofaccess-display"),
    ("Appearance", "Mouse pointer and touch", "cursor size color accessibility", "ms-settings:easeofaccess-mousepointer"),
    ("Appearance", "Text cursor", "caret indicator accessibility", "ms-settings:easeofaccess-cursor"),
    ("Appearance", "Visual effects", "animations accessibility", "ms-settings:easeofaccess-visualeffects"),
    ("Appearance", "Contrast themes", "high contrast accessibility", "ms-settings:easeofaccess-highcontrast"),
    ("Appearance", "Color filters", "color blind accessibility", "ms-settings:easeofaccess-colorfilter"),
    ("Appearance", "Magnifier", "zoom accessibility", "ms-settings:easeofaccess-magnifier"),
    ("Appearance", "Narrator", "screen reader accessibility voice", "ms-settings:easeofaccess-narrator"),
    ("Appearance", "Fonts", "install typeface", "ms-settings:fonts"),
    ("Desktop & Dock", "Multitasking", "alt tab virtual desktops", "ms-settings:multitasking"),
    ("Displays", "Graphics", "gpu per app hdr", "ms-settings:display-advancedgraphics"),
    ("Displays", "Advanced display", "refresh rate hz", "ms-settings:display-advanced"),
    ("Displays", "Projecting to this PC", "cast wireless", "ms-settings:project"),
    ("Wallpaper", "Background in Windows", "picture slideshow", "ms-settings:personalization-background"),
    ("Sound", "Volume mixer", "per app", "ms-settings:apps-volume"),
    ("Sound", "Hearing", "mono audio captions accessibility", "ms-settings:easeofaccess-audio"),
    ("Sound", "Captions", "subtitles live accessibility", "ms-settings:easeofaccess-closedcaptioning"),
    ("Focus", "Focus sessions", "timer clock", "ms-settings:focus"),
    ("Keyboard", "Typing", "suggestions swipe", "ms-settings:typing"),
    ("Keyboard", "Mouse", "buttons speed scroll", "ms-settings:mousetouchpad"),
    ("Keyboard", "Touchpad", "gestures", "ms-settings:devices-touchpad"),
    ("Keyboard", "Pen and Windows Ink", "stylus", "ms-settings:pen"),
    ("Keyboard", "Keyboard accessibility", "sticky filter toggle keys", "ms-settings:easeofaccess-keyboard"),
    ("Keyboard", "Speech", "voice access dictation accessibility", "ms-settings:easeofaccess-speechrecognition"),
    ("Keyboard", "Eye control", "accessibility", "ms-settings:easeofaccess-eyecontrol"),
    ("Finder", "AutoPlay", "usb memory card", "ms-settings:autoplay"),
    ("Finder", "USB", "charge", "ms-settings:usb"),
    ("Finder", "Clipboard", "sync across devices", "ms-settings:clipboard"),
    ("Software Update", "Delivery Optimization", "bandwidth limit", "ms-settings:delivery-optimization"),
    ("Software Update", "Windows Insider Program", "beta preview", "ms-settings:windowsinsider"),
    ("Privacy & Security", "Camera, by app", "webcam permission", "ms-settings:privacy-webcam"),
    ("Privacy & Security", "Microphone, by app", "permission", "ms-settings:privacy-microphone"),
    ("Privacy & Security", "Location, by app", "gps permission", "ms-settings:privacy-location"),
    ("Privacy & Security", "Files, by app", "documents pictures permission", "ms-settings:privacy-documents"),
    ("Privacy & Security", "Live glass: allow “Screenshot borders”", "glass dock frame capture", "ms-settings:privacy-graphicscapturewithoutborder"),
    ("Privacy & Security", "Diagnostics and feedback", "telemetry delete data", "ms-settings:privacy-feedback"),
    ("Privacy & Security", "Find my device", "lost laptop", "ms-settings:findmydevice"),
    ("Privacy & Security", "Device encryption", "bitlocker", "ms-settings:deviceencryption"),
    ("Performance", "Game Mode", "gaming", "ms-settings:gaming-gamemode"),
    ("Performance", "Xbox Game Bar", "overlay", "ms-settings:gaming-gamebar"),
    ("Performance", "Captures", "record screen", "ms-settings:gaming-gamedvr"),
];
/// Everything on our pages whose words fit what was typed: page and switch, or page, name and address.
pub fn find(q: &str) -> (Vec<&'static Tweak>, Vec<&'static (&'static str, &'static str, &'static str, &'static str)>) {
    let q = q.trim().to_lowercase();
    let w: Vec<&str> = q.split_whitespace().collect();
    // in English, and as it stands on the screen
    let both = |a: &str, b: &str| if crate::tongue::english() { format!("{a} {b}") } else { format!("{a} {b} {} {}", crate::tongue::tr(a), crate::tongue::tr(b)) };
    let fits = |t: String| { let t = t.to_lowercase(); !w.is_empty() && w.iter().all(|w| t.contains(w)) };
    (ALL.iter().filter(|t| fits(both(t.name, t.sub))).collect(), LINKS.iter().filter(|l| fits(both(l.1, l.2))).collect())
}
pub fn get(id: &str) -> Option<&'static Tweak> {
    ALL.iter().find(|t| t.id == id)
}
/// What still differs from our suggestions.
pub fn advice(on: &[(&'static str, bool)]) -> Vec<(&'static str, bool)> {
    ALL.iter().filter_map(|t| t.want.map(|w| (t.id, w))).filter(|(id, w)| on.iter().any(|x| x.0 == *id && x.1 != *w)).collect()
}
/// Why this computer would be happier in lite mode, if it would.
pub fn low(ram_gb: f32, cores: u32, gpu: &str, gpu_mb: u32) -> Option<String> {
    let soft = gpu.is_empty() || gpu.contains("Basic Render") || gpu.contains("Basic Display");
    if ram_gb > 0. && ram_gb < 6.5 {
        Some(format!("{ram_gb:.0} GB of memory"))
    } else if cores > 0 && cores <= 2 {
        Some(format!("{cores} processor thread{}", if cores == 1 { "" } else { "s" }))
    } else if soft {
        Some("no graphics card driver".into())
    } else if gpu_mb < 300 && cores <= 4 && ram_gb < 9. {
        Some("a small shared graphics chip".into())
    } else {
        None
    }
}
/// `id=1` and `id=0` pairs, as handed to the elevated helper. Anything unknown is refused.
pub fn parse(args: &[String]) -> Option<Vec<(&'static str, bool)>> {
    args.iter().map(|a| {
        let (k, v) = a.split_once('=')?;
        Some((get(k)?.id, match v { "1" => true, "0" => false, _ => return None }))
    }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_tweaks_get_through() {
        let a = |v: &[&str]| parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["nagle=1", "p2p=0"]), Some(vec![("nagle", true), ("p2p", false)]));
        assert!(a(&["nagle=1", "format=1"]).is_none() && a(&["nagle=yes"]).is_none() && a(&["nagle"]).is_none());
    }
    #[test]
    fn settings_are_found_and_unique() {
        let (a, b) = find("sticky keys");
        assert!(a.iter().any(|t| t.id == "sticky") && b.iter().any(|l| l.1 == "Keyboard accessibility"));
        assert!(find("").0.is_empty() && find("uninstall").1[0].1 == "Installed apps");
        let mut ids: Vec<_> = ALL.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
        let pages = crate::views::settings::PANES;
        assert!(ALL.iter().map(|t| t.page).chain(LINKS.iter().map(|l| l.0)).all(|p| pages.iter().any(|x| x.0 == p)));
    }
    #[test]
    fn peer_to_peer_updates_are_advised_off() {
        assert_eq!(get("p2p").unwrap().want, Some(false));
        assert_eq!(advice(&[("p2p", true), ("nagle", true), ("mouse", true)]), vec![("p2p", false)]);
    }
    #[test]
    fn small_computers_get_lite_mode() {
        assert!(low(4., 4, "Intel HD", 128).is_some() && low(16., 2, "NVIDIA", 4096).is_some() && low(16., 8, "Microsoft Basic Render Driver", 0).is_some());
        assert!(low(16., 8, "Intel UHD", 128).is_none() && low(32., 16, "NVIDIA", 8192).is_none());
    }
}
