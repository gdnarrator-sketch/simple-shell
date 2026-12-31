//! A disk image as a disk: any place of it can be read, and only the pieces that are needed are unpacked.
use super::*;
use std::fs::File;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone, Copy)]
struct Run { to: u64, n: u64, kind: u32, off: u64, len: u64 }
pub struct Disk { f: File, runs: Vec<Run>, near: Vec<(u64, Rc<Vec<u8>>)>, pub len: u64 }
/// So much of what was unpacked is kept for the next look.
const KEEP: usize = 48 << 20;

impl Disk {
    pub fn open(p: &Path) -> Res<Disk> {
        let mut f = File::open(p).map_err(|e| format!("The disk image can't be read: {e}"))?;
        let size = f.metadata().map_err(odd)?.len();
        let mut k = [0u8; 512];
        let koly = size >= 512 && f.seek(SeekFrom::Start(size - 512)).is_ok() && f.read_exact(&mut k).is_ok() && k.starts_with(b"koly");
        if !koly {
            // a plain copy of a disk has nothing around it
            let mut h = [0u8; 8];
            let _ = f.seek(SeekFrom::Start(0)).and_then(|_| f.read_exact(&mut h));
            if h.starts_with(b"encrcdsa") || h.starts_with(b"cdsaencr") { return Err("This disk image is locked with a password. SimpleOS can't open those yet.".into()) }
            return Ok(Disk { f, runs: vec![Run { to: 0, n: size, kind: 1, off: 0, len: size }], near: vec![], len: size })
        }
        let (fork, at, len) = (b64(&k, 24)?, b64(&k, 216)?, b64(&k, 224)?);
        if len == 0 || len > PIECE || at.checked_add(len).is_none_or(|e| e > size) { return Err(odd(())) }
        let mut x = vec![0; len as usize];
        f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut x)).map_err(odd)?;
        let mut runs = vec![];
        let mut end = 0;
        for m in pieces(&x)? {
            let (first, base) = (b64(&m, 8)?, b64(&m, 24)?);
            for i in 0..b32(&m, 200)? as usize {
                let c = 204 + i * 40;
                let (kind, sec, count, off, clen) = (b32(&m, c)?, b64(&m, c + 8)?, b64(&m, c + 16)?, b64(&m, c + 24)?, b64(&m, c + 32)?);
                if matches!(kind, 0x7fff_fffe | 0xffff_ffff) || count == 0 { continue }
                let to = first.checked_add(sec).and_then(|s| s.checked_mul(512)).ok_or_else(|| odd(()))?;
                let n = count.checked_mul(512).ok_or_else(|| odd(()))?;
                end = end.max(to.checked_add(n).ok_or_else(|| odd(()))?);
                if matches!(kind, 0 | 2) { continue }
                let off = fork.checked_add(base).and_then(|b| b.checked_add(off)).ok_or_else(|| odd(()))?;
                if kind != 1 && (n > PIECE || clen > PIECE) || off.checked_add(clen).is_none_or(|e| e > size) || kind == 1 && clen < n { return Err(odd(())) }
                runs.push(Run { to, n, kind, off, len: clen })
            }
        }
        runs.sort_by_key(|r| r.to);
        Ok(Disk { f, runs, near: vec![], len: end })
    }
    /// Fills `b` with what lies at that place. Where nothing was written there are zeros.
    pub fn read(&mut self, at: u64, b: &mut [u8]) -> Res<()> {
        let end = at.checked_add(b.len() as u64).filter(|e| *e <= self.len).ok_or_else(|| odd(()))?;
        b.fill(0);
        let mut i = self.runs.partition_point(|r| r.to + r.n <= at);
        while let Some(r) = self.runs.get(i).copied().filter(|r| r.to < end) {
            let (a, z) = (at.max(r.to), end.min(r.to + r.n));
            let to = &mut b[(a - at) as usize..(z - at) as usize];
            if r.kind == 1 { self.f.seek(SeekFrom::Start(r.off + a - r.to)).and_then(|_| self.f.read_exact(to)).map_err(odd)? } else {
                let p = self.piece(r)?;
                to.copy_from_slice(&p[(a - r.to) as usize..(z - r.to) as usize])
            }
            i += 1
        }
        Ok(())
    }
    pub fn take(&mut self, at: u64, n: usize) -> Res<Vec<u8>> {
        if n as u64 > PIECE { return Err(odd(())) }
        let mut b = vec![0; n];
        self.read(at, &mut b)?;
        Ok(b)
    }
    fn piece(&mut self, r: Run) -> Res<Rc<Vec<u8>>> {
        if let Some(i) = self.near.iter().position(|p| p.0 == r.to) {
            let p = self.near.remove(i);
            self.near.push(p.clone());
            return Ok(p.1)
        }
        let mut s = vec![0; r.len as usize];
        self.f.seek(SeekFrom::Start(r.off)).and_then(|_| self.f.read_exact(&mut s)).map_err(odd)?;
        let v = Rc::new(squeezed(r.kind, &s, r.n)?);
        while !self.near.is_empty() && self.near.iter().map(|p| p.1.len()).sum::<usize>() + v.len() > KEEP { self.near.remove(0); }
        self.near.push((r.to, v.clone()));
        Ok(v)
    }
    /// Where a disk with files on it may begin: the parts of the whole, and the whole itself.
    pub fn parts(&mut self) -> Vec<u64> {
        let mut v = vec![0];
        if let Ok(h) = self.take(512, 512) {
            if h.starts_with(b"EFI PART") {
                let (at, n, z) = (le64(&h, 72).unwrap_or(2), le32(&h, 80).unwrap_or(0).min(128), le32(&h, 84).unwrap_or(128).clamp(128, 1024));
                for i in 0..n as u64 {
                    let Some(e) = at.checked_mul(512).and_then(|a| a.checked_add(i * z as u64)).and_then(|a| self.take(a, 128).ok()) else { break };
                    if e[..16].iter().any(|b| *b != 0) { if let Some(s) = le64(&e, 32).ok().and_then(|s| s.checked_mul(512)) { v.push(s) } }
                }
            }
        }
        for z in [512u64, 2048] {
            for i in 1..64 {
                let Ok(e) = self.take(i * z, 48) else { break };
                if !e.starts_with(b"PM") { break }
                if let Ok(s) = b32(&e, 8) { v.push(s as u64 * z) }
            }
        }
        v.dedup();
        v
    }
}
