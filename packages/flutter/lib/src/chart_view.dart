import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'controller.dart';
import 'engine.dart';
import 'layered_painter.dart';
import 'options.dart';
import 'painter.dart';
import 'scene_painter.dart';

/// A chart surface: sizes the engine, passes pointer, wheel and key input, and paints frames.
class ChartView extends StatefulWidget {
  /// A view over `controller`.
  const ChartView({
    super.key,
    required this.controller,
    required this.label,
    this.fontFamily,
    this.describe,
    this.onKey,
  });

  /// The chart.
  final ChartController controller;

  /// What the chart shows, for screen readers, such as `ACME`.
  final String label;

  /// Writes what a screen reader hears after the label, to translate it; English when null.
  final String Function(ChartSummary summary)? describe;

  /// Gets each key pressed on the chart before the chart does; true keeps it from the chart.
  final bool Function(KeyEvent event)? onKey;

  /// Face for text the engine's own letters cannot write; the system's when null.
  final String? fontFamily;

  @override
  State<ChartView> createState() => _ChartViewState();
}

ChartDevice _device(PointerDeviceKind kind) => switch (kind) {
  PointerDeviceKind.touch => ChartDevice.touch,
  PointerDeviceKind.stylus || PointerDeviceKind.invertedStylus => ChartDevice.pen,
  PointerDeviceKind.mouse ||
  PointerDeviceKind.trackpad ||
  PointerDeviceKind.unknown => ChartDevice.mouse,
};

/// How long a finger rests before the crosshair shows instead of a pan.
const Duration chartLongPress = Duration(milliseconds: 450);

/// The longest gap between two taps that reset the view.
const Duration chartDoubleTap = Duration(milliseconds: 300);

// How far a finger may drift and still count as resting or tapping, in logical pixels
const double _touchSlop = 8;

MouseCursor _mouseCursor(ChartCursor cursor) => switch (cursor) {
  ChartCursor.cross => SystemMouseCursors.precise,
  ChartCursor.rows => SystemMouseCursors.resizeUpDown,
  ChartCursor.move => SystemMouseCursors.move,
  ChartCursor.grabbing => SystemMouseCursors.grabbing,
  ChartCursor.press => SystemMouseCursors.click,
};

/// How far the fingers of a trackpad pinch in a browser spread, from the scale Flutter reports.
///
/// Browsers send 100 device pixels of wheel per e-fold of the spread and Flutter reads 200 as one,
/// so a pinch to twice the size arrives as 1.41. Only on a Mac does it first turn the event's CSS
/// pixels into device pixels, so elsewhere a dense screen weakens the pinch further.
@visibleForTesting
double browserPinch(double scale, double devicePixelRatio) => math
    .pow(scale, defaultTargetPlatform == TargetPlatform.macOS ? 2 : 2 * devicePixelRatio)
    .toDouble();

class _ChartViewState extends State<ChartView> {
  CustomPainter? _painter;
  // What a screen reader hears, written at most once a second and only while one listens
  final ValueNotifier<String> _spoken = ValueNotifier('');
  DateTime _spokenAt = DateTime.fromMillisecondsSinceEpoch(0);
  double _ratio = 1;
  final FocusNode _focus = FocusNode(debugLabel: 'chart');

  // One finger on the chart: where it went down, whether it moved past the slop, and whether it
  // now drives the crosshair; a second finger turns the gesture into a pinch and ends both
  int? _finger;
  Offset _fingerAt = Offset.zero;
  bool _fingerMoved = false;
  bool _crosshair = false;
  int _fingers = 0;
  Timer? _press;
  Duration? _lastTap;
  Offset _lastTapAt = Offset.zero;
  // Scale of the trackpad gesture at its last event, since each event carries the whole of it
  double _gestureScale = 1;

  CustomPainter _makePainter() {
    final c = widget.controller;
    if (c.layered && c.useScenes) {
      return SceneChartPainter(
        source: SceneSource(scenes: () => c.scenes, atlas: () => c.atlasImage),
        layers: () => c.layers,
        repaint: c,
        fontFamily: widget.fontFamily,
        devicePixelRatio: _ratio,
      );
    }
    if (c.layered) {
      return LayeredChartPainter(
        layers: () => c.layers,
        repaint: c,
        fontFamily: widget.fontFamily,
        devicePixelRatio: _ratio,
      );
    }
    return ChartPainter(frame: () => c.frame, repaint: c, fontFamily: widget.fontFamily);
  }

  void _speak() {
    final now = DateTime.now();
    if (!SemanticsBinding.instance.semanticsEnabled ||
        now.difference(_spokenAt) < const Duration(seconds: 1)) {
      return;
    }
    _spokenAt = now;
    final summary = widget.controller.summary;
    _spoken.value = widget.describe?.call(summary) ?? summary.english;
  }

  void _attach() => widget.controller
    ..devicePixelRatio = _ratio
    ..fontFamily = widget.fontFamily
    ..addListener(_speak);

  @override
  void initState() {
    super.initState();
    _attach();
  }

  void _dropPainter() {
    final old = _painter;
    if (old is LayeredChartPainter) {
      old.dispose();
    } else if (old is SceneChartPainter) {
      old.dispose();
    }
    _painter = null;
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    widget.controller.shown = TickerMode.valuesOf(context).enabled;
    final ratio = MediaQuery.maybeDevicePixelRatioOf(context) ?? 1;
    widget.controller.devicePixelRatio = ratio;
    if (ratio != _ratio) {
      _ratio = ratio;
      _dropPainter();
    }
  }

  @override
  void didUpdateWidget(ChartView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller || oldWidget.fontFamily != widget.fontFamily) {
      oldWidget.controller.removeListener(_speak);
      _attach();
      widget.controller.shown = TickerMode.valuesOf(context).enabled;
      _dropPainter();
    }
  }

  @override
  void dispose() {
    _press?.cancel();
    widget.controller.removeListener(_speak);
    _dropPainter();
    _focus.dispose();
    _spoken.dispose();
    super.dispose();
  }

  void _send(ChartPointerKind kind, PointerEvent e) => widget.controller.pointer(
    kind,
    e.pointer,
    _device(e.kind),
    e.localPosition,
    time: e.timeStamp,
  );

  // A resting finger hands the gesture to the crosshair: the engine's touch is cancelled and the
  // finger moves the crosshair as a hovering mouse does, so nothing pans while it reads prices.
  // A finger that rests on a line, a handle or a point being placed keeps hold of it
  void _startCrosshair() {
    final finger = _finger;
    if (finger == null || _fingerMoved || _fingers != 1 || widget.controller.holding) {
      return;
    }
    final c = widget.controller
      ..pointer(ChartPointerKind.cancel, finger, ChartDevice.touch, _fingerAt);
    _crosshair = true;
    c.pointer(ChartPointerKind.move, finger, ChartDevice.mouse, _fingerAt);
  }

  void _down(PointerDownEvent e) {
    _focus.requestFocus();
    if (e.kind != PointerDeviceKind.touch) {
      _send(ChartPointerKind.down, e);
      return;
    }
    _fingers++;
    if (_fingers > 1) {
      _press?.cancel();
      _finger = null;
      _send(ChartPointerKind.down, e);
      return;
    }
    _finger = e.pointer;
    _fingerAt = e.localPosition;
    _fingerMoved = false;
    _crosshair = false;
    _press?.cancel();
    _press = Timer(chartLongPress, _startCrosshair);
    _send(ChartPointerKind.down, e);
  }

  void _move(PointerMoveEvent e) {
    if (e.pointer == _finger && (e.localPosition - _fingerAt).distance > _touchSlop) {
      _fingerMoved = true;
      if (!_crosshair) {
        _press?.cancel();
      }
    }
    if (_crosshair && e.pointer == _finger) {
      widget.controller.pointer(
        ChartPointerKind.move,
        e.pointer,
        ChartDevice.mouse,
        e.localPosition,
      );
      return;
    }
    _send(ChartPointerKind.move, e);
  }

  void _up(PointerEvent e, ChartPointerKind kind) {
    if (e.kind != PointerDeviceKind.touch) {
      _send(kind, e);
      return;
    }
    _fingers = _fingers > 0 ? _fingers - 1 : 0;
    _press?.cancel();
    if (_crosshair && e.pointer == _finger) {
      _crosshair = false;
      _finger = null;
      widget.controller.pointer(
        ChartPointerKind.leave,
        e.pointer,
        ChartDevice.mouse,
        e.localPosition,
      );
      return;
    }
    final tap = e.pointer == _finger && !_fingerMoved && kind == ChartPointerKind.up;
    _finger = null;
    _send(kind, e);
    if (!tap) {
      return;
    }
    final last = _lastTap;
    if (last != null &&
        e.timeStamp - last <= chartDoubleTap &&
        (e.localPosition - _lastTapAt).distance <= _touchSlop * 2) {
      _lastTap = null;
      widget.controller.resetView();
    } else {
      _lastTap = e.timeStamp;
      _lastTapAt = e.localPosition;
    }
  }

  void _panZoom(PointerPanZoomUpdateEvent e) {
    if (e.panDelta != Offset.zero) {
      widget.controller.wheel(-e.panDelta, e.localPosition, time: e.timeStamp);
    }
    if (e.scale > 0 && e.scale != _gestureScale) {
      widget.controller.pinch(e.scale / _gestureScale, e.localPosition);
      _gestureScale = e.scale;
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    return ValueListenableBuilder(
      valueListenable: _spoken,
      builder: (context, spoken, child) => Semantics(
        label: widget.label,
        value: spoken,
        image: true,
        // A chart may be the whole app, with nothing around it that names a direction
        textDirection: Directionality.maybeOf(context) ?? TextDirection.ltr,
        child: child,
      ),
      child: Focus(
        focusNode: _focus,
        onKeyEvent: (_, event) {
          if (event is KeyUpEvent) {
            return KeyEventResult.ignored;
          }
          return (widget.onKey?.call(event) ?? false) || c.key(event)
              ? KeyEventResult.handled
              : KeyEventResult.ignored;
        },
        // A finger on the chart moves the chart, never a page that scrolls around it
        child: RawGestureDetector(
          gestures: {
            EagerGestureRecognizer: GestureRecognizerFactoryWithHandlers<EagerGestureRecognizer>(
              () => EagerGestureRecognizer(supportedDevices: const {PointerDeviceKind.touch}),
              (_) {},
            ),
          },
          child: Listener(
            onPointerDown: _down,
            onPointerMove: _move,
            onPointerHover: (e) => _send(ChartPointerKind.move, e),
            onPointerUp: (e) => _up(e, ChartPointerKind.up),
            onPointerCancel: (e) => _up(e, ChartPointerKind.cancel),
            onPointerSignal: (e) {
              if (e is PointerScrollEvent) {
                GestureBinding.instance.pointerSignalResolver.register(
                  e,
                  (_) => c.wheel(e.scrollDelta, e.localPosition, time: e.timeStamp),
                );
              } else if (e is PointerScaleEvent) {
                // A trackpad pinch in a browser
                GestureBinding.instance.pointerSignalResolver.register(
                  e,
                  (_) => c.pinch(browserPinch(e.scale, _ratio), e.localPosition),
                );
              }
            },
            onPointerPanZoomStart: (_) => _gestureScale = 1,
            onPointerPanZoomUpdate: _panZoom,
            child: ValueListenableBuilder<ChartCursor>(
              valueListenable: c.cursor,
              builder: (context, cursor, child) => MouseRegion(
                cursor: _mouseCursor(cursor),
                onExit: (e) => _send(ChartPointerKind.leave, e),
                child: child,
              ),
              child: LayoutBuilder(
                builder: (context, box) {
                  c.resize(box.biggest);
                  return RepaintBoundary(
                    child: CustomPaint(painter: _painter ??= _makePainter(), size: box.biggest),
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }
}
