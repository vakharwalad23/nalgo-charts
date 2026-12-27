import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import '../data.dart';
import '../deck.dart';
import '../look.dart';
import '../setup.dart';
import 'color_picker.dart';
import 'controls.dart';
import 'forms.dart';
import 'scope.dart';
import 'toolbar.dart';

/// The pages of the chart settings.
enum ChartSettingsPage {
  /// Palette, colors, crosshair and text.
  look,

  /// Chart type and the colors of its bars.
  candles,

  /// The price scale.
  scale,

  /// What the scale and the legend name.
  labels,

  /// Grid lines.
  grid,
}

/// Opens the chart settings. Every change shows on the chart behind at once.
Future<void> openChartSettings(
  BuildContext context, {
  ChartSettingsPage page = ChartSettingsPage.look,
}) => openDialog(context, (_) => _Settings(page), shade: 0.2);

class _Settings extends StatefulWidget {
  const _Settings(this.page);

  final ChartSettingsPage page;

  @override
  State<_Settings> createState() => _SettingsState();
}

class _SettingsState extends State<_Settings> {
  late ChartSettingsPage _page = widget.page;
  late ChartUi _ui;

  ChartDeck get _deck => _ui.deck;
  ChartLook get _look => _ui.deck.setup.look;
  String _word(String key) => _ui.words(key);

  @override
  Widget build(BuildContext context) {
    _ui = ChartUi.of(context);
    return UiDialog(
      title: _word('settings.title'),
      height: 680,
      scrolls: false,
      actions: [
        UiButton(
          _word('settings.reset'),
          () => _deck.change(_deck.setup.copyWith(look: readLook(null))),
          kind: UiKind.quiet,
        ),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: ChartSpace.sm,
        children: [
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              spacing: ChartSpace.xs,
              children: [
                for (final page in ChartSettingsPage.values)
                  _Tab(
                    _word('settings.${page.name}'),
                    on: page == _page,
                    onTap: () => setState(() => _page = page),
                  ),
              ],
            ),
          ),
          Expanded(
            child: SingleChildScrollView(
              key: ValueKey(_page),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: switch (_page) {
                  ChartSettingsPage.look => _lookPage(),
                  ChartSettingsPage.candles => _candlesPage(),
                  ChartSettingsPage.scale => _scalePage(),
                  ChartSettingsPage.labels => [
                    UiHeading(_word('settings.axis')),
                    _switches('labels'),
                    UiHeading(_word('settings.legend')),
                    _switches('legend'),
                  ],
                  ChartSettingsPage.grid => _gridPage(),
                },
              ),
            ),
          ),
        ],
      ),
    );
  }

  // A box per switch of a part of the look
  Widget _switches(String part) => UiColumns(
    children: [
      for (final MapEntry(:key, :value) in (defaultLook[part]! as Map<String, Object?>).entries)
        if (value is bool) _switch('$part.$key'),
    ],
  );

  Widget _switch(String path, {String? word}) => UiCheck(
    label: _word(word ?? 'look.$path'),
    value: lookAt(_look, path) == true,
    onChanged: (on) => _deck.restyle(path, on),
  );

  Widget _colors(List<String> parts) {
    final palette = paletteOf(_look['palette'], _ui.colors);
    return UiColumns(
      children: [
        for (final part in parts)
          UiColorField(
            label: _word('color.$part'),
            color: shownColor(_look, part, palette),
            changed: lookAt(_look, 'colors.$part') != null,
            onChanged: (color) =>
                _deck.restyle('colors.$part', color == null ? null : hexOf(color)),
          ),
      ],
    );
  }

  Widget _dash(String word, String path) => UiSelect<String>(
    label: _word(word),
    options: [
      for (final dash in const ['solid', 'dashed', 'dotted']) (dash, _word('style.$dash')),
    ],
    value: lookAt(_look, path)! as String,
    onChanged: (dash) => _deck.restyle(path, dash),
  );

  List<Widget> _lookPage() => [
    UiHeading(_word('settings.palette')),
    LayoutBuilder(
      builder: (context, box) {
        final across = box.maxWidth >= ChartLayout.columns ? 3 : 2;
        final width = (box.maxWidth - (across - 1) * ChartSpace.sm) / across;
        return Wrap(
          spacing: ChartSpace.sm,
          runSpacing: ChartSpace.sm,
          children: [
            for (final name in ['app', ...paletteColors.keys])
              SizedBox(
                width: width,
                child: _PaletteCard(
                  name: _word('palette.$name'),
                  label: _ui.words('settings.palette.pick', {'name': _word('palette.$name')}),
                  colors: paletteOf(name, _ui.colors),
                  on: _look['palette'] == name,
                  onTap: () => _deck.restyle('palette', name),
                ),
              ),
          ],
        );
      },
    ),
    UiHeading(_word('settings.colors')),
    _colors(const ['background', 'text', 'crosshair']),
    if ((_look['colors']! as Map<String, Object?>).isNotEmpty)
      Align(
        alignment: AlignmentDirectional.centerStart,
        child: UiButton(
          _word('settings.colors.reset'),
          () => _deck.restyle('colors', const <String, Object?>{}),
          kind: UiKind.quiet,
        ),
      ),
    UiHeading(_word('settings.crosshair')),
    UiColumns(
      children: [
        _dash('settings.crosshair.line', 'crosshair'),
        UiSelect<int>(
          label: _word('settings.text'),
          options: [
            for (final size in const [10, 11, 13]) (size, _word('settings.text.$size')),
          ],
          value: (_look['text']! as num).toInt(),
          onChanged: (size) => _deck.restyle('text', size),
        ),
        _switch('watermark', word: 'settings.watermark'),
      ],
    ),
  ];

  List<Widget> _candlesPage() => [
    UiSelect<ChartType>(
      label: _word('type'),
      options: [
        for (final type in chartTypeOrder)
          if (type != ChartType.renko || _deck.has(ChartPlugin.renko))
            (type, _word('type.${typeName(type)}')),
      ],
      value: _deck.setup.type,
      onChanged: (type) => _deck.change(_deck.setup.copyWith(type: type)),
    ),
    UiHeading(_word('settings.candles')),
    _colors(const ['up', 'down']),
    UiColumns(children: [_switch('borders'), _switch('wicks')]),
    if (_look['borders'] == true) _colors(const ['up_border', 'down_border']),
    if (_look['wicks'] == true) _colors(const ['up_wick', 'down_wick']),
    UiHeading(_word('settings.volume')),
    _colors(const ['up_volume', 'down_volume', 'line']),
  ];

  List<Widget> _scalePage() => [
    UiColumns(
      children: [
        UiSelect<ChartScaleMode>(
          label: _word('scale'),
          options: [for (final mode in ChartScaleMode.values) (mode, _word(scaleKey(mode)))],
          value: _deck.setup.scale,
          onChanged: (mode) => _deck.change(_deck.setup.copyWith(scale: mode)),
        ),
        UiSelect<bool>(
          label: _word('settings.side'),
          options: [(false, _word('settings.side.right')), (true, _word('settings.side.left'))],
          value: lookAt(_look, 'axis.left') == true,
          onChanged: (left) => _deck.restyle('axis.left', left),
        ),
      ],
    ),
    UiHeading(_word('settings.fit')),
    UiColumns(
      children: [
        for (final fit in const ['inverted', 'locked_ratio', 'price_only']) _switch('axis.$fit'),
      ],
    ),
  ];

  List<Widget> _gridPage() => [
    _switches('grid'),
    _colors(const ['grid']),
    const SizedBox(height: ChartSpace.sm),
    _dash('settings.grid.line', 'grid.style'),
  ];
}

class _Tab extends StatelessWidget {
  const _Tab(this.text, {required this.on, required this.onTap});

  final String text;
  final bool on;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return UiTap(
      label: text,
      tooltip: false,
      selected: on,
      color: on ? c.accentSoft : null,
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: ChartSpace.md, vertical: ChartSpace.sm),
        child: Text(
          text,
          style: TextStyle(
            color: on ? c.accentText : c.muted,
            fontSize: ChartFont.md,
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
    );
  }
}

class _PaletteCard extends StatelessWidget {
  const _PaletteCard({
    required this.name,
    required this.label,
    required this.colors,
    required this.on,
    required this.onTap,
  });

  final String name;
  final String label;
  final Map<String, Color> colors;
  final bool on;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = ChartUi.of(context).colors;
    return UiTap(
      label: label,
      tooltip: false,
      selected: on,
      color: colors['background'],
      radius: ChartRadius.sm,
      onTap: onTap,
      child: Container(
        height: 88,
        padding: const EdgeInsets.all(ChartSpace.sm),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(ChartRadius.sm),
          border: Border.all(color: on ? c.focus : c.edge, width: on ? 2 : 1),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(child: CustomPaint(painter: _PalettePainter(colors))),
            Row(
              children: [
                Expanded(
                  child: Text(
                    name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(color: colors['text'], fontSize: ChartFont.xs),
                  ),
                ),
                if (on) UiGlyph(Glyphs.check, colors['text']!),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

// A few candles as the palette draws them: open, close, high and low from the top, 0 to 1
const List<(double, double, double, double)> _candles = [
  (0.85, 0.55, 0.45, 0.95),
  (0.55, 0.65, 0.45, 0.8),
  (0.65, 0.3, 0.2, 0.7),
  (0.3, 0.45, 0.25, 0.55),
  (0.45, 0.15, 0.05, 0.5),
];

class _PalettePainter extends CustomPainter {
  const _PalettePainter(this.colors);

  final Map<String, Color> colors;

  @override
  void paint(Canvas canvas, Size size) {
    final step = size.width / _candles.length;
    for (final (i, (open, close, high, low)) in _candles.indexed) {
      final x = step * (i + 0.5);
      final paint = Paint()
        ..color = colors[close < open ? 'up' : 'down']!
        ..strokeWidth = 1;
      canvas
        ..drawLine(Offset(x, high * size.height), Offset(x, low * size.height), paint)
        ..drawRect(
          Rect.fromLTRB(x - step / 4, open * size.height, x + step / 4, close * size.height),
          paint,
        );
    }
  }

  @override
  bool shouldRepaint(_PalettePainter old) => old.colors != colors;
}
