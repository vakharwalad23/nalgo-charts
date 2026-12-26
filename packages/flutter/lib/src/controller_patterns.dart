part of 'controller.dart';

/// The pattern overlay of a controller: what shows, the pattern selected and its copy.
mixin _ControllerPatterns on ChangeNotifier {
  ChartEngine get engine;
  void invalidate();
  bool _changed(bool changed);
  void _deliverEvents();

  /// Shows the chart patterns found at `scales` with at least `minQuality` (1 to 10); an empty
  /// set hides them.
  void showPatterns(Set<ChartPatternScale> scales, {int minQuality = 1}) {
    engine.showPatterns(patternScaleBits(scales), minQuality);
    invalidate();
  }

  /// Selects a pattern by id and brings it on screen; its event follows. False when it is not
  /// on the loaded bars at the scales shown.
  bool focusPattern(int id) {
    final found = _changed(engine.focusPattern(id));
    if (found) {
      _deliverEvents();
    }
    return found;
  }

  /// Lets go of the selected pattern.
  void clearPattern() => _changed(engine.clearPattern());

  /// Adds the selected pattern's lines as trend lines; true when the drawings changed and need
  /// saving.
  bool copyPattern() => _changed(engine.copyPattern());
}
