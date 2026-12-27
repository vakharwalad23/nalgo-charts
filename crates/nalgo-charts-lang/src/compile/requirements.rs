//! What a compiled program needs from an engine: series with their warm-up, instruments,
//! selectors, universes, and whether it reads quotes or Greeks.

use serde::Serialize;

use crate::catalog::Func;
use crate::ir::{
    Arg, ChangeIr, EventIr, Ex, ExitTargetIr, InstrumentKind, MemberSel, NotifyPart, Pick, Program,
    SeriesSource, SpecIr, St, StrikeIr, TrailIr, UniverseSourceIr,
};
use crate::printer::timeframe_text;

/// A series an engine subscribes to and warms up.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SeriesNeed {
    /// Series name.
    pub name: String,
    /// Name of the instrument, selector or universe it is built from.
    pub source: String,
    /// `instrument`, `selector` or `universe`.
    pub source_kind: String,
    /// Timeframe as written, such as `5m`.
    pub timeframe: String,
    /// Closed bars to load before the first rule runs.
    pub warmup: usize,
}

/// A universe an engine resolves at each day start.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UniverseNeed {
    /// Universe name.
    pub name: String,
    /// Index whose members it holds, when it is an index universe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members_of: Option<String>,
    /// Instrument keys, when it is a list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
}

/// Everything a program reads from the market.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Requirements {
    /// Series in declaration order.
    pub series: Vec<SeriesNeed>,
    /// Keys of fixed instruments, underlyings included.
    pub instruments: Vec<String>,
    /// Names of future and option selectors.
    pub selectors: Vec<String>,
    /// Universes.
    pub universes: Vec<UniverseNeed>,
    /// Whether it reads live quotes (prices, depth, ticks).
    pub quotes: bool,
    /// Whether it reads option Greeks or selects strikes by delta.
    pub greeks: bool,
}

impl Requirements {
    /// The needs of a program.
    pub fn of(program: &Program) -> Self {
        let mut funcs = Vec::new();
        visit_program(program, &mut |ex| {
            if let Ex::Call { func, .. } = ex {
                funcs.push(*func);
            }
        });
        let quotes = program
            .rules
            .iter()
            .any(|r| matches!(r.event, EventIr::Tick(_)))
            || funcs.iter().any(|f| {
                matches!(
                    f,
                    Func::Ltp
                        | Func::Bid
                        | Func::Ask
                        | Func::BidQty
                        | Func::AskQty
                        | Func::Spread
                        | Func::DayOpen
                        | Func::DayHigh
                        | Func::DayLow
                        | Func::PrevClose
                        | Func::DayVolume
                        | Func::DayChangePct
                        | Func::Oi
                )
            });
        let greeks = funcs.iter().any(|f| {
            matches!(
                f,
                Func::Iv | Func::Delta | Func::Gamma | Func::Theta | Func::Vega | Func::NetDelta
            )
        }) || program.instruments.iter().any(|i| {
            matches!(
                i.kind,
                InstrumentKind::Option {
                    strike: StrikeIr::Delta(_),
                    ..
                }
            )
        });
        let name_of = |i: usize| {
            program
                .instruments
                .get(i)
                .map(|d| d.name.clone())
                .unwrap_or_default()
        };
        let series = program
            .series
            .iter()
            .map(|s| {
                let (source, source_kind) = match s.source {
                    SeriesSource::Instrument(i) => {
                        let fixed = program
                            .instruments
                            .get(i)
                            .is_some_and(|d| matches!(d.kind, InstrumentKind::Fixed { .. }));
                        (name_of(i), if fixed { "instrument" } else { "selector" })
                    }
                    SeriesSource::Universe(u) => (
                        program
                            .universes
                            .get(u)
                            .map(|d| d.name.clone())
                            .unwrap_or_default(),
                        "universe",
                    ),
                };
                SeriesNeed {
                    name: s.name.clone(),
                    source,
                    source_kind: source_kind.to_owned(),
                    timeframe: timeframe_text(s.timeframe),
                    warmup: s.warmup,
                }
            })
            .collect();
        let instruments = program
            .instruments
            .iter()
            .filter_map(|i| match &i.kind {
                InstrumentKind::Fixed { key } => Some(key.clone()),
                _ => None,
            })
            .collect();
        let selectors = program
            .instruments
            .iter()
            .filter(|i| !matches!(i.kind, InstrumentKind::Fixed { .. }))
            .map(|i| i.name.clone())
            .collect();
        let universes = program
            .universes
            .iter()
            .map(|u| match &u.source {
                UniverseSourceIr::Members(index) => UniverseNeed {
                    name: u.name.clone(),
                    members_of: Some(index.clone()),
                    keys: Vec::new(),
                },
                UniverseSourceIr::List(keys) => UniverseNeed {
                    name: u.name.clone(),
                    members_of: None,
                    keys: keys.clone(),
                },
            })
            .collect();
        Self {
            series,
            instruments,
            selectors,
            universes,
            quotes,
            greeks,
        }
    }
}

/// Calls `f` on every expression of a program, nested ones included.
pub fn visit_program(program: &Program, f: &mut impl FnMut(&Ex)) {
    for node in &program.nodes {
        node.inputs.iter().for_each(|e| visit(e, f));
    }
    for instrument in &program.instruments {
        if let InstrumentKind::Option { strike, .. } = &instrument.kind {
            let (StrikeIr::Atm(e)
            | StrikeIr::Itm(e)
            | StrikeIr::Otm(e)
            | StrikeIr::Points(e)
            | StrikeIr::Percent(e)
            | StrikeIr::Strike(e)
            | StrikeIr::Delta(e)
            | StrikeIr::Premium(e, _)) = strike;
            visit(e, f);
        }
    }
    for rule in &program.rules {
        if let EventIr::Time { at, .. } = &rule.event {
            visit(at, f);
        }
        if let Some(guard) = &rule.guard {
            visit(guard, f);
        }
        visit_body(&rule.body, f);
    }
    let schedule = &program.schedule;
    if let Some((from, to)) = &schedule.entries {
        visit(from, f);
        visit(to, f);
    }
    if let Some(at) = &schedule.square_off {
        visit(at, f);
    }
}

fn visit_body(body: &[St], f: &mut impl FnMut(&Ex)) {
    for st in body {
        match st {
            St::Order(order, _) => {
                visit(&order.instrument, f);
                visit(&order.size, f);
                order
                    .limit
                    .iter()
                    .chain(order.trigger.iter())
                    .chain(order.exit_at.iter())
                    .for_each(|e| visit(e, f));
                visit_member(&order.leg.member, f);
                if let Some(after) = &order.after {
                    visit_member(&after.member, f);
                }
                order.stop_loss.iter().for_each(|s| visit_spec(s, f));
                for (spec, qty) in &order.targets {
                    visit_spec(spec, f);
                    qty.iter().for_each(|e| visit(e, f));
                }
                order.trail.iter().for_each(|t| visit_trail(t, f));
            }
            St::Exit {
                target, limit, qty, ..
            } => {
                match target {
                    ExitTargetIr::Leg(l) => visit_member(&l.member, f),
                    ExitTargetIr::Group(g) => visit_member(&g.member, f),
                    ExitTargetIr::Instrument(e) => visit(e, f),
                    ExitTargetIr::All => {}
                }
                limit.iter().for_each(|e| visit(e, f));
                qty.iter().for_each(|(_, e)| visit(e, f));
            }
            St::Cancel(leg, _) => visit_member(&leg.member, f),
            St::Modify(leg, changes, _) => {
                visit_member(&leg.member, f);
                for change in changes {
                    match change {
                        ChangeIr::StopLoss(s) | ChangeIr::Target(s) => visit_spec(s, f),
                        ChangeIr::Trail(t) => visit_trail(t, f),
                        ChangeIr::Limit(e) => visit(e, f),
                    }
                }
            }
            St::Protect {
                group,
                stop_loss,
                target,
                trail,
                ..
            } => {
                visit_member(&group.member, f);
                stop_loss
                    .iter()
                    .chain(target.iter())
                    .for_each(|s| visit_spec(s, f));
                trail.iter().for_each(|t| visit_trail(t, f));
            }
            St::Set(_, e, _) => visit(e, f),
            St::Notify(parts, _) => parts.iter().for_each(|p| {
                if let NotifyPart::Value(e) = p {
                    visit(e, f);
                }
            }),
            St::If(branches, otherwise) => {
                for (c, body) in branches {
                    visit(c, f);
                    visit_body(body, f);
                }
                visit_body(otherwise, f);
            }
            St::For { set, body, .. } => {
                visit(set, f);
                visit_body(body, f);
            }
            St::Count { body, .. } => visit_body(body, f),
            St::Resolve(..) | St::StopEntries(_) | St::StopStrategy(_) => {}
        }
    }
}

fn visit_member(member: &MemberSel, f: &mut impl FnMut(&Ex)) {
    if let MemberSel::Of(e) = member {
        visit(e, f);
    }
}

fn visit_spec(spec: &SpecIr, f: &mut impl FnMut(&Ex)) {
    visit(&spec.value, f);
}

fn visit_trail(trail: &TrailIr, f: &mut impl FnMut(&Ex)) {
    visit_spec(&trail.distance, f);
    trail
        .step
        .iter()
        .chain(trail.after.iter())
        .for_each(|s| visit_spec(s, f));
}

/// Calls `f` on `ex` and every expression inside it.
pub fn visit(ex: &Ex, f: &mut impl FnMut(&Ex)) {
    f(ex);
    match ex {
        Ex::VarOf(_, e) | Ex::Unary(_, e) | Ex::FieldAt { back: e, .. } => visit(e, f),
        Ex::Binary(_, a, b) => {
            visit(a, f);
            visit(b, f);
        }
        Ex::If(c, a, b) => {
            visit(c, f);
            visit(a, f);
            visit(b, f);
        }
        Ex::Call { args, .. } => {
            for arg in args {
                match arg {
                    Arg::Value(e) => visit(e, f),
                    Arg::Leg(l) => visit_member(&l.member, f),
                    Arg::Group(g) => visit_member(&g.member, f),
                    Arg::Universe(_) | Arg::Absent => {}
                }
            }
        }
        Ex::Members {
            pick: Pick::Rank { n, by, .. },
            ..
        } => {
            visit(n, f);
            visit(by, f);
        }
        Ex::Const(_)
        | Ex::Var(_)
        | Ex::Field { .. }
        | Ex::Node { .. }
        | Ex::Instrument(_)
        | Ex::Loop(_)
        | Ex::Members { .. } => {}
    }
}
