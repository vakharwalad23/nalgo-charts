import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';

void main() => runApp(const Example());

/// Three made-up companies.
const List<ChartSymbol> symbols = [
  ChartSymbol(id: 'acme', label: 'ACME', name: 'Acme Works'),
  ChartSymbol(id: 'birch', label: 'BIRCH', name: 'Birch Mills'),
  ChartSymbol(id: 'cobalt', label: 'COBALT', name: 'Cobalt Shipping'),
];

/// An app around one chart.
class Example extends StatefulWidget {
  /// The app.
  const Example({super.key});

  @override
  State<Example> createState() => _ExampleState();
}

class _ExampleState extends State<Example> {
  late final ChartDeck _deck = ChartDeck(
    source: ChartSource(bars: madeUpBars, search: _search, trades: madeUpTrades),
    symbol: symbols.first,
    onOrder: _order,
    onError: (error, stack) => debugPrint('$error\n$stack'),
  );
  final GlobalKey<ScaffoldMessengerState> _messages = GlobalKey();

  Future<List<ChartSymbol>> _search(String text) async => [
    for (final one in symbols)
      if ('${one.label} ${one.name}'.toLowerCase().contains(text.toLowerCase())) one,
  ];

  void _order(ChartOrder order) => _messages.currentState?.showSnackBar(
    SnackBar(
      content: Text(
        '${order.side.name} ${order.quantity} ${order.symbol.label} '
        '${order.kind.name} ${order.price ?? ''}',
      ),
    ),
  );

  @override
  void dispose() {
    _deck.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'nalgo-charts',
    debugShowCheckedModeBanner: false,
    scaffoldMessengerKey: _messages,
    theme: ThemeData.light(),
    darkTheme: ThemeData.dark(),
    home: Scaffold(
      body: SafeArea(child: ChartDeckView(deck: _deck)),
    ),
  );
}

double _noise(int seed) => Random(seed).nextDouble() - 0.5;

// A price that is the same each time it is asked for, so bars of any length fit together
double _priceAt(ChartSymbol symbol, int ms) {
  final seed = symbol.id.codeUnits.fold(7, (sum, unit) => sum * 31 + unit) % 1000;
  final hours = ms / 3600000 + seed;
  final wander =
      sin(hours / 700) * 14 + sin(hours / 90) * 6 + sin(hours / 11) * 2.5 + sin(hours * 1.7) * 0.8;
  return 100 + seed / 20 + wander + _noise(ms ~/ 15000 + seed) * 0.5;
}

/// 1,500 bars of a symbol up to now, or up to a time.
Future<ChartHistory> madeUpBars(ChartSymbol symbol, String timeframe, {DateTime? before}) async {
  final step = timeframeMs(timeframe)!;
  final now = DateTime.now().millisecondsSinceEpoch;
  final end = before == null ? now ~/ step : before.millisecondsSinceEpoch ~/ step - 1;
  return ChartHistory.of([
    for (var i = end - 1499; i <= end; i++)
      () {
        final path = [
          for (var part = 0; part <= 8; part++) _priceAt(symbol, i * step + part * step ~/ 8),
        ];
        return ChartBar(
          time: DateTime.fromMillisecondsSinceEpoch(i * step),
          open: path.first,
          high: path.reduce(max),
          low: path.reduce(min),
          close: path.last,
          volume: 400 + 600 * (path.reduce(max) - path.reduce(min)),
        );
      }(),
  ], lastForming: before == null);
}

/// Five trades a second.
Stream<ChartTrade> madeUpTrades(ChartSymbol symbol) =>
    Stream.periodic(const Duration(milliseconds: 200), (i) {
      final now = DateTime.now();
      return (
        time: now,
        price: _priceAt(symbol, now.millisecondsSinceEpoch) + _noise(i) * 0.1,
        volume: 5 + 20 * (_noise(i) + 0.5),
      );
    });
