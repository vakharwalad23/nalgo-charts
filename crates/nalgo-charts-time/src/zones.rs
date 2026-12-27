use std::sync::LazyLock;

use jiff::tz::{Offset, TimeZone};

const IST_NAME: &str = "Asia/Kolkata";
const IST_OFFSET_SECONDS: i32 = 19_800;

static IST: LazyLock<TimeZone> = LazyLock::new(|| {
    // India has kept +05:30 without daylight saving since 1945, so the fixed offset matches the
    // bundled rules for every date a chart shows
    TimeZone::get(IST_NAME).unwrap_or_else(|_| TimeZone::fixed(ist_offset()))
});

/// Indian Standard Time.
pub fn ist() -> &'static TimeZone {
    &IST
}

/// The +05:30 offset of Indian Standard Time.
pub fn ist_offset() -> Offset {
    // 19,800 seconds is inside jiff's offset range, so the hour-only fallback is never taken
    Offset::from_seconds(IST_OFFSET_SECONDS).unwrap_or(Offset::constant(5))
}

/// UTC as a time zone.
pub fn utc() -> &'static TimeZone {
    static UTC: TimeZone = TimeZone::UTC;
    &UTC
}

#[cfg(test)]
mod tests {
    use crate::date;

    use super::*;
    use crate::Timestamp;

    #[test]
    fn ist_is_the_named_zone_at_plus_five_thirty() {
        assert_eq!(ist().iana_name(), Some(IST_NAME));
        let t: Timestamp = "2026-11-21T11:46:41Z".parse().unwrap();
        assert_eq!(t.datetime_in(ist()), date(2026, 11, 21).at(17, 16, 41, 0));
        assert_eq!(ist().to_offset(t.to_jiff()), ist_offset());
    }

    #[test]
    fn new_york_daylight_saving_follows_the_bundled_rules() {
        let ny = TimeZone::get("America/New_York").unwrap();
        let before: Timestamp = "2026-10-31T12:00:00Z".parse().unwrap();
        let after: Timestamp = "2026-11-02T12:00:00Z".parse().unwrap();
        assert_eq!(ny.to_offset(before.to_jiff()).seconds(), -4 * 3600);
        assert_eq!(ny.to_offset(after.to_jiff()).seconds(), -5 * 3600);
    }
}
