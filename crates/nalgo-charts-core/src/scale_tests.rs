//! Tests of scale fitting, live steps, modes and axis ticks.

use super::*;

#[test]
fn fit_leaves_a_margin_and_maps_both_ways() {
    let s = Scale::fit(100.0, 180.0, 10.0, 400.0);
    assert!((s.y_of(180.0) - (10.0 + 40.0)).abs() < 1e-9);
    assert!((s.y_of(100.0) - (10.0 + 360.0)).abs() < 1e-9);
    assert!((s.value_at(s.y_of(123.4)) - 123.4).abs() < 1e-9);
}

#[test]
fn a_flat_range_is_widened_around_its_value() {
    let s = Scale::fit(24_500.0, 24_500.0, 0.0, 300.0);
    assert!(s.top > 24_500.0 && s.bottom < 24_500.0);
    assert!((s.y_of(24_500.0) - 150.0).abs() < 1e-9);
    let bad = Scale::fit(f64::NAN, 3.0, 0.0, 100.0);
    assert!(bad.top > bad.bottom);
}

#[test]
fn stretch_and_shift_move_the_range() {
    let s = Scale::fit(100.0, 200.0, 0.0, 100.0);
    let wide = s.stretched(2.0);
    assert!((wide.top - wide.bottom - 2.0 * (s.top - s.bottom)).abs() < 1e-9);
    let up = s.shifted(50.0);
    assert!((up.value_at(0.0) - s.value_at(-50.0)).abs() < 1e-9);
    assert_eq!(s.stretched(f64::NAN), s);
}

#[test]
fn a_live_range_inside_the_pane_keeps_the_closed_fit() {
    let closed = Scale::fit(100.0, 200.0, 0.0, 300.0);
    let kept = Scale::fit_live(Some((100.0, 200.0)), Some((150.0, 205.0)), 0.0, 300.0);
    assert_eq!(kept, closed);
    // Past the pane the fit grows by a tenth of the range times a power of two
    let a = Scale::fit_live(Some((100.0, 200.0)), Some((150.0, 231.0)), 0.0, 300.0);
    let b = Scale::fit_live(Some((100.0, 200.0)), Some((150.0, 239.0)), 0.0, 300.0);
    assert_eq!(a, b);
    assert_eq!(a, Scale::fit(100.0, 240.0, 0.0, 300.0));
    let low = Scale::fit_live(Some((100.0, 200.0)), Some((61.0, 150.0)), 0.0, 300.0);
    assert_eq!(low, Scale::fit(60.0, 200.0, 0.0, 300.0));
    assert_eq!(
        Scale::fit_live(None, Some((1.0, 2.0)), 0.0, 300.0),
        Scale::fit(1.0, 2.0, 0.0, 300.0)
    );
    assert_eq!(
        Scale::fit_live(None, None, 0.0, 300.0),
        Scale::fit(0.0, 1.0, 0.0, 300.0)
    );
    assert_eq!(step_past(10.0, 9.0, 1.0), 10.0);
    assert_eq!(step_past(10.0, 10.5, 1.0), 11.0);
    assert_eq!(step_past(10.0, 11.5, 1.0), 12.0);
    assert_eq!(step_past(10.0, 12.5, 1.0), 14.0);
    assert_eq!(step_past(10.0, f64::NAN, 1.0), 10.0);
    assert_eq!(step_past(0.0, f64::MAX, f64::MIN_POSITIVE), f64::MAX);
    // A value growing from the edge to five times it moves the result 7 times (11 to 74)
    let (mut last, mut moves) = (10.0, 0);
    for k in 0..=4000 {
        let next = step_past(10.0, 10.0 + f64::from(k) * 0.01, 1.0);
        moves += usize::from(next != last);
        last = next;
    }
    assert_eq!(moves, 7);
}

#[test]
fn a_log_scale_maps_equal_ratios_to_equal_distances() {
    let s = Scale::fit_live_in(
        ScaleMode::Log,
        0.0,
        Some((100.0, 10_000.0)),
        None,
        0.0,
        500.0,
    );
    assert_eq!(s.mode, ScaleMode::Log);
    let gap = |a: f64, b: f64| s.y_of(a) - s.y_of(b);
    assert!((gap(100.0, 1_000.0) - gap(1_000.0, 10_000.0)).abs() < 1e-9);
    assert!((s.value_at(s.y_of(2_345.6)) - 2_345.6).abs() < 1e-6);
    assert!(s.bottom_price() < 100.0 && s.top_price() > 10_000.0);
    let (ticks, _) = s.ticks();
    assert!(!ticks.is_empty());
    assert!(
        ticks
            .windows(2)
            .all(|w| s.y_of(w[0]) - s.y_of(w[1]) >= LABEL_GAP_PX)
    );
    assert!(
        ticks
            .iter()
            .all(|t| *t >= s.bottom_price() && *t <= s.top_price())
    );
    // A range at or below zero cannot be logged and stays linear
    let flat = Scale::fit_live_in(ScaleMode::Log, 0.0, Some((-5.0, 10.0)), None, 0.0, 500.0);
    assert_eq!(flat.mode, ScaleMode::Linear);
    assert_eq!(flat, Scale::fit(-5.0, 10.0, 0.0, 500.0));
}

#[test]
fn a_percent_scale_labels_the_change_from_its_base() {
    let s = Scale::fit_live_in(
        ScaleMode::Percent,
        200.0,
        Some((190.0, 220.0)),
        None,
        0.0,
        400.0,
    );
    assert_eq!(
        s.y_of(205.0),
        Scale::fit(190.0, 220.0, 0.0, 400.0).y_of(205.0)
    );
    let (ticks, decimals) = s.ticks();
    let mut text = String::new();
    let labels: Vec<String> = ticks
        .iter()
        .map(|t| {
            text.clear();
            s.label(*t, decimals as usize, &mut text);
            text.clone()
        })
        .collect();
    assert!(labels.iter().all(|l| l.ends_with('%')), "{labels:?}");
    assert!(labels.iter().any(|l| l.starts_with('+')), "{labels:?}");
    assert!(labels.iter().any(|l| l.starts_with('-')), "{labels:?}");
    assert!(labels.contains(&format!(
        "{:.decimals$}%",
        0.0,
        decimals = decimals as usize
    )));
    text.clear();
    s.label(203.0, 2, &mut text);
    assert_eq!(text, "+1.50%");
    text.clear();
    s.label(199.999_99, 2, &mut text);
    assert_eq!(text, "0.00%");
    let no_base = Scale {
        base: 0.0,
        reads: Reads::of_mode(ScaleMode::Percent, 0.0),
        ..s
    };
    text.clear();
    no_base.label(203.0, 2, &mut text);
    assert_eq!(text, "203.00");
    assert_eq!(
        no_base.ticks(),
        Scale::fit(190.0, 220.0, 0.0, 400.0).ticks()
    );
}

#[test]
fn steps_are_round() {
    assert_eq!(nice_step(0.0), 0.0);
    assert_eq!(nice_step(3.0), 5.0);
    assert_eq!(nice_step(12.0), 20.0);
    assert_eq!(nice_step(0.07), 0.1);
    assert_eq!(nice_step(1.0), 1.0);
    assert_eq!(decimals_of(0.05), 2);
    assert_eq!(decimals_of(20.0), 0);
    assert_eq!(decimals_of(0.25), 2);
}

#[test]
fn ticks_are_spaced_and_inside_the_pane() {
    let s = Scale::fit(24_400.0, 24_600.0, 0.0, 360.0);
    let (ticks, decimals) = s.ticks();
    assert!(ticks.len() >= 4 && ticks.len() <= 10);
    assert!(ticks.iter().all(|t| *t >= s.bottom && *t <= s.top));
    assert_eq!(decimals, 0);
    let gap = s.y_of(ticks[0]) - s.y_of(ticks[1]);
    assert!(gap >= LABEL_GAP_PX);
}
