//! Borderless windows that show a canvas, and the events they receive.
use super::ffi::*;
use crate::gfx::*;
use crate::ui::{Input, Mem};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool, NSObject};
use objc2::{class, define_class, msg_send, ClassType};
use std::cell::RefCell;
use std::ffi::c_void;

pub enum What {
    Move,
    Leave,
    Down(bool),
    Up,
    Right,
    Middle,
    Wheel(f32),
    /// key code, characters, modifier flags
    Key(u16, String, u64),
}
pub struct Ev {
    pub id: isize,
    /// Points from the window's top left
    pub at: (f32, f32),
    pub flags: u64,
    pub what: What,
}
thread_local! {
    pub static EVS: RefCell<Vec<Ev>> = const { RefCell::new(vec![]) };
}

// Superclasses are declared by hand so that only what is used gets linked.
objc2::extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "NSView"]
    pub struct NSView;
);
objc2::extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "NSPanel"]
    pub struct NSPanel;
);
define_class!(
    #[unsafe(super(NSPanel))]
    #[name = "SSPanel"]
    pub struct SSPanel;
    impl SSPanel {
        // borderless windows refuse typing unless told otherwise
        #[unsafe(method(canBecomeKeyWindow))]
        fn key(&self) -> Bool {
            Bool::YES
        }
        // keep our own idea of where windows may go
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain(&self, r: Rc, _s: *mut AnyObject) -> Rc {
            r
        }
    }
);
define_class!(
    #[unsafe(super(NSView))]
    #[name = "SSView"]
    pub struct SSView;
    impl SSView {
        #[unsafe(method(acceptsFirstResponder))]
        fn first(&self) -> Bool {
            Bool::YES
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _e: *mut AnyObject) -> Bool {
            Bool::YES
        }
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn drags(&self) -> Bool {
            Bool::NO
        }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self, e: *mut AnyObject) {
            self.put(e, What::Move)
        }
        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, e: *mut AnyObject) {
            self.put(e, What::Move)
        }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, e: *mut AnyObject) {
            self.put(e, What::Move)
        }
        #[unsafe(method(mouseExited:))]
        fn exited(&self, e: *mut AnyObject) {
            self.put(e, What::Leave)
        }
        #[unsafe(method(mouseDown:))]
        fn down(&self, e: *mut AnyObject) {
            let n: isize = unsafe { msg_send![e, clickCount] };
            let f: usize = unsafe { msg_send![e, modifierFlags] };
            if f & (1 << 18) != 0 {
                // Control-click is a right click on a Mac
                return self.put(e, What::Right);
            }
            self.put(e, What::Down(n > 0 && n % 2 == 0))
        }
        #[unsafe(method(mouseUp:))]
        fn up(&self, e: *mut AnyObject) {
            self.put(e, What::Up)
        }
        #[unsafe(method(rightMouseDown:))]
        fn rdown(&self, _e: *mut AnyObject) {}
        #[unsafe(method(rightMouseUp:))]
        fn rup(&self, e: *mut AnyObject) {
            self.put(e, What::Right)
        }
        #[unsafe(method(otherMouseDown:))]
        fn mdown(&self, _e: *mut AnyObject) {}
        #[unsafe(method(otherMouseUp:))]
        fn mup(&self, e: *mut AnyObject) {
            self.put(e, What::Middle)
        }
        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, e: *mut AnyObject) {
            let (d, fine): (f64, bool) = unsafe { (msg_send![e, scrollingDeltaY], msg_send![e, hasPreciseScrollingDeltas]) };
            self.put(e, What::Wheel(d as f32 / if fine { 48. } else { 3. }))
        }
        #[unsafe(method(keyDown:))]
        fn key(&self, e: *mut AnyObject) {
            self.typed(e)
        }
        #[unsafe(method(performKeyEquivalent:))]
        fn equivalent(&self, e: *mut AnyObject) -> Bool {
            let f: usize = unsafe { msg_send![e, modifierFlags] };
            if f & (1 << 20) != 0 {
                self.typed(e);
                return Bool::YES;
            }
            Bool::NO
        }
    }
);
impl SSView {
    fn id(&self) -> isize {
        self as *const _ as isize
    }
    fn at(&self, e: *mut AnyObject) -> ((f32, f32), u64) {
        unsafe {
            let p: Pt = msg_send![e, locationInWindow];
            let b: Rc = msg_send![self, bounds];
            let f: usize = msg_send![e, modifierFlags];
            ((p.x as f32, (b.s.h - p.y) as f32), f as u64)
        }
    }
    fn put(&self, e: *mut AnyObject, what: What) {
        let (at, flags) = self.at(e);
        EVS.with(|v| v.borrow_mut().push(Ev { id: self.id(), at, flags, what }))
    }
    fn typed(&self, e: *mut AnyObject) {
        let (code, s): (u16, *mut AnyObject) = unsafe { (msg_send![e, keyCode], msg_send![e, characters]) };
        let f: usize = unsafe { msg_send![e, modifierFlags] };
        EVS.with(|v| v.borrow_mut().push(Ev { id: self.id(), at: (0., 0.), flags: f as u64, what: What::Key(code, text(s), f as u64) }))
    }
}
/// Which layer of the desktop a window lives on.
#[derive(Clone, Copy, PartialEq)]
pub enum Level {
    /// Under every window, over the Mac's own desktop
    Desktop,
    Window,
    /// Above the real menu bar
    Bar,
    Popup,
    /// Above everything, for setup and startup
    Cover,
}
pub struct Surface {
    pub win: Retained<SSPanel>,
    view: Retained<SSView>,
    layer: Obj,
    pub c: Canvas,
    pub m: Mem,
    pub i: Input,
    /// Device pixels from the main screen's top left
    pub x: i32,
    pub y: i32,
    dw: i32,
    dh: i32,
    pub alpha: f32,
    pub dirty: bool,
    pub visible: bool,
    through: bool,
    shown: Option<(i32, i32, i32, i32, f32)>,
}
/// Height of the main screen in points; AppKit counts from its bottom.
pub fn screen_h() -> f64 {
    unsafe {
        let a: Id = msg_send![class!(NSScreen), screens];
        each(a).first().map_or(800., |s| {
            let f: Rc = msg_send![*s, frame];
            f.s.h
        })
    }
}
/// Whether the Mac's own Dock takes room at an edge right now, whatever its settings say.
pub fn dock_shown() -> bool {
    unsafe {
        let a: Id = msg_send![class!(NSScreen), screens];
        each(a).first().is_some_and(|s| {
            let (f, v): (Rc, Rc) = (msg_send![*s, frame], msg_send![*s, visibleFrame]);
            v.o.y - f.o.y > 20. || v.o.x - f.o.x > 20. || (f.o.x + f.s.w) - (v.o.x + v.s.w) > 20.
        })
    }
}
impl Surface {
    pub fn new(title: &str, x: i32, y: i32, w: i32, h: i32, s: f32, lv: Level, spaces: bool) -> Surface {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let a: Allocated<SSPanel> = msg_send![SSPanel::class(), alloc];
            // borderless, and typing into it doesn't switch apps
            let win: Retained<SSPanel> = msg_send![a, initWithContentRect: rc(0., 0., 10., 10.), styleMask: 1usize << 7, backing: 2usize, defer: false];
            let _: () = msg_send![&win, setReleasedWhenClosed: false];
            let _: () = msg_send![&win, setOpaque: false];
            let clear: Obj = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![&win, setBackgroundColor: &*clear];
            let _: () = msg_send![&win, setHasShadow: false];
            let _: () = msg_send![&win, setHidesOnDeactivate: false];
            let _: () = msg_send![&win, setFloatingPanel: false];
            let _: () = msg_send![&win, setAnimationBehavior: 2isize];
            let _: () = msg_send![&win, setTitle: &*ns(title)];
            let n: isize = match lv {
                Level::Desktop => -2147483603 + 1, // just over Finder's icons
                Level::Window => 0,
                Level::Bar => 26,
                Level::Popup => 102,
                Level::Cover => 1000,
            };
            let _: () = msg_send![&win, setLevel: n];
            // every space, stay put in Mission Control, and out of the window cycle
            let b: usize = if spaces { 1 | 1 << 4 | 1 << 6 } else { 1 << 2 };
            let _: () = msg_send![&win, setCollectionBehavior: b];
            let a: Allocated<SSView> = msg_send![SSView::class(), alloc];
            let view: Retained<SSView> = msg_send![a, initWithFrame: rc(0., 0., 10., 10.)];
            let _: () = msg_send![&view, setWantsLayer: true];
            let _: () = msg_send![&win, setContentView: &*view];
            let layer: Obj = msg_send![&view, layer];
            let _: () = msg_send![&layer, setMagnificationFilter: &*ns("nearest")];
            // moved, entered and left, whichever app is in front
            let a: Allocated<AnyObject> = msg_send![class!(NSTrackingArea), alloc];
            let t: Obj = msg_send![a, initWithRect: rc(0., 0., 0., 0.), options: 0x01usize | 0x02 | 0x80 | 0x200, owner: &*view, userInfo: std::ptr::null_mut::<AnyObject>()];
            let _: () = msg_send![&view, addTrackingArea: &*t];
            let _: () = msg_send![&win, setAcceptsMouseMovedEvents: true];
            let _: Bool = msg_send![&win, makeFirstResponder: &*view];
            Surface { win, view, layer, c: Canvas::recording(w as u32, h as u32, s), m: Mem::default(), i: Input::default(), x, y, dw: w, dh: h, alpha: 1., dirty: true, visible: false, through: false, shown: None }
        }
    }
    pub fn id(&self) -> isize {
        &*self.view as *const _ as isize
    }
    pub fn size(&self) -> (i32, i32) {
        (self.dw, self.dh)
    }
    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.x = x;
        self.y = y;
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) != (self.dw, self.dh) {
            (self.dw, self.dh) = (w, h);
            self.c = Canvas::recording(w as u32, h as u32, self.c.s);
            self.dirty = true
        }
    }
    /// Paints what changed since the last frame and shows it.
    pub fn present(&mut self) {
        let changed = !self.c.flush().is_empty();
        self.show(changed)
    }
    pub fn push(&mut self) {
        self.show(false)
    }
    fn show(&mut self, changed: bool) {
        let s = self.c.s;
        let at = (self.x + (self.m.shift.0 * s).round() as i32, self.y + (self.m.shift.1 * s).round() as i32);
        let st = (at.0, at.1, self.dw, self.dh, (self.alpha * (1. - self.m.ghost)).clamp(0., 1.));
        unsafe {
            if changed || self.shown.is_none() {
                let i = image(&self.c.px);
                let _: () = msg_send![class!(CATransaction), begin];
                let _: () = msg_send![class!(CATransaction), setDisableActions: true];
                let _: () = msg_send![&self.layer, setContents: i as Id];
                let _: () = msg_send![class!(CATransaction), commit];
                CFRelease(i);
            }
            let k = s as f64;
            if self.shown.map_or(true, |o| (o.0, o.1, o.2, o.3) != (st.0, st.1, st.2, st.3)) {
                let f = rc(at.0 as f64 / k, screen_h() - (at.1 + self.dh) as f64 / k, self.dw as f64 / k, self.dh as f64 / k);
                let _: () = msg_send![&self.win, setFrame: f, display: false];
            }
            if self.shown.map_or(true, |o| o.4 != st.4) {
                let _: () = msg_send![&self.win, setAlphaValue: st.4 as f64];
            }
            self.shown = Some(st);
            if !self.visible {
                self.visible = true;
                let _: () = msg_send![&self.win, orderFrontRegardless];
            }
        }
    }
    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            unsafe { msg_send![&self.win, orderOut: std::ptr::null_mut::<AnyObject>()] }
        }
    }
    pub fn top(&self) {
        unsafe { msg_send![&self.win, orderFrontRegardless] }
    }
    /// Gives it the keyboard.
    pub fn focus(&self) {
        unsafe {
            let _: () = msg_send![&self.win, makeKeyAndOrderFront: std::ptr::null_mut::<AnyObject>()];
            let _: Bool = msg_send![&self.win, makeFirstResponder: &*self.view];
            // before everybody's windows, not only before ours: we are never the app in front.
            // Last, because the call above puts it behind the windows of the app that is
            let _: () = msg_send![&self.win, orderFrontRegardless];
        }
    }
    /// For when that wasn't enough: becomes the app in front for a moment.
    pub fn insist(&self) {
        unsafe {
            let a: Obj = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![&a, activateIgnoringOtherApps: true];
        }
        self.focus()
    }
    pub fn is_key(&self) -> bool {
        unsafe { msg_send![&self.win, isKeyWindow] }
    }
    /// Lets clicks fall through where nothing is drawn. `p` is the pointer in device pixels.
    pub fn sieve(&mut self, p: (i32, i32), held: bool) {
        let (x, y) = (p.0 - self.x, p.1 - self.y);
        let over = x >= 0 && y >= 0 && x < self.dw && y < self.dh;
        let solid = held || !over || self.c.px.pixel(x as u32, y as u32).map_or(false, |c| c.alpha() > 0);
        // soft shadows around windows count as empty too
        let solid = solid && (held || !over || self.c.px.pixel(x as u32, y as u32).map_or(false, |c| c.alpha() == 1 || c.alpha() > 90));
        if solid == self.through {
            self.through = !solid;
            unsafe {
                let _: () = msg_send![&self.win, setIgnoresMouseEvents: self.through];
            }
            if self.through && self.i.inside {
                self.i.inside = false;
                self.dirty = true
            }
        }
    }
    /// The picture as it is on screen, for tests.
    pub fn picture(&self) -> &Pixmap {
        &self.c.px
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _: () = msg_send![&self.win, orderOut: std::ptr::null_mut::<AnyObject>()];
            let _: () = msg_send![&self.win, setContentView: std::ptr::null_mut::<AnyObject>()];
            let _: () = msg_send![&self.win, close];
        }
    }
}
#[allow(dead_code)]
fn _unused(_: *mut c_void) {}
