//! What a host of the engine does: loads bars, adds plugins, passes trades and presses on, reads
//! the events and draws. The chart ends in `plugins.svg`.
//!
//! `cargo run -p nalgo-charts --features full --example plugins`

#![allow(clippy::print_stdout)]

use nalgo_charts::alerts::{AlertEvent, AlertsChart};
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::{Pointer, PointerKind, PointerType};
use nalgo_charts::drawings::{DrawingTool, DrawingsChart};
use nalgo_charts::indicators::{IndicatorsChart, built_in};
use nalgo_charts::paint::Point;
use nalgo_charts::price::from_chart;
use nalgo_charts::volume_profile::VolumeProfileChart;
use nalgo_charts::{Chart, to_svg, with_plugins};
use rust_decimal::dec;

const MINUTE: i64 = 60_000;
const START: i64 = 1_767_225_600_000;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let price = |minute: i64| {
        let at = minute as f64;
        100.0 + 6.0 * (at / 40.0).sin() + 2.0 * (at / 7.0).sin() + 0.4 * (at * 1.3).sin()
    };
    let bar = |minute: i64| {
        let (open, close) = (price(minute), price(minute + 1));
        Bar {
            time: START + minute * MINUTE,
            open,
            high: open.max(close) + 0.3,
            low: open.min(close) - 0.3,
            close,
            volume: 500.0 + 300.0 * (close - open).abs(),
        }
    };

    let mut chart = with_plugins(Chart::new("1m", MINUTE));
    chart.resize(1100.0, 640.0);
    chart.load((0..400).map(bar).collect(), true);

    chart.set_volume_profile(24);
    for wanted in ["ema-ribbon", "macd"] {
        if let Some(found) = built_in(wanted) {
            chart.set_indicator(found.id, found.text, "{}")?;
        }
    }

    // A tool in hand turns two presses into a trend line
    chart.set_tool(DrawingTool::from_name("segment"));
    for (x, y) in [(300.0, 260.0), (700.0, 160.0)] {
        for kind in [PointerKind::Down, PointerKind::Up] {
            let at = Point::new(x, y);
            chart.pointer(Pointer {
                kind,
                id: 1,
                device: PointerType::Mouse,
                at,
            });
        }
    }
    println!("{} drawing", chart.drawings().len());

    // Trades reach the forming bar, and an alert on their way
    let last = price(400);
    chart.set_alert(
        "up",
        "Up",
        from_chart(last + 1.0).unwrap_or(dec!(100)).round_dp(2),
        false,
    );
    for step in 1..=20 {
        chart.tick(
            START + 400 * MINUTE + step * 100,
            last + 0.1 * step as f64,
            5.0,
        );
    }
    for event in chart.take_events() {
        if let Some(AlertEvent::Fired { id, price }) = event.of() {
            println!("alert {id} fired at {price}");
        }
    }

    std::fs::write("plugins.svg", to_svg(&chart))?;
    Ok(())
}
