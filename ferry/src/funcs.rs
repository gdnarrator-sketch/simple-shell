//! Foundation as functions (CoreFoundation), and the names programs read as variables.
use crate::base::*;
use crate::c::{self, S, T, bytes, string};
use crate::geo::{Rect, Two, r};
use crate::objc::*;
use crate::system::{file_url, main_bundle, search, url, url_file};
use crate::words::{self, compare, cut, decode, encode, last, units};
use crate::{msg, os, path, table};
use std::collections::HashMap;
use std::sync::Mutex;

/// CoreFoundation counts its codes another way.
fn code(cf: u32) -> usize { match cf { 0x600 => 1, 0x201 | 0x500 => 5, 0x100 => 10, 0x1400_0100 => 0x9400_0100, 0x1000_0100 => 0x9000_0100, _ => 4 } }
unsafe fn sl<'a, X>(p: *const X, n: isize) -> &'a [X] { if n <= 0 || p.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(p, n as usize) } } }
extern "sysv64" fn cf_release(o: Id) { release(o) }
extern "sysv64" fn cf_retain(o: Id) -> Id { retain(o) }
extern "sysv64" fn cf_equal(a: Id, b: Id) -> bool { same(a, b) }
extern "sysv64" fn cf_hash(a: Id) -> usize { hash(a) }
const KINDS: [&str; 10] = ["NSString", "NSNumber", "NSData", "NSArray", "NSDictionary", "NSDate", "NSURL", "NSSet", "NSNull", "NSBundle"];
extern "sysv64" fn cf_type(a: Id) -> usize { KINDS.iter().position(|n| is(a, n)).map_or(1, |i| if i == 1 && matches!(own::<Num>(a), Num::B(_)) { 21 } else { i + 7 }) }
macro_rules! tid { ($($n:ident $v:expr;)*) => { $(extern "sysv64" fn $n() -> usize { $v })* } }
tid! { t_str 7; t_num 8; t_data 9; t_arr 10; t_dict 11; t_date 12; t_url 13; t_set 14; t_null 15; t_bundle 16; t_bool 21; none 0; }
extern "sysv64" fn s_bytes(_: usize, p: *const u8, n: isize, e: u32, _: bool) -> Id { decode(unsafe { sl(p, n) }, code(e)).map_or(0, held) }
extern "sysv64" fn s_cstr(_: usize, p: S, e: u32) -> Id { decode(bytes(p), code(e)).map_or(0, held) }
extern "sysv64" fn s_chars(_: usize, p: *const u16, n: isize) -> Id { held(String::from_utf16_lossy(unsafe { sl(p, n) })) }
extern "sysv64" fn s_copy(_: usize, s: Id) -> Id { held(text(s)) }
extern "sysv64" fn s_mutable(_: usize, _: isize) -> Id { new("NSMutableString") }
extern "sysv64" fn s_mcopy(_: usize, _: isize, s: Id) -> Id { put("NSMutableString", Str(text(s))) }
extern "sysv64" fn s_append(s: Id, o: Id) { let t = text(o); own::<Str>(s).0 += &t }
extern "sysv64" fn s_len(s: Id) -> isize { units(&text(s)) as isize }
extern "sysv64" fn s_get(s: Id, b: *mut u8, n: isize, e: u32) -> bool { let Some(t) = encode(&text(s), code(e)) else { return false }; if t.len() >= n as usize { return false } c::put(b, n as usize, &t); true }
extern "sysv64" fn s_rep(s: Id, b: *mut u8, n: isize) -> bool { s_get(s, b, n, 0) }
extern "sysv64" fn s_getbytes(s: Id, at: isize, len: isize, e: u32, _: u8, _: bool, b: *mut u8, max: isize, used: *mut isize) -> isize {
    let t = cut(&text(s), Range { at: at as usize, n: len as usize }); let (mut n, mut k) = (0, 0);
    for ch in t.chars() { let x = encode(&ch.to_string(), if code(e) == 10 { 0x9400_0100 } else { code(e) }).unwrap_or(vec![b'?']); if !b.is_null() { if n + x.len() > max as usize { break } unsafe { std::ptr::copy_nonoverlapping(x.as_ptr(), b.add(n), x.len()) } } n += x.len(); k += ch.len_utf16() as isize }
    if !used.is_null() { unsafe { *used = n as isize } } k
}
extern "sysv64" fn s_max(n: isize, e: u32) -> isize { if code(e) == 4 { n * 3 } else { n * 2 } }
extern "sysv64" fn s_char(s: Id, i: isize) -> u16 { text(s).encode_utf16().nth(i as usize).unwrap_or(0) }
extern "sysv64" fn s_cmp(a: Id, b: Id, o: usize) -> i64 { compare(&text(a), &text(b), o) }
extern "sysv64" fn s_sub(_: usize, s: Id, a: isize, n: isize) -> Id { held(cut(&text(s), Range { at: a as usize, n: n as usize })) }
extern "sysv64" fn s_sys() -> u32 { 0x0800_0100 }
extern "sysv64" fn s_const(p: S) -> Id { static A: Mutex<Option<HashMap<String, Id>>> = Mutex::new(None); let s = string(p); *A.lock().unwrap().get_or_insert_default().entry(s.clone()).or_insert_with(|| held(s)) }
extern "sysv64" fn n_make(_: usize, t: isize, p: *const u8) -> Id { unsafe { put("NSNumber", match t { 1 | 7 => Num::I(*p as i8 as i64), 2 | 8 => Num::I(*(p as *const i16) as i64), 3 | 9 => Num::I(*(p as *const i32) as i64), 5 | 12 => Num::F(*(p as *const f32) as f64), 6 | 13 | 16 => Num::F(*(p as *const f64)), _ => Num::I(*(p as *const i64)) }) } }
extern "sysv64" fn n_get(n: Id, t: isize, p: *mut u8) -> bool { if n == 0 { return false } let v = *own::<Num>(n); unsafe { match t { 1 | 7 => *p = v.i() as u8, 2 | 8 => *(p as *mut i16) = v.i() as i16, 3 | 9 => *(p as *mut i32) = v.i() as i32, 5 | 12 => *(p as *mut f32) = v.f() as f32, 6 | 13 | 16 => *(p as *mut f64) = v.f(), _ => *(p as *mut i64) = v.i() } } true }
extern "sysv64" fn n_bool(n: Id) -> bool { n != 0 && own::<Num>(n).f() != 0. }
extern "sysv64" fn d_make(_: usize, p: *const u8, n: isize) -> Id { put("NSData", unsafe { sl(p, n) }.to_vec()) }
extern "sysv64" fn d_mutable(_: usize, _: isize) -> Id { new("NSMutableData") }
extern "sysv64" fn d_append(d: Id, p: *const u8, n: isize) { own::<Vec<u8>>(d).extend_from_slice(unsafe { sl(p, n) }) }
extern "sysv64" fn d_len(d: Id) -> isize { own::<Vec<u8>>(d).len() as isize }
extern "sysv64" fn d_ptr(d: Id) -> usize { own::<Vec<u8>>(d).as_ptr() as usize }
extern "sysv64" fn d_get(d: Id, at: isize, n: isize, p: *mut u8) { if let Some(v) = own::<Vec<u8>>(d).get(at as usize..(at + n) as usize) { unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len()) } } }
extern "sysv64" fn a_make(_: usize, p: *const Id, n: isize, _: usize) -> Id { let v = unsafe { sl(p, n) }.to_vec(); for o in &v { retain(*o); } put("NSArray", v) }
extern "sysv64" fn a_mutable(_: usize, _: isize, _: usize) -> Id { new("NSMutableArray") }
extern "sysv64" fn a_append(a: Id, o: Id) { own::<Arr>(a).push(retain(o)) }
extern "sysv64" fn a_count(a: Id) -> isize { items(a).len() as isize }
extern "sysv64" fn a_at(a: Id, i: isize) -> Id { items(a).get(i as usize).copied().unwrap_or(0) }
extern "sysv64" fn h_make(_: usize, k: *const Id, v: *const Id, n: isize, _: usize, _: usize) -> Id { let d = new("NSDictionary"); for (k, v) in unsafe { sl(k, n).iter().zip(sl(v, n)) } { set(d, *k, *v) } d }
extern "sysv64" fn h_mutable(_: usize, _: isize, _: usize, _: usize) -> Id { new("NSMutableDictionary") }
extern "sysv64" fn h_set(d: Id, k: Id, v: Id) { set(d, k, v) }
extern "sysv64" fn h_get(d: Id, k: Id) -> Id { at(d, k) }
extern "sysv64" fn h_has(d: Id, k: Id, o: *mut Id) -> bool { let v = at(d, k); if !o.is_null() { unsafe { *o = v } } v != 0 }
extern "sysv64" fn h_key(d: Id, k: Id) -> bool { at(d, k) != 0 }
extern "sysv64" fn h_del(d: Id, k: Id) { unset(d, k) }
extern "sysv64" fn h_all(d: Id, k: *mut Id, v: *mut Id) { for (i, p) in pairs(d).into_iter().enumerate() { unsafe { if !k.is_null() { *k.add(i) = p.0 } if !v.is_null() { *v.add(i) = p.1 } } } }
extern "sysv64" fn z_sys() -> Id { new("NSTimeZone") }
extern "sysv64" fn z_name(_: Id) -> Id { s_const(c"UTC".as_ptr()) }
extern "sysv64" fn abs_now() -> f64 { now() }
extern "sysv64" fn cf_desc(o: Id) -> Id { msg![Id; o, "description"] }
extern "sysv64" fn cf_show(o: Id) { eprintln!("{}", text(cf_desc(o))) }
extern "sysv64" fn u_path(_: usize, s: Id, _: isize, _: bool) -> Id { retain(file_url(&text(s))) }
extern "sysv64" fn u_bytes(_: usize, p: *const u8, n: isize, _: bool) -> Id { retain(file_url(&String::from_utf8_lossy(unsafe { sl(p, n) }))) }
extern "sysv64" fn u_get(u: Id, _: isize) -> Id { held(url_file(u)) }
extern "sysv64" fn u_rep(u: Id, _: bool, b: *mut u8, n: isize) -> bool { let t = url_file(u); c::put(b, n as usize, t.as_bytes()); t.len() < n as usize }
extern "sysv64" fn u_string(_: usize, s: Id, _: Id) -> Id { retain(url(text(s))) }
extern "sysv64" fn u_text(s: Id) -> Id { ns(own::<Str>(s).0.clone()) }
extern "sysv64" fn home() -> Id { ns(path::home()) }
extern "sysv64" fn tmp() -> Id { ns("/tmp/") }
extern "sysv64" fn user() -> Id { ns(last(&path::home())) }
extern "sysv64" fn dirs(d: usize, m: usize, _: bool) -> Id { list(search(d, m).into_iter().map(ns).collect()) }
extern "sysv64" fn from_class(c: usize) -> Id { info(c).map_or(0, |i| ns(i.name.clone())) }
extern "sysv64" fn to_class(s: Id) -> usize { named(&text(s)).unwrap_or(0) }
extern "sysv64" fn from_sel(s: Sel) -> Id { ns(sel_name(s)) }
extern "sysv64" fn to_sel(s: Id) -> Sel { sel(&text(s)) }
extern "sysv64" fn p_get(k: Id, _: Id) -> Id { retain(crate::system::default(k)) }
extern "sysv64" fn p_set(k: Id, v: Id, _: Id) { crate::system::set_default(k, v) }
extern "sysv64" fn yes() -> bool { true }
extern "sysv64" fn rect_s(q: Rect) -> Id { ns(format!("{{{{{}, {}}}, {{{}, {}}}}}", q.x, q.y, q.w, q.h)) }
extern "sysv64" fn two_s(a: f64, b: f64) -> Id { ns(format!("{{{a}, {b}}}")) }
fn floats(s: Id) -> Vec<f64> { text(s).split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | 'e'))).filter_map(|x| x.parse().ok()).chain([0.; 4]).collect() }
extern "sysv64" fn s_rect(s: Id) -> Rect { let f = floats(s); r(f[0], f[1], f[2], f[3]) }
extern "sysv64" fn s_two(s: Id) -> Two { let f = floats(s); Two(f[0], f[1]) }
extern "sysv64" fn loc() -> Id { retain(the("NSLocale")) }
extern "sysv64" fn langs() -> Id { retain(list(vec![ns("en-US")])) }
extern "sysv64" fn b_main() -> Id { main_bundle() }
extern "sysv64" fn b_info(b: Id) -> Id { msg![Id; b, "infoDictionary"] }
extern "sysv64" fn b_value(b: Id, k: Id) -> Id { msg![Id; b, "objectForInfoDictionaryKey:", k => Id] }
extern "sysv64" fn b_ident(b: Id) -> Id { msg![Id; b, "bundleIdentifier"] }
extern "sysv64" fn b_url(b: Id) -> Id { retain(msg![Id; b, "bundleURL"]) }
extern "sysv64" fn b_res(b: Id) -> Id { retain(msg![Id; b, "resourceURL"]) }
extern "sysv64" fn b_exe(b: Id) -> Id { retain(msg![Id; b, "executableURL"]) }
extern "sysv64" fn b_find(b: Id, n: Id, e: Id, d: Id) -> Id { retain(msg![Id; b, "URLForResource:withExtension:subdirectory:", n => Id, e => Id, d => Id]) }
extern "sysv64" fn b_by(i: Id) -> Id { if text(i).starts_with("com.apple.") { return main_bundle() } msg![Id; named("NSBundle").unwrap(), "bundleWithIdentifier:", i => Id] }
extern "sysv64" fn b_sym(_: Id, n: Id) -> usize { crate::find(&format!("_{}", text(n))).unwrap_or(0) }
extern "sysv64" fn r_make(x: f64, y: f64, w: f64, h: f64) -> Rect { r(x, y, w, h) }
extern "sysv64" fn r_meet(a: Rect, b: Rect) -> Rect { a.meet(b) }
extern "sysv64" fn r_join(a: Rect, b: Rect) -> Rect { a.join(b) }
extern "sysv64" fn r_inset(a: Rect, x: f64, y: f64) -> Rect { a.inset(x, y) }
extern "sysv64" fn r_move(a: Rect, x: f64, y: f64) -> Rect { r(a.x + x, a.y + y, a.w, a.h) }
extern "sysv64" fn r_whole(a: Rect) -> Rect { let (x, y) = (a.x.floor(), a.y.floor()); r(x, y, (a.x + a.w).ceil() - x, (a.y + a.h).ceil() - y) }
extern "sysv64" fn r_has(a: Rect, x: f64, y: f64) -> bool { a.has(Two(x, y)) }
extern "sysv64" fn r_point(x: f64, y: f64, a: Rect) -> bool { a.has(Two(x, y)) }
extern "sysv64" fn r_same(a: Rect, b: Rect) -> bool { a == b }
extern "sysv64" fn r_endless(a: Rect) -> bool { a.w > 1e300 || a.h > 1e300 } extern "sysv64" fn two_same(a: Two, b: Two) -> bool { a.0 == b.0 && a.1 == b.1 }
extern "sysv64" fn r_empty(a: Rect) -> bool { a.empty() }
extern "sysv64" fn r_touch(a: Rect, b: Rect) -> bool { !a.meet(b).empty() }
extern "sysv64" fn r_within(a: Rect, b: Rect) -> bool { a.join(b) == a }
extern "sysv64" fn g_w(a: Rect) -> f64 { a.w } extern "sysv64" fn g_h(a: Rect) -> f64 { a.h } extern "sysv64" fn g_x(a: Rect) -> f64 { a.x } extern "sysv64" fn g_y(a: Rect) -> f64 { a.y } extern "sysv64" fn g_mx(a: Rect) -> f64 { a.x + a.w / 2. } extern "sysv64" fn g_my(a: Rect) -> f64 { a.y + a.h / 2. } extern "sysv64" fn g_rx(a: Rect) -> f64 { a.x + a.w } extern "sysv64" fn g_ry(a: Rect) -> f64 { a.y + a.h }
/// Cuts a rectangle in two: the piece and the rest.
extern "sysv64" fn r_split(a: Rect, p: *mut Rect, q: *mut Rect, n: f64, e: u32) { let (s, t) = match e { 0 => (r(a.x, a.y, n, a.h), r(a.x + n, a.y, a.w - n, a.h)), 1 => (r(a.x, a.y, a.w, n), r(a.x, a.y + n, a.w, a.h - n)), 2 => (r(a.x + a.w - n, a.y, n, a.h), r(a.x, a.y, a.w - n, a.h)), _ => (r(a.x, a.y + a.h - n, a.w, n), r(a.x, a.y, a.w, a.h - n)) }; unsafe { *p = s; *q = t } }

/// Names a program reads as variables: most hold a text that is the name itself.
pub fn constant(n: &str) -> Option<usize> {
    static ALL: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
    if let Some(p) = ALL.lock().unwrap().get_or_insert_default().get(n) { return Some(*p) }
    let b = n.strip_prefix('_')?;
    let word = |v: usize| Box::into_raw(Box::new([v, 0, 0, 0])) as usize;
    let real = |v: &[f64]| Box::leak(v.to_vec().into_boxed_slice()).as_ptr() as usize;
    let t = |s: &str| word(forever(held(s)));
    const ENDS: [&str; 27] = ["Pboard", "Notification", "Key", "Name", "Mode", "Domain", "Type", "Exception", "Identifier", "Attribute", "Option", "Binding", "Priority", "Directory", "Regular", "Role", "Subrole", "Action", "Label", "Document", "Extension", "Scheme", "Space", "Encoding", "Style", "Value", "Aqua"];
    const HEADS: [&str; 19] = ["NSFontTextStyle", "NSPasteboardName", "NSPrintJob", "NSPrintSave", "NSWorkspaceRecycle", "AVFileType", "AVMetadataCommonKey", "AVLayerVideoGravity", "kLSSharedFileList", "NSFile", "NSURL", "NSToolbar", "NSAccessibility", "NSAppearance", "CAMediaTiming", "NSVoice", "NSTouchBar", "NSImageName", "NSPasteboardType"];
    let p = match b {
        _ if crate::logic::kind_named(b).is_some() => word(crate::logic::kind_named(b).unwrap()), "NSViewNoIntrinsicMetric" | "NSViewNoInstrinsicMetric" => real(&[-1.]), "NSUserActivityTypeBrowsingWeb" | "NSImageHintUserInterfaceLayoutDirection" | "NSImageHintCTM" | "NSImageHintInterpolation" => t(b),
        "kCFAllocatorDefault" | "kCFAllocatorSystemDefault" | "kCFAllocatorMalloc" | "kCFAllocatorNull" | "NSApp" | "kCFTypeArrayCallBacks" | "kCFTypeDictionaryKeyCallBacks" | "kCFTypeDictionaryValueCallBacks" | "kCFCopyStringDictionaryKeyCallBacks" | "kCFTypeSetCallBacks" | "NSZeroRect" | "NSZeroPoint" | "NSZeroSize" | "CGRectZero" | "CGPointZero" | "CGSizeZero" | "NSEdgeInsetsZero" | "_dispatch_source_type_timer" | "_dispatch_source_type_read" | "_dispatch_source_type_signal" | "_dispatch_source_type_write" | "_dispatch_data_empty" | "_dispatch_data_destructor_free" | "_dispatch_data_destructor_munmap" | "_dispatch_source_type_mach_recv" | "_dispatch_source_type_mach_send" | "_dispatch_source_type_memorypressure" | "_dispatch_source_type_proc" | "_dispatch_source_type_vnode" => word(0), _ if b.starts_with("NSCalendarIdentifier") => t(&b[20..].to_lowercase()),
        "__NSArray0__struct" => forever(put("NSArray", Vec::<Id>::new())), "__NSDictionary0__struct" => forever(new("NSDictionary")), "__NSArray0__" => word(forever(put("NSArray", Vec::<Id>::new()))), "__NSDictionary0__" => word(forever(new("NSDictionary"))), "NSImageCompressionFactor" | "NSImageCurrentFrame" | "NSImageCurrentFrameDuration" | "NSImageFrameCount" | "NSImageLoopCount" | "NSImageCompressionMethod" | "NSImageColorSyncProfileData" | "NSImageGamma" | "NSImageInterlaced" => t(b), "__kCFBooleanTrue" => forever(put("NSNumber", Num::B(true))), "__kCFBooleanFalse" => forever(put("NSNumber", Num::B(false))), "UTTypeData" => t("public.data"),
        "kCFBooleanTrue" => word(forever(put("NSNumber", Num::B(true)))), "kCFBooleanFalse" => word(forever(put("NSNumber", Num::B(false)))), "kCFNull" => word(null()),
        "CGRectNull" => real(&[f64::INFINITY, f64::INFINITY, 0., 0.]), "CGRectInfinite" => real(&[-8.98e307, -8.98e307, 1.79e308, 1.79e308]), "CGAffineTransformIdentity" => real(&[1., 0., 0., 1., 0., 0.]), "CATransform3DIdentity" => real(&[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]),
        "NSFoundationVersionNumber" | "kCFCoreFoundationVersionNumber" => real(&[3038.]), "NSAppKitVersionNumber" => real(&[2566.]), "kCFAbsoluteTimeIntervalSince1970" => real(&[978_307_200.]),
        "NSRunLoopCommonModes" => t("kCFRunLoopCommonModes"), "NSDefaultRunLoopMode" => t("kCFRunLoopDefaultMode"), "NSLocalizedDescriptionKey" => t("NSLocalizedDescription"), "NSLocalizedFailureReasonErrorKey" => t("NSLocalizedFailureReason"), "NSLocalizedRecoverySuggestionErrorKey" => t("NSLocalizedRecoverySuggestion"),
        "NSKeyValueChangeNewKey" => t("new"), "NSKeyValueChangeOldKey" => t("old"), "NSKeyValueChangeKindKey" => t("kind"), "NSForegroundColorAttributeName" => t("NSColor"), "NSFontAttributeName" | "kCTFontAttributeName" => t("NSFont"), "NSBackgroundColorAttributeName" => t("NSBackgroundColor"), "NSParagraphStyleAttributeName" => t("NSParagraphStyle"), "NSUnderlineStyleAttributeName" => t("NSUnderline"), "NSKernAttributeName" => t("NSKern"), "kCTForegroundColorAttributeName" => t("CTForegroundColor"),
        "kCFBundleIdentifierKey" => t("CFBundleIdentifier"), "kCFBundleVersionKey" => t("CFBundleVersion"), "kCFBundleNameKey" => t("CFBundleName"), "kCFBundleExecutableKey" => t("CFBundleExecutable"), "NSLocaleLanguageCode" => t("kCFLocaleLanguageCodeKey"), "NSLocaleCountryCode" => t("kCFLocaleCountryCodeKey"), "NSLocaleDecimalSeparator" => t("kCFLocaleDecimalSeparatorKey"), "NSLocaleGroupingSeparator" => t("kCFLocaleGroupingSeparatorKey"),
        "NSPasteboardTypeString" | "kUTTypeUTF8PlainText" => t("public.utf8-plain-text"), "NSPasteboardTypeFileURL" => t("public.file-url"), "NSPasteboardTypePNG" | "kUTTypePNG" => t("public.png"), "NSPasteboardTypeTIFF" => t("public.tiff"), "NSPasteboardTypeHTML" => t("public.html"), "kUTTypeJPEG" => t("public.jpeg"), "NSPasteboardTypeURL" => t("public.url"), "NSPasteboardTypeRTF" => t("public.rtf"), "NSPasteboardTypePDF" => t("com.adobe.pdf"), "NSPasteboardTypeRTFD" => t("com.apple.flat-rtfd"), "NSPasteboardTypeTabularText" => t("public.utf8-tab-separated-values-text"), "NSPasteboardTypeColor" => t("com.apple.cocoa.pasteboard.color"), "NSPasteboardTypeSound" => t("com.apple.cocoa.pasteboard.sound"), "NSPasteboardNameDrag" | "NSDragPboard" => t("Apple CFPasteboard drag"), "NSPasteboardNameFind" | "NSFindPboard" => t("Apple CFPasteboard find"), "NSGeneralPboard" | "NSPasteboardNameGeneral" => t("Apple CFPasteboard general"),
        "_dispatch_main_q" => crate::run::main_queue(), "_dispatch_queue_attr_concurrent" => word(crate::objc::named("OS_dispatch_queue_attr").unwrap_or(1)), "mach_task_self_" => word(0x103), "vm_page_size" | "vm_kernel_page_size" => word(4096), "bootstrap_port" => word(0x707), "vm_page_mask" => word(4095),
        _ if b.starts_with("NSFontWeight") => real(&[match &b[12..] { "UltraLight" => -0.8, "Thin" => -0.6, "Light" => -0.4, "Medium" => 0.23, "Semibold" => 0.3, "Bold" => 0.4, "Heavy" => 0.56, "Black" => 0.62, _ => 0. }]),
        _ if b.starts_with("NS") && b.ends_with("Binding") && b.len() > 9 => t(&(b[2..3].to_lowercase() + &b[3..b.len() - 7])), _ if b.starts_with("NSImageName") => t(&format!("NS{}", &b[11..])), _ if b.starts_with("kCAGravity") => t(&(b[10..11].to_lowercase() + &b[11..])), _ if b.starts_with("kCAFillMode") => t(&(b[11..12].to_lowercase() + &b[12..])), _ if b.starts_with("kCAMediaTimingFunction") => t(&(b[22..23].to_lowercase() + &b[23..])),
        // for names of notes, keys and modes the name itself is right
        // these heads belong to functions; only the names written out above are values
        _ if ["CF", "CG", "AX", "CT", "NSSet", "$"].iter().any(|h| b.starts_with(h)) => return None,
        _ if b.starts_with("kC") || b.starts_with("kTIS") || ["AVMedia", "NSSpeech", "NSDeviceS", "kMIDI", "NSLocale", "kDA"].iter().any(|h| b.starts_with(h)) || b.starts_with("kS") || b.starts_with("kU") || b.starts_with("kI") || b.starts_with("kA") || HEADS.iter().any(|h| b.starts_with(h)) || b.contains("Notification") && !b.starts_with("CF") || b.starts_with(['N', 'A', 'C', 'G', 'M', 'W', 'U', 'S']) && b.get(..2).is_some_and(|h| h.bytes().all(|c| c.is_ascii_uppercase())) && ENDS.iter().any(|e| b.ends_with(e)) => t(b),
        _ => return None,
    };
    ALL.lock().unwrap().get_or_insert_default().insert(n.into(), p);
    let _ = os::UID;
    Some(p)
}
pub fn all() -> Vec<T> { vec![table! {
    "_NSLog" => words::nslog, "_NSLogv" => words::nslogv, "_NSHomeDirectory" => home, "_NSTemporaryDirectory" => tmp, "_NSUserName" => user, "_NSFullUserName" => user, "_NSSearchPathForDirectoriesInDomains" => dirs, "_NSStringFromClass" => from_class, "_NSClassFromString" => to_class, "_NSStringFromSelector" => from_sel, "_NSSelectorFromString" => to_sel, "_NSStringFromRect" => rect_s, "_NSStringFromSize" => two_s, "_NSStringFromPoint" => two_s, "_NSRectFromString" => s_rect, "_NSSizeFromString" => s_two, "_NSPointFromString" => s_two,
    "_CFRelease" => cf_release, "_CFRetain" => cf_retain, "_CFAutorelease" => autorelease, "_CFMakeCollectable" => cf_retain, "_CFEqual" => cf_equal, "_CFHash" => cf_hash, "_CFGetTypeID" => cf_type, "_CFCopyDescription" => cf_desc, "_CFShow" => cf_show, "_CFGetRetainCount" => count, "_CFAbsoluteTimeGetCurrent" => abs_now, "_CFAllocatorGetDefault" => none,
    "_CFStringGetTypeID" => t_str, "_CFNumberGetTypeID" => t_num, "_CFBooleanGetTypeID" => t_bool, "_CFDataGetTypeID" => t_data, "_CFArrayGetTypeID" => t_arr, "_CFDictionaryGetTypeID" => t_dict, "_CFDateGetTypeID" => t_date, "_CFURLGetTypeID" => t_url, "_CFSetGetTypeID" => t_set, "_CFNullGetTypeID" => t_null, "_CFBundleGetTypeID" => t_bundle,
    "_CFStringCreateWithBytes" => s_bytes, "_CFStringCreateWithBytesNoCopy" => s_bytes, "_CFStringCreateWithCString" => s_cstr, "_CFStringCreateWithCStringNoCopy" => s_cstr, "_CFStringCreateWithFileSystemRepresentation" => s_cstr, "_CFStringCreateWithCharacters" => s_chars, "_CFStringCreateWithCharactersNoCopy" => s_chars, "_CFStringCreateCopy" => s_copy, "_CFStringCreateMutable" => s_mutable, "_CFStringCreateMutableCopy" => s_mcopy, "_CFStringAppend" => s_append, "_CFStringGetLength" => s_len, "_CFStringGetCStringPtr" => none, "_CFStringGetCString" => s_get, "_CFStringGetFileSystemRepresentation" => s_rep, "_CFStringGetBytes" => s_getbytes, "_CFStringGetMaximumSizeForEncoding" => s_max, "_CFStringGetCharacterAtIndex" => s_char, "_CFStringCompare" => s_cmp, "_CFStringCreateWithSubstring" => s_sub, "_CFStringGetSystemEncoding" => s_sys, "___CFStringMakeConstantString" => s_const, "_CFStringGetCharactersPtr" => none,
    "_CFNumberCreate" => n_make, "_CFNumberGetValue" => n_get, "_CFBooleanGetValue" => n_bool, "_CFDataCreate" => d_make, "_CFDataCreateMutable" => d_mutable, "_CFDataAppendBytes" => d_append, "_CFDataGetLength" => d_len, "_CFDataGetBytePtr" => d_ptr, "_CFDataGetMutableBytePtr" => d_ptr, "_CFDataGetBytes" => d_get, "_CFArrayCreate" => a_make, "_CFArrayCreateCopy" => s_keep, "_CFArrayCreateMutable" => a_mutable, "_CFArrayAppendValue" => a_append, "_CFArrayGetCount" => a_count, "_CFArrayGetValueAtIndex" => a_at, "_CFSetGetCount" => a_count, "_CFSetContainsValue" => h_key,
    "_CFDictionaryCreate" => h_make, "_CFDictionaryCreateMutable" => h_mutable, "_CFDictionaryCreateCopy" => s_keep, "_CFDictionarySetValue" => h_set, "_CFDictionaryAddValue" => h_set, "_CFDictionaryGetValue" => h_get, "_CFDictionaryGetValueIfPresent" => h_has, "_CFDictionaryContainsKey" => h_key, "_CFDictionaryRemoveValue" => h_del, "_CFDictionaryGetCount" => a_count, "_CFDictionaryGetKeysAndValues" => h_all, "_CFTimeZoneCopySystem" => z_sys, "_CFTimeZoneCopyDefault" => z_sys, "_CFTimeZoneGetName" => z_name,
    "_CFURLCreateWithFileSystemPath" => u_path, "_CFURLCreateFromFileSystemRepresentation" => u_bytes, "_CFURLCopyFileSystemPath" => u_get, "_CFURLCopyPath" => u_get, "_CFURLGetFileSystemRepresentation" => u_rep, "_CFURLCreateWithString" => u_string, "_CFURLGetString" => u_text, "_CFURLCopyAbsoluteURL" => cf_retain, "_CFPreferencesCopyAppValue" => p_get, "_CFPreferencesSetAppValue" => p_set, "_CFPreferencesAppSynchronize" => yes, "_CFLocaleCopyCurrent" => loc, "_CFLocaleGetIdentifier" => ident, "_CFLocaleCopyPreferredLanguages" => langs,
    "_CFBundleGetMainBundle" => b_main, "_CFBundleGetInfoDictionary" => b_info, "_CFBundleGetValueForInfoDictionaryKey" => b_value, "_CFBundleGetIdentifier" => b_ident, "_CFBundleCopyBundleURL" => b_url, "_CFBundleCopyResourcesDirectoryURL" => b_res, "_CFBundleCopyExecutableURL" => b_exe, "_CFBundleCopyResourceURL" => b_find, "_CFBundleGetBundleWithIdentifier" => b_by, "_CFBundleGetFunctionPointerForName" => b_sym, "_CFBundleGetDataPointerForName" => b_sym,
    "_CGRectMake" => r_make, "_CGRectIntersection" => r_meet, "_NSIntersectionRect" => r_meet, "_CGRectUnion" => r_join, "_NSUnionRect" => r_join, "_CGRectInset" => r_inset, "_NSInsetRect" => r_inset, "_CGRectOffset" => r_move, "_NSOffsetRect" => r_move, "_CGRectIntegral" => r_whole, "_NSIntegralRect" => r_whole, "_CGRectContainsPoint" => r_has, "_NSPointInRect" => r_point, "_NSMouseInRect" => r_point, "_CGRectEqualToRect" => r_same, "_NSEqualRects" => r_same, "_CGRectIsEmpty" => r_empty, "_NSIsEmptyRect" => r_empty, "_CGRectIsNull" => r_empty, "_CGRectIsInfinite" => r_endless, "_CGPointEqualToPoint" => two_same, "_CGSizeEqualToSize" => two_same, "_CGRectIntersectsRect" => r_touch, "_NSIntersectsRect" => r_touch, "_CGRectContainsRect" => r_within, "_NSContainsRect" => r_within, "_CGRectStandardize" => r_whole, "_NSDivideRect" => r_split, "_CGRectDivide" => r_split,
    "_CGRectGetWidth" => g_w, "_CGRectGetHeight" => g_h, "_CGRectGetMinX" => g_x, "_CGRectGetMinY" => g_y, "_CGRectGetMidX" => g_mx, "_CGRectGetMidY" => g_my, "_CGRectGetMaxX" => g_rx, "_CGRectGetMaxY" => g_ry,
}] }
extern "sysv64" fn s_keep(_: usize, a: Id) -> Id { msg![Id; a, "copy"] }
extern "sysv64" fn ident(_: Id) -> Id { ns("en_US") }
