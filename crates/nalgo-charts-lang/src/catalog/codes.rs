//! Every diagnostic code the parser, the checker and the save checks report, with what each
//! means.

use serde::Serialize;

use super::reference_text;
use crate::diag::Severity;

/// A diagnostic code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DiagnosticCode {
    /// Stable code.
    pub code: &'static str,
    /// Whether it blocks a run.
    pub severity: Severity,
    /// What it means.
    pub doc: &'static str,
}

const fn e(code: &'static str, doc: &'static str) -> DiagnosticCode {
    DiagnosticCode {
        code,
        severity: Severity::Error,
        doc: reference_text(doc),
    }
}

const fn w(code: &'static str, doc: &'static str) -> DiagnosticCode {
    DiagnosticCode {
        code,
        severity: Severity::Warning,
        doc: reference_text(doc),
    }
}

/// Every diagnostic code, sorted.
#[rustfmt::skip]
pub static DIAGNOSTICS: &[DiagnosticCode] = &[
    e("after_same_leg", "An order waits for its own leg with `after`."),
    e("all_or_none_needs_group", "`all_or_none` is given without a `group`."),
    w("cancel_after_market", "`cancel_after` on a market order, which fills or fails at once."),
    e("capital_not_positive", "The capital is zero or negative."),
    e("chained_comparison", "Comparisons are chained, such as `a < b < c`; join them with `and`."),
    e("cyclic_definition", "A let is defined in terms of itself."),
    e("duplicate_argument", "A named argument is given twice."),
    e("duplicate_block", "A second `schedule` or `risk` block."),
    w("duplicate_day", "A weekday is listed twice in `days`."),
    e("duplicate_member", "A key is listed twice in a universe."),
    e("duplicate_name", "A name is declared twice."),
    e("duplicate_option", "An order option is given twice."),
    e("duplicate_setting", "A schedule or risk setting is given twice."),
    e("duplicate_strategy", "A second `strategy` line."),
    e("duplicate_title", "Two plots or lines of an indicator share a title."),
    e("empty_window", "An entry window that ends before it starts."),
    w("entries_after_square_off", "The entry window runs past the square-off time."),
    e("expects_leg", "A leg name is expected here."),
    w("expiry_cycle_not_listed", "Save check: the underlying lists no expiry of that cycle today."),
    e("follow_needs_at", "`follow` is given on a distance; it only applies to `at` prices."),
    e("future_weekly", "Futures have no weekly expiries; use monthly or nearest."),
    e("group_scope_conflict", "A group is used both inside and outside a loop over members."),
    e("group_spec_kind", "A group stop or target in points or percent; groups take inr or percent of entry value."),
    e("indicator_has_errors", "A used indicator version that does not check on the series it is called on."),
    e("input_bound", "An input's min, max or step is not a literal of its type."),
    e("input_not_a_choice", "A run gives an input a value outside its choices."),
    e("input_out_of_range", "A run gives an input a value outside its min and max."),
    e("input_type", "A run gives an input a value of another type."),
    w("instrument_retired", "Save check: the instrument is no longer listed; a live run cannot trade it, a backtest can."),
    e("invalid_color", "A color that is not #rrggbb or a palette name."),
    e("invalid_date", "A date that is not YYYY-MM-DD or does not exist."),
    e("invalid_duration", "A duration that is zero or not a whole number of units."),
    e("invalid_escape", "An unknown escape in a string."),
    e("invalid_key", "An instrument key that is not SYMBOL.EXCHANGE."),
    e("invalid_name", "A name that is not lowercase letters, digits and underscores starting with a letter."),
    e("invalid_number", "A number that cannot be read."),
    e("invalid_tag", "A tag that is too long or not plain text."),
    e("invalid_time", "A time of day that is not HH:MM or HH:MM:SS within the day."),
    e("invalid_timeframe", "A timeframe that is not tick, a length under a day such as 30s, 5m or 4h, up to 366d, 52w or 120mo."),
    e("leg_needs_member", "A leg kept per member is read outside a loop over its universe."),
    e("leg_scope_conflict", "A leg is used both inside and outside a loop over members."),
    e("lock_above_trigger", "`lock_profit` keeps more than the profit that arms it."),
    e("loop_bound_unknown", "A counted loop end or a history offset in a loop that is not a whole constant or input."),
    e("loop_too_long", "A counted loop runs more times than the limit allows."),
    e("lots_not_whole", "A number of lots that is not whole."),
    e("member_outside_event", "`member()` is used outside a loop or a per-member event."),
    e("missing_argument", "A required argument is missing."),
    e("mixed_universes", "One expression reads series of two different universes."),
    e("needs_capital", "A size by capital or risk percent without a `capital` line."),
    e("needs_field", "A series or record is used where a value is expected; read a field."),
    e("needs_intraday_series", "A session function on a day, week or month series."),
    e("needs_plot", "A used indicator read without naming one of its plots or markers."),
    e("needs_series", "History or an indicator on a value that does not come from a series."),
    e("needs_series_name", "A series name is expected here."),
    w("no_plots", "An indicator that draws nothing."),
    w("no_rules", "The strategy has no rules, so it never acts."),
    w("no_square_off", "An intraday strategy without a square-off time; the broker closes intraday positions."),
    e("not_a_function", "A name that is not a function is called."),
    e("not_a_selector", "`resolve` names something that is not a future or option selector."),
    e("not_a_set", "`in` or `for` over something that is not a universe."),
    e("not_a_source", "A series is built from something that is not an instrument, selector or universe."),
    e("not_a_universe", "A universe is expected here."),
    e("not_a_value", "A function, leg or group is used as a value."),
    e("not_a_var", "`set` names something that is not a var."),
    e("not_an_index", "Save check: `members` names an instrument that is not an index, or an index with no known members."),
    e("not_an_instrument", "An instrument is expected here."),
    e("not_an_underlying", "A future or option is declared on something that is not an instrument."),
    e("not_constant", "A value that must be fixed for the run (a length, a choice) depends on the market."),
    e("not_in_indicator", "A declaration, event, statement or function that only strategies can use."),
    e("not_in_strategy", "A drawing item that only indicators can use."),
    e("not_per_member", "An index into a var that is not kept per member."),
    e("notify_placeholder", "A `{...}` placeholder in a notification does not parse."),
    e("out_of_range", "A value outside what the setting accepts."),
    e("percent_vs_number", "A percent and a number are mixed where the unit matters."),
    e("positional_after_named", "A positional argument after a named one."),
    e("price_not_positive", "A literal price that is zero or negative."),
    e("recursive_define", "A function calls itself."),
    e("reserved_word", "A keyword is used as a name."),
    e("risk_size_needs_price_stop", "A size by risk with a stop in money; the stop must be a price distance."),
    e("risk_size_needs_stop", "A size by risk without a stop loss."),
    e("shadows_builtin", "A name hides a built-in function."),
    e("size_not_positive", "A literal size that is zero or negative."),
    e("spec_needs_unit", "A stop, target or trail without points, a percent, inr or at."),
    e("spec_not_positive", "A literal stop, target or trail distance that is zero or negative."),
    e("target_rest_not_last", "A target without qty (the rest) that is not the last target."),
    e("targets_over_100", "The targets close more than the whole leg."),
    e("time_not_fixed", "A schedule time that depends on the market."),
    e("timeframe_below_chart", "A series of the chart with a timeframe shorter than the chart's."),
    e("timeframe_not_multiple", "A series of the chart whose timeframe is not a whole multiple of the chart's."),
    e("too_complex", "The strategy has more tree nodes than allowed."),
    e("too_deep", "Expressions or blocks are nested deeper than allowed."),
    e("too_large", "A history length or count above the limit."),
    e("too_long", "The text is longer than allowed."),
    e("too_many", "More rules, instruments, series, members, inputs or vars than allowed."),
    e("too_many_arguments", "More arguments than the function takes."),
    e("trail_profit_needs_lock", "`trail_profit` without `lock_profit`."),
    e("type_mismatch", "A value of the wrong type."),
    e("unclosed_block", "A block without its `end`."),
    e("unclosed_string", "A string without its closing quote."),
    w("uneven_clocks", "A rule compares series of different timeframes; the slower one is read at its last close."),
    e("unexpected_character", "A character the language does not use."),
    e("unexpected_token", "Something unexpected at this place."),
    e("universe_outside_loop", "A per-member series is read outside a loop over its universe."),
    e("unknown_argument", "A named argument the function does not take."),
    e("unknown_choice", "A text argument outside the function's choices."),
    e("unknown_event", "A word after `on` that is not an event."),
    e("unknown_exit_reason", "A reason after `reason` that is not an exit reason."),
    e("unknown_field", "A field a series or record does not have."),
    e("unknown_function", "A call to a function that does not exist."),
    e("unknown_indicator", "A used indicator name and version the owner has not saved."),
    e("unknown_input", "A run gives a value for an input the strategy does not declare."),
    e(
        "unknown_instrument",
        "Save check: no listed instrument has this key; up to five listed keys close to it come as suggestions.",
    ),
    e("unknown_leg", "A leg or group no order names."),
    e("unknown_method", "A method a used indicator does not have."),
    e("unknown_name", "A name that is not declared."),
    e("unknown_option", "An option word a drawing item does not take."),
    e("unknown_plot", "A fill edge or used plot title that names no plot or line."),
    e("unknown_product", "A product that is not intraday, delivery, carryforward or mtf."),
    e("unknown_series", "A series name that is not declared."),
    e("unknown_statement", "A line that does not start a statement."),
    e("unknown_type", "A var type that does not exist."),
    e("unknown_weekday", "A day that is not mon to sun."),
    w("unused_name", "A declaration nothing uses."),
    e("var_needs_member", "A var kept per member is read outside a loop over its universe."),
    e("var_needs_type", "A var starting at na without a type."),
    e("warmup_too_long", "A series needs more history than the host keeps."),
    e("wrong_argument_count", "A call with the wrong number of arguments."),
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    // Every literal code passed to a reporting call in the crate's sources
    fn emitted(dir: &Path, patterns: &[&str], out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if name != "tests" {
                    emitted(&path, patterns, out);
                }
                continue;
            }
            if !name.ends_with(".rs") || name == "tests.rs" || name == "codes.rs" {
                continue;
            }
            let whole = std::fs::read_to_string(&path).unwrap_or_default();
            let text = whole.split("#[cfg(test)]").next().unwrap_or("");
            for pattern in patterns {
                let mut rest = text;
                while let Some(at) = rest.find(pattern) {
                    rest = &rest[at + pattern.len()..];
                    let trimmed = rest.trim_start();
                    if let Some(quoted) = trimmed.strip_prefix('"') {
                        let code: String = quoted
                            .chars()
                            .take_while(|c| {
                                c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_'
                            })
                            .collect();
                        if !code.is_empty() && quoted[code.len()..].starts_with('"') {
                            out.push(code);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_reported_code_is_documented() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut diags = Vec::new();
        emitted(
            &src,
            &[".error(", ".warn(", ".warning(", "Diagnostic::error("],
            &mut diags,
        );
        assert!(
            diags.len() > 100,
            "the scan found {} diagnostics",
            diags.len()
        );
        let missing: Vec<&String> = diags
            .iter()
            .filter(|c| !DIAGNOSTICS.iter().any(|d| d.code == c.as_str()))
            .collect();
        assert!(missing.is_empty(), "undocumented diagnostics: {missing:?}");
    }

    #[test]
    fn tables_are_sorted_and_unique() {
        let codes: Vec<&str> = DIAGNOSTICS.iter().map(|d| d.code).collect();
        let mut sorted = codes.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(codes, sorted);
        if cfg!(feature = "docs") {
            assert!(DIAGNOSTICS.iter().all(|d| d.doc.ends_with('.')));
        }
    }
}
