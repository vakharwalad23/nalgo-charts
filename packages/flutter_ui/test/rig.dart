import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

const ChartSymbol acme = ChartSymbol(id: 'acme', label: 'ACME', name: 'Acme Works');
const ChartSymbol birch = ChartSymbol(id: 'birch', label: 'BIRCH', name: 'Birch Mills');

/// Bars that swing around 100, ending with an open one.
ChartHistory swings({int count = 300, int stepMs = 300000, int endMs = 1760000100000}) {
  double at(int i) => 100 + 10 * math.sin(i / 9) + 4 * math.sin(i / 2.3);
  return ChartHistory.of([
    for (var i = 0; i < count; i++)
      ChartBar(
        time: DateTime.fromMillisecondsSinceEpoch(endMs - (count - 1 - i) * stepMs, isUtc: true),
        open: at(i),
        high: math.max(at(i), at(i + 1)) + 1,
        low: math.min(at(i), at(i + 1)) - 1,
        close: at(i + 1),
        volume: 1000 + 100.0 * (i % 7),
      ),
  ]);
}

/// An app around a chart: its data, what it saved and what it was asked for.
final class Rig {
  Rig({this.search = true, this.takesOrders = true, ChartStorage? storage})
    : storage = storage ?? MemoryChartStorage();

  final bool search;
  final bool takesOrders;
  final ChartStorage storage;
  final List<ChartOrder> orders = [];
  final List<Object> errors = [];
  final List<(String, String, DateTime?)> asked = [];
  // ignore: close_sinks, a rig ends with its test
  final StreamController<ChartTrade> trades = StreamController.broadcast(sync: true);

  /// Answers in place of the usual bars.
  Future<ChartHistory> Function(ChartSymbol symbol, String timeframe, DateTime? before)? answer;

  late final ChartDeck deck = ChartDeck(
    source: ChartSource(
      bars: (symbol, timeframe, {before}) {
        asked.add((symbol.id, timeframe, before));
        return answer?.call(symbol, timeframe, before) ??
            Future.value(
              before == null ? swings(stepMs: timeframeMs(timeframe)!) : ChartHistory.none,
            );
      },
      search: search
          ? (text) async => [
              for (final one in [acme, birch])
                if (one.name.toLowerCase().contains(text.toLowerCase())) one,
            ]
          : null,
      trades: (_) => trades.stream,
    ),
    symbol: acme,
    storage: storage,
    onOrder: takesOrders ? orders.add : null,
    onError: (error, _) => errors.add(error),
  );

  ChartController get chart => deck.chart!;

  Map<String, Object?> get plugins => chart.saveState()['plugins']! as Map<String, Object?>;
}

/// Loads the engine outside of the test's own clock and waits until the bars are there.
Future<void> settle(WidgetTester tester, ChartDeck deck) async {
  for (var i = 0; i < 100 && deck.phase == ChartPhase.loading; i++) {
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 5)));
    await tester.pump();
  }
  await tester.pump();
}

/// Shows the chart of a rig in a window of a size and waits for its bars.
Future<void> show(
  WidgetTester tester,
  Rig rig, {
  Size size = const Size(1200, 800),
  bool touch = false,
  Brightness brightness = Brightness.dark,
  ValueChanged<Uint8List>? onImage,
  double textScale = 1,
}) async {
  tester.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  addTearDown(rig.deck.dispose);
  await tester.pumpWidget(
    MaterialApp(
      theme: ThemeData(brightness: brightness),
      builder: (context, child) => MediaQuery(
        data: MediaQuery.of(context)
            .copyWith(disableAnimations: true, textScaler: TextScaler.linear(textScale)),
        child: child!,
      ),
      home: ChartDeckView(deck: rig.deck, touch: touch, onImage: onImage),
    ),
  );
  await settle(tester, rig.deck);
}

/// Finds a control by what a screen reader calls it.
Finder named(String label) => find.byWidgetPredicate(
  (widget) => widget is Semantics && widget.properties.label == label,
  description: 'a control named "$label"',
);

/// Presses a control by its name.
Future<void> press(WidgetTester tester, String label) async {
  await tester.ensureVisible(named(label).last);
  await tester.pump();
  await tester.tap(named(label).last);
  await tester.pumpAndSettle();
}

/// Picks an entry of the open menu.
Future<void> pick(WidgetTester tester, String entry) async {
  await tester.tap(
    find.descendant(of: find.byType(PopupMenuItem<int>), matching: find.text(entry)),
  );
  await tester.pumpAndSettle();
}

/// Clicks the chart at a share of its width and height.
Future<void> clickChart(WidgetTester tester, double x, double y) async {
  final box = tester.getRect(find.byType(ChartView));
  final at = Offset(box.left + box.width * x, box.top + box.height * y);
  final mouse = await tester.startGesture(at, kind: PointerDeviceKind.mouse);
  await mouse.up();
  await mouse.removePointer();
  await tester.pump();
}
