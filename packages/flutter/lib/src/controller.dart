import 'dart:async';
import 'dart:collection';
import 'dart:convert';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';

import 'engine.dart';
import 'engine_ffi.dart' if (dart.library.js_interop) 'engine_web.dart' show loadChartEngine;
import 'events.dart';
import 'keys.dart';
import 'options.dart';
import 'painter.dart';
import 'patterns.dart';
import 'scene_painter.dart';
import 'words.dart';

part 'controller_look.dart';
part 'controller_patterns.dart';
part 'controller_plugins.dart';
part 'controller_scenes.dart';

/// Drives one chart: feeds it bars, trades and input, and renders at most once per frame. It tells
/// its listeners after each frame, and `events` what happened.
final class ChartController extends ChangeNotifier
    with _ControllerScenes, _ControllerLook, _ControllerPlugins, _ControllerPatterns {
  /// A controller over `engine`; it owns the engine and frees it on dispose. [create] makes both.
  ChartController(
    this.engine, {
    this.layered = true,
    this.useScenes = true,
    this.smoothing = defaultSmoothingMs,
  }) {
    engine.setSmoothing(smoothing);
  }

  /// Loads the engine once for the app and makes a chart; `bars` as [packBars] gives them.
  ///
  /// Throws an [ArgumentError] for a timeframe or a zone that is none.
  static Future<ChartController> create({
    String timeframe = '1m',
    Float64List? bars,
    bool lastForming = true,
    ChartTheme theme = ChartTheme.dark,
    String? zone,
    String? exchangeZone,
    double smoothing = defaultSmoothingMs,
  }) async {
    final chart = ChartController((await loadChartEngine())(), smoothing: smoothing)..theme(theme);
    final zoned = zone != null || exchangeZone != null;
    if (zoned && !chart.zones(zone ?? 'UTC', exchange: exchangeZone)) {
      chart.dispose();
      throw ArgumentError('unknown zone: $zone, $exchangeZone');
    }
    if (!chart.setTimeframe(timeframe, bars: bars, lastForming: lastForming)) {
      chart.dispose();
      throw ArgumentError.value(timeframe, 'timeframe');
    }
    return chart;
  }

  /// The glide time constant a controller smooths live motion with, in milliseconds.
  static const double defaultSmoothingMs = 40;

  /// Glide time constant in milliseconds; zero draws every tick at once. While anything glides
  /// the controller steps it on every display frame with the frame's vsync time, then stops
  /// asking for frames.
  final double smoothing;

  /// The chart.
  @override
  final ChartEngine engine;

  /// Whether frames render in layers, with the still part kept on the GPU between ticks; false
  /// renders one full frame each time, which hosts use as the fallback and for golden checks.
  final bool layered;

  /// Whether a [layered] controller draws scene frames: every mark a textured triangle over one
  /// glyph atlas, a handful of GPU draw calls per frame. Frames fall back to layers whenever the
  /// engine cannot build scenes or a new atlas image is still being made.
  final bool useScenes;

  @override
  bool get _sceneMode => layered && useScenes;

  final StreamController<ChartEvent> _events = StreamController.broadcast(sync: true);

  // A listener may change the chart, which raises the next event before this one is told to all
  final Queue<ChartEvent> _untold = Queue();
  bool _telling = false;

  /// What happens on the chart, as it happens. A listener may call the chart; what that raises is
  /// told once every listener heard the event before it.
  Stream<ChartEvent> get events => _events.stream;

  /// The cursor for where the mouse is and what it holds.
  final ValueNotifier<ChartCursor> cursor = ValueNotifier<ChartCursor>(ChartCursor.cross);

  ChartFrame _frame = ChartFrame.empty();
  ChartLayers _layers = ChartLayers.empty();
  bool _scheduled = false;
  int _frameId = 0;
  bool _disposed = false;
  bool _shown = true;
  bool _stale = false;
  ui.Size _size = ui.Size.zero;
  String _timeframe = '1m';
  double? _price;
  Timer? _clock;
  bool _countdown = false;

  /// The timeframe of the bars.
  @override
  String get timeframe => _timeframe;

  /// The newest price; null before bars load.
  double? get price => _price;

  /// The last rendered frame, when not [layered].
  ChartFrame get frame => _frame;

  /// The last rendered layers, when [layered]; the base is always the latest one drawn.
  ChartLayers get layers => _layers;

  /// Base layers drawn so far, for tests and the frame time overlay.
  int baseFrames = 0;

  /// Frames rendered so far, for tests and the frame time overlay.
  int frames = 0;

  void _emit(ChartEvent event) {
    _untold.add(event);
    if (_telling) {
      return;
    }
    _telling = true;
    try {
      // A listener of an earlier event may have disposed the chart
      while (_untold.isNotEmpty && !_disposed) {
        _events.add(_untold.removeFirst());
      }
    } finally {
      _telling = false;
    }
  }

  @override
  void _apply(ChartFlags flags) {
    if (flags.redraw) {
      invalidate();
    }
    if (flags.event) {
      _deliverEvents();
    }
    if (flags.panesChanged || flags.drawingsChanged) {
      _emit(const ChartStateChanged());
    }
    if (flags.replayChanged) {
      _emit(const ChartReplayChanged());
    }
    if (flags.barOpened) {
      _emit(const ChartBarOpened());
    }
    if (flags.needHistory) {
      _emit(const ChartNeedsHistory());
    }
  }

  @override
  void _deliverEvents() {
    for (final event in engine.takeEvents()) {
      if (event is ChartShapeMoved && event.dropped) {
        _shapeMoved(event);
      }
      _emit(event);
    }
  }

  /// Whether the chart can be seen. A chart that cannot still takes ticks and bars but renders
  /// nothing until it shows again; the view sets it.
  bool get shown => _shown;
  set shown(bool value) {
    if (value == _shown) {
      return;
    }
    _shown = value;
    if (value && _stale) {
      invalidate();
    }
    _tellTime();
  }

  /// Asks for a render before the next frame; many calls in one frame render once.
  @override
  void invalidate() {
    if (!_shown) {
      _stale = true;
      return;
    }
    if (_scheduled || _disposed) {
      return;
    }
    _scheduled = true;
    _frameId = SchedulerBinding.instance.scheduleFrameCallback(_render);
    SchedulerBinding.instance.ensureVisualUpdate();
  }

  void _render(Duration frameTime) {
    _scheduled = false;
    if (_disposed) {
      return;
    }
    _stale = false;
    // The frame's vsync time, not the wall clock, so every step is one display frame long
    final motion = smoothing > 0
        ? engine.advance(frameTime.inMicroseconds / 1000)
        : const ChartMotion(0);
    final fromScenes = _renderScenes();
    if (fromScenes && _scenes.fresh) {
      baseFrames++;
    }
    if (!layered) {
      _frame = engine.render();
    } else if (!fromScenes) {
      final l = engine.renderLayers();
      if (l.fresh) {
        baseFrames++;
      }
      _layers = l.fresh
          ? l
          : ChartLayers(
              fresh: false,
              base: _layers.base,
              baseSplit: _layers.baseSplit,
              live: l.live,
              liveSplit: l.liveSplit,
            );
    }
    frames++;
    notifyListeners();
    if (motion.needHistory) {
      _emit(const ChartNeedsHistory());
    }
    if (motion.moving) {
      invalidate();
    }
  }

  /// Shows another timeframe, such as `5m`, with `bars` of its own. It keeps the settings and what
  /// the reader drew and set; compared symbols go with the old timeframe. False, with nothing
  /// changed, for a text that is no timeframe.
  bool setTimeframe(String timeframe, {Float64List? bars, bool lastForming = true}) {
    final ms = timeframeMs(timeframe);
    if (ms == null) {
      return false;
    }
    final state = engine.saveState();
    if (!engine.configure(timeframe, ms)) {
      return false;
    }
    _timeframe = timeframe;
    for (final set in [..._kept.values]) {
      set();
    }
    load(bars ?? Float64List(0), lastForming: lastForming);
    engine.restoreState(state);
    invalidate();
    return true;
  }

  /// Sets the size when it changed.
  void resize(ui.Size size) {
    if (size == _size) {
      return;
    }
    _size = size;
    engine.resize(size.width, size.height);
    invalidate();
  }

  /// Replaces the bars, oldest first, as [packBars] gives them.
  void load(Float64List bars, {bool lastForming = true}) {
    // The newest ones first; what one call cannot take goes in front of them
    var from = math.max(0, bars.length - maxBarsPerCall * barFields);
    engine.load(Float64List.sublistView(bars, from), lastForming: lastForming);
    while (from > 0) {
      final end = from;
      from = math.max(0, end - maxBarsPerCall * barFields);
      engine.prepend(Float64List.sublistView(bars, from, end));
    }
    _keepPrice(bars);
    invalidate();
  }

  void _keepPrice(Float64List bars) =>
      _price = bars.length < barFields ? null : bars[bars.length - 2];

  /// Replaces the newest bars with a fresh copy, keeping the view, as after a lost connection;
  /// false when it does not reach back to the bars held, so the caller loads instead.
  bool catchUp(Float64List bars, {bool lastForming = true}) {
    final newest = math.max(0, bars.length - maxBarsPerCall * barFields);
    final caught = engine.catchUp(Float64List.sublistView(bars, newest), lastForming: lastForming);
    if (caught) {
      _keepPrice(bars);
      invalidate();
    }
    return caught;
  }

  /// The newest bar again or the next one, for a feed that sends bars; false when bars are missing
  /// before it, so the caller loads instead.
  bool update(ChartBar bar, {bool lastForming = true}) {
    final packed = packBars([bar]);
    if (catchUp(packed, lastForming: lastForming)) {
      return true;
    }
    // Its first trade opens the bar, which then is there to be replaced
    tick(bar.time, bar.open);
    return catchUp(packed, lastForming: lastForming);
  }

  /// Adds older bars in front, as after [ChartNeedsHistory]; returns how many were new.
  int prepend(Float64List bars) {
    final from = math.max(0, bars.length - maxBarsPerCall * barFields);
    final added = engine.prepend(Float64List.sublistView(bars, from));
    invalidate();
    return added;
  }

  /// A trade from the market stream; what it fires reaches [events]. True when it opened a bar, so
  /// the one before it closed.
  bool tick(DateTime at, double price, [double volume = 0]) {
    final flags = engine.tick(at.millisecondsSinceEpoch, price, volume);
    _price = price;
    _apply(flags);
    return flags.barOpened;
  }

  /// How many trades the newest bar holds, on a chart whose bars count them.
  void setTrades(int trades) => engine.setTrades(trades);

  /// What the price pane shows and where; null before bars load.
  ChartViewport? get viewport {
    final v = engine.view();
    return v == null || v.take(4).any((n) => n.isNaN)
        ? null
        : ChartViewport(
            from: v[0],
            to: v[1],
            top: v[2],
            bottom: v[3],
            pane: ui.Rect.fromLTWH(v[4], v[5], v[6], v[7]),
          );
  }

  /// What a screen reader is told.
  ChartSummary get summary {
    final prices = screenPrices;
    return ChartSummary(
      timeframe: _timeframe,
      price: _price,
      low: prices?.$1,
      high: prices?.$2,
      viewport: viewport,
    );
  }

  /// A pointer event with its time stamp, which gives a flick its speed.
  void pointer(ChartPointerKind kind, int id, ChartDevice device, ui.Offset at, {Duration? time}) {
    _apply(engine.pointer(kind, id, device, at.dx, at.dy, atMs: _millis(time)));
    if (device == ChartDevice.mouse && !_disposed) {
      cursor.value = engine.cursor();
    }
  }

  /// A wheel or trackpad scroll with its time stamp; scrolls close in time keep one direction.
  void wheel(ui.Offset delta, ui.Offset at, {Duration? time}) =>
      _apply(engine.wheel(delta.dx, delta.dy, at.dx, at.dy, atMs: _millis(time)));

  /// A trackpad pinch that scales by `factor` about a point.
  void pinch(double factor, ui.Offset at) => _apply(engine.pinch(factor, at.dx, at.dy));

  /// Whether the press in progress holds something to move or place rather than the view.
  bool get holding => engine.holding();

  /// A key press; true when the chart used it.
  bool key(KeyEvent event) {
    final code = physicalCode(event.physicalKey);
    if (code == null) {
      return false;
    }
    final keys = HardwareKeyboard.instance;
    final mods =
        (keys.isAltPressed ? 1 : 0) |
        (keys.isControlPressed ? 2 : 0) |
        (keys.isMetaPressed ? 4 : 0) |
        (keys.isShiftPressed ? 8 : 0);
    final flags = engine.key(code, mods, repeat: event is KeyRepeatEvent);
    _apply(flags);
    return flags.bits != 0;
  }

  /// Presses a key by its DOM code (`Delete`, `Escape`) for a button that stands in for one;
  /// true when the chart used it.
  bool pressKey(String code) {
    final flags = engine.key(code, 0);
    _apply(flags);
    return flags.bits != 0;
  }

  /// Shows the newest bars again.
  void resetView() {
    engine.resetView();
    invalidate();
  }

  /// Takes back the last change; false when there is none.
  bool undo() => _history(engine.undo());

  /// Makes the last undone change again; false when there is none.
  bool redo() => _history(engine.redo());

  bool _history(bool changed) {
    if (changed) {
      invalidate();
      _deliverEvents();
      _emit(const ChartStateChanged());
    }
    return changed;
  }

  /// What the reader changed, to store as JSON: drawings, indicators, alerts, pane heights, the
  /// volume profile, session shading and pattern settings. Settings, orders, shapes and compared
  /// symbols are the app's own to keep.
  Map<String, Object?> saveState() => jsonDecode(engine.saveState()) as Map<String, Object?>;

  /// Puts back a saved state, once the bars are loaded; false when it does not read.
  Future<bool> restoreState(Map<String, Object?> state) async {
    if (has(ChartPlugin.indicators)) {
      await engine.prepareIndicators();
    }
    return !_disposed && _changed(engine.restoreState(jsonEncode(state)));
  }

  @override
  bool _changed(bool changed) {
    if (changed) {
      invalidate();
    }
    return changed;
  }

  /// The stored height share of the pane of indicator `id`, or null for the default.
  double? paneShare(String id) => engine.paneShare(id);

  /// Sets the height share of the pane of indicator `id`, or null for the default.
  void setPaneShare(String id, double? share) {
    engine.setPaneShare(id, share);
    invalidate();
  }

  /// Whether the time left in the newest bar shows, counted by the clock of the device.
  bool get countdown => _countdown;
  set countdown(bool on) {
    _countdown = on;
    _tellTime();
    if (!on) {
      setNow(null);
    }
  }

  // Once a second, on the second, and only while it can be seen
  void _tellTime() {
    _clock?.cancel();
    _clock = null;
    if (!_countdown || !_shown || _disposed) {
      return;
    }
    final now = DateTime.now();
    setNow(now);
    _clock = Timer(Duration(milliseconds: 1000 - now.millisecond), _tellTime);
  }

  /// Passes a clock of the app's own to the bar-close countdown, or null to hide it; renders only
  /// when the shown text changed, so a caller may pass every frame.
  void setNow(DateTime? now) => _changed(engine.setNow(now?.millisecondsSinceEpoch));

  /// The chart as a picture of its size on screen, in device pixels.
  Future<ui.Image> image() {
    final recorder = ui.PictureRecorder();
    final canvas = ui.Canvas(recorder)..scale(devicePixelRatio);
    final atlas = atlasImage;
    if (atlas != null && _scenes.ready) {
      drawScenes(canvas, _scenes, atlasPaint(atlas), devicePixelRatio);
    } else if (layered) {
      final text = ChartTextCache(fontFamily);
      final l = _layers;
      replayFrame(canvas, l.base, text, to: l.baseSplit);
      replayFrame(canvas, l.live, text, to: l.liveSplit);
      replayFrame(canvas, l.base, text, from: l.baseSplit);
      replayFrame(canvas, l.live, text, from: l.liveSplit);
    } else {
      replayFrame(canvas, _frame, ChartTextCache(fontFamily));
    }
    final picture = recorder.endRecording();
    final size = _size * devicePixelRatio;
    return picture
        .toImage(math.max(1, size.width.ceil()), math.max(1, size.height.ceil()))
        .whenComplete(picture.dispose);
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    if (_scheduled) {
      SchedulerBinding.instance.cancelFrameCallbackWithId(_frameId);
    }
    _clock?.cancel();
    _disposeScenes();
    unawaited(_events.close());
    cursor.dispose();
    engine.dispose();
    super.dispose();
  }
}

double _millis(Duration? time) => time == null ? double.nan : time.inMicroseconds / 1000;
