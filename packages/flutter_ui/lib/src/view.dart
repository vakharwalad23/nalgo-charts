import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import 'data.dart';
import 'deck.dart';
import 'look.dart';
import 'parts/controls.dart';
import 'parts/drawing.dart';
import 'parts/order_bar.dart';
import 'parts/overlays.dart';
import 'parts/patterns.dart';
import 'parts/rail.dart';
import 'parts/scope.dart';
import 'parts/settings.dart';
import 'parts/skeleton.dart';
import 'parts/toolbar.dart';
import 'setup.dart';

/// A chart with all its controls. It fills the space it gets, from the width of a small phone to a
/// wide screen, and a control shows only when the engine holds the plugin behind it.
///
/// Its menus and dialogs need a `Navigator` and the Material localizations above them, which a
/// `MaterialApp` brings.
class ChartDeckView extends StatefulWidget {
  /// A view of `deck`, which stays the app's to dispose.
  const ChartDeckView({
    super.key,
    required this.deck,
    this.colors,
    this.touch,
    this.fontFamily,
    this.onImage,
    this.fullScreen = true,
  });

  /// The chart and everything set up on it.
  final ChartDeck deck;

  /// The colors of the controls; dark or light by the theme around the chart when null.
  final ChartUiColors? colors;

  /// Whether a finger presses the controls; by the system of the device when null.
  final bool? touch;

  /// The face of the text on the chart; the system's when null.
  final String? fontFamily;

  /// Takes a picture of the chart as a PNG file, to save or share; without it there is no button.
  final ValueChanged<Uint8List>? onImage;

  /// Whether a button lets the chart fill the screen.
  final bool fullScreen;

  @override
  State<ChartDeckView> createState() => _ChartDeckViewState();
}

class _ChartDeckViewState extends State<ChartDeckView> {
  // The chart draws in one place at a time, so this one is empty while it fills the screen
  bool _away = false;

  Future<void> _fill(ChartUiColors colors, {required bool touch}) async {
    setState(() => _away = true);
    await Navigator.of(context).push(
      PageRouteBuilder<void>(
        transitionDuration: Duration.zero,
        reverseTransitionDuration: Duration.zero,
        pageBuilder: (_, _, _) => ColoredBox(
          color: colors.ground,
          child: SafeArea(child: _frame(colors, touch: touch, full: true)),
        ),
      ),
    );
    if (mounted) {
      setState(() => _away = false);
    }
  }

  Widget _frame(ChartUiColors colors, {required bool touch, required bool full}) => ChartUi(
    deck: widget.deck,
    colors: colors,
    touch: touch,
    child: Theme(
      data: chartUiTheme(colors, touch: touch),
      child: Material(
        color: colors.ground,
        child: _Frame(
          fontFamily: widget.fontFamily,
          onImage: widget.onImage,
          full: full,
          onFull: full
              ? null
              : widget.fullScreen
              ? () => unawaited(_fill(colors, touch: touch))
              : null,
        ),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final colors =
        widget.colors ??
        (Theme.brightnessOf(context) == Brightness.dark ? darkUiColors : lightUiColors);
    final touch =
        widget.touch ??
        switch (defaultTargetPlatform) {
          TargetPlatform.android || TargetPlatform.iOS || TargetPlatform.fuchsia => true,
          _ => false,
        };
    widget.deck.colors = colors;
    return _away
        ? ColoredBox(color: colors.ground, child: const SizedBox.expand())
        : _frame(colors, touch: touch, full: false);
  }
}

class _Frame extends StatefulWidget {
  const _Frame({
    required this.fontFamily,
    required this.onImage,
    required this.full,
    required this.onFull,
  });

  final String? fontFamily;
  final ValueChanged<Uint8List>? onImage;
  final bool full;
  final VoidCallback? onFull;

  @override
  State<_Frame> createState() => _FrameState();
}

class _FrameState extends State<_Frame> {
  bool _rail = true;
  bool _drawing = false;
  Offset _barMoved = Offset.zero;

  Future<void> _image() async {
    final file = await ChartUi.of(context).deck.image();
    if (file != null) {
      widget.onImage?.call(file);
    }
  }

  bool _key(KeyEvent event) {
    if (event is! KeyDownEvent) {
      return false;
    }
    final deck = ChartUi.of(context).deck;
    final keys = HardwareKeyboard.instance;
    final (alt, shift) = (keys.isAltPressed, keys.isShiftPressed);
    if (keys.isControlPressed || keys.isMetaPressed) {
      return false;
    }
    final key = event.physicalKey;
    if (key == PhysicalKeyboardKey.escape && !alt && !shift) {
      if (!deck.escape() && widget.full) {
        Navigator.of(context).pop();
        return true;
      }
      // The engine lets go of the rest itself
      return false;
    }
    void scale(ChartScaleMode mode) => deck.change(
      deck.setup.copyWith(scale: deck.setup.scale == mode ? ChartScaleMode.linear : mode),
    );
    switch (key) {
      case PhysicalKeyboardKey.keyI when alt && !shift:
        deck.restyle('axis.inverted', lookAt(deck.setup.look, 'axis.inverted') != true);
      case PhysicalKeyboardKey.keyP when alt && !shift:
        scale(ChartScaleMode.percent);
      case PhysicalKeyboardKey.keyL when alt && !shift:
        scale(ChartScaleMode.log);
      case PhysicalKeyboardKey.keyB when shift && !alt && deck.trades:
        deck.arm(ChartSide.buy);
      case PhysicalKeyboardKey.keyS when shift && !alt && deck.trades:
        deck.arm(ChartSide.sell);
      case _:
        return false;
    }
    return true;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final ui = ChartUi.of(context);
      final deck = ui.deck;
      final phone = ui.touch && box.maxWidth < ChartLayout.phone;
      final draws = deck.has(ChartPlugin.drawings);
      final ChartHost frame = (
        railOpen: _rail,
        onRail: draws && !phone ? () => setState(() => _rail = !_rail) : null,
        fullScreen: widget.full,
        onFullScreen: widget.full ? () => Navigator.of(context).pop() : widget.onFull,
        onImage: widget.onImage == null ? null : () => unawaited(_image()),
      );
      final line = ColoredBox(
        color: ui.colors.line,
        child: const SizedBox(height: 1, width: double.infinity),
      );
      // On a very small chart the order bar would take the room of the chart itself
      final trades =
          deck.setup.shows(ChartPart.trading) &&
          deck.offers(ChartPart.trading) &&
          box.maxWidth >= ChartLayout.ordersWide &&
          box.maxHeight >= ChartLayout.ordersHigh;
      final noted = deck.setup.compared.isNotEmpty || deck.problems.isNotEmpty;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (phone)
            const Align(alignment: AlignmentDirectional.centerStart, child: ChartSymbolButton())
          else ...[
            ChartToolbar(frame: frame),
            line,
          ],
          if (noted) const Padding(padding: EdgeInsets.all(ChartSpace.xs), child: ChartNotes()),
          Expanded(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (draws && !phone && _rail) ...[
                  const DrawingRail(),
                  ColoredBox(color: ui.colors.line, child: const SizedBox(width: 1)),
                ],
                Expanded(
                  child: ClipRect(child: _chart(ui, phone: phone)),
                ),
              ],
            ),
          ),
          if (trades) ...[line, const OrderBar()],
          if (phone)
            PhoneTools(
              frame: frame,
              drawing: _drawing && draws,
              onDrawing: (on) => setState(() => _drawing = on),
            ),
        ],
      );
    },
  );

  Widget _chart(ChartUi ui, {required bool phone}) {
    final (deck, words) = (ui.deck, ui.words);
    final chart = deck.chart;
    final vacant = deck.phase == ChartPhase.empty || deck.phase == ChartPhase.failed;
    final left = lookAt(deck.setup.look, 'axis.left') == true;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (chart != null)
          ExcludeSemantics(
            excluding: vacant || deck.waiting,
            child: ChartView(
              controller: chart,
              label: words('chart', {
                'symbol': deck.symbol.label,
                'timeframe': deck.setup.timeframe,
              }),
              fontFamily: widget.fontFamily,
              onKey: _key,
              describe: (now) => switch (now) {
                ChartSummary(:final price?, :final low?, :final high?) => words('chart.summary', {
                  'price': deck.priceText(price),
                  'low': deck.priceText(low),
                  'high': deck.priceText(high),
                }),
                _ => '',
              },
            ),
          ),
        if (deck.waiting)
          ColoredBox(color: ui.colors.ground, child: const ChartSkeleton())
        else if (vacant)
          ColoredBox(color: ui.colors.ground, child: const ChartVacancy())
        else ...[
          if (deck.selected != null)
            CustomSingleChildLayout(
              delegate: _FloatPlace(_barMoved),
              child: DrawingBar(onMove: (by) => setState(() => _barMoved += by)),
            ),
          if (deck.pattern != null)
            Align(
              alignment: phone
                  ? Alignment.bottomCenter
                  : AlignmentDirectional.topEnd.resolve(Directionality.of(context)),
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  ChartSpace.sm,
                  ChartSpace.sm,
                  phone ? ChartSpace.sm : 80,
                  phone ? 40 : 0,
                ),
                child: SizedBox(width: phone ? double.infinity : 260, child: const PatternCard()),
              ),
            ),
          Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(ChartSpace.sm, 0, ChartSpace.sm, 40),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                spacing: ChartSpace.xs,
                children: [
                  const ChartNotice(),
                  if (deck.picking || deck.replaying) const ReplayBar(),
                  const PressHint(),
                ],
              ),
            ),
          ),
          // A finger would miss the corner; the settings have the same choices
          if (!ui.touch)
            Positioned(
              bottom: 0,
              left: left ? 0 : null,
              right: left ? null : 0,
              child: Builder(
                builder: (context) => UiMenu(
                  label: words('scale.options'),
                  square: true,
                  entries: () => [
                    ...scaleEntries(ui),
                    null,
                    UiEntry(
                      words('look.axis.inverted'),
                      () => deck.restyle(
                        'axis.inverted',
                        lookAt(deck.setup.look, 'axis.inverted') != true,
                      ),
                      checked: lookAt(deck.setup.look, 'axis.inverted') == true,
                    ),
                    UiEntry(words('scale.reset'), () => deck.chart?.resetView()),
                    UiEntry(
                      words('scale.more'),
                      () => openChartSettings(context, page: ChartSettingsPage.scale),
                    ),
                  ],
                  child: UiGlyph(Glyphs.scale, ui.colors.muted, size: 14),
                ),
              ),
            ),
        ],
      ],
    );
  }
}

// Top center, moved by the reader but never out of the chart
class _FloatPlace extends SingleChildLayoutDelegate {
  const _FloatPlace(this.moved);

  final Offset moved;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.loosen().deflate(const EdgeInsets.all(ChartSpace.xs));

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    double within(double at, double room) =>
        at.clamp(ChartSpace.xs, room < ChartSpace.xs ? ChartSpace.xs : room);
    return Offset(
      within((size.width - childSize.width) / 2 + moved.dx, size.width - childSize.width),
      within(ChartSpace.sm + moved.dy, size.height - childSize.height),
    );
  }

  @override
  bool shouldRelayout(_FloatPlace oldDelegate) => oldDelegate.moved != moved;
}
