//! Rules and their events, the schedule and the risk block.

use super::decls::parse_date;
use super::{Compiler, Scope, Symbol};
use crate::catalog::Func;
use crate::diag::Span;
use crate::ir::{Arg, EventIr, Ex, LegSel, RiskIr, RuleIr, ScheduleIr, Ty, Value};
use crate::tree::{Event, Expr, Item, RiskEntry, Rule, ScheduleEntry};

/// Grace of `on time` when none is written: a start up to a minute late still fires it.
const DEFAULT_GRACE: i64 = 60;

/// Whether a time expression is fixed for the whole day: constants, inputs, `open()`, `close()`.
pub(crate) fn day_constant(ex: &Ex) -> bool {
    match ex {
        Ex::Const(_) | Ex::Instrument(_) => true,
        Ex::Unary(_, a) => day_constant(a),
        Ex::Binary(_, a, b) => day_constant(a) && day_constant(b),
        Ex::If(c, a, b) => day_constant(c) && day_constant(a) && day_constant(b),
        Ex::Call {
            func: Func::Open | Func::Close,
            args,
        } => args
            .iter()
            .all(|a| matches!(a, Arg::Absent | Arg::Value(Ex::Instrument(_)))),
        _ => false,
    }
}

impl Compiler<'_> {
    pub(crate) fn compile_blocks(&mut self) {
        let tree = self.tree;
        for (index, item) in tree.items.iter().enumerate() {
            self.push(format!("items[{index}]"));
            match item {
                Item::Rule(rule) => self.rule(index, rule),
                Item::Schedule { entries, .. } => self.schedule(entries),
                Item::Risk { entries, .. } => self.risk(entries),
                _ => {}
            }
            self.pop();
        }
    }

    fn rule(&mut self, index: usize, rule: &Rule) {
        self.rule_item = index;
        self.rule_orders = 0;
        let member = self.rule_member(rule).flatten();
        let scope = Scope {
            locals: Vec::new(),
            bound: member.into_iter().collect(),
            member,
        };
        self.push("event");
        let event = self.event(&rule.event, rule.span);
        self.pop();
        let guard = rule.when.as_ref().map(|w| {
            self.push("when");
            let guard = self.typed(w, Ty::Bool, "`when`", &scope);
            self.pop();
            guard
        });
        let body = self.body(&rule.body, &scope);
        if let Some(event) = event {
            self.rules.push(RuleIr {
                event,
                guard,
                body,
                member_universe: member,
                span: rule.span,
            });
        }
    }

    fn event(&mut self, event: &Event, span: Span) -> Option<EventIr> {
        let scope = Scope::default();
        if self.is_indicator() && !matches!(event, Event::Bar { .. }) {
            self.error(
                "not_in_indicator",
                "an indicator's rules run on bars: `on bar chart` or `on bar` of a series built from the chart",
                span,
            );
            return None;
        }
        Some(match event {
            Event::Bar { series } => match self.resolve(series, &scope) {
                Some(Symbol::Series(s)) => EventIr::Bar(s),
                _ => {
                    self.error(
                        "unknown_series",
                        format!("`{series}` is not a series"),
                        span,
                    );
                    return None;
                }
            },
            Event::Tick { instrument } => match self.resolve(instrument, &scope) {
                Some(Symbol::Instrument(i)) => EventIr::Tick(i),
                _ => {
                    self.error("not_an_instrument", format!("`on tick` names an instrument or selector; `{instrument}` is not one (for a universe, use a series every tick)"), span);
                    return None;
                }
            },
            Event::Time { at, grace } => {
                let at = self.day_time(at, "the time")?;
                let grace = grace.map_or(DEFAULT_GRACE, |g| g.seconds());
                if !(0..86_400).contains(&grace) {
                    self.error("out_of_range", "grace is less than a day", span);
                }
                EventIr::Time { at, grace }
            }
            Event::Every { every } => {
                let seconds = every.seconds();
                if !(1..86_400).contains(&seconds) {
                    self.error(
                        "invalid_duration",
                        "`every` takes a duration from 1s to less than a day",
                        span,
                    );
                    return None;
                }
                EventIr::Every(seconds)
            }
            Event::Start => EventIr::Start,
            Event::DayStart => EventIr::DayStart,
            Event::DayEnd => EventIr::DayEnd,
            Event::Breach => EventIr::Breach,
            Event::Fill { leg } => EventIr::Fill(self.leg_sel(leg, span)?),
            Event::Exit { leg, reason } => EventIr::Exit(self.leg_sel(leg, span)?, *reason),
            Event::Reject { leg } => EventIr::Reject(self.leg_sel(leg, span)?),
            Event::Cancel { leg } => EventIr::Cancel(self.leg_sel(leg, span)?),
        })
    }

    fn leg_sel(&mut self, name: &str, span: Span) -> Option<LegSel> {
        if name == "any" {
            return Some(LegSel::Any);
        }
        match self.resolve(name, &Scope::default()) {
            Some(Symbol::Leg(l)) => Some(LegSel::Leg(l)),
            Some(Symbol::Group(g)) => Some(LegSel::Group(g)),
            Some(other) => {
                self.error(
                    "expects_leg",
                    format!(
                        "`{name}` is {}; leg events name a leg, a group or any",
                        other.kind()
                    ),
                    span,
                );
                None
            }
            None => {
                self.unknown_leg(name, span);
                None
            }
        }
    }

    /// A time of day fixed for the day.
    fn day_time(&mut self, e: &Expr, what: &str) -> Option<Ex> {
        let l = self.lower(e, &Scope::default());
        if !self.expect(&l, Ty::Time, what, e.span) {
            return None;
        }
        if !day_constant(&l.ex) {
            self.error("time_not_fixed", format!("{what} must be fixed for the day: a time, an input, or open() or close() plus or minus a duration"), e.span);
            return None;
        }
        Some(l.ex)
    }

    fn schedule(&mut self, entries: &[ScheduleEntry]) {
        let mut seen: Vec<&'static str> = Vec::new();
        let mut schedule = ScheduleIr::default();
        for (i, entry) in entries.iter().enumerate() {
            self.push(format!("entries[{i}]"));
            let (what, span) = match entry {
                ScheduleEntry::Comment { .. } => {
                    self.pop();
                    continue;
                }
                ScheduleEntry::Days { days, span } => {
                    for (j, d) in days.iter().enumerate() {
                        if days[..j].contains(d) {
                            self.warn(
                                "duplicate_day",
                                format!("{} is listed twice", d.word()),
                                *span,
                            );
                        }
                    }
                    if days.is_empty() {
                        self.error("out_of_range", "list at least one day", *span);
                    }
                    schedule.days = days.clone();
                    ("days", *span)
                }
                ScheduleEntry::Entries { from, to, span } => {
                    let from = self.day_time(from, "the start of the entry window");
                    let to = self.day_time(to, "the end of the entry window");
                    if let (Some(Ex::Const(Value::Time(a))), Some(Ex::Const(Value::Time(b)))) =
                        (&from, &to)
                        && a >= b
                    {
                        self.error(
                            "empty_window",
                            "the entry window ends before it starts",
                            *span,
                        );
                    }
                    if let (Some(from), Some(to)) = (from, to) {
                        schedule.entries = Some((from, to));
                    }
                    ("entries", *span)
                }
                ScheduleEntry::SquareOff { at, span } => {
                    schedule.square_off = self.day_time(at, "square_off");
                    ("square_off", *span)
                }
                ScheduleEntry::ExpiryDay { only, of, span } => {
                    match self.resolve(of, &Scope::default()) {
                        Some(Symbol::Instrument(i)) => schedule.expiry_day = Some((*only, i)),
                        _ => self.error(
                            "not_an_instrument",
                            format!("`{of}` is not an instrument or selector"),
                            *span,
                        ),
                    }
                    ("expiry_day", *span)
                }
                ScheduleEntry::SkipDates { dates, span } => {
                    for date in dates {
                        match parse_date(date) {
                            Some(d) => schedule.skip_dates.push(d),
                            None => self.error(
                                "invalid_date",
                                format!("`{date}` is not a date (YYYY-MM-DD)"),
                                *span,
                            ),
                        }
                    }
                    ("skip dates", *span)
                }
            };
            if seen.contains(&what) {
                self.error(
                    "duplicate_setting",
                    format!("`{what}` is given twice in the schedule"),
                    span,
                );
            }
            seen.push(what);
            self.pop();
        }
        if let (Some((_, Ex::Const(Value::Time(to)))), Some(Ex::Const(Value::Time(off)))) =
            (&schedule.entries, &schedule.square_off)
            && to > off
        {
            self.warn(
                "entries_after_square_off",
                "the entry window ends after square_off, so late entries are squared off at once",
                Span::default(),
            );
        }
        self.schedule = schedule;
    }

    /// A fixed amount of money, or a percent of capital.
    fn money(&mut self, e: &Expr, what: &str, allow_zero: bool) -> Option<f64> {
        let l = self.lower(e, &Scope::default());
        let value = match (l.ty, l.value()) {
            (Ty::Any, _) => return None,
            (Ty::Number, Some(Value::Num(n))) => *n,
            (Ty::Percent, Some(Value::Num(p))) => match self.capital {
                Some(capital) => p * capital,
                None => {
                    self.error(
                        "needs_capital",
                        format!("{what} as a percent is of `capital`; declare capital first"),
                        e.span,
                    );
                    return None;
                }
            },
            (Ty::Number | Ty::Percent, _) => {
                self.error(
                    "not_constant",
                    format!("{what} must be a fixed amount"),
                    e.span,
                );
                return None;
            }
            (other, _) => {
                self.error(
                    "type_mismatch",
                    format!(
                        "{what} is money or a percent of capital, found {}",
                        other.name()
                    ),
                    e.span,
                );
                return None;
            }
        };
        if value < 0.0 || value == 0.0 && !allow_zero {
            self.error("out_of_range", format!("{what} must be above zero"), e.span);
            return None;
        }
        Some(value)
    }

    fn risk(&mut self, entries: &[RiskEntry]) {
        let mut risk = RiskIr::default();
        let mut seen: Vec<String> = Vec::new();
        let mut trail_span = None;
        for (i, entry) in entries.iter().enumerate() {
            self.push(format!("entries[{i}]"));
            let (what, span) = match entry {
                RiskEntry::Comment { .. } => {
                    self.pop();
                    continue;
                }
                RiskEntry::Limit { limit, value, span } => {
                    let amount = if limit.is_money() {
                        self.money(value, limit.word(), false)
                    } else {
                        self.const_count(value, limit.word(), 1, 100_000)
                            .map(|n| n as f64)
                    };
                    if let Some(amount) = amount {
                        risk.limits.push((*limit, amount));
                    }
                    (limit.word().to_owned(), *span)
                }
                RiskEntry::Cooldown { wait, span } => {
                    if wait.seconds() <= 0 {
                        self.error(
                            "invalid_duration",
                            "cooldown needs a duration above zero",
                            *span,
                        );
                    }
                    risk.cooldown = Some(wait.seconds());
                    ("cooldown".to_owned(), *span)
                }
                RiskEntry::LockProfit { lock, after, span } => {
                    let lock_v = self.money(lock, "the locked profit", true);
                    let after_v = self.money(after, "the profit that starts the lock", false);
                    if let (Some(l), Some(a)) = (lock_v, after_v) {
                        if l > a {
                            self.error(
                                "lock_above_trigger",
                                "the locked profit cannot be above the profit that starts the lock",
                                *span,
                            );
                        }
                        risk.lock_profit = Some((l, a));
                    }
                    ("lock_profit".to_owned(), *span)
                }
                RiskEntry::TrailProfit { step, per, span } => {
                    let step_v = self.money(step, "the trail step", false);
                    let per_v = self.money(per, "the profit per step", false);
                    if let (Some(s), Some(p)) = (step_v, per_v) {
                        risk.trail_profit = Some((s, p));
                    }
                    trail_span = Some(*span);
                    ("trail_profit".to_owned(), *span)
                }
                RiskEntry::OnBreach { action, span } => {
                    risk.on_breach = *action;
                    ("on_breach".to_owned(), *span)
                }
            };
            if seen.contains(&what) {
                self.error(
                    "duplicate_setting",
                    format!("`{what}` is given twice in the risk block"),
                    span,
                );
            }
            seen.push(what);
            self.pop();
        }
        if let Some(span) = trail_span
            && !seen.iter().any(|s| s == "lock_profit")
        {
            self.error(
                "trail_profit_needs_lock",
                "trail_profit raises a profit lock; add lock_profit",
                span,
            );
        }
        self.risk = risk;
    }
}
