//! The first chart of the README: made-up bars, drawn into `chart.svg`.
//!
//! `cargo run -p nalgo-charts --features svg --example first_chart`

use nalgo_charts::{Chart, bars::Bar, to_svg};

fn main() -> std::io::Result<()> {
    let price = |hour: i64| 100.0 + 8.0 * (hour as f64 / 9.0).sin() + (hour as f64 * 1.7).sin();
    let bar = |hour: i64| {
        let (open, close) = (price(hour), price(hour + 1));
        let (high, low) = (open.max(close) + 0.6, open.min(close) - 0.6);
        let time = 1_767_225_600_000 + hour * 3_600_000;
        Bar {
            time,
            open,
            high,
            low,
            close,
            volume: 900.0 + 300.0 * (close - open).abs(),
        }
    };
    let mut chart = Chart::new("1h", 3_600_000);
    chart.resize(900.0, 500.0);
    chart.load((0..200).map(bar).collect(), false);
    std::fs::write("chart.svg", to_svg(&chart))
}
