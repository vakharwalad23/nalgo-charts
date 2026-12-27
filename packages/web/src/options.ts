import type { WasmSource } from '../wasm/nalgo_chart.mjs'
import type { Look } from './look.js'
import type { ChartSummary } from './summary.js'
import type { Theme } from './theme.js'

/** One bar: the time it opened in milliseconds since 1970, its prices and its volume. */
export interface Bar {
  time: number
  open: number
  high: number
  low: number
  close: number
  volume?: number
}

/**
 * Bars, oldest first: objects, or numbers in the order time, open, high, low, close, volume, which
 * load faster.
 */
export type Bars = readonly Bar[] | Float64Array

/** How the price series is drawn. */
export type ChartType =
  'candles' | 'hollow' | 'bars' | 'heikin-ashi' | 'line' | 'area' | 'baseline' | 'step' | 'renko'

/** How the price axis maps prices. */
export type ScaleMode = 'linear' | 'log' | 'percent' | 'indexed'

/** How strongly the crosshair and drawing points snap to the prices of a bar. */
export type Magnet = 'off' | 'weak' | 'strong'

/** What a chart shows and how; `apply` takes any of these again later. */
export interface ChartOptions {
  /** `250ms`, `30s`, `5m`, `4h`, `1d`, `1w`, `3mo`, `1y`, or trades as `100t` and `tick`. */
  timeframe?: string
  /** The bars, oldest first. A new array replaces them; for a trade call `tick`. */
  bars?: Bars
  /** Whether the newest of `bars` is still open; read together with them. */
  lastForming?: boolean
  /** The colors: a named theme, or some of them over the dark one. */
  theme?: 'dark' | 'light' | Partial<Theme>
  /** Everything else about how it looks. */
  look?: Look
  type?: ChartType
  scale?: ScaleMode
  volume?: boolean
  /** IANA name of the zone times are shown in; UTC without one. */
  zone?: string | null
  /** The exchange's zone, for the dates of long bars and sessions; the shown one without it. */
  exchangeZone?: string | null
  /** Language of numbers and dates, such as `de-DE`; plain English without one. */
  locale?: string | null
  /** Texts by key, over what the browser knows of the language. */
  words?: Readonly<Record<string, string>>
  /** Trading sessions as pairs of an open and a close in milliseconds. */
  sessions?: readonly (readonly [open: number, close: number])[]
  /** When the running session opened, in milliseconds. */
  sessionOpen?: number | null
  /** The smallest step of the price. */
  tickSize?: number | string
  /** Prices the instrument cannot go past. */
  upperLimit?: number | string | null
  lowerLimit?: number | string | null
  /** How long a move glides, in milliseconds; 0 draws every trade at once. */
  smoothing?: number
  /** Whether the time left in the newest bar shows. */
  countdown?: boolean
  magnet?: Magnet
  /** What the chart is, for a screen reader, such as `ACME, daily`. */
  label?: string
  /** Writes the text a screen reader reads, to translate it. */
  describe?: ((summary: ChartSummary) => string) | null
  /** CSS font family of words the chart's own face cannot write, such as Hindi or Japanese. */
  font?: string
}

/** What is chosen once, when a chart is made. */
export interface CreateOptions extends ChartOptions {
  /** The chart module, when it is not beside the package: `nalgo-charts/core` has a smaller one. */
  wasm?: WasmSource
  /** The indicator module, when it is not beside the package. */
  indicatorsWasm?: WasmSource
  /**
   * `auto` draws with the graphics card, and with the processor where there is none. `webgl2` and
   * `canvas` choose one; without WebGL2 a chart uses `canvas` whatever is chosen.
   */
  renderer?: 'auto' | 'webgl2' | 'canvas'
}

const NO_BARS: Bars = []

/** What a chart does without an option. */
export const DEFAULTS: Readonly<Required<ChartOptions>> = {
  timeframe: '1m',
  bars: NO_BARS,
  lastForming: true,
  theme: 'dark',
  look: {},
  type: 'candles',
  scale: 'linear',
  volume: true,
  zone: null,
  exchangeZone: null,
  locale: null,
  words: {},
  sessions: [],
  sessionOpen: null,
  tickSize: '0.01',
  upperLimit: null,
  lowerLimit: null,
  smoothing: 40,
  countdown: false,
  magnet: 'off',
  label: 'Chart',
  describe: null,
  font: 'system-ui, sans-serif',
}

/** The order the module numbers its choices in. */
export const TYPES: readonly ChartType[] = [
  'candles',
  'hollow',
  'bars',
  'heikin-ashi',
  'line',
  'area',
  'baseline',
  'step',
  'renko',
]
export const SCALES: readonly ScaleMode[] = ['linear', 'log', 'percent', 'indexed']
export const MAGNETS: readonly Magnet[] = ['off', 'weak', 'strong']

/** A price as a decimal text, without an exponent; empty for none. */
export const decimal = (price: number | string | null): string => {
  if (price === null) return ''
  const text = String(price)
  if (!/e/i.test(text)) return text
  return Number(text)
    .toFixed(20)
    .replace(/\.?0+$/, '')
}
