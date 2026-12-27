import 'dart:typed_data';

import 'engine.dart';

int _grown(int have, int need) => have >= need ? have : (need * 3) ~/ 2 + 64;

/// Grow-only Dart copies of one scene frame, like `FrameSlot`: a scene handed out is a view
/// that the next copy of the same frame overwrites.
final class SceneSlot {
  Float32List _positions = Float32List(0);
  Float32List _uvs = Float32List(0);
  Int32List _colors = Int32List(0);
  Uint16List _indices = Uint16List(0);
  Uint32List _batches = Uint32List(0);

  /// Copies a scene of `vertices`, `indices` and `batches`, each array filled by its writer.
  ChartScene copy({
    required int vertices,
    required int indices,
    required int batches,
    required int split,
    required void Function(Float32List positions, Float32List uvs, Int32List colors) writeVertices,
    required void Function(Uint16List indices) writeIndices,
    required void Function(Uint32List batches) writeBatches,
  }) {
    if (vertices == 0 || indices == 0 || batches == 0) {
      return ChartScene.empty();
    }
    if (_colors.length < vertices) {
      final n = _grown(_colors.length, vertices);
      _colors = Int32List(n);
      _positions = Float32List(n * 2);
      _uvs = Float32List(n * 2);
    }
    if (_indices.length < indices) {
      _indices = Uint16List(_grown(_indices.length, indices));
    }
    final words = batches * sceneBatchWords;
    if (_batches.length < words) {
      _batches = Uint32List(_grown(_batches.length, words));
    }
    final p = Float32List.sublistView(_positions, 0, vertices * 2);
    final u = Float32List.sublistView(_uvs, 0, vertices * 2);
    final c = Int32List.sublistView(_colors, 0, vertices);
    final i = Uint16List.sublistView(_indices, 0, indices);
    final b = Uint32List.sublistView(_batches, 0, words);
    writeVertices(p, u, c);
    writeIndices(i);
    writeBatches(b);
    return ChartScene(positions: p, uvs: u, colors: c, indices: i, batches: b, split: split);
  }
}
