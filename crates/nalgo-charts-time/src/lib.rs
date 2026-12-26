//! UTC timestamps, dates and exchange time zones.

mod date;
mod timestamp;
mod zones;

pub use date::{Date, date};
pub use jiff::civil::{DateTime, Time, Weekday, datetime, time};
pub use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
pub use jiff::{Error, SignedDuration, Span, Unit, Zoned};
pub use timestamp::Timestamp;
pub use zones::{ist, ist_offset, utc};

const SECONDS_PER_DAY: i64 = 86_400;

/// A duration of `n` whole 24-hour days.
pub const fn days(n: i64) -> SignedDuration {
    SignedDuration::from_secs(n * SECONDS_PER_DAY)
}
