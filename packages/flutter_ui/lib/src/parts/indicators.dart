import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../setup.dart';
import 'controls.dart';
import 'forms.dart';
import 'indicator_editor.dart';
import 'scope.dart';
import 'script_editor.dart';

/// Opens the indicators: those on the chart, the reader's own and the built-in ones.
Future<void> openIndicators(BuildContext context) => openDialog(context, (_) => const _Dialog());

class _Dialog extends StatefulWidget {
  const _Dialog();

  @override
  State<_Dialog> createState() => _DialogState();
}

class _DialogState extends State<_Dialog> {
  final TextEditingController _query = TextEditingController();

  // The page on top of the list: the settings of an indicator, or the text of one
  ({String? id, bool text})? _page;

  @override
  void dispose() {
    _query.dispose();
    super.dispose();
  }

  void _open(String? id, {bool text = false}) => setState(() => _page = (id: id, text: text));

  void _list() => setState(() => _page = null);

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, words) = (ui.deck, ui.words);
    final page = _page;
    final shown = deck.setup.indicators.where((one) => one.id == page?.id).firstOrNull;
    if (page != null && page.text) {
      return ScriptEditor(
        key: ValueKey(page.id),
        own: deck.setup.own.where((one) => one.id == page.id).firstOrNull,
        onBack: _list,
      );
    }
    if (shown != null) {
      return IndicatorEditor(key: ValueKey(shown.id), shown: shown, onBack: _list);
    }
    return UiDialog(
      title: words('indicators'),
      height: 680,
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: _overview(ui)),
    );
  }

  List<Widget> _overview(ChartUi ui) {
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final setup = deck.setup;
    final full = setup.indicators.length >= maxIndicators;
    final asked = _query.text.trim().toLowerCase();
    final found = [
      for (final one in builtInIndicators)
        if ('${one.id} ${one.name} ${deck.indicatorName(one.id)}'.toLowerCase().contains(asked))
          one,
    ];
    Widget note(String text, {bool bad = false}) => Text(
      text,
      style: TextStyle(color: bad ? c.downText : c.muted, fontSize: ChartFont.sm),
    );
    bool on(String id) => setup.indicators.any((one) => one.id == id);
    Widget add(String id, String name) => on(id)
        ? UiIcon(
            Glyphs.check,
            words('indicators.remove', {'name': name}),
            () => deck.removeIndicator(id),
            on: true,
          )
        : UiIcon(
            Glyphs.add,
            words('indicators.add', {'name': name}),
            full ? null : () => deck.addIndicator(id),
          );
    return [
      if (deck.indicatorsFailed)
        Row(
          spacing: ChartSpace.sm,
          children: [
            Expanded(child: note(words('indicators.unavailable'), bad: true)),
            UiButton(words('chart.retry'), deck.retryIndicators),
          ],
        ),
      UiHeading(words('indicators.on')),
      if (setup.indicators.isEmpty) note(words('indicators.none')),
      for (final one in setup.indicators)
        _Row(
          name: deck.indicatorName(one.id),
          faint: !one.visible,
          problem: deck.problems[one.id],
          actions: (name) => [
            UiIcon(Glyphs.settings, words('indicators.edit', {'name': name}), () => _open(one.id)),
            UiIcon(
              one.visible ? Glyphs.shown : Glyphs.hidden,
              words(one.visible ? 'indicators.hide' : 'indicators.show', {'name': name}),
              () => deck.setIndicator(one.copyWith(visible: !one.visible)),
            ),
            UiIcon(
              Glyphs.close,
              words('indicators.remove', {'name': name}),
              () => deck.removeIndicator(one.id),
            ),
          ],
        ),
      if (full) note(words('indicators.limit', {'count': maxIndicators})),
      UiHeading(words('indicators.own')),
      if (setup.own.isEmpty) note(words('indicators.own.none')),
      for (final one in setup.own)
        _Row(
          name: one.name,
          actions: (name) => [
            UiIcon(
              Glyphs.code,
              words('indicators.code', {'name': name}),
              () => _open(one.id, text: true),
            ),
            UiIcon(Glyphs.remove, words('indicators.delete', {'name': name}), () => _delete(one)),
            add(one.id, name),
          ],
        ),
      Align(
        alignment: AlignmentDirectional.centerStart,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: ChartSpace.sm),
          child: UiButton(
            words('indicators.new'),
            () => _open(null, text: true),
            icon: Glyphs.code,
          ),
        ),
      ),
      UiHeading(words('indicators.all')),
      UiField(
        label: words('indicators.find'),
        controller: _query,
        icon: Glyphs.search,
        onChanged: (_) => setState(() {}),
      ),
      const SizedBox(height: ChartSpace.sm),
      if (found.isEmpty) note(words('indicators.unmatched')),
      for (final one in found)
        _Row(
          name: deck.indicatorName(one.id),
          about: words.own['indicator.${one.id}.about'] ?? one.description,
          actions: (name) => [add(one.id, name)],
        ),
    ];
  }

  Future<void> _delete(OwnIndicator one) async {
    final ui = ChartUi.of(context);
    final sure = await confirm(
      context,
      title: ui.words('indicators.delete', {'name': one.name}),
      effect: ui.words('indicators.delete.effect', {'name': one.name}),
      yes: ui.words('indicators.delete', {'name': one.name}),
      kind: UiKind.down,
    );
    if (sure) {
      ui.deck.removeOwn(one.id);
    }
  }
}

class _Row extends StatelessWidget {
  const _Row({
    required this.name,
    required this.actions,
    this.about,
    this.problem,
    this.faint = false,
  });

  final String name;
  final List<Widget> Function(String name) actions;
  final String? about;
  final String? problem;
  final bool faint;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    final under = problem ?? about;
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: ChartSizes.touch),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  name,
                  style: TextStyle(color: faint ? c.muted : c.text, fontSize: ChartFont.md),
                ),
                if (under != null)
                  Text(
                    under,
                    style: TextStyle(
                      color: problem == null ? c.muted : c.downText,
                      fontSize: ChartFont.xs,
                    ),
                  ),
              ],
            ),
          ),
          ...actions(name),
        ],
      ),
    );
  }
}
