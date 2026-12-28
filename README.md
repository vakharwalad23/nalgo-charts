# nalgo-charts

A candle chart engine in Rust for trading apps on the web, in Flutter, in React Native and in native
programs.

![A candle chart with indicators, a trend line, an order and an alert while trades arrive](docs/chart.webp)

**[Try the live demo](https://vakharwalad23.github.io/nalgo-charts/)**, or
[the chart with its ready-made controls](https://vakharwalad23.github.io/nalgo-charts/controls.html). Prices
are made up.

- One engine draws on every platform: WebGL2 in a browser, Flutter's own canvas, Skia in React Native, any
  painter you write in Rust.
- A trade, a drag or a crosshair move touches only the bars on screen. The page is busy as long with a
  trade or a drag on 50,000 bars as on 2,000: [measured in milliseconds a frame](docs/benchmarks.md).
- Everything beyond bars, axes and crosshair is a plugin. A build holds only the ones it names.
- No market, currency, time zone or language is built in; the app names them.
- It calls no server and sends no order. Bars and trades come from the app.

## Web

```bash
npm install nalgo-charts
```

```js
import { createChart } from 'nalgo-charts'

const chart = await createChart(document.querySelector('#chart'), {
  timeframe: '5m',
  bars: [{ time: 1767225600000, open: 100, high: 104, low: 99, close: 103, volume: 1200 }],
})
chart.tick(Date.now(), 103.5, 10)
```

The element needs a height. React, Vue, Svelte, Angular and a custom element: [the web guide](docs/web.md).

## Flutter

```bash
flutter pub add nalgo_charts
```

```dart
import 'package:flutter/widgets.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

Future<void> main() async {
  final bars = [ChartBar(time: DateTime.utc(2026), open: 100, high: 104, low: 99, close: 103)];
  final chart = await ChartController.create(timeframe: '5m', bars: packBars(bars));
  runApp(ChartView(controller: chart, label: 'ACME, 5 minutes'));
  chart.tick(DateTime.now(), 103.5, 10);
}
```

iOS, Android, macOS, Windows, Linux and the web: [the Flutter guide](docs/flutter.md).

## React Native

```bash
npm install nalgo-charts-react-native @shopify/react-native-skia react-native-gesture-handler react-native-reanimated react-native-worklets
```

```jsx
import { NalgoChart } from 'nalgo-charts-react-native'

const bars = [{ time: 1767225600000, open: 100, high: 104, low: 99, close: 103, volume: 1200 }]

export default () => (
  <NalgoChart
    style={{ flex: 1 }}
    timeframe="5m"
    bars={bars}
    onReady={(chart) => chart.tick(Date.now(), 103.5, 10)}
  />
)
```

iOS and Android, also with Expo in a development build. Expo Go cannot show it, since the engine is native
code: [the React Native guide](docs/react-native.md).

## Rust

```bash
cargo add nalgo-charts --features svg
```

```rust,no_run
use nalgo_charts::{Chart, bars::Bar, to_svg};

fn main() -> std::io::Result<()> {
    let bar = |hour: i64| {
        let (open, close) = (100.0 + (hour % 7) as f64, 100.0 + (hour * 3 % 8) as f64);
        let (high, low) = (open.max(close) + 1.0, open.min(close) - 1.0);
        Bar { time: hour * 3_600_000, open, high, low, close, volume: 900.0 }
    };
    let mut chart = Chart::new("1h", 3_600_000);
    chart.resize(900.0, 500.0);
    chart.load((0..200).map(bar).collect(), false);
    std::fs::write("chart.svg", to_svg(&chart))
}
```

A live window passes input and frames to the same chart: [the Rust guide](docs/rust.md). Rust 1.93 or
newer.

## Plugins

| Plugin | Adds |
|---|---|
| Indicators | 31 built in, and [a small language](docs/language.md) for your own |
| Drawing tools | lines, channels, retracements, shapes, notes, positions and a brush |
| Alerts | price lines that fire on trades |
| Orders on the chart | orders, exits and trade marks an app shows, dragged to a new price |
| Compare | other symbols as lines |
| Replay | past bars one by one |
| Chart patterns | found on closed bars, with their levels |
| Volume profile | volume by price of the bars on screen |
| Time ranges | shaded parts of a day, such as an auction |
| Shapes | lines, areas, boxes and labels an app places itself |
| Renko | bricks of one size in place of bars |

[Write one of your own](docs/plugins.md#write-a-plugin) in Rust. An optional [set of controls](docs/ui.md)
adds a toolbar, drawing tools, settings and an order bar, on the web and in Flutter, not yet in
React Native.

[The demo](https://vakharwalad23.github.io/nalgo-charts/) has a switch for each plugin. `make demo` builds and
serves it on your own computer.

## Benchmarks

Beside two other open source libraries in the same browser, on the same made-up prices, moved the same way.
Smaller is better. The tables of [docs/benchmarks.md](docs/benchmarks.md) hold every scenario, the spread,
how to repeat them, and [where the others are ahead](docs/benchmarks.md#where-others-are-ahead).

<!-- summary -->

Taken on 2026-12-27 at commit `7a6a83c` on an Apple M3 Pro with macOS 27.0.1, Chromium 161.0.8219.4, Lightweight Charts 5.4.0 and KLineChart 10.1.1: 5 rounds, 2 seconds a run. The screen showed 120 / 120 / 120 frames a second (median, lowest, highest). Power: AC Power, battery at 100 percent, low power mode off.

|  | nalgo-charts | nalgo-charts core | Lightweight Charts | KLineChart |
| --- | --: | --: | --: | --: |
| 60 trades a second, ms a frame | 0.66 | 0.66 | 1.25 (draws 50% of frames) | 1.20 (draws 50% of frames) |
| Drag with the mouse, ms a frame | 0.89 | 0.87 | 1.24 | 1.44 |
| Move the crosshair, ms a frame | 0.77 | 0.74 | 1.54 | 1.44 |
| Trades and crosshair with 3 indicators and 10 drawings, ms a frame | 1.02 | - | 2.33 | 1.72 |
| 60 trades a second on 50,000 bars, ms a frame | 0.65 | 0.64 | 14.2 (draws 84% of frames) | 2.09 (draws 51% of frames) |
| Drag, processor time of the page + the graphics process, ms a frame | 1.83 + 3.02 = **4.85** | 1.82 + 3.04 = **4.86** | 2.12 + 2.87 = **4.99** | 2.21 + 2.49 = **4.70** |
| Load 200,000 bars, ms | 6.47 | 7.29 | 178 | 358 |
| First chart on a line of 10 Mbit/s, ms | 378 | 280 | 179 | 183 |
| Download, KB with Brotli | 372.8 | 115.0 | 46.3 | 54.0 |

The first five rows are the mean time the page is taken in a frame. Lightweight Charts and the core have no indicators or drawing tools built in; KLineChart and the full build do.

<!-- end of summary -->

## Tested on

One [list of steps](test/devices/README.md) ran on each of these for 0.1.0, with touches or clicks from outside
the app, on macOS and Windows from inside it: live trades, every chart type, moving and zooming, time zones, indicators
and scripts, drawings, alerts, orders, replay, themes, turning the device, saved state, 50,000 bars and four
charts at once. A script checked every step, and the pictures were looked at.

| Where | Versions | What |
|---|---|---|
| Browsers on macOS | Chrome 159, Firefox 162, Safari 27.0 | the web package, its controls, the demo |
| iPhone and iPad simulators | iOS 26.0 and 27.2 | Flutter with its controls, React Native, Expo |
| Android emulators | Android 7.0 and 17, and 17 with pages of 16 KB | Flutter with its controls, React Native, Expo |
| macOS | 27.0, arm64 | Flutter with its controls |
| Windows | Server 2025, x86-64, a virtual machine of GitHub | Flutter with its controls |
| Linux | glibc 2.31 in a container, arm64 and x86-64 | the library alone: it loads and builds a chart |

No real phone was tested yet, neither an Android phone nor an iPhone, and no real tablet. Also not tested:
a Windows computer that is not a virtual machine, browsers on Windows and on Linux, a Flutter window on Linux,
and iOS before 26, whose simulators could not be installed. Simulators, emulators and virtual machines say
nothing about speed, so [the benchmarks](docs/benchmarks.md) come from a Mac only.

## Guides

- Hosts: [web](docs/web.md), [Flutter](docs/flutter.md), [React Native](docs/react-native.md),
  [Rust](docs/rust.md), [ready-made controls](docs/ui.md)
- Data: [live data](docs/live-data.md), [saved state](docs/saved-state.md),
  [time zones, prices and languages](docs/markets.md)
- Look: [theming](docs/theming.md)
- Extending: [plugins](docs/plugins.md), [the indicator language](docs/language.md),
  [importing Pine Script indicators](docs/importer.md), [custom builds](docs/builds.md)

[CONTRIBUTING.md](CONTRIBUTING.md) tells how to change it, and [docs/provenance.md](docs/provenance.md) where
its parts come from.

## License

[Apache-2.0](LICENSE). Copyright 2026 Dhruv Vakharwala. [THIRD_PARTY.md](THIRD_PARTY.md) lists the work of
others inside.

Pine Script and TradingView are trademarks of TradingView, Inc. This project is not affiliated with or
endorsed by them.
