import 'package:flutter/widgets.dart';

import '../data.dart';

/// A small picture of a control.
class UiGlyph extends StatelessWidget {
  /// A picture in a color.
  const UiGlyph(this.glyph, this.color, {super.key, this.size = ChartSizes.icon});

  /// What to draw.
  final Glyph glyph;

  /// Its color.
  final Color color;

  /// Its side.
  final double size;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Center(
      widthFactor: 1,
      heightFactor: 1,
      child: CustomPaint(size: Size.square(size), painter: _GlyphPainter(glyph, color)),
    ),
  );
}

class _GlyphPainter extends CustomPainter {
  const _GlyphPainter(this.glyph, this.color);

  final Glyph glyph;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 18, size.height / 18);
    final stroke = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.4
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final fill = Paint()..color = color;
    final faint = Paint()..color = color.withValues(alpha: 0.3);
    for (final shape in glyph.wash) {
      canvas.drawPath(_through(shape)..close(), faint);
    }
    for (final line in glyph.lines) {
      canvas.drawPath(_through(line), stroke);
    }
    for (final box in glyph.boxes) {
      canvas.drawRect(_rect(box), stroke);
    }
    for (final oval in glyph.ovals) {
      canvas.drawOval(_rect(oval), stroke);
    }
    for (final box in glyph.fills) {
      canvas.drawRect(_rect(box), fill);
    }
    for (var i = 0; i + 1 < glyph.dots.length; i += 2) {
      canvas.drawCircle(Offset(glyph.dots[i], glyph.dots[i + 1]), 1.6, fill);
    }
  }

  Path _through(List<double> points) {
    final path = Path()..moveTo(points[0], points[1]);
    for (var i = 2; i + 1 < points.length; i += 2) {
      path.lineTo(points[i], points[i + 1]);
    }
    return path;
  }

  Rect _rect(List<double> sides) => Rect.fromLTRB(sides[0], sides[1], sides[2], sides[3]);

  @override
  bool shouldRepaint(_GlyphPainter old) => old.glyph != glyph || old.color != color;
}
