//! Writes the built-in indicators as a JavaScript module, for the web package.

use std::io::{self, Write};

use nalgo_charts_core::json::Json;
use nalgo_charts_indicators::BUILT_INS;

fn main() -> io::Result<()> {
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
