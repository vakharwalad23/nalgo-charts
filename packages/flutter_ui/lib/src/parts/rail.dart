import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import 'controls.dart';
import 'drawing.dart';
import 'forms.dart';
import 'scope.dart';

/// The magnet after this one, as a button that goes round picks it.
ChartMagnet nextMagnet(ChartMagnet now) =>
    ChartMagnet.values[(now.index + 1) % ChartMagnet.values.length];

/// The drawing tools down the side of a chart: a button per group with the tool last used from it.
class DrawingRail extends StatefulWidget {
  /// A rail.
  const DrawingRail({super.key});

  @override
  State<DrawingRail> createState() => _DrawingRailState();
}

class _DrawingRailState extends State<DrawingRail> {
  final Map<String, String> _last = {};

  Future<void> _use(String group, String tool) {
    setState(() => _last[group] = tool);
    return useTool(context, tool);
  }

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final (deck, words) = (ui.deck, ui.words);
    final magnet = deck.setup.magnet;
    final (any, one) = (deck.drawings.isNotEmpty, deck.selected != null);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: words('draw.tools'),
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(ChartSpace.xxs),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            UiIcon(
              Glyphs.pointer,
              words('draw.pointer'),
              () => deck.pickTool(null),
              on: deck.tool == null,
            ),
            for (final (group, tools) in toolGroups) _group(ui, group, tools),
            Container(
              width: ChartSizes.icon,
              height: 1,
              margin: const EdgeInsets.symmetric(vertical: ChartSpace.xs),
              color: ui.colors.line,
            ),
            UiIcon(
              Glyphs.magnet,
              words('magnet.next.${nextMagnet(magnet).name}'),
              () => deck.change(deck.setup.copyWith(magnet: nextMagnet(magnet))),
              on: magnet != ChartMagnet.off,
            ),
            UiIcon(
              deck.hidden ? Glyphs.hidden : Glyphs.shown,
              words(deck.hidden ? 'draw.show' : 'draw.hide'),
              any ? deck.toggleHidden : null,
              on: deck.hidden,
            ),
            UiIcon(
              deck.allLocked ? Glyphs.locked : Glyphs.unlocked,
              words(deck.allLocked ? 'draw.unlock' : 'draw.lock'),
              any ? deck.toggleLocked : null,
              on: deck.allLocked,
            ),
            UiIcon(Glyphs.copy, words('draw.copy'), one ? deck.copyDrawing : null),
            UiIcon(Glyphs.paste, words('draw.paste'), deck.pasteDrawing),
            UiIcon(Glyphs.clear, words('draw.clear'), any ? () => clearDrawings(context) : null),
          ],
        ),
      ),
    );
  }

  Widget _group(ChartUi ui, String group, List<String> tools) {
    final words = ui.words;
    final held = ui.deck.tool;
    final on = tools.contains(held);
    final shown = on ? held! : _last[group] ?? tools.first;
    final ink = on ? ui.colors.accentText : ui.colors.muted;
    final picture = UiGlyph(toolFacts[shown]!.glyph, ink, size: 18);
    List<UiEntry?> entries() => [
      for (final tool in tools)
        UiEntry(
          words('tool.$tool'),
          () => _use(group, tool),
          checked: tool == held,
          picture: UiGlyph(toolFacts[tool]!.glyph, ui.colors.muted, size: 18),
        ),
    ];
    // A finger would miss the narrow arrow, so there the whole button opens the menu
    if (ui.touch) {
      return UiMenu(
        label: words('group.more', {'group': words('group.$group')}),
        square: true,
        entries: entries,
        child: picture,
      );
    }
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        UiTap(
          label: words('tool.$shown'),
          square: true,
          toggled: on,
          color: on ? ui.colors.accentSoft : null,
          onTap: () => on ? ui.deck.pickTool(null) : _use(group, shown),
          child: picture,
        ),
        UiMenu(
          label: words('group.more', {'group': words('group.$group')}),
          entries: entries,
          child: UiGlyph(Glyphs.aside, ui.colors.muted, size: 14),
        ),
      ],
    );
  }
}

/// Every drawing tool by group in a sheet from the foot of the screen, for a phone.
Future<void> openToolSheet(BuildContext context) async {
  final ui = ChartUi.of(context);
  final picked = await showModalBottomSheet<String>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    useSafeArea: true,
    sheetAnimationStyle: still(context) ? AnimationStyle.noAnimation : null,
    builder: (context) => ui.over(const _ToolSheet()),
  );
  if (picked != null && context.mounted) {
    await useTool(context, picked);
  }
}

class _ToolSheet extends StatelessWidget {
  const _ToolSheet();

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final words = ui.words;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: words('draw.pick'),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(ChartSpace.md, 0, ChartSpace.md, ChartSpace.lg),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (group, tools) in toolGroups) ...[
                UiHeading(words('group.$group')),
                Wrap(
                  spacing: ChartSpace.xs,
                  runSpacing: ChartSpace.xs,
                  children: [
                    for (final tool in tools)
                      UiTap(
                        label: words('tool.$tool'),
                        tooltip: false,
                        selected: tool == ui.deck.tool,
                        color: tool == ui.deck.tool ? ui.colors.accentSoft : ui.colors.field,
                        radius: ChartRadius.sm,
                        onTap: () => Navigator.of(context).pop(tool),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: ChartSpace.sm),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            spacing: ChartSpace.xs,
                            children: [
                              UiGlyph(toolFacts[tool]!.glyph, ui.colors.muted, size: 18),
                              Flexible(
                                child: Text(
                                  words('tool.$tool'),
                                  style: TextStyle(color: ui.colors.text, fontSize: ChartFont.sm),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                  ],
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
