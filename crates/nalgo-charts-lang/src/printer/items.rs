//! Top-level items, timeframes and events.

use std::fmt::Write as _;

#[cfg(feature = "strategy")]
use super::market::{print_strategy_item, strategy_event_text};
use super::{body, comment, expr, quote};
use crate::tree::{Event, Item, MarkerAt, Timeframe};

pub(super) fn print_item(out: &mut String, item: &Item) {
    match item {
        Item::Comment { text } => comment(out, 0, text),
        Item::Description { text, .. } => {
            let _ = writeln!(out, "description {}", quote(text));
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
            #[cfg(feature = "strategy")]
            if let Some(per) = &var.per {
                let _ = write!(out, " per {per}");
            }
            out.push('\n');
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
        Item::Rule(rule) => {
            let _ = write!(out, "on {}", event_text(&rule.event));
            out.push('\n');
            if let Some(when) = &rule.when {
                let _ = writeln!(out, "  when {}", expr(when));
            }
            body(out, 1, &rule.body);
            out.push_str("end\n");
        }
        #[cfg(feature = "strategy")]
        _ => print_strategy_item(out, item),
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

/// The event after `on`.
pub fn event_text(event: &Event) -> String {
    match event {
        Event::Bar { series } => format!("bar {series}"),
        #[cfg(feature = "strategy")]
        _ => strategy_event_text(event),
    }
}
