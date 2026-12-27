part of 'engine_ffi.dart';

@Native<Void Function(Pointer<_Host>, Uint32, Uint32)>(symbol: 'nalgo_chart_set_patterns')
external void _setPatterns(Pointer<_Host> h, int scales, int minQuality);

@Native<Uint32 Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_focus_pattern')
external int _focusPattern(Pointer<_Host> h, double id);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_clear_pattern')
external int _clearPattern(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_copy_pattern')
external int _copyPattern(Pointer<_Host> h);

// The chart pattern overlay
mixin _FfiPatterns implements ChartEngine {
  Pointer<_Host> get _h;

  @override
  void showPatterns(int scaleBits, int minQuality) => _setPatterns(_h, scaleBits, minQuality);

  @override
  bool focusPattern(int id) => _focusPattern(_h, id.toDouble()) == 1;

  @override
  bool clearPattern() => _clearPattern(_h) == 1;

  @override
  bool copyPattern() => _copyPattern(_h) == 1;
}
