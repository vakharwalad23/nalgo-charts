//! One trade line as the client describes it: what it stands for, its price, label, color role,
//! status and buttons.

use rust_decimal::Decimal;

use nalgo_charts_core::json::Json;
use nalgo_charts_core::locale::{Word, words};

/// What a line stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// A pending order.
    Order,
    /// The entry of a bracket order.
    BracketEntry,
    /// The stop loss of a bracket order.
    BracketStop,
    /// The target of a bracket order.
    BracketTarget,
    /// An open position at its average price.
    Position,
    /// A stop loss that waits for its trigger price.
    TriggerStop,
    /// A target that waits for its trigger price.
    TriggerTarget,
    /// An entry not sent yet.
    DraftEntry,
    /// A stop loss not sent yet.
    DraftStop,
    /// A target not sent yet.
    DraftTarget,
}

impl LineKind {
    /// The kind stored under a name; `None` for an unknown one.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "order" => Self::Order,
            "bracket-entry" => Self::BracketEntry,
            "bracket-stop" => Self::BracketStop,
            "bracket-target" => Self::BracketTarget,
            "position" => Self::Position,
            "trigger-stop" => Self::TriggerStop,
            "trigger-target" => Self::TriggerTarget,
            "draft-entry" => Self::DraftEntry,
            "draft-stop" => Self::DraftStop,
            "draft-target" => Self::DraftTarget,
            _ => return None,
        })
    }

    /// Whether the line is an entry whose exits may follow it.
    pub const fn leads(self) -> bool {
        matches!(self, Self::Order | Self::BracketEntry | Self::DraftEntry)
    }

    /// Whether the line is a stop loss or target that follows its entry.
    pub const fn follows(self) -> bool {
        matches!(
            self,
            Self::BracketStop | Self::BracketTarget | Self::DraftStop | Self::DraftTarget
        )
    }
}

/// Color role of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineTone {
    /// A buy.
    Buy,
    /// A sell.
    Sell,
    /// A stop loss.
    Stop,
    /// A target.
    Target,
    /// A position.
    Position,
    /// A draft.
    Draft,
}

impl LineTone {
    /// The tone stored under a name; `None` for an unknown one.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "buy" => Self::Buy,
            "sell" => Self::Sell,
            "stop" => Self::Stop,
            "target" => Self::Target,
            "position" => Self::Position,
            "draft" => Self::Draft,
            _ => return None,
        })
    }
}

/// A control on a line's label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineButton {
    /// Cancel the order or leg.
    Cancel,
    /// Exit the position.
    Exit,
    /// Reverse the position.
    Reverse,
    /// Add a stop loss and target.
    AddExits,
    /// Send a draft.
    Send,
    /// Drop a draft.
    Discard,
}

impl LineButton {
    /// Every button.
    pub const ALL: [Self; 6] = [
        Self::Cancel,
        Self::Exit,
        Self::Reverse,
        Self::AddExits,
        Self::Send,
        Self::Discard,
    ];

    /// The name the client knows it by.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cancel => "cancel",
            Self::Exit => "exit",
            Self::Reverse => "reverse",
            Self::AddExits => "add-exits",
            Self::Send => "send",
            Self::Discard => "discard",
        }
    }

    /// The button of a name; `None` for an unknown one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.name() == name)
    }

    /// What the button says.
    pub const fn word(self) -> Word {
        match self {
            Self::Cancel => words::CANCEL_BUTTON,
            Self::Exit => words::EXIT_BUTTON,
            Self::Reverse => words::REVERSE_BUTTON,
            Self::AddExits => words::ADD_EXITS_BUTTON,
            Self::Send => words::SEND_BUTTON,
            Self::Discard => words::DISCARD_BUTTON,
        }
    }
}

/// Whether a line shows a confirmed state, a change on its way, or a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineStatus {
    /// As the market has it.
    Confirmed,
    /// A change is on its way.
    Sending,
    /// Not sent yet.
    Draft,
}

impl LineStatus {
    /// The status stored under a name; `None` for an unknown one.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "confirmed" => Self::Confirmed,
            "sending" => Self::Sending,
            "draft" => Self::Draft,
            _ => return None,
        })
    }
}

/// One horizontal line on the chart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeLine {
    /// Stable for the life of the order, leg or position, so the line updates in place.
    pub id: String,
    /// What it stands for.
    pub kind: LineKind,
    /// Price.
    pub price: Decimal,
    /// Label text, such as `BUY 75 LMT`.
    pub label: String,
    /// Color role.
    pub tone: LineTone,
    /// Whether it can be dragged.
    pub draggable: bool,
    /// Why it cannot be moved, when it cannot.
    pub lock_reason: Option<String>,
    /// Confirmed, sending or draft.
    pub status: LineStatus,
    /// Controls on its label.
    pub buttons: Vec<LineButton>,
    /// Lines of one order (entry, stop loss, target) share a group.
    pub group: Option<String>,
}

impl TradeLine {
    /// Reads one line as the client writes it; `None` when a field is missing or unreadable.
    pub fn from_json(raw: &Json) -> Option<Self> {
        let text = |name: &str| raw.get(name)?.text();
        let owned = |v: &Json| v.text().map(str::to_owned);
        let buttons = match raw.get("buttons") {
            None => Vec::new(),
            Some(list) => list
                .list()?
                .iter()
                .map(|b| LineButton::from_name(b.text()?))
                .collect::<Option<_>>()?,
        };
        Some(Self {
            id: text("id")?.to_owned(),
            kind: LineKind::from_name(text("kind")?)?,
            price: text("price")?.parse().ok()?,
            label: text("label")?.to_owned(),
            tone: LineTone::from_name(text("tone")?)?,
            draggable: raw.get("draggable")?.bool()?,
            lock_reason: raw.optional("lock_reason", owned)?,
            status: LineStatus::from_name(text("status")?)?,
            buttons,
            group: raw.optional("group", owned)?,
        })
    }
}
