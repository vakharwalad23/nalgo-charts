//! Statements, orders and their exit options.

use std::fmt::Write as _;

use super::{comment, expr, pad, quote};
use crate::tree::{
    Change, ExitKind, ExitSpec, ExitTarget, Order, Price, QuantityKind, SizeKind, Stmt, Trail,
    Validity,
};

pub(super) fn body(out: &mut String, indent: usize, stmts: &[Stmt]) {
    for stmt in stmts {
        print_stmt(out, indent, stmt);
    }
}

fn line(out: &mut String, indent: usize, text: &str) {
    pad(out, indent);
    out.push_str(text);
    out.push('\n');
}

fn print_stmt(out: &mut String, indent: usize, stmt: &Stmt) {
    match stmt {
        Stmt::Comment { text } => comment(out, indent, text),
        Stmt::Order(order) => print_order(out, indent, order),
        Stmt::Exit {
            target, limit, qty, ..
        } => {
            let mut text = match target {
                ExitTarget::All => "exit all".to_owned(),
                ExitTarget::Named { target } => format!("exit {}", expr(target)),
            };
            if let Some(limit) = limit {
                let _ = write!(text, " limit {}", expr(limit));
            }
            if let Some(qty) = qty {
                let unit = match qty.kind {
                    QuantityKind::Lots => " lots",
                    QuantityKind::Units => " units",
                    QuantityKind::Percent => "",
                };
                let _ = write!(text, " qty {}{unit}", expr(&qty.amount));
            }
            line(out, indent, &text);
        }
        Stmt::Cancel { leg, .. } => line(out, indent, &format!("cancel {}", expr(leg))),
        Stmt::Modify { leg, changes, .. } => {
            line(out, indent, &format!("modify {}", expr(leg)));
            for change in changes {
                let text = match change {
                    Change::StopLoss { spec } => format!("stop_loss {}", spec_text(spec)),
                    Change::Target { spec } => format!("target {}", spec_text(spec)),
                    Change::Trail { trail } => format!("trail {}", trail_text(trail)),
                    Change::Limit { price } => format!("limit {}", expr(price)),
                };
                line(out, indent + 1, &text);
            }
        }
        Stmt::Protect {
            group,
            stop_loss,
            target,
            trail,
            ..
        } => {
            line(out, indent, &format!("protect {}", expr(group)));
            if let Some(spec) = stop_loss {
                line(out, indent + 1, &format!("stop_loss {}", spec_text(spec)));
            }
            if let Some(spec) = target {
                line(out, indent + 1, &format!("target {}", spec_text(spec)));
            }
            if let Some(trail) = trail {
                line(out, indent + 1, &format!("trail {}", trail_text(trail)));
            }
        }
        Stmt::Resolve { selector, .. } => line(out, indent, &format!("resolve {selector}")),
        Stmt::Set { var, value, .. } => {
            line(out, indent, &format!("set {var} = {}", expr(value)));
        }
        Stmt::Notify { text, .. } => line(out, indent, &format!("notify {}", quote(text))),
        Stmt::StopEntries { .. } => line(out, indent, "stop_entries"),
        Stmt::StopStrategy { .. } => line(out, indent, "stop_strategy"),
        Stmt::If {
            branches,
            otherwise,
            ..
        } => {
            for (i, branch) in branches.iter().enumerate() {
                let word = if i == 0 { "if" } else { "elif" };
                line(
                    out,
                    indent,
                    &format!("{word} {} then", expr(&branch.condition)),
                );
                body(out, indent + 1, &branch.body);
            }
            if let Some(otherwise) = otherwise {
                line(out, indent, "else");
                body(out, indent + 1, otherwise);
            }
            line(out, indent, "end");
        }
        Stmt::Count {
            var,
            from,
            to,
            body: inner,
            ..
        } => {
            line(
                out,
                indent,
                &format!("for {var} in {} to {}", expr(from), expr(to)),
            );
            body(out, indent + 1, inner);
            line(out, indent, "end");
        }
        Stmt::For {
            var,
            set,
            body: inner,
            ..
        } => {
            line(out, indent, &format!("for {var} in {}", expr(set)));
            body(out, indent + 1, inner);
            line(out, indent, "end");
        }
    }
}

fn print_order(out: &mut String, indent: usize, order: &Order) {
    let size = match order.size.kind {
        SizeKind::Lots => format!("{} lots", expr(&order.size.amount)),
        SizeKind::Units => format!("{} units", expr(&order.size.amount)),
        SizeKind::Value => format!("value {}", expr(&order.size.amount)),
        SizeKind::Capital => format!("capital {}", expr(&order.size.amount)),
        SizeKind::Risk => format!("risk {}", expr(&order.size.amount)),
    };
    let price = match &order.price {
        Price::Market => "market".to_owned(),
        Price::Limit { price } => format!("limit {}", expr(price)),
        Price::Stop { trigger, limit } => match limit {
            Some(limit) => format!("stop {} limit {}", expr(trigger), expr(limit)),
            None => format!("stop {}", expr(trigger)),
        },
    };
    let mut head = format!(
        "{} {} {size} {price}",
        order.side.word(),
        expr(&order.instrument)
    );
    if let Some(leg) = &order.leg {
        let _ = write!(head, " as {leg}");
    }
    if let Some(group) = &order.group {
        let _ = write!(head, " group {group}");
        if order.all_or_none {
            head.push_str(" all_or_none");
        }
    }
    line(out, indent, &head);
    let inner = indent + 1;
    if let Some(product) = order.product {
        line(out, inner, &format!("product {}", product.word()));
    }
    if let Some(validity) = order.validity {
        let word = match validity {
            Validity::Day => "day",
            Validity::Ioc => "ioc",
        };
        line(out, inner, &format!("validity {word}"));
    }
    if let Some(after) = &order.after {
        line(out, inner, &format!("after {after} filled"));
    }
    if let Some(wait) = order.cancel_after {
        line(
            out,
            inner,
            &format!("cancel_after {}{}", wait.value, wait.unit.suffix()),
        );
    }
    if let Some(spec) = &order.stop_loss {
        line(out, inner, &format!("stop_loss {}", spec_text(spec)));
    }
    for target in &order.targets {
        let mut text = format!("target {}", spec_text(&target.spec));
        if let Some(part) = &target.exit {
            let _ = write!(text, " qty {}", expr(part));
        }
        line(out, inner, &text);
    }
    if let Some(trail) = &order.trail {
        line(out, inner, &format!("trail {}", trail_text(trail)));
    }
    if let Some(at) = &order.exit_at {
        line(out, inner, &format!("exit_at {}", expr(at)));
    }
    if let Some(series) = &order.on_close {
        line(out, inner, &format!("on_close {series}"));
    }
    if let Some(tag) = &order.tag {
        line(out, inner, &format!("tag {}", quote(tag)));
    }
}

/// An exit spec as written after `stop_loss` or `target`.
pub fn spec_text(spec: &ExitSpec) -> String {
    match spec.kind {
        ExitKind::Points => format!("{} points", expr(&spec.value)),
        ExitKind::Inr => format!("{} inr", expr(&spec.value)),
        ExitKind::Percent => expr(&spec.value),
        ExitKind::At => {
            let follow = if spec.follow { " follow" } else { "" };
            format!("at {}{follow}", expr(&spec.value))
        }
    }
}

/// A trail as written after `trail`.
pub fn trail_text(trail: &Trail) -> String {
    let mut text = spec_text(&trail.distance);
    if let Some(step) = &trail.step {
        let _ = write!(text, " step {}", spec_text(step));
    }
    if let Some(after) = &trail.after {
        let _ = write!(text, " after {}", spec_text(after));
    }
    text
}
