//! The chart pattern overlay through the host: which patterns show, and the one selected.

use nalgo_charts::chart::PatternPick;
use nalgo_charts::json::Json;
use nalgo_charts::patterns::{Direction, Expected, Scale};
use rust_decimal::Decimal;

use super::ChartHost;
use super::events::PATTERN_SELECTED;

/// The fields of a pattern event: a pattern's id and state, or a null id when none is selected.
pub(super) fn pattern_fields(pick: Option<&PatternPick>) -> Json {
    let Some(p) = pick else {
        return Json::object([("id", Json::Null)]);
    };
    let level = |v: Option<Decimal>| Json::from(v.map(|v| v.to_string()));
    let direction = p.direction.map(|d| match d {
        Direction::Up => "up",
        Direction::Down => "down",
    });
    let expected = match p.expected {
        Expected::Up => "up",
        Expected::Down => "down",
        Expected::Either => "either",
    };
    Json::object([
        // Ids are 52 bits, so a float holds each exactly
        ("id", Json::Number(p.id as f64)),
        ("kind", p.kind.into()),
        ("label", p.label.as_str().into()),
        ("scale", p.scale.name().into()),
        ("stage", p.stage.name().into()),
        ("expected", expected.into()),
        ("direction", direction.into()),
        ("quality", Json::Number(f64::from(p.quality))),
        ("breakout", level(p.breakout)),
        ("target", level(p.target)),
        ("invalidation", level(p.invalidation)),
    ])
}

impl ChartHost {
    /// Shows the chart patterns of the scales whose bits are set (1 small, 2 medium, 4 large)
    /// with at least `min_quality`; no bit hides them.
    pub fn set_patterns(&mut self, scales: u32, min_quality: u32) {
        let scales: Vec<Scale> = Scale::ALL
            .into_iter()
            .enumerate()
            .filter(|(i, _)| scales & (1 << i) != 0)
            .map(|(_, s)| s)
            .collect();
        self.chart
            .set_patterns(&scales, u8::try_from(min_quality).unwrap_or(u8::MAX));
    }

    /// Selects a pattern by id and brings it on screen, queueing its event; false when it is
    /// not on the loaded bars.
    pub fn focus_pattern(&mut self, id: f64) -> bool {
        // Ids are 52 bits, so an f64 holds each exactly
        if !(0.0..9_007_199_254_740_992.0).contains(&id) || id.fract() != 0.0 {
            return false;
        }
        let found = self.chart.focus_pattern(id as u64);
        if found {
            let fields = pattern_fields(self.chart.selected_pattern().as_ref());
            self.queue(PATTERN_SELECTED, &fields);
        }
        found
    }

    /// Lets go of the selected pattern; false when none was.
    pub fn clear_pattern(&mut self) -> bool {
        self.chart.clear_pattern()
    }

    /// Adds the selected pattern's lines as drawings; true when the drawings changed.
    #[cfg(feature = "drawings")]
    pub fn copy_pattern(&mut self) -> bool {
        use nalgo_charts::drawings::DrawingsChart;

        let lines = self.chart.pattern_lines();
        self.chart.add_lines(&lines)
    }

    /// Queues the selected pattern when a closed bar moved it; true when it did.
    pub(super) fn queue_pattern_change(&mut self) -> bool {
        let Some(change) = self.chart.take_pattern_change() else {
            return false;
        };
        self.queue(PATTERN_SELECTED, &pattern_fields(change.as_ref()));
        true
    }
}

#[cfg(test)]
#[path = "host_patterns_tests.rs"]
mod tests;
