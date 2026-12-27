import 'dart:async';
import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart' show AppLifecycleListener;
import 'package:nalgo_charts/nalgo_charts.dart';

import 'data.dart';
import 'look.dart';
import 'setup.dart';
import 'source.dart';
import 'storage.dart';
import 'words.dart';

part 'deck_draw.dart';
part 'deck_indicators.dart';
part 'deck_trade.dart';

/// How far a chart is with its bars.
enum ChartPhase {
  /// Bars are on their way.
  loading,

  /// Bars are on the chart.
  ready,

  /// The source has no bars for this symbol and timeframe.
  empty,

  /// The bars or the engine did not load.
  failed,
}

/// Quiet time after the last change before it is saved.
const Duration chartSaveDelay = Duration(seconds: 1);

/// How long a notice stays on the chart.
const Duration chartNoticeTime = Duration(seconds: 5);

const int _day = 86400000;

/// A chart with everything its reader set up: it loads bars, keeps the setup saved, and does what
/// the controls ask for. It tells its listeners when a control has something new to show, which a
/// trade is not.
final class ChartDeck extends _Deck with _DeckIndicators, _DeckDrawings, _DeckTrading {
  /// A chart of `symbol`. `prefix` begins the keys it saves under, so two charts of an app can keep
  /// a setup each; `engine` makes the chart in place of the package's own engine.
  ChartDeck({
    required super.source,
    required super.symbol,
    ChartStorage? storage,
    super.words,
    super.locale,
    super.timeframes,
    super.colors,
    super.prefix,
    super.onError,
    super.onOrder,
    super.engine,
  }) : super(storage: storage ?? MemoryChartStorage()) {
    // The last moment an app is sure to get before the system ends it
    _life = AppLifecycleListener(onHide: _saver.flush);
    unawaited(_load());
  }

  late final AppLifecycleListener _life;

  /// Shows another symbol with what was drawn on it.
  void open(ChartSymbol next) {
    if (next == symbol) {
      return;
    }
    _saver.flush();
    symbol = next;
    unawaited(_load());
  }

  /// Loads the bars again, as after an error.
  void retry() => unawaited(_load());

  /// Fills in what a lost connection missed and keeps the view.
  Future<void> refresh() async {
    final (c, turn) = (chart, _turn);
    if (c == null || phase != ChartPhase.ready) {
      return retry();
    }
    try {
      final history = await source.bars(symbol, setup.timeframe);
      if (turn == _turn &&
          !_disposed &&
          !c.catchUp(history.bars, lastForming: history.lastForming)) {
        retry();
      }
    } on Object catch (error, stack) {
      onError?.call(error, stack);
    }
  }

  /// Whether something else must stand in place of the chart while it loads: there are no bars yet,
  /// or those of another symbol. A new timeframe keeps the old bars until the new ones are there.
  bool get waiting =>
      phase == ChartPhase.loading && (chart?.price == null || _symbolShown != symbol.id);

  /// Follows Escape, with which the engine lets go of everything itself; false when nothing was in
  /// hand, so the key may mean something else.
  bool escape() {
    final busy = tool != null || picking || replaying || armed != null || selected != null;
    if (armed != null) {
      arm(null);
    }
    tool = null;
    picking = false;
    _text = null;
    _changed();
    return busy;
  }

  /// Puts a changed setup on the chart and saves it; nothing before the saved one is read.
  @override
  void change(ChartSetup next) {
    if (!_setupRead) {
      return;
    }
    final before = setup;
    setup = next;
    _apply(before);
    _saveSetup();
    if (next.timeframe != before.timeframe) {
      unawaited(_load());
    }
    _changed();
  }

  /// Shows or hides a part of the chart.
  void toggle(ChartPart part) =>
      change(setup.copyWith(parts: {...setup.parts, part: !setup.shows(part)}));

  /// Changes one value of the look, by a path such as `grid.style`.
  void restyle(String path, Object? value) =>
      change(setup.copyWith(look: lookWith(setup.look, path, value)));

  /// Whether this chart can ever show a part: its plugin is there, and the app takes orders.
  bool offers(ChartPart part) =>
      part == ChartPart.trading ? trades : part.plugin == null || has(part.plugin!);

  /// Whether the bars on show allow a part: patterns are found on bars of time, not on bricks.
  bool allows(ChartPart part) =>
      offers(part) && (part != ChartPart.patterns || setup.type != ChartType.renko);

  /// The chart as a PNG file.
  Future<Uint8List?> image() async {
    final image = await chart?.image();
    final bytes = await image?.toByteData(format: ui.ImageByteFormat.png);
    image?.dispose();
    return bytes?.buffer.asUint8List();
  }

  /// Compares another symbol with the one on show.
  void compare(ChartSymbol other) {
    final now = setup.compared;
    if (other != symbol && now.length < maxCompared && !now.any((one) => one.id == other.id)) {
      change(setup.copyWith(compared: [...now, (id: other.id, label: other.label)]));
    }
  }

  /// Takes a compared symbol off.
  void uncompare(String id) =>
      change(setup.copyWith(compared: [...setup.compared.where((one) => one.id != id)]));

  @override
  void dispose() {
    _life.dispose();
    _disposed = true;
    _turn++;
    _noticeTimer?.cancel();
    _play?.cancel();
    _saver.flush();
    unawaited(_heard?.cancel());
    _stopTrades();
    unawaited(_events.close());
    chart?.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final turn = ++_turn;
    bool stale() => turn != _turn || _disposed;
    _stopTrades();
    _endReplay();
    phase = ChartPhase.loading;
    _changed();
    try {
      if (!_setupRead) {
        final stored = await _saver.read(_setupKey);
        if (stale()) {
          return;
        }
        setup = ChartSetup.read(stored, timeframe: timeframes.first);
        _setupRead = true;
        _changed();
      }
      final (asked, frame) = (symbol, setup.timeframe);
      final history = source.bars(asked, frame);
      final saved = _symbolShown == asked.id ? null : _saver.read(_symbolKey(asked.id));
      final made = chart == null ? _make() : null;
      // One that fails while another is waited for must not end up unhandled
      for (final other in <Future<Object?>?>[history, saved, made]) {
        other?.ignore();
      }
      final c = chart ?? await made;
      final bars = await history;
      final own = await saved;
      if (c == null || stale()) {
        return;
      }
      _show(c, asked, frame, bars, own, restore: saved != null);
      phase = c.price == null ? ChartPhase.empty : ChartPhase.ready;
      _follow(turn);
    } on Object catch (error, stack) {
      if (stale()) {
        return;
      }
      phase = ChartPhase.failed;
      onError?.call(error, stack);
    }
    _changed();
  }

  Future<ChartController?> _make() async {
    final made = ChartController((await (_engine ?? loadChartEngine)())());
    if (_disposed || chart != null) {
      made.dispose();
      return chart;
    }
    chart = made;
    _heard = made.events.listen(_on);
    if (locale case final own?) {
      made.locale(own);
    }
    _apply(null);
    return made;
  }

  void _show(
    ChartController c,
    ChartSymbol shown,
    String frame,
    ChartHistory history,
    Object? own, {
    required bool restore,
  }) {
    c
      ..setTimeframe(frame, bars: history.bars, lastForming: history.lastForming)
      ..setTerms(shown.tickSize, upperLimit: shown.upperLimit, lowerLimit: shown.lowerLimit)
      ..zones(shown.zone ?? 'UTC', exchange: shown.exchangeZone)
      ..sessions(history.sessions, openMs: history.sessionOpen)
      ..setBands(history.bands)
      ..countdown = _counts;
    _noOlder = false;
    _oldest = _first(history);
    if (restore) {
      final plugins = own is Map<String, Object?> ? own : const <String, Object?>{};
      // Straight to the engine: the controller would first wait for the indicator language
      c.engine.restoreState(
        jsonEncode({
          'version': 1,
          'panes': setup.panes,
          'plugins': {for (final id in _perSymbol) id: plugins[id] ?? const <String, Object?>{}},
        }),
      );
      _symbolShown = shown.id;
      tool = null;
      selected = null;
      draft = null;
      _sendLines();
    }
    _applyLook();
    _readState();
    unawaited(_applyIndicators());
    _loadCompared(all: true);
    c.invalidate();
  }

  // Whether the time left in the newest bar is worth a clock: a day or more is not
  bool get _counts =>
      setup.shows(ChartPart.countdown) && (timeframeMs(setup.timeframe) ?? _day) < _day;

  void _apply(ChartSetup? before) {
    final c = chart;
    if (c == null) {
      return;
    }
    if (before?.type != setup.type) {
      c.chartType(setup.type);
    }
    if (before?.scale != setup.scale) {
      c.scaleMode(setup.scale);
    }
    if (before?.magnet != setup.magnet) {
      c.magnet(setup.magnet);
    }
    if (before == null || !identical(before.look, setup.look)) {
      _applyLook();
    }
    final patterns = setup.shows(ChartPart.patterns) && allows(ChartPart.patterns);
    c
      ..showVolume(setup.shows(ChartPart.volume))
      ..showBands(setup.shows(ChartPart.bands))
      ..volumeProfile(setup.shows(ChartPart.profile) ? _profileRows : 0)
      ..showPatterns(patterns ? setup.patternSizes : const {}, minQuality: setup.patternQuality)
      ..countdown = _counts;
    if (before != null && !identical(before.indicators, setup.indicators)) {
      unawaited(_applyIndicators());
    }
    if (before != null && !identical(before.compared, setup.compared)) {
      _loadCompared();
    }
  }

  void _follow(int turn) {
    _trades = source.trades?.call(symbol).listen((trade) {
      if (turn == _turn) {
        chart?.tick(trade.time, trade.price, trade.volume);
      }
    }, onError: (Object error, StackTrace stack) => onError?.call(error, stack));
  }

  void _stopTrades() {
    unawaited(_trades?.cancel());
    _trades = null;
    for (final one in _comparedTrades.values) {
      unawaited(one.cancel());
    }
    _comparedTrades.clear();
  }

  Future<void> _older() async {
    final (c, turn, oldest) = (chart, _turn, _oldest);
    if (c == null || oldest == null || _loadingOlder || _noOlder) {
      return;
    }
    _loadingOlder = true;
    try {
      final history = await source.bars(symbol, setup.timeframe, before: oldest);
      if (turn == _turn && !_disposed) {
        _noOlder = c.prepend(history.bars) == 0;
        _oldest = _first(history) ?? oldest;
      }
    } on Object catch (error, stack) {
      // The next pan near the edge asks again
      onError?.call(error, stack);
    } finally {
      _loadingOlder = false;
    }
  }

  // What changes only for a reader's own act, read back from the engine and saved
  @override
  void _readState() {
    final c = chart;
    if (c == null) {
      return;
    }
    final state = c.saveState();
    final plugins = state['plugins']! as Map<String, Object?>;
    drawings = c.drawings();
    hidden = switch (plugins['drawings']) {
      {'hidden': final bool now} => now,
      _ => false,
    };
    selected = drawings.where((one) => one['id'] == selected?['id']).firstOrNull;
    alerts = [
      for (final one in plugins['alerts'] as List<Object?>? ?? const [])
        if (one case {'id': final String id, 'price': final String price, 'triggered': final done})
          (id: id, price: price, fired: done == true),
    ];
    final panes = (state['panes']! as Map<String, Object?>).cast<String, num>();
    if (!mapEquals<String, num>(panes, setup.panes)) {
      setup = setup.copyWith(panes: panes.map((id, share) => MapEntry(id, share.toDouble())));
      _saveSetup();
    }
    // The symbol the bars are of, which is not the one on its way
    if (_symbolShown case final shown?) {
      _saver.write(_symbolKey(shown), {
        for (final id in _perSymbol)
          if (plugins.containsKey(id)) id: plugins[id],
      });
    }
  }

  void _on(ChartEvent event) {
    switch (event) {
      case ChartNeedsHistory():
        unawaited(_older());
      case ChartStateChanged():
        _stateChanged();
      case ChartReplayChanged():
        picking = false;
        if (chart?.replayShown == 0) {
          _endReplay();
        }
        _changed();
      case ChartAlertRequested(:final price):
        addAlert(price);
      case ChartAlertFired(:final price):
        _readState();
        notify('alert.fired', {'price': price});
      case ChartDrawingSelected(:final id):
        selected = chart?.drawings().where((one) => one['id'] == id).firstOrNull;
        _changed();
      case ChartPatternSelected(pattern: final now):
        pattern = now;
        _changed();
      case _ when _tradeEvent(event):
        return;
      case _:
        break;
    }
    if (!_events.isClosed) {
      _events.add(event);
    }
  }

  void _loadCompared({bool all = false}) {
    final (c, turn) = (chart, _turn);
    if (c == null || !has(ChartPlugin.compare)) {
      return;
    }
    if (all) {
      _comparedShown.clear();
    }
    for (final id in {..._comparedShown}) {
      if (!setup.compared.any((one) => one.id == id)) {
        c.removeCompare(id);
        _comparedShown.remove(id);
        unawaited(_comparedTrades.remove(id)?.cancel());
      }
    }
    comparedFailed.removeWhere((id) => all || !setup.compared.any((one) => one.id == id));
    for (final one in setup.compared) {
      if (_comparedShown.add(one.id)) {
        unawaited(_loadOther(c, one, turn));
      }
    }
  }

  Future<void> _loadOther(ChartController c, ComparedSymbol other, int turn) async {
    bool stale() => turn != _turn || _disposed || !_comparedShown.contains(other.id);
    final asked = ChartSymbol(id: other.id, label: other.label);
    try {
      final history = await source.bars(asked, setup.timeframe);
      if (stale()) {
        return;
      }
      if (c.setCompare(other.id, other.label, comparedColor(other.id), history.bars)) {
        comparedFailed.remove(other.id);
        final trades = source.trades?.call(asked);
        if (trades != null) {
          _comparedTrades[other.id] = trades.listen(
            (trade) => c.compareTick(other.id, trade.time, trade.price),
            onError: (Object error, StackTrace stack) => onError?.call(error, stack),
          );
        }
      } else {
        comparedFailed.add(other.id);
      }
    } on Object catch (error, stack) {
      if (stale()) {
        return;
      }
      comparedFailed.add(other.id);
      onError?.call(error, stack);
    }
    _changed();
  }
}

const int _profileRows = 24;

DateTime? _first(ChartHistory history) => history.bars.isEmpty
    ? null
    : DateTime.fromMillisecondsSinceEpoch(history.bars.first.toInt(), isUtc: true);

// The plugins whose state belongs to a symbol; the rest of the state is the setup's
const List<String> _perSymbol = ['drawings', 'alerts'];

/// An alert on the chart.
typedef ChartAlert = ({String id, String price, bool fired});

/// What the parts of a deck share.
abstract class _Deck extends ChangeNotifier {
  _Deck({
    required this.source,
    required this.symbol,
    required ChartStorage storage,
    this.words = const ChartWords(),
    this.locale,
    this.timeframes = defaultTimeframes,
    this._colors = darkUiColors,
    this._prefix = 'nalgo-charts',
    this.onError,
    this.onOrder,
    this._engine,
  }) {
    _saver = _Saver(storage, (error, stack) {
      onError?.call(error, stack);
      notify('save.failed');
    });
  }

  /// Where the bars, trades and symbols come from.
  final ChartSource source;

  /// The texts of the controls.
  final ChartWords words;

  /// How the chart itself writes numbers, dates and its own few words; English when null.
  final ChartLocale? locale;

  /// The timeframes offered.
  final List<String> timeframes;

  /// Told what went wrong while loading or saving, for the app's log.
  final void Function(Object error, StackTrace stack)? onError;

  /// Told of each order the reader sent; without it no order control shows.
  final void Function(ChartOrder order)? onOrder;

  /// The symbol on show, or on its way.
  ChartSymbol symbol;

  /// What the reader set up.
  ChartSetup setup = const ChartSetup();

  /// How far the bars are.
  ChartPhase phase = ChartPhase.loading;

  /// The chart itself; null until its engine is loaded.
  ChartController? chart;

  /// The alerts on the chart.
  List<ChartAlert> alerts = const [];

  /// The chart pattern picked; null for none.
  ChartPattern? pattern;

  /// Compared symbols whose bars did not load.
  final Set<String> comparedFailed = {};

  /// Whether the next press on the chart picks the bar to replay from.
  bool picking = false;

  /// Whether a replay steps by itself.
  bool get playing => _play != null;

  /// Whether past bars are being replayed.
  bool get replaying => (chart?.replayShown ?? 0) > 0;

  /// What the chart has to say, for a few seconds.
  final ValueNotifier<String?> notice = ValueNotifier(null);

  /// Everything that happens on the chart, but for what is the deck's own.
  Stream<ChartEvent> get events => _events.stream;

  final Future<ChartEngine Function()> Function()? _engine;
  final String _prefix;
  final StreamController<ChartEvent> _events = StreamController.broadcast(sync: true);
  late final _Saver _saver;
  ChartUiColors _colors;
  StreamSubscription<ChartEvent>? _heard;
  StreamSubscription<ChartTrade>? _trades;
  final Map<String, StreamSubscription<ChartTrade>> _comparedTrades = {};
  final Set<String> _comparedShown = {};
  Timer? _noticeTimer;
  Timer? _play;
  int _turn = 0;
  bool _disposed = false;
  bool _setupRead = false;
  bool _loadingOlder = false;
  bool _noOlder = false;
  String? _symbolShown;
  DateTime? _oldest;

  /// The colors of the controls, which the default palette follows.
  ChartUiColors get colors => _colors;
  set colors(ChartUiColors next) {
    if (!identical(next, _colors)) {
      _colors = next;
      _applyLook();
    }
  }

  /// Whether this build of the engine holds a plugin; false before it is loaded.
  bool has(ChartPlugin plugin) => chart?.has(plugin) ?? false;

  /// Shows a text of the words for a few seconds.
  void notify(String key, [Map<String, Object> values = const {}]) {
    if (_disposed) {
      return;
    }
    notice.value = words(key, values);
    _noticeTimer?.cancel();
    _noticeTimer = Timer(chartNoticeTime, () => notice.value = null);
  }

  /// The color of a compared symbol.
  ui.Color comparedColor(String id) {
    final at = setup.compared.indexWhere((one) => one.id == id);
    return parseHex(compareColors[at < 0 ? 0 : at % compareColors.length])!;
  }

  /// Adds an alert at a price, a decimal text; at the newest one without.
  void addAlert([String? price]) {
    final (c, last) = (chart, chart?.price);
    if (c == null || last == null) {
      return;
    }
    final id = 'alert-${DateTime.now().microsecondsSinceEpoch.toRadixString(36)}';
    c.setAlert(id, price ?? priceText(last), label: words('alert.label'));
    _readState();
    _changed();
  }

  /// Takes an alert off.
  void removeAlert(String id) {
    chart?.removeAlert(id);
    _readState();
    _changed();
  }

  /// A price as a decimal text with the digits of the symbol's tick.
  String priceText(double price) {
    final tick = symbol.tickSize;
    final dot = tick.indexOf('.');
    return price.toStringAsFixed(dot < 0 ? 0 : tick.length - dot - 1);
  }

  /// Lets the next press on the chart start a replay at its bar.
  void pickReplay() {
    chart?.replayPick(true);
    picking = true;
    _changed();
  }

  /// Shows the next bar of the replay.
  void stepReplay() {
    chart?.replayStep();
    if (!replaying) {
      _endReplay();
    }
    _changed();
  }

  /// Hides the newest bar of the replay.
  void backReplay() {
    chart?.replayBack();
    _changed();
  }

  /// Lets the replay step by itself, or stops it.
  void playReplay() {
    if (_play case final running?) {
      running.cancel();
      _play = null;
    } else {
      _play = Timer.periodic(const Duration(milliseconds: 800), (_) => stepReplay());
    }
    _changed();
  }

  /// Leaves the replay.
  void stopReplay() {
    _endReplay();
    _changed();
  }

  void _endReplay() {
    _play?.cancel();
    _play = null;
    if (picking) {
      chart?.replayPick(false);
      picking = false;
    }
    if (replaying) {
      chart?.stopReplay();
    }
  }

  void change(ChartSetup next);
  void _readState();

  void _applyLook() {
    chart
      ?..theme(lookTheme(setup.look, _colors))
      ..look(lookDocument(setup.look, _colors, symbol.label));
  }

  void _changed() {
    if (!_disposed) {
      notifyListeners();
    }
  }

  String get _setupKey => '$_prefix/setup';
  String _symbolKey(String id) => '$_prefix/symbol/$id';

  void _saveSetup() {
    if (_setupRead) {
      _saver.write(_setupKey, setup.toJson());
    }
  }
}

// Writes documents a while after their last change, and reads back what is not written yet
final class _Saver {
  _Saver(this._storage, this._failed);

  final ChartStorage _storage;
  final void Function(Object error, StackTrace stack) _failed;
  final Set<String> _waiting = {};
  final Map<String, String> _latest = {};
  Timer? _timer;

  Future<Object?> read(String key) async {
    final text = _latest[key] ?? await _storage.read(key);
    try {
      return text == null ? null : jsonDecode(text);
    } on FormatException {
      // A document cut short or written by something else reads as none
      return null;
    }
  }

  void write(String key, Object? document) {
    _latest[key] = jsonEncode(document);
    _waiting.add(key);
    _timer?.cancel();
    _timer = Timer(chartSaveDelay, flush);
  }

  /// Starts writing all that waits, so an app about to end has asked for every write.
  void flush() {
    _timer?.cancel();
    for (final key in _waiting) {
      unawaited(_write(key, _latest[key]!));
    }
    _waiting.clear();
  }

  Future<void> _write(String key, String text) async {
    try {
      await _storage.write(key, text);
    } on Object catch (error, stack) {
      _failed(error, stack);
    }
  }
}
