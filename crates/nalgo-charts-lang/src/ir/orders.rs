//! What a strategy does: orders, exits, changes, the schedule and risk settings.

use nalgo_charts_time::Date;

use super::{Ex, GroupRef, LegRef};
use crate::tree::{BreachAction, ExitKind, Product, RiskLimit, Side, SizeKind, Validity, Weekday};

/// Which legs a leg event matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegSel {
    /// Any leg.
    Any,
    /// This leg.
    Leg(usize),
    /// Any leg of this group.
    Group(usize),
}

/// A compiled exit spec.
#[derive(Clone, Debug, PartialEq)]
pub struct SpecIr {
    /// How the value is read.
    pub kind: ExitKind,
    /// The value.
    pub value: Ex,
    /// Re-evaluate and only tighten.
    pub follow: bool,
}

/// A compiled trail.
#[derive(Clone, Debug, PartialEq)]
pub struct TrailIr {
    /// Distance from the best price.
    pub distance: SpecIr,
    /// Step.
    pub step: Option<SpecIr>,
    /// Profit that starts it.
    pub after: Option<SpecIr>,
}

/// A compiled order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderIr {
    /// Side.
    pub side: Side,
    /// Instrument expression.
    pub instrument: Ex,
    /// Size kind.
    pub size_kind: SizeKind,
    /// Size amount.
    pub size: Ex,
    /// Limit price.
    pub limit: Option<Ex>,
    /// Trigger price.
    pub trigger: Option<Ex>,
    /// Leg.
    pub leg: LegRef,
    /// Group.
    pub group: Option<GroupRef>,
    /// Exit the group's legs when a partner entry is rejected.
    pub all_or_none: bool,
    /// Product.
    pub product: Product,
    /// Validity.
    pub validity: Validity,
    /// Send once this leg filled.
    pub after: Option<LegRef>,
    /// Cancel an unfilled entry after these seconds.
    pub cancel_after: Option<i64>,
    /// Stop loss.
    pub stop_loss: Option<SpecIr>,
    /// Targets with the part each closes.
    pub targets: Vec<(SpecIr, Option<Ex>)>,
    /// Trail.
    pub trail: Option<TrailIr>,
    /// Exit time.
    pub exit_at: Option<Ex>,
    /// Exits checked only at this series' close.
    pub on_close: Option<usize>,
    /// Tag.
    pub tag: Option<String>,
}

/// What an exit closes.
#[derive(Clone, Debug, PartialEq)]
pub enum ExitTargetIr {
    /// Every leg.
    All,
    /// A leg; a per-member leg with no member selected means every member's.
    Leg(LegRef),
    /// A group.
    Group(GroupRef),
    /// Every leg in an instrument.
    Instrument(Ex),
}

/// A compiled change of `modify`.
#[derive(Clone, Debug, PartialEq)]
pub enum ChangeIr {
    /// New stop.
    StopLoss(SpecIr),
    /// New target.
    Target(SpecIr),
    /// New trail.
    Trail(TrailIr),
    /// New limit price.
    Limit(Ex),
}

/// A piece of a notification.
#[derive(Clone, Debug, PartialEq)]
pub enum NotifyPart {
    /// Text as written.
    Text(String),
    /// A value printed in place.
    Value(Ex),
}

/// The compiled schedule.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScheduleIr {
    /// Weekdays allowed; empty for every trading day.
    pub days: Vec<Weekday>,
    /// Entry window.
    pub entries: Option<(Ex, Ex)>,
    /// Square-off time.
    pub square_off: Option<Ex>,
    /// Expiry day rule: only those days when true, skip them when false, of this instrument.
    pub expiry_day: Option<(bool, usize)>,
    /// Dates skipped.
    pub skip_dates: Vec<Date>,
}

/// The compiled risk block.
#[derive(Clone, Debug, PartialEq)]
pub struct RiskIr {
    /// Limits with their values (money, already converted from percents).
    pub limits: Vec<(RiskLimit, f64)>,
    /// Seconds entries wait after a losing exit.
    pub cooldown: Option<i64>,
    /// Profit lock: keep `lock` once `after` is reached.
    pub lock_profit: Option<(f64, f64)>,
    /// Raise the lock by `step` per `per` of further profit.
    pub trail_profit: Option<(f64, f64)>,
    /// What a breach does.
    pub on_breach: BreachAction,
}

impl Default for RiskIr {
    fn default() -> Self {
        Self {
            limits: Vec::new(),
            cooldown: None,
            lock_profit: None,
            trail_profit: None,
            on_breach: BreachAction::StopDay,
        }
    }
}
