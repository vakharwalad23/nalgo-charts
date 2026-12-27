import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui';

import 'package:flutter/widgets.dart' show Directionality, SizedBox;
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import 'fake_engine.dart';

void main() {
  test('timeframes read as the engine reads them', () {
    expect(['250ms', '30s', '5m', '4h', '1d', '1w', '3mo', '1y', '100t', 'tick'].map(timeframeMs), [
      250,
      30000,
      300000,
      14400000,
      86400000,
      604800000,
      7776000000,
      31536000000,
      1000,
      1000,
    ]);
    for (final bad in ['', '5', 'm', '0m', '-5m', '1.5h', '5M', '99999999999999999999m']) {
      expect(timeframeMs(bad), isNull, reason: bad);
    }
  });

  test('bars pack in the order the engine reads', () {
    final at = DateTime.utc(2026, 1, 5, 9);
    final packed = packBars([
      ChartBar(time: at, open: 1, high: 4, low: 0.5, close: 3, volume: 7),
      ChartBar(time: at, open: 2, high: 2, low: 2, close: 2),
    ]);
    final ms = at.millisecondsSinceEpoch.toDouble();
    expect(packed, [ms, 1, 4, 0.5, 3, 7, ms, 2, 2, 2, 2, 0]);
  });

  test('colors cross as the engine reads them', () {
    expect(colorText(const Color(0x80112233)), '#11223380');
    expect(ChartTheme.dark.words.first, 0x12151aff);
    expect(ChartTheme.light.words, hasLength(8));
  });

  testWidgets('a new timeframe keeps the settings and what the reader made', (tester) async {
    final engine = FakeEngine();
    final chart = ChartController(engine)
      ..theme(ChartTheme.light)
      ..theme(ChartTheme.dark)
      ..showVolume(false);
    expect(chart.zones('Europe/London', exchange: 'America/New_York'), isTrue);
    expect(chart.zones('nowhere'), isFalse);
    expect(
      chart.putShape({
        'id': 's1',
        'points': [
          {'price': 1},
        ],
      }),
      isTrue,
    );
    engine
      ..tickFlags = 64
      ..queued = [
        const ChartShapeMoved('s1', [
          {'price': 2},
        ], dropped: true),
      ];
    chart.tick(DateTime.utc(2026), 1);
    engine.calls.clear();
    expect(chart.setTimeframe('5m', bars: Float64List(2 * barFields)), isTrue);
    expect(engine.calls, [
      'configure 5m 300000',
      'theme',
      'volume false',
      'zones Europe/London America/New_York',
      'shapes',
      'load 2',
      'restore',
    ]);
    expect(jsonDecode(engine.shapes), [
      {
        'id': 's1',
        'points': [
          {'price': 2},
        ],
      },
    ]);
    expect(chart.timeframe, '5m');
    engine.calls.clear();
    expect(chart.setTimeframe('5 minutes'), isFalse);
    expect(engine.calls, isEmpty);
    await tester.pump();
    chart.dispose();
  });

  testWidgets('a long history goes over in parts, the newest first', (tester) async {
    final engine = FakeEngine();
    final chart = ChartController(engine);
    final bars = Float64List(450000 * barFields)..[450000 * barFields - 2] = 42;
    chart.load(bars);
    expect(engine.calls, ['load 200000', 'prepend 200000', 'prepend 50000']);
    expect(chart.price, 42);
    chart.load(Float64List(0));
    expect(chart.price, isNull);
    await tester.pump();
    chart.dispose();
  });

  testWidgets('a feed of bars opens the bar it cannot reach yet', (tester) async {
    final engine = FakeEngine();
    final chart = ChartController(engine);
    final bar = ChartBar(time: DateTime.utc(2026), open: 1, high: 2, low: 1, close: 2);
    expect(chart.update(bar), isTrue);
    expect(engine.ticks, 0);
    engine.caught.addAll([false, true]);
    expect(chart.update(bar), isTrue);
    expect(engine.ticks, 1);
    engine.caught.addAll([false, false]);
    expect(chart.update(bar), isFalse, reason: 'bars are missing before it');
    await tester.pump();
    chart.dispose();
  });

  testWidgets('a plugin that is not in the build is left alone', (tester) async {
    final engine = FakeEngine()..pluginBits = 1 << ChartPlugin.drawings.index;
    final chart = ChartController(engine);
    expect(chart.has(ChartPlugin.drawings), isTrue);
    expect(chart.has(ChartPlugin.alerts), isFalse);
    expect(chart.setAlert('a', '1'), isFalse);
    expect(chart.setCompare('a', 'A', const Color(0xff000000), Float64List(6)), isFalse);
    expect(chart.setIndicator('a', ''), isNull);
    expect(chart.checkIndicator('plot 1'), isNull);
    expect(chart.setLines(const []), isFalse);
    expect(chart.startReplay(DateTime.utc(2026)), isFalse);
    expect(chart.focusPattern(5), isFalse);
    expect(chart.setShapes(const [{}]), 0);
    chart
      ..volumeProfile(10)
      ..clickTrade(ChartSide.buy)
      ..setTradeMarks(const [])
      ..showBands(true);
    expect(engine.calls, isEmpty);
    expect(engine.profileRows, 0);
    expect(chart.setTool('segment'), isTrue);
    await tester.pump();
    chart.dispose();
  });

  testWidgets('checks, state, trade lines and marks cross as documents', (tester) async {
    final engine = FakeEngine();
    final chart = ChartController(engine);
    final check = chart.checkIndicator('x', inputs: {'length': 9})!;
    expect(engine.calls, ['check 1m {"length":9}']);
    final found = check.diagnostics.single;
    expect((found.message, found.isError, found.line, found.column), ('no plot', true, 2, 3));
    expect(check.summary, isNull);
    expect(chart.saveState(), {'version': 1});
    expect(await chart.restoreState({'version': 1, 'panes': <String, Object?>{}}), isTrue);
    expect(engine.state, '{"version":1,"panes":{}}');
    expect(
      const ChartTradeLine(
        id: 'o1',
        kind: ChartLineKind.bracketStop,
        price: '99.5',
        label: 'Stop',
        tone: ChartLineTone.stop,
        draggable: true,
        buttons: [ChartLineButton.addExits],
        group: 'g',
      ).toJson(),
      {
        'id': 'o1',
        'kind': 'bracket-stop',
        'price': '99.5',
        'label': 'Stop',
        'tone': 'stop',
        'draggable': true,
        'status': 'confirmed',
        'buttons': ['add-exits'],
        'group': 'g',
      },
    );
    expect(ChartTradeMark(time: DateTime.utc(1970), price: 1, side: ChartSide.buy).toJson(), {
      'time': 0,
      'price': 1.0,
      'side': 'buy',
      'label': '',
    });
    await tester.pump();
    chart.dispose();
  });

  testWidgets('the countdown asks the clock only while it shows', (tester) async {
    final engine = FakeEngine();
    final chart = ChartController(engine)..countdown = true;
    expect(engine.clock, hasLength(1));
    await tester.pump(const Duration(seconds: 1));
    expect(engine.clock.length, greaterThan(1));
    chart.shown = false;
    final asked = engine.clock.length;
    await tester.pump(const Duration(seconds: 3));
    expect(engine.clock, hasLength(asked));
    chart
      ..shown = true
      ..countdown = false;
    expect(engine.clock.last, isNull);
    chart.dispose();
  });

  testWidgets('a word the engine has no letters for is drawn and handed over once', (tester) async {
    ChartScenes scenes({required bool wanted}) => ChartScenes(
      ready: true,
      fresh: true,
      base: ChartScene.empty(),
      live: ChartScene.empty(),
      wordsWanted: wanted,
    );
    final engine = FakeEngine()
      ..wanted = [('abc', 30), (' ', 30)]
      ..sceneQueue.addAll([scenes(wanted: true), scenes(wanted: true), scenes(wanted: false)]);
    final chart = ChartController(engine)..invalidate();
    await tester.pump();
    expect(engine.supplied, isEmpty, reason: 'they are still being drawn');
    expect(chart.scenes.ready, isTrue);
    await tester.runAsync(() async {
      while (!tester.binding.hasScheduledFrame) {
        await Future<void>.delayed(const Duration(milliseconds: 1));
      }
    });
    await tester.pump();
    final [word, space] = engine.supplied;
    expect(word.coverage, hasLength(word.width * word.height));
    // The letters of the test font are solid squares of the font's size
    expect(word.advance, closeTo(90, 0.01));
    expect(word.width, closeTo(90, 2), reason: 'edges are smoothed');
    expect(word.left, closeTo(0, 1));
    expect(word.top, lessThan(0));
    expect(word.coverage.any((a) => a == 255), isTrue);
    expect((space.width, space.advance > 0), (0, true));
    await tester.pumpWidget(const SizedBox());
    chart.dispose();
  });

  testWidgets('a screen reader hears the label and the prices', (tester) async {
    final semantics = tester.ensureSemantics();
    final engine = FakeEngine();
    final chart = ChartController(engine);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: ChartView(controller: chart, label: 'ACME'),
      ),
    );
    chart.tick(DateTime.utc(2026), 100.5);
    await tester.pump();
    await tester.pump();
    expect(
      tester.getSemantics(find.byType(ChartView)),
      isSemantics(label: 'ACME', value: '1m. Last price 100.5. On screen: low 99.0, high 101.0.'),
    );
    expect(chart.viewport?.pane, const Rect.fromLTWH(0, 10, 300, 200));
    semantics.dispose();
    await tester.pumpWidget(const SizedBox());
    chart.dispose();
  });

  testWidgets('a listener may call the chart, and events keep their order', (tester) async {
    final chart = ChartController(FakeEngine()..tickFlags = 129);
    final heard = <String>[];
    var asked = false;
    chart.events.listen((event) {
      heard.add('first ${event.runtimeType}');
      if (!asked) {
        asked = true;
        chart.undo();
      }
    });
    chart.events.listen((event) => heard.add('second ${event.runtimeType}'));
    chart.tick(DateTime.utc(2026), 1, 1);
    expect(heard, [
      'first ChartBarOpened',
      'second ChartBarOpened',
      'first ChartStateChanged',
      'second ChartStateChanged',
    ]);
    chart.dispose();
  });
}
