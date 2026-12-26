//! The whole language as data, for editors (completion, the function palette, hover help) and
//! the reference page: declarations, events, statements, order options, blocks, types,
//! functions, bar fields and diagnostics.

use serde::Serialize;

use super::codes::{DIAGNOSTICS, DiagnosticCode};
use super::{BAR_FIELDS, Category, FUNCTIONS, FnSpec, ParamKind, Returns, reference_text};
use crate::compile::Limits;
use crate::tree::{ExitReason, LANGUAGE, TypeName};

/// One construct: how it is written and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SyntaxEntry {
    /// The form as written, with placeholders in capitals.
    pub syntax: &'static str,
    /// What it does.
    pub doc: &'static str,
}

/// A function parameter.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParamView {
    /// Name, usable as a named argument.
    pub name: &'static str,
    /// What it accepts.
    pub kind: ParamKind,
    /// Default when omitted.
    pub default: Option<String>,
    /// Allowed texts.
    pub choices: Vec<&'static str>,
}

/// A built-in function.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FunctionView {
    /// Name.
    pub name: &'static str,
    /// Group in the palette.
    pub category: Category,
    /// Parameters in order.
    pub params: Vec<ParamView>,
    /// Whether it takes any number of arguments.
    pub variadic: bool,
    /// What it returns: number, percent, bool, time, date, instrument, universe, same as the
    /// first argument, or the fields of a record.
    pub returns: String,
    /// Whether it keeps state across bars (an indicator).
    pub stateful: bool,
    /// Bars before its value stops being na.
    pub warmup: &'static str,
    /// What it computes.
    pub doc: &'static str,
    /// A call as written.
    pub example: &'static str,
    /// The signature as written: `ema(x, n)`.
    pub signature: String,
}

/// The language catalog.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LanguageCatalog {
    /// Language version.
    pub language: &'static str,
    /// Words that cannot be names.
    pub keywords: Vec<&'static str>,
    /// Top-level declarations.
    pub declarations: Vec<SyntaxEntry>,
    /// Rule events after `on`.
    pub events: Vec<SyntaxEntry>,
    /// Statements inside rules.
    pub statements: Vec<SyntaxEntry>,
    /// Order sizes, prices and options.
    pub order_options: Vec<SyntaxEntry>,
    /// Entries of the `schedule` block.
    pub schedule: Vec<SyntaxEntry>,
    /// Entries of the `risk` block.
    pub risk: Vec<SyntaxEntry>,
    /// Items of the indicator form, and `use indicator` in strategies.
    pub indicator: Vec<SyntaxEntry>,
    /// Exit reasons for `on exit ... reason`.
    pub exit_reasons: Vec<&'static str>,
    /// Var types.
    pub types: Vec<&'static str>,
    /// Fields of a series bar.
    pub bar_fields: Vec<SyntaxEntry>,
    /// Built-in functions.
    pub functions: Vec<FunctionView>,
    /// Every diagnostic code.
    pub diagnostics: Vec<DiagnosticCode>,
    /// Limits the checker enforces.
    pub limits: Limits,
}

const fn s(syntax: &'static str, doc: &'static str) -> SyntaxEntry {
    SyntaxEntry {
        syntax,
        doc: reference_text(doc),
    }
}

#[rustfmt::skip]
const DECLARATIONS: &[SyntaxEntry] = &[
    s("strategy \"NAME\"", "First line: the strategy's title."),
    s("description \"TEXT\"", "What the strategy does, shown with it."),
    s("capital AMOUNT", "Money the strategy works with; sizes by capital and risk percent use it."),
    s("product intraday|delivery|carryforward|mtf", "Default product of orders (intraday when absent)."),
    s("input NAME = DEFAULT [min A] [max B] [step C] [choices \"a\", \"b\"]", "A value a run can change."),
    s("instrument NAME = \"KEY\"", "One instrument by its key, such as ACME.X."),
    s("future NAME = UNDERLYING expiry monthly N|nearest N|date D", "The future picked when an order or resolve uses it."),
    s("option NAME = UNDERLYING expiry weekly N|monthly N|nearest N|date D strike SELECTOR call|put", "The option picked when an order or resolve uses it; kept while its leg is open."),
    s("universe NAME = members \"INDEX KEY\" | \"KEY\", \"KEY\"", "A set of instruments: an index's members (refreshed daily) or a fixed list."),
    s("series NAME = SOURCE every tick|Nm|Nh|1d|1w|1mo", "Bars of an instrument, selector or universe."),
    s("let NAME = EXPR", "A named value, recomputed when used."),
    s("define NAME(A, B) = EXPR", "A function of your own."),
    s("var NAME [: TYPE] = INITIAL [daily] [per UNIVERSE]", "A value remembered between rules; daily resets at each open."),
    s("schedule ... end", "When the strategy trades and squares off."),
    s("risk ... end", "Strategy-wide limits and what a breach does."),
    s("on EVENT [when CONDITION] ... end", "A rule: statements run when the event happens and the guard holds."),
];

#[rustfmt::skip]
const EVENTS: &[SyntaxEntry] = &[
    s("bar SERIES", "A bar of the series closed."),
    s("tick INSTRUMENT", "A trade of the instrument or selector."),
    s("time HH:MM [grace DURATION]", "Once per trading day at that time; skipped when the run starts later than the grace."),
    s("every DURATION", "Every interval from the session open."),
    s("start", "Once when the run starts."),
    s("day_start", "At each session open."),
    s("day_end", "At each session close, after the square-off."),
    s("fill LEG|GROUP|any", "An entry of the leg filled."),
    s("exit LEG|GROUP|any [reason REASON]", "A leg closed, optionally only for one reason."),
    s("reject LEG|GROUP|any", "An entry of the leg was rejected."),
    s("cancel LEG|GROUP|any", "An entry of the leg was cancelled."),
    s("breach", "A strategy risk limit was reached."),
];

#[rustfmt::skip]
const STATEMENTS: &[SyntaxEntry] = &[
    s("buy|sell INSTRUMENT SIZE [PRICE] [OPTIONS]", "Enter a position; see the order options."),
    s("exit LEG|GROUP|INSTRUMENT|all [limit PRICE] [qty AMOUNT lots|units|P%]", "Close all or part of a position, at market unless a limit is given."),
    s("cancel LEG", "Cancel the leg's working entry."),
    s("modify LEG stop_loss SPEC|target SPEC|trail SPEC|limit PRICE", "Change a leg's exits or its working entry's limit."),
    s("protect GROUP [stop_loss SPEC] [target SPEC] [trail SPEC]", "Exit the whole group at a combined loss or profit (inr or percent of entry value)."),
    s("resolve SELECTOR", "Pick the selector's contract again now."),
    s("set VAR = EXPR", "Change a var."),
    s("notify \"TEXT {EXPR}\"", "Send a notification; braces hold values."),
    s("stop_entries", "Allow no more entries today."),
    s("stop_strategy", "Close every leg and end the run."),
    s("if CONDITION then ... [elif CONDITION then ...] [else ...] end", "Choose between bodies."),
    s("for NAME in UNIVERSE ... end", "Run the body once per member, in order."),
    s("for NAME in A to B ... end", "Run the body once per whole number from A to B, both included; A and B are constants or inputs."),
];

#[rustfmt::skip]
const ORDER_OPTIONS: &[SyntaxEntry] = &[
    s("N lots | N units", "Size in lots or units; lots round down to whole lots."),
    s("value AMOUNT", "Size by value, rounded down to whole lots."),
    s("capital P%", "Size by a percent of the capital."),
    s("risk AMOUNT|P%", "Size so the stop loses this much (money or percent of capital); needs a price stop."),
    s("market | limit PRICE | stop TRIGGER [limit PRICE]", "How the order is priced (market when absent)."),
    s("as LEG", "Name of the position, used by exits, events and functions."),
    s("group GROUP [all_or_none]", "Joins legs into a group; all_or_none closes the filled ones when another is rejected."),
    s("product PRODUCT", "Product of this order."),
    s("validity day|ioc", "Day (default) or immediate or cancel."),
    s("after LEG filled", "Sent only once the other leg filled."),
    s("cancel_after DURATION", "Cancel an unfilled limit or stop entry after this long."),
    s("stop_loss SPEC", "Stop: N points, P% of entry, AMOUNT inr, or at PRICE [follow]."),
    s("target SPEC [qty P%]", "Target; several targets close parts, the last one the rest."),
    s("trail SPEC [step SPEC] [after SPEC]", "Trailing stop from the best price, in steps, once in profit."),
    s("exit_at HH:MM", "Close the leg at this time."),
    s("on_close SERIES", "Check stops and targets only when a bar of the series closes."),
    s("tag \"TEXT\"", "Text carried to the order."),
];

#[rustfmt::skip]
const SCHEDULE: &[SyntaxEntry] = &[
    s("days mon, tue, ...", "Trade only on these weekdays."),
    s("entries HH:MM to HH:MM", "New entries only in this window; exits are always allowed."),
    s("square_off HH:MM", "Close every leg at this time."),
    s("skip|only expiry_day of UNDERLYING", "Skip expiry days, or trade only on them."),
    s("skip dates YYYY-MM-DD, ...", "Do not trade on these dates."),
];

#[rustfmt::skip]
const RISK: &[SyntaxEntry] = &[
    s("max_loss_day AMOUNT|P%", "A loss this large in a day is a breach (marked to market)."),
    s("max_profit_day AMOUNT|P%", "A profit this large in a day is a breach."),
    s("max_loss_total AMOUNT|P%", "A loss this large since the start is a breach."),
    s("max_trades_day N", "At most N entries a day."),
    s("max_open_legs N", "At most N legs open at once."),
    s("max_consecutive_losses N", "N losing exits in a row is a breach."),
    s("cooldown DURATION after loss", "No entry for this long after a losing exit."),
    s("lock_profit KEEP after REACH", "Once the day's profit reaches REACH, falling back to KEEP is a breach."),
    s("trail_profit STEP per EVERY", "Raise the locked profit by STEP for each further EVERY of profit."),
    s("on_breach stop_day|stop_entries|stop_strategy", "What a breach does (stop_day when absent)."),
];

#[rustfmt::skip]
const INDICATOR: &[SyntaxEntry] = &[
    s("indicator \"NAME\"", "First line of an indicator: a chart drawing instead of a strategy; `chart` is the chart's series."),
    s("overlay | pane", "Draw on the price pane or in a pane of its own (pane when absent)."),
    s("series NAME = chart every TIMEFRAME", "Bars of the chart's instrument at a longer timeframe, a whole multiple of the chart's."),
    s("input NAME = #rrggbb", "A color the user can change."),
    s("plot EXPR \"TITLE\" [color COLOR] [width 1-4] [style line|step|histogram|columns|circles|area|crosses] [precision N]", "Draw a value on every bar; na leaves a gap."),
    s("hline VALUE \"TITLE\" [color COLOR] [style solid|dashed|dotted]", "A horizontal line at a constant or input."),
    s("fill EDGE, EDGE [color COLOR] [opacity P%]", "Shade between two plots or lines (by title) or values."),
    s("marker CONDITION \"TEXT\" [shape triangle_up|triangle_down|circle|square|cross|label] [at above|below|value EXPR] [color COLOR]", "Mark the bars where the condition holds."),
    s("background CONDITION [color COLOR] [opacity P%]", "Tint the bars where the condition holds."),
    s("#rrggbb | gold | blue | purple | orange | teal | grey | green | red", "Colors; a color can come from an if expression."),
    s("use indicator \"NAME\" version N as ALIAS", "In a strategy: read a saved indicator's plots with ALIAS.plot(\"TITLE\") and markers with ALIAS.marker(\"TEXT\")."),
];

fn returns(r: Returns) -> String {
    match r {
        Returns::Number => "number".to_owned(),
        Returns::Percent => "percent".to_owned(),
        Returns::Bool => "bool".to_owned(),
        Returns::Time => "time".to_owned(),
        Returns::Date => "date".to_owned(),
        Returns::Instrument => "instrument".to_owned(),
        Returns::SameAsFirst => "same as the first argument".to_owned(),
        Returns::Universe => "universe".to_owned(),
        Returns::Record(fields) => format!("record: {}", fields.join(", ")),
    }
}

fn function(f: &FnSpec) -> FunctionView {
    let params: Vec<ParamView> = f
        .params
        .iter()
        .map(|p| ParamView {
            name: p.name,
            kind: p.kind,
            default: p
                .default
                .map(crate::printer::number)
                .or(p.default_text.map(|t| format!("\"{t}\""))),
            choices: p.choices.to_vec(),
        })
        .collect();
    let mut names: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            if p.can_omit() {
                format!("[{}]", p.name)
            } else {
                p.name.to_owned()
            }
        })
        .collect();
    if f.variadic {
        names.push("...".to_owned());
    }
    FunctionView {
        name: f.name,
        category: f.category,
        params,
        variadic: f.variadic,
        returns: returns(f.returns),
        stateful: f.stateful,
        warmup: f.warmup,
        doc: f.doc,
        example: f.example,
        signature: format!("{}({})", f.name, names.join(", ")),
    }
}

/// The catalog with the given checker limits.
pub fn language(limits: &Limits) -> LanguageCatalog {
    LanguageCatalog {
        language: LANGUAGE,
        keywords: crate::parser::RESERVED.to_vec(),
        declarations: DECLARATIONS.to_vec(),
        events: EVENTS.to_vec(),
        statements: STATEMENTS.to_vec(),
        order_options: ORDER_OPTIONS.to_vec(),
        schedule: SCHEDULE.to_vec(),
        risk: RISK.to_vec(),
        indicator: INDICATOR.to_vec(),
        exit_reasons: ExitReason::ALL.iter().map(|r| r.word()).collect(),
        types: TypeName::ALL.iter().map(|t| t.word()).collect(),
        bar_fields: BAR_FIELDS.iter().map(|(n, d)| s(n, d)).collect(),
        functions: FUNCTIONS.iter().map(function).collect(),
        diagnostics: DIAGNOSTICS.to_vec(),
        limits: limits.clone(),
    }
}

// Findings only a trading strategy can give
const STRATEGY_FINDINGS: &[&str] = &[
    "after_same_leg",
    "all_or_none_needs_group",
    "cancel_after_market",
    "capital_not_positive",
    "duplicate_block",
    "duplicate_day",
    "duplicate_member",
    "duplicate_option",
    "duplicate_setting",
    "duplicate_strategy",
    "empty_window",
    "entries_after_square_off",
    "expects_leg",
    "expiry_cycle_not_listed",
    "follow_needs_at",
    "future_weekly",
    "group_scope_conflict",
    "group_spec_kind",
    "indicator_has_errors",
    "instrument_retired",
    "invalid_key",
    "invalid_tag",
    "leg_needs_member",
    "leg_scope_conflict",
    "lock_above_trigger",
    "lots_not_whole",
    "member_outside_event",
    "mixed_universes",
    "needs_capital",
    "needs_intraday_series",
    "needs_plot",
    "no_rules",
    "no_square_off",
    "not_a_selector",
    "not_a_set",
    "not_a_universe",
    "not_an_index",
    "not_an_instrument",
    "not_an_underlying",
    "not_in_strategy",
    "not_per_member",
    "notify_placeholder",
    "price_not_positive",
    "risk_size_needs_price_stop",
    "risk_size_needs_stop",
    "size_not_positive",
    "spec_needs_unit",
    "spec_not_positive",
    "target_rest_not_last",
    "time_not_fixed",
    "trail_profit_needs_lock",
    "uneven_clocks",
    "universe_outside_loop",
    "unknown_exit_reason",
    "unknown_indicator",
    "unknown_instrument",
    "unknown_leg",
    "unknown_method",
    "unknown_plot",
    "unknown_product",
    "unknown_weekday",
    "var_needs_member",
];

/// The part of the catalog an indicator can use.
pub fn indicator_language(limits: &Limits) -> LanguageCatalog {
    let starts = |entries: &mut Vec<SyntaxEntry>, words: &[&str]| {
        entries.retain(|e| {
            let first = e.syntax.split([' ', '.']).next().unwrap_or_default();
            words.contains(&first)
        });
    };
    let mut c = language(limits);
    starts(
        &mut c.declarations,
        &["description", "input", "let", "define", "var", "on"],
    );
    starts(&mut c.events, &["bar"]);
    starts(&mut c.statements, &["set", "if"]);
    c.statements.extend(
        STATEMENTS
            .iter()
            .filter(|e| e.syntax.starts_with("for NAME in A to B")),
    );
    c.order_options.clear();
    c.schedule.clear();
    c.risk.clear();
    c.exit_reasons.clear();
    c.indicator.retain(|e| !e.syntax.starts_with("use "));
    c.functions = FUNCTIONS
        .iter()
        .filter(|f| crate::compile::in_indicator(f))
        .map(function)
        .collect();
    c.diagnostics
        .retain(|d| !STRATEGY_FINDINGS.contains(&d.code));
    c
}
