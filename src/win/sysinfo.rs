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
/// Runs `f` with the first wireless adapter.
fn wlan<T>(f: impl FnOnce(HANDLE, &WLAN_INTERFACE_INFO) -> T) -> Option<T> {
    unsafe {
        let (mut h, mut ver) = (HANDLE::default(), 0);
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return None;
        }
        let mut out = None;
        let mut l = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut l) == 0 && !l.is_null() {
            if (*l).dwNumberOfItems > 0 {
                out = Some(f(h, &*(*l).InterfaceInfo.as_ptr()))
            }
            WlanFreeMemory(l as *const _);
        }
        WlanCloseHandle(h, None);
        out
    }
}
/// Whether SimpleOS keeps the Wi-Fi steady for a game right now.
static STEADY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Tells the Wi-Fi card not to look for other networks and not to doze. That holds until `loose`, or until SimpleOS
/// is gone, whatever happens to it: Windows takes it back with the handle.
pub fn steady() -> Option<isize> {
    unsafe {
        let (mut h, mut ver) = (HANDLE::default(), 0);
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 { return None }
        let (mut l, mut any) = (std::ptr::null_mut(), false);
        if WlanEnumInterfaces(h, None, &mut l) == 0 && !l.is_null() {
            for i in std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize).iter().filter(|i| i.isState == wlan_interface_state_connected) {
                let (yes, no) = (1i32, 0i32);
                any |= WlanSetInterface(h, &i.InterfaceGuid, wlan_intf_opcode_media_streaming_mode, 4, &yes as *const _ as *const _, None) == 0;
                any |= WlanSetInterface(h, &i.InterfaceGuid, wlan_intf_opcode_background_scan_enabled, 4, &no as *const _ as *const _, None) == 0;
            }
            WlanFreeMemory(l as *const _);
        }
        if !any { WlanCloseHandle(h, None); return None }
        STEADY.store(true, Relaxed);
        Some(h.0 as isize)
    }
}
pub fn loose(h: isize) {
    STEADY.store(false, Relaxed);
    unsafe { WlanCloseHandle(HANDLE(h as *mut _), None); }
}
/// The networks Windows has saved. They hardly ever change, so they are read once in a while.
fn saved(h: HANDLE, g: &GUID) -> Vec<(String, String)> {
    static LAST: std::sync::Mutex<(Option<std::time::Instant>, Vec<(String, String)>)> = std::sync::Mutex::new((None, vec![]));
    let mut last = LAST.lock().unwrap();
    if last.0.is_some_and(|t| t.elapsed().as_secs() < 20) && !STALE.swap(false, Relaxed) { return last.1.clone() }
    let mut v = vec![];
    unsafe {
        let mut l = std::ptr::null_mut();
        if WlanGetProfileList(h, g, None, &mut l) == 0 && !l.is_null() {
            for p in std::slice::from_raw_parts((*l).ProfileInfo.as_ptr(), (*l).dwNumberOfItems as usize) {
                let n = &p.strProfileName;
                let n = String::from_utf16_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(n.len())]);
                let mut x = PWSTR::null();
                let mut kind = "Secured";
                if WlanGetProfile(h, g, &HSTRING::from(n.as_str()), None, &mut x, None, None) == 0 && !x.is_null() {
                    let t = x.to_string().unwrap_or_default();
                    kind = crate::wifi::within(&t, "authentication").map_or("Secured", crate::wifi::said);
                    WlanFreeMemory(x.0 as *const _)
                }
                v.push((n, kind.to_string()))
            }
            WlanFreeMemory(l as *const _)
        }
    }
    *last = (Some(std::time::Instant::now()), v.clone());
    v
}
static STALE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
use std::sync::atomic::Ordering::Relaxed;
fn number(g: &GUID) -> String {
    use windows::Win32::NetworkManagement::IpHelper::*;
    unsafe {
        let mut r = MIB_IF_ROW2::default();
        if ConvertInterfaceGuidToLuid(g, &mut r.InterfaceLuid).0 != 0 || GetIfEntry2(&mut r).0 != 0 { return String::new() }
        r.PhysicalAddress[..(r.PhysicalAddressLength as usize).min(8)].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":")
    }
}
fn wifi() -> Option<Wifi> {
    // for trying the menus where there is no adapter
    if std::env::var_os("SS_TEST_WIFI").is_some() {
        let n = |s: &str, bars, c| Net { ssid: s.into(), bars, secure: true, connected: c, known: c, ..Default::default() };
        return Some(Wifi { on: true, ssid: "Home".into(), bars: 3, nets: vec![n("Home", 3, true), n("Upstairs", 2, false), n("Garden", 1, false)], ..Default::default() })
    }
    wlan(|h, i| unsafe {
        let on = i.isState != wlan_interface_state_not_ready;
        let mut w = Wifi { on, hotspot: hotspot(), known: saved(h, &i.InterfaceGuid), mac: number(&i.InterfaceGuid), ..Default::default() };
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
                let (c, known) = (n.dwFlags & 1 != 0, n.dwFlags & 2 != 0 || w.known.iter().any(|k| k.0 == ssid));
                if c {
                    w.ssid = ssid.clone();
                    w.bars = bars
                }
                match w.nets.iter_mut().find(|x| x.ssid == ssid) {
                    Some(x) => {
                        x.bars = x.bars.max(bars);
                        x.connected |= c;
                        x.known |= known
                    }
                    None => w.nets.push(Net { ssid, bars, secure: n.bSecurityEnabled.as_bool(), connected: c, known, kind: crate::wifi::kind(n.dot11DefaultAuthAlgorithm.0, n.dot11DefaultCipherAlgorithm.0).into() }),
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
        w
    })
}
fn tether() -> Result<windows::Networking::NetworkOperators::NetworkOperatorTetheringManager> {
    use windows::Networking::{Connectivity::NetworkInformation, NetworkOperators::NetworkOperatorTetheringManager};
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&NetworkInformation::GetInternetConnectionProfile()?)
}
/// This PC as a hotspot. Nobody has one without a connection to share.
fn hotspot() -> Option<(bool, String, u32)> {
    use windows::Networking::NetworkOperators::TetheringOperationalState as S;
    type Known = (Option<std::time::Instant>, Option<(bool, String, u32)>);
    static LAST: std::sync::Mutex<Known> = std::sync::Mutex::new((None, None));
    let mut last = LAST.lock().unwrap();
    if last.0.is_some_and(|t| t.elapsed().as_secs() < 15) && !AIR.swap(false, Relaxed) { return last.1.clone() }
    let read = || -> Result<(bool, String, u32)> {
        let t = tether()?;
        Ok((t.TetheringOperationalState()? == S::On, t.GetCurrentAccessPointConfiguration()?.Ssid()?.to_string(), t.ClientCount().unwrap_or(0)))
    };
    *last = (Some(std::time::Instant::now()), read().ok());
    last.1.clone()
}
static AIR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Listens to one sentence with Windows' own speech recognition, and says what it was.
pub fn hear() -> std::result::Result<String, String> {
    use windows::Media::SpeechRecognition::{SpeechRecognitionResultStatus as S, SpeechRecognizer};
    com();
    let go = || -> Result<(S, String)> {
        let r = SpeechRecognizer::new()?;
        let c = r.CompileConstraintsAsync()?.join()?;
        if c.Status()? != S::Success { return Ok((c.Status()?, String::new())) }
        let a = r.RecognizeAsync()?.join()?;
        Ok((a.Status()?, a.Text()?.to_string()))
    };
    match go() {
        Ok((S::Success, t)) => Ok(t),
        Ok((S::UserCanceled | S::TimeoutExceeded, _)) => Ok(String::new()),
        Ok((S::MicrophoneUnavailable, _)) => Err("There is no microphone, or apps may not use it. Look in Settings > Privacy & Security.".into()),
        Err(e) if e.code().0 as u32 == 0x8004_5509 => Err("Windows' speech recognition is off. It can be turned on in Windows' own settings under Privacy & security > Speech.".into()),
        Ok((s, _)) => Err(format!("Windows couldn't make sense of it ({}).", s.0)),
        Err(e) => Err(e.message()),
    }
}
/// Looks for networks, joins, leaves or forgets one. `what` is such as `join:Name`.
pub fn wifi_do(what: &str, tx: Tx) {
    let (k, v) = what.split_once(':').map_or((what.to_string(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
    std::thread::spawn(move || {
        com();
        let news = |tx: &Tx| { STALE.store(true, Relaxed); tx.send(Upd::Wifi(wifi())) };
        match k.as_str() {
            "scan" => {
                // looking around costs a game a tenth of a second and more
                if STEADY.load(Relaxed) { return news(&tx) }
                wlan(|h, i| unsafe { WlanScan(h, &i.InterfaceGuid, None, None, None) });
                // Windows takes up to four seconds
                for _ in 0..4 { std::thread::sleep(Duration::from_millis(1100)); news(&tx) }
            }
            "hotspot" => {
                let done = tether().and_then(|t| if v == "on" { t.StartTetheringAsync()?.join() } else { t.StopTetheringAsync()?.join() });
                let ok = done.as_ref().is_ok_and(|r| r.Status().is_ok_and(|s| s == windows::Networking::NetworkOperators::TetheringOperationStatus::Success));
                AIR.store(true, Relaxed);
                if !ok && v == "on" { tx.send(Upd::Tell("Couldn't turn on the hotspot".into(), "Windows says no to it. A hotspot needs an internet connection to share, and a Wi-Fi adapter that can do it.".into())) }
                news(&tx)
            }
            "leave" => { wlan(|h, i| unsafe { WlanDisconnect(h, &i.InterfaceGuid, None) }); std::thread::sleep(Duration::from_millis(500)); news(&tx) }
            "forget" => { wlan(|h, i| unsafe { WlanDeleteProfile(h, &i.InterfaceGuid, &HSTRING::from(v.as_str()), None) }); std::thread::sleep(Duration::from_millis(400)); news(&tx) }
            "join" | "new" => {
                let (name, xml) = if k == "join" { (v, None) } else {
                    let Ok(j) = serde_json::from_str::<crate::wifi::Join>(&v) else { return };
                    let Some(x) = crate::wifi::profile(&j.name, &j.kind, &j.word, j.hidden) else { return tx.send(Upd::Tell("Can't join this network".into(), "The name or the password can't be right for it.".into())) };
                    (j.name, Some(x))
                };
                let was = wifi().map(|w| w.ssid).unwrap_or_default();
                let ok = wlan(|h, i| unsafe {
                    let n = HSTRING::from(name.as_str());
                    if let Some(x) = &xml {
                        let mut why = 0;
                        if WlanSetProfile(h, &i.InterfaceGuid, 0, &HSTRING::from(x.as_str()), None, true, None, &mut why) != 0 { return false }
                    }
                    let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(n.as_ptr()), pDot11Ssid: std::ptr::null_mut(), pDesiredBssidList: std::ptr::null_mut(), dot11BssType: dot11_BSS_type_infrastructure, dwFlags: 0 };
                    WlanConnect(h, &i.InterfaceGuid, &p, None) == 0
                }).unwrap_or(false);
                let mut there = false;
                for _ in 0..if ok { 30 } else { 0 } {
                    std::thread::sleep(Duration::from_millis(500));
                    let w = wifi();
                    there = w.as_ref().is_some_and(|w| w.ssid == name && w.nets.iter().any(|n| n.connected && n.ssid == name));
                    if there { break }
                }
                if !there {
                    // a password that is wrong isn't worth keeping
                    if xml.is_some() { wlan(|h, i| unsafe { WlanDeleteProfile(h, &i.InterfaceGuid, &HSTRING::from(name.as_str()), None) }); }
                    if !was.is_empty() && was != name { wlan(|h, i| unsafe { let n = HSTRING::from(was.as_str()); let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(n.as_ptr()), pDot11Ssid: std::ptr::null_mut(), pDesiredBssidList: std::ptr::null_mut(), dot11BssType: dot11_BSS_type_infrastructure, dwFlags: 0 }; WlanConnect(h, &i.InterfaceGuid, &p, None) }); }
                    let seen = wifi().is_some_and(|w| w.nets.iter().any(|n| n.ssid == name));
                    let why = if !seen { "The network could not be found." } else if xml.is_some() { "The password may be wrong. Check it and try again." } else { "It didn't answer. You may be too far away from it." };
                    tx.send(Upd::Do(Cmd::App("join".into(), format!("fail:{name}\n{why}"))))
                }
                news(&tx)
            }
            _ => {}
        }
    });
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
            Ok(Note { id: n.Id()?, app, title: t.first().map(|t| crate::tongue::own(t).into_owned()).unwrap_or_default(), body: crate::tongue::own(&t.get(1..).unwrap_or(&[]).join("\n")).into_owned(), time })
        })();
        if let Ok(x) = one {
            o.push(x)
        }
    }
    o.reverse();
    o.truncate(40);
    Ok(o)
}
/// The names of the keys inside a key of the person's own part of the registry.
pub fn reg_keys(k: &str) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &hs(k), None, KEY_READ, &mut h).is_err() { return v }
        for i in 0..400 {
            let mut b = [0u16; 512];
            let mut n = 512u32;
            if RegEnumKeyExW(h, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break }
            v.push(String::from_utf16_lossy(&b[..n as usize]))
        }
        let _ = RegCloseKey(h);
    }
    v
}
fn reg_long(k: &str, v: &str) -> Option<u64> {
    unsafe {
        let (mut d, mut n) = (0u64, 8u32);
        RegGetValueW(HKEY_CURRENT_USER, &hs(k), &hs(v), RRF_RT_REG_QWORD, None, Some(&mut d as *mut _ as *mut _), Some(&mut n)).ok().ok()?;
        Some(d)
    }
}
/// Which apps have the microphone or the camera open: Windows writes down when each began, and that it hasn't stopped.
pub fn using() -> Vec<(bool, String)> {
    let base = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";
    let mut v = vec![];
    for (cam, what) in [(true, "webcam"), (false, "microphone")] {
        let k = format!("{base}\\{what}");
        let old = format!("{k}\\NonPackaged");
        let apps = reg_keys(&k).into_iter().filter(|a| a != "NonPackaged").map(|a| (format!("{k}\\{a}"), a.split('_').next().unwrap_or("").rsplit('.').next().unwrap_or("").to_string()));
        let exes = reg_keys(&old).into_iter().map(|a| (format!("{old}\\{a}"), a.rsplit('#').next().unwrap_or("").trim_end_matches(".exe").to_string()));
        for (k, name) in apps.chain(exes) {
            if reg_long(&k, "LastUsedTimeStop") == Some(0) && reg_long(&k, "LastUsedTimeStart").is_some_and(|t| t > 0) { v.push((cam, name)) }
        }
    }
    v
}
const NOTES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings";
/// How each app may say something, as Windows keeps it.
fn note_apps() -> Vec<(String, u8)> {
    reg_keys(NOTES).into_iter().map(|a| {
        let k = format!("{NOTES}\\{a}");
        let way = if reg_dword(&k, "Enabled") == Some(0) { 2 } else if reg_dword(&k, "ShowBanner") == Some(0) { 1 } else { 0 };
        (a, way)
    }).collect()
}
pub fn note_way(id: &str, way: u8) {
    // only apps Windows itself has listed
    if !reg_keys(NOTES).iter().any(|a| a == id) { return }
    let k = format!("{NOTES}\\{id}");
    let set = |n: &str, v: u32| unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &hs(&k), &hs(n), REG_DWORD.0, Some(&v as *const u32 as *const _), 4); };
    set("Enabled", (way < 2) as u32);
    set("ShowBanner", (way == 0) as u32);
    set("ShowInActionCenter", 1)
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
/// The number the maker gave this computer, from what its firmware says about it.
pub fn serial() -> Option<String> {
    use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};
    let b = unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        let mut b = vec![0u8; n as usize];
        let k = GetSystemFirmwareTable(RSMB, 0, Some(&mut b)) as usize;
        b.truncate(k);
        b
    };
    crate::sys::serial(b.get(8..)?)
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
        maker: reg_str(HKEY_LOCAL_MACHINE, "HARDWARE\\DESCRIPTION\\System\\BIOS", "SystemManufacturer").unwrap_or_default().trim().into(),
        // makers who left it empty wrote one of these
        model: ["SystemFamily", "SystemProductName"].iter().rev().filter_map(|k| reg_str(HKEY_LOCAL_MACHINE, "HARDWARE\\DESCRIPTION\\System\\BIOS", k)).map(|m| m.trim().to_string()).find(|m| m.len() > 2 && !["system product name", "to be filled", "default string", "o.e.m.", "not applicable", "system family"].iter().any(|b| m.to_lowercase().contains(b))).unwrap_or_default(),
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
static WANT_PROCS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PROCS: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
/// Whether somebody looks at the list of programs.
pub fn want_procs(on: bool) {
    if WANT_PROCS.swap(on, Relaxed) != on && on { if let Some(t) = PROCS.get() { t.unpark() } }
}
/// Sleeps, and much longer while a game has the PC to itself or while nobody has touched it for a minute.
fn doze(ms: u64) {
    let slow = || if super::watch::GAME.load(Relaxed) { 10 } else if super::idle() > Duration::from_secs(60) { 5 } else { 1 };
    for n in 1.. {
        std::thread::sleep(Duration::from_millis(ms));
        if n >= slow() { return }
    }
}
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
        let _ = PROCS.set(std::thread::current());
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
                std::thread::park()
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
            if n % 2 == 0 { t.send(Upd::Using(using())) }
            if n % 5 == 0 {
                t.send(Upd::Outputs(outputs().unwrap_or_default()));
                t.send(Upd::Trash(shellio::trash_count()));
            }
            if n % 15 == 0 {
                t.send(Upd::NoteApps(note_apps()));
                t.send(Upd::Drives(shellio::drives()));
            }
            n += 1;
            doze(1000);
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
            doze(4000);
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
            doze(1200);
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
            Cmd::Gear(id, on) => {
                if !super::ears::connect(&id, on) { sh("ms-settings:bluetooth", "", "", "open") }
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
            Cmd::Restart => sh(&system32("shutdown.exe"), if crate::sys::REOPEN.load(std::sync::atomic::Ordering::Relaxed) { "/g /t 0" } else { "/r /t 0" }, "", "open"),
            Cmd::Shutdown => sh(&system32("shutdown.exe"), if crate::sys::REOPEN.load(std::sync::atomic::Ordering::Relaxed) { "/sg /t 0" } else { "/s /t 0" }, "", "open"),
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
/// The games shops have installed here.
pub fn games() -> Vec<crate::games::Game> {
    use crate::games::{epic, steam, Game};
    use windows::Win32::System::Registry::*;
    let mut l = vec![];
    if let Some(p) = reg_str(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath") { l.extend(steam(std::path::Path::new(&p.replace('/', "\\")))) }
    if let Ok(d) = std::env::var("ProgramData") { l.extend(epic(&std::path::Path::new(&d).join("Epic\\EpicGamesLauncher\\Data\\Manifests"))) }
    // GOG and Roblox tell the registry
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &hs("SOFTWARE\\WOW6432Node\\GOG.com\\Games"), None, KEY_READ, &mut k).is_ok() {
            for i in 0..500 {
                let (mut b, mut n) = ([0u16; 64], 64u32);
                if RegEnumKeyExW(k, i, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break }
                let id = String::from_utf16_lossy(&b[..n as usize]);
                let g = |v: &str| reg_str(HKEY_LOCAL_MACHINE, &format!("SOFTWARE\\WOW6432Node\\GOG.com\\Games\\{id}"), v).unwrap_or_default();
                if g("dependsOn").is_empty() && !g("exe").is_empty() { l.push(Game { id: format!("gog:{id}"), name: g("gameName"), from: "GOG".into(), start: g("exe"), dir: g("path"), ..Default::default() }) }
            }
            let _ = RegCloseKey(k);
        }
    }
    if let Some(p) = std::env::var("LOCALAPPDATA").ok().map(|d| std::path::PathBuf::from(d).join("Roblox")).filter(|p| p.join("Versions").is_dir()) { l.push(Game { id: "roblox".into(), name: "Roblox".into(), from: "Roblox".into(), start: "roblox://".into(), dir: p.to_string_lossy().into_owned(), ..Default::default() }) }
    if let Some(p) = std::env::var("APPDATA").ok().map(|d| std::path::PathBuf::from(d).join(".minecraft")).filter(|p| p.is_dir()) { l.push(Game { id: "minecraft".into(), name: "Minecraft".into(), from: "Mojang".into(), start: "minecraft://".into(), dir: p.to_string_lossy().into_owned(), ..Default::default() }) }
    l
}
