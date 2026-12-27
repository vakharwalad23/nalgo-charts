//! Every bar length, from a millisecond to a year and bars of trades: live trades build the bars,
//! every built-in indicator follows them, and the labels tell them apart.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use nalgo_charts::bars::{Bar, DAY_MS};
use nalgo_charts::chart::Chart;
use nalgo_charts::indicators::{BUILT_INS, IndicatorError, IndicatorsChart};
use nalgo_charts::paint::{Op, Recorder};
use nalgo_charts::time::{Date, Zone};

// Two bars of each length are this far apart, and the last bar's crosshair label
const LENGTHS: [(&str, i64); 10] = [
    ("1ms", 1),
    ("1s", 1_000),
    ("1m", 60_000),
    ("4h", 4 * 3_600_000),
    ("1d", DAY_MS),
    ("1w", 7 * DAY_MS),
    ("1mo", 30 * DAY_MS),
    ("1y", 365 * DAY_MS),
    ("tick", 40),
    ("4t", 40),
];

fn zone() -> Zone {
    let ms = |year| i64::from(Date::new(year, 1, 1).unwrap().epoch_days()) * DAY_MS;
    Zone::named("Europe/Paris", ms(2020), ms(2300)).unwrap()
}

// Trades that rise and fall, four to a bar
fn trades(period: i64) -> Vec<(i64, f64)> {
    let start = zone().moment(Date::new(2026, 1, 1).unwrap(), 0).ms();
    (0..1_000)
        .map(|i| {
            let x = i as f64;
            let price = 100.0 + 10.0 * (x / 70.0).sin() + (x / 9.0).cos();
            (start + i * period / 4, price)
        })
        .collect()
}

fn live(timeframe: &str, period: i64) -> Chart {
    let mut c = nalgo_charts::with_plugins(Chart::new(timeframe, period));
    c.resize(900.0, 600.0);
    c.set_zones(zone(), zone());
    let trades = trades(period);
    let (first, rest) = trades.split_at(400);
    for (at, price) in first {
        c.tick(*at, *price, 10.0);
    }
    for source in BUILT_INS {
        match c.set_indicator(source.id, source.text, "") {
            Ok(()) => {}
            // Sessions do not show on a bar longer than one
            Err(IndicatorError::Invalid(why))
                if period > DAY_MS && why.contains("needs_intraday_series") => {}
            Err(e) => panic!("{} on {timeframe}: {e:?}", source.id),
        }
    }
    for (at, price) in rest {
        c.tick(*at, *price, 10.0);
    }
    c
}

fn values(c: &Chart) -> Vec<(String, Vec<u64>)> {
    c.indicators()
        .map(|(id, ind)| {
            let of = |i| ind.plot_value(0, i).map_or(0, f64::to_bits);
            (id.to_owned(), (0..c.bars().len()).map(of).collect())
        })
        .collect()
}

#[test]
fn live_trades_and_a_load_give_the_same_bars_and_indicators() {
    for (timeframe, period) in LENGTHS {
        let c = live(timeframe, period);
        let bars: Vec<Bar> = c.bars().as_slice().to_vec();
        let count = if timeframe == "tick" { 1_000 } else { 250 };
        assert!(
            bars.len().abs_diff(count) <= 3,
            "{timeframe}: {}",
            bars.len()
        );
        assert!(bars.is_sorted_by_key(|b| b.time), "{timeframe}");
        let volume: f64 = bars.iter().map(|b| b.volume).sum();
        assert_eq!(volume, 10_000.0, "{timeframe}");

        let mut loaded = nalgo_charts::with_plugins(Chart::new(timeframe, period));
        loaded.set_zones(zone(), zone());
        loaded.load(bars.clone(), true);
        assert_eq!(loaded.bars().len(), bars.len(), "{timeframe}");
        for source in BUILT_INS {
            let _ = loaded.set_indicator(source.id, source.text, "");
        }
        let (live, loaded) = (values(&c), values(&loaded));
        assert!(live.len() >= 25, "{timeframe}: {}", live.len());
        assert_eq!(live, loaded, "{timeframe}");
        let drawn = live.iter().filter(|(_, v)| v.iter().any(|x| *x != 0));
        assert!(drawn.count() >= 20, "{timeframe}");
    }
}

#[test]
fn long_bars_open_on_the_first_day_of_their_week_month_and_year() {
    let zone = zone();
    for (timeframe, period) in LENGTHS.into_iter().filter(|(_, p)| *p >= DAY_MS) {
        let c = live(timeframe, period);
        for bar in &c.bars().as_slice()[1..] {
            let at = zone.local(bar.time);
            let (_, month, day) = at.date.parts();
            assert_eq!(at.seconds, 0, "{timeframe} {}", at.date);
            let first = match timeframe {
                "1w" => at.date.weekday() == 1,
                "1mo" => day == 1,
                "1y" => (month, day) == (1, 1),
                _ => true,
            };
            assert!(first, "{timeframe} {}", at.date);
        }
    }
}

#[test]
fn time_labels_never_repeat_or_touch() {
    for (timeframe, period) in LENGTHS {
        let c = live(timeframe, period);
        let mut drawn = Recorder::default();
        c.render(&mut drawn);
        // The time axis is the lowest row of text
        let texts: Vec<_> = drawn
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Text(text, at, _) => Some((text.clone(), *at)),
                _ => None,
            })
            .collect();
        let low = texts.iter().map(|(_, at)| at.y).fold(0.0, f64::max);
        let axis: Vec<_> = texts.iter().filter(|(_, at)| at.y == low).collect();
        assert!(axis.len() > 2, "{timeframe}: {axis:?}");
        for pair in axis.windows(2) {
            assert_ne!(pair[0].0, pair[1].0, "{timeframe}");
            let room = pair[1].1.x - pair[0].1.x;
            assert!(room > pair[0].0.len() as f64 * 6.0, "{timeframe}: {axis:?}");
        }
    }
}
