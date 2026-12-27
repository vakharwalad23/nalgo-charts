//! The indicator module as the browser joins it: functions the page's loader supplies, which copy
//! bars and rows between the two modules' memories.
#![allow(unsafe_code)]

use std::sync::Arc;

use nalgo_charts_core::indicators::IndicatorEngine;

use crate::plugin::{IndicatorModule, PluginEngine};

/// The handle that says no indicator module is loaded.
const NOT_LOADED: u32 = u32::MAX;

#[link(wasm_import_module = "nalgo_indicators")]
unsafe extern "C" {
    fn compile(text: *const u8, text_len: usize, options: *const u8, options_len: usize) -> u32;
    fn answer_len() -> usize;
    fn answer(out: *mut u8, len: usize);
    fn sessions(handle: u32, numbers: *const f64, len: usize, count: usize);
    fn run(
        handle: u32,
        bars: *const f64,
        count: usize,
        closed: usize,
        rows: *mut f64,
        len: usize,
    ) -> u32;
    fn push(handle: u32, bar: *const f64, row: *mut f64, len: usize) -> u32;
    fn forming(handle: u32, bar: *const f64, row: *mut f64, len: usize) -> u32;
    fn again(handle: u32) -> u32;
    fn release(handle: u32);
}

/// The indicator module the page has joined to the chart.
#[derive(Clone, Copy, Debug)]
struct PageModule;

/// The engine every chart in the page uses.
pub fn engine() -> Arc<dyn IndicatorEngine> {
    Arc::new(PluginEngine(PageModule))
}

impl IndicatorModule for PageModule {
    fn compile(&self, text: &str, options: &str) -> Option<(u32, String)> {
        // SAFETY: the loader reads exactly the two slices before it returns.
        let handle = unsafe { compile(text.as_ptr(), text.len(), options.as_ptr(), options.len()) };
        if handle == NOT_LOADED {
            return None;
        }
        // SAFETY: a plain call without pointers.
        let mut bytes = vec![0; unsafe { answer_len() }];
        // SAFETY: the loader writes at most `len` bytes into the buffer.
        unsafe { answer(bytes.as_mut_ptr(), bytes.len()) };
        Some((handle, String::from_utf8(bytes).ok()?))
    }

    fn sessions(&self, handle: u32, numbers: &[f64], count: usize) {
        // SAFETY: the loader reads exactly the slice before it returns.
        unsafe { sessions(handle, numbers.as_ptr(), numbers.len(), count) };
    }

    fn run(&self, handle: u32, bars: &[f64], closed: usize, rows: &mut [f64]) -> bool {
        let count = bars.len() / crate::host::BAR_FIELDS;
        // SAFETY: the loader reads `count` bars and writes at most `len` numbers.
        let filled = unsafe {
            run(
                handle,
                bars.as_ptr(),
                count,
                closed,
                rows.as_mut_ptr(),
                rows.len(),
            )
        };
        filled == 1
    }

    fn push(&self, handle: u32, bar: &[f64], row: &mut [f64]) -> bool {
        // SAFETY: the loader reads one bar and writes at most `len` numbers.
        unsafe { push(handle, bar.as_ptr(), row.as_mut_ptr(), row.len()) == 1 }
    }

    fn forming(&self, handle: u32, bar: &[f64], row: &mut [f64]) -> bool {
        // SAFETY: as in `push`.
        unsafe { forming(handle, bar.as_ptr(), row.as_mut_ptr(), row.len()) == 1 }
    }

    fn again(&self, handle: u32) -> Option<u32> {
        // SAFETY: a plain call without pointers.
        Some(unsafe { again(handle) }).filter(|h| *h != 0)
    }

    fn release(&self, handle: u32) {
        // SAFETY: a plain call without pointers.
        unsafe { release(handle) };
    }
}
