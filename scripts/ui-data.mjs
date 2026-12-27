// Writes the tables both ready-made UIs share as Dart and as TypeScript, from the files in `ui/`
import fs from 'node:fs'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '..')
const read = (name) => JSON.parse(fs.readFileSync(path.join(root, 'ui', `${name}.json`), 'utf8'))

const NOTE = '// Written by scripts/ui-data.mjs from the files in ui/'

const literal = (value) => {
  if (Array.isArray(value)) return `[${value.map(literal).join(', ')}]`
  if (value !== null && typeof value === 'object') {
    return `{${Object.entries(value)
      .map(([key, one]) => `${literal(key)}: ${literal(one)}`)
      .join(', ')}}`
  }
  if (typeof value !== 'string') return String(value)
  return `'${value.replace(/[\\'$]/g, '\\$&').replaceAll('\n', '\\n')}'`
}

const color = (hex) => `Color(0xff${hex.slice(1)})`

const fields = (values, write) =>
  Object.entries(values)
    .map(([name, value]) => `  ${name}: ${write(value)},`)
    .join('\n')

/** The tables as a Dart library. */
export const dart = ({ tokens, words, tools, palettes, look, icons }) => {
  const names = Object.keys(tokens.colors.dark)
  const scale = (type, name, what, write) =>
    [
      `/// ${what}`,
      `abstract final class ${name} {`,
      ...Object.entries(tokens[type]).map(
        ([key, value]) => `  /// ${value}.\n  static const ${write(key, value)};`,
      ),
      '}',
    ].join('\n')
  const number = (key, value) => `double ${key} = ${value}`
  const time = (key, value) => `Duration ${key} = Duration(milliseconds: ${value})`
  return `${NOTE}
// ignore_for_file: lines_longer_than_80_chars

import 'dart:ui' show Color;

/// The colors of the controls around a chart.
final class ChartUiColors {
  /// Colors.
  const ChartUiColors({
${names.map((name) => `    required this.${name},`).join('\n')}
  });

${names.map((name) => `  /// The \`${name}\` color.\n  final Color ${name};`).join('\n\n')}
}

/// The dark colors.
const ChartUiColors darkUiColors = ChartUiColors(
${fields(tokens.colors.dark, color)}
);

/// The light colors.
const ChartUiColors lightUiColors = ChartUiColors(
${fields(tokens.colors.light, color)}
);

${scale('space', 'ChartSpace', 'Gaps between things, in pixels.', number)}

${scale('radius', 'ChartRadius', 'Rounded corners, in pixels.', number)}

${scale('font', 'ChartFont', 'Text sizes, in pixels.', number)}

${scale('size', 'ChartSizes', 'Heights of controls, in pixels.', number)}

${scale('motion', 'ChartUiMotion', 'How long a change moves.', time)}

${scale('layout', 'ChartLayout', 'Widths where the layout changes, in pixels.', number)}

/// Every text of the controls in English, by key.
const Map<String, String> englishWords = {
${Object.entries(words)
  .map(([key, text]) => `  ${literal(key)}: ${literal(text)},`)
  .join('\n')}
};

/// The families of drawing tools with their tools.
const List<(String, List<String>)> toolGroups = [
${tools.groups.map((group) => `  (${literal(group.id)}, ${literal(group.tools)}),`).join('\n')}
];

/// A picture on a square of 18: lines and filled shapes as flat lists of x and y, boxes and ovals as
/// left, top, right and bottom.
final class Glyph {
  /// A picture.
  const Glyph({
    this.lines = const [],
    this.boxes = const [],
    this.ovals = const [],
    this.fills = const [],
    this.wash = const [],
    this.dots = const [],
  });

  /// Lines through points.
  final List<List<double>> lines;

  /// Outlined boxes.
  final List<List<double>> boxes;

  /// Outlined ovals.
  final List<List<double>> ovals;

  /// Filled boxes.
  final List<List<double>> fills;

  /// Shapes in a faint tone.
  final List<List<double>> wash;

  /// Dots.
  final List<double> dots;
}

/// The pictures of the controls.
abstract final class Glyphs {
${Object.entries(icons.icons)
  .map(
    ([id, marks]) =>
      `  /// \`${id}\`.\n  static const ${glyph(marks).replace('Glyph(', `Glyph ${id} = Glyph(`)};`,
  )
  .join('\n\n')}
}

/// The pictures of the chart types, by the names of a saved setup.
const Map<String, Glyph> typeGlyphs = {
${Object.entries(icons.types)
  .map(([id, marks]) => `  ${literal(id)}: ${glyph(marks)},`)
  .join('\n')}
};

/// What a drawing tool takes and its picture.
typedef ToolFacts = ({int presses, bool text, bool label, bool fill, bool labels, Glyph glyph});

/// The drawing tools by name.
const Map<String, ToolFacts> toolFacts = {
${Object.entries(tools.tools)
  .map(([id, tool]) => {
    const flags = ['text', 'label', 'fill', 'labels'].map((key) => `${key}: ${tool[key] === true}`)
    return `  ${literal(id)}: (presses: ${tool.presses}, ${flags.join(', ')}, glyph: ${glyph(tool.glyph)}),`
  })
  .join('\n')}
};

/// The colors of a palette for the chart itself, as \`#rrggbb\`.
const Map<String, Map<String, String>> paletteColors = {
${Object.entries(palettes)
  .map(([id, one]) => `  ${literal(id)}: ${literal(one)},`)
  .join('\n')}
};

/// How a chart looks until its reader changes it.
const Map<String, Object?> defaultLook = ${literal(look.default)};

/// The colors a reader may set, each with the palette color it starts from.
const Map<String, String> lookColors = ${literal(look.colors)};

/// The palette that follows the colors of the controls, by the names of those.
const Map<String, String> appPalette = ${literal(look.app)};

/// The colors of compared symbols, in the order they were added.
const List<String> compareColors = ${literal(look.compare)};

/// The colors a color picker offers, eight to a row.
const List<String> colorSwatches = ${literal(look.swatches)};
`
}

const MARKS = ['lines', 'boxes', 'ovals', 'fills', 'wash', 'dots']

const glyph = (marks) =>
  `Glyph(${MARKS.filter((kind) => marks[kind])
    .map((kind) => `${kind}: ${literal(marks[kind])}`)
    .join(', ')})`

const css = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)

const properties = (values, prefix, unit = '') =>
  Object.entries(values).map(([name, value]) => `--nc-${prefix}${css(name)}: ${value}${unit};`)

/** The tables as a TypeScript module. */
export const typescript = ({ tokens, words, tools, palettes, look, icons }) => {
  const sizes = [
    ...properties(tokens.space, 'space-', 'px'),
    ...properties(tokens.radius, 'radius-', 'px'),
    ...properties(tokens.font, 'font-', 'px'),
    ...properties(tokens.size, 'size-', 'px'),
    ...properties(tokens.motion, 'motion-', 'ms'),
  ]
  const table = (name, note, value, type = '') =>
    `/** ${note} */\nexport const ${name}${type} = ${JSON.stringify(value, null, 2)} as const\n`
  return [
    `${NOTE}\n`,
    table('uiColors', 'The colors of the controls around a chart.', tokens.colors),
    table('layout', 'Widths where the layout changes, in pixels.', tokens.layout),
    table('motion', 'How long a change moves, in milliseconds.', tokens.motion),
    table('sizeProperties', 'The sizes as CSS custom properties.', sizes.join('')),
    table('englishWords', 'Every text of the controls in English, by key.', words),
    table('toolGroups', 'The families of drawing tools with their tools.', tools.groups),
    table('toolFacts', 'What each tool takes, and its picture on a square of 18.', tools.tools),
    table('paletteColors', 'The colors of each palette for the chart itself.', palettes),
    table('defaultLook', 'How a chart looks until its reader changes it.', look.default),
    table('lookColors', 'The colors a reader may set, each with its palette color.', look.colors),
    table('appPalette', 'The palette that follows the colors of the controls.', look.app),
    table('icons', 'The pictures of the controls, on a square of 18.', icons.icons),
    table('typeGlyphs', 'The pictures of the chart types.', icons.types),
    table('compareColors', 'The colors of compared symbols, in order.', look.compare),
    table('colorSwatches', 'The colors a color picker offers, eight to a row.', look.swatches),
  ].join('\n')
}

/** The tables of `ui/`. */
export const tables = () => ({
  tokens: read('tokens'),
  words: read('words'),
  tools: read('tools'),
  palettes: read('palettes'),
  look: read('look'),
  icons: read('icons'),
})

if (process.argv[1] === import.meta.filename) {
  const all = tables()
  for (const [file, text] of [
    ['packages/flutter_ui/lib/src/data.dart', dart(all)],
    ['packages/web_ui/src/data.ts', typescript(all)],
  ]) {
    const to = path.join(root, file)
    fs.mkdirSync(path.dirname(to), { recursive: true })
    if (!fs.existsSync(to) || fs.readFileSync(to, 'utf8') !== text) fs.writeFileSync(to, text)
  }
}
