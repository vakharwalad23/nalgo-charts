//! Indicators on the chart: what an engine that runs them must offer, their rows over the bars,
//! and the indicator language as the built-in engine.

mod engine;
mod glide;
mod indicator;
#[cfg(feature = "nsl")]
mod nsl;
mod plan;
mod rebuild;

pub use engine::{Compiled, IndicatorEngine, IndicatorError, IndicatorRunner, NoEngine};
pub use indicator::{Indicator, Row};
#[cfg(feature = "nsl")]
pub use nsl::NslEngine;
pub use plan::{
    Background, Fill, Hline, LineStyle, Marker, MarkerAt, MarkerShape, Plan, Plot, PlotStyle,
};

use std::sync::Arc;

/// The engine a chart gets when its host names none: the built-in one, or none without it.
pub fn default_engine() -> Arc<dyn IndicatorEngine> {
    #[cfg(feature = "nsl")]
    return Arc::new(NslEngine);
    #[cfg(not(feature = "nsl"))]
    return Arc::new(NoEngine);
}
