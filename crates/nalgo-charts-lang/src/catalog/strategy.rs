//! The syntax only a strategy has, and the catalog of the whole language.

use super::FUNCTIONS;
use super::codes::{DIAGNOSTICS, STRATEGY_DIAGNOSTICS};
use super::language::{LanguageCatalog, SyntaxEntry, function, s, shared_language};
use crate::compile::Limits;
use crate::tree::{ExitReason, TypeName};

#[rustfmt::skip]
const DECLARATIONS: &[SyntaxEntry] = &[
    s("strategy \"NAME\"", "First line: the strategy's title."),
    s("capital AMOUNT", "Money the strategy works with; sizes by capital and risk percent use it."),
    s("product intraday|delivery|carryforward|mtf", "Default product of orders (intraday when absent)."),
    s("instrument NAME = \"KEY\"", "One instrument by its key, such as ACME.X."),
    s("future NAME = UNDERLYING expiry monthly N|nearest N|date D", "The future picked when an order or resolve uses it."),
    s("option NAME = UNDERLYING expiry weekly N|monthly N|nearest N|date D strike SELECTOR call|put", "The option picked when an order or resolve uses it; kept while its leg is open."),
    s("universe NAME = members \"INDEX KEY\" | \"KEY\", \"KEY\"", "A set of instruments: an index's members (refreshed daily) or a fixed list."),
    s("series NAME = SOURCE every tick|Nm|Nh|1d|1w|1mo", "Bars of an instrument, selector or universe."),
    s("schedule ... end", "When the strategy trades and squares off."),
    s("risk ... end", "Strategy-wide limits and what a breach does."),
    s("var NAME [: TYPE] = INITIAL [daily] per UNIVERSE", "A value remembered for each member of a universe."),
];

#[rustfmt::skip]
const EVENTS: &[SyntaxEntry] = &[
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
    s("protect GROUP [stop_loss SPEC] [target SPEC] [trail SPEC]", "Exit the whole group at a combined loss or profit (money or percent of entry value)."),
    s("resolve SELECTOR", "Pick the selector's contract again now."),
    s("notify \"TEXT {EXPR}\"", "Send a notification; braces hold values."),
    s("stop_entries", "Allow no more entries today."),
    s("stop_strategy", "Close every leg and end the run."),
    s("for NAME in UNIVERSE ... end", "Run the body once per member, in order."),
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
    s("stop_loss SPEC", "Stop: N points, P% of entry, AMOUNT money, or at PRICE [follow]."),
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
const USES: &[SyntaxEntry] = &[
    s("use indicator \"NAME\" version N as ALIAS", "In a strategy: read a saved indicator's plots with ALIAS.plot(\"TITLE\") and markers with ALIAS.marker(\"TEXT\")."),
];

/// The catalog of the whole language, strategies included, with the given checker limits.
pub fn language(limits: &Limits) -> LanguageCatalog {
    let mut c = shared_language(limits);
    c.declarations.extend(DECLARATIONS);
    c.events.extend(EVENTS);
    c.statements.extend(STATEMENTS);
    c.order_options = ORDER_OPTIONS.to_vec();
    c.schedule = SCHEDULE.to_vec();
    c.risk = RISK.to_vec();
    c.indicator.extend(USES);
    c.exit_reasons = ExitReason::ALL.iter().map(|r| r.word()).collect();
    c.types = TypeName::ALL.iter().map(|t| t.word()).collect();
    c.functions = FUNCTIONS.iter().map(function).collect();
    c.diagnostics = [DIAGNOSTICS, STRATEGY_DIAGNOSTICS].concat();
    c.diagnostics.sort_unstable_by_key(|d| d.code);
    c
}
