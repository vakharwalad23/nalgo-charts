//! The values of an indicator in the legend and on the price axis.

use nalgo_charts_core::chart::{Chart, ValueTag};
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rect, TextStyle};
use nalgo_charts_core::scale::Scale;

use crate::Indicator;

/// Left edge of the legend, from its pane.
const LEFT_PX: f64 = 8.0;
/// Gap between two values.
const VALUE_GAP_PX: f64 = 12.0;
/// Room kept between the legend and the price axis.
const RIGHT_PX: f64 = 4.0;

// An indicator's plot values at bar `i` from `top`, each in its own color, onto more rows when
// `pane` is narrow; the next row
pub(super) fn draw_values(
    chart: &Chart,
    p: &mut dyn Painter,
    ind: &Indicator,
    i: usize,
    pane: Rect,
    top: f64,
) -> f64 {
    let row = chart.look().legend_row();
    let left = pane.x + LEFT_PX;
    let (mut x, mut y) = (left, top);
    for (k, plot) in ind.plan().plots.iter().enumerate() {
        let value = ind.row(i).and_then(|r| r.plot(k)).map(|(v, _)| v);
        let digits = plot.precision.map_or(chart.decimals(), |p| p as usize);
        let text = format!(
            "{} {}",
            plot.title,
            value.map_or("-".into(), |v| chart.locale().numbers.text(v, digits))
        );
        let color = ind.plot_color(k, i).unwrap_or(chart.theme.muted);
        let style = TextStyle {
            color,
            size: chart.text_px(),
            align: Align::Left,
            baseline: Baseline::Top,
        };
        let wide = p.measure_text(&text, style.size);
        if x > left && x + wide > pane.right() - RIGHT_PX {
            x = left;
            y += row;
        }
        // Rows stop at the foot of their pane, so a short chart never overprints them
        if y + row <= pane.bottom() {
            p.text(&text, Point::new(x, y), style);
        }
        x += wide + VALUE_GAP_PX;
    }
    y + row
}

/// The last value of each plot as a tag on the axis of `scale`.
pub(super) fn value_tags<'a>(
    chart: &Chart,
    ind: &'a Indicator,
    scale: &Scale,
    out: &mut Vec<ValueTag<'a>>,
) {
    let Some(last) = chart.bars().len().checked_sub(1) else {
        return;
    };
    let names = chart.look().labels.indicator_names;
    for (k, plot) in ind.plan().plots.iter().enumerate() {
        let (Some(v), Some(color)) = (ind.plot_value(k, last), ind.plot_color(k, last)) else {
            continue;
        };
        let decimals = match plot.precision {
            Some(p) if !ind.overlay() => p as usize,
            _ => chart.tag_decimals(scale),
        };
        out.push(ValueTag {
            // The tag rides beside the line's drawn end and reads its real value
            y: scale.y_of(ind.drawn_value(k, last).unwrap_or(v)),
            text: chart.price_text(scale, v, decimals),
            name: names.then_some(plot.title.as_str()),
            color,
        });
    }
}
