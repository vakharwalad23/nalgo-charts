import assert from 'node:assert/strict'
import test from 'node:test'

import { tables } from './ui-data.mjs'

const { tokens, words, tools, palettes, look } = tables()

const light = (hex) => {
  const [r, g, b] = [1, 3, 5]
    .map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const contrast = (a, b) => {
  const [high, low] = [light(a), light(b)].sort((x, y) => y - x)
  return (high + 0.05) / (low + 0.05)
}

const GROUNDS = ['ground', 'surface', 'field', 'raised']

for (const [mode, colors] of Object.entries(tokens.colors)) {
  test(`${mode} text is readable on every ground`, () => {
    const pairs = [
      ...['text', 'muted', 'accentText', 'upText', 'downText', 'warnText'].flatMap((ink) =>
        GROUNDS.map((ground) => [ink, ground, 4.5]),
      ),
      ...GROUNDS.flatMap((ground) => ['edge', 'focus'].map((ink) => [ink, ground, 3])),
      ['onAccent', 'accent', 4.5],
      ['onUp', 'up', 4.5],
      ['onDown', 'down', 4.5],
      ['accentText', 'accentSoft', 4.5],
      ['text', 'accentSoft', 4.5],
      ['text', 'downSoft', 4.5],
    ]
    const poor = pairs
      .map(([ink, ground, least]) => [ink, ground, least, contrast(colors[ink], colors[ground])])
      .filter(([, , least, found]) => found < least)
    assert.deepEqual(poor, [])
  })
}

test('both modes name the same colors', () => {
  assert.deepEqual(Object.keys(tokens.colors.dark), Object.keys(tokens.colors.light))
})

test('palette text is readable on its background', () => {
  const app = Object.entries(tokens.colors).map(([mode, colors]) => [
    `app ${mode}`,
    Object.fromEntries(Object.entries(look.app).map(([key, from]) => [key, colors[from]])),
  ])
  for (const [name, palette] of [...Object.entries(palettes), ...app]) {
    // The prices and times of a selected drawing on the axes
    assert.ok(contrast(palette.accent, palette.edge) >= 4.5, `${name} accent`)
    for (const ink of ['text', 'muted']) {
      assert.ok(contrast(palette[ink], palette.background) >= 4.5, `${name} ${ink}`)
    }
    assert.ok(contrast(palette.tagText, palette.tag) >= 4.5, `${name} tag`)
  }
})

test('every tool, group and palette has a name', () => {
  const missing = [
    ...Object.keys(tools.tools).map((id) => `tool.${id}`),
    ...tools.groups.map(({ id }) => `group.${id}`),
    ...Object.keys(palettes).map((id) => `palette.${id}`),
  ].filter((key) => !(key in words))
  assert.deepEqual(missing, [])
  assert.deepEqual(
    tools.groups.flatMap((group) => group.tools).sort(),
    Object.keys(tools.tools).sort(),
  )
})
