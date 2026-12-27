//! Chart pattern detection on closed bars, shared by the chart, the strategy language and the
//! alert watcher so what a user sees is what fires.

mod bars;
mod detector;
mod kind;
mod line;
mod pattern;
mod pivots;
mod quality;
mod rules;
mod settings;

pub use bars::Bar;
pub use detector::{Detector, Event};
pub use kind::{Direction, Expected, Family, KindSet, PatternKind, Stage};
pub use line::Line;
pub use pattern::Pattern;
pub use pivots::Pivot;
pub use settings::*;

/// Runs a detector over `bars` from the start and returns every stage reached, in bar order.
pub fn scan(options: Options, kinds: KindSet, bars: &[Bar]) -> (Detector, Vec<Event>) {
    let mut detector = Detector::new(options, kinds);
    let mut events = Vec::new();
    for bar in bars {
        detector.push(bar, &mut events);
    }
    (detector, events)
}
