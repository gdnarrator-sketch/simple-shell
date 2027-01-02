//! SimpleOS's archiver: opens ZIP, 7z and the TAR family, makes ZIP files, and leaves the rest to the reader
//! that Windows and macOS bring along. Work is spread over the processor's cores and nothing leaves its folder.
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Something being packed or unpacked.
pub struct Job {
    pub title: String,
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub stop: AtomicBool,
    /// How big the archive is, and how much came out of it so far
    watch: std::sync::OnceLock<crate::bomb::Watch>,
    /// None while it runs, then what came out or why not
    pub end: Mutex<Option<Result<PathBuf, String>>>,
    /// When a window that isn't in front first saw that it is over
    pub seen: Mutex<Option<std::time::Instant>>,
}
impl Job {
    pub(crate) fn new(title: String) -> Arc<Job> {
        Arc::new(Job { title, done: Default::default(), total: AtomicU64::new(1), stop: Default::default(), watch: Default::default(), end: Default::default(), seen: Default::default() })
    }
    pub fn part(&self) -> f32 {
        (self.done.load(Relaxed) as f32 / self.total.load(Relaxed).max(1) as f32).min(1.)
    }
    pub fn over(&self) -> bool {
        self.end.lock().unwrap().is_some()
    }
    pub(crate) fn on(&self, n: u64) -> io::Result<()> {
        self.done.fetch_add(n, Relaxed);
        if self.stop.load(Relaxed) { Err(io::Error::other("stopped")) } else { Ok(()) }
    }
}
/// What is going on now, for the file manager to show.
pub static JOBS: Mutex<Vec<Arc<Job>>> = Mutex::new(vec![]);

const TARS: &[&str] = &[".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tar.zst", ".tzst", ".tar"];
const ONE: &[&str] = &[".gz", ".xz", ".bz2", ".zst"];
const OTHER: &[&str] = &[".rar", ".iso", ".cab", ".dmg"];
/// The name without its archive ending, if it is one we can open.
pub fn stem(name: &str) -> Option<&str> {
    let l = name.to_lowercase();
    let end = [".zip", ".7z"].iter().chain(TARS).chain(ONE).chain(OTHER).filter(|e| l.ends_with(*e)).max_by_key(|e| e.len())?;
    name.get(..name.len() - end.len()).filter(|s| !s.is_empty())
}
/// `dir/name`, or `dir/name 2` and so on when that is taken.
pub(crate) fn free(dir: &Path, name: &str, end: &str) -> PathBuf {
    (1..).map(|i| dir.join(if i == 1 { format!("{name}{end}") } else { format!("{name} {i}{end}") })).find(|p| !p.exists()).unwrap()
}
/// Where something from an archive goes. Names that lead elsewhere, or that Windows treats specially, are refused.
fn inside(root: &Path, name: &str) -> Option<PathBuf> {
    let mut p = root.to_path_buf();
    let mut any = false;
    for c in Path::new(&name.replace('\\', "/")).components() {
        match c {
            Component::Normal(n) => {
                let n = n.to_str()?.trim_end_matches([' ', '.']);
                let base = n.split('.').next().unwrap_or("").to_uppercase();
                let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit());
                if n.is_empty() || device || n.contains([':', '<', '>', '"', '|', '?', '*', '\0']) {
                    return None;
                }
                p.push(n);
                any = true
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    any.then_some(p)
}
pub(crate) struct Count<'a, R>(pub R, pub &'a Job);
impl<R: Read> Read for Count<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.on(n as u64)?;
        Ok(n)
    }
}
/// Counts what comes out, and gives up when it is a bomb.
struct Out<'a>(std::fs::File, &'a Job);
impl Write for Out<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if let Some(w) = self.1.watch.get() {
            w.wrote(b.len())?
        }
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
fn save(r: &mut dyn Read, to: &Path, job: &Job) -> io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?
    }
    let mut f = Out(std::fs::File::create(to)?, job);
    io::copy(r, &mut f)?;
    Ok(())
}
pub(crate) fn words(e: impl std::fmt::Display) -> String {
    let e = e.to_string();
    let l = e.to_lowercase();
    if l.contains("zip bomb") {
        "This is a zip bomb: far more keeps coming out of it than any real archive holds. SimpleOS stopped and removed what it had unpacked.".into()
    } else if l.contains("stopped") {
        "Stopped".into()
    } else if l.contains("password") || l.contains("encrypt") {
        "It's protected with a password, which SimpleOS can't open yet.".into()
    } else if l.contains("space") {
        "There isn't enough room on this disk.".into()
    } else {
        format!("The archive may be damaged. ({})", e.lines().next().unwrap_or("").chars().take(120).collect::<String>())
    }
}
fn cores() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8)
}

fn unzip(d: &[u8], root: &Path, job: &Job) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(io::Cursor::new(d)).map_err(words)?;
    let n = z.len();
    let mut total = 0;
    let mut order = Vec::with_capacity(n);
    for i in 0..n {
        let f = z.by_index_raw(i).map_err(words)?;
        if f.encrypted() {
            return Err(words("password"));
        }
        total += f.size();
        order.push((f.size(), i))
    }
    roomy(root, total)?;
    job.total.store(total, Relaxed);
    // the largest first, so that the cores finish together
    order.sort_by(|a, b| b.cmp(a));
    let (next, bad) = (AtomicUsize::new(0), Mutex::new(None::<String>));
    std::thread::scope(|s| {
        for _ in 0..cores().min(n.max(1)) {
            s.spawn(|| {
                let Ok(mut z) = zip::ZipArchive::new(io::Cursor::new(d)) else { return };
                while let Some((_, i)) = order.get(next.fetch_add(1, Relaxed)) {
                    if bad.lock().unwrap().is_some() {
                        return;
                    }
                    let r = (|| -> Result<(), String> {
                        let f = z.by_index(*i).map_err(words)?;
                        let name = f.name().map_err(words)?.to_string();
                        // links could point anywhere, so they are left out
                        if f.is_symlink() {
                            return Ok(());
                        }
                        let Some(to) = inside(root, &name) else { return Err(format!("It has a file name that isn't safe: “{}”", name.chars().take(60).collect::<String>())) };
                        if f.is_dir() {
                            return std::fs::create_dir_all(to).map_err(words);
                        }
                        save(&mut Count(f, job), &to, job).map_err(words)
                    })();
                    if let Err(e) = r {
                        bad.lock().unwrap().get_or_insert(e);
                    }
                }
            });
        }
    });
    bad.into_inner().unwrap().map_or(Ok(()), Err)
}
fn untar(r: impl Read, root: &Path, job: &Job) -> Result<(), String> {
    let mut a = tar::Archive::new(Count(r, job));
    for e in a.entries().map_err(words)? {
        let mut e = e.map_err(words)?;
        let name = String::from_utf8_lossy(&e.path_bytes()).into_owned();
        let t = e.header().entry_type();
        if t.is_dir() {
            if let Some(p) = inside(root, &name) {
                std::fs::create_dir_all(p).map_err(words)?
            }
        } else if t.is_file() || t.is_contiguous() || t.is_gnu_sparse() {
            let Some(to) = inside(root, &name) else { return Err(format!("It has a file name that isn't safe: “{}”", name.chars().take(60).collect::<String>())) };
            save(&mut e, &to, job).map_err(words)?
        }
    }
    Ok(())
}
/// Opens the outer wrapping of a TAR or a single file. Progress counts what is read from disk.
fn unwrap<'a>(l: &str, r: impl Read + 'a) -> Result<Box<dyn Read + 'a>, String> {
    let r = io::BufReader::with_capacity(256 << 10, r);
    Ok(if l.ends_with("gz") {
        Box::new(flate2::bufread::MultiGzDecoder::new(r))
    } else if l.ends_with("xz") {
        Box::new(lzma_rust2::XzReader::new(r, true))
    } else if l.ends_with("bz2") {
        Box::new(bzip2::bufread::MultiBzDecoder::new(r))
    } else if l.ends_with("zst") {
        Box::new(ruzstd::decoding::StreamingDecoder::new(r).map_err(words)?)
    } else {
        Box::new(r)
    })
}
fn un7z(d: &[u8], root: &Path, job: &Job) -> Result<(), String> {
    let mut z = sevenz_rust2::ArchiveReader::new(io::Cursor::new(d), sevenz_rust2::Password::empty()).map_err(words)?;
    let total = z.archive().files.iter().map(|f| f.size()).sum();
    roomy(root, total)?;
    job.total.store(total, Relaxed);
    let mut bad = None;
    z.for_each_entries(|e, r| {
        let Some(to) = inside(root, e.name()) else {
            bad = Some(format!("It has a file name that isn't safe: “{}”", e.name().chars().take(60).collect::<String>()));
            return Ok(false);
        };
        let ok = if e.is_directory() { std::fs::create_dir_all(to) } else { save(&mut Count(r, job), &to, job) };
        if let Err(e) = ok {
            bad = Some(words(e));
            return Ok(false);
        }
        Ok(true)
    })
    .map_err(words)?;
    bad.map_or(Ok(()), Err)
}
/// The reader that comes with the system knows a few more kinds. It refuses names that lead elsewhere by itself.
fn system(p: &Path, root: &Path, job: &Job) -> Result<(), String> {
    let tar = if cfg!(windows) { PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe") } else { "/usr/bin/tar".into() };
    let mut c = std::process::Command::new(tar);
    c.arg("-xf").arg(p).arg("-C").arg(root).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    let mut k = c.spawn().map_err(|_| "This kind of archive needs a newer version of the system.".to_string())?;
    let mut said = String::new();
    // it only speaks when something is wrong, so waiting for its words is waiting for the end
    let mut err = k.stderr.take().unwrap();
    let t = std::thread::spawn(move || {
        let _ = err.by_ref().take(4000).read_to_string(&mut said);
        said
    });
    loop {
        if let Some(s) = k.try_wait().map_err(words)? {
            let said = t.join().unwrap_or_default();
            return if s.success() { Ok(()) } else { Err(words(said.lines().next().unwrap_or("unknown"))) };
        }
        if job.stop.load(Relaxed) {
            let _ = k.kill();
            let _ = k.wait();
            return Err("Stopped".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(60))
    }
}
pub(crate) fn roomy(at: &Path, need: u64) -> Result<(), String> {
    let l = at.to_string_lossy().to_lowercase();
    let d = crate::plat::drives().into_iter().filter(|d| l.starts_with(&d.root.to_lowercase())).max_by_key(|d| d.root.len());
    match d {
        Some(d) if d.free < need.saturating_add(200 << 20) => Err("There isn't enough room on this disk.".into()),
        _ => Ok(()),
    }
}
#[cfg(target_arch = "wasm32")]
pub(crate) fn disk(_: &Path, _: &Path, _: &Job) -> Result<String, String> { Err(String::new()) }
/// Everything on a Mac's disk image. Says what the disk is called.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn disk(p: &Path, root: &Path, job: &Job) -> Result<String, String> {
    let mut v = crate::dmg::Volume::open(p)?;
    let all = v.bytes();
    roomy(root, all)?;
    job.total.store(all.max(1), Relaxed);
    let t = v.copy(root, &mut |n| job.on(n).map_err(|_| "Stopped".to_string()))?;
    if t.files == 0 && !t.failed.is_empty() { return Err("Its files are packed in a way that SimpleOS doesn't know yet.".into()) }
    // nothing is left out without a word
    if !t.failed.is_empty() { let _ = std::fs::write(root.join("Files that could not be read.txt"), t.failed.join("\r\n")); }
    Ok(v.name)
}
/// Everything inside an archive, into the empty folder `root`. `l` is its name in small letters.
pub(crate) fn pour(p: &Path, base: &str, l: &str, root: &Path, job: &Job) -> Result<(), String> {
    if l.ends_with(".dmg") { return disk(p, root, job).map(|_| ()) }
    if OTHER.iter().any(|e| l.ends_with(e)) {
        return system(p, root, job);
    }
    let f = std::fs::File::open(p).map_err(words)?;
    let size = f.metadata().map_or(0, |m| m.len());
    let _ = job.watch.set(crate::bomb::Watch::new(size));
    // small ones are looked through first; bombs are small, or there would be no point to them
    if size > 0 && size < 256 << 20 {
        // SAFETY: only read, and every length in it is checked by the readers
        let m = unsafe { memmap2::Mmap::map(&f) }.map_err(words)?;
        if let Some(w) = crate::bomb::found(&m) {
            return Err(format!("{w}. SimpleOS left it closed."));
        }
    }
    if l.ends_with(".zip") || l.ends_with(".7z") {
        // SAFETY: only read, and every length in it is checked by the readers
        let m = unsafe { memmap2::Mmap::map(&f) }.map_err(words)?;
        return if l.ends_with(".zip") { unzip(&m, root, job) } else { un7z(&m, root, job) };
    }
    job.total.store(size, Relaxed);
    if TARS.iter().any(|e| l.ends_with(e)) {
        // what comes out isn't counted, only what goes in
        let quiet = Job::new(String::new());
        let _ = quiet.watch.set(crate::bomb::Watch::new(size));
        untar(unwrap(l, Count(f, job))?, root, &quiet)
    } else {
        save(&mut unwrap(l, Count(f, job))?, &root.join(base), job).map_err(words)
    }
}
/// Unpacks next to the archive, or into `dir`: one thing comes out as itself, several in a folder of their own.
fn extract(p: &Path, dir: &Path, job: &Job) -> Result<PathBuf, String> {
    let name = p.file_name().and_then(|n| n.to_str()).ok_or("Its name can't be read.")?;
    let base = stem(name).ok_or("This isn't an archive SimpleOS knows.")?;
    let l = name.to_lowercase();
    let root = free(dir, &format!("{base}.extracting"), "");
    std::fs::create_dir(&root).map_err(|e| format!("Couldn't write there: {e}"))?;
    let r = pour(p, base, &l, &root, job);
    if let Err(e) = r {
        let _ = std::fs::remove_dir_all(&root);
        return Err(e);
    }
    from_the_web(p, &root);
    let l: Vec<_> = std::fs::read_dir(&root).map_err(words)?.flatten().collect();
    let to = match &l[..] {
        [one] => {
            let n = one.file_name().to_string_lossy().into_owned();
            let (a, b) = if one.path().is_file() { n.rsplit_once('.').map_or((n.as_str(), String::new()), |(a, b)| (a, format!(".{b}"))) } else { (n.as_str(), String::new()) };
            let to = free(dir, a, &b);
            std::fs::rename(one.path(), &to).map_err(words)?;
            let _ = std::fs::remove_dir(&root);
            to
        }
        _ => {
            let to = free(dir, base, "");
            std::fs::rename(&root, &to).map_err(words)?;
            to
        }
    };
    Ok(to)
}
/// Windows remembers which files came from the internet. What was inside such an archive did too.
pub(crate) fn from_the_web(p: &Path, root: &Path) {
    if !cfg!(windows) {
        return;
    }
    let mark = |p: &Path| PathBuf::from(format!("{}:Zone.Identifier", p.display()));
    let Ok(m) = std::fs::read(mark(p)) else { return };
    let mut l = vec![root.to_path_buf()];
    while let Some(d) = l.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                l.push(e.path())
            } else if crate::shield::runs(&e.file_name().to_string_lossy()) {
                let _ = std::fs::write(mark(&e.path()), &m);
            }
        }
    }
}
/// Packs files and folders into one ZIP. Each core packs files of its own; they are joined without packing again.
fn compress(l: &[PathBuf], to: &Path, job: &Job) -> Result<(), String> {
    let mut all = vec![];
    for p in l {
        let base = p.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut todo = vec![p.clone()];
        while let Some(p) = todo.pop() {
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            let n = p.strip_prefix(&base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if m.is_dir() {
                all.push((p.clone(), n, None));
                todo.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()))
            } else if m.is_file() {
                all.push((p, n, Some(m.len())))
            }
        }
    }
    all.sort_by(|a, b| a.1.cmp(&b.1));
    job.total.store(all.iter().filter_map(|a| a.2).sum(), Relaxed);
    let opt = |n: &str, size: u64| {
        // pictures, films and archives are packed already
        let e = n.rsplit('.').next().unwrap_or("").to_lowercase();
        let done = matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp" | "heic" | "mp4" | "mov" | "mkv" | "mp3" | "m4a" | "flac" | "zip" | "7z" | "rar" | "gz" | "xz" | "zst" | "bz2" | "docx" | "xlsx" | "pptx");
        zip::write::SimpleFileOptions::default().compression_method(if done { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated }).large_file(size > 0xf000_0000)
    };
    let one = |p: &Path, n: &str, size: u64, w: &mut dyn FnMut(&mut dyn Read) -> io::Result<()>| -> Result<(), String> {
        let f = std::fs::File::open(p).map_err(|e| format!("“{n}” can't be read: {e}"))?;
        let _ = size;
        w(&mut Count(f, job)).map_err(words)
    };
    let mut z = zip::ZipWriter::new(io::BufWriter::with_capacity(1 << 20, std::fs::File::create(to).map_err(|e| format!("Couldn't write there: {e}"))?));
    // batches, so that only a little waits in memory
    let mut i = 0;
    while i < all.len() {
        let (mut j, mut sum) = (i, 0u64);
        while j < all.len() && j - i < 512 && (sum < 96 << 20 || j == i) {
            sum += all[j].2.unwrap_or(0);
            j += 1
        }
        let part = &all[i..j];
        i = j;
        if let [(p, n, Some(size))] = part {
            // a large one goes straight through
            z.start_file(n.as_str(), opt(n, *size)).map_err(words)?;
            one(p, n, *size, &mut |r| io::copy(r, &mut z).map(drop))?;
            continue;
        }
        let next = AtomicUsize::new(0);
        let made: Vec<Mutex<Option<Result<Vec<u8>, String>>>> = part.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|s| {
            for _ in 0..cores().min(part.len()) {
                s.spawn(|| loop {
                    let k = next.fetch_add(1, Relaxed);
                    let Some((p, n, size)) = part.get(k) else { return };
                    let r = (|| {
                        let mut b = vec![];
                        let mut z = zip::ZipWriter::new(io::Cursor::new(&mut b));
                        match size {
                            None => z.add_directory(format!("{n}/"), opt(n, 0)).map_err(words)?,
                            Some(s) => {
                                z.start_file(n.as_str(), opt(n, *s)).map_err(words)?;
                                one(p, n, *s, &mut |r| io::copy(r, &mut z).map(drop))?
                            }
                        }
                        z.finish().map_err(words)?;
                        Ok(b)
                    })();
                    *made[k].lock().unwrap() = Some(r)
                });
            }
        });
        for m in made {
            let b = m.into_inner().unwrap().unwrap_or(Err("Stopped".into()))?;
            let mut a = zip::ZipArchive::new(io::Cursor::new(b)).map_err(words)?;
            let f = a.by_index_raw(0).map_err(words)?;
            z.raw_copy_file(f).map_err(words)?;
        }
    }
    z.finish().map_err(words)?.flush().map_err(words)
}

/// The kinds of archive we can make.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Zip,
    Seven,
    Tar,
    Gz,
    Xz,
    Bz2,
    Rar,
}
/// WinRAR's own packer. RAR files can be read by anyone, but only it may make them.
pub fn rar() -> Option<PathBuf> {
    let l: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"].iter().filter_map(|k| std::env::var(k).ok()).map(|d| Path::new(&d).join("WinRAR").join("Rar.exe")).collect()
    } else {
        ["/opt/homebrew/bin/rar", "/usr/local/bin/rar"].iter().map(PathBuf::from).collect()
    };
    l.into_iter().find(|p| p.is_file())
}
/// Packs these files and folders into a new archive of any kind.
pub(crate) fn pack_as(kind: Kind, l: &[PathBuf], to: &Path, job: &Job) -> Result<(), String> {
    if kind == Kind::Zip {
        return compress(l, to, job);
    }
    if kind == Kind::Rar {
        let (Some(r), Some(dir)) = (rar(), l.first().and_then(|p| p.parent())) else { return Err("Making RAR files needs WinRAR.".into()) };
        let mut c = std::process::Command::new(r);
        c.args(["a", "-r", "-idq", "-y", "--"]).arg(to).args(l.iter().filter_map(|p| p.file_name())).current_dir(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        return run(c, job).and_then(|ok| if ok { Ok(()) } else { Err("WinRAR couldn't make this file.".into()) });
    }
    // (file, name inside, size or None for a folder)
    let mut all: Vec<(PathBuf, String, Option<u64>)> = vec![];
    for p in l {
        let base = p.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut todo = vec![p.clone()];
        while let Some(p) = todo.pop() {
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            let n = p.strip_prefix(&base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if m.is_dir() {
                todo.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()));
                all.push((p, n, None))
            } else if m.is_file() {
                all.push((p, n, Some(m.len())))
            }
        }
    }
    all.sort_by(|a, b| a.1.cmp(&b.1));
    job.done.store(0, Relaxed);
    job.total.store(all.iter().filter_map(|a| a.2).sum::<u64>().max(1), Relaxed);
    let f = std::fs::File::create(to).map_err(|e| format!("Couldn't write there: {e}"))?;
    if kind == Kind::Seven {
        let mut z = sevenz_rust2::ArchiveWriter::new(f).map_err(words)?;
        for (p, n, size) in &all {
            let e = sevenz_rust2::ArchiveEntry::from_path(p, n.clone());
            match size {
                Some(_) => z.push_archive_entry(e, Some(Count(std::fs::File::open(p).map_err(words)?, job))).map_err(words)?,
                None => z.push_archive_entry::<std::fs::File>(e, None).map_err(words)?,
            };
        }
        return z.finish().map(drop).map_err(words);
    }
    fn fill<W: Write>(w: W, all: &[(PathBuf, String, Option<u64>)], job: &Job) -> Result<W, String> {
        let mut t = tar::Builder::new(w);
        for (p, n, size) in all {
            let m = std::fs::metadata(p).map_err(words)?;
            let mut h = tar::Header::new_gnu();
            h.set_metadata(&m);
            h.set_size(size.unwrap_or(0));
            match size {
                Some(s) => t.append_data(&mut h, n, Count(std::fs::File::open(p).map_err(words)?.take(*s), job)).map_err(words)?,
                None => t.append_data(&mut h, format!("{n}/"), io::empty()).map_err(words)?,
            }
        }
        t.into_inner().map_err(words)
    }
    let w = io::BufWriter::with_capacity(1 << 20, f);
    match kind {
        Kind::Gz => fill(flate2::write::GzEncoder::new(w, flate2::Compression::new(6)), &all, job)?.finish().map_err(words)?.flush(),
        Kind::Bz2 => fill(bzip2::write::BzEncoder::new(w, bzip2::Compression::new(9)), &all, job)?.finish().map_err(words)?.flush(),
        Kind::Xz => fill(lzma_rust2::XzWriter::new(w, lzma_rust2::XzOptions::with_preset(5)).map_err(words)?, &all, job)?.finish().map_err(words)?.flush(),
        _ => fill(w, &all, job)?.flush(),
    }
    .map_err(words)
}
/// Waits for a program, and ends it when somebody presses stop.
pub(crate) fn run(mut c: std::process::Command, job: &Job) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    let mut k = c.spawn().map_err(|_| "The converter that belongs to the system isn't there.".to_string())?;
    loop {
        if let Some(s) = k.try_wait().map_err(words)? {
            return Ok(s.success());
        }
        if job.stop.load(Relaxed) {
            let _ = k.kill();
            let _ = k.wait();
            return Err("Stopped".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(60))
    }
}

pub(crate) fn start(job: Arc<Job>, f: impl FnOnce(&Job) -> Result<PathBuf, String> + Send + 'static) {
    JOBS.lock().unwrap().push(job.clone());
    std::thread::spawn(move || {
        let r = f(&job);
        *job.end.lock().unwrap() = Some(r)
    });
}
/// What was unpacked goes to the Trash.
pub static BIN: AtomicBool = AtomicBool::new(false);
/// Unpacks next to the archive without showing anything.
pub fn quiet(p: &Path) -> Result<PathBuf, String> {
    extract(p, p.parent().ok_or("It has no folder.")?, &Job::new(String::new()))
}
/// Unpacks in the background, next to the archive unless told otherwise.
pub fn open(p: &str, dir: Option<String>) {
    let p = PathBuf::from(p);
    let dir = dir.map(PathBuf::from).or_else(|| p.parent().map(|d| d.into())).unwrap_or_default();
    start(Job::new(format!("Extracting “{}”", p.file_name().unwrap_or_default().to_string_lossy())), move |j| {
        let to = extract(&p, &dir, j)?;
        if BIN.load(Relaxed) { crate::plat::trash(vec![p.to_string_lossy().into_owned()]) }
        Ok(to)
    })
}
/// Makes a ZIP next to the first of these.
pub fn make(l: Vec<String>) {
    let l: Vec<PathBuf> = l.into_iter().map(PathBuf::from).collect();
    let Some(a) = l.first().cloned() else { return };
    let dir = a.parent().unwrap_or(Path::new("")).to_path_buf();
    let name = if l.len() == 1 { a.file_name().unwrap_or_default().to_string_lossy().into_owned() } else { "Archive".into() };
    let to = free(&dir, &name, ".zip");
    start(Job::new(format!("Compressing “{name}”")), move |j| {
        // a dotted name while it grows, so nobody opens half an archive
        let part = to.with_extension("zip.part");
        compress(&l, &part, j).and_then(|_| std::fs::rename(&part, &to).map_err(words)).map(|_| to).inspect_err(|_| drop(std::fs::remove_file(&part)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ss-pack-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn tree(d: &Path) -> Vec<(String, Vec<u8>)> {
        let (mut l, mut todo) = (vec![], vec![d.to_path_buf()]);
        while let Some(p) = todo.pop() {
            for e in std::fs::read_dir(p).unwrap().flatten() {
                if e.path().is_dir() { todo.push(e.path()) } else { l.push((e.path().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(e.path()).unwrap())) }
            }
        }
        l.sort();
        l
    }
    fn job() -> Arc<Job> {
        Job::new(String::new())
    }
    #[test]
    fn what_goes_in_comes_out() {
        let d = scratch("round");
        let src = d.join("Holiday");
        std::fs::create_dir_all(src.join("a/b")).unwrap();
        std::fs::create_dir_all(src.join("empty")).unwrap();
        for i in 0..300u32 {
            std::fs::write(src.join(format!("a/{i}.txt")), format!("line {i}\n").repeat(i as usize * 7)).unwrap()
        }
        std::fs::write(src.join("a/b/über.bin"), (0..3_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect::<Vec<_>>()).unwrap();
        let z = d.join("Holiday.zip");
        let j = job();
        compress(&[src.clone()], &z, &j).unwrap();
        assert!(j.part() > 0.999);
        let j = job();
        let out = extract(&z, &d, &j).unwrap();
        assert_eq!(out, d.join("Holiday 2"));
        assert!(j.part() > 0.999 && tree(&src) == tree(&out) && out.join("empty").is_dir());
        assert!(!d.join("Holiday.extracting").exists());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn several_things_get_a_folder_and_one_does_not() {
        let d = scratch("shape");
        let mk = |n: &str, l: &[(&str, &str)]| {
            let mut z = zip::ZipWriter::new(std::fs::File::create(d.join(n)).unwrap());
            for (a, b) in l {
                z.start_file(*a, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(b.as_bytes()).unwrap()
            }
            z.finish().unwrap();
        };
        mk("two.zip", &[("a.txt", "1"), ("b.txt", "2")]);
        mk("one.zip", &[("a.txt", "1")]);
        assert_eq!(extract(&d.join("two.zip"), &d, &job()).unwrap(), d.join("two"));
        assert_eq!(extract(&d.join("one.zip"), &d, &job()).unwrap(), d.join("a.txt"));
        assert_eq!(extract(&d.join("one.zip"), &d, &job()).unwrap(), d.join("a 2.txt"));
        for bad in ["../evil.txt", "/etc/evil.txt", "C:/evil.txt", "a/../../evil.txt", "ok/CON.txt", "file.txt:hidden", "..\\evil.txt"] {
            mk("bad.zip", &[("fine.txt", "1"), (bad, "x")]);
            assert!(extract(&d.join("bad.zip"), &d, &job()).is_err(), "{bad}");
            assert!(!d.parent().unwrap().join("evil.txt").exists() && !d.join("bad").exists() && !d.join("bad.extracting").exists());
        }
        std::fs::write(d.join("junk.zip"), b"PK nothing").unwrap();
        assert!(extract(&d.join("junk.zip"), &d, &job()).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn endings() {
        assert_eq!([stem("a.tar.gz"), stem("My Files.ZIP"), stem("a.b.7z"), stem("x.gz"), stem("a.txt"), stem(".zip")], [Some("a"), Some("My Files"), Some("a.b"), Some("x"), None, None]);
    }
    #[test]
    fn stopping_leaves_nothing() {
        let d = scratch("stop");
        std::fs::write(d.join("a.bin"), vec![7u8; 5_000_000]).unwrap();
        compress(&[d.join("a.bin")], &d.join("a.zip"), &job()).unwrap();
        let j = job();
        j.stop.store(true, Relaxed);
        assert_eq!(extract(&d.join("a.zip"), &d, &j).unwrap_err(), "Stopped");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(d);
    }
    /// SS_ARCHIVES: a folder with archives made by other programs, each holding the folder next to it named `same`.
    #[test]
    fn archives_from_elsewhere() {
        let Some(d) = std::env::var_os("SS_ARCHIVES").map(PathBuf::from) else { return };
        let want = tree(&d.join("same"));
        for e in std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.path().is_file()) {
            let o = scratch("else");
            let t = std::time::Instant::now();
            let r = extract(&e.path(), &o, &job());
            let ok = r.as_ref().map_or(false, |p| tree(p) == want);
            println!("{} {:?} {:?} {}", if ok { "GOOD" } else { "BAD" }, e.file_name(), t.elapsed(), r.err().unwrap_or_default());
            let _ = std::fs::remove_dir_all(o);
        }
    }
}
