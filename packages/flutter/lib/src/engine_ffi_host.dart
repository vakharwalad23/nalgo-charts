part of 'engine_ffi.dart';

@Native<Uint32 Function()>(symbol: 'nalgo_chart_abi', isLeaf: true)
external int _abi();

@Native<Uint32 Function()>(symbol: 'nalgo_chart_plugins', isLeaf: true)
external int _plugins();

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_zone_names')
external int _setZoneNames(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_locale')
external int _locale(Pointer<_Host> h, int textLen);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_trades')
external void _setTrades(Pointer<_Host> h, int trades);

@Native<Pointer<Double> Function(Pointer<_Host>)>(symbol: 'nalgo_chart_view')
external Pointer<Double> _view(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_wanted_texts')
external int _wantedTexts(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Uint32, Int32, Int32, Double)>(
  symbol: 'nalgo_chart_supply_text',
)
external int _supplyText(
  Pointer<_Host> h,
  int width,
  int height,
  int left,
  int top,
  double advance,
);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_check_indicator')
external int _checkIndicator(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_shapes')
external int _setShapes(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_put_shape')
external int _putShape(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_remove_shape')
external int _removeShape(Pointer<_Host> h, int idLen);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_save_state')
external int _saveState(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_restore_state')
external int _restoreState(Pointer<_Host> h, int textLen);

// Zones, language, the view, words the engine cannot write, shapes and the saved state
mixin _FfiHost implements ChartEngine {
  Pointer<_Host> get _h;

  int _text(String value);

  String _out();

  @override
  int plugins() => _plugins();

  @override
  bool setZones(String shown, String? exchange) =>
      _setZoneNames(_h, _text('$shown\t${exchange ?? ''}')) == 1;

  @override
  bool locale(String localeJson) => _locale(_h, _text(localeJson)) == 1;

  @override
  void setTrades(int trades) => _setTrades(_h, trades);

  @override
  Float64List? view() {
    final at = _view(_h);
    return at == nullptr ? null : Float64List.fromList(at.asTypedList(viewFields));
  }

  @override
  String wantedTexts() {
    _wantedTexts(_h);
    return _out();
  }

  @override
  bool supplyText(ChartWord word) {
    final p = _textInput(_h, word.coverage.length);
    if (p == nullptr) {
      return false;
    }
    p.asTypedList(word.coverage.length).setAll(0, word.coverage);
    return _supplyText(_h, word.width, word.height, word.left, word.top, word.advance) == 1;
  }

  @override
  String? checkIndicator(String timeframe, String source, String inputsJson) =>
      _checkIndicator(_h, _text('$inputsJson\t$source')) == 1 ? _out() : null;

  @override
  int setShapes(String shapesJson) => _setShapes(_h, _text(shapesJson));

  @override
  bool putShape(String shapeJson) => _putShape(_h, _text(shapeJson)) == 1;

  @override
  bool removeShape(String id) => _removeShape(_h, _text(id)) == 1;

  @override
  String saveState() {
    _saveState(_h);
    return _out();
  }

  @override
  bool restoreState(String stateJson) => _restoreState(_h, _text(stateJson)) == 1;
}
