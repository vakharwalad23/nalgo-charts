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

/// An error or a warning in an indicator's text.
final class ChartDiagnostic {
  /// A diagnostic.
  const ChartDiagnostic(this.message, {this.isError = true, this.line, this.column, this.length});

  /// Reads one as the engine writes it; null without a message.
  static ChartDiagnostic? decode(Object? raw) {
    if (raw case {'message': final String message}) {
      final span = switch (raw['span']) {
        final Map<String, Object?> m => m,
        _ => const <String, Object?>{},
      };
      int? at(String key) => switch (span[key]) {
        final num n => n.toInt(),
        _ => null,
      };
      return ChartDiagnostic(
        message,
        isError: raw['severity'] != 'warning',
        line: at('line'),
        column: at('column'),
        length: at('length'),
      );
    }
    return null;
  }

  /// What is wrong.
  final String message;

  /// Whether the text cannot run because of it.
  final bool isError;

  /// Line, counted from 1.
  final int? line;

  /// Column, counted from 1.
  final int? column;

  /// Characters it covers.
  final int? length;
}

/// What compiling an indicator's text finds.
final class ChartIndicatorCheck {
  /// A check.
  const ChartIndicatorCheck(this.diagnostics, this.summary);

  /// Reads the engine's answer.
  static ChartIndicatorCheck decode(String text) {
    final raw = _object(text);
    return ChartIndicatorCheck(_diagnostics(raw?['diagnostics']), switch (raw?['summary']) {
      final Map<String, Object?> summary => summary,
      _ => null,
    });
  }

  /// Errors and warnings.
  final List<ChartDiagnostic> diagnostics;

  /// What it draws and its inputs, as decoded JSON with `placement`, `plots`, `hlines` and
  /// `inputs`; null when the text has an error.
  final Map<String, Object?>? summary;
}

List<ChartDiagnostic> _diagnostics(Object? raw) => [
  if (raw is List<Object?>)
    for (final one in raw) ?ChartDiagnostic.decode(one),
];

/// Why an indicator did not compile.
final class ChartIndicatorError {
  /// An error.
  const ChartIndicatorError(this.code, this.diagnostics);

  /// `invalid`, `inputs_invalid` or the engine's reason.
  final String code;

  /// The errors in the text.
  final List<ChartDiagnostic> diagnostics;

  /// Reads the engine's error JSON; a generic error when it is unreadable.
  static ChartIndicatorError decode(String text) {
    final raw = _object(text);
    final code = raw?['error'];
    return ChartIndicatorError(
      code is String ? code : 'unknown',
      _diagnostics(raw?['diagnostics']),
    );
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

ChartEvent? _shape(String name, Object? data) {
  if (data is! Map<String, Object?>) {
    return null;
  }
  final (id, at, price, points) = (data['id'], data['time'], data['price'], data['points']);
  if (name == 'hover') {
    return ChartShapeHovered(id is String ? id : null);
  }
  if (id is! String) {
    return null;
  }
  if (points is List<Object?>) {
    final moved = points.whereType<Map<String, Object?>>().toList();
    return ChartShapeMoved(id, moved, dropped: name == 'drop');
  }
  final time = at is num ? DateTime.fromMillisecondsSinceEpoch(at.toInt(), isUtc: true) : null;
  return price is num
      ? ChartShapePressed(id, time, price.toDouble(), clicked: name == 'click')
      : null;
}

/// Something that happened on a chart. Prices are decimal strings on the tick grid.
sealed class ChartEvent {
  const ChartEvent();

  /// Reads one queued event by its engine kind and JSON; null for an unknown kind or bad JSON.
  static ChartEvent? decode(int kind, String text) {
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
      case 10:
        final (plugin, name) = (s('plugin'), s('name'));
        if (plugin == null || name == null) {
          return null;
        }
        return (plugin == 'shapes' ? _shape(name, f['data']) : null) ??
            ChartPluginEvent(plugin, name, f['data']);
    }
    return null;
  }
}

/// An alert line was dragged to a new price; save it.
final class ChartAlertMoved extends ChartEvent {
  /// The event.
  const ChartAlertMoved(this.id, this.price);

  /// Alert id.
  final String id;

  /// New level as a decimal string.
  final String price;
}

/// Alt+A asked for an alert at the crosshair's price.
final class ChartAlertRequested extends ChartEvent {
  /// The event.
  const ChartAlertRequested(this.price);

  /// Level as a decimal string.
  final String price;
}

/// A trade crossed an alert.
final class ChartAlertFired extends ChartEvent {
  /// The event.
  const ChartAlertFired(this.id, this.price);

  /// Alert id.
  final String id;

  /// Level as a decimal string.
  final String price;
}

/// A trade line was dropped at a new price, or sprang back when `problem` says why.
final class ChartLineDropped extends ChartEvent {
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
final class ChartLineButtonPressed extends ChartEvent {
  /// The event.
  const ChartLineButtonPressed(this.id, this.button);

  /// Line id.
  final String id;

  /// Button.
  final ChartLineButton button;
}

/// A locked trade line was pressed.
final class ChartLineLocked extends ChartEvent {
  /// The event.
  const ChartLineLocked(this.id, this.reason);

  /// Line id.
  final String id;

  /// Why it cannot move, when the client gave a reason.
  final String? reason;
}

/// A click in click trading mode: trade at this price.
final class ChartTradeAt extends ChartEvent {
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
final class ChartDrawingSelected extends ChartEvent {
  /// The event.
  const ChartDrawingSelected(this.id);

  /// Drawing id, null when nothing is selected.
  final String? id;
}

/// The selected chart pattern changed, or moved to a new stage on a closed bar.
final class ChartPatternSelected extends ChartEvent {
  /// The event.
  const ChartPatternSelected(this.pattern);

  /// The pattern as it stands now, null when nothing is selected.
  final ChartPattern? pattern;
}

/// The view nears the oldest bar: load older ones and hand them to `prepend`.
final class ChartNeedsHistory extends ChartEvent {
  /// The event.
  const ChartNeedsHistory();
}

/// What `saveState` returns changed.
final class ChartStateChanged extends ChartEvent {
  /// The event.
  const ChartStateChanged();
}

/// A trade opened a bar, so the one before it closed.
final class ChartBarOpened extends ChartEvent {
  /// The event.
  const ChartBarOpened();
}

/// A press in pick mode started a replay, or a replay reached the newest bar.
final class ChartReplayChanged extends ChartEvent {
  /// The event.
  const ChartReplayChanged();
}

/// The pointer came over a shape or left the last one.
final class ChartShapeHovered extends ChartEvent {
  /// The event.
  const ChartShapeHovered(this.id);

  /// Shape id, null when the pointer left.
  final String? id;
}

/// A shape was pressed or clicked.
final class ChartShapePressed extends ChartEvent {
  /// The event.
  const ChartShapePressed(this.id, this.time, this.price, {required this.clicked});

  /// Shape id.
  final String id;

  /// The time under the pointer, null before bars load.
  final DateTime? time;

  /// The price under the pointer.
  final double price;

  /// Whether the press ended where it began.
  final bool clicked;
}

/// A shape is being dragged, or was let go.
final class ChartShapeMoved extends ChartEvent {
  /// The event.
  const ChartShapeMoved(this.id, this.points, {required this.dropped});

  /// Shape id.
  final String id;

  /// Its points now, as the shape was given them.
  final List<Map<String, Object?>> points;

  /// Whether it was let go.
  final bool dropped;
}

/// An event of a plugin that has none of its own here.
final class ChartPluginEvent extends ChartEvent {
  /// The event.
  const ChartPluginEvent(this.plugin, this.name, this.data);

  /// The plugin's id.
  final String plugin;

  /// The event's name.
  final String name;

  /// What it carries, as decoded JSON.
  final Object? data;
}

/// What a line of an order, a position or a draft stands for.
enum ChartLineKind {
  /// A working order.
  order('order'),

  /// The entry of a bracket order.
  bracketEntry('bracket-entry'),

  /// The stop loss of a bracket order.
  bracketStop('bracket-stop'),

  /// The target of a bracket order.
  bracketTarget('bracket-target'),

  /// An open position.
  position('position'),

  /// A stop that waits for its trigger.
  triggerStop('trigger-stop'),

  /// A target that waits for its trigger.
  triggerTarget('trigger-target'),

  /// The entry of an order not sent yet.
  draftEntry('draft-entry'),

  /// The stop loss of an order not sent yet.
  draftStop('draft-stop'),

  /// The target of an order not sent yet.
  draftTarget('draft-target');

  const ChartLineKind(this.wire);

  /// The engine's name.
  final String wire;
}

/// The color of a trade line.
enum ChartLineTone {
  /// A buy.
  buy,

  /// A sell.
  sell,

  /// A stop loss.
  stop,

  /// A target.
  target,

  /// A position.
  position,

  /// A draft.
  draft,
}

/// How far a trade line is known.
enum ChartLineStatus {
  /// It stands.
  confirmed,

  /// Its last change is on the way.
  sending,

  /// It was not sent.
  draft,
}

/// An order, a position or a draft at its price.
final class ChartTradeLine {
  /// A line.
  const ChartTradeLine({
    required this.id,
    required this.kind,
    required this.price,
    required this.label,
    required this.tone,
    this.draggable = false,
    this.lockReason,
    this.status = ChartLineStatus.confirmed,
    this.buttons = const [],
    this.group,
  });

  /// The app's id.
  final String id;

  /// What it stands for.
  final ChartLineKind kind;

  /// Price as a decimal string.
  final String price;

  /// Its text.
  final String label;

  /// Its color.
  final ChartLineTone tone;

  /// Whether it can be moved.
  final bool draggable;

  /// Why it cannot be moved, told when it is pressed.
  final String? lockReason;

  /// How far it is known.
  final ChartLineStatus status;

  /// Buttons on its label.
  final List<ChartLineButton> buttons;

  /// Lines of one order share a group.
  final String? group;

  /// The line as the engine reads it.
  Map<String, Object?> toJson() => {
    'id': id,
    'kind': kind.wire,
    'price': price,
    'label': label,
    'tone': tone.name,
    'draggable': draggable,
    'lock_reason': ?lockReason,
    'status': status.name,
    'buttons': [for (final b in buttons) b.wire],
    'group': ?group,
  };
}

/// An arrow at a trade that happened.
final class ChartTradeMark {
  /// A mark.
  const ChartTradeMark({
    required this.time,
    required this.price,
    required this.side,
    this.label = '',
  });

  /// When it traded.
  final DateTime time;

  /// Its price.
  final double price;

  /// Its side.
  final ChartSide side;

  /// Its text.
  final String label;

  /// The mark as the engine reads it.
  Map<String, Object?> toJson() => {
    'time': time.millisecondsSinceEpoch,
    'price': price,
    'side': side.wire,
    'label': label,
  };
}

/// A text without tabs and line breaks, which part the fields of an engine input.
String cell(String text) => text.replaceAll(RegExp(r'[\t\r\n]+'), ' ');

/// The text an engine reads for bands: one `from\tto\tlabel` line each.
String encodeBands(List<ChartBand> bands) =>
    bands.map((b) => '${b.fromMs}\t${b.toMs}\t${cell(b.label)}\n').join();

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
