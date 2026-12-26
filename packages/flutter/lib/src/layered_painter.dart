import 'package:flutter/rendering.dart';

import 'engine.dart';
import 'kept_base.dart';
import 'painter.dart';

/// Draws layered frames. The base is kept on the GPU as an image once it holds still for a
/// frame (a pan or zoom redraws it every frame, so until then it stays a recorded picture), the
/// overlay of drawings is kept as a picture, and each frame only the live part, the top and the
/// pointer are replayed: base, live, overlay, then top, which stacks marks as a single frame does.
class LayeredChartPainter extends CustomPainter {
  /// A painter that reads `layers` each time `repaint` fires.
  LayeredChartPainter({
    required this.layers,
    required super.repaint,
    required this.fontFamily,
    required this.devicePixelRatio,
  }) : _text = ChartTextCache(fontFamily),
       _base = KeptBase(devicePixelRatio);

  /// The layers to draw.
  final ValueGetter<ChartLayers> layers;

  /// Face for chart text.
  final String? fontFamily;

  /// Device pixels per logical pixel, so the kept image is as sharp as the screen.
  final double devicePixelRatio;

  final ChartTextCache _text;
  ChartLayers? _seen;
  final KeptBase _base;

  /// Base images made so far, for tests and the frame time overlay.
  int get imagesMade => _base.imagesMade;

  /// Whether the base is drawn from a kept GPU image right now.
  bool get baseOnGpu => _base.onGpu;

  @override
  void paint(Canvas canvas, Size size) {
    final l = layers();
    if (!identical(l, _seen)) {
      _seen = l;
      // A new painter (a new pixel ratio or font) starts from the base the controller kept
      _base.update(
        l.base,
        size,
        draw: (c) => replayFrame(c, l.base, _text, to: l.baseSplit),
        overlay: l.base.words.length > l.baseSplit
            ? (c) => replayFrame(c, l.base, _text, from: l.baseSplit)
            : null,
      );
    }
    canvas.clipRect(Offset.zero & size);
    _base.paint(canvas);
    replayFrame(canvas, l.live, _text, to: l.liveSplit);
    _base.paintOverlay(canvas);
    replayFrame(canvas, l.live, _text, from: l.liveSplit);
  }

  /// Frees the kept base.
  void dispose() {
    _base.dispose();
    _seen = null;
  }

  @override
  bool shouldRepaint(LayeredChartPainter oldDelegate) =>
      !identical(oldDelegate.layers, layers) ||
      oldDelegate.fontFamily != fontFamily ||
      oldDelegate.devicePixelRatio != devicePixelRatio;
}
