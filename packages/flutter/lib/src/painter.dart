import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data' show Uint16List;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';

import 'engine.dart';

// Widest stroke drawn as quads in the shared vertex batch; wider ones need joins
const double _batchStrokeWidth = 1.5;
// Paragraphs kept between frames; axis labels repeat, so the cache stays small
const int _paragraphCacheSize = 512;

/// Laid-out labels kept between frames; axis labels repeat, so the cache stays small.
final class ChartTextCache {
  /// A cache of paragraphs set in `fontFamily`.
  ChartTextCache(this.fontFamily);

  /// Face for chart text.
  final String? fontFamily;

  final Map<(String, int, double), ui.Paragraph> _paragraphs = {};

  ui.Paragraph _paragraph(String text, int color, double size) {
    final key = (text, color, size);
    final cached = _paragraphs[key];
    if (cached != null) {
      return cached;
    }
    if (_paragraphs.length >= _paragraphCacheSize) {
      _paragraphs.clear();
    }
    final builder =
        ui.ParagraphBuilder(ui.ParagraphStyle(fontFamily: fontFamily, fontSize: size, maxLines: 1))
          ..pushStyle(
            ui.TextStyle(
              color: rgbaColor(color),
              fontFamily: fontFamily,
              fontSize: size,
              fontFeatures: const [ui.FontFeature.tabularFigures()],
            ),
          )
          ..addText(text);
    final p = builder.build()..layout(const ui.ParagraphConstraints(width: double.infinity));
    final fitted = p.maxIntrinsicWidth.ceilToDouble() + 1;
    p.layout(ui.ParagraphConstraints(width: fitted));
    _paragraphs[key] = p;
    return p;
  }
}

/// Replays the words `from` to `to` (the end when null) of `frame` on `canvas`.
void replayFrame(Canvas canvas, ChartFrame frame, ChartTextCache text, {int from = 0, int? to}) =>
    _Replay(text, canvas, frame).run(from, to ?? frame.words.length);

/// Replays a chart frame on a canvas. A tick repaints through `repaint` and never rebuilds
/// widgets; rectangles and thin solid lines go out as one `drawVertices` per run of them, taken
/// from the engine's triangles (op 7) or batched here when a frame carries none.
class ChartPainter extends CustomPainter {
  /// A painter that reads `frame` each time `repaint` fires.
  ChartPainter({required this.frame, required super.repaint, required this.fontFamily})
    : _text = ChartTextCache(fontFamily);

  /// The frame to draw.
  final ValueGetter<ChartFrame> frame;

  /// Face for chart text.
  final String? fontFamily;

  final ChartTextCache _text;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.clipRect(Offset.zero & size);
    replayFrame(canvas, frame(), _text);
  }

  @override
  bool shouldRepaint(ChartPainter oldDelegate) =>
      !identical(oldDelegate.frame, frame) || oldDelegate.fontFamily != fontFamily;
}

/// A color from the engine's `0xrrggbbaa` word.
Color rgbaColor(int word) =>
    Color.fromARGB(word & 0xff, (word >> 24) & 0xff, (word >> 16) & 0xff, (word >> 8) & 0xff);

int _argb(int rgba) => ((rgba & 0xff) << 24) | ((rgba >> 8) & 0x00ffffff);

final class _Replay {
  _Replay(this.owner, this.canvas, this.f);

  final ChartTextCache owner;
  final Canvas canvas;
  final ChartFrame f;
  // Batch scratch shared by every replay on the UI isolate; it only grows, so a frame that
  // batches its own quads allocates nothing once it reached its size
  static Float32List _positions = Float32List(1536);
  static Int32List _colors = Int32List(768);
  static int _used = 0;

  void _quad(
    double x0,
    double y0,
    double x1,
    double y1,
    double x2,
    double y2,
    double x3,
    double y3,
    int argb,
  ) {
    if (_used + 6 > _colors.length) {
      final size = _colors.length * 2;
      _positions = Float32List(size * 2)
        ..setAll(0, Float32List.sublistView(_positions, 0, _used * 2));
      _colors = Int32List(size)..setAll(0, Int32List.sublistView(_colors, 0, _used));
    }
    final p = _positions;
    final at = _used * 2;
    p[at] = x0;
    p[at + 1] = y0;
    p[at + 2] = x1;
    p[at + 3] = y1;
    p[at + 4] = x2;
    p[at + 5] = y2;
    p[at + 6] = x0;
    p[at + 7] = y0;
    p[at + 8] = x2;
    p[at + 9] = y2;
    p[at + 10] = x3;
    p[at + 11] = y3;
    _colors.fillRange(_used, _used + 6, argb);
    _used += 6;
  }

  void _flush() {
    if (_used == 0) {
      return;
    }
    final vertices = ui.Vertices.raw(
      ui.VertexMode.triangles,
      Float32List.sublistView(_positions, 0, _used * 2),
      colors: Int32List.sublistView(_colors, 0, _used),
    );
    canvas.drawVertices(vertices, BlendMode.dst, Paint());
    vertices.dispose();
    _used = 0;
  }

  void _thinLine(double ax, double ay, double bx, double by, double width, int argb) {
    final dx = bx - ax;
    final dy = by - ay;
    final lengthSquared = dx * dx + dy * dy;
    if (lengthSquared == 0) {
      return;
    }
    final inv = (width / 2) / math.sqrt(lengthSquared);
    final nx = -dy * inv;
    final ny = dx * inv;
    _quad(ax + nx, ay + ny, bx + nx, by + ny, bx - nx, by - ny, ax - nx, ay - ny, argb);
  }

  void run(int from, int to) {
    final w = f.words;
    final fl = f.floats;
    final end = math.min(to, w.length);
    var i = from;
    while (i < end) {
      switch (w[i]) {
        case 0:
          final x = fl[i + 1];
          final y = fl[i + 2];
          final r = x + fl[i + 3];
          final b = y + fl[i + 4];
          _quad(x, y, r, y, r, b, x, b, _argb(w[i + 5]));
          i += 6;
        case 1:
          final color = w[i + 1];
          final width = fl[i + 2];
          final dash = w[i + 3];
          final n = w[i + 4];
          final at = i + 5;
          if (dash == 0 && width <= _batchStrokeWidth) {
            final argb = _argb(color);
            for (var k = 0; k + 1 < n; k++) {
              final p = at + 2 * k;
              _thinLine(fl[p], fl[p + 1], fl[p + 2], fl[p + 3], width, argb);
            }
          } else {
            _flush();
            _stroke(at, n, color, width, dash);
          }
          i = at + 2 * n;
        case 2:
          _flush();
          final n = w[i + 2];
          final path = _path(i + 3, n)..close();
          canvas.drawPath(path, Paint()..color = rgbaColor(w[i + 1]));
          i += 3 + 2 * n;
        case 3:
          _flush();
          canvas.drawCircle(
            Offset(fl[i + 1], fl[i + 2]),
            fl[i + 3],
            Paint()..color = rgbaColor(w[i + 4]),
          );
          i += 5;
        case 4:
          _flush();
          _text(i);
          i += 9;
        case 5:
          _flush();
          canvas
            ..save()
            ..clipRect(Rect.fromLTWH(fl[i + 1], fl[i + 2], fl[i + 3], fl[i + 4]));
          i += 5;
        case 6:
          _flush();
          canvas.restore();
          i += 1;
        case 7:
          _flush();
          _vertices(w[i + 1], w[i + 2], w[i + 3], w[i + 4]);
          i += 5;
        default:
          // An unknown op means a frame from a newer engine; stop rather than misread the rest
          i = end;
      }
    }
    _flush();
  }

  // Draws one run of engine triangles: its vertices and the indices that name their corners
  void _vertices(int first, int count, int indexFirst, int indexCount) {
    final end = first + count;
    final indexEnd = indexFirst + indexCount;
    if (count == 0 ||
        indexCount == 0 ||
        end * 2 > f.vertices.length ||
        end > f.colors.length ||
        indexEnd > f.indices.length) {
      return;
    }
    final vertices = ui.Vertices.raw(
      ui.VertexMode.triangles,
      Float32List.sublistView(f.vertices, first * 2, end * 2),
      colors: Int32List.sublistView(f.colors, first, end),
      indices: Uint16List.sublistView(f.indices, indexFirst, indexEnd),
    );
    canvas.drawVertices(vertices, BlendMode.dst, Paint());
    vertices.dispose();
  }

  Path _path(int at, int n) {
    final path = Path();
    final fl = f.floats;
    for (var k = 0; k < n; k++) {
      final x = fl[at + 2 * k];
      final y = fl[at + 2 * k + 1];
      if (k == 0) {
        path.moveTo(x, y);
      } else {
        path.lineTo(x, y);
      }
    }
    return path;
  }

  void _stroke(int at, int n, int color, double width, int dash) {
    final paint = Paint()
      ..color = rgbaColor(color)
      ..strokeWidth = width
      ..style = PaintingStyle.stroke
      ..strokeJoin = StrokeJoin.round;
    if (dash == 0) {
      canvas.drawPath(_path(at, n), paint);
      return;
    }
    final pattern = dash == 1 ? const [6.0, 4.0] : const [2.0, 3.0];
    final fl = f.floats;
    final out = Path();
    var on = true;
    var phase = 0;
    var left = pattern[0];
    for (var k = 0; k + 1 < n; k++) {
      var ax = fl[at + 2 * k];
      var ay = fl[at + 2 * k + 1];
      final bx = fl[at + 2 * k + 2];
      final by = fl[at + 2 * k + 3];
      var seg = math.sqrt((bx - ax) * (bx - ax) + (by - ay) * (by - ay));
      while (seg > 0) {
        final step = seg < left ? seg : left;
        final t = step / seg;
        final cx = ax + (bx - ax) * t;
        final cy = ay + (by - ay) * t;
        if (on) {
          out
            ..moveTo(ax, ay)
            ..lineTo(cx, cy);
        }
        ax = cx;
        ay = cy;
        seg -= step;
        left -= step;
        if (left <= 0) {
          on = !on;
          phase = (phase + 1) % 2;
          left = pattern[phase];
        }
      }
    }
    canvas.drawPath(out, paint);
  }

  void _text(int i) {
    final w = f.words;
    final fl = f.floats;
    final off = w[i + 7];
    final len = w[i + 8];
    if (off + len > f.text.length) {
      return;
    }
    final text = utf8.decode(Uint8List.sublistView(f.text, off, off + len), allowMalformed: true);
    final p = owner._paragraph(text, w[i + 3], fl[i + 4]);
    final width = p.maxIntrinsicWidth;
    final x = switch (w[i + 5]) {
      1 => fl[i + 1] - width / 2,
      2 => fl[i + 1] - width,
      _ => fl[i + 1],
    };
    final y = switch (w[i + 6]) {
      0 => fl[i + 2],
      2 => fl[i + 2] - p.height,
      _ => fl[i + 2] - p.height / 2,
    };
    canvas.drawParagraph(p, Offset(x, y));
  }
}
