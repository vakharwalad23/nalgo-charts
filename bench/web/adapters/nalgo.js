// nalgo-charts, with all its plugins or with the smaller module that has none
import { createChart } from '../../../packages/web/dist/index.js'

const EMA = `indicator "EMA"
overlay
plot ema(chart.close, 9) "9"
plot ema(chart.close, 21) "21"
plot ema(chart.close, 50) "50"`
const RSI = `indicator "RSI"
pane
plot rsi(chart.close, 14) "RSI"`
const MACD = `indicator "MACD"
pane
let m = macd(chart.close, 12, 26, 9)
plot m.hist "Histogram" color if m.hist >= 0 then teal else orange style columns
plot m.line "MACD" color blue
plot m.signal "Signal" color orange`

const adapter = (module, plugins) => ({
  plugins,
  // Any array of bars with a time, an open, a high, a low, a close and a volume
  prepare: (bars) => bars,
  async create(box, data, { volume = true, studies = false, lines = [] } = {}) {
    const chart = await createChart(box, {
      timeframe: '1m',
      bars: data,
      volume,
      wasm: new URL(`wasm/${module}.wasm`, document.baseURI),
      indicatorsWasm: new URL('wasm/nalgo_indicators.wasm', document.baseURI),
    })
    if (studies) {
      await chart.indicators.set('ema', EMA)
      await chart.indicators.set('rsi', RSI)
      await chart.indicators.set('macd', MACD)
    }
    if (lines.length > 0) {
      chart.drawings.set(
        lines.map((points, i) => ({
          id: `line-${i}`,
          tool: 'segment',
          points: points.map(({ time, price }) => ({ timestamp: time, value: price })),
        })),
      )
    }
    return {
      load: (next) => chart.load(next),
      tick: ({ time, price, volume }) => chart.tick(time, price, volume),
      range: () => {
        const { from, to } = chart.view()
        return { from, to }
      },
      destroy: () => chart.destroy(),
    }
  },
})

export const full = adapter('nalgo_chart', true)
export const core = adapter('nalgo_chart_core', false)
