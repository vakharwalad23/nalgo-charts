// A button for everything the chart does. Each says what it did, and returns nothing or what the
// screen itself has to change.

import type { Chart, ChartOptions, TradeLine } from 'nalgo-charts-react-native'
import { builtIns } from 'nalgo-charts-react-native/indicators'

import { barsOf } from './prices'

/** What the screen shows. */
export interface Screen {
  options: ChartOptions & { timeframe: string }
  count: number
  charts: number
}

type Do = (chart: Chart, screen: Screen) => Partial<Screen> | void | Promise<void>

const option =
  (options: Partial<Screen['options']>): Do =>
  (_, screen) => ({ options: { ...screen.options, ...options } })

const study =
  (id: string): Do =>
  (chart) =>
    chart.indicators.set(id, builtIns.find((one) => one.id === id)?.source ?? '')

const OWN = `indicator "Channel"
overlay

input length = 20 min 2 max 200

plot highest(chart.high, length) "Top" color green
plot lowest(chart.low, length) "Bottom" color red
`

// What `nalgo_charts::import::translate` made of a script of another product
const IMPORTED = `indicator "Fast and slow"
overlay

input fast = 10 min 1

let fast_2 = ema(chart.close, fast)
let slow = ema(chart.close, 30)

plot fast_2 "Fast" color #ff9800
plot slow "Slow"
`

const ORDER: TradeLine = {
  id: 'order',
  kind: 'order',
  price: 0,
  label: 'Buy 10',
  tone: 'buy',
  draggable: true,
  status: 'confirmed',
  buttons: ['cancel'],
}

/** An order line at a price. */
export const orderAt = (price: number | string): TradeLine[] => [{ ...ORDER, price }]

// A price in the upper part of what is shown, where nothing covers it
const above = (chart: Chart): string => {
  const { top, bottom } = chart.view()
  return (top - (top - bottom) * 0.25).toFixed(2)
}

const first = (chart: Chart): string => chart.drawings.all()[0]?.id ?? ''

export const MENUS: Record<string, Record<string, Do>> = {
  Type: {
    Candles: option({ type: 'candles' }),
    Hollow: option({ type: 'hollow' }),
    Bars: option({ type: 'bars' }),
    'Heikin-Ashi': option({ type: 'heikin-ashi' }),
    Line: option({ type: 'line' }),
    Area: option({ type: 'area' }),
    Baseline: option({ type: 'baseline' }),
    Step: option({ type: 'step' }),
    Renko: option({ type: 'renko' }),
  },
  Time: {
    '1s': option({ timeframe: '1s' }),
    '5m': option({ timeframe: '5m' }),
    '1h': option({ timeframe: '1h' }),
    '1mo': option({ timeframe: '1mo' }),
    UTC: option({ zone: null }),
    'New York': option({ zone: 'America/New_York' }),
    Kolkata: option({ zone: 'Asia/Kolkata' }),
  },
  Study: {
    Ribbon: study('ema-ribbon'),
    RSI: study('rsi-levels'),
    'RSI of 5': (chart) =>
      chart.indicators.set('rsi-levels', builtIns.find((one) => one.id === 'rsi-levels')!.source, {
        inputs: { length: 5 },
      }),
    'No RSI': (chart) => void chart.indicators.remove('rsi-levels'),
    'My script': (chart) => chart.indicators.set('own', OWN),
    Imported: (chart) => chart.indicators.set('imported', IMPORTED),
    'A mistake': (chart) => chart.indicators.set('wrong', 'indicator "Wrong"\nplot clse'),
  },
  Draw: {
    'Trend line': (chart) => chart.drawings.setTool('segment'),
    Box: (chart) => chart.drawings.setTool('rect'),
    Retrace: (chart) => chart.drawings.setTool('fibonacciLine'),
    Restyle: (chart) =>
      chart.drawings.edit({
        id: first(chart),
        style: { color: '#ff5fa2', width: 4, dash: 'dashed' },
      }),
    Undo: (chart) => void chart.undo(),
    Redo: (chart) => void chart.redo(),
    Delete: (chart) => chart.drawings.edit({ remove: [first(chart)] }),
  },
  More: {
    Compare: (chart, { options, count }) =>
      void chart.compare.set('other', 'OTHER', '#f0b45a', barsOf(options.timeframe, count, 1)),
    Profile: (chart) => chart.volumeProfile.show(24),
    Patterns: (chart) => chart.patterns.show(['small', 'medium', 'large']),
    Shape: (chart) => {
      const at = { x: 0.2, y: 0.2 }
      const to = { x: 0.5, y: 0.35 }
      chart.shapes.set([
        {
          id: 'zone',
          kind: 'rect',
          points: [at, to],
          fill: '#5b8def33',
          text: 'Your zone',
          drag: 'both',
        },
      ])
    },
    Replay: (chart) => {
      const { from, to } = chart.view()
      chart.replay.start(from + (to - from) / 2)
    },
    'Next bar': (chart) => void chart.replay.step(),
    'End replay': (chart) => void chart.replay.stop(),
    Alert: (chart) => void chart.alerts.set({ id: 'alert', price: above(chart), label: 'Alert' }),
    Order: (chart) => void chart.trading.setLines(orderAt(above(chart))),
    'No order': (chart) => void chart.trading.setLines([]),
  },
  Show: {
    Dark: option({ theme: 'dark' }),
    Light: option({ theme: 'light' }),
    Hindi: option({ locale: 'hi-IN' }),
    English: option({ locale: null }),
    '50,000 bars': () => ({ count: 50_000 }),
    '1,000 bars': () => ({ count: 1000 }),
    'Four charts': () => ({ charts: 4 }),
    'One chart': () => ({ charts: 1 }),
    Newest: (chart) => chart.resetView(),
  },
}
