import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

import 'rig.dart';

final class _Broken implements ChartStorage {
  @override
  Future<String?> read(String key) async => null;

  @override
  Future<void> write(String key, String text) async => throw StateError('full');
}

void main() {
  testWidgets('a chart comes back as its reader left it', (tester) async {
    final storage = MemoryChartStorage();
    final first = Rig(storage: storage);
    await settle(tester, first.deck);
    first.deck
      ..change(
        first.deck.setup.copyWith(
          type: ChartType.heikinAshi,
          scale: ChartScaleMode.log,
          timeframe: '1h',
        ),
      )
      ..restyle('grid.vertical', true)
      ..restyle('palette', 'ember')
      ..addIndicator('macd')
      ..compare(birch)
      ..addAlert('101.50');
    await settle(tester, first.deck);
    await tester.pump(chartSaveDelay);
    first.deck.dispose();
    await tester.pump();

    final second = Rig(storage: storage);
    await settle(tester, second.deck);
    final setup = second.deck.setup;
    expect(setup.timeframe, '1h');
    expect(second.chart.timeframe, '1h');
    expect(setup.type, ChartType.heikinAshi);
    expect(second.chart.shownType, ChartType.heikinAshi);
    expect(setup.scale, ChartScaleMode.log);
    expect(lookAt(setup.look, 'grid.vertical'), isTrue);
    expect(setup.look['palette'], 'ember');
    expect(setup.indicators.single.id, 'macd');
    expect(second.deck.problems, isEmpty);
    expect(setup.compared.single.id, 'birch');
    expect(second.deck.alerts.single.price, '101.50');
    expect(second.errors, isEmpty);
    second.deck.dispose();
  });

  testWidgets('drawings and alerts belong to their symbol', (tester) async {
    final rig = Rig();
    await settle(tester, rig.deck);
    rig.deck.addAlert('99.00');
    rig.deck.open(birch);
    expect(rig.deck.waiting, isTrue);
    await settle(tester, rig.deck);
    expect(rig.deck.alerts, isEmpty);
    rig.deck.addAlert('102.00');
    rig.deck.open(acme);
    await settle(tester, rig.deck);
    expect(rig.deck.alerts.single.price, '99.00');
    rig.deck.dispose();
  });

  testWidgets('a new timeframe keeps the old bars until the new ones are there', (tester) async {
    final rig = Rig();
    await settle(tester, rig.deck);
    final bars = Completer<ChartHistory>();
    rig.answer = (_, _, _) => bars.future;
    rig.deck.change(rig.deck.setup.copyWith(timeframe: '1d'));
    await tester.pump();
    expect(rig.deck.phase, ChartPhase.loading);
    expect(rig.deck.waiting, isFalse);
    expect(rig.chart.timeframe, '1m');
    bars.complete(swings(stepMs: 86400000));
    await settle(tester, rig.deck);
    expect(rig.chart.timeframe, '1d');
    rig.deck.dispose();
  });

  testWidgets('a late answer to an older question is dropped', (tester) async {
    final rig = Rig();
    await settle(tester, rig.deck);
    final slow = Completer<ChartHistory>();
    rig.answer = (symbol, _, _) => symbol == birch ? slow.future : Future.value(swings());
    rig.deck.open(birch);
    rig.deck.open(acme);
    await settle(tester, rig.deck);
    final price = rig.chart.price;
    slow.complete(swings(count: 77));
    await tester.pump();
    expect(rig.chart.price, price);
    expect(rig.deck.symbol, acme);
    rig.deck.dispose();
  });

  testWidgets('trades reach the chart and an empty or broken source is told apart', (tester) async {
    final rig = Rig();
    await settle(tester, rig.deck);
    rig.trades.add((
      time: DateTime.fromMillisecondsSinceEpoch(1760000101000, isUtc: true),
      price: 123.45,
      volume: 1,
    ));
    expect(rig.chart.price, 123.45);

    rig.answer = (_, _, _) async => ChartHistory.none;
    rig.deck.retry();
    await settle(tester, rig.deck);
    expect(rig.deck.phase, ChartPhase.empty);

    rig.answer = (_, _, _) => Future.error(StateError('offline'));
    rig.deck.retry();
    await settle(tester, rig.deck);
    expect(rig.deck.phase, ChartPhase.failed);
    expect(rig.errors.single, isA<StateError>());

    rig.answer = null;
    rig.deck.retry();
    await settle(tester, rig.deck);
    expect(rig.deck.phase, ChartPhase.ready);
    rig.deck.dispose();
  });

  testWidgets('what could not be saved is said', (tester) async {
    final rig = Rig(storage: _Broken());
    await settle(tester, rig.deck);
    rig.deck.restyle('watermark', true);
    await tester.pump(chartSaveDelay);
    expect(rig.deck.notice.value, 'Your changes could not be saved.');
    await tester.pump(chartNoticeTime);
    expect(rig.deck.notice.value, isNull);
    rig.deck.dispose();
  });

  testWidgets('an app that goes out of sight saves at once', (tester) async {
    final rig = Rig();
    await settle(tester, rig.deck);
    rig.deck.change(rig.deck.setup.copyWith(scale: ChartScaleMode.log));
    for (final state in [AppLifecycleState.inactive, AppLifecycleState.hidden]) {
      tester.binding.handleAppLifecycleStateChanged(state);
    }
    final kept = jsonDecode((await rig.storage.read('nalgo-charts/setup'))!) as Map;
    expect(kept['scale'], 'log');
    for (final state in [AppLifecycleState.inactive, AppLifecycleState.resumed]) {
      tester.binding.handleAppLifecycleStateChanged(state);
    }
    rig.deck.dispose();
  });

  testWidgets('older bars are asked for once none are left', (tester) async {
    final rig = Rig();
    rig.answer = (_, _, before) async => before == null
        ? swings()
        : before.millisecondsSinceEpoch > 1759000000000
        ? swings(endMs: before.millisecondsSinceEpoch - 300000, count: 4000)
        : ChartHistory.none;
    await settle(tester, rig.deck);
    rig.chart.resize(const Size(800, 400));
    for (var i = 0; i < 60; i++) {
      rig.chart.pressKey('ArrowRight');
      rig.chart.pressKey('ArrowLeft');
      rig.chart.pressKey('Minus');
      await tester.pump(const Duration(milliseconds: 300));
    }
    final older = rig.asked.where((one) => one.$3 != null).toList();
    expect(older, isNotEmpty);
    expect({for (final one in older) one.$3}.length, older.length);
    rig.deck.dispose();
  });

  testWidgets('an order goes to the app and never past it', (tester) async {
    final rig = Rig();
    await settle(tester, rig.deck);
    rig.deck
      ..change(rig.deck.setup.copyWith(quantity: '2.5'))
      ..orderNow(ChartSide.buy);
    final order = rig.orders.single;
    expect(
      (order.symbol, order.side, order.kind, order.quantity, order.price),
      (acme, ChartSide.buy, ChartOrderKind.market, '2.5', null),
    );
    rig.deck.dispose();
  });

  test('a stored setup that is broken reads as far as it can', () {
    final setup = ChartSetup.read(
      jsonDecode('''
      {"timeframe": "soon", "type": "pie", "scale": 4, "look": {"text": "big", "grid": {"style": 1,
       "vertical": true}, "colors": {"up": "red", "down": "#112233", "sky": "#000000"}},
       "indicators": [{"id": "macd", "inputs": [], "colors": ["#ff0000", 3]}, {"id": "gone"}, 7],
       "compared": [{"id": "x"}], "panes": {"a": 4, "b": 0.25}, "quantity": "-1"}'''),
      timeframe: '15m',
    );
    expect(setup.timeframe, '15m');
    expect(setup.type, ChartType.candles);
    expect(setup.look['text'], 11);
    expect(lookAt(setup.look, 'grid.style'), 'solid');
    expect(lookAt(setup.look, 'grid.vertical'), isTrue);
    expect(setup.look['colors'], {'down': '#112233'});
    expect(setup.indicators.single.colors, ['#ff0000', null]);
    expect(setup.compared, isEmpty);
    expect(setup.panes, {'b': 0.25});
    expect(setup.quantity, '1');
    expect(ChartSetup.read(null).toJson(), const ChartSetup().toJson());
    expect(ChartSetup.read(jsonDecode(jsonEncode(setup.toJson()))).toJson(), {...setup.toJson()});
  });

  test('a quantity is a plain decimal above 0', () {
    expect(['1', '0.5', '100', '0.00000001'].every(isQuantity), isTrue);
    expect(['', '0', '0.0', '-1', '1e3', '.5', '1.', ' 1', 'x'].any(isQuantity), isFalse);
  });

  test('words take the app own text and keep the rest', () {
    const words = ChartWords({'close': 'Zu'});
    expect(words('close'), 'Zu');
    expect(words('chart', {'symbol': 'A', 'timeframe': '1m'}), 'A, 1m');
    expect(words('nothing'), 'nothing');
  });
}
