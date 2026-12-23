//! Stands in for the Windows taskbar. Apps that look for it find this window instead, so their
//! tray icons arrive here; every message is also passed on, so the real taskbar has them when it
//! comes back.
use super::{Tx, Upd};
use crate::sys::{TrayAct, TrayIcon};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Icon {
    owner: isize,
    uid: u32,
    guid: [u8; 16],
    call: u32,
    version: u32,
    shown: TrayIcon,
}
static LIST: Mutex<Vec<Icon>> = Mutex::new(vec![]);
static TX: OnceLock<Tx> = OnceLock::new();
static OURS: AtomicIsize = AtomicIsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Windows' own taskbar, never ours.
pub fn real() -> Option<HWND> {
    unsafe {
        let me = GetCurrentProcessId();
        let mut p = None;
        for _ in 0..8 {
            let h = FindWindowExW(None, p, w!("Shell_TrayWnd"), None).ok().filter(|h| !h.is_invalid())?;
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != me && super::apps::exe_of(pid).map_or(true, |e| !e.to_lowercase().ends_with("simple-shell.exe")) {
                return Some(h);
            }
            p = Some(h)
        }
        None
    }
}
/// What `Shell_NotifyIcon` sends: 32-bit handles, whatever the machine.
#[derive(Debug, PartialEq)]
pub struct Note {
    pub op: u32,
    pub owner: u32,
    pub uid: u32,
    pub flags: u32,
    pub call: u32,
    pub icon: u32,
    pub tip: String,
    pub state: u32,
    pub mask: u32,
    pub version: u32,
    pub info: String,
    pub title: String,
    pub guid: [u8; 16],
}
/// Reads one message, or None when it isn't a tray message.
pub fn parse(b: &[u8]) -> Option<Note> {
    let u = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let text = |o: usize, n: usize| {
        let v: Vec<u16> = (0..n).map_while(|i| b.get(o + i * 2..o + i * 2 + 2)).map(|x| u16::from_le_bytes([x[0], x[1]])).take_while(|c| *c != 0).collect();
        String::from_utf16_lossy(&v)
    };
    if u(0)? != 0x3475_3423 {
        return None;
    }
    let n = 8;
    let size = u(n)? as usize;
    // the oldest form stops after a 64-character tip
    let old = size < 280;
    let more = |o: usize| if old { 0 } else { u(n + o).unwrap_or(0) };
    Some(Note {
        op: u(4)?,
        owner: u(n + 4)?,
        uid: u(n + 8)?,
        flags: u(n + 12)?,
        call: u(n + 16)?,
        icon: u(n + 20)?,
        tip: text(n + 24, if old { 64 } else { 128 }),
        state: more(280),
        mask: more(284),
        version: more(800),
        info: if old { String::new() } else { text(n + 288, 256) },
        title: if old { String::new() } else { text(n + 804, 64) },
        guid: b.get(n + 936..n + 952).filter(|_| !old).map_or([0; 16], |g| g.try_into().unwrap()),
    })
}
fn picture(h: u32) -> Option<Arc<crate::gfx::Pixmap>> {
    if h == 0 {
        return None;
    }
    unsafe {
        let icon = HICON(h as i32 as isize as *mut _);
        let n = 32;
        // drawn over black and over white, which gives the transparency of old icons too
        let dc = GetDC(None);
        let mem = CreateCompatibleDC(Some(dc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(mem, bmp.into());
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, (n * n * 4) as usize);
        let mut draw = |v: u8| {
            px.fill(v);
            let ok = DrawIconEx(mem, 0, 0, icon, n, n, 0, None, DI_NORMAL).is_ok();
            let _ = GdiFlush();
            ok.then(|| px.to_vec())
        };
        let r = draw(0).zip(draw(255));
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        let (k, w) = r?;
        let mut p = crate::gfx::Pixmap::new(n as u32, n as u32)?;
        for ((o, k), w) in p.data_mut().chunks_exact_mut(4).zip(k.chunks_exact(4)).zip(w.chunks_exact(4)) {
            let a = (0..3).map(|i| 255 - (w[i] as i32 - k[i] as i32).clamp(0, 255)).max().unwrap() as u8;
            (o[0], o[1], o[2], o[3]) = (k[2].min(a), k[1].min(a), k[0].min(a), a)
        }
        p.data().iter().any(|b| *b != 0).then(|| Arc::new(p))
    }
}
fn publish() {
    if let Some(t) = TX.get() {
        t.send(Upd::Tray(LIST.lock().unwrap().iter().map(|i| i.shown.clone()).collect()))
    }
}
fn take(n: Note) {
    const MESSAGE: u32 = 1;
    const ICON: u32 = 2;
    const TIP: u32 = 4;
    const STATE: u32 = 8;
    const INFO: u32 = 0x10;
    const GUID: u32 = 0x20;
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let owner = n.owner as i32 as isize;
    let mut l = LIST.lock().unwrap();
    let named = n.flags & GUID != 0 && n.guid != [0; 16];
    let at = l.iter().position(|i| if named { i.guid == n.guid } else { i.owner == owner && i.uid == n.uid });
    let mut say = None;
    match n.op {
        0 | 1 => {
            let k = match at {
                Some(k) => k,
                None if n.op == 0 => {
                    l.push(Icon { owner, uid: n.uid, guid: if named { n.guid } else { [0; 16] }, call: 0, version: 0, shown: TrayIcon { id: NEXT.fetch_add(1, Relaxed), tip: String::new(), icon: None, hidden: false } });
                    l.len() - 1
                }
                None => return,
            };
            let i = &mut l[k];
            i.owner = owner;
            if n.flags & MESSAGE != 0 { i.call = n.call }
            if n.flags & ICON != 0 { i.shown.icon = picture(n.icon) }
            if n.flags & TIP != 0 { i.shown.tip = n.tip }
            if n.flags & STATE != 0 && n.mask & 1 != 0 { i.shown.hidden = n.state & 1 != 0 }
            if n.flags & INFO != 0 && !n.info.is_empty() { say = Some((i.shown.tip.clone(), n.title, n.info)) }
        }
        2 => if let Some(k) = at { l.remove(k); },
        4 => if let Some(k) = at { l[k].version = n.version },
        _ => return,
    }
    // apps that crash leave their icon behind
    l.retain(|i| unsafe { IsWindow(Some(HWND(i.owner as *mut _))).as_bool() });
    drop(l);
    publish();
    // with Explorer closed nobody else would show this
    if let (Some((app, title, body)), None, Some(t)) = (say, real(), TX.get()) {
        t.send(Upd::PlugDo(crate::plugins::Effect::Notify(app, title, body)))
    }
}
unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_COPYDATA && l.0 != 0 {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            let mut ok = 0;
            if c.dwData == 1 && !c.lpData.is_null() && c.cbData < 8192 {
                if let Some(n) = parse(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)) {
                    ok = 1;
                    take(n)
                }
            }
            // the real one hears everything too: it owns app bars, and gets the icons back later
            if let Some(t) = real() {
                let mut r = 0usize;
                if SendMessageTimeoutW(t, msg, w, l, SMTO_ABORTIFHUNG, 1500, Some(&mut r)).0 != 0 && c.dwData != 1 {
                    return LRESULT(r as isize);
                }
            }
            return LRESULT(ok);
        }
        match msg {
            WM_TIMER => {
                // found first means standing in front
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING);
                let gone = { let mut l = LIST.lock().unwrap(); let n = l.len(); l.retain(|i| IsWindow(Some(HWND(i.owner as *mut _))).as_bool()); n != l.len() };
                if gone {
                    publish()
                }
                LRESULT(0)
            }
            // "minimize everything" and the like, asked of the taskbar
            WM_COMMAND | WM_HOTKEY => {
                if let Some(t) = real() {
                    let _ = PostMessageW(Some(t), msg, w, l);
                }
                LRESULT(0)
            }
            WM_CLOSE => LRESULT(0),
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}
/// Takes the taskbar's place, and asks every app to put its icon there.
pub fn start(tx: Tx) {
    let _ = TX.set(tx);
    if ON.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| unsafe {
        THREAD.store(windows::Win32::System::Threading::GetCurrentThreadId(), Relaxed);
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let c = |n: PCWSTR, p: WNDPROC| {
            RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: p, hInstance: inst, lpszClassName: n, ..Default::default() });
        };
        c(w!("Shell_TrayWnd"), Some(wndproc));
        c(w!("TrayNotifyWnd"), Some(wndproc));
        if let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP | WS_CLIPCHILDREN, -32000, -32000, 1, 1, None, None, Some(inst), None) {
            // some programs check that the tray has this inside
            let _ = CreateWindowExW(WINDOW_EX_STYLE(0), w!("TrayNotifyWnd"), None, WS_CHILD, 0, 0, 1, 1, Some(h), None, Some(inst), None);
            OURS.store(h.0 as isize, Relaxed);
            // apps running as administrator must be able to reach us too
            let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
            SetTimer(Some(h), 1, 1500, None);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            again();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                if m.message == WM_APP + 7 {
                    let _ = DestroyWindow(h);
                    continue;
                }
                DispatchMessageW(&m);
            }
        }
        OURS.store(0, Relaxed);
        ON.store(false, SeqCst);
    });
}
/// Asks apps to send their icons anew.
fn again() {
    unsafe {
        let m = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = SendNotifyMessageW(HWND_BROADCAST, m, WPARAM(0), LPARAM(0));
    }
}
/// Whether ours is there to take icons.
pub fn there() -> bool {
    OURS.load(Relaxed) != 0
}
/// Steps aside for the real taskbar.
pub fn stop() {
    if OURS.load(Relaxed) == 0 {
        return;
    }
    unsafe {
        let _ = PostThreadMessageW(THREAD.load(Relaxed), WM_APP + 7, WPARAM(0), LPARAM(0));
    }
    for _ in 0..40 {
        if OURS.load(Relaxed) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15))
    }
    LIST.lock().unwrap().clear();
    publish()
}
/// Passes a click on to the app that owns the icon.
pub fn act(id: u32, a: TrayAct, at: (i32, i32)) {
    let l = LIST.lock().unwrap();
    let Some(i) = l.iter().find(|i| i.shown.id == id) else { return };
    let (h, call, uid, v4) = (HWND(i.owner as *mut _), i.call, i.uid, i.version >= 4);
    let v3 = i.version == 3;
    drop(l);
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // or its menu would open behind everything and never close
        let _ = AllowSetForegroundWindow(pid);
        let post = |m: u32| {
            let (w, l) = if v4 { (((at.1 as u32 & 0xffff) << 16 | (at.0 as u32 & 0xffff)) as usize, ((uid & 0xffff) << 16 | (m & 0xffff)) as isize) } else { (uid as usize, m as isize) };
            let _ = PostMessageW(Some(h), call, WPARAM(w), LPARAM(l));
        };
        match a {
            TrayAct::Click => {
                post(WM_LBUTTONDOWN);
                post(WM_LBUTTONUP);
                if v4 || v3 { post(WM_USER) } // NIN_SELECT
            }
            TrayAct::Double => {
                post(WM_LBUTTONDBLCLK);
                post(WM_LBUTTONUP)
            }
            TrayAct::Menu => {
                post(WM_RBUTTONDOWN);
                post(WM_RBUTTONUP);
                if v4 || v3 { post(WM_CONTEXTMENU) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn msg(op: u32, size: u32, flags: u32) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x34753423);
        put(4, op);
        for (i, v) in [size, 0x10203, 7, flags, 0x8001, 0].into_iter().enumerate() {
            put(8 + i * 4, v)
        }
        for (i, c) in "Mail: 3 new".encode_utf16().enumerate() {
            b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes())
        }
        b
    }
    #[test]
    fn reads_what_apps_send_the_taskbar() {
        let n = parse(&msg(0, 956, 7)).unwrap();
        assert_eq!((n.op, n.owner, n.uid, n.call, n.tip.as_str()), (0, 0x10203, 7, 0x8001, "Mail: 3 new"));
        assert!(parse(&msg(0, 152, 7)).unwrap().info.is_empty());
        // truncated or foreign messages are not ours to read
        assert!(parse(&msg(0, 956, 7)[..20]).is_none() && parse(&[1; 400]).is_none() && parse(&[]).is_none());
    }
}
