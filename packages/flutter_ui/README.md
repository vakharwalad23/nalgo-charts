# nalgo_charts_ui

Ready-made controls around [nalgo_charts](https://pub.dev/packages/nalgo_charts) for Flutter: toolbar,
drawing tools, indicators with an editor, settings, replay, comparison, alerts and an order bar, on a
phone and on a wide screen.

```bash
flutter pub add nalgo_charts nalgo_charts_ui
```

```dart
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

final deck = ChartDeck(
  source: ChartSource(bars: (symbol, timeframe, {before}) => loadBars(symbol.id, timeframe, before)),
  symbol: const ChartSymbol(id: 'acme', label: 'ACME'),
);

// Inside a MaterialApp
ChartDeckView(deck: deck);
```

The package calls no server: bars come from the app, and an order is only an event for it.

The [guide](https://github.com/vakharwalad23/nalgo-charts/blob/main/docs/ui.md) covers live data, search,
orders, storage, translations, colors and keys.

## Tested on

One [list of steps](https://github.com/vakharwalad23/nalgo-charts/blob/main/test/devices/README.md) ran
on each for 0.1.0:

| Where | Versions |
|---|---|
| iPhone and iPad simulators | iOS 26.0 and 27.2 |
| Android emulators | Android 7.0 and 17, and 17 with pages of 16 KB |
| macOS | 27.0, arm64 |
| Windows, a virtual machine of GitHub | Server 2025, x86-64 |

No real phone was tested yet, neither an Android phone nor an iPhone, and no real tablet. Also not tested:
a Windows computer that is not a virtual machine, a window on Linux, and iOS before 26.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
