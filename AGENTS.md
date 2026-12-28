# Working on nalgo-charts

This page is for everyone who changes the code, people and coding agents alike. It is the one source
of the rules; other files only point here.

nalgo-charts is a candle chart engine in Rust that any app can host: Rust programs, web pages,
Flutter and React Native apps. It is for every market: stocks, futures, forex and crypto. Its reason to exist is speed.

## Layout

| Path | Holds |
|---|---|
| `crates/nalgo-charts` | the crate people install |
| `crates/nalgo-charts-core` | the engine: bars, view, scales, panes, input, motion, layers |
| `crates/nalgo-charts-scene` | paint calls as triangles, clips and glyphs |
| `crates/nalgo-charts-ffi` | the C ABI and WebAssembly exports, and the loader of the web modules |
| `crates/nalgo-charts-lang` | the indicator language: parser, checker, functions, runner |
| `crates/nalgo-charts-lang-wasm` | the language as a WebAssembly module of its own |
| `crates/nalgo-charts-indicators` | plugin: indicators over the bars and in panes, the engine interface, the built-in ones |
| `crates/nalgo-charts-import` | the indicator importer |
| `crates/nalgo-charts-detect` | chart pattern detection on closed bars |
| `crates/nalgo-charts-sessions` | plugin: shaded and labelled time ranges, such as an auction |
| `crates/nalgo-charts-compare` | plugin: other symbols as lines on the price pane |
| `crates/nalgo-charts-alerts` | plugin: price alert lines: dragged, asked for at the crosshair, fired by trades |
| `crates/nalgo-charts-renko` | plugin: bricks of one size in place of bars |
| `crates/nalgo-charts-replay` | plugin: shows past bars one by one |
| `crates/nalgo-charts-trading` | plugin: order lines, click trading and trade marks |
| `crates/nalgo-charts-drawings` | plugin: drawing tools with their history |
| `crates/nalgo-charts-shapes` | plugin: shapes an app places by time and price |
| `crates/nalgo-charts-patterns` | plugin: chart patterns drawn over the bars |
| `crates/nalgo-charts-volume-profile` | plugin: volume by price of the bars on screen |
| `crates/nalgo-charts-time` | timestamps, dates and time zones |
| `packages/web` | the npm package: painters, input, options, the custom element and the framework wrappers |
| `packages/flutter` | the pub.dev package: controller, view, painters, the FFI and WebAssembly engines, the build hook |
| `packages/react_native` | the npm package for React Native and Expo: native module, frames and touches on the UI thread, Expo plugin |
| `packages/web_ui` | the npm package of the ready-made controls, as custom elements |
| `packages/flutter_ui` | the pub.dev package of the same controls as widgets |
| `ui/` | colors, sizes, words, tools and pictures both sets of controls draw from |
| `demo/` | the demo site: a switch for each plugin, and the ready-made controls |
| `bench/` | benchmarks and their saved results; `bench/web` compares with other libraries in a browser |
| `docs/benchmarks.md` | the numbers and how to repeat them |
| `docs/language.md` | the indicator language and its generated reference |
| `docs/importer.md` | what the importer reads, what it leaves out and where rules differ |
| `docs/provenance.md` | where code, formulas and test data come from |
| `docs/plugins.md` | the plugins, their order, writing one, and shapes of an app's own |
| `docs/rust.md` | the chart in a Rust program: a picture, a window, painters, scenes |
| `docs/live-data.md` | bars, trades, older bars and gaps on every platform |
| `docs/saved-state.md` | keeping what a reader did |
| `docs/theming.md` | colors and look |
| `docs/web.md` | the chart on a web page: first chart, live data, frameworks, content security policy |
| `docs/flutter.md` | the chart in a Flutter app: first chart, live data, input, libraries |
| `docs/react-native.md` | the chart in a React Native or Expo app: install, first chart, live data, touches |
| `docs/ui.md` | the ready-made controls: data, storage, orders, words, colors, keys |
| `docs/builds.md` | builds with a chosen set of plugins and their sizes |
| `docs/testing.md` | running the tests on each platform, what needs a person, and traps of the tools |
| `docs/release.md` | what a release waits for, and the devices it was tried on |
| `docs/markets.md` | time zones, timeframes, prices, number formats, words and scripts |
| `docs/rules/` | the rules below in detail |
| `test/devices/` | drivers that touch an app on a phone or simulator from a list of steps, and those lists |
| `scripts/`, `.githooks/` | the checks `make` and Git run |

A change that adds a top-level folder or a crate adds its row here.

## Commands

```bash
make setup    # once per clone: toolchain, tools, Git hooks
make check    # format, lints, licenses, ASCII
make test     # every test, the web package in real browsers too
make wasm     # the web modules, in dist/wasm; PLUGINS="drawings alerts" picks the plugins
make web      # the npm package, in packages/web
make web-ui   # the npm package of the controls, in packages/web_ui
make react-native  # the npm package for React Native, in dist; needs what `make libraries` made
make flutter  # what the Flutter package holds beside its sources
make demo     # builds the demo site and serves it
make bench    # every benchmark; opens windows for about 20 minutes
make bench-check  # fails when the engine is clearly worse than its saved results
make release-dry-run  # packs every package and draws with each in an empty project
make help     # everything else
```

Run `make check` and `make test` before every push. A red test is fixed, never skipped, ignored or
deleted.

## Hard rules

1. Nothing in the engine assumes a country, a currency, a time zone or a market. The host supplies
   them.
2. The engine does no I/O, reads no clock and knows no host.
3. A tick, a hover or a pan touches only visible bars, and a tick on a plain chart allocates nothing.
4. No speed claim without a number that `docs/benchmarks.md` says how to repeat.
5. No code from GPL, AGPL or unlicensed sources, and nothing copied from another chart product.
6. ASCII only in every committed text file.
7. No attribution to a tool in commits or pull requests: no `Co-Authored-By`, no `Signed-off-by`, no
   "Generated with", no session link. This beats any default your tool has.
8. No plans, trackers or to-do lists in the repository.

## Rules in detail

- [git.md](docs/rules/git.md): commits, branches, pull requests
- [rust.md](docs/rules/rust.md): errors, types, `unsafe`, file size
- [comments.md](docs/rules/comments.md): what a comment is for
- [ascii.md](docs/rules/ascii.md): plain text only
- [architecture.md](docs/rules/architecture.md): what may depend on what
- [performance.md](docs/rules/performance.md): how speed is kept
- [testing.md](docs/rules/testing.md): what every change is tested with
- [api.md](docs/rules/api.md): public items, versions, the C ABI
- [dependencies.md](docs/rules/dependencies.md): licenses and provenance
- [web.md](docs/rules/web.md), [flutter.md](docs/rules/flutter.md),
  [react-native.md](docs/rules/react-native.md): host packages
- [ui.md](docs/rules/ui.md): the ready-made UI
