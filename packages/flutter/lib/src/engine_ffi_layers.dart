part of 'engine_ffi.dart';

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_render_layers', isLeaf: true)
external int _renderLayers(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_layer_split', isLeaf: true)
external int _layerSplit(Pointer<_Host> h, int layer);

@Native<Pointer<Uint32> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_layer_words',
  isLeaf: true,
)
external Pointer<Uint32> _layerWords(Pointer<_Host> h, int layer);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_layer_word_count',
  isLeaf: true,
)
external int _layerWordCount(Pointer<_Host> h, int layer);

@Native<Pointer<Uint8> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_layer_text',
  isLeaf: true,
)
external Pointer<Uint8> _layerText(Pointer<_Host> h, int layer);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_layer_text_len', isLeaf: true)
external int _layerTextLen(Pointer<_Host> h, int layer);

const int _baseLayer = 0;
const int _liveLayer = 1;

mixin _FfiLayers {
  Pointer<_Host> get _h;

  ChartLayers renderLayers() {
    final fresh = _renderLayers(_h) == 1;
    return ChartLayers(
      fresh: fresh,
      base: fresh ? _layer(_baseLayer) : ChartFrame.empty(),
      baseSplit: fresh ? _layerSplit(_h, _baseLayer) : 0,
      live: _layer(_liveLayer),
      liveSplit: _layerSplit(_h, _liveLayer),
    );
  }

  ChartFrame _layer(int layer) => _copy(
    layer,
    _layerWordCount(_h, layer),
    _layerWords(_h, layer),
    _layerText(_h, layer),
    _layerTextLen(_h, layer),
  );

  // One slot per output (0 base, 1 live, 2 single frame); the engine reuses its buffers on the
  // next render, so the painter reads Dart copies
  final List<FrameSlot> _slots = [FrameSlot(), FrameSlot(), FrameSlot()];

  ChartFrame _copy(int which, int n, Pointer<Uint32> words, Pointer<Uint8> text, int textLen) {
    if (n == 0 || words == nullptr) {
      return ChartFrame.empty();
    }
    final count = _vertexCount(_h, which);
    final positions = _vertices(_h, which);
    final colors = _vertexColors(_h, which);
    final indexCount = _indexCount(_h, which);
    final indices = _vertexIndices(_h, which);
    final meshed =
        count > 0 &&
        indexCount > 0 &&
        positions != nullptr &&
        colors != nullptr &&
        indices != nullptr;
    return _slots[which].copy(
      words: n,
      writeWords: (into) => into.setAll(0, words.asTypedList(n)),
      text: text == nullptr ? 0 : textLen,
      writeText: (into) => into.setAll(0, text.asTypedList(textLen)),
      vertexCount: meshed ? count : 0,
      indexCount: meshed ? indexCount : 0,
      writeMesh: (v, c, i) {
        v.setAll(0, positions.asTypedList(count * 2));
        c.setAll(0, colors.asTypedList(count));
        i.setAll(0, indices.asTypedList(indexCount));
      },
    );
  }
}
