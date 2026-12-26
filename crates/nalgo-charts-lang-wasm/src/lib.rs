//! The indicator language in the browser: runs indicators over a chart's bars, behind a small C ABI
//! that the page calls with bytes and numbers.

mod abi;
mod engine;

pub use engine::{BAR_WIDTH, Checked, Engine, Options, Refused};
