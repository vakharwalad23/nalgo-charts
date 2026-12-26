import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';

// Largest side, in device pixels, kept as one GPU image; WebGL2 guarantees only 2048 and most
// GPUs take 4096, so a larger chart keeps its base as a recorded picture instead
const int _maxImageSide = 4096;

/// The part of a chart that changes only on a pan, zoom or new bar, kept between frames: a
/// recorded picture while it moves and a GPU image once it holds still for a frame, with the
/// overlay of drawings beside it.
final class KeptBase {
  /// An empty base for a screen of `devicePixelRatio`.
  KeptBase(this.devicePixelRatio);

  /// Device pixels per logical pixel, so the kept image is as sharp as the screen.
  final double devicePixelRatio;

  Object? _source;
  ui.Picture? _picture;
  ui.Image? _image;
  ui.Picture? _overlay;
  Size _size = Size.zero;

  /// Images made so far, for tests and the frame time overlay.
  int imagesMade = 0;

  /// Whether the base is drawn from a GPU image right now.
  bool get onGpu => _image != null;

  /// Takes the frame's base: records `draw` (and `overlay`, when the base has one) for a new
  /// `source` or `size`, and moves a base that held still into a GPU image.
  void update(
    Object source,
    Size size, {
    required void Function(Canvas) draw,
    void Function(Canvas)? overlay,
  }) {
    if (identical(source, _source) && size == _size) {
      _settle();
      return;
    }
    _drop();
    _source = source;
    _size = size;
    _picture = _record(draw);
    _overlay = overlay == null ? null : _record(overlay);
  }

  /// Draws the base.
  void paint(Canvas canvas) {
    final image = _image;
    final picture = _picture;
    if (image != null) {
      canvas.drawImageRect(
        image,
        Rect.fromLTWH(0, 0, image.width.toDouble(), image.height.toDouble()),
        // The image is a whole number of device pixels, which the chart's own size may not be
        Rect.fromLTWH(0, 0, image.width / devicePixelRatio, image.height / devicePixelRatio),
        Paint()..filterQuality = FilterQuality.none,
      );
    } else if (picture != null) {
      canvas.drawPicture(picture);
    }
  }

  /// Draws the overlay over what was drawn since the base.
  void paintOverlay(Canvas canvas) {
    final overlay = _overlay;
    if (overlay != null) {
      canvas.drawPicture(overlay);
    }
  }

  // Later frames composite one texture instead of replaying the base's calls
  void _settle() {
    final picture = _picture;
    if (picture == null || _image != null) {
      return;
    }
    final w = (_size.width * devicePixelRatio).ceil();
    final h = (_size.height * devicePixelRatio).ceil();
    if (w <= 0 || h <= 0 || w > _maxImageSide || h > _maxImageSide) {
      return;
    }
    final scaled = _record((c) {
      c
        ..scale(devicePixelRatio)
        ..drawPicture(picture);
    });
    _image = scaled.toImageSync(w, h);
    scaled.dispose();
    picture.dispose();
    _picture = null;
    imagesMade++;
  }

  ui.Picture _record(void Function(Canvas) draw) {
    final recorder = ui.PictureRecorder();
    draw(Canvas(recorder));
    return recorder.endRecording();
  }

  void _drop() {
    _picture?.dispose();
    _picture = null;
    _image?.dispose();
    _image = null;
    _overlay?.dispose();
    _overlay = null;
  }

  /// Frees the kept pictures and image.
  void dispose() {
    _drop();
    _source = null;
  }
}
