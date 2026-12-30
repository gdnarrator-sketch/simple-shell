//! What the Mac is doing right now, and the switches to change it.
use super::ffi::*;
use super::{ax, shellio, Tx, Upd};
use crate::sys::*;
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub static WANT_PROCS: AtomicBool = AtomicBool::new(false);
pub static APP_MENUS: AtomicBool = AtomicBool::new(true);
/// Whether something on screen shows what is playing, so Music and Spotify are only asked then.
pub static ISLAND: AtomicBool = AtomicBool::new(false);
pub static PAUSED: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------- sound

const OUT: u32 = four(b"outp");
fn speaker() -> Option<u32> {
    let (mut id, mut n) = (0u32, 4u32);
    let r = unsafe { AudioObjectGetPropertyData(1, &Prop(four(b"dOut"), four(b"glob"), 0), 0, std::ptr::null(), &mut n, &mut id as *mut _ as *mut c_void) };
    (r == 0 && id != 0).then_some(id)
}
fn sound() -> Option<(f32, bool)> {
    let d = speaker()?;
    let (mut v, mut m, mut n) = (0f32, 0u32, 4u32);
    unsafe {
        if AudioObjectGetPropertyData(d, &Prop(four(b"vmvc"), OUT, 0), 0, std::ptr::null(), &mut n, &mut v as *mut _ as *mut c_void) != 0 {
            return None;
        }
        n = 4;
        let _ = AudioObjectGetPropertyData(d, &Prop(four(b"mute"), OUT, 0), 0, std::ptr::null(), &mut n, &mut m as *mut _ as *mut c_void);
    }
    Some((v, m != 0))
}
fn set_sound(v: Option<f32>, m: Option<bool>) {
    let Some(d) = speaker() else { return };
    unsafe {
        if let Some(v) = v {
            AudioObjectSetPropertyData(d, &Prop(four(b"vmvc"), OUT, 0), 0, std::ptr::null(), 4, &v as *const _ as *const c_void);
        }
        if let Some(m) = m {
            let m = m as u32;
            AudioObjectSetPropertyData(d, &Prop(four(b"mute"), OUT, 0), 0, std::ptr::null(), 4, &m as *const _ as *const c_void);
        }
    }
}
fn outputs() -> Vec<(String, String, bool)> {
    let now = speaker().unwrap_or(0);
    let mut n = 0u32;
    let all = Prop(four(b"dev#"), four(b"glob"), 0);
    unsafe {
        if AudioObjectGetPropertyDataSize(1, &all, 0, std::ptr::null(), &mut n) != 0 {
            return vec![];
        }
        let mut ids = vec![0u32; n as usize / 4];
        if AudioObjectGetPropertyData(1, &all, 0, std::ptr::null(), &mut n, ids.as_mut_ptr() as *mut c_void) != 0 {
            return vec![];
        }
        ids.into_iter()
            .filter(|d| {
                // devices with nothing to play through are microphones
                let mut n = 0;
                AudioObjectGetPropertyDataSize(*d, &Prop(four(b"stm#"), OUT, 0), 0, std::ptr::null(), &mut n) == 0 && n > 0
            })
            .filter_map(|d| {
                let (mut s, mut n): (Ref, u32) = (std::ptr::null(), 8);
                if AudioObjectGetPropertyData(d, &Prop(four(b"lnam"), four(b"glob"), 0), 0, std::ptr::null(), &mut n, &mut s as *mut _ as *mut c_void) != 0 || s.is_null() {
                    return None;
                }
                let t = text(s as Id);
                CFRelease(s);
                Some((d.to_string(), t, d == now))
            })
            .collect()
    }
}

// ---------------------------------------------------------------- load

fn ticks() -> [u32; 4] {
    let (mut v, mut n) = ([0i32; 4], 4u32);
    unsafe { host_statistics(mach_host_self(), 3, v.as_mut_ptr(), &mut n) };
    v.map(|x| x as u32)
}
fn memory(total: u64) -> f32 {
    let (mut v, mut n) = ([0i32; 64], 38u32);
    unsafe { host_statistics64(mach_host_self(), 4, v.as_mut_ptr(), &mut n) };
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    // free, active, inactive, wired come first; speculative and compressed further on
    let (free, inactive) = (v[0] as u32 as u64, v[2] as u32 as u64);
    let spec = v[22] as u32 as u64;
    1. - ((free + inactive + spec) * page) as f32 / total.max(1) as f32
}
fn ctl(n: &str) -> String {
    run("/usr/sbin/sysctl", &["-n", n]).unwrap_or_default().trim().into()
}
pub fn cores() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}
fn battery() -> Option<(u8, bool)> {
    let s = run("/usr/bin/pmset", &["-g", "batt"])?;
    parse_battery(&s)
}
pub fn parse_battery(s: &str) -> Option<(u8, bool)> {
    let l = s.lines().find(|l| l.contains("InternalBattery"))?;
    let p = l.split('%').next()?.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    Some((p, s.contains("AC Power")))
}
fn procs() -> Vec<Proc> {
    let me = std::process::id();
    let user = run("/usr/bin/id", &["-un"]).unwrap_or_default();
    let s = run("/bin/ps", &["-axo", "pid=,pcpu=,rss=,user=,comm="]).unwrap_or_default();
    let _ = me;
    parse_procs(&s, user.trim(), cores())
}
pub fn parse_procs(s: &str, user: &str, cores: u32) -> Vec<Proc> {
    s.lines()
        .filter_map(|l| {
            let mut w = l.trim_start().splitn(2, char::is_whitespace);
            let pid = w.next()?.parse().ok()?;
            let mut w = w.next()?.trim_start().splitn(2, char::is_whitespace);
            let cpu: f32 = w.next()?.replace(',', ".").parse().ok()?;
            let mut w = w.next()?.trim_start().splitn(2, char::is_whitespace);
            let mem: u64 = w.next()?.parse().ok()?;
            let mut w = w.next()?.trim_start().splitn(2, char::is_whitespace);
            let who = w.next()?;
            let exe = w.next()?.trim().to_string();
            let name = exe.rsplit('/').next().unwrap_or(&exe).to_string();
            Some(Proc { pid, name, exe, cpu: cpu / 100. / cores.max(1) as f32, mem: mem * 1024, threads: 1, mine: who == user })
        })
        .collect()
}
fn wifi() -> Option<Wifi> {
    autoreleasepool(|_| unsafe {
        let c: Id = msg_send![class!(CWWiFiClient), sharedWiFiClient];
        if c.is_null() {
            return None;
        }
        let i: Id = msg_send![c, interface];
        if i.is_null() {
            return None;
        }
        let on: bool = msg_send![i, powerOn];
        let db: isize = msg_send![i, rssiValue];
        // the name is only given to apps that may use Location
        let s: Id = msg_send![i, ssid];
        let ssid = text(s);
        let bars = if !on || db == 0 { 0 } else if db > -60 { 3 } else if db > -72 { 2 } else { 1 };
        Some(Wifi { on, ssid: if ssid.is_empty() && bars > 0 { "Wi-Fi".into() } else { ssid }, bars, nets: vec![] })
    })
}
fn set_wifi(on: bool) {
    autoreleasepool(|_| unsafe {
        let c: Id = msg_send![class!(CWWiFiClient), sharedWiFiClient];
        let i: Id = if c.is_null() { c } else { msg_send![c, interface] };
        if !i.is_null() {
            let _: bool = msg_send![i, setPower: on, error: std::ptr::null_mut::<*mut AnyObject>()];
        }
    })
}
/// Screen brightness lives in a framework Apple doesn't document, so it is looked up and may be missing.
fn light(set: Option<f32>) -> Option<f32> {
    type G = unsafe extern "C" fn(u32, *mut f32) -> i32;
    type S = unsafe extern "C" fn(u32, f32) -> i32;
    static F: std::sync::OnceLock<Option<(usize, usize, usize)>> = std::sync::OnceLock::new();
    let f = (*F.get_or_init(|| unsafe {
        let h = libc::dlopen(c"/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices".as_ptr(), libc::RTLD_LAZY);
        let m = libc::dlsym(libc::RTLD_DEFAULT, c"CGMainDisplayID".as_ptr());
        if h.is_null() || m.is_null() {
            return None;
        }
        let (g, s) = (libc::dlsym(h, c"DisplayServicesGetBrightness".as_ptr()), libc::dlsym(h, c"DisplayServicesSetBrightness".as_ptr()));
        (!g.is_null() && !s.is_null()).then_some((g as usize, s as usize, m as usize))
    }))?;
    unsafe {
        let d = std::mem::transmute::<usize, unsafe extern "C" fn() -> u32>(f.2)();
        if let Some(v) = set {
            std::mem::transmute::<usize, S>(f.1)(d, v.clamp(0., 1.));
        }
        let mut v = 0f32;
        (std::mem::transmute::<usize, G>(f.0)(d, &mut v) == 0).then_some(v)
    }
}
fn online() -> bool {
    // the default route answers without sending anything anywhere
    run("/sbin/route", &["-n", "get", "default"]).map_or(false, |s| s.contains("interface:"))
}
pub fn host() -> Host {
    let ram = ctl("hw.memsize").parse::<u64>().unwrap_or(0);
    let v = run("/usr/bin/sw_vers", &["-productVersion"]).unwrap_or_default();
    Host {
        computer: run("/usr/sbin/scutil", &["--get", "ComputerName"]).unwrap_or("Mac".into()).trim().into(),
        user: run("/usr/bin/id", &["-F"]).unwrap_or_default().trim().into(),
        cpu: ctl("machdep.cpu.brand_string"),
        ram: format!("{} GB", ram >> 30),
        os: format!("macOS {}", v.trim()),
        screen: String::new(),
        model: ctl("hw.model"),
        maker: "Apple".into(),
    }
}

// ---------------------------------------------------------------- apps and windows

/// What a window belongs to and where it is, to find it again.
#[derive(Clone, Debug, Default)]
pub struct Spot {
    pub pid: i32,
    pub at: Rc,
    pub title: String,
    pub min: bool,
}
pub static SPOTS: Mutex<Vec<(isize, Spot)>> = Mutex::new(vec![]);
pub fn spot(id: isize) -> Option<Spot> {
    SPOTS.lock().unwrap().iter().find(|s| s.0 == id).map(|s| s.1.clone())
}
/// Marks an app that runs without a window.
pub const LONE: isize = 1 << 40;
const MIN: isize = 1 << 41;

pub fn installed() -> Vec<App> {
    let mut v = vec![];
    let mut dirs = vec![("/Applications".into(), 0), ("/System/Applications".into(), 0), (shellio::home().join("Applications"), 0)];
    while let Some((d, deep)) = dirs.pop() {
        let d: std::path::PathBuf = d;
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, n) = (e.path(), e.file_name().to_string_lossy().to_string());
            if let Some(n) = n.strip_suffix(".app") {
                let s = p.to_string_lossy().to_string();
                v.push(App { key: s.clone(), name: if n == "Finder" { "macOS Finder".into() } else { n.into() }, path: s.clone(), exe: s })
            } else if deep < 2 && p.is_dir() && !n.starts_with('.') {
                dirs.push((p, deep + 1))
            }
        }
    }
    for a in &mut v {
        // Simple Shell has a Terminal and Maps of its own
        if matches!(a.name.as_str(), "Terminal" | "Maps") {
            a.name = format!("macOS {}", a.name)
        }
    }
    v.extend(crate::sys::APPS.iter().map(|(k, n)| App { key: (*k).into(), name: (*n).into(), ..Default::default() }));
    v.extend(crate::sse::added());
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}
struct Running {
    pid: i32,
    name: String,
    path: String,
    front: bool,
}
fn running() -> Vec<Running> {
    unsafe {
        let w: Obj = msg_send![class!(NSWorkspace), sharedWorkspace];
        let front: Id = msg_send![&w, frontmostApplication];
        let fp: i32 = if front.is_null() { 0 } else { msg_send![front, processIdentifier] };
        let a: Id = msg_send![&w, runningApplications];
        let me = std::process::id() as i32;
        each(a)
            .into_iter()
            .filter_map(|r| {
                let pol: isize = msg_send![r, activationPolicy];
                let pid: i32 = msg_send![r, processIdentifier];
                if pol != 0 || pid == me {
                    return None;
                }
                let (n, u): (Id, Id) = (msg_send![r, localizedName], msg_send![r, bundleURL]);
                let path = if u.is_null() {
                    String::new()
                } else {
                    let p: Id = msg_send![u, path];
                    text(p)
                };
                let name = text(n);
                Some(Running { pid, name: if name == "Finder" { "macOS Finder".into() } else { name }, path, front: pid == fp })
            })
            .collect()
    }
}
#[derive(PartialEq, Clone)]
struct Seen {
    wins: Vec<Win>,
    active: isize,
    app: String,
    full: bool,
}
fn windows(k: f64) -> (Seen, i32) {
    let run = running();
    let screen = super::surface::screen_h();
    let mut out: Vec<Win> = vec![];
    let mut spots = vec![];
    let mut active = 0;
    let mut full = false;
    let list = unsafe { CGWindowListCopyWindowInfo(1 | 16, 0) };
    for d in each(list) {
        let pid = number(get(d, "kCGWindowOwnerPID")) as i32;
        let Some(a) = run.iter().find(|r| r.pid == pid) else { continue };
        let b = get(d, "kCGWindowBounds");
        let q = rc(number(get(b, "X")), number(get(b, "Y")), number(get(b, "Width")), number(get(b, "Height")));
        if number(get(d, "kCGWindowLayer")) != 0. || q.s.w < 80. || q.s.h < 60. || number(get(d, "kCGWindowAlpha")) < 0.05 {
            continue;
        }
        let id = number(get(d, "kCGWindowNumber")) as isize;
        let title = text(get(d, "kCGWindowName"));
        if a.front && active == 0 {
            active = id;
            full = q.o.y <= 0. && q.s.h >= screen
        }
        let px = |v: f64| (v * k) as i32;
        out.push(Win { id, title: if title.is_empty() { a.name.clone() } else { title.clone() }, key: a.path.clone(), exe: a.path.clone(), app: a.name.clone(), min: false, rect: (px(q.o.x), px(q.o.y), px(q.o.x + q.s.w), px(q.o.y + q.s.h)) });
        spots.push((id, Spot { pid, at: q, title, min: false }));
    }
    if !list.is_null() {
        unsafe { CFRelease(list as Ref) }
    }
    let ok = ax::trusted(false);
    for a in &run {
        if ok {
            for (n, w) in ax::El::app(a.pid).windows().into_iter().enumerate().filter(|w| w.1.minimized()) {
                let id = MIN | (a.pid as isize) << 8 | (n as isize & 0xff);
                let t = w.title();
                out.push(Win { id, title: if t.is_empty() { a.name.clone() } else { t.clone() }, key: a.path.clone(), exe: a.path.clone(), app: a.name.clone(), min: true, rect: (0, 0, 0, 0) });
                spots.push((id, Spot { pid: a.pid, at: Rc::default(), title: t, min: true }));
            }
        }
        if !out.iter().any(|w| w.key == a.path) && a.name != "macOS Finder" {
            // open without a window, as Mac apps often are
            let id = LONE | a.pid as isize;
            out.push(Win { id, title: a.name.clone(), key: a.path.clone(), exe: a.path.clone(), app: a.name.clone(), min: false, rect: (0, 0, 0, 0) });
            spots.push((id, Spot { pid: a.pid, ..Default::default() }));
            if a.front && active == 0 {
                active = id
            }
        }
    }
    *SPOTS.lock().unwrap() = spots;
    let f = run.iter().find(|r| r.front);
    (Seen { wins: out, active, app: f.map_or(String::new(), |f| f.name.clone()), full }, f.map_or(0, |f| f.pid))
}

// ---------------------------------------------------------------- threads

pub fn spawn(tx: Tx, scale: f32) {
    let t = tx.clone();
    std::thread::spawn(move || {
        t.send(Upd::Host(host()));
        let total = ctl("hw.memsize").parse::<u64>().unwrap_or(1);
        let mut last = ticks();
        let mut n = 0u32;
        loop {
            t.send(Upd::Audio(sound()));
            let now = ticks();
            let d: Vec<f32> = (0..4).map(|i| now[i].wrapping_sub(last[i]) as f32).collect();
            last = now;
            let sum: f32 = d.iter().sum();
            t.send(Upd::Load(if sum > 0. { 1. - d[2] / sum } else { 0. }, memory(total)));
            if n % 5 == 0 {
                t.send(Upd::Wifi(wifi()));
                t.send(Upd::Outputs(autoreleasepool(|_| outputs())));
                t.send(Upd::Bright(light(None)));
                t.send(Upd::Trash(shellio::trash_count()))
            }
            if n % 20 == 0 {
                t.send(Upd::Battery(battery()));
                t.send(Upd::Online(online()));
                t.send(Upd::Drives(shellio::drives()))
            }
            if WANT_PROCS.load(Relaxed) {
                t.send(Upd::Procs(procs()))
            }
            n += 1;
            std::thread::sleep(Duration::from_secs(1))
        }
    });
    let t = tx.clone();
    std::thread::spawn(move || {
        let (mut old, mut pid, mut menu_at): (Option<Seen>, i32, Instant) = (None, 0, Instant::now());
        loop {
            if !PAUSED.load(Relaxed) {
                autoreleasepool(|_| {
                    let (s, p) = windows(scale as f64);
                    if old.as_ref() != Some(&s) {
                        old = Some(s.clone());
                        t.send(Upd::Wins(s.wins, s.active, s.app, s.full))
                    }
                    // a new app in front, or its menus may have changed since
                    if p != pid || menu_at.elapsed() > Duration::from_secs(6) {
                        pid = p;
                        menu_at = Instant::now();
                        let m = if p != 0 && APP_MENUS.load(Relaxed) && ax::trusted(false) { ax::menus(p) } else { vec![] };
                        t.send(Upd::Menus(m))
                    }
                });
            }
            std::thread::sleep(Duration::from_millis(350))
        }
    });
    let t = tx.clone();
    std::thread::spawn(move || {
        let mut had = false;
        let mut art: (String, Option<Arc<crate::gfx::Pixmap>>) = Default::default();
        loop {
            let m = if ISLAND.load(Relaxed) && !PAUSED.load(Relaxed) { autoreleasepool(|_| song(&mut art)) } else { None };
            if m.is_some() || had {
                had = m.is_some();
                t.send(Upd::Media(m))
            }
            std::thread::sleep(Duration::from_millis(if had { 1500 } else { 4000 }))
        }
    });
    std::thread::spawn(move || {
        let mut old = vec![];
        loop {
            let v = installed();
            if v != old {
                old = v.clone();
                tx.send(Upd::Apps(Arc::new(v)))
            }
            std::thread::sleep(Duration::from_secs(60))
        }
    });
}
/// Whose ordinary window is on top of all others.
pub fn on_top() -> i32 {
    let list = unsafe { CGWindowListCopyWindowInfo(1 | 16, 0) };
    let p = each(list).into_iter().find(|d| number(get(*d, "kCGWindowLayer")) == 0. && number(get(*d, "kCGWindowAlpha")) > 0.05).map_or(0, |d| number(get(d, "kCGWindowOwnerPID")) as i32);
    if !list.is_null() {
        unsafe { CFRelease(list as Ref) }
    }
    p
}
/// The topmost windows, in words, for the build's own check.
pub fn pile() -> Vec<String> {
    let list = unsafe { CGWindowListCopyWindowInfo(1 | 16, 0) };
    let v = each(list).into_iter().take(14).map(|d| format!("{} layer {} alpha {:.2}", number(get(d, "kCGWindowOwnerPID")), number(get(d, "kCGWindowLayer")), number(get(d, "kCGWindowAlpha")))).collect();
    if !list.is_null() {
        unsafe { CFRelease(list as Ref) }
    }
    v
}
/// The app that has the keyboard, by process.
pub fn in_front() -> i32 {
    unsafe {
        let w: Obj = msg_send![class!(NSWorkspace), sharedWorkspace];
        let a: Id = msg_send![&w, frontmostApplication];
        if a.is_null() { 0 } else { msg_send![a, processIdentifier] }
    }
}
/// Brings an app to the front.
pub fn front(s: &Spot, key: &str) {
    if ax::trusted(false) && ax::El::app(s.pid).set("AXFrontmost", true) {
        // macOS says yes to this and sometimes does nothing, so look whether it happened
        for _ in 0..6 {
            if in_front() == s.pid {
                return;
            }
            std::thread::sleep(Duration::from_millis(60))
        }
    }
    if !key.is_empty() {
        let _ = run("/usr/bin/open", &["-a", key]);
    }
}
/// Windows' virtual keys as a Mac keyboard numbers them.
fn key(v: u8) -> Option<u16> {
    Some(match v {
        b'A' => 0, b'S' => 1, b'D' => 2, b'F' => 3, b'H' => 4, b'G' => 5, b'Z' => 6, b'X' => 7, b'C' => 8, b'V' => 9, b'B' => 11, b'Q' => 12, b'W' => 13, b'E' => 14, b'R' => 15, b'Y' => 16, b'T' => 17,
        b'O' => 31, b'U' => 32, b'I' => 34, b'P' => 35, b'L' => 37, b'J' => 38, b'K' => 40, b'N' => 45, b'M' => 46, b'0' => 29, 0xBB => 24, 0xBD => 27, 0x7A => 103,
        _ => return None,
    })
}
/// Where a page of Windows' settings lives on a Mac.
fn address(u: &str) -> String {
    let p = |s: &str| format!("x-apple.systempreferences:{s}");
    match u {
        "mac:accessibility" => p("com.apple.preference.security?Privacy_Accessibility"),
        "mac:screen" => p("com.apple.preference.security?Privacy_ScreenCapture"),
        "mac:files" => p("com.apple.preference.security?Privacy_FilesAndFolders"),
        "windowsdefender:" | "ms-settings:privacy" => p("com.apple.settings.PrivacySecurity.extension"),
        "ms-settings:bluetooth" => p("com.apple.BluetoothSettings"),
        "ms-availablenetworks:" | "ms-settings:network-wifi" => p("com.apple.wifi-settings-extension"),
        "ms-settings:network-status" | "ms-settings:network-vpn" | "ms-settings:network-proxy" => p("com.apple.Network-Settings.extension"),
        "ms-settings:display" | "ms-settings:nightlight" => p("com.apple.Displays-Settings.extension"),
        "ms-settings:sound" => p("com.apple.Sound-Settings.extension"),
        "ms-settings:notifications" | "ms-settings:privacy-notifications" => p("com.apple.Notifications-Settings.extension"),
        "ms-settings:quiethours" => p("com.apple.Focus-Settings.extension"),
        "ms-settings:powersleep" => p("com.apple.Battery-Settings.extension"),
        "ms-settings:windowsupdate" => p("com.apple.Software-Update-Settings.extension"),
        "ms-settings:lockscreen" => p("com.apple.Lock-Screen-Settings.extension"),
        "ms-settings:signinoptions" => p("com.apple.Touch-ID-Settings.extension"),
        "ms-settings:printers" => p("com.apple.Print-Scan-Settings.extension"),
        "ms-settings:mousetouchpad" => p("com.apple.Trackpad-Settings.extension"),
        "ms-settings:yourinfo" => p("com.apple.Users-Groups-Settings.extension"),
        "ms-settings:dateandtime" => p("com.apple.Date-Time-Settings.extension"),
        "ms-settings:regionlanguage" | "ms-settings:regionformatting" => p("com.apple.Localization-Settings.extension"),
        "ms-settings:easeofaccess-display" | "ms-settings:easeofaccess-keyboard" | "ms-settings:easeofaccess-narrator" => p("com.apple.Accessibility-Settings.extension"),
        "ms-windows-store:" => "macappstore://".into(),
        "ms-contact-support:" => "https://support.apple.com/mac".into(),
        u if u.starts_with("https://") || u.starts_with("http://") => u.into(),
        _ => p(""),
    }
}
/// Work that may take a moment, away from the interface.
pub fn worker(rx: Receiver<Cmd>) {
    std::thread::spawn(move || {
        for c in rx {
            autoreleasepool(|_| match c {
                Cmd::Volume(v) => set_sound(Some(v), None),
                Cmd::Mute(m) => set_sound(None, Some(m)),
                Cmd::Output(id) => {
                    if let Ok(d) = id.parse::<u32>() {
                        unsafe { AudioObjectSetPropertyData(1, &Prop(four(b"dOut"), four(b"glob"), 0), 0, std::ptr::null(), 4, &d as *const _ as *const c_void) };
                    }
                }
                Cmd::Brightness(v) => drop(light(Some(v))),
                Cmd::Wifi(on) => set_wifi(on),
                Cmd::Seek(s) => {
                    if let Some(p) = player() {
                        script(&format!("tell application \"{p}\" to set player position to {s:.1}"));
                    }
                }
                Cmd::PlayPause => media(16),
                Cmd::Next => media(17),
                Cmd::Prev => media(18),
                Cmd::Launch(_, p) | Cmd::Open(p) => drop(run("/usr/bin/open", &[&p])),
                Cmd::OpenWith(p) => drop(run("/usr/bin/open", &["-R", &p])),
                Cmd::Uri(u) => drop(run("/usr/bin/open", &[&address(&u)])),
                Cmd::Keys(k) => {
                    let mut f = 0u64;
                    for v in &k {
                        match v {
                            0x11 => f |= 1 << 20, // Ctrl on Windows is Command here
                            0x10 => f |= 1 << 17,
                            0x12 => f |= 1 << 19,
                            v => {
                                if let Some(c) = key(*v) {
                                    unsafe {
                                        for d in [true, false] {
                                            let e = CGEventCreateKeyboardEvent(std::ptr::null(), c, d);
                                            CGEventSetFlags(e, f);
                                            CGEventPost(0, e);
                                            CFRelease(e)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Cmd::Lock => drop(run("/usr/bin/pmset", &["displaysleepnow"])),
                Cmd::Sleep => drop(run("/usr/bin/pmset", &["sleepnow"])),
                Cmd::Restart => drop(script("tell application \"System Events\" to restart")),
                Cmd::Shutdown => drop(script("tell application \"System Events\" to shut down")),
                Cmd::LogOut => drop(script("tell application \"System Events\" to log out")),
                Cmd::EmptyTrash => drop(script("tell application \"Finder\" to empty trash")),
                Cmd::Kill(pid, force) => unsafe {
                    libc::kill(pid as i32, if force { libc::SIGKILL } else { libc::SIGTERM });
                },
                _ => {}
            })
        }
    });
}
/// The music player that is open. Nothing is asked of one that isn't, since that would start it.
fn player() -> Option<&'static str> {
    [("com.spotify.client", "Spotify"), ("com.apple.Music", "Music")].into_iter().find(|(id, _)| unsafe {
        let id = ns(id);
        let a: Obj = msg_send![class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![&a, count];
        n > 0
    }).map(|p| p.1)
}
/// What it plays. macOS asks the person once whether Simple Shell may control the player.
fn song(art: &mut (String, Option<Arc<crate::gfx::Pixmap>>)) -> Option<Media> {
    let p = player()?;
    let cover = if p == "Spotify" { "artwork url of current track" } else { "\"\"" };
    let o = script(&format!("tell application \"{p}\"\nset d to duration of current track\nset s to player position\nreturn (player state as string) & linefeed & (name of current track) & linefeed & (artist of current track) & linefeed & (d as string) & linefeed & (s as string) & linefeed & {cover}\nend tell"))?;
    let v: Vec<&str> = o.lines().collect();
    let num = |i: usize| v.get(i).and_then(|s| s.trim().replace(',', ".").parse::<f32>().ok()).unwrap_or(0.);
    // Spotify counts in thousandths
    let len = if p == "Spotify" { num(3) / 1000. } else { num(3) };
    let id = format!("{}\n{}", v.get(1)?, v.get(2)?);
    if art.0 != id {
        // Music hands its cover over as a picture; written to a file of ours and read back
        let pic = (p == "Music").then(|| {
            let f = std::env::temp_dir().join("simple-shell-cover");
            let _ = std::fs::remove_file(&f);
            script(&format!("tell application \"Music\" to set d to data of artwork 1 of current track\nset f to open for access POSIX file \"{}\" with write permission\nwrite d to f\nclose access f", f.display()));
            std::fs::read(&f).ok().and_then(|b| crate::gfx::decode(&b, 160))
        }).flatten();
        *art = (id, pic.map(Arc::new))
    }
    Some(Media { title: v[1].into(), artist: v[2].into(), app: p.into(), playing: v[0].trim() == "playing", art: art.1.clone(), pos: num(4), read: Some(Instant::now()), len, seek: len > 0. })
}
/// Presses a media key, which whatever is playing answers to.
fn media(k: isize) {
    unsafe {
        for (d, f) in [(0xAisize, 0xA00usize), (0xB, 0xB00)] {
            let e: Id = msg_send![class!(NSEvent), otherEventWithType: 14usize, location: Pt::default(), modifierFlags: f, timestamp: 0f64, windowNumber: 0isize, context: std::ptr::null_mut::<AnyObject>(), subtype: 8i16, data1: k << 16 | d << 8, data2: -1isize];
            if !e.is_null() {
                let c: *const c_void = {
                    let p: Id = msg_send![e, performSelector: objc2::sel!(CGEvent)];
                    p as Ref
                };
                CGEventPost(0, c)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_the_tools_print() {
        assert_eq!(parse_battery("Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t84%; discharging; 5:01 remaining present: true"), Some((84, false)));
        assert_eq!(parse_battery("Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining"), Some((100, true)));
        assert_eq!(parse_battery("Now drawing from 'AC Power'"), None);
        let p = parse_procs("  501  12,5  20480 xan /Applications/Some App.app/Contents/MacOS/Some App\n1 0.0 100 root /sbin/launchd", "xan", 2);
        assert_eq!((p[0].name.as_str(), p[0].mem, p[0].mine), ("Some App", 20480 << 10, true));
        assert!(!p[1].mine && p.len() == 2);
    }
    #[test]
    fn the_system_answers() {
        let h = host();
        assert!(h.os.starts_with("macOS 1") || h.os.starts_with("macOS 2"), "{h:?}");
        assert!(!installed().is_empty());
        assert!(!procs().is_empty());
        let m = memory(ctl("hw.memsize").parse().unwrap());
        assert!((0. ..=1.).contains(&m), "{m}");
    }
}
