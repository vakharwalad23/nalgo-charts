# nalgo_charts

A candle chart for Flutter on iOS, Android, macOS, Windows, Linux and the web, drawn by an engine
written in Rust.

```bash
flutter pub add nalgo_charts
```

```dart
import 'package:flutter/widgets.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

Future<void> main() async {
  final chart = await ChartController.create(timeframe: '5m', bars: packBars(await loadBars()));
  trades.listen((t) => chart.tick(t.time, t.price, t.volume));
  runApp(ChartView(controller: chart, label: 'ACME, 5 minutes'));
}
```

An app needs no Rust: its build downloads the library for each system it targets and checks it against
the hash in this package.

The [guide](https://github.com/vakharwalad23/nalgo-charts/blob/main/docs/flutter.md) covers live data,
plugins, saving state, input and builds without a network.

## Tested on

One [list of steps](https://github.com/vakharwalad23/nalgo-charts/blob/main/test/devices/README.md) ran
on each for 0.1.0:

| Where | Versions |
|---|---|
| iPhone and iPad simulators | iOS 26.0 and 27.2 |
| Android emulators | Android 7.0 and 17, and 17 with pages of 16 KB |
| macOS | 27.0, arm64 |
| Windows, a virtual machine of GitHub | Server 2025, x86-64 |
| Linux, the library without Flutter | glibc 2.31, arm64 and x86-64 |

No real phone was tested yet, neither an Android phone nor an iPhone, and no real tablet. Also not tested:
a Windows computer that is not a virtual machine, a window on Linux, and iOS before 26.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
