import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui';

import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts/src/events.dart';

/// An engine that records what it is asked and answers what a test sets.
final class FakeEngine implements ChartEngine {
  ChartFrame next = ChartFrame.empty();
  int renders = 0;
  int ticks = 0;
  bool disposed = false;
  Size size = Size.zero;
  int nextFlags = 1;

  @override
  bool configure(String timeframe, int periodMs) {
    calls.add('configure $timeframe $periodMs');
    return true;
  }

  @override
  void theme(List<int> colors) => calls.add('theme');
  @override
  void resize(double width, double height) => size = Size(width, height);
  @override
  void load(Float64List bars, {required bool lastForming}) =>
      calls.add('load ${bars.length ~/ barFields}');
  @override
  bool catchUp(Float64List bars, {required bool lastForming}) {
    calls.add('catch up ${bars.length ~/ barFields}');
    return caught.isEmpty || caught.removeAt(0);
  }

  /// What the next calls of [catchUp] answer; true without one.
  final List<bool> caught = [];
  @override
  int prepend(Float64List bars) {
    calls.add('prepend ${bars.length ~/ barFields}');
    return bars.length ~/ barFields;
  }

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
  List<ChartEvent> queued = [];
  final List<String> calls = [];
  @override
  bool setAlert(String id, String label, String price, {bool triggered = false}) {
    alerts[id] = price;
    return true;
  }

  @override
  bool removeAlert(String id) => alerts.remove(id) != null;
  @override
  List<ChartEvent> takeEvents() {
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
    return source.isEmpty ? const ChartIndicatorError('invalid', [ChartDiagnostic('empty')]) : null;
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

  /// The bits of the plugins in the build; all of them.
  int pluginBits = 0x7ff;
  @override
  int plugins() => pluginBits;
  @override
  bool setZones(String shown, String? exchange) {
    calls.add('zones $shown $exchange');
    return shown.contains('/') || shown == 'UTC';
  }

  @override
  bool locale(String localeJson) {
    calls.add('locale $localeJson');
    return true;
  }

  @override
  void setTrades(int trades) => calls.add('trades $trades');
  @override
  Float64List? view() => Float64List.fromList([1000, 2000, 110, 90, 0, 10, 300, 200]);

  /// Words the scenes wait for and those handed over, in order.
  List<(String, double)> wanted = [];
  final List<ChartWord> supplied = [];
  @override
  String wantedTexts() => jsonEncode([
    for (final (text, px) in wanted) {'text': text, 'px': px},
  ]);
  @override
  bool supplyText(ChartWord word) {
    supplied.add(word);
    wanted = wanted.sublist(1);
    return true;
  }

  @override
  String? checkIndicator(String timeframe, String source, String inputsJson) {
    calls.add('check $timeframe $inputsJson');
    return '{"diagnostics":[{"severity":"error","message":"no plot",'
        '"span":{"line":2,"column":3,"length":4}}],"summary":null}';
  }

  String shapes = '[]';
  @override
  int setShapes(String shapesJson) {
    calls.add('shapes');
    shapes = shapesJson;
    return (jsonDecode(shapesJson) as List<Object?>).length;
  }

  @override
  bool putShape(String shapeJson) => true;
  @override
  bool removeShape(String id) => id == 's1';
  String state = '{"version":1}';
  @override
  String saveState() => state;
  @override
  bool restoreState(String stateJson) {
    calls.add('restore');
    state = stateJson;
    return true;
  }
}
