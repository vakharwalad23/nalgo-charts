//! Times the engine on made-up bars and trades, and counts what it allocates: a trade, a crosshair
//! move, a pan, a frame, the triangles of a frame, loading and indicators. `cargo run --release -p
//! nalgo-charts-ffi --example frame_bench`, with `-- --json` for a program to read and `-- 2000` for
//! that many bars alone.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use nalgo_charts::Chart;
use nalgo_charts::bars::Bar;
use nalgo_charts::chart::{Pointer, PointerKind, PointerType};
use nalgo_charts::indicators::IndicatorsChart;
use nalgo_charts::paint::Point;
use nalgo_charts_ffi::{ChartHost, Spot};

const MIN: i64 = 60_000;
const OPEN: i64 = 1_792_122_300_000;
const RIBBON: &str = include_str!("../../nalgo-charts-indicators/indicators/ema-ribbon.nsl");
const RSI: &str = include_str!("../../nalgo-charts-indicators/indicators/rsi-levels.nsl");
const WIDTH: f64 = 1_600.0;
const HEIGHT: f64 = 900.0;
const WARM: usize = 300;
const RUNS: usize = 3_000;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

struct Counting;

// SAFETY: every call goes to the system's allocator as it came
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller keeps the contract of `alloc`
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: `at` came from `alloc` above with this layout
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: `at` came from `alloc` above with this layout
        unsafe { System.realloc(at, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn bars(n: usize, rng: &mut Rng) -> Vec<Bar> {
    let mut close = 24_500.0;
    (0..n)
        .map(|i| {
            let open = close;
            close = open + (rng.next() - 0.5) * 20.0;
            Bar {
                time: OPEN + i as i64 * MIN,
                open,
                high: open.max(close) + rng.next() * 6.0,
                low: open.min(close) - rng.next() * 6.0,
                close,
                volume: 1_000.0 + rng.next() * 5_000.0,
            }
        })
        .collect()
}

fn chart(n: usize, indicators: bool) -> (Chart, i64) {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut c = nalgo_charts::with_plugins(Chart::new("1m", MIN));
    c.resize(WIDTH, HEIGHT);
    c.load(bars(n, &mut rng), true);
    if indicators {
        c.set_indicator("ribbon", RIBBON, "").unwrap();
        c.set_indicator("rsi", RSI, "").unwrap();
    }
    (c, OPEN + (n as i64 - 1) * MIN)
}

fn host(n: usize, indicators: bool) -> (ChartHost, f64) {
    let (c, last) = chart(n, indicators);
    let mut host = ChartHost::with_chart(c);
    host.render();
    (host, last as f64)
}

/// Prints one line of figures, in microseconds and allocations for each run.
struct Report {
    json: bool,
    bars: usize,
    set: &'static str,
}

impl Report {
    fn time(&self, name: &str, warm: usize, runs: usize, mut f: impl FnMut(usize)) {
        for i in 0..warm {
            f(i);
        }
        let mut took = Vec::with_capacity(runs);
        let before = ALLOCATIONS.load(Ordering::Relaxed);
        for i in warm..warm + runs {
            let t = Instant::now();
            f(i);
            took.push(t.elapsed().as_secs_f64() * 1e6);
        }
        let allocations = (ALLOCATIONS.load(Ordering::Relaxed) - before) as f64 / runs as f64;
        took.sort_by(f64::total_cmp);
        let at = |q: f64| took[((runs - 1) as f64 * q) as usize];
        let (p50, p95, p99) = (at(0.5), at(0.95), at(0.99));
        let Self { bars, set, .. } = self;
        if self.json {
            println!(
                r#"{{"name":"{name}","bars":{bars},"set":"{set}","p50":{p50:.3},"p95":{p95:.3},"p99":{p99:.3},"allocations":{allocations:.3}}}"#
            );
        } else {
            println!(
                "{bars:>7} {set:<8} {name:<11} p50 {p50:>9.2}  p95 {p95:>9.2}  p99 {p99:>9.2} us  {allocations:>8.2} allocations"
            );
        }
    }

    fn frames(&self, name: &str, f: impl FnMut(usize)) {
        self.time(name, WARM, RUNS, f);
    }
}

fn hover(host: &mut ChartHost, i: usize) {
    host.pointer(1, 1, 0, Spot::untimed((i % 700) as f64 + 20.0, 200.0));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let only: Option<usize> = args.iter().find_map(|a| a.parse().ok());
    for bars_count in [2_000, 50_000, 500_000] {
        if only.is_some_and(|n| n != bars_count) {
            continue;
        }
        for indicators in [false, true] {
            let report = Report {
                json,
                bars: bars_count,
                set: if indicators { "studies" } else { "plain" },
            };
            measure(&report, bars_count, indicators);
        }
    }
}

fn measure(report: &Report, n: usize, indicators: bool) {
    let mut rng = Rng(7);
    let mut price = move || 24_500.0 + rng.next() * 10.0;

    let (mut c, mut t) = chart(n, indicators);
    report.frames("tick", |_| {
        t += 10;
        c.tick(t, price(), 1.0);
    });

    let (mut c, _) = chart(n, indicators);
    report.frames("crosshair", |i| {
        c.pointer(Pointer {
            kind: PointerKind::Move,
            id: 1,
            device: PointerType::Mouse,
            at: Point::new((i % 700) as f64 + 20.0, 200.0),
        });
    });

    let (mut h, _) = host(n, indicators);
    report.frames("hover_frame", |i| {
        hover(&mut h, i);
        h.render_layers();
    });

    let (mut h, mut t) = host(n, indicators);
    report.frames("tick_frame", |i| {
        t += 250.0;
        h.tick(t, price(), 1.0);
        hover(&mut h, i);
        h.render_layers();
    });

    let (mut h, _) = host(n, indicators);
    h.pointer(0, 1, 0, Spot::untimed(200.0, 200.0));
    report.frames("pan_frame", |i| {
        let at = (i * 9) % 1_400;
        let x = if at < 700 { at } else { 1_400 - at };
        h.pointer(1, 1, 0, Spot::untimed(200.0 + x as f64, 200.0));
        h.render_layers();
    });

    let (mut h, mut t) = host(n, indicators);
    report.frames("full_frame", |i| {
        t += 250.0;
        h.tick(t, price(), 1.0);
        hover(&mut h, i);
        h.render();
    });

    let (mut h, mut t) = host(n, indicators);
    report.frames("scene_frame", |i| {
        t += 250.0;
        h.tick(t, price(), 1.0);
        hover(&mut h, i);
        h.render_scenes(2.0);
    });

    let (mut h, _) = host(n, indicators);
    report.frames("full_scene", |_| {
        h.reset_view();
        h.render_scenes(2.0);
    });

    // Fewer runs for what takes milliseconds, each on a copy that is made outside of the clock
    let (warm, runs) = if n > 100_000 { (2, 20) } else { (20, 200) };
    let fresh = bars(n, &mut Rng(3));
    let (mut c, _) = chart(n, indicators);
    let mut copies: Vec<_> = (0..warm + runs).map(|_| fresh.clone()).collect();
    report.time("load", warm, runs, |_| {
        c.load(copies.pop().unwrap_or_default(), true);
    });

    if indicators {
        let (mut c, _) = chart(n, false);
        report.time("indicators", warm, runs, |_| {
            c.set_indicator("ribbon", RIBBON, "").unwrap();
            c.set_indicator("rsi", RSI, "").unwrap();
        });
    }
}
