use nalgo_charts_time::Zone;

use super::*;

// 2026-10-16 03:45 UTC, a Friday
const OPEN: i64 = 1_792_122_300_000;
const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

fn chart(period: i64, shown: Zone, exchange: Zone) -> Chart {
    let mut c = Chart::new("1m", period);
    c.set_zones(shown, exchange);
    c
}

fn of(timeframe: &str, period: i64) -> Chart {
    Chart::new(timeframe, period)
}

fn fixed(hours: f64) -> Zone {
    Zone::new((hours * 3_600.0) as i32, Vec::new()).unwrap()
}

#[test]
fn intraday_labels_show_the_clock_and_a_date_at_a_new_day() {
    let c = chart(MIN, fixed(5.5), Zone::UTC);
    assert_eq!(c.axis_time(OPEN + 30 * MIN, Some(OPEN)).0, "09:45");
    assert_eq!(c.axis_time(OPEN, Some(OPEN - DAY_MS)).0, "16 Oct");
    assert_eq!(c.axis_time(OPEN, None).0, "16 Oct");
    assert_eq!(c.crosshair_time(OPEN), "Fri 16 Oct 09:15");
    // The evening before in New York
    let c = chart(MIN, fixed(-4.0), fixed(5.5));
    assert_eq!(c.crosshair_time(OPEN), "Thu 15 Oct 23:45");
    assert_eq!(c.axis_time(OPEN + 30 * MIN, Some(OPEN)).0, "16 Oct");
}

#[test]
fn bars_under_a_minute_show_their_seconds() {
    let c = chart(5_000, Zone::UTC, Zone::UTC);
    assert_eq!(c.axis_time(OPEN + 5_000, Some(OPEN)).0, "03:45:05");
    assert_eq!(c.crosshair_time(OPEN + 5_000), "Fri 16 Oct 03:45:05");
}

#[test]
fn daily_labels_show_days_months_and_years() {
    let c = chart(DAY_MS, Zone::UTC, Zone::UTC);
    assert_eq!(c.axis_time(OPEN, Some(OPEN - DAY_MS)).0, "16");
    assert_eq!(c.axis_time(OPEN, Some(OPEN - 20 * DAY_MS)).0, "Oct");
    assert_eq!(c.axis_time(OPEN, None).0, "Oct 2026");
    assert_eq!(c.crosshair_time(OPEN), "Fri 16 Oct 2026");
    // October a year apart is a new year, not the same month
    assert_eq!(c.axis_time(OPEN, Some(OPEN - 365 * DAY_MS)).0, "Oct 2026");
}

#[test]
fn a_day_bar_keeps_its_exchanges_date_for_a_reader_elsewhere() {
    // A round-the-clock market whose day opens at midnight UTC, read in New York
    let midnight = OPEN - OPEN.rem_euclid(DAY_MS);
    let c = chart(DAY_MS, fixed(-4.0), Zone::UTC);
    assert_eq!(c.crosshair_time(midnight), "Fri 16 Oct 2026");
}

#[test]
fn a_clock_change_shows_in_the_labels() {
    // New York on 2026-11-01: 01:30 comes twice, an hour apart
    let ny = Zone::new(-14_400, vec![(1_793_512_800_000, -18_000)]).unwrap();
    let c = chart(30 * MIN, ny.clone(), ny);
    let first = 1_793_512_800_000 - 30 * MIN;
    assert_eq!(c.crosshair_time(first), "Sun 01 Nov 01:30");
    assert_eq!(c.crosshair_time(first + HOUR), "Sun 01 Nov 01:30");
    assert_eq!(c.crosshair_time(first + 2 * HOUR), "Sun 01 Nov 02:30");
}

#[test]
fn sessions_begin_where_the_table_says_or_at_the_exchanges_midnight() {
    let mut c = chart(MIN, fixed(9.0), Zone::UTC);
    let midnight = OPEN - OPEN.rem_euclid(DAY_MS);
    assert!(c.new_session(midnight - MIN, midnight));
    assert!(!c.new_session(midnight, OPEN));
    // An evening session over midnight has one start, and midnight is not one
    c.set_sessions(&[(midnight - 6 * HOUR, midnight + 17 * HOUR)]);
    assert!(!c.new_session(midnight - MIN, midnight));
    assert!(c.new_session(midnight - 7 * HOUR, midnight - 6 * HOUR));
}

#[test]
fn a_monthly_bar_closes_with_its_month_and_the_next_ones_are_months() {
    use crate::bars::Bar;
    let ny = Zone::new(-14_400, vec![(1_793_512_800_000, -18_000)]).unwrap();
    let mut c = Chart::new("1mo", 30 * DAY_MS);
    c.set_zones(ny.clone(), ny.clone());
    let date = |y, m, d| nalgo_charts_time::Date::new(y, m, d).unwrap();
    let october = ny.moment(date(2026, 10, 1), 0).ms();
    let bar = Bar {
        time: october,
        open: 10.0,
        high: 12.0,
        low: 9.0,
        close: 11.0,
        volume: 5.0,
    };
    c.load(vec![bar], true);
    let november = ny.moment(date(2026, 11, 1), 0).ms();
    assert_eq!(c.bar_close_ms(), Some(november));
    assert_eq!(c.bars().time_of_index(1), Some(november));
    assert_eq!(c.crosshair_time(november), "Sun 01 Nov 2026");
    let march = c.bars().time_of_index(5).unwrap();
    assert_eq!(c.crosshair_time(march), "Mon 01 Mar 2027");
}

#[test]
fn short_bars_and_trades_show_milliseconds() {
    let c = of("1ms", 1);
    assert_eq!(c.axis_time(OPEN + 5, Some(OPEN)).0, "03:45:00.005");
    assert_eq!(c.crosshair_time(OPEN + 5), "Fri 16 Oct 03:45:00.005");
    let c = of("tick", 1_000);
    assert_eq!(c.crosshair_time(OPEN + 5), "Fri 16 Oct 03:45:00.005");
    // A minute and a half needs its seconds, two minutes do not
    let c = of("90s", 90_000);
    assert_eq!(c.axis_time(OPEN + 90_000, Some(OPEN)).0, "03:46:30");
    assert_eq!(of("2m", 120_000).axis_time(OPEN, Some(OPEN - 1)).0, "03:45");
}

#[test]
fn bars_of_a_day_and_a_half_keep_their_clock_and_years_show_alone() {
    let c = of("36h", 36 * HOUR);
    assert_eq!(c.crosshair_time(OPEN), "Fri 16 Oct 03:45");
    let c = of("1y", 365 * DAY_MS);
    assert_eq!(c.axis_time(OPEN, Some(OPEN - 365 * DAY_MS)).0, "2026");
    assert_eq!(c.crosshair_time(OPEN), "Fri 16 Oct 2026");
}

fn speaking(doc: &str) -> Chart {
    let mut c = Chart::new("1m", MIN);
    let doc = crate::json::Json::parse(doc).unwrap();
    assert!(c.set_locale(crate::locale::Locale::from_json(&doc).unwrap()));
    c
}

#[test]
fn times_follow_the_words_of_the_host() {
    let german = speaking(
        r#"{"words":{"oct":"Okt.","fri":"Fr","day_month":"{day}. {month}",
            "date_time":"{weekday}, {day}. {month} {time} Uhr"}}"#,
    );
    assert_eq!(german.crosshair_time(OPEN), "Fr, 16. Okt. 03:45 Uhr");
    assert_eq!(german.axis_time(OPEN, None), ("16. Okt.".into(), true));
    let american =
        speaking(r#"{"words":{"day_month":"{month} {day}","clock":"{hour12}:{minute} {half}"}}"#);
    assert_eq!(american.axis_time(OPEN, None).0, "Oct 16");
    let clock = |after: i64| american.axis_time(OPEN + after * MIN, Some(OPEN)).0;
    assert_eq!(clock(0), "3:45 AM");
    assert_eq!(clock(8 * 60 + 15), "12:00 PM");
    assert_eq!(clock(12 * 60), "3:45 PM");
}

#[test]
fn a_date_stands_out_whether_or_not_it_has_a_space() {
    let c = speaking(r#"{"words":{"day_month":"{month}{day}","clock":"{hour} {minute}"}}"#);
    assert!(c.axis_time(OPEN, None).1);
    assert!(!c.axis_time(OPEN + MIN, Some(OPEN)).1);
}
