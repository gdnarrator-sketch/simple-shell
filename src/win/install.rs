//! What the downloaded program does first: it puts SimpleOS in its place, with shortcuts, and opens it there.
use super::shellio::{com, hs, known};
use super::surface::Surface;
use super::{hw, Ev, EVS};
use crate::config::{Config, Mode};
use crate::gfx::Backdrop;
use crate::icons::IconStore;
use crate::theme::Theme;
use crate::ui::{Cx, Key, Ui};
use crate::update::{pretty, VERSION};
use crate::views::install::{Act, Install, Step, SIZE};
use crate::views::window::M;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Res<T> = std::result::Result<T, String>;
const EXE: &str = "simple-shell.exe";
/// Where it lives: in the account's own programs, which needs no administrator and lets it update itself.
fn home() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Simple Shell")
}
fn links() -> [Option<PathBuf>; 2] {
    let menu = std::env::var("APPDATA").ok().map(|d| PathBuf::from(d).join("Microsoft\\Windows\\Start Menu\\Programs\\SimpleOS.lnk"));
    [menu, known("Desktop").map(|d| PathBuf::from(d).join("SimpleOS.lnk"))]
}
fn link(at: &Path, exe: &Path) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&hs(&exe.to_string_lossy()))?;
        l.SetWorkingDirectory(&hs(&exe.parent().unwrap_or(exe).to_string_lossy()))?;
        l.SetDescription(w!("Gives your desktop another look"))?;
        l.cast::<IPersistFile>()?.Save(&hs(&at.to_string_lossy()), true)
    }
}
/// The Start menu entry, and the shortcut on the desktop if it is wanted.
fn shortcuts(exe: &Path, desktop: bool) {
    let [menu, desk] = links();
    for p in menu.into_iter().chain(desk.filter(|_| desktop)) {
        let _ = link(&p, exe);
    }
    renamed()
}
/// The shortcuts from before the new name. Where one was, the new one takes its place.
fn old() -> [Option<PathBuf>; 2] {
    links().map(|p| p.map(|p| p.with_file_name("Simple Shell.lnk")))
}
pub fn renamed() {
    let Ok(me) = std::env::current_exe() else { return };
    for (o, n) in old().into_iter().zip(links()) {
        if let (Some(o), Some(n)) = (o, n) {
            if o.exists() && (n.exists() || link(&n, &me).is_ok()) { let _ = std::fs::remove_file(o); }
        }
    }
}
/// Once, for people who had it before there was a setup: a shortcut to wherever it is.
pub fn once() {
    let mark = crate::config::dir().join("shortcut");
    if mark.exists() {
        return;
    }
    let _ = std::fs::write(&mark, "");
    let there = links()[0].as_ref().is_some_and(|m| m.exists());
    if let (false, Ok(me)) = (there, std::env::current_exe()) {
        shortcuts(&me, true)
    }
}
/// The shortcuts go along with everything else when it is uninstalled.
pub fn forget() {
    for p in links().into_iter().chain(old()).flatten() {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(crate::config::dir().join("shortcut"));
}
/// Whether this copy was started to be installed: it is called setup, or nobody has used it here yet.
pub fn due() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    if me.parent().is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&home().to_string_lossy())) || std::env::args().len() > 1 {
        return false;
    }
    me.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")) || !Config::load().setup_done
}
/// Our own programs that are running, the one that watches over the others first.
fn running() -> Vec<u32> {
    let mut v = vec![];
    unsafe {
        let me = GetCurrentProcessId();
        let mut shell = 0;
        if let Ok(h) = FindWindowW(w!("SimpleShell.catch"), None) {
            GetWindowThreadProcessId(h, Some(&mut shell));
        }
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut all = vec![];
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(260)]).to_lowercase();
            all.push((e.th32ProcessID, e.th32ParentProcessID, n));
            ok = Process32NextW(s, &mut e).is_ok()
        }
        let _ = CloseHandle(s);
        // the watcher is the shell's parent, whatever its file is called
        let up = all.iter().find(|p| p.0 == shell && shell != 0).map(|p| (p.1, p.2.clone()));
        if let Some((up, n)) = up {
            if all.iter().any(|p| p.0 == up && p.2 == n) && up != me {
                v.push(up)
            }
            v.push(shell)
        }
        v.extend(all.iter().filter(|p| p.2 == EXE && p.0 != me && !v.contains(&p.0)).map(|p| p.0).collect::<Vec<_>>());
    }
    v
}
fn end(ids: &[u32]) {
    for id in ids {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, *id) else { continue };
            let _ = TerminateProcess(h, 0);
            WaitForSingleObject(h, 4000);
            let _ = CloseHandle(h);
        }
    }
}
fn install(desktop: bool, say: &dyn Fn(f32, &str)) -> Res<PathBuf> {
    com();
    let e = |t: &str| { let t = t.to_string(); move |e: std::io::Error| format!("{t} {e}") };
    let me = std::env::current_exe().map_err(e("This file can't be read."))?;
    say(0.12, "Reading");
    let b = std::fs::read(&me).map_err(e("This file can't be read."))?;
    let to = home();
    std::fs::create_dir_all(&to).map_err(e("Its folder can't be made."))?;
    let (exe, new, old) = (to.join(EXE), to.join("simple-shell.new.exe"), to.join("simple-shell.old.exe"));
    say(0.35, "Copying");
    std::fs::write(&new, &b).map_err(e("There may be no room left, or another program doesn't allow it."))?;
    let r = running();
    if !r.is_empty() {
        say(0.6, "Closing the version that is open");
        end(&r)
    }
    say(0.75, "Putting it in its place");
    let _ = std::fs::remove_file(&old);
    if exe.exists() {
        std::fs::rename(&exe, &old).map_err(e("The version that is there can't be replaced."))?
    }
    if let Err(x) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("It can't be put in its place. {x}"));
    }
    say(0.9, "Making the shortcut");
    shortcuts(&exe, desktop);
    let _ = std::fs::write(crate::config::dir().join("shortcut"), "");
    say(1., "Opening SimpleOS");
    Ok(exe)
}
/// Without the window, for tests and administrators: `--install`, with `--no-shortcut` if none is wanted.
pub fn quiet() -> i32 {
    match install(!std::env::args().any(|a| a == "--no-shortcut"), &|_, t| println!("{t}")) {
        Ok(p) => {
            println!("{}", p.display());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
/// The version that is installed now, as its file says.
fn have() -> Option<String> {
    let p = home().join(EXE);
    p.exists().then(|| {
        let v = super::sysinfo::reg_str(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SimpleShell", "DisplayVersion").unwrap_or_default();
        if v.is_empty() { "an older one".into() } else { v }
    })
}
/// Shows the window. True if the shell should be opened from here, without installing.
pub fn show() -> bool {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    com();
    super::classes();
    let mut cfg = Config::default();
    if super::sysinfo::reg_dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0) {
        cfg.mode = Mode::Dark
    } else {
        cfg.mode = Mode::Light
    }
    let th = Theme::new(&cfg);
    let (sw, sh, s) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), GetDpiForSystem() as f32 / 96.) };
    let (w, h) = (SIZE.0 + 2. * M, SIZE.1 + 2. * M);
    let (pw, ph) = ((w * s) as i32, (h * s) as i32);
    let Ok(mut p) = Surface::new(w!("SimpleShell.panel"), "SimpleOS Setup", (sw - pw) / 2, (sh - ph) / 2, pw, ph, s, WS_EX_APPWINDOW, false) else { return true };
    let wall = Backdrop::scaled(&std::sync::Arc::new(crate::wallpaper::render(cfg.look, th.dark, 160, 100)), 0., 0., 8., 8.);
    let id = unsafe { GetCurrentThreadId() };
    let mut cx = Cx { cfg, th, sys: Default::default(), cmds: vec![], icons: IconStore::new(move || unsafe { let _ = PostThreadMessageW(id, WM_APP, WPARAM(0), LPARAM(0)); }), wall: wall.clone(), walls: Default::default(), screen: (sw as f32 / s, sh as f32 / s), scale: s, picture: None, runner: None, mods: Default::default() };
    let mut v = Install { step: Step::Ask, desktop: true, have: have().map(|h| h.to_string()).filter(|h| h != &pretty(VERSION).to_string()) };
    let (tx, rx) = mpsc::channel::<Res<(f32, String, Option<PathBuf>)>>();
    let mut last = Instant::now();
    let mut opened = None::<(Instant, PathBuf)>;
    p.i.focused = true;
    p.dirty = true;
    loop {
        let busy = p.dirty || p.m.animating;
        let mut m = MSG::default();
        unsafe {
            if !busy {
                MsgWaitForMultipleObjectsEx(None, 250, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return false;
                }
                if m.message == WM_APP {
                    p.dirty = true
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        for Ev { h, msg, w, l } in EVS.with(|e| std::mem::take(&mut *e.borrow_mut())) {
            if h != p.hwnd.0 as isize {
                continue;
            }
            let i = &mut p.i;
            let at = ((l & 0xffff) as i16 as f32 / s, ((l >> 16) & 0xffff) as i16 as f32 / s);
            match msg {
                WM_MOUSEMOVE => (i.mouse, i.inside) = (at, true),
                WM_MOUSELEAVE => i.inside = false,
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => (i.mouse, i.inside, i.pressed, i.down) = (at, true, true, true),
                WM_LBUTTONUP => (i.mouse, i.released, i.down) = (at, true, false),
                WM_ACTIVATE => i.focused = w & 0xffff != 0,
                WM_KEYDOWN if w == VK_RETURN.0 as usize => i.keys.push(Key::Enter),
                WM_KEYDOWN if w == VK_ESCAPE.0 as usize => i.keys.push(Key::Esc),
                WM_CLOSE if !matches!(v.step, Step::Busy(..)) => return false,
                _ => continue,
            }
            p.dirty = true
        }
        while let Ok(r) = rx.try_recv() {
            p.dirty = true;
            match r {
                Ok((k, t, None)) => v.step = Step::Busy(k, t),
                Ok((k, t, Some(e))) => {
                    v.step = Step::Busy(k, t);
                    opened = Some((Instant::now(), e))
                }
                Err(e) => v.step = Step::Failed(e),
            }
        }
        if let Some((t, e)) = &opened {
            if t.elapsed() > Duration::from_millis(500) {
                let _ = std::process::Command::new(e).current_dir(e.parent().unwrap_or(e)).spawn();
                return false;
            }
        }
        if !(p.dirty || p.m.animating) {
            continue;
        }
        let dt = last.elapsed().as_secs_f32().min(0.05);
        last = Instant::now();
        p.dirty = false;
        p.c.clear();
        p.c.screen = (p.x as f32, p.y as f32);
        let act = {
            let mut u = Ui::new(&mut p.c, &p.i, &mut p.m, &mut cx, dt, wall.clone());
            let a = v.draw(&mut u, w, h);
            u.finish();
            a
        };
        p.i.end();
        p.present();
        if !p.visible {
            p.visible = true;
            unsafe {
                let _ = ShowWindow(p.hwnd, SW_SHOW);
                let _ = SetForegroundWindow(p.hwnd);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
        match act {
            Some(Act::Close) => return false,
            Some(Act::Here) => return true,
            Some(Act::Drag) => unsafe {
                p.i.down = false;
                let _ = ReleaseCapture();
                // Windows moves it from here on
                SendMessageW(hw(p.hwnd.0 as isize), WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), None);
                let mut q = RECT::default();
                let _ = GetWindowRect(p.hwnd, &mut q);
                p.place(q.left, q.top, pw, ph);
                p.dirty = true
            },
            Some(Act::Install) => {
                v.step = Step::Busy(0.04, "Getting ready".into());
                p.dirty = true;
                let (tx, desktop) = (tx.clone(), v.desktop);
                std::thread::spawn(move || {
                    let wake = || unsafe { let _ = PostThreadMessageW(id, WM_APP, WPARAM(0), LPARAM(0)); };
                    let r = install(desktop, &|k, t| {
                        let _ = tx.send(Ok((k, t.into(), None)));
                        wake();
                        std::thread::sleep(Duration::from_millis(160))
                    });
                    let _ = tx.send(r.map(|e| (1., "Opening SimpleOS".into(), Some(e))));
                    wake()
                });
            }
            None => {}
        }
    }
}
