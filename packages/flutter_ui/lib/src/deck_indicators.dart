part of 'deck.dart';

/// The indicators of a deck.
mixin _DeckIndicators on _Deck {
  /// Why an indicator does not draw, by its id.
  final Map<String, String> problems = {};

  /// Whether the part of the engine that runs indicators did not load.
  bool indicatorsFailed = false;

  // The text and inputs each indicator on the chart was compiled from
  final Map<String, String> _compiled = {};

  /// The name of an indicator.
  String indicatorName(String id) =>
      setup.own.where((one) => one.id == id).firstOrNull?.name ??
      words.own['indicator.$id'] ??
      builtInIndicators.where((one) => one.id == id).firstOrNull?.name ??
      id;

  /// The text of an indicator; null when there is none of that id.
  String? indicatorSource(String id) =>
      setup.own.where((one) => one.id == id).firstOrNull?.source ??
      builtInIndicators.where((one) => one.id == id).firstOrNull?.source;

  /// Puts an indicator on the chart.
  void addIndicator(String id) {
    if (setup.indicators.length < maxIndicators && !setup.indicators.any((one) => one.id == id)) {
      change(setup.copyWith(indicators: [...setup.indicators, ShownIndicator(id)]));
    }
  }

  /// Replaces an indicator on the chart by a changed copy.
  void setIndicator(ShownIndicator next) => change(
    setup.copyWith(
      indicators: [for (final one in setup.indicators) one.id == next.id ? next : one],
    ),
  );

  /// Takes an indicator off the chart.
  void removeIndicator(String id) =>
      change(setup.copyWith(indicators: [...setup.indicators.where((one) => one.id != id)]));

  /// Keeps an indicator the reader wrote and shows it; without an id it is a new one.
  void saveOwn(String name, String source, {String? id}) {
    final key = id ?? 'own-${DateTime.now().microsecondsSinceEpoch.toRadixString(36)}';
    final one = (id: key, name: name, source: source);
    change(
      setup.copyWith(
        own: [
          for (final kept in setup.own) kept.id == key ? one : kept,
          if (!setup.own.any((kept) => kept.id == key)) one,
        ],
        // A new list, so a changed text compiles again
        indicators: [...setup.indicators],
      ),
    );
    addIndicator(key);
  }

  /// Deletes an indicator the reader wrote.
  void removeOwn(String id) => change(
    setup.copyWith(
      own: [...setup.own.where((one) => one.id != id)],
      indicators: [...setup.indicators.where((one) => one.id != id)],
    ),
  );

  /// What a text would draw, its inputs and its problems; null when indicators cannot run.
  Future<ChartIndicatorCheck?> check(String source) async {
    await chart?.prepareIndicators();
    return _disposed ? null : chart?.checkIndicator(source);
  }

  /// Loads the part that runs indicators again.
  void retryIndicators() => unawaited(_applyIndicators());

  Future<void> _applyIndicators() async {
    final c = chart;
    if (c == null || !has(ChartPlugin.indicators)) {
      return;
    }
    if (setup.indicators.isNotEmpty && c.prepareIndicators() != null) {
      // The bars show at once; the indicators join when the language is there
      try {
        await c.prepareIndicators();
      } on Object catch (error, stack) {
        if (!_disposed) {
          indicatorsFailed = true;
          onError?.call(error, stack);
          _changed();
        }
        return;
      }
      if (_disposed) {
        return;
      }
    }
    indicatorsFailed = false;
    final wanted = {for (final one in setup.indicators) one.id};
    for (final id in {..._compiled.keys, ...problems.keys}.difference(wanted)) {
      c.removeIndicator(id);
      _compiled.remove(id);
      problems.remove(id);
    }
    for (final one in setup.indicators) {
      final source = indicatorSource(one.id) ?? '';
      final made = jsonEncode([source, one.inputs]);
      if (_compiled[one.id] != made) {
        final refused = c.setIndicator(one.id, source, inputs: one.inputs);
        if (refused != null) {
          problems[one.id] = refused.diagnostics.firstOrNull?.message ?? refused.code;
          continue;
        }
        problems.remove(one.id);
        _compiled[one.id] = made;
      }
      c
        ..indicatorColors(one.id, [for (final color in one.colors) parseHex(color)])
        ..indicatorVisible(one.id, one.visible);
    }
    _changed();
  }
}
