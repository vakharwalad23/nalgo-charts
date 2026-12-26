//! The items and events of a strategy: selectors, universes, the schedule and risk blocks.

use std::fmt::Write as _;

use super::{comment, expr, number, quote};
use crate::tree::{
    Event, Expiry, ExprKind, Item, PremiumSide, Right, RiskEntry, ScheduleEntry, Strike, UnaryOp,
    UniverseSource,
};

pub(super) fn print_strategy_item(out: &mut String, item: &Item) {
    match item {
        Item::Capital { value, .. } => {
            let _ = writeln!(out, "capital {}", expr(value));
        }
        Item::Product { product, .. } => {
            let _ = writeln!(out, "product {}", product.word());
        }
        Item::Instrument { name, key, .. } => {
            let _ = writeln!(out, "instrument {name} = {}", quote(key));
        }
        Item::Future {
            name,
            underlying,
            expiry,
            ..
        } => {
            let _ = writeln!(out, "future {name} = {underlying} {}", expiry_text(expiry));
        }
        Item::Option {
            name,
            underlying,
            expiry,
            strike,
            right,
            ..
        } => {
            let right = match right {
                Right::Call => "call",
                Right::Put => "put",
            };
            let _ = writeln!(
                out,
                "option {name} = {underlying} {} strike {} {right}",
                expiry_text(expiry),
                strike_text(strike)
            );
        }
        Item::Universe { name, source, .. } => match source {
            UniverseSource::Members { index } => {
                let _ = writeln!(out, "universe {name} = members {}", quote(index));
            }
            UniverseSource::List { keys } => {
                let keys: Vec<String> = keys.iter().map(|k| quote(k)).collect();
                let _ = writeln!(out, "universe {name} = {}", keys.join(", "));
            }
        },
        Item::Schedule { entries, .. } => {
            out.push_str("schedule\n");
            for entry in entries {
                schedule_entry(out, entry);
            }
            out.push_str("end\n");
        }
        Item::Risk { entries, .. } => {
            out.push_str("risk\n");
            for entry in entries {
                risk_entry(out, entry);
            }
            out.push_str("end\n");
        }
        Item::UseIndicator {
            name,
            version,
            alias,
            ..
        } => {
            let _ = writeln!(
                out,
                "use indicator {} version {version} as {alias}",
                quote(name)
            );
        }
        _ => {}
    }
}

pub(super) fn strategy_event_text(event: &Event) -> String {
    match event {
        Event::Tick { instrument } => format!("tick {instrument}"),
        Event::Time { at, grace } => match grace {
            Some(g) => format!("time {} grace {}{}", expr(at), g.value, g.unit.suffix()),
            None => format!("time {}", expr(at)),
        },
        Event::Every { every } => format!("every {}{}", every.value, every.unit.suffix()),
        Event::Start => "start".to_owned(),
        Event::DayStart => "day_start".to_owned(),
        Event::DayEnd => "day_end".to_owned(),
        Event::Fill { leg } => format!("fill {leg}"),
        Event::Exit { leg, reason } => match reason {
            Some(r) => format!("exit {leg} reason {}", r.word()),
            None => format!("exit {leg}"),
        },
        Event::Reject { leg } => format!("reject {leg}"),
        Event::Cancel { leg } => format!("cancel {leg}"),
        Event::Breach => "breach".to_owned(),
        Event::Bar { series } => format!("bar {series}"),
    }
}

/// `expiry weekly 0` and the like.
pub fn expiry_text(expiry: &Expiry) -> String {
    match expiry {
        Expiry::Weekly { n } => format!("expiry weekly {n}"),
        Expiry::Monthly { n } => format!("expiry monthly {n}"),
        Expiry::Nearest { n } => format!("expiry nearest {n}"),
        Expiry::Date { date } => format!("expiry date {date}"),
    }
}

/// The strike selector after `strike`.
pub fn strike_text(strike: &Strike) -> String {
    match strike {
        Strike::Atm { offset } => match &offset.kind {
            ExprKind::Number { value } if *value == 0.0 => "atm".to_owned(),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => format!("atm - {}", expr(operand)),
            ExprKind::Number { value } if *value < 0.0 => format!("atm - {}", number(-value)),
            _ => format!("atm + {}", expr(offset)),
        },
        Strike::Itm { n } => format!("itm {}", expr(n)),
        Strike::Otm { n } => format!("otm {}", expr(n)),
        Strike::Points { value } => format!("points {}", expr(value)),
        Strike::Percent { value } => format!("percent {}", expr(value)),
        Strike::Strike { value } => expr(value),
        Strike::Delta { value } => format!("delta {}", expr(value)),
        Strike::Premium { value, side } => match side {
            Some(PremiumSide::Below) => format!("premium below {}", expr(value)),
            Some(PremiumSide::Above) => format!("premium above {}", expr(value)),
            None => format!("premium {}", expr(value)),
        },
    }
}

fn schedule_entry(out: &mut String, entry: &ScheduleEntry) {
    match entry {
        ScheduleEntry::Comment { text } => comment(out, 1, text),
        ScheduleEntry::Days { days, .. } => {
            let days: Vec<&str> = days.iter().map(|d| d.word()).collect();
            let _ = writeln!(out, "  days {}", days.join(", "));
        }
        ScheduleEntry::Entries { from, to, .. } => {
            let _ = writeln!(out, "  entries {} to {}", expr(from), expr(to));
        }
        ScheduleEntry::SquareOff { at, .. } => {
            let _ = writeln!(out, "  square_off {}", expr(at));
        }
        ScheduleEntry::ExpiryDay { only, of, .. } => {
            let word = if *only { "only" } else { "skip" };
            let _ = writeln!(out, "  {word} expiry_day of {of}");
        }
        ScheduleEntry::SkipDates { dates, .. } => {
            let _ = writeln!(out, "  skip dates {}", dates.join(", "));
        }
    }
}

fn risk_entry(out: &mut String, entry: &RiskEntry) {
    match entry {
        RiskEntry::Comment { text } => comment(out, 1, text),
        RiskEntry::Limit { limit, value, .. } => {
            let _ = writeln!(out, "  {} {}", limit.word(), expr(value));
        }
        RiskEntry::Cooldown { wait, .. } => {
            let _ = writeln!(
                out,
                "  cooldown {}{} after loss",
                wait.value,
                wait.unit.suffix()
            );
        }
        RiskEntry::LockProfit { lock, after, .. } => {
            let _ = writeln!(out, "  lock_profit {} after {}", expr(lock), expr(after));
        }
        RiskEntry::TrailProfit { step, per, .. } => {
            let _ = writeln!(out, "  trail_profit {} per {}", expr(step), expr(per));
        }
        RiskEntry::OnBreach { action, .. } => {
            let _ = writeln!(out, "  on_breach {}", action.word());
        }
    }
}
