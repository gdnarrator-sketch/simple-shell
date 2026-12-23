//! A console without a window: Windows runs the program and hands over what it writes.
use crate::win::shellio::hs;
use std::io::{Read, Write};
use std::os::windows::io::FromRawHandle;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Console::*;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::*;

pub struct Pty {
    con: HPCON,
    input: std::fs::File,
    process: HANDLE,
}
// SAFETY: the handles belong to this value alone, and Windows lets any thread use them
unsafe impl Send for Pty {}
/// The command lines on offer: name and program.
pub fn shells() -> Vec<(String, String)> {
    let win = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    let pf = std::env::var("ProgramFiles").unwrap_or("C:\\Program Files".into());
    let mut l = vec![];
    for (n, p) in [("PowerShell 7", format!("{pf}\\PowerShell\\7\\pwsh.exe")), ("PowerShell", format!("{win}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")), ("Command Prompt", format!("{win}\\System32\\cmd.exe")), ("Linux (WSL)", format!("{win}\\System32\\wsl.exe")), ("Git Bash", format!("{pf}\\Git\\bin\\bash.exe"))] {
        if std::path::Path::new(&p).exists() {
            l.push((n.to_string(), p))
        }
    }
    l
}
fn line(p: &str) -> String {
    if p.ends_with("powershell.exe") || p.ends_with("pwsh.exe") {
        format!("\"{p}\" -NoLogo")
    } else if p.ends_with("bash.exe") {
        format!("\"{p}\" -i -l")
    } else {
        format!("\"{p}\"")
    }
}
impl Pty {
    /// `out` gets what the program writes, and nothing once it has ended.
    pub fn open(program: &str, dir: &str, w: u16, h: u16, mut out: impl FnMut(&[u8]) + Send + 'static) -> std::result::Result<Pty, String> {
        let fail = |e: Error| format!("The command line couldn't start: {}", e.message());
        unsafe {
            let (mut inr, mut inw, mut outr, mut outw) = Default::default();
            CreatePipe(&mut inr, &mut inw, None, 0).map_err(fail)?;
            CreatePipe(&mut outr, &mut outw, None, 0).map_err(fail)?;
            let con = CreatePseudoConsole(COORD { X: w as i16, Y: h as i16 }, inr, outw, 0);
            // the console keeps its own copies
            let _ = CloseHandle(inr);
            let _ = CloseHandle(outw);
            let con = con.map_err(fail)?;
            let mut n = 0;
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut n);
            let mut room = vec![0u8; n];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr() as *mut _);
            InitializeProcThreadAttributeList(Some(list), 1, None, &mut n).map_err(fail)?;
            UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, Some(con.0 as *const _), std::mem::size_of::<HPCON>(), None, None).map_err(fail)?;
            let mut si = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
            si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            // otherwise a program could write to whatever started the shell
            si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            let mut pi = PROCESS_INFORMATION::default();
            let mut cmd: Vec<u16> = line(program).encode_utf16().chain([0]).collect();
            let d = hs(dir);
            let at = if std::path::Path::new(dir).is_dir() { PCWSTR(d.as_ptr()) } else { PCWSTR::null() };
            let r = CreateProcessW(None, Some(PWSTR(cmd.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT, None, at, &si.StartupInfo, &mut pi);
            DeleteProcThreadAttributeList(list);
            if let Err(e) = r {
                ClosePseudoConsole(con);
                return Err(fail(e));
            }
            let _ = CloseHandle(pi.hThread);
            let mut f = std::fs::File::from_raw_handle(outr.0);
            std::thread::spawn(move || {
                let mut b = vec![0u8; 32 << 10];
                while let Ok(n) = f.read(&mut b) {
                    if n == 0 {
                        break;
                    }
                    out(&b[..n])
                }
                out(&[])
            });
            Ok(Pty { con, input: std::fs::File::from_raw_handle(inw.0), process: pi.hProcess })
        }
    }
    pub fn write(&mut self, b: &[u8]) {
        let _ = self.input.write_all(b);
    }
    pub fn resize(&self, w: u16, h: u16) {
        unsafe {
            let _ = ResizePseudoConsole(self.con, COORD { X: w as i16, Y: h as i16 });
        }
    }
    pub fn ended(&self) -> bool {
        unsafe { WaitForSingleObject(self.process, 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Pty {
    fn drop(&mut self) {
        // closing waits until the last words are read, so it happens elsewhere
        let (c, p) = (self.con.0, self.process.0 as isize);
        std::thread::spawn(move || unsafe {
            ClosePseudoConsole(HPCON(c));
            let _ = CloseHandle(HANDLE(p as *mut _));
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_command_line_answers() {
        if std::env::var_os("SS_WINE").is_some() {
            return; // its command line stays silent in there
        }
        let s = std::env::var("ComSpec").unwrap_or("C:\\Windows\\System32\\cmd.exe".into());
        let (t, got) = std::sync::mpsc::channel::<Vec<u8>>();
        let mut p = Pty::open(&s, "C:\\", 90, 30, move |b| drop(t.send(b.to_vec()))).unwrap();
        p.write(b"echo wor^ks-%OS%\r");
        let mut all = String::new();
        let t0 = std::time::Instant::now();
        while !all.contains("works-Windows") {
            if let Ok(b) = got.recv_timeout(std::time::Duration::from_millis(300)) {
                all += &String::from_utf8_lossy(&b)
            }
            assert!(t0.elapsed().as_secs() < 25, "it only said {all:?}");
        }
        p.resize(60, 20);
        assert!(!p.ended());
        p.write(b"exit\r");
        while !p.ended() {
            assert!(t0.elapsed().as_secs() < 30);
            std::thread::sleep(std::time::Duration::from_millis(50))
        }
    }
}
