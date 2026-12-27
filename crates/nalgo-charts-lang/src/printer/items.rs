//! Top-level items, selectors, timeframes, the schedule and risk blocks, and events.

use std::fmt::Write as _;

use super::{body, comment, expr, number, quote};
use crate::tree::{
    Event, Expiry, ExprKind, Item, MarkerAt, PremiumSide, Right, RiskEntry, ScheduleEntry, Strike,
    Timeframe, UnaryOp, UniverseSource,
};

pub(super) fn print_item(out: &mut String, item: &Item) {
    match item {
        Item::Comment { text } => comment(out, 0, text),
        Item::Description { text, .. } => {
            let _ = writeln!(out, "description {}", quote(text));
        }
        Item::Capital { value, .. } => {
            let _ = writeln!(out, "capital {}", expr(value));
        }
        Item::Product { product, .. } => {
            let _ = writeln!(out, "product {}", product.word());
        }
        Item::Input(input) => {
            let _ = write!(out, "input {} = {}", input.name, expr(&input.default));
            for (word, bound) in [
                ("min", &input.min),
                ("max", &input.max),
                ("step", &input.step),
            ] {
                if let Some(bound) = bound {
                    let _ = write!(out, " {word} {}", expr(bound));
                }
            }
            if !input.choices.is_empty() {
                let choices: Vec<String> = input.choices.iter().map(|c| quote(c)).collect();
                let _ = write!(out, " choices {}", choices.join(", "));
            }
            out.push('\n');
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
        Item::Series {
            name,
            source,
            timeframe,
            ..
        } => {
            let _ = writeln!(
                out,
                "series {name} = {source} every {}",
                timeframe_text(*timeframe)
            );
        }
        Item::Let { name, value, .. } => {
            let _ = writeln!(out, "let {name} = {}", expr(value));
        }
        Item::Define {
            name, params, body, ..
        } => {
            let _ = writeln!(out, "define {name}({}) = {}", params.join(", "), expr(body));
        }
        Item::Var(var) => {
            let _ = write!(out, "var {}", var.name);
            if let Some(ty) = var.ty {
                let _ = write!(out, ": {}", ty.word());
            }
            let _ = write!(out, " = {}", expr(&var.initial));
            if var.daily {
                out.push_str(" daily");
            }
            if let Some(per) = &var.per {
                let _ = write!(out, " per {per}");
            }
            out.push('\n');
        }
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
        Item::Placement { placement, .. } => {
            let _ = writeln!(out, "{}", placement.word());
        }
        Item::Plot(plot) => {
            let _ = write!(out, "plot {} {}", expr(&plot.value), quote(&plot.title));
            if let Some(color) = &plot.color {
                let _ = write!(out, " color {}", expr(color));
            }
            if let Some(width) = plot.width {
                let _ = write!(out, " width {width}");
            }
            if let Some(style) = plot.style {
                let _ = write!(out, " style {}", style.word());
            }
            if let Some(precision) = plot.precision {
                let _ = write!(out, " precision {precision}");
            }
            out.push('\n');
        }
        Item::Hline(hline) => {
            let _ = write!(out, "hline {} {}", expr(&hline.value), quote(&hline.title));
            if let Some(color) = &hline.color {
                let _ = write!(out, " color {}", expr(color));
            }
            if let Some(style) = hline.style {
                let _ = write!(out, " style {}", style.word());
            }
            out.push('\n');
        }
        Item::Fill(fill) => {
            let _ = write!(out, "fill {}, {}", expr(&fill.from), expr(&fill.to));
            if let Some(color) = &fill.color {
                let _ = write!(out, " color {}", expr(color));
            }
            if let Some(opacity) = &fill.opacity {
                let _ = write!(out, " opacity {}", expr(opacity));
            }
            out.push('\n');
        }
        Item::Marker(marker) => {
            let _ = write!(
                out,
                "marker {} {}",
                expr(&marker.condition),
                quote(&marker.text)
            );
            if let Some(shape) = marker.shape {
                let _ = write!(out, " shape {}", shape.word());
            }
            match &marker.at {
                Some(MarkerAt::Above) => out.push_str(" at above"),
                Some(MarkerAt::Below) => out.push_str(" at below"),
                Some(MarkerAt::Value { value }) => {
                    let _ = write!(out, " at value {}", expr(value));
                }
                None => {}
            }
            if let Some(color) = &marker.color {
                let _ = write!(out, " color {}", expr(color));
            }
            out.push('\n');
        }
        Item::Background(background) => {
            let _ = write!(out, "background {}", expr(&background.condition));
            if let Some(color) = &background.color {
                let _ = write!(out, " color {}", expr(color));
            }
            if let Some(opacity) = &background.opacity {
                let _ = write!(out, " opacity {}", expr(opacity));
            }
            out.push('\n');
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
        Item::Rule(rule) => {
            let _ = write!(out, "on {}", event_text(&rule.event));
            out.push('\n');
            if let Some(when) = &rule.when {
                let _ = writeln!(out, "  when {}", expr(when));
            }
            body(out, 1, &rule.body);
            out.push_str("end\n");
        }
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

/// A timeframe as written after `every`.
pub fn timeframe_text(timeframe: Timeframe) -> String {
    match timeframe {
        Timeframe::TICK => "tick".to_owned(),
        Timeframe::Ticks { n } => format!("{n}t"),
        Timeframe::Millis { n } => format!("{n}ms"),
        Timeframe::Seconds { n } => format!("{n}s"),
        Timeframe::Minutes { n } => format!("{n}m"),
        Timeframe::Hours { n } => format!("{n}h"),
        Timeframe::Days { n } => format!("{n}d"),
        Timeframe::Weeks { n } => format!("{n}w"),
        Timeframe::Months { n } => format!("{n}mo"),
        Timeframe::Years { n } => format!("{n}y"),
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

/// The event after `on`.
pub fn event_text(event: &Event) -> String {
    match event {
        Event::Bar { series } => format!("bar {series}"),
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
    }
}
