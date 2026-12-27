part of 'engine_web.dart';

extension type _LookExports(JSObject _) implements JSObject {
  @JS('nalgo_chart_set_scale_mode')
  external void setScaleMode(int h, int mode);
  @JS('nalgo_chart_set_chart_type')
  external void setChartType(int h, int kind);
  @JS('nalgo_chart_look')
  external int look(int h, int textLen);
  @JS('nalgo_chart_quote')
  external int quote(int h, double bid, double ask, double previousClose);
  @JS('nalgo_chart_brick_size')
  external double brickSize(int h);
  @JS('nalgo_chart_screen_price')
  external double screenPrice(int h, int top);
  @JS('nalgo_chart_edit_drawings')
  external int editDrawings(int h, int textLen);
}

// How the chart looks: series type, scale mode, the look document, the quote and drawing styles
mixin _WasmLook implements ChartEngine {
  _Exports get _x;

  int get _h;

  _LookExports get _looks => _LookExports(_x);

  int _text(String value);

  @override
  void scaleMode(ChartScaleMode mode) => _looks.setScaleMode(_h, mode.code);

  @override
  void chartType(ChartType type) => _looks.setChartType(_h, type.code);

  @override
  bool look(String lookJson) => _looks.look(_h, _text(lookJson)) == 1;

  @override
  bool quote({double? bid, double? ask, double? previousClose}) =>
      _looks.quote(_h, bid ?? double.nan, ask ?? double.nan, previousClose ?? double.nan) == 1;

  @override
  double? brickSize() {
    final size = _looks.brickSize(_h);
    return size.isNaN ? null : size;
  }

  @override
  (double, double)? screenPrices() {
    final (low, high) = (_looks.screenPrice(_h, 0), _looks.screenPrice(_h, 1));
    return low.isNaN || high.isNaN ? null : (low, high);
  }

  @override
  ChartFlags editDrawings(String changeJson) =>
      ChartFlags(_looks.editDrawings(_h, _text(changeJson)));
}
