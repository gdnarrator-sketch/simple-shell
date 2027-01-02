//! How busy the PC is and how much memory is free, told the way the Mac's kernel tells it: what system monitors ask for.
use crate::base::*;
use crate::objc::*;
const OK: i32 = 0; const BAD: i32 = 4;
/// For each processor: ticks of a hundredth of a second spent for programs, for the system, and idle.
fn busy() -> Vec<[u32; 3]> {
    #[cfg(windows)] { #[link(name = "ntdll")] unsafe extern "system" { fn NtQuerySystemInformation(k: u32, o: *mut [i64; 6], n: u32, got: *mut u32) -> i32; }
        let mut o = [[0i64; 6]; 256]; let mut got = 0; if unsafe { NtQuerySystemInformation(8, o.as_mut_ptr(), 256 * 48, &mut got) } >= 0 && got >= 48 { return o[..got as usize / 48].iter().map(|c| [c[2], c[1] - c[0], c[0]].map(|t| (t.max(0) / 100_000) as u32)).collect() } }
    vec![[0, 0, 1]; cpus()]
}
fn cpus() -> usize { std::thread::available_parallelism().map_or(1, |n| n.get()) }
/// Memory in the PC and what of it is free.
fn memory() -> [u64; 2] {
    #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn GlobalMemoryStatusEx(o: *mut [u64; 8]) -> i32; } let mut o = [64u64, 0, 0, 0, 0, 0, 0, 0]; if unsafe { GlobalMemoryStatusEx(&mut o) } != 0 { return [o[1], o[2]] } }
    [8 << 30, 4 << 30]
}
unsafe fn hand(v: &[u32], o: *mut u32, n: *mut u32) -> i32 { unsafe { if (*n as usize) < v.len() { return BAD } std::ptr::copy_nonoverlapping(v.as_ptr(), o, v.len()); *n = v.len() as u32 } OK }
extern "sysv64" fn host_info(_: u32, k: i32, o: *mut u32, n: *mut u32) -> i32 {
    let (c, m) = (cpus() as u32, memory()[0]); let half = c.div_ceil(2);
    match k { 1 => unsafe { let v = [c, c, m.min(0x7fff_ffff) as u32, 7, 8, 1, half, half, c, c, m as u32, (m >> 32) as u32]; let k = (*n as usize).min(12); if k < 5 { return BAD } hand(&v[..k], o, n) }, _ => BAD }
}
extern "sysv64" fn host_statistics(_: u32, k: i32, o: *mut u32, n: *mut u32) -> i32 {
    match k {
        1 => unsafe { hand(&[500, 500, 500, 500, 500, 500], o, n) },
        3 => { let t = busy().iter().fold([0u32; 3], |a, b| [0, 1, 2].map(|i| a[i].wrapping_add(b[i]))); unsafe { hand(&[t[0], t[1], t[2], 0], o, n) } }
        2 | 4 => { let [all, free] = memory().map(|b| (b / 4096) as u32); let used = all.saturating_sub(free); let wired = used / 4;
            let mut v = vec![free, used - wired, 0, wired]; v.resize(38, 0); if k == 2 { v.truncate(15) } unsafe { let k = (*n as usize).min(v.len()); hand(&v[..k], o, n) } }
        _ => BAD,
    }
}
extern "sysv64" fn host_processor_info(_: u32, k: i32, n: *mut u32, o: *mut usize, got: *mut u32) -> i32 {
    if k != 2 { return BAD } let b = busy(); let bytes = (b.len() * 16).next_multiple_of(4096);
    let Some(p) = crate::mem::take(0, bytes, crate::mem::May { read: true, write: true, run: false }) else { return 3 };
    unsafe { for (i, c) in b.iter().enumerate() { *((p + i * 16) as *mut [u32; 4]) = [c[0], c[1], c[2], 0] } *n = b.len() as u32; *o = p; *got = b.len() as u32 * 4 } OK
}
// ---- where the power comes from
/// Plugged in, percent and seconds left, if the PC has a battery.
fn battery() -> (bool, Option<(bool, i64, i64)>) {
    #[cfg(windows)] { let mut s = unsafe { std::mem::zeroed() }; if unsafe { windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut s) } != 0 { let s: windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS = s;
        return (s.ACLineStatus != 0, (s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255 && s.BatteryLifePercent <= 100).then_some((s.BatteryFlag & 8 != 0, s.BatteryLifePercent as i64, if s.BatteryLifeTime == u32::MAX { -1 } else { s.BatteryLifeTime as i64 }))) } }
    (true, None)
}
fn from_where(plugged: bool) -> Id { ns(if plugged { "AC Power" } else { "Battery Power" }) }
extern "sysv64" fn power_info() -> Id { retain(list(vec![])) }
extern "sysv64" fn power_list(_: Id) -> Id {
    let (plugged, b) = battery(); let n = |v: i64| num(Num::I(v)); let y = |v: bool| num(Num::B(v));
    retain(list(b.map(|(charging, left, secs)| dict([("Name", ns("InternalBattery-0")), ("Type", ns("InternalBattery")), ("Transport Type", ns("Internal")), ("Power Source State", from_where(plugged)), ("Current Capacity", n(left)), ("Max Capacity", n(100)), ("Is Charging", y(charging)), ("Is Charged", y(plugged && left == 100)), ("Is Present", y(true)), ("Time to Empty", n(if plugged { 0 } else if secs < 0 { -1 } else { secs / 60 })), ("Time to Full Charge", n(if charging { -1 } else { 0 })), ("BatteryHealth", ns("Good")), ("Power Source ID", n(1))].into_iter().map(|(k, v)| (ns(k), v)).collect())).into_iter().collect()))
}
extern "sysv64" fn power_one(_: Id, o: Id) -> Id { o }
extern "sysv64" fn power_from(_: Id) -> Id { from_where(battery().0) }
extern "sysv64" fn power_left() -> f64 { match battery() { (false, Some((_, _, s))) if s >= 0 => s as f64, (false, _) => -1., _ => -2. } }
/// What this program uses itself.
extern "sysv64" fn task_info(_: u32, k: i32, o: *mut u32, n: *mut u32) -> i32 {
    let mut mine = [0u64; 2];
    #[cfg(windows)] { #[link(name = "kernel32")] unsafe extern "system" { fn K32GetProcessMemoryInfo(p: isize, o: *mut [u64; 9], n: u32) -> i32; } let mut c = [72u64, 0, 0, 0, 0, 0, 0, 0, 0]; if unsafe { K32GetProcessMemoryInfo(-1, &mut c, 72) } != 0 { mine = [c[2], c[7]] } }
    let two = |v: u64| [v as u32, (v >> 32) as u32];
    match k {
        20 => { let v = [two(mine[1]), two(mine[0]), two(mine[0]), [0, 0], [0, 0], [1, 0]].concat(); unsafe { hand(&v, o, n) } }
        22 => { let mut v = vec![0u32; 38]; v[0..2].copy_from_slice(&two(mine[1])); v[3] = 4096; v[4..6].copy_from_slice(&two(mine[0])); v[6..8].copy_from_slice(&two(mine[0])); v[36..38].copy_from_slice(&two(mine[0])); unsafe { let k = (*n as usize).min(v.len()); hand(&v[..k], o, n) } }
        _ => BAD,
    }
}
pub fn all() -> Vec<crate::c::T> { vec![crate::table! { "_IOPSCopyPowerSourcesInfo" => power_info, "_IOPSCopyPowerSourcesList" => power_list, "_IOPSGetPowerSourceDescription" => power_one, "_IOPSGetProvidingPowerSourceType" => power_from, "_IOPSGetTimeRemainingEstimate" => power_left, "_host_info" => host_info, "_host_statistics" => host_statistics, "_host_statistics64" => host_statistics, "_host_processor_info" => host_processor_info, "_task_info" => task_info }] }

#[test] fn tells_of_the_pc() { let mut o = [0u32; 38]; let mut n = 38; assert_eq!(host_statistics(0, 4, o.as_mut_ptr(), &mut n), OK); assert_eq!(n, 38); assert!(o[0] > 0 && o[1] > 0); let (mut c, mut p, mut g) = (0, 0, 0); assert_eq!(host_processor_info(0, 2, &mut c, &mut p, &mut g), OK); assert_eq!(g, c * 4); assert!(c > 0 && p != 0); n = 3; assert_eq!(host_info(0, 1, o.as_mut_ptr(), &mut n), BAD) }
