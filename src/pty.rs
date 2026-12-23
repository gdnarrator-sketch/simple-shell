//! A terminal's other end on Macs and other Unix systems.
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::process::CommandExt;

pub struct Pty {
    io: std::fs::File,
    child: std::process::Child,
}
pub fn shells() -> Vec<(String, String)> {
    let me = std::env::var("SHELL").unwrap_or("/bin/sh".into());
    let mut l = vec![(me.rsplit('/').next().unwrap_or("sh").to_string(), me.clone())];
    for p in ["/bin/zsh", "/bin/bash", "/bin/sh"] {
        if p != me && std::path::Path::new(p).exists() {
            l.push((p[5..].into(), p.into()))
        }
    }
    l
}
impl Pty {
    /// `out` gets what the program writes, and nothing once it has ended.
    pub fn open(program: &str, dir: &str, w: u16, h: u16, mut out: impl FnMut(&[u8]) + Send + 'static) -> Result<Pty, String> {
        let fail = |e: std::io::Error| format!("The command line couldn't start: {e}");
        let (mut a, mut b) = (0, 0);
        let mut size = libc::winsize { ws_row: h, ws_col: w, ws_xpixel: 0, ws_ypixel: 0 };
        // SAFETY: both ends are fresh and owned here
        let (io, end) = unsafe {
            if libc::openpty(&mut a, &mut b, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 {
                return Err(fail(std::io::Error::last_os_error()));
            }
            libc::fcntl(a, libc::F_SETFD, libc::FD_CLOEXEC);
            (std::fs::File::from_raw_fd(a), std::fs::File::from_raw_fd(b))
        };
        let mut c = std::process::Command::new(program);
        c.arg("-l").env("TERM", "xterm-256color").env("COLORTERM", "truecolor");
        if std::path::Path::new(dir).is_dir() {
            c.current_dir(dir);
        }
        c.stdin(end.try_clone().map_err(fail)?).stdout(end.try_clone().map_err(fail)?).stderr(end);
        // SAFETY: only calls that are allowed between fork and exec
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                Ok(())
            });
        }
        let child = c.spawn().map_err(fail)?;
        let mut r = io.try_clone().map_err(fail)?;
        std::thread::spawn(move || {
            let mut b = vec![0u8; 32 << 10];
            while let Ok(n) = r.read(&mut b) {
                if n == 0 {
                    break;
                }
                out(&b[..n])
            }
            out(&[])
        });
        Ok(Pty { io, child })
    }
    pub fn write(&mut self, b: &[u8]) {
        let _ = self.io.write_all(b);
    }
    pub fn resize(&self, w: u16, h: u16) {
        use std::os::fd::AsRawFd;
        let s = libc::winsize { ws_row: h, ws_col: w, ws_xpixel: 0, ws_ypixel: 0 };
        unsafe {
            libc::ioctl(self.io.as_raw_fd(), libc::TIOCSWINSZ as _, &s);
        }
    }
    pub fn ended(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
}
impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();

    }
}
