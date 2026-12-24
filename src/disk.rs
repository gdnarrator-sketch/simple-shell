//! What takes up a disk: every folder's size, and the files worth knowing about. Read by several threads at once.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// Smaller files are only counted, which keeps the picture of a whole disk in a few megabytes.
pub const WORTH: u64 = 512 << 10;

#[derive(Default, Debug)]
pub struct Dir {
    pub name: Box<str>,
    pub up: u32,
    /// Folders inside, and files worth naming, largest first
    pub kids: Vec<u32>,
    pub big: Vec<(Box<str>, u64)>,
    /// How many small files, and their size together
    pub small: (u32, u64),
    /// Everything below it
    pub size: u64,
    pub files: u32,
    /// Could not be read
    pub shut: bool,
}
pub struct Scan {
    pub root: PathBuf,
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub stop: AtomicBool,
    /// The result, until somebody takes it
    pub end: Mutex<Option<Vec<Dir>>>,
    pub took: OnceLock<f32>,
    dirs: Mutex<Vec<Dir>>,
    queue: Mutex<Vec<(u32, PathBuf)>>,
    more: Condvar,
    left: AtomicUsize,
}
/// What a file really takes: files that only exist in the cloud take nothing.
pub fn size(m: &std::fs::Metadata) -> u64 {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & (0x40_0000 | 0x1000 | 0x4_0000) != 0 { 0 } else { m.len() }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.blocks() * 512
    }
    #[cfg(not(any(windows, unix)))]
    m.len()
}
impl Scan {
    pub fn start(root: &Path) -> Arc<Scan> {
        let top = Dir { name: root.to_string_lossy().into(), up: u32::MAX, ..Default::default() };
        let s = Arc::new(Scan { root: root.into(), files: Default::default(), bytes: Default::default(), stop: Default::default(), end: Mutex::new(None), took: OnceLock::new(), dirs: Mutex::new(vec![top]), queue: Mutex::new(vec![(0, root.into())]), more: Condvar::new(), left: AtomicUsize::new(1) });
        let t = std::time::Instant::now();
        // waiting for the disk is most of the work, so a few more than there are cores
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get() * 2).clamp(4, 16) {
            let s = s.clone();
            std::thread::spawn(move || s.work(t));
        }
        s
    }
    pub fn over(&self) -> bool {
        self.took.get().is_some()
    }
    fn work(&self, t: std::time::Instant) {
        loop {
            let (at, p) = {
                let mut q = self.queue.lock().unwrap();
                loop {
                    if self.stop.load(Relaxed) || self.left.load(Relaxed) == 0 {
                        self.more.notify_all();
                        return;
                    }
                    match q.pop() {
                        Some(j) => break j,
                        None => q = self.more.wait_timeout(q, std::time::Duration::from_millis(200)).unwrap().0,
                    }
                }
            };
            let mut d = Dir::default();
            let mut inner = vec![];
            match std::fs::read_dir(&p) {
                Err(_) => d.shut = true,
                Ok(l) => {
                    for e in l.flatten() {
                        // links lead to things that are counted where they are
                        let Ok(ty) = e.file_type() else { continue };
                        if ty.is_symlink() {
                            continue;
                        }
                        if ty.is_dir() {
                            inner.push(e);
                            continue;
                        }
                        let n = e.metadata().map_or(0, |m| size(&m));
                        d.files += 1;
                        d.size += n;
                        if n >= WORTH {
                            d.big.push((e.file_name().to_string_lossy().into(), n))
                        } else {
                            d.small.0 += 1;
                            d.small.1 += n
                        }
                    }
                }
            }
            self.files.fetch_add(d.files as u64, Relaxed);
            self.bytes.fetch_add(d.size, Relaxed);
            d.big.sort_by(|a, b| b.1.cmp(&a.1));
            d.big.shrink_to_fit();
            let mut jobs = Vec::with_capacity(inner.len());
            {
                let mut all = self.dirs.lock().unwrap();
                for e in inner {
                    let i = all.len() as u32;
                    all.push(Dir { name: e.file_name().to_string_lossy().into(), up: at, ..Default::default() });
                    d.kids.push(i);
                    jobs.push((i, e.path()))
                }
                let me = &mut all[at as usize];
                (me.kids, me.big, me.small, me.size, me.files, me.shut) = (d.kids, d.big, d.small, d.size, d.files, d.shut)
            }
            let n = jobs.len();
            self.left.fetch_add(n, Relaxed);
            self.queue.lock().unwrap().extend(jobs);
            if n > 0 {
                self.more.notify_all()
            }
            if self.left.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {
                self.finish(t);
                self.more.notify_all()
            }
        }
    }
    fn finish(&self, t: std::time::Instant) {
        let mut v = std::mem::take(&mut *self.dirs.lock().unwrap());
        // whatever is inside comes later in the list than what it is in
        for i in (1..v.len()).rev() {
            let (up, s, f) = (v[i].up as usize, v[i].size, v[i].files);
            v[up].size += s;
            v[up].files += f
        }
        let sizes: Vec<u64> = v.iter().map(|d| d.size).collect();
        for d in &mut v {
            d.kids.sort_by_key(|k| std::cmp::Reverse(sizes[*k as usize]));
            d.kids.shrink_to_fit()
        }
        v.shrink_to_fit();
        *self.end.lock().unwrap() = Some(v);
        let _ = self.took.set(t.elapsed().as_secs_f32());
    }
}
pub fn path(v: &[Dir], mut i: u32) -> PathBuf {
    let mut l = vec![];
    while i != u32::MAX {
        l.push(&*v[i as usize].name);
        i = v[i as usize].up
    }
    l.iter().rev().collect()
}
/// The largest files anywhere, with the folder each is in.
pub fn largest(v: &[Dir], n: usize) -> Vec<(u32, usize, u64)> {
    let mut l: Vec<(u32, usize, u64)> = v.iter().enumerate().flat_map(|(i, d)| d.big.iter().take(n).enumerate().map(move |(k, b)| (i as u32, k, b.1))).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.2));
    l.truncate(n);
    l
}
/// Takes something that is gone out of the numbers.
pub fn forget(v: &mut [Dir], at: u32, file: Option<&str>) {
    let (mut i, size, files) = match file {
        Some(f) => {
            let d = &mut v[at as usize];
            let Some(k) = d.big.iter().position(|b| &*b.0 == f) else { return };
            (at, d.big.remove(k).1, 1)
        }
        None => {
            let d = &v[at as usize];
            let (up, s, f) = (d.up, d.size, d.files);
            if up == u32::MAX {
                return;
            }
            v[up as usize].kids.retain(|k| *k != at);
            (up, s, f)
        }
    };
    while i != u32::MAX {
        let d = &mut v[i as usize];
        d.size = d.size.saturating_sub(size);
        d.files = d.files.saturating_sub(files);
        i = d.up
    }
}
/// Splits a rectangle into parts as square as can be, the largest first. `v` must be sorted, largest first.
pub fn squares(v: &[u64], q: crate::gfx::R) -> Vec<crate::gfx::R> {
    use crate::gfx::r;
    let sum: u64 = v.iter().sum();
    let mut out = Vec::with_capacity(v.len());
    if sum == 0 || q.w < 1. || q.h < 1. {
        return vec![r(q.x, q.y, 0., 0.); v.len()];
    }
    let k = (q.w as f64 * q.h as f64) / sum as f64;
    let (mut x, mut y, mut w, mut h) = (q.x as f64, q.y as f64, q.w as f64, q.h as f64);
    let mut i = 0;
    while i < v.len() {
        let side = w.min(h).max(0.0001);
        let worst = |sum: f64, big: f64, small: f64| ((side * side * big) / (sum * sum)).max((sum * sum) / (side * side * small.max(1e-9)));
        let big = (v[i] as f64 * k).max(1e-9);
        let (mut s, mut j) = (big, i + 1);
        while j < v.len() {
            let a = (v[j] as f64 * k).max(1e-9);
            if worst(s + a, big, a) > worst(s, big, (v[j - 1] as f64 * k).max(1e-9)) {
                break;
            }
            s += a;
            j += 1
        }
        let t = s / side;
        let mut at = 0.;
        for n in &v[i..j] {
            let l = (*n as f64 * k).max(1e-9) / t;
            out.push(if w >= h { r(x as f32, (y + at) as f32, t as f32, l as f32) } else { r((x + at) as f32, y as f32, l as f32, t as f32) });
            at += l
        }
        if w >= h {
            x += t;
            w -= t
        } else {
            y += t;
            h -= t
        }
        i = j
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds_up() {
        let d = std::env::temp_dir().join(format!("ss-disk-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a/deep/er")).unwrap();
        std::fs::create_dir_all(d.join("b")).unwrap();
        std::fs::write(d.join("a/deep/er/big.bin"), vec![1; 3 << 20]).unwrap();
        std::fs::write(d.join("a/mid.bin"), vec![1; 1 << 20]).unwrap();
        for i in 0..50 {
            std::fs::write(d.join(format!("b/{i}")), vec![1; 4096]).unwrap()
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&d, d.join("b/loop")).unwrap();
        let s = Scan::start(&d);
        while !s.over() {
            std::thread::sleep(std::time::Duration::from_millis(5))
        }
        let mut w = s.end.lock().unwrap().take().unwrap();
        let v = &w;
        assert_eq!((v[0].files, v.len()), (52, 5));
        assert!(v[0].size >= (4 << 20) + 50 * 4096, "{}", v[0].size);
        assert_eq!(&*v[v[0].kids[0] as usize].name, "a");
        let top = largest(v, 5);
        assert_eq!((top.len(), path(v, top[0].0)), (2, d.join("a/deep/er")));
        let at = w[0].kids[0];
        let was = (w[0].size, w[at as usize].size);
        forget(&mut w, at, None);
        assert_eq!((w[0].size, w[0].files), (was.0 - was.1, 50));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn squares_fill_the_whole() {
        use crate::gfx::r;
        let v = [600, 300, 200, 200, 100, 50, 10, 5, 1, 0];
        let q = r(10., 20., 640., 400.);
        let l = squares(&v, q);
        assert_eq!(l.len(), v.len());
        let a: f32 = l.iter().map(|b| b.w * b.h).sum();
        assert!((a - 640. * 400.).abs() < 40., "{a}");
        assert!(l.iter().all(|b| b.x > 9.9 && b.y > 19.9 && b.right() < 650.2 && b.bottom() < 420.2));
        assert!(l[0].w / l[0].h < 3. && l[0].h / l[0].w < 3.);
        assert_eq!(squares(&[0, 0], q).len(), 2);
    }
}
