// What the tests use inside the page: a chart on bars that are the same on every run
import * as ui from 'nalgo-charts-ui'
import { timeframeMs } from 'nalgo-charts'

const acme = { id: 'acme', label: 'ACME', name: 'Acme Works' }
const birch = { id: 'birch', label: 'BIRCH', name: 'Birch Mills' }
const END = 1_760_000_100_000

// Bars that swing around 100, ending with an open one
const swings = ({ count = 300, step = 300_000, end = END } = {}) => {
  const at = (i) => 100 + 10 * Math.sin(i / 9) + 4 * Math.sin(i / 2.3)
  return {
    bars: Array.from({ length: count }, (_, i) => ({
      time: end - (count - 1 - i) * step,
      open: at(i),
      high: Math.max(at(i), at(i + 1)) + 1,
      low: Math.min(at(i), at(i + 1)) - 1,
      close: at(i + 1),
      volume: 1000 + 100 * (i % 7),
    })),
  }
}

ui.defineChartUi()

// An app around a chart: its data, what it saved and what it was asked for
const makeRig = ({ search = true, orders = true, storage, view = true, ...options } = {}) => {
  const rig = { asked: [], orders: [], errors: [], answer: null, trade: null, element: null }
  rig.storage = storage ?? new ui.MemoryChartStorage()
  rig.deck = new ui.ChartDeck({
    source: {
      bars: async (symbol, timeframe, before) => {
        rig.asked.push([symbol.id, timeframe, before])
        if (rig.answer) return rig.answer(symbol, timeframe, before)
        return before === undefined ? swings({ step: timeframeMs(timeframe) }) : { bars: [] }
      },
      ...(search && {
        search: async (text) =>
          [acme, birch].filter(({ name }) => name.toLowerCase().includes(text.toLowerCase())),
      }),
      trades: (_symbol, listener) => {
        rig.trade = listener
        return () => (rig.trade = null)
      },
    },
    symbol: acme,
    storage: rig.storage,
    onError: (error) => rig.errors.push(String(error)),
    ...(orders && { onOrder: (order) => rig.orders.push(order) }),
    ...options,
  })
  if (view) {
    rig.element = document.createElement('nalgo-chart-deck')
    rig.element.deck = rig.deck
    document.body.replaceChildren(rig.element)
  }
  return rig
}

// Resolves once the bars are there, or once it is known that they are not
const settled = (deck) =>
  new Promise((done) => {
    if (deck.phase !== 'loading') return done()
    const stop = deck.subscribe(() => {
      if (deck.phase === 'loading') return
      stop()
      done()
    })
  })

window.lab = { ...ui, acme, birch, makeRig, settled, swings }
