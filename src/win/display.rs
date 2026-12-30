//! What each display can do, and changing it: scale, refresh rate, HDR, the light sensor, a warmer white.
use crate::sys::Screen;
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::*;
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};

/// The steps Windows has, in percent
const STEPS: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
fn text(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|c| *c == 0).unwrap_or(w.len())])
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    unsafe {
        let (mut p, mut m) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut p, &mut m) != ERROR_SUCCESS { return vec![] }
        let (mut a, mut b) = (vec![DISPLAYCONFIG_PATH_INFO::default(); p as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut p, a.as_mut_ptr(), &mut m, b.as_mut_ptr(), None) != ERROR_SUCCESS { return vec![] }
        a.truncate(p as usize);
        a
    }
}
fn head<T>(kind: i32, id: LUID, n: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind), size: std::mem::size_of::<T>() as u32, adapterId: id, id: n }
}
fn source(p: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
    let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
    s.header = head::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(1, p.sourceInfo.adapterId, p.sourceInfo.id);
    (unsafe { DisplayConfigGetDeviceInfo(&mut s.header) } == 0).then(|| text(&s.viewGdiDeviceName))
}
/// Windows' own Settings asks these two for the scale; they aren't in its handbook, but have stayed the same since Windows 8.1.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct ScaleGet {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    min: i32,
    cur: i32,
    max: i32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct ScaleSet {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    rel: i32,
}
fn scale(p: &DISPLAYCONFIG_PATH_INFO) -> Option<(Vec<u32>, usize, usize)> {
    let mut s = ScaleGet { header: head::<ScaleGet>(-3, p.sourceInfo.adapterId, p.sourceInfo.id), ..Default::default() };
    if unsafe { DisplayConfigGetDeviceInfo(&mut s.header) } != 0 || s.min > 0 { return None }
    // counted from the step Windows recommends
    let rec = (-s.min) as usize;
    let n = (rec as i32 + s.max.max(0)) as usize + 1;
    let cur = (rec as i32 + s.cur.clamp(s.min, s.max)) as usize;
    (n <= STEPS.len()).then(|| (STEPS[..n].to_vec(), rec, cur))
}
fn mode(name: &[u16], n: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut m = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR(name.as_ptr()), n, &mut m) }.as_bool().then_some(m)
}
/// How bright each display gets, and which colors it has, as its maker says.
fn light() -> Vec<(String, f32, bool)> {
    let mut v = vec![];
    unsafe {
        let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() else { return v };
        for a in (0..).map_while(|i| f.EnumAdapters1(i).ok()) {
            for o in (0..).map_while(|i| a.EnumOutputs(i).ok()) {
                let Some(d) = o.cast::<IDXGIOutput6>().ok().and_then(|o| o.GetDesc1().ok()) else { continue };
                // green tells P3 and sRGB apart best
                v.push((text(&d.DeviceName), d.MaxLuminance, d.GreenPrimary[1] > 0.645 && d.RedPrimary[0] > 0.66))
            }
        }
    }
    v
}
pub fn read() -> Vec<Screen> {
    let light = light();
    let sensor = adapts();
    let mut v = vec![];
    for p in paths() {
        let Some(id) = source(&p) else { continue };
        let w = wide(&id);
        let Some(now) = mode(&w, ENUM_CURRENT_SETTINGS) else { continue };
        let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        t.header = head::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(2, p.targetInfo.adapterId, p.targetInfo.id);
        let named = unsafe { DisplayConfigGetDeviceInfo(&mut t.header) } == 0;
        let own = matches!(p.targetInfo.outputTechnology.0, i32::MIN | 6 | 11 | 13);
        let mut rates: Vec<u32> = (0..).map_while(|i| mode(&w, ENUM_DISPLAY_SETTINGS_MODE(i))).filter(|m| (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel) == (now.dmPelsWidth, now.dmPelsHeight, now.dmBitsPerPel)).map(|m| m.dmDisplayFrequency).filter(|r| *r > 1).collect();
        rates.sort_by(|a, b| b.cmp(a));
        rates.dedup();
        let mut sizes: Vec<(u32, u32)> = (0..).map_while(|i| mode(&w, ENUM_DISPLAY_SETTINGS_MODE(i))).filter(|m| m.dmBitsPerPel == now.dmBitsPerPel && m.dmPelsWidth >= 800).map(|m| (m.dmPelsWidth, m.dmPelsHeight)).collect();
        sizes.sort_by(|a, b| b.cmp(a));
        sizes.dedup();
        let mut c = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
        c.header = head::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(9, p.targetInfo.adapterId, p.targetInfo.id);
        let hdr = unsafe { DisplayConfigGetDeviceInfo(&mut c.header) == 0 && c.Anonymous.value & 1 == 1 }.then(|| unsafe { c.Anonymous.value } >> 1 & 1 == 1);
        let (scales, best, at) = scale(&p).unwrap_or_default();
        let l = light.iter().find(|l| l.0 == id);
        v.push(Screen {
            name: if own { "Built-in Display".into() } else if named && t.monitorFriendlyDeviceName[0] != 0 { text(&t.monitorFriendlyDeviceName) } else { "Display".into() },
            own,
            main: unsafe { now.Anonymous1.Anonymous2.dmPosition.x == 0 && now.Anonymous1.Anonymous2.dmPosition.y == 0 },
            w: now.dmPelsWidth,
            h: now.dmPelsHeight,
            rate: now.dmDisplayFrequency,
            rates,
            sizes,
            scale: scales.get(at).copied().unwrap_or(100),
            best: scales.get(best).copied().unwrap_or(100),
            scales,
            hdr,
            nits: l.map_or(0., |l| l.1) as u32,
            wide: l.is_some_and(|l| l.2),
            adapts: if own { sensor } else { None },
            id,
        })
    }
    v.sort_by_key(|s| !s.main);
    v
}
fn find(id: &str) -> Option<DISPLAYCONFIG_PATH_INFO> {
    paths().into_iter().find(|p| source(p).as_deref() == Some(id))
}
pub fn set_scale(id: &str, to: u32) -> Option<()> {
    let p = find(id)?;
    let (l, best, _) = scale(&p)?;
    let n = l.iter().position(|s| *s == to)?;
    let s = ScaleSet { header: head::<ScaleSet>(-4, p.sourceInfo.adapterId, p.sourceInfo.id), rel: n as i32 - best as i32 };
    (unsafe { DisplayConfigSetDeviceInfo(&s.header) } == 0).then_some(())
}
/// Only a size and a rate the display itself says it can do. Without a rate, the fastest there is up to the one now.
pub fn set_mode(id: &str, size: Option<(u32, u32)>, rate: Option<u32>) -> Option<()> {
    let w = wide(id);
    let now = mode(&w, ENUM_CURRENT_SETTINGS)?;
    let size = size.unwrap_or((now.dmPelsWidth, now.dmPelsHeight));
    let mut m = (0..).map_while(|i| mode(&w, ENUM_DISPLAY_SETTINGS_MODE(i))).filter(|m| (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel) == (size.0, size.1, now.dmBitsPerPel) && rate.is_none_or(|r| r == m.dmDisplayFrequency)).max_by_key(|m| (m.dmDisplayFrequency <= now.dmDisplayFrequency, m.dmDisplayFrequency))?;
    m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
    unsafe {
        let n = PCWSTR(w.as_ptr());
        if ChangeDisplaySettingsExW(n, Some(&m), None, CDS_TEST, None) != DISP_CHANGE_SUCCESSFUL { return None }
        (ChangeDisplaySettingsExW(n, Some(&m), None, CDS_UPDATEREGISTRY, None) == DISP_CHANGE_SUCCESSFUL).then_some(())
    }
}
pub fn set_hdr(id: &str, on: bool) -> Option<()> {
    let p = find(id)?;
    let mut s = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE::default();
    s.header = head::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>(10, p.targetInfo.adapterId, p.targetInfo.id);
    s.Anonymous.value = on as u32;
    (unsafe { DisplayConfigSetDeviceInfo(&s.header) } == 0).then_some(())
}
const VIDEO: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const ADAPT: GUID = GUID::from_u128(0xfbd9aa66_9553_4097_ba44_ed6e9d65eab8);
fn plan<T>(f: impl FnOnce(*const GUID) -> T) -> Option<T> {
    unsafe {
        let mut g = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut g) != ERROR_SUCCESS || g.is_null() { return None }
        let t = f(g);
        let _ = LocalFree(Some(HLOCAL(g as *mut _)));
        Some(t)
    }
}
/// Whether the brightness follows the light in the room. None without a sensor for it.
fn adapts() -> Option<bool> {
    windows::Devices::Sensors::LightSensor::GetDefault().ok()?;
    plan(|g| unsafe {
        let mut v = 0;
        (PowerReadACValueIndex(None, Some(g), Some(&VIDEO), Some(&ADAPT), &mut v) == ERROR_SUCCESS).then_some(v != 0)
    })?
}
pub fn set_adapts(on: bool) {
    plan(|g| unsafe {
        let _ = PowerWriteACValueIndex(None, g, Some(&VIDEO), Some(&ADAPT), on as u32);
        let _ = PowerWriteDCValueIndex(None, g, Some(&VIDEO), Some(&ADAPT), on as u32);
        let _ = PowerSetActiveScheme(None, Some(g));
    });
}
/// Shows the same on a display that was just connected, or something else.
pub fn show(how: &str) {
    if ["clone", "extend", "external"].contains(&how) {
        let _ = std::process::Command::new("DisplaySwitch.exe").arg(format!("/{how}")).spawn();
    }
}
type Ramp = [[u16; 256]; 3];
static WAS: std::sync::Mutex<Vec<(String, Box<Ramp>)>> = std::sync::Mutex::new(vec![]);
/// Makes white warmer, `k` from 0 to 1. At 0 every display gets back what it had.
pub fn warm(k: f32) {
    let mut was = WAS.lock().unwrap_or_else(|e| e.into_inner());
    if k <= 0. && was.is_empty() { return }
    for p in paths() {
        let Some(id) = source(&p) else { continue };
        let w = wide(&id);
        unsafe {
            let dc = CreateDCW(w!("DISPLAY"), PCWSTR(w.as_ptr()), None, None);
            if dc.is_invalid() { continue }
            if !was.iter().any(|x| x.0 == id) {
                let mut r: Box<Ramp> = Box::new([[0; 256]; 3]);
                if GetDeviceGammaRamp(dc, r.as_mut_ptr() as *mut _).as_bool() { was.push((id.clone(), r)) }
            }
            if let Some((_, r)) = was.iter().find(|x| x.0 == id) {
                let mut n = r.clone();
                for (c, m) in n.iter_mut().zip([1., 1. - 0.075 * k, 1. - 0.19 * k]) { for v in c.iter_mut() { *v = (*v as f32 * m) as u16 } }
                let _ = SetDeviceGammaRamp(dc, n.as_ptr() as *const _);
            }
            let _ = DeleteDC(dc);
        }
    }
    if k <= 0. { was.clear() }
}
#[cfg(test)]
mod tests {
    /// On real Windows: nothing is changed, only read.
    #[test]
    fn displays_say_what_they_can_do() {
        let v = super::read();
        eprintln!("{v:?}");
        for s in v { assert!(s.w > 0 && (s.rates.is_empty() || s.rates[0] >= s.rate) && (s.scales.is_empty() || s.scales.contains(&s.scale) && s.scales.contains(&s.best)), "{s:?}") }
    }
}
