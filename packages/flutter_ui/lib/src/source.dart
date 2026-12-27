import 'dart:typed_data';

import 'package:nalgo_charts/nalgo_charts.dart';

/// What a chart shows: a symbol as the app knows it.
final class ChartSymbol {
  /// A symbol.
  const ChartSymbol({
    required this.id,
    required this.label,
    this.name = '',
    this.tickSize = '0.01',
    this.upperLimit,
    this.lowerLimit,
    this.zone,
    this.exchangeZone,
  });

  /// The app's id of it; what is drawn on it is saved under this id.
  final String id;

  /// What the chart calls it, such as `ACME`.
  final String label;

  /// Its longer name, for the search.
  final String name;

  /// The smallest step of its price, as a decimal text.
  final String tickSize;

  /// The highest price it can trade at, as a decimal text.
  final String? upperLimit;

  /// The lowest price it can trade at, as a decimal text.
  final String? lowerLimit;

  /// IANA name of the zone times are shown in; UTC when null.
  final String? zone;

  /// IANA name of the exchange's zone, for the dates of long bars; [zone] when null.
  final String? exchangeZone;

  @override
  bool operator ==(Object other) => other is ChartSymbol && other.id == id;

  @override
  int get hashCode => id.hashCode;
}

/// Bars an app loaded, oldest first, with the sessions around them.
final class ChartHistory {
  /// Bars as [packBars] gives them.
  const ChartHistory(
    this.bars, {
    this.lastForming = true,
    this.sessions = const [],
    this.sessionOpen,
    this.bands = const [],
  });

  /// No bars: nothing older is left, or there are none at all.
  static final ChartHistory none = ChartHistory(Float64List(0));

  /// Bars as objects.
  ChartHistory.of(Iterable<ChartBar> bars, {bool lastForming = true})
    : this(packBars(bars), lastForming: lastForming);

  /// The bars.
  final Float64List bars;

  /// Whether the newest of them is still open.
  final bool lastForming;

  /// Trading sessions as opens and closes in milliseconds.
  final List<(int, int)> sessions;

  /// When the running session opened, in milliseconds.
  final int? sessionOpen;

  /// Time ranges to shade, such as an auction.
  final List<ChartBand> bands;
}

/// A trade of a symbol.
typedef ChartTrade = ({DateTime time, double price, double volume});

/// Where a chart gets its data. The package itself never talks to a network.
final class ChartSource {
  /// A source. Without `search` nothing offers another symbol or a comparison.
  const ChartSource({required this.bars, this.search, this.trades});

  /// Loads the newest bars of a symbol, or those before a time.
  final Future<ChartHistory> Function(ChartSymbol symbol, String timeframe, {DateTime? before})
  bars;

  /// Finds symbols by a text.
  final Future<List<ChartSymbol>> Function(String text)? search;

  /// The trades of a symbol from now on. The chart listens once its bars are loaded.
  final Stream<ChartTrade> Function(ChartSymbol symbol)? trades;
}

/// What an order asks for.
enum ChartOrderKind {
  /// Now, at the best price.
  market,

  /// At a price or better.
  limit,

  /// At a price or worse, once the market gets there.
  stopLimit,
}

/// An order a reader asked for. Sending it is up to the app.
final class ChartOrder {
  /// An order.
  const ChartOrder({
    required this.symbol,
    required this.side,
    required this.kind,
    required this.quantity,
    this.price,
  });

  /// What to trade.
  final ChartSymbol symbol;

  /// Buy or sell.
  final ChartSide side;

  /// Market, limit or stop limit.
  final ChartOrderKind kind;

  /// How much, as the reader typed it: a decimal text above 0.
  final String quantity;

  /// The price as a decimal text; null at market.
  final String? price;
}
