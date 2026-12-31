//! What Is This?: what a window belongs to, said in plain words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The window, 0 for something without one
    pub id: isize,
    pub pid: u32,
    pub key: String,
    pub app: String,
    pub exe: String,
    pub title: String,
    /// What the maker says it is
    pub about: String,
    /// Who signed it: not looked at yet, nobody, or a name
    pub maker: Option<Option<String>>,
    /// Memory of the whole app in bytes, how many programs that is, and seconds since it started
    pub mem: u64,
    pub parts: u32,
    pub age: Option<u64>,
    /// It runs with more rights than we have
    pub high: bool,
    /// Bytes of the program's own folder
    pub size: Option<u64>,
    /// Where it is on the screen, in pixels
    pub rect: (i32, i32, i32, i32),
}
/// What can happen when it is closed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Safe { Yes, Ask, No }

/// Programs people meet and wonder about: file name, what it is, and whether closing it does harm.
const KNOWN: &[(&str, &str, Safe)] = &[
    ("dwm", "The part of Windows that puts every window on the screen.", Safe::No),
    ("explorer", "Windows' own desktop and File Explorer.", Safe::No),
    ("csrss", "A part of Windows that has to run.", Safe::No),
    ("winlogon", "The part of Windows that signs you in.", Safe::No),
    ("lockapp", "Windows' own lock screen. It waits in the background and uses almost nothing.", Safe::No),
    ("logonui", "The screen where Windows asks for your password.", Safe::No),
    ("consent", "Windows is asking whether a program may change your PC. Read it carefully before you answer.", Safe::Ask),
    ("svchost", "A helper that runs services of Windows.", Safe::No),
    ("textinputhost", "Windows' keyboard on the screen, with emoji and the clipboard. Windows opens it again when it is needed.", Safe::Yes),
    ("applicationframehost", "The frame around apps from the Microsoft Store. Closing it closes those apps.", Safe::Ask),
    ("shellexperiencehost", "Windows' own panels, such as the clock and notifications.", Safe::Yes),
    ("startmenuexperiencehost", "Windows' own Start menu.", Safe::Yes),
    ("searchhost", "Windows' own search.", Safe::Yes),
    ("searchapp", "Windows' own search.", Safe::Yes),
    ("widgets", "The widgets of Windows: weather and news.", Safe::Yes),
    ("widgetservice", "The widgets of Windows: weather and news.", Safe::Yes),
    ("phoneexperiencehost", "Phone Link, which joins a phone to Windows.", Safe::Yes),
    ("runtimebroker", "Watches what Store apps are allowed to do.", Safe::Ask),
    ("systemsettings", "The Settings app of Windows.", Safe::Yes),
    ("securityhealthsystray", "The sign of Windows Security. Your protection goes on without it.", Safe::Yes),
    ("securityhealthhost", "Windows Security.", Safe::Yes),
    ("smartscreen", "Windows' check of programs from the internet.", Safe::No),
    ("taskmgr", "Windows' Task Manager.", Safe::Yes),
    ("rundll32", "Windows is running one part of a program for somebody. The title of the window says more than the name.", Safe::Ask),
    ("dllhost", "Windows is running one part of a program for somebody.", Safe::Ask),
    ("conhost", "The black window that text programs run in. Closing it ends what runs inside.", Safe::Ask),
    ("windowsterminal", "Windows' Terminal. Closing it ends what runs inside.", Safe::Ask),
    ("cmd", "The command prompt. Closing it ends what runs inside. If you didn't open it, look at what it says first.", Safe::Ask),
    ("powershell", "A window for commands. Closing it ends what runs inside. If you didn't open it, look at what it says first.", Safe::Ask),
    ("wscript", "Windows is running a script, a small program made of text. If you didn't start one, find out where it comes from.", Safe::Ask),
    ("mshta", "A web page that runs as a program. Few honest programs still do this. If you didn't start it, close it.", Safe::Yes),
    ("msiexec", "Windows is installing or removing a program. Let it finish.", Safe::No),
    ("setup", "Something is being installed. Let it finish, or use its own Cancel button.", Safe::Ask),
    ("werfault", "A program has stopped working, and Windows is making a report about it.", Safe::Yes),
    ("onedrive", "Keeps files in step with Microsoft's cloud. Without it, files wait until it runs again.", Safe::Yes),
    ("msedgewebview2", "A piece of Microsoft Edge that other apps show pages with.", Safe::Ask),
    ("gamebar", "Windows' Game Bar.", Safe::Yes),
    ("snippingtool", "Windows' tool for pictures of the screen.", Safe::Yes),
    ("magnify", "Windows' magnifier.", Safe::Yes),
    ("osk", "Windows' keyboard on the screen.", Safe::Yes),
    ("narrator", "Reads aloud what is on the screen.", Safe::Yes),
    ("ctfmon", "Lets you type in every language.", Safe::No),
];
fn stem(exe: &str) -> String {
    let f = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    f.strip_suffix(".exe").unwrap_or(&f).to_string()
}
impl Facts {
    pub fn windows(&self) -> bool {
        let e = self.exe.to_lowercase();
        matches!(&self.maker, Some(Some(m)) if m.starts_with("Microsoft Windows")) || e.get(1..).is_some_and(|e| e.starts_with(":\\windows\\") && !e.starts_with(":\\windows\\temp\\"))
    }
    pub fn ours(&self) -> bool { self.exe.is_empty() && self.pid == 0 }
    /// One or two sentences about it.
    pub fn says(&self) -> String {
        if self.ours() { return if self.about.is_empty() { "A part of SimpleOS.".into() } else { self.about.clone() } }
        let s = stem(&self.exe);
        // the names are Windows' own only where Windows keeps its programs: anybody can call a file "svchost"
        let place = self.exe.to_lowercase();
        let true_name = self.windows() || place.contains("\\windowsapps\\") || place.contains("\\microsoft\\") || matches!(&self.maker, Some(Some(m)) if m.starts_with("Microsoft"));
        if let Some(k) = KNOWN.iter().find(|k| k.0 == s) {
            if true_name || k.0 == "setup" { return k.1.into() }
            if self.maker.is_some() { return format!("It is called like a part of Windows, but it isn't one. Be careful with it, and let SimpleOS Defender look at {s}.exe.") }
        }
        if !self.about.is_empty() && !self.about.eq_ignore_ascii_case(&self.app) { return format!("It calls itself “{}”.", self.about) }
        String::new()
    }
    pub fn fake(&self) -> bool { self.says().starts_with("It is called like") }
    pub fn safe(&self) -> Safe {
        if self.ours() { return Safe::Yes }
        if self.fake() { return Safe::Yes }
        KNOWN.iter().find(|k| k.0 == stem(&self.exe)).map_or(Safe::Yes, |k| k.2)
    }
    pub fn close(&self) -> &'static str {
        if self.ours() { return "" }
        if self.high { return "It runs as administrator, so only Windows can close it." }
        if self.fake() { return "Close it, and have it checked." }
        match self.safe() {
            Safe::Yes if self.windows() && KNOWN.iter().any(|k| k.0 == stem(&self.exe)) => "Safe to close. Windows opens it again when it is needed.",
            Safe::Yes => "Safe to close. It is asked to save your work first.",
            Safe::Ask => "Close it only if you know what it is doing.",
            Safe::No => "Leave it open. Windows needs it.",
        }
    }
    pub fn made(&self) -> String {
        match &self.maker {
            None => "Looking…".into(),
            Some(Some(m)) => m.clone(),
            Some(None) => "Unknown, because it isn't signed".into(),
        }
    }
}
pub fn since(s: u64) -> String {
    let n = |v: u64, w: &str| if v == 1 { format!("1 {w}") } else { format!("{v} {w}s") };
    match s { 0..60 => "less than a minute".into(), 60..3600 => n(s / 60, "minute"), 3600..86_400 => n(s / 3600, "hour"), _ => n(s / 86_400, "day") }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn f(exe: &str, maker: Option<&str>) -> Facts { Facts { exe: exe.into(), pid: 5, maker: Some(maker.map(String::from)), ..Default::default() } }
    #[test]
    fn only_windows_own_get_the_trust() {
        let real = f("C:\\Windows\\System32\\svchost.exe", Some("Microsoft Windows Publisher"));
        assert!(real.safe() == Safe::No && !real.fake());
        let odd = f("C:\\Users\\me\\AppData\\svchost.exe", None);
        assert!(odd.fake() && odd.safe() == Safe::Yes);
        // still looking: no alarm yet
        assert!(!Facts { maker: None, ..odd }.fake());
        assert_eq!(f("C:\\Program Files\\Paper\\paper.exe", Some("Paper Inc.")).safe(), Safe::Yes);
        assert_eq!((since(59), since(60), since(7300), since(90_000)), ("less than a minute".into(), "1 minute".into(), "2 hours".into(), "1 day".into()))
    }
}
