//! Trades marked on their bars: an arrow under the bar for a buy and over it for a sell, a tick at
//! the fill price, and the trade's words where they fit.

use crate::rules::Side;
use nalgo_charts_core::chart::{Chart, Frame};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::order::sort_by_key;
use nalgo_charts_core::paint::{
    Align, Baseline, Painter, Point, Rect, Rgba, Stroke, TextStyle, text_width,
};

/// Most trade marks a chart holds.
pub const MAX_TRADE_MARKS: usize = 2_000;
/// Longest mark label, in characters.
const MAX_LABEL: usize = 48;
/// Height of an arrow, and half the width of its head.
const ARROW_PX: f64 = 10.0;
const HEAD_PX: f64 = 4.5;
/// Half the width of the shaft.
const SHAFT_PX: f64 = 1.25;
/// Gap between the bar and its first arrow, and between two arrows of one bar.
const GAP_PX: f64 = 3.0;
/// Half the length of the tick at the fill price.
const TICK_PX: f64 = 4.0;

/// One fill shown on the bar it happened in.
#[derive(Clone, Debug, PartialEq)]
pub struct TradeMark {
    /// Fill time, UTC milliseconds; the bar that holds it carries the mark.
    pub time: i64,
    /// Fill price.
    pub price: f64,
    /// Which way it traded.
    pub side: Side,
    /// Words past the arrow, such as `Buy long`; may be empty.
    pub label: String,
}

/// Every mark of a JSON array of `{"time","price","side","label"}` that reads, in order.
pub fn parse_trade_marks(raw: &Json) -> Vec<TradeMark> {
    raw.list()
        .map(|items| items.iter().filter_map(parse_mark).collect())
        .unwrap_or_default()
}

fn parse_mark(raw: &Json) -> Option<TradeMark> {
    let side = match raw.get("side")?.text()? {
        "buy" => Side::Buy,
        "sell" => Side::Sell,
        _ => return None,
    };
    Some(TradeMark {
        time: raw.get("time")?.number()? as i64,
        price: raw.get("price")?.number()?,
        side,
        label: raw
            .get("label")
            .and_then(Json::text_owned)
            .unwrap_or_default(),
    })
}

/// The marks a chart keeps of these, oldest first: a price that is not finite and marks past
/// `MAX_TRADE_MARKS` are dropped, and labels are cut to a short line.
pub(crate) fn kept(marks: Vec<TradeMark>) -> Vec<TradeMark> {
    let mut kept: Vec<TradeMark> = marks
        .into_iter()
        .filter(|m| m.price.is_finite())
        .take(MAX_TRADE_MARKS)
        .map(|m| TradeMark {
            label: m.label.chars().take(MAX_LABEL).collect(),
            ..m
        })
        .collect();
    sort_by_key(&mut kept, |m| m.time);
    kept
}

// The bar a time falls in; none before the first bar or past the end of the last one
fn bar_holding(chart: &Chart, time: i64) -> Option<usize> {
    let bars = chart.bars().as_slice();
    let i = bars.partition_point(|b| b.time <= time).checked_sub(1)?;
    (i + 1 < bars.len() || chart.bars().index_of_time(time) < bars.len() as f64).then_some(i)
}

pub(crate) fn draw(marks: &[TradeMark], chart: &Chart, p: &mut dyn Painter, frame: &Frame) {
    let Some((from, to)) = frame.visible else {
        return;
    };
    // Marks are in time order, so the trades of one bar and side stack outward one by one
    let mut stacks: Vec<Stack<'_>> = Vec::new();
    for mark in marks {
        let bar = bar_holding(chart, mark.time);
        let Some(bar) = bar.filter(|i| (from..=to).contains(i)) else {
            continue;
        };
        let open = stacks.iter_mut().rev().take(2);
        match open
            .into_iter()
            .find(|s| s.bar == bar && s.side == mark.side)
        {
            Some(stack) => stack.marks.push(mark),
            None => stacks.push(Stack {
                bar,
                side: mark.side,
                marks: vec![mark],
            }),
        }
    }
    let mut taken: Vec<Rect> = Vec::new();
    let ends: Vec<f64> = stacks
        .iter()
        .map(|s| draw_arrows(chart, p, frame, s, &mut taken))
        .collect();
    for (stack, end) in stacks.iter().zip(ends) {
        draw_words(chart, p, frame, stack, end, &mut taken);
    }
}

// Draws a stack's arrows and price ticks and returns the row its outermost arrow ends at
fn draw_arrows(
    chart: &Chart,
    p: &mut dyn Painter,
    frame: &Frame,
    stack: &Stack<'_>,
    taken: &mut Vec<Rect>,
) -> f64 {
    let plot = frame.layout.plot;
    let (low, high) = chart.series_range(stack.bar, stack.bar).unwrap_or_default();
    let (edge, out) = match stack.side {
        Side::Buy => (frame.price.y_of(low), 1.0),
        Side::Sell => (frame.price.y_of(high), -1.0),
    };
    let x = chart.bar_x(frame, stack.bar);
    let mut end = edge;
    for (nth, mark) in stack.marks.iter().enumerate() {
        let tip = edge + out * (GAP_PX + nth as f64 * (ARROW_PX + GAP_PX));
        let top = tip.min(tip + out * ARROW_PX);
        // A bar at the edge of the pane keeps its arrow in view, over the bar
        let shift = top.min(plot.bottom() - ARROW_PX).max(plot.y) - top;
        let (tip, tail) = (tip + shift, tip + shift + out * ARROW_PX);
        p.fill_path(&arrow(x, tip, tail), side_color(chart, stack.side));
        taken.push(Rect::new(x - HEAD_PX, top + shift, HEAD_PX * 2.0, ARROW_PX));
        let y = frame.price.y_of(mark.price);
        p.stroke_path(
            &[Point::new(x - TICK_PX, y), Point::new(x + TICK_PX, y)],
            Stroke::solid(chart.theme.text, 1.5),
        );
        end = tail;
    }
    end
}

// Writes a stack's words past its arrows, clear of the candles; crowded trades keep their
// arrows and lose their words
fn draw_words(
    chart: &Chart,
    p: &mut dyn Painter,
    frame: &Frame,
    stack: &Stack<'_>,
    end: f64,
    taken: &mut Vec<Rect>,
) {
    let plot = frame.layout.plot;
    let size = chart.text_px();
    let x = chart.bar_x(frame, stack.bar);
    let mut row = match stack.side {
        Side::Buy => end + GAP_PX,
        Side::Sell => end - GAP_PX - size,
    };
    for mark in stack.marks.iter().filter(|m| !m.label.is_empty()) {
        let width = text_width(&mark.label, size);
        let left = (x - width / 2.0).min(plot.right() - width).max(plot.x);
        let room = Rect::new(left, row, width, size);
        if room.y < plot.y || room.bottom() > plot.bottom() {
            return;
        }
        if taken.iter().any(|t| overlaps(t, &room)) {
            continue;
        }
        p.text(
            &mark.label,
            Point::new(left + width / 2.0, row),
            TextStyle {
                color: side_color(chart, stack.side),
                size,
                align: Align::Center,
                baseline: Baseline::Top,
            },
        );
        taken.push(room);
        row += match stack.side {
            Side::Buy => size + 2.0,
            Side::Sell => -size - 2.0,
        };
    }
}

const fn side_color(chart: &Chart, side: Side) -> Rgba {
    match side {
        Side::Buy => chart.theme.up,
        Side::Sell => chart.theme.down,
    }
}

// The trades of one side on one bar
struct Stack<'a> {
    bar: usize,
    side: Side,
    marks: Vec<&'a TradeMark>,
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

// A head as deep as it is wide on a short shaft
fn arrow(x: f64, tip: f64, tail: f64) -> [Point; 7] {
    let neck = tip + (tail - tip) * 0.5;
    [
        Point::new(x, tip),
        Point::new(x + HEAD_PX, neck),
        Point::new(x + SHAFT_PX, neck),
        Point::new(x + SHAFT_PX, tail),
        Point::new(x - SHAFT_PX, tail),
        Point::new(x - SHAFT_PX, neck),
        Point::new(x - HEAD_PX, neck),
    ]
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
