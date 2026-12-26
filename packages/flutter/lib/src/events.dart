import 'dart:convert';

import 'patterns.dart';

/// A trade side, as click trading arms it and a trade-at event names it.
enum ChartSide {
  /// Buy.
  buy(1, 'buy'),

  /// Sell.
  sell(2, 'sell');

  const ChartSide(this.code, this.wire);

  /// The engine's number.
  final int code;

  /// The engine's name in event JSON.
  final String wire;
}

/// The order type a click trade asks for.
enum ChartOrderType {
  /// A limit order.
  limit('limit'),

  /// A stop limit order.
  stopLimit('stop-limit');

  const ChartOrderType(this.wire);

  /// The engine's name in event JSON.
  final String wire;
}

/// A button on a trade line's label.
enum ChartLineButton {
  /// Cancel the order or leg.
  cancel('cancel'),

  /// Exit the position.
  exit('exit'),

  /// Reverse the position.
  reverse('reverse'),

  /// Add a stop loss and target.
  addExits('add-exits'),

  /// Send a draft.
  send('send'),

  /// Discard a draft.
  discard('discard');

  const ChartLineButton(this.wire);

  /// The engine's name in event JSON.
  final String wire;
}

/// A session band: a labelled stretch of time drawn behind the bars.
final class ChartBand {
  /// A band from `fromMs` (included) to `toMs` (excluded).
  const ChartBand(this.fromMs, this.toMs, this.label);

  /// Start in ms.
  final int fromMs;

  /// End in ms.
  final int toMs;

  /// Label, such as `Pre-open`.
  final String label;
}

/// Why an indicator did not compile: a code and the messages of its diagnostics.
final class ChartIndicatorError {
  /// An error.
  const ChartIndicatorError(this.code, this.messages);

  /// `invalid`, `inputs_invalid` or the engine's reason.
  final String code;

  /// What is wrong, one message per diagnostic.
  final List<String> messages;

  /// Reads the engine's error JSON; a generic error when it is unreadable.
  static ChartIndicatorError decode(String text) {
    final raw = _object(text);
    final code = raw?['error'];
    final diagnostics = raw?['diagnostics'];
    final messages = <String>[
      if (diagnostics is List<Object?>)
        for (final d in diagnostics)
          if (d is Map<String, Object?> && d['message'] is String) d['message']! as String,
    ];
    return ChartIndicatorError(code is String ? code : 'unknown', messages);
  }
}

/// A line that moved with a dropped entry, at its new price.
final class ChartFollower {
  /// A follower.
  const ChartFollower(this.id, this.price);

  /// Line id.
  final String id;

  /// New price as a decimal string.
  final String price;
}

/// Something the chart reports with data, read from the engine's event queue.
sealed class ChartEngineEvent {
  const ChartEngineEvent();

  /// Reads one queued event by its engine kind and JSON; null for an unknown kind or bad JSON.
  static ChartEngineEvent? decode(int kind, String text) {
    final f = _object(text);
    if (f == null) {
      return null;
    }
    String? s(String key) => f[key] is String ? f[key]! as String : null;
    final id = s('id');
    final price = s('price');
    switch (kind) {
      case 1:
        return id == null || price == null ? null : ChartAlertMoved(id, price);
      case 2:
        return price == null ? null : ChartAlertRequested(price);
      case 3:
        return id == null || price == null ? null : ChartAlertFired(id, price);
      case 4:
        final from = s('from');
        final to = s('to');
        final followers = f['followers'];
        if (id == null || from == null || to == null || followers is! List<Object?>) {
          return null;
        }
        return ChartLineDropped(id, from, to, [
          for (final x in followers)
            if (x is Map<String, Object?> && x['id'] is String && x['price'] is String)
              ChartFollower(x['id']! as String, x['price']! as String),
        ], s('problem'));
      case 5:
        final button = _byWire(ChartLineButton.values, s('button'), (b) => b.wire);
        return id == null || button == null ? null : ChartLineButtonPressed(id, button);
      case 6:
        return id == null ? null : ChartLineLocked(id, s('reason'));
      case 7:
        final side = _byWire(ChartSide.values, s('side'), (v) => v.wire);
        final type = _byWire(ChartOrderType.values, s('order_type'), (v) => v.wire);
        return side == null || type == null || price == null
            ? null
            : ChartTradeAt(side, price, type);
      case 8:
        return ChartDrawingSelected(id);
      case 9:
        if (f['id'] == null) {
          return f.containsKey('id') ? const ChartPatternSelected(null) : null;
        }
        final pattern = ChartPattern.decode(f);
        return pattern == null ? null : ChartPatternSelected(pattern);
    }
    return null;
  }
}

/// An alert line was dragged to a new price; save it.
final class ChartAlertMoved extends ChartEngineEvent {
  /// The event.
  const ChartAlertMoved(this.id, this.price);

  /// Alert id.
  final String id;

  /// New level as a decimal string.
  final String price;
}

/// Alt+A asked for an alert at the crosshair's price.
final class ChartAlertRequested extends ChartEngineEvent {
  /// The event.
  const ChartAlertRequested(this.price);

  /// Level as a decimal string.
  final String price;
}

/// A trade crossed an alert.
final class ChartAlertFired extends ChartEngineEvent {
  /// The event.
  const ChartAlertFired(this.id, this.price);

  /// Alert id.
  final String id;

  /// Level as a decimal string.
  final String price;
}

/// A trade line was dropped at a new price, or sprang back when `problem` says why.
final class ChartLineDropped extends ChartEngineEvent {
  /// The event.
  const ChartLineDropped(this.id, this.from, this.to, this.followers, this.problem);

  /// Line id.
  final String id;

  /// Price before the drag.
  final String from;

  /// New price on the tick grid.
  final String to;

  /// Lines that moved with it.
  final List<ChartFollower> followers;

  /// Why the price is refused, when it is.
  final String? problem;
}

/// A button on a trade line's label was pressed.
final class ChartLineButtonPressed extends ChartEngineEvent {
  /// The event.
  const ChartLineButtonPressed(this.id, this.button);

  /// Line id.
  final String id;

  /// Button.
  final ChartLineButton button;
}

/// A locked trade line was pressed.
final class ChartLineLocked extends ChartEngineEvent {
  /// The event.
  const ChartLineLocked(this.id, this.reason);

  /// Line id.
  final String id;

  /// Why it cannot move, when the client gave a reason.
  final String? reason;
}

/// A click in click trading mode: trade at this price.
final class ChartTradeAt extends ChartEngineEvent {
  /// The event.
  const ChartTradeAt(this.side, this.price, this.orderType);

  /// Side armed.
  final ChartSide side;

  /// Price on the tick grid as a decimal string.
  final String price;

  /// Limit or stop limit, from where the price sits against the last price.
  final ChartOrderType orderType;
}

/// The selected drawing changed.
final class ChartDrawingSelected extends ChartEngineEvent {
  /// The event.
  const ChartDrawingSelected(this.id);

  /// Drawing id, null when nothing is selected.
  final String? id;
}

/// The selected chart pattern changed, or moved to a new stage on a closed bar.
final class ChartPatternSelected extends ChartEngineEvent {
  /// The event.
  const ChartPatternSelected(this.pattern);

  /// The pattern as it stands now, null when nothing is selected.
  final ChartPattern? pattern;
}

/// The text an engine reads for bands: one `from\tto\tlabel` line each.
String encodeBands(List<ChartBand> bands) =>
    bands.map((b) => '${b.fromMs}\t${b.toMs}\t${b.label}\n').join();

/// The text an engine reads for indicator colors: `id\tcolor,color`, an empty entry per plot
/// that keeps its own color.
String encodeIndicatorColors(String id, List<String?> colors) =>
    '$id\t${colors.map((c) => c ?? '').join(',')}';

/// The text an engine reads for an indicator: `id\tinputs\tsource`.
String encodeIndicator(String id, String source, Map<String, Object?> inputs) =>
    '$id\t${inputs.isEmpty ? '' : jsonEncode(inputs)}\t$source';

T? _byWire<T>(List<T> values, String? wire, String Function(T) of) {
  for (final v in values) {
    if (of(v) == wire) {
      return v;
    }
  }
  return null;
}

Map<String, Object?>? _object(String text) {
  try {
    final raw = jsonDecode(text);
    return raw is Map<String, Object?> ? raw : null;
  } on FormatException {
    return null;
  }
}
