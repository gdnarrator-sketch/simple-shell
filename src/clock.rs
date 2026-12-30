//! The time, here and now. Our own apps that run in a sealed box have no clock, so they ask the shell.
use chrono::{DateTime, Duration, NaiveDateTime};

pub fn millis() -> i64 {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::now();
    #[cfg(not(target_arch = "wasm32"))]
    chrono::Utc::now().timestamp_millis()
}
/// Seconds this place is ahead of the world's time at a moment.
pub fn zone(at: i64) -> i32 {
    #[cfg(target_arch = "wasm32")]
    return crate::guest::zone(at);
    #[cfg(not(target_arch = "wasm32"))]
    {
        use chrono::{Offset, TimeZone};
        chrono::Local.timestamp_opt(at, 0).single().map_or(0, |t| t.offset().fix().local_minus_utc())
    }
}
/// A moment, given in seconds, as the clock on the wall shows it.
pub fn at(t: i64) -> NaiveDateTime {
    DateTime::from_timestamp(t, 0).unwrap_or_default().naive_utc() + Duration::seconds(zone(t) as i64)
}
pub fn now() -> NaiveDateTime {
    let m = millis();
    at(m.div_euclid(1000)) + Duration::milliseconds(m.rem_euclid(1000))
}
