import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';

import 'engine.dart';
import 'events.dart';
import 'patterns.dart';

part 'controller_look.dart';
part 'controller_patterns.dart';
part 'controller_scenes.dart';

/// Drives one chart: feeds it bars, ticks and input, and renders at most once per frame.
final class ChartController extends ChangeNotifier
    with _ControllerScenes, _ControllerLook, _ControllerPatterns {
  /// A controller over `engine`; it owns the engine and frees it on dispose.
  ChartController(
    this.engine, {
    this.layered = true,
    this.useScenes = true,
    this.onNeedHistory,
    this.onPanesResized,
    this.onReplayChanged,
    this.onEvents,
    this.onDrawingsChanged,
    this.smoothing = defaultSmoothingMs,
  }) {
    engine.setSmoothing(smoothing);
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

  /// Called when the view nears the oldest bar.
  final VoidCallback? onNeedHistory;

  /// Called when a divider drag changed pane heights; read them with [paneShare] to save them.
  final VoidCallback? onPanesResized;

  /// Called when a press in pick mode started replay.
  final VoidCallback? onReplayChanged;

  /// Called with the events that carry data (alerts, trade lines, click trades, drawing
  /// and pattern selection), oldest first, after the input or tick that raised them.
  final ValueChanged<List<ChartEngineEvent>>? onEvents;

  /// Called when an input added, moved or removed a drawing; read them with [drawings] to save.
  final VoidCallback? onDrawingsChanged;

  /// The cursor for where the mouse is and what it holds.
  final ValueNotifier<ChartCursor> cursor = ValueNotifier<ChartCursor>(ChartCursor.cross);

  ChartFrame _frame = ChartFrame.empty();
  ChartLayers _layers = ChartLayers.empty();
  bool _scheduled = false;
  bool _disposed = false;
  bool _shown = true;
  bool _stale = false;
  Size _size = Size.zero;

  /// The last rendered frame, when not [layered].
  ChartFrame get frame => _frame;

  /// The last rendered layers, when [layered]; the base is always the latest one drawn.
  ChartLayers get layers => _layers;

  /// Base layers drawn so far, for tests and the frame time overlay.
  int baseFrames = 0;

  /// Frames rendered so far, for tests and the frame time overlay.
  int frames = 0;

  @override
  void _apply(ChartFlags flags) {
    if (flags.needHistory) {
      onNeedHistory?.call();
    }
    if (flags.panesChanged) {
      onPanesResized?.call();
    }
    if (flags.replayChanged) {
      onReplayChanged?.call();
    }
    if (flags.drawingsChanged) {
      onDrawingsChanged?.call();
    }
    if (flags.event) {
      _deliverEvents();
    }
    if (flags.redraw) {
      invalidate();
    }
  }

  /// Whether the chart can be seen. A chart that cannot still takes ticks and bars but renders
  /// nothing until it shows again; the view sets it.
  bool get shown => _shown;
  set shown(bool value) {
    _shown = value;
    if (value && _stale) {
      invalidate();
    }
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
    SchedulerBinding.instance
      ..scheduleFrameCallback(_render)
      ..ensureVisualUpdate();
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
      onNeedHistory?.call();
    }
    if (motion.moving) {
      invalidate();
    }
  }

  /// Sets the timeframe; false when the engine cannot read it.
  bool configure(String timeframe, int periodMs) {
    final ok = engine.configure(timeframe, periodMs);
    invalidate();
    return ok;
  }

  /// Sets the size when it changed.
  void resize(Size size) {
    if (size == _size) {
      return;
    }
    _size = size;
    engine.resize(size.width, size.height);
    invalidate();
  }

  /// Replaces the bars.
  void load(Float64List bars, {bool lastForming = true}) {
    engine.load(bars, lastForming: lastForming);
    invalidate();
  }

  /// Replaces the newest bars with a fresh copy, keeping the view; false when it does not reach
  /// back to the bars held, so the caller loads instead.
  bool catchUp(Float64List bars, {bool lastForming = true}) {
    final caught = engine.catchUp(bars, lastForming: lastForming);
    invalidate();
    return caught;
  }

  /// Adds older bars.
  int prepend(Float64List bars) {
    final added = engine.prepend(bars);
    invalidate();
    return added;
  }

  /// Adds or replaces a compare series, colour `0xrrggbbaa`; false when refused.
  bool setCompare(String id, String label, int color, Float64List bars) {
    final stored = engine.setCompare(id, label, color, bars);
    invalidate();
    return stored;
  }

  /// Removes a compare series.
  void removeCompare(String id) {
    if (engine.removeCompare(id)) {
      invalidate();
    }
  }

  /// A trade on a compare series from the market stream.
  void compareTick(String id, DateTime at, double price) {
    if (engine.compareTick(id, at.millisecondsSinceEpoch, price)) {
      invalidate();
    }
  }

  /// A trade from the market stream; alerts it crosses, and a selected pattern a closed bar
  /// moved, reach [onEvents]. True when it opened a bar, so the one before it closed.
  bool tick(DateTime at, double price, double volume) {
    final flags = engine.tick(at.millisecondsSinceEpoch, price, volume);
    if (flags.redraw) {
      invalidate();
    }
    if (flags.event) {
      _deliverEvents();
    }
    return flags.barOpened;
  }

  @override
  void _deliverEvents() {
    final events = engine.takeEvents();
    if (events.isNotEmpty) {
      onEvents?.call(events);
    }
  }

  /// Adds or replaces an alert line at `price`, a decimal string; false when refused.
  bool setAlert(String id, String label, String price, {bool triggered = false}) =>
      _changed(engine.setAlert(id, label, price, triggered: triggered));

  /// Removes an alert line; false when there is none.
  bool removeAlert(String id) => _changed(engine.removeAlert(id));

  /// Null when indicators can compile now, else a future of when they can; see
  /// [ChartEngine.prepareIndicators].
  Future<void>? prepareIndicators() => engine.prepareIndicators();

  /// Adds or replaces an indicator from its script; the error when it does not compile.
  ChartIndicatorError? setIndicator(
    String id,
    String source, {
    Map<String, Object?> inputs = const {},
  }) {
    final error = engine.setIndicator(id, source, inputs: inputs);
    invalidate();
    return error;
  }

  /// Removes an indicator; false when there is none.
  bool removeIndicator(String id) => _changed(engine.removeIndicator(id));

  /// Shows or hides an indicator; false when there is none.
  bool indicatorVisible(String id, bool visible) => _changed(engine.indicatorVisible(id, visible));

  /// Sets the user's plot colors of an indicator, null keeping a plot's own; false when none.
  bool indicatorColors(String id, List<String?> colors) =>
      _changed(engine.indicatorColors(id, colors));

  /// Sets the trading sessions and the running session's open time.
  void sessions(List<(int, int)> sessions, {int? openMs}) {
    engine
      ..setSessions(sessions)
      ..sessionOpen(openMs);
    invalidate();
  }

  /// Sets the session bands; false when one is unreadable.
  bool setBands(List<ChartBand> bands) => _changed(engine.setBands(bands));

  /// Sets the tick size and price limits as decimal strings; false when unreadable.
  bool setTerms(String tickSize, {String? upperLimit, String? lowerLimit}) =>
      _changed(engine.setTerms(tickSize, upperLimit: upperLimit, lowerLimit: lowerLimit));

  /// Sets the trade lines from the client JSON array; false when unreadable.
  bool setLines(String linesJson) => _changed(engine.setLines(linesJson));

  /// Whether the stop loss and target of a group follow their entry.
  void followExits(bool on) => engine.followExits(on);

  /// Arms click trading on a side, null for off.
  void clickTrade(ChartSide? side) => engine.clickTrade(side);

  /// Shows or hides the volume bars.
  void showVolume(bool on) {
    engine.showVolume(on);
    invalidate();
  }

  /// Shows or hides the session bands.
  void showBands(bool on) {
    engine.showBands(on);
    invalidate();
  }

  /// Sets the drawings from their stored JSON array; returns how many were kept.
  int setDrawings(String drawingsJson) {
    final kept = engine.setDrawings(drawingsJson);
    invalidate();
    return kept;
  }

  /// Sets the trade marks: an arrow under the bar for a buy and over it for a sell.
  int setTradeMarks(String marksJson) {
    final kept = engine.setTradeMarks(marksJson);
    invalidate();
    return kept;
  }

  /// The drawings as their stored JSON array, to save after a drawings change.
  String drawings() => engine.drawings();

  /// A pointer event with its time stamp, which gives a flick its speed.
  void pointer(ChartPointerKind kind, int id, ChartDevice device, Offset at, {Duration? time}) {
    _apply(engine.pointer(kind, id, device, at.dx, at.dy, atMs: _millis(time)));
    if (device == ChartDevice.mouse) {
      cursor.value = engine.cursor();
    }
  }

  /// A wheel or trackpad scroll with its time stamp; scrolls close in time keep one direction.
  void wheel(Offset delta, Offset at, {Duration? time}) =>
      _apply(engine.wheel(delta.dx, delta.dy, at.dx, at.dy, atMs: _millis(time)));

  /// A trackpad pinch that scales by `factor` about a point.
  void pinch(double factor, Offset at) => _apply(engine.pinch(factor, at.dx, at.dy));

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

  /// Fits the latest bars again.
  void resetView() {
    engine.resetView();
    invalidate();
  }

  /// Sets the magnet for drawing points and the crosshair.
  void magnet(ChartMagnet magnet) {
    engine.magnet(magnet);
    invalidate();
  }

  /// Takes back the last drawing change; true when the drawings changed and need saving.
  bool undo() => _changed(engine.undo());

  /// Makes the last undone drawing change again; true when the drawings changed.
  bool redo() => _changed(engine.redo());

  /// Keeps a copy of the selected drawing; false when none is selected.
  bool copyDrawing() => _changed(engine.copyDrawing());

  /// Pastes the copied drawing 5 bars later and selects it; true when the drawings changed.
  bool pasteDrawing() => _changed(engine.pasteDrawing());

  /// Shows the next replay bar, for a step button or the host's play timer.
  bool replayStep() => _changed(engine.replayStep());

  /// Hides the newest replay bar.
  bool replayBack() => _changed(engine.replayBack());

  /// Ends replay.
  bool stopReplay() => _changed(engine.stopReplay());

  /// Turns replay pick mode on or off.
  void replayPick(bool on) {
    engine.replayPick(on);
    invalidate();
  }

  /// Bars shown while replaying, 0 when not replaying.
  int get replayShown => engine.replayShown();

  @override
  bool _changed(bool changed) {
    if (changed) {
      invalidate();
    }
    return changed;
  }

  /// Shows the visible range volume profile in `rows` rows (clamped to 4 to 200); 0 hides it.
  void volumeProfile(int rows) {
    engine.volumeProfile(rows);
    invalidate();
  }

  /// Picks the drawing tool by its stored name, or null to stop drawing; false when the name
  /// is unknown and drawing stopped.
  bool setTool(String? name) {
    final picked = engine.setTool(name);
    invalidate();
    return picked;
  }

  /// The stored height share of the pane of indicator `id`, or null for the default.
  double? paneShare(String id) => engine.paneShare(id);

  /// Restores a saved height share of the pane of indicator `id`, or null for the default.
  void setPaneShare(String id, double? share) {
    engine.setPaneShare(id, share);
    invalidate();
  }

  /// Passes the clock to the bar-close countdown, or null to hide it; renders only when the
  /// shown text changed, so a caller may pass every frame.
  void setNow(DateTime? now) {
    if (engine.setNow(now?.toUtc().millisecondsSinceEpoch)) {
      invalidate();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    _disposeScenes();
    cursor.dispose();
    engine.dispose();
    super.dispose();
  }
}

double _millis(Duration? time) => time == null ? double.nan : time.inMicroseconds / 1000;

/// The DOM `KeyboardEvent.code` of the keys the chart reads, so Option+R reads as R on a Mac.
String? physicalCode(PhysicalKeyboardKey key) {
  final letter = _letters[key];
  if (letter != null) {
    return letter;
  }
  if (key == PhysicalKeyboardKey.escape) {
    return 'Escape';
  }
  if (key == PhysicalKeyboardKey.delete) {
    return 'Delete';
  }
  if (key == PhysicalKeyboardKey.backspace) {
    return 'Backspace';
  }
  if (key == PhysicalKeyboardKey.enter || key == PhysicalKeyboardKey.numpadEnter) {
    return 'Enter';
  }
  if (key == PhysicalKeyboardKey.arrowLeft) {
    return 'ArrowLeft';
  }
  if (key == PhysicalKeyboardKey.arrowRight) {
    return 'ArrowRight';
  }
  if (key == PhysicalKeyboardKey.equal) {
    return 'Equal';
  }
  if (key == PhysicalKeyboardKey.minus) {
    return 'Minus';
  }
  if (key == PhysicalKeyboardKey.numpadAdd) {
    return 'NumpadAdd';
  }
  if (key == PhysicalKeyboardKey.numpadSubtract) {
    return 'NumpadSubtract';
  }
  return null;
}

// Letters the engine binds: R resets, A asks for an alert, Z and Y undo and redo, C and V copy
// and paste a drawing
final Map<PhysicalKeyboardKey, String> _letters = {
  PhysicalKeyboardKey.keyR: 'KeyR',
  PhysicalKeyboardKey.keyA: 'KeyA',
  PhysicalKeyboardKey.keyZ: 'KeyZ',
  PhysicalKeyboardKey.keyY: 'KeyY',
  PhysicalKeyboardKey.keyC: 'KeyC',
  PhysicalKeyboardKey.keyV: 'KeyV',
};
