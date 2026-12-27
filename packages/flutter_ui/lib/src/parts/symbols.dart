import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../source.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';

/// Finds a symbol and shows it.
Future<void> openSymbols(BuildContext context) async {
  final ui = ChartUi.of(context);
  final picked = await _find(context, ui.words('symbol.title'));
  if (picked != null) {
    ui.deck.open(picked);
  }
}

/// Finds a symbol and compares it with the one on show.
Future<void> openCompare(BuildContext context) async {
  final ui = ChartUi.of(context);
  final picked = await _find(context, ui.words('compare.title'));
  if (picked != null) {
    ui.deck.compare(picked);
  }
}

Future<ChartSymbol?> _find(BuildContext context, String title) =>
    openDialog(context, (_) => _Search(title: title));

class _Search extends StatefulWidget {
  const _Search({required this.title});

  final String title;

  @override
  State<_Search> createState() => _SearchState();
}

class _SearchState extends State<_Search> {
  final TextEditingController _text = TextEditingController();
  List<ChartSymbol>? _found;
  bool _failed = false;
  Timer? _wait;
  int _turn = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_turn == 0) {
      unawaited(_ask());
    }
  }

  @override
  void dispose() {
    _wait?.cancel();
    _text.dispose();
    super.dispose();
  }

  void _typed(String _) {
    _wait?.cancel();
    _wait = Timer(const Duration(milliseconds: 200), () => unawaited(_ask()));
  }

  Future<void> _ask() async {
    final turn = ++_turn;
    final deck = ChartUi.of(context).deck;
    List<ChartSymbol>? found;
    try {
      found = await deck.source.search!(_text.text.trim());
    } on Object catch (error, stack) {
      deck.onError?.call(error, stack);
    }
    // An answer to an older text would replace the newer one
    if (mounted && turn == _turn) {
      setState(() {
        _failed = found == null;
        _found = found ?? _found;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (c, words) = (ui.colors, ui.words);
    final found = _found;
    final note = _failed
        ? words('symbol.failed')
        : (found?.isEmpty ?? false)
        ? words('symbol.none')
        : null;
    return UiDialog(
      title: widget.title,
      width: 440,
      height: 480,
      scrolls: false,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: ChartSpace.sm,
        children: [
          UiField(
            label: words('symbol.query'),
            controller: _text,
            icon: Glyphs.search,
            autofocus: true,
            onChanged: _typed,
            onSubmitted: (_) {
              if (found != null && found.isNotEmpty) {
                Navigator.of(context).pop(found.first);
              }
            },
          ),
          if (note != null)
            Semantics(
              liveRegion: true,
              child: Text(
                note,
                style: TextStyle(color: c.muted, fontSize: ChartFont.md),
              ),
            ),
          Expanded(
            child: ListView.builder(
              itemCount: found?.length ?? 0,
              itemBuilder: (context, i) {
                final one = found![i];
                return UiTap(
                  label: one.name.isEmpty ? one.label : '${one.label}, ${one.name}',
                  tooltip: false,
                  onTap: () => Navigator.of(context).pop(one),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: ChartSizes.touch),
                    child: Row(
                      spacing: ChartSpace.sm,
                      children: [
                        const SizedBox(width: ChartSpace.xxs),
                        Text(
                          one.label,
                          style: TextStyle(
                            color: c.text,
                            fontSize: ChartFont.md,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        Expanded(
                          child: Text(
                            one.name,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(color: c.muted, fontSize: ChartFont.sm),
                          ),
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
