use rust_decimal::dec;

use super::*;
use crate::trading::InstrumentTerms;

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;

// Closes with a true range of 2 each, so a brick is 2 on whole ticks
fn bars(closes: &[f64]) -> Vec<Bar> {
    closes
        .iter()
        .enumerate()
        .map(|(i, &close)| Bar {
            time: OPEN + i as i64 * MIN,
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 10.0,
        })
        .collect()
}

fn flat_then(closes: &[f64]) -> Vec<Bar> {
    let mut all = vec![100.0; 30];
    all.extend(closes);
    // Quiet bars at the end bring the average range back to 2
    all.extend(vec![*closes.last().unwrap_or(&100.0); 16]);
    bars(&all)
}

fn chart(bars: Vec<Bar>, forming: bool) -> Chart {
    let mut c = Chart::new("1m", MIN);
    c.resize(900.0, 500.0);
    c.set_terms(InstrumentTerms {
        tick_size: dec!(0.05),
        ..InstrumentTerms::default()
    });
    c.load(bars, forming);
    c.set_chart_type(ChartType::Renko);
    c
}

fn closes(c: &Chart) -> Vec<f64> {
    let settled = c.bars().closed();
    c.bars().as_slice()[..settled]
        .iter()
        .map(|b| b.close)
        .collect()
}

#[test]
fn a_brick_forms_each_time_the_close_moves_its_size() {
    // Bricks stand on 100..102; a turn needs the price a whole brick under the last one's foot
    let c = chart(flat_then(&[104.0, 108.0, 105.0, 104.0, 102.0]), false);
    assert_eq!(c.brick_size(), Some(2.0));
    assert_eq!(closes(&c), vec![104.0, 106.0, 108.0, 104.0, 102.0]);
    let all = c.bars().as_slice();
    assert!(all.windows(2).all(|w| w[0].time < w[1].time));
    assert!(all.iter().all(|b| b.high - b.low <= 2.0 + 1e-9));
}

#[test]
fn ticks_grow_the_last_brick_and_take_it_back() {
    let mut c = chart(flat_then(&[104.0]), true);
    let settled = closes(&c);
    let at = c.renko.as_ref().unwrap().source.last().unwrap().time;
    assert_eq!(c.tick(at + 1, 105.0, 1.0), TickEffect::Updated);
    assert_eq!(c.bars().last().unwrap().close, 105.0);
    // A whole brick up shows at once and goes again when the price comes back in the same bar
    c.tick(at + 2, 106.5, 1.0);
    assert_eq!(c.bars().len(), settled.len() + 2);
    c.tick(at + 3, 104.5, 1.0);
    assert_eq!(c.bars().len(), settled.len() + 1);
    c.tick(at + 4, 106.5, 1.0);
    // The next bar settles it
    c.tick(at + MIN, 106.4, 1.0);
    assert_eq!(c.renko.as_ref().unwrap().settled, settled.len() + 1);
    assert_eq!(c.bars().as_slice()[settled.len()].close, 106.0);
}

#[test]
fn ticking_bar_by_bar_lays_the_bricks_a_load_would() {
    let mut seed: u64 = 7;
    let mut price = 100.0;
    let walk: Vec<f64> = (0..400)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            price += ((seed >> 33) % 7) as f64 - 3.0;
            price + 200.0
        })
        .collect();
    let mut live = chart(bars(&walk[..200]), false);
    let size = live.brick_size().unwrap();
    for (i, close) in walk.iter().enumerate().skip(200) {
        let at = OPEN + i as i64 * MIN;
        live.tick(at, close + 1.0, 1.0);
        live.tick(at + 30_000, *close, 1.0);
    }
    let mut whole = Renko::new(live.renko.as_ref().unwrap().source.clone(), 0.05);
    whole.size = size;
    let built: Vec<f64> = whole.build().iter().map(|b| b.close).collect();
    let shown: Vec<f64> = live.bars().as_slice()[..built.len()]
        .iter()
        .map(|b| b.close)
        .collect();
    assert_eq!(shown, built);
}

#[test]
fn another_type_brings_the_real_bars_back() {
    let real = flat_then(&[104.0, 101.0]);
    let mut c = chart(real.clone(), true);
    let at = real.last().unwrap().time;
    c.tick(at + 5, 103.0, 2.0);
    c.set_chart_type(ChartType::Candles);
    assert_eq!(c.brick_size(), None);
    assert_eq!(c.bars().len(), real.len());
    assert_eq!(c.bars().last().unwrap().close, 103.0);
}

#[test]
fn older_bars_and_replay_work_on_bricks() {
    let mut c = chart(flat_then(&[104.0, 108.0]), true);
    let count = c.bars().len();
    let older: Vec<Bar> = (1..=60)
        .map(|i| Bar {
            time: OPEN - i * MIN,
            open: 90.0,
            high: 91.0,
            low: 89.0,
            close: if i % 20 < 10 { 90.0 } else { 100.0 },
            volume: 1.0,
        })
        .collect();
    let added = c.prepend(older);
    assert!(added > 5);
    assert_eq!(c.bars().len(), count + added);
    let time = c.bars().get(3).unwrap().time;
    assert!(c.start_replay(time));
    let at = c.renko.as_ref().unwrap().source.last().unwrap().time;
    assert_eq!(c.tick(at + 1, 109.0, 1.0), TickEffect::Ignored);
    assert_eq!(c.bars().len(), 4);
    c.stop_replay();
    assert_eq!(c.bars().last().unwrap().close, 109.0);
}

#[test]
fn a_wild_series_takes_larger_bricks_instead_of_too_many() {
    let mut closes = vec![100.0; 40];
    closes.extend((0..200).map(|i| if i % 2 == 0 { 5_000.0 } else { 100.0 }));
    closes.extend(vec![100.0; 20]);
    let c = chart(bars(&closes), false);
    assert!(c.bars().len() <= closes.len() * BRICKS_PER_BAR + 1);
    assert!(c.brick_size().unwrap() > 2.0);
}

#[test]
fn an_empty_or_single_bar_chart_draws_no_bricks_yet() {
    let mut c = chart(Vec::new(), false);
    assert_eq!(c.bars().len(), 0);
    c.tick(OPEN, 100.0, 1.0);
    assert_eq!(c.bars().len(), 1);
    let c = chart(bars(&[100.0]), true);
    assert_eq!(c.bars().closed(), 0);
    let mut r = crate::paint::Recorder::default();
    c.render(&mut r);
}
