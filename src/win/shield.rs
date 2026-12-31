//! SimpleOS Defender on Windows: looks at new files and at programs before they start, keeps the quarantine,
//! and notices when something adds itself to start-up. It runs beside Windows' own antivirus and asks it too.
use super::shellio::{com, hs};
use super::{Tx, Upd};
use crate::config::dir;
use crate::shield::{self, Facts, Finding};
use crate::cure;
use crate::sys::{Boxed, Cmd, Doubt, Guard, Popup, Shield, Stranger};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Registry::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Threading::*;

/// Files up to this size are read whole; of larger ones only the beginning.
const WHOLE: u64 = 300 << 20;

// The settings, for threads that don't see the configuration
pub static ON: AtomicBool = AtomicBool::new(true);
pub static STARTUP: AtomicBool = AtomicBool::new(true);
pub static ONLINE: AtomicBool = AtomicBool::new(false);
pub static UNSIGNED: AtomicBool = AtomicBool::new(true);
/// A game or film fills the screen: everything that can wait does.
pub static CALM: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// Questions asked since the last check of folders began
static ASKED: AtomicU32 = AtomicU32::new(0);

enum Job {
    /// Appeared or changed in a watched folder
    Seen(PathBuf),
    Do(Guard),
}
static HUB: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
static OUT: OnceLock<Tx> = OnceLock::new();

/// What is remembered between runs.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    /// Fingerprints the person decided to keep
    allowed: HashSet<String>,
    /// Start-up entries seen so far; empty before the first look
    starts: Vec<String>,
    log: Vec<(String, String)>,
    checked: u64,
    /// Apps that may change the system without a question
    trusted: Vec<String>,
    /// Fingerprints of unsigned programs that were opened once
    met: HashSet<String>,
    /// Scheduled tasks have been learned
    tasks: bool,
}
static MEMORY: Mutex<Option<Memory>> = Mutex::new(None);
fn remember<T>(f: impl FnOnce(&mut Memory) -> T) -> T {
    let mut m = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    let m = m.get_or_insert_with(|| std::fs::read(dir().join("defender.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    f(m)
}
fn keep() {
    let s = remember(|m| serde_json::to_vec(m).unwrap_or_default());
    let t = dir().join("defender.json.tmp");
    if std::fs::write(&t, s).is_ok() {
        let _ = std::fs::rename(t, dir().join("defender.json"));
    }
}
fn note(s: String) {
    remember(|m| {
        m.log.insert(0, (chrono::Local::now().format("%b %-d, %-I:%M %p").to_string(), s));
        m.log.truncate(60)
    });
    keep();
    show()
}
fn tell(f: impl FnOnce(&mut Shield) + Send + 'static) {
    if let Some(t) = OUT.get() {
        t.send(Upd::Shield(Box::new(f)))
    }
}
/// Sends the current state to Settings.
fn show() {
    let (log, checked, trusted) = remember(|m| (m.log.clone(), m.checked, m.trusted.clone()));
    let boxed = boxes();
    let key = key_file().exists();
    tell(move |s| {
        (s.log, s.checked, s.boxed, s.key, s.trusted) = (log, checked, boxed, key, trusted);
    })
}

// ---------------------------------------------------------------- looking at a file

struct Known {
    size: u64,
    time: SystemTime,
    found: Finding,
    sha: String,
}
static SEEN: Mutex<Option<HashMap<PathBuf, Known>>> = Mutex::new(None);
fn env(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).map(PathBuf::from)
}
/// Whether only Windows and administrators can change what is there.
fn guarded(p: &Path) -> bool {
    let l = p.to_string_lossy().to_lowercase();
    ["WINDIR", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().filter_map(|n| env(n)).any(|d| l.starts_with(&(d.to_string_lossy().to_lowercase() + "\\"))) && !l.contains("\\temp\\") && !l.contains("\\tasks\\")
}
pub fn sha(d: &[u8]) -> String {
    Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect()
}
/// Who signed a file, if Windows trusts the signature. Asks nobody on the internet.
pub fn signer(p: &Path) -> Option<String> {
    let f = hs(&p.to_string_lossy());
    let mut i = WINTRUST_FILE_INFO { cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(f.as_ptr()), ..Default::default() };
    let mut d = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut i },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut a = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let ok = WinVerifyTrust(HWND(-1isize as *mut _), &mut a, &mut d as *mut _ as *mut _) == 0;
        let name = ok.then(|| {
            let pd = WTHelperProvDataFromStateData(d.hWVTStateData);
            let s = if pd.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(pd, 0, false, 0) };
            let c = if s.is_null() { std::ptr::null_mut() } else { WTHelperGetProvCertFromChain(s, 0) };
            if c.is_null() {
                return "a known publisher".to_string();
            }
            let mut n = [0u16; 200];
            let l = CertGetNameStringW((*c).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut n));
            String::from_utf16_lossy(&n[..(l as usize).saturating_sub(1)])
        });
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(-1isize as *mut _), &mut a, &mut d as *mut _ as *mut _);
        name
    }
}
/// A function of Windows that slimmed-down versions may lack.
unsafe fn find(dll: PCWSTR, name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    let l = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
    GetProcAddress(l, name)
}
/// Asks the antivirus Windows uses, whichever it is, about these contents.
fn installed_av(name: &str, d: &[u8]) -> bool {
    type Ctx = *mut core::ffi::c_void;
    type Init = unsafe extern "system" fn(PCWSTR, *mut Ctx) -> HRESULT;
    type Scan = unsafe extern "system" fn(Ctx, *const u8, u32, PCWSTR, Ctx, *mut i32) -> HRESULT;
    type Done = unsafe extern "system" fn(Ctx);
    unsafe {
        let l = w!("amsi.dll");
        let (Some(init), Some(scan), Some(done)) = (find(l, s!("AmsiInitialize")), find(l, s!("AmsiScanBuffer")), find(l, s!("AmsiUninitialize"))) else { return false };
        // the shapes Microsoft documents for the Antimalware Scan Interface
        let (init, scan, done): (Init, Scan, Done) = (std::mem::transmute(init), std::mem::transmute(scan), std::mem::transmute(done));
        let mut c = std::ptr::null_mut();
        if init(w!("SimpleOS Defender"), &mut c).is_err() {
            return false;
        }
        let mut r = 0;
        let ok = scan(c, d.as_ptr(), d.len() as u32, PCWSTR(hs(name).as_ptr()), std::ptr::null_mut(), &mut r).is_ok();
        done(c);
        ok && r >= 32768
    }
}
/// Looks at one file. Answers at once for one that hasn't changed since the last time.
pub fn check(p: &Path, ask_av: bool) -> (Finding, String) {
    let Ok(m) = std::fs::metadata(p) else { return Default::default() };
    let time = m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    if !m.is_file() || m.len() == 0 {
        return Default::default();
    }
    if let Some(k) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.get(p)) {
        if (k.size, k.time) == (m.len(), time) {
            let allowed = remember(|r| r.allowed.contains(&k.sha));
            return (if allowed { Finding::default() } else { k.found.clone() }, k.sha.clone());
        }
    }
    let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut facts = Facts { name: name.clone(), signer: None, system: guarded(p) };
    let r = (|| -> std::io::Result<(Finding, String)> {
        use std::os::windows::fs::OpenOptionsExt;
        let f = std::fs::OpenOptions::new().read(true).share_mode(7).open(p)?;
        // SAFETY: a file changing under the map can only change what is read, and nothing here trusts it
        let map = unsafe { memmap2::MmapOptions::new().len(m.len().min(WHOLE) as usize).map(&f)? };
        let h = sha(&map);
        if remember(|r| r.allowed.contains(&h)) {
            return Ok((Finding::default(), h));
        }
        let mut v = shield::judge(&facts, &map);
        if cure::is_discord_start(&p.to_string_lossy()) && cure::discord_changed(&String::from_utf8_lossy(&map)).1 {
            v = Finding { score: 90, why: vec!["Something was added to Discord that can send your account to a stranger".into()], sure: false, changed: true }
        }
        if v.score > 0 && !v.sure {
            facts.signer = signer(p);
            if facts.signer.is_some() {
                v = shield::judge(&facts, &map)
            }
        }
        if !v.sure && ask_av && !facts.system && map.len() <= 64 << 20 && installed_av(&name, &map) {
            v = Finding::known("Your PC's antivirus recognizes it as harmful")
        }
        Ok((v, h))
    })();
    let Ok((found, h)) = r else { return Default::default() };
    let mut s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let s = s.get_or_insert_with(HashMap::new);
    if s.len() > 20_000 {
        s.clear()
    }
    s.insert(p.into(), Known { size: m.len(), time, found: found.clone(), sha: h.clone() });
    remember(|r| r.checked += 1);
    (found, h)
}
fn label(p: &Path) -> String {
    p.file_name().map_or(p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}
fn reasons(f: &Finding) -> String {
    f.why.iter().take(3).map(|w| format!("{w}.")).collect::<Vec<_>>().join(" ")
}

/// Called before SimpleOS opens something. False when it must not start, or not yet.
pub fn gate(p: &str) -> bool {
    if !ON.load(Relaxed) {
        return true;
    }
    let mut p = PathBuf::from(p);
    if shield::ending(&p.to_string_lossy()) == "lnk" {
        match target(&p) {
            Some(t) => p = t,
            None => return true, // Store apps and the like, which Windows keeps apart itself
        }
    }
    if !shield::runs(&p.to_string_lossy()) || guarded(&p) {
        return true;
    }
    let (f, h) = check(&p, true);
    if f.bad() && !f.changed {
        away(&p, &f);
        return false;
    }
    if f.odd() {
        let path = p.to_string_lossy().into_owned();
        if let Some(t) = OUT.get() {
            t.send(Upd::Pop(Popup::Choice(
                format!("“{}” looks unsafe", label(&p)),
                format!("{} {}", reasons(&f), if f.changed { "Repairing takes out what was added and leaves the app and its settings alone." } else { "If you don't know where it came from, put it in quarantine. You can bring it back at any time." }),
                if f.changed { "Repair" } else { "Quarantine" }.into(),
                Box::new(Cmd::Guard(if f.changed { Guard::Cure(path.clone()) } else { Guard::Box(path.clone()) })),
                "Open Anyway".into(),
                Box::new(Cmd::Guard(Guard::OpenAnyway(path, h))),
            )))
        }
        return false;
    }
    // nothing is wrong with it, but nobody vouches for it either
    if let Some(from) = web_note(&p) {
        if !h.is_empty() && !remember(|m| m.met.contains(&h)) && signer(&p).is_none() {
            if UNSIGNED.load(Relaxed) {
                if let Some(t) = OUT.get() {
                    let size = std::fs::metadata(&p).map_or(0, |m| m.len());
                    t.send(Upd::Pop(Popup::Stranger(Box::new(Stranger { path: p.to_string_lossy().into(), name: label(&p), sha: h, from, size }))))
                }
                return false;
            }
            meet(&p, h)
        }
    }
    true
}
/// The site a file was downloaded from, empty where only that it was downloaded is known.
fn web_note(p: &Path) -> Option<String> {
    let b = std::fs::read(format!("{}:Zone.Identifier", p.display())).ok()?;
    shield::origin(&String::from_utf8_lossy(&b[..b.len().min(8192)]))
}
/// The person said yes. The program is remembered by its fingerprint, and Windows doesn't have to ask the same again:
/// its note goes, as with “Unblock” in a file's properties. A changed file has another fingerprint and is asked about.
fn meet(p: &Path, h: String) {
    let same = std::fs::read(p).map_or(false, |d| sha(&d[..d.len().min(WHOLE as usize)]) == h);
    if same {
        remember(|m| m.met.insert(h));
        keep();
        let _ = std::fs::remove_file(format!("{}:Zone.Identifier", p.display()));
    }
}
/// Opens an app apart from the system where that is possible. False leaves it to Windows.
pub fn apart(p: &str) -> bool {
    use super::apart::*;
    let same = |a: &str, b: &Path| a.eq_ignore_ascii_case(&b.to_string_lossy());
    match open(p, |e| remember(|m| m.trusted.iter().any(|t| same(t, e)))) {
        Went::Started(_) => true,
        Went::Leave => false,
        Went::Asks(w) => {
            let n = label(&w.exe);
            let by = match signer(&w.exe) {
                Some(s) => format!("Its maker, {s}, has signed it."),
                None => "Nobody has signed it, so there is no telling who made it.".into(),
            };
            let (e, a, d) = (w.exe.to_string_lossy().into_owned(), w.args, w.dir);
            if let Some(t) = OUT.get() {
                t.send(Upd::Pop(Popup::Choice(
                    "Are you SURE you trust this?".into(),
                    format!("“{n}” wants to change Windows itself, which can affect everything on your PC. {by} SimpleOS Defender will tell you what it leaves behind."),
                    "Open".into(),
                    Box::new(Cmd::Guard(Guard::Trust(e.clone(), a.clone(), d.clone(), false))),
                    "Always Open".into(),
                    Box::new(Cmd::Guard(Guard::Trust(e, a, d, true))),
                )))
            }
            true
        }
    }
}
/// Where a shortcut leads, and what it adds to that.
fn link(p: &Path) -> Option<(String, String)> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    let t = target(p)?;
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&hs(&p.to_string_lossy()), STGM_READ).ok()?;
        let mut b = [0u16; 2048];
        l.GetArguments(&mut b).ok()?;
        Some((t.to_string_lossy().into(), String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?])))
    }
}
/// Takes away whatever a shortcut adds.
fn plain_link(p: &Path) -> bool {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    com();
    unsafe {
        let Ok(l) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return false };
        let Ok(f) = l.cast::<IPersistFile>() else { return false };
        let n = hs(&p.to_string_lossy());
        f.Load(&n, STGM_READWRITE).is_ok() && l.SetArguments(w!("")).is_ok() && f.Save(&n, true).is_ok()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mend {
    Done,
    /// Can't be shown to be the original again
    Unproven,
    Denied,
}
/// Repairs an app: puts back what its maker shipped where that can be proven, and otherwise takes out only the
/// one file that was changed. The rest of the app and everything it has saved stay as they are.
fn mend(p: &Path) {
    let name = label(p);
    let file = p.to_string_lossy().into_owned();
    if shield::ending(&file) == "lnk" {
        let ok = plain_link(p);
        note(format!("{} the shortcut “{name}”", if ok { "Repaired" } else { "Couldn't repair" }));
        return if ok { say(format!("“{name}” is repaired"), "The shortcut opens only your browser again.".into()) } else { say(format!("“{name}” couldn't be repaired"), "Delete this shortcut and make a new one.".into()) };
    }
    end(p);
    if cure::is_discord_start(&file) {
        let kept = Finding { score: 90, why: vec!["Was added to Discord".into()], ..Default::default() };
        if put(p, &kept).is_ok() && std::fs::write(p, cure::DISCORD).is_ok() {
            note("Took something out of Discord".into());
            return say("Discord is repaired".into(), "What was added is in quarantine. Change your Discord password now, because it may have been sent.".into());
        }
        return say("Discord couldn't be repaired".into(), "Close Discord and try again.".into());
    }
    let mut r = repair(p);
    if r == Mend::Denied {
        // files for all users need an administrator
        if let Ok(h) = super::update::elevated(&format!("--repair-app \"{file}\"")) {
            let mut c = 1;
            unsafe {
                WaitForSingleObject(h, 120_000);
                let _ = GetExitCodeProcess(h, &mut c);
                let _ = CloseHandle(h);
            }
            r = match c {
                0 => Mend::Done,
                3 => Mend::Unproven,
                _ => Mend::Denied,
            }
        }
    }
    match r {
        Mend::Done => {
            note(format!("Repaired “{name}”"));
            say(format!("“{name}” is repaired"), "What was added is gone. The file is again exactly what its maker signed, and your settings weren't touched.".into())
        }
        Mend::Unproven => {
            let (f, _) = check(p, false);
            match put(p, &f) {
                Ok(_) => {
                    note(format!("Took “{name}” out of its app"));
                    if let Some(t) = OUT.get() {
                        t.send(Upd::Pop(Popup::Alert(format!("“{name}” is in quarantine"), "Too much of this file was changed to put it right again. Only this file was taken out. Repair or reinstall the app to get a clean one; your settings stay.".into(), "Open Apps".into(), Box::new(Cmd::Uri("ms-settings:appsfeatures".into())))))
                    }
                }
                Err(e) => say(format!("“{name}” couldn't be repaired"), format!("Repair or reinstall its app in Settings > Apps. {e}")),
            }
        }
        Mend::Denied => say(format!("“{name}” wasn't changed"), "Close the app and try again, and allow the change when Windows asks.".into()),
    }
}
fn repair(p: &Path) -> Mend {
    let Ok(d) = std::fs::read(p) else { return Mend::Denied };
    let Some(good) = cure::cure(&d) else { return Mend::Unproven };
    let new = p.with_extension("repaired");
    if std::fs::write(&new, &good).is_err() {
        return Mend::Denied;
    }
    // the fingerprint fits; Windows also has to trust whoever signed it
    if signer(&new).is_none() {
        let _ = std::fs::remove_file(&new);
        return Mend::Unproven;
    }
    let old = p.with_extension("infected");
    if std::fs::rename(p, &old).is_err() {
        let _ = std::fs::remove_file(&new);
        return Mend::Denied;
    }
    if std::fs::rename(&new, p).is_err() {
        let _ = std::fs::rename(&old, p);
        let _ = std::fs::remove_file(&new);
        return Mend::Denied;
    }
    let _ = std::fs::remove_file(&old);
    Mend::Done
}
/// The administrator's half of a repair. It changes a file only into something its maker signed.
pub fn helper(p: &str) -> i32 {
    com();
    match repair(Path::new(p)) {
        Mend::Done => 0,
        Mend::Unproven => 3,
        Mend::Denied => 1,
    }
}
/// Where a shortcut leads.
pub fn target(p: &Path) -> Option<PathBuf> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    com();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&hs(&p.to_string_lossy()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
        (!s.is_empty()).then(|| s.into())
    }
}

// ---------------------------------------------------------------- quarantine

fn room() -> PathBuf {
    let d = dir().join("quarantine");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn boxes() -> Vec<Boxed> {
    use std::io::Read;
    let mut l: Vec<Boxed> = std::fs::read_dir(room())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().strip_suffix(".box")?.to_string();
            // only the story at the beginning, not the contents
            let mut b = vec![];
            std::fs::File::open(e.path()).ok()?.take(16 << 10).read_to_end(&mut b).ok()?;
            let mut x: Boxed = serde_json::from_str(&shield::unseal(&b)?.0).ok()?;
            x.id = id;
            Some(x)
        })
        .collect();
    l.sort_by(|a, b| b.at.cmp(&a.at));
    l
}
/// Ends programs running from this file.
fn end(p: &Path) {
    for (pid, q) in running() {
        if q == p {
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                    let _ = TerminateProcess(h, 1);
                    WaitForSingleObject(h, 2000);
                    let _ = CloseHandle(h);
                }
            }
        }
    }
}
/// Moves a file into quarantine. The original goes only once the copy has been read back.
fn put(p: &Path, f: &Finding) -> std::result::Result<(), String> {
    let size = std::fs::metadata(p).map_err(|e| e.to_string())?.len();
    if size > 1 << 30 {
        return Err("It's too large for quarantine.".into());
    }
    end(p);
    let d = std::fs::read(p).map_err(|e| e.to_string())?;
    let at = chrono::Local::now();
    let b = Boxed { id: String::new(), name: label(p), from: p.to_string_lossy().into(), why: f.why.clone(), at: at.timestamp(), when: at.format("%b %-d, %-I:%M %p").to_string(), size, sha: sha(&d) };
    let to = room().join(format!("{}-{}.box", &b.sha[..12], at.timestamp_millis()));
    std::fs::write(&to, shield::seal(&serde_json::to_string(&b).unwrap_or_default(), &d)).map_err(|e| e.to_string())?;
    if std::fs::read(&to).ok().and_then(|x| shield::unseal(&x)).map_or(true, |x| x.1 != d) {
        let _ = std::fs::remove_file(&to);
        return Err("The quarantine copy couldn't be written.".into());
    }
    let mut gone = std::fs::remove_file(p);
    for _ in 0..5 {
        if gone.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
        gone = std::fs::remove_file(p)
    }
    gone.map_err(|e| {
        let _ = std::fs::remove_file(&to);
        format!("Windows wouldn't let go of it: {e}")
    })
}
/// Puts something harmful away and says so.
fn away(p: &Path, f: &Finding) {
    match put(p, f) {
        Ok(_) => {
            note(format!("Quarantined “{}”", label(p)));
            say(format!("“{}” is in quarantine", label(p)), reasons(f))
        }
        Err(e) => {
            note(format!("Couldn't quarantine “{}”", label(p)));
            say(format!("Don't open “{}”", label(p)), format!("{} It couldn't be moved to quarantine. {e}", reasons(f)))
        }
    }
}
fn say(t: String, b: String) {
    if let Some(x) = OUT.get() {
        x.send(Upd::Toast(crate::views::notify::Toast::shield(&t, &b, None)))
    }
}
fn ask(t: String, b: String, yes: (&str, Guard), no: (&str, Guard)) {
    if let Some(x) = OUT.get() {
        x.send(Upd::Toast(crate::views::notify::Toast::shield(&t, &b, Some(((yes.0.into(), Cmd::Guard(yes.1)), (no.0.into(), Cmd::Guard(no.1)))))))
    }
}
fn restore(id: &str) -> std::result::Result<String, String> {
    let b = std::fs::read(room().join(format!("{id}.box"))).map_err(|e| e.to_string())?;
    let (s, d) = shield::unseal(&b).ok_or("The quarantine file is damaged.")?;
    let x: Boxed = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    if sha(&d) != x.sha {
        return Err("The quarantine file is damaged.".into());
    }
    let p = PathBuf::from(&x.from);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if p.exists() {
        return Err(format!("There is already a “{}” in its old place.", x.name));
    }
    remember(|m| m.allowed.insert(x.sha.clone()));
    std::fs::write(&p, d).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(room().join(format!("{id}.box")));
    Ok(x.name)
}

// ---------------------------------------------------------------- programs and start-up

/// Programs that are running and where they are, as far as we may know.
fn running() -> Vec<(u32, PathBuf)> {
    let mut ids = vec![0u32; 2048];
    let mut n = 0;
    unsafe {
        if EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut n).is_err() {
            return vec![];
        }
    }
    ids.truncate(n as usize / 4);
    ids.into_iter().filter_map(|i| Some((i, place(i)?))).collect()
}
fn place(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut l = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut l);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..l as usize]).into())
    }
}
pub fn values(root: HKEY, key: &str) -> Vec<(String, String)> {
    let mut l = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &hs(key), None, KEY_READ, &mut k).is_err() {
            return l;
        }
        for i in 0..500 {
            let (mut n, mut d) = ([0u16; 512], vec![0u8; 4096]);
            let (mut nl, mut dl) = (n.len() as u32, d.len() as u32);
            if RegEnumValueW(k, i, Some(PWSTR(n.as_mut_ptr())), &mut nl, None, None, Some(d.as_mut_ptr()), Some(&mut dl)).is_err() {
                break;
            }
            let v: Vec<u16> = d[..dl as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            l.push((String::from_utf16_lossy(&n[..nl as usize]), String::from_utf16_lossy(&v)))
        }
        let _ = RegCloseKey(k);
    }
    l
}
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
fn startup_folder() -> Option<PathBuf> {
    Some(env("APPDATA")?.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"))
}
/// Everything that starts by itself: how to find it again, its name, its command.
fn starts() -> Vec<(String, String, String)> {
    let mut l = vec![];
    for (tag, root) in [("me", HKEY_CURRENT_USER), ("pc", HKEY_LOCAL_MACHINE)] {
        for k in [RUN.to_string(), format!("{RUN}Once"), RUN.replace("Software\\", "Software\\WOW6432Node\\")] {
            for (n, v) in values(root, &k) {
                l.push((format!("{tag}|{k}|{n}|{v}"), n, v))
            }
        }
    }
    for e in startup_folder().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let p = e.path();
        if shield::ending(&p.to_string_lossy()) != "ini" {
            l.push((format!("file|{}||", p.display()), p.file_stem().unwrap_or_default().to_string_lossy().into(), p.to_string_lossy().into()))
        }
    }
    // the two programs Windows itself starts at sign-in
    for (n, v) in values(HKEY_LOCAL_MACHINE, "Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon") {
        if n.eq_ignore_ascii_case("Shell") || n.eq_ignore_ascii_case("Userinit") {
            l.push((format!("pc|Winlogon|{n}|{v}"), format!("Windows sign-in ({n})"), v))
        }
    }
    l
}
/// Scheduled tasks, apart from Windows' own.
fn tasks() -> Vec<(String, String, String)> {
    use windows::Win32::System::Com::*;
    use windows::Win32::System::TaskScheduler::*;
    use windows::Win32::System::Variant::VARIANT;
    com();
    fn go(f: &ITaskFolder, deep: u32, l: &mut Vec<(String, String, String)>) {
        unsafe {
            if let Ok(c) = f.GetTasks(TASK_ENUM_HIDDEN.0) {
                for i in 1..=c.Count().unwrap_or(0).min(300) {
                    let Ok(t) = c.get_Item(&VARIANT::from(i)) else { continue };
                    let (Ok(path), Ok(name), Ok(xml)) = (t.Path(), t.Name(), t.Xml()) else { continue };
                    if let Some((e, a)) = shield::task(&xml.to_string()) {
                        l.push((format!("task|{path}|{e}|{a}"), name.to_string(), format!("\"{}\" {a}", super::apart::expand(&e))))
                    }
                }
            }
            if deep < 3 {
                if let Ok(c) = f.GetFolders(0) {
                    for i in 1..=c.Count().unwrap_or(0).min(60) {
                        if let Ok(d) = c.get_Item(&VARIANT::from(i)) {
                            if !d.Path().is_ok_and(|p| p.to_string().starts_with("\\Microsoft")) {
                                go(&d, deep + 1, l)
                            }
                        }
                    }
                }
            }
        }
    }
    let mut l = vec![];
    unsafe {
        let v = VARIANT::default();
        if let Ok(s) = CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER) {
            if s.Connect(&v, &v, &v, &v).is_ok() {
                if let Ok(f) = s.GetFolder(&BSTR::from("\\")) {
                    go(&f, 0, &mut l)
                }
            }
        }
    }
    l
}
/// Takes a task away. Those made by an administrator stay, and are left to Settings.
fn drop_task(path: &str) -> bool {
    use windows::Win32::System::Com::*;
    use windows::Win32::System::TaskScheduler::*;
    use windows::Win32::System::Variant::VARIANT;
    com();
    unsafe {
        let v = VARIANT::default();
        let Ok(s) = CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER) else { return false };
        s.Connect(&v, &v, &v, &v).is_ok() && s.GetFolder(&BSTR::from("\\")).and_then(|f| f.DeleteTask(&BSTR::from(path.trim_start_matches('\\')), 0)).is_ok()
    }
}
/// The program at the front of a command line.
pub fn program(c: &str) -> PathBuf {
    let c = c.trim();
    match c.strip_prefix('"') {
        Some(r) => r.split('"').next().unwrap_or("").into(),
        None => match c.to_lowercase().find(".exe") {
            Some(i) => c[..i + 4].into(),
            None => c.into(),
        },
    }
}
fn watch_starts() {
    let mut now = starts();
    // asking Windows for its tasks takes longer, so that happens once a minute
    static TASKS: Mutex<Option<(Instant, Vec<(String, String, String)>)>> = Mutex::new(None);
    {
        let mut t = TASKS.lock().unwrap_or_else(|e| e.into_inner());
        if t.as_ref().is_none_or(|t| t.0.elapsed() > Duration::from_secs(60)) {
            *t = Some((Instant::now(), tasks()))
        }
        now.extend(t.as_ref().unwrap().1.iter().cloned())
    }
    let ids: Vec<String> = now.iter().map(|s| s.0.clone()).collect();
    let old = remember(|m| std::mem::replace(&mut m.starts, ids.clone()));
    if old == ids {
        return;
    }
    keep();
    if old.is_empty() {
        remember(|m| m.tasks = true);
        keep();
        return; // the first look only learns what is normal here
    }
    let learned = remember(|m| std::mem::replace(&mut m.tasks, true));
    if !learned {
        keep()
    }
    let me = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    for (id, name, cmd) in now {
        if old.contains(&id) || cmd.to_lowercase().contains(&me) {
            continue;
        }
        let p = program(&cmd);
        let (f, _) = check(&p, true);
        if f.bad() {
            drop_start(&id);
            away(&p, &f);
            continue;
        }
        if id.starts_with("task|") {
            // updaters of all kinds make tasks. Only one that hides who is behind it is worth a question.
            if !learned || !f.odd() && !shield::obeys(&p.to_string_lossy()) && (guarded(&p) || signer(&p).is_some()) {
                continue;
            }
            note(format!("Asked about the task “{name}”"));
            let why = if f.odd() { reasons(&f) } else if shield::obeys(&p.to_string_lossy()) { format!("It gives orders to {} by itself: {}", label(&p), cmd.chars().take(160).collect::<String>()) } else { format!("It starts {} by itself, and nobody has signed that.", label(&p)) };
            ask(format!("A new task was added: “{name}”"), why, ("Allow", Guard::Seen), ("Remove", Guard::DropStart(id)));
            continue;
        }
        note(format!("“{name}” added itself to start-up"));
        let why = if f.odd() { reasons(&f) } else { format!("{} will start with Windows.", label(&p)) };
        ask(format!("“{name}” wants to start with your PC"), why, ("Allow", Guard::Seen), if id.starts_with("pc|") { ("Settings…", Guard::Starts) } else { ("Remove", Guard::DropStart(id)) })
    }
}
/// Takes back an entry of this account. Those for the whole PC need an administrator, so they are left to Settings.
fn drop_start(id: &str) -> bool {
    let p: Vec<&str> = id.splitn(4, '|').collect();
    unsafe {
        match p[..] {
            ["me", k, n, _] if k.starts_with("Software\\") => RegDeleteKeyValueW(HKEY_CURRENT_USER, &hs(k), &hs(n)).is_ok(),
            ["task", t, ..] => drop_task(t),
            ["file", f, ..] if startup_folder().map_or(false, |d| Path::new(f).parent() == Some(&d)) => {
                super::shellio::trash(vec![f.to_string()]);
                true
            }
            _ => false,
        }
    }
}

// ---------------------------------------------------------------- VirusTotal, only with the person's own key

fn key_file() -> PathBuf {
    dir().join("virustotal.key")
}
fn blob(d: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr() as *mut u8 }
}
fn owned(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(b.pbData as *mut _)));
        v
    }
}
/// Locks something to this Windows account, and opens it again.
pub fn lock(d: &[u8]) -> Option<Vec<u8>> {
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(d), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()? };
    Some(owned(o))
}
pub fn unlock(d: &[u8]) -> Option<Vec<u8>> {
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(d), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()? };
    Some(owned(o))
}
/// Kept locked to this Windows account.
fn set_key(k: &str) -> bool {
    let k = k.trim();
    if k.is_empty() {
        let _ = std::fs::remove_file(key_file());
        return true;
    }
    if k.len() != 64 || !k.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(k.as_bytes()), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).is_ok() && std::fs::write(key_file(), owned(o)).is_ok() }
}
fn key() -> Option<String> {
    let b = std::fs::read(key_file()).ok()?;
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(&b), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()? };
    String::from_utf8(owned(o)).ok()
}
/// Sends the fingerprint, never the file.
fn online(sha: &str) -> Option<(u32, u32)> {
    let k = key()?;
    let b = super::update::ask(&format!("https://www.virustotal.com/api/v3/files/{sha}"), 4 << 20, &format!("x-apikey: {k}"))?;
    shield::second_opinion(&String::from_utf8_lossy(&b))
}

// ---------------------------------------------------------------- the worker

pub fn start(tx: Tx) {
    let (t, rx) = mpsc::channel();
    if HUB.set(t).is_err() {
        return;
    }
    let _ = OUT.set(tx);
    std::thread::spawn(move || work(rx));
    let mut l: Vec<PathBuf> = ["Downloads", "Desktop"].iter().filter_map(|n| super::shellio::known(n)).map(PathBuf::from).collect();
    l.extend(env("TEMP"));
    l.extend(startup_folder());
    for d in l {
        let _ = std::thread::Builder::new().stack_size(128 << 10).spawn(move || watch(d));
    }
}
pub fn send(g: Guard) {
    if matches!(g, Guard::StopScan) {
        return STOP.store(true, Relaxed);
    }
    if let Some(h) = HUB.get() {
        let _ = h.send(Job::Do(g));
    }
}
/// Waits, without using any processor time, for Windows to report new files.
fn watch(d: PathBuf) {
    unsafe {
        let Ok(h) = CreateFileW(&hs(&d.to_string_lossy()), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else { return };
        let mut b = vec![0u32; 4096];
        loop {
            let mut n = 0;
            if ReadDirectoryChangesW(h, b.as_mut_ptr() as *mut _, (b.len() * 4) as u32, true, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE, Some(&mut n), None, None).is_err() {
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
            let base = b.as_ptr() as *const u8;
            let mut at = 0usize;
            while n > 0 && at + 12 <= n as usize {
                let e = &*(base.add(at) as *const FILE_NOTIFY_INFORMATION);
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(e.FileName.as_ptr(), e.FileNameLength as usize / 2));
                if e.Action != FILE_ACTION_REMOVED && e.Action != FILE_ACTION_RENAMED_OLD_NAME && shield::matters(&name) && ON.load(Relaxed) {
                    if let Some(t) = HUB.get() {
                        let _ = t.send(Job::Seen(d.join(name)));
                    }
                }
                if e.NextEntryOffset == 0 {
                    break;
                }
                at += e.NextEntryOffset as usize
            }
        }
    }
}
/// The state of Windows' own protection.
fn windows_side() {
    type Health = unsafe extern "system" fn(u32, *mut i32) -> HRESULT;
    let good = |p: u32| unsafe {
        let f: Health = std::mem::transmute(find(w!("wscapi.dll"), s!("WscGetSecurityProviderHealth"))?);
        let mut h = 0;
        // S_FALSE means that the Security Center isn't there to ask
        (f(p, &mut h) == S_OK).then_some(h == 0)
    };
    // the antivirus is number 4 of the Security Center, the firewall number 1
    let (a, f) = (good(4), good(1));
    tell(move |s| (s.antivirus, s.firewall) = (a, f))
}
fn work(rx: mpsc::Receiver<Job>) {
    com();
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
    std::thread::sleep(Duration::from_secs(3)); // starting up comes first
    show();
    windows_side();
    // files wait until nothing has written to them for a moment
    let mut wait: HashMap<PathBuf, Instant> = HashMap::new();
    let mut progs: HashSet<PathBuf> = HashSet::new();
    let mut pids: HashSet<u32> = HashSet::new();
    let mut later: Vec<(PathBuf, String)> = vec![];
    let (mut procs, mut begin, mut state, mut vt) = (Instant::now(), Instant::now(), Instant::now(), Instant::now() - Duration::from_secs(60));
    loop {
        match rx.recv_timeout(Duration::from_millis(if wait.is_empty() { 1500 } else { 400 })) {
            Ok(Job::Seen(p)) => {
                if wait.len() < 5000 {
                    wait.insert(p, Instant::now());
                }
            }
            Ok(Job::Do(g)) => act(g),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            _ => {}
        }
        if !ON.load(Relaxed) {
            wait.clear();
            continue;
        }
        let calm = CALM.load(Relaxed);
        let ready: Vec<PathBuf> = wait.iter().filter(|w| w.1.elapsed() > Duration::from_millis(1500)).map(|w| w.0.clone()).take(if calm { 2 } else { 40 }).collect();
        for p in ready {
            wait.remove(&p);
            let (f, h) = check(&p, true);
            found(&p, &f, &h);
            if !f.odd() && ONLINE.load(Relaxed) && shield::runs(&p.to_string_lossy()) && !h.is_empty() && later.len() < 200 {
                later.push((p, h))
            }
        }
        if procs.elapsed() > Duration::from_secs(if calm { 10 } else { 3 }) {
            procs = Instant::now();
            // only programs that are new since the last look cost anything
            let mut ids = vec![0u32; 2048];
            let mut n = 0;
            if unsafe { EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut n) }.is_ok() {
                ids.truncate(n as usize / 4);
                let now: HashSet<u32> = ids.into_iter().collect();
                for i in now.difference(&pids) {
                    let Some(p) = place(*i) else { continue };
                    if guarded(&p) || !progs.insert(p.clone()) {
                        continue;
                    }
                    let (f, h) = check(&p, false);
                    found(&p, &f, &h)
                }
                pids = now
            }
        }
        if begin.elapsed() > Duration::from_secs(5) && STARTUP.load(Relaxed) {
            begin = Instant::now();
            watch_starts()
        }
        if state.elapsed() > Duration::from_secs(120) {
            state = Instant::now();
            windows_side();
            show()
        }
        // VirusTotal allows four questions a minute
        if vt.elapsed() > Duration::from_secs(16) && !calm {
            if let Some((p, h)) = later.pop() {
                vt = Instant::now();
                if let Some((bad, all)) = online(&h) {
                    let f = shield::weigh(bad, all);
                    if f.odd() {
                        if let Some(k) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|s| s.get_mut(&p)) {
                            k.found = f.clone()
                        }
                    }
                    found(&p, &f, &h)
                }
            }
        }
    }
}
/// A decision was made about this file.
fn settle(path: &str) {
    let p = path.to_string();
    tell(move |s| s.open.retain(|d| d.path != p))
}
fn found(p: &Path, f: &Finding, h: &str) {
    let path = p.to_string_lossy().into_owned();
    if f.bad() && !f.changed {
        away(p, f)
    } else if f.odd() {
        note(format!("Asked about “{}”", label(p)));
        let d = Doubt { path: path.clone(), name: label(p), why: reasons(f), sha: h.into(), changed: f.changed };
        tell(move |s| {
            s.open.retain(|x| x.path != d.path);
            if s.open.len() < 200 {
                s.open.push(d)
            }
        });
        // a long check doesn't bury the person in questions; the rest wait in Settings
        if ASKED.fetch_add(1, Relaxed) > 2 {
            return;
        }
        if f.changed {
            return ask(format!("Something was added to “{}”", label(p)), reasons(f), ("Repair", Guard::Cure(path)), ("Keep", Guard::Keep(h.into(), label(p))));
        }
        ask(format!("“{}” looks unsafe", label(p)), reasons(f), ("Quarantine", Guard::Box(p.to_string_lossy().into())), ("Keep", Guard::Keep(h.into(), label(p))))
    }
}
fn act(g: Guard) {
    match g {
        Guard::Refresh => {
            windows_side();
            show()
        }
        Guard::Seen | Guard::StopScan => {}
        Guard::Starts => {
            if let Some(t) = OUT.get() {
                t.send(Upd::Do(Cmd::Uri("ms-settings:startupapps".into())))
            }
        }
        Guard::Keep(h, n) => {
            let k = h.clone();
            tell(move |s| s.open.retain(|d| d.sha != k));
            remember(|m| m.allowed.insert(h));
            note(format!("You kept “{n}”"))
        }
        Guard::Cure(p) => {
            settle(&p);
            mend(&PathBuf::from(p))
        }
        Guard::ScanApps => {
            let mut l: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|n| env(n)).collect();
            l.extend(env("LOCALAPPDATA").into_iter().flat_map(|d| ["Programs", "Discord", "DiscordCanary", "DiscordPTB", "slack"].map(|n| d.join(n))));
            l.extend(super::shellio::known("Desktop").map(PathBuf::from));
            l.extend(env("PUBLIC").map(|d| d.join("Desktop")));
            l.extend(["APPDATA", "ProgramData"].iter().filter_map(|n| env(n)).map(|d| d.join("Microsoft\\Windows\\Start Menu\\Programs")));
            l.extend(env("APPDATA").map(|d| d.join("Microsoft\\Internet Explorer\\Quick Launch")));
            scan(l.into_iter().filter(|p| p.exists()).map(|p| p.to_string_lossy().into_owned()).collect())
        }
        Guard::OpenAnyway(p, h) => {
            settle(&p);
            remember(|m| m.allowed.insert(h));
            note(format!("You opened “{}” anyway", label(Path::new(&p))));
            if let Some(t) = OUT.get() {
                t.send(Upd::Do(Cmd::Open(p)))
            }
        }
        Guard::Meet(p, h) => {
            meet(Path::new(&p), h);
            note(format!("You opened “{}”, which nobody has signed", label(Path::new(&p))));
            if let Some(t) = OUT.get() {
                t.send(Upd::Do(Cmd::Open(p)))
            }
        }
        Guard::Trust(e, a, d, always) => {
            let w = super::apart::Way { exe: e.clone().into(), args: a, dir: d };
            let n = label(&w.exe);
            if always {
                remember(|m| {
                    m.trusted.retain(|t| !t.eq_ignore_ascii_case(&e));
                    m.trusted.push(e)
                });
            }
            note(format!("You trusted “{n}” to change Windows"));
            super::apart::trusted(&w, move |c| {
                note(format!("“{n}” added {c}"));
                say(format!("“{n}” changed Windows"), format!("It added {c}. If you didn't expect that, uninstall it."))
            })
        }
        Guard::Distrust(e) => {
            remember(|m| m.trusted.retain(|t| *t != e));
            keep();
            show()
        }
        Guard::Box(p) => {
            settle(&p);
            let p = PathBuf::from(p);
            let f = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.get(&p)).map(|k| k.found.clone()).filter(|f| !f.why.is_empty()).unwrap_or(Finding { why: vec!["You put it here".into()], ..Default::default() });
            away(&p, &f)
        }
        Guard::Restore(id) => match restore(&id) {
            Ok(n) => note(format!("Brought back “{n}”")),
            Err(e) => say("It couldn't be brought back".into(), e),
        },
        Guard::Delete(id) => {
            if !id.contains(['/', '\\', ':']) && std::fs::remove_file(room().join(format!("{id}.box"))).is_ok() {
                note("Deleted something from quarantine for good".into())
            }
        }
        Guard::Key(k) => {
            let ok = set_key(&k);
            tell(move |s| s.key_note = if ok { String::new() } else { "That doesn't look like a VirusTotal key. It has 64 letters and digits.".into() });
            show()
        }
        Guard::DropStart(id) => {
            if drop_start(&id) {
                note("Removed something from start-up".into());
                remember(|m| m.starts.retain(|s| *s != id))
            } else if id.starts_with("task|") {
                say("The task is still there".into(), "It was made by an administrator. Open Task Scheduler as administrator to remove it.".into())
            }
        }
        Guard::Scan(l) => scan(l),
    }
}
/// Goes through folders one file at a time, with as little weight as possible.
fn scan(l: Vec<String>) {
    STOP.store(false, Relaxed);
    ASKED.store(0, Relaxed);
    let mut todo: Vec<PathBuf> = if l.is_empty() {
        // where harmful files actually end up
        ["Downloads", "Desktop", "Documents"].iter().filter_map(|n| super::shellio::known(n)).map(PathBuf::from).chain(env("TEMP")).chain(startup_folder()).chain(env("APPDATA")).chain(env("LOCALAPPDATA").map(|d| d.join("Programs"))).chain(env("PUBLIC")).collect()
    } else {
        l.into_iter().map(PathBuf::from).collect()
    };
    let (mut n, mut bad, mut at) = (0u32, 0u32, Instant::now());
    tell(|s| s.scan = Some((0, "Starting…".into())));
    while let Some(p) = todo.pop() {
        if STOP.load(Relaxed) {
            break;
        }
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            continue; // a link elsewhere, or a file that is only in the cloud
        }
        if m.is_dir() {
            todo.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()));
            continue;
        }
        if !shield::matters(&p.to_string_lossy()) {
            continue;
        }
        n += 1;
        // Windows' antivirus has been through installed apps already
        let (mut f, h) = check(&p, !guarded(&p));
        if shield::ending(&p.to_string_lossy()) == "lnk" {
            if let Some(w) = link(&p).and_then(|(t, a)| cure::extra_in_shortcut(&t, &a)) {
                f = Finding { score: 70, why: vec![w.into()], sure: false, changed: true }
            }
        }
        if f.odd() {
            bad += 1;
            found(&p, &f, &h)
        }
        if at.elapsed() > Duration::from_millis(250) {
            at = Instant::now();
            let t = label(&p);
            tell(move |s| s.scan = Some((n, t)));
            if CALM.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(300))
            }
        }
    }
    let t = format!("Checked {n} files. {}", match bad {
        0 => "Nothing harmful found".to_string(),
        1 => "1 needs your attention".into(),
        b => format!("{b} need your attention"),
    });
    note(t.clone());
    tell(move |s| (s.scan, s.last) = (None, t))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_file() -> Vec<u8> {
        ["X5O!P%@AP[4\\PZX54(P^)7CC)7}$", "EICAR-STANDARD-ANTIVIRUS-", "TEST-FILE!$H+H*"].concat().into_bytes()
    }
    #[test]
    fn quarantine_gives_back_exactly_what_it_took() {
        let d = std::env::temp_dir().join(format!("ss-box-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("thing.pdf.bat");
        let body = b"@echo hello\r\n".repeat(1000);
        std::fs::write(&p, &body).unwrap();
        let (f, h) = check(&p, false);
        assert!(f.odd() && !f.bad(), "{f:?}");
        put(&p, &f).unwrap();
        assert!(!p.exists());
        let b = boxes().into_iter().find(|b| b.sha == h).unwrap();
        assert_eq!((b.name.as_str(), b.from.as_str(), b.why.len()), ("thing.pdf.bat", &*p.to_string_lossy(), 1));
        assert_eq!(restore(&b.id).unwrap(), "thing.pdf.bat");
        assert_eq!(std::fs::read(&p).unwrap(), body);
        assert!(!boxes().iter().any(|x| x.id == b.id));
        // once brought back it isn't asked about again
        assert!(!check(&p, false).0.odd());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn nothing_is_put_away_on_suspicion_alone() {
        assert!(!Finding { score: shield::ODD, why: vec![], sure: false, changed: false }.bad());
        assert!(shield::judge(&Facts { name: "a.com".into(), ..Default::default() }, &test_file()).bad())
    }
    #[test]
    fn commands_and_keys() {
        assert_eq!(program("\"C:\\a b\\c.exe\" -x"), PathBuf::from("C:\\a b\\c.exe"));
        assert_eq!(program("C:\\a b\\c.EXE /s"), PathBuf::from("C:\\a b\\c.EXE"));
        assert!(!set_key("not a key") && key_file().exists() == key().is_some());
        assert!(!drop_start("pc|Software\\x|y|z") && !drop_start("file|C:\\Windows\\notepad.exe||"));
    }
    /// How often ordinary programs would raise a question. Set SS_JUDGE_PC to a folder on a real PC.
    #[test]
    fn false_alarms() {
        let Some(root) = std::env::var_os("SS_JUDGE_PC") else { return };
        let (mut todo, mut n, mut odd, mut b, t) = (vec![PathBuf::from(root)], 0, vec![], 0, Instant::now());
        while let Some(p) = todo.pop() {
            for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
                let Ok(ty) = e.file_type() else { continue };
                if ty.is_dir() {
                    todo.push(e.path())
                } else if ty.is_file() && shield::matters(&e.file_name().to_string_lossy()) {
                    n += 1;
                    b += e.metadata().map_or(0, |m| m.len());
                    let (f, _) = check(&e.path(), false);
                    if f.odd() {
                        odd.push(format!("{} {:?} {}", f.score, f.why, e.path().display()))
                    }
                }
            }
        }
        println!("JUDGED {n} files, {} MB in {:?}; asked about {}", b >> 20, t.elapsed(), odd.len());
        odd.iter().for_each(|o| println!("  {o}"))
    }
}
