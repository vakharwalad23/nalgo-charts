//! The plot, line, fill, marker and background items of an indicator and their colors.

use super::{Compiler, Lowered, Scope};
use crate::diag::Span;
use crate::ir::{
    BackgroundIr, ChartIr, EdgeIr, Ex, FillIr, HlineIr, MarkerAtIr, MarkerIr, PlotIr, Ty, Value,
};
use crate::tree::{Expr, ExprKind, Fill, Item, MarkerAt, MarkerShape, Placement, Plot, PlotStyle};

/// The series every indicator reads: the bars of the chart it is on.
pub const CHART: &str = "chart";

/// Color names an indicator may write instead of `#rrggbb`, matching the chart's line colors.
pub const PALETTE: &[(&str, u32)] = &[
    ("gold", 0xd4_a3_23),
    ("blue", 0x3b_82_c4),
    ("purple", 0xb2_5b_d6),
    ("orange", 0xe0_70_3c),
    ("teal", 0x2f_a5_8f),
    ("grey", 0x8a_8f_99),
    ("green", 0x26_a6_5b),
    ("red", 0xe0_46_4c),
];

/// Colors plots take in order when they name none, the chart's line palette.
const LINE_COLORS: [u32; 6] = [
    0xd4_a3_23, 0x3b_82_c4, 0xb2_5b_d6, 0xe0_70_3c, 0x2f_a5_8f, 0x8a_8f_99,
];
const GREY: u32 = 0x8a_8f_99;
const BLUE: u32 = 0x3b_82_c4;
const UP: u32 = 0x2f_a5_8f;
const DOWN: u32 = 0xe0_70_3c;
/// Opacity of a fill or background that names none.
const DEFAULT_OPACITY: f64 = 0.1;
const MAX_WIDTH: u32 = 4;
const MAX_PRECISION: u32 = 10;

/// `0xRRGGBB` from `#rrggbb`.
pub fn parse_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// `#rrggbb` from `0xRRGGBB`.
pub fn color_text(color: u32) -> String {
    format!("#{:06x}", color & 0x00ff_ffff)
}

impl Compiler<'_> {
    pub(crate) fn compile_chart(&mut self) {
        if !self.is_indicator() {
            return;
        }
        let tree = self.tree;
        let mut chart = ChartIr::default();
        let mut placements = 0usize;
        let mut statements = 0usize;
        for (index, item) in tree.items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            match item {
                Item::Placement { placement, span } => {
                    placements += 1;
                    if placements > 1 {
                        self.error(
                            "duplicate_setting",
                            "`overlay` or `pane` is given twice",
                            *span,
                        );
                    }
                    chart.placement = *placement;
                }
                Item::Plot(plot) => {
                    statements += 1;
                    if let Some(p) = self.plot(plot, chart.plots.len()) {
                        self.unique_title(&chart, &p.title, plot.span);
                        chart.plots.push(p);
                    }
                }
                Item::Hline(h) => {
                    statements += 1;
                    let value = self.fixed_number(&h.value, "the line's level");
                    let color = self.fixed_color(h.color.as_ref(), GREY);
                    self.unique_title(&chart, &h.title, h.span);
                    if let Some(value) = value {
                        chart.hlines.push(HlineIr {
                            title: h.title.clone(),
                            value,
                            color,
                            style: h.style.unwrap_or_default(),
                        });
                    }
                }
                Item::Fill(fill) => {
                    statements += 1;
                    if let Some(f) = self.fill(fill, &chart) {
                        chart.fills.push(f);
                    }
                }
                Item::Marker(m) => {
                    statements += 1;
                    let condition = self.typed(
                        &m.condition,
                        Ty::Bool,
                        "the marker condition",
                        &Scope::default(),
                    );
                    let shape = m.shape.unwrap_or_default();
                    let at = match &m.at {
                        Some(MarkerAt::Above) => MarkerAtIr::Above,
                        Some(MarkerAt::Below) => MarkerAtIr::Below,
                        Some(MarkerAt::Value { value }) => {
                            MarkerAtIr::Value(self.plotted(value, "the marker's value"))
                        }
                        None if shape == MarkerShape::TriangleDown => MarkerAtIr::Above,
                        None => MarkerAtIr::Below,
                    };
                    let fallback = if matches!(at, MarkerAtIr::Above) {
                        DOWN
                    } else {
                        UP
                    };
                    let color = self.color(m.color.as_ref(), fallback);
                    chart.markers.push(MarkerIr {
                        text: m.text.clone(),
                        condition,
                        shape,
                        at,
                        color,
                    });
                }
                Item::Background(b) => {
                    statements += 1;
                    let condition = self.typed(
                        &b.condition,
                        Ty::Bool,
                        "the background condition",
                        &Scope::default(),
                    );
                    let color = self.color(b.color.as_ref(), BLUE);
                    let opacity = self.opacity(b.opacity.as_ref());
                    chart.backgrounds.push(BackgroundIr {
                        condition,
                        color,
                        opacity,
                    });
                }
                _ => {}
            }
            self.pop();
        }
        if statements > self.limits.plots {
            self.error(
                "too_many",
                format!(
                    "{statements} plot, hline, fill, marker and background statements; at most {} are allowed",
                    self.limits.plots
                ),
                Span::default(),
            );
        }
        if statements == 0 {
            self.warn(
                "no_plots",
                "the indicator has no plot, hline, fill, marker or background, so it draws nothing",
                self.tree.span,
            );
        }
        chart.inputs = self.input_specs.clone();
        if placements == 0 {
            chart.placement = Placement::default();
        }
        self.chart = Some(chart);
    }

    fn unique_title(&mut self, chart: &ChartIr, title: &str, span: Span) {
        let taken = chart.plots.iter().any(|p| p.title == title)
            || chart.hlines.iter().any(|h| h.title == title);
        if taken {
            self.error(
                "duplicate_title",
                format!("another plot or line is titled \"{title}\"; fills name them by title"),
                span,
            );
        }
    }

    // A number or percent per bar; percents are drawn in percent points
    fn plotted(&mut self, e: &Expr, what: &str) -> Ex {
        let l = self.lower(e, &Scope::default());
        match l.ty {
            Ty::Number | Ty::Any => l.ex,
            Ty::Percent => Ex::Binary(
                crate::ir::BinOp::Mul,
                Box::new(l.ex),
                Box::new(Ex::Const(Value::Num(100.0))),
            ),
            other => {
                self.error(
                    "type_mismatch",
                    format!("{what} must be a number or percent, found {}", other.name()),
                    e.span,
                );
                Ex::Const(Value::Na)
            }
        }
    }

    fn plot(&mut self, plot: &Plot, index: usize) -> Option<PlotIr> {
        let value = self.plotted(&plot.value, "a plot");
        let fallback = LINE_COLORS[index % LINE_COLORS.len()];
        let color = self.color(plot.color.as_ref(), fallback);
        let fixed_color = match &color {
            Ex::Const(Value::Color(c)) => Some(*c),
            _ => None,
        };
        let width = plot.width.unwrap_or(1);
        if !(1..=MAX_WIDTH).contains(&width) {
            self.error(
                "out_of_range",
                format!("width runs from 1 to {MAX_WIDTH}"),
                plot.span,
            );
        }
        if plot.precision.is_some_and(|p| p > MAX_PRECISION) {
            self.error(
                "out_of_range",
                format!("precision runs from 0 to {MAX_PRECISION}"),
                plot.span,
            );
        }
        Some(PlotIr {
            title: plot.title.clone(),
            value,
            color,
            fixed_color,
            width: width.clamp(1, MAX_WIDTH),
            style: plot.style.unwrap_or(PlotStyle::Line),
            precision: plot.precision.map(|p| p.min(MAX_PRECISION)),
            span: plot.span,
        })
    }

    fn fill(&mut self, fill: &Fill, chart: &ChartIr) -> Option<FillIr> {
        let from = self.edge(&fill.from, chart)?;
        let to = self.edge(&fill.to, chart)?;
        let fallback = match (&from, &to) {
            (EdgeIr::Plot(p), _) | (_, EdgeIr::Plot(p)) => chart
                .plots
                .get(*p)
                .and_then(|p| p.fixed_color)
                .unwrap_or(BLUE),
            (EdgeIr::Hline(h), _) | (_, EdgeIr::Hline(h)) => {
                chart.hlines.get(*h).map_or(BLUE, |h| h.color)
            }
            _ => BLUE,
        };
        let color = self.color(fill.color.as_ref(), fallback);
        let opacity = self.opacity(fill.opacity.as_ref());
        Some(FillIr {
            from,
            to,
            color,
            opacity,
        })
    }

    // A plot or hline by title, or a value per bar
    fn edge(&mut self, e: &Expr, chart: &ChartIr) -> Option<EdgeIr> {
        if let ExprKind::Text { value } = &e.kind {
            if let Some(p) = chart.plots.iter().position(|p| &p.title == value) {
                return Some(EdgeIr::Plot(p));
            }
            if let Some(h) = chart.hlines.iter().position(|h| &h.title == value) {
                return Some(EdgeIr::Hline(h));
            }
            self.error(
                "unknown_plot",
                format!("no plot or hline above is titled \"{value}\""),
                e.span,
            );
            return None;
        }
        Some(EdgeIr::Value(self.plotted(e, "a fill edge")))
    }

    // A color per bar, or the fallback when none is written
    fn color(&mut self, e: Option<&Expr>, fallback: u32) -> Ex {
        let Some(e) = e else {
            return Ex::Const(Value::Color(fallback));
        };
        let l = self.lower(e, &Scope::default());
        if !self.expect(&l, Ty::Color, "the color", e.span) {
            return Ex::Const(Value::Color(fallback));
        }
        l.ex
    }

    fn fixed_color(&mut self, e: Option<&Expr>, fallback: u32) -> u32 {
        match self.color(e, fallback) {
            Ex::Const(Value::Color(c)) => c,
            _ => {
                if let Some(e) = e {
                    self.error(
                        "not_constant",
                        "a line's color is fixed: a color or an input",
                        e.span,
                    );
                }
                fallback
            }
        }
    }

    fn fixed_number(&mut self, e: &Expr, what: &str) -> Option<f64> {
        let l = self.lower(e, &Scope::default());
        match (l.ty, l.value()) {
            (Ty::Any, _) => None,
            (Ty::Number, Some(Value::Num(n))) => Some(*n),
            (Ty::Percent, Some(Value::Num(n))) => Some(n * 100.0),
            (Ty::Number | Ty::Percent, _) => {
                self.error(
                    "not_constant",
                    format!("{what} must be fixed: a number or an input"),
                    e.span,
                );
                None
            }
            (other, _) => {
                self.error(
                    "type_mismatch",
                    format!("{what} must be a number, found {}", other.name()),
                    e.span,
                );
                None
            }
        }
    }

    fn opacity(&mut self, e: Option<&Expr>) -> f64 {
        let Some(e) = e else {
            return DEFAULT_OPACITY;
        };
        let l = self.lower(e, &Scope::default());
        match (l.ty, l.value()) {
            (Ty::Percent, Some(Value::Num(p))) if (0.0..=1.0).contains(p) => *p,
            (Ty::Any, _) => DEFAULT_OPACITY,
            _ => {
                self.error(
                    "out_of_range",
                    "opacity is a fixed percent from 0% to 100%",
                    e.span,
                );
                DEFAULT_OPACITY
            }
        }
    }

    pub(crate) fn color_value(&mut self, text: &str, span: Span) -> Lowered {
        match parse_color(text) {
            Some(c) => Lowered::constant(Value::Color(c), Ty::Color),
            None => {
                self.error(
                    "invalid_color",
                    format!("`{text}` is not a color #rrggbb"),
                    span,
                );
                Lowered::any()
            }
        }
    }
}
