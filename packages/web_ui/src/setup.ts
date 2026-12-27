import {
  timeframeMs,
  type ChartType,
  type DrawingStyle,
  type DrawingTool,
  type Magnet,
  type PluginName,
  type ScaleMode,
} from 'nalgo-charts'
import { builtIns } from 'nalgo-charts/indicators'

import { toolFacts } from './data.js'
import { fields, isHex, readLook, type ChartLook } from './look.js'

/** Most indicators a chart shows at once. */
export const MAX_INDICATORS = 16

/** Most symbols compared with the main one. */
export const MAX_COMPARED = 4

/** The timeframes offered when the app names none. */
export const DEFAULT_TIMEFRAMES = ['1m', '5m', '15m', '1h', '4h', '1d', '1w'] as const

/** The chart types in the order menus list them. */
export const CHART_TYPES = [
  'candles',
  'hollow',
  'bars',
  'heikin-ashi',
  'renko',
  'line',
  'step',
  'area',
  'baseline',
] as const satisfies readonly ChartType[]

/** The price scales in the order menus list them. */
export const SCALES = [
  'linear',
  'log',
  'percent',
  'indexed',
] as const satisfies readonly ScaleMode[]

/** The magnets in the order a button goes round them. */
export const MAGNETS = ['off', 'weak', 'strong'] as const satisfies readonly Magnet[]

/** The sizes of chart patterns. */
export const PATTERN_SIZES = ['small', 'medium', 'large'] as const

/** The size of a chart pattern. */
export type PatternSize = (typeof PATTERN_SIZES)[number]

/** The parts a reader switches on and off: the plugin behind each, and whether it starts on. */
export const PARTS = {
  bands: { plugin: 'sessions', on: true },
  volume: { plugin: null, on: true },
  profile: { plugin: 'volume-profile', on: false },
  countdown: { plugin: null, on: true },
  patterns: { plugin: 'patterns', on: false },
  trading: { plugin: 'trading', on: true },
} as const satisfies Record<string, { plugin: PluginName | null; on: boolean }>

/** A part of a chart a reader switches on and off. */
export type ChartPart = keyof typeof PARTS

/** An indicator on the chart: a built-in one, or one the reader wrote. */
export interface ShownIndicator {
  /** The id of a built-in indicator or of an own one. */
  readonly id: string
  /** Values of inputs that differ from the text's own, by name. */
  readonly inputs: Readonly<Record<string, unknown>>
  /** A color per plot as `#rrggbb`, null for the plot's own. */
  readonly colors: readonly (string | null)[]
  readonly visible: boolean
}

/** An indicator the reader wrote. */
export interface OwnIndicator {
  readonly id: string
  readonly name: string
  readonly source: string
}

/**
 * Everything a reader set up on a chart except what belongs to one symbol. It is this document that
 * is saved, which the Flutter package reads and writes the same way.
 */
export interface ChartSetup {
  readonly version: 1
  readonly timeframe: string
  readonly type: ChartType
  readonly scale: ScaleMode
  readonly magnet: Magnet
  readonly look: ChartLook
  /** The parts the reader switched on or off. */
  readonly parts: Readonly<Partial<Record<ChartPart, boolean>>>
  readonly pattern_sizes: readonly PatternSize[]
  /** Lowest quality of a chart pattern shown, 1 to 10. */
  readonly pattern_quality: number
  /** The indicators on the chart, in drawing order. */
  readonly indicators: readonly ShownIndicator[]
  /** The indicators the reader wrote. */
  readonly own: readonly OwnIndicator[]
  readonly compared: readonly { readonly id: string; readonly label: string }[]
  /** How new drawings look, by tool. */
  readonly styles: Readonly<Partial<Record<DrawingTool, DrawingStyle>>>
  /** The share of the height each indicator pane was given. */
  readonly panes: Readonly<Record<string, number>>
  /** The quantity of the next order. */
  readonly quantity: string
  /** Whether an order goes out without a question. */
  readonly one_click: boolean
}

/** Whether a text is a quantity an order can carry: a plain decimal above 0. */
export const isQuantity = (text: string): boolean =>
  /^\d{1,12}(\.\d{1,12})?$/.test(text) && /[1-9]/.test(text)

const list = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : [])

const one = <T extends string>(all: readonly T[], value: unknown, other: T): T =>
  all.find((known) => known === value) ?? other

const text = (value: unknown): value is string => typeof value === 'string'

const isTimeframe = (value: unknown): value is string => {
  try {
    return text(value) && timeframeMs(value) >= 0
  } catch {
    return false
  }
}

/** Reads a stored setup; whatever does not read takes its default. */
export const readSetup = (stored: unknown, timeframe = '5m'): ChartSetup => {
  const doc = fields(stored)
  const own = list(doc.own).flatMap((entry) => {
    const { id, name, source } = fields(entry)
    return text(id) && text(name) && text(source) ? [{ id, name, source }] : []
  })
  const known = new Set([...builtIns, ...own].map(({ id }) => id))
  const shown = new Map<string, ShownIndicator>()
  for (const entry of list(doc.indicators).map(fields)) {
    if (!text(entry.id) || !known.has(entry.id)) continue
    shown.set(entry.id, {
      id: entry.id,
      inputs: fields(entry.inputs),
      colors: list(entry.colors).map((color) => (isHex(color) ? color : null)),
      visible: entry.visible !== false,
    })
  }
  const sizes = PATTERN_SIZES.filter((size) => list(doc.pattern_sizes).includes(size))
  const quality = doc.pattern_quality
  const only = <T>(value: unknown, right: (key: string, value: unknown) => boolean): T =>
    Object.fromEntries(Object.entries(fields(value)).filter(([k, v]) => right(k, v))) as T
  return {
    version: 1,
    timeframe: isTimeframe(doc.timeframe) ? doc.timeframe : timeframe,
    type: one<ChartType>(CHART_TYPES, doc.type, 'candles'),
    scale: one<ScaleMode>(SCALES, doc.scale, 'linear'),
    magnet: one<Magnet>(MAGNETS, doc.magnet, 'off'),
    look: readLook(doc.look),
    parts: only(doc.parts, (key, on) => key in PARTS && typeof on === 'boolean'),
    pattern_sizes: sizes.length > 0 ? sizes : ['medium', 'large'],
    pattern_quality:
      typeof quality === 'number' && Number.isInteger(quality) && quality >= 1 && quality <= 10
        ? quality
        : 5,
    indicators: [...shown.values()].slice(0, MAX_INDICATORS),
    own,
    compared: list(doc.compared)
      .slice(0, MAX_COMPARED)
      .flatMap((entry) => {
        const { id, label } = fields(entry)
        return text(id) && text(label) ? [{ id, label }] : []
      }),
    styles: only(doc.styles, (key, style) => key in toolFacts && fields(style) === style),
    panes: only(doc.panes, (_, share) => typeof share === 'number' && share > 0 && share < 1),
    quantity: text(doc.quantity) && isQuantity(doc.quantity) ? doc.quantity : '1',
    one_click: doc.one_click === true,
  }
}

/** Whether a part shows. */
export const shows = (setup: ChartSetup, part: ChartPart): boolean =>
  setup.parts[part] ?? PARTS[part].on
