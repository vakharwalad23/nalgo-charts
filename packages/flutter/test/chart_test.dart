import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

int _f(double v) => (Float32List(1)..[0] = v).buffer.asUint32List()[0];

// Builds frames the way the Rust encoder lays them out, in mesh mode as well
final class _FrameWriter {
  _FrameWriter({this.mesh = false});

  final bool mesh;
  final List<int> words = [];
  final List<int> text = [];
  final List<double> vertices = [];
  final List<int> colors = [];
  final List<int> indices = [];
  int _run = 0;
  int _runIndex = 0;

  int _argb(int rgba) => (((rgba & 0xff) << 24) | ((rgba >> 8) & 0x00ffffff)).toSigned(32);

  void _quad(List<double> q, int rgba) {
    final first = colors.length - _run;
    vertices.addAll(q);
    colors.addAll(List.filled(4, _argb(rgba)));
    indices.addAll([first, first + 1, first + 2, first, first + 2, first + 3]);
  }

  void flush() {
    final end = colors.length;
    if (end > _run) {
      words.addAll([7, _run, end - _run, _runIndex, indices.length - _runIndex]);
      _run = end;
      _runIndex = indices.length;
    }
  }

  void rect(double x, double y, double w, double h, int color) {
    if (mesh) {
      _quad([x, y, x + w, y, x + w, y + h, x, y + h], color);
      return;
    }
    words.addAll([0, _f(x), _f(y), _f(w), _f(h), color]);
  }

  void stroke(List<double> pts, int color, double width, {int dash = 0}) {
    if (mesh && dash == 0 && width <= 1.5) {
      for (var k = 0; k + 3 < pts.length; k += 2) {
        final (ax, ay, bx, by) = (pts[k], pts[k + 1], pts[k + 2], pts[k + 3]);
        final length = math.sqrt((bx - ax) * (bx - ax) + (by - ay) * (by - ay));
        final nx = -(by - ay) * width / 2 / length;
        final ny = (bx - ax) * width / 2 / length;
        _quad([ax + nx, ay + ny, bx + nx, by + ny, bx - nx, by - ny, ax - nx, ay - ny], color);
      }
      return;
    }
    flush();
    words.addAll([1, color, _f(width), dash, pts.length ~/ 2]);
    words.addAll(pts.map(_f));
  }

  void fill(List<double> pts, int color) {
    flush();
    words.addAll([2, color, pts.length ~/ 2]);
    words.addAll(pts.map(_f));
  }

  void label(String s, double x, double y, int color) {
    flush();
    final bytes = utf8.encode(s);
    words.addAll([4, _f(x), _f(y), color, _f(11), 2, 1, text.length, bytes.length]);
    text.addAll(bytes);
  }

  // The word where the next layer starts, as the engine's layer split reports it
  int split() {
    flush();
    return words.length;
  }

  ChartFrame build() {
    flush();
    return ChartFrame(
      Uint32List.fromList(words),
      Uint8List.fromList(text),
      vertices: Float32List.fromList(vertices),
      colors: Int32List.fromList(colors),
      indices: Uint16List.fromList(indices),
    );
  }
}

final class _FakeEngine implements ChartEngine {
  ChartFrame next = ChartFrame.empty();
  int renders = 0;
  int ticks = 0;
  bool disposed = false;
  Size size = Size.zero;
  int nextFlags = 1;

  @override
  bool configure(String timeframe, int periodMs) => timeframe.isNotEmpty;
  @override
  void theme(List<int> colors) {}
  @override
  void resize(double width, double height) => size = Size(width, height);
  @override
  void load(Float64List bars, {required bool lastForming}) {}
  @override
  bool catchUp(Float64List bars, {required bool lastForming}) => true;
  @override
  int prepend(Float64List bars) => bars.length ~/ barFields;
  @override
  (double, double)? screenPrices() => (99, 101);
  int tickFlags = 1;
  @override
  ChartFlags tick(int atMs, double price, double volume) {
    ticks++;
    return ChartFlags(tickFlags);
  }

  final List<String> patternCalls = [];
  @override
  void showPatterns(int scaleBits, int minQuality) =>
      patternCalls.add('show $scaleBits $minQuality');
  @override
  bool focusPattern(int id) {
    patternCalls.add('focus $id');
    return id == 5;
  }

  @override
  bool clearPattern() => true;
  @override
  bool copyPattern() => true;

  final Map<String, String> compares = {};
  @override
  bool setCompare(String id, String label, int color, Float64List bars) {
    compares[id] = label;
    return bars.isNotEmpty;
  }

  @override
  bool removeCompare(String id) => compares.remove(id) != null;
  int compareTicks = 0;
  @override
  bool compareTick(String id, int atMs, double price) {
    compareTicks++;
    return compares.containsKey(id);
  }

  final List<String> pointers = [];
  int resets = 0;
  @override
  ChartFlags pointer(
    ChartPointerKind kind,
    int id,
    ChartDevice device,
    double x,
    double y, {
    double atMs = double.nan,
  }) {
    pointers.add('${kind.name} ${device.name}');
    times.add(atMs);
    return ChartFlags(nextFlags);
  }

  @override
  ChartFlags wheel(double dx, double dy, double x, double y, {double atMs = double.nan}) {
    wheels.add(Offset(dx, dy));
    return ChartFlags(nextFlags);
  }

  @override
  ChartFlags pinch(double factor, double x, double y) {
    pinches.add(factor);
    return ChartFlags(nextFlags);
  }

  /// Event times of the pointers, wheel deltas and pinch factors, in order.
  final List<double> times = [];
  final List<Offset> wheels = [];
  final List<double> pinches = [];

  /// What the engine answers about the pointer.
  ChartCursor nextCursor = ChartCursor.cross;
  bool held = false;

  @override
  ChartCursor cursor() => nextCursor;
  @override
  bool holding() => held;
  @override
  ChartFlags key(String code, int mods, {bool repeat = false}) => ChartFlags(nextFlags);
  @override
  void resetView() => resets++;
  ChartScaleMode mode = ChartScaleMode.linear;
  @override
  void scaleMode(ChartScaleMode mode) => this.mode = mode;
  ChartType type = ChartType.candles;
  @override
  void chartType(ChartType type) => this.type = type;
  String? lookJson;
  @override
  bool look(String lookJson) {
    this.lookJson = lookJson;
    return lookJson.startsWith('{');
  }

  (double?, double?, double?) quoted = (null, null, null);
  @override
  bool quote({double? bid, double? ask, double? previousClose}) {
    quoted = (bid, ask, previousClose);
    return true;
  }

  @override
  double? brickSize() => type == ChartType.renko ? 2.5 : null;
  String? edit;
  @override
  ChartFlags editDrawings(String changeJson) {
    edit = changeJson;
    return const ChartFlags(5);
  }

  ChartMagnet snap = ChartMagnet.off;
  @override
  void magnet(ChartMagnet magnet) => snap = magnet;
  final Map<String, String> alerts = {};
  List<ChartEngineEvent> queued = [];
  final List<String> calls = [];
  @override
  bool setAlert(String id, String label, String price, {bool triggered = false}) {
    alerts[id] = price;
    return true;
  }

  @override
  bool removeAlert(String id) => alerts.remove(id) != null;
  @override
  List<ChartEngineEvent> takeEvents() {
    final out = queued;
    queued = [];
    return out;
  }

  @override
  Future<void>? prepareIndicators() => null;

  @override
  ChartIndicatorError? setIndicator(
    String id,
    String source, {
    Map<String, Object?> inputs = const {},
  }) {
    calls.add('indicator $id');
    return source.isEmpty ? const ChartIndicatorError('invalid', ['empty']) : null;
  }

  @override
  bool removeIndicator(String id) => calls.remove('indicator $id');
  @override
  bool indicatorVisible(String id, bool visible) => calls.contains('indicator $id');
  String? lastColors;
  @override
  bool indicatorColors(String id, List<String?> colors) {
    lastColors = encodeIndicatorColors(id, colors);
    return calls.contains('indicator $id');
  }

  @override
  void setSessions(List<(int, int)> sessions) => calls.add('sessions ${sessions.length}');
  @override
  void sessionOpen(int? openMs) => calls.add('open $openMs');
  @override
  bool setBands(List<ChartBand> bands) {
    calls.add('bands ${bands.length}');
    return true;
  }

  @override
  bool setTerms(String tickSize, {String? upperLimit, String? lowerLimit}) {
    calls.add('terms $tickSize $upperLimit $lowerLimit');
    return true;
  }

  @override
  bool setLines(String linesJson) {
    calls.add('lines');
    return true;
  }

  @override
  void followExits(bool on) => calls.add('follow $on');
  @override
  void clickTrade(ChartSide? side) => calls.add('click ${side?.name}');
  @override
  void showVolume(bool on) => calls.add('volume $on');
  @override
  void showBands(bool on) => calls.add('bands $on');
  String stored = '[]';
  @override
  int setDrawings(String drawingsJson) {
    stored = drawingsJson;
    return 1;
  }

  @override
  int setTradeMarks(String marksJson) {
    calls.add('marks $marksJson');
    return 1;
  }

  @override
  String drawings() => stored;

  int undos = 0;
  @override
  bool undo() => ++undos > 0;
  @override
  bool redo() => false;
  @override
  bool copyDrawing() => true;
  @override
  bool pasteDrawing() => true;
  int shown = 0;
  bool picking = false;
  @override
  bool startReplay(int atMs) {
    shown = 10;
    return true;
  }

  @override
  bool replayStep() => ++shown > 0;
  @override
  bool replayBack() => --shown > 0;
  @override
  bool stopReplay() {
    final was = shown > 0;
    shown = 0;
    return was;
  }

  @override
  void replayPick(bool on) => picking = on;
  @override
  int replayShown() => shown;
  int profileRows = 0;
  @override
  void volumeProfile(int rows) => profileRows = rows;
  String? tool;
  @override
  bool setTool(String? name) {
    tool = name;
    return name != null && name != 'spline';
  }

  final Map<String, double> shares = {};
  @override
  double? paneShare(String id) => shares[id];
  @override
  void setPaneShare(String id, double? share) =>
      share == null ? shares.remove(id) : shares[id] = share;
  double smoothing = -1;
  // Frames the fake still glides after a tick, and the frame times it was stepped at
  int glideFrames = 0;
  final List<double> steps = [];

  @override
  void setSmoothing(double ms) => smoothing = ms;

  int glideBits = 0;
  @override
  ChartMotion advance(double nowMs) {
    steps.add(nowMs);
    if (glideFrames == 0) {
      return const ChartMotion(0);
    }
    glideFrames--;
    return ChartMotion((glideFrames > 0 ? 3 : 1) | glideBits);
  }

  final List<int?> clock = [];
  @override
  bool setNow(int? nowMs) {
    clock.add(nowMs);
    return clock.length.isOdd;
  }

  @override
  ChartFrame render() {
    renders++;
    return next;
  }

  // Layers to hand out in order; without them the whole frame is the base
  final List<ChartLayers> layerQueue = [];

  // Scenes to hand out in order; without them the engine has none and frames are layered
  final List<ChartScenes> sceneQueue = [];

  @override
  ChartScenes renderScenes(double scale) =>
      sceneQueue.isNotEmpty ? sceneQueue.removeAt(0) : ChartScenes.unavailable();

  @override
  ChartLayers renderLayers() {
    renders++;
    if (layerQueue.isNotEmpty) {
      return layerQueue.removeAt(0);
    }
    return ChartLayers(
      fresh: true,
      base: next,
      baseSplit: next.words.length,
      live: ChartFrame.empty(),
      liveSplit: 0,
    );
  }

  @override
  void dispose() => disposed = true;
}

ChartFrame _sample({bool mesh = false}) {
  final w = _FrameWriter(mesh: mesh)
    ..rect(0, 0, 400, 300, 0x121519ff)
    ..stroke([10, 10, 10, 60], 0x2fbf71ff, 1)
    ..rect(6, 20, 8, 30, 0x2fbf71ff)
    ..stroke([20, 15, 20, 70], 0xf0565aff, 1)
    ..rect(16, 25, 8, 35, 0xf0565aff)
    ..stroke([0, 100, 200, 120, 400, 90], 0x5b8defff, 2)
    ..stroke([0, 150, 400, 150], 0xa0a9b4ff, 1, dash: 1)
    ..fill([300, 140, 400, 140, 400, 160, 300, 160], 0x5b8def40)
    ..flush();
  w.words.addAll([5, _f(0), _f(0), _f(200), _f(200), 6, 99]);
  return w.build();
}

Widget _framed(ChartController controller) => Directionality(
  textDirection: TextDirection.ltr,
  child: Center(
    child: RepaintBoundary(
      child: SizedBox(
        width: 400,
        height: 300,
        child: ChartView(controller: controller, label: 'chart'),
      ),
    ),
  ),
);

Widget _host(ChartController controller) => Directionality(
  textDirection: TextDirection.ltr,
  child: ChartView(controller: controller, label: 'chart'),
);

void main() {
  test('colors come from rgba words', () {
    expect(rgbaColor(0x11223344), const Color(0x44112233));
  });

  testWidgets('ticks in one frame render once and the view sizes the engine', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Center(
          child: SizedBox(
            width: 400,
            height: 300,
            child: ChartView(controller: controller, label: 'ACME chart'),
          ),
        ),
      ),
    );
    await tester.pump();
    expect(engine.size, const Size(400, 300));
    final before = engine.renders;
    for (var i = 0; i < 20; i++) {
      controller.tick(DateTime.utc(2026, 11, 21, 4), 24500.0 + i, 1);
    }
    await tester.pump();
    expect(engine.ticks, 20);
    expect(engine.renders, before + 1);
    expect(find.bySemanticsLabel('ACME chart'), findsOneWidget);

    // Unknown ops stop the replay instead of throwing
    expect(tester.takeException(), isNull);
  });

  testWidgets('a finger on the chart does not scroll the page around it', (tester) async {
    final page = ScrollController();
    addTearDown(page.dispose);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: SingleChildScrollView(
          controller: page,
          child: Column(
            children: [
              SizedBox(height: 400, child: _host(ChartController(_FakeEngine()..next = _sample()))),
              const ColoredBox(
                color: Color(0xFF000000),
                child: SizedBox(height: 800, width: 400, child: Text('below')),
              ),
            ],
          ),
        ),
      ),
    );
    await tester.pump();
    await tester.dragFrom(const Offset(200, 300), const Offset(0, -200));
    await tester.pump();
    expect(page.offset, 0);
    await tester.dragFrom(const Offset(200, 500), const Offset(0, -200));
    await tester.pump();
    expect(page.offset, greaterThan(100));
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('a gliding tick steps once per display frame at vsync time, then stops', (
    tester,
  ) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine, layered: false);
    expect(engine.smoothing, ChartController.defaultSmoothingMs);
    await tester.pumpWidget(_framed(controller));
    await tester.pump();
    engine
      ..steps.clear()
      ..glideFrames = 4;
    final before = controller.frames;
    controller.tick(DateTime.utc(2026, 11, 21, 4), 24500, 1);
    for (var i = 0; i < 8; i++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
    expect(controller.frames - before, 4);
    expect(engine.steps, hasLength(4));
    for (var i = 1; i < engine.steps.length; i++) {
      expect(engine.steps[i] - engine.steps[i - 1], closeTo(16, 0.001));
    }

    final still = _FakeEngine()..next = _sample();
    final plain = ChartController(still, layered: false, smoothing: 0);
    await tester.pumpWidget(_framed(plain));
    await tester.pump();
    plain.tick(DateTime.utc(2026, 11, 21, 4), 24500, 1);
    await tester.pump();
    expect(still.smoothing, 0);
    expect(still.steps, isEmpty);
  });

  testWidgets('replay calls reach the engine and pick raises the callback', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    var changed = 0;
    final controller = ChartController(engine, onReplayChanged: () => changed++);
    expect(engine.startReplay(DateTime.utc(2026, 11, 20, 4).millisecondsSinceEpoch), isTrue);
    expect(controller.replayStep(), isTrue);
    expect(controller.replayShown, 11);
    expect(controller.replayBack(), isTrue);
    expect(controller.stopReplay(), isTrue);
    expect(controller.stopReplay(), isFalse);
    expect(controller.undo(), isTrue);
    expect(engine.undos, 1);
    expect(controller.redo(), isFalse);
    expect(controller.copyDrawing(), isTrue);
    expect(controller.pasteDrawing(), isTrue);
    controller.replayPick(true);
    expect(engine.picking, isTrue);
    expect(const ChartFlags(32).replayChanged, isTrue);
    expect(changed, 0);
    await tester.pump();
    controller.dispose();
  });

  testWidgets('alerts and events reach the engine and the callback', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final got = <ChartEngineEvent>[];
    final controller = ChartController(engine, onEvents: got.addAll);
    expect(controller.setAlert('a1', 'Above', '24510.05'), isTrue);
    expect(engine.alerts, {'a1': '24510.05'});
    expect(controller.removeAlert('a1'), isTrue);
    expect(controller.removeAlert('a1'), isFalse);
    expect(engine.alerts, isEmpty);
    const fired = ChartAlertFired('a2', '24400');
    engine.queued = [fired];
    controller.tick(DateTime.utc(2026, 11, 23, 4), 24400, 1);
    expect(got, isEmpty);
    engine.tickFlags = 65;
    controller.tick(DateTime.utc(2026, 11, 23, 4), 24400, 1);
    expect(got, [fired]);
    const trade = ChartTradeAt(ChartSide.buy, '24500.05', ChartOrderType.limit);
    engine
      ..queued = [trade]
      ..nextFlags = 65;
    controller.key(
      const KeyDownEvent(
        physicalKey: PhysicalKeyboardKey.keyA,
        logicalKey: LogicalKeyboardKey.keyA,
        timeStamp: Duration.zero,
      ),
    );
    expect(got, [fired, trade]);
    for (final (key, code) in [
      (PhysicalKeyboardKey.keyR, 'KeyR'),
      (PhysicalKeyboardKey.keyZ, 'KeyZ'),
      (PhysicalKeyboardKey.keyY, 'KeyY'),
      (PhysicalKeyboardKey.keyC, 'KeyC'),
      (PhysicalKeyboardKey.keyV, 'KeyV'),
      (PhysicalKeyboardKey.keyQ, null),
    ]) {
      expect(physicalCode(key), code);
    }
    await tester.pump();
    controller.dispose();
  });

  testWidgets('indicators, sessions, terms, lines, toggles and drawings reach the engine', (
    tester,
  ) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    expect(controller.setIndicator('rsi', 'plot x'), isNull);
    expect(controller.setIndicator('bad', '')?.messages, ['empty']);
    expect(controller.indicatorVisible('rsi', false), isTrue);
    expect(controller.indicatorColors('rsi', ['#112233', null]), isTrue);
    expect(engine.lastColors, 'rsi\t#112233,');
    expect(controller.removeIndicator('rsi'), isTrue);
    controller.sessions([(1, 2)], openMs: 1);
    expect(controller.setBands([const ChartBand(1, 2, 'Pre-open')]), isTrue);
    expect(controller.setTerms('0.05', upperLimit: '25000'), isTrue);
    expect(controller.setLines('[]'), isTrue);
    controller
      ..followExits(false)
      ..clickTrade(ChartSide.sell)
      ..clickTrade(null)
      ..showVolume(false)
      ..showBands(false);
    expect(engine.calls, [
      'indicator bad',
      'sessions 1',
      'open 1',
      'bands 1',
      'terms 0.05 25000 null',
      'lines',
      'follow false',
      'click sell',
      'click null',
      'volume false',
      'bands false',
    ]);
    expect(controller.setDrawings('[{"id":"d1"}]'), 1);
    expect(controller.drawings(), '[{"id":"d1"}]');
    await tester.pump();
    controller.dispose();
  });

  testWidgets('compares reach the engine', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    expect(controller.setCompare('bank', 'OTHER', 0x2878dcff, Float64List(barFields)), isTrue);
    expect(engine.compares, {'bank': 'OTHER'});
    controller.compareTick('bank', DateTime.utc(2026, 11, 23, 4), 51000);
    controller.compareTick('other', DateTime.utc(2026, 11, 23, 4), 51000);
    expect(engine.compareTicks, 2);
    controller.removeCompare('bank');
    controller.removeCompare('bank');
    expect(engine.compares, isEmpty);
    await tester.pump();
    controller.dispose();
  });

  testWidgets('a resting finger reads the crosshair and a double tap resets the view', (
    tester,
  ) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: ChartView(controller: controller, label: 'chart'),
      ),
    );
    final at = tester.getCenter(find.byType(ChartView));
    final hold = await tester.startGesture(at, kind: PointerDeviceKind.touch);
    await tester.pump(chartLongPress + const Duration(milliseconds: 50));
    await hold.moveBy(const Offset(30, 0));
    await hold.up();
    expect(engine.pointers, [
      'down touch',
      'cancel touch',
      'move mouse',
      'move mouse',
      'leave mouse',
    ]);
    expect(engine.resets, 0);
    engine.pointers.clear();
    final pan = await tester.startGesture(at, kind: PointerDeviceKind.touch);
    await pan.moveBy(const Offset(60, 0));
    await tester.pump(chartLongPress * 2);
    await pan.up();
    expect(engine.pointers, ['down touch', 'move touch', 'up touch'], reason: 'a pan stays a pan');
    await tester.pump(chartDoubleTap * 2);
    await tester.tapAt(at, kind: PointerDeviceKind.touch);
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tapAt(at, kind: PointerDeviceKind.touch);
    expect(engine.resets, 1);
    await tester.pump(chartDoubleTap * 2);
    await tester.tapAt(at, kind: PointerDeviceKind.mouse);
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tapAt(at, kind: PointerDeviceKind.mouse);
    expect(engine.resets, 1, reason: 'a mouse double click is left to the engine');
    await tester.pump();
    controller.dispose();
  });

  testWidgets('a hand that holds something keeps it on a long press', (tester) async {
    final engine = _FakeEngine()
      ..next = _sample()
      ..held = true;
    final controller = ChartController(engine);
    await tester.pumpWidget(_host(controller));
    final at = tester.getCenter(find.byType(ChartView));
    final hold = await tester.startGesture(at, kind: PointerDeviceKind.touch);
    await tester.pump(chartLongPress * 2);
    await hold.moveBy(const Offset(0, 30), timeStamp: const Duration(milliseconds: 640));
    await hold.up(timeStamp: const Duration(milliseconds: 656));
    expect(engine.pointers, ['down touch', 'move touch', 'up touch']);
    expect(engine.times.sublist(1), [640, 656], reason: 'a flick takes its speed from these');
    await tester.pump(chartDoubleTap * 2);
    controller.dispose();
  });

  testWidgets('trackpad gestures scroll and pinch by what each event adds', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    await tester.pumpWidget(_host(controller));
    final at = tester.getCenter(find.byType(ChartView));
    final pad = await tester.createGesture(kind: PointerDeviceKind.trackpad);
    await pad.panZoomStart(at);
    await pad.panZoomUpdate(at, pan: const Offset(12, 3));
    await pad.panZoomUpdate(at, pan: const Offset(12, 3), scale: 1.2);
    await pad.panZoomUpdate(at, pan: const Offset(12, 3), scale: 1.5);
    await pad.panZoomEnd();
    expect(engine.wheels, [const Offset(-12, -3)]);
    expect(engine.pinches, [1.2, closeTo(1.25, 1e-9)]);
    // Browsers report a trackpad pinch as a scale signal, the square root of the fingers' spread
    debugDefaultTargetPlatformOverride = TargetPlatform.macOS;
    await tester.sendEventToBinding(PointerScaleEvent(position: at, scale: 1.1));
    expect(engine.pinches.last, closeTo(1.21, 1e-9));
    debugDefaultTargetPlatformOverride = TargetPlatform.windows;
    expect(browserPinch(1.1, 1), closeTo(1.21, 1e-9));
    expect(browserPinch(1.1, 2), closeTo(1.4641, 1e-9), reason: 'the event came in CSS pixels');
    debugDefaultTargetPlatformOverride = null;
    await tester.pump();
    controller.dispose();
  });

  testWidgets('a hidden chart takes ticks and renders once when it shows again', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    Widget shown({required bool on}) => TickerMode(enabled: on, child: _host(controller));
    await tester.pumpWidget(shown(on: true));
    await tester.pump();
    await tester.pumpWidget(shown(on: false));
    await tester.pump();
    final before = engine.renders;
    for (var k = 0; k < 5; k++) {
      controller.tick(DateTime.utc(2026, 12, 22, 4, 0, k), 100, 1);
      await tester.pump(const Duration(milliseconds: 16));
    }
    expect(engine.renders, before);
    await tester.pumpWidget(shown(on: true));
    await tester.pump();
    expect(engine.renders, before + 1);
    controller.dispose();
  });

  testWidgets('a glide that nears the oldest bar asks for history', (tester) async {
    final engine = _FakeEngine()
      ..next = _sample()
      ..glideFrames = 2
      ..glideBits = 4;
    var asked = 0;
    final controller = ChartController(engine, onNeedHistory: () => asked++);
    await tester.pumpWidget(_host(controller));
    await tester.pump(const Duration(milliseconds: 16));
    await tester.pump(const Duration(milliseconds: 16));
    expect(asked, greaterThan(0));
    controller.dispose();
  });

  testWidgets('a scale mode reaches the engine and draws again', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: ChartView(controller: controller, label: 'chart'),
      ),
    );
    await tester.pump();
    var before = engine.renders;
    controller.scaleMode(ChartScaleMode.log);
    await tester.pump();
    expect(engine.mode, ChartScaleMode.log);
    expect(engine.renders, before + 1);
    controller.chartType(ChartType.heikinAshi);
    await tester.pump();
    expect(engine.type, ChartType.heikinAshi);
    expect(engine.renders, before + 2);
    controller.magnet(ChartMagnet.strong);
    await tester.pump();
    expect(engine.snap, ChartMagnet.strong);
    expect(engine.renders, before + 3);
    controller.volumeProfile(24);
    expect(engine.profileRows, 24);
    expect(controller.setTool('longPosition'), isTrue);
    expect(engine.tool, 'longPosition');
    expect(controller.setTool('spline'), isFalse);
    expect(controller.setTool(null), isFalse);
    expect(engine.tool, isNull);
    await tester.pump();
    before += 1;
    controller.setNow(DateTime.utc(2026, 11, 23, 4, 0, 1));
    await tester.pump();
    expect(engine.renders, before + 4);
    controller.setNow(null);
    await tester.pump();
    expect(engine.clock, [DateTime.utc(2026, 11, 23, 4, 0, 1).millisecondsSinceEpoch, null]);
    expect(engine.renders, before + 4, reason: 'an unchanged countdown renders nothing');
  });

  testWidgets('pointer input that asks for history calls back', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    var asked = 0;
    final controller = ChartController(engine, onNeedHistory: () => asked++);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: ChartView(controller: controller, label: 'chart'),
      ),
    );
    engine.nextFlags = 3;
    await tester.dragFrom(const Offset(100, 100), const Offset(300, 0));
    await tester.pump();
    expect(asked, greaterThan(0));
    await tester.pumpWidget(const SizedBox());
    controller.dispose();
    expect(engine.disposed, isTrue);
  });

  testWidgets('the painter matches its golden frame', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Center(
          child: RepaintBoundary(
            child: SizedBox(
              width: 400,
              height: 300,
              child: ChartView(controller: controller, label: 'chart'),
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/frame.png'));
  });

  testWidgets('a label stands where the engine puts it', (tester) async {
    // The test font is a square of the font size per letter
    final frame =
        (_FrameWriter()
              ..label('1234', 100, 50, 0xe6e9eeff)
              ..label('12', 60, 20, 0xe6e9eeff))
            .build();
    final controller = ChartController(_FakeEngine()..next = frame, layered: false);
    await tester.pumpWidget(_framed(controller));
    await tester.pump();
    expect(
      find.byType(CustomPaint).last,
      paints
        ..paragraph(offset: const Offset(56, 44.5))
        ..paragraph(offset: const Offset(38, 14.5)),
    );
  });

  testWidgets('engine triangles draw the same golden frame', (tester) async {
    final frame = _sample(mesh: true);
    expect(frame.words.where((w) => w == 7), isNotEmpty);
    expect(frame.colors.length, frame.vertices.length ~/ 2);
    final engine = _FakeEngine()..next = frame;
    final controller = ChartController(engine);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Center(
          child: RepaintBoundary(
            child: SizedBox(
              width: 400,
              height: 300,
              child: ChartView(controller: controller, label: 'chart'),
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/frame.png'));
    expect(tester.takeException(), isNull);
  });

  testWidgets('the single frame fallback draws the same golden frame', (tester) async {
    final engine = _FakeEngine()..next = _sample();
    final controller = ChartController(engine, layered: false);
    await tester.pumpWidget(_framed(controller));
    await tester.pump();
    expect(controller.frames, greaterThan(0));
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/frame.png'));
  });

  testWidgets('layers stack base, live, overlay and top and keep the base on the gpu', (
    tester,
  ) async {
    // Base: background and a closed bar; overlay: a drawing across the forming bar's spot
    final base = _FrameWriter(mesh: true)
      ..rect(0, 0, 400, 300, 0x101418ff)
      ..rect(40, 100, 20, 100, 0x26a69aff);
    final baseSplit = base.split();
    base.rect(90, 140, 120, 20, 0x5b8defff);
    // Live: the forming bar under the drawing; top: the last price line over both
    List<ChartLayers> layersFor(int price) {
      final live = _FrameWriter(mesh: true)..rect(120, 80, 30, 160, 0xef5350ff);
      final liveSplit = live.split();
      live.rect(0, price.toDouble(), 400, 4, 0xf5c542ff);
      return [
        ChartLayers(
          fresh: true,
          base: base.build(),
          baseSplit: baseSplit,
          live: live.build(),
          liveSplit: liveSplit,
        ),
      ];
    }

    final engine = _FakeEngine();
    final first = layersFor(150).first;
    engine.layerQueue.add(first);
    final controller = ChartController(engine);
    await tester.pumpWidget(_framed(controller));
    await tester.pump();
    expect(controller.baseFrames, 1);
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/layers.png'));

    // A tick: the base holds, so it moves into a GPU image and only live and top replay
    final tick = layersFor(150).first;
    engine.layerQueue.add(
      ChartLayers(
        fresh: false,
        base: ChartFrame.empty(),
        baseSplit: 0,
        live: tick.live,
        liveSplit: tick.liveSplit,
      ),
    );
    controller.invalidate();
    await tester.pump();
    expect(controller.baseFrames, 1);
    expect(identical(controller.layers.base, first.base), isTrue);
    final scenePainter =
        tester.widget<CustomPaint>(find.byType(CustomPaint).last).painter! as SceneChartPainter;
    final painter = scenePainter.fallback;
    expect(scenePainter.sceneFrames, 0);
    expect(painter.baseOnGpu, isTrue);
    expect(painter.imagesMade, 1);
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/layers.png'));
    expect(tester.takeException(), isNull);
  });

  testWidgets('scenes draw the layered golden from vertex lists over the atlas', (tester) async {
    // The fake scenes carry clips in device pixels at a ratio of 1
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetDevicePixelRatio);
    // The same marks as the layers golden, as quads that sample the atlas's solid texel
    ChartScene scene(List<List<int>> rects, int split) {
      final n = rects.length;
      final positions = Float32List(n * 8);
      final uvs = Float32List(n * 8)..fillRange(0, n * 8, 1);
      final colors = Int32List(n * 4);
      final indices = Uint16List(n * 6);
      final batches = Uint32List(2 * sceneBatchWords);
      for (var k = 0; k < n; k++) {
        final r = rects[k];
        final x0 = r[0].toDouble(), y0 = r[1].toDouble();
        final x1 = x0 + r[2], y1 = y0 + r[3];
        positions.setAll(k * 8, [x0, y0, x1, y0, x1, y1, x0, y1]);
        final rgba = r[4];
        final argb = ((rgba & 0xff) << 24) | (rgba >> 8);
        colors.fillRange(k * 4, k * 4 + 4, argb.toSigned(32));
      }
      // Batch one holds the rects before the split, batch two the rest, each rebased
      void batch(int b, int from, int to) {
        final local = [0, 1, 2, 0, 2, 3];
        for (var k = from; k < to; k++) {
          indices.setAll(k * 6, local.map((i) => (k - from) * 4 + i));
        }
        batches.setAll(b * sceneBatchWords, [
          from * 6,
          (to - from) * 6,
          from * 4,
          (to - from) * 4,
          0,
          0,
          400,
          300,
        ]);
      }

      batch(0, 0, split);
      batch(1, split, n);
      return ChartScene(
        positions: positions,
        uvs: uvs,
        colors: colors,
        indices: indices,
        batches: batches,
        split: 1,
      );
    }

    final base = scene([
      [0, 0, 400, 300, 0x101418ff],
      [40, 100, 20, 100, 0x26a69aff],
      [90, 140, 120, 20, 0x5b8defff],
    ], 2);
    final live = scene([
      [120, 80, 30, 160, 0xef5350ff],
      [0, 150, 400, 4, 0xf5c542ff],
    ], 1);
    final atlas = Uint8List(sceneAtlasSize * 64 * 4);
    for (final i in [0, 1, sceneAtlasSize, sceneAtlasSize + 1]) {
      atlas.fillRange(i * 4, i * 4 + 4, 255);
    }
    final engine = _FakeEngine();
    engine.sceneQueue.add(
      ChartScenes(ready: true, fresh: true, base: base, live: live, atlas: atlas, atlasRows: 64),
    );
    final controller = ChartController(engine);
    await tester.pumpWidget(_framed(controller));
    await tester.pump();
    // The first frame waits on the atlas image and draws layers meanwhile
    expect(controller.atlasImage, isNull);
    await tester.runAsync(() async {
      for (var i = 0; i < 200 && controller.atlasImage == null; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 5));
      }
    });
    expect(controller.atlasImages, 1);
    engine.sceneQueue.add(
      ChartScenes(ready: true, fresh: false, base: ChartScene.empty(), live: live),
    );
    await tester.pump();
    expect(identical(controller.scenes.base, base), isTrue);
    final painter =
        tester.widget<CustomPaint>(find.byType(CustomPaint).last).painter! as SceneChartPainter;
    expect(painter.sceneFrames, greaterThan(0));
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/layers.png'));
    // A held frame moves the base into a GPU image and still draws the same picture
    engine.sceneQueue.add(
      ChartScenes(ready: true, fresh: false, base: ChartScene.empty(), live: live),
    );
    controller.invalidate();
    await tester.pump();
    expect(painter.baseOnGpu, isTrue);
    await expectLater(find.byType(RepaintBoundary).first, matchesGoldenFile('goldens/layers.png'));
    expect(tester.takeException(), isNull);
  });

  testWidgets('a divider drag reports resized panes and the cursor follows the engine', (
    tester,
  ) async {
    final engine = _FakeEngine()..next = _sample();
    var resized = 0;
    final controller = ChartController(engine, onPanesResized: () => resized++);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: SizedBox(
          width: 400,
          height: 300,
          child: ChartView(controller: controller, label: 'ACME chart'),
        ),
      ),
    );
    engine
      ..nextFlags = 1
      ..nextCursor = ChartCursor.rows;
    final gesture = await tester.startGesture(
      const Offset(100, 200),
      kind: PointerDeviceKind.mouse,
    );
    await tester.pump();
    expect(controller.cursor.value, ChartCursor.rows);
    engine
      ..nextFlags = 1 | 8
      ..nextCursor = ChartCursor.cross;
    await gesture.up();
    await tester.pump();
    expect(resized, 1);
    expect(controller.cursor.value, ChartCursor.cross);
    controller.setPaneShare('rsi', 0.3);
    expect(controller.paneShare('rsi'), 0.3);
    controller.setPaneShare('rsi', null);
    expect(controller.paneShare('rsi'), isNull);
  });
}
