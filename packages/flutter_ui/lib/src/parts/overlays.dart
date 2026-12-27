import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../deck.dart';
import 'controls.dart';
import 'indicators.dart';
import 'scope.dart';

/// The compared symbols and the indicators that did not draw, over the top of the chart.
class ChartNotes extends StatelessWidget {
  /// Notes.
  const ChartNotes({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    Widget text(String text, Color color) => Flexible(
      child: Text(
        text,
        style: TextStyle(color: color, fontSize: ChartFont.xs),
      ),
    );
    return Wrap(
      spacing: ChartSpace.xs,
      runSpacing: ChartSpace.xs,
      children: [
        if (deck.has(ChartPlugin.compare))
          for (final one in deck.setup.compared)
            UiFloat(
              padding: const EdgeInsetsDirectional.only(start: ChartSpace.sm),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: ChartSpace.xs,
                children: [
                  Container(width: 8, height: 8, color: deck.comparedColor(one.id)),
                  if (deck.comparedFailed.contains(one.id))
                    text(words('compare.failed', {'symbol': one.label}), c.downText)
                  else
                    text(one.label, c.text),
                  UiIcon(
                    Glyphs.close,
                    words('compare.remove', {'symbol': one.label}),
                    () => deck.uncompare(one.id),
                  ),
                ],
              ),
            ),
        for (final MapEntry(:key, :value) in deck.problems.entries)
          UiFloat(
            padding: EdgeInsets.zero,
            child: UiTap(
              label: words('indicators.failed', {'name': deck.indicatorName(key), 'reason': value}),
              onTap: () => openIndicators(context),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: ChartSpace.sm),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: ChartSpace.xs,
                  children: [
                    UiGlyph(Glyphs.problem, c.downText),
                    text(deck.indicatorName(key), c.text),
                  ],
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// The buttons of a replay, and the hint to pick where it starts.
class ReplayBar extends StatelessWidget {
  /// A bar.
  const ReplayBar({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, words) = (ui.deck, ui.words);
    return deck.picking
        ? _Hint(words('replay.pick'), words('replay.cancel'), deck.stopReplay)
        : Semantics(
            container: true,
            explicitChildNodes: true,
            label: words('replay'),
            child: UiFloat(
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  UiIcon(Glyphs.previous, words('replay.back'), deck.backReplay),
                  UiIcon(
                    deck.playing ? Glyphs.pause : Glyphs.play,
                    words(deck.playing ? 'replay.pause' : 'replay.play'),
                    deck.playReplay,
                  ),
                  UiIcon(Glyphs.next, words('replay.next'), deck.stepReplay),
                  UiIcon(Glyphs.stop, words('replay.exit'), deck.stopReplay),
                ],
              ),
            ),
          );
  }
}

/// What the next press on the chart does while a tool is in hand or an order is being priced.
class PressHint extends StatelessWidget {
  /// A hint; empty while a press does nothing special.
  const PressHint({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, words) = (ui.deck, ui.words);
    if (deck.armed != null) {
      return _Hint(words('trade.pick'), words('cancel'), () => deck.arm(null));
    }
    final tool = deck.tool;
    if (tool == null) {
      return const SizedBox.shrink();
    }
    final presses = toolFacts[tool]!.presses;
    final key = switch (tool) {
      'path' || 'brush' => tool,
      _ when presses <= 2 => '$presses',
      _ => 'many',
    };
    return _Hint(
      words('draw.hint.$key', {'tool': words('tool.$tool'), 'count': presses}),
      words('draw.away'),
      () => deck.pickTool(null),
    );
  }
}

class _Hint extends StatelessWidget {
  const _Hint(this.text, this.away, this.onAway);

  final String text;
  final String away;
  final VoidCallback onAway;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return UiFloat(
      padding: const EdgeInsetsDirectional.only(start: ChartSpace.md),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: Semantics(
              liveRegion: true,
              child: Text(
                text,
                style: TextStyle(color: c.text, fontSize: ChartFont.sm),
              ),
            ),
          ),
          UiIcon(Glyphs.close, away, onAway),
        ],
      ),
    );
  }
}

/// What the chart has to say for a few seconds.
class ChartNotice extends StatelessWidget {
  /// A notice.
  const ChartNotice({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    return ValueListenableBuilder<String?>(
      valueListenable: ui.deck.notice,
      builder: (context, text, _) => Semantics(
        liveRegion: true,
        child: AnimatedSwitcher(
          duration: still(context) ? Duration.zero : ChartUiMotion.medium,
          child: text == null
              ? const SizedBox.shrink()
              : UiFloat(
                  key: ValueKey(text),
                  padding: const EdgeInsets.symmetric(
                    horizontal: ChartSpace.md,
                    vertical: ChartSpace.sm,
                  ),
                  child: Text(
                    text,
                    style: TextStyle(color: ui.colors.text, fontSize: ChartFont.sm),
                  ),
                ),
        ),
      ),
    );
  }
}

/// What stands in place of a chart without bars.
class ChartVacancy extends StatelessWidget {
  /// The reason there is no chart: nothing to show, or an error.
  const ChartVacancy({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final failed = deck.phase == ChartPhase.failed;
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(ChartSpace.lg),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: ChartSpace.sm,
          children: [
            Semantics(
              liveRegion: true,
              child: Text(
                failed
                    ? words('chart.error')
                    : words('chart.empty', {
                        'symbol': deck.symbol.label,
                        'timeframe': deck.setup.timeframe,
                      }),
                textAlign: TextAlign.center,
                style: TextStyle(
                  color: c.text,
                  fontSize: ChartFont.lg,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            Text(
              words(failed ? 'chart.error.hint' : 'chart.empty.hint'),
              textAlign: TextAlign.center,
              style: TextStyle(color: c.muted, fontSize: ChartFont.md),
            ),
            UiButton(words('chart.retry'), deck.retry),
          ],
        ),
      ),
    );
  }
}
