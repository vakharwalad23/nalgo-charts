import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../setup.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';

/// What is known of the chart pattern the reader picked.
class PatternCard extends StatelessWidget {
  /// A card; empty while no pattern is picked.
  const PatternCard({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final pattern = deck.pattern;
    if (pattern == null) {
      return const SizedBox.shrink();
    }
    final broke = pattern.direction;
    final facts = [
      (words('pattern.stage'), words('pattern.stage.${pattern.stage.wire}')),
      broke == null
          ? (words('pattern.points'), words('pattern.way.${pattern.expected.name}'))
          : (words('pattern.broke'), words('pattern.way.${broke.name}')),
      (words('pattern.quality'), words('pattern.quality.value', {'quality': pattern.quality})),
      (words('pattern.size'), words('pattern.size.${pattern.scale.wire}')),
      if (pattern.breakout case final price?) (words('pattern.breakout'), price),
      if (pattern.target case final price?) (words('pattern.target'), price),
      if (pattern.invalidation case final price?) (words('pattern.invalidation'), price),
    ];
    // A pattern the app names itself keeps the engine's word otherwise
    final name = words.own['pattern.kind.${pattern.kind}'] ?? pattern.label;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: words('pattern', {'name': name}),
      child: UiFloat(
        padding: const EdgeInsets.fromLTRB(
          ChartSpace.md,
          ChartSpace.xs,
          ChartSpace.xs,
          ChartSpace.md,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: ChartSpace.xs,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    name,
                    style: TextStyle(
                      color: c.text,
                      fontSize: ChartFont.md,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                UiIcon(Glyphs.close, words('pattern.close'), deck.clearPattern),
              ],
            ),
            for (final (fact, value) in facts)
              MergeSemantics(
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        fact,
                        style: TextStyle(color: c.muted, fontSize: ChartFont.sm),
                      ),
                    ),
                    Text(
                      value,
                      style: TextStyle(
                        color: c.text,
                        fontSize: ChartFont.sm,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                    const SizedBox(width: ChartSpace.xs),
                  ],
                ),
              ),
            if (deck.has(ChartPlugin.drawings))
              UiButton(words('pattern.copy'), deck.copyPattern, icon: Glyphs.copy),
          ],
        ),
      ),
    );
  }
}

/// Which chart patterns to show.
Future<void> openPatternSettings(BuildContext context) =>
    openDialog(context, (_) => const _PatternSettings());

class _PatternSettings extends StatefulWidget {
  const _PatternSettings();

  @override
  State<_PatternSettings> createState() => _PatternSettingsState();
}

class _PatternSettingsState extends State<_PatternSettings> {
  Set<ChartPatternScale>? _picked;
  int? _least;

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final sizes = _picked ?? deck.setup.patternSizes;
    final quality = _least ?? deck.setup.patternQuality;
    void show() {
      deck.change(
        deck.setup.copyWith(
          patternSizes: sizes,
          patternQuality: quality,
          parts: {...deck.setup.parts, ChartPart.patterns: true},
        ),
      );
      Navigator.of(context).pop();
    }

    return UiDialog(
      title: words('pattern.settings'),
      width: 400,
      actions: [
        UiButton(words('cancel'), () => Navigator.of(context).pop(), kind: UiKind.quiet),
        UiButton(words('pattern.settings.show'), sizes.isEmpty ? null : show, kind: UiKind.main),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            words('pattern.settings.about'),
            style: TextStyle(color: c.text, fontSize: ChartFont.md),
          ),
          UiHeading(words('pattern.size')),
          for (final size in ChartPatternScale.values)
            UiCheck(
              label: words('pattern.size.${size.wire}'),
              value: sizes.contains(size),
              onChanged: (on) =>
                  setState(() => _picked = on ? {...sizes, size} : ({...sizes}..remove(size))),
            ),
          if (sizes.isEmpty)
            Semantics(
              liveRegion: true,
              child: Text(
                words('pattern.settings.none'),
                style: TextStyle(color: c.downText, fontSize: ChartFont.sm),
              ),
            ),
          const SizedBox(height: ChartSpace.sm),
          UiSelect<int>(
            label: words('pattern.settings.least'),
            options: [
              for (var one = 1; one <= 10; one++)
                (one, words('pattern.quality.value', {'quality': one})),
            ],
            value: quality,
            onChanged: (one) => setState(() => _least = one),
          ),
        ],
      ),
    );
  }
}
