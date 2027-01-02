//! Pictures for files, folders and disks, drawn here.
use crate::appkit::inner::*;
use crate::base::*;
use crate::c::{S, T};
use crate::geo::*;
use crate::gfx::{Canvas, Font, Pic, Rgba, Step};
use crate::objc::*;
use crate::{m, msg, path, system, table};
use std::collections::HashMap;
use std::sync::Mutex;

/// 64 points wide, twice as fine. The lower left corner is zero.
fn paint(k: &str) -> tiny_skia::Pixmap {
    let mut c = Canvas::new(64, 64, 2.); let hex = |h: u32| -> Rgba { [(h >> 16 & 255) as f64 / 255., (h >> 8 & 255) as f64 / 255., (h & 255) as f64 / 255., 1.] };
    let fill = |c: &mut Canvas, l: &[Two], col: Rgba| { let mut v = vec![Step::To(l[0])]; v.extend(l[1..].iter().map(|p| Step::Line(*p))); v.push(Step::Shut); c.fill_steps(&v, col, false) };
    match k {
        "folder" => { c.round(r(5., 12., 54., 40.), 5., hex(0x3b95d9)); c.round(r(5., 30., 25., 26.), 5., hex(0x3b95d9)); c.round(r(5., 10., 54., 36.), 5., hex(0x62b6ef)); c.rect(r(10., 44.5, 44., 0.8), [1., 1., 1., 0.45]) }
        "disk" => { c.round(r(7., 14., 50., 36.), 7., hex(0x9aa1a9)); c.round(r(7., 16., 50., 34.), 7., hex(0xd7dbe0)); c.round(r(7., 14., 50., 12.), 6., hex(0xaeb5bd)); c.round(r(47., 18., 4., 4.), 2., hex(0x53c26b)) }
        "app" => { c.round(r(7., 7., 50., 50.), 12., hex(0xdfe3e8)); c.ring(r(7., 7., 50., 50.), 12., hex(0xb9c0c8), 1.); for (x, y) in [(20., 20.), (34., 20.), (20., 34.), (34., 34.)] { c.round(r(x, y, 10., 10.), 3., hex(0x8b95a1)) } }
        k => { let e = k.strip_prefix("doc.").unwrap_or(""); let page = [Two(13., 5.), Two(51., 5.), Two(51., 45.), Two(37., 59.), Two(13., 59.)]; let edge: Vec<Two> = page.iter().map(|p| Two(32. + (p.0 - 32.) * 1.035, 32. + (p.1 - 32.) * 1.025)).collect(); fill(&mut c, &edge, hex(0xbfc5cc)); fill(&mut c, &page, hex(0xfcfcfd)); fill(&mut c, &[Two(37., 59.), Two(37., 45.), Two(51., 45.)], hex(0xdde1e6));
            if e.is_empty() { for i in 0..5 { c.rect(r(19., 15. + i as f64 * 6., if i == 0 { 16. } else { 26. }, 1.6), hex(0xd3d8de)) } } else { let t = e.to_uppercase().chars().take(5).collect::<String>(); let f = Font::of(if t.len() > 4 { 9. } else { 11. }, 0.3); let w = f.width(&t); c.words(&t, &f, 32. - w / 2., 12., hex(0x7c8692)) } }
    }
    c.px.clone()
}
pub fn kind_icon(k: &str) -> Id { static ALL: Mutex<Option<HashMap<String, Id>>> = Mutex::new(None); if let Some(i) = ALL.lock().unwrap().get_or_insert_default().get(k) { return *i } let i = put("NSImage", Img { pix: put("__CGImage", Pic(Some(paint(k)))), size: Two(32., 32.), name: k.into(), ..Default::default() }); ALL.lock().unwrap().get_or_insert_default().insert(k.into(), i); i }
fn doc(e: &str) -> Id { kind_icon(&if e.is_empty() || e.len() > 5 || !e.chars().all(|c| c.is_ascii_alphanumeric()) { "doc".into() } else { format!("doc.{}", e.to_lowercase()) }) }
pub fn icon_of(p: &str) -> Id {
    let p = p.trim_end_matches('/'); let p = if p.is_empty() { "/" } else { p }; if system::volumes().iter().any(|v| v == p) { return kind_icon("disk") } let h = path::host(p); let end = p.rsplit('/').next().unwrap_or("").rsplit_once('.').map_or("", |x| x.1);
    if end == "app" { let d = std::fs::read(h.join("Contents").join("Info.plist")).map_or(0, |d| system::plist::read(&d)); let f = if d == 0 { 0 } else { msg![Id; d, "objectForKey:", ns("CFBundleIconFile") => Id] }; if f != 0 { let f = text(f); let f = if f.contains('.') { f } else { f + ".icns" }; if let Some(q) = std::fs::read(h.join("Contents").join("Resources").join(f)).ok().and_then(|d| image_of(&d)) { let mut i = img(q, 1.); i.size = Two(32., 32.); return autorelease(put("NSImage", i)) } } return kind_icon("app") }
    if h.is_dir() { kind_icon("folder") } else { doc(end) }
}
fn icon_for(t: &str) -> Id { match t { "public.folder" | "public.directory" | "'fldr'" => kind_icon("folder"), "public.volume" | "'hdsk'" => kind_icon("disk"), "com.apple.application-bundle" | "com.apple.application" | "'APPL'" | "app" => kind_icon("app"), t if t.contains('.') => { let u = named("UTType").map_or(0, |c| msg![Id; c, "typeWithIdentifier:", ns(t) => Id]); let e = if u == 0 { 0 } else { msg![Id; u, "preferredFilenameExtension"] }; doc(&if e == 0 { String::new() } else { text(e) }) } t if t.starts_with('\'') => kind_icon("doc"), t => doc(t) } }
pub fn begin() {
    extend("NSWorkspace", &[m!("iconForFile:", |s, p: Id| -> Id { icon_of(&text(p)) }), m!("iconForFiles:", |s, a: Id| -> Id { items(a).first().map_or(kind_icon("doc"), |p| icon_of(&text(*p))) }), m!("iconForFileType:", |s, t: Id| -> Id { icon_for(&text(t)) }), m!("iconForContentType:", |s, t: Id| -> Id { icon_for(&if t == 0 { String::new() } else { text(msg![Id; t, "identifier"]) }) })], &[]);
    extend("NSImage", &[m!("initWithIconRef:", |s, i: Id| -> Id { if i != 0 { let (a, b) = (own::<Img>(i), own::<Img>(s)); if a.pix != 0 { b.pix = retain(a.pix); b.held = Kept(b.pix) } b.size = a.size; b.name = a.name.clone() } s }), m!("initByReferencingFile:", |s, p: Id| -> Id { msg![Id; s, "initWithContentsOfFile:", p => Id] })], &[]);
}
// ---- Carbon's icons
fn by_code(c: u32) -> Id { match &c.to_be_bytes() { b"fldr" | b"ofld" | b"cfld" | b"desk" | b"docs" | b"apps" | b"sysf" | b"dtop" | b"home" | b"down" | b"root" => kind_icon("folder"), b"hdsk" | b"flpy" | b"cddr" | b"srvr" | b"rmov" | b"gusb" | b"grfl" => kind_icon("disk"), b"APPL" => kind_icon("app"), _ => kind_icon("doc") } }
extern "sysv64" fn get_icon(_: i16, _: u32, k: u32, o: *mut Id) -> i32 { unsafe { *o = by_code(k) } 0 }
extern "sysv64" fn icon_by(_: u32, k: u32, e: Id, m: Id, o: *mut Id) -> i32 { unsafe { *o = if e != 0 { doc(&text(e)) } else if m != 0 { kind_icon("doc") } else { by_code(k) } } 0 }
extern "sysv64" fn icon_done(_: Id) -> i32 { 0 }
extern "sysv64" fn icon_draw(c: Id, q: &Rect, _: i16, _: i16, _: usize, _: u32, i: Id) -> i32 { if i != 0 { draw_image(crate::gfx::cx(c), i, *q, None) } 0 }
extern "sysv64" fn file_icon(_: S) -> Id { kind_icon("doc") }
pub fn all() -> Vec<T> { let _ = file_icon as extern "sysv64" fn(S) -> Id; vec![table! { "_GetIconRef" => get_icon, "_GetIconRefFromTypeInfo" => icon_by, "_ReleaseIconRef" => icon_done, "_AcquireIconRef" => icon_done, "_PlotIconRefInContext" => icon_draw }] }
