//! Labels: prices with the tick's decimals and times in India Standard Time.

use nalgo_charts_time::{DateTime, Timestamp, Weekday};

use crate::bars::DAY_MS;
pub use crate::number::price;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

// India Standard Time has kept +05:30 since 1945, so the fixed offset is exact and the chart
// carries no time zone rules
fn ist(ms: i64) -> Option<DateTime> {
    let at = Timestamp::from_millisecond(ms).ok()?;
    Some(nalgo_charts_time::ist_offset().to_datetime(at.to_jiff()))
}

fn month(t: DateTime) -> &'static str {
    let index = usize::try_from(t.month() - 1).unwrap_or(0);
    MONTHS.get(index).copied().unwrap_or("Jan")
}

fn weekday(t: DateTime) -> &'static str {
    match t.weekday() {
        Weekday::Monday => "Mon",
        Weekday::Tuesday => "Tue",
        Weekday::Wednesday => "Wed",
        Weekday::Thursday => "Thu",
        Weekday::Friday => "Fri",
        Weekday::Saturday => "Sat",
        Weekday::Sunday => "Sun",
    }
}

/// An axis label for a bar: the clock within a day, the date at a new day, the month and year
/// at a new month on daily bars.
pub fn axis_time(ms: i64, previous: Option<i64>, period_ms: i64) -> String {
    let Some(t) = ist(ms) else {
        return String::new();
    };
    let prev = previous.and_then(ist);
    if period_ms >= DAY_MS {
        return match prev {
            Some(p) if p.month() == t.month() && p.year() == t.year() => {
                format!("{:02}", t.day())
            }
            Some(p) if p.year() == t.year() => month(t).to_owned(),
            _ => format!("{} {}", month(t), t.year()),
        };
    }
    match prev {
        Some(p) if p.date() == t.date() => {
            format!("{:02}:{:02}", t.hour(), t.minute())
        }
        _ => format!("{:02} {}", t.day(), month(t)),
    }
}

/// The crosshair's time label: date and clock for intraday bars, the date alone otherwise.
pub fn crosshair_time(ms: i64, period_ms: i64) -> String {
    let Some(t) = ist(ms) else {
        return String::new();
    };
    let day = format!("{} {:02} {}", weekday(t), t.day(), month(t));
    if period_ms >= DAY_MS {
        format!("{day} {}", t.year())
    } else {
        format!("{day} {:02}:{:02}", t.hour(), t.minute())
    }
}

/// Whether two times fall on different days in India.
pub(crate) fn new_day(before: i64, after: i64) -> bool {
    match (ist(before), ist(after)) {
        (Some(a), Some(b)) => a.date() != b.date(),
        _ => false,
    }
}

/// A volume in Indian units: thousands as K, lakhs as L, crores as Cr.
pub fn volume(v: f64) -> String {
    let a = v.abs();
    if a >= 1.0e7 {
        price(v / 1.0e7, 2) + "Cr"
    } else if a >= 1.0e5 {
        price(v / 1.0e5, 2) + "L"
    } else if a >= 1.0e3 {
        price(v / 1.0e3, 1) + "K"
    } else {
        price(v, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-10-16 09:15 IST
    const OPEN: i64 = 1_792_122_300_000;
    const MIN: i64 = 60_000;

    #[test]
    fn intraday_labels_show_the_clock_and_a_date_at_a_new_day() {
        assert_eq!(axis_time(OPEN + 30 * MIN, Some(OPEN), MIN), "09:45");
        assert_eq!(axis_time(OPEN, Some(OPEN - DAY_MS), MIN), "16 Oct");
        assert_eq!(axis_time(OPEN, None, MIN), "16 Oct");
        assert_eq!(crosshair_time(OPEN, MIN), "Fri 16 Oct 09:15");
    }

    #[test]
    fn daily_labels_show_days_months_and_years() {
        assert_eq!(axis_time(OPEN, Some(OPEN - DAY_MS), DAY_MS), "16");
        assert_eq!(axis_time(OPEN, Some(OPEN - 20 * DAY_MS), DAY_MS), "Oct");
        assert_eq!(axis_time(OPEN, None, DAY_MS), "Oct 2026");
        assert_eq!(crosshair_time(OPEN, DAY_MS), "Fri 16 Oct 2026");
    }

    #[test]
    fn prices_and_volumes_read_as_traders_write_them() {
        assert_eq!(price(24_512.349, 2), "24512.35");
        assert_eq!(price(f64::NAN, 2), "-");
        assert_eq!(volume(950.0), "950");
        assert_eq!(volume(12_500.0), "12.5K");
        assert_eq!(volume(2_500_000.0), "25.00L");
        assert_eq!(volume(31_000_000.0), "3.10Cr");
    }
}
