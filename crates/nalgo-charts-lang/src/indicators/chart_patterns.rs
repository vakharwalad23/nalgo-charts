//! `chart_pattern(series, kind, scale, breakout_on, volume, min_quality, id, kinds)`: patterns
//! at one pivot scale, through the shared detector, as a record per bar.

use nalgo_charts_patterns::{
    ATR_BARS, Bar as PatternBar, BreakoutOn, Detector, Event, KindSet, Options, Pattern,
    PatternKind, Scale,
};
use nalgo_charts_time::Date;

use super::{Bar, Indicator, Input, set};
use crate::ir::Value;

/// Bars buffered before the detector starts: three bars in three sessions mean day bars.
const PROBE_BARS: usize = 3;

/// Record fields, in output order.
pub(crate) const FIELDS: &[&str] = &[
    "event",
    "stage",
    "direction",
    "expected",
    "breakout",
    "target",
    "invalidation",
    "quality",
    "id",
    "kind",
];

/// The chart pattern node.
#[derive(Clone, Debug)]
pub(crate) struct ChartPattern {
    kinds: KindSet,
    options: Options,
    min_quality: u8,
    id: Option<u64>,
    early: Vec<(PatternBar, Date)>,
    seen: usize,
    detector: Option<Detector>,
    events: Vec<Event>,
}

impl ChartPattern {
    pub(crate) fn new(choices: &[String], consts: &[f64]) -> Self {
        let pick = |i: usize| choices.get(i).map(String::as_str);
        let mask = consts
            .get(2)
            .copied()
            .filter(|v| *v > 0.0)
            .map(|v| v as u32);
        let kinds = match (mask, pick(0)) {
            (Some(bits), _) => KindSet::from_bits(bits),
            (None, Some("all")) => KindSet::ALL,
            (None, name) => KindSet::one(
                name.and_then(PatternKind::parse)
                    .unwrap_or(PatternKind::DoubleTop),
            ),
        };
        let scale = pick(1).and_then(Scale::parse).unwrap_or(Scale::Medium);
        let options = Options {
            breakout_on: if pick(2) == Some("touch") {
                BreakoutOn::Touch
            } else {
                BreakoutOn::Close
            },
            volume_confirm: pick(3) == Some("confirmed"),
            ..Options::new(scale)
        };
        let id = consts
            .get(1)
            .copied()
            .filter(|v| *v > 0.0)
            .map(|v| v as u64);
        Self {
            kinds,
            options,
            min_quality: consts.first().copied().unwrap_or(1.0).clamp(1.0, 10.0) as u8,
            id,
            early: Vec::new(),
            seen: 0,
            detector: None,
            events: Vec::new(),
        }
    }

    fn admits(&self, p: &Pattern) -> bool {
        self.kinds.has(p.kind)
            && p.quality >= self.min_quality
            && self.id.is_none_or(|id| id == p.id)
    }

    fn feed(&mut self, bar: PatternBar, session: Date) {
        if let Some(d) = &mut self.detector {
            d.push(&bar, &mut self.events);
            return;
        }
        self.early.push((bar, session));
        if self.early.len() < PROBE_BARS {
            return;
        }
        let daily = self.early.windows(2).all(|w| w[0].1 != w[1].1);
        let mut d = Detector::new(
            Options {
                daily,
                ..self.options
            },
            KindSet::ALL,
        );
        for (b, _) in std::mem::take(&mut self.early) {
            d.push(&b, &mut self.events);
        }
        self.detector = Some(d);
    }
}

fn pattern_bar(bar: &Bar) -> PatternBar {
    PatternBar {
        time: bar.start,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
    }
}

impl Indicator for ChartPattern {
    fn update(&mut self, input: &Input<'_>, out: &mut [Value]) {
        (0..FIELDS.len()).for_each(|i| set(out, i, None));
        let Some(bar) = input.bar else { return };
        self.events.clear();
        self.feed(pattern_bar(bar), bar.session);
        self.seen += 1;
        // No pivot confirms before the ATR exists, so the event reads na until then
        if self.seen <= ATR_BARS {
            return;
        }
        // Of the stages reached on this bar the best pattern's is reported, else the best live one
        let event = self
            .events
            .iter()
            .map(|e| &e.pattern)
            .filter(|p| self.admits(p))
            .max_by_key(|p| p.quality);
        let (code, shown) = match event {
            Some(p) => (f64::from(p.stage.code()), Some(p)),
            None => (
                0.0,
                self.detector.as_ref().and_then(|d| {
                    d.live()
                        .iter()
                        .filter(|p| self.admits(p))
                        .max_by_key(|p| p.quality)
                }),
            ),
        };
        set(out, 0, Some(code));
        let Some(p) = shown else { return };
        let direction = p.direction.map_or(p.expected.sign(), |d| d.sign());
        set(out, 1, Some(f64::from(p.stage.code())));
        set(out, 2, Some(direction));
        set(out, 3, Some(p.expected.sign()));
        set(out, 4, p.breakout);
        set(out, 5, p.target);
        set(out, 6, p.invalidation);
        set(out, 7, Some(f64::from(p.quality)));
        set(out, 8, Some(p.id as f64));
        set(out, 9, Some(f64::from(p.kind.code())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(i: i64, close: f64, session: Date) -> Bar {
        Bar {
            open: close,
            high: close + 0.2,
            low: close - 0.2,
            close,
            volume: 0.0,
            oi: None,
            session,
            open_offset: i * 60_000,
            close_offset: i * 60_000 + 60_000,
            start: 1_700_000_000 + i * 60,
        }
    }

    // A double top: up to 110, down to 104, up to 110, then down to 92
    fn close(i: i64) -> f64 {
        let legs = [
            (0, 100.0),
            (20, 110.0),
            (35, 104.0),
            (50, 110.0),
            (80, 92.0),
            (90, 92.0),
        ];
        for w in legs.windows(2) {
            let ((i0, p0), (i1, p1)) = (w[0], w[1]);
            if i < i1 {
                return p0 + (p1 - p0) * (i - i0) as f64 / (i1 - i0) as f64;
            }
        }
        92.0
    }

    fn run(choices: &[&str], consts: &[f64]) -> Vec<(f64, Option<f64>, Option<f64>)> {
        let day = Date::new(2026, 12, 14).unwrap();
        let choices: Vec<String> = choices.iter().map(|c| (*c).to_owned()).collect();
        let mut node = ChartPattern::new(&choices, consts);
        let mut events = Vec::new();
        for i in 0..90 {
            let b = bar(i, close(i), day);
            let mut out = vec![Value::Na; FIELDS.len()];
            node.update(
                &Input {
                    values: &[],
                    bar: Some(&b),
                },
                &mut out,
            );
            if i < 14 {
                assert!(out[0].is_na());
            } else if let Some(code) = out[0].num().filter(|c| *c > 0.0) {
                events.push((code, out[2].num(), out[9].num()));
            }
        }
        events
    }

    #[test]
    fn events_and_levels_follow_the_detector() {
        let events = run(&["double_top", "medium"], &[1.0, 0.0, 0.0]);
        let codes: Vec<f64> = events.iter().map(|e| e.0).collect();
        assert_eq!(codes, [1.0, 2.0, 4.0]);
        assert_eq!(events[1].1, Some(-1.0));
        assert_eq!(events[1].2, Some(f64::from(PatternKind::DoubleTop.code())));
        assert!(
            run(&["double_top", "medium"], &[1.0, 12345.0, 0.0]).is_empty(),
            "another id"
        );
        assert_eq!(run(&["all", "medium"], &[1.0, 0.0, 0.0]), events);
        let both = KindSet::of([PatternKind::DoubleTop, PatternKind::BullFlag]);
        assert_eq!(
            run(&["all", "medium"], &[1.0, 0.0, f64::from(both.bits())]),
            events
        );
        let flag = f64::from(KindSet::one(PatternKind::BullFlag).bits());
        assert!(
            run(&["double_top", "medium"], &[1.0, 0.0, flag]).is_empty(),
            "the mask wins"
        );
    }
}
