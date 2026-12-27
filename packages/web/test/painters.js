// Charts with everything on them, drawn by either painter, and how far two pictures are apart
const DAY = 86_400_000

const TYPES = [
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
const at = (bars, back) => bars[bars.length - 1 - back]

// What each case adds to a plain chart
export const CASES = {
  ...Object.fromEntries(TYPES.map((type) => [type, (chart) => chart.apply({ type })])),
  indicators: async (chart) => {
    const { builtIns } = await import('../wasm/built_ins.mjs')
    const source = (id) => builtIns.find((one) => one.id === id).source
    for (const id of ['ema-ribbon', 'bollinger', 'macd', 'rsi']) {
      if (builtIns.some((one) => one.id === id)) await chart.indicators.set(id, source(id))
    }
  },
  drawings: (chart, bars) => {
    const point = (back, value) => ({ timestamp: at(bars, back).time, value })
    const middle = at(bars, 50).close
    const shapes = {
      segment: [point(110, middle - 4), point(20, middle + 6)],
      fibonacciLine: [point(90, middle - 8), point(60, middle + 8)],
      parallelStraightLine: [point(80, middle), point(40, middle + 3), point(80, middle + 4)],
      rect: [point(35, middle - 6), point(15, middle - 1)],
      circle: [point(70, middle), point(62, middle)],
      horizontalStraightLine: [point(5, middle + 9)],
      priceLine: [point(25, middle - 9)],
    }
    chart.drawings.set(Object.entries(shapes).map(([tool, points]) => ({ id: tool, tool, points })))
  },
  orders: (chart, bars) => {
    const close = at(bars, 0).close
    const line = { kind: 'order', draggable: true, status: 'confirmed', buttons: ['cancel'] }
    chart.trading.setLines([
      { ...line, id: 'buy', price: close - 3, label: 'Buy 10', tone: 'buy' },
      { ...line, id: 'sell', price: close + 3, label: 'Sell 10', tone: 'sell' },
    ])
    chart.trading.setMarks([
      { time: at(bars, 70).time, price: at(bars, 70).low, side: 'buy', label: 'Buy 10' },
      { time: at(bars, 40).time, price: at(bars, 40).high, side: 'sell', label: 'Sell 10' },
    ])
    chart.alerts.set({ id: 'a', price: close + 6, label: 'Alert' })
  },
  plugins: (chart, bars) => {
    chart.volumeProfile.show(28)
    chart.patterns.show(['small', 'medium', 'large'])
    const today = Math.floor(at(bars, 0).time / DAY) * DAY
    chart.bands.set([{ from: today, to: today + DAY / 4, label: 'Opening' }])
    chart.compare.set(
      'b',
      'OTHER',
      '#f0b45a',
      bars.map((bar) => ({ ...bar, close: bar.close * 1.01 })),
    )
    chart.shapes.set([
      {
        id: 'zone',
        kind: 'rect',
        points: [
          { time: at(bars, 85).time, price: at(bars, 60).close + 3 },
          { time: at(bars, 45).time, price: at(bars, 60).close - 3 },
        ],
        fill: '#5b8def33',
        color: '#5b8def',
        text: 'Your zone',
        text_color: '#5b8def',
      },
    ])
  },
}

/** A picture of one case, drawn by one painter. */
export const drawn = async (name, theme, renderer) => {
  const { box, createChart, walk, pixels, frames } = window.lab
  const bars = walk(300)
  const chart = await createChart(box, { bars, renderer, theme, smoothing: 0 })
  await CASES[name](chart, bars)
  await frames(3)
  const picture = await pixels(chart)
  const used = chart.renderer
  chart.destroy()
  return { picture, used }
}

/** How many pixels differ by more than rounding, and how many the picture has. */
export const compare = (a, b, step = 6) => {
  if (a.width !== b.width || a.height !== b.height) return { differ: Infinity, pixels: 0 }
  let differ = 0
  for (let i = 0; i < a.data.length; i += 4) {
    if ([0, 1, 2, 3].some((c) => Math.abs(a.data[i + c] - b.data[i + c]) > step)) differ++
  }
  return { differ, pixels: a.width * a.height }
}
