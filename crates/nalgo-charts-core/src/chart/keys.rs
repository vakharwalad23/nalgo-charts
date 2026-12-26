//! Keyboard input: keys move, zoom and reset the view, after the plugins had their say.

use super::Chart;
use super::events::{Gesture, Key, Response};

/// Share of the plot an arrow key pans by.
const KEY_PAN: f64 = 0.1;
/// Factor a zoom key scales the bars by.
const KEY_ZOOM: f64 = 1.25;

impl Chart {
    /// Whether the reader has a tool or something selected, which Escape lets go of first.
    pub fn busy(&self) -> bool {
        self.plugins_busy()
    }

    /// Handles a key press.
    pub fn key(&mut self, key: &Key) -> Response {
        self.touch_view();
        if let Some(taken) = self.key_plugins(key) {
            return taken;
        }
        if let Some(done) = self.history_key(key) {
            return done;
        }
        let m = key.modifiers;
        let plain = !m.alt && !m.ctrl && !m.meta && !m.shift;
        let plot = self.layout().plot;
        let width = plot.width;
        match key.code.as_str() {
            "KeyR" if m.alt && !m.ctrl && !m.meta && !m.shift && !key.repeat => {
                self.reset_view();
                Response::redraw()
            }
            "Escape" => {
                self.plugins_let_go();
                self.gesture = Gesture::Idle;
                Response {
                    redraw: true,
                    ..self.drop_selection()
                }
            }
            "ArrowLeft" if plain => self.ease_pan(width * KEY_PAN),
            "ArrowRight" if plain => self.ease_pan(-width * KEY_PAN),
            "Equal" | "NumpadAdd" if !m.ctrl && !m.meta => {
                self.zoom_by(KEY_ZOOM.ln(), plot.right(), true)
            }
            "Minus" | "NumpadSubtract" if !m.ctrl && !m.meta => {
                self.zoom_by(-KEY_ZOOM.ln(), plot.right(), true)
            }
            _ => Response::default(),
        }
    }
}
