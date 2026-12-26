part of 'engine_ffi.dart';

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_alert')
external int _setAlert(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_remove_alert')
external int _removeAlert(Pointer<_Host> h, int idLen);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_next_event', isLeaf: true)
external int _nextEvent(Pointer<_Host> h);

@Native<Pointer<Uint8> Function(Pointer<_Host>)>(symbol: 'nalgo_chart_event_text', isLeaf: true)
external Pointer<Uint8> _eventText(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_event_text_len', isLeaf: true)
external int _eventTextLen(Pointer<_Host> h);

@Native<Pointer<Uint8> Function(Pointer<_Host>)>(symbol: 'nalgo_chart_out_text', isLeaf: true)
external Pointer<Uint8> _outText(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_out_len', isLeaf: true)
external int _outLen(Pointer<_Host> h);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_indicator')
external int _setIndicator(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_remove_indicator')
external int _removeIndicator(Pointer<_Host> h, int idLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32, Uint32)>(
  symbol: 'nalgo_chart_set_indicator_visible',
)
external int _setIndicatorVisible(Pointer<_Host> h, int idLen, int on);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_indicator_colors')
external int _setIndicatorColors(Pointer<_Host> h, int textLen);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_sessions')
external void _setSessions(Pointer<_Host> h, int count);

@Native<Void Function(Pointer<_Host>, Double)>(symbol: 'nalgo_chart_set_session_open')
external void _setSessionOpen(Pointer<_Host> h, double openMs);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_bands')
external int _setBands(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_terms')
external int _setTerms(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_lines')
external int _setLines(Pointer<_Host> h, int textLen);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_follow_exits')
external void _setFollowExits(Pointer<_Host> h, int on);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_click_trade')
external void _setClickTrade(Pointer<_Host> h, int side);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_volume')
external void _setVolume(Pointer<_Host> h, int on);

@Native<Void Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_bands_visible')
external void _setBandsVisible(Pointer<_Host> h, int on);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_drawings')
external int _setDrawings(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>, Uint32)>(symbol: 'nalgo_chart_set_trade_marks')
external int _setTradeMarks(Pointer<_Host> h, int textLen);

@Native<Uint32 Function(Pointer<_Host>)>(symbol: 'nalgo_chart_drawings')
external int _drawings(Pointer<_Host> h);

// Alerts, indicators, sessions, bands, terms, trade lines, toggles, drawings and the event queue
mixin _FfiSurface implements ChartEngine {
  Pointer<_Host> get _h;

  int _text(String value);

  String _out() {
    final len = _outLen(_h);
    final at = _outText(_h);
    return len == 0 || at == nullptr ? '' : utf8.decode(at.asTypedList(len));
  }

  @override
  bool setAlert(String id, String label, String price, {bool triggered = false}) =>
      _setAlert(_h, _text('$id\t$label\t$price\t${triggered ? 1 : 0}')) == 1;

  @override
  bool removeAlert(String id) => _removeAlert(_h, _text(id)) == 1;

  @override
  List<ChartEngineEvent> takeEvents() {
    final events = <ChartEngineEvent>[];
    for (var kind = _nextEvent(_h); kind != 0; kind = _nextEvent(_h)) {
      final len = _eventTextLen(_h);
      final at = _eventText(_h);
      final text = len == 0 || at == nullptr ? '' : utf8.decode(at.asTypedList(len));
      final event = ChartEngineEvent.decode(kind, text);
      if (event != null) {
        events.add(event);
      }
    }
    return events;
  }

  // The native library carries the indicator engine
  @override
  Future<void>? prepareIndicators() => null;

  @override
  ChartIndicatorError? setIndicator(
    String id,
    String source, {
    Map<String, Object?> inputs = const {},
  }) => _setIndicator(_h, _text(encodeIndicator(id, source, inputs))) == 1
      ? null
      : ChartIndicatorError.decode(_out());

  @override
  bool removeIndicator(String id) => _removeIndicator(_h, _text(id)) == 1;

  @override
  bool indicatorVisible(String id, bool visible) =>
      _setIndicatorVisible(_h, _text(id), visible ? 1 : 0) == 1;

  @override
  bool indicatorColors(String id, List<String?> colors) =>
      _setIndicatorColors(_h, _text(encodeIndicatorColors(id, colors))) == 1;

  @override
  void setSessions(List<(int, int)> sessions) {
    final p = _numberInput(_h, sessions.length * 2);
    if (p == nullptr) {
      return;
    }
    final view = p.asTypedList(sessions.length * 2);
    for (var i = 0; i < sessions.length; i++) {
      view[i * 2] = sessions[i].$1.toDouble();
      view[i * 2 + 1] = sessions[i].$2.toDouble();
    }
    _setSessions(_h, sessions.length);
  }

  @override
  void sessionOpen(int? openMs) => _setSessionOpen(_h, (openMs ?? -1).toDouble());

  @override
  bool setBands(List<ChartBand> bands) => _setBands(_h, _text(encodeBands(bands))) == 1;

  @override
  bool setTerms(String tickSize, {String? upperLimit, String? lowerLimit}) =>
      _setTerms(_h, _text('$tickSize\t${upperLimit ?? ''}\t${lowerLimit ?? ''}')) == 1;

  @override
  bool setLines(String linesJson) => _setLines(_h, _text(linesJson)) == 1;

  @override
  void followExits(bool on) => _setFollowExits(_h, on ? 1 : 0);

  @override
  void clickTrade(ChartSide? side) => _setClickTrade(_h, side?.code ?? 0);

  @override
  void showVolume(bool on) => _setVolume(_h, on ? 1 : 0);

  @override
  void showBands(bool on) => _setBandsVisible(_h, on ? 1 : 0);

  @override
  int setDrawings(String drawingsJson) => _setDrawings(_h, _text(drawingsJson));

  @override
  int setTradeMarks(String marksJson) => _setTradeMarks(_h, _text(marksJson));

  @override
  String drawings() {
    _drawings(_h);
    return _out();
  }
}
