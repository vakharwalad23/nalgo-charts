import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

import 'rig.dart';

void main() {
  testWidgets('the toolbar changes timeframe, type and parts', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, '1h');
    await settle(tester, rig.deck);
    expect(rig.chart.timeframe, '1h');

    await press(tester, 'Chart type: Candles');
    await pick(tester, 'Heikin Ashi');
    expect(rig.chart.shownType, ChartType.heikinAshi);

    await press(tester, 'More chart tools');
    await pick(tester, 'Volume bars');
    expect(rig.deck.setup.shows(ChartPart.volume), isFalse);
  });

  testWidgets('a drawing is placed, styled, locked, freed, deleted and brought back', (
    tester,
  ) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Trend line');
    expect(rig.deck.tool, 'segment');
    expect(find.text('Trend line: tap the start, then the end'), findsOneWidget);
    await clickChart(tester, 0.3, 0.4);
    await clickChart(tester, 0.6, 0.5);
    await tester.pumpAndSettle();
    expect(rig.deck.drawings.single['tool'], 'segment');
    expect(rig.deck.tool, isNull);
    expect(rig.deck.selected, isNotNull);
    expect(named('Settings of Trend line'), findsOneWidget);

    await press(tester, 'Line width, 2 px');
    await pick(tester, '4 px');
    await press(tester, 'Solid line');
    await pick(tester, 'Dashed line');
    final style = rig.deck.drawings.single['style']! as Map<String, Object?>;
    expect((style['width'], style['dash']), (4, 'dashed'));
    expect(rig.deck.setup.styles['segment'], {'width': 4, 'dash': 'dashed'});

    await press(tester, 'Color');
    await press(tester, 'Color #2962ff');
    await press(tester, 'Use this color');
    expect(rig.deck.setup.styles['segment']!['color'], '#2962ff');

    await press(tester, 'Add a label');
    await tester.enterText(find.byType(TextField).last, 'Neck line');
    await press(tester, 'Save');
    expect(rig.deck.drawings.single['text'], 'Neck line');

    await press(tester, 'Lock this drawing');
    expect(rig.deck.drawings.single['locked'], isTrue);
    expect(named('Unlock it to delete it'), findsOneWidget);
    await press(tester, 'Unlock this drawing');
    await press(tester, 'Delete this drawing');
    expect(rig.deck.drawings, isEmpty);
    await press(tester, 'Undo');
    expect(rig.deck.drawings, hasLength(1));

    await press(tester, 'Remove all drawings');
    await press(tester, 'Remove all');
    expect(rig.deck.drawings, isEmpty);
  });

  testWidgets('a note asks for its words first', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'More of Notes');
    await pick(tester, 'Text note');
    await press(tester, 'Place the note');
    expect(find.text('Write the note first.'), findsOneWidget);
    await tester.enterText(find.byType(TextField).last, 'Look here');
    await press(tester, 'Place the note');
    await clickChart(tester, 0.5, 0.5);
    await tester.pumpAndSettle();
    expect(rig.deck.drawings.single['text'], 'Look here');
  });

  testWidgets('indicators are found, set, hidden and removed', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Indicators, 0 on the chart');
    await tester.enterText(find.byType(TextField).last, 'bollinger');
    await tester.pumpAndSettle();
    await press(tester, 'Add Bollinger bands');
    expect(rig.deck.setup.indicators.single.id, 'bollinger-bands');

    await press(tester, 'Settings of Bollinger bands');
    expect(find.text('length'), findsOneWidget);
    final length = find.descendant(of: named('length'), matching: find.byType(TextField));
    await tester.enterText(length, '1');
    await press(tester, 'Save');
    expect(find.text('A number from 2 to 500'), findsOneWidget);
    await tester.enterText(length, '34');
    await press(tester, 'Save');
    expect(rig.deck.setup.indicators.single.inputs, {'length': 34});
    expect(rig.deck.problems, isEmpty);

    await press(tester, 'Hide Bollinger bands');
    expect(rig.deck.setup.indicators.single.visible, isFalse);
    await press(tester, 'Remove Bollinger bands');
    expect(rig.deck.setup.indicators, isEmpty);
  });

  testWidgets('a screen reader finds the close button apart from the title', (tester) async {
    final semantics = tester.ensureSemantics();
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Indicators, 0 on the chart');
    final close = find.semantics.byLabel('Close').evaluate().single;
    expect(close.rect.width, lessThan(60));
    semantics.dispose();
  });

  testWidgets('an own indicator is checked, saved and shown', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Indicators, 0 on the chart');
    await press(tester, 'Write an indicator');
    final text = find.descendant(of: named('Indicator text'), matching: find.byType(TextField));
    // A phone must not turn the quotes of the language into curly ones
    final field = tester.widget<TextField>(text);
    expect(field.smartQuotesType, SmartQuotesType.disabled);
    expect(field.smartDashesType, SmartDashesType.disabled);
    await tester.enterText(text, 'indicator "X"\nplot nope(chart.close) "A"');
    await tester.pump(const Duration(milliseconds: 500));
    await tester.pumpAndSettle();
    expect(find.textContaining('Line 2: '), findsOneWidget);
    await press(tester, 'Save and show');
    expect(find.text('Give it a name.'), findsOneWidget);
    expect(rig.deck.setup.own, isEmpty);

    await tester.enterText(
      find.descendant(of: named('Name'), matching: find.byType(TextField)),
      'My average',
    );
    await tester.enterText(text, 'indicator "X"\noverlay\nplot sma(chart.close, 9) "A"');
    await press(tester, 'Save and show');
    expect(rig.deck.setup.own.single.name, 'My average');
    expect(rig.deck.problems, isEmpty);
    expect(named('Hide My average'), findsOneWidget);

    await press(tester, 'Delete My average');
    await press(tester, 'Delete My average');
    expect(rig.deck.setup.own, isEmpty);
    expect(rig.deck.setup.indicators, isEmpty);
  });

  testWidgets('a keyboard on a small phone leaves what is wrong in sight', (tester) async {
    await show(tester, Rig(), size: const Size(360, 640));
    await press(tester, 'Indicators, 0 on the chart');
    await press(tester, 'Write an indicator');
    tester.view.viewInsets = FakeViewPadding(bottom: 280 * tester.view.devicePixelRatio);
    addTearDown(tester.view.resetViewInsets);
    await tester.enterText(
      find.descendant(of: named('Indicator text'), matching: find.byType(TextField)),
      'indicator "X"\nplot nope(chart.close) "A"',
    );
    await tester.pump(const Duration(milliseconds: 500));
    await tester.pumpAndSettle();
    expect(find.textContaining('Line 2: ').hitTestable(), findsOneWidget);
  });

  testWidgets('settings show on the chart at once and reset', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Chart settings');
    await press(tester, 'Ember palette');
    expect(rig.deck.setup.look['palette'], 'ember');
    await press(tester, 'Grid');
    await tester.tap(find.text('Time lines'));
    await tester.pumpAndSettle();
    expect(lookAt(rig.deck.setup.look, 'grid.vertical'), isTrue);
    for (final page in ['Look', 'Candles', 'Scale', 'Labels', 'Grid']) {
      await press(tester, page);
    }
    await press(tester, 'Reset the look');
    expect(rig.deck.setup.look, readLook(null));
  });

  testWidgets('another symbol opens and one is compared', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Compare a symbol');
    await press(tester, 'BIRCH, Birch Mills');
    await tester.pumpAndSettle();
    expect(rig.deck.setup.compared.single.label, 'BIRCH');
    await press(tester, 'Stop comparing BIRCH');
    expect(rig.deck.setup.compared, isEmpty);

    await press(tester, 'Change symbol, now ACME');
    await tester.enterText(find.byType(TextField).last, 'birch');
    await tester.pump(const Duration(milliseconds: 250));
    await tester.pumpAndSettle();
    await press(tester, 'BIRCH, Birch Mills');
    await settle(tester, rig.deck);
    expect(rig.deck.symbol, birch);
  });

  testWidgets('a replay is picked on the chart and stepped', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Replay bars');
    expect(find.text('Tap the bar to replay from'), findsOneWidget);
    await clickChart(tester, 0.4, 0.5);
    await tester.pumpAndSettle();
    expect(rig.deck.replaying, isTrue);
    expect(rig.deck.picking, isFalse);
    final shown = rig.chart.replayShown;
    await press(tester, 'Next bar');
    expect(rig.chart.replayShown, shown + 1);
    await press(tester, 'Play');
    await tester.pump(const Duration(milliseconds: 1700));
    expect(rig.chart.replayShown, shown + 3);
    await press(tester, 'Pause');
    await press(tester, 'Leave the replay');
    expect(rig.deck.replaying, isFalse);
  });

  testWidgets('an order asks first, unless one click is on', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Buy at market');
    expect(find.text('Buy 1 ACME at market'), findsOneWidget);
    expect(rig.orders, isEmpty);
    await press(tester, 'Cancel');
    expect(rig.orders, isEmpty);
    await press(tester, 'Sell at market');
    await press(tester, 'Send the order');
    expect(rig.orders.single.side, ChartSide.sell);

    await tester.enterText(
      find.descendant(of: find.byType(OrderBar), matching: find.byType(TextField)),
      '0',
    );
    await tester.pump();
    await tester.tap(named('Buy at market'), warnIfMissed: false);
    await tester.pumpAndSettle();
    expect(rig.orders, hasLength(1));
    await tester.enterText(
      find.descendant(of: find.byType(OrderBar), matching: find.byType(TextField)),
      '3',
    );
    await press(tester, 'One-click orders');
    await press(tester, 'Buy at market');
    expect((rig.orders.last.side, rig.orders.last.quantity), (ChartSide.buy, '3'));
  });

  testWidgets('a priced order waits on the chart as a draft', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Buy at a price');
    expect(find.text('Tap the chart at the price'), findsOneWidget);
    await clickChart(tester, 0.4, 0.8);
    await tester.pumpAndSettle();
    final draft = rig.deck.draft!;
    final low = double.parse(draft.price!) < rig.chart.price!;
    expect(draft.kind, low ? ChartOrderKind.limit : ChartOrderKind.stopLimit);
    expect(rig.orders, isEmpty);
    expect(rig.deck.armed, isNull);
  });

  testWidgets('keys work where the chart has the focus', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await clickChart(tester, 0.5, 0.5);
    Future<void> chord(LogicalKeyboardKey held, LogicalKeyboardKey key) async {
      await tester.sendKeyDownEvent(held);
      await tester.sendKeyEvent(key);
      await tester.sendKeyUpEvent(held);
      await tester.pump();
    }

    await chord(LogicalKeyboardKey.altLeft, LogicalKeyboardKey.keyL);
    expect(rig.deck.setup.scale, ChartScaleMode.log);
    await chord(LogicalKeyboardKey.altLeft, LogicalKeyboardKey.keyI);
    expect(lookAt(rig.deck.setup.look, 'axis.inverted'), isTrue);
    await chord(LogicalKeyboardKey.shiftLeft, LogicalKeyboardKey.keyB);
    expect(rig.deck.armed, ChartSide.buy);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(rig.deck.armed, isNull);

    await press(tester, 'Trend line');
    await clickChart(tester, 0.4, 0.4);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(rig.deck.tool, isNull);
    await clickChart(tester, 0.6, 0.6);
    expect(rig.deck.drawings, isEmpty);
  });

  testWidgets('the chart fills the screen and Escape brings it back', (tester) async {
    final rig = Rig();
    await show(tester, rig);
    await press(tester, 'Full screen');
    expect(find.byType(ChartView), findsOneWidget);
    expect(named('Leave full screen'), findsOneWidget);
    await clickChart(tester, 0.5, 0.5);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(named('Full screen'), findsOneWidget);
    expect(find.byType(ChartView), findsOneWidget);
  });

  testWidgets('a picture of the chart goes to the app', (tester) async {
    final rig = Rig();
    Uint8List? file;
    await show(tester, rig, onImage: (png) => file = png);
    await tester.tap(named('Save the chart as an image'));
    for (var i = 0; i < 1000 && file == null; i++) {
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 5)));
      await tester.pump();
    }
    expect(file?.sublist(1, 4), 'PNG'.codeUnits);
  });

  testWidgets('an app without search and orders shows neither', (tester) async {
    final rig = Rig(search: false, takesOrders: false);
    await show(tester, rig);
    expect(named('Compare a symbol'), findsNothing);
    expect(find.byType(OrderBar), findsNothing);
    expect(find.text('ACME'), findsOneWidget);
    expect(named('Save the chart as an image'), findsNothing);
  });

  testWidgets('an error offers another try', (tester) async {
    final rig = Rig()..answer = (_, _, _) => Future.error(StateError('offline'));
    await show(tester, rig);
    expect(find.text('The chart did not load'), findsOneWidget);
    rig.answer = null;
    await press(tester, 'Try again');
    await settle(tester, rig.deck);
    expect(find.text('The chart did not load'), findsNothing);
    expect(rig.deck.phase, ChartPhase.ready);
  });

  testWidgets('a phone draws from the sheet and leaves drawing with Done', (tester) async {
    final rig = Rig();
    await show(tester, rig, size: const Size(390, 800), touch: true);
    expect(find.byType(DrawingRail), findsNothing);
    await press(tester, 'Show drawing tools');
    await press(tester, 'Pick a drawing tool');
    await press(tester, 'Horizontal line');
    await clickChart(tester, 0.5, 0.4);
    await tester.pumpAndSettle();
    expect(rig.deck.drawings.single['tool'], 'horizontalStraightLine');
    await press(tester, 'Turn on the weak magnet');
    expect(rig.deck.setup.magnet, ChartMagnet.weak);
    await press(tester, 'Done drawing');
    expect(named('Show drawing tools'), findsOneWidget);
  });
}
