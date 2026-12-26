# Builds

Each plugin is a Cargo feature, so a build holds only what an app uses.

## Rust

```toml
[dependencies]
nalgo-charts = { version = "0.1", features = ["drawings", "alerts"] }
```

`plugins` turns on every plugin, and `full` the scenes, the language, the importer and time zones by
name too.

## WebAssembly

`make wasm` writes three modules to `dist/wasm`:

| Module | Holds | gzip -9 | raw |
|---|---|---|---|
| `nalgo_chart_core.wasm` | the core alone | 121,732 | 282,112 |
| `nalgo_chart.wasm` | the core and every plugin | 250,353 | 586,669 |
| `nalgo_indicators.wasm` | the indicator language, loaded on demand | 187,199 | 517,990 |

Name the plugins to build another set as `nalgo_chart.wasm`:

```bash
make wasm PLUGINS="drawings alerts"
```

The exports of a plugin that is left out are absent, so a page tests for one with
`'nalgo_chart_set_alert' in exports`. The indicator language is needed only with `indicators`.

The chart modules go through `wasm-opt -O3` of Binaryen. A test holds the core to 135,000 bytes gzip and
the full one to 255,000.

## The strategy feature

The parser and checker of `nalgo-charts-lang` can also read texts that start with `strategy` and hold
orders. The code that runs such a text is not part of this project, so the `strategy` feature is off by
default and no web module has it. A test looks for its words in `nalgo_indicators.wasm`. Without the
feature, `strategy` on the first line is an error like any other word.

## Native libraries

The features have the same names. `nsl` links the indicator language into the library:

```bash
cargo build --release -p nalgo-charts-ffi --no-default-features --features "drawings nsl"
```

`make libraries` builds the ones the Flutter package downloads: macOS, iOS and its simulator, Android,
Linux with glibc 2.30 or newer, and Windows on x86-64. It needs a Mac with Xcode, the Android NDK and
Docker, and ends in `dist/libraries` with the hashes in `packages/flutter/libraries.json`. Each Linux
one draws a chart before the script ends.
