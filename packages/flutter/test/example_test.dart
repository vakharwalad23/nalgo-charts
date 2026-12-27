@TestOn('vm')
library;

import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

// ignore: avoid_relative_lib_imports, the example is an app of its own
import '../example/lib/main.dart';

void main() {
  testWidgets('the example shows its chart, alert and indicator', (tester) async {
    late ChartController chart;
    await tester.runAsync(() async => chart = await openChart(Prices()));
    await tester.pumpWidget(Example(chart: chart));
    await tester.pump();
    final text = utf8.decode(chart.engine.render().text);
    expect(text, allOf(contains('High'), contains('MACD')));
    await tester.tap(find.text('Trend line'));
    await tester.pumpWidget(const SizedBox());
    chart.dispose();
  });
}
