//! What a reader changed on a chart as one document, to save and put back: pane heights and what
//! each plugin saves, by plugin id.

use super::Chart;
use crate::json::Json;

/// The version of the document `Chart::save_state` writes.
const VERSION: f64 = 1.0;

impl Chart {
    /// What the reader changed, as `{"version": 1, "panes": {id: share}, "plugins": {id: state}}`.
    /// The host keeps what is its own: bars, the theme, the settings with the chart type, compared
    /// symbols, orders and shapes; a replay is not in it either. The saved state of a plugin this
    /// chart does not have is written out again as it came.
    pub fn save_state(&self) -> Json {
        let shares = self.pane_shares.iter();
        let panes = shares.map(|(id, share)| (id.to_owned(), Json::Number(*share)));
        let mut plugins = self.plugins_state();
        plugins.extend(self.stray.iter().cloned());
        Json::object([
            ("version", Json::Number(VERSION)),
            ("panes", Json::Object(panes.collect())),
            ("plugins", Json::Object(plugins)),
        ])
    }

    /// Puts back what `save_state` wrote, over the bars on the chart now. Plugins the document does
    /// not name stay as they are, and a part that does not read is left out without the rest.
    /// False, with nothing changed, when it is no such document.
    pub fn restore_state(&mut self, state: &Json) -> bool {
        if state.get("version").and_then(Json::number).is_none() {
            return false;
        }
        self.touch();
        if let Some(Json::Object(panes)) = state.get("panes") {
            self.pane_shares.retain(|_| false);
            for (id, share) in panes {
                self.set_pane_share(id, share.number());
            }
        }
        self.stray.clear();
        if let Some(Json::Object(plugins)) = state.get("plugins") {
            for (id, state) in plugins {
                if !self.restore_plugin(id, state) {
                    self.stray.push((id.clone(), state.clone()));
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
