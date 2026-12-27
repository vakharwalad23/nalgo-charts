//! Candle chart engine for trading apps on the web, in Flutter and in native programs.
//!
//! The engine itself is at the top of this crate. Every other part is a Cargo feature: `scene`
//! turns paint calls into triangles and glyphs, `lang` is the indicator language, `indicators`
//! the built-in indicators and `import` the indicator importer. `zones` looks time zones up by name, and `svg` turns a chart into a picture.
//!
//! A chart is built with the plugins it needs, each a feature of its own; `plugins` turns on all of
//! them and `with_plugins` adds every one this build has. `full` turns everything on.

#[cfg(feature = "svg")]
mod svg;

#[cfg(feature = "alerts")]
pub use nalgo_charts_alerts as alerts;
#[cfg(feature = "compare")]
pub use nalgo_charts_compare as compare;
pub use nalgo_charts_core::*;
#[cfg(feature = "drawings")]
pub use nalgo_charts_drawings as drawings;
#[cfg(feature = "import")]
pub use nalgo_charts_import as import;
#[cfg(feature = "indicators")]
pub use nalgo_charts_indicators as indicators;
#[cfg(feature = "lang")]
pub use nalgo_charts_lang as lang;
#[cfg(feature = "patterns")]
pub use nalgo_charts_patterns as patterns;
#[cfg(feature = "renko")]
pub use nalgo_charts_renko as renko;
#[cfg(feature = "replay")]
pub use nalgo_charts_replay as replay;
#[cfg(feature = "scene")]
pub use nalgo_charts_scene as scene;
#[cfg(feature = "sessions")]
pub use nalgo_charts_sessions as sessions;
#[cfg(feature = "shapes")]
pub use nalgo_charts_shapes as shapes;
#[cfg(feature = "trading")]
pub use nalgo_charts_trading as trading;
#[cfg(feature = "volume-profile")]
pub use nalgo_charts_volume_profile as volume_profile;
#[cfg(feature = "svg")]
pub use svg::to_svg;

/// The chart with every plugin this build has.
#[must_use]
pub fn with_plugins(chart: Chart) -> Chart {
    #[cfg(feature = "sessions")]
    let chart = chart.with(sessions::Sessions::default());
    #[cfg(feature = "compare")]
    let chart = chart.with(compare::Compares::default());
    #[cfg(feature = "alerts")]
    let chart = chart.with(alerts::Alerts::default());
    #[cfg(feature = "renko")]
    let chart = chart.with(renko::Renko::default());
    #[cfg(feature = "replay")]
    let chart = chart.with(replay::Replay::default());
    #[cfg(feature = "trading")]
    let chart = chart.with(trading::Trading::default());
    #[cfg(feature = "drawings")]
    let chart = chart.with(drawings::Drawings::default());
    #[cfg(feature = "indicators")]
    let chart = chart.with(indicators::Indicators::default());
    #[cfg(feature = "patterns")]
    let chart = chart.with(patterns::Patterns::default());
    #[cfg(feature = "shapes")]
    let chart = chart.with(shapes::Shapes::default());
    #[cfg(feature = "volume-profile")]
    let chart = chart.with(volume_profile::VolumeProfile::default());
    chart
}

/// The examples of the guides, so they keep compiling.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/plugins.md")]
#[doc = include_str!("../../../docs/rust.md")]
#[doc = include_str!("../../../docs/saved-state.md")]
#[doc = include_str!("../../../docs/theming.md")]
#[cfg_attr(feature = "svg", doc = include_str!("../../../README.md"))]
#[cfg_attr(feature = "import", doc = include_str!("../../../docs/importer.md"))]
pub struct Guides;
