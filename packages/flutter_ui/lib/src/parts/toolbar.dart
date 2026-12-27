import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../deck.dart';
import '../setup.dart';
import 'controls.dart';
import 'drawing.dart';
import 'indicators.dart';
import 'patterns.dart';
import 'rail.dart';
import 'scope.dart';
import 'settings.dart';
import 'symbols.dart';

/// What the frame around a chart does for its toolbar; a null action has no button.
typedef ChartHost = ({
  bool railOpen,
  VoidCallback? onRail,
  bool fullScreen,
  VoidCallback? onFullScreen,
  VoidCallback? onImage,
});

/// The name of a chart type in the words and in a saved setup.
String typeName(ChartType type) => chartTypeNames[type.index];

/// The name of a price scale in the words.
String scaleKey(ChartScaleMode mode) => 'scale.${mode.name}';

List<UiEntry?> _types(ChartUi ui) => [
  for (final type in chartTypeOrder)
    if (type != ChartType.renko || ui.deck.has(ChartPlugin.renko))
      UiEntry(
        ui.words('type.${typeName(type)}'),
        () => ui.deck.change(ui.deck.setup.copyWith(type: type)),
        checked: type == ui.deck.setup.type,
        picture: UiGlyph(typeGlyphs[typeName(type)]!, ui.colors.muted, size: 18),
      ),
];

List<UiEntry?> _timeframes(ChartUi ui) => [
  for (final timeframe in ui.deck.timeframes)
    UiEntry(
      timeframe,
      () => ui.deck.change(ui.deck.setup.copyWith(timeframe: timeframe)),
      checked: timeframe == ui.deck.setup.timeframe,
    ),
];

/// The menu of price scales; `more` adds the way to the settings.
List<UiEntry?> scaleEntries(ChartUi ui) => [
  for (final mode in ChartScaleMode.values)
    UiEntry(
      ui.words(scaleKey(mode)),
      () => ui.deck.change(ui.deck.setup.copyWith(scale: mode)),
      checked: mode == ui.deck.setup.scale,
    ),
];

List<UiEntry?> _more(BuildContext context, ChartUi ui, ChartHost frame, {required bool narrow}) {
  final (deck, words) = (ui.deck, ui.words);
  final comparing = deck.has(ChartPlugin.compare) && deck.source.search != null;
  return [
    if (narrow) ...[
      UiEntry(words('tools.latest'), () => deck.chart?.resetView()),
      if (frame.onImage case final save?) UiEntry(words('tools.image'), save),
      if (frame.onFullScreen case final full?)
        UiEntry(words(frame.fullScreen ? 'tools.fullscreen.leave' : 'tools.fullscreen'), full),
      if (deck.has(ChartPlugin.drawings)) ...[
        UiEntry(words('tools.undo'), deck.undo),
        UiEntry(words('tools.redo'), deck.redo),
      ],
      if (comparing)
        UiEntry(
          words('tools.compare'),
          () => openCompare(context),
          enabled: deck.setup.compared.length < maxCompared,
        ),
      if (deck.has(ChartPlugin.replay)) UiEntry(words('tools.replay'), deck.pickReplay),
      null,
    ],
    for (final part in ChartPart.values)
      if (deck.offers(part))
        UiEntry(
          words('show.${part.name}'),
          () => deck.toggle(part),
          checked: deck.setup.shows(part) && deck.allows(part),
          enabled: deck.allows(part),
        ),
    if (deck.offers(ChartPart.patterns))
      UiEntry(
        words('pattern.settings'),
        () => openPatternSettings(context),
        enabled: deck.allows(ChartPart.patterns),
      ),
    if (deck.has(ChartPlugin.alerts)) ...[
      null,
      UiEntry(words('tools.alert'), deck.addAlert),
      for (final alert in deck.alerts)
        UiEntry(words('alert.remove', {'price': alert.price}), () => deck.removeAlert(alert.id)),
    ],
  ];
}

Widget _count(ChartUi ui, Glyph glyph, int count, Color ink, {double size = ChartSizes.icon}) =>
    Row(
      mainAxisSize: MainAxisSize.min,
      spacing: ChartSpace.xxs,
      children: [
        UiGlyph(glyph, ink, size: size),
        if (count > 0)
          Text(
            '$count',
            style: TextStyle(color: ink, fontSize: ChartFont.xs),
          ),
      ],
    );

/// The tools over a chart. Under [ChartLayout.phone] wide the less used ones move into its menu.
class ChartToolbar extends StatelessWidget {
  /// A toolbar.
  const ChartToolbar({super.key, required this.frame});

  /// What the frame around the chart can do.
  final ChartHost frame;

  @override
  Widget build(BuildContext context) =>
      LayoutBuilder(builder: (context, box) => _bar(context, narrow: box.maxWidth < 760));

  Widget _bar(BuildContext context, {required bool narrow}) {
    final ui = ChartUi.of(context);
    final (deck, c, words) = (ui.deck, ui.colors, ui.words);
    final setup = deck.setup;
    final ready = deck.phase == ChartPhase.ready;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: words('chart.tools'),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: ChartSpace.xs, vertical: ChartSpace.xxs),
        child: Row(
          children: [
            Expanded(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: [
                    const ChartSymbolButton(),
                    if (narrow)
                      UiMenu(
                        label: words('timeframe.change', {'timeframe': setup.timeframe}),
                        entries: () => _timeframes(ui),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: ChartSpace.sm),
                          child: Text(
                            setup.timeframe,
                            style: TextStyle(color: c.text, fontSize: ChartFont.md),
                          ),
                        ),
                      )
                    else
                      const TimeframeRow(),
                    UiMenu(
                      label: words('type.now', {'type': words('type.${typeName(setup.type)}')}),
                      square: true,
                      entries: () => _types(ui),
                      child: UiGlyph(typeGlyphs[typeName(setup.type)]!, c.muted, size: 18),
                    ),
                    if (deck.has(ChartPlugin.indicators))
                      UiTap(
                        label: words('indicators.count', {'count': setup.indicators.length}),
                        square: true,
                        onTap: () => openIndicators(context),
                        child: _count(ui, Glyphs.indicators, setup.indicators.length, c.muted),
                      ),
                    if (frame.onRail case final toggle?)
                      UiIcon(
                        Glyphs.draw,
                        words(frame.railOpen ? 'tools.drawings.hide' : 'tools.drawings.show'),
                        toggle,
                        on: frame.railOpen,
                      ),
                    if (!narrow) ...[
                      if (deck.has(ChartPlugin.compare) && deck.source.search != null)
                        UiIcon(
                          Glyphs.compare,
                          setup.compared.length < maxCompared
                              ? words('tools.compare')
                              : words('compare.limit', {'count': maxCompared}),
                          setup.compared.length < maxCompared ? () => openCompare(context) : null,
                        ),
                      if (deck.has(ChartPlugin.replay))
                        UiIcon(
                          Glyphs.replay,
                          words('tools.replay'),
                          ready ? deck.pickReplay : null,
                          on: deck.picking || deck.replaying,
                        ),
                      if (deck.has(ChartPlugin.drawings)) ...[
                        UiIcon(Glyphs.undo, words('tools.undo'), deck.undo),
                        UiIcon(Glyphs.redo, words('tools.redo'), deck.redo),
                      ],
                    ],
                  ],
                ),
              ),
            ),
            if (!narrow) ...[
              UiIcon(
                Glyphs.latest,
                words('tools.latest'),
                ready ? () => deck.chart?.resetView() : null,
              ),
              if (frame.onImage case final save?)
                UiIcon(Glyphs.image, words('tools.image'), ready ? save : null),
              if (frame.onFullScreen case final full?)
                UiIcon(
                  frame.fullScreen ? Glyphs.small : Glyphs.full,
                  words(frame.fullScreen ? 'tools.fullscreen.leave' : 'tools.fullscreen'),
                  full,
                ),
            ],
            UiIcon(Glyphs.settings, words('tools.settings'), () => openChartSettings(context)),
            UiMenu(
              label: words('tools.more'),
              square: true,
              enabled: ready,
              entries: () => _more(context, ui, frame, narrow: narrow),
              child: UiGlyph(Glyphs.more, c.muted),
            ),
          ],
        ),
      ),
    );
  }
}

/// The timeframes side by side.
class TimeframeRow extends StatelessWidget {
  /// A row.
  const TimeframeRow({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final now = ui.deck.setup.timeframe;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: ui.words('timeframe'),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final entry in _timeframes(ui).nonNulls)
            UiTap(
              label: entry.text,
              tooltip: false,
              selected: entry.text == now,
              color: entry.text == now ? ui.colors.accentSoft : null,
              onTap: entry.onTap,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: ChartSpace.sm),
                child: Text(
                  entry.text,
                  style: TextStyle(
                    color: entry.text == now ? ui.colors.accentText : ui.colors.muted,
                    fontSize: ChartFont.sm,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// The symbol on show; it opens the search when the app has one.
class ChartSymbolButton extends StatelessWidget {
  /// A button.
  const ChartSymbolButton({super.key});

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    final symbol = ui.deck.symbol;
    final text = Padding(
      padding: const EdgeInsets.symmetric(horizontal: ChartSpace.sm),
      child: Text(
        symbol.label,
        style: TextStyle(
          color: ui.colors.text,
          fontSize: ChartFont.md,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
    return ui.deck.source.search == null
        ? text
        : UiTap(
            label: ui.words('symbol.change', {'symbol': symbol.label}),
            onTap: () => openSymbols(context),
            child: text,
          );
  }
}

/// The picture of a phone's tool with its name under it.
class _Face extends StatelessWidget {
  const _Face(this.name, this.picture, {this.on = false});

  final String name;
  final Widget Function(Color ink) picture;
  final bool on;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return SizedBox(
      height: 52,
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: ChartSpace.xxs,
        children: [
          SizedBox(height: 22, child: Center(child: picture(on ? c.accentText : c.text))),
          Text(
            name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            textScaler: MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.3),
            style: TextStyle(color: on ? c.accentText : c.muted, fontSize: ChartFont.xs),
          ),
        ],
      ),
    );
  }
}

/// The tools of a phone under its chart: those of the chart, or of drawing while that is on.
class PhoneTools extends StatelessWidget {
  /// A row of tools.
  const PhoneTools({
    super.key,
    required this.frame,
    required this.drawing,
    required this.onDrawing,
  });

  /// What the frame around the chart can do.
  final ChartHost frame;

  /// Whether the drawing tools show.
  final bool drawing;

  /// Shows the drawing tools or puts them away.
  final ValueChanged<bool> onDrawing;

  @override
  Widget build(BuildContext context) {
    final ui = ChartUi.of(context);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: ui.words(drawing ? 'draw.tools' : 'chart.tools'),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: ui.colors.surface,
          border: Border(top: BorderSide(color: ui.colors.line)),
        ),
        child: LayoutBuilder(
          builder: (context, box) {
            final tools = drawing ? _drawing(context, ui) : _chart(context, ui);
            final room = box.maxWidth / tools.length;
            return SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  for (final tool in tools)
                    SizedBox(width: room < ChartSizes.touch ? ChartSizes.touch : room, child: tool),
                ],
              ),
            );
          },
        ),
      ),
    );
  }

  Widget _text(String text, Color ink) => Text(
    text,
    style: TextStyle(color: ink, fontSize: ChartFont.md, fontWeight: FontWeight.w600),
  );

  List<Widget> _chart(BuildContext context, ChartUi ui) {
    final (deck, words) = (ui.deck, ui.words);
    final setup = deck.setup;
    return [
      UiMenu(
        label: words('timeframe.change', {'timeframe': setup.timeframe}),
        entries: () => _timeframes(ui),
        child: _Face(words('row.interval'), (ink) => _text(setup.timeframe, ink)),
      ),
      UiMenu(
        label: words('type.now', {'type': words('type.${typeName(setup.type)}')}),
        entries: () => _types(ui),
        child: _Face(
          words('row.type'),
          (ink) => UiGlyph(typeGlyphs[typeName(setup.type)]!, ink, size: 20),
        ),
      ),
      if (deck.has(ChartPlugin.indicators))
        UiTap(
          label: words('indicators.count', {'count': setup.indicators.length}),
          onTap: () => openIndicators(context),
          child: _Face(
            words('row.indicators'),
            (ink) => _count(ui, Glyphs.indicators, setup.indicators.length, ink, size: 20),
          ),
        ),
      if (deck.has(ChartPlugin.drawings))
        UiTap(
          label: words('tools.drawings.show'),
          onTap: () => onDrawing(true),
          child: _Face(words('row.drawing'), (ink) => UiGlyph(Glyphs.draw, ink, size: 20)),
        ),
      UiTap(
        label: words('tools.settings'),
        onTap: () => openChartSettings(context),
        child: _Face(words('row.settings'), (ink) => UiGlyph(Glyphs.settings, ink, size: 20)),
      ),
      UiMenu(
        label: words('tools.more'),
        entries: () => _more(context, ui, frame, narrow: true),
        child: _Face(words('more'), (ink) => UiGlyph(Glyphs.more, ink, size: 20)),
      ),
    ];
  }

  List<Widget> _drawing(BuildContext context, ChartUi ui) {
    final (deck, words) = (ui.deck, ui.words);
    final (held, magnet) = (deck.tool, deck.setup.magnet);
    final (any, one) = (deck.drawings.isNotEmpty, deck.selected != null);
    return [
      UiTap(
        label: held == null
            ? words('draw.pick')
            : words('draw.pick.again', {'tool': words('tool.$held')}),
        onTap: () => openToolSheet(context),
        child: _Face(
          words('row.tools'),
          on: held != null,
          (ink) => UiGlyph(held == null ? Glyphs.draw : toolFacts[held]!.glyph, ink, size: 20),
        ),
      ),
      UiTap(
        label: words('tools.undo'),
        onTap: deck.undo,
        child: _Face(words('tools.undo'), (ink) => UiGlyph(Glyphs.undo, ink, size: 20)),
      ),
      UiTap(
        label: words('tools.redo'),
        onTap: deck.redo,
        child: _Face(words('tools.redo'), (ink) => UiGlyph(Glyphs.redo, ink, size: 20)),
      ),
      UiTap(
        label: words('magnet.next.${nextMagnet(magnet).name}'),
        onTap: () => deck.change(deck.setup.copyWith(magnet: nextMagnet(magnet))),
        child: _Face(
          words('row.magnet'),
          on: magnet != ChartMagnet.off,
          (ink) => _text(words('magnet.${magnet.name}.short'), ink),
        ),
      ),
      UiMenu(
        label: words('draw.more'),
        entries: () => [
          UiEntry(words(deck.hidden ? 'draw.show' : 'draw.hide'), deck.toggleHidden, enabled: any),
          UiEntry(
            words(deck.allLocked ? 'draw.unlock' : 'draw.lock'),
            deck.toggleLocked,
            enabled: any,
          ),
          null,
          UiEntry(words('draw.copy'), deck.copyDrawing, enabled: one),
          UiEntry(words('draw.paste'), deck.pasteDrawing),
          UiEntry(
            words('draw.delete'),
            () => deck.editDrawing({'do': 'delete'}),
            enabled: one && deck.selected?['locked'] != true,
          ),
          null,
          UiEntry(words('draw.clear'), () => clearDrawings(context), enabled: any),
        ],
        child: _Face(words('more'), (ink) => UiGlyph(Glyphs.more, ink, size: 20)),
      ),
      UiTap(
        label: words('row.done.hint'),
        onTap: () {
          deck.finishDrawing();
          onDrawing(false);
        },
        child: _Face(words('row.done'), (ink) => UiGlyph(Glyphs.check, ink, size: 20)),
      ),
    ];
  }
}
