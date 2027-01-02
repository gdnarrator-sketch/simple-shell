//! Choosing a day and a time (NSDatePicker): a field whose numbers are clicked and changed with the arrows or by typing, or a month to click in.
use crate::{appkit::{inner::*, v}, base::*, geo::*, m, msg, objc::*, tool::{joined, parts}};
const WHAT: usize = 81; const STYLE: usize = 82; const TYPED: usize = 83;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
fn what(s: Id) -> usize { let k = get_assoc(s, WHAT); if k == 0 { 0xe0 } else { k & 0xff } }
/// What stands in the field, and which number each piece is (0 for what lies between).
fn pieces(s: Id) -> Vec<(String, usize)> {
    let p = parts(v(s).val).0; let k = what(s); let mut o = vec![];
    if k & 0xc0 != 0 { o.push((format!("{}", p[2]), 2)); o.push(("/".into(), 0)); if k & 0x20 != 0 { o.push((format!("{}", p[3]), 3)); o.push(("/".into(), 0)) } o.push((format!("{}", p[1]), 1)) }
    if k & 0x0c != 0 { if !o.is_empty() { o.push((", ".into(), 0)) } o.push((format!("{}", (p[4] + 11) % 12 + 1), 4)); o.push((":".into(), 0)); o.push((format!("{:02}", p[5]), 5)); if k & 2 != 0 { o.push((":".into(), 0)); o.push((format!("{:02}", p[6]), 6)) } o.push((" ".into(), 0)); o.push((if p[4] < 12 { "AM" } else { "PM" }.into(), 7)) } o
}
fn places(s: Id) -> Vec<(Rect, String, usize)> { let f = v(s).font.clone(); let b = bounds(s); let mut x = 8.; pieces(s).into_iter().map(|(t, n)| { let w = f.width(&t); let q = (r(x, b.h / 2. - 9., w, 18.), t, n); x += w; q }).collect() }
fn put_in(s: Id, t: f64, tell: bool) { let x = v(s); let t = t.clamp(if x.min == 0. { f64::MIN } else { x.min }, if x.max == 0. { f64::MAX } else { x.max }); if t != x.val { x.val = t; dirty(s); if tell { fire(s) } } }
fn step(s: Id, by: i64) {
    let x = v(s); let mut p = parts(x.val); let n = x.state as usize; let days = |y: i64, m: i64| { let (y2, m2) = if m == 12 { (y + 1, 1) } else { (y, m + 1) }; crate::os::days(y2, m2, 1) - crate::os::days(y, m, 1) };
    match n { 1 => p.0[1] += by, 2 => p.0[2] = (p.0[2] - 1 + by).rem_euclid(12) + 1, 3 => p.0[3] = (p.0[3] - 1 + by).rem_euclid(days(p.0[1], p.0[2])) + 1, 4 => p.0[4] = (p.0[4] + by).rem_euclid(24), 5 => p.0[5] = (p.0[5] + by).rem_euclid(60), 6 => p.0[6] = (p.0[6] + by).rem_euclid(60), 7 => p.0[4] = (p.0[4] + 12) % 24, _ => return }
    p.0[3] = p.0[3].min(days(p.0[1], p.0[2])); put_in(s, joined(&p), true)
}
fn typed(s: Id, n: i64) {
    let x = v(s); let k = x.state as usize; let long = if k == 1 { 9999 } else { 99 }; let mut t = get_assoc(s, TYPED) as i64 * 10 + n; if t > long { t = n } set_assoc(s, TYPED, t as usize, 0); let mut p = parts(x.val);
    match k { 1 if t > 999 => p.0[1] = t, 2 if (1..=12).contains(&t) => p.0[2] = t, 3 if (1..=31).contains(&t) => p.0[3] = t, 4 if t < 24 => p.0[4] = if t <= 12 && p.0[4] >= 12 { t % 12 + 12 } else { t % if t == 12 { 12 } else { 24 } }, 5 if t < 60 => p.0[5] = t, 6 if t < 60 => p.0[6] = t, _ => return } put_in(s, joined(&p), true)
}
fn grid(s: Id) -> bool { get_assoc(s, STYLE) == 1 }
/// The days of the month on show, each with its place.
fn month(s: Id) -> (String, Vec<(Rect, i64)>) { let p = parts(v(s).val).0; let b = bounds(s); let first = crate::os::days(p[1], p[2], 1); let off = (first + 4).rem_euclid(7); let (y2, m2) = if p[2] == 12 { (p[1] + 1, 1) } else { (p[1], p[2] + 1) }; let n = crate::os::days(y2, m2, 1) - first; let w = b.w / 7.; (format!("{} {}", MONTHS[(p[2] - 1) as usize], p[1]), (1..=n).map(|d| { let i = d - 1 + off; (r((i % 7) as f64 * w, b.h - 60. - (i / 7) as f64 * 17., w, 17.), d) }).collect()) }
pub fn begin() {
    class("NSDatePicker", "NSControl", &[
        m!("initWithFrame:", |s, f: Rect| -> Id { let x = v(s); x.f = f; x.val = now(); x.state = 0; x.font = crate::gfx::Font::of(13., 0.); s }), m!("isFlipped", |s| -> bool { false }), m!("acceptsFirstResponder", |s| -> bool { !v(s).off }),
        m!("dateValue", |s| -> Id { autorelease(put("NSDate", v(s).val)) }), m!("setDateValue:", |s, d: Id| -> () { if d != 0 { put_in(s, *own::<f64>(d), false) } }), m!("objectValue", |s| -> Id { autorelease(put("NSDate", v(s).val)) }), m!("setObjectValue:", |s, d: Id| -> () { if d != 0 && is(d, "NSDate") { put_in(s, *own::<f64>(d), false) } }),
        m!("minDate", |s| -> Id { if v(s).min == 0. { 0 } else { autorelease(put("NSDate", v(s).min)) } }), m!("setMinDate:", |s, d: Id| -> () { v(s).min = if d == 0 { 0. } else { *own::<f64>(d) } }), m!("maxDate", |s| -> Id { if v(s).max == 0. { 0 } else { autorelease(put("NSDate", v(s).max)) } }), m!("setMaxDate:", |s, d: Id| -> () { v(s).max = if d == 0 { 0. } else { *own::<f64>(d) } }),
        m!("datePickerElements", |s| -> u64 { what(s) as u64 }), m!("setDatePickerElements:", |s, k: u64| -> () { set_assoc(s, WHAT, k as usize | 0x100, 0); relay(s); dirty(s) }), m!("datePickerStyle", |s| -> u64 { get_assoc(s, STYLE) as u64 }), m!("setDatePickerStyle:", |s, k: u64| -> () { set_assoc(s, STYLE, k as usize, 0); relay(s); dirty(s) }), m!("datePickerMode", |s| -> u64 { 0 }), m!("setDatePickerMode:", |s, k: u64| -> () {}),
        m!("setCalendar:", |s, o: Id| -> () {}), m!("setLocale:", |s, o: Id| -> () {}), m!("setTimeZone:", |s, o: Id| -> () {}), m!("setBezeled:", |s, b: bool| -> () {}), m!("setBordered:", |s, b: bool| -> () {}), m!("setDrawsBackground:", |s, b: bool| -> () {}), m!("setBackgroundColor:", |s, o: Id| -> () {}), m!("setTextColor:", |s, o: Id| -> () {}), m!("setPresentsCalendarOverlay:", |s, b: bool| -> () {}), m!("timeInterval", |s| -> f64 { 0. }), m!("setTimeInterval:", |s, t: f64| -> () {}),
        m!("intrinsicContentSize", |s| -> Two { if grid(s) { Two(139., 148.) } else { let w: f64 = pieces(s).iter().map(|p| v(s).font.width(&p.0)).sum(); Two((w + 16.).ceil() + if get_assoc(s, STYLE) == 0 { 19. } else { 0. }, 24.) } }),
        m!("drawRect:", |s, q: Rect| -> () { let (x, c, b) = (v(s), now_cx(), bounds(s)); let f = x.font.clone(); let ink = gray(if x.off { 0.3 } else { 0.85 });
            if grid(s) { let small = crate::gfx::Font::of(11., 0.); let (t, l) = month(s); draw_label(c, &t, &crate::gfx::Font::of(12., 0.4), r(4., b.h - 22., b.w - 8., 18.), 1, ink); for (i, d) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() { draw_label(c, d, &small, r(i as f64 * b.w / 7., b.h - 42., b.w / 7., 16.), 1, gray(0.5)) } let now = parts(x.val).0[3]; for (q, d) in l { if d == now { c.round(r(q.x + q.w / 2. - 8.5, q.y, 17., 17.), 8.5, accent()) } draw_label(c, &d.to_string(), &small, q, 1, if d == now { [1.; 4] } else { ink }) } return }
            let w = if get_assoc(s, STYLE) == 0 { b.w - 19. } else { b.w }; let e = r(0., 0., w, b.h); c.round(e, 6., crate::appkit::two([1.; 4], [1., 1., 1., 0.08])); c.ring(e, 6., gray(0.15), 1.); let on = x.win != 0 && msg![Id; x.win, "firstResponder"] == s;
            for (q, t, n) in places(s) { let here = on && n != 0 && n as i64 == x.state; if here { c.round(q.inset(-1.5, 1.), 3., accent()) } draw_label(c, &t, &f, r(q.x - 4., q.y, q.w + 8., q.h), 1, if here { [1.; 4] } else { ink }) }
            if get_assoc(s, STYLE) == 0 { let a = r(b.w - 15., b.h / 2. - 11., 15., 22.); c.round(a, 5., gray(0.1)); for k in [1., -1.] { let (m, y) = (a.x + 7.5, b.h / 2. + k * 5.5); c.stroke_steps(&[crate::gfx::Step::To(Two(m - 3., y - k * 1.5)), crate::gfx::Step::Line(Two(m, y + k * 1.5)), crate::gfx::Step::Line(Two(m + 3., y - k * 1.5))], ink, 1.4) } } }),
        m!("mouseDown:", |s, e: Id| -> () { let x = v(s); if x.off { return } let p = to_win(s).back().at(own::<Event>(e).at); msg![bool; x.win, "makeFirstResponder:", s => Id]; set_assoc(s, TYPED, 0, 0);
            if grid(s) { if p.1 > bounds(s).h - 24. { x.state = 2; let back = p.0 < bounds(s).w / 2.; let q = parts(x.val).0; step(s, if back { -1 } else { 1 }); if back && q[2] == 1 { x.state = 1; step(s, -1) } else if !back && q[2] == 12 { x.state = 1; step(s, 1) } return } if let Some((_, d)) = month(s).1.into_iter().find(|q| q.0.has(p)) { let mut q = parts(x.val); q.0[3] = d; put_in(s, joined(&q), true) } return }
            let l = places(s); if get_assoc(s, STYLE) == 0 && p.0 > bounds(s).w - 17. { if x.state == 0 { x.state = l.first().map_or(0, |q| q.2 as i64) } step(s, if p.1 > bounds(s).h / 2. { 1 } else { -1 }) } else if let Some(q) = l.iter().filter(|q| q.2 != 0).min_by_key(|q| ((q.0.x + q.0.w / 2. - p.0).abs() * 8.) as i64) { x.state = q.2 as i64 } dirty(s) }),
        m!("keyDown:", |s, e: Id| -> () { let d = own::<Event>(e).clone(); let l: Vec<i64> = places(s).iter().filter(|q| q.2 != 0).map(|q| q.2 as i64).collect(); let at = l.iter().position(|n| *n == v(s).state).unwrap_or(0);
            match d.code { 126 => step(s, 1), 125 => step(s, -1), 123 => { v(s).state = l[at.saturating_sub(1)]; set_assoc(s, TYPED, 0, 0) } 124 => { v(s).state = l[(at + 1).min(l.len() - 1)]; set_assoc(s, TYPED, 0, 0) } _ => match d.text.chars().next() { Some(c) if c.is_ascii_digit() => typed(s, c as i64 - 48), Some('a' | 'p' | 'A' | 'P') if v(s).state == 7 => step(s, 1), _ => event_to(v(s).sup, "keyDown:", e) } } dirty(s) }),
    ], &[]);
    if named("NSDatePickerCell").is_none() { class("NSDatePickerCell", "NSObject", &[], &[]); }
}
