use super::*;

const HOUR: i64 = 3_600;

fn d(month: u8, day: u8) -> Date {
    Date::new(2026, month, day).unwrap()
}

// Changes of 2026: 8 March 07:00 UTC and 1 November 06:00 UTC
fn new_york() -> Zone {
    let changes = vec![(1_772_953_200_000, -14_400), (1_793_512_800_000, -18_000)];
    Zone::new(-18_000, changes).unwrap()
}

fn kolkata() -> Zone {
    Zone::new(19_800, Vec::new()).unwrap()
}

// A session from its open and close, each a date and a time of day in hours
fn pair(zone: &Zone, open: (Date, f64), close: (Date, f64)) -> (i64, i64) {
    let ms = |(date, hours): (Date, f64)| zone.moment(date, (hours * 3_600.0) as i64).ms();
    (ms(open), ms(close))
}

fn clock(s: &Sessions, t: Timestamp) -> f64 {
    f64::from(s.clock(t)) / HOUR as f64
}

#[test]
fn dates_at_the_ends_of_the_calendar_stop_there_instead_of_panicking() {
    let empty = Sessions::default();
    assert_eq!(empty.next_date(Date::MAX), Date::MAX);
    assert_eq!(empty.previous_date(Date::MIN), Date::MIN);
    let last = empty.day(Date::MAX);
    assert!(last.close >= last.open);
}

#[test]
fn dates_outside_the_table_take_the_nearest_dates_hours() {
    // Thursday and Friday of one week, then Monday of the next
    let zone = kolkata();
    let day = |date, from, to| pair(&zone, (date, from), (date, to));
    let table = [
        day(d(10, 8), 9.25, 15.5),
        day(d(10, 9), 9.25, 15.75),
        day(d(10, 12), 9.0, 23.5),
    ];
    let s = Sessions::new(zone.clone(), &table);
    let info = s.info(d(10, 16));
    assert_eq!((clock(&s, info.open), clock(&s, info.close)), (9.0, 23.5));
    assert_eq!(clock(&s, s.day(d(10, 1)).close), 15.5);
    // Weekends follow the table: no Saturday or Sunday in it
    assert_eq!(s.info(d(10, 16)).next, d(10, 19));
    assert_eq!(s.info(d(10, 15)).next, d(10, 16));
    assert_eq!(s.previous_date(d(10, 5)), d(10, 2));
    let six = Sessions::new(zone.clone(), &[day(d(10, 10), 9.25, 15.5)]);
    assert_eq!(six.info(d(10, 16)).next, d(10, 17));
}

#[test]
fn a_market_that_never_closes_trades_whole_days_of_its_clock() {
    let s = Sessions::default();
    let day = s.info(d(10, 10));
    assert_eq!(day.close.ms() - day.open.ms(), nalgo_charts_time::DAY_MS);
    assert_eq!(
        (s.previous_date(d(10, 12)), day.next),
        (d(10, 11), d(10, 11))
    );
    assert_eq!(s.at(day.open).date, d(10, 10));
    assert_eq!(s.at(day.close).date, d(10, 11));
    // The days the clock changes are an hour short and an hour long
    let ny = Sessions::new(new_york(), &[]);
    let hours = |date| {
        let day = ny.info(date);
        day.close.seconds_since(day.open) / HOUR
    };
    assert_eq!(
        [hours(d(3, 7)), hours(d(3, 8)), hours(d(11, 1))],
        [24, 23, 25]
    );
}

#[test]
fn a_session_over_midnight_belongs_to_the_date_most_of_it_lies_on() {
    // Futures from 18:00 the evening before to 17:00, given for one Tuesday only
    let zone = new_york();
    let tuesday = pair(&zone, (d(3, 2), 18.0), (d(3, 3), 17.0));
    let s = Sessions::new(zone.clone(), &[tuesday]);
    let at = |month, day, hours: f64| {
        let t = zone.moment(d(month, day), (hours * 3_600.0) as i64);
        s.at(t).date
    };
    assert_eq!(at(3, 2, 18.0), d(3, 3));
    assert_eq!(at(3, 3, 2.0), d(3, 3));
    assert_eq!(at(3, 3, 16.99), d(3, 3));
    // Another week, on the other side of the clock change: Sunday evening is Monday's session
    assert_eq!(at(3, 8, 20.0), d(3, 9));
    let monday = s.info(d(3, 9));
    assert_eq!(
        (clock(&s, monday.open), clock(&s, monday.close)),
        (18.0, 17.0)
    );
    // A night that ends in the small hours stays with its evening
    let late = pair(&zone, (d(6, 1), 9.0), (d(6, 2), 2.0));
    let s = Sessions::new(zone.clone(), &[late]);
    assert_eq!(s.at(zone.moment(d(6, 2), HOUR)).date, d(6, 1));
}

#[test]
fn hours_keep_to_the_clock_when_it_changes() {
    let zone = new_york();
    let s = Sessions::new(
        zone.clone(),
        &[pair(&zone, (d(3, 5), 9.5), (d(3, 5), 16.0))],
    );
    let (before, after) = (s.info(d(3, 6)), s.info(d(3, 9)));
    assert_eq!(clock(&s, before.open), 9.5);
    assert_eq!(clock(&s, after.open), 9.5);
    let days = (after.open.ms() - before.open.ms()) as f64 / nalgo_charts_time::DAY_MS as f64;
    assert!((days - (3.0 - 1.0 / 24.0)).abs() < 1e-9, "{days}");
}

#[test]
fn parts_around_a_lunch_break_are_one_session() {
    let zone = Zone::new(9 * 3_600, Vec::new()).unwrap();
    let day = d(10, 8);
    let parts = [
        pair(&zone, (day, 12.5), (day, 15.5)),
        pair(&zone, (day, 9.0), (day, 11.5)),
    ];
    let s = Sessions::new(zone.clone(), &parts);
    let info = s.info(day);
    assert_eq!((clock(&s, info.open), clock(&s, info.close)), (9.0, 15.5));
}

#[test]
fn the_table_sets_hours_and_the_next_date() {
    let zone = kolkata();
    let sunday = pair(&zone, (d(11, 8), 18.0), (d(11, 8), 19.0));
    let thursday = pair(&zone, (d(11, 5), 9.25), (d(11, 5), 15.5));
    let backwards = (sunday.1, sunday.0);
    let s = Sessions::new(zone, &[sunday, thursday, backwards]);
    assert_eq!(s.day(d(11, 8)).open.ms(), sunday.0);
    assert_eq!(s.info(d(11, 5)).next, d(11, 8));
    assert_eq!(s.info(d(11, 8)).next, d(11, 12));
    assert_eq!(s.previous_date(d(11, 8)), d(11, 5));
    assert_eq!(s.previous_date(d(11, 5)), d(11, 1));
}
