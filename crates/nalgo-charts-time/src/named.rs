use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::Zone;

impl Zone {
    /// The zone of an IANA name such as `America/New_York`, with its changes between two moments
    /// in ms since the epoch; `None` for a name the system and the bundled data do not know.
    pub fn named(name: &str, from_ms: i64, to_ms: i64) -> Option<Self> {
        let zone = TimeZone::get(name).ok()?;
        let from = Timestamp::from_millisecond(from_ms).ok()?;
        let changes = zone
            .following(from)
            .map(|t| (t.timestamp().as_millisecond(), t.offset().seconds()))
            .take_while(|(at, _)| *at < to_ms)
            .collect();
        Self::new(zone.to_offset(from).seconds(), changes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DAY_MS;

    // 2020-01-01 and 2030-01-01
    const FROM: i64 = 1_577_836_800_000;
    const TO: i64 = 1_893_456_000_000;

    #[test]
    fn a_named_zone_agrees_with_the_time_zone_data_all_along() {
        let names = [
            "America/New_York",
            "America/Santiago",
            "Asia/Kolkata",
            "Asia/Tehran",
            "Australia/Lord_Howe",
            "Europe/London",
            "Pacific/Apia",
            "UTC",
        ];
        for name in names {
            let zone = Zone::named(name, FROM, TO).unwrap();
            let want = TimeZone::get(name).unwrap();
            for ms in (FROM..TO).step_by((DAY_MS / 16) as usize) {
                let at = Timestamp::from_millisecond(ms).unwrap();
                assert_eq!(
                    zone.offset_at(ms),
                    want.to_offset(at).seconds(),
                    "{name} {ms}"
                );
                let local = zone.local(ms);
                let back = zone.moment(local.date, i64::from(local.seconds)).ms();
                let theirs = want.to_ambiguous_timestamp(want.to_datetime(at));
                assert_eq!(
                    back,
                    theirs.compatible().unwrap().as_millisecond(),
                    "{name} {ms}"
                );
            }
        }
        assert_eq!(Zone::named("Nowhere/Land", FROM, TO), None);
    }
}
