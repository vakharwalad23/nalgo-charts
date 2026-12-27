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

On iOS it was tested in the simulator only, not on a real iPhone.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
