//! Everything resinote does that is not a window: HoYoLAB requests, the list of promo codes,
//! redeeming them, and the loop that keeps it all going. The platform supplies where secrets are
//! kept and how notifications are shown (see `worker::Platform`), so Android can share this.

pub mod api;
pub mod codes;
pub mod cookie;
pub mod lang;
pub mod redeem;
pub mod state;
pub mod worker;

pub fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}
