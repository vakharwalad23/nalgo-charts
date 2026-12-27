//! Which items, statements and functions each form allows, chart timeframes and color
//! literals.

use super::Compiler;
use super::chart::parse_color;
use crate::catalog::{Category, FnSpec, Func};
use crate::diag::Span;
use crate::ir::{Ty, Value};
use crate::tree::{Item, Stmt, Timeframe};

/// What an indicator cannot do, for the message.
const fn strategy_only(item: &Item) -> Option<&'static str> {
    Some(match item {
        Item::Capital { .. } => "capital",
        Item::Product { .. } => "product",
        Item::Instrument { .. } => "instrument",
        Item::Future { .. } => "future",
        Item::Option { .. } => "option",
        Item::Universe { .. } => "universe",
        Item::Schedule { .. } => "schedule",
        Item::Risk { .. } => "risk",
        Item::UseIndicator { .. } => "use indicator",
        _ => return None,
    })
}

const fn indicator_only(item: &Item) -> Option<(&'static str, Span)> {
    Some(match item {
        Item::Placement { span, .. } => ("overlay and pane", *span),
        Item::Plot(p) => ("plot", p.span),
        Item::Hline(h) => ("hline", h.span),
        Item::Fill(f) => ("fill", f.span),
        Item::Marker(m) => ("marker", m.span),
        Item::Background(b) => ("background", b.span),
        _ => return None,
    })
}

fn item_span(item: &Item) -> Span {
    match item {
        Item::Capital { span, .. }
        | Item::Product { span, .. }
        | Item::Instrument { span, .. }
        | Item::Future { span, .. }
        | Item::Option { span, .. }
        | Item::Universe { span, .. }
        | Item::Schedule { span, .. }
        | Item::Risk { span, .. }
        | Item::UseIndicator { span, .. } => *span,
        _ => Span::default(),
    }
}

/// Whether an indicator may call a function: it has no instruments, quotes, legs or calendar
/// beyond its chart's bars.
pub(crate) fn in_indicator(spec: &FnSpec) -> bool {
    !matches!(
        spec.category,
        Category::Market | Category::Options | Category::Positions | Category::Universes
    ) && !matches!(
        spec.func,
        Func::IsExpiryDay | Func::IsMonthEnd | Func::IsWeekEnd | Func::RoundToTick
    )
}

impl Compiler<'_> {
    /// Reports items the form does not allow.
    pub(crate) fn check_form_item(&mut self, item: &Item) {
        if self.is_indicator() {
            if let Some(what) = strategy_only(item) {
                self.error(
                    "not_in_indicator",
                    format!(
                        "an indicator draws on the chart it is put on and does not trade; `{what}` belongs in a strategy"
                    ),
                    item_span(item),
                );
            }
        } else if let Some((what, span)) = indicator_only(item) {
            self.error(
                "not_in_strategy",
                format!("`{what}` draws on a chart; it belongs in an indicator, which starts with `indicator \"NAME\"`"),
                span,
            );
        }
    }

    /// Reports a statement an indicator rule cannot hold.
    pub(crate) fn check_indicator_stmt(&mut self, stmt: &Stmt, span: Span) -> bool {
        if !self.is_indicator() {
            return true;
        }
        let what = match stmt {
            Stmt::Comment { .. } | Stmt::Set { .. } | Stmt::If { .. } | Stmt::Count { .. } => {
                return true;
            }
            Stmt::Order(_) => "buy and sell",
            Stmt::Exit { .. } => "exit",
            Stmt::Cancel { .. } => "cancel",
            Stmt::Modify { .. } => "modify",
            Stmt::Protect { .. } => "protect",
            Stmt::Resolve { .. } => "resolve",
            Stmt::Notify { .. } => "notify",
            Stmt::StopEntries { .. } => "stop_entries",
            Stmt::StopStrategy { .. } => "stop_strategy",
            Stmt::For { .. } => "for over a universe",
        };
        self.error(
            "not_in_indicator",
            format!("an indicator rule sets vars only; `{what}` belongs in a strategy"),
            span,
        );
        false
    }

    /// Reports a function an indicator cannot call.
    pub(crate) fn check_indicator_function(&mut self, spec: &FnSpec, span: Span) -> bool {
        if !self.is_indicator() {
            return true;
        }
        let refused = !in_indicator(spec);
        if refused {
            self.error(
                "not_in_indicator",
                format!(
                    "{} reads quotes, positions or the calendar, which an indicator does not have; an indicator reads its chart's bars",
                    spec.name
                ),
                span,
            );
        }
        !refused
    }

    /// Whether a series built from the chart at `timeframe` can be built on this chart.
    pub(crate) fn check_chart_timeframe(&mut self, timeframe: Timeframe, span: Span) {
        let chart = self.chart_timeframe;
        if timeframe == Timeframe::Tick || timeframe.rank() < chart.rank() {
            self.error(
                "timeframe_below_chart",
                "a series built from the chart is as slow as the chart or slower",
                span,
            );
            return;
        }
        let divides = match (chart.intraday_seconds(), timeframe.intraday_seconds()) {
            (Some(c), Some(t)) => t % c == 0,
            (_, None) => !(chart == Timeframe::Week && timeframe == Timeframe::Month),
            (None, Some(_)) => false,
        };
        if !divides {
            self.error(
                "timeframe_not_multiple",
                "the chart's bars do not divide this timeframe; pick a multiple of the chart's timeframe",
                span,
            );
        }
    }

    pub(crate) fn color_value(&mut self, text: &str, span: Span) -> super::Lowered {
        match parse_color(text) {
            Some(c) => super::Lowered::constant(Value::Color(c), Ty::Color),
            None => {
                self.error(
                    "invalid_color",
                    format!("`{text}` is not a color #rrggbb"),
                    span,
                );
                super::Lowered::any()
            }
        }
    }
}
