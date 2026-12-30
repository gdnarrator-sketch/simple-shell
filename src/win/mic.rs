//! The microphone, written to a sound file as it comes in, and the camera's pictures. Both run on threads of their own
//! and stop with the window that wanted them, so Windows' own sign that they are in use goes out right away.
use crate::gfx::Pixmap;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::ffi::c_void;
use windows::core::{s, w, Error, Interface, Result, HRESULT};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;

#[derive(Default)]
struct Shared { stop: AtomicBool, pause: AtomicBool, level: AtomicU32, frames: AtomicU32, done: AtomicBool, bad: Mutex<Option<String>> }
pub struct Mic(Arc<Shared>);
const RATE: u32 = 48_000;
impl Mic {
    pub fn start(to: PathBuf) -> Mic {
        let s = Arc::new(Shared::default());
        let t = s.clone();
        std::thread::spawn(move || {
            super::shellio::com();
            if let Err(e) = listen(&to, &t) {
                // refused in Windows' settings, or nothing is plugged in
                *t.bad.lock().unwrap() = Some(if e.code().0 as u32 == 0x80070005 { "Windows doesn't let desktop apps use the microphone. Turn it on in its privacy settings.".into() } else if e.code().0 as u32 == 0x80070490 { "No microphone was found.".into() } else { e.message() })
            }
            t.done.store(true, Relaxed)
        });
        Mic(s)
    }
}
impl Drop for Mic { fn drop(&mut self) { self.0.stop.store(true, Relaxed) } }
impl crate::views::suite::recorder::Mic for Mic {
    fn level(&self) -> f32 { f32::from_bits(self.0.level.load(Relaxed)) }
    fn seconds(&self) -> f32 { self.0.frames.load(Relaxed) as f32 / RATE as f32 }
    fn pause(&mut self, on: bool) { self.0.pause.store(on, Relaxed) }
    fn bad(&self) -> Option<String> { self.0.bad.lock().unwrap().clone() }
    fn stop(self: Box<Self>) {
        self.0.stop.store(true, Relaxed);
        // the head of the file is written last
        for _ in 0..100 { if self.0.done.load(Relaxed) { return } std::thread::sleep(std::time::Duration::from_millis(10)) }
    }
}
fn listen(to: &std::path::Path, s: &Shared) -> Result<()> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = e.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
        // one voice, sixteen bits; Windows changes whatever the microphone has into that
        let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &f, None)?;
        let cap: IAudioCaptureClient = c.GetService()?;
        let mut o = std::io::BufWriter::new(std::fs::File::create(to)?);
        o.write_all(&crate::views::suite::recorder::head(0, RATE))?;
        c.Start()?;
        let mut n = 0u32;
        while !s.stop.load(Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut k, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                cap.GetBuffer(&mut p, &mut k, &mut fl, None, None)?;
                if !s.pause.load(Relaxed) && k > 0 {
                    let quiet = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                    let b: Vec<u8> = if quiet || p.is_null() { vec![0; k as usize * 2] } else { std::slice::from_raw_parts(p, k as usize * 2).to_vec() };
                    let top = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap_or(0) as f32 / 32768.;
                    s.level.store(top.to_bits(), Relaxed);
                    o.write_all(&b)?;
                    n += k;
                    s.frames.store(n, Relaxed)
                }
                cap.ReleaseBuffer(k)?
            }
        }
        c.Stop()?;
        o.flush()?;
        let mut f = o.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&crate::views::suite::recorder::head(n * 2, RATE))?;
        Ok(())
    }
}

// ---------------------------------------------------------------- camera

#[derive(Default)]
struct View { stop: AtomicBool, new: Mutex<Option<Pixmap>>, bad: Mutex<Option<String>>, names: Mutex<Vec<String>> }
pub struct Cam(Arc<View>);
impl Cam {
    pub fn start(which: usize) -> Cam {
        let v = Arc::new(View::default());
        let t = v.clone();
        std::thread::spawn(move || {
            super::shellio::com();
            if let Err(e) = unsafe { look(which, &t) } {
                *t.bad.lock().unwrap() = Some(match e.code().0 as u32 { 0x80070005 => "Windows doesn't let desktop apps use the camera. Turn it on in its privacy settings.".into(), 0x80070490 => "No camera was found.".into(), 0xC00D3704 | 0xC00D3EA3 => "Another app is using the camera.".into(), _ => e.message() });
                if let Some(w) = crate::views::terminal::WAKE.get() { w() }
            }
        });
        Cam(v)
    }
}
impl Drop for Cam { fn drop(&mut self) { self.0.stop.store(true, Relaxed) } }
impl crate::views::suite::camera::Cam for Cam {
    fn picture(&mut self) -> Option<Pixmap> { self.0.new.lock().unwrap().take() }
    fn names(&self) -> Vec<String> { self.0.names.lock().unwrap().clone() }
    fn bad(&self) -> Option<String> { self.0.bad.lock().unwrap().clone() }
}
unsafe fn look(which: usize, v: &View) -> Result<()> {
    unsafe {
        use super::film::{attributes, part, Make1};
        // asked for only now, as some editions of Windows come without it
        super::film::start()?;
        let a = attributes()?;
        a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut l, mut n) = (std::ptr::null_mut(), 0u32);
        type List = unsafe extern "system" fn(*mut c_void, *mut *mut Option<IMFActivate>, *mut u32) -> HRESULT;
        part::<List>(w!("mf.dll"), s!("MFEnumDeviceSources"))?(a.as_raw(), &mut l, &mut n).ok()?;
        if l.is_null() { return Err(Error::from_hresult(HRESULT(0x80070490u32 as i32))) }
        let all: Vec<IMFActivate> = std::slice::from_raw_parts_mut(l, n as usize).iter_mut().filter_map(|x| x.take()).collect();
        CoTaskMemFree(Some(l as *const _));
        *v.names.lock().unwrap() = all.iter().map(|d| { let (mut p, mut n) = (windows::core::PWSTR::null(), 0u32); if d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut p, &mut n).is_ok() { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s } else { "Camera".into() } }).collect();
        let d = all.get(which).or(all.first()).ok_or_else(|| Error::from_hresult(HRESULT(0x80070490u32 as i32)))?;
        let src: IMFMediaSource = d.ActivateObject()?;
        let a = attributes()?;
        a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        type From = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
        let mut p = std::ptr::null_mut();
        part::<From>(w!("mfreadwrite.dll"), s!("MFCreateSourceReaderFromMediaSource"))?(src.as_raw(), a.as_raw(), &mut p).ok()?;
        let rd = IMFSourceReader::from_raw(p);
        let first = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        // the largest picture up to full HD that still moves
        let mut best: Option<(u64, IMFMediaType)> = None;
        for i in 0..200 {
            let Ok(t) = rd.GetNativeMediaType(first, i) else { break };
            let (s, r) = (t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0), t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
            let (w, h, fps) = (s >> 32, s & 0xffff_ffff, (r >> 32) as f32 / ((r & 0xffff_ffff) as f32).max(1.));
            if w <= 1920 && h <= 1200 && fps >= 14. && best.as_ref().is_none_or(|b| w * h > b.0) { best = Some((w * h, t)) }
        }
        if let Some((_, t)) = best { let _ = rd.SetCurrentMediaType(first, None, &t); }
        let mut p = std::ptr::null_mut();
        part::<Make1>(w!("mfplat.dll"), s!("MFCreateMediaType"))?(&mut p).ok()?;
        let t = IMFMediaType::from_raw(p);
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        rd.SetCurrentMediaType(first, None, &t)?;
        let t = rd.GetCurrentMediaType(first)?;
        let s = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((s >> 32) as usize, (s & 0xffff_ffff) as usize);
        // some drivers give the lowest line first
        let up = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).is_ok_and(|s| (s as i32) < 0);
        while !v.stop.load(Relaxed) {
            let (mut fl, mut smp) = (0u32, None);
            rd.ReadSample(first, 0, None, Some(&mut fl), None, Some(&mut smp))?;
            let Some(smp) = smp else { continue };
            // nobody has looked at the last one yet
            if v.new.lock().unwrap().is_some() { continue }
            let b = smp.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            b.Lock(&mut p, None, Some(&mut n))?;
            if n as usize >= w * h * 4 {
                let d = std::slice::from_raw_parts(p, w * h * 4);
                if let Some(mut o) = Pixmap::new(w as u32, h as u32) {
                    for y in 0..h {
                        let s = &d[(if up { h - 1 - y } else { y }) * w * 4..][..w * 4];
                        for (a, b) in o.data_mut()[y * w * 4..][..w * 4].chunks_exact_mut(4).zip(s.chunks_exact(4)) { a.copy_from_slice(&[b[2], b[1], b[0], 255]) }
                    }
                    *v.new.lock().unwrap() = Some(o);
                    if let Some(w) = crate::views::terminal::WAKE.get() { w() }
                }
            }
            b.Unlock()?
        }
        let _ = src.Shutdown();
        Ok(())
    }
}
