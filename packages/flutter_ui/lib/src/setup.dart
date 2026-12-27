import 'package:nalgo_charts/nalgo_charts.dart';

import 'data.dart';
import 'look.dart';

/// Most indicators a chart shows at once.
const int maxIndicators = 16;

/// Most symbols compared with the main one.
const int maxCompared = 4;

/// The timeframes offered when the app names none.
const List<String> defaultTimeframes = ['1m', '5m', '15m', '1h', '4h', '1d', '1w'];

/// The names of the chart types in a saved setup, in the order of [ChartType].
const List<String> chartTypeNames = [
  'candles',
  'hollow',
  'bars',
  'heikin-ashi',
  'line',
  'area',
  'baseline',
  'step',
  'renko',
];

/// The chart types in the order menus list them.
const List<ChartType> chartTypeOrder = [
  ChartType.candles,
  ChartType.hollowCandles,
  ChartType.bars,
  ChartType.heikinAshi,
  ChartType.renko,
  ChartType.line,
  ChartType.stepLine,
  ChartType.area,
  ChartType.baseline,
];

/// Parts of a chart a reader switches on and off.
enum ChartPart {
  /// Shaded session bands.
  bands(ChartPlugin.sessions, on: true),

  /// Volume bars.
  volume(null, on: true),

  /// Volume by price.
  profile(ChartPlugin.volumeProfile, on: false),

  /// The time left in the newest bar.
  countdown(null, on: true),

  /// Chart patterns.
  patterns(ChartPlugin.patterns, on: false),

  /// The order bar.
  trading(ChartPlugin.trading, on: true);

  const ChartPart(this.plugin, {required this.on});

  /// The plugin that draws it; null for what every build has.
  final ChartPlugin? plugin;

  /// Whether it shows until the reader decides.
  final bool on;
}

/// An indicator on the chart: a built-in one, or one the reader wrote.
final class ShownIndicator {
  /// An indicator as it starts.
  const ShownIndicator(
    this.id, {
    this.inputs = const {},
    this.colors = const [],
    this.visible = true,
  });

  /// The id of a built-in indicator or of an [OwnIndicator].
  final String id;

  /// Values of inputs that differ from the text's own, by name.
  final Map<String, Object?> inputs;

  /// A color per plot as `#rrggbb`, null for the plot's own.
  final List<String?> colors;

  /// Whether it draws.
  final bool visible;

  /// A copy with some parts replaced.
  ShownIndicator copyWith({Map<String, Object?>? inputs, List<String?>? colors, bool? visible}) =>
      ShownIndicator(
        id,
        inputs: inputs ?? this.inputs,
        colors: colors ?? this.colors,
        visible: visible ?? this.visible,
      );
}

/// An indicator the reader wrote.
typedef OwnIndicator = ({String id, String name, String source});

/// A symbol compared with the main one.
typedef ComparedSymbol = ({String id, String label});

/// Everything a reader set up on a chart except what belongs to one symbol. It is saved as one
/// document, which the web package reads and writes the same way.
final class ChartSetup {
  /// A setup.
  const ChartSetup({
    this.timeframe = '5m',
    this.type = ChartType.candles,
    this.scale = ChartScaleMode.linear,
    this.magnet = ChartMagnet.off,
    this.look = defaultLook,
    this.parts = const {},
    this.patternSizes = const {ChartPatternScale.medium, ChartPatternScale.large},
    this.patternQuality = 5,
    this.indicators = const [],
    this.own = const [],
    this.compared = const [],
    this.styles = const {},
    this.panes = const {},
    this.quantity = '1',
    this.oneClick = false,
  });

  /// Reads a stored setup; whatever does not read takes its default.
  factory ChartSetup.read(Object? stored, {String timeframe = '5m'}) {
    final doc = _map(stored);
    T pick<T extends Enum>(List<T> all, String key, T other) =>
        all.where((one) => one.name == doc[key]).firstOrNull ?? other;
    final type = chartTypeNames.indexOf('${doc['type']}');
    final sizes = _list(doc['pattern_sizes']).map(ChartPatternScale.of).nonNulls.toSet();
    final quality = doc['pattern_quality'];
    final frame = doc['timeframe'];
    final own = <OwnIndicator>[
      for (final one in _list(doc['own']).map(_map))
        if ((one['id'], one['name'], one['source']) case (
          final String id,
          final String name,
          final String source,
        ))
          (id: id, name: name, source: source),
    ];
    final known = {for (final one in builtInIndicators) one.id, for (final one in own) one.id};
    final shown = <String, ShownIndicator>{
      for (final one in _list(doc['indicators']).map(_map))
        if (one['id'] case final String id when known.contains(id))
          id: ShownIndicator(
            id,
            inputs: _map(one['inputs']),
            colors: [
              for (final color in _list(one['colors']))
                parseHex(color) == null ? null : color as String,
            ],
            visible: one['visible'] != false,
          ),
    };
    final quantity = doc['quantity'];
    return ChartSetup(
      timeframe: frame is String && timeframeMs(frame) != null ? frame : timeframe,
      type: type < 0 ? ChartType.candles : ChartType.values[type],
      scale: pick(ChartScaleMode.values, 'scale', ChartScaleMode.linear),
      magnet: pick(ChartMagnet.values, 'magnet', ChartMagnet.off),
      look: readLook(doc['look']),
      parts: {
        for (final part in ChartPart.values)
          if (_map(doc['parts'])[part.name] case final bool on) part: on,
      },
      patternSizes: sizes.isEmpty ? const ChartSetup().patternSizes : sizes,
      patternQuality: quality is int && quality >= 1 && quality <= 10 ? quality : 5,
      indicators: [...shown.values.take(maxIndicators)],
      own: own,
      compared: [
        for (final one in _list(doc['compared']).map(_map).take(maxCompared))
          if ((one['id'], one['label']) case (final String id, final String label))
            (id: id, label: label),
      ],
      styles: {
        for (final MapEntry(:key, :value) in _map(doc['styles']).entries)
          if (toolFacts.containsKey(key)) key: _map(value),
      },
      panes: {
        for (final MapEntry(:key, :value) in _map(doc['panes']).entries)
          if (value is num && value > 0 && value < 1) key: value.toDouble(),
      },
      quantity: quantity is String && isQuantity(quantity) ? quantity : '1',
      oneClick: doc['one_click'] == true,
    );
  }

  /// The timeframe, such as `5m`.
  final String timeframe;

  /// How the bars draw.
  final ChartType type;

  /// How the price axis maps prices.
  final ChartScaleMode scale;

  /// How drawing points snap.
  final ChartMagnet magnet;

  /// The palette, colors and lines.
  final ChartLook look;

  /// The parts the reader switched on or off.
  final Map<ChartPart, bool> parts;

  /// Sizes of the chart patterns shown.
  final Set<ChartPatternScale> patternSizes;

  /// Lowest quality of a chart pattern shown, 1 to 10.
  final int patternQuality;

  /// The indicators on the chart, in drawing order.
  final List<ShownIndicator> indicators;

  /// The indicators the reader wrote.
  final List<OwnIndicator> own;

  /// The compared symbols.
  final List<ComparedSymbol> compared;

  /// How new drawings look, by tool.
  final Map<String, Map<String, Object?>> styles;

  /// The share of the height each indicator pane was given.
  final Map<String, double> panes;

  /// The quantity of the next order.
  final String quantity;

  /// Whether an order goes out without a question.
  final bool oneClick;

  /// Whether a part shows.
  bool shows(ChartPart part) => parts[part] ?? part.on;

  /// The setup as it is stored.
  Map<String, Object?> toJson() => {
    'version': 1,
    'timeframe': timeframe,
    'type': chartTypeNames[type.index],
    'scale': scale.name,
    'magnet': magnet.name,
    'look': look,
    'parts': {for (final MapEntry(:key, :value) in parts.entries) key.name: value},
    'pattern_sizes': [for (final size in patternSizes) size.wire],
    'pattern_quality': patternQuality,
    'indicators': [
      for (final one in indicators)
        {'id': one.id, 'inputs': one.inputs, 'colors': one.colors, 'visible': one.visible},
    ],
    'own': [
      for (final one in own) {'id': one.id, 'name': one.name, 'source': one.source},
    ],
    'compared': [
      for (final one in compared) {'id': one.id, 'label': one.label},
    ],
    'styles': styles,
    'panes': panes,
    'quantity': quantity,
    'one_click': oneClick,
  };

  /// A copy with some parts replaced.
  ChartSetup copyWith({
    String? timeframe,
    ChartType? type,
    ChartScaleMode? scale,
    ChartMagnet? magnet,
    ChartLook? look,
    Map<ChartPart, bool>? parts,
    Set<ChartPatternScale>? patternSizes,
    int? patternQuality,
    List<ShownIndicator>? indicators,
    List<OwnIndicator>? own,
    List<ComparedSymbol>? compared,
    Map<String, Map<String, Object?>>? styles,
    Map<String, double>? panes,
    String? quantity,
    bool? oneClick,
  }) => ChartSetup(
    timeframe: timeframe ?? this.timeframe,
    type: type ?? this.type,
    scale: scale ?? this.scale,
    magnet: magnet ?? this.magnet,
    look: look ?? this.look,
    parts: parts ?? this.parts,
    patternSizes: patternSizes ?? this.patternSizes,
    patternQuality: patternQuality ?? this.patternQuality,
    indicators: indicators ?? this.indicators,
    own: own ?? this.own,
    compared: compared ?? this.compared,
    styles: styles ?? this.styles,
    panes: panes ?? this.panes,
    quantity: quantity ?? this.quantity,
    oneClick: oneClick ?? this.oneClick,
  );
}

/// Whether a text is a quantity an order can carry: a plain decimal above 0.
bool isQuantity(String text) =>
    RegExp(r'^\d{1,12}(\.\d{1,12})?$').hasMatch(text) && text.contains(RegExp('[1-9]'));

Map<String, Object?> _map(Object? value) => value is Map<String, Object?> ? value : const {};

List<Object?> _list(Object? value) => value is List<Object?> ? value : const [];
