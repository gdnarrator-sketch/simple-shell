//! The volume of every app by itself.
use super::shellio::com;
use super::{Tx, Upd};
use crate::sys::Voice;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::Foundation::S_OK;

static WANT: AtomicBool = AtomicBool::new(false);
static WHO: OnceLock<std::thread::Thread> = OnceLock::new();
/// The key of Windows' own sounds.
pub const SYSTEM: &str = "system";

/// Goes through everything that plays, or could: its key, its program, and its volume.
fn each(mut f: impl FnMut(String, String, &ISimpleAudioVolume)) -> Result<()> {
    com();
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let m: IAudioSessionManager2 = e.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let me = std::process::id();
        for i in 0..l.GetCount()? {
            let Ok(s) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if s.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                continue;
            }
            let Ok(v) = s.cast::<ISimpleAudioVolume>() else { continue };
            if s.IsSystemSoundsSession() == S_OK {
                f(SYSTEM.into(), String::new(), &v);
                continue;
            }
            let Some(exe) = s.GetProcessId().ok().filter(|p| *p != 0 && *p != me).and_then(super::apps::exe_of) else { continue };
            f(exe.to_lowercase(), exe, &v)
        }
        Ok(())
    }
}
pub fn list() -> Vec<Voice> {
    let mut l: Vec<Voice> = vec![];
    let _ = each(|key, exe, v| unsafe {
        let (Ok(vol), Ok(mute)) = (v.GetMasterVolume(), v.GetMute()) else { return };
        // browsers have several: they go as one
        match l.iter_mut().find(|x| x.key == key) {
            Some(x) => {
                x.volume = x.volume.max(vol);
                x.muted &= mute.as_bool()
            }
            None => l.push(Voice { key, name: String::new(), exe, volume: vol, muted: mute.as_bool() }),
        }
    });
    l.sort_by_key(|v| (v.key == SYSTEM, v.key.rsplit('\\').next().unwrap_or("").to_string()));
    l
}
pub fn set(key: &str, vol: Option<f32>, mute: Option<bool>) {
    let _ = each(|k, _, v| {
        if k == key {
            unsafe {
                if let Some(x) = vol {
                    let _ = v.SetMasterVolume(x.clamp(0., 1.), std::ptr::null());
                }
                if let Some(m) = mute {
                    let _ = v.SetMute(m, std::ptr::null());
                }
            }
        }
    });
}
/// Looks only while somebody can see it.
pub fn want(on: bool) {
    if WANT.swap(on, Relaxed) != on && on {
        if let Some(t) = WHO.get() {
            t.unpark()
        }
    }
}
pub fn spawn(tx: Tx) {
    std::thread::spawn(move || {
        let _ = WHO.set(std::thread::current());
        loop {
            if WANT.load(Relaxed) {
                tx.send(Upd::Voices(list()));
                std::thread::sleep(Duration::from_millis(800))
            } else {
                std::thread::park()
            }
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks_windows_who_plays() {
        // a computer without speakers has nobody, and that is fine
        println!("{:?}", list());
        set("no such app", Some(0.5), Some(true));
    }
}
