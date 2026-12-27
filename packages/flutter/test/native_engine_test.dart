@TestOn('vm')
library;

import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

// Written by code point, since source stays ASCII
final String rupee = String.fromCharCode(0x20b9);

const String _rsi = '''
indicator "RSI"
pane

input length = 14 min 2 max 200

let r = rsi(chart.close, length)

plot r "RSI" color purple
''';

void main() {
  test('a native chart is freed once, by dispose or by its finalizer, never twice', () async {
    final make = await loadChartEngine();
    final engine = make()..resize(320, 200);
    engine
      ..dispose()
      ..dispose();
    // Engines dropped without dispose leave no reference for the finalizer to trip over
    for (var i = 0; i < 64; i++) {
      make().resize(320, 200);
    }
    final last = make()..resize(320, 200);
    addTearDown(last.dispose);
    expect(last.render().words, isNotEmpty);
  });

  test(
    'missed bars are filled in on the open chart, or refused when they do not reach it',
    () async {
      final make = await loadChartEngine();
      final engine = make()..resize(640, 400);
      addTearDown(engine.dispose);
      Float64List bars(int from, int to) => Float64List.fromList([
        for (var i = from; i < to; i++) ...[1792122300000.0 + i * 60000, 100, 101, 99, 100.5, 10],
      ]);
      engine.load(bars(0, 100), lastForming: true);
      expect(engine.catchUp(bars(80, 140), lastForming: true), isTrue);
      expect(engine.prepend(bars(-10, 5)), 10, reason: 'the bars before the fresh ones stayed');
      expect(engine.catchUp(bars(200, 210), lastForming: true), isFalse);
    },
  );

  test('the native library built by the hook draws a loaded chart', () async {
    final make = await loadChartEngine();
    final engine = make();
    addTearDown(engine.dispose);
    expect(engine.configure('5m', 300000), isTrue);
    engine.resize(640, 400);
    const n = 120;
    final bars = Float64List(n * barFields);
    for (var i = 0; i < n; i++) {
      final mid = 24500.0 + i;
      bars.setAll(i * barFields, [
        1792122300000.0 + i * 300000,
        mid,
        mid + 6,
        mid - 6,
        mid + 2,
        50,
      ]);
    }
    engine.load(bars, lastForming: true);
    final frame = engine.render();
    // Candles come as engine quads: a body and a wick, four vertices and six indices each
    expect(frame.colors.length, greaterThan(n * 8));
    expect(frame.vertices.length, frame.colors.length * 2);
    expect(frame.indices.length * 2, frame.colors.length * 3);
    expect(frame.text, isNotEmpty);
    expect(engine.tick(1792122300000 + n * 300000, 24700, 3).redraw, isTrue);
    expect(engine.pointer(ChartPointerKind.move, 1, ChartDevice.mouse, 300, 200).redraw, isTrue);
    expect(engine.key('KeyR', 1).redraw, isTrue);
    engine.scaleMode(ChartScaleMode.percent);
    expect(utf8.decode(engine.render().text), contains('%'));
    engine.magnet(ChartMagnet.strong);
    expect(engine.setAlert('a1', 'Below', '24560'), isTrue);
    expect(engine.setAlert('a2', 'bad', 'x'), isFalse);
    expect(utf8.decode(engine.render().text), contains('Below'));
    final flags = engine.tick(1792122300000 + n * 300000, 24550, 1);
    expect(flags.redraw && flags.event, isTrue);
    expect(
      engine.takeEvents().single,
      isA<ChartAlertFired>().having((e) => e.price, 'price', '24560'),
    );
    expect(engine.takeEvents(), isEmpty);
    expect(engine.removeAlert('a1'), isTrue);
    expect(engine.undo(), isFalse);
    expect(engine.copyDrawing(), isFalse);
    expect(engine.startReplay(1792122300000 + 10 * 300000), isTrue);
    expect(engine.replayShown(), 11);
    expect(engine.replayStep(), isTrue);
    expect(utf8.decode(engine.render().text), contains('Replay 12'));
    expect(engine.stopReplay(), isTrue);
    engine.volumeProfile(24);
    expect(engine.render().words, isNotEmpty);
    engine.volumeProfile(0);
    expect(engine.setCompare('other', 'OTHER', 0x2878dcff, bars), isTrue);
    expect(engine.compareTick('other', 1792122300000 + n * 300000, 24800), isTrue);
    expect(utf8.decode(engine.render().text), contains('OTHER'));
    expect(engine.removeCompare('other'), isTrue);
    expect(engine.removeCompare('other'), isFalse);
    expect(engine.setTool('longPosition'), isTrue);
    expect(engine.setTool('brush'), isTrue);
    expect(engine.setTool('spline'), isFalse);
    expect(engine.setTool(null), isFalse);
    expect(engine.setNow(1792122300000 + n * 300000 + 1000), isTrue);
    expect(utf8.decode(engine.render().text), contains('04:59'));
    expect(engine.setNow(null), isTrue);
    expect(engine.paneShare('rsi'), isNull);
    engine.setPaneShare('rsi', 0.25);
    expect(engine.paneShare('rsi'), 0.25);
    expect(engine.setIndicator('rsi', _rsi), isNull);
    expect(engine.setIndicator('bad', 'plot nonsense(')?.code, 'invalid');
    expect(engine.indicatorVisible('rsi', true), isTrue);
    expect(engine.indicatorColors('rsi', ['#112233']), isTrue);
    expect(engine.indicatorColors('none', ['#112233']), isFalse);
    expect(engine.setTerms('0.05'), isTrue);
    expect(engine.setBands([const ChartBand(1792122300000, 1792122900000, 'Pre-open')]), isTrue);
    engine
      ..setSessions([(1792122300000, 1792144800000)])
      ..sessionOpen(1792122300000)
      ..followExits(true)
      ..showVolume(true)
      ..showBands(true);
    expect(
      engine.setLines(
        '[{"id":"o1","kind":"order","price":"24600","label":"BUY 75","tone":"buy",'
        '"draggable":true,"status":"confirmed"}]',
      ),
      isTrue,
    );
    expect(utf8.decode(engine.render().text), contains('BUY 75'));
    engine.clickTrade(ChartSide.buy);
    engine.pointer(ChartPointerKind.down, 2, ChartDevice.mouse, 200, 150);
    final up = engine.pointer(ChartPointerKind.up, 2, ChartDevice.mouse, 200, 150);
    expect(up.event, isTrue);
    expect(engine.takeEvents().single, isA<ChartTradeAt>());
    engine.clickTrade(null);
    expect(
      engine.setDrawings(
        '[{"id":"d1","tool":"horizontalStraightLine",'
        '"points":[{"timestamp":1792122300000,"value":24560}]}]',
      ),
      1,
    );
    expect(engine.drawings(), contains('"d1"'));
    expect(
      engine.setTradeMarks('[{"time":1792122300000,"price":24560,"side":"buy","label":"Buy leg"}]'),
      1,
    );
    expect(engine.setTradeMarks('[]'), 0);
    expect(engine.removeIndicator('rsi'), isTrue);
    const nudge = '{"id":"d1","style":{"color":"#ff8800","width":3},"locked":true}';
    expect(engine.editDrawings(nudge).drawingsChanged, isTrue);
    expect(engine.drawings(), allOf(contains('"width":3'), contains('"locked":true')));
    expect(engine.editDrawings('{"hidden":true}').drawingsChanged, isFalse);
    const remove = '{"id":"d1","do":"delete"}';
    expect(engine.editDrawings(remove).drawingsChanged, isFalse, reason: 'a lock holds it');
    engine.editDrawings('{"id":"d1","locked":false}');
    expect(engine.editDrawings(remove).drawingsChanged, isTrue);
    expect(engine.look('{"text":"big"}'), isFalse);
    expect(
      engine.look('{"unit":{"kind":"price","prefix":"$rupee","rate":1},"labels":{"bid_ask":true}}'),
      isTrue,
    );
    expect(engine.quote(bid: 24610, previousClose: 24500), isTrue);
    expect(engine.quote(bid: 24610, previousClose: 24500), isFalse);
    expect(utf8.decode(engine.render().text), contains(rupee));
    engine.scaleMode(ChartScaleMode.indexed);
    expect(engine.brickSize(), isNull);
    engine.chartType(ChartType.renko);
    expect(engine.brickSize(), greaterThan(0));
    for (final type in ChartType.values) {
      engine.chartType(type);
      expect(engine.render().words, isNotEmpty);
    }
  });

  test('zones, words, shapes, checks and the saved state work on the native library', () async {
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
    expect(ChartPlugin.values.every(chart.has), isTrue);
    String text() => utf8.decode(chart.engine.render().text);
    expect(chart.zones('Atlantis/Poseidonis'), isFalse);
    expect(text(), contains('Jul'));
    expect(
      chart.locale(const ChartLocale(decimal: ',', group: '.', words: {'jul': 'julio'})),
      isTrue,
    );
    expect(text(), allOf(contains('julio'), contains('101,00')));
    final view = chart.viewport!;
    expect(view.from, lessThan(view.to));
    expect(view.bottom, lessThan(view.top));
    expect(view.pane.width, greaterThan(500));
    for (final one in builtInIndicators) {
      final check = chart.checkIndicator(one.source);
      expect(check?.diagnostics.where((d) => d.isError), isEmpty, reason: one.id);
      expect(check?.summary, isNotNull, reason: one.id);
      expect(chart.setIndicator(one.id, one.source), isNull, reason: one.id);
    }
    final wrong = chart.checkIndicator('plot nonsense(')!;
    expect(wrong.summary, isNull);
    expect(wrong.diagnostics.first.line, 1);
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
    final state = chart.saveState();
    expect(
      chart.setTimeframe('4h', bars: Float64List.fromList([0, 101, 102, 100, 101, 1])),
      isTrue,
    );
    expect(chart.saveState(), state);
    expect(text(), allOf(contains('Watch'), contains('101,50')));
    expect(chart.setTimeframe('tick'), isTrue);
    chart.setTrades(1);
  });

  testWidgets('words in any script reach the scenes', (tester) async {
    late ChartController chart;
    await tester.runAsync(() async {
      chart = await ChartController.create(
        bars: Float64List.fromList([1792122300000.0, 100, 101, 99, 100.5, 10]),
      );
    });
    // Marathi for an alert, which the engine has no letters for
    final word = String.fromCharCodes([0x938, 0x942, 0x91a, 0x928, 0x93e]);
    chart
      ..resize(const Size(600, 400))
      ..setAlert('a1', '100.2', label: word);
    var frames = 0;
    while (chart.atlasImage == null && frames++ < 200) {
      await tester.pump();
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 1)));
    }
    expect(chart.scenes.ready, isTrue);
    expect(chart.scenes.wordsWanted, isFalse);
    expect(chart.atlasImage, isNotNull);
    late Image image;
    await tester.runAsync(() async => image = await chart.image());
    expect((image.width, image.height), (600, 400));
    image.dispose();
    chart.dispose();
  });

  test('the native library finds a pattern, selects it by a click and copies its lines', () async {
    final make = await loadChartEngine();
    final engine = make()..resize(900, 500);
    addTearDown(engine.dispose);
    // Two tops at 110 with a low at 104 between them
    const legs = [(0, 100.0), (20, 110.0), (35, 104.0), (50, 110.0), (58, 105.2)];
    final closes = <double>[
      for (var l = 0; l + 1 < legs.length; l++)
        for (var i = legs[l].$1; i < legs[l + 1].$1; i++)
          legs[l].$2 +
              (legs[l + 1].$2 - legs[l].$2) * (i - legs[l].$1) / (legs[l + 1].$1 - legs[l].$1),
    ];
    final bars = Float64List(closes.length * barFields);
    for (final (i, c) in closes.indexed) {
      bars.setAll(i * barFields, [1792122300000.0 + i * 60000, c, c + 0.2, c - 0.2, c, 100]);
    }
    engine.load(bars, lastForming: true);
    expect(utf8.decode(engine.render().text), isNot(contains('Double top')));
    engine.showPatterns(patternScaleBits({ChartPatternScale.medium}), 1);
    expect(utf8.decode(engine.render().text), contains('Double top'));
    ChartPattern? picked;
    for (var y = 4.0; y < 470 && picked == null; y += 6) {
      engine.pointer(ChartPointerKind.down, 1, ChartDevice.mouse, 560, y);
      if (engine.pointer(ChartPointerKind.up, 1, ChartDevice.mouse, 560, y).event) {
        picked = engine.takeEvents().whereType<ChartPatternSelected>().firstOrNull?.pattern;
      }
    }
    expect(picked?.kind, 'double_top');
    expect(picked?.stage, ChartPatternStage.forming);
    expect(engine.copyPattern(), isTrue);
    expect(engine.drawings(), contains('segment'));
    expect(engine.clearPattern(), isTrue);
    expect(engine.focusPattern(picked?.id ?? 0), isTrue);
    expect(engine.takeEvents().single, isA<ChartPatternSelected>());
    expect(engine.focusPattern(1), isFalse);
  });

  test('the native library renders layers and keeps the base until it changes', () async {
    final make = await loadChartEngine();
    final engine = make();
    addTearDown(engine.dispose);
    engine.resize(640, 400);
    const n = 120;
    final bars = Float64List(n * barFields);
    for (var i = 0; i < n; i++) {
      final mid = 24500.0 + i;
      bars.setAll(i * barFields, [1792122300000.0 + i * 60000, mid, mid + 6, mid - 6, mid + 2, 50]);
    }
    engine.load(bars, lastForming: true);
    final first = engine.renderLayers();
    expect(first.fresh, isTrue);
    expect(first.baseSplit, inInclusiveRange(1, first.base.words.length));
    expect(first.liveSplit, inInclusiveRange(1, first.live.words.length));
    final kept = List<int>.of(first.base.words);
    expect(engine.tick(1792122300000 + (n - 1) * 60000 + 1000, 24621, 0).redraw, isTrue);
    final tick = engine.renderLayers();
    expect(tick.fresh, isFalse, reason: 'a tick inside the pane keeps the base');
    expect(tick.base.words, isEmpty);
    expect(first.base.words, kept, reason: 'copying the live part leaves the kept base alone');
    expect(tick.live.colors.length * 5, lessThan(first.base.colors.length));
    engine.wheel(-120, 0, 300, 200);
    expect(engine.renderLayers().fresh, isTrue);
  });

  test('the native library builds scenes over one atlas and keeps the base', () async {
    final make = await loadChartEngine();
    final engine = make();
    addTearDown(engine.dispose);
    engine.resize(640, 400);
    const n = 120;
    final bars = Float64List(n * barFields);
    for (var i = 0; i < n; i++) {
      final mid = 24500.0 + i;
      bars.setAll(i * barFields, [1792122300000.0 + i * 60000, mid, mid + 6, mid - 6, mid + 2, 50]);
    }
    engine.load(bars, lastForming: true);
    final first = engine.renderScenes(2);
    expect(first.ready && first.fresh, isTrue);
    final atlas = first.atlas;
    expect(atlas, isNotNull);
    expect(atlas!.length, first.atlasRows * sceneAtlasSize * 4);
    expect(first.base.batchCount, greaterThan(0));
    expect(first.base.split, inInclusiveRange(1, first.base.batchCount));
    final b = first.base.batches;
    for (var k = 0; k < first.base.batchCount; k++) {
      final o = k * sceneBatchWords;
      final run = first.base.indices.sublist(b[o], b[o] + b[o + 1]);
      expect(run.every((i) => i < b[o + 3]), isTrue);
    }
    expect(engine.tick(1792122300000 + (n - 1) * 60000 + 1000, 24621, 0).redraw, isTrue);
    final tick = engine.renderScenes(2);
    expect(tick.fresh, isFalse, reason: 'a tick inside the pane keeps the base');
    expect(tick.atlas, isNull, reason: 'glyphs already in the atlas are not sent again');
    expect(tick.live.colors.length, lessThan(first.base.colors.length));
    expect(engine.renderScenes(3).fresh, isTrue, reason: 'a new pixel ratio builds the base');
  });

  test('the native library glides a tick between frames and keeps the base', () async {
    final make = await loadChartEngine();
    final engine = make();
    addTearDown(engine.dispose);
    engine
      ..resize(640, 400)
      ..setSmoothing(ChartController.defaultSmoothingMs);
    const n = 120;
    final bars = Float64List(n * barFields);
    for (var i = 0; i < n; i++) {
      final mid = 24500.0 + i;
      bars.setAll(i * barFields, [1792122300000.0 + i * 60000, mid, mid + 6, mid - 6, mid + 2, 50]);
    }
    engine.load(bars, lastForming: true);
    expect(engine.advance(0).redraw, isFalse);
    expect(engine.renderScenes(2).fresh, isTrue);
    expect(engine.tick(1792122300000 + (n - 1) * 60000 + 1000, 24622, 0).redraw, isTrue);
    var now = 0.0;
    var frames = 0;
    Float32List? last;
    while (true) {
      now += 1000 / 60;
      final motion = engine.advance(now);
      final scene = engine.renderScenes(2);
      expect(scene.fresh, isFalse, reason: 'the gliding bar moves only the live scene');
      expect(scene.live.positions, isNot(equals(last)));
      last = Float32List.fromList(scene.live.positions);
      frames++;
      if (!motion.moving) {
        break;
      }
      expect(frames, lessThan(60));
    }
    expect(frames, greaterThan(5));
    expect(engine.advance(now + 20).redraw, isFalse);
  });
}
