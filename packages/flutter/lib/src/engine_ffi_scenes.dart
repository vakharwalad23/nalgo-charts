part of 'engine_ffi.dart';

@Native<Uint32 Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_render_scenes', isLeaf: true)
external int _renderScenes(Pointer<_Host> h, double scale);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_vertex_count',
  isLeaf: true,
)
external int _sceneVertexCount(Pointer<_Host> h, int which);

@Native<Pointer<Float> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_positions',
  isLeaf: true,
)
external Pointer<Float> _scenePositions(Pointer<_Host> h, int which);

@Native<Pointer<Float> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_uvs',
  isLeaf: true,
)
external Pointer<Float> _sceneUvs(Pointer<_Host> h, int which);

@Native<Pointer<Int32> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_colors',
  isLeaf: true,
)
external Pointer<Int32> _sceneColors(Pointer<_Host> h, int which);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_index_count',
  isLeaf: true,
)
external int _sceneIndexCount(Pointer<_Host> h, int which);

@Native<Pointer<Uint16> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_indices',
  isLeaf: true,
)
external Pointer<Uint16> _sceneIndices(Pointer<_Host> h, int which);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_batch_count',
  isLeaf: true,
)
external int _sceneBatchCount(Pointer<_Host> h, int which);

@Native<Pointer<Uint32> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_scene_batches',
  isLeaf: true,
)
external Pointer<Uint32> _sceneBatches(Pointer<_Host> h, int which);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_scene_split', isLeaf: true)
external int _sceneSplit(Pointer<_Host> h, int which);

@Native<Pointer<Uint8> Function(Pointer<_Host>)>(symbol: 'nalgo_chart_atlas_rgba', isLeaf: true)
external Pointer<Uint8> _atlasRgba(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_atlas_rows', isLeaf: true)
external int _atlasRows(Pointer<_Host> h);

const int _sceneReady = 1;
const int _sceneBase = 2;
const int _sceneAtlas = 4;
const int _sceneWords = 8;

mixin _FfiScenes {
  Pointer<_Host> get _h;

  final List<SceneSlot> _sceneSlots = [SceneSlot(), SceneSlot()];

  ChartScenes renderScenes(double scale) {
    final bits = _renderScenes(_h, scale);
    if (bits & _sceneReady == 0) {
      return ChartScenes.unavailable();
    }
    final fresh = bits & _sceneBase != 0;
    Uint8List? atlas;
    var rows = 0;
    if (bits & _sceneAtlas != 0) {
      rows = _atlasRows(_h);
      final at = _atlasRgba(_h);
      if (rows > 0 && at != nullptr) {
        atlas = Uint8List.fromList(at.asTypedList(rows * sceneAtlasSize * 4));
      }
    }
    return ChartScenes(
      ready: true,
      fresh: fresh,
      base: fresh ? _scene(_baseLayer) : ChartScene.empty(),
      live: _scene(_liveLayer),
      atlas: atlas,
      atlasRows: atlas == null ? 0 : rows,
      wordsWanted: bits & _sceneWords != 0,
    );
  }

  ChartScene _scene(int which) {
    final n = _sceneVertexCount(_h, which);
    final ni = _sceneIndexCount(_h, which);
    final nb = _sceneBatchCount(_h, which);
    final positions = _scenePositions(_h, which);
    final uvs = _sceneUvs(_h, which);
    final colors = _sceneColors(_h, which);
    final indices = _sceneIndices(_h, which);
    final batches = _sceneBatches(_h, which);
    if ([positions, uvs, colors, indices, batches].any((p) => p == nullptr)) {
      return ChartScene.empty();
    }
    return _sceneSlots[which].copy(
      vertices: n,
      indices: ni,
      batches: nb,
      split: _sceneSplit(_h, which),
      writeVertices: (p, u, c) {
        p.setAll(0, positions.asTypedList(n * 2));
        u.setAll(0, uvs.asTypedList(n * 2));
        c.setAll(0, colors.asTypedList(n));
      },
      writeIndices: (i) => i.setAll(0, indices.asTypedList(ni)),
      writeBatches: (b) => b.setAll(0, batches.asTypedList(nb * sceneBatchWords)),
    );
  }
}
