import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:nalgo_charts/nalgo_charts.dart';
import 'package:nalgo_charts_ui/nalgo_charts_ui.dart';
import 'package:path_provider/path_provider.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final folder = kIsWeb ? '' : (await getApplicationSupportDirectory()).path;
  runApp(Example(storage: LocalChartStorage(folder)));
}

/// Three made-up companies, each in a time zone of its own.
const List<ChartSymbol> symbols = [
  ChartSymbol(id: 'acme', label: 'ACME', name: 'Acme Works', zone: 'America/New_York'),
  ChartSymbol(id: 'birch', label: 'BIRCH', name: 'Birch Mills', zone: 'Asia/Kolkata'),
  ChartSymbol(id: 'cobalt', label: 'COBALT', name: 'Cobalt Shipping'),
];

/// An app around one chart, four charts, or one with 50,000 bars.
class Example extends StatefulWidget {
  /// The app; what is set up on its charts is kept in `storage`.
  const Example({super.key, required this.storage});

  /// Where the charts keep their setup.
  final ChartStorage storage;

  @override
  State<Example> createState() => _ExampleState();
}

enum _Screen {
  one('One chart', 1),
  four('Four charts', 4),
  many('50,000 bars', 1);

  const _Screen(this.title, this.charts);

  final String title;
  final int charts;
}

class _ExampleState extends State<Example> {
  _Screen _screen = _Screen.one;
  late List<ChartDeck> _decks = _open(_Screen.one);

  List<ChartDeck> _open(_Screen screen) => [
    for (var i = 0; i < screen.charts; i++)
      ChartDeck(
        source: ChartSource(
          bars: screen == _Screen.many ? _manyBars : madeUpBars,
          search: _search,
          trades: madeUpTrades,
        ),
        symbol: symbols[i % symbols.length],
        storage: widget.storage,
        prefix: '${screen.name}-$i',
        timeframes: const ['1s', '1m', '5m', '1h', '1d', '1mo'],
        onOrder: _order,
        onError: (error, stack) => debugPrint('$error\n$stack'),
      ),
  ];

  void _show(_Screen screen) {
    final before = _decks;
    setState(() {
      _screen = screen;
      _decks = _open(screen);
    });
    // The views let go of the old charts in the frame this asks for
    WidgetsBinding.instance.addPostFrameCallback((_) {
      for (final deck in before) {
        deck.dispose();
      }
    });
  }

  Future<ChartHistory> _manyBars(ChartSymbol symbol, String timeframe, {DateTime? before}) =>
      madeUpBars(symbol, timeframe, before: before, count: 50000);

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
    for (final deck in _decks) {
      deck.dispose();
    }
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
      body: SafeArea(
        child: Column(
          children: [
            Row(
              children: [
                for (final screen in _Screen.values)
                  TextButton(
                    onPressed: screen == _screen ? null : () => _show(screen),
                    child: Text(screen.title),
                  ),
              ],
            ),
            Expanded(
              child: _screen == _Screen.four
                  ? Column(
                      children: [
                        for (final row in [0, 2])
                          Expanded(
                            child: Row(
                              children: [
                                for (final deck in _decks.sublist(row, row + 2))
                                  Expanded(
                                    child: ChartDeckView(key: ObjectKey(deck), deck: deck),
                                  ),
                              ],
                            ),
                          ),
                      ],
                    )
                  : ChartDeckView(key: ObjectKey(_decks.first), deck: _decks.first),
            ),
          ],
        ),
      ),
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
  final ripple = sin(ms / 23000) * 0.12 + sin(ms / 5100) * 0.05 + _noise(ms ~/ 125 + seed) * 0.1;
  return 100 + seed / 20 + wander + ripple;
}

/// Bars of a symbol up to now, or up to a time.
Future<ChartHistory> madeUpBars(
  ChartSymbol symbol,
  String timeframe, {
  DateTime? before,
  int count = 1500,
}) async {
  final step = timeframeMs(timeframe)!;
  final now = DateTime.now().millisecondsSinceEpoch;
  final end = before == null ? now ~/ step : before.millisecondsSinceEpoch ~/ step - 1;
  return ChartHistory.of([
    for (var i = end - count + 1; i <= end; i++)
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
          volume: step / 200 * (0.6 + 0.2 * (path.reduce(max) - path.reduce(min))),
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
        volume: 0.4 + 0.8 * (_noise(i) + 0.5),
      );
    });
