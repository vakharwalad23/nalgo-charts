import 'package:flutter/painting.dart';
import 'package:nalgo_charts/nalgo_charts.dart';

import 'data.dart';

/// How a chart looks, as the document [defaultLook] is.
typedef ChartLook = Map<String, Object?>;

/// The color of `#rrggbb` or `#rrggbbaa`; null for anything else.
Color? parseHex(Object? text) {
  if (text is! String || !_hex.hasMatch(text)) {
    return null;
  }
  final rgb = int.parse(text.substring(1, 7), radix: 16);
  final alpha = text.length == 9 ? int.parse(text.substring(7), radix: 16) : 0xff;
  return Color((alpha << 24) | rgb);
}

final RegExp _hex = RegExp(r'^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$');

/// A color as `#rrggbb`, or `#rrggbbaa` when one sees through it.
String hexOf(Color color) {
  final text = colorText(color);
  return text.endsWith('ff') ? text.substring(0, 7) : text;
}

/// `stored` with every field the default look has and none it lacks; a value of another kind falls
/// back to the default.
ChartLook readLook(Object? stored) => {
  ..._read(defaultLook, stored),
  'colors': {
    if (stored case {'colors': final Map<String, Object?> colors})
      for (final MapEntry(:key, :value) in colors.entries)
        if (lookColors.containsKey(key) && parseHex(value) != null) key: value,
  },
};

ChartLook _read(ChartLook base, Object? stored) => {
  for (final MapEntry(:key, :value) in base.entries)
    key: switch ((value, stored is Map<String, Object?> ? stored[key] : null)) {
      (final Map<String, Object?> part, final own) => _read(part, own),
      (final String _, final String own) => own,
      (final bool _, final bool own) => own,
      (final num _, final num own) => own,
      _ => value,
    },
};

/// The value at a path such as `grid.style`.
Object? lookAt(ChartLook look, String path) {
  final dot = path.indexOf('.');
  if (dot < 0) {
    return look[path];
  }
  final part = look[path.substring(0, dot)];
  return part is Map<String, Object?> ? part[path.substring(dot + 1)] : null;
}

/// `look` with the value at a path replaced; null takes a color of the reader's away.
ChartLook lookWith(ChartLook look, String path, Object? value) {
  final dot = path.indexOf('.');
  if (dot < 0) {
    return {...look, path: value};
  }
  final (part, field) = (path.substring(0, dot), path.substring(dot + 1));
  final next = {...?look[part] as Map<String, Object?>?, field: value};
  return {...look, part: next..removeWhere((_, v) => v == null)};
}

/// The colors of the palette of a look, over the colors of the controls.
Map<String, Color> paletteOf(Object? name, ChartUiColors app) {
  final named = paletteColors[name];
  if (named != null) {
    return named.map((key, hex) => MapEntry(key, parseHex(hex)!));
  }
  final own = {
    'ground': app.ground,
    'line': app.line,
    'text': app.text,
    'muted': app.muted,
    'up': app.up,
    'down': app.down,
    'accent': app.accent,
    'edge': app.edge,
    'field': app.field,
  };
  return appPalette.map((key, from) => MapEntry(key, own[from]!));
}

/// The color a look draws a part in: the reader's own, else what its palette gives.
Color shownColor(ChartLook look, String part, Map<String, Color> palette) {
  final own = parseHex(lookAt(look, 'colors.$part'));
  if (own != null) {
    return own;
  }
  final from = lookColors[part]!;
  // The colors of the bars themselves come first, so a border follows a body the reader recolored
  final base = from != part && lookColors[from] == from
      ? shownColor(look, from, palette)
      : palette[from]!;
  return part.endsWith('_volume') ? base.withValues(alpha: _volumeAlpha(palette)) : base;
}

double _volumeAlpha(Map<String, Color> palette) =>
    palette['background']!.computeLuminance() > 0.5 ? 0.26 : 0.32;

/// The colors a look gives a chart.
ChartTheme lookTheme(ChartLook look, ChartUiColors app) {
  final palette = paletteOf(look['palette'], app);
  Color shown(String part) => shownColor(look, part, palette);
  return ChartTheme(
    background: shown('background'),
    grid: shown('grid'),
    text: shown('text'),
    muted: palette['muted']!,
    up: shown('up'),
    down: shown('down'),
    accent: palette['accent']!,
    line: palette['edge']!,
  );
}

/// The rest of a look as the engine reads it; `symbol` is what the watermark says.
Map<String, Object?> lookDocument(ChartLook look, ChartUiColors app, String symbol) {
  final palette = paletteOf(look['palette'], app);
  String shown(String part) => hexOf(shownColor(look, part, palette));
  return {
    for (final part in [
      'borders',
      'wicks',
      'crosshair',
      'grid',
      'axis',
      'labels',
      'legend',
      'text',
    ])
      part: look[part],
    'watermark': look['watermark'] == true ? symbol : '',
    'colors': {
      for (final part in [
        'up_border',
        'down_border',
        'up_wick',
        'down_wick',
        'up_volume',
        'down_volume',
        'line',
        'crosshair',
      ])
        part: shown(part),
      'axis': shown('text'),
      'tag': hexOf(palette['tag']!),
      'tag_text': hexOf(palette['tagText']!),
      'session': hexOf(palette['session']!),
    },
  };
}
