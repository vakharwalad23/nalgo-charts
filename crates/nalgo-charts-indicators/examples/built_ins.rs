//! Writes the built-in indicators as a JavaScript module for the web package, or as a Dart file for
//! the Flutter package when asked for `dart`.

use std::env;
use std::io::{self, Write};

use nalgo_charts_core::json::Json;
use nalgo_charts_indicators::BUILT_INS;

fn main() -> io::Result<()> {
    match env::args().nth(1).as_deref() {
        Some("dart") => dart(),
        _ => script(),
    }
}

fn script() -> io::Result<()> {
    let list = BUILT_INS.iter().map(|one| {
        Json::object([
            ("id", one.id.into()),
            ("name", one.name.into()),
            ("description", one.description.into()),
            ("source", one.text.into()),
        ])
    });
    writeln!(
        io::stdout(),
        "export const builtIns = {}",
        Json::List(list.collect())
    )
}

fn dart() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "// ignore_for_file: prefer_single_quotes\n\nimport 'options.dart';\n"
    )?;
    writeln!(
        out,
        "/// The indicators that come with the engine, to pick from and to start a text of one's own."
    )?;
    writeln!(out, "const List<ChartIndicator> builtInIndicators = [")?;
    for one in BUILT_INS {
        writeln!(
            out,
            "ChartIndicator(id: {}, name: {}, description: {}, source: {}),",
            text(one.id),
            text(one.name),
            text(one.description),
            text(one.text)
        )?;
    }
    writeln!(out, "];")
}

// Dart reads a JSON string as it is, but for the dollar
fn text(value: &str) -> String {
    Json::from(value).to_string().replace('$', "\\$")
}
