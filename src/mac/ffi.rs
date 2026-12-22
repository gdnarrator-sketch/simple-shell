//! The few system calls the Mac front end needs, and small helpers for talking to AppKit.
use crate::gfx::Pixmap;
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::{c_char, c_void, CStr, CString};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sz {
    pub w: f64,
    pub h: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rc {
    pub o: Pt,
    pub s: Sz,
}
unsafe impl Encode for Pt {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl Encode for Sz {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl Encode for Rc {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[Pt::ENCODING, Sz::ENCODING]);
}
pub fn rc(x: f64, y: f64, w: f64, h: f64) -> Rc {
    Rc { o: Pt { x, y }, s: Sz { w, h } }
}
pub type Id = *mut AnyObject;
pub type Obj = Retained<AnyObject>;
pub type Ref = *const c_void;

#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "Foundation", kind = "framework")]
extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub fn CFRelease(r: Ref);
    pub fn CFRetain(r: Ref) -> Ref;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    pub fn CGColorSpaceCreateWithName(n: Ref) -> Ref;
    pub static kCGColorSpaceSRGB: Ref;
    pub fn CGDataProviderCreateWithCFData(d: Ref) -> Ref;
    pub fn CGImageCreate(w: usize, h: usize, bpc: usize, bpp: usize, row: usize, cs: Ref, info: u32, p: Ref, dec: *const f64, interp: bool, intent: i32) -> Ref;
    pub fn CGBitmapContextCreate(d: *mut c_void, w: usize, h: usize, bpc: usize, row: usize, cs: Ref, info: u32) -> Ref;
    pub fn CGContextDrawImage(c: Ref, r: Rc, i: Ref);
    pub fn CGContextSetInterpolationQuality(c: Ref, q: i32);
    pub fn CGWindowListCopyWindowInfo(o: u32, rel: u32) -> Id;
    pub fn CGEventCreateKeyboardEvent(s: Ref, k: u16, down: bool) -> Ref;
    pub fn CGEventSetFlags(e: Ref, f: u64);
    pub fn CGEventPost(tap: u32, e: Ref);
}
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    pub fn AXIsProcessTrustedWithOptions(o: Id) -> bool;
    pub fn AXUIElementCreateApplication(pid: i32) -> Ref;
    pub fn AXUIElementCopyAttributeValue(e: Ref, a: Id, v: *mut Ref) -> i32;
    pub fn AXUIElementSetAttributeValue(e: Ref, a: Id, v: Ref) -> i32;
    pub fn AXUIElementPerformAction(e: Ref, a: Id) -> i32;
    pub fn AXUIElementSetMessagingTimeout(e: Ref, s: f32) -> i32;
    pub fn AXValueCreate(t: u32, p: *const c_void) -> Ref;
    pub fn AXValueGetValue(v: Ref, t: u32, p: *mut c_void) -> bool;
}
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    pub fn GetApplicationEventTarget() -> Ref;
    pub fn InstallEventHandler(t: Ref, h: extern "C" fn(Ref, Ref, *mut c_void) -> i32, n: usize, spec: *const [u32; 2], data: *mut c_void, out: *mut Ref) -> i32;
    pub fn RegisterEventHotKey(code: u32, mods: u32, id: u64, t: Ref, opt: u32, out: *mut Ref) -> i32;
    pub fn GetEventParameter(e: Ref, name: u32, ty: u32, got: *mut u32, size: usize, n: *mut usize, out: *mut c_void) -> i32;
}
#[repr(C)]
pub struct Prop(pub u32, pub u32, pub u32);
#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    pub fn AudioObjectGetPropertyData(id: u32, a: *const Prop, qn: u32, q: *const c_void, n: *mut u32, d: *mut c_void) -> i32;
    pub fn AudioObjectSetPropertyData(id: u32, a: *const Prop, qn: u32, q: *const c_void, n: u32, d: *const c_void) -> i32;
    pub fn AudioObjectGetPropertyDataSize(id: u32, a: *const Prop, qn: u32, q: *const c_void, n: *mut u32) -> i32;
}
#[link(name = "CoreWLAN", kind = "framework")]
extern "C" {}
extern "C" {
    pub fn mach_host_self() -> u32;
    pub fn host_statistics(h: u32, flavor: i32, out: *mut i32, n: *mut u32) -> i32;
    pub fn host_statistics64(h: u32, flavor: i32, out: *mut i32, n: *mut u32) -> i32;
}

/// Four letters as the number Apple's older interfaces use.
pub const fn four(s: &[u8; 4]) -> u32 {
    (s[0] as u32) << 24 | (s[1] as u32) << 16 | (s[2] as u32) << 8 | s[3] as u32
}
pub fn ns(s: &str) -> Obj {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    unsafe {
        let o: Option<Obj> = msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()];
        o.unwrap_or_else(|| msg_send![class!(NSString), string])
    }
}
pub fn text(o: Id) -> String {
    if o.is_null() {
        return String::new();
    }
    unsafe {
        let is: bool = msg_send![o, isKindOfClass: class!(NSString)];
        if !is {
            return String::new();
        }
        let p: *const c_char = msg_send![o, UTF8String];
        if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
    }
}
/// A file address from a path.
pub fn url(p: &str) -> Obj {
    unsafe { msg_send![class!(NSURL), fileURLWithPath: &*ns(p)] }
}
pub fn each(a: Id) -> Vec<Id> {
    if a.is_null() {
        return vec![];
    }
    unsafe {
        let n: usize = msg_send![a, count];
        (0..n).map(|i| msg_send![a, objectAtIndex: i]).collect()
    }
}
pub fn get(d: Id, k: &str) -> Id {
    if d.is_null() { std::ptr::null_mut() } else { unsafe { msg_send![d, objectForKey: &*ns(k)] } }
}
pub fn number(o: Id) -> f64 {
    if o.is_null() { 0. } else { unsafe { msg_send![o, doubleValue] } }
}
const RGBA: u32 = 1; // premultiplied, alpha last
pub fn srgb() -> Ref {
    struct S(Ref);
    unsafe impl Send for S {}
    unsafe impl Sync for S {}
    static C: std::sync::OnceLock<S> = std::sync::OnceLock::new();
    C.get_or_init(|| S(unsafe { CGColorSpaceCreateWithName(kCGColorSpaceSRGB) })).0
}
/// A Core Graphics copy of a picture. The caller releases it.
pub fn image(p: &Pixmap) -> Ref {
    unsafe {
        let d: Obj = msg_send![class!(NSData), dataWithBytes: p.data().as_ptr() as *const c_void, length: p.data().len()];
        let pr = CGDataProviderCreateWithCFData(Retained::as_ptr(&d) as Ref);
        let i = CGImageCreate(p.width() as usize, p.height() as usize, 8, 32, p.width() as usize * 4, srgb(), RGBA, pr, std::ptr::null(), true, 0);
        CFRelease(pr);
        i
    }
}
/// Draws an NSImage into a square picture.
pub fn picture(img: Id, px: u32) -> Option<Pixmap> {
    if img.is_null() {
        return None;
    }
    unsafe {
        let mut q = rc(0., 0., px as f64, px as f64);
        let cg: Ref = {
            let p: Id = msg_send![img, CGImageForProposedRect: &mut q as *mut Rc as *mut c_void, context: std::ptr::null_mut::<AnyObject>(), hints: std::ptr::null_mut::<AnyObject>()];
            p as Ref
        };
        if cg.is_null() {
            return None;
        }
        let mut p = Pixmap::new(px, px)?;
        let c = CGBitmapContextCreate(p.data_mut().as_mut_ptr() as *mut c_void, px as usize, px as usize, 8, px as usize * 4, srgb(), RGBA);
        if c.is_null() {
            return None;
        }
        CGContextSetInterpolationQuality(c, 3);
        CGContextDrawImage(c, rc(0., 0., px as f64, px as f64), cg);
        CFRelease(c);
        Some(p)
    }
}
/// Runs a program and returns what it printed. Arguments never pass through a shell.
pub fn run(p: &str, a: &[&str]) -> Option<String> {
    let o = std::process::Command::new(p).args(a).stdin(std::process::Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
pub fn script(s: &str) -> Option<String> {
    run("/usr/bin/osascript", &["-e", s])
}
pub fn class_app() -> Obj {
    unsafe { msg_send![class!(NSApplication), sharedApplication] }
}
