part of 'engine_web.dart';

extension type _HostExports(JSObject _) implements JSObject {
  @JS('nalgo_chart_plugins')
  external int plugins();
  @JS('nalgo_chart_set_zones')
  external int setZones(int h, int shown, int exchange);
  @JS('nalgo_chart_locale')
  external int locale(int h, int textLen);
  @JS('nalgo_chart_set_trades')
  external void setTrades(int h, int trades);
  @JS('nalgo_chart_view')
  external int view(int h);
  @JS('nalgo_chart_wanted_texts')
  external int wantedTexts(int h);
  @JS('nalgo_chart_supply_text')
  external int supplyText(int h, int width, int height, int left, int top, double advance);
  @JS('nalgo_chart_set_shapes')
  external int setShapes(int h, int textLen);
  @JS('nalgo_chart_put_shape')
  external int putShape(int h, int textLen);
  @JS('nalgo_chart_remove_shape')
  external int removeShape(int h, int idLen);
  @JS('nalgo_chart_save_state')
  external int saveState(int h);
  @JS('nalgo_chart_restore_state')
  external int restoreState(int h, int textLen);
}

// Offsets by zone, since finding the changes of one takes the browser some milliseconds
final Map<String, Float64List> _offsets = {};

// Zones, language, the view, words the engine cannot write, shapes and the saved state
mixin _WasmHost implements ChartEngine {
  _Page get _page;

  _Exports get _x;

  int get _h;

  ByteBuffer get _buffer;

  int _text(String value);

  String _read(int at, int len);

  _HostExports get _host => _HostExports(_x);

  String _outText() => _read(_SurfaceExports(_x).outText(_h), _SurfaceExports(_x).outLen(_h));

  @override
  int plugins() => _host.plugins();

  @override
  bool setZones(String shown, String? exchange) {
    final Float64List a;
    final Float64List b;
    try {
      a = _offsets[shown] ??= _page.zones.zoneOffsets(shown).toDart;
      b = exchange == null
          ? Float64List(0)
          : _offsets[exchange] ??= _page.zones.zoneOffsets(exchange).toDart;
    } on Object {
      // The browser throws for a name it does not know
      return false;
    }
    final at = _x.numbers(_h, a.length + b.length);
    if (at == 0) {
      return false;
    }
    _buffer.asFloat64List(at, a.length + b.length)
      ..setAll(0, a)
      ..setAll(a.length, b);
    return _host.setZones(_h, a.length ~/ 2, b.length ~/ 2) == 1;
  }

  @override
  bool locale(String localeJson) => _host.locale(_h, _text(localeJson)) == 1;

  @override
  void setTrades(int trades) => _host.setTrades(_h, trades);

  @override
  Float64List? view() {
    final at = _host.view(_h);
    return at == 0 ? null : Float64List.fromList(_buffer.asFloat64List(at, viewFields));
  }

  @override
  String wantedTexts() {
    _host.wantedTexts(_h);
    return _outText();
  }

  @override
  bool supplyText(ChartWord word) {
    final at = _x.textInput(_h, word.coverage.length);
    if (at == 0) {
      return false;
    }
    _buffer.asUint8List(at, word.coverage.length).setAll(0, word.coverage);
    return _host.supplyText(_h, word.width, word.height, word.left, word.top, word.advance) == 1;
  }

  @override
  String? checkIndicator(String timeframe, String source, String inputsJson) {
    final inputs = inputsJson.isEmpty ? '{}' : inputsJson;
    final options = _json.parse('{"timeframe":${jsonEncode(timeframe)},"inputs":$inputs}');
    return _json.stringify(_page.module.check(source, options));
  }

  @override
  int setShapes(String shapesJson) => _host.setShapes(_h, _text(shapesJson));

  @override
  bool putShape(String shapeJson) => _host.putShape(_h, _text(shapeJson)) == 1;

  @override
  bool removeShape(String id) => _host.removeShape(_h, _text(id)) == 1;

  @override
  String saveState() {
    _host.saveState(_h);
    return _outText();
  }

  @override
  bool restoreState(String stateJson) => _host.restoreState(_h, _text(stateJson)) == 1;
}

@JS('JSON')
external _Json get _json;

extension type _Json(JSObject _) implements JSObject {
  external JSObject parse(String text);
  external String stringify(JSObject value);
}
