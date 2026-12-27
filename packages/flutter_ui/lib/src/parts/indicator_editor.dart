import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../look.dart';
import '../setup.dart';
import 'color_picker.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';
import 'skeleton.dart';

/// The inputs and colors of an indicator on the chart.
class IndicatorEditor extends StatefulWidget {
  /// An editor.
  const IndicatorEditor({super.key, required this.shown, required this.onBack});

  /// The indicator.
  final ShownIndicator shown;

  /// Goes back to the list.
  final VoidCallback onBack;

  @override
  State<IndicatorEditor> createState() => _IndicatorEditorState();
}

typedef _Input = ({
  String name,
  String kind,
  Object? start,
  num? min,
  num? max,
  List<String> choices,
});

class _IndicatorEditorState extends State<IndicatorEditor> {
  List<_Input>? _inputs;
  List<({String title, String? color})> _plots = const [];
  final Map<String, TextEditingController> _texts = {};
  late Map<String, Object?> _values = {...widget.shown.inputs};
  late List<String?> _colors = [...widget.shown.colors];
  final Set<String> _wrong = {};

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_inputs == null) {
      unawaited(_read());
    }
  }

  @override
  void dispose() {
    for (final text in _texts.values) {
      text.dispose();
    }
    super.dispose();
  }

  Future<void> _read() async {
    final deck = ChartUi.of(context).deck;
    Map<String, Object?>? summary;
    try {
      summary = (await deck.check(deck.indicatorSource(widget.shown.id) ?? ''))?.summary;
    } on Object catch (error, stack) {
      deck.onError?.call(error, stack);
    }
    if (!mounted) {
      return;
    }
    List<Map<String, Object?>> rows(String key) => [
      ...?(summary?[key] as List<Object?>?)?.whereType<Map<String, Object?>>(),
    ];
    setState(() {
      _inputs = [
        for (final one in rows('inputs'))
          (
            name: '${one['name']}',
            kind: '${one['ty']}',
            start: one['default'],
            min: _number(one['min']),
            max: _number(one['max']),
            choices: [...?(one['choices'] as List<Object?>?)?.whereType<String>()],
          ),
      ];
      _plots = [
        for (final one in rows('plots')) (title: '${one['title']}', color: one['color'] as String?),
      ];
      for (final one in _inputs!) {
        _texts[one.name] = TextEditingController(text: _plain(_values[one.name] ?? one.start));
      }
    });
  }

  // Every number of the engine is a double, and 20.0 reads as 20
  String _plain(Object? value) =>
      value is double && value == value.roundToDouble() ? '${value.toInt()}' : '$value';

  num? _number(Object? value) => value is num ? value : num.tryParse('${value ?? ''}');

  bool _isNumber(_Input one) => one.kind == 'number' || one.kind == 'percent';

  void _save() {
    final inputs = <String, Object?>{};
    _wrong.clear();
    for (final one in _inputs ?? const <_Input>[]) {
      final typed = one.kind != 'bool' && one.kind != 'color' && one.choices.isEmpty;
      final text = _texts[one.name]!.text.trim();
      final value = !typed
          ? _values[one.name] ?? one.start
          : _isNumber(one)
          ? num.tryParse(text)
          : text;
      if (value == null ||
          value is num &&
              ((one.min != null && value < one.min!) || (one.max != null && value > one.max!))) {
        _wrong.add(one.name);
      } else if (value != (_isNumber(one) ? _number(one.start) : one.start)) {
        inputs[one.name] = value;
      }
    }
    if (_wrong.isNotEmpty) {
      return setState(() {});
    }
    ChartUi.of(context).deck.setIndicator(widget.shown.copyWith(inputs: inputs, colors: _colors));
    widget.onBack();
  }

  void _reset() => setState(() {
    _values = {};
    _colors = const [];
    _wrong.clear();
    for (final one in _inputs ?? const <_Input>[]) {
      _texts[one.name]!.text = _plain(one.start);
    }
  });

  void _color(int at, Color? color) => setState(() {
    _colors = [
      for (var i = 0; i < _plots.length; i++)
        if (i == at)
          color == null ? null : hexOf(color)
        else
          i < _colors.length ? _colors[i] : null,
    ];
  });

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, words) = (ui.deck, ui.words);
    final inputs = _inputs;
    final fields = [
      for (final one in inputs ?? const <_Input>[]) _field(ui, one),
      for (final (i, plot) in _plots.indexed)
        // A plot whose color follows its values has none to set
        if (plot.color case final color?)
          UiColorField(
            label: plot.title,
            color:
                parseHex(i < _colors.length ? _colors[i] : null) ??
                parseHex(color) ??
                ui.colors.accent,
            changed: i < _colors.length && _colors[i] != null,
            onChanged: (next) => _color(i, next),
          ),
    ];
    return UiDialog(
      title: deck.indicatorName(widget.shown.id),
      onBack: widget.onBack,
      actions: [
        UiButton(words('indicators.reset'), inputs == null ? null : _reset, kind: UiKind.quiet),
        UiButton(words('save'), inputs == null ? null : _save, kind: UiKind.main),
      ],
      child: inputs == null
          ? const SizedBox(height: 160, child: ChartSkeleton(rows: true))
          : fields.isEmpty
          ? Text(
              words('indicators.noinputs'),
              style: TextStyle(color: ui.colors.muted, fontSize: ChartFont.md),
            )
          : UiColumns(children: fields),
    );
  }

  Widget _field(ChartUi ui, _Input one) {
    final now = _values[one.name] ?? one.start;
    void set(Object? value) => setState(() => _values = {..._values, one.name: value});
    if (one.kind == 'bool') {
      return UiCheck(label: one.name, value: now == true, onChanged: set);
    }
    if (one.kind == 'color') {
      return UiColorField(
        label: one.name,
        color: parseHex(now) ?? ui.colors.accent,
        changed: now != one.start,
        onChanged: (color) => set(color == null ? one.start : hexOf(color)),
      );
    }
    if (one.choices.isNotEmpty) {
      return UiSelect<String>(
        label: one.name,
        options: [for (final choice in one.choices) (choice, choice)],
        value: '$now',
        onChanged: set,
      );
    }
    return UiField(
      label: one.name,
      controller: _texts[one.name]!,
      number: _isNumber(one),
      onSubmitted: (_) => _save(),
      error: !_wrong.contains(one.name)
          ? null
          : one.min != null && one.max != null
          ? ui.words('input.range', {'min': _plain(one.min), 'max': _plain(one.max)})
          : ui.words('input.number'),
    );
  }
}
