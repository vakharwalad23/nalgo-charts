@DefaultAsset('package:nalgo_charts/src/engine_ffi.dart')
library;

import 'dart:convert';
import 'dart:ffi';
import 'dart:typed_data';

import 'engine.dart';
import 'events.dart';
import 'frame_buffers.dart';
import 'scene_buffers.dart';

part 'engine_ffi_host.dart';
part 'engine_ffi_layers.dart';
part 'engine_ffi_look.dart';
part 'engine_ffi_patterns.dart';
part 'engine_ffi_scenes.dart';
part 'engine_ffi_surface.dart';

final class _Host extends Opaque {}

@Native<Pointer<_Host> Function()>(symbol: 'nalgo_chart_new')
external Pointer<_Host> _new();

@Native<Void Function(Pointer<_Host>)>(symbol: 'nalgo_chart_free')
external void _free(Pointer<_Host> h);

@Native<Pointer<Double> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_numbers',
  isLeaf: true,
)
external Pointer<Double> _numberInput(Pointer<_Host> h, int n);

@Native<Pointer<Uint8> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_text_input',
  isLeaf: true,
)
external Pointer<Uint8> _textInput(Pointer<_Host> h, int n);

@Native<Uint32 Function(Pointer<_Host>, Double, Uint32)>(symbol: 'nalgo_chart_configure')
external int _configure(Pointer<_Host> h, double periodMs, int tfLen);

@Native<
  Void Function(Pointer<_Host>, Uint32, Uint32, Uint32, Uint32, Uint32, Uint32, Uint32, Uint32)
>(symbol: 'nalgo_chart_theme')
external void _theme(
  Pointer<_Host> h,
  int bg,
  int grid,
  int text,
  int muted,
  int up,
  int down,
  int accent,
  int line,
);

@Native<Void Function(Pointer<_Host>, Double, Double)>(symbol: 'nalgo_chart_resize', isLeaf: true)
external void _resize(Pointer<_Host> h, double width, double height);

@Native<Void Function(Pointer<_Host>, Uint32, Uint32)>(symbol: 'nalgo_chart_load')
external void _load(Pointer<_Host> h, int count, int lastForming);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Uint32)>(symbol: 'nalgo_chart_catch_up')
external int _catchUp(Pointer<_Host> h, int count, int lastForming);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_prepend')
external int _prepend(Pointer<_Host> h, int count);

@Native<Uint32 Function(Pointer<_Host>, Double, Double, Double)>(
  symbol: 'nalgo_chart_tick',
  isLeaf: true,
)
external int _tick(Pointer<_Host> h, double atMs, double price, double volume);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Uint32, Uint32)>(symbol: 'nalgo_chart_set_compare')
external int _setCompare(Pointer<_Host> h, int textLen, int count, int color);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_remove_compare')
external int _removeCompare(Pointer<_Host> h, int idLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Double, Double)>(
  symbol: 'nalgo_chart_compare_tick',
  isLeaf: true,
)
external int _compareTick(Pointer<_Host> h, int idLen, double atMs, double price);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Int32, Uint32, Double, Double, Double)>(
  symbol: 'nalgo_chart_pointer',
  isLeaf: true,
)
external int _pointer(
  Pointer<_Host> h,
  int kind,
  int id,
  int device,
  double x,
  double y,
  double atMs,
);

@Native<Uint32 Function(Pointer<_Host>, Double, Double, Double, Double, Double)>(
  symbol: 'nalgo_chart_wheel',
  isLeaf: true,
)
external int _wheel(Pointer<_Host> h, double dx, double dy, double x, double y, double atMs);
@Native<Uint32 Function(Pointer<_Host>, Double, Double, Double)>(
  symbol: 'nalgo_chart_pinch',
  isLeaf: true,
)
external int _pinch(Pointer<_Host> h, double factor, double x, double y);
@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_cursor', isLeaf: true)
external int _cursor(Pointer<_Host> h);
@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_holding', isLeaf: true)
external int _holding(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Uint32, Uint32)>(
  symbol: 'nalgo_chart_key',
  isLeaf: true,
)
external int _key(Pointer<_Host> h, int codeLen, int mods, int repeat);

@Native<Void Function(Pointer<_Host>)>(symbol: 'nalgo_chart_reset_view')
external void _resetView(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_render', isLeaf: true)
external int _render(Pointer<_Host> h);

@Native<Pointer<Uint32> Function(Pointer<_Host>)>(symbol: 'nalgo_chart_words', isLeaf: true)
external Pointer<Uint32> _words(Pointer<_Host> h);

@Native<Pointer<Uint8> Function(Pointer<_Host>)>(symbol: 'nalgo_chart_text', isLeaf: true)
external Pointer<Uint8> _frameText(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_text_len', isLeaf: true)
external int _textLen(Pointer<_Host> h);

@Native<Double Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_pane_share')
external double _paneShare(Pointer<_Host> h, int idLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Double)>(symbol: 'nalgo_chart_set_pane_share')
external int _setPaneShare(Pointer<_Host> h, int idLen, double share);

@Native<Uint32 Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_set_now', isLeaf: true)
external int _setNow(Pointer<_Host> h, double nowMs);

@Native<Void Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_set_smoothing', isLeaf: true)
external void _setSmoothing(Pointer<_Host> h, double ms);

@Native<Uint32 Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_advance', isLeaf: true)
external int _advance(Pointer<_Host> h, double nowMs);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_magnet')
external void _setMagnet(Pointer<_Host> h, int mode);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_undo')
external int _undo(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_redo')
external int _redo(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_copy_drawing')
external int _copyDrawing(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_paste_drawing')
external int _pasteDrawing(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_start_replay')
external int _startReplay(Pointer<_Host> h, double atMs);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_replay_step', isLeaf: true)
external int _replayStep(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_replay_back')
external int _replayBack(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_stop_replay')
external int _stopReplay(Pointer<_Host> h);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_replay_pick')
external void _setReplayPick(Pointer<_Host> h, int on);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_replay_shown', isLeaf: true)
external int _replayShown(Pointer<_Host> h);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_volume_profile')
external void _setVolumeProfile(Pointer<_Host> h, int rows);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_tool')
external int _setTool(Pointer<_Host> h, int nameLen);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_mesh')
external void _setMesh(Pointer<_Host> h, int on);

@Native<Pointer<Float> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_vertices',
  isLeaf: true,
)
external Pointer<Float> _vertices(Pointer<_Host> h, int which);

@Native<Pointer<Int32> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_vertex_colors',
  isLeaf: true,
)
external Pointer<Int32> _vertexColors(Pointer<_Host> h, int which);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_vertex_count', isLeaf: true)
external int _vertexCount(Pointer<_Host> h, int which);

@Native<Pointer<Uint16> Function(Pointer<_Host>, Uint32)>(
  symbol: 'nalgo_chart_vertex_indices',
  isLeaf: true,
)
external Pointer<Uint16> _vertexIndices(Pointer<_Host> h, int which);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_index_count', isLeaf: true)
external int _indexCount(Pointer<_Host> h, int which);

// The single frame among the engine's outputs (0 and 1 are the layered base and live part)
const int _singleFrame = 2;

/// Loads the engine; native libraries need no loading.
Future<ChartEngine Function()> loadChartEngine() async => _abi() == chartAbi
    ? FfiChartEngine.new
    : throw StateError('the chart library is of another version');

/// A chart in the native library.
final class FfiChartEngine
    with _FfiSurface, _FfiLook, _FfiLayers, _FfiScenes, _FfiPatterns, _FfiHost
    implements ChartEngine, Finalizable {
  /// A new chart.
  FfiChartEngine() : _h = _new() {
    if (_h != nullptr) {
      _finalizer.attach(this, _h.cast(), detach: this);
    }
    // Rectangles and thin lines come as one triangle list, drawn with drawVertices
    _setMesh(_h, 1);
  }

  // Frees the native chart of an engine dropped without dispose, so a lost controller cannot leak
  static final NativeFinalizer _finalizer = NativeFinalizer(
    Native.addressOf<NativeFunction<Void Function(Pointer<_Host>)>>(_free).cast(),
  );

  @override
  final Pointer<_Host> _h;
  bool _disposed = false;

  @override
  int _text(String value) {
    final bytes = utf8.encode(value);
    final p = _textInput(_h, bytes.length);
    if (p == nullptr) {
      return 0;
    }
    p.asTypedList(bytes.length).setAll(0, bytes);
    return bytes.length;
  }

  int _numbers(Float64List values) {
    final p = _numberInput(_h, values.length);
    if (p == nullptr) {
      return 0;
    }
    p.asTypedList(values.length).setAll(0, values);
    return values.length ~/ barFields;
  }

  @override
  bool configure(String timeframe, int periodMs) =>
      _configure(_h, periodMs.toDouble(), _text(timeframe)) == 1;

  @override
  void theme(List<int> colors) {
    if (colors.length != 8) {
      return;
    }
    _theme(
      _h,
      colors[0],
      colors[1],
      colors[2],
      colors[3],
      colors[4],
      colors[5],
      colors[6],
      colors[7],
    );
  }

  @override
  void resize(double width, double height) => _resize(_h, width, height);

  @override
  void load(Float64List bars, {required bool lastForming}) =>
      _load(_h, _numbers(bars), lastForming ? 1 : 0);

  @override
  bool catchUp(Float64List bars, {required bool lastForming}) =>
      _catchUp(_h, _numbers(bars), lastForming ? 1 : 0) != 0;

  @override
  int prepend(Float64List bars) => _prepend(_h, _numbers(bars));

  @override
  ChartFlags tick(int atMs, double price, double volume) =>
      ChartFlags(_tick(_h, atMs.toDouble(), price, volume));

  @override
  bool setCompare(String id, String label, int color, Float64List bars) {
    final count = _numbers(bars);
    return _setCompare(_h, _text('$id\t$label'), count, color) == 1;
  }

  @override
  bool removeCompare(String id) => _removeCompare(_h, _text(id)) == 1;

  @override
  bool compareTick(String id, int atMs, double price) =>
      _compareTick(_h, _text(id), atMs.toDouble(), price) == 1;

  @override
  ChartFlags pointer(
    ChartPointerKind kind,
    int id,
    ChartDevice device,
    double x,
    double y, {
    double atMs = double.nan,
  }) => ChartFlags(_pointer(_h, kind.code, id, device.code, x, y, atMs));

  @override
  ChartFlags wheel(double dx, double dy, double x, double y, {double atMs = double.nan}) =>
      ChartFlags(_wheel(_h, dx, dy, x, y, atMs));

  @override
  ChartFlags pinch(double factor, double x, double y) => ChartFlags(_pinch(_h, factor, x, y));

  @override
  ChartCursor cursor() => ChartCursor.of(_cursor(_h));

  @override
  bool holding() => _holding(_h) != 0;

  @override
  ChartFlags key(String code, int mods, {bool repeat = false}) =>
      ChartFlags(_key(_h, _text(code), mods, repeat ? 1 : 0));

  @override
  void resetView() => _resetView(_h);

  @override
  void magnet(ChartMagnet magnet) => _setMagnet(_h, magnet.code);

  @override
  bool undo() => _undo(_h) == 1;

  @override
  bool redo() => _redo(_h) == 1;

  @override
  bool copyDrawing() => _copyDrawing(_h) == 1;

  @override
  bool pasteDrawing() => _pasteDrawing(_h) == 1;

  @override
  bool startReplay(int atMs) => _startReplay(_h, atMs.toDouble()) == 1;

  @override
  bool replayStep() => _replayStep(_h) == 1;

  @override
  bool replayBack() => _replayBack(_h) == 1;

  @override
  bool stopReplay() => _stopReplay(_h) == 1;

  @override
  void replayPick(bool on) => _setReplayPick(_h, on ? 1 : 0);

  @override
  int replayShown() => _replayShown(_h);

  @override
  void volumeProfile(int rows) => _setVolumeProfile(_h, rows.clamp(0, 0xffffffff));

  @override
  bool setTool(String? name) => _setTool(_h, _text(name ?? '')) == 1;

  @override
  bool setNow(int? nowMs) => _setNow(_h, (nowMs ?? -1).toDouble()) == 1;

  @override
  void setSmoothing(double ms) => _setSmoothing(_h, ms);

  @override
  ChartMotion advance(double nowMs) => ChartMotion(_advance(_h, nowMs));

  @override
  double? paneShare(String id) {
    final share = _paneShare(_h, _text(id));
    return share.isNaN ? null : share;
  }

  @override
  void setPaneShare(String id, double? share) => _setPaneShare(_h, _text(id), share ?? double.nan);

  @override
  ChartFrame render() {
    final n = _render(_h);
    return _copy(_singleFrame, n, _words(_h), _frameText(_h), _textLen(_h));
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    _finalizer.detach(this);
    _free(_h);
  }
}
