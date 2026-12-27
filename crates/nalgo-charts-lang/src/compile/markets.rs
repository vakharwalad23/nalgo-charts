//! Market declarations: instruments and selectors, expiries, strikes, universes and series.

use super::decls::{parse_date, valid_key};
use super::{Compiler, Scope, Symbol};
use crate::diag::Span;
use crate::ir::{
    InstrumentDef, InstrumentKind, SeriesDef, SeriesSource, StrikeIr, Ty, UniverseDef,
    UniverseSourceIr, Value,
};
use crate::tree::{Expiry, Item, Strike, Timeframe, UniverseSource};

impl Compiler<'_> {
    /// Instruments, selectors, universes and series, in declaration order.
    pub(crate) fn declare_markets(&mut self) {
        let tree = self.tree;
        let items = &tree.items;
        if self.is_indicator() {
            // The chart's instrument is whatever the chart shows; it has no key or name to read
            self.instruments.push(InstrumentDef {
                name: super::CHART.to_owned(),
                kind: InstrumentKind::Fixed { key: String::new() },
                span: tree.span,
            });
            self.series.push(SeriesDef {
                name: super::CHART.to_owned(),
                source: SeriesSource::Instrument(0),
                timeframe: self.chart_timeframe,
                keep: 1,
                warmup: 0,
                span: tree.span,
            });
            self.series_universe.push(None);
        }
        for (index, item) in items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            match item {
                Item::Instrument { .. }
                | Item::Future { .. }
                | Item::Option { .. }
                | Item::Universe { .. }
                    if self.is_indicator() => {}
                Item::Instrument { name, key, span } => {
                    if !valid_key(key) {
                        self.error(
                            "invalid_key",
                            format!("`{key}` is not an instrument key"),
                            *span,
                        );
                    }
                    let kind = InstrumentKind::Fixed { key: key.clone() };
                    self.add_instrument(name, kind, *span);
                }
                Item::Future {
                    name,
                    underlying,
                    expiry,
                    span,
                } => {
                    let underlying = self.underlying(underlying, *span);
                    if matches!(expiry, Expiry::Weekly { .. }) {
                        self.error(
                            "future_weekly",
                            "futures have no weekly expiry; use monthly or nearest",
                            *span,
                        );
                    }
                    self.check_expiry(expiry, *span);
                    let kind = InstrumentKind::Future {
                        underlying,
                        expiry: expiry.clone(),
                    };
                    self.add_instrument(name, kind, *span);
                }
                Item::Option {
                    name,
                    underlying,
                    expiry,
                    strike,
                    right,
                    span,
                } => {
                    let underlying = self.underlying(underlying, *span);
                    self.check_expiry(expiry, *span);
                    self.push("strike");
                    let strike = self.strike(strike);
                    self.pop();
                    let kind = InstrumentKind::Option {
                        underlying,
                        expiry: expiry.clone(),
                        strike,
                        right: *right,
                    };
                    self.add_instrument(name, kind, *span);
                }
                Item::Universe { name, source, span } => {
                    let source = self.universe_source(source, *span);
                    self.universes.push(UniverseDef {
                        name: name.clone(),
                        source,
                        span: *span,
                    });
                }
                Item::Series {
                    name,
                    source,
                    timeframe,
                    span,
                } => self.declare_series(name, source, *timeframe, *span),
                _ => {}
            }
            self.pop();
        }
        for index in 0..self.instruments.len() {
            let underlying = match &self.instruments[index].kind {
                InstrumentKind::Future { underlying, .. }
                | InstrumentKind::Option { underlying, .. } => *underlying,
                InstrumentKind::Fixed { .. } => continue,
            };
            let fixed = self
                .instruments
                .get(underlying)
                .is_some_and(|d| matches!(d.kind, InstrumentKind::Fixed { .. }));
            if !fixed
                && self
                    .symbols
                    .values()
                    .any(|s| *s == Symbol::Instrument(underlying))
            {
                let (name, span) = (
                    self.instruments[index].name.clone(),
                    self.instruments[index].span,
                );
                self.error(
                    "not_an_underlying",
                    format!("the underlying of `{name}` is a selector; it must be an instrument"),
                    span,
                );
            }
        }
    }

    fn add_instrument(&mut self, name: &str, kind: InstrumentKind, span: Span) {
        self.instruments.push(InstrumentDef {
            name: name.to_owned(),
            kind,
            span,
        });
    }

    fn underlying(&mut self, name: &str, span: Span) -> usize {
        self.used.insert(name.to_owned());
        match self.symbols.get(name) {
            Some(Symbol::Instrument(i)) => *i,
            Some(other) => {
                self.error(
                    "not_an_underlying",
                    format!("`{name}` is {}, not an instrument", other.kind()),
                    span,
                );
                0
            }
            None => {
                self.unknown_name(name, span);
                0
            }
        }
    }

    fn check_expiry(&mut self, expiry: &Expiry, span: Span) {
        let n = match expiry {
            Expiry::Weekly { n } | Expiry::Monthly { n } | Expiry::Nearest { n } => *n,
            Expiry::Date { date } => {
                if parse_date(date).is_none() {
                    self.error(
                        "invalid_date",
                        format!("`{date}` is not a date (YYYY-MM-DD)"),
                        span,
                    );
                }
                0
            }
        };
        if n > 12 {
            self.error(
                "out_of_range",
                "the expiry number counts from 0 and is at most 12",
                span,
            );
        }
    }

    fn strike(&mut self, strike: &Strike) -> StrikeIr {
        let scope = Scope::default();
        let numeric = |c: &mut Self, e: &crate::tree::Expr, ty: Ty, what: &str| {
            let l = c.lower(e, &scope);
            if !ty.accepts(l.ty) && !(ty == Ty::Percent && l.is_zero()) {
                let code = if matches!(
                    (ty, l.ty),
                    (Ty::Percent, Ty::Number) | (Ty::Number, Ty::Percent)
                ) {
                    "percent_vs_number"
                } else {
                    "type_mismatch"
                };
                c.error(
                    code,
                    format!("{what} needs {}, found {}", ty.name(), l.ty.name()),
                    e.span,
                );
            }
            if let Some(Value::Num(n)) = l.value() {
                let bad = match what {
                    "the strike" | "the premium" => *n <= 0.0,
                    "the delta" => *n <= 0.0 || *n > 1.0,
                    "the offset" | "the strike count" => {
                        n.fract() != 0.0 || *n < 0.0 && what == "the strike count"
                    }
                    _ => false,
                };
                if bad {
                    c.error("out_of_range", format!("{what} is out of range"), e.span);
                }
            }
            l.ex
        };
        match strike {
            Strike::Atm { offset } => {
                StrikeIr::Atm(numeric(self, offset, Ty::Number, "the offset"))
            }
            Strike::Itm { n } => StrikeIr::Itm(numeric(self, n, Ty::Number, "the strike count")),
            Strike::Otm { n } => StrikeIr::Otm(numeric(self, n, Ty::Number, "the strike count")),
            Strike::Points { value } => {
                StrikeIr::Points(numeric(self, value, Ty::Number, "points"))
            }
            Strike::Percent { value } => {
                StrikeIr::Percent(numeric(self, value, Ty::Percent, "percent"))
            }
            Strike::Strike { value } => {
                StrikeIr::Strike(numeric(self, value, Ty::Number, "the strike"))
            }
            Strike::Delta { value } => {
                StrikeIr::Delta(numeric(self, value, Ty::Number, "the delta"))
            }
            Strike::Premium { value, side } => {
                StrikeIr::Premium(numeric(self, value, Ty::Number, "the premium"), *side)
            }
        }
    }

    fn universe_source(&mut self, source: &UniverseSource, span: Span) -> UniverseSourceIr {
        match source {
            UniverseSource::Members { index } => {
                if !valid_key(index) {
                    self.error(
                        "invalid_key",
                        format!("`{index}` is not an instrument key"),
                        span,
                    );
                }
                UniverseSourceIr::Members(index.clone())
            }
            UniverseSource::List { keys } => {
                if keys.is_empty() || keys.len() > self.limits.members {
                    self.error(
                        "too_many",
                        format!("a universe lists 1 to {} instruments", self.limits.members),
                        span,
                    );
                }
                for (i, key) in keys.iter().enumerate() {
                    if !valid_key(key) {
                        self.error(
                            "invalid_key",
                            format!("`{key}` is not an instrument key"),
                            span,
                        );
                    } else if keys[..i].contains(key) {
                        self.error("duplicate_member", format!("`{key}` is listed twice"), span);
                    }
                }
                UniverseSourceIr::List(keys.clone())
            }
        }
    }

    fn declare_series(&mut self, name: &str, source: &str, timeframe: Timeframe, span: Span) {
        let valid = match timeframe {
            Timeframe::Minutes { n } => (1..=375).contains(&n),
            Timeframe::Hours { n } => (1..=6).contains(&n),
            Timeframe::Tick | Timeframe::Day | Timeframe::Week | Timeframe::Month => true,
        };
        if !valid {
            self.error(
                "invalid_timeframe",
                "minutes run from 1m to 375m and hours from 1h to 6h",
                span,
            );
        }
        self.used.insert(source.to_owned());
        let (source, universe) = match self.symbols.get(source) {
            Some(Symbol::Series(0)) if self.is_indicator() && source == super::CHART => {
                self.check_chart_timeframe(timeframe, span);
                (SeriesSource::Instrument(0), None)
            }
            _ if self.is_indicator() => {
                self.error(
                    "not_a_source",
                    format!("an indicator builds series from its chart only: `series {name} = chart every 1h`"),
                    span,
                );
                (SeriesSource::Instrument(0), None)
            }
            Some(Symbol::Instrument(i)) => (SeriesSource::Instrument(*i), None),
            Some(Symbol::Universe(u)) => (SeriesSource::Universe(*u), Some(*u)),
            Some(other) => {
                self.error("not_a_source", format!("a series is built from an instrument, selector or universe; `{source}` is {}", other.kind()), span);
                (SeriesSource::Instrument(0), None)
            }
            None => {
                self.unknown_name(source, span);
                (SeriesSource::Instrument(0), None)
            }
        };
        self.series.push(SeriesDef {
            name: name.to_owned(),
            source,
            timeframe,
            keep: 1,
            warmup: 0,
            span,
        });
        self.series_universe.push(universe);
    }
}
