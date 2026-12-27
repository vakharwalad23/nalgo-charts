/// Pivot sizes the pattern detector runs at, with their bits as the engine reads them.
enum ChartPatternScale {
  /// Small swings.
  small(1, 'small', 'Small'),

  /// Medium swings.
  medium(2, 'medium', 'Medium'),

  /// Large swings.
  large(4, 'large', 'Large');

  const ChartPatternScale(this.bit, this.wire, this.label);

  /// The engine's bit.
  final int bit;

  /// The engine's name.
  final String wire;

  /// Name as people read it.
  final String label;

  /// The scale named `wire`, or null.
  static ChartPatternScale? of(Object? wire) => values.where((s) => s.wire == wire).firstOrNull;
}

/// Where a chart pattern stands.
enum ChartPatternStage {
  /// Its line still holds.
  forming('forming', 'Forming'),

  /// A bar broke its line.
  breakout('breakout', 'Broke out'),

  /// Price came back inside soon after the breakout.
  failed('failed', 'Breakout failed'),

  /// Price reached the measured target.
  target('target', 'Target reached'),

  /// Price passed the level that rules it out.
  invalidated('invalidated', 'Invalidated'),

  /// It took too long to break out.
  expired('expired', 'Expired');

  const ChartPatternStage(this.wire, this.label);

  /// The engine's name.
  final String wire;

  /// Words for the user.
  final String label;

  /// Whether it can still move on.
  bool get live => this == forming || this == breakout;

  /// The stage named `wire`, or null.
  static ChartPatternStage? of(Object? wire) => values.where((s) => s.wire == wire).firstOrNull;
}

/// Which way a pattern points, or broke.
enum ChartPatternWay {
  /// Up.
  up,

  /// Down.
  down,

  /// Either way.
  either;

  /// The way named `wire`, or null.
  static ChartPatternWay? of(Object? wire) => values.where((w) => w.name == wire).firstOrNull;
}

/// A chart pattern as the engine reports it; prices are decimal strings on the tick grid.
final class ChartPattern {
  /// A pattern.
  const ChartPattern({
    required this.id,
    required this.kind,
    required this.label,
    required this.scale,
    required this.stage,
    required this.expected,
    required this.quality,
    this.direction,
    this.breakout,
    this.target,
    this.invalidation,
  });

  /// Reads the engine's fields; null when one is missing or unknown.
  static ChartPattern? decode(Map<String, Object?> f) {
    String? price(String key) => switch (f[key]) {
      final String v => v,
      _ => null,
    };
    return switch ((
      f['id'],
      f['kind'],
      f['label'],
      ChartPatternScale.of(f['scale']),
      ChartPatternStage.of(f['stage']),
      ChartPatternWay.of(f['expected']),
      f['quality'],
    )) {
      (
        final num id,
        final String kind,
        final String label,
        final scale?,
        final stage?,
        final expected?,
        final num quality,
      ) =>
        ChartPattern(
          id: id.toInt(),
          kind: kind,
          label: label,
          scale: scale,
          stage: stage,
          expected: expected,
          quality: quality.toInt(),
          direction: ChartPatternWay.of(f['direction']),
          breakout: price('breakout'),
          target: price('target'),
          invalidation: price('invalidation'),
        ),
      _ => null,
    };
  }

  /// The id a chart pattern rule watches.
  final int id;

  /// Pattern name, such as `double_top`.
  final String kind;

  /// Name as people read it.
  final String label;

  /// Pivot scale.
  final ChartPatternScale scale;

  /// Stage.
  final ChartPatternStage stage;

  /// The breakout it points to.
  final ChartPatternWay expected;

  /// The way it broke, once it did.
  final ChartPatternWay? direction;

  /// Quality, 1 to 10.
  final int quality;

  /// Breakout level.
  final String? breakout;

  /// Measured target.
  final String? target;

  /// Invalidation level.
  final String? invalidation;
}

/// The bits of `scales` as the engine reads them.
int patternScaleBits(Iterable<ChartPatternScale> scales) =>
    scales.fold(0, (bits, s) => bits | s.bit);
