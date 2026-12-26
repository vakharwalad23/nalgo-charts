/// Candle charts drawn by the nalgo-charts engine, through FFI and on the web through WebAssembly.
library;

export 'src/chart_view.dart';
export 'src/controller.dart';
export 'src/engine.dart';
export 'src/engine_ffi.dart'
    if (dart.library.js_interop) 'src/engine_web.dart'
    show loadChartEngine;
export 'src/events.dart';
export 'src/layered_painter.dart';
export 'src/painter.dart' show ChartPainter, ChartTextCache, replayFrame, rgbaColor;
export 'src/patterns.dart';
export 'src/scene_painter.dart';
