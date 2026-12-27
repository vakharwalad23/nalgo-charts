part of 'engine_web.dart';

extension type _LayerExports(JSObject _) implements JSObject {
  @JS('nalgo_chart_render_layers')
  external int renderLayers(int h);
  @JS('nalgo_chart_layer_split')
  external int layerSplit(int h, int layer);
  @JS('nalgo_chart_layer_words')
  external int layerWords(int h, int layer);
  @JS('nalgo_chart_layer_word_count')
  external int layerWordCount(int h, int layer);
  @JS('nalgo_chart_layer_text')
  external int layerText(int h, int layer);
  @JS('nalgo_chart_layer_text_len')
  external int layerTextLen(int h, int layer);
}

const int _baseLayer = 0;
const int _liveLayer = 1;

mixin _WasmLayers {
  _Exports get _x;
  int get _h;
  ByteBuffer get _buffer;

  _LayerExports get _l => _LayerExports(_x);

  ChartLayers renderLayers() {
    final fresh = _l.renderLayers(_h) == 1;
    return ChartLayers(
      fresh: fresh,
      base: fresh ? _layer(_baseLayer) : ChartFrame.empty(),
      baseSplit: fresh ? _l.layerSplit(_h, _baseLayer) : 0,
      live: _layer(_liveLayer),
      liveSplit: _l.layerSplit(_h, _liveLayer),
    );
  }

  ChartFrame _layer(int layer) => _copy(
    layer,
    _l.layerWordCount(_h, layer),
    _l.layerWords(_h, layer),
    _l.layerText(_h, layer),
    _l.layerTextLen(_h, layer),
  );

  // One slot per output (0 base, 1 live, 2 single frame), each filled with one bulk copy per
  // array; reading through a view over wasm memory is slower
  final List<FrameSlot> _slots = [FrameSlot(), FrameSlot(), FrameSlot()];

  ChartFrame _copy(int which, int n, int at, int textAt, int textLen) {
    if (n == 0 || at == 0) {
      return ChartFrame.empty();
    }
    final count = _x.vertexCount(_h, which);
    final positionsAt = _x.vertices(_h, which);
    final colorsAt = _x.vertexColors(_h, which);
    final indexCount = _x.indexCount(_h, which);
    final indicesAt = _x.vertexIndices(_h, which);
    final meshed =
        count > 0 && indexCount > 0 && positionsAt != 0 && colorsAt != 0 && indicesAt != 0;
    final buffer = _buffer;
    return _slots[which].copy(
      words: n,
      writeWords: (into) => into.setAll(0, buffer.asUint32List(at, n)),
      text: textLen,
      writeText: (into) => into.setAll(0, buffer.asUint8List(textAt, textLen)),
      vertexCount: meshed ? count : 0,
      indexCount: meshed ? indexCount : 0,
      writeMesh: (v, c, i) {
        v.setAll(0, buffer.asFloat32List(positionsAt, count * 2));
        c.setAll(0, buffer.asInt32List(colorsAt, count));
        i.setAll(0, buffer.asUint16List(indicesAt, indexCount));
      },
    );
  }
}
