//! The newest row on its way to the values of the last tick: while the chart smooths, plots, fill
//! edges and markers of the forming bar move with the candle instead of stepping beside it.

use super::indicator::{Indicator, Row};
use super::plan::Plan;

/// The newest row's two glide stages, each a full row; colors follow at once.
#[derive(Debug)]
pub(super) struct RowGlide {
    bar: usize,
    inner: Vec<f64>,
    shown: Vec<f64>,
}

// Whether a cell of a row is a value rather than a color: plots and markers are pairs of value
// and color, fills two edges and a color
fn is_value(plan: &Plan, cell: usize) -> bool {
    let fills = plan.plots.len() * 2;
    let markers = fills + plan.fills.len() * 3;
    let backgrounds = markers + plan.markers.len() * 2;
    if cell < fills {
        cell.is_multiple_of(2)
    } else if cell < markers {
        (cell - fills) % 3 != 2
    } else {
        cell < backgrounds && (cell - markers).is_multiple_of(2)
    }
}

impl Indicator {
    /// Moves the shown newest row a share `k` of the way to its real one, answering whether it
    /// moved and whether it is still on its way: farther than `far` tells for two values. A row
    /// of a new bar starts where it is, and `None` for the bar drops the glide.
    pub(crate) fn step_glide(
        &mut self,
        bar: Option<usize>,
        k: f64,
        far: impl Fn(f64, f64) -> bool,
    ) -> (bool, bool) {
        let held = self.glide.take();
        let Some((bar, real)) = bar.and_then(|b| Some((b, self.row(b)?.cells()))) else {
            return (false, false);
        };
        let held = held.filter(|g| g.bar == bar && g.shown.len() == real.len());
        let Some(mut g) = held else {
            let row = real.to_vec();
            self.glide = Some(RowGlide {
                bar,
                inner: row.clone(),
                shown: row,
            });
            return (false, false);
        };
        let (mut moved, mut moving) = (false, false);
        let cells = real.iter().zip(&mut g.inner).zip(&mut g.shown);
        for (cell, ((t, inner), shown)) in cells.enumerate() {
            if inner.to_bits() == t.to_bits() && shown.to_bits() == t.to_bits() {
                continue;
            }
            moved = true;
            // A value that appears or goes away has nothing to glide from or to
            if !is_value(&self.plan, cell) || !t.is_finite() || !shown.is_finite() {
                (*inner, *shown) = (*t, *t);
                continue;
            }
            *inner += (t - *inner) * k;
            *shown += (*inner - *shown) * k;
            if far(*inner, *t) || far(*shown, *t) {
                moving = true;
            } else {
                (*inner, *shown) = (*t, *t);
            }
        }
        self.glide = Some(g);
        (moved, moving)
    }

    /// Lands the newest row on its real values.
    pub(crate) fn drop_glide(&mut self) {
        self.glide = None;
    }

    /// The row of a bar as drawn: the newest one on its way while the chart smooths.
    pub fn drawn_row(&self, bar: usize) -> Option<Row<'_>> {
        match &self.glide {
            Some(g) if g.bar == bar => Some(Row::new(&self.plan, &g.shown)),
            _ => self.row(bar),
        }
    }

    /// A plot's value at a bar as drawn, `None` when it has none there; reads no color.
    pub fn drawn_value(&self, plot: usize, bar: usize) -> Option<f64> {
        match &self.glide {
            Some(g) if g.bar == bar && plot < self.plan.plots.len() => {
                let v = *g.shown.get(plot * 2)?;
                (!v.is_nan()).then_some(v)
            }
            _ => self.plot_value(plot, bar),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indicators::{Fill, Marker, MarkerAt, MarkerShape, Plot, PlotStyle};
    use crate::paint::Rgba;

    fn plan() -> Plan {
        let color = Some(Rgba::rgb(1, 2, 3));
        Plan {
            plots: vec![
                Plot {
                    title: "a".into(),
                    style: PlotStyle::Line,
                    width: 1,
                    color,
                    precision: None,
                };
                2
            ],
            fills: vec![Fill { opacity: 0.1 }],
            markers: vec![Marker {
                shape: MarkerShape::Circle,
                at: MarkerAt::Value,
                text: String::new(),
            }],
            backgrounds: Vec::new(),
            ..Plan::default()
        }
    }

    #[test]
    fn only_values_glide_and_colors_follow_at_once() {
        let plan = plan();
        let values: Vec<usize> = (0..plan.width()).filter(|c| is_value(&plan, *c)).collect();
        assert_eq!(values, [0, 2, 4, 5, 7]);
    }
}
