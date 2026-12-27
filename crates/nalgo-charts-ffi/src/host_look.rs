//! How the chart looks: series type, scale mode, the look document and the quote its levels show.

use nalgo_charts_core::chart::{ChartType, Look, Quote};
use nalgo_charts_core::json::Json;
use nalgo_charts_core::locale::Locale;
use nalgo_charts_core::scale::ScaleMode;

use super::{ChartHost, Flags};

impl ChartHost {
    /// Sets the price axis mode: 0 linear, 1 log, 2 percent, 3 indexed to 100; any other number
    /// is linear.
    pub fn set_scale_mode(&mut self, mode: u32) {
        let mode = match mode {
            1 => ScaleMode::Log,
            2 => ScaleMode::Percent,
            3 => ScaleMode::Indexed,
            _ => ScaleMode::Linear,
        };
        if self.chart.settings.scale != mode {
            self.chart.settings.scale = mode;
            self.chart.relock();
        }
    }

    /// Sets how the price series is drawn: 0 candles, 1 hollow candles, 2 bars, 3 Heikin Ashi,
    /// 4 line, 5 area, 6 baseline, 7 step line, 8 Renko; any other number is candles.
    pub fn set_chart_type(&mut self, kind: u32) {
        self.chart.set_chart_type(match kind {
            1 => ChartType::HollowCandles,
            2 => ChartType::Bars,
            3 => ChartType::HeikinAshi,
            4 => ChartType::Line,
            5 => ChartType::Area,
            6 => ChartType::Baseline,
            7 => ChartType::StepLine,
            8 => ChartType::Renko,
            _ => ChartType::Candles,
        });
    }

    /// Takes the look document in the text input. False, with the look kept, when a field of it
    /// is unreadable.
    pub fn set_look(&mut self, len: usize) -> bool {
        let Some(look) = self
            .text_value(len)
            .and_then(Json::parse)
            .and_then(|doc| Look::from_json(&doc))
        else {
            return false;
        };
        self.chart.set_look(look);
        true
    }

    /// Takes the locale document in the text input. False, with the locale kept, when a field of
    /// it is unreadable.
    pub fn set_locale(&mut self, len: usize) -> bool {
        let Some(locale) = self
            .text_value(len)
            .and_then(Json::parse)
            .and_then(|doc| Locale::from_json(&doc))
        else {
            return false;
        };
        self.chart.set_locale(locale);
        true
    }

    /// Sets the best bid and ask and the previous close; a value that is not finite has no level. True when the chart needs drawing again.
    pub fn set_quote(&mut self, bid: f64, ask: f64, previous_close: f64) -> bool {
        self.chart.set_quote(Quote {
            bid: Some(bid),
            ask: Some(ask),
            previous_close: Some(previous_close),
        })
    }

    /// Makes the change to drawings the object in the text input asks for; no flags, with nothing
    /// changed, when it does not read.
    pub fn edit_drawings(&mut self, len: usize) -> Flags {
        let ask = self.text_value(len).and_then(Json::parse);
        let done = ask.and_then(|ask| self.chart.edit_drawings(&ask));
        done.map_or_else(Flags::default, |response| self.respond(&response))
    }

    /// The size of a Renko brick, NaN for any other type.
    pub fn brick_size(&self) -> f64 {
        self.chart.brick_size().unwrap_or(f64::NAN)
    }

    /// The highest or lowest price on screen, NaN before bars load.
    pub fn screen_price(&self, top: bool) -> f64 {
        if self.chart.bars().is_empty() {
            return f64::NAN;
        }
        let scale = self.chart.frame().price;
        let (a, b) = (
            scale.value_at(scale.y),
            scale.value_at(scale.y + scale.height),
        );
        if top { a.max(b) } else { a.min(b) }
    }
}
