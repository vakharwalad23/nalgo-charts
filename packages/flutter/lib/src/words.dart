import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'engine.dart';

/// A word and its size in device pixels.
typedef WordKey = (String, double);

/// A word of no picture, for spaces and for one that cannot be drawn.
ChartWord blankWord([double advance = 0]) =>
    ChartWord(width: 0, height: 0, left: 0, top: 0, advance: advance, coverage: Uint8List(0));

// Words drawn into one image, few enough to stay within what a GPU takes
const int _wordsPerImage = 16;

/// Draws words with Flutter's text engine, for scripts the chart's own letters do not cover.
Future<Map<WordKey, ChartWord>> drawWords(List<WordKey> words, String? fontFamily) async {
  final out = <WordKey, ChartWord>{};
  for (var i = 0; i < words.length; i += _wordsPerImage) {
    final some = words.sublist(i, math.min(i + _wordsPerImage, words.length));
    await _drawInto(out, some, fontFamily);
  }
  return out;
}

Future<void> _drawInto(Map<WordKey, ChartWord> out, List<WordKey> words, String? family) async {
  final recorder = ui.PictureRecorder();
  final canvas = ui.Canvas(recorder);
  final placed = <({WordKey key, ui.Paragraph text, int top, int pad, int height})>[];
  var width = 1;
  var height = 0;
  for (final key in words) {
    final (text, px) = key;
    final builder = ui.ParagraphBuilder(ui.ParagraphStyle(fontFamily: family, fontSize: px))
      ..pushStyle(ui.TextStyle(color: const ui.Color(0xffffffff)))
      ..addText(text);
    final p = builder.build()..layout(const ui.ParagraphConstraints(width: double.infinity));
    // Letters may reach past the box the text engine gives them
    final pad = (px / 3).ceil();
    final tall = p.height.ceil() + 2 * pad;
    canvas.drawParagraph(p, ui.Offset(pad.toDouble(), (height + pad).toDouble()));
    placed.add((key: key, text: p, top: height, pad: pad, height: tall));
    width = math.max(width, p.maxIntrinsicWidth.ceil() + 2 * pad);
    height += tall;
  }
  final picture = recorder.endRecording();
  final image = await picture.toImage(width, height);
  final pixels = (await image.toByteData())?.buffer.asUint8List();
  for (final w in placed) {
    if (pixels != null) {
      final origin = (w.pad, w.pad + w.text.alphabeticBaseline.round());
      out[w.key] = _cut(pixels, width, w.top, w.height, origin, w.text.maxIntrinsicWidth);
    }
    w.text.dispose();
  }
  image.dispose();
  picture.dispose();
}

// The part of the image with ink in it, `origin` being where the word starts on its baseline
ChartWord _cut(Uint8List rgba, int width, int top, int height, (int, int) origin, double advance) {
  int alpha(int x, int y) => rgba[((top + y) * width + x) * 4 + 3];
  var (x0, x1, y0, y1) = (width, -1, height, -1);
  for (var y = 0; y < height; y++) {
    for (var x = 0; x < width; x++) {
      if (alpha(x, y) != 0) {
        x0 = math.min(x0, x);
        x1 = math.max(x1, x);
        y0 = math.min(y0, y);
        y1 = y;
      }
    }
  }
  if (x1 < 0) {
    return blankWord(advance);
  }
  final (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
  final coverage = Uint8List(w * h);
  for (var y = 0; y < h; y++) {
    for (var x = 0; x < w; x++) {
      coverage[y * w + x] = alpha(x0 + x, y0 + y);
    }
  }
  return ChartWord(
    width: w,
    height: h,
    left: x0 - origin.$1,
    top: y0 - origin.$2,
    advance: advance,
    coverage: coverage,
  );
}
