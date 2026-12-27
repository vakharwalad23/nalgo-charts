//! Statements.

#[cfg(feature = "strategy")]
use super::orders::print_strategy_stmt;
use super::{comment, expr, pad};
use crate::tree::Stmt;

pub(super) fn body(out: &mut String, indent: usize, stmts: &[Stmt]) {
    for stmt in stmts {
        print_stmt(out, indent, stmt);
    }
}

pub(super) fn line(out: &mut String, indent: usize, text: &str) {
    pad(out, indent);
    out.push_str(text);
    out.push('\n');
}

fn print_stmt(out: &mut String, indent: usize, stmt: &Stmt) {
    match stmt {
        Stmt::Comment { text } => comment(out, indent, text),
        Stmt::Set { var, value, .. } => {
            line(out, indent, &format!("set {var} = {}", expr(value)));
        }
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
        #[cfg(feature = "strategy")]
        _ => print_strategy_stmt(out, indent, stmt),
    }
}
