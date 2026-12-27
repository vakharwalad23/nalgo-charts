//! The built-in engine: indicators written in the indicator language, compiled and run
//! in process.

use std::sync::Arc;

use nalgo_charts_lang::Severity;
use nalgo_charts_lang::chart::{ChartBar, ChartRunner, ChartSummary, Sessions, summary};
use nalgo_charts_lang::compile::{Context, InputValues, Limits, check_text_in};
use nalgo_charts_lang::tree::{self, Placement, Timeframe};
use nalgo_charts_time::{Timestamp, Zone};

use super::engine::{Compiled, IndicatorEngine, IndicatorError, IndicatorRunner};
use super::plan::{
    Background, Fill, Hline, LineStyle, Marker, MarkerAt, MarkerShape, Plan, Plot, PlotStyle,
};
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::paint::Rgba;

/// The indicator language linked into the chart.
#[derive(Clone, Copy, Debug, Default)]
pub struct NslEngine;

impl IndicatorEngine for NslEngine {
    fn compile(
        &self,
        text: &str,
        timeframe: &str,
        inputs: &str,
    ) -> Result<Compiled, IndicatorError> {
        let inputs = inputs_of(inputs).ok_or(IndicatorError::Inputs)?;
        let tf = Timeframe::from_text(timeframe)
            .ok_or_else(|| IndicatorError::Timeframe(timeframe.to_owned()))?;
        let context = Context {
            chart_timeframe: Some(tf),
        };
        let (_, compiled) = check_text_in(text, &inputs, &Limits::default(), &context);
        let Some(program) = compiled.program else {
            let errors: Vec<_> = compiled
                .diagnostics
                .0
                .into_iter()
                .filter(|d| d.severity == Severity::Error)
                .collect();
            let json = serde_json::to_string(&errors).unwrap_or_else(|_| "[]".to_owned());
            return Err(IndicatorError::Invalid(json));
        };
        let chart = program
            .chart
            .as_ref()
            .ok_or(IndicatorError::NotAnIndicator)?;
        let plan = plan(&summary(chart));
        let runner = ChartRunner::new(Arc::new(program), tf, Sessions::default())
            .map_err(|_| IndicatorError::NotAnIndicator)?;
        Ok(Compiled {
            plan,
            runner: Box::new(NslRunner(runner)),
        })
    }
}

fn inputs_of(json: &str) -> Option<InputValues> {
    if json.is_empty() {
        return Some(InputValues::new());
    }
    serde_json::from_str(json).ok()
}

/// What compiling a text for a chart of `timeframe` finds, as the JSON object
/// `{"diagnostics", "summary"}`, the summary null when the text has an error; `None` when `inputs`
/// is neither empty nor a JSON object.
pub fn check(text: &str, timeframe: &str, inputs: &str) -> Option<String> {
    let context = Context {
        chart_timeframe: Timeframe::from_text(timeframe),
    };
    let (_, compiled) = check_text_in(text, &inputs_of(inputs)?, &Limits::default(), &context);
    let chart = compiled.program.as_ref().and_then(|p| p.chart.as_ref());
    serde_json::to_string(&serde_json::json!({
        "diagnostics": compiled.diagnostics.0,
        "summary": chart.map(summary),
    }))
    .ok()
}

#[derive(Debug)]
struct NslRunner(ChartRunner);

impl IndicatorRunner for NslRunner {
    fn set_sessions(&mut self, sessions: &[(i64, i64)], zone: &Zone) {
        self.0.set_sessions(Sessions::new(zone.clone(), sessions));
    }

    fn run(&mut self, bars: &[Bar], closed: usize, rows: &mut Vec<f64>) {
        let chart: Vec<ChartBar> = bars.iter().filter_map(chart_bar).collect();
        rows.append(&mut self.0.run(&chart, closed.min(chart.len())));
    }

    fn push_closed(&mut self, bar: &Bar, rows: &mut Vec<f64>) {
        if let Some(bar) = chart_bar(bar) {
            self.0.push_closed(&bar, rows);
        }
    }

    fn eval_forming(&mut self, bar: &Bar, rows: &mut Vec<f64>) {
        if let Some(bar) = chart_bar(bar) {
            self.0.eval_forming(&bar, rows);
        }
    }

    fn again(&self) -> Option<Box<dyn IndicatorRunner>> {
        let mut runner = self.0.clone();
        runner.run(&[], 0);
        Some(Box::new(Self(runner)))
    }
}

fn chart_bar(b: &Bar) -> Option<ChartBar> {
    Some(ChartBar {
        time: Timestamp::from_ms(b.time)?,
        open: b.open,
        high: b.high,
        low: b.low,
        close: b.close,
        volume: b.volume,
    })
}

fn plan(s: &ChartSummary) -> Plan {
    Plan {
        overlay: s.placement == Placement::Overlay,
        plots: s
            .plots
            .iter()
            .map(|p| Plot {
                title: p.title.clone(),
                style: plot_style(p.style),
                width: p.width,
                color: p.color.as_deref().and_then(Rgba::parse),
                precision: p.precision,
            })
            .collect(),
        hlines: s
            .hlines
            .iter()
            .filter_map(|h| {
                Some(Hline {
                    value: h.value,
                    color: Rgba::parse(&h.color)?,
                    style: line_style(h.style),
                })
            })
            .collect(),
        fills: s
            .fills
            .iter()
            .map(|f| Fill { opacity: f.opacity })
            .collect(),
        markers: s
            .markers
            .iter()
            .map(|m| Marker {
                text: m.text.clone(),
                shape: marker_shape(m.shape),
                at: MarkerAt::from_word(&m.at).unwrap_or_default(),
            })
            .collect(),
        backgrounds: s
            .backgrounds
            .iter()
            .map(|b| Background { opacity: b.opacity })
            .collect(),
    }
}

const fn plot_style(style: tree::PlotStyle) -> PlotStyle {
    match style {
        tree::PlotStyle::Line => PlotStyle::Line,
        tree::PlotStyle::Step => PlotStyle::Step,
        tree::PlotStyle::Histogram => PlotStyle::Histogram,
        tree::PlotStyle::Columns => PlotStyle::Columns,
        tree::PlotStyle::Circles => PlotStyle::Circles,
        tree::PlotStyle::Area => PlotStyle::Area,
        tree::PlotStyle::Crosses => PlotStyle::Crosses,
    }
}

const fn line_style(style: tree::LineStyle) -> LineStyle {
    match style {
        tree::LineStyle::Solid => LineStyle::Solid,
        tree::LineStyle::Dashed => LineStyle::Dashed,
        tree::LineStyle::Dotted => LineStyle::Dotted,
    }
}

const fn marker_shape(shape: tree::MarkerShape) -> MarkerShape {
    match shape {
        tree::MarkerShape::TriangleUp => MarkerShape::TriangleUp,
        tree::MarkerShape::TriangleDown => MarkerShape::TriangleDown,
        tree::MarkerShape::Circle => MarkerShape::Circle,
        tree::MarkerShape::Square => MarkerShape::Square,
        tree::MarkerShape::Cross => MarkerShape::Cross,
        tree::MarkerShape::Label => MarkerShape::Label,
    }
}
