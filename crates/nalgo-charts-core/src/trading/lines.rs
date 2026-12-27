//! Trade lines: orders, bracket legs, GTT legs, positions and drafts drawn at their price. A
//! draggable line follows the pointer; with follow on, the stop loss and target of its group
//! move by the same distance. A drop gives the snapped prices for the client to act on.

use rust_decimal::Decimal;

use super::line::{LineButton, LineStatus, TradeLine};
use super::prices::{InstrumentTerms, circuit_problem, from_chart, shift_price, snap_to_tick};
use crate::number;
use crate::paint::{GLYPH_ADVANCE, Point, Rect};
use crate::scale::Scale;

/// A line being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    /// The dragged line.
    pub id: String,
    /// Its price when the drag began.
    pub from: Decimal,
    /// Where the pointer has it now, as a float price.
    pub at: f64,
    // Lines moving with it
    followers: Vec<String>,
}

/// What dropping a line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineDrop {
    /// The dropped line.
    pub id: String,
    /// Its price before the drag.
    pub from: Decimal,
    /// Its new price on the tick grid.
    pub to: Decimal,
    /// Lines that moved with it and their new prices.
    pub followers: Vec<(String, Decimal)>,
    /// Why the new price is refused, when it is; the line has sprung back.
    pub problem: Option<String>,
}

/// Height of a line label in pixels.
pub const LABEL_HEIGHT: f64 = 18.0;
/// Text size of a line label.
pub const LABEL_TEXT: f64 = 11.0;

/// The label box and button boxes of a line whose label ends at `right`, centered on `y`.
pub fn button_rects(line: &TradeLine, right: f64, y: f64) -> (Rect, Vec<(LineButton, Rect)>) {
    let top = y - LABEL_HEIGHT / 2.0;
    let mut x = right;
    let mut buttons = Vec::with_capacity(line.buttons.len());
    for b in line.buttons.iter().rev() {
        let w = text_width(b.text()) + 8.0;
        x -= w;
        buttons.push((*b, Rect::new(x, top, w, LABEL_HEIGHT)));
        x -= 1.0;
    }
    buttons.reverse();
    let w = text_width(&line.label) + 10.0;
    (Rect::new(x - w, top, w, LABEL_HEIGHT), buttons)
}

fn text_width(text: &str) -> f64 {
    text.len() as f64 * LABEL_TEXT * GLYPH_ADVANCE
}

/// The trade lines of the charted instrument and the drag in progress.
#[derive(Clone, Debug, Default)]
pub struct TradeLines {
    lines: Vec<TradeLine>,
    drag: Option<Drag>,
    /// Whether the stop loss and target of a group follow their entry.
    pub follow: bool,
}

impl TradeLines {
    /// Replaces the lines with the client's current state; a drag whose line is gone ends.
    pub fn set(&mut self, lines: Vec<TradeLine>) {
        self.lines = lines;
        if let Some(d) = &self.drag
            && !self.lines.iter().any(|l| l.id == d.id)
        {
            self.drag = None;
        }
    }

    /// Every line.
    pub fn lines(&self) -> &[TradeLine] {
        &self.lines
    }

    /// The drag in progress.
    pub fn drag(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// Where a line is drawn: its price, or where a drag has it.
    pub fn shown_price(&self, line: &TradeLine) -> f64 {
        let price = to_f64(line.price);
        let Some(d) = &self.drag else {
            return price;
        };
        if d.id == line.id {
            return d.at;
        }
        if d.followers.contains(&line.id) {
            return price + (d.at - to_f64(d.from));
        }
        price
    }

    /// The line nearest `at` that lies within `reach` pixels, or whose label box, ending at
    /// `right`, holds it; true with it when the label does.
    pub fn hit(
        &self,
        at: Point,
        reach: f64,
        right: f64,
        scale: &Scale,
    ) -> Option<(&TradeLine, bool)> {
        self.lines
            .iter()
            .map(|l| {
                let y = scale.y_of(self.shown_price(l));
                let label = button_rects(l, right, y).0.contains(at);
                (l, label, (y - at.y).abs())
            })
            .filter(|(_, label, far)| *label || *far <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(l, label, _)| (l, label))
    }

    /// Starts dragging a draggable line; false when it is locked or unknown.
    pub fn begin(&mut self, id: &str) -> bool {
        let Some(line) = self.lines.iter().find(|l| l.id == id && l.draggable) else {
            return false;
        };
        let followers = match (&line.group, self.follow && line.kind.leads()) {
            (Some(group), true) => self
                .lines
                .iter()
                .filter(|l| l.kind.follows() && l.group.as_ref() == Some(group))
                .map(|l| l.id.clone())
                .collect(),
            _ => Vec::new(),
        };
        self.drag = Some(Drag {
            id: line.id.clone(),
            from: line.price,
            at: to_f64(line.price),
            followers,
        });
        true
    }

    /// Moves the dragged line to a pixel row.
    pub fn drag_to(&mut self, y: f64, scale: &Scale) {
        if let Some(d) = &mut self.drag {
            d.at = scale.value_at(y);
        }
    }

    /// Ends a drag without a drop.
    pub fn cancel(&mut self) {
        self.drag = None;
    }

    /// Ends a drag: `None` when nothing moved. An accepted drop keeps the lines at their new
    /// prices, marked sending, until the client sets the broker's answer.
    pub fn drop_line(&mut self, terms: &InstrumentTerms) -> Option<LineDrop> {
        let d = self.drag.take()?;
        let to = from_chart(d.at).and_then(|p| snap_to_tick(p, terms.tick_size));
        let Some(to) = to else {
            return Some(LineDrop {
                id: d.id,
                from: d.from,
                to: d.from,
                followers: Vec::new(),
                problem: Some("The price must be above zero".into()),
            });
        };
        if to == d.from {
            return None;
        }
        let mut followers = Vec::with_capacity(d.followers.len());
        for id in &d.followers {
            let Some(line) = self.lines.iter().find(|l| &l.id == id) else {
                continue;
            };
            match shift_price(line.price, d.from, to, terms.tick_size) {
                Some(p) => followers.push((id.clone(), p)),
                None => {
                    return Some(refused(
                        d,
                        to,
                        "A stop loss or target would fall below zero",
                    ));
                }
            }
        }
        let problem = circuit_problem(to, terms).or_else(|| {
            followers
                .iter()
                .find_map(|(_, p)| circuit_problem(*p, terms))
        });
        if let Some(problem) = problem {
            return Some(LineDrop {
                id: d.id,
                from: d.from,
                to,
                followers,
                problem: Some(problem),
            });
        }
        for line in &mut self.lines {
            let moved = if line.id == d.id {
                Some(to)
            } else {
                followers
                    .iter()
                    .find(|(id, _)| *id == line.id)
                    .map(|(_, p)| *p)
            };
            if let Some(price) = moved {
                line.price = price;
                if line.status == LineStatus::Confirmed {
                    line.status = LineStatus::Sending;
                }
            }
        }
        Some(LineDrop {
            id: d.id,
            from: d.from,
            to,
            followers,
            problem: None,
        })
    }
}

fn refused(d: Drag, to: Decimal, why: &str) -> LineDrop {
    LineDrop {
        id: d.id,
        from: d.from,
        to,
        followers: Vec::new(),
        problem: Some(why.into()),
    }
}

/// A decimal price as a float for drawing.
pub(crate) fn to_f64(d: Decimal) -> f64 {
    number::parse(&d.to_string()).unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trading::{LineKind, LineTone};
    use rust_decimal::dec;

    fn line(id: &str, kind: LineKind, price: Decimal, group: Option<&str>) -> TradeLine {
        TradeLine {
            id: id.into(),
            kind,
            price,
            label: id.to_uppercase(),
            tone: LineTone::Buy,
            draggable: true,
            lock_reason: None,
            status: LineStatus::Confirmed,
            buttons: vec![LineButton::Cancel],
            group: group.map(str::to_owned),
        }
    }

    fn bracket() -> TradeLines {
        let mut lines = TradeLines::default();
        lines.set(vec![
            line("entry", LineKind::BracketEntry, dec!(100), Some("b1")),
            line("stop", LineKind::BracketStop, dec!(95), Some("b1")),
            line("target", LineKind::BracketTarget, dec!(110), Some("b1")),
            line("other", LineKind::Order, dec!(120), None),
        ]);
        lines
    }

    fn scale() -> Scale {
        // 1 pixel per unit of price from 200 at the top
        Scale {
            top: 200.0,
            bottom: 0.0,
            y: 0.0,
            height: 200.0,
            mode: crate::scale::ScaleMode::Linear,
            base: 0.0,
            ..Scale::fit(0.0, 1.0, 0.0, 1.0)
        }
    }

    fn terms() -> InstrumentTerms {
        InstrumentTerms {
            tick_size: dec!(0.05),
            upper_circuit: Some(dec!(150)),
            lower_circuit: Some(dec!(1)),
        }
    }

    #[test]
    fn exits_follow_their_entry_when_follow_is_on() {
        let mut lines = bracket();
        lines.follow = true;
        assert!(lines.begin("entry"));
        lines.drag_to(200.0 - 102.52, &scale());
        let stop = lines.lines()[1].clone();
        assert!((lines.shown_price(&stop) - 97.52).abs() < 1e-9);
        let drop = lines.drop_line(&terms()).unwrap();
        assert_eq!(drop.to.to_string(), "102.50");
        assert_eq!(
            drop.followers,
            vec![
                ("stop".into(), dec!(97.50)),
                ("target".into(), dec!(112.50))
            ]
        );
        assert_eq!(drop.problem, None);
        assert_eq!(lines.lines()[0].status, LineStatus::Sending);
        assert_eq!(lines.lines()[1].price, dec!(97.50));
        assert_eq!(lines.lines()[3].price, dec!(120));
    }

    #[test]
    fn exits_stay_put_when_follow_is_off() {
        let mut lines = bracket();
        assert!(lines.begin("entry"));
        lines.drag_to(200.0 - 104.0, &scale());
        let drop = lines.drop_line(&terms()).unwrap();
        assert!(drop.followers.is_empty());
        assert_eq!(lines.lines()[1].price, dec!(95));
    }

    #[test]
    fn a_drop_on_the_same_tick_changes_nothing() {
        let mut lines = bracket();
        assert!(lines.begin("other"));
        lines.drag_to(200.0 - 120.01, &scale());
        assert_eq!(lines.drop_line(&terms()), None);
        assert!(lines.drag().is_none());
    }

    #[test]
    fn a_drop_past_the_circuit_springs_back() {
        let mut lines = bracket();
        assert!(lines.begin("other"));
        lines.drag_to(200.0 - 160.0, &scale());
        let drop = lines.drop_line(&terms()).unwrap();
        assert!(drop.problem.unwrap().contains("upper circuit"));
        assert_eq!(lines.lines()[3].price, dec!(120));
        assert_eq!(lines.lines()[3].status, LineStatus::Confirmed);
    }

    #[test]
    fn locked_lines_do_not_drag_and_hits_pick_the_nearest_line() {
        let mut lines = bracket();
        let mut locked = line("pos", LineKind::Position, dec!(50), None);
        locked.draggable = false;
        let mut all = lines.lines().to_vec();
        all.push(locked);
        lines.set(all);
        assert!(!lines.begin("pos"));
        assert!(!lines.begin("missing"));
        assert_eq!(
            lines
                .hit(Point::new(5.0, 104.0), 6.0, 400.0, &scale())
                .unwrap()
                .0
                .id,
            "stop"
        );
        assert!(
            lines
                .hit(Point::new(5.0, 120.0), 6.0, 400.0, &scale())
                .is_none()
        );
        // The label box takes the line past the reach of its row
        let label = lines.hit(Point::new(360.0, 98.0), 1.0, 400.0, &scale());
        assert!(label.is_some_and(|(l, by_label)| l.id == "entry" && by_label));
    }

    #[test]
    fn a_drag_ends_when_its_line_goes_away() {
        let mut lines = bracket();
        assert!(lines.begin("other"));
        lines.set(vec![line("entry", LineKind::Order, dec!(100), None)]);
        assert!(lines.drag().is_none());
    }

    #[test]
    fn buttons_sit_at_the_right_of_the_label() {
        let mut l = line("entry", LineKind::DraftEntry, dec!(100), None);
        l.buttons = vec![LineButton::Send, LineButton::Discard];
        let (label, buttons) = button_rects(&l, 500.0, 100.0);
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0].0, LineButton::Send);
        assert!((buttons[1].1.right() - 500.0).abs() < 1e-9);
        assert!(label.right() <= buttons[0].1.x);
        assert!((label.y + LABEL_HEIGHT / 2.0 - 100.0).abs() < 1e-9);
    }

    #[test]
    fn lines_read_the_client_json() {
        let raw = crate::json::Json::parse(
            r#"{"id":"o1","kind":"bracket-stop","price":"95.50","label":"SL","tone":"stop",
            "draggable":true,"status":"confirmed","buttons":["cancel"],"group":"b1"}"#,
        )
        .unwrap();
        let l = TradeLine::from_json(&raw).unwrap();
        assert_eq!(l.kind, LineKind::BracketStop);
        assert_eq!(l.price, dec!(95.50));
        assert_eq!(l.lock_reason, None);
        assert_eq!(l.buttons, vec![LineButton::Cancel]);
        for (field, bad) in [
            (r#""kind":"bracket-stop""#, r#""kind":"nope""#),
            (r#""price":"95.50""#, r#""price":95.5"#),
            (r#"["cancel"]"#, r#"["nope"]"#),
            (r#""draggable":true,"#, ""),
        ] {
            let text = r#"{"id":"o1","kind":"bracket-stop","price":"95.50","label":"SL",
                "tone":"stop","draggable":true,"status":"confirmed","buttons":["cancel"]}"#;
            let raw = crate::json::Json::parse(&text.replace(field, bad)).unwrap();
            assert_eq!(TradeLine::from_json(&raw), None, "{bad}");
        }
    }
}
