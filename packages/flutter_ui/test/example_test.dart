import 'package:flutter/widgets.dart' show SizedBox;
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

// ignore: avoid_relative_lib_imports, the example is no package of its own here
import '../example/lib/main.dart' as example;
import 'rig.dart';

void main() {
  testWidgets('the example draws a chart', (tester) async {
    await tester.pumpWidget(example.Example(storage: MemoryChartStorage()));
    final deck = tester.widget<ChartDeckView>(find.byType(ChartDeckView)).deck;
    await settle(tester, deck);
    expect(deck.phase, ChartPhase.ready);
    expect(find.byType(ChartView), findsOneWidget);

    await tester.tap(find.text('Four charts'));
    await tester.pump();
    expect(find.byType(ChartDeckView), findsNWidgets(4));
    await tester.pumpWidget(const SizedBox());
  });
}
