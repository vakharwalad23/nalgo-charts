//! Drawing calls: `plot`, `hline`, `fill`, `plotshape`, `plotchar` and `bgcolor`, as the
//! indicator's plot, hline, fill, marker and background items.

use super::ast::{Arg, E, Ex, Pos};
use super::calls::{Args, word};
use super::colors::opacity;
use super::model::{Unit, note};
use super::scope::{Cx, Mapper, Miss, Sym, TResult, Tx, Ty};

const PLOT: [&str; 14] = [
    "series",
    "title",
    "color",
    "linewidth",
    "style",
    "trackprice",
    "histbase",
    "offset",
    "join",
    "editable",
    "show_last",
    "display",
    "format",
    "precision",
];
const HLINE: [&str; 4] = ["price", "title", "color", "linestyle"];
const FILL: [&str; 3] = ["plot1", "plot2", "color"];
const SHAPE: [&str; 7] = [
    "series", "title", "style", "location", "color", "offset", "text",
];
const CHAR: [&str; 7] = [
    "series", "title", "char", "location", "color", "offset", "text",
];
const BG: [&str; 5] = ["color", "offset", "editable", "show_last", "title"];

/// Whether a call draws.
pub(super) fn is_drawing(name: &str) -> bool {
    matches!(
        name,
        "plot" | "hline" | "fill" | "plotshape" | "plotchar" | "bgcolor"
    )
}

fn plot_style(name: &str) -> Option<&'static str> {
    Some(match name.strip_prefix("plot.style_")? {
        "line" | "linebr" => "line",
        "stepline" | "stepline_diamond" | "steplinebr" => "step",
        "histogram" => "histogram",
        "columns" => "columns",
        "circles" => "circles",
        "area" | "areabr" => "area",
        "cross" => "crosses",
        _ => return None,
    })
}

fn shape(name: &str) -> &'static str {
    match name.strip_prefix("shape.").unwrap_or("") {
        "triangledown" | "arrowdown" => "triangle_down",
        "circle" => "circle",
        "square" | "diamond" => "square",
        "cross" | "xcross" => "cross",
        "labelup" | "labeldown" | "flag" => "label",
        _ => "triangle_up",
    }
}

fn location(name: Option<&str>) -> Option<&'static str> {
    match name {
        Some("location.belowbar" | "location.bottom") => Some("below"),
        Some("location.absolute") => None,
        _ => Some("above"),
    }
}

impl Mapper {
    fn title(&mut self, e: Option<&E>, fallback: &str) -> String {
        let wanted = match e.map(|e| &e.ex) {
            Some(Ex::Str(s)) if !s.is_empty() => s.clone(),
            _ => fallback.to_owned(),
        };
        let mut title = wanted.clone();
        let mut n = 2;
        while self.titles.contains(&title) {
            title = format!("{wanted} {n}");
            n += 1;
        }
        self.titles.insert(title.clone());
        title
    }

    fn color_option(&mut self, e: Option<&E>, cx: &Cx) -> TResult<Option<Tx>> {
        let Some(e) = e else {
            return Ok(None);
        };
        let t = self.one(e, cx)?;
        match t.ty {
            Ty::Color => Ok(Some(t)),
            Ty::Na => Ok(None),
            _ => Err(Miss::new(e.pos, "color", "a color is expected here")),
        }
    }

    /// Translates a drawing call into its item; the handle a `fill` can name comes back.
    pub(super) fn draw(
        &mut self,
        name: &str,
        args: &[Arg],
        pos: Pos,
        source: &str,
    ) -> TResult<Option<Sym>> {
        let cx = Cx::default();
        match name {
            "plot" => {
                let a = Args::bind(args, &PLOT);
                let value = self.arg(&a, 0, name, pos, &cx)?;
                let value = match value.ty {
                    Ty::Bool => Tx::from(
                        format!("if {} then 1 else 0", value.arg()),
                        Ty::Num,
                        &[&value],
                    ),
                    _ => value,
                };
                let title = self.title(a.get(1), "Plot");
                let mut text = format!(
                    "plot {} {}",
                    value.text,
                    nalgo_charts_lang::printer::quote(&title)
                );
                if let Some(c) = self.color_option(a.get(2), &cx)? {
                    text.push_str(&format!(" color {}", c.text));
                }
                if let Some(w) = a.get(3).map(|e| self.one(e, &cx)).transpose()?
                    && let Some(n) = w.literal()
                {
                    text.push_str(&format!(" width {}", n.clamp(1.0, 4.0).round()));
                }
                if let Some(style) = word(a.get(4)) {
                    match plot_style(style) {
                        Some(s) if s != "line" => text.push_str(&format!(" style {s}")),
                        Some(_) => {}
                        None => self.lost(
                            pos,
                            style,
                            "this plot style has no counterpart; drawn as a line",
                            source,
                        ),
                    }
                }
                if let Some(p) = a.get(13).map(|e| self.one(e, &cx)).transpose()?
                    && let Some(n) = p.literal()
                {
                    text.push_str(&format!(" precision {}", n.clamp(0.0, 10.0).round()));
                }
                if let Some(o) = a.get(7).map(|e| self.one(e, &cx)).transpose()?
                    && o.literal() != Some(0.0)
                {
                    self.lost(
                        pos,
                        "plot offset",
                        "plots are drawn on their own bar; the offset is left out",
                        source,
                    );
                }
                self.model.plots.push(Unit::line(pos, name, text));
                Ok(Some(Sym::Plot(title)))
            }
            "hline" => {
                let a = Args::bind(args, &HLINE);
                let value = self.arg(&a, 0, name, pos, &cx)?;
                let title = self.title(a.get(1), "Line");
                let mut text = format!(
                    "hline {} {}",
                    value.text,
                    nalgo_charts_lang::printer::quote(&title)
                );
                if let Some(c) = self.color_option(a.get(2), &cx)? {
                    text.push_str(&format!(" color {}", c.text));
                }
                match word(a.get(3)) {
                    Some("hline.style_dashed") => text.push_str(" style dashed"),
                    Some("hline.style_dotted") => text.push_str(" style dotted"),
                    _ => {}
                }
                self.model.plots.push(Unit::line(pos, name, text));
                Ok(Some(Sym::Hline(title)))
            }
            "fill" => {
                self.fill(args, pos)?;
                Ok(None)
            }
            "plotshape" | "plotchar" => {
                self.marker(name, args, pos, source)?;
                Ok(None)
            }
            _ => {
                self.background(args, pos)?;
                Ok(None)
            }
        }
    }

    // A construct lost from an item that is still drawn
    fn lost(&mut self, pos: Pos, what: &str, message: &str, source: &str) {
        self.model.drop(pos, what, message);
        self.model
            .plots
            .push(Unit::comment(pos, note(pos, what, source)));
    }

    fn edge(&mut self, e: Option<&E>, pos: Pos) -> TResult<String> {
        let Some(e) = e else {
            return Err(Miss::new(pos, "fill", "fill needs two plots or lines"));
        };
        let Ex::Name(n) = &e.ex else {
            return Err(Miss::new(
                e.pos,
                "fill",
                "fill is translated between plot or hline handles",
            ));
        };
        match self.lookup(n) {
            Some(Sym::Plot(t) | Sym::Hline(t)) => Ok(nalgo_charts_lang::printer::quote(t)),
            _ => Err(Miss::new(
                e.pos,
                "fill",
                format!("`{n}` is not a translated plot or hline"),
            )),
        }
    }

    fn fill(&mut self, args: &[Arg], pos: Pos) -> TResult<()> {
        let cx = Cx::default();
        if args.len() > 3 && args.iter().take(4).all(|a| a.name.is_none()) {
            return Err(Miss::new(pos, "fill", "gradient fills have no counterpart"));
        }
        let a = Args::bind(args, &FILL);
        let from = self.edge(a.get(0), pos)?;
        let to = self.edge(a.get(1), pos)?;
        let mut text = format!("fill {from}, {to}");
        if let Some(c) = self.color_option(a.get(2), &cx)? {
            text.push_str(&format!(" color {}", c.text));
            if let Some(t) = c.alpha {
                text.push_str(&format!(" opacity {}", opacity(t)));
            }
        }
        self.model.plots.push(Unit::line(pos, "fill", text));
        Ok(())
    }

    fn marker(&mut self, name: &str, args: &[Arg], pos: Pos, source: &str) -> TResult<()> {
        let cx = Cx::default();
        let a = Args::bind(args, if name == "plotshape" { &SHAPE } else { &CHAR });
        let value = self.arg(&a, 0, name, pos, &cx)?;
        let condition = match value.ty {
            Ty::Bool => value.text.clone(),
            _ => format!("not is_na({0}) and {0} != 0", value.arg()),
        };
        let label = match (a.get(6).map(|e| &e.ex), a.get(2).map(|e| &e.ex)) {
            (Some(Ex::Str(t)), _) => t.clone(),
            (_, Some(Ex::Str(c))) if name == "plotchar" => c.clone(),
            _ => String::new(),
        };
        let shape = if name == "plotchar" {
            "label"
        } else {
            shape(word(a.get(2)).unwrap_or("shape.xcross"))
        };
        let mut text = format!(
            "marker {condition} {} shape {shape}",
            nalgo_charts_lang::printer::quote(&label)
        );
        match location(word(a.get(3))) {
            Some(at) => text.push_str(&format!(" at {at}")),
            None if value.ty == Ty::Bool => {
                let what = "location.absolute";
                self.lost(
                    pos,
                    what,
                    "a condition has no price to stand at; drawn above the bar",
                    source,
                );
                text.push_str(" at above");
            }
            None => text.push_str(&format!(" at value {}", value.arg())),
        }
        if let Some(c) = self.color_option(a.get(4), &cx)? {
            text.push_str(&format!(" color {}", c.text));
        }
        self.model.plots.push(Unit::line(pos, name, text));
        Ok(())
    }

    fn background(&mut self, args: &[Arg], pos: Pos) -> TResult<()> {
        let cx = Cx::default();
        let a = Args::bind(args, &BG);
        let Some(e) = a.get(0) else {
            return Err(Miss::new(pos, "bgcolor", "bgcolor needs a color"));
        };
        let (condition, color) = self.split_color(e, &cx)?;
        let mut text = format!("background {}", condition.text);
        if let Some(c) = color {
            text.push_str(&format!(" color {}", c.text));
            if let Some(t) = c.alpha {
                text.push_str(&format!(" opacity {}", opacity(t)));
            }
        }
        self.model.plots.push(Unit::line(pos, "bgcolor", text));
        Ok(())
    }

    // A per-bar color as the bars it tints and the color it tints them with: `na` branches of
    // a conditional become the bars left untinted
    fn split_color(&mut self, e: &E, cx: &Cx) -> TResult<(Tx, Option<Tx>)> {
        let yes = Tx::atom("true", Ty::Bool, true, true);
        match &e.ex {
            Ex::Na => Ok((Tx::atom("false", Ty::Bool, true, true), None)),
            Ex::Ternary(c, a, b) => {
                let c = self.one(c, cx)?;
                let (ca, xa) = self.split_color(a, cx)?;
                let (cb, xb) = self.split_color(b, cx)?;
                let condition = match (ca.text.as_str(), cb.text.as_str()) {
                    ("true", "false") => c.clone(),
                    ("false", "true") => Tx::from(format!("not {}", c.arg()), Ty::Bool, &[&c]),
                    ("true", "true") => yes,
                    ("false", "false") => ca.clone(),
                    ("true", _) => {
                        Tx::from(format!("{} or {}", c.arg(), cb.arg()), Ty::Bool, &[&c, &cb])
                    }
                    ("false", _) => Tx::from(
                        format!("not {} and {}", c.arg(), cb.arg()),
                        Ty::Bool,
                        &[&c, &cb],
                    ),
                    (_, "true") => Tx::from(
                        format!("not {} or {}", c.arg(), ca.arg()),
                        Ty::Bool,
                        &[&c, &ca],
                    ),
                    (_, "false") => Tx::from(
                        format!("{} and {}", c.arg(), ca.arg()),
                        Ty::Bool,
                        &[&c, &ca],
                    ),
                    _ => Tx::from(
                        format!(
                            "({} and {}) or (not {} and {})",
                            c.arg(),
                            ca.arg(),
                            c.arg(),
                            cb.arg()
                        ),
                        Ty::Bool,
                        &[&c, &ca, &cb],
                    ),
                };
                let color = match (xa, xb) {
                    (Some(x), Some(y)) => Some(super::expr::conditional(&c, &x, &y)),
                    (Some(x), None) | (None, Some(x)) => Some(x),
                    (None, None) => None,
                };
                Ok((condition, color))
            }
            _ => {
                let t = self.one(e, cx)?;
                match t.ty {
                    Ty::Color => Ok((yes, Some(t))),
                    Ty::Na => Ok((Tx::atom("false", Ty::Bool, true, true), None)),
                    _ => Err(Miss::new(e.pos, "bgcolor", "a color is expected here")),
                }
            }
        }
    }
}
