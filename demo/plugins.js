// What the switches of the demo do: every plugin with the calls an app would make
import { builtIns } from 'nalgo-charts/indicators'

import { madeUp, symbols } from '../packages/web_ui/example/made_up.js'

const DAY = 86_400_000
const STEP = 300_000
const other = symbols[1]
const sourceOf = (id) => builtIns.find((one) => one.id === id).source

/**
 * Each has the name `chart.has` knows it by. `at(n)` is the bar n from the newest and `say` shows
 * a text. What `on` returns, if anything, runs before `off`.
 */
export const plugins = [
  {
    id: 'indicators',
    name: 'Indicators',
    about: `${builtIns.length} built in, or your own in a small language`,
    start: true,
    on: async ({ chart }) => {
      await chart.indicators.set('ribbon', sourceOf('ema-ribbon'))
      await chart.indicators.set('macd', sourceOf('macd'))
    },
    off: ({ chart }) => ['ribbon', 'macd'].forEach((id) => chart.indicators.remove(id)),
  },
  {
    id: 'drawings',
    name: 'Drawing tools',
    about: 'Press one to move or change it',
    start: true,
    on: ({ chart, at }) => {
      const point = ({ time }, value) => ({ timestamp: time, value })
      chart.drawings.set([
        {
          id: 'trend',
          tool: 'segment',
          points: [point(at(110), at(110).low), point(at(20), at(20).low)],
        },
      ])
    },
    off: ({ chart }) => chart.drawings.set([]),
  },
  {
    id: 'volume-profile',
    name: 'Volume profile',
    about: 'The volume by price of the bars on screen',
    start: true,
    on: ({ chart }) => chart.volumeProfile.show(28),
    off: ({ chart }) => chart.volumeProfile.show(0),
  },
  {
    id: 'alerts',
    name: 'Alerts',
    about: 'Drag the line; it fires when the price gets there',
    start: true,
    on: ({ chart, at, say }) => {
      chart.alerts.set({ id: 'up', price: at(0).close + 0.3, label: 'Alert' })
      return chart.on('alertFired', ({ price }) => say(`The alert at ${price} fired.`))
    },
    off: ({ chart }) => chart.alerts.remove('up'),
  },
  {
    id: 'trading',
    name: 'Orders on the chart',
    about: 'Drag an order to a new price',
    start: true,
    on: ({ chart, at, say }) => {
      const line = { kind: 'order', draggable: true, status: 'confirmed', buttons: ['cancel'] }
      const show = (price) =>
        chart.trading.setLines([{ ...line, id: 'buy', price, label: 'Buy 10', tone: 'buy' }])
      show(at(0).close - 1)
      chart.trading.setMarks([
        { time: at(70).time, price: at(70).low, side: 'buy', label: 'Buy 10' },
        { time: at(40).time, price: at(40).high, side: 'sell', label: 'Sell 10' },
      ])
      // The chart only reports what a reader wants; the app decides and shows the result
      const stops = [
        chart.on('lineDropped', ({ to }) => {
          show(to)
          say(`Order moved to ${to}.`)
        }),
        chart.on('lineButton', () => {
          chart.trading.setLines([])
          say('Order cancelled.')
        }),
      ]
      return () => stops.forEach((stop) => stop())
    },
    off: ({ chart }) => {
      chart.trading.setLines([])
      chart.trading.setMarks([])
    },
  },
  {
    id: 'patterns',
    name: 'Chart patterns',
    about: 'Found on closed bars; press one for its levels',
    on: ({ chart }) => chart.patterns.show(['small', 'medium', 'large']),
    off: ({ chart }) => {
      chart.patterns.clear()
      chart.patterns.show([])
    },
  },
  {
    id: 'compare',
    name: 'Compare',
    about: `${other.name} as a line`,
    on: async ({ chart }) => {
      const { bars } = await madeUp.bars(other, '5m')
      chart.compare.set(other.id, other.label, '#f0b45a', bars)
      return madeUp.trades(other, ({ time, price }) => chart.compare.tick(other.id, time, price))
    },
    off: ({ chart }) => chart.compare.remove(other.id),
  },
  {
    id: 'sessions',
    name: 'Time ranges',
    about: 'Shaded parts of a day, such as an auction',
    on: ({ chart, at }) => {
      const today = Math.floor(at(0).time / DAY) * DAY
      const opening = (day) => ({
        from: today - day * DAY + 100 * STEP,
        to: today - day * DAY + 118 * STEP,
        label: 'Opening',
      })
      chart.bands.set([0, 1, 2, 3, 4, 5].map(opening))
    },
    off: ({ chart }) => chart.bands.set([]),
  },
  {
    id: 'shapes',
    name: 'Shapes of your own',
    about: 'Placed by the app; this box can be dragged',
    on: ({ chart, at }) => {
      const corner = (bar, price) => ({ time: bar.time, price })
      const middle = at(60).close
      chart.shapes.set([
        {
          id: 'zone',
          kind: 'rect',
          points: [corner(at(85), middle + 1.2), corner(at(45), middle - 1.2)],
          fill: '#5b8def33',
          color: '#5b8def',
          text: 'Your zone',
          text_color: '#5b8def',
          drag: 'both',
        },
      ])
    },
    off: ({ chart }) => chart.shapes.set([]),
  },
  {
    id: 'renko',
    name: 'Renko',
    about: 'Bricks of one size in place of bars',
    on: ({ chart }) => chart.apply({ type: 'renko' }),
    off: ({ chart }) => chart.apply({ type: 'candles' }),
  },
  {
    id: 'replay',
    name: 'Replay',
    about: 'The last 60 bars again, one by one',
    on: ({ chart, at }) => {
      chart.replay.start(at(60).time)
      const timer = setInterval(() => chart.replay.step(), 500)
      return () => clearInterval(timer)
    },
    off: ({ chart }) => chart.replay.stop(),
  },
]
