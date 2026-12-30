//! Keeps opened apps apart from Windows itself. They start without administrator rights and without the powers that
//! reach past the person's own files. One that can't do without them is asked about first, and watched afterwards.
//!
//! It uses nothing but rights that Windows checks anyway, so there is no cost while an app or game runs. Games with
//! an anti-cheat driver, and the launchers that start them, are left exactly as Windows would start them.
use super::shellio::{com, hs};
use std::collections::BTreeSet;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ON: AtomicBool = AtomicBool::new(true);

/// What a shortcut or an entry of the Start menu runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    pub exe: PathBuf,
    pub args: String,
    pub dir: String,
}
#[derive(Debug, PartialEq)]
pub enum Went {
    /// Running, with its number
    Started(u32),
    /// It wants to change the system
    Asks(Way),
    /// Not for us: Windows opens it as always
    Leave,
}
/// Signs of an anti-cheat driver near a game. Those check how the game was started.
const CHEAT: &[&str] = &["easyanticheat", "easyanticheat_eos", "battleye", "beclient", "beservice", "anticheat", "anticheatexpert", "gameguard", "xigncode", "punkbuster", "eaanticheat", "vanguard", "mhyprot", "hoyokprotect", "faceit", "esea", "ricochet", "equ8", "nprotect", "start_protected_game", "wellbia", "tersafe"];
/// Programs that start games, or in which people give orders to Windows themselves.
const FREE: &[&str] = &[
    "steam", "epicgameslauncher", "riotclientservices", "riotclientux", "battle.net", "battle.net launcher", "eadesktop", "ealauncher", "origin", "ubisoftconnect", "upc", "galaxyclient", "gog galaxy", "rockstarlauncher", "launcher", "faceit", "esea", "robloxplayerbeta", "robloxplayerlauncher", "hoyoplay", "playnite.desktopapp", "playnite.fullscreenapp", "heroic", "xboxpcapp", "vmware", "virtualbox", "docker desktop",
    "cmd", "powershell", "pwsh", "wt", "windowsterminal", "conhost", "wezterm-gui", "alacritty", "mintty", "git-bash", "tabby", "hyper", "warp",
];
fn low(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}
/// Left alone, because meddling would do harm.
pub fn free(p: &Path) -> bool {
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    if FREE.contains(&stem.as_str()) || CHEAT.iter().any(|c| stem.contains(c)) {
        return true;
    }
    // the game's folder and up to three above it, not the ones that hold everything
    let mut d = p.parent();
    for _ in 0..4 {
        let Some(x) = d else { break };
        let n = x.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if x.parent().is_none() || matches!(n.as_str(), "program files" | "program files (x86)" | "common" | "programs" | "local" | "roaming" | "downloads" | "desktop" | "documents" | "games" | "steamapps" | "users" | "") {
            break;
        }
        for e in std::fs::read_dir(x).into_iter().flatten().flatten().take(400) {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if CHEAT.iter().any(|c| n.starts_with(c)) {
                return true;
            }
        }
        d = x.parent()
    }
    false
}
/// Windows' own programs look after themselves, and ask by themselves.
fn windows_own(p: &Path) -> bool {
    let l = low(p);
    let w = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()).to_lowercase() + "\\";
    l.starts_with(&w) || l.contains("\\windowsapps\\")
}
/// Follows shortcuts and Start menu entries to the program.
pub fn way(p: &str) -> Option<Way> {
    com();
    let l = p.to_lowercase();
    let exe = |s: &str| s.to_lowercase().ends_with(".exe");
    let own = |e: &Path| e.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    if l.starts_with("shell:") {
        unsafe {
            let i: IShellItem2 = SHCreateItemFromParsingName(&hs(p), None).ok()?;
            let s = |k: &PROPERTYKEY| {
                i.GetString(k).ok().and_then(|p| {
                    let s = p.to_string().ok();
                    windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
            };
            let e = s(&windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath)?;
            const ARGS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x436F2667_14E2_4FEB_B30A_146C53B5B674), pid: 100 };
            let e = PathBuf::from(e);
            return (exe(&low(&e)) && e.is_file()).then(|| Way { dir: own(&e), args: s(&ARGS).unwrap_or_default(), exe: e });
        }
    }
    if l.ends_with(".lnk") {
        use windows::Win32::System::Com::*;
        unsafe {
            let k: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            k.cast::<IPersistFile>().ok()?.Load(&hs(p), STGM_READ).ok()?;
            // a shortcut set to always run with more rights is a wish of its own
            let more = k.cast::<IShellLinkDataList>().and_then(|d| d.GetFlags()).map_or(false, |f| f & 0x2000 != 0);
            let text = |f: &dyn Fn(&mut [u16]) -> Result<()>| {
                let mut b = [0u16; 4096];
                f(&mut b).ok()?;
                Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]))
            };
            let e = text(&|b| k.GetPath(b, std::ptr::null_mut(), 0))?;
            let e = PathBuf::from(e);
            if more || !exe(&low(&e)) || !e.is_file() {
                return None;
            }
            let d = text(&|b| k.GetWorkingDirectory(b)).map(|d| expand(&d)).filter(|d| Path::new(d).is_dir()).unwrap_or_else(|| own(&e));
            return Some(Way { dir: d, args: text(&|b| k.GetArguments(b)).unwrap_or_default(), exe: e });
        }
    }
    let e = PathBuf::from(p);
    (exe(&l) && e.is_file()).then(|| Way { dir: own(&e), args: String::new(), exe: e })
}
pub fn expand(s: &str) -> String {
    let mut b = vec![0u16; 4096];
    let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&hs(s), Some(&mut b)) } as usize;
    if n == 0 || n > b.len() { s.into() } else { String::from_utf16_lossy(&b[..n - 1]) }
}
struct Own(HANDLE);
impl Drop for Own {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
/// Powers a normal app has no business with. Most people's sessions hold only the first few.
const POWERS: &[&str] = &[
    "SeShutdownPrivilege", "SeRemoteShutdownPrivilege", "SeUndockPrivilege", "SeTimeZonePrivilege", "SeSystemtimePrivilege", "SeDebugPrivilege", "SeTakeOwnershipPrivilege", "SeBackupPrivilege", "SeRestorePrivilege", "SeLoadDriverPrivilege", "SeSystemEnvironmentPrivilege", "SeSecurityPrivilege", "SeManageVolumePrivilege", "SeImpersonatePrivilege", "SeTcbPrivilege",
    "SeAssignPrimaryTokenPrivilege", "SeCreateTokenPrivilege", "SeRelabelPrivilege", "SeDelegateSessionUserImpersonatePrivilege",
];
/// The person's own rights, less everything that reaches into the system.
fn token() -> Result<Own> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &mut t)?;
        let t = Own(t);
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let _ = GetTokenInformation(t.0, TokenElevation, Some(&mut e as *mut _ as *mut _), std::mem::size_of_val(&e) as u32, &mut n);
        let gone: Vec<LUID_AND_ATTRIBUTES> = POWERS
            .iter()
            .filter_map(|p| {
                let mut l = LUID::default();
                LookupPrivilegeValueW(None, &hs(p), &mut l).ok().map(|_| LUID_AND_ATTRIBUTES { Luid: l, ..Default::default() })
            })
            .collect();
        let mut admin = [0u8; 68];
        let mut n = admin.len() as u32;
        let sid = PSID(admin.as_mut_ptr() as *mut _);
        CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(sid), &mut n)?;
        let deny = [SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0 }];
        let mut o = HANDLE::default();
        CreateRestrictedToken(t.0, if e.TokenIsElevated != 0 { LUA_TOKEN } else { CREATE_RESTRICTED_TOKEN_FLAGS(0) }, Some(&deny), Some(&gone), None, &mut o)?;
        let o = Own(o);
        if e.TokenIsElevated != 0 {
            // from an administrator's shell the app still gets everyday rights
            let mut m = [0u8; 68];
            let mut n = m.len() as u32;
            let sid = PSID(m.as_mut_ptr() as *mut _);
            CreateWellKnownSid(WinMediumLabelSid, None, Some(sid), &mut n)?;
            let l = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0x20 } };
            SetTokenInformation(o.0, TokenIntegrityLevel, &l as *const _ as *const _, std::mem::size_of_val(&l) as u32 + GetLengthSid(sid))?;
            // What such a shell makes belongs to the administrators, and only they may touch it. An app without their
            // rights would be locked out of its own console and shared memory, so its things belong to the person.
            let mut b = [0u64; 32];
            let mut n = 0;
            GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as *mut _), 256, &mut n)?;
            let me = (*(b.as_ptr() as *const TOKEN_USER)).User.Sid;
            let mut y = [0u8; 68];
            let mut n = y.len() as u32;
            let system = PSID(y.as_mut_ptr() as *mut _);
            CreateWellKnownSid(WinLocalSystemSid, None, Some(system), &mut n)?;
            let mut acl = [0u32; 128];
            let list = acl.as_mut_ptr() as *mut ACL;
            InitializeAcl(list, 512, ACL_REVISION)?;
            for who in [me, system] {
                AddAccessAllowedAce(list, ACL_REVISION, 0x1000_0000, who)?
            }
            SetTokenInformation(o.0, TokenOwner, &TOKEN_OWNER { Owner: me } as *const _ as *const _, std::mem::size_of::<TOKEN_OWNER>() as u32)?;
            SetTokenInformation(o.0, TokenDefaultDacl, &TOKEN_DEFAULT_DACL { DefaultDacl: list } as *const _ as *const _, std::mem::size_of::<TOKEN_DEFAULT_DACL>() as u32)?;
        }
        Ok(o)
    }
}
/// Some apps register folders of their own that belong in front of PATH, as Windows does when opening them.
fn path_of(exe: &Path) -> Option<String> {
    let k = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{}", exe.file_name()?.to_string_lossy());
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|r| {
        let mut b = [0u16; 2048];
        let mut n = std::mem::size_of_val(&b) as u32;
        unsafe { RegGetValueW(r, &hs(&k), w!("Path"), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.ok().ok()?;
        Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?])).filter(|s| !s.is_empty())
    })
}
fn surroundings(first: &str) -> Vec<u16> {
    let mut l: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os().collect();
    for v in &mut l {
        if v.0.eq_ignore_ascii_case("PATH") {
            let mut p = std::ffi::OsString::from(format!("{};", first.trim_end_matches(';')));
            p.push(&v.1);
            v.1 = p
        }
    }
    l.sort_by_key(|v| v.0.to_string_lossy().to_uppercase());
    let mut o = vec![];
    for (k, v) in l {
        o.extend(k.encode_wide());
        o.push('=' as u16);
        o.extend(v.encode_wide());
        o.push(0)
    }
    o.push(0);
    o
}
/// Starts a program with only everyday rights.
pub fn start(w: &Way) -> Went {
    let Ok(t) = token() else { return Went::Leave };
    let mut line: Vec<u16> = format!("\"{}\"{}{}", w.exe.display(), if w.args.is_empty() { "" } else { " " }, w.args).encode_utf16().chain([0]).collect();
    let env = path_of(&w.exe).map(|p| surroundings(&p));
    unsafe {
        // no program parts from other computers or from places a web page can write to
        let far = {
            let e = w.exe.to_string_lossy();
            e.starts_with("\\\\") || windows::Win32::Storage::FileSystem::GetDriveTypeW(&hs(e.get(..3).unwrap_or(""))) == 4
        };
        // a program that lives on another computer itself keeps its parts
        let policy: u64 = if far { 1 << 56 } else { (1 << 52) | (1 << 56) };
        let mut n = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut n);
        let mut room = vec![0u8; n.max(1)];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr() as *mut _);
        let more = InitializeProcThreadAttributeList(Some(list), 1, None, &mut n).is_ok() && UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize, Some(&policy as *const _ as *const _), 8, None, None).is_ok();
        let mut s = STARTUPINFOEXW::default();
        s.StartupInfo.cb = if more { std::mem::size_of::<STARTUPINFOEXW>() } else { std::mem::size_of::<STARTUPINFOW>() } as u32;
        s.StartupInfo.dwFlags = STARTF_USESHOWWINDOW;
        s.StartupInfo.wShowWindow = SW_SHOWNORMAL.0 as u16;
        s.lpAttributeList = list;
        let mut p = PROCESS_INFORMATION::default();
        let flags = CREATE_UNICODE_ENVIRONMENT | CREATE_DEFAULT_ERROR_MODE | CREATE_NEW_PROCESS_GROUP | if more { EXTENDED_STARTUPINFO_PRESENT } else { PROCESS_CREATION_FLAGS(0) };
        let dir = hs(&w.dir);
        let r = CreateProcessAsUserW(Some(t.0), &hs(&w.exe.to_string_lossy()), Some(PWSTR(line.as_mut_ptr())), None, None, false, flags, env.as_ref().map(|e| e.as_ptr() as *const _), if w.dir.is_empty() { PCWSTR::null() } else { PCWSTR(dir.as_ptr()) }, &s.StartupInfo, &mut p);
        if more {
            DeleteProcThreadAttributeList(list)
        }
        match r {
            Ok(_) => {
                let _ = AllowSetForegroundWindow(p.dwProcessId);
                let _ = (CloseHandle(p.hProcess), CloseHandle(p.hThread));
                Went::Started(p.dwProcessId)
            }
            Err(e) if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() => Went::Asks(w.clone()),
            Err(_) => Went::Leave,
        }
    }
}
/// Called for everything opened from Simple Shell.
pub fn open(p: &str, trusted: impl Fn(&Path) -> bool) -> Went {
    if !ON.load(Relaxed) {
        return Went::Leave;
    }
    let Some(w) = way(p) else { return Went::Leave };
    if windows_own(&w.exe) || free(&w.exe) || trusted(&w.exe) {
        return Went::Leave;
    }
    start(&w)
}

// ---------------------------------------------------------------- after a yes

/// What a program with full rights could have changed for good, in brief.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Services and drivers, by their display names
    pub services: BTreeSet<(String, bool)>,
    pub hosts: u64,
}
pub fn state() -> State {
    let mut o = State::default();
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Services"), None, KEY_READ, &mut k).is_ok() {
            for i in 0.. {
                let mut b = [0u16; 256];
                let mut n = 256;
                if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                    break;
                }
                let name = String::from_utf16_lossy(&b[..n as usize]);
                let (mut t, mut z) = (0u32, 4u32);
                let _ = RegGetValueW(k, &hs(&name), w!("Type"), RRF_RT_REG_DWORD, None, Some(&mut t as *mut _ as *mut _), Some(&mut z));
                // per-person copies of services come and go by themselves
                if t & 0x3b != 0 && t & 0xc0 == 0 {
                    o.services.insert((name, t & 3 != 0));
                }
            }
            let _ = RegCloseKey(k);
        }
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let w = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    std::fs::read(Path::new(&w).join("System32\\drivers\\etc\\hosts")).unwrap_or_default().hash(&mut h);
    o.hosts = h.finish();
    o
}
/// What was added, in words. Empty when nothing was.
pub fn change(a: &State, b: &State) -> String {
    let new: Vec<_> = b.services.difference(&a.services).collect();
    let names = |drv: bool| new.iter().filter(|s| s.1 == drv).map(|s| s.0.as_str()).collect::<Vec<_>>();
    let mut o = vec![];
    for (l, what) in [(names(false), "background service"), (names(true), "driver")] {
        match l.len() {
            0 => {}
            1 => o.push(format!("a {what} ({})", l[0])),
            n => o.push(format!("{n} {what}s ({})", l[..n.min(3)].join(", "))),
        }
    }
    if a.hosts != b.hosts {
        o.push("changes to where web addresses lead".into())
    }
    o.join(" and ")
}
/// Opens a program the person trusts, as Windows normally would, and reports what it left in the system.
pub fn trusted(w: &Way, done: impl FnOnce(String) + Send + 'static) {
    let before = state();
    let (f, a, d) = (hs(&w.exe.to_string_lossy()), hs(&w.args), hs(&w.dir));
    let mut i = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("open"), lpFile: PCWSTR(f.as_ptr()), lpParameters: PCWSTR(a.as_ptr()), lpDirectory: PCWSTR(d.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    if unsafe { ShellExecuteExW(&mut i) }.is_err() || i.hProcess.is_invalid() {
        return;
    }
    let h = i.hProcess.0 as usize;
    let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
        let h = Own(HANDLE(h as *mut _));
        // installers often hand over to a second program, so a little longer
        unsafe { WaitForSingleObject(h.0, 30 * 60_000) };
        std::thread::sleep(std::time::Duration::from_secs(20));
        let c = change(&before, &state());
        if !c.is_empty() {
            done(c)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn room(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ss-apart-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn games_are_left_alone() {
        let d = room("games");
        let g = d.join("Shooter\\Binaries\\Win64");
        std::fs::create_dir_all(&g).unwrap();
        std::fs::write(g.join("shooter.exe"), "").unwrap();
        assert!(!free(&g.join("shooter.exe")));
        std::fs::create_dir_all(d.join("Shooter\\EasyAntiCheat")).unwrap();
        assert!(free(&g.join("shooter.exe")));
        assert!(free(Path::new("C:\\x\\Steam.exe")) && !free(Path::new("C:\\x\\Discord.exe")));
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn what_changed() {
        let a = State { services: [("A".to_string(), false)].into(), hosts: 1 };
        let mut b = a.clone();
        assert_eq!(change(&a, &b), "");
        b.services.extend([("Thing".to_string(), false), ("X".to_string(), true)]);
        b.hosts = 2;
        assert_eq!(change(&a, &b), "a background service (Thing) and a driver (X) and changes to where web addresses lead");
    }
    /// Runs a command the way opened apps run and returns what it said.
    fn say(d: &Path, c: &str) -> String {
        let s = std::env::var("ComSpec").unwrap_or("C:\\Windows\\System32\\cmd.exe".into());
        let o = d.join("out.txt");
        let _ = std::fs::remove_file(&o);
        std::fs::write(d.join("say.bat"), format!("@echo off\r\n({c}) > out.txt 2>&1\r\necho end>> out.txt\r\n")).unwrap();
        let w = Way { exe: s.into(), args: "/c say.bat".into(), dir: d.to_string_lossy().into() };
        let r = start(&w);
        assert!(matches!(r, Went::Started(_)), "{r:?}");
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let t = std::fs::read_to_string(&o).unwrap_or_default();
            if t.trim_end().ends_with("end") {
                return t;
            }
        }
        panic!("no answer from {c}")
    }
    #[test]
    fn opened_apps_cannot_reach_the_system() {
        let d = room("rights");
        // their own files work
        assert!(say(&d, &format!("echo hello>\"{}\"", d.join("mine.txt").display())).trim() == "end" && d.join("mine.txt").exists());
        if std::env::var_os("SS_WINE").is_some() {
            return; // Wine doesn't check rights
        }
        // Windows' folder doesn't, even from an administrator's session as on GitHub
        let w = std::env::var("WINDIR").unwrap();
        let t = say(&d, &format!("echo x>\"{w}\\System32\\ss-test.txt\""));
        assert!(t.to_lowercase().contains("denied") && !Path::new(&w).join("System32\\ss-test.txt").exists(), "{t}");
        let t = say(&d, "whoami /priv & whoami /groups");
        assert!(!t.contains("SeShutdownPrivilege") && !t.contains("SeDebugPrivilege") && !t.contains("High Mandatory"), "{t}");
        assert!(t.contains("SeChangeNotifyPrivilege"), "{t}");
        let t = say(&d, "reg add HKLM\\Software\\SsTest /f");
        assert!(t.to_lowercase().contains("denied"), "{t}");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn starts_what_shortcuts_lead_to() {
        let s = std::env::var("ComSpec").unwrap_or("C:\\Windows\\System32\\cmd.exe".into());
        assert_eq!(way(&s).unwrap().exe, PathBuf::from(&s));
        assert!(way("C:\\nowhere\\x.exe").is_none() && way("https://example.com").is_none());
        assert_eq!(open(&s, |_| false), Went::Leave);
    }
}
