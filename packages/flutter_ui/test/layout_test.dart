import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

import 'rig.dart';

void main() {
  for (final (width, height, touch) in const [
    (320.0, 568.0, true),
    (390.0, 844.0, true),
    (844.0, 390.0, true),
    (1024.0, 768.0, true),
    (320.0, 480.0, false),
    (700.0, 500.0, false),
    (1280.0, 800.0, false),
    (2560.0, 1440.0, false),
  ]) {
    testWidgets('fits $width x $height${touch ? ' under a finger' : ''}', (tester) async {
      final rig = Rig();
      await show(tester, rig, size: Size(width, height), touch: touch);
      rig.deck
        ..compare(birch)
        ..addIndicator('macd')
        ..setIndicator(const ShownIndicator('macd', inputs: {'fast': -5}));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      final context = tester.element(find.byType(ChartView));
      final phone = touch && width < 600;
      for (final (name, open) in [
        ('settings', () => openChartSettings(context)),
        ('scale', () => openChartSettings(context, page: ChartSettingsPage.scale)),
        ('indicators', () => openIndicators(context)),
        ('patterns', () => openPatternSettings(context)),
        ('symbols', () => openSymbols(context)),
      ]) {
        open().ignore();
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull, reason: name);
        await press(tester, 'Close');
      }
      await press(tester, 'More chart tools');
      expect(tester.takeException(), isNull);
      await tester.tapAt(const Offset(1, 1));
      await tester.pumpAndSettle();
      if (phone) {
        await press(tester, 'Show drawing tools');
        await press(tester, 'Pick a drawing tool');
        expect(tester.takeException(), isNull);
      }
    });
  }

  // Four charts on a phone, and one beside other things in a low window
  for (final size in [const Size(195, 380), const Size(400, 276)]) {
    testWidgets('a chart of $size keeps the room for its bars', (tester) async {
      final rig = Rig();
      await show(tester, rig, size: size, touch: true);
      expect(tester.takeException(), isNull);
      expect(named('Trade from the chart'), findsNothing);
      expect(tester.getSize(find.byType(ChartView)).height, greaterThan(size.height / 2));
      expect(tester.getSize(named('More chart tools')).width, greaterThanOrEqualTo(40));
      await press(tester, 'More chart tools');
      expect(find.text('Volume profile'), findsOneWidget);
    });
  }

  for (final brightness in Brightness.values) {
    testWidgets('$brightness reads well and is big enough to press', (tester) async {
      final semantics = tester.ensureSemantics();
      final rig = Rig();
      await show(tester, rig, size: const Size(390, 844), touch: true, brightness: brightness);
      await expectLater(tester, meetsGuideline(textContrastGuideline));
      await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
      await expectLater(
        tester,
        meetsGuideline(
          const MinimumTapTargetGuideline(
            size: Size(40, 40),
            link: 'https://www.w3.org/TR/WCAG22/#target-size-minimum',
          ),
        ),
      );
      await press(tester, 'Chart settings');
      await expectLater(tester, meetsGuideline(textContrastGuideline));
      await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
      semantics.dispose();
    });
  }

  testWidgets('text twice as large still fits', (tester) async {
    final rig = Rig();
    await show(tester, rig, size: const Size(390, 844), touch: true, textScale: 2);
    expect(tester.takeException(), isNull);
    await press(tester, 'Chart settings');
    expect(tester.takeException(), isNull);
  });

  test('every text of the controls is known, and every known one is used', () {
    final source = [
      for (final file in Directory('lib/src').listSync(recursive: true).whereType<File>())
        if (file.path.endsWith('.dart') && !file.path.endsWith('data.dart'))
          file.readAsStringSync(),
    ].join('\n');
    final keys = {
      for (final match in RegExp(r"'([a-z][a-zA-Z_0-9.-]*)'").allMatches(source)) match[1]!,
    };
    // A key put together from a name, such as 'tool.$name', stands for all with its start and end
    final made = [
      for (final match in RegExp(
        r"'([a-z][a-z.]*\.)\$(?:\w+|\{[^']*?\})([a-z.-]*)'",
      ).allMatches(source))
        (match[1]!, match[2]!),
    ];
    bool used(String key) =>
        keys.contains(key) || made.any((one) => key.startsWith(one.$1) && key.endsWith(one.$2));
    expect([...englishWords.keys.where((key) => !used(key))], isEmpty);
    final asked = {
      for (final match in RegExp(r"words\(\s*'([a-z][^'$]*)'").allMatches(source)) match[1]!,
      for (final match in RegExp(r"_word\(\s*'([a-z][^'$]*)'").allMatches(source)) match[1]!,
      for (final match in RegExp(r"notify\('([^'$]*)'").allMatches(source)) match[1]!,
    };
    expect(asked.difference(englishWords.keys.toSet()), isEmpty);
  });
}
