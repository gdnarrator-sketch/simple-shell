//! Background pollers for audio, power, network, media and notifications, plus the matching setters.
use super::shellio::{self, com, hs};
use super::Upd;
use crate::sys::*;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;
use windows::core::*;
use windows::Devices::Radios::*;
use windows::Media::Control::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

pub type Tx = super::Tx;

fn endpoint() -> Result<IAudioEndpointVolume> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}
fn outputs() -> Result<Vec<(String, String, bool)>> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let cur = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.GetId()?.to_string().unwrap_or_default();
        let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut v = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let id = d.GetId()?.to_string().unwrap_or_default();
            let s = d.OpenPropertyStore(STGM_READ)?;
            let n = s.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName)?.to_string();
            v.push((id.clone(), n, id == cur));
        }
        Ok(v)
    }
}
// The Sound control panel's own interface for changing the default device.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn a1(&self) -> HRESULT;
    unsafe fn a2(&self) -> HRESULT;
    unsafe fn a3(&self) -> HRESULT;
    unsafe fn a4(&self) -> HRESULT;
    unsafe fn a5(&self) -> HRESULT;
    unsafe fn a6(&self) -> HRESULT;
    unsafe fn a7(&self) -> HRESULT;
    unsafe fn a8(&self) -> HRESULT;
    unsafe fn a9(&self) -> HRESULT;
    unsafe fn a10(&self) -> HRESULT;
    unsafe fn set_default(&self, id: PCWSTR, role: u32) -> HRESULT;
}
fn set_output(id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?;
        let h = hs(id);
        for r in 0..3 {
            p.set_default(PCWSTR(h.as_ptr()), r).ok()?
        }
    }
    Ok(())
}

fn with_monitor<T>(f: impl Fn(HANDLE) -> Option<T>) -> Option<T> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut n = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).ok()?;
        let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(m, &mut v).ok()?;
        let r = v.iter().find_map(|p| f(p.hPhysicalMonitor));
        let _ = DestroyPhysicalMonitors(&v);
        r
    }
}
const IOCTL_QUERY: u32 = 0x23_0498;
const IOCTL_SET: u32 = 0x23_049C;
fn lcd() -> Option<HANDLE> {
    unsafe { CreateFileW(w!("\\\\.\\LCD"), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok() }
}
fn brightness() -> Option<f32> {
    unsafe {
        if let Some(h) = lcd() {
            let mut b = [0u8; 3];
            let mut n = 0;
            let ok = DeviceIoControl(h, IOCTL_QUERY, None, 0, Some(b.as_mut_ptr() as *mut _), 3, Some(&mut n), None).is_ok();
            let _ = CloseHandle(h);
            if ok && n == 3 {
                return Some(b[1].max(b[2]).min(100) as f32 / 100.);
            }
        }
    }
    with_monitor(|h| unsafe {
        let (mut a, mut c, mut b) = (0, 0, 0);
        (GetMonitorBrightness(h, &mut a, &mut c, &mut b) != 0 && b > a).then(|| (c - a) as f32 / (b - a) as f32)
    })
}
fn set_brightness(v: f32) {
    unsafe {
        if let Some(h) = lcd() {
            let p = (v * 100.) as u8;
            let b = [3u8, p, p];
            let mut n = 0;
            let ok = DeviceIoControl(h, IOCTL_SET, Some(b.as_ptr() as *const _), 3, None, 0, Some(&mut n), None).is_ok();
            let _ = CloseHandle(h);
            if ok {
                return;
            }
        }
    }
    with_monitor(|h| unsafe {
        let (mut a, mut c, mut b) = (0, 0, 0);
        if GetMonitorBrightness(h, &mut a, &mut c, &mut b) != 0 && b > a {
            SetMonitorBrightness(h, a + ((b - a) as f32 * v) as u32);
            return Some(());
        }
        None
    });
}
fn wifi() -> Option<Wifi> {
    unsafe {
        let (mut h, mut ver) = (HANDLE::default(), 0);
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return None;
        }
        let mut out = None;
        let mut l = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut l) == 0 && !l.is_null() {
            if (*l).dwNumberOfItems > 0 {
                let i = &*(*l).InterfaceInfo.as_ptr();
                let on = i.isState != wlan_interface_state_not_ready;
                let mut w = Wifi { on, ..Default::default() };
                let linked = i.isState == wlan_interface_state_connected;
                let mut nl = std::ptr::null_mut();
                if on && WlanGetAvailableNetworkList(h, &i.InterfaceGuid, 0, None, &mut nl) == 0 && !nl.is_null() {
                    let v = std::slice::from_raw_parts((*nl).Network.as_ptr(), (*nl).dwNumberOfItems as usize);
                    for n in v {
                        let s = &n.dot11Ssid;
                        let ssid = String::from_utf8_lossy(&s.ucSSID[..s.uSSIDLength.min(32) as usize]).to_string();
                        if ssid.is_empty() {
                            continue;
                        }
                        let bars = match n.wlanSignalQuality { 67.. => 3, 34..=66 => 2, _ => 1 };
                        let c = n.dwFlags & 1 != 0;
                        if c {
                            w.ssid = ssid.clone();
                            w.bars = bars
                        }
                        match w.nets.iter_mut().find(|x| x.ssid == ssid) {
                            Some(x) => {
                                x.bars = x.bars.max(bars);
                                x.connected |= c
                            }
                            None => w.nets.push(Net { ssid, bars, secure: n.bSecurityEnabled.as_bool(), connected: c }),
                        }
                    }
                    WlanFreeMemory(nl as *const _);
                }
                if linked && w.ssid.is_empty() {
                    // Windows hides names from apps when location access is off
                    w.ssid = "Connected".into();
                    w.bars = 3
                }
                w.nets.sort_by(|a, b| (b.connected, b.bars).cmp(&(a.connected, a.bars)));
                out = Some(w)
            }
            WlanFreeMemory(l as *const _);
        }
        WlanCloseHandle(h, None);
        out
    }
}
fn radio(k: RadioKind) -> Result<Option<Radio>> {
    let v = Radio::GetRadiosAsync()?.join()?;
    for r in v {
        if r.Kind()? == k {
            return Ok(Some(r));
        }
    }
    Ok(None)
}
fn set_radio(k: RadioKind, on: bool) -> Result<()> {
    Radio::RequestAccessAsync()?.join()?;
    if let Some(r) = radio(k)? {
        r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join()?;
    }
    Ok(())
}
fn session() -> Result<GlobalSystemMediaTransportControlsSession> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?.GetCurrentSession()
}
fn media(last: &mut (String, Option<Arc<crate::gfx::Pixmap>>)) -> Result<Media> {
    let s = session()?;
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let title = p.Title()?.to_string();
    let artist = p.Artist()?.to_string();
    let id = format!("{title}\n{artist}");
    if last.0 != id || last.1.is_none() {
        let art = (|| -> Result<Vec<u8>> {
            use windows::Storage::Streams::*;
            let st = p.Thumbnail()?.OpenReadAsync()?.join()?;
            let n = st.Size()?.min(8 << 20) as u32;
            let b = Buffer::Create(n)?;
            let b = st.ReadAsync(&b, n, InputStreamOptions::None)?.join()?;
            let r = DataReader::FromBuffer(&b)?;
            let mut v = vec![0u8; b.Length()? as usize];
            r.ReadBytes(&mut v)?;
            Ok(v)
        })();
        *last = (id, art.ok().and_then(|b| crate::gfx::decode(&b, 160)).map(Arc::new));
    }
    if title.is_empty() {
        return Err(Error::from(E_FAIL));
    }
    // where it is; players write that down now and then, so the time since counts too
    let (pos, len) = (|| -> Result<(f32, f32)> {
        let t = s.GetTimelineProperties()?;
        let sec = |d: windows::Foundation::TimeSpan| d.Duration as f64 / 1e7;
        let (a, b) = (sec(t.StartTime()?), sec(t.EndTime()?));
        let wrote = t.LastUpdatedTime()?.UniversalTime as f64 / 1e7 - 11_644_473_600.;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
        let since = if playing { (now - wrote).clamp(0., 6. * 3600.) } else { 0. };
        Ok(((sec(t.Position()?) - a + since).clamp(0., (b - a).max(0.)) as f32, (b - a).max(0.) as f32))
    })()
    .unwrap_or_default();
    let seek = s.GetPlaybackInfo().and_then(|i| i.Controls()).and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false);
    Ok(Media { title, artist, app: s.SourceAppUserModelId()?.to_string(), playing, art: last.1.clone(), pos, read: Some(std::time::Instant::now()), len, seek })
}
fn notes() -> Result<Vec<Note>> {
    let l = UserNotificationListener::Current()?;
    if l.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Err(Error::from(E_ACCESSDENIED));
    }
    let v = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
    let now = chrono::Utc::now().timestamp();
    let mut o = vec![];
    for n in v {
        let one = (|| -> Result<Note> {
            let app = n.AppInfo()?.DisplayInfo()?.DisplayName()?.to_string();
            let b = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
            let t: Vec<String> = b.GetTextElements()?.into_iter().filter_map(|x| x.Text().ok()).map(|x| x.to_string()).collect();
            let at = n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600;
            let m = (now - at).max(0) / 60;
            let time = match m { 0 => "now".into(), 1..=59 => format!("{m}m ago"), 60..=1439 => format!("{}h ago", m / 60), _ => format!("{}d ago", m / 1440) };
            Ok(Note { id: n.Id()?, app, title: t.first().cloned().unwrap_or_default(), body: t.get(1..).unwrap_or(&[]).join("\n"), time })
        })();
        if let Ok(x) = one {
            o.push(x)
        }
    }
    o.reverse();
    o.truncate(40);
    Ok(o)
}
pub fn reg_str(root: HKEY, k: &str, v: &str) -> Option<String> {
    unsafe {
        let mut b = [0u16; 256];
        let mut n = 512u32;
        RegGetValueW(root, &hs(k), &hs(v), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).ok().ok()?;
        Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
    }
}
pub fn reg_dword(k: &str, v: &str) -> Option<u32> {
    unsafe {
        let (mut d, mut n) = (0u32, 4u32);
        RegGetValueW(HKEY_CURRENT_USER, &hs(k), &hs(v), RRF_RT_REG_DWORD, None, Some(&mut d as *mut _ as *mut _), Some(&mut n)).ok().ok()?;
        Some(d)
    }
}
fn host() -> Host {
    let e = |k: &str| std::env::var(k).unwrap_or_default();
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let (w, h) = unsafe {
        let _ = GlobalMemoryStatusEx(&mut m);
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let nt = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build: u32 = reg_str(HKEY_LOCAL_MACHINE, nt, "CurrentBuild").and_then(|s| s.parse().ok()).unwrap_or(0);
    let ed = reg_str(HKEY_LOCAL_MACHINE, nt, "EditionID").unwrap_or_default().replace("Professional", "Pro").replace("Core", "Home");
    Host {
        computer: e("COMPUTERNAME"),
        user: e("USERNAME"),
        cpu: reg_str(HKEY_LOCAL_MACHINE, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_default().replace("(R)", "").replace("(TM)", "").trim().into(),
        ram: format!("{} GB", (m.ullTotalPhys as f64 / (1u64 << 30) as f64).round()),
        // ProductName still says 10 on Windows 11, so go by build number
        os: format!("{} {ed} {}", if build >= 22000 { 11 } else { 10 }, reg_str(HKEY_LOCAL_MACHINE, nt, "DisplayVersion").unwrap_or_default()),
        screen: format!("{w} × {h}"),
    }
}
fn load(prev: &mut (u64, u64)) -> f32 {
    unsafe {
        let (mut i, mut k, mut u) = Default::default();
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
        let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        let (idle, tot) = (f(i), f(k) + f(u));
        let (di, dt) = (idle.wrapping_sub(prev.0), tot.wrapping_sub(prev.1));
        *prev = (idle, tot);
        if dt == 0 { 0. } else { (1. - di as f32 / dt as f32).clamp(0., 1.) }
    }
}
/// Set while System Monitor is open; the process list is only read then.
pub static WANT_PROCS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
type Times = std::collections::HashMap<u32, u64>;
fn procs(prev: &mut Times, dt: f64, cores: u32) -> Vec<Proc> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::ProcessStatus::*;
    let mut v = vec![];
    let mut now = Times::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            let pid = e.th32ProcessID;
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let mut p = Proc { pid, name: String::from_utf16_lossy(&e.szExeFile[..n]).trim_end_matches(".exe").into(), threads: e.cntThreads, ..Default::default() };
            if pid != 0 {
                if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                    p.mine = true;
                    let mut m = PROCESS_MEMORY_COUNTERS::default();
                    if GetProcessMemoryInfo(h, &mut m, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32).is_ok() {
                        p.mem = m.WorkingSetSize as u64
                    }
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    if GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u).is_ok() {
                        let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                        let t = f(k) + f(u);
                        if let Some(o) = prev.get(&pid) {
                            p.cpu = (t.saturating_sub(*o) as f64 / 1e7 / dt / cores as f64 * 100.).min(100.) as f32
                        }
                        now.insert(pid, t);
                    }
                    let mut b = [0u16; 600];
                    let mut n = 600;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() {
                        p.exe = String::from_utf16_lossy(&b[..n as usize])
                    }
                    let _ = CloseHandle(h);
                }
                v.push(p)
            }
            ok = Process32NextW(s, &mut e).is_ok()
        }
        let _ = CloseHandle(s);
    }
    *prev = now;
    v
}
pub fn cores() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}
/// The two-letter region Windows is set to.
pub fn geo() -> String {
    let mut b = [0u16; 16];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultGeoName(&mut b) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}
fn kill(pid: u32, force: bool) {
    unsafe {
        if force {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
            }
            return;
        }
        // ask nicely: close its windows, so it can offer to save
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                let mut p = 0;
                GetWindowThreadProcessId(h, Some(&mut p));
                if p == l.0 as u32 && IsWindowVisible(h).as_bool() {
                    let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            TRUE
        }
        let _ = EnumWindows(Some(cb), LPARAM(pid as isize));
    }
}
pub fn spawn(tx: Tx) {
    let t = tx.clone();
    std::thread::spawn(move || {
        let mut prev = Times::new();
        let mut at = std::time::Instant::now();
        loop {
            if WANT_PROCS.load(std::sync::atomic::Ordering::Relaxed) {
                let dt = at.elapsed().as_secs_f64().max(0.2);
                at = std::time::Instant::now();
                t.send(Upd::Procs(procs(&mut prev, dt, cores())));
                std::thread::sleep(Duration::from_millis(1500))
            } else {
                prev.clear();
                std::thread::sleep(Duration::from_millis(250))
            }
        }
    });
    // Win32 facts: quick calls, once a second
    let t = tx.clone();
    std::thread::spawn(move || {
        com();
        t.send(Upd::Host(host()));
        let mut cpu = (0, 0);
        let mut n = 0u32;
        loop {
            let a = unsafe { endpoint().and_then(|e| Ok((e.GetMasterVolumeLevelScalar()?, e.GetMute()?.as_bool()))) }.ok();
            t.send(Upd::Audio(a));
            let mut p = SYSTEM_POWER_STATUS::default();
            unsafe {
                let _ = GetSystemPowerStatus(&mut p);
            }
            let b = (p.BatteryFlag & 128 == 0 && p.BatteryFlag != 255 && p.BatteryLifePercent <= 100).then_some((p.BatteryLifePercent, p.ACLineStatus == 1));
            t.send(Upd::Battery(b));
            if n % 1 == 0 {
                let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                unsafe {
                    let _ = GlobalMemoryStatusEx(&mut m);
                }
                t.send(Upd::Load(load(&mut cpu), m.dwMemoryLoad as f32 / 100.));
            }
            if n % 5 == 0 {
                t.send(Upd::Outputs(outputs().unwrap_or_default()));
                t.send(Upd::Trash(shellio::trash_count()));
            }
            if n % 15 == 0 {
                t.send(Upd::Drives(shellio::drives()));
            }
            n += 1;
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
    // Network and display: these can be slow, so they get their own thread
    let t = tx.clone();
    std::thread::spawn(move || {
        com();
        let mut n = 0u32;
        loop {
            t.send(Upd::Wifi(wifi()));
            use windows::Win32::Networking::NetworkListManager::*;
            let on = unsafe { CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL).and_then(|m| m.IsConnected()) };
            t.send(Upd::Online(on.map_or(false, |b| b.as_bool())));
            if n % 5 == 0 {
                t.send(Upd::Bright(brightness()));
            }
            n += 1;
            std::thread::sleep(Duration::from_secs(4));
        }
    });
    // WinRT services
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let _ = UserNotificationListener::Current().and_then(|l| l.RequestAccessAsync()).and_then(|a| a.join());
        let mut art = Default::default();
        let mut n = 0u32;
        loop {
            tx.send(Upd::Media(media(&mut art).ok()));
            if n % 3 == 0 {
                tx.send(Upd::Notes(notes().ok()));
                let b = radio(RadioKind::Bluetooth).ok().flatten().and_then(|r| r.State().ok()).map(|s| s == RadioState::On);
                tx.send(Upd::Bluetooth(b));
            }
            n += 1;
            std::thread::sleep(Duration::from_millis(1200));
        }
    });
}
fn sh(file: &str, args: &str, dir: &str, verb: &str) {
    let (f, a, d, v) = (hs(file), hs(args), hs(dir), hs(verb));
    let r = unsafe {
        // what somebody opens may come to the front
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        ShellExecuteW(None, &v, &f, &a, &d, SW_SHOWNORMAL)
    };
    if r.0 as isize <= 32 && verb == "open" && args.is_empty() {
        // no handler: let Windows offer a choice of apps
        unsafe {
            ShellExecuteW(None, w!("openas"), &f, None, None, SW_SHOWNORMAL);
        }
    }
}
fn system32(n: &str) -> String {
    format!("{}\\System32\\{n}", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))
}
/// Runs commands that may block, away from the UI thread.
pub fn worker(rx: Receiver<Cmd>, _tx: Tx) {
    std::thread::spawn(move || {
        com();
        while let Ok(mut c) = rx.recv() {
            // while a slider is dragged only the newest value matters
            let mut later = vec![];
            while let Ok(n) = rx.try_recv() {
                if std::mem::discriminant(&n) == std::mem::discriminant(&c) && matches!(n, Cmd::Volume(_) | Cmd::Brightness(_) | Cmd::AppVolume(..)) {
                    c = n
                } else {
                    later.push(n)
                }
            }
            for c in std::iter::once(c).chain(later) {
                run(c)
            }
        }
    });
}
fn run(c: Cmd) {
    unsafe {
        match c {
            Cmd::Volume(v) => {
                let _ = endpoint().and_then(|e| e.SetMasterVolumeLevelScalar(v, std::ptr::null()));
            }
            Cmd::Mute(m) => {
                let _ = endpoint().and_then(|e| e.SetMute(m, std::ptr::null()));
            }
            Cmd::AppVolume(k, v) => super::voices::set(&k, Some(v), None),
            Cmd::AppMute(k, m) => super::voices::set(&k, None, Some(m)),
            Cmd::Output(id) => {
                let _ = set_output(&id);
            }
            Cmd::Brightness(v) => set_brightness(v),
            Cmd::Wifi(on) => {
                let _ = set_radio(RadioKind::WiFi, on);
            }
            Cmd::Bluetooth(on) => {
                let _ = set_radio(RadioKind::Bluetooth, on);
            }
            Cmd::PlayPause => {
                let _ = session().and_then(|s| s.TryTogglePlayPauseAsync()).and_then(|a| a.join());
            }
            Cmd::Seek(t) => {
                let _ = session().and_then(|s| s.TryChangePlaybackPositionAsync((t as f64 * 1e7) as i64)).and_then(|a| a.join());
            }
            Cmd::Next => {
                let _ = session().and_then(|s| s.TrySkipNextAsync()).and_then(|a| a.join());
            }
            Cmd::Prev => {
                let _ = session().and_then(|s| s.TrySkipPreviousAsync()).and_then(|a| a.join());
            }
            Cmd::Launch(k, dir) if k == "term:" => {
                let r = ShellExecuteW(None, w!("open"), w!("wt.exe"), w!("-d ."), &hs(&dir), SW_SHOWNORMAL);
                if r.0 as isize <= 32 {
                    ShellExecuteW(None, w!("open"), &hs(&system32("cmd.exe")), None, &hs(&dir), SW_SHOWNORMAL);
                }
            }
            Cmd::Launch(_, p) => {
                if super::shield::gate(&p) && !super::shield::apart(&p) {
                    sh(&p, "", "", "open")
                }
            }
            Cmd::Open(p) => {
                if !super::shield::gate(&p) || super::shield::apart(&p) {
                    return;
                }
                let d = std::path::Path::new(&p).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                sh(&p, "", &d, "open")
            }
            Cmd::Elevate(p) => {
                if super::shield::gate(&p) {
                    sh(&p, "", &std::path::Path::new(&p).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), "runas")
                }
            }
            Cmd::OpenWith(p) => {
                ShellExecuteW(None, w!("openas"), &hs(&p), None, None, SW_SHOWNORMAL);
            }
            Cmd::Uri(u) => sh(&u, "", "", "open"),
            Cmd::Lock => {
                let _ = windows::Win32::System::Shutdown::LockWorkStation();
            }
            Cmd::Sleep => {
                let _ = SetSuspendState(false, false, false);
            }
            Cmd::Restart => sh(&system32("shutdown.exe"), "/r /t 0", "", "open"),
            Cmd::Shutdown => sh(&system32("shutdown.exe"), "/s /t 0", "", "open"),
            Cmd::LogOut => sh(&system32("shutdown.exe"), "/l", "", "open"),
            Cmd::EmptyTrash => {
                let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOSOUND);
            }
            Cmd::TaskManager => sh(&system32("Taskmgr.exe"), "", "", "open"),
            Cmd::Kill(p, f) => kill(p, f),
            Cmd::ClassicMenus(on) => super::desk::classic_menus(on),
            Cmd::DismissNote(id) => {
                let _ = UserNotificationListener::Current().and_then(|l| l.RemoveNotification(id));
            }
            Cmd::ClearNotes => {
                let _ = UserNotificationListener::Current().and_then(|l| l.ClearNotifications());
            }
            _ => {}
        }
    }
}
