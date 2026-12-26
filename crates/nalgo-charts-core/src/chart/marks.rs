//! The charted instrument's terms.

use super::{Chart, ChartType};
use crate::price::InstrumentTerms;

impl Chart {
    /// Sets the charted instrument's tick and price limits.
    pub fn set_terms(&mut self, terms: InstrumentTerms) {
        self.touch();
        let retick = terms.tick_size != self.terms.tick_size;
        self.terms = terms;
        // Bricks stand on whole ticks
        let bricks = self.settings.chart_type == ChartType::Renko;
        if retick && bricks && self.holder().is_some_and(|(_, covered)| !covered) {
            self.settle_again(None);
        }
    }

    /// The charted instrument's terms.
    pub fn terms(&self) -> &InstrumentTerms {
        &self.terms
    }
}
