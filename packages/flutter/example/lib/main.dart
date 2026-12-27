import 'dart:async';
import 'dart:math';

import 'package:flutter/widgets.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final prices = Prices();
  final chart = await openChart(prices);
  Timer.periodic(const Duration(milliseconds: 100), (_) {
    chart.tick(DateTime.now(), prices.next());
  });
  runApp(Example(chart: chart));
}

/// A chart of `prices` with an alert and an indicator.
Future<ChartController> openChart(Prices prices) async {
  final chart = await ChartController.create(bars: packBars(prices.history(2000)));
  chart
    ..countdown = true
    ..setAlert('high', (prices.last + 2).toStringAsFixed(2), label: 'High');
  chart.events.listen((event) {
    if (event case ChartAlertFired(:final id, :final price)) {
      debugPrint('alert $id fired at $price');
    }
  });
  await chart.prepareIndicators();
  final macd = builtInIndicators.firstWhere((one) => one.id == 'macd');
  chart.setIndicator(macd.id, macd.source);
  return chart;
}

/// Made-up prices that wander.
class Prices {
  final Random _random = Random(7);

  /// The newest price.
  double last = 100;

  /// The next price.
  double next() => last += (_random.nextDouble() - 0.5) * 0.2;

  /// Bars of one minute up to now.
  List<ChartBar> history(int count) {
    final minute = DateTime.now().millisecondsSinceEpoch ~/ 60000;
    return [
      for (var i = count; i >= 0; i--)
        () {
          final open = last;
          final path = [open, for (var step = 0; step < 12; step++) next()];
          return ChartBar(
            time: DateTime.fromMillisecondsSinceEpoch((minute - i) * 60000),
            open: open,
            high: path.reduce(max),
            low: path.reduce(min),
            close: last,
            volume: 100 + _random.nextDouble() * 900,
          );
        }(),
    ];
  }
}

/// The chart under a row of buttons.
class Example extends StatelessWidget {
  /// An example over `chart`.
  const Example({super.key, required this.chart});

  /// The chart.
  final ChartController chart;

  @override
  Widget build(BuildContext context) => Directionality(
    textDirection: TextDirection.ltr,
    child: ColoredBox(
      color: ChartTheme.dark.background,
      child: SafeArea(
        child: Column(
          children: [
            Row(
              children: [
                _button('Trend line', () => chart.setTool('segment')),
                _button('Undo', chart.undo),
                _button('Newest', chart.resetView),
              ],
            ),
            Expanded(
              child: ChartView(controller: chart, label: 'ACME, 1 minute'),
            ),
          ],
        ),
      ),
    ),
  );

  Widget _button(String label, VoidCallback onTap) => Semantics(
    button: true,
    child: GestureDetector(
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Text(label, style: TextStyle(color: ChartTheme.dark.text)),
      ),
    ),
  );
}
