//! Scenes of the chart engine: the chart's paint calls become indexed triangles, scissor clips and
//! glyph quads over one coverage atlas, which a host draws as vertices.

pub mod atlas;
mod face;
mod fill;
#[cfg(test)]
mod fill_tests;
mod pictures;
pub mod scene;
mod tess;
#[cfg(test)]
mod tests;

pub use atlas::{ATLAS_SIZE, Atlas, Dirty, FontError, Run, WHITE_TEXEL};
pub use pictures::{Picture, Wanted};
pub use scene::{BATCH_VERTICES, Batch, DeviceClip, Scene, ScenePainter, Vertex};
