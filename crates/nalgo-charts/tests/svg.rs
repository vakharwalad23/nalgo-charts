//! The chart as an SVG picture.

use nalgo_charts::bars::Bar;
use nalgo_charts::chart::ChartType;
use nalgo_charts::{Chart, to_svg};

const MIN: i64 = 60_000;

fn chart(label: &str) -> Chart {
    let mut chart = Chart::new(label, MIN);
    chart.resize(600.0, 400.0);
    let bars = (0..80).map(|i| Bar {
        time: 1_767_225_600_000 + i * MIN,
        open: 100.0,
        high: 104.0,
        low: 98.0,
        close: if i % 2 == 0 { 102.0 } else { 99.0 },
        volume: 10.0,
    });
    chart.load(bars.collect(), false);
    chart
}

#[test]
fn a_picture_holds_the_bars_and_the_axes() {
    let svg = to_svg(&chart("1m"));
    assert!(svg.starts_with("<svg xmlns="));
    assert!(svg.contains("viewBox=\"0 0 600 400\""));
    assert!(svg.matches("<rect ").count() > 80);
    assert!(svg.contains(">102.00</text>"));
    assert!(!svg.contains("NaN") && !svg.contains("inf"));
}

#[test]
fn every_clip_is_closed() {
    let mut chart = chart("1m");
    for kind in [
        ChartType::Candles,
        ChartType::Area,
        ChartType::Baseline,
        ChartType::Line,
    ] {
        chart.set_chart_type(kind);
        let svg = to_svg(&chart);
        assert_eq!(svg.matches("<svg ").count(), svg.matches("</svg>").count());
        assert_eq!(
            svg.matches("<text ").count(),
            svg.matches("</text>").count()
        );
        assert!(!svg.contains("width=\"-") && !svg.contains("height=\"-"));
    }
}

#[test]
fn a_text_cannot_leave_its_place() {
    let svg = to_svg(&chart("</text><script>&\u{7}"));
    assert!(!svg.contains("<script>"));
    assert!(!svg.contains('\u{7}'));
}
