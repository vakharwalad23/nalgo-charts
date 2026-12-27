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

On iOS it was tested in the simulator only, not on a real iPhone.

License: Apache-2.0. Copyright 2026 Dhruv Vakharwala.
