//! Keyboard input: keys move, zoom, reset, undo and delete.

use super::Chart;
use super::events::{Gesture, Key, Response};

/// Share of the plot an arrow key pans by.
const KEY_PAN: f64 = 0.1;
/// Factor a zoom key scales the bars by.
const KEY_ZOOM: f64 = 1.25;

impl Chart {
    /// Handles a key press.
    pub fn key(&mut self, key: &Key) -> Response {
        self.touch_view();
        let m = key.modifiers;
        let plain = !m.alt && !m.ctrl && !m.meta && !m.shift;
        let plot = self.layout().plot;
        let width = plot.width;
        match key.code.as_str() {
            "KeyR" if m.alt && !m.ctrl && !m.meta && !m.shift && !key.repeat => {
                self.reset_view();
                Response::redraw()
            }
            "KeyA" if m.alt && !m.ctrl && !m.meta && !m.shift && !key.repeat => {
                self.request_alert().unwrap_or_default()
            }
            "ArrowRight" if self.replay.is_some() && m.shift && !m.alt && !m.ctrl && !m.meta => {
                self.replay_step();
                Response::redraw()
            }
            "ArrowLeft" if self.replay.is_some() && m.shift && !m.alt && !m.ctrl && !m.meta => {
                self.replay_back();
                Response::redraw()
            }
            "KeyZ" if (m.ctrl || m.meta) && !m.alt && !m.shift => {
                let undone = self.undo();
                self.history_response(undone)
            }
            "KeyZ" | "KeyY" if (m.ctrl || m.meta) && !m.alt && (m.shift || key.code == "KeyY") => {
                let redone = self.redo();
                self.history_response(redone)
            }
            "KeyC" if (m.ctrl || m.meta) && !m.alt && !m.shift => {
                self.copy_drawing();
                Response::default()
            }
            "KeyV" if (m.ctrl || m.meta) && !m.alt && !m.shift => {
                let pasted = self.paste_drawing();
                self.history_response(pasted)
            }
            "Enter" | "NumpadEnter" if plain && self.placing_path() => self.finish_path(),
            "Backspace" if plain && self.placing_path() => {
                self.unplace();
                Response::redraw()
            }
            "Escape" if self.replay_pick => {
                self.replay_pick = false;
                Response::redraw()
            }
            "Escape"
                if self.tool.is_none()
                    && self.selected.is_none()
                    && self.selected_pattern().is_none()
                    && self.replay.is_some() =>
            {
                self.stop_replay();
                Response::redraw()
            }
            "Escape" => {
                self.tool = None;
                self.draft = None;
                self.lines.cancel();
                self.gesture = Gesture::Idle;
                Response {
                    redraw: true,
                    ..self.drop_selection()
                }
            }
            "Delete" | "Backspace" if plain => {
                let deleted = self
                    .selected
                    .clone()
                    .is_some_and(|id| self.delete_drawings(Some(&id)));
                self.history_response(deleted)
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
