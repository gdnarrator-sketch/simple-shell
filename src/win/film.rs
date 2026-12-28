//! Plays videos for the desktop, with Windows' own player and on the graphics card. Media Foundation is asked for
//! only when it is needed: some editions of Windows come without it.
use super::shellio::hs;
use crate::gfx::Pixmap;
use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;

pub(super) fn part<T: Copy>(dll: PCWSTR, name: PCSTR) -> Result<T> {
    unsafe {
        let m = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let p = GetProcAddress(m, name).ok_or_else(Error::from_thread)?;
        Ok(std::mem::transmute_copy(&p))
    }
}
pub(super) type Make1 = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
pub(super) type Make2 = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
type Token = unsafe extern "system" fn(*mut u32, *mut *mut c_void) -> HRESULT;
type Open = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut *mut c_void) -> HRESULT;
type Start = unsafe extern "system" fn(u32, u32) -> HRESULT;

pub(super) fn start() -> Result<()> {
    static DONE: std::sync::OnceLock<HRESULT> = std::sync::OnceLock::new();
    DONE.get_or_init(|| match part::<Start>(w!("mfplat.dll"), s!("MFStartup")) {
        Ok(f) => unsafe { f(MF_VERSION, MFSTARTUP_FULL) },
        Err(e) => e.code(),
    }).ok()
}
pub(super) fn attributes() -> Result<IMFAttributes> {
    let mut p = std::ptr::null_mut();
    unsafe {
        part::<Make2>(w!("mfplat.dll"), s!("MFCreateAttributes"))?(&mut p, 4).ok()?;
        Ok(IMFAttributes::from_raw(p))
    }
}
/// The first picture of a video.
pub fn frame(path: &Path) -> std::result::Result<Pixmap, String> {
    super::shellio::com();
    first(path).map_err(|e| if e.code() == HRESULT::from_win32(ERROR_MOD_NOT_FOUND.0) { "This edition of Windows has no video player. Microsoft's free Media Feature Pack adds it.".into() } else { "Windows can't play this video. An MP4 with H.264 works everywhere.".into() })
}
fn first(path: &Path) -> Result<Pixmap> {
    start()?;
    unsafe {
        let at = attributes()?;
        at.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let mut p = std::ptr::null_mut();
        part::<Open>(w!("mfreadwrite.dll"), s!("MFCreateSourceReaderFromURL"))?(PCWSTR(hs(&path.to_string_lossy()).as_ptr()), at.as_raw(), &mut p).ok()?;
        let rd = IMFSourceReader::from_raw(p);
        let n = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let mut p = std::ptr::null_mut();
        part::<Make1>(w!("mfplat.dll"), s!("MFCreateMediaType"))?(&mut p).ok()?;
        let t = IMFMediaType::from_raw(p);
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        rd.SetCurrentMediaType(n, None, &t)?;
        let t = rd.GetCurrentMediaType(n)?;
        let size = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((size >> 32) as u32, size as u32);
        for _ in 0..200 {
            let (mut f, mut s) = (0u32, None);
            rd.ReadSample(n, 0, None, Some(&mut f), None, Some(&mut s))?;
            let Some(s) = s else {
                if f & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break;
                }
                continue;
            };
            // what the decoder hands over can have more rows than the picture: they come in sixteens
            let b = s.GetBufferByIndex(0)?;
            let (mut d, mut pitch, mut len) = (std::ptr::null_mut::<u8>(), 0i32, 0u32);
            let flat = b.cast::<IMF2DBuffer>().ok().filter(|b| b.Lock2D(&mut d, &mut pitch).is_ok());
            if flat.is_none() {
                b.Lock(&mut d, None, Some(&mut len))?;
                pitch = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w as i32 * 4, |s| s as i32);
                if pitch < 0 {
                    d = d.offset(-(pitch as isize) * (h as isize - 1))
                }
            }
            let fits = pitch.unsigned_abs() >= w * 4 && (flat.is_some() || pitch.unsigned_abs() as u64 * h as u64 <= len as u64);
            let mut out = Pixmap::new(w, h).filter(|_| fits);
            if let Some(o) = &mut out {
                for (y, l) in o.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
                    let from = std::slice::from_raw_parts(d.offset(pitch as isize * y as isize), w as usize * 4);
                    for (o, i) in l.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                        o.copy_from_slice(&[i[2], i[1], i[0], 255])
                    }
                }
            }
            let _ = match &flat {
                Some(b) => b.Unlock2D(),
                None => b.Unlock(),
            };
            return out.ok_or_else(Error::empty);
        }
        Err(Error::empty())
    }
}
#[implement(IMFMediaEngineNotify)]
struct Ear(Arc<AtomicBool>);
impl IMFMediaEngineNotify_Impl for Ear_Impl {
    fn EventNotify(&self, e: u32, _: usize, _: u32) -> Result<()> {
        if e == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.0.store(true, Relaxed)
        }
        Ok(())
    }
}
/// A video that plays over and over, without sound.
pub struct Film {
    e: IMFMediaEngine,
    bad: Arc<AtomicBool>,
    last: std::cell::Cell<i64>,
    on: std::cell::Cell<bool>,
    _m: IMFDXGIDeviceManager,
}
impl Drop for Film {
    fn drop(&mut self) {
        unsafe {
            let _ = self.e.Shutdown();
        }
    }
}
impl Film {
    pub fn new(dev: &ID3D11Device, path: &Path) -> Result<Film> {
        super::shellio::com();
        start()?;
        unsafe {
            let (mut tok, mut p) = (0u32, std::ptr::null_mut());
            part::<Token>(w!("mfplat.dll"), s!("MFCreateDXGIDeviceManager"))?(&mut tok, &mut p).ok()?;
            let m = IMFDXGIDeviceManager::from_raw(p);
            // the player draws from threads of its own
            let _ = dev.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            m.ResetDevice(dev, tok)?;
            let bad = Arc::new(AtomicBool::new(false));
            let ear: IMFMediaEngineNotify = Ear(bad.clone()).into();
            let at = attributes()?;
            at.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ear)?;
            at.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &m)?;
            at.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let e = f.CreateInstance(MF_MEDIA_ENGINE_FORCEMUTE.0 as u32, &at)?;
            e.SetMuted(true)?;
            e.SetLoop(true)?;
            e.SetAutoPlay(true)?;
            e.SetSource(&BSTR::from(path.to_string_lossy().as_ref()))?;
            e.Play()?;
            Ok(Film { e, bad, last: std::cell::Cell::new(-1), on: std::cell::Cell::new(true), _m: m })
        }
    }
    pub fn go(&self, on: bool) {
        if self.on.replace(on) != on {
            unsafe {
                let _ = if on { self.e.Play() } else { self.e.Pause() };
            }
        }
    }
    /// Draws the newest picture so that it fills `to`. False when there is no newer one.
    pub fn draw(&self, to: &ID3D11Texture2D, w: u32, h: u32) -> Result<bool> {
        if self.bad.load(Relaxed) {
            return Err(Error::new(E_FAIL, "the video can't be played"));
        }
        unsafe {
            let Ok(t) = self.e.OnVideoStreamTick() else { return Ok(false) };
            if t == self.last.get() || t <= 0 && self.last.get() < 0 && self.e.GetReadyState() < 2 {
                return Ok(false);
            }
            let (mut vw, mut vh) = (0u32, 0u32);
            self.e.GetNativeVideoSize(Some(&mut vw), Some(&mut vh))?;
            if vw == 0 || vh == 0 {
                return Ok(false);
            }
            // cut off what doesn't fit, evenly
            let (a, b) = (vw as f32 / vh as f32, w as f32 / h as f32);
            let (x, y) = if a > b { ((1. - b / a) / 2., 0.) } else { (0., (1. - a / b) / 2.) };
            let src = MFVideoNormalizedRect { left: x, top: y, right: 1. - x, bottom: 1. - y };
            let q = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            self.e.TransferVideoFrame(to, Some(&src), &q, None)?;
            self.last.set(t);
            Ok(true)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_and_plays_a_video() {
        let p = std::env::temp_dir().join(format!("ss-test-{}.mp4", std::process::id()));
        std::fs::write(&p, include_bytes!("../../tests/clip.mp4")).unwrap();
        let f = match frame(&p) {
            Err(e) if e.contains("Media Feature Pack") => return eprintln!("no player here"),
            f => f.unwrap(),
        };
        assert_eq!((f.width(), f.height()), (320, 180));
        // red on the left half, then green, then blue
        let l: Vec<_> = [40, 120, 200, 280].map(|x| f.pixel(x, 90).unwrap()).map(|p| (p.red(), p.green(), p.blue())).into();
        assert!(l[0].0 > 180 && l[0].2 < 90 && l[1].0 > 180 && l[2].1 > 180 && l[3].2 > 180 && l[3].0 < 90, "{l:?}");
        let r = super::super::live::play_test(&p);
        let _ = std::fs::remove_file(p);
        eprintln!("played: {r:?}");
        assert!(r.unwrap() >= 5)
    }
}
