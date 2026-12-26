import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';

import 'engine.dart';
import 'kept_base.dart';
import 'layered_painter.dart';

/// What a [SceneChartPainter] draws: scenes with their atlas image when both are current,
/// else the layered frames.
final class SceneSource {
  /// A source over the controller's getters.
  const SceneSource({required this.scenes, required this.atlas});

  /// The latest scenes, base carried forward; not ready when the frame is layered.
  final ValueGetter<ChartScenes> scenes;

  /// The atlas image the scenes point into, or null while it is being made.
  final ValueGetter<ui.Image?> atlas;
}

/// Draws a scene's batches `from` to `to`: one vertex list per batch over the atlas, clipped to
/// the batch's rectangle, with no text layout on the host.
void drawScene(
  Canvas canvas,
  ChartScene scene,
  Paint atlasPaint,
  double devicePixelRatio, {
  int from = 0,
  int? to,
}) {
  final b = scene.batches;
  final end = to ?? scene.batchCount;
  for (var k = from; k < end; k++) {
    final o = k * sceneBatchWords;
    final first = b[o];
    final count = b[o + 1];
    final base = b[o + 2];
    final verts = b[o + 3];
    if (count == 0 || verts == 0) {
      continue;
    }
    // Vertices copies its lists into the engine, so views over the reused buffers are safe
    final v = ui.Vertices.raw(
      ui.VertexMode.triangles,
      Float32List.sublistView(scene.positions, base * 2, (base + verts) * 2),
      textureCoordinates: Float32List.sublistView(scene.uvs, base * 2, (base + verts) * 2),
      colors: Int32List.sublistView(scene.colors, base, base + verts),
      indices: Uint16List.sublistView(scene.indices, first, first + count),
    );
    final r = devicePixelRatio;
    canvas
      ..save()
      ..clipRect(Rect.fromLTWH(b[o + 4] / r, b[o + 5] / r, b[o + 6] / r, b[o + 7] / r))
      ..drawVertices(v, BlendMode.modulate, atlasPaint)
      ..restore();
    v.dispose();
  }
}

/// The paint that reads an atlas image texel by texel.
Paint atlasPaint(ui.Image atlas) => Paint()
  ..shader = ui.ImageShader(
    atlas,
    TileMode.clamp,
    TileMode.clamp,
    Float64List.fromList(const [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]),
    filterQuality: FilterQuality.none,
  );

/// Draws every part of the scenes in order: base, live, overlay, top and pointer.
void drawScenes(Canvas canvas, ChartScenes scenes, Paint paint, double devicePixelRatio) {
  final (base, live) = (scenes.base, scenes.live);
  drawScene(canvas, base, paint, devicePixelRatio, to: base.split);
  drawScene(canvas, live, paint, devicePixelRatio, to: live.split);
  drawScene(canvas, base, paint, devicePixelRatio, from: base.split);
  drawScene(canvas, live, paint, devicePixelRatio, from: live.split);
}

/// Draws scene frames: every mark is a textured triangle over one glyph atlas, a handful of
/// draw calls per frame. The base is kept as a GPU image once it holds still, as the layered
/// painter keeps it, and whenever scenes are not current the layered painter draws instead.
class SceneChartPainter extends CustomPainter {
  /// A painter that reads `source` (and `layers` as the fallback) each time `repaint` fires.
  SceneChartPainter({
    required this.source,
    required ValueGetter<ChartLayers> layers,
    required super.repaint,
    required String? fontFamily,
    required this.devicePixelRatio,
  }) : _base = KeptBase(devicePixelRatio),
       fallback = LayeredChartPainter(
         layers: layers,
         repaint: null,
         fontFamily: fontFamily,
         devicePixelRatio: devicePixelRatio,
       );

  /// The scenes and their atlas.
  final SceneSource source;

  /// Draws the frames that are not scenes.
  final LayeredChartPainter fallback;

  /// Device pixels per logical pixel the scenes were built for.
  final double devicePixelRatio;

  final KeptBase _base;
  ui.Image? _atlasSeen;
  Paint? _paint;
  ChartScenes? _seen;

  /// Frames drawn from scenes, for tests and the frame time overlay.
  int sceneFrames = 0;

  /// Base images made so far.
  int get imagesMade => _base.imagesMade;

  /// Whether the base is drawn from a kept GPU image right now.
  bool get baseOnGpu => _base.onGpu;

  @override
  void paint(Canvas canvas, Size size) {
    final s = source.scenes();
    final atlas = source.atlas();
    if (!s.ready || atlas == null) {
      fallback.paint(canvas, size);
      return;
    }
    if (!identical(atlas, _atlasSeen)) {
      _atlasSeen = atlas;
      _paint = atlasPaint(atlas);
    }
    final paint = _paint;
    if (paint == null) {
      return;
    }
    if (!identical(s, _seen)) {
      _seen = s;
      final base = s.base;
      _base.update(
        base,
        size,
        draw: (c) => drawScene(c, base, paint, devicePixelRatio, to: base.split),
        overlay: base.batchCount > base.split
            ? (c) => drawScene(c, base, paint, devicePixelRatio, from: base.split)
            : null,
      );
    }
    canvas.clipRect(Offset.zero & size);
    _base.paint(canvas);
    drawScene(canvas, s.live, paint, devicePixelRatio, to: s.live.split);
    _base.paintOverlay(canvas);
    drawScene(canvas, s.live, paint, devicePixelRatio, from: s.live.split);
    sceneFrames++;
  }

  /// Frees the kept base.
  void dispose() {
    _base.dispose();
    fallback.dispose();
    _seen = null;
  }

  @override
  bool shouldRepaint(SceneChartPainter oldDelegate) =>
      !identical(oldDelegate.source, source) || oldDelegate.devicePixelRatio != devicePixelRatio;
}
