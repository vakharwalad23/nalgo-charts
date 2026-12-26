//! Colors: Pine's named colors, `#rrggbbaa` literals, `color.new` and `color.rgb`.

use super::ast::{Arg, Pos};
use super::calls::Args;
use super::scope::{Cx, Mapper, Miss, TResult, Tx, Ty};

/// Pine's named colors and their values.
const NAMED: [(&str, &str); 17] = [
    ("aqua", "#00bcd4"),
    ("black", "#363a45"),
    ("blue", "#2962ff"),
    ("fuchsia", "#e040fb"),
    ("gray", "#787b86"),
    ("green", "#4caf50"),
    ("lime", "#00e676"),
    ("maroon", "#880e4f"),
    ("navy", "#311b92"),
    ("olive", "#808000"),
    ("orange", "#ff9800"),
    ("purple", "#9c27b0"),
    ("red", "#f23645"),
    ("silver", "#b2b5be"),
    ("teal", "#089981"),
    ("white", "#ffffff"),
    ("yellow", "#fdd835"),
];

fn color(hex: String, alpha: Option<f64>) -> Tx {
    Tx {
        alpha,
        ..Tx::atom(hex, Ty::Color, true, true)
    }
}

/// A `#rrggbb` or `#rrggbbaa` literal; the alpha byte becomes a Pine transparency.
pub(super) fn literal(text: &str, pos: Pos) -> TResult<Tx> {
    let hex = text.trim_start_matches('#');
    match hex.len() {
        6 => Ok(color(format!("#{hex}"), None)),
        8 => {
            let alpha = u8::from_str_radix(hex.get(6..8).unwrap_or("ff"), 16).unwrap_or(255);
            let transparency = (255.0 - f64::from(alpha)) / 255.0 * 100.0;
            Ok(color(
                format!("#{}", hex.get(..6).unwrap_or("000000")),
                Some(transparency),
            ))
        }
        _ => Err(Miss::new(pos, "color", format!("`{text}` is not a color"))),
    }
}

/// A named color such as `color.red`.
pub(super) fn named(name: &str) -> Option<Tx> {
    let short = name.strip_prefix("color.")?;
    NAMED
        .iter()
        .find(|(n, _)| *n == short)
        .map(|(_, hex)| color((*hex).to_owned(), None))
}

impl Mapper {
    pub(super) fn color_call(
        &mut self,
        name: &str,
        args: &[Arg],
        pos: Pos,
        cx: &Cx,
    ) -> TResult<Tx> {
        match name {
            "color.new" => {
                let a = Args::bind(args, &["color", "transp"]);
                let base = self.arg(&a, 0, name, pos, cx)?;
                let transp = self.arg_or(&a, 1, Tx::num(0.0), cx)?;
                let mut out = base;
                out.alpha = transp.literal().or(out.alpha);
                Ok(out)
            }
            "color.rgb" => {
                let a = Args::bind(args, &["red", "green", "blue", "transp"]);
                let mut parts = [0u8; 3];
                for (i, slot) in parts.iter_mut().enumerate() {
                    let t = self.arg(&a, i, name, pos, cx)?;
                    let Some(v) = t.literal() else {
                        return Err(Miss::new(
                            pos,
                            name,
                            "color.rgb is translated only with numbers written in the text",
                        ));
                    };
                    *slot = v.clamp(0.0, 255.0).round() as u8;
                }
                let transp = self.arg_or(&a, 3, Tx::num(0.0), cx)?;
                Ok(color(
                    format!("#{:02x}{:02x}{:02x}", parts[0], parts[1], parts[2]),
                    transp.literal(),
                ))
            }
            _ => Err(Miss::new(
                pos,
                name,
                format!("`{name}` has no counterpart; use a fixed color or an if expression"),
            )),
        }
    }
}

/// An opacity from a Pine transparency, such as `20%` for 80.
pub(super) fn opacity(transparency: f64) -> String {
    let value = (100.0 - transparency).clamp(0.0, 100.0);
    format!(
        "{}%",
        super::expr::number_text((value * 100.0).round() / 100.0)
    )
}
