//! Items of the indicator form: placement, plots, lines, fills, markers and backgrounds, and
//! `use indicator` in strategies.

use super::{Bail, PResult, Parser};
use crate::diag::Span;
use crate::tree::{
    Background, Expr, Fill, Hline, Item, LineStyle, Marker, MarkerAt, MarkerShape, Placement, Plot,
    PlotStyle,
};

impl Parser {
    pub(crate) fn chart_item(&mut self, word: &str, start: Span) -> PResult<Item> {
        match word {
            "overlay" => Ok(Item::Placement {
                placement: Placement::Overlay,
                span: start,
            }),
            "pane" => Ok(Item::Placement {
                placement: Placement::Pane,
                span: start,
            }),
            "plot" => self.plot(start),
            "hline" => self.hline(start),
            "fill" => self.fill(start),
            "marker" => self.marker(start),
            "background" => self.background(start),
            _ => self.use_indicator(start),
        }
    }

    fn color_option(&mut self, slot: &mut Option<Expr>, at: Span) -> PResult<()> {
        if slot.is_some() {
            self.duplicate("color", at);
        }
        *slot = Some(self.expr()?);
        Ok(())
    }

    fn small_count(&mut self, what: &str, slot: &mut Option<u32>, at: Span) -> PResult<()> {
        if slot.is_some() {
            self.duplicate(what, at);
        }
        *slot = Some(self.count(what)?);
        Ok(())
    }

    fn keyword<T: Copy>(
        &mut self,
        what: &str,
        all: &[T],
        word_of: fn(T) -> &'static str,
    ) -> PResult<T> {
        let (word, span) = self.word(what)?;
        if let Some(found) = all.iter().find(|v| word_of(**v) == word) {
            return Ok(*found);
        }
        let names: Vec<&str> = all.iter().map(|v| word_of(*v)).collect();
        self.diagnostics.error(
            "unknown_option",
            format!("unknown {what} `{word}`; use {}", names.join(", ")),
            span,
            "",
        );
        Err(Bail)
    }

    fn plot(&mut self, start: Span) -> PResult<Item> {
        let value = self.expr()?;
        let (title, _) = self.string("the plot title in quotes")?;
        let mut plot = Plot {
            value,
            title,
            color: None,
            width: None,
            style: None,
            precision: None,
            span: start,
        };
        loop {
            let at = self.span();
            if self.eat_word("color") {
                self.color_option(&mut plot.color, at)?;
            } else if self.eat_word("width") {
                self.small_count("width", &mut plot.width, at)?;
            } else if self.eat_word("precision") {
                self.small_count("precision", &mut plot.precision, at)?;
            } else if self.eat_word("style") {
                if plot.style.is_some() {
                    self.duplicate("style", at);
                }
                plot.style = Some(self.keyword("plot style", &PlotStyle::ALL, PlotStyle::word)?);
            } else {
                break;
            }
        }
        Ok(Item::Plot(plot))
    }

    fn hline(&mut self, start: Span) -> PResult<Item> {
        let value = self.expr()?;
        let (title, _) = self.string("the line title in quotes")?;
        let mut hline = Hline {
            value,
            title,
            color: None,
            style: None,
            span: start,
        };
        loop {
            let at = self.span();
            if self.eat_word("color") {
                self.color_option(&mut hline.color, at)?;
            } else if self.eat_word("style") {
                if hline.style.is_some() {
                    self.duplicate("style", at);
                }
                hline.style = Some(self.keyword("line style", &LineStyle::ALL, LineStyle::word)?);
            } else {
                break;
            }
        }
        Ok(Item::Hline(hline))
    }

    fn opacity(&mut self, slot: &mut Option<Expr>, at: Span) -> PResult<()> {
        if slot.is_some() {
            self.duplicate("opacity", at);
        }
        *slot = Some(self.expr()?);
        Ok(())
    }

    fn fill(&mut self, start: Span) -> PResult<Item> {
        let from = self.expr()?;
        self.eat_sym(",");
        let to = self.expr()?;
        let mut fill = Fill {
            from,
            to,
            color: None,
            opacity: None,
            span: start,
        };
        loop {
            let at = self.span();
            if self.eat_word("color") {
                self.color_option(&mut fill.color, at)?;
            } else if self.eat_word("opacity") {
                self.opacity(&mut fill.opacity, at)?;
            } else {
                break;
            }
        }
        Ok(Item::Fill(fill))
    }

    fn marker(&mut self, start: Span) -> PResult<Item> {
        let condition = self.expr()?;
        let (text, _) = self.string("the marker text in quotes")?;
        let mut marker = Marker {
            condition,
            text,
            shape: None,
            at: None,
            color: None,
            span: start,
        };
        loop {
            let at = self.span();
            if self.eat_word("color") {
                self.color_option(&mut marker.color, at)?;
            } else if self.eat_word("shape") {
                if marker.shape.is_some() {
                    self.duplicate("shape", at);
                }
                marker.shape =
                    Some(self.keyword("marker shape", &MarkerShape::ALL, MarkerShape::word)?);
            } else if self.eat_word("at") {
                if marker.at.is_some() {
                    self.duplicate("at", at);
                }
                marker.at = Some(if self.eat_word("above") {
                    MarkerAt::Above
                } else if self.eat_word("below") {
                    MarkerAt::Below
                } else if self.eat_word("value") {
                    MarkerAt::Value {
                        value: self.expr()?,
                    }
                } else {
                    return self.fail("`above`, `below` or `value`");
                });
            } else {
                break;
            }
        }
        Ok(Item::Marker(marker))
    }

    fn background(&mut self, start: Span) -> PResult<Item> {
        let condition = self.expr()?;
        let mut background = Background {
            condition,
            color: None,
            opacity: None,
            span: start,
        };
        loop {
            let at = self.span();
            if self.eat_word("color") {
                self.color_option(&mut background.color, at)?;
            } else if self.eat_word("opacity") {
                self.opacity(&mut background.opacity, at)?;
            } else {
                break;
            }
        }
        Ok(Item::Background(background))
    }

    fn use_indicator(&mut self, start: Span) -> PResult<Item> {
        self.expect_word("indicator")?;
        let (name, _) = self.string("the indicator name in quotes")?;
        self.expect_word("version")?;
        let version = self.count("the version number")?;
        self.expect_word("as")?;
        let (alias, _) = self.name("the name to call it by")?;
        Ok(Item::UseIndicator {
            name,
            version,
            alias,
            span: start,
        })
    }
}
