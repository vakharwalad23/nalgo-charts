import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../setup.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';

const String _start =
    'indicator "My indicator"\noverlay\n\n'
    'input length = 20 min 1 max 500\n\nplot sma(chart.close, length) "Average"\n';

const double _line = 20;

// Every line is as high as its number, whatever letters it holds
const StrutStyle _strut = StrutStyle(
  fontSize: ChartFont.sm,
  height: _line / ChartFont.sm,
  forceStrutHeight: true,
);

/// Writes an indicator in the indicator language and checks it while the reader types.
class ScriptEditor extends StatefulWidget {
  /// An editor of an indicator of the reader, or of a new one.
  const ScriptEditor({super.key, required this.own, required this.onBack});

  /// The indicator; null for a new one.
  final OwnIndicator? own;

  /// Goes back to the list.
  final VoidCallback onBack;

  @override
  State<ScriptEditor> createState() => _ScriptEditorState();
}

class _ScriptEditorState extends State<ScriptEditor> {
  late final TextEditingController _name = TextEditingController(text: widget.own?.name);
  late final TextEditingController _text = TextEditingController(
    text: widget.own?.source ?? _start,
  );
  List<ChartDiagnostic>? _found;
  bool _unnamed = false;
  bool _failed = false;
  bool _checking = false;
  bool _editing = false;
  Timer? _wait;
  int _turn = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_turn == 0) {
      unawaited(_check());
    }
  }

  @override
  void dispose() {
    _wait?.cancel();
    _name.dispose();
    _text.dispose();
    super.dispose();
  }

  void _typed(String _) {
    setState(() {});
    _wait?.cancel();
    _wait = Timer(const Duration(milliseconds: 400), () => unawaited(_check()));
  }

  Future<void> _check() async {
    _wait?.cancel();
    final turn = ++_turn;
    final deck = ChartUi.of(context).deck;
    _checking = true;
    List<ChartDiagnostic>? found;
    try {
      found = (await deck.check(_text.text))?.diagnostics;
    } on Object catch (error, stack) {
      deck.onError?.call(error, stack);
    }
    if (mounted && turn == _turn) {
      setState(() {
        _checking = false;
        _failed = found == null;
        _found = found;
      });
    }
  }

  Future<void> _save() async {
    final name = _name.text.trim();
    setState(() => _unnamed = name.isEmpty);
    await _check();
    if (!mounted || name.isEmpty || _found == null || _found!.any((one) => one.isError)) {
      return;
    }
    ChartUi.of(context).deck.saveOwn(name, _text.text, id: widget.own?.id);
    widget.onBack();
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (c, words) = (ui.colors, ui.words);
    final found = _found;
    final lines = '\n'.allMatches(_text.text).length + 1;
    final bad = {
      for (final one in found ?? const <ChartDiagnostic>[])
        if (one.isError) one.line,
    };
    const code = TextStyle(
      fontFamily: 'monospace',
      fontFamilyFallback: ['Menlo', 'Consolas', 'Courier New'],
      fontSize: ChartFont.sm,
      height: _line / ChartFont.sm,
    );
    return UiDialog(
      title: words('script.title'),
      width: 680,
      onBack: widget.onBack,
      actions: [
        UiButton(words('script.check'), _check),
        UiButton(words('script.save'), _save, kind: UiKind.main),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: ChartSpace.sm,
        children: [
          UiField(
            label: words('script.name'),
            controller: _name,
            error: _unnamed ? words('script.name.error') : null,
          ),
          UiLabelled(
            label: words('script.text'),
            child: Container(
              constraints: const BoxConstraints(minHeight: 240),
              padding: const EdgeInsets.all(ChartSpace.sm),
              decoration: BoxDecoration(
                color: c.field,
                borderRadius: BorderRadius.circular(ChartRadius.sm),
                border: Border.all(color: _editing ? c.focus : c.edge, width: _editing ? 2 : 1),
              ),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: ChartSpace.sm,
                children: [
                  ExcludeSemantics(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.end,
                      children: [
                        for (var i = 1; i <= lines; i++)
                          Text(
                            '$i',
                            strutStyle: _strut,
                            style: code.copyWith(color: bad.contains(i) ? c.downText : c.muted),
                          ),
                      ],
                    ),
                  ),
                  Expanded(
                    // A line keeps its number beside it, so none wraps
                    child: SingleChildScrollView(
                      scrollDirection: Axis.horizontal,
                      child: SizedBox(
                        width: _width(code),
                        child: Semantics(
                          label: words('script.text'),
                          child: Focus(
                            canRequestFocus: false,
                            skipTraversal: true,
                            onFocusChange: (on) => setState(() => _editing = on),
                            child: TextField(
                              controller: _text,
                              maxLines: null,
                              minLines: 10,
                              autocorrect: false,
                              // An iPhone would turn the quotes around a title into curly ones
                              smartQuotesType: SmartQuotesType.disabled,
                              smartDashesType: SmartDashesType.disabled,
                              enableSuggestions: false,
                              onChanged: _typed,
                              style: code.copyWith(color: c.text),
                              strutStyle: _strut,
                              decoration: const InputDecoration(
                                filled: false,
                                isCollapsed: true,
                                contentPadding: EdgeInsets.zero,
                                border: InputBorder.none,
                                enabledBorder: InputBorder.none,
                                focusedBorder: InputBorder.none,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
          Semantics(
            liveRegion: true,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (text, wrong) in [
                  if (_checking && found == null) (words('script.checking'), false),
                  if (_failed) (words('indicators.unavailable'), true),
                  if (found != null && found.isEmpty) (words('script.ok'), false),
                  for (final one in found ?? const <ChartDiagnostic>[])
                    (
                      words(one.isError ? 'script.error' : 'script.warning', {
                        'line': one.line ?? 1,
                        'message': one.message,
                      }),
                      one.isError,
                    ),
                ])
                  Text(
                    text,
                    style: TextStyle(color: wrong ? c.downText : c.muted, fontSize: ChartFont.sm),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  double _width(TextStyle code) {
    final longest = _text.text.split('\n').map((line) => line.length).reduce(math.max);
    // A character of a monospace face is about 0.62 of its size wide
    return math.max(560, (longest + 4) * ChartFont.sm * 0.62);
  }
}
