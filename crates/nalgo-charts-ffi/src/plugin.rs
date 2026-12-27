//! The indicator engine as a module of its own: the chart calls it through a few functions over
//! numbers and text, so the browser loads the strategy language only when a chart needs it.

use std::fmt::Debug;

use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::indicators::{
    Background, Compiled, Fill, Hline, IndicatorEngine, IndicatorError, IndicatorRunner, LineStyle,
    Marker, MarkerAt, MarkerShape, Plan, Plot, PlotStyle,
};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::paint::Rgba;
use nalgo_charts_time::Zone;

use crate::host::BAR_FIELDS;

/// The functions an indicator module offers. A runner's handle is above zero; bars are
/// `BAR_FIELDS` numbers each, sessions an open and a close each, in milliseconds.
pub trait IndicatorModule: Clone + Debug + Send + Sync + 'static {
    /// Compiles `text` with `options`, a JSON object with `inputs` and `timeframe`: the handle,
    /// 0 when refused, and the JSON answer. `None` when no module is loaded.
    fn compile(&self, text: &str, options: &str) -> Option<(u32, String)>;
    /// Sets a runner's `count` sessions; `numbers` holds their pairs, then the exchange's zone.
    fn sessions(&self, handle: u32, numbers: &[f64], count: usize);
    /// Runs over every bar into `rows`; false when it did not fill them.
    fn run(&self, handle: u32, bars: &[f64], closed: usize, rows: &mut [f64]) -> bool;
    /// Closes a bar into `row`; false when it did not fill it.
    fn push(&self, handle: u32, bar: &[f64], row: &mut [f64]) -> bool;
    /// Evaluates a forming bar into `row`; false when it did not fill it.
    fn forming(&self, handle: u32, bar: &[f64], row: &mut [f64]) -> bool;
    /// A second runner like the first that has taken no bar; `None` when there is none.
    fn again(&self, handle: u32) -> Option<u32>;
    /// Drops a runner.
    fn release(&self, handle: u32);
}

/// An indicator engine behind an `IndicatorModule`.
#[derive(Clone, Debug)]
pub struct PluginEngine<M>(pub M);

impl<M: IndicatorModule> IndicatorEngine for PluginEngine<M> {
    fn compile(
        &self,
        text: &str,
        timeframe: &str,
        inputs: &str,
    ) -> Result<Compiled, IndicatorError> {
        let inputs = if inputs.is_empty() { "{}" } else { inputs };
        let timeframe_json = Json::from(timeframe);
        let options = format!("{{\"timeframe\":{timeframe_json},\"inputs\":{inputs}}}");
        let (handle, answer) = self
            .0
            .compile(text, &options)
            .ok_or(IndicatorError::Unavailable)?;
        let answer = Json::parse(&answer).ok_or(IndicatorError::Unavailable)?;
        if handle == 0 {
            return Err(refusal(&answer, timeframe));
        }
        // The runner is made first so a plan that does not read still releases its handle
        let mut runner = PluginRunner {
            module: self.0.clone(),
            handle,
            width: 0,
        };
        let plan = answer
            .get("summary")
            .and_then(plan)
            .filter(|p| answer.get("width").and_then(Json::number) == Some(p.width() as f64))
            .ok_or(IndicatorError::Unavailable)?;
        runner.width = plan.width();
        Ok(Compiled {
            plan,
            runner: Box::new(runner),
        })
    }
}

fn refusal(answer: &Json, timeframe: &str) -> IndicatorError {
    match answer.get("refused").and_then(Json::text) {
        Some("inputs") => IndicatorError::Inputs,
        Some("timeframe") => IndicatorError::Timeframe(timeframe.to_owned()),
        Some("strategy") => IndicatorError::NotAnIndicator,
        _ => {
            let errors = answer
                .get("diagnostics")
                .and_then(Json::list)
                .unwrap_or_default()
                .iter()
                .filter(|d| d.get("severity").and_then(Json::text) == Some("error"))
                .cloned()
                .collect();
            IndicatorError::Invalid(Json::List(errors).to_string())
        }
    }
}

fn word<T>(raw: &Json, name: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    read(raw.get(name)?.text()?)
}

fn each<T>(raw: &Json, name: &str, read: impl Fn(&Json) -> Option<T>) -> Option<Vec<T>> {
    raw.get(name)?.list()?.iter().map(read).collect()
}

fn plan(raw: &Json) -> Option<Plan> {
    let opacity = |v: &Json| v.get("opacity")?.number();
    Some(Plan {
        overlay: word(raw, "placement", |w| Some(w == "overlay"))?,
        plots: each(raw, "plots", |p| {
            Some(Plot {
                title: p.get("title")?.text()?.to_owned(),
                style: word(p, "style", PlotStyle::from_word)?,
                width: p.get("width")?.number()? as u32,
                color: p.optional("color", |c| Rgba::parse(c.text()?))?,
                precision: p.optional("precision", |n| Some(n.number()? as u32))?,
            })
        })?,
        hlines: each(raw, "hlines", |h| {
            Some(Hline {
                value: h.get("value")?.number()?,
                color: word(h, "color", Rgba::parse)?,
                style: word(h, "style", LineStyle::from_word)?,
            })
        })?,
        fills: each(raw, "fills", |f| {
            Some(Fill {
                opacity: opacity(f)?,
            })
        })?,
        markers: each(raw, "markers", |m| {
            Some(Marker {
                text: m.get("text")?.text()?.to_owned(),
                shape: word(m, "shape", MarkerShape::from_word)?,
                at: word(m, "at", MarkerAt::from_word)?,
            })
        })?,
        backgrounds: each(raw, "backgrounds", |b| {
            Some(Background {
                opacity: opacity(b)?,
            })
        })?,
    })
}

#[derive(Debug)]
struct PluginRunner<M: IndicatorModule> {
    module: M,
    handle: u32,
    width: usize,
}

fn numbers(b: &Bar) -> [f64; BAR_FIELDS] {
    [b.time as f64, b.open, b.high, b.low, b.close, b.volume]
}

impl<M: IndicatorModule> PluginRunner<M> {
    // Room for `count` rows, left as missing values when the module does not fill them, so rows
    // and bars never fall out of step
    fn fill(&self, rows: &mut Vec<f64>, count: usize, call: impl FnOnce(&mut [f64]) -> bool) {
        let from = rows.len();
        rows.resize(from + count * self.width, f64::NAN);
        if let Some(out) = rows.get_mut(from..)
            && !out.is_empty()
            && !call(out)
        {
            out.fill(f64::NAN);
        }
    }
}

impl<M: IndicatorModule> IndicatorRunner for PluginRunner<M> {
    fn set_sessions(&mut self, sessions: &[(i64, i64)], zone: &Zone) {
        let mut numbers: Vec<f64> = sessions
            .iter()
            .flat_map(|(open, close)| [*open as f64, *close as f64])
            .collect();
        numbers.extend(zone.to_numbers());
        self.module.sessions(self.handle, &numbers, sessions.len());
    }

    fn run(&mut self, bars: &[Bar], closed: usize, rows: &mut Vec<f64>) {
        let flat: Vec<f64> = bars.iter().flat_map(numbers).collect();
        self.fill(rows, bars.len(), |out| {
            self.module.run(self.handle, &flat, closed, out)
        });
    }

    fn push_closed(&mut self, bar: &Bar, rows: &mut Vec<f64>) {
        self.fill(rows, 1, |out| {
            self.module.push(self.handle, &numbers(bar), out)
        });
    }

    fn eval_forming(&mut self, bar: &Bar, rows: &mut Vec<f64>) {
        self.fill(rows, 1, |out| {
            self.module.forming(self.handle, &numbers(bar), out)
        });
    }

    fn again(&self) -> Option<Box<dyn IndicatorRunner>> {
        Some(Box::new(Self {
            handle: self.module.again(self.handle)?,
            module: self.module.clone(),
            width: self.width,
        }))
    }
}

impl<M: IndicatorModule> Drop for PluginRunner<M> {
    fn drop(&mut self) {
        self.module.release(self.handle);
    }
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
