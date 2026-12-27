//! Series: the chart's own and the ones built from it.

use super::{Compiler, Symbol};
use crate::diag::Span;
use crate::ir::SeriesDef;
#[cfg(feature = "strategy")]
use crate::ir::SeriesSource;
use crate::tree::{Item, Timeframe};

impl Compiler<'_> {
    /// The chart's series and every declared one, in declaration order.
    pub(crate) fn declare_all_series(&mut self) {
        let tree = self.tree;
        if self.is_indicator() {
            self.series.push(SeriesDef {
                name: super::CHART.to_owned(),
                #[cfg(feature = "strategy")]
                source: SeriesSource::Instrument(0),
                timeframe: self.chart_timeframe,
                keep: 1,
                warmup: 0,
                span: tree.span,
            });
            #[cfg(feature = "strategy")]
            self.strategy.series_universe.push(None);
        }
        for (index, item) in tree.items.iter().enumerate() {
            if let Item::Series {
                name,
                source,
                timeframe,
                span,
            } = item
            {
                self.push(format!("items[{index}]"));
                self.declare_series(name, source, *timeframe, *span);
                self.pop();
            }
        }
    }

    fn declare_series(&mut self, name: &str, source: &str, timeframe: Timeframe, span: Span) {
        if !timeframe.is_valid() {
            self.error(
                "invalid_timeframe",
                format!("a timeframe is {}", Timeframe::WRITTEN),
                span,
            );
        }
        self.used.insert(source.to_owned());
        #[cfg(feature = "strategy")]
        let mut from = (SeriesSource::Instrument(0), None);
        match self.symbols.get(source) {
            Some(Symbol::Series(0)) if self.is_indicator() && source == super::CHART => {
                self.check_chart_timeframe(timeframe, span);
            }
            #[cfg(feature = "strategy")]
            _ if !self.is_indicator() => from = self.series_source(source, span),
            _ => {
                self.error(
                    "not_a_source",
                    format!("an indicator builds series from its chart only: `series {name} = chart every 1h`"),
                    span,
                );
            }
        }
        self.series.push(SeriesDef {
            name: name.to_owned(),
            #[cfg(feature = "strategy")]
            source: from.0,
            timeframe,
            keep: 1,
            warmup: 0,
            span,
        });
        #[cfg(feature = "strategy")]
        self.strategy.series_universe.push(from.1);
    }

    /// Whether a series built from the chart at `timeframe` can be built on this chart.
    pub(crate) fn check_chart_timeframe(&mut self, timeframe: Timeframe, span: Span) {
        let chart = self.chart_timeframe;
        let below = timeframe.rank() < chart.rank() || (timeframe.is_ticks() && !chart.is_ticks());
        if below {
            self.error(
                "timeframe_below_chart",
                "a series built from the chart is as slow as the chart or slower",
                span,
            );
            return;
        }
        if !chart.divides(timeframe) {
            self.error(
                "timeframe_not_multiple",
                "the chart's bars do not divide this timeframe; pick a multiple of the chart's timeframe",
                span,
            );
        }
    }
}
