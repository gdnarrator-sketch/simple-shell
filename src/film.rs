//! Videos as moving wallpapers. They are kept beside the settings under names made from what is in them, each with
//! its first picture and the name it goes by. The system's own player shows them; nothing in them can run.
use crate::gfx::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const ENDINGS: &[&str] = &["mp4", "m4v", "mov"];
const MOST: u64 = 400 << 20;
static ALL: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);

pub fn folder() -> PathBuf {
    let d = crate::config::dir().join("live");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn part(id: &str, end: &str) -> Option<PathBuf> {
    let h = id.strip_prefix("film:")?;
    (h.len() == 16 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| folder().join(format!("{h}.{end}")))
}
/// The video behind "film:0123456789abcdef", if it is still there.
pub fn file(id: &str) -> Option<PathBuf> {
    part(id, "mp4").filter(|p| p.exists())
}
/// Its first picture.
pub fn still(id: &str) -> Option<PathBuf> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_text("still", id).map(Into::into);
    #[cfg(not(target_arch = "wasm32"))]
    part(id, "jpg").filter(|p| p.exists())
}
/// Every video there is: what it is called in the settings, and its name. Newest first.
pub fn all() -> Vec<(String, String)> {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::ask_json("films", "").unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    list()
}
#[cfg(not(target_arch = "wasm32"))]
fn list() -> Vec<(String, String)> {
    ALL.lock().unwrap().get_or_insert_with(|| {
        let mut v: Vec<_> = std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| {
            let p = e.path();
            let id = format!("film:{}", p.file_name()?.to_str()?.strip_suffix(".mp4")?);
            let name = std::fs::read_to_string(part(&id, "txt")?).unwrap_or_else(|_| "Video".into());
            Some((e.metadata().ok()?.modified().ok()?, id, name))
        }).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        v.into_iter().map(|x| (x.1, x.2)).collect()
    }).clone()
}
pub fn name(id: &str) -> String {
    all().into_iter().find(|x| x.0 == id).map_or("Video".into(), |x| x.1)
}
/// Takes a video in. The original stays where it is.
pub fn add(from: &Path, name: &str) -> Result<String, String> {
    use sha2::Digest;
    use std::io::Read;
    let bad = |_| "The file couldn't be read.".to_string();
    if std::fs::metadata(from).map_err(bad)?.len() > MOST {
        return Err("That video is bigger than 400 MB. A minute or less is best for a wallpaper.".into());
    }
    let mut f = std::fs::File::open(from).map_err(bad)?;
    let (mut h, mut b, mut first) = (sha2::Sha256::new(), vec![0u8; 1 << 20], true);
    loop {
        let n = f.read(&mut b).map_err(bad)?;
        if first && b.get(4..8) != Some(b"ftyp") {
            return Err("Use an MP4 or MOV video.".into());
        }
        first = false;
        if n == 0 {
            break;
        }
        h.update(&b[..n])
    }
    let id = format!("film:{}", h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect::<String>());
    let (to, pic, txt) = (part(&id, "mp4").unwrap(), part(&id, "jpg").unwrap(), part(&id, "txt").unwrap());
    if !to.exists() {
        // one that can't be played isn't taken in
        let p = crate::plat::frame(from)?;
        std::fs::copy(from, &to).map_err(|e| format!("It couldn't be saved: {e}"))?;
        let _ = std::fs::write(&pic, crate::pictures::to_jpeg(&p, 90)?);
    }
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    let _ = std::fs::write(txt, if name.trim().is_empty() { "Video" } else { name.trim() });
    *ALL.lock().unwrap() = None;
    Ok(id)
}
/// Lets go of one.
pub fn remove(id: &str) {
    #[cfg(target_arch = "wasm32")]
    crate::guest::ask("unfilm", id);
    #[cfg(not(target_arch = "wasm32"))]
    drop_it(id)
}
#[cfg(not(target_arch = "wasm32"))]
fn drop_it(id: &str) {
    for e in ["mp4", "jpg", "txt"] {
        if let Some(p) = part(id, e) {
            let _ = std::fs::remove_file(p);
        }
    }
    *ALL.lock().unwrap() = None
}
/// Its first picture, as large as a screen.
pub fn picture(id: &str, w: u32, h: u32) -> Option<Pixmap> {
    let p = decode(&std::fs::read(still(id)?).ok()?, 20000)?;
    let mut c = Canvas::new(w, h, 1.);
    c.cover(&p, r(0., 0., w as f32, h as f32), 0.);
    Some(c.px)
}
/// Blanks everything in an MP4 that isn't picture, sound or time: phones write the place, the day and the camera
/// into it. The boxes keep their size, so nothing else has to move.
pub fn plain(d: &mut [u8]) {
    fn walk(d: &mut [u8], deep: usize) {
        let mut i = 0;
        while i + 8 <= d.len() {
            let n = u32::from_be_bytes(d[i..i + 4].try_into().unwrap()) as u64;
            let kind: [u8; 4] = d[i + 4..i + 8].try_into().unwrap();
            let (head, n) = match n {
                0 => (8, (d.len() - i) as u64),
                1 if i + 16 <= d.len() => (16, u64::from_be_bytes(d[i + 8..i + 16].try_into().unwrap())),
                n => (8, n),
            };
            let end = (i as u64).saturating_add(n).min(d.len() as u64) as usize;
            if end < i + head {
                return;
            }
            match &kind {
                b"udta" | b"meta" | b"uuid" => {
                    d[i + 4..i + 8].copy_from_slice(b"free");
                    d[i + head..end].fill(0)
                }
                b"moov" | b"trak" | b"mdia" if deep < 4 => walk(&mut d[i + head..end], deep + 1),
                _ => {}
            }
            i = end
        }
    }
    walk(d, 0)
}
/// Turns a picture (blue, green, red, unused) into what video encoders take: brightness for each pixel, then color for
/// each four. Both sizes have to be even.
pub fn nv12(p: &[u8], w: usize, h: usize, out: &mut [u8]) {
    let (l, c) = out.split_at_mut(w * h);
    for (y, row) in l.chunks_exact_mut(w).enumerate() {
        for (o, i) in row.iter_mut().zip(p[y * w * 4..].chunks_exact(4)) {
            *o = (16 + ((47 * i[2] as u32 + 157 * i[1] as u32 + 16 * i[0] as u32 + 128) >> 8)) as u8
        }
    }
    for (y, row) in c.chunks_exact_mut(w).take(h / 2).enumerate() {
        let (a, b) = (&p[y * 2 * w * 4..][..w * 4], &p[(y * 2 + 1) * w * 4..][..w * 4]);
        for ((o, i), j) in row.chunks_exact_mut(2).zip(a.chunks_exact(8)).zip(b.chunks_exact(8)) {
            let s = |n: usize| i[n] as i32 + i[n + 4] as i32 + j[n] as i32 + j[n + 4] as i32;
            let (b, g, r) = (s(0), s(1), s(2));
            o[0] = (128 + ((-26 * r - 86 * g + 112 * b + 512) >> 10)) as u8;
            o[1] = (128 + ((112 * r - 102 * g - 10 * b + 512) >> 10)) as u8
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors_for_encoders() {
        let one = |b: u8, g: u8, r: u8| {
            let mut o = vec![0; 6];
            nv12(&[b, g, r, 0].repeat(4), 2, 2, &mut o);
            (o[0], o[4], o[5])
        };
        assert_eq!([one(255, 255, 255), one(0, 0, 0)], [(235, 128, 128), (16, 128, 128)]);
        let r = one(0, 0, 255);
        assert!(r.0.abs_diff(63) < 2 && r.1.abs_diff(102) < 2 && r.2.abs_diff(240) < 2, "{r:?}");
    }
    #[test]
    fn only_names_of_ours() {
        assert!(part("film:0123456789abcdef", "mp4").is_some());
        for n in ["film:../../../../etc/", "film:0123456789ABCDEF", "0123456789abcdef", "film:", "film:0123456789abcde\\"] {
            assert!(part(n, "mp4").is_none(), "{n}")
        }
    }
    #[test]
    fn forgets_where_it_was_filmed() {
        let b = |k: &[u8], v: &[u8]| [&((v.len() + 8) as u32).to_be_bytes()[..], k, v].concat();
        let place = b(b"udta", &b(b"\xa9xyz", b"+52.5200+013.4050/"));
        let mut d = [b(b"ftyp", b"isom"), b(b"moov", &[b(b"mvhd", b"time"), place.clone(), b(b"trak", &place)].concat()), b(b"mdat", b"udta+52.52 picture")].concat();
        let n = d.len();
        plain(&mut d);
        let has = |d: &[u8], t: &[u8]| d.windows(t.len()).any(|w| w == t);
        assert!(d.len() == n && !has(&d, b"013.4050") && has(&d, b"time") && has(&d, b"udta+52.52 picture"));
        for n in 0..40 {
            plain(&mut vec![0xff; n]);
            plain(&mut vec![0; n])
        }
    }
    #[test]
    fn takes_videos_only() {
        let d = std::env::temp_dir();
        let p = d.join(format!("ss-film-{}.mp4", std::process::id()));
        std::fs::write(&p, b"MZ this is a program").unwrap();
        assert!(add(&p, "x").unwrap_err().contains("MP4"));
        let _ = std::fs::remove_file(p);
    }
}
