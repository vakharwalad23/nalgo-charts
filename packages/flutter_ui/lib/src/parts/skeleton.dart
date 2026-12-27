import 'dart:async';

import 'package:flutter/widgets.dart';

import '../data.dart';
import 'scope.dart';

// Candles as open, close, high and low from the top, 0 to 1
const List<(double, double, double, double)> _candles = [
  (0.62, 0.55, 0.5, 0.68),
  (0.55, 0.6, 0.52, 0.66),
  (0.6, 0.48, 0.42, 0.63),
  (0.48, 0.44, 0.38, 0.52),
  (0.44, 0.52, 0.41, 0.57),
  (0.52, 0.58, 0.49, 0.64),
  (0.58, 0.5, 0.45, 0.61),
  (0.5, 0.38, 0.33, 0.53),
  (0.38, 0.34, 0.27, 0.42),
  (0.34, 0.41, 0.3, 0.46),
  (0.41, 0.36, 0.31, 0.45),
  (0.36, 0.26, 0.2, 0.39),
];

/// Candles, or rows of a list, in the tone of what is still loading. A light passes over them
/// unless the reader asked for less motion.
class ChartSkeleton extends StatefulWidget {
  /// A skeleton.
  const ChartSkeleton({super.key, this.rows = false});

  /// Whether rows are on their way instead of candles.
  final bool rows;

  @override
  State<ChartSkeleton> createState() => _ChartSkeletonState();
}

class _ChartSkeletonState extends State<ChartSkeleton> with SingleTickerProviderStateMixin {
  late final AnimationController _light = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (still(context)) {
      _light.stop();
    } else if (!_light.isAnimating) {
      // It rests after a minute, so a chart that never loads stops painting
      unawaited(_light.repeat(count: 40));
    }
  }

  @override
  void dispose() {
    _light.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    return Semantics(
      label: ui.words('chart.loading'),
      child: RepaintBoundary(
        child: CustomPaint(
          size: Size.infinite,
          painter: _SkeletonPainter(_light, ui.colors.field, ui.colors.line, rows: widget.rows),
        ),
      ),
    );
  }
}

class _SkeletonPainter extends CustomPainter {
  _SkeletonPainter(this.light, this.tone, this.bright, {required this.rows})
    : super(repaint: light);

  final Animation<double> light;
  final Color tone;
  final Color bright;
  final bool rows;

  @override
  void paint(Canvas canvas, Size size) {
    final at = light.value * 2 - 0.5;
    final paint = Paint()
      ..shader = LinearGradient(
        colors: [tone, bright, tone],
        stops: [(at - 0.25).clamp(0, 1), at.clamp(0, 1), (at + 0.25).clamp(0, 1)],
      ).createShader(Offset.zero & size);
    void block(Rect rect) => canvas.drawRRect(
      RRect.fromRectAndRadius(rect, const Radius.circular(ChartSpace.xxs)),
      paint,
    );
    if (rows) {
      for (var y = 0.0; y + 32 <= size.height; y += 40) {
        block(Rect.fromLTWH(0, y, size.width, 32));
      }
      return;
    }
    final count = (size.width / 18).floor().clamp(_candles.length, 120);
    final step = size.width / count;
    for (var i = 0; i < count; i++) {
      final (open, close, high, low) = _candles[i % _candles.length];
      final x = step * (i + 0.5);
      final (top, foot) = open < close ? (open, close) : (close, open);
      block(Rect.fromLTRB(x - 1, high * size.height, x + 1, low * size.height));
      block(Rect.fromLTRB(x - step * 0.3, top * size.height, x + step * 0.3, foot * size.height));
      final volume = (low - high) * size.height * 0.5;
      block(Rect.fromLTRB(x - step * 0.3, size.height - volume, x + step * 0.3, size.height));
    }
  }

  @override
  bool shouldRepaint(_SkeletonPainter old) => old.tone != tone || old.bright != bright;
}
