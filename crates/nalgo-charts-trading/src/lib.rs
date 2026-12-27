//! Chart trading: orders, exits and positions as lines that drag to a new price, trading with a
//! click, and past trades marked on their bars. The plugin sends no order; it raises events for
//! the app to act on. A plugin of nalgo-charts.
//!
//! ```
//! use nalgo_charts_core::Chart;
//! use nalgo_charts_core::json::Json;
//! use nalgo_charts_trading::{TradeLine, Trading, TradingChart};
//!
//! let mut chart = Chart::new("1m", 60_000).with(Trading::default());
//! let order = r#"{"id":"o1","kind":"order","price":"99.5","label":"BUY 10","tone":"buy",
//!     "draggable":true,"status":"confirmed"}"#;
//! let line = Json::parse(order).and_then(|o| TradeLine::from_json(&o));
//! chart.set_lines(line.into_iter().collect());
//! assert_eq!(chart.lines().lines().len(), 1);
//! ```

mod event;
mod line;
mod lines;
mod marks;
mod rules;

pub use event::TradingEvent;
pub use line::{LineButton, LineKind, LineStatus, LineTone, TradeLine};
use lines::label_right;
pub use lines::{Drag, LABEL_HEIGHT, LABEL_TEXT, LineDrop, TradeLines, button_rects};
pub use marks::{MAX_TRADE_MARKS, TradeMark, parse_trade_marks};
use nalgo_charts_core::chart::{
    Chart, ChartEvent, Cursor, Follow, Frame, Pointer, Response, RowGrab, TAG_RADIUS, Taken,
    line_reach,
};
use nalgo_charts_core::paint::{Align, Baseline, Painter, Point, Rgba, Stroke, TextStyle};
use nalgo_charts_core::plugin::{Hooks, Place, Plugin, joined, rank};
use nalgo_charts_core::price::{from_chart, snap_to_tick, to_f64};
use nalgo_charts_core::scale::ScaleMode;
pub use rules::{OrderType, Side, entry_type_at};

const ID: &str = "trading";

/// The trading plugin.
#[derive(Clone, Debug)]
pub struct Trading {
    lines: TradeLines,
    // The press that drags a line
    grab: Option<RowGrab>,
    // A click asks to trade at its price on this side
    click: Option<Side>,
    // The automatic price scale keeps every line in view
    fit: bool,
    marks: Vec<TradeMark>,
}

impl Default for Trading {
    fn default() -> Self {
        Self {
            lines: TradeLines::default(),
            grab: None,
            click: None,
            fit: true,
            marks: Vec::new(),
        }
    }
}

/// What a chart with trading can do. A chart without the plugin takes no lines or marks.
pub trait TradingChart {
    /// Replaces the trade lines with the account's current orders, legs and positions.
    fn set_lines(&mut self, lines: Vec<TradeLine>);

    /// The trade lines.
    fn lines(&self) -> &TradeLines;

    /// Whether the stop loss and target of an order follow its entry when it is dragged.
    fn set_follow_exits(&mut self, follow: bool);

    /// Whether the automatic price scale keeps every trade line in view, as it does until told
    /// otherwise.
    fn set_fit_lines(&mut self, fit: bool);

    /// Arms trading with a click: a click on the price pane asks to trade at that price on this
    /// side. `None` ends it.
    fn set_click_trade(&mut self, side: Option<Side>);

    /// The side a click trades on.
    fn click_trade(&self) -> Option<Side>;

    /// Replaces the trade marks and returns how many were kept: a price that is not finite and
    /// marks past `MAX_TRADE_MARKS` are dropped, and labels are cut to a short line.
    fn set_trade_marks(&mut self, marks: Vec<TradeMark>) -> usize;

    /// The trade marks, oldest first.
    fn trade_marks(&self) -> &[TradeMark];
}

impl TradingChart for Chart {
    fn set_lines(&mut self, lines: Vec<TradeLine>) {
        self.with_plugin(|held: &mut Trading, chart| {
            chart.touch();
            held.lines.set(lines);
        });
    }

    fn lines(&self) -> &TradeLines {
        self.plugin::<Trading>().map_or(&lines::NONE, |t| &t.lines)
    }

    fn set_follow_exits(&mut self, follow: bool) {
        self.with_plugin(|held: &mut Trading, chart| {
            chart.touch();
            held.lines.follow = follow;
        });
    }

    fn set_fit_lines(&mut self, fit: bool) {
        self.with_plugin(|held: &mut Trading, chart| {
            chart.touch();
            held.fit = fit;
        });
    }

    fn set_click_trade(&mut self, side: Option<Side>) {
        self.with_plugin(|held: &mut Trading, chart| {
            chart.touch_view();
            held.click = side;
        });
    }

    fn click_trade(&self) -> Option<Side> {
        self.plugin::<Trading>()?.click
    }

    fn set_trade_marks(&mut self, marks: Vec<TradeMark>) -> usize {
        self.with_plugin(|held: &mut Trading, chart| {
            chart.touch();
            held.marks = marks::kept(marks);
            held.marks.len()
        })
        .unwrap_or(0)
    }

    fn trade_marks(&self) -> &[TradeMark] {
        self.plugin::<Trading>().map_or(&[], |t| &t.marks)
    }
}

impl Trading {
    // The button under a point
    fn button_at(
        &self,
        chart: &Chart,
        frame: &Frame,
        at: Point,
    ) -> Option<(&TradeLine, LineButton)> {
        let (right, words) = (label_right(&frame.layout), &chart.locale().words);
        self.lines.lines().iter().find_map(|line| {
            let y = frame.price.y_of(self.lines.shown_price(line));
            let (_, buttons) = button_rects(line, words, right, y);
            let (button, _) = buttons.into_iter().find(|(_, r)| r.contains(at))?;
            Some((line, button))
        })
    }

    // The line a press takes, true with it when it took it by its label
    fn line_at(&self, chart: &Chart, frame: &Frame, p: &Pointer) -> Option<(&TradeLine, bool)> {
        let (right, words) = (label_right(&frame.layout), &chart.locale().words);
        let reach = line_reach(p.device);
        self.lines.hit(p.at, reach, right, &frame.price, words)
    }

    fn draw(&self, chart: &Chart, frame: &Frame, p: &mut dyn Painter) {
        let plot = frame.layout.plot;
        for line in self.lines.lines() {
            let y = frame.price.y_of(self.lines.shown_price(line));
            let color = tone(chart, line.tone);
            let stroke = if line.status == LineStatus::Confirmed {
                Stroke::solid(color, 1.0)
            } else {
                Stroke::dashed(color, 1.0)
            };
            p.stroke_path(
                &[Point::new(plot.x, y), Point::new(plot.right(), y)],
                stroke,
            );
            let (label, buttons) =
                button_rects(line, &chart.locale().words, label_right(&frame.layout), y);
            p.fill_round_rect(label, TAG_RADIUS, color);
            p.text(
                &line.label,
                Point::new(label.x + 5.0, y),
                TextStyle {
                    color: chart.theme.bg,
                    size: LABEL_TEXT,
                    align: Align::Left,
                    baseline: Baseline::Middle,
                },
            );
            for (button, rect) in buttons {
                p.fill_rect(rect, chart.theme.bg);
                let r = rect;
                p.stroke_path(
                    &[
                        Point::new(r.x, r.y),
                        Point::new(r.right(), r.y),
                        Point::new(r.right(), r.bottom()),
                        Point::new(r.x, r.bottom()),
                        Point::new(r.x, r.y),
                    ],
                    Stroke::solid(color, 1.0),
                );
                p.text(
                    chart.locale().words.text(button.word()),
                    Point::new(r.x + r.width / 2.0, y),
                    TextStyle {
                        color,
                        size: LABEL_TEXT,
                        align: Align::Center,
                        baseline: Baseline::Middle,
                    },
                );
            }
        }
    }

    fn draw_tags(&self, chart: &Chart, frame: &Frame, p: &mut dyn Painter) {
        for line in self.lines.lines() {
            let price = self.lines.shown_price(line);
            let y = frame.price.y_of(price);
            if y >= 0.0 && y <= frame.layout.plot.bottom() {
                let text = chart.locale().numbers.text(price, chart.decimals());
                chart.tag(p, frame, y, &text, tone(chart, line.tone), chart.theme.bg);
            }
        }
    }
}

fn tone(chart: &Chart, tone: LineTone) -> Rgba {
    match tone {
        LineTone::Buy | LineTone::Target => chart.theme.up,
        LineTone::Sell | LineTone::Stop => chart.theme.down,
        LineTone::Position => chart.theme.accent,
        LineTone::Draft => chart.theme.muted,
    }
}

impl Plugin for Trading {
    fn id(&self) -> &'static str {
        ID
    }

    fn hooks(&self) -> Hooks {
        let lines = Hooks::paint(Place::Lines) | Hooks::paint(Place::Tags);
        let paints = Hooks::paint(Place::Overlay) | lines;
        paints | Hooks::LEVELS | Hooks::POINTER | Hooks::CLICK | Hooks::TAGS
    }

    fn rank(&self) -> u8 {
        rank::TRADING
    }

    // A dragged line counts at its price before the drag, so the scale never chases the pointer
    fn levels(&self, _: &Chart, mode: ScaleMode) -> Option<(f64, f64)> {
        if !self.fit {
            return None;
        }
        let prices = self.lines.lines().iter().map(|l| to_f64(l.price));
        prices
            .filter(|p| p.is_finite() && (mode != ScaleMode::Log || *p > 0.0))
            .fold(None, |r, p| joined(r, Some((p, p))))
    }

    fn marks(&self, _: &Chart) -> bool {
        !self.lines.lines().is_empty()
    }

    fn hover(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Cursor> {
        if self.button_at(chart, frame, p.at).is_some() {
            return Some(Cursor::Press);
        }
        let (line, _) = self.line_at(chart, frame, p)?;
        line.draggable.then_some(Cursor::Rows)
    }

    fn press(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Option<Response> {
        let report = |event| Some(Response::with(ChartEvent::plugin(event)));
        if let Some((line, button)) = self.button_at(chart, frame, p.at) {
            return report(TradingEvent::Button {
                id: line.id.clone(),
                button,
            });
        }
        let (line, label) = self.line_at(chart, frame, p)?;
        let row = frame.price.y_of(self.lines.shown_price(line));
        let (id, reason) = (line.id.clone(), line.lock_reason.clone());
        if self.lines.begin(&id) {
            self.grab = Some(RowGrab::new(p, row, label));
            chart.hold(ID, Cursor::Rows, true);
            return Some(Response::redraw());
        }
        report(TradingEvent::Locked { id, reason })
    }

    fn drag(&mut self, chart: &mut Chart, frame: &Frame, p: &Pointer) -> Response {
        let Some(grab) = &mut self.grab else {
            return Response::default();
        };
        match grab.follow(p) {
            Follow::Resting => Response::default(),
            Follow::Row(y) => {
                self.lines.drag_to(y, &frame.price);
                Response::redraw()
            }
            Follow::Sideways(from) => {
                self.let_go(chart);
                chart.pan_from(p, from)
            }
        }
    }

    fn release(&mut self, chart: &mut Chart, _: &Pointer, cancelled: bool) -> Response {
        let moved = self.grab.take().is_some_and(|g| g.grab.moved);
        if cancelled || !moved {
            self.lines.cancel();
            return Response::redraw();
        }
        match self.lines.drop_line(chart.terms()) {
            Some(drop) => Response::with(ChartEvent::plugin(TradingEvent::Dropped(drop))),
            None => Response::redraw(),
        }
    }

    fn let_go(&mut self, _: &mut Chart) {
        self.grab = None;
        self.lines.cancel();
    }

    fn click(&mut self, chart: &mut Chart, frame: &Frame, at: Point) -> Option<Response> {
        let side = self.click?;
        let price = from_chart(frame.price.value_at(at.y))
            .and_then(|v| snap_to_tick(v, chart.terms().tick_size))?;
        Some(Response::with(ChartEvent::plugin(TradingEvent::TradeAt {
            side,
            price,
            order_type: entry_type_at(side, price, chart.ltp()),
        })))
    }

    fn takes_clicks(&self) -> bool {
        self.click.is_some()
    }

    fn tag_rows(&self, chart: &Chart, frame: &Frame, taken: &mut Taken) {
        for line in self.lines.lines() {
            chart.take_tag_row(frame, self.lines.shown_price(line), taken);
        }
    }

    fn paint(&self, chart: &Chart, frame: &Frame, place: Place, p: &mut dyn Painter) {
        match place {
            Place::Overlay => marks::draw(&self.marks, chart, p, frame),
            Place::Lines => self.draw(chart, frame, p),
            _ => self.draw_tags(chart, frame, p),
        }
    }
}

#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod tests;
