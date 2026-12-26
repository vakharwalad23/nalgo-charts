part of 'engine_web.dart';

extension type _SurfaceExports(JSObject _) implements JSObject {
  @JS('nalgo_chart_set_alert')
  external int setAlert(int h, int textLen);
  @JS('nalgo_chart_remove_alert')
  external int removeAlert(int h, int idLen);
  @JS('nalgo_chart_next_event')
  external int nextEvent(int h);
  @JS('nalgo_chart_event_text')
  external int eventText(int h);
  @JS('nalgo_chart_event_text_len')
  external int eventTextLen(int h);
  @JS('nalgo_chart_out_text')
  external int outText(int h);
  @JS('nalgo_chart_out_len')
  external int outLen(int h);
  @JS('nalgo_chart_set_indicator')
  external int setIndicator(int h, int textLen);
  @JS('nalgo_chart_remove_indicator')
  external int removeIndicator(int h, int idLen);
  @JS('nalgo_chart_set_indicator_visible')
  external int setIndicatorVisible(int h, int idLen, int on);
  @JS('nalgo_chart_set_indicator_colors')
  external int setIndicatorColors(int h, int textLen);
  @JS('nalgo_chart_set_sessions')
  external void setSessions(int h, int count);
  @JS('nalgo_chart_set_session_open')
  external void setSessionOpen(int h, double openMs);
  @JS('nalgo_chart_set_bands')
  external int setBands(int h, int textLen);
  @JS('nalgo_chart_set_terms')
  external int setTerms(int h, int textLen);
  @JS('nalgo_chart_set_lines')
  external int setLines(int h, int textLen);
  @JS('nalgo_chart_set_follow_exits')
  external void setFollowExits(int h, int on);
  @JS('nalgo_chart_set_click_trade')
  external void setClickTrade(int h, int side);
  @JS('nalgo_chart_set_volume')
  external void setVolume(int h, int on);
  @JS('nalgo_chart_set_bands_visible')
  external void setBandsVisible(int h, int on);
  @JS('nalgo_chart_set_drawings')
  external int setDrawings(int h, int textLen);
  @JS('nalgo_chart_set_trade_marks')
  external int setTradeMarks(int h, int textLen);
  @JS('nalgo_chart_drawings')
  external int drawings(int h);
}

// Alerts, indicators, sessions, bands, terms, trade lines, toggles, drawings and the event queue
mixin _WasmSurface implements ChartEngine {
  _Module get _module;

  _Exports get _x;

  int get _h;

  ByteBuffer get _buffer;

  int _text(String value);

  _SurfaceExports get _s => _SurfaceExports(_x);

  String _read(int at, int len) =>
      len == 0 || at == 0 ? '' : utf8.decode(_buffer.asUint8List(at, len));

  @override
  bool setAlert(String id, String label, String price, {bool triggered = false}) =>
      _s.setAlert(_h, _text('$id\t$label\t$price\t${triggered ? 1 : 0}')) == 1;

  @override
  bool removeAlert(String id) => _s.removeAlert(_h, _text(id)) == 1;

  @override
  List<ChartEngineEvent> takeEvents() {
    final events = <ChartEngineEvent>[];
    for (var kind = _s.nextEvent(_h); kind != 0; kind = _s.nextEvent(_h)) {
      final event = ChartEngineEvent.decode(kind, _read(_s.eventText(_h), _s.eventTextLen(_h)));
      if (event != null) {
        events.add(event);
      }
    }
    return events;
  }

  @override
  Future<void>? prepareIndicators() =>
      _module.indicatorsReady ? null : _module.loadIndicators().toDart;

  @override
  ChartIndicatorError? setIndicator(
    String id,
    String source, {
    Map<String, Object?> inputs = const {},
  }) => _s.setIndicator(_h, _text(encodeIndicator(id, source, inputs))) == 1
      ? null
      : ChartIndicatorError.decode(_read(_s.outText(_h), _s.outLen(_h)));

  @override
  bool removeIndicator(String id) => _s.removeIndicator(_h, _text(id)) == 1;

  @override
  bool indicatorVisible(String id, bool visible) =>
      _s.setIndicatorVisible(_h, _text(id), visible ? 1 : 0) == 1;

  @override
  bool indicatorColors(String id, List<String?> colors) =>
      _s.setIndicatorColors(_h, _text(encodeIndicatorColors(id, colors))) == 1;

  @override
  void setSessions(List<(int, int)> sessions) {
    final at = _x.numbers(_h, sessions.length * 2);
    if (at == 0) {
      return;
    }
    final view = _buffer.asFloat64List(at, sessions.length * 2);
    for (var i = 0; i < sessions.length; i++) {
      view[i * 2] = sessions[i].$1.toDouble();
      view[i * 2 + 1] = sessions[i].$2.toDouble();
    }
    _s.setSessions(_h, sessions.length);
  }

  @override
  void sessionOpen(int? openMs) => _s.setSessionOpen(_h, (openMs ?? -1).toDouble());

  @override
  bool setBands(List<ChartBand> bands) => _s.setBands(_h, _text(encodeBands(bands))) == 1;

  @override
  bool setTerms(String tickSize, {String? upperLimit, String? lowerLimit}) =>
      _s.setTerms(_h, _text('$tickSize\t${upperLimit ?? ''}\t${lowerLimit ?? ''}')) == 1;

  @override
  bool setLines(String linesJson) => _s.setLines(_h, _text(linesJson)) == 1;

  @override
  void followExits(bool on) => _s.setFollowExits(_h, on ? 1 : 0);

  @override
  void clickTrade(ChartSide? side) => _s.setClickTrade(_h, side?.code ?? 0);

  @override
  void showVolume(bool on) => _s.setVolume(_h, on ? 1 : 0);

  @override
  void showBands(bool on) => _s.setBandsVisible(_h, on ? 1 : 0);

  @override
  int setDrawings(String drawingsJson) => _s.setDrawings(_h, _text(drawingsJson));

  @override
  int setTradeMarks(String marksJson) => _s.setTradeMarks(_h, _text(marksJson));

  @override
  String drawings() {
    _s.drawings(_h);
    return _read(_s.outText(_h), _s.outLen(_h));
  }
}
