//! What apps fetch from the web. The system's own way does the work, with its certificates and its checks.
use crate::base::*;
use crate::objc::*;
use crate::{m, msg};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::*};

pub type Heads = Vec<(String, String)>;
pub struct Wish { pub how: String, pub url: String, pub heads: Heads, pub body: Vec<u8>, pub time: f64 }
/// Goes and gets it. `head` hears what comes first, `more` every piece after that; either may say that it is enough.
pub fn get(w: &Wish, head: &mut dyn FnMut(u32, &Heads) -> bool, more: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), i64> { sys::get(w, head, more) }

#[derive(Default)] struct Resp { url: Id, code: u32, heads: Heads }
#[derive(Default)] struct Conf { heads: Id, time: f64 }
#[derive(Default)] struct Sess { conf: Id, who: Id, on: Id }
#[derive(Default)] struct Job { sess: Id, ask: Id, then: Id, body: Id, kind: u8, n: usize, state: AtomicI64, stop: AtomicBool, resp: Id, err: Id, got: AtomicI64, all: AtomicI64, tag: Id }
fn jb<'a>(o: Id) -> &'a mut Job { own(o) }
fn head_of(h: &Heads, k: &str) -> Option<String> { h.iter().find(|h| h.0.eq_ignore_ascii_case(k)).map(|h| h.1.clone()) }
fn wish(ask: Id, sess: Id, body: Id) -> Wish {
    let mut heads: Heads = pairs(msg![Id; ask, "allHTTPHeaderFields"]).into_iter().map(|(k, v)| (text(k), text(v))).collect();
    let c = if sess != 0 { own::<Sess>(sess).conf } else { 0 }; if c != 0 { for (k, v) in pairs(own::<Conf>(c).heads) { let k = text(k); if head_of(&heads, &k).is_none() { heads.push((k, text(v))) } } }
    if head_of(&heads, "User-Agent").is_none() { heads.push(("User-Agent".into(), format!("{}/1 CFNetwork Darwin", crate::system::app_name()))) }
    let b = if body != 0 { body } else { msg![Id; ask, "HTTPBody"] }; let how = text(msg![Id; ask, "HTTPMethod"]);
    Wish { how: if how.is_empty() { "GET".into() } else { how }, url: text(msg![Id; ask, "URL"]), heads, body: if b != 0 { raw(b) } else { vec![] }, time: msg![f64; ask, "timeoutInterval"] }
}
fn failed(code: i64, url: &str) -> Id { let mut e = 0; error(&mut e, "NSURLErrorDomain", code, match code { -999 => "cancelled", -1001 => "The request timed out.", -1003 => "A server with the specified hostname could not be found.", -1004 => "Could not connect to the server.", -1009 => "The Internet connection appears to be offline.", -1202..=-1200 => "A secure connection to the server cannot be made.", -1002 | -1000 => "unsupported URL", _ => "The network connection was lost." }); let _ = url; retain(e) }
/// Says something to whoever asked, where they want to hear it.
fn hear(s: Id, f: crate::run::Job) { let on = own::<Sess>(s).on; if on != 0 && on == msg![Id; named("NSOperationQueue").unwrap(), "mainQueue"] { crate::run::on_main(f) } else { f() } }
fn go(t: Id) {
    let x = jb(t); if x.state.swap(0, SeqCst) != 1 { return } retain(t);
    std::thread::spawn(move || {
        let p = pool_push(); let x = jb(t); let w = wish(x.ask, x.sess, x.body); let s = x.sess; let who = own::<Sess>(s).who; let has = |n: &str| who != 0 && x.then == 0 && answers(who, sel(n));
        let (first, piece, wrote) = (has("URLSession:dataTask:didReceiveResponse:completionHandler:"), has("URLSession:dataTask:didReceiveData:"), has("URLSession:downloadTask:didWriteData:totalBytesWritten:totalBytesExpectedToWrite:"));
        let mut b: Vec<u8> = vec![]; let url = msg![Id; x.ask, "URL"]; let down = x.kind == 2;
        // what is downloaded goes into a file as it comes
        let path = format!("{}/ferry-{}-{}.tmp", crate::path::mac(&std::env::temp_dir()).trim_end_matches('/'), std::process::id(), x.n); let mut file = if down { std::fs::File::create(crate::path::host(&path)).ok() } else { None };
        let r = get(&w, &mut |code, h| {
            x.resp = put("NSHTTPURLResponse", Resp { url: retain(url), code, heads: h.clone() }); x.all.store(head_of(h, "Content-Length").and_then(|n| n.parse().ok()).unwrap_or(-1), SeqCst);
            if first && x.kind != 2 { hear(s, Box::new(move || { let f = handler(); msg![(); who, "URLSession:dataTask:didReceiveResponse:completionHandler:", s => Id, t => Id, jb(t).resp => Id, f => Id] })) }
            !x.stop.load(SeqCst)
        }, &mut |d| {
            let n = x.got.fetch_add(d.len() as i64, SeqCst) + d.len() as i64;
            if let Some(f) = &mut file { use std::io::Write; let _ = f.write_all(d); } else if piece { let d = put("NSData", d.to_vec()); hear(s, Box::new(move || { msg![(); who, "URLSession:dataTask:didReceiveData:", s => Id, t => Id, d => Id]; release(d) })) } else { b.extend(d) }
            if wrote { let (k, all) = (d.len() as i64, x.all.load(SeqCst)); hear(s, Box::new(move || msg![(); who, "URLSession:downloadTask:didWriteData:totalBytesWritten:totalBytesExpectedToWrite:", s => Id, t => Id, k => i64, n => i64, all => i64])) }
            !x.stop.load(SeqCst)
        });
        drop(file); let r = if x.stop.load(SeqCst) { Err(-999) } else { r }; x.err = r.err().map_or(0, |c| failed(c, &w.url)); x.state.store(3, SeqCst);
        if std::env::var_os("FERRY_TELL").is_some() { eprintln!("web: {} {} -> {}", w.how, w.url.split(['?', '#']).next().unwrap_or(""), if x.err != 0 { format!("{r:?}") } else { format!("{} with {} bytes", own::<Resp>(x.resp).code, x.got.load(SeqCst)) }) }
        let (err, resp, then) = (x.err, x.resp, x.then); let at = crate::system::file_url(&path); retain(at); let d = if err != 0 { 0 } else { put("NSData", b) };
        hear(s, Box::new(move || {
            if then != 0 { call(then, if err != 0 { 0 } else if down { at } else { d }, resp, err); }
            else if who != 0 { if err == 0 && down { let q = sel("URLSession:downloadTask:didFinishDownloadingToURL:"); if answers(who, q) { msg![(); who, "URLSession:downloadTask:didFinishDownloadingToURL:", s => Id, t => Id, at => Id] } } if answers(who, sel("URLSession:task:didCompleteWithError:")) { msg![(); who, "URLSession:task:didCompleteWithError:", s => Id, t => Id, err => Id] } }
            if down { let _ = std::fs::remove_file(crate::path::host(&path)); } release(at); if d != 0 { release(d) }
        }));
        release(t); pool_pop(p)
    });
}
/// An app says whether it wants the rest. It always gets it, and can stop the task itself.
extern "sysv64" fn go_on(_: Id, _: i64) {}
fn handler() -> Id { static B: std::sync::OnceLock<Id> = std::sync::OnceLock::new(); *B.get_or_init(|| still(go_on as *const () as usize)) }
fn task(s: Id, ask: Id, body: Id, then: Id, kind: u8) -> Id { static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1); retain(s); retain(ask); if body != 0 { retain(body); } let then = if then != 0 { msg![Id; then, "copy"] } else { 0 }; autorelease(put(match kind { 2 => "NSURLSessionDownloadTask", 1 => "NSURLSessionUploadTask", _ => "NSURLSessionDataTask" }, Job { sess: s, ask, body, then, kind, n: N.fetch_add(1, SeqCst), state: 1.into(), all: (-1).into(), ..Default::default() })) }
fn ask_for(u: Id) -> Id { msg![Id; named("NSURLRequest").unwrap(), "requestWithURL:", u => Id] }
fn at_once(ask: Id, r: *mut Id, e: *mut Id) -> Id { let w = wish(ask, 0, 0); let mut b = vec![]; let mut resp = 0; let url = msg![Id; ask, "URL"]; let x = get(&w, &mut |code, h| { resp = autorelease(put("NSHTTPURLResponse", Resp { url: retain(url), code, heads: h.clone() })); true }, &mut |d| { b.extend(d); true }); if !r.is_null() { unsafe { *r = resp } } match x { Ok(()) => data(b), Err(c) => { if !e.is_null() { unsafe { *e = autorelease(failed(c, &w.url)) } } 0 } } }

pub fn begin() {
    class_with::<Resp>("NSURLResponse", "NSObject", &[m!("URL", |s| -> Id { own::<Resp>(s).url }), m!("expectedContentLength", |s| -> i64 { head_of(&own::<Resp>(s).heads, "Content-Length").and_then(|n| n.parse().ok()).unwrap_or(-1) }), m!("MIMEType", |s| -> Id { head_of(&own::<Resp>(s).heads, "Content-Type").map_or(0, |t| ns(t.split(';').next().unwrap_or("").trim())) }), m!("textEncodingName", |s| -> Id { 0 }), m!("suggestedFilename", |s| -> Id { msg![Id; own::<Resp>(s).url, "lastPathComponent"] })], &[]);
    class("NSHTTPURLResponse", "NSURLResponse", &[m!("statusCode", |s| -> i64 { own::<Resp>(s).code as i64 }), m!("allHeaderFields", |s| -> Id { dict(own::<Resp>(s).heads.iter().map(|(k, v)| (ns(k.clone()), ns(v.clone()))).collect()) }), m!("valueForHTTPHeaderField:", |s, k: Id| -> Id { head_of(&own::<Resp>(s).heads, &text(k)).map_or(0, ns) })], &[m!("localizedStringForStatusCode:", |c, n: i64| -> Id { ns(match n { 200 => "no error", 404 => "not found", 500..=599 => "server error", _ => "error" }) })]);
    fn conf() -> Id { autorelease(put("NSURLSessionConfiguration", Conf { heads: 0, time: 60. })) }
    class_with::<Conf>("NSURLSessionConfiguration", "NSObject", &[m!("setHTTPAdditionalHeaders:", |s, d: Id| -> () { retain(d); own::<Conf>(s).heads = d }), m!("HTTPAdditionalHeaders", |s| -> Id { own::<Conf>(s).heads }), m!("setTimeoutIntervalForRequest:", |s, t: f64| -> () { own::<Conf>(s).time = t }), m!("timeoutIntervalForRequest", |s| -> f64 { own::<Conf>(s).time }), m!("setTimeoutIntervalForResource:", |s, t: f64| -> () {}), m!("setRequestCachePolicy:", |s, n: u64| -> () {}), m!("setURLCache:", |s, o: Id| -> () {}), m!("setHTTPCookieStorage:", |s, o: Id| -> () {}), m!("setHTTPShouldSetCookies:", |s, b: bool| -> () {}), m!("setHTTPCookieAcceptPolicy:", |s, n: u64| -> () {}), m!("setHTTPMaximumConnectionsPerHost:", |s, n: i64| -> () {}), m!("setURLCredentialStorage:", |s, o: Id| -> () {}), m!("setWaitsForConnectivity:", |s, b: bool| -> () {}), m!("setAllowsCellularAccess:", |s, b: bool| -> () {}), m!("setProtocolClasses:", |s, o: Id| -> () {}), m!("setConnectionProxyDictionary:", |s, o: Id| -> () {}), m!("setTLSMinimumSupportedProtocol:", |s, n: i32| -> () {}), m!("setTLSMinimumSupportedProtocolVersion:", |s, n: u16| -> () {}), m!("identifier", |s| -> Id { 0 }), m!("copyWithZone:", |s, z: usize| -> Id { retain(s) })],
        &[m!("defaultSessionConfiguration", |c| -> Id { conf() }), m!("ephemeralSessionConfiguration", |c| -> Id { conf() }), m!("backgroundSessionConfigurationWithIdentifier:", |c, i: Id| -> Id { conf() })]);
    class_with::<Job>("NSURLSessionTask", "NSObject", &[
        m!("resume", |s| -> () { go(s) }), m!("suspend", |s| -> () {}), m!("cancel", |s| -> () { jb(s).stop.store(true, SeqCst) }), m!("state", |s| -> i64 { jb(s).state.load(SeqCst) }), m!("taskIdentifier", |s| -> usize { jb(s).n }), m!("response", |s| -> Id { jb(s).resp }), m!("error", |s| -> Id { jb(s).err }), m!("originalRequest", |s| -> Id { jb(s).ask }), m!("currentRequest", |s| -> Id { jb(s).ask }), m!("countOfBytesReceived", |s| -> i64 { jb(s).got.load(SeqCst) }), m!("countOfBytesExpectedToReceive", |s| -> i64 { jb(s).all.load(SeqCst) }), m!("countOfBytesSent", |s| -> i64 { 0 }), m!("setPriority:", |s, p: f32| -> () {}), m!("priority", |s| -> f32 { 0.5 }), m!("setTaskDescription:", |s, t: Id| -> () { retain(t); jb(s).tag = t }), m!("taskDescription", |s| -> Id { jb(s).tag }), m!("cancelByProducingResumeData:", |s, b: Id| -> () { jb(s).stop.store(true, SeqCst); call(b, 0, 0, 0); })
    ], &[]);
    for (n, s) in [("NSURLSessionDataTask", "NSURLSessionTask"), ("NSURLSessionUploadTask", "NSURLSessionDataTask"), ("NSURLSessionDownloadTask", "NSURLSessionTask")] { class(n, s, &[], &[]); }
    class_with::<Sess>("NSURLSession", "NSObject", &[
        m!("configuration", |s| -> Id { own::<Sess>(s).conf }), m!("delegate", |s| -> Id { own::<Sess>(s).who }), m!("delegateQueue", |s| -> Id { own::<Sess>(s).on }), m!("setSessionDescription:", |s, t: Id| -> () {}), m!("invalidateAndCancel", |s| -> () {}), m!("finishTasksAndInvalidate", |s| -> () {}), m!("resetWithCompletionHandler:", |s, b: Id| -> () { call(b, 0, 0, 0); }), m!("flushWithCompletionHandler:", |s, b: Id| -> () { call(b, 0, 0, 0); }), m!("getAllTasksWithCompletionHandler:", |s, b: Id| -> () { call(b, list(vec![]), 0, 0); }),
        m!("dataTaskWithURL:", |s, u: Id| -> Id { task(s, ask_for(u), 0, 0, 0) }), m!("dataTaskWithRequest:", |s, r: Id| -> Id { task(s, r, 0, 0, 0) }), m!("dataTaskWithURL:completionHandler:", |s, u: Id, b: Id| -> Id { task(s, ask_for(u), 0, b, 0) }), m!("dataTaskWithRequest:completionHandler:", |s, r: Id, b: Id| -> Id { task(s, r, 0, b, 0) }),
        m!("uploadTaskWithRequest:fromData:", |s, r: Id, d: Id| -> Id { task(s, r, d, 0, 1) }), m!("uploadTaskWithRequest:fromData:completionHandler:", |s, r: Id, d: Id, b: Id| -> Id { task(s, r, d, b, 1) }),
        m!("downloadTaskWithURL:", |s, u: Id| -> Id { task(s, ask_for(u), 0, 0, 2) }), m!("downloadTaskWithRequest:", |s, r: Id| -> Id { task(s, r, 0, 0, 2) }), m!("downloadTaskWithURL:completionHandler:", |s, u: Id, b: Id| -> Id { task(s, ask_for(u), 0, b, 2) }), m!("downloadTaskWithRequest:completionHandler:", |s, r: Id, b: Id| -> Id { task(s, r, 0, b, 2) }),
    ], &[m!("sharedSession", |c| -> Id { static S: Mutex<Id> = Mutex::new(0); let mut s = S.lock().unwrap(); if *s == 0 { *s = put("NSURLSession", Sess { conf: retain(conf()), ..Default::default() }) } *s }), m!("sessionWithConfiguration:", |c, f: Id| -> Id { retain(f); autorelease(put("NSURLSession", Sess { conf: f, ..Default::default() })) }), m!("sessionWithConfiguration:delegate:delegateQueue:", |c, f: Id, d: Id, q: Id| -> Id { retain(f); if d != 0 { retain(d); } if q != 0 { retain(q); } autorelease(put("NSURLSession", Sess { conf: f, who: d, on: q })) })]);
    class("NSURLConnection", "NSObject", &[], &[m!("sendSynchronousRequest:returningResponse:error:", |c, a: Id, r: *mut Id, e: *mut Id| -> Id { at_once(a, r, e) }), m!("canHandleRequest:", |c, a: Id| -> bool { true }), m!("sendAsynchronousRequest:queue:completionHandler:", |c, a: Id, q: Id, b: Id| -> () { let s = msg![Id; named("NSURLSession").unwrap(), "sharedSession"]; let b = msg![Id; b, "copy"]; retain(a); let _ = (s, q); std::thread::spawn(move || { let (mut r, mut e) = (0, 0); let d = at_once(a, &mut r, &mut e); call(b, r, d, e); }); })]);
}

#[cfg(windows)]
mod sys {
    use super::*;
    use windows_sys::Win32::{Foundation::GetLastError, Networking::WinHttp::*};
    struct H(*mut core::ffi::c_void); impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn why() -> i64 { match unsafe { GetLastError() } { 12002 => -1001, 12007 => -1003, 12029 => -1004, 12030 | 12152 => -1005, 12005 | 12006 => -1002, 12037 | 12038 | 12044 | 12045 | 12175 => -1200, _ => -1005 } }
    pub fn get(q: &Wish, head: &mut dyn FnMut(u32, &Heads) -> bool, more: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), i64> { unsafe {
        let (kind, rest) = q.url.split_once("://").ok_or(-1002i64)?; let safe = match &kind.to_ascii_lowercase()[..] { "https" => true, "http" => false, _ => return Err(-1002) };
        let rest = rest.split('#').next().unwrap(); let cut = rest.find(['/', '?']).unwrap_or(rest.len()); let (host, path) = rest.split_at(cut); let host = host.rsplit('@').next().unwrap(); let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
        let (name, port) = match host.rsplit_once(':') { Some((h, p)) if !p.ends_with(']') => (h, p.parse().map_err(|_| -1000i64)?), _ => (host, if safe { 443 } else { 80 }) };
        let s = H(WinHttpOpen(std::ptr::null(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0)); let s = if s.0.is_null() { H(WinHttpOpen(std::ptr::null(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, std::ptr::null(), std::ptr::null(), 0)) } else { s }; if s.0.is_null() { return Err(why()) }
        let t = (q.time.clamp(1., 3600.) * 1000.) as i32; WinHttpSetTimeouts(s.0, t, t, t, t); let all = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
        let c = H(WinHttpConnect(s.0, w(name).as_ptr(), port, 0)); if c.0.is_null() { return Err(why()) }
        let r = H(WinHttpOpenRequest(c.0, w(&q.how).as_ptr(), w(&path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), if safe { WINHTTP_FLAG_SECURE } else { 0 })); if r.0.is_null() { return Err(why()) }
        if head_of(&q.heads, "Accept-Encoding").is_none() { WinHttpSetOption(r.0, WINHTTP_OPTION_DECOMPRESSION, &all as *const u32 as *const _, 4); }
        // nothing in a name or a value may begin a line of its own
        for (k, v) in &q.heads { if k.is_empty() || k.contains([':', '\r', '\n']) || v.contains(['\r', '\n']) || k.eq_ignore_ascii_case("Content-Length") || k.eq_ignore_ascii_case("Host") { continue } WinHttpAddRequestHeaders(r.0, w(&format!("{k}: {v}")).as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE); }
        let n = q.body.len() as u32; if WinHttpSendRequest(r.0, std::ptr::null(), 0, if n > 0 { q.body.as_ptr() as *const _ } else { std::ptr::null() }, n, n, 0) == 0 || WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 { return Err(why()) }
        let (mut code, mut l) = (0u32, 4u32); WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut code as *mut u32 as *mut _, &mut l, std::ptr::null_mut());
        let mut l = 0u32; WinHttpQueryHeaders(r.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, std::ptr::null(), std::ptr::null_mut(), &mut l, std::ptr::null_mut()); let mut b = vec![0u16; l as usize / 2 + 1]; WinHttpQueryHeaders(r.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, std::ptr::null(), b.as_mut_ptr() as *mut _, &mut l, std::ptr::null_mut());
        let h: Heads = String::from_utf16_lossy(&b).split("\r\n").filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect(); if !head(code, &h) { return Err(-999) }
        let mut b = vec![0u8; 65536]; loop { let mut n = 0; if WinHttpReadData(r.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut n) == 0 { return Err(why()) } if n == 0 { return Ok(()) } if !more(&b[..n as usize]) { return Err(-999) } }
    } }
}
#[cfg(not(windows))]
mod sys { use super::*; pub fn get(_: &Wish, _: &mut dyn FnMut(u32, &Heads) -> bool, _: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), i64> { Err(-1009) } }
