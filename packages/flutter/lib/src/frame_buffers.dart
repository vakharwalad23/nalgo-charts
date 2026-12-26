import 'dart:typed_data';

import 'engine.dart';

/// Grow-only Dart copies of one engine output, so a frame at 120 Hz allocates nothing once the
/// buffers reach their size. A frame handed out is a view that the next copy of the same output
/// overwrites, which holds because each output is drawn or recorded before it is copied again.
final class FrameSlot {
  Uint32List _words = Uint32List(0);
  Uint8List _text = Uint8List(0);
  Float32List _vertices = Float32List(0);
  Int32List _colors = Int32List(0);
  Uint16List _indices = Uint16List(0);

  static int _grown(int have, int need) => have >= need ? have : (need * 3) ~/ 2 + 64;

  /// Words, text bytes and, when `vertexCount` is not zero, the triangle arrays, each filled by
  /// its writer into a buffer of at least the asked length.
  ChartFrame copy({
    required int words,
    required void Function(Uint32List into) writeWords,
    required int text,
    required void Function(Uint8List into) writeText,
    int vertexCount = 0,
    int indexCount = 0,
    void Function(Float32List vertices, Int32List colors, Uint16List indices)? writeMesh,
  }) {
    if (_words.length < words) {
      _words = Uint32List(_grown(_words.length, words));
    }
    final w = Uint32List.sublistView(_words, 0, words);
    writeWords(w);
    if (_text.length < text) {
      _text = Uint8List(_grown(_text.length, text));
    }
    final t = Uint8List.sublistView(_text, 0, text);
    if (text > 0) {
      writeText(t);
    }
    if (vertexCount == 0 || indexCount == 0 || writeMesh == null) {
      return ChartFrame(w, t);
    }
    if (_colors.length < vertexCount) {
      final size = _grown(_colors.length, vertexCount);
      _colors = Int32List(size);
      _vertices = Float32List(size * 2);
    }
    if (_indices.length < indexCount) {
      _indices = Uint16List(_grown(_indices.length, indexCount));
    }
    final v = Float32List.sublistView(_vertices, 0, vertexCount * 2);
    final c = Int32List.sublistView(_colors, 0, vertexCount);
    final i = Uint16List.sublistView(_indices, 0, indexCount);
    writeMesh(v, c, i);
    return ChartFrame(w, t, vertices: v, colors: c, indices: i);
  }
}
