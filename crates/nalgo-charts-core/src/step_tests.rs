use super::*;
use nalgo_charts_time::Zone;

use crate::bars::DAY_MS;

fn step_of(timeframe: &str, period: i64, zone: &Zone) -> Step {
    Step::of(
        timeframe,
        period,
        &Arc::new(Calendar::new(zone.clone(), &[])),
    )
}

// New York around its clock change of 2026-11-01 06:00 UTC
fn new_york() -> Zone {
    Zone::new(-14_400, vec![(1_793_512_800_000, -18_000)]).unwrap()
}

fn at(zone: &Zone, year: i32, month: u8, day: u8) -> i64 {
    zone.moment(Date::new(year, month, day).unwrap(), 0).ms()
}

#[test]
fn months_open_on_the_same_day_of_the_exchanges_month() {
    // Midnight of 1 October in Kolkata is still September in UTC
    let zone = Zone::new(19_800, Vec::new()).unwrap();
    let step = step_of("1mo", 30 * DAY_MS, &zone);
    let october = at(&zone, 2026, 10, 1);
    assert_eq!(step.after(october, 1), at(&zone, 2026, 11, 1));
    assert_eq!(step.after(october, 5), at(&zone, 2027, 3, 1));
    assert_eq!(step.after(october, -10), at(&zone, 2025, 12, 1));
    let quarter = step_of("3mo", 91 * DAY_MS, &zone);
    assert_eq!(quarter.after(october, 1), at(&zone, 2027, 1, 1));
    // A bar stamped on a month's last day keeps to the last day
    let last = at(&zone, 2026, 10, 31);
    assert_eq!(step.after(last, 1), at(&zone, 2026, 11, 30));
    assert_eq!(step.after(last, 4), at(&zone, 2027, 2, 28));
}

#[test]
fn days_and_weeks_keep_to_the_clock_when_it_changes() {
    let zone = new_york();
    let saturday = at(&zone, 2026, 10, 31);
    let day = step_of("1d", DAY_MS, &zone);
    assert_eq!(day.after(saturday, 1) - saturday, DAY_MS);
    assert_eq!(day.after(saturday, 2) - saturday, 2 * DAY_MS + DAY_MS / 24);
    let week = step_of("1w", 7 * DAY_MS, &zone);
    assert_eq!(week.after(saturday, 1), at(&zone, 2026, 11, 7));
    assert_eq!(step_of("4h", DAY_MS / 6, &zone).after(0, 3), DAY_MS / 2);
}

#[test]
fn counting_bars_undoes_stepping() {
    let zone = new_york();
    let from = at(&zone, 2026, 9, 1);
    for step in ["1d", "3d", "1w", "1mo", "3mo", "12mo"] {
        let period = match step {
            "1d" => 1,
            "3d" => 3,
            "1w" => 7,
            "1mo" => 30,
            "3mo" => 90,
            _ => 365,
        };
        let step = step_of(step, period * DAY_MS, &zone);
        for k in -40..40 {
            let (a, b) = (step.after(from, k), step.after(from, k + 1));
            assert!(
                (step.count(from, a) - k as f64).abs() < 1e-9,
                "{step:?} {k}"
            );
            let half = step.count(from, a + (b - a) / 2);
            assert!((half - k as f64 - 0.5).abs() < 1e-6, "{step:?} {k} {half}");
        }
    }
}

#[test]
fn steps_past_the_calendar_still_give_a_time() {
    let step = step_of("12mo", 365 * DAY_MS, &Zone::UTC);
    assert!(step.after(0, 1_000_000) > step.after(0, 7_000));
    assert!(step.after(0, i64::MAX) > 0);
}

fn later(step: &Step, open: i64, at: i64) -> i64 {
    match step.place(open, at) {
        Place::Later(next) => next,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_trade_opens_the_calendars_next_bar() {
    let zone = new_york();
    let day = |y, m, d| at(&zone, y, m, d);
    let noon = |y, m, d| day(y, m, d) + DAY_MS / 2;
    for (tf, open, inside, next, opens) in [
        (
            "1d",
            day(2026, 10, 30),
            noon(2026, 10, 30),
            noon(2026, 11, 2),
            day(2026, 11, 2),
        ),
        (
            "3d",
            day(2026, 10, 30),
            noon(2026, 11, 1),
            noon(2026, 11, 2),
            day(2026, 11, 2),
        ),
        (
            "1w",
            day(2026, 10, 26),
            noon(2026, 11, 1),
            noon(2026, 11, 4),
            day(2026, 11, 2),
        ),
        // Stamped on Tuesday after a holiday, on Sunday where weeks start there
        (
            "1w",
            day(2026, 10, 27),
            noon(2026, 11, 1),
            noon(2026, 11, 2),
            day(2026, 11, 2),
        ),
        (
            "1w",
            day(2026, 10, 25),
            noon(2026, 10, 31),
            noon(2026, 11, 1),
            day(2026, 11, 1),
        ),
        (
            "1mo",
            day(2026, 10, 1),
            noon(2026, 10, 31),
            noon(2026, 11, 3),
            day(2026, 11, 1),
        ),
        // A share listed in November is in its quarter's bar until January
        (
            "3mo",
            day(2026, 11, 12),
            noon(2026, 12, 31),
            noon(2027, 1, 4),
            day(2027, 1, 1),
        ),
        (
            "1y",
            day(2026, 3, 9),
            noon(2026, 12, 31),
            noon(2027, 1, 4),
            day(2027, 1, 1),
        ),
        (
            "2y",
            day(2025, 1, 1),
            noon(2026, 12, 31),
            noon(2027, 1, 4),
            day(2027, 1, 1),
        ),
    ] {
        let s = step_of(tf, DAY_MS, &zone);
        assert_eq!(s.place(open, inside), Place::Inside, "{tf}");
        assert_eq!(later(&s, open, next), opens, "{tf}");
        assert_eq!(s.place(open, open - 400 * DAY_MS), Place::Before, "{tf}");
    }
}

#[test]
fn a_session_from_the_evening_before_belongs_to_its_day() {
    let zone = new_york();
    let hour = 3_600_000;
    // Futures from 18:00 to 17:00, Sunday to Friday
    let sessions: Vec<(i64, i64)> = (4..9)
        .chain(11..16)
        .map(|d| at(&zone, 2026, 10, d) + 18 * hour)
        .map(|open| (open, open + 23 * hour))
        .collect();
    let calendar = Arc::new(Calendar::new(zone.clone(), &sessions));
    let friday = at(&zone, 2026, 10, 9);
    let sunday = at(&zone, 2026, 10, 11) + 18 * hour;
    let day = Step::of("1d", DAY_MS, &calendar);
    // Stamped at midnight of the trading day, or at the session's open the evening before
    assert_eq!(later(&day, friday, sunday), at(&zone, 2026, 10, 12));
    assert_eq!(later(&day, friday - 6 * hour, sunday), sunday);
    assert_eq!(day.close_of(friday, &calendar), Some(friday + 17 * hour));
    let week = Step::of("1w", 7 * DAY_MS, &calendar);
    let monday = at(&zone, 2026, 10, 5);
    assert_eq!(week.place(monday, friday + hour), Place::Inside);
    assert_eq!(later(&week, monday, sunday), at(&zone, 2026, 10, 12));
    assert_eq!(week.close_of(monday, &calendar), Some(friday + 17 * hour));
    // The table ends inside October, so the month closes with the calendar
    let month = Step::of("1mo", 30 * DAY_MS, &calendar);
    let october = at(&zone, 2026, 10, 1);
    assert_eq!(
        month.close_of(october, &calendar),
        Some(at(&zone, 2026, 11, 1))
    );
}

#[test]
fn a_first_trade_opens_the_bar_the_calendar_gives_it() {
    let zone = new_york();
    let trade = at(&zone, 2026, 11, 18) + DAY_MS / 2 + 1;
    for (tf, opens) in [
        ("1d", at(&zone, 2026, 11, 18)),
        ("1w", at(&zone, 2026, 11, 16)),
        ("1mo", at(&zone, 2026, 11, 1)),
        ("3mo", at(&zone, 2026, 10, 1)),
        ("1y", at(&zone, 2026, 1, 1)),
        ("tick", trade),
    ] {
        assert_eq!(step_of(tf, DAY_MS, &zone).first_open(trade), opens, "{tf}");
    }
    assert_eq!(
        step_of("4h", DAY_MS / 6, &zone).first_open(trade) % (DAY_MS / 6),
        0
    );
    assert_eq!(step_of("1ms", 1, &zone).first_open(trade), trade);
}
