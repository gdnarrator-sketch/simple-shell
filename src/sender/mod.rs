//! iSender: private messages without anybody's server. It speaks Nostr, so what is written travels over public relays
//! that see nothing but closed envelopes.
pub mod crypt;
pub mod engine;
pub mod guard;
pub mod pics;
pub mod shop;
pub mod town;
pub mod wire;
use engine::{default_relays, Engine, Note, Options};
use std::sync::{Arc, Mutex};

/// There is one account per person, so there is one engine, whoever asks for it: the window, Settings or setup.
static ONE: Mutex<Option<Arc<Engine>>> = Mutex::new(None);
/// Starts it, or gives back the one that runs.
pub fn open(wake: impl Fn(Option<Note>) + Send + 'static) -> Arc<Engine> {
    let mut o = ONE.lock().unwrap();
    o.get_or_insert_with(|| {
        let ask = |u: &str| crate::plat::ask(u, 2 << 20);
        Arc::new(Engine::start(Options { dir: crate::config::dir().join("isender"), relays: default_relays(), vault: "isender", quick: false, downloads: None, fetch: Some(ask) }, wake))
    })
    .clone()
}
pub fn get() -> Option<Arc<Engine>> {
    ONE.lock().unwrap().clone()
}
/// Something to look at instead of a real account, for pictures and tests.
pub fn pretend(v: engine::View) -> Arc<Engine> {
    let e = Arc::new(Engine::pretend(v));
    *ONE.lock().unwrap() = Some(e.clone());
    e
}
/// Which engine counts, inside of the sealed Settings.
pub fn put(e: Option<Arc<Engine>>) {
    *ONE.lock().unwrap() = e
}
/// Whether somebody has an account on this computer.
pub fn known() -> bool {
    crate::vault::get("isender").is_some()
}
/// Sends what is still on its way, and ends.
pub fn close() {
    if let Some(e) = ONE.lock().unwrap().take() {
        e.send(engine::Do::Quit);
        e.wait()
    }
}
