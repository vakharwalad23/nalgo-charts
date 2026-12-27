// How each option reaches the module.

import { chartLocale } from '../wasm/locale.mjs'
import { colorWord } from './color.js'
import type { Engine } from './engine.js'
import { decimal, MAGNETS, SCALES, TYPES, type ChartOptions } from './options.js'
import { darkTheme, lightTheme, type Theme } from './theme.js'

/** The options with a value for each. */
export type AllOptions = Required<ChartOptions>

// An option given as undefined counts as left out
export const defined = (options: ChartOptions): ChartOptions =>
  Object.fromEntries(Object.entries(options).filter(([, value]) => value !== undefined))

type ThemeWords = [number, number, number, number, number, number, number, number]

export const themeWords = (theme: AllOptions['theme']): ThemeWords => {
  const named = theme === 'light' ? lightTheme : darkTheme
  const t: Theme = typeof theme === 'string' ? named : { ...darkTheme, ...theme }
  const all = [t.background, t.grid, t.text, t.muted, t.up, t.down, t.accent, t.line]
  return all.map(colorWord) as ThemeWords
}

const UTC = 'UTC'

// By the options a call reads. The bars, the timeframe and the
// theme stand apart: they start the chart over or are checked first
export const SETTERS: readonly [
  (keyof ChartOptions)[],
  (engine: Engine, options: AllOptions) => void,
][] = [
  [
    ['zone', 'exchangeZone'],
    (engine, { zone, exchangeZone }) => engine.setZones(zone ?? UTC, exchangeZone),
  ],
  [
    ['locale', 'words'],
    (engine, { locale, words }) => {
      const document = locale === null ? { words } : chartLocale(locale, words)
      engine.x.nalgo_chart_locale(engine.h, engine.text(JSON.stringify(document)))
    },
  ],
  [
    ['look'],
    (engine, { look }) => {
      if (!engine.x.nalgo_chart_look(engine.h, engine.text(JSON.stringify(look)))) {
        throw new TypeError('the look has a field of the wrong kind')
      }
    },
  ],
  [['smoothing'], ({ x, h }, { smoothing }) => x.nalgo_chart_set_smoothing(h, smoothing)],
  [['type'], ({ x, h }, { type }) => x.nalgo_chart_set_chart_type(h, TYPES.indexOf(type))],
  [['scale'], ({ x, h }, { scale }) => x.nalgo_chart_set_scale_mode(h, SCALES.indexOf(scale))],
  [['volume'], ({ x, h }, { volume }) => x.nalgo_chart_set_volume(h, volume ? 1 : 0)],
  [['magnet'], ({ x, h }, { magnet }) => x.nalgo_chart_set_magnet(h, MAGNETS.indexOf(magnet))],
  [
    ['tickSize', 'upperLimit', 'lowerLimit'],
    (engine, { tickSize, upperLimit, lowerLimit }) => {
      const terms = [tickSize, upperLimit, lowerLimit].map(decimal).join('\t')
      if (!engine.x.nalgo_chart_set_terms(engine.h, engine.text(terms))) {
        throw new RangeError('tickSize is above zero, and the limits are prices')
      }
    },
  ],
  [
    ['sessions'],
    (engine, { sessions }) => {
      engine.numbers(sessions.length * 2, (to) => to.set(sessions.flat()))
      engine.x.nalgo_chart_set_sessions(engine.h, sessions.length)
    },
  ],
  [
    ['sessionOpen'],
    ({ x, h }, { sessionOpen }) => x.nalgo_chart_set_session_open(h, sessionOpen ?? -1),
  ],
]
