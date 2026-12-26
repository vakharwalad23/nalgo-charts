import 'dart:convert';
import 'dart:js_interop';
import 'dart:typed_data';
import 'dart:ui_web' as ui_web;

import 'engine.dart';
import 'events.dart';
import 'frame_buffers.dart';
import 'scene_buffers.dart';

part 'engine_web_host.dart';
part 'engine_web_layers.dart';
part 'engine_web_look.dart';
part 'engine_web_patterns.dart';
part 'engine_web_scenes.dart';
part 'engine_web_surface.dart';

extension type _Exports(JSObject _) implements JSObject {
  external JSObject get memory;
  @JS('nalgo_chart_new')
  external int create();
  @JS('nalgo_chart_free')
  external void free(int h);
  @JS('nalgo_chart_numbers')
  external int numbers(int h, int n);
  @JS('nalgo_chart_text_input')
  external int textInput(int h, int n);
  @JS('nalgo_chart_configure')
  external int configure(int h, double periodMs, int tfLen);
  @JS('nalgo_chart_theme')
  external void theme(
    int h,
    int bg,
    int grid,
    int text,
    int muted,
    int up,
    int down,
    int accent,
    int line,
  );
  @JS('nalgo_chart_resize')
  external void resize(int h, double width, double height);
  @JS('nalgo_chart_load')
  external void load(int h, int count, int lastForming);
  @JS('nalgo_chart_catch_up')
  external int catchUp(int h, int count, int lastForming);
  @JS('nalgo_chart_prepend')
  external int prepend(int h, int count);
  @JS('nalgo_chart_tick')
  external int tick(int h, double atMs, double price, double volume);
  @JS('nalgo_chart_set_compare')
  external int setCompare(int h, int textLen, int count, int color);
  @JS('nalgo_chart_remove_compare')
  external int removeCompare(int h, int idLen);
  @JS('nalgo_chart_compare_tick')
  external int compareTick(int h, int idLen, double atMs, double price);
  @JS('nalgo_chart_pointer')
  external int pointer(int h, int kind, int id, int device, double x, double y, double atMs);
  @JS('nalgo_chart_wheel')
  external int wheel(int h, double dx, double dy, double x, double y, double atMs);
  @JS('nalgo_chart_pinch')
  external int pinch(int h, double factor, double x, double y);
  @JS('nalgo_chart_cursor')
  external int cursor(int h);
  @JS('nalgo_chart_holding')
  external int holding(int h);
  @JS('nalgo_chart_key')
  external int key(int h, int codeLen, int mods, int repeat);
  @JS('nalgo_chart_reset_view')
  external void resetView(int h);
  @JS('nalgo_chart_render')
  external int render(int h);
  @JS('nalgo_chart_words')
  external int words(int h);
  @JS('nalgo_chart_text')
  external int text(int h);
  @JS('nalgo_chart_text_len')
  external int textLen(int h);
  @JS('nalgo_chart_pane_share')
  external double paneShare(int h, int idLen);

  @JS('nalgo_chart_set_pane_share')
  external int setPaneShare(int h, int idLen, double share);

  @JS('nalgo_chart_set_now')
  external int setNow(int h, double nowMs);

  @JS('nalgo_chart_set_smoothing')
  external void setSmoothing(int h, double ms);

  @JS('nalgo_chart_advance')
  external int advance(int h, double nowMs);

  @JS('nalgo_chart_set_magnet')
  external void setMagnet(int h, int mode);

  @JS('nalgo_chart_undo')
  external int undo(int h);

  @JS('nalgo_chart_redo')
  external int redo(int h);

  @JS('nalgo_chart_copy_drawing')
  external int copyDrawing(int h);

  @JS('nalgo_chart_paste_drawing')
  external int pasteDrawing(int h);

  @JS('nalgo_chart_start_replay')
  external int startReplay(int h, double atMs);

  @JS('nalgo_chart_replay_step')
  external int replayStep(int h);

  @JS('nalgo_chart_replay_back')
  external int replayBack(int h);

  @JS('nalgo_chart_stop_replay')
  external int stopReplay(int h);

  @JS('nalgo_chart_set_replay_pick')
  external void setReplayPick(int h, int on);

  @JS('nalgo_chart_replay_shown')
  external int replayShown(int h);

  @JS('nalgo_chart_set_volume_profile')
  external void setVolumeProfile(int h, int rows);

  @JS('nalgo_chart_set_tool')
  external int setTool(int h, int nameLen);
  @JS('nalgo_chart_set_mesh')
  external void setMesh(int h, int on);
  @JS('nalgo_chart_vertices')
  external int vertices(int h, int which);
  @JS('nalgo_chart_vertex_colors')
  external int vertexColors(int h, int which);
  @JS('nalgo_chart_vertex_count')
  external int vertexCount(int h, int which);
  @JS('nalgo_chart_vertex_indices')
  external int vertexIndices(int h, int which);
  @JS('nalgo_chart_index_count')
  external int indexCount(int h, int which);
}

extension type _Memory(JSObject _) implements JSObject {
  external JSArrayBuffer get buffer;
}

// The page's chart module, from the package's `wasm` folder
extension type _Module(JSObject _) implements JSObject {
  external _Exports get exports;
  external bool get indicatorsReady;
  external JSPromise<JSAny?> loadIndicators();
  external JSObject check(String text, JSObject options);
}

extension type _Zones(JSObject _) implements JSObject {
  external JSFloat64Array zoneOffsets(String zone);
}

// What every chart of the page shares
typedef _Page = ({_Module module, _Zones zones});

extension type _Loader(JSObject _) implements JSObject {
  external JSPromise<_Module> loadChart();
}

_Page? _shared;
int _tries = 0;

// The single frame among the engine's outputs (0 and 1 are the layered base and live part)
const int _singleFrame = 2;

/// Loads the chart WebAssembly module once per page; every chart shares it. Its indicator module
/// follows in the background, so the first chart waits for neither its bytes nor its compile.
Future<ChartEngine Function()> loadChartEngine() async {
  var page = _shared;
  if (page == null) {
    // A browser may keep a failed import for its address, so a new try asks at another one
    final again = _tries == 0 ? '' : '?try=$_tries';
    _tries++;
    Future<JSObject> load(String name) {
      final file = ui_web.assetManager.getAssetUrl('packages/nalgo_charts/wasm/$name');
      return importModule(Uri.base.resolve('$file$again').toString().toJS).toDart;
    }

    final (chart, zones) = await (load('nalgo_chart.mjs'), load('zone.mjs')).wait;
    page = (module: await _Loader(chart).loadChart().toDart, zones: _Zones(zones));
    _shared = page;
    // A chart that needs indicators asks again and reports the failure itself
    page.module.loadIndicators().toDart.ignore();
  }
  final shared = page;
  return () => WasmChartEngine._(shared);
}

/// A chart in the shared WebAssembly module.
final class WasmChartEngine
    with _WasmSurface, _WasmLook, _WasmLayers, _WasmScenes, _WasmPatterns, _WasmHost
    implements ChartEngine {
  WasmChartEngine._(this._page) : _x = _page.module.exports, _h = _page.module.exports.create() {
    // Rectangles and thin lines come as one triangle list, drawn with drawVertices
    _x.setMesh(_h, 1);
  }

  @override
  final _Page _page;
  @override
  final _Exports _x;
  @override
  final int _h;
  bool _disposed = false;

  // The memory can grow on any call, which detaches old buffers, so it is read fresh each time
  @override
  ByteBuffer get _buffer => _Memory(_x.memory).buffer.toDart;

  @override
  int _text(String value) {
    final bytes = utf8.encode(value);
    final at = _x.textInput(_h, bytes.length);
    if (at == 0) {
      return 0;
    }
    _buffer.asUint8List(at, bytes.length).setAll(0, bytes);
    return bytes.length;
  }

  int _numbers(Float64List values) {
    final at = _x.numbers(_h, values.length);
    if (at == 0) {
      return 0;
    }
    _buffer.asFloat64List(at, values.length).setAll(0, values);
    return values.length ~/ barFields;
  }

  @override
  bool configure(String timeframe, int periodMs) =>
      _x.configure(_h, periodMs.toDouble(), _text(timeframe)) == 1;

  @override
  void theme(List<int> colors) {
    if (colors.length != 8) {
      return;
    }
    _x.theme(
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
  void resize(double width, double height) => _x.resize(_h, width, height);

  @override
  void load(Float64List bars, {required bool lastForming}) =>
      _x.load(_h, _numbers(bars), lastForming ? 1 : 0);

  @override
  bool catchUp(Float64List bars, {required bool lastForming}) =>
      _x.catchUp(_h, _numbers(bars), lastForming ? 1 : 0) != 0;

  @override
  int prepend(Float64List bars) => _x.prepend(_h, _numbers(bars));

  @override
  ChartFlags tick(int atMs, double price, double volume) =>
      ChartFlags(_x.tick(_h, atMs.toDouble(), price, volume));

  @override
  bool setCompare(String id, String label, int color, Float64List bars) {
    final count = _numbers(bars);
    return _x.setCompare(_h, _text('$id\t$label'), count, color) == 1;
  }

  @override
  bool removeCompare(String id) => _x.removeCompare(_h, _text(id)) == 1;

  @override
  bool compareTick(String id, int atMs, double price) =>
      _x.compareTick(_h, _text(id), atMs.toDouble(), price) == 1;

  @override
  ChartFlags pointer(
    ChartPointerKind kind,
    int id,
    ChartDevice device,
    double x,
    double y, {
    double atMs = double.nan,
  }) => ChartFlags(_x.pointer(_h, kind.code, id, device.code, x, y, atMs));

  @override
  ChartFlags wheel(double dx, double dy, double x, double y, {double atMs = double.nan}) =>
      ChartFlags(_x.wheel(_h, dx, dy, x, y, atMs));

  @override
  ChartFlags pinch(double factor, double x, double y) => ChartFlags(_x.pinch(_h, factor, x, y));

  @override
  ChartCursor cursor() => ChartCursor.of(_x.cursor(_h));

  @override
  bool holding() => _x.holding(_h) != 0;

  @override
  ChartFlags key(String code, int mods, {bool repeat = false}) =>
      ChartFlags(_x.key(_h, _text(code), mods, repeat ? 1 : 0));

  @override
  void resetView() => _x.resetView(_h);

  @override
  void magnet(ChartMagnet magnet) => _x.setMagnet(_h, magnet.code);

  @override
  bool undo() => _x.undo(_h) == 1;

  @override
  bool redo() => _x.redo(_h) == 1;

  @override
  bool copyDrawing() => _x.copyDrawing(_h) == 1;

  @override
  bool pasteDrawing() => _x.pasteDrawing(_h) == 1;

  @override
  bool startReplay(int atMs) => _x.startReplay(_h, atMs.toDouble()) == 1;

  @override
  bool replayStep() => _x.replayStep(_h) == 1;

  @override
  bool replayBack() => _x.replayBack(_h) == 1;

  @override
  bool stopReplay() => _x.stopReplay(_h) == 1;

  @override
  void replayPick(bool on) => _x.setReplayPick(_h, on ? 1 : 0);

  @override
  int replayShown() => _x.replayShown(_h);

  @override
  void volumeProfile(int rows) => _x.setVolumeProfile(_h, rows.clamp(0, 0xffffffff));

  @override
  bool setTool(String? name) => _x.setTool(_h, _text(name ?? '')) == 1;

  @override
  bool setNow(int? nowMs) => _x.setNow(_h, (nowMs ?? -1).toDouble()) == 1;

  @override
  void setSmoothing(double ms) => _x.setSmoothing(_h, ms);

  @override
  ChartMotion advance(double nowMs) => ChartMotion(_x.advance(_h, nowMs));

  @override
  double? paneShare(String id) {
    final share = _x.paneShare(_h, _text(id));
    return share.isNaN ? null : share;
  }

  @override
  void setPaneShare(String id, double? share) =>
      _x.setPaneShare(_h, _text(id), share ?? double.nan);

  @override
  ChartFrame render() {
    final n = _x.render(_h);
    return _copy(_singleFrame, n, _x.words(_h), _x.text(_h), _x.textLen(_h));
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    _x.free(_h);
  }
}
