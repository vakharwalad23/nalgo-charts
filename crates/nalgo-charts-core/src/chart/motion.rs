//! Smooth live motion: between frames the forming bar, the fitted price scale and the slide
//! after a bar opens glide toward their real values instead of jumping on each tick. A glide is
//! two first-order stages in a row, so it starts with zero speed, never overshoots, and every
//! value it shows is a weighted mean of real values with positive weights: a drawn price always
//! lies between real prices of the bar, never outside them.

use super::Chart;
use crate::bars::Bar;
use crate::by_id::ById;
use crate::scale::{Scale, ScaleMode};

/// Time constant of each glide stage a host turns smoothing on with, in milliseconds; a step
/// covers 90 percent of its way in about four of these.
pub const SMOOTH_MS: f64 = 40.0;
/// Longest time constant a host may set, in milliseconds.
pub const MAX_SMOOTH_MS: f64 = 500.0;
/// Time the first frame after a still spell steps by: one 60 Hz frame.
const FIRST_STEP_MS: f64 = 1000.0 / 60.0;
/// Longest time one frame steps by, so a stalled host lands in a few frames, not one jump.
const MAX_STEP_MS: f64 = 100.0;
/// Distance in pixels under which a glide lands on its target and stops asking for frames.
pub const SETTLE_PX: f64 = 0.05;
/// How much slower the price scale glides when a pan or a zoom changes its fit: a hand on the
/// chart watches the whole picture, so its height shifts under the eye rather than jumping.
pub(super) const VIEW_SCALE_SLOWER: f64 = 2.0;
/// Most bars a slide trails by, so a burst of opened bars does not drift for long.
const MAX_SLIDE: f64 = 3.0;

// The newest bar's real fields then its Heikin Ashi fields: open, high, low, close, volume,
// then Heikin Ashi open, high, low, close
const BAR_FIELDS: usize = 9;
const PRICE_FIELDS: [usize; 8] = [0, 1, 2, 3, 5, 6, 7, 8];

/// Two first-order stages over `N` values: the inner stage moves a share of the way to the
/// target each frame, the shown stage the same share to the inner one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glide<const N: usize> {
    inner: [f64; N],
    shown: [f64; N],
}

impl<const N: usize> Glide<N> {
    fn at(values: [f64; N]) -> Self {
        Self {
            inner: values,
            shown: values,
        }
    }

    // Each stage is a convex step, so the shown values stay inside the range of past targets
    fn step(&mut self, target: &[f64; N], k: f64) {
        for ((inner, shown), t) in self.inner.iter_mut().zip(&mut self.shown).zip(target) {
            *inner += (t - *inner) * k;
            *shown += (*inner - *shown) * k;
        }
    }

    // Whether both stages sit within `settle` of the target by the distance `px` measures
    fn near(&self, target: &[f64; N], px: impl Fn(usize, f64, f64) -> f64) -> bool {
        (0..N).all(|i| {
            let (Some(t), Some(a), Some(b)) = (target.get(i), self.inner.get(i), self.shown.get(i))
            else {
                return true;
            };
            px(i, *a, *t) < SETTLE_PX && px(i, *b, *t) < SETTLE_PX
        })
    }
}

/// The price scale's glide, valid while the base revision it was made at holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScaleGlide {
    revision: u64,
    mode: ScaleMode,
    // Whether a moving view changed the fit, which glides softer than a tick does
    view: bool,
    glide: Glide<2>,
}

// One step of a scale's glide toward the fitted `target`, at the soft share while a moving view
// changed its fit: the glide, whether it moved and whether it is still on its way
pub(super) fn glide_scale(
    held: Option<ScaleGlide>,
    target: &Scale,
    revision: u64,
    (k, soft): (f64, f64),
) -> (ScaleGlide, bool, bool) {
    let t = [target.top, target.bottom];
    let Some(mut g) = held.filter(|g| g.revision == revision && g.mode == target.mode) else {
        let g = ScaleGlide {
            revision,
            mode: target.mode,
            view: false,
            glide: Glide::at(t),
        };
        return (g, false, false);
    };
    if g.glide.shown == t && g.glide.inner == t {
        g.view = false;
        return (g, false, false);
    }
    g.glide.step(&t, if g.view { soft } else { k });
    let per_unit = target.height / (target.top - target.bottom).abs().max(f64::MIN_POSITIVE);
    let moving = !g.glide.near(&t, |_, a, b| (a - b).abs() * per_unit);
    if !moving {
        g.glide = Glide::at(t);
        g.view = false;
    }
    (g, true, moving)
}

/// What a frame step did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advance {
    /// Something moved: draw again.
    pub redraw: bool,
    /// Something still glides: step again on the next frame.
    pub moving: bool,
    /// The moving view nears the oldest bar; load older bars and `prepend` them.
    pub need_history: bool,
}

/// The smoothing state of a chart.
#[derive(Clone, Debug, Default)]
pub(crate) struct Motion {
    // Time constant in ms; zero draws every value at once
    tau: f64,
    last: Option<f64>,
    moving: bool,
    bar: Option<(usize, Glide<BAR_FIELDS>)>,
    scale: Option<ScaleGlide>,
    // The scales of the indicator panes, by indicator
    pub(super) panes: ById<ScaleGlide>,
}

impl Motion {
    pub(super) const fn tau(&self) -> f64 {
        self.tau
    }

    pub(crate) fn on(&self) -> bool {
        self.tau > 0.0
    }

    /// Lets the price scale's glide outlive a change of the base revision from `before` to
    /// `after` that is not a new scene, such as a pan.
    pub(crate) fn carry_scale(&mut self, before: u64, after: u64) {
        for g in self.scale.iter_mut().chain(self.panes.values_mut()) {
            if g.revision == before {
                g.revision = after;
                g.view = true;
            }
        }
    }

    /// Starts the price scale's glide at `shown`, from where it heads to the fitted scale.
    pub(crate) fn start_scale(&mut self, shown: &Scale, revision: u64) {
        self.scale = self.on().then_some(ScaleGlide {
            revision,
            mode: shown.mode,
            view: true,
            glide: Glide::at([shown.top, shown.bottom]),
        });
    }
}

fn fields(real: &Bar, series: &Bar) -> [f64; BAR_FIELDS] {
    [
        real.open,
        real.high,
        real.low,
        real.close,
        real.volume,
        series.open,
        series.high,
        series.low,
        series.close,
    ]
}

impl Chart {
    /// Turns smoothing on with a glide time constant of `ms` milliseconds (`SMOOTH_MS` suits
    /// most hosts), or off with zero; values past `MAX_SMOOTH_MS` are held to it. A smoothing
    /// host calls `advance` before every frame and keeps asking for frames while it moves.
    pub fn set_smoothing(&mut self, ms: f64) {
        let tau = if ms.is_finite() && ms > 0.0 {
            ms.min(MAX_SMOOTH_MS)
        } else {
            0.0
        };
        self.touch();
        self.motion = super::motion::Motion {
            tau,
            ..Default::default()
        };
        self.view.drop_shift();
        self.finish_indicators();
        self.land_studies();
        self.stop_flow();
        self.land_plugins();
    }

    /// The glide time constant in milliseconds, zero when smoothing is off.
    pub fn smoothing(&self) -> f64 {
        self.motion.tau
    }

    /// Whether glides are on.
    pub fn smooths(&self) -> bool {
        self.motion.on()
    }

    /// Steps every glide to the host's frame time `now_ms` (a monotonic clock in milliseconds,
    /// best the display's frame time so steps follow vsync) and answers whether to draw again
    /// and whether to keep stepping.
    pub fn advance(&mut self, now_ms: f64) -> Advance {
        if !self.motion.on() || !now_ms.is_finite() {
            return Advance::default();
        }
        let dt = match self.motion.last {
            Some(t) if self.motion.moving => (now_ms - t).clamp(0.0, MAX_STEP_MS),
            _ => FIRST_STEP_MS,
        };
        self.motion.last = Some(now_ms);
        let k = 1.0 - (-dt / self.motion.tau).exp();
        let (flowed, flowing, need_history) = self.step_flow(dt);
        let (settled, settling) = self.step_plugins(k);
        let (studied, studying) = self.step_indicators();
        let target = self.target_frame();
        let mut out = Advance {
            redraw: flowed || settled || studied,
            moving: flowing || settling || studying,
            need_history,
        };
        if self.view.shift() != 0.0 {
            out.redraw = true;
            let settle = SETTLE_PX / self.view.bar_space();
            out.moving |= self.view.glide_shift(k, settle);
        }
        let scale = self.step_scale(&target.price, k, dt);
        let bar = self.step_bar(&target, k);
        let panes = self.step_panes(&target, k, dt);
        let studies = self.step_studies(&target, k);
        for (redraw, moving) in [scale, bar, panes, studies] {
            out.redraw |= redraw;
            out.moving |= moving;
        }
        if out.redraw {
            self.revision = self.revision.wrapping_add(1);
        }
        self.motion.moving = out.moving;
        out
    }

    // Glides the shown price scale toward the fitted one; a hand-set scale never glides and a
    // load or a setting lands it at once
    fn step_scale(&mut self, target: &Scale, k: f64, dt: f64) -> (bool, bool) {
        let held = self.motion.scale.filter(|_| self.manual.is_none());
        let soft = 1.0 - (-dt / (self.motion.tau * VIEW_SCALE_SLOWER)).exp();
        let (glide, redraw, moving) = glide_scale(held, target, self.base_revision, (k, soft));
        self.motion.scale = self.manual.is_none().then_some(glide);
        (redraw, moving)
    }

    // Glides the forming bar's shown fields toward its real ones; a new forming bar starts
    // where it is
    fn step_bar(&mut self, target: &super::Frame, k: f64) -> (bool, bool) {
        let forming = self.bars.closed() < self.bars.len() && !self.still;
        let last = self.bars.len().checked_sub(1);
        let real = last.and_then(|i| Some((i, *self.bars.get(i)?, *self.series_bar(i)?)));
        let Some((index, real, series)) = real.filter(|_| forming) else {
            self.motion.bar = None;
            return (false, false);
        };
        let t = fields(&real, &series);
        let mut g = match self.motion.bar {
            Some((i, g)) if i == index => g,
            _ => {
                self.motion.bar = Some((index, Glide::at(t)));
                return (false, false);
            }
        };
        if g.shown == t && g.inner == t {
            return (false, false);
        }
        g.step(&t, k);
        let price = target.price;
        let tall = target.layout.plot.height * super::frame::VOLUME_SHARE;
        let most = target
            .visible
            .filter(|_| self.settings.volume)
            .map_or(0.0, |v| self.volume_most(v));
        let moving = !g.near(&t, |i, a, b| {
            if PRICE_FIELDS.contains(&i) {
                (price.y_of(a) - price.y_of(b)).abs()
            } else if most > 0.0 {
                (a - b).abs() / most * tall
            } else {
                0.0
            }
        });
        if !moving {
            g = Glide::at(t);
        }
        self.motion.bar = Some((index, g));
        (true, moving)
    }

    /// The shown price scale while it glides, for the frame of the current state.
    pub(crate) fn shown_scale(&self, fitted: Scale) -> Scale {
        let glide = self.motion.scale.filter(|_| self.manual.is_none());
        self.glided(glide.as_ref(), fitted)
    }

    pub(super) fn glided(&self, glide: Option<&ScaleGlide>, fitted: Scale) -> Scale {
        match glide {
            Some(g)
                if self.motion.on()
                    && g.revision == self.base_revision
                    && g.mode == fitted.mode =>
            {
                let [top, bottom] = g.glide.shown;
                Scale {
                    top,
                    bottom,
                    ..fitted
                }
            }
            _ => fitted,
        }
    }

    /// Starts the slide after a bar opened when the newest bar sat at home.
    pub(crate) fn motion_on_open(&mut self, at_home: bool) {
        if !self.motion.on() {
            return;
        }
        if at_home {
            self.view.slide_one(MAX_SLIDE);
        }
    }

    // The shown fields of the newest bar while smoothing tracks it
    fn shown_fields(&self, i: usize) -> Option<&[f64; BAR_FIELDS]> {
        match &self.motion.bar {
            Some((index, g)) if *index == i && self.motion.on() => Some(&g.shown),
            _ => None,
        }
    }

    /// The real bar at `i` as drawn: the newest bar's shown fields while it glides.
    pub fn drawn_bar(&self, i: usize) -> Option<Bar> {
        let b = *self.bars.get(i)?;
        Some(match self.shown_fields(i) {
            Some(&[open, high, low, close, volume, ..]) => Bar {
                open,
                high,
                low,
                close,
                volume,
                ..b
            },
            _ => b,
        })
    }

    /// The series bar at `i` as drawn: the Heikin Ashi or real bar, the newest one's shown
    /// fields while it glides.
    pub(crate) fn drawn_series_bar(&self, i: usize) -> Option<Bar> {
        let b = *self.series_bar(i)?;
        Some(match self.shown_fields(i) {
            Some(&[.., open, high, low, close]) => Bar {
                open,
                high,
                low,
                close,
                ..b
            },
            _ => b,
        })
    }

    /// Whether the bar at `i` is the forming bar a smoothing chart glides, which draws with
    /// soft edges so its moving top and bottom never step a whole device pixel.
    pub(crate) fn soft_bar(&self, i: usize) -> bool {
        self.shown_fields(i).is_some()
    }
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
