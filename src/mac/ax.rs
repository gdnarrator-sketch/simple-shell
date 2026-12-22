//! Other apps' windows and menus, through the Accessibility permission.
use super::ffi::*;
use crate::sys::{Cmd, Item};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::c_void;
use std::sync::Mutex;

/// An owned reference to something in another app.
pub struct El(Ref);
unsafe impl Send for El {}
impl Drop for El {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}
impl Clone for El {
    fn clone(&self) -> El {
        El(unsafe { CFRetain(self.0) })
    }
}
/// Whether macOS lets us, asking the person when `ask`.
pub fn trusted(ask: bool) -> bool {
    unsafe {
        let d: Obj = msg_send![class!(NSDictionary), dictionaryWithObject: &*yes(ask), forKey: &*ns("AXTrustedCheckOptionPrompt")];
        AXIsProcessTrustedWithOptions(Retained::as_ptr(&d) as Id)
    }
}
fn yes(b: bool) -> Obj {
    unsafe { msg_send![class!(NSNumber), numberWithBool: b] }
}
fn p(o: &Obj) -> Id {
    Retained::as_ptr(o) as Id
}
impl El {
    pub fn app(pid: i32) -> El {
        unsafe {
            let e = AXUIElementCreateApplication(pid);
            // a hung app must not hang us
            AXUIElementSetMessagingTimeout(e, 0.25);
            El(e)
        }
    }
    fn get(&self, a: &str) -> Option<El> {
        let mut v: Ref = std::ptr::null();
        let r = unsafe { AXUIElementCopyAttributeValue(self.0, p(&ns(a)), &mut v) };
        (r == 0 && !v.is_null()).then(|| El(v))
    }
    fn text(&self, a: &str) -> String {
        self.get(a).map_or(String::new(), |e| text(e.0 as Id))
    }
    fn flag(&self, a: &str) -> Option<bool> {
        self.get(a).map(|e| {
            let o = e.0 as Id;
            unsafe {
                let is: bool = msg_send![o, isKindOfClass: class!(NSNumber)];
                is && msg_send![o, boolValue]
            }
        })
    }
    fn list(&self, a: &str) -> Vec<El> {
        let Some(v) = self.get(a) else { return vec![] };
        let o = v.0 as Id;
        let is: bool = unsafe { msg_send![o, isKindOfClass: class!(NSArray)] };
        if !is {
            return vec![];
        }
        each(o).into_iter().map(|x| El(unsafe { CFRetain(x as Ref) })).collect()
    }
    pub fn act(&self, a: &str) -> bool {
        unsafe { AXUIElementPerformAction(self.0, p(&ns(a))) == 0 }
    }
    pub fn set(&self, a: &str, b: bool) -> bool {
        unsafe { AXUIElementSetAttributeValue(self.0, p(&ns(a)), p(&yes(b)) as Ref) == 0 }
    }
    pub fn windows(&self) -> Vec<El> {
        self.list("AXWindows")
    }
    pub fn title(&self) -> String {
        self.text("AXTitle")
    }
    pub fn minimized(&self) -> bool {
        self.flag("AXMinimized").unwrap_or(false)
    }
    pub fn normal(&self) -> bool {
        self.text("AXSubrole") == "AXStandardWindow"
    }
    pub fn full(&self) -> bool {
        self.flag("AXFullScreen").unwrap_or(false)
    }
    /// Points from the main screen's top left.
    pub fn frame(&self) -> Option<Rc> {
        let (mut o, mut s) = (Pt::default(), Sz::default());
        let (a, b) = (self.get("AXPosition")?, self.get("AXSize")?);
        unsafe { (AXValueGetValue(a.0, 1, &mut o as *mut _ as *mut c_void) && AXValueGetValue(b.0, 2, &mut s as *mut _ as *mut c_void)).then_some(Rc { o, s }) }
    }
    pub fn place(&self, q: Rc) {
        unsafe {
            let size = AXValueCreate(2, &q.s as *const _ as *const c_void);
            let at = AXValueCreate(1, &q.o as *const _ as *const c_void);
            // size, move, size: some apps clamp the first one to the old position
            AXUIElementSetAttributeValue(self.0, p(&ns("AXSize")), size);
            AXUIElementSetAttributeValue(self.0, p(&ns("AXPosition")), at);
            AXUIElementSetAttributeValue(self.0, p(&ns("AXSize")), size);
            CFRelease(size);
            CFRelease(at);
        }
    }
    pub fn press(&self, button: &str) -> bool {
        self.get(button).map_or(false, |b| b.act("AXPress"))
    }
}
/// The window of an app that is at this place.
pub fn find(pid: i32, at: Rc, title: &str) -> Option<El> {
    let v = El::app(pid).windows();
    let near = |f: Rc| (f.o.x - at.o.x).abs() + (f.o.y - at.o.y).abs() + (f.s.w - at.s.w).abs() + (f.s.h - at.s.h).abs();
    v.into_iter().filter_map(|w| w.frame().map(|f| (near(f) + if !title.is_empty() && w.title() == title { 0. } else { 1. }, w))).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 40.).map(|x| x.1)
}

// ---------------------------------------------------------------- menus

static MENU: Mutex<Vec<El>> = Mutex::new(vec![]);
fn keys(e: &El) -> String {
    let c = e.text("AXMenuItemCmdChar");
    if c.is_empty() {
        return c;
    }
    let m = e.get("AXMenuItemCmdModifiers").map_or(0, |v| number(v.0 as Id) as u32);
    format!("{}{}{}{}{c}", if m & 4 != 0 { "⌃" } else { "" }, if m & 2 != 0 { "⌥" } else { "" }, if m & 1 != 0 { "⇧" } else { "" }, if m & 8 == 0 { "⌘" } else { "" })
}
fn read(menu: &El, pid: i32, deep: u32, keep: &mut Vec<El>) -> Vec<Item> {
    let mut v = vec![];
    for e in menu.list("AXChildren").into_iter().take(60) {
        if keep.len() > 700 {
            break;
        }
        let t = e.title();
        if t.is_empty() {
            if v.last().map_or(false, |i: &Item| !i.sep) {
                v.push(Item::sep())
            }
            continue;
        }
        let sub = if deep > 0 { e.list("AXChildren").first().map(|m| read(m, pid, deep - 1, keep)).unwrap_or_default() } else { vec![] };
        let off = e.flag("AXEnabled") == Some(false);
        let on = !e.text("AXMenuItemMarkChar").is_empty();
        let mut i = Item::new(&t, Cmd::MenuCommand(pid as isize, keep.len() as u32)).k(&keys(&e)).on(on).dis(off);
        if !sub.is_empty() {
            i.sub = sub;
            i.cmd = None
        }
        keep.push(e);
        v.push(i)
    }
    v
}
/// An app's own menus, without the Apple menu.
pub fn menus(pid: i32) -> Vec<Item> {
    let Some(b) = El::app(pid).get("AXMenuBar") else { return vec![] };
    let mut keep = vec![];
    let v = b
        .list("AXChildren")
        .into_iter()
        .skip(1)
        .take(14)
        .filter_map(|m| {
            let t = m.title();
            let items = m.list("AXChildren").first().map(|x| read(x, pid, 1, &mut keep)).unwrap_or_default();
            (!t.is_empty() && !items.is_empty()).then(|| Item::sub(&t, items))
        })
        .collect();
    *MENU.lock().unwrap() = keep;
    v
}
pub fn choose(n: u32) {
    let e = MENU.lock().unwrap().get(n as usize).cloned();
    if let Some(e) = e {
        std::thread::spawn(move || e.act("AXPress"));
    }
}
#[allow(dead_code)]
fn _t(_: &AnyObject) {}
