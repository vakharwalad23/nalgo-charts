import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../deck.dart';
import '../look.dart';
import 'color_picker.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';

/// Takes a drawing tool in hand; one that is words of the reader asks for them first.
Future<void> useTool(BuildContext context, String? tool) async {
  final deck = ChartUi.of(context).deck;
  if (tool == null || !toolFacts[tool]!.text) {
    return deck.pickTool(tool);
  }
  final text = await _askText(context);
  if (text != null) {
    deck.pickTool(tool, text: text);
  }
}

/// Asks before every drawing goes.
Future<void> clearDrawings(BuildContext context) async {
  final ui = ChartUi.of(context);
  final sure = await confirm(
    context,
    title: ui.words('draw.clear'),
    effect: ui.words('draw.clear.effect', {'symbol': ui.deck.symbol.label}),
    yes: ui.words('draw.clear.confirm'),
    kind: UiKind.down,
  );
  if (sure) {
    ui.deck.clearDrawings();
  }
}

Future<String?> _askText(BuildContext context, {String? now, bool label = false}) =>
    openDialog(context, (_) => _TextDialog(now: now, label: label));

class _TextDialog extends StatefulWidget {
  const _TextDialog({required this.now, required this.label});

  final String? now;

  // A label may be empty, a note may not
  final bool label;

  @override
  State<_TextDialog> createState() => _TextDialogState();
}

class _TextDialogState extends State<_TextDialog> {
  late final TextEditingController _text = TextEditingController(text: widget.now);
  String? _error;

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  void _done() {
    final words = ChartUi.of(context).words;
    final text = _text.text.trim();
    final error = text.isEmpty && !widget.label
        ? words('note.empty')
        : text.length > maxDrawingText
        ? words('note.long', {'count': maxDrawingText})
        : null;
    if (error == null) {
      Navigator.of(context).pop(text);
    } else {
      setState(() => _error = error);
    }
  }

  @override
  Widget build(BuildContext context) {
    final words = ChartUi.of(context).words;
    final fresh = widget.now == null;
    return UiDialog(
      title: words(widget.label ? 'label.title' : 'note.title'),
      width: 380,
      actions: [
        UiButton(words('cancel'), () => Navigator.of(context).pop(), kind: UiKind.quiet),
        UiButton(words(fresh && !widget.label ? 'note.place' : 'save'), _done, kind: UiKind.main),
      ],
      child: UiField(
        label: words(widget.label ? 'label.field' : 'note.field'),
        controller: _text,
        error: _error,
        autofocus: true,
        helper: widget.label
            ? (fresh ? null : words('label.hint'))
            : (fresh ? words('note.hint') : null),
        onSubmitted: (_) => _done(),
      ),
    );
  }
}

const List<int> _widths = [1, 2, 3, 4, 6];

const List<String> _dashes = ['solid', 'dashed', 'dotted'];

/// The settings of the selected drawing.
class DrawingBar extends StatelessWidget {
  /// A bar that a pointer moves by its grip.
  const DrawingBar({super.key, required this.onMove});

  /// Moves the bar.
  final ValueChanged<Offset> onMove;

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final drawing = deck.selected;
    if (drawing == null) {
      return const SizedBox.shrink();
    }
    final tool = drawing['tool']! as String;
    final facts = toolFacts[tool];
    final style = switch (drawing['style']) {
      final Map<String, Object?> own => own,
      _ => const <String, Object?>{},
    };
    final locked = drawing['locked'] == true;
    final text = drawing['text'] as String?;
    final own = parseHex(style['color']);
    final color = own ?? paletteOf(deck.setup.look['palette'], c)['accent']!;
    final width = (style['width'] as num?)?.toInt() ?? 1;
    final dash = _dashes.contains(style['dash']) ? style['dash']! as String : _dashes.first;
    final (fill, labels) = (style['fill'] != false, style['labels'] != false);

    Future<void> recolor() async {
      final picked = await pickColor(
        context,
        title: words('style.color'),
        color: color,
        changed: own != null,
      );
      if (picked != null) {
        deck.styleDrawing({'color': picked.color == null ? null : hexOf(picked.color!)});
      }
    }

    Future<void> rewrite() async {
      final next = await _askText(context, now: text, label: !facts!.text);
      if (next != null) {
        deck.editDrawing({'text': next});
      }
    }

    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: words('style', {'tool': words('tool.$tool')}),
      child: UiFloat(
        child: SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Tooltip(
                message: words('style.move'),
                excludeFromSemantics: true,
                child: MouseRegion(
                  cursor: SystemMouseCursors.move,
                  child: GestureDetector(
                    onPanUpdate: (drag) => onMove(drag.delta),
                    child: SizedBox(
                      width: ui.touch ? 28 : 20,
                      height: ui.control,
                      child: UiGlyph(Glyphs.grip, c.muted),
                    ),
                  ),
                ),
              ),
              UiTap(
                label: words('style.color'),
                square: true,
                onTap: recolor,
                child: Container(
                  width: ChartSizes.icon,
                  height: ChartSizes.icon,
                  decoration: BoxDecoration(
                    color: color,
                    shape: BoxShape.circle,
                    border: Border.all(color: c.edge),
                  ),
                ),
              ),
              UiMenu(
                label: words('style.width', {'width': width}),
                square: true,
                entries: () => [
                  for (final one in _widths)
                    UiEntry(
                      words('style.width.value', {'width': one}),
                      () => deck.styleDrawing({'width': one}),
                      checked: one == width,
                      picture: _Stroke(one.toDouble(), 'solid', c.muted),
                    ),
                ],
                child: _Stroke(width.toDouble(), 'solid', c.muted),
              ),
              UiMenu(
                label: words('style.$dash'),
                square: true,
                entries: () => [
                  for (final one in _dashes)
                    UiEntry(
                      words('style.$one'),
                      () => deck.styleDrawing({'dash': one}),
                      checked: one == dash,
                      picture: _Stroke(1.5, one, c.muted),
                    ),
                ],
                child: _Stroke(1.5, dash, c.muted),
              ),
              if (facts?.fill ?? false)
                UiIcon(
                  Glyphs.fill,
                  words('style.fill'),
                  () => deck.styleDrawing({'fill': !fill}),
                  on: fill,
                ),
              if (facts?.labels ?? false)
                UiIcon(
                  Glyphs.label,
                  words('style.labels'),
                  () => deck.styleDrawing({'labels': !labels}),
                  on: labels,
                ),
              if ((facts?.text ?? false) || (facts?.label ?? false))
                UiIcon(
                  Glyphs.text,
                  words(
                    facts!.text
                        ? 'style.text'
                        : (text ?? '').isEmpty
                        ? 'style.label.add'
                        : 'style.label.change',
                  ),
                  rewrite,
                ),
              UiIcon(
                Glyphs.copy,
                words('style.duplicate'),
                () => deck.editDrawing({'do': 'duplicate'}),
              ),
              UiIcon(
                locked ? Glyphs.locked : Glyphs.unlocked,
                words(locked ? 'style.unlock' : 'style.lock'),
                () => deck.editDrawing({'locked': !locked}),
                on: locked,
              ),
              UiIcon(
                Glyphs.remove,
                words(locked ? 'style.delete.locked' : 'style.delete'),
                // The engine keeps a locked drawing, so the button waits until it is freed
                locked ? null : () => deck.editDrawing({'do': 'delete'}),
              ),
              UiMenu(
                label: words('more'),
                square: true,
                entries: () => [
                  UiEntry(words('style.front'), () => deck.editDrawing({'do': 'front'})),
                  UiEntry(words('style.back'), () => deck.editDrawing({'do': 'back'})),
                ],
                child: UiGlyph(Glyphs.more, c.muted),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Stroke extends StatelessWidget {
  const _Stroke(this.width, this.dash, this.color);

  final double width;
  final String dash;
  final Color color;

  @override
  Widget build(BuildContext context) =>
      CustomPaint(size: const Size(18, 12), painter: _StrokePainter(width, dash, color));
}

class _StrokePainter extends CustomPainter {
  const _StrokePainter(this.width, this.dash, this.color);

  final double width;
  final String dash;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..strokeWidth = width;
    final y = size.height / 2;
    final (on, off) = switch (dash) {
      'dashed' => (5.0, 3.0),
      'dotted' => (2.0, 3.0),
      _ => (size.width, 1.0),
    };
    for (var x = 0.0; x < size.width; x += on + off) {
      canvas.drawLine(Offset(x, y), Offset((x + on).clamp(0, size.width), y), paint);
    }
  }

  @override
  bool shouldRepaint(_StrokePainter old) =>
      old.width != width || old.dash != dash || old.color != color;
}
