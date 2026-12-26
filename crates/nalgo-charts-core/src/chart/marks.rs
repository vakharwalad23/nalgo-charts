//! What sits on the bars: the instrument's terms, drawings and the tool in use.

use super::{Chart, ChartType};
use crate::drawings::{DrawingTool, SavedDrawing};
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

    /// Replaces the drawings, as loaded from the saved drawings.
    pub fn set_drawings(&mut self, drawings: Vec<SavedDrawing>) {
        self.touch();
        self.history.clear();
        self.drawings = drawings;
        if let Some(id) = &self.selected
            && !self.drawings.iter().any(|d| &d.id == id)
        {
            self.selected = None;
        }
    }

    /// The drawings, in the stored shape.
    pub fn drawings(&self) -> &[SavedDrawing] {
        &self.drawings
    }

    /// The selected drawing.
    pub fn selected_drawing(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Picks the drawing tool the next presses place, or none to stop drawing.
    pub fn set_tool(&mut self, tool: Option<DrawingTool>) {
        self.touch();
        self.tool = tool;
        self.draft = None;
    }

    /// The drawing tool in use.
    pub fn tool(&self) -> Option<DrawingTool> {
        self.tool
    }
}
