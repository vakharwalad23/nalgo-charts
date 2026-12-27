part of 'controller.dart';

/// The settings of a controller: how the chart looks and what it is told of its instrument. A new
/// timeframe starts the engine's chart over, so each one is kept and set again.
mixin _ControllerLook on ChangeNotifier {
  ChartEngine get engine;
  void invalidate();
  bool _changed(bool changed);

  final Map<String, VoidCallback> _kept = {};

  void _keep(String name, VoidCallback set) {
    _kept[name] = set;
    set();
    invalidate();
  }

  // Keeps a setting only once the engine took it
  bool _keepIf(String name, bool Function() set) {
    final taken = _changed(set());
    if (taken) {
      _kept[name] = set;
    }
    return taken;
  }

  /// Sets the colors.
  void theme(ChartTheme theme) => _keep('theme', () => engine.theme(theme.words));

  /// Sets the rest of the look: `colors`, `borders`, `wicks`, `crosshair`, `grid`, `axis`, `unit`,
  /// `labels`, `legend`, `text` and `watermark`; what it leaves out takes its default. False when
  /// a field is of the wrong kind.
  bool look(Map<String, Object?> look) {
    final text = jsonEncode(look);
    return _keepIf('look', () => engine.look(text));
  }

  /// Sets the zone times are shown in and the exchange's, for the dates of long bars and sessions,
  /// both by IANA name; the shown one serves for both without the other. False when one is unknown.
  bool zones(String shown, {String? exchange}) =>
      _keepIf('zones', () => engine.setZones(cell(shown), exchange));

  /// Sets how numbers and words are written.
  bool locale(ChartLocale locale) => _keepIf('locale', () => engine.locale(locale.json));

  /// Sets how the price axis maps and labels prices.
  void scaleMode(ChartScaleMode mode) => _keep('scale', () => engine.scaleMode(mode));

  ChartType _type = ChartType.candles;

  /// How the price series is drawn.
  ChartType get shownType => _type;

  /// Sets how the price series is drawn.
  void chartType(ChartType type) {
    _type = type;
    _keep('type', () => engine.chartType(type));
  }

  /// The size of a brick on a chart of type [ChartType.renko], else null.
  double? get brickSize => engine.brickSize();

  /// Shows or hides the volume bars.
  void showVolume(bool on) => _keep('volume', () => engine.showVolume(on));

  /// Sets how the crosshair and drawing points snap to the prices of a bar.
  void magnet(ChartMagnet magnet) => _keep('magnet', () => engine.magnet(magnet));

  /// Sets the trading sessions, as opens and closes in milliseconds, and the running one's open.
  void sessions(List<(int, int)> sessions, {int? openMs}) => _keep(
    'sessions',
    () => engine
      ..setSessions(sessions)
      ..sessionOpen(openMs),
  );

  /// Sets the smallest step of the price and the prices the instrument cannot go past, as decimal
  /// strings; false when unreadable.
  bool setTerms(String tickSize, {String? upperLimit, String? lowerLimit}) => _keepIf(
    'terms',
    () => engine.setTerms(tickSize, upperLimit: upperLimit, lowerLimit: lowerLimit),
  );

  /// Sets the best bid, the best ask and the previous close, null for one without a value.
  void quote({double? bid, double? ask, double? previousClose}) =>
      _changed(engine.quote(bid: bid, ask: ask, previousClose: previousClose));

  /// The lowest and highest price on screen; null before bars load.
  (double, double)? get screenPrices => engine.screenPrices();
}
