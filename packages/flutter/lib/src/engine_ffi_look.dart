part of 'engine_ffi.dart';

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_scale_mode')
external void _setScaleMode(Pointer<_Host> h, int mode);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_chart_type')
external void _setChartType(Pointer<_Host> h, int kind);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_look')
external int _look(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Double, Double, Double)>(
  symbol: 'nalgo_chart_quote',
  isLeaf: true,
)
external int _quote(Pointer<_Host> h, double bid, double ask, double previousClose);

@Native<Double Function(Pointer<_Host>)>(symbol: 'nalgo_chart_brick_size')
external double _brickSize(Pointer<_Host> h);

@Native<Double Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_screen_price')
external double _screenPrice(Pointer<_Host> h, int top);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_edit_drawings')
external int _editDrawings(Pointer<_Host> h, int textLen);

// How the chart looks: series type, scale mode, the look document, the quote and drawing styles
mixin _FfiLook implements ChartEngine {
  Pointer<_Host> get _h;

  int _text(String value);

  @override
  void scaleMode(ChartScaleMode mode) => _setScaleMode(_h, mode.code);

  @override
  void chartType(ChartType type) => _setChartType(_h, type.code);

  @override
  bool look(String lookJson) => _look(_h, _text(lookJson)) == 1;

  @override
  bool quote({double? bid, double? ask, double? previousClose}) =>
      _quote(_h, bid ?? double.nan, ask ?? double.nan, previousClose ?? double.nan) == 1;

  @override
  double? brickSize() {
    final size = _brickSize(_h);
    return size.isNaN ? null : size;
  }

  @override
  (double, double)? screenPrices() {
    final (low, high) = (_screenPrice(_h, 0), _screenPrice(_h, 1));
    return low.isNaN || high.isNaN ? null : (low, high);
  }

  @override
  ChartFlags editDrawings(String changeJson) => ChartFlags(_editDrawings(_h, _text(changeJson)));
}
