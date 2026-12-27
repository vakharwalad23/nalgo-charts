# The chart in a Flutter app

```bash
flutter pub add nalgo_charts
```

```dart
final chart = await ChartController.create(
  timeframe: '5m',
  bars: packBars([
    ChartBar(time: DateTime.utc(2026), open: 100, high: 104, low: 99, close: 103, volume: 1200),
  ]),
  theme: ChartTheme.light,
  zone: 'Europe/Berlin',
);

// In a widget:
ChartView(controller: chart, label: 'ACME, 5 minutes')
```

The view fills the room it gets. Bars come oldest first; `packBars` turns them into a `Float64List` of
time, open, high, low, close and volume, which an app with many bars can fill itself. The controller
holds the chart: keep it in the state of the widget that shows it and `dispose` it there.

`packages/flutter/example` is a whole app.

## Live data

```dart
chart.tick(time, price, volume); // a trade
chart.update(bar); // the newest bar again, or the next one
chart.catchUp(packBars(bars)); // the newest bars after a lost connection
```

`update` and `catchUp` answer `false` when bars are missing before the new ones. Then `load` the bars
anew.

A tick never rebuilds a widget: the painter alone draws again, once per display frame.

## Events

```dart
chart.events.listen((event) => switch (event) {
  ChartNeedsHistory() => loadOlder().then(chart.prepend),
  ChartAlertFired(:final id, :final price) => notify(id, price),
  ChartStateChanged() => save(chart.saveState()),
  _ => null,
});
```

`ChartEvent` is sealed, so a `switch` without `_` names every event. The controller itself is a
`Listenable` that tells of each frame drawn. A listener may call the chart; an event that causes comes
after the one being told.

## Plugins

Every plugin is in the library: drawings, indicators, alerts, compared symbols, replay, patterns,
bands, the volume profile, shapes and trading.

```dart
await chart.prepareIndicators(); // the web loads the indicator language here
final macd = builtInIndicators.firstWhere((one) => one.id == 'macd');
chart.setIndicator(macd.id, macd.source);
chart.setTool('segment');
chart.setAlert('high', '120', label: 'High');
chart.setLines([
  const ChartTradeLine(
    id: 'o1',
    kind: ChartLineKind.order,
    price: '101.5',
    label: 'Buy 10',
    tone: ChartLineTone.buy,
    draggable: true,
  ),
]);
```

The chart sends no order: it shows what an app gives it, and a reader's wishes arrive as events. In a
library built with fewer plugins, `chart.has(ChartPlugin.alerts)` is `false` and their calls do nothing.
[Plugins](plugins.md) tells more of each one, with the fields of shapes and drawings.

## Saved state

`saveState()` returns what the reader changed as JSON, and `await restoreState(state)` puts it back once
the bars are loaded. [Plugins](plugins.md) lists what is in it.

`setTimeframe('1h', bars: bars)` keeps this state, the settings, the shapes, the bands and the orders.
Compared symbols need new bars, so they go.

## Numbers, words and zones

`chart.locale(ChartLocale(...))` sets separators and words, and `chart.zones('Asia/Tokyo', exchange:
'America/New_York')` the zones by IANA name. The library holds the zone data where a system has none.
[Markets](markets.md) lists the words.

The engine has letters for Latin text. Any other script is drawn by Flutter, in the `fontFamily` of the
view or the system's face.

## Input and accessibility

Mouse, touch, pen, trackpad and keyboard work as on the [web](web.md#input). The chart takes the keyboard
when it is pressed. `onKey` of the view sees each key first and keeps it from the chart when it answers
`true`.

A screen reader hears the `label` and, at most once a second, the timeframe and the prices on screen.
`describe` writes that text in another language.

## Where the library comes from

The build of an app downloads the library for each system it targets from the release on GitHub, once, and
refuses one whose hash is not in the package. Without a network, or for a system without a library, it
builds the engine from crates.io instead, which needs Rust.

Two options in the `pubspec.yaml` of the app change that:

```yaml
hooks:
  user_defines:
    nalgo_charts:
      libraries: third_party/nalgo_charts/ # a folder or an https address with the same files
      crate: native/my_chart/ # a crate of your own that exports the engine, with other plugins
```

Use one of them. `libraries` still checks the hashes. `crate` is built by cargo each time its sources
change; its `lib.rs` needs no more than `pub use nalgo_charts_ffi::*;`.

| System | Library |
|---|---|
| iOS 13 and its simulator, macOS 10.15 | arm64 and x86-64 |
| Android 5 | arm64, armv7 and x86-64 |
| Linux with glibc 2.30 | arm64 and x86-64 |
| Windows 10 | x86-64; arm64 is built from source |

On the web the package brings its WebAssembly files as assets, so nothing is downloaded from elsewhere. A
content security policy needs `wasm-unsafe-eval`, as Flutter itself does.
