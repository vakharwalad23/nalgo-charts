part of 'controller.dart';

/// The plugins of a controller. The calls of one that is not in the build do nothing.
mixin _ControllerPlugins on ChangeNotifier, _ControllerLook {
  String get timeframe;
  void _apply(ChartFlags flags);
  void _deliverEvents();

  late final int _plugins = engine.plugins();

  /// Whether this build of the engine holds a plugin.
  bool has(ChartPlugin plugin) => _plugins & (1 << plugin.index) != 0;

  // Runs a call of a plugin and asks for a frame, when the plugin is there
  T _with<T>(ChartPlugin plugin, T absent, T Function() call) {
    if (!has(plugin)) {
      return absent;
    }
    final answer = call();
    if (answer != false) {
      invalidate();
    }
    return answer;
  }

  void _run(ChartPlugin plugin, VoidCallback call) {
    if (has(plugin)) {
      call();
      invalidate();
    }
  }

  void _show(ChartPlugin plugin, String name, VoidCallback set) {
    if (has(plugin)) {
      _keep(name, set);
    }
  }

  /// Adds or changes an alert line at `price`, a decimal string; false when it does not read.
  bool setAlert(String id, String price, {String label = '', bool triggered = false}) => _with(
    ChartPlugin.alerts,
    false,
    () => engine.setAlert(cell(id), cell(label), price, triggered: triggered),
  );

  /// Removes an alert line; false when there is none.
  bool removeAlert(String id) => _with(ChartPlugin.alerts, false, () => engine.removeAlert(id));

  /// Shows another symbol as a line, in place of an earlier one of the same id; false when refused.
  bool setCompare(String id, String label, ui.Color color, Float64List bars) => _with(
    ChartPlugin.compare,
    false,
    () => engine.setCompare(cell(id), cell(label), colorWord(color), bars),
  );

  /// Takes a compared symbol off; false when there is none.
  bool removeCompare(String id) =>
      _with(ChartPlugin.compare, false, () => engine.removeCompare(id));

  /// A trade of a compared symbol; false when there is none of that id.
  bool compareTick(String id, DateTime at, double price) => _with(
    ChartPlugin.compare,
    false,
    () => engine.compareTick(id, at.millisecondsSinceEpoch, price),
  );

  /// Null when indicators can compile now, else a future of when they can; see
  /// [ChartEngine.prepareIndicators].
  Future<void>? prepareIndicators() =>
      has(ChartPlugin.indicators) ? engine.prepareIndicators() : null;

  /// Adds or replaces an indicator from its text; the error when it does not compile. On the web
  /// the first one needs [prepareIndicators] before.
  ChartIndicatorError? setIndicator(
    String id,
    String source, {
    Map<String, Object?> inputs = const {},
  }) => _with(
    ChartPlugin.indicators,
    null,
    () => engine.setIndicator(cell(id), source, inputs: inputs),
  );

  /// What a text would draw, its inputs and its errors, without showing it; null when `inputs` do
  /// not read.
  ChartIndicatorCheck? checkIndicator(String source, {Map<String, Object?> inputs = const {}}) {
    if (!has(ChartPlugin.indicators)) {
      return null;
    }
    final found = engine.checkIndicator(timeframe, source, jsonEncode(inputs));
    return found == null ? null : ChartIndicatorCheck.decode(found);
  }

  /// Removes an indicator; false when there is none.
  bool removeIndicator(String id) =>
      _with(ChartPlugin.indicators, false, () => engine.removeIndicator(id));

  /// Shows or hides an indicator; false when there is none.
  bool indicatorVisible(String id, bool visible) =>
      _with(ChartPlugin.indicators, false, () => engine.indicatorVisible(id, visible));

  /// Sets a color per plot of an indicator, null for the plot's own; false when there is none.
  bool indicatorColors(String id, List<ui.Color?> colors) => _with(
    ChartPlugin.indicators,
    false,
    () => engine.indicatorColors(id, [for (final c in colors) c == null ? null : colorText(c)]),
  );

  /// Sets the shaded time ranges; false when one is unreadable.
  bool setBands(List<ChartBand> bands) =>
      has(ChartPlugin.sessions) && _keepIf('bands', () => engine.setBands(bands));

  /// Shows or hides the shaded time ranges.
  void showBands(bool on) => _run(ChartPlugin.sessions, () => engine.showBands(on));

  /// Shows the volume by price of the bars on screen in 4 to 200 rows; 0 hides it.
  void volumeProfile(int rows) => _run(ChartPlugin.volumeProfile, () => engine.volumeProfile(rows));

  /// Shows trade lines in place of the present ones; false, with nothing changed, when one is
  /// wrong.
  bool setLines(List<ChartTradeLine> lines) {
    final text = jsonEncode(lines);
    return has(ChartPlugin.trading) && _keepIf('lines', () => engine.setLines(text));
  }

  /// Shows trade marks in place of the present ones: an arrow under the bar for a buy and over it
  /// for a sell.
  void setTradeMarks(List<ChartTradeMark> marks) {
    final text = jsonEncode(marks);
    _show(ChartPlugin.trading, 'marks', () => engine.setTradeMarks(text));
  }

  /// Whether the stop loss and target of a group follow their entry when it is dragged.
  void followExits(bool on) => _show(ChartPlugin.trading, 'follow', () => engine.followExits(on));

  /// Lets a click ask for a trade on a side, null for off.
  void clickTrade(ChartSide? side) =>
      _show(ChartPlugin.trading, 'click', () => engine.clickTrade(side));

  /// The drawings, to store.
  List<Map<String, Object?>> drawings() => !has(ChartPlugin.drawings)
      ? const []
      : (jsonDecode(engine.drawings()) as List<Object?>).cast<Map<String, Object?>>();

  /// Shows stored drawings in place of the present ones; returns how many could be read.
  int setDrawings(List<Map<String, Object?>> drawings) =>
      _with(ChartPlugin.drawings, 0, () => engine.setDrawings(jsonEncode(drawings)));

  /// Changes drawings: `next` is the look of new ones, `hidden` hides them all, `add` and `remove`
  /// take a list, and with an `id` its `style`, `text`, `locked` or `do` (`delete`, `duplicate`,
  /// `front`, `back`); without one `locked` and `delete` reach every drawing.
  void editDrawings(Map<String, Object?> change) {
    if (has(ChartPlugin.drawings)) {
      _apply(engine.editDrawings(jsonEncode(change)));
    }
  }

  /// Picks the drawing tool by its name, such as `segment` or `longPosition`, or null to stop
  /// drawing; false when the name is unknown and drawing stopped.
  bool setTool(String? name) => _with(ChartPlugin.drawings, false, () {
    final picked = engine.setTool(name);
    invalidate();
    return picked;
  });

  /// Keeps a copy of the selected drawing; false when none is selected.
  bool copyDrawing() => _with(ChartPlugin.drawings, false, engine.copyDrawing);

  /// Pastes the copied drawing 5 bars later and selects it; false when there is none.
  bool pasteDrawing() => _with(ChartPlugin.drawings, false, engine.pasteDrawing);

  /// Starts a replay at the last bar that opened at or before a time; false without bars.
  bool startReplay(DateTime at) =>
      _with(ChartPlugin.replay, false, () => engine.startReplay(at.millisecondsSinceEpoch));

  /// Shows the next replay bar; stepping onto the newest one ends the replay.
  bool replayStep() => _with(ChartPlugin.replay, false, engine.replayStep);

  /// Hides the newest replay bar.
  bool replayBack() => _with(ChartPlugin.replay, false, engine.replayBack);

  /// Ends the replay.
  bool stopReplay() => _with(ChartPlugin.replay, false, engine.stopReplay);

  /// Lets the next press start the replay at its bar.
  void replayPick(bool on) => _run(ChartPlugin.replay, () => engine.replayPick(on));

  /// Bars shown while replaying, 0 when not replaying.
  int get replayShown => has(ChartPlugin.replay) ? engine.replayShown() : 0;

  final Map<String, Map<String, Object?>> _shapes = {};

  void _keepShapes() => _kept['shapes'] = () => engine.setShapes(jsonEncode([..._shapes.values]));

  /// Shows shapes in place of the present ones; returns how many could be read. The plugin guide
  /// lists the fields of a shape.
  int setShapes(List<Map<String, Object?>> shapes) => _with(ChartPlugin.shapes, 0, () {
    _shapes
      ..clear()
      ..addAll({
        for (final shape in shapes)
          if (shape['id'] case final String id) id: shape,
      });
    _keepShapes();
    return engine.setShapes(jsonEncode(shapes));
  });

  /// Adds a shape or changes the one of its id; false when it does not read.
  bool putShape(Map<String, Object?> shape) => _with(ChartPlugin.shapes, false, () {
    final taken = engine.putShape(jsonEncode(shape));
    if (taken) {
      _shapes[shape['id']! as String] = shape;
      _keepShapes();
    }
    return taken;
  });

  /// Removes a shape; false when there is none.
  bool removeShape(String id) => _with(ChartPlugin.shapes, false, () {
    _shapes.remove(id);
    return engine.removeShape(id);
  });

  // Keeps where a drag left a shape
  void _shapeMoved(ChartShapeMoved event) {
    final shape = _shapes[event.id];
    if (shape != null) {
      _shapes[event.id] = {...shape, 'points': event.points};
    }
  }
}
