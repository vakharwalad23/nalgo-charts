@TestOn('browser')
library;

import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('the WebAssembly engine answers as the native one does', () async {
    final chart = await ChartController.create(
      timeframe: '1h',
      bars: packBars([
        for (var i = 0; i < 100; i++)
          ChartBar(
            time: DateTime.utc(2026, 7, 6, 12).add(Duration(hours: i)),
            open: 100,
            high: 102,
            low: 99,
            close: 101,
          ),
      ]),
      zone: 'Asia/Tokyo',
      exchangeZone: 'America/New_York',
    );
    addTearDown(chart.dispose);
    chart.resize(const Size(800, 500));
    String text() => utf8.decode(chart.engine.render().text);
    expect(ChartPlugin.values.every(chart.has), isTrue);
    expect(chart.zones('Atlantis/Poseidonis'), isFalse);
    expect(chart.locale(const ChartLocale(decimal: ',', words: {'jul': 'julio'})), isTrue);
    expect(text(), allOf(contains('julio'), contains('101,00')));
    expect(chart.viewport!.pane.width, greaterThan(500));
    await chart.prepareIndicators();
    for (final one in builtInIndicators) {
      expect(chart.checkIndicator(one.source)?.summary, isNotNull, reason: one.id);
      expect(chart.setIndicator(one.id, one.source), isNull, reason: one.id);
    }
    expect(chart.checkIndicator('plot nonsense(')!.diagnostics.first.line, 1);
    expect(chart.setIndicator('bad', 'plot nonsense(')?.code, 'invalid');
    expect(
      chart.putShape({
        'id': 's1',
        'kind': 'label',
        'text': 'Here',
        'points': [
          {'time': DateTime.utc(2026, 7, 9).millisecondsSinceEpoch, 'price': 101},
        ],
      }),
      isTrue,
    );
    expect(text(), contains('Here'));
    expect(chart.setAlert('a1', '101.5', label: 'Watch'), isTrue);
    final fired = <ChartEvent>[];
    chart.events.listen(fired.add);
    chart.tick(DateTime.utc(2026, 7, 10, 15, 30), 101.6);
    expect(fired.whereType<ChartAlertFired>().single.price, '101.5');
    final state = chart.saveState();
    expect(
      chart.setTimeframe('4h', bars: Float64List.fromList([0, 101, 102, 100, 101, 1])),
      isTrue,
    );
    expect(chart.saveState(), state);
    final scenes = chart.engine.renderScenes(2);
    expect(scenes.ready, isTrue);
    expect(scenes.atlas, isNotNull);
    expect(
      chart.engine.supplyText(
        ChartWord(width: 1, height: 1, left: 0, top: -1, advance: 1, coverage: Uint8List(1)),
      ),
      isFalse,
      reason: 'no word is wanted',
    );
  });
}
