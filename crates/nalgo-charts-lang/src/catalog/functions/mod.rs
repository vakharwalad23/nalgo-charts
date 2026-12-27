//! The function table, split by kind and joined in catalog order.

mod indicators;
mod other;
#[cfg(feature = "strategy")]
mod strategy;

#[cfg(feature = "strategy")]
pub use strategy::STRATEGY_FUNCTIONS;

use std::sync::LazyLock;

use super::ParamKind::{Choice, Length, Numeric, Series};
use super::{Category, FnSpec, Func, Param, ParamKind, Returns, reference_text};

const fn req(name: &'static str, kind: ParamKind) -> Param {
    Param {
        name,
        kind,
        default: None,
        default_text: None,
        choices: &[],
        optional: false,
    }
}

#[cfg(feature = "strategy")]
const fn opt(name: &'static str, kind: ParamKind) -> Param {
    Param {
        name,
        kind,
        default: None,
        default_text: None,
        choices: &[],
        optional: true,
    }
}

const fn def(name: &'static str, kind: ParamKind, value: f64) -> Param {
    Param {
        name,
        kind,
        default: Some(value),
        default_text: None,
        choices: &[],
        optional: false,
    }
}

const fn choice(
    name: &'static str,
    default: &'static str,
    choices: &'static [&'static str],
) -> Param {
    Param {
        name,
        kind: Choice,
        default: None,
        default_text: Some(default),
        choices,
        optional: false,
    }
}

#[allow(clippy::too_many_arguments)]
const fn f(
    name: &'static str,
    func: Func,
    category: Category,
    params: &'static [Param],
    returns: Returns,
    stateful: bool,
    warmup: &'static str,
    doc: &'static str,
    example: &'static str,
) -> FnSpec {
    FnSpec {
        name,
        func,
        category,
        params,
        variadic: false,
        returns,
        stateful,
        warmup: reference_text(warmup),
        doc: reference_text(doc),
        example: reference_text(example),
    }
}

const fn variadic(spec: FnSpec) -> FnSpec {
    FnSpec {
        variadic: true,
        ..spec
    }
}

const X: Param = req("x", Numeric);
const S: Param = req("series", Series);
const N: Param = req("n", Length);
const NONE: &str = "";
const R: Returns = Returns::Number;
const SAME: Returns = Returns::SameAsFirst;
const PCT: Returns = Returns::Percent;
const B: Returns = Returns::Bool;

/// Every built-in function.
pub static FUNCTIONS: LazyLock<Vec<FnSpec>> = LazyLock::new(|| {
    let shared = shared_functions();
    #[cfg(feature = "strategy")]
    let shared = shared.chain(STRATEGY_FUNCTIONS);
    shared.copied().collect()
});

/// The functions every script can call.
pub(super) fn shared_functions() -> impl Iterator<Item = &'static FnSpec> {
    indicators::INDICATORS.iter().chain(other::OTHER)
}
