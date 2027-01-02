//! CoreText and the fonts of CoreGraphics: single letters by number, their places and outlines, and which fonts there are.
use crate::base::*;
use crate::c::T;
use crate::geo::*;
use crate::gfx::*;
use crate::objc::*;
use crate::{m, msg, table};
use crate::words::units;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

// ---- which fonts there are
/// One font in a file: where it lies, and what it is called.
#[derive(Clone, Debug)] pub struct Known { pub place: String, pub family: String, pub full: String, pub code: String, pub style: String, pub weight: f64, pub slant: bool, pub mono: bool }
static MEMORY: Mutex<Vec<&'static [u8]>> = Mutex::new(vec![]);
static MORE: Mutex<Vec<Known>> = Mutex::new(vec![]);
/// A place is `@number|file`, the number of the font in it, or `@number|#n` for one that a program gave us.
pub fn bytes(p: &str) -> Option<(Vec<u8>, u32)> { let (i, f) = match p.strip_prefix('@') { Some(p) => { let (i, f) = p.split_once('|')?; (i.parse().ok()?, f) } None => (0, p) }; if let Some(n) = f.strip_prefix('#') { return Some((MEMORY.lock().unwrap().get(n.parse::<usize>().ok()?)?.to_vec(), i)) } Some((std::fs::read(f).ok()?, i)) }
fn names(d: &[u8], i: u32, place: String) -> Option<Known> {
    let f = ttf_parser::Face::parse(d, i).ok()?; let all = f.names(); let name = |k: u16| (0..all.len()).filter_map(|n| all.get(n)).filter(|n| n.name_id == k && n.is_unicode()).max_by_key(|n| n.language_id == 0x409).and_then(|n| n.to_string());
    let family = name(16).or_else(|| name(1))?; let style = name(17).or_else(|| name(2)).unwrap_or("Regular".into()); let full = name(4).unwrap_or_else(|| format!("{family} {style}")); let code = name(6).unwrap_or_else(|| full.replace(' ', "-"));
    Some(Known { place, family, full, code, style, weight: heavy(f.weight().to_number()), slant: f.is_italic() || f.is_oblique(), mono: f.is_monospaced() })
}
/// From a hundred to nine hundred into what a Mac counts in.
fn heavy(w: u16) -> f64 { match w { 0..150 => -0.8, 150..250 => -0.6, 250..350 => -0.4, 350..450 => 0., 450..550 => 0.23, 550..650 => 0.3, 650..750 => 0.4, 750..850 => 0.56, _ => 0.62 } }
fn in_file(d: &[u8], f: &str) -> Vec<Known> { (0..ttf_parser::fonts_in_collection(d).unwrap_or(1)).filter_map(|i| names(d, i, format!("@{i}|{f}"))).collect() }
/// The fonts of this PC, read once when somebody asks.
fn here() -> &'static [Known] {
    static ALL: OnceLock<Vec<Known>> = OnceLock::new();
    ALL.get_or_init(|| { let mut v = vec![]; let dirs = if cfg!(windows) { vec![std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts", std::env::var("LOCALAPPDATA").unwrap_or_default() + "\\Microsoft\\Windows\\Fonts"] } else { vec!["/usr/share/fonts/truetype/dejavu".into()] };
        for d in dirs { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| ["ttf", "otf", "ttc", "otc"].iter().any(|k| x.eq_ignore_ascii_case(k))) && let Ok(b) = std::fs::read(&p) { v.extend(in_file(&b, &p.to_string_lossy())) } } } v })
}
/// What a Mac always has, under its own names, drawn with what comes closest here.
const ALIAS: [(&str, bool); 9] = [("Helvetica", false), ("Helvetica Neue", false), ("Arial", false), ("Menlo", true), ("Monaco", true), ("Courier New", true), ("Times New Roman", false), ("Georgia", false), (".AppleSystemUIFont", false)];
fn alias(n: &str) -> bool { let n = n.to_lowercase(); n.is_empty() || n.starts_with('.') || ["menlo", "monaco", "courier", "helvetica", "arial", "times", "georgia", "sf pro", "sf mono", "sfmono", "system"].iter().any(|a| n.starts_with(a)) }
/// The place of a font by any of its names.
pub fn place(n: &str, w: f64, slant: bool) -> Option<String> {
    let more = MORE.lock().unwrap().clone(); let l = n.to_lowercase(); let pick = |v: &[Known]| v.iter().find(|k| k.code.to_lowercase() == l && k.family.to_lowercase() != l || k.full.to_lowercase() == l && k.family.to_lowercase() != l).or_else(|| v.iter().filter(|k| k.family.to_lowercase() == l).min_by(|a, b| { let d = |k: &Known| (k.weight - w).abs() + if k.slant != slant { 2. } else { 0. }; d(a).total_cmp(&d(b)) })).map(|k| k.place.clone());
    pick(&more).or_else(|| if alias(n) { None } else { pick(here()) })
}
fn add(d: Vec<u8>) -> Vec<Known> { crate::gfx::NEW_FONTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let d: &'static [u8] = Box::leak(d.into_boxed_slice()); let n = { let mut m = MEMORY.lock().unwrap(); m.push(d); m.len() - 1 }; in_file(d, &format!("#{n}")) }
pub fn named_font(n: &str, size: f64) -> Font { let l = n.to_lowercase(); let w = if l.contains("bold") { 0.4 } else if l.contains("light") { -0.4 } else if l.contains("medium") { 0.23 } else { 0. }; let s = l.contains("italic") || l.contains("oblique"); let size = if size == 0. { 12. } else { size }; Font { family: place(n, w, s).unwrap_or(n.into()), size, weight: w, slant: s } }
fn known(f: &Font) -> Option<Known> { if !f.family.starts_with('@') { return None } static ALL: Mutex<Option<HashMap<String, Option<Known>>>> = Mutex::new(None); ALL.lock().unwrap().get_or_insert_default().entry(f.family.clone()).or_insert_with(|| { let (b, i) = bytes(&f.family)?; names(&b, i, f.family.clone()) }).clone() }
pub fn title(f: &Font) -> String { known(f).map_or_else(|| if f.family.is_empty() { ".AppleSystemUIFont".into() } else { f.family.clone() }, |k| k.family) }
fn style(f: &Font) -> String { known(f).map_or_else(|| match (f.weight >= 0.3, f.slant) { (true, true) => "Bold Italic", (true, _) => "Bold", (_, true) => "Italic", _ => "Regular" }.into(), |k| k.style) }
fn code(f: &Font) -> String { known(f).map_or_else(|| { let t = title(f).replace(' ', ""); let s = style(f).replace(' ', ""); if s == "Regular" { t } else if t.contains('-') { t } else { format!("{t}-{s}") } }, |k| k.code) }
fn mono(f: &Font) -> bool { f.main().is_some_and(|m| m.face.is_monospaced()) }
fn traits(f: &Font) -> u32 { f.slant as u32 | ((f.weight >= 0.3) as u32) << 1 | (mono(f) as u32) << 10 }
fn mk(f: Font) -> Id { put("NSFont", f) }

// ---- a font
extern "sysv64" fn by_name(n: Id, s: f64, _: usize) -> Id { let f = if is(n, "NSFontDescriptor") { let mut f = own::<Font>(n).clone(); if s != 0. { f.size = s } f } else { named_font(&text(n), s) }; mk(f) }
extern "sysv64" fn for_ui(k: u32, s: f64, _: Id) -> Id { let s = if s == 0. { match k { 1 | 5 => 11., 4 | 6 | 7 => 11., 27 | 28 => 9., _ => 13. } } else { s }; let w = if matches!(k, 3 | 5 | 28 | 15) { 0.4 } else { 0. }; mk(if k == 1 { named_font("Menlo", s) } else { Font::of(s, w) }) }
extern "sysv64" fn by_desc(d: Id, s: f64, _: usize) -> Id { let mut f = if d == 0 { Font::default() } else { own::<Font>(d).clone() }; if s != 0. { f.size = s } else if f.size == 0. { f.size = 12. } mk(f) }
extern "sysv64" fn by_graphics(g: Id, s: f64, _: usize, _: Id) -> Id { let mut f = font(g); f.size = if s == 0. { 12. } else { s }; mk(f) }
extern "sysv64" fn to_graphics(f: Id, _: *mut Id) -> Id { mk(font(f)) }
extern "sysv64" fn resized(f: Id, s: f64, _: usize, d: Id) -> Id { let mut f = font(f); if s != 0. { f.size = s } if d != 0 { let o = own::<Font>(d); if !o.family.is_empty() { f.family = o.family.clone() } f.weight = o.weight; f.slant = o.slant } mk(f) }
extern "sysv64" fn with_traits(f: Id, s: f64, _: usize, v: u32, m: u32) -> Id { let mut f = font(f); if s != 0. { f.size = s } let n = title(&f); if m & 1 != 0 { f.slant = v & 1 != 0 } if m & 2 != 0 { f.weight = if v & 2 != 0 { 0.4 } else { 0. } } if f.family.starts_with('@') { f.family = place(&n, f.weight, f.slant).unwrap_or(f.family) } mk(f) }
extern "sysv64" fn for_text(f: Id, s: Id, q: Range) -> Id {
    let f = font(f); let t: Vec<u16> = text(s).encode_utf16().skip(q.at).take(q.n).collect(); let t = String::from_utf16_lossy(&t); let Some(c) = t.chars().find(|c| !c.is_whitespace() && !c.is_control()) else { return mk(f) };
    if f.main().is_some_and(|m| m.face.glyph_index(c).is_some()) { return mk(f) }
    match f.places().into_iter().find(|p| Font { family: p.clone(), ..f.clone() }.main().is_some_and(|m| m.face.glyph_index(c).is_some())) { Some(p) => mk(Font { family: p, ..f }), None => mk(f) }
}
extern "sysv64" fn rise(f: Id) -> f64 { font(f).rise() } extern "sysv64" fn drop_by(f: Id) -> f64 { font(f).drop() } extern "sysv64" fn size(f: Id) -> f64 { font(f).size }
fn part(f: &Font, g: impl Fn(&ttf_parser::Face) -> f64) -> f64 { f.main().map_or(0., |m| g(&m.face) / m.em * f.size) }
extern "sysv64" fn gap(f: Id) -> f64 { part(&font(f), |f| f.line_gap() as f64) }
extern "sysv64" fn caps(f: Id) -> f64 { let f = font(f); let c = part(&f, |f| f.capital_height().unwrap_or(0) as f64); if c > 0. { c } else { f.size * 0.7 } } extern "sysv64" fn low(f: Id) -> f64 { let f = font(f); let c = part(&f, |f| f.x_height().unwrap_or(0) as f64); if c > 0. { c } else { f.size * 0.5 } }
extern "sysv64" fn under(f: Id) -> f64 { part(&font(f), |f| f.underline_metrics().map_or(-100., |m| m.position as f64)) } extern "sysv64" fn under_w(f: Id) -> f64 { part(&font(f), |f| f.underline_metrics().map_or(50., |m| m.thickness as f64)) }
extern "sysv64" fn lean(f: Id) -> f64 { font(f).main().map_or(0., |m| m.face.italic_angle() as f64) }
extern "sysv64" fn em(f: Id) -> u32 { font(f).main().map_or(1000, |m| m.em as u32) } extern "sysv64" fn count(f: Id) -> isize { font(f).main().map_or(0, |m| m.face.number_of_glyphs() as isize) }
extern "sysv64" fn whole(f: Id) -> Rect { let f = font(f); f.main().map_or(Rect::default(), |m| { let (b, k) = (m.face.global_bounding_box(), f.size / m.em); r(b.x_min as f64 * k, b.y_min as f64 * k, b.width() as f64 * k, b.height() as f64 * k) }) }
extern "sysv64" fn upright(_: Id) -> Turn { STILL }
extern "sysv64" fn signs(f: Id) -> u32 { traits(&font(f)) }
extern "sysv64" fn n_family(f: Id) -> Id { held(title(&font(f))) } extern "sysv64" fn n_code(f: Id) -> Id { held(code(&font(f))) } extern "sysv64" fn n_full(f: Id) -> Id { let f = font(f); held(known(&f).map_or_else(|| title(&f), |k| k.full)) }
extern "sysv64" fn n_any(f: Id, k: Id) -> Id { let k = text(k); let f = font(f); if k.contains("Family") { held(title(&f)) } else if k.contains("PostScript") { held(code(&f)) } else if k.contains("SubFamily") || k.contains("Style") { held(style(&f)) } else if k.contains("Full") { n_full(mk(f)) } else { 0 } }
extern "sysv64" fn n_shown(f: Id, k: Id, _: *mut Id) -> Id { n_any(f, k) }
fn tag(t: u32) -> ttf_parser::Tag { ttf_parser::Tag(t) }
extern "sysv64" fn piece(f: Id, t: u32, _: u32) -> Id { font(f).main().and_then(|m| m.face.raw_face().table(tag(t))).map_or(0, |d| put("NSData", d.to_vec())) }
extern "sysv64" fn pieces(f: Id, _: u32) -> Id { font(f).main().map_or(0, |m| put("NSArray", m.face.raw_face().table_records.into_iter().map(|r| r.tag.0 as usize).collect::<Arr>())) }
unsafe fn many<'a, X>(p: *const X, n: isize) -> &'a [X] { if p.is_null() || n <= 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n as usize) } } }
extern "sysv64" fn glyphs(f: Id, c: *const u16, o: *mut u16, n: isize) -> bool {
    let f = font(f); let Some(m) = f.main() else { return false }; let c = unsafe { many(c, n) }; let mut all = true; let mut i = 0;
    while i < c.len() { let (ch, w) = match char::decode_utf16(c[i..].iter().copied().take(2)).next() { Some(Ok(ch)) => (ch, ch.len_utf16()), _ => ('\u{fffd}', 1) }; let g = m.face.glyph_index(if ch == '\t' { ' ' } else { ch }).map_or(0, |g| g.0); if g == 0 && !ch.is_control() { all = false } unsafe { *o.add(i) = g; if w == 2 { *o.add(i + 1) = 0 } } i += w } all
}
extern "sysv64" fn by_title(f: Id, n: Id) -> u16 { let n = text(n); font(f).main().and_then(|m| m.face.glyph_index_by_name(&n)).map_or(0, |g| g.0) }
extern "sysv64" fn steps(f: Id, _: u32, g: *const u16, o: *mut Two, n: isize) -> f64 { let f = font(f); let mut s = 0.; for (i, g) in unsafe { many(g, n) }.iter().enumerate() { let a = f.step(*g); s += a; if !o.is_null() { unsafe { *o.add(i) = Two(a, 0.) } } } s }
fn around(f: &Font, g: u16) -> Rect { f.main().and_then(|m| { let b = m.face.glyph_bounding_box(ttf_parser::GlyphId(g))?; let k = f.size / m.em; Some(r(b.x_min as f64 * k, b.y_min as f64 * k, b.width() as f64 * k, b.height() as f64 * k)) }).unwrap_or_default() }
extern "sysv64" fn boxes(f: Id, _: u32, g: *const u16, o: *mut Rect, n: isize) -> Rect { let f = font(f); let mut s = Rect::default(); for (i, g) in unsafe { many(g, n) }.iter().enumerate() { let b = around(&f, *g); s = s.join(b); if !o.is_null() { unsafe { *o.add(i) = b } } } s }
extern "sysv64" fn outline(f: Id, g: u16, t: *const Turn) -> Id { let v = font(f).glyph(g, 0., 0.); if v.is_empty() { return 0 } put("__CGPath", if t.is_null() { v } else { moved(&v, unsafe { *t }) }) }
/// Letters by number, each at its own place.
fn paint(f: &Font, g: &[u16], at: &[Two], c: Id, col: Option<Rgba>) { let c = cx(c); let col = col.unwrap_or(c.s.fill); let m = c.s.at; c.save(); c.then(m); let mut v = vec![]; for (g, p) in g.iter().zip(at) { v.extend(f.glyph(*g, p.0, p.1)) } let w = c.s.letters; if matches!(w, 0 | 2) { c.fill_steps(&v, col, false) } if matches!(w, 1 | 2) { let (l, w) = (c.s.line, c.s.width); c.stroke_steps(&v, l, w) } c.restore() }
extern "sysv64" fn draw(f: Id, g: *const u16, at: *const Two, n: usize, c: Id) { let f = font(f); unsafe { paint(&f, many(g, n as isize), many(at, n as isize), c, None) } }
extern "sysv64" fn cascade(_: Id, _: Id) -> Id { new("NSArray") }
extern "sysv64" fn letters_of(_: Id) -> Id { msg![Id; named("NSCharacterSet").unwrap_or(0), "alphanumericCharacterSet"] }
extern "sysv64" fn features(_: Id) -> Id { 0 }
extern "sysv64" fn f_attr(f: Id, k: Id) -> Id { d_attr(f, k) }

// ---- descriptions of fonts
fn desc(f: Font) -> Id { put("NSFontDescriptor", f) }
extern "sysv64" fn describe(f: Id) -> Id { desc(font(f)) }
fn from_words(d: Id, mut f: Font) -> Font {
    let g = |k: &str| { let v = look(d, k); if v != 0 { v } else { 0 } };
    let t = [g("kCTFontTraitsAttribute"), g("NSCTFontTraitsAttribute")].into_iter().find(|v| *v != 0).unwrap_or(0); if t != 0 { let n = |k: &str| { let v = look(t, k); (v != 0).then(|| own::<Num>(v).f()) }; if let Some(s) = n("kCTFontSymbolicTrait") { let s = s as u32; f.slant = s & 1 != 0; f.weight = if s & 2 != 0 { 0.4 } else { 0. } } if let Some(w) = n("kCTFontWeightTrait") { f.weight = w } if let Some(s) = n("kCTFontSlantTrait") { f.slant = s != 0. } }
    let s = g("kCTFontStyleNameAttribute"); if s != 0 { let s = text(s).to_lowercase(); f.slant = s.contains("italic") || s.contains("oblique"); f.weight = if s.contains("bold") { 0.4 } else { 0. } }
    let s = g("kCTFontSizeAttribute"); if s != 0 { f.size = own::<Num>(s).f() }
    let n = ["kCTFontNameAttribute", "kCTFontFamilyNameAttribute", "NSFontNameAttribute", "NSFontFamilyAttribute"].iter().map(|k| g(k)).find(|v| *v != 0); if let Some(n) = n { let n = text(n); let size = f.size; let q = named_font(&n, size); f.family = place(&n, f.weight, f.slant).unwrap_or(n); f.weight = f.weight.max(q.weight); f.slant |= q.slant }
    let u = g("kCTFontURLAttribute"); if u != 0 { f.family = format!("@0|{}", crate::path::host(&crate::system::url_file(u)).to_string_lossy()) } f
}
extern "sysv64" fn d_words(d: Id) -> Id { desc(from_words(d, Font { size: 0., ..Default::default() })) }
extern "sysv64" fn d_named(n: Id, s: f64) -> Id { let mut f = named_font(&text(n), s); f.size = s; desc(f) }
extern "sysv64" fn d_more(o: Id, d: Id) -> Id { desc(from_words(d, own::<Font>(o).clone())) }
extern "sysv64" fn d_match(d: Id, _: Id) -> Id { desc(own::<Font>(d).clone()) }
extern "sysv64" fn d_matches(d: Id, _: Id) -> Id { let f = own::<Font>(d).clone(); let n = title(&f); let v: Arr = same_family(&n).into_iter().map(desc).collect(); if v.is_empty() { put("NSArray", vec![desc(f)]) } else { put("NSArray", v) } }
fn same_family(n: &str) -> Vec<Font> { let l = n.to_lowercase(); let more = MORE.lock().unwrap().clone(); let v: Vec<Font> = more.iter().chain(if alias(n) { &[] } else { here() }).filter(|k| k.family.to_lowercase() == l).map(|k| Font { family: k.place.clone(), size: 0., weight: k.weight, slant: k.slant }).collect(); if v.is_empty() && alias(n) { [(0., false), (0.4, false), (0., true), (0.4, true)].map(|(weight, slant)| Font { family: n.into(), size: 0., weight, slant }).to_vec() } else { v } }
extern "sysv64" fn d_attr(o: Id, k: Id) -> Id {
    let f = own::<Font>(o).clone(); let k = text(k);
    match k.as_str() {
        "kCTFontURLAttribute" => { let p = if f.family.starts_with('@') { f.family.clone() } else { f.places().into_iter().find(|p| bytes(p).is_some()).unwrap_or_default() }; let p = p.split_once('|').map_or(p.clone(), |p| p.1.into()); if p.is_empty() || p.starts_with('#') { 0 } else { retain(crate::system::file_url(&crate::path::mac(std::path::Path::new(&p)))) } }
        "kCTFontNameAttribute" => held(code(&f)), "kCTFontFamilyNameAttribute" => held(title(&f)), "kCTFontDisplayNameAttribute" => held(known(&f).map_or_else(|| title(&f), |k| k.full)), "kCTFontStyleNameAttribute" => held(style(&f)), "kCTFontSizeAttribute" => put("NSNumber", Num::F(f.size)), "kCTFontEnabledAttribute" => put("NSNumber", Num::B(true)),
        "kCTFontFormatAttribute" => put("NSNumber", Num::I(3)), "kCTFontTraitsAttribute" => the_traits(mk(f)), _ => 0
    }
}
extern "sysv64" fn d_words_of(o: Id) -> Id { let v = ["kCTFontNameAttribute", "kCTFontFamilyNameAttribute", "kCTFontStyleNameAttribute", "kCTFontURLAttribute", "kCTFontTraitsAttribute"].iter().map(|k| { let k = ns(*k); (k, d_attr(o, k)) }).filter(|p| p.1 != 0).collect(); retain(dict(v)) }
extern "sysv64" fn the_traits(f: Id) -> Id { let f = font(f); retain(dict(vec![(ns("kCTFontSymbolicTrait"), num(Num::I(traits(&f) as i64))), (ns("kCTFontWeightTrait"), num(Num::F(f.weight))), (ns("kCTFontSlantTrait"), num(Num::F(if f.slant { 0.07 } else { 0. }))), (ns("kCTFontWidthTrait"), num(Num::F(0.)))])) }
fn families() -> Vec<String> { let mut v: Vec<String> = MORE.lock().unwrap().iter().chain(here()).map(|k| k.family.clone()).chain(ALIAS.iter().filter(|a| !a.0.starts_with('.')).map(|a| a.0.into())).collect(); v.sort_by_key(|n| n.to_lowercase()); v.dedup(); v }
pub extern "sysv64" fn all_families() -> Id { put("NSArray", families().into_iter().map(held).collect::<Arr>()) }
extern "sysv64" fn all_codes() -> Id { put("NSArray", MORE.lock().unwrap().iter().chain(here()).map(|k| held(k.code.clone())).collect::<Arr>()) }
extern "sysv64" fn every(_: Id) -> Id { put("NSFontCollection", Vec::<Font>::new()) }
extern "sysv64" fn chosen(d: Id, _: Id) -> Id { put("NSFontCollection", items(d).into_iter().map(|o| own::<Font>(o).clone()).collect::<Vec<Font>>()) }
extern "sysv64" fn in_all(c: Id) -> Id {
    let w = own::<Vec<Font>>(c).clone();
    let v: Vec<Font> = if w.is_empty() { MORE.lock().unwrap().clone().iter().chain(here()).map(|k| Font { family: k.place.clone(), size: 0., weight: k.weight, slant: k.slant }).chain(ALIAS.iter().flat_map(|a| [0., 0.4].map(|weight| Font { family: a.0.into(), size: 0., weight, slant: false }))).collect() } else { w.iter().flat_map(|f| same_family(&title(f))).collect() };
    put("NSArray", v.into_iter().map(desc).collect::<Arr>())
}
fn take(d: Vec<u8>) -> Vec<Known> { let v = add(d); MORE.lock().unwrap().extend(v.iter().cloned()); v }
extern "sysv64" fn reg_url(u: Id, _: u32, _: *mut Id) -> bool { std::fs::read(crate::path::host(&crate::system::url_file(u))).is_ok_and(|b| !take(b).is_empty()) }
extern "sysv64" fn reg_urls(l: Id, _: u32, _: *mut Id) -> bool { items(l).into_iter().all(|u| reg_url(u, 0, std::ptr::null_mut())) }
extern "sysv64" fn reg_font(g: Id, _: *mut Id) -> bool { let f = font(g); if let Some(k) = known(&f) { MORE.lock().unwrap().push(k) } true }
extern "sysv64" fn yes() -> bool { true }
extern "sysv64" fn in_url(u: Id) -> Id { let p = crate::path::host(&crate::system::url_file(u)).to_string_lossy().into_owned(); let v = std::fs::read(&p).map_or(vec![], |b| in_file(&b, &p)); if v.is_empty() { 0 } else { put("NSArray", v.into_iter().map(|k| desc(Font { family: k.place, size: 0., weight: k.weight, slant: k.slant })).collect::<Arr>()) } }
extern "sysv64" fn in_data(d: Id) -> Id { add(raw(d)).into_iter().next().map_or(0, |k| desc(Font { family: k.place, size: 0., weight: k.weight, slant: k.slant })) }
extern "sysv64" fn in_datas(d: Id) -> Id { put("NSArray", add(raw(d)).into_iter().map(|k| desc(Font { family: k.place, size: 0., weight: k.weight, slant: k.slant })).collect::<Arr>()) }

// ---- the fonts of CoreGraphics
extern "sysv64" fn g_data(d: Id) -> Id { add(raw(d)).into_iter().next().map_or(0, |k| mk(Font { family: k.place, size: 1., weight: k.weight, slant: k.slant })) }
extern "sysv64" fn g_name(n: Id) -> Id { mk(named_font(&text(n), 1.)) }
fn unit(f: Id, g: impl Fn(&ttf_parser::Face) -> i32) -> i32 { font(f).main().map_or(0, |m| g(&m.face)) }
extern "sysv64" fn g_rise(f: Id) -> i32 { unit(f, |f| f.ascender() as i32) } extern "sysv64" fn g_drop(f: Id) -> i32 { unit(f, |f| f.descender() as i32) } extern "sysv64" fn g_gap(f: Id) -> i32 { unit(f, |f| f.line_gap() as i32) } extern "sysv64" fn g_caps(f: Id) -> i32 { unit(f, |f| f.capital_height().unwrap_or(0) as i32) } extern "sysv64" fn g_low(f: Id) -> i32 { unit(f, |f| f.x_height().unwrap_or(0) as i32) }
extern "sysv64" fn g_box(f: Id) -> Rect { font(f).main().map_or(Rect::default(), |m| { let b = m.face.global_bounding_box(); r(b.x_min as f64, b.y_min as f64, b.width() as f64, b.height() as f64) }) }
extern "sysv64" fn g_steps(f: Id, g: *const u16, n: usize, o: *mut i32) -> bool { let f = font(f); let Some(m) = f.main() else { return false }; for (i, g) in unsafe { many(g, n as isize) }.iter().enumerate() { unsafe { *o.add(i) = m.face.glyph_hor_advance(ttf_parser::GlyphId(*g)).unwrap_or(0) as i32 } } true }
extern "sysv64" fn g_boxes(f: Id, g: *const u16, n: usize, o: *mut Rect) -> bool { let f = font(f); let Some(m) = f.main() else { return false }; for (i, g) in unsafe { many(g, n as isize) }.iter().enumerate() { let b = m.face.glyph_bounding_box(ttf_parser::GlyphId(*g)).map_or(Rect::default(), |b| r(b.x_min as f64, b.y_min as f64, b.width() as f64, b.height() as f64)); unsafe { *o.add(i) = b } } true }
extern "sysv64" fn g_piece(f: Id, t: u32) -> Id { piece(f, t, 0) }
extern "sysv64" fn c_font(c: Id, f: Id) { let c = cx(c); let s = c.s.font.as_ref().map_or(12., |f| f.size); let mut f = font(f); f.size = s; c.s.font = Some(f) }
extern "sysv64" fn c_size(c: Id, s: f64) { let c = cx(c); c.s.font.get_or_insert_default().size = s }
extern "sysv64" fn c_mode(c: Id, m: i32) { cx(c).s.letters = m } extern "sysv64" fn c_turn(c: Id) -> Turn { cx(c).s.at } extern "sysv64" fn c_at(c: Id) -> Two { let t = cx(c).s.at; Two(t.4, t.5) }
extern "sysv64" fn c_show(c: Id, g: *const u16, at: *const Two, n: usize) { let f = cx(c).s.font.clone().unwrap_or_default(); unsafe { paint(&f, many(g, n as isize), many(at, n as isize), c, None) } }
extern "sysv64" fn c_row(c: Id, g: *const u16, n: usize) { let f = cx(c).s.font.clone().unwrap_or_default(); let g = unsafe { many(g, n as isize) }; let mut x = 0.; let at: Vec<Two> = g.iter().map(|g| { let p = Two(x, 0.); x += f.step(*g); p }).collect(); paint(&f, g, &at, c, None); let c = cx(c); c.s.at = Turn(1., 0., 0., 1., x, 0.).then(c.s.at) }
extern "sysv64" fn c_steps(c: Id, g: *const u16, w: *const Two, n: usize) { let f = cx(c).s.font.clone().unwrap_or_default(); let (g, w) = unsafe { (many(g, n as isize), many(w, n as isize)) }; let mut p = Two(0., 0.); let at: Vec<Two> = w.iter().map(|w| { let q = p; p = Two(p.0 + w.0, p.1 + w.1); q }).collect(); paint(&f, g, &at, c, None) }

// ---- lines of text
#[derive(Clone, Default)] struct Part { font: Font, color: Option<Rgba>, g: Vec<u16>, at: Vec<Two>, w: Vec<Two>, i: Vec<isize>, q: Range, look: Id, wide: f64 }
#[derive(Default)] struct Row { parts: Vec<Id>, q: Range, wide: f64, blank: f64 }
fn pt<'a>(o: Id) -> &'a mut Part { own(o) } fn rw<'a>(o: Id) -> &'a mut Row { own(o) }
/// Sets a piece of a text in letters, one part for each font in it.
fn set_row(a: Id, q: Range) -> Row {
    let t = text(a); let runs = if is(a, "NSAttributedString") { own::<Attr>(a).runs.clone() } else { vec![] }; let mut o = Row::default(); o.q = q; let mut u = 0; let mut x = 0.; let mut now: Option<Part> = None; let mut cache: HashMap<(Id, char), Font> = HashMap::new(); let mut blank = 0.;
    let close = |p: Option<Part>, o: &mut Row| if let Some(p) = p { if p.look != 0 { retain(p.look); } o.parts.push(put("__CTRun", p)) };
    for ch in t.chars() {
        let n = ch.len_utf16(); let i = u; u += n; if i < q.at { continue } if i >= q.at + q.n { break }
        let d = runs.iter().find(|r| i >= r.0 && i < r.0 + r.1).map_or(0, |r| r.2); let base = look(d, "NSFont");
        let f = cache.entry((base, ch)).or_insert_with(|| { let f = if base == 0 { Font { size: 12., ..Default::default() } } else { font(base) }; if ch.is_whitespace() || ch.is_control() || f.main().is_some_and(|m| m.face.glyph_index(ch).is_some()) { f } else { f.places().into_iter().map(|p| Font { family: p, ..f.clone() }).find(|q| q.main().is_some_and(|m| m.face.glyph_index(ch).is_some())).unwrap_or(f) } }).clone();
        if now.as_ref().is_none_or(|p| p.look != d || p.font != f) { close(now.take(), &mut o); let c = [look(d, "CTForegroundColor"), look(d, "NSColor")].into_iter().find(|c| *c != 0); let mut p = Part::default(); p.font = f.clone(); p.color = c.map(tint); p.q.at = i; p.look = d; now = Some(p) }
        let p = now.as_mut().unwrap(); let k = look(d, "NSKern"); let k = if k == 0 { 0. } else { own::<Num>(k).f() };
        let g = f.main().and_then(|m| m.face.glyph_index(if ch.is_whitespace() { ' ' } else { ch })).map_or(0, |g| g.0); let w = if ch == '\n' || ch == '\r' || ch == '\u{fe0f}' || ch == '\u{200b}' { 0. } else if ch == '\t' { f.step(g) * 4. } else { f.step(g) + k };
        p.g.push(g); p.at.push(Two(x, 0.)); p.w.push(Two(w, 0.)); p.i.push(i as isize); p.q.n += n; p.wide += w; x += w; if ch.is_whitespace() { blank += w } else { blank = 0. }
    }
    close(now, &mut o); o.wide = x; o.blank = blank; o
}
fn full(a: Id) -> Range { Range { at: 0, n: units(&text(a)) } }
extern "sysv64" fn l_new(a: Id) -> Id { put("__CTLine", set_row(a, full(a))) }
extern "sysv64" fn l_size(l: Id, a: *mut f64, d: *mut f64, g: *mut f64) -> f64 { let (mut u, mut v, mut w) = (0f64, 0f64, 0f64); for p in &rw(l).parts { let f = &pt(*p).font; u = u.max(f.rise()); v = v.max(f.drop()); w = w.max(part(f, |f| f.line_gap() as f64)) } unsafe { if !a.is_null() { *a = u } if !d.is_null() { *d = v } if !g.is_null() { *g = w } } rw(l).wide }
fn l_paint(l: Id, c: Id) { for p in &rw(l).parts { let p = pt(*p); paint(&p.font, &p.g, &p.at, c, p.color) } }
extern "sysv64" fn l_draw(l: Id, c: Id) { l_paint(l, c) }
extern "sysv64" fn l_parts(l: Id) -> Id { list(rw(l).parts.clone()) } extern "sysv64" fn l_count(l: Id) -> isize { rw(l).parts.iter().map(|p| pt(*p).g.len() as isize).sum() } extern "sysv64" fn l_range(l: Id) -> Range { rw(l).q } extern "sysv64" fn l_blank(l: Id) -> f64 { rw(l).blank }
extern "sysv64" fn l_offset(l: Id, i: isize, o: *mut f64) -> f64 { let l = rw(l); let x = l.parts.iter().flat_map(|p| { let p = pt(*p); p.i.iter().zip(&p.at) }).find(|(k, _)| **k >= i).map_or(l.wide, |(_, p)| p.0); if !o.is_null() { unsafe { *o = x } } x }
extern "sysv64" fn l_index(l: Id, p: Two) -> isize { let l = rw(l); for q in &l.parts { let q = pt(*q); for ((i, a), w) in q.i.iter().zip(&q.at).zip(&q.w) { if p.0 < a.0 + w.0 / 2. { return *i } } } (l.q.at + l.q.n) as isize }
extern "sysv64" fn l_box(l: Id, _: u64) -> Rect { let (mut a, mut d) = (0., 0.); let w = l_size(l, &mut a, &mut d, std::ptr::null_mut()); r(0., -d, w, a + d) }
extern "sysv64" fn l_ink(l: Id, _: Id) -> Rect { let mut b = Rect::default(); for p in &rw(l).parts { let p = pt(*p); for (g, a) in p.g.iter().zip(&p.at) { let q = around(&p.font, *g); if !q.empty() { b = b.join(r(q.x + a.0, q.y, q.w, q.h)) } } } b }
extern "sysv64" fn l_cut(l: Id, _: f64, _: u32, _: Id) -> Id { retain(l) } extern "sysv64" fn l_just(l: Id, _: f64, _: f64) -> Id { retain(l) } extern "sysv64" fn l_flush(l: Id, k: f64, w: f64) -> f64 { ((w - rw(l).wide) * k).max(0.) }
fn cut(n: usize, q: Range) -> std::ops::Range<usize> { let a = q.at.min(n); a..if q.n == 0 { n } else { (a + q.n).min(n) } }
unsafe fn give<X: Copy>(v: &[X], q: Range, o: *mut X) { let c = cut(v.len(), q); unsafe { std::ptr::copy_nonoverlapping(v[c.clone()].as_ptr(), o, c.len()) } }
extern "sysv64" fn r_count(o: Id) -> isize { pt(o).g.len() as isize } extern "sysv64" fn r_look(o: Id) -> Id { let p = pt(o); if p.look == 0 || look(p.look, "NSFont") == 0 || font(look(p.look, "NSFont")) != p.font { let d = dict(pairs(p.look)); set(d, ns("NSFont"), autorelease(mk(p.font.clone()))); let d = retain(d); if p.look != 0 { release(p.look) } p.look = d } p.look }
extern "sysv64" fn r_g(o: Id) -> usize { pt(o).g.as_ptr() as usize } extern "sysv64" fn r_at(o: Id) -> usize { pt(o).at.as_ptr() as usize } extern "sysv64" fn r_w(o: Id) -> usize { pt(o).w.as_ptr() as usize } extern "sysv64" fn r_i(o: Id) -> usize { pt(o).i.as_ptr() as usize }
extern "sysv64" fn r_gc(o: Id, q: Range, b: *mut u16) { unsafe { give(&pt(o).g, q, b) } } extern "sysv64" fn r_atc(o: Id, q: Range, b: *mut Two) { unsafe { give(&pt(o).at, q, b) } } extern "sysv64" fn r_wc(o: Id, q: Range, b: *mut Two) { unsafe { give(&pt(o).w, q, b) } } extern "sysv64" fn r_ic(o: Id, q: Range, b: *mut isize) { unsafe { give(&pt(o).i, q, b) } }
extern "sysv64" fn r_range(o: Id) -> Range { pt(o).q } extern "sysv64" fn r_state(_: Id) -> u32 { 0 }
extern "sysv64" fn r_size(o: Id, q: Range, a: *mut f64, d: *mut f64, g: *mut f64) -> f64 { let p = pt(o); unsafe { if !a.is_null() { *a = p.font.rise() } if !d.is_null() { *d = p.font.drop() } if !g.is_null() { *g = 0. } } p.w[cut(p.w.len(), q)].iter().map(|w| w.0).sum() }
extern "sysv64" fn r_draw(o: Id, c: Id, q: Range) { let p = pt(o); let k = cut(p.g.len(), q); paint(&p.font, &p.g[k.clone()], &p.at[k], c, p.color) }
// breaking a text into lines
extern "sysv64" fn t_new(a: Id) -> Id { put("__CTTypesetter", retain(a)) } extern "sysv64" fn t_new2(a: Id, _: Id) -> Id { t_new(a) }
fn fits(a: Id, from: usize, w: f64) -> usize {
    let t = text(a); let all = units(&t); let end = { let mut u = 0; let mut e = all; for c in t.chars() { if u >= from && c == '\n' { e = u + 1; break } u += c.len_utf16() } e }; let l = set_row(a, Range { at: from, n: end - from }); let (mut last, mut n) = (0, 0); let mut i = from; let skip: Vec<char> = { let mut u = 0; t.chars().filter(|c| { let k = u >= from; u += c.len_utf16(); k }).collect() }; let w_at: Vec<f64> = l.parts.iter().flat_map(|p| pt(*p).at.iter().zip(&pt(*p).w).map(|(a, w)| a.0 + w.0)).collect();
    for (k, c) in skip.iter().enumerate() { if i >= end { break } if w_at.get(k).is_some_and(|x| *x > w + 0.01) && !c.is_whitespace() { return if last > 0 { last } else { n.max(c.len_utf16()) } } i += c.len_utf16(); n += c.len_utf16(); if c.is_whitespace() || *c == '-' { last = n } } end - from
}
extern "sysv64" fn t_break(s: Id, from: isize, w: f64) -> isize { fits(*own::<Id>(s), from as usize, w) as isize } extern "sysv64" fn t_break2(s: Id, from: isize, w: f64, _: f64) -> isize { t_break(s, from, w) }
extern "sysv64" fn t_line(s: Id, q: Range) -> Id { let a = *own::<Id>(s); let n = full(a).n; put("__CTLine", set_row(a, Range { at: q.at, n: if q.n == 0 { n - q.at.min(n) } else { q.n } })) } extern "sysv64" fn t_line2(s: Id, q: Range, _: f64) -> Id { t_line(s, q) }
#[derive(Default)] struct Page { lines: Vec<Id>, at: Vec<Two>, q: Range }
fn pages(a: Id, q: Range, w: f64, h: f64) -> (Page, f64, f64) {
    let n = full(a).n; let end = if q.n == 0 { n } else { (q.at + q.n).min(n) }; let (mut i, mut y, mut wide) = (q.at, 0., 0f64); let mut p = Page::default(); p.q.at = q.at;
    while i < end { let k = fits(a, i, w).max(1).min(end - i); let l = put("__CTLine", set_row(a, Range { at: i, n: k })); let (mut u, mut d, mut g) = (0., 0., 0.); let ww = l_size(l, &mut u, &mut d, &mut g) - rw(l).blank; if y + u + d > h + 0.01 { release(l); break } p.at.push(Two(0., h - y - u)); p.lines.push(l); y += (u + d + g).ceil(); wide = wide.max(ww); i += k } p.q.n = i - q.at; (p, wide.ceil(), y)
}
extern "sysv64" fn f_hint(s: Id, q: Range, _: Id, w: f64, h: f64, o: *mut Range) -> Two { let k = |v: f64| if v <= 0. { 1e7 } else { v }; let (p, w, h) = pages(*own::<Id>(s), q, k(w), k(h)); if !o.is_null() { unsafe { *o = p.q } } drop(p); Two(w, h) }
extern "sysv64" fn f_new(s: Id, q: Range, path: Id, _: Id) -> Id { let b = bounds(own::<Vec<Step>>(path)); let (mut p, ..) = pages(*own::<Id>(s), q, b.w, b.h); for a in &mut p.at { a.0 += b.x; a.1 += b.y } put("__CTFrame", p) }
extern "sysv64" fn f_lines(f: Id) -> Id { list(own::<Page>(f).lines.clone()) } extern "sysv64" fn f_at(f: Id, q: Range, o: *mut Two) { unsafe { give(&own::<Page>(f).at, q, o) } } extern "sysv64" fn f_range(f: Id) -> Range { own::<Page>(f).q }
extern "sysv64" fn f_draw(f: Id, c: Id) { let p = own::<Page>(f); for (l, a) in p.lines.iter().zip(&p.at) { let k = cx(c); let m = k.s.at; k.s.at = Turn(1., 0., 0., 1., a.0, a.1); l_paint(*l, c); cx(c).s.at = m } }
extern "sysv64" fn kind(n: usize) -> usize { 7000 + n }
impl Drop for Row { fn drop(&mut self) { for p in &self.parts { release(*p) } } } impl Drop for Part { fn drop(&mut self) { if self.look != 0 { release(self.look) } } } impl Drop for Page { fn drop(&mut self) { for p in &self.lines { release(*p) } } }
pub fn begin() {
    class_with::<Row>("__CTLine", "NSObject", &[], &[]); class_with::<Part>("__CTRun", "NSObject", &[], &[]); class_with::<Id>("__CTTypesetter", "NSObject", &[], &[]); class_with::<Page>("__CTFrame", "NSObject", &[], &[]); class_with::<Vec<Font>>("NSFontCollection", "NSObject", &[], &[]);
    class_with::<Font>("NSFontDescriptor", "NSObject", &[m!("postscriptName", |s| -> Id { autorelease(held(code(own::<Font>(s)))) }), m!("pointSize", |s| -> f64 { own::<Font>(s).size }), m!("symbolicTraits", |s| -> u32 { traits(own::<Font>(s)) }), m!("objectForKey:", |s, k: Id| -> Id { autorelease(d_attr(s, k)) }), m!("fontAttributes", |s| -> Id { autorelease(d_words_of(s)) }), m!("fontDescriptorWithSymbolicTraits:", |s, t: u32| -> Id { let mut f = own::<Font>(s).clone(); f.slant = t & 1 != 0; f.weight = if t & 2 != 0 { 0.4 } else { 0. }; autorelease(desc(f)) }), m!("fontDescriptorWithSize:", |s, z: f64| -> Id { let mut f = own::<Font>(s).clone(); f.size = z; autorelease(desc(f)) }), m!("fontDescriptorWithFamily:", |s, n: Id| -> Id { let f = own::<Font>(s).clone(); let n = text(n); autorelease(desc(Font { family: place(&n, f.weight, f.slant).unwrap_or(n), ..f })) }), m!("fontDescriptorWithDesign:", |s, n: Id| -> Id { let mut f = own::<Font>(s).clone(); if text(n).contains("Mono") { f.family = "Menlo".into() } autorelease(desc(f)) }), m!("fontDescriptorByAddingAttributes:", |s, d: Id| -> Id { autorelease(d_more(s, d)) }), m!("matchingFontDescriptorWithMandatoryKeys:", |s, k: Id| -> Id { autorelease(retain(s)) })],
        &[m!("fontDescriptorWithName:size:", |c, n: Id, z: f64| -> Id { autorelease(d_named(n, z)) }), m!("fontDescriptorWithFontAttributes:", |c, d: Id| -> Id { autorelease(d_words(d)) })]);
    extend("NSFont", &[m!("fontDescriptor", |s| -> Id { autorelease(desc(own::<Font>(s).clone())) })], &[m!("fontWithDescriptor:size:", |c, d: Id, z: f64| -> Id { autorelease(by_desc(d, z, 0)) })]);
}
macro_rules! kinds { ($($f:ident $n:literal)*) => { $(extern "sysv64" fn $f() -> usize { kind($n) })* } }
kinds! { k_line 1 k_run 2 k_type 3 k_frame 4 k_framer 5 k_desc 6 k_cg 7 k_all 8 }
pub fn all() -> Vec<T> { vec![table! {
    "_CTFontCreateWithName" => by_name, "_CTFontCreateUIFontForLanguage" => for_ui, "_CTFontCreateWithNameAndOptions" => by_name, "_CTFontCreateWithFontDescriptor" => by_desc, "_CTFontCreateWithFontDescriptorAndOptions" => by_desc, "_CTFontCreateWithGraphicsFont" => by_graphics, "_CTFontCopyGraphicsFont" => to_graphics, "_CTFontCreateCopyWithAttributes" => resized, "_CTFontCreateCopyWithSymbolicTraits" => with_traits, "_CTFontCreateForString" => for_text, "_CTFontCreateForStringWithLanguage" => for_text,
    "_CTFontGetAscent" => rise, "_CTFontGetDescent" => drop_by, "_CTFontGetLeading" => gap, "_CTFontGetSize" => size, "_CTFontGetCapHeight" => caps, "_CTFontGetXHeight" => low, "_CTFontGetUnderlinePosition" => under, "_CTFontGetUnderlineThickness" => under_w, "_CTFontGetSlantAngle" => lean, "_CTFontGetUnitsPerEm" => em, "_CTFontGetGlyphCount" => count, "_CTFontGetBoundingBox" => whole, "_CTFontGetMatrix" => upright, "_CTFontGetSymbolicTraits" => signs, "_CTFontCopyTraits" => the_traits,
    "_CTFontCopyFamilyName" => n_family, "_CTFontCopyPostScriptName" => n_code, "_CTFontCopyFullName" => n_full, "_CTFontCopyDisplayName" => n_full, "_CTFontCopyName" => n_any, "_CTFontCopyLocalizedName" => n_shown, "_CTFontCopyTable" => piece, "_CTFontCopyAvailableTables" => pieces, "_CTFontGetGlyphsForCharacters" => glyphs, "_CTFontGetGlyphWithName" => by_title, "_CTFontGetAdvancesForGlyphs" => steps, "_CTFontGetBoundingRectsForGlyphs" => boxes, "_CTFontGetOpticalBoundsForGlyphs" => boxes, "_CTFontCreatePathForGlyph" => outline, "_CTFontDrawGlyphs" => draw,
    "_CTFontCopyDefaultCascadeListForLanguages" => cascade, "_CTFontCopyCharacterSet" => letters_of, "_CTFontCopyFeatures" => features, "_CTFontCopyFeatureSettings" => features, "_CTFontCopyVariation" => features, "_CTFontCopyVariationAxes" => features, "_CTFontCopyAttribute" => f_attr, "_CTFontCopyFontDescriptor" => describe,
    "_CTFontDescriptorCreateWithAttributes" => d_words, "_CTFontDescriptorCreateWithNameAndSize" => d_named, "_CTFontDescriptorCopyAttribute" => d_attr, "_CTFontDescriptorCopyLocalizedAttribute" => d_attr, "_CTFontDescriptorCopyAttributes" => d_words_of, "_CTFontDescriptorCreateMatchingFontDescriptor" => d_match, "_CTFontDescriptorCreateMatchingFontDescriptors" => d_matches, "_CTFontDescriptorCreateCopyWithAttributes" => d_more,
    "_CTFontCollectionCreateFromAvailableFonts" => every, "_CTFontCollectionCreateWithFontDescriptors" => chosen, "_CTFontCollectionCreateMatchingFontDescriptors" => in_all, "_CTFontManagerCopyAvailableFontFamilyNames" => all_families, "_CTFontManagerCopyAvailablePostScriptNames" => all_codes, "_CTFontManagerRegisterFontsForURL" => reg_url, "_CTFontManagerRegisterFontsForURLs" => reg_urls, "_CTFontManagerRegisterGraphicsFont" => reg_font, "_CTFontManagerUnregisterGraphicsFont" => yes, "_CTFontManagerUnregisterFontsForURL" => yes, "_CTFontManagerCreateFontDescriptorsFromURL" => in_url, "_CTFontManagerCreateFontDescriptorFromData" => in_data, "_CTFontManagerCreateFontDescriptorsFromData" => in_datas,
    "_CGFontCreateWithDataProvider" => g_data, "_CGFontCreateWithFontName" => g_name, "_CGFontGetUnitsPerEm" => em, "_CGFontGetNumberOfGlyphs" => count, "_CGFontGetAscent" => g_rise, "_CGFontGetDescent" => g_drop, "_CGFontGetLeading" => g_gap, "_CGFontGetCapHeight" => g_caps, "_CGFontGetXHeight" => g_low, "_CGFontGetFontBBox" => g_box, "_CGFontGetGlyphAdvances" => g_steps, "_CGFontGetGlyphBBoxes" => g_boxes, "_CGFontCopyTableForTag" => g_piece, "_CGFontCopyPostScriptName" => n_code, "_CGFontCopyFullName" => n_full, "_CGFontGetGlyphWithGlyphName" => by_title, "_CGFontCopyVariationAxes" => features, "_CGFontCopyVariations" => features,
    "_CGContextSetFont" => c_font, "_CGContextSetFontSize" => c_size, "_CGContextSetTextDrawingMode" => c_mode, "_CGContextGetTextMatrix" => c_turn, "_CGContextGetTextPosition" => c_at, "_CGContextShowGlyphsAtPositions" => c_show, "_CGContextShowGlyphs" => c_row, "_CGContextShowGlyphsWithAdvances" => c_steps,
    "_CTLineCreateWithAttributedString" => l_new, "_CTLineGetTypographicBounds" => l_size, "_CTLineDraw" => l_draw, "_CTLineGetGlyphRuns" => l_parts, "_CTLineGetGlyphCount" => l_count, "_CTLineGetStringRange" => l_range, "_CTLineGetTrailingWhitespaceWidth" => l_blank, "_CTLineGetOffsetForStringIndex" => l_offset, "_CTLineGetStringIndexForPosition" => l_index, "_CTLineGetBoundsWithOptions" => l_box, "_CTLineGetImageBounds" => l_ink, "_CTLineCreateTruncatedLine" => l_cut, "_CTLineCreateJustifiedLine" => l_just, "_CTLineGetPenOffsetForFlush" => l_flush,
    "_CTRunGetGlyphCount" => r_count, "_CTRunGetAttributes" => r_look, "_CTRunGetStatus" => r_state, "_CTRunGetGlyphsPtr" => r_g, "_CTRunGetGlyphs" => r_gc, "_CTRunGetPositionsPtr" => r_at, "_CTRunGetPositions" => r_atc, "_CTRunGetAdvancesPtr" => r_w, "_CTRunGetAdvances" => r_wc, "_CTRunGetStringIndicesPtr" => r_i, "_CTRunGetStringIndices" => r_ic, "_CTRunGetStringRange" => r_range, "_CTRunGetTypographicBounds" => r_size, "_CTRunGetTextMatrix" => upright, "_CTRunDraw" => r_draw,
    "_CTTypesetterCreateWithAttributedString" => t_new, "_CTTypesetterCreateWithAttributedStringAndOptions" => t_new2, "_CTTypesetterSuggestLineBreak" => t_break, "_CTTypesetterSuggestClusterBreak" => t_break, "_CTTypesetterSuggestLineBreakWithOffset" => t_break2, "_CTTypesetterCreateLine" => t_line, "_CTTypesetterCreateLineWithOffset" => t_line2,
    "_CTFramesetterCreateWithAttributedString" => t_new, "_CTFramesetterSuggestFrameSizeWithConstraints" => f_hint, "_CTFramesetterCreateFrame" => f_new, "_CTFrameGetLines" => f_lines, "_CTFrameGetLineOrigins" => f_at, "_CTFrameGetVisibleStringRange" => f_range, "_CTFrameGetStringRange" => f_range, "_CTFrameDraw" => f_draw,
    "_CTLineGetTypeID" => k_line, "_CTRunGetTypeID" => k_run, "_CTTypesetterGetTypeID" => k_type, "_CTFrameGetTypeID" => k_frame, "_CTFramesetterGetTypeID" => k_framer, "_CTFontDescriptorGetTypeID" => k_desc, "_CGFontGetTypeID" => k_cg, "_CTFontCollectionGetTypeID" => k_all,
}] }
