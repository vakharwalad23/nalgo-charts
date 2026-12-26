//! Vertical scale of a pane: fitted to what is on screen, or stretched by hand on the axis.

/// Share of the pane left empty above the highest and below the lowest value.
pub const FIT_MARGIN: f64 = 0.1;
/// Share of the closed range a live value past it extends the fit by, in whole steps, so a
/// forming bar moves the scale only when it crosses a step instead of on every new extreme.
pub const LIVE_STEP: f64 = 0.1;
/// Least gap between two axis labels, in pixels.
pub const LABEL_GAP_PX: f64 = 36.0;

/// How the price axis maps and labels prices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScaleMode {
    /// Equal price steps are equal distances.
    #[default]
    Linear,
    /// Equal ratios are equal distances, for long histories; falls back to linear on a range
    /// that reaches zero or below.
    Log,
    /// Linear, labelled as the change from the first visible close.
    Percent,
    /// Linear, labelled with the first visible close as 100.
    Indexed,
}

impl ScaleMode {
    /// Whether labels count from the first visible close.
    pub const fn is_rebased(self) -> bool {
        matches!(self, Self::Percent | Self::Indexed)
    }
}

/// What the numbers of a scale's labels are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reading {
    /// Prices as quoted.
    #[default]
    Plain,
    /// Signed percent.
    Percent,
    /// An index.
    Index,
    /// The host's unit, which the chart writes.
    Unit,
}

/// How labels read prices: `k * price + c`, so round labels fall on round numbers in every unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reads {
    /// What the numbers are.
    pub kind: Reading,
    /// Label units per price.
    pub k: f64,
    /// Label at price zero.
    pub c: f64,
}

impl Default for Reads {
    fn default() -> Self {
        Self {
            kind: Reading::Plain,
            k: 1.0,
            c: 0.0,
        }
    }
}

impl Reads {
    /// How a mode's labels read prices when the first visible close is `base`.
    pub fn of_mode(mode: ScaleMode, base: f64) -> Self {
        match mode {
            ScaleMode::Percent => Self::rebased(Reading::Percent, base, 0.0),
            ScaleMode::Indexed => Self::rebased(Reading::Index, base, 100.0),
            ScaleMode::Linear | ScaleMode::Log => Self::default(),
        }
    }

    // The first visible close reads as `at` and every price by its change over the
    // size of it, so a rise reads as one from a price below zero too
    fn rebased(kind: Reading, base: f64, at: f64) -> Self {
        if base != 0.0 && base.is_finite() {
            Self {
                kind,
                k: 100.0 / base.abs(),
                c: at - 100.0 * base.signum(),
            }
        } else {
            Self::default()
        }
    }

    /// The label number of a price.
    pub fn of(&self, price: f64) -> f64 {
        self.k * price + self.c
    }

    /// The price of a label number.
    pub fn price(&self, label: f64) -> f64 {
        (label - self.c) / self.k
    }
}

/// Maps values to pixels within a pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// Value at the top edge, in scale units (the natural log of the price on a log scale).
    pub top: f64,
    /// Value at the bottom edge, in scale units.
    pub bottom: f64,
    /// Pixel row of the top edge.
    pub y: f64,
    /// Pane height in pixels.
    pub height: f64,
    /// Mapping and labels.
    pub mode: ScaleMode,
    /// The first visible close a rebased scale counts from; 0 when there is none.
    pub base: f64,
    /// How labels read prices.
    pub reads: Reads,
    /// Higher values at the bottom.
    pub inverted: bool,
}

impl Scale {
    /// A scale fitted to `lo..=hi` with a margin, over a pane at `y` of `height` pixels. A flat
    /// range widens around its value so a single price still sits mid pane.
    pub fn fit(lo: f64, hi: f64, y: f64, height: f64) -> Self {
        let (lo, hi) = if lo.is_finite() && hi.is_finite() && hi >= lo {
            (lo, hi)
        } else {
            (0.0, 1.0)
        };
        let span = if hi - lo > f64::EPSILON * hi.abs().max(1.0) {
            hi - lo
        } else {
            (hi.abs() * 0.01).max(1.0)
        };
        let mid = (hi + lo) / 2.0;
        let half = span / 2.0 / (1.0 - 2.0 * FIT_MARGIN);
        Self {
            top: mid + half,
            bottom: mid - half,
            y,
            height: height.max(1.0),
            mode: ScaleMode::Linear,
            base: 0.0,
            reads: Reads::default(),
            inverted: false,
        }
    }

    /// `fit_live` in a mode: a log scale fits the logs of the ranges, and falls back to linear
    /// when a range reaches zero or below; `base` is the price a rebased scale counts from.
    pub fn fit_live_in(
        mode: ScaleMode,
        base: f64,
        closed: Option<(f64, f64)>,
        live: Option<(f64, f64)>,
        y: f64,
        height: f64,
    ) -> Self {
        let positive = |r: Option<(f64, f64)>| r.is_none_or(|(lo, _)| lo > 0.0);
        let mode = match mode {
            ScaleMode::Log if !(positive(closed) && positive(live)) => ScaleMode::Linear,
            m => m,
        };
        let units = |r: Option<(f64, f64)>| match mode {
            ScaleMode::Log => r.map(|(lo, hi)| (lo.ln(), hi.ln())),
            ScaleMode::Linear | ScaleMode::Percent | ScaleMode::Indexed => r,
        };
        Self {
            mode,
            base,
            reads: Reads::of_mode(mode, base),
            ..Self::fit_live(units(closed), units(live), y, height)
        }
    }

    fn unit(&self, value: f64) -> f64 {
        match self.mode {
            ScaleMode::Log => value.max(f64::MIN_POSITIVE).ln(),
            ScaleMode::Linear | ScaleMode::Percent | ScaleMode::Indexed => value,
        }
    }

    fn price(&self, unit: f64) -> f64 {
        match self.mode {
            ScaleMode::Log => unit.exp(),
            ScaleMode::Linear | ScaleMode::Percent | ScaleMode::Indexed => unit,
        }
    }

    /// The price at the top edge.
    pub fn top_price(&self) -> f64 {
        self.price(self.top)
    }

    /// The price at the bottom edge.
    pub fn bottom_price(&self) -> f64 {
        self.price(self.bottom)
    }

    /// A scale fitted to the closed bars' range, which the forming bar's range moves only when it
    /// leaves the fitted pane, and then in whole steps of `LIVE_STEP` of the closed range. Ticks
    /// inside the pane keep the scale, so a host can keep the drawn closed bars.
    pub fn fit_live(
        closed: Option<(f64, f64)>,
        live: Option<(f64, f64)>,
        y: f64,
        height: f64,
    ) -> Self {
        let (c, l) = match (closed, live) {
            (None, None) => return Self::fit(0.0, 1.0, y, height),
            (Some((lo, hi)), None) | (None, Some((lo, hi))) => {
                return Self::fit(lo, hi, y, height);
            }
            (Some(c), Some(l)) => (c, l),
        };
        let fitted = Self::fit(c.0, c.1, y, height);
        if l.0 >= fitted.bottom && l.1 <= fitted.top {
            return fitted;
        }
        let step = (c.1 - c.0).max(c.1.abs() * 0.001).max(f64::MIN_POSITIVE) * LIVE_STEP;
        let hi = step_past(c.1, l.1, step);
        let lo = -step_past(-c.0, -l.0, step);
        Self::fit(lo, hi, y, height)
    }

    /// Pixel row of a value.
    pub fn y_of(&self, value: f64) -> f64 {
        let down = (self.top - self.unit(value)) / (self.top - self.bottom);
        self.y + self.flipped(down) * self.height
    }

    /// Value at a pixel row.
    pub fn value_at(&self, y: f64) -> f64 {
        let down = self.flipped((y - self.y) / self.height);
        self.price(self.top - down * (self.top - self.bottom))
    }

    fn flipped(&self, down: f64) -> f64 {
        if self.inverted { 1.0 - down } else { down }
    }

    /// The same mapping stretched about its middle; `factor` above 1 shows a wider range.
    pub fn stretched(&self, factor: f64) -> Self {
        let factor = if factor.is_finite() && factor > 0.0 {
            factor.clamp(0.05, 20.0)
        } else {
            1.0
        };
        let mid = (self.top + self.bottom) / 2.0;
        let half = (self.top - self.bottom) / 2.0 * factor;
        Self {
            top: mid + half,
            bottom: mid - half,
            ..*self
        }
    }

    /// The same mapping moved by a drag of `dy` pixels, so values follow the pointer.
    pub fn shifted(&self, dy: f64) -> Self {
        let dy = if self.inverted { -dy } else { dy };
        let by = dy / self.height * (self.top - self.bottom);
        Self {
            top: self.top + by,
            bottom: self.bottom + by,
            ..*self
        }
    }

    /// The same mapping moved by less than a device pixel so that a price keeps its place within
    /// one while the scale is dragged; `pixel` is device pixels per logical pixel.
    pub fn snapped(&self, pixel: f64) -> Self {
        let range = self.top - self.bottom;
        let per_unit = self.height * pixel / range;
        if !per_unit.is_finite() || per_unit == 0.0 {
            return *self;
        }
        let top = (self.top * per_unit).round() / per_unit;
        Self {
            top,
            bottom: top - range,
            ..*self
        }
    }

    /// Round values for axis labels from the bottom to the top, at least `LABEL_GAP_PX` apart,
    /// and the decimals their labels need: price decimals, or percent decimals on a percent
    /// scale.
    pub fn ticks(&self) -> (Vec<f64>, u32) {
        let reads = self.reads;
        let (lo, hi) = (reads.of(self.bottom_price()), reads.of(self.top_price()));
        let (labels, decimals) = linear_ticks(lo, hi, self.height);
        let candidates = labels.into_iter().map(|v| reads.price(v));
        match self.mode {
            ScaleMode::Linear | ScaleMode::Percent | ScaleMode::Indexed => {
                (candidates.collect(), decimals)
            }
            ScaleMode::Log => {
                let mut ticks: Vec<f64> = Vec::new();
                // Ratios crowd at the top of a log scale, so labels closer than the gap are dropped
                for v in candidates {
                    if ticks
                        .last()
                        .is_none_or(|last| (self.y_of(*last) - self.y_of(v)).abs() >= LABEL_GAP_PX)
                    {
                        ticks.push(v);
                    }
                }
                (ticks, decimals)
            }
        }
    }

    /// The axis text for a value, `decimals` places of what `reads` makes of it; a unit's number
    /// is left bare for the chart to write around.
    pub fn label(&self, value: f64, decimals: usize, out: &mut String) {
        let v = self.reads.of(value);
        if self.reads.kind != Reading::Percent {
            crate::number::push_price(out, v, decimals);
            return;
        }
        let v = if v.abs() < 0.5 * 10f64.powi(-i32::try_from(decimals).unwrap_or(9)) {
            0.0
        } else {
            v
        };
        if v > 0.0 {
            out.push('+');
        }
        crate::number::push_price(out, v, decimals);
        out.push('%');
    }
}

fn linear_ticks(bottom: f64, top: f64, height: f64) -> (Vec<f64>, u32) {
    let range = top - bottom;
    let wanted = (height / LABEL_GAP_PX).floor().max(1.0);
    let step = nice_step(range / wanted);
    if step.is_nan() || step <= 0.0 || !step.is_finite() {
        return (Vec::new(), 0);
    }
    let mut ticks = Vec::new();
    let mut v = (bottom / step).ceil() * step;
    while v <= top && ticks.len() < 64 {
        ticks.push(v);
        v += step;
    }
    (ticks, decimals_of(step))
}

/// The smallest step of 1, 2 or 5 times a power of ten at least `raw`.
pub fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 0.0;
    }
    let power = 10f64.powi(raw.log10().floor() as i32);
    let unit = raw / power;
    let nice = if unit <= 1.0 {
        1.0
    } else if unit <= 2.0 {
        2.0
    } else if unit <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * power
}

/// Decimals a label needs to show a step exactly, up to 8.
pub fn decimals_of(step: f64) -> u32 {
    (0..8)
        .find(|d| {
            let scaled = step * 10f64.powi(*d);
            (scaled - scaled.round()).abs() < 1e-6
        })
        .map_or(8, |d| u32::try_from(d).unwrap_or(8))
}

/// `edge`, or past it by `step` times the smallest power of two that holds `value` when `value`
/// lies beyond it. The levels double, so a value that keeps growing moves the result a number of
/// times that grows with the log of its overshoot, not with the overshoot itself.
pub fn step_past(edge: f64, value: f64, step: f64) -> f64 {
    if value.is_nan() || value <= edge || !step.is_finite() || step <= 0.0 {
        return edge;
    }
    let mut level = step;
    // At most 1100 doublings reach any finite f64 from the smallest positive step
    for _ in 0..1100 {
        if edge + level >= value {
            return edge + level;
        }
        level *= 2.0;
    }
    value
}

#[cfg(test)]
#[path = "scale_tests.rs"]
mod tests;
