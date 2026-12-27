//! Drawings anchored in time and price, stored in the same shape the web charts save, so a
//! drawing made on one client opens on every other.

mod caption;
mod elliott;
mod gann;
mod geometry;
mod handles;
mod saved;
mod shapes;
mod simplify;
mod style;
mod tool;
mod tools;

pub use geometry::{
    FIB_LEVELS, Ink, OWN_LEVEL, Prim, Sketch, distance_to_segment, hit, measure_label, pill_box,
    prims,
};
pub use handles::{Handle, handles};
pub use saved::{
    DrawingPoint, SavedDrawing, drawings_json, note_text, parse_drawing, parse_drawings,
};
pub use simplify::simplify_to;
pub use style::{DrawingStyle, MAX_LINE_WIDTH, level_color};
pub use tool::DrawingTool;
pub use tools::FIB_EXTENSION_LEVELS;

/// Longest text of a note or a label kept.
pub const MAX_NOTE_LENGTH: usize = 120;
/// Longest drawing id kept.
pub const MAX_ID_LENGTH: usize = 64;
/// Most points a stored brush path keeps.
pub const MAX_BRUSH_POINTS: usize = 512;
/// Most points a path takes.
pub const MAX_PATH_POINTS: usize = 64;
