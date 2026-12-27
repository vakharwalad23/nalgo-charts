//! Chart patterns over the chart's own bars, found by the detector the alert watcher runs, so a
//! pattern on the chart is the pattern a rule fires on.

use nalgo_charts_detect::{Detector, Event, KindSet, Options, Pattern, Pivot, Scale, Stage};

use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::order::sort_by_key;

/// Patterns kept per scale, newest last; older ones are dropped.
pub const MAX_KEPT: usize = 200;
/// Two patterns of one kind are the same when they share at least this much of their bars.
const SAME_SPAN: f64 = 0.7;

#[derive(Clone, Debug)]
struct ScaleScan {
    scale: Scale,
    detector: Detector,
    found: Vec<Pattern>,
}

impl ScaleScan {
    fn new(scale: Scale, daily: bool) -> Self {
        let options = Options {
            daily,
            ..Options::new(scale)
        };
        Self {
            scale,
            detector: Detector::new(options, KindSet::ALL),
            found: Vec::new(),
        }
    }

    fn put(&mut self, pattern: Pattern) {
        // Newest first: a stage nearly always lands on one of the last patterns found
        match self.found.iter_mut().rev().find(|p| p.id == pattern.id) {
            Some(slot) => *slot = pattern,
            None => self.found.push(pattern),
        }
    }

    fn take(&mut self, bars: &[Bar]) {
        let mut events: Vec<Event> = Vec::new();
        for b in bars {
            self.detector.push(&closed(b), &mut events);
            for e in events.drain(..) {
                self.put(e.pattern);
            }
        }
        for live in self.detector.live().to_vec() {
            self.put(live);
        }
        // A forming pattern the detector let go of for a better one never ended, so it goes too
        let live: Vec<u64> = self.detector.live().iter().map(|p| p.id).collect();
        self.found
            .retain(|p| p.stage != Stage::Forming || live.contains(&p.id));
        let extra = self.found.len().saturating_sub(MAX_KEPT);
        self.found.drain(..extra);
    }
}

fn closed(b: &Bar) -> nalgo_charts_detect::Bar {
    nalgo_charts_detect::Bar {
        time: b.time,
        open: b.open,
        high: b.high,
        low: b.low,
        close: b.close,
        volume: b.volume,
    }
}

/// The patterns of one chart at the scales asked for, kept in step with its closed bars.
#[derive(Clone, Debug)]
pub struct PatternScan {
    scans: Vec<ScaleScan>,
    daily: bool,
    taken: usize,
}

impl PatternScan {
    /// A scan at `scales`; `daily` for bars of a day or longer.
    pub fn new(scales: &[Scale], daily: bool) -> Self {
        Self {
            scans: scales.iter().map(|s| ScaleScan::new(*s, daily)).collect(),
            daily,
            taken: 0,
        }
    }

    /// The scales scanned.
    pub fn scales(&self) -> impl Iterator<Item = Scale> {
        self.scans.iter().map(|s| s.scale)
    }

    /// Closed bars taken; pattern bar indices count from the first of them.
    pub fn taken(&self) -> usize {
        self.taken
    }

    /// Starts over on `bars`, every one closed.
    pub fn run(&mut self, bars: &[Bar]) {
        for scan in &mut self.scans {
            *scan = ScaleScan::new(scan.scale, self.daily);
        }
        self.taken = 0;
        self.sync(bars);
    }

    /// Takes the closed bars after those already taken; true when there were any.
    pub fn sync(&mut self, bars: &[Bar]) -> bool {
        let Some(fresh) = bars.get(self.taken..).filter(|f| !f.is_empty()) else {
            return false;
        };
        for scan in &mut self.scans {
            scan.take(fresh);
        }
        self.taken = bars.len();
        true
    }

    /// The pattern `id` as it stands now.
    pub fn get(&self, id: u64) -> Option<&Pattern> {
        self.scans
            .iter()
            .find_map(|s| s.found.iter().find(|p| p.id == id))
    }

    /// The swing still forming at a scale; it moves until the next one confirms.
    pub fn tentative(&self, scale: Scale) -> Option<Pivot> {
        self.scans
            .iter()
            .find(|s| s.scale == scale)
            .and_then(|s| s.detector.tentative())
    }

    /// The patterns worth showing between two bars, best first: those forming, broken out,
    /// failed or at their target, at `min_quality` or better, one per shape at its largest scale.
    pub fn shown(&self, (from, to): (u64, u64), min_quality: u8, most: usize) -> Vec<&Pattern> {
        let mut out: Vec<&Pattern> = Vec::new();
        // Larger scales first, so the smaller copy of a shape is the one left out
        for scale in Scale::ALL.iter().rev() {
            let Some(scan) = self.scans.iter().find(|s| s.scale == *scale) else {
                continue;
            };
            for p in scan.found.iter().rev() {
                let end = end_index(p, self.taken);
                let wanted = shows(p.stage)
                    && p.quality >= min_quality
                    && p.first_index() <= to
                    && end >= from;
                if wanted && !out.iter().any(|o| same_shape(o, p)) {
                    out.push(p);
                }
            }
        }
        // One number for live first, then newest, then best: no chart has 2^50 bars
        sort_by_key(&mut out, |p| {
            let live = i64::from(is_live(p.stage)) << 60;
            let newest = i64::try_from(p.last_index()).unwrap_or(0) << 8;
            -(live | newest | i64::from(p.quality))
        });
        out.truncate(most);
        out
    }
}

fn is_live(stage: Stage) -> bool {
    matches!(stage, Stage::Forming | Stage::Breakout)
}

fn shows(stage: Stage) -> bool {
    match stage {
        Stage::Forming | Stage::Breakout | Stage::Failed | Stage::Target => true,
        Stage::Invalidated | Stage::Expired => false,
    }
}

/// The bar a pattern's lines run to: its breakout, else where it ended, else the newest of
/// `taken` closed bars.
pub fn end_index(p: &Pattern, taken: usize) -> u64 {
    let newest = u64::try_from(taken).unwrap_or(u64::MAX).saturating_sub(1);
    match p.breakout_index {
        Some(at) => at,
        None if p.stage.is_final() => p.stage_index,
        None => newest.max(p.last_index()),
    }
}

fn same_shape(a: &Pattern, b: &Pattern) -> bool {
    if a.kind != b.kind {
        return false;
    }
    let shared = a
        .last_index()
        .min(b.last_index())
        .saturating_sub(a.first_index().max(b.first_index()));
    let shorter = (a.last_index() - a.first_index())
        .min(b.last_index() - b.first_index())
        .max(1);
    shared as f64 / shorter as f64 >= SAME_SPAN
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
