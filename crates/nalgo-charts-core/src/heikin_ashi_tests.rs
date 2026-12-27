use super::*;

fn bar(time: i64, open: f64, high: f64, low: f64, close: f64) -> Bar {
    Bar {
        time,
        open,
        high,
        low,
        close,
        volume: 1.0,
    }
}

fn series() -> Vec<Bar> {
    vec![
        bar(0, 10.0, 14.0, 9.0, 12.0),
        bar(1, 12.0, 13.0, 8.0, 9.0),
        bar(2, 9.0, 11.0, 7.0, 10.0),
    ]
}

#[test]
fn heikin_ashi_bars_follow_the_formula() {
    let ha = heikin_ashi(&series());
    assert_eq!(ha[0].open, 11.0);
    assert_eq!(ha[0].close, 11.25);
    assert_eq!((ha[0].high, ha[0].low), (14.0, 9.0));
    // The next open is the middle of the previous Heikin Ashi body
    assert_eq!(ha[1].open, 11.125);
    assert_eq!(ha[1].close, 10.5);
    assert_eq!((ha[1].high, ha[1].low), (13.0, 8.0));
    assert_eq!(ha[2].time, 2);
}

#[test]
fn sync_updates_appends_and_rebuilds() {
    let mut bars = series();
    let mut ha = heikin_ashi(&bars[..2]);
    sync(&mut ha, &bars);
    assert_eq!(ha, heikin_ashi(&bars));
    if let Some(last) = bars.last_mut() {
        last.close = 12.5;
        last.high = 12.5;
    }
    sync(&mut ha, &bars);
    assert_eq!(ha, heikin_ashi(&bars));
    bars.insert(0, bar(-1, 8.0, 10.0, 7.0, 10.0));
    sync(&mut ha, &bars);
    assert_eq!(ha, heikin_ashi(&bars));
    sync(&mut ha, &[]);
    assert!(ha.is_empty());
}
