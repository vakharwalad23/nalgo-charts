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
| `nalgo_chart_core.wasm` | the core alone | 126,552 | 314,181 |
| `nalgo_chart.wasm` | the core and every plugin | 262,483 | 663,958 |
| `nalgo_indicators.wasm` | the indicator language, loaded on demand | 224,369 | 640,410 |

Name the plugins to build another set as `nalgo_chart.wasm`:

```bash
make wasm PLUGINS="drawings alerts"
```

The exports of a plugin that is left out are absent, so a page tests for one with
`'nalgo_chart_set_alert' in exports`. The indicator language is needed only with `indicators`.

A test holds the core to 135,000 bytes gzip.

## Native libraries

The features have the same names. `nsl` links the indicator language into the library:

```bash
cargo build --release -p nalgo-charts-ffi --no-default-features --features "drawings nsl"
```
