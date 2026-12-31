//! Bluetooth things on Windows: which belong to this PC, which are here, how full they are, and connecting them.
use super::shellio::{com, hs};
use super::{Tx, Upd};
use crate::ears::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Devices::Enumeration::*;
use windows::Foundation::{IPropertyValue, IReference, TypedEventHandler};
use windows::Storage::Streams::DataReader;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPROPTYPE, DEVPROP_TYPE_BYTE};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::*;
use windows::Win32::System::Com::*;

static WAKE: OnceLock<std::thread::Thread> = OnceLock::new();
static NOW: AtomicBool = AtomicBool::new(false);
/// Look again at once.
pub fn look() {
    NOW.store(true, Relaxed);
    wake()
}
fn wake() {
    if let Some(t) = WAKE.get() { t.unpark() }
}
/// Every part of every Bluetooth device, as Windows names them.
fn parts() -> Vec<String> {
    let mut out = vec![];
    for e in [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDevice"), w!("BTHHFENUM")] {
        unsafe {
            let mut n = 0;
            if CM_Get_Device_ID_List_SizeW(&mut n, e, CM_GETIDLIST_FILTER_ENUMERATOR) != CR_SUCCESS || n < 2 { continue }
            let mut b = vec![0u16; n as usize + 64];
            if CM_Get_Device_ID_ListW(e, &mut b, CM_GETIDLIST_FILTER_ENUMERATOR) != CR_SUCCESS { continue }
            out.extend(b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy))
        }
    }
    out
}
/// What Windows itself knows about how full it is.
fn level(part: &str) -> Option<u8> {
    const KEY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
    unsafe {
        let mut d = 0;
        if CM_Locate_DevNodeW(&mut d, &hs(part), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS { return None }
        let (mut v, mut n, mut t) = (0u8, 1u32, DEVPROPTYPE::default());
        (CM_Get_DevNode_PropertyW(d, &KEY, &mut t, Some(&mut v), &mut n, 0) == CR_SUCCESS && t == DEVPROP_TYPE_BYTE && v <= 100).then_some(v)
    }
}
/// Everything that belongs to this PC, and with it the maker's number for its model.
fn list() -> Result<Vec<(Gear, Option<(u16, u16)>)>> {
    let q = h!("(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True");
    let want: windows_collections::IIterable<HSTRING> = vec![h!("System.Devices.Aep.IsConnected").clone(), h!("System.Devices.Aep.DeviceAddress").clone(), h!("System.Devices.Aep.Category").clone()].into();
    let l = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(q, &want, DeviceInformationKind::AssociationEndpoint)?.join()?;
    let parts = parts();
    let mut out: Vec<(Gear, Option<(u16, u16)>)> = vec![];
    for i in 0..l.Size()? {
        let d = l.GetAt(i)?;
        let p = d.Properties()?;
        let name = d.Name()?.to_string();
        let id: String = p.Lookup(h!("System.Devices.Aep.DeviceAddress")).and_then(|v| v.cast::<IReference<HSTRING>>()).and_then(|v| v.Value()).map(|s| s.to_string()).unwrap_or_default().chars().filter(char::is_ascii_hexdigit).collect::<String>().to_uppercase();
        if name.is_empty() || id.len() != 12 { continue }
        let on = p.Lookup(h!("System.Devices.Aep.IsConnected")).and_then(|v| v.cast::<IReference<bool>>()).and_then(|v| v.Value()).unwrap_or(false);
        let mut cats = Array::<HSTRING>::new();
        let _ = p.Lookup(h!("System.Devices.Aep.Category")).and_then(|v| v.cast::<IPropertyValue>()).and_then(|v| v.GetStringArray(&mut cats));
        let cats: Vec<String> = cats.iter().map(|c| c.to_string()).collect();
        let mine: Vec<&String> = parts.iter().filter(|s| number(s).as_deref() == Some(&id)).collect();
        let g = Gear { kind: kind(&cats, &name), level: if on { mine.iter().find_map(|s| level(s)) } else { None }, id, name, on, pair: None };
        let m = mine.iter().find_map(|s| model(s));
        // some are known twice, by the old and the new kind of Bluetooth
        match out.iter_mut().find(|o| o.0.id == g.id || o.0.name == g.name) {
            Some((o, om)) => {
                if g.on && !o.on { o.id = g.id }
                o.on |= g.on;
                o.level = o.level.or(g.level);
                if o.kind == Kind::Other { o.kind = g.kind }
                *om = om.or(m)
            }
            None => out.push((g, m)),
        }
    }
    out.sort_by_key(|(g, _)| (!g.on, g.name.to_lowercase()));
    Ok(out)
}
type Heard = Arc<Mutex<Option<(Instant, Pair)>>>;
/// Listens for what our pair calls out, and for nothing else. Nothing is sent, and nothing about others is kept.
struct Listen {
    w: BluetoothLEAdvertisementWatcher,
    t: i64,
    model: u16,
}
impl Listen {
    fn new(model: u16, lv: Arc<Mutex<Option<u8>>>, heard: Heard) -> Result<Listen> {
        let w = BluetoothLEAdvertisementWatcher::new()?;
        w.SetScanningMode(BluetoothLEScanningMode::Passive)?;
        let t = w.Received(&TypedEventHandler::<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementReceivedEventArgs>::new(move |_, a| {
            let Some(a) = a.as_ref() else { return Ok(()) };
            let l = a.Advertisement()?.GetManufacturerDataByCompanyId(APPLE)?;
            for i in 0..l.Size()? {
                let b = l.GetAt(i)?.Data()?;
                let mut v = vec![0u8; b.Length()? as usize];
                DataReader::FromBuffer(&b)?.ReadBytes(&mut v)?;
                if let Some((m, p)) = call(&v) {
                    if ours(m, a.RawSignalStrengthInDBm()?, &p, model, *lv.lock().unwrap()) {
                        let old = heard.lock().unwrap().replace((Instant::now(), p));
                        if old.is_none_or(|o| o.1 != p) { wake() }
                    }
                }
            }
            Ok(())
        }))?;
        w.Start()?;
        Ok(Listen { w, t, model })
    }
}
impl Drop for Listen {
    fn drop(&mut self) {
        let _ = self.w.RemoveReceived(self.t);
        let _ = self.w.Stop();
    }
}
pub fn spawn(tx: Tx) {
    std::thread::spawn(move || {
        com();
        let _ = WAKE.set(std::thread::current());
        let heard: Heard = Default::default();
        let lv: Arc<Mutex<Option<u8>>> = Default::default();
        let mut ear: Option<Listen> = None;
        let mut all: Vec<(Gear, Option<(u16, u16)>)> = vec![];
        let mut last: Option<Instant> = None;
        let mut sent = vec![];
        loop {
            if NOW.swap(false, Relaxed) || last.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                all = list().unwrap_or_default();
                last = Some(Instant::now());
                let m = all.iter().find(|(g, m)| g.on && g.kind.worn() && m.is_some_and(|m| m.0 == APPLE)).map(|(g, m)| (g.level, m.unwrap().1));
                *lv.lock().unwrap() = m.and_then(|m| m.0);
                match m {
                    Some((_, m)) if ear.as_ref().is_none_or(|e| e.model != m) => ear = Listen::new(m, lv.clone(), heard.clone()).ok(),
                    None if ear.is_some() => {
                        ear = None;
                        *heard.lock().unwrap() = None
                    }
                    _ => {}
                }
            }
            let mut l = all.clone();
            if let (Some(e), Some((t, p))) = (&ear, *heard.lock().unwrap()) {
                if t.elapsed() < Duration::from_secs(60) {
                    if let Some((g, _)) = l.iter_mut().find(|(g, m)| g.on && *m == Some((APPLE, e.model))) { g.pair = Some(p) }
                }
            }
            let l: Vec<Gear> = l.into_iter().map(|g| g.0).collect();
            if l != sent {
                sent = l.clone();
                tx.send(Upd::Gear(l))
            }
            // hardly anything to do while nothing is connected
            std::thread::park_timeout(Duration::from_secs(if all.iter().any(|g| g.0.on) { 8 } else { 12 }));
            std::thread::sleep(Duration::from_millis(120))
        }
    });
}
/// The number on the air of what a sound device belongs to, and the part that takes orders.
unsafe fn control(e: &IMMDeviceEnumerator, d: &IMMDevice) -> Result<(String, IKsControl)> {
    let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
    let id = t.GetConnector(0)?.GetDeviceIdConnectedTo()?;
    let s = id.to_string().unwrap_or_default();
    CoTaskMemFree(Some(id.as_ptr() as _));
    let n = number(&s).ok_or(Error::empty())?;
    Ok((n, e.GetDevice(&hs(&s))?.Activate(CLSCTX_ALL, None)?))
}
/// Connects headphones or a speaker, or lets them go. False if Windows has no way to do that for this one.
pub fn connect(id: &str, on: bool) -> bool {
    com();
    let go = || -> Result<u32> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let c = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0))?;
            let mut n = 0;
            for i in 0..c.GetCount()? {
                let Ok((who, k)) = control(&e, &c.Item(i)?) else { continue };
                if who != id { continue }
                let mut p = KSIDENTIFIER::default();
                p.Anonymous.Anonymous.Set = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
                p.Anonymous.Anonymous.Id = if on { 0 } else { 1 };
                p.Anonymous.Anonymous.Flags = 1; // get
                let mut r = 0;
                if k.KsProperty(&p, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut r).is_ok() { n += 1 }
            }
            Ok(n)
        }
    };
    let ok = go().is_ok_and(|n| n > 0);
    std::thread::spawn(|| for s in [1, 2, 4] {
        std::thread::sleep(Duration::from_secs(s));
        look()
    });
    ok
}
#[cfg(test)]
mod tests {
    /// Without Bluetooth nothing is found, and nothing goes wrong
    #[test]
    fn looks_without_harm() {
        super::com();
        let l = super::list();
        println!("bluetooth: {} parts, {:?} devices", super::parts().len(), l.as_ref().map(|l| l.len()).map_err(|e| e.message()));
        assert!(!super::connect("000000000001", false));
    }
}
