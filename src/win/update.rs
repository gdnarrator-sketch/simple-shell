//! Updates: SimpleOS from its GitHub releases, and Windows through Microsoft's own
//! update service. Also the few things that need Windows' lock screen or an administrator.
use super::shellio::{com, hs};
use super::{Tx, Upd};
use crate::sys::*;
use crate::update::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::UpdateAgent::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Res<T> = std::result::Result<T, String>;
struct Net(*mut core::ffi::c_void);
impl Drop for Net {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}
/// HTTPS download with a size limit. Redirects are followed, never down to plain HTTP.
pub fn get(url: &str, max: usize, on: &mut dyn FnMut(usize)) -> Res<Vec<u8>> {
    fetch(url, max, "", "", on)?.map(|r| r.0).ok_or("GitHub sent an unexpected answer.".into())
}
/// A plain question to another service, with a header of its own. None for any kind of failure.
pub fn ask(url: &str, max: usize, header: &str) -> Option<Vec<u8>> {
    fetch(url, max, "", header, &mut |_| {}).ok()?.map(|r| r.0)
}
/// The answer and its tag, or None when it is still the one that `tag` stands for.
fn fetch(url: &str, max: usize, tag: &str, more: &str, on: &mut dyn FnMut(usize)) -> Res<Option<(Vec<u8>, String)>> {
    let rest = url.strip_prefix("https://").ok_or("Only secure addresses are used.")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let off = "Couldn't reach GitHub. Check your internet connection.";
    unsafe {
        // one session for all, so that connections to the same place are used again
        static NET: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let s = *NET.get_or_init(|| {
            let s = WinHttpOpen(&hs(crate::plat::AGENT), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0);
            let _ = WinHttpSetTimeouts(s, 10_000, 10_000, 15_000, 30_000);
            s as usize
        }) as *mut std::ffi::c_void;
        if s.is_null() {
            return Err(off.into());
        }
        let c = Net(WinHttpConnect(s, &hs(host), 443, 0));
        let q = Net(WinHttpOpenRequest(c.0, w!("GET"), &hs(&format!("/{path}")), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE));
        if q.0.is_null() {
            return Err(off.into());
        }
        let mut hd = "Accept: application/vnd.github+json, application/octet-stream".to_string();
        if !tag.is_empty() {
            hd += &format!("\r\nIf-None-Match: {tag}")
        }
        if !more.is_empty() {
            hd += &format!("\r\n{more}")
        }
        let hd: Vec<u16> = hd.encode_utf16().collect();
        WinHttpSendRequest(q.0, Some(&hd), None, 0, 0, 0).map_err(|_| off)?;
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(|_| off)?;
        let (mut st, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut st as *mut _ as *mut _), &mut n, std::ptr::null_mut());
        match st {
            200 => {}
            304 if !tag.is_empty() => return Ok(None),
            404 => return Err("No releases were found for that repository.".into()),
            403 | 429 => return Err("GitHub is limiting requests. Try again in an hour.".into()),
            _ => return Err(format!("GitHub answered with error {st}.")),
        }
        let mut e = [0u16; 256];
        let mut n = std::mem::size_of_val(&e) as u32;
        let etag = match WinHttpQueryHeaders(q.0, WINHTTP_QUERY_ETAG, None, Some(e.as_mut_ptr() as *mut _), &mut n, std::ptr::null_mut()) {
            Ok(_) => String::from_utf16_lossy(&e[..(n as usize / 2).min(e.len())]).trim_end_matches('\0').to_string(),
            Err(_) => String::new(),
        };
        let mut out = vec![];
        let mut b = vec![0u8; 64 << 10];
        loop {
            let mut got = 0;
            WinHttpReadData(q.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut got).map_err(|_| "The download was interrupted.")?;
            if got == 0 {
                return Ok(Some((out, etag)));
            }
            out.extend_from_slice(&b[..got as usize]);
            if out.len() > max {
                return Err("The download is larger than expected.".into());
            }
            on(out.len())
        }
    }
}
/// Any question to any server: how, where, headers, and what goes along. The number of the answer, and its content.
pub fn talk(how: &str, url: &str, head: &[(String, String)], b: &[u8]) -> Res<(u16, Vec<u8>)> {
    let rest = url.strip_prefix("https://").ok_or("Only secure addresses are used.")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = host.rsplit_once(':').and_then(|(h, p)| Some((h, p.parse().ok()?))).unwrap_or((host, 443u16));
    let off = "The storage can't be reached. Is this PC online?";
    unsafe {
        static NET: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let s = *NET.get_or_init(|| {
            let s = WinHttpOpen(&hs(crate::plat::AGENT), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0);
            let _ = WinHttpSetTimeouts(s, 10_000, 10_000, 60_000, 60_000);
            s as usize
        }) as *mut std::ffi::c_void;
        if s.is_null() { return Err(off.into()) }
        let c = Net(WinHttpConnect(s, &hs(host), port, 0));
        let q = Net(WinHttpOpenRequest(c.0, &hs(how), &hs(&format!("/{path}")), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE | WINHTTP_FLAG_ESCAPE_DISABLE));
        if q.0.is_null() { return Err(off.into()) }
        // where it is sent on to, a password must not follow
        let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        let _ = WinHttpSetOption(Some(q.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never.to_ne_bytes()));
        let hd: Vec<u16> = head.iter().filter(|h| !h.0.contains(['\r', '\n']) && !h.1.contains(['\r', '\n'])).map(|h| format!("{}: {}", h.0, h.1)).collect::<Vec<_>>().join("\r\n").encode_utf16().collect();
        WinHttpSendRequest(q.0, (!hd.is_empty()).then_some(&hd[..]), (!b.is_empty()).then_some(b.as_ptr() as *const _), b.len() as u32, b.len() as u32, 0).map_err(|_| off)?;
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(|_| off)?;
        let (mut st, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut st as *mut _ as *mut _), &mut n, std::ptr::null_mut());
        let mut out = vec![];
        let mut p = vec![0u8; 256 << 10];
        loop {
            let mut got = 0;
            WinHttpReadData(q.0, p.as_mut_ptr() as *mut _, p.len() as u32, &mut got).map_err(|_| off)?;
            if got == 0 { return Ok((st as u16, out)) }
            out.extend_from_slice(&p[..got as usize]);
            if out.len() > 64 << 20 { return Err("The answer is larger than expected.".into()) }
        }
    }
}
/// Moves bytes to or from a public speed test until `go` ends it, or says at which step it failed and why.
pub fn flood(up: bool, much: u32, go: &AtomicBool, moved: &std::sync::atomic::AtomicU64) -> std::result::Result<(), (&'static str, u32)> {
    unsafe {
        // one session for all: looking for a proxy takes Windows seconds, and once is enough
        static NET: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let s = *NET.get_or_init(|| {
            let s = WinHttpOpen(&hs(crate::plat::AGENT), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0);
            let _ = WinHttpSetTimeouts(s, 8_000, 8_000, 8_000, 8_000);
            s as usize
        }) as *mut std::ffi::c_void;
        let no = |at: &'static str| move |e: Error| (at, e.code().0 as u32 & 0xffff);
        if s.is_null() { return Err(("open", 0)) }
        let c = Net(WinHttpConnect(s, w!("speed.cloudflare.com"), 443, 0));
        let path = if up { "/__up".to_string() } else { format!("/__down?bytes={much}") };
        let q = Net(WinHttpOpenRequest(c.0, if up { w!("POST") } else { w!("GET") }, &hs(&path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE));
        if q.0.is_null() { return Err(("request", 0)) }
        WinHttpSendRequest(q.0, None, None, 0, if up { much } else { 0 }, 0).map_err(no("send"))?;
        let mut b = vec![0u8; 64 << 10];
        let mut n = 0u32;
        if up {
            // nothing on the way can make it smaller
            let _ = getrandom::getrandom(&mut b);
            let mut left = much;
            while left > 0 && go.load(Relaxed) {
                WinHttpWriteData(q.0, Some(b.as_ptr() as *const _), left.min(b.len() as u32), &mut n).map_err(no("write"))?;
                left -= n.clamp(1, left);
                moved.fetch_add(n as u64, Relaxed);
            }
            if left > 0 { return Ok(()) }
        }
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(no("answer"))?;
        let (mut st, mut l) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut st as *mut _ as *mut _), &mut l, std::ptr::null_mut());
        if st != 200 { return Err(("status", st)) }
        while !up && go.load(Relaxed) {
            WinHttpReadData(q.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut n).map_err(no("read"))?;
            if n == 0 { break }
            moved.fetch_add(n as u64, Relaxed);
        }
        Ok(())
    }
}
/// One file of a repository's newest release, experimental ones included for those who asked.
pub fn asset(name: &str, file: &str, test: bool) -> Res<Release> {
    let r = repo(name).ok_or("That repository name isn't valid.")?;
    let b = get(&format!("https://api.github.com/repos/{r}/releases{}", if test { "?per_page=30" } else { "/latest" }), 8 << 20, &mut |_| {})?;
    let b = String::from_utf8_lossy(&b);
    if test { newest_for(&b, file) } else { parse_for(&b, file) }
}
fn latest(name: &str, test: bool) -> Res<Release> {
    latest_with(name, test, |url, tag| fetch(url, 8 << 20, tag, "", &mut |_| {}))
}
fn stamp() -> String {
    chrono::Local::now().format("%B %-d, %-I:%M %p").to_string()
}
/// One update job at a time.
static BUSY: AtomicBool = AtomicBool::new(false);
fn job(tx: Tx, f: impl FnOnce(&Tx) + Send + 'static) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        com();
        f(&tx);
        BUSY.store(false, Relaxed)
    });
}
pub fn check(tx: Tx, name: String, test: bool, quiet: bool) {
    job(tx, move |tx| {
        let r = latest(&name, test);
        if quiet && r.is_err() {
            return; // offline, most likely; the next round tries again
        }
        tx.send(Upd::Up(Box::new(move |u| {
            u.checked = stamp();
            match r {
                Ok(r) if offer(&r.version, VERSION, test) && !(quiet && bad().as_deref() == Some(&r.version)) => {
                    u.state = UpState::Available;
                    u.version = r.version;
                    u.notes = r.notes;
                    u.size = r.size
                }
                Ok(_) => u.state = UpState::Current,
                Err(e) => u.state = UpState::Failed(e),
            }
        })))
    })
}
fn beside(n: &str) -> Res<std::path::PathBuf> {
    Ok(std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(n))
}
/// Downloads, verifies and swaps in the new program. The guard process then starts it.
pub fn install(tx: Tx, name: String, test: bool) {
    job(tx, move |tx| {
        let say = |p: f32, m: String| tx.send(Upd::Up(Box::new(move |u| {
            u.pct = p;
            u.msg = m
        })));
        let r = (|| -> Res<()> {
            let r = latest(&name, test)?;
            if !offer(&r.version, VERSION, test) {
                return Err("SimpleOS is already up to date.".into());
            }
            let total = r.size.max(1) as f32;
            let zip = get(&r.url, 100 << 20, &mut |n| say(0.75 * (n as f32 / total).min(1.), format!("Downloading version {}", r.version)))?;
            say(0.8, "Checking the download".into());
            let exe = unpack(&zip, &r.sha256)?;
            let (me, new, old) = (std::env::current_exe().map_err(|e| e.to_string())?, beside("simple-shell.new.exe")?, beside("simple-shell.old.exe")?);
            std::fs::write(&new, exe).map_err(|e| format!("Couldn't save the update: {e}"))?;
            say(0.92, format!("Installing version {}", r.version));
            let _ = std::fs::remove_file(&old);
            // a running program can be renamed, just not overwritten
            std::fs::rename(&me, &old).map_err(|e| format!("Couldn't replace the program: {e}"))?;
            if let Err(e) = std::fs::rename(&new, &me) {
                let _ = std::fs::rename(&old, &me);
                return Err(format!("Couldn't replace the program: {e}"));
            }
            let _ = std::fs::write(note("trying.txt"), &r.version);
            say(1., "Restarting SimpleOS".into());
            std::thread::sleep(std::time::Duration::from_millis(1400));
            Ok(())
        })();
        match r {
            Ok(_) => tx.send(Upd::Restart),
            Err(e) => tx.send(Upd::Up(Box::new(move |u| u.state = UpState::Failed(e)))),
        }
    })
}
fn note(n: &str) -> std::path::PathBuf {
    crate::config::dir().join(n)
}
/// A version that didn't start here. It isn't offered again by itself; somebody who asks for updates still gets it.
fn bad() -> Option<String> {
    std::fs::read_to_string(note("bad-version.txt")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
/// Puts the version before the last update back in its place. False when there is none.
pub fn go_back(exe: &std::path::Path) -> bool {
    let old = exe.with_file_name("simple-shell.old.exe");
    if !old.exists() || std::fs::rename(exe, exe.with_file_name("simple-shell.new.exe")).is_err() {
        return false;
    }
    if std::fs::rename(&old, exe).is_err() {
        let _ = std::fs::rename(exe.with_file_name("simple-shell.new.exe"), exe);
        return false;
    }
    let _ = std::fs::rename(note("trying.txt"), note("bad-version.txt"));
    let _ = std::fs::write(note("went-back.txt"), "");
    true
}
/// What to say after that, once.
pub fn went_back() -> Option<(String, String)> {
    std::fs::remove_file(note("went-back.txt")).ok()?;
    let v = bad().map_or("The new version".into(), |v| format!("Version {}", crate::update::pretty(&v)));
    Some((format!("SimpleOS is back on {}", crate::update::pretty(VERSION)), format!("{v} didn't start properly on this PC, so the one from before took its place again. Your settings are as they were. You'll be asked about the next version.")))
}
/// The new version has run for a while without trouble.
pub fn settled() {
    let _ = std::fs::remove_file(note("trying.txt"));
    if bad().is_some_and(|b| b == VERSION) {
        let _ = std::fs::remove_file(note("bad-version.txt"));
    }
    tidy()
}
/// Removes what the last update left behind.
pub fn tidy() {
    for n in ["simple-shell.old.exe", "simple-shell.new.exe"] {
        if let Ok(p) = beside(n) {
            let _ = std::fs::remove_file(p);
        }
    }
}

// ---------------------------------------------------------------- Windows Update

fn searcher() -> Result<(IUpdateSession, IUpdateCollection)> {
    unsafe {
        let s: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_ALL)?;
        let r = s.CreateUpdateSearcher()?.Search(&BSTR::from("IsInstalled=0 and IsHidden=0 and Type='Software' and BrowseOnly=0"))?;
        let l = r.Updates()?;
        Ok((s, l))
    }
}
/// Updates that can go in without asking the person anything.
fn quiet(u: &IUpdate) -> bool {
    unsafe { u.EulaAccepted().map_or(false, |b| b.as_bool()) && u.InstallationBehavior().and_then(|b| b.CanRequestUserInput()).map_or(false, |b| !b.as_bool()) }
}
pub fn windows_check(tx: Tx) {
    job(tx, |tx| {
        let r = searcher().and_then(|(_, l)| unsafe { (0..l.Count()?).map(|i| Ok(l.get_Item(i)?.Title()?.to_string())).collect::<Result<Vec<_>>>() });
        tx.send(Upd::Up(Box::new(move |u| match r {
            Ok(v) => {
                u.win = if v.is_empty() { UpState::Current } else { UpState::Available };
                u.list = v
            }
            Err(e) => u.win = UpState::Failed(if e.code().0 as u32 == 0x8024402C { "Couldn't reach Windows Update.".into() } else { format!("Windows Update isn't available ({:#010x}).", e.code().0) }),
        })))
    })
}
/// Progress shared with the elevated helper: percent, stage, item, count.
struct Share(HANDLE, *mut [u32; 4]);
impl Share {
    const SIZE: usize = 16;
    fn new(make: bool) -> Option<Share> {
        let n = w!("Local\\SimpleShellUpdateProgress");
        unsafe {
            let h = if make { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, Self::SIZE as u32, n).ok()? } else { OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, n).ok()? };
            let p = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, Self::SIZE);
            if p.Value.is_null() {
                let _ = CloseHandle(h);
                return None;
            }
            Some(Share(h, p.Value as *mut _))
        }
    }
    fn read(&self) -> [u32; 4] {
        unsafe { std::ptr::read_volatile(self.1) }
    }
    fn write(&self, v: [u32; 4]) {
        unsafe { std::ptr::write_volatile(self.1, v) }
    }
}
impl Drop for Share {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.1 as *mut _ });
            let _ = CloseHandle(self.0);
        }
    }
}
/// Runs this program again as administrator. Windows asks the person first.
pub fn elevated(arg: &str) -> Res<HANDLE> {
    let me = hs(&std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy());
    let a = hs(arg);
    unsafe {
        let mut i = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"), lpFile: PCWSTR(me.as_ptr()), lpParameters: PCWSTR(a.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
        ShellExecuteExW(&mut i).map_err(|_| "Permission wasn't given, so nothing was changed.".to_string())?;
        Ok(i.hProcess)
    }
}
/// Waits until it is through.
pub fn wait_for(h: HANDLE) -> Res<()> {
    unsafe {
        windows::Win32::System::Threading::WaitForSingleObject(h, 30 * 60_000);
        let mut c = 1;
        let _ = windows::Win32::System::Threading::GetExitCodeProcess(h, &mut c);
        let _ = CloseHandle(h);
        if c == 0 { Ok(()) } else { Err("Part of it couldn't be done.".into()) }
    }
}
pub fn windows_install(tx: Tx) {
    job(tx, |tx| {
        let end = |r: Res<bool>| {
            tx.send(Upd::Up(Box::new(move |u| {
                u.windows_busy = false;
                match r {
                    Ok(b) => {
                        u.win = UpState::Current;
                        u.list.clear();
                        u.reboot = b
                    }
                    Err(e) => u.win = UpState::Failed(e),
                }
            })))
        };
        let Some(sh) = Share::new(true) else { return end(Err("Couldn't start the installer.".into())) };
        sh.write([0; 4]);
        let p = match elevated("--install-windows-updates") {
            Ok(p) => p,
            Err(e) => return end(Err(e)),
        };
        tx.send(Upd::Up(Box::new(|u| {
            u.windows_busy = true;
            u.win = UpState::Working;
            u.pct = 0.;
            u.msg = "Looking for updates".into()
        })));
        let mut last = [u32::MAX; 4];
        loop {
            let over = unsafe { WaitForSingleObject(p, 400) } != WAIT_TIMEOUT;
            let v = sh.read();
            if v != last {
                last = v;
                tx.send(Upd::Up(Box::new(move |u| {
                    u.pct = v[0].min(100) as f32 / 100.;
                    u.msg = match v[1] {
                        1 => format!("Downloading {} of {}", v[2], v[3]),
                        2 => format!("Installing {} of {}", v[2], v[3]),
                        _ => "Looking for updates".into(),
                    }
                })))
            }
            if over {
                break;
            }
        }
        let mut code = 1;
        unsafe {
            let _ = GetExitCodeProcess(p, &mut code);
            let _ = CloseHandle(p);
        }
        end(match code {
            0 => Ok(false),
            3010 => Ok(true),
            2 => Err("Some updates couldn't be installed. Windows Settings has the details.".into()),
            _ => Err("Windows Update stopped before finishing.".into()),
        })
    })
}
/// The elevated half. Exit codes: 0 done, 3010 done but restart, 2 some failed, 1 nothing worked.
pub fn helper() -> i32 {
    com();
    let sh = Share::new(false);
    let say = |v: [u32; 4]| {
        if let Some(s) = &sh {
            s.write(v)
        }
    };
    let r = (|| -> Result<(u32, u32, bool)> {
        unsafe {
            let (s, l) = searcher()?;
            let all: Vec<IUpdate> = (0..l.Count()?).filter_map(|i| l.get_Item(i).ok()).collect();
            let skipped = all.iter().filter(|u| !quiet(u)).count() as u32;
            let v: Vec<IUpdate> = all.into_iter().filter(quiet).collect();
            let n = v.len() as u32;
            let (mut bad, mut boot) = (skipped, false);
            for (i, u) in v.iter().enumerate() {
                let i = i as u32;
                say([i * 100 / n, 1, i + 1, n]);
                let one: IUpdateCollection = CoCreateInstance(&UpdateCollection, None, CLSCTX_ALL)?;
                one.Add(u)?;
                let d = s.CreateUpdateDownloader()?;
                d.SetUpdates(&one)?;
                let ok = d.Download().and_then(|r| r.ResultCode()).map_or(false, |c| c == orcSucceeded || c == orcSucceededWithErrors);
                if !ok {
                    bad += 1;
                    continue;
                }
                say([(i * 100 + 50) / n, 2, i + 1, n]);
                let k = s.CreateUpdateInstaller()?;
                k.SetUpdates(&one)?;
                match k.Install() {
                    Ok(r) => {
                        boot |= r.RebootRequired().map_or(false, |b| b.as_bool());
                        if !r.ResultCode().map_or(false, |c| c == orcSucceeded || c == orcSucceededWithErrors) {
                            bad += 1
                        }
                    }
                    Err(_) => bad += 1,
                }
                say([(i + 1) * 100 / n, 2, i + 1, n]);
            }
            Ok((n, bad, boot))
        }
    })();
    match r {
        Ok((_, b, _)) if b > 0 => 2,
        Ok((_, _, true)) => 3010,
        Ok(_) => 0,
        Err(_) => 1,
    }
}

// ---------------------------------------------------------------- sign-in

const TASK: &str = "Simple Shell";
/// Turns the sign-in task on or off. It runs as the person, with ordinary rights.
pub fn early(on: bool) -> Res<()> {
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let safe = |s: &str| !s.is_empty() && !s.contains(['"', '\r', '\n', '/']);
    if !safe(&user) {
        return Err("Couldn't tell which account to set up.".into());
    }
    let h = elevated(&if on { format!("--sign-in-task on \"{user}\"") } else { "--sign-in-task off".into() })?;
    let mut code = 1;
    unsafe {
        WaitForSingleObject(h, 30_000);
        let _ = GetExitCodeProcess(h, &mut code);
        let _ = CloseHandle(h);
    }
    if code == 0 { Ok(()) } else { Err("Windows didn't accept the sign-in task.".into()) }
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Whether the sign-in task exists.
pub fn early_there() -> bool {
    use std::os::windows::process::CommandExt;
    let exe = format!("{}\\System32\\schtasks.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()));
    std::process::Command::new(exe).creation_flags(0x0800_0000).args(["/Query", "/TN", TASK]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}
/// The elevated half of `early`.
pub fn early_helper(on: bool, user: &str) -> i32 {
    use std::os::windows::process::CommandExt;
    let exe = format!("{}\\System32\\schtasks.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()));
    let mut c = std::process::Command::new(exe);
    c.creation_flags(0x0800_0000); // no console window
    let mut tmp = None;
    if on {
        let Ok(me) = std::env::current_exe() else { return 1 };
        let t = format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{u}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="A"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
<Actions Context="A"><Exec><Command>{e}</Command><Arguments>--startup</Arguments></Exec></Actions></Task>"#,
            u = xml(user),
            e = xml(&me.to_string_lossy())
        );
        let p = std::env::temp_dir().join(format!("simple-shell-task-{}.xml", std::process::id()));
        let b: Vec<u8> = [0xFFu8, 0xFE].into_iter().chain(t.encode_utf16().flat_map(|c| c.to_le_bytes())).collect();
        // fails rather than following something already waiting under that name
        let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut f| std::io::Write::write_all(&mut f, &b));
        if ok.is_err() {
            return 1;
        }
        c.args(["/Create", "/F", "/TN", TASK, "/XML"]).arg(&p);
        tmp = Some(p)
    } else {
        c.args(["/Delete", "/F", "/TN", TASK]);
    }
    let r = c.status().map_or(1, |s| if s.success() { 0 } else { 1 });
    if let Some(p) = tmp {
        let _ = std::fs::remove_file(p);
    }
    r
}
fn original() -> std::path::PathBuf {
    crate::config::dir().join("lock-original.img")
}
/// Shows `path` on Windows' own lock screen, keeping the picture it replaces.
pub fn lock_image(path: Option<String>) -> Res<()> {
    use windows::Storage::{StorageFile, Streams::DataReader};
    use windows::System::UserProfile::LockScreen;
    let no = |e: Error| format!("Windows wouldn't change the lock screen: {}", e.message());
    let set = |p: &std::path::Path| -> Result<()> { LockScreen::SetImageFileAsync(&StorageFile::GetFileFromPathAsync(&hs(&p.to_string_lossy()))?.join()?)?.join() };
    match path {
        Some(p) => {
            if !original().exists() {
                // no way back means no change
                let b = (|| -> Result<Vec<u8>> {
                    let s = LockScreen::GetImageStream()?;
                    let n = s.Size()? as u32;
                    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
                    r.LoadAsync(n)?.join()?;
                    let mut b = vec![0u8; n as usize];
                    r.ReadBytes(&mut b)?;
                    Ok(b)
                })()
                .map_err(no)?;
                if b.is_empty() {
                    return Err("Windows didn't share the current lock screen picture, so it was left alone.".into());
                }
                std::fs::write(original(), b).map_err(|e| e.to_string())?;
            }
            set(std::path::Path::new(&p)).map_err(no)
        }
        None => {
            if original().exists() {
                set(&original()).map_err(no)?;
                let _ = std::fs::remove_file(original());
            }
            Ok(())
        }
    }
}
