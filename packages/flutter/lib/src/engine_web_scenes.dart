part of 'engine_web.dart';

extension type _SceneExports(JSObject _) implements JSObject {
  @JS('nalgo_chart_render_scenes')
  external int renderScenes(int h, double scale);
  @JS('nalgo_chart_scene_vertex_count')
  external int vertexCount(int h, int which);
  @JS('nalgo_chart_scene_positions')
  external int positions(int h, int which);
  @JS('nalgo_chart_scene_uvs')
  external int uvs(int h, int which);
  @JS('nalgo_chart_scene_colors')
  external int colors(int h, int which);
  @JS('nalgo_chart_scene_index_count')
  external int indexCount(int h, int which);
  @JS('nalgo_chart_scene_indices')
  external int indices(int h, int which);
  @JS('nalgo_chart_scene_batch_count')
  external int batchCount(int h, int which);
  @JS('nalgo_chart_scene_batches')
  external int batches(int h, int which);
  @JS('nalgo_chart_scene_split')
  external int split(int h, int which);
  @JS('nalgo_chart_atlas_rgba')
  external int atlasRgba(int h);
  @JS('nalgo_chart_atlas_rows')
  external int atlasRows(int h);
}

const int _sceneReady = 1;
const int _sceneBase = 2;
const int _sceneAtlas = 4;
const int _sceneWords = 8;

mixin _WasmScenes {
  _Exports get _x;
  int get _h;
  ByteBuffer get _buffer;

  _SceneExports get _sc => _SceneExports(_x);

  final List<SceneSlot> _sceneSlots = [SceneSlot(), SceneSlot()];

  ChartScenes renderScenes(double scale) {
    final bits = _sc.renderScenes(_h, scale);
    if (bits & _sceneReady == 0) {
      return ChartScenes.unavailable();
    }
    final fresh = bits & _sceneBase != 0;
    Uint8List? atlas;
    var rows = 0;
    if (bits & _sceneAtlas != 0) {
      rows = _sc.atlasRows(_h);
      final at = _sc.atlasRgba(_h);
      if (rows > 0 && at != 0) {
        atlas = Uint8List.fromList(_buffer.asUint8List(at, rows * sceneAtlasSize * 4));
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

  // One bulk copy per array into Dart memory; the module's memory can grow and detach views
  ChartScene _scene(int which) {
    final s = _sc;
    final n = s.vertexCount(_h, which);
    final ni = s.indexCount(_h, which);
    final nb = s.batchCount(_h, which);
    final positions = s.positions(_h, which);
    final uvs = s.uvs(_h, which);
    final colors = s.colors(_h, which);
    final indices = s.indices(_h, which);
    final batches = s.batches(_h, which);
    if ([positions, uvs, colors, indices, batches].any((p) => p == 0)) {
      return ChartScene.empty();
    }
    final buffer = _buffer;
    return _sceneSlots[which].copy(
      vertices: n,
      indices: ni,
      batches: nb,
      split: s.split(_h, which),
      writeVertices: (p, u, c) {
        p.setAll(0, buffer.asFloat32List(positions, n * 2));
        u.setAll(0, buffer.asFloat32List(uvs, n * 2));
        c.setAll(0, buffer.asInt32List(colors, n));
      },
      writeIndices: (i) => i.setAll(0, buffer.asUint16List(indices, ni)),
      writeBatches: (b) => b.setAll(0, buffer.asUint32List(batches, nb * sceneBatchWords)),
    );
  }
}
