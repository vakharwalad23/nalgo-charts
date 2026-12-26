import 'package:flutter/services.dart';

/// The DOM `KeyboardEvent.code` of the keys the chart reads, so Option+R reads as R on a Mac.
String? physicalCode(PhysicalKeyboardKey key) => _codes[key];

// R shows the newest bars, A asks for an alert, Z and Y undo and redo, C and V copy and paste a
// drawing
final Map<PhysicalKeyboardKey, String> _codes = {
  PhysicalKeyboardKey.keyR: 'KeyR',
  PhysicalKeyboardKey.keyA: 'KeyA',
  PhysicalKeyboardKey.keyZ: 'KeyZ',
  PhysicalKeyboardKey.keyY: 'KeyY',
  PhysicalKeyboardKey.keyC: 'KeyC',
  PhysicalKeyboardKey.keyV: 'KeyV',
  PhysicalKeyboardKey.escape: 'Escape',
  PhysicalKeyboardKey.delete: 'Delete',
  PhysicalKeyboardKey.backspace: 'Backspace',
  PhysicalKeyboardKey.enter: 'Enter',
  PhysicalKeyboardKey.numpadEnter: 'Enter',
  PhysicalKeyboardKey.arrowLeft: 'ArrowLeft',
  PhysicalKeyboardKey.arrowRight: 'ArrowRight',
  PhysicalKeyboardKey.equal: 'Equal',
  PhysicalKeyboardKey.minus: 'Minus',
  PhysicalKeyboardKey.numpadAdd: 'NumpadAdd',
  PhysicalKeyboardKey.numpadSubtract: 'NumpadSubtract',
};
