//! The exports the page calls. Texts come in as UTF-8 bytes the page writes into memory
//! it got from `nsl_alloc`; answers wait in two buffers, one of JSON bytes and one of numbers,
//! which the page copies out before the next call.
#![allow(unsafe_code)]

use std::cell::RefCell;

use crate::engine::{BAR_WIDTH, Engine};

/// The version of these exports; a loader refuses a module of another one.
const ABI: u32 = 2;

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::default());
    static TEXT_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ROWS_OUT: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

fn set_text(text: String) -> u32 {
    let len = u32::try_from(text.len()).unwrap_or(0);
    TEXT_OUT.with(|o| *o.borrow_mut() = text.into_bytes());
    len
}

fn set_rows(rows: Option<Vec<f64>>) -> i32 {
    match rows {
        Some(rows) => {
            let len = i32::try_from(rows.len()).unwrap_or(-1);
            ROWS_OUT.with(|o| *o.borrow_mut() = rows);
            len
        }
        None => -1,
    }
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned())
}

// Reads bytes the page wrote at `ptr`; invalid UTF-8 reads as empty
fn text_at(ptr: *const u8, len: usize) -> String {
    if ptr.is_null() || len == 0 {
        return String::new();
    }
    // SAFETY: the page passes a pointer from `nsl_alloc` and at most the length it asked for,
    // and writes nothing while the call runs.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf8_lossy(bytes).into_owned()
}

fn numbers_at(ptr: *const f64, len: usize) -> Vec<f64> {
    if ptr.is_null() || len == 0 || !ptr.is_aligned() {
        return Vec::new();
    }
    // SAFETY: as in `text_at`, for a pointer from `nsl_alloc` holding `len` numbers.
    unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
}

/// Memory for the page to write into, aligned for numbers; freed with `nsl_dealloc`.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_alloc(bytes: usize) -> *mut u8 {
    let words = bytes.div_ceil(8).max(1);
    let boxed: Box<[f64]> = vec![0.0; words].into_boxed_slice();
    Box::into_raw(boxed).cast::<u8>()
}

/// Frees memory from `nsl_alloc` with the same byte count.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_dealloc(ptr: *mut u8, bytes: usize) {
    if ptr.is_null() {
        return;
    }
    let words = bytes.div_ceil(8).max(1);
    // SAFETY: `ptr` and `bytes` are exactly what `nsl_alloc` returned and was given, so this
    // rebuilds the same boxed slice, once.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr.cast::<f64>(), words)) });
}

/// Where the last JSON answer starts.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_text_ptr() -> *const u8 {
    TEXT_OUT.with(|o| o.borrow().as_ptr())
}

/// Length of the last JSON answer.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_text_len() -> u32 {
    TEXT_OUT.with(|o| u32::try_from(o.borrow().len()).unwrap_or(0))
}

/// Where the last rows start.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_rows_ptr() -> *const f64 {
    ROWS_OUT.with(|o| o.borrow().as_ptr())
}

/// The version of the exports.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_abi() -> u32 {
    ABI
}

/// Compiles an indicator for a chart; the handle, 0 when it cannot run. What compiling found
/// waits as JSON in the text buffer either way.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_compile(
    text: *const u8,
    text_len: usize,
    opts: *const u8,
    opts_len: usize,
) -> u32 {
    let text = text_at(text, text_len);
    let options = text_at(opts, opts_len);
    let (handle, checked) = ENGINE.with(|e| e.borrow_mut().compile_json(&text, &options));
    set_text(json(&checked));
    handle
}

/// Sets a runner's sessions from `len` numbers: `count` pairs of open and close milliseconds, then
/// the exchange's time zone as pairs of a moment and an offset in seconds; 1 when taken.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_sessions(handle: u32, numbers: *const f64, len: usize, count: usize) -> u32 {
    let flat = numbers_at(numbers, len);
    u32::from(ENGINE.with(|e| e.borrow_mut().sessions(handle, &flat, count)))
}

/// Runs over `count` bars, the first `closed` closed; the number of row values, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_run(handle: u32, bars: *const f64, count: usize, closed: usize) -> i32 {
    let flat = numbers_at(bars, count.saturating_mul(BAR_WIDTH));
    set_rows(ENGINE.with(|e| e.borrow_mut().run(handle, &flat, closed)))
}

/// Closes one bar; the number of row values, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_push(handle: u32, bar: *const f64) -> i32 {
    let flat = numbers_at(bar, BAR_WIDTH);
    set_rows(ENGINE.with(|e| e.borrow_mut().push(handle, &flat)))
}

/// Evaluates a forming bar; the number of row values, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_forming(handle: u32, bar: *const f64) -> i32 {
    let flat = numbers_at(bar, BAR_WIDTH);
    set_rows(ENGINE.with(|e| e.borrow_mut().forming(handle, &flat)))
}

/// Makes a second runner like the first that has taken no bar; its handle, 0 for an unknown one.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_again(handle: u32) -> u32 {
    ENGINE.with(|e| e.borrow_mut().again(handle))
}

/// Drops a runner.
#[unsafe(no_mangle)]
pub extern "C" fn nsl_drop(handle: u32) {
    ENGINE.with(|e| e.borrow_mut().drop_runner(handle));
}
