import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui';

import 'engine.dart';

/// Most bars one call into the engine takes; a longer list goes over in parts.
const int maxBarsPerCall = 200000;

/// One bar: when it opened, its prices and its volume.
final class ChartBar {
  /// A bar.
  const ChartBar({
    required this.time,
    required this.open,
    required this.high,
    required this.low,
    required this.close,
    this.volume = 0,
  });

  /// When it opened.
  final DateTime time;

  /// First price.
  final double open;

  /// Highest price.
  final double high;

  /// Lowest price.
  final double low;

  /// Last price.
  final double close;

  /// Volume traded.
  final double volume;
}

/// Bars, oldest first, as the numbers a chart loads: time in milliseconds since 1970, open, high,
/// low, close and volume of each. An app with many bars fills such a list itself and saves a step.
Float64List packBars(Iterable<ChartBar> bars) {
  final list = bars is List<ChartBar> ? bars : bars.toList();
  final out = Float64List(list.length * barFields);
  for (final (i, b) in list.indexed) {
    final at = i * barFields;
    out[at] = b.time.millisecondsSinceEpoch.toDouble();
    out[at + 1] = b.open;
    out[at + 2] = b.high;
    out[at + 3] = b.low;
    out[at + 4] = b.close;
    out[at + 5] = b.volume;
  }
  return out;
}

const Map<String, int> _units = {
  'ms': 1,
  's': 1000,
  'm': 60000,
  'h': 3600000,
  'd': 86400000,
  'w': 7 * 86400000,
  'mo': 30 * 86400000,
  'y': 365 * 86400000,
  // A bar of trades has no length of its own; this one spaces the times beyond the newest bar
  't': 1000,
};

/// About how long a bar of a timeframe lasts, in milliseconds; null for a text that is none. A
/// timeframe is a whole number and a unit: `250ms`, `30s`, `5m`, `4h`, `1d`, `1w`, `3mo`, `1y`, or
/// trades as `100t` and `tick`.
int? timeframeMs(String timeframe) {
  final parts = RegExp(r'^([1-9]\d*)(ms|s|m|h|d|w|mo|y|t)$')
      .firstMatch(timeframe == 'tick' ? '1t' : timeframe);
  final unit = _units[parts?[2]];
  final count = int.tryParse(parts?[1] ?? '');
  return unit == null || count == null ? null : (parts?[2] == 't' ? unit : unit * count);
}

/// The colors of a chart.
final class ChartTheme {
  /// A theme; a color left out is the dark theme's.
  const ChartTheme({
    this.background = const Color(0xff12151a),
    this.grid = const Color(0xff262c35),
    this.text = const Color(0xffe6e9ee),
    this.muted = const Color(0xffa0a9b4),
    this.up = const Color(0xff2fbf71),
    this.down = const Color(0xfff0565a),
    this.accent = const Color(0xff5b8def),
    this.line = const Color(0xff5c6573),
  });

  /// The dark theme, which a chart starts with.
  static const ChartTheme dark = ChartTheme();

  /// The light theme.
  static const ChartTheme light = ChartTheme(
    background: Color(0xffffffff),
    grid: Color(0xffe8eaee),
    text: Color(0xff1a1d23),
    muted: Color(0xff5b6470),
    up: Color(0xff12813f),
    down: Color(0xffcf2e38),
    accent: Color(0xff2a62d8),
    line: Color(0xff8a93a0),
  );

  /// Behind the chart.
  final Color background;

  /// Grid lines and pane borders.
  final Color grid;

  /// Main text.
  final Color text;

  /// Secondary text.
  final Color muted;

  /// Rising bars.
  final Color up;

  /// Falling bars.
  final Color down;

  /// Selections and session bands.
  final Color accent;

  /// The crosshair.
  final Color line;

  /// The colors as the engine reads them.
  List<int> get words =>
      [background, grid, text, muted, up, down, accent, line].map(colorWord).toList();
}

/// A color as the engine's `0xrrggbbaa`.
int colorWord(Color color) {
  final argb = color.toARGB32();
  return (argb & 0xffffff) * 256 + (argb >> 24 & 0xff);
}

/// A color as `#rrggbbaa`, for the look, drawings and shapes.
String colorText(Color color) => '#${colorWord(color).toRadixString(16).padLeft(8, '0')}';

/// How whole numbers are grouped.
enum ChartGrouping {
  /// 1,234,567.
  thousands,

  /// 12,34,567.
  indian,

  /// 1234567.
  none,
}

/// How long numbers are shortened.
enum ChartShortForm {
  /// K, M and B.
  western,

  /// K, L and Cr.
  indian,

  /// Written out.
  none,
}

/// How a chart writes numbers and words; plain English without one.
final class ChartLocale {
  /// A locale; `words` holds texts by key and what it leaves out stays English.
  const ChartLocale({
    this.grouping = ChartGrouping.thousands,
    this.group = ',',
    this.decimal = '.',
    this.shortForm = ChartShortForm.western,
    this.words = const {},
  });

  /// Where separators stand.
  final ChartGrouping grouping;

  /// The separator between groups.
  final String group;

  /// The separator before decimals.
  final String decimal;

  /// The letters of shortened numbers.
  final ChartShortForm shortForm;

  /// Texts by key, such as `jan`, `mon`, `clock` or `open`.
  final Map<String, String> words;

  /// The document the engine reads.
  String get json => jsonEncode({
    'numbers': {
      'grouping': grouping.name,
      'group': group,
      'decimal': decimal,
      'short_form': shortForm.name,
    },
    'words': words,
  });
}

/// The plugins of a build, in the order of the engine's bits.
enum ChartPlugin {
  /// Bricks of one size in place of bars.
  renko,

  /// Shaded and labelled time ranges.
  sessions,

  /// Volume by price of the bars on screen.
  volumeProfile,

  /// Other symbols as lines.
  compare,

  /// Indicators over the bars and in panes.
  indicators,

  /// Chart patterns.
  patterns,

  /// Shapes of the app's own.
  shapes,

  /// Drawing tools.
  drawings,

  /// Past bars shown one by one.
  replay,

  /// Price alert lines.
  alerts,

  /// Order lines, click trading and trade marks.
  trading,
}

/// An indicator to pick: its text goes to `ChartController.setIndicator`.
final class ChartIndicator {
  /// An indicator.
  const ChartIndicator({
    required this.id,
    required this.name,
    required this.description,
    required this.source,
  });

  /// Its id, such as `macd`.
  final String id;

  /// Its name in English.
  final String name;

  /// What it shows, in one sentence.
  final String description;

  /// Its text in the indicator language.
  final String source;
}

/// What the price pane shows and where it is, to place widgets over the chart.
final class ChartViewport {
  /// A viewport.
  const ChartViewport({
    required this.from,
    required this.to,
    required this.top,
    required this.bottom,
    required this.pane,
  });

  /// Time at the left edge, in milliseconds.
  final double from;

  /// Time at the right edge, in milliseconds.
  final double to;

  /// Price at the top.
  final double top;

  /// Price at the bottom.
  final double bottom;

  /// The pane inside the chart.
  final Rect pane;
}

/// What a screen reader is told about a chart.
final class ChartSummary {
  /// A summary; everything but the timeframe is null before bars load.
  const ChartSummary({required this.timeframe, this.price, this.low, this.high, this.viewport});

  /// The timeframe.
  final String timeframe;

  /// The newest price.
  final double? price;

  /// The lowest price on screen.
  final double? low;

  /// The highest price on screen.
  final double? high;

  /// What is on screen.
  final ChartViewport? viewport;

  /// The summary in English.
  String get english {
    final (price, low, high) = (this.price, this.low, this.high);
    if (price == null || low == null || high == null) {
      return '$timeframe. No bars.';
    }
    return '$timeframe. Last price ${_short(price)}. '
        'On screen: low ${_short(low)}, high ${_short(high)}.';
  }
}

String _short(double value) => double.parse(value.toStringAsPrecision(8)).toString();
