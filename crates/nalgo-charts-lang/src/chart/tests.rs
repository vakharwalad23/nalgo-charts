use std::sync::Arc;

use nalgo_charts_time::{Date, Timestamp};

use super::*;
use crate::compile::{Context, InputValues, Limits, check_text_in};

fn program(text: &str, chart: Timeframe) -> Arc<Program> {
    let c = check_text_in(
        text,
        &InputValues::new(),
        &Limits::default(),
        &Context {
            chart_timeframe: Some(chart),
        },
    )
    .1;
    let errors: Vec<_> = c.diagnostics.0.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    Arc::new(c.program.unwrap())
}

fn minute() -> Timeframe {
    Timeframe::Minutes { n: 1 }
}

// Minute bars from 09:15 IST on a Monday, closing 100, 101, ...
fn bars(n: usize, from_minute: i64) -> Vec<ChartBar> {
    let open = Timestamp::from_local(
        Date::new(2026, 10, 5).ok().unwrap().at(9, 15, 0, 0),
        sessions::ist(),
    )
    .unwrap();
    (0..n)
        .map(|i| {
            let c = 100.0 + i as f64;
            ChartBar {
                time: open + nalgo_charts_time::SignedDuration::from_mins(from_minute + i as i64),
                open: c - 0.5,
                high: c + 1.0,
                low: c - 1.0,
                close: c,
                volume: 10.0,
            }
        })
        .collect()
}

fn runner(text: &str) -> ChartRunner {
    ChartRunner::new(program(text, minute()), minute(), Sessions::default()).unwrap()
}

#[test]
fn rows_hold_values_and_colors() {
    let mut r = runner(
        "indicator \"t\"\nplot sma(chart.close, 3) \"s\" color if chart.close > 101 then green else red\n",
    );
    assert_eq!(r.width(), 2);
    let out = r.run(&bars(4, 0), 4);
    assert_eq!(out.len(), 8);
    assert!(out[0].is_nan());
    assert!(out[2].is_nan());
    assert_eq!(out[4], 101.0);
    assert_eq!(out[3], f64::from(0xe0_46_4c_u32));
    assert_eq!(out[5], f64::from(0x26_a6_5b_u32));
    assert_eq!(out[6], 102.0);
}

#[test]
fn a_forming_bar_rolls_back() {
    let text = "indicator \"t\"\nvar n = 0\non bar chart\n  set n = n + 1\nend\nplot n \"n\"\nplot ema(chart.close, 2) \"e\"\n";
    let mut r = runner(text);
    let all = bars(5, 0);
    let mut out = Vec::new();
    for b in &all[..4] {
        r.push_closed(b, &mut out);
    }
    let mut forming = Vec::new();
    r.eval_forming(&all[4], &mut forming);
    r.eval_forming(&all[4], &mut forming);
    assert_eq!(forming[0], 5.0);
    assert_eq!(forming[4], 5.0);
    assert_eq!(forming[2], forming[6]);
    let mut closed = Vec::new();
    r.push_closed(&all[4], &mut closed);
    assert_eq!(closed, forming[..4]);
    let full = runner(text).run(&all, 5);
    assert_eq!(&full[16..], &closed[..]);
}

#[test]
fn longer_series_skip_a_partial_first_bar() {
    let text = "indicator \"t\"\nseries f = chart every 5m\nplot f.close \"f\"\n";
    let mut r = runner(text);
    let out = r.run(&bars(12, 2), 12);
    let values: Vec<f64> = out.iter().step_by(2).copied().collect();
    // Bars start at 09:17: the 09:15 bucket is partial, the 09:20 one closes on the 09:24 bar
    assert!(values[..7].iter().all(|v| v.is_nan()), "{values:?}");
    assert_eq!(values[7], 107.0);
    let mut r = runner(text);
    let out = r.run(&bars(5, 0), 5);
    assert_eq!(out[8], 104.0);
}

#[test]
fn markers_fills_and_backgrounds_fill_their_slots() {
    let mut r = runner(
        "indicator \"t\"\noverlay\nplot chart.close \"c\"\nhline 102 \"h\"\nfill \"c\", \"h\" color blue\nmarker chart.close > 101 \"up\" at above\nbackground chart.close == 100\n",
    );
    assert_eq!(r.width(), 2 + 3 + 2 + 1);
    let out = r.run(&bars(3, 0), 3);
    let row = |i: usize| &out[i * 8..i * 8 + 8];
    assert_eq!(row(0)[2], 100.0);
    assert_eq!(row(0)[3], 102.0);
    assert!(row(0)[5].is_nan());
    assert!(!row(0)[7].is_nan());
    assert_eq!(row(2)[5], 103.0);
    assert!(row(2)[7].is_nan());
}

#[test]
fn daily_vars_reset_at_each_session_and_time_reads_the_bar() {
    let text = "indicator \"t\"\nvar n = 0 daily\non bar chart\n  set n = n + 1\nend\nplot n \"n\"\nplot minutes_since_open() \"m\"\n";
    // The calendar's table gives the minutes since 09:15 on both days
    let day = |d: i8| {
        let at = |h: i8, m: i8| {
            Timestamp::from_local(
                Date::new(2026, 10, d).ok().unwrap().at(h, m, 0, 0),
                sessions::ist(),
            )
            .unwrap()
        };
        SessionDay::from_times(at(9, 15), at(15, 30))
    };
    let table = Sessions::new(vec![day(5), day(6)]);
    let mut r = ChartRunner::new(program(text, minute()), minute(), table).unwrap();
    let mut b = bars(2, 0);
    let mut next = bars(1, 0);
    next[0].time += nalgo_charts_time::days(1);
    b.extend(next);
    let out = r.run(&b, 3);
    assert_eq!([out[0], out[4], out[8]], [1.0, 2.0, 1.0], "{out:?}");
    assert_eq!([out[2], out[6]], [1.0, 2.0]);
}

#[test]
fn strategies_do_not_run_on_charts() {
    let p = crate::compile::check_text(
        "strategy \"s\"\ninstrument a = \"A.X\"\nseries b = a every 5m\non bar b\n  notify \"x\"\nend\n",
        &InputValues::new(),
        &Limits::default(),
    )
    .1
    .program
    .unwrap();
    let err = ChartRunner::new(Arc::new(p), minute(), Sessions::default()).unwrap_err();
    assert_eq!(err, ChartError::NotAnIndicator);
}
