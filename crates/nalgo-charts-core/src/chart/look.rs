//! How the chart looks beyond its theme: candle parts, grid, axis, labels, legend and text, in
//! one document a host sets whole.

use super::Chart;
use crate::json::Json;
use crate::locale::Locale;
use crate::paint::{Dash, Rgba, Stroke};
use crate::scale::{Reading, Scale, ScaleMode};
use crate::units::{Unit, UnitKind};

/// Text sizes a host may set, in pixels, and the one a chart opens with.
const TEXT_RANGE: (f64, f64) = (9.0, 16.0);
const TEXT_PX: f64 = 11.0;
/// Longest watermark, in characters.
const MAX_WATERMARK: usize = 40;

/// Colors of parts the theme draws in one of its own colors; `None` keeps that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LookColors {
    /// Outline of rising candles.
    pub up_border: Option<Rgba>,
    /// Outline of falling candles.
    pub down_border: Option<Rgba>,
    /// Wicks of rising candles.
    pub up_wick: Option<Rgba>,
    /// Wicks of falling candles.
    pub down_wick: Option<Rgba>,
    /// Volume of rising bars, with its own opacity.
    pub up_volume: Option<Rgba>,
    /// Volume of falling bars, with its own opacity.
    pub down_volume: Option<Rgba>,
    /// The price line of the line types.
    pub line: Option<Rgba>,
    /// Crosshair lines.
    pub crosshair: Option<Rgba>,
    /// Crosshair tags.
    pub tag: Option<Rgba>,
    /// Text on the crosshair tags.
    pub tag_text: Option<Rgba>,
    /// Axis labels.
    pub axis: Option<Rgba>,
    /// Lines where sessions begin.
    pub session: Option<Rgba>,
}

/// Lines behind the bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLook {
    /// A line at each price label.
    pub horizontal: bool,
    /// A line at each time label.
    pub vertical: bool,
    /// A line where each session begins, on timeframes under a day.
    pub sessions: bool,
    /// How the price and time lines are dashed.
    pub dash: Dash,
}

/// The price axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AxisLook {
    /// On the left of the bars.
    pub left: bool,
    /// Higher prices at the bottom.
    pub inverted: bool,
    /// The price range keeps its proportion to the bar width while zooming.
    pub locked_ratio: bool,
    /// The fit follows the price series alone.
    pub price_only: bool,
}

/// Lines and tags at prices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelsLook {
    /// The last price's tag, with the countdown under it.
    pub last_price: bool,
    /// The last price's line.
    pub last_price_line: bool,
    /// Markers at the highest and lowest price on screen.
    pub high_low: bool,
    /// The previous session's close.
    pub previous_close: bool,
    /// Tags of the best bid and ask.
    pub bid_ask: bool,
    /// Lines of the best bid and ask.
    pub bid_ask_lines: bool,
    /// Tags of the overlays' last values.
    pub indicator_values: bool,
    /// Names beside those tags.
    pub indicator_names: bool,
    /// Moves tags apart so none covers another.
    pub avoid_overlap: bool,
}

/// What the legend shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegendLook {
    /// Open, high, low and close.
    pub prices: bool,
    /// Change from the previous bar's close.
    pub change: bool,
    /// Volume.
    pub volume: bool,
    /// Indicators and their values.
    pub indicators: bool,
}

/// The whole look.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Colors over the theme's.
    pub colors: LookColors,
    /// Candles have an outline in its own color.
    pub borders: bool,
    /// Candles have wicks.
    pub wicks: bool,
    /// Lines behind the bars.
    pub grid: GridLook,
    /// How the crosshair is dashed.
    pub crosshair: Dash,
    /// The price axis.
    pub axis: AxisLook,
    /// The unit prices read in; `None` writes them as quoted.
    pub unit: Option<Unit>,
    /// Lines and tags at prices.
    pub labels: LabelsLook,
    /// The legend.
    pub legend: LegendLook,
    /// Text size in pixels.
    pub text: f64,
    /// Faint text behind the bars; empty for none.
    pub watermark: String,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            colors: LookColors::default(),
            borders: false,
            wicks: true,
            grid: GridLook {
                horizontal: true,
                vertical: true,
                sessions: false,
                dash: Dash::Solid,
            },
            crosshair: Dash::Dashed,
            axis: AxisLook::default(),
            unit: None,
            labels: LabelsLook {
                last_price: true,
                last_price_line: true,
                high_low: false,
                previous_close: false,
                bid_ask: false,
                bid_ask_lines: false,
                indicator_values: false,
                indicator_names: false,
                avoid_overlap: true,
            },
            legend: LegendLook {
                prices: true,
                change: false,
                volume: true,
                indicators: true,
            },
            text: TEXT_PX,
            watermark: String::new(),
        }
    }
}

// Reads the fields of one object of the document; a field that does not read marks it bad
struct Fields<'a> {
    raw: Option<&'a Json>,
    good: bool,
}

impl<'a> Fields<'a> {
    fn of(doc: &'a Json, name: &str) -> Self {
        let raw = doc.get(name).filter(|v| **v != Json::Null);
        Self {
            raw,
            good: raw.is_none_or(|v| matches!(v, Json::Object(_))),
        }
    }

    fn read<T>(&mut self, name: &str, read: impl Fn(&Json) -> Option<T>) -> Option<T> {
        let found = self.raw?.optional(name, read);
        self.good &= found.is_some();
        found.flatten()
    }

    fn flag(&mut self, name: &str, into: &mut bool) {
        if let Some(on) = self.read(name, Json::bool) {
            *into = on;
        }
    }

    fn dash(&mut self, name: &str, into: &mut Dash) {
        if let Some(dash) = self.read(name, |v| Dash::from_name(v.text()?)) {
            *into = dash;
        }
    }

    fn color(&mut self, name: &str, into: &mut Option<Rgba>) {
        *into = self.read(name, |v| Rgba::parse(v.text()?));
    }
}

impl Look {
    /// A look from its JSON document; a missing or null field keeps its default. `None` when
    /// any field holds something it cannot.
    pub fn from_json(doc: &Json) -> Option<Self> {
        let mut look = Self::default();
        let mut top = Fields {
            raw: Some(doc),
            good: matches!(doc, Json::Object(_)),
        };
        top.flag("borders", &mut look.borders);
        top.flag("wicks", &mut look.wicks);
        top.dash("crosshair", &mut look.crosshair);
        look.unit = top.read("unit", Unit::from_json);
        if let Some(px) = top.read("text", Json::number) {
            look.text = crate::number::within(px, TEXT_RANGE.0, TEXT_RANGE.1);
        }
        if let Some(text) = top.read("watermark", |v| v.text().map(str::to_owned)) {
            look.watermark = text.chars().take(MAX_WATERMARK).collect();
        }

        let c = &mut look.colors;
        let mut colors = Fields::of(doc, "colors");
        for (name, into) in [
            ("up_border", &mut c.up_border),
            ("down_border", &mut c.down_border),
            ("up_wick", &mut c.up_wick),
            ("down_wick", &mut c.down_wick),
            ("up_volume", &mut c.up_volume),
            ("down_volume", &mut c.down_volume),
            ("line", &mut c.line),
            ("crosshair", &mut c.crosshair),
            ("tag", &mut c.tag),
            ("tag_text", &mut c.tag_text),
            ("axis", &mut c.axis),
            ("session", &mut c.session),
        ] {
            colors.color(name, into);
        }

        let mut grid = Fields::of(doc, "grid");
        grid.flag("horizontal", &mut look.grid.horizontal);
        grid.flag("vertical", &mut look.grid.vertical);
        grid.flag("sessions", &mut look.grid.sessions);
        grid.dash("style", &mut look.grid.dash);

        let mut axis = Fields::of(doc, "axis");
        axis.flag("left", &mut look.axis.left);
        axis.flag("inverted", &mut look.axis.inverted);
        axis.flag("locked_ratio", &mut look.axis.locked_ratio);
        axis.flag("price_only", &mut look.axis.price_only);

        let l = &mut look.labels;
        let mut labels = Fields::of(doc, "labels");
        for (name, into) in [
            ("last_price", &mut l.last_price),
            ("last_price_line", &mut l.last_price_line),
            ("high_low", &mut l.high_low),
            ("previous_close", &mut l.previous_close),
            ("bid_ask", &mut l.bid_ask),
            ("bid_ask_lines", &mut l.bid_ask_lines),
            ("indicator_values", &mut l.indicator_values),
            ("indicator_names", &mut l.indicator_names),
            ("avoid_overlap", &mut l.avoid_overlap),
        ] {
            labels.flag(name, into);
        }

        let mut legend = Fields::of(doc, "legend");
        legend.flag("prices", &mut look.legend.prices);
        legend.flag("change", &mut look.legend.change);
        legend.flag("volume", &mut look.legend.volume);
        legend.flag("indicators", &mut look.legend.indicators);

        [top, colors, grid, axis, labels, legend]
            .iter()
            .all(|f| f.good)
            .then_some(look)
    }

    /// Height of a tag on an axis.
    pub(crate) fn tag_height(&self) -> f64 {
        self.text + 7.0
    }

    /// Height of a legend row.
    pub(crate) fn legend_row(&self) -> f64 {
        self.text + 5.0
    }

    // The unit when it measures prices, which the legend and markers read in as well
    pub(crate) fn price_unit(&self) -> Option<&Unit> {
        self.unit.as_ref().filter(|u| u.kind == UnitKind::Price)
    }
}

// Price range per bar width and plot height, which a locked scale keeps while zooming; it holds
// only in the mapping it was taken in
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ratio {
    log: bool,
    value: f64,
}

impl Chart {
    /// Sets the whole look; false when it is the one in use.
    pub fn set_look(&mut self, look: Look) -> bool {
        if look == self.look {
            return false;
        }
        self.touch();
        let relock = look.axis.locked_ratio != self.look.axis.locked_ratio;
        self.look = look;
        if relock {
            self.relock();
        }
        true
    }

    /// The look in use.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// Takes the proportion of the price range to the bar width anew when the look locks it, as
    /// after a load or a change of the scale's mode.
    pub fn relock(&mut self) {
        self.ratio = None;
        if self.look.axis.locked_ratio && !self.bars.is_empty() {
            let scale = self.target_frame().price;
            self.lock_to(&scale);
        }
    }

    /// Keeps the proportion a hand stretched the axis to.
    pub(crate) fn lock_to(&mut self, scale: &Scale) {
        let value = (scale.top - scale.bottom) * self.view.bar_space() / scale.height;
        self.ratio =
            (self.look.axis.locked_ratio && value.is_finite() && value > 0.0).then_some(Ratio {
                log: scale.mode == ScaleMode::Log,
                value,
            });
    }

    /// The scale stretched about its middle to the locked proportion.
    pub(crate) fn locked(&self, scale: Scale) -> Scale {
        let log = scale.mode == ScaleMode::Log;
        let Some(ratio) = self.ratio.filter(|r| r.log == log) else {
            return scale;
        };
        let half = ratio.value * scale.height / self.view.bar_space() / 2.0;
        let mid = (scale.top + scale.bottom) / 2.0;
        Scale {
            top: mid + half,
            bottom: mid - half,
            ..scale
        }
    }

    /// Size of the text of labels, tags and the legend, in pixels.
    pub fn text_px(&self) -> f64 {
        self.look.text
    }

    pub(crate) fn crosshair_stroke(&self) -> Stroke {
        Stroke {
            color: self.look.colors.crosshair.unwrap_or(self.theme.muted),
            width: 1.0,
            dash: self.look.crosshair,
        }
    }

    pub(crate) fn axis_text(&self) -> Rgba {
        self.look.colors.axis.unwrap_or(self.theme.muted)
    }

    /// Fill and text of the crosshair tags.
    pub(crate) fn tag_colors(&self) -> (Rgba, Rgba) {
        let c = &self.look.colors;
        (
            c.tag.unwrap_or(self.theme.line),
            c.tag_text.unwrap_or(self.theme.text),
        )
    }

    pub(crate) fn line_color(&self) -> Rgba {
        self.look.colors.line.unwrap_or(self.theme.accent)
    }

    /// The text of a price on `scale`, in the unit when the scale reads in one.
    pub(crate) fn price_text(&self, scale: &Scale, value: f64, decimals: usize) -> String {
        let mut out = String::new();
        self.push_label(scale, value, decimals, &mut out);
        out
    }

    /// Appends the text of a price on `scale`.
    pub(crate) fn push_label(&self, scale: &Scale, value: f64, decimals: usize, out: &mut String) {
        let v = scale.reads.of(value);
        match (scale.reads.kind, &self.look.unit) {
            (Reading::Unit, Some(unit)) => unit.push(out, &self.locale.numbers, v, decimals),
            (Reading::Percent, _) => out.push_str(&self.locale.percent(v, decimals, true)),
            _ => self.locale.numbers.push(out, v, decimals),
        }
    }

    /// The text of a quoted price in the legend and on markers: in the unit when it measures
    /// prices, as quoted otherwise.
    pub(crate) fn quoted_text(&self, value: f64) -> String {
        let mut out = String::with_capacity(16);
        let (numbers, decimals) = (&self.locale.numbers, self.decimals());
        match self.look.price_unit() {
            Some(unit) => unit.push_price(&mut out, numbers, value, decimals),
            None => numbers.push(&mut out, value, decimals),
        }
        out
    }

    /// Sets how numbers and words are written; false when it is the locale in use.
    pub fn set_locale(&mut self, locale: Locale) -> bool {
        if locale == self.locale {
            return false;
        }
        self.touch();
        self.locale = locale;
        true
    }

    /// The locale in use.
    pub fn locale(&self) -> &Locale {
        &self.locale
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
