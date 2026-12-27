use super::*;

const MIN: i64 = 60_000;
// 2026-10-16 09:15 IST
const OPEN: i64 = 1_792_122_300_000;
const RIBBON: &str = include_str!("../../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");

fn bar(i: i64) -> Bar {
    let mid = 24_500.0 + (i as f64 * 0.3).sin() * 40.0;
    Bar {
        time: OPEN + i * MIN,
        open: mid - 3.0,
        high: mid + 8.0,
        low: mid - 8.0,
        close: mid + 3.0,
        volume: 1_000.0 + i as f64,
    }
}

fn span(from: i64, to: i64) -> Vec<Bar> {
    (from..to).map(bar).collect()
}

fn chart(bars: Vec<Bar>) -> Chart {
    let mut c = Chart::new("1m", MIN);
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn rows(c: &Chart) -> Vec<String> {
    let (_, ind) = c.indicators().next().unwrap();
    (0..c.bars().len())
        .map(|i| format!("{:?}", ind.row(i)))
        .collect()
}

fn time_at(c: &Chart, x: f64) -> i64 {
    let index = c.view().index_at(x, c.bars().len(), c.layout().plot.width);
    c.bars().get(index.round() as usize).unwrap().time
}

#[test]
fn missed_bars_are_filled_in_and_older_ones_stay() {
    let mut c = chart(span(0, 200));
    c.set_indicator("ribbon", RIBBON, "").unwrap();
    // The socket dropped at bar 199 and came back in bar 220, which one trade has opened
    c.tick(OPEN + 220 * MIN, 24_600.0, 5.0);
    assert_eq!(c.bars().len(), 201);
    assert!(c.catch_up(span(150, 221), true));
    assert_eq!(c.bars().as_slice(), span(0, 221));

    let mut loaded = chart(span(0, 221));
    loaded.set_indicator("ribbon", RIBBON, "").unwrap();
    assert_eq!(
        rows(&c),
        rows(&loaded),
        "indicators ran over the filled bars"
    );
    c.tick(OPEN + 220 * MIN + 1, 24_900.0, 5.0);
    assert_eq!(c.bars().len(), 221, "the newest bar still forms");
    assert_eq!(c.bars().last().unwrap().close, 24_900.0);
}

#[test]
fn a_bar_opened_after_the_copy_was_made_stays() {
    let mut c = chart(span(0, 200));
    c.tick(OPEN + 201 * MIN, 24_600.0, 5.0);
    assert!(c.catch_up(span(150, 201), true));
    assert_eq!(c.bars().len(), 202);
    assert_eq!(c.bars().last().unwrap().close, 24_600.0);
}

#[test]
fn the_reader_keeps_the_bars_they_look_at() {
    let mut c = chart(span(0, 300));
    let plot = c.layout().plot.width;
    c.view.pan(900.0, 300, plot);
    c.view.zoom(1.5, 400.0, 300, plot);
    let (space, seen) = (c.view().bar_space(), time_at(&c, 300.0));
    assert!(c.catch_up(span(250, 340), true));
    assert_eq!(c.view().bar_space(), space);
    assert_eq!(time_at(&c, 300.0), seen);
    assert!(c.catch_up(span(-60, 340), true));
    assert_eq!(time_at(&c, 300.0), seen, "older bars add to the left");

    let mut home = chart(span(0, 300));
    assert!(home.catch_up(span(250, 340), true));
    assert!(
        home.view().at_home(),
        "a live chart goes on with the market"
    );
}

#[test]
fn closed_bars_alone_correct_the_past_and_leave_the_forming_bar_and_a_flick_running() {
    let mut c = chart(span(0, 200));
    c.set_smoothing(80.0);
    c.advance(0.0);
    c.tick(OPEN + 199 * MIN + 1, 24_700.0, 5.0);
    c.tick(OPEN + 200 * MIN, 24_600.0, 7.0);
    c.flick(2.0);
    assert!(c.catch_up(span(195, 200), false));
    assert_eq!(c.bars().get(199), Some(&bar(199)));
    let forming = *c.bars().last().unwrap();
    assert_eq!((forming.close, forming.volume), (24_600.0, 7.0));
    assert!(c.flow.flicking());
    c.tick(OPEN + 200 * MIN + 1, 24_610.0, 1.0);
    assert_eq!(
        (c.bars().len(), c.bars().last().unwrap().volume),
        (201, 8.0)
    );
}

#[test]
fn a_copy_that_starts_after_the_bars_held_is_refused() {
    let mut c = chart(span(0, 100));
    assert!(!c.catch_up(span(150, 200), true));
    assert!(!c.catch_up(Vec::new(), true));
    assert_eq!(c.bars().as_slice(), span(0, 100));
    assert!(!chart(Vec::new()).catch_up(span(0, 10), true));
}

#[test]
fn replay_stays_on_its_bar_and_shows_the_filled_bars_after_it() {
    let mut c = chart([span(0, 100), span(120, 200)].concat());
    assert!(c.start_replay(OPEN + 150 * MIN));
    let shown = c.bars().last().unwrap().time;
    assert!(c.catch_up(span(90, 230), true));
    assert_eq!(c.bars().last().unwrap().time, shown);
    assert_eq!(c.replay(), Some((151, 230)));
    assert_eq!(c.bars().as_slice(), span(0, 151));
    assert!(c.stop_replay());
    assert_eq!(c.bars().as_slice(), span(0, 230));
}

#[test]
fn renko_builds_its_bricks_from_the_filled_bars() {
    let mut c = chart(span(0, 200));
    c.set_chart_type(ChartType::Renko);
    assert!(c.catch_up(span(150, 260), true));
    let mut loaded = chart(span(0, 260));
    loaded.set_chart_type(ChartType::Renko);
    assert_eq!(c.bars().as_slice(), loaded.bars().as_slice());
}
