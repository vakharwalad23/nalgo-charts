part of 'controller.dart';

/// The pattern overlay of a controller: what shows, the pattern selected and its copy.
mixin _ControllerPatterns on ChangeNotifier, _ControllerPlugins {
  /// Shows the chart patterns found at `scales` with at least `minQuality` (1 to 10); an empty
  /// set hides them.
  void showPatterns(Set<ChartPatternScale> scales, {int minQuality = 1}) {
    _run(ChartPlugin.patterns, () => engine.showPatterns(patternScaleBits(scales), minQuality));
  }

  /// Selects a pattern by id and brings it on screen; its event follows. False when it is not
  /// on the loaded bars at the scales shown.
  bool focusPattern(int id) {
    final found = _with(ChartPlugin.patterns, false, () => engine.focusPattern(id));
    if (found) {
      _deliverEvents();
    }
    return found;
  }

  /// Lets go of the selected pattern; false when none was.
  bool clearPattern() => _with(ChartPlugin.patterns, false, engine.clearPattern);

  /// Adds the selected pattern's lines as trend lines; true when the drawings changed and need
  /// saving.
  bool copyPattern() => _with(ChartPlugin.patterns, false, engine.copyPattern);
}
