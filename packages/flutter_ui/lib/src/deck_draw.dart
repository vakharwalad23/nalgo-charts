part of 'deck.dart';

/// Longest text a drawing holds.
const int maxDrawingText = 120;

/// The drawing tools of a deck.
mixin _DeckDrawings on _Deck {
  /// The tool in hand; null for the pointer.
  String? tool;

  /// The drawings of the symbol, as they are stored.
  List<Map<String, Object?>> drawings = const [];

  /// The selected one.
  Map<String, Object?>? selected;

  String? _text;

  /// Whether every drawing is hidden.
  bool hidden = false;

  /// Whether every drawing is locked in place.
  bool get allLocked => drawings.isNotEmpty && drawings.every((one) => one['locked'] == true);

  /// Takes a tool in hand, or puts it away with null; `text` goes on the drawing it places.
  void pickTool(String? name, {String? text}) {
    final c = chart;
    if (c == null) {
      return;
    }
    _text = name == null ? null : text;
    if (name != null) {
      c.editDrawings({'next': styleOf(name), 'hidden': false});
      hidden = false;
    }
    c.setTool(name);
    tool = name;
    _changed();
  }

  /// Ends drawing; a path ends where it stands.
  void finishDrawing() {
    if (tool == 'path') {
      chart?.pressKey('Enter');
    }
    pickTool(null);
  }

  /// The look a new drawing of a tool starts with; plain lines are 2 pixels wide.
  Map<String, Object?> styleOf(String name) =>
      setup.styles[name] ?? (toolGroups.first.$2.contains(name) ? const {'width': 2} : const {});

  /// Changes the look of the selected drawing, and of the next ones of its tool.
  void styleDrawing(Map<String, Object?> change) {
    if (selected case {'id': final String id, 'tool': final String name}) {
      final now = selected?['style'];
      final style = {if (now is Map<String, Object?>) ...now, ...change}
        ..removeWhere((_, value) => value == null);
      chart?.editDrawings({'id': id, 'style': style});
      this.change(setup.copyWith(styles: {...setup.styles, name: style}));
    }
  }

  /// Changes the selected drawing: its `text`, whether it is `locked`, or `do` one of `delete`,
  /// `duplicate`, `front` and `back`.
  void editDrawing(Map<String, Object?> change) {
    if (selected case {'id': final String id}) {
      chart?.editDrawings({'id': id, ...change});
    }
  }

  /// Hides every drawing, or shows them again.
  void toggleHidden() {
    hidden = !hidden;
    chart?.editDrawings({'hidden': hidden});
    _changed();
  }

  /// Locks every drawing in place, or frees them.
  void toggleLocked() => chart?.editDrawings({'locked': !allLocked});

  /// Takes back the last change to the drawings.
  void undo() => chart?.undo();

  /// Makes the last undone change again.
  void redo() => chart?.redo();

  /// Keeps a copy of the selected drawing.
  void copyDrawing() => chart?.copyDrawing();

  /// Puts the copy on the chart.
  void pasteDrawing() {
    if (chart?.pasteDrawing() ?? false) {
      _stateChanged();
    }
  }

  /// Takes off every drawing that is not locked, as one step of undo.
  void clearDrawings() => chart?.editDrawings({'do': 'delete'});

  /// Adds the lines of the picked chart pattern as drawings.
  void copyPattern() {
    if (chart?.copyPattern() ?? false) {
      _stateChanged();
    }
  }

  /// Lets go of the picked chart pattern.
  void clearPattern() {
    chart?.clearPattern();
    pattern = null;
    _changed();
  }

  void _stateChanged() {
    final before = {for (final one in drawings) one['id']};
    _readState();
    final placed = drawings.where((one) => !before.contains(one['id'])).firstOrNull;
    if (placed != null && placed['tool'] == tool) {
      // The engine puts a tool away once its drawing is placed
      tool = null;
      if (_text case final text?) {
        _text = null;
        chart?.editDrawings({'id': placed['id'], 'text': text});
      }
    }
    _changed();
  }
}
