part of 'controller.dart';

/// How a controller's chart looks: colors, series type, scale, labels, the quote it marks and the
/// style of drawings.
mixin _ControllerLook on ChangeNotifier {
  ChartEngine get engine;
  void invalidate();
  void _apply(ChartFlags flags);

  /// Sets the colors, each `0xrrggbbaa`.
  void theme(List<int> colors) {
    engine.theme(colors);
    invalidate();
  }

  /// Sets the rest of the look from its JSON document; false when unreadable.
  bool look(String lookJson) {
    final read = engine.look(lookJson);
    if (read) {
      invalidate();
    }
    return read;
  }

  /// Sets how the price axis maps and labels prices.
  void scaleMode(ChartScaleMode mode) {
    engine.scaleMode(mode);
    invalidate();
  }

  ChartType _type = ChartType.candles;

  /// How the price series is drawn.
  ChartType get shownType => _type;

  /// Sets how the price series is drawn.
  void chartType(ChartType type) {
    _type = type;
    engine.chartType(type);
    invalidate();
  }

  /// Sets the best bid, the best ask and the previous close, null for one without a value.
  void quote({double? bid, double? ask, double? previousClose}) {
    if (engine.quote(bid: bid, ask: ask, previousClose: previousClose)) {
      invalidate();
    }
  }

  /// The lowest and highest price on screen; null before bars load.
  (double, double)? get screenPrices => engine.screenPrices();

  /// Changes drawings from a JSON object, as [ChartEngine.editDrawings] reads it.
  void editDrawings(String changeJson) => _apply(engine.editDrawings(changeJson));
}
