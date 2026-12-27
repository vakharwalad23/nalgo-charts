//! Moments, calendar dates and time zones for charts, with no time zone data and no clock of
//! their own. A [`Zone`] is a table of UTC offset changes the host fills in.

mod date;
#[cfg(feature = "zones")]
mod named;
mod timestamp;
mod zone;

pub use date::Date;
pub use timestamp::Timestamp;
pub use zone::{Local, Zone, ZoneError};

/// Milliseconds in a day of 24 hours.
pub const DAY_MS: i64 = 86_400_000;
