//! Reads and changes the Windows settings on the Performance page, and looks after games.
//! What each setting was before is written down first, so everything can go back exactly.
use super::shellio::{com, hs};
use super::{Tx, Upd};
use crate::perf::{self, ALL};
use crate::sys::Perf;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
enum Val {
    D(u32),
    S(String),
    /// Not there at all
    Gone,
}
struct Reg {
    machine: bool,
    key: String,
    name: &'static str,
    on: Val,
    off: Val,
}
fn root(machine: bool) -> HKEY {
    if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }
}
/// Settings that belong to the power plan in use, by the names we give them.
const POWER: &[(&str, u128, u128)] = &[
    ("parking", 0x54533251_82be_4824_96c1_47b60b740d00, 0x0cc5b647_c1df_4637_891a_dec35c318583),
    ("usbsleep", 0x2a737441_1930_4402_8d77_b2bebba308a3, 0x48e6b7a6_50f5_4782_a5d4_53bb8f07e226),
    ("epp", 0x54533251_82be_4824_96c1_47b60b740d00, 0x36687f9e_e3a5_4dbf_b1dc_15eb381c6863),
    ("boost", 0x54533251_82be_4824_96c1_47b60b740d00, 0xbe337238_0d82_4146_a960_4f3749d470c7),
    ("mincpu", 0x54533251_82be_4824_96c1_47b60b740d00, 0x893dee8e_2bef_41e0_89c6_b55d0929964c),
    ("disksleep", 0x0012ee47_9041_4b5d_9b77_535fba8b1442, 0x6738e2c4_e8a5_4a42_b16a_e040e769756e),
    ("wifisave", 0x19cbb8fa_5279_450e_9fac_8a3d5fedd0c1, 0x12bbebe6_58d6_4636_95bb_3217ef867c1a),
    ("linksleep", 0x501a4d13_42af_4429_9fd1_a8218c268e20, 0xee12f906_d277_404b_b6da_e5fa1a576df5),
];
fn power(k: &str, n: &str) -> Option<(GUID, GUID, GUID)> {
    let p = u128::from_str_radix(k.strip_prefix("power|")?, 16).ok().filter(|p| *p != 0)?;
    let x = POWER.iter().find(|x| x.0 == n)?;
    Some((GUID::from_u128(p), GUID::from_u128(x.1), GUID::from_u128(x.2)))
}
fn read(h: HKEY, k: &str, n: &str) -> Val {
    unsafe {
        if k.starts_with("power|") {
            let mut v = 0;
            return power(k, n).filter(|(p, a, b)| PowerReadACValueIndex(None, Some(p), Some(a), Some(b), &mut v).is_ok()).map_or(Val::Gone, |_| Val::D(v));
        }
        let (k, n) = (hs(k), hs(n));
        let (mut d, mut len) = (0u32, 4u32);
        if RegGetValueW(h, &k, &n, RRF_RT_REG_DWORD, None, Some(&mut d as *mut _ as *mut _), Some(&mut len)).is_ok() {
            return Val::D(d);
        }
        let mut b = [0u16; 1024];
        let mut len = std::mem::size_of_val(&b) as u32;
        if RegGetValueW(h, &k, &n, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut len)).is_ok() {
            return Val::S(String::from_utf16_lossy(&b[..(len as usize / 2).min(b.len())]).trim_end_matches('\0').into());
        }
        Val::Gone
    }
}
fn write(r: &Reg, v: &Val) -> bool {
    unsafe {
        if r.key.starts_with("power|") {
            let (Some((p, a, b)), Val::D(d)) = (power(&r.key, r.name), v) else { return true };
            return PowerWriteACValueIndex(None, &p, Some(&a), Some(&b), *d).is_ok() && (plan() != Some(p) || PowerSetActiveScheme(None, Some(&p)).is_ok());
        }
        let (h, k, n) = (root(r.machine), hs(&r.key), hs(r.name));
        match v {
            Val::D(d) => RegSetKeyValueW(h, &k, &n, REG_DWORD.0, Some(d as *const _ as *const _), 4).is_ok(),
            Val::S(s) => {
                let b: Vec<u16> = s.encode_utf16().chain([0]).collect();
                RegSetKeyValueW(h, &k, &n, REG_SZ.0, Some(b.as_ptr() as *const _), b.len() as u32 * 2).is_ok()
            }
            Val::Gone => {
                let e = RegDeleteKeyValueW(h, &k, &n);
                e.is_ok() || e == ERROR_FILE_NOT_FOUND
            }
        }
    }
}
fn subkeys(k: &str) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &hs(k), None, KEY_READ, &mut h).is_err() {
            return v;
        }
        for i in 0..200 {
            let mut b = [0u16; 256];
            let mut n = 256;
            if RegEnumKeyExW(h, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            v.push(String::from_utf16_lossy(&b[..n as usize]))
        }
        let _ = RegCloseKey(h);
    }
    v
}
const TCP: &str = "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces";
const MEDIA: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile";
const CDM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
const DX: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
const DX_ON: &str = "SwapEffectUpgradeEnable=1;";
const VRR_ON: &str = "VRROptimizeEnable=1;";
const DESK: &str = "Control Panel\\Desktop";
const ADV: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const PERSONAL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const FILES: &str = "SYSTEM\\CurrentControlSet\\Control\\FileSystem";
const UPD: &str = "SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings";
const MAY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";
fn build() -> u32 {
    match read(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuild") { Val::S(s) => s.parse().unwrap_or(0), _ => 0 }
}
/// Every value behind a tweak.
fn regs(id: &str) -> Vec<Reg> {
    let me = |key: &str, name: &'static str, on: Val, off: Val| Reg { machine: false, key: key.into(), name, on, off };
    let pc = |key: &str, name: &'static str, on: Val, off: Val| Reg { machine: true, key: key.into(), name, on, off };
    let s = |v: &str| Val::S(v.into());
    use Val::{Gone, D};
    match id {
        "gamemode" => vec![me("Software\\Microsoft\\GameBar", "AutoGameModeEnabled", D(1), D(0))],
        "dvr" => vec![me("System\\GameConfigStore", "GameDVR_Enabled", D(1), D(0)), me("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled", D(1), D(0))],
        "mmcss" => {
            let g = format!("{MEDIA}\\Tasks\\Games");
            vec![pc(MEDIA, "SystemResponsiveness", D(10), D(20)), pc(&g, "GPU Priority", D(8), D(8)), pc(&g, "Priority", D(6), D(2)), pc(&g, "Scheduling Category", s("High"), s("Medium")), pc(&g, "SFIO Priority", s("High"), s("Normal"))]
        }
        "gpusched" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "HwSchMode", D(2), D(1))],
        "windowed" => {
            // other choices share this line and must survive
            let cur = match read(HKEY_CURRENT_USER, DX, "DirectXUserGlobalSettings") { Val::S(s) => s, _ => String::new() };
            let rest: String = cur.split(';').filter(|p| !p.is_empty() && !p.starts_with("SwapEffectUpgradeEnable")).map(|p| format!("{p};")).collect();
            vec![me(DX, "DirectXUserGlobalSettings", Val::S(format!("{rest}{DX_ON}")), Val::S(format!("{rest}SwapEffectUpgradeEnable=0;")))]
        }
        "mouse" => {
            let k = "Control Panel\\Mouse";
            vec![me(k, "MouseSpeed", s("1"), s("0")), me(k, "MouseThreshold1", s("6"), s("0")), me(k, "MouseThreshold2", s("10"), s("0"))]
        }
        "nagle" => subkeys(TCP)
            .into_iter()
            .map(|g| format!("{TCP}\\{g}"))
            // only adapters that have, or have had, an address
            .filter(|k| ["DhcpIPAddress", "IPAddress"].iter().any(|n| matches!(read(HKEY_LOCAL_MACHINE, k, n), Val::S(a) if !a.is_empty() && a != "0.0.0.0")))
            .flat_map(|k| [pc(&k, "TcpAckFrequency", D(1), Gone), pc(&k, "TCPNoDelay", D(1), Gone)])
            .collect(),
        // each maker names its savings differently; only what a card already has is touched
        "nicbatch" => cards(&["*InterruptModeration"]).into_iter().map(|(k, n)| pc(&k, n, s("1"), s("0"))).collect(),
        "cablesave" => cards(&["*EEE", "EEELinkAdvertisement", "EnableGreenEthernet", "GreenEthernet", "GigaLite", "PowerSavingMode", "AdvancedEEE"]).into_iter().map(|(k, n)| pc(&k, n, s("1"), s("0"))).collect(),
        "nicsleep" => cards(&[""]).into_iter().map(|(k, _)| pc(&k, "PnPCapabilities", D(0), D(24))).collect(),
        "bgdown" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization", "DOPercentageMaxBackgroundBandwidth", Gone, D(20))],
        "throttle" => vec![pc(MEDIA, "NetworkThrottlingIndex", D(u32::MAX), D(10))],
        "p2p" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization", "DODownloadMode", Gone, D(0))],
        "bgapps" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications", "GlobalUserDisabled", D(0), D(1))],
        "edge" => ["StartupBoostEnabled", "BackgroundModeEnabled"].map(|n| pc("SOFTWARE\\Policies\\Microsoft\\Edge", n, Gone, D(0))).into(),
        "tips" => ["SilentInstalledAppsEnabled", "SystemPaneSuggestionsEnabled", "SoftLandingEnabled", "SubscribedContent-338388Enabled", "SubscribedContent-338389Enabled", "SubscribedContent-353698Enabled"].map(|n| me(CDM, n, D(1), D(0))).into(),
        "adid" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled", D(1), D(0))],
        "saver" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\Power\\PowerThrottling", "PowerThrottlingOff", Gone, D(1))],
        "timer" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\kernel", "GlobalTimerResolutionRequests", D(1), Gone)],
        "fso" => {
            let k = "System\\GameConfigStore";
            vec![me(k, "GameDVR_FSEBehaviorMode", D(0), D(2)), me(k, "GameDVR_HonorUserFSEBehaviorMode", D(0), D(1)), me(k, "GameDVR_DXGIHonorFSEWindowsCompatible", D(0), D(1))]
        }
        "vrr" => {
            let cur = match read(HKEY_CURRENT_USER, DX, "DirectXUserGlobalSettings") { Val::S(s) => s, _ => String::new() };
            let rest: String = cur.split(';').filter(|p| !p.is_empty() && !p.starts_with("VRROptimizeEnable")).map(|p| format!("{p};")).collect();
            vec![me(DX, "DirectXUserGlobalSettings", Val::S(format!("{rest}{VRR_ON}")), Val::S(format!("{rest}VRROptimizeEnable=0;")))]
        }
        "mpo" => vec![pc("SOFTWARE\\Microsoft\\Windows\\Dwm", "OverlayTestMode", Gone, D(5))],
        "diagtrack" => vec![pc(&service("DiagTrack"), "Start", D(2), D(4))],
        "sysmain" => vec![pc(&service("SysMain"), "Start", D(2), D(4))],
        "indexing" => vec![pc(&service("WSearch"), "Start", D(2), D(4))],
        "widgets" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Dsh", "AllowNewsAndInterests", Gone, D(0))],
        "wer" => vec![pc("SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting", "Disabled", D(0), D(1))],
        "startdelay" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize", "StartupDelayInMSec", Gone, D(0))],
        "menudelay" => vec![me(DESK, "MenuShowDelay", s("400"), s("80"))],
        "anim" => vec![me("Control Panel\\Desktop\\WindowMetrics", "MinAnimate", s("1"), s("0"))],
        "restartapps" => vec![me("Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon", "RestartApps", D(1), D(0))],
        "hiber" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power", "HiberbootEnabled", D(1), D(0))],
        "endtasks" => vec![me(DESK, "AutoEndTasks", s("1"), s("0"))],
        "parking" | "usbsleep" | "linksleep" | "epp" | "boost" | "mincpu" | "disksleep" | "wifisave" => {
            let k = format!("power|{:032x}", plan().map_or(0, |p| p.to_u128()));
            let (n, on, off) = match id { "parking" => ("parking", 10, 100), "usbsleep" => ("usbsleep", 1, 0), "epp" => ("epp", 0, 33), "boost" => ("boost", 2, 1), "mincpu" => ("mincpu", 100, 5), "disksleep" => ("disksleep", 1200, 0), "wifisave" => ("wifisave", 2, 0), _ => ("linksleep", 1, 0) };
            vec![me(&k, n, D(on), D(off))]
        }
        "foldertypes" => vec![me("Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\Bags\\AllFolders\\Shell", "FolderType", Gone, s("NotSpecified"))],
        "tasksanim" => vec![me(ADV, "TaskbarAnimations", D(1), D(0))],
        "lastaccess" => vec![pc(FILES, "NtfsDisableLastAccessUpdate", D(0x8000_0002), D(0x8000_0001))],
        "shortnames" => vec![pc(FILES, "NtfsDisable8dot3NameCreation", D(2), D(1))],
        "quickquit" => vec![pc("SYSTEM\\CurrentControlSet\\Control", "WaitToKillServiceTimeout", s("2000"), s("5000"))],
        "hung" => vec![me(DESK, "HungAppTimeout", s("2000"), s("5000"))],
        "foreground" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\PriorityControl", "Win32PrioritySeparation", D(38), D(2))],
        // 2 starts with Windows, 3 when something asks for it. Only those that this Windows has and that aren't switched off
        "quietservices" => ["MapsBroker", "WSAIFabricSvc"].iter().map(|n| service(n))
            .filter(|k| matches!(read(HKEY_LOCAL_MACHINE, k, "Start"), Val::D(2 | 3)))
            .map(|k| pc(&k, "Start", D(2), D(3))).collect(),
        "searchart" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings", "IsDynamicSearchBoxEnabled", D(1), D(0))],
        "startads" => vec![me(ADV, "Start_IrisRecommendations", D(1), D(0))],
        "settingsads" => ["SubscribedContent-338393Enabled", "SubscribedContent-353694Enabled", "SubscribedContent-353696Enabled"].map(|n| me(CDM, n, D(1), D(0))).into(),
        "quietedge" => ["HubsSidebarEnabled", "EdgeShoppingAssistantEnabled", "ShowRecommendationsEnabled", "NewTabPageContentEnabled", "SpotlightExperiencesAndRecommendationsEnabled"].map(|n| pc("SOFTWARE\\Policies\\Microsoft\\Edge", n, Gone, D(0))).into(),
        "clicktodo" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsAI", "DisableClickToDo", Gone, D(1))],
        "appai" => ["DisableCocreator", "DisableGenerativeFill", "DisableImageCreator"].map(|n| pc("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\Paint", n, Gone, D(1))).into_iter().chain([pc("SOFTWARE\\Policies\\WindowsNotepad", "DisableAIFeatures", Gone, D(1))]).collect(),
        "dragtray" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\CDP", "DragTrayEnabled", D(1), D(0))],
        "ipv4" => vec![pc("SYSTEM\\CurrentControlSet\\Services\\Tcpip6\\Parameters", "DisabledComponents", D(0x20), Gone)],
        "openpc" => vec![me(ADV, "LaunchTo", D(1), D(2))],
        "compactlist" => vec![me(ADV, "UseCompactMode", D(1), D(0))],
        "winseconds" => vec![me(ADV, "ShowSecondsInSystemClock", D(1), D(0))],
        "utc" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation", "RealTimeIsUniversal", D(1), Gone)],
        "verbose" => vec![pc("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System", "VerboseStatus", D(1), D(0))],
        "bluedetail" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\CrashControl", "DisplayParameters", D(1), D(0))],
        "endtask" => vec![me(&format!("{ADV}\\TaskbarDeveloperSettings"), "TaskbarEndTask", D(1), D(0))],
        "transparency" => vec![me(PERSONAL, "EnableTransparency", D(1), D(0))],
        "titlecolor" => vec![me("Software\\Microsoft\\Windows\\DWM", "ColorPrevalence", D(1), D(0))],
        "scrollbars" => vec![me("Control Panel\\Accessibility", "DynamicScrollbars", D(0), D(1))],
        "snap" => vec![me(DESK, "WindowArrangementActive", s("1"), s("0"))],
        "snapassist" => vec![me(ADV, "SnapAssist", D(1), D(0))],
        "snapbar" => vec![me(ADV, "EnableSnapAssistFlyout", D(1), D(0))],
        "shake" => vec![me(ADV, "DisallowShaking", D(0), D(1))],
        "easycursor" => vec![me("Control Panel\\Cursors", "CursorDeadzoneJumpingSetting", D(1), D(0))],
        "winplaces" => vec![me(DESK, "RestorePreviousStateRecalcBehavior", D(0), D(1))],
        "winaway" => vec![me(DESK, "MonitorRemovalRecalcBehavior", D(0), D(1))],
        "dpifix" => vec![me(DESK, "EnablePerProcessSystemDPI", D(1), D(0))],
        "toasts" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\PushNotifications", "ToastEnabled", D(1), D(0))],
        "notelock" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings", "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK", D(1), D(0))],
        "welcome" => vec![me(CDM, "SubscribedContent-310093Enabled", D(1), D(0))],
        "finish" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement", "ScoobeSystemSettingEnabled", D(1), D(0))],
        "ducking" => vec![me("Software\\Microsoft\\Multimedia\\Audio", "UserDuckingPreference", D(1), D(3))],
        "startsound" => vec![pc("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Authentication\\LogonUI\\BootAnimation", "DisableStartupSound", D(0), D(1))],
        "winext" => vec![me(ADV, "HideFileExt", D(0), D(1))],
        "winhidden" => vec![me(ADV, "Hidden", D(1), D(2))],
        "recent" => vec![me(ADV, "Start_TrackDocs", D(1), D(0))],
        "syncads" => vec![me(ADV, "ShowSyncProviderNotifications", D(1), D(0))],
        "autoplay" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\AutoplayHandlers", "DisableAutoplay", D(0), D(1))],
        "longpaths" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\FileSystem", "LongPathsEnabled", D(1), D(0))],
        "cliphistory" => vec![me("Software\\Microsoft\\Clipboard", "EnableClipboardHistory", D(1), D(0))],
        "prtsc" => vec![me("Control Panel\\Keyboard", "PrintScreenKeyForSnippingEnabled", D(1), D(0))],
        "sticky" => vec![me("Control Panel\\Accessibility\\StickyKeys", "Flags", s("510"), s("506"))],
        "autocorrect" => vec![me("Software\\Microsoft\\TabletTip\\1.7", "EnableAutocorrection", D(1), D(0))],
        "spelling" => vec![me("Software\\Microsoft\\TabletTip\\1.7", "EnableSpellchecking", D(1), D(0))],
        "numlock" => vec![me("Control Panel\\Keyboard", "InitialKeyboardIndicators", s("2"), s("0"))],
        "locktips" => vec![me(CDM, "RotatingLockScreenOverlayEnabled", D(1), D(0)), me(CDM, "SubscribedContent-338387Enabled", D(1), D(0))],
        "storagesense" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\StorageSense\\Parameters\\StoragePolicy", "01", D(1), D(0))],
        "autotime" => vec![pc("SYSTEM\\CurrentControlSet\\Services\\W32Time\\Parameters", "Type", s("NTP"), s("NoSync"))],
        "early" => vec![pc(UPD, "IsContinuousInnovationOptedIn", D(1), D(0))],
        "msupdate" => vec![pc(UPD, "AllowMUUpdateService", D(1), D(0))],
        "updnotice" => vec![pc(UPD, "RestartNotificationsAllowed2", D(1), D(0))],
        "camera" => vec![me(&format!("{MAY}\\webcam"), "Value", s("Allow"), s("Deny"))],
        "mic" => vec![me(&format!("{MAY}\\microphone"), "Value", s("Allow"), s("Deny"))],
        "location" => vec![me(&format!("{MAY}\\location"), "Value", s("Allow"), s("Deny"))],
        "speech" => vec![me("Software\\Microsoft\\Speech_OneCore\\Settings\\OnlineSpeechPrivacy", "HasAccepted", D(1), D(0))],
        "typing" => vec![me("Software\\Microsoft\\InputPersonalization", "RestrictImplicitTextCollection", D(0), D(1)), me("Software\\Microsoft\\InputPersonalization", "RestrictImplicitInkCollection", D(0), D(1))],
        "tailored" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", D(1), D(0))],
        "launches" => vec![me(ADV, "Start_TrackProgs", D(1), D(0))],
        "langlist" => vec![me("Control Panel\\International\\User Profile", "HttpAcceptLanguageOptOut", D(0), D(1))],
        "feedback" => vec![me("Software\\Microsoft\\Siuf\\Rules", "NumberOfSIUFInPeriod", Gone, D(0))],
        "websearch" => vec![me("Software\\Microsoft\\Windows\\CurrentVersion\\Search", "BingSearchEnabled", D(1), D(0))],
        "telemetry" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection", "AllowTelemetry", Gone, D(1))],
        "recall" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsAI", "DisableAIDataAnalysis", Gone, D(1))],
        "activity" => vec![pc("SOFTWARE\\Policies\\Microsoft\\Windows\\System", "PublishUserActivities", Gone, D(0))],
        "remotehelp" => vec![pc("SYSTEM\\CurrentControlSet\\Control\\Remote Assistance", "fAllowToGetHelp", D(1), D(0))],
        _ => vec![],
    }
}
/// Network cards that are really there, each with those of these values it has. An empty name fits every card.
fn cards(names: &[&'static str]) -> Vec<(String, &'static str)> {
    const NET: &str = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e972-e325-11ce-bfc1-08002be10318}";
    subkeys(NET).into_iter().filter(|k| k.len() == 4).map(|k| format!("{NET}\\{k}"))
        // the bit for hardware, as opposed to VPNs and virtual switches
        .filter(|k| matches!(read(HKEY_LOCAL_MACHINE, k, "Characteristics"), Val::D(c) if c & 4 != 0))
        .flat_map(|k| names.iter().filter(|n| n.is_empty() || matches!(read(HKEY_LOCAL_MACHINE, &k, n), Val::S(_))).map(|n| (k.clone(), *n)).collect::<Vec<_>>())
        .collect()
}
fn service(n: &str) -> String {
    format!("SYSTEM\\CurrentControlSet\\Services\\{n}")
}
/// Off as long as Windows has nothing written down.
const FIRST_OFF: &[&str] = &["timer", "quickquit", "hung", "foreground", "ipv4", "openpc", "compactlist", "winseconds", "utc", "verbose", "bluedetail", "endtask", "epp", "boost", "mincpu", "vrr", "restartapps", "titlecolor", "scrollbars", "dpifix", "winext", "winhidden", "longpaths", "cliphistory", "numlock", "storagesense", "early", "msupdate", "speech", "autocorrect", "remotehelp"];
/// Only there from Windows 11 on.
const ELEVEN: &[&str] = &["timer", "clicktodo", "startads", "dragtray", "compactlist", "endtask", "winseconds", "searchart", "widgets", "snapbar", "early", "recall"];
/// Whether a tweak is on, or None where this Windows doesn't have it.
fn state(id: &str) -> Option<bool> {
    let r = regs(id);
    // nothing on this PC that it could change: it isn't offered
    if r.is_empty() { return None }
    let now = |i: usize| read(root(r[i].machine), &r[i].key, r[i].name);
    let win11 = build() >= 22000;
    match id {
        "gamemode" | "adid" => Some(now(0) != Val::D(0)),
        "dvr" => Some(now(0) != Val::D(0) && now(1) != Val::D(0)),
        "mmcss" => Some(matches!(now(0), Val::D(v) if v <= 10) && now(2) == Val::D(6)),
        // the value is there only when the driver knows how
        "gpusched" => match now(0) { Val::D(v) => Some(v == 2), _ => None },
        "windowed" => win11.then(|| matches!(now(0), Val::S(s) if s.contains(DX_ON))),
        "mouse" => Some(now(0) != Val::S("0".into())),
        "nagle" => (!r.is_empty()).then(|| r.iter().all(|x| read(HKEY_LOCAL_MACHINE, &x.key, x.name) == Val::D(1))),
        "nicbatch" | "cablesave" => Some((0..r.len()).any(|i| now(i) != Val::S("0".into()))),
        "nicsleep" => Some((0..r.len()).any(|i| !matches!(now(i), Val::D(v) if v & 16 != 0))),
        "throttle" => Some(now(0) == Val::D(u32::MAX)),
        "p2p" => {
            let user = read(HKEY_USERS, "S-1-5-20\\Software\\Microsoft\\Windows\\CurrentVersion\\DeliveryOptimization\\Settings", "DownloadMode");
            Some(match now(0) { Val::D(v) => !matches!(v, 0 | 99 | 100), _ => !matches!(user, Val::D(0)) && user != Val::S("0".into()) })
        }
        "bgapps" => (!win11).then(|| now(0) != Val::D(1)),
        "edge" => Some(now(0) != Val::D(0) || now(1) != Val::D(0)),
        "tips" => Some(now(0) != Val::D(0) || now(1) != Val::D(0)),
        "saver" => Some(now(0) != Val::D(1)),
        "vrr" => Some(matches!(now(0), Val::S(s) if s.contains(VRR_ON))),
        // numbers in between count as what they are closer to
        "menudelay" => Some(match now(0) { Val::S(v) => v.parse::<u32>().unwrap_or(400) > 150, _ => true }),
        "parking" => match now(0) { Val::D(v) => Some(v < 100), _ => None },
        "usbsleep" | "linksleep" | "wifisave" => match now(0) { Val::D(v) => Some(v > 0), _ => None },
        "epp" => match now(0) { Val::D(v) => Some(v <= 10), _ => None },
        "boost" => match now(0) { Val::D(v) => Some(v == 2), _ => None },
        "mincpu" => match now(0) { Val::D(v) => Some(v >= 90), _ => None },
        "disksleep" => match now(0) { Val::D(v) => Some(v > 0), _ => None },
        // the lowest bit says no
        "lastaccess" => Some(match now(0) { Val::D(v) => v & 1 == 0, _ => true }),
        "shortnames" => Some(match now(0) { Val::D(v) => v != 1 && v != 3, _ => true }),
        "quickquit" | "hung" => Some(match now(0) { Val::S(v) => v.parse::<u32>().unwrap_or(5000) <= 3000, _ => false }),
        "quietservices" => (!r.is_empty()).then(|| (0..r.len()).any(|i| now(i) == Val::D(2))),
        "numlock" => Some(match now(0) { Val::S(v) => v.parse::<u32>().unwrap_or(0) & 2 != 0, _ => false }),
        "sticky" => Some(match now(0) { Val::S(v) => v.parse::<u32>().unwrap_or(510) & 4 != 0, _ => true }),
        "autotime" => Some(now(0) != Val::S("NoSync".into())),
        // services that this Windows doesn't have
        "diagtrack" | "sysmain" | "indexing" => match now(0) { Val::D(v) => Some(v != 4), _ => None },
        _ if r.is_empty() || !win11 && ELEVEN.contains(&id) => None,
        _ => Some((0..r.len()).all(|i| {
            let v = now(i);
            if v == r[i].on { true } else if v == r[i].off { false } else { !FIRST_OFF.contains(&id) }
        })),
    }
}

// ---------------------------------------------------------------- the way back

type Book = BTreeMap<String, Val>;
fn book_file() -> PathBuf {
    crate::config::dir().join("tweaks.json")
}
fn load(p: &Path) -> Book {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn tag(r: &Reg) -> String {
    format!("{}|{}|{}", if r.machine { "pc" } else { "me" }, r.key, r.name)
}
/// Writes down what is about to change, once.
fn note(ids: &[(&'static str, bool)]) -> bool {
    let mut b = load(&book_file());
    for (id, _) in ids {
        for r in regs(id) {
            b.entry(tag(&r)).or_insert_with(|| read(root(r.machine), &r.key, r.name));
        }
    }
    serde_json::to_string_pretty(&b).ok().map_or(false, |s| std::fs::write(book_file(), s).is_ok())
}
/// Sets the values of `ids`, or puts the noted ones back when there are none, on one side only.
fn carry_out(ids: &[(&'static str, bool)], book: &Book, machine: bool) -> bool {
    let mut ok = true;
    if ids.is_empty() {
        for t in ALL {
            for r in regs(t.id).iter().filter(|r| r.machine == machine) {
                if let Some(v) = book.get(&tag(r)) {
                    ok &= write(r, v)
                }
            }
        }
        return ok;
    }
    for (id, on) in ids {
        for r in regs(id).iter().filter(|r| r.machine == machine) {
            let v = if *on { &r.on } else { &r.off };
            ok &= write(r, v)
        }
    }
    ok
}
fn settle(ids: &[(&'static str, bool)]) {
    use windows::Win32::UI::Accessibility::*;
    let has = |id: &str| ids.is_empty() || ids.iter().any(|x| x.0 == id);
    let on = |id: &str| state(id) == Some(true);
    unsafe {
        let set = |what: u32, n: u32| {
            let _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(what), n, None, SPIF_SENDCHANGE);
        };
        if has("menudelay") {
            if let Val::S(v) = read(HKEY_CURRENT_USER, DESK, "MenuShowDelay") {
                set(0x6B, v.parse().unwrap_or(400))
            }
        }
        if has("snap") {
            set(0x83, on("snap") as u32)
        }
        if has("anim") {
            // cbSize and iMinAnimate
            let mut a = [8i32, on("anim") as i32];
            let _ = SystemParametersInfoW(SPI_SETANIMATION, 8, Some(a.as_mut_ptr() as *mut _), SPIF_SENDCHANGE);
        }
        if has("sticky") {
            let mut k = STICKYKEYS { cbSize: std::mem::size_of::<STICKYKEYS>() as u32, ..Default::default() };
            if SystemParametersInfoW(SPI_GETSTICKYKEYS, k.cbSize, Some(&mut k as *mut _ as *mut _), Default::default()).is_ok() {
                k.dwFlags = STICKYKEYS_FLAGS(if on("sticky") { k.dwFlags.0 | 4 } else { k.dwFlags.0 & !4 });
                let _ = SystemParametersInfoW(SPI_SETSTICKYKEYS, k.cbSize, Some(&mut k as *mut _ as *mut _), SPIF_SENDCHANGE);
            }
        }
        for (l, word) in [(["transparency", "titlecolor", "scrollbars"], w!("ImmersiveColorSet")), (["winext", "winhidden", "recent"], w!("ShellState"))] {
            if l.iter().any(|i| has(i)) {
                let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(word.as_ptr() as isize), SMTO_ABORTIFHUNG, 300, None);
            }
        }
    }
    // the pointer follows at once instead of at the next sign-in
    if ids.is_empty() || ids.iter().any(|x| x.0 == "mouse") {
        let n = |k: &str| match read(HKEY_CURRENT_USER, "Control Panel\\Mouse", k) { Val::S(s) => s.parse::<i32>().unwrap_or(0), _ => 0 };
        let mut m = [n("MouseThreshold1"), n("MouseThreshold2"), n("MouseSpeed")];
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETMOUSE, 0, Some(m.as_mut_ptr() as *mut _), SPIF_SENDCHANGE);
        }
    }
}
fn look() -> Vec<(&'static str, bool)> {
    ALL.iter().filter_map(|t| state(t.id).map(|s| (t.id, s))).collect()
}
fn memory() -> Vec<crate::spare::Stick> {
    unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        let mut b = vec![0u8; n as usize];
        if n < 8 || GetSystemFirmwareTable(RSMB, 0, Some(&mut b)) < 8 { return vec![] }
        crate::spare::sticks(&b[8..])
    }
}
/// Reads everything on a thread of its own.
pub fn survey(tx: Tx) {
    std::thread::spawn(move || {
        com();
        let on = look();
        let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let ram = m.ullTotalPhys as f32 / (1u64 << 30) as f32;
        let (gpu, mb) = super::gpu::card().unwrap_or_default();
        let mem = memory();
        tx.send(Upd::Screens(super::display::read()));
        let low = perf::low(ram, super::sysinfo::cores(), &gpu, mb);
        tx.send(Upd::Perf(Box::new(move |p: &mut Perf| {
            p.read = true;
            p.on = on;
            p.ram_gb = ram;
            p.gpu = gpu;
            p.gpu_mb = mb;
            p.low = low;
            p.mem = mem
        })))
    });
}
/// Every setting back to what it was before, for leaving.
pub fn put_back() -> std::result::Result<(), String> {
    if load(&book_file()).is_empty() { Ok(()) } else { change(&[]).map(|_| ()) }
}
/// Does it, and says whether a restart is needed.
fn change(ids: &[(&'static str, bool)]) -> std::result::Result<bool, String> {
    let file = book_file();
    if !ids.is_empty() && !note(ids) {
        return Err("Your current settings couldn't be saved first, so nothing was changed.".into());
    }
    let book = load(&file);
    let admin = if ids.is_empty() { book.keys().any(|k| k.starts_with("pc|")) } else { ids.iter().any(|(id, _)| perf::get(id).map_or(false, |t| t.admin)) };
    if admin {
        let list = if ids.is_empty() { "undo".to_string() } else { ids.iter().filter(|(id, _)| perf::get(id).map_or(false, |t| t.admin)).map(|(i, on)| format!("{i}={}", *on as u8)).collect::<Vec<_>>().join(" ") };
        let h = super::update::elevated(&format!("--tweak \"{}\" {list}", file.display()))?;
        let mut code = 1;
        unsafe {
            WaitForSingleObject(h, 60_000);
            let _ = GetExitCodeProcess(h, &mut code);
            let _ = CloseHandle(h);
        }
        if code != 0 {
            return Err("Windows refused some of the changes.".into());
        }
    }
    if !carry_out(ids, &book, false) {
        return Err("Windows refused some of the changes.".into());
    }
    settle(ids);
    if ids.is_empty() {
        let _ = std::fs::remove_file(&file);
    }
    Ok(if ids.is_empty() { admin } else { ids.iter().any(|(id, _)| perf::get(id).map_or(false, |t| t.reboot)) })
}
/// Turns tweaks on or off; an empty list puts everything back.
pub fn set(tx: Tx, ids: Vec<(&'static str, bool)>) {
    std::thread::spawn(move || {
        com();
        tx.send(Upd::Perf(Box::new(|p| p.busy = true)));
        let r = change(&ids);
        let on = look();
        let re = matches!(r, Ok(true));
        tx.send(Upd::Perf(Box::new(move |p| {
            p.busy = false;
            p.reboot |= re;
            p.on = on
        })));
        if let Err(e) = r {
            tx.send(Upd::Tell("Not everything was changed".into(), e))
        }
    });
}
/// The elevated half of `set`: takes the notes file and ids from our own list, nothing else.
pub fn helper(args: &[String]) -> i32 {
    let Some((file, ids)) = args.split_first() else { return 2 };
    let book = load(Path::new(file));
    let ids = if ids == ["undo".to_string()] {
        vec![]
    } else {
        match perf::parse(ids) { Some(v) if !v.is_empty() => v, _ => return 2 }
    };
    if carry_out(&ids, &book, true) { 0 } else { 1 }
}

// ---------------------------------------------------------------- while a game runs

const FAST: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);
struct Game {
    proc: Option<(isize, u32)>,
    plan: Option<GUID>,
    /// Wi-Fi stays as it is as long as this is open
    air: Option<isize>,
}
static GAME: std::sync::Mutex<Game> = std::sync::Mutex::new(Game { proc: None, plan: None, air: None });
fn plan_file() -> PathBuf {
    crate::config::dir().join("power-plan.txt")
}
fn plan() -> Option<GUID> {
    unsafe {
        let mut p = std::ptr::null_mut();
        PowerGetActiveScheme(None, &mut p).ok().ok()?;
        let g = *p;
        let _ = LocalFree(Some(HLOCAL(p as *mut _)));
        Some(g)
    }
}
/// Full screen, but for watching or reading rather than playing.
pub fn watching(exe: &str) -> bool {
    let n = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    ["chrome.exe", "msedge.exe", "firefox.exe", "wayfarer.exe", "brave.exe", "opera.exe", "vivaldi.exe", "vlc.exe", "mpv.exe", "mpc-hc64.exe", "microsoft.media.player.exe", "video.ui.exe", "powerpnt.exe", "acrobat.exe", "applicationframehost.exe", "explorer.exe", "teams.exe", "zoom.exe", "mstsc.exe", "obs64.exe"].contains(&n.as_str())
}
fn manners(low: bool) {
    unsafe {
        let me = GetCurrentProcess();
        let _ = SetPriorityClass(me, if low { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        let mut s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: if low { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 } };
        let _ = SetProcessInformation(me, ProcessPowerThrottling, &mut s as *mut _ as *mut _, std::mem::size_of_val(&s) as u32);
    }
}
/// Windows may slow down programs it takes for background ones. The desktop isn't one of them.
pub fn awake() { manners(false) }
/// A game has taken the screen.
pub fn start(window: isize, priority: bool, power: bool, wifi: bool) {
    std::thread::spawn(move || unsafe {
        let mut g = GAME.lock().unwrap();
        if priority {
            manners(true);
            let mut pid = 0;
            GetWindowThreadProcessId(HWND(window as *mut _), Some(&mut pid));
            if g.proc.is_none() && pid != 0 {
                // the same switch Task Manager offers; games that forbid it are left alone
                if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                    let was = GetPriorityClass(h);
                    if was == NORMAL_PRIORITY_CLASS.0 && SetPriorityClass(h, ABOVE_NORMAL_PRIORITY_CLASS).is_ok() {
                        g.proc = Some((h.0 as isize, was))
                    } else {
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
        if wifi && g.air.is_none() { g.air = super::sysinfo::steady() }
        let mut st = SYSTEM_POWER_STATUS::default();
        let _ = GetSystemPowerStatus(&mut st);
        if power && g.plan.is_none() && st.ACLineStatus == 1 {
            if let Some(p) = plan().filter(|p| *p != FAST) {
                if std::fs::write(plan_file(), format!("{:032x}", p.to_u128())).is_ok() && PowerSetActiveScheme(None, Some(&FAST)).is_ok() {
                    g.plan = Some(p)
                } else {
                    let _ = std::fs::remove_file(plan_file());
                }
            }
        }
    });
}
/// The game is over, or the shell is leaving. Also mends a power plan left behind by a crash.
pub fn stop() {
    let mut g = GAME.lock().unwrap_or_else(|e| e.into_inner());
    manners(false);
    if let Some(a) = g.air.take() { super::sysinfo::loose(a) }
    unsafe {
        if let Some((h, was)) = g.proc.take() {
            let h = HANDLE(h as *mut _);
            let _ = SetPriorityClass(h, PROCESS_CREATION_FLAGS(was));
            let _ = CloseHandle(h);
        }
        let left = std::fs::read_to_string(plan_file()).ok().and_then(|s| u128::from_str_radix(s.trim(), 16).ok()).map(GUID::from_u128);
        if let Some(p) = g.plan.take().or(left) {
            // unless the person picked another in the meantime
            if plan() == Some(FAST) {
                let _ = PowerSetActiveScheme(None, Some(&p));
            }
            let _ = std::fs::remove_file(plan_file());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tweak_goes_on_and_back_exactly() {
        let r = Reg { machine: false, key: "Software\\SimpleShellTest".into(), name: "Try", on: Val::D(1), off: Val::D(0) };
        for was in [Val::Gone, Val::D(7), Val::S("yes".into())] {
            assert!(write(&r, &was) && read(HKEY_CURRENT_USER, &r.key, r.name) == was);
            assert!(write(&r, &r.on) && read(HKEY_CURRENT_USER, &r.key, r.name) == Val::D(1));
            assert!(write(&r, &was) && read(HKEY_CURRENT_USER, &r.key, r.name) == was);
        }
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &hs(&r.key));
        }
    }
    #[test]
    fn every_admin_tweak_and_only_those_touch_the_machine() {
        for t in ALL.iter().filter(|t| !matches!(t.id, "nagle" | "quietservices" | "nicbatch" | "cablesave" | "nicsleep")) {
            let r = regs(t.id);
            assert!(!r.is_empty(), "{} has no values", t.id);
            assert!(r.iter().all(|r| r.machine == t.admin), "{} is on the wrong side", t.id);
        }
    }
    /// Flips every setting of this very computer and puts it back, so it only runs when asked: SS_TWEAK_TEST=1.
    #[test]
    fn everything_goes_back_as_it_was() {
        if std::env::var_os("SS_TWEAK_TEST").is_none() {
            return eprintln!("skipped: set SS_TWEAK_TEST=1 to change this computer's settings and back");
        }
        let snap = || -> Book { ALL.iter().flat_map(|t| regs(t.id)).map(|r| (tag(&r), read(root(r.machine), &r.key, r.name))).collect() };
        let before = snap();
        let was = look();
        let flip: Vec<_> = was.iter().map(|(id, on)| (*id, !on)).collect();
        for (id, on) in &flip { for r in regs(id) { if !write(&r, if *on { &r.on } else { &r.off }) { eprintln!("way closed: {id} {}", tag(&r)) } } }
        carry_out(&flip, &before, false);
        carry_out(&flip, &before, true);
        for (id, on) in &flip {
            if state(id) != Some(*on) { eprintln!("way unchanged: {id} is {:?}", state(id)) }
        }
        assert!(carry_out(&[], &before, false) && carry_out(&[], &before, true));
        // the shared DirectX line is computed from what is there, so compare what was noted
        let after = snap();
        for (k, v) in &before {
            assert_eq!(after.get(k), Some(v), "{k} wasn't put back")
        }
        assert_eq!(look(), was)
    }
    #[test]
    fn videos_are_not_games() {
        assert!(watching("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe") && !watching("D:\\Games\\Portal\\portal2.exe"));
    }
}
