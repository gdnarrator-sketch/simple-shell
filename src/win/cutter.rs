//! Simple Cut on Windows: reads films and sound files with Windows' own decoders, writes MP4 with its encoders, and
//! plays sound as it is mixed. Every part of Media Foundation is asked for only when it is needed.
use super::film::{attributes, part, start, Make1};
use super::shellio::hs;
use crate::cut::{out::Sink, play::Speaker, Media, Source, RATE};
use crate::gfx::Pixmap;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;

const FILM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const SOUND: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
const FILE: u32 = MF_SOURCE_READER_MEDIASOURCE.0 as u32;
const END: u32 = MF_SOURCE_READERF_ENDOFSTREAM.0 as u32;
const CHANGED: u32 = MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32;
type Open = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut *mut c_void) -> HRESULT;
type Open2 = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
type Hold = unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT;

fn kind() -> Result<IMFMediaType> { let mut p = std::ptr::null_mut(); unsafe { part::<Make1>(w!("mfplat.dll"), s!("MFCreateMediaType"))?(&mut p).ok()?; Ok(IMFMediaType::from_raw(p)) } }
fn reader(path: &str, stream: u32) -> Result<IMFSourceReader> {
    super::shellio::com();
    start()?;
    unsafe {
        let at = attributes()?;
        // it may change size and color on the way
        at.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        let mut p = std::ptr::null_mut();
        part::<Open>(w!("mfreadwrite.dll"), s!("MFCreateSourceReaderFromURL"))?(PCWSTR(hs(path).as_ptr()), at.as_raw(), &mut p).ok()?;
        let r = IMFSourceReader::from_raw(p);
        r.SetStreamSelection(ALL, false)?;
        if stream != ALL { r.SetStreamSelection(stream, true)? }
        Ok(r)
    }
}
fn seek(r: &IMFSourceReader, t: f64) -> Result<()> { let v = PROPVARIANT::from((t.max(0.) * 1e7) as i64); unsafe { r.SetCurrentPosition(&GUID::zeroed(), &v) } }

/// The pictures of one film, wherever they are wanted.
struct Film { r: IMFSourceReader, turn: u32, h: u32, size: (u32, u32), flip: bool, stride: i32, cur: Option<(f64, f64, Arc<Pixmap>)>, ahead: Option<(f64, f64, IMFSample)>, at: f64, step: f64 }
impl Film {
    fn new(m: &Media, h: u32) -> Result<Film> {
        let r = reader(&m.path, FILM)?;
        let turn = unsafe { r.GetNativeMediaType(FILM, 0).and_then(|t| t.GetUINT32(&MF_MT_VIDEO_ROTATION)).unwrap_or(0) };
        let mut f = Film { r, turn, h: 0, size: (0, 0), flip: false, stride: 0, cur: None, ahead: None, at: -1., step: 1. / m.fps.max(1.) as f64 };
        f.sized(m, h)?;
        Ok(f)
    }
    /// Asks for pictures of this height. Films that lie on their side are turned after they were read.
    fn sized(&mut self, m: &Media, h: u32) -> Result<()> {
        let side = matches!(self.turn, 90 | 270);
        let full = if side { (m.size.1, m.size.0) } else { m.size };
        let k = (h as f32 / m.size.1.max(1) as f32).min(1.);
        let (w2, h2) = ((((full.0 as f32 * k) as u32) + 1) & !1, (((full.1 as f32 * k) as u32) + 1) & !1);
        unsafe {
            let ask = |size: Option<(u32, u32)>| -> Result<()> { let t = kind()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?; if let Some((w, h)) = size { t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)? } self.r.SetCurrentMediaType(FILM, None, &t) };
            if k >= 1. || ask(Some((w2.max(16), h2.max(16)))).is_err() { ask(None)? }
        }
        self.known()?;
        (self.h, self.cur, self.ahead, self.at) = (h, None, None, -1.);
        Ok(())
    }
    fn known(&mut self) -> Result<()> {
        unsafe {
            let t = self.r.GetCurrentMediaType(FILM)?;
            let s = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
            self.size = ((s >> 32) as u32, s as u32);
            // whoever changed the size may have turned the picture as well
            if t.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0) == 0 && matches!(self.turn, 90 | 270) && self.size.0 < self.size.1 { self.turn = 0 }
            self.stride = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(self.size.0 as i32 * 4, |s| s as i32);
        }
        Ok(())
    }
    fn read(&mut self) -> Result<Option<(f64, f64, IMFSample)>> {
        for _ in 0..400 {
            let (mut f, mut t, mut s) = (0u32, 0i64, None);
            unsafe { self.r.ReadSample(FILM, 0, None, Some(&mut f), Some(&mut t), Some(&mut s))? }
            if f & CHANGED != 0 { self.known()? }
            if let Some(s) = s { let d = unsafe { s.GetSampleDuration() }.ok().filter(|d| *d > 0).map_or(self.step, |d| d as f64 / 1e7); return Ok(Some((t as f64 / 1e7, d, s))) }
            if f & END != 0 { return Ok(None) }
        }
        Ok(None)
    }
    fn at(&mut self, t: f64) -> Result<Option<Arc<Pixmap>>> {
        if let Some((a, d, p)) = &self.cur { if t >= *a - 1e-4 && t < a + d - 1e-4 { return Ok(Some(p.clone())) } }
        // going on reading is faster than looking for a place, unless it is far
        if self.at < 0. || t < self.at - 1e-4 || t > self.at + 1.5 { seek(&self.r, t)?; self.ahead = None }
        let mut keep: Option<(f64, f64, IMFSample)> = self.ahead.take();
        loop {
            match self.read()? {
                Some(n) => {
                    // the one before is right when this one begins too late
                    if n.0 > t + 1e-4 { if keep.is_none() { keep = Some(n) } else { self.ahead = Some(n) } break }
                    let done = t < n.0 + n.1 - 1e-4;
                    keep = Some(n);
                    if done { break }
                }
                None => break,
            }
        }
        let Some((a, d, s)) = keep else { return Ok(self.cur.as_ref().map(|c| c.2.clone())) };
        let p = Arc::new(self.pixels(&s)?);
        self.at = a;
        self.cur = Some((a.min(t), d.max(self.step), p.clone()));
        Ok(Some(p))
    }
    fn pixels(&self, s: &IMFSample) -> Result<Pixmap> {
        let (w, h) = self.size;
        unsafe {
            let b = s.ConvertToContiguousBuffer()?;
            let (mut d, mut pitch, mut len) = (std::ptr::null_mut::<u8>(), 0i32, 0u32);
            let flat = b.cast::<IMF2DBuffer>().ok().filter(|b| b.Lock2D(&mut d, &mut pitch).is_ok());
            if flat.is_none() { b.Lock(&mut d, None, Some(&mut len))?; pitch = self.stride; if pitch < 0 { d = d.offset(-(pitch as isize) * (h as isize - 1)) } }
            let fits = pitch.unsigned_abs() >= w * 4 && (flat.is_some() || pitch.unsigned_abs() as u64 * h as u64 <= len as u64);
            let mut out = Pixmap::new(w, h).filter(|_| fits);
            if let Some(o) = &mut out {
                struct At(*const u8);
                unsafe impl Sync for At {}
                let from = At(d);
                let from = &from;
                crate::cut::look::rows(o.data_mut(), w as usize, |y, l| {
                    let i = std::slice::from_raw_parts(from.0.offset(pitch as isize * y as isize), w as usize * 4);
                    for (o, i) in l.chunks_exact_mut(4).zip(i.chunks_exact(4)) { o.copy_from_slice(&[i[2], i[1], i[0], 255]) }
                })
            }
            let _ = match &flat { Some(b) => b.Unlock2D(), None => b.Unlock() };
            let p = out.ok_or_else(Error::empty)?;
            Ok(if self.turn == 0 { p } else { turned(&p, self.turn) })
        }
    }
}
/// Phones film as they are held, and write down how to turn it.
fn turned(p: &Pixmap, turn: u32) -> Pixmap {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let (nw, nh) = if turn == 180 { (w, h) } else { (h, w) };
    let mut o = Pixmap::new(nw as u32, nh as u32).unwrap();
    let s = p.data();
    crate::cut::look::rows(o.data_mut(), nw, |y, r| for (x, c) in r.chunks_exact_mut(4).enumerate() {
        let (sx, sy) = match turn { 90 => (y, h - 1 - x), 270 => (w - 1 - y, x), _ => (w - 1 - x, h - 1 - y) };
        c.copy_from_slice(&s[(sy * w + sx) * 4..][..4])
    });
    o
}
/// The sound of one file, a second at a time.
struct Tape { r: IMFSourceReader, rate: u32, ch: usize, first: i64, buf: Vec<[f32; 2]>, over: bool, had: Vec<(u32, Option<Arc<Vec<[f32; 2]>>>)> }
impl Tape {
    fn new(m: &Media) -> Result<Tape> {
        let r = reader(&m.path, SOUND)?;
        unsafe {
            let t = kind()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            r.SetCurrentMediaType(SOUND, None, &t)?;
            let t = r.GetCurrentMediaType(SOUND)?;
            let (rate, ch) = (t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?);
            if !(4000..=384_000).contains(&rate) || !(1..=16).contains(&ch) { return Err(Error::empty()) }
            Ok(Tape { r, rate, ch: ch as usize, first: -1, buf: vec![], over: false, had: vec![] })
        }
    }
    fn more(&mut self) -> Result<()> {
        let (mut f, mut t, mut s) = (0u32, 0i64, None);
        unsafe {
            self.r.ReadSample(SOUND, 0, None, Some(&mut f), Some(&mut t), Some(&mut s))?;
            if f & END != 0 { self.over = true }
            let Some(s) = s else { return Ok(()) };
            let b = s.ConvertToContiguousBuffer()?;
            let (mut d, mut len) = (std::ptr::null_mut::<u8>(), 0u32);
            b.Lock(&mut d, None, Some(&mut len))?;
            let l = std::slice::from_raw_parts(d as *const f32, len as usize / 4);
            let at = (t as f64 / 1e7 * self.rate as f64).round() as i64;
            if self.first < 0 { self.first = at }
            // small holes in a recording stay silent, so that sound and picture don't drift
            let want = at - self.first;
            if want > self.buf.len() as i64 + 64 && want < self.buf.len() as i64 + self.rate as i64 * 5 { self.buf.resize(want as usize, [0.; 2]) }
            for c in l.chunks_exact(self.ch) {
                self.buf.push(match self.ch { 1 => [c[0]; 2], 2 => [c[0], c[1]],
                    // the middle and the sides of a cinema's sound go into both
                    n => { let mid = c[2] * 0.707; let (a, z) = if n >= 6 { (c[4], c[5]) } else { (0., 0.) }; [(c[0] + mid + a * 0.707) * 0.7, (c[1] + mid + z * 0.707) * 0.7] } })
            }
            b.Unlock()?;
        }
        Ok(())
    }
    fn second(&mut self, n: u32) -> Option<Arc<Vec<[f32; 2]>>> {
        if let Some(h) = self.had.iter().find(|h| h.0 == n) { return h.1.clone() }
        let r = self.make(n).ok().flatten().map(Arc::new);
        if self.had.len() > 40 { self.had.remove(0); }
        self.had.push((n, r.clone()));
        r
    }
    fn make(&mut self, n: u32) -> Result<Option<Vec<[f32; 2]>>> {
        let (a, b) = (n as i64 * self.rate as i64, (n as i64 + 1) * self.rate as i64 + 4);
        let end = self.first + self.buf.len() as i64;
        if self.first < 0 || a < self.first - 1 && self.first > 0 || a > end + self.rate as i64 * 3 {
            // a little earlier, as decoders need a moment
            seek(&self.r, n as f64 - 0.15)?;
            (self.first, self.over) = (-1, false);
            self.buf.clear()
        }
        for _ in 0..4000 { if self.over || (self.first >= 0 && self.first + self.buf.len() as i64 >= b) { break } self.more()? }
        if self.first < 0 { return Ok(None) }
        let at = |i: i64| -> [f32; 2] { if i < self.first { [0.; 2] } else { self.buf.get((i - self.first) as usize).copied().unwrap_or([0.; 2]) } };
        let have = self.first + self.buf.len() as i64 - a;
        if have <= 0 { return Ok(None) }
        let k = self.rate as f64 / RATE as f64;
        let len = ((have as f64 / k) as usize).min(RATE as usize);
        let o = if self.rate == RATE { (0..len as i64).map(|i| at(a + i)).collect() } else {
            (0..len).map(|i| {
                let x = i as f64 * k;
                let (j, f) = (x as i64, x.fract() as f32);
                let p = [at(a + j - 1), at(a + j), at(a + j + 1), at(a + j + 2)];
                std::array::from_fn(|c| { let (p0, p1, p2, p3) = (p[0][c], p[1][c], p[2][c], p[3][c]); p1 + 0.5 * f * (p2 - p0 + f * (2. * p0 - 5. * p1 + 4. * p2 - p3 + f * (3. * (p1 - p2) + p3 - p0))) })
            }).collect()
        };
        // what was handed over isn't needed twice; it is kept by the second
        let keep = (b - 16 - self.first).clamp(0, self.buf.len() as i64) as usize;
        self.buf.drain(..keep);
        self.first += keep as i64;
        Ok(Some(o))
    }
}
#[derive(Default)]
pub struct Deep { films: Vec<(u64, Film)>, tapes: Vec<(u64, Tape)>, bad: HashMap<(u64, bool), std::time::Instant> }
// each of these lives on the one thread that made it: Media Foundation's readers don't belong to a thread
unsafe impl Send for Deep {}
impl Deep {
    pub fn new() -> Deep { Deep::default() }
    fn bad(&mut self, id: u64, s: bool) -> bool { self.bad.get(&(id, s)).is_some_and(|t| t.elapsed().as_secs() < 6) }
}
impl Source for Deep {
    fn about(&mut self, path: &str) -> Option<Media> {
        let r = reader(path, ALL).ok()?;
        unsafe {
            let secs = r.GetPresentationAttribute(FILE, &MF_PD_DURATION).ok().and_then(|v| u64::try_from(&v).ok()).map_or(0., |v| v as f64 / 1e7);
            let mut m = Media { secs, ..Default::default() };
            if let Ok(t) = r.GetNativeMediaType(FILM, 0) {
                let s = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                m.size = ((s >> 32) as u32, s as u32);
                if matches!(t.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0), 90 | 270) { m.size = (m.size.1, m.size.0) }
                let f = t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(30 << 32 | 1);
                m.fps = (f >> 32) as f32 / (f as u32).max(1) as f32
            }
            m.sound = r.GetNativeMediaType(SOUND, 0).is_ok();
            Some(m)
        }
    }
    fn picture(&mut self, m: &Media, t: f64, h: u32) -> Option<Arc<Pixmap>> {
        if self.bad(m.id, false) { return None }
        let i = match self.films.iter().position(|f| f.0 == m.id) {
            Some(i) => i,
            None => match Film::new(m, h) {
                // the films used last stay open
                Ok(f) => { if self.films.len() > 7 { self.films.remove(0); } self.films.push((m.id, f)); self.films.len() - 1 }
                Err(_) => { self.bad.insert((m.id, false), std::time::Instant::now()); return None }
            },
        };
        let f = &mut self.films[i].1;
        // much larger or much smaller pictures are asked for anew
        if (h > f.h && f.h < m.size.1) || h * 2 < f.h { f.sized(m, h).ok()? }
        match f.at(t) { Ok(p) => p, Err(_) => { self.films.remove(i); None } }
    }
    fn second(&mut self, m: &Media, n: u32) -> Option<Arc<Vec<[f32; 2]>>> {
        if self.bad(m.id, true) { return None }
        let i = match self.tapes.iter().position(|f| f.0 == m.id) {
            Some(i) => i,
            None => match Tape::new(m) { Ok(f) => { if self.tapes.len() > 11 { self.tapes.remove(0); } self.tapes.push((m.id, f)); self.tapes.len() - 1 } Err(_) => { self.bad.insert((m.id, true), std::time::Instant::now()); return None } },
        };
        self.tapes[i].1.second(n)
    }
}

// ---------------------------------------------------------------- writing

pub struct Out { w: IMFSinkWriter, v: u32, a: u32, size: (u32, u32), fps: f64, n: u64, s: u64, px: Vec<u8> }
unsafe impl Send for Out {}
fn sorry(e: Error) -> String { if e.code() == HRESULT::from_win32(windows::Win32::Foundation::ERROR_MOD_NOT_FOUND.0) { "This edition of Windows has no video encoder. Microsoft's free Media Feature Pack adds it.".into() } else { e.message() } }
impl Out {
    pub fn new(to: &Path, size: (u32, u32), fps: f32, rate: u32, hevc: bool) -> std::result::Result<Out, String> {
        super::shellio::com();
        // on the graphics card if it can, which is much less work
        Self::make(to, size, fps, rate, hevc, true).or_else(|_| Self::make(to, size, fps, rate, hevc, false)).map_err(|e| if hevc { "This PC has no encoder for HEVC. MP4 works everywhere.".into() } else { sorry(e) })
    }
    fn make(to: &Path, size: (u32, u32), fps: f32, rate: u32, hevc: bool, card: bool) -> Result<Out> {
        start()?;
        unsafe {
            let at = attributes()?;
            at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, card as u32)?;
            let mut p = std::ptr::null_mut();
            part::<Open2>(w!("mfreadwrite.dll"), s!("MFCreateSinkWriterFromURL"))?(PCWSTR(hs(&to.to_string_lossy()).as_ptr()), std::ptr::null_mut(), at.as_raw(), &mut p).ok()?;
            let s = IMFSinkWriter::from_raw(p);
            let (num, den) = if (fps - fps.round()).abs() < 0.002 { (fps.round() as u64, 1u64) } else { ((fps as f64 * 1.001).round() as u64 * 1000, 1001) };
            let film = |sub: &GUID| -> Result<IMFMediaType> {
                let t = kind()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, (size.0 as u64) << 32 | size.1 as u64)?;
                t.SetUINT64(&MF_MT_FRAME_RATE, num << 32 | den)?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1u64 << 32 | 1)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let o = film(if hevc { &MFVideoFormat_HEVC } else { &MFVideoFormat_H264 })?;
            o.SetUINT32(&MF_MT_AVG_BITRATE, rate)?;
            if !hevc { o.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)? }
            let v = s.AddStream(&o)?;
            let i = film(&MFVideoFormat_NV12)?;
            i.SetUINT32(&MF_MT_DEFAULT_STRIDE, size.0)?;
            s.SetInputMediaType(v, &i, None)?;
            let tone = |sub: &GUID, bytes: u32| -> Result<IMFMediaType> {
                let t = kind()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?;
                Ok(t)
            };
            let a = s.AddStream(&tone(&MFAudioFormat_AAC, 24_000)?)?;
            let i = tone(&MFAudioFormat_PCM, RATE * 4)?;
            i.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            s.SetInputMediaType(a, &i, None)?;
            s.BeginWriting()?;
            Ok(Out { w: s, v, a, size, fps: num as f64 / den as f64, n: 0, s: 0, px: vec![] })
        }
    }
    fn give(&self, stream: u32, at: i64, long: i64, len: usize, fill: impl FnOnce(&mut [u8])) -> Result<()> {
        unsafe {
            let mut p = std::ptr::null_mut();
            part::<Hold>(w!("mfplat.dll"), s!("MFCreateMemoryBuffer"))?(len as u32, &mut p).ok()?;
            let b = IMFMediaBuffer::from_raw(p);
            let mut d = std::ptr::null_mut();
            b.Lock(&mut d, None, None)?;
            fill(std::slice::from_raw_parts_mut(d, len));
            b.Unlock()?;
            b.SetCurrentLength(len as u32)?;
            let mut p = std::ptr::null_mut();
            part::<Make1>(w!("mfplat.dll"), s!("MFCreateSample"))?(&mut p).ok()?;
            let s = IMFSample::from_raw(p);
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(long)?;
            self.w.WriteSample(stream, &s)
        }
    }
}
impl Sink for Out {
    fn picture(&mut self, p: &Pixmap) -> std::result::Result<(), String> {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        if (p.width() as usize, p.height() as usize) != (w, h) { return Err("The picture has another size".into()) }
        let mut px = std::mem::take(&mut self.px);
        px.resize(w * h * 4, 255);
        let s = p.data();
        crate::cut::look::rows(&mut px, w, |y, r| for (d, s) in r.chunks_exact_mut(4).zip(s[y * w * 4..].chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]) });
        let t = |n: u64| (n as f64 * 1e7 / self.fps) as i64;
        let r = self.give(self.v, t(self.n), t(self.n + 1) - t(self.n), w * h * 3 / 2, |d| crate::film::nv12(&px, w, h, d)).map_err(sorry);
        self.px = px;
        self.n += 1;
        r
    }
    fn sound(&mut self, l: &[[f32; 2]]) -> std::result::Result<(), String> {
        if l.is_empty() { return Ok(()) }
        let t = |n: u64| (n as u128 * 10_000_000 / RATE as u128) as i64;
        let r = self.give(self.a, t(self.s), t(self.s + l.len() as u64) - t(self.s), l.len() * 4, |d| for (d, v) in d.chunks_exact_mut(2).zip(l.iter().flatten()) { d.copy_from_slice(&((v.clamp(-1., 1.) * 32767.) as i16).to_le_bytes()) }).map_err(sorry);
        self.s += l.len() as u64;
        r
    }
    fn end(self: Box<Self>) -> std::result::Result<(), String> { unsafe { self.w.Finalize().map_err(sorry) } }
}

// ---------------------------------------------------------------- playing

pub struct Voice { stop: Arc<AtomicBool>, heard: Arc<AtomicU64> }
impl Drop for Voice { fn drop(&mut self) { self.stop.store(true, Relaxed) } }
impl Speaker for Voice { fn heard(&self) -> u64 { self.heard.load(Relaxed) } }
impl Voice {
    pub fn start(fill: Box<dyn FnMut(&mut [[f32; 2]]) + Send>) -> Option<Voice> {
        let v = Voice { stop: Default::default(), heard: Default::default() };
        let (s, h) = (v.stop.clone(), v.heard.clone());
        std::thread::spawn(move || { super::shellio::com(); let _ = speak(fill, &s, &h); });
        Some(v)
    }
}
fn speak(mut fill: Box<dyn FnMut(&mut [[f32; 2]]) + Send>, stop: &AtomicBool, heard: &AtomicU64) -> Result<()> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = e.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        // two channels of floating numbers; Windows changes that into what the speakers want
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 1_600_000, 0, &f, None)?;
        let size = c.GetBufferSize()?;
        let out: IAudioRenderClient = c.GetService()?;
        let late = c.GetStreamLatency().unwrap_or(0) as u64 * RATE as u64 / 10_000_000;
        let mut put = 0u64;
        let mut on = false;
        while !stop.load(Relaxed) {
            let wait = c.GetCurrentPadding()?;
            let room = (size - wait).min(RATE / 25);
            if room >= RATE / 100 {
                let mut l = vec![[0f32; 2]; room as usize];
                fill(&mut l);
                let p = out.GetBuffer(room)?;
                std::slice::from_raw_parts_mut(p as *mut [f32; 2], room as usize).copy_from_slice(&l);
                out.ReleaseBuffer(room, 0)?;
                put += room as u64
            }
            if !on && put >= size as u64 / 2 { c.Start()?; on = true }
            if on { heard.store(put.saturating_sub(c.GetCurrentPadding()? as u64 + late).max(1), Relaxed); std::thread::sleep(std::time::Duration::from_millis(8)) }
        }
        c.Stop()
    }
}
// ---------------------------------------------------------------- from a link

/// The helper, where winget puts it, and the folder its companions are in.
pub fn helper() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let d = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft").join("WinGet").join("Links");
    let e = d.join("yt-dlp.exe");
    std::fs::symlink_metadata(&e).is_ok().then_some((e, d))
}
pub fn fetch(j: &crate::fetch::Job, to: &Path, all: bool) -> std::result::Result<std::path::PathBuf, String> {
    use std::io::{BufRead, Read};
    use std::os::windows::process::CommandExt;
    if let Some(n) = crate::fetch::plain(&j.url) {
        // a file by itself: up to four gigabytes, straight from where it is
        let (stem, x) = n.rsplit_once('.').unwrap_or((&n, "mp4"));
        let b = super::update::get(&j.url, 4 << 30, &mut |n| j.done.store(((n >> 20) as u32 * 20).min(9900), Relaxed)).map_err(|e| e.to_string())?;
        if j.stop.load(Relaxed) { return Err(String::new()) }
        let p = crate::views::finder::unique(to, stem, x);
        std::fs::write(&p, b).map_err(|e| e.to_string())?;
        return Ok(p)
    }
    let (exe, tools) = helper().ok_or("The helper for videos isn't on this PC")?;
    let mut c = std::process::Command::new(exe).args(crate::fetch::orders(&j.url, to, tools.join("ffmpeg.exe").symlink_metadata().is_ok().then_some(tools.as_path()), all)).env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1").creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let err = c.stderr.take().map(|mut e| std::thread::spawn(move || { let mut b = vec![]; let _ = e.read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() }));
    let mut file = None;
    let mut o = std::io::BufReader::new(c.stdout.take().ok_or("no answer")?);
    let mut l = vec![];
    while o.read_until(b'\n', &mut l).is_ok_and(|n| n > 0) {
        if j.stop.load(Relaxed) { let _ = c.kill(); let _ = c.wait(); return Err(String::new()) }
        if let Some(p) = crate::fetch::hear(j, &String::from_utf8_lossy(&l)) { file = Some(p) }
        l.clear()
    }
    let ok = c.wait().is_ok_and(|s| s.success());
    let e = err.and_then(|e| e.join().ok()).unwrap_or_default();
    file.filter(|p| ok && p.is_file()).ok_or_else(|| crate::fetch::why(e.lines().rev().find(|l| l.contains("ERROR")).unwrap_or("")))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cut::{files::Files, out, *};
    /// On real Windows: two small films are made, cut together, written, and read again.
    #[test]
    fn a_film_goes_through_windows() {
        let dir = std::env::temp_dir().join(format!("ss-cut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = Project { size: (640, 360), ..Default::default() };
        p.place((false, 0), Clip { what: What::Color([224, 32, 32], [224, 32, 32]), len: 2., ..Default::default() });
        p.place((false, 0), Clip { what: What::Color([32, 48, 224], [32, 48, 224]), at: 9., len: 2., ..Default::default() });
        let a = dir.join("a.mp4");
        let mut src = Files::new();
        if let Err(e) = out::write(&p, &out::Want { h: 360, ..Default::default() }, &a, &mut src, &Default::default()) { return eprintln!("no encoder here: {e}") }
        let mut m = src.about(&a.to_string_lossy()).expect("it can be read again");
        eprintln!("{m:?}");
        assert!(m.size == (640, 360) && (m.secs - 4.).abs() < 0.2 && m.sound && (m.fps - 30.).abs() < 0.1);
        m.id = 7;
        // forwards, backwards, far and near, large and small
        for (t, red) in [(0.5, true), (3.5, false), (1.9, true), (2.1, false), (0.1, true), (0.2, true), (2.5, false)] {
            let q = src.picture(&m, t, 180).unwrap();
            let c = q.pixel(q.width() / 2, q.height() / 2).unwrap();
            assert!(q.height() <= 184 || q.height() == 360, "{}", q.height());
            assert_eq!(c.red() > 150, red, "at {t}: {c:?}")
        }
        let s = src.second(&m, 1).unwrap();
        assert!(s.len() > 40_000);
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn turning() {
        let mut p = Pixmap::new(4, 2).unwrap();
        p.data_mut()[..4].copy_from_slice(&[255; 4]);
        for (t, x, y) in [(90, 1, 0), (180, 3, 1), (270, 0, 3)] { assert_eq!(turned(&p, t).pixel(x, y).unwrap().alpha(), 255, "{t}") }
    }
}
