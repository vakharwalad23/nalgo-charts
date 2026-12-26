//! Candle chart engine for any app. It holds the bars, the view, the
//! price scale, session bands, indicators, trade lines and drawings, takes pointer and key input
//! as plain values and draws through a `Painter`, so any surface can host it.

pub mod bands;
pub mod bars;
mod by_id;
mod calendar;
pub mod chart;
pub mod drawings;
pub mod heikin_ashi;
pub mod indicators;
pub mod json;
pub mod locale;
pub mod number;
pub mod order;
pub mod paint;
pub mod patterns;
pub mod scale;
mod step;
pub mod theme;
pub mod trading;
pub mod units;
pub mod view;
pub mod volume_profile;

pub use chart::Chart;
pub use nalgo_charts_time as time;
