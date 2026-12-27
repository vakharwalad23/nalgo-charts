import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../look.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';

/// Asks for a color; null when the reader left. A null color inside takes the reader's own away,
/// which is offered when `changed`.
Future<({Color? color})?> pickColor(
  BuildContext context, {
  required String title,
  required Color color,
  bool changed = false,
}) => openDialog(context, (_) => _Picker(title: title, color: color, changed: changed));

class _Picker extends StatefulWidget {
  const _Picker({required this.title, required this.color, required this.changed});

  final String title;
  final Color color;
  final bool changed;

  @override
  State<_Picker> createState() => _PickerState();
}

class _PickerState extends State<_Picker> {
  late double _alpha = widget.color.a;
  late final TextEditingController _text = TextEditingController(
    text: hexOf(widget.color.withValues(alpha: 1)),
  );
  bool _wrong = false;

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  Color? get _typed {
    final text = _text.text.trim();
    final hex = text.startsWith('#') ? text : '#$text';
    return hex.length == 7 ? parseHex(hex) : null;
  }

  void _use() {
    final typed = _typed;
    if (typed == null) {
      setState(() => _wrong = true);
    } else {
      Navigator.of(context).pop((color: typed.withValues(alpha: _alpha)));
    }
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final now = _typed;
    return UiDialog(
      title: widget.title,
      width: 360,
      actions: [
        if (widget.changed)
          UiButton(
            ui.words('color.default'),
            () => Navigator.of(context).pop((color: null)),
            kind: UiKind.quiet,
          ),
        UiButton(ui.words('color.use'), _use, kind: UiKind.main),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            children: [
              for (final hex in colorSwatches)
                UiTap(
                  label: ui.words('color.swatch', {'color': hex}),
                  selected: parseHex(hex) == now,
                  onTap: () => setState(() {
                    _text.text = hex;
                    _wrong = false;
                  }),
                  child: Padding(
                    padding: const EdgeInsets.all(ChartSpace.xs),
                    child: _Sample(parseHex(hex)!, on: parseHex(hex) == now),
                  ),
                ),
            ],
          ),
          const SizedBox(height: ChartSpace.sm),
          UiField(
            label: ui.words('color.hex'),
            controller: _text,
            error: _wrong ? ui.words('color.hex.error') : null,
            onChanged: (_) => setState(() => _wrong = false),
            onSubmitted: (_) => _use(),
          ),
          const SizedBox(height: ChartSpace.sm),
          UiLabelled(
            label: '${ui.words('color.opacity')} ${(_alpha * 100).round()}%',
            child: Slider(
              value: _alpha,
              divisions: 20,
              semanticFormatterCallback: (value) =>
                  '${ui.words('color.opacity')} ${(value * 100).round()}%',
              onChanged: (value) => setState(() => _alpha = value),
            ),
          ),
        ],
      ),
    );
  }
}

class _Sample extends StatelessWidget {
  const _Sample(this.color, {this.on = false});

  final Color color;
  final bool on;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return Container(
      width: 28,
      height: 24,
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(ChartRadius.xs),
        border: Border.all(color: on ? c.focus : c.edge, width: on ? 3 : 1),
      ),
    );
  }
}

/// A color with its name, which opens the picker.
class UiColorField extends StatelessWidget {
  /// A color; `changed` tells it is the reader's own.
  const UiColorField({
    super.key,
    required this.label,
    required this.color,
    required this.changed,
    required this.onChanged,
  });

  /// Its name.
  final String label;

  /// The color shown now.
  final Color color;

  /// Whether the reader picked it.
  final bool changed;

  /// Takes the new color, or null for the default one.
  final ValueChanged<Color?> onChanged;

  Future<void> _pick(BuildContext context) async {
    final picked = await pickColor(context, title: label, color: color, changed: changed);
    if (picked != null) {
      onChanged(picked.color);
    }
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    return UiTap(
      label: ui.words('color.field', {'name': label, 'color': hexOf(color)}),
      tooltip: false,
      onTap: () => _pick(context),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: ChartSizes.touch),
        child: Row(
          spacing: ChartSpace.sm,
          children: [
            Expanded(
              child: Text(
                label,
                style: TextStyle(color: ui.colors.text, fontSize: ChartFont.md),
              ),
            ),
            if (changed)
              Text(
                hexOf(color),
                style: TextStyle(color: ui.colors.muted, fontSize: ChartFont.xs),
              ),
            _Sample(color),
          ],
        ),
      ),
    );
  }
}
