//! The chart engine behind a C ABI for any host: native libraries on iOS and Android
//! through Dart FFI, and the same exports compiled to WebAssembly for the web. A frame is one
//! buffer of encoded paint calls that the Dart painter replays.

#![allow(unsafe_code)]

mod abi;
mod abi_input;
mod abi_look;
mod abi_motion;
mod abi_scenes;
mod abi_surface;
mod encoder;
mod host;
#[cfg(all(target_arch = "wasm32", feature = "indicators", not(feature = "nsl")))]
mod imports;
mod mesh;
#[cfg(feature = "indicators")]
mod plugin;

pub use encoder::{FrameBuffer, Mark, Op};
pub use host::input::Spot;
pub use host::{ChartHost, Flags, KeyMods, MOVING, WANTS_HISTORY};
pub use mesh::{MESH_STROKE_MAX, RUN_VERTICES};
#[cfg(feature = "indicators")]
pub use plugin::{IndicatorModule, PluginEngine};
