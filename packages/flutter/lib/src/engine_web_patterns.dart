part of 'engine_web.dart';

extension type _PatternExports(JSObject _) implements JSObject {
  @JS('nalgo_chart_set_patterns')
  external void setPatterns(int h, int scales, int minQuality);
  @JS('nalgo_chart_focus_pattern')
  external int focusPattern(int h, double id);
  @JS('nalgo_chart_clear_pattern')
  external int clearPattern(int h);
  @JS('nalgo_chart_copy_pattern')
  external int copyPattern(int h);
}

// The chart pattern overlay
mixin _WasmPatterns implements ChartEngine {
  _Exports get _x;
  int get _h;

  _PatternExports get _pt => _PatternExports(_x);

  @override
  void showPatterns(int scaleBits, int minQuality) => _pt.setPatterns(_h, scaleBits, minQuality);

  @override
  bool focusPattern(int id) => _pt.focusPattern(_h, id.toDouble()) == 1;

  @override
  bool clearPattern() => _pt.clearPattern(_h) == 1;

  @override
  bool copyPattern() => _pt.copyPattern(_h) == 1;
}
